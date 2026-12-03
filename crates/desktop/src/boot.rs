//! The window's opening (round DS-A, `docs/plans/desktop.md`, "The app's
//! opening"): the window shows the theme's ground from its first pixel,
//! its first frame is the first screen with its entrances held
//! (`Ui::hold_entrances`: the start menu's title standing in place over
//! its rain, as the web's loader shows them), and the screen comes in
//! once what the next screens need is in, as the web's preload has it:
//! the menus' fonts in and drawn, every image the screen asked for, the
//! field preview's pipelines compiled, the library's list and the play
//! history, and the settings' skin readied on the preview for the prompt
//! and Settings (about 0.6 s: a bar is then seen on most starts, which the
//! maintainer chose over a first prompt or Settings waiting for it,
//! round DS-A's follow-up). A bar shows only where
//! that takes longer than [`SHOW_BAR_AFTER_MS`] past the first frame
//! shown, and then moves at a bounded pace, never back, held under
//! [`SHARE`] until everything is in.
//!
//! What has no bound (the library's first scan of a large folder, a
//! history on a stalled disk) waits at most [`BEHIND_CAP_MS`]: then the
//! screen comes in and it goes on behind it, said where a person meets
//! it (song select's reading line, Settings' history rows, the prompt's
//! loading after Start). Everything else waits at most [`CAP_MS`].
//!
//! [`Loader`] is the rule, the shells' own (`ddi_ui::loader`: pure, on a
//! clock it is given, its bar paced as the web's), over the desktop's
//! parts: the shell feeds it a [`Report`] a frame. Only the player's window run has one
//! ([`set_window_run`]): the offscreen tests and the tools open on their
//! screens as before.

use std::sync::atomic::{AtomicBool, Ordering};

pub use ddi_ui::loader::{
    BAR_FADE_MS, BEHIND_CAP_MS, CAP_MS, FADE_OUT_MS, FINISH_MS, Frame, SHARE, SHOW_BAR_AFTER_MS,
};
use ddi_ui::loader::{Bound, Part};

static WINDOW_RUN: AtomicBool = AtomicBool::new(false);

/// The player's run, which opens a window (`crate::run`): its screens are
/// built with their entrances held for the loader.
pub fn set_window_run() {
    WINDOW_RUN.store(true, Ordering::Relaxed);
}

/// Whether this run opens the window with the loader
/// ([`set_window_run`]).
pub fn window_run() -> bool {
    WINDOW_RUN.load(Ordering::Relaxed)
}

/// What each part of the wait is expected to take, ms from the loader's
/// start (an image: each): the bar's weights, remembered from the last
/// start ([`Expected::load`]); a guess the first time.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Expected {
    /// The menus' fonts, until they are drawn.
    pub fonts_ms: f64,
    /// An image asked for, until it is on the device.
    pub image_ms: f64,
    /// The screen at rest.
    pub settle_ms: f64,
    /// The field preview's pipelines compiled (a second on a new build).
    pub pipelines_ms: f64,
    /// The settings' skin readied on the field preview (the prompt's and
    /// Settings').
    pub skin_ms: f64,
    /// The play history read.
    pub history_ms: f64,
    /// The library's list (its cache's, or its scan's).
    pub library_ms: f64,
}

impl Default for Expected {
    fn default() -> Expected {
        Expected {
            fonts_ms: 300.0,
            image_ms: 40.0,
            settle_ms: 50.0,
            pipelines_ms: 300.0,
            skin_ms: 600.0,
            history_ms: 50.0,
            library_ms: 50.0,
        }
    }
}

/// Where the last start's [`Expected`] is kept (desktop's storage).
const KEY: &str = "ddi.desktop.start.v1";

impl Expected {
    /// The last start's, else the defaults.
    pub fn load() -> Expected {
        ddi_platform::storage::get(ddi_platform::storage::Area::Local, KEY)
            .and_then(|t| serde_json::from_str::<Expected>(&t).ok())
            .filter(Expected::sane)
            .unwrap_or_default()
    }

    /// Kept for the next start.
    pub fn save(&self) {
        if let Ok(text) = serde_json::to_string(self) {
            let _ = ddi_platform::storage::set(ddi_platform::storage::Area::Local, KEY, &text);
        }
    }

    pub fn sane(&self) -> bool {
        [
            self.fonts_ms,
            self.image_ms,
            self.settle_ms,
            self.pipelines_ms,
            self.skin_ms,
            self.history_ms,
            self.library_ms,
        ]
        .iter()
        .all(|v| v.is_finite() && (0.0..=CAP_MS).contains(v))
    }
}

/// What the shell found this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Report {
    /// The menus' fonts are in and a frame was drawn with them.
    pub fonts: bool,
    /// Images the screens asked for, and how many of them are on the
    /// device.
    pub requested: usize,
    pub decoded: usize,
    /// No screen in a transition.
    pub settled: bool,
    /// The field preview's pipelines compiled.
    pub pipelines: bool,
    /// The settings' skin readied on the field preview.
    pub skin: bool,
    /// The play history read, and the library's list in (no bound: each
    /// waited for at most [`BEHIND_CAP_MS`]).
    pub history: bool,
    pub library: bool,
    /// A play runs (`--play … --start`): its frames are the play's, the
    /// screens come in at once.
    pub playing: bool,
}

impl Report {
    /// Everything in.
    pub fn all_in(&self) -> bool {
        self.bounded_in() && self.history && self.library
    }

    fn bounded_in(&self) -> bool {
        self.fonts && self.decoded >= self.requested && self.settled && self.pipelines && self.skin
    }

    /// As the shared rule's parts (`ddi_ui::loader`), weighted by `e`.
    fn parts(&self, e: &Expected) -> [Part; 7] {
        use Bound::{Behind, Waited};
        [
            Part::one("fonts", e.fonts_ms, self.fonts, Waited),
            Part {
                id: "images",
                expected_ms: e.image_ms,
                asked: self.requested,
                done: self.decoded,
                bound: Waited,
            },
            Part::one("settle", e.settle_ms, self.settled, Waited),
            Part::one("pipelines", e.pipelines_ms, self.pipelines, Waited),
            Part::one("skin", e.skin_ms, self.skin, Waited),
            Part::one("history", e.history_ms, self.history, Behind),
            Part::one("library", e.library_ms, self.library, Behind),
        ]
    }
}

/// The loader's rule (`ddi_ui::loader::Loader`, shared with the web's
/// shape) over the desktop's parts ([`Report`]) and their remembered
/// times ([`Expected`]).
pub struct Loader {
    inner: ddi_ui::loader::Loader,
    expected: Expected,
}

impl Loader {
    pub fn new(expected: Expected, reduced: bool) -> Loader {
        Loader {
            inner: ddi_ui::loader::Loader::new(reduced),
            expected,
        }
    }

    /// The first frame was shown at `now`.
    pub fn presented(&mut self, now: f64) {
        self.inner.presented(now);
    }

    /// Whether the first frame was shown.
    pub fn was_presented(&self) -> bool {
        self.inner.was_presented()
    }

    /// Whether the screens wait under the loader: no input reaches them.
    pub fn waiting(&self) -> bool {
        self.inner.waiting()
    }

    /// Whether the screen was ready (or a cap came).
    pub fn ready(&self) -> bool {
        self.inner.ready()
    }

    /// The bar's progress as reported now (tests).
    pub fn target(&self) -> f64 {
        self.inner.target()
    }

    /// The weights measured this start (where they were), for the next.
    pub fn measured(&self) -> Expected {
        let mut e = self.expected;
        for (id, ms) in self.inner.measured() {
            let slot = match id {
                "fonts" => &mut e.fonts_ms,
                "images" => &mut e.image_ms,
                "settle" => &mut e.settle_ms,
                "pipelines" => &mut e.pipelines_ms,
                "skin" => &mut e.skin_ms,
                "history" => &mut e.history_ms,
                "library" => &mut e.library_ms,
                _ => continue,
            };
            *slot = ms;
        }
        e
    }

    /// The frame at `now` (ms on the clock [`Loader::presented`] is told
    /// by) after `report`.
    pub fn step(&mut self, now: f64, report: &Report) -> Frame {
        self.inner
            .step(now, &report.parts(&self.expected), report.playing)
    }
}

/// Whether a key's event reaches the screens: none under the loader
/// (`waiting`), and none of a key pressed under it until it is pressed
/// again (its repeats and its release after the reveal included: a key
/// held through the reveal does nothing). `held`: the keys pressed under
/// it and not let go.
pub fn key_passes(
    held: &mut std::collections::HashSet<String>,
    waiting: bool,
    code: &str,
    down: bool,
    repeat: bool,
) -> bool {
    if waiting {
        if down {
            held.insert(code.to_string());
        } else {
            held.remove(code);
        }
        return false;
    }
    if held.contains(code) {
        if down && !repeat {
            held.remove(code);
            return true;
        }
        if !down {
            held.remove(code);
        }
        return false;
    }
    true
}

/// The calling thread below the game's priority, for work that may run
/// beside the frames (the importer's hash and helper: a process it starts
/// from this thread inherits it on Linux, where a thread's nice value is
/// its own; on macOS the thread is put in the background band, its disk
/// reads throttled too, which a process it starts does not inherit).
/// Whether it was lowered.
pub fn lower_this_thread() -> bool {
    LOWERED.with(|l| l.set(true));
    #[cfg(target_os = "macos")]
    {
        // SAFETY: plain integers; `0` is the calling thread.
        unsafe { libc::setpriority(libc::PRIO_DARWIN_THREAD, 0, libc::PRIO_DARWIN_BG) == 0 }
    }
    #[cfg(target_os = "linux")]
    {
        // SAFETY: plain integers; `gettid` names the calling thread.
        unsafe {
            let tid = libc::syscall(libc::SYS_gettid) as libc::id_t;
            let own = libc::getpriority(libc::PRIO_PROCESS, tid);
            libc::setpriority(libc::PRIO_PROCESS, tid, own.max(10)) == 0
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        false
    }
}

thread_local! {
    static LOWERED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A process started from a thread [`lower_this_thread`] lowered, put
/// below the game as well (`nice` 10, as song source plugins are); nothing
/// for any other thread's. Whether it was lowered.
pub fn lower_child(pid: u32) -> bool {
    if !LOWERED.with(std::cell::Cell::get) {
        return false;
    }
    #[cfg(unix)]
    {
        // SAFETY: plain integers naming a child of this process. Never
        // above the game's own (a game run under `nice` keeps its child
        // there: raising it back is refused).
        unsafe {
            let own = libc::getpriority(libc::PRIO_PROCESS, 0);
            libc::setpriority(libc::PRIO_PROCESS, pid as libc::id_t, own.max(10)) == 0
        }
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        false
    }
}

/// TESTS ONLY: the start's background steps held back on purpose, so that
/// tests (and a run by hand) see the window, the loader and the screens
/// while a step is slow, whatever this machine's speed. Nothing is held
/// unless a test says so ([`hold::hold`]) or `DDI_HOLD` does
/// (`DDI_HOLD=history:5000,fonts:2000`: each step held that many
/// milliseconds from the start; [`hold::from_env`]).
pub mod hold {
    use std::sync::{Condvar, Mutex};
    use std::time::{Duration, Instant};

    /// A step the start waits on in the background.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Step {
        /// The menus' fonts (`crate::fonts`'s thread, before it hands
        /// them over).
        Fonts,
        /// The play history (`crate::history`'s thread).
        History,
        /// Every image decoded (`crate::images`' threads).
        Images,
        /// The library's lists (`crate::library`'s thread).
        Library,
        /// The sound device's opening (on the window's thread, after its
        /// first frame: looked at, never waited for).
        Sound,
    }

    const STEPS: [Step; 5] = [
        Step::Fonts,
        Step::History,
        Step::Images,
        Step::Library,
        Step::Sound,
    ];

    /// Each step's hold: none, until released, or until a time.
    #[derive(Clone, Copy)]
    enum Held {
        No,
        UntilReleased,
        Until(Instant),
    }

    static HELD: Mutex<[Held; 5]> = Mutex::new([Held::No; 5]);
    static CHANGED: Condvar = Condvar::new();

    fn index(step: Step) -> usize {
        STEPS.iter().position(|s| *s == step).unwrap_or(0)
    }

    /// Holds `step` until [`release`] (`None`) or for `time`.
    pub fn hold(step: Step, time: Option<Duration>) {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        held[index(step)] = match time {
            None => Held::UntilReleased,
            Some(t) => Held::Until(Instant::now() + t),
        };
    }

    /// Lets `step` go on.
    pub fn release(step: Step) {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        held[index(step)] = Held::No;
        CHANGED.notify_all();
    }

    /// Whether `step` is held now.
    pub fn held(step: Step) -> bool {
        let held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        match held[index(step)] {
            Held::No => false,
            Held::UntilReleased => true,
            Held::Until(t) => Instant::now() < t,
        }
    }

    /// Waits while `step` is held (a background thread's: never the
    /// window's).
    pub fn wait(step: Step) {
        let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let left = match held[index(step)] {
                Held::No => return,
                Held::UntilReleased => Duration::from_millis(100),
                Held::Until(t) => match t.checked_duration_since(Instant::now()) {
                    Some(d) if !d.is_zero() => d,
                    _ => return,
                },
            };
            held = CHANGED
                .wait_timeout(held, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }

    /// `DDI_HOLD`'s holds (TESTS ONLY): `step:ms` pairs separated by
    /// commas, the steps `fonts`, `history`, `images`, `library` and
    /// `sound`.
    static WINDOW: Mutex<Option<Duration>> = Mutex::new(None);

    /// TESTS ONLY: how long the window's thread is held once, after the
    /// loader's first frame is presented (`DDI_HOLD=window:MS`), standing
    /// for a step that must run there: the loader is on screen and still
    /// meanwhile. Taken once.
    pub fn take_window() -> Option<Duration> {
        WINDOW.lock().unwrap_or_else(|e| e.into_inner()).take()
    }

    pub fn from_env() {
        let Ok(text) = std::env::var("DDI_HOLD") else {
            return;
        };
        for part in text.split(',') {
            let Some((name, ms)) = part.trim().split_once(':') else {
                continue;
            };
            let step = match name {
                "fonts" => Step::Fonts,
                "history" => Step::History,
                "images" => Step::Images,
                "library" => Step::Library,
                "sound" => Step::Sound,
                "window" => {
                    if let Ok(ms) = ms.parse::<u64>() {
                        eprintln!(
                            "DDI_HOLD: the window's thread held {ms} ms after the loader's first frame (TESTS ONLY)"
                        );
                        *WINDOW.lock().unwrap_or_else(|e| e.into_inner()) =
                            Some(Duration::from_millis(ms));
                    }
                    continue;
                }
                _ => continue,
            };
            if let Ok(ms) = ms.parse::<u64>() {
                eprintln!("DDI_HOLD: {name} held {ms} ms (TESTS ONLY)");
                hold(step, Some(Duration::from_millis(ms)));
            }
        }
    }
}

#[cfg(test)]
mod tests;
