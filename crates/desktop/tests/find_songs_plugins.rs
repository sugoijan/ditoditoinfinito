//! Find songs with plugins (`docs/plans/source-plugins.md`, stage 2): the
//! well-behaved example plugin (`ddi_source_test_plugins::example`, every
//! song generated, no network) installed in a scratch home's plugins
//! folder and switched on, run as a real process, searched from the
//! page, a song played from it to its results without importing it (its
//! play kept, with where it came from), one imported; how far each song may go (its items name each step for
//! themselves): Import on a song that may be kept, none on one that may
//! go to rooms but not be kept, nor on one played here only, each line
//! saying why, and such a song's import refused by the import itself;
//! and a plugin that exits at once switched on beside it: the
//! page says the source stopped working, and the game goes on with the
//! other.
//!
//! The plugins' processes are this test's own executable, hard linked
//! (or copied) under the plugins' names: run so named, it is that plugin
//! (`main`), so no other build is needed. Hence no test harness: `main`
//! runs the test itself.

mod common;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use ddi_desktop::play::host::Host;
use ddi_platform::history::MemoryPlayStore;
use ddi_ui::screens::DESIGN;
use ddi_ui::state::history::Plays;
use ddi_ui::testing::Harness;
use ddi_ui::{PointerKind, TextMode, Ui};

const SIZE: [u32; 2] = [1280, 720];

/// The plugin that exits at once, before any Hello.
const CRASHING: &str = "crashing";

/// What a result's line says where its source lets it be played alone,
/// or played and added to rooms but not imported.
const SAYS_PLAY_ONLY: &str =
    "Play only: its source does not allow importing it or adding it to rooms";
const SAYS_NOT_FOR_KEEPING: &str =
    "Not for importing: its source allows playing it and adding it to rooms only";

fn main() {
    let me = std::env::current_exe().expect("this executable");
    match me.file_stem().and_then(|s| s.to_str()) {
        Some("example") => ddi_source_sdk::main(ddi_source_test_plugins::example::Example),
        Some(CRASHING) => {
            eprintln!("crashing on purpose");
            std::process::exit(3);
        }
        _ => {
            the_example_plugin_from_find_songs_and_a_crashing_one_beside_it();
            println!("find_songs_plugins: ok");
        }
    }
}

fn top(ui: &Ui) -> String {
    ui.layers()
        .last()
        .map(|l| l.name.clone())
        .unwrap_or_default()
}

fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/scratch")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// This executable installed as plugin `id` in `plugins`, with its
/// manifest.
fn install(plugins: &Path, id: &str, capabilities: &str, inputs: &str) {
    let dir = plugins.join(id);
    let bin = dir.join("bin").join(ddi_source_host::installed::platform());
    std::fs::create_dir_all(&bin).unwrap();
    let exe = bin.join(format!("{id}{}", std::env::consts::EXE_SUFFIX));
    let me = std::env::current_exe().unwrap();
    if std::fs::hard_link(&me, &exe).is_err() {
        std::fs::copy(&me, &exe).unwrap();
    }
    std::fs::write(
        dir.join("plugin.toml"),
        format!(
            "id = \"{id}\"\nname = {{ en = \"Test {id}\" }}\npublisher = \"Tests\"\nversion = \"1.0.0\"\nprotocol = [1]\nexecutable = \"{id}\"\ncapabilities = {capabilities}\ninputs = {inputs}\n"
        ),
    )
    .unwrap();
}

/// The page's item `key` (`button:play:0`) tapped, once a tap would do
/// something to it (`common::ui::page_item`: not off while a search
/// runs).
fn press(h: &mut Harness, env: &ddi_ui::screens::Env, key: &str) {
    until(
        h,
        &format!("{key} on (at first {})", common::ui::page_items(env)),
        |_| common::ui::page_item(env, key).is_some(),
    );
    let i = common::ui::page_item(env, key).unwrap();
    h.tap(PointerKind::Mouse, &format!("Item{i}"));
    h.run(0.1);
}

fn until(h: &mut Harness, what: &str, done: impl Fn(&Harness) -> bool) {
    let started = std::time::Instant::now();
    while !done(h) {
        assert!(
            started.elapsed().as_secs() < 60,
            "never {what}: {:?} {:?}",
            h.ui.layers(),
            h.texts()
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run(0.05);
    }
}

fn shows(h: &Harness, text: &str) -> bool {
    h.texts().iter().any(|t| t.contains(text))
}

fn the_example_plugin_from_find_songs_and_a_crashing_one_beside_it() {
    common::indexes();
    let dir = scratch("find-songs-plugins");
    // SAFETY: set before any thread of this run reads the environment.
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    ddi_desktop::audio::set_headless(true);
    let plugins = ddi_desktop::sources::plugins_dir().unwrap();
    install(
        &plugins,
        "example",
        r#"["input", "search", "filters", "browse", "metadata", "fetch"]"#,
        r#"["url"]"#,
    );
    install(&plugins, CRASHING, r#"["search", "fetch"]"#, "[]");
    let switches = ddi_desktop::sources::switches_path().unwrap();
    std::fs::create_dir_all(switches.parent().unwrap()).unwrap();
    for id in ["example", CRASHING] {
        ddi_source_host::switches::Switches::set(&switches, id, true).unwrap();
    }
    let library = dir.join("library");
    std::fs::create_dir_all(&library).unwrap();
    // This computer off: the plugins alone.
    let songs = ddi_desktop::songs::Songs::new(vec![library]).with_sources();
    assert!(songs.finding(), "a plugin is switched on");
    songs.skip_offer();
    songs.start(Arc::new(|| {}));
    let wait = |songs: &ddi_desktop::songs::Songs| {
        if let Some(l) = songs.library.borrow_mut().as_mut() {
            l.wait();
        }
    };
    wait(&songs);
    songs.autoplay.set(true);
    let sound = Rc::new(RefCell::new(ddi_desktop::preview::Player::with(
        ddi_desktop::audio::Audio::silent(0.0),
        ddi_desktop::library::preview_song,
    )));
    let (ui, env, _) =
        ddi_desktop::shell::library_ui("select", common::ui::nfkd(), sound, &songs);
    env.reduced_motion.set(true);
    let mut h = Harness::with_gestures(DESIGN, DESIGN, 1.0, TextMode::Own, false);
    h.ui = ui;
    h.run(0.5);
    let mut pictures = common::gpu::Pictures::new();

    // Find songs: the sources in their ids' order, the one that crashes
    // first, asked at once: said plainly, and the game goes on.
    h.tap(PointerKind::Mouse, "More");
    h.run(0.4);
    h.tap(PointerKind::Mouse, "Item.Link.Find");
    h.run(0.4);
    assert_eq!(top(&h.ui), "find-songs", "{:?}", h.ui.layers());
    until(&mut h, "failed", |h| shows(h, "The source stopped working."));
    pictures.shot(&mut h.ui, SIZE, "find-songs-plugin-failed.png");

    // The example's 24 songs, listed as it answers.
    press(&mut h, &env, "button:source:example");
    until(&mut h, "searched", |h| shows(h, "24 results."));
    assert!(shows(&h, "Generated Song 1"), "{:?}", h.texts());
    assert!(shows(&h, "Test example"), "its own name: {:?}", h.texts());
    pictures.shot(&mut h.ui, SIZE, "find-songs-plugins.png");

    // Played from it, without importing: fetched over its pipe, its songs
    // listed alone, played to its results, kept by its found song's id
    // with where it came from.
    press(&mut h, &env, "button:play:#0");
    until(&mut h, "listed", |h| top(&h.ui) == "select");
    h.run(0.6);
    assert!(shows(&h, "Generated Song 1"), "{:?}", h.texts());
    h.key("Enter", "Enter");
    h.run(0.2);
    assert!(
        songs
            .play
            .borrow()
            .as_ref()
            .is_some_and(|r| r.song.starts_with("src:") && r.held.is_some())
    );
    let store_plays = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store_plays.clone());
    let mut host = Host::new(songs.play.clone(), Some(plays.clone()));
    let clock = common::rig::fake_clock(&mut host);
    let draws = common::rig::Draws::here(&mut host, SIZE);
    draws.wait_prompt(&mut host, &mut h.ui, &env);
    h.ui.update(0.5);
    common::ui::key(&mut h.ui, "Enter", "Enter");
    h.ui.update(0.05);
    draws.poll(&mut host, &mut h.ui, &env);
    assert!(host.playing());
    let mut n = 0;
    while host.playing() {
        let now = clock.fetch_add(1_000_000_000 / 60, Ordering::SeqCst) + 1_000_000_000 / 60;
        draws.frame(&mut host, &mut h.ui, &env, now);
        n += 1;
        assert!(n < 60 * 120, "the play never ended");
    }
    draws.wait_gpu();
    h.ui.update(0.05);
    assert_eq!(top(&h.ui), "results");
    assert_eq!(store_plays.len(), 1, "kept");
    {
        let history = plays.history();
        let (_, s) = history.last().expect("the play");
        assert!(s.chart.song.starts_with("src:"), "{}", s.chart.song);
        let o = s.origin.as_ref().expect("its origin");
        assert_eq!(
            (o.source.as_str(), o.item.as_str(), o.revision.as_deref()),
            ("example", "song-1", Some("r1"))
        );
    }
    h.ui.update(3.0);
    // To the end of the grade's reveal (round AN): a press during it
    // shows it whole and does nothing else.
    for _ in 0..100 {
        if !env.state.borrow().revealing {
            break;
        }
        h.ui.update(0.1);
    }
    common::ui::key(&mut h.ui, "Escape", "Escape");
    h.ui.update(0.5);
    draws.poll(&mut host, &mut h.ui, &env);
    h.ui.update(1.0);
    assert!(host.idle());
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(top(&h.ui), "find-songs", "{:?}", h.ui.layers());

    // Imported: written into the library from memory.
    press(&mut h, &env, "button:import:#1");
    until(&mut h, "imported", |h| shows(h, "Imported one song"));
    wait(&songs);
    songs.poll(&mut h.ui);
    assert!(
        songs
            .library
            .borrow()
            .as_ref()
            .unwrap()
            .songs
            .iter()
            .any(|s| s.entry.title == "Generated Song 2" && s.entry.id.starts_with("u-")),
        "in the library"
    );
    until(&mut h, "marked", |h| shows(h, "In your library"));

    // How far each song may go: song 22 may be kept, 23 go to rooms but
    // not be kept, 24 only be played here.
    let search = |h: &mut Harness, text: &str, erase: usize| {
        h.tap(PointerKind::Mouse, "Field.query");
        for _ in 0..erase {
            h.key("Backspace", "Backspace");
        }
        if !text.is_empty() {
            h.send(ddi_ui::UiEvent::Text(ddi_ui::event::TextEvent::Commit(
                text.into(),
            )));
        }
        h.key("Enter", "Enter");
    };
    let items = |env: &ddi_ui::screens::Env| env.state.borrow().page_items.clone();
    search(&mut h, "22", 0);
    until(&mut h, "song 22", |h| {
        shows(h, "One result") && shows(h, "Generated Song 22")
    });
    let i = items(&env);
    assert!(
        common::ui::page_has(&env, "button:play:#0") && common::ui::page_has(&env, "button:import:#0"),
        "{i:?}"
    );
    assert!(!shows(&h, SAYS_PLAY_ONLY) && !shows(&h, SAYS_NOT_FOR_KEEPING));
    pictures.shot(&mut h.ui, SIZE, "reach-keep.png");
    search(&mut h, "23", 2);
    until(&mut h, "song 23", |h| {
        shows(h, "One result") && shows(h, "Generated Song 23")
    });
    assert!(shows(&h, SAYS_NOT_FOR_KEEPING), "{:?}", h.texts());
    let i = items(&env);
    assert!(
        common::ui::page_has(&env, "button:play:#0") && !common::ui::page_has(&env, "button:import:#0"),
        "{i:?}"
    );
    pictures.shot(&mut h.ui, SIZE, "reach-rooms.png");
    // Played (so fetched), then back: a room's My songs may be given it.
    press(&mut h, &env, "button:play:#0");
    until(&mut h, "song 23 listed", |h| top(&h.ui) == "select");
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(top(&h.ui), "find-songs");
    search(&mut h, "24", 2);
    until(&mut h, "song 24", |h| {
        shows(h, "One result") && shows(h, "Generated Song 24")
    });
    assert!(shows(&h, SAYS_PLAY_ONLY), "{:?}", h.texts());
    let i = items(&env);
    assert!(
        common::ui::page_has(&env, "button:play:#0") && !common::ui::page_has(&env, "button:import:#0"),
        "{i:?}"
    );
    pictures.shot(&mut h.ui, SIZE, "reach-play.png");
    press(&mut h, &env, "button:play:#0");
    until(&mut h, "song 24 listed", |h| top(&h.ui) == "select");
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(top(&h.ui), "find-songs");
    // What the store keeps of each, and what that allows.
    let store = ddi_desktop::sources::fetched::store().expect("the store");
    let fetched = |title: &str| {
        let every = store.lock().unwrap().every_song();
        every
            .into_iter()
            .find(|(s, _)| s.entry.title == title)
            .unwrap_or_else(|| panic!("{title} fetched"))
    };
    use ddi_desktop::sources::Reach;
    let (s23, reach23) = fetched("Generated Song 23");
    let (s24, reach24) = fetched("Generated Song 24");
    assert_eq!((reach23, reach24), (Reach::Rooms, Reach::Play));
    // A room's My songs is given song 23, never song 24.
    let mine = songs.room_data_at(&ddi_ui::state::place::MenuPlace::default());
    let given: Vec<&str> = mine
        .songs
        .iter()
        .filter(|s| s.pack.as_deref() == Some(ddi_ui::state::place::FETCHED_PACK))
        .map(|s| s.id.as_str())
        .collect();
    assert!(
        given.contains(&s23.id.as_str()) && !given.contains(&s24.id.as_str()),
        "{given:?}"
    );
    // Their import refused by the import itself: nothing written.
    let before = songs.library.borrow().as_ref().unwrap().songs.len();
    for s in [&s23, &s24] {
        let files = ddi_desktop::sources::fetched::files(s.key.0).unwrap();
        let refused = ddi_desktop::sources::import::import(
            "example",
            "song",
            None,
            std::slice::from_ref(s),
            &files,
        );
        assert!(refused.is_err(), "{}", s.entry.title);
    }
    assert!(
        !ddi_desktop::sources::import::catalog()
            .iter()
            .any(|r| r.item == "song-23" || r.item == "song-24")
    );
    songs.rescan(Vec::new());
    wait(&songs);
    songs.poll(&mut h.ui);
    assert_eq!(songs.library.borrow().as_ref().unwrap().songs.len(), before);
    search(&mut h, "", 2);
    until(&mut h, "everything again", |h| shows(h, "24 results."));

    // An import the page is left during (Back while it runs) still
    // finishes into the library: its result is the sources', not the
    // page's.
    search(&mut h, "song 5", 0);
    until(&mut h, "song 5", |h| {
        shows(h, "One result") && shows(h, "Generated Song 5")
    });
    let held = ddi_desktop::sources::import::hold_imports();
    press(&mut h, &env, "button:import:#0");
    until(&mut h, "importing", |h| {
        shows(h, "Importing “Generated Song 5”")
    });
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(top(&h.ui), "select", "{:?}", h.ui.layers());
    drop(held);
    let listed = |songs: &ddi_desktop::songs::Songs| {
        songs.library.borrow().as_ref().unwrap().songs.iter().any(|s| {
            s.entry.title == "Generated Song 5" && s.entry.id.starts_with("u-")
        })
    };
    let started = std::time::Instant::now();
    while !listed(&songs) {
        assert!(
            started.elapsed().as_secs() < 60,
            "never in the library: {:?}",
            ddi_desktop::sources::import::catalog()
        );
        std::thread::sleep(std::time::Duration::from_millis(20));
        h.run(0.05);
        songs.poll(&mut h.ui);
    }
    h.tap(PointerKind::Mouse, "More");
    h.run(0.4);
    h.tap(PointerKind::Mouse, "Item.Link.Find");
    h.run(0.4);
    assert_eq!(top(&h.ui), "find-songs", "{:?}", h.ui.layers());

    // The plugin that crashes asked again: said again; the example still
    // answers after it.
    press(&mut h, &env, "button:source:crashing");
    until(&mut h, "failed again", |h| shows(h, "The source stopped working."));
    press(&mut h, &env, "button:source:example");
    until(&mut h, "searched again", |h| shows(h, "24 results."));
    assert_eq!(top(&h.ui), "find-songs");

    // The sources changed under the page (Options → Plugins over it): the
    // source chosen stays chosen and a press acts on the result shown, of
    // the source it is of; the source chosen switched off, what was of it
    // goes.
    let switch = |id: &str, on: bool| {
        ddi_desktop::sources::plugins::switch_plugin(Some(&songs), &[], id, on).unwrap();
    };
    let play_first = |h: &mut Harness| {
        press(h, &env, "button:play:#0");
        until(h, "song 1 listed", |h| top(&h.ui) == "select");
        h.run(0.6);
        assert!(shows(h, "Generated Song 1"), "{:?}", h.texts());
        h.key("Escape", "Escape");
        h.run(0.5);
        assert_eq!(top(&h.ui), "find-songs", "{:?}", h.ui.layers());
    };
    switch(CRASHING, false);
    h.run(0.2);
    play_first(&mut h);
    switch(CRASHING, true);
    h.run(0.2);
    play_first(&mut h);
    switch("example", false);
    until(&mut h, "the example's results gone", |h| {
        !shows(h, "Generated Song") && shows(h, "Searching: Test crashing")
    });
    switch("example", true);

    // The example's program changed after the plugins folder was read: at
    // its next start it is not run, and the page says so and what to do.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        press(&mut h, &env, "button:source:example");
        until(&mut h, "the example's songs", |h| shows(h, "24 results."));
        {
            let mut sources = songs.sources.borrow_mut();
            let host = &mut sources.as_mut().unwrap().host;
            host.stop("example");
            let started = std::time::Instant::now();
            loop {
                match host.wait_event(std::time::Duration::from_millis(100)) {
                    Some(ddi_source_host::Event::Stopped {
                        plugin,
                        why: ddi_source_host::Stop::Asked,
                        ..
                    }) if plugin == "example" => break,
                    _ => assert!(started.elapsed().as_secs() < 60, "never stopped"),
                }
            }
        }
        let exe = plugins
            .join("example/bin")
            .join(ddi_source_host::installed::platform())
            .join("example");
        std::fs::remove_file(&exe).unwrap();
        let me = std::env::current_exe().unwrap();
        std::fs::write(&exe, format!("#!/bin/sh\nexec '{}' \"$@\"\n", me.display())).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        press(&mut h, &env, "button:search");
        until(&mut h, "its program refused", |h| {
            shows(h, "This source's program changed after the game read the plugins folder")
        });
    }
    if let Some(s) = songs.sources.borrow_mut().as_mut() {
        s.host.shutdown();
    }
}
