//! Settings' pictures drawn ahead (round PL, `docs/plans/ui-levels.md`,
//! section 45) through the real shell offscreen, on frames 16 ms apart
//! paced by the wall clock (the skins load on threads at their own pace
//! beside them), under the window's loader: nothing drawn before the
//! reveal; once the start menu has idled, the home's stills, then the
//! last section's cards, then its focused card's chooser, each shown on
//! its first frames with nothing left to draw; nothing drawn while a
//! play or its prompt shows, nor its results before their grade landed
//! (round PA2: then it goes on where it stopped), nor for a second after
//! a key; nothing at all with the experimental switch Off; a play after
//! the list was drawn holds its skin once (round PA2), and an idle start
//! menu once the list is drawn holds one copy (round PA3). Skipped where there
//! is no GPU adapter (CI). `DDI_AHEAD_TABLE=1` prints the idle seconds
//! each part took (and everything, at Basic and at Advanced).

mod common;

use std::rc::Rc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ddi_desktop::shell::Shell;
use ddi_platform::HostTime;
use ddi_platform::storage::{self, MemoryStore};
use ddi_shell::stills::{AheadState, drawn_ahead};
use ddi_ui::screens::options::ahead::{self, Planned, Tier};
use ddi_ui::state::settings::{Level, Settings};

const SIZE: [u32; 2] = [1280, 720];
const FRAME: f64 = 0.016;

/// One test at a time: they share the process's settings and window run.
static TURN: Mutex<()> = Mutex::new(());

struct Run {
    shell: Shell,
    t: f64,
}

impl Run {
    fn on(adapter: &wgpu::Adapter, screen: &str) -> Run {
        let (device, queue) = ddi_desktop::gpu::device(adapter).unwrap();
        let songs = ddi_desktop::songs::Songs::new(Vec::new());
        songs.start(std::sync::Arc::new(|| {}));
        ddi_desktop::boot::set_window_run();
        let mut shell = Shell::named_with(screen, Some(0.0), Some(songs), true);
        shell.offscreen(device, queue, SIZE);
        shell.offscreen_waits = false;
        shell.with_loader_for_tests(false);
        Run { shell, t: 0.0 }
    }

    /// A frame 16 ms on, paced by the wall clock.
    fn step(&mut self) {
        let started = Instant::now();
        self.t += FRAME;
        self.shell.offscreen_poll();
        self.shell
            .offscreen_frame(self.t, HostTime(self.t), FRAME as f32, false);
        let took = started.elapsed();
        if took < Duration::from_millis(16) {
            std::thread::sleep(Duration::from_millis(16) - took);
        }
    }

    /// Through the loader, nothing drawn ahead under it.
    fn revealed(&mut self) {
        let before = drawn_ahead();
        while self.shell.loader_for_tests().is_some() {
            assert!(self.t < 12.0, "never revealed");
            self.step();
            if self.shell.loader_for_tests().is_some() {
                assert_eq!(drawn_ahead(), before, "drawn ahead under the loader");
            }
        }
    }

    fn top(&self) -> String {
        self.shell
            .ui
            .layers()
            .last()
            .map(|l| l.name.clone())
            .unwrap_or_default()
    }

    /// The list drawn ahead, as the shell plans it.
    fn plan(&self) -> Vec<Planned> {
        let env = self.shell.theme.as_ref().unwrap().0.clone();
        let model = ddi_desktop::options::ahead_model(Settings::load(), Some(&ddi_desktop::options::ahead_skins()));
        ahead::plan(&env, &model, self.shell.ui.viewport(), false)
    }

    /// Whether every still of `tier` is drawn (or passed over: what it
    /// shows not here); how many of them are.
    fn done(&self, plan: &[Planned], tiers: &[Tier]) -> (bool, usize) {
        let gpu = self.shell.gpu_for_tests().unwrap();
        let mut all = true;
        let mut n = 0;
        for p in plan.iter().filter(|p| tiers.contains(&p.tier)) {
            n += 1;
            if gpu.chooser.ahead_state(&p.still) == AheadState::Waiting {
                all = false;
            }
        }
        (all, n)
    }

    /// Frames until `tiers` are drawn, idle; the seconds it took.
    fn idle_until(&mut self, plan: &[Planned], tiers: &[Tier], cap: f64, what: &str) -> f64 {
        let from = self.t;
        while !self.done(plan, tiers).0 {
            assert!(self.t - from < cap, "{what}: not drawn in {cap} s idle");
            self.step();
            // One skin readied at a time: never a second copy for it.
            let held = self.shell.gpu_for_tests().unwrap().chooser.skins_held();
            assert!(held <= 1, "{what}: {held} skins held by the stills");
        }
        self.t - from
    }

    fn state(&self) -> std::cell::Ref<'_, ddi_ui::screens::ThemeState> {
        self.shell.theme.as_ref().unwrap().0.state.borrow()
    }

    fn stills_waiting(&self) -> bool {
        self.shell.gpu_for_tests().unwrap().chooser.stills_waiting()
    }
}

fn fresh(level: Level, off: bool) {
    storage::install(Rc::new(MemoryStore::default()));
    Settings {
        level,
        language: Some("en".into()),
        stills_ahead_off: off,
        ..Settings::default()
    }
    .save();
    ddi_l10n::set_language("en");
}

fn table() -> bool {
    std::env::var_os("DDI_AHEAD_TABLE").is_some()
}

#[test]
fn drawn_ahead_on_the_start_menu_then_shown_at_once() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    for level in [Level::Basic, Level::Advanced] {
        fresh(level, false);
        let mut run = Run::on(&adapter, "start");
        run.revealed();
        let plan = run.plan();
        let home = run.idle_until(&plan, &[Tier::Home], 60.0, "the home");
        let section = home + run.idle_until(&plan, &[Tier::Section], 60.0, "the last section");
        let focused = section + run.idle_until(&plan, &[Tier::Focused], 60.0, "its focused card");
        // Settings' home: every still shown on the first frame it is
        // drawn (its entrance's first), none left to draw.
        assert!(run.shell.ui.open_settings(true), "Settings opened");
        let mut frames = 0;
        while run.top() != "options" {
            run.step();
            frames += 1;
            assert!(frames < 60, "Settings never came");
        }
        let [asked, drawn] = run.state().home_stills;
        let shown = run.state().home_shown;
        assert!(asked > 0, "the home asked for none on its first frame");
        assert_eq!(
            (drawn, shown),
            (asked, asked),
            "home: of {asked}, in and shown on its first frame"
        );
        let home_first = (shown, asked);
        // Under the entrance, then idle: still nothing to draw.
        for _ in 0..90 {
            run.step();
            assert!(!run.stills_waiting(), "the home drew one again");
        }
        // The last section (its tile focused): its cards' stills shown on
        // the section's first frame.
        run.shell.offscreen_key("Enter", "Enter");
        let mut frames = 0;
        let section_first = loop {
            run.step();
            frames += 1;
            let cards = run.state().cards.clone();
            if let Some(c) = cards {
                assert!(
                    c.stills > 0,
                    "the section asked for none on its first frame"
                );
                assert_eq!(
                    (c.drawn, c.shown),
                    (c.stills, c.stills),
                    "the section's stills on its first frame"
                );
                assert!(!run.stills_waiting(), "a card's still drawn on opening");
                break (c.shown, c.stills);
            }
            assert!(frames < 90, "the section never came");
        };
        // Its focused card's chooser or dial: every tile shown on its
        // first frame.
        for _ in 0..30 {
            run.step();
        }
        run.shell.offscreen_key("Enter", "Enter");
        let mut chooser = None;
        for _ in 0..30 {
            run.step();
            if let Some(c) = run.state().chooser.clone() {
                chooser = Some(c);
                break;
            }
            if run.state().dial.is_some() {
                break;
            }
        }
        if let Some(c) = &chooser {
            assert_eq!(c.drawn, c.stills, "the chooser's tiles on its first frame");
        }
        assert!(
            !run.stills_waiting(),
            "the focused card's pictures drawn on opening"
        );
        if table() {
            let mut run = Run::on(&adapter, "start");
            run.revealed();
            let plan = run.plan();
            let started = Instant::now();
            let tiers = [
                Tier::Home,
                Tier::Section,
                Tier::Focused,
                Tier::Rest,
                Tier::Others,
                Tier::Advanced,
            ];
            let all = run.idle_until(&plan, &tiers, 900.0, "everything");
            let gpu = run.shell.gpu_for_tests().unwrap();
            let passed = plan
                .iter()
                .filter(|p| gpu.chooser.ahead_state(&p.still) == AheadState::Passed)
                .count();
            eprintln!(
                "{level:?}: home {home:.1} s ({} stills, first frame shows {home_first:?}), last section {section:.1} s ({}, first frame shows {section_first:?}), focused card {focused:.1} s ({}, chooser {:?}), everything {all:.1} s ({} stills, {passed} passed over, {:.1} s of the wall); {} drawn; held {:?}",
                run.done(&plan, &[Tier::Home]).1,
                run.done(&plan, &[Tier::Section]).1,
                run.done(&plan, &[Tier::Focused]).1,
                chooser.map(|c| (c.drawn, c.stills)),
                plan.len(),
                started.elapsed().as_secs_f64(),
                drawn_ahead(),
                gpu.chooser.held(),
            );
        }
    }
}

#[test]
fn nothing_drawn_ahead_during_a_play_nor_after_a_key() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    fresh(Level::Advanced, false);
    let mut run = Run::on(&adapter, "select");
    run.revealed();
    // Drawing ahead on song select once it idles.
    let first = drawn_ahead();
    while drawn_ahead() == first {
        assert!(run.t < 60.0, "nothing drawn ahead on song select");
        run.step();
    }
    // A key: nothing for the idle second after it.
    run.shell.offscreen_key("ArrowDown", "ArrowDown");
    run.step();
    let after_key = drawn_ahead();
    for _ in 0..55 {
        run.step();
    }
    assert_eq!(
        drawn_ahead(),
        after_key,
        "drawn ahead within a second of a key"
    );
    assert!(
        run.shell.gpu_for_tests().unwrap().chooser.ahead_left() > 0,
        "the list still has work"
    );
    // A play through the play host, its prompt, its play, its results:
    // nothing drawn ahead while the prompt or the play shows, nor on the
    // results before their grade landed (round PA2).
    *run.shell.play.requested.borrow_mut() =
        Some(ddi_desktop::play::Request::song("beatucada", 2, true));
    run.shell.play.start_when_ready = true;
    run.step();
    let before = drawn_ahead();
    let mut shown = 0;
    while !run.shell.play.playing() {
        assert!(run.t < 120.0, "the play never started: {}", run.top());
        run.step();
        shown += 1;
    }
    for _ in 0..300 {
        run.step();
        shown += 1;
    }
    run.shell.offscreen_key("Escape", "Escape");
    run.step();
    run.shell.offscreen_key("Escape", "Escape");
    while run.top() != "results" {
        assert!(run.t < 180.0, "no results: {}", run.top());
        run.step();
        shown += 1;
    }
    assert_eq!(
        drawn_ahead(),
        before,
        "drawn ahead while the prompt or the play showed ({shown} frames)"
    );
    // The results: shut until their grade has landed and they rest.
    while run.shell.ui.ahead() != ddi_ui::Ahead::Open {
        assert!(run.t < 240.0, "the results never waited on the player");
        assert!(!run.shell.play.idle(), "the results still show");
        assert_eq!(
            drawn_ahead(),
            before,
            "drawn ahead on the results before they rest"
        );
        run.step();
    }
    // Then drawing ahead goes on where it stopped.
    while drawn_ahead() == before {
        assert!(run.t < 300.0, "nothing drawn ahead on the results at rest");
        run.step();
    }
    assert!(!run.shell.play.idle(), "the results still show");
}

#[test]
fn nothing_drawn_ahead_with_the_switch_off() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    fresh(Level::Advanced, true);
    let mut run = Run::on(&adapter, "start");
    run.revealed();
    let before = drawn_ahead();
    for _ in 0..600 {
        run.step();
    }
    assert_eq!(drawn_ahead(), before, "drawn ahead with the switch Off");
    let gpu = run.shell.gpu_for_tests().unwrap();
    assert_eq!(
        gpu.chooser.ahead_left(),
        0,
        "a list made with the switch Off"
    );
    assert!(
        !gpu.chooser.ahead_wants_frames(),
        "frames asked for with the switch Off"
    );
}

/// Round PA2: after the whole list was drawn ahead on the start menu (the
/// stills' preview left holding the last skin it readied), a play from
/// its prompt to its results holds its skin once: gameplay lets go of
/// the skin drawing ahead readied (`Stills::set_play`), the stills drawn
/// kept. Counters only: the skin store's copies on every frame.
#[test]
fn a_play_after_drawing_ahead_holds_its_skin_once() {
    use ddi_render::skin_store;
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    fresh(Level::Basic, false);
    let mut run = Run::on(&adapter, "start");
    run.revealed();
    // Idle on the start menu until the list is drawn.
    let from = run.t;
    loop {
        run.step();
        let gpu = run.shell.gpu_for_tests().unwrap();
        if gpu.chooser.ahead_left() == 0 && !gpu.chooser.ahead_wants_frames() && run.t - from > 2.0
        {
            break;
        }
        assert!(
            run.t - from < 120.0,
            "the list never drawn on the start menu"
        );
    }
    let gpu = run.shell.gpu_for_tests().unwrap();
    let kept = gpu.chooser.held().0;
    assert!(kept > 0, "nothing drawn ahead");
    let before = skin_store::stats_all();
    // The prompt, its play, a quit, the results: one copy on every frame
    // but the prompt's first (which lets go of the stills' skin).
    *run.shell.play.requested.borrow_mut() =
        Some(ddi_desktop::play::Request::song("beatucada", 2, true));
    run.shell.play.start_when_ready = true;
    let mut frames = 0;
    let mut most = 0;
    let mut check = |run: &Run, frames: &mut usize| {
        *frames += 1;
        let now = skin_store::stats_all();
        if *frames > 2 {
            most = most.max(now.skins);
            assert_eq!(
                now.skins,
                1,
                "frame {frames} ({}): {now:?}; {before:?} before",
                run.top()
            );
            assert!(!run.shell.gpu_for_tests().unwrap().chooser.skin_kept());
        }
    };
    while !run.shell.play.playing() {
        assert!(
            run.t - from < 240.0,
            "the play never started: {}",
            run.top()
        );
        run.step();
        check(&run, &mut frames);
    }
    for _ in 0..120 {
        run.step();
        check(&run, &mut frames);
    }
    run.shell.offscreen_key("Escape", "Escape");
    run.step();
    run.shell.offscreen_key("Escape", "Escape");
    while run.top() != "results" {
        assert!(run.t - from < 300.0, "no results: {}", run.top());
        run.step();
        check(&run, &mut frames);
    }
    for _ in 0..240 {
        run.step();
        check(&run, &mut frames);
    }
    assert_eq!(most, 1);
    assert!(
        run.shell.gpu_for_tests().unwrap().chooser.held().0 >= kept,
        "the stills drawn ahead kept through the play"
    );
}

/// Round PA3: once the whole list is drawn on the start menu (frames
/// driven until drawing ahead wants none), the stills' preview lets go of
/// the last skin it readied: the device holds the field preview's one
/// copy, the stills drawn kept. Counters only.
#[test]
fn an_idle_start_menu_holds_one_skin_once_the_list_is_drawn() {
    use ddi_render::skin_store;
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    fresh(Level::Basic, false);
    let mut run = Run::on(&adapter, "start");
    run.revealed();
    let from = run.t;
    let before = drawn_ahead();
    let mut most = 0;
    loop {
        run.step();
        most = most.max(skin_store::stats_all().skins);
        let gpu = run.shell.gpu_for_tests().unwrap();
        if gpu.chooser.ahead_left() == 0
            && !gpu.chooser.ahead_wants_frames()
            && drawn_ahead() > before
        {
            break;
        }
        assert!(
            run.t - from < 120.0,
            "the list never drawn on the start menu"
        );
    }
    assert!(
        most >= 2,
        "the field preview's copy and the stills' while drawing ahead: {most}"
    );
    // The frame that lets it go, and a few after.
    for _ in 0..5 {
        run.step();
    }
    let gpu = run.shell.gpu_for_tests().unwrap();
    let now = skin_store::stats_all();
    assert_eq!(now.skins, 1, "one copy on an idle start menu: {now:?}");
    assert_eq!(
        gpu.chooser.skins_held(),
        0,
        "the stills' previews hold none"
    );
    assert!(!gpu.chooser.skin_kept());
    assert!(gpu.chooser.held().0 > 0, "the stills drawn kept");
    assert!(!gpu.chooser.ahead_wants_frames(), "no frames asked for");
}

/// Code review 4, finding 4: a change of the screen's size or scale
/// while drawing ahead is open makes its list again for the new size
/// (no input comes with it to close and open drawing ahead), drawing
/// ahead going on.
#[test]
fn a_resize_while_drawing_ahead_makes_the_list_again() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    fresh(Level::Basic, false);
    let mut run = Run::on(&adapter, "start");
    run.revealed();
    let from = run.t;
    let before = drawn_ahead();
    loop {
        run.step();
        let gpu = run.shell.gpu_for_tests().unwrap();
        if gpu.chooser.ahead_left() == 0
            && !gpu.chooser.ahead_wants_frames()
            && drawn_ahead() > before
        {
            break;
        }
        assert!(
            run.t - from < 120.0,
            "the list never drawn on the start menu"
        );
    }
    assert_eq!(run.shell.ui.ahead(), ddi_ui::Ahead::Open);
    run.shell.ui.handle(ddi_ui::UiEvent::Resize {
        size: [1600.0, 900.0],
        ratio: 1.0,
    });
    run.step();
    assert_eq!(
        run.shell.ui.ahead(),
        ddi_ui::Ahead::Open,
        "a resize is no input"
    );
    let gpu = run.shell.gpu_for_tests().unwrap();
    assert!(
        gpu.chooser.ahead_left() > 0,
        "the list made again at the new size"
    );
    let drawn = drawn_ahead();
    for _ in 0..120 {
        run.step();
    }
    assert!(drawn_ahead() > drawn, "drawn ahead at the new size");
}

/// Round FU: what the stills make of their own for drawing ahead (their
/// field preview's pipelines, the dancing hand's model and its scene's
/// pipeline, the touch controls' 2D pass) each in a step of its own,
/// before the still that wants it and never with a still drawn: made at
/// once, each held a frame of Firefox's 40 to 90 ms over WebGL2.
#[test]
fn drawing_ahead_makes_its_own_parts_a_step_each() {
    let _turn = TURN.lock().unwrap_or_else(|p| p.into_inner());
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    fresh(Level::Advanced, false);
    let mut run = Run::on(&adapter, "start");
    run.revealed();
    let plan = run.plan();
    let tiers = [
        Tier::Home,
        Tier::Section,
        Tier::Focused,
        Tier::Rest,
        Tier::Others,
        Tier::Advanced,
    ];
    let _ = ddi_shell::stills::take_ahead_step();
    let mut steps = Vec::new();
    let from = run.t;
    while !run.done(&plan, &tiers).0 {
        assert!(run.t - from < 600.0, "the list not drawn in 600 s idle");
        run.step();
        steps.extend(ddi_shell::stills::take_ahead_step());
    }
    let parts = ["preview", "hand", "touch", "skin", "ready"];
    let first_still = steps.iter().position(|s| !parts.contains(s));
    let before = |at: Option<usize>, what: &str| {
        steps[..at.unwrap_or(steps.len())]
            .iter()
            .filter(|s| **s == what)
            .count()
    };
    let all = |what: &str| before(None, what);
    assert!(first_still.is_some(), "no still drawn ahead: {steps:?}");
    // The preview's four parts, a step each.
    assert_eq!(before(first_still, "preview"), 4, "{steps:?}");
    assert_eq!(all("preview"), 4, "{steps:?}");
    let hand = steps.iter().position(|s| *s == "scene with a hand");
    let touch = steps.iter().position(|s| *s == "scene with touch controls");
    assert!(hand.is_some(), "no scene with a hand drawn ahead: {steps:?}");
    assert_eq!((before(hand, "hand"), all("hand")), (2, 2), "{steps:?}");
    if touch.is_some() {
        assert_eq!((before(touch, "touch"), all("touch")), (1, 1), "{steps:?}");
    } else {
        assert_eq!(all("touch"), 0, "{steps:?}");
    }
}
