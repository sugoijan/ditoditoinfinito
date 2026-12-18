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
