//! A stand-in for the private server's room, for tests: the same reducer
//! in process ([`LocalAuthority`], which keeps each client's last sequence
//! number as the server does), reached through [`FakeSocket`]s that carry
//! every frame as JSON text both ways, as a WebSocket does. Faults can be
//! put in the way of what the room sends a person ([`Fault`]): delay,
//! duplicate, drop, reorder, an old revision sent again, and the socket
//! closed with a code (4401 to ask for signing in again).
//!
//! It is the room as `RoomDO` keeps it, cut to what a client sees: a
//! socket opens with a one-use ticket, its member Connected and the room
//! sent at once; each accepted revision's events to every socket; the
//! answer (and, after a stale refusal, the room) to the sender; a
//! [`Resync`](crate::Resync) answered with the room; an accepted `Leave`
//! closes the socket with 4000; a socket gone makes its member
//! Reconnecting, and with a grace set ([`FakeServer::set_grace`]: the
//! server's reconnect grace; none by default) Disconnected once it has
//! passed; a room that ended ([`RoomState::closed`]) closes every socket
//! with 4410 and opens none. Not the server: no HTTP; its links'
//! previews and the audience join are answered as the server's bodies
//! (`invites.rs`).
//!
//! Live play (`crate::live`) where the room's policy has it: the room's
//! live side ([`LiveServer`], the same the server runs) beside the
//! reducer, its commands applied as the authority's, its frames to every
//! socket that said hello, binary messages both ways. A live message to a
//! room without it closes the socket with 4400, as an authority that
//! predates it would. Each socket may be given a latency
//! ([`FakeServer::set_latency`]: a floor and a jitter each way, in order
//! as a stream keeps it) and faults on what it sends
//! ([`FakeServer::fault_uplink`]: delay, drop).

use crate::authority::{Clock, LocalAuthority, ManualClock, RoomAuthority};
use crate::command::{Command, Event, Rejection};
use crate::ids::{ClientId, Identity, Millis, ParticipantId, RoomId};
use crate::live::server::{BuiltFrame, LiveOut, LiveReply, LiveServer};
use crate::live::plan::{BattlePlan, PlanAsk};
use crate::live::{ClientLive, ServerLiveEnvelope};
use crate::member::{Connection, Intent};
use crate::online::{Message, Transport, TransportEvent, close};
use crate::protocol::{ClientFrame, ServerEnvelope, ServerMessage};
use crate::rules::{ContentSource, MatchRules, RoomPolicy};
use crate::state::RoomState;
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

mod audience;
mod invites;
pub use audience::{AudienceStats, FakeAudienceSocket};
pub use invites::{FAKE_ANONYMOUS, FakeLinks, HttpRoom, LinkKind};

/// Something done to the frames the room sends one person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The next frame arrives this much later.
    Delay(u64),
    /// The next frame arrives twice.
    Duplicate,
    /// The next frame never arrives.
    Drop,
    /// The next two frames arrive in the other order.
    Reorder,
    /// After the next frame, the last events frame before it again.
    Stale,
    /// The socket is closed with this code now.
    Close(u16),
    /// From now on the socket carries nothing either way and is never
    /// closed (a proxy that swallows its frames, a phone that lost its
    /// network without a word): only the client can notice
    /// (`crate::online::KEEPALIVE_V0`).
    Silent,
}

/// What a socket carries down: a message, or its close.
#[derive(Clone)]
enum Frame {
    Text(String),
    Binary(Vec<u8>),
    Close(u16),
}

impl From<Message> for Frame {
    fn from(m: Message) -> Frame {
        match m {
            Message::Text(t) => Frame::Text(t),
            Message::Binary(b) => Frame::Binary(b),
        }
    }
}

/// A socket's latency: each message's one-way delay is the floor plus up
/// to the jitter, drawn from the seed; messages keep their order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Latency {
    pub down_ms: u64,
    pub down_jitter_ms: u64,
    pub up_ms: u64,
    pub up_jitter_ms: u64,
    pub seed: u64,
}

impl Latency {
    fn draw(&mut self, floor: u64, jitter: u64) -> u64 {
        let z = crate::ids::splitmix64(self.seed);
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        floor + if jitter == 0 { 0 } else { z % (jitter + 1) }
    }
}

/// A clock for a client of the fake room: the room's own, `offset_ms`
/// ahead (negative: behind), as a device's clock would be.
#[derive(Clone, Debug)]
pub struct OffsetClock {
    pub base: ManualClock,
    pub offset_ms: i64,
}

impl Clock for OffsetClock {
    fn now(&self) -> Millis {
        Millis(self.base.now().0.saturating_add_signed(self.offset_ms))
    }
}

struct Conn {
    participant: ParticipantId,
    /// Frames on their way, each with when it arrives.
    queue: VecDeque<(u64, Frame)>,
    faults: VecDeque<Fault>,
    /// The last events frame sent, for [`Fault::Stale`].
    last_events: Option<String>,
    /// A frame held back to swap with the next ([`Fault::Reorder`]).
    held: Option<String>,
    open: bool,
    /// The server closed it: its close frame is on its way.
    closing: bool,
    /// It said hello (`ClientLive::Hello`): it gets the frames.
    live: bool,
    latency: Option<Latency>,
    /// When its last frame arrives (a later one never overtakes it).
    last_down: u64,
    /// What it sent, on its way, with when each arrives.
    uplink: VecDeque<(u64, Message)>,
    up_faults: VecDeque<Fault>,
    /// [`Fault::Silent`].
    silent: bool,
}

/// A fake server's planner: the plan of an ask's stage, or why none.
pub type Planner = Box<dyn FnMut(&RoomState, &PlanAsk) -> Result<BattlePlan, String>>;

/// The fake room. Share it ([`FakeServer::shared`]) between the sockets.
pub struct FakeServer {
    authority: LocalAuthority<ManualClock>,
    clock: ManualClock,
    conns: BTreeMap<u64, Conn>,
    next_conn: u64,
    next_ticket: u64,
    /// The room model revision this fake authority runs
    /// ([`crate::ROOM_MODEL_REVISION`] unless a test sets one ahead or
    /// behind, [`FakeServer::set_model`]).
    model: u32,
    tickets: BTreeMap<String, ParticipantId>,
    /// Faults for the next socket a person opens, by participant.
    pending_faults: BTreeMap<ParticipantId, Vec<Fault>>,
    /// How long a member whose socket is gone stays Reconnecting before
    /// they are Disconnected; none: for ever, as before.
    grace_ms: Option<u64>,
    /// When each Reconnecting member becomes Disconnected.
    grace: BTreeMap<ParticipantId, u64>,
    /// The room's live side, where its policy plays live.
    live: Option<LiveServer>,
    /// Latencies and uplink faults for the next sockets people open.
    pending_latency: BTreeMap<ParticipantId, Latency>,
    pending_up_faults: BTreeMap<ParticipantId, Vec<Fault>>,
    /// The stage in play whose live part a restart lost
    /// ([`FakeServer::restart_live`]), while the room is still on it.
    lost: Option<crate::StageId>,
    /// The room's audience (`crate::audience`), where its policy has one:
    /// its audience side, relays and seats (`audience.rs`).
    audience: Option<audience::FakeAudience>,
    /// The room's name as the server keeps it beside the state (the
    /// audience's view says it).
    room_name: String,
    /// Its three links (`invites.rs`).
    links: FakeLinks,
    /// What the live side asked to be logged (a CPU's reports two devices
    /// computed differently), in order.
    notes: Vec<String>,
    /// The server's planner (room model revision 25,
    /// `crate::live::plan::AuthorityPlans`), where a test gives one
    /// ([`FakeServer::set_planner`]); none answers every ask "no plan", so
    /// a room's plans are its members' offers, the fallback.
    planner: Option<Planner>,
    /// How long the planner takes to answer ([`FakeServer::set_planner_delay`]).
    planner_delay_ms: u64,
    /// The planner's answers on their way: when each arrives.
    plan_answers: Vec<(u64, PlanAsk, Result<BattlePlan, String>)>,
    /// Every plan the live side asked for, in order.
    plan_asks: Vec<PlanAsk>,
    /// The plans each member's device offered (`ClientLive::OfferPlan`),
    /// counted.
    plan_offers: BTreeMap<ParticipantId, usize>,
    /// Messages the room has read: binary, text, and of the binary the
    /// CPUs' news (`crate::live::cpus`): what the platform bills.
    incoming: (u64, u64, u64),
    /// Keep-alives answered without the room reading them.
    auto_answered: u64,
    /// Members' usage reports as the server reads them (`None`: one
    /// refused whole), never read by the room (`crate::client_stats`).
    usage: Vec<(ParticipantId, Option<crate::client_stats::ClientStats>)>,
    /// The server's bounds on a member's sockets and tickets, where a
    /// test turns them on ([`FakeServer::set_bounds`]).
    bounds: Option<Bounds>,
    /// Each member's tickets' times in the last minute (ms), for the
    /// tickets' bound.
    tickets_issued: BTreeMap<ParticipantId, VecDeque<u64>>,
    /// The identities whose sessions are administrators' now
    /// ([`FakeServer::set_admin`]).
    admins: std::collections::BTreeSet<Identity>,
    /// The identities whose sessions ended ([`FakeServer::sign_out`]):
    /// their tickets refused 401 as the server refuses them.
    signed_out: std::collections::BTreeSet<Identity>,
    /// Who has which listed songs, by socket (`crate::live::have`): in
    /// memory beside the sockets, as the server keeps it.
    haves: crate::live::Haves,
    /// The identities the host's Twitch lists bar (revision 18, a fake
    /// Twitch's answers, [`FakeServer::bar`]): refused at a join and a
    /// ticket and removed at a sweep while the room's mirror is on.
    barred: std::collections::BTreeSet<Identity>,
    /// What each person's Twitch access grants (the features' words,
    /// `bans`, `blocks`, `chat`), as the server's `TwitchLink` would say
    /// ([`FakeServer::grant_twitch`]): `POST /rooms/<id>/twitch` answers
    /// `409 scope_missing` for what it lacks.
    pub(crate) twitch_grants: BTreeMap<Identity, Vec<String>>,
}

/// The server's bounds on one member (`../ddi-server`'s `room.rs`,
/// server-5): the sockets they may have open at once, the oldest closed
/// with [`CLOSE_TOO_MANY_SOCKETS`] when one more opens (so a reconnect
/// always gets in), and the socket tickets they may be given a minute
/// for the room, one more answered `429 too_many_tickets`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub sockets: usize,
    pub tickets_a_minute: u32,
}

impl Bounds {
    /// The server's own (`SOCKETS_A_PARTICIPANT`, `TICKETS_A_MINUTE`).
    pub const SERVER: Bounds = Bounds {
        sockets: 4,
        tickets_a_minute: 30,
    };
}

/// The close code of a member's oldest socket closed for a newer one
/// (the server's `CLOSE_TOO_MANY_SOCKETS`): since round P1b an end
/// (`LinkState::OpenedElsewhere`): the device it closed stops until its
/// person asks for it back.
pub const CLOSE_TOO_MANY_SOCKETS: u16 = crate::online::close::OPENED_ELSEWHERE;

/// How long a ticket lasts, and the window its bound counts over (ms).
const TICKET_TTL_MS: u64 = 60_000;

pub type SharedFake = Rc<RefCell<FakeServer>>;

impl FakeServer {
    /// What the live side asked to be logged so far.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// The messages the room has read so far: binary, text, and of the
    /// binary the CPUs' news.
    pub fn incoming(&self) -> (u64, u64, u64) {
        self.incoming
    }

    /// The keep-alives answered by the runtime itself, never read by the
    /// room (`crate::online::KEEPALIVE_V0`).
    pub fn auto_answered(&self) -> u64 {
        self.auto_answered
    }

    /// The usage reports members' sockets sent, as the server reads them
    /// (`None`: refused whole); the room never reads them, nor answers.
    pub fn usage_reports(&self) -> &[(ParticipantId, Option<crate::client_stats::ClientStats>)] {
        &self.usage
    }

    /// A hosted room (as the server makes one: `MatchRules::hosted_for`
    /// its policy, content shared) owned by `owner`, not connected yet.
    pub fn hosted(
        room: &str,
        owner: Identity,
        name: &str,
        policy: RoomPolicy,
        clock: ManualClock,
    ) -> Self {
        let rules = MatchRules::hosted_for(&policy);
        let state = RoomState::new(
            RoomId::new(room),
            owner,
            name.into(),
            policy,
            rules,
            ContentSource::Shared,
        );
        let mut fake = Self::with_state(state, clock);
        let _ = fake.authority(Command::SetConnection {
            participant: ParticipantId(1),
            connection: Connection::Joining,
        });
        fake
    }

    pub fn with_state(state: RoomState, clock: ManualClock) -> Self {
        let live = state
            .policy
            .live
            .as_ref()
            .and_then(|l| l.rules())
            .map(LiveServer::new);
        let audience = state
            .policy
            .audience
            .as_ref()
            .and_then(|a| a.rules())
            .map(audience::FakeAudience::new);
        let room_name = state.room.0.clone();
        let mut authority = LocalAuthority::new(state, clock.clone());
        // The constructor's snapshot is no one's.
        let _ = authority.poll();
        Self {
            authority,
            clock,
            conns: BTreeMap::new(),
            next_conn: 1,
            next_ticket: 1,
            model: crate::ROOM_MODEL_REVISION,
            tickets: BTreeMap::new(),
            pending_faults: BTreeMap::new(),
            grace_ms: None,
            grace: BTreeMap::new(),
            live,
            pending_latency: BTreeMap::new(),
            pending_up_faults: BTreeMap::new(),
            lost: None,
            links: FakeLinks::of(&room_name),
            notes: Vec::new(),
            plan_offers: BTreeMap::new(),
            planner: None,
            planner_delay_ms: 0,
            plan_answers: Vec::new(),
            plan_asks: Vec::new(),
            incoming: (0, 0, 0),
            auto_answered: 0,
            usage: Vec::new(),
            bounds: None,
            tickets_issued: BTreeMap::new(),
            admins: Default::default(),
            signed_out: Default::default(),
            haves: Default::default(),
            barred: Default::default(),
            twitch_grants: Default::default(),
            audience,
            room_name,
        }
    }

    /// `identity` barred by the host's Twitch lists from now on, or no
    /// longer (an unban, a timeout ended: nothing is kept of them), as the
    /// server's checks would answer (revision 18, B4). Nothing happens to
    /// someone inside until the next sweep ([`FakeServer::sweep`]).
    pub fn bar(&mut self, identity: &Identity, barred: bool) {
        if barred {
            self.barred.insert(identity.clone());
        } else {
            self.barred.remove(identity);
        }
    }

    /// Whether the room's mirror keeps `identity` out now: its mirror on,
    /// the identity barred, and someone the mirror checks (never a bot,
    /// never an administrator who observes, B7).
    pub fn bars(&self, identity: &Identity) -> bool {
        let state = self.state();
        let on = state.twitch.as_ref().is_some_and(|t| t.mirror.on());
        let observes = state
            .member_by_identity(identity)
            .is_some_and(|m| !m.left && state.observes(m));
        on && !identity.is_bot() && !observes && self.barred.contains(identity)
    }

    /// The server's sweep (at a pick, and when the mirror is turned on or
    /// replaced, B4): every present member the lists bar removed as the
    /// authority (told to the others as a leave), their sockets closed
    /// 4406. Who was removed.
    pub fn sweep(&mut self) -> Vec<ParticipantId> {
        let barred: Vec<ParticipantId> = self
            .state()
            .members
            .values()
            .filter(|m| m.present_person())
            .filter(|m| m.identity().is_some_and(|i| self.bars(i)))
            .map(|m| m.id)
            .collect();
        for &p in &barred {
            if self.authority(Command::Remove { participant: p }).is_ok() {
                self.close_member(p, close::NOT_ADMITTED);
            }
        }
        barred
    }

    /// The room's Twitch setting made `twitch` at `member`'s asking, as
    /// the server's `POST /rooms/<id>/twitch` gives it (the scopes taken
    /// as checked): a mirror turned on or replaced sweeps the room.
    pub fn set_twitch(
        &mut self,
        member: ParticipantId,
        twitch: Option<crate::TwitchSetting>,
    ) -> Result<Vec<ParticipantId>, Rejection> {
        let before = self.state().twitch.clone();
        self.authority(Command::SetTwitch { member, twitch })?;
        let after = self.state().twitch.clone();
        let swept = after.as_ref().is_some_and(|a| {
            a.mirror.on()
                && before
                    .as_ref()
                    .is_none_or(|b| b.by != a.by || b.mirror < a.mirror)
        });
        Ok(if swept { self.sweep() } else { Vec::new() })
    }

    /// `identity`'s Twitch access grants `features` from now on (a trip
    /// through Twitch done).
    pub fn grant_twitch(&mut self, identity: &Identity, features: &[&str]) {
        self.twitch_grants
            .insert(identity.clone(), features.iter().map(|f| f.to_string()).collect());
    }

    /// `identity`'s Twitch access ended (Twitch refused it, a sign-out
    /// or Disconnect elsewhere), as the server finds it at its mirror's
    /// next check: nothing granted any more, and where the room's Twitch
    /// setting is theirs, its bans off and (round RD2) its chat as it was.
    pub fn end_twitch(&mut self, identity: &Identity) {
        self.twitch_grants.remove(identity);
        let Some(t) = self.state().twitch.clone() else {
            return;
        };
        let theirs = self
            .state()
            .member(t.by)
            .is_some_and(|m| m.identity() == Some(identity));
        if theirs && t.mirror.on() {
            let kept = crate::TwitchSetting {
                mirror: crate::TwitchMirror::Off,
                ..t
            };
            let by = kept.by;
            let _ = self.authority(Command::SetTwitch {
                member: by,
                twitch: kept.on().then_some(kept),
            });
        }
    }

    /// What `identity`'s Twitch access grants, as `/me` says it.
    pub fn twitch_features(&self, identity: &Identity) -> Vec<String> {
        self.twitch_grants.get(identity).cloned().unwrap_or_default()
    }

    /// Every open socket of `participant` closed with `code`.
    fn close_member(&mut self, participant: ParticipantId, code: u16) {
        let theirs: Vec<u64> = self
            .conns
            .iter()
            .filter(|(_, c)| c.open && c.participant == participant)
            .map(|(k, _)| *k)
            .collect();
        for k in theirs {
            self.close_conn(k, code);
        }
    }

    /// The room's name (as its host gave it; the room's id until set).
    pub fn set_room_name(&mut self, name: &str) {
        self.room_name = name.into();
    }

    /// The room's object restarts, as the server's may mid-stage: what
    /// its live side keeps for storage (`LiveServer::durable`) survives,
    /// the stage in play is lost (its streams were in memory). As the
    /// server's `LiveHost` does then, every batch and resume for that
    /// stage is answered `unknown_stage` and the stage gets no frames
    /// while the room is still on it; it settles on its reports.
    pub fn restart_live(&mut self) {
        let Some(live) = self.live.as_ref() else {
            return;
        };
        let rules = live.rules();
        let durable = live.durable();
        self.live = Some(LiveServer::restore(rules, durable));
        self.lost = crate::live::server::live_stage(self.authority.state())
            .filter(|_| {
                matches!(
                    self.authority.state().phase,
                    crate::Phase::Stage { .. } | crate::Phase::SongCompletion { .. }
                )
            })
            .map(|(id, _)| id);
    }

    /// The stage this room's restart lost, while the room is still on it.
    fn lost_now(&mut self) -> Option<crate::StageId> {
        let current = crate::live::server::live_stage(self.authority.state()).map(|(id, _)| id);
        if self.lost.is_some() && self.lost != current {
            self.lost = None;
        }
        self.lost
    }

    /// The room's live side, where it plays live.
    pub fn live(&self) -> Option<&LiveServer> {
        self.live.as_ref()
    }

    /// `participant`'s sockets' latency, from now on (and for the next
    /// one they open).
    pub fn set_latency(&mut self, participant: ParticipantId, latency: Latency) {
        for c in self
            .conns
            .values_mut()
            .filter(|c| c.participant == participant)
        {
            c.latency = Some(latency);
        }
        self.pending_latency.insert(participant, latency);
    }

    /// A fault on what `participant`'s socket sends next (a delay or a
    /// drop).
    pub fn fault_uplink(&mut self, participant: ParticipantId, fault: Fault) {
        match self
            .conns
            .values_mut()
            .find(|c| c.open && c.participant == participant)
        {
            Some(c) => c.up_faults.push_back(fault),
            None => self
                .pending_up_faults
                .entry(participant)
                .or_default()
                .push(fault),
        }
    }

    /// The server's planner from now on (room model revision 25): what it
    /// answers each plan the live side asks for. Without one every ask is
    /// answered "no plan" and the stage's offers open (the fallback).
    pub fn set_planner(&mut self, planner: Planner) {
        self.planner = Some(planner);
    }

    /// How long the planner's answers take to arrive (0: at once).
    pub fn set_planner_delay(&mut self, ms: u64) {
        self.planner_delay_ms = ms;
    }

    /// Every plan the live side asked for, in order.
    pub fn plan_asks(&self) -> &[PlanAsk] {
        &self.plan_asks
    }

    /// How many plans member `who`'s devices offered so far.
    pub fn plan_offers_from(&self, who: ParticipantId) -> usize {
        self.plan_offers.get(&who).copied().unwrap_or(0)
    }

    /// Time passes: what arrived is read, what is due runs.
    pub fn pump(&mut self) {
        self.uplinks();
        self.route(None);
        self.audience_pump();
    }

    /// The server's reconnect grace (`ROOM_RECONNECT_GRACE_MS`, 30 s
    /// there): a member whose last socket is gone is Disconnected once it
    /// has passed without another.
    pub fn set_grace(&mut self, ms: Option<u64>) {
        self.grace_ms = ms;
    }

    pub fn shared(self) -> SharedFake {
        Rc::new(RefCell::new(self))
    }

    pub fn state(&self) -> &RoomState {
        self.authority.state()
    }

    pub fn now(&self) -> u64 {
        self.clock.now().0
    }

    /// `identity`'s session is an administrator's from now on, or no
    /// longer (the server's `ADMIN_TWITCH_IDS`): as the server does since
    /// room model revision 12, a join says it, and a socket opened by a
    /// member whose row says otherwise brings the row to it.
    pub fn set_admin(&mut self, identity: &Identity, admin: bool) {
        if admin {
            self.admins.insert(identity.clone());
        } else {
            self.admins.remove(identity);
        }
    }

    /// `POST /rooms/<id>/join`: admit (or restore) a person, Joining until
    /// their socket opens; a present member is answered as they are.
    pub fn join(
        &mut self,
        identity: Identity,
        name: &str,
        intent: Intent,
    ) -> Result<ParticipantId, Rejection> {
        if let Some(m) = self.state().member_by_identity(&identity)
            && !m.left
        {
            return Ok(m.id);
        }
        // Revision 18: the host's Twitch lists, for a newcomer and for a
        // member who comes back (B4); an administrator only where they
        // come to observe is not (B7: watching, no role).
        let observes = self.admins.contains(&identity) && intent == Intent::Watch;
        if self.bars(&identity) && !observes {
            return Err(Rejection::NotAdmitted);
        }
        let admin = self.admins.contains(&identity);
        let admitted = self.authority.admit(identity, name.into(), admin, intent);
        self.route(None);
        let id = admitted?;
        let _ = self.authority(Command::SetConnection {
            participant: id,
            connection: Connection::Joining,
        });
        Ok(id)
    }

    /// `POST /rooms/<id>/join` with the room's watch-only invite: a
    /// newcomer joins to watch and is held to it
    /// (`Command::SetWatchOnly`); a present member is answered as they
    /// are.
    pub fn join_watch_only(
        &mut self,
        identity: Identity,
        name: &str,
    ) -> Result<ParticipantId, Rejection> {
        let known = self
            .state()
            .member_by_identity(&identity)
            .is_some_and(|m| !m.left);
        let id = self.join(identity, name, Intent::Watch)?;
        if !known {
            self.authority(Command::SetWatchOnly {
                participant: id,
                on: true,
            })?;
        }
        Ok(id)
    }

    /// `POST /rooms/<id>/ticket`: a one-use ticket for a present member
    /// (`Rejection::RoomClosed` for a room that ended: the server's `410
    /// room_closed`).
    /// Run as an authority of room model revision `model` (a server
    /// deployed ahead of this build, for "reload to update", or behind
    /// it, for "the server is being updated").
    pub fn set_model(&mut self, model: u32) {
        self.model = model;
    }

    /// The room model revision its answers say (`model` in the join's,
    /// the ticket's and the audience join's answers, as the server's).
    pub fn model(&self) -> u32 {
        self.model
    }

    /// The server's check of a join's or an audience join's `model`
    /// (`crate::check_model`): the body `{"error":"update_required"}`
    /// with status 409 where it is too old.
    pub fn admit_join(&self, model: Option<u32>) -> Result<(), crate::UpdateRequired> {
        crate::check_model_against(model, self.model)
    }

    /// The server's check of a ticket's `model`
    /// ([`RoomState::admits_model`]): refused (403 `update_required`)
    /// where too old, except while a stage is under way.
    pub fn admit_ticket(&self, model: Option<u32>) -> Result<(), crate::UpdateRequired> {
        self.state().admits_model_against(model, self.model)
    }

    /// `POST /rooms/<id>/ticket` for `identity` answered as the server's
    /// body (`{ticket, expires_at_ms, model}`), or why not.
    pub fn ticket_answer(&mut self, identity: &Identity) -> Result<String, Rejection> {
        let ticket = self.ticket(identity)?;
        Ok(serde_json::json!({
            "ticket": ticket,
            "expires_at_ms": self.now() + 60_000,
            "model": self.model,
        })
        .to_string())
    }

    /// The server's bounds on a member's sockets and tickets turned on
    /// (`Some(Bounds::SERVER)`: as the server keeps them) or off (none,
    /// as a fake starts: every socket and ticket taken).
    pub fn set_bounds(&mut self, bounds: Option<Bounds>) {
        self.bounds = bounds;
    }

    /// `POST /rooms/<id>/ticket` for `identity` as the server answers it
    /// under its bounds: the body, or the status and code of why not
    /// (`403 not_a_member`, `410 room_closed`, and, where
    /// [`FakeServer::set_bounds`] turned the tickets' bound on, `429
    /// too_many_tickets` for one more than it allows in a minute; the
    /// refused asks are not counted, as the server's are not).
    pub fn ticket_bounded(&mut self, identity: &Identity) -> Result<String, (u16, &'static str)> {
        if self.signed_out(identity) {
            return Err((401, "session_expired"));
        }
        let refusal = |r: Rejection| match r {
            Rejection::RoomClosed => (410, "room_closed"),
            Rejection::NotAdmitted => (403, "not_admitted"),
            _ => (403, "not_a_member"),
        };
        if self.state().closed.is_some() {
            return Err((410, "room_closed"));
        }
        let id = self
            .state()
            .member_by_identity(identity)
            .filter(|m| !m.left)
            .map(|m| m.id)
            .ok_or((403, "not_a_member"))?;
        if let Some(b) = self.bounds {
            let now = self.now();
            let issued = self.tickets_issued.entry(id).or_default();
            while issued.front().is_some_and(|t| now - *t >= TICKET_TTL_MS) {
                issued.pop_front();
            }
            if issued.len() >= b.tickets_a_minute as usize {
                return Err((429, "too_many_tickets"));
            }
            issued.push_back(now);
        }
        self.ticket_answer(identity).map_err(refusal)
    }

    /// `identity`'s session ended (expired, signed out in another tab,
    /// cookies cleared): the server's ticket route answers `401
    /// session_expired` ([`FakeServer::ticket_bounded`], the HTTP's
    /// `answer_http`) until [`FakeServer::sign_in`]. The room itself
    /// never knows (its sockets close 4401 only by a fault here).
    pub fn sign_out(&mut self, identity: &Identity) {
        self.signed_out.insert(identity.clone());
    }

    /// `identity` signed in again.
    pub fn sign_in(&mut self, identity: &Identity) {
        self.signed_out.remove(identity);
    }

    /// Whether `identity`'s session ended ([`FakeServer::sign_out`]).
    pub fn signed_out(&self, identity: &Identity) -> bool {
        self.signed_out.contains(identity)
    }

    pub fn ticket(&mut self, identity: &Identity) -> Result<String, Rejection> {
        if self.state().closed.is_some() {
            return Err(Rejection::RoomClosed);
        }
        let id = self
            .state()
            .member_by_identity(identity)
            .filter(|m| !m.left)
            .map(|m| m.id)
            .ok_or(Rejection::NotAMember)?;
        // Revision 18: checked at each ticket too (B4).
        if self.bars(identity) {
            return Err(Rejection::NotAdmitted);
        }
        let t = format!("ticket-{}", self.next_ticket);
        self.next_ticket += 1;
        self.tickets.insert(t.clone(), id);
        Ok(t)
    }

    /// The server's own command (content status, a confirmed result).
    /// The draws' seed (revision 22, `crate::choice`): the server's rolls
    /// are random; the fake's come from this, so a test's draws are exact.
    pub fn set_draw_seed(&mut self, seed: u64) {
        self.authority.set_draw_seed(seed);
    }

    pub fn authority(&mut self, command: Command) -> Result<Vec<Event>, Rejection> {
        let out = self.authority.authority(command);
        self.route(None);
        out
    }

    /// The room put, outside the reducer, into a state another authority
    /// would have it in (one that predates something this reducer does:
    /// a room nobody chooses in while its host is away, say), as one more
    /// revision; every socket is sent the room. For tests of what a
    /// client shows of such a room: this reducer decides the next command
    /// as it does.
    pub fn rewrite(&mut self, f: impl FnOnce(&mut RoomState)) {
        self.route(None);
        let state = self.authority.state_mut();
        f(state);
        state.revision = state.revision.next();
        let snapshot = ServerEnvelope::snapshot(self.state());
        for k in self.open_conns(false) {
            self.push(k, &snapshot);
        }
    }

    /// Faults for what `participant`'s socket gets, from now on (or, with
    /// none open, from the next one).
    pub fn fault(&mut self, participant: ParticipantId, fault: Fault) {
        let now = self.now();
        match self
            .conns
            .values_mut()
            .find(|c| c.open && c.participant == participant)
        {
            Some(conn) => match fault {
                Fault::Close(code) => {
                    conn.queue.push_back((now, Frame::Close(code)));
                }
                Fault::Silent => {
                    conn.silent = true;
                    conn.queue.clear();
                    conn.uplink.clear();
                }
                f => conn.faults.push_back(f),
            },
            None => self
                .pending_faults
                .entry(participant)
                .or_default()
                .push(fault),
        }
    }

    /// The network drops `participant`'s socket (no close frame: 1006).
    pub fn drop_socket(&mut self, participant: ParticipantId) {
        self.fault(participant, Fault::Close(1006));
    }

    /// Open sockets.
    pub fn sockets(&self) -> usize {
        self.conns.values().filter(|c| c.open).count()
    }

    fn connect(&mut self, ticket: &str) -> Option<u64> {
        if self.state().closed.is_some() {
            return None;
        }
        let participant = self.tickets.remove(ticket)?;
        self.grace.remove(&participant);
        let conn = self.next_conn;
        self.next_conn += 1;
        let faults = self.pending_faults.remove(&participant).unwrap_or_default();
        let mut c = Conn {
            participant,
            queue: VecDeque::new(),
            faults: VecDeque::new(),
            last_events: None,
            held: None,
            open: true,
            closing: false,
            live: false,
            latency: self.pending_latency.get(&participant).copied(),
            last_down: 0,
            uplink: VecDeque::new(),
            up_faults: self
                .pending_up_faults
                .remove(&participant)
                .unwrap_or_default()
                .into(),
            silent: false,
        };
        let now = self.now();
        for f in faults {
            match f {
                Fault::Close(code) => c.queue.push_back((now, Frame::Close(code))),
                Fault::Silent => c.silent = true,
                f => c.faults.push_back(f),
            }
        }
        // A member whose session's administrator flag is not their row's:
        // the row is brought to it (the reducer's join of someone there).
        if let Some(m) = self.state().member(participant)
            && let crate::MemberKind::Human { identity, name } = &m.kind
            && m.admin != (self.admins.contains(identity) && !identity.is_bot())
        {
            let (identity, name, intent) = (identity.clone(), name.clone(), m.intent);
            let admin = self.admins.contains(&identity);
            let _ = self.authority.authority(Command::Join {
                identity,
                name,
                admin,
                intent,
            });
        }
        // The others hear of it; the new socket gets the room as it is.
        let _ = self.authority.authority(Command::SetConnection {
            participant,
            connection: Connection::Connected,
        });
        self.route(None);
        self.conns.insert(conn, c);
        let snapshot = ServerEnvelope::snapshot(self.state());
        self.push(conn, &snapshot);
        // The sockets' bound: the member's oldest closed for this one.
        if let Some(b) = self.bounds {
            let theirs: Vec<u64> = self
                .conns
                .iter()
                .filter(|(_, c)| c.open && !c.closing && c.participant == participant)
                .map(|(k, _)| *k)
                .collect();
            let over = theirs.len().saturating_sub(b.sockets);
            for k in theirs.into_iter().take(over) {
                self.close_conn(k, CLOSE_TOO_MANY_SOCKETS);
            }
        }
        Some(conn)
    }

    /// What a client's socket sent: on its way (its latency, its faults),
    /// or read at once.
    fn client_send(&mut self, conn: u64, up: Message) {
        let now = self.now();
        let Some(c) = self.conns.get_mut(&conn).filter(|c| c.open) else {
            return;
        };
        if c.silent {
            return;
        }
        // The keep-alive, answered by the server's runtime itself (a
        // hibernatable WebSocket's auto-response, room model revision
        // 12): the room never reads it.
        if matches!(&up, Message::Text(t) if t == crate::audience::KEEPALIVE) {
            self.auto_answered += 1;
            self.push_frame(
                conn,
                Frame::Text(crate::audience::KEEPALIVE_ANSWER.into()),
                false,
            );
            return;
        }
        // A usage report (room model revision 13): taken or dropped, never
        // the room's, never answered, never a reason to close the socket.
        if let Message::Text(t) = &up
            && let Some(report) = crate::client_stats::read(t)
        {
            let participant = c.participant;
            self.usage.push((participant, report));
            return;
        }
        let mut at = now;
        match c.up_faults.pop_front() {
            Some(Fault::Drop) => return,
            Some(Fault::Delay(ms)) => at = now + ms,
            _ => {}
        }
        if let Some(l) = c.latency.as_mut() {
            at = at.max(now + l.draw(l.up_ms, l.up_jitter_ms));
        }
        if let Some((last, _)) = c.uplink.back() {
            at = at.max(*last);
        }
        if at > now || !c.uplink.is_empty() {
            c.uplink.push_back((at, up));
            return;
        }
        match up {
            Message::Text(t) => self.receive(conn, &t),
            Message::Binary(b) => self.receive_binary(conn, &b),
        }
    }

    /// What arrived by now from every socket, in order.
    fn uplinks(&mut self) {
        let now = self.now();
        loop {
            let next = self
                .conns
                .iter_mut()
                .filter(|(_, c)| c.open)
                .find_map(|(k, c)| {
                    (c.uplink.front().is_some_and(|(at, _)| *at <= now))
                        .then(|| (*k, c.uplink.pop_front().expect("checked").1))
                });
            let Some((conn, up)) = next else { break };
            match up {
                Message::Text(t) => self.receive(conn, &t),
                Message::Binary(b) => self.receive_binary(conn, &b),
            }
        }
    }

    fn receive_binary(&mut self, conn: u64, bytes: &[u8]) {
        self.incoming.0 += 1;
        if bytes.first() == Some(&crate::live::wire::CPUS_V2) {
            self.incoming.2 += 1;
        }
        let Some(participant) = self
            .conns
            .get(&conn)
            .filter(|c| c.open)
            .map(|c| c.participant)
        else {
            return;
        };
        let now = Millis(self.now());
        if self.live.is_none() {
            // An authority that predates live play reads no binary.
            self.close_conn(conn, close::BAD_MESSAGE);
            return;
        }
        if let Some(stage) = self.lost_now() {
            let mut out = LiveOut::default();
            out.reply.push(LiveReply::Message(crate::live::ServerLive::Refused {
                refusal: crate::live::LiveRefusal::UnknownStage { stage },
            }));
            self.live_out(Some(conn), out);
            return;
        }
        let Some(live) = self.live.as_mut() else {
            return;
        };
        let out = live.receive_binary(self.authority.state(), participant, bytes, now);
        self.live_out(Some(conn), out);
    }

    fn live_text(&mut self, conn: u64, participant: ParticipantId, msg: ClientLive) {
        let now = Millis(self.now());
        if matches!(msg, ClientLive::Hello { .. })
            && let Some(c) = self.conns.get_mut(&conn)
        {
            c.live = true;
        }
        if let ClientLive::Audience { open } = msg {
            self.audience_open(participant, open);
        }
        let hello = matches!(msg, ClientLive::Hello { .. });
        if matches!(msg, ClientLive::OfferPlan { .. }) {
            *self.plan_offers.entry(participant).or_default() += 1;
        }
        if let ClientLive::Have { songs } = &msg
            && self.live.is_some()
            && let Some(said) = self.haves.set(&conn.to_string(), participant, songs.clone())
        {
            self.say_live(said);
        }
        let Some(live) = self.live.as_mut() else {
            self.close_conn(conn, close::BAD_MESSAGE);
            return;
        };
        let out = live.receive(self.authority.state(), participant, msg, now);
        self.live_out(Some(conn), out);
        // A socket that says hello is told who has what.
        if hello && let Some(all) = self.haves.all() {
            self.push_frame(conn, Frame::Text(ServerLiveEnvelope::text(all)), false);
        }
        self.live_tick();
    }

    /// A live message to every socket that said hello.
    fn say_live(&mut self, msg: crate::live::ServerLive) {
        let text = ServerLiveEnvelope::text(msg);
        for k in self.open_conns(true) {
            self.push_frame(k, Frame::Text(text.clone()), false);
        }
    }

    /// Socket `conn` is gone: what it said of the songs it has goes too.
    fn haves_gone(&mut self, conn: u64) {
        if let Some(said) = self.haves.closed(&conn.to_string()) {
            self.say_live(said);
        }
    }

    /// What the live side said, to whom it goes; its commands applied as
    /// the authority's, their events to every socket.
    fn live_out(&mut self, sender: Option<u64>, out: LiveOut) {
        let LiveOut {
            reply,
            broadcast,
            commands,
            notes,
            asks,
        } = out;
        self.notes.extend(notes);
        for ask in asks {
            let answer = match self.planner.as_mut() {
                Some(f) => f(self.authority.state(), &ask),
                None => Err("the fake server has no planner".into()),
            };
            let at = self.now() + self.planner_delay_ms;
            self.plan_asks.push(ask.clone());
            self.plan_answers.push((at, ask, answer));
        }
        if let Some(conn) = sender {
            for r in reply {
                match r {
                    LiveReply::Message(m) => {
                        self.push_frame(conn, Frame::Text(ServerLiveEnvelope::text(m)), false);
                    }
                    LiveReply::Frame(b) => self.push_frame(conn, Frame::Binary(b), false),
                }
            }
        }
        for BuiltFrame { frame, bytes: b } in broadcast {
            // The frame handed over is the one its bytes read back as.
            debug_assert_eq!(
                crate::live::wire::decode_frame(&b).as_ref(),
                Ok(&frame)
            );
            self.audience_member_frame(frame);
            for k in self.open_conns(true) {
                self.push_frame(k, Frame::Binary(b.clone()), false);
            }
        }
        if !commands.is_empty() {
            for cmd in commands {
                let _ = self.authority.authority(cmd);
            }
            self.send_out(None);
        }
    }

    /// The live side's time: its stage follows the room's, what is due
    /// runs (again after its own commands changed the room).
    fn live_tick(&mut self) {
        if self.lost_now().is_some() {
            return;
        }
        for _ in 0..4 {
            let now = Millis(self.now());
            let Some(live) = self.live.as_mut() else {
                return;
            };
            let out = live.tick(self.authority.state(), now);
            let mut again = !out.commands.is_empty();
            self.live_out(None, out);
            again |= self.plans_answered();
            if !again {
                return;
            }
        }
    }

    /// The planner's answers that have arrived, given to the live side;
    /// whether any changed the room.
    fn plans_answered(&mut self) -> bool {
        let now = self.now();
        let (due, later): (Vec<_>, Vec<_>) = std::mem::take(&mut self.plan_answers)
            .into_iter()
            .partition(|(at, _, _)| *at <= now);
        self.plan_answers = later;
        let mut changed = false;
        for (_, ask, answer) in due {
            let Some(live) = self.live.as_mut() else {
                return changed;
            };
            let out = live.answer(self.authority.state(), &ask, answer, Millis(now));
            changed |= !out.commands.is_empty();
            self.live_out(None, out);
        }
        changed
    }

    fn receive(&mut self, conn: u64, text: &str) {
        self.incoming.1 += 1;
        let Some(participant) = self
            .conns
            .get(&conn)
            .filter(|c| c.open)
            .map(|c| c.participant)
        else {
            return;
        };
        let Ok(frame) = serde_json::from_str::<ClientFrame>(text) else {
            self.close_conn(conn, close::BAD_MESSAGE);
            return;
        };
        match frame {
            ClientFrame::Live(env) => self.live_text(conn, participant, env.live),
            ClientFrame::Resync(_) => {
                let snapshot = ServerEnvelope::snapshot(self.state());
                self.push(conn, &snapshot);
            }
            ClientFrame::Command(envelope) => {
                let client = envelope.client.clone();
                let seq = envelope.seq;
                let leave = envelope.cmd == Command::Leave;
                if self.authority.bind(client.clone(), participant).is_err() {
                    let reply = ServerEnvelope::new(
                        self.state().revision,
                        ServerMessage::Reject {
                            client,
                            seq,
                            rejection: Rejection::UnknownClient,
                        },
                    );
                    self.push(conn, &reply);
                    return;
                }
                let pick = matches!(
                    envelope.cmd,
                    Command::Pick { .. } | Command::PickListed { .. }
                );
                self.graces();
                self.authority.submit(*envelope);
                let accepted = self.send_out(Some((conn, &client, seq)));
                self.live_tick();
                // The one who left is told so, also where their leaving
                // ended the room for the others.
                if leave && accepted {
                    self.close_conn(conn, close::LEFT);
                }
                // A pick: the server's sweep of the host's lists (B4).
                if pick && accepted {
                    self.sweep();
                }
                self.close_if_ended();
            }
        }
    }

    /// What the reducer sent out, to whom it goes: events to every socket,
    /// an answer and a snapshot to the sender. Whether the sender's
    /// command (if any) was accepted.
    fn route(&mut self, sender: Option<(u64, &ClientId, u64)>) -> bool {
        self.graces();
        let accepted = self.send_out(sender);
        self.live_tick();
        self.close_if_ended();
        accepted
    }

    /// Reconnect graces that ended by now: their members Disconnected.
    fn graces(&mut self) {
        let now = self.now();
        let due: Vec<ParticipantId> = self
            .grace
            .iter()
            .filter(|(_, at)| **at <= now)
            .map(|(id, _)| *id)
            .collect();
        for participant in due {
            self.grace.remove(&participant);
            if self
                .state()
                .member(participant)
                .is_some_and(|m| m.connection == Connection::Reconnecting)
            {
                let _ = self.authority.authority(Command::SetConnection {
                    participant,
                    connection: Connection::Disconnected,
                });
            }
        }
    }

    /// The room ended: every socket is closed with 4410, after what was
    /// on its way.
    fn close_if_ended(&mut self) {
        if self.state().closed.is_some() {
            let open: Vec<u64> = self
                .conns
                .iter()
                .filter(|(_, c)| c.open && !c.closing)
                .map(|(k, _)| *k)
                .collect();
            for k in open {
                self.close_conn(k, close::ROOM_CLOSED);
            }
        }
    }

    fn send_out(&mut self, sender: Option<(u64, &ClientId, u64)>) -> bool {
        let mut accepted = false;
        for envelope in self.authority.poll() {
            match &envelope.msg {
                ServerMessage::Events { events } => {
                    // Written once for every socket.
                    if let Ok(text) = serde_json::to_string(&envelope) {
                        for k in self.open_conns(false) {
                            self.push_frame(k, Frame::Text(text.clone()), true);
                        }
                    }
                    // A kick: the one kicked hears of it, then every socket
                    // of theirs is closed 4403.
                    for e in events {
                        if let Event::MemberRemoved { participant, .. } = e {
                            self.close_member(*participant, close::KICKED);
                        }
                    }
                }
                ServerMessage::Ack { client, seq } => {
                    if let Some((conn, c, s)) = sender
                        && c == client
                        && s == *seq
                    {
                        accepted = true;
                        self.push(conn, &envelope);
                    }
                }
                ServerMessage::Reject { client, seq, .. } => {
                    if let Some((conn, c, s)) = sender
                        && c == client
                        && s == *seq
                    {
                        self.push(conn, &envelope);
                    }
                }
                ServerMessage::Snapshot { .. } => {
                    if let Some((conn, ..)) = sender {
                        self.push(conn, &envelope);
                    }
                }
            }
        }
        accepted
    }

    /// The open sockets (only those that said live hello where
    /// `live_only`).
    fn open_conns(&self, live_only: bool) -> Vec<u64> {
        self.conns
            .iter()
            .filter(|(_, c)| c.open && (c.live || !live_only))
            .map(|(k, _)| *k)
            .collect()
    }

    fn push(&mut self, conn: u64, envelope: &ServerEnvelope) {
        let Ok(text) = serde_json::to_string(envelope) else {
            return;
        };
        let events = matches!(envelope.msg, ServerMessage::Events { .. });
        self.push_frame(conn, Frame::Text(text), events);
    }

    fn push_frame(&mut self, conn: u64, frame: Frame, events: bool) {
        let now = self.now();
        let Some(c) = self.conns.get_mut(&conn).filter(|c| c.open && !c.silent) else {
            return;
        };
        let mut at = now;
        let mut copies = vec![frame.clone()];
        let mut stale = None;
        if let Some(held) = c.held.take() {
            // The frame held back goes after this one.
            copies.push(Frame::Text(held));
        } else {
            match c.faults.pop_front() {
                Some(Fault::Delay(ms)) => at = now + ms,
                Some(Fault::Duplicate) => copies.push(frame.clone()),
                Some(Fault::Drop) => copies.clear(),
                Some(Fault::Reorder) => match &frame {
                    Frame::Text(t) => {
                        c.held = Some(t.clone());
                        copies.clear();
                    }
                    // Held back for the next text.
                    _ => c.faults.push_front(Fault::Reorder),
                },
                Some(Fault::Stale) => stale = c.last_events.clone().map(Frame::Text),
                Some(Fault::Close(_) | Fault::Silent) | None => {}
            }
        }
        if let Some(l) = c.latency.as_mut() {
            at = at.max(now + l.draw(l.down_ms, l.down_jitter_ms));
        }
        // A stream never lets a later message overtake an earlier one.
        at = at.max(c.last_down);
        c.last_down = at;
        if events && let Frame::Text(t) = frame {
            c.last_events = Some(t);
        }
        for f in copies.into_iter().chain(stale) {
            c.queue.push_back((at, f));
        }
    }

    fn close_conn(&mut self, conn: u64, code: u16) {
        let now = self.now();
        if let Some(c) = self.conns.get_mut(&conn)
            && !c.closing
        {
            c.closing = true;
            c.queue.push_back((now, Frame::Close(code)));
        }
    }

    /// The socket's frames due by now (time passes first: deadlines and
    /// countdowns, to every socket).
    fn deliver(&mut self, conn: u64) -> Vec<TransportEvent> {
        self.pump();
        let now = self.now();
        let mut out = Vec::new();
        let mut closed = None;
        if let Some(c) = self.conns.get_mut(&conn) {
            if !c.open || c.silent {
                return out;
            }
            // In order of arrival; a delayed frame holds back the rest.
            while let Some((at, _)) = c.queue.front() {
                if *at > now {
                    break;
                }
                let (_, frame) = c.queue.pop_front().expect("checked");
                match frame {
                    Frame::Text(t) => out.push(TransportEvent::Text(t)),
                    Frame::Binary(b) => out.push(TransportEvent::Binary(b)),
                    Frame::Close(code) => {
                        out.push(TransportEvent::Closed { code });
                        closed = Some(c.participant);
                        c.open = false;
                        c.queue.clear();
                        break;
                    }
                }
            }
        }
        if let Some(p) = closed {
            self.haves_gone(conn);
            self.gone(p);
        }
        out
    }

    /// A socket closed: its member Reconnecting when it was their last.
    fn gone(&mut self, participant: ParticipantId) {
        let others = self
            .conns
            .values()
            .any(|c| c.open && c.participant == participant);
        let present = self
            .state()
            .member(participant)
            .is_some_and(|m| !m.left && m.connection == Connection::Connected);
        if !others && present {
            let _ = self.authority.authority(Command::SetConnection {
                participant,
                connection: Connection::Reconnecting,
            });
            if let Some(ms) = self.grace_ms {
                self.grace.insert(participant, self.now() + ms);
            }
            self.route(None);
        }
    }

    fn client_closed(&mut self, conn: u64) {
        let p = match self.conns.get_mut(&conn) {
            Some(c) if c.open => {
                c.open = false;
                c.queue.clear();
                c.participant
            }
            _ => return,
        };
        self.haves_gone(conn);
        self.gone(p);
    }
}

/// A client's socket to a [`FakeServer`].
pub struct FakeSocket {
    server: SharedFake,
    conn: Option<u64>,
    events: Vec<TransportEvent>,
    /// Ticket opens that failed (a used or unknown ticket), as the
    /// server's `401` on the upgrade.
    pub refused: u32,
}

impl FakeSocket {
    pub fn new(server: SharedFake) -> Self {
        Self {
            server,
            conn: None,
            events: Vec::new(),
            refused: 0,
        }
    }
}

impl Transport for FakeSocket {
    fn open(&mut self, _room: &RoomId, ticket: &str) {
        self.close();
        let conn = self.server.borrow_mut().connect(ticket);
        match conn {
            Some(c) => {
                self.conn = Some(c);
                self.events.push(TransportEvent::Opened);
            }
            None => {
                self.refused += 1;
                self.events.push(TransportEvent::Closed { code: 1006 });
            }
        }
    }

    fn send(&mut self, text: String) {
        if let Some(conn) = self.conn {
            self.server.borrow_mut().client_send(conn, Message::Text(text));
        }
    }

    fn send_binary(&mut self, bytes: Vec<u8>) {
        if let Some(conn) = self.conn {
            self.server
                .borrow_mut()
                .client_send(conn, Message::Binary(bytes));
        }
    }

    fn binary(&self) -> bool {
        true
    }

    fn close(&mut self) {
        if let Some(conn) = self.conn.take() {
            self.server.borrow_mut().client_closed(conn);
        }
    }

    fn poll(&mut self) -> Vec<TransportEvent> {
        let mut out = std::mem::take(&mut self.events);
        if let Some(conn) = self.conn {
            let got = self.server.borrow_mut().deliver(conn);
            if got
                .iter()
                .any(|e| matches!(e, TransportEvent::Closed { .. }))
            {
                self.conn = None;
            }
            out.extend(got);
        }
        out
    }
}
