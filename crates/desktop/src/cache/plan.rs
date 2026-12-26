//! What the cache folder holds and what goes when it is over its cap,
//! pure but for reading the folder ([`scan`]): the kinds the app makes,
//! found by their names ([`Kind`]), each measured without following a
//! link, and the order they go in, least recently used first, each kept
//! where the caller says it is in use ([`prune`]). Nothing else found in
//! the folder is counted or touched: an unknown name, or the DanOni
//! importer plugin's build cache (`danoni-importer/`, a developer's build
//! tool's, which on Linux sits inside the app's cache folder, `~/.cache/
//! ditoditoinfinito/`), is not the app's.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::profile::{PROFILES, Profile};

/// Shared songs, a folder a share (`crate::share`).
pub const SHARES: &str = "shares";
/// Online rooms' stores (`crate::share::store_dir`), here and in each
/// other profile's folder ([`rooms_folders`]).
pub const ROOMS: &str = "rooms";
/// Songs fetched from sources this run (`crate::sources::store_dir`).
pub const SOURCES: &str = "sources";
/// `--source-check`'s store of its own (`sources-check-<process>`).
pub const SOURCE_CHECK: &str = "sources-check-";
/// Movies taken out of zips (`crate::play::load`).
pub const MOVIES: &str = "movies";
/// Previews' music taken out of zips and levels (`crate::library`).
pub const PREVIEWS: &str = "previews";
/// Plugins' own cache folders, one a plugin (`ddi_source_host`).
pub const PLUGINS: &str = "plugins";
/// The DanOni importer plugin's downloads and work folders, the cache
/// folder the game gives it (`crate::sources::host_config`).
pub const DANONI: &str = "danoni";
/// Settings' pictures' emotes' answers from the providers, a file each
/// (`crate::chat`'s `picture`, round EM).
pub const EMOTES: &str = "emotes";
/// The log files (`crate::logging`, `paths::logs_dir`): known by name and
/// never counted against the cap nor removed by it (Clear now included);
/// their own rotation keeps them to five files of 4 MiB at most.
pub const LOGS: &str = "logs";
/// What the app removes, moved here first and deleted off the frame.
pub const TRASH: &str = ".ddi-trash";
/// The lock file another process holds shared in a folder it uses
/// (`crate::cache::using`).
pub const USERS: &str = ".ddi-users";
/// The mark a folder's last use leaves in it ([`crate::cache::touch`]).
pub const USED_MARK: &str = ".ddi-used";

/// A kind of thing the app keeps in its cache folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// `shares/<id>/`: a share's songs, read again from the server.
    Share,
    /// `rooms/`, a profile's in its own folder too: this run's rooms'
    /// stores, emptied at the start and when a room is left.
    RoomStores,
    /// `sources/`: this run's fetched songs, emptied at the start and the
    /// end.
    Fetched,
    /// `sources-check-<process>/`: `--source-check`'s, left by a check
    /// that ended without its end.
    SourceCheck,
    /// `movies/<file>`: a movie taken out of a zip, taken out again.
    Movie,
    /// `previews/<file>`: a preview's music taken out of a zip or a
    /// level, taken out again.
    Preview,
    /// `movies/` or `previews/`' `*.part`: one being taken out now (an
    /// earlier run's go at the start, `crate::play::load::clean_stale_parts`).
    Partial,
    /// `plugins/<id>/`: a plugin's own cache.
    PluginCache,
    /// `danoni/network/`: the DanOni importer plugin's downloads, fetched
    /// again.
    ImportDownloads,
    /// `danoni/staging/<job>/`: an import's work folder, left by one that
    /// stopped.
    ImportWork,
    /// `emotes/<hash>`: a provider's answer for Settings' pictures (a set
    /// or an emote's image), read again from the provider.
    Emote,
    /// `library-v1.json`: the song list of the player's own folders, made
    /// again only by reading every folder again (minutes for a large
    /// library): kept.
    Library,
}

impl Kind {
    /// It may go to keep the cap or by Clear now (where nothing uses it).
    /// This run's stores have their own bounds and ends; an extraction
    /// under way is its own; the library's list is slow to make again.
    pub fn may_go(self) -> bool {
        !matches!(
            self,
            Kind::RoomStores | Kind::Fetched | Kind::Partial | Kind::Library
        )
    }
}

/// One thing that goes whole: a share, a movie, a plugin's cache.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub path: PathBuf,
    pub kind: Kind,
    /// Its files' bytes (a link's own: none).
    pub bytes: u64,
    /// When it was last used: the newest time anything in it was
    /// written, in seconds since the epoch.
    pub used: u64,
}

/// `--source-check`'s store left by another process may be one at work:
/// it goes only once it has not been written for this long.
pub const SOURCE_CHECK_IDLE_S: u64 = 3600;

/// The most entries one unit's walk counts (a folder past it is counted
/// so far, and goes whole as ever).
const WALK_ENTRIES: usize = 500_000;

/// Unit `u` may go by its nature now (`now`, seconds since the epoch;
/// `process`, this one's id).
pub fn may_go(u: &Unit, now: u64, process: u32) -> bool {
    match u.kind {
        Kind::SourceCheck => {
            let theirs = u
                .path
                .file_name()
                .and_then(OsStr::to_str)
                .and_then(|n| n.strip_prefix(SOURCE_CHECK))
                .and_then(|p| p.parse::<u32>().ok());
            theirs != Some(process) && now.saturating_sub(u.used) >= SOURCE_CHECK_IDLE_S
        }
        k => k.may_go(),
    }
}

/// What the cache folder at `root` holds of the app's kinds. `root` is
/// the cache folder as the app names it (followed where it is a link, as
/// every write of the app's is); nothing under it is followed.
pub fn scan(root: &Path) -> Vec<Unit> {
    let mut units = Vec::new();
    let Ok(entries) = std::fs::read_dir(root) else {
        return units;
    };
    for e in entries.flatten() {
        let name = e.file_name();
        let path = e.path();
        let Some(name) = name.to_str() else {
            continue;
        };
        match name {
            SHARES => children(&path, &mut units, |_| Kind::Share),
            ROOMS => whole(&path, Kind::RoomStores, &mut units),
            PROFILES => {
                for rooms in profiles_rooms(root) {
                    whole(&rooms, Kind::RoomStores, &mut units);
                }
            }
            SOURCES => whole(&path, Kind::Fetched, &mut units),
            MOVIES => children(&path, &mut units, |n| partial(n).unwrap_or(Kind::Movie)),
            PREVIEWS => children(&path, &mut units, |n| partial(n).unwrap_or(Kind::Preview)),
            PLUGINS => children(&path, &mut units, |_| Kind::PluginCache),
            EMOTES => children(&path, &mut units, |_| Kind::Emote),
            DANONI if real_dir(&path) => {
                whole(&path.join("network"), Kind::ImportDownloads, &mut units);
                children(&path.join("staging"), &mut units, |_| Kind::ImportWork);
            }
            n if n == crate::library::CACHE_FILE => whole(&path, Kind::Library, &mut units),
            // Kept by their own rotation (`ddi_log::file`), not the cap.
            LOGS => {}
            n if n
                .strip_prefix(SOURCE_CHECK)
                .is_some_and(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())) =>
            {
                whole(&path, Kind::SourceCheck, &mut units)
            }
            // Not the app's: left alone, not counted.
            _ => {}
        }
    }
    units
}

/// The rooms' stores' folders in the cache folder at `root`, there or
/// not: the standalone profile's, and that of each other profile with a
/// folder there.
pub fn rooms_folders(root: &Path) -> Vec<PathBuf> {
    let mut all = vec![root.join(ROOMS)];
    all.extend(profiles_rooms(root));
    all
}

/// The other profiles' of [`rooms_folders`], by name. Nothing else in a
/// profile's folder, nor a folder there that is no profile's, is the
/// cache's to read; a link is not followed.
fn profiles_rooms(root: &Path) -> Vec<PathBuf> {
    let profiles = root.join(PROFILES);
    if !real_dir(&profiles) {
        return Vec::new();
    }
    let Ok(entries) = std::fs::read_dir(&profiles) else {
        return Vec::new();
    };
    let mut all: Vec<PathBuf> = entries
        .flatten()
        .filter(|e| {
            e.file_name()
                .to_str()
                .is_some_and(|n| Profile::from_key(n).is_some())
        })
        .map(|e| e.path())
        .filter(|p| real_dir(p))
        .map(|p| p.join(ROOMS))
        .collect();
    all.sort();
    all
}

/// A `*.part` name: an extraction's.
fn partial(name: &OsStr) -> Option<Kind> {
    name.to_str()
        .is_some_and(|n| n.ends_with(".part"))
        .then_some(Kind::Partial)
}

/// `path` is a folder, not a link to one.
fn real_dir(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir())
}

/// `path` as one unit of `kind`, where it is there.
fn whole(path: &Path, kind: Kind, units: &mut Vec<Unit>) {
    if let Some((bytes, used)) = measure(path) {
        units.push(Unit {
            path: path.to_path_buf(),
            kind,
            bytes,
            used,
        });
    }
}

/// Each entry of folder `dir` a unit of the kind `kind` gives its name.
/// A `dir` that is a link (or no folder) is not the app's to read.
fn children(dir: &Path, units: &mut Vec<Unit>, kind: impl Fn(&OsStr) -> Kind) {
    if !real_dir(dir) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for e in entries.flatten() {
        // Another process's lock on the kind's folder (`crate::cache::using`).
        if e.file_name() == USERS {
            continue;
        }
        whole(&e.path(), kind(&e.file_name()), units);
    }
}

/// Seconds since the epoch `m` was last written.
fn written(m: &std::fs::Metadata) -> u64 {
    m.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

/// The bytes under `path` and the newest time a file there was written
/// (a folder's own time where it holds none: a folder's changes with
/// what is added or taken away in it, not with its use), never following
/// a link (a link counts as itself: no bytes); `None` where nothing is
/// there.
pub fn measure(path: &Path) -> Option<(u64, u64)> {
    let m = std::fs::symlink_metadata(path).ok()?;
    if !m.is_dir() {
        return Some((if m.is_file() { m.len() } else { 0 }, written(&m)));
    }
    let mut used = None::<u64>;
    let mut bytes = 0u64;
    let mut seen = 0usize;
    let mut stack = vec![path.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            seen += 1;
            if seen > WALK_ENTRIES {
                stack.clear();
                break;
            }
            // `DirEntry::metadata` does not follow a link.
            let Ok(m) = e.metadata() else {
                continue;
            };
            if m.is_dir() {
                stack.push(e.path());
                continue;
            }
            if m.is_file() {
                bytes = bytes.saturating_add(m.len());
            }
            used = Some(used.map_or(written(&m), |u| u.max(written(&m))));
        }
    }
    Some((bytes, used.unwrap_or_else(|| written(&m))))
}

/// The bytes `units` take.
pub fn total(units: &[Unit]) -> u64 {
    units.iter().map(|u| u.bytes).fold(0, u64::saturating_add)
}

/// The units that may go, least recently used first (then by path, so
/// the order is the same however the folder lists them).
pub fn order(units: &[Unit], now: u64, process: u32) -> Vec<usize> {
    let mut at: Vec<usize> = (0..units.len())
        .filter(|&i| may_go(&units[i], now, process))
        .collect();
    at.sort_by(|&a, &b| (units[a].used, &units[a].path).cmp(&(units[b].used, &units[b].path)));
    at
}

/// What became of a unit asked to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tried {
    Gone,
    /// Something uses it: kept.
    InUse,
    /// It could not be moved (kept as it is).
    Failed,
    /// A play started: the pass stops here, what is left goes at the
    /// next.
    Later,
}

/// A pass over the folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pass {
    /// The bytes before, and after.
    pub before: u64,
    pub after: u64,
    /// Which went, in the order they went.
    pub gone: Vec<usize>,
    /// It stopped for a play before it was done ([`Tried::Later`]).
    pub yielded: bool,
}

/// Units going, least recently used first, until `units` take at most
/// `cap` bytes or nothing more may go: `go` asked of each (it says
/// whether something uses it, and moves it away; or that the pass stops,
/// a play having started). A cap of 0 is Clear now.
pub fn prune(
    units: &[Unit],
    cap: u64,
    now: u64,
    process: u32,
    mut go: impl FnMut(&Unit) -> Tried,
) -> Pass {
    let before = total(units);
    let mut after = before;
    let mut gone = Vec::new();
    let mut yielded = false;
    for i in order(units, now, process) {
        if after <= cap {
            break;
        }
        match go(&units[i]) {
            Tried::Gone => {
                after = after.saturating_sub(units[i].bytes);
                gone.push(i);
            }
            Tried::Later => {
                yielded = true;
                break;
            }
            Tried::InUse | Tried::Failed => {}
        }
    }
    Pass {
        before,
        after,
        gone,
        yielded,
    }
}

/// Of `units`, the bytes that cannot go now: kept by their nature, or in
/// use.
pub fn kept(units: &[Unit], now: u64, process: u32, in_use: impl Fn(&Unit) -> bool) -> u64 {
    units
        .iter()
        .filter(|u| !may_go(u, now, process) || in_use(u))
        .map(|u| u.bytes)
        .fold(0, u64::saturating_add)
}
