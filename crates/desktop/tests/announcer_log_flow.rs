//! The announcer log as the window keeps and replays it (plan
//! `announcer-revamp`, section 2.22; round S2c), offscreen on a fake
//! clock with no sound device, the plays kept in a plays folder
//! (`FilePlayStore`, desktop's store): an autoplayed play with our
//! announcer kept with its log, and its replay saying the same lines at
//! the same song times (each line's start the same distance from the
//! first's, to the millisecond the records keep), from the takes the log
//! names; the player's announcer off, a replay says nothing; a play with
//! an announcer of a song folder whose take is replaced since replayed
//! with every other take as stored, the replaced one's line by the take
//! there is, each line at its song time (round FD, item 6), its record
//! saying which line's take was replaced; the announcer gone, with the
//! moments told again by the player's. The record's file holds the log;
//! the summary and the export's summary hold nothing of it.
//! Skipped where there is no GPU adapter (CI).

mod common;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ddi_desktop::gpu;
use ddi_desktop::play::host::{Device, Host};
use ddi_desktop::play::{Request, replays};
use ddi_desktop::plays::FilePlayStore;
use ddi_platform::storage::{self, MemoryStore};
use ddi_session::announcer::AnnouncerLog;
use ddi_ui::state::history::{Plays, Replay};
use ddi_ui::state::settings::Settings;

const SIZE: [u32; 2] = [640, 360];

/// The lines a play's announcer said, each with its start (context
/// seconds), from the records since `from`.
fn said_since(said: &common::said::Said, from: usize) -> Vec<(String, f64)> {
    said.all("a play's line said")
        .into_iter()
        .skip(from)
        .map(|r| {
            let f = |k| common::said::text(&r, k).unwrap_or_default();
            (f("line"), f("at_s").parse().unwrap())
        })
        .collect()
}

/// How the last play's lines came (`the play's announcer`'s `told`).
fn told(said: &common::said::Said) -> String {
    said.field("the play's announcer", "told")
        .pop()
        .unwrap_or_default()
}

/// Each line, and its start from the first's.
fn from_first(lines: &[(String, f64)]) -> Vec<(String, f64)> {
    let first = lines.first().map_or(0.0, |l| l.1);
    lines
        .iter()
        .map(|(l, at)| (l.clone(), at - first))
        .collect()
}

struct Rig<'a> {
    host: Host,
    ui: ddi_ui::Ui,
    env: ddi_ui::screens::Env,
    clock: Arc<AtomicU64>,
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    target: common::gpu::Target,
}

impl<'a> Rig<'a> {
    fn dev(&self) -> Device<'a> {
        Device {
            device: self.device,
            queue: self.queue,
            formats: common::gpu::formats(),
        }
    }

    /// `request` to its prompt, its voice decoded, then played to its
    /// end.
    fn play(&mut self, request: Request) {
        *self.host.requested.borrow_mut() = Some(request);
        let mut waited = 0;
        while !self.host.prompt_ready() || !self.host.voice_loaded() {
            let dev = self.dev();
            self.host.poll(&mut self.ui, &self.env, Some(dev), 48_000);
            self.ui.update(0.05);
            std::thread::sleep(std::time::Duration::from_millis(20));
            waited += 1;
            assert!(waited < 3000, "the song was never read");
        }
        common::ui::key(&mut self.ui, "Enter", "Enter");
        self.ui.update(0.05);
        let dev = self.dev();
        self.host.poll(&mut self.ui, &self.env, Some(dev), 48_000);
        assert!(self.host.playing(), "{:?}", self.ui.layers());
        let mut frames = 0;
        while self.host.playing() {
            let now =
                self.clock.fetch_add(1_000_000_000 / 60, Ordering::SeqCst) + 1_000_000_000 / 60;
            let dev = self.dev();
            common::rig::draw(
                &mut self.host,
                &dev,
                &self.target,
                &mut self.ui,
                &self.env,
                now,
            );
            frames += 1;
            assert!(frames < 60 * 300, "the play never ended");
        }
        // Back to song select.
        self.ui.update(3.0);
        for _ in 0..100 {
            if !self.env.state.borrow().revealing {
                break;
            }
            self.ui.update(0.1);
        }
        common::ui::key(&mut self.ui, "Escape", "Escape");
        self.ui.update(0.5);
        let dev = self.dev();
        self.host.poll(&mut self.ui, &self.env, Some(dev), 48_000);
        self.ui.update(1.0);
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join("ddi-desktop-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn settings(announcer: Option<&str>) {
    Settings {
        announcer: announcer.map(str::to_string),
        dancing_hand: false,
        ..Settings::default()
    }
    .save();
}

/// The newest play's id and its log, read back from the plays folder.
fn newest(plays: &Plays, dir: &Path) -> (String, Option<AnnouncerLog>, String) {
    let id = plays.history().last().unwrap().0.clone();
    let record = std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap();
    let entry = ddi_platform::history::PlayEntry::from_json(&record).unwrap();
    let replay = Replay::from_entry(&entry).unwrap();
    let log = replay
        .record
        .announcer
        .as_deref()
        .and_then(AnnouncerLog::read);
    (id, log, record)
}

#[test]
fn a_kept_play_and_its_replay_say_the_same_lines() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    storage::install(Rc::new(MemoryStore::default()));
    ddi_desktop::play::voice::seed_for_tests(0x5c2c);
    let root = scratch("announcer-log-songs");
    let empty = scratch("announcer-log-empty");
    std::fs::create_dir_all(&empty).unwrap();
    // A song folder's announcer of tones, each line its own length.
    let lines = [
        "gameplay ready",
        "gameplay here we go normal",
        "gameplay comment good",
        "gameplay comment hot",
        "gameplay 20 combo",
        "gameplay 100 combo",
        "gameplay cleared",
        "evaluation cheer",
    ];
    for (i, line) in lines.iter().enumerate() {
        let dir = root.join("Announcers/Tones Log").join(line);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("a.wav"),
            common::tone(0.3 + 0.02 * i as f64, 440.0, 0.25),
        )
        .unwrap();
    }
    ddi_desktop::library::set_extra_folders(std::slice::from_ref(&root));
    settings(Some(ddi_library::announcer::BUILT_IN));

    let (device, queue) = gpu::device(&adapter).unwrap();
    let (ui, env) = common::ui::theme("select", common::ui::lowercase(), SIZE, false);
    let plays_dir = scratch("announcer-log-plays");
    let store = FilePlayStore::new(plays_dir.clone());
    let plays = Plays::new(Rc::new(store.clone()));
    plays.load(|r| r.unwrap());
    let mut host = Host::new(Rc::default(), Some(plays.clone()));
    let said = common::said::Said::new();
    let clock = common::rig::fake_clock(&mut host);
    let mut rig = Rig {
        host,
        ui,
        env,
        clock,
        device: &device,
        queue: &queue,
        target: common::gpu::Target::new(&device, SIZE),
    };
    rig.ui.update(0.5);

    // Ours: a play, kept with its log.
    let from = said.count("a play's line said");
    rig.play(Request::song("beatucada", 2, true));
    let play = said_since(&said, from);
    assert!(play.len() >= 4, "{play:?}");
    assert_eq!(told(&said), "logged");
    let (id, log, file) = newest(&plays, &plays_dir);
    let log = log.expect("its log");
    assert_eq!(log.announcer.id, ddi_library::announcer::BUILT_IN);
    assert_eq!(log.lines.len(), play.len(), "{play:?}");
    assert!(log.lines.iter().all(|l| l.take.path.ends_with(".mp3")));
    // The summary holds nothing of it.
    let summary = std::fs::read_to_string(plays_dir.join(format!("{id}.summary.json"))).unwrap();
    assert!(!summary.contains("announcer"), "{summary}");
    assert!(file.contains("\"announcer\":\""), "the record holds it");

    // Its replay: the same lines at the same song times.
    let from = said.count("a play's line said");
    rig.play(replays::request(&plays, &id, false));
    let replayed = said_since(&said, from);
    // (Its results' lines among its records: a replay's results speak
    // within it.)
    assert!(replayed.len() >= play.len(), "{replayed:?} {play:?}");
    let replayed = &replayed[..play.len()];
    assert_eq!(told(&said), "stored");
    for ((a, at), (b, bt)) in from_first(&play).iter().zip(from_first(replayed)) {
        assert_eq!(*a, b);
        assert!((at - bt).abs() <= 0.0015, "{a}: {at} and {bt}");
    }

    // The player's announcer off: the replay says nothing.
    settings(None);
    let from = said.count("a play's line said");
    rig.play(replays::request(&plays, &id, false));
    assert!(said_since(&said, from).is_empty());

    // An announcer of a song folder: a play kept with it.
    settings(Some("tones log"));
    let from = said.count("a play's line said");
    rig.play(Request::song("beatucada", 2, true));
    let tones = said_since(&said, from);
    let (tones_id, log, _) = newest(&plays, &plays_dir);
    assert_eq!(log.expect("its log").announcer.id, "tones log");
    // A take replaced since (round FD, item 6; until then, the moments
    // told again with the takes it has): the others said as stored, its
    // line by the take there is, every line at its song time.
    std::fs::write(
        root.join("Announcers/Tones Log/gameplay here we go normal/a.wav"),
        common::tone(0.5, 660.0, 0.25),
    )
    .unwrap();
    let from = said.count("a play's line said");
    rig.play(replays::request(&plays, &tones_id, false));
    let again = said_since(&said, from);
    assert_eq!(told(&said), "stored");
    assert_eq!(
        said.field("the play's announcer", "replaced")
            .pop()
            .as_deref(),
        Some("gameplay here we go normal")
    );
    assert!(again.len() >= tones.len(), "{again:?} {tones:?}");
    for ((a, at), (b, bt)) in from_first(&tones)
        .iter()
        .zip(from_first(&again[..tones.len()]))
    {
        assert_eq!(*a, b);
        assert!((at - bt).abs() <= 0.0015, "{a}: {at} and {bt}");
    }
    // The pack gone (the song folders' announcers looked for again): our
    // announcer, the player's, tells the play's moments.
    ddi_desktop::library::set_extra_folders(std::slice::from_ref(&empty));
    settings(Some(ddi_library::announcer::BUILT_IN));
    let from = said.count("a play's line said");
    rig.play(replays::request(&plays, &tones_id, false));
    let ours = said_since(&said, from);
    assert_eq!(told(&said), "told again");
    assert!(
        ours.iter().any(|l| l.0 == "gameplay cleared")
            && ours.iter().any(|l| l.0 == "gameplay ready"),
        "{ours:?}"
    );

    // The export: the record as kept, its log in it.
    let out = Rc::new(std::cell::RefCell::new(String::new()));
    let o = out.clone();
    plays.export(
        50,
        move |l| o.borrow_mut().push_str(&l),
        |r| {
            r.unwrap();
        },
    );
    let export = out.take();
    let line = export.lines().find(|l| l.contains(&id)).unwrap();
    let entry = ddi_platform::history::PlayEntry::from_json(line).unwrap();
    let replay = Replay::from_entry(&entry).unwrap();
    assert!(
        replay
            .record
            .announcer
            .as_deref()
            .and_then(AnnouncerLog::read)
            .is_some()
    );
    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&empty);
    let _ = std::fs::remove_dir_all(&plays_dir);
}
