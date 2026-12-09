//! The start prompt's play options open their choosers (round CH5,
//! `docs/plans/ui-levels.md`, section 20), with `prompt`'s tests' harness
//! (`view()`).

use super::tests::{LAST_ENV, Seen, view};
use super::*;
use crate::testing::Harness;
use crate::{PointerKind, TextMode};
use crate::screens::prompt_options::{PlayOptions, chooser_source};
use crate::state::settings::{Level, Settings};

/// A song's prompt at `level` counting down from 3 s, its options a
/// `PlayOptions` the shell keeps (applied for this play, as both shells'
/// prompts apply them), its rows opening their choosers.
fn prompt_with_choosers(level: Level, size: [f32; 2]) -> (Harness, Seen, Rc<RefCell<PlayOptions>>) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let state = SharedPrompt::default();
    let options = Rc::new(RefCell::new(PlayOptions::new(
        Settings {
            level,
            ..Default::default()
        },
        "dance-single",
        super::super::data::Platform::Web,
    )));
    options.borrow_mut().set_noteskins(
        vec![
            ("infinito".into(), "Infinito".into()),
            ("bundled:dance/Delta".into(), "Delta".into()),
        ],
        true,
    );
    options.borrow().show(&mut state.borrow_mut());
    state.borrow_mut().set_countdown(Some(3.0));
    PROMPT_STATE.with(|s| *s.borrow_mut() = Some(state.clone()));
    let env = Env::new(Rc::new(look::Plain), Rc::new(|s: &str| s.to_string()));
    LAST_ENV.with(|e| *e.borrow_mut() = Some(env.clone()));
    let seen: Seen = Rc::default();
    let act: PromptFn = {
        let (seen, state, options) = (seen.clone(), state.clone(), options.clone());
        Rc::new(move |c, cx: &mut Cx| {
            if let PromptChoice::Option { id, index } = &c {
                options.borrow_mut().change(id, *index);
                options.borrow().show(&mut state.borrow_mut());
            }
            if c == PromptChoice::Start {
                state.borrow_mut().set_step(PromptStep::Loading);
            }
            seen.borrow_mut().push((c, cx.in_gesture()))
        })
    };
    let mut h = Harness::new(super::super::DESIGN, size, 1.0, TextMode::Mirror);
    h.push(
        PromptScreen::new(env, state, act).with_choosers(chooser_source(options.clone())),
    );
    h.run(0.3);
    (h, seen, options)
}

fn chooser_of(h: &Harness) -> Option<super::super::ChooserState> {
    LAST_ENV.with(|e| {
        e.borrow()
            .as_ref()
            .and_then(|e: &Env| e.state.borrow().chooser.clone())
    })
    .filter(|_| h.ui.layers().iter().any(|l| l.name == super::super::chooser::NAME && l.phase != "out"))
}

/// Up from Start to row `id`.
fn up_to(h: &mut Harness, id: &str) {
    let name = format!("Opt.{id}");
    for _ in 0..12 {
        if h.ui.focused() == Some(name.as_str()) {
            return;
        }
        h.key("ArrowUp", "ArrowUp");
    }
    panic!("no row {id}: {:?}", h.ui.focused());
}

/// Enter on a row that has a chooser opens it over the prompt (never
/// Start), its tiles the row's own values; the countdown stops as for any
/// other choice and stays stopped while it is open (no automatic Start
/// takes the play from under it); a pick is this play's option, the
/// chooser closed and the row's focus kept; Back from a chooser returns to
/// the row with nothing changed.
#[test]
fn enter_on_a_row_opens_its_chooser_and_the_countdown_waits() {
    let (mut h, seen, options) = prompt_with_choosers(Level::Advanced, [1280.0, 720.0]);
    let ids: Vec<String> = view().options.iter().map(|o| o.split('=').next().unwrap().to_string()).collect();
    assert!(ids.contains(&"appearance".to_string()), "{ids:?}");
    // The rows with a chooser have its mark, the others none.
    assert!(h.ui.actor("Opt.appearance.Chooser").is_some());
    assert!(h.ui.actor("Opt.noteskin.Chooser").is_some());
    assert!(h.ui.actor("Opt.speed.Chooser").is_none());
    assert!(h.ui.actor("Opt.reverse.Chooser").is_none());
    assert_eq!(view().countdown_state, "running");
    // Up to the row (which stops the countdown, as before), then Enter:
    // the chooser, not Start.
    up_to(&mut h, "appearance");
    h.key("Enter", "Enter");
    h.run(0.3);
    let c = chooser_of(&h).expect("its chooser over the prompt");
    assert_eq!(c.rows, ["appearance"]);
    assert_eq!(c.tiles.len(), 5);
    assert!(!seen.borrow().iter().any(|(c, _)| *c == PromptChoice::Start));
    assert_eq!(view().countdown_state, "cancelled");
    // Seconds pass: nothing starts under it.
    h.run(4.0);
    assert!(chooser_of(&h).is_some());
    assert!(!seen.borrow().iter().any(|(c, _)| *c == PromptChoice::Start));
    // Back: the row again, nothing changed.
    h.key("Escape", "Escape");
    h.run(0.4);
    assert!(chooser_of(&h).is_none());
    assert_eq!(h.ui.focused(), Some("Opt.appearance"));
    assert_eq!(options.borrow().overrides().appearance, None);
    // Again, and a pick: this play's, the row's focus kept.
    h.key("Enter", "Enter");
    h.run(0.3);
    assert!(chooser_of(&h).is_some());
    h.key("ArrowRight", "ArrowRight");
    h.key("Enter", "Enter");
    h.run(0.4);
    assert!(chooser_of(&h).is_none());
    assert_eq!(
        options.borrow().overrides().appearance,
        Some(ddi_engine::Appearance::Hidden)
    );
    assert!(view().options.iter().any(|o| o == "appearance=Hidden"), "{:?}", view().options);
    assert_eq!(h.ui.focused(), Some("Opt.appearance"));
    assert!(view().options_differ);
    // Nothing stored.
    assert_eq!(Settings::load().appearance, ddi_engine::Appearance::Visible);
    // Then Start, from Start.
    for _ in 0..8 {
        h.key("ArrowDown", "ArrowDown");
    }
    h.key("Enter", "Enter");
    assert_eq!(seen.borrow().last().map(|s| &s.0), Some(&PromptChoice::Start));
}

/// Every row the prompt shows (review 3, settings-core F2): marked as
/// opening a chooser exactly where Enter on it opens one, and Enter on a
/// marked row never starts the play (Turn, an Explained row of Settings',
/// was marked and started it).
#[test]
fn a_row_is_marked_exactly_where_enter_opens_its_chooser() {
    for level in [Level::Basic, Level::Advanced] {
        let ids: Vec<String> = {
            let _shown = prompt_with_choosers(level, [1280.0, 720.0]);
            view().options.iter().map(|o| o.split('=').next().unwrap().to_string()).collect()
        };
        assert!(ids.len() > 3, "{ids:?}");
        for id in ids {
            let (mut h, seen, _options) = prompt_with_choosers(level, [1280.0, 720.0]);
            let marked = h.ui.actor(&format!("Opt.{id}.Chooser")).is_some();
            up_to(&mut h, &id);
            h.key("Enter", "Enter");
            h.run(0.3);
            let opened = chooser_of(&h).is_some();
            let started = seen.borrow().iter().any(|(c, _)| *c == PromptChoice::Start);
            assert_eq!(marked, opened, "{level:?} {id}: marked {marked}, opened {opened}");
            assert!(!(marked && started), "{level:?} {id}: marked and started the play");
        }
    }
}

/// A tap on a row's label or mark opens its chooser; ◀ ▶ still step the
/// row; a row without one still cycles at a tap.
#[test]
fn a_tap_on_a_rows_label_or_mark_opens_its_chooser() {
    let (mut h, _seen, options) = prompt_with_choosers(Level::Advanced, [1280.0, 720.0]);
    h.tap(PointerKind::Mouse, "Opt.lane_cover.Up");
    h.run(0.1);
    assert!(chooser_of(&h).is_none(), "▶ steps");
    assert!(options.borrow().overrides().cover.is_some());
    h.tap(PointerKind::Mouse, "Opt.lane_cover.Label");
    h.run(0.3);
    let c = chooser_of(&h).expect("opened by its label");
    assert_eq!(c.rows, ["lane_cover"]);
    h.key("Escape", "Escape");
    h.run(0.4);
    h.tap(PointerKind::Mouse, "Opt.noteskin.Chooser");
    h.run(0.3);
    assert_eq!(chooser_of(&h).expect("opened by its mark").rows, ["noteskin"]);
    h.key("Escape", "Escape");
    h.run(0.4);
    // Turn has none: a tap cycles it, as before.
    h.tap(PointerKind::Mouse, "Opt.turn.Label");
    h.run(0.1);
    assert!(chooser_of(&h).is_none());
    assert!(options.borrow().overrides().turn.is_some());
}

/// The play starting closes a chooser open over the prompt (its stills
/// given up), as it closes the prompt: never over its loading.
#[test]
fn the_play_starting_closes_a_chooser_over_the_prompt() {
    let (mut h, _seen, _options) = prompt_with_choosers(Level::Advanced, [1280.0, 720.0]);
    up_to(&mut h, "noteskin");
    h.key("Enter", "Enter");
    h.run(0.3);
    assert!(chooser_of(&h).is_some());
    // The shell starts the play (as a room's stage's start does, by
    // itself): the prompt's loading screen.
    let state = PROMPT_STATE.with(|s| s.borrow().clone()).expect("its state");
    state.borrow_mut().set_step(PromptStep::Loading);
    h.run(0.5);
    assert!(chooser_of(&h).is_none(), "closed as the play starts");
    let gave_up = h.requests.iter().rev().find_map(|q| match q {
        crate::UiRequest::Stills(s) if !s.warms() => Some(s.stills.is_empty()),
        _ => None,
    });
    assert_eq!(gave_up, Some(true), "its stills given up");
}

/// At Basic the prompt's choosers open from its Basic rows alone, worded
/// at Basic; a row hidden at Basic has none to open.
#[test]
fn at_basic_only_the_rows_shown_open_a_chooser() {
    let (mut h, _seen, options) = prompt_with_choosers(Level::Basic, [1280.0, 720.0]);
    assert!(h.ui.actor("Opt.appearance").is_none());
    assert!(options.borrow().chooser("appearance").is_none(), "hidden at Basic");
    assert!(options.borrow().chooser("cut").is_some());
    up_to(&mut h, "cut");
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(chooser_of(&h).expect("Fewer notes'").rows, ["cut"]);
}

/// On a touch screen the touch controls' chooser over the prompt has the
/// prompt's rows' strips alone (Extra button is Options' only).
#[test]
fn the_touch_chooser_over_the_prompt_has_the_prompts_rows_alone() {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let mut o = PlayOptions::new(
        Settings {
            level: Level::Advanced,
            style: "pump-single".into(),
            ..Default::default()
        },
        "pump-single",
        super::super::data::Platform::Web,
    );
    o.set_touch(true);
    let spec = o.chooser("touch_controls").expect("its chooser");
    let rows: Vec<&str> = spec.groups.iter().map(|g| g.id.as_str()).collect();
    assert_eq!(rows, ["touch_controls", "touch_size"]);
    assert!(spec.tiles.iter().all(|t| t.group < 2));
}

thread_local! {
    /// The prompt state of [`prompt_with_choosers`]'s last prompt.
    static PROMPT_STATE: RefCell<Option<SharedPrompt>> = const { RefCell::new(None) };
}
