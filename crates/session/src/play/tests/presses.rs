//! The press correction (`play/presses.rs`): off, a play is what its
//! inputs alone make it; on, each press is judged its kind's correction
//! later, whatever the frames, and the play kept, judged again and
//! replayed is the same play.

use super::*;
use ddi_ui::state::history::KeptPress;
use ddi_ui::state::presses::{Corrections, PressKind};

/// The chart played (beatucada's), the host second a play starts at, the
/// sound's latency and the host second the song's start is heard at.
const CHART: usize = 1;
const START: f64 = 50.0;
const LATENCY: f64 = 0.02;
const HEARD: f64 = START + START_LOOKAHEAD + LATENCY;
const PAD: &str = "Test pad (STANDARD GAMEPAD)";

fn ms(x: f64) -> f64 {
    x / 1000.0
}

/// Every note's press and release as the autoplayer times them.
fn script(song: &Song, settings: &Settings) -> Vec<Press> {
    let rules = settings.ruleset_for(&song.charts[CHART]);
    let player = Player::new(song, CHART, rules, PlayOptions::default());
    ddi_engine::autoplay::script(player.judge().notes(), 0.0)
}

/// The control of each lane on the keyboard and on the test pad.
fn controls(song: &Song, settings: &Settings) -> (Vec<String>, Vec<String>, ConnectedPad) {
    let pad = ConnectedPad {
        vendor_product: None,
        id: PAD.into(),
        index: 0,
        standard: true,
    };
    let layout = song.layout_of(&song.charts[CHART]).unwrap();
    let bindings = play_bindings(&settings.controls, &layout, std::slice::from_ref(&pad));
    let of = |lane: u8, on_pad: bool| {
        bindings
            .controls_of(lane)
            .find(|(d, _)| matches!(d, BindingDevice::Gamepad(_)) == on_pad)
            .map(|(_, c)| c.to_string())
            .unwrap()
    };
    let lanes = 0..layout.lanes.len() as u8;
    (
        lanes.clone().map(|l| of(l, false)).collect(),
        lanes.map(|l| of(l, true)).collect(),
        pad,
    )
}

/// The inputs of a play: each press of the script `off(kind)` seconds
/// late, on the device `kind(lane)` says, up to song second `until`.
fn pressed(
    song: &Song,
    settings: &Settings,
    clock: &Clock,
    kind: impl Fn(u8) -> PressKind,
    off: impl Fn(PressKind) -> f64,
    until: f64,
) -> FakeInputs {
    let (keys, buttons, pad) = controls(song, settings);
    let mut inputs = FakeInputs::new(clock);
    inputs.pads.push(pad);
    for p in script(song, settings).iter().filter(|p| p.press < until) {
        let kind = kind(p.lane);
        for (at, down) in [(p.press, true), (p.release, false)] {
            let at = HEARD + at + off(kind);
            match kind {
                PressKind::Keyboard => inputs.key(at, &keys[usize::from(p.lane)], down),
                _ => inputs.press_test_pad(HostTime(at), &buttons[usize::from(p.lane)], down),
            }
        }
    }
    inputs
}

fn start(
    song: &Song,
    settings: &Settings,
    clock: &Clock,
    inputs: FakeInputs,
    setup: impl FnOnce(&mut SessionConfig),
) -> PlaySession<FakeAudio, FakeInputs> {
    let mut config = SessionConfig::from_settings(settings, false, None);
    setup(&mut config);
    let audio = FakeAudio::new(clock, LATENCY);
    PlaySession::start(song, CHART, settings, config, audio, 110.0, inputs).unwrap()
}

/// A play to its end at `fps` with `presses`: what it came to and keeps.
fn played(
    song: &Song,
    settings: &Settings,
    presses: Option<Corrections>,
    fps: f64,
    kind: impl Fn(u8) -> PressKind,
    off: impl Fn(PressKind) -> f64,
) -> (Box<Results>, Box<PlayFacts>) {
    let clock: Clock = Rc::new(RefCell::new(START));
    let inputs = pressed(song, settings, &clock, kind, off, f64::INFINITY);
    let mut s = start(song, settings, &clock, inputs, |c| c.presses = presses);
    match run(&mut s, &clock, fps, 200.0) {
        Some(SessionEvent::Finished { results, facts, .. }) => (results, facts),
        _ => panic!("no end"),
    }
}

/// The offsets of the taps hit, seconds.
fn offsets(r: &Results) -> Vec<f64> {
    r.timeline
        .iter()
        .filter_map(|j| match j.kind {
            JudgeEventKind::Tap(t, delta) if !t.is_miss() => Some(delta),
            _ => None,
        })
        .collect()
}

fn on(keyboard: f64, pad: f64) -> Option<Corrections> {
    Some(Corrections::new(|k| match k {
        PressKind::Keyboard => keyboard,
        PressKind::Pad => pad,
        PressKind::Touch => 0.0,
    }))
}

/// The play kept, judged again from its log and watched: the same each
/// time.
fn same_again(song: &Song, results: &Results, facts: &PlayFacts) {
    let replay = kept("beatucada", song, CHART, results, facts, false);
    assert_eq!(replay.record.presses, facts.presses);
    let offline = replay.results(song).unwrap();
    assert_eq!(without_late(&offline), without_late(results));
    let clock: Clock = Rc::new(RefCell::new(9.0));
    let (s, event) = watch(&replay, song, 75.0, 0.004, 0.006, None, &clock);
    assert!(s.kept_presses().is_empty(), "a replay corrects nothing");
    let watched = match event {
        Some(SessionEvent::Finished { results, .. } | SessionEvent::Aborted { results, .. }) => {
            results
        }
        _ => panic!("no end"),
    };
    assert_eq!(without_late(&watched), without_late(results));
    let check = replay.check(&watched, &offline);
    assert!(check.matches && check.with_record, "{check:?}");
}

/// Off, a play's log is its presses at the times they came, its judgments
/// those the engine alone gives them, and its record, its settings and its
/// log say nothing of the correction.
#[test]
fn off_a_play_is_what_its_presses_alone_make_it() {
    let cap = ddi_log::testing::capture("trace");
    let song = bundled("beatucada");
    let settings = Settings::default();
    assert_eq!(
        SessionConfig::from_settings(&settings, false, None).presses,
        None
    );
    let off = ms(-9.0);
    let (results, facts) = played(
        &song,
        &settings,
        None,
        60.0,
        |_| PressKind::Keyboard,
        |_| off,
    );
    // The presses as made, and the engine's judge on them alone.
    let mut made: Vec<(f64, u8, bool)> = script(&song, &settings)
        .iter()
        .flat_map(|p| {
            [
                (p.press + off, p.lane, true),
                (p.release + off, p.lane, false),
            ]
        })
        .collect();
    let in_order = |a: &(f64, u8, bool), b: &(f64, u8, bool)| {
        let us = |t: f64| (t * 1e5).round();
        us(a.0).total_cmp(&us(b.0)).then(a.1.cmp(&b.1))
    };
    made.sort_by(in_order);
    let mut log: Vec<_> = facts
        .log
        .inputs
        .iter()
        .map(|i| (i.time, i.lane, i.pressed))
        .collect();
    log.sort_by(in_order);
    assert_eq!(log.len(), made.len());
    for (a, b) in log.iter().zip(&made) {
        assert!(
            (a.0 - b.0).abs() < 3e-6 && (a.1, a.2) == (b.1, b.2),
            "{a:?} {b:?}"
        );
    }
    assert_eq!(results.late_edges, 0);
    assert!((results.mean_delta - off).abs() < 3e-6);
    assert!(facts.presses.is_empty());
    let record = kept("beatucada", &song, CHART, &results, &facts, false).record;
    let text = serde_json::to_string(&record).unwrap();
    assert!(!text.contains("press"), "{text}");
    let settings = serde_json::to_string(&settings).unwrap();
    assert!(!settings.contains("press_correction"));
    let said: Vec<_> = cap
        .records()
        .into_iter()
        .filter(|r| r.message.contains("presses"))
        .collect();
    assert!(said.is_empty(), "{said:?}");
}

/// On, a press 9 ms early with a correction of 9 ms is judged on time, at
/// any frame rate; the play keeps the correction and where the presses
/// sat; the clock's offsets are the same; and it is the same play judged
/// again and replayed.
#[test]
fn a_press_is_judged_its_correction_later() {
    let song = bundled("beatucada");
    let settings = Settings::default();
    for (early, fps) in [(9.0, 60.0), (30.0, 144.0), (-30.0, 60.0), (-30.0, 37.0)] {
        let by = ms(early);
        let (results, facts) = played(
            &song,
            &settings,
            on(by, 0.0),
            fps,
            |_| PressKind::Keyboard,
            |_| -by,
        );
        let offsets = offsets(&results);
        assert!(
            offsets.len() > 30 && offsets.iter().all(|d| d.abs() < 3e-6),
            "{early}"
        );
        assert_eq!(
            (results.tally.taps[5], results.late_edges),
            (0, 0),
            "{early}"
        );
        let [k] = &facts.presses[..] else {
            panic!("{:?}", facts.presses);
        };
        assert_eq!(
            (k.kind, k.by, k.hits),
            (PressKind::Keyboard, by, results.hits)
        );
        assert!((k.mean - results.mean_delta).abs() < 1e-6);
        let plain = SessionConfig::from_settings(&settings, false, None)
            .options
            .clock;
        assert_eq!(facts.options.clock, plain);
        same_again(&song, &results, &facts);
    }
}

/// Two kinds in one play, each corrected by its own: every press on time
/// in jumps of both, each kind's center kept apart. With nothing to
/// correct yet the centers are kept all the same.
#[test]
fn each_kind_is_corrected_by_its_own() {
    let song = bundled("beatucada");
    let settings = Settings::default();
    let hands = |lane: u8| match lane {
        0 | 1 => PressKind::Keyboard,
        _ => PressKind::Pad,
    };
    let off = |k| {
        if k == PressKind::Keyboard {
            ms(-20.0)
        } else {
            ms(15.0)
        }
    };
    let (results, facts) = played(&song, &settings, on(ms(20.0), ms(-15.0)), 60.0, hands, off);
    assert!(offsets(&results).iter().all(|d| d.abs() < 3e-6));
    assert_eq!((results.tally.taps[5], results.late_edges), (0, 0));
    let kinds = |p: &[KeptPress]| p.iter().map(|p| p.kind).collect::<Vec<_>>();
    assert_eq!(kinds(&facts.presses), [PressKind::Keyboard, PressKind::Pad]);
    assert_eq!(
        facts.presses.iter().map(|p| p.hits).sum::<u32>(),
        results.hits
    );
    same_again(&song, &results, &facts);

    let none = Some(Corrections::default());
    let (results, facts) = played(&song, &settings, none, 60.0, hands, off);
    let (plain, _) = played(&song, &settings, None, 60.0, hands, off);
    assert_eq!(results, plain);
    let means: Vec<f64> = facts.presses.iter().map(|p| p.mean).collect();
    assert!(
        (means[0] - ms(-20.0)).abs() < 3e-6 && (means[1] - ms(15.0)).abs() < 3e-6,
        "{means:?}"
    );
    assert!(facts.presses.iter().all(|p| p.by == 0.0));
}

/// Presses of a keyboard corrected by `key` seconds, then a pad's by `pad`,
/// on nothing but the times given (host seconds after [`FIRST`], a frame's
/// at 60 a second), the keyboard's on lane 0 and the pad's on the last.
/// How late each was judged against its corrected time, the keyboard's
/// first, and every song second the play was judged to, in order.
const FIRST: f64 = START + 2.0;
fn joined(key: f64, pad: f64, keys: &[f64], pads: &[f64]) -> ([Vec<f64>; 2], Vec<f64>) {
    let song = bundled("beatucada");
    let settings = Settings::default();
    let (lane_keys, buttons, test_pad) = controls(&song, &settings);
    let clock: Clock = Rc::new(RefCell::new(START));
    let mut inputs = FakeInputs::new(&clock);
    inputs.pads.push(test_pad);
    for (i, &at) in keys.iter().enumerate() {
        inputs.key(FIRST + at, &lane_keys[0], i % 2 == 0);
    }
    let last = buttons.len() - 1;
    for (i, &at) in pads.iter().enumerate() {
        inputs.press_test_pad(HostTime(FIRST + at), &buttons[last], i % 2 == 0);
    }
    let mut s = start(&song, &settings, &clock, inputs, |c| {
        c.presses = on(key, pad)
    });
    let to = Rc::new(RefCell::new(Vec::new()));
    let seen = to.clone();
    s.announcer.observe = Some(Box::new(move |_, _, t| seen.borrow_mut().push(t)));
    while *clock.borrow() < FIRST + 3.0 {
        *clock.borrow_mut() += 1.0 / 60.0;
        s.tick(HostTime(*clock.borrow()));
    }
    let late = |lane: usize, by: f64, came: &[f64]| -> Vec<f64> {
        let judged: Vec<f64> = (s.player.log().inputs.iter())
            .filter(|i| usize::from(i.lane) == lane)
            .map(|i| i.time)
            .collect();
        assert_eq!(judged.len(), came.len(), "each edge judged once");
        (judged.iter().zip(came))
            .map(|(at, came)| at - (FIRST - HEARD + came + by))
            .collect()
    };
    let late = [late(0, key, keys), late(last, pad, pads)];
    let to = to.borrow().clone();
    (late, to)
}

/// The kind that joins a play with the lesser correction may find it
/// judged past its presses' corrected times: they count at the time judged
/// then. At most by the corrections' difference less the time since the
/// other kind's last edge; with none so near, by the difference less the
/// judge's lag. So 60 ms at the most, and nothing where the kinds lie no
/// further apart than the lag and are not pressed together. No edge is
/// judged twice or lost, and none of the kind that was there is late.
#[test]
fn a_kind_that_joins_is_judged_late_by_the_corrections_difference_at_most() {
    let lag = ddi_engine::player::JUDGE_LAG;
    // Just before a frame, so that the next edge is in a later one.
    let key_at = 59.99 / 60.0;
    let mut most: f64 = 0.0;
    for (key, pad) in [(30.0, -30.0), (20.0, -20.0), (15.0, -15.0), (10.0, 0.0)] {
        let (key, pad) = (ms(key), ms(pad));
        let gap = key - pad;
        for after in [1.0, 5.0, 16.0, 25.0, 40.0, 55.0, 70.0, 200.0].map(ms) {
            let since = [after, after + 0.01, after + 0.1, after + 0.2];
            let ([keys, pads], _) = joined(
                key,
                pad,
                &[0.2, 0.3, key_at, key_at + 0.3],
                &since.map(|s| key_at + s),
            );
            assert!(keys.iter().all(|l| l.abs() < 3e-6), "{keys:?}");
            for (since, late) in since.into_iter().zip(&pads) {
                let by_key = (gap - since).max(0.0);
                let by_time = (gap - lag).max(0.0);
                let what = format!("{gap} {after} {since}: {pads:?}");
                assert!(*late > by_key - 3e-6, "{what}");
                assert!(*late < by_key.max(by_time) + 3e-6, "{what}");
            }
            // On time from a gap after the key press and its own first.
            assert!(pads[2..].iter().all(|l| l.abs() < 3e-6), "{pads:?}");
            most = most.max(pads[0]);
        }
    }
    assert!((most - ms(59.0)).abs() < 3e-6, "{most}");
    // The kind that joins with the greater correction is never late.
    for after in [1.0, 16.0, 40.0].map(ms) {
        let (late, _) = joined(ms(-30.0), ms(30.0), &[0.2, key_at], &[key_at + after]);
        assert!(late.iter().flatten().all(|l| l.abs() < 3e-6), "{late:?}");
    }
}

/// The time a play is judged to never goes back, where a kind joins with a
/// lesser correction too.
#[test]
fn a_kind_that_joins_never_takes_the_judged_time_back() {
    let key_at = 59.99 / 60.0;
    let (_, to) = joined(ms(30.0), ms(-30.0), &[key_at], &[key_at + 0.005]);
    let back: Vec<_> = to.windows(2).filter(|w| w[0] > w[1]).collect();
    assert!(to.len() > 100 && back.is_empty(), "{back:?}");
}

/// A quit as a kind joins comes no earlier than the last press judged, so
/// the play kept has every press it was judged by and replays the same.
#[test]
fn a_quit_as_a_kind_joins_replays_the_same() {
    let song = bundled("beatucada");
    let settings = Settings::default();
    let clock: Clock = Rc::new(RefCell::new(START));
    let (_, buttons, _) = controls(&song, &settings);
    let press = script(&song, &settings)[20].press;
    let by = ms(30.0);
    let mut inputs = pressed(
        &song,
        &settings,
        &clock,
        |_| PressKind::Keyboard,
        |_| -by,
        press + 0.001,
    );
    let key = HEARD + press - by;
    inputs.queued.retain(|r| r.host_time.0 <= key);
    inputs.press_test_pad(HostTime(key + 0.02), &buttons[0], true);
    for (at, down) in [(key - 0.2, true), (key - 0.1, false), (key + 0.021, true)] {
        inputs.key(at, "Escape", down);
    }
    let mut s = start(&song, &settings, &clock, inputs, |c| {
        c.presses = on(by, -by)
    });
    let Some(SessionEvent::Aborted { results, facts }) = run(&mut s, &clock, 60.0, 200.0) else {
        panic!("not quit");
    };
    let last = facts.log.inputs.last().unwrap().time;
    assert!(facts.log.end.unwrap() >= last, "{:?} {last}", facts.log.end);
    same_again(&song, &results, &facts);
}

/// A lane held by one kind and let go by another: its edges stay in the
/// order they came, whatever each kind's correction.
#[test]
fn a_lane_passed_between_kinds_keeps_its_order() {
    let mut p = super::super::presses::Presses::new(on(ms(30.0), ms(-30.0)).unwrap(), 4);
    let edge = |pressed, at| InputEvent {
        lane: 0,
        pressed,
        host_time: HostTime(at),
    };
    let pad = DeviceId::Gamepad(PAD.into());
    p.take(edge(true, 1.0), &DeviceId::Keyboard);
    p.take(edge(false, 1.01), &pad);
    p.take(edge(true, 1.02), &pad);
    p.take(edge(false, 1.2), &pad);
    let mut out = Vec::new();
    while let Some((kind, ev)) = p.due(2.0) {
        out.push((kind, ev.pressed, (ev.host_time.0 * 1000.0).round()));
    }
    let (k, pad) = (Some(PressKind::Keyboard), Some(PressKind::Pad));
    let want = [
        (k, true, 1030.0),
        (k, false, 1040.0),
        (pad, true, 1040.0),
        (pad, false, 1170.0),
    ];
    assert_eq!(out, want);
}

/// A quit right after a press moved later: the replay quits after it too.
#[test]
fn a_quit_just_after_a_corrected_press_replays_the_same() {
    let song = bundled("beatucada");
    let settings = Settings::default();
    let clock: Clock = Rc::new(RefCell::new(START));
    let press = script(&song, &settings)[20].press;
    let by = ms(30.0);
    let mut inputs = pressed(
        &song,
        &settings,
        &clock,
        |_| PressKind::Keyboard,
        |_| -by,
        press + 0.001,
    );
    let quit = HEARD + press - by + 0.004;
    inputs.queued.retain(|r| r.host_time.0 <= quit);
    for (at, down) in [(quit - 0.2, true), (quit - 0.1, false), (quit, true)] {
        inputs.key(at, "Escape", down);
    }
    let mut s = start(&song, &settings, &clock, inputs, |c| {
        c.presses = on(by, 0.0)
    });
    let Some(SessionEvent::Aborted { results, facts }) = run(&mut s, &clock, 60.0, 200.0) else {
        panic!("not quit");
    };
    let last = facts.log.inputs.last().unwrap().time;
    assert!((last - press).abs() < 3e-6 && facts.log.end.unwrap() >= last);
    same_again(&song, &results, &facts);
}

/// What is drawn follows the clock alone: before anything is judged, the
/// frames are the same with and without a correction.
#[test]
fn a_correction_moves_nothing_drawn() {
    let song = bundled("beatucada");
    let settings = Settings::default();
    let clock: Clock = Rc::new(RefCell::new(START));
    let first = script(&song, &settings)[0].press;
    let session = |presses| {
        start(&song, &settings, &clock, FakeInputs::new(&clock), |c| {
            c.presses = presses
        })
    };
    let (mut plain, mut moved) = (session(None), session(on(ms(30.0), ms(-30.0))));
    while *clock.borrow() < HEARD + first {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = HostTime(*clock.borrow());
        plain.tick(now);
        moved.tick(now);
        assert_eq!(
            format!("{:?}", plain.frame(now)),
            format!("{:?}", moved.frame(now))
        );
    }
}

/// Only a song someone plays for themselves is corrected, whatever the
/// session is given: not autoplay, calibration, a playtest or a stage.
#[test]
fn no_other_play_is_corrected() {
    let song = bundled("beatucada");
    let settings = Settings::default();
    let clock: Clock = Rc::new(RefCell::new(START));
    type Setup = fn(&mut SessionConfig);
    let cases: [(&str, bool, Setup); 5] = [
        ("a play", true, |_| {}),
        ("autoplay", false, |c| c.auto = true),
        ("calibration", false, |c| c.calibrate(CalMode::Combined)),
        ("a playtest", false, |c| c.start = Some(5.0)),
        ("a seat", false, |c| c.seat = Some(PlayLog::default())),
    ];
    for (name, corrected, setup) in cases {
        let s = start(&song, &settings, &clock, FakeInputs::new(&clock), |c| {
            c.presses = on(ms(9.0), 0.0);
            setup(c);
        });
        assert_eq!(s.presses.is_some(), corrected, "{name}");
    }
}

/// The corrections in effect are told once, as the play starts, by kind
/// alone.
#[test]
fn a_play_says_its_corrections_once() {
    let cap = ddi_log::testing::capture("debug");
    let song = bundled("beatucada");
    let settings = Settings::default();
    played(
        &song,
        &settings,
        on(ms(9.04), 0.0),
        60.0,
        |_| PressKind::Pad,
        |_| 0.0,
    );
    let said: Vec<_> = play_records(&cap)
        .into_iter()
        .filter(|r| r.message == "presses corrected from earlier plays")
        .collect();
    let [r] = &said[..] else {
        panic!("{said:?}");
    };
    assert_eq!(r.level, ddi_log::Level::Debug);
    assert!(r.field("keyboard_ms").is_some());
    assert!(r.field("pad_ms").is_none() && r.field("touch_ms").is_none());
    assert!(!format!("{r:?}").contains(PAD));
}
