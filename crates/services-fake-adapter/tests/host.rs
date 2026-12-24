//! The host (`ddi_services_host`) against the fake adapter Cargo builds
//! for these tests, copied into a package's folder of their own: a
//! missing adapter, one of another major version, one whose table is too
//! small, one with no table, one with a null function or a misaligned
//! table, a working one, an account that changes
//! under a request, and online capabilities that fail closed. Without a
//! platform, an SDK or an account.
//!
//! The fake's behavior is chosen by `DDI_FAKE_ADAPTER` as its entry point
//! is called: the tests here take turns ([`TURN`]).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use ddi_platform::services::{Capabilities, Event, Identity, Services, TextField};
use ddi_services_host::{ADAPTER_FILE, Adapter, EVENTS_MOST, LoadError, REQUESTS_MOST, locate};

/// One test at a time sets the fake's mode and loads it.
static TURN: Mutex<()> = Mutex::new(());

fn turn(mode: &str) -> MutexGuard<'static, ()> {
    let guard = TURN.lock().unwrap_or_else(|p| p.into_inner());
    // SAFETY: the tests that read or write the environment hold `TURN`.
    unsafe { std::env::set_var("DDI_FAKE_ADAPTER", mode) };
    guard
}

/// The fake adapter library Cargo built for this test.
fn built() -> PathBuf {
    library("ddi_services_fake_adapter")
}

/// The library `name` (the fake adapter, or its example) Cargo built for
/// this test: beside the test's own build, in
/// `build/ddi-services-fake-adapter/<hash>/out/` (or in `deps/` where
/// Cargo keeps tests there) or in `examples/`, the newest.
fn library(name: &str) -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let file = format!(
        "{}{name}.{}",
        std::env::consts::DLL_PREFIX,
        std::env::consts::DLL_EXTENSION
    );
    let mut found: Vec<PathBuf> = Vec::new();
    for dir in exe.ancestors().take(6) {
        found.push(dir.join(&file));
        found.push(dir.join("examples").join(&file));
        if let Ok(entries) = std::fs::read_dir(dir) {
            for e in entries.flatten() {
                found.push(e.path().join("out").join(&file));
            }
        }
    }
    found
        .into_iter()
        .filter(|p| p.is_file())
        .max_by_key(|p| std::fs::metadata(p).and_then(|m| m.modified()).ok())
        .unwrap_or_else(|| {
            panic!(
                "{file} built beside {} (`cargo test --test host` alone builds no example)",
                exe.display()
            )
        })
}

/// The broken adapter `name` the build script made for these tests.
#[cfg(unix)]
fn broken(name: &str) -> PathBuf {
    Path::new(env!("OUT_DIR")).join(name)
}

/// A package's folder with the fake adapter in it under the adapter's
/// name, for as long as it is held.
fn package() -> Scratch {
    let dir = scratch("package");
    std::fs::copy(built(), dir.join(ADAPTER_FILE)).unwrap();
    dir
}

/// A folder of a test's own, removed with all in it when the test ends,
/// however it ends.
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // One a test shut is opened again, to be looked into.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
        }
        // Best effort: Windows keeps a file that is loaded.
        let _ = std::fs::remove_dir_all(&self.0);
        if let Some(process) = self.0.parent() {
            // Where it was the last of this process's.
            let _ = std::fs::remove_dir(process);
        }
    }
}

fn scratch(name: &str) -> Scratch {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("services-{}", std::process::id()))
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Scratch(dir.canonicalize().unwrap())
}

fn field() -> TextField {
    TextField {
        x: 10.0,
        y: 20.0,
        width: 300.0,
        height: 40.0,
        multiline: false,
    }
}

/// A test's folder goes with it, a failed one's too, shut or not.
#[test]
fn a_test_s_folder_goes_with_it() {
    let _turn = turn("working");
    let mut at = PathBuf::new();
    let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let dir = scratch("goes");
        at = dir.to_path_buf();
        std::fs::write(dir.join("file"), b"x").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&*dir, std::fs::Permissions::from_mode(0o000)).unwrap();
        }
        std::panic::resume_unwind(Box::new("the test failed"));
    }));
    assert!(failed.is_err() && at.is_absolute());
    assert!(!at.exists());
}

#[test]
fn the_entry_point_is_the_contract_s() {
    let name = std::ffi::CStr::from_bytes_with_nul(ddi_services_abi::ENTRY).unwrap();
    assert_eq!(name.to_str().unwrap(), "ddi_services_entry");
    let _: ddi_services_abi::Entry = ddi_services_fake_adapter::ddi_services_entry;
}

#[test]
fn a_missing_adapter_is_none_and_no_relative_folder_is_looked_in() {
    let _turn = turn("working");
    let empty = scratch("empty");
    // The adapter in the working directory: a relative folder is never
    // looked in, and an empty package has none.
    let elsewhere = scratch("elsewhere");
    std::fs::copy(built(), elsewhere.join(ADAPTER_FILE)).unwrap();
    let cwd = std::env::current_dir().unwrap();
    std::env::set_current_dir(&*elsewhere).unwrap();
    let loaded = Adapter::load(&empty);
    let relative = Adapter::load(Path::new("."));
    std::env::set_current_dir(cwd).unwrap();
    assert_eq!(loaded.err(), Some(LoadError::Missing));
    assert_eq!(relative.err(), Some(LoadError::NotAbsolute));
}

/// The variable the system's loader searches by a library's name
/// (macOS's `DYLD_LIBRARY_PATH`, Linux's `LD_LIBRARY_PATH`, Windows'
/// `PATH`).
const SEARCH: &str = if cfg!(target_os = "macos") {
    "DYLD_LIBRARY_PATH"
} else if cfg!(windows) {
    "PATH"
} else {
    "LD_LIBRARY_PATH"
};

/// Set in the child [`load_in_a_child`] starts: the package it loads from.
const CHILD: &str = "DDI_FAKE_CHILD_PACKAGE";

/// Runs `test` of this binary again in a process of its own, with the
/// loader's search variable naming `folder` as it starts (a loader reads
/// it then) and the impostor's marker at `marker`: what the child said of
/// its load of [`package`]'s adapter.
fn load_in_a_child(test: &str, folder: &Path, marker: &Path) -> String {
    let package = package();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture", "--test-threads=1"])
        .env(CHILD, &*package)
        .env(SEARCH, folder)
        .env("DDI_FAKE_MARKER", marker)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let printed = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{said}{printed}");
    said
}

/// [`load_in_a_child`]'s child: loads and says how it went. Whether this
/// process is one.
fn is_the_child() -> bool {
    let Some(package) = std::env::var_os(CHILD) else {
        return false;
    };
    let _turn = turn("working");
    match Adapter::load(Path::new(&package)) {
        Ok(_) => println!("child: loaded"),
        Err(e) => println!("child: refused {e:?}"),
    }
    true
}

/// A library of the adapter's name in a folder the loader's search
/// variable names is not looked at: macOS's loader looks there by the
/// last part of the name it is given (in a process without the hardened
/// runtime), and the host gives it the open file's, not the adapter's.
#[test]
fn a_library_of_the_adapters_name_elsewhere_is_not_opened() {
    if is_the_child() {
        return;
    }
    let _turn = turn("working");
    let elsewhere = scratch("search-elsewhere");
    std::fs::copy(library("impostor"), elsewhere.join(ADAPTER_FILE)).unwrap();
    let marker = elsewhere.join("marker");
    let said = load_in_a_child(
        "a_library_of_the_adapters_name_elsewhere_is_not_opened",
        &elsewhere,
        &marker,
    );
    assert!(said.contains("child: loaded"), "{said}");
    assert!(!marker.exists(), "the other library was opened");
}

/// Libraries under every name the open file may have, in such a folder:
/// macOS's loader would take one, so the host refuses before it opens
/// anything; Linux's searches for no path with a slash in it, so there
/// the package's file loads. None of the libraries' code runs either way.
#[cfg(unix)]
#[test]
fn a_library_of_the_open_files_name_elsewhere_is_not_opened() {
    if is_the_child() {
        return;
    }
    let _turn = turn("working");
    let elsewhere = scratch("search-numbers");
    for n in 0..64 {
        std::fs::copy(library("impostor"), elsewhere.join(n.to_string())).unwrap();
    }
    let marker = elsewhere.join("marker");
    let said = load_in_a_child(
        "a_library_of_the_open_files_name_elsewhere_is_not_opened",
        &elsewhere,
        &marker,
    );
    let expected = if cfg!(target_os = "macos") {
        "child: refused Elsewhere"
    } else {
        "child: loaded"
    };
    assert!(said.contains(expected), "{said}");
    assert!(!marker.exists(), "another library was opened");
}

/// Another file put in the adapter's place between the check and the
/// loading: the file checked is the one loaded, and nothing of the other
/// runs. (Windows does not let it be replaced meanwhile.)
#[test]
fn a_file_put_in_the_adapters_place_after_the_check_never_runs() {
    let _turn = turn("working");
    let dir = scratch("swapped");
    std::fs::copy(built(), dir.join(ADAPTER_FILE)).unwrap();
    std::fs::copy(library("impostor"), dir.join("impostor")).unwrap();
    let marker = dir.join("marker");
    // SAFETY: the tests that read or write the environment hold `TURN`.
    unsafe { std::env::set_var("DDI_FAKE_MARKER", &marker) };
    let located = locate(&dir).unwrap();
    let swapped = std::fs::rename(dir.join("impostor"), dir.join(ADAPTER_FILE));
    assert_eq!(swapped.is_ok(), cfg!(unix), "{swapped:?}");
    let loaded = located.load();
    assert_eq!(loaded.err(), None);
    assert!(!marker.exists(), "the file put in its place was opened");
    // The impostor says so where it is opened: checked itself, it is the
    // package's file.
    if cfg!(unix) {
        assert!(Adapter::load(&dir).is_ok());
        assert!(marker.exists());
    }
    // SAFETY: as above.
    unsafe { std::env::remove_var("DDI_FAKE_MARKER") };
}

#[test]
fn a_link_out_of_the_package_and_a_relative_escape_are_refused() {
    let _turn = turn("working");
    #[cfg(unix)]
    {
        let real = package();
        let linked = scratch("linked");
        std::os::unix::fs::symlink(real.join(ADAPTER_FILE), linked.join(ADAPTER_FILE)).unwrap();
        assert_eq!(Adapter::load(&linked).err(), Some(LoadError::Link));
    }
    let _real = package();
    let below = scratch("below");
    let escape = below.join("..").join("package");
    assert_eq!(Adapter::load(&escape).err(), Some(LoadError::Escapes));
}

#[test]
fn another_major_version_or_a_short_table_or_none_is_refused() {
    for (mode, refused) in [
        ("major", LoadError::Major { major: 2 }),
        ("short", LoadError::TooSmall { size: 8 }),
        ("none", LoadError::NoTable),
    ] {
        let _turn = turn(mode);
        assert_eq!(Adapter::load(&package()).err(), Some(refused), "{mode}");
    }
}

/// A table with a null function is refused before anything of it is
/// called, naming the function; so is one with another library's
/// function or with an address that is nobody's just below the adapter's
/// own, and a table at an address not aligned for one, before it is read.
#[test]
fn a_null_entry_or_a_misaligned_table_is_refused() {
    for (mode, refused) in [
        ("null-poll", LoadError::NullEntry { entry: "poll" }),
        ("misaligned", LoadError::Misaligned),
        #[cfg(unix)]
        ("foreign-poll", LoadError::Foreign { entry: "poll" }),
        #[cfg(target_os = "macos")]
        ("stray-poll", LoadError::Foreign { entry: "poll" }),
    ] {
        let _turn = turn(mode);
        assert_eq!(Adapter::load(&package()).err(), Some(refused), "{mode}");
    }
}

/// An entry point whose symbol is there and null is no entry point: it is
/// refused as such, before it is taken for a function.
#[cfg(unix)]
#[test]
fn a_null_entry_point_is_none() {
    let _turn = turn("working");
    let dir = scratch("null-entry");
    std::fs::copy(broken("null_entry"), dir.join(ADAPTER_FILE)).unwrap();
    assert_eq!(Adapter::load(&dir).err(), Some(LoadError::NoEntry));
}

/// An adapter that needs a function no library has is refused at load,
/// before anything of it is called: not taken, to end the game at the
/// first call that wants the function.
#[cfg(unix)]
#[test]
fn an_adapter_that_lacks_a_symbol_is_refused_at_load() {
    let _turn = turn("working");
    let dir = scratch("unbound");
    std::fs::copy(broken("unbound"), dir.join(ADAPTER_FILE)).unwrap();
    assert_eq!(
        Adapter::load(&dir).err(),
        Some(LoadError::Open(ddi_services_host::Cause::Refused))
    );
}

#[test]
fn a_working_adapter_offers_what_it_says_once_started() {
    let _turn = turn("working");
    let adapter = Adapter::load(&package()).unwrap();
    assert_eq!(adapter.version(), (1, 0));
    assert!(!adapter.restart_check());
    // Nothing before it starts.
    assert_eq!(adapter.identity(), Identity::Unknown);
    assert_eq!(adapter.capabilities(), Capabilities::NONE);
    assert_eq!(adapter.unlock("FREEPLAY_CLEAR"), None);
    assert!(adapter.initialize());
    assert_eq!(
        adapter.identity(),
        Identity::Known {
            account: 7,
            generation: 1
        }
    );
    assert_eq!(
        adapter.capabilities(),
        Capabilities {
            achievements: true,
            overlay: true,
            text_entry: true,
            online_identity: true,
        }
    );
    assert!(adapter.overlay_shown());
    assert_eq!(
        adapter.poll(),
        [Event::AccountChanged { generation: 1 }, Event::OverlayShown]
    );
    // Each done by the id it was given.
    let goal = adapter.unlock("FREEPLAY_CLEAR").expect("taken");
    let text = adapter.request_text_entry(field()).expect("taken");
    assert!(goal != 0 && text != 0 && goal != text);
    assert!(adapter.poll().is_empty());
    assert_eq!(adapter.done(), [(goal, true), (text, true)]);
    adapter.shutdown();
    assert_eq!(adapter.capabilities(), Capabilities::NONE);
    assert_eq!(adapter.unlock("FREEPLAY_CLEAR"), None);
}

/// The adapter is read as it starts and once a poll: whatever a frame
/// asks between two polls, the answers are the last one's.
#[test]
fn the_adapter_is_read_once_a_poll() {
    let _turn = turn("restless");
    let adapter = Adapter::load(&package()).unwrap();
    assert!(adapter.initialize());
    let now = || match adapter.identity() {
        Identity::Known { generation, .. } => generation,
        other => panic!("{other:?}"),
    };
    assert_eq!(now(), 1);
    for frame in 2..5 {
        adapter.poll();
        for _ in 0..3 {
            assert!(adapter.capabilities().achievements);
            assert!(adapter.overlay_shown());
            assert!(adapter.unlock("FREEPLAY_CLEAR").is_some());
            adapter.done();
            // Each read of this adapter raises the generation by one.
            assert_eq!(now(), frame);
        }
    }
}

/// An adapter that fills the buffer at every read: a poll gives what one
/// read holds (and the start's), the rest at the next.
#[test]
fn an_adapter_that_floods_is_read_a_bounded_number_a_poll() {
    let _turn = turn("flood");
    let adapter = Adapter::load(&package()).unwrap();
    assert!(adapter.initialize());
    let events = adapter.poll();
    assert_eq!(events[0], Event::AccountChanged { generation: 1 });
    assert!(events.len() <= 2 * 64 && events.len() <= EVENTS_MOST);
    assert_eq!(adapter.poll().len(), 64);
    let services: &dyn Services = &adapter;
    assert_eq!(services.events_dropped(), 0);
}

/// The overlay said to be shown while it is shown is no news.
#[test]
fn the_overlay_is_told_when_it_changes_alone() {
    let _turn = turn("insists");
    let adapter = Adapter::load(&package()).unwrap();
    assert!(adapter.initialize());
    assert_eq!(
        adapter.poll(),
        [Event::AccountChanged { generation: 1 }, Event::OverlayShown]
    );
    assert!(adapter.poll().is_empty());
    assert!(adapter.overlay_shown());
}

/// The overlay is no account's: it is told whatever generation its event
/// carries.
#[test]
fn the_overlay_is_told_under_any_generation() {
    let _turn = turn("untagged");
    let adapter = Adapter::load(&package()).unwrap();
    assert!(adapter.initialize());
    assert_eq!(
        adapter.poll(),
        [Event::AccountChanged { generation: 1 }, Event::OverlayShown]
    );
    assert!(adapter.overlay_shown());
}

/// Requests an adapter never says are done, and requests done that the
/// game never asks about: the host keeps the newest [`REQUESTS_MOST`] of
/// either and counts the rest.
#[test]
fn the_requests_kept_are_bounded() {
    let more = 10;
    for mode in ["never-done", "working"] {
        let _turn = turn(mode);
        let adapter = Adapter::load(&package()).unwrap();
        assert!(adapter.initialize());
        for _ in 0..REQUESTS_MOST + more {
            assert!(adapter.unlock("FREEPLAY_CLEAR").is_some());
            let _ = adapter.poll();
        }
        assert_eq!(adapter.requests_dropped(), more as u64, "{mode}");
        // As a holder of any services asks for them.
        let services: &dyn Services = &adapter;
        let kept = if mode == "working" { REQUESTS_MOST } else { 0 };
        assert_eq!(services.done().len(), kept, "{mode}");
        assert!(services.done().is_empty(), "given once");
    }
}

/// Every call the game may make of `adapter`, all of them.
fn ask_everything(adapter: &Adapter) {
    adapter.restart_check();
    adapter.initialize();
    adapter.identity();
    adapter.capabilities();
    adapter.unlock("FREEPLAY_CLEAR");
    adapter.request_text_entry(field());
    adapter.overlay_shown();
    adapter.done();
    adapter.poll();
    adapter.shutdown();
}

/// Services that ended, and services that never started, are over: the
/// adapter's functions are not called again, whatever the game asks, and
/// nothing is offered or left to tell.
#[test]
fn nothing_is_called_once_the_services_are_over() {
    for (mode, first) in [
        (
            "working",
            "restart_check initialize poll capabilities submit shutdown",
        ),
        ("unavailable", "restart_check initialize"),
    ] {
        let _turn = turn(mode);
        let folder = scratch("calls");
        let calls = folder.join("calls");
        // SAFETY: the tests that read or write the environment hold
        // `TURN`.
        unsafe { std::env::set_var("DDI_FAKE_CALLS", &calls) };
        let called = || {
            let calls = std::fs::read_to_string(&calls).unwrap();
            calls.lines().collect::<Vec<_>>().join(" ")
        };
        let adapter = Adapter::load(&package()).unwrap();
        adapter.restart_check();
        let started = adapter.initialize();
        assert_eq!(started, mode == "working");
        assert_eq!(adapter.unlock("FREEPLAY_CLEAR").is_some(), started);
        adapter.shutdown();
        assert_eq!(called(), first, "{mode}");
        for _ in 0..2 {
            ask_everything(&adapter);
        }
        assert!(!adapter.initialize());
        assert_eq!(adapter.identity(), Identity::Unknown);
        assert!(!adapter.overlay_shown());
        assert!(adapter.poll().is_empty() && adapter.done().is_empty());
        drop(adapter);
        assert_eq!(called(), first, "{mode}, over");
        // SAFETY: as above.
        unsafe { std::env::remove_var("DDI_FAKE_CALLS") };
    }
}

#[test]
fn a_relaunch_asked_is_told() {
    let _turn = turn("relaunch");
    let adapter = Adapter::load(&package()).unwrap();
    assert!(adapter.restart_check());
}

#[test]
fn what_an_older_account_asked_is_dropped() {
    let _turn = turn("switch");
    let adapter = Adapter::load(&package()).unwrap();
    assert!(adapter.initialize());
    assert_eq!(
        adapter.identity(),
        Identity::Known {
            account: 7,
            generation: 1
        }
    );
    adapter.poll();
    // Asked under generation 1; the account changes before it is done.
    assert!(adapter.unlock("SONG_VARIETY").is_some());
    assert_eq!(adapter.poll(), [Event::AccountChanged { generation: 2 }]);
    assert!(
        adapter.done().is_empty(),
        "generation 1's request is dropped"
    );
    assert_eq!(
        adapter.identity(),
        Identity::Known {
            account: 8,
            generation: 2
        }
    );
    // Asked under generation 2: done.
    assert!(adapter.unlock("SONG_VARIETY").is_some());
    assert!(adapter.poll().is_empty());
    assert_eq!(adapter.done().len(), 1);
}

/// A request's end counts under the player's generation alone: one under a
/// generation no account has yet says nothing of what was asked.
#[test]
fn a_request_s_end_under_a_generation_to_come_is_dropped() {
    for (mode, done) in [("working", 1), ("early", 0)] {
        let _turn = turn(mode);
        let adapter = Adapter::load(&package()).unwrap();
        assert!(adapter.initialize());
        assert!(adapter.unlock("SONG_VARIETY").is_some());
        assert_eq!(adapter.poll().len(), 2, "{mode}: the start's events alone");
        assert_eq!(adapter.done().len(), done, "{mode}");
        assert_eq!(
            adapter.identity(),
            Identity::Known {
                account: 7,
                generation: 1
            },
            "{mode}: the account is as it was"
        );
    }
}

#[test]
fn online_capabilities_fail_closed() {
    // Started, the player unknown: nothing tied to the player.
    {
        let _turn = turn("unknown");
        let adapter = Adapter::load(&package()).unwrap();
        assert!(adapter.initialize());
        assert_eq!(adapter.identity(), Identity::Unknown);
        let c = adapter.capabilities();
        assert!(!c.online_identity && !c.achievements);
        assert!(c.overlay);
        assert_eq!(adapter.unlock("FREEPLAY_CLEAR"), None);
    }
    // Not started: nothing at all.
    {
        let _turn = turn("unavailable");
        let adapter = Adapter::load(&package()).unwrap();
        assert!(!adapter.initialize());
        assert_eq!(adapter.identity(), Identity::Unknown);
        assert_eq!(adapter.capabilities(), Capabilities::NONE);
        assert_eq!(adapter.request_text_entry(field()), None);
    }
    // Another major version: no adapter, so the game has none of its
    // services, as with no adapter at all.
    {
        let _turn = turn("major");
        assert!(Adapter::load(&package()).is_err());
    }
}

/// What a refusal says names no folder: every error the fake's faults
/// and the package's own make, shown and debugged, has no path
/// separator in it (no path, no system message carrying one).
#[test]
fn a_refusal_names_no_path() {
    let mut errors = Vec::new();
    for mode in ["major", "short", "none", "null-poll", "misaligned"] {
        let _turn = turn(mode);
        errors.push(Adapter::load(&package()).err());
    }
    let _turn = turn("working");
    errors.push(Adapter::load(&scratch("no-adapter")).err());
    errors.push(Adapter::load(Path::new("relative")).err());
    errors.push(Adapter::load(&package().join("..").join("package")).err());
    let junk = scratch("junk");
    std::fs::write(junk.join(ADAPTER_FILE), b"not a library").unwrap();
    errors.push(Adapter::load(&junk).err());
    let folder = scratch("folder");
    std::fs::create_dir(folder.join(ADAPTER_FILE)).unwrap();
    errors.push(Adapter::load(&folder).err());
    #[cfg(unix)]
    {
        let linked = scratch("linked-out");
        let real = package();
        std::os::unix::fs::symlink(real.join(ADAPTER_FILE), linked.join(ADAPTER_FILE)).unwrap();
        errors.push(Adapter::load(&linked).err());
        // A folder the system will not let it look in: a file system
        // error, by its kind.
        use ddi_services_host::Cause;
        use std::os::unix::fs::PermissionsExt;
        let shut = scratch("shut");
        std::fs::copy(built(), shut.join(ADAPTER_FILE)).unwrap();
        std::fs::set_permissions(&*shut, std::fs::Permissions::from_mode(0o000)).unwrap();
        match Adapter::load(&shut) {
            Err(refused) => {
                let denied = Cause::Io(std::io::ErrorKind::PermissionDenied);
                assert_eq!(refused, LoadError::Open(denied));
                errors.push(Some(refused));
            }
            // An administrator (a container's root) is let in all the same.
            Ok(_) => assert!(shut.join(ADAPTER_FILE).exists(), "loaded, yet kept out"),
        }
    }
    // Where the system loads another file, or would.
    errors.push(Some(LoadError::Elsewhere));
    for e in errors {
        let e = e.expect("refused");
        for said in [e.to_string(), format!("{e:?}")] {
            assert!(
                !said.contains('/') && !said.contains('\\'),
                "a path in {said:?}"
            );
        }
    }
}
