//! One app a data folder, between processes (`ddi_desktop::instance`):
//! each "app" here is this test binary started again as [`child`], which
//! does what `ddi_desktop::run` does first about the folder's lock
//! (`instance::start`, with the run's flags) and then waits, with no
//! window, no sound and no settings read. Every home is a scratch folder
//! (`target/scratch/lock/`), and with `DDI_HOME` set an app that does not
//! start says so on stderr alone, never in a dialog.

use std::io::{BufRead as _, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ddi_desktop::instance;

/// An app's flags, for [`child`].
const ARGS: &str = "DDI_INSTANCE_ARGS";
/// Set for [`child`]: it starts `sleep` before it reports, as the app
/// starts its helpers.
const SPAWNS: &str = "DDI_INSTANCE_SPAWNS";

/// Not a test of its own: the process the tests below start. It does
/// nothing unless [`ARGS`] is set.
#[test]
fn child() {
    let Ok(args) = std::env::var(ARGS) else {
        return;
    };
    let args: Vec<String> = args.split_whitespace().map(String::from).collect();
    // Ends the process with `EXIT_RUNNING` where another has the folder.
    instance::start(&args);
    if std::env::var_os(SPAWNS).is_some() {
        let mut helper = Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("sleep");
        println!("spawned {}", helper.id());
        // Reaped if it ends first, as the app's are (`os::open_url`).
        std::thread::spawn(move || {
            let _ = helper.wait();
        });
    }
    println!("started {}", instance::held());
    // Until it is killed or told to go.
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
    std::process::exit(0);
}

/// A scratch home of a test's own, emptied.
fn home(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/scratch/lock/process")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// Waits until the folder at `home` can be had (its lock asked for and
/// let go at once, as a next app would ask), at most 10 s: how long that
/// took. A killed app's lock is let go by the system, which on macOS may
/// be a moment after the app was reaped.
fn wait_free(home: &Path) -> Duration {
    let config = home.join("config");
    let t = std::time::Instant::now();
    loop {
        if let instance::Claim::Ours(lock) = instance::claim(&config) {
            drop(lock);
            return t.elapsed();
        }
        assert!(
            t.elapsed() < Duration::from_secs(10),
            "{} still locked 10 s after its app was killed",
            config.display()
        );
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// A started [`child`] and what it prints: its stdout's lines as they
/// come, its stderr gathered (what a refusal or a crash says).
struct App {
    child: Child,
    lines: Receiver<String>,
    stderr: Arc<Mutex<String>>,
    /// Its stdout ended (it ended, or is ending).
    closed: std::cell::Cell<bool>,
}

impl App {
    fn start(home: &Path, args: &str, spawns: bool) -> App {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["child", "--exact", "--nocapture", "--test-threads=1"])
            .env("DDI_HOME", home)
            .env(ARGS, args)
            .env_remove(SPAWNS)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if spawns {
            command.env(SPAWNS, "1");
        }
        let mut child = command.spawn().unwrap();
        let out = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let err = child.stderr.take().unwrap();
        let stderr = Arc::new(Mutex::new(String::new()));
        let gathered = stderr.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(err).lines().map_while(Result::ok) {
                let mut s = gathered.lock().unwrap();
                s.push_str(&line);
                s.push('\n');
            }
        });
        App {
            child,
            lines,
            stderr,
            closed: std::cell::Cell::new(false),
        }
    }

    /// Why it said nothing more, for a failure's message: its exit
    /// status once its stdout ended (a refusal is `EXIT_RUNNING`, a crash
    /// a signal or a panic's 101) and what it said on stderr.
    fn told(&mut self) -> String {
        let status = if self.closed.get() {
            self.child
                .wait()
                .map(|s| format!("{s}"))
                .unwrap_or_default()
        } else {
            "still running".to_string()
        };
        // Its stderr read to its end where it ended.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while self.closed.get()
            && Arc::strong_count(&self.stderr) > 1
            && std::time::Instant::now() < deadline
        {
            std::thread::sleep(Duration::from_millis(10));
        }
        format!("status {status}; stderr:\n{}", self.stderr.lock().unwrap())
    }

    /// What follows `word` on the next line saying it (the test harness
    /// writes its own words before the child's first), within the time a
    /// loaded machine may take to start a process.
    fn line(&self, word: &str) -> Option<String> {
        loop {
            let line = match self.lines.recv_timeout(Duration::from_secs(60)) {
                Ok(line) => line,
                Err(RecvTimeoutError::Disconnected) => {
                    self.closed.set(true);
                    return None;
                }
                Err(RecvTimeoutError::Timeout) => return None,
            };
            if let Some((_, rest)) = line.split_once(word) {
                return Some(rest.trim().to_string());
            }
        }
    }

    /// Started: whether it has its folder's lock.
    fn started(&self) -> Option<bool> {
        self.line("started ").map(|held| held == "true")
    }

    /// Killed outright, as a crash (SIGKILL on Unix): nothing of its own
    /// runs to release anything.
    fn kill(mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }

    /// Its exit status and what it said on stderr, once it ended by
    /// itself.
    fn ended(mut self) -> (Option<i32>, String) {
        let status = self.child.wait().unwrap();
        // Its stderr read to its end.
        while Arc::strong_count(&self.stderr) > 1 {
            std::thread::sleep(Duration::from_millis(10));
        }
        let said = self.stderr.lock().unwrap().clone();
        (status.code(), said)
    }
}

#[test]
fn a_second_app_on_one_folder_does_not_start_until_the_first_is_gone() {
    let home = home("second");
    let mut first = App::start(&home, "--silent --seconds 5", false);
    let started = first.started();
    assert_eq!(started, Some(true), "{}", first.told());
    let lock = home.join("config").join(instance::FILE);
    assert!(lock.is_file());

    // The same folder: no start, the status, and the line naming the
    // folder and the process that has it.
    let second = App::start(&home, "", false);
    let pid = first.child.id();
    let (status, said) = second.ended();
    assert_eq!(status, Some(instance::EXIT_RUNNING), "{said}");
    let line = said
        .lines()
        .find(|l| l.contains("already running"))
        .unwrap_or_else(|| panic!("no line: {said}"));
    assert!(
        line.contains(&home.join("config").display().to_string()),
        "{line}"
    );
    if cfg!(windows) {
        // Windows refuses reads of a locked file: the line cannot name
        // the process there.
        let _ = pid;
        assert!(line.contains("(another process)"), "{line}");
    } else {
        assert!(line.contains(&format!("process {pid},")), "{line}");
    }
    // Still the first's: asking changed nothing.
    let third = App::start(&home, "--play song --auto", false);
    assert_eq!(third.ended().0, Some(instance::EXIT_RUNNING));

    // The first killed outright: the system released its lock, the file
    // stays, and a new app starts.
    first.kill();
    assert!(lock.is_file());
    wait_free(&home);
    let mut next = App::start(&home, "", false);
    let started = next.started();
    assert_eq!(started, Some(true), "{}", next.told());
    next.kill();
}

#[test]
fn utilities_and_other_folders_run_beside_the_app() {
    let home = home("beside");
    let mut app = App::start(&home, "", false);
    let started = app.started();
    assert_eq!(started, Some(true), "{}", app.told());
    // The runs that open no window take no lock and are not refused.
    for args in [
        "--shares",
        "--mp-bots --host",
        "--share pack:Mine",
        "--delete-share abc",
        "--video-check movie.mp4",
        "--danoni-bundle-info",
        "--danoni-importer-check",
    ] {
        let mut utility = App::start(&home, args, false);
        let started = utility.started();
        assert_eq!(started, Some(false), "{args}: {}", utility.told());
        utility.kill();
    }
    // A home of its own is a second, independent app.
    let mut other = App::start(&self::home("beside-other"), "", false);
    let started = other.started();
    assert_eq!(started, Some(true), "{}", other.told());
    // And the first still has its folder.
    let second = App::start(&home, "", false);
    assert_eq!(second.ended().0, Some(instance::EXIT_RUNNING));
    other.kill();
    app.kill();
}

/// A process the app started (the video decoder, the importer's helper,
/// the browser's command) does not inherit the lock: it may outlive the
/// app without keeping the folder.
#[cfg(unix)]
#[test]
fn a_process_the_app_started_does_not_keep_the_lock() {
    let home = home("inherit");
    let mut app = App::start(&home, "", true);
    let helper = app.line("spawned ");
    let helper: i32 = match helper {
        Some(h) => h.parse().unwrap(),
        None => panic!("no helper: {}", app.told()),
    };
    let started = app.started();
    assert_eq!(started, Some(true), "{}", app.told());
    app.kill();
    // SAFETY: signal 0 only asks whether the process is there.
    let alive = |pid: i32| unsafe { libc::kill(pid, 0) } == 0;
    assert!(alive(helper), "the helper went with the app");
    // The system lets the lock go once nothing has its file open, which
    // on macOS may be a few milliseconds after the killed app was reaped
    // (where it had a thread waiting on its helper): the folder is waited
    // for, as a player's next start finds it, the helper still alive.
    let freed = wait_free(&home);
    let mut next = App::start(&home, "", false);
    let started = next.started();
    let outlived = alive(helper);
    // SAFETY: the `sleep` this test's app started.
    unsafe { libc::kill(helper, libc::SIGKILL) };
    assert_eq!(started, Some(true), "{}", next.told());
    assert!(
        outlived,
        "the helper ended before the next app started (the lock free after {freed:?})"
    );
    next.kill();
}
