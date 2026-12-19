//! The chart's trouble spots in a play (plan `announcer-revamp`, section
//! 2.5, C3; step 6, round S6b): the spots the outlook hands a play of
//! one's own (`ddi_ui::state::history::spots`, made before the play),
//! as song-time spans on the play's own clock, watched as the play is
//! judged. At a spot's end, where no error fell inside it, its moment:
//! `gameplay spot clean`, or `gameplay spot clean first` where no kept
//! play went through it clean before; a spot gone wrong says nothing (no
//! line rubs a known weakness in). Ahead of a spot's first note, `gameplay
//! spot ahead` (O7: supported, silent where a pack has no line; one of
//! our own announcer's main lines since round R5D, proposed), its voice
//! aimed to end [`AIM_BEATS`] before that note by the chart's own timing,
//! kept between [`AIM_LEAST`] and [`AIM_MOST`] seconds before it ([`Aim`],
//! round S9B), and said only where its voice ends before that note.
//!
//! An error is what the spots counted (`ddi_ui::state::history::spots`):
//! a tap-like note judged worse than the player's floor on the chart, a
//! miss, a hold let go, a mine stepped on; placed by its note's time.
//! Nothing allocates once made: at most three spots, each a few numbers.

use ddi_chart::{TICKS_PER_BEAT, Tick};
use ddi_engine::judge::{JudgeEvent, JudgeEventKind};
use ddi_engine::player::{JUDGE_LAG, Player};
use ddi_engine::rules::Judgement;
use ddi_library::announcer::Line;
use ddi_ui::state::history::spots::{PLACE_SLACK, Trouble};

use super::Timing;

/// Spot ahead's voice is aimed to end this many beats before its spot's
/// first note, counted by the chart's own timing there (a tempo change, a
/// stop or a delay among them counted as the chart has it), within
/// [`AIM_LEAST`] and [`AIM_MOST`] seconds as heard: the beats help the
/// time count, they do not replace it (the maintainer's of 2026-12-19,
/// round S9B; accepted by them that day, the numbers theirs to tune by
/// ear).
pub const AIM_BEATS: i64 = 4;
/// Spot ahead's voice ends at least this long before the spot's first
/// note, seconds as heard (a fast tempo, a warp over the beats).
pub const AIM_LEAST: f64 = 1.0;
/// Spot ahead's voice ends at most this long before the spot's first
/// note, seconds as heard (a slow tempo, a stop among the beats: a stop
/// longer than this right before the spot has the voice end inside it).
pub const AIM_MOST: f64 = 2.0;

/// Where a spot's warning is aimed (round S9B): its first note and how
/// long the [`AIM_BEATS`] before it take, song seconds; and the spot's
/// end or its clean line's time where later, which the remarks keep quiet
/// until from the warning on (round FD, proposed).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aim {
    pub first_note: f64,
    pub beats: f64,
    pub end: f64,
}

/// An [`Aim`] as heard on a play's audio clock ([`Aim::heard`]), noted
/// on spot ahead's entry in the trace: where the voice is to end, how long
/// before the spot's first note, how long the beats counted there take.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aimed {
    pub end: f64,
    pub before: f64,
    pub beats: f64,
}

impl Aim {
    /// How long the [`AIM_BEATS`] before the first note take, seconds as
    /// heard at `rate` (the music's).
    pub fn beats_heard(&self, rate: f64) -> f64 {
        self.beats / rate.max(1e-6)
    }

    /// How long before the first note the voice is to end, seconds as
    /// heard at `rate` (the music's): the beats' time within
    /// [`AIM_LEAST`] and [`AIM_MOST`] (the most where the chart's timing
    /// gives no number).
    pub fn before(&self, rate: f64) -> f64 {
        let heard = self.beats_heard(rate);
        if heard.is_finite() {
            heard.clamp(AIM_LEAST, AIM_MOST)
        } else {
            AIM_MOST
        }
    }

    /// Where the voice is to end on the audio clock of `timing`: the
    /// first note's time less [`Aim::before`]. The raise, its trace and
    /// the remarks' expected spot all read this one.
    pub fn end_on(&self, timing: &Timing) -> f64 {
        timing.at(self.first_note) - self.before(timing.rate)
    }

    /// The aim as heard on `timing`'s audio clock.
    pub fn heard(&self, timing: &Timing) -> Aimed {
        Aimed {
            end: self.end_on(timing),
            before: self.before(timing.rate),
            beats: self.beats_heard(timing.rate),
        }
    }
}

/// One spot as the play goes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Live {
    /// Its span, the play's song seconds.
    from: f64,
    to: f64,
    /// Its first note's song second.
    first_note: f64,
    /// How long the [`AIM_BEATS`] before its first note take, song
    /// seconds.
    beats: f64,
    /// When its clean line is due: once its last step can no longer be
    /// missed (its time plus the miss window; a hold's or a roll's end,
    /// and a mine's window, where later and inside the spot), its end
    /// where it has no note; the play's end at the latest
    /// ([`Watching::ended`]).
    due: f64,
    first_time: bool,
    erred: bool,
    told: bool,
    warned: bool,
}

impl Live {
    /// Where its warning is aimed.
    fn aim(&self) -> Aim {
        Aim {
            first_note: self.first_note,
            beats: self.beats,
            end: self.to.max(self.due),
        }
    }

    /// Its clean line, where no error fell inside it.
    fn clean_line(&self) -> Option<Line> {
        (!self.erred).then_some(if self.first_time {
            Line::SpotCleanFirst
        } else {
            Line::SpotClean
        })
    }
}

/// What came due in a frame ([`Watching::due`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Due {
    /// A spot gone through with no error: its line.
    pub clean: Option<Line>,
    /// A spot's first note ahead: where its warning is aimed.
    pub ahead: Option<Aim>,
}

impl Due {
    pub fn any(&self) -> bool {
        self.clean.is_some() || self.ahead.is_some()
    }
}

/// A play's trouble spots, watched.
#[derive(Clone, Debug, PartialEq)]
pub struct Watching {
    floor: Judgement,
    spots: Vec<Live>,
}

impl Watching {
    /// `trouble`'s spots on `player`'s clock (its song shifted as played):
    /// each span from its ticks, due once its last step can no longer be
    /// missed (plan `announcer-revamp`, section 2.16, step 6; review 5).
    pub fn new(trouble: &Trouble, player: &Player) -> Watching {
        let timing = player.timing();
        let miss_after = player.ruleset().judge.miss_after();
        let notes = player.judge().notes();
        let spots = trouble
            .spans
            .iter()
            .flatten()
            .map(|s| {
                let at = |t: Tick| timing.seconds_at(t);
                let (from, to) = (at(s.from), at(s.to));
                // What can still go wrong inside the spot: a step until
                // its miss window closes, a hold or a roll let go until
                // its end, a mine until its window closes (never past the
                // spot's end, where an error is not the spot's); known
                // once the judge, `JUDGE_LAG` behind the clock, is past it.
                let last = notes
                    .iter()
                    .filter(|n| n.judgeable && n.note.tick >= s.from && n.note.tick < s.to)
                    .map(|n| {
                        if n.note.kind.is_tap_like() {
                            (n.seconds + miss_after).max(n.end_seconds.min(to))
                        } else {
                            (n.seconds + miss_after).min(to)
                        }
                    })
                    .reduce(f64::max)
                    .unwrap_or(to);
                let first_note = at(s.first_note);
                Live {
                    from,
                    to,
                    first_note,
                    beats: first_note
                        - timing.seconds_at(Tick(s.first_note.0 - AIM_BEATS * TICKS_PER_BEAT)),
                    due: last + JUDGE_LAG,
                    first_time: s.first_time,
                    erred: false,
                    told: false,
                    warned: false,
                }
            })
            .collect();
        Watching {
            floor: trouble.floor,
            spots,
        }
    }

    /// A frame's judgments: an error inside a spot marks it.
    pub fn judged(&mut self, events: &[JudgeEvent]) {
        for ev in events {
            let at = match ev.kind {
                JudgeEventKind::Tap(j, delta) if j.index() > self.floor.index() => {
                    ev.song_time - delta
                }
                JudgeEventKind::LetGo | JudgeEventKind::HitMine => ev.song_time,
                _ => continue,
            } + PLACE_SLACK;
            for s in self.spots.iter_mut() {
                if at >= s.from && at < s.to {
                    s.erred = true;
                }
            }
        }
    }

    /// What came due by song second `t`: a spot's clean line (one a
    /// frame), and a spot ahead whose warning `raise` says is due now, of
    /// its [`Aim`] (one a frame; each spot's once; none once its first
    /// note has come).
    pub fn due(&mut self, t: f64, raise: impl Fn(&Aim) -> bool) -> Due {
        let mut out = Due::default();
        for s in self.spots.iter_mut() {
            if out.clean.is_none() && !s.told && t > s.due {
                s.told = true;
                out.clean = s.clean_line();
            }
            if out.ahead.is_none() && !s.warned {
                let aim = s.aim();
                if t >= s.first_note {
                    s.warned = true;
                } else if raise(&aim) {
                    s.warned = true;
                    out.ahead = Some(aim);
                }
            }
        }
        out
    }

    /// The next spot whose warning has not come by song second `t`
    /// ([`Watching::due`]: not raised, its first note not come yet), of
    /// its [`Aim`]: the one whose first note comes first (round FD, its
    /// warning's start expected ahead by the remarks' spacing).
    pub fn next_ahead(&self, t: f64) -> Option<Aim> {
        self.spots
            .iter()
            .filter(|s| !s.warned && s.first_note > t)
            .min_by(|a, b| a.first_note.total_cmp(&b.first_note))
            .map(Live::aim)
    }

    /// What is still due once the play has ended past its last note (not
    /// failed): the clean line of a spot not told yet, its last step's
    /// window passed by then (one a frame). Spot ahead never: its spot is
    /// played.
    pub fn ended(&mut self) -> Due {
        let mut out = Due::default();
        for s in self.spots.iter_mut() {
            s.warned = true;
            if out.clean.is_none() && !s.told {
                s.told = true;
                out.clean = s.clean_line();
            }
        }
        out
    }

    /// The spans, for a test's look: from, to, first note, gone wrong.
    pub fn spans(&self) -> Vec<(f64, f64, f64, bool)> {
        self.spots
            .iter()
            .map(|s| (s.from, s.to, s.first_note, s.erred))
            .collect()
    }
}
