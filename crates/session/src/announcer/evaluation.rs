//! The hidden evaluation in the game (plan `announcer-revamp`, section
//! 2.6, C5; step 4, round S4b): under DDI, in a play of one's own, the
//! remarks come from how the recent steps went, not from the life (O14,
//! at once and with no player setting). Never in a battle stage (O15);
//! danger and the battery's comment stay the life's; every other ruleset
//! as before.
//!
//! The maintainer's answers of 2026-12-18 to section 2.14's items 28 to
//! 31, "for now": Rough says nothing (no bundled announcer had its line;
//! since round S9, decided 2026-12-18, said once a rough stretch,
//! [`Evaluating::stretch`] its moment's subject, and our own announcer
//! has it);
//! Strong from DDI's S (`ddi_voice_director::Bands`); a remark is said
//! only where the last ended bar's band agrees with the form, else it
//! waits ([`Evaluating::unsettled`], the director's
//! `Hold::Unsettled`); the switch made.
//!
//! Fed each frame's judgments ([`Evaluating::judged`]): DDI's points and
//! the most each could give, in the bar (four beats) it was judged in. No
//! allocation once made: the core's watch keeps its bars in a ring made
//! with room for them.

use ddi_engine::judge::{JudgeEvent, JudgeEventKind, JudgedNote};
use ddi_engine::player::Player;
use ddi_library::announcer::{Line, Remark};
pub use ddi_ui::state::expected::level::{Level, NoLevel};
pub use ddi_ui::state::settings::AnnouncerRemarks;
use ddi_voice_director::{
    Against, Bands, ByPart, Evaluation, EvaluationWatch, Expectation, Form, Judged, PartExpected,
};

/// The evaluation of a play as it goes, and what the director was last
/// told of it.
#[derive(Clone, Debug)]
pub struct Evaluating {
    watch: EvaluationWatch,
    /// The director was told its remarks wait (the marker
    /// `remarks_wait` last raised with a time).
    pub(crate) told_unsettled: bool,
}

impl Evaluating {
    /// Read against `against` (round E5b: the experimental remarks; its
    /// default is the core's evaluation, `evaluation-bands-v0`: today's
    /// fixed bands).
    pub fn against(against: Against) -> Evaluating {
        Evaluating {
            watch: EvaluationWatch::against(&Evaluation::default(), against),
            told_unsettled: false,
        }
    }

    /// A frame's `events` of `player`'s play, judged to song second `t`:
    /// each one's points, and the bars before `t`'s ended.
    pub fn judged(&mut self, player: &Player, events: &[JudgeEvent], t: f64) {
        for j in events.iter().filter_map(|ev| judged_of(player, ev)) {
            self.watch.judged(&j);
        }
        self.watch.close_before(bar_at(player, t), t);
    }

    /// The remark due: the form's, where the last ended bar agrees with
    /// it; none where they differ (it waits) or there is no form yet.
    pub fn remark(&self) -> Option<Line> {
        self.watch.settled().map(remark_line)
    }

    /// The form is there and the last ended bar does not agree with it:
    /// the evaluation's remarks wait.
    pub fn unsettled(&self) -> bool {
        self.watch.unsettled()
    }

    /// The number of the stretch its settled form is in (round S9,
    /// [`ddi_voice_director::Stretches`]): a rough remark's subject, said
    /// once a stretch.
    pub fn stretch(&self) -> u32 {
        self.watch.stretch()
    }

    /// The watch, for a test's look.
    pub fn watch(&self) -> &EvaluationWatch {
        &self.watch
    }
}

/// A form's remark line.
pub fn remark_line(form: Form) -> Line {
    Line::Remark(match form {
        Form::Rough => Remark::Rough,
        Form::Even => Remark::Even,
        Form::Strong => Remark::Strong,
        Form::OnFire => Remark::OnFire,
    })
}

/// A judgment's DDI points and the most it could have given: the points
/// as DDI's score gives them (`ddi_engine::rules::ddi::points_of`), a
/// hold's by its units earned; the most a tap-like note's tier of 50, a
/// hold's all its units of 50 (a hold whose head was missed is never
/// held: its units are given nothing with the miss), a Boo's and a
/// mine's nothing.
pub fn points_of(player: &Player, ev: &JudgeEvent) -> (i64, i64) {
    use ddi_engine::rules::ScoreCtx;
    use ddi_engine::rules::ddi::{MOST_TAP_POINTS, UNIT_POINTS, hold_units, units_earned};
    let note = ev.note_index.and_then(|i| player.judge().note(i));
    let units = |n: &JudgedNote| hold_units(n.end_seconds - n.seconds);
    let points = |units: u32| {
        let ctx = ScoreCtx {
            units,
            ..ScoreCtx::default()
        };
        ddi_engine::rules::ddi::points_of(&ev.kind, &ctx)
    };
    match ev.kind {
        JudgeEventKind::Tap(j, _) => {
            let unheld = match note {
                Some(n) if j.is_miss() && n.note.kind.is_long() => {
                    UNIT_POINTS * i64::from(units(n))
                }
                _ => 0,
            };
            (points(0), MOST_TAP_POINTS + unheld)
        }
        JudgeEventKind::Held | JudgeEventKind::LetGo => {
            let Some(n) = note else {
                return (0, 0);
            };
            let all = units(n);
            let earned = match ev.kind {
                JudgeEventKind::LetGo => units_earned(n.seconds, n.end_seconds, Some(ev.song_time)),
                _ => all,
            };
            (points(earned), UNIT_POINTS * i64::from(all))
        }
        JudgeEventKind::Boo
        | JudgeEventKind::HitMine
        | JudgeEventKind::HitShock
        | JudgeEventKind::AvoidShock
        | JudgeEventKind::Checkpoint { .. } => (points(0), 0),
    }
}

/// `player`'s judgment `ev` as the evaluation takes it: its points and
/// the most it could have given ([`points_of`]) in the bar it was judged
/// in ([`bar_at`]); none where it gives nothing and could give nothing.
pub fn judged_of(player: &Player, ev: &JudgeEvent) -> Option<Judged> {
    let (points, most) = points_of(player, ev);
    if points == 0 && most == 0 {
        return None;
    }
    Some(Judged {
        at: ev.song_time,
        bar: bar_at(player, ev.song_time),
        points,
        most,
    })
}

/// The bar (four beats) song second `t` falls in.
pub fn bar_at(player: &Player, t: f64) -> i64 {
    (player.timing().beat_at(t) / 4.0).floor() as i64
}

/// How much wider the bands by part are around an expectation made of the
/// player's level (a chart's first two plays) than around their usual on
/// the chart (round MC, PROPOSED): by the ratio of how far the two miss a
/// play. In round C2's history (one person's, 847 plays) the level missed
/// a chart's first play by 4.7 points of accuracy on average and the usual
/// a play that had one by 3.3; a remark should mean as much of either.
pub const LEVEL_WIDER: f64 = 1.4;

/// `rule` and `expectation` with every edge of its bands
/// ([`ByPart::edges`]) `by` times as far from what is expected: its floors
/// and the trend's spread alike. The guard rails, which are of the trend
/// itself, stay.
fn wider(rule: &ByPart, expectation: &Expectation, by: f64) -> (ByPart, Expectation) {
    let rule = ByPart {
        under: rule.under * by,
        over: rule.over * by,
        far_over: rule.far_over * by,
        ..rule.clone()
    };
    let mut expectation = expectation.clone();
    for p in &mut expectation.parts {
        p.spread *= by;
    }
    (rule, expectation)
}

/// Why a play's remarks read today's bands where another rule was chosen
/// (round E5b; each said in the log, `ddi::announcer`).
#[derive(Clone, Debug, PartialEq)]
pub enum Fallback {
    /// Not a Freeplay play of a person's own: a replay, autoplay, a room's
    /// stage or CPU practice, the solo CPU, calibration, the chart
    /// editor's playtest, the studio's scenes.
    NotFreeplay,
    /// Not under DDI (no evaluation runs).
    NotDdi,
    /// The announcer says no remarks (its lines None).
    Silent,
    /// Played at another rate, turned, or with notes removed: the
    /// estimator reads the chart at 1x as written.
    Options,
    /// No usual: fewer than two finished plays of the kind (the history
    /// not read counts none); and no level to read in its place (round
    /// MC): why.
    NoUsual { finished: usize, level: NoLevel },
    /// The expectation was not made when the play began.
    NotReady,
    /// Its making failed: why, by its kind (the shells' fixed English
    /// words: the worker lost, the thread panicked; no path, no title),
    /// as logged where it failed.
    Failed(String),
    /// The estimator does not read the chart: why.
    Outside(String),
}

impl From<ddi_ui::state::expected::Missing> for Fallback {
    /// Why no expectation was made, as the play falls back on it.
    fn from(why: ddi_ui::state::expected::Missing) -> Fallback {
        use ddi_ui::state::expected::Missing;
        match why {
            Missing::Outside(why) => Fallback::Outside(why),
            Missing::Failed(why) => Fallback::Failed(why),
        }
    }
}

impl Fallback {
    /// Its name in the log and the debug state.
    pub fn name(&self) -> &'static str {
        match self {
            Fallback::NotFreeplay => "not freeplay",
            Fallback::NotDdi => "not ddi",
            Fallback::Silent => "no remarks said",
            Fallback::Options => "rate or notes changed",
            Fallback::NoUsual { .. } => "no usual",
            Fallback::NotReady => "no expectation yet",
            Fallback::Failed(_) => "expectation failed",
            Fallback::Outside(_) => "outside the domain",
        }
    }
}

/// What a play's remarks may be read against, handed by the shell as the
/// play begins (round E5b, `SessionConfig::remarks`): the player's choice
/// and, for a play with an outlook under a choice other than today's,
/// the chart's expectation at the player's usual (on its first two plays
/// at their level on other charts) or why there is none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remarks {
    /// The experimental settings' `announcer.remarks`.
    pub chosen: AnnouncerRemarks,
    /// What the shell found for this play (none: it did not look, today's
    /// being chosen or the play having no outlook).
    pub expectation: Option<Result<Expectation, Fallback>>,
    /// The player's level the expectation was read at, where they have no
    /// usual on the chart yet (round MC): its height
    /// ([`Expectation::usual`]) is then what that level is expected to
    /// play the chart at. None: their usual.
    pub level: Option<Level>,
}

/// The rule a play's remarks are read against, decided once as it begins
/// ([`Remarks::decide`]); by default today's bands, chosen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Decided {
    pub against: Against,
    pub chosen: AnnouncerRemarks,
    /// Why today's bands where another rule was chosen; none where the
    /// rule in force is the one chosen.
    pub fallback: Option<Fallback>,
    /// The player's level, where a rule by part reads an expectation made
    /// of it and not of their usual (its bands [`LEVEL_WIDER`]).
    pub level: Option<Level>,
}

impl Decided {
    /// The rule in force's name (`evaluation-bands-v0`,
    /// `evaluation-hybrid-v0`, `evaluation-by-part-v0`).
    pub fn rule(&self) -> &'static str {
        self.against.name()
    }

    /// The expectation's readout (`lane-parts-v0`), where a rule by part
    /// is in force: only an expectation made by it is ever read by part.
    pub fn model(&self) -> Option<&'static str> {
        (!matches!(self.against, Against::Fixed(_)))
            .then_some(ddi_ui::state::expected::EXPECTED_PARTS)
    }

    /// The usual read against, where a rule by part is in force and reads
    /// one (none where it reads the player's level, [`Decided::level`]).
    pub fn usual(&self) -> Option<f64> {
        self.height().filter(|_| self.level.is_none())
    }

    /// What is expected of the whole song, where a rule by part is in
    /// force: the usual, or what the player's level is expected to play.
    fn height(&self) -> Option<f64> {
        match &self.against {
            Against::Fixed(_) => None,
            Against::ByPart { expectation, .. } | Against::Hybrid { expectation, .. } => {
                Some(expectation.usual)
            }
        }
    }

    /// What a kept play keeps of it (round E5b): none where today's is
    /// chosen, so that such a play is kept exactly as before.
    pub fn kept(&self) -> Option<ddi_ui::state::history::KeptRemarks> {
        (!self.chosen.is_fixed()).then(|| ddi_ui::state::history::KeptRemarks {
            rule: self.rule().to_string(),
            chosen: self.chosen.name().to_string(),
            fallback: self.fallback.as_ref().map(|f| f.name().to_string()),
            usual: self.usual(),
            model: self.model().map(str::to_string),
            level: self.level.zip(self.height()).map(|(l, expected)| {
                ddi_ui::state::history::KeptLevel {
                    at: l.at,
                    charts: l.charts as u32,
                    expected,
                    wider: LEVEL_WIDER,
                }
            }),
        })
    }
}

impl Remarks {
    /// The parts of the expectation the shell found, whether or not it is
    /// read (none found: 0), for the log ([`log_decided`]).
    pub fn parts_found(&self) -> usize {
        match &self.expectation {
            Some(Ok(e)) => e.parts.len(),
            _ => 0,
        }
    }

    /// The rule for a play that is `freeplay` (a person's own, with an
    /// outlook), under DDI where `ddi`, its remarks said where `said`
    /// (the lines not None), at 1x with the chart as written where
    /// `as_written`.
    pub fn decide(&self, freeplay: bool, ddi: bool, said: bool, as_written: bool) -> Decided {
        let fixed = |fallback: Option<Fallback>| Decided {
            chosen: self.chosen,
            fallback,
            ..Decided::default()
        };
        if self.chosen.is_fixed() {
            return fixed(None);
        }
        let why = if !freeplay {
            Fallback::NotFreeplay
        } else if !ddi {
            Fallback::NotDdi
        } else if !said {
            Fallback::Silent
        } else if !as_written {
            Fallback::Options
        } else {
            match &self.expectation {
                None => Fallback::NotReady,
                Some(Err(why)) => why.clone(),
                Some(Ok(expectation)) => {
                    let bands = Bands::default();
                    let rule = ByPart::default();
                    let (rule, e) = match self.level {
                        Some(_) => wider(&rule, expectation, LEVEL_WIDER),
                        None => (rule, expectation.clone()),
                    };
                    let e = Some(e);
                    return Decided {
                        against: match self.chosen {
                            AnnouncerRemarks::ByPart => Against::expecting(&bands, &rule, e),
                            _ => Against::hybrid(&bands, &rule, e),
                        },
                        chosen: self.chosen,
                        fallback: None,
                        level: self.level,
                    };
                }
            }
        };
        fixed(Some(why))
    }

    /// What `settings` choose for a play of `song`'s chart `chart` that
    /// has an outlook, `history` `loaded` or not (both shells, as the play
    /// begins, beside [`super::Outlook::before`]): under a choice other
    /// than today's, the player's usual on the chart
    /// ([`ddi_ui::state::history::model::usual_before`]) and the chart's
    /// expectation made before the play ([`ddi_ui::state::expected`]),
    /// read at that usual; on the chart's first two plays, which have no
    /// usual, read at what the player's level is expected to play it at
    /// ([`ddi_ui::state::expected::level`], round MC); else why there is
    /// none (a chart the estimator never reads,
    /// [`ddi_ui::state::expected::known_of`]: outside its domain). Never
    /// makes anything.
    pub fn before(
        history: &ddi_ui::state::history::History,
        loaded: bool,
        song: &ddi_chart::Song,
        chart: usize,
        settings: &ddi_ui::state::settings::Settings,
    ) -> Remarks {
        use ddi_ui::state::expected::{self, Known, level};
        use ddi_ui::state::history::{History, model};
        let chosen = settings.announcer_remarks;
        let mut out = Remarks {
            chosen,
            ..Remarks::default()
        };
        if chosen.is_fixed() {
            return out;
        }
        let options = settings.play_options(None);
        let turn = options.transform.turn;
        if options.clock.rate != 1.0 || options.transform != Default::default() {
            out.expectation = Some(Err(Fallback::Options));
            return out;
        }
        let key = History::key_of_play(song, chart, settings);
        let usual = key
            .as_ref()
            .filter(|_| loaded)
            .map(|key| model::usual_before(history, key, options.clock.rate, turn))
            .unwrap_or_default();
        if usual.usual.is_none() {
            // The chart's first or second play: at the player's level.
            let level = key.as_ref().map_or(Err(NoLevel::Rules), |key| {
                level::read(history, loaded, &key.ruleset)
            });
            match level {
                Ok(level) => out.level = Some(level),
                Err(level) => {
                    out.expectation = Some(Err(Fallback::NoUsual {
                        finished: usual.finished,
                        level,
                    }));
                    return out;
                }
            }
        }
        // A chart the estimator never reads is never asked for (the
        // shells ask only where it may): outside its domain, in its own
        // words, never "not ready" (review 8), as the store answers.
        out.expectation = Some(match expected::known_of(song, chart) {
            None | Some(Known::Pending) => Err(Fallback::NotReady),
            Some(Known::Missing(why)) => Err(why.into()),
            Some(Known::Ready(levels)) => usual
                .usual
                .or_else(|| level::expected(&levels, out.level?))
                .and_then(|height| expectation_at(&levels, height))
                .ok_or_else(|| Fallback::Outside("no level has a most".into())),
        });
        out
    }
}

/// What is expected at each bar of a player whose usual on the chart is
/// `usual` (a share), from the estimator's ten levels by part: read
/// between two levels ([`ddi_ui::state::expected::parts_at_usual`], the
/// director study's arithmetic), the spread made a share. None where no
/// level has a most.
pub fn expectation_at(levels: &ddi_ui::state::expected::Levels, usual: f64) -> Option<Expectation> {
    let parts = ddi_ui::state::expected::parts_at_usual(levels, usual)?
        .into_iter()
        .map(|p| PartExpected {
            points: p.points,
            most: p.most,
            spread: p.trend_sd / 100.0,
        })
        .collect();
    Some(Expectation { usual, parts })
}

/// The rule decided for a play, in the log (round E5b): the rule in
/// force and why (chosen, or which fallback, a failure by its kind), the
/// usual and the readout's name where by part, and the `parts` of the
/// expectation the shell found ([`Remarks::parts_found`]). Numbers and
/// names alone: no song, no path, nothing of the person but the usual.
pub fn log_decided(decided: &Decided, parts: usize) {
    let finished = match &decided.fallback {
        Some(Fallback::NoUsual { finished, .. }) => Some(*finished),
        _ => None,
    };
    let outside = match &decided.fallback {
        Some(Fallback::Outside(why)) => crate::said::other(why).to_string(),
        _ => "none".into(),
    };
    // A failure's kind, as the shell logged it where it failed (review 8).
    let failed = match &decided.fallback {
        Some(Fallback::Failed(why)) => why.as_str(),
        _ => "none",
    };
    ddi_log::debug!(
        target: "ddi::announcer",
        rule = decided.rule(),
        chosen = decided.chosen.name(),
        fallback = decided.fallback.as_ref().map_or("none", Fallback::name),
        finished = ?finished,
        outside = %outside,
        failed = %failed,
        usual = ?decided.usual(),
        model = decided.model().unwrap_or("none"),
        parts,
        "the remarks are read against a rule"
    );
    // On a chart's first two plays, the level in the usual's place (round
    // MC), or why none: a record of its own, so that every other play's
    // stays as it was.
    if let Some(l) = decided.level {
        ddi_log::debug!(
            target: "ddi::announcer",
            level = l.at,
            charts = l.charts,
            expected = ?decided.height(),
            wider = LEVEL_WIDER,
            "no usual yet: the remarks expect what the player's level does"
        );
    } else if let Some(Fallback::NoUsual { level, .. }) = &decided.fallback {
        let charts = match level {
            NoLevel::Few { charts } => Some(*charts),
            NoLevel::Rules | NoLevel::NotReady => None,
        };
        ddi_log::debug!(
            target: "ddi::announcer",
            why = level.name(),
            charts = ?charts,
            "no usual yet, and no level of the player's"
        );
    }
}

/// A remark of `line` raised under a rule by part, in the log (round
/// E5b): the trend it settled on, what was expected over its window and
/// the spread there (where the expectation is the player's level's, as
/// widened, [`LEVEL_WIDER`]). Nothing under today's bands, whose log is as
/// before.
pub fn log_remark(e: &Evaluating, line: Line, t: f64) {
    let w = e.watch();
    if matches!(w.read_against(), Against::Fixed(_)) {
        return;
    }
    let at = w.expected();
    ddi_log::debug!(
        target: "ddi::announcer",
        at = t,
        line = %crate::said::line(&line.folder()),
        rule = w.read_against().name(),
        trend = ?w.trend(),
        expected = ?at.map(|a| a.expected),
        spread = ?at.map(|a| a.spread),
        "a remark read against the usual"
    );
}
