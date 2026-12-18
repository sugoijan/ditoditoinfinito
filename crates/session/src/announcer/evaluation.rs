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
use ddi_voice_director::{Evaluation, EvaluationWatch, Form, Judged};

/// The evaluation of a play as it goes, and what the director was last
/// told of it.
#[derive(Clone, Debug)]
pub struct Evaluating {
    watch: EvaluationWatch,
    /// The director was told its remarks wait (the marker
    /// `remarks_wait` last raised with a time).
    pub(crate) told_unsettled: bool,
}

impl Default for Evaluating {
    fn default() -> Evaluating {
        Evaluating::new()
    }
}

impl Evaluating {
    /// Under the core's evaluation (`evaluation-bands-v0`).
    pub fn new() -> Evaluating {
        Evaluating {
            watch: EvaluationWatch::new(&Evaluation::default()),
            told_unsettled: false,
        }
    }

    /// A frame's `events` of `player`'s play, judged to song second `t`:
    /// each one's points, and the bars before `t`'s ended.
    pub fn judged(&mut self, player: &Player, events: &[JudgeEvent], t: f64) {
        for ev in events {
            let (points, most) = points_of(player, ev);
            if points == 0 && most == 0 {
                continue;
            }
            self.watch.judged(&Judged {
                at: ev.song_time,
                bar: bar_at(player, ev.song_time),
                points,
                most,
            });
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

/// The bar (four beats) song second `t` falls in.
pub fn bar_at(player: &Player, t: f64) -> i64 {
    (player.timing().beat_at(t) / 4.0).floor() as i64
}
