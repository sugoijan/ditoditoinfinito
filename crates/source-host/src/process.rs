//! A plugin's process and its three pipes: frames written on a thread of
//! their own (from a short queue: a plugin that stops reading fills it),
//! frames read on another (into a queue of two: a plugin that floods is
//! held back by its own pipe), and the last 32 KiB of its diagnostics.
//! The threads are never joined: a pipe a plugin's own children keep open
//! cannot hold the game up. The process is killed and reaped when the
//! connection is dropped.

use std::collections::VecDeque;
use std::io::Read as _;
use std::path::Path;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ddi_source_protocol::frame::{self, WireError};
use ddi_source_protocol::{AppMessage, PluginMessage};

/// What the reader thread hands on: a message and its attachment, the
/// clean end of the plugin's output, or why it was refused.
pub(crate) type Wire = Result<Option<(PluginMessage, Vec<u8>)>, WireError>;

/// The diagnostics kept: their last bytes.
pub(crate) const STDERR_TAIL: usize = 32 << 10;

/// Frames waiting to be written to the plugin, at most.
const OUTGOING: usize = 16;

pub(crate) struct Connection {
    child: Child,
    outgoing: Option<SyncSender<Vec<u8>>>,
    pub(crate) incoming: Receiver<Wire>,
    stderr: Arc<Mutex<VecDeque<u8>>>,
    stderr_done: Arc<AtomicBool>,
    reaped: Option<ExitStatus>,
    /// What a script was started from ([`Connection::start`]), let go
    /// once it is reaped: its interpreter reads its file as it runs.
    _program: Option<Program>,
}

/// Why a message could not be handed to the plugin.
#[derive(Debug)]
pub(crate) enum SendProblem {
    /// It is not reading what it is sent.
    NotReading,
    /// Its input is closed.
    Closed,
}

impl Connection {
    /// Starts `executable` in `dir` at a lower priority than the game,
    /// without the game's own variables ([`games_own`]).
    pub(crate) fn spawn(executable: &Path, dir: &Path) -> std::io::Result<Connection> {
        let mut command = Command::new(executable);
        for (name, _) in std::env::vars_os() {
            if games_own(&name) {
                command.env_remove(name);
            }
        }
        command
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            // BELOW_NORMAL_PRIORITY_CLASS | CREATE_NO_WINDOW.
            command.creation_flags(0x0000_4000 | 0x0800_0000);
        }
        let mut child = spawn(&mut command)?;
        lower_priority(&child);
        let missing = || std::io::Error::other("a pipe to the plugin is missing");
        let (Some(mut input), Some(output), Some(mut errors)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(missing());
        };
        let mut connection = Connection {
            child,
            outgoing: None,
            incoming: mpsc::sync_channel(1).1,
            stderr: Arc::new(Mutex::new(VecDeque::new())),
            stderr_done: Arc::new(AtomicBool::new(false)),
            reaped: None,
            _program: None,
        };
        let (outgoing, to_write) = mpsc::sync_channel::<Vec<u8>>(OUTGOING);
        std::thread::Builder::new()
            .name("ddi-plugin-write".into())
            .spawn(move || {
                use std::io::Write as _;
                while let Ok(bytes) = to_write.recv() {
                    if input.write_all(&bytes).and_then(|()| input.flush()).is_err() {
                        break;
                    }
                }
            })?;
        connection.outgoing = Some(outgoing);
        let (read_tx, incoming) = mpsc::sync_channel::<Wire>(2);
        std::thread::Builder::new()
            .name("ddi-plugin-read".into())
            .spawn(move || {
                let mut output = std::io::BufReader::with_capacity(64 << 10, output);
                loop {
                    let message = frame::read_plugin(&mut output);
                    let end = !matches!(message, Ok(Some(_)));
                    if read_tx.send(message).is_err() || end {
                        break;
                    }
                }
            })?;
        connection.incoming = incoming;
        let tail = connection.stderr.clone();
        let done = connection.stderr_done.clone();
        std::thread::Builder::new()
            .name("ddi-plugin-stderr".into())
            .spawn(move || {
                let mut buffer = [0; 4096];
                loop {
                    match errors.read(&mut buffer) {
                        Ok(0) => break,
                        Ok(n) => {
                            if let Ok(mut tail) = tail.lock() {
                                tail.extend(&buffer[..n]);
                                let over = tail.len().saturating_sub(STDERR_TAIL);
                                tail.drain(..over);
                            }
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                        Err(_) => break,
                    }
                }
                done.store(true, Ordering::Release);
            })?;
        Ok(connection)
    }

    /// Starts `program` ([`prepare`]) in `dir` as [`Connection::spawn`]
    /// does. A program the system loaded is let go at once (on Unix its
    /// private copy removed: the process keeps its file); a script is kept
    /// until the process is reaped, its interpreter reading it as it runs;
    /// on Windows the file is held while the process runs.
    pub(crate) fn start(program: Program, dir: &Path) -> std::io::Result<Connection> {
        let mut connection = Connection::spawn(program.path(), dir)?;
        if program.kept_while_running() {
            connection._program = Some(program);
        }
        Ok(connection)
    }

    /// Queues `message` for the plugin, never waiting.
    pub(crate) fn send(&self, message: &AppMessage) -> Result<(), SendProblem> {
        let bytes = frame::encode(message, &[]).map_err(|_| SendProblem::Closed)?;
        match self.outgoing.as_ref().map(|o| o.try_send(bytes)) {
            Some(Ok(())) => Ok(()),
            Some(Err(TrySendError::Full(_))) => Err(SendProblem::NotReading),
            _ => Err(SendProblem::Closed),
        }
    }

    /// Its exit status, once it has exited.
    pub(crate) fn exited(&mut self) -> Option<ExitStatus> {
        if self.reaped.is_none() {
            self.reaped = self.child.try_wait().ok().flatten();
        }
        self.reaped
    }

    /// Waits up to `within` for it to exit by itself.
    pub(crate) fn wait_exit(&mut self, within: Duration) -> Option<ExitStatus> {
        let until = Instant::now() + within;
        loop {
            if let Some(status) = self.exited() {
                return Some(status);
            }
            if Instant::now() >= until {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Kills it (where it still runs) and reaps it.
    pub(crate) fn kill(&mut self) {
        if self.exited().is_none() {
            let _ = self.child.kill();
            self.reaped = self.child.wait().ok();
        }
        self.outgoing = None;
    }

    /// The last of what it wrote to its diagnostics, after waiting up to
    /// `settle` for their end.
    pub(crate) fn diagnostics(&self, settle: Duration) -> Option<String> {
        let until = Instant::now() + settle;
        while !self.stderr_done.load(Ordering::Acquire) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let tail = self.stderr.lock().ok()?;
        let (a, b) = tail.as_slices();
        let text = String::from_utf8_lossy(&[a, b].concat()).trim().to_string();
        (!text.is_empty()).then_some(text)
    }
}

impl Drop for Connection {
    fn drop(&mut self) {
        self.kill();
    }
}

/// The program a plugin is started from: exactly the bytes the player's
/// switch was given for, hashed ([`prepare`]; round SF), let go once
/// started ([`Connection::start`]).
pub(crate) struct Program {
    path: std::path::PathBuf,
    /// Unix: the private copy's folder, removed when dropped.
    #[cfg(unix)]
    folder: std::path::PathBuf,
    /// Windows: the executable held open, sharing only reading, from its
    /// hash while the process runs: nobody can write, replace, rename or
    /// delete it meanwhile.
    #[cfg(windows)]
    _held: std::fs::File,
}

impl Program {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    /// Whether it is kept while its process runs: on Windows always (the
    /// file held), on Unix where it is a script (`#!`).
    fn kept_while_running(&self) -> bool {
        #[cfg(windows)]
        {
            true
        }
        #[cfg(not(windows))]
        {
            let mut head = [0u8; 2];
            std::fs::File::open(&self.path)
                .and_then(|mut f| f.read_exact(&mut head))
                .is_ok_and(|()| head == *b"#!")
        }
    }
}

#[cfg(unix)]
impl Drop for Program {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The program at `executable` as the one to start, where its SHA-256 is
/// `sha256` (else `Stop::ProgramChanged`, nothing started), on the
/// supervisor's thread (round SF: code review 2's plugins 4 left the
/// moment between the hash and the start, in which the file could be
/// replaced):
///
/// - **macOS and Linux**: copied into `scratch` (a new folder of the
///   store's, the cache folder's `sources/`, made readable by the player
///   alone), the copy hashed, and the copy started, removed as soon as
///   it started (a script once its process is reaped; after a crash, the
///   store's folder is emptied at the next start, `--source-check`'s by
///   the cache's rules). A
///   program replaced after the hash is not what runs; one replaced
///   during the copy does not match and is not started. The copy keeps
///   the file's extended attributes (macOS's `std::fs::copy` clones it or
///   copies them, the quarantine mark among them: the system's checks are
///   the original's). It runs from the copy's folder, its working folder
///   still the plugin's own.
/// - **Windows**: the executable itself, held open sharing reading alone
///   from its hash for as long as the process runs (no copy: a program's
///   DLLs beside it still load, the Mark of the Web stays its own).
/// - Elsewhere: hashed, then started by its path.
pub(crate) fn prepare(
    executable: &Path,
    sha256: &str,
    scratch: std::path::PathBuf,
) -> Result<Program, crate::host::Stop> {
    use crate::host::Stop;
    let failed = |e: std::io::Error| Stop::StartFailed(e.to_string());
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt as _, PermissionsExt as _};
        if let Some(parent) = scratch.parent() {
            std::fs::create_dir_all(parent).map_err(failed)?;
        }
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&scratch)
            .map_err(failed)?;
        // The folder goes with the program, on a failure too.
        let program = Program {
            path: scratch.join(executable.file_name().unwrap_or("plugin".as_ref())),
            folder: scratch,
        };
        std::fs::copy(executable, &program.path).map_err(failed)?;
        std::fs::set_permissions(&program.path, std::fs::Permissions::from_mode(0o500))
            .map_err(failed)?;
        match crate::installed::sha256(&program.path) {
            Ok(sha) if sha == sha256 => Ok(program),
            Ok(_) => Err(Stop::ProgramChanged),
            Err(e) => Err(failed(e)),
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt as _;
        let _ = scratch;
        /// `FILE_SHARE_READ`: others may read it, never write or delete.
        const SHARE_READ: u32 = 0x1;
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(SHARE_READ)
            .open(executable)
            .map_err(failed)?;
        match crate::installed::sha256_of(&held) {
            Ok(sha) if sha == sha256 => Ok(Program {
                path: executable.to_path_buf(),
                _held: held,
            }),
            Ok(_) => Err(Stop::ProgramChanged),
            Err(e) => Err(failed(e)),
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = scratch;
        match crate::installed::sha256(executable) {
            Ok(sha) if sha == sha256 => Ok(Program {
                path: executable.to_path_buf(),
            }),
            Ok(_) => Err(Stop::ProgramChanged),
            Err(e) => Err(failed(e)),
        }
    }
}

/// Whether the environment variable `name` is one the game reads, never
/// given to a plugin: every `DDI_` variable, in any case (its secrets,
/// `DDI_SHARE_TOKEN` the admin share token among them, its folders,
/// `DDI_HOME`, and its testing and development switches; code review 2:
/// a plugin inherited them all). What a program needs to run (`PATH`,
/// `HOME`, the temporary folder, the locale, proxies, the system's own)
/// is kept.
pub(crate) fn games_own(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes()
        .get(..4)
        .is_some_and(|p| p.eq_ignore_ascii_case(b"DDI_"))
}

/// `command` started, tried again while the file is still being written
/// (a plugin copied in a moment ago).
fn spawn(command: &mut Command) -> std::io::Result<Child> {
    let mut tries = 0;
    loop {
        match command.spawn() {
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy && tries < 10 => {
                tries += 1;
                std::thread::sleep(Duration::from_millis(10 * tries));
            }
            spawned => return spawned,
        }
    }
}

/// A plugin runs below the game's priority (`nice` 10), so a busy one
/// leaves the frames alone.
fn lower_priority(child: &Child) {
    #[cfg(unix)]
    {
        // SAFETY: `setpriority` takes plain integers and touches only the
        // scheduling of the process named by its id, our own child.
        unsafe {
            libc::setpriority(libc::PRIO_PROCESS, child.id() as libc::id_t, 10);
        }
    }
    #[cfg(not(unix))]
    let _ = child;
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt as _;

    /// A program that writes `word` into `ran.txt` in its working folder.
    fn script(path: &Path, word: &str) {
        std::fs::write(path, format!("#!/bin/sh\necho {word} > ran.txt\n")).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    /// Round SF: the program started is exactly the one hashed. A plugin's
    /// executable replaced between its hash and its start (here, as an
    /// installer replaces a file, by a rename over it) is not what runs:
    /// the bytes hashed are. Replaced before the hash, it is not started
    /// at all; the private copy is gone once it started.
    #[test]
    fn the_program_run_is_the_program_hashed() {
        let root = std::env::temp_dir().join(format!("ddi-program-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let plugin = root.join("plugins/example");
        std::fs::create_dir_all(plugin.join("bin")).unwrap();
        let exe = plugin.join("bin/example");
        script(&exe, "hashed");
        let sha = crate::installed::sha256(&exe).unwrap();
        let scratch = root.join("cache/sources/program-1");
        let program = prepare(&exe, &sha, scratch.clone()).unwrap();
        // Swapped after the hash, before the start.
        let swap = plugin.join("bin/example.new");
        script(&swap, "swapped");
        std::fs::rename(&swap, &exe).unwrap();
        let mut conn = Connection::start(program, &plugin).unwrap();
        assert!(conn.wait_exit(Duration::from_secs(10)).is_some(), "it ran");
        let ran = std::fs::read_to_string(plugin.join("ran.txt")).unwrap();
        assert_eq!(ran.trim(), "hashed", "the bytes hashed ran");
        drop(conn);
        assert!(!scratch.exists(), "the private copy is gone with it");
        // Changed before the hash: not started.
        assert!(matches!(
            prepare(&exe, &sha, root.join("cache/sources/program-2")),
            Err(crate::host::Stop::ProgramChanged)
        ));
        assert!(!root.join("cache/sources/program-2").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Round SF: the private copy keeps the file's extended attributes
    /// (on macOS, the quarantine mark among them: the game never strips
    /// it), here a harmless one of our own.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_private_copy_keeps_extended_attributes() {
        use std::ffi::CString;
        use std::os::unix::ffi::OsStrExt as _;
        let root = std::env::temp_dir().join(format!("ddi-program-xattr-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let exe = root.join("example");
        script(&exe, "hashed");
        let path = CString::new(exe.as_os_str().as_bytes()).unwrap();
        let name = CString::new("org.ddi.test-mark").unwrap();
        let value = b"kept";
        // SAFETY: plain C strings and a buffer of the length given.
        let set = unsafe {
            libc::setxattr(path.as_ptr(), name.as_ptr(), value.as_ptr().cast(), value.len(), 0, 0)
        };
        assert_eq!(set, 0);
        let sha = crate::installed::sha256(&exe).unwrap();
        let program = prepare(&exe, &sha, root.join("sources/program-1")).unwrap();
        let copy = CString::new(program.path().as_os_str().as_bytes()).unwrap();
        let mut buf = [0u8; 16];
        // SAFETY: as above, the buffer's length given.
        let n = unsafe {
            libc::getxattr(copy.as_ptr(), name.as_ptr(), buf.as_mut_ptr().cast(), buf.len(), 0, 0)
        };
        assert_eq!(&buf[..n.max(0) as usize], value);
        drop(program);
        let _ = std::fs::remove_dir_all(&root);
    }
}
