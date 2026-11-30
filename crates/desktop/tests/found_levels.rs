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

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ddi_desktop::play::host::Host;
use ddi_desktop::songs::Songs;
use ddi_desktop::sources::Reach;
use ddi_ui::screens::DESIGN;
use ddi_ui::state::history::{OriginReach, PlaySummary};
use ddi_ui::testing::Harness;
use ddi_ui::{PointerKind, TextMode, Ui};

const SIZE: [u32; 2] = [1280, 720];

/// The plugin: the example without song details.
const PLAIN: &str = "plain-without-details";

fn main() {
    let me = std::env::current_exe().expect("this executable");
    match me.file_stem().and_then(|s| s.to_str()) {
        Some(PLAIN) => ddi_source_sdk::main(
            ddi_source_test_plugins::example::ExampleWithoutDetails(PLAIN),
        ),
        _ => {
            a_found_songs_level_is_kept_and_never_raised();
            println!("found_levels: ok");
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

/// This executable installed as plugin `id` in `plugins`, its manifest
/// without song details.
fn install(plugins: &Path, id: &str) {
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
            "id = \"{id}\"\nname = {{ en = \"Test {id}\" }}\npublisher = \"Tests\"\nversion = \"1.0.0\"\nprotocol = [1]\nexecutable = \"{id}\"\ncapabilities = [\"input\", \"search\", \"filters\", \"browse\", \"fetch\"]\ninputs = [\"url\"]\n"
        ),
    )
    .unwrap();
}

fn shows(h: &Harness, text: &str) -> bool {
    h.texts().iter().any(|t| t.contains(text))
}

/// One run of the window, headless.
struct Run {
    songs: Rc<Songs>,
    h: Harness,
    env: ddi_ui::screens::Env,
    host: Host,
    clock: Arc<AtomicU64>,
    draws: common::rig::Draws,
}

impl Run {
    fn start(library: &Path) -> Run {
        ddi_desktop::sources::clear_store();
        let songs = Songs::new(vec![library.to_path_buf()]).with_sources();
        assert!(songs.finding());
        songs.skip_offer();
        songs.start(Arc::new(|| {}));
        if let Some(l) = songs.library.borrow_mut().as_mut() {
            l.wait();
        }
        songs.autoplay.set(false);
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
        let mut host = Host::new(songs.play.clone(), songs.plays.clone());
        let clock = common::rig::fake_clock(&mut host);
        let draws = common::rig::Draws::here(&mut host, SIZE);
        Run {
            songs,
            h,
            env,
            host,
            clock,
            draws,
        }
    }

    /// Frames (real time between, for the sources' threads) until `done`.
    fn until(&mut self, what: &str, done: impl Fn(&Run) -> bool) {
        let started = std::time::Instant::now();
        while !done(self) {
            assert!(
                started.elapsed().as_secs() < 60,
                "never {what}: {:?} {:?}",
                self.h.ui.layers(),
                self.h.texts()
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
            self.h.run(0.05);
            self.songs.poll(&mut self.h.ui);
        }
    }

    fn shows(&self, text: &str) -> bool {
        shows(&self.h, text)
    }

    /// The page's item `key` tapped, once a tap would do something to it.
    fn press(&mut self, key: &str) {
        self.until(&format!("{key} on"), |r| {
            common::ui::page_item(&r.env, key).is_some()
        });
        let i = common::ui::page_item(&self.env, key).unwrap();
        self.h.tap(PointerKind::Mouse, &format!("Item{i}"));
        self.h.run(0.1);
    }

    fn open_find(&mut self) {
        self.h.tap(PointerKind::Mouse, "More");
        self.h.run(0.4);
        self.h.tap(PointerKind::Mouse, "Item.Link.Find");
        self.h.run(0.4);
        assert_eq!(top(&self.h.ui), "find-songs", "{:?}", self.h.ui.layers());
    }

    fn back_to_find(&mut self) {
        self.h.key("Escape", "Escape");
        self.h.run(0.5);
        assert_eq!(top(&self.h.ui), "find-songs", "{:?}", self.h.ui.layers());
    }

    fn search(&mut self, text: &str) {
        self.h.tap(PointerKind::Mouse, "Field.query");
        for _ in 0..24 {
            self.h.key("Backspace", "Backspace");
        }
        self.h
            .send(ddi_ui::UiEvent::Text(ddi_ui::event::TextEvent::Commit(
                text.into(),
            )));
        self.h.key("Enter", "Enter");
    }

    /// Song select's first song played from its prompt to its results.
    fn play_listed(&mut self) {
        self.h.key("Enter", "Enter");
        self.h.run(0.2);
        let (host, ui, env) = (&mut self.host, &mut self.h.ui, &self.env);
        self.draws.wait_prompt(host, ui, env);
        ui.update(0.5);
        common::ui::key(ui, "Enter", "Enter");
        ui.update(0.05);
        self.draws.poll(host, ui, env);
        assert!(host.playing());
        let mut n = 0;
        while host.playing() {
            let now =
                self.clock.fetch_add(1_000_000_000 / 60, Ordering::SeqCst) + 1_000_000_000 / 60;
            self.draws.frame(host, ui, env, now);
            n += 1;
            assert!(n < 60 * 120, "the play never ended");
        }
        self.draws.wait_gpu();
        ui.update(0.05);
        assert_eq!(top(ui), "results");
        ui.update(3.0);
        for _ in 0..100 {
            if !env.state.borrow().revealing {
                break;
            }
            ui.update(0.1);
        }
        common::ui::key(ui, "Escape", "Escape");
        ui.update(0.5);
        self.draws.poll(host, ui, env);
        ui.update(1.0);
        assert!(host.idle());
        assert_eq!(top(ui), "select");
    }

    fn kept(&self) -> Vec<(String, PlaySummary)> {
        let plays = self.songs.plays.as_ref().expect("the history");
        plays
            .history()
            .iter()
            .map(|(id, s)| (id.clone(), s.clone()))
            .collect()
    }

    /// The level the store keeps for the fetched song titled `title`.
    fn level_of(&self, title: &str) -> Option<Reach> {
        let store = ddi_desktop::sources::fetched::store().expect("the store");
        let every = store.lock().unwrap().every_song();
        every
            .into_iter()
            .find(|(s, _)| s.entry.title == title)
            .map(|(_, r)| r)
    }

    fn end(self) {
        if let Some(s) = self.songs.sources.borrow_mut().as_mut() {
            s.host.shutdown();
        }
        drop(self.h);
        let _ = ddi_platform::storage::flush();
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
    // SAFETY: set before any thread of this run reads the environment.
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    ddi_desktop::audio::set_headless(true);
    let plugins = ddi_desktop::sources::plugins_dir().unwrap();
    install(&plugins, PLAIN);
    let switches = ddi_desktop::sources::switches_path().unwrap();
    std::fs::create_dir_all(switches.parent().unwrap()).unwrap();
    ddi_source_host::switches::Switches::set(&switches, PLAIN, true).unwrap();
    let library = dir.join("library");
    std::fs::create_dir_all(&library).unwrap();

    // Run 1: song 23 (rooms, not kept) and song 24 (played here only).
    let mut r = Run::start(&library);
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
    let mut r = Run::start(&library);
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
