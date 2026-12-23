//! Round A1's pictures of the local player's own battle marks on a
//! battle stage's results, offscreen on this machine's GPU in the game's
//! theme: both looks (chips and icons), with no mark, one and all four,
//! on the Stage and Stats tabs, at 1280×720, a phone held upright
//! (390×844) and sideways (844×390), with 4 and 11 players; Combined's
//! one table at 1280×720; the icons in Japanese at each size, and with
//! their names shown (the focus walk on them); these named ones at a
//! screen's own density too (2 on the desktop, 3 on a phone), with a short
//! name and with one that leaves the icons no room after it. Checked by the debug state; without a GPU
//! adapter (CI) only the pictures are skipped.
//!
//! `DDI_OFFSCREEN_PPM=<dir>` keeps them, named so the two looks of a case
//! sort together: `<players>-<marks>-<w>x<h>-<lang>-<mode>-<n><tab>-<look>.png`.

mod common;
use common::stage::{self, How, room, view};
use ddi_library::announcer::BattleMark;
use ddi_ui::Ui;
use ddi_ui::screens::results::{MarksLook, StageView, picture_marks_as};
use ddi_ui::state::room::{SharedRoom, StageOrder};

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
        let mut d = stage::detail(place, out);
        if i == 0 {
            (d.attacks, d.received, d.shocks) = (Some(4), Some(2), Some(0));
        }
        d
    });
    r.borrow_mut().set_stage_marks(stage.stage, marks.to_vec());
    (r, stage)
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
    picture_marks_as(Some(look));
    stage::opened(room, stage, size, lang, false)
}

/// The tabs the marks show on pictured (Stage and Stats; Combined has no
/// Stage tab: its one table is the Standings'), in `look`; the debug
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
    for (n, (tab, button)) in stage::TABS.iter().enumerate() {
        // Stage and Stats; Combined's table and Stats; never the Graphs.
        let shown = match *tab {
            "standings" => combined,
            "graphs" => false,
            _ => true,
        };
        if ui.actor(button).is_none() || !shown {
            continue;
        }
        stage::show_tab(&mut ui, &env, n, size, &tag);
        pictures.shot(&mut ui, size, &format!("{tag}-{n}{tab}-{look_tag}.png"));
    }
    view(&env)
}

/// The icons with their names: the focus walk on them, on the Stage tab.
fn named_icons(
    pictures: &mut common::gpu::Pictures,
    (room, stage): &(SharedRoom, StageOrder),
    size: [u32; 2],
    lang: &str,
    (density, tag): (u32, &str),
) {
    let (mut ui, env) = opened(room, stage, size, lang, MarksLook::Icons);
    ui.handle(ddi_ui::UiEvent::Resize {
        size: size.map(|v| v as f32),
        ratio: density as f32,
    });
    common::ui::frames(&mut ui, 0.5);
    let shot = size.map(|v| v * density);
    let rest = format!(
        "p04-m4-{}x{}-{lang}-1split-0stage-icons{tag}.png",
        size[0], size[1]
    );
    if density > 1 {
        pictures.shot(&mut ui, shot, &rest);
    }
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
        "p04-m4-{}x{}-{lang}-1split-0stage-icons{tag}-named.png",
        size[0], size[1]
    );
    pictures.shot(&mut ui, shot, &name);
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
    for marks in [&sets[1], &sets[2]] {
        let c = case(4, marks);
        for size in sizes {
            pictures_of(
                &mut pictures,
                &c,
                4,
                marks,
                size,
                "ja",
                "1split",
                MarksLook::Icons,
            );
        }
    }
    for size in sizes {
        for lang in ["en", "ja"] {
            named_icons(&mut pictures, &all, size, lang, (1, ""));
            let density = if size[0] == 1280 { 2 } else { 3 };
            named_icons(&mut pictures, &all, size, lang, (density, "-dense"));
            let long = match lang {
                "ja" => "とても長い名前のプレイヤーです",
                _ => "Saltglass Rook of the Juniper Drift Society",
            };
            all.0.borrow_mut().set_own_name(Some(long.into()));
            named_icons(&mut pictures, &all, size, lang, (density, "-dense-long"));
            all.0.borrow_mut().set_own_name(None);
        }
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
