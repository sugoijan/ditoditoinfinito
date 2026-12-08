//! The room's side of live play, sans-IO: what the server's room (and the
//! fake) runs beside the reducer. It reads the room's state, never writes
//! it: what it decides for the room goes back as the authority's commands
//! ([`LiveOut::commands`]: a stage's battle plan, its confirmed result,
//! its song's end), which the host applies through the reducer as its
//! own.
//!
//! [`LiveServer`] keeps what outlives a stage's play (each upcoming
//! stage's battle plan and who said they were ready to play it live:
//! [`LiveDurable`], for the host's storage; since room model revision 25
//! the plans it asked its host for, [`LiveOut::asks`], answered through
//! [`LiveServer::answer`]) and the stage being played,
//! [`LiveStage`]: each competitor's stream, the attack ledger run at
//! deadlines, the settlement and the frames, built once a tick and kept
//! for a reconnect's resume.

use crate::attacks::{
    LEAD_V0, POWER_CLASSES_V0, PowerClasses, Report,
    RosterSeat, SETTLEMENT, Settling, StageBattle, StageRoster,
};
use crate::battle::{Entrant, Run};
use crate::command::Command;
use crate::ids::{Millis, ParticipantId, StageId};
use crate::live::plan::{BattlePlan, PlanAsk, PlanDigest, PlanProblem};
use crate::live::stream::{
    Batch, CheckpointNews, Commitment, Frame, FrameEntry, KeptFrames, LiveReport, Moment, MomentKind,
    StreamEnd,
};
use crate::live::wire;
use crate::live::{ClientLive, LiveRefusal, LiveRules, Pong, ServerLive, room_instant};
use crate::member::Connection;
use crate::phase::Phase;
use crate::state::{RoomState, StagePlay};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// What goes out on the sender's socket alone.
#[derive(Clone, Debug, PartialEq)]
pub enum LiveReply {
    /// JSON text (`ServerLiveEnvelope`).
    Message(ServerLive),
    /// A frame's bytes, as kept (a resume's).
    Frame(Vec<u8>),
}

/// What the room's live side did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveOut {
    /// For the sender's socket alone, in order.
    pub reply: Vec<LiveReply>,
    /// Frames for every socket that said [`ClientLive::Hello`], in order:
    /// the same bytes for all, each beside the frame it encodes (for an
    /// audience hub, `AudienceHub::member_frame_built`, which then need not
    /// read the bytes again).
    pub broadcast: Vec<BuiltFrame>,
    /// The authority's commands for the reducer, in order.
    pub commands: Vec<Command>,
    /// What the host should log (English): a CPU's reports that two
    /// devices computed differently (`crate::live::cpus`), a stage the
    /// authority had no plan for and why.
    pub notes: Vec<String>,
    /// The stages' plans the host is asked to make (room model revision
    /// 25, `crate::live::plan::AuthorityPlans`): each once a stage awaits
    /// one and its song is available; its answer goes to
    /// [`LiveServer::answer`], within the rule's time.
    pub asks: Vec<PlanAsk>,
}

/// A frame built for the members: the frame and its bytes as sent.
#[derive(Clone, Debug, PartialEq)]
pub struct BuiltFrame {
    pub frame: Frame,
    pub bytes: Vec<u8>,
}

impl LiveOut {
    fn refuse(&mut self, refusal: LiveRefusal) {
        self.reply
            .push(LiveReply::Message(ServerLive::Refused { refusal }));
    }
}

/// A member's word that they will play a stage live.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Prepared {
    pub horizon_us: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<PlanDigest>,
}

/// What the host keeps in its storage between a pick and its stage (the
/// room may sleep in between): the plans and who prepared.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveDurable {
    #[serde(with = "crate::ids::pairs")]
    pub plans: BTreeMap<StageId, BattlePlan>,
    #[serde(with = "crate::ids::pairs")]
    pub prepared: BTreeMap<StageId, Vec<(ParticipantId, Prepared)>>,
}

/// One competitor of a stage, as its status stands (a snapshot's).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompetitorStatus {
    pub participant: ParticipantId,
    /// Plays live (said it was prepared, its plan agreed); otherwise a
    /// device that predates live play, ranked from its report alone.
    pub live: bool,
    pub seq: u32,
    pub through_us: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<StreamEnd>,
    pub life_ppm: u32,
    pub combo: u32,
    pub score: i64,
    pub power: u32,
    /// The last step they made on the stage's ladder (a match's "Charts:
    /// Adaptive"), none while on the stage's chart from the start: what a
    /// device that starts following part-way draws them on at once
    /// (revision 11; before it such a device drew them on the stage's
    /// chart until their next step). Additive: left out where none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<StepStatus>,
    /// The rung they started on (room model revision 23: their own chart
    /// under Adaptive, numbered as the plan's `ladder`; 0 the stage's
    /// chart), what a relay folds their first step from (round RFa).
    /// Additive: left out at 0, read as 0 where missing.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub start: u8,
}

fn is_zero(n: &u8) -> bool {
    *n == 0
}

/// A competitor's last step on the stage's ladder, as its stream said it
/// ([`MomentKind::Step`]): the rung stepped to and the one stepped from
/// (numbered as the battle plan's `ladder`, 0 the stage's chart), when it
/// was decided (song ms) and its boundary's tick, from which the rung's
/// notes are theirs. A boundary still ahead is a step pending: until it
/// they are on `from` (a step up plays it to the boundary; a step down
/// has nothing to play until it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepStatus {
    pub rung: u8,
    pub from: u8,
    pub at_ms: i32,
    pub tick: i64,
}

impl StepStatus {
    /// `step` moved on by `moments` (a stream's, in order): the last
    /// step among them, stepped from the rung before it.
    pub fn after(step: Option<StepStatus>, moments: &[Moment]) -> Option<StepStatus> {
        Self::after_from(step, 0, moments)
    }

    /// [`StepStatus::after`] for a competitor who started on rung `start`
    /// (room model revision 23: their own chart under Adaptive): their
    /// first step is from it.
    pub fn after_from(mut step: Option<StepStatus>, start: u8, moments: &[Moment]) -> Option<StepStatus> {
        for m in moments {
            if let MomentKind::Step { rung } = m.kind
                // The same step again (a replay) changes nothing.
                && !step.is_some_and(|s| (s.rung, s.at_ms, s.tick) == (rung, m.at_ms, m.tick))
            {
                step = Some(StepStatus {
                    rung,
                    from: step.map_or(start, |s| s.rung),
                    at_ms: m.at_ms,
                    tick: m.tick,
                });
            }
        }
        step
    }
}

/// A stage as it stands, for a socket that could not resume from the
/// frames kept: the frames from `first_frame` on follow it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveSnapshot {
    pub stage: StageId,
    pub song_zero_at: Millis,
    pub at: Millis,
    pub first_frame: u32,
    pub competitors: Vec<CompetitorStatus>,
    /// Every attack committed so far.
    pub commitments: Vec<Commitment>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<PlanDigest>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settling: Option<Settling>,
}

/// Whether the room takes `plan` for stage `stage` (an offer's, or since
/// revision 25 its authority's): within its bounds and its digest its
/// own, the stage's seed (round RFa: a plan of another seed is not the
/// stage's; every other device's digest would differ, and they would sit
/// it out), rules and classes this build knows, and as many shocks an
/// attack as the stage's rules say ([`RoomState::stage_rules`]).
fn takes(room: &RoomState, stage: StageId, plan: &BattlePlan) -> Result<(), PlanProblem> {
    plan.check()?;
    let content = room
        .stage(stage)
        .and_then(|s| s.content.as_ref())
        .ok_or(PlanProblem::Digest)?;
    if plan.seed != crate::live::plan::seed_for(&room.room, stage, &content.id.chart) {
        return Err(PlanProblem::Digest);
    }
    if plan.rules().is_none() || power_classes(&plan.classes).is_none() {
        return Err(PlanProblem::UnknownVersion);
    }
    // The rules the stage is played under, read as the planner and every
    // device read them for its plan (`RoomState::stage_of`).
    let shocks = room.stage_rules(stage).shocks;
    if plan.shock_count() != shocks.count() {
        return Err(PlanProblem::Shocks);
    }
    Ok(())
}

fn power_classes(id: &str) -> Option<PowerClasses> {
    (id == POWER_CLASSES_V0.id).then_some(POWER_CLASSES_V0)
}

/// The room's live side.
#[derive(Clone, Debug)]
pub struct LiveServer {
    rules: LiveRules,
    plans: BTreeMap<StageId, BattlePlan>,
    prepared: BTreeMap<StageId, BTreeMap<ParticipantId, Prepared>>,
    stage: Option<LiveStage>,
    /// The stage played last, as it ended (for the record and tests).
    last: Option<LiveStage>,
    /// Offers kept, not set (`plan-offers-v2`): memory only.
    kept: BTreeMap<StageId, KeptOffers>,
    /// The plans asked of the host (revision 25): memory only (after a
    /// restart a stage still awaiting one is asked again, its answer due
    /// when it was before, by the room's state).
    asked: BTreeMap<StageId, Asked>,
}

/// A plan asked of the host for a stage's content as chosen at
/// `content_at`, its answer due by `due`; `closed` once answered or past
/// it.
#[derive(Clone, Debug)]
struct Asked {
    content_at: crate::ids::Revision,
    due: Millis,
    closed: bool,
}

/// A stage's plan offers kept until a second person seconds one
/// (`plan-offers-v2`, [`crate::live::plan::PLAN_OFFERS_V2`]): each
/// offerer's latest digest, for the stage's content as it was chosen then
/// (a pick made again forgets them).
#[derive(Clone, Debug)]
struct KeptOffers {
    content_at: crate::ids::Revision,
    by: BTreeMap<ParticipantId, PlanDigest>,
}

/// The stage of `room` being played live, if any: one committed with a
/// song time zero, from its countdown to its song's end.
pub fn live_stage(room: &RoomState) -> Option<(StageId, &StagePlay)> {
    let id = match room.phase {
        Phase::Countdown { stage, .. }
        | Phase::Stage { stage }
        | Phase::SongCompletion { stage } => stage,
        _ => return None,
    };
    let play = room.stage(id)?.play.as_ref()?;
    play.song_zero_at.is_some().then_some((id, play))
}

impl LiveSnapshot {
    /// Stage `stage` with nothing known of it, its frames from
    /// `first_frame` on to follow.
    pub fn empty(stage: StageId, at: Millis, first_frame: u32) -> Self {
        Self {
            stage,
            song_zero_at: Millis(0),
            at,
            first_frame,
            competitors: Vec::new(),
            commitments: Vec::new(),
            plan: None,
            settling: None,
        }
    }
}

impl LiveServer {
    pub fn new(rules: LiveRules) -> Self {
        Self {
            rules,
            plans: BTreeMap::new(),
            prepared: BTreeMap::new(),
            stage: None,
            last: None,
            kept: BTreeMap::new(),
            asked: BTreeMap::new(),
        }
    }

    /// From what the host kept.
    pub fn restore(rules: LiveRules, durable: LiveDurable) -> Self {
        Self {
            rules,
            plans: durable.plans,
            prepared: durable
                .prepared
                .into_iter()
                .map(|(s, v)| (s, v.into_iter().collect()))
                .collect(),
            stage: None,
            last: None,
            kept: BTreeMap::new(),
            asked: BTreeMap::new(),
        }
    }

    /// What the host keeps (after every live message that changed it).
    pub fn durable(&self) -> LiveDurable {
        LiveDurable {
            plans: self.plans.clone(),
            prepared: self
                .prepared
                .iter()
                .map(|(s, m)| (*s, m.iter().map(|(p, x)| (*p, x.clone())).collect()))
                .collect(),
        }
    }

    pub fn rules(&self) -> LiveRules {
        self.rules
    }

    /// The stage being played, if any.
    pub fn stage(&self) -> Option<&LiveStage> {
        self.stage.as_ref()
    }

    /// The stage played before, as it ended.
    pub fn last_stage(&self) -> Option<&LiveStage> {
        self.last.as_ref()
    }

    /// The stage being played, else the one before.
    pub fn stage_or_last(&self) -> Option<&LiveStage> {
        self.stage.as_ref().or(self.last.as_ref())
    }

    pub fn plan(&self, stage: StageId) -> Option<&BattlePlan> {
        self.plans.get(&stage)
    }

    /// When the host should call [`LiveServer::tick`] next (its alarm):
    /// the stage's next tick, or a plan's answer falling due.
    pub fn next_wake(&self) -> Option<Millis> {
        let due = self.asked.values().filter(|a| !a.closed).map(|a| a.due).min();
        match (self.stage.as_ref().map(|s| s.next_tick), due) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// Whether the host's answer for `stage` is awaited (an ask out, not
    /// yet answered nor due).
    pub fn awaits_answer(&self, stage: StageId) -> bool {
        self.asked.get(&stage).is_some_and(|a| !a.closed)
    }

    /// The host's answer to `ask` at `now` (room model revision 25,
    /// `crate::live::plan::AuthorityPlans`): the plan it made, or why it
    /// has none. Taken only while the ask is out, for the content it was
    /// made for, within the rule's time; a plan the room would not take
    /// from a member either is none. A plan stands as an operator's offer
    /// does (`Command::SetBattlePlan`); none opens the stage's offers
    /// (`Command::OpenPlanOffers`). Anything else (late, for content
    /// chosen again, answered already) changes nothing.
    pub fn answer(
        &mut self,
        room: &RoomState,
        ask: &PlanAsk,
        plan: Result<BattlePlan, String>,
        now: Millis,
    ) -> LiveOut {
        let mut out = LiveOut::default();
        let stage = ask.stage;
        let Some(a) = self.asked.get_mut(&stage) else {
            return out;
        };
        if a.closed || a.content_at != ask.content_at || now > a.due || !room.awaits_authority_plan(stage) {
            return out;
        }
        a.closed = true;
        let taken = plan.and_then(|p| match takes(room, stage, &p) {
            Ok(()) => Ok(p),
            Err(problem) => Err(format!("its plan is not one the room takes ({problem:?})")),
        });
        match taken {
            Ok(plan) => self.stand(stage, plan, &mut out),
            Err(why) => {
                out.notes.push(format!("stage {}: the authority has no plan: {why}", stage.0));
                out.commands.push(Command::OpenPlanOffers { stage });
            }
        }
        out
    }

    /// The plans to ask of the host now, and those past their time
    /// (revision 25): a stage that awaits the authority's plan and whose
    /// song is available is asked once for its content; once its answer
    /// is due unanswered its offers open.
    fn ask_plans(&mut self, room: &RoomState, now: Millis, out: &mut LiveOut) {
        let Some(rule) = room.policy.live.as_ref().and_then(|l| l.authority_plans()) else {
            self.asked.clear();
            return;
        };
        self.asked.retain(|id, a| {
            room.stage(*id)
                .is_some_and(|s| s.content_changed_at == a.content_at)
                && room.awaits_authority_plan(*id)
        });
        let stages = room
            .current
            .iter()
            .flat_map(|m| m.stages.iter())
            .chain(room.playlist.iter());
        for s in stages {
            if !room.awaits_authority_plan(s.id) {
                continue;
            }
            let Some(content) = s.content.as_ref().filter(|c| c.status == crate::ContentStatus::Available)
            else {
                continue;
            };
            match self.asked.get_mut(&s.id) {
                // Due `answer_ms` past the song's availability, which the
                // room's state keeps (its window opened then), so that a
                // live side that lost its asks (a restart) keeps their
                // deadline rather than giving them a fresh one; already
                // past it, the offers open at once.
                None if room
                    .window_opened(s.id)
                    .is_some_and(|o| now >= o.after(rule.answer_ms)) =>
                {
                    self.asked.insert(
                        s.id,
                        Asked { content_at: s.content_changed_at, due: now, closed: true },
                    );
                    out.notes.push(format!("stage {}: the authority's plan came too late", s.id.0));
                    out.commands.push(Command::OpenPlanOffers { stage: s.id });
                }
                None => {
                    let from = room.window_opened(s.id).map_or(now, |o| o.min(now));
                    out.asks.push(PlanAsk {
                        stage: s.id,
                        content_at: s.content_changed_at,
                        content: content.id.clone(),
                        share: content.share.clone(),
                        seed: crate::live::plan::seed_for(&room.room, s.id, &content.id.chart),
                    });
                    self.asked.insert(
                        s.id,
                        Asked {
                            content_at: s.content_changed_at,
                            due: from.after(rule.answer_ms),
                            closed: false,
                        },
                    );
                }
                Some(a) if !a.closed && now >= a.due => {
                    a.closed = true;
                    out.notes.push(format!("stage {}: the authority's plan came too late", s.id.0));
                    out.commands.push(Command::OpenPlanOffers { stage: s.id });
                }
                Some(_) => {}
            }
        }
    }

    /// A live text message from member `from` at room time `now`.
    pub fn receive(
        &mut self,
        room: &RoomState,
        from: ParticipantId,
        msg: ClientLive,
        now: Millis,
    ) -> LiveOut {
        let mut out = LiveOut::default();
        match msg {
            // The audience's (`crate::audience::AudienceHub::set_open`).
            // Who has what is the room's sockets' (`crate::live::have`).
            ClientLive::Hello { .. } | ClientLive::Audience { .. } | ClientLive::Have { .. } => {}
            ClientLive::Ping(p) => out
                .reply
                .push(LiveReply::Message(ServerLive::Pong(Pong::answer(p, now.0)))),
            ClientLive::Prepared {
                stage,
                horizon_us,
                plan,
            } => {
                let Some(s) = room.stage(stage) else {
                    out.refuse(LiveRefusal::UnknownStage { stage });
                    return out;
                };
                if let Some(play) = &s.play
                    && (play.lineup.contains(&from) || room.late_entry_open(from, stage, now).is_err())
                {
                    // Too late to change a lead: the stage started. (One
                    // counted out of it who may still enter it late is
                    // heard, round P1b.)
                    return out;
                }
                if let Some(room_plan) = s.content.as_ref().and_then(|c| c.battle.clone())
                    && plan.as_ref() != Some(&room_plan)
                {
                    out.refuse(LiveRefusal::PlanMismatch {
                        stage,
                        room: room_plan,
                        yours: plan,
                    });
                    self.prepared.entry(stage).or_default().remove(&from);
                    return out;
                }
                self.prepared.entry(stage).or_default().insert(
                    from,
                    Prepared {
                        horizon_us: horizon_us.clamp(0, LEAD_V0.horizon_cap_us()),
                        plan,
                    },
                );
            }
            ClientLive::OfferPlan { stage, plan } => {
                self.offer(room, from, stage, *plan, now, &mut out);
            }
            ClientLive::Resume { stage, after } => match self.stage.as_mut() {
                // At a bounded rate (round RFa): past it, passed over.
                Some(s) if s.id == stage => {
                    if s.may_resume(from, now) {
                        out.reply.extend(s.resume(after, now));
                    }
                }
                _ => out.refuse(LiveRefusal::UnknownStage { stage }),
            },
            ClientLive::CpuRuns { stage, runs } => match self.stage.as_mut() {
                Some(s) if s.id == stage && runs.len() <= crate::live::cpus::ONLINE_CPUS_V0.max_entries => {
                    for r in runs {
                        s.cpu_run(room, from, r.cpu, r.run, r.detail, &mut out);
                    }
                }
                _ => {
                    // The stage's streams are gone (the room moved on long
                    // since): its runs are passed over.
                }
            },
        }
        out
    }

    fn offer(
        &mut self,
        room: &RoomState,
        from: ParticipantId,
        stage: StageId,
        plan: BattlePlan,
        now: Millis,
        out: &mut LiveOut,
    ) {
        let Some(s) = room.stage(stage).filter(|s| s.play.is_none()) else {
            out.refuse(LiveRefusal::UnknownStage { stage });
            return;
        };
        let Some(content) = &s.content else {
            out.refuse(LiveRefusal::UnknownStage { stage });
            return;
        };
        // The authority makes it (revision 25): nobody's offer is taken
        // until it said it has none.
        if room.awaits_authority_plan(stage) {
            out.refuse(LiveRefusal::OfferTooSoon { stage });
            return;
        }
        // Who may offer is the device's reading too
        // (`RoomState::may_offer_plan`): the picker's or an operator's
        // stands at once.
        let may = room.plan_offer_stands(from);
        // Anyone present once the offers are open to everyone (revision
        // 24, `plan-offers-v1`): a picker away, or whose song failed to
        // load, holds nobody's Loaded up for long; their offer is kept
        // until a second person seconds it (`plan-offers-v2`).
        if !may {
            if !room.member(from).is_some_and(|m| m.present_person()) {
                out.refuse(LiveRefusal::NotPicker { stage });
                return;
            }
            if !room.plan_offers_open(stage, now) {
                out.refuse(LiveRefusal::OfferTooSoon { stage });
                return;
            }
        }
        if let Err(problem) = takes(room, stage, &plan) {
            out.refuse(LiveRefusal::BadPlan { stage, problem });
            return;
        }
        if let Some(have) = &content.battle {
            if *have != plan.digest {
                out.refuse(LiveRefusal::PlanSet {
                    stage,
                    digest: have.clone(),
                });
            }
            return;
        }
        let digest = plan.digest.clone();
        // Not the picker's nor an operator's (`plan-offers-v2`): kept, and
        // answered as too soon (today's clients offer again), until a
        // second person's device seconds it.
        if !may && !self.seconded(room, from, stage, s.content_changed_at, &digest, now) {
            out.refuse(LiveRefusal::OfferTooSoon { stage });
            return;
        }
        self.stand(stage, plan, out);
    }

    /// `plan` stands as stage `stage`'s battle plan, an offer's or the
    /// authority's answer: any offer kept for the stage let go, words
    /// already said against another plan no longer counting, and the
    /// room told (`Command::SetBattlePlan`).
    fn stand(&mut self, stage: StageId, plan: BattlePlan, out: &mut LiveOut) {
        let digest = plan.digest.clone();
        self.kept.remove(&stage);
        self.plans.insert(stage, plan);
        if let Some(p) = self.prepared.get_mut(&stage) {
            p.retain(|_, x| x.plan.as_ref() == Some(&digest));
        }
        out.commands.push(Command::SetBattlePlan { stage, digest });
    }

    /// `from`'s offer of `digest` for `stage` (whose content was chosen
    /// at `content_at`) kept (`plan-offers-v2`): whether it stands now, a
    /// second person having offered the same plan, or nobody else being
    /// there to second it once the stage's loading grace has run out.
    fn seconded(
        &mut self,
        room: &RoomState,
        from: ParticipantId,
        stage: StageId,
        content_at: crate::ids::Revision,
        digest: &PlanDigest,
        now: Millis,
    ) -> bool {
        // Only stages still being prepared, on the content they were
        // offered for.
        self.kept.retain(|s, k| {
            room.stage(*s)
                .is_some_and(|st| st.play.is_none() && st.content_changed_at == k.content_at)
        });
        let seconds = |id: ParticipantId| room.seconds_plans(id);
        if !seconds(from) {
            return false;
        }
        let kept = self.kept.entry(stage).or_insert_with(|| KeptOffers {
            content_at,
            by: BTreeMap::new(),
        });
        kept.by.insert(from, digest.clone());
        if kept
            .by
            .iter()
            .any(|(p, d)| *p != from && d == digest && seconds(*p))
        {
            return true;
        }
        let grace = room
            .policy
            .readiness
            .loading_grace_ms
            .max(crate::live::plan::PLAN_OFFERS.wait_ms);
        let over = room
            .window_opened(stage)
            .is_some_and(|at| now >= at.after(grace));
        over && !room
            .members
            .values()
            .any(|m| m.id != from && seconds(m.id) && m.connection.holds_place())
    }

    /// A binary message from member `from`.
    pub fn receive_binary(
        &mut self,
        room: &RoomState,
        from: ParticipantId,
        bytes: &[u8],
        // A batch's judged time is taken no further than the room's song
        // time at `now` allows (`LiveRules::ahead_us`).
        now: Millis,
    ) -> LiveOut {
        let mut out = LiveOut::default();
        let stage = self.stage.as_ref().map_or(StageId(0), |s| s.id);
        match wire::decode(bytes) {
            Ok(wire::Binary::Batch(b)) => match self.stage.as_mut() {
                Some(s) if s.id == b.stage => {
                    let ends = b.end.is_some();
                    match s.accept(from, b, now) {
                        // A stream's end may decide the stage: at once, so
                        // the decision comes before the run the same
                        // device reports next.
                        Ok(()) if ends => s.decide(room, &mut out),
                        Ok(()) => {}
                        Err(r) => out.refuse(r),
                    }
                }
                _ => out.refuse(LiveRefusal::UnknownStage { stage: b.stage }),
            },
            Ok(wire::Binary::Cpus(n)) => match self.stage.as_mut() {
                Some(s) if s.id == n.stage => match s.accept_cpus(room, from, n, &mut out) {
                    Ok(true) => s.decide(room, &mut out),
                    Ok(false) => {}
                    Err(r) => out.refuse(r),
                },
                // A device that computed on after the room moved on (its
                // play's last step): passed over, never refused (a refusal
                // of the stage would tell it the room lost it).
                _ => {}
            },
            Ok(wire::Binary::Frame(_)) | Err(_) => out.refuse(LiveRefusal::BadBatch { stage }),
        }
        out
    }

    /// Time passes (the host's alarm, and after every change of the room):
    /// the stage being played follows the room's, and runs what is due.
    pub fn tick(&mut self, room: &RoomState, now: Millis) -> LiveOut {
        self.sync(room, now);
        let mut out = LiveOut::default();
        self.ask_plans(room, now, &mut out);
        if let Some(s) = self.stage.as_mut() {
            s.tick(room, now, &mut out);
        }
        out
    }

    /// How long a stage's streams are still taken and sent after the room
    /// moved on (its last reports settled it before the last batches came).
    pub const LINGER_MS: u64 = 10_000;

    fn sync(&mut self, room: &RoomState, now: Millis) {
        let current = live_stage(room);
        match (current, &mut self.stage) {
            (Some((id, play)), Some(s)) if s.id == id => {
                // A late entry (round P1b): the lineup grew since.
                if play.lineup.len() > s.comps.len() {
                    s.admit(room, play, self.prepared.get(&id), self.plans.get(&id));
                }
            }
            (Some((id, play)), old) => {
                if let Some(old) = old.take() {
                    self.last = Some(old);
                }
                self.stage = Some(LiveStage::new(
                    room,
                    id,
                    play,
                    self.rules,
                    self.plans.get(&id),
                    self.prepared.get(&id),
                ));
            }
            (None, Some(s)) => {
                // The room moved on: the last batches still go out, for a
                // while; a canceled start's stage goes at once.
                let canceled = room.stage(s.id).is_none_or(|st| st.play.is_none());
                let left = *s.left_at.get_or_insert(now);
                let done = s.comps.values().all(|c| c.end.is_some()) && s.pending.is_empty();
                if canceled || done || now.0 >= left.0 + Self::LINGER_MS {
                    self.last = self.stage.take();
                }
            }
            (None, None) => {}
        }
        let playing = self.stage.as_ref().map(|s| s.id);
        let keep = |id: &StageId| {
            Some(*id) == playing || room.stage(*id).is_some_and(|s| s.play.is_none())
        };
        self.plans.retain(|id, _| keep(id));
        self.prepared.retain(|id, _| keep(id));
    }
}

#[derive(Clone, Debug)]
struct Comp {
    /// A CPU of the match (`crate::live::cpus`): its reports come from
    /// the devices that compute it.
    cpu: bool,
    live: bool,
    seq: u32,
    through_us: i64,
    streamed: bool,
    end: Option<StreamEnd>,
    last: Option<Moment>,
    /// Reports not run yet, by checkpoint.
    reports: BTreeMap<u32, LiveReport>,
    /// The highest checkpoint it reported.
    reported: Option<u32>,
    /// Life as last reported (millionths).
    life_ppm: u32,
    /// Its score as last reported (`Report::score`).
    score: i64,
    /// The rung its stream last said it stepped to (a match's "Charts:
    /// Adaptive"; 0 the stage's chart).
    steps: u8,
    /// Its last step, for a snapshot ([`CompetitorStatus::step`]).
    step: Option<StepStatus>,
    /// The rung it started on (room model revision 23: its own chart
    /// under Adaptive, found on the plan's ladder; 0 the stage's chart,
    /// and where the room has no plan to find it on).
    start: u8,
    /// When it failed (song µs: its life out on the easiest chart under
    /// Charts: Adaptive's Play on, room model revision 15), from its
    /// stream's [`MomentKind::Failed`] or a CPU's report saying it out
    /// while its stream goes on: out for the battle, still playing.
    failed_us: Option<i64>,
}

/// The earlier of two times, either of which may be unknown.
fn earliest(a: Option<i64>, b: Option<i64>) -> Option<i64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

impl Comp {
    fn out_at_us(&self) -> Option<i64> {
        match self.end {
            Some(StreamEnd::Out { at_us }) => Some(at_us),
            Some(e) if e.forfeit() => Some(self.through_us.max(0)),
            _ => None,
        }
    }

    /// Its report at checkpoint `k`: every report it sent up to `k` (late
    /// ones from before, the ledger counting their judgments now), or
    /// none sent (late, or ended): nothing judged, its life and score as
    /// last known.
    fn report_for(&mut self, k: u32, participant: ParticipantId) -> Report {
        let rest = match k.checked_add(1) {
            Some(after) => self.reports.split_off(&after),
            None => BTreeMap::new(),
        };
        let mut merged: Option<LiveReport> = None;
        for r in std::mem::replace(&mut self.reports, rest).into_values() {
            merged = Some(match merged {
                None => r,
                Some(mut m) => {
                    m.judged.extend(r.judged);
                    m.life_ppm = r.life_ppm;
                    m.score = r.score;
                    m.out_at_us = earliest(m.out_at_us, r.out_at_us);
                    m.targeting = r.targeting.or(m.targeting);
                    m.k = r.k;
                    m
                }
            });
        }
        let ended = self.out_at_us();
        let mut report = match merged {
            Some(r) => r.into_report(participant),
            None => Report {
                participant,
                judged: Vec::new(),
                life_ppm: self.life_ppm,
                out_at_us: None,
                targeting: None,
                score: self.score,
            },
        };
        report.out_at_us = earliest(report.out_at_us, ended);
        self.life_ppm = report.life_ppm;
        self.score = report.score;
        report
    }
}

/// One stage played live.
#[derive(Clone, Debug)]
pub struct LiveStage {
    id: StageId,
    rules: LiveRules,
    /// Its rules play on at zero life on the easiest chart (Charts:
    /// Adaptive's Play on, room model revision 15): a competitor out by
    /// their reports while their stream goes on is failed
    /// ([`Comp::failed_us`]), and the stage is confirmed only once every
    /// failed competitor's stream ended (their scores final).
    plays_on: bool,
    song_zero_at: Millis,
    comps: BTreeMap<ParticipantId, Comp>,
    ledger: Option<StageBattle>,
    plan: Option<PlanDigest>,
    /// The rungs of the plan's ladder, where the stage has a plan (a
    /// stream's steps are to one of them, or back to its chart).
    ladder: Option<usize>,
    /// Every competitor plays live: the room may decide the stage early.
    early: bool,
    decided: bool,
    song_end_sent: bool,
    settling: Option<Settling>,
    settling_sent: Option<Settling>,
    commitments: Vec<Commitment>,
    // The next frame's makings.
    pending: BTreeMap<ParticipantId, FrameEntry>,
    pending_commitments: Vec<Commitment>,
    pending_checkpoints: Vec<CheckpointNews>,
    next_n: u32,
    kept: KeptFrames,
    next_tick: Millis,
    /// When the room moved on from it.
    left_at: Option<Millis>,
    /// The CPUs' reports taken, by CPU and checkpoint: the first's digest
    /// (`crate::live::cpus::report_digest`), what a later one is told
    /// equal or not by; their ends and runs as first taken.
    cpu_reports: BTreeMap<(ParticipantId, u32), u64>,
    cpu_ends: BTreeMap<ParticipantId, StreamEnd>,
    cpu_runs: BTreeMap<ParticipantId, crate::battle::ReportedRun>,
    /// Reports, ends and runs of a CPU a device sent that differ from
    /// the first taken (counted; the first kept).
    cpu_mismatches: u32,
    /// CPU messages taken, and the reports in them (duplicates included).
    cpu_messages: u32,
    cpu_reports_seen: u32,
    /// Each member's resumes answered in the window that began at its
    /// time ([`LiveRules::resumes_each`]).
    resumes: BTreeMap<ParticipantId, (Millis, usize)>,
}

/// Whether the room takes stage `stage`'s CPUs' news and runs from
/// member `from` (round RFa: from anyone present, the first kept, so a
/// watcher could end every CPU at song zero): a person of its lineup, or
/// one `cpu-reporters-v0` names ([`crate::live::cpus::sends_for_cpus`],
/// what every device reads from the room's state to decide whether it
/// sends).
fn reports_for_cpus(room: &RoomState, stage: StageId, from: ParticipantId) -> bool {
    let Some(play) = room.stage(stage).and_then(|s| s.play.as_ref()) else {
        return false;
    };
    let person = room.member(from).is_some_and(|m| m.present_person());
    person && (play.lineup.contains(&from) || crate::live::cpus::sends_for_cpus(room, stage, from))
}

/// The most steps a batch may say for each chart of the stage's ladder
/// (round RFa): more than a whole play makes (under `adaptive-v5` at most
/// five a chart: down from it twice before it closes, up from it once
/// more than it is come back to). A stage without a plan cannot tell its
/// ladder: [`STEPS_WITHOUT_A_PLAN`].
pub const STEPS_PER_RUNG: usize = 8;

/// The most steps a batch may say where the room has no plan to read the
/// ladder from (round RFa): a step takes seconds (an early step up four
/// bars, a step down life lost after the breather before it), and a
/// batch is a tenth of a second (512 moments at most after a stall).
pub const STEPS_WITHOUT_A_PLAN: usize = 64;

/// Whether a batch's moments are ones a play could send (round RFa: the
/// room relayed them verbatim to every device and the audience): life
/// within a full gauge, steps to a rung of the plan's ladder (`ladder`,
/// where the room has a plan) and no more of them than a play makes.
fn sane_moments(moments: &[Moment], ladder: Option<usize>) -> bool {
    let most = ladder.map_or(STEPS_WITHOUT_A_PLAN, |n| STEPS_PER_RUNG * (n + 1));
    let mut steps = 0usize;
    for m in moments {
        if m.life_ppm > crate::battle::FULL_LIFE_PPM {
            return false;
        }
        if let MomentKind::Step { rung } = m.kind {
            steps += 1;
            if steps > most || ladder.is_some_and(|n| usize::from(rung) > n) {
                return false;
            }
        }
    }
    true
}

/// The rung of stage `stage`'s ladder `p` starts on (room model revision
/// 23): their own chart ([`RoomState::start_of`]) where the plan's ladder
/// names it, else 0 (the stage's chart; a room with no plan cannot tell).
fn start_rung(room: &RoomState, stage: StageId, p: ParticipantId, plan: Option<&BattlePlan>) -> u8 {
    let Some(own) = room.start_of(stage, p) else {
        return 0;
    };
    plan.and_then(|plan| plan.ladder.iter().position(|d| d == own.as_str()))
        .and_then(|i| u8::try_from(i + 1).ok())
        .unwrap_or(0)
}

impl LiveStage {
    fn new(
        room: &RoomState,
        id: StageId,
        play: &StagePlay,
        rules: LiveRules,
        plan: Option<&BattlePlan>,
        prepared: Option<&BTreeMap<ParticipantId, Prepared>>,
    ) -> LiveStage {
        let m = room.current.as_ref();
        let attacks = m.is_some_and(|m| m.rules_for(id).attacks());
        let room_plan = room
            .stage(id)
            .and_then(|s| s.content.as_ref())
            .and_then(|c| c.battle.clone());
        let plan = plan.filter(|p| attacks && room_plan.as_ref() == Some(&p.digest));
        let prepared_ok = |p: &ParticipantId| {
            prepared.and_then(|m| m.get(p)).filter(|x| match plan {
                Some(plan) => x.plan.as_ref() == Some(&plan.digest),
                None => true,
            })
        };
        // A CPU plays live: the devices that compute it report for it
        // (`crate::live::cpus`).
        let is_cpu = |p: &ParticipantId| room.member(*p).is_some_and(|m| m.is_cpu());
        let comps: BTreeMap<ParticipantId, Comp> = play
            .lineup
            .iter()
            .map(|p| {
                (
                    *p,
                    Comp {
                        cpu: is_cpu(p),
                        live: is_cpu(p) || prepared_ok(p).is_some(),
                        seq: 0,
                        through_us: i64::MIN,
                        streamed: false,
                        end: None,
                        last: None,
                        reports: BTreeMap::new(),
                        reported: None,
                        life_ppm: 1_000_000,
                        score: 0,
                        steps: start_rung(room, id, *p, plan),
                        step: None,
                        start: start_rung(room, id, *p, plan),
                        failed_us: None,
                    },
                )
            })
            .collect();
        let ledger = plan.and_then(|plan| {
            let seats = play
                .lineup
                .iter()
                .filter_map(|p| {
                    // A CPU's lead from the room's horizon for CPUs, the
                    // same on every device.
                    let horizon_us = if is_cpu(p) {
                        crate::live::cpus::ONLINE_CPUS_V0.horizon_us
                    } else {
                        prepared_ok(p)?.horizon_us
                    };
                    Some(RosterSeat {
                        participant: *p,
                        targeting: room.member(*p).map(|m| m.targeting()).unwrap_or_default(),
                        lead_us: rules.lead_us(horizon_us),
                    })
                })
                .collect();
            Some(StageBattle::new(
                plan.rules()?,
                power_classes(&plan.classes)?,
                m.map_or(crate::rules::MatchRules::DEFAULT_RULESET, |m| {
                    m.rules.ruleset_id()
                }),
                plan.checkpoints_us.clone(),
                StageRoster {
                    seats,
                    seed: plan.seed,
                },
                plan.schedule.clone(),
            )
            // No more judgments credited than the charts have notes by
            // each checkpoint (revision 24; a plan stored before: none).
            .with_notes(plan.notes.clone()))
        });
        LiveStage {
            id,
            rules,
            plays_on: m.is_some_and(|m| m.rules_for(id).plays_on_failed()),
            song_zero_at: play.song_zero_at.unwrap_or(play.start_at),
            early: comps.values().all(|c| c.live),
            comps,
            ledger,
            plan: plan.map(|p| p.digest.clone()),
            ladder: plan.map(|p| p.ladder.len()),
            decided: false,
            song_end_sent: false,
            settling: None,
            settling_sent: None,
            commitments: Vec::new(),
            pending: BTreeMap::new(),
            pending_commitments: Vec::new(),
            pending_checkpoints: Vec::new(),
            next_n: 1,
            kept: KeptFrames::new(rules.resync_window as usize),
            next_tick: Millis(0),
            left_at: None,
            cpu_reports: BTreeMap::new(),
            cpu_ends: BTreeMap::new(),
            cpu_runs: BTreeMap::new(),
            cpu_mismatches: 0,
            resumes: BTreeMap::new(),
            cpu_messages: 0,
            cpu_reports_seen: 0,
        }
    }

    /// Competitors of `play`'s lineup not streamed yet: those who entered
    /// the stage late (round P1b, `Event::EnteredLate`), each a stream
    /// from now, seated in the ledger from now (no power, nothing against
    /// them placed before) where it ready to play live with the room's
    /// plan; the plan's seed and digest unchanged.
    fn admit(
        &mut self,
        room: &RoomState,
        play: &StagePlay,
        prepared: Option<&BTreeMap<ParticipantId, Prepared>>,
        full_plan: Option<&BattlePlan>,
    ) {
        let plan = self.plan.clone();
        let full_plan = full_plan.filter(|p| plan.as_ref() == Some(&p.digest));
        for p in play.lineup.iter().copied() {
            if self.comps.contains_key(&p) {
                continue;
            }
            let ready = prepared.and_then(|m| m.get(&p)).filter(|x| match &plan {
                Some(plan) => x.plan.as_ref() == Some(plan),
                None => true,
            });
            let cpu = room.member(p).is_some_and(|m| m.is_cpu());
            self.comps.insert(
                p,
                Comp {
                    cpu,
                    live: cpu || ready.is_some(),
                    seq: 0,
                    through_us: i64::MIN,
                    streamed: false,
                    end: None,
                    last: None,
                    reports: BTreeMap::new(),
                    reported: None,
                    life_ppm: 1_000_000,
                    score: 0,
                    steps: start_rung(room, self.id, p, full_plan),
                    step: None,
                    start: start_rung(room, self.id, p, full_plan),
                    failed_us: None,
                },
            );
            if let (Some(ledger), Some(ready)) = (self.ledger.as_mut(), ready) {
                ledger.seat_late(&RosterSeat {
                    participant: p,
                    targeting: room.member(p).map(|m| m.targeting()).unwrap_or_default(),
                    lead_us: self.rules.lead_us(ready.horizon_us),
                });
            }
        }
        self.early = self.comps.values().all(|c| c.live);
    }

    /// Reports, ends and runs of a CPU that a device sent differently
    /// from the first taken (`crate::live::cpus`: the first is kept).
    pub fn cpu_mismatches(&self) -> u32 {
        self.cpu_mismatches
    }

    /// CPU messages taken so far, and the reports they carried (equal
    /// ones from several devices each counted).
    pub fn cpu_traffic(&self) -> (u32, u32) {
        (self.cpu_messages, self.cpu_reports_seen)
    }

    /// A device's news of the stage's CPUs (`crate::live::cpus`): each
    /// CPU's reports, the first of each checkpoint taken (counted at its
    /// checkpoint, or at the next one where it came after its deadline,
    /// as a person's late report), a later one compared; its end, the
    /// first taken. From a person of the stage's lineup, or a watcher
    /// `cpu-reporters-v0` names ([`reports_for_cpus`]), never for anyone
    /// but a CPU of the stage. Whether a CPU's stream
    /// ended with it (the stage may be decided).
    pub fn accept_cpus(
        &mut self,
        room: &RoomState,
        from: ParticipantId,
        n: crate::live::cpus::CpuNews,
        out: &mut LiveOut,
    ) -> Result<bool, LiveRefusal> {
        let stage = self.id;
        let rules = crate::live::cpus::ONLINE_CPUS_V0;
        if !reports_for_cpus(room, stage, from) {
            return Err(LiveRefusal::NotInLineup { stage });
        }
        if n.entries.len() > rules.max_entries
            || n.entries.iter().map(|e| e.reports.len()).sum::<usize>() > rules.max_reports
            || n.entries.iter().any(|e| {
                e.reports
                    .iter()
                    .any(|r| r.judged.len() > self.rules.max_report_judged)
            })
        {
            return Err(LiveRefusal::BadBatch { stage });
        }
        self.cpu_messages += 1;
        let checkpoints = self.ledger.as_ref().map_or(0, |l| l.checkpoints_us().len());
        let mut ended = false;
        for e in n.entries {
            let Some(c) = self.comps.get_mut(&e.cpu).filter(|c| c.cpu && c.live) else {
                continue;
            };
            c.streamed = true;
            c.through_us = c.through_us.max(e.through_us);
            for r in e.reports {
                self.cpu_reports_seen += 1;
                let digest = crate::live::cpus::report_digest(&r);
                match self.cpu_reports.get(&(e.cpu, r.k)) {
                    Some(d) if *d == digest => {}
                    Some(_) => {
                        self.cpu_mismatches += 1;
                        out.notes.push(format!(
                            "live: stage {}: CPU {} checkpoint {}: participant {}'s report differs from the first taken (kept)",
                            stage.0, e.cpu.0, r.k, from.0
                        ));
                    }
                    None => {
                        self.cpu_reports.insert((e.cpu, r.k), digest);
                        // A CPU failed on the easiest chart plays on: its
                        // reports say it out, its stream goes on.
                        if self.plays_on {
                            c.failed_us = earliest(c.failed_us, r.out_at_us);
                        }
                        if (r.k as usize) < checkpoints {
                            c.reported = Some(c.reported.map_or(r.k, |k| k.max(r.k)));
                            c.reports.insert(r.k, r);
                        }
                    }
                }
            }
            if let Some(end) = e.end {
                match self.cpu_ends.get(&e.cpu) {
                    Some(first) if *first == end => {}
                    Some(_) => {
                        self.cpu_mismatches += 1;
                        out.notes.push(format!(
                            "live: stage {}: CPU {}: participant {}'s end {end:?} differs from the first taken (kept)",
                            stage.0, e.cpu.0, from.0
                        ));
                    }
                    None if c.end.is_none() => {
                        self.cpu_ends.insert(e.cpu, end);
                        c.end = Some(end);
                        ended = true;
                        let entry = self.pending.entry(e.cpu).or_insert_with(|| FrameEntry::new(e.cpu));
                        entry.through_us = c.through_us.max(0);
                        entry.end = Some(end);
                    }
                    // Ended by the room already (nobody left to compute
                    // it, then someone came back): the room's end stands.
                    None => {}
                }
            }
        }
        Ok(ended)
    }

    /// A CPU's run as device `from` computed it: the first taken (the
    /// authority's `Command::ReportFor`), a later one compared.
    fn cpu_run(
        &mut self,
        room: &RoomState,
        from: ParticipantId,
        cpu: ParticipantId,
        run: crate::battle::ReportedRun,
        detail: Option<crate::battle::RunDetail>,
        out: &mut LiveOut,
    ) {
        if !reports_for_cpus(room, self.id, from)
            || !self.comps.get(&cpu).is_some_and(|c| c.cpu && c.live)
        {
            out.refuse(LiveRefusal::NotInLineup { stage: self.id });
            return;
        }
        match self.cpu_runs.get(&cpu) {
            Some(first) if *first == run => {}
            Some(_) => {
                self.cpu_mismatches += 1;
                out.notes.push(format!(
                    "live: stage {}: CPU {}: participant {}'s run differs from the first taken (kept)",
                    self.id.0, cpu.0, from.0
                ));
            }
            None => {
                self.cpu_runs.insert(cpu, run);
                out.commands.push(Command::ReportFor {
                    stage: self.id,
                    participant: cpu,
                    run,
                    detail,
                });
            }
        }
    }

    pub fn id(&self) -> StageId {
        self.id
    }

    pub fn song_zero_at(&self) -> Millis {
        self.song_zero_at
    }

    /// The attack ledger, where the stage has attacks.
    pub fn ledger(&self) -> Option<&StageBattle> {
        self.ledger.as_ref()
    }

    /// Whether the room may decide it before the song's end (every
    /// competitor plays live).
    pub fn decides_early(&self) -> bool {
        self.early
    }

    /// Frames sent so far.
    pub fn frames(&self) -> u32 {
        self.next_n - 1
    }

    pub fn end(&self, p: ParticipantId) -> Option<StreamEnd> {
        self.comps.get(&p).and_then(|c| c.end)
    }

    /// The rung `p`'s stream last said it stepped to (0 where none, or
    /// back on the stage's chart).
    pub fn steps(&self, p: ParticipantId) -> u8 {
        self.comps.get(&p).map_or(0, |c| c.steps)
    }

    /// Whether `p` plays live (prepared, its plan agreed).
    pub fn plays_live(&self, p: ParticipantId) -> bool {
        self.comps.get(&p).is_some_and(|c| c.live)
    }

    /// A batch from `from` at room time `now`: taken in order (an old one
    /// passed over, a later one, or one past the tick's bounds, left for
    /// the sender to send again).
    pub fn accept(
        &mut self,
        from: ParticipantId,
        b: Batch,
        now: Millis,
    ) -> Result<(), LiveRefusal> {
        // Taken no further than the room's song time allows (round RFa).
        let ahead = crate::live::song_us_at(self.song_zero_at, now).saturating_add(self.rules.ahead_us);
        let stage = self.id;
        let rules = self.rules;
        let checkpoints = self.ledger.as_ref().map_or(0, |l| l.checkpoints_us().len());
        // The checkpoints its play could have been judged past by now: a
        // report of a later one is passed over (round RFa).
        let reached = self.ledger.as_ref().map_or(0, |l| {
            l.checkpoints_us().partition_point(|&at| at <= ahead)
        });
        let Some(c) = self.comps.get_mut(&from) else {
            return Err(LiveRefusal::NotInLineup { stage });
        };
        if b.seq <= c.seq {
            return Ok(());
        }
        if c.end.is_some() {
            return Err(LiveRefusal::StreamEnded { stage });
        }
        if b.seq != c.seq + 1 {
            return Ok(());
        }
        // A tick takes a bounded number of moments, one member's and
        // everyone's (round RFa): past them, not taken yet, as a batch
        // out of order is (its sender sends it again).
        let theirs = self.pending.get(&from).map_or(0, |e| e.moments.len());
        let all: usize = self.pending.values().map(|e| e.moments.len()).sum();
        if theirs + b.moments.len() > rules.max_tick_moments_each
            || all + b.moments.len() > rules.max_tick_moments
        {
            return Ok(());
        }
        let Some(c) = self.comps.get_mut(&from) else {
            return Err(LiveRefusal::NotInLineup { stage });
        };
        if b.moments.len() > rules.max_batch_moments
            || b.reports.len() > rules.max_batch_reports
            || b.reports
                .iter()
                .any(|r| r.judged.len() > rules.max_report_judged)
            || !sane_moments(&b.moments, self.ladder)
        {
            return Err(LiveRefusal::BadBatch { stage });
        }
        c.seq = b.seq;
        c.streamed = true;
        c.through_us = c.through_us.max(b.through_us.min(ahead));
        if let Some(m) = b.moments.last() {
            c.last = Some(*m);
        }
        c.step = StepStatus::after_from(c.step, c.start, &b.moments);
        c.steps = c.step.map_or(c.start, |s| s.rung);
        if let Some(m) = b.moments.iter().find(|m| m.kind == MomentKind::Failed) {
            c.failed_us = earliest(c.failed_us, Some(i64::from(m.at_ms) * 1_000));
        }
        for r in b.reports {
            if (r.k as usize) < checkpoints.min(reached) {
                c.reported = Some(c.reported.map_or(r.k, |k| k.max(r.k)));
                c.reports.insert(r.k, r);
            }
        }
        if let Some(end) = b.end {
            c.end = Some(end);
        }
        let e = self.pending.entry(from).or_insert_with(|| FrameEntry::new(from));
        e.seq = c.seq;
        e.through_us = c.through_us;
        e.moments.extend(b.moments);
        if b.end.is_some() {
            e.end = b.end;
        }
        Ok(())
    }

    fn end_by_room(&mut self, p: ParticipantId, end: StreamEnd) {
        let Some(c) = self.comps.get_mut(&p) else {
            return;
        };
        if c.end.is_some() {
            return;
        }
        c.end = Some(end);
        let e = self.pending.entry(p).or_insert_with(|| FrameEntry::new(p));
        e.seq = c.seq;
        e.through_us = c.through_us.max(0);
        e.end = Some(end);
    }

    fn tick(&mut self, room: &RoomState, now: Millis, out: &mut LiveOut) {
        if now < self.next_tick {
            return;
        }
        let step = self.rules.tick_ms.max(1);
        self.next_tick = if self.next_tick.0 == 0 {
            Millis(now.0 + step)
        } else {
            // The first tick after `now` on the ticks' grid.
            Millis(now.0 + step - (now.0 - self.next_tick.0) % step)
        };
        self.room_ends(room, now);
        self.run_checkpoints(now);
        self.decide(room, out);
        self.song_end(room, out);
        if let Some(built) = self.build_frame(now) {
            out.broadcast.push(built);
        }
    }

    /// Ends the room sees: a connection lost past the grace (or the room
    /// left), a competitor that never streamed by the late join's end.
    fn room_ends(&mut self, room: &RoomState, now: Millis) {
        let no_show = room_instant(self.song_zero_at, self.rules.late_join_ms as i64 * 1_000)
            .after(self.rules.report_deadline_ms);
        // Only a CPU's stream asks who computes it (a scan of the members).
        let computes = self.comps.values().any(|c| c.cpu && c.end.is_none())
            && crate::live::cpus::anyone_computes(room);
        let ids: Vec<ParticipantId> = self.comps.keys().copied().collect();
        for p in ids {
            let c = &self.comps[&p];
            if c.end.is_some() {
                continue;
            }
            // A CPU's stream is the devices' that compute it: it ends when
            // nobody is left who could (a forfeit, as a dropped
            // connection's); it is never a no-show (its first report may
            // come at a checkpoint later than a person's first batch).
            if c.cpu {
                if !computes {
                    self.end_by_room(p, StreamEnd::Dropped);
                }
                continue;
            }
            let gone = room
                .member(p)
                .is_none_or(|m| m.left || m.connection == Connection::Disconnected);
            if gone {
                self.end_by_room(p, StreamEnd::Dropped);
            } else if c.live && !c.streamed && now >= no_show {
                self.end_by_room(p, StreamEnd::NoShow);
            }
        }
    }

    /// Every checkpoint whose reports are all in, or whose deadline passed.
    fn run_checkpoints(&mut self, now: Millis) {
        let Some(ledger) = self.ledger.as_mut() else {
            return;
        };
        while let Some((k, at)) = ledger.next_checkpoint() {
            let k32 = k as u32;
            let deadline = room_instant(self.song_zero_at, at).after(self.rules.report_deadline_ms);
            let seated: Vec<ParticipantId> = self
                .comps
                .iter()
                .filter(|(_, c)| c.live)
                .map(|(p, _)| *p)
                .collect();
            let all_in = seated.iter().all(|p| {
                let c = &self.comps[p];
                c.end.is_some() || c.reported.is_some_and(|r| r >= k32)
            });
            if !all_in && now < deadline {
                break;
            }
            let reports: Vec<Report> = seated
                .iter()
                .map(|p| self.comps.get_mut(p).expect("seated").report_for(k32, *p))
                .collect();
            let events = ledger.checkpoint(k, &reports);
            if let Some(record) = ledger.record().last() {
                self.pending_checkpoints.push(CheckpointNews {
                    k: k32,
                    record: record.clone(),
                });
            }
            for e in events {
                if let crate::attacks::AttackEvent::Committed { attack, .. } = e
                    && let Some(a) = ledger.attack(attack)
                {
                    let c = Commitment {
                        attack,
                        checkpoint: a.checkpoint as u32,
                        slot: a.slot as u32,
                        sender: a.sender,
                        recipient: a.recipient,
                    };
                    self.commitments.push(c);
                    self.pending_commitments.push(c);
                }
            }
        }
    }

    fn entrants(&self) -> Vec<Entrant> {
        self.comps
            .iter()
            .map(|(p, c)| Entrant {
                participant: *p,
                run: match c.end {
                    Some(StreamEnd::Out { at_us }) => Run::Out {
                        at: at_us as f64 / 1e6,
                    },
                    Some(e) if e.forfeit() => Run::Forfeit,
                    // Failed (Play on): out for the battle, scoring on.
                    _ if c.failed_us.is_some() => Run::Failed {
                        at: c.failed_us.unwrap_or(0) as f64 / 1e6,
                        score: c.last.map_or(0, |m| m.score),
                    },
                    _ => Run::Live {
                        life: f64::from(c.last.map_or(c.life_ppm, |m| m.life_ppm)) / 1e6,
                        score: c.last.map_or(0, |m| m.score),
                        steps: c.steps,
                    },
                },
            })
            .collect()
    }

    /// The stage decided as practice decides it (`SETTLEMENT_V1`): at most
    /// one still in, no attack against them still to clear; confirmed.
    fn decide(&mut self, room: &RoomState, out: &mut LiveOut) {
        if self.decided || !self.early {
            return;
        }
        match room.phase {
            Phase::Stage { stage } if stage == self.id => {}
            Phase::SongCompletion { stage } if stage == self.id => {
                self.decided = true;
                return;
            }
            _ => return,
        }
        let entrants = self.entrants();
        if !crate::battle::decided(&entrants) {
            return;
        }
        // Failed competitors still playing (Play on): the decision among
        // those still in stands, their places wait for their scores at
        // their streams' ends (the reports at the song's end settle it).
        if self.plays_on
            && self
                .comps
                .values()
                .any(|c| c.failed_us.is_some() && c.end.is_none())
        {
            return;
        }
        let outstanding: Vec<ParticipantId> = self.ledger.as_ref().map_or_else(Vec::new, |l| {
            l.outstanding()
                .filter(|(p, clear)| {
                    self.comps
                        .get(p)
                        .is_none_or(|c| c.end.is_none() && c.through_us <= *clear)
                })
                .map(|(p, _)| p)
                .collect()
        });
        if !SETTLEMENT.decided(&entrants, &outstanding) {
            if self.settling.is_none() {
                let survivor = entrants
                    .iter()
                    .find(|e| matches!(e.run, Run::Live { .. }))
                    .map(|e| e.participant);
                let last_out = entrants
                    .iter()
                    .filter_map(|e| match e.run {
                        Run::Out { at } | Run::Failed { at, .. } => {
                            Some((at * 1e6).round() as i64)
                        }
                        _ => None,
                    })
                    .max();
                if let (Some(survivor), Some(last_out_us)) = (survivor, last_out) {
                    self.settling = Some(Settling {
                        survivor,
                        last_out_us,
                    });
                }
            }
            return;
        }
        let checkpoints = self.ledger.as_ref().map_or(&[][..], |l| l.checkpoints_us());
        let (ranking, _drawn) =
            SETTLEMENT.rank(&entrants, checkpoints, self.settling, room.rank_by_for(self.id));
        out.commands.push(Command::ConfirmStage {
            stage: self.id,
            ranking,
        });
        self.decided = true;
    }

    /// The song's end: every stream ended and every device that ended its
    /// own reported its run; those whose connection the room ended (or
    /// who never came) do not hold it up.
    fn song_end(&mut self, room: &RoomState, out: &mut LiveOut) {
        if self.song_end_sent || self.comps.values().any(|c| c.end.is_none()) {
            return;
        }
        let Some(play) = room.stage(self.id).and_then(|s| s.play.as_ref()) else {
            return;
        };
        if play.song_ended {
            return;
        }
        let missing: Vec<ParticipantId> = play
            .lineup
            .iter()
            .filter(|p| !play.reports.contains_key(p))
            .copied()
            .collect();
        if missing.is_empty()
            || missing.iter().any(|p| {
                !matches!(
                    self.comps.get(p).and_then(|c| c.end),
                    Some(StreamEnd::Dropped | StreamEnd::NoShow)
                )
            })
        {
            return;
        }
        let ranking = match room.phase {
            Phase::SongCompletion { stage } if stage == self.id => None,
            // Decided in this same tick: its `ConfirmStage` goes first and
            // puts the room in SongCompletion, where the song's end takes
            // no ranking (one would be refused, the song left waiting).
            Phase::Stage { stage } if stage == self.id && self.decided => None,
            Phase::Stage { stage } if stage == self.id => {
                Some(crate::battle::rank(&play.entrants(), room.rank_by_for(self.id)))
            }
            _ => return,
        };
        out.commands.push(Command::EndSong {
            stage: self.id,
            ranking,
        });
        self.song_end_sent = true;
    }

    fn build_frame(&mut self, now: Millis) -> Option<BuiltFrame> {
        if self.pending.is_empty()
            && self.pending_commitments.is_empty()
            && self.pending_checkpoints.is_empty()
            && self.settling == self.settling_sent
        {
            return None;
        }
        let frame = Frame {
            stage: self.id,
            n: self.next_n,
            at: now,
            entries: std::mem::take(&mut self.pending).into_values().collect(),
            commitments: std::mem::take(&mut self.pending_commitments),
            checkpoints: std::mem::take(&mut self.pending_checkpoints),
            settling: if self.settling != self.settling_sent {
                self.settling
            } else {
                None
            },
        };
        self.settling_sent = self.settling;
        let bytes = wire::encode_frame(&frame);
        self.kept.push(self.next_n, bytes.clone());
        self.next_n += 1;
        Some(BuiltFrame { frame, bytes })
    }

    /// The frames after `after` where they are all kept; otherwise a
    /// snapshot and the last few frames.
    /// Whether member `from`'s resume is answered at `now`: at most
    /// [`LiveRules::resumes_each`] in [`LiveRules::resume_window_ms`]
    /// (round RFa).
    fn may_resume(&mut self, from: ParticipantId, now: Millis) -> bool {
        let window = self.rules.resume_window_ms;
        let (start, n) = self.resumes.entry(from).or_insert((now, 0));
        if now.0 >= start.0.saturating_add(window) {
            *start = now;
            *n = 0;
        }
        *n += 1;
        *n <= self.rules.resumes_each
    }

    pub fn resume(&self, after: Option<u32>, now: Millis) -> Vec<LiveReply> {
        let (snapshot, frames) =
            self.kept
                .resume(after, self.next_n - 1, self.rules.snapshot_frames);
        let mut out: Vec<LiveReply> = snapshot
            .map(|first| LiveReply::Message(ServerLive::Snapshot(Box::new(self.snapshot(first, now)))))
            .into_iter()
            .collect();
        out.extend(frames.map(|b| LiveReply::Frame(b.clone())));
        out
    }

    pub fn snapshot(&self, first_frame: u32, now: Millis) -> LiveSnapshot {
        LiveSnapshot {
            stage: self.id,
            song_zero_at: self.song_zero_at,
            at: now,
            first_frame,
            competitors: self
                .comps
                .iter()
                .map(|(p, c)| CompetitorStatus {
                    participant: *p,
                    live: c.live,
                    seq: c.seq,
                    through_us: if c.streamed { c.through_us } else { 0 },
                    end: c.end,
                    life_ppm: c.last.map_or(c.life_ppm, |m| m.life_ppm),
                    combo: c.last.map_or(0, |m| m.combo),
                    score: c.last.map_or(0, |m| m.score),
                    power: self.ledger.as_ref().map_or(0, |l| l.power(*p)),
                    step: c.step,
                    start: c.start,
                })
                .collect(),
            commitments: self.commitments.clone(),
            plan: self.plan.clone(),
            settling: self.settling,
        }
    }
}
