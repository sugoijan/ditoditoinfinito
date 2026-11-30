//! The play HUD's score as it counts toward its value (round AN,
//! `docs/plans/play-hud.md`, "The score counts"): drawing only. The frame's
//! score is the play's; what this shows runs toward it on the theme's
//! timing ([`crate::RenderOptions::score_count`], `ddi_actor::count`),
//! never past it, exactly it once it rests and at the play's end.

use ddi_actor::count::{CountTiming, Counter};
use ddi_engine::frame::Frame;
use ddi_engine::rules::{ScoreView, written_hundredths};
use ddi_engine::rules::ddi::{hundredths_text, shown_hundredths};

/// How the score's number is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Form {
    /// A whole number (DDI's score, money).
    Whole,
    /// Hundredths of a percent ("96.50%": DDI's percent).
    Hundredths,
    /// Another ruleset's percent, kept as a fraction: counted in the
    /// hundredths it is written with at rest
    /// (`ddi_engine::rules::written_hundredths`).
    Fraction,
}

/// The score's text exactly as the play has it: DDI's score or percent
/// (the player's Score display), money, else the percent; empty where the
/// ruleset shows none.
pub(crate) fn exact_text(score: &ScoreView, ddi_percent: bool) -> String {
    match (score.ddi, score.money, score.percent) {
        // DDI: its score, counting up from 0, or its percent, floored.
        (Some(d), _, _) if ddi_percent => format!("{}%", d.percent_text()),
        (Some(d), _, _) => format!("{}", d.score),
        (None, Some(money), _) => format!("{money}"),
        (None, None, Some(p)) => format!("{:.2}%", p * 100.0),
        _ => String::new(),
    }
}

/// The number [`exact_text`] writes, in its form's units.
fn number(score: &ScoreView, ddi_percent: bool) -> Option<(f64, Form)> {
    Some(match (score.ddi, score.money, score.percent) {
        (Some(d), _, _) if ddi_percent => (shown_hundredths(d.percent) as f64, Form::Hundredths),
        (Some(d), _, _) => (d.score as f64, Form::Whole),
        (None, Some(money), _) => (money as f64, Form::Whole),
        // As written at rest ("{:.2}%"), so that a count starts and ends
        // on the text shown then.
        (None, None, Some(p)) => (written_hundredths(p) as f64, Form::Fraction),
        _ => return None,
    })
}

/// A number between two values the score has had, written in its form.
fn text(units: f64, form: Form) -> String {
    match form {
        Form::Whole => format!("{}", units as i64),
        Form::Hundredths | Form::Fraction => format!("{}%", hundredths_text(units as i64)),
    }
}

/// The score shown: its counter, its form, and the song second last seen
/// (a seek back, a restart, starts it again at the score then).
#[derive(Debug)]
pub(crate) struct ScoreCount {
    counter: Counter,
    form: Form,
    song: f64,
}

impl ScoreCount {
    /// The text the HUD shows of `frame`'s score at host second `now`:
    /// `None` where it shows the play's own ([`exact_text`]: at rest,
    /// under reduced motion, with no timing, at the play's end), else the
    /// number counted to now. `kept` is the count, begun at the score
    /// where there is none (a new play starts at its score, never
    /// counting from the last one's).
    pub(crate) fn shown(
        kept: &mut Option<ScoreCount>,
        frame: &Frame,
        ddi_percent: bool,
        timing: Option<CountTiming>,
        reduced: bool,
        now: f64,
    ) -> Option<String> {
        let (Some(timing), Some((value, form))) = (timing, number(&frame.score, ddi_percent))
        else {
            *kept = None;
            return None;
        };
        if reduced {
            *kept = None;
            return None;
        }
        let fresh = |kept: &Option<ScoreCount>| match kept {
            Some(k) => k.form != form || frame.song_time < k.song - 0.001,
            None => true,
        };
        if fresh(kept) {
            *kept = Some(ScoreCount {
                counter: Counter::new(value, now),
                form,
                song: frame.song_time,
            });
        }
        let k = kept.as_mut()?;
        k.song = frame.song_time;
        k.counter.set(now, value, &timing);
        // Exact at the play's end.
        if frame.finished || frame.failed {
            k.counter.skip();
        }
        if k.counter.rests(now) {
            return None;
        }
        Some(text(k.counter.whole(now), form))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_engine::rules::ddi::DdiScoreView;

    const TIMING: CountTiming = CountTiming {
        catch_up: 0.2,
        large: 0.1,
        large_share: 0.25,
    };

    fn frame(score: i64, song: f64) -> Frame {
        let mut f = crate::scene::tests::frame(Vec::new(), Default::default());
        f.song_time = song;
        let mut d = DdiScoreView::of(0, 1000, 0);
        d.score = score;
        d.percent = score / 1000;
        f.score.ddi = Some(d);
        f
    }

    /// It counts toward the frame's score, never past it, and shows the
    /// play's own text at rest; a new play starts at its score.
    #[test]
    fn the_score_counts_to_the_play_s() {
        let mut kept = None;
        let shown = |k: &mut Option<ScoreCount>, f: &Frame, now| {
            ScoreCount::shown(k, f, false, Some(TIMING), false, now)
        };
        assert_eq!(shown(&mut kept, &frame(100_000, 10.0), 10.0), None);
        // Seen at 10.1, counted for 0.2 s.
        let f = frame(107_060, 10.1);
        assert_eq!(shown(&mut kept, &f, 10.1).as_deref(), Some("100000"));
        let mid: i64 = shown(&mut kept, &f, 10.15).unwrap().parse().unwrap();
        assert!((100_001..107_060).contains(&mid), "{mid}");
        assert_eq!(
            shown(&mut kept, &f, 10.3001),
            None,
            "at rest: the play's own"
        );
        // The play's end: exact at once.
        let mut end = frame(114_120, 10.4);
        end.finished = true;
        assert_eq!(shown(&mut kept, &end, 10.4), None);
        // A restart: from its own score, nothing counted from the last.
        assert_eq!(shown(&mut kept, &frame(0, 0.0), 10.5), None);
        // Reduced motion, or no timing: the play's own always.
        let f = frame(7_060, 0.1);
        assert_eq!(
            ScoreCount::shown(&mut kept, &f, false, Some(TIMING), true, 10.55),
            None
        );
        assert_eq!(
            ScoreCount::shown(&mut kept, &f, false, None, false, 10.55),
            None
        );
    }

    /// Another ruleset's percent counts on the hundredths the play writes
    /// at rest ("{:.2}%", rounded), never on the cut fraction: at rest
    /// on 96.77 % (0.967 66), the next count starts there, never a
    /// hundredth back at 96.76 (review 2).
    #[test]
    fn another_rulesets_percent_counts_from_the_text_shown_at_rest() {
        let at = |p: f64, song: f64| {
            let mut f = crate::scene::tests::frame(Vec::new(), Default::default());
            f.song_time = song;
            f.score.percent = Some(p);
            f
        };
        let mut kept = None;
        let shown = |k: &mut Option<ScoreCount>, f: &Frame, now| {
            ScoreCount::shown(k, f, false, Some(TIMING), false, now)
        };
        let rest = at(0.967_66, 1.0);
        assert_eq!(shown(&mut kept, &rest, 1.0), None);
        assert_eq!(exact_text(&rest.score, false), "96.77%");
        let next = at(0.971, 1.1);
        assert_eq!(shown(&mut kept, &next, 1.1).as_deref(), Some("96.77%"));
        let mid = shown(&mut kept, &next, 1.15).unwrap();
        let hundredths = |t: &str| -> i64 { t.trim_end_matches('%').replace('.', "").parse().unwrap() };
        assert!((9677..9710).contains(&hundredths(&mid)), "{mid}");
    }

    /// The percent counts in hundredths and is written as the play's.
    #[test]
    fn the_percent_counts_in_hundredths() {
        let mut kept = None;
        let at = |s: i64| frame(s, 1.0 + s as f64 / 1e9);
        ScoreCount::shown(&mut kept, &at(80_000), true, Some(TIMING), false, 0.0);
        let t = ScoreCount::shown(&mut kept, &at(90_000), true, Some(TIMING), false, 0.05).unwrap();
        assert!(t.ends_with('%') && t.contains('.'), "{t}");
        let n: f64 = t.trim_end_matches('%').parse().unwrap();
        assert!((0.80..0.90).contains(&n), "{t}");
        assert_eq!(exact_text(&at(90_000).score, true), "0.90%");
        assert_eq!(text(9_012.0, Form::Hundredths), "90.12%");
        assert_eq!(text(1_234_567.0, Form::Whole), "1234567");
    }
}
