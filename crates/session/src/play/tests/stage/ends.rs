//! A play's ways out and its announcer (review 5, R5A): a quit, a leave
//! and a quit past the last note tell the director `stop` before the
//! sound stops (the study's `end-quit`: the line speaking fades, the
//! lines waiting are dropped, the quit's line is said alone, at once).

use super::*;
use ddi_library::announcer::Line;

/// A voice of `lines`, each one sound of its given length, made as a
/// play's so that its log is kept.
fn long_voice(lines: &[(Line, f64)]) -> crate::announcer::SharedVoice<f64> {
    let mut v = crate::announcer::Voice::default();
    for (i, &(line, len)) in lines.iter().enumerate() {
        v.expect([line]);
        let take = crate::announcer::TakeId::of(
            &format!("en/{}/{i:03}.mp3", line.folder()),
            &(i as u64).to_le_bytes(),
        );
        v.add_take(line, take, len, 0.0);
    }
    v.set_made(crate::announcer::Made::Play {
        id: "bundled:clank".into(),
        choice: "en".into(),
        seed: 0x5eed,
    });
    Rc::new(RefCell::new(v))
}

/// One frame at 60 a second; the play goes on.
fn frame(s: &mut PlaySession<FakeAudio, FakeInputs>, clock: &Clock) {
    *clock.borrow_mut() += 1.0 / 60.0;
    let now = *clock.borrow();
    let (_, event) = s.tick(HostTime(now));
    let over = matches!(
        event,
        Some(
            SessionEvent::Finished { .. }
                | SessionEvent::Aborted { .. }
                | SessionEvent::Interrupted
                | SessionEvent::Restart
                | SessionEvent::SceneOver
        )
    );
    let which = match &event {
        Some(SessionEvent::Finished { .. }) => "finished",
        Some(SessionEvent::Aborted { .. }) => "aborted",
        Some(SessionEvent::Interrupted) => "interrupted",
        Some(SessionEvent::Restart) => "restart",
        Some(SessionEvent::SceneOver) => "scene over",
        _ => "",
    };
    assert!(
        !over,
        "the play ended: {which} at {now}: {:?}",
        s.announcer_trace().entries().collect::<Vec<_>>()
    );
}

/// An autoplayed play of beatucada's Hard chart missing notes from song
/// second 80 to 81 (its combo broken there), on a voice whose combo
/// stopped speaks for six seconds: ticked until that line is said, then
/// 0.3 s more. The session, its clock, and the audio clock then.
fn broken_play(settings: &Settings) -> (PlaySession<FakeAudio, FakeInputs>, Clock) {
    let song = bundled("beatucada");
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(settings, true, None);
    config.seed = 7;
    config.staging = Some(Staging {
        touches: vec![Touch::miss(80.0, 81.0)],
        ..Staging::default()
    });
    let mut s = PlaySession::start(
        &song,
        3,
        settings,
        config,
        FakeAudio::new(&clock, 0.0),
        110.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    s.set_voice(long_voice(&[
        (Line::Ready, 0.6),
        (Line::ComboStopped, 6.0),
        (Line::Comeback, 1.0),
        (Line::Quit, 0.8),
        (Line::Cleared, 1.0),
    ]));
    s.announcer.keep_log();
    let stopped = |s: &PlaySession<FakeAudio, FakeInputs>| {
        s.announcer_trace()
            .spoken()
            .iter()
            .any(|(f, _)| f == "gameplay combo stopped")
    };
    let mut frames = 0;
    while !stopped(&s) {
        frames += 1;
        assert!(frames < 60 * 120, "combo stopped never said");
        frame(&mut s, &clock);
    }
    for _ in 0..18 {
        frame(&mut s, &clock);
    }
    (s, clock)
}

/// M1: a quit while an Urgent line speaks (combo stopped, six seconds)
/// stops it (faded, the director told), and the quit's own line follows
/// at once as the results open, not after the stopped line's voice;
/// nothing else is started after the quit. Its trace says the stop.
#[test]
fn a_quit_stops_what_speaks_and_its_line_follows_at_once() {
    // ITG's: its misses break the combo.
    let settings = Settings {
        announcer: Some("voice".into()),
        ruleset: "itg".into(),
        ..Settings::default()
    };
    let (mut s, clock) = broken_play(&settings);
    let quit_at = s.audio().now().context_time;
    s.leave();
    let event = run(&mut s, &clock, 60.0, 5.0);
    assert!(
        matches!(event, Some(SessionEvent::Aborted { .. })),
        "no quit"
    );
    let after: Vec<(String, f64)> = s
        .announcer_trace()
        .spoken()
        .into_iter()
        .filter(|(_, at)| *at >= quit_at)
        .collect();
    assert_eq!(after.len(), 1, "{after:?}");
    assert_eq!(after[0].0, "evaluation quit");
    assert!(
        after[0].1 - quit_at < 0.2,
        "the quit's line waited: {} after the quit",
        after[0].1 - quit_at
    );
    let stopped = s
        .announcer_trace()
        .entries()
        .any(|e| e.kind == "stop" && e.at >= quit_at - 0.05);
    assert!(stopped, "the director was not told");
    // Its log keeps the stop's cut of combo stopped.
    let log = s.announcer_log().expect("a log");
    let cut = log
        .lines
        .iter()
        .find(|l| l.line == "gameplay combo stopped")
        .and_then(|l| l.cut);
    assert!(cut.is_some(), "{:?}", log.lines);
}

/// The voice's sound of `length` seconds started last in `calls`: its id.
fn voiced_id(calls: &[String], length: f64) -> Option<String> {
    let start = format!("play_voice {length:?} at ");
    calls
        .iter()
        .rev()
        .find(|c| c.contains(&start))
        .and_then(|c| c.rsplit("-> ").next())
        .map(str::to_string)
}

/// M4: Settings opened over the results once their grade landed (on
/// desktop an overlay, the results' sound lingering): the line said is
/// faded and the cheer after it stopped before it begins (the study's
/// `covered-after-landing`).
#[test]
fn settings_over_the_results_after_the_landing_stops_their_lines() {
    use crate::announcer::Landed;
    use ddi_library::announcer::Grade;
    let settings = Settings {
        announcer: Some("voice".into()),
        ruleset: "itg".into(),
        ..Settings::default()
    };
    let song = bundled("beatucada");
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.results_line_waits = true;
    let mut s = PlaySession::start(
        &song,
        3,
        &settings,
        config,
        FakeAudio::new(&clock, 0.0),
        110.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    s.set_voice(long_voice(&[
        (Line::Grade(Grade::Aaaa), 2.0),
        (Line::Cheer, 1.5),
    ]));
    run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
    *clock.borrow_mut() += 2.5;
    s.say_results_line_landed(Landed::Revealed);
    let calls = s.audio().calls.clone();
    let grade = voiced_id(&calls, 2.0).expect("the grade's line");
    let cheer = voiced_id(&calls, 1.5).expect("the cheer, after it");
    *clock.borrow_mut() += 0.3;
    s.say_results_line_landed(Landed::Covered);
    let after = &s.audio().calls[calls.len()..];
    for id in [&grade, &cheer] {
        assert!(
            after.iter().any(|c| c.contains(&format!("stop {id} over"))),
            "{id} not stopped: {after:?}"
        );
    }
    assert!(!after.iter().any(|c| c.contains("play_voice")), "{after:?}");
}
