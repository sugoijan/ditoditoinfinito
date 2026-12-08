//! Where desktop keeps what it keeps (D10): the platform's configuration,
//! data and cache folders, or, when `DDI_HOME` names a folder, its
//! `config/`, `data/` and `cache/` instead.
//!
//! Only the player's own run reaches the platform's folders: the game's
//! `main` says it is that run ([`players_run`], the first thing
//! `crate::run` does), and nothing else can. Every other process that
//! links this crate (a test, the lib's unit tests, an example, a tool)
//! has, without `DDI_HOME`, a home of its own instead, made fresh once a
//! process under the system's temporary folder ([`own_home`]), so no
//! test, by anyone, reads or writes a player's settings, history,
//! plugins or caches, whether or not it remembers to set `DDI_HOME`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Whether this process is the player's own run ([`players_run`]).
static PLAYERS: AtomicBool = AtomicBool::new(false);

/// This process is the player's own run: without `DDI_HOME`, its folders
/// are the platform's. Called by `crate::run` (the game's `main`) before
/// anything else, and nowhere else. A build of this crate for its tests,
/// and an executable Cargo built as a test or an example
/// ([`cargo_test_or_example`]) stay out of them even if they call `run`
/// (or this: public so that a test executable checks that guard, as
/// `crate::run` is, for nothing more).
#[doc(hidden)]
pub fn players_run() {
    if cfg!(test) {
        return;
    }
    if std::env::current_exe().is_ok_and(|exe| cargo_test_or_example(&exe)) {
        return;
    }
    PLAYERS.store(true, Ordering::SeqCst);
}

/// Whether `exe` is a test or an example Cargo built: in a profile
/// folder's `deps/`, `examples/` or `build/…/out/` ([`cargo_profile_dir`])
/// whose profile folder has the `.cargo-lock` Cargo keeps there (so a
/// player's game in a folder that happens to be named `deps` is still
/// the player's).
fn cargo_test_or_example(exe: &Path) -> bool {
    cargo_profile_dir(exe).is_some_and(|p| p.join(".cargo-lock").is_file())
}

/// `DDI_HOME`, when set (and not empty).
pub fn home() -> Option<PathBuf> {
    std::env::var_os("DDI_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Whether this is the player's own run ([`players_run`]): never a test,
/// an example or a tool, with or without `DDI_HOME`.
pub fn is_players_run() -> bool {
    PLAYERS.load(Ordering::SeqCst)
}

/// Whether this run keeps its things in the player's own folders: the
/// player's run ([`players_run`]) with no `DDI_HOME`.
pub fn players_folders() -> bool {
    home().is_none() && PLAYERS.load(Ordering::SeqCst)
}

/// Where this run's folders are.
enum Base {
    /// `config/`, `data/` and `cache/` in this folder.
    Under(PathBuf),
    /// The platform's (the player's own run alone).
    Platform,
}

/// This run's [`Base`] ([`base_for`] its `DDI_HOME`).
fn base() -> Option<Base> {
    base_for(home())
}

/// The [`Base`] of a run with `ddi_home`: it, else the platform's for
/// the player's run, else the process's own home.
fn base_for(ddi_home: Option<PathBuf>) -> Option<Base> {
    if let Some(h) = ddi_home {
        return Some(Base::Under(h));
    }
    if PLAYERS.load(Ordering::SeqCst) {
        return Some(Base::Platform);
    }
    own_home().map(Base::Under)
}

impl Base {
    /// [`config_dir`].
    fn config(self) -> Option<PathBuf> {
        match self {
            Base::Under(h) => Some(h.join("config")),
            Base::Platform => platform_config_dir(),
        }
    }

    /// [`data_dir`].
    #[allow(clippy::disallowed_methods)] // The player's run alone, by `base_for`.
    fn data(self) -> Option<PathBuf> {
        match self {
            Base::Under(h) => Some(h.join("data")),
            Base::Platform => Some(dirs::data_dir()?.join(crate::history::APP_FOLDER)),
        }
    }

    /// [`cache_dir`].
    #[allow(clippy::disallowed_methods)] // The player's run alone, by `base_for`.
    fn cache(self) -> Option<PathBuf> {
        match self {
            Base::Under(h) => Some(h.join("cache")),
            Base::Platform => Some(dirs::cache_dir()?.join(crate::history::APP_FOLDER)),
        }
    }
}

/// The home of a process that is not the player's run and has no
/// `DDI_HOME`: a folder of its own in this user's homes' folder in the
/// system's temporary folder ([`homes_at`]), `<process id>-<made at>/`,
/// made the first time it is asked for, then the same for the life of
/// the process, which holds its lock file ([`ALIVE`]) until it ends. The
/// homes of processes that have ended are removed as it is made
/// ([`prune_ended`]). None where it cannot be made: the run then has no
/// folders at all, as one without a home.
pub fn own_home() -> Option<PathBuf> {
    static OWN: OnceLock<Option<(PathBuf, std::fs::File)>> = OnceLock::new();
    OWN.get_or_init(|| {
        let homes = homes_at(&std::env::temp_dir())?;
        prune_ended(&homes, std::time::SystemTime::now());
        let made = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir = homes.join(format!("{}-{made:x}", std::process::id()));
        std::fs::create_dir(&dir).ok()?;
        let alive = std::fs::File::create_new(dir.join(ALIVE)).ok()?;
        alive.lock().ok()?;
        Some((dir, alive))
    })
    .as_ref()
    .map(|(dir, _)| dir.clone())
}

/// A home's lock file, held by its process while it runs.
const ALIVE: &str = ".alive";

/// How old a home's lock file must be before a home whose lock is free
/// goes (s): one just made is not locked yet.
const HOME_GRACE_S: u64 = 60;

/// How old a home without a lock file must be to go (s).
const DAY_S: u64 = 24 * 3600;

/// This user's homes' folder in `temp`, made where it is not there:
/// on Unix `ddi-homes-<user id>`, private to the user (made so again
/// where it was not), refused where it is a link or another user's; on
/// Windows `ddi-homes` in the user's own temporary folder, refused
/// where it is a link.
fn homes_at(temp: &Path) -> Option<PathBuf> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
        // SAFETY: asks nothing of the process but its user.
        let uid = unsafe { libc::geteuid() };
        let homes = temp.join(format!("ddi-homes-{uid}"));
        let _ = std::fs::DirBuilder::new().mode(0o700).create(&homes);
        let m = std::fs::symlink_metadata(&homes).ok()?;
        if !m.is_dir() || m.uid() != uid {
            return None;
        }
        if m.mode() & 0o077 != 0 {
            std::fs::set_permissions(&homes, std::fs::Permissions::from_mode(0o700)).ok()?;
        }
        Some(homes)
    }
    #[cfg(not(unix))]
    {
        let homes = temp.join("ddi-homes");
        let _ = std::fs::create_dir(&homes);
        let m = std::fs::symlink_metadata(&homes).ok()?;
        (m.is_dir() && !m.file_type().is_symlink()).then_some(homes)
    }
}

/// Removes, at `now`, the homes in `homes` of processes that have ended:
/// a home whose lock file ([`ALIVE`]) no process holds and that was made
/// over [`HOME_GRACE_S`] ago, on every system (one without its lock
/// file once it is a day old). One made before the lock files (named by
/// a process id alone) goes on Unix once that process is gone, elsewhere
/// once it is a day old. Only folders named as homes
/// are looked at, and none through a link.
fn prune_ended(homes: &Path, now: std::time::SystemTime) {
    let Ok(entries) = std::fs::read_dir(homes) else {
        return;
    };
    let age = |m: &std::fs::Metadata| {
        m.modified()
            .ok()
            .and_then(|t| now.duration_since(t).ok())
            .map_or(0, |d| d.as_secs())
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let (pid, made) = name.split_once('-').unwrap_or((name, ""));
        let named = !pid.is_empty()
            && pid.bytes().all(|b| b.is_ascii_digit())
            && made.bytes().all(|b| b.is_ascii_hexdigit());
        // `DirEntry::file_type` does not follow a link.
        if !named || !entry.file_type().is_ok_and(|t| t.is_dir()) {
            continue;
        }
        let path = entry.path();
        let lock = path.join(ALIVE);
        let gone = match std::fs::symlink_metadata(&lock) {
            Ok(m) if m.is_file() => {
                age(&m) >= HOME_GRACE_S
                    && std::fs::File::options()
                        .write(true)
                        .open(&lock)
                        .is_ok_and(|f| f.try_lock().is_ok())
            }
            Ok(_) => false,
            // Its process ended before it made its lock file.
            Err(_) if !made.is_empty() => entry.metadata().is_ok_and(|m| age(&m) >= DAY_S),
            Err(_) => ended_before_locks(pid, &entry),
        };
        if gone {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

/// Whether a home made before the lock files, named by process id
/// `pid` alone, is of a process that ended: on Unix that process is not
/// there; elsewhere it is a day old.
fn ended_before_locks(pid: &str, entry: &std::fs::DirEntry) -> bool {
    #[cfg(unix)]
    {
        let _ = entry;
        let Some(pid) = pid.parse::<libc::pid_t>().ok().filter(|&p| p > 0) else {
            return false;
        };
        // SAFETY: signal 0 sends nothing; it only asks whether the
        // process is there.
        let asked = unsafe { libc::kill(pid, 0) };
        asked == -1 && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        entry
            .metadata()
            .ok()
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.elapsed().ok())
            .is_some_and(|d| d.as_secs() >= DAY_S)
    }
}

/// The player's own home folder and application-data folder (macOS's
/// `~/Library/Application Support`, Windows's `%APPDATA%`), where the
/// first start's offer looks for other games' song folders
/// (`crate::library::offer`): only for the player's own run in their own
/// folders ([`players_folders`]), never for a test's, nor for a run whose
/// `DDI_HOME` names another home (round DS-A: an agent's run of the game
/// on a scratch home looked in the player's folders here).
#[allow(clippy::disallowed_methods)] // The one place they are asked for.
pub fn players_user_folders() -> Option<(Option<PathBuf>, Option<PathBuf>)> {
    players_folders().then(|| (dirs::home_dir(), dirs::data_dir()))
}

/// The account's home folder as the system says it, only to be named in
/// what the logs keep (`crate::logging::name_places`: a dependency's
/// record naming a font's path is kept with `~` in its place); never
/// read, listed or written, for any run.
#[allow(clippy::disallowed_methods)] // The one place they are asked for.
pub fn account_home() -> Option<PathBuf> {
    dirs::home_dir()
}

/// The configuration folder (`storage.json`): `~/Library/Application
/// Support/DitoDitoInfinito` on macOS, `%APPDATA%\DitoDitoInfinito` on
/// Windows, `$XDG_CONFIG_HOME/ditoditoinfinito` (or `~/.config/…`)
/// elsewhere; `$DDI_HOME/config`; a test's own home's `config/`.
pub fn config_dir() -> Option<PathBuf> {
    base()?.config()
}

/// The platform's configuration folder ([`config_dir`]).
fn platform_config_dir() -> Option<PathBuf> {
    let env = |k: &str| {
        std::env::var_os(k)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    Some(if cfg!(target_os = "macos") {
        env("HOME")?.join("Library/Application Support/DitoDitoInfinito")
    } else if cfg!(windows) {
        env("APPDATA")?.join("DitoDitoInfinito")
    } else {
        env("XDG_CONFIG_HOME")
            .or_else(|| env("HOME").map(|h| h.join(".config")))?
            .join("ditoditoinfinito")
    })
}

/// The data folder (the play history): the platform's, or
/// `$DDI_HOME/data`, or a test's own home's `data/`.
pub fn data_dir() -> Option<PathBuf> {
    base()?.data()
}

/// The cache folder (the library's list, previews, compiled movies'
/// decoder): the platform's, or `$DDI_HOME/cache`, or a test's own
/// home's `cache/`.
pub fn cache_dir() -> Option<PathBuf> {
    base()?.cache()
}

/// The log files' folder (`crate::logging`): the cache folder's `logs/`,
/// which the cache's cap neither counts nor touches
/// (`cache::plan::LOGS`): its files are kept by their own rotation.
pub fn logs_dir() -> Option<PathBuf> {
    Some(cache_dir()?.join("logs"))
}

/// Writes `bytes` to `path` whole or not at all: its folder made, a
/// synced temporary file beside it (`<name>.<process>-<n>.tmp`, removed on a
/// failure) renamed over it.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    // A temp file of its own per write: threads may write the same file.
    static WRITES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = WRITES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(".{}-{n}.tmp", std::process::id()));
    let tmp = PathBuf::from(tmp);
    let written = std::fs::File::create(&tmp)
        .and_then(|mut f| {
            f.write_all(bytes)?;
            f.sync_all()
        })
        .and_then(|()| std::fs::rename(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}

/// The folders a package keeps the game's own files in (`assets/`,
/// `video/`, `danoni-importer/`), nearest first: the executable's folder
/// (the relocatable folder, a build's profile folder) and, for an
/// executable in a macOS app's `Contents/MacOS/`, the app's
/// `Contents/Helpers/` (executables) and `Contents/Resources/` (the rest;
/// `docs/plans/packaging.md`).
pub fn package_dirs(exe: &Path) -> Vec<PathBuf> {
    let Some(dir) = exe.parent() else {
        return Vec::new();
    };
    let mut dirs = vec![dir.to_path_buf()];
    if dir.file_name().is_some_and(|n| n == "MacOS")
        && let Some(contents) = dir.parent()
        && contents.file_name().is_some_and(|n| n == "Contents")
    {
        dirs.push(contents.join("Helpers"));
        dirs.push(contents.join("Resources"));
    }
    dirs
}

/// The Cargo profile folder (`target/<profile>/`) a test or an example
/// built there runs from: examples in `<profile>/examples/`, tests in
/// `<profile>/deps/` before Cargo 1.100 and in
/// `<profile>/build/<package>/<hash>/out/` from it on.
pub fn cargo_profile_dir(exe: &Path) -> Option<&Path> {
    let parent = exe.parent()?;
    let name = parent.file_name()?;
    if name == "deps" || name == "examples" {
        return parent.parent();
    }
    let build = exe.ancestors().nth(4)?;
    (name == "out" && build.file_name()? == "build")
        .then(|| build.parent())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_and_examples_find_their_profile_folder() {
        let profile = Path::new("/ws/target/debug");
        for exe in [
            "/ws/target/debug/deps/play-0123",
            "/ws/target/debug/examples/screenshot",
            "/ws/target/debug/build/ddi-desktop/0123/out/play-0123",
        ] {
            assert_eq!(cargo_profile_dir(Path::new(exe)), Some(profile), "{exe}");
        }
        for exe in [
            "/ws/target/debug/ddi",
            "/ws/target/debug/build/ddi-desktop/0123/run/ddi",
            "/games/ddi/ddi",
        ] {
            assert_eq!(cargo_profile_dir(Path::new(exe)), None, "{exe}");
        }
    }

    #[test]
    fn an_app_bundle_adds_its_helpers_and_resources() {
        let app = Path::new("/Applications/Dito Dito Infinito.app/Contents");
        assert_eq!(
            package_dirs(&app.join("MacOS/ddi")),
            [
                app.join("MacOS"),
                app.join("Helpers"),
                app.join("Resources")
            ]
        );
        // A plain folder, even one named MacOS outside a bundle.
        assert_eq!(
            package_dirs(Path::new("/games/ddi/ddi")),
            [PathBuf::from("/games/ddi")]
        );
        assert_eq!(
            package_dirs(Path::new("/games/MacOS/ddi")),
            [PathBuf::from("/games/MacOS")]
        );
    }

    #[test]
    fn a_file_is_written_whole_into_its_folder() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/scratch/write-whole");
        let _ = std::fs::remove_dir_all(&dir);
        let file = dir.join("a/b.json");
        write_whole(&file, b"one").unwrap();
        write_whole(&file, b"two").unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(dir.join("a")).unwrap().count(), 1);
        // A folder in the way: nothing written, no temporary file left.
        std::fs::create_dir_all(dir.join("c")).unwrap();
        assert!(write_whole(&dir.join("c"), b"x").is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
    }

    /// A build for its tests is never the player's run, even where it
    /// says it is: without `DDI_HOME` its folders are all in the
    /// process's own home under the system's temporary folder, none of
    /// them nor anything under them the player's; with it, `DDI_HOME`'s.
    #[test]
    fn a_test_never_has_the_players_folders() {
        players_run();
        assert!(!PLAYERS.load(Ordering::SeqCst));
        assert!(!players_folders());
        assert!(players_user_folders().is_none());

        let own = own_home().unwrap();
        assert!(own.is_dir());
        assert_eq!(own.parent(), homes_at(&std::env::temp_dir()).as_deref());
        let name = own.file_name().unwrap().to_str().unwrap();
        assert!(
            name.starts_with(&format!("{}-", std::process::id())),
            "{name}"
        );
        assert_eq!(own_home().as_ref(), Some(&own), "made once a process");

        let players: Vec<PathBuf> = [
            Base::Platform.config(),
            Base::Platform.data(),
            Base::Platform.cache(),
        ]
        .into_iter()
        .flatten()
        .collect();
        let folders = [
            base_for(None).unwrap().config().unwrap(),
            base_for(None).unwrap().data().unwrap(),
            base_for(None).unwrap().cache().unwrap(),
        ];
        assert_eq!(
            folders,
            [own.join("config"), own.join("data"), own.join("cache")]
        );
        for folder in &folders {
            for p in &players {
                assert!(
                    !folder.starts_with(p) && !p.starts_with(folder),
                    "{} and the player's {}",
                    folder.display(),
                    p.display()
                );
            }
        }

        let scratch = PathBuf::from("/scratch/home");
        assert_eq!(
            base_for(Some(scratch.clone())).unwrap().data(),
            Some(scratch.join("data"))
        );
    }

    /// Only Cargo's own output counts as a test's or an example's.
    #[test]
    fn a_folder_named_deps_is_not_cargos() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/scratch/own-profile");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("games/deps")).unwrap();
        assert!(!cargo_test_or_example(&root.join("games/deps/ddi")));
        std::fs::write(root.join("games/.cargo-lock"), b"").unwrap();
        assert!(cargo_test_or_example(&root.join("games/deps/ddi")));
        assert!(!cargo_test_or_example(&root.join("games/ddi")));
        // This test's own executable is Cargo's.
        assert!(cargo_test_or_example(&std::env::current_exe().unwrap()));
    }

    /// The homes of processes that have ended are removed; a live
    /// process's and anything not named as a process stay.
    #[cfg(unix)]
    #[test]
    fn the_homes_of_ended_processes_are_removed() {
        let homes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/scratch/own-homes");
        let _ = std::fs::remove_dir_all(&homes);
        // Past any process id a system gives.
        let ended = homes.join(libc::pid_t::MAX.to_string());
        let alive = homes.join(std::process::id().to_string());
        let other = homes.join("notes");
        for dir in [&ended, &alive, &other] {
            std::fs::create_dir_all(dir.join("config")).unwrap();
        }
        prune_ended(&homes, std::time::SystemTime::now());
        assert!(!ended.exists());
        assert!(alive.join("config").is_dir());
        assert!(other.is_dir());
    }
    /// The homes' folder is this user's own: named for them, private,
    /// and never a link (where it is one, there are no folders at all).
    #[cfg(unix)]
    #[test]
    fn the_homes_folder_is_the_users_own() {
        use std::os::unix::fs::PermissionsExt;
        let temp = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/scratch/own-temp");
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        // SAFETY: asks nothing of the process but its user.
        let uid = unsafe { libc::geteuid() };
        let homes = homes_at(&temp).unwrap();
        assert_eq!(homes, temp.join(format!("ddi-homes-{uid}")));
        let mode = std::fs::metadata(&homes).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        // Made wider by someone: made private again.
        std::fs::set_permissions(&homes, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(homes_at(&temp), Some(homes.clone()));
        let mode = std::fs::metadata(&homes).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        // A link in its place: refused, what it points at untouched.
        let elsewhere = temp.join("elsewhere");
        std::fs::create_dir_all(elsewhere.join("4000000")).unwrap();
        std::fs::remove_dir_all(&homes).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &homes).unwrap();
        assert_eq!(homes_at(&temp), None);
        assert!(elsewhere.join("4000000").is_dir());
    }

    /// A home whose process holds its lock stays whatever its name; one
    /// whose lock is free goes once its lock file is older than a moment
    /// (a home just made is not locked yet), on every system.
    #[test]
    fn a_home_goes_once_nothing_holds_its_lock() {
        let homes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/scratch/own-locks");
        let _ = std::fs::remove_dir_all(&homes);
        let at = |name: &str| {
            let dir = homes.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(ALIVE), b"").unwrap();
            dir
        };
        let held = at("1-a1");
        let lock = std::fs::File::options()
            .write(true)
            .open(held.join(ALIVE))
            .unwrap();
        lock.lock().unwrap();
        let ended = at("2-b2");
        let fresh = at("3-c3");
        let now = std::time::SystemTime::now();
        let old = now - std::time::Duration::from_secs(2 * HOME_GRACE_S);
        for dir in [&held, &ended] {
            std::fs::File::options()
                .append(true)
                .open(dir.join(ALIVE))
                .unwrap()
                .set_modified(old)
                .unwrap();
        }
        // Not named as a home: never looked at.
        let notes = homes.join("notes-1");
        std::fs::create_dir_all(&notes).unwrap();
        prune_ended(&homes, now);
        assert!(notes.is_dir());
        assert!(held.join(ALIVE).is_file(), "its process holds it");
        assert!(!ended.exists(), "nothing holds it");
        assert!(fresh.is_dir(), "just made");
        drop(lock);
    }
}
