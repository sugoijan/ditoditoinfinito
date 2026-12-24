//! A profile's progress: the goals earned, the clears the counting goals
//! count and the halves of Hidden and Sudden, as plain data in and out.
//! Recording the same play or stage twice changes nothing the second
//! time; what is counted is distinct clears, never plays.

use std::collections::BTreeSet;

use ddi_chart::ChartDigest;

use crate::goals::{GoalId, Group, Rules};
use crate::play::{self, FreeplayPlay};
use crate::stage::{self, Stage};

/// One distinct Freeplay clear: what the counting goals read. Kept by
/// what it was, not when, so a clear repeated is one fact. Its order is
/// its fields', the chart's first: the one that settles most comparisons.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClearFact {
    pub chart: ChartDigest,
    pub song: String,
    pub ruleset: String,
    pub assisted: bool,
    /// Brought in, or perhaps ([`play::Origin::Imported`]): it counts for
    /// the exploration goals alone.
    pub imported: bool,
}

/// The halves of [`GoalId::HiddenSudden`]: the charts a play that met its
/// other conditions cleared with Hidden, and those with Sudden. The two
/// may come from two plays, days apart; one chart in both earns it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Halves {
    pub hidden: BTreeSet<ChartDigest>,
    pub sudden: BTreeSet<ChartDigest>,
}

/// The goals earned and the evidence toward those of more than one play.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub earned: BTreeSet<GoalId>,
    pub clears: BTreeSet<ClearFact>,
    pub halves: Halves,
}

impl Progress {
    /// Records a finished Freeplay play; the goals it newly earns, in the
    /// catalog's order.
    pub fn record_play(&mut self, rules: &Rules, play: &FreeplayPlay) -> Vec<GoalId> {
        if !play.origin.may_earn(Group::Exploration) || !play.cleared {
            return Vec::new();
        }
        self.clears.insert(ClearFact {
            song: play.song.clone(),
            chart: play.chart,
            ruleset: play.ruleset.clone(),
            assisted: play.assisted,
            imported: play.origin != play::Origin::Played,
        });
        let mut new = Vec::new();
        for goal in rules.goals() {
            if self.earned.contains(&goal.id) || play::check(rules, goal, play).is_err() {
                continue;
            }
            if goal.id == GoalId::HiddenSudden {
                if rules.hidden(play.look) {
                    self.halves.hidden.insert(play.chart);
                }
                if rules.sudden(play.look) {
                    self.halves.sudden.insert(play.chart);
                }
            }
            if self
                .count(rules, goal.id)
                .is_none_or(|(have, need)| have >= need)
            {
                self.earned.insert(goal.id);
                new.push(goal.id);
            }
        }
        new
    }

    /// Records a confirmed Battle stage; the goals it newly earns.
    pub fn record_stage(&mut self, rules: &Rules, stage: &Stage) -> Vec<GoalId> {
        let mut new = Vec::new();
        for goal in rules.goals() {
            if !self.earned.contains(&goal.id) && stage::check(goal, stage).is_ok() {
                self.earned.insert(goal.id);
                new.push(goal.id);
            }
        }
        new
    }

    /// Grants the counting goals the kept clears now prove (clears brought
    /// in, a threshold lowered, a condition eased); the goals newly
    /// earned. A goal of a single play waits for a play that qualifies.
    pub fn recheck(&mut self, rules: &Rules) -> Vec<GoalId> {
        let mut new = Vec::new();
        for goal in rules.goals() {
            if goal.archived || self.earned.contains(&goal.id) {
                continue;
            }
            if self
                .count(rules, goal.id)
                .is_some_and(|(have, need)| have >= need)
            {
                self.earned.insert(goal.id);
                new.push(goal.id);
            }
        }
        new
    }

    /// A counting goal's progress, `(have, need)`; `None` for a goal of a
    /// single play or stage.
    pub fn count(&self, rules: &Rules, id: GoalId) -> Option<(u32, u32)> {
        let goal = rules.goal(id);
        let clears = self
            .clears
            .iter()
            .filter(|c| !(goal.unassisted && c.assisted))
            .filter(|c| goal.group == Group::Exploration || !c.imported);
        let have = match id {
            GoalId::FreeplayClear => u32::from(clears.count() > 0),
            GoalId::SongVariety => distinct(clears.map(|c| &c.song)),
            GoalId::ChartVariety => distinct(clears.map(|c| c.chart)),
            GoalId::SameSongVariety => most(clears.map(|c| (&c.song, c.chart))),
            GoalId::RulesetVariety => most(clears.map(|c| (c.chart, &c.ruleset))),
            GoalId::HiddenSudden => {
                let Halves { hidden, sudden } = &self.halves;
                hidden.intersection(sudden).count() as u32
            }
            _ => return None,
        };
        Some((have, goal.target))
    }
}

/// `items` sorted, each once.
fn once<T: Ord>(items: impl Iterator<Item = T>) -> Vec<T> {
    let mut items: Vec<T> = items.collect();
    items.sort_unstable();
    items.dedup();
    items
}

fn distinct<T: Ord>(items: impl Iterator<Item = T>) -> u32 {
    once(items).len() as u32
}

/// The most distinct seconds any first has.
fn most<K: Ord, V: Ord>(pairs: impl Iterator<Item = (K, V)>) -> u32 {
    let pairs = once(pairs);
    let firsts = pairs.chunk_by(|a, b| a.0 == b.0);
    firsts.map(|same| same.len() as u32).max().unwrap_or(0)
}
