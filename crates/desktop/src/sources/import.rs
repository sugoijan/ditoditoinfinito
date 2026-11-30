//! A fetched item imported (`docs/plans/source-plugins.md`, "Identity"):
//! its songs written into the app's own import store, read by the
//! library as more song folders (`crate::songs::Songs::scanned`), so that
//! afterwards each is an ordinary song of the library (its id
//! `pack::song_id`, its bests and plays by its charts). What was imported
//! from where is kept in `sources/catalog.json`. The fetched copy is let
//! go by its caller.
//!
//! An item has a folder of its own, `sources/items/<source>/<item>/`
//! (`<item>` a hash of the source's id and the item's, never of names:
//! two items never share one, and the same item, at any revision, always
//! lands in its own and replaces only what it wrote there). In it one
//! folder the library reads ([`roots`]) holds the item's files as the
//! item names them: every file under each song's folder, and every file
//! a song names beside or above its folder (a Dancing☆Onigiri work's
//! `../music/…`, a pack's banner), so that the library's readers find
//! them where a play from memory found them. Each file is copied once,
//! whatever songs share it. Written into a staging folder first and
//! renamed into place.
//!
//! Songs imported before (round RS) were written as `sources/library/
//! <source>/<pack>/<song>/`: still read where they are ([`roots`]), and
//! an item imported again removes what its record says it wrote there,
//! where no other record says the same.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ddi_library::path::{RelPath, RelPathBuf};
use ddi_source_host::store::{FetchedSong, ItemFiles, ItemKey, Stored};
use serde::{Deserialize, Serialize};

/// The import store as songs were written into it before round RS: the
/// data folder's `sources/library/`, one folder a source (read still,
/// never written).
pub fn root() -> Option<PathBuf> {
    crate::paths::data_dir().map(|d| d.join("sources").join("library"))
}

/// The import store: the data folder's `sources/items/`, a folder a
/// source, in it a folder an item.
pub fn items_root() -> Option<PathBuf> {
    crate::paths::data_dir().map(|d| d.join("sources").join("items"))
}

/// The folders under `dir` a listing would show: not hidden.
fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = read
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .map(|e| e.path())
        .collect();
    out.sort();
    out
}

/// The folders the library reads of the import store: each item's one
/// folder, then those written before round RS (one a source).
pub fn roots() -> Vec<PathBuf> {
    Places::app().map(|p| roots_in(&p)).unwrap_or_default()
}

/// [`roots`] of `places`.
pub fn roots_in(places: &Places) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for source in subfolders(&places.items) {
        for item in subfolders(&source) {
            out.extend(subfolders(&item).into_iter().take(1));
        }
    }
    if let Some(root) = &places.legacy {
        out.extend(subfolders(root));
    }
    out
}

/// What the catalog keeps of an import.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Imported {
    pub source: String,
    pub item: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision: Option<String>,
    /// Its songs' folders: relative to the import store ([`items_root`])
    /// where `dir` is set, else to the store before round RS ([`root`]).
    pub songs: Vec<String>,
    /// When, milliseconds since the epoch.
    pub at: f64,
    /// Its item's folder, relative to [`items_root`] (`<source>/<item>`);
    /// none for an import before round RS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    /// The ids its songs have in the library, so that another item's
    /// import never takes one (the library lists one song of an id).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
}

fn catalog_path() -> Option<PathBuf> {
    crate::paths::data_dir().map(|d| d.join("sources").join("catalog.json"))
}

/// What was imported, as the catalog keeps it.
pub fn catalog() -> Vec<Imported> {
    catalog_path().map(|p| read_catalog(&p)).unwrap_or_default()
}

fn read_catalog(path: &Path) -> Vec<Imported> {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Where an import writes: the store, its catalog, and the store as songs
/// were written before round RS (whose folders an item imported again
/// removes where its record names them).
#[derive(Clone, Debug)]
pub struct Places {
    pub items: PathBuf,
    pub catalog: PathBuf,
    pub legacy: Option<PathBuf>,
}

impl Places {
    /// The app's: in its data folder.
    pub fn app() -> Option<Places> {
        Some(Places {
            items: items_root()?,
            catalog: catalog_path()?,
            legacy: root(),
        })
    }
}

/// One import at a time reads and writes the catalog and the store.
static IMPORTING: Mutex<()> = Mutex::new(());

/// TESTING ONLY: every import waits while the guard lives (a test that
/// leaves Find songs while one runs).
#[doc(hidden)]
pub fn hold_imports() -> std::sync::MutexGuard<'static, ()> {
    IMPORTING.lock().unwrap_or_else(|e| e.into_inner())
}

/// A folder or file name made from a song's or pack's (data): no
/// separators or control characters, never empty or a dot's, and one
/// every system keeps (`ddi_library::path::portable_name`: no Windows
/// device name).
fn name_of(text: &str, fallback: &str) -> String {
    let cleaned = ddi_library::path::name_chars(text, '_');
    let cleaned = cleaned.trim().trim_matches('.').trim().to_string();
    let cleaned: String = cleaned.chars().take(96).collect();
    let cleaned = ddi_library::path::portable_name(&cleaned);
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

/// Why an import did not happen.
#[derive(Clone, Debug, PartialEq)]
pub enum ImportError {
    /// Its source does not allow keeping it: how far it may go (the
    /// screens word it, as a result's line does).
    Refused(super::Reach),
    /// Writing it failed: what the system said (data, for Details).
    Failed(String),
}

/// `songs` of an item (its `files`) written into the import store as
/// source `source`'s: how many were. The item's own `item` and
/// `revision` go into the catalog. Refused, nothing written, where the
/// level the store keeps for any of their items does not allow keeping
/// them ([`may_keep`]): checked here, whatever offered the import.
pub fn import(
    source: &str,
    item: &str,
    revision: Option<&str>,
    songs: &[FetchedSong],
    files: &ItemFiles,
) -> Result<usize, ImportError> {
    if let Some(song) = songs.iter().find(|s| !may_keep(s)) {
        let reach = super::fetched::item_reach(song.key).unwrap_or(super::Reach::Play);
        return Err(ImportError::Refused(reach));
    }
    let places = Places::app().ok_or_else(|| ImportError::Failed("no data folder".into()))?;
    import_into(&places, source, item, revision, songs, files).map_err(ImportError::Failed)
}

/// Imports of found items running on their threads, and how each
/// ended, kept by the sources (`crate::songs::Songs::poll_source_imports`)
/// whoever watches: the Find songs page that started one may be gone
/// before it ends, and its songs go into the library all the same.
#[derive(Default)]
pub struct Running {
    pending: Vec<(ItemKey, std::sync::mpsc::Receiver<Result<usize, ImportError>>)>,
    /// How the latest ended, by item, for a page that asks
    /// ([`Running::take`]); the oldest let go past [`ENDS_KEPT`].
    ended: Vec<(ItemKey, Result<usize, ImportError>)>,
}

/// The ends of imports [`Running`] keeps for a page to ask about.
const ENDS_KEPT: usize = 16;

impl Running {
    /// Item `key`'s import, ending through `done`.
    pub fn start(
        &mut self,
        key: ItemKey,
        done: std::sync::mpsc::Receiver<Result<usize, ImportError>>,
    ) {
        self.pending.push((key, done));
    }

    /// Whether item `key`'s import is running.
    pub fn running(&self, key: ItemKey) -> bool {
        self.pending.iter().any(|(k, _)| *k == key)
    }

    /// Those that ended since: the items of those that succeeded (their
    /// songs to be read into the library, their fetched copies let go).
    pub fn poll(&mut self) -> Vec<ItemKey> {
        let mut ok = Vec::new();
        let mut still = Vec::new();
        for (key, done) in self.pending.drain(..) {
            match done.try_recv() {
                Ok(result) => {
                    if result.is_ok() {
                        ok.push(key);
                    }
                    self.ended.push((key, result));
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => still.push((key, done)),
                // Its thread gone without an answer.
                Err(std::sync::mpsc::TryRecvError::Disconnected) => self
                    .ended
                    .push((key, Err(ImportError::Failed("the import stopped".into())))),
            }
        }
        self.pending = still;
        let over = self.ended.len().saturating_sub(ENDS_KEPT);
        self.ended.drain(..over);
        ok
    }

    /// How item `key`'s import ended, once (none while it runs).
    pub fn take(&mut self, key: ItemKey) -> Option<Result<usize, ImportError>> {
        let i = self.ended.iter().rposition(|(k, _)| *k == key)?;
        Some(self.ended.remove(i).1)
    }
}

/// Whether fetched song `song` may be imported: its item's level, as
/// the store keeps it, is `keep` (an item the store no longer has is
/// not).
pub fn may_keep(song: &FetchedSong) -> bool {
    super::fetched::item_reach(song.key).is_some_and(super::Reach::keeps)
}

/// The files of an item to import for `songs`, by their paths in it:
/// each song's folder's, and those it names outside it (a work's music,
/// a pack's banner), each once.
fn item_files(songs: &[FetchedSong], files: &ItemFiles) -> BTreeSet<RelPathBuf> {
    // A path as the item has it, found without regard to case where it is
    // not spelled so.
    let lower: HashMap<String, &RelPathBuf> = files
        .0
        .keys()
        .map(|p| (p.as_str().to_lowercase(), p))
        .collect();
    let find = |p: &RelPath| -> Option<RelPathBuf> {
        let p = p.normalize()?;
        if files.0.contains_key(&p) {
            return Some(p);
        }
        lower.get(&p.as_str().to_lowercase()).map(|f| (*f).clone())
    };
    let mut out = BTreeSet::new();
    for song in songs {
        out.extend(
            files
                .0
                .keys()
                .filter(|p| p.starts_with(&song.dir))
                .cloned(),
        );
        let named = ddi_library::share::stored_files(&song.entry)
            .into_iter()
            .map(|(_, named)| song.dir.join(named));
        let work = song.work.iter().flat_map(|w| w.files().cloned());
        out.extend(named.chain(work).filter_map(|p| find(&p)));
    }
    out
}

/// Where an import of item `item` of source `source` goes in the store:
/// its folder, by a hash of the two ids alone (any revision of it lands
/// there), relative to [`items_root`]; another where the catalog says
/// another item wrote that one (a hash's collision).
fn item_dir(source: &str, item: &str, list: &[Imported]) -> String {
    let source_dir = name_of(source, "source");
    let hash = ItemKey::of(source, item, None).0;
    (0..)
        .map(|n| {
            if n == 0 {
                format!("{source_dir}/{hash:016x}")
            } else {
                format!("{source_dir}/{hash:016x}-{n}")
            }
        })
        .find(|dir| {
            !list
                .iter()
                .any(|r| r.dir.as_deref() == Some(dir) && !(r.source == source && r.item == item))
        })
        .expect("a free folder")
}

/// How often the songs' folders are renamed, at most, for ids of their
/// own in the library.
const RENAMES: usize = 8;

/// The songs the library reads in `folder` (an item's one folder,
/// staged), with what each song folder is in it; songs whose ids are in
/// `taken` (or another of these songs') renamed (their folder's name
/// given a number) until none is, where renaming does that (a simfile's
/// song; a work's or a level's id is not its folder's). Their ids.
fn own_ids(folder: &Path, taken: &BTreeSet<String>) -> Vec<String> {
    for _ in 0..=RENAMES {
        let (songs, _) = crate::library::scan_folders(&[folder.to_path_buf()]);
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut renamed = false;
        for s in &songs {
            let clash = taken.contains(&s.entry.id) || !seen.insert(s.entry.id.clone());
            if !clash || s.work.is_some() || ddi_library::ffr::is_level_chart(&s.entry.chart) {
                continue;
            }
            let Some(at) = s.dir.to_path(folder).filter(|p| p.as_path() != folder) else {
                continue;
            };
            let name = s.dir.file_name().to_string();
            let free = (2..)
                .map(|n| at.with_file_name(format!("{name} ({n})")))
                .find(|p| !p.exists())
                .expect("a free name");
            renamed |= std::fs::rename(&at, &free).is_ok();
        }
        if !renamed {
            return songs.into_iter().map(|s| s.entry.id).collect();
        }
    }
    let (songs, _) = crate::library::scan_folders(&[folder.to_path_buf()]);
    songs.into_iter().map(|s| s.entry.id).collect()
}

/// [`import`] into `places`.
pub fn import_into(
    places: &Places,
    source: &str,
    item: &str,
    revision: Option<&str>,
    songs: &[FetchedSong],
    files: &ItemFiles,
) -> Result<usize, String> {
    let _one = IMPORTING.lock().unwrap_or_else(|e| e.into_inner());
    let root = &places.items;
    let list = read_catalog(&places.catalog);
    let paths = item_files(songs, files);
    if paths.is_empty() {
        return Err("no files to import".into());
    }
    // The folder the library reads: named as the item's one top folder,
    // with what is under it, where every song is inside it (the library
    // then names every file as the item does, packs and works alike);
    // else named as its songs' pack, the item's files under it.
    let top = {
        let firsts: BTreeSet<&str> = paths
            .iter()
            .map(|p| p.components().next().unwrap_or(""))
            .collect();
        match firsts.into_iter().collect::<Vec<_>>().as_slice() {
            [t] if songs.iter().all(|s| s.dir.components().count() >= 2)
                && paths.iter().all(|p| p.components().count() >= 2)
                && name_of(t, "") == *t =>
            {
                Some(t.to_string())
            }
            _ => None,
        }
    };
    let (name, strip) = match &top {
        Some(t) => (t.clone(), RelPathBuf::from(t.as_str())),
        None => {
            // The pack of a song at the item's top (the item's own), else
            // the first song's.
            let pack = songs
                .iter()
                .find(|s| s.dir.components().count() <= 1)
                .or(songs.first())
                .map_or("", |s| s.pack.as_str());
            (
                name_of(pack, ddi_library::pack::LOOSE_PACK),
                RelPathBuf::new(),
            )
        }
    };
    let dir = item_dir(source, item, &list);
    // Ids other imports' songs have.
    let taken: BTreeSet<String> = list
        .iter()
        .filter(|r| !(r.source == source && r.item == item))
        .flat_map(|r| r.ids.iter().cloned())
        .collect();
    static STAGINGS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = STAGINGS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let staging = root.join(format!(".staging-{}-{n}", std::process::id()));
    let result = (|| {
        let staged = staging.join("item").join(&name);
        std::fs::create_dir_all(&staged).map_err(|e| e.to_string())?;
        for path in &paths {
            let Some(stored) = files.0.get(path) else {
                continue;
            };
            let inner = path.strip_prefix(&strip).unwrap_or(path);
            let to = inner
                .to_path(&staged)
                .ok_or_else(|| format!("{path}: leaves its item"))?;
            if let Some(parent) = to.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            match stored {
                Stored::Memory(bytes) => std::fs::write(&to, bytes),
                Stored::Disk(file) => std::fs::copy(file, &to).map(|_| ()),
            }
            .map_err(|e| format!("{path}: {e}"))?;
        }
        let ids = own_ids(&staged, &taken);
        // The songs' folders, as the library reads them there.
        let (read, _) = crate::library::scan_folders(std::slice::from_ref(&staged));
        let mut written: Vec<String> = Vec::new();
        for s in &read {
            let at = RelPath::new(&dir).join(&name).join(s.dir.as_str()).into_string();
            if !written.contains(&at) {
                written.push(at);
            }
        }
        // Into place, what this item wrote there before replaced: moved
        // aside first, so that a failure leaves the earlier import.
        let dest = RelPath::new(&dir).to_path(root).ok_or("no item folder")?;
        std::fs::create_dir_all(dest.parent().ok_or("no parent")?).map_err(|e| e.to_string())?;
        let old = staging.join("old");
        if dest.exists() {
            std::fs::rename(&dest, &old).map_err(|e| e.to_string())?;
        }
        if let Err(e) = std::fs::rename(staging.join("item"), &dest) {
            if old.exists() {
                let _ = std::fs::rename(&old, &dest);
            }
            return Err(e.to_string());
        }
        Ok::<_, String>((written, ids))
    })();
    let _ = std::fs::remove_dir_all(&staging);
    let (written, ids) = result?;
    // The catalog: this item's record replaced, and what its import
    // before round RS wrote removed where no other record names it.
    let (before, mut list): (Vec<Imported>, Vec<Imported>) = list
        .into_iter()
        .partition(|r| r.source == source && r.item == item);
    if let Some(legacy) = &places.legacy {
        for r in before.iter().filter(|r| r.dir.is_none()) {
            for song in &r.songs {
                let named_elsewhere = list
                    .iter()
                    .any(|o| o.dir.is_none() && o.songs.contains(song));
                if let (false, Some(folder)) = (named_elsewhere, RelPath::new(song).to_path(legacy))
                {
                    let _ = std::fs::remove_dir_all(folder);
                }
            }
        }
    }
    list.push(Imported {
        source: source.to_string(),
        item: item.to_string(),
        revision: revision.map(str::to_string),
        songs: written,
        at: crate::clock::epoch_ms(),
        dir: Some(dir),
        ids,
    });
    if let Ok(json) = serde_json::to_vec_pretty(&list) {
        let _ = crate::paths::write_whole(&places.catalog, &json);
    }
    Ok(songs.len())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use ddi_library::path::RelPathBuf;
    use ddi_source_host::store::{Assembled, ItemKey, Origin, Store, StoreLimits};

    use super::*;
    use crate::sources::Reach;

    /// A folder's name from a source's or a pack's words: no separator or
    /// control character, no dot or space at its ends, at most 96
    /// characters, the fallback where nothing is left.
    #[test]
    fn a_folder_name_from_words() {
        assert_eq!(name_of("Pack: A/B*?", "x"), "Pack_ A_B__");
        assert_eq!(name_of("a\tb\u{7}c", "x"), "a_b_c");
        assert_eq!(name_of("  ..Song..  ", "x"), "Song");
        assert_eq!(name_of(" . . ", "fallback"), "fallback");
        assert_eq!(name_of("", "fallback"), "fallback");
        assert_eq!(name_of(&"é".repeat(200), "x"), "é".repeat(96));
        assert_eq!(name_of("ソース", "x"), "ソース");
        // A Windows device's name kept by every system (the folders of
        // imports are new: nothing stored is named otherwise).
        assert_eq!(name_of("CON", "x"), "_CON");
        assert_eq!(name_of("aux.ogg", "x"), "_aux.ogg");
        assert_eq!(name_of("com1", "x"), "_com1");
        // Nor a space at its end where the cut leaves one.
        assert_eq!(name_of(&format!("{} ab", "y".repeat(95)), "x"), "y".repeat(95));
    }

    /// Refused as values the screens word (the import's and a room's
    /// upload's backstops), never as English sentences.
    #[test]
    fn a_found_song_below_its_level_is_refused_as_a_value_by_the_import_and_the_upload() {
        let dir = std::env::temp_dir().join(format!("ddi-import-reach-{}", std::process::id()));
        let store = Store::open(dir.join("sources"), StoreLimits::default()).shared();
        let song = |key: ItemKey| FetchedSong {
            id: key.song_id(0),
            key,
            entry: serde_json::from_str(
                r#"{"id":"x","title":"T","artist":"A","chart":"song.ssc","music":"song.wav"}"#,
            )
            .unwrap(),
            pack: "Pack".into(),
            dir: RelPathBuf::from("song"),
            song_key: None,
            warnings: Vec::new(),
            work: None,
        };
        let mut songs = Vec::new();
        for (n, reach) in [Reach::Play, Reach::Rooms, Reach::Keep]
            .into_iter()
            .enumerate()
        {
            let key = ItemKey::of("p", &n.to_string(), None);
            store.lock().unwrap().insert(
                key,
                Origin {
                    plugin: "p".into(),
                    item: n.to_string(),
                    revision: None,
                    reach,
                },
                Assembled {
                    files: BTreeMap::new(),
                    memory: 0,
                    disk: 0,
                    owned: vec![],
                },
                vec![song(key)],
            );
            songs.push(song(key));
        }
        crate::sources::fetched::set_store(Some(store));
        let files = ItemFiles(std::sync::Arc::new(BTreeMap::new()));
        // Played only, or added to rooms only: refused before anything is
        // written (no data folder is even asked for).
        for (s, reach) in songs[..2].iter().zip([Reach::Play, Reach::Rooms]) {
            assert!(!may_keep(s));
            let refused = import(
                "p",
                &s.key.0.to_string(),
                None,
                std::slice::from_ref(s),
                &files,
            );
            assert_eq!(refused, Err(ImportError::Refused(reach)));
        }
        // An item's songs with one that may not be kept: none written.
        assert_eq!(
            import("p", "0", None, &songs, &files),
            Err(ImportError::Refused(Reach::Play))
        );
        // Played here only: not uploaded to a room either (before any
        // request is made).
        let mut told = 0;
        assert_eq!(
            crate::share::upload_room(&songs[0].id, "grant", &mut |_, _| told += 1),
            Err(ddi_library::share::ShareError::NotForRooms)
        );
        assert_eq!(told, 0);
        assert!(may_keep(&songs[2]));
        // A song the store does not have: not kept.
        assert!(!may_keep(&song(ItemKey::of("p", "gone", None))));
        crate::sources::fetched::set_store(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    use crate::sources::this_computer::tests as fixtures;

    /// A store of a test's own under the worktree's scratch folder.
    fn places(name: &str) -> Places {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/scratch/import")
            .join(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Places {
            items: dir.join("items"),
            catalog: dir.join("catalog.json"),
            legacy: Some(dir.join("library")),
        }
    }

    /// An item of `files`, in memory.
    fn item(files: &[(&str, Vec<u8>)]) -> ItemFiles {
        ItemFiles(std::sync::Arc::new(
            files
                .iter()
                .map(|(p, b)| (RelPathBuf::from(*p), Stored::Memory(b.clone().into())))
                .collect(),
        ))
    }

    /// Its songs as the host reads them (desktop's readers of works and
    /// levels too).
    fn songs_of(item: &str, files: &ItemFiles) -> Vec<FetchedSong> {
        let key = ItemKey::of("p", item, None);
        ddi_source_host::assemble::read_songs(
            files,
            key,
            "Test plugin",
            &crate::library::legacy_text,
            crate::library::item_songs,
        )
        .expect("songs")
        .0
    }

    /// The songs the library lists of `places`' store, as it reads it.
    fn library(places: &Places) -> Vec<crate::library::LibSong> {
        crate::library::scan_folders(&roots_in(places)).0
    }

    fn imported(places: &Places, item: &str, files: &ItemFiles) -> usize {
        import_into(places, "p", item, None, &songs_of(item, files), files).unwrap()
    }

    /// A simfile titled `title` whose music is `music`, its notes `rows`.
    fn simfile(title: &str, music: &str, rows: &str) -> Vec<u8> {
        format!(
            "#TITLE:{title};\n#ARTIST:Generated;\n#MUSIC:{music};\n#OFFSET:0;\n#BPMS:0=120;\n#NOTEDATA:;\n#STEPSTYPE:dance-single;\n#DIFFICULTY:Hard;\n#METER:4;\n#NOTES:\n{rows};\n"
        )
        .into_bytes()
    }

    const ROWS: &str = "1000\n0100\n0010\n0001\n";
    const OTHER_ROWS: &str = "0001\n0010\n0100\n1000\n";

    /// `song` loaded as a play loads a library song.
    fn plays(song: &crate::library::LibSong) -> bool {
        crate::library::register_for_tests(std::slice::from_ref(song));
        match crate::play::load::load(&song.entry.id, 44_100) {
            Ok(_) => true,
            Err(e) => {
                eprintln!("{}: {e:?}", song.entry.title);
                false
            }
        }
    }

    #[test]
    fn a_work_imported_plays_with_its_music_beside_its_page() {
        let places = places("work");
        let files = item(&[
            (
                "WorkPack/danoni/work.html",
                fixtures::work_page("Imported Work", "work.wav").into_bytes(),
            ),
            ("WorkPack/music/work.wav", fixtures::silence()),
        ]);
        assert_eq!(imported(&places, "work", &files), 1);
        let songs = library(&places);
        let work = songs
            .iter()
            .find(|s| s.work.is_some())
            .expect("the work in the library");
        assert_eq!(work.pack, "WorkPack", "its pack as the item's");
        assert!(plays(work), "its music where its page names it");
    }

    #[test]
    fn a_simfile_naming_a_file_above_its_folder_plays_once_imported() {
        let places = places("above");
        let files = item(&[
            (
                "Pack/Song Above/song.ssc",
                simfile("Song Above", "../shared.wav", ROWS),
            ),
            ("Pack/shared.wav", fixtures::silence()),
        ]);
        imported(&places, "above", &files);
        let songs = library(&places);
        let song = songs
            .iter()
            .find(|s| s.entry.title == "Song Above")
            .expect("in the library");
        assert_eq!(song.pack, "Pack");
        assert!(plays(song), "its pack's music where it names it");
    }

    #[test]
    fn two_items_with_the_same_folders_keep_both_and_the_catalog_is_true() {
        let places = places("same-folders");
        let a = item(&[
            ("Pack/Song Title/song.ssc", simfile("From A", "song.wav", ROWS)),
            ("Pack/Song Title/song.wav", fixtures::silence()),
        ]);
        let b = item(&[
            ("Pack/Song Title/song.ssc", simfile("From B", "song.wav", OTHER_ROWS)),
            ("Pack/Song Title/song.wav", fixtures::silence()),
        ]);
        imported(&places, "a", &a);
        imported(&places, "b", &b);
        let titles = |places: &Places| -> BTreeSet<String> {
            library(places).into_iter().map(|s| s.entry.title).collect()
        };
        assert_eq!(
            titles(&places),
            BTreeSet::from(["From A".to_string(), "From B".to_string()]),
            "neither removed nor hidden by the other"
        );
        // The catalog: a record each, its songs' folders there.
        let catalog = read_catalog(&places.catalog);
        assert_eq!(catalog.len(), 2);
        for r in &catalog {
            assert!(!r.songs.is_empty());
            for song in &r.songs {
                let at = RelPath::new(song).to_path(&places.items).unwrap();
                assert!(at.join("song.ssc").is_file(), "{r:?}");
            }
        }
        // A newer revision of A: in A's place alone.
        let a2 = item(&[
            ("Pack/Song Title/song.ssc", simfile("From A, again", "song.wav", ROWS)),
            ("Pack/Song Title/song.wav", fixtures::silence()),
        ]);
        let songs = songs_of("a", &a2);
        import_into(&places, "p", "a", Some("r2"), &songs, &a2).unwrap();
        assert_eq!(
            titles(&places),
            BTreeSet::from(["From A, again".to_string(), "From B".to_string()])
        );
        let catalog = read_catalog(&places.catalog);
        assert_eq!(catalog.len(), 2);
        assert!(
            catalog
                .iter()
                .any(|r| r.item == "a" && r.revision.as_deref() == Some("r2"))
        );
    }

    #[test]
    fn a_folder_is_copied_once_and_a_song_at_the_top_takes_nothing_twice() {
        let places = places("once");
        // A song at the item's top, another in a folder of its own, and
        // two levels in one folder.
        let level = fixtures::level(8);
        let files = item(&[
            ("song.ssc", simfile("At The Top", "song.wav", ROWS)),
            ("song.wav", fixtures::silence()),
            ("Other/song.ssc", simfile("In Its Folder", "song.wav", OTHER_ROWS)),
            ("Other/song.wav", fixtures::silence()),
            ("Levels/level_1.swf", level.clone()),
            ("Levels/level_2.swf", level),
        ]);
        let songs = songs_of("once", &files);
        assert_eq!(songs.len(), 4, "{songs:?}");
        import_into(&places, "p", "once", None, &songs, &files).unwrap();
        // Every file once.
        let mut n = 0;
        let mut stack = vec![places.items.clone()];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                if e.file_type().unwrap().is_dir() {
                    stack.push(e.path());
                } else {
                    n += 1;
                }
            }
        }
        assert_eq!(n, 6, "each of the item's files once");
        let listed = library(&places);
        let titles: Vec<&str> = listed.iter().map(|s| s.entry.title.as_str()).collect();
        assert_eq!(listed.len(), 4, "{titles:?}");
        // The catalog names each song folder once.
        let catalog = read_catalog(&places.catalog);
        let folders = &catalog[0].songs;
        let unique: BTreeSet<&String> = folders.iter().collect();
        assert_eq!(unique.len(), folders.len(), "{folders:?}");
    }

    #[test]
    fn an_item_imported_again_removes_what_it_wrote_before_and_nothing_else() {
        let places = places("before");
        let legacy = places.legacy.clone().unwrap();
        // As imports before round RS wrote them: A's song, and a folder
        // another record names too (another item wrote it since).
        for folder in ["p/Pack/Old A", "p/Pack/Shared"] {
            let at = legacy.join(folder);
            std::fs::create_dir_all(&at).unwrap();
            std::fs::write(at.join("song.ssc"), simfile("Old", "song.wav", ROWS)).unwrap();
        }
        let record = |item: &str, songs: &[&str]| Imported {
            source: "p".into(),
            item: item.into(),
            revision: None,
            songs: songs.iter().map(|s| s.to_string()).collect(),
            at: 0.0,
            dir: None,
            ids: Vec::new(),
        };
        std::fs::write(
            &places.catalog,
            serde_json::to_vec(&vec![
                record("a", &["p/Pack/Old A", "p/Pack/Shared"]),
                record("c", &["p/Pack/Shared"]),
            ])
            .unwrap(),
        )
        .unwrap();
        let a = item(&[
            ("Pack/Song A/song.ssc", simfile("A", "song.wav", ROWS)),
            ("Pack/Song A/song.wav", fixtures::silence()),
        ]);
        imported(&places, "a", &a);
        assert!(!legacy.join("p/Pack/Old A").exists(), "A's own folder replaced");
        assert!(legacy.join("p/Pack/Shared").exists(), "another's kept");
        let catalog = read_catalog(&places.catalog);
        assert_eq!(catalog.len(), 2);
        assert!(catalog.iter().any(|r| r.item == "c" && r.dir.is_none()));
    }
}
