//! The credits' roll on the harness's fake clock: nothing here depends
//! on how long anything takes to run.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_library::credits::{CompiledRoll, Roll};

use super::{CreditsCall, CreditsRoll, CreditsView};
use crate::PointerKind;
use crate::screens::credits::{self, Credits};
use crate::screens::test_kit::{env, harness};
use crate::testing::Harness;

type Calls = Rc<RefCell<Vec<CreditsCall>>>;

/// The sample's roll as a build compiles it in.
fn compiled() -> CompiledRoll {
    let c = credits::sample();
    CompiledRoll {
        key: c.roll_key.clone(),
        roll: c.roll,
    }
}

/// Each build's compiled-in roll, as its shell names it.
fn builds() -> [(&'static str, CompiledRoll); 2] {
    [
        (
            "web",
            credits::compiled(include_str!("../../../../credits/roll-web.json")),
        ),
        (
            "desktop",
            credits::compiled(include_str!("../../../../credits/roll-desktop.json")),
        ),
    ]
}

fn roll_with(
    details: Result<Credits, String>,
    size: [f32; 2],
) -> (
    Harness,
    crate::screens::SharedTheme,
    Calls,
    crate::screens::Env,
) {
    let env = env();
    let state = env.state.clone();
    let calls: Calls = Rc::default();
    let c = calls.clone();
    let screen = CreditsRoll::with(
        env.clone(),
        compiled(),
        details,
        Rc::new(move |call, _cx| c.borrow_mut().push(call)),
    );
    let design = if size[0] < size[1] {
        crate::screens::COMPACT
    } else {
        crate::screens::DESIGN
    };
    let mut h = Harness::new(design, size, 1.0, crate::TextMode::Own);
    h.push(screen);
    h.run(0.05);
    (h, state, calls, env)
}

fn roll() -> (
    Harness,
    crate::screens::SharedTheme,
    Calls,
    crate::screens::Env,
) {
    roll_with(Ok(credits::sample()), [1280.0, 720.0])
}

/// The roll stopped by a key and left alone (the bars shown).
fn stopped() -> (
    Harness,
    crate::screens::SharedTheme,
    Calls,
    crate::screens::Env,
) {
    let (mut h, state, calls, env) = roll();
    h.key("ShiftLeft", "Shift");
    h.run(0.1);
    assert_eq!(view(&state).state, "paused");
    (h, state, calls, env)
}

fn view(state: &crate::screens::SharedTheme) -> CreditsView {
    state.borrow().credits.clone().expect("the roll's view")
}

fn entry(state: &crate::screens::SharedTheme, key: &str) -> usize {
    view(state)
        .entries
        .iter()
        .position(|e| e == key)
        .unwrap_or_else(|| panic!("no entry {key}"))
}

/// Up or Down until entry `key` is focused.
fn focus(h: &mut Harness, state: &crate::screens::SharedTheme, key: &str) {
    let want = entry(state, key) as i32;
    for _ in 0..80 {
        let f = view(state).focus;
        if f == want {
            return;
        }
        if f < 0 || f < want {
            h.key("ArrowDown", "ArrowDown");
        } else {
            h.key("ArrowUp", "ArrowUp");
        }
    }
    panic!("{key} never focused: {:?}", view(state));
}

#[test]
fn it_rolls_from_its_first_frame_and_any_input_stops_it() {
    let (mut h, state, _, _) = roll();
    // Rolling at once, the bars and the pointer hidden from the start.
    let v = view(&state);
    assert_eq!(v.state, "rolling", "{v:?}");
    assert!(!v.bars);
    assert!(v.end > 0.0);
    assert!(!h.ui.visible_bounds("Header").is_some_and(|b| b[3] > 0.0) || !v.bars);
    // At 40 virtual pixels a second, eased in over half a second.
    h.run(1.0);
    let before = view(&state).scroll;
    h.run(2.0);
    let moved = view(&state).scroll - before;
    assert!((moved - 80.0).abs() < 3.0, "{moved}");
    // A key stops it where it is, the bars back; the first key focuses
    // the entry nearest the middle and does nothing else.
    let at = view(&state).scroll;
    h.key("ArrowDown", "ArrowDown");
    let v = view(&state);
    assert_eq!(v.state, "paused");
    assert!(v.bars);
    assert!(v.focus >= 0);
    assert!((v.scroll - at).abs() < 200.0);
    // Quiet for less than the idle time: still.
    let at = view(&state).scroll;
    h.run(2.5);
    assert_eq!(view(&state).state, "paused");
    assert_eq!(view(&state).scroll, at);
    // Quiet past it: it rolls on from there.
    h.run(1.0);
    let v = view(&state);
    assert_eq!(v.state, "rolling");
    assert!(v.scroll > at);
    assert_eq!(v.focus, -1);
    assert!(!v.bars);
}

/// Opened under the web's loader (a direct `#/credits`): it waits for
/// the reveal, then rolls from its first frame after it.
#[test]
fn under_the_loader_it_waits_for_the_reveal() {
    let env = env();
    let state = env.state.clone();
    let mut h = harness();
    h.ui.hold_entrances(true);
    h.push(CreditsRoll::with(
        env,
        compiled(),
        Ok(credits::sample()),
        Rc::new(|_, _| {}),
    ));
    h.run(2.0);
    let v = view(&state);
    assert_eq!(v.scroll, 0.0, "{v:?}");
    assert!(!v.bars);
    h.ui.reveal();
    h.run(0.05);
    assert_eq!(view(&state).state, "rolling");
    h.run(1.0);
    assert!(view(&state).scroll > 0.0);
}

/// The start menu's Credits pressed: the press that opened the roll is
/// not counted, the roll moving from its first frame; the title stands
/// exactly where the start menu had it, the rain going on, only the
/// choices leaving.
#[test]
fn from_the_start_menu_the_title_stays_and_the_roll_moves_at_once() {
    for size in [[1280.0, 720.0], [390.0, 844.0]] {
        for desktop in [false, true] {
            let mut env = env();
            if desktop {
                env.platform = crate::screens::data::Platform::Desktop;
            }
            let state = env.state.clone();
            let design = if size[0] < size[1] {
                crate::screens::COMPACT
            } else {
                crate::screens::DESIGN
            };
            let mut h = Harness::new(design, size, 1.0, crate::TextMode::Own);
            h.push(crate::screens::sample::start_screen(&env, desktop));
            h.run(0.5);
            let title = h.ui.bounds("Title").expect("the start menu's title");
            // Credits by keys: the first key focuses, Down to it, Enter.
            h.key("ArrowDown", "ArrowDown");
            for _ in 0..3 {
                h.key("ArrowDown", "ArrowDown");
            }
            assert_eq!(h.ui.focused(), Some("Credits"));
            h.key("Enter", "Enter");
            // The start menu leaves: its title stays put.
            let mut frames = 0;
            while state.borrow().credits.is_none() {
                h.run(1.0 / 60.0);
                if let Some(b) = h.ui.bounds("Title")
                    && state.borrow().screen == "start"
                {
                    let d = (0..4).map(|i| (b[i] - title[i]).abs()).fold(0.0, f32::max);
                    assert!(
                        d < 0.01,
                        "{size:?} {desktop}: the title moved {d} as the menu left"
                    );
                }
                frames += 1;
                assert!(frames < 120, "the credits never came");
            }
            // The roll's first frame: its title where the menu's was.
            let roll = h.ui.bounds("RollTitle").expect("the roll's title");
            let d = (0..4)
                .map(|i| (roll[i] - title[i]).abs())
                .fold(0.0, f32::max);
            assert!(d < 0.5, "{size:?} {desktop}: {roll:?} against {title:?}");
            let v = view(&state);
            assert_eq!(v.state, "rolling", "{size:?} {desktop}: {v:?}");
            assert!(!v.bars);
            // Moving from then on, the Enter's press not counted.
            let at = v.scroll;
            h.run(0.5);
            assert!(view(&state).scroll > at, "{size:?} {desktop}");
            // The rest comes up from the screen's bottom: nothing but
            // the title above it at first.
            let first = h.ui.bounds("Entry0").expect("the first entry");
            let height = h.ui.bounds("Ground").expect("the ground")[3] - 4.0;
            assert!(first[1] > height * 0.8, "{size:?} {desktop}: {first:?}");
        }
    }
}

#[test]
fn the_pointer_hides_while_it_rolls() {
    let (mut h, state, _, _) = roll();
    h.hover(h.centre("Roll"));
    h.run(0.1);
    h.requests.clear();
    h.key("ShiftLeft", "Shift");
    h.run(4.0);
    assert_eq!(view(&state).state, "rolling");
    assert!(
        h.requests
            .iter()
            .any(|r| *r == crate::UiRequest::SetCursor(crate::request::Cursor::Hidden)),
        "{:?}",
        h.requests
    );
    // The mouse moved: stopped, the pointer back.
    h.requests.clear();
    h.hover([300.0, 300.0]);
    h.run(0.1);
    assert_eq!(view(&state).state, "paused");
    assert!(
        h.requests.iter().any(
            |r| matches!(r, crate::UiRequest::SetCursor(c) if *c != crate::request::Cursor::Hidden)
        ),
        "{:?}",
        h.requests
    );
}

#[test]
fn it_eases_to_its_stop_and_the_bars_wait_for_input() {
    let (mut h, state, _, _) = roll();
    let end = view(&state).end;
    // Its speed as it comes to the end: steady, then less and less.
    let mut last = view(&state).scroll;
    let mut speeds = Vec::new();
    for _ in 0..((end / 40.0 + 10.0) * 20.0) as usize {
        h.run(0.05);
        let s = view(&state).scroll;
        speeds.push((s - last) / 0.05);
        last = s;
        if s >= end {
            break;
        }
    }
    let v = view(&state);
    assert_eq!(v.state, "ended", "{v:?}");
    assert_eq!(v.scroll, end);
    // Full speed until the brake, then slowing down to the stop, with no
    // jump: the last steps each slower than the one before.
    let n = speeds.len();
    assert!(speeds[n / 2] > 38.0, "{speeds:?}");
    let tail = &speeds[n - 20..];
    for w in tail.windows(2) {
        assert!(w[1] <= w[0] + 0.5, "{tail:?}");
    }
    assert!(tail[tail.len() - 1] < 10.0, "{tail:?}");
    // The bars do not come by themselves at the end.
    assert!(!v.bars);
    h.run(10.0);
    let v = view(&state);
    assert_eq!(v.state, "ended");
    assert_eq!(v.scroll, end);
    assert!(!v.bars);
    // Input brings them; left alone, they go again and it stays.
    h.hover([300.0, 300.0]);
    h.hover([340.0, 340.0]);
    h.run(0.1);
    assert!(view(&state).bars);
    h.run(2.5);
    assert!(view(&state).bars);
    h.run(1.0);
    let v = view(&state);
    assert!(!v.bars);
    assert_eq!(v.scroll, end);
    assert_eq!(v.state, "ended");
    assert!(
        h.texts()
            .iter()
            .any(|t| t.contains("Thank you for playing!"))
    );
}

/// A mouse nudged or drifting slowly never stops the roll; moved a few
/// pixels at once, it does (`Pointer.Activity`).
#[test]
fn a_mouse_stops_it_only_past_a_few_pixels() {
    let (mut h, state, _, _) = roll();
    h.hover([600.0, 400.0]);
    h.run(1.0);
    // Nudged, then drifting a pixel at a time, slowly.
    for i in 0..10 {
        h.hover([601.0 + i as f32, 400.0]);
        h.run(0.5);
    }
    assert_eq!(view(&state).state, "rolling");
    // Moved 20 pixels at once: stopped, the bars back.
    h.hover([621.0, 420.0]);
    h.run(0.05);
    let v = view(&state);
    assert_eq!(v.state, "paused");
    assert!(v.bars);
}

/// The wheel scrolls the roll by the same measure as the page screen
/// (lines as the UI turns them into pixels, a trackpad's pixels one for
/// one).
#[test]
fn the_wheel_scrolls_it_as_far_as_a_page() {
    for (lines, source) in [
        ([0.0, 3.0], None),
        ([0.0, 120.0], Some(crate::event::WheelSource::Precise)),
    ] {
        let (mut h, state, _, _) = stopped();
        let at = h.centre("Roll");
        let before = view(&state).scroll;
        match source {
            None => h.wheel_lines(at, lines),
            Some(s) => h.wheel(at, lines, s),
        };
        let roll = view(&state).scroll - before;
        let env = env();
        let st = env.state.clone();
        let mut p = harness();
        p.push(crate::screens::sample::credits_page(
            &env,
            &credits::sample(),
        ));
        p.run(0.5);
        let at = p.centre("Column");
        let before = st.borrow().scroll;
        match source {
            None => p.wheel_lines(at, lines),
            Some(s) => p.wheel(at, lines, s),
        };
        let page = st.borrow().scroll - before;
        assert!(roll > 0.0 && (roll - page).abs() < 0.01, "{roll} {page}");
    }
}

/// The scrollbar at the screen's right edge, never beside the column.
#[test]
fn the_scrollbar_is_at_the_screens_right_edge() {
    for size in [[1280.0, 720.0], [390.0, 844.0]] {
        let (mut h, _, _, _) = roll_with(Ok(credits::sample()), size);
        h.key("ShiftLeft", "Shift");
        h.run(0.5);
        let b = h.ui.bounds("Roll.Bar").expect("the scrollbar");
        // The screen's right edge (the ground reaches 4 past it).
        let w = h.ui.bounds("Ground").expect("the ground")[2] - 4.0;
        assert!(b[2] <= w && b[2] >= w - 16.0, "{size:?}: {b:?} {w}");
        // Clear of the column (720 wide in the middle of 1280).
        assert!(b[0] >= 1000.0 || size[0] < size[1], "{size:?}: {b:?}");
    }
}

/// An entry's mark hugs its own words: no outline, never the column's
/// width; the same for the mouse and the keys.
#[test]
fn an_entrys_mark_hugs_its_words() {
    let (mut h, state, _, _) = stopped();
    focus(&mut h, &state, "privacy");
    let mark = h.ui.bounds("Credits.Mark").expect("the mark");
    assert!(mark[2] - mark[0] < 200.0, "{mark:?}");
    let e = entry(&state, "privacy");
    assert_eq!(h.ui.bounds(&format!("Entry{e}")), Some(mark));
    // No outline on the roll's entries, whichever is focused.
    let mut r = CreditsRoll::with(env(), compiled(), Ok(credits::sample()), Rc::new(|_, _| {}));
    r.focus = Some(e);
    assert_eq!(crate::Screen::active_element(&r, Some("Roll")), None);
    // The mouse over another: the same mark there.
    let t = entry(&state, "terms");
    let at = h.centre(&format!("Entry{t}"));
    h.hover([at[0] + 30.0, at[1] + 30.0]);
    h.hover(at);
    h.run(0.05);
    assert_eq!(view(&state).focus, t as i32);
    let m = h.ui.bounds("Credits.Mark").expect("the mark");
    assert_eq!(h.ui.bounds(&format!("Entry{t}")), Some(m));
}

#[test]
fn under_reduced_motion_it_never_moves_and_the_bars_stay() {
    let env = env();
    env.reduced_motion.set(true);
    let state = env.state.clone();
    let mut h = harness();
    h.push(CreditsRoll::with(
        env,
        compiled(),
        Ok(credits::sample()),
        Rc::new(|_, _| {}),
    ));
    h.run(0.05);
    let v = view(&state);
    assert_eq!(v.state, "still");
    assert!(v.bars);
    h.run(10.0);
    let v = view(&state);
    assert_eq!(v.state, "still");
    assert_eq!(v.scroll, 0.0);
    assert!(v.bars);
    // By hand it still scrolls (the first key only focuses).
    h.run(0.05);
    h.key("ArrowDown", "ArrowDown");
    h.key("End", "End");
    assert_eq!(view(&state).scroll, view(&state).end);
}

#[test]
fn back_goes_up_a_level_then_closes_the_pop_up_then_leaves() {
    let (mut h, state, calls, _) = roll();
    focus(&mut h, &state, "group:4");
    let scroll = view(&state).scroll;
    h.key("Enter", "Enter");
    h.run(0.3);
    let v = view(&state);
    assert_eq!(v.state, "held");
    assert_eq!(v.levels, ["Libraries"]);
    assert!(v.rows.contains(&"group:4/std".to_string()), "{v:?}");
    // Held: it does not roll under the pop-up.
    h.run(5.0);
    assert_eq!(view(&state).scroll, scroll);
    assert_eq!(view(&state).state, "held");
    assert_eq!(h.ui.back_steps(), 0);
    // The standard library's row opens its notice one level further.
    let std = v
        .items
        .iter()
        .position(|i| i == "button:group:4/std")
        .unwrap();
    h.tap(PointerKind::Mouse, &format!("Item{std}"));
    h.run(0.3);
    let v = view(&state);
    assert_eq!(v.levels.len(), 2, "{v:?}");
    assert_eq!(v.levels[1], "Libraries › The Rust Standard Library");
    assert!(
        h.texts()
            .iter()
            .any(|t| t.contains("the standard library's notice"))
    );
    assert_eq!(h.ui.back_steps(), 1);
    // Back: up a level.
    h.key("Escape", "Escape");
    h.run(0.3);
    assert_eq!(view(&state).levels, ["Libraries"]);
    // Back: the pop-up closes, the roll where it was.
    h.key("Escape", "Escape");
    h.run(0.3);
    let v = view(&state);
    assert!(v.levels.is_empty());
    assert_eq!(v.state, "paused");
    assert_eq!(v.scroll, scroll);
    assert!(calls.borrow().is_empty());
    // Back: it leaves.
    h.key("Escape", "Escape");
    assert_eq!(*calls.borrow(), [CreditsCall::Leave]);
}

#[test]
fn a_finger_on_the_moving_roll_only_stops_it() {
    let (mut h, state, _, _) = roll();
    h.run(16.0);
    assert_eq!(view(&state).state, "rolling");
    let mid = view(&state).entries.len() / 2;
    // An entry in view.
    let name = (0..view(&state).entries.len())
        .map(|e| format!("Entry{e}"))
        .find(|n| h.ui.bounds(n).is_some_and(|b| b[1] > 100.0 && b[3] < 620.0))
        .unwrap_or(format!("Entry{mid}"));
    h.tap(PointerKind::Touch, &name);
    h.run(0.2);
    let v = view(&state);
    assert_eq!(v.state, "paused", "{v:?}");
    assert!(v.levels.is_empty());
    // Stopped, a tap opens it.
    h.tap(PointerKind::Touch, &name);
    h.run(0.3);
    assert_eq!(view(&state).levels.len(), 1);
}

#[test]
fn a_songs_pop_up_goes_to_the_song() {
    let (mut h, state, calls, _) = roll();
    focus(&mut h, &state, "song:0");
    h.key("Enter", "Enter");
    h.run(0.3);
    let v = view(&state);
    assert_eq!(v.levels, ["Beatucada"]);
    let go = v
        .items
        .iter()
        .position(|i| i == "button:go-to-song:0")
        .unwrap();
    h.tap(PointerKind::Mouse, &format!("Item{go}"));
    assert_eq!(
        *calls.borrow(),
        [CreditsCall::GoToSong {
            song: "beatucada".into(),
            chart: 0,
            style: "dance-single".into(),
        }]
    );
}

#[test]
fn the_roll_lists_its_entries_in_order() {
    let (h, state, _, _) = roll();
    let v = view(&state);
    assert_eq!(
        v.entries,
        [
            "person:0",
            "song:0",
            "skin:0",
            "reading:0",
            "group:0",
            "group:1",
            "group:2",
            "group:3",
            "group:4",
            "group:5",
            "group:6",
            "group:7",
            "mark:0",
            "thanks:0",
            "game",
            "privacy",
            "terms"
        ]
    );
    let mut h = h;
    h.key("ShiftLeft", "Shift");
    focus(&mut h, &state, "song:0");
    h.run(0.05);
    let texts = h.texts();
    // The maker's name with its Latin letters; no licence under a song
    // (round CR1d: they are in its pop-up).
    assert!(
        texts.iter().any(|t| t == "すごいジャン (sugoijan)"),
        "{texts:?}"
    );
    assert!(
        !texts.iter().any(|t| t.contains("CC BY") || t.contains("adapted")),
        "{texts:?}"
    );
}

/// Words that name a licence, as SPDX writes them or as people do.
const LICENCE_WORDS: [&str; 16] = [
    "CC BY", "CC-BY", "CC0", "MIT", "OFL", "Apache", "BSD", "MPL", "LGPL", "GPL", "ISC",
    "Zlib", "Unlicense", "Unicode-", "licen", "Public Domain",
];

/// No line of a roll names a licence: every one is one press away, in
/// its entry's pop-up (round CR1d), nothing a licence requires lost.
#[test]
fn no_roll_line_names_a_licence() {
    let sample = credits::sample();
    let mut rolls = vec![("sample", sample.roll.clone())];
    rolls.extend(builds().into_iter().map(|(b, c)| (b, c.roll)));
    for (what, r) in rolls {
        for (_, text) in super::texts(&r) {
            for word in text.split(|c: char| !c.is_alphanumeric() && c != '-') {
                for l in LICENCE_WORDS {
                    assert!(
                        !(word == l || (l.len() > 4 && text.contains(l))),
                        "{what}: {text:?} names {l}"
                    );
                }
            }
        }
    }
    // Every licence of the sample is in a pop-up of its entries.
    let mut shown = String::new();
    for key in super::credits_detail::every_key(&sample, crate::screens::data::Platform::Web) {
        let n = super::credits_detail::level(&sample, &key, crate::screens::data::Platform::Web)
            .unwrap();
        shown.push_str(&format!("{:?}", n.blocks));
    }
    for s in &sample.songs {
        for p in &s.parts {
            assert!(shown.contains(&p.url), "{}: {}", s.title, p.url);
        }
    }
}

/// "Special thanks" after "Built with" and before the closing entries in
/// each build's roll, as `credits/thanks.toml` writes it: Zoe and her
/// chat, one entry whose page is in its pop-up alone, and the reason
/// under it (round CR1d; one entry since 2026-12-13).
#[test]
fn special_thanks_follows_built_with_in_every_build() {
    for (build, c) in builds() {
        let lines: Vec<String> = super::texts(&c.roll).into_iter().map(|(_, t)| t).collect();
        let at = |t: &str| {
            lines
                .iter()
                .position(|l| l == t)
                .unwrap_or_else(|| panic!("{build}: no {t:?} in {lines:?}"))
        };
        let thanks = at("Special thanks");
        assert!(at("Built with") < thanks, "{build}");
        assert_eq!(
            lines[thanks + 1..thanks + 3],
            ["Zoe and Zoe's chat", "for always testing it during livestreams"],
            "{build}"
        );
        assert!(thanks + 3 <= at("Source code"), "{build}");
        assert!(!lines.iter().any(|l| l.contains("twitch.tv")), "{build}");
        // One entry, Zoe and her chat: the page and the reason.
        let keys: Vec<String> = super::entries(&c.roll)
            .iter()
            .map(|e| e.key())
            .filter(|k| k.starts_with("thanks:"))
            .collect();
        assert_eq!(keys, ["thanks:0"], "{build}");
        let credits = Credits::without_details(c.roll.clone(), credits::Details::Absent);
        let n = super::credits_detail::level(
            &credits,
            "thanks:0",
            crate::screens::data::Platform::Web,
        )
        .unwrap();
        assert_eq!(n.title, "Zoe and Zoe's chat");
        let shown = format!("{:?}", n.blocks);
        assert!(shown.contains("https://www.twitch.tv/zoe_apple"), "{shown}");
        assert!(shown.contains("for always testing it during livestreams"));
        // Every reason the build carries is worded.
        for g in &c.roll.thanks {
            assert!(
                g.reason.is_empty() || super::thanks_reason(&g.reason).is_some(),
                "{build}: {}",
                g.reason
            );
        }
    }
}

/// A thanked name with a key is written as each language writes it: Zoe
/// in English, ゾイ in Japanese, on the roll and as its pop-up's title;
/// a build without the key's message shows the name as written.
#[test]
fn a_thanked_name_is_written_as_the_language_writes_it() {
    let (_, c) = builds().into_iter().next().unwrap();
    let zoe = &c.roll.thanks[0].names[0];
    assert_eq!((zoe.name.as_str(), zoe.key.as_str()), ("Zoe", "zoe"));
    assert_eq!(super::thanks_name(zoe), "Zoe and Zoe's chat");
    let ja = ddi_l10n::find("ja").unwrap();
    ddi_l10n::in_language(ja, || {
        assert_eq!(super::thanks_name(zoe), "ゾイとチャットのみなさん");
        let lines: Vec<String> = super::texts(&c.roll).into_iter().map(|(_, t)| t).collect();
        assert!(lines.iter().any(|l| l == "ゾイとチャットのみなさん"), "{lines:?}");
        assert!(!lines.iter().any(|l| l.contains("Zoe")), "{lines:?}");
    });
    let mut unknown = zoe.clone();
    unknown.key = "nobody-here".into();
    assert_eq!(super::thanks_name(&unknown), "Zoe and Zoe's chat");
    unknown.chat = false;
    assert_eq!(super::thanks_name(&unknown), "Zoe");
}

/// The keys go through Special thanks in order: the marks, the name
/// with a page, then the game's entry; its pop-up has the page's link.
#[test]
fn the_keys_reach_a_thanked_name_and_its_page() {
    let (mut h, state, _, _) = stopped();
    focus(&mut h, &state, "mark:0");
    h.key("ArrowDown", "ArrowDown");
    assert_eq!(view(&state).focus, entry(&state, "thanks:0") as i32);
    h.key("ArrowDown", "ArrowDown");
    assert_eq!(view(&state).focus, entry(&state, "game") as i32);
    h.key("ArrowUp", "ArrowUp");
    h.key("Enter", "Enter");
    h.run(0.3);
    let v = view(&state);
    assert_eq!(v.levels, ["A streamer and A streamer's chat"]);
    assert_eq!(v.links, ["https://example.org/streamer"]);
    let texts = h.texts();
    // A name with no page is a plain line under it.
    assert!(texts.iter().any(|t| t == "A tester"), "{texts:?}");
}

/// The run of text named `Line<n>` whose words are `text`, and its box.
fn line_box(h: &Harness, text: &str) -> Option<([f32; 4], ddi_actor::text::TextStyle)> {
    (0..2000).find_map(|i| {
        let name = format!("Line{i}");
        let a = h.ui.actor(&name)?;
        match &a.kind {
            ddi_actor::Kind::Text(t) if t.text() == text => {
                Some((h.ui.bounds(&name)?, t.style().clone()))
            }
            _ => None,
        }
    })
}

/// The thank-you line in the look's display face, larger than a heading and
/// well under the title, and the roll's stop centered on it: rolled to
/// the end at both sizes, and by hand under reduced motion.
#[test]
fn the_thank_you_line_is_larger_and_centered_at_the_end() {
    for size in [[1280.0, 720.0], [390.0, 844.0]] {
        for reduced in [false, true] {
            let env = env();
            env.reduced_motion.set(reduced);
            let state = env.state.clone();
            let design = if size[0] < size[1] {
                crate::screens::COMPACT
            } else {
                crate::screens::DESIGN
            };
            let mut h = Harness::new(design, size, 1.0, crate::TextMode::Own);
            h.push(CreditsRoll::with(
                env,
                compiled(),
                Ok(credits::sample()),
                Rc::new(|_, _| {}),
            ));
            h.run(0.05);
            if reduced {
                h.key("ArrowDown", "ArrowDown");
                h.key("End", "End");
                h.run(0.5);
            } else {
                let end = view(&state).end;
                h.run(end / 40.0 + 5.0);
            }
            let v = view(&state);
            assert_eq!(v.scroll, v.end, "{size:?} {reduced}");
            let (b, style) = line_box(&h, "Thank you for playing!")
                .unwrap_or_else(|| panic!("{size:?} {reduced}: {:?}", h.texts()));
            // The look's display face (the theme's is Dosis, its tests
            // say so), at the theme's weight.
            assert_eq!(style.weight, 800);
            assert!(style.size() > 22.0 && style.size() < 40.0, "{}", style.size());
            let height = h.ui.bounds("Ground").expect("the ground")[3] - 4.0;
            let middle = (b[1] + b[3]) / 2.0;
            assert!(
                (middle - height / 2.0).abs() < 2.0,
                "{size:?} {reduced}: {b:?} in {height}"
            );
        }
    }
}

#[test]
fn an_upright_phone_stacks_each_label_over_its_names() {
    let env = env();
    let state = env.state.clone();
    let mut h = Harness::new(
        crate::screens::COMPACT,
        [390.0, 844.0],
        1.0,
        crate::TextMode::Own,
    );
    h.push(CreditsRoll::with(
        env,
        compiled(),
        Ok(credits::sample()),
        Rc::new(|_, _| {}),
    ));
    h.run(0.5);
    let v = view(&state);
    assert!(v.end > 0.0);
    assert!(v.screens > 1.0);
}

/// What the maintainer saw (2026-12-13): a details file from before the
/// roll (no `roll`) gave the old screen headings and the game's three
/// lines alone. Now the roll is compiled in: a stale, a missing or a
/// mismatched details file leaves it whole, its pop-ups saying plainly
/// that the details are absent.
#[test]
fn the_compiled_roll_is_whole_whatever_its_details() {
    let whole = view(&roll().1).entries;
    let stale = {
        let mut v: serde_json::Value =
            serde_json::from_str(crate::screens::sample::CREDITS).unwrap();
        let o = v.as_object_mut().unwrap();
        o.remove("roll");
        o.remove("roll_key");
        credits::parse(&v.to_string()).unwrap()
    };
    let other = Credits {
        roll_key: "another build".into(),
        ..credits::sample()
    };
    for (what, details) in [
        ("stale", Ok(stale)),
        ("missing", Err("absent".to_string())),
        ("mismatched", Ok(other)),
    ] {
        let (mut h, state, calls, _) = roll_with(details, [1280.0, 720.0]);
        let v = view(&state);
        assert_eq!(v.details, "absent", "{what}");
        assert_eq!(v.entries, whole, "{what}");
        h.key("ShiftLeft", "Shift");
        focus(&mut h, &state, "song:0");
        h.key("Enter", "Enter");
        h.run(0.3);
        // Asked for once more; said to be loading meanwhile.
        assert_eq!(*calls.borrow(), [CreditsCall::FetchDetails], "{what}");
        let v = view(&state);
        assert_eq!(v.levels, ["Beatucada"], "{what}");
        assert!(h.texts().iter().any(|t| t == "loading…"), "{what}");
        // Still absent: said plainly.
        h.key("Escape", "Escape");
        h.run(0.3);
        assert_eq!(view(&state).details, "loading", "{what}");
    }
}

/// Details asked for again as a pop-up opens: absent again, said
/// plainly; then come, shown in the pop-up open.
#[test]
fn details_asked_again_show_in_the_open_pop_up() {
    let env = env();
    let state = env.state.clone();
    let feed: super::CreditsFeed = Rc::new(RefCell::new(Some(Err("absent".into()))));
    let next: Rc<RefCell<Result<Credits, String>>> = Rc::new(RefCell::new(Err("absent".into())));
    let asked = Rc::new(std::cell::Cell::new(0));
    let (again, answer, count) = (feed.clone(), next.clone(), asked.clone());
    let mut h = harness();
    h.push(CreditsRoll::new(
        env,
        compiled(),
        feed,
        Rc::new(move |call, _| {
            if call == CreditsCall::FetchDetails {
                count.set(count.get() + 1);
                *again.borrow_mut() = Some(answer.borrow().clone());
            }
        }),
    ));
    h.run(0.05);
    h.key("ShiftLeft", "Shift");
    focus(&mut h, &state, "skin:0");
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(asked.get(), 1);
    assert_eq!(view(&state).details, "absent");
    assert_eq!(view(&state).levels, ["Delta"]);
    assert!(
        h.texts()
            .iter()
            .any(|t| t == "This entry's details could not be read."),
        "{:?}",
        h.texts()
    );
    // Closed and opened again: asked again, and this time they come.
    h.key("Escape", "Escape");
    h.run(0.3);
    *next.borrow_mut() = Ok(credits::sample());
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(asked.get(), 2);
    assert_eq!(view(&state).details, "here");
    assert_eq!(view(&state).levels, ["Delta"]);
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "StepMania"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("could not be read")));
}

/// Each build's compiled-in roll has every tier with entries, and no
/// heading is ever drawn with nothing under it (an empty roll none).
#[test]
fn every_builds_roll_has_every_tier_and_no_empty_heading() {
    for (build, c) in builds() {
        assert!(!c.key.is_empty(), "{build}");
        let r = &c.roll;
        assert!(!r.people.is_empty(), "{build}: made by");
        assert!(!r.songs.is_empty(), "{build}: songs");
        assert!(!r.noteskins.is_empty(), "{build}: noteskins");
        assert!(!r.readings.is_empty(), "{build}: readings");
        assert!(!r.groups.is_empty(), "{build}: built with");
        assert!(!r.marks.is_empty(), "{build}: marks");
        assert!(!r.thanks.is_empty(), "{build}: special thanks");
        let entries = super::entries(r);
        for kind in [
            "person:", "song:", "skin:", "reading:", "group:", "mark:", "thanks:",
        ] {
            assert!(
                entries.iter().any(|e| e.key().starts_with(kind)),
                "{build}: {kind}"
            );
        }
        no_empty_heading(build, r);
    }
    no_empty_heading("empty", &Roll::default());
    assert!(
        super::texts(&Roll::default())
            .iter()
            .all(|(rank, _)| *rank == 0)
    );
}

fn no_empty_heading(what: &str, r: &Roll) {
    let lines = super::texts(r);
    for (i, (rank, text)) in lines.iter().enumerate() {
        if *rank == 0 {
            continue;
        }
        let under = lines[i + 1..]
            .iter()
            .take_while(|(r, _)| *r == 0 || *r > *rank)
            .any(|(r, _)| *r == 0);
        assert!(under, "{what}: {text:?} has nothing under it");
    }
}

/// Its game entry says "Source code", its pop-up titled so.
#[test]
fn the_games_entry_is_its_source_code() {
    let (mut h, state, _, _) = stopped();
    focus(&mut h, &state, "game");
    h.run(0.05);
    assert!(h.texts().iter().any(|t| t == "Source code"));
    assert!(!h.texts().iter().any(|t| t.ends_with("Infinito · MIT")));
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(view(&state).levels, ["Source code"]);
    assert!(view(&state).links.iter().any(|l| l.contains("github.com")));
}

/// Where `xtask gen-credits` wrote this build's details, they belong to
/// the compiled-in rolls: taken, every entry's pop-up found.
#[test]
fn generated_details_belong_to_the_compiled_rolls() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/credits");
    for ((build, c), file) in builds()
        .into_iter()
        .zip(["credits.json", "credits-desktop.json"])
    {
        let Ok(text) = std::fs::read_to_string(dir.join(file)) else {
            continue;
        };
        let read = credits::parse(&text);
        let got = Credits::over(c.roll.clone(), &c.key, read);
        assert_eq!(
            got.details,
            credits::Details::Here,
            "{build}: run `cargo run -p xtask -- gen-credits`"
        );
        assert_eq!(got.roll, c.roll, "{build}");
    }
}

/// The roll as drawn while it rolls, stops, steps, scrolls and rolls on
/// (cleanup 7, efficiency 2): frame by frame what is drawn and what the
/// debug state says are those of a roll whose lines are built anew at
/// every draw. The builds are counted.
#[test]
fn the_roll_draws_as_if_built_anew_at_every_frame() {
    for size in [[1280.0, 720.0], [390.0, 844.0]] {
        let design = if size[0] < size[1] {
            crate::screens::COMPACT
        } else {
            crate::screens::DESIGN
        };
        let one = |always: bool| {
            let env = env();
            let builds = Rc::new(std::cell::Cell::new(0));
            let screen = CreditsRoll::with(
                env.clone(),
                compiled(),
                Ok(credits::sample()),
                Rc::new(|_, _| {}),
            )
            .counted(always, builds.clone());
            let mut h = Harness::new(design, size, 1.0, crate::TextMode::Own);
            h.push(screen);
            (h, env.state.clone(), builds)
        };
        let (mut moved, moved_state, moved_builds) = one(false);
        let (mut built, built_state, built_builds) = one(true);
        let mut frames = 0;
        let mut step = |what: &dyn Fn(&mut Harness), seconds: f32| {
            what(&mut moved);
            what(&mut built);
            for _ in 0..(seconds * crate::testing::FPS).round() as usize {
                moved.frame(1.0 / crate::testing::FPS);
                built.frame(1.0 / crate::testing::FPS);
                frames += 1;
                assert!(moved.drawn == built.drawn, "{size:?}: frame {frames} drawn");
                assert_eq!(
                    moved_state.borrow().credits,
                    built_state.borrow().credits,
                    "{size:?}: frame {frames}"
                );
                assert_eq!(moved.ui.focused(), built.ui.focused());
            }
        };
        // Rolling from the first frame, the title leaving.
        step(&|_| {}, 14.0);
        // A key stops it; steps between entries; the wheel.
        step(&|h| drop(h.key("ShiftLeft", "Shift")), 0.5);
        for _ in 0..4 {
            step(&|h| drop(h.key("ArrowDown", "ArrowDown")), 0.3);
        }
        step(&|h| drop(h.key("ArrowUp", "ArrowUp")), 0.3);
        step(
            &|h| {
                let at = h.centre("Roll");
                h.wheel_lines(at, [0.0, 3.0]);
            },
            0.5,
        );
        // Left alone: it rolls on, then to its end.
        step(&|_| {}, 60.0);
        let v = view(&moved_state);
        assert_eq!(v.state, "ended", "{size:?}: {v:?}");
        // The debug state's entries: each entry's key, in order.
        let keys: Vec<String> = super::entries(&credits::sample().roll)
            .iter()
            .map(super::Entry::key)
            .collect();
        assert_eq!(v.entries, keys);
        assert_eq!(moved_state.borrow().page_items, keys);
        eprintln!(
            "{size:?}: {frames} frames, the roll built {} times (anew every draw: {})",
            moved_builds.get(),
            built_builds.get()
        );
    }
}
