//! Who sets a stage's battle plan (`plan-offers-v2`, round RM of the code
//! review of 2026-11-30), through the fake room: every device behaves as
//! today's client does (`ddi_ui`'s `RoomClient::sync_live`: the picker's
//! or an operator's device offers at once, anyone else's once the offers
//! are open to everyone, and offers again `again_ms` after a refusal that
//! may pass), so that what is tested here is what today's released clients
//! meet on a fixed server.

mod common;

use common::{plan_of, plan_under};
use ddi_room::attacks::ATTACKS;
use ddi_room::fake::{FakeServer, FakeSocket, SharedFake};
use ddi_room::live::plan::{BattlePlan, PLAN_OFFERS, seed_for};
use ddi_room::live::{ClientLive, LiveNews, LiveRefusal, PlanDigest};
use ddi_room::{
    ChartKey, ClientEnvelope, ClientId, Clock, Command, ContentId, ContentStatus, Identity, Intent,
    Loading, ManualClock, MatchRules, Millis, OnlineAuthority, ParticipantId, Phase, RoomId,
    RoomAuthority, RoomPolicy, RoomState, SongKey, StageId, TicketProblem,
};

const ROOM: &str = "Room000001";
const STAGE: StageId = StageId(1);
const STEP_MS: u64 = 20;

fn content() -> ContentId {
    ContentId { song: SongKey::new("song-1"), chart: ChartKey::new("digest-1") }
}

/// The stage's plan as an honest device works it out: the stage's seed.
fn honest() -> BattlePlan {
    let seed = seed_for(&RoomId::new(ROOM), STAGE, &content().chart);
    plan_under(ATTACKS.id, 20, seed, |j| j % 2 == 0).with_at_once(Some(3))
}

/// A bogus plan of the stage: the right seed and shock count, any schedule.
fn bogus() -> BattlePlan {
    let seed = seed_for(&RoomId::new(ROOM), STAGE, &content().chart);
    plan_under(ATTACKS.id, 20, seed, |j| j % 5 == 4).with_at_once(Some(3))
}

/// A device, behaving as today's client does with its plan.
struct Device {
    who: Identity,
    id: ParticipantId,
    seq: u64,
    link: OnlineAuthority<FakeSocket, ManualClock>,
    server: SharedFake,
    /// The plan this device worked out, once it has (none: still loading).
    plan: Option<BattlePlan>,
    /// The picker's or an operator's device: offers at once.
    privileged: bool,
    /// When it last offered, and whether that was refused for a reason
    /// that may pass (today's `Offered`).
    offered: Option<(u64, bool)>,
    news: Vec<LiveNews>,
    gone: bool,
    /// The client of round R3M: whether it may offer is the room's own
    /// reading (`RoomState::may_offer_plan`), so that a bot's or a
    /// watch-only member's device offers nothing.
    fixed: bool,
    /// The plans it sent.
    sent: usize,
}

impl Device {
    fn send(&mut self, cmd: Command) {
        self.seq += 1;
        let base = self.link.room().map(|r| r.revision);
        self.link.submit(ClientEnvelope::new(ClientId::new(format!("c{}", self.id.0)), self.seq, base, cmd));
    }

    fn pump(&mut self, now: u64) {
        if self.gone {
            return;
        }
        if self.link.wants_ticket() {
            self.link.ticket_asked();
            let t = self.server.borrow_mut().ticket(&self.who);
            self.link.ticket(t.map_err(|_| TicketProblem::NotAMember));
        }
        let _ = self.link.poll();
        let news = self.link.live_mut().take_news();
        for n in &news {
            if let LiveNews::Refused(
                LiveRefusal::OfferTooSoon { .. } | LiveRefusal::NotPicker { .. } | LiveRefusal::UnknownStage { .. },
            ) = n
                && let Some((_, refused)) = self.offered.as_mut()
            {
                *refused = true;
            }
        }
        self.news.extend(news);
        self.offer(now);
    }

    /// `RoomClient::sync_live`'s offer, as released.
    fn offer(&mut self, now: u64) {
        let Some(plan) = self.plan.clone() else { return };
        let Some(room) = self.link.room() else { return };
        let Some(s) = room.stage(STAGE) else { return };
        if s.content.as_ref().is_none_or(|c| c.battle.is_some()) {
            return;
        }
        let room_now = self.link.room_now().unwrap_or(Millis(now));
        let may = if self.fixed {
            room.may_offer_plan(self.id, STAGE, room_now)
        } else {
            self.privileged || room.plan_offers_open(STAGE, room_now)
        };
        let due = match self.offered {
            None => true,
            Some((at, refused)) => refused && now.saturating_sub(at) >= PLAN_OFFERS.again_ms,
        };
        if may && due {
            self.offered = Some((now, false));
            self.sent += 1;
            self.link.live_mut().send(ClientLive::OfferPlan { stage: STAGE, plan: Box::new(plan) });
        }
    }
}

struct Room {
    clock: ManualClock,
    server: SharedFake,
    devices: Vec<Device>,
}

impl Room {
    fn now(&self) -> u64 {
        self.clock.now().0
    }

    fn run(&mut self, ms: u64) {
        let end = self.now() + ms;
        while self.now() < end {
            self.clock.advance(STEP_MS);
            let now = self.now();
            for d in &mut self.devices {
                d.pump(now);
            }
            self.server.borrow_mut().pump();
        }
    }

    fn state(&self) -> RoomState {
        self.server.borrow().state().clone()
    }

    fn room_plan(&self) -> Option<PlanDigest> {
        self.state().stage(STAGE)?.content.as_ref()?.battle.clone()
    }

    fn device(&mut self, name: &str) -> &mut Device {
        self.devices.iter_mut().find(|d| d.who.as_str().ends_with(name)).unwrap()
    }

    fn id(&self, name: &str) -> ParticipantId {
        self.devices.iter().find(|d| d.who.as_str().ends_with(name)).unwrap().id
    }

    /// Every device whose plan is the room's prepares, loads and readies;
    /// a device that worked out another reports its mismatch (as
    /// `finish_mismatch` does). Run until the stage starts.
    fn everyone_loads(&mut self) {
        let room = self.room_plan().expect("a plan stands");
        let rev = self.state().stage(STAGE).unwrap().readiness_rev;
        for d in &mut self.devices {
            let Some(plan) = d.plan.clone() else { continue };
            let playing = self
                .server
                .borrow()
                .state()
                .member(d.id)
                .is_some_and(|m| m.intent == Intent::Play);
            if plan.digest == room {
                d.link.live_mut().send(ClientLive::Prepared {
                    stage: STAGE,
                    horizon_us: 2_000_000,
                    plan: Some(room.clone()),
                });
                d.send(Command::ReportLoading { stage: STAGE, readiness_rev: rev, loading: Loading::Loaded });
                if playing {
                    d.send(Command::SetReady { stage: STAGE, readiness_rev: rev, ready: true });
                }
            } else {
                d.send(Command::ReportLoading {
                    stage: STAGE,
                    readiness_rev: rev,
                    loading: Loading::Failed { code: "plan_mismatch".into() },
                });
            }
        }
        for _ in 0..200 {
            if !matches!(self.state().phase, Phase::Preparing { .. }) {
                break;
            }
            self.run(500);
        }
    }

    fn lineup(&self) -> std::collections::BTreeSet<ParticipantId> {
        self.state().stage(STAGE).and_then(|s| s.play.as_ref()).map(|p| p.lineup.clone()).unwrap_or_default()
    }
}

/// How a member joins.
#[derive(Clone, Copy)]
enum Joins {
    Play,
    Watch,
    WatchOnly,
}

/// A live room with attacks owned by `p:host` (the picker), the others
/// joined as `others` says (a `bot:` name a bot), everyone connected,
/// song 1 picked and available: the readiness window open.
fn room(others: &[(&str, Joins)]) -> Room {
    room_of("p:host", others, false)
}

/// [`room`] owned by `owner` (`bot:` a bot), every device today's client
/// or, `fixed`, round R3M's.
fn room_of(owner: &str, others: &[(&str, Joins)], fixed: bool) -> Room {
    let clock = ManualClock::new(1_000_000);
    let owner = Identity::new(owner);
    let server = FakeServer::hosted(ROOM, owner.clone(), "Host", RoomPolicy::default().with_live(), clock.clone())
        .shared();
    let device = |who: Identity, id: ParticipantId, privileged: bool| Device {
        who,
        id,
        seq: 0,
        link: {
            let mut l = OnlineAuthority::new(RoomId::new(ROOM), FakeSocket::new(server.clone()), clock.clone());
            l.live_mut().set_me(id);
            l
        },
        server: server.clone(),
        plan: None,
        privileged,
        offered: None,
        news: Vec::new(),
        gone: false,
        fixed,
        sent: 0,
    };
    let mut devices = vec![device(owner, ParticipantId(1), true)];
    for &(name, joins) in others {
        let who = if name.starts_with("bot:") { Identity::new(name) } else { Identity::new(format!("p:{name}")) };
        let id = {
            let mut s = server.borrow_mut();
            match joins {
                Joins::Play => s.join(who.clone(), name, Intent::Play),
                Joins::Watch => s.join(who.clone(), name, Intent::Watch),
                Joins::WatchOnly => s.join_watch_only(who.clone(), name),
            }
            .unwrap()
        };
        devices.push(device(who, id, false));
    }
    let mut r = Room { clock, server, devices };
    r.run(2_000);
    let mut rules = MatchRules::hosted();
    rules.seats = 8;
    rules.set_attacks(true);
    // A CPU, so that a stage of one person still has two competitors.
    rules.cpu.mode = ddi_room::CpuMode::Roster;
    rules.cpu.roster = vec![ddi_room::OpponentSpec {
        level: 5,
        seed: 7,
        personality: None,
        name: Some("Cpu".into()),
        targeting: None,
    }];
    r.devices[0].send(Command::SaveNextRules { rules });
    r.run(500);
    r.devices[0].send(Command::Pick { content: content(), card: None });
    r.run(500);
    r.server
        .borrow_mut()
        .authority(Command::SetContentStatus {
            stage: STAGE,
            status: ContentStatus::Available,
            share: Some("abc12345".into()),
        })
        .unwrap();
    r.run(200);
    assert!(r.state().window_opened(STAGE).is_some(), "{:?}", r.state().phase);
    r
}

/// The report's scenario: the picker's device is slow (its song still
/// loading), a member's modified client offers a bogus plan the moment the
/// offers open, and so do a bot and a watch-only member backing it. The
/// bogus plan never stands; the honest one stands once two people's
/// devices offered it (a player's and a watcher's), and everyone honest
/// plays. Under `plan-offers-v1` the bogus offer stood at once and every
/// honest device sat the stage out.
#[test]
fn a_bogus_offer_from_one_member_never_stands_and_the_honest_plan_does() {
    let mut r = room(&[
        ("mallory", Joins::Play),
        ("honest", Joins::Play),
        ("wes", Joins::Watch),
        ("bot:b", Joins::Play),
        ("olive", Joins::WatchOnly),
    ]);
    // Mallory, the bot and Olive all offer the bogus plan; Honest and Wes
    // the honest one, a moment later (a slower device).
    for name in ["mallory", "bot:b", "olive"] {
        r.device(name).plan = Some(bogus());
    }
    r.run(PLAN_OFFERS.wait_ms + 1_000);
    assert_eq!(r.room_plan(), None, "one person's bogus plan never stands");
    for name in ["mallory", "bot:b", "olive"] {
        assert!(
            r.device(name).news.iter().any(|n| matches!(n, LiveNews::Refused(LiveRefusal::OfferTooSoon { .. }))),
            "{name}: answered as not yet"
        );
    }
    r.device("honest").plan = Some(honest());
    r.run(1_000);
    assert_eq!(r.room_plan(), None, "one honest offer alone is kept, not set");
    r.device("wes").plan = Some(honest());
    r.run(PLAN_OFFERS.again_ms + 1_000);
    assert_eq!(r.room_plan(), Some(honest().digest), "two people's devices agreed");
    // The picker's device, late, agrees; the room's plan stands.
    r.device("host").plan = Some(honest());
    r.run(1_000);
    assert_eq!(r.room_plan(), Some(honest().digest));
    r.everyone_loads();
    let lineup = r.lineup();
    for name in ["host", "honest"] {
        assert!(lineup.contains(&r.id(name)), "{name} plays: {lineup:?}");
    }
    assert!(!lineup.contains(&r.id("mallory")), "the bogus plan's device sits out");
}

/// The bogus plan backed by the same person again (one device or two of
/// one person's are one participant), a bot and a watch-only member: never
/// two people. The picker's offer, when it comes, replaces it at once.
#[test]
fn a_picker_offer_stands_at_once_over_kept_offers() {
    let mut r = room(&[("mallory", Joins::Play), ("bot:b", Joins::Play), ("olive", Joins::WatchOnly), ("ana", Joins::Play)]);
    for name in ["mallory", "bot:b", "olive"] {
        r.device(name).plan = Some(bogus());
    }
    r.run(PLAN_OFFERS.wait_ms + 3 * PLAN_OFFERS.again_ms);
    assert_eq!(r.room_plan(), None);
    r.device("host").plan = Some(honest());
    r.run(500);
    assert_eq!(r.room_plan(), Some(honest().digest), "the picker's offer stands at once");
    r.device("ana").plan = Some(honest());
    r.everyone_loads();
    let lineup = r.lineup();
    assert!(lineup.contains(&r.id("host")) && lineup.contains(&r.id("ana")), "{lineup:?}");
}

/// A room of two whose picker's device never offers (its song failed to
/// load): the other person's lone offer stands once the stage's loading
/// grace has run out, as revision 24 meant, and they play (beside the
/// match's CPU).
#[test]
fn a_room_of_two_with_a_silent_picker_still_starts() {
    let mut r = room(&[("ana", Joins::Play)]);
    let rev = r.state().stage(STAGE).unwrap().readiness_rev;
    r.devices[0].send(Command::ReportLoading {
        stage: STAGE,
        readiness_rev: rev,
        loading: Loading::Failed { code: "download".into() },
    });
    r.device("ana").plan = Some(honest());
    r.run(PLAN_OFFERS.wait_ms + 2_000);
    assert_eq!(r.room_plan(), None, "kept while the loading grace runs");
    let opened = r.state().window_opened(STAGE).unwrap();
    let grace = r.state().policy.readiness.loading_grace_ms;
    let until = opened.0 + grace + PLAN_OFFERS.again_ms + 1_000;
    while r.now() < until && r.room_plan().is_none() {
        r.run(500);
    }
    assert_eq!(r.room_plan(), Some(honest().digest), "the lone offer stood after the grace");
    assert!(r.now() >= opened.0 + grace, "not before the grace ran out");
    r.everyone_loads();
    assert!(r.lineup().contains(&r.id("ana")), "{:?} {:?}", r.lineup(), r.state().phase);
}

/// One person's two devices (two sockets, one participant) offering the
/// same bogus plan are one person: it never stands.
#[test]
fn two_devices_of_one_person_are_one_offer() {
    let mut r = room(&[("mallory", Joins::Play), ("ana", Joins::Play)]);
    let second = Device {
        who: Identity::new("p:mallory"),
        id: r.id("mallory"),
        seq: 1_000,
        link: {
            let mut l = OnlineAuthority::new(RoomId::new(ROOM), FakeSocket::new(r.server.clone()), r.clock.clone());
            l.live_mut().set_me(r.id("mallory"));
            l
        },
        server: r.server.clone(),
        plan: Some(bogus()),
        privileged: false,
        offered: None,
        news: Vec::new(),
        gone: false,
        fixed: false,
        sent: 0,
    };
    r.devices.push(second);
    r.device("mallory").plan = Some(bogus());
    r.run(PLAN_OFFERS.wait_ms + 4 * PLAN_OFFERS.again_ms);
    assert_eq!(r.room_plan(), None);
}

/// Two people who agree set it as soon as the second offers: today's
/// clients offer, are told "not yet", offer again, and converge.
#[test]
fn todays_clients_converge_on_two_peoples_offers() {
    let mut r = room(&[("ana", Joins::Play), ("bob", Joins::Play)]);
    r.devices[0].gone = true;
    r.device("ana").plan = Some(honest());
    r.device("bob").plan = Some(honest());
    r.run(PLAN_OFFERS.wait_ms + PLAN_OFFERS.again_ms + 1_000);
    assert_eq!(r.room_plan(), Some(honest().digest));
}

/// Who may offer is one reading (round R3M, `RoomState::may_offer_plan`):
/// a device of round R3M offers only where it is true, and a bot's or a
/// watch-only member's never; the rooms of the tests above, played with
/// those devices, set the same plans. A room of one person beside bots
/// whose picker is silent still gets the person's lone offer once the
/// loading grace ran out, with today's devices and with R3M's; a bot
/// that picks still has its plan stand at once.
#[test]
fn round_r3m_devices_offer_only_where_they_may_and_get_the_same_plans() {
    for fixed in [false, true] {
        // The bogus plan backed by a bot and a watch-only member, the
        // honest one by two people.
        let mut r = room_of(
            "p:host",
            &[("mallory", Joins::Play), ("honest", Joins::Play), ("wes", Joins::Watch), ("bot:b", Joins::Play), ("olive", Joins::WatchOnly)],
            fixed,
        );
        for name in ["mallory", "bot:b", "olive"] {
            r.device(name).plan = Some(bogus());
        }
        r.run(PLAN_OFFERS.wait_ms + 1_000);
        r.device("honest").plan = Some(honest());
        r.device("wes").plan = Some(honest());
        r.run(PLAN_OFFERS.again_ms + 1_000);
        assert_eq!(r.room_plan(), Some(honest().digest), "fixed {fixed}");
        for name in ["bot:b", "olive"] {
            let sent = r.device(name).sent;
            assert_eq!(sent == 0, fixed, "fixed {fixed}: {name} sent {sent}");
        }
        assert!(r.device("mallory").sent > 0 && r.device("honest").sent > 0);

        // One person and bots, the picker silent (its load failed).
        let mut r = room_of("p:host", &[("ana", Joins::Play), ("bot:b", Joins::Play), ("bot:c", Joins::Play)], fixed);
        let rev = r.state().stage(STAGE).unwrap().readiness_rev;
        r.devices[0].send(Command::ReportLoading {
            stage: STAGE,
            readiness_rev: rev,
            loading: Loading::Failed { code: "download".into() },
        });
        for name in ["ana", "bot:b", "bot:c"] {
            r.device(name).plan = Some(honest());
        }
        let opened = r.state().window_opened(STAGE).unwrap();
        let grace = r.state().policy.readiness.loading_grace_ms;
        let until = opened.0 + grace + PLAN_OFFERS.again_ms + 1_000;
        while r.now() < until && r.room_plan().is_none() {
            r.run(500);
        }
        assert_eq!(r.room_plan(), Some(honest().digest), "fixed {fixed}: the lone offer stood");
        for name in ["bot:b", "bot:c"] {
            let sent = r.device(name).sent;
            assert_eq!(sent == 0, fixed, "fixed {fixed}: {name} sent {sent}");
        }
        r.everyone_loads();
        assert!(r.lineup().contains(&r.id("ana")));

        // A bot that picks: its plan stands at once.
        let mut r = room_of("bot:host", &[("ana", Joins::Play)], fixed);
        r.device("bot:host").plan = Some(honest());
        r.run(500);
        assert_eq!(r.room_plan(), Some(honest().digest), "fixed {fixed}: the picking bot's plan");
    }
}

/// The room's side and the device read who may offer alike: an offer from
/// someone `RoomState::may_offer_plan` refuses never stands nor is kept
/// (whoever seconds it), and one it allows stands at once (the picker's,
/// an operator's) or is kept.
#[test]
fn the_room_takes_offers_only_from_those_who_may_offer() {
    let r = room(&[("ana", Joins::Play), ("bob", Joins::Play), ("bot:b", Joins::Play), ("olive", Joins::WatchOnly), ("wes", Joins::Watch)]);
    let state = r.state();
    let opened = state.window_opened(STAGE).unwrap();
    for now in [opened, opened.after(PLAN_OFFERS.wait_ms)] {
        for d in &r.devices {
            let mut live = ddi_room::live::LiveServer::new(ddi_room::live::LIVE_V2);
            let may = state.may_offer_plan(d.id, STAGE, now);
            let out = live.receive(&state, d.id, ClientLive::OfferPlan { stage: STAGE, plan: Box::new(honest()) }, now);
            let stands = !out.commands.is_empty();
            assert_eq!(stands, state.plan_offer_stands(d.id), "{}", d.who.as_str());
            if !may {
                assert!(!stands, "{}", d.who.as_str());
                // Nor kept: the same plan then offered by one other who
                // may second it does not stand.
                for other in r.devices.iter().filter(|o| o.id != d.id && state.seconds_plans(o.id)) {
                    let mut live = ddi_room::live::LiveServer::new(ddi_room::live::LIVE_V2);
                    let offer = || ClientLive::OfferPlan { stage: STAGE, plan: Box::new(honest()) };
                    let _ = live.receive(&state, d.id, offer(), now);
                    let out = live.receive(&state, other.id, offer(), now);
                    assert!(out.commands.is_empty(), "{} seconded by {}", d.who.as_str(), other.who.as_str());
                }
            }
        }
        // Two who may and second each other: it stands once the offers
        // are open.
        let mut live = ddi_room::live::LiveServer::new(ddi_room::live::LIVE_V2);
        let _ = live.receive(&state, r.id("ana"), ClientLive::OfferPlan { stage: STAGE, plan: Box::new(honest()) }, now);
        let out = live.receive(&state, r.id("bob"), ClientLive::OfferPlan { stage: STAGE, plan: Box::new(honest()) }, now);
        assert_eq!(!out.commands.is_empty(), state.may_offer_plan(r.id("bob"), STAGE, now));
    }
    assert!(!state.may_offer_plan(r.id("bot:b"), STAGE, opened.after(PLAN_OFFERS.wait_ms)));
    assert!(!state.may_offer_plan(r.id("olive"), STAGE, opened.after(PLAN_OFFERS.wait_ms)));
    assert!(state.may_offer_plan(r.id("wes"), STAGE, opened.after(PLAN_OFFERS.wait_ms)));
    assert!(state.may_offer_plan(ParticipantId(1), STAGE, opened));
}

/// The room takes a plan by the shocks its stage is played under, as the
/// planner and the devices make it (`RoomState::stage_rules`, round R3M):
/// a stage of the match running while the next match's draft says
/// another number, and the two states where reading the match running
/// whatever the phase differed (a stage still in the match after it went
/// back to the lobby; a stage listed, not yet in the match, outside it),
/// which no command reaches today but a state may hold.
#[test]
fn a_plan_is_taken_by_the_shocks_its_stage_is_played_under() {
    let mut r = room(&[("ana", Joins::Play)]);
    let mut next = r.state().next.rules.clone();
    next.shocks = ddi_room::ShocksPerAttack::Eight;
    r.devices[0].send(Command::SaveNextRules { rules: next });
    r.run(500);
    let state = r.state();
    let running = state.current.as_ref().unwrap().rules_for(STAGE).shocks;
    assert_ne!(running, state.next.rules.shocks, "the draft differs from the match");
    let seed = seed_for(&RoomId::new(ROOM), STAGE, &content().chart);
    let check = |state: &RoomState, what: &str| {
        let want = state.stage_rules(STAGE).shocks.count();
        for shocks in [2, 4, 6, 8] {
            let plan = plan_of(ATTACKS.id, 20, seed, shocks, |j| j % 2 == 0).with_at_once(Some(3));
            let mut live = ddi_room::live::LiveServer::new(ddi_room::live::LIVE_V2);
            let now = state.window_opened(STAGE).unwrap_or(Millis(0));
            let out = live.receive(state, ParticipantId(1), ClientLive::OfferPlan { stage: STAGE, plan: Box::new(plan) }, now);
            assert_eq!(!out.commands.is_empty(), shocks == want, "{what}: a plan of {shocks} shocks, the stage's {want}: {:?}", out.reply);
        }
    };
    check(&state, "the match running");
    let mut lobby = state.clone();
    lobby.phase = Phase::Lobby;
    check(&lobby, "back in the lobby");
    let mut listed = state.clone();
    let m = listed.current.as_mut().unwrap();
    let at = m.stage_index(STAGE).unwrap();
    let stage = m.stages.remove(at);
    listed.playlist.push(stage);
    check(&listed, "listed outside the lobby");
}
