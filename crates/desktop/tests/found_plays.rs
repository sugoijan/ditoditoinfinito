//! Plays of found songs kept, and found again (`docs/plans/source-plugins.md`,
//! "Plays of found songs"): over a scratch home, with "This computer" on
//! (a folder of generated songs) and the example plugin installed and
//! switched on as a real process, headless, on a fake clock (nothing pressed: plays that count).
//!
//! - A song found on this computer and one of the plugin's played without
//!   importing them: each kept by its found song's id, with where it came
//!   from.
//! - The run ended and another started (the store of fetched songs
//!   emptied): both listed under "Played before" on Find songs, from the
//!   plays alone; Play fetches each again, by the same id, its plays (P)
//!   and its best there, its replay watched.
//! - The plugin switched off: its row stays, with its line, no button.
//! - Judged by an older judge with the chart absent: kept as played,
//!   passed over quietly; once its song is fetched again, judged again.
//! - Imported afterwards (in place): the play the library song's chart's,
//!   counted once; a play of the library song beside it.
//! - A new revision whose chart is unchanged carries its plays; one whose
//!   notes changed starts its chart with none, the old plays kept.
//!
//! The pictures (`plays-*.png`) where `DDI_OFFSCREEN_PPM` names a folder
//! and a GPU is there. The plugin's process is this test's own
//! executable, linked under the plugin's name (`main`), so no harness.

mod common;

use common::find::{Run, Wait};
use common::sources::{EVERY_CAPABILITY, install, scratch, silence};
use common::ui::top;
use ddi_ui::state::history::JUDGE_VERSION;

fn main() {
    let me = std::env::current_exe().expect("this executable");
    match me.file_stem().and_then(|s| s.to_str()) {
        Some("example") => ddi_source_sdk::main(ddi_source_test_plugins::example::Example),
        _ => {
            // On a thread of its own, as the harness runs a test, with
            // half the window's thread's stack on Windows (round FU).
            common::as_a_test_on(
                "found_plays",
                common::PLAY_TEST_STACK,
                found_songs_plays_are_kept_and_found_again,
            );
            println!("found_plays: ok");
        }
    }
}

/// A simfile: `title`, a Single chart at `meter` of `rows` (four a beat).
fn simfile(title: &str, meter: u32, rows: &str) -> String {
    format!(
        "#VERSION:0.83;\n#TITLE:{title};\n#ARTIST:Generated;\n#MUSIC:song.wav;\n#OFFSET:0;\n#BPMS:0=120;\n#NOTEDATA:;\n#STEPSTYPE:dance-single;\n#DIFFICULTY:Hard;\n#METER:{meter};\n#NOTES:\n{rows};\n"
    )
}

/// Notes of its own (the example plugin's songs have others: a chart of
/// the same content would share its plays).
const ROWS: &str = "1001\n0110\n1001\n0110\n";
const OTHER_ROWS: &str = "1001\n0110\n1001\n0110\n,\n1100\n0000\n0011\n0000\n";

fn found_songs_plays_are_kept_and_found_again() {
    common::indexes();
    let dir = scratch("found-plays");
    // SAFETY: set before any other thread of this run reads the
    // environment (`main` waits on this one).
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    ddi_desktop::audio::set_headless(true);
    let plugins = ddi_desktop::sources::plugins_dir().unwrap();
    install(&plugins, "example", EVERY_CAPABILITY, "[\"url\"]", "");
    let switches = ddi_desktop::sources::switches_path().unwrap();
    std::fs::create_dir_all(switches.parent().unwrap()).unwrap();
    ddi_source_host::switches::Switches::set(&switches, "example", true).unwrap();
    let found = dir.join("found");
    let local = found.join("Pack A/Local One");
    std::fs::create_dir_all(&local).unwrap();
    std::fs::write(local.join("song.ssc"), simfile("Local One", 4, ROWS)).unwrap();
    std::fs::write(local.join("song.wav"), silence()).unwrap();
    let library = dir.join("library");
    std::fs::create_dir_all(&library).unwrap();
    ddi_desktop::sources::save_switch(true);
    let mut setting = ddi_desktop::sources::Setting::load();
    setting.folders = vec![found.clone()];
    setting.save();

    // Run 1: a song of this computer's and one of the plugin's played
    // without importing them, each kept by its found id with its origin.
    let mut r = Run::start(&library, Wait::Seconds(60));
    r.open_find();
    r.until("found", |r| r.shows("Local One"));
    r.press("button:play:#0");
    r.until("listed", |r| top(&r.h.ui) == "select");
    let local_id = r.play_listed();
    assert!(local_id.starts_with("src:"), "{local_id}");
    r.back_to_find();
    r.until("played before", |r| {
        r.shows("Played before") && r.shows("Last played")
    });
    r.shot("plays-run-1.png");
    r.press("button:source:example");
    r.until("the plugin's", |r| r.shows("24 results."));
    r.search("song 3");
    r.until("song 3", |r| {
        r.shows("One result") && r.shows("Generated Song 3")
    });
    r.press("button:play:#0");
    r.until("song 3 listed", |r| top(&r.h.ui) == "select");
    let example_id = r.play_listed();
    let kept = r.kept();
    assert_eq!(kept.len(), 2, "both kept");
    assert_eq!(kept[0].1.chart.song, local_id);
    assert_eq!(kept[1].1.chart.song, example_id);
    let o = kept[1].1.origin.clone().expect("its origin");
    assert_eq!(
        (
            o.source.as_str(),
            o.item.as_str(),
            o.revision.as_deref(),
            o.song
        ),
        ("example", "song-3", Some("r1"), 0)
    );
    assert_eq!(o.title, "Generated Song 3");
    let local_origin = kept[0].1.origin.clone().expect("its origin");
    assert_eq!(local_origin.source, "this-computer");
    let local_digest = kept[0].1.chart.digest;
    r.end();

    // Run 2: the store emptied; both listed under Played before from the
    // plays alone, fetched again by the same ids.
    let mut r = Run::start(&library, Wait::Seconds(60));
    assert!(
        ddi_desktop::sources::fetched::store()
            .unwrap()
            .lock()
            .unwrap()
            .every_song()
            .is_empty(),
        "nothing fetched yet"
    );
    // Its replay asked for while its song is not loaded: refused as a
    // removed song's, nothing more.
    let plays = r.songs.plays.clone().unwrap();
    let asked = ddi_desktop::play::replays::request(&plays, &kept[0].0, false);
    assert_eq!(
        asked.refused,
        Some(ddi_ui::state::history::Refusal::MissingSong)
    );
    r.open_find();
    r.until("played before", |r| {
        r.shows("Played before") && r.shows("Local One")
    });
    r.shot("plays-played-before.png");
    r.press("button:played:#0");
    r.until("found again", |r| top(&r.h.ui) == "select");
    r.h.run(0.6);
    assert_eq!(
        r.fetched("Local One"),
        [local_id.as_str()],
        "the same id as before"
    );
    assert!(r.shows("FOUND SONGS"));
    r.shot("plays-found-again.png");
    let asked = ddi_desktop::play::replays::request(&plays, &kept[0].0, false);
    assert!(
        asked.refused.is_none() && asked.song == local_id,
        "loaded: its replay"
    );
    // Its item held for the replay, as for a play: nothing drops it from
    // the store under it.
    assert!(
        asked.held.as_ref().is_some_and(|h| h.key()
            == ddi_desktop::sources::fetched::song(&local_id)
                .and_then(|s| s.fetched)
                .unwrap()),
        "{:?}",
        asked.held
    );
    // Its best and its plays, by its chart.
    {
        let plays = r.songs.plays.as_ref().unwrap();
        let best = plays
            .history()
            .bests_of_charts(&[local_digest])
            .into_values()
            .next()
            .expect("its best");
        assert_eq!(best.plays, 1);
    }
    r.h.key("KeyP", "p");
    r.h.run(0.5);
    assert_eq!(top(&r.h.ui), "plays", "{:?}", r.h.ui.layers());
    r.shot("plays-plays-list.png");
    // Its replay watched: the play's results, not kept again.
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(
        r.songs
            .play
            .borrow()
            .as_ref()
            .is_some_and(|p| p.replay.is_some() && p.refused.is_none()),
        "a replay asked for"
    );
    // What the replay says, as records (round QL).
    let said = common::said::Said::new();
    r.play_to_results();
    let play_id = &kept[0].0;
    assert_eq!(
        said.field("the replay matches its play", "play"),
        [play_id.as_str()],
        "{:#?}",
        said.lines()
    );
    assert_eq!(r.kept().len(), 2, "a replay is not kept");
    r.back_to_find();
    r.press("button:source:example");
    r.until("the plugin's played before", |r| {
        r.shows("Played before") && r.shows("Generated Song 3") && r.shows("24 results.")
    });
    r.press("button:played:#0");
    r.until("song 3 again", |r| top(&r.h.ui) == "select");
    assert_eq!(
        r.fetched("Generated Song 3"),
        [example_id.as_str()],
        "the same id as before"
    );
    r.back_to_find();
    r.end();

    // Both judged by an older judge now (as after an update of the game).
    let plays_dir = ddi_desktop::history::plays_dir().unwrap();
    let mut staled = 0;
    for e in std::fs::read_dir(&plays_dir).unwrap().flatten() {
        let path = e.path();
        if !path.to_string_lossy().ends_with(".summary.json") {
            continue;
        }
        let mut v: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        v["worked"]["judge_version"] = serde_json::json!(JUDGE_VERSION - 1);
        std::fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
        staled += 1;
    }
    assert_eq!(staled, 2);

    // Run 3: the plugin switched off: its row stays, with its line.
    ddi_source_host::switches::Switches::set(&switches, "example", false).unwrap();
    let mut r = Run::start(&library, Wait::Seconds(60));
    r.open_find();
    r.until("its source off", |r| {
        r.shows("Played before from Test example") && r.shows("Its source is not on")
    });
    assert!(r.shows("Generated Song 3"));
    r.shot("plays-source-off.png");
    // The charts absent: kept as played, stale, passed over quietly (a
    // background pass and more).
    let started = std::time::Instant::now();
    r.until("a pass over them", |_| {
        started.elapsed().as_secs_f64() > 4.0
    });
    let stale = |r: &Run, song: &str| {
        r.kept()
            .into_iter()
            .find(|(_, s)| s.chart.song == song)
            .map(|(_, s)| {
                assert!(s.worked.is_some(), "what it came to as played kept");
                s.is_stale()
            })
            .expect("still kept")
    };
    assert!(stale(&r, &local_id) && stale(&r, &example_id));
    // This computer's fetched again: its play judged again.
    r.press("button:played:#0");
    r.until("found again", |r| top(&r.h.ui) == "select");
    r.until("judged again", |r| !stale(r, &local_id));
    assert!(stale(&r, &example_id), "its source still off");
    r.back_to_find();

    // Imported (in place): the play is the library song's chart's, once.
    r.search("local");
    r.until("local", |r| r.shows("One result") && r.shows("Local One"));
    r.press("button:import:#0");
    r.until("imported", |r| {
        r.shows("Added “Pack A” to your song folders.")
    });
    r.until("in the library", |r| r.shows("In your library"));
    r.shot("plays-imported.png");
    let library_id = r
        .songs
        .library
        .borrow()
        .as_ref()
        .unwrap()
        .songs
        .iter()
        .find(|s| s.entry.title == "Local One")
        .map(|s| s.entry.id.clone())
        .expect("in the library");
    let best_plays = |r: &Run, digest| {
        r.songs
            .plays
            .as_ref()
            .unwrap()
            .history()
            .bests_of_charts(&[digest])
            .into_values()
            .map(|b| b.plays)
            .sum::<u32>()
    };
    assert_eq!(best_plays(&r, local_digest), 1, "counted once");
    // Played again: kept as the library's song, beside it.
    r.press("button:play:#0");
    r.until("listed", |r| top(&r.h.ui) == "select");
    r.play_listed();
    let kept = r.kept();
    assert_eq!(kept.len(), 3);
    assert_eq!(kept[2].1.chart.song, library_id);
    assert_eq!(best_plays(&r, local_digest), 2);
    r.back_to_find();

    // A new revision, its chart unchanged (the title longer): fetched
    // again as its current revision, said so; its chart's plays there.
    std::fs::write(
        local.join("song.ssc"),
        simfile("Local One (Longer Title)", 4, ROWS),
    )
    .unwrap();
    r.h.key("Escape", "Escape");
    r.h.run(0.5);
    r.open_find();
    r.until("played before", |r| {
        r.shows("Played before") && r.shows("Local One")
    });
    r.press("button:played:#0");
    r.until("found, changed", |r| top(&r.h.ui) == "select");
    let renewed = r
        .fetched("Local One (Longer Title)")
        .pop()
        .expect("fetched");
    assert_ne!(renewed, local_id, "another revision, another id");
    {
        let store = ddi_desktop::sources::fetched::store().unwrap();
        let mut st = store.lock().unwrap();
        let (song, _) = st.song(&renewed).unwrap();
        assert_eq!(
            song.entry.charts[0].digest,
            Some(local_digest),
            "the same chart"
        );
    }
    assert_eq!(best_plays(&r, local_digest), 2, "its plays carried over");
    r.back_to_find();
    assert!(r.shows("This song changed at its source since you last played it."));
    r.shot("plays-changed.png");
    // Another, its notes changed: its chart starts with no plays; the old
    // chart's are kept.
    std::fs::write(local.join("song.ssc"), simfile("Local One", 4, OTHER_ROWS)).unwrap();
    r.h.key("Escape", "Escape");
    r.h.run(0.5);
    r.open_find();
    r.until("played before", |r| {
        r.shows("Played before") && r.shows("Local One")
    });
    r.press("button:played:#0");
    r.until("found, its notes changed", |r| top(&r.h.ui) == "select");
    let changed = r
        .fetched("Local One")
        .into_iter()
        .find(|id| *id != local_id)
        .expect("fetched as another revision");
    let new_digest = {
        let store = ddi_desktop::sources::fetched::store().unwrap();
        let mut st = store.lock().unwrap();
        st.song(&changed).unwrap().0.entry.charts[0].digest.unwrap()
    };
    assert_ne!(new_digest, local_digest);
    assert_eq!(best_plays(&r, new_digest), 0, "no plays of the new chart");
    assert_eq!(best_plays(&r, local_digest), 2, "the old chart's kept");
    assert_eq!(r.kept().len(), 3, "nothing removed");
    r.back_to_find();
    r.end();
}
