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
use common::stage::{self, How, room, ui_sized, view};
use ddi_room::RunDetail;
use ddi_ui::Ui;
use ddi_ui::screens::data::ResultsKind;
use ddi_ui::screens::results::{ResultsActions, ResultsScreen, StageView};
use ddi_ui::screens::sample;
use ddi_ui::state::room::{SharedRoom, StageOrder};

/// How the starter at `place` (from 0) went.
fn detail(place: usize, out: bool) -> RunDetail {
    let p = place as u32;
    RunDetail {
        percent: Some(9_900 - 180 * place as i32),
        grade: if out {
            "F".into()
        } else {
            ["AAA", "AA", "A", "B", "C"][place.min(4)].into()
        },
        life_ppm: if out {
            0
        } else {
            1_000_000 - 40_000 * p.min(20)
        },
        out_at_ms: out.then_some(61_000 + 7_000 * u64::from(p)),
        max_combo: 300u32.saturating_sub(15 * p),
        tiers: vec![220u32.saturating_sub(8 * p), 60, 10 + 3 * p, 5, 2, 1, 2 + p],
        attacks: Some(9u32.saturating_sub(p)),
        received: Some(1 + (p * 3) % 7),
        shocks: Some((p * 5) % 11),
        ..RunDetail::default()
    }
}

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
        let mut d = detail(place, out);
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

/// The tabs' names as the debug state says them, and their buttons.
const TABS: [(&str, &str); 4] = [
    ("stage", "Tab.Stage"),
    ("standings", "Tab.Standings"),
    ("stats", "Tab.Stats"),
    ("graphs", "Tab.Graphs"),
];

/// A phone's column scrolled until the tabs are near its top.
fn scroll_to_tabs(ui: &mut Ui) {
    for _ in 0..40 {
        let Some(b) = TABS.iter().find_map(|(_, b)| ui.bounds(b)) else {
            return;
        };
        if b[1] < 140.0 {
            return;
        }
        common::ui::key(ui, "ArrowDown", "ArrowDown");
        common::ui::frames(ui, 0.1);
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
    assert!(ddi_l10n::set_language(lang));
    let (env, look) = stage::env();
    let mut ui = ui_sized(&look, size);
    let mut data = sample::results();
    data.kind = ResultsKind::Stage;
    let screen = ResultsScreen::new(env.clone(), data, ResultsActions::default())
        .with_room(c.room.clone(), c.stage.stage);
    ui.push(if c.watched { screen.watched() } else { screen });
    // The first tab whatever the session chose before (the keys, once the
    // screen has settled), then at rest.
    common::ui::frames(&mut ui, 1.0);
    for _ in 0..3 {
        common::ui::key(&mut ui, "ArrowLeft", "ArrowLeft");
        common::ui::frames(&mut ui, 0.1);
    }
    common::ui::frames(&mut ui, 4.0);
    let tag = format!("{}-{}x{}-{lang}-{mode}", c.name, size[0], size[1]);
    let first = view(&env);
    assert_eq!(first.reorder, "after", "{tag}");
    for (n, (tab, button)) in TABS.iter().enumerate() {
        if ui.actor(button).is_none() {
            continue;
        }
        // The tab chosen by the keys (Left and Right).
        for _ in 0..4 {
            let now = serde_json::to_value(view(&env).tab).unwrap();
            if now == *tab {
                break;
            }
            let at = TABS.iter().position(|(t, _)| now == *t).unwrap_or(0);
            let key = if at < n { "ArrowRight" } else { "ArrowLeft" };
            common::ui::key(&mut ui, key, key);
            common::ui::frames(&mut ui, 0.3);
        }
        assert_eq!(serde_json::to_value(view(&env).tab).unwrap(), *tab, "{tag}");
        if size[0] < size[1] || size[0] < 900 {
            scroll_to_tabs(&mut ui);
        }
        common::ui::frames(&mut ui, 0.3);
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
