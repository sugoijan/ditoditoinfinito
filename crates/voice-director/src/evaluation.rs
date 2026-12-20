//! The hidden evaluation (plan `announcer-revamp`, section 2.6, C5)
//! against fixed bands alone (round S4a: built before the expectation
//! and the best's pace of step 5, so that it compares with nothing yet).
//! A pure function of the judgments: each one's points and the most it
//! could have given, when it was judged and in which bar. The director is
//! told what it says; it never reads judgments. Since round S4b (step 4)
//! the game's announcer runs it under DDI, in a play of one's own: its
//! remarks in place of today's hot and good comments (O14; round S4a
//! compared the two for the maintainer).
//!
//! - **Accuracy so far**: the points over the most of the judgments so
//!   far (DDI's accuracy divides by the whole chart's most and climbs from
//!   zero; this does not).
//! - **The trend**: the same over the last [`Evaluation::bars`] bars
//!   (eight) that had judgments in them: a break's empty bars do not
//!   count, so a break neither empties the trend nor ages it.
//! - **The form** ([`Form`]): the trend's band ([`Bands`]), with
//!   hysteresis: entered or left only once [`Evaluation::hold`] bars
//!   (two) in a row ended on the same side of the form there is; the
//!   band of the last of them then. None until that many bars have
//!   ended: a chart of one bar has none.
//! - **Settled** ([`Watch::settled`]): the form where the last ended
//!   bar's band agrees with it, else none: a remark is said only then,
//!   and waits otherwise (2.14 item 30, the maintainer's of 2026-12-18,
//!   "for now"). The hysteresis is unchanged.
//!
//! - **Stretches** ([`Stretches`], [`Watch::stretch`]): from the form
//!   settling in a band until it settles in another, numbered in turn, so
//!   that a remark said once a stretch (Rough's, round S9, 2.14 item 28,
//!   decided 2026-12-18) knows which it is in. A stretch is not ended by
//!   a while unsettled: settling back in the same band goes on with it.
//!
//! Every number PROPOSED (round S4a), named here, to be tuned:
//! [`EVALUATION`]. A bar is four beats; the caller says which bar a
//! judgment falls in (the bar of the time it was judged, so that bars
//! come in order).
//!
//! **Against an expectation by part** (round E4, [`by_part`], every
//! number PROPOSED; read in the game only behind the experimental
//! remarks, `announcer.remarks`, off by default, since round E5b): the
//! same trend, its band read against what is expected of the player at
//! each bar, with bands as wide as the trend's spread there
//! ([`Watch::against`]). The hysteresis, "settled" and the stretches are
//! the same. **The hybrid** (round E5a, [`by_part::hybrid`], PROPOSED,
//! behind the same choice): by part, but where it says Even the fixed
//! bands' praise.

mod by_part;

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

pub use by_part::{
    Against, BY_PART, ByPart, Edges, Expectation, ExpectedAt, HYBRID, MOST_EXPECTED, PartExpected,
    hybrid,
};

/// The rule's name, for the record (PROPOSED, round S4a).
pub const EVALUATION: &str = "evaluation-bands-v0";

/// The evaluation's numbers (PROPOSED, round S4a).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Evaluation {
    /// How many bars with judgments the trend reads (section 2.6: the
    /// last eight).
    pub bars: u32,
    /// How many bars in a row must end on one side of the form for it to
    /// move (section 2.6: two).
    pub hold: u32,
    pub bands: Bands,
}

impl Default for Evaluation {
    fn default() -> Evaluation {
        Evaluation {
            bars: 8,
            hold: 2,
            bands: Bands::default(),
        }
    }
}

/// The fixed bands, as shares of the most points (section 2.6 gives
/// Rough under 60% and On fire from 98% "with no expectation"; Even's and
/// Strong's edges are PROPOSED, tied to DDI's grades: Even from B's 60%,
/// Strong from S's 89%).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bands {
    /// Even from here (below: Rough).
    pub even: f64,
    /// Strong from here.
    pub strong: f64,
    /// On fire from here.
    pub on_fire: f64,
}

impl Default for Bands {
    fn default() -> Bands {
        Bands {
            even: 0.60,
            strong: 0.89,
            on_fire: 0.98,
        }
    }
}

impl Bands {
    /// The band of `share`.
    pub fn of(&self, share: f64) -> Form {
        if share >= self.on_fire {
            Form::OnFire
        } else if share >= self.strong {
            Form::Strong
        } else if share >= self.even {
            Form::Even
        } else {
            Form::Rough
        }
    }
}

/// How the play is going, as the evaluation says it (section 2.6's
/// states).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Rough,
    Even,
    Strong,
    OnFire,
}

impl Form {
    pub const ALL: [Form; 4] = [Form::Rough, Form::Even, Form::Strong, Form::OnFire];

    /// Its name in a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Form::Rough => "Rough",
            Form::Even => "Even",
            Form::Strong => "Strong",
            Form::OnFire => "On fire",
        }
    }

    /// The core's kind of its remark ([`crate::Rules::kinds`]).
    pub fn kind(self) -> &'static str {
        match self {
            Form::Rough => "remark_rough",
            Form::Even => "remark_even",
            Form::Strong => "remark_strong",
            Form::OnFire => "remark_on_fire",
        }
    }
}

/// The stretches of the evaluation's settled form (round S9, 2.14 item
/// 28, decided by the maintainer 2026-12-18): a stretch runs from the
/// form settling in a band ([`Watch::settled`]) until it settles in
/// another; each is numbered, from 1, as it begins. A while unsettled
/// between two settlings in the same band does not end it. The game's
/// watch keeps one ([`Watch::stretch`]); the study numbers its scripted
/// states with one, so that both number them alike.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stretches {
    /// The band the form last settled in.
    form: Option<Form>,
    /// The number of the stretch it is in (0: none yet).
    count: u32,
}

impl Stretches {
    /// The form settled in `form`: the number of the stretch it is in now,
    /// a new one where it last settled in another band.
    pub fn settled(&mut self, form: Form) -> u32 {
        if self.form != Some(form) {
            self.form = Some(form);
            self.count = self.count.saturating_add(1);
        }
        self.count
    }

    /// The number of the stretch now; 0 before the form first settled.
    pub fn now(&self) -> u32 {
        self.count
    }
}

/// One judgment.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Judged {
    /// When it was judged, song seconds.
    pub at: f64,
    /// The bar (four beats) it was judged in: never before the last
    /// judgment's (one that is is counted in the last judgment's bar).
    pub bar: i64,
    /// Its points (negative for a miss, a mine, a Boo).
    pub points: i64,
    /// The most it could have given (0 for a mine or a Boo).
    pub most: i64,
}

/// The evaluation as a bar ended.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    /// When it was known: the first judgment past the bar, or the time
    /// the caller closed it ([`Watch::close_before`]).
    pub at: f64,
    /// The bar that ended.
    pub bar: i64,
    /// The points over the most of every judgment so far.
    pub accuracy: f64,
    /// The same over the last [`Evaluation::bars`] bars with judgments.
    pub trend: f64,
    /// The form after it.
    pub form: Option<Form>,
}

/// A bar's sums.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bar {
    bar: i64,
    points: i64,
    most: i64,
}

/// The evaluation as a play goes: fed each judgment, and a bar closed
/// once its time has passed.
#[derive(Clone, Debug)]
pub struct Watch {
    rule: Evaluation,
    /// What the trend's band is read against (round E4): the rule's fixed
    /// bands unless made [`Watch::against`] something else.
    against: Against,
    /// What was expected at the last bar ended, where it is read against
    /// an expectation.
    expected: Option<ExpectedAt>,
    /// The bar judgments are coming in.
    open: Option<Bar>,
    /// The last bar closed: a judgment of it or one before, come late (an
    /// input stamped before a bar's end, judged in the frame after the
    /// one that closed it), is counted in the next (review 5, F5).
    closed: Option<i64>,
    /// The last bars ended with judgments in them, the newest last.
    ended: VecDeque<Bar>,
    /// Sums of every judgment so far.
    points: i64,
    most: i64,
    /// The points of bars that ended with no most (a mine or a Boo in a
    /// break), carried into the next bar.
    carried: i64,
    form: Option<Form>,
    /// Bars ended in a row on one side of the form (none: above it, or
    /// any where there is none), and the band of the last.
    away: u32,
    side: Option<bool>,
    /// The band of the last bar ended with judgments (its trend's).
    band: Option<Form>,
    /// How many bars ended with judgments, of all.
    count: u32,
    /// The stretches its settled form went through (round S9).
    stretches: Stretches,
}

impl Watch {
    /// Against `rule`'s fixed bands (the game's).
    pub fn new(rule: &Evaluation) -> Watch {
        Watch::against(rule, Against::Fixed(rule.bands.clone()))
    }

    /// `rule`'s bars and hold, the trend's band read against `against`
    /// (round E4, the study's).
    pub fn against(rule: &Evaluation, against: Against) -> Watch {
        Watch {
            rule: rule.clone(),
            against,
            expected: None,
            open: None,
            closed: None,
            ended: VecDeque::with_capacity(rule.bars as usize + 1),
            points: 0,
            most: 0,
            carried: 0,
            form: None,
            away: 0,
            side: None,
            band: None,
            count: 0,
            stretches: Stretches::default(),
        }
    }

    /// A judgment, the bars before its own ended first (at its time): the
    /// evaluation of the bar that ended, where one with judgments did. One
    /// of a bar already closed counts in the bar after it, as one of a bar
    /// before the last judgment's counts in that one ([`Judged::bar`]).
    pub fn judged(&mut self, j: &Judged) -> Option<Point> {
        let bar = self
            .closed
            .map_or(j.bar, |c| j.bar.max(c.saturating_add(1)));
        let ended = self.close_before(bar, j.at);
        self.points += j.points;
        self.most += j.most;
        let open = self.open.get_or_insert(Bar {
            bar,
            points: 0,
            most: 0,
        });
        open.points += j.points;
        open.most += j.most;
        ended
    }

    /// The bar judgments are coming in ended, at `at`, if it is before
    /// `bar` (a frame past its last beat): its evaluation, where it had
    /// judgments.
    pub fn close_before(&mut self, bar: i64, at: f64) -> Option<Point> {
        let open = self.open.filter(|o| o.bar < bar)?;
        self.open = None;
        self.closed = Some(open.bar);
        let mut ended = open;
        ended.points += std::mem::take(&mut self.carried);
        if ended.most <= 0 {
            self.carried = ended.points;
            return None;
        }
        self.ended.push_back(ended);
        while self.ended.len() > self.rule.bars.max(1) as usize {
            self.ended.pop_front();
        }
        self.count += 1;
        let trend = self.trend().unwrap_or(0.0);
        let first = self.ended.front().map_or(ended.bar, |b| b.bar);
        let (band, expected) = self.against.band(first, ended.bar, trend);
        self.expected = expected;
        self.band = Some(band);
        self.settle(band);
        if let Some(form) = self.settled() {
            self.stretches.settled(form);
        }
        Some(Point {
            at,
            bar: ended.bar,
            accuracy: self.accuracy().unwrap_or(0.0),
            trend,
            form: self.form,
        })
    }

    /// The form after a bar of band `band` ended.
    fn settle(&mut self, band: Form) {
        let side = match self.form {
            Some(f) if f == band => {
                self.away = 0;
                self.side = None;
                return;
            }
            Some(f) => Some(band > f),
            None => None,
        };
        if self.away > 0 && self.side == side {
            self.away += 1;
        } else {
            self.away = 1;
            self.side = side;
        }
        if self.away >= self.rule.hold {
            self.form = Some(band);
            self.away = 0;
            self.side = None;
        }
    }

    /// The points over the most so far; none before a judgment that could
    /// give any.
    pub fn accuracy(&self) -> Option<f64> {
        (self.most > 0).then(|| self.points as f64 / self.most as f64)
    }

    /// The points over the most of the last bars ended
    /// ([`Evaluation::bars`]); none before one has.
    pub fn trend(&self) -> Option<f64> {
        let (points, most) = self
            .ended
            .iter()
            .fold((0, 0), |(p, m), b| (p + b.points, m + b.most));
        (most > 0).then(|| points as f64 / most as f64)
    }

    /// The form; none until [`Evaluation::hold`] bars with judgments
    /// have ended.
    pub fn form(&self) -> Option<Form> {
        self.form
    }

    /// The band of the last bar ended with judgments (of the trend
    /// then); none before one has.
    pub fn band(&self) -> Option<Form> {
        self.band
    }

    /// The form where the last ended bar's band agrees with it: a remark
    /// may be said of it (2.14 item 30, decided 2026-12-18 "for now");
    /// none where they differ (the remark waits) or there is no form.
    pub fn settled(&self) -> Option<Form> {
        self.form.filter(|&f| self.band == Some(f))
    }

    /// The form is there, but the last ended bar's band does not agree
    /// with it: a remark waits ([`Watch::settled`]).
    pub fn unsettled(&self) -> bool {
        self.form.is_some() && self.settled().is_none()
    }

    /// The number of the stretch the settled form is in ([`Stretches`],
    /// round S9): from 1, each time the form settles in a band other than
    /// the last it settled in; 0 before it first settled.
    pub fn stretch(&self) -> u32 {
        self.stretches.now()
    }

    /// How many bars with judgments have ended.
    pub fn bars_ended(&self) -> u32 {
        self.count
    }

    /// What the trend's band is read against.
    pub fn read_against(&self) -> &Against {
        &self.against
    }

    /// What was expected of the trend at the last bar ended, where it is
    /// read against an expectation (round E4).
    pub fn expected(&self) -> Option<ExpectedAt> {
        self.expected
    }
}

/// The evaluation of a whole play: each bar with judgments as it ended
/// (the last at the last judgment's time), `judged` in the order judged.
pub fn evaluate(rule: &Evaluation, judged: &[Judged]) -> Vec<Point> {
    evaluate_against(rule, &Against::Fixed(rule.bands.clone()), judged)
}

/// [`evaluate`] with the trend's band read against `against` (round E4).
pub fn evaluate_against(rule: &Evaluation, against: &Against, judged: &[Judged]) -> Vec<Point> {
    let mut w = Watch::against(rule, against.clone());
    let mut out: Vec<Point> = judged.iter().filter_map(|j| w.judged(j)).collect();
    if let Some(last) = judged.last() {
        out.extend(w.close_before(i64::MAX, last.at));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` judgments a bar for each bar's share in `shares` (none: a bar
    /// of the break), from bar 0, a second a bar: taps of 50, a share's
    /// points spread over them.
    fn bars(shares: &[Option<f64>], n: i64) -> Vec<Judged> {
        let mut out = Vec::new();
        for (bar, share) in shares.iter().enumerate() {
            let Some(share) = share else { continue };
            let total = (share * (50 * n) as f64).round() as i64;
            for k in 0..n {
                let points = total / n + i64::from(k < total % n);
                out.push(Judged {
                    at: bar as f64 + k as f64 / n as f64,
                    bar: bar as i64,
                    points,
                    most: 50,
                });
            }
        }
        out
    }

    fn steady(share: f64, count: usize) -> Vec<Option<f64>> {
        vec![Some(share); count]
    }

    fn forms(points: &[Point]) -> Vec<Option<Form>> {
        points.iter().map(|p| p.form).collect()
    }

    /// Each band, held: its form from the second bar's end.
    #[test]
    fn each_band_held_is_its_form_from_the_second_bar() {
        let rule = Evaluation::default();
        for (share, form) in [
            (0.995, Form::OnFire),
            (0.98, Form::OnFire),
            (0.93, Form::Strong),
            (0.89, Form::Strong),
            (0.75, Form::Even),
            (0.60, Form::Even),
            (0.45, Form::Rough),
            (-0.4, Form::Rough),
        ] {
            let points = evaluate(&rule, &bars(&steady(share, 10), 8));
            assert_eq!(points.len(), 10, "{share}");
            assert_eq!(points[0].form, None, "{share}");
            assert!(points[1..].iter().all(|p| p.form == Some(form)), "{share}");
            for p in &points {
                assert!((p.trend - share).abs() < 1e-9, "{share}: {p:?}");
                assert!((p.accuracy - share).abs() < 1e-9, "{share}: {p:?}");
            }
        }
    }

    /// The trend reads the last eight bars; the accuracy every judgment.
    #[test]
    fn the_trend_reads_eight_bars_and_the_accuracy_all() {
        let mut shares = steady(0.5, 8);
        shares.extend(steady(1.0, 8));
        let points = evaluate(&Evaluation::default(), &bars(&shares, 4));
        let at = |bar: usize| points[bar];
        assert!((at(7).trend - 0.5).abs() < 1e-9);
        assert!((at(11).trend - 0.75).abs() < 1e-9);
        assert!((at(15).trend - 1.0).abs() < 1e-9);
        assert!((at(15).accuracy - 0.75).abs() < 1e-9);
        // Rough, Even once two bars ended at or above 60%, Strong once two
        // at or above 89%, On fire once two at 98% and up (the band of the
        // last of the two each time).
        let f = forms(&points);
        assert_eq!(f[7], Some(Form::Rough));
        let first = |form| f.iter().position(|&x| x == Some(form));
        // Trend 0.5 + k/16: 0.5625, 0.625 (bar 9), 0.6875 (bar 10)...
        assert_eq!(first(Form::Even), Some(10));
        // 0.875, 0.9375 (bar 14), 1.0 (bar 15): two above Even, the last
        // On fire's.
        assert_eq!(first(Form::Strong), None);
        assert_eq!(first(Form::OnFire), Some(15));
    }

    /// A trend going over and under a band's edge bar after bar never
    /// moves the form; two bars on one side do.
    #[test]
    fn a_trend_at_a_band_s_edge_does_not_flap() {
        // One bar read, so the trend is the bar's own share.
        let rule = Evaluation {
            bars: 1,
            ..Evaluation::default()
        };
        let mut shares = steady(0.93, 3);
        for k in 0..12 {
            shares.push(Some(if k % 2 == 0 { 0.885 } else { 0.895 }));
        }
        let points = evaluate(&rule, &bars(&shares, 40));
        assert!(
            points[1..].iter().all(|p| p.form == Some(Form::Strong)),
            "{:?}",
            forms(&points)
        );
        // Two bars under it: Even; one back over, Even still.
        shares.extend([Some(0.885), Some(0.88), Some(0.90), Some(0.88)]);
        let points = evaluate(&rule, &bars(&shares, 40));
        let f = forms(&points);
        assert_eq!(
            f[15..],
            [
                Some(Form::Strong),
                Some(Form::Even),
                Some(Form::Even),
                Some(Form::Even)
            ]
        );
        // A bar above and one below are not two on one side.
        let mut shares = steady(0.93, 3);
        shares.extend([Some(0.99), Some(0.70), Some(0.99), Some(0.70)]);
        let f = forms(&evaluate(&rule, &bars(&shares, 40)));
        assert!(f[1..].iter().all(|&x| x == Some(Form::Strong)), "{f:?}");
        // Two below, of two bands: the last one's.
        let mut shares = steady(0.93, 3);
        shares.extend([Some(0.70), Some(0.40)]);
        let f = forms(&evaluate(&rule, &bars(&shares, 40)));
        assert_eq!(f[4], Some(Form::Rough));
    }

    /// With the eight bars, a trend going a little under Strong's edge
    /// and back bar after bar: Strong still; two bars under it: Even.
    #[test]
    fn eight_bars_around_an_edge_move_the_form_once() {
        let rule = Evaluation::default();
        let mut shares = steady(0.8905, 8);
        // Each bar 1.6 points under or over the window's: the trend 0.8885
        // and 0.8905 by turns.
        for k in 0..8 {
            shares.push(Some(if k % 2 == 0 { 0.8745 } else { 0.9065 }));
        }
        let points = evaluate(&rule, &bars(&shares, 200));
        let trends: Vec<f64> = points[8..].iter().map(|p| p.trend).collect();
        for (k, t) in trends.iter().enumerate() {
            let expect = if k % 2 == 0 { 0.8885 } else { 0.8905 };
            assert!((t - expect).abs() < 1e-9, "{trends:?}");
        }
        assert!(
            points[1..].iter().all(|p| p.form == Some(Form::Strong)),
            "{:?}",
            forms(&points)
        );
        // Bars of 0.8745 from there: the first takes the place of one
        // (the trend 0.8905 still), the next two bring it under twice:
        // Even at the second.
        shares.extend([Some(0.8745); 3]);
        let points = evaluate(&rule, &bars(&shares, 200));
        assert!((points[17].trend - 0.8865).abs() < 1e-9);
        assert_eq!(
            forms(&points)[16..],
            [Some(Form::Strong), Some(Form::Strong), Some(Form::Even)]
        );
    }

    /// A break: its empty bars neither count for the trend nor for the
    /// two bars, and do not empty the trend.
    #[test]
    fn a_break_s_empty_bars_do_not_count() {
        let rule = Evaluation::default();
        let mut shares = steady(0.5, 8);
        shares.extend(vec![None; 16]);
        shares.extend(steady(0.99, 8));
        let points = evaluate(&rule, &bars(&shares, 6));
        assert_eq!(points.len(), 16);
        // The first bar after it reads seven bars before it and itself.
        let after = points[8];
        assert_eq!(after.bar, 24);
        assert!((after.trend - (7.0 * 0.5 + 0.99) / 8.0).abs() < 1e-9);
        assert_eq!(after.form, Some(Form::Rough));
        // The bars before it and after it count as if in a row.
        let mut joined = steady(0.5, 8);
        joined.extend(steady(0.99, 8));
        let plain = evaluate(&rule, &bars(&joined, 6));
        assert_eq!(forms(&points), forms(&plain));
        for (a, b) in points.iter().zip(&plain) {
            assert!((a.trend - b.trend).abs() < 1e-9);
        }
        // A mine stepped on in the break is carried into the next bar.
        let mut judged = bars(&shares, 6);
        judged.insert(
            48,
            Judged {
                at: 12.0,
                bar: 12,
                points: -50,
                most: 0,
            },
        );
        let mined = evaluate(&rule, &judged);
        assert_eq!(mined.len(), 16);
        let expect = (7.0 * 0.5 * 300.0 + 0.99 * 300.0 - 50.0) / 2400.0;
        assert!((mined[8].trend - expect).abs() < 1e-3, "{:?}", mined[8]);
    }

    /// A short chart: no form before two bars have ended, none at all on
    /// a chart of one bar.
    #[test]
    fn a_short_chart_has_a_form_only_after_two_bars() {
        let rule = Evaluation::default();
        let one = evaluate(&rule, &bars(&steady(0.99, 1), 30));
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].form, None);
        let three = evaluate(&rule, &bars(&steady(0.95, 3), 4));
        assert_eq!(
            forms(&three),
            [None, Some(Form::Strong), Some(Form::Strong)]
        );
        let mut w = Watch::new(&rule);
        assert_eq!((w.accuracy(), w.trend(), w.form()), (None, None, None));
        // A Boo alone gives no accuracy.
        w.judged(&Judged {
            at: 0.0,
            bar: 0,
            points: -5,
            most: 0,
        });
        assert_eq!(w.accuracy(), None);
    }

    /// Bars closed by the frames as the play goes (a frame past each bar's
    /// end) give what the whole play's evaluation gives, bar for bar.
    #[test]
    fn closed_by_frames_it_is_the_whole_play_s() {
        let rule = Evaluation::default();
        let mut shares = steady(0.97, 5);
        shares.extend(vec![None; 3]);
        shares.extend(steady(0.55, 6));
        shares.extend(steady(0.99, 9));
        let judged = bars(&shares, 7);
        let whole = evaluate(&rule, &judged);
        let mut w = Watch::new(&rule);
        let mut live = Vec::new();
        let mut next = judged.iter().peekable();
        let mut t = 0.0;
        while t < shares.len() as f64 + 1.0 {
            while let Some(j) = next.next_if(|j| j.at <= t) {
                live.extend(w.judged(j));
            }
            live.extend(w.close_before(t.floor() as i64, t));
            t += 1.0 / 60.0;
        }
        assert_eq!(live.len(), whole.len());
        for (a, b) in live.iter().zip(&whole) {
            assert_eq!((a.bar, a.form), (b.bar, b.form));
            assert!((a.trend - b.trend).abs() < 1e-12 && (a.accuracy - b.accuracy).abs() < 1e-12);
        }
    }

    /// A remark waits while the last bar's band differs from the form
    /// (2.14 item 30): the form held by the hysteresis is not settled
    /// then, and is again once a bar ends in its band; a form moved is
    /// settled at once (the last bar's band is the new form's).
    #[test]
    fn settled_only_where_the_last_bar_agrees() {
        let rule = Evaluation {
            bars: 1,
            ..Evaluation::default()
        };
        let mut w = Watch::new(&rule);
        let mut t = 0.0;
        let mut bar = 0;
        let mut feed = |w: &mut Watch, share: f64| {
            let points = (share * 50.0 * 10.0).round() as i64;
            for k in 0..10 {
                w.judged(&Judged {
                    at: t,
                    bar,
                    points: points / 10 + i64::from(k < points % 10),
                    most: 50,
                });
                t += 0.1;
            }
            bar += 1;
            w.close_before(bar, t);
        };
        feed(&mut w, 0.93);
        assert_eq!((w.form(), w.settled(), w.unsettled()), (None, None, false));
        feed(&mut w, 0.93);
        assert_eq!(w.settled(), Some(Form::Strong));
        // One bar under: Strong still, but not settled; it waits.
        feed(&mut w, 0.70);
        assert_eq!((w.form(), w.band()), (Some(Form::Strong), Some(Form::Even)));
        assert_eq!((w.settled(), w.unsettled()), (None, true));
        // Back: settled again.
        feed(&mut w, 0.95);
        assert_eq!(w.settled(), Some(Form::Strong));
        // Two under, of two bands: Rough, settled at once.
        feed(&mut w, 0.70);
        feed(&mut w, 0.40);
        assert_eq!(w.settled(), Some(Form::Rough));
    }

    /// Round S9: a stretch runs from the form settling in a band until it
    /// settles in another; a while unsettled between two settlings in one
    /// band goes on with the same stretch.
    #[test]
    fn a_stretch_lasts_until_the_form_settles_in_another_band() {
        let rule = Evaluation {
            bars: 1,
            ..Evaluation::default()
        };
        let mut w = Watch::new(&rule);
        let (mut t, mut bar) = (0.0, 0);
        let mut feed = |w: &mut Watch, share: f64| {
            let points = (share * 500.0).round() as i64;
            for k in 0..10 {
                w.judged(&Judged {
                    at: t,
                    bar,
                    points: points / 10 + i64::from(k < points % 10),
                    most: 50,
                });
                t += 0.1;
            }
            bar += 1;
            w.close_before(bar, t);
            (w.settled(), w.stretch())
        };
        assert_eq!(feed(&mut w, 0.40), (None, 0));
        assert_eq!(feed(&mut w, 0.40), (Some(Form::Rough), 1));
        // One bar of Even: unsettled, the same stretch; back in Rough, it
        // goes on.
        assert_eq!(feed(&mut w, 0.70), (None, 1));
        assert_eq!(feed(&mut w, 0.45), (Some(Form::Rough), 1));
        // Settled in Even: a new stretch; Rough again, another.
        assert_eq!(feed(&mut w, 0.70), (None, 1));
        assert_eq!(feed(&mut w, 0.70), (Some(Form::Even), 2));
        assert_eq!(feed(&mut w, 0.40), (None, 2));
        assert_eq!(feed(&mut w, 0.40), (Some(Form::Rough), 3));
        // The study's numbering of its scripted states is the same rule.
        let mut s = Stretches::default();
        let forms = [Form::Rough, Form::Rough, Form::Even, Form::Rough];
        assert_eq!(forms.map(|f| s.settled(f)), [1, 1, 2, 3]);
        assert_eq!(s.now(), 3);
    }

    /// The failing play of round S4a's comparison: a trend at 47.8% under
    /// a form still Even is not settled.
    #[test]
    fn a_falling_trend_under_an_even_form_waits() {
        let rule = Evaluation::default();
        let mut shares = steady(0.75, 8);
        shares.push(Some(0.75 - 8.0 * (0.75 - 0.478)));
        let points = evaluate(&rule, &bars(&shares, 50));
        assert!((points[8].trend - 0.478).abs() < 1e-3, "{:?}", points[8]);
        assert_eq!(points[8].form, Some(Form::Even));
        let mut w = Watch::new(&rule);
        for j in bars(&shares, 50) {
            w.judged(&j);
        }
        w.close_before(i64::MAX, 9.0);
        assert_eq!((w.form(), w.band()), (Some(Form::Even), Some(Form::Rough)));
        assert_eq!(w.settled(), None);
    }

    /// Round E4: a chart with an easy first half and a hard second half,
    /// played as expected of the player bar by bar. Read against one
    /// number for the whole song (S5c's bands: flat, k = 0) the easy half
    /// is On fire and the hard half Rough; against the shape it is Even
    /// throughout. Against the fixed bands the watch is the game's.
    #[test]
    fn a_steady_player_on_an_uneven_chart_is_even_against_the_shape() {
        let rule = Evaluation::default();
        let mut shares = steady(0.93, 12);
        shares.extend(steady(0.67, 12));
        let judged = bars(&shares, 20);
        // The shape: the same shares expected, most 1000 a bar; the
        // spread 2 points on the easy half, 6 on the hard.
        let parts: Vec<PartExpected> = shares
            .iter()
            .enumerate()
            .map(|(b, s)| PartExpected {
                points: s.unwrap() * 1000.0,
                most: 1000.0,
                spread: if b < 12 { 0.02 } else { 0.06 },
            })
            .collect();
        let usual = 0.80;
        let by_part = Against::ByPart {
            rule: ByPart::default(),
            expectation: Expectation {
                usual,
                parts: parts.clone(),
            },
        };
        let points = evaluate_against(&rule, &by_part, &judged);
        let f = forms(&points);
        assert!(f[1..].iter().all(|&x| x == Some(Form::Even)), "{f:?}");
        let one_number = Against::ByPart {
            rule: ByPart {
                k: 0.0,
                ..ByPart::default()
            },
            expectation: Expectation::flat(usual),
        };
        let f = forms(&evaluate_against(&rule, &one_number, &judged));
        assert_eq!(f[5], Some(Form::OnFire));
        assert_eq!(f.last(), Some(&Some(Form::Rough)));
        // The watch says what it expected: at the last bar the window is
        // the hard half's, 67% against a whole song of 80%: the usual less
        // 13 points.
        let mut w = Watch::against(&rule, by_part.clone());
        for j in &judged {
            w.judged(j);
        }
        w.close_before(i64::MAX, 99.0);
        let at = w.expected().unwrap();
        assert!(
            (at.expected - 0.67).abs() < 1e-9 && at.spread == 0.06,
            "{at:?}"
        );
        assert_eq!(w.read_against(), &by_part);
        // The fixed bands made explicit are the plain watch, bar for bar.
        let fixed = Against::Fixed(rule.bands.clone());
        assert_eq!(
            evaluate_against(&rule, &fixed, &judged),
            evaluate(&rule, &judged)
        );
        assert_eq!(Watch::new(&rule).expected(), None);
        // Made again: the same.
        assert_eq!(points, evaluate_against(&rule, &by_part, &judged));
    }

    /// Round E5a: the same steady player read by the hybrid keeps the
    /// fixed bands' Strong on the easy half (where by part says Even) and
    /// is Even on the hard half; a collapse there is Rough, as by part.
    #[test]
    fn the_hybrid_keeps_a_steady_good_stretch_s_praise() {
        let rule = Evaluation::default();
        let mut shares = steady(0.93, 12);
        shares.extend(steady(0.67, 12));
        let parts: Vec<PartExpected> = shares
            .iter()
            .enumerate()
            .map(|(b, s)| PartExpected {
                points: s.unwrap() * 1000.0,
                most: 1000.0,
                spread: if b < 12 { 0.02 } else { 0.06 },
            })
            .collect();
        let expectation = Expectation { usual: 0.80, parts };
        let hybrid = Against::hybrid(&rule.bands, &ByPart::default(), Some(expectation.clone()));
        let f = forms(&evaluate_against(&rule, &hybrid, &bars(&shares, 20)));
        assert!(f[1..12].iter().all(|&x| x == Some(Form::Strong)), "{f:?}");
        assert!(f[21..].iter().all(|&x| x == Some(Form::Even)), "{f:?}");
        // Four bars of a collapse at 45% in the hard half: Rough, then
        // Even again as the window leaves it.
        let mut fallen = shares.clone();
        fallen.splice(16..20, [Some(0.45); 4]);
        fallen.extend(steady(0.67, 12));
        let mut parts = expectation.parts.clone();
        parts.extend(vec![parts[23]; 12]);
        let against = Against::hybrid(
            &rule.bands,
            &ByPart::default(),
            Some(Expectation { usual: 0.80, parts }),
        );
        let f = forms(&evaluate_against(&rule, &against, &bars(&fallen, 20)));
        assert!(f[17..24].contains(&Some(Form::Rough)), "{f:?}");
        assert_eq!(f.last(), Some(&Some(Form::Even)), "{f:?}");
        let mut w = Watch::against(&rule, against.clone());
        for j in &bars(&fallen, 20) {
            w.judged(j);
        }
        w.close_before(i64::MAX, 99.0);
        assert!(w.expected().is_some());
        assert_eq!(w.read_against().name(), HYBRID);
    }

    /// A noisy stretch: the trend 4 points under what is expected for
    /// bars on end is Rough against one number (3 points) and Even where
    /// the spread there is 4 points (Rough from 6 under).
    #[test]
    fn a_wide_spread_keeps_a_small_dip_even() {
        let rule = Evaluation::default();
        let shares = steady(0.71, 12);
        let judged = bars(&shares, 20);
        let shape = |spread: f64| Against::ByPart {
            rule: ByPart::default(),
            expectation: Expectation {
                usual: 0.75,
                parts: vec![
                    PartExpected {
                        points: 750.0,
                        most: 1000.0,
                        spread,
                    };
                    12
                ],
            },
        };
        let f = forms(&evaluate_against(&rule, &shape(0.0), &judged));
        assert!(f[1..].iter().all(|&x| x == Some(Form::Rough)), "{f:?}");
        let f = forms(&evaluate_against(&rule, &shape(0.04), &judged));
        assert!(f[1..].iter().all(|&x| x == Some(Form::Even)), "{f:?}");
    }

    #[test]
    fn every_form_is_a_remark_of_the_rules() {
        let rules = crate::Rules::default();
        for f in Form::ALL {
            let kind = rules
                .kind(f.kind())
                .unwrap_or_else(|| panic!("{}", f.kind()));
            assert!(kind.has(crate::Tag::Evaluation) && kind.has(crate::Tag::Spaced));
        }
    }

    /// Review 5, F5: a judgment of a bar a frame already closed (an input
    /// stamped before the bar's end, judged in the next frame) counts in the
    /// next bar, as the doc of [`Judged::bar`] says: the play's watch ends as
    /// many bars as the whole play's evaluation.
    #[test]
    fn a_judgment_of_a_bar_already_closed_is_no_bar_of_its_own() {
        let rule = Evaluation::default();
        let j = |at: f64, bar: i64| Judged {
            at,
            bar,
            points: 50,
            most: 50,
        };
        let judged = [j(0.2, 0), j(0.6, 0), j(0.99, 0), j(1.2, 1), j(1.6, 1)];
        // As the play goes: a frame at 1.001 closes bar 0 before the input at
        // 0.99 (bar 0) reaches the evaluation in the next frame.
        let mut w = Watch::new(&rule);
        w.judged(&judged[0]);
        w.judged(&judged[1]);
        w.close_before(1, 1.001);
        w.judged(&judged[2]);
        w.close_before(1, 1.017);
        w.judged(&judged[3]);
        w.judged(&judged[4]);
        w.close_before(2, 2.001);
        let whole = evaluate(&rule, &judged);
        assert_eq!(w.bars_ended() as usize, whole.len());
    }
}
