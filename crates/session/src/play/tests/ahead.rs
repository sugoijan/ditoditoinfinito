//! The chart ahead of a play (round S2d, plan `announcer-revamp`): the
//! time the announcer expects the next milestone at, read once from a
//! perfect play of the chart by its own rules, is the time a perfect play
//! raises it, under DDI and a StepMania preset, at the song's rate and
//! others; the play's end line as expected, however the play ends.

use super::*;
use crate::announcer::{Made, SharedVoice, TakeId};

/// A voice of every line a play says and counts of its own (20, 64,
/// 150), each a second long.
fn voice() -> SharedVoice<f64> {
    voice_of(1.0)
}

/// [`voice`], each line `length` seconds long.
fn voice_of(length: f64) -> SharedVoice<f64> {
    let voice = crate::announcer::voice_of(crate::announcer::play_lines().map(|line| {
        let path = format!("{}/take.ogg", line.folder());
        let take = TakeId::of(&path, path.as_bytes());
        (line, crate::announcer::Sound::take(take, length, 0.0))
    }));
    voice.borrow_mut().set_made(Made::Play {
        id: "bundled:voice".into(),
        choice: "en".into(),
        seed: 7,
    });
    voice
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

/// A comment is never started where the play's end line will cut it,
/// however the play ends (Song ending: after the last note, with each
/// fade, or when the music ends): the end line comes when it was
/// expected, and no comment is cut by it. Comments three seconds long,
/// at rates that move where the last one falls before the end.
#[test]
fn no_comment_is_started_into_the_end_line_however_the_play_ends() {
    use crate::announcer::trace::Step;
    use ddi_ui::state::settings::{SONG_END_FADES, SongEnding};
    let song = bundled("beatucada");
    let endings = SONG_END_FADES
        .iter()
        .map(|&fade| (SongEnding::AfterLastNote, fade))
        .chain([(SongEnding::MusicEnds, 0.0)]);
    for (ending, fade) in endings {
        for rate in [1.0, 1.07, 1.15, 1.23] {
            let settings = Settings {
                announcer: Some("voice".into()),
                song_ending: ending,
                song_end_fade: fade,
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
            s.set_voice(voice_of(3.0));
            run(&mut s, &clock, 60.0, 400.0).expect("the play ends");
            let trace: Vec<_> = s.announcer_trace().entries().cloned().collect();
            let said = |e: &crate::announcer::trace::Entry| {
                e.steps.iter().any(|s| matches!(s, Step::Said { .. }))
            };
            let end = trace
                .iter()
                .find(|e| e.kind == "gameplay cleared" && said(e))
                .expect("the end line");
            let expected = trace
                .iter()
                .rfind(|e| e.kind == "expected" && e.subject == Some(1))
                .and_then(|e| e.until)
                .expect("the end line expected");
            let what = format!("{ending:?}, fade {fade}, rate {rate}");
            let at = end.at + crate::announcer::LEAD;
            assert!(
                at >= expected - 1e-6 && at < expected + 4.0 * FRAME,
                "{what}: the end line at {at}, expected at {expected}"
            );
            // Comments (under DDI the evaluation's remarks, round S4b)
            // were said in this play, and none was cut.
            let comments: Vec<_> = trace
                .iter()
                .filter(|e| {
                    (e.kind.starts_with("gameplay comment")
                        || e.kind.starts_with("gameplay remark"))
                        && said(e)
                })
                .collect();
            assert!(!comments.is_empty(), "{what}: no comment said");
            for e in comments {
                assert!(
                    !e.steps.iter().any(|s| matches!(s, Step::Cut { .. })),
                    "{what}: {} raised at {} was cut: {:?}",
                    e.kind,
                    e.at,
                    e.steps
                );
            }
        }
    }
}

/// A quick restart's chart ahead (cleanup 7, efficiency 5) is worked out
/// again only where something it reads changed (the song, the chart, the
/// rules, the options, the director's rules): the same table as one
/// worked out afresh. The charts worked out are counted.
#[test]
fn the_chart_ahead_is_worked_out_again_only_where_what_it_reads_changed() {
    use crate::announcer::ahead::{Ahead, WORKED};
    let song = bundled("beatucada");
    let spec = |song: &ddi_chart::Song, chart: usize, settings: &Settings| {
        SessionConfig::from_settings(settings, true, None)
            .player_spec(song, chart, settings)
            .unwrap()
    };
    let settings = Settings::default();
    let itg = Settings {
        ruleset: "itg".into(),
        ..Settings::default()
    };
    let director = crate::announcer::rules();
    let mut other = director.clone();
    other.comeback.break_after += 1.0;
    let shifted = song.shifted(0.25).into_owned();
    let (rules, options) = spec(&song, 2, &settings);
    let mut faster = options;
    faster.clock.rate = 1.5;
    let worked = || WORKED.with(std::cell::Cell::get);
    let start = worked();
    let mut counts = Vec::new();
    let first = Ahead::of(&song, 2, &rules, &options, director);
    counts.push(worked() - start);
    // A quick restart: the same play again, its rules built again.
    let (again, _) = spec(&song, 2, &settings);
    assert_eq!(Ahead::of(&song, 2, &again, &options, director), first);
    counts.push(worked() - start);
    // Each input changed in turn, then the first again.
    let (one, one_options) = spec(&song, 1, &settings);
    let (by_itg, itg_options) = spec(&song, 2, &itg);
    let (shifted_rules, shifted_options) = spec(&shifted, 2, &settings);
    let changed = [
        Ahead::of(&song, 1, &one, &one_options, director),
        Ahead::of(&song, 2, &by_itg, &itg_options, director),
        Ahead::of(&shifted, 2, &shifted_rules, &shifted_options, director),
        Ahead::of(&song, 2, &rules, &faster, director),
        Ahead::of(&song, 2, &rules, &options, &other),
    ];
    counts.push(worked() - start);
    assert_eq!(Ahead::of(&song, 2, &rules, &options, director), first);
    counts.push(worked() - start);
    assert_eq!(counts, [1, 1, 6, 7], "charts ahead worked out");
    // Each as worked out afresh.
    assert_eq!(
        first,
        Ahead::worked_out(&song, 2, &rules, &options, director)
    );
    let afresh = [
        Ahead::worked_out(&song, 1, &one, &one_options, director),
        Ahead::worked_out(&song, 2, &by_itg, &itg_options, director),
        Ahead::worked_out(&shifted, 2, &shifted_rules, &shifted_options, director),
        Ahead::worked_out(&song, 2, &rules, &faster, director),
        Ahead::worked_out(&song, 2, &rules, &options, &other),
    ];
    assert_eq!(changed, afresh);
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
