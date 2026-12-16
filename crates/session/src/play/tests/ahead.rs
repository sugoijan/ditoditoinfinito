//! The chart ahead of a play (round S2d, plan `announcer-revamp`): the
//! time the announcer expects the next milestone at, read once from a
//! perfect play of the chart by its own rules, is the time a perfect play
//! raises it, under DDI and a StepMania preset, at the song's rate and
//! others; the play's end line as expected.

use super::*;
use crate::announcer::{Made, SharedVoice, TakeId};
use ddi_library::announcer::Line;

/// A voice of every line a play says and counts of its own (20, 64,
/// 150), each a second long.
fn voice() -> SharedVoice<f64> {
    let mut v = crate::announcer::Voice::default();
    for line in Line::all()
        .into_iter()
        .filter(|l| crate::announcer::speaks(*l))
        .chain([Line::Combo(20), Line::Combo(64), Line::Combo(150)])
    {
        v.expect([line]);
        let path = format!("{}/take.ogg", line.folder());
        v.add_take(line, TakeId::of(&path, path.as_bytes()), 1.0, 0.0);
    }
    v.set_made(Made::Play {
        id: "bundled:voice".into(),
        choice: "en".into(),
        seed: 7,
    });
    Rc::new(RefCell::new(v))
}

/// Each milestone line raised, when, and when it was expected.
type Raised = Vec<(String, f64, f64)>;

/// Each milestone raised in an autoplayed (perfect) play of beatucada's
/// Hard chart under `ruleset` at `rate`, with the time the announcer
/// expected it at; and the play's end line's, with its.
fn expected_and_raised(ruleset: &str, rate: f64) -> (Raised, (f64, f64)) {
    let song = bundled("beatucada");
    let settings = Settings {
        announcer: Some("voice".into()),
        ruleset: ruleset.into(),
        ..Settings::default()
    };
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.seed = 7;
    config.options.clock.rate = rate;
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
    s.set_voice(voice());
    run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
    let trace: Vec<_> = s.announcer_trace().entries().cloned().collect();
    // The milestone expected when each was raised: the last marker of a
    // frame before (the milestone's own frame expects the next).
    let expected = |subject: u32, at: f64| {
        trace
            .iter()
            .rfind(|e| e.kind == "expected" && e.subject == Some(subject) && e.at < at)
            .and_then(|e| e.until)
            .unwrap_or(f64::NAN)
    };
    let milestones: Vec<(String, f64, f64)> = trace
        .iter()
        .filter(|e| e.kind.ends_with(" combo") && e.kind.starts_with("gameplay "))
        .map(|e| {
            (
                e.kind.clone(),
                e.at + crate::announcer::LEAD,
                expected(0, e.at),
            )
        })
        .collect();
    let end = trace
        .iter()
        .find(|e| e.kind == "gameplay cleared" || e.kind.starts_with("gameplay full combo"))
        .map(|e| (e.at + crate::announcer::LEAD, expected(1, e.at)))
        .expect("an end line");
    (milestones, end)
}

/// A frame at 60 a second.
const FRAME: f64 = 1.0 / 60.0;

#[test]
fn a_milestone_comes_when_it_was_expected() {
    for (ruleset, rate) in [("ddi", 1.0), ("itg", 1.0), ("ddi", 1.5), ("itg", 0.8)] {
        let (milestones, (end, end_expected)) = expected_and_raised(ruleset, rate);
        // 20, 64 and 100 at least.
        assert!(milestones.len() >= 3, "{ruleset} {rate}: {milestones:?}");
        for (line, raised, expected) in &milestones {
            // Raised at the first frame at or after the note's judgment.
            assert!(
                *raised >= expected - 1e-6 && *raised < expected + FRAME + 1e-6,
                "{ruleset} {rate}: {line} raised at {raised}, expected at {expected}"
            );
        }
        // The end as the frame's judged time (less the rules' judge
        // offset) passes the last note's end: a few frames after it, no
        // sooner.
        assert!(
            end >= end_expected - 1e-6 && end < end_expected + 4.0 * FRAME,
            "{ruleset} {rate}: the end line at {end}, expected at {end_expected}"
        );
    }
}

/// What reading the chart ahead costs as a play starts (two perfect plays
/// of its chart), by hand, never asserted on.
/// `cargo test -p ddi-session --release --lib ahead_cost -- --ignored --nocapture`
#[test]
#[ignore = "a measurement, by hand"]
fn ahead_cost() {
    let song = bundled("beatucada");
    let settings = Settings::default();
    for chart in 0..song.charts.len() {
        let (rules, options) = SessionConfig::from_settings(&settings, true, None)
            .player_spec(&song, chart, &settings)
            .unwrap();
        let began = std::time::Instant::now();
        let ahead = crate::announcer::ahead::Ahead::of(
            &song,
            chart,
            &rules,
            &options,
            crate::announcer::rules(),
        );
        println!(
            "chart {chart}: {:.0} µs, its end at {:?}",
            began.elapsed().as_nanos() as f64 / 1000.0,
            ahead.end()
        );
    }
}
