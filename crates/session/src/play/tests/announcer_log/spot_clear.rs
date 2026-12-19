//! Round FD, item 7 (both parts **proposed**): the remarks keep clear of
//! a trouble spot's warning, which is known ahead (its aim less its
//! take's voice, round S9B), as they keep clear of a milestone expected
//! or the play's end line: a remark is not started where its voice and
//! the spacing's `ahead` would reach the warning's start, and waits; and
//! none is started from the warning to the spot's end. Round S9B's fast
//! song had a remark speaking when the warning was due, the warning
//! waiting behind it and ending 0.79 s before the spot instead of on its
//! aim; round S10's listening play at Noisy had a remark inside the spot
//! it had just warned of.
//!
//! Each case is placed from a play without the spot: where its first
//! remark was said, the spot is put so that the warning falls where the
//! case needs it, on a chart with a step on every beat at 160 BPM (S9B's
//! fast song's tempo: four beats 1.5 s).

use super::spot_aim::{FIRST_STEP, FRAME, chart, span};
use super::*;
use crate::announcer::{Sound, voice_of};
use ddi_chart::Tick;
use ddi_library::announcer::Remark;
use ddi_ui::state::history::spots::{Span, Trouble};

/// The chart's tempo's tag.
const TEMPO: &str = "#BPMS:0=160;";
/// Spot ahead's take, seconds.
const WARNING: f64 = 1.0;
/// Every remark's take, seconds.
const REMARK: f64 = 2.0;
/// Four beats at 160 BPM: the warning's voice ends this long before the
/// spot's first note.
const BEFORE: f64 = 1.5;

/// What a play said: spot ahead's voice, and each remark's, song seconds
/// (start, voiced end).
struct Said {
    warnings: Vec<(f64, f64)>,
    cleans: Vec<(f64, f64)>,
    remarks: Vec<(f64, f64)>,
}

impl Said {
    /// The spot's clean line said once, before any remark after it (the
    /// remarks keep quiet until a little after it is due, the clean line
    /// coming first).
    fn clean_first(&self, spot_end: f64) {
        assert_eq!(self.cleans.len(), 1, "{:?}", self.cleans);
        let (_, end) = self.cleans[0];
        for &(s, _) in self.remarks.iter().filter(|r| r.0 >= spot_end - 1e-6) {
            assert!(
                s >= end,
                "a remark at {s:.3} before the clean line's end {end:.3}"
            );
        }
    }
}

/// The chart autoplayed with `spans` staged, by a voice of spot ahead
/// (where `warns`), the remarks and the comments, each one take.
fn play(song: &Song, spans: &[Span], warns: bool) -> Said {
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
    let remarks = Remark::ALL
        .into_iter()
        .map(Line::Remark)
        .chain([Line::CommentHot, Line::CommentGood]);
    let sounds = warns
        .then_some((Line::SpotAhead, WARNING))
        .into_iter()
        .chain([(Line::SpotClean, 1.0)])
        .chain(remarks.map(|l| (l, REMARK)))
        .map(|(l, len)| (l, Sound::of(len)));
    s.set_voice(voice_of(sounds));
    run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
    let lines = s.announcer_trace().said_in_order();
    let of = |keep: &dyn Fn(&str) -> bool| -> Vec<(f64, f64)> {
        lines
            .iter()
            .filter(|l| keep(&l.line))
            .map(|l| (s.timing.song_at(l.start), s.timing.song_at(l.voiced_end)))
            .collect()
    };
    Said {
        warnings: of(&|l| l == "gameplay spot ahead"),
        cleans: of(&|l| l == "gameplay spot clean"),
        remarks: of(&|l| l.starts_with("gameplay remark") || l.starts_with("gameplay comment")),
    }
}

/// The first beat with a step whose time is at or after `t`.
fn beat_at(song: &Song, t: f64) -> i64 {
    let timing = song.charts[0].timing(song);
    (FIRST_STEP..192)
        .find(|&b| timing.seconds_at(Tick::from_beats(b)) >= t)
        .expect("a beat")
}

/// The song second of beat `b`.
fn at_beat(song: &Song, b: i64) -> f64 {
    song.charts[0].timing(song).seconds_at(Tick::from_beats(b))
}

/// Round S9B's fast song: a remark would be speaking when the warning is
/// due. The remark is held, the warning ends on its aim, and the remark
/// is said after the spot.
#[test]
fn a_remark_that_would_reach_the_warning_waits_and_the_warning_ends_on_its_aim() {
    let song = chart(TEMPO);
    let plain = play(&song, &[], false);
    let &(start, end) = plain.remarks.first().expect("a remark said");
    // The warning starts (its aim less its take) in the remark's middle.
    let b = beat_at(&song, (start + end) / 2.0 + WARNING + BEFORE);
    let first = at_beat(&song, b);
    let warning = first - BEFORE - WARNING;
    assert!(
        warning > start + 0.2 && warning < end - 0.2,
        "{warning} in {start}..{end}"
    );
    let spot_end = at_beat(&song, b + 8);
    let said = play(&song, &[span(b, 8)], true);
    assert_eq!(said.warnings.len(), 1, "{:?}", said.warnings);
    let (_, w_end) = said.warnings[0];
    let aim = first - BEFORE;
    assert!(
        w_end >= aim - 1e-6 && w_end <= aim + FRAME + 1e-6,
        "the warning ends at {w_end:.3}, its aim {aim:.3}; remarks {:?}",
        said.remarks
    );
    // No remark speaks from the warning to the spot's end, and the one
    // held is said after it.
    for &(s, e) in &said.remarks {
        assert!(
            e <= warning + 1e-6 || s >= spot_end - 1e-6,
            "{s:.3}..{e:.3}"
        );
    }
    assert!(
        !said.remarks.iter().any(|&(s, _)| (s - start).abs() < 0.05),
        "held: {:?}",
        said.remarks
    );
    assert!(said.remarks.iter().any(|&(s, _)| s >= spot_end - 1e-6));
    said.clean_first(spot_end);
}

/// A remark far enough before the warning (its voice and the spacing's
/// `ahead`, 3 s, end before the warning starts) is said as without the
/// spot; and a voice without spot ahead is never held back for it.
#[test]
fn a_remark_far_enough_before_the_warning_and_a_voice_without_it_say_as_before() {
    let song = chart(TEMPO);
    let plain = play(&song, &[], false);
    let &(start, end) = plain.remarks.first().expect("a remark said");
    let b = beat_at(&song, end + 3.0 + 0.5 + WARNING + BEFORE);
    let said = play(&song, &[span(b, 8)], true);
    assert_eq!(said.warnings.len(), 1);
    assert_eq!(said.remarks.first(), Some(&(start, end)));
    // Without the line: the same spot as the first case's, nothing held.
    let b = beat_at(&song, (start + end) / 2.0 + WARNING + BEFORE);
    let silent = play(&song, &[span(b, 8)], false);
    assert!(silent.warnings.is_empty());
    assert_eq!(silent.remarks.first(), Some(&(start, end)));
}

/// Round S10's case: a remark that would start inside a spot just warned
/// of (a long one, 24 beats: 9 s) waits for the spot's end, and the
/// spot's clean line, due as it ends, comes first.
#[test]
fn no_remark_starts_from_the_warning_to_the_spot_s_end() {
    let song = chart(TEMPO);
    let plain = play(&song, &[], false);
    let &(start, _) = plain.remarks.first().expect("a remark said");
    // The spot's first note 4 s before the remark: the remark would
    // start inside it, past the space after the warning's end.
    let b = beat_at(&song, start - 4.0);
    let (first, spot_end) = (at_beat(&song, b), at_beat(&song, b + 24));
    assert!(start > first && start < spot_end);
    let said = play(&song, &[span(b, 24)], true);
    assert_eq!(said.warnings.len(), 1, "{:?}", said.warnings);
    let warning = said.warnings[0].0;
    for &(s, e) in &said.remarks {
        assert!(
            e <= warning + 1e-6 || s >= spot_end - 1e-6,
            "{s:.3}..{e:.3} {warning:.3}..{spot_end:.3}"
        );
    }
    assert!(
        said.remarks.iter().any(|&(s, _)| s >= spot_end - 1e-6),
        "{:?}",
        said.remarks
    );
    said.clean_first(spot_end);
}
