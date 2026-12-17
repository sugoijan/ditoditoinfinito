//! A work's address imported at Find songs (round DN3), by a plugin with
//! the DanOni importer's id: the keeping test plugin reached by an address
//! alone (`ddi_source_test_plugins::keeper::ByAddress`, every song
//! generated, no network) installed in a scratch home's plugins folder as
//! `danoni` and switched on, run as a real process. The game gives it the
//! importer's own store (its data folder's `danoni/`), the built-in
//! importer giving it up while it is on; its songs are listed with its own
//! ids; Find songs offers an address field and Import in the search's
//! place, imports what the address opens, and says what changed (saved,
//! or there already, unchanged), or that it could not use what it was
//! given. What it imports comes back where the player had hidden it,
//! changed or not, as importing does; another song hidden stays hidden.
//! Switched off, the store goes back to the built-in importer once
//! the plugin's process is gone.
//!
//! The plugin's process is this test's own executable, hard linked (or
//! copied) under the plugin's name: run so named, it is that plugin
//! (`main`). Hence no test harness: `main` runs the test itself.

mod common;

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ddi_desktop::songs::Songs;
use ddi_ui::screens::DESIGN;
use ddi_ui::testing::Harness;
use ddi_ui::{PointerKind, TextMode};

use common::sources::{install, press, scratch, shows, until};
use common::ui::{page_has, top};

const ID: &str = "danoni";

fn main() {
    let me = std::env::current_exe().expect("this executable");
    match me.file_stem().and_then(|s| s.to_str()) {
        Some(ID) => ddi_source_sdk::main(ddi_source_test_plugins::keeper::ByAddress(ID)),
        _ => {
            common::as_a_test(
                "find_songs_address",
                a_works_address_is_imported_into_the_store_the_importer_kept,
            );
            println!("find_songs_address: ok");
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

fn until_kept(h: &mut Harness, songs: &Songs, want: &[&str]) {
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
        h.run(0.05);
    }
}

/// Whether the player hid song `id` (listed).
fn hidden(songs: &Songs, id: &str) -> bool {
    let library = songs.library.borrow();
    let song = library
        .as_ref()
        .and_then(|l| l.songs.iter().find(|s| s.entry.id == id))
        .expect("listed");
    songs.hidden.borrow().hides(song)
}

/// Until the note `text` shows and song `id` is no longer hidden.
fn until_shown(h: &mut Harness, songs: &Songs, text: &str, id: &str) {
    let started = Instant::now();
    loop {
        songs.poll_kept();
        if shows(h, text) && !hidden(songs, id) {
            return;
        }
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "never {text:?} with {id} shown"
        );
        std::thread::sleep(Duration::from_millis(20));
        h.run(0.05);
    }
}

/// `text` typed into the address field.
fn type_address(h: &mut Harness, text: &str) {
    h.tap(PointerKind::Mouse, "Field.address");
    for _ in 0..64 {
        h.key("Backspace", "Backspace");
    }
    h.send(ddi_ui::UiEvent::Text(ddi_ui::event::TextEvent::Commit(
        text.into(),
    )));
    h.run(0.1);
}

fn a_works_address_is_imported_into_the_store_the_importer_kept() {
    common::indexes();
    let dir = scratch("find-songs-address");
    // SAFETY: set before any other thread of this run reads the
    // environment (`main` waits on this one).
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    ddi_desktop::audio::set_headless(true);
    let plugins = ddi_desktop::sources::plugins_dir().unwrap();
    install(
        &plugins,
        ID,
        r#"["input", "fetch", "managed"]"#,
        r#"["url"]"#,
        "",
    );
    let switches = ddi_desktop::sources::switches_path().unwrap();
    std::fs::create_dir_all(switches.parent().unwrap()).unwrap();
    ddi_source_host::switches::Switches::set(&switches, ID, true).unwrap();
    let library = dir.join("library");
    std::fs::create_dir_all(&library).unwrap();
    let songs = Songs::new(vec![library]).with_sources();
    songs.skip_offer();
    songs.start(Arc::new(|| {}));
    if let Some(l) = songs.library.borrow_mut().as_mut() {
        l.wait();
    }
    let sound = Rc::new(RefCell::new(ddi_desktop::preview::Player::with(
        ddi_desktop::audio::Audio::silent(0.0),
        ddi_desktop::library::preview_song,
    )));
    let (ui, env, _) = ddi_desktop::shell::library_ui("select", common::ui::nfkd(), sound, &songs);
    env.reduced_motion.set(true);
    let mut h = Harness::with_gestures(DESIGN, DESIGN, 1.0, TextMode::Own, false);
    h.ui = ui;
    h.run(0.5);

    // At the start: the store the importer kept is the plugin's, its two
    // songs listed with its ids from there.
    songs.start_importer();
    assert_eq!(
        songs.store_given_up(),
        cfg!(all(
            feature = "danoni-importer",
            any(
                target_os = "macos",
                all(target_os = "linux", target_arch = "x86_64")
            )
        )),
        "the built-in importer, where the build has it, gave its store up"
    );
    until_kept(&mut h, &songs, &["k-1", "k-2"]);
    let home = dir.join("home").canonicalize().unwrap();
    let song = ddi_desktop::library::song("k-1").expect("found by its id");
    assert!(
        song.root.starts_with(&home) && song.root.ends_with("danoni/songs/k-1"),
        "the importer's own folder: {:?}",
        song.root
    );
    assert!(!home.join("data/plugin-songs").exists());

    // Find songs: an address field and Import, no search.
    h.tap(PointerKind::Mouse, "More");
    h.run(0.4);
    h.tap(PointerKind::Mouse, "Item.Link.Find");
    h.run(0.4);
    assert_eq!(top(&h.ui), "find-songs", "{:?}", h.ui.layers());
    until(&mut h, "the address field", |_| {
        page_has(&env, "field:address") && !page_has(&env, "field:query")
    });

    // A work's address: saved into the store, listed.
    type_address(&mut h, &ddi_source_test_plugins::keeper::address(3));
    press(&mut h, &env, "button:import-address");
    until(&mut h, "imported", |h| {
        shows(h, "Imported one song. It is in your library now.")
    });
    until_kept(&mut h, &songs, &["k-1", "k-2", "k-3"]);

    // The same again: there already, unchanged.
    press(&mut h, &env, "button:import-address");
    until(&mut h, "unchanged", |h| {
        shows(h, "This song is in your library already, unchanged.")
    });

    // Hidden by the player: what an import names comes back, changed
    // (written again) or as it was; another song hidden stays hidden.
    // (What the imports before named brought back first: hidden after.)
    let started = Instant::now();
    while songs.showing_kept() {
        assert!(started.elapsed() < Duration::from_secs(60), "never listed");
        songs.poll_kept();
        std::thread::sleep(Duration::from_millis(20));
        h.run(0.05);
    }
    for id in ["k-1", "k-2", "k-3"] {
        songs.hidden.borrow_mut().hide_song(id);
    }
    songs.hidden.borrow().save();
    type_address(&mut h, &ddi_source_test_plugins::keeper::address_again(1));
    press(&mut h, &env, "button:import-address");
    until_shown(
        &mut h,
        &songs,
        "Imported one song. It is in your library now.",
        "k-1",
    );
    assert!(hidden(&songs, "k-2") && hidden(&songs, "k-3"));
    type_address(&mut h, &ddi_source_test_plugins::keeper::address(3));
    press(&mut h, &env, "button:import-address");
    until_shown(
        &mut h,
        &songs,
        "This song is in your library already, unchanged.",
        "k-3",
    );
    assert!(hidden(&songs, "k-2"), "another song hidden stays hidden");
    assert!(!hidden(&songs, "k-1"));

    // Not an address it takes: said so, nothing imported.
    type_address(&mut h, "not a work's address");
    press(&mut h, &env, "button:import-address");
    until(&mut h, "refused", |h| {
        shows(h, "The source could not use what it was given.")
    });
    assert_eq!(kept_ids(&songs), ["k-1", "k-2", "k-3"]);

    // Switched off: its songs leave the list, and the store goes back to
    // the built-in importer once its process is gone.
    ddi_desktop::sources::plugins::switch_plugin(Some(&songs), &[], ID, false).unwrap();
    until_kept(&mut h, &songs, &[]);
    let started = Instant::now();
    while songs.store_given_up() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the store never came back"
        );
        songs.hand_over_store();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(song.root.join("song.ssc").is_file(), "its files stay");
    if let Some(s) = songs.sources.borrow_mut().as_mut() {
        s.host.shutdown();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
