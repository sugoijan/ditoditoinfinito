//! The credits' roll on the harness's fake clock: nothing here depends
//! on how long anything takes to run.

use std::cell::RefCell;
use std::rc::Rc;

use super::{CreditsCall, CreditsRoll, CreditsView};
use crate::PointerKind;
use crate::screens::credits;
use crate::screens::test_kit::{env, harness};
use crate::testing::Harness;

type Calls = Rc<RefCell<Vec<CreditsCall>>>;

fn roll() -> (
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
        credits::sample(),
        Rc::new(move |call, _cx| c.borrow_mut().push(call)),
    );
    let mut h = harness();
    h.push(screen);
    h.run(0.5);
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
fn it_rolls_after_three_quiet_seconds_and_any_input_stops_it() {
    let (mut h, state, _, _) = roll();
    let v = view(&state);
    assert_eq!(v.state, "paused");
    assert!(v.bars);
    assert_eq!(v.scroll, 0.0);
    assert!(v.end > 0.0);
    // Still under the idle time.
    h.run(2.0);
    assert_eq!(view(&state).state, "paused");
    assert_eq!(view(&state).scroll, 0.0);
    // Past it: rolling, the bars and the pointer hidden.
    h.run(1.5);
    let v = view(&state);
    assert_eq!(v.state, "rolling", "{v:?}");
    assert!(!v.bars);
    assert!(v.scroll > 0.0);
    // At 40 virtual pixels a second, eased in over half a second.
    let before = v.scroll;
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
    // Quiet again: it rolls on from there.
    let at = view(&state).scroll;
    h.run(3.5);
    let v = view(&state);
    assert_eq!(v.state, "rolling");
    assert!(v.scroll > at);
    assert_eq!(v.focus, -1);
}

#[test]
fn the_pointer_hides_while_it_rolls() {
    let (mut h, state, _, _) = roll();
    h.hover(h.centre("Band"));
    h.run(0.1);
    h.requests.clear();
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
fn it_stops_on_the_thank_you_line_and_stays() {
    let (mut h, state, _, _) = roll();
    let end = view(&state).end;
    // Long enough to reach the end at its speed.
    h.run(5.0 + end / 40.0);
    let v = view(&state);
    assert_eq!(v.state, "ended", "{v:?}");
    assert_eq!(v.scroll, end);
    assert!(v.bars);
    h.run(10.0);
    let v = view(&state);
    assert_eq!(v.state, "ended");
    assert_eq!(v.scroll, end);
    assert!(v.bars);
    assert!(
        h.texts()
            .iter()
            .any(|t| t.contains("Thank you for playing!"))
    );
}

#[test]
fn under_reduced_motion_it_never_moves_and_the_bars_stay() {
    let (mut h, state, _, env) = roll();
    env.reduced_motion.set(true);
    h.run(10.0);
    let v = view(&state);
    assert_eq!(v.state, "still");
    assert_eq!(v.scroll, 0.0);
    assert!(v.bars);
    // By hand it still scrolls (the first key only focuses).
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
    h.run(4.0);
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
            "game",
            "privacy",
            "terms"
        ]
    );
    let texts = h.texts();
    // The maker's name with its Latin letters, the licences under a song.
    assert!(
        texts.iter().any(|t| t == "すごいジャン (sugoijan)"),
        "{texts:?}"
    );
    assert!(
        texts.iter().any(|t| t == "CC BY 4.0 · adapted"),
        "{texts:?}"
    );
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
        credits::sample(),
        Rc::new(|_, _| {}),
    ));
    h.run(0.5);
    let v = view(&state);
    assert!(v.end > 0.0);
    assert!(v.screens > 1.0);
}
