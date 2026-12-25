//! The rough check of a sound output ([`CalMode::Rough`]): its presses,
//! from any key, measured at its end; nothing moved and nothing said while
//! it runs.

use super::*;
use ddi_engine::calibration::rough::{self, Verdict};

/// The host second a run starts at, and the one its first song second is
/// heard at.
const START: f64 = 50.0;
const LATENCY: f64 = 0.02;
const HEARD: f64 = START + START_LOOKAHEAD + LATENCY;

fn session(
    clock: &Clock,
    auto: Option<f64>,
    inputs: FakeInputs,
) -> PlaySession<FakeAudio, FakeInputs> {
    let song = calibration::song(CalMode::Rough);
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, auto.is_some(), None);
    config.calibrate(CalMode::Rough);
    config.auto_bias = auto.unwrap_or_default();
    let audio = FakeAudio::new(clock, LATENCY);
    let length = audio
        .buffer_from_pcm(vec![calibration::click_samples(48_000.0, &song)], 48_000.0)
        .unwrap();
    PlaySession::start(&song, 0, &settings, config, audio, length, inputs).unwrap()
}

fn clicks() -> Vec<f64> {
    let song = calibration::song(CalMode::Rough);
    (song.charts[0].notes.iter())
        .map(|n| song.timing.seconds_at(n.tick))
        .collect()
}

/// A run to its end: its measure, and how long it took.
fn ends(auto: Option<f64>, inputs: impl Fn(&mut FakeInputs)) -> (Measured, f64) {
    let clock: Clock = Rc::new(RefCell::new(START));
    let mut keys = FakeInputs::new(&clock);
    inputs(&mut keys);
    let mut s = session(&clock, auto, keys);
    let offset = s.player.clock().options().audio_offset;
    let Some(SessionEvent::Finished { calibration, .. }) = run(&mut s, &clock, 60.0, 60.0) else {
        panic!("no end");
    };
    assert_eq!(calibration, None, "no converging test's outcome");
    assert_eq!(
        s.player.clock().options().audio_offset,
        offset,
        "moved nothing"
    );
    let took = *clock.borrow() - START;
    (s.rough().unwrap(), took)
}

#[test]
fn a_late_or_early_player_is_measured_at_the_end() {
    for (ms, verdict) in [
        (0.0, Verdict::Fine),
        (30.0, Verdict::Fine),
        (80.0, Verdict::Off),
        (150.0, Verdict::Off),
        (290.0, Verdict::Off),
        (-100.0, Verdict::Off),
        (400.0, Verdict::TooLate),
        (500.0, Verdict::TooLate),
    ] {
        let (m, took) = ends(Some(ms / 1000.0), |_| {});
        assert_eq!(m.verdict, verdict, "{ms}: {m:?}");
        assert!((m.mean * 1000.0 - ms).abs() < 2.0, "{ms}: {m:?}");
        assert!((17.0..21.0).contains(&took), "{ms}: {took}");
    }
}

/// Any key counts, bound to a lane or not, once while it is held.
#[test]
fn any_key_answers_a_click() {
    let codes = ["Space", "KeyQ", "ArrowLeft", "KeyP", "Enter"];
    let (m, _) = ends(None, |keys| {
        for (i, c) in clicks().into_iter().enumerate() {
            let code = codes[i % codes.len()];
            keys.key(HEARD + c + 0.12, code, true);
            keys.key(HEARD + c + 0.14, code, true);
            keys.key(HEARD + c + 0.2, code, false);
        }
    });
    assert_eq!((m.verdict, m.hits), (Verdict::Off, 15), "{m:?}");
    assert!((m.mean - 0.12).abs() < 1e-6, "{m:?}");
}

#[test]
fn no_presses_stop_it_early_and_uneven_ones_are_no_result() {
    let (m, took) = ends(None, |_| {});
    assert_eq!(m.verdict, Verdict::Silent);
    assert!((6.0..8.0).contains(&took), "{took}");
    let (m, _) = ends(None, |keys| {
        for (i, c) in clicks().into_iter().enumerate() {
            let at = HEARD + c + [0.2, -0.15, 0.1, -0.22, 0.02][i % 5];
            keys.key(at, "Space", true);
            keys.key(at + 0.05, "Space", false);
        }
    });
    assert_eq!(m.verdict, Verdict::Uneven, "{m:?}");
}

/// Escape once leaves it at once.
#[test]
fn one_press_of_escape_skips_it() {
    let clock: Clock = Rc::new(RefCell::new(START));
    let mut keys = FakeInputs::new(&clock);
    keys.key(START + 3.0, "Escape", true);
    let mut s = session(&clock, None, keys);
    let end = run(&mut s, &clock, 60.0, 60.0);
    assert!(matches!(end, Some(SessionEvent::Aborted { .. })));
    assert!(*clock.borrow() < START + 3.1);
}

/// The output is read once, as the presses begin to count, and never in a
/// play that is no rough check.
#[test]
fn the_output_is_read_once_as_presses_begin_to_count() {
    let at = HEARD + clicks()[rough::LISTEN] + rough::RANGE;
    let clock: Clock = Rc::new(RefCell::new(START));
    let mut s = session(&clock, Some(0.1), FakeInputs::new(&clock));
    s.audio.output = Some(|now| DeviceFingerprint::new(format!("audio:{now:.3}"), "a test's"));
    let read = |s: &PlaySession<FakeAudio, FakeInputs>| s.counted_on().map(|o| o.id.clone());
    while *clock.borrow() < at {
        assert_eq!((read(&s), s.audio.asked.get()), (None, 0));
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        s.tick(HostTime(now));
    }
    let first = format!("audio:{:.3}", *clock.borrow());
    assert_eq!(read(&s).as_deref(), Some(first.as_str()));
    run(&mut s, &clock, 60.0, 60.0).expect("an end");
    assert_eq!((read(&s), s.audio.asked.get()), (Some(first), 1));

    // One that cannot say is not asked again.
    let clock: Clock = Rc::new(RefCell::new(START));
    let mut s = session(&clock, Some(0.1), FakeInputs::new(&clock));
    run(&mut s, &clock, 60.0, 60.0).expect("an end");
    assert_eq!((read(&s), s.audio.asked.get()), (None, 1));

    // A converging test, of the same kind of chart.
    let clock: Clock = Rc::new(RefCell::new(START));
    let song = calibration::song(CalMode::Audio);
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.calibrate(CalMode::Audio);
    let audio = FakeAudio::new(&clock, LATENCY);
    let mut s = PlaySession::start(
        &song,
        0,
        &settings,
        config,
        audio,
        60.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    run(&mut s, &clock, 60.0, 90.0).expect("an end");
    assert_eq!((read(&s), s.audio.asked.get()), (None, 0));
}

/// Nothing on screen follows the clicks: no note, no word, no count, the
/// beat held; a press alone lights its lane.
#[test]
fn nothing_shown_moves_with_the_beat() {
    let clock: Clock = Rc::new(RefCell::new(START));
    let mut keys = FakeInputs::new(&clock);
    keys.key(START + 4.0, "ArrowLeft", true);
    let mut s = session(&clock, None, keys);
    assert!(s.view.hide_notes);
    let mut lit = 0;
    let at_rest = s.frame(HostTime(START)).receptors;
    for i in 0..600 {
        let now = START + f64::from(i) / 60.0;
        *clock.borrow_mut() = now;
        s.tick(HostTime(now));
        let f = s.frame(HostTime(now));
        assert_eq!((f.beat, f.combo, &f.score), (0.0, 0, &Default::default()));
        assert!(f.judgement.is_none() && !f.failed && f.life == 1.0);
        if f.receptors != at_rest {
            assert!(now >= START + 4.0, "lit at {now} with no press");
            lit += 1;
        }
    }
    assert!(lit > 0, "a press lights up");
}
