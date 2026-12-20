//! The trend's band read against what is expected of the player at each
//! bar (round E4, plan `announcer-revamp`, section 2.6, "Held off
//! `dev`"; every number and name PROPOSED, none decided, [`BY_PART`]).
//! The game reads the trend so only behind an experimental choice (the
//! announcer's remarks against the player's usual, `announcer.remarks`,
//! off by default, since round E5b): elsewhere a play keeps the fixed
//! bands ([`super::Bands`]); the study hands the watch an [`Expectation`]
//! ([`Against::ByPart`]) too.
//!
//! - **The shape**: each bar's expected points and the most they could
//!   give (a bar is four beats from the chart's beat 0, the trouble
//!   spots' parts), so that the expected trend over the bars the
//!   evaluation's trend reads is their sum of points over their sum of
//!   most, the same window.
//! - **The height**: the player's own usual on the chart (a share), the
//!   expected trend at a bar being the usual plus how far the shape's
//!   window there is from the shape's whole song: an easy start above
//!   the usual, a hard end below it.
//! - **The spread**: how far one play's trend ending at that bar strays
//!   from play to play, so that the bands widen where a steady player's
//!   trend is noisy: Rough at least `max(3 points, k x spread)` under,
//!   Strong at least `max(2, k x spread)` over, On fire at least
//!   `max(5, (k + 1) x spread)` over ([`ByPart`]), with round S5c's
//!   guard rails.
//!
//! The core takes numbers alone: whatever makes them (the estimator's
//! expected points by part, a player's history) is the caller's.
//!
//! **The hybrid** (round E5a, [`HYBRID`], [`Against::Hybrid`], every
//! choice PROPOSED, read behind the same choice): the rule by part
//! decides Rough and its own praise; where it says Even, the fixed
//! bands' praise still applies (a steady good play keeps its "Strong"),
//! and the fixed bands' Rough never does (a hard stretch played as
//! expected stays Even). With no usual, the fixed bands, as by part.

use serde::{Deserialize, Serialize};

use super::{Bands, Form};

/// The rule's name, for the record (PROPOSED, round E4).
pub const BY_PART: &str = "evaluation-by-part-v0";

/// The most a trend is ever expected to be (all the most points): a
/// high usual moved up by an easy window would expect more than a play
/// can give, and call a perfect stretch even.
pub const MOST_EXPECTED: f64 = 1.0;

/// A share "at least" so many points from another, taken as reached
/// within this much (shares are sums of whole points divided, never
/// exact).
const AT_LEAST: f64 = 1e-9;

/// The bands against an expectation by part (PROPOSED, round E4,
/// [`BY_PART`]): each edge as a share of the most points, never under
/// its floor and wider where the trend's spread is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ByPart {
    /// How many spreads from what is expected a band's edge is (1.5:
    /// a steady player is told "under" at about 7% of bar ends and
    /// "over" at about 1 to 2%, rounds E2 and E3).
    pub k: f64,
    /// Rough where the trend is at least this far under what is expected,
    /// or `k` spreads if more (3 points).
    pub under: f64,
    /// Strong where it is at least this far over, or `k` spreads if more
    /// (2 points).
    pub over: f64,
    /// On fire where it is at least this far over, or `k + 1` spreads if
    /// more (5 points) ...
    pub far_over: f64,
    /// ... or this high, whatever is expected (98%, the fixed bands' On
    /// fire).
    pub on_fire: f64,
    /// Guard rail (round S5c): Strong and On fire need at least this (the
    /// fixed Even's floor, 60%): praise is never said of a plainly bad
    /// stretch, however low the expectation.
    pub praise_from: f64,
    /// Guard rail (round S5c): On fire by the expectation alone needs at
    /// least this (the fixed Strong's floor, 89%): its lines praise the
    /// accuracy itself, false of a 70% play however far over what is
    /// expected; under it such a play is Strong.
    pub fire_from: f64,
    /// Guard rail (round S5c): from this up the form is never under Even,
    /// however high the expectation (98%).
    pub never_rough_from: f64,
}

impl Default for ByPart {
    fn default() -> ByPart {
        ByPart {
            k: 1.5,
            under: 0.03,
            over: 0.02,
            far_over: 0.05,
            on_fire: 0.98,
            praise_from: 0.60,
            fire_from: 0.89,
            never_rough_from: 0.98,
        }
    }
}

/// A band's edges at one bar, as distances from what is expected
/// (shares).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Edges {
    pub under: f64,
    pub over: f64,
    pub far_over: f64,
}

impl ByPart {
    /// The edges where the trend's spread is `spread` (a share).
    pub fn edges(&self, spread: f64) -> Edges {
        let s = if spread.is_finite() {
            spread.max(0.0)
        } else {
            0.0
        };
        Edges {
            under: self.under.max(self.k * s),
            over: self.over.max(self.k * s),
            far_over: self.far_over.max((self.k + 1.0) * s),
        }
    }

    /// The band of the trend `share` where `expected` is expected and the
    /// trend's spread is `spread` (all shares of the most points).
    pub fn of(&self, expected: f64, spread: f64, share: f64) -> Form {
        let e = self.edges(spread);
        let at_least = |v: f64| share + AT_LEAST >= v;
        if at_least(self.on_fire)
            || (at_least(expected + e.far_over)
                && at_least(self.fire_from)
                && at_least(self.praise_from))
        {
            Form::OnFire
        } else if at_least(expected + e.over) && at_least(self.praise_from) {
            Form::Strong
        } else if share <= expected - e.under + AT_LEAST && !at_least(self.never_rough_from) {
            Form::Rough
        } else {
            Form::Even
        }
    }
}

/// One bar's part of the shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PartExpected {
    /// The points expected of the judgments in it.
    pub points: f64,
    /// The most they could give (0: a bar with no note, or mines alone).
    pub most: f64,
    /// The spread from play to play of the trend ending at this bar, a
    /// share of the most points (0.05: five points).
    pub spread: f64,
}

/// What is expected of the player at each bar of a chart.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expectation {
    /// The player's own usual on the chart, a share of the most points:
    /// the height.
    pub usual: f64,
    /// The shape, bar by bar from bar 0 (a bar before it read as bar 0,
    /// one past the last as the last). Empty: flat, the usual at every
    /// bar with no spread.
    #[serde(default)]
    pub parts: Vec<PartExpected>,
}

/// What is expected at one bar, as the watch read it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExpectedAt {
    /// The trend expected over the window (a share).
    pub expected: f64,
    /// The trend's spread there (a share).
    pub spread: f64,
}

impl Expectation {
    /// The usual alone, at every bar, with no spread.
    pub fn flat(usual: f64) -> Expectation {
        Expectation {
            usual,
            parts: Vec::new(),
        }
    }

    /// The shape's whole song: its points over its most; none where it
    /// has no most.
    pub fn whole(&self) -> Option<f64> {
        let (p, m) = self
            .parts
            .iter()
            .fold((0.0, 0.0), |(p, m), x| (p + x.points, m + x.most));
        (m > 0.0).then(|| p / m)
    }

    fn index(&self, bar: i64) -> usize {
        usize::try_from(bar.max(0))
            .unwrap_or(usize::MAX)
            .min(self.parts.len().saturating_sub(1))
    }

    /// What is expected of the trend over bars `first` to `last`, both
    /// in: the usual moved by the shape's window less its whole song (at
    /// most [`MOST_EXPECTED`]), and the spread at `last`. The usual and no spread where the shape is
    /// flat or the window has no most.
    pub fn at(&self, first: i64, last: i64) -> ExpectedAt {
        let flat = ExpectedAt {
            expected: self.usual,
            spread: 0.0,
        };
        let Some(whole) = self.whole() else {
            return flat;
        };
        let (a, b) = (self.index(first.min(last)), self.index(last));
        let (p, m) = self.parts[a..=b]
            .iter()
            .fold((0.0, 0.0), |(p, m), x| (p + x.points, m + x.most));
        let spread = self.parts[b].spread;
        if m <= 0.0 {
            return ExpectedAt { spread, ..flat };
        }
        ExpectedAt {
            expected: (self.usual + (p / m - whole)).min(MOST_EXPECTED),
            spread,
        }
    }
}

/// The hybrid's name, for the record (PROPOSED, round E5a,
/// [`Against::Hybrid`]).
pub const HYBRID: &str = "evaluation-hybrid-v0";

/// The hybrid's band (PROPOSED, round E5a): the band by part `by_part`
/// decides Rough and its own praise; where it says Even, the fixed
/// bands' praise `fixed` still applies (Strong or On fire), never the
/// fixed bands' Rough.
pub fn hybrid(by_part: Form, fixed: Form) -> Form {
    match (by_part, fixed) {
        (Form::Even, Form::Strong | Form::OnFire) => fixed,
        _ => by_part,
    }
}

/// What the trend's band is read against: the fixed bands
/// (`evaluation-bands-v0`, what the game reads by default), an
/// expectation by part ([`BY_PART`], round E4), or the two together
/// ([`HYBRID`], round E5a), these two read by the game only behind the
/// experimental remarks (`announcer.remarks`, off by default) and by the
/// study.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Against {
    Fixed(Bands),
    ByPart {
        rule: ByPart,
        expectation: Expectation,
    },
    /// The expectation by part, with the fixed bands' praise kept where
    /// it says Even ([`hybrid`]). A variant of its own rather than a flag
    /// of [`ByPart`]: it reads the fixed bands too, which `ByPart` does
    /// not carry, and it is a rule of its own for the record
    /// ([`Against::name`]), while the two rules before it stay as they
    /// were, written and read alike.
    Hybrid {
        rule: ByPart,
        bands: Bands,
        expectation: Expectation,
    },
}

impl Default for Against {
    fn default() -> Against {
        Against::Fixed(Bands::default())
    }
}

impl Against {
    /// Against `expectation` under `rule` where there is one; else the
    /// fixed `bands` (a player with no usual on the chart: round S5c's
    /// choice, kept, proposed).
    pub fn expecting(bands: &Bands, rule: &ByPart, expectation: Option<Expectation>) -> Against {
        match expectation {
            Some(expectation) if expectation.usual.is_finite() => Against::ByPart {
                rule: rule.clone(),
                expectation,
            },
            _ => Against::Fixed(bands.clone()),
        }
    }

    /// The hybrid ([`HYBRID`]) of `rule` and `bands` against
    /// `expectation` where there is one; else the fixed `bands`, as
    /// [`Against::expecting`].
    pub fn hybrid(bands: &Bands, rule: &ByPart, expectation: Option<Expectation>) -> Against {
        match Against::expecting(bands, rule, expectation) {
            Against::ByPart { rule, expectation } => Against::Hybrid {
                rule,
                bands: bands.clone(),
                expectation,
            },
            fixed => fixed,
        }
    }

    /// The band of the trend `share` over bars `first` to `last`, and
    /// what was expected there where it is read against an expectation.
    pub fn band(&self, first: i64, last: i64, share: f64) -> (Form, Option<ExpectedAt>) {
        match self {
            Against::Fixed(b) => (b.of(share), None),
            Against::ByPart { rule, expectation } => {
                let at = expectation.at(first, last);
                (rule.of(at.expected, at.spread, share), Some(at))
            }
            Against::Hybrid {
                rule,
                bands,
                expectation,
            } => {
                let at = expectation.at(first, last);
                let by_part = rule.of(at.expected, at.spread, share);
                (hybrid(by_part, bands.of(share)), Some(at))
            }
        }
    }

    /// The rule's name, for the record.
    pub fn name(&self) -> &'static str {
        match self {
            Against::Fixed(_) => super::EVALUATION,
            Against::ByPart { .. } => BY_PART,
            Against::Hybrid { .. } => HYBRID,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Flat and narrow (no spread), the edges are the floors: S5c's
    /// bands, each inclusive, a hair short of it the next band in.
    #[test]
    fn with_no_spread_the_edges_are_the_floors() {
        let rule = ByPart::default();
        let band = |share: f64| rule.of(0.90, 0.0, share);
        assert_eq!(band(0.87), Form::Rough);
        assert_eq!(band(0.8701), Form::Even);
        assert_eq!(band(0.9199), Form::Even);
        assert_eq!(band(0.92), Form::Strong);
        assert_eq!(band(0.9499), Form::Strong);
        assert_eq!(band(0.95), Form::OnFire);
        for (points, most, form) in [
            (87, 100, Form::Rough),
            (276, 300, Form::Strong),
            (285, 300, Form::OnFire),
        ] {
            assert_eq!(band(points as f64 / most as f64), form, "{points}/{most}");
        }
        // A spread under the floors' changes nothing.
        assert_eq!(rule.edges(0.013), rule.edges(0.0));
        assert_eq!(
            rule.edges(0.0),
            Edges {
                under: 0.03,
                over: 0.02,
                far_over: 0.05
            }
        );
    }

    /// A noisy bar widens the bands by k spreads (k + 1 for On fire).
    #[test]
    fn a_spread_widens_the_bands() {
        let rule = ByPart::default();
        let s = 0.04;
        let e = rule.edges(s);
        assert!((e.under - 0.06).abs() < 1e-12 && (e.over - 0.06).abs() < 1e-12);
        assert!((e.far_over - 0.10).abs() < 1e-12);
        let band = |share: f64| rule.of(0.75, s, share);
        // 3 under and 2 over are Even now; 6 under Rough, 6 over Strong,
        // 10 over On fire (from 89%: 85% is not).
        assert_eq!(band(0.72), Form::Even);
        assert_eq!(band(0.77), Form::Even);
        assert_eq!(band(0.69), Form::Rough);
        assert_eq!(band(0.81), Form::Strong);
        assert_eq!(band(0.85), Form::Strong);
        assert_eq!(rule.of(0.80, s, 0.90), Form::OnFire);
        assert_eq!(rule.of(0.80, s, 0.8999), Form::Strong);
        // A spread that is not a number is none.
        assert_eq!(rule.edges(f64::NAN), rule.edges(0.0));
    }

    /// Round S5c's guard rails hold whatever the expectation.
    #[test]
    fn the_guard_rails_hold() {
        let rule = ByPart::default();
        assert_eq!(rule.of(0.40, 0.0, 0.59), Form::Even);
        assert_eq!(rule.of(0.40, 0.0, 0.60), Form::Strong);
        assert_eq!(rule.of(0.40, 0.0, 0.37), Form::Rough);
        assert_eq!(rule.of(0.65, 0.0, 0.8899), Form::Strong);
        assert_eq!(rule.of(0.65, 0.0, 0.89), Form::OnFire);
        assert_eq!(rule.of(1.0, 0.05, 0.98), Form::OnFire);
        let moved = ByPart {
            on_fire: 1.5,
            ..ByPart::default()
        };
        assert_eq!(moved.of(1.0, 0.0, 0.97), Form::Rough);
        assert_eq!(moved.of(1.0, 0.0, 0.98), Form::Even);
    }

    fn part(points: f64, most: f64, spread: f64) -> PartExpected {
        PartExpected {
            points,
            most,
            spread,
        }
    }

    /// The shape moves the usual by its window's distance from its whole
    /// song; the spread is the last bar's.
    #[test]
    fn the_shape_moves_the_usual_by_its_window() {
        // An easy half (95%) and a hard half (65%), equal most: whole 80%.
        let mut parts = vec![part(95.0, 100.0, 0.02); 4];
        parts.extend(vec![part(65.0, 100.0, 0.07); 4]);
        let e = Expectation { usual: 0.75, parts };
        assert!((e.whole().unwrap() - 0.80).abs() < 1e-12);
        let at = e.at(0, 3);
        assert!((at.expected - 0.90).abs() < 1e-12 && at.spread == 0.02);
        let at = e.at(4, 7);
        assert!((at.expected - 0.60).abs() < 1e-12 && at.spread == 0.07);
        let at = e.at(0, 7);
        assert!((at.expected - 0.75).abs() < 1e-12);
        // Never more than all the most points.
        let high = Expectation {
            usual: 0.97,
            ..e.clone()
        };
        assert_eq!(high.at(0, 3).expected, MOST_EXPECTED);
        // Bars before the first and past the last read the ends.
        assert_eq!(e.at(-3, -1), e.at(0, 0));
        assert_eq!(e.at(9, 12), e.at(7, 7));
        // A window of no most: the usual, the bar's spread.
        let quiet = Expectation {
            usual: 0.85,
            parts: vec![part(50.0, 50.0, 0.03), part(-10.0, 0.0, 0.04)],
        };
        assert_eq!(
            quiet.at(1, 1),
            ExpectedAt {
                expected: 0.85,
                spread: 0.04
            }
        );
        // Flat: the usual everywhere, no spread.
        let flat = Expectation::flat(0.73);
        assert_eq!(flat.whole(), None);
        assert_eq!(
            flat.at(2, 9),
            ExpectedAt {
                expected: 0.73,
                spread: 0.0
            }
        );
    }

    /// With no usual, the fixed bands; with one, the rule's name and what
    /// was expected.
    #[test]
    fn against_an_expectation_or_the_fixed_bands() {
        let bands = Bands::default();
        let rule = ByPart::default();
        let fixed = Against::expecting(&bands, &rule, None);
        assert_eq!(fixed, Against::default());
        assert_eq!(fixed.name(), super::super::EVALUATION);
        assert_eq!(fixed.band(0, 7, 0.93), (Form::Strong, None));
        let nan = Against::expecting(&bands, &rule, Some(Expectation::flat(f64::NAN)));
        assert_eq!(nan, fixed);
        let by = Against::expecting(&bands, &rule, Some(Expectation::flat(0.91)));
        assert_eq!(by.name(), BY_PART);
        let (form, at) = by.band(0, 7, 0.93);
        assert_eq!(form, Form::Strong);
        assert_eq!(at.map(|a| a.expected), Some(0.91));
    }

    /// Round E5a: by part's Rough and praise stand; its Even takes the
    /// fixed bands' praise, never their Rough.
    #[test]
    fn the_hybrid_keeps_by_part_but_where_it_says_even() {
        use Form::*;
        for by_part in Form::ALL {
            for fixed in Form::ALL {
                let want = match (by_part, fixed) {
                    (Even, Strong) => Strong,
                    (Even, OnFire) => OnFire,
                    _ => by_part,
                };
                assert_eq!(hybrid(by_part, fixed), want, "{by_part:?} {fixed:?}");
            }
        }
    }

    /// Round E5a: the hybrid against an expectation, and the fixed bands
    /// where there is none.
    #[test]
    fn the_hybrid_against_an_expectation_or_the_fixed_bands() {
        let bands = Bands::default();
        let rule = ByPart::default();
        assert_eq!(Against::hybrid(&bands, &rule, None), Against::default());
        assert_eq!(
            Against::hybrid(&bands, &rule, Some(Expectation::flat(f64::NAN))),
            Against::default()
        );
        let at = |usual: f64, share: f64| {
            let against = Against::hybrid(&bands, &rule, Some(Expectation::flat(usual)));
            assert_eq!(against.name(), HYBRID);
            let (form, expected) = against.band(0, 7, share);
            assert_eq!(expected.map(|e| e.expected), Some(usual));
            let by_part = Against::expecting(&bands, &rule, Some(Expectation::flat(usual)));
            (form, by_part.band(0, 7, share).0, bands.of(share))
        };
        // Playing as usual at 91%: by part Even, the fixed bands' Strong.
        assert_eq!(at(0.91, 0.91), (Form::Strong, Form::Even, Form::Strong));
        // 4 points under a usual of 90%: Rough, whatever the fixed say.
        assert_eq!(at(0.90, 0.86), (Form::Rough, Form::Rough, Form::Even));
        // Under 60% where 57% is usual: Even, never the fixed Rough.
        assert_eq!(at(0.57, 0.55), (Form::Even, Form::Even, Form::Rough));
        // Over a usual of 70% by 10 points: by part's own praise.
        assert_eq!(at(0.70, 0.80), (Form::Strong, Form::Strong, Form::Even));
        // 98% and up: On fire in all three.
        assert_eq!(at(0.99, 0.985), (Form::OnFire, Form::OnFire, Form::OnFire));
    }
}
