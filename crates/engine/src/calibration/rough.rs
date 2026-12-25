//! The rough check of a sound output (an experiment, the experimental
//! settings' `sound.check`; every number PROPOSED): one short run of
//! clicks, every press's time kept, one result worked out at its end.
//! Nothing moves while it runs, unlike [`super::Calibrator`]'s tests, so
//! the player's own rhythm is all it hears.
//!
//! A click and a press belong together within [`RANGE`]. The chart keeps
//! every gap wider than twice that, and three clicks and a pause are not
//! periodic: a player later than the range presses nearer to the *next*
//! click after the first two and into the pause after the third, so that
//! each group's first click has no press. Those misses are looked at
//! before any mean is ([`Rough::measure`]).

use super::{MAX_SD, trimmed_mean_sd};

/// The largest delay a run can measure (seconds), on each side of a click.
/// PROPOSED.
pub const RANGE: f64 = 0.3;
/// The clicks at the start whose presses are not counted: the first group,
/// which the player listens to. PROPOSED.
pub const LISTEN: usize = 3;
/// A result nearer to zero than this changes nothing (seconds). PROPOSED.
pub const FLOOR: f64 = 0.04;
/// This many clicks gone by without a single press: the player does not
/// hear them. PROPOSED.
pub const SILENT_CLICKS: usize = 6;
/// Presses that came this long after their click, one like the other, are
/// taken for a sound that is later than the range (seconds). PROPOSED.
pub const FAR: f64 = 0.25;
/// More presses than this share of the clicks are not a player following
/// them. PROPOSED.
pub const MASHED: f64 = 1.5;

/// What a run came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The presses are a steady [`FLOOR`] or more off: worth setting.
    Off,
    /// Steady, and nearer than that.
    Fine,
    /// No press at all.
    Silent,
    /// Steady, but later than the range.
    TooLate,
    /// Too many clicks missed, or the presses too scattered.
    Uneven,
}

/// A run's measure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measured {
    pub verdict: Verdict,
    /// Seconds the presses came after the clicks they belong to (negative:
    /// before), without the extremes; for [`Verdict::TooLate`], after the
    /// click before each.
    pub mean: f64,
    /// Their spread (seconds).
    pub sd: f64,
    /// The counted clicks that had a press, and that had none.
    pub hits: u32,
    pub misses: u32,
}

/// A run: its clicks, and the presses as they come.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rough {
    /// Song seconds, rising.
    clicks: Vec<f64>,
    /// As heard, song seconds.
    presses: Vec<f64>,
}

impl Rough {
    pub fn new(clicks: Vec<f64>) -> Rough {
        Rough {
            clicks,
            presses: Vec::new(),
        }
    }

    /// A press at song second `t`.
    pub fn press(&mut self, t: f64) {
        self.presses.push(t);
    }

    /// Whether, at song second `now`, enough clicks went by without a
    /// press to stop.
    pub fn silent(&self, now: f64) -> bool {
        self.presses.is_empty()
            && self
                .clicks
                .get(SILENT_CLICKS - 1)
                .is_some_and(|c| now > c + RANGE)
    }

    /// Whether, at song second `now`, the presses count: the first click
    /// that does and its [`RANGE`] are over. What the sound was before that
    /// is in one press at most, which is dropped with the extremes
    /// ([`Rough::measure`]). (At the click itself it would be too soon: a
    /// sound whose delay is not taken off is heard that much later than
    /// `now` says.)
    pub fn counts(&self, now: f64) -> bool {
        (self.clicks.get(LISTEN)).is_some_and(|c| now > c + RANGE)
    }

    /// The run's result, from every press so far.
    pub fn measure(&self) -> Measured {
        let counted = self.clicks.get(LISTEN..).unwrap_or_default();
        let from = counted.first().map_or(0.0, |c| c - RANGE);
        let presses: Vec<f64> = (self.presses.iter().copied())
            .filter(|p| *p >= from)
            .collect();
        // Each click's nearest press, which is no other click's: the gaps
        // are wider than twice the range.
        let errors: Vec<f64> = (counted.iter())
            .filter_map(|c| {
                (presses.iter().map(|p| p - c))
                    .filter(|d| d.abs() <= RANGE)
                    .min_by(|a, b| a.abs().total_cmp(&b.abs()))
            })
            .collect();
        let hits = errors.len() as u32;
        let misses = counted.len() as u32 - hits;
        let of = |verdict, (mean, sd, _): (f64, f64, usize)| Measured {
            verdict,
            mean,
            sd,
            hits,
            misses,
        };
        let near = trimmed_mean_sd(&errors);
        if self.presses.is_empty() {
            return of(Verdict::Silent, near);
        }
        let clicks = counted.len() as f64;
        // The misses before any result: past the range the hits that are
        // left look like early ones.
        if super::high_miss_rate(hits, misses) {
            let lags: Vec<f64> = (presses.iter())
                .filter_map(|p| Some(p - self.clicks.iter().rfind(|c| *c <= p)?))
                .collect();
            let late = trimmed_mean_sd(&lags);
            let steady = lags.len() as f64 >= clicks * 0.75 && late.1 <= MAX_SD;
            return if steady && late.0 >= FAR {
                of(Verdict::TooLate, late)
            } else {
                of(Verdict::Uneven, near)
            };
        }
        if near.1 > MAX_SD || presses.len() as f64 > clicks * MASHED {
            return of(Verdict::Uneven, near);
        }
        if near.0.abs() >= FLOOR {
            of(Verdict::Off, near)
        } else {
            of(Verdict::Fine, near)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Six groups of three clicks and a pause at 90 BPM.
    fn clicks() -> Vec<f64> {
        (0..18)
            .map(|i| f64::from(i / 3 * 4 + i % 3) * 60.0 / 90.0)
            .collect()
    }

    fn run(late: impl Fn(usize) -> Option<f64>) -> Measured {
        let mut r = Rough::new(clicks());
        for (i, c) in clicks().into_iter().enumerate() {
            if let Some(d) = late(i) {
                r.press(c + d);
            }
        }
        r.measure()
    }

    /// A few milliseconds either way, as a steady player's.
    fn jitter(i: usize) -> f64 {
        [0.012, -0.009, 0.004, -0.014, 0.007][i % 5]
    }

    #[test]
    fn a_steady_player_is_measured_and_a_small_result_changes_nothing() {
        for (ms, verdict) in [
            (0.0, Verdict::Fine),
            (30.0, Verdict::Fine),
            (45.0, Verdict::Off),
            (80.0, Verdict::Off),
            (150.0, Verdict::Off),
            (280.0, Verdict::Off),
            (-30.0, Verdict::Fine),
            (-100.0, Verdict::Off),
        ] {
            let m = run(|i| Some(ms / 1000.0 + jitter(i)));
            assert_eq!(m.verdict, verdict, "{ms}: {m:?}");
            assert!((m.mean * 1000.0 - ms).abs() < 3.0, "{ms}: {m:?}");
            assert_eq!((m.hits, m.misses), (15, 0));
        }
    }

    /// Later than the range, the presses near the next click look early
    /// and steady: the clicks without one say what they are.
    #[test]
    fn a_sound_later_than_the_range_is_never_a_result() {
        for ms in [310.0, 340.0, 400.0, 450.0, 500.0, 560.0] {
            let m = run(|i| Some(ms / 1000.0 + jitter(i)));
            assert_eq!(m.verdict, Verdict::TooLate, "{ms}: {m:?}");
            assert!((m.mean * 1000.0 - ms).abs() < 5.0, "{ms}: {m:?}");
        }
        // Near its edge: a result, or too late; never anything else.
        for ms in 285..315 {
            let m = run(|i| Some(f64::from(ms) / 1000.0 + jitter(i)));
            assert!(
                matches!(m.verdict, Verdict::Off | Verdict::TooLate),
                "{ms}: {m:?}"
            );
            assert!(m.mean > 0.26, "{ms}: {m:?}");
        }
        // One click late is no delay either: the pauses say so.
        assert_eq!(run(|_| Some(60.0 / 90.0)).verdict, Verdict::Uneven);
    }

    #[test]
    fn uneven_presses_are_no_result() {
        // Scattered.
        let m = run(|i| Some([0.2, -0.15, 0.1, -0.22, 0.02][i % 5]));
        assert_eq!(m.verdict, Verdict::Uneven, "{m:?}");
        // Given up half way.
        let m = run(|i| (i < 10).then_some(0.1));
        assert_eq!(m.verdict, Verdict::Uneven, "{m:?}");
        // Mashed: a press is always near.
        let mut r = Rough::new(clicks());
        for i in 0..160 {
            r.press(f64::from(i) * 0.1);
        }
        assert_eq!(r.measure().verdict, Verdict::Uneven);
        // One slip in a steady run, and one click missed, are forgiven.
        let m = run(|i| (i != 9).then_some(if i == 5 { -0.2 } else { 0.1 + jitter(i) }));
        assert_eq!(m.verdict, Verdict::Off, "{m:?}");
        assert!((m.mean - 0.1).abs() < 0.005, "{m:?}");
        // A tap in every pause too: they follow the beat.
        let mut r = Rough::new(clicks());
        for i in 0..24 {
            r.press(f64::from(i) * 60.0 / 90.0);
        }
        assert_eq!(r.measure().verdict, Verdict::Fine);
    }

    /// Until the presses count, a sound of any delay is in the first of
    /// them alone, and that one changes no result.
    #[test]
    fn what_came_before_the_presses_count_changes_no_result() {
        let r = Rough::new(clicks());
        let first = clicks()[LISTEN];
        assert!(!r.counts(0.0) && !r.counts(first) && !r.counts(first + 0.29));
        assert!(r.counts(first + 0.31) && r.counts(100.0));
        assert!(first + RANGE < clicks()[LISTEN + 1] - RANGE);
        assert!(!Rough::default().counts(100.0));
        for steady in [0.0, 0.1, -0.1] {
            let clean = run(|i| Some(steady + jitter(i)));
            for ms in [50.0, 100.0, 200.0, 300.0, 400.0] {
                let late = |i| if i <= LISTEN { ms / 1000.0 } else { 0.0 };
                let m = run(|i| Some(steady + jitter(i) + late(i)));
                assert_eq!(m.verdict, clean.verdict, "{steady} {ms}: {m:?}");
                assert!((m.mean - clean.mean).abs() < 0.004, "{steady} {ms}: {m:?}");
            }
        }
    }

    #[test]
    fn no_press_stops_after_six_clicks() {
        let mut r = Rough::new(clicks());
        let sixth = clicks()[SILENT_CLICKS - 1];
        assert!(!r.silent(sixth + 0.2));
        assert!(r.silent(sixth + 0.31));
        assert_eq!(r.measure().verdict, Verdict::Silent);
        r.press(sixth);
        assert!(!r.silent(100.0));
        assert_eq!(r.measure().verdict, Verdict::Uneven);
    }

    /// The first group is listened to: its presses count for nothing.
    #[test]
    fn the_first_group_is_not_counted() {
        let m = run(|i| (i >= 3).then_some(0.1));
        assert_eq!((m.verdict, m.hits), (Verdict::Off, 15));
        let wild = run(|i| Some(if i < 3 { 0.25 - 0.2 * i as f64 } else { 0.1 }));
        assert_eq!(wild, m);
    }
}
