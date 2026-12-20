//! The bundled charts' list (`ddi_library::bundled_charts`) against a
//! fresh reading of `assets/songs/`: it must be what `xtask gen-songs`
//! writes from the songs as they are, and it must tell the shipped charts
//! from an edited chart, the same chart under another song's id and an
//! imported song's.

use std::path::{Path, PathBuf};

use ddi_chart::{Difficulty, NoteKind, Song};
use ddi_library::bundled_charts::{self, BundledChart, PATH, REGENERATE};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every bundled song's id and the song as `xtask gen-songs` reads it (its
/// simfile chosen as for imported songs, read through
/// `ddi_library::scan::parse_simfile`), by id.
fn bundled_songs() -> Vec<(String, Song)> {
    let dir = root().join("assets/songs");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    assert!(!dirs.is_empty(), "no bundled songs under {}", dir.display());
    dirs.into_iter()
        .map(|d| {
            let id = d.file_name().unwrap().to_string_lossy().to_string();
            let names: Vec<String> = std::fs::read_dir(&d)
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            let (chart, _) = ddi_library::pack::pick_chart(names.iter().map(String::as_str))
                .unwrap_or_else(|| panic!("{id}: no simfile"));
            let ext = chart.rsplit('.').next().unwrap();
            let text = std::fs::read_to_string(d.join(chart)).unwrap();
            let song = ddi_library::scan::parse_simfile(&text, ext).unwrap();
            (id, song)
        })
        .collect()
}

#[test]
fn the_compiled_in_list_is_the_one_the_bundled_songs_give() {
    let songs = bundled_songs();
    let fresh = bundled_charts::write(songs.iter().map(|(id, s)| (id.as_str(), s))).unwrap();
    if fresh != bundled_charts::TSV {
        let now: Vec<&str> = fresh.lines().collect();
        let then: Vec<&str> = bundled_charts::TSV.lines().collect();
        let differ: Vec<String> = now
            .iter()
            .filter(|l| !then.contains(l))
            .map(|l| format!("  now:      {l}"))
            .chain(
                then.iter()
                    .filter(|l| !now.contains(l))
                    .map(|l| format!("  compiled: {l}")),
            )
            .take(12)
            .collect();
        panic!(
            "{PATH} is not what the bundled songs give:\n{}\nwrite it again: {REGENERATE}",
            differ.join("\n")
        );
    }
    // What is on disk is what is compiled in (a build since the last
    // write would compile it).
    assert_eq!(
        std::fs::read_to_string(root().join(PATH)).unwrap(),
        bundled_charts::TSV,
        "rebuild after writing {PATH}"
    );
}

#[test]
fn every_bundled_chart_is_listed_once_with_its_labels() {
    let songs = bundled_songs();
    let mut listed = 0;
    for (id, song) in &songs {
        for (index, chart) in song.charts.iter().enumerate() {
            if !song.has_layout(chart) {
                continue;
            }
            listed += 1;
            let digest = song.chart_digest(index);
            let found = bundled_charts::find(id, digest)
                .unwrap_or_else(|| panic!("{id} chart {index} ({digest}) is not listed"));
            assert_eq!(
                found,
                &BundledChart {
                    song: found.song,
                    index,
                    digest,
                    layout: found.layout,
                    difficulty: chart.difficulty,
                    meter: chart.meter,
                    derivation: chart.derivation.clone(),
                },
                "{id} chart {index}"
            );
            assert_eq!(
                (found.song, found.layout),
                (id.as_str(), chart.layout.as_str())
            );
            assert!(bundled_charts::is_original(id, digest));
        }
    }
    assert_eq!(bundled_charts::charts().len(), listed);
    // A digest names one chart of a song, so its labels are never in doubt.
    for (i, a) in bundled_charts::charts().iter().enumerate() {
        for b in &bundled_charts::charts()[i + 1..] {
            assert!(
                (a.song, a.index) != (b.song, b.index),
                "{} chart {} listed twice",
                a.song,
                a.index
            );
            assert!(
                a.song != b.song || a.digest != b.digest,
                "{} charts {} and {} share a digest",
                a.song,
                a.index,
                b.index
            );
        }
    }
}

#[test]
fn the_list_is_sorted_and_written_the_same_twice() {
    let charts = bundled_charts::charts();
    assert!(
        charts
            .windows(2)
            .all(|w| (w[0].song, w[0].index) < (w[1].song, w[1].index))
    );
    let songs = bundled_songs();
    let once = bundled_charts::write(songs.iter().map(|(id, s)| (id.as_str(), s))).unwrap();
    // The songs handed in another order write the same list.
    let twice = bundled_charts::write(songs.iter().rev().map(|(id, s)| (id.as_str(), s))).unwrap();
    assert_eq!(once, twice);
}

/// A bundled song with an original chart of plain notes, and that chart's
/// index.
fn a_bundled_chart() -> (String, Song, usize) {
    let (id, song) = bundled_songs().into_iter().next().unwrap();
    let index = song
        .charts
        .iter()
        .position(|c| {
            c.derivation.is_none()
                && song.has_layout(c)
                && c.notes.iter().any(|n| n.kind == NoteKind::Tap)
        })
        .expect("a bundled chart with taps");
    (id, song, index)
}

#[test]
fn a_chart_edited_by_one_note_is_not_original() {
    let (id, song, index) = a_bundled_chart();
    assert!(bundled_charts::is_original(&id, song.chart_digest(index)));

    // One tap moved to the next lane.
    let mut moved = song.clone();
    let lanes = song.layout_of(&song.charts[index]).unwrap().lanes.len() as u8;
    let chart = &mut moved.charts[index];
    let tap = chart
        .notes
        .iter()
        .position(|n| n.kind == NoteKind::Tap)
        .unwrap();
    chart.notes[tap].lane = (chart.notes[tap].lane + 1) % lanes;
    assert!(!bundled_charts::is_original(&id, moved.chart_digest(index)));

    // One tap a tick later.
    let mut later = song.clone();
    later.charts[index].notes[tap].tick.0 += 1;
    assert!(!bundled_charts::is_original(&id, later.chart_digest(index)));

    // One tap left out.
    let mut fewer = song.clone();
    fewer.charts[index].notes.remove(tap);
    assert!(!bundled_charts::is_original(&id, fewer.chart_digest(index)));
}

#[test]
fn a_chart_relabeled_in_its_file_keeps_the_listed_labels() {
    // The digest leaves the difficulty and meter out: a file that only
    // relabels a chart still plays the shipped chart, whose labels are
    // the list's, not the file's.
    let (id, song, index) = a_bundled_chart();
    let mut relabeled = song.clone();
    relabeled.charts[index].meter += 5;
    relabeled.charts[index].difficulty = Difficulty::Edit;
    let found = bundled_charts::find(&id, relabeled.chart_digest(index)).unwrap();
    assert_eq!(found.index, index);
    assert_eq!(found.meter, song.charts[index].meter);
    assert_eq!(found.difficulty, song.charts[index].difficulty);
}

#[test]
fn a_bundled_chart_under_another_song_id_is_not_original() {
    let songs = bundled_songs();
    let (id, song, index) = a_bundled_chart();
    let digest = song.chart_digest(index);
    for other in ["renamed", "", &format!("{id}-copy"), &id.to_uppercase()] {
        assert!(!bundled_charts::is_original(other, digest), "{other:?}");
    }
    for (other, _) in songs.iter().filter(|(o, _)| *o != id) {
        assert!(!bundled_charts::is_original(other, digest), "{other}");
    }
}

#[test]
fn an_imported_song_is_not_original() {
    let text = "#TITLE:Imported;\n#OFFSET:0;\n#BPMS:0=120;\n\
        #NOTES:\n dance-single:\n:\n Hard:\n 9:\n 0,0,0,0,0:\n\
        1000\n0100\n0010\n0001\n,\n1001\n0110\n0000\n0000\n;\n";
    let song = ddi_library::scan::parse_simfile(text, "sm").unwrap();
    assert!(!song.charts.is_empty());
    let mut ids: Vec<String> = bundled_songs().into_iter().map(|(id, _)| id).collect();
    ids.push("imported".into());
    for index in 0..song.charts.len() {
        let digest = song.chart_digest(index);
        for id in &ids {
            assert!(!bundled_charts::is_original(id, digest), "{id} {index}");
        }
        assert!(
            bundled_charts::charts().iter().all(|c| c.digest != digest),
            "chart {index}"
        );
    }
}
