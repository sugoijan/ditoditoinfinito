//! The director's kind of each line's moment (plan `announcer-revamp`,
//! section 2.2): the core's rules ([`ddi_voice_director::Rules`]) say each
//! kind's class and sense, which a pack's script may change (round S7a)
//! and the studio shows beside the line, warning where it differs (round
//! S7b, section 2.12). Moved from the session's moments in round S7b.

use super::{Battle, Comment, Line, Remark};
use ddi_voice_director::Rules;
/// A moment's class and sense, for those reading the library alone (the
/// studio's screen).
pub use ddi_voice_director::when::{self, Given, When};
pub use ddi_voice_director::{Class, LONG_URGENT, Level, Sense};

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
        Line::Remark(r) => match r {
            Remark::Rough => "remark_rough",
            Remark::Even => "remark_even",
            Remark::Strong => "remark_strong",
            Remark::OnFire => "remark_on_fire",
        },
        Line::Combo(_) | Line::ComboOverflow => "milestone",
        Line::ComboStopped => "combo_broken",
        Line::FullCombo | Line::FullComboW(_) => "full_combo",
        Line::Lamp(_) => "end_lamp",
        Line::LastLife => "last_life",
        Line::LifeLost => "life_lost",
        Line::Comeback => "comeback",
        Line::SpotClean => "spot_clean",
        Line::SpotCleanFirst => "spot_clean_first",
        Line::SpotAhead => "spot_ahead",
        Line::Retort => "retort",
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
            Comment::Chasing => "comment_chasing",
            Comment::Favorite => "comment_favorite",
            Comment::Stretch => "comment_stretch",
            Comment::Comfortable => "comment_comfortable",
        },
        Line::Battle(e) => battle_kind(e),
        // A battle stage's mark (plan section 2.23): the core's end line
        // of a stage, its line given by the moment.
        Line::Mark(_) => "end_mark",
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

/// The core's rules, as the game's director keeps them: Normal's.
pub fn rules() -> &'static Rules {
    rules_at(Level::Normal)
}

/// The rules of `level` ("Announcer lines", plan `announcer-revamp`,
/// section 2.24), one value a level, built once.
pub fn rules_at(level: Level) -> &'static Rules {
    static RULES: std::sync::LazyLock<[Rules; 4]> =
        std::sync::LazyLock::new(|| Level::ALL.map(Rules::at));
    // `Level::ALL` is in the levels' own order.
    &RULES[level as usize]
}

/// The class and sense of `line`'s moment, by the core's rules; none for
/// a line no kind of theirs names.
pub fn moment(line: Line) -> Option<(Class, Sense)> {
    rules().kind(kind(line)).map(|k| (k.class, k.sense))
}

/// Whether `line`'s moment is praise for something done, which the
/// retort never answers whatever sense a pack gives it (round S9B: a
/// trouble spot gone through clean).
pub fn done(line: Line) -> bool {
    rules()
        .kind(kind(line))
        .is_some_and(|k| k.has(ddi_voice_director::Tag::Done))
}

/// Whether `line`'s moment is praise for something done ([`done`]):
/// whatever sense a pack gives it, the retort never answers it, and the
/// studio says so in place of its sense (round S9B).
pub fn praise_done(line: Line) -> bool {
    moment(line).is_some_and(|(_, s)| s == Sense::Praise) && done(line)
}

/// What giving `line`, its moment's sense `moment`, the sense `pack`
/// changes in a play (round S9B): the retort answers praise said in a
/// play, never praise for something done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SenseChange {
    /// Praise for something done ([`done`]): nothing, whatever the sense.
    Done,
    /// Made praise: a mistake under it now draws the retort.
    Retort,
    /// No longer praise: a mistake under it no longer draws the retort.
    NoRetort,
    /// Nothing the retort answers changes.
    Same,
}

/// [`SenseChange`] of `line` given `pack` over its moment's `moment`.
pub fn sense_change(line: Line, moment: Sense, pack: Sense) -> SenseChange {
    let play = line.spoken() == super::Spoken::Play;
    if play && done(line) {
        SenseChange::Done
    } else if play && pack == Sense::Praise && moment != Sense::Praise {
        SenseChange::Retort
    } else if play && moment == Sense::Praise && pack != Sense::Praise {
        SenseChange::NoRetort
    } else {
        SenseChange::Same
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rules value a level, each the level's own, Normal's the
    /// core's defaults.
    #[test]
    fn each_level_keeps_its_own_rules() {
        for level in Level::ALL {
            assert_eq!(rules_at(level).level, level);
            assert!(std::ptr::eq(rules_at(level), rules_at(level)));
        }
        assert!(std::ptr::eq(rules(), rules_at(Level::Normal)));
        assert_eq!(*rules(), Rules::default());
    }

    /// Every line the game says is a kind the rules know.
    #[test]
    fn every_line_is_a_kind_the_rules_know() {
        for line in Line::all() {
            assert!(moment(line).is_some(), "{line:?}: {}", kind(line));
        }
        assert_eq!(
            moment(Line::ComboStopped),
            Some((Class::Urgent, Sense::BadNews))
        );
        assert_eq!(moment(Line::Combo(100)), Some((Class::Remark, Sense::Praise)));
    }
}
