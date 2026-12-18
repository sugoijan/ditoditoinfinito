//! The chart's trouble spots in a play (plan `announcer-revamp`, section
//! 2.5, C3; step 6, round S6b): the spots the outlook hands a play of
//! one's own (`ddi_ui::state::history::spots`, made before the play),
//! as song-time spans on the play's own clock, watched as the play is
//! judged. At a spot's end, where no error fell inside it, its moment:
//! `gameplay spot clean`, or `gameplay spot clean first` where no kept
//! play went through it clean before; a spot gone wrong says nothing (no
//! line rubs a known weakness in). Ahead of a spot's first note, `gameplay
//! spot ahead` (O7: supported, silent where a pack has no line; one of
//! our own announcer's main lines since round R5D, proposed), raised
//! [`AHEAD`] before it and said only where its voice ends before that
//! note.
//!
//! An error is what the spots counted (`ddi_ui::state::history::spots`):
//! a tap-like note judged worse than the player's floor on the chart, a
//! miss, a hold let go, a mine stepped on; placed by its note's time.
//! Nothing allocates once made: at most three spots, each a few numbers.

use ddi_chart::Tick;
use ddi_engine::judge::{JudgeEvent, JudgeEventKind};
use ddi_engine::player::{JUDGE_LAG, Player};
use ddi_engine::rules::Judgement;
use ddi_library::announcer::Line;
use ddi_ui::state::history::spots::{PLACE_SLACK, Trouble};

/// Proposed (section 2.14, item 14): spot ahead is raised this long
/// before the spot's first note, seconds: time for a line of one to two
/// seconds to wait behind another and still end before it.
pub const AHEAD: f64 = 4.0;

/// One spot as the play goes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Live {
    /// Its span, the play's song seconds.
    from: f64,
    to: f64,
    /// Its first note's song second.
    first_note: f64,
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

/// What came due in a frame ([`Watching::due`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Due {
    /// A spot gone through with no error: its line.
    pub clean: Option<Line>,
    /// A spot's first note ahead: its song second.
    pub ahead: Option<f64>,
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
                Live {
                    from,
                    to,
                    first_note: at(s.first_note),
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
    /// frame), and a spot ahead within [`AHEAD`] of its first note (one a
    /// frame; each spot's once).
    pub fn due(&mut self, t: f64) -> Due {
        let mut out = Due::default();
        for s in self.spots.iter_mut() {
            if out.clean.is_none() && !s.told && t > s.due {
                s.told = true;
                if !s.erred {
                    out.clean = Some(if s.first_time {
                        Line::SpotCleanFirst
                    } else {
                        Line::SpotClean
                    });
                }
            }
            if out.ahead.is_none() && !s.warned && t >= s.first_note - AHEAD {
                s.warned = true;
                if t < s.first_note {
                    out.ahead = Some(s.first_note);
                }
            }
        }
        out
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
                if !s.erred {
                    out.clean = Some(if s.first_time {
                        Line::SpotCleanFirst
                    } else {
                        Line::SpotClean
                    });
                }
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
