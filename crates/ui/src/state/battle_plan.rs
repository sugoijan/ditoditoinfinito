//! A stage's battle plan on a member's device: the planner itself is
//! `ddi_battle_plan` (round SP: the room's server makes plans with it too),
//! re-exported here for the callers that named it here before; a plan is
//! made under a stage's rules as the room client keeps them
//! ([`StageRules`], [`plan`]).

pub use ddi_battle_plan::{
    MAX_CHECKPOINTS, checkpoints, micros, notes, raised_speed, reading_horizon_us, schedule,
};

use ddi_chart::Song;
use ddi_room::live::plan::BattlePlan;

use super::room::StageRules;

/// Stage battle plan of chart `chart` of `song` under the stage's `rules`,
/// from the stage's seed: [`ddi_battle_plan::plan`] under
/// [`StageRules::plan_rules`].
pub fn plan(song: &Song, chart: usize, rules: &StageRules, seed: u64) -> BattlePlan {
    ddi_battle_plan::plan(song, chart, &rules.plan_rules(), seed)
}
