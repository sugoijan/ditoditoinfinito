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
//! - `--screen history` opens it in song select's place, its Back song
//!   select.
//!
//! Its pictures at 1280×720, 720×1280 and 390×844, in English and
//! Japanese, full and empty, and a found song's play's results from its
//! summary alone (`summary`, round DW), where `DDI_OFFSCREEN_PPM` names a
//! folder and a GPU is there (`history-<what>-<w>x<h>-<lang>.png`): the full ones
//! over made-up plays of the bundled songs, for the look alone
//! ([`picture_plays`]).

mod common;

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use common::sources::{scratch, silence};
use common::ui::top;
use ddi_chart::ChartDigest;
use ddi_desktop::play::host::Host;
use ddi_desktop::songs::Songs;
use ddi_ui::screens::Env;
use ddi_ui::screens::data::Difficulty;
use ddi_ui::screens::history::{HistoryScreen, HistorySource, HistoryView};
use ddi_ui::state::history::list::KnownSong;
use ddi_ui::state::history::{
    ChartKey, Ending, Lamp, OriginChart, PlayOrigin, PlaySummary, Plays, Rejudged, Worked,
};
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
    // (in memory: what the screen lists, never written). The first two
    // on the one day before this play's, whatever the hour the test
    // runs at: the second an hour from the first, on the side that is
    // still that day by this computer's clock (it was 0.2 of a day
    // before it, which before 4:48 in the morning was a day earlier).
    let hour = DAY / 24.0;
    let tz = f64::from(ddi_desktop::play::replays::tz_minutes(first.time)) * 60_000.0;
    let into_day = (first.time + tz).rem_euclid(DAY);
    let second = if into_day >= 2.0 * hour { 1.0 + 1.0 / 24.0 } else { 1.0 - 1.0 / 24.0 };
    let mut more = Vec::new();
    for (n, days) in [(0, 1.0), (1, second), (2, 3.0)] {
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

    // `--screen history`: in song select's place, its Back song select.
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
    assert_eq!(top(&r.h.ui), "select");
    assert_eq!(r.h.ui.layers().len(), 2, "{:?}", r.h.ui.layers());

    pictures(&songs, &sound, &first);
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
fn pictures(songs: &Rc<Songs>, sound: &ddi_desktop::preview::SharedPlayer, template: &PlaySummary) {
    let mut pictures = common::gpu::Pictures::new();
    let (made, kept) = picture_plays(songs, template);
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
                    ddi_desktop::play_history::screen_over(
                        &env,
                        songs,
                        made.clone(),
                        Some(sound.clone()),
                        false,
                    )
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
                    // Today's second play chosen (its row lit), the
                    // list still at its top.
                    common::ui::key(&mut ui, "ArrowDown", "ArrowDown");
                    common::ui::frames(&mut ui, 0.5);
                }
                let what = if full { "full" } else { "empty" };
                let name = format!("history-{what}-{}x{}-{lang}.png", size[0], size[1]);
                pictures.shot(&mut ui, size, &name);
                let v = env.state.borrow().history.clone().expect("shown");
                assert_eq!(v.kept, if full { kept } else { 0 });
                if full {
                    let days: Vec<&String> =
                        v.lines.iter().filter(|l| l.starts_with("# ")).collect();
                    assert_eq!(days.len(), 3, "{:#?}", v.lines);
                    let (today, yesterday) = if lang == "en" {
                        ("Today", "Yesterday")
                    } else {
                        ("今日", "昨日")
                    };
                    assert!(days[0].contains(today), "{days:?}");
                    assert!(days[1].contains(yesterday), "{days:?}");
                    assert!(
                        v.selected
                            .as_deref()
                            .is_some_and(|id| id.ends_with("-0006")),
                        "{:?}",
                        v.selected
                    );
                    // Round DW: the found song's play, its song not in
                    // the library: its results from its summary alone.
                    for _ in 0..2 {
                        common::ui::key(&mut ui, "ArrowDown", "ArrowDown");
                        common::ui::frames(&mut ui, 0.3);
                    }
                    let v = env.state.borrow().history.clone().expect("shown");
                    assert!(
                        v.selected.as_deref().is_some_and(|id| id.ends_with("-0004")),
                        "{:?}",
                        v.selected
                    );
                    assert_eq!(v.actions.first().map(String::as_str), Some("Results"));
                    common::ui::key(&mut ui, "Enter", "Enter");
                    common::ui::frames(&mut ui, 0.3);
                    common::ui::key(&mut ui, "Enter", "Enter");
                    common::ui::frames(&mut ui, 1.0);
                    assert_eq!(env.state.borrow().screen, "results");
                    let name = format!("history-summary-{}x{}-{lang}.png", size[0], size[1]);
                    pictures.shot(&mut ui, size, &name);
                }
            }
        }
    }
    assert!(ddi_l10n::set_language("en"));
}

/// The full pictures' plays, made up for the look alone (never kept):
/// eight plays of the bundled songs and a found one over today, yesterday
/// and three days ago, by this computer's clock: scores and grades that
/// fit each other, a best that is the higher of two plays of a chart, a
/// quit, an autoplayed play, one judged again, one failed and one of a
/// song a source found. `template` a kept play, for what a summary holds
/// that a row does not show. The plays, and how many.
fn picture_plays(songs: &Rc<Songs>, template: &PlaySummary) -> (Rc<Plays>, usize) {
    const HOUR: f64 = 3_600_000.0;
    const MINUTE: f64 = 60_000.0;
    let settings = ddi_ui::state::settings::Settings::cached();
    let known: Vec<KnownSong> =
        songs.listed(|l| ddi_ui::state::select_view::history_songs(l, &settings));
    let chart = |title: &str, want: Difficulty| -> ChartKey {
        let song = known
            .iter()
            .find(|k| k.entry.title == title)
            .unwrap_or_else(|| {
                let titles: Vec<&str> = known.iter().map(|k| k.entry.title.as_str()).collect();
                panic!("the bundled {title} among {titles:?}")
            });
        let singles: Vec<_> = song
            .entry
            .charts
            .iter()
            .filter(|c| c.style == "dance-single" && c.digest.is_some())
            .collect();
        let c = singles
            .iter()
            .find(|c| c.difficulty == want)
            .or(singles.first())
            .unwrap_or_else(|| panic!("a Single chart of {title}"));
        ChartKey {
            song: song.entry.id.clone(),
            digest: c.digest.expect("a digest"),
            index: c.index as u32,
        }
    };
    // DDI's percent (hundredths) and score, its letter and lamp.
    let worked = |percent: i64, score: i64, grade: &str, lamp: Lamp| -> Worked {
        let mut w = template.worked.clone().expect("the template worked out");
        let mut v = w.score.ddi.unwrap_or_default();
        v.percent = percent;
        v.accuracy = percent;
        v.ratio = percent * 100;
        v.score = score;
        v.most = 50_000;
        v.points = 5 * percent;
        w.score.ddi = Some(v);
        w.score.percent = Some(percent as f64 / 10_000.0);
        w.grade = grade.into();
        w.lamp = lamp;
        w.failed = lamp == Lamp::Failed;
        w
    };
    let play = |key: ChartKey, time: f64, w: Worked| -> PlaySummary {
        let mut s = template.clone();
        s.chart = key;
        s.time = time;
        s.ended = if w.failed {
            Ending::Failed
        } else {
            Ending::Finished
        };
        s.autoplay = false;
        s.rejudged = None;
        s.rejudge = None;
        s.origin = None;
        s.worked = Some(w);
        s
    };
    // Today by this computer's clock: plays an hour or two ago, or, just
    // after midnight, in the minutes since.
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0;
    let tz = f64::from(ddi_desktop::play::replays::tz_minutes(now)) * MINUTE;
    let midnight = ((now + tz) / (24.0 * HOUR)).floor() * 24.0 * HOUR - tz;
    let today = |ago: f64, fraction: f64| {
        if now - midnight > 3.0 * HOUR {
            now - ago
        } else {
            midnight + (now - midnight) * fraction
        }
    };
    let day = |days: f64, hours: f64| midnight - days * 24.0 * HOUR + hours * HOUR;
    let beatucada = chart("Beatucada", Difficulty::Hard);
    let mut plays = vec![
        // Three days ago: Beatucada failed (no best), Into My Dream's Easy.
        play(
            beatucada.clone(),
            day(3.0, 20.0),
            worked(5_120, 2_240_310, "F", Lamp::Failed),
        ),
        play(
            chart("Into My Dream", Difficulty::Easy),
            day(3.0, 20.4),
            worked(9_921, 3_488_020, "SSS", Lamp::AmazingFullCombo),
        ),
    ];
    // Yesterday: Beatucada (beaten today), Some Things Must judged again
    // under DDI, a found song.
    plays.push(play(
        beatucada.clone(),
        day(1.0, 18.5),
        worked(9_180, 6_402_550, "S", Lamp::Clear),
    ));
    let mut again = play(
        chart("Some Things Must (OutFox Edit)", Difficulty::Medium),
        day(1.0, 19.1),
        worked(8_130, 4_912_880, "A", Lamp::Clear),
    );
    again.rejudged = Some(Rejudged {
        ruleset: again.ruleset.clone(),
        worked: again.worked.clone(),
    });
    again.ruleset = ddi_engine::rules::presets::itg().key();
    plays.push(again);
    let mut found = play(
        ChartKey {
            song: "src:0123456789abcdef:0".into(),
            digest: ChartDigest(0x5eed_1a57_e4f1_5400_0000_0000_0000_0001),
            index: 2,
        },
        day(1.0, 21.7),
        worked(6_790, 3_905_226, "B", Lamp::Clear),
    );
    found.origin = Some(PlayOrigin {
        source: "this-computer".into(),
        item: "Lanternfish".into(),
        revision: None,
        song: 0,
        title: "Lanternfish".into(),
        artist: "Kite Harbor".into(),
        chart: OriginChart {
            name: String::new(),
            style: "dance-single".into(),
            difficulty: Difficulty::Hard,
            meter: 8,
        },
        reach: None,
    });
    plays.push(found);
    // Today: Sweeteners quit, Into My Dream autoplayed, Beatucada's best.
    let mut quit = play(
        chart("Sweeteners", Difficulty::Hard),
        today(2.8 * HOUR, 0.3),
        worked(1_830, 1_180_400, "QUIT", Lamp::Quit),
    );
    quit.ended = Ending::Quit;
    plays.push(quit);
    let mut auto = play(
        chart("Into My Dream", Difficulty::Hard),
        today(1.2 * HOUR, 0.6),
        worked(
            10_000,
            7_061_300,
            ddi_engine::rules::ddi::ABSOLUTE_BOT,
            Lamp::AbsoluteDito,
        ),
    );
    auto.autoplay = true;
    plays.push(auto);
    plays.push(play(
        beatucada,
        today(0.4 * HOUR, 0.9),
        worked(9_640, 6_804_120, "SS", Lamp::FullCombo),
    ));
    let n = plays.len();
    let made = Plays::new(Rc::new(ddi_platform::history::MemoryPlayStore::default()));
    made.load(|r| r.unwrap());
    made.adopt(
        plays
            .into_iter()
            .enumerate()
            .map(|(i, s)| (format!("{:015}-{i:04}", s.time as u64), s))
            .collect(),
    );
    (made, n)
}
