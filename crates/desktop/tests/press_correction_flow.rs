//! The press correction (an experiment, off by default:
//! `ddi_ui::state::presses`) as the window runs it, on a fake clock with
//! no sound device: a made-up history of six plays in the test's own
//! home, each with its presses 12 ms early, the switch on, then a play
//! whose keys are pressed 12 ms early too. The host reads the plays back
//! from their files and gives the play their correction, its presses are
//! judged on time, its results say so at the Advanced level and its
//! record keeps it. With the switch off the same keys are judged as they
//! came, and nothing is said or kept of it. Without a GPU adapter (CI)
//! the plays run undrawn (`common::rig::Draws`).

mod common;

use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use common::kept::log_of;
use common::kept::made_up::{chart_key, made_up_record};
use common::rig::Rig;
use common::ui::{key, results_shown, top};
use ddi_desktop::play::Request;
use ddi_desktop::play::host::Host;
use ddi_desktop::plays::FilePlayStore;
use ddi_engine::autoplay::Press;
use ddi_platform::history::{PlayStore, play_id};
use ddi_platform::{DeviceId, HostTime, RawInput};
use ddi_session::play::{SessionConfig, play_bindings};
use ddi_ui::state::history::{Ending, InputDevice, PlayRecord, Plays, replay};
use ddi_ui::state::presses::PressKind;
use ddi_ui::state::settings::Settings;

const SIZE: [u32; 2] = [640, 360];
/// Beatucada's chart played.
const CHART: usize = 0;
/// How early every press comes, seconds.
const EARLY: f64 = 0.012;
const STEP: u64 = 1_000_000_000 / 60;

/// The switch on or off, stored; no hand and no announcer.
fn settings(press_correction: bool) -> Settings {
    let s = Settings {
        press_correction,
        dancing_hand: false,
        announcer: None,
        ..Settings::default()
    };
    s.save();
    s
}

/// The chart's presses as the player makes them: [`EARLY`].
fn presses(song: &ddi_chart::Song, settings: &Settings) -> Vec<Press> {
    let config = SessionConfig::from_settings(settings, false, None);
    let (rules, options) = config.player_spec(song, CHART, settings).unwrap();
    let p = ddi_engine::player::Player::new(song, CHART, rules.fresh(), options);
    ddi_engine::autoplay::script(p.judge().notes(), 0.0)
        .into_iter()
        .map(|p| Press {
            press: p.press - EARLY,
            release: p.release - EARLY,
            ..p
        })
        .collect()
}

/// `count` finished plays of the chart on the keyboard, made up and kept
/// in `store`, as plays made with the switch off are.
fn made_up_history(store: &FilePlayStore, song: &ddi_chart::Song, settings: &Settings, count: u32) {
    let plays = Plays::new(Rc::new(store.clone()));
    let config = SessionConfig::from_settings(settings, false, None);
    let (rules, options) = config.player_spec(song, CHART, settings).unwrap();
    let log = log_of(presses(song, settings));
    let results = replay(song, CHART, &rules.key(), &options, &log);
    assert!(
        (results.mean_delta + EARLY).abs() < 1e-4,
        "{}",
        results.mean_delta
    );
    for i in 0..count {
        let chart = chart_key("beatucada", song, CHART);
        let time = 1_760_000_000_000.0 + f64::from(i) * 300_000.0;
        let mut record =
            made_up_record(chart, &rules.key(), options, Ending::Finished, false, time);
        record.setup.inputs = vec![InputDevice::Keyboard];
        plays
            .record(play_id(time, i), &record, &log, &results, |r| r.unwrap())
            .unwrap();
    }
}

/// The chart played from its prompt to its results on the keyboard, every
/// press [`EARLY`]; the results' note and the play's record as kept.
fn play(
    rig: &mut Rig,
    store: &FilePlayStore,
    plays: &Plays,
    song: &ddi_chart::Song,
) -> (String, PlayRecord) {
    let settings = Settings::load();
    let layout = song.layout_of(&song.charts[CHART]).unwrap();
    let bindings = play_bindings(&settings.controls, &layout, &[]);
    let mut edges: Vec<(f64, String, bool)> = presses(song, &settings)
        .iter()
        .flat_map(|p| {
            let control = bindings.controls_of(p.lane).next().unwrap().1.to_string();
            [
                (p.press, control.clone(), true),
                (p.release, control, false),
            ]
        })
        .collect();
    edges.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut edges = VecDeque::from(edges);

    *rig.host.requested.borrow_mut() = Some(Request::song("beatucada", CHART, false));
    rig.wait_prompt();
    rig.ui.update(0.5);
    key(&mut rig.ui, "Enter", "Enter");
    rig.ui.update(0.05);
    rig.poll();
    assert!(rig.host.playing(), "{:?}", rig.ui.layers());
    let mut frames = 0;
    while let Some(p) = rig.host.running() {
        // The keys pressed since the last frame, at the host second the
        // player hears each one's moment of the song.
        let now = (rig.clock.load(Ordering::SeqCst) + STEP) as f64 / 1e9;
        let heard = p.session.stage_clock(HostTime(now)).0;
        while let Some((at, control, pressed)) = edges.pop_front_if(|e| e.0 <= heard) {
            rig.host.feed.borrow_mut().edges.push(RawInput {
                device: DeviceId::Keyboard,
                control,
                pressed,
                host_time: HostTime(now - (heard - at)),
                slot: 0,
            });
        }
        rig.frame(STEP);
        frames += 1;
        assert!(frames < 60 * 300, "the play never ended");
    }
    assert!(edges.is_empty(), "{} edges never pressed", edges.len());
    rig.ui.update(0.05);
    assert_eq!(top(&rig.ui), "results");
    let notes = results_shown(&rig.ui).notes;
    // Back to song select, its reveal over.
    rig.ui.update(3.0);
    for _ in 0..100 {
        if !rig.env.state.borrow().revealing {
            break;
        }
        rig.ui.update(0.1);
    }
    key(&mut rig.ui, "Escape", "Escape");
    rig.ui.update(0.5);
    rig.poll();
    rig.ui.update(1.0);
    // Read back from its file.
    let history = plays.history();
    let newest = history.iter().max_by(|a, b| a.1.time.total_cmp(&b.1.time));
    let id = newest.expect("a play").0.clone();
    let (done, wait) = std::sync::mpsc::channel();
    store.records(vec![id], Box::new(move |r| done.send(r).unwrap()));
    let entry = wait
        .recv()
        .unwrap()
        .unwrap()
        .pop()
        .expect("the play's file");
    (notes, serde_json::from_str(&entry.record).unwrap())
}

#[test]
fn a_plays_presses_are_corrected_from_the_plays_kept() {
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("press-correction-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    // SAFETY: set before any thread of this test reads the environment.
    unsafe { std::env::set_var("DDI_HOME", &home) };
    common::indexes();
    let dir = ddi_desktop::history::plays_dir().expect("the home's plays");
    assert!(dir.starts_with(&home), "{dir:?}");
    let store = FilePlayStore::new(dir);
    let song = ddi_desktop::play::load::read_chart("beatucada").unwrap();
    let chosen = settings(true);
    made_up_history(&store, &song, &chosen, 6);

    // The next launch: the summaries read, the plays themselves not yet.
    let (ui, env) = common::ui::theme("select", common::ui::lowercase(), SIZE, false);
    ddi_l10n::set_advanced(true);
    let plays = Plays::new(Rc::new(store.clone()));
    plays.load(|r| r.unwrap());
    assert_eq!(plays.history().iter().count(), 6);
    let host = Host::new(Rc::default(), Some(plays.clone()));
    let mut rig = Rig::here(SIZE, ui, env, host);
    rig.ui.update(0.5);

    let said = "Keyboard presses were corrected by +12.0 ms, going by your recent plays.";
    let (notes, record) = play(&mut rig, &store, &plays, &song);
    assert!(notes.contains(said), "{notes:?}");
    let [kept] = &record.presses[..] else {
        panic!("{:?}", record.presses);
    };
    assert_eq!(kept.kind, PressKind::Keyboard);
    assert!((kept.by - EARLY).abs() < 2e-4, "{kept:?}");
    assert!(kept.hits >= 50 && kept.mean.abs() < 5e-4, "{kept:?}");

    // Off: the same keys count as they came.
    settings(false);
    let (notes, record) = play(&mut rig, &store, &plays, &song);
    assert!(!notes.contains("corrected"), "{notes:?}");
    assert!(record.presses.is_empty(), "{:?}", record.presses);
    let summaries = plays.history();
    let newest = summaries
        .iter()
        .max_by(|a, b| a.1.time.total_cmp(&b.1.time));
    let worked = newest.unwrap().1.worked.clone().expect("worked");
    assert!((worked.mean + EARLY).abs() < 5e-4, "{}", worked.mean);
    let _ = std::fs::remove_dir_all(&home);
}
