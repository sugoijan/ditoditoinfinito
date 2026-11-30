//! Dancing☆Onigiri works and FFR levels found by "This computer"
//! (`docs/plans/source-plugins.md`, "This computer reads what the library
//! reads"), over a scratch home and a folder of a generated work and a
//! generated level, headless, on a fake clock (nothing pressed: plays that
//! count):
//!
//! - Both found on Find songs, played without importing them to their
//!   results, each play kept by its found song's id with where it came
//!   from.
//! - The run ended and another started (the store of fetched songs
//!   emptied): both listed under "Played before" from the plays alone,
//!   fetched again by the same ids.
//! - Imported in place: the work's folder and the level's added to the
//!   library's song folders, nothing copied; the library then lists them
//!   and the page says they are in it.
//!
//! Every wait is for a state (a screen, a text, a play's end), never for a
//! time. The pictures (`found-works-*.png`) where `DDI_OFFSCREEN_PPM`
//! names a folder and a GPU is there.

mod common;

use std::path::{Path, PathBuf};

use common::find::{Run, Wait};
use common::sources::{scratch, silence};
use common::ui::top;

/// A work in `pack`: its page in `danoni/`, its music in `music/` (where
/// danoniplus looks for it), one song of eight notes.
fn work_at(pack: &Path, title: &str) {
    std::fs::create_dir_all(pack.join("danoni")).unwrap();
    std::fs::create_dir_all(pack.join("music")).unwrap();
    std::fs::write(pack.join("music/work.wav"), silence()).unwrap();
    let left: Vec<String> = (230..470).step_by(60).map(|f| f.to_string()).collect();
    let down: Vec<String> = (260..500).step_by(60).map(|f| f.to_string()).collect();
    let html = format!(
        "<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>{title}</title></head><body>\n\
         <input type=\"hidden\" name=\"dos\" id=\"dos\" value='\n\
         |musicTitle={title},Generated,,,120|\n|difData=5,Easy,3.5|\n|musicUrl=work.wav|\n\
         |blankFrame=200|\n|left_data={}|\n|down_data={}|\n'>\n</body></html>\n",
        left.join(","),
        down.join(",")
    );
    std::fs::write(pack.join("danoni/work.html"), html).unwrap();
}

/// An FFR level of eight notes, its music the platform's MP3 fixture.
fn level() -> Vec<u8> {
    let mp3 = include_bytes!("../../platform/tests/fixtures/sine-441-bare.mp3").repeat(8);
    let notes: Vec<(f64, &str, &str)> = (0..8)
        .map(|i| (30.0 + 5.0 * i as f64, ["L", "D", "U", "R"][i % 4], "blue"))
        .collect();
    ddi_library::swf::write_level(&notes, &mp3, true)
}

#[test]
fn found_works_and_levels_play_keep_their_plays_and_import_in_place() {
    common::indexes();
    let dir = scratch("found-works");
    // SAFETY: set before any thread of this run reads the environment
    // (this file's one test).
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    ddi_desktop::audio::set_headless(true);
    let found = dir.join("found");
    work_at(&found.join("WorkPack"), "Work Test");
    std::fs::create_dir_all(found.join("FFR Levels")).unwrap();
    std::fs::write(found.join("FFR Levels/level_1.swf"), level()).unwrap();
    let library = dir.join("library");
    std::fs::create_dir_all(&library).unwrap();
    ddi_desktop::sources::save_switch(true);
    let mut setting = ddi_desktop::sources::Setting::load();
    setting.folders = vec![found.clone()];
    setting.save();

    // Run 1: both found, played without importing them, each kept by its
    // found id with its origin.
    let mut r = Run::start(&library, Wait::Frames(30_000));
    r.open_find();
    r.until("found", |r| r.shows("Work Test") && r.shows("level_1"));
    r.shot("found-works-found.png");
    let work_id = r.play_found("Work Test");
    assert!(work_id.starts_with("src:"), "{work_id}");
    let level_id = r.play_found("level_1");
    assert!(level_id.starts_with("src:"), "{level_id}");
    assert_ne!(work_id, level_id);
    let kept = r.kept();
    assert_eq!(kept.len(), 2, "both kept");
    assert_eq!(kept[0].1.chart.song, work_id);
    assert_eq!(kept[1].1.chart.song, level_id);
    for (_, s) in &kept {
        let o = s.origin.clone().expect("its origin");
        assert_eq!(o.source, "this-computer");
    }
    assert_eq!(kept[0].1.origin.as_ref().unwrap().title, "Work Test");
    assert_eq!(kept[1].1.origin.as_ref().unwrap().title, "level_1");
    r.end();

    // Run 2: the store emptied; both listed under Played before from the
    // plays alone, fetched again by the same ids.
    let mut r = Run::start(&library, Wait::Frames(30_000));
    r.open_find();
    r.search("");
    r.until("played before", |r| {
        r.shows("Played before") && r.shows("Work Test") && r.shows("level_1")
    });
    r.shot("found-works-played-before.png");
    for row in ["button:played:#0", "button:played:#1"] {
        r.press(row);
        r.until("found again", |r| top(&r.h.ui) == "select");
        r.back_to_find();
    }
    assert_eq!(r.fetched("Work Test"), [work_id.as_str()], "the same id");
    assert_eq!(r.fetched("level_1"), [level_id.as_str()], "the same id");

    // Imported in place: the work's folder, the level's; the library
    // lists them where they are.
    r.find_one("Work Test");
    assert!(r.shows("Work Test"));
    r.press("button:import:#0");
    r.until("the work added", |r| {
        r.shows("Added “WorkPack” to your song folders.")
    });
    r.until("the work in the library", |r| {
        r.in_library("Work Test").is_some() && r.shows("In your library")
    });
    let work = r.in_library("Work Test").unwrap();
    assert!(work.work.is_some(), "a work's song");
    assert_eq!(work.root, found.join("WorkPack"), "where it is");
    r.shot("found-works-imported.png");
    r.find_one("level_1");
    assert!(r.shows("level_1"));
    r.press("button:import:#0");
    r.until("the level added", |r| {
        r.shows("Added “FFR Levels” to your song folders.")
    });
    r.until("the level in the library", |r| {
        r.in_library("level_1").is_some() && r.shows("In your library")
    });
    let level = r.in_library("level_1").unwrap();
    assert!(ddi_library::ffr::is_level_chart(&level.entry.chart));
    assert_eq!(level.root, found.join("FFR Levels"), "where it is");
    // Nothing copied: the folder found holds what it held.
    let mut files: Vec<String> = Vec::new();
    for e in walk(&found) {
        files.push(e.strip_prefix(&found).unwrap().display().to_string());
    }
    files.sort();
    assert_eq!(files.len(), 3, "{files:?}");
    // The plays of the found songs count for the library's charts.
    let digest = kept[0].1.chart.digest;
    let plays = r
        .songs
        .plays
        .as_ref()
        .unwrap()
        .history()
        .bests_of_charts(&[digest])
        .into_values()
        .map(|b| b.plays)
        .sum::<u32>();
    assert_eq!(plays, 1, "the work's play, once");
    r.end();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every file under `dir`.
fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            if e.file_type().unwrap().is_dir() {
                stack.push(e.path());
            } else {
                out.push(e.path());
            }
        }
    }
    out
}
