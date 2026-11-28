//! The results' grade revealed (round AN, 2026-11-28; `docs/plans/theme.md`,
//! "The grade revealed"): on the results of a play just finished, the
//! grade climbs from the ruleset's worst toward its best, one step at a
//! time, slowing as it goes, and stops on the grade earned; the numbers
//! count up in step and are their values by the stop.
//!
//! The suspense: when each grade comes is the ruleset's alone (its
//! ladder's length), never the play's, and the climb stops when the next
//! grade would have come; before each step, and so before the stop, the
//! grade gives the same sign for the same time. Until the moment a step
//! comes or does not, every play that reached the grade shown looks the
//! same ([`Schedule::at`] is the same for them). The numbers never say
//! more than the grade: while a grade is up they show that grade's floor's
//! share of their values ([`super::data::GradeReveal::shares`]), and count
//! the rest only as the grade lands.
//!
//! Pure: a function of the seconds since the screen opened, so the same
//! at any frame rate. Every timing is the theme's (`Reveal.*`).

use ddi_actor::count::{CountTiming, Counter, ease_out};

/// The sign a grade gives before it may change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    /// It swells, brightening, as a breath held.
    Swell,
    /// The next grade's ghost comes up behind it.
    Ghost,
}

/// The reveal's timings (the theme's `Reveal.*`, `infinito.toml` says
/// each), in seconds but for the sizes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RevealTiming {
    /// After the screen opens, before the climb.
    pub delay: f64,
    /// From the first grade to the ruleset's best.
    pub total: f64,
    /// The first step's wait and the last's (into the best grade); the
    /// waits between grow from one to the other.
    pub first: f64,
    pub last: f64,
    /// How long the sign is held before each step (and the stop), at
    /// most `breath_share` of the wait.
    pub breath: f64,
    pub breath_share: f64,
    pub sign: Sign,
    /// How much the grade grows at the full breath (the swell's).
    pub swell: f32,
    /// The ghost's opacity at the full breath, and its size as it
    /// starts (it comes down to 1 + `(ghost_zoom - 1) / 4`, around the
    /// grade).
    pub ghost: f32,
    pub ghost_zoom: f32,
    /// How much a step pops the grade, and over how long (the numbers
    /// count to the new grade's floor over it).
    pub pop: f32,
    pub step: f64,
    /// The final grade's settle; the numbers count to their values over
    /// it, the lamp and the next letter's line come in.
    pub land: f64,
}

impl Default for RevealTiming {
    fn default() -> RevealTiming {
        RevealTiming {
            delay: 0.3,
            total: 2.2,
            first: 0.06,
            last: 0.62,
            breath: 0.34,
            breath_share: 0.65,
            sign: Sign::Swell,
            swell: 0.18,
            ghost: 0.45,
            ghost_zoom: 1.6,
            pop: 0.16,
            step: 0.14,
            land: 0.5,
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
            total: m("Reveal.Total", d.total).max(0.0),
            first: m("Reveal.First", d.first).max(0.0),
            last: m("Reveal.Last", d.last).max(0.0),
            breath: m("Reveal.Breath", d.breath).max(0.0),
            breath_share: m("Reveal.BreathShare", d.breath_share).clamp(0.0, 1.0),
            sign: if env.metric("Reveal.Sign", 0.0) >= 0.5 {
                Sign::Ghost
            } else {
                Sign::Swell
            },
            swell: env.metric("Reveal.Swell", d.swell),
            ghost: env.metric("Reveal.Ghost", d.ghost),
            ghost_zoom: env.metric("Reveal.GhostZoom", d.ghost_zoom),
            pop: env.metric("Reveal.Pop", d.pop),
            step: m("Reveal.Step", d.step).max(0.0),
            land: m("Reveal.Land", d.land).max(0.0),
        }
    }
}

/// When each grade of a ladder comes, and where the climb stops.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    timing: RevealTiming,
    /// When grade `j + 1` comes (seconds since the screen opened), for
    /// each grade above the worst: the ruleset's alone.
    steps: Vec<f64>,
    earned: usize,
}

/// What the reveal shows at a second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    /// The grade shown (its place in the ladder).
    pub grade: usize,
    /// The sign before the next change, `0..=1` (eased); 0 once landed.
    pub sign: f32,
    /// The grade the sign is toward (the ghost's), while there is one.
    pub next: Option<usize>,
    /// A step's pop, 1 as it comes, to 0.
    pub pop: f32,
    /// The landing's progress, `0..=1`, once the climb stopped.
    pub land: Option<f32>,
    /// The share of their values the numbers show.
    pub share: f64,
    /// Everything shown as it is.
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

/// The sign's ease: in and out.
fn smooth(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Schedule {
    /// A ladder of `len` grades (worst first) climbed to `earned`.
    pub fn new(len: usize, earned: usize, timing: RevealTiming) -> Schedule {
        let mut at = timing.delay;
        let steps = waits(len.saturating_sub(1), &timing)
            .into_iter()
            .map(|w| {
                at += w;
                at
            })
            .collect();
        Schedule {
            timing,
            steps,
            earned: earned.min(len.saturating_sub(1)),
        }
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
        self.stop() + self.timing.land
    }

    /// The wait before grade `j` (from 1), and the sign's length in it.
    fn breath(&self, j: usize) -> f64 {
        let before = if j >= 2 {
            self.steps[j - 2]
        } else {
            self.timing.delay
        };
        let wait = self.steps[j - 1] - before;
        self.timing.breath.min(self.timing.breath_share * wait)
    }

    /// What shows `t` seconds after the screen opened, the numbers at
    /// `shares` (a grade's each, [`super::data::GradeReveal::shares`]).
    pub fn at(&self, t: f64, shares: &[f64]) -> Frame {
        let share_of = |g: usize| shares.get(g).copied().unwrap_or(1.0).clamp(0.0, 1.0);
        let stop = self.stop();
        // The steps come at their times, to the grade earned.
        let passed = self.steps[..self.earned.min(self.steps.len())]
            .iter()
            .take_while(|&&s| s <= t)
            .count();
        // The numbers: each grade's share as it comes, their values at
        // the stop (one counter, as the play's score).
        let mut numbers = Counter::new(share_of(0), self.timing.delay);
        let step = CountTiming {
            catch_up: self.timing.step as f32,
            large: self.timing.step as f32,
            large_share: f32::MAX,
        };
        for (j, &s) in self.steps[..passed].iter().enumerate() {
            numbers.set(s, share_of(j + 1), &step);
        }
        if t >= stop {
            let land = CountTiming {
                catch_up: self.timing.land as f32,
                large: self.timing.land as f32,
                large_share: f32::MAX,
            };
            numbers.set(stop, 1.0, &land);
        }
        let share = numbers.shown(t);
        let pop = match passed {
            0 => 0.0,
            j => {
                (1.0 - (t - self.steps[j - 1]) / self.timing.step.max(1e-6)).clamp(0.0, 1.0) as f32
            }
        };
        if t >= stop {
            let l = if self.timing.land > 0.0 {
                ((t - stop) / self.timing.land).clamp(0.0, 1.0)
            } else {
                1.0
            };
            return Frame {
                grade: self.earned,
                sign: 0.0,
                next: None,
                pop,
                land: Some(l as f32),
                share,
                done: l >= 1.0 && share >= 1.0,
            };
        }
        // Before the next change: the sign, the same whether it comes.
        let next = passed + 1;
        let sign = if next <= self.steps.len() {
            let b = self.breath(next);
            let at = self.steps[next - 1];
            if b > 0.0 {
                smooth((t - (at - b)) / b) as f32
            } else {
                0.0
            }
        } else {
            0.0
        };
        Frame {
            grade: passed,
            sign,
            next: (next <= self.steps.len()).then_some(next),
            pop,
            land: None,
            share,
            done: false,
        }
    }
}

/// How the grade is drawn at a frame: its zoom (1 at rest), how far its
/// color goes toward white, and the ghost (its grade, opacity, zoom).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradeLook {
    pub zoom: f32,
    pub flash: f32,
    pub ghost: Option<(usize, f32, f32)>,
    /// The lamp's and the next letter's line's opacity.
    pub after: f32,
}

/// [`GradeLook`] of `f` under `t`'s sign.
pub fn look(f: &Frame, t: &RevealTiming) -> GradeLook {
    let pop = 1.0 + t.pop * f.pop * f.pop;
    match f.land {
        Some(l) => {
            // The breath let go: back to rest with a small settle under
            // it, a flash fading.
            let held = match t.sign {
                Sign::Swell => t.swell,
                Sign::Ghost => 0.0,
            };
            let settle = (1.0 - l).powi(2) * (2.5 * std::f32::consts::PI * l).cos();
            let thud = 0.05 * (std::f32::consts::PI * l).sin() * (1.0 - l);
            GradeLook {
                zoom: (1.0 + held * settle - thud).max(0.5) * pop,
                flash: (1.0 - l).powi(2) * 0.6,
                ghost: None,
                after: ease_out(f64::from(l)) as f32,
            }
        }
        None => match t.sign {
            Sign::Swell => GradeLook {
                zoom: (1.0 + t.swell * f.sign) * pop,
                flash: 0.45 * f.sign,
                ghost: None,
                after: 0.0,
            },
            Sign::Ghost => GradeLook {
                zoom: pop,
                flash: 0.15 * f.sign,
                ghost: f.next.filter(|_| f.sign > 0.0).map(|n| {
                    let from = t.ghost_zoom - 1.0;
                    (n, t.ghost * f.sign, 1.0 + from * (1.0 - 0.75 * f.sign))
                }),
                after: 0.0,
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// DDI's ladder: D, C, B, A, S, SS, SSS, Absolute Dito.
    const DDI: usize = 8;

    fn shares() -> Vec<f64> {
        vec![0.0, 0.47, 0.67, 0.83, 0.98, 1.0, 1.0, 1.0]
    }

    /// Until the moment a step comes or does not, a play that stops on a
    /// grade looks as one that goes on: the same frames at every second
    /// before it, whatever was earned above.
    #[test]
    fn nobody_can_tell_whether_the_last_change_comes() {
        let t = RevealTiming::default();
        let shares = shares();
        for earned in 0..DDI - 1 {
            let stops = Schedule::new(DDI, earned, t);
            let goes_on = Schedule::new(DDI, earned + 1, t);
            let moment = stops.stop();
            let mut s = 0.0;
            while s < moment {
                let (a, b) = (stops.at(s, &shares), goes_on.at(s, &shares));
                // The numbers too, but where the higher grade's share is
                // not yet counted (it is the same until then).
                assert_eq!(a, b, "earned {earned} at {s}");
                s += 1.0 / 240.0;
            }
            // At the moment: one steps, one lands.
            assert_eq!(stops.at(moment, &shares).land, Some(0.0));
            assert_eq!(goes_on.at(moment, &shares).grade, earned + 1);
        }
    }

    /// The sign before the stop is the sign before a step: held as long,
    /// as far.
    #[test]
    fn the_wait_before_the_stop_is_the_wait_before_a_step() {
        let t = RevealTiming::default();
        let stops = Schedule::new(DDI, 4, t);
        let steps = Schedule::new(DDI, 5, t);
        let just_before = stops.stop() - 1e-6;
        let (a, b) = (
            stops.at(just_before, &shares()),
            steps.at(just_before, &shares()),
        );
        assert!(a.sign > 0.99 && a.sign == b.sign && a.next == Some(5));
        // Half a breath before: half held.
        let half = stops.at(stops.stop() - stops.breath(5) / 2.0, &shares());
        assert!((half.sign - 0.5).abs() < 0.01, "{}", half.sign);
    }

    /// The climb: one grade at a time, never down, slowing as it goes;
    /// the best about `total` after the first, the worst at once or
    /// nearly; the numbers at their values by the end.
    #[test]
    fn the_climb_slows_and_stops_on_the_grade() {
        let t = RevealTiming::default();
        let top = Schedule::new(DDI, DDI - 1, t);
        assert!(
            (top.stop() - (t.delay + t.total)).abs() < 1e-6,
            "{}",
            top.stop()
        );
        let waits: Vec<f64> = std::iter::once(t.delay)
            .chain(top.steps.iter().copied())
            .collect::<Vec<_>>()
            .windows(2)
            .map(|w| w[1] - w[0])
            .collect();
        assert!(waits.windows(2).all(|w| w[1] >= w[0]), "{waits:?}");
        assert!(waits[0] < waits[6] / 4.0 && (waits[6] - t.last).abs() < 1e-9);
        let bottom = Schedule::new(DDI, 0, t);
        assert!(bottom.stop() < 0.45, "{}", bottom.stop());
        let mut last = 0;
        for i in 0..=400 {
            let f = top.at(i as f64 / 100.0, &shares());
            assert!(f.grade >= last && f.grade <= last + 1);
            last = f.grade;
        }
        let end = top.at(top.end(), &shares());
        assert!(end.done && end.share == 1.0 && end.grade == DDI - 1);
        // A long ladder (ITG's seventeen) takes no longer to its best.
        let itg = Schedule::new(17, 16, t);
        assert!((itg.stop() - (t.delay + t.total)).abs() < 1e-6);
    }

    /// The numbers never say more than the grade: a grade's share while
    /// it is up, their values only as it lands.
    #[test]
    fn the_numbers_wait_for_the_grade() {
        let t = RevealTiming::default();
        let s = Schedule::new(DDI, 3, t);
        let shares = shares();
        let held = s.at(s.stop() - 0.01, &shares);
        assert_eq!((held.grade, held.share), (3, 0.83));
        let landing = s.at(s.stop() + t.land / 2.0, &shares);
        assert!(landing.share > 0.83 && landing.share < 1.0);
        assert_eq!(s.at(s.end(), &shares).share, 1.0);
        // The same at 60 and 144 frames a second (a function of time).
        for k in 0..=24 {
            let at = f64::from(k) / 12.0;
            assert_eq!(s.at(at, &shares), s.at(at, &shares));
        }
    }

    #[test]
    fn the_looks_of_a_sign_and_a_landing() {
        let swell = RevealTiming::default();
        let ghost = RevealTiming {
            sign: Sign::Ghost,
            ..swell
        };
        let s = Schedule::new(DDI, 4, swell);
        let f = s.at(s.stop() - 1e-6, &shares());
        let l = look(&f, &swell);
        assert!(l.zoom > 1.1 && l.ghost.is_none() && l.after == 0.0);
        let g = look(&f, &ghost);
        assert_eq!(g.ghost.map(|(n, ..)| n), Some(5));
        let done = look(&s.at(s.end(), &shares()), &swell);
        assert!((done.zoom - 1.0).abs() < 1e-4 && done.flash == 0.0 && done.after == 1.0);
        // One grade only: shown, then landed.
        let one = Schedule::new(1, 0, swell);
        assert_eq!(one.stop(), swell.delay);
        assert!(one.at(one.end(), &[1.0]).done);
    }
}
