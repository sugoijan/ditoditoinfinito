//! The comeback (O12, decided by the maintainer on 2026-12-15): when it
//! is raised, read from the life gauge and the notes' times alone, as a
//! pure function. The director is told the moment; it never reads life.
//!
//! The maintainer's rule, as recorded in plan `announcer-revamp`
//! (section 2.9): a near fail is [`Comeback::near_fail`] seconds (4) below
//! the gauge's danger line in all within the last [`Comeback::within`]
//! seconds (15); the recovery is life above [`Comeback::above`] (50%)
//! held for [`Comeback::hold`] seconds (8), a fall to it or under
//! starting the count again, with no limit on how long the climb takes.
//! Both counts run only while notes are coming: from one note to the
//! next where they are at most [`Comeback::break_after`] apart (2 s, a
//! value of this round's, to tune), never before the first note, after
//! the last or through a longer gap. One comeback a near fail, at most
//! [`Comeback::per_play`] (2) a play. Never where the play cannot fail,
//! on a gauge with no danger line, or on a gauge of lives.
//!
//! Every count is in seconds of notes coming ("running time"): a break
//! pauses the near fail's window and the recovery's count, it does not
//! empty them. A near fail counts nothing from before the last comeback.

use crate::rules::Comeback;
use serde::{Deserialize, Serialize};

/// What the gauge is, for the comeback.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Gauge {
    /// The play can fail (not where failing is off, or a practice that
    /// plays on).
    pub can_fail: bool,
    /// The gauge's danger line, as a share of it (20% for a life bar);
    /// none for a gauge that has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub danger: Option<f64>,
    /// A gauge of lives (a battery): never a comeback.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lives: bool,
}

impl Gauge {
    /// A life bar that can fail, its danger line at 20%.
    pub fn life_bar() -> Gauge {
        Gauge {
            can_fail: true,
            danger: Some(0.2),
            lives: false,
        }
    }
}

impl Default for Gauge {
    fn default() -> Gauge {
        Gauge::life_bar()
    }
}

/// What [`comebacks`] found, each in song time.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Comebacks {
    /// When each near fail was reached (one a comeback, the last perhaps
    /// never answered).
    pub near_fails: Vec<f64>,
    /// When each comeback is raised: the recovery's count reached.
    pub comebacks: Vec<f64>,
    /// The spans in which notes are coming (both counts run only there).
    pub running: Vec<(f64, f64)>,
}

/// A stretch of running time with one life, and where it is in song
/// time.
#[derive(Clone, Copy, Debug)]
struct Piece {
    r0: f64,
    r1: f64,
    t0: f64,
    life: f64,
}

/// The comebacks of a play: `life` the gauge's value (0 to 1) from each
/// time on, in order (before its first, the first's); `notes` every
/// judgment's time (taps, holds' heads and ends, mines are not notes),
/// in any order.
pub fn comebacks(rule: &Comeback, gauge: &Gauge, life: &[(f64, f64)], notes: &[f64]) -> Comebacks {
    let mut notes: Vec<f64> = notes.iter().copied().filter(|t| t.is_finite()).collect();
    notes.sort_by(f64::total_cmp);
    notes.dedup();
    let running = running(&notes, rule.break_after);
    let mut out = Comebacks {
        running: running.clone(),
        ..Comebacks::default()
    };
    let Some(danger) = gauge.danger else {
        return out;
    };
    if !rule.enabled || !gauge.can_fail || gauge.lives || life.is_empty() || rule.per_play == 0 {
        return out;
    }
    let pieces = pieces(&running, life);
    let below = merged(&pieces, |l| l < danger);
    let above = merged(&pieces, |l| l > rule.above);
    let mut floor = 0.0;
    while (out.comebacks.len() as u32) < rule.per_play {
        let Some(armed) = near_fail(&below, floor, rule.within, rule.near_fail) else {
            break;
        };
        out.near_fails.push(song_time(&pieces, armed));
        let held = above
            .iter()
            .filter(|&&(_, b)| b > armed)
            .map(|&(a, b)| (a.max(armed), b))
            .find(|&(a, b)| b - a >= rule.hold);
        let Some((from, _)) = held else {
            break;
        };
        let at = from + rule.hold;
        out.comebacks.push(song_time(&pieces, at));
        floor = at;
    }
    out
}

/// The spans of song time in which notes are coming: from a note to the
/// next where the gap is at most `break_after`, merged.
fn running(notes: &[f64], break_after: f64) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for w in notes.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b - a > break_after {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.1 >= a => last.1 = b,
            _ => out.push((a, b)),
        }
    }
    out
}

/// The life at `t`: the last value given at or before it, else the
/// first.
fn life_at(life: &[(f64, f64)], t: f64) -> f64 {
    life.iter()
        .take_while(|&&(at, _)| at <= t)
        .last()
        .or(life.first())
        .map_or(1.0, |&(_, l)| l)
}

/// The running spans cut where life changes, laid end to end in running
/// time.
fn pieces(running: &[(f64, f64)], life: &[(f64, f64)]) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut r = 0.0;
    for &(a, b) in running {
        let mut cuts = vec![a];
        cuts.extend(life.iter().map(|&(t, _)| t).filter(|&t| t > a && t < b));
        cuts.push(b);
        for w in cuts.windows(2) {
            let (t0, t1) = (w[0], w[1]);
            if t1 <= t0 {
                continue;
            }
            out.push(Piece {
                r0: r,
                r1: r + (t1 - t0),
                t0,
                life: life_at(life, t0),
            });
            r += t1 - t0;
        }
    }
    out
}

/// The stretches of running time whose life passes `test`, merged.
fn merged(pieces: &[Piece], test: impl Fn(f64) -> bool) -> Vec<(f64, f64)> {
    let mut out: Vec<(f64, f64)> = Vec::new();
    for p in pieces.iter().filter(|p| test(p.life)) {
        match out.last_mut() {
            Some(last) if last.1 >= p.r0 => last.1 = p.r1,
            _ => out.push((p.r0, p.r1)),
        }
    }
    out
}

/// How much of `below` lies in `[lo, hi]`.
fn measure(below: &[(f64, f64)], lo: f64, hi: f64) -> f64 {
    below
        .iter()
        .map(|&(a, b)| (b.min(hi) - a.max(lo)).max(0.0))
        .sum()
}

/// The first running time from `floor` on at which `need` seconds of
/// `below` lie within the last `within` seconds (never before `floor`).
/// The measure is linear between the stretches' ends and those ends
/// `within` later, so the crossing is found exactly between two of them.
fn near_fail(below: &[(f64, f64)], floor: f64, within: f64, need: f64) -> Option<f64> {
    let m = |r: f64| measure(below, floor.max(r - within), r);
    let mut points = vec![floor, floor + within];
    for &(a, b) in below {
        points.extend([a, b, a + within, b + within]);
    }
    points.retain(|&p| p >= floor);
    points.sort_by(f64::total_cmp);
    points.dedup();
    const EPS: f64 = 1e-9;
    for w in points.windows(2) {
        let (p, q) = (w[0], w[1]);
        let (mp, mq) = (m(p), m(q));
        if mp >= need - EPS {
            return Some(p);
        }
        if mq >= need - EPS {
            return Some(p + (need - mp) * (q - p) / (mq - mp));
        }
    }
    None
}

/// Running time `r` in song time.
fn song_time(pieces: &[Piece], r: f64) -> f64 {
    pieces
        .iter()
        .find(|p| r <= p.r1)
        .or(pieces.last())
        .map_or(r, |p| p.t0 + (r - p.r0))
}
