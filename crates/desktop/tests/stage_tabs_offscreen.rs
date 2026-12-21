//! Round RT's pictures of a battle stage's results, offscreen on this
//! machine's GPU in the game's theme: each tab at 1280×720, a phone held
//! upright (390×844) and sideways (844×390), with 4 and 11 players,
//! mid-match and after the match's last stage, a one-stage match and a
//! watched stage, in English and (at 1280×720) Japanese. Checked by the
//! debug state; without a GPU adapter (CI) only the pictures are
//! skipped.
//!
//! `DDI_OFFSCREEN_PPM=<dir>` keeps them, named so a case's sort together:
//! `<case>-<w>x<h>-<lang>-<mode>-<n><tab>.png`, the modes Settings →
//! Battle, "Stage results" chooses (`1split`, `2combined`; `0today` were
//! those before the round, the tabs Standings and Graphs alone);
//! `DDI_RT_MODE` names the modes pictured, by commas.

mod common;
use common::stage::{self, How, room, view};
use ddi_ui::screens::results::StageView;
use ddi_ui::state::room::{SharedRoom, StageOrder};

/// The room's next stage played: `order` the starters from first to last
/// (0 the player, then the CPUs as seated), the last one out; or watched
/// by the player where `watched`.
fn play(room: &SharedRoom, order: &[usize], watched: bool) -> StageOrder {
    let how = How {
        watched,
        last_out: true,
        summary: !watched,
    };
    stage::play(room, order, how, &|place, i, out| {
        let mut d = stage::detail(place, out);
        if i == 0 {
            // The player's as their own summary below says.
            (d.attacks, d.received, d.shocks) = (Some(4), Some(2), Some(4));
        }
        d
    })
}

/// A case: a room and its stage to show.
struct Case {
    name: &'static str,
    room: SharedRoom,
    stage: StageOrder,
    watched: bool,
}

/// `players` (with the player) in a match of `stages`, its first
/// `played` stages played (the last of them shown).
fn case(name: &'static str, players: usize, stages: u16, played: u16, watched: bool) -> Case {
    let r = room(stages, players - 1, true);
    if watched {
        r.borrow_mut().set_intent(ddi_room::Intent::Watch).unwrap();
    }
    let mut stage = None;
    for n in 0..played {
        // Each stage another order: the player third, then first, then
        // second.
        let mut order: Vec<usize> = (1..players).collect();
        order.rotate_left(usize::from(n) % (players - 1));
        order.insert([2, 0, 1][usize::from(n) % 3].min(order.len()), 0);
        stage = Some(play(&r, &order, watched));
    }
    Case {
        name,
        room: r,
        stage: stage.unwrap(),
        watched,
    }
}

/// `case`'s results at `size` in `lang`, each tab there is pictured
/// (`mode` in the name), at rest.
fn pictures_of(
    pictures: &mut common::gpu::Pictures,
    c: &Case,
    size: [u32; 2],
    lang: &str,
    mode: &str,
) -> StageView {
    let (mut ui, env) = stage::opened(&c.room, &c.stage, size, lang, c.watched);
    let tag = format!("{}-{}x{}-{lang}-{mode}", c.name, size[0], size[1]);
    let first = view(&env);
    assert_eq!(first.reorder, "after", "{tag}");
    for (n, (tab, button)) in stage::TABS.iter().enumerate() {
        if ui.actor(button).is_none() {
            continue;
        }
        stage::show_tab(&mut ui, &env, n, size, &tag);
        pictures.shot(&mut ui, size, &format!("{tag}-{n}{tab}.png"));
    }
    view(&env)
}

#[test]
fn a_stages_results_pictured_tab_by_tab() {
    let mut pictures = common::gpu::Pictures::new();
    let sizes = [[1280u32, 720u32], [390, 844], [844, 390]];
    let cases = [
        case("p04-mid", 4, 3, 2, false),
        case("p04-last", 4, 3, 3, false),
        case("p11-mid", 11, 3, 2, false),
        case("p11-last", 11, 3, 3, false),
        case("p04-one", 4, 1, 1, false),
        case("p04-watched", 4, 3, 2, true),
    ];
    let modes = std::env::var("DDI_RT_MODE").unwrap_or_else(|_| "1split,2combined".into());
    for mode in modes.split(',') {
        use ddi_ui::state::settings::{Settings, StageResults};
        let split = !mode.contains("combined");
        let mut settings = Settings::load();
        settings.stage_results = if split {
            StageResults::Split
        } else {
            StageResults::Combined
        };
        settings.save();
        for c in &cases {
            for size in sizes {
                let v = pictures_of(&mut pictures, c, size, "en", mode);
                assert!(v.confirmed, "{}", c.name);
                assert_eq!(v.split, split, "{} {mode}", c.name);
            }
            pictures_of(&mut pictures, c, [1280, 720], "ja", mode);
        }
    }
    assert!(ddi_l10n::set_language("en"));
}
