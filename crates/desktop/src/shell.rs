//! The window: winit's events as `UiEvent`s, the UI's requests answered,
//! frames drawn on demand (P13: `ControlFlow::Wait`, a redraw asked only
//! while `Ui::needs_redraw`; none while the window is occluded).
//!
//! Events map as the web's do: logical (CSS-like) positions, the scale
//! factor as the device pixel ratio, keys by their DOM names
//! ([`crate::keys`]), wheel notches as [`LINES_PER_NOTCH`] lines, touches
//! as touch pointers. Typing (P5) is ours (`TextMode::Own`): the IME is
//! allowed while a field is typed into, its caret area follows the caret
//! each time it moves, `Ime::Preedit` and `Ime::Commit` edit the field, and
//! a key's text is committed while no composition shows. Typing ends with
//! the window's focus or the screen's stop, never at `Ime::Disabled`.
//! While no field is typed into, the system's text input is at rest
//! (`window_os::quiet_text_input`: on macOS winit's view is a text input
//! client whatever it is told, and the system showed its own hints, the
//! input source's indicator, where a field's caret last was, over a play).
//! Gestures are not required: every request is answered at once.
//!
//! A play's frames run continuously, paced by [`crate::pacing`]: one
//! after another, each waiting for the display in the surface's acquire
//! (the default), or with `--pacing late` each started as late before its
//! refresh as its cost allows, the loop sleeping in `WaitUntil` until
//! then; `--pacing-report` alternates the two and prints what each did.

use std::sync::Arc;
use std::time::Instant;

use std::rc::Rc;

use ddi_ui::dev::{self, DevScreen, Shared};
use ddi_ui::dev_widgets::{FoldFn, SharedWidgets, WidgetScreen};
use ddi_ui::event::{
    DeltaMode, KeyEvent, LINES_PER_NOTCH, Modifiers, PointerEvent, PointerKind, PointerPhase,
    TextEvent, UiEvent, WheelEvent, WheelSource, buttons, wheel_pixels,
};
use ddi_ui::message::Message;
use ddi_ui::request::Cursor;
use ddi_ui::screens::select::{SelectCall, SharedFeed, ShellFn};
use ddi_ui::screens::{self as theme_screens, Env as ThemeEnv, sample};
use ddi_ui::{TextMode, Ui, UiRequest};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow};
use winit::window::{CursorIcon, Window, WindowId};

use crate::gpu::{self, Gpu};
use crate::pacing::{self, Next, Pacer};
use crate::preview::{Player, SharedPlayer};
use crate::{window_os, window_state};
use std::cell::RefCell;

thread_local! {
    /// The UI's clocks as the window sets them (`Shell::redraw`).
    static WALL_ORIGIN: RefCell<crate::clock::UiClock> = RefCell::default();
}

/// How long to wait before asking a surface whose window is not visible
/// yet for a frame again.
const OCCLUDED_RETRY: std::time::Duration = std::time::Duration::from_millis(50);

/// The same while the first frame is still being prepared under the
/// window's loader (`crate::boot`): its images and fonts looked for.
const PREPARE_RETRY: std::time::Duration = std::time::Duration::from_millis(16);
/// How long after it is made a window not reported shown is said to be.
const UNSHOWN_SAY: std::time::Duration = std::time::Duration::from_secs(2);
/// How often, at most, the system's text input is looked at to be put to
/// rest (`window_os::quiet_text_input`; at once as the window gets the
/// focus back).
const TEXT_REST_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// How long to wait before asking the surface for a frame again.
const RETRY: std::time::Duration = std::time::Duration::from_millis(250);

/// The mouse's pointer id; touches are numbered after it.
const MOUSE: u64 = 0;

/// How long a play's window may be hidden and the play go on: macOS
/// reports the window covered while it moves to or from its fullscreen
/// Space (most of a second of animation), which must not stop a play; a
/// window minimized, or another Space shown, for longer does.
const HIDDEN_GRACE: std::time::Duration = std::time::Duration::from_secs(2);

/// How often a room's stage is judged on while its window is hidden
/// (round P1b): it draws no frame then.
const UNSEEN_STEP: std::time::Duration = std::time::Duration::from_millis(100);

/// The window hidden during a play: since when, and whether the play
/// stops for it once the window shows again (no frame is drawn, so the
/// play is judged again only then).
#[derive(Default)]
struct Hidden {
    since: Option<Instant>,
}

impl Hidden {
    /// The window was hidden at `now` during a play (the first time
    /// counts until it shows again).
    fn hide(&mut self, now: Instant) {
        self.since.get_or_insert(now);
    }

    /// The window shows again at `now`: how long it was hidden during a
    /// play, and whether that stops the play (longer than
    /// [`HIDDEN_GRACE`]).
    fn show(&mut self, now: Instant) -> Option<(std::time::Duration, bool)> {
        let hidden = now.saturating_duration_since(self.since.take()?);
        Some((hidden, hidden > HIDDEN_GRACE))
    }
}

/// The game's id, as the packages name it (`tools/package/`): the Linux
/// desktop entry's and its icon's.
#[cfg(target_os = "linux")]
const APP_ID: &str = "dev.sugoijan.ditoditoinfinito";

/// The generated desktop icon at `side` pixels, for
/// the window's (macOS shows the app's own).
#[cfg(any(target_os = "windows", target_os = "linux"))]
fn window_icon(side: u32) -> Option<winit::window::Icon> {
    let svg = include_str!(concat!(env!("OUT_DIR"), "/icon.svg"));
    let rgba = ddi_noteskin::raster::rasterize_with_embedded_images(svg, side, side).ok()?;
    winit::window::Icon::from_rgba(rgba, side, side).ok()
}

/// Development binaries launched without an app bundle still have their own Dock icon.
#[cfg(all(target_os = "macos", ddi_icon_dev))]
fn dev_dock_icon() {
    use objc2::{AnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let data = NSData::with_bytes(include_bytes!(concat!(env!("OUT_DIR"), "/icon.png")));
    if let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) {
        // SAFETY: the window was created on the main thread; NSApplication retains the image.
        unsafe { NSApplication::sharedApplication(main).setApplicationIconImage(Some(&image)) };
    }
}

/// A texture drawn into instead of a window ([`Shell::offscreen`]): the
/// plain view the UI and skins draw through, the sRGB one the play's
/// scene does.
struct Offscreen {
    gpu: Box<Gpu>,
    texture: wgpu::Texture,
    plain: wgpu::TextureView,
    srgb: wgpu::TextureView,
    formats: crate::play::view::Formats,
}

struct Surface {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    gpu: Box<Gpu>,
    /// What the play draws through (D6): the sRGB view the surface was
    /// configured with, and the plain one.
    formats: crate::play::view::Formats,
    /// Present modes the surface has (play prefers Mailbox).
    modes: Vec<wgpu::PresentMode>,
    /// The display's refreshes as the OS tells them (macOS), for the
    /// pacing; running while a play does.
    link: Option<crate::display_link::DisplayLink>,
}

/// What the shell draws into: a window's surface, or a texture with no
/// window ([`Shell::offscreen`]: the README's video).
enum Target {
    Window(Surface),
    Offscreen(Offscreen),
}

impl Target {
    fn gpu(&self) -> &Gpu {
        match self {
            Target::Window(s) => &s.gpu,
            Target::Offscreen(o) => &o.gpu,
        }
    }

    fn gpu_mut(&mut self) -> &mut Gpu {
        match self {
            Target::Window(s) => &mut s.gpu,
            Target::Offscreen(o) => &mut o.gpu,
        }
    }

    fn formats(&self) -> crate::play::view::Formats {
        match self {
            Target::Window(s) => s.formats,
            Target::Offscreen(o) => o.formats,
        }
    }

    /// The device a play draws with.
    fn device(&self) -> crate::play::host::Device<'_> {
        let gpu = self.gpu();
        crate::play::host::Device {
            device: &gpu.device,
            queue: &gpu.queue,
            formats: self.formats(),
        }
    }

    /// The window's surface, when there is a window.
    fn window(&self) -> Option<&Surface> {
        match self {
            Target::Window(s) => Some(s),
            Target::Offscreen(_) => None,
        }
    }

    fn window_mut(&mut self) -> Option<&mut Surface> {
        match self {
            Target::Window(s) => Some(s),
            Target::Offscreen(_) => None,
        }
    }
}

/// What the shell does last as it quits ([`Shell::on_exit`]).
pub type OnExit = Box<dyn FnOnce(&Shell)>;

pub struct Shell {
    pub ui: Ui,
    pub dev: Shared,
    target: Option<Target>,
    scale: f64,
    cursor: [f32; 2],
    buttons: u32,
    modifiers: Modifiers,
    /// A preedit is shown; a field is typed into.
    preedit: bool,
    typing: bool,
    /// When the system's text input was last looked at to be put to rest
    /// ([`window_os::quiet_text_input`]), and whether its rest was said
    /// since a field was last typed into (round R4: once a stretch, should
    /// the system report it current again after each rest).
    text_rested: Option<Instant>,
    text_rest_said: bool,
    occluded: bool,
    /// The window hidden during a play ([`HIDDEN_GRACE`]).
    hidden: Hidden,
    /// A redraw was asked for and has not come: not asked again (a window
    /// that cannot draw, a locked screen, must not spin the loop).
    pending: bool,
    /// The surface gave no frame: when to try again.
    retry_at: Option<Instant>,
    start: Instant,
    last: Option<Instant>,
    /// Frames stopped (idle) since, [`crate::clock`]'s seconds: the UI's
    /// clock is told how long when a screen's deadline comes
    /// ([`Ui::idle_wake`]).
    idle_since: Option<f64>,
    pub frames: u64,
    /// Redraws asked for, and skipped while occluded.
    pub asked: u64,
    pub occluded_skips: u64,
    surface_failures: u32,
    pub sounds: u32,
    pub files: usize,
    /// Quit after this many seconds (a run under a watchdog).
    pub quit_after: Option<f64>,
    pub error: Option<String>,
    quitting: bool,
    quit_ready: bool,
    /// A close request left a stage's play: asked about once its results
    /// are up ([`Shell::ask_after_play`]).
    close_after_play: bool,
    /// Chart ratings made in the background (`crate::ratings`).
    ratings: crate::ratings::Ratings,
    /// The curves the player's level is made of, for the experimental
    /// remarks (`crate::expected`).
    level_curves: crate::expected::LevelCurves,
    /// What the shell does last as it quits, before the process ends with
    /// the window still open (`Shell::exit`): the lines printed at exit.
    pub on_exit: Option<OnExit>,
    /// The theme's screens, when asked for (`--screen select`).
    pub theme: Option<(ThemeEnv, Rc<ddi_theme::Infinito>)>,
    /// Decoded images wait for a frame to show them.
    loaded: bool,
    /// Sound: song select's previews, the developer screen's tone
    /// (`crate::preview`).
    pub sound: SharedPlayer,
    /// Input (`crate::keyboard`, `crate::pads`): the keyboard's source,
    /// the OS's key stamps waiting for winit's events, the controllers,
    /// the bindings menus read, the options screen's state.
    pub input: crate::input::Input,
    /// The library on disk, when song select runs on it.
    pub songs: Option<Rc<crate::songs::Songs>>,
    /// A play: its prompt, the play itself, its results
    /// (`crate::play::host`).
    pub play: crate::play::host::Host,
    /// The mouse pointer is hidden (a key or a pad was pressed since it
    /// last moved).
    pointer_hidden: bool,
    custom_cursor_hidden: bool,
    /// Play mode is on ([`Shell::sync_play_mode`]).
    play_on: bool,
    /// The device was lost (its callback's flag).
    lost: Arc<std::sync::atomic::AtomicBool>,
    /// Devices lost and made again.
    pub devices_lost: u32,
    /// Lose the device this long after the start (`--lose-device-after`).
    pub lose_device_after: Option<f64>,
    /// When a play's frames start.
    pub pacer: Pacer,
    /// `--pacing` and `--in-flight`, over the defaults
    /// (`pacing::default_for`: late with two in flight on a display link).
    pub pacing_flag: Option<pacing::Mode>,
    pub in_flight_flag: Option<u32>,
    /// `--pacing-report`: what a play's frames did under each pacing.
    pub pacing_report: Option<pacing::Report>,
    /// The window opens as it was left and is remembered as it changes
    /// (`crate::window_state`): set by the app's run where
    /// `window_state::remembers`, never by a test or an offscreen shell.
    pub window_memory: bool,
    /// What is learned of the window and when it is written.
    window_writes: Option<window_state::Writes>,
    /// A window left fullscreen being put back into it, and on which
    /// display (`window_state::restore`).
    restore: Option<window_state::restore::Restore>,
    restore_on: Option<winit::monitor::MonitorHandle>,
    /// The window has the keyboard's focus (winit's `Focused`).
    has_focus: bool,
    /// The restore's signals last logged (`DDI_WINDOW_LOG`).
    restore_logged: Option<window_state::restore::Signals>,
    /// The start's timeline saw everything in (`crate::start_log`).
    start_settled: bool,
    /// Offscreen, each frame is drawn again once the images it asked for
    /// are in (the README's video; on by default); off, as a window's
    /// frame is drawn (the start's measurements).
    pub offscreen_waits: bool,
    /// The window's loader (`crate::boot`): the player's window run's
    /// alone, from its first frame until its screens are in.
    loader: Option<crate::boot::Loader>,
    /// Where the first frame is prepared while the window is not shown
    /// yet (its pipelines, images and text readied without a surface
    /// frame).
    prepared: Option<wgpu::Texture>,
    /// winit said the window shows (`Occluded(false)`).
    said_shown: bool,
    /// Keys pressed under the loader and still held: their repeats and
    /// their release never reach the screens (round DS-A: a key held
    /// through the reveal does nothing; it is pressed again to count).
    under_loader: std::collections::HashSet<String>,
    /// When the window was made, until it is reported shown (or said
    /// not to be, once: the timeline's line with its state).
    unshown_since: Option<Instant>,
    /// The loader's preloading started (`step_loader`).
    preloading: bool,
    /// A play's view made ahead under the loader, or nothing to make
    /// (`play::host::Host::ready_ahead`).
    play_ahead: bool,
    /// Whether the screens came in with everything in (`None`: not yet).
    revealed_all_in: Option<bool>,
    /// The window as it was left, for the loader (round DS-A, phase 3):
    /// in, fullscreen being put back, or its transition under way.
    arrival: Arrived,
    /// The restore's last act was that it took.
    restore_took: bool,
    /// Fullscreen was to be put back at the start.
    restore_wanted: bool,
    /// The window's inner size as it was made (pixels).
    made_size: [u32; 2],
    /// The window's state is saved as it changes (`window_memory`'s
    /// runs, but for `DDI_WINDOW_RESTORE=1`'s, TESTING ONLY).
    pub window_saves: bool,
    /// TESTS ONLY: the window's restore as the loader sees it (`Some`:
    /// wanted, and whether it is in), for an offscreen shell.
    window_for_tests: Option<bool>,
    /// The skin readied behind the menu: its time measured once in, from
    /// the first frame shown (ms on the loader's clock).
    skin_watch: Option<f64>,
    /// When the songs plugins keep are asked for (ms on the loader's
    /// clock): a while after the reveal, with no play on (round DS-A,
    /// phase 3).
    kept_at: Option<f64>,
    /// The gaps between frames presented, for the start's timeline.
    gaps: crate::start_log::Gaps,
}

/// The window as it was left, as the loader waits for it (round DS-A,
/// phase 3, `crate::boot`).
#[derive(Debug)]
enum Arrived {
    /// Nothing to wait for: windowed, put back, or not remembered.
    In,
    /// Fullscreen being put back (`Shell::restore`).
    Restoring,
    /// The restore over, the window's own transition under way.
    Settling(window_state::restore::Arrival),
}

/// How long after the reveal the songs plugins keep wait to be asked for
/// (ms): their processes after the menu's first seconds, not on its first
/// frames.
const KEPT_AFTER_MS: f64 = 3000.0;

impl Shell {
    pub fn new() -> Shell {
        Shell::with_screen(false)
    }

    /// The developer screen; with `widgets`, the widget screen over it.
    pub fn with_screen(widgets: bool) -> Shell {
        Shell::named(if widgets { "widgets" } else { "" })
    }

    /// The screen `name`: the developer screen (`""`), the widget screen
    /// over it (`widgets`), or the theme's song select, results or
    /// options on sample data (`select`, `results`, `options`).
    pub fn named(name: &str) -> Shell {
        Shell::named_at(name, None)
    }

    /// [`Shell::named`], with the master volume `volume` instead of the
    /// settings' (`--volume`).
    pub fn named_at(name: &str, volume: Option<f32>) -> Shell {
        Shell::named_with(name, volume, None, true)
    }

    /// [`Shell::named_at`]; with `songs`, song select and options are on
    /// the library on disk (`crate::songs`), not on sample data. Without
    /// `quit`, the library's start menu offers no Quit, as the web's (the
    /// README's video shows the game's menu, not the window's way out).
    pub fn named_with(
        name: &str,
        volume: Option<f32>,
        songs: Option<Rc<crate::songs::Songs>>,
        quit: bool,
    ) -> Shell {
        let volume = volume.unwrap_or_else(|| ddi_ui::state::settings::Settings::load().volume);
        let sound: SharedPlayer = Rc::new(RefCell::new(match songs {
            // Previews of the library's songs too.
            Some(_) => Player::with(
                // Its device opened on a thread (round DS-A): the window
                // never waits for it; the menus are silent until it is in.
                crate::start_log::span("sound device's thread started", || {
                    crate::audio::Audio::deferred(volume)
                }),
                crate::library::preview_song,
            ),
            None => Player::new(volume),
        }));
        let dev = Shared::default();
        let fold: FoldFn = Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&crate::Nfkd, s));
        let mut theme = None;
        let mut input = crate::input::Input::default();
        let mut play = crate::play::host::Host::new(
            songs.as_ref().map(|s| s.play.clone()).unwrap_or_default(),
            songs.as_ref().and_then(|s| s.plays.clone()),
        );
        // A song's chart read for its prompt: its stale plays first.
        if let Some(songs) = &songs {
            let songs = songs.clone();
            play.chart_loaded = Some(Rc::new(move |id, song| songs.chart_loaded(id, song)));
        }
        let ui = if let Some(songs) = songs.as_ref().filter(|_| LIBRARY_SCREENS.contains(&name)) {
            let (ui, env, look) = crate::start_log::span("screens built", || {
                library_ui_with(name, fold, sound.clone(), songs, quit)
            });
            // Calibration's menu, opened again when a test leaves.
            {
                let (songs, sound) = (songs.clone(), sound.clone());
                play.menu = Some(Rc::new(move |env: &ThemeEnv, ui: &mut Ui| {
                    ui.push(crate::calibrate::menu(env, &songs, Some(sound.clone())));
                }));
            }
            // Where a sound check goes on to, as the start menu does.
            {
                let (songs, sound) = (songs.clone(), sound.clone());
                play.onward = Some(Rc::new(move |env: &ThemeEnv, ui: &mut Ui, next| {
                    use ddi_ui::state::sound_check::Next;
                    let sound = Some(sound.clone());
                    match next {
                        Next::Songs => ui.push(crate::songs::screen(env, &songs, sound)),
                        Next::Multiplayer => {
                            ui.push(crate::room::home(env, Some(songs.clone()), sound));
                        }
                    }
                }));
            }
            // Settings over the results, as song select opens them.
            play.settings = Some(crate::songs::open_fn(songs, Some(sound.clone())));
            theme = Some((env, look));
            ui
        } else if matches!(
            name,
            "start"
                | "select"
                | "results"
                | "options"
                | "credits"
                | "calibration"
                | "multiplayer"
                | "room"
                | "experimental"
        ) {
            let (mut ui, env, look) = theme_ui_with(
                if name == "options" { "select" } else { name },
                fold,
                Some(sound.clone()),
                quit,
            );
            if name == "options" {
                let (screen, shared) = crate::options::screen(&env, Some(sound.clone()), None);
                ui.push(screen);
                input.options = Some(shared);
            }
            theme = Some((env, look));
            ui
        } else {
            let shared = SharedWidgets::default();
            let mut ui = Ui::new(dev::DESIGN, TextMode::Own, false);
            let settings = ddi_ui::state::settings::Settings::load();
            ui.set_controls(settings.controls, settings.controller_styles);
            ui.push(DevScreen::with_widgets(
                dev.clone(),
                shared.clone(),
                fold.clone(),
            ));
            if name == "widgets" {
                ui.push(WidgetScreen::new(shared, fold));
            }
            ui
        };
        // The loader follows reduced motion as the screens do.
        let reduced = theme.as_ref().is_some_and(|(env, _)| env.reduced());
        Shell {
            ui,
            dev,
            target: None,
            scale: 1.0,
            cursor: [0.0; 2],
            buttons: 0,
            modifiers: Modifiers::default(),
            preedit: false,
            typing: false,
            text_rested: None,
            text_rest_said: false,
            occluded: false,
            hidden: Hidden::default(),
            pending: false,
            retry_at: None,
            start: Instant::now(),
            last: None,
            idle_since: None,
            frames: 0,
            asked: 0,
            occluded_skips: 0,
            surface_failures: 0,
            sounds: 0,
            files: 0,
            quit_after: None,
            error: None,
            quitting: false,
            quit_ready: false,
            close_after_play: false,
            ratings: Default::default(),
            level_curves: Default::default(),
            on_exit: None,
            theme,
            loaded: false,
            play,
            play_on: false,
            lost: Arc::default(),
            devices_lost: 0,
            lose_device_after: None,
            pacer: Pacer::default(),
            pacing_flag: None,
            in_flight_flag: None,
            pacing_report: None,
            window_memory: false,
            window_writes: None,
            restore: None,
            restore_on: None,
            has_focus: false,
            restore_logged: None,
            start_settled: false,
            offscreen_waits: true,
            loader: crate::boot::window_run()
                .then(|| crate::boot::Loader::new(crate::boot::Expected::load(), reduced)),
            prepared: None,
            said_shown: false,
            under_loader: Default::default(),
            unshown_since: None,
            preloading: false,
            play_ahead: false,
            revealed_all_in: None,
            arrival: Arrived::In,
            restore_took: false,
            restore_wanted: false,
            made_size: [0, 0],
            window_saves: false,
            window_for_tests: None,
            skin_watch: None,
            kept_at: None,
            gaps: Default::default(),
            sound,
            input,
            songs,
            pointer_hidden: false,
            custom_cursor_hidden: false,
        }
    }

    /// The window's surface, when the shell draws into a window.
    fn window(&self) -> Option<&Surface> {
        self.target.as_ref().and_then(Target::window)
    }

    fn window_mut(&mut self) -> Option<&mut Surface> {
        self.target.as_mut().and_then(Target::window_mut)
    }

    /// The device the UI draws with: the window's, or the offscreen one.
    fn gpu_mut(&mut self) -> Option<&mut Gpu> {
        self.target.as_mut().map(Target::gpu_mut)
    }

    /// The host clock (`crate::clock`) in milliseconds: keys and pads are
    /// stamped on it.
    fn now_ms(&self) -> f64 {
        crate::clock::now().0 * 1000.0
    }

    fn open(&mut self, event_loop: &ActiveEventLoop) -> Result<(), String> {
        // The window as it was left (`crate::window_state`), checked
        // against the displays there now; a run that does not remember
        // it opens as before.
        let monitors: Vec<_> = event_loop.available_monitors().collect();
        let displays: Vec<_> = monitors.iter().map(display_of).collect();
        let primary = event_loop
            .primary_monitor()
            .and_then(|p| monitors.iter().position(|m| *m == p));
        if !self.window_memory {
            crate::start_log::mark(
                "the window as it was left: not read (a timed run; DDI_WINDOW_RESTORE=1 reads it, TESTING ONLY)",
            );
        }
        let read = self
            .window_memory
            .then(|| {
                let text = ddi_platform::storage::get(
                    ddi_platform::storage::Area::Local,
                    window_state::KEY,
                );
                window_state::read(text.as_deref())
            })
            .flatten();
        let placement = window_state::place_read(
            read.as_ref(),
            &displays,
            primary,
            window_state::Coordinates::here(),
        );
        if self.window_memory {
            for reason in [Some(placement.reason), placement.fullscreen_reason]
                .into_iter()
                .flatten()
            {
                if let Some(line) = reason.line() {
                    ddi_log::info!(target: "ddi::window", why = line, "the window opens on the main display");
                }
            }
            let made = window_state::Saved::made(&placement, &displays);
            let mut writes =
                window_state::Writes::new(read.clone().and_then(Result::ok), made.clone());
            if made.fullscreen {
                // Kept as wanted until it takes or the player chooses
                // otherwise: a restore refused is tried again next time.
                writes.want_fullscreen(made.fullscreen_on.clone());
                self.restore = Some(window_state::restore::Restore::new(crate::clock::now().0));
                self.arrival = Arrived::Restoring;
                self.restore_wanted = true;
                self.restore_on = placement
                    .fullscreen
                    .flatten()
                    .and_then(|i| monitors.get(i).cloned());
            }
            crate::start_log::mark(&format!(
                "the window as it was left: {}{}",
                if made.fullscreen {
                    if cfg!(target_os = "macos") {
                        "fullscreen, put back (the loader waits for it)"
                    } else {
                        "fullscreen, made so from the start"
                    }
                } else if placement.maximized {
                    "maximized, in at once"
                } else {
                    "windowed, in at once"
                },
                if self.window_saves {
                    ""
                } else {
                    " (TESTING ONLY, DDI_WINDOW_RESTORE=1: read for this run, nothing saved)"
                }
            ));
            self.window_writes = Some(writes);
            window_log(|| {
                let shown: Vec<String> = displays
                    .iter()
                    .enumerate()
                    .map(|(i, d)| {
                        format!(
                            "{i}{}: {:?} at {:?} {:?} ×{}",
                            if Some(i) == primary { " (primary)" } else { "" },
                            d.name.as_deref().unwrap_or("?"),
                            d.position,
                            d.size,
                            d.scale
                        )
                    })
                    .collect();
                format!(
                    "displays [{}]; saved {}; made {:?} at {:?} ({:?}), maximized {}, fullscreen {:?} ({:?})",
                    shown.join("; "),
                    match &read {
                        None => "nothing".to_string(),
                        Some(Ok(s)) => format!("{s:?}"),
                        Some(Err(e)) => format!("unreadable ({e})"),
                    },
                    placement.size,
                    placement.at,
                    placement.reason,
                    placement.maximized,
                    placement.fullscreen,
                    placement.fullscreen_reason,
                )
            });
        }
        let fullscreen = placement.fullscreen.map(|on| {
            winit::window::Fullscreen::Borderless(on.and_then(|i| monitors.get(i).cloned()))
        });
        let size = if self.window_memory {
            placement.size
        } else {
            window_state::DEFAULT_SIZE
        };
        let mut attributes = Window::default_attributes()
            .with_title(ddi_l10n::msg::common::game_name().as_str())
            .with_inner_size(LogicalSize::new(size[0], size[1]));
        if self.window_memory {
            match placement.at {
                Some(window_state::At::Logical([x, y])) => {
                    attributes = attributes.with_position(LogicalPosition::new(x, y));
                }
                Some(window_state::At::Physical([x, y])) => {
                    attributes = attributes.with_position(winit::dpi::PhysicalPosition::new(x, y));
                }
                None => {}
            }
            attributes = attributes.with_maximized(placement.maximized);
            // macOS goes back to the frame a window had when it went
            // fullscreen, and winit makes a window fullscreen from the start
            // at its display's frame: so there the window is made at its
            // own frame and asked for fullscreen once it has settled
            // (`window_state::restore`: a request made during a Space
            // switch is refused). Elsewhere winit keeps the frame it was
            // made with for leaving fullscreen, and the restore finds it
            // fullscreen at once.
            if !cfg!(target_os = "macos") {
                attributes = attributes.with_fullscreen(fullscreen.clone());
            }
        }
        if crate::start_log::unfocused() {
            attributes = attributes.with_active(false);
        }
        // macOS: made hidden, its ground and its opening set, then shown
        // (`window_os::ground`: an animation chosen once it is ordered
        // front is too late).
        // TESTING ONLY, `DDI_WINDOW_PLAIN=1`: made visible as before
        // phase 2, its ground set at once after.
        let plain = std::env::var_os("DDI_WINDOW_PLAIN").is_some();
        let show_after = cfg!(target_os = "macos") && self.theme.is_some() && !plain;
        if show_after {
            attributes = attributes.with_visible(false);
        }
        #[cfg(target_os = "windows")]
        let attributes = {
            use winit::platform::windows::WindowAttributesExtWindows;
            // The title bar's small icon and the taskbar's big one, which
            // Windows scales to the display's (16 to 32 and 32 to 64
            // pixels).
            attributes
                .with_window_icon(window_icon(32))
                .with_taskbar_icon(window_icon(64))
        };
        #[cfg(target_os = "linux")]
        let attributes = {
            use winit::platform::wayland::WindowAttributesExtWayland;
            // X11's icon (Wayland's desktop takes the entry's, found by
            // the app id), and the app id and X11 class the desktop entry
            // is matched by.
            attributes
                .with_window_icon(window_icon(64))
                .with_name(APP_ID, APP_ID)
        };
        let window = crate::start_log::span("window made", || event_loop.create_window(attributes))
            .map_err(|e| e.to_string())?;
        window_log(|| {
            format!(
                "created: inner {:?}, outer {:?}, scale {}, visible {:?}, focused {}, {}",
                window.inner_size(),
                window.outer_position().ok(),
                window.scale_factor(),
                window.is_visible(),
                window.has_focus(),
                window_said(&window)
            )
        });
        self.made_size = window.inner_size().into();
        // The theme's ground from the window's first pixel (`crate::boot`).
        if let Some((_, look)) = &self.theme {
            use ddi_ui::look::Look;
            if let Some(c) = look.color("Ground") {
                // Its opening chosen only before it is ordered front.
                let animate = !show_after || std::env::var_os("DDI_WINDOW_ZOOM").is_some();
                window_os::ground(&window, [c[0], c[1], c[2]], animate);
            }
        }
        // Fullscreen put back: asked for before the window is first
        // ordered front, so that it opens straight into its fullscreen
        // Space (one transition) rather than on a desktop Space and then
        // into fullscreen (round DS-A, phase 3). Its frame is the saved
        // one, which leaving fullscreen goes back to; a refusal is seen by
        // the window's own state and asked again (`window_state::restore`).
        // TESTING ONLY, `DDI_WINDOW_EARLY=0`: asked once the window has
        // settled, as round WN2 did.
        if show_after
            && window_state::restore::early_request()
            && let Some(r) = &mut self.restore
        {
            let how = window_os::enter_fullscreen(&window, self.restore_on.clone());
            r.asked_early(crate::clock::now().0);
            window_log(|| format!("asked for fullscreen before it is shown ({how:?})"));
            crate::start_log::mark(&format!(
                "the window's restore: fullscreen asked for before the window is shown ({how:?}): {}",
                window_os::state(&window)
            ));
        }
        if show_after {
            window.set_visible(true);
        }
        if crate::start_log::early() {
            crate::start_log::mark(&format!(
                "the window's state once made{}: {}",
                if show_after { " and ordered front" } else { "" },
                window_os::state(&window)
            ));
        }
        self.unshown_since = Some(Instant::now());
        #[cfg(all(target_os = "macos", ddi_icon_dev))]
        dev_dock_icon();
        let window = Arc::new(window);
        screen_height(&window);
        self.with_gpu(window)
    }

    /// The window's surface and the device it draws with: made at the
    /// start, and again after the device was lost.
    fn with_gpu(&mut self, window: Arc<Window>) -> Result<(), String> {
        // The old surface goes before a new one is made on the window.
        self.target = None;
        use crate::start_log::span;
        let instance = span("GPU instance made", gpu::instance);
        let surface = span("surface made", || instance.create_surface(window.clone()))
            .map_err(|e| e.to_string())?;
        let adapter = span("GPU adapter found", || {
            gpu::adapter(&instance, Some(&surface))
        })
        .ok_or("no GPU adapter")?;
        let (device, queue) = span("GPU device made", || gpu::device(&adapter))?;
        let caps = surface.get_capabilities(&adapter);
        let format = gpu::plain_format(&caps.formats).ok_or("no surface format")?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("surface configuration unsupported")?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::Opaque) {
            config.alpha_mode = wgpu::CompositeAlphaMode::Opaque;
        }
        // The play draws in linear light through an sRGB view of the
        // plain surface (D6); a surface that cannot have one draws it
        // through the plain view.
        // Vulkan drivers without mutable swapchain formats cannot: the
        // play then draws into the plain surface itself (its colors
        // encoded by its pipelines, skins blending as the scene does).
        let srgb = format.add_srgb_suffix();
        let srgb_view = srgb != format
            && adapter
                .get_downlevel_capabilities()
                .flags
                .contains(wgpu::DownlevelFlags::SURFACE_VIEW_FORMATS);
        if srgb_view {
            config.view_formats = vec![srgb];
        }
        span("surface configured", || surface.configure(&device, &config));
        self.watch_device(&device);
        self.scale = window.scale_factor();
        self.play.display = display_fingerprint(&window);
        self.play.refresh_hint = refresh_rate(&window);
        self.pacer.set_refresh_hint(self.play.refresh_hint);
        crate::diagnostics::set_refresh(self.play.refresh_hint);
        self.play.graphics = format!("{:?}", adapter.get_info().backend);
        crate::online::set_gpu(adapter.get_info().backend);
        crate::diagnostics::set_graphics(adapter.get_info().backend);
        {
            // The log's line of the graphics (a device's model, never a
            // person's).
            let info = adapter.get_info();
            ddi_log::info!(
                target: "ddi::gpu",
                backend = ?info.backend,
                adapter = %info.name,
                kind = ?info.device_type,
                driver = %info.driver_info,
                "graphics adapter"
            );
        }
        let link = span("display link made", || {
            crate::display_link::DisplayLink::new(&window, self.play.refresh_hint)
        });
        if let Some(l) = &link {
            l.run(self.play_on);
        }
        let (mode, in_flight) = pacing::default_for(link.is_some());
        self.pacer.set_mode(self.pacing_flag.unwrap_or(mode));
        self.pacer
            .set_in_flight(self.in_flight_flag.unwrap_or(in_flight));
        ddi_log::info!(
            target: "ddi::play",
            pacing = self.pacer.mode().name(),
            in_flight = self.pacer.in_flight(),
            display_link = link.is_some(),
            "frames paced"
        );
        // `--pacing-report` with `--pacing` or `--in-flight`: that column
        // alone (a play as it runs by default, its fallback included).
        if let Some(r) = &mut self.pacing_report
            && (self.pacing_flag.is_some() || self.in_flight_flag.is_some())
        {
            r.columns = vec![pacing::Column::new(
                self.pacer.mode(),
                self.pacer.in_flight(),
            )];
        }
        let mut gpu = span("painter made, its fonts taken", || {
            Gpu::new(device, queue, format)
        });
        // Options' field preview's renderer not made under the loader
        // (`Field::hold`).
        if self
            .loader
            .as_ref()
            .is_some_and(crate::boot::Loader::waiting)
        {
            gpu.field.hold();
        }
        self.target = Some(Target::Window(Surface {
            link,
            window,
            surface,
            config,
            gpu,
            formats: crate::play::view::Formats::of(format, srgb_view),
            modes: caps.present_modes,
        }));
        self.resized();
        Ok(())
    }

    /// A device error is logged, not a panic (wgpu's default); a lost
    /// device is found in the next turn of the loop
    /// ([`Shell::recover_device`]).
    fn watch_device(&self, device: &wgpu::Device) {
        device.on_uncaptured_error(Arc::new(|error: wgpu::Error| {
            use std::sync::atomic::{AtomicU32, Ordering};
            static LOGGED: AtomicU32 = AtomicU32::new(0);
            if LOGGED.fetch_add(1, Ordering::Relaxed) < 20 {
                ddi_log::error!(target: "ddi::gpu", error = %error, "wgpu");
            }
        }));
        let lost = self.lost.clone();
        let wake = self.play.wake.clone();
        device.set_device_lost_callback(move |reason, message| {
            if reason != wgpu::DeviceLostReason::Destroyed || !message.is_empty() {
                ddi_log::error!(target: "ddi::gpu", reason = ?reason, message = %message, "the GPU device was lost");
            }
            lost.store(true, std::sync::atomic::Ordering::SeqCst);
            if let Some(w) = &wake {
                w();
            }
        });
    }

    /// The device was lost: a new one, and everything made on the old
    /// one made again (the UI's textures reload from their sources; a
    /// play stops as interrupted, its prompt readies the song's drawing
    /// again; results stay), as the web recovers.
    fn recover_device(&mut self) {
        // The callback runs from a poll of the device.
        if let Some(s) = self.window() {
            let _ = s.gpu.device.poll(wgpu::PollType::Poll);
        }
        if !self.lost.swap(false, std::sync::atomic::Ordering::SeqCst) {
            return;
        }
        let Some(window) = self.window().map(|s| s.window.clone()) else {
            return;
        };
        self.devices_lost += 1;
        self.play.device_lost();
        let field = self.window().map(|s| s.gpu.field.for_new_device());
        if let Err(e) = self.with_gpu(window) {
            ddi_log::error!(target: "ddi::gpu", error = %e, "no new GPU device");
            self.error = Some(e);
            return;
        }
        if let (Some(s), Some(field)) = (self.window_mut(), field) {
            s.gpu.field = field;
            s.gpu.editor = crate::editor_field::EditorFieldHost::for_new_device();
        }
        self.ui.broadcast(Message::new("DeviceRecovered"));
        self.pending = false;
        self.ask();
    }

    /// Loses the device on purpose (`--lose-device-after`: a test of the
    /// recovery).
    pub fn lose_device(&self) {
        if let Some(s) = self.window() {
            s.gpu.device.destroy();
        }
    }

    fn resized(&mut self) {
        self.occluded = false;
        self.shown();
        let Some(s) = self.window_mut() else {
            return;
        };
        screen_height(&s.window);
        let size = s.window.inner_size();
        s.config.width = size.width.max(1);
        s.config.height = size.height.max(1);
        s.surface.configure(&s.gpu.device, &s.config);
        // Another size, or fullscreen entered or left: late pacing tries
        // again where it had fallen back (`crate::pacing`).
        let surface = (s.config.width, s.config.height);
        // The window's own state (`window_os`: winit's can say
        // fullscreen of a window a refused request left windowed).
        let fullscreen = window_os::is_fullscreen(&s.window);
        window_log(|| format!("resized: inner {size:?}, {}", window_said(&s.window)));
        self.pacer.set_surface(surface, fullscreen);
        self.note_window();
        let logical = size.to_logical::<f32>(self.scale);
        // The theme's design for this size (compact for a small window).
        if let Some((_, look)) = &self.theme {
            let design = theme_screens::design_for(&**look, [logical.width, logical.height]);
            self.ui.set_design(design);
        }
        self.send(UiEvent::Resize {
            size: [logical.width.max(1.0), logical.height.max(1.0)],
            ratio: self.scale as f32,
        });
    }

    /// What the window is now, learned for [`window_state`] (written once
    /// it is left so, [`Shell::write_window`]).
    fn note_window(&mut self) {
        let Some(w) = self.window().map(|s| s.window.clone()) else {
            return;
        };
        if self.window_writes.is_none() {
            return;
        }
        let seen = window_state::Observed {
            inner: w.inner_size().into(),
            outer: w.outer_position().ok().map(Into::into),
            scale: w.scale_factor(),
            display: w.current_monitor().as_ref().map(display_of),
            maximized: w.is_maximized(),
            minimized: w.is_minimized().unwrap_or(false),
            fullscreen: window_os::is_fullscreen(&w),
        };
        let now = crate::clock::now().0;
        let signals = self.signals_of(&w);
        let Some(writes) = &mut self.window_writes else {
            return;
        };
        let act = window_state::note(writes, self.restore.as_mut(), &seen, &signals, now);
        if act != window_state::restore::Act::Nothing {
            window_log(|| format!("the window changed: {act:?}"));
            self.restore_did(act, &w);
        }
    }

    /// The window's state put back by the player (the fullscreen key,
    /// or a frame of their own): the loader goes on.
    fn restore_ended_by_player(&mut self) {
        if matches!(self.arrival, Arrived::Restoring) {
            self.restore_over(crate::clock::now().0);
        }
    }

    /// What the restore reads of the window this turn.
    fn signals_of(&self, w: &Window) -> window_state::restore::Signals {
        window_state::restore::Signals {
            focused: self.has_focus,
            visible: !self.occluded && w.is_visible().unwrap_or(true),
            on_space: window_os::on_active_space(w),
            fullscreen: window_os::is_fullscreen(w),
            playing: self.play.playing(),
        }
    }

    /// The restore's turn (`window_state::restore`): a request made,
    /// confirmed, given up; when it wants the loop again.
    fn drive_restore(&mut self) -> Option<Instant> {
        let w = self.window().map(|s| s.window.clone())?;
        let signals = self.signals_of(&w);
        let now = crate::clock::now().0;
        let mut wake = None;
        if let Some(r) = self.restore.as_mut() {
            let act = r.see(&signals, now);
            wake = r.wake(now);
            if act == window_state::restore::Act::Nothing {
                // What it waits on, each time that changes.
                if self.restore_logged != Some(signals) {
                    self.restore_logged = Some(signals);
                    window_log(|| format!("restore waits ({signals:?}): {}", window_said(&w)));
                    crate::start_log::mark(&format!(
                        "the window's restore waits: {}",
                        said_signals(&signals)
                    ));
                }
            } else {
                window_log(|| format!("restore {act:?} ({signals:?})"));
                self.restore_did(act, &w);
            }
            if self.restore.as_ref().is_some_and(|r| !r.active()) {
                self.restore = None;
            }
        }
        // The restore over: the window's own transition, then the window
        // as it was left is in (`crate::boot`).
        if matches!(self.arrival, Arrived::Restoring)
            && self.restore.as_ref().is_none_or(|r| !r.asking())
        {
            self.restore_over(now);
        }
        if let Arrived::Settling(a) = &mut self.arrival {
            let size: [u32; 2] = w.inner_size().into();
            if a.changed(&signals, size) {
                crate::start_log::mark(&format!(
                    "the window's transition: {}, {}×{}",
                    said_signals(&signals),
                    size[0],
                    size[1]
                ));
            }
            if a.see(&signals, size, now) {
                self.arrival = Arrived::In;
                crate::start_log::mark(&format!(
                    "the window as it was left: in ({})",
                    said_signals(&signals)
                ));
            } else {
                let at = a.wake(now);
                wake = Some(wake.map_or(at, |w: f64| w.min(at)));
            }
        }
        let at = wake?;
        crate::clock::epoch().checked_add(std::time::Duration::try_from_secs_f64(at).ok()?)
    }

    /// The restore asks no more: on macOS the window's transition waited
    /// for (`window_state::restore::Arrival`), elsewhere in at once.
    fn restore_over(&mut self, now: f64) {
        if cfg!(target_os = "macos") {
            crate::start_log::mark(if self.restore_took {
                "the window's restore took: its transition into fullscreen waited for"
            } else {
                "the window's restore asks no more: the window waited for to settle"
            });
            self.arrival = Arrived::Settling(window_state::restore::Arrival::new(
                now,
                self.restore_took,
                self.made_size,
            ));
        } else {
            self.arrival = Arrived::In;
            crate::start_log::mark("the window as it was left: in");
        }
    }

    /// What the restore decided, done.
    fn restore_did(&mut self, act: window_state::restore::Act, w: &Window) {
        use window_state::restore::{Act, Why};
        let now = crate::clock::now().0;
        match act {
            Act::Nothing => {}
            Act::Ask { tries } => {
                let how = window_os::enter_fullscreen(w, self.restore_on.clone());
                window_log(|| {
                    format!(
                        "asked for fullscreen (try {tries}, {how:?}): {}",
                        window_said(w)
                    )
                });
                crate::start_log::mark(&format!(
                    "the window's restore: fullscreen asked for (try {tries}, {how:?}; {})",
                    said_signals(&self.signals_of(w))
                ));
            }
            Act::Took { tries } => {
                self.restore_took = true;
                crate::start_log::mark(&format!(
                    "the window's restore: fullscreen took (after {tries} requests)"
                ));
                if let Some(writes) = &mut self.window_writes {
                    writes.released(now);
                }
            }
            Act::Stopped(Why::Toggled | Why::Frame) => {
                window_log(|| format!("restore stopped by the player ({act:?})"));
                crate::start_log::mark(&format!(
                    "the window's restore: ended by the player ({act:?})"
                ));
                if let Some(writes) = &mut self.window_writes {
                    writes.released(now);
                }
            }
            // Fullscreen still what was left: kept as wanted.
            Act::GaveUp { tries } => crate::start_log::mark(&format!(
                "the window's restore: given up after {tries} requests refused (fullscreen kept as wanted)"
            )),
            Act::Stopped(Why::Play) => {
                crate::start_log::mark("the window's restore: stopped for a play");
            }
        }
    }

    /// The window's state written where it is due, or, `last`, whatever
    /// is still to be written (the game quits); when it will be due.
    fn write_window(&mut self, last: bool) -> Option<Instant> {
        let writes = self.window_writes.as_mut()?;
        let now = crate::clock::now().0;
        let due = if last { writes.last() } else { writes.due(now) };
        if let Some(state) = &due
            && !self.window_saves
        {
            window_log(|| format!("not saved (DDI_WINDOW_RESTORE=1, TESTING ONLY): {state:?}"));
        } else if let Some(state) = &due {
            window_log(|| format!("saved{}: {state:?}", if last { " at quit" } else { "" }));
            if let Err(e) = ddi_platform::storage::save(
                ddi_platform::storage::Area::Local,
                window_state::KEY,
                state,
            ) {
                ddi_log::warn!(target: "ddi::window", error = %ddi_session::said::other(&e), "the window's state was not saved");
            }
        } else if last {
            window_log(|| format!("nothing new to save at quit: {:?}", writes.current()));
        }
        let at = writes.wake()?;
        crate::clock::epoch().checked_add(std::time::Duration::try_from_secs_f64(at).ok()?)
    }

    /// ⌃⌘F on macOS, F11 elsewhere (`window_state::is_fullscreen_key`):
    /// the window into or out of fullscreen (borderless, on the display it
    /// is on), as the system's own ways do.
    fn toggle_fullscreen(&mut self) {
        let Some(w) = self.window().map(|s| s.window.clone()) else {
            return;
        };
        // The player's choice from now: a restore under way ends.
        if let Some(r) = &mut self.restore {
            let act = r.toggled();
            self.restore_did(act, &w);
            self.restore = None;
            self.restore_ended_by_player();
        }
        if window_os::is_fullscreen(&w) {
            w.set_fullscreen(None);
            window_log(|| format!("the key: leave fullscreen: {}", window_said(&w)));
        } else {
            let how = window_os::enter_fullscreen(&w, None);
            window_log(|| format!("the key: fullscreen ({how:?}): {}", window_said(&w)));
        }
    }

    /// The window shows again (or was resized, which shows it): a play
    /// hidden longer than [`HIDDEN_GRACE`] stops as interrupted, its
    /// prompt offering Retry; one hidden for less goes on, the notes
    /// passed meanwhile judged at its next frame.
    fn shown(&mut self) {
        let Some((hidden, stops)) = self.hidden.show(Instant::now()) else {
            return;
        };
        if !self.play.playing() {
            return;
        }
        let secs = hidden.as_secs_f64();
        if self.play.plays_on_unseen() {
            // A room's stage was judged on meanwhile (round P1b).
            ddi_log::info!(target: "ddi::play", hidden_s = secs, "the window was hidden: the stage played on");
        } else if stops {
            ddi_log::info!(target: "ddi::play", hidden_s = secs, "the window was hidden: the play stops as interrupted");
            self.play.feed.borrow_mut().interrupted = true;
        } else {
            ddi_log::info!(target: "ddi::play", hidden_s = secs, "the window was hidden: the play goes on");
        }
    }

    fn send(&mut self, event: UiEvent) {
        // Nothing is pressed under the loader (closing the window and
        // the app's Quit are not the screens').
        if self
            .loader
            .as_ref()
            .is_some_and(crate::boot::Loader::waiting)
            && !matches!(event, UiEvent::Focus(_) | UiEvent::Resize { .. })
        {
            return;
        }
        let out = self.ui.handle(event);
        self.run(out.requests);
    }

    /// The window was asked to close (its close button, the app's Quit:
    /// ⌘Q, the Dock's). Where the screen shown asks before it is left (a
    /// multiplayer room whose leaving costs something,
    /// `ddi_ui::Screen::guards_leaving`), the screens are told and ask
    /// ("Leave the room?"); the game quits only if the player says Leave
    /// (the screen's `UiRequest::Quit`, once the room is told). Asked
    /// again while the question is open, the game quits without it: a
    /// person who wants out is not held. A play on screen is not held
    /// either (no question can be shown over it), nor is a signal or a
    /// forced quit, which never comes here; but a room's stage being
    /// played, where leaving the room costs something (an online
    /// room's), is left first (the play's quit: a forfeit of the stage,
    /// the maintainer, 2026-11-12) and the question asked over its
    /// results, saying so ([`Shell::ask_after_play`]); asked again
    /// meanwhile, the game quits. CPU practice is never asked about.
    pub fn close_requested(&mut self) {
        if !self.quitting
            && !self.close_after_play
            && self.play.stage_leave_costs()
            && self.play.leave_stage_play()
        {
            self.close_after_play = true;
            return;
        }
        let asks = !self.quitting
            && !self.close_after_play
            && !self.play.playing()
            && self.ui.guards_leaving()
            && !self
                .ui
                .layers()
                .iter()
                .any(|l| l.name == ddi_ui::LEAVE_QUESTION);
        self.ask_or_quit(asks);
    }

    /// A close request left a stage's play ([`Shell::close_requested`]):
    /// once the play is over (its results are up), the screen shown is
    /// told and asks; where nothing guards it after all, the game quits.
    fn ask_after_play(&mut self) {
        if !self.close_after_play || self.play.playing() {
            return;
        }
        self.close_after_play = false;
        let asks = self.ui.guards_leaving();
        self.ask_or_quit(asks);
    }

    /// Where `asks`, the screens are told the window is to close and ask
    /// ("Leave the room?"); else the game quits.
    fn ask_or_quit(&mut self, asks: bool) {
        if asks {
            self.ui
                .broadcast(ddi_ui::Message::new(ddi_ui::CLOSE_REQUESTED));
            let out = self.ui.take_requests();
            self.run(out);
        } else {
            self.request_quit();
        }
    }

    /// Whether the game is quitting (asked, and nothing held it).
    pub fn quitting(&self) -> bool {
        self.quitting
    }

    fn request_quit(&mut self) {
        self.set_native_cursor(Cursor::Default);
        if !self.quitting {
            self.quitting = true;
            self.sound.borrow_mut().close();
            // The announcer studio's draft written before the game goes.
            if let Some(s) = &self.songs {
                s.studio.borrow_mut().take();
            }
            self.quit_ready = self.songs.as_ref().is_none_or(|s| s.shutdown());
        }
    }

    /// The game may end: what quits with it is done.
    fn may_exit(&self) -> bool {
        self.quit_ready
    }

    /// Ends the game: [`Shell::on_exit`], then the process, from inside
    /// the loop with the window still open for the system to take down
    /// (`crate::quit`). Without it, the loop ends as winit ends it.
    fn exit(&mut self, event_loop: &ActiveEventLoop) {
        self.write_window(true);
        match self.on_exit.take() {
            Some(last) => {
                last(self);
                let _ = ddi_platform::storage::flush();
                crate::logging::flush();
                std::process::exit(0);
            }
            None => event_loop.exit(),
        }
    }

    fn run(&mut self, requests: Vec<UiRequest>) {
        let mut later = Vec::new();
        let mut answers = Vec::new();
        for r in requests {
            let window = self.window().map(|s| s.window.clone());
            match r {
                UiRequest::StartTextInput { caret, .. } => {
                    self.typing = true;
                    self.text_rest_said = false;
                    if let Some(w) = &window {
                        window_os::begin_text_input(w, caret);
                    }
                }
                UiRequest::StopTextInput => {
                    self.typing = false;
                    self.preedit = false;
                    if let Some(w) = &window {
                        window_os::end_text_input(w);
                    }
                }
                UiRequest::SetImeCursorArea(caret) => {
                    if let Some(w) = &window {
                        window_os::text_input_area(w, caret);
                    }
                }
                UiRequest::PickFiles { folder } => {
                    let picked = crate::os::pick(folder);
                    self.files += picked.len();
                    self.dev.borrow_mut().status = format!("{} file(s) picked", picked.len());
                }
                UiRequest::OpenUrl(url) => {
                    // A page beside the game's own (the privacy note,
                    // `credits::privacy_url`): on the game's site.
                    let url = if url.contains("://") {
                        url
                    } else {
                        format!("{}{url}", crate::online::site())
                    };
                    if let Err(e) = crate::os::open_url(&url) {
                        self.dev.borrow_mut().status = e;
                    }
                }
                UiRequest::StartAudio => {
                    self.sounds += 1;
                    self.sound.borrow_mut().beep();
                    self.dev.borrow_mut().status = "beep".into();
                }
                UiRequest::Announce(line) => {
                    // The studio's voice tells its scene, past the borrow.
                    let staged = self.sound.borrow_mut().announce_menu(line);
                    if let Some((told, asked, spoke)) = staged {
                        told(asked, spoke);
                    }
                }
                UiRequest::Back => {}
                UiRequest::Quit => self.request_quit(),
                // The web's alone (desktop needs a newer build).
                UiRequest::Reload => {}
                UiRequest::CopyText(text, number) => {
                    // What the screen says of it: Copied, or that the
                    // clipboard refused it.
                    let copied = crate::os::copy(&text).is_ok();
                    answers.push(ddi_ui::request::copy_answer(copied, number));
                }
                UiRequest::Paste => {
                    if let Some(text) = crate::os::paste() {
                        later.push(UiEvent::Paste(text));
                    }
                }
                UiRequest::SetCursor(c) => self.set_native_cursor(c),
                UiRequest::SetText { .. } | UiRequest::Navigate(_) => {}
                // Options' field preview: drawn where the screen says,
                // with the settings as they are now.
                UiRequest::ReceptorPreview(picture) => {
                    if let Some(gpu) = self.gpu_mut() {
                        gpu.field.set_receptors(picture.as_ref());
                    }
                }
                UiRequest::Stills(wanted) => {
                    if let Some(gpu) = self.gpu_mut() {
                        gpu.want_stills(&wanted);
                    }
                }
                UiRequest::FieldPreview(rect) => {
                    // As the options screen edits them, on the layout
                    // picked for the preview.
                    let settings = rect.is_some().then(|| {
                        self.input
                            .options
                            .as_ref()
                            .map_or_else(ddi_ui::state::settings::Settings::load, |o| {
                                o.preview_settings()
                            })
                    });
                    if let Some(gpu) = self.gpu_mut() {
                        gpu.field.set_rect(rect);
                        if let Some(settings) = &settings {
                            gpu.field.set_settings(settings);
                        }
                    }
                }
            }
        }
        for e in later {
            self.send(e);
        }
        for m in answers {
            self.ui.broadcast(m);
        }
    }

    /// A pointer's event for the UI. A play's surface is not the UI's: a
    /// pointer over it is the play's alone ([`Shell::play_edge`]),
    /// never the menus' under it (song select under the prompt that
    /// closed, whose items it would hover and press).
    pub fn pointer(&mut self, id: u64, kind: PointerKind, phase: PointerPhase, pos: [f32; 2]) {
        // (A scene's play is shown in a frame: the frame's button is the
        // UI's.)
        if self.play.playing() && !self.play.framed() {
            return;
        }
        self.send(UiEvent::Pointer(PointerEvent {
            id,
            kind,
            phase,
            pos,
            buttons: if kind == PointerKind::Mouse {
                self.buttons
            } else if matches!(phase, PointerPhase::Down | PointerPhase::Move) {
                buttons::PRIMARY
            } else {
                0
            },
            modifiers: self.modifiers,
            time: self.now_ms(),
        }));
    }

    /// Asks for a frame if the UI needs one and none is coming.
    fn ask(&mut self) {
        let field = self.window().is_some_and(|s| {
            s.gpu.field.animating()
                || s.gpu.stills_pending()
                || s.gpu.movie.busy()
                || s.gpu.editor.busy()
        }) || self.play.playing()
            || self.play.prompt_changed()
            || self.loader.is_some();
        if self.occluded || self.pending || !(self.ui.needs_redraw() || self.loaded || field) {
            return;
        }
        // A paced play's frame waits for its start.
        if self.play.playing() && matches!(self.pace(), Next::At(_)) {
            return;
        }
        match self.retry_at {
            Some(at) if Instant::now() < at => return,
            Some(_) => self.retry_at = None,
            None => {}
        }
        if let Some(s) = self.window() {
            s.window.request_redraw();
            self.pending = true;
            self.asked += 1;
            self.gaps.asked();
        }
    }

    /// The window's loader a frame (`crate::boot`): its bar over the
    /// screens, the screens brought in once ready, then Options' field
    /// preview's renderer readied and the weights kept for the next start.
    /// The stills the screens asked for this frame that are kept already
    /// given the painter before the frame is laid out, and the screens
    /// updated again (no time passed) to show them, so that a screen
    /// shows what is kept on the first frame it is drawn (round PL
    /// follow-up, `ddi_shell::stills::Stills::give_kept`).
    fn give_kept_stills(&mut self) {
        if self.gpu_mut().is_some_and(Gpu::give_kept_stills) {
            self.ui.update(0.0);
            let r = self.ui.take_requests();
            self.run(r);
        }
    }

    fn step_loader(&mut self, now: f64) {
        let Some(gpu) = self.target.as_ref().map(Target::gpu) else {
            return;
        };
        let report = crate::boot::Report {
            fonts: gpu.fonts_drawn(),
            requested: gpu.images_asked(),
            decoded: gpu.images_in(),
            settled: self.ui.settled(),
            pipelines: gpu.field.pipelines_ready(),
            // Readied from the first frame shown (asked for there).
            skin: self.preloading && gpu.field.ready(),
            // What the first screens' first frames would stop for, readied
            // ahead once the skin is in (round DS-A, phase 4); none for a
            // play started at once, whose frames are its own.
            drawn: self.preloading && gpu.field.drawn_ahead(),
            play_view: self.preloading && self.play_ahead,
            history: !crate::history::reading(),
            library: self.songs.as_ref().is_none_or(|s| s.has_list()),
            window_wanted: self.window_for_tests.is_some() || self.restore_wanted,
            window: self
                .window_for_tests
                .unwrap_or(matches!(self.arrival, Arrived::In)),
            playing: self.play.playing(),
        };
        if self.loader.as_ref().is_some_and(|l| l.was_presented()) {
            self.begin_preload();
        }
        let Some(loader) = self.loader.as_mut() else {
            return;
        };
        // A play's view made ahead for the first prompt, a step a frame
        // (none once a prompt is up or a play runs).
        if self.preloading && !self.play_ahead && loader.waiting() {
            if let Some(t) = self.target.as_ref() {
                let materials = t.gpu().field.skin_materials();
                self.play_ahead = self.play.ready_ahead(t.device(), materials.as_deref());
            }
        } else if self.preloading && !loader.waiting() {
            // Past the reveal nothing more is made ahead.
            self.play_ahead = true;
        }
        let frame = loader.step(now, &report);
        let measured = loader.measured();
        self.ui.set_loader_bar(frame.bar);
        if frame.bar.is_some() {
            crate::start_log::once("loader's bar shown");
        }
        if frame.reveal {
            crate::start_log::mark(&if report.all_in() {
                "screens come in: everything in".to_string()
            } else {
                format!("screens come in: a bound, a cap or a play ({report:?})")
            });
            self.ui.reveal();
            self.revealed_all_in = Some(report.all_in());
            measured.save();
            // The skin readied behind the menu: its time measured once in.
            if !loader.skin_measured() {
                self.skin_watch = loader.presented_at();
            }
            // What competes with the start, after it: a while after the
            // reveal (`Shell::after_loader`).
            self.kept_at = Some(now + KEPT_AFTER_MS);
        }
        if frame.done {
            self.loader = None;
            self.ui.set_loader_bar(None);
        }
    }

    /// The first frame shown (as it is presented, or on the loader's next
    /// step): what the next screens need readied under the loader, off
    /// this thread (the preview's pipelines, the settings' skin's read)
    /// or in steps (the skin for Single on the preview, as the web's
    /// preload readies it for the prompt's diagram, then what its first
    /// frames and a play's would stop for, `crate::boot`). Begun at the
    /// present, the threads do not wait for the next frame, which a
    /// fullscreen start's transition held 0.85 s.
    fn begin_preload(&mut self) {
        if self.preloading {
            return;
        }
        self.preloading = true;
        // TESTS ONLY: a step that must run on the window's thread,
        // standing in for one, held here after the loader's first
        // frame (`DDI_HOLD=window:MS`): the loader is on screen and
        // still meanwhile, never a window without it.
        if let Some(held) = crate::boot::hold::take_window() {
            crate::start_log::span("TESTS ONLY: the window's thread held", || {
                std::thread::sleep(held)
            });
        }
        let Some(t) = self.target.as_mut() else {
            return;
        };
        let gpu = t.gpu_mut();
        let (device, queue) = (gpu.device.clone(), gpu.queue.clone());
        gpu.field.release(&device, &queue);
        if gpu.field.wants_nothing() {
            let settings = ddi_ui::state::settings::Settings::load();
            let layout = ddi_chart::layout::Layout::dance_single();
            gpu.field
                .warm(&ddi_ui::screens::prompt_controls::Controls::new(
                    &layout, &settings,
                ));
        }
        gpu.field.begin_reading();
        if crate::boot::ahead() {
            gpu.field.draw_ahead();
        } else {
            self.play_ahead = true;
        }
    }

    /// After the loader's reveal (`now`, ms on its clock): the skin's time
    /// measured once it is in, for the next start (`boot::SKIN_WAIT_MS`),
    /// and the songs plugins keep asked for once its while has passed,
    /// never over a play.
    /// When it wants the loop again.
    fn after_loader(&mut self) -> Option<Instant> {
        if self.loader.is_some() {
            return None;
        }
        let now = self.start.elapsed().as_secs_f64() * 1000.0;
        let skin = self
            .target
            .as_ref()
            .is_some_and(|t| t.gpu().field.ready());
        if let Some(from) = self.skin_watch
            && skin
        {
            self.skin_watch = None;
            crate::start_log::mark("the settings' skin in, behind the menu");
            crate::boot::remember_skin(now - from);
        }
        if self.kept_at.is_some_and(|at| now >= at) && !self.play.playing() {
            self.kept_at = None;
            crate::start_log::mark("the songs plugins keep asked for (a while after the reveal)");
            if let Some(songs) = &self.songs {
                songs.ask_kept();
            }
        }
        let at = self.kept_at?;
        Some(self.start + std::time::Duration::from_secs_f64(at.max(now) / 1000.0))
    }

    fn redraw(&mut self) {
        let started = Instant::now();
        self.redraw_inner();
        let ms = crate::start_log::end("frame", started);
        self.gaps.frame(ms);
        self.note_start();
    }

    fn redraw_inner(&mut self) {
        self.pending = false;
        self.gaps.begun();
        if self.occluded {
            self.occluded_skips += 1;
            self.gaps.skipped();
            return;
        }
        let now = Instant::now();
        // A play's frame is paced (`crate::pacing`): its start, its
        // acquire and its present are timed.
        let paced = self.play.playing();
        // The touch controls show while touch is the input source.
        self.play.feed.borrow_mut().touch_shown = self.ui.hints().source().is_touch();
        if paced {
            self.feed_link();
            self.pacer.begin(crate::clock::now().0);
        }
        let dt = self
            .last
            .map_or(1.0 / 60.0, |l| (now - l).as_secs_f32().min(0.25));
        self.last = Some(now);
        self.idle_since = None;
        WALL_ORIGIN.with(|o| {
            o.borrow_mut()
                .frame(&mut self.ui, crate::clock::now().0, crate::clock::now_ms());
        });
        crate::start_log::part("update", || self.ui.update(dt));
        let r = self.ui.take_requests();
        crate::start_log::part("requests", || self.run(r));
        self.give_kept_stills();
        self.step_loader(self.start.elapsed().as_secs_f64() * 1000.0);
        let Some(s) = self.target.as_mut().and_then(Target::window_mut) else {
            return;
        };
        let acquire = crate::clock::now().0;
        let frame = match crate::start_log::part("acquire", || s.surface.get_current_texture()) {
            wgpu::CurrentSurfaceTexture::Success(f) => f,
            wgpu::CurrentSurfaceTexture::Suboptimal(f) => {
                s.surface.configure(&s.gpu.device, &s.config);
                f
            }
            // Hidden (minimized, a locked screen), or no frame in time:
            // tried again shortly (only winit's `Occluded` stops frames, as
            // its `Occluded(false)` will start them again).
            // wgpu's `Occluded` is the window not visible yet (a window
            // just opened, before AppKit shows it) or hidden: no failure,
            // looked at again soon; the pacing's report starts with the
            // first frame presented.
            wgpu::CurrentSurfaceTexture::Occluded => {
                self.gaps.no_surface();
                if crate::start_log::early() && self.frames == 0 {
                    crate::start_log::once(
                        "no frame from the surface yet (the window not shown): its first frame \
                         prepared meanwhile",
                    );
                }
                // The first frame readied without a surface frame while
                // the window is not shown yet (macOS shows it a few
                // hundred milliseconds after it is made): drawn into a
                // texture of the surface's, so that its pipelines, images
                // and text are in when the window shows (winit's
                // `Occluded(false)` asks for that frame at once).
                let preparing =
                    self.frames == 0 && self.loader.as_ref().is_some_and(|l| !l.ready());
                // winit said it shows: the surface's frame looked for at
                // each refresh until it comes.
                let showing = self.frames == 0 && self.said_shown;
                if showing && crate::start_log::early() {
                    crate::start_log::once("no frame from the surface yet though the window shows");
                }
                if preparing {
                    let size = [s.config.width, s.config.height];
                    let texture = self.prepared.get_or_insert_with(|| {
                        s.gpu.device.create_texture(&wgpu::TextureDescriptor {
                            label: Some("first frame prepared"),
                            size: wgpu::Extent3d {
                                width: size[0],
                                height: size[1],
                                depth_or_array_layers: 1,
                            },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: wgpu::TextureDimension::D2,
                            format: s.config.format,
                            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                            view_formats: &[],
                        })
                    });
                    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                    let size = [texture.width(), texture.height()];
                    crate::start_log::part("first frame prepared", || {
                        s.gpu.draw(&mut self.ui, &view, size)
                    });
                    self.loaded = s.gpu.images_ready();
                }
                self.retry_at = Some(
                    Instant::now()
                        + if preparing || showing {
                            PREPARE_RETRY
                        } else {
                            OCCLUDED_RETRY
                        },
                );
                return;
            }
            other => {
                self.surface_failures += 1;
                if self.surface_failures <= 3 {
                    ddi_log::warn!(target: "ddi::gpu", status = ?other, "no frame from the surface");
                }
                s.surface.configure(&s.gpu.device, &s.config);
                self.retry_at = Some(Instant::now() + RETRY);
                return;
            }
        };
        self.surface_failures = 0;
        let fallbacks = self.pacer.fallbacks;
        let present_at = paced
            .then(|| self.pacer.acquired(acquire, crate::clock::now().0))
            .flatten();
        if self.pacer.fallbacks > fallbacks {
            ddi_log::info!(
                target: "ddi::pacing",
                in_flight = self.pacer.in_flight(),
                "late pacing kept missing refreshes with its margin at its cap: blocking frames until the window's size or fullscreen changes"
            );
        }
        let mut sample = None;
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let size = [s.config.width, s.config.height];
        // What the play draws through: the sRGB view, skins the plain one.
        let formats = s.formats;
        let scene_view = frame.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(formats.view),
            ..Default::default()
        });
        let plain = formats.plain.is_some().then_some(&view);
        let env = self.theme.as_ref().map(|(e, _)| e.clone());
        // Settings' pictures drawn ahead (round PL, round PA2): never
        // under the loader, during gameplay (a play or its prompt, which
        // let go of the skin drawing ahead readied), with a room's stage
        // due, nor in a hidden window.
        let gates = self.loader.is_none() && !self.occluded && !crate::room::stage_due();
        s.gpu.follow_ahead(gates, self.play.gameplay(), &mut self.ui, env.as_ref());
        if self.play.playing()
            && let Some(env) = &env
        {
            // The play alone: its field, nothing of the UI under it.
            let dev = crate::play::host::Device {
                device: &s.gpu.device,
                queue: &s.gpu.queue,
                formats,
            };
            let mut encoder =
                s.gpu
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("play"),
                    });
            self.play.scale = self.scale as f32;
            // Late pacing says which refresh the frame is for; else the
            // play predicts it.
            self.play.present_at = present_at.map(ddi_platform::HostTime);
            let now = crate::clock::now();
            sample = Some(now.0);
            self.play.draw_play(
                &dev,
                &mut encoder,
                &scene_view,
                plain,
                size,
                now,
                &mut self.ui,
                env,
            );
            s.gpu.queue.submit(Some(encoder.finish()));
            // A scene's play is a picture in its frame: the UI draws it.
            if self.play.has_picture() {
                self.play.show_picture(&mut s.gpu.painter, &s.gpu.device);
                s.gpu.draw(&mut self.ui, &view, size);
                self.play.release_picture(&mut s.gpu.painter, &s.gpu.device);
            }
        } else {
            if let Some(env) = &env {
                let feed = self.songs.as_ref().map(|songs| &songs.feed);
                let shown = self.songs.as_ref().is_some_and(|s| s.select_shown.get());
                s.gpu.movie.follow(shown, env, feed);
            }
            s.gpu.draw(&mut self.ui, &view, size);
            self.play.release_picture(&mut s.gpu.painter, &s.gpu.device);
        }
        self.loaded = s.gpu.images_ready();
        s.window.pre_present_notify();
        let present = crate::clock::now().0;
        crate::start_log::part("present", || s.gpu.queue.present(frame));
        self.gaps.presented();
        if let Some(l) = &mut self.loader
            && !l.was_presented()
        {
            l.presented(self.start.elapsed().as_secs_f64() * 1000.0);
            self.prepared = None;
            self.begin_preload();
        }
        if paced && let Some(sample) = sample {
            let record = self.pacer.presented(sample, present, crate::clock::now().0);
            if let Some(r) = &mut self.pacing_report {
                r.push(record);
            }
        }
        self.frames += 1;
        // A play that ended in this frame: menus again.
        self.sync_play_mode();
        let r = self.ui.take_requests();
        self.run(r);
    }
}

impl Shell {
    /// What the loop does between frames, with a window or without
    /// ([`Shell::offscreen_poll`]): the library's news (its scan woke the
    /// loop) and the options screen's open over it, the controllers'
    /// (their thread woke the loop), the play's, the sound's. What the
    /// window's devices, its menu and the event loop's control need is
    /// [`ApplicationHandler::about_to_wait`]'s alone. When the sound
    /// wants the loop again, if it does.
    fn poll_once(&mut self) -> Option<Instant> {
        // The cache folder's pass goes on only while no play runs (with a
        // library or without).
        crate::cache::set_quiet(self.play.playing());
        // The library's news (its scan woke the loop), and the options
        // screen open over it.
        if let Some(songs) = &self.songs {
            // The history in from its thread (song select's bests follow
            // in its poll, by the history's generation).
            crate::start_log::part("play history", crate::history::poll);
            // Stale plays worked out again (song select's bests follow
            // in the poll), never during a play.
            crate::start_log::part("stale plays", || {
                songs.rework(self.play.playing(), !self.play.idle())
            });
            // Nothing new starts in a song source during a play.
            songs.sources_quiet(self.play.playing());
            // Chart ratings, never started during a play.
            crate::start_log::part("ratings", || {
                self.ratings
                    .poll(self.play.playing(), songs.wake.borrow().as_ref())
            });
            songs.level_curves(&mut self.level_curves, self.play.playing());
            crate::start_log::part("library's news", || songs.poll(&mut self.ui));
            // `--edit`: the editor once the library has the song.
            if let Some((env, _)) = &self.theme
                && let Some((id, chart)) = crate::start_log::part("editor asked", || songs.edit_ready())
            {
                match crate::editor::screen(env, songs, &id, chart) {
                    Ok(screen) => self.ui.push(screen),
                    Err(e) => {
                        ddi_log::warn!(
                            target: "ddi::editor",
                            song = %ddi_ui::said::song(&id),
                            error = %ddi_ui::said::other(&e),
                            "--edit: the editor did not open"
                        )
                    }
                }
            }
            let invalidated = crate::start_log::part("previews", crate::library::take_invalidated_previews);
            if !invalidated.is_empty() {
                self.sound.borrow_mut().invalidate(&invalidated);
            }
            // A library song's preview made ready on its thread.
            if crate::library::take_prepared() {
                self.sound.borrow_mut().refind();
            }
            if let Some(o) = songs.options.borrow().clone() {
                if o.take_pending() {
                    self.ui
                        .broadcast(Message::new(theme_screens::options::OPTIONS_CHANGED));
                }
                if o.take_shares() {
                    self.ui
                        .broadcast(Message::new(theme_screens::options_shell::SHARES_CHANGED));
                }
                self.input.options = Some(o);
            }
            // The chart song select shows: its prompt's diagram's skin
            // readied ahead.
            if let Some(c) = songs.warm.borrow_mut().take()
                && let Some(t) = &mut self.target
            {
                crate::start_log::part("skin readied ahead", || t.gpu_mut().field.warm(&c));
            }
        }
        // The controllers' news (their thread woke the loop): a play's
        // own while it runs, else the menus'.
        let playing = self.play.playing();
        let edges = crate::start_log::part("controllers", || self.input.poll(&mut self.ui));
        for edge in edges {
            if edge.pressed {
                self.hide_pointer(true);
            }
            if playing {
                // The results show what was played with.
                if edge.pressed
                    && let ddi_platform::DeviceId::Gamepad(id) = &edge.device
                {
                    self.ui.set_source(ddi_ui::controller_hints::Source::Pad {
                        slot: edge.slot,
                        id: id.clone(),
                    });
                }
                self.play.feed.borrow_mut().edges.push(edge);
            } else {
                let e = self.input.route(&self.ui, edge);
                self.send(e);
            }
        }
        crate::start_log::part("play", || self.poll_play());
        if let Some(settings) = self.input.take_edited()
            && let Some(gpu) = self.gpu_mut()
        {
            gpu.field.set_settings(&settings);
        }
        // The announcer studio's work and its scenes' steps.
        let mut studio_at = None;
        let studio = self.songs.as_ref().and_then(|s| s.studio.borrow().clone());
        if let Some(studio) = studio {
            let (requests, at) = crate::start_log::part("studio", || studio.poll(&mut self.ui));
            self.run(requests);
            studio_at = at;
            if studio.left()
                && !self.play.playing()
                && !studio.working()
                && let Some(s) = &self.songs
            {
                s.studio.borrow_mut().take();
            }
        }
        // Sound moves on (a preview settled, decoded, looped).
        let sound_at = crate::start_log::part("sound", || {
            let mut sound = self.sound.borrow_mut();
            sound.audio.set_quiet(self.play.playing());
            sound.tick()
        });
        sound_at.into_iter().chain(studio_at).min()
    }

    /// The play's news: one asked for, its song read, the prompt's or
    /// the results' choice; the keyboard and present mode follow whether
    /// a play runs.
    fn poll_play(&mut self) {
        let Some((env, _)) = self.theme.clone() else {
            return;
        };
        let rate = self.sound.borrow().audio.sample_rate();
        let dev = self.target.as_ref().map(Target::device);
        self.play.poll(&mut self.ui, &env, dev, rate);
        self.ask_after_play();
        // The prompt's generated still, for the painter that draws it.
        let (source, still) = self.play.prompt_still();
        if let Some(gpu) = self.gpu_mut() {
            gpu.stills.set(source, still);
        }
        self.sync_play_mode();
        if self.play.playing() {
            let mut feed = self.play.feed.borrow_mut();
            use ddi_platform::InputSource;
            self.input.keyboard.poll(&mut feed.edges);
        }
    }

    /// The devices looked at again (every second: the default output
    /// can change under the stream, the window move to another display);
    /// a change during a play flags it. When to look again.
    fn watch_devices(&mut self) -> Option<Instant> {
        self.songs.as_ref()?;
        let due = self
            .play
            .watcher
            .checked
            .is_none_or(|c| c.elapsed() >= crate::devices::EVERY);
        if due {
            let audio = self
                .play
                .play_fingerprint()
                .or_else(|| self.sound.borrow().audio.fingerprint());
            let display = self.window().and_then(|s| display_fingerprint(&s.window));
            if display.is_some() {
                self.play.display = display.clone();
            }
            if let Some(s) = self.window() {
                self.play.refresh_hint = refresh_rate(&s.window);
                self.pacer.set_refresh_hint(self.play.refresh_hint);
                crate::diagnostics::set_refresh(self.play.refresh_hint);
            }
            // Calibration's page says the delays of these (round SF), and
            // Settings, where it is open, marks their cards.
            let changed = ddi_ui::screens::calibration::set_in_use(ddi_ui::screens::calibration::InUse {
                audio: audio.as_ref().map(|a| a.id.clone()),
                display: display.as_ref().map(|d| d.id.clone()),
            });
            if changed
                && let Some(o) = self.songs.as_ref().and_then(|s| s.options.borrow().clone())
            {
                o.devices_changed();
            }
            if self.play.watcher.probe(audio, display) && self.play.playing() {
                self.play.feed.borrow_mut().device_changed = true;
            }
        }
        self.play.watcher.checked.map(|c| c + crate::devices::EVERY)
    }

    /// Idle: the loop wakes when a screen's deadline comes
    /// ([`Ui::idle_wake`], on [`crate::clock`]'s seconds).
    fn wake_ui(&mut self, event_loop: &ActiveEventLoop) {
        let now = crate::clock::now().0;
        let Some(at) = self
            .ui
            .idle_wake(&mut self.idle_since, now)
            .and_then(|t| std::time::Duration::try_from_secs_f64(t).ok())
            .and_then(|t| crate::clock::epoch().checked_add(t))
        else {
            return;
        };
        match event_loop.control_flow() {
            ControlFlow::WaitUntil(t) if t <= at => {}
            ControlFlow::Poll => {}
            _ => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
        }
    }

    /// The time the shell stamps a play's edge with where it makes one
    /// itself (a pointer's, and the keys and touches released when the
    /// window loses the focus): the host clock as the event is handled,
    /// the clock the play's sound runs on ([`crate::clock::now`]). A test
    /// that runs the play on a clock of its own (`Host::test_clock`,
    /// frames stepped faster than real time) gets that clock's time, so a
    /// press is never measured across two clocks (the quit button's hold
    /// and double tap, a lane's judgment, a hold let go).
    fn play_input_time(&self) -> ddi_platform::HostTime {
        match &self.play.test_clock {
            Some(clock) => ddi_platform::HostTime(clock() as f64 / 1e9),
            None => crate::clock::now(),
        }
    }

    /// The window gained or lost the focus. Lost: what is held is let go
    /// (its releases would go elsewhere), keys and touches alike, stamped
    /// as the shell stamps a play's edges ([`Shell::play_input_time`]),
    /// and typing ends, as the web's textarea blurs with its page.
    pub fn focused(&mut self, f: bool) {
        // Back: the system may wake its text input for the window, which
        // is looked at again at once (`about_to_wait`).
        if f {
            self.text_rested = None;
        }
        if !f {
            let at = self.play_input_time();
            self.input.keyboard.release_all(at);
            self.release_touches();
        }
        if !f && self.typing {
            self.typing = false;
            self.preedit = false;
            if let Some(s) = self.window() {
                window_os::end_text_input(&s.window);
            }
            self.send(UiEvent::Text(TextEvent::Blurred));
        }
        // The system's reduced motion is changed in its settings, away
        // from the window: read again as the window comes back (round
        // PX-M), the screens following it at once.
        if f && read_system_motion() {
            if let Some((env, _)) = &self.theme {
                env.follow_system_motion(ddi_ui::state::settings::system_motion().unwrap_or(false));
            }
            self.ui.broadcast(Message::new("ReducedMotion"));
        }
        self.send(UiEvent::Focus(f));
    }

    /// The pointer moved over a play: its quit button shows a moment.
    fn pointer_over_play(&mut self) {
        if self.play.playing() {
            self.play.feed.borrow_mut().pointer_at = Some(Instant::now());
        }
    }

    /// The mouse's primary button, or its move, at `pos` while a play
    /// runs ([`Shell::play_edge`]).
    pub fn play_pointer(&mut self, phase: PointerPhase, pos: [f32; 2]) -> bool {
        self.play_edge(MOUSE, false, phase, pos)
    }

    /// A finger's edge on the window (winit's touch `id`): the play's,
    /// else the UI's. Whether the play took it.
    pub fn touch(&mut self, id: u64, phase: PointerPhase, pos: [f32; 2]) -> bool {
        self.pointer_over_play();
        if self.play_edge(id + 1, true, phase, pos) {
            return true;
        }
        self.pointer(id + 1, PointerKind::Touch, phase, pos);
        false
    }

    /// Pointer `id`'s edge (the mouse's primary button, or a `finger`:
    /// its touch id plus one, as the UI numbers them) at `pos` (logical
    /// pixels, as the window's cursor and the play's places are) while a
    /// play runs, through the web's own bookkeeping
    /// (`ddi_shell::play_pointers`, round PU): the music's volume, the
    /// quit button, a stage's attack policy label, a watched stage's skip
    /// plate and fields, then a finger's lane on the touch controls
    /// (plan `touch-controls`); each target pressed by its first
    /// pointer and released by its last, a lane's finger sliding past the
    /// controls' dead band. A finger on the play makes touch the input
    /// source (the controls show). The edges are stamped with the clock
    /// as the event is handled ([`Shell::play_input_time`]). Whether the play took it (else it is the
    /// UI's: a finger on a play with touch controls is always the
    /// play's).
    fn play_edge(&mut self, id: u64, finger: bool, phase: PointerPhase, pos: [f32; 2]) -> bool {
        use ddi_shell::play_pointers::{Places, Press, Sink};
        if !self.play.playing() {
            return false;
        }
        let at = self.play_input_time();
        let (taken, touch) = {
            let mut feed = self.play.feed.borrow_mut();
            let crate::play::Feed {
                pointers,
                edges,
                volume_edges,
                quit_at,
                policy_at,
                watch_at,
                skip_at,
                volume_at,
                touch_at,
                touch_shown,
                ..
            } = &mut *feed;
            let mut sink = Sink {
                inputs: edges,
                volume: volume_edges,
                at,
            };
            let at = pos.map(f64::from);
            let lane = |held| touch_at.as_ref().and_then(|c| c.lane_at(pos, held));
            let (taken, touch) = match phase {
                PointerPhase::Down => {
                    let places = Places {
                        volume: *volume_at,
                        quit: *quit_at,
                        policy: *policy_at,
                        watch: watch_at,
                        skip: *skip_at,
                    };
                    let press = Press {
                        pos: at,
                        primary: true,
                        finger,
                    };
                    let landed = pointers.down(id, press, &places, || lane(None), &mut sink);
                    (landed.taken, landed.touch)
                }
                PointerPhase::Move => (
                    pointers.moved(id, at, |old| lane(Some(old)), &mut sink),
                    false,
                ),
                PointerPhase::Up | PointerPhase::Cancel => {
                    let cancel = phase == PointerPhase::Cancel;
                    (pointers.up(id, at, cancel, &mut sink), false)
                }
                _ => (false, false),
            };
            if touch {
                *touch_shown = true;
            }
            (taken || (finger && touch_at.is_some()), touch)
        };
        if touch {
            self.ui.set_source(ddi_ui::controller_hints::Source::Touch);
        }
        taken
    }

    /// The window lost the focus or was hidden: every pointer on the play
    /// lets go of what it holds (each lane, the quit button, the policy
    /// label released, a drag on the volume ended where it last was), as
    /// the web's page does on `blur` and when hidden (no touch's end may
    /// come to a window without the focus).
    pub fn release_touches(&mut self) {
        let at = self.play_input_time();
        let mut feed = self.play.feed.borrow_mut();
        let crate::play::Feed {
            pointers,
            edges,
            volume_edges,
            ..
        } = &mut *feed;
        pointers.release_all(&mut ddi_shell::play_pointers::Sink {
            inputs: edges,
            volume: volume_edges,
            at,
        });
    }

    fn set_native_cursor(&mut self, cursor: Cursor) {
        if self.window().is_none() {
            return;
        }
        let custom = cursor == Cursor::Hidden;
        if custom != self.custom_cursor_hidden {
            // Avoid winit's invisible GIF on macOS (ImageIO can crash on it).
            // Balance AppKit's hide count on leave, blur and style changes.
            #[cfg(target_os = "macos")]
            if custom {
                objc2_app_kit::NSCursor::hide();
            } else {
                objc2_app_kit::NSCursor::unhide();
            }
            self.custom_cursor_hidden = custom;
            crate::os::set_pointer_hidden(custom);
        }
        if let Some(s) = self.window() {
            #[cfg(not(target_os = "macos"))]
            s.window.set_cursor_visible(!custom && !self.pointer_hidden);
            s.window.set_cursor(match cursor {
                Cursor::Hidden | Cursor::Default => CursorIcon::Default,
                Cursor::Pointer => CursorIcon::Pointer,
                Cursor::Text => CursorIcon::Text,
                Cursor::Grab => CursorIcon::Grab,
                Cursor::Grabbing => CursorIcon::Grabbing,
            });
        }
        #[cfg(target_os = "macos")]
        if !custom && self.pointer_hidden {
            objc2_app_kit::NSCursor::setHiddenUntilMouseMoves(true);
        }
    }

    /// The mouse pointer hidden on a key's or a pad's press, shown again
    /// when the mouse moves (the quit button keeps its moment).
    fn hide_pointer(&mut self, hide: bool) {
        if self.pointer_hidden == hide {
            return;
        }
        self.pointer_hidden = hide;
        // On macOS AppKit hides it until the mouse moves: winit's invisible
        // cursor is made from a GIF that ImageIO on macOS 27 fails to read
        // (a bus error in `IIO_Reader_GIF::parse`).
        #[cfg(target_os = "macos")]
        if hide {
            objc2_app_kit::NSCursor::setHiddenUntilMouseMoves(true);
        }
        #[cfg(not(target_os = "macos"))]
        if let Some(s) = self.window() {
            s.window
                .set_cursor_visible(!hide && !self.custom_cursor_hidden);
        }
    }

    /// Play mode follows the play: a play starts in a poll, and ends in a
    /// frame (`Host::draw_play`) or a poll.
    pub fn sync_play_mode(&mut self) {
        let now = self.play.playing();
        if now != self.play_on {
            self.play_on = now;
            self.play_mode(now);
        }
    }

    /// Whether play mode is on (the play's keys read, its presentation).
    pub fn play_mode_on(&self) -> bool {
        self.play_on
    }

    /// A play starts (`true`) or ends: its keys are read, previews stop,
    /// frames go out with the least latency the surface has (D6: Mailbox
    /// where there is one, else Fifo, one frame in flight).
    fn play_mode(&mut self, on: bool) {
        self.input.keyboard.enabled = on;
        // Keys from before are not the play's (nor the menus' after it).
        ddi_platform::InputSource::poll(&mut self.input.keyboard, &mut Vec::new());
        if on {
            self.sound.borrow_mut().pause();
            // The play's surface is not the UI's (`Shell::pointer`): the
            // mouse leaves the menus, which drop their hover and the
            // pointer's look with it, and meet it again after the play.
            self.send(UiEvent::Pointer(PointerEvent {
                id: MOUSE,
                kind: PointerKind::Mouse,
                phase: PointerPhase::Leave,
                pos: self.cursor,
                buttons: self.buttons,
                modifiers: self.modifiers,
                time: self.now_ms(),
            }));
        }
        let link = self
            .target
            .as_ref()
            .and_then(Target::window)
            .and_then(|s| s.link.as_ref());
        if let Some(l) = link {
            l.run(on);
        }
        if on {
            self.pacer.restart();
            if let Some(r) = &mut self.pacing_report {
                r.hint = self.play.refresh_hint;
                r.link = link.map(|l| l.name());
            }
        } else if let Some(text) = self.pacing_text() {
            println!("{text}");
            if let Some(r) = &mut self.pacing_report {
                *r = r.fresh();
            }
        }
        self.present_mode(on);
    }

    /// The surface's present mode: in play, the least latency the
    /// surface has with blocking frames (D6: Mailbox where there is one,
    /// else Fifo), Fifo with late pacing (it paces against the
    /// refreshes), the pacer's frames in flight (`--in-flight`, two with a
    /// display link, one elsewhere); in menus AutoVsync, two.
    ///
    /// `--pacing-report` keeps Fifo for every column, so they differ only
    /// in pacing and frames in flight (Mailbox shows a frame up to a
    /// refresh sooner, which moves the notes about half a period against
    /// Fifo's); a switch of frames in flight configures the surface again.
    fn present_mode(&mut self, play: bool) {
        let fifo = self.pacer.mode() == pacing::Mode::Late || self.pacing_report.is_some();
        let in_flight = self.pacer.in_flight();
        let Some(s) = self.window_mut() else {
            return;
        };
        let (mode, latency) = if !play {
            (wgpu::PresentMode::AutoVsync, 2)
        } else if !fifo && s.modes.contains(&wgpu::PresentMode::Mailbox) {
            (wgpu::PresentMode::Mailbox, in_flight)
        } else {
            (wgpu::PresentMode::Fifo, in_flight)
        };
        if (
            s.config.present_mode,
            s.config.desired_maximum_frame_latency,
        ) == (mode, latency)
        {
            return;
        }
        s.config.present_mode = mode;
        s.config.desired_maximum_frame_latency = latency;
        s.surface.configure(&s.gpu.device, &s.config);
    }

    /// When the play's next frame starts: `--pacing-report` sets the
    /// pacing this moment runs in first.
    fn pace(&mut self) -> Next {
        self.feed_link();
        let now = crate::clock::now().0;
        if let Some(r) = &mut self.pacing_report
            && r.choose(now, &mut self.pacer)
        {
            self.present_mode(true);
        }
        self.pacer.next(now)
    }

    /// The display link's last refresh, to the pacer.
    fn feed_link(&mut self) {
        if let Some(t) = self
            .window()
            .and_then(|s| s.link.as_ref())
            .and_then(|l| l.latest())
        {
            self.pacer.refresh(t.at, t.target);
        }
    }

    /// `--pacing-report`'s text for the play so far, if it drew frames.
    pub fn pacing_text(&self) -> Option<String> {
        let r = self.pacing_report.as_ref().filter(|r| !r.is_empty())?;
        let modes = self.window().map_or(String::new(), |s| {
            let mailbox = if s.modes.contains(&wgpu::PresentMode::Mailbox) {
                " (block alone uses Mailbox here)"
            } else {
                ""
            };
            format!(" · {} · every column on Fifo{mailbox}", self.play.graphics)
        });
        let every = r
            .alternate
            .filter(|_| r.columns.len() > 1)
            .map_or(String::new(), |e| format!(" · alternating every {e} s"));
        Some(r.text(&format!(
            "{}{modes}{every}",
            self.play.last_played.as_deref().unwrap_or("a play")
        )))
    }
}

impl Default for Shell {
    fn default() -> Shell {
        Shell::new()
    }
}

/// Where the IME's candidate window goes: the caret, logical pixels.
impl ApplicationHandler for Shell {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.target.is_some() {
            return;
        }
        crate::start_log::mark("the loop's first resume: the window is made");
        if let Err(e) = crate::start_log::span("window and its GPU ready", || self.open(event_loop))
        {
            self.error = Some(e);
            event_loop.exit();
        }
        // After the app is up: keys' own times (macOS), and ⌘Q and the
        // Dock's Quit quitting as the start menu's Quit does.
        self.input.monitored = crate::start_log::span(
            "keys' own times and Quit routed",
            crate::keyboard::monitor::install,
        );
        crate::quit::route();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let to_logical = |p: winit::dpi::PhysicalPosition<f64>, scale: f64| {
            let l = p.to_logical::<f32>(scale);
            [l.x, l.y]
        };
        match event {
            WindowEvent::CloseRequested => {
                self.close_requested();
                if self.quitting && self.may_exit() {
                    self.exit(event_loop);
                }
            }
            WindowEvent::Resized(_) => self.resized(),
            WindowEvent::Moved(p) => {
                window_log(|| format!("moved: outer {p:?}"));
                self.note_window();
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.scale = scale_factor;
                self.resized();
            }
            WindowEvent::Focused(f) => {
                window_log(|| format!("focused {f}"));
                if f {
                    crate::start_log::once("window focused");
                }
                self.has_focus = f;
                self.focused(f);
            }
            WindowEvent::Occluded(o) => {
                window_log(|| format!("occluded {o}"));
                self.gaps.occluded(o);
                if self.frames > 0 {
                    // Each change once frames are drawn (a Space switch,
                    // fullscreen's transition).
                    if crate::start_log::early() {
                        crate::start_log::mark(if o {
                            "window occluded"
                        } else {
                            "window shown again"
                        });
                    }
                } else {
                    crate::start_log::once(if o {
                        "window occluded"
                    } else {
                        "window shown (not occluded)"
                    });
                }
                // A play stops when its window stays hidden, as the web's
                // does with its page (its frames stop); a moment hidden
                // (a fullscreen Space's transition) does not stop it.
                if o {
                    // No lift comes to a hidden window (the web's page
                    // lets go on `visibilitychange` alike).
                    self.release_touches();
                }
                if o && self.play.playing() {
                    self.hidden.hide(Instant::now());
                } else if !o {
                    if !self.said_shown
                        && crate::start_log::early()
                        && let Some(w) = self.window()
                    {
                        crate::start_log::mark(&format!(
                            "the window's state as shown: {}",
                            window_os::state(&w.window)
                        ));
                    }
                    self.shown();
                    // The frame at once (prepared meanwhile), not at the
                    // next try.
                    self.retry_at = None;
                    self.said_shown = true;
                }
                if o != self.occluded {
                    crate::online::set_hidden(o);
                }
                self.occluded = o;
                self.pending = false;
                self.last = None;
            }
            WindowEvent::ModifiersChanged(m) => {
                let s = m.state();
                self.modifiers = Modifiers {
                    shift: s.shift_key(),
                    ctrl: s.control_key(),
                    alt: s.alt_key(),
                    meta: s.super_key(),
                };
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.hide_pointer(false);
                self.cursor = to_logical(position, self.scale);
                self.pointer_over_play();
                // A drag along the play's music volume.
                if self.play_pointer(PointerPhase::Move, self.cursor) {
                    return;
                }
                self.pointer(MOUSE, PointerKind::Mouse, PointerPhase::Move, self.cursor);
            }
            WindowEvent::CursorLeft { .. } => {
                self.pointer(MOUSE, PointerKind::Mouse, PointerPhase::Leave, self.cursor)
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let bit = match button {
                    MouseButton::Left => buttons::PRIMARY,
                    MouseButton::Right => buttons::SECONDARY,
                    MouseButton::Middle => buttons::MIDDLE,
                    _ => 0,
                };
                let phase = match state {
                    ElementState::Pressed => {
                        self.buttons |= bit;
                        PointerPhase::Down
                    }
                    ElementState::Released => {
                        self.buttons &= !bit;
                        PointerPhase::Up
                    }
                };
                // Only the primary button presses (other buttons change
                // what is held, as the DOM's `pointermove` would say).
                if bit == buttons::PRIMARY {
                    if self.play_pointer(phase, self.cursor) {
                        return;
                    }
                    self.pointer(MOUSE, PointerKind::Mouse, phase, self.cursor);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // A play's surface is not the UI's (`Shell::pointer`).
                if self.play.playing() {
                    return;
                }
                // winit's positive y scrolls up; the DOM's down. Lines are
                // a wheel's notches (or fractions of one: Windows'
                // precision touchpads, X11's smooth scrolling); pixels
                // come from precise devices only (macOS's trackpads and
                // Magic Mouse, Wayland's touchpads), whose stream the UI
                // follows one for one (`ddi_ui::gesture::WheelStream`).
                // Its phases are not needed: a stream ends when its
                // events stop, momentum included.
                let (delta, source) = match delta {
                    MouseScrollDelta::LineDelta(x, y) => (
                        wheel_pixels(
                            [-x * LINES_PER_NOTCH, -y * LINES_PER_NOTCH],
                            DeltaMode::Line,
                            [0.0; 2],
                        ),
                        WheelSource::Lines,
                    ),
                    MouseScrollDelta::PixelDelta(p) => {
                        let l = p.to_logical::<f32>(self.scale);
                        ([-l.x, -l.y], WheelSource::Precise)
                    }
                };
                self.send(UiEvent::Wheel(WheelEvent {
                    pos: self.cursor,
                    delta,
                    source,
                    modifiers: self.modifiers,
                    time: self.now_ms(),
                }));
            }
            WindowEvent::Touch(t) => {
                let phase = match t.phase {
                    TouchPhase::Started => PointerPhase::Down,
                    TouchPhase::Moved => PointerPhase::Move,
                    TouchPhase::Ended => PointerPhase::Up,
                    TouchPhase::Cancelled => PointerPhase::Cancel,
                };
                let pos = to_logical(t.location, self.scale);
                let _ = self.touch(t.id, phase, pos);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let down = event.state == ElementState::Pressed;
                let code = crate::keys::code(event.physical_key);
                // The OS's own time where it said (macOS), else now.
                let time = self.input.key_time(event.physical_key, down, event.repeat);
                self.input.keyboard.key(&code, down, event.repeat, time);
                if down {
                    self.hide_pointer(true);
                }
                // A play's keys are its own (`crate::play`): not the
                // menus' under it, which still show what was played with.
                if self.play.playing() {
                    if down && !event.repeat {
                        self.ui
                            .set_source(ddi_ui::controller_hints::Source::Keyboard);
                        // A scene's play leaves at once.
                        if code == "Escape" && self.play.framed() {
                            self.play.back_from_scene();
                        }
                    }
                    return;
                }
                // The system's fullscreen key, in the menus (a play's
                // keys are its own: Dancing☆Onigiri's twelve play on the
                // F keys), but never while a control is being bound.
                let key = crate::keys::key(&event.logical_key);
                if down
                    && !self.ui.notices_wait()
                    && window_state::is_fullscreen_key(
                        &code,
                        &key,
                        self.modifiers,
                        cfg!(target_os = "macos"),
                    )
                {
                    if !event.repeat {
                        self.toggle_fullscreen();
                    }
                    return;
                }
                // A key pressed under the loader: nothing of it later.
                let waiting = self.loader.as_ref().is_some_and(crate::boot::Loader::waiting);
                if !crate::boot::key_passes(&mut self.under_loader, waiting, &code, down, event.repeat)
                {
                    return;
                }
                // Whether a field was typed into before this key: a key
                // that opens one (`/` for search) does not type itself.
                let was_typing = self.typing;
                self.send(UiEvent::Key(KeyEvent {
                    code,
                    key,
                    down,
                    repeat: event.repeat,
                    modifiers: self.modifiers,
                    composing: self.preedit,
                    time: time.0 * 1000.0,
                }));
                // A key's text is typed unless a composition is showing:
                // winit sends no `KeyboardInput` for keys an IME takes
                // (macOS's `interpretKeyEvents`, Windows' `WM_IME_*`, X11's
                // and Wayland's text input), and macOS inserts text that
                // never went through marked text (Latin with a Japanese
                // input source, a dead key's result) only as this `text`,
                // not as `Ime::Commit`. Control characters are dropped by
                // the field.
                if types_text(down, was_typing, self.typing, self.preedit, self.modifiers)
                    && let Some(text) = event.text
                {
                    self.send(UiEvent::Text(TextEvent::Commit(text.to_string())));
                }
            }
            WindowEvent::Ime(ime) => match ime {
                Ime::Enabled => {}
                // Not the end of typing: Windows sends it at every
                // `WM_IME_ENDCOMPOSITION` (each committed word), macOS when
                // the input source changes (英数). Only what it showed goes.
                Ime::Disabled => {
                    if std::mem::take(&mut self.preedit) {
                        self.send(UiEvent::Text(TextEvent::Preedit {
                            text: String::new(),
                            cursor: None,
                        }));
                    }
                }
                Ime::Preedit(text, cursor) => {
                    self.preedit = !text.is_empty();
                    self.send(UiEvent::Text(TextEvent::Preedit { text, cursor }));
                }
                Ime::Commit(text) => {
                    self.preedit = false;
                    self.send(UiEvent::Text(TextEvent::Commit(text)));
                }
            },
            WindowEvent::RedrawRequested => self.redraw(),
            _ => {}
        }
        self.ask();
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let started = Instant::now();
        // No field is typed into: the system's text input, awake again
        // (the window became the key one), is put to rest, so that it
        // shows no hint of its own over a menu or a play
        // (`window_os::quiet_text_input`). Looked at once a second at
        // most (and as the window gets the focus back), whatever it
        // found; its rest said once until a field is typed into again,
        // should the system report it current after each rest.
        if !self.typing
            && self
                .text_rested
                .is_none_or(|at| started.duration_since(at) >= TEXT_REST_EVERY)
        {
            self.text_rested = Some(started);
            let rested = self
                .window()
                .is_some_and(|s| window_os::quiet_text_input(&s.window));
            if rested && !std::mem::replace(&mut self.text_rest_said, true) {
                ddi_log::debug!(
                    target: "ddi::window",
                    "the system's text input put to rest: no field is typed into"
                );
            }
        }
        // A window not reported shown some seconds after it was made: said
        // once, with its state (round DS-A).
        if self.said_shown || self.frames > 0 {
            self.unshown_since = None;
        } else if let Some(at) = self.unshown_since
            && at.elapsed() >= UNSHOWN_SAY
        {
            self.unshown_since = None;
            if let Some(s) = self.window() {
                let line = format!(
                    "the window not shown {:.1} s after it was made: {}",
                    UNSHOWN_SAY.as_secs_f64(),
                    window_os::state(&s.window)
                );
                crate::start_log::mark(&line);
                window_log(|| line.clone());
            }
        }
        self.turn(event_loop);
        let ms = crate::start_log::end("turn of the loop", started);
        self.gaps.turn(ms);
        self.note_start();
    }
}

impl Shell {
    /// A turn of the loop, between its events and its sleep
    /// ([`ApplicationHandler::about_to_wait`]).
    fn turn(&mut self, event_loop: &ActiveEventLoop) {
        use crate::start_log::part;
        part("app menu", || {
            crate::app_menu::follow_language();
            // The app menu's Settings… (⌘,): enabled where the screen up
            // may open them, carried out as the screen's own button would
            // (asked only where there is an app menu).
            #[cfg(target_os = "macos")]
            crate::app_menu::settings_enabled(self.ui.settings_available());
        });
        if crate::app_menu::settings_asked() && self.ui.open_settings(true) {
            let out = self.ui.take_requests();
            self.run(out);
            self.ask();
        }
        if crate::quit::asked() {
            self.close_requested();
        }
        if self.quitting && self.may_exit() {
            self.exit(event_loop);
            return;
        }
        if self
            .lose_device_after
            .is_some_and(|t| self.start.elapsed().as_secs_f64() >= t)
        {
            self.lose_device_after = None;
            self.lose_device();
        }
        part("device polled", || self.recover_device());
        let wake = self.poll_once();
        // The window's display and the sound device looked at again: a
        // window's alone (offscreen, the frames run on a fixed clock with
        // no device to change under them).
        let watch_at = crate::start_log::part("devices looked at", || self.watch_devices());
        if let Some(limit) = self.quit_after {
            if self.start.elapsed().as_secs_f64() >= limit {
                self.request_quit();
                if self.may_exit() {
                    self.exit(event_loop);
                } else {
                    event_loop.set_control_flow(ControlFlow::WaitUntil(
                        Instant::now() + std::time::Duration::from_millis(50),
                    ));
                }
                return;
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + std::time::Duration::from_millis(100),
            ));
        } else if let Some(at) = self.retry_at {
            event_loop.set_control_flow(ControlFlow::WaitUntil(at));
        } else if self.window().is_some_and(|s| s.gpu.loading()) {
            // Images are decoding on other threads: looked for shortly
            // (only while they are).
            event_loop.set_control_flow(ControlFlow::WaitUntil(
                Instant::now() + std::time::Duration::from_millis(8),
            ));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
        // The prompt waiting for the play's sound: looked at again soon.
        let sound_at = self
            .play
            .wants_poll()
            .then(|| Instant::now() + std::time::Duration::from_millis(15));
        let rework_at = self.songs.as_ref().and_then(|s| s.rework_due());
        // A room left with its socket down is told once it is back
        // (review 2026-11-22, room-client 4), looked at again soon.
        let leaving_at = crate::online::drive_leaving()
            .then(|| Instant::now() + std::time::Duration::from_millis(100));
        let window_at = crate::start_log::part("window's place kept", || self.write_window(false));
        let restore_at = part("window's restore", || self.drive_restore());
        let after_at = crate::start_log::part("after the loader", || self.after_loader());
        if let Some(at) = wake
            .into_iter()
            .chain(watch_at)
            .chain(window_at)
            .chain(restore_at)
            .chain(after_at)
            .chain(sound_at)
            .chain(rework_at)
            .chain(leaving_at)
            .min()
        {
            match event_loop.control_flow() {
                ControlFlow::WaitUntil(t) if t <= at => {}
                ControlFlow::Poll => {}
                _ => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            }
        }
        let field = part("frames wanted", || {
            self.loaded |= self.window_mut().is_some_and(|s| s.gpu.images_ready());
            self.window().is_some_and(|s| {
                s.gpu.field.animating()
                    || s.gpu.stills_pending()
                    || s.gpu.movie.busy()
                    || s.gpu.editor.busy()
            }) || self.play.playing()
        });
        if self.play.playing() && !self.occluded {
            match self.pace() {
                // Blocking frames come one after another (each waits for
                // the display in `get_current_texture`).
                Next::Now if self.quit_after.is_none() => {
                    event_loop.set_control_flow(ControlFlow::Poll);
                }
                Next::Now => {}
                // Late pacing sleeps until the frame's start.
                Next::At(t) => {
                    let at = crate::clock::epoch() + std::time::Duration::from_secs_f64(t);
                    match event_loop.control_flow() {
                        ControlFlow::WaitUntil(w) if w <= at => {}
                        _ => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
                    }
                }
            }
        }
        // A room's stage while the window is hidden: judged on without
        // frames (round P1b), every tenth of a second; and its prompt,
        // which starts the play by itself once the room starts the stage
        // the player readied for (the maintainer, 2026-11-17); and the
        // room's audience's page, whose seat is run on the same steps
        // (round Y3: its socket read, a stage's song readied).
        let audience = self.occluded
            && !self.play.prompts_unseen()
            && self.ui.layers().iter().any(|l| l.name == "audience");
        if self.occluded && (self.play.plays_on_unseen() || self.play.prompts_unseen() || audience)
        {
            if let Some(env) = self.theme.as_ref().map(|(e, _)| e.clone()) {
                let now = crate::clock::now();
                WALL_ORIGIN.with(|o| {
                    o.borrow_mut()
                        .frame(&mut self.ui, now.0, crate::clock::now_ms());
                });
                let rate = self.sound.borrow().audio.sample_rate();
                let dev = self.target.as_ref().map(Target::device);
                self.play.step_unseen(now, &mut self.ui, &env, dev, rate);
                if audience {
                    self.ui.step_unseen();
                }
                self.sync_play_mode();
                let r = self.ui.take_requests();
                self.run(r);
            }
            let at = Instant::now() + UNSEEN_STEP;
            match event_loop.control_flow() {
                ControlFlow::WaitUntil(t) if t <= at => {}
                ControlFlow::Poll => {}
                _ => event_loop.set_control_flow(ControlFlow::WaitUntil(at)),
            }
        }
        if self.occluded || !(self.ui.needs_redraw() || self.loaded || field) {
            // Idle: the next frame starts its clock afresh.
            self.last = None;
            part("screens' wake", || self.wake_ui(event_loop));
        }
        part("frame asked for", || self.ask());
    }
}

/// A UI running the theme's screens on sample data, `first` on top: song
/// select under it, at the theme's design. Desktop has no system setting
/// for reduced motion: motion is reduced only when the settings say so.
pub fn theme_ui(first: &str, fold: FoldFn) -> (Ui, ThemeEnv, Rc<ddi_theme::Infinito>) {
    theme_ui_with(first, fold, None, true)
}

/// [`theme_ui`]; with `sound`, song select's previews play; with `quit`,
/// the start menu offers Quit.
pub fn theme_ui_with(
    first: &str,
    fold: FoldFn,
    sound: Option<SharedPlayer>,
    quit: bool,
) -> (Ui, ThemeEnv, Rc<ddi_theme::Infinito>) {
    let (mut ui, env, look) = theme_base(fold);
    let changed = sample::motion_change(&env, || false);
    let select = match &sound {
        Some(sound) => sample_select(&env, sound.clone()),
        None => sample::select_screen(&env, Some(changed.clone())),
    };
    if let Some(sound) = sound {
        ui.push(title_screen(&env, sound, None, quit));
    } else {
        ui.push(sample::start_screen(&env, quit));
    }
    if !matches!(first, "start" | "multiplayer" | "room" | "experimental") {
        ui.push(select);
    }
    push_multiplayer(&mut ui, &env, first, None, None);
    match first {
        "results" => ui.push(sample::results_screen(&env)),
        "options" => ui.push(sample::options_screen(&env, Some(changed))),
        "credits" => ui.push(credits_screen(&env, None, None)),
        "calibration" => ui.push(sample::calibration_screen(&env)),
        "experimental" => ui.push(experimental_screen(&env)),
        _ => {}
    }
    (ui, env, look)
}

/// The theme's song select on the library on disk (`first`: `select`,
/// or `options` over it), its previews from `sound`.
pub fn library_ui(
    first: &str,
    fold: FoldFn,
    sound: SharedPlayer,
    songs: &Rc<crate::songs::Songs>,
) -> (Ui, ThemeEnv, Rc<ddi_theme::Infinito>) {
    library_ui_with(first, fold, sound, songs, true)
}

/// [`library_ui`]; with `quit`, the start menu offers Quit.
fn library_ui_with(
    first: &str,
    fold: FoldFn,
    sound: SharedPlayer,
    songs: &Rc<crate::songs::Songs>,
    quit: bool,
) -> (Ui, ThemeEnv, Rc<ddi_theme::Infinito>) {
    let (mut ui, env, look) = theme_base(fold);
    ui.push(title_screen(&env, sound.clone(), Some(songs.clone()), quit));
    if !push_multiplayer(&mut ui, &env, first, Some(songs), Some(sound.clone()))
        && first != "start"
        && first != "options"
        && first != "announcer"
        && first != "experimental"
        && first != "history"
    {
        ui.push(crate::songs::screen(&env, songs, Some(sound.clone())));
        // `--shared`: the share's song select over the library's.
        if songs.shared() {
            ui.push(crate::songs::shared_screen(
                &env,
                songs,
                Some(sound.clone()),
            ));
        }
    }
    if first == "options" {
        let (screen, shared) = crate::options::screen(&env, Some(sound), Some(songs.clone()));
        *songs.options.borrow_mut() = Some(shared);
        ui.push(screen);
    } else if first == "announcer" {
        let studio = crate::studio::Studio::new(&env, sound, songs.play.clone(), None);
        ui.push(studio.screen());
        *songs.studio.borrow_mut() = Some(studio);
    } else if first == "experimental" {
        ui.push(experimental_screen(&env));
    } else if first == "history"
        && let Some(screen) = crate::play_history::screen(&env, songs, Some(sound), true)
    {
        // The play history in song select's place, as song select's H
        // opens it: its Back song select.
        ui.push(screen);
    }
    (ui, env, look)
}

/// `--screen experimental`: the experimental settings
/// (`ddi_ui::screens::experimental`; plan `ui-levels`, stage 4)
/// on the stored settings, over the start menu, with the cache folder's
/// (`crate::cache`); Back closes it.
pub fn experimental_screen(
    env: &ThemeEnv,
) -> theme_screens::page::FedPage<theme_screens::experimental::Model> {
    theme_screens::experimental::screen(
        env,
        theme_screens::experimental::stored(),
        Rc::new(|cx| cx.close(true)),
        Some(Rc::new(crate::cache::DesktopCache)),
        Some(Rc::new(crate::logging::Host)),
    )
}

/// `--screen multiplayer|room` (and `--join`): the multiplayer home, the
/// practice room or `--join`'s invite page over it, on `songs` (the
/// library; the sample songs without one). Whether `first` is one of
/// them.
fn push_multiplayer(
    ui: &mut Ui,
    env: &ThemeEnv,
    first: &str,
    songs: Option<&Rc<crate::songs::Songs>>,
    sound: Option<SharedPlayer>,
) -> bool {
    if !matches!(first, "multiplayer" | "room") {
        return false;
    }
    let songs = songs.cloned();
    ui.push(crate::room::home(env, songs.clone(), sound.clone()));
    if first == "room" {
        ui.push(crate::room::room_screen(env, songs, sound));
    } else if let Some(invite) = crate::online::take_join() {
        ui.push(crate::room::invite(env, invite, songs, sound));
    }
    true
}

/// The screens that open on the library on disk ([`opens_on_library`]).
pub const LIBRARY_SCREENS: [&str; 8] = [
    "start",
    "select",
    "options",
    "announcer",
    "multiplayer",
    "room",
    "experimental",
    "history",
];

/// Whether `--screen` `screen` opens on the library on disk: one of
/// [`LIBRARY_SCREENS`], unless `--sample` asks for the sample data (the
/// announcer studio and the play history always do; the rest open on the
/// sample songs).
pub fn opens_on_library(screen: &str, sample: bool) -> bool {
    LIBRARY_SCREENS.contains(&screen) && (!sample || matches!(screen, "announcer" | "history"))
}

/// The system's languages, best first (`sys-locale`: macOS's preferred
/// languages, Windows' user interface languages, Linux's `LANGUAGE`,
/// `LC_ALL`, `LC_MESSAGES` and `LANG`); TESTING: `DDI_SYSTEM_LANGUAGES`
/// (tags separated by commas, `ja-JP,en-US`) stands for them, so a run
/// or a test is a system in another language without changing the
/// machine's.
pub fn system_languages() -> Vec<String> {
    match std::env::var("DDI_SYSTEM_LANGUAGES") {
        Ok(tags) => tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
            .collect(),
        Err(_) => sys_locale::get_locales().collect(),
    }
}

/// The system's reduced motion read again (round PX-M: at the start, as
/// the window gets the focus back, as Settings opens) and told to the
/// screens' and plays' shared code (`ddi_ui::state::settings::
/// set_system_motion`): `None` where it cannot be asked
/// ([`crate::os::system_reduces_motion`]). TESTING:
/// `DDI_SYSTEM_REDUCED_MOTION` (`on`, `off`, `unknown`) stands for it;
/// a run that is not the player's own (a test, an example, a tool) asks
/// no system without it, so that none depends on the machine's setting.
/// Whether it changed.
pub fn read_system_motion() -> bool {
    let given = std::env::var("DDI_SYSTEM_REDUCED_MOTION").ok();
    let read = system_motion_from(
        given.as_deref(),
        crate::paths::is_players_run(),
        crate::os::system_reduces_motion,
    );
    ddi_ui::state::settings::set_system_motion(read)
}

/// [`read_system_motion`]'s rule: what the testing variable gives
/// (`on`, `off`, anything else unknown), else the system's own in the
/// player's run alone (`ask` called only then).
fn system_motion_from(
    given: Option<&str>,
    players_run: bool,
    ask: impl FnOnce() -> Option<bool>,
) -> Option<bool> {
    match given {
        Some("on") => Some(true),
        Some("off") => Some(false),
        Some(_) => None,
        None if players_run => ask(),
        None => None,
    }
}

/// What Settings' As the system says of the system now (as last read).
pub fn system_motion() -> ddi_ui::screens::options_model::SystemMotion {
    ddi_ui::state::settings::system_motion().into()
}

/// The theme's look, its environment (motion reduced as the settings
/// and the system say) and a UI for its screens.
fn theme_base(fold: FoldFn) -> (Ui, ThemeEnv, Rc<ddi_theme::Infinito>) {
    let look = Rc::new(crate::start_log::span(
        "theme's look made",
        ddi_theme::Infinito::new,
    ));
    let mut env = ThemeEnv::new(look.clone(), fold);
    env.platform = theme_screens::data::Platform::Desktop;
    let settings = ddi_ui::state::settings::Settings::load();
    // The UI's language: the settings' choice, else the system's.
    ddi_l10n::set_system_languages(system_languages());
    settings.choose_language();
    read_system_motion();
    env.follow_motion(
        settings.reduced_motion,
        ddi_ui::state::settings::system_motion().unwrap_or(false),
    );
    env.follow_cursor(&settings);
    let mut ui = Ui::new(theme_screens::DESIGN, TextMode::Own, false);
    ui.set_focus_ring(false);
    // The window's run: the screens come in once the loader has them
    // ready (`crate::boot`).
    ui.hold_entrances(crate::boot::window_run());
    // Ctrl and the comma open Settings on Windows and Linux; on macOS the
    // app menu's Settings… has ⌘, (`crate::app_menu`), the window none.
    #[cfg(not(target_os = "macos"))]
    ui.set_settings_key(ddi_ui::SettingsKey::Ctrl);
    // The menus' controller bindings (Options gives the UI its edits).
    ui.set_controls(settings.controls, settings.controller_styles);
    (ui, env, look)
}

/// Skins' SVGs drawn for the window's display (moved to another, the next
/// skin loaded is drawn for that one).
fn screen_height(window: &Window) {
    if let Some(m) = window.current_monitor() {
        crate::play::skins::set_screen_height(m.size().height);
    }
}

/// `DDI_WINDOW_LOG=1`: what the window was told and what it said, on
/// stderr with the host clock's seconds (for runs by hand: nobody sees a
/// window in the tests). Nothing otherwise.
fn window_log(line: impl FnOnce() -> String) {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    if *ON.get_or_init(|| std::env::var("DDI_WINDOW_LOG").is_ok_and(|v| v == "1")) {
        eprintln!("[window {:9.3}] {}", crate::clock::now().0, line());
    }
}

/// What the window says of its fullscreen, its Space and its frame.
/// The restore's signals in words, for the start's timeline.
fn said_signals(s: &window_state::restore::Signals) -> String {
    format!(
        "focused {}, in view {}, on the active Space {}, fullscreen {}{}",
        s.focused,
        s.visible,
        s.on_space,
        s.fullscreen,
        if s.playing { ", a play on" } else { "" }
    )
}

fn window_said(w: &Window) -> String {
    format!(
        "fullscreen {} (winit {:?}), on the active Space {}, maximized {}, minimized {:?}, inner {:?}, outer {:?}",
        window_os::is_fullscreen(w),
        w.fullscreen().is_some(),
        window_os::on_active_space(w),
        w.is_maximized(),
        w.is_minimized(),
        w.inner_size(),
        w.outer_position().ok(),
    )
}

/// A display as `crate::window_state` reads it.
fn display_of(m: &winit::monitor::MonitorHandle) -> window_state::Display {
    window_state::Display {
        name: m.name(),
        position: m.position().into(),
        size: m.size().into(),
        scale: m.scale_factor(),
    }
}

/// The window's display as the offsets' profile names it (D6, AGENTS.md):
/// `display:<monitor name>:<w>x<h>@<scale>`, the refresh rate left out
/// (variable-rate panels change it).
fn display_fingerprint(window: &Window) -> Option<ddi_platform::DeviceFingerprint> {
    let m = window.current_monitor()?;
    // A monitor the system names not is `display` in its id.
    let name = m.name();
    let size = m.size();
    let scale = m.scale_factor();
    Some(ddi_platform::DeviceFingerprint::new(
        ddi_platform::devices::desktop_display_id(name.as_deref(), size.width, size.height, scale),
        ddi_platform::DeviceFacts::Display {
            name,
            width: size.width,
            height: size.height,
            scale_percent: (scale * 100.0).round() as u32,
            refresh_hz: None,
        },
    ))
}

/// The window's display's refresh rate as the OS says it (Hz).
fn refresh_rate(window: &Window) -> Option<f64> {
    let mhz = window.current_monitor()?.refresh_rate_millihertz()?;
    (mhz > 0).then(|| f64::from(mhz) / 1000.0)
}

/// Whether a key's text is typed into the field: on a press, while a
/// field was already typed into before the key (the key that opens one,
/// `/` for search, does not type itself) and still is, with no
/// composition showing and no command held.
fn types_text(down: bool, was_typing: bool, typing: bool, preedit: bool, m: Modifiers) -> bool {
    down && was_typing && typing && !preedit && !m.command()
}

/// The desktop build's credits' roll, compiled in (`credits/roll-desktop.json`,
/// written by `xtask gen-credits`, round CR1b).
pub(crate) fn credits_roll() -> ddi_library::credits::CompiledRoll {
    theme_screens::credits::compiled(include_str!("../../../credits/roll-desktop.json"))
}

/// The credits' details (notices, licence texts, the crates), read at
/// run time beside the assets as the bundled songs' index is (not from
/// the working folder): the repository's `target/credits/` from its
/// `assets/` or from the assets a build staged in `target/<profile>/`
/// (a `cargo run`, a test), else a package's `assets/credits/`. Taken
/// by the screen only with its roll's key; where they are absent,
/// unreadable or another build's, one warning a run says how to make
/// them.
pub(crate) fn credits_details() -> Result<theme_screens::credits::Credits, String> {
    static WARNED: std::sync::Once = std::sync::Once::new();
    let assets = crate::images::assets();
    let key = credits_roll().key;
    // The first of them that is this build's; else why none is.
    let mut read = Err("absent".to_string());
    for p in [
        assets.join("../target/credits/credits-desktop.json"),
        assets.join("../../credits/credits-desktop.json"),
        assets.join("credits/credits-desktop.json"),
    ] {
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        match theme_screens::credits::parse(&text) {
            Ok(c) if c.roll_key == key => {
                read = Ok(c);
                break;
            }
            Ok(_) => read = Err("another build's".to_string()),
            // Fixed words only: the parser's own would quote the file.
            Err(_) => read = Err("unreadable".to_string()),
        }
    }
    if let Err(why) = &read {
        WARNED.call_once(|| {
            ddi_log::warn!(
                target: "ddi::credits",
                why = %why,
                "the credits' details are not this build's: run `cargo run -p xtask -- gen-credits`"
            );
        });
    }
    read
}

/// The credits' roll over its details ([`credits_details`]). A song's
/// Go to the song opens song select on it where the library is there
/// (`songs`), as the play history's does.
pub(crate) fn credits_screen(
    env: &ThemeEnv,
    songs: Option<Rc<crate::songs::Songs>>,
    sound: Option<SharedPlayer>,
) -> theme_screens::credits_roll::CreditsRoll {
    let feed: theme_screens::credits_roll::CreditsFeed =
        Rc::new(std::cell::RefCell::new(Some(credits_details())));
    let e = env.clone();
    let again = feed.clone();
    theme_screens::credits_roll::CreditsRoll::new(
        env.clone(),
        credits_roll(),
        feed,
        Rc::new(move |call, cx| {
            use theme_screens::credits_roll::CreditsCall;
            match call {
                CreditsCall::Leave => theme_screens::leave(&e, cx, true),
                CreditsCall::GoToSong { song, chart, style } => {
                    if let Some(songs) = &songs {
                        songs.go_to(&song, chart, None, &style);
                        cx.replace(crate::songs::screen(&e, songs, sound.clone()));
                    }
                }
                CreditsCall::FetchDetails => *again.borrow_mut() = Some(credits_details()),
            }
        }),
    )
}

/// Sample screens still obey the real preview's ownership rules.
fn sample_select(env: &ThemeEnv, sound: SharedPlayer) -> theme_screens::select::SelectScreen {
    let play_sound = sound.clone();
    let options_sound = sound.clone();
    let calls: ShellFn = Rc::new(move |call, cx| match call {
        SelectCall::Selected { song, .. } => sound.borrow_mut().select(song.as_deref()),
        SelectCall::Volume(volume) => sound.borrow_mut().set_volume(volume),
        SelectCall::Shown(true) => sound.borrow_mut().resume(),
        SelectCall::Shown(false) => sound.borrow_mut().pause(),
        SelectCall::Leave => {
            sound.borrow_mut().pause();
            cx.close(true);
        }
        _ => {}
    });
    theme_screens::select::SelectScreen::new(
        env.clone(),
        sample::select(),
        Some("some-things-must"),
        Rc::new(move |_, _, env, cx| {
            play_sound.borrow_mut().pause();
            cx.push(sample::results_screen(env));
        }),
        Rc::new(move |env, cx| {
            options_sound.borrow_mut().pause();
            cx.push(sample::options_screen(
                env,
                Some(sample::motion_change(env, || false)),
            ));
        }),
    )
    .with_shell(calls, SharedFeed::default())
}

/// The start menu; with `quit`, its Quit.
fn title_screen(
    env: &ThemeEnv,
    sound: SharedPlayer,
    songs: Option<Rc<crate::songs::Songs>>,
    quit: bool,
) -> theme_screens::start::StartScreen {
    let e = env.clone();
    theme_screens::start::StartScreen::new(
        env.clone(),
        quit,
        Rc::new(move |choice, cx| {
            use ddi_ui::state::sound_check::Next;
            use theme_screens::start::Choice;
            sound.borrow_mut().pause();
            // The sound output's check first, where it is asked for: it
            // goes on to the next screen itself (`Host::onward`).
            let checked = |next| {
                songs
                    .as_ref()
                    .is_some_and(|s| s.check_sound(&sound.borrow().audio, next))
            };
            match choice {
                Choice::Multiplayer if checked(Next::Multiplayer) => {}
                Choice::Singleplayer if checked(Next::Songs) => {}
                // The multiplayer home.
                Choice::Multiplayer => {
                    cx.push(crate::room::home(&e, songs.clone(), Some(sound.clone())));
                }
                Choice::Singleplayer => {
                    if let Some(songs) = &songs {
                        cx.push(crate::songs::screen(&e, songs, Some(sound.clone())));
                    } else {
                        cx.push(sample_select(&e, sound.clone()));
                    }
                }
                Choice::Options if songs.is_none() => {
                    cx.push(sample::options_screen(
                        &e,
                        Some(sample::motion_change(&e, || false)),
                    ));
                }
                Choice::Options => {
                    let (screen, shared) =
                        crate::options::screen(&e, Some(sound.clone()), songs.clone());
                    if let Some(songs) = &songs {
                        *songs.options.borrow_mut() = Some(shared);
                        songs.tell_options();
                    }
                    cx.push(screen);
                }
                Choice::Credits => {
                    cx.push(credits_screen(&e, songs.clone(), Some(sound.clone())))
                }
                Choice::Quit => cx.request(UiRequest::Quit),
            }
        }),
    )
    // The title in place from the window's first frame, its rain behind
    // it, as the web's loader shows them (`crate::boot`).
    .in_place(crate::boot::window_run())
}

impl Shell {
    /// The start's timeline (`DDI_START_LOG=1`, `crate::start_log`): the
    /// first frame, the first with all its images, the screens at rest,
    /// the library's first list, and "settled" once all of them are, with
    /// no skin, image or sound still loading for the screen up.
    fn note_start(&mut self) {
        use crate::start_log::once;
        if self.start_settled || !crate::start_log::on() {
            return;
        }
        if self.frames == 0 {
            return;
        }
        once(match self.target {
            Some(Target::Offscreen(_)) => "first frame drawn (offscreen)",
            _ => "first frame presented",
        });
        let images = self.target.as_ref().is_some_and(|t| !t.gpu().loading());
        if images {
            once("first frame drawn with every image it asked for");
        }
        let at_rest = self.ui.settled();
        if at_rest {
            once("screens at rest (no screen in a transition)");
        }
        let listed = match &self.songs {
            None => true,
            Some(s) => s
                .library
                .borrow()
                .as_ref()
                .is_some_and(|l| l.from_cache || !l.scanning),
        };
        let skin = !self
            .target
            .as_ref()
            .is_some_and(|t| t.gpu().field.reading());
        let sound = !self.sound.borrow().loading();
        if images && at_rest && listed && skin && sound {
            self.start_settled = true;
            once(
                "settled: the screen at rest with its images, the library listed, no skin or sound loading",
            );
        }
    }
}

/// Driving the shell with no window and no event loop, frame by frame on
/// a clock the caller runs (the README's video, `examples/screenshot.rs`):
/// the same polls as the loop's and the same drawing as a window's frame,
/// into a texture.
impl Shell {
    /// Draws from now on into a texture of `size` physical pixels on
    /// `device`, the UI laid out for it at a scale of 1.
    pub fn offscreen(&mut self, device: wgpu::Device, queue: wgpu::Queue, size: [u32; 2]) {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen shell"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[wgpu::TextureFormat::Rgba8UnormSrgb],
        });
        let plain = texture.create_view(&Default::default());
        let srgb = texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
            ..Default::default()
        });
        self.target = Some(Target::Offscreen(Offscreen {
            gpu: Gpu::new(device, queue, format),
            texture,
            plain,
            srgb,
            formats: crate::play::view::Formats::of(format, true),
        }));
        self.scale = 1.0;
        let logical = [size[0] as f32, size[1] as f32];
        if let Some((_, look)) = &self.theme {
            let design = theme_screens::design_for(&**look, logical);
            self.ui.set_design(design);
        }
        self.send(UiEvent::Resize {
            size: logical,
            ratio: 1.0,
        });
    }

    /// Something loads that the next frames would show missing (the
    /// prompt's skin, the song, a preview's sound; images are waited for
    /// by the frame itself): a caller on its own clock waits for it, its
    /// clock held, drawing the frame again meanwhile.
    pub fn offscreen_busy(&self) -> bool {
        self.target
            .as_ref()
            .is_some_and(|t| t.gpu().field.reading())
            || self.play.wants_poll()
            || self.sound.borrow().loading()
    }

    /// TESTS ONLY: the window's loader over the offscreen frames, on
    /// their clock (`crate::boot`): the screens' entrances held, input
    /// held back, the field preview held, until it reveals them.
    pub fn with_loader_for_tests(&mut self, reduced: bool) {
        self.loader = Some(crate::boot::Loader::new(
            crate::boot::Expected::default(),
            reduced,
        ));
        self.ui.hold_entrances(true);
        if let Some(t) = self.target.as_mut() {
            t.gpu_mut().field.hold();
        }
    }

    /// TESTS ONLY: what would still arrive into view on a later frame
    /// (images decoding, a chooser's stills to draw, the field preview's
    /// skin, a sound, the play's song): empty where the screen is whole.
    pub fn arriving_for_tests(&self) -> Vec<&'static str> {
        let mut what = Vec::new();
        if let Some(t) = self.target.as_ref() {
            let g = t.gpu();
            if g.loading() {
                what.push("images");
            }
            if g.chooser.stills_waiting() {
                what.push("stills");
            }
            if g.field.reading() || (g.field.shown() && !g.field.ready()) {
                what.push("field preview's skin");
            }
        }
        if self.play.wants_poll() {
            what.push("the play's song");
        }
        if self.sound.borrow().loading() {
            what.push("a sound");
        }
        what
    }

    /// TESTS ONLY: the window's restore as the loader sees it, for an
    /// offscreen shell (which has no window to restore): `Some(in)`, a
    /// restore wanted and whether it is over, its transition too.
    pub fn window_restore_for_tests(&mut self, state: Option<bool>) {
        self.window_for_tests = state;
    }

    /// TESTS ONLY: whether the screens came in with everything in
    /// (`None`: not yet), and whether a play's view made ahead still
    /// waits for the first prompt.
    pub fn revealed_for_tests(&self) -> (Option<bool>, bool) {
        (self.revealed_all_in, self.play.has_view_ahead())
    }

    /// TESTS ONLY: the field preview's skin readied to draw under the
    /// loader (`field_preview::Field::draw_ahead`).
    pub fn drawn_ahead_for_tests(&self) -> bool {
        self.target
            .as_ref()
            .is_some_and(|t| t.gpu().field.drawn_ahead() && t.gpu().field.ready())
    }

    /// TESTS ONLY: the device's drawing (its stills, round PL).
    pub fn gpu_for_tests(&self) -> Option<&Gpu> {
        self.target.as_ref().map(Target::gpu)
    }

    /// TESTS ONLY: the loader's state (`None`: gone): whether it waits
    /// and the bar it shows.
    pub fn loader_for_tests(&self) -> Option<(bool, Option<(f32, f32)>)> {
        self.loader
            .as_ref()
            .map(|l| (l.waiting(), self.ui.loader_bar()))
    }

    /// What the loop does between frames ([`Shell::poll_once`]).
    pub fn offscreen_poll(&mut self) {
        let started = Instant::now();
        // No quit is asked for offscreen: the library never drains.
        let _ = self.poll_once();
        crate::start_log::end("turn (offscreen)", started);
    }

    /// A key pressed and let go, as a window's keyboard sends it: the
    /// play's while one runs (its quit, say), else the screens'.
    pub fn offscreen_key(&mut self, code: &str, key: &str) {
        if self.play.playing() {
            let time = self.play_input_time();
            self.input.keyboard.key(code, true, false, time);
            self.input.keyboard.key(code, false, false, time);
            return;
        }
        self.send(UiEvent::Key(KeyEvent::down(code, key)));
        self.send(UiEvent::Key(KeyEvent::up(code, key)));
    }

    /// One frame at host time `now`, `dt` after the last, the screens'
    /// live art at `clock` (seconds since the epoch, as the window's):
    /// a play's frame while one runs, else the UI's, drawn as a window's
    /// frame is. With `read`, its pixels (RGBA rows).
    pub fn offscreen_frame(
        &mut self,
        clock: f64,
        now: ddi_platform::HostTime,
        dt: f32,
        read: bool,
    ) -> Option<Vec<u8>> {
        let started = Instant::now();
        let pixels = self.offscreen_frame_inner(clock, now, dt, read);
        crate::start_log::end("frame (offscreen)", started);
        self.note_start();
        pixels
    }

    fn offscreen_frame_inner(
        &mut self,
        clock: f64,
        now: ddi_platform::HostTime,
        dt: f32,
        read: bool,
    ) -> Option<Vec<u8>> {
        self.ui.set_clock(clock);
        self.ui.set_wall_ms((clock * 1000.0).max(0.0) as u64);
        crate::start_log::part("update", || self.ui.update(dt));
        let r = self.ui.take_requests();
        crate::start_log::part("requests", || self.run(r));
        self.give_kept_stills();
        // A test's loader, on the frames' clock.
        self.step_loader(clock * 1000.0);
        let env = self.theme.as_ref().map(|(e, _)| e.clone());
        let waits = self.offscreen_waits;
        let gates = self.loader.is_none() && !crate::room::stage_due();
        let play = self.play.gameplay();
        let Some(Target::Offscreen(o)) = self.target.as_mut() else {
            return None;
        };
        o.gpu.follow_ahead(gates, play, &mut self.ui, env.as_ref());
        let size = [o.texture.width(), o.texture.height()];
        if self.play.playing()
            && let Some(env) = &env
        {
            let dev = crate::play::host::Device {
                device: &o.gpu.device,
                queue: &o.gpu.queue,
                formats: o.formats,
            };
            let mut encoder =
                o.gpu
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("play"),
                    });
            self.play.scale = 1.0;
            self.play.present_at = None;
            self.play.draw_play(
                &dev,
                &mut encoder,
                &o.srgb,
                Some(&o.plain),
                size,
                now,
                &mut self.ui,
                env,
            );
            o.gpu.queue.submit(Some(encoder.finish()));
            // A scene's play is a picture in its frame: the UI draws it.
            if self.play.has_picture() {
                self.play.show_picture(&mut o.gpu.painter, &o.gpu.device);
                o.gpu.draw(&mut self.ui, &o.plain, size);
                self.play.release_picture(&mut o.gpu.painter, &o.gpu.device);
            }
        } else {
            if let Some(env) = &env {
                let feed = self.songs.as_ref().map(|songs| &songs.feed);
                let shown = self.songs.as_ref().is_some_and(|s| s.select_shown.get());
                o.gpu.movie.follow(shown, env, feed);
            }
            o.gpu.draw(&mut self.ui, &o.plain, size);
            // Drawn again with the images it asked for, never with their
            // placeholders (but where it is drawn as a window's frame,
            // the start's measurements).
            if waits && o.gpu.loading() {
                o.gpu.wait_images();
                self.ui.update(0.0);
                o.gpu.draw(&mut self.ui, &o.plain, size);
            }
            self.play.release_picture(&mut o.gpu.painter, &o.gpu.device);
        }
        let pixels = read.then(|| gpu::read_rgba(&o.gpu.device, &o.gpu.queue, &o.texture));
        // A test's loader: this frame shown.
        if let Some(l) = &mut self.loader {
            l.presented(clock * 1000.0);
        }
        // As a window's present: the frame's work done.
        if !waits {
            crate::start_log::part("present", || {
                let _ = o.gpu.device.poll(wgpu::PollType::wait_indefinitely());
            });
        }
        self.frames += 1;
        self.sync_play_mode();
        let r = self.ui.take_requests();
        self.run(r);
        pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The multiplayer's screens open on the library, as song select's
    /// do, so that a room's stages can be played (`--screen
    /// multiplayer|room`, `--join`); `--sample` keeps the sample songs
    /// but for the announcer studio.
    #[test]
    fn the_multiplayers_screens_open_on_the_library() {
        for screen in [
            "start",
            "select",
            "options",
            "announcer",
            "multiplayer",
            "room",
            "experimental",
            "history",
        ] {
            assert!(opens_on_library(screen, false), "{screen}");
        }
        for screen in ["results", "credits", "calibration", "widgets", "dev", ""] {
            assert!(!opens_on_library(screen, false), "{screen}");
        }
        assert!(opens_on_library("announcer", true) && opens_on_library("history", true));
        assert!(!opens_on_library("room", true) && !opens_on_library("select", true));
    }

    /// The window icon draws the Infinito band over transparency,
    /// including transparent holes inside its inner outline.
    #[test]
    fn the_window_icon_draws() {
        let svg = ddi_icon::desktop_svg(ddi_icon::Variant::Release).unwrap();
        let rgba = ddi_noteskin::raster::rasterize_with_embedded_images(&svg, 64, 64).unwrap();
        let at = |x: usize, y: usize| &rgba[(y * 64 + x) * 4..][..4];
        assert_eq!(at(1, 1)[3], 0);
        assert_eq!(at(46, 32)[3], 0);
        assert!(rgba.as_chunks::<4>().0.iter().any(|p| {
            let (min, max) = (p[..3].iter().min().unwrap(), p[..3].iter().max().unwrap());
            p[3] == 255 && max - min > 80
        }));
    }

    /// A play's window hidden for a moment (macOS's fullscreen Space
    /// entered or left) goes on; hidden longer, it stops. Shown again
    /// without having been hidden during a play, nothing.
    #[test]
    fn a_window_hidden_for_a_moment_keeps_the_play() {
        let t = Instant::now();
        let ms = std::time::Duration::from_millis;
        let mut h = Hidden::default();
        assert_eq!(h.show(t), None);
        h.hide(t);
        // Hidden again before it showed: from the first time.
        h.hide(t + ms(300));
        assert_eq!(h.show(t + ms(700)), Some((ms(700), false)));
        assert_eq!(h.show(t + ms(800)), None);
        h.hide(t);
        assert_eq!(h.show(t + HIDDEN_GRACE), Some((HIDDEN_GRACE, false)));
        h.hide(t);
        assert_eq!(h.show(t + ms(5000)), Some((ms(5000), true)));
    }

    #[test]
    fn quit_is_ready_and_idempotent() {
        crate::audio::set_headless(true);
        let mut shell = Shell::named("start");
        shell.run(vec![UiRequest::Quit, UiRequest::Quit]);
        assert!(shell.quitting);
        assert!(shell.quit_ready);
        assert!(shell.may_exit());
        assert!(shell.sound.borrow().status().1.is_none());
    }

    /// The window's close button and the app's Quit in a CPU practice
    /// room (`Shell::close_requested`): practice is never asked about
    /// (the maintainer, 2026-11-12), so the game quits at once between
    /// matches and with a match running alike, as anywhere. (An online
    /// room's question is `ddi-ui`'s
    /// `a_close_request_asks_and_quits_only_on_leave`: the same message,
    /// its screens asking.)
    #[test]
    fn a_close_request_in_practice_quits_at_once_whatever_the_match() {
        crate::audio::set_headless(true);
        let top = |shell: &Shell| {
            shell
                .ui
                .layers()
                .last()
                .map(|l| l.name.clone())
                .unwrap_or_default()
        };
        let frames = |shell: &mut Shell, seconds: f32| {
            for _ in 0..(seconds * 30.0) as usize {
                shell.ui.update(1.0 / 30.0);
                let out = shell.ui.take_requests();
                shell.run(out);
            }
        };
        // A practice room, with its first song picked or not.
        let room = |running: bool| {
            crate::room::discard();
            let mut shell = Shell::named("room");
            frames(&mut shell, 0.5);
            if running {
                let songs = sample::select().songs;
                let (song, chart) = songs
                    .iter()
                    .find_map(|s| {
                        let c = s
                            .charts
                            .iter()
                            .find(|c| ddi_ui::state::room::eligible(c).is_ok())?;
                        Some((s.clone(), c.clone()))
                    })
                    .expect("a sample chart the CPUs can play");
                crate::room::current()
                    .borrow_mut()
                    .pick(&song, &chart)
                    .expect("picked");
                frames(&mut shell, 0.3);
            }
            shell
        };
        let mut shell = Shell::named("start");
        shell.close_requested();
        assert!(shell.quitting());
        let mut shell = room(false);
        assert_eq!(top(&shell), "select");
        shell.close_requested();
        assert!(shell.quitting(), "nothing to lose: at once");
        // A match running: nothing guards the screen, nothing is asked.
        let mut shell = room(true);
        assert!(
            crate::room::current()
                .borrow()
                .state()
                .phase
                .kind()
                .match_running()
        );
        assert!(crate::room::current().borrow().leave_cost().is_none());
        assert!(!shell.ui.guards_leaving());
        shell.close_requested();
        frames(&mut shell, 0.3);
        assert_ne!(top(&shell), ddi_ui::LEAVE_QUESTION);
        assert!(shell.quitting(), "the match is dropped silently");
        crate::room::discard();
    }

    /// Review studio-editor-2: the window's close with unsaved edits in
    /// the chart editor asks first (Stay, Save, Discard) instead of
    /// quitting; asked again while the question is open, or with nothing
    /// unsaved, the game quits.
    #[test]
    fn a_close_request_over_unsaved_edits_asks_first() {
        crate::audio::set_headless(true);
        let top = |shell: &Shell| {
            shell
                .ui
                .layers()
                .last()
                .map(|l| l.name.clone())
                .unwrap_or_default()
        };
        let frames = |shell: &mut Shell| {
            for _ in 0..12 {
                shell.ui.update(1.0 / 30.0);
                let out = shell.ui.take_requests();
                shell.run(out);
            }
        };
        // The sample's song has unsaved changes; `edit` false: saved.
        let editor = |edit: bool| {
            let mut shell = Shell::named("start");
            let env = shell.theme.as_ref().expect("the theme").0.clone();
            let screen = ddi_ui::screens::sample::editor_screen(&env, false);
            if !edit {
                screen.editor().borrow_mut().mark_saved();
            }
            shell.ui.push(screen);
            frames(&mut shell);
            assert_eq!(top(&shell), "editor");
            shell
        };
        let mut shell = editor(false);
        shell.close_requested();
        assert!(shell.quitting(), "nothing unsaved: at once");
        let mut shell = editor(true);
        assert!(shell.ui.guards_leaving());
        shell.close_requested();
        frames(&mut shell);
        assert!(!shell.quitting(), "asked first");
        assert_eq!(top(&shell), ddi_ui::LEAVE_QUESTION);
        // Asked again while the question is open: a person who wants out
        // is not held (the autosave keeps the song).
        shell.close_requested();
        assert!(shell.quitting());
    }

    #[test]
    fn the_key_that_opens_a_field_does_not_type_itself() {
        let none = Modifiers::default();
        // `/` opened search: not typed.
        assert!(!types_text(true, false, true, false, none));
        // The next keys are.
        assert!(types_text(true, true, true, false, none));
        // A key that closed the field, a release, a composition, a command.
        assert!(!types_text(true, true, false, false, none));
        assert!(!types_text(false, true, true, false, none));
        assert!(!types_text(true, true, true, true, none));
        let cmd = Modifiers {
            meta: cfg!(target_os = "macos"),
            ctrl: !cfg!(target_os = "macos"),
            ..Modifiers::default()
        };
        assert!(!types_text(true, true, true, false, cmd));
    }

    /// Round PX-M: the testing variable says on, off or unknown whatever
    /// the run; without it only the player's own run asks the system, so
    /// that no test depends on this machine's setting.
    #[test]
    fn the_system_s_reduced_motion_is_asked_in_the_player_s_run_alone() {
        let never = || -> Option<bool> { panic!("asked the system") };
        for players in [false, true] {
            assert_eq!(system_motion_from(Some("on"), players, never), Some(true));
            assert_eq!(system_motion_from(Some("off"), players, never), Some(false));
            assert_eq!(system_motion_from(Some("unknown"), players, never), None);
        }
        assert_eq!(system_motion_from(None, false, never), None);
        assert_eq!(system_motion_from(None, true, || Some(true)), Some(true));
        assert_eq!(system_motion_from(None, true, || None), None);
        // As the system's words as the screens get them.
        use ddi_ui::screens::options_model::SystemMotion;
        ddi_ui::state::settings::set_system_motion(Some(true));
        assert_eq!(system_motion(), SystemMotion::Known(true));
        ddi_ui::state::settings::set_system_motion(Some(false));
        assert_eq!(system_motion(), SystemMotion::Known(false));
        ddi_ui::state::settings::set_system_motion(None);
        assert_eq!(system_motion(), SystemMotion::Unknown);
    }
}

/// What the window's thread holds by value, held small (round FU). That
/// thread runs the whole game under `run`'s frame, and its stack is the
/// system's main thread's: 1 MiB on Windows (8 MiB on macOS and Linux).
/// Round VF found it about 630 to 790 KB deep there, a frame for each
/// copy of these on the way (`Shell` 161 KB in `run`, a `Gpu` of 111 KB
/// made again after a lost device, a play's view of 46 KB made in
/// `Host::ready`); each is now on the heap where it is made, and the
/// deepest path by the frames' sizes is under 400 KB. A bound here fails
/// when one grows back by value, whatever the machine: each with room to
/// grow, far under what it was.
#[cfg(test)]
mod stack_sizes {
    use std::mem::size_of;

    #[test]
    fn the_window_threads_values_stay_small() {
        // (what, now about, the bound, before round FU)
        let sizes = [
            ("Shell", size_of::<super::Shell>(), 16 << 10, 161_440),
            ("Gpu", size_of::<crate::gpu::Gpu>(), 32 << 10, 110_592),
            ("play::host::Host", size_of::<crate::play::host::Host>(), 4 << 10, 46_848),
            ("play::view::View", size_of::<crate::play::view::View>(), 2 << 10, 46_032),
            ("field_preview::Field", size_of::<crate::field_preview::Field>(), 12 << 10, 39_168),
            (
                "the chooser's stills",
                size_of::<ddi_shell::stills::Stills<crate::field_preview::Load>>(),
                16 << 10,
                43_496,
            ),
        ];
        for (what, size, bound, before) in sizes {
            assert!(
                size <= bound,
                "{what} is {size} bytes, over {bound} (it was {before} before round FU): box what grew"
            );
        }
    }
}
