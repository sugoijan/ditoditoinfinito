//! A stage's battle plan: what the room needs of the chart to run the
//! attack ledger, which it cannot read itself. The picker's device
//! computes it once the pick is accepted (the checkpoints every four beats
//! and the chart's safe sections, `ddi_session::battle::attacks`, from the
//! stage's seed, [`seed_for`]) and offers it to the room
//! (`ClientLive::OfferPlan`); the room checks its digest and bounds, keeps
//! it and says its digest to everyone (`Event::BattlePlanSet`). Every other
//! device computes its own from the same chart, rules and seed and compares
//! the digests before it says it is ready to play live; a mismatch is a
//! content mismatch, as a chart digest's is (it sits the stage out).
//!
//! The digest is FNV-1a (64 bits) over a canonical binary form of the plan:
//! it catches two devices that disagree, not a forger (results are
//! self-reported anyway).

use crate::attacks::{Schedule, Section};
use crate::ids::{ChartKey, Fnv64, RoomId, StageId};
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

/// A plan's digest as text: `fnv1a64:` and sixteen hex digits.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PlanDigest(pub String);

impl PlanDigest {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Why a plan was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanProblem {
    /// Its digest is not its contents'.
    Digest,
    UnknownVersion,
    /// More slots, checkpoints or cells than [`BattlePlan`]'s bounds.
    TooLarge,
    /// No note count for each checkpoint, counts that fall, or a last above
    /// [`BattlePlan::MAX_NOTES`] (round RM) (room model
    /// revision 24, [`BattlePlan::notes`]).
    Notes,
    /// Checkpoints or slots not rising, or a section's cells out of order.
    Order,
    /// A shock count the rule does not offer, or a section that does not
    /// hold exactly its plan's count (room model revision 12).
    Shocks,
}

/// The chart's facts the room's ledger runs on (`crate::attacks`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BattlePlan {
    pub version: u32,
    /// The ids it was made under, for the record and the comparison:
    /// `crate::attacks::ATTACKS`'s, the engine's placement's
    /// (`placement-v2`), the power classes' and the match's ruleset.
    pub attack_rules: String,
    pub placement: String,
    pub classes: String,
    pub ruleset: String,
    /// The stage's seed ([`seed_for`]): the sections' draw and the
    /// ledger's ties.
    pub seed: u64,
    /// Every checkpoint's song time, µs (every four beats from the fourth
    /// to four beats past the last note).
    pub checkpoints_us: Vec<i64>,
    pub schedule: Schedule,
    /// The stage's ladder where its zero life steps down (a match's "At
    /// zero life: Step down"): each rung's chart digest, the next easier
    /// first, so that every device proves it has the same charts (the
    /// sections are then placed over every rung at once). ADDITIVE: empty
    /// (left out, and out of the digest) where zero life is out, so a
    /// plan without it is what it was, digest and all.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ladder: Vec<String>,
    /// Where the stage is played under per-stage rules changed during the
    /// match (`state::Match::changes`, 2026-11-13): those rules in a few
    /// plain words (the client's `StageRules::changed_tag`), so that a
    /// device that would play it under the match's own rules (one that
    /// predates the change) disagrees on the digest and sits the stage
    /// out. ADDITIVE: `None` (left out, and out of the digest) for a
    /// stage under the match's rules, whose plan is what it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_rules: Option<String>,
    /// The match's Attacks at once for the stage (`attacks-v3`,
    /// [`crate::AttacksAtOnce::limit`]): the most attacks that may stand
    /// placed against one competitor. `None`: no limit, and for rules
    /// before `attacks-v3`, which never read it. ADDITIVE: left out (and
    /// out of the digest) while `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_once: Option<u32>,
    /// The match's Shocks per attack for the stage (room model revision
    /// 12, [`crate::ShocksPerAttack::count`]): how many shocks each of its
    /// sections holds and an attack has. `None`: eight, as every plan
    /// before the rule. ADDITIVE: left out (and out of the digest) while
    /// `None`, so a plan of eight is what it was, digest and all.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shocks: Option<u32>,
    /// Each checkpoint's notes (room model revision 24, round R24): the
    /// most of the stage's notes a play can have had judged before it,
    /// one count for each of [`BattlePlan::checkpoints_us`], rising:
    /// those whose time is earlier than the checkpoint's by less than
    /// [`NOTES_AHEAD_US`] (a press is judged at most a timing window
    /// before its note), of the stage's chart, or under Charts: Adaptive
    /// of its chart and every rung of its ladder together, a note of two
    /// charts at the same row and lane once (whatever chart a competitor
    /// is on, or steps to, its notes are among them). Holds' heads,
    /// rolls' and lifts count, mines and fakes do not. The room credits
    /// no more judgments to a competitor by a checkpoint than this
    /// ([`crate::attacks::StageBattle::with_notes`]), so that a report of
    /// impossible counts earns no more power than a full accuracy play.
    /// The room refuses a plan offered without it
    /// ([`PlanProblem::Notes`]); a plan stored before (empty: no bound)
    /// reads as it was, its digest its own, as the ladder.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<u32>,
    pub digest: PlanDigest,
}

/// How far past a checkpoint's time a note may lie and still have been
/// judged before it ([`BattlePlan::notes`], `notes-v0`): a second, far
/// beyond the earliest a press is judged (DDI's widest window, Easy
/// timing's W5, is 0.28 s; Normal's 0.21 s; StepMania's rulesets' 0.18 s).
pub const NOTES_AHEAD_US: i64 = 1_000_000;

impl BattlePlan {
    pub const VERSION: u32 = 1;
    /// Bounds a room takes (a song of more than half an hour at 240 BPM
    /// is past them).
    pub const MAX_CHECKPOINTS: usize = 2_048;
    pub const MAX_SLOTS: usize = 2_048;
    pub const MAX_CELLS: usize = 16;
    /// The most notes a plan's last checkpoint may count ([`BattlePlan::
    /// notes`], round RM): every count is at most the last, the counts
    /// never falling, so none is above it. An honest plan's last count is
    /// the stage's notes (under Adaptive every rung's together): half an
    /// hour of sixteenths at 240 BPM is 28,800 notes a chart, five rungs
    /// of it 144,000, far beyond any real song; the ceiling is well above.
    pub const MAX_NOTES: u32 = 262_144;

    /// A plan of these facts, its digest computed.
    pub fn new(
        attack_rules: &str,
        placement: &str,
        classes: &str,
        ruleset: &str,
        seed: u64,
        checkpoints_us: Vec<i64>,
        schedule: Schedule,
    ) -> BattlePlan {
        let mut plan = BattlePlan {
            version: Self::VERSION,
            attack_rules: attack_rules.into(),
            placement: placement.into(),
            classes: classes.into(),
            ruleset: ruleset.into(),
            seed,
            checkpoints_us,
            schedule,
            ladder: Vec::new(),
            stage_rules: None,
            at_once: None,
            shocks: None,
            notes: Vec::new(),
            digest: PlanDigest(String::new()),
        };
        plan.digest = plan.compute_digest();
        plan
    }

    /// The plan with the stage's ladder (each rung's chart digest), its
    /// digest computed again.
    pub fn with_ladder(mut self, ladder: Vec<String>) -> BattlePlan {
        self.ladder = ladder;
        self.digest = self.compute_digest();
        self
    }

    /// The plan with the stage's changed rules named
    /// ([`BattlePlan::stage_rules`]), its digest computed again.
    pub fn with_stage_rules(mut self, rules: Option<String>) -> BattlePlan {
        self.stage_rules = rules;
        self.digest = self.compute_digest();
        self
    }

    /// The plan with the stage's Attacks at once ([`BattlePlan::at_once`]),
    /// its digest computed again.
    pub fn with_at_once(mut self, at_once: Option<u32>) -> BattlePlan {
        self.at_once = at_once;
        self.digest = self.compute_digest();
        self
    }

    /// The plan for attacks of `shocks` shocks ([`BattlePlan::shocks`]:
    /// eight kept as none), its digest computed again.
    pub fn with_shocks(mut self, shocks: u32) -> BattlePlan {
        self.shocks = (shocks != crate::attacks::SHOCKS_BEFORE_THE_RULE).then_some(shocks);
        self.digest = self.compute_digest();
        self
    }

    /// The plan with each checkpoint's notes ([`BattlePlan::notes`]),
    /// its digest computed again.
    pub fn with_notes(mut self, notes: Vec<u32>) -> BattlePlan {
        self.notes = notes;
        self.digest = self.compute_digest();
        self
    }

    /// The shocks an attack of the stage has.
    pub fn shock_count(&self) -> u32 {
        self.shocks.unwrap_or(crate::attacks::SHOCKS_BEFORE_THE_RULE)
    }

    /// The attack rules the ledger runs the stage under: those it names,
    /// with its Attacks at once and its Shocks per attack (`None` for
    /// rules this build does not know).
    pub fn rules(&self) -> Option<crate::attacks::AttackRules> {
        crate::attacks::attack_rules(&self.attack_rules)
            .map(|r| r.with_at_once(self.at_once).with_shocks(self.shock_count()))
    }

    /// The digest of its contents (everything but the digest).
    pub fn compute_digest(&self) -> PlanDigest {
        let mut h = Fnv64::new();
        h.u64(u64::from(self.version));
        for s in [
            &self.attack_rules,
            &self.placement,
            &self.classes,
            &self.ruleset,
        ] {
            h.prefixed(s.as_bytes());
        }
        h.u64(self.seed);
        h.u64(self.checkpoints_us.len() as u64);
        for &c in &self.checkpoints_us {
            h.i64(c);
        }
        h.u64(self.schedule.slots.len() as u64);
        for slot in &self.schedule.slots {
            h.i64(slot.start_us);
            match &slot.section {
                None => h.u64(0),
                Some(Section { cells, clear_us }) => {
                    h.u64(1 + cells.len() as u64);
                    for c in cells {
                        h.i64(c.tick);
                        h.u64(u64::from(c.lane));
                        h.i64(c.at_us);
                    }
                    h.i64(*clear_us);
                }
            }
        }
        // The ladder only where there is one: a plan without it keeps
        // the digest it had.
        if !self.ladder.is_empty() {
            h.u64(0x5354_4550);
            h.u64(self.ladder.len() as u64);
            for d in &self.ladder {
                h.prefixed(d.as_bytes());
            }
        }
        // The stage's changed rules only where there are some, as the
        // ladder.
        if let Some(r) = &self.stage_rules {
            h.u64(0x5255_4c45);
            h.prefixed(r.as_bytes());
        }
        // Attacks at once only where there is a limit, as the ladder.
        if let Some(n) = self.at_once {
            h.u64(0x4f4e_4345);
            h.u64(u64::from(n));
        }
        // Shocks per attack only where it is not eight, as the ladder.
        if let Some(n) = self.shocks {
            h.u64(0x5348_4f43);
            h.u64(u64::from(n));
        }
        // The checkpoints' notes where there are some (every plan since
        // room model revision 24), as the ladder.
        if !self.notes.is_empty() {
            h.u64(0x4e4f_5445);
            h.u64(self.notes.len() as u64);
            for &n in &self.notes {
                h.u64(u64::from(n));
            }
        }
        let mut text = String::from("fnv1a64:");
        let _ = write!(text, "{:016x}", h.0);
        PlanDigest(text)
    }

    /// Whether a room takes it: its digest its own, within the bounds,
    /// everything in order.
    pub fn check(&self) -> Result<(), PlanProblem> {
        if self.version != Self::VERSION {
            return Err(PlanProblem::UnknownVersion);
        }
        if self.checkpoints_us.len() > Self::MAX_CHECKPOINTS
            || self.schedule.slots.len() > Self::MAX_SLOTS
            || [
                &self.attack_rules,
                &self.placement,
                &self.classes,
                &self.ruleset,
            ]
            .iter()
            .any(|s| s.len() > 64)
            || self.stage_rules.as_ref().is_some_and(|r| r.len() > 64)
        {
            return Err(PlanProblem::TooLarge);
        }
        if self.schedule.slots.iter().any(|s| {
            s.section
                .as_ref()
                .is_some_and(|c| c.cells.len() > Self::MAX_CELLS)
        }) {
            return Err(PlanProblem::TooLarge);
        }
        // A count the rule offers, every section holding exactly it (a
        // plan that names none is eight's, taken as it always was).
        if let Some(n) = self.shocks
            && (!crate::ShocksPerAttack::ALL.iter().any(|s| s.count() == n)
                || n == crate::attacks::SHOCKS_BEFORE_THE_RULE
                || self.schedule.slots.iter().any(|s| {
                    s.section
                        .as_ref()
                        .is_some_and(|c| c.cells.len() != n as usize)
                }))
        {
            return Err(PlanProblem::Shocks);
        }
        // A count for every checkpoint, never falling, the last no more
        // than the ceiling (room model revision 24: an offered plan
        // without them is refused; round RM: nor one of `u32::MAX`).
        if self.notes.len() != self.checkpoints_us.len()
            || self.notes.windows(2).any(|w| w[1] < w[0])
            || self.notes.last().is_some_and(|&n| n > Self::MAX_NOTES)
        {
            return Err(PlanProblem::Notes);
        }
        let rising = |v: Vec<i64>| v.windows(2).all(|w| w[1] > w[0]);
        if !rising(self.checkpoints_us.clone())
            || !rising(self.schedule.slots.iter().map(|s| s.start_us).collect())
        {
            return Err(PlanProblem::Order);
        }
        for s in self
            .schedule
            .slots
            .iter()
            .filter_map(|s| s.section.as_ref())
        {
            if s.cells.windows(2).any(|w| w[1].at_us < w[0].at_us)
                || s.cells.iter().any(|c| c.at_us > s.clear_us)
            {
                return Err(PlanProblem::Order);
            }
        }
        if self.compute_digest() != self.digest {
            return Err(PlanProblem::Digest);
        }
        Ok(())
    }
}

/// Who offers a stage's plan, and when. `plan-offers-v1` (room model
/// revision 24, round R24): the picker's device, or an operator's, at
/// once; any other device that prepared the stage (a person present in the
/// room, playing or watching) once the room still has none
/// [`PlanOffers::wait_ms`] after the stage's readiness window opened
/// ([`crate::RoomState::plan_offers_open`]), so that a picker who is away,
/// or whose song failed to load, holds nobody's Loaded up; the first plan
/// the room took stood. A device whose offer was refused for a reason that
/// may pass (too soon, the stage not known yet) offers again
/// [`PlanOffers::again_ms`] later.
///
/// `plan-offers-v2` ([`PLAN_OFFERS_V2`], round RM, 2026-11-30;
/// PROVISIONAL): the same offers and numbers, taken differently by the
/// room's live side alone (`crate::live::server::LiveServer`), since the
/// room cannot check a plan's content and one person's bogus plan made
/// every honest device sit the stage out:
///
/// - the picker's offer, or an operator's (a host, a co-host), stands at
///   once, as before, and replaces any kept offer;
/// - anyone else's is kept, not set, and answered as too soon
///   ([`crate::live::LiveRefusal::OfferTooSoon`]: their device offers
///   again [`PlanOffers::again_ms`] later): one kept a person, their newer
///   offer replacing it, kept in memory only (after a restart the
///   offerers offer again);
/// - a kept offer stands once a second person's device offers the same
///   plan: two people present, neither a bot nor held to watching by the
///   watch-only link (whose offers are never kept);
/// - where nobody else could second it (no other such person present and
///   connected besides the picker and the operators), a lone kept offer
///   stands once the stage's loading grace has run out with no picker's
///   or operator's offer ([`crate::ReadinessPolicy::loading_grace_ms`],
///   [`PlanOffers::wait_ms`] at the least), so that a room of two whose
///   picker never offers still plays;
/// - once a plan stands it stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanOffers {
    pub id: &'static str,
    pub wait_ms: u64,
    pub again_ms: u64,
}

pub const PLAN_OFFERS_V1: PlanOffers = PlanOffers {
    id: "plan-offers-v1",
    wait_ms: 8_000,
    again_ms: 2_000,
};

/// `plan-offers-v2` ([`PlanOffers`]): v1's numbers, offers from anyone
/// but the picker and the operators seconded by a second person.
pub const PLAN_OFFERS_V2: PlanOffers = PlanOffers {
    id: "plan-offers-v2",
    wait_ms: 8_000,
    again_ms: 2_000,
};

/// The rule the room plays ([`PLAN_OFFERS_V2`]).
pub const PLAN_OFFERS: PlanOffers = PLAN_OFFERS_V2;

/// Who makes a stage's plan where the room's authority can (room model
/// revision 25, round SP, `authority-plans-v0`,
/// [`crate::LivePolicy::plans`]): the authority itself, from the room's
/// shared song (the game's `ddi_battle_plan::share`, run by the private
/// server outside the room's object). Once a stage with attacks has
/// content and its song is available, the room's live side asks its host
/// for the plan ([`PlanAsk`], `crate::live::server::LiveOut::asks`) and
/// takes the answer as the authority's
/// (`crate::live::server::LiveServer::answer`): the plan stands, or there
/// is none and the stage's offers open at once under
/// [`PLAN_OFFERS`] exactly as built (`crate::Command::OpenPlanOffers`).
/// While the answer is awaited no member's offer is taken
/// ([`crate::RoomState::awaits_authority_plan`]) and no device offers;
/// every device still computes its own plan and compares its digest
/// (a mismatch is `LiveRefusal::PlanMismatch`, as ever).
///
/// The answer counts only within [`AuthorityPlans::answer_ms`] of the
/// song's availability (the stage's readiness window opening,
/// `crate::RoomState::window_opened`, which the room's state keeps, so a
/// live side restarted meanwhile keeps the deadline; the ask's own time
/// where there is no window) (the live side opens the offers itself at
/// that deadline, on the room's alarm); one later changes nothing. A stage therefore waits on the
/// authority at most `answer_ms` past its song's availability, inside its
/// loading grace (`crate::ReadinessPolicy::loading_grace_ms`, 45 s).
/// PROVISIONAL.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthorityPlans {
    pub id: &'static str,
    /// How long after the stage's song became available (its ask's time
    /// where the room has no window) the room takes the authority's
    /// answer.
    pub answer_ms: u64,
}

/// `authority-plans-v0` ([`AuthorityPlans`]): ten seconds for an answer
/// (a plan at the planner's bounds takes under half a second of the
/// server's time; the rest is room for fetching the song).
pub const AUTHORITY_PLANS_V0: AuthorityPlans = AuthorityPlans {
    id: "authority-plans-v0",
    answer_ms: 10_000,
};

/// The rule a policy names, if this build knows it.
pub fn authority_plans(id: &str) -> Option<AuthorityPlans> {
    (id == AUTHORITY_PLANS_V0.id).then_some(AUTHORITY_PLANS_V0)
}

/// What the room's live side asks its host for ([`AuthorityPlans`]): the
/// plan of `stage`'s content as chosen at `content_at`, from its share,
/// with the stage's seed. The host works out the rules the plan is made
/// under from the room's state as a member's device does (the game's
/// `ddi_battle_plan::PlanRules::for_stage`) and answers through
/// `crate::live::server::LiveServer::answer` with this ask.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanAsk {
    pub stage: StageId,
    pub content_at: crate::ids::Revision,
    pub content: crate::ids::ContentId,
    /// The room's share of the song, where it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub share: Option<String>,
    pub seed: u64,
}

/// The seed of an online stage's battle: from the room, the stage and its
/// chart, so every device knows it and nobody chooses it.
pub fn seed_for(room: &RoomId, stage: StageId, chart: &ChartKey) -> u64 {
    let mut h = Fnv64::new();
    h.prefixed(b"ddi-stage-seed");
    h.prefixed(room.as_str().as_bytes());
    h.u64(stage.0);
    h.prefixed(chart.as_str().as_bytes());
    h.0
}


#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::attacks::{Cell, Slot};

    /// A plan of `n` slots of 2 s, each with a section of eight shocks a
    /// quarter second apart where `room(j)`, checkpoints every 2 s.
    pub(crate) fn plan(n: usize, seed: u64, room: impl Fn(usize) -> bool) -> BattlePlan {
        const S: i64 = 1_000_000;
        let slots = (0..n)
            .map(|j| {
                let start_us = j as i64 * 2 * S;
                Slot {
                    start_us,
                    section: room(j).then(|| {
                        let cells: Vec<Cell> = (0..8)
                            .map(|i| Cell {
                                tick: (j as i64 * 4 * 48) + i * 24,
                                lane: (i % 4) as u8,
                                at_us: start_us + i * S / 4,
                            })
                            .collect();
                        let last = cells.last().unwrap().at_us;
                        Section {
                            clear_us: last + 100_000,
                            cells,
                        }
                    }),
                }
            })
            .collect();
        BattlePlan::new(
            crate::attacks::ATTACKS.id,
            "placement-v2",
            crate::attacks::POWER_CLASSES_V0.id,
            "ddi",
            seed,
            (1..=n as i64).map(|k| k * 2 * S).collect(),
            Schedule { slots },
        )
    }

    /// Each checkpoint's notes for [`plan`]'s: 16 a checkpoint.
    pub(crate) fn notes(n: usize) -> Vec<u32> {
        (1..=n as u32).map(|k| 16 * k).collect()
    }

    #[test]
    fn a_plan_is_checked_by_its_digest_and_bounds() {
        let p = plan(40, 7, |j| j % 3 != 0).with_notes(notes(40));
        assert!(p.digest.as_str().starts_with("fnv1a64:"));
        assert_eq!(p.check(), Ok(()));
        // The same facts, the same digest; another seed, another.
        assert_eq!(plan(40, 7, |j| j % 3 != 0).with_notes(notes(40)).digest, p.digest);
        assert_ne!(plan(40, 8, |j| j % 3 != 0).with_notes(notes(40)).digest, p.digest);
        // A shock moved: the digest no longer its contents'.
        let mut moved = p.clone();
        moved.schedule.slots[1].section.as_mut().unwrap().cells[0].lane = 3;
        assert_eq!(moved.check(), Err(PlanProblem::Digest));
        let mut back = p.clone();
        back.checkpoints_us.swap(0, 1);
        assert_eq!(back.check(), Err(PlanProblem::Order));
        let big = plan(BattlePlan::MAX_SLOTS + 1, 7, |_| false);
        assert_eq!(big.check(), Err(PlanProblem::TooLarge));
        // Read back from JSON, the same plan.
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<BattlePlan>(&text).unwrap(), p);
    }

    /// Room model revision 24: a plan offered without a note count for
    /// each checkpoint, or with counts that fall, is refused; the counts
    /// are in the digest only where there are some, so a plan stored
    /// before reads with the digest it had.
    #[test]
    fn a_plans_notes_are_checked_and_in_its_digest() {
        let bare = plan(40, 7, |j| j % 3 != 0);
        assert_eq!(bare.check(), Err(PlanProblem::Notes));
        assert!(serde_json::to_value(&bare).unwrap().get("notes").is_none());
        let p = bare.clone().with_notes(notes(40));
        assert_ne!(p.digest, bare.digest);
        assert_eq!(bare.clone().with_notes(Vec::new()).digest, bare.digest);
        let short = bare.clone().with_notes(notes(39));
        assert_eq!(short.check(), Err(PlanProblem::Notes));
        let mut falling = notes(40);
        falling[5] = 1;
        assert_eq!(bare.clone().with_notes(falling).check(), Err(PlanProblem::Notes));
        // No count above the ceiling (round RM): a plan cannot carry
        // `u32::MAX`; the ceiling itself is taken.
        let mut huge = notes(40);
        *huge.last_mut().unwrap() = u32::MAX;
        assert_eq!(bare.clone().with_notes(huge).check(), Err(PlanProblem::Notes));
        let mut top = notes(40);
        *top.last_mut().unwrap() = BattlePlan::MAX_NOTES;
        assert!(bare.clone().with_notes(top).check().is_ok());
        let mut over = notes(40);
        *over.last_mut().unwrap() = BattlePlan::MAX_NOTES + 1;
        assert_eq!(bare.clone().with_notes(over).check(), Err(PlanProblem::Notes));
        let mut more = notes(40);
        more[39] += 1;
        assert_ne!(bare.clone().with_notes(more).digest, p.digest);
        let json = serde_json::to_value(&p).unwrap();
        assert_eq!(json["notes"][0], 16);
        let back: BattlePlan = serde_json::from_value(json).unwrap();
        assert_eq!(back.compute_digest(), p.digest);
        assert_eq!(back.check(), Ok(()));
    }

    /// A plan without a ladder keeps the digest it had; one with a ladder
    /// is told apart by it, and its JSON names it.
    #[test]
    fn a_ladder_is_in_the_digest_only_where_there_is_one() {
        let p = plan(40, 7, |j| j % 3 != 0);
        let before = p.digest.clone();
        assert_eq!(p.clone().with_ladder(Vec::new()).digest, before);
        let json = serde_json::to_value(&p).unwrap();
        assert!(json.get("ladder").is_none());
        let laddered = p.clone().with_ladder(vec!["a".into(), "b".into()]);
        assert_ne!(laddered.digest, before);
        assert_ne!(p.clone().with_ladder(vec!["a".into()]).digest, laddered.digest);
        let json = serde_json::to_value(&laddered).unwrap();
        assert_eq!(json["ladder"], serde_json::json!(["a", "b"]));
        let back: BattlePlan = serde_json::from_value(json).unwrap();
        assert_eq!(back.compute_digest(), laddered.digest);
    }

    #[test]
    fn a_stages_changed_rules_are_in_the_digest_only_where_named() {
        let p = plan(40, 7, |j| j % 3 != 0);
        let before = p.digest.clone();
        assert_eq!(p.clone().with_stage_rules(None).digest, before);
        let named = p.clone().with_stage_rules(Some("hard/boos/out".into()));
        assert_ne!(
            named.digest, before,
            "a device under the match's rules disagrees"
        );
        assert_ne!(
            p.clone()
                .with_stage_rules(Some("hard/no-boos/out".into()))
                .digest,
            named.digest
        );
        assert!(named.clone().with_notes(notes(40)).check().is_ok());
        let json = serde_json::to_value(&named).unwrap();
        assert_eq!(json["stage_rules"], "hard/boos/out");
        assert!(
            serde_json::to_value(&p)
                .unwrap()
                .get("stage_rules")
                .is_none()
        );
        let back: BattlePlan = serde_json::from_value(json).unwrap();
        assert_eq!(back.compute_digest(), named.digest);
    }

    /// Digests and seeds are compared across devices and the room: fixed
    /// values, so a change to how they are hashed is seen.
    #[test]
    fn the_digest_and_the_seed_are_these_values() {
        // Under `attacks-v4` (room model revision 20), what stages plan.
        assert_eq!(plan(5, 7, |j| j % 2 == 0).digest.0, "fnv1a64:f1d90d0672ecfeaa");
        // The same plan naming `attacks-v3` (retired): the values these
        // pins had before, so the hashing itself has not moved.
        let mut p = plan(5, 7, |j| j % 2 == 0);
        p.attack_rules = "attacks-v3".into();
        p.digest = p.compute_digest();
        assert_eq!(p.digest.0, "fnv1a64:4bf1bfba625607d9");
        let all = p
            .with_ladder(vec!["a".into(), "bc".into()])
            .with_stage_rules(Some("hard/boos/out".into()))
            .with_at_once(Some(2));
        assert_eq!(all.digest.0, "fnv1a64:95c4efe3d8c7c406");
        let seed = seed_for(&RoomId::new("Room000001"), StageId(3), &ChartKey::new("abc"));
        assert_eq!(seed, 16_395_362_131_259_055_977);
    }

    #[test]
    fn the_seed_is_everyone_s_and_differs_by_stage() {
        let room = RoomId::new("Room000001");
        let chart = ChartKey::new("abc");
        let a = seed_for(&room, StageId(3), &chart);
        assert_eq!(a, seed_for(&room, StageId(3), &chart));
        assert_ne!(a, seed_for(&room, StageId(4), &chart));
        assert_ne!(a, seed_for(&RoomId::new("Room000002"), StageId(3), &chart));
    }
}
