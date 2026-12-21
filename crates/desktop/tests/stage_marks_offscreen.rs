//! Round A1's pictures of the local player's own battle marks on a
//! battle stage's results, offscreen on this machine's GPU in the game's
//! theme: both looks (chips and icons), with no mark, one and all four,
//! on the Stage and Stats tabs, at 1280×720, a phone held upright
//! (390×844) and sideways (844×390), with 4 and 11 players; Combined's
//! one table and Japanese at 1280×720; the icons with their names shown
//! (the focus walk on them). Checked by the debug state; without a GPU
//! adapter (CI) only the pictures are skipped.
//!
//! `DDI_OFFSCREEN_PPM=<dir>` keeps them, named so the two looks of a case
//! sort together: `<players>-<marks>-<w>x<h>-<lang>-<mode>-<n><tab>-<look>.png`.

mod common;
use common::stage::{self, How, room, ui_sized, view};
use ddi_library::announcer::BattleMark;
use ddi_room::RunDetail;
use ddi_ui::Ui;
use ddi_ui::screens::data::ResultsKind;
use ddi_ui::screens::results::{
    MarksLook, ResultsActions, ResultsScreen, StageView, picture_marks_as,
};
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

/// `players` (with the player) in a match of three, its first stage
/// played, the player first, the last one out, with `marks` the player's.
fn case(players: usize, marks: &[BattleMark]) -> (SharedRoom, StageOrder) {
    let r = room(3, players - 1, true);
    let order: Vec<usize> = (0..players).collect();
    let how = How {
        watched: false,
        last_out: true,
        summary: true,
    };
    let stage = stage::play(&r, &order, how, &|place, i, out| {
        let mut d = detail(place, out);
        if i == 0 {
            (d.attacks, d.received, d.shocks) = (Some(4), Some(2), Some(0));
        }
        d
    });
    r.borrow_mut().set_stage_marks(stage.stage, marks.to_vec());
    (r, stage)
}

/// The tabs pictured: their names as the debug state says them, and
/// their buttons (Combined has no Stage tab: its one table is the
/// Standings').
const TABS: [(&str, &str); 3] = [
    ("stage", "Tab.Stage"),
    ("standings", "Tab.Standings"),
    ("stats", "Tab.Stats"),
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

/// The marks' tag in a picture's name.
fn marks_tag(marks: &[BattleMark]) -> String {
    format!("m{}", marks.len())
}

/// The results of `room`'s `stage` at `size` in `lang`, in `look`, at
/// rest on its first tab (after the keys' Left).
fn opened(
    room: &SharedRoom,
    stage: &StageOrder,
    size: [u32; 2],
    lang: &str,
    look: MarksLook,
) -> (Ui, ddi_ui::screens::Env) {
    assert!(ddi_l10n::set_language(lang));
    picture_marks_as(Some(look));
    let (env, theme) = stage::env();
    let mut ui = ui_sized(&theme, size);
    let mut data = sample::results();
    data.kind = ResultsKind::Stage;
    ui.push(
        ResultsScreen::new(env.clone(), data, ResultsActions::default())
            .with_room(room.clone(), stage.stage),
    );
    common::ui::frames(&mut ui, 1.0);
    for _ in 0..3 {
        common::ui::key(&mut ui, "ArrowLeft", "ArrowLeft");
        common::ui::frames(&mut ui, 0.1);
    }
    common::ui::frames(&mut ui, 4.0);
    (ui, env)
}

/// Each tab of [`TABS`] the results have pictured, in `look`; the debug
/// state at the end.
#[allow(clippy::too_many_arguments)]
fn pictures_of(
    pictures: &mut common::gpu::Pictures,
    (room, stage): &(SharedRoom, StageOrder),
    players: usize,
    marks: &[BattleMark],
    size: [u32; 2],
    lang: &str,
    mode: &str,
    look: MarksLook,
) -> StageView {
    let (mut ui, env) = opened(room, stage, size, lang, look);
    let look_tag = format!("{look:?}").to_lowercase();
    let tag = format!(
        "p{players:02}-{}-{}x{}-{lang}-{mode}",
        marks_tag(marks),
        size[0],
        size[1]
    );
    let combined = mode.contains("combined");
    for (n, (tab, button)) in TABS.iter().enumerate() {
        // Stage and Stats; Combined's table and Stats.
        if ui.actor(button).is_none() || (*tab == "standings" && !combined) {
            continue;
        }
        for _ in 0..4 {
            let now = serde_json::to_value(view(&env).tab).unwrap();
            if now == *tab {
                break;
            }
            common::ui::key(&mut ui, "ArrowRight", "ArrowRight");
            common::ui::frames(&mut ui, 0.3);
        }
        assert_eq!(serde_json::to_value(view(&env).tab).unwrap(), *tab, "{tag}");
        if size[0] < size[1] || size[0] < 900 {
            scroll_to_tabs(&mut ui);
        }
        common::ui::frames(&mut ui, 0.3);
        pictures.shot(&mut ui, size, &format!("{tag}-{n}{tab}-{look_tag}.png"));
    }
    view(&env)
}

/// The icons with their names: the focus walk on them, on the Stage tab.
fn named_icons(
    pictures: &mut common::gpu::Pictures,
    (room, stage): &(SharedRoom, StageOrder),
    size: [u32; 2],
) {
    let (mut ui, env) = opened(room, stage, size, "en", MarksLook::Icons);
    assert_eq!(serde_json::to_value(view(&env).tab).unwrap(), "stage");
    for _ in 0..20 {
        if ui.focused() == Some("Marks") {
            break;
        }
        // A controller's Down (the keyboard's scrolls the table).
        for down in [true, false] {
            ui.handle(ddi_ui::UiEvent::Menu(ddi_ui::event::MenuEvent {
                action: ddi_ui::MenuAction::Down,
                down,
                source: 0,
                gesture: true,
                time: 0.0,
            }));
        }
        common::ui::frames(&mut ui, 0.1);
    }
    assert_eq!(ui.focused(), Some("Marks"), "{size:?}");
    common::ui::frames(&mut ui, 0.3);
    let name = format!(
        "p04-m4-{}x{}-en-1split-0stage-icons-named.png",
        size[0], size[1]
    );
    pictures.shot(&mut ui, size, &name);
}

#[test]
fn the_player_s_marks_pictured_in_both_looks() {
    use ddi_ui::state::settings::{Settings, StageResults};
    let mut pictures = common::gpu::Pictures::new();
    let sizes = [[1280u32, 720u32], [390, 844], [844, 390]];
    let sets: [&[BattleMark]; 3] = [&[], &[BattleMark::Knockout], &BattleMark::ALL];
    let looks = [MarksLook::Chips, MarksLook::Icons];
    let set_mode = |combined: bool| {
        let mut settings = Settings::load();
        settings.stage_results = if combined {
            StageResults::Combined
        } else {
            StageResults::Split
        };
        settings.save();
    };
    set_mode(false);
    for players in [4, 11] {
        for marks in sets {
            let c = case(players, marks);
            for size in sizes {
                for look in looks {
                    let v = pictures_of(
                        &mut pictures,
                        &c,
                        players,
                        marks,
                        size,
                        "en",
                        "1split",
                        look,
                    );
                    let names: Vec<&str> = marks.iter().map(|m| m.name()).collect();
                    assert_eq!(v.marks, names);
                    assert_eq!(v.marks_line.is_some(), !marks.is_empty());
                    for row in &v.rows {
                        assert_eq!(row.marks.is_empty(), !row.me || marks.is_empty());
                    }
                }
            }
        }
    }
    let all = case(4, &BattleMark::ALL);
    for look in looks {
        pictures_of(
            &mut pictures,
            &all,
            4,
            &BattleMark::ALL,
            [1280, 720],
            "ja",
            "1split",
            look,
        );
    }
    for size in sizes {
        named_icons(&mut pictures, &all, size);
    }
    set_mode(true);
    for look in looks {
        let v = pictures_of(
            &mut pictures,
            &all,
            4,
            &BattleMark::ALL,
            [1280, 720],
            "en",
            "2combined",
            look,
        );
        assert!(!v.split);
    }
    set_mode(false);
    picture_marks_as(None);
    assert!(ddi_l10n::set_language("en"));
}
