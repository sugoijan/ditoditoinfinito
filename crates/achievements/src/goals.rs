//! The goals: their stable ids and, as data, what each asks for.

use ddi_engine::Appearance;
use ddi_engine::rules::ddi::Difficulty;

/// A goal, by the id it keeps whatever its name, threshold or conditions
/// become ([`GoalId::id`]). A substantially different accomplishment gets
/// an id of its own; an id is never reused.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GoalId {
    FreeplayClear,
    SongVariety,
    SameSongVariety,
    RulesetVariety,
    ChartVariety,
    MirrorClear,
    ReverseClear,
    HiddenSudden,
    StealthClear,
    ComboMilestone,
    HoldStreak,
    HardClear,
    DdiFullCombo,
    DdiAmazingFc,
    BattleFinish,
    BattleSurvive,
    BattleDodge,
    BattleFirst,
}

impl GoalId {
    /// Every goal, in the catalog's order.
    pub const ALL: [GoalId; 18] = [
        GoalId::FreeplayClear,
        GoalId::SongVariety,
        GoalId::SameSongVariety,
        GoalId::RulesetVariety,
        GoalId::ChartVariety,
        GoalId::MirrorClear,
        GoalId::ReverseClear,
        GoalId::HiddenSudden,
        GoalId::StealthClear,
        GoalId::ComboMilestone,
        GoalId::HoldStreak,
        GoalId::HardClear,
        GoalId::DdiFullCombo,
        GoalId::DdiAmazingFc,
        GoalId::BattleFinish,
        GoalId::BattleSurvive,
        GoalId::BattleDodge,
        GoalId::BattleFirst,
    ];

    /// The stable id, as a record or a platform's catalog would name it.
    pub fn id(self) -> &'static str {
        match self {
            GoalId::FreeplayClear => "FREEPLAY_CLEAR",
            GoalId::SongVariety => "SONG_VARIETY",
            GoalId::SameSongVariety => "SAME_SONG_VARIETY",
            GoalId::RulesetVariety => "RULESET_VARIETY",
            GoalId::ChartVariety => "CHART_VARIETY",
            GoalId::MirrorClear => "MIRROR_CLEAR",
            GoalId::ReverseClear => "REVERSE_CLEAR",
            GoalId::HiddenSudden => "HIDDEN_SUDDEN",
            GoalId::StealthClear => "STEALTH_CLEAR",
            GoalId::ComboMilestone => "COMBO_MILESTONE",
            GoalId::HoldStreak => "HOLD_STREAK",
            GoalId::HardClear => "HARD_CLEAR",
            GoalId::DdiFullCombo => "DDI_FULL_COMBO",
            GoalId::DdiAmazingFc => "DDI_AMAZING_FC",
            GoalId::BattleFinish => "BATTLE_FINISH",
            GoalId::BattleSurvive => "BATTLE_SURVIVE",
            GoalId::BattleDodge => "BATTLE_DODGE",
            GoalId::BattleFirst => "BATTLE_FIRST",
        }
    }

    /// The goal a stable id names.
    pub fn from_id(id: &str) -> Option<GoalId> {
        GoalId::ALL.into_iter().find(|g| g.id() == id)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// Where a goal is earned and what kind of thing it rewards.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// Clearing charts, songs and rulesets in Freeplay.
    Exploration,
    /// Clearing with a modifier in Freeplay.
    Modifiers,
    /// How well a Freeplay chart was played.
    Skill,
    /// A Battle stage, CPU practice included.
    Battle,
}

/// What a goal asks of DDI's Boos setting, read from the play's or the
/// match's setting itself, never from its count of Boos.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Boos {
    /// Boos on or off.
    Either,
    /// Boos on.
    On,
}

/// One goal's conditions and threshold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Goal {
    pub id: GoalId,
    pub group: Group,
    /// The number the goal counts to: songs, charts or rulesets for the
    /// counting goals, the combo for [`GoalId::ComboMilestone`], holds for
    /// [`GoalId::HoldStreak`], shocks avoided for [`GoalId::BattleDodge`];
    /// 1 where the goal is a single play or stage.
    pub target: u32,
    /// Only a play without assistance counts ([`ddi_engine::Results::assist`]:
    /// notes removed or simplified, holds removed, a lane dropped; a turn
    /// that keeps every note is no assistance).
    pub unassisted: bool,
    /// Only an original bundled chart counts: one in the compiled-in list
    /// of the bundled charts ([`ddi_library::bundled_charts`]) under its
    /// own song's id, with the digest it ships with.
    pub original_bundled: bool,
    /// Only a play under DDI's rules counts (the lamp goals).
    pub ddi_only: bool,
    /// The easiest DDI timing difficulty that counts, where the goal has
    /// one.
    pub min_timing: Option<Difficulty>,
    /// What the goal asks of DDI's Boos setting.
    pub boos: Boos,
    /// Only a play at the song's own music rate or faster counts (a finite
    /// 1.0 or more): the skill goals.
    pub full_rate: bool,
    /// Archived: no longer granted, kept for whoever earned it.
    pub archived: bool,
}

/// The whole catalog's conditions: every goal, and the rules that are
/// not one goal's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rules {
    goals: [Goal; GoalId::ALL.len()],
    /// A version of a chart the game generates (another layout's, a lane
    /// left out) counts as original where its source is one. Off: such a
    /// version is not the chart its author made, and one that leaves a
    /// lane out is assistance.
    pub generated_versions_are_original: bool,
    /// Hidden and Sudden at once counts both as a Hidden and as a Sudden
    /// clear of [`GoalId::HiddenSudden`].
    pub hidden_sudden_counts_both: bool,
}

const fn goal(id: GoalId, group: Group, target: u32) -> Goal {
    Goal {
        id,
        group,
        target,
        unassisted: false,
        original_bundled: false,
        ddi_only: false,
        min_timing: None,
        boos: Boos::Either,
        full_rate: false,
        archived: false,
    }
}

const fn unassisted(mut g: Goal) -> Goal {
    g.unassisted = true;
    g
}

const fn bundled(mut g: Goal) -> Goal {
    g.original_bundled = true;
    g
}

/// A skill goal: unassisted, and at the song's own rate or faster.
const fn skill(mut g: Goal) -> Goal {
    g.unassisted = true;
    g.full_rate = true;
    g
}

impl Rules {
    /// A play that looked as `look` counts as a Hidden one.
    pub(crate) fn hidden(&self, look: Appearance) -> bool {
        look == Appearance::Hidden
            || (self.hidden_sudden_counts_both && look == Appearance::HiddenSudden)
    }

    /// A play that looked as `look` counts as a Sudden one.
    pub(crate) fn sudden(&self, look: Appearance) -> bool {
        look == Appearance::Sudden
            || (self.hidden_sudden_counts_both && look == Appearance::HiddenSudden)
    }

    /// The starting set: eighteen goals.
    pub const fn launch() -> Rules {
        use GoalId::*;
        use Group::*;
        let mut amazing = skill(bundled(goal(DdiAmazingFc, Skill, 1)));
        amazing.ddi_only = true;
        amazing.min_timing = Some(Difficulty::Normal);
        let mut full_combo = skill(bundled(goal(DdiFullCombo, Skill, 1)));
        full_combo.ddi_only = true;
        Rules {
            goals: [
                goal(FreeplayClear, Exploration, 1),
                goal(SongVariety, Exploration, 3),
                goal(SameSongVariety, Exploration, 2),
                goal(RulesetVariety, Exploration, 2),
                goal(ChartVariety, Exploration, 10),
                goal(MirrorClear, Modifiers, 1),
                goal(ReverseClear, Modifiers, 1),
                unassisted(goal(HiddenSudden, Modifiers, 1)),
                unassisted(bundled(goal(StealthClear, Modifiers, 1))),
                skill(goal(ComboMilestone, Skill, 100)),
                skill(goal(HoldStreak, Skill, 10)),
                skill(bundled(goal(HardClear, Skill, 1))),
                full_combo,
                amazing,
                goal(BattleFinish, Battle, 1),
                unassisted(goal(BattleSurvive, Battle, 1)),
                unassisted(goal(BattleDodge, Battle, 1)),
                unassisted(goal(BattleFirst, Battle, 1)),
            ],
            generated_versions_are_original: false,
            hidden_sudden_counts_both: true,
        }
    }

    pub fn goal(&self, id: GoalId) -> &Goal {
        &self.goals[id.index()]
    }

    /// A goal to change: a threshold, a condition, archiving.
    pub fn goal_mut(&mut self, id: GoalId) -> &mut Goal {
        &mut self.goals[id.index()]
    }

    pub fn goals(&self) -> &[Goal] {
        &self.goals
    }
}

impl Default for Rules {
    fn default() -> Rules {
        Rules::launch()
    }
}

/// `a` is at least as strict as `b`.
pub(crate) fn timing_at_least(a: Difficulty, b: Difficulty) -> bool {
    fn rank(d: Difficulty) -> u8 {
        match d {
            Difficulty::Easy => 0,
            Difficulty::Normal => 1,
            Difficulty::Hard => 2,
        }
    }
    rank(a) >= rank(b)
}
