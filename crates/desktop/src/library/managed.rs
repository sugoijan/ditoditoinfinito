//! Songs kept in a store other than the library's folders, handed to the
//! ordinary desktop playback path, with their stores' own ids (the
//! player's bests, offsets and hidden songs follow them): since round DN2
//! the `managed` delivery of any song source plugin ([`plugin_songs`]: the
//! snapshots `ddi_source_host` admitted, each folder read here by the
//! library's own scanner).

use super::LibSong;

/// A plugin's kept songs (`ddi_source_host::managed`, admitted whole) as
/// the library's: each folder read as the library reads a song folder
/// (links not followed), its id the plugin's, listed in its pack; a song
/// whose id a bundled song has (`taken`) left out, as one whose folder
/// holds no song the game plays: counted in a record, the reasons by
/// their kinds, never their words (they name files) nor the plugin's ids.
/// A folder that reads now as it read in `before` (the store's last
/// read: the same files, each read of the scanner's the same bytes,
/// `ddi_source_host::managed::seen_again`) is not read again; what this
/// read went by is given back for the next. Blocking: run off the
/// window's thread.
pub fn plugin_songs(
    plugin: &str,
    kept: &[ddi_source_host::KeptSong],
    taken: &std::collections::HashSet<String>,
    before: &KeptReads,
) -> (Vec<LibSong>, KeptReads) {
    let mut now = KeptReads::default();
    let songs = plugin_songs_read(plugin, kept, taken, |song| {
        let key = (song.folder.clone(), song.pack.clone());
        if let Some(kept) = before.0.get(&key)
            && ddi_source_host::managed::seen_again(song, &kept.0)
        {
            let read = kept.1.clone();
            now.0.insert(key, kept.clone());
            return read;
        }
        #[cfg(test)]
        scans::count(plugin);
        let (read, seen) = ddi_source_host::managed::read_seen(song, &super::legacy_text);
        if let Some(seen) = seen {
            now.0.insert(key, std::sync::Arc::new((seen, read.clone())));
        }
        read
    });
    (songs, now)
}

/// A plugin's kept songs' folders as last read, by folder and pack: what
/// each read went by and what it gave ([`plugin_songs`]), shared with the
/// read after it where the folder reads the same.
#[derive(Clone, Debug, Default)]
pub struct KeptReads(
    std::collections::HashMap<(std::path::PathBuf, String), std::sync::Arc<FolderRead>>,
);

/// A kept song's folder as read: what the read went by, and what it gave.
type FolderRead = (
    ddi_source_host::managed::Seen,
    Result<ddi_library::scan::Scanned, ddi_library::report::Finding>,
);

/// Test only: the kept songs' folders the library's scanner read, by
/// plugin (each test its own plugin's name).
#[cfg(test)]
pub(crate) mod scans {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    static SCANS: Mutex<BTreeMap<String, usize>> = Mutex::new(BTreeMap::new());

    /// A folder of `plugin`'s read.
    pub(crate) fn count(plugin: &str) {
        *SCANS.lock().unwrap().entry(plugin.to_string()).or_default() += 1;
    }

    /// How many folders of `plugin`'s were read.
    pub(crate) fn of(plugin: &str) -> usize {
        SCANS.lock().unwrap().get(plugin).copied().unwrap_or(0)
    }
}

/// [`plugin_songs`], each song read by `read`.
fn plugin_songs_read(
    plugin: &str,
    kept: &[ddi_source_host::KeptSong],
    taken: &std::collections::HashSet<String>,
    mut read: impl FnMut(
        &ddi_source_host::KeptSong,
    ) -> Result<ddi_library::scan::Scanned, ddi_library::report::Finding>,
) -> Vec<LibSong> {
    let mut out = Vec::with_capacity(kept.len());
    let mut bundled = 0usize;
    let mut unread = Vec::new();
    // A folder read once for each pack it is listed in, however many
    // songs name it (a snapshot may name one folder for each of its
    // songs): the others take that read with their own ids.
    type Read = Result<ddi_library::scan::Scanned, ddi_library::report::Finding>;
    let mut reads: std::collections::HashMap<(&std::path::Path, &str), Read> =
        std::collections::HashMap::new();
    for song in kept {
        if taken.contains(&song.id) {
            bundled += 1;
            continue;
        }
        let got = reads
            .entry((song.folder.as_path(), song.pack.as_str()))
            .or_insert_with(|| read(song))
            .clone()
            .map(|mut scanned| {
                scanned.entry.id = song.id.clone();
                scanned
            });
        match got {
            Ok(scanned) => out.push(LibSong {
                root: song.folder.clone(),
                zip: false,
                dir: scanned.dir,
                pack: scanned.pack,
                pack_banner: None,
                entry: scanned.entry,
                warnings: scanned.warnings,
                notes: scanned.notes,
                work: None,
                fetched: None,
            }),
            Err(why) => unread.push(why),
        }
    }
    if bundled > 0 || !unread.is_empty() {
        ddi_log::warn!(
            target: "ddi::sources",
            plugin = %plugin,
            bundled,
            unread = unread.len(),
            "songs a plugin keeps left out"
        );
        ddi_ui::import_records::kinds("plugin", "passed over", &unread);
    }
    out
}

#[cfg(test)]
mod plugin_tests {
    use super::*;

    const SSC: &str = "#TITLE:Kept;#ARTIST:Someone;#MUSIC:song.ogg;#BPMS:0=120;\n#NOTEDATA:;#STEPSTYPE:dance-single;#DIFFICULTY:Hard;#METER:5;#NOTES:\n1000\n0100\n0010\n0001\n;\n";

    /// A kept song reads as a folder song of its own folder, with the
    /// plugin's id and pack; one that does not read, or has a bundled
    /// song's id, is left out and the rest listed.
    #[test]
    fn kept_songs_read_as_folder_songs_with_their_ids() {
        let root = std::env::temp_dir().join(format!("ddi-kept-songs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["a", "c"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("song.ssc"), SSC).unwrap();
            std::fs::write(root.join(dir).join("song.ogg"), b"OggS").unwrap();
        }
        std::fs::create_dir_all(root.join("b")).unwrap();
        // The store as admitted: canonical.
        let root = root.canonicalize().unwrap();
        let kept = |id: &str, dir: &str| ddi_source_host::KeptSong {
            id: id.into(),
            folder: root.join(dir),
            pack: "Kept".into(),
            store: root.clone(),
        };
        let taken = std::collections::HashSet::from(["bundled-id".to_string()]);
        let (songs, _) = plugin_songs(
            "keeper",
            &[
                kept("u-kept", "a"),
                kept("unread", "b"),
                kept("bundled-id", "c"),
            ],
            &taken,
            &KeptReads::default(),
        );
        assert_eq!(songs.len(), 1);
        let s = &songs[0];
        assert_eq!(s.entry.id, "u-kept");
        assert_eq!(s.pack, "Kept");
        assert_eq!(s.root, root.join("a"));
        assert!(s.dir.is_empty() && !s.zip && s.fetched.is_none() && s.work.is_none());
        assert_eq!(
            s.rooted(&s.entry.chart).to_path(&s.root),
            Some(root.join("a/song.ssc"))
        );
        let _ = std::fs::remove_dir_all(&root);
    }
    /// Songs a plugin names in one folder (as many as a snapshot may
    /// hold) have that folder read once: each listed with its own id and
    /// pack (code review 5, plugins: a folder read once).
    #[test]
    fn a_folder_many_kept_songs_name_is_read_once() {
        let root = std::env::temp_dir().join(format!("ddi-kept-once-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["a", "b"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("song.ssc"), SSC).unwrap();
            std::fs::write(root.join(dir).join("song.ogg"), b"OggS").unwrap();
        }
        let root = root.canonicalize().unwrap();
        let kept = |id: &str, dir: &str, pack: &str| ddi_source_host::KeptSong {
            id: id.into(),
            folder: root.join(dir),
            pack: pack.into(),
            store: root.clone(),
        };
        let songs = [
            kept("k-1", "a", "Kept"),
            kept("k-2", "a", "Kept"),
            kept("k-3", "b", "Kept"),
            kept("k-4", "a", "Kept"),
            kept("k-5", "a", "Other"),
        ];
        let mut reads = 0;
        let listed = plugin_songs_read("keeper", &songs, &Default::default(), |song| {
            reads += 1;
            ddi_source_host::managed::read(song, &crate::library::legacy_text)
        });
        assert_eq!(reads, 3, "a folder read once for each pack it is listed in");
        let got: Vec<(&str, &str, &std::path::Path)> = listed
            .iter()
            .map(|s| (s.entry.id.as_str(), s.pack.as_str(), s.root.as_path()))
            .collect();
        let (a, b) = (root.join("a"), root.join("b"));
        assert_eq!(
            got,
            [
                ("k-1", "Kept", a.as_path()),
                ("k-2", "Kept", a.as_path()),
                ("k-3", "Kept", b.as_path()),
                ("k-4", "Kept", a.as_path()),
                ("k-5", "Other", a.as_path()),
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
