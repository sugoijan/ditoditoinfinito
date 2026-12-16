//! Songs a plugin keeps in a store of its own (plan `source-plugins`, the
//! `managed` delivery, round DN2): the keeping test plugin
//! (`ddi_source_test_plugins::keeper`, every song generated, no network)
//! installed in a scratch home's plugins folder and switched on, run as a
//! real process. At the start the game asks for its store and lists its
//! two songs with the plugin's own ids, in its pack, read from the folder
//! the game gave it; an item kept there is listed once its store's
//! snapshot is; switched off, its songs leave the list and its files stay;
//! switched on again, they are back with the same ids, so the player's
//! hidden songs (and bests, offsets, kept by id) follow them.
//!
//! The plugin's process is this test's own executable, hard linked (or
//! copied) under the plugin's name: run so named, it is that plugin
//! (`main`). Hence no test harness: `main` runs the test itself.

mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use ddi_desktop::songs::Songs;
use ddi_source_host::Request;

use common::sources::{install, scratch};

fn main() {
    let me = std::env::current_exe().expect("this executable");
    match me.file_stem().and_then(|s| s.to_str()) {
        Some("keeper") => ddi_source_sdk::main(ddi_source_test_plugins::keeper::keeper()),
        _ => {
            common::as_a_test(
                "kept_songs",
                a_plugins_kept_songs_are_listed_and_follow_its_switch,
            );
            println!("kept_songs: ok");
        }
    }
}

/// The library's songs' ids from the plugin, sorted.
fn kept_ids(songs: &Songs) -> Vec<String> {
    let library = songs.library.borrow();
    let mut ids: Vec<String> = library
        .as_ref()
        .map(|l| {
            l.songs
                .iter()
                .filter(|s| s.pack == ddi_source_test_plugins::keeper::PACK)
                .map(|s| s.entry.id.clone())
                .collect()
        })
        .unwrap_or_default();
    ids.sort();
    ids
}

/// The kept songs looked at until their ids are `want` (the plugin's
/// process and the store's read run on threads of their own).
fn until_kept(songs: &Songs, want: &[&str]) {
    let started = Instant::now();
    loop {
        songs.poll_kept();
        if kept_ids(songs) == want {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "never {want:?}: {:?}",
            kept_ids(songs)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn a_plugins_kept_songs_are_listed_and_follow_its_switch() {
    common::indexes();
    let dir = scratch("kept-songs");
    // SAFETY: set before any other thread of this run reads the
    // environment (`main` waits on this one).
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    ddi_desktop::audio::set_headless(true);
    let plugins = ddi_desktop::sources::plugins_dir().unwrap();
    install(
        &plugins,
        "keeper",
        r#"["search", "fetch", "managed"]"#,
        "[]",
        "",
    );
    let switches = ddi_desktop::sources::switches_path().unwrap();
    std::fs::create_dir_all(switches.parent().unwrap()).unwrap();
    ddi_source_host::switches::Switches::set(&switches, "keeper", true).unwrap();
    let library = dir.join("library");
    std::fs::create_dir_all(&library).unwrap();
    let songs = Songs::new(vec![library]).with_sources();
    songs.skip_offer();
    songs.start(Arc::new(|| {}));
    if let Some(l) = songs.library.borrow_mut().as_mut() {
        l.wait();
    }

    // At the start (the window's reveal asks with the importer's
    // catalog): its two songs, with its ids, from its store's folder.
    assert_eq!(kept_ids(&songs), Vec::<String>::new());
    songs.start_importer();
    until_kept(&songs, &["k-1", "k-2"]);
    let store = dir.join("home").canonicalize().unwrap();
    let song = ddi_desktop::library::song("k-1").expect("found by its id");
    assert!(
        song.root.starts_with(&store) && song.root.ends_with("plugin-songs/keeper/songs/k-1"),
        "{:?}",
        song.root
    );
    assert_eq!(song.entry.title, "Generated Song 41");
    assert!(song.entry.charts.iter().all(|c| c.digest.is_some()));
    let files = ddi_desktop::play::load::Files::of("k-1")
        .expect("its files")
        .0;
    assert!(files.read(&song.entry.chart).is_ok());

    // Hidden by its id, as any song.
    songs.hidden.borrow_mut().songs.push("k-2".into());
    let listed =
        |songs: &Songs| songs.listed(|l| l.iter().map(|s| s.entry.id.clone()).collect::<Vec<_>>());
    assert!(listed(&songs).contains(&"k-1".to_string()));
    assert!(!listed(&songs).contains(&"k-2".to_string()));

    // An item kept in its store (as Find songs' fetch asks): listed once
    // its store's snapshot is.
    let op = songs.sources.borrow_mut().as_mut().unwrap().host.request(
        "keeper",
        Request::Fetch {
            item: "keep-3".into(),
            revision: None,
            size: None,
            reach: None,
        },
    );
    assert!(op > 0);
    until_kept(&songs, &["k-1", "k-2", "k-3"]);

    // Switched off: out of the list, its files where they were.
    ddi_desktop::sources::plugins::switch_plugin(Some(&songs), &[], "keeper", false).unwrap();
    until_kept(&songs, &[]);
    assert!(ddi_desktop::library::song("k-1").is_none());
    assert!(song.root.join("song.ssc").is_file());

    // On again: back, the same ids, k-2 still hidden.
    ddi_desktop::sources::plugins::switch_plugin(Some(&songs), &[], "keeper", true).unwrap();
    until_kept(&songs, &["k-1", "k-2", "k-3"]);
    assert!(!listed(&songs).contains(&"k-2".to_string()));
    if let Some(s) = songs.sources.borrow_mut().as_mut() {
        s.host.shutdown();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
