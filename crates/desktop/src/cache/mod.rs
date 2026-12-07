//! The app's cache folder kept to one size (`docs/plans/desktop.md`, "The
//! cache folder's size"): the experimental settings' `cache.cap`
//! (`Settings::cache_cap_gb`, 4 GB by default, 1 GB at the least). A
//! thread of its own ([`start`], the window's run alone) reads the folder
//! at the start, after the app writes something large ([`written`]) and
//! when the cap changes, and past the cap removes what was used longest
//! ago first ([`plan`]): only the kinds the app makes, found by name;
//! never anything in use ([`keep`], [`hold`]), never outside the folder,
//! never through a link. Each goes by a rename into the folder's
//! `.ddi-trash/` under the same lock that marks a thing in use, so a
//! thing is either kept or gone before anything starts using it again,
//! and is deleted after, off the frame; nothing happens during a play
//! ([`set_quiet`]: a pass a play starts during stops at its next unit).
//! What another process uses (a run that opens no window, beside the
//! app on the same folder: `--source-check`'s plugins, the importer's
//! check, `--mp-bots`' rooms' stores) it says by a lock on the folder's
//! [`plan::USERS`] ([`using`]), which every move here claims first. Clear now ([`DesktopCache`]) is a pass with a cap of
//! nothing.

pub mod plan;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ddi_ui::screens::experimental::{CacheHost, CacheView};
use plan::{Kind, Tried, Unit};

/// What is in use, by path in the cache folder: for the run, or while a
/// [`Held`] lasts. A unit goes only while nothing here is in it or it
/// in something here.
#[derive(Default)]
struct Uses {
    run: Vec<PathBuf>,
    held: Vec<(u64, PathBuf)>,
    next: u64,
}

impl Uses {
    fn protects(&self, unit: &Path) -> bool {
        self.run
            .iter()
            .chain(self.held.iter().map(|(_, p)| p))
            .any(|p| p.starts_with(unit) || unit.starts_with(p))
    }
}

static USES: Mutex<Uses> = Mutex::new(Uses {
    run: Vec::new(),
    held: Vec::new(),
    next: 0,
});

fn uses() -> MutexGuard<'static, Uses> {
    USES.lock().unwrap_or_else(|p| p.into_inner())
}

/// `path` (in the cache folder) in use for the rest of the run: a share
/// loaded, the plugins' caches once a plugin may run. What is used for a
/// while (a movie, a preview) is [`hold`]'s. Marked before it is used, so a pass either moved it
/// away before (it is made again) or keeps it.
pub fn keep(path: &Path) {
    let mut u = uses();
    if !u.run.iter().any(|p| p == path) {
        u.run.push(path.to_path_buf());
    }
}

/// `path` in use while the [`Held`] lasts (an import's helper running, a
/// movie taken out of a zip while a play or the preview has it, a
/// preview's music while it is made ready or plays).
pub fn hold(path: &Path) -> Held {
    let mut u = uses();
    u.next += 1;
    let id = u.next;
    u.held.push((id, path.to_path_buf()));
    Held(id)
}

/// A [`hold`]: let go when dropped.
#[derive(Debug)]
pub struct Held(u64);

impl Drop for Held {
    fn drop(&mut self) {
        uses().held.retain(|(id, _)| *id != self.0);
    }
}

/// `path` is in use ([`keep`], [`hold`]).
pub fn in_use(path: &Path) -> bool {
    uses().protects(path)
}

/// Another process's use of a folder of the cache, told to the window's
/// app's passes ([`using`]): kept while this lasts.
#[derive(Debug)]
pub struct Using {
    _file: std::fs::File,
    lock: PathBuf,
}

impl Drop for Using {
    fn drop(&mut self) {
        let mut own = own_users();
        if let Some(i) = own.iter().position(|p| *p == self.lock) {
            own.swap_remove(i);
        }
    }
}

/// The lock files this process holds ([`Using`]): never claimed against
/// itself.
static OWN_USERS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn own_users() -> MutexGuard<'static, Vec<PathBuf>> {
    OWN_USERS.lock().unwrap_or_else(|p| p.into_inner())
}

/// Folder `dir` of the cache (made where it is not there) in use by this
/// process while the [`Using`] lasts, for the window's app on the same
/// folder: a shared lock on its [`plan::USERS`], which the app's passes
/// and its start's emptying of stores claim before they move anything
/// on its way or in it. Waits only for such a move under way; taken
/// again where that move took the folder away. `None` where it cannot
/// be had (no folder, a link in its place).
pub fn using(dir: &Path) -> Option<Using> {
    for _ in 0..3 {
        std::fs::create_dir_all(dir).ok()?;
        if !std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
            return None;
        }
        let lock = dir.join(plan::USERS);
        // Not there: a move took the folder away between the two.
        let Some(file) = open_file(&lock, true) else {
            continue;
        };
        file.lock_shared().ok()?;
        if still_there(&file, &lock) {
            own_users().push(lock.clone());
            return Some(Using { _file: file, lock });
        }
    }
    None
}

/// `path` opened to be written (made where `create`; nothing of it
/// changed), never through a link: `None` where it is anything but a
/// file.
fn open_file(path: &Path, create: bool) -> Option<std::fs::File> {
    let mut o = std::fs::File::options();
    o.read(true).write(true).create(create).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        o.custom_flags(libc::O_NOFOLLOW);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_FLAG_OPEN_REPARSE_POINT: a link opened as itself.
        o.custom_flags(0x0020_0000);
    }
    let f = o.open(path).ok()?;
    f.metadata().ok()?.is_file().then_some(f)
}

/// Whether `file` is still the one at `path` (a move took it away while
/// its lock was waited for). Windows tells no file's identity this way:
/// there, that a file is at `path`.
fn still_there(file: &std::fs::File, path: &Path) -> bool {
    let Ok(at) = std::fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        file.metadata()
            .is_ok_and(|m| m.dev() == at.dev() && m.ino() == at.ino())
    }
    #[cfg(not(unix))]
    {
        let _ = file;
        at.is_file()
    }
}

/// The lock files ([`plan::USERS`]) of the folders from `root` (not
/// included) to `unit` (included), claimed for a move: held until the
/// claim is dropped, so another process's [`using`] waits for the move
/// and finds its folder gone or kept. `Err` where another process holds
/// one (or one is not a file). `create`: the unit's own lock made where
/// it has none (a store, which a process may begin using at any time).
/// This process's own locks are passed over.
pub(crate) fn claim_way(root: &Path, unit: &Path, create: bool) -> Result<Vec<std::fs::File>, ()> {
    let own = own_users().clone();
    let rel = unit.strip_prefix(root).map_err(|_| ())?;
    let mut dir = root.to_path_buf();
    let mut claimed = Vec::new();
    for c in rel.components() {
        dir.push(c);
        // A file, or a link: nothing in it is looked at.
        if !std::fs::symlink_metadata(&dir).is_ok_and(|m| m.is_dir()) {
            break;
        }
        let lock = dir.join(plan::USERS);
        if own.contains(&lock) {
            continue;
        }
        let file = match std::fs::symlink_metadata(&lock) {
            Ok(m) if m.is_file() => open_file(&lock, false).ok_or(())?,
            Ok(_) => return Err(()),
            Err(_) if create && dir == unit => match open_file(&lock, true) {
                Some(f) => f,
                None => return Err(()),
            },
            Err(_) => continue,
        };
        file.try_lock().map_err(|_| ())?;
        claimed.push(file);
    }
    Ok(claimed)
}

/// File `path` removed unless it is in use, decided and done under the
/// lock that marks a thing in use (the movies' and previews' own
/// trimming). Whether it went.
pub fn remove_unless_used(path: &Path) -> bool {
    let uses = uses();
    !uses.protects(path) && std::fs::remove_file(path).is_ok()
}

/// A file's last use now (the newest for the pass's order), or a
/// folder's, by the mark in it ([`plan::USED_MARK`]): its time set, not
/// left to the write (writing an empty mark again need not move it),
/// and neither opened through a link.
pub fn touch(path: &Path) {
    let Ok(m) = std::fs::symlink_metadata(path) else {
        return;
    };
    let file = if m.is_dir() {
        open_file(&path.join(plan::USED_MARK), true)
    } else if m.is_file() {
        open_file(path, false)
    } else {
        None
    };
    if let Some(f) = file {
        let _ = f.set_modified(SystemTime::now());
    }
}

/// What the passes ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Prune,
    /// A prune for something written ([`written`]): those coming close
    /// together answered by one pass ([`gather_written`]).
    Written,
    Measure,
    Clear,
}

/// How long the passes' thread waits for more [`Ask::Written`] after
/// one before its pass: quiet this long, the pass starts.
const WRITTEN_QUIET: Duration = Duration::from_secs(1);
/// At most this long after the first, the pass starts however many come.
const WRITTEN_CAP: Duration = Duration::from_secs(4);

/// Asks gathered after `asks` while they are all [`Ask::Written`] (a
/// room's songs downloaded one after another: one pass, not one each),
/// until none came for `quiet`, `cap` passed, or another ask came (Clear
/// and Measure are answered at once, a closed channel at its next
/// receive).
fn gather_written(rx: &Receiver<Ask>, asks: &mut Vec<Ask>, quiet: Duration, cap: Duration) {
    let until = std::time::Instant::now() + cap;
    while asks.iter().all(|a| *a == Ask::Written) {
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            break;
        }
        match rx.recv_timeout(quiet.min(left)) {
            Ok(a) => asks.push(a),
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
        }
    }
}

struct State {
    cap: u64,
    view: CacheView,
    version: u64,
}

static STATE: Mutex<State> = Mutex::new(State {
    cap: u64::MAX,
    view: CacheView {
        measured: None,
        clearing: false,
        cleared: None,
    },
    version: 0,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|p| p.into_inner())
}

static ASKS: OnceLock<Mutex<Sender<Ask>>> = OnceLock::new();
static QUIET: AtomicBool = AtomicBool::new(false);
static TRASHED: AtomicU64 = AtomicU64::new(0);

fn ask(a: Ask) -> bool {
    ASKS.get()
        .and_then(|tx| tx.lock().ok().map(|tx| tx.send(a).is_ok()))
        .unwrap_or(false)
}

/// The passes started on a thread of their own, the cap `cap` bytes:
/// the window's run alone (the folder's one app, `crate::instance`),
/// after its settings are read. The first pass empties the trash an
/// earlier run left and keeps the cap.
pub fn start(cap: u64) {
    let Some(root) = crate::paths::cache_dir() else {
        return;
    };
    state().cap = cap;
    let (tx, rx) = mpsc::channel();
    if ASKS.set(Mutex::new(tx)).is_err() {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("ddi-cache".into())
        .spawn(move || run(&root, &rx));
    if spawned.is_ok() {
        ask(Ask::Prune);
    }
}

/// The cap now `cap` bytes: a pass where it moved.
pub fn set_cap(cap: u64) {
    let moved = {
        let mut s = state();
        std::mem::replace(&mut s.cap, cap) != cap
    };
    if moved {
        ask(Ask::Prune);
    }
}

/// The settings as stored (`ddi.settings.v1`'s JSON, desktop's store
/// writing it): their cache cap followed, wherever it was changed (the
/// experimental settings, Options' Reset of them).
pub fn follow_settings(json: &str) {
    #[derive(serde::Deserialize)]
    struct Cap {
        #[serde(default = "default_cap")]
        cache_cap_gb: u32,
    }
    fn default_cap() -> u32 {
        ddi_ui::state::settings::DEFAULT_CACHE_CAP_GB
    }
    if ASKS.get().is_none() {
        return;
    }
    if let Ok(c) = serde_json::from_str::<Cap>(json) {
        let s = ddi_ui::state::settings::Settings {
            cache_cap_gb: c.cache_cap_gb,
            ..Default::default()
        };
        set_cap(s.cache_cap_bytes());
    }
}

/// Something large written into the cache folder (a share, a movie, an
/// import): a pass.
pub fn written() {
    ask(Ask::Written);
}

/// A play runs (`true`): passes wait until it ends.
pub fn set_quiet(quiet: bool) {
    QUIET.store(quiet, Ordering::Relaxed);
}

/// Folder `dir` of the cache's emptied whole (a room's store left, the
/// stores an earlier run left): moved into the trash at once, deleted by
/// the passes' thread; deleted here where no thread runs (a run without
/// the window) or it cannot be moved. Never through a link: a `dir`
/// outside the cache folder, or below a link in it, is refused whole
/// (a `dir` that is a link goes as itself). Whether anything was there.
pub fn discard(dir: &Path) -> std::io::Result<bool> {
    let Some(root) = crate::paths::cache_dir() else {
        return Err(std::io::Error::other("no cache folder"));
    };
    discard_in(&root, dir, ASKS.get().is_some())
}

/// [`discard`] in the cache folder `root`, by the passes' thread where
/// `threaded`.
pub(crate) fn discard_in(root: &Path, dir: &Path, threaded: bool) -> std::io::Result<bool> {
    if std::fs::symlink_metadata(dir).is_err() {
        return Ok(false);
    }
    // Refused here, it is refused whole: neither moved nor deleted.
    plain_way(root, dir)?;
    // The rooms' stores one by one: a store another process uses (a
    // bot's, beside the app) is kept.
    if dir == root.join(plan::ROOMS) && std::fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
        let mut any = false;
        let mut failed = None;
        for e in std::fs::read_dir(dir)?.flatten() {
            if e.file_name() == plan::USERS {
                continue;
            }
            match discard_one(root, &e.path(), threaded, true) {
                Ok(gone) => any |= gone,
                Err(e) => failed = Some(e),
            }
        }
        return match failed {
            Some(e) if !any => Err(e),
            _ => Ok(any),
        };
    }
    discard_one(root, dir, threaded, false)
}

/// [`discard_in`] of one folder, once no other process uses it (the
/// lock files on its way and in it claimed, [`claim_way`]; `store`: its
/// own made first, a store a process may begin using at any time).
fn discard_one(root: &Path, dir: &Path, threaded: bool, store: bool) -> std::io::Result<bool> {
    let Ok(claimed) = claim_way(root, dir, store) else {
        ddi_log::info!(
            target: "ddi::cache",
            folder = %crate::logging::relative(dir),
            "kept: another process uses it"
        );
        return Ok(false);
    };
    if threaded && to_trash(root, dir).is_ok() {
        ask(Ask::Prune);
        return Ok(true);
    }
    // Windows deletes no folder with a file of it open.
    #[cfg(windows)]
    drop(claimed);
    // Deleted in place: every folder on the way a folder, and the walk
    // never follows a link below it (a `dir` that is a link is removed
    // as itself).
    let removed = match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    };
    #[cfg(not(windows))]
    drop(claimed);
    removed
}

/// Seconds since the epoch.
fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The passes' thread: each ask answered (those waiting with it taken
/// together), never while a play runs: a pass a play started during
/// stops at its next unit, and goes on once the play ends.
fn run(root: &Path, rx: &Receiver<Ask>) {
    let mut carried = Vec::new();
    let mut freed_before = 0;
    loop {
        let mut asks = if carried.is_empty() {
            match rx.recv() {
                Ok(first) => vec![first],
                Err(_) => return,
            }
        } else {
            std::mem::take(&mut carried)
        };
        while let Ok(a) = rx.try_recv() {
            asks.push(a);
        }
        gather_written(rx, &mut asks, WRITTEN_QUIET, WRITTEN_CAP);
        loop {
            while let Ok(a) = rx.try_recv() {
                asks.push(a);
            }
            if !QUIET.load(Ordering::Relaxed) {
                break;
            }
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(a) => asks.push(a),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        let clear = asks.iter().any(|a| matches!(a, Ask::Clear));
        let prune = clear || asks.iter().any(|a| matches!(a, Ask::Prune | Ask::Written));
        let cap = if clear { 0 } else { state().cap };
        let quiet = || QUIET.load(Ordering::Relaxed);
        let done = pass_unless(root, prune.then_some(cap), now_s(), &quiet);
        if done.yielded {
            // Asked again, to be answered once the play ends.
            freed_before += done.freed;
            carried.push(if clear {
                Ask::Clear
            } else if prune {
                Ask::Prune
            } else {
                Ask::Measure
            });
            continue;
        }
        let mut s = state();
        s.view.measured = Some((done.used, done.kept));
        if clear {
            s.view.clearing = false;
            s.view.cleared = Some(freed_before + done.freed);
        }
        freed_before = 0;
        s.version += 1;
    }
}

/// What a pass left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Done {
    /// The bytes the app's kinds take, those that cannot go now, and
    /// those removed.
    pub used: u64,
    pub kept: u64,
    pub freed: u64,
    /// It stopped for a play before it was done: `used` and `kept` are
    /// not known then.
    pub yielded: bool,
}

/// One pass over the cache folder at `root`: the trash emptied, the
/// folder read, and where `cap` is given what is over it removed (0:
/// everything not in use), at `now` (seconds since the epoch).
#[cfg(test)]
pub(crate) fn pass(root: &Path, cap: Option<u64>, now: u64) -> Done {
    pass_unless(root, cap, now, &|| false)
}

/// [`pass`], stopped at its next unit or trash entry once `quiet` says a
/// play runs ([`Done::yielded`]): what is left waits for the next pass.
pub(crate) fn pass_unless(
    root: &Path,
    cap: Option<u64>,
    now: u64,
    quiet: &dyn Fn() -> bool,
) -> Done {
    let stopped = Done {
        yielded: true,
        ..Done::default()
    };
    if !empty_trash(root, quiet) {
        return stopped;
    }
    let process = std::process::id();
    let mut units = plan::scan(root);
    let mut freed = 0;
    if let Some(cap) = cap {
        let pass = plan::prune(&units, cap, now, process, |u| {
            if quiet() { Tried::Later } else { go(root, u) }
        });
        if !pass.gone.is_empty() {
            ddi_log::info!(
                target: "ddi::cache",
                removed = pass.gone.len(),
                before_mb = pass.before / 1_000_000,
                after_mb = pass.after / 1_000_000,
                cap_mb = cap / 1_000_000,
                "kept to its cap"
            );
        }
        freed = pass.before - pass.after;
        if pass.yielded {
            return Done { freed, ..stopped };
        }
        let mut gone = pass.gone;
        gone.sort_unstable();
        for i in gone.into_iter().rev() {
            units.remove(i);
        }
        if !empty_trash(root, quiet) {
            return Done { freed, ..stopped };
        }
    }
    Done {
        used: plan::total(&units),
        kept: plan::kept(&units, now, process, |u| {
            in_use(&u.path) || claim_way(root, &u.path, false).is_err()
        }),
        freed,
        yielded: false,
    }
}

/// Unit `u` moved into the trash, unless something uses it (here, or
/// another process, [`using`]): decided and done under the lock that
/// marks a thing in use. The importer's
/// downloads go only while no import runs and the importer's own writer
/// lock can be had (a helper of another run's).
fn go(root: &Path, u: &Unit) -> Tried {
    let uses = uses();
    if uses.protects(&u.path) {
        return Tried::InUse;
    }
    // Another process's use, claimed until the move is done.
    let Ok(_theirs) = claim_way(root, &u.path, false) else {
        return Tried::InUse;
    };
    let _lock = if u.kind == Kind::ImportDownloads {
        match writer_lock(&u.path) {
            Ok(l) => l,
            Err(()) => return Tried::InUse,
        }
    } else {
        None
    };
    match to_trash(root, &u.path) {
        Ok(()) => Tried::Gone,
        Err(e) => {
            ddi_log::warn!(
                target: "ddi::cache",
                item = %crate::logging::relative(&u.path),
                error = %e.kind(),
                "kept: it did not move to the trash"
            );
            Tried::Failed
        }
    }
}

/// The URL importer's cache's writer lock, where its file is there
/// (`ddi_danoni_export`'s `.writer.lock`): `Err` while a helper has it.
fn writer_lock(dir: &Path) -> Result<Option<std::fs::File>, ()> {
    let file = dir.join(".writer.lock");
    match std::fs::symlink_metadata(&file) {
        Ok(m) if m.is_file() => {}
        Ok(_) => return Err(()),
        Err(_) => return Ok(None),
    }
    let f = std::fs::File::options()
        .read(true)
        .write(true)
        .open(&file)
        .map_err(|_| ())?;
    f.try_lock().map_err(|_| ())?;
    Ok(Some(f))
}

/// `path` is in `root` (not `root` itself) by plain names, every
/// folder between them a folder and no link, so that nothing outside is
/// reached through it (`path` itself may be a link).
fn plain_way(root: &Path, path: &Path) -> std::io::Result<()> {
    let rel = path
        .strip_prefix(root)
        .map_err(|_| std::io::Error::other("outside the cache folder"))?;
    let mut parts = rel.components();
    if parts.next_back().is_none() {
        return Err(std::io::Error::other("the cache folder itself"));
    }
    let mut dir = root.to_path_buf();
    for c in parts {
        if !matches!(c, std::path::Component::Normal(_)) {
            return Err(std::io::Error::other("not a plain path"));
        }
        dir.push(c);
        if !std::fs::symlink_metadata(&dir)?.is_dir() {
            return Err(std::io::Error::other("a link on the way"));
        }
    }
    if !matches!(
        rel.components().next_back(),
        Some(std::path::Component::Normal(_))
    ) {
        return Err(std::io::Error::other("not a plain path"));
    }
    Ok(())
}

/// `path` (in `root`, a folder of the app's there) renamed into the
/// trash, by a plain way ([`plain_way`]), so that nothing outside is
/// moved (`path` itself may be a link: the link moves).
fn to_trash(root: &Path, path: &Path) -> std::io::Result<()> {
    plain_way(root, path)?;
    let trash = root.join(plan::TRASH);
    match std::fs::create_dir(&trash) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    if !std::fs::symlink_metadata(&trash)?.is_dir() {
        return Err(std::io::Error::other("the trash is not a folder"));
    }
    let n = TRASHED.fetch_add(1, Ordering::Relaxed);
    std::fs::rename(path, trash.join(format!("{}-{n}", std::process::id())))
}

/// What the trash holds deleted, each entry as itself (a link is
/// removed, never followed), until `quiet` says a play runs: whether it
/// was emptied (`false`: it stopped for the play).
pub(crate) fn empty_trash(root: &Path, quiet: &dyn Fn() -> bool) -> bool {
    let trash = root.join(plan::TRASH);
    if !std::fs::symlink_metadata(&trash).is_ok_and(|m| m.is_dir()) {
        return true;
    }
    let Ok(entries) = std::fs::read_dir(&trash) else {
        return true;
    };
    for e in entries.flatten() {
        if quiet() {
            return false;
        }
        let p = e.path();
        let removed = match e.file_type() {
            Ok(t) if t.is_dir() => std::fs::remove_dir_all(&p),
            // Windows removes a link to a folder as a folder (the link
            // alone).
            Ok(t) if cfg!(windows) && t.is_symlink() => {
                std::fs::remove_file(&p).or_else(|_| std::fs::remove_dir(&p))
            }
            _ => std::fs::remove_file(&p),
        };
        if let Err(e) = removed {
            ddi_log::warn!(
                target: "ddi::cache",
                item = %crate::logging::relative(&p),
                error = %e.kind(),
                "the trash's item was not deleted"
            );
        }
    }
    true
}

/// The experimental settings' view of the cache folder
/// ([`CacheHost`]): what the passes measured, Clear now asked of them.
pub struct DesktopCache;

impl CacheHost for DesktopCache {
    fn view(&self) -> CacheView {
        state().view
    }

    fn version(&self) -> u64 {
        state().version
    }

    fn measure(&self) {
        ask(Ask::Measure);
    }

    fn clear(&self) {
        if ask(Ask::Clear) {
            let mut s = state();
            s.view.clearing = true;
            s.view.cleared = None;
            s.version += 1;
        }
    }
}
