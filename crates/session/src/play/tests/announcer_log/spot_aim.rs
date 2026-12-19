//! Where spot ahead's voice ends (round S9B, the maintainer's feedback of
//! 2026-12-19: "a bit far apart from when it's announced… measure from
//! when the spoken line is expected to end and maybe use the beats to
//! help (but not replace) with the time count"): four beats before the
//! spot's first note by the chart's own timing, never less than 1.0 s
//! and never more than 2.0 s before it ([`crate::announcer::spots`]'s
//! `AIM_*`), the moment raised by the length of the take it would say.
//! Charts made here, each with a step on every beat; every expected gap
//! is worked out by hand from the chart's timing in the test's comment.

use super::*;
use crate::announcer::{Sound, voice_of};
use ddi_chart::Tick;
use ddi_ui::state::history::spots::{Span, Trouble};

/// The first beat with a step.
pub(super) const FIRST_STEP: i64 = 8;

/// A chart of `timing`'s tags (`#BPMS`, `#STOPS`, `#DELAYS`...), a step
/// on every beat from [`FIRST_STEP`] to beat 191.
pub(super) fn chart(timing: &str) -> Song {
    let rows = ["1000", "0100", "0010", "0001"];
    let mut text = format!(
        "#TITLE:Aim;#OFFSET:0;{timing}\n#NOTES:\n dance-single:\n :\n Hard:\n 9:\n 0,0,0,0,0:\n"
    );
    for measure in 0..48 {
        for beat in 0..4 {
            let b = measure * 4 + beat;
            text.push_str(if b >= FIRST_STEP as usize {
                rows[b % 4]
            } else {
                "0000"
            });
            text.push('\n');
        }
        text.push_str(if measure == 47 { ";\n" } else { ",\n" });
    }
    ddi_chart::formats::sm::parse_sm(&text).unwrap()
}

/// A spot of `beats` beats from beat `from`.
pub(super) fn span(from: i64, beats: i64) -> Span {
    Span {
        from: Tick::from_beats(from),
        first_note: Tick::from_beats(from),
        to: Tick::from_beats(from + beats),
        first_time: false,
    }
}

/// `song` autoplayed with `spans` staged, by a voice of spot ahead's one
/// take of `take` seconds and `others`' (one take each).
fn played(
    song: &Song,
    spans: &[Span],
    take: f64,
    others: &[(Line, f64)],
) -> PlaySession<FakeAudio, FakeInputs> {
    let mut trouble = Trouble {
        floor: ddi_engine::rules::Judgement::W5,
        spans: [None; 3],
    };
    for (i, s) in spans.iter().enumerate() {
        trouble.spans[i] = Some(*s);
    }
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&voiced(), true, None);
    config.seed = 7;
    config.staging = Some(Staging {
        spots: Some(trouble),
        ..Staging::default()
    });
    let mut s = PlaySession::start(
        song,
        0,
        &voiced(),
        config,
        FakeAudio::new(&clock, 0.0),
        200.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    let sounds = [(Line::SpotAhead, take)]
        .into_iter()
        .chain(others.iter().copied())
        .map(|(l, len)| (l, Sound::of(len)));
    s.set_voice(voice_of(sounds));
    run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
    s
}

/// Spot ahead's lines said, each its voice's start and end, song seconds.
fn said(s: &PlaySession<FakeAudio, FakeInputs>) -> Vec<(f64, f64)> {
    s.announcer_trace()
        .said_in_order()
        .into_iter()
        .filter(|l| l.kind == "gameplay spot ahead")
        .map(|l| (s.timing.song_at(l.start), s.timing.song_at(l.voiced_end)))
        .collect()
}

/// A frame of the tests' 60 a second: the moment is raised in the first
/// frame at or past its time, so the voice ends at the aim or up to a
/// frame after it.
pub(super) const FRAME: f64 = 1.0 / 60.0;

/// On `timing`'s chart, a spot from beat 120 warned by a take of `take`
/// seconds: its voice ends `gap` seconds before the spot's first note
/// (within a frame after).
fn ends_before(timing: &str, take: f64, gap: f64) {
    let song = chart(timing);
    let first = song.charts[0]
        .timing(&song)
        .seconds_at(Tick::from_beats(120));
    let s = played(&song, &[span(120, 8)], take, &[]);
    let lines = said(&s);
    assert_eq!(lines.len(), 1, "{timing}: {lines:?}");
    let (start, end) = lines[0];
    let aim = first - gap;
    assert!(
        end >= aim - 1e-6 && end <= aim + FRAME + 1e-6,
        "{timing}: its voice {start:.3} to {end:.3}, the aim {aim:.3} ({gap} s before {first:.3})"
    );
    assert!((end - start - take).abs() < 1e-6, "{timing}: said whole");
}

/// At three tempos: a slow chart, four beats longer than 2 s (90 BPM:
/// 2.667 s), ends 2.0 s before; a fast one, four beats shorter than 1 s
/// (300 BPM: 0.8 s), 1.0 s before; one in between (150 BPM: 1.6 s), four
/// beats before. A stop of no length is no stop.
#[test]
fn spot_ahead_ends_four_beats_before_the_spot_within_one_to_two_seconds() {
    ends_before("#BPMS:0=90;", 1.0, 2.0);
    ends_before("#BPMS:0=300;", 1.0, 1.0);
    ends_before("#BPMS:0=150;", 1.0, 1.6);
    ends_before("#BPMS:0=150;#STOPS:118=0;", 1.0, 1.6);
}

/// The four beats counted as the chart has them: a tempo change inside
/// them (200 BPM to beat 118, then 100: 2 × 0.3 + 2 × 0.6 = 1.8 s); a
/// stop inside them (180 BPM, 0.4 s on beat 118: 4/3 + 0.4 = 1.733 s); a
/// delay on the spot's first row (150 BPM, 0.3 s: the note comes after
/// it, 1.6 + 0.3 = 1.9 s).
#[test]
fn spot_ahead_counts_a_tempo_change_a_stop_or_a_delay_before_the_spot() {
    ends_before("#BPMS:0=200,118=100;", 1.0, 1.8);
    ends_before("#BPMS:0=180;#STOPS:118=0.4;", 1.0, 4.0 / 3.0 + 0.4);
    ends_before("#BPMS:0=150;#DELAYS:120=0.3;", 1.0, 1.9);
}

/// The spot's first note the one that comes as the beat resumes after a
/// stop (the maintainer's case, 2026-12-19): 150 BPM, a stop on beat 119
/// (its own step hit as it comes). Of 1.2 s, the four beats take 2.8 s:
/// 2.0 s at most, the voice ending 0.4 s before the stop begins. Of 3 s,
/// 4.6 s: 2.0 s, the voice ending inside the stop, 1.6 s before the beat
/// resumes.
#[test]
fn spot_ahead_after_a_stop_that_ends_on_the_spot_ends_two_seconds_before_it() {
    ends_before("#BPMS:0=150;#STOPS:119=1.2;", 1.0, 2.0);
    ends_before("#BPMS:0=150;#STOPS:119=3;", 1.0, 2.0);
    // Where the long stop lies: from beat 119's time to the beat's
    // resuming, 0.4 s before the spot.
    let song = chart("#BPMS:0=150;#STOPS:119=3;");
    let timing = song.charts[0].timing(&song);
    let resumes = timing.seconds_at(Tick::from_beats(120)) - 0.4;
    let (_, end) = said(&played(&song, &[span(120, 8)], 1.0, &[]))[0];
    assert!(end > resumes - 3.0 && end < resumes, "{end} {resumes}");
}

/// A warp over the four beats (beats skipped take no time) or a
/// segment of negative length (a negative stop, a negative tempo: warps,
/// as StepMania reads them): the beats give less than 1 s, and 1.0 s it
/// is. 150 BPM, beats 117 to 119 warped: 0.4 + 0 + 0.4 = 0.8 s.
#[test]
fn spot_ahead_over_a_warp_or_a_negative_segment_ends_a_second_before() {
    ends_before("#BPMS:0=150;#WARPS:117=2;", 1.0, 1.0);
    ends_before("#BPMS:0=150;#STOPS:117=-0.8;", 1.0, 1.0);
    ends_before("#BPMS:0=150,117=-150,118=150;", 1.0, 1.0);
}

/// A take of 1.8 s is raised the earlier and still ends at the aim; one
/// of 0.5 s the later.
#[test]
fn a_long_take_of_spot_ahead_still_ends_by_the_aim() {
    ends_before("#BPMS:0=150;", 1.8, 1.6);
    ends_before("#BPMS:0=150;", 0.5, 1.6);
    ends_before("#BPMS:0=90;", 1.8, 2.0);
}

/// A spot too near the play's start for its aim (150 BPM, the first step
/// on beat 8, 3.2 s): from beat 12, its moment comes as the steps begin,
/// said at once, ending after its aim (4.8 − 1.6 = 3.2 s) but before the
/// spot; from beat 9 (0.4 s after the first step), a take of 1 s cannot
/// end before it: not said.
#[test]
fn a_spot_near_the_play_s_start_is_warned_late_or_not_at_all() {
    let song = chart("#BPMS:0=150;");
    let timing = song.charts[0].timing(&song);
    let first_step = timing.seconds_at(Tick::from_beats(FIRST_STEP));
    let spot = timing.seconds_at(Tick::from_beats(12));
    let s = played(&song, &[span(12, 8)], 1.0, &[]);
    let lines = said(&s);
    assert_eq!(lines.len(), 1, "{lines:?}");
    let (start, end) = lines[0];
    assert!(
        start >= first_step && start <= first_step + 2.0 * FRAME + 0.05,
        "said as the steps begin: {start} {first_step}"
    );
    assert!(
        end > spot - 1.6 && end < spot,
        "late, before the spot: {end} {spot}"
    );
    let s = played(&song, &[span(9, 8)], 1.0, &[]);
    assert!(said(&s).is_empty());
    let entry = s
        .announcer_trace()
        .entries()
        .find(|e| e.kind == "gameplay spot ahead")
        .cloned()
        .expect("raised");
    assert!(
        matches!(
            entry.dropped(),
            Some(ddi_voice_director::Reason::NoTime { .. })
        ),
        "{:?}",
        entry.steps
    );
}

/// Two spots close together (150 BPM, from beat 112 for four beats and
/// from beat 120): the second's warning, aimed 1.6 s before beat 120
/// (raised 2.6 s before it, beat 113.5), is said inside the first spot,
/// and the first's clean line waits behind it; each ends where its rule
/// says, and both are said, then each spot's clean line.
#[test]
fn a_spot_right_after_another_is_warned_inside_the_first() {
    let song = chart("#BPMS:0=150;");
    let timing = song.charts[0].timing(&song);
    let (a, b) = (
        timing.seconds_at(Tick::from_beats(112)),
        timing.seconds_at(Tick::from_beats(120)),
    );
    let s = played(
        &song,
        &[span(112, 4), span(120, 8)],
        1.0,
        &[(Line::SpotClean, 1.0)],
    );
    let lines = said(&s);
    assert_eq!(lines.len(), 2, "{lines:?}");
    for ((_, end), first) in lines.iter().zip([a, b]) {
        assert!(
            *end >= first - 1.6 - 1e-6 && *end <= first - 1.6 + FRAME + 1e-6,
            "{end} {first}"
        );
    }
    let order: Vec<String> = s
        .announcer_trace()
        .said_in_order()
        .into_iter()
        .map(|l| l.kind)
        .collect();
    assert_eq!(
        order,
        [
            "gameplay spot ahead",
            "gameplay spot ahead",
            "gameplay spot clean",
            "gameplay spot clean"
        ],
        "the first's warning, the second's inside the first, then the first's clean line, at last the second's"
    );
}

/// Spot ahead's raise asks the voice how long its take is once a frame at
/// most, however many spots are ahead (cleanup 8): three spots at 150
/// BPM, each warned, the voice's lengths asked counted over the play
/// (the remarks' expected spot asks too, on the frames it is worked out
/// again).
#[test]
fn spot_ahead_asks_its_take_s_length_once_a_frame() {
    let song = chart("#BPMS:0=150;");
    crate::announcer::NEXT_VOICED.with(|n| n.set(0));
    let s = played(&song, &[span(40, 8), span(80, 8), span(120, 8)], 1.0, &[]);
    let asked = crate::announcer::NEXT_VOICED.with(std::cell::Cell::get);
    assert_eq!(said(&s).len(), 3, "{:?}", said(&s));
    // Asked for each spot ahead in each frame before (4714).
    assert_eq!(asked, 2535, "the voice's lengths asked");
}
