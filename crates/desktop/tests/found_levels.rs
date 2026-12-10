//! How far a found song may go, kept on its play and never raised when it
//! is fetched again (`docs/plans/source-plugins.md`, "How far a song may
//! go" and "Review fixes"): over a scratch home, the example plugin
//! installed without song details (`metadata`), so that it cannot say
//! what an item is now, switched on as a real process, headless, on a
//! fake clock.
//!
//! - Run 1: a song whose item says it may go to rooms but not be kept
//!   (`song-23`) and one played here only (`song-24`), played without
//!   importing them: each play keeps its level.
//! - Between the runs, song 24's play is made one kept before plays kept
//!   a level (the field taken out of its files).
//! - Run 2 (the store emptied): each fetched again from "Played before",
//!   its source asked nothing (it cannot say): song 23 at the level its
//!   play kept, song 24 at the narrowest (`play`), never at the plugin's
//!   own (`keep`), so neither can be imported nor song 24 added to a
//!   room; and a copy of the same item landing again at a wider level
//!   does not widen the stored one.
//!
//! The plugin's process is this test's own executable, linked under the
//! plugin's name (`main`), so no harness.

mod common;

use common::find::{Run, Wait};
use common::sources::{install, scratch};
use common::ui::top;
use ddi_desktop::sources::Reach;
use ddi_ui::state::history::OriginReach;

/// The plugin: the example without song details.
const PLAIN: &str = "plain-without-details";

fn main() {
    let me = std::env::current_exe().expect("this executable");
    match me.file_stem().and_then(|s| s.to_str()) {
        Some(PLAIN) => ddi_source_sdk::main(
            ddi_source_test_plugins::example::ExampleWithoutDetails(PLAIN),
        ),
        _ => {
            // On a thread of its own, as the harness runs a test.
            common::as_a_test("found_levels", a_found_songs_level_is_kept_and_never_raised);
            println!("found_levels: ok");
        }
    }
}

/// `v`'s objects naming item `item` without their `reach`.
fn strip_reach(v: &mut serde_json::Value, item: &str) -> bool {
    let mut changed = false;
    match v {
        serde_json::Value::Object(map) => {
            if map.get("item").and_then(|i| i.as_str()) == Some(item) {
                changed |= map.remove("reach").is_some();
            }
            for (_, child) in map.iter_mut() {
                changed |= strip_reach(child, item);
            }
        }
        serde_json::Value::Array(list) => {
            for child in list {
                changed |= strip_reach(child, item);
            }
        }
        _ => {}
    }
    changed
}

fn a_found_songs_level_is_kept_and_never_raised() {
    common::indexes();
    let dir = scratch("found-levels");
    // SAFETY: set before any other thread of this run reads the
    // environment (`main` waits on this one).
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    ddi_desktop::audio::set_headless(true);
    let plugins = ddi_desktop::sources::plugins_dir().unwrap();
    // Its manifest without song details.
    install(
        &plugins,
        PLAIN,
        "[\"input\", \"search\", \"filters\", \"browse\", \"fetch\"]",
        "[\"url\"]",
        "",
    );
    let switches = ddi_desktop::sources::switches_path().unwrap();
    std::fs::create_dir_all(switches.parent().unwrap()).unwrap();
    ddi_source_host::switches::Switches::set(&switches, PLAIN, true).unwrap();
    let library = dir.join("library");
    std::fs::create_dir_all(&library).unwrap();

    // Run 1: song 23 (rooms, not kept) and song 24 (played here only).
    let mut r = Run::start(&library, Wait::Seconds(60));
    r.open_find();
    r.until("the plugin's", |r| r.shows("24 results."));
    for (n, title) in [(23, "Generated Song 23"), (24, "Generated Song 24")] {
        r.search(&n.to_string());
        r.until(title, |r| r.shows("One result") && r.shows(title));
        r.press("button:play:#0");
        r.until("listed", |r| top(&r.h.ui) == "select");
        r.play_listed();
        r.back_to_find();
    }
    let kept = r.kept();
    assert_eq!(kept.len(), 2, "both kept");
    let level = |title: &str| {
        kept.iter()
            .find(|(_, s)| s.origin.as_ref().is_some_and(|o| o.title == title))
            .and_then(|(_, s)| s.origin.as_ref().unwrap().reach)
    };
    assert_eq!(level("Generated Song 23"), Some(OriginReach::Rooms));
    assert_eq!(level("Generated Song 24"), Some(OriginReach::Play));
    r.end();

    // Song 24's play as one kept before plays kept a level.
    let plays_dir = ddi_desktop::history::plays_dir().unwrap();
    let mut stripped = 0;
    for e in std::fs::read_dir(&plays_dir).unwrap().flatten() {
        let path = e.path();
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            continue;
        };
        if strip_reach(&mut v, "song-24") {
            std::fs::write(&path, serde_json::to_vec(&v).unwrap()).unwrap();
            stripped += 1;
        }
    }
    assert!(stripped > 0, "song 24's play had its level");

    // Run 2: fetched again from Played before, the plugin asked nothing.
    let mut r = Run::start(&library, Wait::Seconds(60));
    r.open_find();
    r.until("played before", |r| {
        r.shows("Played before")
            && r.shows("Last played")
            && r.shows("24 results.")
            && !r.shows("Searching…")
    });
    // Worked out from the history once while it and the source stay as
    // they are, however often the page is drawn again (a search's
    // results, each step of a fetch).
    let reads = ddi_desktop::sources::find::played_reads();
    let sources = ddi_desktop::sources::find::source_reads();
    r.search("song 1");
    r.until("searched", |r| r.shows("11 results."));
    assert_eq!(
        ddi_desktop::sources::find::played_reads(),
        reads,
        "the songs played before worked out again"
    );
    assert_eq!(
        ddi_desktop::sources::find::source_reads(),
        sources,
        "the sources played from worked out again"
    );
    // Newest first: song 24, then song 23.
    r.press("button:played:#0");
    r.until("song 24 again", |r| top(&r.h.ui) == "select");
    assert_eq!(
        r.level_of("Generated Song 24"),
        Some(Reach::Play),
        "a play kept without a level: the narrowest, never the plugin's own"
    );
    r.back_to_find();
    r.press("button:played:#1");
    r.until("song 23 again", |r| top(&r.h.ui) == "select");
    assert_eq!(
        r.level_of("Generated Song 23"),
        Some(Reach::Rooms),
        "the level its play kept"
    );
    r.back_to_find();
    // Neither may be imported; song 23 alone may go to rooms.
    let for_rooms: Vec<String> =
        ddi_desktop::sources::fetched::for_rooms(&std::collections::HashSet::new())
            .into_iter()
            .map(|s| s.entry.title)
            .collect();
    assert_eq!(for_rooms, ["Generated Song 23"]);
    // The same item landing again at a wider level: the stored copy's
    // level is not widened.
    {
        let store = ddi_desktop::sources::fetched::store().unwrap();
        let mut st = store.lock().unwrap();
        let (song, _) = st
            .every_song()
            .into_iter()
            .find(|(s, _)| s.entry.title == "Generated Song 24")
            .unwrap();
        let mut origin = st.origin(song.key).unwrap().clone();
        origin.reach = Reach::Keep;
        st.insert(
            song.key,
            origin,
            ddi_source_host::store::Assembled {
                files: Default::default(),
                memory: 0,
                disk: 0,
                owned: vec![],
            },
            vec![song.clone()],
        );
        assert_eq!(st.origin(song.key).unwrap().reach, Reach::Play);
    }
    r.end();
}
