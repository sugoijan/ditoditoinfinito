//! The achievements' awards (plan `release-preparation`): the goals a play
//! made here earns ([`ddi_achievements`]), asked once, as the play reaches
//! its results ([`super::history::Plays::record_played`], which both
//! shells call), and kept. Nothing of it is shown, said or sounded: a
//! debug record names what was awarded.
//!
//! The Battle goals are asked of a stage played here ([`OwnStage`], from
//! the play's results) once its room has confirmed the placements, CPU
//! practice's and an online room's alike
//! ([`super::room::RoomClient::set_own_stage`]): once a stage, and never
//! of one watched, which has no play of the player's.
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
//! ([`Owed`]) and goes with the next award, a play's or a stage's. The desktop's answers before
//! its thread has written the file: what a full disk refuses then is in
//! its memory alone, written with every later change, and lost with the
//! run if none succeeds. Only [`storage::flush`] says whether it is on the
//! disk, and nothing here asks it.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

use ddi_achievements::play::{life_counts, life_ran_out};
pub use ddi_achievements::Origin;
use ddi_achievements::{
    ClearFact, FreeplayPlay, GoalId, Group, Halves, Progress, Rules, Seat, Stage,
};
use ddi_engine::{FailType, Results, RulesetKey};
use ddi_platform::storage::{self, Area};
use ddi_room::{Finish, ParticipantId, Placement, StageResult};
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

    /// The `fresh` halves, not kept yet, added. What is there in another
    /// shape is left as it is, and nothing added to it.
    fn add_halves(&mut self, fresh: &Halves) {
        for (name, fresh) in [("hidden", &fresh.hidden), ("sudden", &fresh.sudden)] {
            let field = self.0.entry(HALVES).or_insert_with(|| json!({}));
            let charts = field
                .as_object_mut()
                .map(|f| f.entry(name).or_insert_with(|| json!([])));
            if let Some(charts) = charts.and_then(Value::as_array_mut) {
                charts.extend(fresh.iter().map(|c| Value::from(c.to_string())));
            }
        }
    }

    /// `new` awarded too, each with when, and the value handed to the
    /// store.
    fn award(&mut self, new: &[(GoalId, f64)]) -> Result<(), &'static str> {
        if let Some(list) = self.0.get_mut("awarded").and_then(Value::as_array_mut) {
            list.extend(
                new.iter()
                    .map(|(g, at)| json!({ "id": g.id(), "at": at.max(0.0) as u64 })),
            );
        }
        storage::save(Area::Local, KEY, &self.0).map_err(|_| "the list was not stored")
    }
}

/// What plays and stages of this run earned and the store refused: the
/// goals, each with when, and the halves. Neither can be worked out again
/// from the history (the module's doc), so they are held, untold, until an
/// award is stored.
#[derive(Default)]
struct Owed {
    goals: Vec<(GoalId, f64)>,
    halves: Halves,
}

thread_local! {
    /// The run's, beside the store it waits for ([`storage`] is the
    /// thread's too).
    static OWED: RefCell<Owed> = RefCell::default();
}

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

/// The goals asked once, of a play or a stage: what was awarded before, and
/// what is owed, until [`Asking::award`] hands the store what is new.
struct Asking {
    awarded: Awarded,
    progress: Progress,
    /// The halves as stored.
    stored: Halves,
    /// The goals owed that are not in the list.
    owed: Vec<(GoalId, f64)>,
}

impl Asking {
    /// `None`, and why in the log, where the list is not taken.
    fn begin() -> Option<Asking> {
        let awarded = Awarded::load().map_err(nothing).ok()?;
        let mut progress = Progress {
            earned: awarded.goals(),
            halves: awarded.halves(),
            ..Progress::default()
        };
        let stored = progress.halves.clone();
        // In the list all the same where the store said no and kept it.
        let mut owed = OWED.take();
        owed.goals.retain(|(g, _)| progress.earned.insert(*g));
        progress.halves.hidden.extend(owed.halves.hidden);
        progress.halves.sudden.extend(owed.halves.sudden);
        Some(Asking {
            awarded,
            progress,
            stored,
            owed: owed.goals,
        })
    }

    /// The `earned` goals awarded as of `at`, with what was owed and the
    /// halves not stored yet: taken by the store before they are told.
    /// Whether it took them; what it does not take is owed.
    fn award(&mut self, mut earned: Vec<GoalId>, at: f64) -> bool {
        earned.sort_unstable();
        let mut new = std::mem::take(&mut self.owed);
        new.extend(earned.into_iter().map(|g| (g, at)));
        let halves = Halves {
            hidden: &self.progress.halves.hidden - &self.stored.hidden,
            sudden: &self.progress.halves.sudden - &self.stored.sudden,
        };
        let half = halves != Halves::default();
        if half {
            self.awarded.add_halves(&halves);
        }
        if (half || !new.is_empty())
            && let Err(why) = self.awarded.award(&new)
        {
            OWED.set(Owed { goals: new, halves });
            nothing(why);
            return false;
        }
        if !new.is_empty() {
            let ids: Vec<&str> = new.iter().map(|(g, _)| g.id()).collect();
            ddi_log::debug!(target: "ddi::achievements", goals = %ids.join(","), "goals awarded");
        }
        true
    }
}

/// Why nothing was awarded, in the log.
fn nothing(why: &'static str) {
    ddi_log::debug!(target: "ddi::achievements", why, "no goal awarded");
}

/// Awards what is earned now and was not before: by `live`, the play that
/// just ended, and by the clears kept in `history`; taken by the store, as
/// awarded at `at` (milliseconds since the Unix epoch), before it is told,
/// with the halves of Hidden and Sudden the play adds until that is
/// awarded, and with what was owed from before ([`Owed`]). The kept plays
/// to read next ([`Lives::read`], then this again): those that would earn a
/// goal if their life did not run out.
pub(super) fn award(
    live: Option<Live<'_>>,
    history: &History,
    lives: &Lives,
    at: f64,
) -> Vec<String> {
    let Some(mut asking) = Asking::begin() else {
        return Vec::new();
    };
    let rules = Rules::launch();
    let counting = |p: &Progress| {
        let mut goals = rules.goals().iter();
        goals.any(|g| g.group == Group::Exploration && !p.earned.contains(&g.id))
    };
    let mut unsure = Vec::new();
    let mut earned = Vec::new();
    if counting(&asking.progress) {
        let (sure, rest) = clears(history, lives);
        asking.progress.clears = sure.into_iter().map(kept).collect();
        unsure = rest;
        earned = asking.progress.recheck(&rules);
    }
    if let Some(live) = live {
        earned.extend(asking.progress.record_play(&rules, &live.play()));
    }
    if !asking.award(earned, at) {
        return Vec::new();
    }
    let mut progress = asking.progress;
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

/// The player's own play of a Battle stage, as far as only this device
/// knows it: what the goals read beside the room's confirmed placements.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnStage {
    pub origin: Origin,
    /// The stage was played with attacks.
    pub attacks: bool,
    /// The shocks sent into the play, stepped on and avoided
    /// ([`Results::battle_mines`]).
    pub shocks_hit: u32,
    pub shocks_avoided: u32,
    /// [`Results::assist`].
    pub assisted: bool,
}

impl OwnStage {
    /// From the play's `results` as it ended.
    pub fn of(origin: Origin, attacks: bool, results: &Results) -> OwnStage {
        let shocks = results.battle_mines.unwrap_or_default();
        OwnStage {
            origin,
            attacks,
            shocks_hit: shocks.hit,
            shocks_avoided: shocks.avoided,
            assisted: results.assist,
        }
    }

    /// The stage as the goals read it, `me` the player among the room's
    /// confirmed `placements`: the places, the forfeits and who went out
    /// are the room's word, the player's own too.
    fn stage(&self, me: ParticipantId, placements: &[Placement]) -> Stage {
        let own = placements.iter().find(|p| p.participant == me);
        Stage {
            origin: self.origin,
            confirmed: true,
            attacks: self.attacks,
            own: Seat {
                shocks_hit: self.shocks_hit,
                shocks_avoided: self.shocks_avoided,
                assisted: self.assisted,
                ..own.map(seat).unwrap_or_default()
            },
            others: placements
                .iter()
                .filter(|p| p.participant != me)
                .map(seat)
                .collect(),
        }
    }
}

/// A confirmed placement as the goals read it. A seat that failed and
/// played on (`Finish::Failed`) is out: its life ran out.
fn seat(p: &Placement) -> Seat {
    Seat {
        place: Some(p.place.into()),
        forfeit: p.finish == Finish::Forfeit,
        out: matches!(p.finish, Finish::Eliminated | Finish::Failed),
        ..Seat::default()
    }
}

/// Awards the Battle goals the player `me` earns by `own`, their play of a
/// stage whose `result` the room confirmed, and what was owed from before,
/// as of now.
pub(super) fn award_stage(own: &OwnStage, me: ParticipantId, result: &StageResult) {
    let Some(mut asking) = Asking::begin() else {
        return;
    };
    let stage = own.stage(me, &result.placements);
    let earned = asking.progress.record_stage(&Rules::launch(), &stage);
    asking.award(earned, storage::now_ms());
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

#[cfg(test)]
#[path = "achievements_tests.rs"]
mod stage_tests;
