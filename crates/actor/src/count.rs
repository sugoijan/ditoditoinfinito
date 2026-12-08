//! A number that counts toward its value (round AN, 2026-11-28): the play
//! HUD's score runs toward the real one as a counter does, and the
//! results' numbers count up as their grade is revealed (`ddi_render`'s
//! HUD, `ddi_ui::screens::results_reveal`). The same kind of animation for
//! both, each with its own timings (the theme's `Count.*` and `Reveal.*`
//! metrics).
//!
//! Drawing only: what is counted is a number shown, never the value
//! judged, scored, kept or sent. A count is a pure function of the time
//! it is sampled at and of the second each change was set at: a counter
//! changes only when its target does, and between changes its number is
//! where its ease puts it at that second. So it shows the same at any
//! frame rate where the changes are set at seconds of their own (the
//! results' reveal sets them at its schedule's); the play HUD's score
//! sets each at the first frame that sees it (the frame does not carry
//! when the score changed), so two frame rates agree within a frame: a
//! judgment between frames starts counting at the next one.

/// How long a change of the number takes to count.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CountTiming {
    /// Seconds an ordinary change takes to count (`Count.Score.CatchUp`).
    pub catch_up: f32,
    /// Seconds a large change takes (`Count.Score.Large`): shorter, so
    /// that a number far from its value never stays far for long.
    pub large: f32,
    /// A change is large past this share of the number's size, the larger
    /// of where it is and where it goes (`Count.Score.LargeShare`).
    pub large_share: f32,
}

impl CountTiming {
    /// Seconds a count from `from` to `to` takes.
    pub fn seconds(&self, from: f64, to: f64) -> f64 {
        let jump = (to - from).abs();
        let size = from.abs().max(to.abs());
        let large = size > 0.0 && jump > size * f64::from(self.large_share);
        f64::from(if large { self.large } else { self.catch_up }).max(0.0)
    }
}

/// The ease every count follows: fast first, slowing into its value (a
/// cubic's ease out), `t` in `0..=1`.
pub fn ease_out(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// An ease in and out (a cubic's), `x` in `0..=1`: the results' lines
/// sliding to their new places.
pub fn ease_in_out(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

/// One count: from `from` to `to` over `seconds` from second `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Count {
    pub from: f64,
    pub to: f64,
    pub at: f64,
    pub seconds: f64,
}

impl Count {
    /// `value`, at rest, from `at`.
    pub fn still(value: f64, at: f64) -> Count {
        Count {
            from: value,
            to: value,
            at,
            seconds: 0.0,
        }
    }

    /// The number at second `now`: `from` until the count starts, `to`
    /// exactly once it has ended, between them on its ease, never past
    /// `to`.
    pub fn value(&self, now: f64) -> f64 {
        if self.rests(now) {
            return self.to;
        }
        if now <= self.at {
            return self.from;
        }
        let v = self.from + (self.to - self.from) * ease_out((now - self.at) / self.seconds);
        let (lo, hi) = if self.from <= self.to {
            (self.from, self.to)
        } else {
            (self.to, self.from)
        };
        v.clamp(lo, hi)
    }

    /// The count has ended at `now` (its number is `to`).
    pub fn rests(&self, now: f64) -> bool {
        self.seconds <= 0.0 || now >= self.at + self.seconds || self.from == self.to
    }
}

/// A number shown that runs toward the value it is given ([`Counter::set`])
/// on a [`CountTiming`], from wherever it is shown when the value changes:
/// never past it, exactly it once it rests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Counter {
    count: Count,
}

impl Counter {
    /// At rest on `value` from second `now`.
    pub fn new(value: f64, now: f64) -> Counter {
        Counter {
            count: Count::still(value, now),
        }
    }

    /// The value is `target` from second `now` on: the number counts to
    /// it from where it is shown now (nothing changes where it is the
    /// value already).
    pub fn set(&mut self, now: f64, target: f64, timing: &CountTiming) {
        if target == self.count.to {
            return;
        }
        let from = self.shown(now);
        self.count = Count {
            from,
            to: target,
            at: now,
            seconds: timing.seconds(from, target),
        };
    }

    /// The number shown at second `now`.
    pub fn shown(&self, now: f64) -> f64 {
        self.count.value(now)
    }

    /// The value it counts to.
    pub fn target(&self) -> f64 {
        self.count.to
    }

    /// It shows its value at `now`.
    pub fn rests(&self, now: f64) -> bool {
        self.count.rests(now)
    }

    /// Shows its value at once (the play's end; a skip).
    pub fn skip(&mut self) {
        self.count = Count::still(self.count.to, self.count.at);
    }

    /// The number shown at `now` as a whole number of the count's units:
    /// cut toward where it counts from, so that it is never past its
    /// value; the value itself once it rests.
    pub fn whole(&self, now: f64) -> f64 {
        if self.rests(now) {
            return self.count.to;
        }
        let v = self.shown(now);
        if self.count.to >= self.count.from {
            v.floor().min(self.count.to)
        } else {
            v.ceil().max(self.count.to)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMING: CountTiming = CountTiming {
        catch_up: 0.2,
        large: 0.1,
        large_share: 0.25,
    };

    /// The value a play's score has at second `t`: changes at multiples
    /// of a twelfth of a second (times both frame rates sample), a drop
    /// among them.
    fn value_at(t: f64) -> f64 {
        let step = (t * 12.0 + 1e-9).floor() as i64;
        let mut v = 0.0;
        for k in 1..=step.min(40) {
            v += if k == 17 { -14_400.0 } else { 7_060.0 };
        }
        v
    }

    /// The numbers a counter shows sampled at `hz`, at the seconds both
    /// rates share (every twelfth).
    fn shown_at(hz: u32) -> Vec<f64> {
        let mut c = Counter::new(0.0, 0.0);
        let mut out = Vec::new();
        let frames = 4 * hz;
        for f in 0..=frames {
            let t = f64::from(f) / f64::from(hz);
            c.set(t, value_at(t), &TIMING);
            if (f * 12).is_multiple_of(hz) {
                out.push(c.shown(t));
            }
        }
        out
    }

    /// The same numbers at 60 and at 144 frames a second, sampled at the
    /// same seconds, where the changes are set at seconds both rates
    /// sample: a count is a function of the time.
    #[test]
    fn the_same_numbers_at_any_frame_rate_for_changes_on_shared_seconds() {
        let (a, b) = (shown_at(60), shown_at(144));
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(&b) {
            assert!((x - y).abs() < 1e-6, "{x} {y}");
        }
        // And it lags its value as it counts.
        assert!(
            a.iter()
                .enumerate()
                .any(|(k, &v)| v != value_at(k as f64 / 12.0))
        );
    }

    /// A change between frames (a judgment at song 10.005 s) is set at
    /// the first frame that sees it: each rate's count is the one begun
    /// then, and two rates agree within a frame, between the count begun
    /// at the change and the one begun a 60 Hz frame later (review 2).
    #[test]
    fn a_change_between_frames_counts_from_the_next_frame() {
        let (at, to) = (10.005, 7_060.0);
        let ideal = |start: f64, t: f64| {
            Count {
                from: 0.0,
                to,
                at: start,
                seconds: TIMING.seconds(0.0, to),
            }
            .value(t)
        };
        let shown = |hz: u32| -> Vec<(f64, f64)> {
            let mut c = Counter::new(0.0, 0.0);
            let mut out = Vec::new();
            for f in 0..=11 * hz {
                let t = f64::from(f) / f64::from(hz);
                c.set(t, if t >= at { to } else { 0.0 }, &TIMING);
                if t >= 10.0 {
                    out.push((t, c.shown(t)));
                }
            }
            out
        };
        for hz in [60, 144] {
            let first = (at * f64::from(hz)).ceil() / f64::from(hz);
            for (t, v) in shown(hz) {
                assert_eq!(v, ideal(first, t), "{hz} Hz at {t}");
                assert!(v <= ideal(at, t) && v >= ideal(at + 1.0 / 60.0, t), "{hz} Hz at {t}");
            }
        }
        // Not the same numbers: the rates' first frames differ.
        let (a, b) = (shown(60), shown(144));
        let shared = 10.0 + 1.0 / 12.0;
        let a_at = a.iter().find(|(t, _)| (*t - shared).abs() < 1e-9).unwrap().1;
        let b_at = b.iter().find(|(t, _)| (*t - shared).abs() < 1e-9).unwrap().1;
        assert_ne!(a_at, b_at);
    }

    /// Never past the value it counts to, up or down; exactly it at rest.
    #[test]
    fn never_past_its_value_and_exact_at_rest() {
        let mut c = Counter::new(1_000.0, 0.0);
        c.set(0.0, 8_060.0, &TIMING);
        let mut last = 1_000.0;
        for i in 0..=30 {
            let t = i as f64 / 120.0;
            let v = c.shown(t);
            assert!((1_000.0..=8_060.0).contains(&v) && v >= last, "{v}");
            assert!(c.whole(t) <= 8_060.0 && c.whole(t) == c.whole(t).floor());
            last = v;
        }
        assert!(c.rests(0.2) && c.shown(0.2) == 8_060.0 && c.whole(0.2) == 8_060.0);
        // A drop counts down the same way, never below.
        c.set(1.0, 7_000.0, &TIMING);
        for i in 0..=30 {
            let t = 1.0 + i as f64 / 120.0;
            assert!((7_000.0..=8_060.0).contains(&c.shown(t)));
            assert!(c.whole(t) >= 7_000.0);
        }
        assert_eq!(c.shown(1.2), 7_000.0);
        // Changed in the middle of a count: from where it is shown.
        c.set(2.0, 9_000.0, &TIMING);
        let mid = c.shown(2.05);
        c.set(2.05, 8_000.0, &TIMING);
        assert_eq!(c.shown(2.05), mid);
        assert!(c.shown(2.1) >= 8_000.0 && c.shown(2.1) <= mid);
        assert_eq!(c.shown(2.5), 8_000.0);
    }

    /// A large change takes the shorter time; a small one the catch-up.
    #[test]
    fn a_large_change_counts_faster() {
        assert_eq!(TIMING.seconds(100_000.0, 107_060.0), 0.2_f32 as f64);
        assert_eq!(TIMING.seconds(0.0, 7_060.0), 0.1_f32 as f64);
        assert_eq!(TIMING.seconds(2_000_000.0, 1_400_000.0), 0.1_f32 as f64);
        assert_eq!(TIMING.seconds(5.0, 5.0), 0.2_f32 as f64);
    }

    /// A skip shows the value at once.
    #[test]
    fn a_skip_shows_the_value() {
        let mut c = Counter::new(0.0, 0.0);
        c.set(0.0, 500.0, &TIMING);
        assert!(!c.rests(0.01));
        c.skip();
        assert!(c.rests(0.01));
        assert_eq!(
            (c.shown(0.01), c.whole(0.01), c.target()),
            (500.0, 500.0, 500.0)
        );
        // Setting the value it has changes nothing.
        c.set(0.02, 500.0, &TIMING);
        assert!(c.rests(0.02));
    }

    #[test]
    fn a_count_rests_at_its_ends() {
        let c = Count {
            from: 10.0,
            to: 20.0,
            at: 1.0,
            seconds: 0.5,
        };
        assert_eq!(c.value(0.0), 10.0);
        assert_eq!(c.value(1.0), 10.0);
        assert!(c.value(1.25) > 10.0 && c.value(1.25) < 20.0);
        assert_eq!(c.value(1.5), 20.0);
        assert_eq!(Count::still(3.0, 0.0).value(-1.0), 3.0);
        assert_eq!(ease_out(0.0), 0.0);
        assert_eq!(ease_out(1.0), 1.0);
        assert_eq!(ease_out(2.0), 1.0);
    }
}
