//! A Battle stage's outcome as the goals read it: a plain record the game
//! fills (`ddi_ui::state::achievements`) once the stage's placements are
//! confirmed, from the player's own seat and the others'. Battle plays
//! DDI's rules under the match's settings; none of the Battle goals asks
//! for a setting.

use crate::goals::{Goal, GoalId, Group};
use crate::play::{Miss, Origin};

/// One seat's outcome in a stage.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Seat {
    /// Its place, 1 the first; seats tied share a place. `None` where it
    /// has none (left before the end).
    pub place: Option<u32>,
    /// It forfeited the stage.
    pub forfeit: bool,
    /// Its life ran out before the stage's end: out. A step down to an
    /// easier chart under Adaptive charts is not out.
    pub out: bool,
    /// Incoming shocks stepped on and avoided.
    pub shocks_hit: u32,
    pub shocks_avoided: u32,
    /// [`ddi_engine::Results::assist`] of its play.
    pub assisted: bool,
}

/// A confirmed stage, from the player's side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stage {
    /// How the player took part: only [`Origin::Played`] counts.
    pub origin: Origin,
    /// The stage's placements are confirmed.
    pub confirmed: bool,
    /// Attacks were on.
    pub attacks: bool,
    /// The player's own seat.
    pub own: Seat,
    /// Every other seat, people's and CPUs'.
    pub others: Vec<Seat>,
}

impl Stage {
    /// Opponents: other seats that did not forfeit.
    pub fn opponents(&self) -> usize {
        self.others.iter().filter(|s| !s.forfeit).count()
    }
}

/// Whether `stage` earns `goal`. Only the player's own seat can earn
/// anything: the others' outcomes say only how many opponents there were
/// and who shares a place.
pub fn check(goal: &Goal, stage: &Stage) -> Result<(), Miss> {
    if goal.archived {
        return Err(Miss::Archived);
    }
    if stage.origin != Origin::Played {
        return Err(Miss::NotEligible);
    }
    if goal.group != Group::Battle {
        return Err(Miss::OtherMode);
    }
    let own = &stage.own;
    if !stage.confirmed || own.forfeit || own.place.is_none() || stage.opponents() == 0 {
        return Err(Miss::NoPlacement);
    }
    if goal.unassisted && own.assisted {
        return Err(Miss::Assisted);
    }
    match goal.id {
        GoalId::BattleFinish => Ok(()),
        GoalId::BattleSurvive => {
            if own.out {
                Err(Miss::Out)
            } else if !stage.attacks {
                Err(Miss::NoAttacks)
            } else {
                Ok(())
            }
        }
        GoalId::BattleDodge => {
            if own.out {
                Err(Miss::Out)
            } else if own.shocks_hit > 0 {
                Err(Miss::ShockHit)
            } else if own.shocks_avoided < goal.target {
                Err(Miss::Short)
            } else {
                Ok(())
            }
        }
        GoalId::BattleFirst => {
            let tied = stage
                .others
                .iter()
                .any(|s| !s.forfeit && s.place == Some(1));
            if own.place == Some(1) && !tied {
                Ok(())
            } else {
                Err(Miss::NotOutrightFirst)
            }
        }
        _ => Err(Miss::OtherMode),
    }
}
