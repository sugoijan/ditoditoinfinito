//! What ends the voice (review 5, R5A): a quit's stop, a press that
//! skips the reveal, Settings opened over the results; and the play's end
//! run on ahead of the results' lines ([`Announcer::flush`]).

use super::*;

/// M1: combo stopped (Urgent) speaking and the comeback waiting behind
/// it, the play quit: the stop fades combo stopped and drops the
/// comeback, so the play's end (its flush) starts nothing, and the quit's
/// own line is said at once on the results, not after the stopped
/// line's voice.
#[test]
fn a_quit_stops_the_voice_and_its_line_is_said_at_once() {
    let lines = [
        (Line::ComboStopped, 1.5),
        (Line::Comeback, 1.0),
        (Line::Quit, 0.8),
    ];
    let mut audio = Fake::default();
    let mut a = announcer(&lines, 0.0, None);
    let t0 = TIMING.at(3.0);
    assert!(a.say(&mut audio, &[Line::ComboStopped], t0, t0));
    assert!(a.say(&mut audio, &[Line::Comeback], t0 + 0.1, t0 + 0.1));
    assert_eq!(audio.voiced.len(), 1, "{:?}", audio.voiced);
    assert!(a.director.has_waiting(), "the comeback waits");
    let quit_at = t0 + 0.2;
    a.stop(&mut audio, quit_at);
    audio.stop_all();
    a.flush(&mut audio);
    assert_eq!(
        audio.voiced.len(),
        1,
        "started after the quit: {:?}",
        audio.voiced
    );
    assert!(
        audio.stopped.iter().any(|&(id, _)| id == 1),
        "combo stopped not faded: {:?}",
        audio.stopped
    );
    let sm5 = presets::sm5().grades;
    let quit = Ending {
        quit: true,
        ..ending("AA", FullCombo::None, 0.5)
    };
    a.results(&mut audio, quit_at + 0.05, &quit, &sm5, false);
    assert_eq!(audio.voiced.len(), 2, "{:?}", audio.voiced);
    let (len, at, _) = audio.voiced[1];
    assert_eq!(len, 0.8, "the quit's line");
    assert!(
        (at - (quit_at + 0.05 + LEAD)).abs() < 1e-9,
        "said at once, not after the stopped line's voice: {at}"
    );
}

/// The play's end of a ruleset other than DDI (the full combo's line,
/// then cleared once its voice ends) run on ahead as the play ends
/// ([`Announcer::flush`], `PlaySession::ended`): both are started, cleared
/// for the full combo's voiced end. The audio clock of the full combo's
/// start, and the announcer.
fn ended_ahead(full_combo: f64, cleared: f64, audio: &mut Fake) -> (f64, Announcer<f64>) {
    let lines = [
        (Line::FullCombo, full_combo),
        (Line::Cleared, cleared),
        (Line::Grade(ddi_library::announcer::Grade::Aa), 1.0),
    ];
    let mut a = announcer(&lines, 0.0, None);
    run(&mut a, audio, 0.0, 0.1, |m| {
        m.ended = true;
        m.full_combo = FullCombo::FC;
    });
    a.flush(audio);
    assert_eq!(audio.voiced.len(), 2, "{:?}", audio.voiced);
    let (_, fc_at, _) = audio.voiced[0];
    let (_, cleared_at, _) = audio.voiced[1];
    assert!((cleared_at - fc_at - full_combo).abs() < 1e-9);
    (fc_at, a)
}

/// M2: a press skips the reveal while the full combo's line still
/// sounds, cleared started ahead behind it: the skip ends both (the
/// line sounding faded, cleared stopped before it begins), and the
/// grade's line (O18: the first) never sounds over either.
#[test]
fn a_skip_after_the_end_ran_on_ends_every_line_started() {
    let mut audio = Fake::default();
    let (fc_at, mut a) = ended_ahead(2.0, 1.0, &mut audio);
    let now = fc_at + 0.5;
    let sm5 = presets::sm5().grades;
    a.results_landed(
        &mut audio,
        now,
        &ending("AA", FullCombo::FC, 0.95),
        &sm5,
        false,
        Landed::Skipped,
    );
    for id in [1, 2] {
        assert!(
            audio.stopped.iter().any(|&(s, _)| s == id),
            "sound {id} not stopped: {:?}",
            audio.stopped
        );
    }
    assert_eq!(
        audio.voiced.len(),
        3,
        "the grade's line: {:?}",
        audio.voiced
    );
    let (_, grade_at, _) = audio.voiced[2];
    assert!(grade_at >= now, "{grade_at}");
    // The trace: the full combo's line cut by the skip, cleared cut before
    // it began; nothing is speaking past the skip's fade but the grade's.
    let fade = rules().stop.fade;
    let speaking = a.speaking_at(now + fade + 0.01).map(|s| s.line);
    assert_eq!(
        speaking.as_deref(),
        (grade_at <= now + fade + 0.01).then_some("evaluation aa"),
    );
    assert!(
        a.speaking_at(fc_at + 2.5)
            .is_none_or(|s| s.line == "evaluation aa")
    );
}

/// M2's sibling (D2 and O17): the grade lands while the end lines,
/// started ahead, have more than the bound left (the full combo's line
/// sounding, cleared after it): the grade's line cuts them, both, never
/// starting over the full combo's voice.
#[test]
fn a_grade_cutting_the_end_lines_started_ahead_cuts_them_all() {
    let mut audio = Fake::default();
    let (fc_at, mut a) = ended_ahead(2.5, 2.0, &mut audio);
    let now = fc_at + 0.5;
    let sm5 = presets::sm5().grades;
    a.results(
        &mut audio,
        now,
        &ending("AA", FullCombo::FC, 0.95),
        &sm5,
        false,
    );
    for id in [1, 2] {
        assert!(
            audio.stopped.iter().any(|&(s, _)| s == id),
            "sound {id} not cut: {:?}",
            audio.stopped
        );
    }
    assert_eq!(
        audio.voiced.len(),
        3,
        "the grade's line: {:?}",
        audio.voiced
    );
}

/// D2 and O17, as today: the end lines started ahead with less than the
/// bound left, the grade's line waits for cleared's end.
#[test]
fn a_grade_landing_waits_for_the_end_lines_started_ahead() {
    let mut audio = Fake::default();
    let (fc_at, mut a) = ended_ahead(1.0, 1.0, &mut audio);
    let now = fc_at + 0.2;
    let sm5 = presets::sm5().grades;
    a.results(
        &mut audio,
        now,
        &ending("AA", FullCombo::FC, 0.95),
        &sm5,
        false,
    );
    assert!(audio.stopped.is_empty(), "{:?}", audio.stopped);
    assert_eq!(audio.voiced.len(), 3, "{:?}", audio.voiced);
    let (_, grade_at, _) = audio.voiced[2];
    assert!((grade_at - (fc_at + 2.0)).abs() < 1e-9, "{grade_at}");
}
