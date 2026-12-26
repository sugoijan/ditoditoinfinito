//! Kept plays for the tests and opt-in tools that read them: the folder
//! desktop keeps its plays in, read and written, a kept play's chart found
//! again by its digest, and a made-up play's record. Test support, in no
//! build of the game.
//!
//! Two tools share it, each a test of its own crate: the achievements'
//! (`achievements_kept.rs`, beside this folder) and the plays tool of the
//! director's study (`crates/director-study/tests/estimate_plays.rs`),
//! which includes this file by its path. It lives with `ddi-ui`, whose
//! history it reads (`state::history`) and which the study already takes
//! for its tests. What is here both use: one that only one of them needs
//! stays in that one. Desktop's tests make up their plays' records with it
//! too (`crates/desktop/tests/common/kept.rs`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use ddi_chart::{ChartDigest, Song};
use ddi_engine::autoplay::Press;
use ddi_engine::player::PlayOptions;
use ddi_ui::state::history::{
    ChartKey, Ending, JUDGE_VERSION, LoggedInput, PlayEntry, PlayRecord, PlaySetup, PlaySummary,
    RECORD_VERSION, RulesetKey,
};

// ---------------------------------------------------------------------
// The songs.

/// The bundled songs as the library reads them, by id.
pub fn bundled() -> Vec<(String, Song)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    ddi_library::bundled_charts::songs(&root).expect("the bundled songs read")
}

/// Every simfile under `dir` (one a folder, `.ssc` before `.sm`), never
/// through a symlinked folder.
pub fn simfiles(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    let pick = ["ssc", "sm"].into_iter().find_map(|ext| {
        entries
            .iter()
            .find(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)))
    });
    if let Some(p) = pick {
        out.push(p.clone());
    }
    let folder = |p: &&PathBuf| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    for p in entries.iter().filter(folder) {
        simfiles(p, out);
    }
}

pub fn read_song(path: &Path) -> Option<Song> {
    let bytes = std::fs::read(path).ok()?;
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    ddi_library::scan::parse_simfile(&ddi_library::pack::decode_text(&bytes), &ext).ok()
}

/// The charts kept plays are found again in, by digest: the first song
/// with a chart of that content (within one song, its last such chart).
#[derive(Default)]
pub struct Charts {
    songs: Vec<Song>,
    by_digest: HashMap<ChartDigest, (usize, usize)>,
}

impl Charts {
    /// Keeps `song` if any chart of it is `wanted` (any not kept yet when
    /// `wanted` is `None`).
    pub fn add(&mut self, song: Song, wanted: Option<&HashSet<ChartDigest>>) {
        let hits: Vec<(ChartDigest, usize)> = (0..song.charts.len())
            .map(|i| (song.chart_digest(i), i))
            .filter(|(d, _)| {
                wanted.is_none_or(|w| w.contains(d)) && !self.by_digest.contains_key(d)
            })
            .collect();
        if hits.is_empty() {
            return;
        }
        for (d, i) in hits {
            self.by_digest.insert(d, (self.songs.len(), i));
        }
        self.songs.push(song);
    }

    /// Keeps the songs under `dirs` with a chart in `wanted`.
    pub fn add_folders(&mut self, dirs: &[PathBuf], wanted: &HashSet<ChartDigest>) {
        let mut files = Vec::new();
        for d in dirs {
            simfiles(d, &mut files);
        }
        for song in files.iter().filter_map(|f| read_song(f)) {
            self.add(song, Some(wanted));
        }
    }

    pub fn find(&self, digest: ChartDigest) -> Option<(&Song, usize)> {
        self.by_digest
            .get(&digest)
            .map(|&(s, i)| (&self.songs[s], i))
    }
}

// ---------------------------------------------------------------------
// A plays folder as desktop's store has it (`FilePlayStore`): each play's
// file, `<id>.json`, and its summary beside it, `<id>.summary.json`.

/// `entry`'s summary: the one kept in `text`, else one made from its
/// record as the game makes it.
pub fn summary_of(entry: &PlayEntry, text: Option<&str>) -> Option<PlaySummary> {
    text.and_then(|s| serde_json::from_str(s).ok())
        .or_else(|| PlaySummary::from_record(&entry.record).ok())
}

/// The plays kept in the folder `dir`, in their ids' order: how many files
/// there were, and those that read with their summaries ([`summary_of`]).
pub fn read_folder(dir: &Path) -> (usize, Vec<(PlayEntry, Option<PlaySummary>)>) {
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    names.sort();
    let (mut found, mut out) = (0, Vec::new());
    for file in names {
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if !name.ends_with(".json") || name.ends_with(".summary.json") {
            continue;
        }
        found += 1;
        let Some(entry) = std::fs::read_to_string(&file)
            .ok()
            .and_then(|t| PlayEntry::from_json(&t).ok())
        else {
            continue;
        };
        let beside = file.with_file_name(name.replace(".json", ".summary.json"));
        let text = std::fs::read_to_string(beside).ok();
        let summary = summary_of(&entry, text.as_deref());
        out.push((entry, summary));
    }
    (found, out)
}

/// Writes `entries` into `dir` as `FilePlayStore::append` does: the play
/// without its summary, and the summary beside it.
pub fn write_folder(dir: &Path, entries: &[PlayEntry]) {
    std::fs::create_dir_all(dir).unwrap();
    for e in entries {
        let played = PlayEntry {
            summary: None,
            ..e.clone()
        };
        std::fs::write(dir.join(format!("{}.json", e.id)), played.to_json()).unwrap();
        if let Some(s) = &e.summary {
            std::fs::write(dir.join(format!("{}.summary.json", e.id)), s).unwrap();
        }
    }
}

/// Whether `dir` may take made-up plays: a folder not there yet, or an
/// empty one (never beside a person's own plays).
pub fn empty_or_new(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

// ---------------------------------------------------------------------
// Made-up plays.

/// `presses` as a play's log keeps them: in time's order, presses before
/// releases at the same time (as teacher-v1 feeds them).
pub fn logged(presses: &[Press]) -> Vec<LoggedInput> {
    let mut inputs: Vec<LoggedInput> = presses
        .iter()
        .flat_map(|p| {
            [(p.press, true), (p.release, false)].map(|(time, pressed)| LoggedInput {
                time,
                lane: p.lane,
                pressed,
            })
        })
        .collect();
    inputs.sort_by(|a, b| a.time.total_cmp(&b.time).then(b.pressed.cmp(&a.pressed)));
    inputs
}

/// Chart `index` of `song`, whose id is `song_id`, as a record names it.
pub fn chart_key(song_id: &str, song: &Song, index: usize) -> ChartKey {
    ChartKey {
        song: song_id.to_string(),
        digest: song.chart_digest(index),
        index: index as u32,
    }
}

/// A made-up play's record: what it was of and how it was played, and
/// nothing of the devices, the settings or the game's version.
pub fn made_up_record(
    chart: ChartKey,
    ruleset: &RulesetKey,
    options: PlayOptions,
    ended: Ending,
    autoplay: bool,
    time: f64,
) -> PlayRecord {
    PlayRecord {
        version: RECORD_VERSION,
        chart,
        ruleset: ruleset.clone(),
        options,
        song_offset: 0.0,
        setup: PlaySetup::default(),
        settings: serde_json::Value::Null,
        ended,
        autoplay: autoplay.then(Default::default),
        time,
        app_version: String::new(),
        judge_version: JUDGE_VERSION,
        origin: None,
        announcer: None,
        remarks: None,
        presses: Vec::new(),
    }
}
