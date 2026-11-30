//! "This computer" (`docs/plans/source-plugins.md`, section 5 and stage
//! 2): the song source built into the app, searching folders the player
//! names for songs without adding them to the library. TENTATIVE: behind
//! its own switch, off by default (`--sources on|off`), apart from Add
//! songs and changing nothing of it, and easy to take out (this module,
//! its switch and its registration in [`super::Sources`]).
//!
//! What it reads: what the library reads in a folder it lists, by the
//! library's own readers: song folders (a folder with a simfile, `.ssc`,
//! `.sm` or `.dwi`) and zips (`.zip`, `.smzip`) of them by its scanner,
//! and Dancing☆Onigiri works and FFR levels, in a folder or a zip, by its
//! readers of those (`crate::library::works_and_levels`). A work is an
//! item (its page or a dump's manifest, with every song it holds); a
//! level is one (its file, with its music beside it).
//!
//! Bounded: a folder is walked at most [`Bounds::depth`] folders deep,
//! [`Bounds::entries`] entries and [`Bounds::songs`] songs, for at most
//! [`Bounds::time`] of work (time waiting while the game is quiet not
//! counted); a cut is said on the page ([`ThisComputer::cut`]). Symbolic
//! links are never followed, so nothing outside a folder named is read.
//! What it found is kept in memory until the page opens again
//! ([`ThisComputer::refresh`]); nothing is written to disk.
//!
//! A song found is fetched `in place`: its files where they are (a zip's
//! read into memory), read by the store's scanner into `src:` songs a play
//! reads as the library's (`super::fetched`).
//!
//! Imported, it is added to the library where it is (the maintainer,
//! 2026-11-27: "folder in place" instead of copying): its zip, else its
//! pack's folder (the folder it is in, where that is inside the folder
//! named), else its own folder, as Add songs adds one; a work's folder
//! (the one holding all its files) and a level's (its pack's); never a
//! folder searched (a work or a level directly in one is refused, the
//! page saying why); nothing where a song folder of the library holds it
//! already ([`ThisComputer::in_place`]). Fetched, a work's or a level's files are
//! named as the library names them once that folder is added, so its
//! songs, packs and entries are the ones the library then lists.
//!
//! An item's id is a hash of where it is (a song folder's path, a zip's
//! and the song's folder in it, a work's page or manifest, a level's
//! file, each with the zip it is in): the same each run while it stays
//! there, so a play's origin finds it again; moved, it is another item,
//! and the old one is gone. Its revision is its chart's file's size and
//! time (a song folder's simfile, a work's page and its dos, a level's
//! file), or its zip's.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ddi_library::manifest::ManifestEntry;
use ddi_library::pack::{self, ChartFormat, PathIndex};
use ddi_library::path::{RelPath, RelPathBuf};
use ddi_library::scan::{self, Reader as _};
use ddi_library::search::{Query, haystack};
use ddi_source_host::builtin::{
    Answer, Browse, BrowsePage, Builtin, Context, Delivered, Failed, Opened, Page, Search,
};
use ddi_source_host::protocol::check::Accepted;
use ddi_source_host::protocol::{
    Capability, ChartMeta, Choice, Difficulty, FailCode, Filter, FilterKind, FilterValue, Input,
    InputKind, ItemKind, ItemMeta, Node, Step, Text, Unit,
};
use ddi_source_host::store::{ItemFiles, Stored};

use crate::library::files::ZipReader;

/// Its id: never a plugin's.
pub const ID: &str = "this-computer";

/// How far a folder's search goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// Folders deep below the folder named.
    pub depth: usize,
    /// Files and folders looked at.
    pub entries: usize,
    /// Songs read.
    pub songs: usize,
    /// Work on one folder, waiting while the game is quiet not counted.
    pub time: Duration,
    /// A song's files (its folder walked at most 4 deep).
    pub song_files: usize,
}

impl Default for Bounds {
    fn default() -> Bounds {
        Bounds {
            depth: 8,
            entries: 200_000,
            songs: 20_000,
            time: Duration::from_secs(30),
            song_files: ddi_source_host::protocol::limits::MAX_FILES,
        }
    }
}

/// A song folder's own folders walked, at most (`bg/`, `movies/`).
const SONG_DEPTH: usize = 4;

/// What importing a song found adds to the library's song folders
/// ([`ThisComputer::in_place`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InPlace {
    /// This folder (or zip) is added.
    Add(PathBuf),
    /// This song folder of the library's holds it already: nothing added.
    Covered(PathBuf),
    /// It has no folder of its own but this one, a folder searched (a
    /// work or a level directly in it): nothing added, never the folder
    /// searched (decided 2026-11-27).
    Searched(PathBuf),
}

/// What importing a song at `place` adds, the player's folders `named`
/// searched and the library's song folders `listed`: its zip; else its
/// pack's folder, the folder its song folder is in where that is inside a
/// folder named and is not one (a song directly in a folder named has
/// none: never a folder named itself, decided 2026-11-27), unless a
/// listed folder is inside it (it would be read twice); else its own
/// folder; a work's or a level's folder, unless that is a folder named
/// (its files directly there: nothing, [`InPlace::Searched`]); nothing
/// where a listed folder is it or holds it.
fn in_place_of(place: &Place, named: &[PathBuf], listed: &[PathBuf]) -> InPlace {
    let covered = |p: &Path| listed.iter().find(|f| p.starts_with(f)).cloned();
    let path = match place {
        Place::Zip { zip, .. } => zip.clone(),
        Place::Files {
            root, zip: true, ..
        } => root.clone(),
        Place::Files { root, base, .. } => base.to_path(root).unwrap_or_else(|| root.clone()),
        Place::Folder { dir, .. } => {
            dir.parent()
                .filter(|parent| !named.iter().any(|n| parent == n))
                .filter(|parent| named.iter().any(|n| parent.starts_with(n)))
                .filter(|parent| !listed.iter().any(|f| f.starts_with(parent) && f != parent))
                .map_or_else(|| dir.clone(), Path::to_path_buf)
        }
    };
    match covered(&path) {
        Some(f) => InPlace::Covered(f),
        None if matches!(place, Place::Files { zip: false, .. }) && named.contains(&path) => {
            InPlace::Searched(path)
        }
        None => InPlace::Add(path),
    }
}

/// Where a song found is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Place {
    /// A song folder.
    Folder { dir: PathBuf, pack: String },
    /// A song in a zip, its folder inside it.
    Zip { zip: PathBuf, dir: RelPathBuf },
    /// A work's or a level's files in a folder named or a zip (`root`),
    /// by their paths there: delivered named as the library names them
    /// where `base` (the work's or the level's folder; a zip's root) is
    /// what it lists, under `name` (its name, a zip's stem).
    Files {
        root: PathBuf,
        zip: bool,
        base: RelPathBuf,
        name: String,
        files: Vec<RelPathBuf>,
    },
}

/// A song found, as searched and described.
#[derive(Clone, Debug)]
struct Found {
    meta: ItemMeta,
    haystack: String,
    place: Place,
    /// Its original charts' styles and meters.
    charts: Vec<(String, u32)>,
}

/// What a folder holds, as read once.
#[derive(Debug, Default)]
struct Index {
    songs: Vec<Found>,
    /// A bound cut its reading short.
    cut: bool,
}

/// The source.
pub struct ThisComputer {
    folders: Mutex<Vec<PathBuf>>,
    indexes: Mutex<HashMap<PathBuf, Arc<Index>>>,
    bounds: Bounds,
    /// A folder searched since the last refresh was cut short.
    cut: AtomicBool,
}

impl ThisComputer {
    pub fn new(folders: Vec<PathBuf>) -> ThisComputer {
        ThisComputer::with_bounds(folders, Bounds::default())
    }

    pub fn with_bounds(folders: Vec<PathBuf>, bounds: Bounds) -> ThisComputer {
        ThisComputer {
            folders: Mutex::new(folders),
            indexes: Mutex::default(),
            bounds,
            cut: AtomicBool::new(false),
        }
    }

    /// The folders searched when no scope is named.
    pub fn set_folders(&self, folders: Vec<PathBuf>) {
        if let Ok(mut f) = self.folders.lock() {
            *f = folders;
        }
    }

    pub fn folders(&self) -> Vec<PathBuf> {
        self.folders.lock().map(|f| f.clone()).unwrap_or_default()
    }

    /// What was found is forgotten: the next search reads the folders
    /// again (the page opened again).
    pub fn refresh(&self) {
        if let Ok(mut i) = self.indexes.lock() {
            i.clear();
        }
        self.cut.store(false, Ordering::Relaxed);
    }

    /// A folder searched since the last refresh was too large to read
    /// whole.
    pub fn cut(&self) -> bool {
        self.cut.load(Ordering::Relaxed)
    }

    /// The index of `folder`, read now where it was not.
    fn index(&self, cx: &Context, folder: &Path) -> Answer<Arc<Index>> {
        if let Some(i) = self.indexes.lock().ok().and_then(|i| i.get(folder).cloned()) {
            return Ok(i);
        }
        let index = Arc::new(read_folder(cx, folder, &self.bounds)?);
        if index.cut {
            self.cut.store(true, Ordering::Relaxed);
        }
        if let Ok(mut i) = self.indexes.lock() {
            i.insert(folder.to_path_buf(), index.clone());
        }
        Ok(index)
    }

    /// The folders a scope names: one (a folder opened, or one of the
    /// player's), or every one of the player's.
    fn scoped(&self, scope: Option<&str>) -> Vec<PathBuf> {
        match scope {
            Some(s) => vec![PathBuf::from(s)],
            None => self.folders(),
        }
    }

    /// What importing song `item` (found in what was read) adds to the
    /// library's song folders `listed` ([`InPlace`]); `None` where it is not
    /// known now.
    pub fn in_place(&self, item: &str, listed: &[PathBuf]) -> Option<InPlace> {
        let found = self.find(item)?;
        Some(in_place_of(&found.place, &self.folders(), listed))
    }

    /// A song found by its item id, in what was read.
    fn find(&self, item: &str) -> Option<Found> {
        let indexes = self.indexes.lock().ok()?;
        indexes
            .values()
            .flat_map(|i| i.songs.iter())
            .find(|f| f.meta.id == item)
            .cloned()
    }

    /// The song `item` found, reading the player's folders where it is
    /// not known yet (the page opened again since it was found).
    fn find_or_read(&self, cx: &Context, item: &str) -> Answer<Found> {
        if let Some(f) = self.find(item) {
            return Ok(f);
        }
        for folder in self.folders() {
            let _ = self.index(cx, &folder)?;
            if let Some(f) = self.find(item) {
                return Ok(f);
            }
        }
        Err(Failed::new(FailCode::NotFound))
    }
}

/// The style filter's choices: our layouts.
fn style_choices() -> Vec<Choice> {
    ddi_chart::layout::BUILTIN_LAYOUTS
        .iter()
        .map(|id| Choice {
            id: (*id).to_string(),
            label: labelled(|| ddi_ui::screens::data::style_name(id, id)),
        })
        .collect()
}

/// A label in every language the game speaks, from its message.
fn labelled(message: impl Fn() -> ddi_l10n::UiText) -> Text {
    let mut text = Text::default();
    for l in ddi_l10n::all() {
        let words = ddi_l10n::in_language(l, || message().as_str().to_string());
        text.0.insert(l.tag.to_string(), words);
    }
    text
}

impl Builtin for ThisComputer {
    fn id(&self) -> &str {
        ID
    }

    fn accepted(&self) -> Accepted {
        use ddi_l10n::msg::sources as m;
        Accepted {
            protocol: 1,
            capabilities: BTreeSet::from([
                Capability::Input,
                Capability::Search,
                Capability::Filters,
                Capability::Browse,
                Capability::Metadata,
                Capability::Fetch,
            ]),
            inputs: BTreeSet::from([InputKind::Folder]),
            filters: vec![
                Filter {
                    id: "style".into(),
                    label: labelled(m::filter_style),
                    kind: FilterKind::Choice {
                        multiple: true,
                        choices: style_choices(),
                    },
                },
                Filter {
                    id: "level".into(),
                    label: labelled(m::filter_level),
                    kind: FilterKind::Range {
                        min: 1.0,
                        max: 30.0,
                        step: 1.0,
                        unit: Unit::Meter,
                    },
                },
            ],
        }
    }

    fn open(&self, _cx: &Context, input: Input) -> Answer<Opened> {
        if input.kind != InputKind::Folder {
            return Err(Failed::new(FailCode::UnsupportedInput));
        }
        let path = PathBuf::from(&input.value);
        if !path.is_absolute() || !path.is_dir() {
            return Err(Failed::new(FailCode::InvalidInput));
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| input.value.clone());
        Ok(Opened {
            scope: input.value,
            title: Some(Text::en(name)),
        })
    }

    fn search(&self, cx: &Context, search: Search) -> Answer<Page> {
        cx.progress(Step::Searching, None, None);
        let query = Query::new(&search.query, &crate::Nfkd);
        let indexes = self
            .scoped(search.scope.as_deref())
            .iter()
            .map(|folder| self.index(cx, folder))
            .collect::<Answer<Vec<_>>>()?;
        let matching: Vec<&ItemMeta> = indexes
            .iter()
            .flat_map(|index| index.songs.iter())
            .filter(|f| query.matches(&f.haystack) && passes(f, &search.filters))
            .map(|f| &f.meta)
            .collect();
        Ok(paged(&matching, search.cursor.as_deref(), search.page_size))
    }

    fn browse(&self, cx: &Context, browse: Browse) -> Answer<BrowsePage> {
        let node = browse.node.or(browse.scope);
        let Some(node) = node else {
            return Ok(BrowsePage {
                nodes: self
                    .folders()
                    .iter()
                    .map(|f| Node {
                        id: f.display().to_string(),
                        title: f
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| f.display().to_string()),
                        items: None,
                        nodes: None,
                    })
                    .collect(),
                ..BrowsePage::default()
            });
        };
        // A folder's packs, or a pack's songs (`<folder>\u{1f}<pack>`).
        match node.split_once('\u{1f}') {
            None => {
                let folder = PathBuf::from(&node);
                let index = self.index(cx, &folder)?;
                let mut packs: BTreeMap<String, u64> = BTreeMap::new();
                for f in &index.songs {
                    *packs.entry(f.meta.pack.clone().unwrap_or_default()).or_default() += 1;
                }
                Ok(BrowsePage {
                    nodes: packs
                        .into_iter()
                        .map(|(pack, n)| Node {
                            id: format!("{node}\u{1f}{pack}"),
                            title: pack,
                            items: Some(n),
                            nodes: Some(0),
                        })
                        .collect(),
                    ..BrowsePage::default()
                })
            }
            Some((folder, pack)) => {
                let index = self.index(cx, Path::new(folder))?;
                let items: Vec<&ItemMeta> = index
                    .songs
                    .iter()
                    .filter(|f| f.meta.pack.as_deref() == Some(pack))
                    .map(|f| &f.meta)
                    .collect();
                let page = paged(&items, browse.cursor.as_deref(), browse.page_size);
                Ok(BrowsePage {
                    nodes: Vec::new(),
                    items: page.items,
                    cursor: page.cursor,
                    total: page.total,
                })
            }
        }
    }

    fn describe(&self, cx: &Context, item: &str) -> Answer<ItemMeta> {
        self.find_or_read(cx, item).map(|f| f.meta)
    }

    fn fetch(&self, cx: &Context, item: &str) -> Answer<Delivered> {
        let found = self.find_or_read(cx, item)?;
        cx.progress(Step::Reading, None, None);
        match &found.place {
            Place::Folder { dir, pack } => {
                let mut spent = Spent::new(&self.bounds);
                let files = song_files(cx, dir, pack, &self.bounds, &mut spent, true)?
                    .ok_or_else(|| Failed::new(FailCode::TooLarge))?;
                if files.is_empty() {
                    return Err(Failed::new(FailCode::Gone));
                }
                Ok(Delivered {
                    files: files
                        .into_iter()
                        .map(|(rel, f)| (rel, Stored::Disk(f.path)))
                        .collect(),
                    pack: pack.clone(),
                })
            }
            Place::Zip { zip, dir } => {
                let reader = ZipReader::open(zip, &crate::library::legacy_text)
                    .map_err(|e| Failed::with(FailCode::Gone, e))?;
                let prefix = format!("{dir}/");
                let under = |p: &RelPath| dir.is_empty() || p.as_str().starts_with(&prefix);
                // Movies are read by path: not taken from a zip here.
                let names = reader.names.iter().filter(|n| under(n)).map(|n| {
                    let kept = !ddi_library::video::is_movie(n.as_str());
                    (n.as_rel_path(), kept.then(|| n.clone()))
                });
                let files = read_zip_files(cx, &reader, names)?;
                Ok(Delivered {
                    files,
                    pack: found.meta.pack.clone().unwrap_or_default(),
                })
            }
            Place::Files {
                root,
                zip,
                base,
                name,
                files,
            } => {
                let named = |f: &RelPath| RelPath::new(name).join(f.relative_to(base));
                let mut out = BTreeMap::new();
                if *zip {
                    let reader = ZipReader::open(root, &crate::library::legacy_text)
                        .map_err(|e| Failed::with(FailCode::Gone, e))?;
                    let names = files.iter().map(|f| (f.as_rel_path(), Some(named(f))));
                    out = read_zip_files(cx, &reader, names)?;
                } else {
                    for f in files {
                        cx.check()?;
                        // A plain file still, never a link.
                        let path = f
                            .to_path(root)
                            .filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_file()))
                            .ok_or_else(|| Failed::new(FailCode::Gone))?;
                        out.insert(named(f), Stored::Disk(path));
                    }
                }
                Ok(Delivered {
                    files: out,
                    pack: name.clone(),
                })
            }
        }
    }
}

/// The files `names` of zip `reader` read into memory, each by the name
/// given beside it (none: passed over), their sizes held to an item's
/// memory as they add up.
fn read_zip_files<'a>(
    cx: &Context,
    reader: &ZipReader,
    names: impl Iterator<Item = (&'a RelPath, Option<RelPathBuf>)>,
) -> Answer<BTreeMap<RelPathBuf, Stored>> {
    let mut files = BTreeMap::new();
    let mut bytes = 0u64;
    for (name, kept) in names {
        cx.check()?;
        let Some(kept) = kept else {
            continue;
        };
        bytes += reader.size(name).unwrap_or(0);
        if bytes > ddi_source_host::StoreLimits::default().item_memory {
            return Err(Failed::new(FailCode::TooLarge));
        }
        let data = reader
            .read(name)
            .map_err(|e| Failed::with(FailCode::UnreadableContent, e))?;
        files.insert(kept, Stored::Memory(data.into()));
    }
    Ok(files)
}

/// Whether `f` passes the search's filters.
fn passes(f: &Found, filters: &BTreeMap<String, FilterValue>) -> bool {
    let styles: Option<&Vec<String>> = match filters.get("style") {
        Some(FilterValue::Choice { values }) if !values.is_empty() => Some(values),
        _ => None,
    };
    let range = match filters.get("level") {
        Some(FilterValue::Range { min, max }) => Some((*min, *max)),
        _ => None,
    };
    f.charts.iter().any(|(style, meter)| {
        styles.is_none_or(|s| s.contains(style))
            && range.is_none_or(|(lo, hi)| {
                let m = f64::from(*meter);
                lo.is_none_or(|lo| m >= lo) && hi.is_none_or(|hi| m <= hi)
            })
    })
}

/// A page of `all` from `cursor` (an offset): only its items copied.
fn paged(all: &[&ItemMeta], cursor: Option<&str>, size: u32) -> Page {
    let start = cursor
        .and_then(|c| c.parse::<usize>().ok())
        .unwrap_or(0)
        .min(all.len());
    let end = (start + size.max(1) as usize).min(all.len());
    Page {
        total: Some(all.len() as u64),
        cursor: (end < all.len()).then(|| end.to_string()),
        items: all[start..end].iter().map(|&m| m.clone()).collect(),
    }
}

/// Counts work against a folder's time, waiting while the game is quiet
/// left out.
struct Clock {
    spent: Duration,
    since: Instant,
    budget: Duration,
}

impl Clock {
    fn new(budget: Duration) -> Clock {
        Clock {
            spent: Duration::ZERO,
            since: Instant::now(),
            budget,
        }
    }

    /// Between steps: cancelled, or waited while quiet; whether the time
    /// is up.
    fn step(&mut self, cx: &Context) -> Answer<bool> {
        self.spent += self.since.elapsed();
        cx.check()?;
        self.since = Instant::now();
        Ok(self.spent >= self.budget)
    }
}

/// What reading a folder has spent of its bounds: the entries looked at
/// and the work's time, the song folders' own folders included.
struct Spent {
    entries: usize,
    clock: Clock,
}

impl Spent {
    fn new(bounds: &Bounds) -> Spent {
        Spent {
            entries: 0,
            clock: Clock::new(bounds.time),
        }
    }

    /// One more entry looked at: whether the bounds are reached (past
    /// [`Bounds::entries`], or the time up, looked at every 256).
    fn entry(&mut self, cx: &Context, bounds: &Bounds) -> Answer<bool> {
        self.entries += 1;
        if self.entries.is_multiple_of(256) && self.clock.step(cx)? {
            return Ok(true);
        }
        Ok(self.entries > bounds.entries)
    }
}

/// `folder` read: its song folders and zips found and read as songs, then
/// its works and levels, within `bounds`.
fn read_folder(cx: &Context, folder: &Path, bounds: &Bounds) -> Answer<Index> {
    if !folder.is_dir() {
        return Err(Failed::new(FailCode::NotFound));
    }
    let mut spent = Spent::new(bounds);
    let mut index = Index::default();
    let mut song_dirs: Vec<PathBuf> = Vec::new();
    let mut zips: Vec<PathBuf> = Vec::new();
    // The folder's files outside song folders, as the library names a
    // folder's (under its name): where works and levels are looked for.
    let prefix = folder
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| pack::LOOSE_PACK.to_string());
    let mut listed: Vec<RelPathBuf> = Vec::new();
    let mut stack = vec![(folder.to_path_buf(), 0usize)];
    'walk: while let Some((dir, depth)) = stack.pop() {
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        let under = dir
            .strip_prefix(folder)
            .ok()
            .and_then(|r| r.to_str())
            .map(|r| RelPath::new(&prefix).join(r.replace(std::path::MAIN_SEPARATOR, "/")));
        let mut subdirs = Vec::new();
        let mut files = Vec::new();
        let mut dir_zips = Vec::new();
        let mut song = false;
        for e in read.flatten() {
            if spent.entry(cx, bounds)? {
                index.cut = true;
                break 'walk;
            }
            let Some(name) = e.file_name().to_str().map(str::to_string) else {
                continue;
            };
            if pack::is_ignored(&name) {
                continue;
            }
            // Links are never followed: nothing outside the folder named.
            let Ok(kind) = e.file_type() else {
                continue;
            };
            if kind.is_dir() {
                subdirs.push(e.path());
            } else if kind.is_file() {
                if ChartFormat::of(&name).is_some() {
                    song = true;
                } else if ddi_library::zip::archive_stem(&name).is_some() {
                    dir_zips.push(e.path());
                }
                if let Some(under) = &under {
                    files.push(under.join(&name));
                }
            }
        }
        if song {
            // A song folder holds no songs of its own (its zips are its
            // files, as the library has them).
            song_dirs.push(dir);
            continue;
        }
        zips.extend(dir_zips);
        listed.extend(files);
        if depth < bounds.depth {
            subdirs.sort();
            stack.extend(subdirs.into_iter().rev().map(|d| (d, depth + 1)));
        } else if !subdirs.is_empty() {
            index.cut = true;
        }
    }
    song_dirs.sort();
    zips.sort();
    let total = (song_dirs.len() + zips.len()) as u64;
    for (n, dir) in song_dirs.iter().enumerate() {
        if index.songs.len() >= bounds.songs {
            index.cut = true;
            break;
        }
        if spent.clock.step(cx)? {
            index.cut = true;
            break;
        }
        if n % 64 == 0 {
            cx.progress(Step::Reading, Some(n as u64), Some(total));
        }
        let pack = pack_of(dir, folder);
        match read_song_folder(cx, dir, &pack, bounds, &mut spent)? {
            Read::Song(found) => index.songs.push(*found),
            Read::None => {}
            Read::Cut => {
                index.cut = true;
                break;
            }
        }
    }
    // Works and levels, by the library's readers; between each, the
    // bounds (a cancel ends the search).
    let cancelled = std::cell::Cell::new(None);
    let clock = std::cell::RefCell::new(spent.clock);
    let count = std::cell::Cell::new(index.songs.len());
    // Something left unread: past the songs or the time.
    let short = std::cell::Cell::new(false);
    let stop = || {
        if count.get() >= bounds.songs {
            short.set(true);
            return true;
        }
        match clock.borrow_mut().step(cx) {
            Ok(up) => {
                short.set(short.get() || up);
                up
            }
            Err(f) => {
                cancelled.set(Some(f));
                true
            }
        }
    };
    let stopped = || cancelled.take().map_or(Ok(()), Err);
    if !listed.is_empty() && !stop() {
        listed.sort();
        let reader = crate::library::files::DirReader {
            root: folder.to_path_buf(),
        };
        let files = crate::library::files::Prefixed {
            inner: &reader,
            prefix: format!("{prefix}/"),
        };
        let (songs, _) = crate::library::works_and_levels(
            folder,
            &files,
            &listed,
            &prefix,
            pack::LOOSE_PACK,
            &stop,
        );
        let more = works_and_levels_found(folder, false, &prefix, songs);
        count.set(count.get() + more.len());
        index.songs.extend(more);
    }
    stopped()?;
    for zip in &zips {
        if stop() {
            stopped()?;
            break;
        }
        let songs = read_zip(zip, &stop);
        stopped()?;
        count.set(count.get() + songs.len());
        index.songs.extend(songs);
    }
    if short.get() || index.songs.len() > bounds.songs {
        index.cut = true;
    }
    index.songs.truncate(bounds.songs);
    index.songs.sort_by_cached_key(|f| {
        (
            f.meta.pack.clone().unwrap_or_default().to_lowercase(),
            f.meta.title.to_lowercase(),
        )
    });
    Ok(index)
}

/// The pack a song folder is in: its parent's name (the folder named's,
/// for a song folder named itself).
fn pack_of(dir: &Path, folder: &Path) -> String {
    let parent = if dir == folder {
        folder.parent()
    } else {
        dir.parent()
    };
    parent
        .and_then(Path::file_name)
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| pack::LOOSE_PACK.to_string())
}

/// A song folder's files as the scanner names them (`Pack/Song/…`),
/// each with its file and size; links never followed. Every entry of its
/// own folders counts toward the bounds in `spent` (and its own entries
/// too where `top`: a folder's walk counted those already): `None` where
/// they are reached.
fn song_files(
    cx: &Context,
    dir: &Path,
    pack: &str,
    bounds: &Bounds,
    spent: &mut Spent,
    top: bool,
) -> Answer<Option<BTreeMap<RelPathBuf, SongFile>>> {
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = format!("{pack}/{name}");
    let mut out = BTreeMap::new();
    let mut stack = vec![(dir.to_path_buf(), base, 0usize)];
    while let Some((d, prefix, depth)) = stack.pop() {
        cx.check()?;
        let Ok(read) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in read.flatten() {
            if (top || depth > 0) && spent.entry(cx, bounds)? {
                return Ok(None);
            }
            let Some(n) = e.file_name().to_str().map(str::to_string) else {
                continue;
            };
            let rel = format!("{prefix}/{n}");
            if pack::is_ignored(&n) || RelPath::new(&rel).normalize().is_none() {
                continue;
            }
            let Ok(kind) = e.file_type() else {
                continue;
            };
            if kind.is_dir() && depth < SONG_DEPTH {
                stack.push((e.path(), rel, depth + 1));
            } else if kind.is_file() {
                if out.len() >= bounds.song_files {
                    return Err(Failed::new(FailCode::TooLarge));
                }
                let meta = e.metadata().ok();
                out.insert(
                    RelPathBuf::from(rel),
                    SongFile {
                        path: e.path(),
                        size: meta.as_ref().map_or(0, std::fs::Metadata::len),
                        modified: meta.as_ref().map(crate::library::files::modified),
                    },
                );
            }
        }
    }
    Ok(Some(out))
}

/// A file of a song folder: where it is, its size and when it was
/// modified (as [`stamp`] writes it), from its entry's metadata.
struct SongFile {
    path: PathBuf,
    size: u64,
    modified: Option<u64>,
}

/// What reading a song folder came to.
enum Read {
    Song(Box<Found>),
    /// Not a song the scanner reads.
    None,
    /// The folder's bounds reached in it.
    Cut,
}

/// A song folder read as the scanner reads it, within what `spent` has
/// left of `bounds`.
fn read_song_folder(
    cx: &Context,
    dir: &Path,
    pack: &str,
    bounds: &Bounds,
    spent: &mut Spent,
) -> Answer<Read> {
    let files = match song_files(cx, dir, pack, bounds, spent, false) {
        Ok(Some(files)) => files,
        Ok(None) => return Ok(Read::Cut),
        Err(f) if f.code == FailCode::Cancelled => return Err(f),
        Err(_) => return Ok(Read::None),
    };
    Ok(match read_song(dir, pack, files) {
        Some(found) => Read::Song(Box::new(found)),
        None => Read::None,
    })
}

/// A song folder's `files` read as the scanner reads them.
fn read_song(
    dir: &Path,
    pack: &str,
    files: BTreeMap<RelPathBuf, SongFile>,
) -> Option<Found> {
    let size: u64 = files.values().map(|f| f.size).sum();
    let paths: Vec<RelPathBuf> = files.keys().cloned().collect();
    let reader = ItemFiles(Arc::new(
        files
            .iter()
            .map(|(rel, f)| (rel.clone(), Stored::Disk(f.path.clone())))
            .collect(),
    ));
    let c = pack::find_songs(&paths, pack).into_iter().next()?;
    let empty: [RelPathBuf; 0] = [];
    let scanned = scan::scan_song(
        &reader,
        &PathIndex::new(&paths),
        &c,
        &PathIndex::new(&empty),
        &crate::library::legacy_text,
    )
    .ok()?;
    // The chart's metadata as its folder was read, else (none read then)
    // the chart's own.
    let revision = files.get(&c.chart).and_then(|f| match f.modified {
        Some(modified) => Some(stamp_of(f.size, modified)),
        None => std::fs::metadata(&f.path).ok().map(|m| stamp(&m)),
    });
    let id = item_id(&dir.display().to_string());
    Some(found(
        id,
        &scanned.entry,
        &scanned.pack,
        size,
        revision,
        Place::Folder {
            dir: dir.to_path_buf(),
            pack: pack.to_string(),
        },
    ))
}

/// A zip's songs, as the scanner reads them in it, then its works and
/// levels as the library reads them in a zip it lists (until `stop`).
fn read_zip(zip: &Path, stop: &dyn Fn() -> bool) -> Vec<Found> {
    let Ok(reader) = ZipReader::open(zip, &crate::library::legacy_text) else {
        return Vec::new();
    };
    let stem = zip
        .file_name()
        .and_then(|n| n.to_str())
        .and_then(ddi_library::zip::archive_stem)
        .unwrap_or(pack::LOOSE_PACK)
        .to_string();
    let revision = std::fs::metadata(zip).ok().map(|m| stamp(&m));
    let scan = scan::scan_root(
        &reader,
        &reader.names,
        &stem,
        &[],
        &crate::library::legacy_text,
    );
    // Each song folder's size, its entries' (all of the zip's for a song
    // at its top), added up in one pass over the entries.
    let mut sizes: std::collections::HashMap<&str, u64> = scan
        .songs
        .iter()
        .filter(|s| !s.dir.is_empty())
        .map(|s| (s.dir.as_str(), 0))
        .collect();
    let mut whole = 0u64;
    for n in &reader.names {
        let Some(size) = reader.size(n) else {
            continue;
        };
        whole += size;
        let mut at = n.as_str();
        while let Some((parent, _)) = at.rsplit_once('/') {
            if let Some(sum) = sizes.get_mut(parent) {
                *sum += size;
            }
            at = parent;
        }
    }
    let sizes: std::collections::HashMap<String, u64> =
        sizes.into_iter().map(|(d, n)| (d.to_string(), n)).collect();
    let mut out: Vec<Found> = scan
        .songs
        .into_iter()
        .map(|s| {
            let size = if s.dir.is_empty() {
                whole
            } else {
                sizes[s.dir.as_str()]
            };
            let id = item_id(&format!("{}!{}", zip.display(), s.dir));
            found(
                id,
                &s.entry,
                &s.pack,
                size,
                revision.clone(),
                Place::Zip {
                    zip: zip.to_path_buf(),
                    dir: s.dir.clone(),
                },
            )
        })
        .collect();
    // As the library names a zip listed alone: under its stem.
    let names: Vec<RelPathBuf> = reader
        .names
        .iter()
        .map(|n| RelPath::new(&stem).join(n))
        .collect();
    let files = crate::library::files::Prefixed {
        inner: &reader,
        prefix: format!("{stem}/"),
    };
    let (songs, _) = crate::library::works_and_levels(zip, &files, &names, &stem, &stem, stop);
    out.extend(works_and_levels_found(zip, true, &stem, songs));
    out
}

/// The items of the works and levels `songs` read in `root` (a folder
/// named, or a zip), as the library lists them read under `prefix`
/// (`crate::library::works_and_levels`): a work an item with all its
/// songs (its page or manifest the key), a level one (its file).
fn works_and_levels_found(
    root: &Path,
    zip: bool,
    prefix: &str,
    songs: Vec<crate::library::LibSong>,
) -> Vec<Found> {
    let reader = if zip {
        ZipReader::open(root, &crate::library::legacy_text).ok()
    } else {
        None
    };
    let zip_stamp = zip
        .then(|| std::fs::metadata(root).ok().map(|m| stamp(&m)))
        .flatten();
    // A file's size and stamp where it is.
    let size = |f: &RelPath| -> u64 {
        match &reader {
            Some(r) => r.size(f).unwrap_or(0),
            None => f
                .to_path(root)
                .and_then(|p| std::fs::metadata(p).ok())
                .map_or(0, |m| m.len()),
        }
    };
    let stamps = |files: &[&RelPath]| -> Option<String> {
        if zip {
            return zip_stamp.clone();
        }
        let each: Option<Vec<String>> = files
            .iter()
            .map(|f| {
                f.to_path(root)
                    .and_then(|p| std::fs::metadata(p).ok())
                    .map(|m| stamp(&m))
            })
            .collect();
        each.map(|e| e.join("+"))
    };
    // A work's songs together, by its page or manifest; a level alone.
    let mut groups: Vec<(RelPathBuf, Vec<crate::library::LibSong>)> = Vec::new();
    for s in songs {
        let key = match &s.work {
            Some(w) => w.source.clone(),
            None => s.rooted(s.entry.chart.as_str()),
        };
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, g)) => g.push(s),
            None => groups.push((key, vec![s])),
        }
    }
    let mut out = Vec::new();
    for (key, songs) in groups {
        let first = &songs[0];
        let (files, base, chart_files): (Vec<RelPathBuf>, RelPathBuf, Vec<RelPathBuf>) =
            match &first.work {
                Some(w) => {
                    let mut files: Vec<RelPathBuf> = songs
                        .iter()
                        .filter_map(|s| s.work.as_ref())
                        .flat_map(|w| w.files().cloned())
                        .collect();
                    files.sort();
                    files.dedup();
                    // The folder holding all its files.
                    let mut base = w.source.parent().to_rel_path_buf();
                    while !files.iter().all(|f| f.starts_with(&base)) {
                        base = base.parent().to_rel_path_buf();
                    }
                    let charts = std::iter::once(w.source.clone())
                        .chain(w.dos.as_ref().map(|(d, _)| d.clone()))
                        .collect();
                    (files, base, charts)
                }
                None => {
                    let chart = first.rooted(first.entry.chart.as_str());
                    let mut files = vec![chart.clone()];
                    let music = first.rooted(first.entry.music.as_str());
                    if music != chart && !first.entry.music.is_empty() {
                        files.push(music);
                    }
                    (files, first.dir.clone(), vec![chart])
                }
            };
        let base = if zip { RelPathBuf::new() } else { base };
        let name = match base.file_name() {
            "" => prefix.to_string(),
            n => n.to_string(),
        };
        let kind = match first.work {
            Some(_) => "work",
            None => "level",
        };
        let id = item_id(&format!("{kind}:{}!{key}", root.display()));
        let total: u64 = files.iter().map(|f| size(f)).sum();
        let refs: Vec<&RelPath> = chart_files.iter().map(|f| f.as_rel_path()).collect();
        let place = Place::Files {
            root: root.to_path_buf(),
            zip,
            base,
            name: name.clone(),
            files,
        };
        let mut f = found(id, &first.entry, &name, total, stamps(&refs), place);
        if songs.len() > 1 {
            // A work of several songs: one item, named by its folder,
            // found by any of its songs.
            let entries: Vec<&ManifestEntry> = songs.iter().map(|s| &s.entry).collect();
            f.meta.kind = Some(ItemKind::Pack);
            f.meta.title = name.clone();
            f.meta.artist = None;
            f.meta.title_translit = None;
            f.meta.artist_translit = None;
            f.meta.length = None;
            f.meta.bpm = None;
            f.meta.charts = entries
                .iter()
                .flat_map(|e| chart_metas(e))
                .take(ddi_source_host::protocol::limits::MAX_CHARTS)
                .collect();
            f.charts = entries.iter().flat_map(|e| chart_pairs(e)).collect();
            f.haystack = entries
                .iter()
                .map(|e| haystack_of(e, &name))
                .collect::<Vec<_>>()
                .join("\u{1f}");
            // The room list's key is a song's: none for several.
            f.meta.song_key = None;
        }
        out.push(f);
    }
    out
}

/// A file's size and time, as a revision.
fn stamp(m: &std::fs::Metadata) -> String {
    stamp_of(m.len(), crate::library::files::modified(m))
}

/// A size and a time (`crate::library::files::modified`'s), as [`stamp`]
/// writes them.
fn stamp_of(len: u64, modified: u64) -> String {
    format!("{len:x}-{modified:x}")
}

/// An item's id: its place's hash.
fn item_id(place: &str) -> String {
    format!("{:016x}", pack::fnv1a64(place.as_bytes()))
}

/// A difficulty's name as ours.
fn difficulty(name: &str) -> Difficulty {
    match name.to_ascii_lowercase().as_str() {
        "beginner" => Difficulty::Beginner,
        "easy" => Difficulty::Easy,
        "medium" => Difficulty::Medium,
        "hard" => Difficulty::Hard,
        "challenge" => Difficulty::Challenge,
        _ => Difficulty::Edit,
    }
}

fn found(
    id: String,
    entry: &ManifestEntry,
    pack: &str,
    size: u64,
    revision: Option<String>,
    place: Place,
) -> Found {
    let bpm: Vec<f64> = entry
        .bpm
        .split('-')
        .filter_map(|b| b.trim().parse::<f64>().ok())
        .collect();
    let meta = ItemMeta {
        id,
        kind: Some(ItemKind::Song),
        title: entry.title.clone(),
        artist: (!entry.artist.is_empty()).then(|| entry.artist.clone()),
        title_translit: (!entry.title_translit.is_empty()).then(|| entry.title_translit.clone()),
        artist_translit: (!entry.artist_translit.is_empty())
            .then(|| entry.artist_translit.clone()),
        pack: Some(pack.to_string()),
        charts: chart_metas(entry),
        length: (entry.length > 0.0).then_some(entry.length),
        bpm: match bpm.as_slice() {
            [b] => Some([*b, *b]),
            [lo, .., hi] => Some([*lo, *hi]),
            [] => None,
        },
        size: Some(size),
        revision,
        song_key: entry.song_key(),
        ..ItemMeta::default()
    };
    Found {
        charts: chart_pairs(entry),
        meta,
        haystack: haystack_of(entry, pack),
        place,
    }
}

/// An entry's original charts.
fn originals(entry: &ManifestEntry) -> impl Iterator<Item = &ddi_library::manifest::ChartInfo> {
    entry.charts.iter().filter(|c| c.derivation.is_none())
}

/// An entry's original charts as an item lists them (at most
/// `MAX_CHARTS`).
fn chart_metas(entry: &ManifestEntry) -> Vec<ChartMeta> {
    originals(entry)
        .take(ddi_source_host::protocol::limits::MAX_CHARTS)
        .map(|c| ChartMeta {
            style: c.layout.clone(),
            difficulty: difficulty(&c.difficulty),
            meter: Some(c.meter),
            name: (!c.name.is_empty()).then(|| c.name.clone()),
            author: (!c.credit.is_empty()).then(|| c.credit.clone()),
        })
        .collect()
}

/// An entry's original charts' styles and meters, as the filters read
/// them.
fn chart_pairs(entry: &ManifestEntry) -> Vec<(String, u32)> {
    originals(entry).map(|c| (c.layout.clone(), c.meter)).collect()
}

/// What a search matches an entry by, in pack `pack`.
fn haystack_of(entry: &ManifestEntry, pack: &str) -> String {
    haystack(
        [entry.title.as_str(), entry.artist.as_str(), pack],
        [entry.title_translit.as_str(), entry.artist_translit.as_str()],
        &crate::Nfkd,
    )
}

#[cfg(test)]
pub(super) mod tests;
