//! Desktop's logging (`ddi_log`, plan `logging`, round LG-1):
//! installed first in `main` ([`install`], before anything logs), the
//! filter from the settings' level, or `DDI_LOG` over it for the run; the
//! records to stderr (warn and above, everything kept where `DDI_LOG`
//! says), to a ring in memory (the experimental settings' screen), to the
//! start's timeline where `DDI_START_LOG=1` (`start_log`, its lines as
//! they always were), and to a file in the cache folder's `logs/`, one a
//! run, for the player's own window run alone ([`file_wanted`]).
//!
//! A record never carries a person's name, account, session, token, room
//! invite, chat text, what is unique to one unit of a device (a serial
//! number, a hardware address) or a path outside the game's own folders
//! (a device's model and settings it may: the rule of 2026-12-08); a path is
//! written relative to the data, configuration or cache folder
//! ([`relative`]); and what nobody wrote so (a dependency's record) is
//! kept by the ring and the file with those folders and the home folder
//! named ([`name_places`], `ddi_log::redact`), stderr showing it as made,
//! but for the id in a profile's folder's name, which no writer is given.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use ddi_log::{Filter, Kind, Max, Record, Ring, Writer, WriterId};
use ddi_session::said::Said;
use ddi_ui::state::settings::Settings;

/// The target of the start's timeline (`start_log`): off unless
/// `DDI_START_LOG=1`, and written to stderr in its own way ([`Timeline`]).
pub const START: &str = "ddi::start";

/// What the run was given: `DDI_LOG`, as given, where set.
static GIVEN: OnceLock<Option<String>> = OnceLock::new();
/// The ring every record kept goes to (the experimental settings').
static RING: OnceLock<Arc<Ring>> = OnceLock::new();
/// The file written now, its writer's handle, and whether it is JSON
/// lines.
static FILE: Mutex<Option<(PathBuf, WriterId, bool)>> = Mutex::new(None);
/// Whether this run may write a file at all ([`file_wanted`] but the
/// settings' switch), decided once the settings are read.
static FILE_ALLOWED: OnceLock<bool> = OnceLock::new();

/// `DDI_LOG_FORMAT=json`: the log file as JSON lines for the run,
/// whatever the experimental settings' `log.json` says (round LG3).
fn json_given() -> bool {
    static JSON: OnceLock<bool> = OnceLock::new();
    *JSON.get_or_init(|| {
        std::env::var("DDI_LOG_FORMAT").is_ok_and(|v| v.trim().eq_ignore_ascii_case("json"))
    })
}

/// `DDI_LOG` as given (never empty).
pub fn given() -> Option<&'static str> {
    GIVEN
        .get_or_init(|| {
            std::env::var("DDI_LOG")
                .ok()
                .filter(|v| !v.trim().is_empty())
        })
        .as_deref()
}

/// The filter for `level` (the settings'), with `given` (`DDI_LOG`) over
/// it, and the start's timeline on only where `timeline` (`DDI_START_LOG=1`).
pub fn filter_for(level: &str, given: Option<&str>, timeline: bool) -> (Filter, Vec<String>) {
    // fontdb, rfd, gilrs-core's devices' module and their like are quiet
    // unless named (`ddi_log::filter::QUIET`): their records name paths
    // and what is unique to one unit of a device.
    let (mut filter, _) = Filter::parse(level);
    let mut unread = Vec::new();
    if let Some(g) = given {
        unread = filter.apply(g).0;
    }
    filter.set(
        START,
        if timeline {
            Max::Up(ddi_log::Level::Info)
        } else {
            Max::Off
        },
    );
    (filter, unread)
}

/// The clock: milliseconds since the start's origin (`start_log`), so the
/// timeline's times and the records' are the same.
fn clock() -> Duration {
    Duration::from_secs_f64(crate::start_log::ms() / 1000.0)
}

/// The logger installed for this process: a run's first step (`crate::run`),
/// or the start's measurements (`start_log::init`, the harness's). Stderr
/// and the ring; the timeline where it is on. Later calls do nothing.
/// Where a test's capture (`ddi_log::testing::capture`) installed the
/// dispatcher first, the filter, the places and the writers are still
/// ours (round DL: the desktop's own tests capture records now).
pub fn install() {
    static INSTALLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if INSTALLED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    // The clock's origin is the start's (`start_log`), taken now.
    let _ = crate::start_log::ms();
    let (filter, unread) = filter_for("info", given(), crate::start_log::on());
    if !ddi_log::install(filter.clone(), clock) {
        if !ddi_log::installed() {
            return;
        }
        ddi_log::set_filter(filter);
    }
    name_places();
    let stderr = ddi_log::Stderr::new()
        .except(START)
        .up_to(match given() {
            Some(_) => Max::Up(ddi_log::Level::Trace),
            None => Max::Up(ddi_log::Level::Warn),
        })
        .colored(stderr_colored());
    ddi_log::add_writer(Arc::new(stderr));
    ddi_log::add_writer(ring());
    if crate::start_log::on() {
        ddi_log::add_writer(Arc::new(Timeline));
    }
    if !unread.is_empty() {
        ddi_log::warn!(target: "ddi::log", unread = %unread.join(","), "DDI_LOG: parts not understood, left out");
    }
}

/// Whether stderr's lines are colored (`ddi_log::terminal`): stderr a
/// terminal (on Windows a console that took escape codes when asked,
/// [`console_takes_codes`]), `NO_COLOR` unset or empty, `TERM` not
/// `dumb`. Read once, at the install.
fn stderr_colored() -> bool {
    use std::io::IsTerminal as _;
    let no_color = std::env::var("NO_COLOR").ok();
    let term = std::env::var("TERM").ok();
    let wanted = ddi_log::terminal::colors_wanted(
        std::io::stderr().is_terminal(),
        no_color.as_deref(),
        term.as_deref(),
    );
    wanted && console_takes_codes()
}

/// A Windows console asked to take escape codes (its virtual terminal
/// processing, Windows 10 and later): false where it will not, so the
/// lines stay plain there.
#[cfg(windows)]
fn console_takes_codes() -> bool {
    use windows_sys::Win32::System::Console::{
        ENABLE_VIRTUAL_TERMINAL_PROCESSING, GetConsoleMode, GetStdHandle, STD_ERROR_HANDLE,
        SetConsoleMode,
    };
    // SAFETY: the process's own standard handle, and a mode read into a
    // local before it is written back with one flag more.
    unsafe {
        let handle = GetStdHandle(STD_ERROR_HANDLE);
        let mut mode = 0;
        if handle.is_null() || GetConsoleMode(handle, &mut mode) == 0 {
            return false;
        }
        mode & ENABLE_VIRTUAL_TERMINAL_PROCESSING != 0
            || SetConsoleMode(handle, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING) != 0
    }
}

/// Every other system's terminal takes escape codes.
#[cfg(not(windows))]
fn console_takes_codes() -> bool {
    true
}

/// The ring of the last records kept.
pub fn ring() -> Arc<Ring> {
    RING.get_or_init(|| Arc::new(Ring::default())).clone()
}

/// The start's timeline on stderr, as `start_log` always wrote it:
/// `[start   412.3 ms] window made: 38.2 ms (thread)`.
pub struct Timeline;

impl Timeline {
    /// `record`'s line, where it is the timeline's.
    pub fn line(record: &Record) -> Option<String> {
        if record.target != START {
            return None;
        }
        let ms = record.time.as_secs_f64() * 1000.0;
        let text = match record.kind {
            Kind::Event => record.message.clone(),
            Kind::Span { took } => {
                let step = match record.field("step") {
                    Some(ddi_log::Value::Str(s)) => s.clone(),
                    _ => record.message.clone(),
                };
                format!("{step}: {:.1} ms", took.as_secs_f64() * 1000.0)
            }
        };
        Some(match &record.thread {
            None => format!("[start {ms:>8.1} ms] {text}"),
            Some(name) => format!("[start {ms:>8.1} ms] {text} ({name})"),
        })
    }
}

impl Writer for Timeline {
    fn write(&self, record: &Record) {
        if let Some(line) = Timeline::line(record) {
            eprintln!("{line}");
        }
    }
}

/// What decides whether a run writes a log file ([`file_wanted`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Run {
    /// The player's own run (`paths::is_players_run`): never a test, an
    /// example or a tool.
    pub players: bool,
    /// It opens the window (`boot::window_run`; not a utility run).
    pub window: bool,
    /// It holds the data folder's lock (`instance::held`): a run that
    /// could not take it writes none.
    pub held: bool,
    /// A timed run (`--seconds`, the runs scripts and watchdogs make).
    pub timed: bool,
    /// The settings' "Write a log file" (experimental, on by default).
    pub switched_on: bool,
}

/// Whether `run` writes a log file: the player's own window run holding
/// the folder's lock, not timed, with the switch on.
pub fn file_wanted(run: Run) -> bool {
    run.players && run.window && run.held && !run.timed && run.switched_on
}

/// The settings read: their level followed (unless `DDI_LOG` goes over
/// it), and this run's file opened where it writes one ([`file_wanted`];
/// `timed`: `--seconds`).
pub fn settings_read(settings: &Settings, timed: bool) {
    // The folders as this run has them now.
    name_places();
    let allowed = file_wanted(Run {
        players: crate::paths::is_players_run(),
        window: crate::boot::window_run(),
        held: crate::instance::held(),
        timed,
        switched_on: true,
    });
    let _ = FILE_ALLOWED.set(allowed);
    follow_with(settings, allowed);
    ddi_log::info!(
        target: "ddi::log",
        version = env!("CARGO_PKG_VERSION"),
        system = std::env::consts::OS,
        arch = std::env::consts::ARCH,
        build = env!("DDI_BUILD_PROFILE"),
        video = cfg!(feature = "video"),
        "Dito Dito Infinito started"
    );
}

/// The settings as kept now followed: the level (unless `DDI_LOG` goes
/// over it), the file opened or closed by its switch (none is, and none
/// is touched, before the run's settings were read).
pub fn follow(settings: &Settings) {
    match FILE_ALLOWED.get() {
        Some(&allowed) => follow_with(settings, allowed),
        None => follow_level(settings),
    }
}

/// The level of [`follow`].
fn follow_level(settings: &Settings) {
    let (filter, _) = filter_for(settings.log_level.name(), given(), crate::start_log::on());
    if filter != ddi_log::filter() {
        ddi_log::set_filter(filter);
    }
}

/// [`follow`], where this run may write a file where `allowed`.
fn follow_with(settings: &Settings, allowed: bool) {
    if !ddi_log::installed() {
        return;
    }
    follow_level(settings);
    let wanted = allowed && !settings.log_file_off;
    let json = settings.log_json || json_given();
    let mut file = FILE.lock().unwrap_or_else(PoisonError::into_inner);
    // Its form changed: the file let go, a new one in the other form.
    if file.as_ref().is_some_and(|(_, _, j)| *j != json)
        && let Some((_, id, _)) = file.take()
    {
        ddi_log::remove_writer(id);
    }
    match (wanted, file.is_some()) {
        (true, false) => *file = open_file(json),
        (false, true) => {
            if let Some((_, id, _)) = file.take() {
                ddi_log::remove_writer(id);
            }
        }
        _ => {}
    }
}

/// The cache folder's `logs/` (`paths`).
pub fn folder() -> Option<PathBuf> {
    crate::paths::logs_dir()
}

/// This run's file, its writer added (`json`: as JSON lines).
fn open_file(json: bool) -> Option<(PathBuf, WriterId, bool)> {
    let dir = folder()?;
    let run = ddi_log::file::run_name(std::time::SystemTime::now(), std::process::id());
    let header = format!(
        "Dito Dito Infinito {} ({} {}, {} build); times in seconds since the start",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        env!("DDI_BUILD_PROFILE"),
    );
    let header = [if json { ddi_log::json::header(&header) } else { header }];
    let mut options = ddi_log::file::Options::new(dir, run);
    options.json = json;
    match ddi_log::file::open(options, &header) {
        Ok(f) => {
            let path = f.path();
            let id = ddi_log::add_writer(Arc::new(f))?;
            ddi_log::info!(target: "ddi::log", file = %relative(&path), json, "writing the log file");
            Some((path, id, json))
        }
        Err(e) => {
            ddi_log::warn!(target: "ddi::log", error = %e.kind(), "no log file");
            None
        }
    }
}

/// The file written now, as a path in the cache folder.
pub fn file_shown() -> Option<String> {
    let file = FILE.lock().unwrap_or_else(PoisonError::into_inner);
    file.as_ref().map(|(p, _, _)| relative(p).to_string())
}

/// `path` as a record may carry it: relative to the cache, data or
/// configuration folder it is in (`cache:logs/…`), a platform account's
/// folder without its id (`data:profiles/account-…/plays`); a path
/// outside them is never written. A [`Said`]: desktop's word for a path, beside the
/// `said` modules' (round S6C).
pub fn relative(path: &Path) -> Said<'static> {
    for (name, base) in folders() {
        if let Some(rest) = base.as_deref().and_then(|b| path.strip_prefix(b).ok()) {
            let rest = rest.to_string_lossy().replace('\\', "/");
            let rest = ddi_log::redact::accountless(&rest);
            return Said::decided(format!("{name}:{rest}"));
        }
    }
    Said::ours("(outside the game's folders)")
}

/// An error's words without their addresses, as a record carries them:
/// the shells' one wording (`ddi_session::said`).
pub use ddi_session::said::without_addresses;

/// The game's folders by the names records give them: [`relative`]'s and
/// [`name_places`]'.
fn folders() -> [(&'static str, Option<PathBuf>); 3] {
    [
        ("cache", crate::paths::cache_dir()),
        ("data", crate::paths::data_dir()),
        ("config", crate::paths::config_dir()),
    ]
}

/// The game's folders and the home folder named in what the ring and the
/// file keep (`ddi_log::redact`): `cache:`, `data:` and `config:` as
/// [`relative`] writes them, `~` for the home folder.
pub fn name_places() {
    use ddi_log::redact::Place;
    let text = |p: PathBuf| p.display().to_string();
    let mut places: Vec<Place> = folders()
        .into_iter()
    .filter_map(|(name, dir)| Some(Place::folder(&text(dir?), name)))
    .collect();
    places.extend(crate::paths::account_home().map(|h| Place::home(&text(h))));
    ddi_log::redact::set_places(places);
}

/// The process is ending: every writer's lines out.
pub fn flush() {
    ddi_log::flush();
}

/// The experimental settings' logging, for desktop
/// (`ddi_ui::screens::experimental::LogHost`).
pub struct Host;

impl ddi_ui::screens::experimental::LogHost for Host {
    fn view(&self) -> ddi_ui::screens::experimental::LogView {
        ddi_ui::screens::experimental::LogView {
            given: given().map(|g| format!("DDI_LOG={g}")),
            file: file_shown(),
        }
    }

    fn follow(&self, settings: &Settings) {
        follow(settings);
    }

    fn act(&self, id: &str) -> Option<String> {
        if id == "log.open_folder"
            && let Some(dir) = folder()
            && let Err(e) = crate::os::open_folder(&dir)
        {
            ddi_log::warn!(target: "ddi::log", error = %ddi_session::said::other(&e), "the log folder did not open");
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only the player's window run that holds the folder's lock, untimed
    /// and with the switch on, writes a file: this stands for that run,
    /// whose own window cannot open in a test.
    #[test]
    fn only_the_player_s_window_run_writes_a_file() {
        let player = Run {
            players: true,
            window: true,
            held: true,
            timed: false,
            switched_on: true,
        };
        assert!(file_wanted(player));
        for (why, run) in [
            (
                "a test, an example, a tool",
                Run {
                    players: false,
                    ..player
                },
            ),
            (
                "a utility run",
                Run {
                    window: false,
                    ..player
                },
            ),
            (
                "no lock had",
                Run {
                    held: false,
                    ..player
                },
            ),
            (
                "--seconds",
                Run {
                    timed: true,
                    ..player
                },
            ),
            (
                "switched off",
                Run {
                    switched_on: false,
                    ..player
                },
            ),
        ] {
            assert!(!file_wanted(run), "{why}");
        }
    }

    /// What the window run does once its settings are read, with the
    /// decision taken as [`file_wanted`] takes it for that run: the file
    /// opened in the cache folder's `logs/` (this test process's own home,
    /// never a player's), its header and a record in it, shown relative to
    /// the cache folder; switched off, it is let go.
    #[test]
    fn the_window_run_s_file_opens_and_closes_with_its_switch() {
        install();
        // The run's decision taken as `settings_read` takes it, without
        // the process's own (which another test may read).
        let on = Settings::default();
        follow_with(&on, true);
        let shown = file_shown().expect("a file");
        assert!(
            shown.starts_with("cache:logs/ddi-") && shown.ends_with(".001.log"),
            "{shown}"
        );
        let path = FILE.lock().unwrap().as_ref().unwrap().0.clone();
        assert_eq!(path.parent(), folder().as_deref());
        ddi_log::warn!(target: "ddi::log", n = 7, "a line for the file");
        flush();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("Dito Dito Infinito "), "{text}");
        assert!(
            text.contains("writing the log file file=cache:logs/ddi-"),
            "{text}"
        );
        assert!(
            text.contains("WARN  ddi::log: a line for the file n=7"),
            "{text}"
        );
        // A dependency's record and one of ours naming a path in the
        // game's folders: written relative to them, in the file and the
        // ring alike (code review 3: fontdb's and usvg's named whole
        // paths, the home folder's among them).
        let leak = crate::paths::cache_dir().unwrap().join("songs").join("x.ogg");
        let whole = leak.display().to_string();
        log::warn!(target: "wgpu_core", "Failed to load '{whole}' cause gone.");
        ddi_log::warn!(target: "ddi::log", path = %whole, "ours with a path");
        flush();
        let text = std::fs::read_to_string(&path).unwrap();
        let ring = ring().text();
        // What follows the folder's name is the path as the system
        // writes it: Windows' separator there, never ours.
        let rel = format!("cache:songs{}x.ogg", std::path::MAIN_SEPARATOR);
        for (what, t) in [("the file", &text), ("the ring", &ring)] {
            assert!(!t.contains(&whole), "{what}: {t}");
            assert!(t.contains(&format!("Failed to load '{rel}' cause gone.")), "{what}: {t}");
            assert!(t.contains(&format!("ours with a path path={rel}")), "{what}: {t}");
        }
        follow_with(
            &Settings {
                log_file_off: true,
                ..Settings::default()
            },
            true,
        );
        assert_eq!(file_shown(), None);
        ddi_log::warn!(target: "ddi::log", "after the switch");
        flush();
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("after the switch")
        );

        // Round LG3: as JSON lines (the experimental settings' `log.json`),
        // a file of its own ending `.jsonl`, each line an object that
        // reads, the path in a field named as in the plain file, quotes,
        // line breaks and unusual characters as they were.
        follow_with(
            &Settings {
                log_json: true,
                ..Settings::default()
            },
            true,
        );
        let shown = file_shown().expect("a JSON file");
        assert!(shown.ends_with(".001.jsonl"), "{shown}");
        let json_path = FILE.lock().unwrap().as_ref().unwrap().0.clone();
        let odd = "said \"so\"\nthen\t\u{202e}日本語 🎵\u{1b}[2J";
        ddi_log::warn!(target: "ddi::log", path = %whole, odd, n = 3, ok = true, "ours as JSON");
        flush();
        let text = std::fs::read_to_string(&json_path).unwrap();
        assert!(!text.contains(&whole), "{text}");
        let lines: Vec<serde_json::Value> = text
            .lines()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
            .collect();
        assert!(
            lines[0]["header"]
                .as_str()
                .is_some_and(|h| h.starts_with("Dito Dito Infinito ")),
            "{text}"
        );
        let ours = lines
            .iter()
            .find(|l| l["message"] == "ours as JSON")
            .expect("the record");
        assert_eq!(ours["level"], "warn");
        assert_eq!(ours["target"], "ddi::log");
        assert_eq!(ours["fields"]["path"], rel.as_str());
        assert_eq!(ours["fields"]["odd"], odd);
        assert_eq!(ours["fields"]["n"], 3);
        assert_eq!(ours["fields"]["ok"], true);
        assert!(ours["time"].is_number());
        assert!(!text.contains('\u{202e}') && !text.contains('\u{1b}'));
        assert!(
            lines
                .iter()
                .any(|l| l["message"] == "writing the log file" && l["fields"]["json"] == true),
            "{text}"
        );
        follow_with(
            &Settings {
                log_file_off: true,
                ..Settings::default()
            },
            true,
        );
        assert_eq!(file_shown(), None);
    }

    #[test]
    fn the_filter_from_the_settings_and_ddi_log() {
        let (f, unread) = filter_for("info", None, false);
        assert!(unread.is_empty());
        assert!(f.allows("ddi::room", ddi_log::Level::Info));
        assert!(!f.allows("ddi::room", ddi_log::Level::Debug));
        assert!(!f.allows(START, ddi_log::Level::Info), "the timeline off");
        assert!(!f.allows("wgpu_core", ddi_log::Level::Info));
        assert!(f.allows("wgpu_core", ddi_log::Level::Warn));
        assert!(
            !f.allows(
                "gilrs_core::platform::platform::gamepad",
                ddi_log::Level::Error
            ),
            "devices' own descriptions, its errors' too"
        );
        assert!(
            f.allows("gilrs::gamepad", ddi_log::Level::Warn),
            "a controller's model, as the other dependencies (2026-12-08)"
        );
        assert!(!f.allows("fontdb", ddi_log::Level::Warn), "fonts' paths");
        let (f, _) = filter_for("warn", Some("debug,wgpu=info"), true);
        assert!(
            f.allows("ddi::room", ddi_log::Level::Debug),
            "DDI_LOG over the settings"
        );
        assert!(f.allows("wgpu_core", ddi_log::Level::Info));
        assert!(f.allows(START, ddi_log::Level::Info), "the timeline on");
        let (_, unread) = filter_for("info", Some("debug,ddi=loud"), false);
        assert_eq!(unread, ["ddi=loud"]);
    }

    #[test]
    fn the_timeline_s_lines_are_as_they_were() {
        let event = Record {
            time: Duration::from_micros(412_340),
            level: ddi_log::Level::Info,
            target: START.into(),
            spans: Vec::new(),
            message: "window made".into(),
            fields: Vec::new(),
            kind: Kind::Event,
            thread: None,
        };
        assert_eq!(
            Timeline::line(&event).unwrap(),
            "[start    412.3 ms] window made"
        );
        let span = Record {
            message: "step".into(),
            fields: vec![(
                "step",
                ddi_log::Value::Str("library: listed from its cache".into()),
            )],
            kind: Kind::Span {
                took: Duration::from_micros(4_120),
            },
            thread: Some("ddi-library".into()),
            time: Duration::from_micros(980_100),
            ..event.clone()
        };
        assert_eq!(
            Timeline::line(&span).unwrap(),
            "[start    980.1 ms] library: listed from its cache: 4.1 ms (ddi-library)"
        );
        assert_eq!(
            Timeline::line(&Record {
                target: "ddi::room".into(),
                ..event
            }),
            None
        );
    }

    /// An error's words keep a web address's host alone: its path and
    /// query (a share's id, a ticket) never reach a record.
    #[test]
    fn an_error_s_addresses_keep_their_host_alone() {
        assert_eq!(
            without_addresses(
                "bad uri: https://sugoijan.dev/ditoditoinfinito/api/s/AbC123?x=1 refused"
            ),
            "bad uri: https://sugoijan.dev/… refused"
        );
        assert_eq!(
            without_addresses("wss://h:8787/sockets/R1/ws?ticket=t, and http://localhost"),
            "wss://h:8787/…, and http://localhost"
        );
        assert_eq!(without_addresses("io: timed out"), "io: timed out");
        use ddi_library::share::ShareError;
        let e = ShareError::of(
            "My Song",
            ShareError::Failed {
                doing: "fetching a file",
                error: "http: https://x.test/s/id/f.ogg".into(),
            },
        );
        assert_eq!(ddi_session::said::share_error(&e), "fetching a file: http");
        assert_eq!(
            ddi_session::said::share_error(&ShareError::of("x", ShareError::NoChart("My Song".into()))),
            "a song's chart could not be read"
        );
        assert_eq!(
            ddi_session::said::share_error(&ShareError::Status {
                status: 403,
                body: Some("grant_used".into())
            }),
            "HTTP 403"
        );
    }

    #[test]
    fn a_path_is_written_relative_to_the_game_s_folders() {
        let cache = crate::paths::cache_dir().unwrap();
        assert_eq!(
            relative(&cache.join("logs").join("a.log")),
            "cache:logs/a.log"
        );
        assert_eq!(
            relative(Path::new("/somewhere/else/song.ogg")),
            "(outside the game's folders)"
        );
    }
}
