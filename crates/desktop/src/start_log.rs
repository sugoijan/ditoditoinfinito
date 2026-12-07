//! `DDI_START_LOG=1`: the app's start as a timeline on stderr, one line
//! a step, for runs by hand and the start's measurements
//! (`docs/plans/desktop.md`, "The app's opening"). Each line says the
//! milliseconds since the process started (as the system says it: on
//! macOS the process's creation, so what the system does before `main`
//! shows; on Linux to a hundredth of a second; else since `main`) and,
//! for a step that takes time, how long it took:
//!
//! ```text
//! [start    412.3 ms] window made: 38.2 ms
//! [start    980.1 ms] library: listed from its cache: 4.1 ms (ddi-library)
//! [start   1203.9 ms] long frame: 61.0 ms (update 0.4, layout and text 55.2, painter 3.1, present 1.2)
//! ```
//!
//! A step on another thread than the window's names its thread. Then,
//! for the first [`WINDOW_S`] seconds, every frame and every turn of the
//! loop over [`LONG_MS`] with what it did. Nothing at all where the
//! variable is not `1`: each call is a load of a flag.
//!
//! Its lines are the game's logging's records (`ddi_log`, round LG-1): a
//! step an info event at the target `ddi::start`, a timed one a span with
//! its `step`, written to stderr as before by `crate::logging::Timeline`
//! (and, where the run writes one, to the log file too).

use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// How long after the start the long frames and turns are logged.
pub const WINDOW_S: f64 = 10.0;
/// A frame or a turn of the loop longer than this is logged.
pub const LONG_MS: f64 = 20.0;

static ON: OnceLock<bool> = OnceLock::new();
static ORIGIN: OnceLock<(Instant, &'static str)> = OnceLock::new();

/// Whether the timeline is on (`DDI_START_LOG=1`).
pub fn on() -> bool {
    *ON.get_or_init(|| std::env::var("DDI_START_LOG").is_ok_and(|v| v == "1"))
}

/// The timeline's origin taken and its first line written: called first
/// in `main` (`crate::run`, after `paths::players_run`, so the cache
/// folder is the player's); later calls do nothing. The first line says
/// what tells starts apart: the build's profile, the system's load, and
/// whether this executable (its path, size and modification time) was
/// started before with the timeline on ([`seen_before`]).
pub fn init() {
    if !on() {
        return;
    }
    // The first call writes the first line, whoever took the origin
    // (the logging's install takes it).
    static FIRST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    let first = FIRST.swap(false, std::sync::atomic::Ordering::Relaxed);
    // The records' writer (the harness's, which installs nothing else).
    crate::logging::install();
    let (_, from) = origin();
    if first {
        line(
            Instant::now(),
            &format!(
                "main: build {}{}; load average {}; this executable {}; times from {from}",
                env!("DDI_BUILD_PROFILE"),
                if cfg!(feature = "video") {
                    " with video"
                } else {
                    ""
                },
                load_average().map_or_else(
                    || "unknown".to_string(),
                    |[a, b, c]| format!("{a:.2} {b:.2} {c:.2}")
                ),
                match seen_before() {
                    Some(true) => "started before with the timeline on",
                    Some(false) => "never started before with the timeline on (a new build?)",
                    None => "not known to have started before",
                },
            ),
        );
    }
}

/// What the start reads that a reader needs beside its times (after the
/// settings are read): the song folders, the library's cache file, the
/// play history's files.
pub fn context(folders: usize, cache: Option<u64>, plays_files: Option<usize>) {
    if !on() {
        return;
    }
    line(
        Instant::now(),
        &format!(
            "context: {folders} song folders in the settings (--songs not counted); the library's cache {}; the play history {}",
            cache.map_or_else(
                || "none (a first start: every song read)".to_string(),
                |b| format!("{:.1} MB", b as f64 / 1e6)
            ),
            plays_files.map_or_else(
                || "none".to_string(),
                |n| format!("{n} files (about {} plays)", n / 2)
            ),
        ),
    );
}

/// TESTING ONLY, `DDI_START_UNFOCUSED=1`: the window made without
/// taking the focus (not active; on macOS the app not activated over the
/// one in front), for measuring a start on a machine someone is using.
/// What it leaves out: the activation itself and anything macOS does only
/// for the app in front (the window may also be drawn behind others, so
/// its first frames may wait for it to be shown: "no frame from the
/// surface yet").
pub fn unfocused() -> bool {
    static UNFOCUSED: OnceLock<bool> = OnceLock::new();
    *UNFOCUSED.get_or_init(|| std::env::var_os("DDI_START_UNFOCUSED").is_some_and(|v| v == "1"))
}

/// The system's load averages over 1, 5 and 15 minutes.
fn load_average() -> Option<[f64; 3]> {
    #[cfg(unix)]
    {
        let mut l = [0.0f64; 3];
        // SAFETY: three writable doubles.
        let n = unsafe { libc::getloadavg(l.as_mut_ptr(), 3) };
        (n == 3).then_some(l)
    }
    #[cfg(not(unix))]
    {
        None
    }
}

/// Whether this executable was started before with the timeline on: its
/// path, size and modification time looked for in the cache folder's
/// `start-log-seen.txt`, and added there when not (`None`: no cache
/// folder, or no executable to look at). A rebuilt executable is a new
/// one; a start without the timeline is not counted.
fn seen_before() -> Option<bool> {
    let exe = std::env::current_exe().ok()?;
    let meta = std::fs::metadata(&exe).ok()?;
    let modified = meta
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    let key = format!("{modified} {} {}", meta.len(), exe.display());
    let file = crate::paths::cache_dir()?.join("start-log-seen.txt");
    let known = std::fs::read_to_string(&file).unwrap_or_default();
    if known.lines().any(|l| l == key) {
        return Some(true);
    }
    use std::io::Write as _;
    let _ = std::fs::create_dir_all(file.parent()?);
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .ok()?;
    let _ = writeln!(f, "{key}");
    Some(false)
}

/// Where the times count from: `main` (round DS-A, phase 2). Under
/// `cargo run` the process's start is cargo's (it replaces itself with
/// the game), so a time from it counts cargo's check and any compile; the
/// first line says how long the process ran before `main` instead.
fn origin() -> (Instant, &'static str) {
    *ORIGIN.get_or_init(|| {
        let now = Instant::now();
        let before = match process_age() {
            Some(age) if age >= Duration::from_millis(50) => format!(
                "main, {:.0} ms after the process started (whatever ran in this process before the game: under `cargo run`, cargo's own work and any compile)",
                age.as_secs_f64() * 1000.0
            ),
            Some(age) => format!(
                "main, {:.1} ms after the process started",
                age.as_secs_f64() * 1000.0
            ),
            None => "main (the process's start unknown)".to_string(),
        };
        (now, Box::leak(before.into_boxed_str()))
    })
}

/// Milliseconds from the origin to `at`.
pub fn ms_at(at: Instant) -> f64 {
    let (o, _) = origin();
    at.checked_duration_since(o)
        .map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Milliseconds since the origin.
pub fn ms() -> f64 {
    ms_at(Instant::now())
}

/// A step's line: an info record at `ddi::start` (`crate::logging`
/// writes it as `[start   412.3 ms] text (thread)`, the time the record's).
fn line(_at: Instant, text: &str) {
    ddi_log::info!(target: "ddi::start", "{text}");
}

/// A moment: `step` now.
pub fn mark(step: &str) {
    if on() {
        line(Instant::now(), step);
    }
}

/// `step` now, once a run (the first frame, the first list).
pub fn once(step: &'static str) {
    if !on() {
        return;
    }
    static SEEN: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let mut seen = SEEN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if !seen.contains(&step) {
        seen.push(step);
        drop(seen);
        line(Instant::now(), step);
    }
}

/// `f` timed as `step`: a line at its end with how long it took.
pub fn span<T>(step: &str, f: impl FnOnce() -> T) -> T {
    if !on() {
        return f();
    }
    // A span of the logging's: its record, at its close, is the line.
    let _step = ddi_log::info_span!(target: "ddi::start", "step", step = step).entered();
    f()
}

/// `step` took `d`, ending now (timed elsewhere: on its thread).
pub fn took(step: &str, d: Duration) {
    if on() {
        line(
            Instant::now(),
            &format!("{step}: {:.1} ms", d.as_secs_f64() * 1000.0),
        );
    }
}

/// Whether the timeline is on and its first [`WINDOW_S`] seconds still
/// are (what is logged then alone: each image decoded).
pub fn early() -> bool {
    in_window()
}

/// Whether the first [`WINDOW_S`] seconds are still on (TESTING ONLY,
/// `DDI_START_LOG_SECONDS`: another number of seconds, for a walk of the
/// screens after the opening).
fn in_window() -> bool {
    static SECONDS: OnceLock<f64> = OnceLock::new();
    let seconds = *SECONDS.get_or_init(|| {
        std::env::var("DDI_START_LOG_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(WINDOW_S)
    });
    on() && ms() < seconds * 1000.0
}

thread_local! {
    /// The parts of the frame or turn under way, in their order, summed by
    /// name.
    static PARTS: RefCell<Vec<(&'static str, f64)>> = const { RefCell::new(Vec::new()) };
}

/// `f` timed as part `name` of the frame or turn under way, within the
/// first [`WINDOW_S`] seconds.
pub fn part<T>(name: &'static str, f: impl FnOnce() -> T) -> T {
    if !in_window() {
        return f();
    }
    let t = Instant::now();
    let r = f();
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    PARTS.with_borrow_mut(|p| match p.iter_mut().find(|(n, _)| *n == name) {
        Some((_, m)) => *m += ms,
        None => p.push((name, ms)),
    });
    r
}

/// A part ([`part`]) timed from its making to its drop, for a stretch of
/// code that returns early or ends in the middle of a block.
pub struct Timed {
    name: &'static str,
    at: Option<Instant>,
}

impl Timed {
    pub fn new(name: &'static str) -> Timed {
        Timed {
            name,
            at: in_window().then(Instant::now),
        }
    }
}

impl Drop for Timed {
    fn drop(&mut self) {
        if let Some(at) = self.at {
            let ms = at.elapsed().as_secs_f64() * 1000.0;
            let name = self.name;
            PARTS.with_borrow_mut(|p| match p.iter_mut().find(|(n, _)| *n == name) {
                Some((_, m)) => *m += ms,
                None => p.push((name, ms)),
            });
        }
    }
}

/// The frame or turn (`kind`) that began at `started` is over: logged
/// with its parts where it took longer than [`LONG_MS`] within the first
/// [`WINDOW_S`] seconds; its parts forgotten.
/// Its length (ms; 0 where the timeline is off or its first seconds are
/// over), for the gaps between frames ([`Gaps`]).
pub fn end(kind: &str, started: Instant) -> f64 {
    if !on() {
        return 0.0;
    }
    let parts = PARTS.with_borrow_mut(std::mem::take);
    if !in_window() {
        return 0.0;
    }
    let total = started.elapsed().as_secs_f64() * 1000.0;
    if total <= LONG_MS {
        return total;
    }
    let mut shown: Vec<String> = parts
        .iter()
        .filter(|(_, ms)| *ms >= 0.5)
        .map(|(n, ms)| format!("{n} {ms:.1}"))
        .collect();
    let counted: f64 = parts.iter().map(|(_, ms)| ms).sum();
    if total - counted >= 0.5 {
        shown.push(format!("other {:.1}", total - counted));
    }
    line(
        Instant::now(),
        &format!("long {kind}: {total:.1} ms ({})", shown.join(", ")),
    );
    total
}

/// A stretch between frames presented longer than this, in the first
/// [`WINDOW_S`] seconds, is said with why (round DS-A, phase 3).
pub const GAP_MS: f64 = 100.0;

/// The gaps between the window's frames presented (round DS-A, phase 3:
/// one start showed no bar for 860 ms after its first frame, and nothing
/// said whether frames were drawn): what happened since the last frame
/// presented, said with the next one where they are more than [`GAP_MS`]
/// apart. The shell tells it each thing as it happens.
#[derive(Debug, Default)]
pub struct Gaps {
    last: Option<Instant>,
    /// Frames asked for (`request_redraw`), and frames begun.
    asked: u32,
    begun: u32,
    /// Frames not drawn: the window occluded (winit's); no frame from the
    /// surface (wgpu's `Occluded`: not shown, or a Space switch); a retry
    /// waited for.
    skipped: u32,
    no_surface: u32,
    /// The window said occluded meanwhile, and for how long.
    occluded_since: Option<Instant>,
    occluded_ms: f64,
    /// The longest turn of the loop and frame meanwhile (ms), and the
    /// turns.
    turn_ms: f64,
    frame_ms: f64,
    turns: u32,
    /// The longest a frame asked for waited to begin (ms; macOS: a
    /// request is delivered at the run loop's next pass, which a Space's
    /// switch holds), and the first request's time.
    waited_ms: f64,
    asked_at: Option<Instant>,
}

impl Gaps {
    pub fn asked(&mut self) {
        self.asked += 1;
        self.asked_at.get_or_insert_with(Instant::now);
    }

    pub fn begun(&mut self) {
        self.begun += 1;
        if let Some(at) = self.asked_at.take() {
            self.waited_ms = self.waited_ms.max(at.elapsed().as_secs_f64() * 1000.0);
        }
    }

    pub fn skipped(&mut self) {
        self.skipped += 1;
    }

    pub fn no_surface(&mut self) {
        self.no_surface += 1;
    }

    /// The window was said occluded (`true`) or shown.
    pub fn occluded(&mut self, yes: bool) {
        if yes {
            self.occluded_since.get_or_insert_with(Instant::now);
        } else if let Some(since) = self.occluded_since.take() {
            self.occluded_ms += since.elapsed().as_secs_f64() * 1000.0;
        }
    }

    pub fn turn(&mut self, ms: f64) {
        self.turn_ms = self.turn_ms.max(ms);
        self.turns += 1;
    }

    pub fn frame(&mut self, ms: f64) {
        self.frame_ms = self.frame_ms.max(ms);
    }

    /// A frame was presented now: the gap since the last said where it
    /// was long, in the first seconds.
    pub fn presented(&mut self) {
        let now = Instant::now();
        let last = self.last.replace(now);
        let mut occluded_ms = self.occluded_ms;
        if let Some(since) = self.occluded_since {
            occluded_ms += now.duration_since(since).as_secs_f64() * 1000.0;
            self.occluded_since = Some(now);
        }
        let seen = std::mem::take(self);
        self.last = Some(now);
        self.occluded_since = seen.occluded_since;
        let Some(last) = last else {
            return;
        };
        let gap = now.duration_since(last).as_secs_f64() * 1000.0;
        if gap <= GAP_MS || !in_window() {
            return;
        }
        let mut why = Vec::new();
        if occluded_ms >= 1.0 {
            why.push(format!(
                "the window occluded {occluded_ms:.0} ms ({} frames not drawn)",
                seen.skipped
            ));
        } else if seen.skipped > 0 {
            why.push(format!("{} frames not drawn: the window occluded", seen.skipped));
        }
        if seen.no_surface > 0 {
            why.push(format!(
                "no frame from the surface {} times (the window not on screen: a Space switch, hidden)",
                seen.no_surface
            ));
        }
        if seen.asked == 0 {
            why.push("no frame asked for".to_string());
        } else if seen.begun + 1 < seen.asked {
            why.push(format!(
                "{} frames asked for, {} begun (asked and not delivered)",
                seen.asked, seen.begun
            ));
        } else {
            why.push(format!("{} frames asked for, {} begun", seen.asked, seen.begun));
        }
        if seen.waited_ms > LONG_MS {
            why.push(format!(
                "a frame asked for waited {:.0} ms to begin (the system held its request)",
                seen.waited_ms
            ));
        }
        why.push(format!("{} turns of the loop", seen.turns));
        if seen.turn_ms > LONG_MS || seen.frame_ms > LONG_MS {
            why.push(format!(
                "the window's thread busy: longest turn {:.0} ms, longest frame {:.0} ms (said above)",
                seen.turn_ms, seen.frame_ms
            ));
        }
        line(
            now,
            &format!("no frame presented for {gap:.0} ms: {}", why.join("; ")),
        );
    }
}

/// How long ago the process started, as the system says (`None` where it
/// does not).
fn process_age() -> Option<Duration> {
    let started = process_start()?;
    std::time::SystemTime::now().duration_since(started).ok()
}

/// When the process was made (macOS: its creation, `proc_pidinfo`).
#[cfg(target_os = "macos")]
fn process_start() -> Option<std::time::SystemTime> {
    // SAFETY: `info` is a plain C struct, zeroed, and the call writes at
    // most `size` bytes into it.
    let (n, info) = unsafe {
        let mut info: libc::proc_bsdinfo = std::mem::zeroed();
        let size = std::mem::size_of::<libc::proc_bsdinfo>() as libc::c_int;
        let n = libc::proc_pidinfo(
            libc::getpid(),
            libc::PROC_PIDTBSDINFO,
            0,
            (&raw mut info).cast(),
            size,
        );
        (n == size, info)
    };
    n.then(|| {
        std::time::UNIX_EPOCH
            + Duration::from_secs(info.pbi_start_tvsec)
            + Duration::from_micros(info.pbi_start_tvusec)
    })
}

/// When the process was made (Linux: `/proc/self/stat`'s start in clock
/// ticks after the boot, against `/proc/uptime`; a hundredth of a second
/// at best).
#[cfg(target_os = "linux")]
fn process_start() -> Option<std::time::SystemTime> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // The fields after the command's name, which is in parentheses.
    let after = &stat[stat.rfind(')')? + 2..];
    // Field 22 of the whole line, the 20th after the name.
    let ticks: f64 = after.split_whitespace().nth(19)?.parse().ok()?;
    let uptime: f64 = std::fs::read_to_string("/proc/uptime")
        .ok()?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    // SAFETY: a plain query.
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) };
    if hz <= 0 {
        return None;
    }
    let age = uptime - ticks / hz as f64;
    (age >= 0.0).then(|| std::time::SystemTime::now() - Duration::from_secs_f64(age))
}

/// When the process was made (Windows: `GetProcessTimes`' creation).
#[cfg(windows)]
fn process_start() -> Option<std::time::SystemTime> {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    let zero = FILETIME {
        dwLowDateTime: 0,
        dwHighDateTime: 0,
    };
    let (mut created, mut exited, mut kernel, mut user) = (zero, zero, zero, zero);
    // SAFETY: the process's own pseudo handle and four writable FILETIMEs.
    let ok = unsafe {
        GetProcessTimes(
            GetCurrentProcess(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    };
    if ok == 0 {
        return None;
    }
    // 100 ns intervals since 1601-01-01.
    let t = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    const TO_UNIX: u64 = 116_444_736_000_000_000;
    let since_unix = t.checked_sub(TO_UNIX)?;
    Some(std::time::UNIX_EPOCH + Duration::from_nanos(since_unix * 100))
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn process_start() -> Option<std::time::SystemTime> {
    None
}
