//! The loader's rule, shared by the shells (round DS-A, `docs/plans/
//! desktop.md`, "The app's opening"): pure, on a clock it is given
//! (milliseconds), so that it is tested without a window. A shell says
//! what its parts are and reports how far each is a frame ([`Part`]); the
//! rule answers what the frame shows of the loader ([`Frame`]): the bar's
//! progress and opacity, and when the held screens come in
//! (`Ui::reveal`).
//!
//! The bar's pacing is the web's loader's (`site/boot-art.js`: [`SHARE`],
//! the rate, the floor, the creep and its lead, [`FINISH_MS`]; the same
//! numbers are written twice, there and here, since the page's script
//! draws before any of the game's code is down). The web's Rust half
//! takes this rule too (round LD, `crates/web/src/opening.rs`): its parts
//! and weights, a part's share of an item in already ([`Part::partial`])
//! and its caps as deadlines on its own clock ([`Loader::cap_at`]); what
//! it reports is [`Loader::target`] and when the shell fades
//! [`Loader::ready`], the page drawing the bar, which is why it never
//! tells the rule a frame was shown ([`Loader::presented`]).
//!
//! The rule: the first frame shows no bar; a bar shows only where the
//! screens are not ready [`SHOW_BAR_AFTER_MS`] past the first frame
//! shown, fading in over [`BAR_FADE_MS`] (at once under reduced motion),
//! its progress each part's share of what is expected (each part's time
//! at the last start, which the shell keeps: [`Loader::measured`]),
//! moving at a bounded pace, never back, held under [`SHARE`] until
//! ready, then filled over [`FINISH_MS`] and faded out over
//! [`FADE_OUT_MS`] as the screens come in. A part [`Bound::Behind`] is
//! waited for at most [`BEHIND_CAP_MS`] past the first frame shown, then
//! goes on behind the screens; everything at most [`CAP_MS`].

use std::collections::BTreeMap;

/// How long past the first frame shown the screens may take to be ready
/// before the bar shows: a start ready by then shows none.
pub const SHOW_BAR_AFTER_MS: f64 = 150.0;
/// The bar's fade in (none under reduced motion).
pub const BAR_FADE_MS: f64 = 200.0;
/// The bar fills what is left once ready, then the screens come in (at
/// once under reduced motion; the web's `FINISH_MS`).
pub const FINISH_MS: f64 = 240.0;
/// The bar's fade out as the screens come in (none under reduced motion).
pub const FADE_OUT_MS: f64 = 150.0;
/// Should something never come: the screens come in this long past the
/// first frame shown whatever is missing (round DS-A, phase 4: the
/// skin's own bound, 5 s, and what is readied with it after, the
/// window's restore beside them, with room to spare; 8 s before).
pub const CAP_MS: f64 = 10000.0;
/// What has no bound ([`Bound::Behind`]: a first scan of a large library,
/// a history on a stalled disk) is waited for this long past the first
/// frame shown, then goes on behind the screens (round DS-A, phase 4: as
/// long as the skin's bound, so that nothing waited for at most comes in
/// sooner than what is waited for; 3 s before).
pub const BEHIND_CAP_MS: f64 = 5000.0;

/// The share of what is reported the bar shows while waiting (the web's
/// `CAP`). It closes a gap by [`RATE`] of it a second, at least [`FLOOR`]
/// and at most [`MAX_PACE`] of the bar a second; where nothing new is
/// reported it creeps on by [`CREEP`] of what is left a second toward
/// [`AHEAD`] past what is reported (never past [`SHARE`]): always moving
/// while anything is reported, never full. The web's numbers.
pub const SHARE: f64 = 0.95;
pub const RATE: f64 = 4.0;
pub const FLOOR: f64 = 0.1;
pub const MAX_PACE: f64 = 1.0;
pub const CREEP: f64 = 0.3;
pub const AHEAD: f64 = 0.04;

/// How long the rule waits for a part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bound {
    /// Until it is in (or [`CAP_MS`]).
    Waited,
    /// At most [`BEHIND_CAP_MS`]: then it goes on behind the screens.
    Behind,
    /// At most this long (ms) after the first frame shown: then it goes
    /// on behind the screens (the desktop's skin, round DS-A, phase 3).
    For(f64),
}

/// One part of the wait as a shell reports it this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// Its name (the remembered times are kept by it).
    pub id: &'static str,
    /// What one item of it is expected to take, ms from the loader's
    /// start: its weight.
    pub expected_ms: f64,
    /// Items asked for (1 for most; the images asked for), and in.
    pub asked: usize,
    pub done: usize,
    pub bound: Bound,
    /// How far the next item is in, 0 to 1, while it is not (the web's
    /// skin, its files and drawings so far): counted toward the bar,
    /// never toward the part being in. 0 for the desktop's parts.
    pub partial: f64,
}

impl Part {
    /// A part of one item, in or not.
    pub fn one(id: &'static str, expected_ms: f64, done: bool, bound: Bound) -> Part {
        Part {
            id,
            expected_ms,
            asked: 1,
            done: usize::from(done),
            bound,
            partial: 0.0,
        }
    }

    /// The same part with its next item `partial` in ([`Part::partial`]).
    pub fn with_partial(self, partial: f64) -> Part {
        Part { partial, ..self }
    }

    pub fn is_in(&self) -> bool {
        self.done >= self.asked
    }

    /// Its items counted in: `items` of them (its own, or all of them past
    /// its bound) and, short of all, the next one's share.
    fn counted(&self, items: usize) -> f64 {
        let items = items.min(self.asked);
        if items < self.asked {
            items as f64 + self.partial.clamp(0.0, 1.0)
        } else {
            items as f64
        }
    }
}

/// What is in of `parts`, 0 to 1, each weighted by what it is expected to
/// take ([`Part::expected_ms`] an item): the bar's progress over them,
/// bounds aside (the web's first screen's stretch, a part of its own).
pub fn ratio(parts: &[Part]) -> f64 {
    weighted(parts, |p| p.done)
}

fn weighted(parts: &[Part], counts: impl Fn(&Part) -> usize) -> f64 {
    let total = parts
        .iter()
        .map(|p| p.asked as f64 * p.expected_ms)
        .sum::<f64>();
    let done = parts
        .iter()
        .map(|p| p.counted(counts(p)) * p.expected_ms)
        .sum::<f64>();
    (done / total.max(1.0)).clamp(0.0, 1.0)
}

/// What a frame shows of the loader.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    /// The bar: its progress and opacity.
    pub bar: Option<(f32, f32)>,
    /// The held screens come in now (`Ui::reveal`), once.
    pub reveal: bool,
    /// The loader is over: nothing more to show or wait for.
    pub done: bool,
}

/// When a part was first asked for and when it was all in, ms from the
/// loader's start, with its items.
#[derive(Clone, Copy, Debug, Default)]
struct Came {
    from: Option<f64>,
    all: Option<(f64, usize)>,
}

/// The loader's rule ([module](self)).
pub struct Loader {
    reduced: bool,
    /// Where the bar starts ([`Loader::starting_at`]).
    start: f64,
    began: Option<f64>,
    presented_at: Option<f64>,
    ready_at: Option<f64>,
    bar_since: Option<f64>,
    revealed_at: Option<f64>,
    /// Ready by then whatever is missing ([`Loader::cap_at`]).
    deadline: Option<f64>,
    /// The bar as reported (0 to 1) and as drawn, which never goes back.
    target: f64,
    shown: f64,
    last: Option<f64>,
    came: BTreeMap<&'static str, Came>,
}

impl Loader {
    /// A loader whose bar starts at zero (the desktop's).
    pub fn new(reduced: bool) -> Loader {
        Loader::starting_at(reduced, 0.0)
    }

    /// A loader continuing a bar already drawn up to `start` (0 to 1: the
    /// web's, after its page's pre-loader drew the download's share): the
    /// bar shows at once from there, and the parts' weights fill the
    /// rest. Nothing else differs.
    pub fn starting_at(reduced: bool, start: f64) -> Loader {
        let start = start.clamp(0.0, SHARE);
        Loader {
            reduced,
            start,
            began: None,
            presented_at: None,
            ready_at: None,
            bar_since: None,
            revealed_at: None,
            deadline: None,
            target: start,
            shown: 0.0,
            last: None,
            came: BTreeMap::new(),
        }
    }

    /// The first frame was shown at `now`.
    pub fn presented(&mut self, now: f64) {
        self.presented_at.get_or_insert(now);
        if self.start > 0.0 && self.bar_since.is_none() {
            // Already drawn: shown at once, at full opacity.
            self.bar_since = Some(now - BAR_FADE_MS);
            self.shown = self.shown.max(self.start);
        }
    }

    /// Ready at `at` (ms on [`Loader::step`]'s clock) whatever is missing:
    /// a shell's own cap beside [`CAP_MS`] (the web's, which shows no
    /// frame of its own; the earliest of those given counts).
    pub fn cap_at(&mut self, at: f64) {
        self.deadline = Some(self.deadline.map_or(at, |d| d.min(at)));
    }

    /// When the first frame was shown (the clock [`Loader::step`] is
    /// given).
    pub fn presented_at(&self) -> Option<f64> {
        self.presented_at
    }

    /// Whether the first frame was shown.
    pub fn was_presented(&self) -> bool {
        self.presented_at.is_some()
    }

    /// Whether the screens wait under the loader: no input reaches them.
    pub fn waiting(&self) -> bool {
        self.revealed_at.is_none()
    }

    /// Whether the screens were ready (or a cap came).
    pub fn ready(&self) -> bool {
        self.ready_at.is_some()
    }

    /// The bar's progress as reported now (tests).
    pub fn target(&self) -> f64 {
        self.target
    }

    /// What each part's item took this start, where it came in: ms from
    /// the loader's start (a part of several items: from its first ask,
    /// over its items), at most [`CAP_MS`]. For the next start's weights.
    pub fn measured(&self) -> BTreeMap<&'static str, f64> {
        self.came
            .iter()
            .filter_map(|(id, c)| {
                let (took, n) = c.all?;
                (n > 0).then(|| (*id, (took / n as f64).min(CAP_MS)))
            })
            .collect()
    }

    /// The frame at `now` (ms on the clock [`Loader::presented`] is told
    /// by) after `parts`; `playing`: a play started at once, whose frames
    /// are its own (the screens come in at once).
    pub fn step(&mut self, now: f64, parts: &[Part], playing: bool) -> Frame {
        let dt = self
            .last
            .map_or(0.0, |l| ((now - l) / 1000.0).clamp(0.0, 0.1));
        self.last = Some(now);
        let began = *self.began.get_or_insert(now);
        let since = now - began;
        for p in parts {
            let c = self.came.entry(p.id).or_default();
            if p.asked > 0 {
                let from = *c.from.get_or_insert(since);
                if p.is_in() && c.all.is_none() {
                    // A part of one item counts from the loader's start.
                    let took = if p.asked == 1 { since } else { since - from };
                    c.all = Some((took, p.asked));
                }
            }
        }
        // Past their cap, what has no bound counts as in: it goes on
        // behind the screens.
        let behind = self.presented_at.is_some_and(|p| now - p >= BEHIND_CAP_MS);
        let capped = self.presented_at.is_some_and(|p| now - p >= CAP_MS)
            || self.deadline.is_some_and(|at| now >= at);
        let shown_for = self.presented_at.map(|p| now - p);
        let counts = |p: &Part| {
            let past = match p.bound {
                Bound::Waited => false,
                Bound::Behind => behind,
                Bound::For(ms) => shown_for.is_some_and(|s| s >= ms),
            };
            if past { p.asked } else { p.done.min(p.asked) }
        };
        // What is done, weighted by what each part is expected to take.
        let ratio = weighted(parts, counts);
        self.target = self.target.max(self.start + (1.0 - self.start) * ratio);
        let all = parts.iter().all(|p| counts(p) >= p.asked);
        if (playing || capped || all) && self.ready_at.is_none() {
            self.ready_at = Some(now);
        }
        let Some(presented) = self.presented_at else {
            // Prepared before the window shows: nothing comes in yet.
            return Frame::default();
        };
        if let Some(revealed) = self.revealed_at {
            // The bar's fade out.
            let left = if self.reduced || self.bar_since.is_none() {
                0.0
            } else {
                1.0 - (now - revealed) / FADE_OUT_MS
            };
            return if left > 0.0 {
                Frame {
                    bar: Some((1.0, left as f32)),
                    ..Frame::default()
                }
            } else {
                Frame {
                    done: true,
                    ..Frame::default()
                }
            };
        }
        if self.ready_at.is_some() {
            // Never shown: in at once.
            if self.bar_since.is_none() {
                self.revealed_at = Some(now);
                return Frame {
                    reveal: true,
                    done: true,
                    ..Frame::default()
                };
            }
            // The bar fills what is left, then the screens come in.
            self.shown = if self.reduced {
                1.0
            } else {
                (self.shown + dt * 1000.0 / FINISH_MS).min(1.0)
            };
            let alpha = self.alpha(now);
            if self.shown >= 1.0 {
                self.revealed_at = Some(now);
                return Frame {
                    bar: (!self.reduced).then_some((1.0, alpha)),
                    reveal: true,
                    done: self.reduced,
                };
            }
            return Frame {
                bar: Some((self.shown as f32, alpha)),
                ..Frame::default()
            };
        }
        if now - presented < SHOW_BAR_AFTER_MS && self.bar_since.is_none() {
            return Frame::default();
        }
        // The share held back applies to what the parts fill.
        let goal = self.start
            + (SHARE - self.start) * ((self.target - self.start) / (1.0 - self.start).max(1e-9));
        if self.bar_since.is_none() {
            // Shown from what is done already.
            self.bar_since = Some(now);
            self.shown = self.shown.max(goal);
        } else if self.reduced {
            self.shown = self.shown.max(goal);
        } else {
            let gap = goal - self.shown;
            if gap > 0.0 {
                self.shown += gap.min(dt * MAX_PACE.min((RATE * gap).max(FLOOR)));
            } else {
                // Nothing new reported: the bar creeps on, never past
                // what is reported by more than AHEAD, never to SHARE.
                self.shown += dt * CREEP * ((goal + AHEAD).min(SHARE) - self.shown).max(0.0);
            }
        }
        Frame {
            bar: Some((self.shown as f32, self.alpha(now))),
            ..Frame::default()
        }
    }

    fn alpha(&self, now: f64) -> f32 {
        match self.bar_since {
            _ if self.reduced => 1.0,
            Some(since) => ((now - since) / BAR_FADE_MS).clamp(0.0, 1.0) as f32,
            None => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    /// The web's start: the bar shown at once from where the pre-loader
    /// left it, never below it, the parts filling the rest.
    #[test]
    fn a_bar_continued_from_a_start() {
        let mut l = Loader::starting_at(false, 0.6);
        l.presented(0.0);
        let parts = |a, b| {
            [
                Part::one("a", 100.0, a, Bound::Waited),
                Part::one("b", 100.0, b, Bound::Waited),
            ]
        };
        let f = l.step(FRAME, &parts(true, false), false);
        let (p, alpha) = f.bar.unwrap();
        assert!(f64::from(p) >= 0.6 && alpha == 1.0, "{p} {alpha}");
        assert!((l.target() - 0.8).abs() < 1e-9);
        let mut t = FRAME;
        loop {
            t += FRAME;
            let f = l.step(t, &parts(true, t > 500.0), false);
            if f.reveal {
                break;
            }
            assert!(f.bar.is_some());
            assert!(t < 1000.0);
        }
    }

    use super::*;

    const FRAME: f64 = 1000.0 / 60.0;

    fn parts(fast: bool, slow: bool, bound: Bound) -> [Part; 2] {
        [
            Part::one("fast", 100.0, fast, Bound::Waited),
            Part::one("slow", 100.0, slow, bound),
        ]
    }

    /// A start in before the threshold shows no bar and comes in at once.
    #[test]
    fn a_quick_start_shows_no_bar() {
        let mut l = Loader::new(false);
        l.presented(0.0);
        let f = l.step(FRAME, &parts(true, true, Bound::Waited), false);
        assert_eq!(
            f,
            Frame {
                bar: None,
                reveal: true,
                done: true
            }
        );
    }

    /// A slow part: the bar shows past the threshold from what is in,
    /// moves every frame, never back, never past what is reported by more
    /// than the lead nor to the share; a part with no bound goes behind
    /// at its cap, one waited for is waited for until the cap of all.
    #[test]
    fn the_bar_moves_never_back_and_waits_by_bound() {
        for (bound, cap) in [
            (Bound::Behind, BEHIND_CAP_MS),
            (Bound::Waited, CAP_MS),
            (Bound::For(1000.0), 1000.0),
        ] {
            let mut l = Loader::new(false);
            l.presented(0.0);
            let (mut t, mut last) = (0.0, 0.0f32);
            let revealed = loop {
                t += FRAME;
                let f = l.step(t, &parts(true, false, bound), false);
                if f.reveal {
                    break t;
                }
                if let Some((p, _)) = f.bar {
                    if l.ready() {
                        assert!(p >= last);
                    } else {
                        assert!(p > last, "{bound:?} moving at {t}");
                        assert!(f64::from(p) <= (SHARE * 0.5 + AHEAD).min(SHARE) + 1e-6);
                    }
                    last = p;
                } else {
                    assert!(t < SHOW_BAR_AFTER_MS + FRAME);
                }
                assert!(t < cap + FINISH_MS + 2.0 * FRAME, "{bound:?}");
            };
            assert!(revealed >= cap, "{bound:?} came in at {revealed}");
        }
    }

    /// What each part took is measured for the next start, a part of
    /// several items by the item from its first ask.
    #[test]
    fn what_each_part_took_is_measured() {
        let mut l = Loader::new(true);
        l.presented(0.0);
        let images = |done| Part {
            id: "images",
            expected_ms: 10.0,
            asked: 4,
            done,
            bound: Bound::Waited,
            partial: 0.0,
        };
        l.step(0.0, &[Part::one("fonts", 1.0, false, Bound::Waited)], false);
        l.step(
            100.0,
            &[Part::one("fonts", 1.0, false, Bound::Waited), images(0)],
            false,
        );
        l.step(
            300.0,
            &[Part::one("fonts", 1.0, true, Bound::Waited), images(4)],
            false,
        );
        let m = l.measured();
        assert_eq!(m["fonts"], 300.0);
        assert_eq!(m["images"], 50.0);
    }

    /// A part's next item partly in counts toward the bar by its share,
    /// never toward the part being in nor past the part's weight.
    #[test]
    fn a_partial_item_counts_toward_the_bar() {
        let a = Part::one("a", 100.0, false, Bound::Waited).with_partial(0.5);
        let b = Part::one("b", 300.0, true, Bound::Waited).with_partial(0.9);
        assert!((ratio(&[a, b]) - 350.0 / 400.0).abs() < 1e-12);
        assert!((ratio(&[a.with_partial(7.0), b]) - 1.0).abs() < 1e-12);
        let mut l = Loader::new(false);
        l.step(0.0, &[a, b], false);
        assert!((l.target() - 350.0 / 400.0).abs() < 1e-12);
        assert!(!l.ready());
        // Items of several: the next one's share past those in.
        let c = Part {
            id: "c",
            expected_ms: 10.0,
            asked: 4,
            done: 1,
            bound: Bound::Waited,
            partial: 0.5,
        };
        assert!((ratio(&[c]) - 1.5 / 4.0).abs() < 1e-12);
        assert_eq!(ratio(&[Part { done: 4, ..c }]), 1.0);
    }

    /// A shell's own cap: ready at its time with nothing shown, the
    /// earliest of those given; the bar as reported never back.
    #[test]
    fn a_shells_cap_is_a_deadline_on_its_clock() {
        let mut l = Loader::new(false);
        l.cap_at(8000.0);
        l.cap_at(12_000.0);
        let part = |done| [Part::one("a", 100.0, done, Bound::Waited)];
        l.step(
            100.0,
            &[Part::one("a", 100.0, false, Bound::Waited).with_partial(0.6)],
            false,
        );
        l.step(7999.0, &part(false), false);
        assert!(!l.ready());
        assert!((l.target() - 0.6).abs() < 1e-12);
        let f = l.step(8000.0, &part(false), false);
        assert!(l.ready());
        assert_eq!(f, Frame::default());
        assert!(l.waiting());
    }
}
