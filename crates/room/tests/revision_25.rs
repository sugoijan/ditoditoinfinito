//! Room model revision 25 (round SP, 2026-12-01): the authority makes a
//! stage's battle plan (`authority-plans-v0`), its members' offers the
//! fallback, through the reducer and the room's live side as a server
//! runs them; the fake server's planner; and a room stored by revision 24
//! read and played on. Every revision's events are applied to a mirror,
//! which must stay equal.

#![allow(dead_code)]

mod common;

use common::{Room, plan_under, song};
use ddi_room::attacks::ATTACKS;
use ddi_room::live::plan::{AUTHORITY_PLANS_V0, PLAN_OFFERS, PlanAsk, seed_for};
use ddi_room::live::server::{LiveOut, LiveServer};
use ddi_room::live::{BattlePlan, ClientLive, LIVE_V2, LiveRefusal, PlanProblem};
use ddi_room::*;

/// A room that plays live with attacks (a hosted room's policy, so the
/// authority makes its plans), Host and Ana and Bob in it, a song picked
/// and available; its live side.
struct Stage {
    r: Room,
    server: LiveServer,
    stage: StageId,
    ana: ParticipantId,
    bob: ParticipantId,
}

impl Stage {
    fn new(policy: RoomPolicy) -> Stage {
        let mut rules = MatchRules::hosted_for(&policy);
        rules.set_attacks(true);
        let mut r = Room::open("host", "Host", policy, rules, ContentSource::Shared);
        let ana = r.join_as("ana", Intent::Play, false).unwrap();
        let bob = r.join_as("bob", Intent::Play, false).unwrap();
        r.by(r.host, Command::Pick { content: song(1), card: None }).unwrap();
        let stage = r.s.upcoming_stage().unwrap();
        Stage { r, server: LiveServer::new(LIVE_V2), stage, ana, bob }
    }

    fn hosted() -> Stage {
        Stage::new(RoomPolicy::default().with_live())
    }

    /// The song is shared: its stage available.
    fn available(&mut self) {
        self.r
            .sys(Command::SetContentStatus {
                stage: self.stage,
                status: ContentStatus::Available,
                share: Some("sh123456".into()),
            })
            .unwrap();
    }

    /// The stage's plan as every device would make it.
    fn plan(&self) -> BattlePlan {
        plan_under(ATTACKS.id, 40, seed_for(&self.r.s.room, self.stage, &song(1).chart), |j| j % 2 == 1)
            .with_at_once(Some(3))
    }

    /// The live side's commands applied as the authority's.
    fn apply(&mut self, out: &LiveOut) {
        for c in &out.commands {
            self.r.sys(c.clone()).unwrap();
        }
    }

    /// `ms` pass, the live side ticking: what it did.
    fn tick(&mut self, ms: u64) -> LiveOut {
        let to = self.r.now + ms;
        self.r.wait_to(to);
        let out = self.server.tick(&self.r.s, Millis(self.r.now));
        self.apply(&out);
        out
    }

    fn offer(&mut self, who: ParticipantId, plan: &BattlePlan) -> LiveOut {
        let out = self.server.receive(
            &self.r.s,
            who,
            ClientLive::OfferPlan { stage: self.stage, plan: Box::new(plan.clone()) },
            Millis(self.r.now),
        );
        self.apply(&out);
        out
    }

    fn answer(&mut self, ask: &PlanAsk, plan: Result<BattlePlan, String>) -> LiveOut {
        let out = self.server.answer(&self.r.s, ask, plan, Millis(self.r.now));
        self.apply(&out);
        out
    }

    fn battle(&self) -> Option<live::PlanDigest> {
        self.r.s.stage(self.stage).and_then(|s| s.content.clone()).and_then(|c| c.battle)
    }

    fn offers_open(&self) -> bool {
        self.r.s.stage(self.stage).and_then(|s| s.content.as_ref()).is_some_and(|c| c.offers_open)
    }
}

fn refused(out: &LiveOut) -> Option<LiveRefusal> {
    out.reply.iter().find_map(|r| match r {
        ddi_room::live::LiveReply::Message(ddi_room::live::ServerLive::Refused { refusal }) => {
            Some(refusal.clone())
        }
        _ => None,
    })
}

/// A hosted room's policy names the rule; one made before (and practice)
/// names none and keeps its offers.
#[test]
fn a_hosted_room_has_the_authority_make_its_plans() {
    let policy = RoomPolicy::default().with_live();
    assert_eq!(policy.live.as_ref().unwrap().authority_plans(), Some(AUTHORITY_PLANS_V0));
    assert_eq!(RoomPolicy::default().live, None, "practice plans on its device");
    let before: LivePolicy =
        serde_json::from_str(r#"{"id":"live-v1","prelude_ms":1000,"timing":"live-v2","quiet_ping_ms":60000}"#)
            .unwrap();
    assert_eq!(before.authority_plans(), None);
    assert_eq!(ROOM_MODEL_REVISION, 25);
}

/// The authority's plan: asked once the song is available (not before),
/// with the stage's content and seed; no offer is taken meanwhile, not
/// even the picker's; the answer stands as the stage's plan, and an offer
/// of another plan after it is refused as any second plan is.
#[test]
fn the_authoritys_plan_stands_and_no_offer_is_taken_meanwhile() {
    let mut st = Stage::hosted();
    assert!(st.r.s.awaits_authority_plan(st.stage));
    let out = st.tick(100);
    assert!(out.asks.is_empty(), "nothing to read until the song is shared");
    st.available();
    let out = st.tick(100);
    assert_eq!(out.asks.len(), 1);
    let ask = out.asks[0].clone();
    assert_eq!(ask.stage, st.stage);
    assert_eq!(ask.content, song(1));
    assert_eq!(ask.share.as_deref(), Some("sh123456"));
    assert_eq!(ask.seed, seed_for(&st.r.s.room, st.stage, &song(1).chart));
    assert!(st.server.awaits_answer(st.stage));
    // Due `answer_ms` past the song's availability (the window's opening;
    // round R3M: so that a restart keeps it), not the ask's tick.
    let opened = st.r.s.window_opened(st.stage).unwrap();
    assert!(opened.0 < st.r.now);
    assert_eq!(st.server.next_wake(), Some(opened.after(AUTHORITY_PLANS_V0.answer_ms)));
    // Asked once.
    assert!(st.tick(1_000).asks.is_empty());
    // Nobody's offer meanwhile: the picker's, an operator's, anyone's
    // after the wait.
    let plan = st.plan();
    let host = st.r.host;
    assert_eq!(refused(&st.offer(host, &plan)), Some(LiveRefusal::OfferTooSoon { stage: st.stage }));
    st.tick(PLAN_OFFERS.wait_ms);
    assert!(!st.r.s.plan_offers_open(st.stage, Millis(st.r.now)));
    let ana = st.ana;
    assert_eq!(refused(&st.offer(ana, &plan)), Some(LiveRefusal::OfferTooSoon { stage: st.stage }));
    assert_eq!(st.battle(), None);
    // The answer: the plan stands.
    let out = st.answer(&ask, Ok(plan.clone()));
    assert_eq!(out.commands, vec![Command::SetBattlePlan { stage: st.stage, digest: plan.digest.clone() }]);
    assert_eq!(st.battle(), Some(plan.digest.clone()));
    assert_eq!(st.server.plan(st.stage), Some(&plan));
    assert!(!st.r.s.awaits_authority_plan(st.stage));
    assert!(!st.offers_open());
    // A device that made another plan is told it differs.
    let other = plan_under(ATTACKS.id, 40, plan.seed, |j| j % 3 == 1).with_at_once(Some(3));
    let out = st.server.receive(
        &st.r.s,
        ana,
        ClientLive::Prepared { stage: st.stage, horizon_us: 1_000_000, plan: Some(other.digest.clone()) },
        Millis(st.r.now),
    );
    assert!(matches!(refused(&out), Some(LiveRefusal::PlanMismatch { .. })));
    assert_eq!(
        refused(&st.offer(host, &other)),
        Some(LiveRefusal::PlanSet { stage: st.stage, digest: plan.digest.clone() })
    );
    // The same answer again changes nothing.
    assert!(st.answer(&ask, Ok(plan)).commands.is_empty());
}

/// "No plan": the stage's offers open at once, as `plan-offers-v2` takes
/// them: the picker's stands at once, anyone else's after the wait and
/// seconded.
#[test]
fn no_plan_opens_the_offers_as_v2() {
    let mut st = Stage::hosted();
    st.available();
    let ask = st.tick(100).asks.remove(0);
    let out = st.answer(&ask, Err("no chart of that digest".into()));
    assert_eq!(out.commands, vec![Command::OpenPlanOffers { stage: st.stage }]);
    assert!(out.notes[0].contains("no chart of that digest"), "{:?}", out.notes);
    assert!(st.offers_open());
    assert!(!st.r.s.awaits_authority_plan(st.stage));
    assert!(!st.server.awaits_answer(st.stage));
    let plan = st.plan();
    // Ana's before the wait: too soon, as ever.
    let ana = st.ana;
    assert_eq!(refused(&st.offer(ana, &plan)), Some(LiveRefusal::OfferTooSoon { stage: st.stage }));
    // The picker's stands at once.
    let host = st.r.host;
    assert_eq!(refused(&st.offer(host, &plan)), None);
    assert_eq!(st.battle(), Some(plan.digest.clone()));
}

/// "No plan" opens the offers to the others as v2 does, waiting and
/// seconded: Ana's alone is kept, Bob's seconds it.
#[test]
fn no_plan_then_others_offers_are_seconded_as_v2() {
    let mut st = Stage::hosted();
    st.available();
    let ask = st.tick(100).asks.remove(0);
    st.answer(&ask, Err("kind not read".into()));
    st.tick(PLAN_OFFERS.wait_ms);
    assert!(st.r.s.plan_offers_open(st.stage, Millis(st.r.now)));
    let plan = st.plan();
    let (ana, bob) = (st.ana, st.bob);
    assert_eq!(refused(&st.offer(ana, &plan)), Some(LiveRefusal::OfferTooSoon { stage: st.stage }));
    assert_eq!(st.battle(), None, "kept until seconded");
    assert_eq!(refused(&st.offer(bob, &plan)), None);
    assert_eq!(st.battle(), Some(plan.digest));
}

/// No answer within the rule's time: the live side opens the offers on
/// its alarm; the answer arriving after that, whether a plan stood
/// meanwhile or not, changes nothing.
#[test]
fn a_late_answer_changes_nothing() {
    let mut st = Stage::hosted();
    st.available();
    // Asked 100 ms after the song's availability, due `answer_ms` after
    // the availability.
    let ask = st.tick(100).asks.remove(0);
    let out = st.tick(AUTHORITY_PLANS_V0.answer_ms - 101);
    assert!(out.commands.is_empty());
    let out = st.tick(1);
    assert_eq!(out.commands, vec![Command::OpenPlanOffers { stage: st.stage }]);
    assert!(out.notes[0].contains("too late"), "{:?}", out.notes);
    assert!(st.offers_open());
    assert_eq!(st.server.next_wake(), None, "nothing more to wait for");
    // Late, nothing stood yet: nothing changes.
    let plan = st.plan();
    assert!(st.answer(&ask, Ok(plan.clone())).commands.is_empty());
    assert_eq!(st.battle(), None);
    // The picker's offer stands; a later answer still changes nothing.
    let host = st.r.host;
    let theirs = plan_under(ATTACKS.id, 40, plan.seed, |j| j % 3 == 1).with_at_once(Some(3));
    assert_eq!(refused(&st.offer(host, &theirs)), None);
    assert!(st.answer(&ask, Ok(plan)).commands.is_empty());
    assert_eq!(st.battle(), Some(theirs.digest));
}

/// An answer for content chosen before (the song picked again meanwhile)
/// is not the stage's: the new content is asked for afresh. A plan the
/// room would not take from a member (another seed, no notes) is none.
#[test]
fn an_answer_for_other_content_or_a_bad_plan_is_none() {
    let mut st = Stage::hosted();
    st.available();
    let ask = st.tick(100).asks.remove(0);
    // An answer for the stage's content as chosen at another revision.
    let mut before = ask.clone();
    before.content_at = Revision(ask.content_at.0.wrapping_sub(1));
    assert!(st.answer(&before, Ok(st.plan())).commands.is_empty(), "not the stage's content");
    assert!(st.server.awaits_answer(st.stage));
    let mut elsewhere = ask.clone();
    elsewhere.stage = StageId(ask.stage.0 + 1);
    assert!(st.answer(&elsewhere, Ok(st.plan())).commands.is_empty(), "not a stage asked for");
    // A plan of another seed: none, the offers open.
    let mut st = Stage::hosted();
    st.available();
    let ask = st.tick(100).asks.remove(0);
    let wrong = plan_under(ATTACKS.id, 40, 99, |j| j % 2 == 1).with_at_once(Some(3));
    let out = st.answer(&ask, Ok(wrong));
    assert_eq!(out.commands, vec![Command::OpenPlanOffers { stage: st.stage }]);
    assert!(out.notes[0].contains("Digest"), "{:?}", out.notes);
    // A plan without notes (`PlanProblem::Notes`): none.
    let mut st = Stage::hosted();
    st.available();
    let ask = st.tick(100).asks.remove(0);
    let bare = BattlePlan::new(
        ATTACKS.id,
        "placement-v2",
        "power-classes-v0",
        "ddi",
        ask.seed,
        vec![2_000_000],
        Default::default(),
    )
    .with_at_once(Some(3));
    assert_eq!(bare.check(), Err(PlanProblem::Notes));
    assert_eq!(st.answer(&ask, Ok(bare)).commands, vec![Command::OpenPlanOffers { stage: st.stage }]);
}

/// A live side that lost its memory (a restart) asks again for a stage
/// that still awaits its plan; a stage whose plan stood is not asked for,
/// its plan restored with the rest.
#[test]
fn a_restarted_live_side_asks_again_and_keeps_a_plan_that_stood() {
    let mut st = Stage::hosted();
    st.available();
    assert_eq!(st.tick(100).asks.len(), 1);
    st.server = LiveServer::restore(LIVE_V2, st.server.durable());
    assert_eq!(st.tick(100).asks.len(), 1, "asked again");
    let mut st = Stage::hosted();
    st.available();
    let ask = st.tick(100).asks.remove(0);
    let plan = st.plan();
    st.answer(&ask, Ok(plan.clone()));
    st.server = LiveServer::restore(LIVE_V2, st.server.durable());
    assert!(st.tick(100).asks.is_empty());
    assert_eq!(st.server.plan(st.stage), Some(&plan));
}

/// A live side restarted while its ask is out (round R3M) keeps the ask's
/// deadline, which the room's state says (its song available when the
/// stage's window opened): asked again with what is left of it, the
/// offers open at the ask's own deadline, never a fresh `answer_ms` after
/// the restart; restarted past it, the offers open at once, nothing asked.
#[test]
fn a_restart_while_a_plan_is_asked_keeps_its_deadline() {
    let mut st = Stage::hosted();
    st.available();
    let opened = st.r.s.window_opened(st.stage).unwrap();
    assert_eq!(st.tick(0).asks.len(), 1);
    st.tick(AUTHORITY_PLANS_V0.answer_ms - 2_000);
    st.server = LiveServer::restore(LIVE_V2, st.server.durable());
    let out = st.tick(0);
    assert_eq!(out.asks.len(), 1, "asked again");
    assert!(out.commands.is_empty());
    assert_eq!(st.server.next_wake(), Some(opened.after(AUTHORITY_PLANS_V0.answer_ms)), "the ask's own deadline");
    st.tick(1_999);
    assert!(!st.offers_open(), "not before the deadline");
    let out = st.tick(1);
    assert_eq!(out.commands, vec![Command::OpenPlanOffers { stage: st.stage }]);
    assert!(st.offers_open(), "at the ask's deadline, not a fresh one after the restart");
    // Restarted past the deadline (the object down meanwhile): the
    // offers open at once.
    let mut st = Stage::hosted();
    st.available();
    assert_eq!(st.tick(0).asks.len(), 1);
    st.server = LiveServer::restore(LIVE_V2, st.server.durable());
    let out = st.tick(AUTHORITY_PLANS_V0.answer_ms + 5_000);
    assert!(out.asks.is_empty(), "nothing asked past the deadline");
    assert_eq!(out.commands, vec![Command::OpenPlanOffers { stage: st.stage }]);
    assert!(st.offers_open());
    assert_eq!(st.server.next_wake(), None);
}

/// A stage without attacks needs no plan: nothing is asked, nothing
/// awaited.
#[test]
fn a_stage_without_attacks_asks_for_nothing() {
    let policy = RoomPolicy::default().with_live();
    let mut rules = MatchRules::hosted_for(&policy);
    rules.set_attacks(false);
    let mut r = Room::open("host", "Host", policy, rules, ContentSource::Shared);
    r.join_as("ana", Intent::Play, false).unwrap();
    r.by(r.host, Command::Pick { content: song(1), card: None }).unwrap();
    let stage = r.s.upcoming_stage().unwrap();
    r.sys(Command::SetContentStatus { stage, status: ContentStatus::Available, share: Some("s".into()) })
        .unwrap();
    assert!(!r.s.awaits_authority_plan(stage));
    let mut server = LiveServer::new(LIVE_V2);
    assert!(server.tick(&r.s, Millis(r.now)).asks.is_empty());
}

/// Opening the offers is the authority's alone, once, and not once the
/// stage started.
#[test]
fn opening_the_offers_is_the_authoritys_alone() {
    let mut st = Stage::hosted();
    let host = st.r.host;
    assert!(st.r.by(host, Command::OpenPlanOffers { stage: st.stage }).is_err());
    let events = st.r.sys(Command::OpenPlanOffers { stage: st.stage }).unwrap();
    assert_eq!(events, vec![Event::PlanOffersOpened { stage: st.stage }]);
    assert!(st.r.sys(Command::OpenPlanOffers { stage: st.stage }).unwrap().is_empty(), "once");
    // Written only where open.
    let content = st.r.s.stage(st.stage).unwrap().content.clone().unwrap();
    assert!(serde_json::to_string(&content).unwrap().contains("\"offers_open\":true"));
    let mut closed = content;
    closed.offers_open = false;
    assert!(!serde_json::to_string(&closed).unwrap().contains("offers_open"));
}

// ---- The fake server's planner ----

/// The fake server answers with its test's planner, or "no plan" without
/// one; a planner slower than the rule's time is the fallback too.
#[test]
fn the_fake_server_answers_with_its_tests_planner_or_none() {
    use ddi_room::fake::FakeServer;
    let open = |planner: Option<ddi_room::fake::Planner>, delay: u64| {
        let clock = ManualClock::new(0);
        let mut policy = RoomPolicy::default().with_live();
        policy.readiness.window_ms = 15_000;
        let mut rules = MatchRules::hosted_for(&policy);
        rules.set_attacks(true);
        let state = RoomState::new(
            RoomId::new("Room000001"),
            Identity::new("twitch:host"),
            "Host".into(),
            policy,
            rules,
            ContentSource::Shared,
        );
        let mut f = FakeServer::with_state(state, clock.clone());
        if let Some(p) = planner {
            f.set_planner(p);
        }
        f.set_planner_delay(delay);
        f.rewrite(|s| {
            s.apply(
                Actor::Authority,
                None,
                &Command::Join { identity: Identity::new("twitch:ana"), name: "ana".into(), admin: false, intent: Intent::Play },
                Millis(0),
            )
            .unwrap();
            let base = Some(s.revision);
            s.apply(Actor::Member(ParticipantId(1)), base, &Command::Pick { content: song(1), card: None }, Millis(0))
                .unwrap();
            let stage = s.upcoming_stage().unwrap();
            s.apply(
                Actor::Authority,
                None,
                &Command::SetContentStatus { stage, status: ContentStatus::Available, share: Some("s".into()) },
                Millis(0),
            )
            .unwrap();
        });
        (f, clock)
    };
    let content = |f: &FakeServer| {
        let stage = f.state().upcoming_stage().unwrap();
        f.state().stage(stage).unwrap().content.clone().unwrap()
    };
    // With a planner: the server's plan.
    let made = std::rc::Rc::new(std::cell::RefCell::new(None));
    let seen = made.clone();
    let (mut f, _) = open(
        Some(Box::new(move |s: &RoomState, ask: &PlanAsk| {
            let p = plan_under(ATTACKS.id, 20, seed_for(&s.room, ask.stage, &ask.content.chart), |j| j % 2 == 0)
                .with_at_once(Some(3));
            *seen.borrow_mut() = Some(p.digest.clone());
            Ok(p)
        })),
        0,
    );
    f.pump();
    assert_eq!(f.plan_asks().len(), 1);
    assert_eq!(content(&f).battle, made.borrow().clone());
    assert!(content(&f).battle.is_some());
    // Without one: no plan, the offers open.
    let (mut f, _) = open(None, 0);
    f.pump();
    assert_eq!(f.plan_asks().len(), 1);
    assert!(content(&f).offers_open && content(&f).battle.is_none());
    // Too slow: the offers open at the rule's time; the plan arriving
    // later changes nothing.
    let (mut f, clock) = open(
        Some(Box::new(|s: &RoomState, ask: &PlanAsk| {
            Ok(plan_under(ATTACKS.id, 20, seed_for(&s.room, ask.stage, &ask.content.chart), |j| j % 2 == 0)
                .with_at_once(Some(3)))
        })),
        AUTHORITY_PLANS_V0.answer_ms + 500,
    );
    f.pump();
    assert!(!content(&f).offers_open);
    clock.advance(AUTHORITY_PLANS_V0.answer_ms);
    f.pump();
    assert!(content(&f).offers_open && content(&f).battle.is_none());
    clock.advance(1_000);
    f.pump();
    assert!(content(&f).battle.is_none(), "the late plan changes nothing");
}

// ---- A room stored by revision 24 ----

/// A room stored by revision 24 (`room-revision-24.json`, written by
/// revision 24's own reducer before any of this: revision 23's room with
/// Kim back and kicked) reads with every new field at its default (its
/// live policy names no plan rule), writes back what it read, and plays
/// on with its members' offers, as before: nothing is asked, the offers
/// open the wait after its window, its stage plays.
#[test]
fn a_room_stored_by_revision_24_reads_and_plays_on_with_offers() {
    let text = include_str!("room-revision-24.json");
    let state: RoomState = serde_json::from_str(text).unwrap();
    let back = serde_json::to_value(&state).unwrap();
    assert_eq!(back, serde_json::from_str::<serde_json::Value>(text).unwrap(), "written as it was read");
    assert_eq!(state.policy.live.as_ref().unwrap().authority_plans(), None);
    assert!(state.members.values().any(|m| m.kicked));
    let stage = state.upcoming_stage().unwrap();
    assert!(!state.awaits_authority_plan(stage));
    let opened = state.window_opened(stage).expect("its window");
    assert!(state.plan_offers_open(stage, opened.after(PLAN_OFFERS.wait_ms)));
    let mut server = LiveServer::new(LIVE_V2);
    assert!(server.tick(&state, opened).asks.is_empty(), "nothing asked");
    let mut r = Room { mirror: state.clone(), s: state, now: opened.0 + 1_000, host: ParticipantId(1) };
    let (host, ana) = (r.host, ParticipantId(2));
    for p in [host, ana] {
        r.load_for(p, stage, Loading::Loaded).unwrap();
        r.ready_for(p, stage, true).unwrap();
    }
    r.wait(r.s.policy.readiness.countdown_ms + 1_000);
    assert!(matches!(r.s.phase, Phase::Stage { .. }), "{:?}", r.s.phase);
}

/// The live side stored by revision 24 (`live-durable-revision-24.json`:
/// a stage's plan with its notes, and who prepared it) restores with that
/// plan standing: a stage prepared across the deploy keeps the plan it
/// has.
#[test]
fn a_live_side_stored_by_revision_24_keeps_its_plan() {
    let text = include_str!("live-durable-revision-24.json");
    let durable: live::server::LiveDurable = serde_json::from_str(text).unwrap();
    let back = serde_json::to_value(&durable).unwrap();
    assert_eq!(back, serde_json::from_str::<serde_json::Value>(text).unwrap(), "written as it was read");
    let plan = &durable.plans[&StageId(3)];
    assert_eq!(plan.check(), Ok(()));
    assert_eq!(plan.digest.0, "fnv1a64:22a2fdf1b6455099");
    let server = LiveServer::restore(LIVE_V2, durable.clone());
    assert_eq!(server.plan(StageId(3)), Some(plan));
    assert_eq!(server.durable(), durable);
}
