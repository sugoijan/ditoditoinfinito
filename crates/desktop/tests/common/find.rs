//! One run of the window for the tests of found songs (`found_*.rs`),
//! headless: its songs and sources, its UI on song select, the play host
//! over its history on a fake clock; Find songs opened, searched and its
//! songs played to their results.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ddi_desktop::play::host::Host;
use ddi_desktop::songs::Songs;
use ddi_ui::screens::DESIGN;
use ddi_ui::state::history::PlaySummary;
use ddi_ui::testing::Harness;
use ddi_ui::{PointerKind, TextMode};

use super::ui::top;

const SIZE: [u32; 2] = [1280, 720];

/// How long [`Run::until`] waits at most: only so a test that can never
/// pass ends, far past any machine's time.
#[derive(Clone, Copy, Debug)]
pub enum Wait {
    /// So many frames, 10 ms apart.
    Frames(u32),
    /// So many seconds, frames 20 ms apart.
    Seconds(u64),
}

/// One run of the window, headless.
pub struct Run {
    pub songs: Rc<Songs>,
    pub h: Harness,
    pub env: ddi_ui::screens::Env,
    pub host: Host,
    clock: Arc<AtomicU64>,
    draws: super::rig::Draws,
    /// Made at the first picture.
    pictures: Option<super::gpu::Pictures>,
    wait: Wait,
}

impl Run {
    /// A run over `library` and the sources the settings name, its waits
    /// as long as `wait`.
    pub fn start(library: &Path, wait: Wait) -> Run {
        // What a window's start does: the fetched songs a run left gone.
        ddi_desktop::sources::clear_store();
        let songs = Songs::new(vec![library.to_path_buf()]).with_sources();
        assert!(songs.finding());
        songs.skip_offer();
        songs.start(Arc::new(|| {}));
        if let Some(l) = songs.library.borrow_mut().as_mut() {
            l.wait();
        }
        // Played by nobody (every note missed): a player's own play, which
        // counts for the bests, as an autoplayed one would not.
        songs.autoplay.set(false);
        let sound = Rc::new(RefCell::new(ddi_desktop::preview::Player::with(
            ddi_desktop::audio::Audio::silent(0.0),
            ddi_desktop::library::preview_song,
        )));
        let (ui, env, _) =
            ddi_desktop::shell::library_ui("select", super::ui::nfkd(), sound, &songs);
        env.reduced_motion.set(true);
        let mut h = Harness::with_gestures(DESIGN, DESIGN, 1.0, TextMode::Own, false);
        h.ui = ui;
        h.run(0.5);
        let mut host = Host::new(songs.play.clone(), songs.plays.clone());
        let clock = super::rig::fake_clock(&mut host);
        let draws = super::rig::Draws::here(&mut host, SIZE);
        Run {
            songs,
            h,
            env,
            host,
            clock,
            draws,
            pictures: None,
            wait,
        }
    }

    /// Frames until `done` (the sources' threads given time between; the
    /// library and the history's re-working polled as the window's loop
    /// polls them). Waits for the state alone, at most as [`Wait`] says.
    pub fn until(&mut self, what: &str, done: impl Fn(&Run) -> bool) {
        let started = std::time::Instant::now();
        let mut frames = 0u32;
        while !done(self) {
            frames += 1;
            let (within, pause) = match self.wait {
                Wait::Frames(most) => (frames < most, 10),
                Wait::Seconds(most) => (started.elapsed().as_secs() < most, 20),
            };
            assert!(
                within,
                "never {what}: {:?} {:?}",
                self.h.ui.layers(),
                self.h.texts()
            );
            std::thread::sleep(std::time::Duration::from_millis(pause));
            self.h.run(0.05);
            self.songs.rework(false, false);
            self.songs.poll(&mut self.h.ui);
        }
    }

    pub fn shows(&self, text: &str) -> bool {
        super::sources::shows(&self.h, text)
    }

    /// The picture `name` where `DDI_OFFSCREEN_PPM` names a folder and a
    /// GPU is there.
    pub fn shot(&mut self, name: &str) {
        self.pictures
            .get_or_insert_with(super::gpu::Pictures::new)
            .shot(&mut self.h.ui, SIZE, name);
    }

    /// The page's item `key` (`button:play:0`) tapped, once a tap would
    /// do something to it (`super::ui::page_item`: not off while a
    /// search runs).
    pub fn press(&mut self, key: &str) {
        self.until(&format!("{key} on"), |r| {
            super::ui::page_item(&r.env, key).is_some()
        });
        let i = super::ui::page_item(&self.env, key).unwrap();
        self.h.tap(PointerKind::Mouse, &format!("Item{i}"));
        self.h.run(0.1);
    }

    pub fn open_find(&mut self) {
        self.h.tap(PointerKind::Mouse, "More");
        self.h.run(0.4);
        self.h.tap(PointerKind::Mouse, "Item.Link.Find");
        self.h.run(0.4);
        assert_eq!(top(&self.h.ui), "find-songs", "{:?}", self.h.ui.layers());
    }

    /// Back to Find songs from a found song's list.
    pub fn back_to_find(&mut self) {
        self.h.key("Escape", "Escape");
        self.h.run(0.5);
        assert_eq!(top(&self.h.ui), "find-songs", "{:?}", self.h.ui.layers());
    }

    /// The search field set to `text`, searched.
    pub fn search(&mut self, text: &str) {
        self.h.tap(PointerKind::Mouse, "Field.query");
        for _ in 0..24 {
            self.h.key("Backspace", "Backspace");
        }
        if !text.is_empty() {
            self.h
                .send(ddi_ui::UiEvent::Text(ddi_ui::event::TextEvent::Commit(
                    text.into(),
                )));
        }
        self.h.key("Enter", "Enter");
    }

    /// The results for `query`, once they are its: a search that finds
    /// nothing first, so no earlier search's results are taken for them;
    /// then one result.
    pub fn find_one(&mut self, query: &str) {
        self.search("no such song anywhere");
        self.until("nothing", |r| r.shows("Nothing found."));
        self.search(query);
        self.until(query, |r| r.shows("One result."));
    }

    /// The only result for `query` played from its prompt to its results
    /// (song select's first song), and back to Find songs: its song's id.
    pub fn play_found(&mut self, query: &str) -> String {
        self.find_one(query);
        self.press("button:play:#0");
        self.until("its list", |r| top(&r.h.ui) == "select");
        let id = self.play_listed();
        self.back_to_find();
        id
    }

    /// Song select's first song played (Enter), from its prompt to its
    /// results: its id.
    pub fn play_listed(&mut self) -> String {
        self.h.key("Enter", "Enter");
        self.h.run(0.2);
        let id = self
            .songs
            .play
            .borrow()
            .as_ref()
            .expect("a play asked for")
            .song
            .clone();
        self.play_to_results();
        id
    }

    /// The song asked for (song select's Enter, or a replay) played from
    /// its prompt to its results, and back to the list.
    pub fn play_to_results(&mut self) {
        let (host, ui, env) = (&mut self.host, &mut self.h.ui, &self.env);
        self.draws.wait_prompt(host, ui, env);
        ui.update(0.5);
        super::ui::key(ui, "Enter", "Enter");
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
        // To the end of the grade's reveal (round AN): a press during it
        // shows it whole and does nothing else.
        for _ in 0..100 {
            if !env.state.borrow().revealing {
                break;
            }
            ui.update(0.1);
        }
        super::ui::key(ui, "Escape", "Escape");
        ui.update(0.5);
        self.draws.poll(host, ui, env);
        ui.update(1.0);
        assert!(host.idle());
        assert_eq!(top(ui), "select");
    }

    /// The history's plays, oldest first.
    pub fn kept(&self) -> Vec<(String, PlaySummary)> {
        let plays = self.songs.plays.as_ref().expect("the history");
        plays
            .history()
            .iter()
            .map(|(id, s)| (id.clone(), s.clone()))
            .collect()
    }

    /// The found songs in the store titled `title`, by id.
    pub fn fetched(&self, title: &str) -> Vec<String> {
        let store = ddi_desktop::sources::fetched::store().expect("the store");
        let every = store.lock().unwrap().every_song();
        every
            .into_iter()
            .filter(|(s, _)| s.entry.title == title)
            .map(|(s, _)| s.id)
            .collect()
    }

    /// The level the store keeps for the fetched song titled `title`.
    pub fn level_of(&self, title: &str) -> Option<ddi_desktop::sources::Reach> {
        let store = ddi_desktop::sources::fetched::store().expect("the store");
        let every = store.lock().unwrap().every_song();
        every
            .into_iter()
            .find(|(s, _)| s.entry.title == title)
            .map(|(_, r)| r)
    }

    /// The library's song titled `title`.
    pub fn in_library(&self, title: &str) -> Option<ddi_desktop::library::LibSong> {
        self.songs
            .library
            .borrow()
            .as_ref()?
            .songs
            .iter()
            .find(|s| s.entry.title == title)
            .cloned()
    }

    pub fn end(self) {
        if let Some(s) = self.songs.sources.borrow_mut().as_mut() {
            s.host.shutdown();
        }
        drop(self.h);
        let _ = ddi_platform::storage::flush();
    }
}
