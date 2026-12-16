//! The announcer's moments (plan `announcer-revamp`, section 2.2, round
//! S2a): what a play, a battle stage and the results know, turned into the
//! director's moments, each a kind of the core's rules
//! ([`ddi_voice_director::Rules`]: its class, its sense, its family and
//! the window it is worth saying in) with the line it asks for, the
//! latest time it may start where the moment knows one, and its subject.
//! Nothing here decides what is said: the director does
//! ([`super::Announcer`]).

use ddi_engine::rules::FullCombo;
use ddi_engine::rules::ddi::Lamp as DdiLamp;
use ddi_library::announcer::{Battle, Comment, Lamp, Line};
use ddi_voice_director::{Moment as Raised, Place};

/// A combo of at least this many broken says `gameplay combo stopped`
/// (decided, plan section 2.3; StepMania 5.1's `ComboStoppedAt` said it
/// above 50 and only when the combo fell below 50).
pub const COMBO_BROKEN_AT: u32 = 50;

/// The core's kind for a moment that asks for `line`.
pub fn kind(line: Line) -> &'static str {
    match line {
        Line::Ready => "ready",
        Line::HereWeGo => "here_we_go",
        Line::Restart => "restart",
        Line::CommentHot => "comment_hot",
        Line::CommentGood => "comment_good",
        Line::CommentDanger => "danger",
        Line::CommentOni => "oni",
        Line::Combo(_) | Line::ComboOverflow => "milestone",
        Line::ComboStopped => "combo_broken",
        Line::FullCombo | Line::FullComboW(_) => "full_combo",
        Line::Lamp(_) => "end_lamp",
        Line::LastLife => "last_life",
        Line::LifeLost => "life_lost",
        Line::Comeback => "comeback",
        Line::Cleared => "cleared",
        Line::Failed => "failed",
        Line::Quit => "quit",
        Line::FirstClear => "first_clear",
        Line::NewRecord => "new_record",
        Line::EvaluationFullCombo(_) => "full_combo_result",
        Line::Grade(_) | Line::Letter(_) => "grade",
        Line::NearNext => "near_next",
        Line::Cheer => "cheer",
        Line::SelectMusicIntro => "intro",
        Line::SelectMusic(c) => match c {
            Comment::New => "comment_new",
            Comment::Repeat => "comment_repeat",
            Comment::Hard => "comment_hard",
            Comment::General => "comment_general",
        },
        Line::Battle(e) => battle_kind(e),
    }
}

/// The core's kind for a battle's event.
pub fn battle_kind(e: Battle) -> &'static str {
    match e {
        Battle::MatchBegin => "match_begin",
        Battle::StageBegin => "stage_begin",
        Battle::FinalStage => "final_stage",
        Battle::LifeCritical => "life_critical",
        Battle::AttackIncoming => "attack_incoming",
        Battle::AttackLaunched => "attack_launched",
        Battle::StepUp => "step_up",
        Battle::StepDown => "step_down",
        Battle::Survivors(_) => "survivors",
        Battle::Eliminated => "eliminated",
        Battle::StageWon => "stage_won",
        Battle::StageNotWon => "stage_not_won",
        Battle::StageDrawn => "stage_drawn",
        Battle::SongFinished => "song_finished",
        Battle::MatchWon => "match_won",
        Battle::MatchNotWon => "match_not_won",
        Battle::MatchDrawn => "match_drawn",
        Battle::LastOneStanding => "last_one_standing",
        Battle::StageFirst => "stage_first",
        Battle::StageFirstShared => "stage_first_shared",
        Battle::StageSecond => "stage_second",
        Battle::StageThird => "stage_third",
        Battle::StagePlaced => "stage_placed",
        Battle::StandingsLead => "standings_lead",
        Battle::StandingsUp => "standings_up",
        Battle::StandingsDown => "standings_down",
        Battle::MatchFirst => "match_first",
        Battle::MatchFirstShared => "match_first_shared",
        Battle::MatchSecond => "match_second",
        Battle::MatchThird => "match_third",
        Battle::MatchPlaced => "match_placed",
    }
}

/// A moment at `at` (the voice's clock: when its line could start)
/// asking for `line`.
pub fn of(line: Line, at: f64) -> Raised {
    Raised {
        at,
        kind: kind(line).to_string(),
        line: Some(line.folder()),
        subject: None,
        until: None,
        source: None,
        place: None,
    }
}

/// [`of`], with the latest time it may start (an attack's first shock
/// coming into view).
pub fn until(line: Line, at: f64, until: Option<f64>) -> Raised {
    Raised {
        until,
        ..of(line, at)
    }
}

/// [`of`], raised where the voice goes on to `place` (the results).
pub fn at_place(line: Line, at: f64, place: Place) -> Raised {
    Raised {
        place: Some(place),
        ..of(line, at)
    }
}

/// A battle line due at `due` (a step decided ahead of its boundary):
/// noted, the stage's play lines kept from speaking over it.
pub fn step_due(at: f64, due: f64) -> Raised {
    Raised {
        at,
        kind: "step_due".into(),
        line: None,
        subject: None,
        until: Some(due),
        source: None,
        place: None,
    }
}

/// Whether `kind` is one of the spacing's markers ([`marker`]).
pub fn is_marker(kind: &str) -> bool {
    matches!(kind, "expected" | "remarks_open" | "danger_open")
}

/// A marker of the spacing (round S2d) raised at `at`: `kind`
/// (`expected`, `remarks_open`, `danger_open`) with its time `until`
/// (none: no longer expected), the `line` expected and its `subject` (the
/// next milestone 0, the play's end 1).
pub fn marker(
    kind: &str,
    at: f64,
    until: Option<f64>,
    line: Option<Line>,
    subject: Option<u32>,
) -> Raised {
    Raised {
        at,
        kind: kind.into(),
        line: line.map(Line::folder),
        subject,
        until,
        source: None,
        place: None,
    }
}

/// A press that landed the results' grade at once (D3), or Settings
/// opened over them (D4), at `at`, where the voice goes on to `place`.
pub fn landing(kind: &str, at: f64, place: Place) -> Raised {
    Raised {
        at,
        kind: kind.into(),
        line: None,
        subject: None,
        until: None,
        source: None,
        place: Some(place),
    }
}

/// The line of the full combo kept as a play's last note is judged: its
/// kind's (which falls back to the plain one), none without one.
pub fn full_combo_line(full: FullCombo) -> Option<Line> {
    match full {
        FullCombo::MarvelousFC => Some(Line::FullComboW(1)),
        FullCombo::PerfectFC => Some(Line::FullComboW(2)),
        FullCombo::GreatFC => Some(Line::FullComboW(3)),
        FullCombo::FC => Some(Line::FullCombo),
        FullCombo::None => None,
    }
}

/// The lines of a play's end: failed; else the full combo's (where one
/// was kept), then cleared, the director saying cleared once the full
/// combo's voice ends (both outcomes: the second waits for the first).
pub fn end_lines(failed: bool, full: FullCombo) -> Vec<Line> {
    if failed {
        return vec![Line::Failed];
    }
    full_combo_line(full)
        .into_iter()
        .chain([Line::Cleared])
        .collect()
}

/// The line of DDI's lamp at a play's end (plan `announcer-revamp`,
/// section 2.21, decided 2026-12-15 and 2026-12-16): a lamp above a
/// plain clear its own `gameplay lamp …` line; none for a plain Clear,
/// Absolute Dito (whose end says cleared, its own line said as the grade
/// lands) or a fail.
pub fn lamp_line(lamp: DdiLamp) -> Option<Line> {
    let l = match lamp {
        DdiLamp::BreakFlag => Lamp::BreakFlag,
        DdiLamp::FullCombo => Lamp::FullCombo,
        DdiLamp::GreatFlag => Lamp::GreatFlag,
        DdiLamp::GloriousFullCombo => Lamp::GloriousFullCombo,
        DdiLamp::GloriousFlag => Lamp::GloriousFlag,
        DdiLamp::AmazingFullCombo => Lamp::AmazingFullCombo,
        DdiLamp::Failed | DdiLamp::Clear | DdiLamp::AbsoluteDito => return None,
    };
    Some(Line::Lamp(l))
}

/// The lines of a play's end, as the end moment comes: under DDI
/// (`lamp`, the play's own lamp, `Lamp::of` as the results have it) the
/// lamp's line alone (cleared its last fallback), cleared for a plain
/// Clear and Absolute Dito, failed for a fail; under the other rulesets
/// as today ([`end_lines`]).
pub fn end_lines_of(failed: bool, full: FullCombo, lamp: Option<DdiLamp>) -> Vec<Line> {
    match lamp {
        _ if failed => vec![Line::Failed],
        Some(DdiLamp::Failed) => vec![Line::Failed],
        Some(l) => vec![lamp_line(l).unwrap_or(Line::Cleared)],
        None => end_lines(failed, full),
    }
}

/// What the last frame of a play knew, for what the next one raises.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Play {
    pub combo: u32,
    /// The lives at the last frame, where the gauge counts them.
    pub lives: Option<u32>,
    /// The end is known (its lines raised, or kept for a stage's).
    pub ended: bool,
}

/// What one frame of a play raises: its lines, the first its own
/// (one a frame, as today: a life lost takes the frame from the combo).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    /// A battery gauge's life lost: the last left, or one of the others.
    pub life: Option<Line>,
    /// The combo reaching a count, or a combo broken.
    pub combo: Option<Line>,
    /// The end became known in this frame: failed, and the full combo
    /// kept.
    pub ended: Option<(bool, FullCombo)>,
}

impl Play {
    /// One frame: `combo` and `lives` now, `dancing` (from the first note
    /// until the end, the outro's held frames left out), `ended` and the
    /// end's `failed` and `full_combo`; `combo_due` the combo line due as
    /// the combo goes from one count to another; `lives_said`: a battery
    /// gauge's lives are said (not in a stage).
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        combo: u32,
        lives: Option<u32>,
        dancing: bool,
        ended: bool,
        failed: bool,
        full_combo: FullCombo,
        lives_said: bool,
        combo_due: impl Fn(u32, u32) -> Option<Line>,
    ) -> Frame {
        let mut out = Frame::default();
        if dancing {
            if lives_said
                && let (Some(old), Some(new)) = (self.lives, lives)
                && new < old
                && new > 0
            {
                out.life = Some(if new == 1 {
                    Line::LastLife
                } else {
                    Line::LifeLost
                });
            }
            let (old, new) = (self.combo, combo);
            if out.life.is_none() {
                out.combo = combo_due(old, new)
                    .or((old >= COMBO_BROKEN_AT && new < old).then_some(Line::ComboStopped));
            }
        }
        self.combo = combo;
        self.lives = lives;
        if ended && !self.ended {
            self.ended = true;
            out.ended = Some((failed, full_combo));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_a_kind_of_the_rules() {
        let rules = super::super::rules();
        let mut lines: Vec<Line> = vec![
            Line::Ready,
            Line::HereWeGo,
            Line::Restart,
            Line::CommentHot,
            Line::CommentGood,
            Line::CommentDanger,
            Line::CommentOni,
            Line::Combo(100),
            Line::ComboOverflow,
            Line::ComboStopped,
            Line::FullCombo,
            Line::FullComboW(1),
            Line::LastLife,
            Line::LifeLost,
            Line::Cleared,
            Line::Failed,
            Line::Quit,
            Line::FirstClear,
            Line::NewRecord,
            Line::EvaluationFullCombo(1),
            Line::Grade(ddi_library::announcer::Grade::Aa),
            Line::Cheer,
            Line::SelectMusicIntro,
        ];
        lines.extend(Comment::ALL.map(Line::SelectMusic));
        lines.extend(
            [
                Battle::MatchBegin,
                Battle::StageBegin,
                Battle::FinalStage,
                Battle::LifeCritical,
                Battle::AttackIncoming,
                Battle::AttackLaunched,
                Battle::StepUp,
                Battle::StepDown,
                Battle::Survivors(2),
                Battle::Eliminated,
                Battle::StageWon,
                Battle::StageNotWon,
                Battle::StageDrawn,
                Battle::SongFinished,
                Battle::MatchWon,
                Battle::MatchNotWon,
                Battle::MatchDrawn,
            ]
            .map(Line::Battle),
        );
        for line in Line::all() {
            assert!(rules.kind(kind(line)).is_some(), "{line:?}");
        }
        for line in lines {
            assert!(rules.kind(kind(line)).is_some(), "{line:?}");
        }
        assert!(rules.kind("step_due").is_some());
        for marker in ["expected", "remarks_open", "danger_open"] {
            assert!(rules.kind(marker).is_some(), "{marker}");
        }
        assert!(rules.kind("skip").is_some() && rules.kind("covered").is_some());
    }

    /// Under DDI the end says the lamp's line alone (decided 2026-12-16):
    /// cleared for a plain Clear and Absolute Dito, failed for a fail;
    /// every other ruleset today's full combo line then cleared.
    #[test]
    fn the_end_says_ddi_s_lamp_alone() {
        use DdiLamp as D;
        let fc = FullCombo::MarvelousFC;
        for (lamp, line) in [
            (D::Clear, Line::Cleared),
            (D::AbsoluteDito, Line::Cleared),
            (D::Failed, Line::Failed),
            (D::BreakFlag, Line::Lamp(Lamp::BreakFlag)),
            (D::FullCombo, Line::Lamp(Lamp::FullCombo)),
            (D::GreatFlag, Line::Lamp(Lamp::GreatFlag)),
            (D::GloriousFullCombo, Line::Lamp(Lamp::GloriousFullCombo)),
            (D::GloriousFlag, Line::Lamp(Lamp::GloriousFlag)),
            (D::AmazingFullCombo, Line::Lamp(Lamp::AmazingFullCombo)),
        ] {
            assert_eq!(end_lines_of(lamp == D::Failed, fc, Some(lamp)), [line]);
            if matches!(line, Line::Lamp(_)) {
                assert_eq!(kind(line), "end_lamp");
            }
        }
        assert_eq!(
            end_lines_of(false, fc, None),
            [Line::FullComboW(1), Line::Cleared]
        );
        assert_eq!(end_lines_of(true, fc, None), [Line::Failed]);
    }

    #[test]
    fn a_combo_of_at_least_50_broken_is_a_moment() {
        let none = |_: u32, _: u32| None;
        let mut p = Play {
            combo: 50,
            ..Play::default()
        };
        let f = p.frame(0, None, true, false, false, FullCombo::None, true, none);
        assert_eq!(f.combo, Some(Line::ComboStopped));
        let mut p = Play {
            combo: 49,
            ..Play::default()
        };
        let f = p.frame(0, None, true, false, false, FullCombo::None, true, none);
        assert_eq!(f.combo, None);
    }

    #[test]
    fn a_life_lost_takes_the_frame_from_the_combo() {
        let mut p = Play {
            combo: 80,
            lives: Some(3),
            ended: false,
        };
        let f = p.frame(
            0,
            Some(2),
            true,
            false,
            false,
            FullCombo::None,
            true,
            |_, _| None,
        );
        assert_eq!((f.life, f.combo), (Some(Line::LifeLost), None));
        let f = p.frame(
            0,
            Some(1),
            true,
            false,
            false,
            FullCombo::None,
            true,
            |_, _| None,
        );
        assert_eq!(f.life, Some(Line::LastLife));
    }
}
