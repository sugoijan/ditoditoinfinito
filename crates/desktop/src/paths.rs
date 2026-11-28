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
/// ([`cargo_test_or_example`]) stay out of them even if they call `run`.
pub(crate) fn players_run() {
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
/// `DDI_HOME`: `ddi-homes/<process id>/` in the system's temporary
/// folder, emptied and made the first time it is asked for, then the
/// same for the life of the process. The homes of processes that have
/// ended are removed as it is made (on Unix, where whether a process is
/// alive can be asked). None where it cannot be made: the run then has
/// no folders at all, as one without a home.
pub fn own_home() -> Option<PathBuf> {
    static OWN: OnceLock<Option<PathBuf>> = OnceLock::new();
    OWN.get_or_init(|| {
        let homes = std::env::temp_dir().join("ddi-homes");
        prune_ended(&homes);
        let dir = homes.join(std::process::id().to_string());
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).ok()?;
        Some(dir)
    })
    .clone()
}

/// Removes the homes in `homes` of processes that have ended.
fn prune_ended(homes: &Path) {
    #[cfg(unix)]
    {
        let Ok(entries) = std::fs::read_dir(homes) else {
            return;
        };
        for entry in entries.flatten() {
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|n| n.parse::<libc::pid_t>().ok())
                .filter(|&p| p > 0)
            else {
                continue;
            };
            // SAFETY: signal 0 sends nothing; it only asks whether the
            // process is there.
            let gone = unsafe { libc::kill(pid, 0) } == -1
                && std::io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH);
            if gone {
                let _ = std::fs::remove_dir_all(entry.path());
            }
        }
    }
    #[cfg(not(unix))]
    let _ = homes;
}

/// The player's own home folder and application-data folder (macOS's
/// `~/Library/Application Support`, Windows's `%APPDATA%`), where the
/// first start's offer looks for other games' song folders
/// (`crate::library::offer`): only for the player's own run, never for
/// a test's, whatever its `DDI_HOME`.
#[allow(clippy::disallowed_methods)] // The one place they are asked for.
pub fn players_user_folders() -> Option<(Option<PathBuf>, Option<PathBuf>)> {
    PLAYERS
        .load(Ordering::SeqCst)
        .then(|| (dirs::home_dir(), dirs::data_dir()))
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
        assert_eq!(
            own,
            std::env::temp_dir()
                .join("ddi-homes")
                .join(std::process::id().to_string())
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
        prune_ended(&homes);
        assert!(!ended.exists());
        assert!(alive.join("config").is_dir());
        assert!(other.is_dir());
    }
}
