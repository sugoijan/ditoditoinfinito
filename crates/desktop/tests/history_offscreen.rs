//! The play history (`ddi_ui::screens::history`, `crate::play_history`;
//! `docs/plans/play-history.md`, "The history screen") on desktop, over a
//! scratch home: a song of a scratch library played twice (every note
//! missed: a player's plays, kept), three more plays of it on earlier
//! days put beside them, then
//!
//! - song select's H opens the history in its place, every play listed
//!   newest first, a heading a day;
//! - Results asks the play's host for the kept play's results, which end
//!   back on the history;
//! - Remove, pressed twice, removes the play from the history kept on
//!   disk, the next one chosen;
//! - Go to the song brings song select back on the song, its search gone;
//! - H again and Back bring song select back as it was;
//! - `--screen history` opens it over the start menu.
//!
//! Its pictures at 1280×720 and 720×1280, in English and Japanese, full
//! and empty, where `DDI_OFFSCREEN_PPM` names a folder and a GPU is there
//! (`history-<what>-<w>x<h>-<lang>.png`).

mod common;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use common::sources::{scratch, silence};
use common::ui::top;
use ddi_desktop::play::host::Host;
use ddi_desktop::songs::Songs;
use ddi_ui::screens::Env;
use ddi_ui::screens::history::{HistoryScreen, HistorySource, HistoryView};
use ddi_ui::state::history::{Ending, Lamp, Plays};
use ddi_ui::testing::Harness;
use ddi_ui::{PointerKind, TextMode, Ui};

const SIZE: [u32; 2] = [1280, 720];
const DAY: f64 = 86_400_000.0;

/// A simfile of two Single charts, Hard 5 and Easy 2, a few notes each.
fn simfile() -> String {
    let chart = |difficulty: &str, meter: u32, rows: &str| {
        format!(
            "#NOTES:\n     dance-single:\n     :\n     {difficulty}:\n     {meter}:\n     0,0,0,0,0:\n{rows};\n"
        )
    };
    format!(
        "#TITLE:Kept Lantern;\n#ARTIST:Generated;\n#MUSIC:song.wav;\n#OFFSET:0;\n#BPMS:0=120;\n{}{}",
        chart("Hard", 5, "1001\n0110\n1001\n0110\n"),
        chart("Easy", 2, "1000\n0000\n0001\n0000\n"),
    )
}

struct Run {
    songs: Rc<Songs>,
    h: Harness,
    env: Env,
    host: Host,
    clock: Arc<std::sync::atomic::AtomicU64>,
    draws: common::rig::Draws,
}

impl Run {
    fn view(&self) -> HistoryView {
        self.env
            .state
            .borrow()
            .history
            .clone()
            .expect("the history shown")
    }

    fn plays(&self) -> Rc<Plays> {
        self.songs.plays.clone().expect("the history kept")
    }

    /// Frames, the library and the history polled between.
    fn run(&mut self, seconds: f32) {
        for _ in 0..(seconds * 20.0).ceil() as usize {
            self.h.run(0.05);
            self.songs.poll(&mut self.h.ui);
        }
    }

    /// What the screens asked of the play's host played: its prompt (a
    /// song's) started and the play run to its results, or a kept play's
    /// results shown; then Back, to `back`.
    fn play_to_results(&mut self, prompt: bool, back: &str) {
        let (host, ui, env) = (&mut self.host, &mut self.h.ui, &self.env);
        if prompt {
            self.draws.wait_prompt(host, ui, env);
            ui.update(0.5);
            common::ui::key(ui, "Enter", "Enter");
            ui.update(0.05);
            self.draws.poll(host, ui, env);
            assert!(host.playing());
            let mut n = 0;
            while host.playing() {
                let step = 1_000_000_000 / 60;
                let now = self.clock.fetch_add(step, Ordering::SeqCst) + step;
                self.draws.frame(host, ui, env, now);
                n += 1;
                assert!(n < 60 * 120, "the play never ended");
            }
            self.draws.wait_gpu();
        } else {
            for _ in 0..200 {
                self.draws.poll(host, ui, env);
                ui.update(0.05);
                if top(ui) == "results" {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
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
        assert_eq!(top(ui), back);
    }
}

#[test]
fn the_play_history_on_desktop() {
    common::indexes();
    let dir = scratch("history-screen");
    // SAFETY: the binary's one test, before any thread of it reads the
    // environment.
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    ddi_desktop::audio::set_headless(true);
    ddi_desktop::history::set_threaded_for_tests(Some(false));
    let library = dir.join("library");
    let song = library.join("Scratch Pack/Kept Lantern");
    std::fs::create_dir_all(&song).unwrap();
    std::fs::write(song.join("song.sm"), simfile()).unwrap();
    std::fs::write(song.join("song.wav"), silence()).unwrap();

    let songs = Songs::new(vec![library.clone()]);
    songs.skip_offer();
    songs.start(Arc::new(|| {}));
    if let Some(l) = songs.library.borrow_mut().as_mut() {
        l.wait();
    }
    songs.autoplay.set(false);
    let id = songs
        .library
        .borrow()
        .as_ref()
        .and_then(|l| {
            l.songs
                .iter()
                .find(|s| s.entry.title == "Kept Lantern")
                .cloned()
        })
        .expect("the scratch song")
        .entry
        .id;
    // Song select on the song, as the history's Go to the song puts it.
    songs.go_to(&id, 0, Some("Scratch Pack"), "dance-single");
    let sound = Rc::new(RefCell::new(ddi_desktop::preview::Player::with(
        ddi_desktop::audio::Audio::silent(0.0),
        ddi_desktop::library::preview_song,
    )));
    let (ui, env, _) =
        ddi_desktop::shell::library_ui("select", common::ui::nfkd(), sound.clone(), &songs);
    env.reduced_motion.set(true);
    let mut h = Harness::with_gestures(
        ddi_ui::screens::DESIGN,
        ddi_ui::screens::DESIGN,
        1.0,
        TextMode::Own,
        false,
    );
    h.ui = ui;
    let mut host = Host::new(songs.play.clone(), songs.plays.clone());
    let clock = common::rig::fake_clock(&mut host);
    let draws = common::rig::Draws::here(&mut host, SIZE);
    let mut r = Run {
        songs: songs.clone(),
        h,
        env: env.clone(),
        host,
        clock,
        draws,
    };
    r.run(0.5);
    assert_eq!(top(&r.h.ui), "select");
    assert_eq!(env.state.borrow().song_id, id);

    // Two plays of the Hard chart, kept.
    for _ in 0..2 {
        r.h.key("Enter", "Enter");
        r.h.run(0.2);
        assert!(r.songs.play.borrow().is_some(), "a play asked for");
        r.play_to_results(true, "select");
    }
    let plays = r.plays();
    let first = {
        let kept = plays.history();
        assert_eq!(kept.len(), 2);
        kept.iter().next().map(|(_, s)| s.clone()).unwrap()
    };
    // Three more on earlier days: one autoplayed, one quit, one plain
    // (in memory: what the screen lists, never written).
    let mut more = Vec::new();
    for (n, days) in [(0, 1.0), (1, 1.2), (2, 3.0)] {
        let mut s = first.clone();
        s.time -= days * DAY;
        match n {
            0 => s.autoplay = true,
            1 => {
                s.ended = Ending::Quit;
                if let Some(w) = s.worked.as_mut() {
                    w.lamp = Lamp::Quit;
                }
            }
            _ => {}
        }
        more.push((format!("{:015}-000{n}", s.time as u64), s));
    }
    plays.adopt(more);
    assert_eq!(plays.history().len(), 5);

    // H: the history in song select's place, newest first, by day.
    r.h.key("KeyH", "h");
    r.run(0.6);
    assert_eq!(top(&r.h.ui), "history");
    let v = r.view();
    assert_eq!((v.kept, v.listed), (5, 5));
    let days = v.lines.iter().filter(|l| l.starts_with("# ")).count();
    assert_eq!(days, 3, "{:#?}", v.lines);
    assert!(v.lines[1].contains("|Kept Lantern|"), "{}", v.lines[1]);
    assert!(v.lines[1].contains("HARD 5"), "{}", v.lines[1]);
    let newest = v.selected.clone().expect("the newest chosen");
    assert_eq!(v.actions, ["Results", "Watch", "GoTo", "Remove"]);

    // Results: the kept play's, through the play's host; back here.
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    assert_eq!(r.h.ui.focused(), Some("Results"));
    r.h.key("Enter", "Enter");
    r.h.run(0.1);
    {
        let asked = r.songs.play.borrow();
        let asked = asked.as_ref().expect("the results asked for");
        assert_eq!(asked.song, id);
    }
    r.play_to_results(false, "history");
    assert_eq!(r.view().selected.as_ref(), Some(&newest));

    // Remove, twice: gone from the history kept on disk.
    r.h.tap(PointerKind::Mouse, "Remove");
    r.h.run(0.1);
    assert!(r.view().armed);
    assert_eq!(plays.history().len(), 5, "the first press only arms it");
    r.h.tap(PointerKind::Mouse, "Remove");
    r.run(0.5);
    assert_eq!(plays.history().len(), 4);
    assert!(!plays.history().iter().any(|(i, _)| *i == newest));
    assert_ne!(r.view().selected.as_ref(), Some(&newest));
    assert_eq!(r.h.ui.focused(), Some("Remove"));
    let on_disk = |id: &str| {
        walk(&dir.join("home")).iter().any(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with(id))
        })
    };
    assert!(!on_disk(&newest), "its files removed");

    // Go to the song: song select back on it.
    r.h.tap(PointerKind::Mouse, "GoTo");
    r.run(1.0);
    assert_eq!(top(&r.h.ui), "select");
    assert_eq!(env.state.borrow().song_id, id);
    assert_eq!(r.h.ui.layers().len(), 2, "{:?}", r.h.ui.layers());

    // H, then Back: song select again, nothing left over.
    r.h.key("KeyH", "h");
    r.run(0.6);
    assert_eq!(top(&r.h.ui), "history");
    r.h.key("Escape", "Escape");
    r.run(1.0);
    assert_eq!(top(&r.h.ui), "select");
    assert_eq!(r.h.ui.layers().len(), 2, "{:?}", r.h.ui.layers());
    assert!(env.state.borrow().history.is_none());

    // `--screen history`: over the start menu, its Back the start menu.
    let (ui, env2, _) =
        ddi_desktop::shell::library_ui("history", common::ui::nfkd(), sound.clone(), &songs);
    env2.reduced_motion.set(true);
    r.h.ui = ui;
    r.env = env2.clone();
    r.run(0.6);
    assert_eq!(top(&r.h.ui), "history");
    assert_eq!(r.view().kept, 4);
    r.h.key("Escape", "Escape");
    r.run(1.0);
    assert_eq!(top(&r.h.ui), "start");

    pictures(&songs, &sound);
    let _ = ddi_platform::storage::flush();
}

/// Every file under `dir`.
fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

/// The pictures: the history over `songs` and an empty one, wide and
/// upright, in English and Japanese.
fn pictures(songs: &Rc<Songs>, sound: &ddi_desktop::preview::SharedPlayer) {
    let mut pictures = common::gpu::Pictures::new();
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        for size in [[1280u32, 720u32], [720, 1280], [390, 844]] {
            for full in [true, false] {
                let css = [size[0] as f32, size[1] as f32];
                let look = Rc::new(ddi_theme::Infinito::new());
                let env = Env::new(look.clone(), common::ui::nfkd());
                env.reduced_motion.set(true);
                let mut ui = Ui::new(
                    ddi_ui::screens::design_for(&*look, css),
                    TextMode::Own,
                    false,
                );
                ui.set_focus_ring(false);
                let screen = if full {
                    ddi_desktop::play_history::screen(&env, songs, Some(sound.clone()), false)
                        .expect("the history")
                } else {
                    let plays =
                        Plays::new(Rc::new(ddi_platform::history::MemoryPlayStore::default()));
                    plays.load(|r| r.unwrap());
                    HistoryScreen::new(
                        env.clone(),
                        HistorySource::new(plays, Rc::new(Vec::new), Rc::new(|_, _| true)),
                    )
                };
                ui.push(screen);
                common::ui::resize(&mut ui, size);
                common::ui::frames(&mut ui, 1.0);
                if full {
                    // A play of the day before chosen: its row lit.
                    common::ui::key(&mut ui, "ArrowDown", "ArrowDown");
                    common::ui::frames(&mut ui, 0.5);
                }
                let what = if full { "full" } else { "empty" };
                let name = format!("history-{what}-{}x{}-{lang}.png", size[0], size[1]);
                pictures.shot(&mut ui, size, &name);
                let v = env.state.borrow().history.clone().expect("shown");
                assert_eq!(v.kept, if full { 4 } else { 0 });
            }
        }
    }
    assert!(ddi_l10n::set_language("en"));
}

/// The start menu's way in, Play history, under Credits (the choices
/// above it where they were), drawn wide and upright where
/// `DDI_OFFSCREEN_PPM` names a folder (`start-<w>x<h>.png`).
#[test]
fn the_start_menu_offers_the_history() {
    let mut pictures = common::gpu::Pictures::new();
    let mut uis = Vec::new();
    for size in [[1280u32, 720u32], [720, 1280]] {
        let (mut ui, _env) = common::ui::theme("start", common::ui::identity(), size, true);
        common::ui::frames(&mut ui, 1.0);
        pictures.shot(&mut ui, size, &format!("start-{}x{}.png", size[0], size[1]));
        uis.push(ui);
    }
    for ui in uis {
        let ys: Vec<f32> = [
            "Singleplayer",
            "Multiplayer",
            "Options",
            "Credits",
            "History",
            "Quit",
        ]
        .iter()
        .map(|n| ui.bounds(n).unwrap_or_else(|| panic!("{n}"))[1])
        .collect();
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
    }
}
