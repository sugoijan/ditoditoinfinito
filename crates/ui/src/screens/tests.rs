//! The theme's screens with the plain look (they know nothing of
//! Infinito; `ddi-theme` runs them again in its own).

use std::rc::Rc;

use super::sample;
use super::test_kit::{env, top};
use super::{COMPACT, DESIGN, Env, SharedTheme};
use crate::look::Plain;
use crate::testing::Harness;
use crate::{PointerKind, TextMode};

fn select(size: [f32; 2], design: [f32; 2], reduced: bool) -> (Harness, SharedTheme) {
    let env = env();
    env.reduced_motion.set(reduced);
    let state = env.state.clone();
    let mut h = Harness::new(DESIGN, size, 1.0, TextMode::Mirror);
    h.ui.set_design(design);
    h.push(sample::select_screen(&env, None));
    h.run(0.5);
    (h, state)
}

fn tab(h: &mut Harness) {
    h.key("Tab", "Tab");
    h.run(0.1);
}

fn double_arrow(h: &mut Harness, code: &str) {
    h.key(code, code);
    h.run(0.08);
    h.key(code, code);
    h.run(0.2);
}

#[test]
fn every_arrow_moves_songs_on_a_single_tap_and_charts_on_a_double_tap() {
    for (key, song, chart) in [
        ("ArrowUp", "Into My Dream", "Medium 10"),
        ("ArrowLeft", "Into My Dream", "Medium 10"),
        ("ArrowDown", "Sweeteners", "Challenge 16"),
        ("ArrowRight", "Sweeteners", "Challenge 16"),
    ] {
        let (mut h, s) = select([1280.0, 720.0], DESIGN, true);
        h.key(key, key);
        h.run(0.1);
        assert_eq!(s.borrow().song, "Some Things Must", "wait for a second tap");
        h.run_on_demand(0.5);
        assert_eq!(s.borrow().song, song, "{key}");
        assert_eq!(
            s.borrow().preferred,
            "Hard",
            "single taps keep the difficulty"
        );

        let (mut h, s) = select([1280.0, 720.0], DESIGN, true);
        double_arrow(&mut h, key);
        assert_eq!(s.borrow().chart.as_deref(), Some(chart), "{key}");
        h.run_on_demand(0.6);
        assert_eq!(
            s.borrow().song,
            "Some Things Must",
            "a double tap never moves songs"
        );
        assert_eq!(s.borrow().chart.as_deref(), Some(chart));
    }
}

#[test]
fn held_arrows_scroll_songs_and_never_change_difficulty() {
    for key in ["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"] {
        let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
        h.key_down(key, key);
        h.run(0.8);
        h.key_up(key, key);
        assert_eq!(s.borrow().preferred, "Hard", "{key}");
        assert_ne!(s.borrow().song, "Some Things Must", "{key}");
    }
}

#[test]
fn pads_double_tap_all_four_directions_without_moving_the_song() {
    use crate::MenuAction::{Down, Left, Right, Up};
    for (action, chart) in [
        (Up, "Medium 10"),
        (Left, "Medium 10"),
        (Down, "Challenge 16"),
        (Right, "Challenge 16"),
    ] {
        let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
        h.pad(action, true);
        h.pad(action, false);
        h.run(0.08);
        h.pad(action, true);
        h.pad(action, false);
        h.run(0.5);
        assert_eq!(s.borrow().song, "Some Things Must");
        assert_eq!(s.borrow().chart.as_deref(), Some(chart));
    }
}

#[test]
fn mixed_directions_are_separate_moves_and_other_inputs_cancel_a_pending_tap() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    h.key("ArrowDown", "ArrowDown");
    h.run(0.08);
    h.key("ArrowRight", "ArrowRight");
    let after = s.borrow().song.clone();
    assert_ne!(
        after, "Some Things Must",
        "different directions commit both moves"
    );
    h.key("Slash", "/");
    h.run(0.5);
    assert_eq!(
        s.borrow().song,
        after,
        "search cancels provisional navigation"
    );
    assert_eq!(s.borrow().preferred, "Hard");
}

#[test]
fn slow_taps_and_taps_from_different_devices_do_not_change_difficulty() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    h.key("ArrowLeft", "ArrowLeft");
    h.run(0.4);
    h.key("ArrowLeft", "ArrowLeft");
    h.run(0.4);
    assert_eq!(s.borrow().song, "Beatucada");
    assert_eq!(s.borrow().preferred, "Hard");

    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    h.key("ArrowLeft", "ArrowLeft");
    h.run(0.08);
    h.pad(crate::MenuAction::Left, true);
    h.pad(crate::MenuAction::Left, false);
    h.run(0.4);
    assert_eq!(s.borrow().song, "Beatucada");
    assert_eq!(s.borrow().preferred, "Hard");
}

#[test]
fn choosing_a_chart_by_pointer_cancels_a_pending_song_move() {
    for kind in [PointerKind::Mouse, PointerKind::Touch] {
        let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
        h.key("ArrowRight", "ArrowRight");
        h.tap(kind, "Chart2");
        h.run(0.6);
        assert_eq!(s.borrow().song, "Some Things Must");
        assert_eq!(s.borrow().chart.as_deref(), Some("Medium 10"));
    }
}

#[test]
fn song_select_starts_on_the_song_and_its_preferred_chart() {
    let (h, s) = select([1280.0, 720.0], DESIGN, false);
    let s = s.borrow();
    assert_eq!(s.screen, "select");
    assert_eq!(s.song, "Some Things Must");
    assert_eq!(s.style, "Single");
    assert_eq!(s.chart.as_deref(), Some("Hard 13"));
    assert_eq!(s.ladder.len(), 5);
    assert!(!s.greyed);
    assert_eq!(
        s.backdrop.as_deref(),
        Some("songs/some-things-must/sevish-bg.png")
    );
    // Every style shown, lit with its count for this song.
    assert_eq!(
        s.style_counts,
        [
            ("Single".to_string(), 5),
            ("Double".to_string(), 1),
            ("Pump single".to_string(), 6),
            ("Pump half-double".to_string(), 0),
            ("Pump double".to_string(), 2),
        ]
    );
    assert!(s.hints.iter().any(|t| t == "ENTER Play"), "{:?}", s.hints);
    assert!(h.texts().iter().any(|t| t == "Some Things Must"));
}

#[test]
fn changing_style_keeps_the_difficulty_or_the_closest() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    // Double has only a Beginner: the closest to Hard.
    tab(&mut h);
    assert_eq!(s.borrow().style, "Double");
    assert_eq!(s.borrow().chart.as_deref(), Some("Beginner 2"));
    // The player's choice is still Hard: Pump single has one.
    tab(&mut h);
    assert_eq!(s.borrow().style, "Pump single");
    assert_eq!(s.borrow().chart.as_deref(), Some("Hard 16"));
    // Half-double has nothing here: Tab skips to the next lit style.
    tab(&mut h);
    assert_eq!(s.borrow().style, "Pump double");
    assert_eq!(s.borrow().chart.as_deref(), Some("Hard 17"));
    // Double Left picks Medium, which becomes the choice kept.
    double_arrow(&mut h, "ArrowLeft");
    h.run(0.1);
    assert_eq!(s.borrow().chart.as_deref(), Some("Medium 11"));
    assert_eq!(s.borrow().preferred, "Medium");
    tab(&mut h);
    assert_eq!(s.borrow().style, "Single");
    assert_eq!(s.borrow().chart.as_deref(), Some("Medium 10"));
}

#[test]
fn songs_without_charts_in_the_style_are_greyed_not_hidden() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    let items = s.borrow().items;
    assert_eq!(
        s.borrow().greyed_rows,
        0,
        "every song nearby has Single charts"
    );
    // Pump double: three of the bundled songs have none.
    for _ in 0..3 {
        tab(&mut h);
    }
    assert_eq!(s.borrow().style, "Pump double");
    assert_eq!(s.borrow().items, items, "no song is hidden");
    assert!(s.borrow().greyed_rows > 0);
    // Onto Into My Dream (no pump double): still selectable, greyed,
    // a message for the ladder.
    h.key("ArrowUp", "ArrowUp");
    h.run(0.5);
    let st = s.borrow();
    assert_eq!(st.song, "Into My Dream");
    assert!(st.greyed);
    assert_eq!(st.chart, None);
    assert!(st.ladder.is_empty());
    assert!(
        !st.hints.iter().any(|t| t == "ENTER Play"),
        "{:?}",
        st.hints
    );
    drop(st);
    assert!(
        h.texts()
            .iter()
            .any(|t| t == "No Pump double charts for this song.")
    );
}

#[test]
fn packs_open_and_close() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    let items = s.borrow().items;
    // Activate the pack header to close it (Back now leaves the screen).
    for _ in 0..3 {
        h.key("ArrowUp", "ArrowUp");
        h.run(0.5);
    }
    h.key("Enter", "Enter");
    h.run(0.5);
    assert_eq!(s.borrow().closed.len(), 6);
    assert!(s.borrow().closed.contains(&"Bundled songs".into()));
    assert_eq!(s.borrow().items, items - 4);
    assert_eq!(s.borrow().header.as_deref(), Some("Bundled songs"));
    // Start on the header opens it again.
    h.key("Enter", "Enter");
    h.run(0.5);
    assert_eq!(s.borrow().closed.len(), 5);
    assert!(!s.borrow().closed.contains(&"Bundled songs".into()));
    assert_eq!(s.borrow().items, items);
    // Down into another pack's header, Start opens it and closes the previous pack.
    for _ in 0..5 {
        h.key("ArrowDown", "ArrowDown");
        h.run(0.3);
    }
    h.run(0.5);
    assert_eq!(s.borrow().header.as_deref(), Some("Arrow Basics"));
    h.key("Enter", "Enter");
    h.run(0.5);
    assert_eq!(s.borrow().closed.len(), 5);
    assert!(s.borrow().closed.contains(&"Bundled songs".into()));
    assert!(!s.borrow().closed.contains(&"Arrow Basics".into()));
}

/// Where the wheel's row titled `title` shows (its top), if one does.
fn row_top(h: &Harness, title: &str) -> Option<f32> {
    (0..64).find_map(|k| {
        let name = format!("Wheel#{k}");
        let mut row = h.ui.actor(&name)?.clone();
        let shown = crate::widgets::part(&mut row, "Title")
            .is_some_and(|t| matches!(&t.kind, ddi_actor::Kind::Text(t) if t.text() == title));
        (row.visible && shown).then(|| h.ui.bounds(&name).map(|b| b[1]))?
    })
}

/// A pack opened while the wheel still moves to its header (Down, then
/// Start at once) keeps the header where it shows, and the wheel glides
/// on to the line from there: nothing jumps.
#[test]
fn a_pack_opened_mid_glide_keeps_its_header_in_place() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    // The selected song's row on the wheel's line.
    let line = row_top(&h, "Some Things Must").expect("the song's row");
    h.key("ArrowDown", "ArrowDown");
    h.run(0.6);
    // Start while the tap is still provisional: it commits the tap, then
    // opens the pack.
    h.key("ArrowDown", "ArrowDown");
    h.run(0.1);
    let before = row_top(&h, "Arrow Basics").expect("the header's row");
    assert!(before - line > 10.0, "still on its way: {before} to {line}");
    h.key("Enter", "Enter");
    h.frame(1.0 / 60.0);
    assert_eq!(s.borrow().header.as_deref(), Some("Arrow Basics"));
    assert!(!s.borrow().closed.contains(&"Arrow Basics".into()));
    let after = row_top(&h, "Arrow Basics").expect("the header's row");
    assert!(
        (after - before).abs() < (before - line) / 2.0,
        "from {before} to {after} in a frame (the line at {line})"
    );
    h.run(1.0);
    let settled = row_top(&h, "Arrow Basics").expect("the header's row");
    assert!((settled - line).abs() < 1.0, "{settled} on the line {line}");
}

/// Enter ends the search's typing for the field too: emptied and left
/// with Enter, it shows its placeholder again (it went on believing it
/// was typed into, and hid it).
#[test]
fn enter_leaves_the_search_field_at_rest_with_its_placeholder() {
    let hint = String::from(ddi_l10n::msg::select::search_placeholder());
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    assert!(h.texts().contains(&hint), "at open: {:?}", h.texts());
    h.key("Slash", "/");
    h.sync("Swe", [3, 3], None);
    h.run(0.1);
    assert!(!h.texts().contains(&hint), "typed");
    h.sync("", [0, 0], None);
    h.run(0.1);
    h.key("Enter", "Enter");
    h.run(0.3);
    assert!(h.ui.text_field().is_none(), "typing ended");
    assert_eq!(s.borrow().search, "");
    assert!(h.texts().contains(&hint), "after Enter: {:?}", h.texts());
}

#[test]
fn search_filters_the_wheel_and_never_shows_its_popup_while_composing() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    h.key("Slash", "/");
    h.run(0.1);
    assert!(h.ui.text_field().is_some(), "typing");
    assert!(
        s.borrow()
            .hints
            .iter()
            .any(|t| t.contains("kana and romaji"))
    );
    // Composing: no popup, whatever the suggestions.
    h.sync("Swe", [3, 3], Some([0, 3]));
    h.run(0.1);
    assert!(!s.borrow().popup);
    // Committed: the popup and the wheel's matches.
    h.sync("Swe", [3, 3], None);
    h.run(0.1);
    assert!(s.borrow().popup, "{:?}", s.borrow().suggestions);
    assert!(s.borrow().suggestions.iter().any(|t| t == "Sweeteners"));
    assert_eq!(s.borrow().matches, 1);
    assert_eq!(s.borrow().items, 2, "the pack's header and the song");
    assert_eq!(s.borrow().song, "Sweeteners");
    // Composing again closes it.
    h.sync("Swee", [4, 4], Some([3, 4]));
    h.run(0.1);
    assert!(!s.borrow().popup);
    // Step artists are searched too; kana match romaji.
    h.sync("YOSEFU", [6, 6], None);
    h.run(0.1);
    assert_eq!(s.borrow().matches, 2);
    h.sync("hoshizora", [9, 9], None);
    h.run(0.1);
    assert!(s.borrow().matches >= 1);
    assert!(s.borrow().song.contains("ほしぞら"), "{}", s.borrow().song);
    // Escape closes the popup and stops typing; Clear removes the filter.
    h.key("Escape", "Escape");
    h.key("Escape", "Escape");
    h.run(0.1);
    assert!(h.ui.text_field().is_none());
    h.tap(PointerKind::Mouse, "ClearSearch");
    h.run(0.3);
    assert_eq!(s.borrow().search, "");
    let data = sample::select();
    let pack = &data
        .songs
        .iter()
        .find(|song| song.title == s.borrow().song)
        .unwrap()
        .pack;
    let songs = data.songs.iter().filter(|song| &song.pack == pack).count();
    assert_eq!(s.borrow().items, songs + 6);
    assert_eq!(s.borrow().closed.len(), 5);
}

/// The suggestions open under the search as large as it is drawn, as wide
/// and in line with it, on the screen; a tap on one takes that one.
#[test]
fn the_suggestions_are_as_large_as_the_search_they_open_under() {
    for (size, design) in [
        ([390.0, 844.0], COMPACT),
        ([844.0, 390.0], COMPACT),
        ([1280.0, 720.0], DESIGN),
    ] {
        let (mut h, s) = select(size, design, false);
        h.key("Slash", "/");
        h.run(0.1);
        h.sync("s", [1, 1], None);
        h.run(0.1);
        let rect = |h: &Harness, name: &str| h.ui.bounds(name).expect(name);
        let shown = s.borrow().suggestions.clone();
        assert!(shown.len() > 2, "{size:?}: {shown:?}");
        let [left, top, right, mut end] = rect(&h, "Search");
        let row = (end - top) * 0.85;
        for i in 0..shown.len() {
            let r = rect(&h, &format!("Search.Item{i}"));
            let line = [r[0] - left, r[2] - right, r[1] - end, r[3] - r[1] - row];
            let near = line.map(|d| d.abs() < 4.0);
            assert_eq!(near, [true; 4], "{size:?}: row {i} {r:?}, {line:?}");
            end = r[3];
        }
        assert!(end <= h.ui.viewport().screen.height, "{size:?}: {end}");
        h.tap(PointerKind::Touch, "Search.Item1");
        h.run(0.1);
        assert_eq!(s.borrow().search, shown[1], "{size:?}");
    }
}

/// The suggestions the state names are the popup's rows: two where there
/// is room for two under the search, and none once the popup has closed.
#[test]
fn the_state_names_the_suggestions_the_popup_shows() {
    let low = [1280.0, 154.0];
    let (mut h, s) = select(low, low, false);
    h.key("Slash", "/");
    h.run(0.1);
    h.sync("s", [1, 1], None);
    h.run(0.1);
    let named = s.borrow().suggestions.clone();
    let rows = (0..6).filter(|i| h.ui.bounds(&format!("Search.Item{i}")).is_some());
    assert_eq!((named.len(), rows.count()), (2, 2), "{named:?}");
    h.tap(PointerKind::Touch, "Search.Item1");
    h.run(0.1);
    assert_eq!(s.borrow().search, named[1]);
    assert_eq!(s.borrow().suggestions, [""; 0]);
}

#[test]
fn results_and_options_come_and_go() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    h.key("Enter", "Enter");
    // Song select leaves first, then the results come in and settle.
    h.run(0.9);
    assert_eq!(s.borrow().screen, "results");
    assert_eq!(s.borrow().panels, "Overview");
    assert!(
        h.texts().iter().any(|t| t.contains("96.77")),
        "{:?}",
        h.texts()
    );
    // Left and Right move along the bar's buttons: Retry, Song list.
    h.key("ArrowLeft", "ArrowLeft");
    assert_eq!(h.ui.focused(), Some("Retry"));
    h.key("ArrowRight", "ArrowRight");
    assert_eq!(h.ui.focused(), Some("SongList"));
    assert_eq!(s.borrow().panels, "Overview");
    h.tap(PointerKind::Mouse, "OffsetUp");
    h.run(0.1);
    assert_eq!(s.borrow().song_offset, 1);
    h.tap(PointerKind::Mouse, "SongList");
    h.run(0.5);
    assert_eq!(s.borrow().screen, "select");
    // Start goes back to the songs (Song list has focus when results come
    // in), once they have settled; R retries; Backspace goes back.
    h.key("Enter", "Enter");
    h.run(0.9);
    assert_eq!(s.borrow().screen, "results");
    h.key("Enter", "Enter");
    h.run(0.5);
    assert_eq!(s.borrow().screen, "select");
    h.key("Enter", "Enter");
    h.run(0.9);
    h.key("KeyR", "r");
    h.run(0.2);
    assert_eq!(s.borrow().status, "retry");
    assert_eq!(s.borrow().screen, "results");
    h.key("Backspace", "Backspace");
    h.run(0.5);
    assert_eq!(s.borrow().screen, "select");
    // The footer's Settings link: its home, then its first section.
    crate::screens::options::forget_last_section();
    h.tap(PointerKind::Mouse, "Link.Options");
    h.run(0.5);
    assert_eq!(s.borrow().screen, "options");
    assert_eq!(s.borrow().options_view, "home");
    assert_eq!(s.borrow().section, "Gameplay");
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(s.borrow().options_view, "section");
    assert_eq!(s.borrow().option, "Speed");
    assert_eq!(s.borrow().value, "×2.5");
    h.key("NumpadAdd", "+");
    assert_eq!(s.borrow().value, "×2.75");
    h.key("ArrowRight", "ArrowRight");
    assert_eq!(s.borrow().option, "Reverse");
    h.key("NumpadAdd", "+");
    assert_eq!(s.borrow().value, "On");
    h.key("Tab", "Tab");
    assert_eq!(s.borrow().section, "Look");
    // Back to the home, on Look's tile; Back again leaves.
    h.key("Escape", "Escape");
    h.run(0.3);
    assert_eq!(s.borrow().options_view, "home");
    assert_eq!(s.borrow().section, "Look");
    assert_eq!(h.ui.focused(), Some("Tile1"));
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(s.borrow().screen, "select");
}

#[test]
fn a_small_window_gets_the_compact_layout() {
    let (mut h, s) = select([844.0, 390.0], COMPACT, false);
    assert!(s.borrow().compact);
    assert!(s.borrow().hints.is_empty(), "no key hints on a phone");
    assert!(
        h.texts().iter().any(|t| t == "PLAY HARD 13"),
        "{:?}",
        h.texts()
    );
    assert!(h.ui.bounds("Chart4").is_some());
    // A chart button picks, the style button moves on.
    h.tap(PointerKind::Touch, "Chart2");
    h.run(0.2);
    assert_eq!(s.borrow().chart.as_deref(), Some("Medium 10"));
    h.tap(PointerKind::Touch, "StyleButton");
    h.run(0.2);
    assert_eq!(s.borrow().style, "Double");
    // Larger again: the full layout.
    h.ui.set_design(DESIGN);
    h.send(crate::UiEvent::Resize {
        size: [1280.0, 720.0],
        ratio: 1.0,
    });
    h.run(0.3);
    assert!(!s.borrow().compact);
    assert_eq!(s.borrow().style, "Double");
}

#[test]
fn the_compact_threshold() {
    let p = Plain;
    assert_eq!(super::design_for(&p, [844.0, 390.0]), COMPACT);
    assert_eq!(super::design_for(&p, [932.0, 430.0]), COMPACT);
    assert_eq!(super::design_for(&p, [1024.0, 600.0]), DESIGN);
}

// Cases from the step 5 review (its probes, kept).

use super::data::{ChartEntry, SelectData, SongEntry, StyleDef};
use super::select::{OpenFn, PlayFn, SelectScreen};
use ddi_chart::Difficulty;

/// Song select whose Start records what it would play.
fn recording(data: SelectData, size: [f32; 2], design: [f32; 2]) -> (Harness, SharedTheme) {
    let env = env();
    let state = env.state.clone();
    let mut h = Harness::new(DESIGN, size, 1.0, TextMode::Mirror);
    h.ui.set_design(design);
    let play: PlayFn = Rc::new(|song, chart, env: &Env, _| {
        env.state.borrow_mut().status = format!(
            "PLAYED {} {:?} {}",
            song.title, chart.difficulty, chart.meter
        );
    });
    let open: OpenFn = Rc::new(|_, _| {});
    h.push(SelectScreen::new(
        env,
        data,
        Some("some-things-must"),
        play,
        open,
    ));
    h.run(0.5);
    (h, state)
}

#[test]
fn the_chart_buttons_pick_and_light_what_they_show() {
    let (mut h, s) = recording(sample::select(), [1280.0, 720.0], DESIGN);
    // Pump single: six charts, all shown at 720 high, Hard 16 picked.
    tab(&mut h);
    tab(&mut h);
    h.run(0.3);
    assert_eq!(s.borrow().chart.as_deref(), Some("Hard 16"));
    for k in 0..6 {
        assert!(h.ui.bounds(&format!("Chart{k}")).is_some(), "button {k}");
    }
    // The first button is Beginner 1; the fifth (Hard) is the pick.
    h.tap(PointerKind::Mouse, "Chart0");
    h.run(0.2);
    assert_eq!(s.borrow().chart.as_deref(), Some("Beginner 1"));
    h.tap(PointerKind::Mouse, "Chart4");
    h.run(0.2);
    assert_eq!(s.borrow().chart.as_deref(), Some("Hard 16"));
    // A tap on the picked button plays it.
    h.tap(PointerKind::Mouse, "Chart4");
    h.run(0.2);
    assert_eq!(s.borrow().status, "PLAYED Some Things Must Hard 16");
}

/// Round DB: a phone's singleplayer row of chart buttons has a place per
/// chart, as a room's and the wide side's have (five at least, eight at
/// most, narrower buttons for more than five): one, five and eight
/// charts, both ways up; every button inside the screen, none
/// overlapping, and a tap on the right-most chooses it with nothing moving
/// (five slid with the chart chosen before).
#[test]
fn a_phones_chart_row_keeps_a_place_per_chart() {
    let with = |n: usize| {
        let mut d = sample::select();
        let song = d.songs.iter_mut().find(|s| s.id == "some-things-must").unwrap();
        let names = [
            Difficulty::Beginner,
            Difficulty::Easy,
            Difficulty::Medium,
            Difficulty::Hard,
            Difficulty::Challenge,
        ];
        song.charts = (0..n)
            .map(|k| ChartEntry {
                style: "dance-single".into(),
                difficulty: *names.get(k).unwrap_or(&Difficulty::Edit),
                meter: 2 + 2 * k as u32,
                notes: 300,
                index: k,
                ..ChartEntry::default()
            })
            .collect();
        d.style = Some("dance-single".into());
        d
    };
    let places = |h: &Harness| -> Vec<[f32; 4]> { (0..9).filter_map(|k| h.ui.bounds(&format!("Chart{k}"))).collect() };
    for size in [[844.0, 390.0], [390.0, 844.0]] {
        let mut widths = Vec::new();
        for n in [1, 5, 8] {
            let (mut h, s) = recording(with(n), size, COMPACT);
            h.run(0.3);
            assert!(s.borrow().compact);
            let before = places(&h);
            assert_eq!(before.len(), n, "{size:?}: a place per chart");
            let width = h.ui.viewport().screen.width;
            for b in &before {
                assert!(b[0] >= 0.0 && b[2] <= width, "{size:?} {n}: {b:?} of {width}");
            }
            for pair in before.windows(2) {
                assert!(pair[0][2] <= pair[1][0], "{size:?} {n}: {pair:?}");
            }
            widths.push(before[0][2] - before[0][0]);
            let last = format!("Chart{}", n - 1);
            h.tap(PointerKind::Touch, &last);
            h.run(0.3);
            assert_eq!(places(&h), before, "{size:?} {n}: the tap moved the row");
            let name = ["Beginner", "Easy", "Medium", "Hard", "Challenge"].get(n - 1).unwrap_or(&"Edit");
            assert_eq!(s.borrow().chart.as_deref(), Some(format!("{name} {}", 2 * n).as_str()), "{size:?} {n}");
        }
        // One and five charts share five places; eight are narrower.
        assert_eq!(widths[0], widths[1], "{size:?}");
        assert!(widths[2] < widths[1], "{size:?}: {widths:?}");
    }
}

/// A named chart that is a version keeps its source's name, and the
/// buttons naming it add the version's mark, so that the two read apart.
#[test]
fn a_named_version_is_named_with_its_version() {
    ddi_l10n::set_language("en");
    let mut c = ChartEntry {
        difficulty: Difficulty::Edit,
        name: "My edit".into(),
        ..ChartEntry::default()
    };
    assert_eq!(&*super::select::chart_text(&c, "MY EDIT 7"), "MY EDIT 7");
    c.version = Some(ddi_chart::simplify::Kind::WithoutOnigiri);
    assert_eq!(
        &*super::select::chart_text(&c, "MY EDIT 7"),
        "MY EDIT 7 · Without onigiri"
    );
    // An unnamed version is marked by the ladder's line instead.
    c.name.clear();
    assert_eq!(&*super::select::chart_text(&c, "EDIT 7"), "EDIT 7");
}

/// A generated (assisted) version is marked where its chart is picked: in
/// the chosen chart's lines, and on a phone on Play, as its results
/// mark it (its button's dot is the theme's, `ddi-theme`'s tests).
#[test]
fn generated_versions_are_marked_where_they_are_picked() {
    let mut d = sample::select();
    for song in &mut d.songs {
        for c in &mut song.charts {
            if c.difficulty == Difficulty::Hard {
                c.version = Some(ddi_chart::simplify::Kind::WithoutCenter);
            }
        }
    }
    let text = |a: &mut ddi_actor::Actor, p: &str| match &crate::widgets::part(a, p)?.kind {
        ddi_actor::Kind::Text(t) => Some(t.text().to_string()),
        _ => None,
    };
    let (mut h, s) = recording(d.clone(), [1280.0, 720.0], DESIGN);
    h.run(0.3);
    assert!(
        s.borrow()
            .chart
            .as_deref()
            .is_some_and(|c| c.starts_with("Hard"))
    );
    assert!(
        s.borrow()
            .ladder
            .iter()
            .any(|c| c.ends_with(" (without-center)"))
    );
    // The chosen chart's lines say its version.
    assert!(h.texts().iter().any(|t| t == "Without center"), "{:?}", h.texts());
    let compact_label = |d: SelectData| {
        let (mut h, s) = recording(d, [844.0, 390.0], COMPACT);
        h.run(0.3);
        assert!(s.borrow().compact);
        let mut play = h.ui.actor("Play").unwrap().clone();
        text(&mut play, "Label").unwrap()
    };
    let label = compact_label(d.clone());
    assert!(
        label.starts_with("PLAY HARD") && label.ends_with(" · ASSIST"),
        "{label}"
    );
    // A conversion is marked in the list, but its plays are not assisted.
    for song in &mut d.songs {
        for c in &mut song.charts {
            if c.difficulty == Difficulty::Hard {
                c.version = Some(ddi_chart::simplify::Kind::FromPumpSingle);
            }
        }
    }
    let (mut h, s) = recording(d.clone(), [1280.0, 720.0], DESIGN);
    h.run(0.3);
    assert!(
        s.borrow()
            .ladder
            .iter()
            .any(|c| c.ends_with(" (from-pump-single)"))
    );
    assert!(h.texts().iter().any(|t| t == "From Pump single"), "{:?}", h.texts());
    let label = compact_label(d);
    assert!(
        label.starts_with("PLAY HARD") && !label.contains("ASSIST"),
        "{label}"
    );
}

#[test]
fn song_select_shows_a_pointer_over_songs_and_a_text_cursor_over_the_search() {
    use crate::UiRequest;
    use crate::request::Cursor;
    let cursor = |requests: Vec<UiRequest>| {
        requests.into_iter().rev().find_map(|r| match r {
            UiRequest::SetCursor(c) => Some(c),
            _ => None,
        })
    };
    let (mut h, _) = recording(sample::select(), [1280.0, 720.0], DESIGN);
    h.run(0.3);
    let row = (0..12)
        .map(|k| format!("Wheel#{k}"))
        .find(|n| h.ui.bounds(n).is_some_and(|b| b[3] > b[1]))
        .unwrap();
    assert_eq!(cursor(h.hover(h.centre(&row))), Some(Cursor::Pointer));
    assert_eq!(cursor(h.hover(h.centre("Search"))), Some(Cursor::Text));
    assert_eq!(
        cursor(h.hover(h.centre("Chart0"))),
        Some(Cursor::Pointer)
    );
}

#[test]
fn start_acts_on_the_song_moved_to_in_the_same_poll() {
    let (mut h, s) = recording(sample::select(), [1280.0, 720.0], DESIGN);
    h.key("ArrowUp", "ArrowUp");
    h.key("Enter", "Enter");
    assert_eq!(s.borrow().status, "PLAYED Into My Dream Hard 12");
    let (mut h, s) = recording(sample::select(), [1280.0, 720.0], DESIGN);
    h.pad(crate::MenuAction::Up, true);
    h.pad(crate::MenuAction::Start, true);
    assert_eq!(s.borrow().status, "PLAYED Into My Dream Hard 12");
    // After quiet, double Left changes the chart of the song moved to.
    let (mut h, s) = recording(sample::select(), [1280.0, 720.0], DESIGN);
    h.key("ArrowDown", "ArrowDown");
    h.run(0.5);
    double_arrow(&mut h, "ArrowLeft");
    assert_eq!(s.borrow().song, "Sweeteners");
    assert_eq!(s.borrow().chart.as_deref(), Some("Medium 10"));
}

#[test]
fn enter_in_the_search_goes_to_the_song_selected() {
    let (mut h, s) = recording(sample::select(), [1280.0, 720.0], DESIGN);
    h.key("Slash", "/");
    h.sync("a", [1, 1], None);
    h.run(0.1);
    h.key("Escape", "Escape");
    for _ in 0..3 {
        h.key("ArrowDown", "ArrowDown");
        h.run(0.3);
    }
    let song = s.borrow().song.clone();
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(s.borrow().song, song);
    assert!(h.ui.text_field().is_none());
}

#[test]
fn escape_from_the_search_gives_the_focus_back() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    assert_eq!(h.ui.focused(), Some("Wheel"));
    h.key("Slash", "/");
    h.sync("Swe", [3, 3], None);
    h.run(0.1);
    assert_eq!(h.ui.focused(), Some("Search"));
    assert!(s.borrow().popup);
    // The first Escape closes the popup, still typing in the field.
    h.key("Escape", "Escape");
    h.run(0.1);
    assert!(h.ui.text_field().is_some());
    assert_eq!(h.ui.focused(), Some("Search"));
    // The next stops typing: the field is left for the wheel.
    h.key("Escape", "Escape");
    h.run(0.1);
    assert!(h.ui.text_field().is_none());
    assert_eq!(h.ui.focused(), Some("Wheel"));
    assert_eq!(s.borrow().search, "Swe", "the filter stays");
    // A press elsewhere leaves the field too.
    h.key("Slash", "/");
    h.run(0.1);
    assert_eq!(h.ui.focused(), Some("Search"));
    h.send(crate::UiEvent::Text(crate::event::TextEvent::Blurred));
    h.run(0.1);
    assert!(h.ui.text_field().is_none());
    assert_eq!(h.ui.focused(), Some("Wheel"));
}

#[test]
fn the_pick_survives_a_new_layout() {
    let (mut h, s) = recording(sample::select(), [1280.0, 720.0], DESIGN);
    tab(&mut h);
    tab(&mut h);
    double_arrow(&mut h, "ArrowLeft");
    h.run(0.1);
    assert_eq!(s.borrow().chart.as_deref(), Some("Medium 10"));
    h.send(crate::UiEvent::Resize {
        size: [1200.0, 700.0],
        ratio: 1.0,
    });
    h.run(0.3);
    assert_eq!(s.borrow().chart.as_deref(), Some("Medium 10"));
    h.ui.set_design(COMPACT);
    h.send(crate::UiEvent::Resize {
        size: [844.0, 390.0],
        ratio: 1.0,
    });
    h.run(0.3);
    assert!(s.borrow().compact);
    assert_eq!(s.borrow().chart.as_deref(), Some("Medium 10"));
}

#[test]
fn clearing_a_search_opens_the_shown_songs_pack() {
    let (mut h, s) = recording(sample::select(), [1280.0, 720.0], DESIGN);
    // Close Bundled songs through its header.
    for _ in 0..3 {
        h.key("ArrowUp", "ArrowUp");
        h.run(0.5);
    }
    h.key("Enter", "Enter");
    h.run(0.5);
    h.key("Slash", "/");
    h.sync("Swe", [3, 3], None);
    h.run(0.3);
    assert_eq!(s.borrow().song, "Sweeteners");
    for _ in 0..3 {
        if h.ui.text_field().is_some() {
            h.key("Escape", "Escape");
        }
    }
    h.run(0.1);
    assert!(
        s.borrow().hints.iter().any(|t| t == "ESC Start menu"),
        "{:?}",
        s.borrow().hints
    );
    h.tap(PointerKind::Mouse, "ClearSearch");
    h.run(0.5);
    let st = s.borrow();
    assert_eq!(st.search, "");
    assert_eq!(st.song, "Sweeteners");
    assert_eq!(st.closed.len(), 5);
    assert!(!st.closed.contains(&"Bundled songs".into()));
    assert_eq!(st.header, None);
}

#[test]
fn a_header_during_a_search_keeps_its_state() {
    let (mut h, s) = recording(sample::select(), [1280.0, 720.0], DESIGN);
    h.key("Slash", "/");
    h.sync("Swe", [3, 3], None);
    h.run(0.2);
    h.key("Escape", "Escape");
    h.key("Escape", "Escape");
    h.key("ArrowUp", "ArrowUp");
    h.run(0.3);
    assert!(s.borrow().header.is_some());
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(s.borrow().closed.len(), 5);
    assert_eq!(s.borrow().items, 2);
}

#[test]
fn the_compact_field_hides_when_typing_stops() {
    let (mut h, _) = recording(sample::select(), [844.0, 390.0], COMPACT);
    assert!(!h.actor("Search").visible);
    h.tap(PointerKind::Touch, "SearchIcon");
    h.run(0.2);
    assert!(h.actor("Search").visible);
    h.key("Escape", "Escape");
    h.run(0.2);
    assert!(h.ui.text_field().is_none());
    assert!(!h.actor("Search").visible);
    // Typed, then cleared.
    h.tap(PointerKind::Touch, "SearchIcon");
    h.sync("Swe", [3, 3], None);
    h.run(0.2);
    h.key("Escape", "Escape");
    h.key("Escape", "Escape");
    h.run(0.1);
    assert!(h.actor("Search").visible, "it holds text");
    h.tap(PointerKind::Touch, "ClearSearch");
    h.run(0.1);
    assert!(!h.actor("Search").visible);
}

fn song(id: &str, charts: Vec<ChartEntry>) -> SongEntry {
    SongEntry {
        id: id.into(),
        title: id.into(),
        artist: "x".into(),
        pack: Some("P".into()),
        bpm_text: "120".into(),
        length: 100.0,
        charts,
        ..Default::default()
    }
}

#[test]
fn a_small_library_is_one_list_without_packs() {
    let data = |n: usize| SelectData {
        styles: sample::styles(),
        songs: (0..n)
            .map(|i| SongEntry {
                pack: Some(format!("Pack {}", i % 2)),
                ..song(&format!("s{i}"), vec![])
            })
            .collect(),
        ..Default::default()
    };
    // Nine songs in two packs: the nine, no headers, none closed away.
    let (mut h, s, _, _) = shelled(data(9), None);
    h.run(0.3);
    assert_eq!(s.borrow().items, 9);
    assert_eq!(s.borrow().header, None);
    for _ in 0..9 {
        h.key("ArrowDown", "ArrowDown");
        h.run(0.1);
        assert_eq!(s.borrow().header, None);
    }
    // Ten: by pack, under their headers.
    let (mut h, s, _, _) = shelled(data(10), None);
    h.run(0.3);
    assert!(s.borrow().items < 10 + 2, "a pack closed");
    h.key("Home", "Home");
    for _ in 0..12 {
        if s.borrow().header.is_some() {
            break;
        }
        h.key("ArrowDown", "ArrowDown");
        h.run(0.1);
    }
    assert!(s.borrow().header.is_some());
}

#[test]
fn empty_and_tiny_libraries_take_every_key() {
    let style = || StyleDef {
        id: "s".into(),
        name: "S".into(),
    };
    let chart = ChartEntry {
        style: "s".into(),
        difficulty: Difficulty::Easy,
        meter: 3,
        notes: 100,
        credit: "c".into(),
        ..Default::default()
    };
    for data in [
        SelectData::default(),
        SelectData {
            styles: vec![style()],
            ..Default::default()
        },
        SelectData {
            songs: vec![song("a", vec![])],
            ..Default::default()
        },
        SelectData {
            styles: vec![style()],
            songs: vec![song("a", vec![chart.clone()])],
            ..Default::default()
        },
    ] {
        for (size, design) in [([1280.0, 720.0], DESIGN), ([844.0, 390.0], COMPACT)] {
            let (mut h, _) = recording(data.clone(), size, design);
            for (c, k) in [
                ("Enter", "Enter"),
                ("Tab", "Tab"),
                ("ArrowLeft", "ArrowLeft"),
                ("ArrowRight", "ArrowRight"),
                ("ArrowUp", "ArrowUp"),
                ("ArrowDown", "ArrowDown"),
                ("Escape", "Escape"),
                ("Escape", "Escape"),
            ] {
                h.key(c, k);
                h.run(0.1);
            }
            h.key("Slash", "/");
            h.sync("zz", [2, 2], None);
            h.key("ArrowDown", "ArrowDown");
            h.key("Enter", "Enter");
            h.key("Escape", "Escape");
            h.run(0.1);
            for n in [
                "Play",
                "Chart0",
                "StyleButton",
                "Ladder.Row0",
                "Tab0",
                "SearchIcon",
                "Back",
            ] {
                if h.ui.bounds(n).is_some() {
                    h.tap(PointerKind::Touch, n);
                    h.run(0.1);
                }
            }
        }
    }
}

#[test]
fn typing_goes_on_through_a_new_layout() {
    let env = env();
    let state = env.state.clone();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(sample::select_screen(&env, None));
    h.run(0.3);
    h.key("Slash", "/");
    h.sync("Swe", [3, 3], None);
    h.run(0.2);
    env.reduced_motion.set(true);
    h.run(0.2);
    h.sync("Swee", [4, 4], None);
    h.run(0.2);
    assert_eq!(state.borrow().search, "Swee");
    assert_eq!(state.borrow().matches, 1);
    h.ui.set_design(COMPACT);
    h.send(crate::UiEvent::Resize {
        size: [844.0, 390.0],
        ratio: 1.0,
    });
    h.run(0.3);
    h.sync("Sweet", [5, 5], None);
    h.run(0.2);
    assert_eq!(state.borrow().search, "Sweet");
    assert!(h.actor("Search").visible);
    assert_eq!(state.borrow().song, "Sweeteners");
}

#[test]
fn results_ask_the_shell_and_keep_what_they_show() {
    use super::results::{ResultsActions, ResultsScreen};
    use std::cell::RefCell;
    let env = env();
    let state = env.state.clone();
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let l = |what: &'static str| {
        let log = log.clone();
        Rc::new(move |_: &Env, _: &mut crate::Cx| log.borrow_mut().push(what.into()))
            as super::results::ActionFn
    };
    let offsets = log.clone();
    let actions = ResultsActions {
        retry: Some(l("retry")),
        song_list: Some(l("song list")),
        offset: Some(Rc::new(move |s| {
            offsets.borrow_mut().push(format!("offset {s}"))
        })),
        replay: None,
        landed: None,
        standing: None,
    };
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(env, sample::results(), actions));
    // Keys held or mashed as the song ends do nothing at first; frames
    // run until then (on demand, too).
    h.run(0.3);
    assert!(h.ui.needs_redraw());
    h.key("Enter", "Enter");
    h.key("KeyR", "r");
    // A tap mashed at the end too (a phone's touch lanes covered the
    // screen).
    h.tap(PointerKind::Touch, "SongList");
    h.tap(PointerKind::Touch, "Retry");
    h.pad(crate::MenuAction::Start, true);
    h.pad(crate::MenuAction::Start, false);
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    assert!(h.run_on_demand(1.0) < 40);
    // A held key's repeat is let go too.
    let mut held = crate::event::KeyEvent::down("KeyR", "r");
    held.repeat = true;
    h.send(crate::UiEvent::Key(held));
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
    // Song list has focus: Enter goes back; R and a pad's Select retry;
    // Escape and Backspace go back.
    h.key("Enter", "Enter");
    h.key("KeyR", "r");
    h.pad(crate::MenuAction::Select, true);
    h.pad(crate::MenuAction::Select, false);
    h.key("Escape", "Escape");
    h.key("Backspace", "Backspace");
    // Tab is not a retry (it changes the style on song select).
    h.key("Tab", "Tab");
    assert_eq!(
        *log.borrow(),
        ["song list", "retry", "retry", "song list", "song list"]
    );
    log.borrow_mut().clear();
    // The offset: a millisecond either way, this play's mean, reset.
    h.tap(PointerKind::Mouse, "OffsetUp");
    h.run(0.1);
    h.tap(PointerKind::Mouse, "OffsetUp");
    h.run(0.1);
    assert_eq!(state.borrow().song_offset, 2);
    h.tap(PointerKind::Mouse, "UseMean");
    h.run(0.1);
    assert_eq!(state.borrow().song_offset, -2);
    // Taken: not offered again; reset is.
    assert!(h.ui.bounds("UseMean").is_none());
    h.tap(PointerKind::Mouse, "ResetOffset");
    h.run(0.1);
    assert_eq!(state.borrow().song_offset, 0);
    assert!(h.ui.bounds("ResetOffset").is_none());
    // Not the offset set any more: offered again, as the old card did.
    assert!(h.ui.bounds("UseMean").is_some());
    assert_eq!(
        *log.borrow(),
        ["offset 0.001", "offset 0.002", "offset -0.002", "offset 0"]
    );
    log.borrow_mut().clear();
    // Left and Right move the focus along the bar: Retry first, Song
    // list last (from the offset editor, to the bar's ends); Enter then
    // acts on it. The main panel set shows, through a new layout.
    h.key("ArrowLeft", "ArrowLeft");
    assert_eq!(h.ui.focused(), Some("Retry"));
    h.key("ArrowLeft", "ArrowLeft");
    assert_eq!(h.ui.focused(), Some("Retry"));
    h.key("ArrowRight", "ArrowRight");
    assert_eq!(h.ui.focused(), Some("SongList"));
    h.tap(PointerKind::Mouse, "OffsetDown");
    h.run(0.1);
    h.key("ArrowRight", "ArrowRight");
    assert_eq!(h.ui.focused(), Some("Retry"));
    h.key("ArrowRight", "ArrowRight");
    assert_eq!(h.ui.focused(), Some("SongList"));
    h.key("ArrowLeft", "ArrowLeft");
    h.key("Enter", "Enter");
    assert_eq!(log.borrow().last().map(String::as_str), Some("retry"));
    assert!(h.ui.bounds("PanelSet0").is_none());
    h.send(crate::UiEvent::Resize {
        size: [1000.0, 700.0],
        ratio: 1.0,
    });
    h.run(0.2);
    assert_eq!(state.borrow().panels, "Overview");
}

#[test]
fn results_offer_the_replay_and_a_replays_results_watch_again() {
    use super::data::ResultsKind;
    use super::results::{ResultsActions, ResultsScreen};
    use std::cell::RefCell;
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let l = |what: &'static str| {
        let log = log.clone();
        Rc::new(move |_: &Env, _: &mut crate::Cx| log.borrow_mut().push(what.into()))
            as super::results::ActionFn
    };
    let actions = || ResultsActions {
        retry: Some(l("retry")),
        song_list: Some(l("song list")),
        replay: Some(l("replay")),
        ..ResultsActions::default()
    };
    for (size, compact) in [
        ([1280.0, 720.0], false),
        ([390.0, 844.0], true),
        ([844.0, 390.0], true),
    ] {
        // A play: Watch replay by W or its button (on top beside the
        // offset editor; in the bar on an upright phone).
        let e = env();
        let state = e.state.clone();
        let mut h = Harness::new(super::design_for(&Plain, size), size, 1.0, TextMode::Mirror);
        h.push(ResultsScreen::new(e, sample::results(), actions()));
        h.run(1.0);
        assert_eq!(state.borrow().compact, compact, "{size:?}");
        assert!(h.ui.bounds("WatchReplay").is_some(), "{size:?}");
        assert!(h.ui.bounds("Retry").is_some());
        // Nothing overlaps the buttons.
        let r = h.ui.bounds("WatchReplay").unwrap();
        for other in [
            "Retry",
            "SongList",
            "OffsetDown",
            "OffsetUp",
            "UseMean",
            "ResetOffset",
            "Back",
        ] {
            if let Some(o) = h.ui.bounds(other) {
                // Corners: `[x0, y0, x1, y1]`.
                let apart = r[2] <= o[0] || o[2] <= r[0] || r[3] <= o[1] || o[3] <= r[1];
                assert!(apart, "{size:?}: WatchReplay {r:?} over {other} {o:?}");
            }
        }
        h.key("KeyV", "v");
        h.tap(PointerKind::Mouse, "WatchReplay");
        assert_eq!(*log.borrow(), ["replay", "replay"], "{size:?}");
        log.borrow_mut().clear();
    }
    // A replay's results: marked, Watch again, no editor, no V.
    let mut data = sample::results();
    super::play::mark_replay(&mut data, ResultsKind::Replay, "Played 2026-10-16 14:03");
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(env(), data, actions()));
    h.run(1.0);
    assert!(h.ui.bounds("WatchReplay").is_none());
    assert!(h.ui.bounds("OffsetUp").is_none());
    assert!(h.ui.bounds("Replay").is_some());
    h.key("KeyV", "v");
    h.key("KeyR", "r");
    h.tap(PointerKind::Mouse, "Retry");
    assert_eq!(*log.borrow(), ["retry", "retry"]);
    log.borrow_mut().clear();
    // A kept play's: its replay, no Retry; R does nothing, Select watches.
    let mut data = sample::results();
    super::play::mark_replay(&mut data, ResultsKind::Kept, "");
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(env(), data, actions()));
    h.run(1.0);
    assert!(h.ui.bounds("Retry").is_none());
    h.key("KeyR", "r");
    h.key("KeyV", "v");
    h.pad(crate::MenuAction::Select, true);
    h.pad(crate::MenuAction::Select, false);
    h.key("Escape", "Escape");
    assert_eq!(*log.borrow(), ["replay", "replay", "song list"]);
}

/// Round RB (the maintainer's words, 2026-12-10): the results' buttons
/// say what happens next, in English and in Japanese: a play's Again and
/// Next, a kept play's and a replay's Back, a stage's Back to room. Their
/// actors keep their names; the footer's hints say the same words, and
/// the old ones show nowhere.
#[test]
fn the_results_buttons_say_what_happens_next() {
    use super::data::ResultsKind;
    use super::results::{ResultsActions, ResultsScreen};
    let label = |h: &Harness, name: &str| -> Option<String> {
        let button = h.ui.actor(name)?;
        let path = crate::hit::find(button, "Label")?;
        match &crate::hit::actor_at(button, &path)?.kind {
            ddi_actor::Kind::Text(t) => Some(t.text().to_string()),
            _ => None,
        }
    };
    let kinds = [
        ResultsKind::Play,
        ResultsKind::Replay,
        ResultsKind::Kept,
        ResultsKind::Summary,
        ResultsKind::Stage,
    ];
    for (lang, words, old) in [
        (
            "en",
            ["Again", "Next", "Back", "Watch again", "Back to room"],
            ["Retry", "Song list"],
        ),
        (
            "ja",
            ["もう一回", "次へ", "戻る", "もう一度見る", "ルームに戻る"],
            ["リトライ", "選曲へ"],
        ),
    ] {
        assert!(ddi_l10n::set_language(lang));
        let [again, next, back, watch_again, to_room] = words;
        for kind in kinds {
            let mut data = sample::results();
            match kind {
                ResultsKind::Replay | ResultsKind::Kept => {
                    super::play::mark_replay(&mut data, kind, "");
                }
                _ => data.kind = kind,
            }
            let noop =
                || Some(Rc::new(|_: &Env, _: &mut crate::Cx| {}) as super::results::ActionFn);
            let actions = ResultsActions {
                retry: noop(),
                song_list: noop(),
                replay: noop(),
                ..ResultsActions::default()
            };
            let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
            h.push(ResultsScreen::new(env(), data, actions));
            h.run(1.0);
            let (first, last) = match kind {
                ResultsKind::Play => (Some(again), next),
                ResultsKind::Replay => (Some(watch_again), back),
                ResultsKind::Kept | ResultsKind::Summary => (None, back),
                ResultsKind::Stage => (None, to_room),
            };
            assert_eq!(label(&h, "Retry").as_deref(), first, "{lang} {kind:?}");
            assert_eq!(label(&h, "SongList").as_deref(), Some(last), "{lang} {kind:?}");
            // Enter's hint says the last button's word; R's the first's
            // (the plain look writes a hint as its key, then the word).
            let texts = h.texts();
            let hint = |word: &str| texts.iter().any(|t| t.ends_with(&format!(" {word}")));
            assert!(hint(last), "{lang} {kind:?}: {texts:?}");
            if let Some(first) = first {
                assert!(hint(first), "{lang} {kind:?}: {texts:?}");
            }
            for o in old {
                assert!(!texts.iter().any(|t| t.contains(o)), "{lang} {kind:?}: {o} in {texts:?}");
            }
        }
    }
    assert!(ddi_l10n::set_language("en"));
}

/// The results' offsets panel and By beat panel as one (the
/// maintainer's feedback of 2026-12-20): each By beat row has a mark in
/// its color (its place's, `look::quant_color`; Other's grey) and the
/// offsets panel draws that row's hits in it, a frame of points a row,
/// the commonest first; none of a row's hits elsewhere. Asserted of `h`
/// on a results screen whose panels show the offsets and By beat; the
/// rows checked.
pub(super) fn beat_colors_agree(h: &Harness) -> usize {
    use super::test_kit::inside;
    use ddi_actor::Actor;
    let color = |a: &Actor| a.current().diffuse();
    let count = |i: usize| -> u32 {
        match inside(h, "Panel.Beats", &format!("BeatCount{i}")).map(|a| &a.kind) {
            Some(ddi_actor::Kind::Text(t)) => t.text().parse().expect("a count"),
            _ => panic!("row {i} has no count"),
        }
    };
    let offsets = h.ui.actor("Panel.Offsets").expect("the offsets panel");
    let points: Vec<(usize, &Actor)> = offsets
        .children()
        .iter()
        .filter_map(|a| Some((a.name.strip_prefix("Offsets.Points")?.parse().ok()?, a)))
        .collect();
    let mut rows = 0;
    let mut seen = Vec::new();
    while let Some(mark) = inside(h, "Panel.Beats", &format!("BeatMark{rows}")) {
        let c = color(mark);
        assert!(!seen.contains(&c), "row {rows}: a color another row has");
        seen.push(c);
        let shown = points.iter().find(|(i, _)| *i == rows).map(|(_, a)| *a);
        let n = shown.map_or(0, |a| a.children().len()) as u32;
        // A row's notes are its points and its misses (a line each).
        assert!(n <= count(rows), "row {rows}: {n} points of {}", count(rows));
        if let Some(a) = shown {
            for p in a.children() {
                assert_eq!(color(p), c, "row {rows}: a point in another color");
            }
        }
        rows += 1;
    }
    // Every point in a row of the panel, the commonest row drawn first.
    assert!(points.iter().all(|(i, _)| *i < rows), "a point of no row");
    let sizes: Vec<usize> = points.iter().map(|(_, a)| a.children().len()).collect();
    assert!(sizes.windows(2).all(|w| w[0] >= w[1]), "drawn commonest first: {sizes:?}");
    rows
}

#[test]
fn the_offsets_points_take_their_by_beat_rows_colors() {
    use super::data::{Hit, ResultsKind};
    use super::results::{ResultsActions, ResultsScreen};
    use ddi_chart::Quantization;
    // The sample (4ths, 8ths, 16ths, a few 12ths and 24ths), and with a
    // few rarer places too, which By beat puts together as Other.
    let rare = || {
        let mut d = sample::results();
        for (k, q) in [Quantization::N32, Quantization::N32, Quantization::N48, Quantization::N64]
            .into_iter()
            .enumerate()
        {
            d.hits.push(Hit {
                time: 20.0 + k as f32,
                offset: Some(3.0),
                lane: 0,
                beat: Some(q),
            });
        }
        d.hits.sort_by(|a, b| a.time.total_cmp(&b.time));
        d
    };
    // Review 7: and with many notes off every finer grid (a converted
    // chart's), the 192nd a row of its own beside Other.
    let fine = || {
        let mut d = rare();
        for k in 0..80 {
            d.hits.push(Hit {
                time: 30.0 + 0.25 * k as f32,
                offset: Some(-6.0 + 0.15 * k as f32),
                lane: (k % 4) as u8,
                beat: Some(Quantization::N192),
            });
        }
        d.hits.sort_by(|a, b| a.time.total_cmp(&b.time));
        d
    };
    for what in ["sample", "rare", "fine"] {
        for kind in [ResultsKind::Play, ResultsKind::Replay, ResultsKind::Kept] {
            for (size, design) in [([1280.0, 720.0], DESIGN), ([390.0, 844.0], COMPACT)] {
                let mut d = match what {
                    "rare" => rare(),
                    "fine" => fine(),
                    _ => sample::results(),
                };
                if kind != ResultsKind::Play {
                    super::play::mark_replay(&mut d, kind, "");
                }
                let mut h = Harness::new(design, size, 1.0, TextMode::Mirror);
                h.push(ResultsScreen::new(env(), d, ResultsActions::default()));
                h.run(1.0);
                let rows = beat_colors_agree(&h);
                assert!(rows >= 5, "{what} {kind:?} {size:?}: {rows} rows");
                let names: Vec<String> = (0..rows)
                    .filter_map(|i| {
                        let o = h.ui.actor("Panel.Beats")?;
                        match &crate::hit::actor_at(o, &crate::hit::find(o, &format!("Beat{i}"))?)?.kind {
                            ddi_actor::Kind::Text(t) => Some(t.text().to_string()),
                            _ => None,
                        }
                    })
                    .collect();
                if what != "sample" {
                    assert_eq!(names.last().map(String::as_str), Some("Other"), "{names:?}");
                    // Other's points in a color of its own, no place's
                    // (review 7).
                    let other = crate::look::beat_other_color(&*env().look);
                    let last = h.ui.actor("Panel.Beats").and_then(|o| {
                        crate::hit::actor_at(o, &crate::hit::find(o, &format!("BeatMark{}", rows - 1))?).cloned()
                    });
                    assert_eq!(last.map(|a| a.current().diffuse()), Some(other));
                }
                if what == "fine" {
                    assert!(names.iter().any(|n| n == "192nd"), "{names:?}");
                }
            }
        }
    }
    // A play kept before the places were: every point in Graph.Point's
    // color, no row.
    let mut d = sample::results();
    for h in &mut d.hits {
        h.beat = None;
    }
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    let e = env();
    let point = e.color("Graph.Point");
    h.push(ResultsScreen::new(e, d, ResultsActions::default()));
    h.run(1.0);
    assert_eq!(beat_colors_agree(&h), 0);
    let offsets = h.ui.actor("Panel.Offsets").expect("the offsets panel");
    let all = offsets.children().iter().find(|a| a.name == "Offsets.Points").expect("the points");
    assert_eq!(all.children().len(), 282);
    assert!(all.children().iter().all(|p| p.current().diffuse() == point));
}

// Song select on a shell (step 6.2): what it asks, what it is sent.

use std::cell::RefCell;

use super::data::{
    Best, ImportReportView, ImportView, Notice, PackEntry, SelectData as Data, SongEntry as Song,
};
use super::select::{FEED, Feed, SelectCall, SharedFeed, ShellFn};
use ddi_library::report::{Finding, ImportReport, ImportStep};

type Calls = Rc<RefCell<Vec<SelectCall>>>;

fn shelled(data: Data, start: Option<&str>) -> (Harness, SharedTheme, Calls, SharedFeed) {
    shelled_with(data, start, true)
}

/// `gestures`: whether the platform's field starts only from a key or a
/// tap (a browser), or from anything (desktop).
fn shelled_with(
    data: Data,
    start: Option<&str>,
    gestures: bool,
) -> (Harness, SharedTheme, Calls, SharedFeed) {
    let env = env();
    let state = env.state.clone();
    let mut h = Harness::with_gestures(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror, gestures);
    let play: PlayFn = Rc::new(|song, chart, env: &Env, _| {
        env.state.borrow_mut().status = format!("PLAYED {} {}", song.id, chart.index);
    });
    let open: OpenFn = Rc::new(|env: &Env, _| env.state.borrow_mut().status = "OPTIONS".into());
    let calls: Calls = Rc::default();
    let c = calls.clone();
    let shell: ShellFn = Rc::new(move |call, _| c.borrow_mut().push(call));
    let feed: SharedFeed = Rc::new(RefCell::new(Feed::default()));
    h.push(SelectScreen::new(env, data, start, play, open).with_shell(shell, feed.clone()));
    h.run(0.5);
    (h, state, calls, feed)
}

/// The sample, with an imported pack of two songs (one greyed in Single).
fn library() -> Data {
    let mut d = sample::select();
    let chart = |style: &str, index: usize| ChartEntry {
        style: style.into(),
        difficulty: Difficulty::Hard,
        meter: 9,
        notes: 300,
        credit: "x".into(),
        index,
        ..Default::default()
    };
    for (id, charts) in [
        ("u-one", vec![chart("dance-single", 0)]),
        ("u-two", vec![chart("dance-double", 3)]),
    ] {
        d.songs.push(Song {
            id: id.into(),
            title: id.into(),
            artist: "a".into(),
            pack: Some("My Pack".into()),
            bpm_text: "150".into(),
            length: 90.0,
            charts,
            removable: true,
            ..Default::default()
        });
    }
    d.packs = vec![
        PackEntry {
            name: None,
            ..Default::default()
        },
        PackEntry {
            name: Some("My Pack".into()),
            removable: true,
            rereadable: true,
            banner: None,
        },
    ];
    d
}

fn last_place(calls: &Calls) -> super::select::SelectPlace {
    calls
        .borrow()
        .iter()
        .rev()
        .find_map(|c| match c {
            SelectCall::Place(p) => Some(p.clone()),
            _ => None,
        })
        .expect("a place")
}

fn last_song(calls: &Calls) -> Option<(Option<String>, bool)> {
    calls.borrow().iter().rev().find_map(|c| match c {
        SelectCall::Selected { song, from_pad } => Some((song.clone(), *from_pad)),
        _ => None,
    })
}

#[test]
fn the_shell_hears_the_song_shown_and_the_place() {
    let (mut h, _s, calls, _) = shelled(library(), Some("some-things-must"));
    assert_eq!(
        last_song(&calls),
        Some((Some("some-things-must".into()), false))
    );
    let p = last_place(&calls);
    assert_eq!(p.song.as_deref(), Some("some-things-must"));
    assert_eq!(p.style, "dance-single");
    assert!(p.chart.is_some());
    // A single tap settles after the double-tap window, keeping its source.
    let n = calls.borrow().len();
    h.key("ArrowDown", "ArrowDown");
    assert_eq!(
        calls.borrow().len(),
        n,
        "not selected while a double tap is possible"
    );
    h.run(0.3);
    assert_eq!(last_song(&calls), Some((Some("sweeteners".into()), false)));
    // A pad's move says so.
    h.pad(crate::MenuAction::Up, true);
    h.pad(crate::MenuAction::Up, false);
    h.run(0.3);
    assert_eq!(
        last_song(&calls),
        Some((Some("some-things-must".into()), true))
    );
    // The style and the packs closed are the place's.
    tab(&mut h);
    assert_eq!(last_place(&calls).style, "dance-double");
    let place = last_place(&calls);
    h.key("Escape", "Escape");
    h.run(0.3);
    assert_eq!(last_place(&calls), place);
    assert!(calls.borrow().contains(&SelectCall::Leave));
}

#[test]
fn the_place_comes_back() {
    let mut d = library();
    d.closed = vec![None];
    d.style = Some("dance-double".into());
    let (_h, s, _, _) = shelled(d, Some("u-two"));
    let st = s.borrow();
    assert_eq!(st.song, "u-two");
    assert_eq!(st.style, "Double");
    // The start song's pack open; the bundled one kept closed.
    assert_eq!(st.closed.len(), 6);
    assert!(!st.closed.contains(&"My Pack".into()));
    drop(st);
    // A search kept.
    let mut d = library();
    d.search = "sweet".into();
    let (_h, s, _, _) = shelled(d, Some("sweeteners"));
    assert_eq!(s.borrow().search, "sweet");
    assert_eq!(s.borrow().matches, 1);
    assert_eq!(s.borrow().song, "Sweeteners");
    // The chart last started.
    let env = env();
    let state = env.state.clone();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    let screen = SelectScreen::new(
        env,
        library(),
        Some("some-things-must"),
        Rc::new(|_, _, _: &Env, _| {}),
        Rc::new(|_, _| {}),
    );
    let medium = sample::select()
        .songs
        .iter()
        .find(|s| s.id == "some-things-must")
        .and_then(|s| {
            s.charts
                .iter()
                .find(|c| c.style == "dance-single" && c.difficulty == Difficulty::Medium)
                .map(|c| c.index)
        })
        .unwrap();
    h.push(screen.with_chart(medium));
    h.run(0.3);
    assert_eq!(state.borrow().chart.as_deref(), Some("Medium 10"));
    // The difficulty chosen (the sample's place keeps Hard) is not the
    // chart's to change.
    assert_eq!(state.borrow().preferred, "Hard");
    // A place kept before it kept the difficulty chosen: the chart last
    // started says it, once.
    let env = self::env();
    let state = env.state.clone();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    let mut old = library();
    old.preferred = None;
    let screen = SelectScreen::new(
        env,
        old,
        Some("some-things-must"),
        Rc::new(|_, _, _: &Env, _| {}),
        Rc::new(|_, _| {}),
    );
    h.push(screen.with_chart(medium));
    h.run(0.3);
    assert_eq!(state.borrow().chart.as_deref(), Some("Medium 10"));
    assert_eq!(state.borrow().preferred, "Medium");
}

/// The difficulty the player chose is theirs alone to change (the
/// maintainer's of 2026-12-19): a song that lacks it shows the closest
/// chart it has, and coming back to the list on that chart (after its
/// play, a restart, the library read again) leaves the choice as it was.
#[test]
fn a_chart_shown_for_want_of_the_difficulty_chosen_never_changes_the_choice() {
    // Challenge chosen; the start song has a Hard chart alone, and it is
    // the chart last started.
    let mut d = library();
    d.preferred = Some(Difficulty::Challenge);
    d.resume = Some(("u-one".into(), Some(0)));
    let (mut h, s, calls, feed) = shelled(d.clone(), Some("u-one"));
    assert_eq!(s.borrow().chart.as_deref(), Some("Hard 9"));
    assert_eq!(s.borrow().preferred, "Challenge");
    // The place told keeps the choice beside the chart shown.
    let place = last_place(&calls);
    assert_eq!(place.song.as_deref(), Some("u-one"));
    assert_eq!(place.chart, Some(0));
    assert_eq!(place.difficulty, Some(Difficulty::Challenge));
    // The library read again with the same place: still the choice.
    feed.borrow_mut().data = Some(d);
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    assert_eq!(s.borrow().chart.as_deref(), Some("Hard 9"));
    assert_eq!(s.borrow().preferred, "Challenge");
    // The player's own choice of a chart changes it.
    let (mut h, s, calls, _) = shelled(library(), Some("some-things-must"));
    let before = s.borrow().preferred.clone();
    double_arrow(&mut h, "ArrowLeft");
    h.run(0.2);
    let after = s.borrow().preferred.clone();
    assert_ne!(before, after);
    assert_eq!(
        last_place(&calls).difficulty.map(|d| d.name().to_string()),
        Some(after)
    );
}

#[test]
fn bests_show_on_the_ladder_and_the_wheel() {
    let (mut h, s, _, _) = shelled(library(), Some("some-things-must"));
    assert_eq!(s.borrow().best.as_deref(), Some("AA 96.12% FullCombo"));
    double_arrow(&mut h, "ArrowLeft");
    h.run(0.2);
    assert_eq!(
        s.borrow().best.as_deref(),
        Some("★★ 99.20% PerfectFullCombo")
    );
    double_arrow(&mut h, "ArrowLeft");
    h.run(0.2);
    assert_eq!(s.borrow().best, None);
    // Pending: marked.
    let mut d = library();
    for c in &mut d.songs[2].charts {
        c.best = Some(Best {
            grade: "B".into(),
            score: "80.00%".into(),
            lamp: "Clear".into(),
            lamp_text: "CLEAR".into(),
            pending: true,
            plays: 1,
            play: String::new(),
            last_played: 0.0,
        });
    }
    let id = d.songs[2].id.clone();
    let (_h, s, _, _) = shelled(d, Some(&id));
    assert!(s.borrow().best.as_deref().unwrap().ends_with("pending"));
}

#[test]
fn new_data_keeps_the_song_shown() {
    let (mut h, s, _, feed) = shelled(library(), Some("sweeteners"));
    let mut d = library();
    d.songs.retain(|s| s.id != "into-my-dream");
    for c in &mut d
        .songs
        .iter_mut()
        .find(|s| s.id == "sweeteners")
        .unwrap()
        .charts
    {
        c.best = Some(Best {
            grade: "S".into(),
            score: "100.00%".into(),
            lamp: "MarvelousFullCombo".into(),
            lamp_text: "MFC".into(),
            ..Default::default()
        });
    }
    feed.borrow_mut().data = Some(d);
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    assert_eq!(s.borrow().song, "Sweeteners");
    assert!(s.borrow().best.as_deref().unwrap().starts_with("S 100.00%"));
    // The song shown gone: the first one.
    let mut d = library();
    d.songs.retain(|s| s.id != "sweeteners");
    feed.borrow_mut().data = Some(d);
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    assert_ne!(s.borrow().song, "Sweeteners");
    assert!(!s.borrow().song.is_empty());
}

#[test]
fn search_says_what_it_found() {
    let (mut h, s, _, _) = shelled(library(), Some("some-things-must"));
    h.key("Slash", "/");
    h.sync("dream", [5, 5], None);
    h.run(0.2);
    h.key("Escape", "Escape");
    h.key("Escape", "Escape");
    h.run(0.3);
    assert_eq!(s.borrow().matches, 1);
    assert!(
        s.borrow().hints.iter().any(|t| t == "1 song matches."),
        "{:?}",
        s.borrow().hints
    );
}

#[test]
fn a_share_lists_its_songs_alone_with_nothing_to_add_or_edit() {
    use super::data::SharedView;
    let mut d = library();
    d.shared = Some(SharedView {
        pack: "A friend's pack".into(),
        expires: Some("expires in 3 days".into()),
        ..Default::default()
    });
    let env = env();
    let state = env.state.clone();
    let calls: Calls = Rc::default();
    let c = calls.clone();
    let play: PlayFn = Rc::new(|_, _, _, _| {});
    let open: OpenFn = Rc::new(|_, _| {});
    let shell: ShellFn = Rc::new(move |call, _| c.borrow_mut().push(call));
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(
        SelectScreen::new(env, d, Some("some-things-must"), play, open)
            .with_shell(shell, SharedFeed::default())
            .with_editing(),
    );
    h.run(0.5);
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "SHARED SONGS"), "{texts:?}");
    assert!(
        texts
            .iter()
            .any(|t| t == "Shared: A friend's pack · expires in 3 days"),
        "{texts:?}"
    );
    assert!(h.ui.actor("Link.Add").is_none(), "nothing to add");
    assert!(h.ui.actor("Link.Manage").is_none(), "nothing to manage");
    assert!(h.ui.actor("Link.Options").is_some());
    assert_eq!(
        state.borrow().shared_pack.as_deref(),
        Some("A friend's pack")
    );
    assert!(!state.borrow().hints.iter().any(|t| t == "E Edit"));
    // E edits nothing; the More menu offers no adding.
    h.key("KeyE", "e");
    h.run(0.2);
    assert!(
        !calls
            .borrow()
            .iter()
            .any(|c| matches!(c, SelectCall::Edit { .. }))
    );
    h.tap(PointerKind::Mouse, "More");
    h.run(0.3);
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "Settings"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "Add songs"), "{texts:?}");
}

#[test]
fn share_offers_an_expiry_then_shows_the_upload_and_the_link() {
    use super::data::{ShareState, ShareView};
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let mut settings = crate::state::settings::Settings::load();
    settings.share_token = "admin-token".into();
    settings.save();
    let sharing = |start: &str| {
        let env = env();
        let state = env.state.clone();
        let calls: Calls = Rc::default();
        let c = calls.clone();
        let play: PlayFn = Rc::new(|_, _, _, _| {});
        let open: OpenFn = Rc::new(|_, _| {});
        let shell: ShellFn = Rc::new(move |call, _| c.borrow_mut().push(call));
        let feed: SharedFeed = Rc::new(RefCell::new(Feed::default()));
        let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.push(
            SelectScreen::new(env, library(), Some(start), play, open)
                .with_shell(shell, feed.clone())
                .with_sharing(),
        );
        h.run(0.5);
        (h, calls, feed, state)
    };
    // Not on a bundled song: it is on the site already.
    let (mut h, _, _, _) = sharing("some-things-must");
    h.tap(PointerKind::Mouse, "More");
    h.run(0.3);
    assert!(
        !h.texts().iter().any(|t| t == "Share this song…"),
        "{:?}",
        h.texts()
    );
    // The imported song: an expiry chosen asks the shell and shows the
    // upload.
    let (mut h, calls, feed, _) = sharing("u-one");
    h.tap(PointerKind::Mouse, "More");
    h.run(0.3);
    assert!(
        h.texts().iter().any(|t| t == "Share this song…"),
        "{:?}",
        h.texts()
    );
    h.tap(PointerKind::Mouse, "Item.Share");
    h.run(0.3);
    assert_eq!(top(&h), "share");
    assert!(h.texts().iter().any(|t| t == "1 week"), "{:?}", h.texts());
    // What the token may do is asked of the shell; until it answers,
    // no Forever.
    assert_eq!(
        calls
            .borrow()
            .iter()
            .filter(|c| matches!(c, SelectCall::ShareAccess))
            .count(),
        1
    );
    assert!(!h.texts().iter().any(|t| t == "Forever"), "{:?}", h.texts());
    h.tap(PointerKind::Mouse, "Expiry.1w");
    h.run(0.3);
    assert!(
        calls.borrow().iter().any(|c| matches!(
            c,
            SelectCall::Share { pack, songs, expires }
                if expires == "1w" && songs == &["u-one".to_string()] && pack == "My Pack"
        )),
        "{:?}",
        calls.borrow()
    );
    assert!(
        h.texts().iter().any(|t| t == "Uploading…"),
        "{:?}",
        h.texts()
    );
    // The shell's progress, then the link.
    feed.borrow_mut().share = Some(ShareView {
        state: ShareState::Uploading,
        done_songs: 0,
        songs: 1,
        done_bytes: 1.5e6,
        bytes: 3e6,
        ..ShareView::default()
    });
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.2);
    assert!(
        h.texts()
            .iter()
            .any(|t| t == "0 of 1 songs, 1.5 MB of 3.0 MB."),
        "{:?}",
        h.texts()
    );
    feed.borrow_mut().share = Some(ShareView {
        state: ShareState::Done,
        done_songs: 1,
        songs: 1,
        done_bytes: 3e6,
        bytes: 3e6,
        link: "https://example.test/#/s/abc12345".into(),
        ..ShareView::default()
    });
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.2);
    assert!(
        h.texts()
            .iter()
            .any(|t| t == "https://example.test/#/s/abc12345"),
        "{:?}",
        h.texts()
    );
    h.tap(PointerKind::Mouse, "Copy");
    assert!(
        h.requested(|r| matches!(r, crate::UiRequest::CopyText(t, _) if t.ends_with("abc12345")))
            > 0
    );
    h.assert_only_a_refused_copy_is_said();
    // Songs added to the list are shared together, in order, under their
    // pack's name; the list clears once the share is up.
    let (mut h, calls, feed, state) = sharing("u-one");
    h.tap(PointerKind::Mouse, "More");
    h.run(0.3);
    assert!(
        h.texts().iter().any(|t| t == "Share this song…"),
        "{:?}",
        h.texts()
    );
    h.tap(PointerKind::Mouse, "Item.ShareAdd");
    h.run(0.3);
    assert_eq!(state.borrow().to_share, vec!["u-one".to_string()]);
    assert!(
        h.texts().iter().any(|t| t == "1 song to share"),
        "{:?}",
        h.texts()
    );
    h.key("ArrowDown", "ArrowDown");
    h.run(0.4);
    h.tap(PointerKind::Mouse, "More");
    h.run(0.3);
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "Add to share"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Share 1 song…"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "Share this song…"), "{texts:?}");
    h.tap(PointerKind::Mouse, "Item.ShareAdd");
    h.run(0.3);
    assert_eq!(
        state.borrow().to_share,
        vec!["u-one".to_string(), "u-two".to_string()]
    );
    h.tap(PointerKind::Mouse, "More");
    h.run(0.3);
    assert!(
        h.texts().iter().any(|t| t == "Remove from share"),
        "{:?}",
        h.texts()
    );
    h.tap(PointerKind::Mouse, "Item.ShareSelected");
    h.run(0.3);
    assert_eq!(top(&h), "share");
    h.tap(PointerKind::Mouse, "Expiry.1d");
    h.run(0.3);
    assert!(
        calls.borrow().iter().any(|c| matches!(
            c,
            SelectCall::Share { pack, songs, expires }
                if expires == "1d" && songs == &["u-one".to_string(), "u-two".to_string()] && pack == "My Pack"
        )),
        "{:?}",
        calls.borrow()
    );
    feed.borrow_mut().share = Some(ShareView {
        state: ShareState::Done,
        done_songs: 2,
        songs: 2,
        link: "https://example.test/#/s/abc12345".into(),
        ..ShareView::default()
    });
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.2);
    assert!(state.borrow().to_share.is_empty());
    // A pack's header shares the pack's imported songs; Forever only
    // once the server said the token is an administrator's.
    let (mut h, calls, feed, _) = sharing("u-one");
    h.key("ArrowUp", "ArrowUp");
    h.run(0.4);
    h.tap(PointerKind::Mouse, "More");
    h.run(0.3);
    h.tap(PointerKind::Mouse, "Item.Share");
    h.run(0.3);
    let asked = |calls: &Calls| {
        calls
            .borrow()
            .iter()
            .filter(|c| matches!(c, SelectCall::ShareAccess))
            .count()
    };
    // Asked once a session (the first dialog asked; no answer came).
    assert_eq!(asked(&calls), 0);
    assert!(!h.texts().iter().any(|t| t == "Forever"), "{:?}", h.texts());
    h.key("ArrowRight", "ArrowRight");
    let focused = h.ui.focused().map(str::to_string);
    assert_eq!(focused.as_deref(), Some("Expiry.1d"));
    crate::state::share_access::heard(
        "admin-token",
        &ddi_library::share::ShareListing {
            role: "admin".into(),
            shares: Vec::new(),
        },
    );
    feed.borrow_mut().share_access = true;
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    assert!(h.texts().iter().any(|t| t == "Forever"), "{:?}", h.texts());
    assert_eq!(h.ui.focused(), focused.as_deref(), "the focus stays");
    h.tap(PointerKind::Mouse, "Expiry.never");
    h.run(0.3);
    assert!(
        calls.borrow().iter().any(|c| matches!(
            c,
            SelectCall::Share { pack, songs, expires }
                if expires == "never" && songs.len() == 2 && pack == "My Pack"
        )),
        "{:?}",
        calls.borrow()
    );
}

#[test]
fn links_and_notices_ask_the_shell() {
    let mut d = library();
    d.notices = vec![
        Notice {
            text: "This site stores about 12 MB in this browser.".into(),
            link: Some(("keep them".into(), "persist".into())),
            error: false,
        },
        Notice {
            text: "Controller “X” has no bindings.".into(),
            link: Some(("bind it in Options".into(), "options".into())),
            error: false,
        },
    ];
    let (mut h, s, calls, _) = shelled(d, Some("some-things-must"));
    assert_eq!(s.borrow().notices.len(), 2);
    assert!(h.texts().iter().any(|t| t.starts_with("This site stores")));
    h.tap(PointerKind::Mouse, "Notice.Link0");
    assert!(
        calls
            .borrow()
            .contains(&SelectCall::Notice("persist".into()))
    );
    h.tap(PointerKind::Mouse, "Notice.Link1");
    assert_eq!(s.borrow().status, "OPTIONS");
    h.tap(PointerKind::Mouse, "Link.Calibrate");
    assert!(
        calls
            .borrow()
            .contains(&SelectCall::Open("calibrate".into()))
    );
    // The plays are P's, the credits and the source the start menu's.
    for gone in ["Link.Plays", "Link.Credits", "Link.Source"] {
        assert!(h.ui.bounds(gone).is_none(), "{gone}");
    }
    // The mods open the options.
    s.borrow_mut().status.clear();
    h.tap(PointerKind::Mouse, "Mod0");
    assert_eq!(s.borrow().status, "OPTIONS");
    // Start plays the chart by its index.
    h.key("Enter", "Enter");
    assert!(s.borrow().status.starts_with("PLAYED some-things-must "));
}


#[test]
fn the_import_dialog_asks_the_shell_and_shows_the_report() {
    let mut d = library();
    d.import = ImportView {
        folders: true,
        videos: false,
        ..Default::default()
    };
    let (mut h, _s, calls, feed) = shelled(d, Some("some-things-must"));
    h.tap(PointerKind::Mouse, "Link.Add");
    h.run(0.3);
    assert_eq!(top(&h), "import");
    h.tap(PointerKind::Mouse, "PickFolder");
    h.tap(PointerKind::Mouse, "PickFiles");
    h.tap(PointerKind::Mouse, "Option.videos");
    h.tap(PointerKind::Mouse, "Option.copy");
    {
        let c = calls.borrow();
        assert!(c.contains(&SelectCall::PickFolder));
        assert!(c.contains(&SelectCall::PickFiles));
        assert!(c.contains(&SelectCall::ImportOption("videos".into(), true)));
        assert!(c.contains(&SelectCall::ImportOption("copy".into(), true)));
    }
    // Running: the pickers wait.
    feed.borrow_mut().import = Some(ImportView {
        running: Some(
            ImportStep::ReadingZip {
                path: "Pack.zip".into(),
            }
            .into(),
        ),
        ..Default::default()
    });
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    assert!(h.texts().iter().any(|t| t == "reading Pack.zip…"));
    let n = calls.borrow().len();
    h.tap(PointerKind::Mouse, "PickFiles");
    assert_eq!(calls.borrow().len(), n, "not while importing");
    // The report, in a list.
    feed.borrow_mut().import = Some(ImportView {
        report: Some(ImportReportView::Files {
            report: ImportReport {
                imported: vec!["A".into(), "B".into()],
                warnings: vec![(
                    "Pack/Song".into(),
                    Finding::Missing {
                        tag: ddi_library::pack::MissingTag::Jacket,
                        file: "j.png".into(),
                    },
                )],
                ..ImportReport::default()
            },
            details: false,
        }),
        ..Default::default()
    });
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    let texts = h.texts();
    assert!(
        texts.iter().any(|t| t == "2 songs imported · 1 warning"),
        "{texts:?}"
    );
    assert!(texts.iter().any(|t| t == "Imported with problems"));
    assert!(
        texts
            .iter()
            .any(|t| t == "Pack/Song: #JACKET names j.png, which is missing")
    );
    h.tap(PointerKind::Mouse, "Close");
    h.run(0.3);
    assert_eq!(top(&h), "select");
    // Back on the wheel: Enter plays, it does not open the dialog again.
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(top(&h), "select");
    assert!(
        _s.borrow().status.starts_with("PLAYED"),
        "{}",
        _s.borrow().status
    );
}

#[test]
fn removing_asks_first() {
    let (mut h, s, calls, _) = shelled(library(), Some("u-one"));
    assert_eq!(s.borrow().song, "u-one");
    // A song imported: Manage, then Remove song, confirmed.
    assert!(h.ui.bounds("Link.Manage").is_some());
    h.tap(PointerKind::Mouse, "Link.Manage");
    h.run(0.3);
    assert_eq!(top(&h), "manage");
    h.tap(PointerKind::Mouse, "RemoveSong");
    h.run(0.2);
    assert!(h.texts().iter().any(|t| t == "Remove “u-one”?"));
    h.tap(PointerKind::Mouse, "Cancel");
    h.run(0.2);
    assert_eq!(top(&h), "manage", "Keep goes back a step");
    h.tap(PointerKind::Mouse, "RemoveSong");
    h.tap(PointerKind::Mouse, "Confirm");
    h.run(0.3);
    assert!(
        calls
            .borrow()
            .contains(&SelectCall::RemoveSong("u-one".into()))
    );
    assert_eq!(top(&h), "select");
    // The pack, from its header with Delete: read again, or removed.
    h.key("ArrowUp", "ArrowUp");
    h.run(0.3);
    assert_eq!(s.borrow().header.as_deref(), Some("My Pack"));
    h.key("Delete", "Delete");
    h.run(0.3);
    assert_eq!(top(&h), "manage");
    h.tap(PointerKind::Mouse, "Reread");
    h.run(0.3);
    assert!(
        calls
            .borrow()
            .contains(&SelectCall::Reread("My Pack".into()))
    );
    h.key("Delete", "Delete");
    h.run(0.3);
    h.tap(PointerKind::Mouse, "RemovePack");
    h.tap(PointerKind::Mouse, "Confirm");
    h.run(0.3);
    assert!(
        calls
            .borrow()
            .contains(&SelectCall::RemovePack("My Pack".into()))
    );
    // Bundled songs: nothing to manage.
    let (h, _, _, _) = shelled(library(), Some("some-things-must"));
    assert!(h.ui.bounds("Link.Manage").is_none());
}

/// Typing a search on 5,000 songs (`cargo test --release -p ddi-ui
/// typing_on_a_big_library -- --ignored --nocapture`).
#[test]
#[ignore]
fn typing_on_a_big_library() {
    let mut d = library();
    let base = d.songs.clone();
    let words = [
        "sakura", "night", "dream", "flower", "star", "rain", "fire", "ocean",
    ];
    for i in 0..5000 {
        let mut s = base[i % base.len()].clone();
        s.id = format!("big-{i}");
        s.title = format!("{} {} {i}", words[i % 8], words[(i / 8) % 8]);
        s.pack = Some(format!("Pack {}", i / 100));
        d.songs.push(s);
    }
    let (mut h, s, _, _) = shelled(d, Some("some-things-must"));
    h.key("Slash", "/");
    h.run(0.1);
    let mut text = String::new();
    for c in "sakura nig".chars() {
        text.push(c);
        let t = std::time::Instant::now();
        h.sync(&text, [text.len(), text.len()], None);
        let input = t.elapsed();
        h.frame(1.0 / 60.0);
        println!(
            "{text:12} input {:6.2} ms, +frame {:6.2} ms, {} matches",
            input.as_secs_f64() * 1000.0,
            t.elapsed().as_secs_f64() * 1000.0,
            s.borrow().matches
        );
    }
}

#[test]
fn transliterations_and_credits_are_searched() {
    let mut d = library();
    d.songs.push(Song {
        id: "u-kakumei".into(),
        title: "革命".into(),
        title_translit: "Kakumei".into(),
        artist: "木星".into(),
        artist_translit: "Mokusei".into(),
        credit: "Ponpokolin Steps".into(),
        pack: Some("My Pack".into()),
        bpm_text: "150".into(),
        length: 90.0,
        charts: vec![ChartEntry {
            style: "dance-single".into(),
            difficulty: Difficulty::Hard,
            meter: 9,
            ..Default::default()
        }],
        removable: true,
        ..Default::default()
    });
    for q in ["kakumei", "mokusei", "ponpokolin"] {
        let (mut h, s, _, _) = shelled(d.clone(), Some("some-things-must"));
        h.key("Slash", "/");
        h.sync(q, [q.len(), q.len()], None);
        h.run(0.2);
        assert_eq!(s.borrow().matches, 1, "{q}");
        assert_eq!(s.borrow().song, "革命", "{q}");
    }
}

#[test]
fn a_removed_song_gives_way_to_its_neighbour() {
    let mut d = library();
    for (i, id) in ["u-three", "u-four"].into_iter().enumerate() {
        let mut s = d.songs.iter().find(|s| s.id == "u-one").unwrap().clone();
        s.id = id.into();
        s.title = id.into();
        s.pack = Some(if i == 0 { "My Pack" } else { "Other" }.into());
        d.songs.push(s);
    }
    d.packs.push(PackEntry {
        name: Some("Other".into()),
        removable: true,
        rereadable: false,
        banner: None,
    });
    let (mut h, s, _, feed) = shelled(d.clone(), Some("u-two"));
    assert_eq!(s.borrow().song, "u-two");
    // u-two removed: u-three takes its place in its pack.
    let mut d2 = d.clone();
    d2.songs.retain(|s| s.id != "u-two");
    feed.borrow_mut().data = Some(d2.clone());
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    assert_eq!(s.borrow().song, "u-three");
    // The whole pack removed: the next pack's first song.
    let mut d3 = d2.clone();
    d3.songs.retain(|s| s.pack.as_deref() != Some("My Pack"));
    d3.packs.retain(|p| p.name.as_deref() != Some("My Pack"));
    feed.borrow_mut().data = Some(d3);
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    assert_eq!(s.borrow().song, "u-four");
}

#[test]
fn unreadable_songs_are_removed_only_when_confirmed() {
    let mut d = library();
    d.notices = vec![Notice {
        text: "3 stored songs could not be read.".into(),
        link: Some(("remove them".into(), "remove-unreadable".into())),
        error: true,
    }];
    let (mut h, _s, calls, _) = shelled(d, Some("some-things-must"));
    h.tap(PointerKind::Mouse, "Notice.Link0");
    h.run(0.3);
    assert_eq!(top(&h), "manage");
    assert!(
        !calls
            .borrow()
            .iter()
            .any(|c| matches!(c, SelectCall::Notice(_)))
    );
    assert!(
        h.texts()
            .iter()
            .any(|t| t == "Remove 3 stored songs that could not be read?")
    );
    h.tap(PointerKind::Mouse, "Confirm");
    h.run(0.3);
    assert!(
        calls
            .borrow()
            .contains(&SelectCall::Notice("remove-unreadable".into()))
    );
    // The line in full, in a dialog.
    h.tap(PointerKind::Mouse, "Notice");
    h.run(0.3);
    assert_eq!(top(&h), "notices");
    h.tap(PointerKind::Mouse, "Link0");
    h.run(0.3);
    assert_eq!(top(&h), "manage", "its link, as on the line");
}

#[test]
fn nothing_is_removed_while_an_import_runs() {
    let mut d = library();
    d.import.running = Some(ImportStep::ReadingFiles.into());
    let (mut h, s, calls, _) = shelled(d, Some("u-one"));
    h.key("Delete", "Delete");
    h.run(0.3);
    assert_eq!(top(&h), "manage");
    assert!(h.ui.bounds("RemoveSong").is_none());
    assert!(h.ui.bounds("RemovePack").is_none());
    assert!(h.ui.bounds("Reread").is_none());
    h.tap(PointerKind::Mouse, "Cancel");
    h.run(0.3);
    assert_eq!(top(&h), "select");
    assert!(!calls.borrow().iter().any(|c| matches!(
        c,
        SelectCall::RemoveSong(_) | SelectCall::RemovePack(_) | SelectCall::Reread(_)
    )));
    // ⌘ Backspace (Ctrl elsewhere) manages too; Backspace alone is Back.
    h.key_with(
        "Backspace",
        "Backspace",
        crate::Modifiers {
            meta: true,
            ..Default::default()
        },
    );
    h.run(0.3);
    assert_eq!(top(&h), "manage");
    h.key("Escape", "Escape");
    h.run(0.3);
    assert_eq!(top(&h), "select");
    h.key_with(
        "Backspace",
        "Backspace",
        crate::Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    h.run(0.3);
    assert_eq!(top(&h), "manage");
    h.key("Escape", "Escape");
    h.run(0.3);
    // Backspace asks the shell to leave, preserving the selected song.
    assert!(s.borrow().header.is_none());
    h.key("Backspace", "Backspace");
    h.run(0.3);
    assert_eq!(top(&h), "select");
    assert!(s.borrow().header.is_none());
}

#[test]
fn files_dropped_open_the_import_dialog() {
    let (mut h, _s, _, feed) = shelled(library(), Some("some-things-must"));
    feed.borrow_mut().open_import = true;
    feed.borrow_mut().import = Some(ImportView {
        running: Some(ImportStep::ReadingFiles.into()),
        ..Default::default()
    });
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    assert_eq!(top(&h), "import");
    assert!(h.texts().iter().any(|t| t == "reading files…"));
    // Again while it is open: still one.
    feed.borrow_mut().open_import = true;
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.3);
    assert_eq!(
        h.ui.layers().iter().filter(|l| l.name == "import").count(),
        1
    );
}

#[test]
fn named_charts_go_by_their_names() {
    let mut d = library();
    let song = d.songs.iter_mut().find(|s| s.id == "u-one").unwrap();
    song.charts = vec![
        ChartEntry {
            style: "dance-single".into(),
            difficulty: Difficulty::Edit,
            meter: 0,
            name: "Hyper Edit".into(),
            index: 4,
            ..Default::default()
        },
        ChartEntry {
            style: "dance-single".into(),
            difficulty: Difficulty::Hard,
            meter: 9,
            index: 1,
            ..Default::default()
        },
        ChartEntry {
            style: "dance-single".into(),
            difficulty: Difficulty::Edit,
            meter: 12,
            name: "Stamina Edit".into(),
            index: 5,
            ..Default::default()
        },
    ];
    let env = env();
    let state = env.state.clone();
    let mut h = Harness::new(DESIGN, COMPACT, 1.0, TextMode::Mirror);
    h.ui.set_design(COMPACT);
    h.push(SelectScreen::new(
        env,
        d.clone(),
        Some("u-one"),
        Rc::new(|_, _, _: &Env, _| {}),
        Rc::new(|_, _| {}),
    ));
    h.run(0.5);
    double_arrow(&mut h, "ArrowRight");
    h.run(0.3);
    assert_eq!(state.borrow().chart.as_deref(), Some("Edit 0"));
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "PLAY HYPER EDIT"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Hyper Edit"), "{texts:?}");
    // A named chart with a meter: its button shows the meter.
    assert!(texts.iter().any(|t| t == "12"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "Stamina Edit"), "{texts:?}");
    // On the full layout's ladder (the theme counts it on the wheel's
    // row: `ddi-theme`'s tests).
    let (h, _, _, _) = shelled(d, Some("u-one"));
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "Hyper Edit"), "{texts:?}");
}

/// Desktop's first start: the shell's offer of other games' song folders
/// opens over song select through the feed; "Add them" answers yes, and
/// the dialog goes.
#[test]
fn the_shells_folders_offer_opens_over_song_select() {
    use super::folders_offer::{AnswerFn, FoldersOfferDialog};
    let (mut h, _state, _calls, feed) = shelled(library(), None);
    let answers: Rc<RefCell<Vec<bool>>> = Rc::default();
    let a = answers.clone();
    feed.borrow_mut().overlay = Some(Box::new(move |env: &Env, cx: &mut crate::Cx| {
        let on: AnswerFn = Rc::new(move |add, _| a.borrow_mut().push(add));
        cx.overlay(
            FoldersOfferDialog::new(
                env.clone(),
                vec!["/Users/me/Library/Application Support/StepMania 5".into()],
                on,
            ),
            true,
        );
    }));
    h.ui.broadcast(crate::message::Message::new(FEED));
    h.run(0.5);
    let texts = h.texts();
    assert!(texts.iter().any(|t| t.contains("StepMania 5")), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Add it"), "{texts:?}");
    h.tap(PointerKind::Mouse, "Add");
    h.run(0.5);
    assert_eq!(*answers.borrow(), vec![true]);
    assert!(!h.texts().iter().any(|t| t == "Add it"));
}

#[test]
fn song_selects_plays_list_watches_opens_and_removes() {
    use super::data::PlayRow;
    use super::select::PlaysFn;
    let mut d = library();
    for c in &mut d
        .songs
        .iter_mut()
        .find(|s| s.id == "sweeteners")
        .unwrap()
        .charts
    {
        c.best = Some(Best {
            grade: "A".into(),
            score: "90.00%".into(),
            lamp: "Clear".into(),
            lamp_text: "CLEAR".into(),
            plays: 2,
            play: "p2".into(),
            ..Default::default()
        });
    }
    let row = |id: &str, best: bool| PlayRow {
        id: id.into(),
        when: format!("2026-10-1{} 10:00", &id[1..]),
        grade: "A".into(),
        score: "90.00%".into(),
        lamp: "Clear".into(),
        lamp_text: "CLEAR".into(),
        ruleset: "ITG".into(),
        mods: "×2".into(),
        best,
        ..Default::default()
    };
    let asked: Rc<RefCell<Vec<String>>> = Rc::default();
    let a = asked.clone();
    let plays: PlaysFn = Rc::new(move |song, chart| {
        a.borrow_mut().push(format!("{} {}", song.id, chart.index));
        vec![row("p3", false), row("p2", true), row("p1", false)]
    });
    let e = env();
    let state = e.state.clone();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    let play: PlayFn = Rc::new(|_, _, _: &Env, _| {});
    let open: OpenFn = Rc::new(|_: &Env, _| {});
    let calls: Calls = Rc::default();
    let c = calls.clone();
    let shell: ShellFn = Rc::new(move |call, _| c.borrow_mut().push(call));
    let feed: SharedFeed = Rc::new(RefCell::new(Feed::default()));
    h.push(
        SelectScreen::new(e, d, Some("sweeteners"), play, open)
            .with_shell(shell, feed)
            .with_plays(plays),
    );
    h.run(0.5);
    assert!(state.borrow().hints.iter().any(|t| t.contains("Plays")));
    let watched = |calls: &Calls| {
        calls
            .borrow()
            .iter()
            .filter_map(|c| match c {
                SelectCall::WatchPlay(id) => Some(format!("watch {id}")),
                SelectCall::ShowPlay(id) => Some(format!("show {id}")),
                SelectCall::RemovePlay(id) => Some(format!("remove {id}")),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    // P: the chart's plays, the best chosen, Start watches it.
    h.key("KeyP", "p");
    h.run(0.3);
    assert_eq!(state.borrow().plays.len(), 3);
    assert_eq!(state.borrow().plays_selected.as_deref(), Some("p2"));
    assert!(state.borrow().plays[0].starts_with("p3|2026-10-13 10:00|A 90.00% CLEAR|×2"));
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(watched(&calls), ["watch p2"]);
    assert!(state.borrow().plays.is_empty(), "closed");
    // A row tapped is chosen; Results opens it.
    h.key("KeyP", "p");
    h.run(0.3);
    h.tap(PointerKind::Mouse, "Row0");
    h.run(0.2);
    assert_eq!(state.borrow().plays_selected.as_deref(), Some("p3"));
    h.tap(PointerKind::Mouse, "Open");
    h.run(0.3);
    assert_eq!(watched(&calls), ["watch p2", "show p3"]);
    // Remove takes two presses; the list goes on without it.
    h.key("KeyP", "p");
    h.run(0.3);
    h.tap(PointerKind::Mouse, "Row2");
    h.run(0.2);
    h.tap(PointerKind::Mouse, "Remove");
    h.run(0.2);
    assert_eq!(watched(&calls).len(), 2);
    // Armed, then focus moved away by keys: disarmed.
    h.key("ArrowLeft", "ArrowLeft");
    h.run(0.2);
    h.tap(PointerKind::Mouse, "Remove");
    h.run(0.2);
    assert_eq!(
        watched(&calls).len(),
        2,
        "one press after the move only arms it"
    );
    h.tap(PointerKind::Mouse, "Remove");
    h.run(0.2);
    assert_eq!(watched(&calls), ["watch p2", "show p3", "remove p1"]);
    assert_eq!(state.borrow().plays.len(), 2);
    h.key("Escape", "Escape");
    h.run(0.3);
    assert!(state.borrow().plays.is_empty());
    // V: the best's replay at once.
    h.key("KeyV", "v");
    assert_eq!(watched(&calls).len(), 4);
    assert_eq!(watched(&calls).last().map(String::as_str), Some("watch p2"));
    // P opens the list again.
    h.key("KeyP", "p");
    h.run(0.3);
    assert_eq!(state.borrow().plays.len(), 3);
    assert!(asked.borrow().iter().all(|a| a.starts_with("sweeteners ")));
}

#[test]
fn a_long_press_on_a_phones_chart_opens_its_plays() {
    use super::data::PlayRow;
    use super::select::PlaysFn;
    let plays: PlaysFn = Rc::new(|_, chart| {
        vec![PlayRow {
            id: format!("p{}", chart.index),
            when: "2026-10-16 10:00".into(),
            ..Default::default()
        }]
    });
    let e = env();
    let state = e.state.clone();
    let mut h = Harness::new(COMPACT, [844.0, 390.0], 1.0, TextMode::Mirror);
    let play: PlayFn = Rc::new(|_, _, _: &Env, _| {});
    let open: OpenFn = Rc::new(|_: &Env, _| {});
    let shell: ShellFn = Rc::new(|_, _| {});
    let feed: SharedFeed = Rc::new(RefCell::new(Feed::default()));
    h.push(
        SelectScreen::new(e, library(), Some("sweeteners"), play, open)
            .with_shell(shell, feed)
            .with_plays(plays),
    );
    h.run(0.5);
    assert!(state.borrow().compact);
    let at = h.centre("Chart1");
    h.pointer(1, PointerKind::Touch, crate::PointerPhase::Down, at);
    h.run(1.0);
    h.pointer(1, PointerKind::Touch, crate::PointerPhase::Up, at);
    h.run(0.3);
    assert_eq!(state.borrow().plays.len(), 1, "{:?}", state.borrow().status);
    // The chart pressed is the one chosen, and its plays the list's.
    let chart = state.borrow().chart.clone().unwrap();
    assert!(state.borrow().plays[0].starts_with('p'), "{chart}");
}

#[test]
fn saved_selection_waits_for_the_initial_library_scan() {
    let mut full = library();
    full.resume = Some(("u-two".into(), Some(3)));
    full.style = Some("dance-double".into());
    full.closed = full
        .songs
        .iter()
        .map(|s| s.pack.clone())
        .filter(|p| p.as_deref() != Some("My Pack"))
        .collect();
    let mut initial = full.clone();
    initial.songs.retain(|s| !s.removable);
    initial.loading = true;
    let (mut h, state, calls, feed) = shelled(initial, None);
    assert!(
        !calls
            .borrow()
            .iter()
            .any(|c| matches!(c, SelectCall::Place(_))),
        "temporary initial selection must not overwrite the saved one"
    );
    feed.borrow_mut().data = Some(full);
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.5);
    assert_eq!(state.borrow().song, "u-two");
    assert_eq!(last_place(&calls).song.as_deref(), Some("u-two"));
    assert_eq!(last_place(&calls).chart, Some(3));
    assert_eq!(last_place(&calls).open.as_deref(), Some("pack:my pack"));
}

#[test]
fn saved_selection_does_not_reopen_a_collapsed_pack() {
    let mut data = library();
    data.closed = data.songs.iter().map(|s| s.pack.clone()).collect();
    data.resume = Some(("u-two".into(), Some(3)));
    let (_h, state, calls, _) = shelled(data, None);
    assert_eq!(
        state.borrow().items,
        7,
        "all seven packs have only their header"
    );
    assert!(last_place(&calls).open.is_none());
}

#[test]
fn missing_saved_song_settles_when_the_scan_finishes() {
    let mut data = library();
    data.resume = Some(("gone".into(), None));
    data.loading = true;
    let (mut h, _, calls, feed) = shelled(data.clone(), None);
    assert!(
        !calls
            .borrow()
            .iter()
            .any(|c| matches!(c, SelectCall::Place(_)))
    );
    data.loading = false;
    feed.borrow_mut().data = Some(data);
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.5);
    assert!(
        calls
            .borrow()
            .iter()
            .any(|c| matches!(c, SelectCall::Place(_)))
    );
}

#[test]
fn saved_open_pack_waits_for_its_header_even_without_a_song() {
    let mut full = library();
    full.resume_pack = Some("pack:my pack".into());
    full.closed = full
        .songs
        .iter()
        .map(|s| s.pack.clone())
        .filter(|p| p.as_deref() != Some("My Pack"))
        .collect();
    let mut initial = full.clone();
    initial.songs.retain(|s| !s.removable);
    initial.loading = true;
    let (mut h, _, calls, feed) = shelled(initial, None);
    assert!(
        !calls
            .borrow()
            .iter()
            .any(|c| matches!(c, SelectCall::Place(_)))
    );
    feed.borrow_mut().data = Some(full);
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.5);
    assert_eq!(last_place(&calls).open.as_deref(), Some("pack:my pack"));
}

#[test]
fn saved_chart_is_restored_before_the_first_frame_and_survives_resize() {
    let mut data = library();
    data.resume = Some(("some-things-must".into(), Some(0)));
    let (mut h, _, calls, _) = shelled(data, None);
    assert_eq!(last_place(&calls).song.as_deref(), Some("some-things-must"));
    assert_eq!(last_place(&calls).chart, Some(0));
    h.send(crate::UiEvent::Resize {
        size: [844.0, 390.0],
        ratio: 1.0,
    });
    h.run(0.3);
    assert_eq!(last_place(&calls).chart, Some(0));
}

/// Where the chosen song's row stands in the list, from the list's top:
/// drawn whole, inside the list's own rectangle.
fn chosen_row(h: &Harness, state: &SharedTheme, what: &str) -> f32 {
    let list = h.ui.bounds("Wheel").unwrap();
    let row = state.borrow().selected_row.clone();
    let row = row.filter(|r| h.actor(r).visible);
    let row = row.and_then(|r| h.ui.bounds(&r));
    let row = row.unwrap_or_else(|| panic!("{what}: the chosen row is out of the list"));
    assert!(
        row[1] >= list[1] - 0.5 && row[3] <= list[3] + 0.5,
        "{what}: {row:?} in {list:?}"
    );
    row[1] - list[1]
}

/// [`library`] with a pack of a hundred songs, `far-000` on, the one open.
fn a_hundred() -> Data {
    let mut data = library();
    let one = data.songs.iter().find(|s| s.id == "u-one").unwrap().clone();
    for i in 0..100 {
        let mut song = one.clone();
        song.id = format!("far-{i:03}");
        song.title = song.id.clone();
        song.pack = Some("A Hundred".into());
        data.songs.push(song);
    }
    data.closed = data.songs.iter().map(|s| s.pack.clone()).collect();
    data.closed.retain(|p| p.as_deref() != Some("A Hundred"));
    data
}

/// Round SM4: a wide list's chosen row stands on the wheel's focus line
/// from the first frame, whatever the window's shape (a list is made for
/// the design's wheel before the window is known), in a CPU practice
/// room too, whose status line takes its room from the wheel.
#[test]
fn a_wide_lists_chosen_row_stands_on_its_line_at_the_first_frame() {
    use crate::state::ratings::{Source, set_mode};
    let mut off = Vec::new();
    let mut data = a_hundred();
    data.resume = Some(("far-045".into(), Some(0)));
    for source in [Source::Song, Source::Estimate] {
        set_mode(source);
        for size in [
            [1280.0, 720.0],
            [1280.0, 800.0],
            [1440.0, 900.0],
            [1280.0, 1024.0],
        ] {
            for room in [false, true] {
                let env = env();
                let state = env.state.clone();
                let mut h = Harness::new(DESIGN, size, 1.0, TextMode::Mirror);
                if room {
                    let room = crate::state::room::RoomClient::shared(0, 1);
                    h.push(sample::room_select(&env, room, data.clone()));
                } else {
                    let open: OpenFn = Rc::new(|_, _| {});
                    let play: PlayFn = Rc::new(|_, _, _, _| {});
                    h.push(SelectScreen::new(env, data.clone(), None, play, open));
                }
                for time in ["first", "later"] {
                    h.frame(0.0);
                    assert_eq!(state.borrow().song, "far-045");
                    let row = h.ui.bounds(&state.borrow().selected_row.clone().unwrap());
                    let list = h.ui.bounds("Wheel").unwrap();
                    let past = row.map(|r| (r[1] + r[3] - list[1] - list[3]) / 2.0);
                    // A pixel for the gap a row leaves under it.
                    if past.is_none_or(|p| p.abs() > 1.5) {
                        off.push(format!("{source:?} {size:?} room {room}, {time}: {past:?}"));
                    }
                    h.run(1.0);
                }
            }
        }
    }
    assert!(off.is_empty(), "{off:#?}");
}

/// Round SM3: a saved song far down an opened pack shows in the list from
/// the first frame, on a phone as on a wide window, stays where it is as
/// the songs' data comes again, and is there again coming back from its
/// play and as the window changes its layout.
#[test]
fn a_saved_song_far_down_its_pack_is_in_the_list_at_the_first_frame() {
    // As the app opens it: the DDI estimate shown, its rows filled again
    // as the first frame finds that out.
    crate::state::ratings::set_mode(crate::state::ratings::Source::Estimate);
    let mut data = a_hundred();
    let sizes = [
        ([390.0, 844.0], COMPACT),
        ([844.0, 390.0], COMPACT),
        ([1280.0, 720.0], DESIGN),
    ];
    let open = |data: &Data, size: [f32; 2], design: [f32; 2]| {
        let e = env();
        let state = e.state.clone();
        let calls: Calls = Rc::default();
        let c = calls.clone();
        let feed: SharedFeed = Rc::default();
        let play: PlayFn = Rc::new(|_, _, _: &Env, _| {});
        let shell: ShellFn = Rc::new(move |call, _| c.borrow_mut().push(call));
        let mut h = Harness::new(design, size, 1.0, TextMode::Mirror);
        h.push(
            SelectScreen::new(e, data.clone(), None, play, Rc::new(|_, _| {}))
                .with_shell(shell, feed.clone()),
        );
        h.frame(0.0);
        (h, state, calls, feed)
    };
    for k in [0, 20, 45, 95, 99] {
        let id = format!("far-{k:03}");
        data.resume = Some((id.clone(), Some(0)));
        for (size, design) in sizes {
            let what = format!("{id} at {size:?}");
            let (mut h, state, calls, feed) = open(&data, size, design);
            assert_eq!(state.borrow().song, id);
            let at = chosen_row(&h, &state, &what);
            h.run(1.0);
            assert_eq!(chosen_row(&h, &state, &what), at, "{what}, later");
            feed.borrow_mut().data = Some(data.clone());
            h.ui.broadcast(crate::Message::new(FEED));
            h.run(0.5);
            assert_eq!(chosen_row(&h, &state, &what), at, "{what}, its data again");
            // Back from its play: a new screen with the place told.
            let place = last_place(&calls);
            let mut back = data.clone();
            back.resume = place.song.map(|s| (s, place.chart));
            let (mut h, state, _, _) = open(&back, size, design);
            assert_eq!(state.borrow().song, id);
            chosen_row(&h, &state, &format!("{what}, back from its play"));
            for (size, design) in sizes {
                h.ui.set_design(design);
                h.send(crate::UiEvent::Resize { size, ratio: 1.0 });
                h.frame(0.0);
                chosen_row(&h, &state, &format!("{what}, then at {size:?}"));
            }
        }
    }
}

#[test]
fn refreshing_pack_art_keeps_the_selected_header_and_only_one_pack_open() {
    let data = library();
    let (mut h, state, _, feed) = shelled(data.clone(), Some("u-one"));
    h.key("ArrowUp", "ArrowUp");
    h.run(0.3);
    assert_eq!(state.borrow().header.as_deref(), Some("My Pack"));
    feed.borrow_mut().data = Some(data);
    h.ui.broadcast(crate::Message::new(FEED));
    h.run(0.5);
    assert_eq!(state.borrow().header.as_deref(), Some("My Pack"));
    assert_eq!(state.borrow().closed.len(), 6);
}

#[test]
fn quick_opposite_pairs_do_not_publish_temporary_song_changes() {
    for pad in [false, true] {
        let (mut h, s, calls, _) = shelled(library(), Some("some-things-must"));
        let song = s.borrow().song.clone();
        let preferred = s.borrow().preferred.clone();
        let before = calls
            .borrow()
            .iter()
            .filter(|c| matches!(c, SelectCall::Selected { .. }))
            .count();
        for key in ["ArrowUp", "ArrowUp", "ArrowDown", "ArrowDown"] {
            if pad {
                let a = if key == "ArrowUp" {
                    crate::MenuAction::Up
                } else {
                    crate::MenuAction::Down
                };
                h.pad(a, true);
                h.pad(a, false);
            } else {
                h.key(key, key);
            }
            h.run(0.06);
            assert_eq!(s.borrow().song, song);
        }
        h.run(0.5);
        assert_eq!(s.borrow().song, song);
        assert_eq!(s.borrow().preferred, preferred);
        assert_eq!(
            calls
                .borrow()
                .iter()
                .filter(|c| matches!(c, SelectCall::Selected { .. }))
                .count(),
            before
        );
    }
}

#[test]
fn blur_and_overlays_stop_a_held_song_navigation() {
    for blur in [false, true] {
        let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
        h.key_down("ArrowDown", "ArrowDown");
        h.run(0.45);
        if blur {
            h.send(crate::UiEvent::Focus(false));
        } else {
            h.key("Slash", "/");
        }
        let song = s.borrow().song.clone();
        h.run(1.0);
        assert_eq!(s.borrow().song, song);
    }
}

fn pad_press(h: &mut Harness, action: crate::MenuAction) {
    h.pad(action, true);
    h.pad(action, false);
    h.run(0.6);
}

#[test]
fn a_pad_reaches_the_search_field_and_leaves_it_where_the_list_was() {
    use crate::MenuAction::{Back, Down, Left, Right, Start, Up};
    // In a browser: a controller cannot start typing.
    let (mut h, s, calls, _) = shelled(library(), Some("some-things-must"));
    for _ in 0..3 {
        pad_press(&mut h, Up);
    }
    assert_eq!(s.borrow().header.as_deref(), Some("Bundled songs"));
    assert_eq!(h.ui.focused(), Some("Wheel"));
    // A fresh Up on the first row: the field.
    pad_press(&mut h, Up);
    assert_eq!(h.ui.focused(), Some("Search"));
    // Down goes back to the list as it was (no move).
    pad_press(&mut h, Down);
    assert_eq!(h.ui.focused(), Some("Wheel"));
    assert_eq!(s.borrow().header.as_deref(), Some("Bundled songs"));
    // Back does too, and stays on song select.
    pad_press(&mut h, Up);
    assert_eq!(h.ui.focused(), Some("Search"));
    pad_press(&mut h, Back);
    assert_eq!(h.ui.focused(), Some("Wheel"));
    assert_eq!(s.borrow().header.as_deref(), Some("Bundled songs"));
    assert!(!calls.borrow().contains(&SelectCall::Leave));
    // Start on the field asks for a key or a tap; the pack stays open.
    pad_press(&mut h, Up);
    let items = s.borrow().items;
    pad_press(&mut h, Start);
    assert!(h.ui.text_field().is_none());
    assert_eq!(h.ui.focused(), Some("Search"));
    assert_eq!(s.borrow().items, items, "the header was not toggled");
    assert!(
        s.borrow()
            .hints
            .iter()
            .any(|t| t.contains("Press / or tap the field to type.")),
        "{:?}",
        s.borrow().hints
    );
    // Along the header and back; Back from the list then leaves.
    pad_press(&mut h, Right);
    assert_eq!(h.ui.focused(), Some("Mod0"));
    pad_press(&mut h, Left);
    assert_eq!(h.ui.focused(), Some("Search"));
    pad_press(&mut h, Down);
    pad_press(&mut h, Back);
    assert!(calls.borrow().contains(&SelectCall::Leave));
}

#[test]
fn a_pad_types_searches_and_clears_where_typing_needs_no_gesture() {
    use crate::MenuAction::{Back, Down, Right, Start, Up};
    // Desktop: Start on the field types (on a keyboard).
    let (mut h, s, _, _) = shelled_with(library(), Some("some-things-must"), false);
    for _ in 0..4 {
        pad_press(&mut h, Up);
    }
    assert_eq!(h.ui.focused(), Some("Search"));
    pad_press(&mut h, Start);
    assert!(h.ui.text_field().is_some());
    h.sync("Swe", [3, 3], None);
    h.run(0.2);
    assert!(s.borrow().popup);
    // Back closes the popup, then stops typing; the filter stays.
    pad_press(&mut h, Back);
    assert!(!s.borrow().popup);
    assert!(h.ui.text_field().is_some());
    pad_press(&mut h, Back);
    assert!(h.ui.text_field().is_none());
    assert_eq!(h.ui.focused(), Some("Wheel"));
    assert_eq!(s.borrow().search, "Swe");
    assert_eq!(s.borrow().song, "Sweeteners");
    // Start submits as Enter does: to the songs found.
    for _ in 0..3 {
        pad_press(&mut h, Up);
    }
    assert_eq!(h.ui.focused(), Some("Search"));
    pad_press(&mut h, Start);
    assert!(h.ui.text_field().is_some());
    pad_press(&mut h, Start);
    assert!(h.ui.text_field().is_none());
    assert_eq!(h.ui.focused(), Some("Wheel"));
    assert_eq!(s.borrow().song, "Sweeteners");
    // Down while typing leaves for the list where it was.
    let song = s.borrow().song.clone();
    for _ in 0..3 {
        pad_press(&mut h, Up);
    }
    assert_eq!(h.ui.focused(), Some("Search"));
    let header_now = s.borrow().header.clone();
    pad_press(&mut h, Start);
    pad_press(&mut h, Down);
    assert!(h.ui.text_field().is_none());
    assert_eq!(h.ui.focused(), Some("Wheel"));
    assert_eq!(s.borrow().header, header_now);
    // The field's Clear is next along the header while there is text.
    pad_press(&mut h, Up);
    assert_eq!(h.ui.focused(), Some("Search"));
    pad_press(&mut h, Right);
    assert_eq!(h.ui.focused(), Some("ClearSearch"));
    pad_press(&mut h, Start);
    assert_eq!(s.borrow().search, "");
    assert_eq!(h.ui.focused(), Some("Wheel"));
    assert_eq!(s.borrow().song, song);
}

#[test]
fn a_held_up_stops_on_the_first_row_and_a_fresh_one_goes_on_to_the_field() {
    use crate::MenuAction::Up;
    let (mut h, s, _, _) = shelled(library(), Some("some-things-must"));
    h.pad(Up, true);
    h.run(2.0);
    assert_eq!(h.ui.focused(), Some("Wheel"));
    assert_eq!(s.borrow().header.as_deref(), Some("Bundled songs"));
    h.pad(Up, false);
    h.run(0.6);
    assert_eq!(h.ui.focused(), Some("Wheel"));
    pad_press(&mut h, Up);
    assert_eq!(h.ui.focused(), Some("Search"));
}

/// The gains the shell heard from the quick volume, in order.
fn volume_calls(calls: &Calls) -> Vec<f32> {
    calls
        .borrow()
        .iter()
        .filter_map(|c| match c {
            SelectCall::Volume(g) => Some(*g),
            _ => None,
        })
        .collect()
}

fn volume_shown(h: &Harness) -> bool {
    h.ui.bounds("Volume.Popup").is_some()
}

/// The quick volume right of the search: the mouse over it shows its
/// slider and a click mutes (another brings the level back); a tap
/// (touch, no hover) shows it first and mutes from the next, a press
/// elsewhere hides it. The shell hears every change, the settings keep
/// it.
#[test]
fn the_quick_volume_shows_on_hover_or_a_tap_and_then_mutes() {
    use crate::state::settings::{DEFAULT_VOLUME, Settings};
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let (mut h, _, calls, _) = shelled(sample::select(), None);
    assert!(!volume_shown(&h));
    // Between the search and More.
    let (search, volume, more) = (
        h.ui.bounds("Search").unwrap(),
        h.ui.bounds("Volume").unwrap(),
        h.ui.bounds("More").unwrap(),
    );
    assert!(search[2] < volume[0] && volume[2] < more[0]);
    let same = |a: f32, b: f32| (a - b).abs() < 1e-4;
    // The mouse: over it, the slider; a click mutes, the next unmutes.
    h.hover(h.centre("Volume.Button"));
    h.run(0.1);
    assert!(volume_shown(&h));
    h.tap(PointerKind::Mouse, "Volume.Button");
    h.run(0.1);
    assert_eq!(Settings::load().volume, 0.0);
    assert_eq!(volume_calls(&calls), [0.0]);
    h.tap(PointerKind::Mouse, "Volume.Button");
    h.run(0.1);
    assert!(same(Settings::load().volume, DEFAULT_VOLUME));
    assert!(volume_shown(&h), "still over it");
    // Off it: gone after a moment, not at once.
    h.hover([300.0, 600.0]);
    h.run(0.1);
    assert!(volume_shown(&h));
    h.run(0.4);
    assert!(!volume_shown(&h));
    // A tap: shown, nothing muted; the next tap mutes.
    h.tap(PointerKind::Touch, "Volume.Button");
    h.run(0.1);
    assert!(volume_shown(&h));
    assert!(same(Settings::load().volume, DEFAULT_VOLUME));
    h.tap(PointerKind::Touch, "Volume.Button");
    h.run(0.1);
    assert_eq!(Settings::load().volume, 0.0);
    // It stays up until a press elsewhere.
    h.run(1.0);
    assert!(volume_shown(&h));
    h.tap_at(PointerKind::Touch, h.centre("Info"));
    h.run(0.1);
    assert!(!volume_shown(&h));
    assert_eq!(volume_calls(&calls).len(), 3);
}

/// Along the slider: a drag moves the preview's level as it goes and
/// keeps it in the settings when released; a wheel over it steps it.
#[test]
fn the_quick_volumes_slider_follows_a_drag_and_the_wheel() {
    use crate::state::settings::{Settings, slider_to_volume};
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let (mut h, _, calls, _) = shelled(sample::select(), None);
    let stored = Settings::load().volume;
    h.hover(h.centre("Volume.Button"));
    h.run(0.1);
    let popup = h.ui.bounds("Volume.Popup").unwrap();
    let x = (popup[0] + popup[2]) / 2.0;
    // The track's bottom is 14 above the slider's, its top 42 below the
    // slider's top (the plain look's).
    let (top, bottom) = (popup[1] + 42.0, popup[3] - 14.0);
    h.pointer(
        1,
        PointerKind::Mouse,
        crate::PointerPhase::Down,
        [x, bottom],
    );
    h.run(0.05);
    assert_eq!(volume_calls(&calls), [0.0]);
    assert_eq!(Settings::load().volume, stored, "not kept while held");
    let half = [x, (top + bottom) / 2.0];
    h.pointer(1, PointerKind::Mouse, crate::PointerPhase::Move, half);
    h.run(0.05);
    h.pointer(
        1,
        PointerKind::Mouse,
        crate::PointerPhase::Move,
        [x, top - 30.0],
    );
    h.run(0.05);
    h.pointer(
        1,
        PointerKind::Mouse,
        crate::PointerPhase::Up,
        [x, top - 30.0],
    );
    h.run(0.05);
    let heard = volume_calls(&calls);
    assert!(heard.contains(&slider_to_volume(0.5)), "{heard:?}");
    assert_eq!(heard.last(), Some(&1.0));
    assert_eq!(Settings::load().volume, 1.0);
    // A notch down over the button: a step down.
    h.wheel_lines(h.centre("Volume.Button"), [0.0, 1.0]);
    h.run(0.05);
    assert_eq!(Settings::load().volume, slider_to_volume(0.95));
}

/// Keys and pads: the volume sits in the header's row before More; its
/// focus shows the slider, Up and Down step it, Start mutes, Back goes
/// back to the list.
#[test]
fn a_pad_reaches_the_quick_volume_in_the_header() {
    use crate::MenuAction::{Back, Down, Left, Start, Up};
    use crate::state::settings::{Settings, slider_to_volume};
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let mut s = Settings::load();
    s.volume = slider_to_volume(0.5);
    s.save();
    let (mut h, _, calls, _) = shelled(library(), Some("some-things-must"));
    // Up to the search, then along the header: More is its last.
    while h.ui.focused() == Some("Wheel") {
        pad_press(&mut h, Up);
    }
    for _ in 0..12 {
        if h.ui.focused() == Some("More") {
            break;
        }
        pad_press(&mut h, crate::MenuAction::Right);
    }
    assert_eq!(h.ui.focused(), Some("More"));
    pad_press(&mut h, Left);
    assert_eq!(h.ui.focused(), Some("Volume"));
    assert!(volume_shown(&h));
    pad_press(&mut h, Up);
    assert_eq!(Settings::load().volume, slider_to_volume(0.55));
    pad_press(&mut h, Down);
    pad_press(&mut h, Down);
    assert_eq!(Settings::load().volume, slider_to_volume(0.45));
    pad_press(&mut h, Start);
    assert_eq!(Settings::load().volume, 0.0);
    pad_press(&mut h, Start);
    assert_eq!(Settings::load().volume, slider_to_volume(0.45));
    assert_eq!(volume_calls(&calls).len(), 5);
    pad_press(&mut h, Back);
    assert_eq!(h.ui.focused(), Some("Wheel"));
    h.run(0.5);
    assert!(!volume_shown(&h));
}

/// What song select told its shell of showing, in order: `Shown` and
/// the songs `Selected` after the first.
fn shown_calls(calls: &Calls, from: usize) -> Vec<String> {
    calls.borrow()[from..]
        .iter()
        .filter_map(|c| match c {
            SelectCall::Shown(s) => Some(format!("shown {s}")),
            SelectCall::Selected { song, .. } => Some(format!("selected {song:?}")),
            _ => None,
        })
        .collect()
}

/// A screen over song select that closes on Start.
pub(super) struct Cover;

impl crate::Screen for Cover {
    fn name(&self) -> &str {
        "cover"
    }

    fn build(&mut self, _cx: &mut crate::Cx) -> ddi_actor::Actor {
        ddi_actor::Actor::new(ddi_actor::Kind::Frame(vec![]))
    }

    fn input(
        &mut self,
        input: &crate::Input,
        _root: &mut ddi_actor::Actor,
        cx: &mut crate::Cx,
    ) -> crate::Handled {
        if matches!(
            input,
            crate::Input::Menu {
                action: crate::MenuAction::Start,
                ..
            }
        ) {
            cx.close(true);
            return crate::Handled::Yes;
        }
        crate::Handled::No
    }
}

/// Song select tells its shell it shows at first, that it no longer does
/// under another screen, and again (its song first) once uncovered; a
/// dialog over it changes nothing.
#[test]
fn song_select_tells_the_shell_when_it_shows() {
    let (mut h, _, calls, _) = shelled(library(), Some("sweeteners"));
    assert_eq!(
        shown_calls(&calls, 0),
        ["selected Some(\"sweeteners\")", "shown true"]
    );
    // A dialog (More): nothing.
    let n = calls.borrow().len();
    h.tap(PointerKind::Mouse, "More");
    h.run(0.3);
    assert_eq!(top(&h), "editor-actions");
    h.key("Escape", "Escape");
    h.run(0.3);
    assert!(
        shown_calls(&calls, n).is_empty(),
        "{:?}",
        shown_calls(&calls, n)
    );
    // Covered, then uncovered.
    let n = calls.borrow().len();
    h.push(Cover);
    assert_eq!(shown_calls(&calls, n), ["shown false"]);
    h.run(0.3);
    h.key("Enter", "Enter");
    h.run(0.5);
    assert_eq!(
        shown_calls(&calls, n),
        ["shown false", "selected Some(\"sweeteners\")", "shown true"]
    );
}

/// A still mouse over the wheel: no hit test while nothing changes, the
/// hover following the rows when a wheel's notch moves them under it.
#[test]
fn a_still_mouse_is_picked_again_only_when_something_moves() {
    let (mut h, _) = select([1280.0, 720.0], DESIGN, false);
    let row = (0..12)
        .map(|k| format!("Wheel#{k}"))
        .find(|n| h.ui.bounds(n).is_some_and(|b| b[3] > b[1]))
        .unwrap();
    let at = h.centre(&row);
    h.hover(at);
    h.run(1.0);
    let row_of = |h: &Harness| h.ui.hovered().into_iter().find(|n| n.starts_with("Wheel#"));
    let hovered = row_of(&h);
    assert!(hovered.is_some(), "{:?}", h.ui.hovered());
    let picks = h.ui.picks();
    h.run(1.0);
    assert_eq!(h.ui.picks(), picks, "no hit test while nothing moves");
    // A notch scrolls the rows under the mouse: the hover follows.
    h.wheel_lines(at, [0.0, 3.0]);
    h.run(1.0);
    assert_ne!(row_of(&h), hovered);
    assert!(
        h.ui.problems().iter().all(|p| !p.contains("hover")),
        "{:?}",
        h.ui.problems()
    );
}

/// The announcer's lines song select asks for (plan `announcers`,
/// step 5): the intro as it shows, then a chosen chart's comment in 5.1's
/// order.
#[test]
fn song_select_asks_for_its_intro_and_each_chosen_charts_comment() {
    use super::select::{HARD_COMMENT_METER, comment};
    use crate::request::UiRequest;
    use ddi_library::announcer::{Comment, Line};
    let announced = |h: &Harness| -> Vec<Line> {
        h.requests
            .iter()
            .filter_map(|r| match r {
                UiRequest::Announce(l) => Some(l.line),
                _ => None,
            })
            .collect()
    };
    let (mut h, s, _, _) = shelled(library(), Some("u-one"));
    assert_eq!(announced(&h), [Line::SelectMusicIntro]);
    h.key("Enter", "Enter");
    h.run(0.2);
    assert!(
        s.borrow().status.starts_with("PLAYED u-one"),
        "{}",
        s.borrow().status
    );
    assert_eq!(
        announced(&h),
        [Line::SelectMusicIntro, Line::SelectMusic(Comment::New)]
    );
    // The comment's order: this run's, never played, hard, general.
    let started = 1_000.0;
    let best = |last_played: f64| Best {
        last_played,
        ..Default::default()
    };
    let chart = |meter: u32, best: Option<Best>| ChartEntry {
        meter,
        best,
        ..Default::default()
    };
    assert_eq!(
        comment(&chart(12, Some(best(1_500.0))), started),
        Comment::Repeat
    );
    assert_eq!(comment(&chart(12, None), started), Comment::New);
    assert_eq!(
        comment(&chart(HARD_COMMENT_METER, Some(best(500.0))), started),
        Comment::Hard
    );
    assert_eq!(
        comment(&chart(9, Some(best(500.0))), started),
        Comment::General
    );
    // No clock (a run that never knew when it began): nothing is this run's.
    assert_eq!(comment(&chart(9, Some(best(500.0))), 0.0), Comment::General);
}

/// Step 5 of plan `announcer-revamp` (round S5b): the comment of a chart
/// started where the player model is read, in C4's order (chasing, a
/// favorite, a stretch or comfortable, then 5.1's four), each of ours
/// asked with 5.1's comment for the chart after it; an Unknown stretch
/// keeps 5.1's rule exactly, and no model at all (the history not loaded)
/// says 5.1's comment alone.
#[test]
fn a_started_chart_gets_the_player_models_comment_in_order() {
    use super::select::start_comment;
    use crate::state::history::model::{ChartFacts, Chase, Stretch};
    use ddi_library::announcer::{Asked, Comment, Line};
    const DAY: f64 = 86_400_000.0;
    let (started, now) = (1_000.0 * DAY, 1_001.0 * DAY);
    let earlier = started - 10.0 * DAY;
    let chart = |meter: u32, facts: Option<ChartFacts>| ChartEntry {
        meter,
        best: Some(Best {
            last_played: earlier,
            ..Default::default()
        }),
        facts,
        ..Default::default()
    };
    let facts = |last_played: Option<f64>, stretch: Stretch| ChartFacts {
        last_played,
        chase: None,
        stretch,
    };
    let chase = |third_last: f64, since_best: u32, close: bool| Chase {
        plays: 5,
        third_last: Some(third_last),
        since_best,
        close,
    };
    let today = |c| Asked::from(Line::SelectMusic(c));
    let ours = |c, or| Asked {
        line: Line::SelectMusic(c),
        or: Some(Line::SelectMusic(or)),
    };
    let ask = |chart: &ChartEntry, favorite| start_comment(chart, favorite, started, now);

    // No model (the history not loaded): 5.1's rule on the best, alone,
    // even for a favorite.
    assert_eq!(ask(&chart(12, None), true), today(Comment::Hard));
    assert_eq!(ask(&chart(9, None), false), today(Comment::General));
    // Unknown: 5.1's four exactly, read from any play of the chart.
    let unknown = |last| Some(facts(last, Stretch::Unknown));
    assert_eq!(
        ask(&chart(12, unknown(Some(earlier))), false),
        today(Comment::Hard)
    );
    assert_eq!(
        ask(&chart(9, unknown(Some(earlier))), false),
        today(Comment::General)
    );
    assert_eq!(ask(&chart(12, unknown(None)), false), today(Comment::New));
    assert_eq!(
        ask(&chart(12, unknown(Some(started + 1.0))), false),
        today(Comment::Repeat)
    );
    // Fair says nothing of its own, and never hard: the player's level
    // is known.
    let fair = |last| Some(facts(last, Stretch::Fair));
    assert_eq!(
        ask(&chart(12, fair(Some(earlier))), false),
        today(Comment::General)
    );
    assert_eq!(ask(&chart(12, fair(None)), false), today(Comment::New));
    // A stretch (and Out of reach, which says the same), comfortable.
    for s in [Stretch::AStretch, Stretch::OutOfReach] {
        assert_eq!(
            ask(&chart(12, Some(facts(Some(earlier), s))), false),
            ours(Comment::Stretch, Comment::Hard)
        );
    }
    assert_eq!(
        ask(&chart(12, Some(facts(None, Stretch::Comfortable))), false),
        ours(Comment::Comfortable, Comment::New)
    );
    // A favorite before them, Unknown or known.
    for s in [Stretch::Unknown, Stretch::Comfortable, Stretch::AStretch] {
        assert_eq!(
            ask(&chart(9, Some(facts(Some(earlier), s))), true),
            ours(Comment::Favorite, Comment::General)
        );
    }
    // Chasing before all: three plays in the last 30 days, the best not
    // improved in three, and the next letter close (any ruleset with
    // letters) or the chart Fair or A stretch.
    let chasing = |stretch, chase| {
        Some(ChartFacts {
            last_played: Some(started + 1.0),
            chase: Some(chase),
            stretch,
        })
    };
    let recent = now - 2.0 * DAY;
    for (stretch, close) in [
        (Stretch::Unknown, true),
        (Stretch::Fair, false),
        (Stretch::AStretch, false),
        (Stretch::Comfortable, true),
    ] {
        assert_eq!(
            ask(&chart(12, chasing(stretch, chase(recent, 3, close))), true),
            ours(Comment::Chasing, Comment::Repeat),
            "{stretch:?}, close {close}"
        );
    }
    // Not chasing: the best improved within three plays, the third last
    // play too long ago, or neither close nor a fair stretch.
    let not = [
        chasing(Stretch::Fair, chase(recent, 2, true)),
        chasing(Stretch::Fair, chase(now - 31.0 * DAY, 3, true)),
        chasing(Stretch::Comfortable, chase(recent, 3, false)),
        chasing(Stretch::OutOfReach, chase(recent, 5, false)),
    ];
    let expect = [
        today(Comment::Repeat),
        today(Comment::Repeat),
        ours(Comment::Comfortable, Comment::Repeat),
        ours(Comment::Stretch, Comment::Repeat),
    ];
    for (f, e) in not.into_iter().zip(expect) {
        assert_eq!(ask(&chart(12, f), false), e, "{f:?}");
    }
}

/// The bars as the top screen draws them: the header's and the footer's
/// boxes and alphas.
fn bars(h: &Harness) -> ([f32; 4], [f32; 4], f32, f32) {
    (
        h.ui.bounds("Header").expect("a header"),
        h.ui.bounds("Footer").expect("a footer"),
        h.actor("Header").current().diffuse()[3],
        h.actor("Footer").current().diffuse()[3],
    )
}

#[test]
fn the_bars_stay_put_from_song_select_to_options_and_back() {
    let (mut h, s) = select([1280.0, 720.0], DESIGN, false);
    let rest = bars(&h);
    assert_eq!((rest.2, rest.3), (1.0, 1.0));
    h.tap(PointerKind::Mouse, "Link.Options");
    let mut screens = Vec::new();
    for _ in 0..40 {
        h.frame(1.0 / 60.0);
        assert_eq!(bars(&h), rest, "the bars moved on {:?}", s.borrow().screen);
        screens.push(s.borrow().screen.clone());
    }
    assert_eq!(s.borrow().screen, "options");
    // The rest of the screen did move: options' rows came in.
    h.key("Escape", "Escape");
    for _ in 0..40 {
        h.frame(1.0 / 60.0);
        assert_eq!(bars(&h), rest, "the bars moved on {:?}", s.borrow().screen);
    }
    assert_eq!(s.borrow().screen, "select");
}

#[test]
fn the_bars_still_come_and_go_with_a_screen_without_them() {
    let env = env();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(sample::start_screen(&env, false));
    h.run(0.5);
    h.key("a", "a");
    h.key("Enter", "Enter");
    // The start menu leaves, then song select comes in, its header from
    // above.
    let mut entering = false;
    for _ in 0..40 {
        h.frame(1.0 / 60.0);
        if env.state.borrow().screen == "select"
            && let Some(a) = h.ui.actor("Header")
        {
            entering |= a.current().diffuse()[3] < 1.0;
        }
    }
    assert!(entering, "the header did not come in");
    let rest = bars(&h);
    // Back to the start menu: the header leaves with the screen.
    h.key("Escape", "Escape");
    h.frame(0.05);
    let (header, _, alpha, _) = bars(&h);
    assert!(alpha < 1.0 || header[1] < rest.0[1], "{header:?} {alpha}");
}

#[test]
fn held_bars_stay_unseen_until_the_reveal() {
    let env = env();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.ui.hold_entrances(true);
    h.push(sample::select_screen(&env, None));
    h.run(0.5);
    assert_eq!(h.actor("Header").current().diffuse()[3], 0.0);
    assert_eq!(h.actor("Footer").current().diffuse()[3], 0.0);
    h.ui.reveal();
    h.run(0.5);
    assert_eq!(h.actor("Header").current().diffuse()[3], 1.0);
    assert_eq!(h.actor("Footer").current().diffuse()[3], 1.0);
}

#[test]
fn a_ui_carries_the_bars_over_from_another() {
    let env = env();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.ui.carry_bars(true);
    h.push(sample::select_screen(&env, None));
    h.frame(1.0 / 60.0);
    assert_eq!(h.actor("Header").current().diffuse()[3], 1.0);
    let at = h.ui.bounds("Header").expect("a header");
    h.run(0.5);
    assert_eq!(h.ui.bounds("Header"), Some(at));
}

/// The results' line waiting its beat after the reveal (`Reveal.SayAfter`
/// above 0) keeps the screen's frames coming until it is said: a shell
/// that draws only while the UI asks (as both do) would otherwise never
/// tell it, nothing else moving on a plain look (review 2).
#[test]
fn a_results_line_waiting_its_beat_is_said_without_another_event() {
    use super::data::{CountForm, Counted, GradeReveal, ResultsKind};
    use super::results::{ActionFn, ResultsActions, ResultsScreen};
    use crate::look::{Look, Spec, WheelPlace};
    use ddi_actor::{Actor, Rgba};

    /// The plain look, its line said half a second after the reveal.
    struct SaysLater;
    impl Look for SaysLater {
        fn component(&self, name: &str, spec: &Spec) -> Option<Actor> {
            Plain.component(name, spec)
        }
        fn color(&self, name: &str) -> Option<Rgba> {
            Plain.color(name)
        }
        fn wheel(&self, list: &str, distance: f32) -> Option<WheelPlace> {
            Plain.wheel(list, distance)
        }
        fn metric(&self, name: &str) -> Option<f32> {
            (name == "Reveal.SayAfter").then_some(0.5)
        }
    }
    let env = Env::new(
        Rc::new(SaysLater),
        Rc::new(|s| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s)),
    );
    let mut data = sample::results();
    data.kind = ResultsKind::Play;
    data.grade = "B".into();
    data.reveal = Some(GradeReveal {
        ladder: ["D", "C", "B", "A"].map(String::from).to_vec(),
        earned: 2,
        shares: vec![0.0, 0.5, 0.8, 1.0],
        score: Some(Counted {
            value: 8_000.0,
            form: CountForm::Hundredths,
            at_once: false,
        }),
        stats: Vec::new(),
    });
    let log: Rc<RefCell<Vec<&str>>> = Rc::default();
    let said = log.clone();
    let actions = ResultsActions {
        landed: Some(Rc::new(move |_: &Env, _: &mut crate::Cx| said.borrow_mut().push("landed"))
            as ActionFn),
        ..ResultsActions::default()
    };
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(env, data, actions));
    h.run_on_demand(15.0);
    assert_eq!(*log.borrow(), ["landed"]);
}

/// D4 after the landing (review 5, M4): a screen opened over the results
/// once their grade has landed (Settings over them, on desktop an
/// overlay while their sound lingers) tells the shell once more, as
/// covered, so that the voice stops.
#[test]
fn a_screen_over_the_results_after_the_landing_tells_the_shell_covered() {
    use super::data::GradeReveal;
    use super::results::{ActionFn, Landed, ResultsActions, ResultsScreen};
    let env = env();
    let mut data = sample::results();
    data.grade = "B".into();
    data.reveal = Some(GradeReveal {
        ladder: ["D", "C", "B", "A"].map(String::from).to_vec(),
        earned: 2,
        shares: vec![0.0, 0.5, 0.8, 1.0],
        score: None,
        stats: Vec::new(),
    });
    let log: Rc<RefCell<Vec<Landed>>> = Rc::default();
    let said = log.clone();
    let actions = ResultsActions {
        landed: Some(Rc::new(move |env: &Env, _: &mut crate::Cx| {
            said.borrow_mut().push(env.state.borrow().landed)
        }) as ActionFn),
        ..ResultsActions::default()
    };
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(env.clone(), data, actions));
    h.run_on_demand(15.0);
    assert_eq!(*log.borrow(), [Landed::Revealed]);
    h.push(sample::select_screen(&env, None));
    h.run(0.1);
    assert_eq!(*log.borrow(), [Landed::Revealed, Landed::Covered]);
}


/// The play history opens from Freeplay's song select alone (More's item,
/// H and its footer hint): a share's song select and a room's offer none,
/// and their H opens nothing.
#[test]
fn the_play_history_opens_from_freeplays_song_select_alone() {
    use super::data::SharedView;
    use super::select::PlaysFn;
    ddi_l10n::set_language("en");
    let open_with = |data: SelectData, room: bool| {
        let e = env();
        let state = e.state.clone();
        let mut h = Harness::new(DESIGN, DESIGN, 1.0, TextMode::Mirror);
        let calls: Rc<RefCell<Vec<SelectCall>>> = Rc::default();
        let c = calls.clone();
        let shell: ShellFn = Rc::new(move |call, _| c.borrow_mut().push(call));
        let feed: SharedFeed = Rc::new(RefCell::new(Feed::default()));
        let plays: PlaysFn = Rc::new(|_, _| Vec::new());
        let screen = if room {
            let room = crate::state::room::RoomClient::shared(0, 1);
            room.borrow_mut().set_rules_seen(true);
            let orders = super::test_kit::Orders::default();
            sample::room_select(&e, room.clone(), data)
                .with_shell(shell, feed)
                .with_plays(plays)
                .with_room(room.clone(), super::test_kit::shell(&room, &orders))
        } else {
            let play: PlayFn = Rc::new(|_, _, _: &Env, _| {});
            let open: OpenFn = Rc::new(|_: &Env, _| {});
            SelectScreen::new(e, data, None, play, open)
                .with_shell(shell, feed)
                .with_plays(plays)
        };
        h.push(screen);
        h.run(0.5);
        (h, state, calls)
    };
    let history_asked = |calls: &Rc<RefCell<Vec<SelectCall>>>| {
        calls
            .borrow()
            .iter()
            .any(|c| *c == SelectCall::Open("history".into()))
    };
    let mut shared = library();
    shared.shared = Some(SharedView {
        pack: "A friend's pack".into(),
        expires: None,
        ..Default::default()
    });
    for (what, data, room, offered) in [
        ("Freeplay", library(), false, true),
        ("a share", shared, false, false),
        ("a room", library(), true, false),
    ] {
        let (mut h, state, calls) = open_with(data, room);
        // (Freeplay's H hint is the first a full footer leaves out.)
        let hint = state.borrow().hints.iter().any(|t| t.starts_with("H "));
        assert!(offered || !hint, "{what}: {:?}", state.borrow().hints);
        h.tap(PointerKind::Mouse, "More");
        h.run(0.3);
        let item = h.texts().iter().any(|t| t == "Play history");
        assert_eq!(item, offered, "{what}: More {:?}", h.texts());
        h.key("Escape", "Escape");
        h.run(0.3);
        h.key("KeyH", "h");
        h.run(0.3);
        assert_eq!(history_asked(&calls), offered, "{what}: H");
    }
}

/// Upright on a phone in Japanese, the song timing editor's Match this
/// play has a row of its own under −1 and +1 (the bar a row taller);
/// taken, Reset fits beside +1 and the bar is a row shorter again, the
/// layout built anew; a millisecond away from it, the second row is back.
#[test]
fn the_timing_editors_second_row_comes_and_goes() {
    use super::results::{ResultsActions, ResultsScreen};
    assert!(ddi_l10n::set_language("ja"));
    ddi_l10n::set_advanced(false);
    let size = [390.0, 844.0];
    let e = env();
    let state = e.state.clone();
    let actions = ResultsActions {
        offset: Some(Rc::new(|_| {})),
        ..ResultsActions::default()
    };
    let mut h = Harness::new(super::design_for(&Plain, size), size, 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(e, sample::results(), actions));
    h.run(1.0);
    let y = |h: &Harness, n: &str| h.ui.bounds(n).map(|b| (b[1] + b[3]) / 2.0);
    let rows = |h: &Harness| {
        let down = y(h, "OffsetDown").expect("−1");
        let below = |n| y(h, n).map(|v| v > down + 1.0);
        (down, below("UseMean"), below("ResetOffset"))
    };
    let (two, mean, reset) = rows(&h);
    assert_eq!((mean, reset), (Some(true), None));
    h.tap(PointerKind::Mouse, "UseMean");
    h.run(0.3);
    assert_eq!(state.borrow().song_offset, -2);
    let (one, mean, reset) = rows(&h);
    assert_eq!((mean, reset), (None, Some(false)));
    // The bar a row shorter: −1 lower on the screen.
    assert!(one > two + 1.0, "{two} {one}");
    h.tap(PointerKind::Mouse, "OffsetUp");
    h.run(0.3);
    assert_eq!(state.borrow().song_offset, -1);
    let (again, mean, reset) = rows(&h);
    assert_eq!((mean, reset), (Some(true), Some(true)));
    assert!((again - two).abs() < 0.5, "{two} {again}");
    ddi_l10n::set_advanced(true);
    assert!(ddi_l10n::set_language("en"));
}

/// Song select's Share dialog by the rule of Options' Shares dialog: its
/// sentence that the clipboard refused the link, which stays the same,
/// stays through Open and goes with the next Copy.
#[test]
fn a_refused_share_link_is_said_through_open_until_the_next_copy() {
    use super::data::{ShareState, ShareView};
    ddi_l10n::set_language("en");
    let view = Rc::new(RefCell::new(ShareView::default()));
    let mut h = super::test_kit::harness();
    h.push(super::select_dialogs::ShareDialog::new(
        env(),
        "Pack".into(),
        vec!["a".into()],
        Some("Song".into()),
        view.clone(),
        None,
    ));
    h.run(0.3);
    let press = |h: &mut Harness, name: &str| {
        h.tap(PointerKind::Mouse, name);
        h.run(0.1);
    };
    press(&mut h, "Expiry.1w");
    *view.borrow_mut() = ShareView {
        state: ShareState::Done,
        link: "https://w/#/s/abc12345".into(),
        ..ShareView::default()
    };
    h.ui.broadcast(crate::Message::new(super::select::SHARE_CHANGED));
    h.run(0.1);
    let refused = String::from(ddi_l10n::msg::common::copy_refused());
    let says = |h: &Harness| h.texts().contains(&refused);
    press(&mut h, "Copy");
    h.answer_copy(false);
    h.run(0.1);
    assert!(says(&h));
    press(&mut h, "Open");
    assert_eq!(
        h.requested(|r| matches!(r, crate::UiRequest::OpenUrl(_))),
        1
    );
    assert!(says(&h), "after Open");
    h.ui.broadcast(crate::Message::new(super::select::SHARE_CHANGED));
    h.run(0.1);
    assert!(says(&h), "built again after Open");
    press(&mut h, "Copy");
    assert!(!says(&h), "after Copy");
}

/// A list scrolled half a row is cut at its rectangle (its scrollbar's
/// track is as high), above and below, and takes no pointer just past it.
#[test]
fn a_row_scrolled_half_out_is_cut_at_the_lists_edge() {
    use super::data::{ImportReportView, ImportView};
    use super::history::{HistoryScreen, HistorySource};
    use super::select_dialogs::ImportDialog;
    use crate::PointerPhase;
    use crate::state::history::Plays;
    use crate::state::history::tests::{ddi_play, listed_id};
    use ddi_actor::Drawn;
    type Open = fn(&mut Harness, Env);
    let opens: [(&str, Open); 3] = [
        ("Wheel", |h, e| {
            let mut data = sample::select();
            data.songs.iter_mut().for_each(|s| s.pack = None);
            let play: PlayFn = Rc::new(|_, _, _: &Env, _| {});
            h.push(SelectScreen::new(e, data, None, play, Rc::new(|_, _| {})));
        }),
        ("List", |h, e| {
            let plays = Plays::new(Rc::new(ddi_platform::history::MemoryPlayStore::default()));
            plays.load(|r| r.unwrap());
            let minute = |i: u32| 1_796_827_800_000.0 + f64::from(i) * 60_000.0;
            plays.adopt(
                (0..40)
                    .map(|i| (listed_id(minute(i), i), ddi_play(minute(i), 0.9)))
                    .collect(),
            );
            let source = HistorySource::new(plays, Rc::new(Vec::new), Rc::new(|_, _| false));
            h.push(HistoryScreen::new(e, source));
        }),
        ("Report", |h, e| {
            let view = ImportView {
                report: Some(ImportReportView::Worded {
                    summary: "Imported 60 songs.".into(),
                    error: false,
                    sections: vec![(
                        "Songs".into(),
                        (0..60).map(|i| format!("Song {i}")).collect(),
                    )],
                }),
                ..ImportView::default()
            };
            h.push(ImportDialog::new(e, Rc::new(RefCell::new(view)), None));
        }),
    ];
    for size in [[390.0, 844.0], [844.0, 390.0]] {
        for (list, open) in opens {
            let mut h = Harness::new(COMPACT, size, 1.0, TextMode::Mirror);
            open(&mut h, env());
            h.run(0.5);
            h.key("ArrowDown", "ArrowDown");
            h.run(0.5);
            let what = format!("{list} at {size:?}");
            let edges = h.ui.bounds_of(&format!("{list}.Bar"), "Track").unwrap();
            let (top, bottom) = (edges[1], edges[3]);
            // Held by a finger, up a little at a time: rows stand across
            // the list's top and its bottom on the way.
            let at = h.centre(list);
            let mut across = [false; 2];
            h.pointer(1, PointerKind::Touch, PointerPhase::Down, at);
            for step in 1..=12 {
                let up = 15.0 * step as f32;
                h.pointer(
                    1,
                    PointerKind::Touch,
                    PointerPhase::Move,
                    [at[0], at[1] - up],
                );
                h.frame(0.1);
                let slots = (0..).map_while(|k| {
                    let row = format!("{list}#{k}");
                    let shown = h.ui.actor(&row)?.visible;
                    Some(h.ui.bounds(&row).filter(|_| shown))
                });
                for r in slots.flatten() {
                    for (seen, edge) in across.iter_mut().zip([top, bottom]) {
                        *seen |= r[1] < edge - 6.0 && r[3] > edge + 6.0;
                    }
                }
                let cut = h.drawn.iter().any(|d| {
                    let Drawn::ClipPush(c) = d else { return false };
                    (c.scissor[1] - top).abs() < 0.1 && (c.scissor[3] - bottom).abs() < 0.1
                });
                assert!(cut, "{what}: not cut at {top} and {bottom}");
            }
            assert_eq!(across, [true; 2], "{what}: no row across an edge");
            h.pointer(
                1,
                PointerKind::Touch,
                PointerPhase::Up,
                [at[0], at[1] - 180.0],
            );
            for y in [top - 3.0, bottom + 3.0] {
                h.hover([at[0], y]);
                let over = h.ui.hovered();
                assert!(
                    !over.iter().any(|n| n.starts_with(list)),
                    "{what}, {y}: {over:?}"
                );
            }
            h.hover([at[0], top + 3.0]);
            assert!(h.ui.hovered().iter().any(|n| n == list), "{what}");
        }
    }
}
