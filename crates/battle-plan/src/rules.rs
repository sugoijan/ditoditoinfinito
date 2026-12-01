//! The rules a stage's battle plan is made under ([`PlanRules`]): what of
//! the match's rules for the stage a plan reads, worked out alike from a
//! room's state by a member's device (`ddi_ui::state::room::StageRules`)
//! and by the room's server.

use ddi_room::{
    AtEasiest, AttacksAtOnce, Charts, Match, MatchDifficulty, MatchRules, Phase, RoomState,
    ShocksPerAttack, StageId,
};
use serde::{Deserialize, Serialize};

/// What a stage's battle plan reads of its rules: DDI's difficulty and
/// Boos (its judge's windows, which the sections clear), its charts (As
/// picked, or Adaptive's ladder), Attacks at once and Shocks per attack,
/// and where the stage's rules were changed during the match, the words
/// the plan names them by ([`changed_tag`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanRules {
    /// The match's ruleset's id (DDI), as the plan names it.
    pub ruleset: String,
    pub difficulty: MatchDifficulty,
    pub boos: bool,
    pub charts: Charts,
    pub at_once: AttacksAtOnce,
    pub shocks: ShocksPerAttack,
    /// [`changed_tag`] of the stage's rules where they were changed from
    /// the match's in what a play is judged by; none otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed: Option<String>,
}

impl PlanRules {
    /// A stage under the match's own `rules`.
    pub fn of(rules: &MatchRules) -> PlanRules {
        PlanRules {
            ruleset: rules.ruleset_id().into(),
            difficulty: rules.difficulty,
            boos: rules.boos,
            charts: rules.charts,
            at_once: rules.at_once,
            shocks: rules.shocks,
            changed: None,
        }
    }

    /// Stage `stage` of match `m`: its rules (the match's, or a change
    /// from it or an earlier stage on), named where they differ from the
    /// match's in what a play is judged by ([`play_changed`]).
    pub fn of_stage(m: &Match, stage: StageId) -> PlanRules {
        let rules = m.rules_for(stage);
        let changed = play_changed(m, stage).then(|| {
            changed_tag(
                rules.difficulty,
                rules.boos,
                rules.charts,
                rules.life_out() == AtEasiest::PlayOn,
            )
        });
        PlanRules {
            changed,
            ..PlanRules::of(&rules)
        }
    }

    /// Stage `stage` of the room as its state stands, and whether it is
    /// played with attacks (the only stages with a plan): the running
    /// match's stage, else under the next match's rules
    /// ([`StageOf`]).
    pub fn for_stage(room: &RoomState, stage: StageId) -> (PlanRules, bool) {
        match StageOf::of(room, stage) {
            StageOf::InMatch(m) => (PlanRules::of_stage(m, stage), m.rules_for(stage).attacks()),
            StageOf::Rules(r) => (PlanRules::of(r), r.attacks()),
        }
    }

    /// Adaptive charts: down and up the song's ladder
    /// (`ddi_engine::ladder`).
    pub fn adaptive(&self) -> bool {
        self.charts == Charts::Adaptive
    }

    /// The judge the sections are cleared by: DDI's with the stage's
    /// difficulty and Boos.
    pub fn judge(&self) -> ddi_engine::rules::JudgeTable {
        ddi_engine::rules::presets::ddi()
            .with_ddi(&ddi_options(self.difficulty, self.boos))
            .judge
    }
}

/// Where a stage's rules come from, as a member's device reads them
/// for a stage's preparation: the running match's (outside the lobby,
/// where the match has the stage), else the room's rules now (the next
/// match's in the lobby or with no match, else the match's own).
pub enum StageOf<'a> {
    InMatch(&'a Match),
    Rules(&'a MatchRules),
}

impl<'a> StageOf<'a> {
    pub fn of(room: &'a RoomState, stage: StageId) -> StageOf<'a> {
        match room.current.as_ref().filter(|_| room.phase != Phase::Lobby) {
            Some(m) if m.stage_index(stage).is_some() => StageOf::InMatch(m),
            _ => StageOf::Rules(match (&room.phase, &room.current) {
                (Phase::Lobby, _) | (_, None) => &room.next.rules,
                (_, Some(m)) => &m.rules,
            }),
        }
    }
}

/// DDI's options for a stage under a match's difficulty and Boos, never
/// Practice.
pub fn ddi_options(difficulty: MatchDifficulty, boos: bool) -> ddi_engine::rules::ddi::DdiOptions {
    use ddi_engine::rules::ddi::Difficulty;
    ddi_engine::rules::ddi::DdiOptions {
        difficulty: match difficulty {
            MatchDifficulty::Easy => Difficulty::Easy,
            MatchDifficulty::Normal => Difficulty::Normal,
            MatchDifficulty::Hard => Difficulty::Hard,
        },
        boos,
        practice: false,
    }
}

/// What a stage's battle plan names of rules changed during the match
/// (`BattlePlan::stage_rules`): its difficulty, Boos and charts, so that
/// a device that plays it under other rules (one that predates the
/// change) disagrees on the plan's digest and sits it out. Play on when
/// life runs out (revision 15 under Adaptive, 16 under both) adds its
/// word, only where it applies, so a tag of before is unchanged.
pub fn changed_tag(difficulty: MatchDifficulty, boos: bool, charts: Charts, play_on: bool) -> String {
    let play_on = if play_on { "/play-on" } else { "" };
    format!(
        "{:?}/{}/{}{play_on}",
        difficulty,
        if boos { "boos" } else { "no-boos" },
        charts.id()
    )
    .to_lowercase()
}

/// What of a stage's rules a play is judged by (all but Points).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PlayKey {
    difficulty: MatchDifficulty,
    boos: bool,
    attacks: bool,
    charts: Charts,
    easiest: AtEasiest,
    at_once: AttacksAtOnce,
    shocks: ShocksPerAttack,
}

impl PlayKey {
    fn of(r: &MatchRules) -> PlayKey {
        PlayKey {
            difficulty: r.difficulty,
            boos: r.boos,
            attacks: r.attacks(),
            charts: r.charts,
            easiest: r.life_out(),
            at_once: r.at_once,
            shocks: r.shocks,
        }
    }
}

/// Whether stage `stage` of match `m` is played under rules changed
/// during the match in what a play is judged by (all but Points): its
/// battle plan then says so ([`changed_tag`]). A change of Points alone
/// leaves the plan as it was.
pub fn play_changed(m: &Match, stage: StageId) -> bool {
    m.change_for(stage).is_some() && PlayKey::of(&m.rules_for(stage)) != PlayKey::of(&m.rules)
}
