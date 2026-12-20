//! The announcer's experimental remarks in the window (round E5b, every
//! choice PROPOSED), offscreen on a fake clock with no sound device: with
//! Settings' experimental `announcer.remarks` at "Against your usual", the
//! chart's expectation by part is made on a thread of its own behind the
//! start prompt, and a person's Freeplay play of it (a seat's presses, not
//! an autoplay) over a made-up history of two finished plays of the kind
//! is read against the usual: its record keeps the hybrid's name, the
//! usual and the readout, and the log says the rule and each remark's
//! trend, expected value and spread. With no plays of the kind it falls
//! back to today's bands and says why; back at today's, the record keeps
//! nothing new. The plays are kept in a scratch plays folder.
//! Skipped where there is no GPU adapter (CI).

mod common;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ddi_desktop::gpu;
use ddi_desktop::play::Request;
use ddi_desktop::play::host::{Device, Host};
use ddi_desktop::plays::FilePlayStore;
use ddi_engine::history::{LoggedInput, PlayLog};
use ddi_platform::history::play_id;
use ddi_platform::storage::{self, MemoryStore};
use ddi_session::play::SessionConfig;
use ddi_ui::state::expected::{self, Known};
use ddi_ui::state::history::{
    ChartKey, Ending, JUDGE_VERSION, PlayRecord, PlaySetup, Plays, RECORD_VERSION, replay,
};
use ddi_ui::state::settings::{AnnouncerRemarks, Settings};

const SIZE: [u32; 2] = [640, 360];

/// Beatucada's chart played (its Easy, in the estimator's domain).
const CHART: usize = 0;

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

    /// `request` to its prompt, its voice decoded and, where `made`, the
    /// chart's expectation made; then played to its end.
    fn play(&mut self, request: Request, made: Option<ddi_chart::ChartDigest>) {
        *self.host.requested.borrow_mut() = Some(request);
        let mut waited = 0;
        while !self.host.prompt_ready()
            || !self.host.voice_loaded()
            || made.is_some_and(|d| !matches!(expected::known(d), Some(Known::Ready(_))))
        {
            let dev = self.dev();
            self.host.poll(&mut self.ui, &self.env, Some(dev), 48_000);
            self.ui.update(0.05);
            std::thread::sleep(std::time::Duration::from_millis(20));
            waited += 1;
            assert!(waited < 3000, "the song or its expectation never came");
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
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("ddi-desktop-tests")
        .join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn settings(remarks: AnnouncerRemarks) -> Settings {
    let s = Settings {
        announcer: Some(ddi_library::announcer::BUILT_IN.into()),
        announcer_remarks: remarks,
        dancing_hand: false,
        ..Settings::default()
    };
    s.save();
    s
}

/// The autoplayer's presses of [`CHART`] (holds held), a step in `miss`
/// never pressed: a person's play, as a log.
fn presses(song: &ddi_chart::Song, settings: &Settings, miss: usize) -> PlayLog {
    let config = SessionConfig::from_settings(settings, false, None);
    let (rules, options) = config.player_spec(song, CHART, settings).unwrap();
    let p = ddi_engine::player::Player::new(song, CHART, rules.fresh(), options);
    let mut inputs = Vec::new();
    for (i, p) in ddi_engine::autoplay::script(p.judge().notes(), 0.0)
        .into_iter()
        .enumerate()
    {
        if i % miss == 1 {
            continue;
        }
        for (time, pressed) in [(p.press, true), (p.release, false)] {
            inputs.push(LoggedInput {
                time,
                lane: p.lane,
                pressed,
            });
        }
    }
    inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
    PlayLog {
        start: 0.0,
        inputs,
        ..Default::default()
    }
}

/// Two finished plays of [`CHART`] under `settings`'s rules, made up and
/// kept in `plays`: the history the usual is read from.
fn made_up_history(plays: &Rc<Plays>, song: &ddi_chart::Song, settings: &Settings) {
    let config = SessionConfig::from_settings(settings, false, None);
    let (rules, options) = config.player_spec(song, CHART, settings).unwrap();
    let key = rules.key();
    for (i, miss) in [8usize, 12].into_iter().enumerate() {
        let log = presses(song, settings, miss);
        let results = replay(song, CHART, &key, &options, &log);
        assert!(!results.failed);
        let record = PlayRecord {
            version: RECORD_VERSION,
            chart: ChartKey {
                song: "beatucada".into(),
                digest: song.chart_digest(CHART),
                index: CHART as u32,
            },
            ruleset: key.clone(),
            options,
            song_offset: 0.0,
            setup: PlaySetup::default(),
            settings: serde_json::json!({ "speed": 2.5 }),
            ended: Ending::Finished,
            autoplay: None,
            time: 1_760_000_000_000.0 + i as f64,
            app_version: "0.1.0".into(),
            judge_version: JUDGE_VERSION,
            origin: None,
            announcer: None,
            remarks: None,
        };
        plays
            .record(
                play_id(record.time, 0xe5b + i as u32),
                &record,
                &log,
                &results,
                |r| r.unwrap(),
            )
            .unwrap();
    }
}

/// The newest play's record, read back from the plays folder.
fn newest(plays: &Plays, dir: &std::path::Path) -> (PlayRecord, String) {
    let id = plays.history().last().unwrap().0.clone();
    let file = std::fs::read_to_string(dir.join(format!("{id}.json"))).unwrap();
    let entry = ddi_platform::history::PlayEntry::from_json(&file).unwrap();
    (serde_json::from_str(&entry.record).unwrap(), entry.record)
}

#[test]
fn a_freeplay_play_is_read_against_its_usual_when_chosen() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    storage::install(Rc::new(MemoryStore::default()));
    ddi_desktop::play::voice::seed_for_tests(0xe5b);
    expected::forget();
    let song = ddi_desktop::play::load::read_chart("beatucada").unwrap();
    let digest = song.chart_digest(CHART);
    let chosen = settings(AnnouncerRemarks::Hybrid);

    let (device, queue) = gpu::device(&adapter).unwrap();
    let (ui, env) = common::ui::theme("select", common::ui::lowercase(), SIZE, false);
    let plays_dir = scratch("announcer-remarks-plays");
    let store = FilePlayStore::new(plays_dir.clone());
    let plays = Plays::new(Rc::new(store.clone()));
    plays.load(|r| r.unwrap());
    let mut host = Host::new(Rc::default(), Some(plays.clone()));
    // A person's presses (not an autoplay): a step in 60 missed.
    host.seat = Some((digest, Rc::new(presses(&song, &chosen, 60))));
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
    let decided = |said: &common::said::Said, field: &str| {
        said.field("the remarks are read against a rule", field)
            .pop()
            .unwrap_or_default()
    };

    // No plays of the kind yet: today's bands, and why. (The expectation
    // is made behind the prompt all the same.)
    rig.play(Request::song("beatucada", CHART, false), Some(digest));
    assert_eq!(decided(&said, "rule"), "evaluation-bands-v0");
    assert_eq!(decided(&said, "fallback"), "no usual");
    let (record, _) = newest(&plays, &plays_dir);
    let kept = record.remarks.expect("kept");
    assert_eq!(
        (kept.rule.as_str(), kept.fallback.as_deref()),
        ("evaluation-bands-v0", Some("no usual"))
    );

    // A made-up history of two finished plays of the kind (beside the
    // play just kept): the hybrid, against their usual.
    made_up_history(&plays, &song, &chosen);
    rig.play(Request::song("beatucada", CHART, false), Some(digest));
    assert_eq!(decided(&said, "rule"), "evaluation-hybrid-v0");
    assert_eq!(decided(&said, "fallback"), "none");
    assert_eq!(decided(&said, "model"), "lane-parts-v0");
    let (record, text) = newest(&plays, &plays_dir);
    let kept = record.remarks.expect("kept");
    assert_eq!(kept.rule, "evaluation-hybrid-v0");
    assert_eq!(kept.chosen, "hybrid");
    assert_eq!(kept.model.as_deref(), Some("lane-parts-v0"));
    let usual = kept.usual.expect("a usual");
    assert!((0.5..1.0).contains(&usual), "{usual}");
    assert!(text.contains("\"remarks\":{"), "{text}");
    let remarks = said.all("a remark read against the usual");
    assert!(!remarks.is_empty());
    for r in &remarks {
        for f in ["trend", "expected", "spread"] {
            assert!(
                common::said::text(r, f).is_some_and(|t| t.starts_with("Some(")),
                "{f}"
            );
        }
    }

    // Back at today's: nothing new kept, no remark's line.
    settings(AnnouncerRemarks::Fixed);
    let before = remarks.len();
    rig.play(Request::song("beatucada", CHART, false), None);
    assert_eq!(decided(&said, "rule"), "evaluation-bands-v0");
    assert_eq!(decided(&said, "chosen"), "fixed");
    let (record, text) = newest(&plays, &plays_dir);
    assert_eq!(record.remarks, None);
    assert!(!text.contains("remarks"), "{text}");
    assert_eq!(said.count("a remark read against the usual"), before);
    expected::forget();
    let _ = std::fs::remove_dir_all(&plays_dir);
}
