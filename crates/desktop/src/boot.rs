//! The window's opening (round DS-A, `docs/plans/desktop.md`, "The app's
//! opening"): the window shows the theme's ground from its first pixel,
//! its first frame is the first screen with its entrances held
//! (`Ui::hold_entrances`: the start menu's title standing in place over
//! its rain, as the web's loader shows them), and the screen comes in
//! once what the next screens need is in, as the web's preload has it:
//! the menus' fonts in and drawn, every image the screen asked for, the
//! field preview's pipelines compiled, the library's list and the play
//! history, the window as it was left (fullscreen put back and its
//! transition over, macOS; in at once elsewhere and for a windowed start;
//! round DS-A, phase 3), the settings' skin readied on the preview
//! for the prompt and Settings (for at most [`SKIN_WAIT_MS`] from the
//! first frame shown, past it readied behind the menu, its time measured
//! and remembered all the same, as the web waits for its skin), and what
//! the first screens' first frames would stop for (round DS-A, phase 4:
//! the skin's drawing on the preview, a play's view made ahead with its
//! pipelines and the skin's materials, a step a frame on the window's
//! thread; for at most [`AHEAD_WAIT_MS`]). A bar shows only where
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
    /// The window as it was left: fullscreen put back and its transition
    /// over (measured only where a restore was wanted; a windowed start
    /// has nothing to wait for and leaves it as it was).
    pub window_ms: f64,
    /// The settings' skin readied to draw on the field preview: its
    /// materials' pipelines and its atlas, a frame drawn out of sight.
    pub drawn_ms: f64,
    /// A play's view made ahead for the first prompt, its pipelines and
    /// the skin's materials' made.
    pub play_view_ms: f64,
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
            window_ms: WINDOW_GUESS_MS,
            drawn_ms: 900.0,
            play_view_ms: 1000.0,
        }
    }
}

/// What the window's restore is guessed to take before one was measured
/// (ms): the system's Space switch to the window and its transition into
/// fullscreen, about a second each on a loaded machine (the maintainer's
/// runs, 2026-12-04).
pub const WINDOW_GUESS_MS: f64 = 1500.0;

/// The settings' skin is waited for at most this long from the first
/// frame shown (ms), whatever the last start took: past it the menu comes
/// in and the skin is readied behind it, as the web's preload does past
/// its own bound. Round DS-A, phase 4: the maintainer would rather wait
/// up to about 5 s under the loader than meet the screens readying after
/// it (it took 0.45 to 0.6 s on an idle machine and 1.6 to 1.9 s on the
/// maintainer's loaded one; phase 3's bound of 1 s, and skipping it where
/// the last start took longer, left it to the prompt).
pub const SKIN_WAIT_MS: f64 = 5000.0;

/// What is readied ahead once the skin is in (its drawing, a play's
/// view) is waited for at most this long from the first frame shown (ms):
/// the skin's bound and a second and a half for its steps (0.2 to 0.4 s
/// measured after the skin at load 20 to 27, a frame each step).
pub const AHEAD_WAIT_MS: f64 = SKIN_WAIT_MS + 1500.0;

/// Whether what the first screens' first frames would stop for is
/// readied ahead under the loader ([`AHEAD_WAIT_MS`]): always, but where
/// `DDI_LOADER_AHEAD=0` says not (TESTS ONLY: the first visits walked
/// without it, to compare, `tests/opening.rs`).
pub fn ahead() -> bool {
    std::env::var("DDI_LOADER_AHEAD").map_or(true, |v| v != "0")
}

/// The skin's time measured after the loader was gone (from the first
/// frame shown, ms), kept for the next start's decision.
pub fn remember_skin(ms: f64) {
    let mut e = Expected::load();
    e.skin_ms = ms.clamp(0.0, CAP_MS);
    e.save();
}

/// Where the last start's [`Expected`] is kept (desktop's storage).
const KEY: &str = "ddi.desktop.start.v1";

/// Where a part's weight is kept among an [`Expected`]'s.
type Place = fn(&mut Expected) -> &mut f64;

/// Each part of the wait by its id ([`Report::parts`]) and its weight's
/// place among those kept ([`Expected`]): the one list [`Expected::sane`]
/// and [`Loader::measured`] read, and [`Report::parts`] is held to.
const PARTS: [(&str, Place); 10] = [
    ("fonts", |e| &mut e.fonts_ms),
    ("images", |e| &mut e.image_ms),
    ("settle", |e| &mut e.settle_ms),
    ("pipelines", |e| &mut e.pipelines_ms),
    ("skin", |e| &mut e.skin_ms),
    ("drawn", |e| &mut e.drawn_ms),
    ("play view", |e| &mut e.play_view_ms),
    ("window", |e| &mut e.window_ms),
    ("history", |e| &mut e.history_ms),
    ("library", |e| &mut e.library_ms),
];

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
        let mut e = *self;
        PARTS.iter().all(|(_, kept)| {
            let v = *kept(&mut e);
            v.is_finite() && (0.0..=CAP_MS).contains(&v)
        })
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
    /// What is readied ahead once it is ([`Expected::drawn_ms`],
    /// [`Expected::play_view_ms`]).
    pub drawn: bool,
    pub play_view: bool,
    /// The play history read, and the library's list in (no bound: each
    /// waited for at most [`BEHIND_CAP_MS`]).
    pub history: bool,
    pub library: bool,
    /// The window as it was left (`crate::window_state::restore`):
    /// whether fullscreen is to be put back (`window_wanted`), and whether
    /// that is over, its transition too (in at once where it is not).
    pub window_wanted: bool,
    pub window: bool,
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
        self.fonts
            && self.decoded >= self.requested
            && self.settled
            && self.pipelines
            && self.skin
            && self.drawn
            && self.play_view
            && self.window
    }

    /// As the shared rule's parts (`ddi_ui::loader`), weighted by `e`:
    /// the skin waited for at most [`SKIN_WAIT_MS`] and what is readied
    /// after it at most [`AHEAD_WAIT_MS`]; the window's restore only where
    /// one is wanted.
    fn parts(&self, e: &Expected) -> [Part; 10] {
        use Bound::{Behind, For, Waited};
        let (skin_bound, ahead_bound) = if hold::is_unbounded() {
            (Waited, Waited)
        } else {
            (For(SKIN_WAIT_MS), For(AHEAD_WAIT_MS))
        };
        let skin = Part::one("skin", e.skin_ms, self.skin, skin_bound);
        let window = if self.window_wanted {
            Part::one("window", e.window_ms, self.window, Waited)
        } else {
            Part::one("window", 0.0, true, Waited)
        };
        [
            Part::one("fonts", e.fonts_ms, self.fonts, Waited),
            Part {
                id: "images",
                expected_ms: e.image_ms,
                asked: self.requested,
                done: self.decoded,
                bound: Waited,
                partial: 0.0,
            },
            Part::one("settle", e.settle_ms, self.settled, Waited),
            Part::one("pipelines", e.pipelines_ms, self.pipelines, Waited),
            skin,
            Part::one("drawn", e.drawn_ms, self.drawn, ahead_bound),
            Part::one("play view", e.play_view_ms, self.play_view, ahead_bound),
            window,
            Part::one("history", e.history_ms, self.history, Behind),
            Part::one("library", e.library_ms, self.library, Behind),
        ]
    }
}

/// The loader's rule (`ddi_ui::loader::Loader`, shared with the web's
/// opening, `crates/web/src/opening.rs`) over the desktop's parts ([`Report`]) and their remembered
/// times ([`Expected`]).
pub struct Loader {
    inner: ddi_ui::loader::Loader,
    expected: Expected,
    /// A restore was wanted (the window's time measured only then).
    window_wanted: bool,
    /// When the skin was in, ms after the first frame shown.
    skin_at: Option<f64>,
}

impl Loader {
    pub fn new(expected: Expected, reduced: bool) -> Loader {
        Loader {
            inner: ddi_ui::loader::Loader::new(reduced),
            expected,
            window_wanted: false,
            skin_at: None,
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

    /// When the first frame was shown (the clock [`Loader::step`] is
    /// given).
    pub fn presented_at(&self) -> Option<f64> {
        self.inner.presented_at()
    }

    /// Whether the skin's time was measured.
    pub fn skin_measured(&self) -> bool {
        self.skin_at.is_some()
    }

    /// The weights measured this start (where they were), for the next:
    /// the skin's from the first frame shown, as it came (whether waited
    /// for or not); the window's only where a restore was wanted.
    pub fn measured(&self) -> Expected {
        let mut e = self.expected;
        for (id, ms) in self.inner.measured() {
            if id == "skin" || (id == "window" && !self.window_wanted) {
                continue;
            }
            if let Some((_, kept)) = PARTS.iter().find(|(i, _)| *i == id) {
                *kept(&mut e) = ms;
            }
        }
        if let Some(ms) = self.skin_at {
            e.skin_ms = ms.min(CAP_MS);
        }
        e
    }

    /// The frame at `now` (ms on the clock [`Loader::presented`] is told
    /// by) after `report`.
    pub fn step(&mut self, now: f64, report: &Report) -> Frame {
        self.window_wanted |= report.window_wanted;
        if report.skin
            && self.skin_at.is_none()
            && let Some(p) = self.inner.presented_at()
        {
            self.skin_at = Some((now - p).max(0.0));
        }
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
        /// What is readied ahead under the loader (round DS-A, phase 4:
        /// the skin's drawing, the play's view made ahead), on the
        /// window's thread a step a frame: no step taken while held.
        Ahead,
        /// TESTS ONLY, never held by the start: a play's song read
        /// (`play::load`'s thread, before it reads anything), so that a
        /// test sees its prompt while the song is slow to read, as on a
        /// loaded machine, whatever this machine's speed.
        Song,
    }

    const STEPS: [Step; 7] = [
        Step::Fonts,
        Step::History,
        Step::Images,
        Step::Library,
        Step::Sound,
        Step::Ahead,
        Step::Song,
    ];

    /// Each step's hold: none, until released, or until a time.
    #[derive(Clone, Copy)]
    enum Held {
        No,
        UntilReleased,
        Until(Instant),
    }

    static HELD: Mutex<[Held; 7]> = Mutex::new([Held::No; 7]);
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

    static UNBOUNDED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// TESTS ONLY: the skin and what is readied after it waited for
    /// without their bounds (but the loader's cap), so that a test that
    /// meets the screens after the reveal finds them readied whatever this
    /// machine's speed (`tests/opening.rs`).
    pub fn unbounded(on: bool) {
        UNBOUNDED.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    pub(super) fn is_unbounded() -> bool {
        UNBOUNDED.load(std::sync::atomic::Ordering::Relaxed)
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
    /// commas, the steps `fonts`, `history`, `images`, `library`, `sound`,
    /// `ahead` and `song`.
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
                "ahead" => Step::Ahead,
                "song" => Step::Song,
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
