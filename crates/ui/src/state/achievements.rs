//! The achievements' awards (plan `release-preparation`): the goals a play
//! made here earns ([`ddi_achievements`]), asked once, as the play reaches
//! its results ([`super::history::Plays::record_played`], which both
//! shells call), and kept. Nothing of it is shown, said or sounded: a
//! debug record names what was awarded.
//!
//! The goals of one play (the modifiers' and the skill's) are asked of the
//! live play alone. Nothing kept tells an imported play from one played
//! here, so the history is never asked for them: a kept play is asked as an
//! imported one ([`Origin::Imported`]) and counts toward the exploration
//! goals alone, which imports may earn. Hidden and Sudden is asked of the
//! live play too, and two plays of a chart may earn it, a half each: so a
//! half is kept as its play ends ([`Halves`]). A half is no award, and is
//! never told.
//!
//! Kept under [`KEY`] in the device's local storage: each goal awarded, by
//! its stable id, and when, and the halves. That is what makes an award
//! happen once and outlive the plays behind it: a play removed, or the
//! history forgotten, takes nothing back.
//!
//! "Stored" is the store's word. The web's refuses at once where the
//! browser's storage is full: what it would not take is held for this run
//! ([`Owed`]) and goes with the next award. The desktop's answers before
//! its thread has written the file: what a full disk refuses then is in
//! its memory alone, written with every later change, and lost with the
//! run if none succeeds. Only [`storage::flush`] says whether it is on the
//! disk, and nothing here asks it.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

use ddi_achievements::play::{life_counts, life_ran_out};
use ddi_achievements::{ClearFact, FreeplayPlay, GoalId, Group, Halves, Origin, Progress, Rules};
use ddi_engine::{FailType, Results, RulesetKey};
use ddi_platform::storage::{self, Area};
use serde_json::{Map, Value, json};

use super::history::{
    ChartDigest, Ending, History, PlayEntry, PlayRecord, PlaySummary, PlayTiming,
};

/// Where the goals awarded are kept.
pub const KEY: &str = "ddi.achievements.v1";

/// The version of the value under [`KEY`].
const VERSION: u64 = 1;

/// The field of the value that keeps the halves of Hidden and Sudden.
const HALVES: &str = "hidden_sudden";

/// Kept plays read from the store as one play ends, at most, to learn
/// whether their life ran out ([`Lives`]).
pub(super) const READ_AT_ONCE: usize = 4;

/// The goals awarded, as stored: `{"version": 1, "awarded": [{"id":
/// "FREEPLAY_CLEAR", "at": <milliseconds since the Unix epoch>}, …]}`, in
/// the order they were awarded; and, once there is a half of Hidden and
/// Sudden, `"hidden_sudden": {"hidden": [<chart digest>, …], "sudden":
/// […]}`. The value itself, not a reading of it, so that what a later
/// build wrote (a goal this one has not, another field) is written back as
/// it was.
struct Awarded(Map<String, Value>);

impl Awarded {
    /// The goals awarded, none where nothing is stored; or why the value
    /// is not taken, in words for the log. One that does not read, or a
    /// later version's, is left as it is and nothing is awarded: what was
    /// awarded before is not known, and writing would lose it.
    fn load() -> Result<Awarded, &'static str> {
        let Some(text) = storage::get(Area::Local, KEY) else {
            let mut new = Map::new();
            new.insert("version".into(), VERSION.into());
            new.insert("awarded".into(), Value::Array(Vec::new()));
            return Ok(Awarded(new));
        };
        let Ok(Value::Object(value)) = serde_json::from_str(&text) else {
            return Err("the list does not read");
        };
        match value.get("version").and_then(Value::as_u64) {
            Some(VERSION) => {}
            Some(v) if v > VERSION => return Err("a later version's list"),
            _ => return Err("the list does not read"),
        }
        if !value.get("awarded").is_some_and(Value::is_array) {
            return Err("the list does not read");
        }
        Ok(Awarded(value))
    }

    /// The goals awarded that this build has.
    fn goals(&self) -> BTreeSet<GoalId> {
        let list = self.0.get("awarded").and_then(Value::as_array);
        list.into_iter()
            .flatten()
            .filter_map(|a| GoalId::from_id(a.get("id")?.as_str()?))
            .collect()
    }

    /// The halves of Hidden and Sudden kept, those that read.
    fn halves(&self) -> Halves {
        let half = |name: &str| {
            let charts = self.0.get(HALVES).and_then(|h| h.get(name)?.as_array());
            charts
                .into_iter()
                .flatten()
                .filter_map(|c| c.as_str()?.parse().ok())
                .collect()
        };
        Halves {
            hidden: half("hidden"),
            sudden: half("sudden"),
        }
    }

    /// The `halves` not kept yet added. What is there in another shape is
    /// left as it is, and nothing added to it.
    fn add_halves(&mut self, halves: &Halves) {
        let kept = self.halves();
        for (name, now, kept) in [
            ("hidden", &halves.hidden, &kept.hidden),
            ("sudden", &halves.sudden, &kept.sudden),
        ] {
            let field = self.0.entry(HALVES).or_insert_with(|| json!({}));
            let charts = field
                .as_object_mut()
                .map(|f| f.entry(name).or_insert_with(|| json!([])));
            if let Some(charts) = charts.and_then(Value::as_array_mut) {
                charts.extend(now.difference(kept).map(|c| Value::from(c.to_string())));
            }
        }
    }

    /// `new` awarded too, each with when, and the value handed to the
    /// store.
    fn award(mut self, new: &[(GoalId, f64)]) -> Result<(), &'static str> {
        if let Some(list) = self.0.get_mut("awarded").and_then(Value::as_array_mut) {
            list.extend(
                new.iter()
                    .map(|(g, at)| json!({ "id": g.id(), "at": at.max(0.0) as u64 })),
            );
        }
        storage::save(Area::Local, KEY, &self.0).map_err(|_| "the list was not stored")
    }
}

/// What plays of this run earned and the store refused: the goals, each
/// with when, and the halves. Neither can be worked out again from the
/// history (the module's doc), so they are held, untold, until an award is
/// stored.
#[derive(Default)]
pub(super) struct Owed(RefCell<(Vec<(GoalId, f64)>, Halves)>);

/// Whether kept plays' life ran out, where their summaries do not say:
/// learnt from the plays made here as they end and from the others'
/// timing, for this run.
#[derive(Default)]
pub(super) struct Lives(RefCell<HashMap<String, bool>>);

impl Lives {
    /// Whether play `id`'s life ran out, from the `live` play itself.
    pub(super) fn learn(&self, id: &str, live: &Live<'_>) {
        let ruleset = &live.record.ruleset;
        if may_have_run_out(ruleset) {
            let ran_out = life_ran_out(ruleset, live.results);
            self.0.borrow_mut().insert(id.to_owned(), ran_out);
        }
    }

    /// Whether the plays `ids` ran out of life, from their `entries` as
    /// stored: the life they showed reached 0. One not stored, or whose
    /// timing does not read, is taken as one that did.
    pub(super) fn read(&self, ids: Vec<String>, entries: &[PlayEntry]) {
        let mut lives = self.0.borrow_mut();
        for id in ids {
            let timing = entries
                .iter()
                .find(|e| e.id == id)
                .and_then(|e| PlayTiming::decode(&e.timing).ok());
            let ran_out = timing.is_none_or(|t| t.life.iter().any(|&[_, life]| life <= 0.0));
            lives.insert(id, ran_out);
        }
    }
}

/// Whether a play under `ruleset` that was not failed may have run out of
/// life all the same: where that keeps it from being a clear and the fail
/// type plays on without failing it.
fn may_have_run_out(ruleset: &RulesetKey) -> bool {
    life_counts(ruleset) && matches!(ruleset.stepmania.fail, FailType::EndOfSong | FailType::Off)
}

/// What a kept play may count for: [`ClearFact`] as the history has it,
/// in its order.
type Fact<'a> = (ChartDigest, &'a str, &'a str, bool);

/// The clear a kept play is by its summary alone, if it is one.
fn clear(s: &PlaySummary) -> Option<Fact<'_>> {
    let w = s.worked.as_ref()?;
    if s.autoplay || s.ended != Ending::Finished || w.failed {
        return None;
    }
    Some((s.chart.digest, &s.chart.song, &s.ruleset.id, w.assist))
}

/// The history's clears: those that are, each once, and the plays that
/// would add one if their life did not run out, the newest of each. Both
/// in the facts' order.
fn clears<'a>(history: &'a History, lives: &Lives) -> (Vec<Fact<'a>>, Vec<(Fact<'a>, &'a str)>) {
    let lives = lives.0.borrow();
    let mut sure = Vec::with_capacity(history.len());
    let mut unsure = Vec::new();
    for (id, s) in history.iter() {
        let Some(fact) = clear(s) else { continue };
        match lives.get(id) {
            Some(true) => {}
            None if may_have_run_out(&s.ruleset) => unsure.push((fact, id.as_str())),
            _ => sure.push(fact),
        }
    }
    sure.sort_unstable();
    sure.dedup();
    unsure.sort_unstable_by(|a, b| b.cmp(a));
    unsure.dedup_by(|a, b| a.0 == b.0);
    unsure.reverse();
    unsure.retain(|(fact, _)| sure.binary_search(fact).is_err());
    (sure, unsure)
}

fn kept((chart, song, ruleset, assisted): Fact<'_>) -> ClearFact {
    ClearFact {
        chart,
        song: song.to_owned(),
        ruleset: ruleset.to_owned(),
        assisted,
        imported: true,
    }
}

/// A play made here that just reached its results.
#[derive(Clone, Copy)]
pub(super) struct Live<'a> {
    pub record: &'a PlayRecord,
    pub results: &'a Results,
}

impl Live<'_> {
    /// The player's own play, not quit: the only one goals are asked of.
    pub(super) fn counts(&self) -> bool {
        self.record.autoplay.is_none() && !self.results.quit
    }

    /// The play as the goals read it.
    fn play(&self) -> FreeplayPlay {
        let r = self.record;
        FreeplayPlay::of(
            Origin::Played,
            &r.chart.song,
            r.chart.digest,
            &r.ruleset,
            self.results,
            &r.options,
        )
    }
}

/// Awards what is earned now and was not before: by `live`, the play that
/// just ended, and by the clears kept in `history`; taken by the store, as
/// awarded at `at` (milliseconds since the Unix epoch), before it is told,
/// with the halves of Hidden and Sudden the play adds until that is
/// awarded, and with what was `owed` from before. What the store does not
/// take is owed. The kept plays to read next ([`Lives::read`], then this
/// again): those that would earn a goal if their life did not run out.
pub(super) fn award(
    live: Option<Live<'_>>,
    history: &History,
    lives: &Lives,
    owed: &Owed,
    at: f64,
) -> Vec<String> {
    let nothing = |why: &'static str| {
        ddi_log::debug!(target: "ddi::achievements", why, "no goal awarded");
        Vec::new()
    };
    let mut awarded = match Awarded::load() {
        Ok(a) => a,
        Err(why) => return nothing(why),
    };
    let rules = Rules::launch();
    let mut progress = Progress {
        earned: awarded.goals(),
        halves: awarded.halves(),
        ..Progress::default()
    };
    let stored = progress.halves.clone();
    // In the list all the same where the store said no and kept it.
    let (mut new, halves) = owed.0.take();
    new.retain(|(g, _)| progress.earned.insert(*g));
    progress.halves.hidden.extend(halves.hidden);
    progress.halves.sudden.extend(halves.sudden);
    let counting = |p: &Progress| {
        let mut goals = rules.goals().iter();
        goals.any(|g| g.group == Group::Exploration && !p.earned.contains(&g.id))
    };
    let mut unsure = Vec::new();
    let mut earned = Vec::new();
    if counting(&progress) {
        let (sure, rest) = clears(history, lives);
        progress.clears = sure.into_iter().map(kept).collect();
        unsure = rest;
        earned = progress.recheck(&rules);
    }
    if let Some(live) = live {
        earned.extend(progress.record_play(&rules, &live.play()));
    }
    earned.sort_unstable();
    new.extend(earned.into_iter().map(|g| (g, at)));
    let half = progress.halves != stored;
    if half {
        awarded.add_halves(&progress.halves);
    }
    if (half || !new.is_empty())
        && let Err(why) = awarded.award(&new)
    {
        let halves = Halves {
            hidden: &progress.halves.hidden - &stored.hidden,
            sudden: &progress.halves.sudden - &stored.sudden,
        };
        owed.0.replace((new, halves));
        return nothing(why);
    }
    if !new.is_empty() {
        let ids: Vec<&str> = new.iter().map(|(g, _)| g.id()).collect();
        ddi_log::debug!(target: "ddi::achievements", goals = %ids.join(","), "goals awarded");
    }
    let mut read = Vec::new();
    if !unsure.is_empty() && counting(&progress) {
        progress.clears.extend(unsure.iter().map(|u| kept(u.0)));
        if !progress.recheck(&rules).is_empty() {
            let mut ids: Vec<&str> = unsure.iter().map(|u| u.1).collect();
            ids.sort_unstable_by(|a, b| b.cmp(a));
            ids.truncate(READ_AT_ONCE);
            read = ids.into_iter().map(str::to_owned).collect();
        }
    }
    read
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_engine::rules::{FailPolicy, presets};

    /// A summary that says a play was not failed says its life did not run
    /// out exactly where the rules fail a play whose life does, whatever
    /// the ruleset (Dancing☆Onigiri's gauge aside, whose word is not
    /// life run out).
    #[test]
    fn the_rules_that_play_on_without_failing_are_told_from_the_others() {
        for rules in presets::all() {
            for fail in FailType::ALL {
                let mut key = rules.key();
                if rules.is_stepmania() {
                    key.stepmania.fail = fail;
                }
                let policy = key.build_for(None).fail;
                let goes_on = !matches!(
                    policy,
                    FailPolicy::Immediate | FailPolicy::ImmediateContinue
                );
                assert_eq!(
                    may_have_run_out(&key),
                    goes_on && life_counts(&key),
                    "{} {fail:?}",
                    key.id
                );
            }
        }
    }
}
