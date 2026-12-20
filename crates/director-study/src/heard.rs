//! What a play's evaluation would have had said, as a model (round E5a,
//! plan `announcer-revamp`, section 2.6; every choice PROPOSED). FOR THE
//! STUDY ONLY: the game says its remarks through the session and the
//! director, where other lines (milestones, the combo, the comeback)
//! take their room too; this is the evaluation's part alone, so that a
//! kept play can be read under each rule without the session.
//!
//! The play's judgments are fed to the core's watch read against a rule,
//! each bar closed at its own end. Between one bar's end and the next,
//! the settled form ([`ddi_voice_director::EvaluationWatch::settled`],
//! none while it waits) has its remark said at the first moment the
//! director's spacing allows ([`ddi_voice_director::Spacing`]): once
//! remarks open, [`Spacing::after_line`] after the last remark's voiced
//! end, [`Spacing::between`] after the last remark's start where the form
//! is the same and [`Spacing::between_changed`] where it changed; Rough
//! once a stretch (round S9). The remark's voiced length is the caller's
//! (Clank's English remarks are about 1.1 s voiced).
//!
//! Where the session asks no remark, the model says none (review 8): in
//! danger the session asks the life's danger comment in the remark's
//! place (`Announcer::comment_line`: the remark only where the moment is
//! not in danger and the gauge counts no lives), and from a spot's
//! warning to that spot's end it keeps the remarks quiet (the marker
//! `remarks_quiet` that `Announcer::tick` raises beside spot ahead, read
//! by `may_comment` through the director's `remarks_from`). The caller
//! gives those stretches ([`danger_spans`] from a play's life record; a
//! spot's warning to its end, where the play's voice warned of it); a
//! remark due inside one is said at its end at the earliest. What the
//! danger comment itself does to the spacing after it is not modelled.

use ddi_voice_director::{
    Against, Evaluation, EvaluationWatch, ExpectedAt, Form, Judged, Rules, Spacing, opens,
};

/// A remark the model says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Remark {
    /// When it starts, song seconds.
    pub at: f64,
    pub form: Form,
}

/// A bar as it ended: when, the settled form after it, its stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ended {
    pub at: f64,
    pub bar: i64,
    /// The trend after it (a share).
    pub trend: f64,
    /// The band of the trend at it (the rule's reading).
    pub band: Option<Form>,
    pub settled: Option<Form>,
    pub stretch: u32,
    /// What was expected there (the trend and its spread), where the rule
    /// reads an expectation: the watch's own reading at the bar.
    pub expected: Option<ExpectedAt>,
}

/// The bars of `judged` (in the order judged) as `against` reads them
/// under `rule`, each closed at `bar_end` of it (its last beat's time).
pub fn bars(
    rule: &Evaluation,
    against: &Against,
    judged: &[Judged],
    bar_end: impl Fn(i64) -> f64,
) -> Vec<Ended> {
    let mut w = EvaluationWatch::against(rule, against.clone());
    let mut out = Vec::new();
    let mut last: Option<i64> = None;
    let mut keep = |w: &EvaluationWatch, p: Option<ddi_voice_director::EvaluationPoint>| {
        if let Some(p) = p {
            out.push(Ended {
                at: p.at,
                bar: p.bar,
                trend: p.trend,
                band: w.band(),
                settled: w.settled(),
                stretch: w.stretch(),
                expected: w.expected(),
            });
        }
    };
    for j in judged {
        if let Some(b) = last.filter(|&b| b < j.bar) {
            let p = w.close_before(j.bar, bar_end(b).min(j.at));
            keep(&w, p);
        }
        last = Some(last.map_or(j.bar, |b| b.max(j.bar)));
        let p = w.judged(j);
        keep(&w, p);
    }
    if let Some(b) = last {
        let p = w.close_before(i64::MAX, bar_end(b));
        keep(&w, p);
    }
    out
}

/// The remarks said over `bars` (as [`bars`] gives them) by the spacing
/// `spacing`, remarks open from `open`, each voiced `voiced` seconds, none
/// from `end` on, nor inside a stretch of `quiet` (from, to: in danger,
/// or from a spot's warning to its end).
pub fn remarks(
    bars: &[Ended],
    spacing: &Spacing,
    open: f64,
    voiced: f64,
    end: f64,
    quiet: &[(f64, f64)],
) -> Vec<Remark> {
    let mut out: Vec<Remark> = Vec::new();
    let mut rough_said: Option<u32> = None;
    for (k, b) in bars.iter().enumerate() {
        let until = bars.get(k + 1).map_or(end, |n| n.at).min(end);
        let Some(form) = b.settled else { continue };
        loop {
            if form == Form::Rough && rough_said == Some(b.stretch) {
                break;
            }
            let mut at = b.at.max(open);
            if let Some(last) = out.last() {
                let gap = if last.form == form {
                    spacing.between
                } else {
                    spacing.between_changed
                };
                at = at
                    .max(last.at + voiced + spacing.after_line)
                    .max(last.at + gap);
            }
            while let Some(&(_, to)) = quiet.iter().find(|&&(from, to)| from <= at && at < to) {
                at = to;
            }
            if at >= until {
                break;
            }
            out.push(Remark { at, form });
            if form == Form::Rough {
                rough_said = Some(b.stretch);
            }
        }
    }
    out
}

/// The stretches (from, to) a play's life was in danger, as the session's
/// moment has it (`danger`: the gauge's `danger`, above zero and under its
/// danger line, the fail not Off; the caller checks the fail): from its
/// life at the start, `start`, and its record `life` (`[song second,
/// life]` after each change, `ddi_engine::player::Results::life`), under
/// `line`, the last to `end`.
pub fn danger_spans(start: f32, life: &[[f32; 2]], line: f32, end: f64) -> Vec<(f64, f64)> {
    let in_danger = |l: f32| l > 0.0 && l < line;
    let mut out = Vec::new();
    let mut from = in_danger(start).then_some(f64::NEG_INFINITY);
    for &[t, l] in life {
        match (from, in_danger(l)) {
            (None, true) => from = Some(f64::from(t)),
            (Some(f), false) => {
                out.push((f, f64::from(t)));
                from = None;
            }
            _ => {}
        }
    }
    if let Some(f) = from {
        out.push((f, end));
    }
    out
}

/// When a play's remarks open, its judged notes at `notes` (song
/// seconds), as the game's spacing has it ([`opens`], the default rules).
pub fn open_at(notes: &[f64]) -> Option<f64> {
    let rules = Rules::default();
    opens(&rules.spacing.start, rules.comeback.break_after, notes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_voice_director::{Bands, ByPart, Expectation};

    /// A bar a second from 0, ten taps of 50 a bar, each bar's share.
    fn judged(shares: &[f64]) -> Vec<Judged> {
        let mut out = Vec::new();
        for (bar, s) in shares.iter().enumerate() {
            let total = (s * 500.0).round() as i64;
            for k in 0..10 {
                out.push(Judged {
                    at: bar as f64 + k as f64 / 10.0,
                    bar: bar as i64,
                    points: total / 10 + i64::from(k < total % 10),
                    most: 50,
                });
            }
        }
        out
    }

    fn spacing() -> Spacing {
        Rules::default().spacing
    }

    /// Bars closed at their ends give the plain evaluation's bars, each
    /// at its end.
    #[test]
    fn bars_end_at_their_ends() {
        let shares = [0.95; 12];
        let rule = Evaluation::default();
        let b = bars(&rule, &Against::default(), &judged(&shares), |b| {
            b as f64 + 1.0
        });
        assert_eq!(b.len(), 12);
        for (k, e) in b.iter().enumerate() {
            assert_eq!(e.bar, k as i64);
            assert!((e.at - (k as f64 + 1.0)).abs() < 1e-9, "{e:?}");
            assert_eq!(e.band, Some(Form::Strong));
        }
        assert_eq!(b[0].settled, None);
        assert_eq!(b[1].settled, Some(Form::Strong));
    }

    /// A steady play: the first remark once remarks open, the same form
    /// again every `between` seconds.
    #[test]
    fn the_same_form_is_said_every_between() {
        let rule = Evaluation::default();
        let b = bars(&rule, &Against::default(), &judged(&[0.93; 80]), |b| {
            b as f64 + 1.0
        });
        let r = remarks(&b, &spacing(), 15.0, 1.1, 80.0, &[]);
        let at: Vec<f64> = r.iter().map(|r| r.at).collect();
        assert_eq!(at, [15.0, 35.0, 55.0, 75.0]);
        assert!(r.iter().all(|r| r.form == Form::Strong));
    }

    /// A change is said `between_changed` after the last start; Rough
    /// once a stretch however long it lasts.
    #[test]
    fn a_change_comes_sooner_and_rough_once_a_stretch() {
        let rule = Evaluation::default();
        let mut shares = vec![0.93; 20];
        shares.extend([0.40; 50]);
        let b = bars(&rule, &Against::default(), &judged(&shares), |b| {
            b as f64 + 1.0
        });
        let r = remarks(&b, &spacing(), 15.0, 1.1, 70.0, &[]);
        let forms: Vec<(f64, Form)> = r.iter().map(|r| (r.at, r.form)).collect();
        // Strong at 15; the window under 60% from bar 25 or so: Rough
        // once, 10 s after the last start at the earliest.
        assert_eq!(forms[0], (15.0, Form::Strong));
        assert_eq!(
            forms.iter().filter(|f| f.1 == Form::Rough).count(),
            1,
            "{forms:?}"
        );
        let rough = forms.iter().find(|f| f.1 == Form::Rough).unwrap();
        assert!(rough.0 >= 25.0 && rough.0 < 30.0, "{forms:?}");
    }

    /// Under the hybrid a steady good play on a part as hard as expected
    /// keeps its praise; by part it is Even.
    #[test]
    fn the_rules_differ_as_they_read() {
        let rule = Evaluation::default();
        let shares = [0.93; 60];
        let expectation = Expectation::flat(0.93);
        let by_part = Against::expecting(
            &Bands::default(),
            &ByPart::default(),
            Some(expectation.clone()),
        );
        let hybrid = Against::hybrid(&Bands::default(), &ByPart::default(), Some(expectation));
        let said = |a: &Against| {
            let b = bars(&rule, a, &judged(&shares), |b| b as f64 + 1.0);
            remarks(&b, &spacing(), 15.0, 1.1, 60.0, &[])
                .iter()
                .map(|r| r.form)
                .collect::<Vec<_>>()
        };
        assert_eq!(said(&by_part), [Form::Even; 3]);
        assert_eq!(said(&hybrid), [Form::Strong; 3]);
        // A bar whose window is unsettled says nothing until it settles.
        let mut shares = vec![0.93; 20];
        shares.extend([0.30, 0.93, 0.93]);
        let b = bars(&rule, &Against::default(), &judged(&shares), |b| {
            b as f64 + 1.0
        });
        assert!(b.iter().any(|e| e.settled.is_none() && e.bar > 2));
    }

    /// No remark in danger or from a spot's warning to its end, as the
    /// session asks none there (review 8): a remark due inside such a
    /// stretch is said at its end at the earliest.
    #[test]
    fn no_remark_where_the_session_asks_none() {
        let rule = Evaluation::default();
        let b = bars(&rule, &Against::default(), &judged(&[0.93; 80]), |b| {
            b as f64 + 1.0
        });
        let at = |quiet: &[(f64, f64)]| -> Vec<f64> {
            remarks(&b, &spacing(), 15.0, 1.1, 80.0, quiet)
                .iter()
                .map(|r| r.at)
                .collect()
        };
        assert_eq!(at(&[]), [15.0, 35.0, 55.0, 75.0]);
        // In danger from 30 to 40: the remark due at 35 waits to 40, the
        // next spaced from it.
        assert_eq!(at(&[(30.0, 40.0)]), [15.0, 40.0, 60.0]);
        // Quiet to the end: none after.
        assert_eq!(at(&[(10.0, 16.0), (50.0, 80.0)]), [16.0, 36.0]);
    }

    /// The danger stretches from a life record: above zero and under the
    /// line, from the start where the play began in danger, the last to
    /// the end.
    #[test]
    fn danger_is_above_zero_and_under_the_line() {
        let life = [
            [10.0, 0.3],
            [12.0, 0.1],
            [14.0, 0.25],
            [20.0, 0.15],
            [25.0, 0.0],
            [26.0, 0.18],
        ];
        assert_eq!(
            danger_spans(0.5, &life, 0.2, 90.0),
            [(12.0, 14.0), (20.0, 25.0), (26.0, 90.0)]
        );
        assert_eq!(
            danger_spans(0.1, &[[3.0, 0.5]], 0.2, 90.0),
            [(f64::NEG_INFINITY, 3.0)]
        );
        assert_eq!(danger_spans(0.5, &[], 0.2, 90.0), []);
    }

    /// The game's spacing opens remarks after 15 s of notes and 40 notes
    /// (or 20 s).
    #[test]
    fn remarks_open_as_the_game_s_spacing_says() {
        let notes: Vec<f64> = (0..200).map(|k| 2.0 + k as f64 * 0.25).collect();
        assert_eq!(open_at(&notes), Some(17.0));
        assert_eq!(open_at(&[]), None);
    }
}
