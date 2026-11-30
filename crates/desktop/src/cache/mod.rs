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
//! ([`set_quiet`]: a pass a play starts during stops at its next unit). Clear now ([`DesktopCache`]) is a pass with a cap of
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

/// File `path` removed unless it is in use, decided and done under the
/// lock that marks a thing in use (the movies' and previews' own
/// trimming). Whether it went.
pub fn remove_unless_used(path: &Path) -> bool {
    let uses = uses();
    !uses.protects(path) && std::fs::remove_file(path).is_ok()
}

/// A file's last use now (the newest for the pass's order), or a
/// folder's, by the mark in it ([`plan::USED_MARK`]).
pub fn touch(path: &Path) {
    let Ok(m) = std::fs::symlink_metadata(path) else {
        return;
    };
    if m.is_dir() {
        let _ = std::fs::write(path.join(plan::USED_MARK), b"");
    } else if m.is_file() {
        let _ = std::fs::File::options()
            .append(true)
            .open(path)
            .and_then(|f| f.set_modified(SystemTime::now()));
    }
}

/// What the passes ask for.
enum Ask {
    Prune,
    Measure,
    Clear,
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
    ask(Ask::Prune);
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
    if threaded && to_trash(root, dir).is_ok() {
        ask(Ask::Prune);
        return Ok(true);
    }
    // Deleted in place: every folder on the way a folder, and the walk
    // never follows a link below it (a `dir` that is a link is removed
    // as itself).
    match std::fs::remove_dir_all(dir) {
        Ok(()) => Ok(true),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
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
        let prune = clear || asks.iter().any(|a| matches!(a, Ask::Prune));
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
            eprintln!(
                "cache: {} item(s) removed, {} MB to {} MB (cap {} MB)",
                pass.gone.len(),
                pass.before / 1_000_000,
                pass.after / 1_000_000,
                cap / 1_000_000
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
        kept: plan::kept(&units, now, process, |u| in_use(&u.path)),
        freed,
        yielded: false,
    }
}

/// Unit `u` moved into the trash, unless something uses it: decided
/// and done under the lock that marks a thing in use. The importer's
/// downloads go only while no import runs and the importer's own writer
/// lock can be had (a helper of another run's).
fn go(root: &Path, u: &Unit) -> Tried {
    let uses = uses();
    if uses.protects(&u.path) {
        return Tried::InUse;
    }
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
            eprintln!("cache: keeping {} ({e})", u.path.display());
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
            _ => std::fs::remove_file(&p),
        };
        if let Err(e) = removed {
            eprintln!("cache: deleting {}: {e}", p.display());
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
