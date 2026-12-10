//! The app's opening under its loader (round DS-A, `ddi_desktop::boot`)
//! with steps held back on purpose (`boot::hold`, TESTS ONLY), so that
//! nothing here depends on this machine's speed: the loader's frames keep
//! coming while a step is held, its bar shows and keeps moving, never
//! back and never full; nothing is pressed under it; the screens come in
//! once what they need is in, and what has no bound (the play history
//! and the library's list) waits at most its cap and then goes on
//! behind the menu, the history taken in after; what is bounded (the
//! images) is waited for. A window closed under the loader quits at once.
//! The window left fullscreen is waited for (its restore faked: an
//! offscreen shell has no window). Whatever brought the screens in
//! (everything in, a cap, a play started at once), the screens after it
//! come in as ever, seen: none is held for
//! a loader that is gone.
//!
//! The offscreen shell is given the window's loader
//! (`Shell::with_loader_for_tests`) on its frames' clock: 16 ms a frame,
//! the frames paced by the wall clock too, so that the threads' work
//! (the images, the preview's pipelines, the skin) comes in at its own
//! pace beside them. Skipped where there is no GPU adapter (CI).

mod common;

use std::rc::Rc;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use ddi_desktop::boot::{self, hold};
use ddi_desktop::gpu;
use ddi_desktop::shell::Shell;
use ddi_platform::HostTime;
use ddi_platform::storage::{self, MemoryStore};
use ddi_render::skin_store;

const SIZE: [u32; 2] = [1280, 720];
const FRAME: f64 = 0.016;

struct Run {
    shell: Shell,
    t: f64,
}

impl Run {
    fn new(adapter: &wgpu::Adapter) -> Run {
        Run::on(adapter, "start")
    }

    /// The window's run opened on `screen` (`--play` opens on song
    /// select, the prompt over it).
    fn on(adapter: &wgpu::Adapter, screen: &str) -> Run {
        let (device, queue) = gpu::device(adapter).unwrap();
        // The history read on its thread, as the window's run reads it.
        ddi_desktop::history::set_threaded_for_tests(Some(true));
        let songs = ddi_desktop::songs::Songs::new(Vec::new());
        songs.start(std::sync::Arc::new(|| {}));
        // Built as the window's run builds them: the entrances held for the
        // loader, the start menu's title in place.
        ddi_desktop::boot::set_window_run();
        let mut shell = Shell::named_with(screen, Some(0.0), Some(songs), true);
        shell.offscreen(device, queue, SIZE);
        // Drawn as a window's frames: never waiting for images.
        shell.offscreen_waits = false;
        shell.with_loader_for_tests(false);
        Run { shell, t: 0.0 }
    }

    /// One turn of the loop and a frame, 16 ms on.
    fn step(&mut self) {
        std::thread::sleep(Duration::from_millis(16));
        self.t += FRAME;
        self.shell.offscreen_poll();
        self.shell
            .offscreen_frame(self.t, HostTime(self.t), FRAME as f32, false);
    }

    fn waiting(&self) -> bool {
        self.shell.loader_for_tests().is_some_and(|(w, _)| w)
    }

    fn bar(&self) -> Option<f32> {
        self.shell
            .loader_for_tests()
            .and_then(|(_, b)| b)
            .map(|b| b.0)
    }

    /// Past the menu after the reveal: the first press focuses, the
    /// second opens the choice (song select); that screen is seen, never
    /// held for a loader that is gone.
    fn past_the_menu(&mut self, why: &str) {
        let menu = self.top();
        for _ in 0..30 {
            self.step();
        }
        self.shell.offscreen_key("Enter", "Enter");
        self.step();
        self.shell.offscreen_key("Enter", "Enter");
        for _ in 0..60 {
            self.step();
        }
        assert_ne!(self.top(), menu, "{why}: the menu's choice opened nothing");
        self.seen(why);
    }

    /// The top screen is in: nothing held, its header whole.
    fn seen(&self, why: &str) {
        assert!(!self.shell.ui.holding(), "{why}: a screen held");
        let header = self
            .shell
            .ui
            .actor("Header")
            .unwrap_or_else(|| panic!("{why}: no header on {}", self.top()));
        assert_eq!(
            header.current().diffuse()[3],
            1.0,
            "{why}: {} stayed unseen",
            self.top()
        );
    }

    /// What the loader readies ahead is made: the settings' skin on the
    /// field preview, readied to draw, and a play's view.
    fn readied(&self) -> bool {
        let (_, ahead) = self.shell.revealed_for_tests();
        !self
            .shell
            .arriving_for_tests()
            .contains(&"field preview's skin")
            && self.shell.drawn_ahead_for_tests()
            && ahead
    }

    fn top(&self) -> String {
        self.shell
            .ui
            .layers()
            .last()
            .map(|l| l.name.clone())
            .unwrap_or_default()
    }
}

/// The file's tests take turns: they share the process's holds
/// (`boot::hold`), its `DDI_HOME`, its window's run and its history's
/// thread, so that run side by side by the harness one's held step would
/// be the other's (code review 3). Each takes the turn for its whole body.
static TURN: Mutex<()> = Mutex::new(());

/// This test's turn. A test before that failed in its turn left it
/// poisoned, and perhaps a step held: taken anyway, what it held let go,
/// so that each test fails by its own name alone.
fn turn() -> MutexGuard<'static, ()> {
    TURN.lock().unwrap_or_else(|poisoned| {
        use hold::Step;
        for step in [
            Step::Fonts,
            Step::History,
            Step::Images,
            Step::Library,
            Step::Sound,
            Step::Ahead,
        ] {
            hold::release(step);
        }
        hold::unbounded(false);
        ddi_desktop::history::set_threaded_for_tests(None);
        TURN.clear_poison();
        poisoned.into_inner()
    })
}

#[test]
fn the_loader_waits_for_a_held_step_and_its_bar_keeps_moving() {
    let _turn = turn();
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let dir = std::env::temp_dir().join(format!("ddi-opening-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // SAFETY: set before any thread of this test reads the environment.
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    storage::install(Rc::new(MemoryStore::default()));
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };

    // 1. The history held until released: the loader waits through
    // the bar's threshold, its bar moving every frame, never back, never
    // full; a key pressed under it reaches nothing.
    hold::hold(hold::Step::History, None);
    let mut run = Run::new(&adapter);
    let start = run.top();
    let mut last = 0.0f32;
    let mut shown_at = None;
    while run.t < 2.0 {
        run.step();
        assert!(run.waiting(), "in at {:.3} with the history held", run.t);
        if let Some(p) = run.bar() {
            shown_at.get_or_insert(run.t);
            assert!(p >= last, "back from {last} to {p} at {:.3}", run.t);
            if run.t > shown_at.unwrap() + FRAME {
                assert!(p > last, "standing at {p} at {:.3}", run.t);
            }
            assert!(f64::from(p) < boot::SHARE, "full at {:.3}", run.t);
            last = p;
        }
        if (run.t - 1.0).abs() < FRAME / 2.0 {
            run.shell.offscreen_key("Enter", "Enter");
            run.shell.offscreen_key("ArrowDown", "ArrowDown");
        }
    }
    let shown_at = shown_at.expect("the bar shown");
    assert!(
        shown_at * 1000.0 >= boot::SHOW_BAR_AFTER_MS,
        "the bar before its threshold: {shown_at}"
    );
    assert_eq!(run.top(), start, "nothing pressed under the loader");
    assert!(ddi_desktop::history::reading());
    // Released: the history in, the screens in soon after, the bar
    // filled on the way.
    hold::release(hold::Step::History);
    let released = run.t;
    while run.waiting() && run.t < released + 5.0 {
        run.step();
        if let Some(p) = run.bar() {
            assert!(p >= last, "back at {:.3}", run.t);
            last = p;
        }
    }
    assert!(!run.waiting(), "in after the history came");
    assert!(!ddi_desktop::history::reading());
    assert!(
        run.t - released < boot::BEHIND_CAP_MS / 1000.0,
        "in only at the cap: {:.3}",
        run.t - released
    );
    // The screens after the menu come in as ever: none is held for a
    // loader that is gone (the first press focuses, the second opens
    // song select, which is seen).
    for _ in 0..30 {
        run.step();
    }
    run.shell.offscreen_key("Enter", "Enter");
    run.step();
    run.shell.offscreen_key("Enter", "Enter");
    for _ in 0..60 {
        run.step();
    }
    assert_ne!(run.top(), start, "the menu's choice opened nothing");
    assert!(
        !run.shell.ui.holding(),
        "a screen after the loader held for it"
    );
    let header = run
        .shell
        .ui
        .actor("Header")
        .expect("the next screen's header");
    assert_eq!(
        header.current().diffuse()[3],
        1.0,
        "the screen after the menu stayed unseen"
    );

    // 2. The history held past its cap: the menu comes in without it and
    // it goes on behind (read once released, taken in by the loop).
    hold::hold(hold::Step::History, None);
    let mut run = Run::new(&adapter);
    while run.waiting() && run.t < 9.0 {
        run.step();
    }
    assert!(!run.waiting(), "in at the history's cap");
    assert!(
        run.t * 1000.0 >= boot::BEHIND_CAP_MS,
        "in before the cap: {:.3}",
        run.t
    );
    assert!(ddi_desktop::history::reading(), "still behind the menu");
    hold::release(hold::Step::History);
    let released = run.t;
    while ddi_desktop::history::reading() && run.t < released + 5.0 {
        run.step();
    }
    assert!(!ddi_desktop::history::reading(), "taken in behind the menu");
    // In by the cap, the screens after the menu come in as ever.
    run.past_the_menu("after the history's cap");

    // 3. The library's list held past its cap: the same (song select's
    // reading line says so behind the menu).
    hold::hold(hold::Step::Library, None);
    let mut run = Run::new(&adapter);
    while run.waiting() && run.t < 9.0 {
        run.step();
    }
    assert!(!run.waiting(), "in at the library's cap");
    assert!(run.t * 1000.0 >= boot::BEHIND_CAP_MS);
    hold::release(hold::Step::Library);

    // 4. The images held (bounded): waited for past the history's cap,
    // the bar moving; released, the screens come in.
    hold::hold(hold::Step::Images, None);
    let mut run = Run::new(&adapter);
    let mut last = 0.0f32;
    while run.t < 3.5 {
        run.step();
        assert!(run.waiting(), "in at {:.3} with the images held", run.t);
        if let Some(p) = run.bar() {
            assert!(p >= last && f64::from(p) < boot::SHARE);
            last = p;
        }
    }
    hold::release(hold::Step::Images);
    let released = run.t;
    while run.waiting() && run.t < released + 5.0 {
        run.step();
    }
    assert!(!run.waiting(), "in once the images came");

    // 5. The window closed under the loader: the app quits at once.
    hold::hold(hold::Step::History, None);
    let mut run = Run::new(&adapter);
    for _ in 0..5 {
        run.step();
    }
    assert!(run.waiting());
    run.shell.close_requested();
    assert!(run.shell.quitting(), "a close under the loader quits");
    hold::release(hold::Step::History);

    // 6. The window left fullscreen, being put back (faked: an offscreen
    // shell has no window): the screens wait for it under the loader,
    // the bar moving every frame, and come in once it is in; what comes
    // after is seen.
    let mut run = Run::new(&adapter);
    run.shell.window_restore_for_tests(Some(false));
    let mut last = 0.0f32;
    let mut shown_at = None;
    // Past 3 s, and past what is readied ahead (the skin and after it:
    // in, or past its bound), so that the window alone is waited for.
    while run.t < 3.0 || (!run.readied() && run.t * 1000.0 < boot::AHEAD_WAIT_MS + 100.0) {
        run.step();
        assert!(run.waiting(), "in at {:.3} under the restore", run.t);
        if let Some(p) = run.bar() {
            shown_at.get_or_insert(run.t);
            if run.t > shown_at.unwrap() + FRAME {
                assert!(p > last, "standing at {p} at {:.3}", run.t);
            }
            assert!(f64::from(p) < boot::SHARE);
            last = p;
        }
    }
    run.shell.window_restore_for_tests(Some(true));
    let put_back = run.t;
    while run.waiting() && run.t < put_back + 2.0 {
        run.step();
    }
    assert!(!run.waiting(), "in once the window was");
    assert!(
        run.t - put_back < 0.5,
        "in {:.3} s after the window",
        run.t - put_back
    );
    run.past_the_menu("after the window's restore");

    // 7. A play asked for at the start (`--play SONG --start`): its
    // frames are its own, so the loader reveals as it starts, the images
    // still held (well before their cap); what comes after the play (its
    // results, quit) is seen, nothing held for the loader that went.
    hold::hold(hold::Step::Images, None);
    let mut run = Run::on(&adapter, "select");
    *run.shell.play.requested.borrow_mut() =
        Some(ddi_desktop::play::Request::song("beatucada", 2, true));
    run.shell.play.start_when_ready = true;
    while !run.shell.play.playing() && run.t < 10.0 {
        run.step();
    }
    assert!(
        run.shell.play.playing(),
        "the play never started: {}",
        run.top()
    );
    for _ in 0..30 {
        run.step();
    }
    assert!(!run.waiting(), "a play kept the loader");
    assert!(
        run.t * 1000.0 < boot::CAP_MS,
        "in only at the cap: {:.3}",
        run.t
    );
    run.shell.offscreen_key("Escape", "Escape");
    run.step();
    run.shell.offscreen_key("Escape", "Escape");
    while run.top() != "results" && run.t < 30.0 {
        run.step();
    }
    assert_eq!(run.top(), "results", "the quit's results");
    for _ in 0..60 {
        run.step();
    }
    hold::release(hold::Step::Images);
    for _ in 0..60 {
        run.step();
    }
    run.seen("after a play revealed it");

    // 8. What is readied ahead held (round DS-A, phase 4: the skin's
    // drawing and a play's view, a step a frame on the window's thread):
    // the loader waits, its bar moving every frame, never full; released,
    // the screens come in once it is made (or at its bound).
    hold::hold(hold::Step::Ahead, None);
    let mut run = Run::new(&adapter);
    let mut last = 0.0f32;
    let mut shown_at = None;
    while run.t < 2.0 {
        run.step();
        assert!(run.waiting(), "in at {:.3} with what is ahead held", run.t);
        if let Some(p) = run.bar() {
            shown_at.get_or_insert(run.t);
            assert!(p >= last, "back at {:.3}", run.t);
            if run.t > shown_at.unwrap() + FRAME {
                assert!(p > last, "standing at {p} at {:.3}", run.t);
            }
            assert!(f64::from(p) < boot::SHARE);
            last = p;
        }
    }
    assert!(!run.readied(), "made ahead while held");
    hold::release(hold::Step::Ahead);
    while run.waiting() && run.t < 12.0 {
        run.step();
    }
    assert!(!run.waiting(), "in once what is ahead was made");
    let (all_in, _) = run.shell.revealed_for_tests();
    if run.t * 1000.0 < boot::AHEAD_WAIT_MS {
        // In before its bound: because it was all made.
        assert_eq!(
            all_in,
            Some(true),
            "in before its bound with something missing"
        );
    }
    run.past_the_menu("after what is ahead");
    ddi_desktop::history::set_threaded_for_tests(None);
}

/// What the loader readied ahead is there on the first screens' first
/// frames (round DS-A, phase 4), its bounds lifted (`hold::unbounded`) so
/// that this machine's speed decides nothing: the screens came in with
/// everything in; song select from the menu is seen; the start prompt
/// from its Enter on a bundled song takes the play's view made ahead and
/// shows its controls' diagram from its first frames, the skin never
/// arriving after it (the field preview's skin readied under the
/// loader); its play starts; the screens after are seen.
#[test]
fn what_the_loader_readied_is_there_on_the_first_screens() {
    let _turn = turn();
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    storage::install(Rc::new(MemoryStore::default()));
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    hold::unbounded(true);
    for round in 0..3 {
        let mut run = Run::new(&adapter);
        while run.waiting() && run.t < 30.0 {
            run.step();
        }
        let (all_in, ahead) = run.shell.revealed_for_tests();
        assert_eq!(all_in, Some(true), "{round}: in with something missing");
        assert!(ahead, "{round}: no play's view made ahead");
        assert!(run.readied(), "{round}: not readied");
        // Song select, seen.
        run.past_the_menu("song select from the menu");
        assert_eq!(run.top(), "select");
        // The prompt: the diagram's skin there from its first frames.
        run.shell.offscreen_key("Enter", "Enter");
        let mut came = None;
        for i in 0..120 {
            run.step();
            if came.is_none() && run.layer("play-prompt") {
                came = Some(i);
            }
            if came.is_some() {
                let arriving = run.shell.arriving_for_tests();
                assert!(
                    !arriving.contains(&"field preview's skin"),
                    "{round}: the diagram's skin arrived after the prompt, frame {i}"
                );
            }
        }
        assert!(came.is_some(), "{round}: no prompt: {}", run.top());
        let (_, ahead) = run.shell.revealed_for_tests();
        assert!(!ahead, "{round}: the prompt made a view of its own");
        // Its play starts.
        run.shell.offscreen_key("Enter", "Enter");
        for _ in 0..600 {
            if run.shell.play.playing() {
                break;
            }
            run.step();
        }
        assert!(run.shell.play.playing(), "{round}: the play never started");
        for _ in 0..30 {
            run.step();
        }
        run.shell.offscreen_key("Escape", "Escape");
        run.step();
        run.shell.offscreen_key("Escape", "Escape");
        for _ in 0..600 {
            if run.top() == "results" {
                break;
            }
            run.step();
        }
        assert_eq!(run.top(), "results", "{round}: the quit's results");
        for _ in 0..60 {
            run.step();
        }
        run.seen("the results");
    }
    hold::unbounded(false);
    ddi_desktop::history::set_threaded_for_tests(None);
}

/// From its start prompt to its results a play holds its skin once on the
/// device (round SKM): the play's view adopts the copy of the skin's
/// textures the field preview (the prompt's controls diagram) holds,
/// uploading nothing, and both draw from that one copy while the play
/// shows. Counted by the store (`ddi_render::skin_store`), every frame.
#[test]
fn a_play_holds_its_skin_once() {
    let _turn = turn();
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    storage::install(Rc::new(MemoryStore::default()));
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    hold::unbounded(true);
    let mut run = Run::new(&adapter);
    while run.waiting() && run.t < 30.0 {
        run.step();
    }
    assert!(run.readied(), "not readied");
    run.past_the_menu("song select from the menu");
    let before = skin_store::stats_all();
    assert_eq!(
        before.skins, 1,
        "the field preview's copy alone: {before:?}"
    );
    // Every frame from the prompt to the results: one copy, the same.
    let mut users = 0;
    let mut frames = |run: &mut Run, what: &str, done: &mut dyn FnMut(&Run) -> bool| {
        for _ in 0..900 {
            run.step();
            let now = skin_store::stats_all();
            assert!(
                now.skins == 1 && now.bytes == before.bytes,
                "{what}: {now:?}, {before:?} before the prompt"
            );
            users = users.max(now.users);
            if done(run) {
                return;
            }
        }
        panic!("{what}: never came ({})", run.top());
    };
    run.shell.offscreen_key("Enter", "Enter");
    frames(&mut run, "the prompt", &mut |r| r.layer("play-prompt"));
    run.shell.offscreen_key("Enter", "Enter");
    frames(&mut run, "the play's start", &mut |r| {
        r.shell.play.playing()
    });
    let mut shown = 0;
    frames(&mut run, "the play", &mut |_| {
        shown += 1;
        shown > 60
    });
    run.shell.offscreen_key("Escape", "Escape");
    run.step();
    run.shell.offscreen_key("Escape", "Escape");
    frames(&mut run, "the results", &mut |r| r.top() == "results");
    let mut shown = 0;
    frames(&mut run, "on the results", &mut |_| {
        shown += 1;
        shown > 30
    });
    let after = skin_store::stats_all();
    assert!(
        users >= 2,
        "the play's view drew from the preview's copy: {users}"
    );
    assert_eq!(
        after.shared, before.shared,
        "nothing uploaded again: {after:?}"
    );
    assert!(after.adopted > before.adopted, "adopted: {after:?}");
    hold::unbounded(false);
    ddi_desktop::history::set_threaded_for_tests(None);
}

/// TESTS AND TOOLS ONLY: the loader's sheets, to look at
/// (`DDI_OPENING_SHEETS=<dir> cargo test -p ddi-desktop --test opening
/// sheets -- --ignored`): for each size, language and motion, a slow start
/// (the history held 1.5 s: the first frame, the bar at a few points, the
/// reveal's frames, the menu after, then song select opened from it) and
/// a quick one (nothing held), each a PNG of frames left to right, top to
/// bottom, at half size.
#[test]
#[ignore]
fn sheets() {
    let _turn = turn();
    let Ok(out) = std::env::var("DDI_OPENING_SHEETS") else {
        return;
    };
    let out = std::path::PathBuf::from(out);
    std::fs::create_dir_all(&out).unwrap();
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let dir = std::env::temp_dir().join(format!("ddi-opening-sheets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    if std::env::var_os("DDI_HOME").is_none() {
        // SAFETY: set before any thread of this test reads the environment.
        unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    }
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    for (size, size_name) in [([1280u32, 720u32], "1280x720"), ([800, 500], "800x500")] {
        for lang in ["en", "ja"] {
            for reduced in [false, true] {
                if reduced && (lang == "ja" || size_name != "1280x720") {
                    continue;
                }
                for slow in [true, false] {
                    let store = Rc::new(MemoryStore::default());
                    storage::install(store);
                    let mut settings = ddi_ui::state::settings::Settings::load();
                    settings.reduced_motion = if reduced {
                        ddi_ui::state::settings::ReducedMotion::On
                    } else {
                        ddi_ui::state::settings::ReducedMotion::Off
                    };
                    settings.save();
                    ddi_l10n::force(lang);
                    let frames = sheet(&adapter, size, reduced, slow);
                    let name = format!(
                        "{}-{size_name}-{lang}{}.png",
                        if slow { "slow" } else { "quick" },
                        if reduced { "-reduced" } else { "" }
                    );
                    write_sheet(&out.join(name), size, &frames);
                }
            }
        }
    }
}

/// The frames of one start (see [`sheets`]).
fn sheet(adapter: &wgpu::Adapter, size: [u32; 2], reduced: bool, slow: bool) -> Vec<Vec<u8>> {
    let (device, queue) = gpu::device(adapter).unwrap();
    ddi_desktop::history::set_threaded_for_tests(Some(true));
    if slow {
        hold::hold(hold::Step::History, None);
    }
    let songs = ddi_desktop::songs::Songs::new(Vec::new());
    songs.start(std::sync::Arc::new(|| {}));
    // Built as the window's run builds them: the entrances held for the
    // loader, the start menu's title in place.
    ddi_desktop::boot::set_window_run();
    let mut shell = Shell::named_with("start", Some(0.0), Some(songs), true);
    shell.offscreen(device, queue, size);
    shell.offscreen_waits = false;
    shell.with_loader_for_tests(reduced);
    let mut t = 0.0;
    let mut frames = Vec::new();
    let mut frame = |shell: &mut Shell, t: &mut f64, keep: bool| {
        std::thread::sleep(Duration::from_millis(16));
        *t += FRAME;
        shell.offscreen_poll();
        let rgba = shell.offscreen_frame(*t, HostTime(*t), FRAME as f32, keep);
        if let Some(rgba) = rgba {
            frames.push(rgba);
        }
    };
    let waiting = |shell: &Shell| shell.loader_for_tests().is_some_and(|(w, _)| w);
    // The first frame as the window presents it: one prepared while the
    // window is not shown yet (its images asked for and decoded
    // meanwhile), then the first presented; then (slow) the bar at a few
    // points.
    frame(&mut shell, &mut t, false);
    std::thread::sleep(Duration::from_millis(150));
    frame(&mut shell, &mut t, true);
    if slow {
        let marks = [0.3, 0.6, 1.0, 1.45];
        let mut next = 0;
        while t < 1.5 {
            let keep = next < marks.len() && t >= marks[next];
            if keep {
                next += 1;
            }
            frame(&mut shell, &mut t, keep);
        }
        hold::release(hold::Step::History);
    }
    // The bar's last stretch and the reveal, every third frame, then the
    // menu after.
    let mut n = 0;
    while waiting(&shell) && t < 10.0 {
        n += 1;
        frame(&mut shell, &mut t, n % 3 == 0);
    }
    for i in 0..30 {
        frame(&mut shell, &mut t, i % 6 == 5);
    }
    // Past the menu: the first press focuses, the second opens song
    // select; the screens changing, then song select at rest.
    shell.offscreen_key("Enter", "Enter");
    frame(&mut shell, &mut t, false);
    shell.offscreen_key("Enter", "Enter");
    for i in 0..60 {
        frame(&mut shell, &mut t, i == 20 || i == 59);
    }
    ddi_desktop::history::set_threaded_for_tests(None);
    frames
}

/// `frames` at half size in a grid of four columns.
fn write_sheet(path: &std::path::Path, size: [u32; 2], frames: &[Vec<u8>]) {
    let (w, h) = (size[0] / 2, size[1] / 2);
    let columns = 4u32;
    let rows = (frames.len() as u32).div_ceil(columns);
    let gap = 4;
    let mut sheet = image::RgbaImage::from_pixel(
        columns * (w + gap) + gap,
        rows * (h + gap) + gap,
        image::Rgba([90, 90, 90, 255]),
    );
    for (i, rgba) in frames.iter().enumerate() {
        let img = image::RgbaImage::from_raw(size[0], size[1], rgba.clone()).unwrap();
        let small = image::imageops::thumbnail(&img, w, h);
        let (c, r) = (i as u32 % columns, i as u32 / columns);
        image::imageops::overlay(
            &mut sheet,
            &small,
            i64::from(gap + c * (w + gap)),
            i64::from(gap + r * (h + gap)),
        );
    }
    sheet.save(path).unwrap();
}

/// TESTS AND TOOLS ONLY: the first visits' frames after the opening, to
/// measure what the preload saves (`DDI_OPENING_VISITS=1 cargo test
/// --release -p ddi-desktop --test opening first_visits -- --ignored
/// --nocapture`): the menu's way to song select and to Settings, each
/// frame's time on the window's thread for 2 s after the press, the
/// fonts read on their thread as the window's run reads them.
#[test]
#[ignore]
fn first_visits() {
    let _turn = turn();
    if std::env::var_os("DDI_OPENING_VISITS").is_none() {
        return;
    }
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    for (name, downs) in [("song select", 0), ("Settings", 2)] {
        storage::install(Rc::new(MemoryStore::default()));
        let en = ddi_l10n::offered(false)
            .into_iter()
            .find(|l| l.tag == "en")
            .unwrap();
        ddi_desktop::fonts::start_for_tests(en);
        let mut run = Run::new(&adapter);
        let opened = std::time::Instant::now();
        while run.waiting() && run.t < 10.0 {
            run.step();
        }
        let up = opened.elapsed();
        // The menu at rest, then the presses: the first focuses.
        for _ in 0..30 {
            run.step();
        }
        run.shell.offscreen_key("Enter", "Enter");
        run.step();
        for _ in 0..downs {
            run.shell.offscreen_key("ArrowDown", "ArrowDown");
            run.step();
        }
        let menu = run.top();
        let pressed = std::time::Instant::now();
        run.shell.offscreen_key("Enter", "Enter");
        let press_ms = pressed.elapsed().as_secs_f64() * 1000.0;
        let mut times = Vec::new();
        // The frame the screen came in, and the first it was whole.
        let mut came: Option<usize> = None;
        let mut seen: Option<usize> = None;
        for i in 0..125 {
            let at = std::time::Instant::now();
            run.t += FRAME;
            run.shell.offscreen_poll();
            run.shell
                .offscreen_frame(run.t, HostTime(run.t), FRAME as f32, false);
            times.push(at.elapsed().as_secs_f64() * 1000.0);
            if came.is_none() && run.top() != menu {
                came = Some(i);
            }
            if seen.is_none()
                && came.is_some()
                && run
                    .shell
                    .ui
                    .actor("Header")
                    .is_some_and(|h| h.current().diffuse()[3] >= 1.0)
            {
                seen = Some(i);
            }
            std::thread::sleep(Duration::from_millis(16).saturating_sub(at.elapsed()));
        }
        let alpha = run
            .shell
            .ui
            .actor("Header")
            .map(|h| h.current().diffuse()[3]);
        eprintln!(
            "{name}: the press {press_ms:.1} ms; first frame after it {:.1} ms; the screen in at #{came:?} ({:.1} ms), whole at #{seen:?}; held {}; Header alpha at the end {alpha:?}",
            times[0],
            came.map_or(0.0, |i| times[i]),
            run.shell.ui.holding(),
        );
        let long: Vec<String> = times
            .iter()
            .enumerate()
            .filter(|(_, t)| **t > 20.0)
            .map(|(i, t)| format!("#{i} {t:.1}"))
            .collect();
        let max = times.iter().copied().fold(0.0, f64::max);
        eprintln!(
            "{name}: loader up {:.0} ms; after the press: max {max:.1} ms, over 20 ms: {} [{}]; top {}",
            up.as_secs_f64() * 1000.0,
            long.len(),
            long.join(", "),
            run.top()
        );
    }
}

/// One first visit of a walk after the reveal: the keys pressed, then
/// frames until `arrived` says the screen is up and for a while after.
struct Visit {
    name: &'static str,
    keys: &'static [(&'static str, &'static str)],
    arrived: fn(&Run) -> bool,
    frames: usize,
}

/// What a first visit came to: the frame it came in, the first frame it
/// was whole (the screens at rest and nothing arriving), the last frame
/// something still arrived into view and what, the worst frame.
#[derive(Debug, Default)]
struct Walked {
    press_ms: f64,
    came: Option<usize>,
    whole: Option<usize>,
    late: Option<(usize, Vec<&'static str>)>,
    behind: Option<(usize, Vec<&'static str>)>,
    times: Vec<f64>,
    seen: Option<bool>,
}

impl Walked {
    fn line(&self, name: &str) -> String {
        let max = self.times.iter().copied().fold(0.0, f64::max);
        let worst = self.times.iter().position(|t| *t == max).unwrap_or(0);
        let over: Vec<String> = self
            .times
            .iter()
            .enumerate()
            .filter(|(_, t)| **t > 20.0)
            .map(|(i, t)| format!("#{i} {t:.1}"))
            .collect();
        format!(
            "WALK {name}: press {:.1} ms; in at #{:?}; whole at #{:?}; last arrival into view {:?}; behind {:?}; worst #{worst} {max:.1} ms; over 20 ms: {} [{}]; header seen {:?}",
            self.press_ms,
            self.came,
            self.whole,
            self.late,
            self.behind,
            over.len(),
            over.join(", "),
            self.seen
        )
    }
}

impl Run {
    /// A frame on the wall clock (16 ms paced), its length.
    fn timed_step(&mut self) -> f64 {
        let at = std::time::Instant::now();
        self.t += FRAME;
        self.shell.offscreen_poll();
        self.shell
            .offscreen_frame(self.t, HostTime(self.t), FRAME as f32, false);
        let ms = at.elapsed().as_secs_f64() * 1000.0;
        std::thread::sleep(Duration::from_millis(16).saturating_sub(at.elapsed()));
        ms
    }

    fn visit(&mut self, v: &Visit) -> Walked {
        let mut w = Walked::default();
        for (i, (code, key)) in v.keys.iter().enumerate() {
            let pressed = std::time::Instant::now();
            self.shell.offscreen_key(code, key);
            if i + 1 == v.keys.len() {
                w.press_ms = pressed.elapsed().as_secs_f64() * 1000.0;
            } else {
                self.step();
            }
        }
        for i in 0..v.frames {
            w.times.push(self.timed_step());
            if w.came.is_none() && (v.arrived)(self) {
                w.came = Some(i);
            }
            if w.came.is_some() {
                // What would arrive into view (a sound, or the play's song
                // behind its prompt, is said apart).
                let (arriving, behind): (Vec<_>, Vec<_>) = self
                    .shell
                    .arriving_for_tests()
                    .into_iter()
                    .partition(|a| !matches!(*a, "a sound" | "the play's song"));
                if !behind.is_empty() {
                    w.behind = Some((i, behind));
                }
                if !arriving.is_empty() {
                    w.late = Some((i, arriving));
                    w.whole = None;
                } else if w.whole.is_none() && self.shell.ui.settled() {
                    w.whole = Some(i);
                }
            }
        }
        w.seen = self
            .shell
            .ui
            .actor("Header")
            .map(|h| h.current().diffuse()[3] >= 1.0);
        w
    }

    /// The start menu's focus moved onto `choice` (the first press only
    /// focuses).
    fn menu_to(&mut self, choice: &str) {
        for key in ["ArrowDown"; 8].into_iter().chain(["ArrowUp"; 8]) {
            if self.shell.ui.focused() == Some(choice) {
                return;
            }
            self.shell.offscreen_key(key, key);
            self.step();
        }
        panic!("no {choice} on the menu: {:?}", self.shell.ui.focused());
    }

    fn layer(&self, name: &str) -> bool {
        self.shell.ui.layers().iter().any(|l| l.name == name)
    }
}

/// The first visits a player makes after the reveal, in one session
/// (`DDI_OPENING_WALK=1`, with `DDI_START_LOG=1 DDI_START_LOG_SECONDS=120`
/// for each long frame's parts): song select from the menu, the prompt
/// from its Enter, the first play's start, Settings' home, a section, a
/// chooser, P's preview, the multiplayer home. Each says the frame it
/// came in, when it was whole, the last thing that arrived late and the
/// worst frame (round DS-A, phase 4).
#[test]
#[ignore = "a measurement: DDI_OPENING_WALK=1"]
fn first_visits_walk() {
    let _turn = turn();
    if std::env::var_os("DDI_OPENING_WALK").is_none() {
        return;
    }
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    storage::install(Rc::new(MemoryStore::default()));
    let en = ddi_l10n::offered(false)
        .into_iter()
        .find(|l| l.tag == "en")
        .unwrap();
    ddi_desktop::fonts::start_for_tests(en);
    let opened = std::time::Instant::now();
    let mut run = Run::new(&adapter);
    while run.waiting() && run.t < 15.0 {
        run.step();
    }
    eprintln!(
        "WALK loader up {:.0} ms; came in with everything in, a view ahead: {:?}",
        opened.elapsed().as_secs_f64() * 1000.0,
        run.shell.revealed_for_tests()
    );
    for _ in 0..30 {
        run.step();
    }
    let show = |run: &Run| {
        run.shell
            .ui
            .layers()
            .iter()
            .map(|l| l.name.clone())
            .collect::<Vec<_>>()
            .join(" > ")
    };
    let visits = [
        Visit {
            name: "song select",
            keys: &[("Enter", "Enter"), ("Enter", "Enter")],
            arrived: |r| r.top() == "select",
            frames: 120,
        },
        Visit {
            name: "the start prompt",
            keys: &[("Enter", "Enter")],
            arrived: |r| r.layer("play-prompt"),
            frames: 150,
        },
        Visit {
            name: "the first play",
            keys: &[("Enter", "Enter")],
            arrived: |r| r.shell.play.playing(),
            frames: 150,
        },
    ];
    for v in &visits {
        let w = run.visit(v);
        eprintln!("{}  [{}]", w.line(v.name), show(&run));
    }
    // Out of the play to the menu.
    run.shell.offscreen_key("Escape", "Escape");
    run.step();
    run.shell.offscreen_key("Escape", "Escape");
    for _ in 0..90 {
        run.step();
    }
    eprintln!("WALK after the quit: [{}]", show(&run));
    for _ in 0..3 {
        if run.top() == "start" {
            break;
        }
        run.shell.offscreen_key("Escape", "Escape");
        for _ in 0..60 {
            run.step();
        }
        eprintln!("WALK back: [{}]", show(&run));
    }
    run.menu_to("Options");
    let visits = [
        Visit {
            name: "Settings' home",
            keys: &[("Enter", "Enter")],
            arrived: |r| r.top() != "start",
            frames: 120,
        },
        Visit {
            name: "a section",
            keys: &[("Enter", "Enter")],
            arrived: |r| r.shell.ui.settled(),
            frames: 120,
        },
        Visit {
            name: "a chooser",
            keys: &[("Enter", "Enter")],
            arrived: |r| r.shell.ui.layers().len() > 2,
            frames: 150,
        },
        Visit {
            name: "P's preview",
            keys: &[("Escape", "Escape"), ("KeyP", "p")],
            arrived: |r| r.shell.ui.settled(),
            frames: 120,
        },
    ];
    for v in &visits {
        let w = run.visit(v);
        eprintln!("{}  [{}]", w.line(v.name), show(&run));
    }
    for _ in 0..4 {
        if run.top() == "start" {
            break;
        }
        run.shell.offscreen_key("Escape", "Escape");
        for _ in 0..60 {
            run.step();
        }
        eprintln!("WALK back: [{}]", show(&run));
    }
    run.menu_to("Multiplayer");
    let v = Visit {
        name: "the multiplayer home",
        keys: &[("Enter", "Enter")],
        arrived: |r| r.top() != "start",
        frames: 120,
    };
    let w = run.visit(&v);
    eprintln!("{}  [{}]", w.line(v.name), show(&run));
}
