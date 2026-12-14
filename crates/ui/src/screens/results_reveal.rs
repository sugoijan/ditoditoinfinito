//! The results' grade revealed (round AN, 2026-11-28; `docs/plans/theme.md`,
//! "The grade revealed"): on the results of a play just finished, the
//! grade climbs from the ruleset's worst toward its best, one step at a
//! time, slowing as it goes, and stops on the grade earned; the numbers
//! count up in step and are their values by the stop.
//!
//! The motion is a counter's wheel (the maintainer, 2026-11-29: "more
//! literally similar to a counter, like a vertical slide"): the grades
//! stand on a wheel seen through a window one grade tall, and each step
//! rolls it on by one, the grade shown sliding out and the next sliding
//! in. A roll not finished when the next begins carries on from where it
//! is (`ddi_actor::count`'s counts), so the fast steps low on the ladder
//! run into one another as a real counter's do.
//!
//! The suspense: when each grade comes is the ruleset's alone (its
//! ladder's length), never the play's, and the climb stops when the next
//! grade would have come. Before each step, and so before the stop, the
//! wheel strains toward the next grade for the same time, creeping a
//! little, the next grade's edge in the window: then it rolls through (a
//! step) or falls back and comes to rest, a little past and back (the
//! stop). Until that moment every play that reached the grade shown looks
//! the same ([`Schedule::at`] is the same for them). The numbers never say
//! more than the grade: while a grade is up they show that grade's floor's
//! share of their values ([`super::data::GradeReveal::shares`]), and count
//! the rest only as the grade lands.
//!
//! Under reduced motion (the maintainer, 2026-12-14: "I think reduced
//! motion should have the same waits, just with a non-animated or less
//! animated wheel") the schedule is the same: each grade comes, the climb
//! stops and the grade lands at the same instants ([`Schedule::still_at`]
//! reads them from [`Schedule::at`]). Only the drawing differs: no roll,
//! strain, creep, overshoot, flash or count. The window shows the grade
//! reached in place, changed by a cut at its step, but a grade that would
//! stand less than `Reveal.ReducedHold` (the laps, the climb's fastest
//! steps) is a still placeholder ([`PLACEHOLDER`]) instead, so the window
//! changes about three times a second at most; the grade stands dimmed
//! (`Reveal.ReducedDim`) until it lands, then fades to its full color as
//! the lamp and the next letter's line fade in; the numbers jump to each
//! grade's floor and to their values at the landing.
//!
//! Pure: a function of the seconds since the screen opened, so the same
//! at any frame rate. Every timing is the theme's (`Reveal.*`).

use ddi_actor::count::{Count, CountTiming, Counter, ease_out};

/// The reveal's timings and sizes (the theme's `Reveal.*`, `infinito.toml`
/// says each), in seconds but for the sizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevealTiming {
    /// After the screen opens, before the laps.
    pub delay: f64,
    /// The laps before the climb (the maintainer, 2026-11-29: "about 2
    /// laps quickly between all the single-letter grades before showing
    /// the final grade"): how many, a step's wait in them, and how many
    /// grades a lap runs through at most ([`lap_grades`]). The same for
    /// every play.
    pub laps: usize,
    pub lap_step: f64,
    pub lap_grades: usize,
    /// From the first grade to the ruleset's best.
    pub total: f64,
    /// The first step's wait and the last's (into the best grade); the
    /// waits between grow from one to the other.
    pub first: f64,
    pub last: f64,
    /// How long the wheel strains before each step (and the stop), at
    /// most `breath_share` of the wait.
    pub breath: f64,
    pub breath_share: f64,
    /// How far it creeps toward the next grade at the full strain, in
    /// grades (a strain shorter than `breath` creeps as much less).
    pub creep: f64,
    /// How long a roll to the next grade takes (the numbers count to its
    /// floor with it).
    pub roll: f64,
    /// The landing: the wheel coming to rest, the numbers counting to
    /// their values, the lamp and the next letter's line coming in.
    pub land: f64,
    /// How long the scores (the sum, the combo part, money: what does not
    /// give the grade away) take to count to their values from the
    /// screen's opening, through the laps.
    pub count: f64,
    /// A beat between the reveal's end (the grade at rest, every number
    /// tied to it counted) and the results' line.
    pub say_after: f64,
    /// How far the landing's color goes toward white as it begins.
    pub flash: f32,
    /// The wheel's pitch: a grade's height in the window (virtual pixels).
    pub pitch: f32,
    /// A better grade comes from below, the one shown going up; else (by
    /// default, the maintainer's pick, 2026-11-29) from above, the one
    /// shown going down.
    pub up: bool,
    /// Under reduced motion: how long a grade must stand before the next
    /// step for the window to show it (`Reveal.ReducedHold`); a shorter
    /// one is the placeholder. 0 shows every step, the laps' too; one
    /// longer than any wait, the landing alone.
    pub hold: f64,
    /// Under reduced motion: the grade's opacity until it lands
    /// (`Reveal.ReducedDim`); it fades to full over the landing.
    pub dim: f32,
}

/// What reduced motion shows in the window where no grade is shown: the
/// grade is still to come.
pub const PLACEHOLDER: &str = "?";

impl Default for RevealTiming {
    fn default() -> RevealTiming {
        RevealTiming {
            delay: 0.3,
            laps: 2,
            lap_step: 0.12,
            lap_grades: 5,
            total: 3.0,
            first: 0.12,
            last: 0.75,
            breath: 0.34,
            breath_share: 0.65,
            creep: 0.32,
            roll: 0.16,
            land: 0.5,
            count: 1.6,
            say_after: 0.0,
            flash: 0.3,
            pitch: 70.0,
            up: false,
            hold: 0.3,
            dim: 0.5,
        }
    }
}

impl RevealTiming {
    /// The look's (`Reveal.*`), else the defaults.
    pub fn from_env(env: &super::Env) -> RevealTiming {
        let d = RevealTiming::default();
        let m = |name: &str, default: f64| f64::from(env.metric(name, default as f32));
        RevealTiming {
            delay: m("Reveal.Delay", d.delay).max(0.0),
            laps: env.metric("Reveal.Laps", d.laps as f32).clamp(0.0, 8.0) as usize,
            lap_step: m("Reveal.LapStep", d.lap_step).max(0.0),
            lap_grades: env
                .metric("Reveal.LapGrades", d.lap_grades as f32)
                .clamp(1.0, 20.0) as usize,
            total: m("Reveal.Total", d.total).max(0.0),
            first: m("Reveal.First", d.first).max(0.0),
            last: m("Reveal.Last", d.last).max(0.0),
            breath: m("Reveal.Breath", d.breath).max(0.0),
            breath_share: m("Reveal.BreathShare", d.breath_share).clamp(0.0, 1.0),
            creep: m("Reveal.Creep", d.creep).clamp(0.0, 0.9),
            roll: m("Reveal.Roll", d.roll).max(0.0),
            land: m("Reveal.Land", d.land).max(0.0),
            count: m("Reveal.Count", d.count).max(0.0),
            say_after: m("Reveal.SayAfter", d.say_after).max(0.0),
            flash: env.metric("Reveal.Flash", d.flash).clamp(0.0, 1.0),
            pitch: env.metric("Reveal.Pitch", d.pitch).max(1.0),
            up: env.metric("Reveal.Up", 0.0) >= 0.5,
            hold: m("Reveal.ReducedHold", d.hold).max(0.0),
            dim: env.metric("Reveal.ReducedDim", d.dim).clamp(0.0, 1.0),
        }
    }
}

/// When each grade of a ladder comes, and where the climb stops.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    timing: RevealTiming,
    /// When the wheel's place `j + 1` comes (seconds since the screen
    /// opened): the laps' places, then each grade above the worst: the
    /// ruleset's alone.
    steps: Vec<f64>,
    /// The laps' places on the wheel, before the ladder's worst grade.
    laps: usize,
    /// The grade earned's place on the wheel.
    earned: usize,
}

/// What the reveal shows at a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The grade reached (its place in the ladder; the worst during the
    /// laps).
    pub grade: usize,
    /// The wheel's place on its tape ([`tape`]: the laps, then the
    /// ladder), in grades: `2.0` shows the tape's grade 2 at rest in the
    /// window, `2.25` a quarter of the way to the next.
    pub wheel: f64,
    /// The landing's progress, `0..=1`, once the climb stopped.
    pub land: Option<f32>,
    /// The share of their values the numbers tied to the wheel show (the
    /// percent and the accuracy: what the letters read).
    pub share: f64,
    /// The share of their values the scores show: counting from the
    /// screen's opening, the same whatever the grade.
    pub count: f64,
    /// Everything shown as it is.
    pub done: bool,
}

/// What reduced motion shows at a second ([`Schedule::still_at`]): the
/// same moments as [`Frame`]'s, the grade in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StillFrame {
    /// The grade reached, as [`Frame::grade`].
    pub grade: usize,
    /// The wheel's place shown in the window, at rest; none: the
    /// placeholder.
    pub shown: Option<usize>,
    /// The landing's progress, as [`Frame::land`].
    pub land: Option<f32>,
    /// The share of their values the numbers tied to the grade show:
    /// each grade's floor's at its step, theirs at the landing.
    pub share: f64,
    /// Everything shown as it is, as [`Frame::done`].
    pub done: bool,
}

/// The waits of `n` steps, growing from `first` to `last` as
/// `(i / n)^p` so that they add up to `total` (as near as they can: all
/// `first` at the least, all `last` at the most).
fn waits(n: usize, t: &RevealTiming) -> Vec<f64> {
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![t.last];
    }
    let (first, last) = (t.first, t.last.max(t.first));
    let at = |p: f64| -> Vec<f64> {
        (1..=n)
            .map(|i| first + (last - first) * (i as f64 / n as f64).powf(p))
            .collect()
    };
    let sum = |p: f64| at(p).iter().sum::<f64>();
    // The sum falls as p grows: bisected, in a fixed number of steps.
    let (mut lo, mut hi) = (0.0_f64, 64.0_f64);
    if sum(lo) <= t.total {
        return at(lo);
    }
    if sum(hi) >= t.total {
        return at(hi);
    }
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if sum(mid) > t.total {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(hi)
}

/// The strain's ease: in and out.
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A wheel coming to rest, `l` of the way through: 1 at the start, past
/// 0 once (a quarter of where it came from, the other way) and back, 0 at
/// the end.
pub fn settle(l: f64) -> f64 {
    let l = l.clamp(0.0, 1.0);
    (1.0 - l).powi(3) * (2.5 * std::f64::consts::PI * l).cos()
}

/// The ladder's places a lap runs through: its grades of one character
/// from the worst (DDI's D, C, B, A, S; ITG's D, C, B, A, S), `most` at
/// most; where it has fewer than two, its `most` lowest.
pub fn lap_grades(ladder: &[String], most: usize) -> Vec<usize> {
    let single: Vec<usize> = ladder
        .iter()
        .enumerate()
        .filter(|(_, g)| g.chars().count() == 1)
        .map(|(i, _)| i)
        .take(most)
        .collect();
    if single.len() >= 2 {
        single
    } else {
        (0..ladder.len().min(most)).collect()
    }
}

/// The wheel's tape: the lap's grades `laps` times over, then the ladder
/// (the last lap's best rolling on to the ladder's worst, as the lap
/// wraps).
pub fn tape(ladder: &[String], lap: &[usize], laps: usize) -> Vec<String> {
    let mut t: Vec<String> = Vec::with_capacity(lap.len() * laps + ladder.len());
    for _ in 0..laps {
        t.extend(lap.iter().filter_map(|&i| ladder.get(i).cloned()));
    }
    t.extend(ladder.iter().cloned());
    t
}

impl Schedule {
    /// A ladder of `len` grades (worst first) climbed to `earned`, after
    /// `timing.laps` laps of `lap` grades each.
    pub fn new(len: usize, earned: usize, lap: usize, timing: RevealTiming) -> Schedule {
        let laps = if len > 1 { lap * timing.laps } else { 0 };
        let mut at = timing.delay;
        let steps = std::iter::repeat_n(timing.lap_step, laps)
            .chain(waits(len.saturating_sub(1), &timing))
            .map(|w| {
                at += w;
                at
            })
            .collect();
        Schedule {
            timing,
            steps,
            laps,
            earned: laps + earned.min(len.saturating_sub(1)),
        }
    }

    /// The ladder's worst grade's place on the wheel (after the laps).
    pub fn offset(&self) -> usize {
        self.laps
    }

    /// When the climb stops: when the grade after the one earned would
    /// have come (the best: when it comes).
    pub fn stop(&self) -> f64 {
        self.steps
            .get(self.earned)
            .or(self.steps.last())
            .copied()
            .unwrap_or(self.timing.delay)
    }

    /// When everything is shown as it is.
    pub fn end(&self) -> f64 {
        (self.stop() + self.timing.land).max(self.timing.count)
    }

    /// The wait before grade `j` (from 1), and the strain's length in it.
    fn breath(&self, j: usize) -> f64 {
        let before = if j >= 2 {
            self.steps[j - 2]
        } else {
            self.timing.delay
        };
        let wait = self.steps[j - 1] - before;
        self.timing.breath.min(self.timing.breath_share * wait)
    }

    /// How far the wheel has crept toward grade `j` at `t` (0 where there
    /// is no grade `j`): the same whether `j` then comes.
    fn creep(&self, j: usize, t: f64) -> f64 {
        // None in the laps: the wheel does not hesitate there.
        if j <= self.laps || j > self.steps.len() || self.timing.breath <= 0.0 {
            return 0.0;
        }
        let b = self.breath(j);
        if b <= 0.0 {
            return 0.0;
        }
        let at = self.steps[j - 1];
        // A shorter strain creeps as much less.
        self.timing.creep * (b / self.timing.breath) * smooth((t - (at - b)) / b)
    }

    /// How many of the steps have come by `t`: they come at their times,
    /// to the grade earned (the best's own is its landing).
    fn passed(&self, t: f64) -> usize {
        let top = self.earned >= self.steps.len();
        let rolled = if top {
            self.earned.saturating_sub(1)
        } else {
            self.earned
        };
        self.steps[..rolled.min(self.steps.len())]
            .iter()
            .filter(|&&s| s <= t)
            .count()
    }

    /// What reduced motion shows `t` seconds after the screen opened: the
    /// moments [`Schedule::at`]'s (the grade reached, the landing, the
    /// end), so nothing waits more or less than with motion; the grade at
    /// rest in the window where it stands long enough
    /// (`Reveal.ReducedHold`), else the placeholder, the numbers
    /// at each grade's floor without counting, the scores at their values.
    pub fn still_at(&self, t: f64, shares: &[f64]) -> StillFrame {
        let f = self.at(t, shares);
        let share_of = |g: usize| shares.get(g).copied().unwrap_or(1.0).clamp(0.0, 1.0);
        let landed = f.land.is_some();
        let place = if landed { self.earned } else { self.passed(t) };
        // How long the place shown would stand: the wait to the next
        // step (the ladder's alone, whatever was earned: the stop comes
        // when that step would have).
        let stands = |p: usize| {
            let from = if p == 0 {
                self.timing.delay
            } else {
                self.steps[p - 1]
            };
            self.steps.get(p).map_or(f64::INFINITY, |next| next - from)
        };
        let shown = (landed || stands(place) >= self.timing.hold).then_some(place);
        // The numbers say no more than the window: a grade's floor where
        // it shows one, the worst's under the placeholder.
        let share = if landed {
            1.0
        } else if shown.is_some() {
            share_of(f.grade)
        } else {
            share_of(0)
        };
        StillFrame {
            grade: f.grade,
            shown,
            land: f.land,
            share,
            done: f.done,
        }
    }

    /// What shows `t` seconds after the screen opened, the numbers at
    /// `shares` (a grade's each, [`super::data::GradeReveal::shares`]).
    pub fn at(&self, t: f64, shares: &[f64]) -> Frame {
        // The scores: from the screen's opening, the grade's alone.
        let count = Count {
            from: 0.0,
            to: 1.0,
            at: 0.0,
            seconds: self.timing.count,
        }
        .value(t);
        let share_of = |g: usize| shares.get(g).copied().unwrap_or(1.0).clamp(0.0, 1.0);
        let stop = self.stop();
        let passed = self.passed(t);
        // The wheel: each roll a count from where the wheel is (its
        // creep with it) to the next grade; one not finished goes on from
        // where it is when the next begins.
        let mut wheel = Count::still(0.0, self.timing.delay);
        for (j, &s) in self.steps[..passed].iter().enumerate() {
            let from = wheel.value(s) + self.creep(j + 1, s);
            wheel = Count {
                from,
                to: (j + 1) as f64,
                at: s,
                seconds: self.timing.roll,
            };
        }
        // The numbers: each grade's share as it comes, their values at
        // the stop (one counter, as the play's score).
        let mut numbers = Counter::new(share_of(0), self.timing.delay);
        let roll = CountTiming {
            catch_up: self.timing.roll as f32,
            large: self.timing.roll as f32,
            large_share: f32::MAX,
        };
        // (Held at the worst grade's floor through the laps.)
        for (j, &s) in self.steps[..passed].iter().enumerate() {
            numbers.set(s, share_of((j + 1).saturating_sub(self.laps)), &roll);
        }
        if t >= stop {
            let land = CountTiming {
                catch_up: self.timing.land as f32,
                large: self.timing.land as f32,
                large_share: f32::MAX,
            };
            numbers.set(stop, 1.0, &land);
            let share = numbers.shown(t);
            let l = if self.timing.land > 0.0 {
                ((t - stop) / self.timing.land).clamp(0.0, 1.0)
            } else {
                1.0
            };
            // Coming to rest on the grade earned from where the wheel
            // was as it stopped: fallen back from its creep, or rolled
            // on to the best.
            let earned = self.earned as f64;
            let was = wheel.value(stop) + self.creep(passed + 1, stop);
            return Frame {
                grade: self.earned - self.laps,
                wheel: earned + (was - earned) * settle(l),
                land: Some(l as f32),
                share,
                count,
                done: l >= 1.0 && share >= 1.0 && count >= 1.0,
            };
        }
        Frame {
            grade: passed.saturating_sub(self.laps),
            wheel: wheel.value(t) + self.creep(passed + 1, t),
            land: None,
            share: numbers.shown(t),
            count,
            done: false,
        }
    }
}

/// How the grade is drawn at a frame: where the wheel is (in grades), how
/// far its color goes toward white, the lamp's and the next letter's
/// line's opacity, the grade's own opacity, and whether the window holds
/// the placeholder (reduced motion's, [`still_look`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradeLook {
    pub wheel: f64,
    pub flash: f32,
    pub after: f32,
    pub alpha: f32,
    pub placeholder: bool,
}

/// [`GradeLook`] of `f` under `t`.
pub fn look(f: &Frame, t: &RevealTiming) -> GradeLook {
    match f.land {
        Some(l) => GradeLook {
            wheel: f.wheel,
            flash: (1.0 - l).powi(2) * t.flash,
            after: ease_out(f64::from(l)) as f32,
            alpha: 1.0,
            placeholder: false,
        },
        None => GradeLook {
            wheel: f.wheel,
            flash: 0.0,
            after: 0.0,
            alpha: 1.0,
            placeholder: false,
        },
    }
}

/// [`GradeLook`] of reduced motion's `f` under `t`: the wheel at rest on
/// the place shown, never toward white; until the landing the grade (or
/// the placeholder) at `t.dim`, then fading to full over it as the lamp
/// and the next letter's line fade in, evenly (fades, as reduced motion's
/// screens make theirs: `transitions_whole`).
pub fn still_look(f: &StillFrame, t: &RevealTiming) -> GradeLook {
    let l = f.land.unwrap_or(0.0).clamp(0.0, 1.0);
    GradeLook {
        wheel: f.shown.unwrap_or(0) as f64,
        flash: 0.0,
        after: l,
        alpha: t.dim + (1.0 - t.dim) * l,
        placeholder: f.shown.is_none(),
    }
}

/// Where grade `g` stands in the window with the wheel at `wheel`: its
/// middle's distance from the window's middle, in virtual pixels (down
/// positive); a better grade below where `up`.
pub fn place(g: usize, wheel: f64, t: &RevealTiming) -> f32 {
    let d = (g as f64 - wheel) as f32 * t.pitch;
    if t.up { d } else { -d }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DDI's ladder: D, C, B, A, S, SS, SSS, Absolute Dito.
    const DDI: usize = 8;

    /// DDI's lap: D, C, B, A, S.
    const LAP: usize = 5;

    /// `len` grades climbed to `earned` after DDI's laps.
    fn sched(len: usize, earned: usize, t: RevealTiming) -> Schedule {
        Schedule::new(len, earned, LAP, t)
    }

    /// The ladder's worst grade's place on the wheel.
    fn off(t: &RevealTiming) -> f64 {
        (LAP * t.laps) as f64
    }

    fn shares() -> Vec<f64> {
        vec![0.0, 0.47, 0.67, 0.83, 0.98, 1.0, 1.0, 1.0]
    }

    /// Until the moment a step comes or does not, a play that stops on a
    /// grade looks as one that goes on: the same frames (the wheel, its
    /// creep, the numbers) at every second before it, whatever was earned
    /// above.
    #[test]
    fn nobody_can_tell_whether_the_last_change_comes() {
        for up in [false, true] {
            cannot_tell(RevealTiming {
                up,
                ..RevealTiming::default()
            });
        }
    }

    /// [`nobody_can_tell_whether_the_last_change_comes`] with the wheel
    /// turning as `t` says: the frames and where they put the grades in
    /// the window.
    fn cannot_tell(t: RevealTiming) {
        let shares = shares();
        let drawn = |f: &Frame| -> Vec<f32> {
            let at = f.wheel.floor().max(1.0) as usize;
            (at - 1..at + 3).map(|g| place(g, f.wheel, &t)).collect()
        };
        for earned in 0..DDI - 1 {
            let stops = sched(DDI, earned, t);
            let goes_on = sched(DDI, earned + 1, t);
            let moment = stops.stop();
            let mut s = 0.0;
            while s < moment {
                let (a, b) = (stops.at(s, &shares), goes_on.at(s, &shares));
                assert_eq!(a, b, "earned {earned} at {s}");
                assert_eq!(drawn(&a), drawn(&b), "earned {earned} at {s}");
                s += 1.0 / 240.0;
            }
            // The scores count alike whatever comes, after the moment too.
            for i in 0..=600 {
                let at = f64::from(i) / 100.0;
                assert_eq!(stops.at(at, &shares).count, goes_on.at(at, &shares).count);
            }
            // At the moment: one rolls on, one falls back to rest.
            let (a, b) = (
                stops.at(moment + 0.05, &shares),
                goes_on.at(moment + 0.05, &shares),
            );
            assert!(a.land.is_some() && a.wheel < b.wheel, "{a:?} {b:?}");
            assert!(b.wheel > off(&t) + earned as f64 + t.creep * 0.99, "{b:?}");
        }
    }

    /// The strain before the stop is the strain before a step: as long,
    /// as far; the wheel creeps toward the next grade, never reaching it.
    #[test]
    fn the_strain_before_the_stop_is_the_strain_before_a_step() {
        let t = RevealTiming::default();
        let stops = sched(DDI, 4, t);
        let steps = sched(DDI, 5, t);
        let just_before = stops.stop() - 1e-6;
        let (a, b) = (
            stops.at(just_before, &shares()),
            steps.at(just_before, &shares()),
        );
        assert_eq!(a, b);
        // Fully strained: as far as its breath allows (the breath into S
        // is shorter than the full one).
        let at = stops.offset() + 5;
        let full = t.creep * stops.breath(at) / t.breath;
        let rest = off(&t) + 4.0;
        assert!((a.wheel - (rest + full)).abs() < 1e-3, "{a:?}");
        // Half a strain before: about half way (eased in and out).
        let half = stops.at(stops.stop() - stops.breath(at) / 2.0, &shares());
        assert!((half.wheel - (rest + full / 2.0)).abs() < 1e-3, "{half:?}");
    }

    /// The wheel never jumps: from frame to frame it moves at most a
    /// roll's pace; it climbs one grade at a time; and it comes to rest
    /// exactly on the grade earned, past it once and back (falling back
    /// from a creep: a little below; rolled on to the best: a little
    /// above).
    #[test]
    fn the_wheel_rolls_and_comes_to_rest() {
        let t = RevealTiming::default();
        for earned in [0, 3, 4, DDI - 1] {
            let s = sched(DDI, earned, t);
            let mut last = s.at(0.0, &shares()).wheel;
            let (mut lowest_after, mut highest_after) = (f64::MAX, f64::MIN);
            let mut i = 0;
            while f64::from(i) / 480.0 <= s.end() + 0.1 {
                let at = f64::from(i) / 480.0;
                let f = s.at(at, &shares());
                assert!(
                    (f.wheel - last).abs() < 0.2,
                    "earned {earned} at {at}: {last} {}",
                    f.wheel
                );
                assert!(
                    f.wheel >= -0.1 && f.wheel <= off(&t) + earned as f64 + 0.5,
                    "earned {earned} at {at}: {f:?}"
                );
                if at > s.stop() + t.land * 0.2 {
                    lowest_after = lowest_after.min(f.wheel);
                    highest_after = highest_after.max(f.wheel);
                }
                last = f.wheel;
                i += 1;
            }
            let end = s.at(s.end(), &shares());
            let rest = off(&t) + earned as f64;
            assert!(end.done && end.wheel == rest, "{end:?}");
            if earned == DDI - 1 {
                assert!(highest_after > rest + 0.05, "{highest_after}");
            } else {
                assert!(lowest_after < rest - 0.005, "{lowest_after}");
            }
        }
    }

    /// The laps and the climb: the laps' steps at one pace, the climb's
    /// from it, slowing as it goes; the best `total` after the laps, the
    /// worst soon after them; the numbers at their values by the end.
    #[test]
    fn the_climb_slows_and_stops_on_the_grade() {
        let t = RevealTiming::default();
        let top = sched(DDI, DDI - 1, t);
        let laps = t.delay + off(&t) * t.lap_step;
        assert!(
            (top.stop() - (laps + t.total)).abs() < 1e-6,
            "{}",
            top.stop()
        );
        // The best lands about 5 s after the screen opens, the worst
        // about 2.3 s.
        assert!((top.end() - 5.0).abs() < 0.05, "{}", top.end());
        let low = sched(DDI, 0, t).end();
        assert!((2.0..2.4).contains(&low), "{low}");
        let waits: Vec<f64> = std::iter::once(t.delay)
            .chain(top.steps.iter().copied())
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| w[1] - w[0])
            .collect();
        assert!(waits.windows(2).all(|w| w[1] >= w[0] - 1e-12), "{waits:?}");
        let n = waits.len();
        assert!(
            waits[..LAP * t.laps]
                .iter()
                .all(|&w| (w - t.lap_step).abs() < 1e-9)
        );
        assert!(waits[n - 7] < waits[n - 1] / 4.0 && (waits[n - 1] - t.last).abs() < 1e-9);
        let mut last = 0;
        for i in 0..=400 {
            let f = top.at(i as f64 / 100.0, &shares());
            assert!(f.grade >= last && f.grade <= last + 1);
            last = f.grade;
        }
        let end = top.at(top.end(), &shares());
        assert!(end.done && end.share == 1.0 && end.grade == DDI - 1);
        // A long ladder (ITG's seventeen) takes no longer to its best.
        let itg = sched(17, 16, t);
        assert!((itg.stop() - (laps + t.total)).abs() < 1e-6);
    }

    /// The numbers never say more than the grade: a grade's share while
    /// it is up, their values only as it lands.
    #[test]
    fn the_numbers_wait_for_the_grade() {
        let t = RevealTiming::default();
        let s = sched(DDI, 3, t);
        let shares = shares();
        let held = s.at(s.stop() - 0.01, &shares);
        assert_eq!((held.grade, held.share), (3, 0.83));
        let landing = s.at(s.stop() + t.land / 2.0, &shares);
        assert!(landing.share > 0.83 && landing.share < 1.0);
        assert_eq!(s.at(s.end(), &shares).share, 1.0);
        // The scores: counting from the opening, theirs by the end of the
        // laps or soon after, long before the wheel stops.
        assert_eq!(s.at(0.0, &shares).count, 0.0);
        let early = s.at(t.count / 2.0, &shares).count;
        assert!(early > 0.5 && early < 1.0, "{early}");
        assert_eq!(s.at(t.count, &shares).count, 1.0);
        assert!(t.count < s.stop() - 0.5 && t.count < sched(DDI, 0, t).stop());
    }

    #[test]
    fn a_landing_s_look_and_the_wheel_s_places() {
        let t = RevealTiming::default();
        let s = sched(DDI, 4, t);
        let f = s.at(s.stop() - 1e-6, &shares());
        let l = look(&f, &t);
        assert_eq!((l.flash, l.after), (0.0, 0.0));
        let landing = look(&s.at(s.stop(), &shares()), &t);
        assert!(landing.flash > 0.0 && landing.after == 0.0);
        let done = look(&s.at(s.end(), &shares()), &t);
        assert_eq!(
            (done.wheel, done.flash, done.after),
            (off(&t) + 4.0, 0.0, 1.0)
        );
        // Grade 4 in the middle at rest, grade 5 a pitch above (by
        // default it comes from above), grade 3 a pitch below; the other
        // way with `up` on.
        assert!(!t.up);
        assert_eq!(place(4, 4.0, &t), 0.0);
        assert_eq!(place(5, 4.0, &t), -t.pitch);
        assert_eq!(place(3, 4.0, &t), t.pitch);
        let up = RevealTiming { up: true, ..t };
        assert_eq!(place(5, 4.0, &up), t.pitch);
        // Mirrored: the creep moves the grade shown toward where it goes
        // (down by default), the next grade's edge coming in from above;
        // the stop's fall-back takes it a little past rest the other way
        // (up), and the best's landing a little past it (down).
        let near = sched(DDI, 4, t);
        let strained = near.at(near.stop() - 1e-6, &shares());
        let k = near.offset() + 4;
        assert!(place(k, strained.wheel, &t) > 0.0 && place(k + 1, strained.wheel, &t) > -t.pitch);
        let dipped = (0..=100)
            .map(|i| near.at(near.stop() + t.land * f64::from(i) / 100.0, &shares()))
            .map(|f| place(k, f.wheel, &t))
            .fold(f32::MAX, f32::min);
        assert!(dipped < 0.0, "{dipped}");
        let top = sched(DDI, DDI - 1, t);
        let past = (0..=100)
            .map(|i| top.at(top.stop() + t.land * f64::from(i) / 100.0, &shares()))
            .map(|f| place(top.offset() + DDI - 1, f.wheel, &t))
            .fold(f32::MIN, f32::max);
        assert!(past > 0.0, "{past}");
        assert_eq!(settle(0.0), 1.0);
        assert!(settle(1.0).abs() < 1e-12);
        // One grade only: shown, then landed.
        let one = Schedule::new(1, 0, LAP, t);
        assert_eq!(one.stop(), t.delay);
        assert!(one.at(one.end(), &[1.0]).done);
    }

    /// Under reduced motion the same waits (the maintainer, 2026-12-14):
    /// at every instant the grade reached, the landing's progress and the
    /// end are the motion's, whatever `Reveal.ReducedHold` shows; the
    /// window at rest on a whole place, never toward white, the numbers
    /// only at a grade's floor or at their values.
    #[test]
    fn reduced_motion_keeps_the_waits() {
        let shares = shares();
        for hold in [0.0, 0.13, 0.3, 99.0] {
            let t = RevealTiming {
                hold,
                ..RevealTiming::default()
            };
            for (len, lap) in [(DDI, LAP), (17, LAP), (3, 3), (1, 1)] {
                for earned in 0..len {
                    let s = Schedule::new(len, earned, lap, t);
                    let mut i = 0;
                    while f64::from(i) / 240.0 <= s.end() + 0.2 {
                        let at = f64::from(i) / 240.0;
                        let (m, r) = (s.at(at, &shares), s.still_at(at, &shares));
                        assert_eq!(
                            (m.grade, m.land, m.done),
                            (r.grade, r.land, r.done),
                            "{hold} {len} {earned} at {at}"
                        );
                        let look = still_look(&r, &t);
                        assert_eq!(look.wheel.fract(), 0.0);
                        assert_eq!(look.flash, 0.0);
                        let floor = shares.get(r.grade).copied().unwrap_or(1.0);
                        assert!(
                            r.share == 1.0 || r.share == floor || r.share == shares[0],
                            "{hold} {len} {earned} at {at}: {r:?}"
                        );
                        i += 1;
                    }
                    // Done where the motion's is: at its end.
                    assert!(s.still_at(s.end() + 1e-3, &shares).done);
                    assert!(!s.still_at(s.end() - 1e-3, &shares).done);
                    // Nobody can tell whether the last change comes:
                    // until the stop, as a play that goes on.
                    if earned + 1 < len {
                        let on = Schedule::new(len, earned + 1, lap, t);
                        let mut i = 0;
                        while f64::from(i) / 240.0 < s.stop() {
                            let at = f64::from(i) / 240.0;
                            assert_eq!(s.still_at(at, &shares), on.still_at(at, &shares));
                            i += 1;
                        }
                    }
                }
            }
        }
    }

    /// The words the window shows of DDI's climb to A under `t`, each
    /// change once, with when it came.
    fn still_words(t: RevealTiming, len: usize, earned: usize) -> Vec<(String, f64)> {
        let ladder: Vec<String> = (0..len)
            .map(|g| {
                ["D", "C", "B", "A", "S", "SS", "SSS", "Absolute Dito"]
                    .get(g)
                    .map_or(format!("G{g}"), |w| w.to_string())
            })
            .collect();
        let lap = lap_grades(&ladder, t.lap_grades);
        let tape = tape(&ladder, &lap, t.laps);
        let s = Schedule::new(len, earned, lap.len(), t);
        let mut seen: Vec<(String, f64)> = Vec::new();
        let mut i = 0;
        while f64::from(i) / 960.0 <= s.end() {
            let at = f64::from(i) / 960.0;
            let f = s.still_at(at, &shares());
            let look = still_look(&f, &t);
            let word = if look.placeholder {
                PLACEHOLDER.to_string()
            } else {
                tape[look.wheel as usize].clone()
            };
            if seen.last().map(|(w, _)| w) != Some(&word) {
                seen.push((word, at));
            }
            if f.land.is_none() {
                assert_eq!((look.alpha, look.after), (t.dim, 0.0));
            }
            i += 1;
        }
        let end = still_look(&s.still_at(s.end(), &shares()), &t);
        assert_eq!((end.alpha, end.after, end.placeholder), (1.0, 1.0, false));
        seen
    }

    /// What `Reveal.ReducedHold` shows of DDI's climb to A: by default
    /// the placeholder through the laps and the climb's two fastest
    /// steps, then B and A in place at the motion's steps; 0 every step,
    /// the laps' too; just over the laps' step the whole climb; longer
    /// than any wait the landing alone. Dimmed until the landing, full at
    /// its end.
    #[test]
    fn reduced_motion_shows_the_steps_in_place() {
        let words = |hold: f64| -> Vec<String> {
            let t = RevealTiming {
                hold,
                ..RevealTiming::default()
            };
            still_words(t, DDI, 3).into_iter().map(|(w, _)| w).collect()
        };
        assert_eq!(words(0.3), ["?", "B", "A"]);
        assert_eq!(
            words(0.0),
            [
                "D", "C", "B", "A", "S", "D", "C", "B", "A", "S", "D", "C", "B", "A"
            ]
        );
        assert_eq!(words(0.13), ["?", "D", "C", "B", "A"]);
        assert_eq!(words(99.0), ["?", "A"]);
        // B comes in place at the motion's own step into it.
        let t = RevealTiming::default();
        let s = Schedule::new(DDI, 3, LAP, t);
        let into_b = s.steps[s.offset() + 1];
        assert!(still_look(&s.still_at(into_b - 1e-9, &shares()), &t).placeholder);
        let b = still_look(&s.still_at(into_b, &shares()), &t);
        assert_eq!(b.wheel, (s.offset() + 2) as f64);
    }

    /// By default the window changes no faster than `Reveal.ReducedHold`
    /// (about three times a second at most), on every grade of DDI's
    /// ladder and of a seventeen-grade one (ITG's length), whose climb
    /// starts at the laps' pace.
    #[test]
    fn reduced_motion_changes_slowly() {
        let t = RevealTiming::default();
        for len in [DDI, 17] {
            for earned in 0..len {
                let seen = still_words(t, len, earned);
                assert!(
                    seen.windows(2).all(|w| w[1].1 - w[0].1 >= t.hold - 2e-3),
                    "{len} {earned}: {seen:?}"
                );
                assert_eq!(seen[0].0, PLACEHOLDER, "{len} {earned}");
            }
        }
    }

    /// The laps: the single-letter grades (DDI's D to S, ITG's D, C, B,
    /// A, S), twice, then the ladder from its worst, the lap's best
    /// wrapping to it; the same for every play, the numbers held at the
    /// worst's floor, the wheel never hesitating (no creep) in them.
    #[test]
    fn the_laps_come_first_and_are_everyone_s() {
        let ddi: Vec<String> = ["D", "C", "B", "A", "S", "SS", "SSS", "Absolute Dito"]
            .map(String::from)
            .to_vec();
        assert_eq!(lap_grades(&ddi, 5), vec![0, 1, 2, 3, 4]);
        let itg: Vec<String> = [
            "D",
            "C-",
            "C",
            "C+",
            "B-",
            "B",
            "B+",
            "A-",
            "A",
            "A+",
            "S-",
            "S",
            "S+",
            "★",
            "★★",
            "★★★",
            "★★★★",
        ]
        .map(String::from)
        .to_vec();
        let lap = lap_grades(&itg, 5);
        assert_eq!(
            lap.iter().map(|&i| itg[i].as_str()).collect::<Vec<_>>(),
            ["D", "C", "B", "A", "S"]
        );
        // Fewer than two of one letter: the lowest.
        let words: Vec<String> = ["Low", "Mid", "High"].map(String::from).to_vec();
        assert_eq!(lap_grades(&words, 5), vec![0, 1, 2]);
        let tape = tape(&ddi, &[0, 1, 2, 3, 4], 2);
        assert_eq!(
            &tape[..12],
            ["D", "C", "B", "A", "S", "D", "C", "B", "A", "S", "D", "C"]
        );
        assert_eq!(tape.len(), 18);
        let t = RevealTiming::default();
        let laps_end = t.delay + off(&t) * t.lap_step;
        let a = sched(DDI, 0, t);
        let b = sched(DDI, DDI - 1, t);
        let mut s = 0.0;
        while s < laps_end {
            let (fa, fb) = (a.at(s, &shares()), b.at(s, &shares()));
            assert_eq!(fa, fb);
            assert_eq!((fa.grade, fa.share), (0, 0.0));
            // Never ahead of the roll it is in (no creep).
            assert!(
                fa.wheel <= ((s - t.delay) / t.lap_step).max(0.0) + 1e-9,
                "{s}: {fa:?}"
            );
            s += 1.0 / 240.0;
        }
        // Spinning: past the first lap by its middle.
        assert!(
            a.at(t.delay + off(&t) * t.lap_step / 2.0 + 0.2, &shares())
                .wheel
                > LAP as f64
        );
    }
}
