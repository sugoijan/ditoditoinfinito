//! The comeback (O12, decided by the maintainer on 2026-12-15): when it
//! is raised, read from the life gauge and the notes' times alone, as a
//! pure function. The director is told the moment; it never reads life.
//!
//! The maintainer's rule, as recorded in plan `announcer-revamp`
//! (section 2.9): a near fail is [`Comeback::near_fail`] seconds (4) below
//! the gauge's danger line in all within the last [`Comeback::within`]
//! seconds (15), or life falling below [`Comeback::brink`] (10%) at any
//! point, for however short a time (2026-12-17); the recovery is life above [`Comeback::above`] (50%)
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
//!
//! [`Watch`] works the same out as a play goes (round S3a): fed the life
//! as it is judged, it says each comeback in the frame that reaches it,
//! at the time [`comebacks`] gives over the whole play.

use std::collections::VecDeque;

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
    let brinks = brinks(rule, &running, life);
    let mut floor = 0.0;
    while (out.comebacks.len() as u32) < rule.per_play {
        let slow = near_fail(&below, floor, rule.within, rule.near_fail);
        let fall = brinks.iter().copied().find(|&(_, r)| r >= floor);
        let (at, armed) = match (slow, fall) {
            (Some(s), Some((_, r))) if s <= r => (song_time(&pieces, s), s),
            (_, Some(fall)) => fall,
            (Some(s), None) => (song_time(&pieces, s), s),
            (None, None) => break,
        };
        out.near_fails.push(at);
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

/// Each fall of the life below the brink: when, and the running time
/// there (a fall in a break: where the break began).
fn brinks(rule: &Comeback, running: &[(f64, f64)], life: &[(f64, f64)]) -> Vec<(f64, f64)> {
    life.windows(2)
        .filter(|w| w[0].1 >= rule.brink && w[1].1 < rule.brink)
        .map(|w| {
            let t = w[1].0;
            let r = running.iter().map(|&(a, b)| (b.min(t) - a).max(0.0)).sum();
            (t, r)
        })
        .collect()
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

/// [`comebacks`] as a play goes (round S3a): the notes' times known as
/// it starts (the chart's), the life fed as it is judged
/// ([`Watch::life`]), each comeback said by the call that reaches it, at
/// the time [`comebacks`] gives for the same life and notes over the
/// whole play. Its work a call is one stretch of running time or a few
/// (a frame's), and nothing is allocated once the play is under way but
/// where the stretches below the danger line within the near fail's
/// window outnumber all before.
#[derive(Clone, Debug)]
pub struct Watch {
    rule: Comeback,
    danger: f64,
    /// Still looking: the gauge and the rule allow one, and the play's
    /// comebacks are not all found.
    on: bool,
    /// What it found, and the spans in which notes are coming.
    found: Comebacks,
    /// The span of `found.running` reached.
    span: usize,
    /// The song time reached, and the running time there.
    t: f64,
    r: f64,
    /// The life from `t` on (none before the first given).
    life: Option<f64>,
    /// The stretches of running time below the danger line since `floor`
    /// that the near fail's window can still reach, merged.
    below: VecDeque<(f64, f64)>,
    /// The running time a near fail counts from (the last comeback).
    floor: f64,
    /// The near fail not yet answered, in running time.
    armed: Option<f64>,
    /// Since when life has been above the recovery's line, in running
    /// time.
    above_from: Option<f64>,
    /// Kept to be filled again: the times the near fail's measure is
    /// looked at.
    points: Vec<f64>,
}

impl Watch {
    /// A play's watch: `notes` every judgment's time in the play
    /// (taps, holds' heads and ends; mines are not notes), in any order.
    pub fn new(rule: &Comeback, gauge: &Gauge, notes: &[f64]) -> Watch {
        let mut notes: Vec<f64> = notes.iter().copied().filter(|t| t.is_finite()).collect();
        notes.sort_by(f64::total_cmp);
        notes.dedup();
        let on = rule.enabled
            && gauge.can_fail
            && !gauge.lives
            && gauge.danger.is_some()
            && rule.per_play > 0;
        let most = rule.per_play.min(16) as usize;
        Watch {
            rule: rule.clone(),
            danger: gauge.danger.unwrap_or(0.0),
            on,
            found: Comebacks {
                near_fails: Vec::with_capacity(most + 1),
                comebacks: Vec::with_capacity(most),
                running: running(&notes, rule.break_after),
            },
            span: 0,
            t: f64::NEG_INFINITY,
            r: 0.0,
            life: None,
            below: VecDeque::with_capacity(16),
            floor: 0.0,
            armed: None,
            above_from: None,
            points: Vec::with_capacity(36),
        }
    }

    /// Whether it may still find a comeback.
    pub fn on(&self) -> bool {
        self.on
    }

    /// The life is `life` (0 to 1) from song time `t` on (the first given
    /// stands for the play's start too, as in [`comebacks`]): the
    /// comebacks reached by `t` and not said by an earlier call, in song
    /// time. A `t` before one given earlier changes nothing but the life.
    pub fn life(&mut self, t: f64, life: f64) -> &[f64] {
        let before = self.found.comebacks.len();
        if self.on {
            if self.life.is_none() {
                self.life = Some(life);
            }
            self.run_to(t);
            let fell = self.life.is_some_and(|l| l >= self.rule.brink) && life < self.rule.brink;
            if fell && self.on && self.armed.is_none() {
                self.armed = Some(self.r);
                self.found.near_fails.push(self.t);
            }
            self.life = Some(life);
        }
        &self.found.comebacks[before..]
    }

    /// The play over: run on to its last note with the life last given;
    /// the comebacks that reaches, as [`Watch::life`].
    pub fn finish(&mut self) -> &[f64] {
        let before = self.found.comebacks.len();
        if self.on && self.life.is_some() {
            self.run_to(f64::INFINITY);
        }
        &self.found.comebacks[before..]
    }

    /// What it found so far (with every running span).
    pub fn found(&self) -> &Comebacks {
        &self.found
    }

    /// Running time on to song time `to`, a piece at a time, cut where
    /// [`comebacks`] cuts it (a running span's ends, a life given).
    fn run_to(&mut self, to: f64) {
        while self.on && self.span < self.found.running.len() {
            let (a, b) = self.found.running[self.span];
            let t0 = self.t.max(a);
            if t0 >= to {
                break;
            }
            let t1 = b.min(to);
            if t1 > t0 {
                self.piece(t0, t1);
            }
            self.t = t1;
            if t1 < b {
                break;
            }
            self.span += 1;
        }
        self.t = self.t.max(to);
    }

    /// One piece of running time, song time `t0` to `t1`, at the life
    /// given.
    fn piece(&mut self, t0: f64, t1: f64) {
        let life = self.life.unwrap_or(1.0);
        let r0 = self.r;
        let r1 = r0 + (t1 - t0);
        self.r = r1;
        if life > self.rule.above {
            self.above_from.get_or_insert(r0);
        } else {
            self.above_from = None;
        }
        if let Some(armed) = self.armed {
            // The recovery: held its time from the near fail on.
            let Some(from) = self.above_from.map(|a| a.max(armed)) else {
                return;
            };
            if r1 - from >= self.rule.hold {
                let at = from + self.rule.hold;
                self.found.comebacks.push(t0 + (at - r0));
                self.floor = at;
                self.armed = None;
                self.below.clear();
                if self.found.comebacks.len() as u32 >= self.rule.per_play {
                    self.on = false;
                }
            }
            return;
        }
        if life >= self.danger {
            return;
        }
        match self.below.back_mut() {
            Some(last) if last.1 >= r0 => last.1 = r1,
            _ => self.below.push_back((r0, r1)),
        }
        let within = self.rule.within;
        while self.below.front().is_some_and(|&(_, b)| b <= r0 - within) {
            self.below.pop_front();
        }
        if let Some(p) = self.near_fail_in(r0, r1) {
            self.armed = Some(p);
            self.found.near_fails.push(t0 + (p - r0));
        }
    }

    /// Where in running time `r0..=r1` (a piece below the line) the near
    /// fail is reached, if it is: as [`near_fail`] finds it, between the
    /// same points.
    fn near_fail_in(&mut self, r0: f64, r1: f64) -> Option<f64> {
        let (floor, within, need) = (self.floor, self.rule.within, self.rule.near_fail);
        let below = &self.below;
        let m = |r: f64| {
            let lo = floor.max(r - within);
            below
                .iter()
                .map(|&(a, b)| (b.min(r) - a.max(lo)).max(0.0))
                .sum::<f64>()
        };
        self.points.clear();
        self.points.extend([r0, r1, floor + within]);
        for &(a, b) in below {
            self.points.extend([a + within, b + within]);
        }
        self.points.retain(|&p| p >= r0 && p <= r1);
        self.points.sort_by(f64::total_cmp);
        self.points.dedup();
        const EPS: f64 = 1e-9;
        for w in self.points.windows(2) {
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
}
