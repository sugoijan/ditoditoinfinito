//! The web's audio clock, as arithmetic: one reading of the browser's
//! clocks ([`Reading`], `crates/web/src/web/audio.rs` takes them) made
//! into the [`ClockSample`] judging runs on, and, for Settings'
//! Diagnostics alone, how much of the sound output's delay that sample
//! really takes off a press's time ([`WebClock::taken_off`]).

use std::collections::VecDeque;

use crate::{ClockSample, HostTime};

/// Consecutive implausible `getOutputTimestamp()` readings before the
/// implementation is distrusted for the rest of the session. A single bad
/// reading (e.g. zeros right after `resume()`) must not disable it.
const MAX_BAD_TIMESTAMPS: u32 = 5;

/// Readings the delay taken off is worked out over (about a second of
/// frames), and how many it needs before it is said: the browsers' clocks
/// move in steps (a render block, Firefox's coarse timer), so that one
/// reading alone may be off by several milliseconds.
const WINDOW: usize = 64;
const ENOUGH: usize = 32;

/// One reading of an `AudioContext`'s clocks and the page's, taken back to
/// back. A latency is NaN where the browser has none; the pair is NaN
/// where it was not asked for, the context is not running or the browser
/// has no `getOutputTimestamp`.
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    /// `baseLatency` and `outputLatency`, seconds.
    pub base_latency: f64,
    pub output_latency: f64,
    /// `currentTime`, seconds, and `performance.now()`, milliseconds.
    pub current_time: f64,
    pub now_ms: f64,
    /// `getOutputTimestamp()`'s `contextTime` (seconds) and
    /// `performanceTime` (milliseconds).
    pub stamp_context: f64,
    pub stamp_ms: f64,
    /// Whether the context runs.
    pub running: bool,
}

/// A latency property's value in seconds, 0 when unsupported or
/// implausible (anything ≥ 1 s is treated as garbage).
pub fn plausible_latency(seconds: f64) -> f64 {
    if seconds.is_finite() && (0.0..1.0).contains(&seconds) {
        seconds
    } else {
        0.0
    }
}

/// How much later than `currentTime` the sample `s`, made from reading
/// `r`, has a frame heard, seconds: `currentTime` less the frame `s` says
/// is heard at the reading's own time.
fn taken_off(r: &Reading, s: &ClockSample) -> f64 {
    let heard = s.context_time - s.output_latency + (r.now_ms / 1000.0 - s.host_time.0);
    r.current_time - heard
}

/// What the readings of one context leave behind.
#[derive(Clone, Debug)]
pub struct WebClock {
    /// Consecutive implausible `getOutputTimestamp` readings; `None` once
    /// the implementation has been given up on.
    bad_timestamps: Option<u32>,
    /// What the last [`WINDOW`] readings took off, seconds.
    taken_off: VecDeque<f64>,
}

impl Default for WebClock {
    fn default() -> Self {
        WebClock {
            bad_timestamps: Some(0),
            taken_off: VecDeque::with_capacity(WINDOW),
        }
    }
}

impl WebClock {
    /// Whether `getOutputTimestamp` is still asked.
    pub fn wants_timestamp(&self) -> bool {
        self.bad_timestamps.is_some()
    }

    /// The clock at reading `r`.
    pub fn sample(&mut self, r: &Reading) -> ClockSample {
        // Everything between `currentTime` and the speaker: the graph's own
        // buffer (`baseLatency`) plus the hardware/OS path (`outputLatency`).
        let output_latency =
            plausible_latency(r.base_latency) + plausible_latency(r.output_latency);
        let sample = match self.output_timestamp(r) {
            Some((heard_context_time, performance_ms)) => ClockSample {
                // `getOutputTimestamp().contextTime` is meant to be the
                // sample frame leaving the device at `performanceTime`,
                // and in Chrome it is: the whole latency is already taken
                // off. `ClockSample.context_time` is defined as the
                // `currentTime`-equivalent and the engine subtracts
                // `output_latency` itself, so add it back here; otherwise
                // the latency would be counted twice.
                //
                // Not so in Firefox: its pair is (`currentTime` − output
                // latency, now − output latency), the latency in both
                // halves, where it cancels, so nothing takes it off a
                // press's time there (Safari's pair is not measured yet).
                // A known fault, left as it is until it is decided how to
                // mend it: a mend moves the offsets already kept.
                context_time: heard_context_time + output_latency,
                host_time: HostTime(performance_ms / 1000.0),
                output_latency,
            },
            None => ClockSample {
                // Read back to back: both are "now".
                context_time: r.current_time,
                host_time: HostTime(r.now_ms / 1000.0),
                output_latency,
            },
        };
        if r.running {
            if self.taken_off.len() == WINDOW {
                self.taken_off.pop_front();
            }
            self.taken_off.push_back(taken_off(r, &sample));
        }
        sample
    }

    /// How much of the output's delay the clock takes off a press's time,
    /// seconds: the middle one of the last readings', or `None` before
    /// there are enough. Near the output's latency where the browser's
    /// pair has it taken off, near 0 where it has not, the two latencies
    /// where no pair is used. Shown, never judged by.
    pub fn taken_off(&self) -> Option<f64> {
        let n = self.taken_off.len();
        if n < ENOUGH {
            return None;
        }
        let mut last: Vec<f64> = self.taken_off.iter().copied().collect();
        last.sort_by(f64::total_cmp);
        Some((last[(n - 1) / 2] + last[n / 2]) / 2.0)
    }

    /// `(contextTime, performanceTime)` from `getOutputTimestamp()`, or
    /// `None` if unsupported, implausible, or the context is not running (a
    /// suspended context legitimately reports stale or zero values).
    fn output_timestamp(&mut self, r: &Reading) -> Option<(f64, f64)> {
        let bad = self.bad_timestamps?;
        let (context_time, performance_time) = (r.stamp_context, r.stamp_ms);
        if context_time.is_nan() || performance_time.is_nan() {
            return None;
        }
        // Safari 15.1 reported contextTime ~10,000× too small; also reject
        // pairs that disagree with a direct reading by more than half a second.
        let plausible = context_time.is_finite()
            && performance_time.is_finite()
            && (context_time - r.current_time).abs() < 0.5
            && (performance_time - r.now_ms).abs() < 500.0
            && !(r.current_time > 1.0 && context_time < 0.001);
        if !plausible {
            // Right after start the first render quantum may not have reached
            // the device yet and browsers hand back zeros; only a streak of
            // bad readings means the implementation itself is broken.
            let bad = bad + 1;
            self.bad_timestamps = (bad < MAX_BAD_TIMESTAMPS).then_some(bad);
            return None;
        }
        self.bad_timestamps = Some(0);
        Some((context_time, performance_time))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: f64 = 0.005;
    const OUTPUT: f64 = 0.016;

    /// What a browser gives at its `i`th frame, sixty a second:
    /// `currentTime` in render blocks of 128 frames at 48 kHz, no pair.
    fn no_pair(i: usize) -> Reading {
        let now = 10.0 + i as f64 / 60.0;
        let block = 128.0 / 48_000.0;
        Reading {
            base_latency: BASE,
            output_latency: OUTPUT,
            current_time: ((now - 8.0) / block).floor() * block,
            now_ms: now * 1000.0,
            stamp_context: f64::NAN,
            stamp_ms: f64::NAN,
            running: true,
        }
    }

    /// Chrome's: the frame heard now, its figure moving by some of a
    /// buffer.
    fn chrome(i: usize) -> Reading {
        let r = no_pair(i);
        let wobble = [-0.002, 0.0, 0.0025][i % 3];
        Reading {
            stamp_context: r.current_time - OUTPUT + wobble,
            stamp_ms: r.now_ms,
            ..r
        }
    }

    /// Firefox's: the output latency taken off both halves, no base
    /// latency, its timer in whole milliseconds.
    fn firefox(i: usize) -> Reading {
        let r = no_pair(i);
        Reading {
            base_latency: 0.0,
            stamp_context: r.current_time - OUTPUT,
            stamp_ms: (r.now_ms - OUTPUT * 1000.0).round(),
            ..r
        }
    }

    /// Safari 15.1's, refused.
    fn refused(i: usize) -> Reading {
        let r = no_pair(i);
        Reading {
            stamp_context: r.current_time / 10_000.0,
            stamp_ms: r.now_ms,
            ..r
        }
    }

    /// What is taken off once `reading` gave `n` readings, milliseconds.
    fn taken_ms(reading: impl Fn(usize) -> Reading, n: usize) -> Option<f64> {
        let mut clock = WebClock::default();
        for i in 0..n {
            clock.sample(&reading(i));
        }
        clock.taken_off().map(|s| s * 1000.0)
    }

    #[test]
    fn what_the_clock_takes_off_is_measured() {
        let near = |got: Option<f64>, want: f64| {
            let got = got.expect("measured");
            assert!((got - want).abs() < 0.6, "{got} for {want}");
        };
        let whole = (BASE + OUTPUT) * 1000.0;
        near(taken_ms(chrome, 200), OUTPUT * 1000.0);
        near(taken_ms(firefox, 200), 0.0);
        near(taken_ms(no_pair, 200), whole);
        near(taken_ms(refused, 200), whole);
        // A pair now and then refused, or a frame that hung, moves nothing.
        near(
            taken_ms(|i| if i % 9 == 0 { refused(i) } else { chrome(i) }, 200),
            OUTPUT * 1000.0,
        );
        // The browser's first zeros are forgotten.
        near(
            taken_ms(|i| if i < 4 { refused(i) } else { firefox(i) }, 200),
            0.0,
        );
    }

    #[test]
    fn what_is_taken_off_is_said_once_there_are_enough_readings_of_a_running_context() {
        assert_eq!(taken_ms(chrome, 0), None);
        assert_eq!(taken_ms(chrome, ENOUGH - 1), None);
        assert!(taken_ms(chrome, ENOUGH).is_some());
        let stopped = |i| Reading {
            running: false,
            ..no_pair(i)
        };
        assert_eq!(taken_ms(stopped, 200), None);
        // One that stops keeps what was measured while it ran.
        let stops = |i| if i < 100 { firefox(i) } else { stopped(i) };
        assert_eq!(taken_ms(stops, 200), taken_ms(firefox, 100));
    }

    /// The clock as it was before what it takes off was measured, word for
    /// word (`WebAudio::now` and its sanity check): judged times rest on
    /// it, so a change here is a change of how presses are judged.
    struct Before(Option<u32>);

    impl Before {
        fn sample(&mut self, r: &Reading) -> ClockSample {
            let output_latency =
                plausible_latency(r.base_latency) + plausible_latency(r.output_latency);
            match self.pair(r.stamp_context, r.stamp_ms, r.current_time, r.now_ms) {
                Some((heard_context_time, performance_ms)) => ClockSample {
                    context_time: heard_context_time + output_latency,
                    host_time: HostTime(performance_ms / 1000.0),
                    output_latency,
                },
                None => ClockSample {
                    context_time: r.current_time,
                    host_time: HostTime(r.now_ms / 1000.0),
                    output_latency,
                },
            }
        }

        fn pair(&mut self, context: f64, perf: f64, now_ctx: f64, now: f64) -> Option<(f64, f64)> {
            let bad = self.0?;
            if context.is_nan() || perf.is_nan() {
                return None;
            }
            let plausible = context.is_finite()
                && perf.is_finite()
                && (context - now_ctx).abs() < 0.5
                && (perf - now).abs() < 500.0
                && !(now_ctx > 1.0 && context < 0.001);
            if !plausible {
                let bad = bad + 1;
                self.0 = (bad < 5).then_some(bad);
                return None;
            }
            self.0 = Some(0);
            Some((context, perf))
        }
    }

    #[test]
    fn the_sample_judging_runs_on_is_what_it_was() {
        let odd = |i: usize| match i % 7 {
            0 => refused(i),
            1 => Reading {
                stamp_context: 0.0,
                stamp_ms: 0.0,
                ..no_pair(i)
            },
            2 => Reading {
                stamp_context: f64::INFINITY,
                ..chrome(i)
            },
            3 => Reading {
                output_latency: 1.5,
                ..chrome(i)
            },
            4 => Reading {
                base_latency: f64::NAN,
                running: false,
                ..no_pair(i)
            },
            5 => Reading {
                stamp_ms: no_pair(i).now_ms - 500.0,
                ..chrome(i)
            },
            _ => firefox(i),
        };
        type Browser<'a> = &'a dyn Fn(usize) -> Reading;
        let browsers: [Browser; 5] = [&chrome, &firefox, &no_pair, &refused, &odd];
        for (b, reading) in browsers.into_iter().enumerate() {
            let (mut now, mut before) = (WebClock::default(), Before(Some(0)));
            for i in 0..300 {
                let r = reading(i);
                assert_eq!(
                    now.sample(&r),
                    before.sample(&r),
                    "browser {b}, reading {i}"
                );
                assert_eq!(now.wants_timestamp(), before.0.is_some());
            }
        }
    }

    /// The pair is given up on after a streak of refusals, and the two
    /// latencies are taken off from then on.
    #[test]
    fn a_broken_pair_is_given_up_on() {
        let mut clock = WebClock::default();
        for i in 0..MAX_BAD_TIMESTAMPS as usize {
            assert!(clock.wants_timestamp());
            clock.sample(&refused(i));
        }
        assert!(!clock.wants_timestamp());
        let r = chrome(100);
        assert_eq!(clock.sample(&r).context_time, r.current_time);
    }
}
