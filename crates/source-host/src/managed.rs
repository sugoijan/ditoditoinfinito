//! Songs a plugin keeps in a store of its own (the `managed` delivery,
//! plan `source-plugins`, "What a fetched item is"): the snapshots the
//! host admitted, a plugin's whole store at a time, and how the game reads
//! one of their songs.
//!
//! A snapshot is admitted only whole: every song's id the plugin's own,
//! once; every song's folder a plain relative path inside the store folder
//! the app gave that plugin, reached through no link, and a folder. A
//! snapshot that breaks any of that is refused, and the plugin stopped
//! for it ([`crate::supervisor`]); what it had admitted before stays. Only
//! the plugin's own songs are ever touched: the host never writes in a
//! store.
//!
//! The game lists the songs ([`Managed::generation`] tells it when to look
//! again) and reads each folder itself, by the library's own scanner, as
//! it reads any song's ([`read`]): nothing a plugin says of a song but
//! its id, its folder and its pack is taken.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ddi_library::path::{RelPath, RelPathBuf};
use ddi_library::report::Finding;
use ddi_library::scan::Scanned;
use ddi_source_protocol::ManagedSong;
use ddi_source_protocol::limits::MAX_MANAGED_SONGS;

use crate::assemble::walk;
use crate::store::{ItemFiles, Stored};

/// A song of a plugin's store, as admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeptSong {
    /// The game's id for it: the plugin's own.
    pub id: String,
    /// Its folder, inside the plugin's store (an absolute path, through
    /// no link from the store).
    pub folder: PathBuf,
    /// The pack it is listed in (the plugin's name where it named none).
    pub pack: String,
    /// The store's folder it was admitted in (canonical then): where
    /// [`read`] checks `folder` again.
    pub store: PathBuf,
}

/// A plugin's store as last admitted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kept {
    /// Changes with each admission of this plugin's (the registry's
    /// generation then).
    pub generation: u64,
    /// The store's revision as the plugin named it.
    pub revision: Option<String>,
    pub songs: Arc<Vec<KeptSong>>,
}

/// Every plugin's store as last admitted, by plugin.
#[derive(Debug, Default)]
pub struct Managed {
    generation: u64,
    by_plugin: BTreeMap<String, Kept>,
    /// How many times each plugin's songs were let go of: a supervisor
    /// started before the last of them lists nothing ([`Managed::set`]).
    let_go: BTreeMap<String, u64>,
}

/// The registry the host and the game share.
pub type SharedManaged = Arc<Mutex<Managed>>;

impl Managed {
    /// Changes whenever a plugin's songs do (admitted, or let go).
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// Every plugin's songs, by plugin.
    pub fn all(&self) -> &BTreeMap<String, Kept> {
        &self.by_plugin
    }

    /// `plugin`'s songs, where any were admitted.
    pub fn of(&self, plugin: &str) -> Option<&Kept> {
        self.by_plugin.get(plugin)
    }

    /// How many times `plugin`'s songs were let go of: what a supervisor
    /// started now gives [`Managed::set`].
    pub(crate) fn epoch(&self, plugin: &str) -> u64 {
        self.let_go.get(plugin).copied().unwrap_or(0)
    }

    /// `plugin`'s store is `songs` now, unless its songs were let go of
    /// since `epoch` ([`Managed::epoch`] when its supervisor started):
    /// switched off, or gone, while its snapshot was being admitted, it
    /// lists nothing (code review 5, plugins M1). Whether it was set.
    pub(crate) fn set(
        &mut self,
        plugin: &str,
        epoch: u64,
        revision: Option<String>,
        songs: Vec<KeptSong>,
    ) -> bool {
        if self.epoch(plugin) != epoch {
            return false;
        }
        self.generation += 1;
        self.by_plugin.insert(
            plugin.to_string(),
            Kept {
                generation: self.generation,
                revision,
                songs: Arc::new(songs),
            },
        );
        true
    }

    /// `plugin`'s songs let go of (switched off, or gone): nothing on
    /// disk is touched, and no supervisor of its started before lists any
    /// again. Whether it had any.
    pub(crate) fn remove(&mut self, plugin: &str) -> bool {
        *self.let_go.entry(plugin.to_string()).or_default() += 1;
        let had = self.by_plugin.remove(plugin).is_some();
        if had {
            self.generation += 1;
        }
        had
    }
}

/// `plugin`'s songs let go of in `managed`.
pub(crate) fn let_go(managed: &SharedManaged, plugin: &str) {
    match managed.lock() {
        Ok(mut m) => {
            m.remove(plugin);
        }
        Err(poisoned) => {
            poisoned.into_inner().remove(plugin);
        }
    }
}

/// A snapshot as it comes, a song a frame.
#[derive(Debug, Default)]
pub(crate) struct Collecting {
    pub(crate) revision: Option<String>,
    pub(crate) songs: Vec<ManagedSong>,
    ids: HashSet<String>,
}

impl Collecting {
    pub(crate) fn new(revision: Option<String>) -> Collecting {
        Collecting {
            revision,
            ..Collecting::default()
        }
    }

    /// One more song (each checked by the protocol's limits already):
    /// why it breaks the snapshot, where it does.
    pub(crate) fn push(&mut self, song: ManagedSong) -> Result<(), String> {
        if self.songs.len() >= MAX_MANAGED_SONGS {
            return Err(format!("a snapshot of more than {MAX_MANAGED_SONGS} songs"));
        }
        if !self.ids.insert(song.id.clone()) {
            return Err(format!("song {:?} twice in a snapshot", song.id));
        }
        self.songs.push(song);
        Ok(())
    }
}

/// A snapshot's songs where they are: each folder inside `store` (the
/// folder the app gave the plugin, made before it started), reached
/// through no link, and a folder; `fallback_pack` for a song naming none.
/// Why not, for the first that is not.
pub(crate) fn admit(
    store: &Path,
    songs: Vec<ManagedSong>,
    fallback_pack: &str,
) -> Result<Vec<KeptSong>, String> {
    if songs.is_empty() {
        return Ok(Vec::new());
    }
    let root = store
        .canonicalize()
        .map_err(|e| format!("its store folder: {}", e.kind()))?;
    songs
        .into_iter()
        .map(|song| {
            let folder = inside(&root, RelPath::new(&song.folder))
                .map_err(|why| format!("song {:?}'s folder {why}", song.id))?;
            Ok(KeptSong {
                id: song.id,
                folder,
                pack: song.pack.unwrap_or_else(|| fallback_pack.to_string()),
                store: root.clone(),
            })
        })
        .collect()
}

/// `rel` under `root` (canonical), each part of the way a folder and no
/// link: the path, or why not.
fn inside(root: &Path, rel: &RelPath) -> Result<PathBuf, &'static str> {
    let path = rel.to_path(root).ok_or("leaves the store")?;
    let mut at = root.to_path_buf();
    for part in rel.components() {
        at.push(part);
        let meta = std::fs::symlink_metadata(&at).map_err(|_| "is not there")?;
        if meta.file_type().is_symlink() {
            return Err("goes through a link");
        }
        if !meta.is_dir() {
            return Err("is not a folder");
        }
    }
    if at != path || path == root || !path.starts_with(root) {
        return Err("leaves the store");
    }
    Ok(path)
}

/// `song`'s folder still where it was admitted: its store's folder the
/// same (no link put in its place), the folder inside it as [`inside`]
/// takes it.
fn still_inside(song: &KeptSong) -> Result<(), &'static str> {
    let rel = song
        .folder
        .strip_prefix(&song.store)
        .map_err(|_| "leaves the store")?;
    let rel = rel.to_str().ok_or("leaves the store")?.replace('\\', "/");
    let meta = std::fs::symlink_metadata(&song.store).map_err(|_| "is not there")?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err("leaves the store");
    }
    if song.store.canonicalize().ok().as_ref() != Some(&song.store) {
        return Err("leaves the store");
    }
    inside(&song.store, RelPath::new(&rel)).map(|_| ())
}

/// A kept song read as the library reads a song folder: its folder
/// checked again as at its admission (the store's folder where it was,
/// and no part of the way a link: a plugin may have changed its store
/// since, code review 5, plugins L3), its files walked (links not
/// followed, [`walk`]'s bounds), the song at the folder's top read by the
/// library's scanner, its id the plugin's. Why not, where the folder
/// holds no song the game plays.
pub fn read(song: &KeptSong, legacy: ddi_library::legacy::Decoder) -> Result<Scanned, Finding> {
    read_seen(song, legacy).0
}

/// What a kept song's read went by ([`read_seen`]): its folder's files,
/// and every read the library's scanner made of them with a SHA-256 of
/// what each gave. Nothing else goes into a song's read but its pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    files: Vec<RelPathBuf>,
    reads: Vec<ReadOf>,
    digest: [u8; 32],
}

/// A read the scanner made: the file, and the part of it (where and how
/// much; `None`: all of it).
type ReadOf = (RelPathBuf, Option<(u64, usize)>);

/// [`read`], and what it went by where its folder was walked: the same
/// again ([`seen_again`]), the folder reads as the same song.
pub fn read_seen(
    song: &KeptSong,
    legacy: ddi_library::legacy::Decoder,
) -> (Result<Scanned, Finding>, Option<Seen>) {
    if let Err(why) = still_inside(song) {
        return (Err(Finding::Other(format!("its folder {why}"))), None);
    }
    let files = match folder_files(song) {
        Ok(files) => files,
        Err(why) => return (Err(why), None),
    };
    let paths = files.paths();
    let noting = Noting::new(&files);
    let scan = ddi_library::scan::scan_root(&noting, &paths, &song.pack, &[], legacy);
    let seen = noting.seen(paths);
    let read = match scan.songs.into_iter().find(|s| s.dir.is_empty()) {
        Some(mut scanned) => {
            scanned.entry.id = song.id.clone();
            scanned.pack = song.pack.clone();
            Ok(scanned)
        }
        None => Err(scan
            .failed
            .into_iter()
            .find(|(dir, _)| dir.is_empty())
            .map(|(_, why)| why)
            .unwrap_or(Finding::NoCharts)),
    };
    (read, Some(seen))
}

/// Whether `song`'s folder reads now as it read when `seen` was made (in
/// the same pack): still where it was admitted, the same files, and each
/// read the scanner made giving the same bytes. The scanner goes by
/// nothing else, so it would read the same song; a file changed in any
/// way it reads (whatever its size and time) is a read again.
pub fn seen_again(song: &KeptSong, seen: &Seen) -> bool {
    if still_inside(song).is_err() {
        return false;
    }
    let Ok(files) = folder_files(song) else {
        return false;
    };
    if files.paths() != seen.files {
        return false;
    }
    let noting = Noting::new(&files);
    for (path, part) in &seen.reads {
        match part {
            Some((at, len)) => {
                let _ = ddi_library::scan::Reader::read_at(&noting, path, *at, *len);
            }
            None => {
                let _ = ddi_library::scan::Reader::read(&noting, path);
            }
        }
    }
    // The same reads in the same order (replayed from `seen`): only what
    // they gave can differ.
    noting.digest() == seen.digest
}

/// `song`'s folder's files, walked (links not followed, [`walk`]'s
/// bounds).
fn folder_files(song: &KeptSong) -> Result<ItemFiles, Finding> {
    let walked = walk(&song.folder, false).map_err(|e| Finding::Other(format!("{e:?}")))?;
    let files: BTreeMap<RelPathBuf, Stored> = walked
        .files
        .into_iter()
        .map(|(rel, path, _)| (rel, Stored::Disk(path)))
        .collect();
    Ok(ItemFiles(Arc::new(files)))
}

/// A folder's files read through, each read noted with what it gave.
struct Noting<'a> {
    files: &'a ItemFiles,
    reads: std::cell::RefCell<Vec<ReadOf>>,
    hash: std::cell::RefCell<sha2::Sha256>,
}

impl<'a> Noting<'a> {
    fn new(files: &'a ItemFiles) -> Noting<'a> {
        Noting {
            files,
            reads: Default::default(),
            hash: Default::default(),
        }
    }

    /// A read of `path` (`part`: where and how much) that gave `got`.
    fn note(&self, path: &RelPath, part: Option<(u64, usize)>, got: &Result<Vec<u8>, String>) {
        use sha2::Digest as _;
        let mut h = self.hash.borrow_mut();
        let field = |h: &mut sha2::Sha256, bytes: &[u8]| {
            h.update((bytes.len() as u64).to_le_bytes());
            h.update(bytes);
        };
        field(&mut h, path.as_str().as_bytes());
        match part {
            Some((at, len)) => {
                h.update([1]);
                h.update(at.to_le_bytes());
                h.update((len as u64).to_le_bytes());
            }
            None => h.update([0]),
        }
        match got {
            Ok(bytes) => {
                h.update([0]);
                field(&mut h, bytes);
            }
            Err(why) => {
                h.update([1]);
                field(&mut h, why.as_bytes());
            }
        }
        self.reads.borrow_mut().push((path.to_owned(), part));
    }

    /// What was read, of a folder of `files`.
    fn seen(self, files: Vec<RelPathBuf>) -> Seen {
        use sha2::Digest as _;
        Seen {
            files,
            reads: self.reads.into_inner(),
            digest: self.hash.into_inner().finalize().into(),
        }
    }

    /// What the reads gave, in all ([`Seen`]'s digest).
    fn digest(self) -> [u8; 32] {
        use sha2::Digest as _;
        self.hash.into_inner().finalize().into()
    }
}

impl ddi_library::scan::Reader for Noting<'_> {
    fn read(&self, path: &RelPath) -> Result<Vec<u8>, String> {
        let got = self.files.read(path);
        self.note(path, None, &got);
        got
    }

    fn read_at(&self, path: &RelPath, at: u64, len: usize) -> Result<Vec<u8>, String> {
        let got = self.files.read_at(path, at, len);
        self.note(path, Some((at, len)), &got);
        got
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SSC: &str = "#TITLE:Kept;#ARTIST:Someone;#MUSIC:song.ogg;#BPMS:0=120;\n#NOTEDATA:;#STEPSTYPE:dance-single;#DIFFICULTY:Hard;#METER:5;#NOTES:\n1000\n0100\n0010\n0001\n;\n";

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ddi-managed-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn song(id: &str, folder: &str) -> ManagedSong {
        ManagedSong {
            id: id.into(),
            folder: folder.into(),
            pack: None,
        }
    }

    fn write_song(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("song.ssc"), SSC).unwrap();
        std::fs::write(dir.join("song.ogg"), b"OggS....").unwrap();
    }

    /// Songs inside the store are admitted where they are, under the
    /// plugin's name where they name no pack, and read as the library
    /// reads a folder, with the plugin's ids.
    #[test]
    fn songs_inside_the_store_are_admitted_and_read_with_their_ids() {
        let root = scratch("inside");
        let store = root.join("store");
        write_song(&store.join("songs/k-1"));
        let kept = admit(
            &store,
            vec![
                song("k-1", "songs/k-1"),
                ManagedSong {
                    pack: Some("Named".into()),
                    ..song("k-2", "songs/k-1")
                },
            ],
            "Keeper",
        )
        .unwrap();
        assert_eq!(kept[0].folder, store.join("songs/k-1"));
        assert_eq!(kept[0].pack, "Keeper");
        assert_eq!(kept[1].pack, "Named");
        let scanned = read(&kept[0], &ddi_library::legacy::none).unwrap();
        assert_eq!(scanned.entry.id, "k-1");
        assert_eq!(scanned.entry.title, "Kept");
        assert_eq!(scanned.pack, "Keeper");
        assert!(scanned.dir.is_empty());
        assert!(scanned.entry.charts.iter().all(|c| c.digest.is_some()));
        // Nothing to admit needs no store.
        assert_eq!(
            admit(&root.join("none"), Vec::new(), "Keeper"),
            Ok(Vec::new())
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A folder that is not there, not a folder, the store itself, or
    /// reached through a link (to the outside or not) refuses the whole
    /// snapshot.
    #[test]
    fn a_folder_outside_the_store_refuses_the_snapshot() {
        let root = scratch("outside");
        let store = root.join("store");
        write_song(&store.join("songs/k-1"));
        write_song(&root.join("elsewhere/k-9"));
        std::fs::write(store.join("songs/file"), b"x").unwrap();
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join("elsewhere"), store.join("out")).unwrap();
            std::os::unix::fs::symlink(store.join("songs"), store.join("again")).unwrap();
        }
        let mut bad = vec!["songs/missing", "songs/file", "songs/k-1/song.ssc"];
        if cfg!(unix) {
            bad.extend(["out/k-9", "again/k-1"]);
        }
        for folder in bad {
            let got = admit(
                &store,
                vec![song("k-1", "songs/k-1"), song("k-2", folder)],
                "Keeper",
            );
            assert!(got.is_err(), "{folder}: {got:?}");
        }
        // The protocol's check keeps `..` out before; the path's own
        // conversion refuses it too.
        assert!(inside(&store, RelPath::new("../elsewhere/k-9")).is_err());
        assert!(admit(&root.join("none"), vec![song("k-1", "songs/k-1")], "Keeper").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A song's folder swapped for a link after it was admitted, or its
    /// store's folder swapped, does not read: the folder is checked again
    /// where it is read (code review 5, plugins L3).
    #[cfg(unix)]
    #[test]
    fn a_folder_swapped_for_a_link_after_its_admission_does_not_read() {
        let root = scratch("swapped");
        let store = root.join("store");
        write_song(&store.join("songs/k-1"));
        write_song(&store.join("songs/k-2"));
        write_song(&root.join("elsewhere/k-9"));
        let kept = admit(
            &store,
            vec![song("k-1", "songs/k-1"), song("k-2", "songs/k-2")],
            "Keeper",
        )
        .unwrap();
        assert!(read(&kept[0], &ddi_library::legacy::none).is_ok());
        std::fs::remove_dir_all(store.join("songs/k-1")).unwrap();
        std::os::unix::fs::symlink(root.join("elsewhere/k-9"), store.join("songs/k-1")).unwrap();
        assert!(
            read(&kept[0], &ddi_library::legacy::none).is_err(),
            "the song's folder"
        );
        assert!(
            read(&kept[1], &ddi_library::legacy::none).is_ok(),
            "the other song"
        );
        // The store moved away and a link to it put in its place.
        std::fs::rename(&store, root.join("moved")).unwrap();
        std::os::unix::fs::symlink(root.join("moved"), &store).unwrap();
        assert!(
            read(&kept[1], &ddi_library::legacy::none).is_err(),
            "the store's folder"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A kept song's folder reads the same again while the files it has
    /// and the bytes its read read are the same, whatever else is: a
    /// chart changed in place (its size and time as they were), a file
    /// added, the folder swapped for a link, each reads differently;
    /// bytes the read never looked at (the music's) do not.
    #[cfg(unix)]
    #[test]
    fn a_kept_songs_folder_reads_the_same_again_only_as_it_was_read() {
        let root = scratch("seen");
        let store = root.join("store");
        write_song(&store.join("songs/k-1"));
        write_song(&root.join("elsewhere/k-9"));
        let kept = admit(&store, vec![song("k-1", "songs/k-1")], "Keeper").unwrap();
        let (read, seen) = read_seen(&kept[0], &ddi_library::legacy::none);
        let seen = seen.expect("walked");
        assert_eq!(read, super::read(&kept[0], &ddi_library::legacy::none));
        assert!(seen_again(&kept[0], &seen));
        let folder = store.join("songs/k-1");
        // The music's bytes, which the read does not look at.
        std::fs::write(folder.join("song.ogg"), b"OggS!!!!").unwrap();
        assert!(seen_again(&kept[0], &seen));
        // The chart changed in place, its size and its time as they were.
        let chart = folder.join("song.ssc");
        let time = std::fs::metadata(&chart).unwrap().modified().unwrap();
        std::fs::write(&chart, SSC.replace("#METER:5;", "#METER:6;")).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&chart)
            .unwrap()
            .set_modified(time)
            .unwrap();
        assert!(!seen_again(&kept[0], &seen), "a chart changed in place");
        let (_, seen) = read_seen(&kept[0], &ddi_library::legacy::none);
        let seen = seen.unwrap();
        assert!(seen_again(&kept[0], &seen));
        // A file added.
        std::fs::write(folder.join("banner.png"), b"\x89PNG").unwrap();
        assert!(!seen_again(&kept[0], &seen), "a file added");
        let (_, seen) = read_seen(&kept[0], &ddi_library::legacy::none);
        let seen = seen.unwrap();
        // The folder swapped for a link to another with the same files.
        std::fs::copy(folder.join("song.ssc"), root.join("elsewhere/k-9/song.ssc")).unwrap();
        std::fs::copy(
            folder.join("banner.png"),
            root.join("elsewhere/k-9/banner.png"),
        )
        .unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        std::os::unix::fs::symlink(root.join("elsewhere/k-9"), &folder).unwrap();
        assert!(!seen_again(&kept[0], &seen), "a link in its place");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A snapshot lists a song once, and at most its bound.
    #[test]
    fn a_snapshot_names_each_song_once() {
        let mut c = Collecting::new(Some("r1".into()));
        c.push(song("k-1", "a")).unwrap();
        assert!(c.push(song("k-1", "b")).is_err());
        assert_eq!(c.songs.len(), 1);
    }

    /// A song folder whose song does not read says why; one with its song
    /// one folder down holds none at its top.
    #[test]
    fn a_folder_without_a_song_at_its_top_does_not_read() {
        let root = scratch("unread");
        std::fs::create_dir_all(root.join("empty")).unwrap();
        write_song(&root.join("deeper/inner"));
        for dir in ["empty", "deeper"] {
            let kept = KeptSong {
                id: "k".into(),
                folder: root.join(dir),
                pack: "P".into(),
                store: root.clone(),
            };
            assert!(read(&kept, &ddi_library::legacy::none).is_err(), "{dir}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_registry_changes_with_each_admission_and_release() {
        let mut m = Managed::default();
        let epoch = m.epoch("p");
        assert!(m.set("p", epoch, None, Vec::new()));
        let g = m.generation();
        assert!(m.of("p").is_some());
        assert!(m.remove("p"));
        assert!(m.generation() > g);
        let g = m.generation();
        assert!(!m.remove("p"));
        assert_eq!(m.generation(), g);
        // Let go of since: what was admitted then lists nothing.
        assert!(!m.set("p", epoch, None, Vec::new()));
        assert!(m.of("p").is_none());
        assert_eq!(m.generation(), g);
        assert!(m.set("p", m.epoch("p"), None, Vec::new()));
    }
}
