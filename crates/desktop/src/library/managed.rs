//! Songs kept in a store other than the library's folders, handed to the
//! ordinary desktop playback path, with their stores' own ids (the
//! player's bests, offsets and hidden songs follow them):
//!
//! - the DanOni importer's verified publication ([`songs`], over its own
//!   protocol: `crate::danoni`). Hosts never reconstruct managed-store
//!   transaction paths or rescan its tree;
//! - and since round DN2 the `managed` delivery of any song source plugin
//!   ([`plugin_songs`]: the snapshots `ddi_source_host` admitted, each
//!   folder read here by the library's own scanner).

use super::LibSong;
#[cfg(danoni_importer)]
use ddi_library::manifest::ManifestEntry;
#[cfg(danoni_importer)]
use std::path::PathBuf;

#[cfg(danoni_importer)]
pub struct PlaybackSong {
    pub pack: Option<String>,
    pub entry: ManifestEntry,
    pub directory: PathBuf,
}
#[cfg(danoni_importer)]
pub struct PlaybackSnapshot {
    pub songs: Vec<PlaybackSong>,
}

/// Retains SDK ids so settings/history survive replacement. Catalog entries stay
/// original-only; enrich a clone from the verified SSC for ordinary playback.
#[cfg(danoni_importer)]
pub fn songs(snapshot: PlaybackSnapshot) -> Result<Vec<LibSong>, String> {
    snapshot
        .songs
        .into_iter()
        .map(|song| {
            let chart = song
                .entry
                .chart
                .to_path(&song.directory)
                .ok_or_else(|| "Invalid managed chart path".to_string())?;
            let text = std::fs::read_to_string(chart)
                .map_err(|e| format!("Cannot read managed chart: {e}"))?;
            let parsed = ddi_library::scan::parse_simfile(&text, "ssc")
                .map_err(|e| format!("Cannot parse managed chart: {e}"))?;
            if song.entry.charts.iter().any(|chart| {
                parsed
                    .charts
                    .get(chart.index)
                    .is_none_or(|c| c.derivation.is_some())
            }) {
                return Err("Managed SSC is missing an admitted source chart".into());
            }
            let entry = ddi_library::manifest::with_chart_variants(&song.entry, &parsed);
            if !entry.charts.starts_with(&song.entry.charts) {
                return Err("Chart variants changed admitted source metadata".into());
            }
            Ok(LibSong {
                root: song.directory,
                zip: false,
                dir: Default::default(),
                pack: song.pack.unwrap_or_else(|| "DanOni imports".into()),
                pack_banner: None,
                entry,
                warnings: Vec::new(),
                notes: Vec::new(),
                work: None,
                fetched: None,
            })
        })
        .collect()
}

/// A plugin's kept songs (`ddi_source_host::managed`, admitted whole) as
/// the library's: each folder read as the library reads a song folder
/// (links not followed), its id the plugin's, listed in its pack; a song
/// whose id a bundled song has (`taken`) left out, as one whose folder
/// holds no song the game plays, each said in a record. Blocking: run off
/// the window's thread.
pub fn plugin_songs(
    plugin: &str,
    kept: &[ddi_source_host::KeptSong],
    taken: &std::collections::HashSet<String>,
) -> Vec<LibSong> {
    let mut out = Vec::with_capacity(kept.len());
    for song in kept {
        if taken.contains(&song.id) {
            ddi_log::warn!(
                target: "ddi::sources",
                plugin = %plugin,
                song = %song.id,
                "a kept song has a bundled song's id: left out"
            );
            continue;
        }
        match ddi_source_host::managed::read(song, &super::legacy_text) {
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
            Err(why) => ddi_log::warn!(
                target: "ddi::sources",
                plugin = %plugin,
                song = %song.id,
                why = ?why,
                "a kept song did not read"
            ),
        }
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
        let kept = |id: &str, dir: &str| ddi_source_host::KeptSong {
            id: id.into(),
            folder: root.join(dir),
            pack: "Kept".into(),
        };
        let taken = std::collections::HashSet::from(["bundled-id".to_string()]);
        let songs = plugin_songs(
            "keeper",
            &[
                kept("u-kept", "a"),
                kept("unread", "b"),
                kept("bundled-id", "c"),
            ],
            &taken,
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
}

#[cfg(all(test, danoni_importer))]
mod tests {
    use super::*;

    #[test]
    fn adapter_keeps_admitted_identity_and_adds_separate_playable_variants() {
        let directory = std::env::temp_dir().join(format!(
            "ddi-managed-adapter-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let text = "#VERSION:0.83;#TITLE:Export;#BPMS:0=120;#NOTEDATA:;\
            #STEPSTYPE:danoni-5;#CHARTNAME:Hard;#DIFFICULTY:Hard;#METER:8;\
            #BPMS:0=120;#NOTES:10000\n00100\n00001\n00000;";
        std::fs::write(directory.join("song.ssc"), text).unwrap();
        let original = ddi_chart::formats::sm::parse_ssc(text).unwrap();
        let mut entry = ddi_library::manifest::summarize(Default::default(), &original);
        entry.id = "u-sdk-stable-id".into();
        entry.chart = "song.ssc".into();
        entry.music = "music.opus".into();
        let admitted = serde_json::to_vec(&entry).unwrap();
        let rows = songs(PlaybackSnapshot {
            songs: vec![PlaybackSong {
                pack: Some("Collection".into()),
                entry: entry.clone(),
                directory: directory.clone(),
            }],
        })
        .unwrap();
        let song = &rows[0];
        assert_eq!(song.entry.id, entry.id);
        assert_eq!(song.pack, "Collection");
        assert_eq!(song.root, directory);
        assert!(song.dir.as_str().is_empty());
        assert!(!song.zip);
        assert!(song.work.is_none());
        assert_eq!(&song.entry.charts[..entry.charts.len()], entry.charts);
        // Without onigiri, and on pump single.
        assert_eq!(song.entry.charts.len(), 3);
        assert_eq!(song.entry.charts[1].layout, "dance-single");
        assert!(song.entry.charts[1].derivation.is_some());
        assert_eq!(song.entry.charts[2].layout, "pump-single");
        assert!(song.entry.charts[2].derivation.is_some());
        assert_ne!(song.entry.charts[0].digest, song.entry.charts[1].digest);
        assert!(!song.entry.needs_chart_variants());
        assert_eq!(serde_json::to_vec(&entry).unwrap(), admitted);
        assert_eq!(
            std::fs::read_to_string(directory.join("song.ssc")).unwrap(),
            text
        );
        std::fs::write(directory.join("song.ssc"), "not a simfile").unwrap();
        assert!(
            songs(PlaybackSnapshot {
                songs: vec![PlaybackSong {
                    pack: None,
                    entry,
                    directory: directory.clone()
                }]
            })
            .is_err()
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}
