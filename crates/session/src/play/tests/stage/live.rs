//! A stage an online room plays live (`crate::battle::live`,
//! plan `multiplayer-online-play`), its plays judged by the
//! engine on the fake clock, through the fake room (`ddi_room::fake`):
//! each device's play started at the room's instant, its moments and
//! reports streamed, the others' fields fed by the room's frames, the
//! room's attacks put into the plays, its decision shown.

use super::*;
use ddi_room::fake::{FakeServer, FakeSocket, HttpRoom, Latency, SharedFake};
use ddi_room::live::StreamEnd;
use ddi_room::{Command, ContentStatus, Identity, Intent, ManualClock, RoomPolicy};
use ddi_ui::state::online::api::{ApiRequest, ApiResponse};
use ddi_ui::state::online::{Http, Online, OnlineConfig, Platform, SharedOnline};
use ddi_ui::state::room::{Picked, SharedRoom, prepare_stage};

/// The wall clock's ms at host second 0.
const WALL: u64 = 1_700_000_000_000;

fn wall(host: f64) -> u64 {
    WALL + (host * 1_000.0).round() as u64
}

/// HTTP answered at once from the fake room: who `who` is, the room's
/// summary, its tickets and upload grants.
struct RoomHttp {
    server: SharedFake,
    who: &'static str,
    out: Vec<(u64, ApiResponse)>,
}

impl Http for RoomHttp {
    fn start(&mut self, id: u64, req: ApiRequest) {
        // As the server answers it (`FakeServer::answer_http`): a live
        // room's, its grants anyone's.
        let room = HttpRoom {
            name: "Live",
            grants_anyone: true,
        };
        let asked = (req.method.as_str(), req.path.as_str(), req.body.as_deref());
        let (status, body) = self
            .server
            .borrow_mut()
            .answer_http(Some(self.who), room, asked, None)
            .unwrap_or_else(|| (403, r#"{"error":"not_an_operator"}"#.into()));
        self.out.push((
            id,
            ApiResponse {
                status,
                body,
                session: None,
            },
        ));
    }

    fn poll(&mut self) -> Vec<(u64, ApiResponse)> {
        std::mem::take(&mut self.out)
    }
}

fn person(server: &SharedFake, who: &'static str) -> SharedOnline {
    let online = Online::new(
        Box::new(RoomHttp {
            server: server.clone(),
            who,
            out: Vec::new(),
        }),
        OnlineConfig {
            platform: Platform::Web,
            site: "http://localhost:8080/".into(),
        },
    )
    .shared();
    online.borrow_mut().check();
    online.borrow_mut().poll(0);
    online
}

/// A room that plays live: `alice` (its owner) and the others, each
/// device's client on its own socket, every message `latency` away.
struct Room {
    host: Clock,
    server_clock: ManualClock,
    server: SharedFake,
    rooms: Vec<SharedRoom>,
    /// Each device's audio clock (host seconds) and how many millionths
    /// fast it runs against the host's (and the room's) clock: its sound
    /// card's crystal.
    devices: Vec<(Clock, f64)>,
    /// The device each play of [`sessions`] runs on.
    play_devices: RefCell<Vec<usize>>,
    /// How long after its frame's time (seconds) a play's clocks are read
    /// now: the work a shell did between taking the frame's time and its
    /// play's live part (round FX: desktop's audio housekeeping, once a
    /// second).
    lag: Rc<std::cell::Cell<f64>>,
}

impl Room {
    fn new(people: &[(&'static str, Intent)], latency: Option<Latency>) -> Room {
        Room::drifting(people, latency, &[])
    }

    /// [`Room::new`] with each device's audio clock `ppm[i]` millionths
    /// fast (negative: slow).
    fn drifting(people: &[(&'static str, Intent)], latency: Option<Latency>, ppm: &[f64]) -> Room {
        Room::under(people, latency, ppm, RoomPolicy::default().with_live())
    }

    fn under(
        people: &[(&'static str, Intent)],
        latency: Option<Latency>,
        ppm: &[f64],
        policy: RoomPolicy,
    ) -> Room {
        let host: Clock = Rc::new(RefCell::new(0.0));
        let server_clock = ManualClock::new(wall(0.0));
        let server = FakeServer::hosted(
            "Room000001",
            Identity::new("dev:alice"),
            "alice",
            policy,
            server_clock.clone(),
        )
        .shared();
        // Out at zero life on the easiest chart and nobody seated during
        // a match, as these stages were written (revision 15's new
        // defaults have tests of their own).
        server.borrow_mut().rewrite(|s| {
            s.next.rules.easiest = ddi_room::AtEasiest::Out;
            s.next.rules.mid_match_entry = false;
        });
        let mut rooms = Vec::new();
        for (i, (who, intent)) in people.iter().enumerate() {
            if i > 0 {
                server
                    .borrow_mut()
                    .join(Identity::new(format!("dev:{who}")), who, *intent)
                    .unwrap();
            }
            if let Some(mut l) = latency {
                l.seed = l.seed.wrapping_add(i as u64 * 31);
                server
                    .borrow_mut()
                    .set_latency(ddi_room::ParticipantId(i as u64 + 1), l);
            }
            rooms.push(Rc::new(RefCell::new(RoomClient::online(
                person(&server, who),
                "Room000001",
                Box::new(FakeSocket::new(server.clone())),
                ddi_room::ClientId::new(format!("{who}-test")),
                wall(0.0),
            ))));
        }
        let devices = (0..people.len())
            .map(|i| {
                let ppm = ppm.get(i).copied().unwrap_or(0.0);
                let clock = if ppm == 0.0 {
                    host.clone()
                } else {
                    Rc::new(RefCell::new(0.0))
                };
                (clock, ppm)
            })
            .collect();
        Room {
            host,
            server_clock,
            server,
            rooms,
            devices,
            play_devices: RefCell::new(Vec::new()),
            lag: Rc::new(std::cell::Cell::new(0.0)),
        }
    }

    /// Device `i`'s audio clock now (host seconds).
    fn device_now(&self, i: usize) -> f64 {
        self.devices
            .get(i)
            .map_or(*self.host.borrow(), |(c, _)| *c.borrow())
    }

    /// The device play `k` of [`sessions`] runs on.
    fn device_of_play(&self, k: usize) -> usize {
        self.play_devices.borrow().get(k).copied().unwrap_or(k)
    }

    /// Time passes by `dt` seconds, the room's clients ticked (as their
    /// screens tick them outside a play).
    fn step(&self, dt: f64, clients: bool) {
        *self.host.borrow_mut() += dt;
        let host = *self.host.borrow();
        for (c, ppm) in &self.devices {
            if *ppm != 0.0 {
                *c.borrow_mut() = host * (1.0 + ppm / 1e6);
            }
        }
        let now = wall(host);
        self.server_clock.set(now);
        if clients {
            for r in &self.rooms {
                r.borrow_mut().tick(now);
            }
        }
        self.server.borrow_mut().pump();
    }

    fn run(&self, seconds: f64) {
        for _ in 0..(seconds * 50.0) as usize {
            self.step(0.02, true);
        }
    }

    /// Device `i`'s room and clocks, as its shell hands them to a live
    /// play: the wall clock and its audio's host clock, each read
    /// [`Room::lag`] after the frame's time.
    fn handle(&self, i: usize) -> crate::battle::live::LiveHandle {
        let (host, lag) = (self.host.clone(), self.lag.clone());
        let device = self.devices[i].0.clone();
        let lag_too = lag.clone();
        crate::battle::live::LiveHandle {
            room: self.rooms[i].clone(),
            wall_ms: Rc::new(move || wall(*host.borrow() + lag.get())),
            host_s: Rc::new(move || *device.borrow() + lag_too.get()),
        }
    }
}

thread_local! {
    /// The pick names the song as a library lists it, every chart of it
    /// (the stage's first), not the stage's chart alone: the charts a
    /// player may start on (round OC).
    static FULL_ENTRY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Song `song` as a library lists it, chart `chart` first, then its
/// others, each with its digest.
fn full_entry(song: &Song, chart: usize) -> SongEntry {
    let of = |i: usize| {
        let mut c = ChartEntry::of_song(song, i)?;
        c.digest = Some(song.chart_digest(i));
        Some(c)
    };
    SongEntry {
        charts: std::iter::once(chart)
            .chain((0..song.charts.len()).filter(|&i| i != chart))
            .filter_map(of)
            .collect(),
        ..entry_at(song, chart)
    }
}

/// The owner picks beatucada's chart `chart` (attacks as `attacks`), the song is
/// shared, everyone prepares it as a shell does and readies; the
/// countdown runs. Each device's stage order (none for one that sits it
/// out).
fn pick_and_ready(r: &Room, song: &Song, attacks: bool, chart: usize) -> Vec<Option<StageOrder>> {
    pick_and_ready_staged(r, song, attacks, chart, 1, |_, _| {})
}

/// [`pick_and_ready`] in a match of `stages` (the next match's rules
/// saved so before the pick; a pick in a running match goes on with it),
/// each device's load job changed by `tweak` first (its player's
/// options, as their settings would have them).
fn pick_and_ready_staged(
    r: &Room,
    song: &Song,
    attacks: bool,
    chart: usize,
    stages: u16,
    tweak: impl FnMut(usize, &mut ddi_ui::state::room::LoadJob),
) -> Vec<Option<StageOrder>> {
    pick_and_ready_who(r, song, attacks, chart, stages, tweak, |_| true)
}

/// [`pick_and_ready_staged`], only the devices `ready` names readied.
fn pick_and_ready_who(
    r: &Room,
    song: &Song,
    attacks: bool,
    chart: usize,
    stages: u16,
    mut tweak: impl FnMut(usize, &mut ddi_ui::state::room::LoadJob),
    ready: impl Fn(usize) -> bool,
) -> Vec<Option<StageOrder>> {
    for _ in 0..10 {
        r.run(0.5);
        if r.rooms.iter().all(|x| x.borrow().room_now().is_some()) {
            break;
        }
    }
    for (i, room) in r.rooms.iter().enumerate() {
        assert!(
            room.borrow().plays_live(),
            "plays live: {i} {:?}",
            room.borrow().room_now()
        );
        assert!(room.borrow().room_now().is_some(), "knows the room's clock");
    }
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.set_attacks(attacks);
    rules.stages = stages;
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    // (Long enough for the slowest latency tried: 400 ms each way.)
    r.run(2.0);
    let e = if FULL_ENTRY.get() { full_entry(song, chart) } else { entry_at(song, chart) };
    r.rooms[0].borrow_mut().pick(&e, &e.charts[0]).unwrap();
    r.run(2.0);
    let uploads = r.rooms[0].borrow_mut().take_upload_jobs();
    for j in uploads {
        r.server
            .borrow_mut()
            .authority(Command::SetContentStatus {
                stage: j.stage,
                status: ContentStatus::Available,
                share: Some("abc12345".into()),
            })
            .unwrap();
        r.rooms[0]
            .borrow_mut()
            .upload_finished(j.stage, Ok("abc12345".into()));
    }
    r.run(0.5);
    // Each device's stage order taken as its screens take it: the moment
    // its view is the stage's prompt (`screens::room::Pump::open_prompt`),
    // which for the picker is as soon as the readiness window opens,
    // before its own load has finished.
    let mut orders: Vec<Option<StageOrder>> = r
        .rooms
        .iter()
        .map(|room| {
            let prompt = matches!(room.borrow().view(), ddi_ui::state::room::RoomView::Prompt(_));
            prompt.then(|| room.borrow_mut().take_stage_order()).flatten()
        })
        .collect();
    for (i, room) in r.rooms.iter().enumerate() {
        let jobs = room.borrow_mut().take_load_jobs();
        for mut job in jobs {
            tweak(i, &mut job);
            let prepared = prepare_stage(&job, song, &mut |e| panic!("{e}")).unwrap();
            if job.share.is_some() {
                let picked = Picked {
                    song: SongEntry {
                        id: job.song.clone(),
                        ..e.clone()
                    },
                    chart: e.charts[0].clone(),
                };
                room.borrow_mut()
                    .finish_shared_load_live(&job, Ok((picked, prepared.live)));
            } else {
                room.borrow_mut().finish_load_live(&job, Ok(prepared.live));
            }
        }
        // A guest's prompt opens once its song is in, the room's plan not
        // known yet here (the picker's offer is still on its way).
        if orders[i].is_none() && matches!(room.borrow().view(), ddi_ui::state::room::RoomView::Prompt(_)) {
            orders[i] = room.borrow_mut().take_stage_order();
        }
    }
    for _ in 0..10 {
        r.run(0.5);
        for (o, room) in orders.iter_mut().zip(&r.rooms) {
            if o.is_none() {
                *o = room.borrow_mut().take_stage_order();
            }
        }
        if orders.iter().all(Option::is_some) {
            break;
        }
    }
    assert!(
        orders.iter().all(Option::is_some),
        "{:?} {:?}",
        orders.iter().map(Option::is_some).collect::<Vec<_>>(),
        r.server.borrow().state().phase
    );
    for (i, room) in r.rooms.iter().enumerate() {
        if ready(i) && room.borrow().in_stage(orders[0].as_ref().unwrap().stage) {
            room.borrow_mut().set_ready(true).unwrap();
        }
    }
    orders
}

/// [`pick_and_ready`] up to the readiness: every device prepared, its
/// stage's order taken, nobody ready yet (their prompts ready them).
fn pick_and_prepare(r: &Room, song: &Song, attacks: bool, chart: usize) -> Vec<Option<StageOrder>> {
    let orders = pick_and_ready(r, song, attacks, chart);
    for room in &r.rooms {
        let stage = orders[0].as_ref().unwrap().stage;
        if room.borrow().in_stage(stage) {
            room.borrow_mut().set_ready(false).unwrap();
        }
    }
    orders
}

/// Each player's play (a session on the shared fake clock), started once
/// the room started the stage, as the prompt starts it: `bias`, its
/// autoplayer's lateness (seconds: far enough, every note missed).
fn sessions(
    r: &Room,
    song: &Song,
    orders: &[Option<StageOrder>],
    bias: &[f64],
) -> Vec<PlaySession<FakeAudio, FakeInputs>> {
    let stage = orders[0].as_ref().unwrap().stage;
    for _ in 0..400 {
        if r.rooms[0].borrow().stage_started(stage) {
            break;
        }
        r.step(0.02, true);
    }
    assert!(r.rooms[0].borrow().stage_started(stage), "the room started it");
    *r.play_devices.borrow_mut() = orders
        .iter()
        .enumerate()
        .filter_map(|(i, o)| o.as_ref().map(|_| i))
        .collect();
    orders
        .iter()
        .enumerate()
        .filter_map(|(i, o)| Some((i, o.as_ref()?)))
        .map(|(i, order)| session_for(r, song, order, i, bias.get(i).copied().unwrap_or(0.0)))
        .collect()
}

/// Person `i`'s play of `order`, started now (`bias`: its autoplayer's
/// lateness).
fn session_for(
    r: &Room,
    song: &Song,
    order: &StageOrder,
    i: usize,
    bias: f64,
) -> PlaySession<FakeAudio, FakeInputs> {
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.auto_bias = bias;
    config.opponents = Some(order.setup.clone());
    config.live = Some(r.handle(i));
    PlaySession::start(
        song,
        order.chart.index,
        &settings,
        config,
        FakeAudio::new(&r.devices[i].0, 0.02),
        110.0,
        FakeInputs::new(&r.devices[i].0),
    )
    .unwrap()
}

/// The plays run frame by frame on the shared clock until each ended
/// (its event and outcome kept), the room's clients ticked by the plays
/// themselves (as a play does), the room's afterwards.
#[allow(clippy::type_complexity)]
fn play_out(
    r: &Room,
    plays: &mut [PlaySession<FakeAudio, FakeInputs>],
    limit: f64,
    mut each: impl FnMut(f64, &mut [PlaySession<FakeAudio, FakeInputs>]),
) -> Vec<Option<(SessionEvent, crate::battle::StageOutcome)>> {
    let mut ended: Vec<Option<(SessionEvent, crate::battle::StageOutcome)>> =
        plays.iter().map(|_| None).collect();
    let start = *r.host.borrow();
    while ended.iter().any(Option::is_none) && *r.host.borrow() - start < limit {
        r.step(1.0 / 60.0, false);
        let now = *r.host.borrow();
        for (i, s) in plays.iter_mut().enumerate() {
            if ended[i].is_some() {
                continue;
            }
            let (_, event) = s.tick(HostTime(r.device_now(r.device_of_play(i))));
            if let Some(e) = event {
                let o = s.take_stage_outcome().expect("its outcome");
                ended[i] = Some((e, o));
            }
        }
        each(now - start, plays);
    }
    ended
}

/// Two players and a watcher in a live room with attacks: both plays start
/// at the room's instant within a frame of each other, each streams its
/// moments and reports and draws the other's field from the room's
/// frames (a second behind), the room's attacks go into the plays and
/// onto the fields, the one who misses everything goes out, the room
/// decides the stage early, the winner plays the song out, both report
/// their runs and the room ends the song.
#[test]
fn a_live_stage_is_started_streamed_attacked_and_decided_by_the_room() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[("alice", Intent::Play), ("bob", Intent::Play)],
        Some(Latency {
            down_ms: 30,
            down_jitter_ms: 60,
            up_ms: 30,
            up_jitter_ms: 60,
            seed: 5,
        }),
    );
    let orders = pick_and_ready(&r, &song, true, CHART);
    assert!(orders.iter().all(Option::is_some), "both play it");
    let o = orders[0].as_ref().unwrap();
    // The picker's order was taken as its prompt opened, before its load
    // finished: what live play needs is read from its room client.
    assert!(o.live.as_ref().unwrap().prep.is_none());
    assert!(r.rooms[0].borrow().live_prep(o.stage).unwrap().plan.is_some());
    // Bob far late on every note: he misses all and goes out.
    let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0]);
    let zero = r.rooms[0].borrow().song_zero_at(o.stage).unwrap();
    for p in &plays {
        let b = p.battle().unwrap();
        assert!(b.is_live());
        assert_eq!(b.views().len(), 1, "the other one's field");
    }
    let mut seen_other = [false, false];
    let mut in_step = true;
    // Bob, once out, follows Alice large (Tab) and goes back (Escape).
    let mut followed: (Option<f64>, bool, bool) = (None, false, false);
    let mut ended = play_out(&r, &mut plays, 200.0, |t, plays| {
        let host = *r.host.borrow();
        if let Some(w) = plays[1].watch(host) {
            match followed.0 {
                None => {
                    followed.0 = Some(host);
                    plays[1].inputs.key(host + 0.01, "Tab", true);
                    plays[1].inputs.key(host + 0.05, "Tab", false);
                    plays[1].inputs.key(host + 1.0, "Escape", true);
                    plays[1].inputs.key(host + 1.05, "Escape", false);
                }
                Some(at) if host > at + 0.5 && host < at + 0.9 && w.focus == Some(0) => {
                    // Alice's field in his own's place, his own a
                    // miniature marked out.
                    let b = plays[1].battle().unwrap();
                    let f = plays[1].frame(HostTime(host));
                    let want = b.feeds().next().unwrap().shown(f.song_time);
                    followed.1 |= f.combo == want.combo && b.own_feed().shown(f.song_time).out;
                }
                Some(at) if host > at + 1.5 => followed.2 |= w.focus.is_none(),
                _ => {}
            }
        }
        // A second in: both plays at the same song second (the room's
        // instant), whatever their clocks.
        if (1.0..1.05).contains(&t) {
            let a = plays[0].player.judge_time(HostTime(*r.host.borrow()));
            let b = plays[1].player.judge_time(HostTime(*r.host.borrow()));
            in_step &= (a - b).abs() < 0.02;
            let song_t = (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0;
            in_step &= (a - song_t).abs() < 0.05;
        }
        for (i, p) in plays.iter().enumerate() {
            if let Some(v) = p.battle().map(|b| b.views()) {
                seen_other[i] |= v.first().is_some_and(|v| v.combo > 0 || v.out);
            }
        }
    });
    assert!(in_step, "started at the room's instant");
    assert!(followed.1 && followed.2, "Bob followed Alice and came back: {followed:?}");
    assert!(seen_other[1], "Bob saw Alice's field move");
    let (alice_event, alice) = ended[0].take().expect("Alice's play ended");
    let (_, bob) = ended[1].take().expect("Bob's play ended");
    assert!(matches!(alice_event, SessionEvent::Finished { .. }));
    assert!(alice.confirmed_early, "decided by the room before the song's end");
    assert_eq!(alice.ranking[0][0].participant, r.rooms[0].borrow().me());
    assert!(matches!(bob.mine, ddi_room::Run::Out { .. }));
    // The runs reported, as the shells report them.
    for (i, o) in [alice, bob].into_iter().enumerate() {
        r.rooms[i]
            .borrow_mut()
            .report_played(o.stage, o.mine, o.ranking, o.confirmed_early, o.details)
            .unwrap();
    }
    r.run(3.0);
    let s = r.server.borrow().state().clone();
    let play = s.stage(o.stage).unwrap().play.clone().unwrap();
    assert!(play.song_ended, "{:?}", s.phase);
    assert_eq!(play.result.unwrap().placements[0].participant, r.rooms[0].borrow().me());
    // The streams ended as they did, the room's ledger ran.
    let server = r.server.borrow();
    let stage = server.live().unwrap().stage_or_last().unwrap();
    assert_eq!(stage.end(r.rooms[0].borrow().me()), Some(StreamEnd::Finished));
    assert!(matches!(stage.end(r.rooms[1].borrow().me()), Some(StreamEnd::Out { .. })));
    assert!(stage.ledger().is_some_and(|l| !l.record().is_empty()));
}

/// Two players who both play the song out in a live room with attacks:
/// the room's ledger commits attacks both ways, each goes into its
/// recipient's play (none refused on a sound network) and onto the
/// other's view of that field, the same shocks everywhere; nothing is
/// decided early, both stream to the end and the room ranks the reports.
#[test]
fn the_rooms_attacks_go_into_the_plays_and_onto_the_fields() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[("alice", Intent::Play), ("bob", Intent::Play)],
        Some(Latency {
            down_ms: 40,
            down_jitter_ms: 80,
            up_ms: 40,
            up_jitter_ms: 80,
            seed: 9,
        }),
    );
    // The Challenge chart: enough notes for full bars.
    let orders = pick_and_ready(&r, &song, true, 0);
    let stage = orders[0].as_ref().unwrap().stage;
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.01]);
    let mut ended = play_out(&r, &mut plays, 200.0, |_, _| {});
    let outcomes: Vec<_> = ended
        .iter_mut()
        .map(|e| e.take().expect("ended").1)
        .collect();
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    let server = r.server.borrow();
    let live = server.live().unwrap().stage_or_last().unwrap();
    let attacks = live.ledger().unwrap().attacks().to_vec();
    assert!(attacks.len() >= 2, "attacks both ways: {attacks:?}");
    for (i, p) in plays.iter().enumerate() {
        let b = p.battle().unwrap();
        assert_eq!(b.refused(), 0, "none refused");
        let summary = b.attack_summary(&p.player).unwrap();
        let taken: u32 = summary.taken.iter().map(|(_, n)| n).sum();
        let sent: u32 = summary.sent.iter().map(|(_, n)| n).sum();
        let against = attacks.iter().filter(|a| a.recipient == ids[i]).count() as u32;
        let by = attacks.iter().filter(|a| a.sender == ids[i]).count() as u32;
        assert_eq!((taken, sent), (against, by), "as the room's ledger has them");
        // The other's field carries the shocks put into their play.
        let other = 1 - i;
        let shocks = b.feeds().next().unwrap().shocks().len();
        let into_other: usize = attacks
            .iter()
            .filter(|a| a.recipient == ids[other])
            .map(|a| a.cells.len())
            .sum();
        assert_eq!(shocks, into_other);
        assert!(!outcomes[i].confirmed_early);
    }
    drop(server);
    for (i, o) in outcomes.into_iter().enumerate() {
        r.rooms[i]
            .borrow_mut()
            .report_played(o.stage, o.mine, o.ranking, o.confirmed_early, o.details)
            .unwrap();
    }
    r.run(3.0);
    let s = r.server.borrow().state().clone();
    assert!(s.stage(stage).unwrap().play.as_ref().unwrap().song_ended);
    let server = r.server.borrow();
    let live = server.live().unwrap().stage_or_last().unwrap();
    for id in ids {
        assert_eq!(live.end(id), Some(StreamEnd::Finished));
    }
}

/// A knockout online (plan `announcer-revamp`, section 2.23, round
/// MK2): Bob stops pressing as the room commits Alice's first attack
/// against him and goes out while it is active. Alice's device reads his
/// going out from his live stream's end (`StreamEnd::Out`, on the room's
/// clock, the attacks' too), never before it came: while his own play
/// had emptied and her device had not heard, no knockout was read. At
/// her play's end the mark is earned and said in cleared's place.
#[test]
fn a_knockout_online_is_read_from_the_recipient_s_stream_once_it_says_out() {
    use crate::battle::marks;
    let song = bundled("beatucada");
    let r = Room::new(
        &[("alice", Intent::Play), ("bob", Intent::Play)],
        Some(Latency {
            down_ms: 40,
            down_jitter_ms: 80,
            up_ms: 40,
            up_jitter_ms: 80,
            seed: 9,
        }),
    );
    // The picked chart, out when life runs out: Bob out at his gauge's
    // first emptying.
    for _ in 0..10 {
        r.run(0.5);
        if r.rooms.iter().all(|x| x.borrow().room_now().is_some()) {
            break;
        }
    }
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::AsPicked;
    rules.set_life_out(ddi_room::AtEasiest::Out);
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    let orders = pick_and_ready(&r, &song, true, 0);
    assert!(!orders[0].as_ref().unwrap().rules.adaptive());
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
    plays[0].set_voice(super::voice_of(&[
        "gameplay cleared",
        "battle mark knockout",
        "battle mark every shock dodged",
        "battle mark never in trouble",
    ]));
    let mut stopped = false;
    let mut behind = false;
    let mut ended = play_out(&r, &mut plays, 200.0, |_, plays| {
        let committed = {
            let server = r.server.borrow();
            let live = server.live().unwrap().stage_or_last().unwrap();
            live.ledger().is_some_and(|l| {
                l.attacks()
                    .iter()
                    .any(|a| a.sender == ids[0] && a.recipient == ids[1])
            })
        };
        if committed && !stopped {
            plays[1].auto = None;
            stopped = true;
        }
        if plays[1].player.gauge_failed_at().is_some() && !plays[0].player.finished() {
            let f = plays[0].battle().unwrap().mark_facts(&plays[0].player);
            if f.sent.iter().all(|x| x.out_us.is_none()) {
                behind = true;
            }
        }
    });
    assert!(stopped, "Alice attacked Bob");
    assert!(behind, "a frame where Bob was out and Alice's device had not heard");
    let (_, alice) = ended[0].take().expect("Alice's play ended");
    assert!(alice.confirmed_early);
    let server = r.server.borrow();
    let live = server.live().unwrap().stage_or_last().unwrap();
    let Some(StreamEnd::Out { at_us }) = live.end(ids[1]) else {
        panic!("Bob went out: {:?}", live.end(ids[1]));
    };
    let f = plays[0].battle().unwrap().mark_facts(&plays[0].player);
    assert!(f.sent.iter().all(|x| x.out_us == Some(at_us)), "{f:?}");
    assert!(marks::knockout(&f.sent), "{f:?}");
    assert_eq!(marks::earned(&f)[0], ddi_library::announcer::BattleMark::Knockout);
    let said = super::said_by(&plays[0]);
    assert!(said.iter().any(|f| f == "battle mark knockout"), "{said:?}");
    assert!(!said.iter().any(|f| f == "gameplay cleared"), "{said:?}");
}

/// What came of Alice's play in [`won_by_alice`].
struct Won {
    /// Her first attack against Bob: committed and cleared (song ms).
    attack: Option<(i64, i64)>,
    /// The battle lines said, and whether the knockout mark is shown.
    said: Vec<String>,
    shown: bool,
    early: bool,
    /// When Bob went out, as her marks' facts have it at the end (room
    /// song µs).
    bob_out_us: Option<i64>,
    /// From the frame she had the room's decision to the one the win's
    /// line was told in (seconds; NaN: never told).
    waited: f64,
    /// Her marks were read before that decision came.
    read_first: bool,
}

/// An online stage with attacks, "Out" when life runs out, of Alice's own
/// play and one scripted stream for each of `outs`: Bob, then Carol, out
/// at that song ms (none: played to the end). `up_ms`: how slow Alice's
/// messages to the room are; `held_ms`: how late the room's first news
/// after its decision reaches her.
fn won_by_alice(song: &Song, outs: &[Option<i64>], up_ms: u64, held_ms: Option<u64>) -> Won {
    let others = outs
        .iter()
        .map(|&out| Scripted::new(song, 0, 200_000, out))
        .collect();
    alice_against(song, others, ddi_room::AtEasiest::Out, up_ms, held_ms)
}

/// Song ms of the last note of that stage's chart.
fn last_note_ms(song: &Song) -> i64 {
    let last = song.charts[0].notes.last().unwrap().tick;
    (song.charts[0].timing(song).seconds_at(last) * 1_000.0) as i64
}

/// [`won_by_alice`] against the scripted `others`, `life_out` what a life
/// that runs out does.
fn alice_against(
    song: &Song,
    mut others: Vec<Scripted>,
    life_out: ddi_room::AtEasiest,
    up_ms: u64,
    held_ms: Option<u64>,
) -> Won {
    let people = [
        ("alice", Intent::Play),
        ("bob", Intent::Play),
        ("carol", Intent::Play),
    ];
    let r = Room::new(&people[..=others.len()], None);
    for i in 0..=others.len() {
        r.server.borrow_mut().set_latency(
            ddi_room::ParticipantId(i as u64 + 1),
            Latency {
                down_ms: 20,
                down_jitter_ms: 0,
                up_ms: if i == 0 { up_ms } else { 20 },
                up_jitter_ms: 0,
                seed: 1,
            },
        );
    }
    r.run(2.0);
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::AsPicked;
    rules.set_life_out(life_out);
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    let mut orders = pick_and_ready(&r, song, true, 0);
    let stage = orders[0].as_ref().unwrap().stage;
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    orders[1..].fill_with(|| None);
    let mut plays = sessions(&r, song, &orders, &[0.0]);
    plays[0].set_voice(super::voice_of(&[
        "gameplay cleared",
        "battle last one standing",
        "battle mark knockout",
    ]));
    let zero = r.rooms[0].borrow().song_zero_at(stage).unwrap();
    let (mut held, mut decided, mut told) = (held_ms, None, None);
    let mut read_first = false;
    let mut ended = play_out(&r, &mut plays, 200.0, |t, plays| {
        for (other, room) in others.iter_mut().zip(&r.rooms[1..]) {
            room.borrow_mut().tick(wall(*r.host.borrow()));
            let now = room
                .borrow()
                .room_now()
                .map_or(0, |n| n.0 as i64 - zero.0 as i64);
            other.stream(room, stage, now);
        }
        if matches!(
            r.server.borrow().state().phase,
            ddi_room::Phase::SongCompletion { .. }
        ) && let Some(ms) = held.take()
        {
            r.server
                .borrow_mut()
                .fault(ids[0], ddi_room::fake::Fault::Delay(ms));
        }
        let battle = plays[0].battle().unwrap();
        let won = battle.won();
        read_first |= !won && battle.marks_read().is_some();
        decided = decided.or(won.then_some(t));
        let line = ddi_library::announcer::Battle::LastOneStanding;
        let said = plays[0].battle_told().iter().any(|x| x.event == line);
        told = told.or(said.then_some(t));
    });
    let (_, alice) = ended[0].take().expect("Alice's play ended");
    let server = r.server.borrow();
    let ledger = server
        .live()
        .unwrap()
        .stage_or_last()
        .unwrap()
        .ledger()
        .unwrap();
    Won {
        attack: ledger
            .attacks()
            .iter()
            .find(|a| a.sender == ids[0] && a.recipient == ids[1])
            .map(|a| {
                (
                    ledger.checkpoints_us()[a.checkpoint] / 1_000,
                    a.clear_us / 1_000,
                )
            }),
        said: super::said_by(&plays[0]),
        shown: alice
            .marks
            .contains(&ddi_library::announcer::BattleMark::Knockout),
        early: alice.confirmed_early,
        bob_out_us: plays[0]
            .battle()
            .unwrap()
            .mark_facts(&plays[0].player)
            .sent
            .first()
            .and_then(|x| x.out_us),
        waited: told
            .zip(decided)
            .map_or(f64::NAN, |(told, decided)| told - decided),
        read_first,
    }
}

/// "Knockout!" and the knockout mark are one read of one fact in an
/// online stage of two, and are said and shown whenever Bob goes out
/// while Alice's attack is active on him, about its edges too: before the
/// checkpoint her first attack against him is committed at, just after it
/// (her report of it still on its way to the room as his going out
/// arrives, the longer the slower her link), while it is active, as it
/// clears and after. The line waits for the news it needs, never as long
/// as its limit here.
#[test]
fn a_knockout_said_online_is_the_knockout_shown_at_an_attack_s_edges() {
    let song = bundled("beatucada");
    let (committed, clear) = won_by_alice(&song, &[None], 150, None)
        .attack
        .expect("Alice attacks Bob while he is in");
    let edges = [
        committed - 60,
        committed + 5,
        committed + 60,
        committed + 400,
        (committed + clear) / 2,
        clear - 2,
        clear + 2,
        clear + 60,
    ];
    let slow = [300, 600].map(|up| [(committed + 5, up), (committed + 60, up)]);
    let cases = edges.map(|out| (out, 150));
    let mut wrong = Vec::new();
    for (out, up_ms) in cases.into_iter().chain(slow.into_iter().flatten()) {
        let w = won_by_alice(&song, &[Some(out)], up_ms, None);
        assert!(w.early, "decided as Bob went out at {out}");
        assert!(w.waited < 0.99, "{} s", w.waited);
        let told = w.said.iter().any(|f| f == "battle mark knockout");
        let was = (committed..=clear).contains(&out);
        if (told, w.shown) != (was, was) {
            wrong.push((out - committed, up_ms, told, w.shown));
        }
    }
    assert!(
        wrong.is_empty(),
        "(ms after the commitment, her link, said, shown): {wrong:?}"
    );
}

/// The win's line waits a second at most: Bob knocked out, the room's
/// news of it three seconds late behind its decision, the last one
/// standing is said as the second passes, and the news that then comes
/// shows no knockout beside it; sooner where her play ends first. In a
/// stage of three, won by a knockout too, nothing waits.
#[test]
fn a_win_online_waits_a_second_at_most_and_only_in_a_stage_of_two() {
    let song = bundled("beatucada");
    let (committed, _) = won_by_alice(&song, &[None], 20, None).attack.unwrap();
    let out = Some(committed + 400);
    let frame = 1.0 / 60.0;
    let late = won_by_alice(&song, &[out], 20, Some(3_000));
    assert_eq!(late.said, ["battle last one standing"]);
    assert!(!late.shown);
    assert!((late.waited - 1.0).abs() < 1.5 * frame, "{} s", late.waited);
    // Her own play ends inside that second: said there, before its end's
    // line (the stage's outcome told, cleared is not). (Bob is out between
    // two of the room's ticks: at one, its news goes with its decision.)
    let last = last_note_ms(&song);
    let end = won_by_alice(&song, &[Some(last - 350)], 20, Some(3_000));
    assert_eq!(end.said, ["battle last one standing"]);
    assert!(!end.shown);
    assert!((0.1..0.9).contains(&end.waited), "{} s", end.waited);
    let three = won_by_alice(&song, &[out, Some(committed - 4_000)], 20, None);
    assert_eq!(three.said, ["battle last one standing"]);
    assert!(three.shown);
    assert_eq!(three.waited, 0.0);
}

/// Bob's stream of `song` under Play on: failed at song ms `failed`, 40 ms
/// later on every tap after it, played on to `end_ms`.
fn failed_on(song: &Song, failed: i64, end_ms: i64) -> Scripted {
    use ddi_room::live::MomentKind;
    let mut bob = Scripted::new(song, 0, end_ms, None);
    let at = bob.moments.partition_point(|m| i64::from(m.at_ms) < failed);
    for m in &mut bob.moments[at..] {
        m.at_ms += 40;
        m.life_ppm = 0;
    }
    let mut fail = bob.moments[at];
    fail.at_ms = failed as i32;
    fail.kind = MomentKind::Failed;
    bob.moments.insert(at, fail);
    bob
}

/// Under Play on a failed player streams on, and what Alice's device
/// reckons of their song clock's shift moves with their later taps: when
/// they failed stays the room's time their stream said, so an attack that
/// was still active then stays a knockout. The win's line needs no more
/// than that and the checkpoints up to it: decided as Bob's stream ends
/// (the room waits for it), it is said in that frame, though the news of
/// the end itself comes three seconds late.
#[test]
fn a_failure_played_on_keeps_its_time_as_the_stream_goes_on() {
    let song = bundled("beatucada");
    let (_, clear) = won_by_alice(&song, &[None], 20, None).attack.unwrap();
    let failed = clear - 2;
    for held in [None, Some(3_000)] {
        let bob = failed_on(&song, failed, 100_030);
        let w = alice_against(&song, vec![bob], ddi_room::AtEasiest::PlayOn, 20, held);
        assert!(w.early && !w.read_first);
        assert_eq!(w.bob_out_us, Some(failed * 1_000));
        assert_eq!(w.said, ["battle mark knockout"]);
        assert!(w.shown);
        assert_eq!(w.waited, 0.0, "{held:?}");
    }
}

/// A stage the room decides after the end moment of Alice's play, while
/// that still runs: the knockout was fixed as her marks were read there,
/// so the win's line is said in the frame of the decision and as the mark
/// has it, never held for news that comes after her play's end. Bob going
/// out after her last note, then failed long before under Play on: her
/// play's end has said "Knockout!" as her mark there, and the win does not
/// say it again.
#[test]
fn a_win_online_decided_after_the_marks_were_read_waits_for_nothing() {
    use ddi_room::AtEasiest;
    let song = bundled("beatucada");
    let (_, clear) = won_by_alice(&song, &[None], 20, None).attack.unwrap();
    let last = last_note_ms(&song);
    let end = last + 290;
    let out = Scripted::new(&song, 0, 200_000, Some(end));
    let failed = failed_on(&song, clear - 2, end);
    let standing = ["gameplay cleared", "battle last one standing"];
    let cases = [
        (out, AtEasiest::Out, &standing[..], false),
        (failed, AtEasiest::PlayOn, &["battle mark knockout"], true),
    ];
    for (bob, life_out, said, shown) in cases {
        let w = alice_against(&song, vec![bob], life_out, 20, Some(3_000));
        assert!(w.early && w.read_first, "{said:?}");
        assert_eq!(w.waited, 0.0, "{said:?}");
        assert_eq!(w.said, said);
        assert_eq!(w.shown, shown);
    }
}

/// A member who watches gets the live stage: the music from the room's
/// instant, every competitor's field fed by the frames (a second behind),
/// the room's attacks between them; nothing of their own is streamed.
#[test]
fn a_watcher_follows_the_live_stage_from_the_frames() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Watch),
        ],
        None,
    );
    let orders = pick_and_ready(&r, &song, true, 0);
    let carol = orders[2].as_ref().expect("the watcher's order");
    assert!(carol.watching);
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0, 0.0]);
    let mut most = [0u32; 2];
    let mut ended = play_out(&r, &mut plays, 200.0, |_, plays| {
        let views = plays[2].battle().unwrap().views();
        for (m, v) in most.iter_mut().zip(&views) {
            *m = (*m).max(v.combo);
        }
    });
    let (_, watched) = ended[2].take().expect("the watcher's play ended");
    assert!(watched.watched);
    let b = plays[2].battle().unwrap();
    assert_eq!(b.views().len(), 2, "both competitors' fields");
    assert!(most.iter().all(|c| *c > 50), "{most:?}");
    // Their fields carry the shocks the room committed against them.
    let server = r.server.borrow();
    let live = server.live().unwrap().stage_or_last().unwrap();
    let attacks = live.ledger().unwrap().attacks().to_vec();
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    // There were attacks to carry (review tests-7: with none launched in
    // this setup the loop below compared 0 with 0 and said nothing).
    assert!(
        !attacks.is_empty(),
        "the stage had no attack: nothing shows the watcher's fields carry them"
    );
    let mut carried = 0;
    for (i, feed) in b.feeds().enumerate() {
        let against: usize = attacks
            .iter()
            .filter(|a| a.recipient == ids[i])
            .map(|a| a.cells.len())
            .sum();
        assert_eq!(feed.shocks().len(), against);
        carried += feed.shocks().len();
    }
    assert!(carried > 0, "{attacks:?}");
    assert_eq!(live.end(ids[2]), None, "the watcher streamed nothing");
    assert!(!live.plays_live(ids[2]));
}

/// A device that could not start on time joins late, up to the late join:
/// its play starts where the room's clock has the song, the notes it
/// missed judged as misses, its stream taken by the room; later than that
/// it does not play: it forfeits and watches the rest.
#[test]
fn a_late_device_joins_part_way_and_a_too_late_one_forfeits_and_watches() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Play),
        ],
        None,
    );
    let orders = pick_and_ready(&r, &song, false, 0);
    let mut plays = sessions(&r, &song, &orders[..1], &[0.0]);
    let zero = r.rooms[0]
        .borrow()
        .song_zero_at(orders[0].as_ref().unwrap().stage)
        .unwrap();
    // Alice plays; Bob's and Carol's devices are late (their screens still
    // tick their clients).
    let mut late: Vec<PlaySession<FakeAudio, FakeInputs>> = Vec::new();
    for (who, at) in [(1usize, 4.7), (2usize, 7.0)] {
        while (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0 < at {
            r.step(1.0 / 60.0, false);
            let now = *r.host.borrow();
            let _ = plays[0].tick(HostTime(now));
            for (i, room) in r.rooms.iter().enumerate() {
                if i >= who {
                    room.borrow_mut().tick(wall(now));
                }
            }
            for p in &mut late {
                let _ = p.tick(HostTime(now));
            }
        }
        late.push(session_for(&r, &song, orders[who].as_ref().unwrap(), who, 0.0));
    }
    plays.extend(late);
    let now = *r.host.borrow();
    let song_now = (wall(now) as f64 - zero.0 as f64) / 1_000.0;
    // Bob: in, part-way, the notes before missed.
    let t = plays[1].player.judge_time(HostTime(now));
    assert!(t > 4.0 && t <= song_now + 0.5, "{t} {song_now}");
    assert!(plays[1].battle().unwrap().me_in(&plays[1].player));
    let before = plays[1]
        .player
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable && n.seconds < t - 0.3)
        .count() as u32;
    // (Beatucada's first note comes after the late join's bound: what
    // came before is checked where there is some.)
    assert!(
        plays[1].player.tally().taps[5] >= before,
        "missed what came before: {} of {before}",
        plays[1].player.tally().taps[5]
    );
    // Carol: past the late join, a forfeit, watching as a spectator does
    // (round AC: everyone's fields, nothing of her own, no "Left the
    // stage" over hers).
    assert!(plays[2].battle().unwrap().forfeited());
    let w = plays[2].watch(now).expect("watching");
    assert_eq!(w.why, crate::play::Watching::Late);
    assert!(w.why.spectates());
    assert_eq!(plays[2].hand_rests_at(), None, "no hand of her own");
    let mut ended = play_out(&r, &mut plays, 200.0, |_, _| {});
    let (_, carol) = ended[2].take().unwrap();
    assert_eq!(carol.mine, ddi_room::Run::Forfeit);
    let server = r.server.borrow();
    let live = server.live().unwrap().stage_or_last().unwrap();
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    assert_eq!(live.end(ids[1]), Some(StreamEnd::Finished), "Bob's stream taken");
    assert!(
        matches!(live.end(ids[2]), Some(StreamEnd::Forfeit | StreamEnd::NoShow)),
        "{:?}",
        live.end(ids[2])
    );
}

/// The taps of `who`'s stream as `reader` received it.
fn taps_read(r: &Room, reader: usize, who: ddi_room::ParticipantId) -> Vec<ddi_room::live::Moment> {
    let room = r.rooms[reader].borrow();
    room.live_link()
        .unwrap()
        .reader()
        .unwrap()
        .moments(who)
        .iter()
        .filter(|m| matches!(m.kind, ddi_room::live::MomentKind::Tap { .. }))
        .copied()
        .collect()
}

/// A player's socket dropped mid-stage (the network: no close frame): the
/// play goes on, the client reconnects, sends every batch not acknowledged
/// and resumes the frames, so that everyone's view of the stage ends whole:
/// every tap the play judged in the others' streams, the same as someone
/// who never lost a frame; frames lost on the way down asked for again.
#[test]
fn a_socket_lost_mid_stage_resends_and_resumes_the_stage_whole() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Watch),
        ],
        Some(Latency {
            down_ms: 20,
            down_jitter_ms: 100,
            up_ms: 20,
            up_jitter_ms: 100,
            seed: 3,
        }),
    );
    let orders = pick_and_ready(&r, &song, true, 0);
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.02, 0.0]);
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    let mut dropped = false;
    let server = r.server.clone();
    let _ = play_out(&r, &mut plays, 200.0, |t, _| {
        if t > 30.0 && !dropped {
            dropped = true;
            server.borrow_mut().drop_socket(ids[1]);
            // Frames lost on their way to Alice too.
            for f in [ddi_room::fake::Fault::Drop, ddi_room::fake::Fault::Drop] {
                server.borrow_mut().fault(ids[0], f);
            }
        }
    });
    assert!(dropped);
    r.run(3.0);
    let bob_taps: u32 = plays[1].player.tally().taps.iter().sum();
    let alice_taps: u32 = plays[0].player.tally().taps.iter().sum();
    assert_eq!(taps_read(&r, 0, ids[1]).len() as u32, bob_taps, "Alice saw every tap of Bob's");
    assert_eq!(taps_read(&r, 2, ids[1]).len() as u32, bob_taps, "so did Carol");
    assert_eq!(taps_read(&r, 1, ids[0]).len() as u32, alice_taps, "Bob saw every tap of Alice's");
    assert_eq!(taps_read(&r, 1, ids[0]), taps_read(&r, 2, ids[0]));
    let live = r.server.borrow();
    let stage = live.live().unwrap().stage_or_last().unwrap();
    assert_eq!(stage.end(ids[1]), Some(StreamEnd::Finished));
}

/// Round BM: a player removed from the room during their play (a host's
/// kick, 4403; kept out by the host's Twitch lists, 4406; the room
/// closed, 4410): the room has them out of the stage at once, and their
/// play here is left as a quit is, within a few frames, judged to then:
/// what is left to watch of the stage stops and says why (`seat_end`), or
/// the play ends on its results. The others play on.
#[test]
fn a_player_removed_during_their_play_leaves_it_at_once() {
    use ddi_room::online::close;
    for (code, end) in [
        (close::KICKED, ddi_ui::state::room::SeatEnd::Removed),
        (close::NOT_ADMITTED, ddi_ui::state::room::SeatEnd::NotAdmitted),
    ] {
        let song = bundled("beatucada");
        let r = Room::new(
            &[
                ("alice", Intent::Play),
                ("bob", Intent::Play),
                ("carol", Intent::Play),
            ],
            None,
        );
        let orders = pick_and_ready(&r, &song, true, 0);
        let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0, 0.0]);
        let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
        let server = r.server.clone();
        let mut removed_at = None;
        let mut left_at = None;
        let ended = play_out(&r, &mut plays, 60.0, |t, plays| {
            if t > 20.0 && removed_at.is_none() {
                removed_at = Some(t);
                server
                    .borrow_mut()
                    .fault(ids[1], ddi_room::fake::Fault::Close(code));
            }
            let host = *r.host.borrow();
            let bob = &plays[1];
            if left_at.is_none() && bob.battle().is_some_and(|b| b.seat_end().is_some()) {
                assert_eq!(bob.battle().unwrap().seat_end(), Some(&end));
            }
            if left_at.is_none()
                && bob
                    .watch(host)
                    .is_some_and(|w| w.why == Watching::Left && w.ended)
            {
                left_at = Some(t);
            }
        });
        let removed_at = removed_at.expect("removed");
        let bob_left = match &ended[1] {
            Some((SessionEvent::Aborted { .. }, _)) => true,
            _ => left_at.is_some_and(|at| at - removed_at < 1.0),
        };
        assert!(bob_left, "{code}: ended {} {left_at:?}", ended[1].is_some());
        assert!(plays[1].player.results().quit, "graded QUIT");
        assert!(!plays[0].player.results().quit, "Alice plays on");
    }
}

/// The room's object restarts mid-stage (`FakeServer::restart_live`, as
/// the server's may): its live part is lost, every batch is answered
/// `unknown_stage`. Each play keeps going, stops streaming, says so on the
/// status line (`Battle::live_lost`), and reports its run at its end; the
/// room settles the stage on the reports.
#[test]
fn a_stage_the_room_lost_in_a_restart_plays_on_and_settles_on_the_reports() {
    let song = bundled("beatucada");
    let r = Room::new(&[("alice", Intent::Play), ("bob", Intent::Play)], None);
    let orders = pick_and_ready(&r, &song, true, 0);
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
    let server = r.server.clone();
    let mut restarted = false;
    let mut lost_seen = [false, false];
    let mut ended = play_out(&r, &mut plays, 200.0, |t, plays| {
        if t > 20.0 && !restarted {
            restarted = true;
            server.borrow_mut().restart_live();
        }
        for (i, p) in plays.iter().enumerate() {
            lost_seen[i] |= p.battle().is_some_and(|b| b.live_lost());
        }
    });
    assert!(restarted);
    assert_eq!(lost_seen, [true, true], "both plays heard the stage was lost");
    let stage = orders[0].as_ref().unwrap().stage;
    for (i, e) in ended.iter_mut().enumerate() {
        let (event, o) = e.take().expect("the play ended");
        assert!(matches!(event, SessionEvent::Finished { .. }), "finished");
        assert!(!o.confirmed_early, "nothing decided live after the restart");
        r.rooms[i]
            .borrow_mut()
            .report_played(o.stage, o.mine, o.ranking, o.confirmed_early, o.details)
            .unwrap();
    }
    r.run(3.0);
    let s = r.server.borrow().state().clone();
    let play = s.stage(stage).unwrap().play.clone().unwrap();
    assert!(play.song_ended, "settled on the reports: {:?}", s.phase);
    assert_eq!(play.reports.len(), 2);
}

/// A commitment that reaches its target too late to be shown fairly (its
/// first shock's warning already due: here, every frame three seconds
/// late on its way to Bob) is refused by Bob's play and said in his
/// stream: nothing goes into his play, and the others' views take those
/// shocks off his field.
#[test]
fn an_attack_that_comes_too_late_is_refused_and_taken_off_the_views() {
    let song = bundled("beatucada");
    let r = Room::new(&[("alice", Intent::Play), ("bob", Intent::Play)], None);
    let orders = pick_and_ready(&r, &song, true, 0);
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    r.server.borrow_mut().set_latency(
        ids[1],
        Latency {
            down_ms: 3_000,
            down_jitter_ms: 0,
            up_ms: 10,
            up_jitter_ms: 0,
            seed: 1,
        },
    );
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
    let _ = play_out(&r, &mut plays, 200.0, |_, _| {});
    r.run(5.0);
    let server = r.server.borrow();
    let live = server.live().unwrap().stage_or_last().unwrap();
    let against_bob = live
        .ledger()
        .unwrap()
        .attacks()
        .iter()
        .filter(|a| a.recipient == ids[1])
        .count();
    assert!(against_bob > 0, "attacks against Bob");
    let bob = plays[1].battle().unwrap();
    assert_eq!(bob.refused() as usize, against_bob, "every one refused");
    assert_eq!(
        plays[1].player.results_brief().battle_mines.map_or(0, |b| b.hit),
        0
    );
    let alice = plays[0].battle().unwrap();
    assert_eq!(alice.refused(), 0);
    assert!(
        alice.feeds().next().unwrap().shocks().is_empty(),
        "taken off Bob's field"
    );
}

/// A bot's play (DEVELOPMENT TOOL: `ddi --mp-bots`, a CPU on a real-time
/// song clock, `crate::battle::live::LivePlay`) streams as a person's play
/// does: the person sees its field move, the room's attacks against it go
/// into its CPU's play, and its stream ends before its run.
#[test]
fn a_bots_cpu_play_streams_live_beside_a_person() {
    use crate::battle::live::LivePlay;
    let song = bundled("beatucada");
    let r = Room::new(&[("alice", Intent::Play), ("bot", Intent::Play)], None);
    let orders = pick_and_ready(&r, &song, true, 0);
    let mut plays = sessions(&r, &song, &orders[..1], &[0.0]);
    let order = orders[1].clone().unwrap();
    let mut cpu = ddi_engine::cpu::Opponent::with_skills(
        &song,
        0,
        crate::battle::stage_ruleset(&order.rules),
        9,
        3,
        Default::default(),
    )
    .unwrap();
    cpu.start(0.0);
    let mut bot = LivePlay::new(r.handle(1), &order, &song, 0).unwrap().expect("live");
    let zero = r.rooms[0].borrow().song_zero_at(order.stage).unwrap();
    let mut received = 0;
    let mut bot_done = false;
    let bot_id = order.me;
    let _ = play_out(&r, &mut plays, 200.0, |_, _| {
        let t = (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0;
        if bot_done {
            return;
        }
        cpu.advance(t);
        let judged = cpu.take_judged();
        bot.send(t, cpu.player(), &judged);
        let c = &mut cpu;
        let mut deliver = |cells: &[ddi_engine::battle::Hazard]| c.receive_hazards(cells).is_ok();
        received += bot
            .receive(t, &mut deliver)
            .iter()
            .filter(|x| x.1 == bot_id && x.2)
            .count();
        // Its chart played (its last hold kept to its end: the chart
        // itself, `cpu-play-v1`).
        if cpu.finished() {
            bot.end(StreamEnd::Finished, t);
            bot_done = true;
        }
    });
    r.run(3.0);
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    let server = r.server.borrow();
    let live = server.live().unwrap().stage_or_last().unwrap();
    let against = live
        .ledger()
        .unwrap()
        .attacks()
        .iter()
        .filter(|a| a.recipient == ids[1])
        .count();
    assert!(against > 0);
    assert_eq!(received, against, "into the bot's CPU play");
    assert_eq!(live.end(ids[1]), Some(StreamEnd::Finished));
    let seen = taps_read(&r, 0, ids[1]).len();
    assert!(seen > 100, "Alice saw the bot's taps: {seen}");
}

/// A bot reports its stage's CPUs' runs as a person's device does
/// (`crate::battle::cpus::step`, `crate::battle::cpu_detail`): on charts
/// that adapt, each CPU's detail names the chart it finished on where it
/// stepped (the maintainer's decision, 2026-11-14: a bot's detail once
/// left it out).
#[test]
fn a_bot_reports_its_cpus_runs_with_the_chart_each_finished_on() {
    use crate::battle::live::LivePlay;
    let song = bundled("beatucada");
    const HARD: usize = 5;
    // A watcher beside the bot, its device computing nothing (it plays
    // no session): the CPUs' runs are the bot's reports alone.
    let r = Room::new(&[("alice", Intent::Play), ("carol", Intent::Watch)], None);
    r.run(1.0);
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::Adaptive;
    rules.easiest = ddi_room::AtEasiest::Out;
    rules.seats = 5;
    rules.cpu.mode = ddi_room::CpuMode::Roster;
    rules.cpu.roster = (0..3u64)
        .map(|i| ddi_room::OpponentSpec {
            level: 0,
            seed: 90 + i,
            personality: None,
            name: Some(format!("Weak{i}")),
            targeting: None,
        })
        .collect();
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(1.0);
    let orders = pick_and_ready(&r, &song, true, HARD);
    let order = orders[0].clone().unwrap();
    assert!(order.rules.adaptive() && order.cpus.len() == 3);
    let stage = order.stage;
    for _ in 0..400 {
        if r.rooms[0].borrow().stage_started(stage) {
            break;
        }
        r.step(0.02, true);
    }
    let mut cpu = ddi_engine::cpu::Opponent::with_skills(
        &song,
        HARD,
        crate::battle::stage_ruleset(&order.rules),
        9,
        3,
        Default::default(),
    )
    .unwrap();
    cpu.start(0.0);
    let mut bot = LivePlay::new(r.handle(0), &order, &song, HARD).unwrap().expect("live");
    let zero = r.rooms[0].borrow().song_zero_at(stage).unwrap();
    let mut done = false;
    let start = *r.host.borrow();
    while !done && *r.host.borrow() - start < 200.0 {
        r.step(1.0 / 60.0, true);
        let t = (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0;
        cpu.advance(t);
        let judged = cpu.take_judged();
        bot.send(t, cpu.player(), &judged);
        let c = &mut cpu;
        let mut deliver = |cells: &[ddi_engine::battle::Hazard]| c.receive_hazards(cells).is_ok();
        let _ = bot.receive(t, &mut deliver);
        if cpu.finished() {
            bot.end(StreamEnd::Finished, t);
            done = true;
        }
    }
    assert!(done, "the bot's play ended");
    let run = crate::battle::run_of(cpu.out_at(), cpu.life(), &cpu.score(), cpu.player().steps().len());
    r.rooms[0].borrow_mut().report_run(stage, run, None).unwrap();
    // The CPUs played on to their ends (the bot computes them as it
    // reads the room's news, on the room's song clock as it keeps it).
    for _ in 0..600 {
        r.step(1.0 / 60.0, true);
        let t = (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0;
        bot.send(t, cpu.player(), &[]);
        let _ = bot.receive(t, &mut |_| false);
    }
    let server = r.server.borrow();
    let s = server.state();
    let m = s.current.as_ref().or(s.history.last().map(|h| &h.played)).unwrap();
    let play = m.stage(stage).unwrap().play.clone().unwrap();
    let mut stepped = 0;
    for c in &order.cpus {
        let steps = match play.reports.get(&c.participant) {
            Some(ddi_room::ReportedRun::Live { steps, .. }) => *steps,
            other => panic!("{:?}: {other:?}", c.participant),
        };
        stepped += usize::from(steps > 0);
        let detail = play.details.get(&c.participant).expect("its detail");
        // Round OC (`cpu-start-v0`): a one-star CPU starts on the easiest
        // chart, Beginner, and its detail names it; where it never
        // stepped it finished there too.
        assert_eq!(detail.start.as_deref(), Some("Beginner"), "{:?}: {detail:?}", c.participant);
        if steps == 0 {
            assert_eq!(detail.chart, detail.start, "{:?}: {detail:?}", c.participant);
        }
        assert!(detail.attacks.is_some(), "its attacks counted");
    }
    let _ = stepped;
}

/// What became of the attacks against one competitor of a stage.
#[derive(Debug, Default)]
struct Received {
    /// Committed against them by the room's ledger.
    against: usize,
    taken: usize,
    late: usize,
    other: usize,
    /// Each one's spare time when it came (ms; negative: late).
    spare_ms: Vec<i64>,
}

impl Received {
    fn of(against: usize, incoming: &[crate::battle::live::Incoming]) -> Received {
        use crate::battle::live::Fate;
        Received {
            against,
            taken: incoming.iter().filter(|i| i.fate == Fate::Taken).count(),
            late: incoming.iter().filter(|i| i.fate == Fate::Late).count(),
            other: incoming
                .iter()
                .filter(|i| !matches!(i.fate, Fate::Taken | Fate::Late))
                .count(),
            spare_ms: incoming.iter().map(|i| i.spare_us() / 1_000).collect(),
        }
    }
}

/// A live stage of a person (`person`: their place in the room, the
/// others bots: CPUs at levels 6 to 8 streaming as `--mp-bots` does) at
/// `speed` (XMod), every message `latency` away, with attacks on
/// beatucada's Challenge chart: what became of the attacks against each.
fn person_among_bots(latency: Option<Latency>, person: usize, speed: f64, seed: u64) -> Vec<Received> {
    use crate::battle::live::LivePlay;
    let song = bundled("beatucada");
    let names = ["alice", "bob", "carol", "dave"];
    let people: Vec<(&'static str, Intent)> = names.iter().map(|n| (*n, Intent::Play)).collect();
    let r = Room::new(&people, latency);
    let settings = Settings {
        speed,
        ..Settings::default()
    };
    let orders = pick_and_ready_staged(&r, &song, true, 0, 1, |i, job| {
        if i == person
            && let Some(ask) = job.live.as_mut()
        {
            ask.options.scroll.speed = ddi_engine::scroll::SpeedMod::XMod(speed);
        }
    });
    let stage = orders[0].as_ref().unwrap().stage;
    for _ in 0..400 {
        if r.rooms[0].borrow().stage_started(stage) {
            break;
        }
        r.step(0.02, true);
    }
    assert!(r.rooms[0].borrow().stage_started(stage));
    let order = orders[person].clone().unwrap();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.opponents = Some(order.setup.clone());
    config.live = Some(r.handle(person));
    let mut plays = vec![
        PlaySession::start(
            &song,
            order.chart.index,
            &settings,
            config,
            FakeAudio::new(&r.host, 0.02),
            110.0,
            FakeInputs::new(&r.host),
        )
        .unwrap(),
    ];
    let zero = r.rooms[0].borrow().song_zero_at(stage).unwrap();
    struct Bot {
        cpu: ddi_engine::cpu::Opponent,
        live: LivePlay,
        done: bool,
    }
    let mut bots: Vec<(usize, Bot)> = (0..names.len())
        .filter(|i| *i != person)
        .map(|i| {
            let o = orders[i].clone().unwrap();
            let mut cpu = ddi_engine::cpu::Opponent::with_skills(
                &song,
                0,
                crate::battle::stage_ruleset(&o.rules),
                5 + i,
                seed + i as u64,
                Default::default(),
            )
            .unwrap();
            cpu.start(0.0);
            let live = LivePlay::new(r.handle(i), &o, &song, 0)
                .unwrap()
                .expect("the bot plays live");
            (i, Bot { cpu, live, done: false })
        })
        .collect();
    let _ = play_out(&r, &mut plays, 200.0, |_, _| {
        let t = (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0;
        for (_, b) in &mut bots {
            if b.done {
                continue;
            }
            b.cpu.advance(t);
            let judged = b.cpu.take_judged();
            b.live.send(t, b.cpu.player(), &judged);
            let c = &mut b.cpu;
            let mut deliver = |cells: &[ddi_engine::battle::Hazard]| c.receive_hazards(cells).is_ok();
            let _ = b.live.receive(t, &mut deliver);
            let over = c.out_at().is_some()
                || (c.finished() && t > c.player().end_time() + 1.0);
            if over {
                let end = match c.out_at() {
                    Some(at) => StreamEnd::Out {
                        at_us: (at * 1e6).round() as i64,
                    },
                    None => StreamEnd::Finished,
                };
                b.live.end(end, t);
                b.done = true;
            }
        }
    });
    r.run(3.0);
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    let server = r.server.borrow();
    let live = server.live().unwrap().stage_or_last().unwrap();
    let attacks = live.ledger().unwrap().attacks().to_vec();
    let against = |i: usize| attacks.iter().filter(|a| a.recipient == ids[i]).count();
    (0..names.len())
        .map(|i| {
            if i == person {
                Received::of(against(i), plays[0].battle().unwrap().live_incoming())
            } else {
                let b = &bots.iter().find(|(j, _)| *j == i).unwrap().1;
                Received::of(against(i), b.live.incoming())
            }
        })
        .collect()
}

/// The study behind the regression test below: a person among three bots
/// at 20, 80 and 200 ms each way (jitter as large again), as host and as
/// guest, at a fast and a slow speed, over seeds; what became of the
/// attacks against each printed.
/// `cargo test -p ddi-session --lib person_among_bots_study -- --ignored --nocapture`
#[test]
#[ignore]
fn person_among_bots_study() {
    for ms in [20u64, 80, 200] {
        for person in [0usize, 2] {
            for speed in [2.5, 0.5] {
                for seed in 1..=3u64 {
                    let latency = Latency {
                        down_ms: ms,
                        down_jitter_ms: ms,
                        up_ms: ms,
                        up_jitter_ms: ms,
                        seed,
                    };
                    let got = person_among_bots(Some(latency), person, speed, seed);
                    let line: Vec<String> = got
                        .iter()
                        .enumerate()
                        .map(|(i, g)| {
                            let min = g.spare_ms.iter().min().copied().unwrap_or(0);
                            format!(
                                "{}{}: {}/{} late {} other {} min spare {min} ms",
                                if i == person { "P" } else { "b" },
                                i,
                                g.taken,
                                g.against,
                                g.late,
                                g.other
                            )
                        })
                        .collect();
                    println!("{ms} ms, person {person}, x{speed}, seed {seed}: {}", line.join(" | "));
                }
            }
        }
    }
}

/// A person among bots at a slow home link's latency (200 ms each way and
/// as much again of jitter: up to 0.4 s one way, 0.8 s a round trip), as
/// the room's picker (whose prompt opens before their song is loaded) and
/// as a guest (whose prompt opens before the room's plan is known): the
/// room attacks them about as often as the bots (no fewer than the
/// least-attacked bot less one, and at least once), every attack goes
/// into their play, none is refused (the study above found 0.78 s to
/// spare at the least over these settings and seeds), and their stream
/// is the room's to the song's end. Before plays read what live play
/// needs at their start, the picker's play streamed nothing and was
/// never attacked (a no-show to the room).
#[test]
fn a_person_is_attacked_as_the_bots_are_at_a_slow_links_latency() {
    for person in [0usize, 2] {
        for seed in [1u64, 2] {
            let latency = Latency {
                down_ms: 200,
                down_jitter_ms: 200,
                up_ms: 200,
                up_jitter_ms: 200,
                seed,
            };
            let got = person_among_bots(Some(latency), person, 2.5, seed);
            let me = &got[person];
            let least_bot = got
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != person)
                .map(|(_, g)| g.against)
                .min()
                .unwrap();
            let all: Vec<_> = got.iter().map(|g| (g.taken, g.against, g.late)).collect();
            assert!(me.against >= 1 && me.against + 1 >= least_bot, "person {person}, seed {seed}: {all:?}");
            assert_eq!(me.taken, me.against, "person {person}, seed {seed}: {all:?}");
            for g in &got {
                assert_eq!((g.late, g.other), (0, 0), "person {person}, seed {seed}: {all:?}");
                assert_eq!(g.taken, g.against);
            }
        }
    }
}

/// The clocks' drift during a live stage (`ddi_room::live::slew`): two
/// players whose sound cards run 500 millionths fast and slow against the
/// room's clock, both autoplayed. Each play's own judging stays on its
/// audio clock (its judgments exactly those of the same plays without
/// drift), while its stream's and its views' times follow the room's
/// clock: each device's correction is its drift, the other's field shows
/// its taps where its notes are (its clock's shift as its taps say it),
/// and the view's delay is what it is without drift, never a stall.
#[test]
fn a_live_stage_keeps_the_room_s_clock_while_the_devices_drift_and_judges_as_without() {
    let song = bundled("beatucada");
    let lat = Some(Latency {
        down_ms: 40,
        down_jitter_ms: 30,
        up_ms: 40,
        up_jitter_ms: 30,
        seed: 9,
    });
    let people = [("alice", Intent::Play), ("bob", Intent::Play)];
    let run = |ppm: &[f64]| {
        let r = Room::drifting(&people, lat, ppm);
        let orders = pick_and_ready(&r, &song, false, CHART);
        let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
        let start = *r.host.borrow();
        let mut seen = Vec::new();
        let ended = play_out(&r, &mut plays, 400.0, |t, plays| {
            if (t * 60.0).round() as i64 % 60 == 0 {
                let states: Vec<(f64, f64, i64, u32)> = plays
                    .iter()
                    .map(|p| {
                        let b = p.battle().unwrap();
                        let l = b.live_state().unwrap();
                        let shift = b.remote_shift_us().first().copied().unwrap_or(0);
                        (l.slew_ms, l.delay_ms, shift, l.stalls)
                    })
                    .collect();
                seen.push((t, states));
            }
        });
        assert!(ended.iter().all(Option::is_some));
        let judged: Vec<String> = plays
            .iter()
            .map(|p| format!("{:?}", p.player.judge().notes()))
            .collect();
        (judged, seen, *r.host.borrow() - start)
    };
    let (still, steady, _) = run(&[]);
    let (drifting, seen, _) = run(&[500.0, -500.0]);
    assert_eq!(still, drifting, "the plays judged exactly as without drift");
    let (t, last) = seen.iter().rev().find(|(t, _)| *t > 60.0).unwrap().clone();
    // Alice's clock runs fast: her song time ahead of the room's, her
    // correction the drift's (room − own), about 0.5 ms a second.
    let want = 0.5 * t;
    assert!((last[0].0 + want).abs() < 8.0, "{t}: {:?}", last[0]);
    assert!((last[1].0 - want).abs() < 8.0, "{t}: {:?}", last[1]);
    // Each sees the other's taps on the other's clock: its shift is the
    // other's correction (µs) as it was over its last few taps (the
    // median of nine, some seconds back: a few ms behind it now).
    assert!((last[0].2 as f64 / 1e3 - last[1].0).abs() < 12.0, "{last:?}");
    assert!((last[1].2 as f64 / 1e3 - last[0].0).abs() < 12.0, "{last:?}");
    assert!(last[0].2 > 30_000 && last[1].2 < -30_000, "{last:?}");
    // The view's delay as without drift, and no stall.
    let steady_last = &steady.iter().rev().find(|(s, _)| *s <= t).unwrap().1;
    for (a, b) in last.iter().zip(steady_last) {
        assert!(a.1 <= b.1 + 40.0, "{a:?} against {b:?}");
        assert_eq!(a.3, 0, "{a:?}");
    }
}

/// Round FX: the maintainer's online stage logged "the song clock and the
/// room's disagree by 20.9 ms" and "in step with the room's again" about
/// once a second for the whole stage. Once a second desktop's audio
/// housekeeping (the output's latencies read from the system) ran between
/// the frame's time being taken and its play's live part reading the wall
/// clock, so for that frame the room's song time was read that much later
/// than the play's own. Here each play's clocks are read 45 ms after its
/// frame's time once a second (past the estimate's uncertainty over the
/// fake room's ticks): nothing is said, the correction is what it is
/// without the late reads, and the plays judge exactly as without.
#[test]
fn a_frame_read_late_once_a_second_is_no_disagreement_with_the_room_s_clock() {
    let song = bundled("beatucada");
    let lat = Some(Latency {
        down_ms: 20,
        down_jitter_ms: 1,
        up_ms: 20,
        up_jitter_ms: 1,
        seed: 4,
    });
    let people = [("alice", Intent::Play), ("bob", Intent::Play)];
    let run = |lag: f64| {
        let r = Room::new(&people, lat);
        let orders = pick_and_ready(&r, &song, false, CHART);
        let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
        let mut said = Vec::new();
        let mut frame = 0u64;
        let mut slew = Vec::new();
        let ended = play_out(&r, &mut plays, 400.0, |t, plays| {
            for p in plays.iter_mut() {
                said.extend(p.take_battle_log().into_iter().filter(|l| l.contains("song clock")));
            }
            if (t * 60.0).round() as i64 % 600 == 0 {
                let now: Vec<(f64, f64)> = plays
                    .iter()
                    .map(|p| {
                        let l = p.battle().unwrap().live_state().unwrap();
                        (l.slew_ms, l.slew_off_ms)
                    })
                    .collect();
                slew.push(now);
            }
            frame += 1;
            r.lag.set(if frame.is_multiple_of(60) { lag } else { 0.0 });
        });
        assert!(ended.iter().all(Option::is_some));
        let judged: Vec<String> = plays
            .iter()
            .map(|p| format!("{:?}", p.player.judge().notes()))
            .collect();
        (said, slew, judged)
    };
    let (said_still, slew_still, judged_still) = run(0.0);
    let (said, slew, judged) = run(0.045);
    assert_eq!(judged, judged_still, "judged exactly as without");
    assert!(said_still.is_empty(), "{said_still:?}");
    assert!(said.is_empty(), "{} lines: {:?}", said.len(), &said[..said.len().min(6)]);
    // The room's song time read at the frame's own time: the correction
    // and its reading as without (`slew-v0`'s, nudged by each late read,
    // was 0.7 ms off by the end).
    assert_eq!(slew.len(), slew_still.len());
    for (a, b) in slew.iter().zip(&slew_still) {
        for (x, y) in a.iter().zip(b) {
            assert!(
                (x.0 - y.0).abs() < 0.05 && (x.1 - y.1).abs() < 0.05,
                "{slew:?} against {slew_still:?}"
            );
        }
    }
}

/// A whole live stage through the screens (the UI harness: each device's
/// stage prompt and results on its own `Ui`, their clocks the room's), three
/// devices over the fake room with latency: Alice (the host) and Bob play,
/// Carol watches. Ready is pressed on the prompts and the room starts the
/// stage on every one; Bob's device joins two seconds late (his first notes
/// missed); Alice's socket drops mid-stage and reconnects; attacks go both
/// ways; Bob leaves the stage's play once both have been attacked (a
/// forfeit), which decides it early; Carol's view runs to Alice's finish,
/// not to the decision; each results screen shows the Standings, confirmed.
#[test]
fn a_live_stage_through_the_screens_of_three_devices() {
    use ddi_ui::TextMode;
    use ddi_ui::screens::data::ResultsKind;
    use ddi_ui::screens::prompt::{PromptChoice, PromptScreen, PromptState};
    use ddi_ui::screens::results::{ResultsActions, ResultsScreen};
    use ddi_ui::screens::{DESIGN, Env};
    use ddi_ui::testing::Harness;
    let song = bundled("beatucada");
    let r = Room::new(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Watch),
        ],
        Some(Latency {
            down_ms: 40,
            down_jitter_ms: 40,
            up_ms: 40,
            up_jitter_ms: 40,
            seed: 11,
        }),
    );
    let orders = pick_and_prepare(&r, &song, true, 0);
    let stage = orders[0].as_ref().unwrap().stage;
    assert!(orders[2].as_ref().unwrap().watching);
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    let env = || {
        Env::new(
            Rc::new(ddi_ui::look::Plain),
            Rc::new(|s: &str| s.to_lowercase()),
        )
    };
    let envs: Vec<Env> = (0..3).map(|_| env()).collect();
    let chosen: Vec<Rc<RefCell<Vec<PromptChoice>>>> = (0..3).map(|_| Rc::default()).collect();
    let mut hs: Vec<Harness> = (0..3)
        .map(|_| Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Own))
        .collect();
    let noop: ddi_ui::screens::room::RoomShell = Rc::new(|_, _| {});
    for i in 0..3 {
        let sink = chosen[i].clone();
        hs[i].push(
            PromptScreen::new(
                envs[i].clone(),
                Rc::new(RefCell::new(PromptState::default())),
                Rc::new(move |c, _| sink.borrow_mut().push(c)),
            )
            .with_room(r.rooms[i].clone(), stage, noop.clone()),
        );
    }
    // The screens on the room's clock (they tick their clients with it).
    let ui = |r: &Room, hs: &mut [Harness], dt: f32| {
        for h in hs.iter_mut() {
            h.ui.set_clock(wall(*r.host.borrow()) as f64 / 1_000.0);
            h.run(dt);
        }
    };
    ui(&r, &mut hs, 0.3);
    assert!(hs[2].texts().iter().any(|t| t == "Watching"), "{:?}", hs[2].texts());
    // Ready pressed on the players' prompts (Enter on Ready).
    for h in hs.iter_mut().take(2) {
        h.key("Enter", "Enter");
    }
    for _ in 0..25 {
        r.step(0.02, true);
        ui(&r, &mut hs, 0.02);
    }
    assert!(
        r.rooms[0].borrow().ready() && r.rooms[1].borrow().ready(),
        "{:?}",
        chosen
    );
    // The room counts down and starts the stage: Start on every prompt.
    for _ in 0..400 {
        if chosen.iter().all(|c| c.borrow().contains(&PromptChoice::Start)) {
            break;
        }
        r.step(0.02, true);
        ui(&r, &mut hs, 0.02);
    }
    assert!(
        chosen.iter().all(|c| c.borrow().contains(&PromptChoice::Start)),
        "{chosen:?}"
    );
    // Alice and Carol start at once; Bob's device two seconds late.
    let mut plays = vec![
        session_for(&r, &song, orders[0].as_ref().unwrap(), 0, 0.0),
        session_for(&r, &song, orders[2].as_ref().unwrap(), 2, 0.0),
    ];
    let zero = r.rooms[0].borrow().song_zero_at(stage).unwrap();
    let song_now = |r: &Room| (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0;
    while song_now(&r) < 2.0 {
        r.step(1.0 / 60.0, false);
        let now = *r.host.borrow();
        for p in &mut plays {
            let _ = p.tick(HostTime(now));
        }
        r.rooms[1].borrow_mut().tick(wall(now));
    }
    plays.insert(1, session_for(&r, &song, orders[1].as_ref().unwrap(), 1, 0.0));
    *r.play_devices.borrow_mut() = vec![0, 1, 2];
    let t = plays[1].player.judge_time(HostTime(*r.host.borrow()));
    assert!(t > 1.5, "Bob joined part-way: {t}");
    assert!(plays[1].battle().unwrap().me_in(&plays[1].player));
    let server = r.server.clone();
    let (mut dropped, mut left_at, mut decided_at) = (false, None, None);
    let mut carol_over_at_decision = None;
    let (mut alice_done, mut carol_done) = (None, None);
    let mut ended = play_out(&r, &mut plays, 300.0, |t, plays| {
        if t > 20.0 && !dropped {
            dropped = true;
            server.borrow_mut().drop_socket(ids[0]);
        }
        // Bob leaves once attacks have gone both ways into the plays and
        // the one against him has passed.
        let taken = |p: &PlaySession<FakeAudio, FakeInputs>| {
            p.battle()
                .and_then(|b| b.live_state())
                .is_some_and(|l| l.incoming.iter().any(|x| x.fate == crate::battle::live::Fate::Taken))
        };
        let both = taken(&plays[0]) && taken(&plays[1]);
        let host = *r.host.borrow();
        if both && left_at.is_none() && plays[1].battle().is_some_and(|b| b.incoming(&plays[1].player).is_none()) {
            left_at = Some(t);
            plays[1].leave();
        }
        for (k, done) in [(0usize, &mut alice_done), (2, &mut carol_done)] {
            if done.is_none() && plays[k].player.started() && !plays[k].song_going() {
                *done = Some(t);
            }
        }
        if decided_at.is_none() && plays[2].battle().is_some_and(|b| b.decided()) {
            decided_at = Some(t);
            carol_over_at_decision = plays[2].watch(host).map(|w| w.over);
        }
    });
    assert!(dropped);
    let left_at = left_at.unwrap_or_else(|| {
        let s = server.borrow();
        let l = s.live().and_then(|l| l.stage_or_last()).and_then(|l| l.ledger());
        panic!(
            "attacks both ways: {:?}",
            l.map(|l| l.attacks().iter().map(|a| (a.sender, a.recipient, a.clear_us)).collect::<Vec<_>>())
        )
    });
    let decided_at = decided_at.expect("decided early");
    assert!(decided_at >= left_at);
    assert_eq!(carol_over_at_decision, Some(false), "Carol watches on past the decision");
    // Her view runs to Alice's finish (drawn its delay behind), not to
    // the decision.
    let (alice_done, carol_done) = (alice_done.unwrap(), carol_done.unwrap());
    assert!(carol_done >= alice_done && carol_done > decided_at + 10.0, "{decided_at} {alice_done} {carol_done}");
    let outcomes: Vec<_> = ended
        .iter_mut()
        .map(|e| e.take().expect("every play ended"))
        .collect();
    assert!(outcomes[0].1.confirmed_early && outcomes[2].1.confirmed_early);
    assert_eq!(outcomes[1].1.mine, ddi_room::Run::Forfeit);
    assert!(outcomes[2].1.watched);
    // Attacks both ways went into the plays (none late; one the room
    // committed against Bob as he left comes to a play that is out).
    for (i, p) in plays.iter().take(2).enumerate() {
        let b = p.battle().unwrap();
        let incoming = b.live_state().unwrap().incoming;
        let fates: Vec<_> = incoming.iter().map(|x| x.fate).collect();
        assert!(fates.contains(&crate::battle::live::Fate::Taken), "{i}: {fates:?}");
        assert!(!fates.contains(&crate::battle::live::Fate::Late), "{i}: {fates:?}");
    }
    // The runs reported, as the shells report them; each device's results
    // with the Standings.
    for (i, (_, o)) in outcomes.into_iter().enumerate() {
        if !o.watched {
            r.rooms[i]
                .borrow_mut()
                .report_played(o.stage, o.mine, o.ranking, o.confirmed_early, o.details)
                .unwrap();
        }
    }
    for i in 0..3 {
        let mut data = ddi_ui::screens::sample::results();
        data.kind = ResultsKind::Stage;
        data.quit = i == 1;
        let results = ResultsScreen::new(envs[i].clone(), data, ResultsActions::default())
            .with_room(r.rooms[i].clone(), stage);
        hs[i].push(if i == 2 { results.watched() } else { results });
    }
    for _ in 0..100 {
        r.step(0.05, true);
        ui(&r, &mut hs, 0.05);
    }
    for (i, env) in envs.iter().enumerate() {
        let view = env.state.borrow().stage.clone().expect("the standings");
        assert!(view.confirmed, "{i}: {view:?}");
        assert_eq!(view.rows.len(), 2, "{i}: the two competitors");
        let row = |id: ddi_room::ParticipantId| {
            view.rows
                .iter()
                .find(|x| x.id == id.0)
                .unwrap_or_else(|| panic!("{i}: {id:?} in {:?}", view.rows))
        };
        let (alice, bob) = (row(ids[0]), row(ids[1]));
        assert_eq!((alice.place, bob.place), (Some(1), Some(2)), "{i}");
        assert_eq!(view.watched, i == 2);
        if i < 2 {
            assert!(view.rows.iter().any(|x| x.me));
        }
    }
    let s = r.server.borrow().state().clone();
    assert!(s.stage(stage).unwrap().play.as_ref().unwrap().song_ended);
}

/// An audience seat's HTTP answered from the fake room: who `who` is and
/// the audience join (the link's key the fake's own), its seat's socket
/// `latency` away.
struct AudienceHttp {
    server: SharedFake,
    who: &'static str,
    latency: Option<Latency>,
    out: Vec<(u64, ApiResponse)>,
}

impl Http for AudienceHttp {
    fn start(&mut self, id: u64, req: ApiRequest) {
        // As the server answers it (`FakeServer::answer_http`).
        let room = HttpRoom {
            name: "Live",
            grants_anyone: true,
        };
        let asked = (req.method.as_str(), req.path.as_str(), req.body.as_deref());
        let (status, body) = self
            .server
            .borrow_mut()
            .answer_http(Some(self.who), room, asked, self.latency)
            .filter(|_| req.path == "/me" || req.path.ends_with("/audience"))
            .unwrap_or_else(|| panic!("unexpected {req:?}"));
        self.out.push((
            id,
            ApiResponse {
                status,
                body,
                session: None,
            },
        ));
    }

    fn poll(&mut self) -> Vec<(u64, ApiResponse)> {
        std::mem::take(&mut self.out)
    }
}

/// `who`'s seat in the room's audience (its socket `latency` away).
fn audience_seat(
    r: &Room,
    who: &'static str,
    latency: Option<Latency>,
) -> Rc<RefCell<ddi_ui::state::audience::AudienceClient>> {
    let online = Online::new(
        Box::new(AudienceHttp {
            server: r.server.clone(),
            who,
            latency,
            out: Vec::new(),
        }),
        OnlineConfig {
            platform: Platform::Web,
            site: "http://localhost:8080/".into(),
        },
    )
    .shared();
    online.borrow_mut().check();
    online.borrow_mut().poll(0);
    Rc::new(RefCell::new(ddi_ui::state::audience::AudienceClient::new(
        online,
        "Room000001.audienceAUDIENCEaudien01",
        Box::new(ddi_room::fake::FakeAudienceSocket::new(r.server.clone())),
        None,
        wall(*r.host.borrow()),
    )))
}

/// Someone watching with the room's audience (not a member) follows a live
/// stage with attacks: the song read from the room's share as the public
/// view names it, the stage handed over once the room started it, the
/// music and every field the audience's delay behind the room's song time
/// (within its ceiling), the fields fed by the audience's frames, four a
/// second, equal at the song's end to a member's who watches (every
/// competitor's combo, out or not, the shocks the room committed against
/// each), the room's decision shown, the count told to the members; a
/// relay's restart mid-stage changes none of it.
#[test]
fn the_audience_watches_a_live_stage_behind_the_room_with_the_members_fields() {
    let song = bundled("beatucada");
    let latency = Latency {
        down_ms: 40,
        down_jitter_ms: 60,
        up_ms: 40,
        up_jitter_ms: 60,
        seed: 3,
    };
    let r = Room::under(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Watch),
        ],
        Some(latency),
        &[],
        RoomPolicy::default().with_live().with_audience(),
    );
    let aud = audience_seat(
        &r,
        "dora",
        Some(Latency {
            down_ms: 80,
            down_jitter_ms: 40,
            up_ms: 80,
            up_jitter_ms: 40,
            seed: 11,
        }),
    );
    let tick_aud = || aud.borrow_mut().tick(wall(*r.host.borrow()));
    tick_aud();
    let orders = pick_and_ready(&r, &song, true, 0);
    // The seat saw the room and its song; it prepares the song from the
    // share, as a shell does.
    for _ in 0..50 {
        r.step(0.02, true);
        tick_aud();
    }
    let e = entry_at(&song, 0);
    let jobs = aud.borrow_mut().take_load_jobs();
    assert_eq!(jobs.len(), 1, "the stage's song, once");
    for job in jobs {
        assert_eq!(job.share.as_deref(), Some("abc12345"));
        let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
        let picked = Picked {
            song: SongEntry {
                id: job.song.clone(),
                ..e.clone()
            },
            chart: e.charts[0].clone(),
        };
        aud.borrow_mut().finish_load(&job, Ok((picked, prepared.live)));
    }
    // The members' plays start at the room's instant.
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0, 0.0]);
    // The seat's order comes once the room started it and a frame said
    // the room's clock.
    let mut order = None;
    for _ in 0..200 {
        r.step(0.02, false);
        for p in plays.iter_mut() {
            let _ = p.tick(HostTime(*r.host.borrow()));
        }
        tick_aud();
        order = aud.borrow_mut().take_stage_order();
        if order.is_some() {
            break;
        }
    }
    let order = order.expect("the audience's stage");
    assert!(order.watching && order.cpus.is_empty() && order.for_audience());
    assert_eq!(order.live.as_ref().unwrap().people.len(), 2);
    assert!(!aud.borrow().plan_mismatch(order.stage), "the room's plan, here too");
    let delay = aud.borrow().music_delay_ms(order.stage) as f64 / 1_000.0;
    assert!(delay > 0.0 && delay <= 2.0);
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.opponents = Some(order.setup.clone());
    let host = r.host.clone();
    config.live = Some(crate::battle::live::LiveHandle {
        room: aud.clone(),
        wall_ms: Rc::new({
            let host = host.clone();
            move || wall(*host.borrow())
        }),
        host_s: Rc::new(move || *host.borrow()),
    });
    let audience_play = PlaySession::start(
        &song,
        order.chart.index,
        &settings,
        config,
        FakeAudio::new(&r.host, 0.02),
        110.0,
        FakeInputs::new(&r.host),
    )
    .unwrap();
    plays.push(audience_play);
    let zero = r.rooms[0].borrow().song_zero_at(order.stage).unwrap();
    let mut behind = Vec::new();
    let mut most_delay: f64 = 0.0;
    let mut restarted = false;
    // Who attacks whom as the member who watches and the audience see it
    // (the same lines, each by its ends' participants), and the count
    // never on the room's status line while the stage is played.
    let mut lines: [std::collections::BTreeSet<(u32, u64, u64)>; 2] = Default::default();
    let mut member_behind = Vec::new();
    let mut ended = play_out(&r, &mut plays, 200.0, |t, plays| {
        let host = *r.host.borrow();
        let song_t = (wall(host) as f64 - zero.0 as f64) / 1_000.0;
        let a = plays[3].player.judge_time(HostTime(host));
        if song_t > 2.0 {
            behind.push(song_t - a);
            member_behind.push(song_t - plays[2].player.judge_time(HostTime(host)));
            let line = String::from(ddi_ui::screens::room::status(&r.rooms[0].borrow()));
            assert!(!line.contains("watching"), "{line}");
        }
        for (k, p) in plays[2..4].iter().enumerate() {
            let b = p.battle().unwrap();
            let who: Vec<u64> = b.views().iter().map(|v| v.participant.0).collect();
            for l in b.seen_links() {
                lines[k].insert((l.attack, who[l.from], who[l.to]));
            }
        }
        if let Some(l) = plays[3].battle().unwrap().live_state() {
            most_delay = most_delay.max(l.delay_ms);
        }
        // A relay restarts mid-stage: its seats keep their sockets.
        if !restarted && t > 30.0 {
            restarted = true;
            for k in 0..4 {
                r.server.borrow_mut().restart_relay(k);
            }
        }
    });
    let (_, watched) = ended[3].take().expect("the audience's play ended");
    assert!(watched.watched);
    // The music the delay behind the room's song time, steadily.
    let (lo, hi) = behind
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
    // (Behind by the delay and the clock's error from the frames' times:
    // the quickest trip down and the frame's building, never ahead.)
    eprintln!("audience: the music {lo:.3}..{hi:.3} s behind the room's song time, for {delay} s");
    assert!(
        lo >= delay - 0.01 && hi <= delay + 0.3 && hi - lo < 0.05,
        "{lo:.3}..{hi:.3} behind, for {delay}"
    );
    // The fields' own delay beyond the music's within the ceiling.
    eprintln!("audience: the fields at most {most_delay:.0} ms beyond the music");
    assert!(
        most_delay + hi * 1_000.0 <= ddi_room::audience::AUDIENCE_V0.presentation_delay_ms as f64,
        "{most_delay} ms beyond {delay} s"
    );
    // The member who watches hears the music behind the room's song time
    // too (`WATCH_MUSIC_V0`, 0.4 s with nothing measured before), so that
    // it matches the fields drawn behind; those who play hear it on time.
    let music = r.rooms[2].borrow().watch_music_ms(order.stage) as f64 / 1_000.0;
    assert_eq!(music, 0.4);
    let (lo, hi) = member_behind
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
    eprintln!("member who watches: the music {lo:.3}..{hi:.3} s behind the room's song time");
    assert!(lo >= music - 0.06 && hi <= music + 0.1, "{lo:.3}..{hi:.3} for {music}");
    assert_eq!(r.rooms[0].borrow().watch_music_ms(order.stage), 0);
    // The fields as the member who watches has them.
    let member = plays[2].battle().unwrap();
    let audience = plays[3].battle().unwrap();
    let mv = member.views();
    let av = audience.views();
    assert_eq!(av.len(), 2);
    for (m, a) in mv.iter().zip(&av) {
        assert_eq!((m.participant, m.combo, m.out), (a.participant, a.combo, a.out));
        assert!(a.combo > 50, "{a:?}");
    }
    for (m, a) in member.feeds().zip(audience.feeds()) {
        assert_eq!(m.shocks().len(), a.shocks().len(), "the same shocks");
    }
    assert_eq!(aud.borrow().sockets(), 1, "the relay's restart opened no socket");
    assert!(!lines[0].is_empty(), "attacks between the players");
    assert_eq!(lines[0], lines[1], "the same lines for both who watch");
    // The members heard the count (said between stages only: never
    // above while the stage was played).
    r.run(3.0);
    assert_eq!(r.rooms[0].borrow().audience(), Some((1, true)));
}

/// Two players, two CPUs and a member who watches, attacks on: the
/// watcher's socket is lost for longer than the room keeps frames to
/// resume from (its device not ticked meanwhile), during which Bob goes
/// out. Back, it gets the stage as a snapshot: Bob is out on its field
/// (review finding session-3), and the CPUs it computes are judged on
/// with the room's checkpoints, never held at the snapshot's and then
/// trailing the room by the checkpoints it missed (session-2).
#[test]
fn a_watcher_back_after_a_long_drop_sees_who_went_out_and_its_cpus_keep_up() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Watch),
        ],
        None,
    );
    for _ in 0..10 {
        r.run(0.5);
        if r.rooms.iter().all(|x| x.borrow().room_now().is_some()) {
            break;
        }
    }
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.seats = 4;
    rules.cpu.mode = ddi_room::CpuMode::Roster;
    rules.cpu.roster = (0..2u64)
        .map(|i| ddi_room::OpponentSpec {
            level: 7,
            seed: 70 + i,
            personality: None,
            name: Some(format!("Robo{i}")),
            targeting: None,
        })
        .collect();
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(1.0);
    let orders = pick_and_ready(&r, &song, true, 0);
    let stage = orders[0].as_ref().unwrap().stage;
    let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0, 0.0]);
    let zero = r.rooms[0].borrow().song_zero_at(stage).unwrap();
    let song_t = || (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0;
    let ids: Vec<_> = r.rooms.iter().map(|x| x.borrow().me()).collect();
    let tick = |plays: &mut [PlaySession<FakeAudio, FakeInputs>], who: &[usize]| {
        r.step(1.0 / 60.0, false);
        let host = *r.host.borrow();
        for &i in who {
            let _ = plays[i].tick(HostTime(host));
        }
    };
    while song_t() < 8.0 {
        tick(&mut plays, &[0, 1, 2]);
    }
    r.server.borrow_mut().drop_socket(ids[2]);
    // Carol's device not ticked for 45 s: the room's frames of that time
    // are past resuming from.
    while song_t() < 53.0 {
        tick(&mut plays, &[0, 1]);
    }
    assert!(
        matches!(r.server.borrow().live().unwrap().stage_or_last().unwrap().end(ids[1]), Some(StreamEnd::Out { .. })),
        "bob went out meanwhile"
    );
    while song_t() < 58.0 {
        tick(&mut plays, &[0, 1, 2]);
    }
    let b = plays[2].battle().unwrap();
    let views = b.views();
    let bob = views.iter().find(|v| v.participant == ids[1]).expect("bob's field");
    assert!(bob.out, "bob, out while carol was away, shown out: {bob:?}");
    // The CPUs computed on carol's device are judged on to the room's
    // song time, here and twenty seconds later.
    for wait in [0.0, 20.0] {
        let until = song_t() + wait;
        while song_t() < until {
            tick(&mut plays, &[0, 1, 2]);
        }
        let now_us = (song_t() * 1e6) as i64;
        for at in plays[2].battle().unwrap().cpu_at_us() {
            assert!(now_us - at < 3_000_000, "a CPU at {at} µs, the room's song at {now_us} µs");
        }
    }
}

/// Someone who opens the room's audience link part-way into a stage
/// (the reload case: a seat that arrives during it, then Watch) sees the
/// stage as it stands from its first frames: a player who went out before
/// it came is out on its field, the attacks committed before it came are
/// on the fields, and the CPUs it computes catch up with the room's song
/// time at once rather than trailing it for the rest of the stage
/// (review finding session-1).
#[test]
fn an_audience_seat_that_arrives_part_way_sees_the_stage_as_it_stands() {
    let song = bundled("beatucada");
    let r = Room::under(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Watch),
        ],
        None,
        &[],
        RoomPolicy::default().with_live().with_audience(),
    );
    for _ in 0..10 {
        r.run(0.5);
        if r.rooms.iter().all(|x| x.borrow().room_now().is_some()) {
            break;
        }
    }
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.seats = 4;
    rules.cpu.mode = ddi_room::CpuMode::Roster;
    rules.cpu.roster = (0..2u64)
        .map(|i| ddi_room::OpponentSpec {
            level: 7,
            seed: 70 + i,
            personality: None,
            name: Some(format!("Robo{i}")),
            targeting: None,
        })
        .collect();
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(1.0);
    let orders = pick_and_ready(&r, &song, true, 0);
    let stage = orders[0].as_ref().unwrap().stage;
    assert_eq!(orders[0].as_ref().unwrap().cpus.len(), 2);
    // Bob misses everything and goes out early.
    let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0, 0.0]);
    let zero = r.rooms[0].borrow().song_zero_at(stage).unwrap();
    let song_t = || (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0;
    let ended = play_out(&r, &mut plays, 45.0, |_, _| {});
    assert!(ended.iter().all(Option::is_none), "everyone still plays or watches");
    let bob = orders[1].as_ref().unwrap().me;
    assert!(
        matches!(r.server.borrow().live().unwrap().stage_or_last().unwrap().end(bob), Some(StreamEnd::Out { .. })),
        "bob is out before the seat comes"
    );
    let committed_before: Vec<(ddi_room::ParticipantId, usize)> = r
        .server
        .borrow()
        .live()
        .unwrap()
        .stage_or_last()
        .unwrap()
        .ledger()
        .unwrap()
        .attacks()
        .iter()
        .map(|a| (a.recipient, a.cells.len()))
        .collect();
    assert!(!committed_before.is_empty(), "attacks before the seat came");
    // The seat arrives, its song prepared from the share, a while on its
    // page (its frames and snapshot read by its client, no play yet).
    let aud = audience_seat(&r, "dora", None);
    let tick_aud = || aud.borrow_mut().tick(wall(*r.host.borrow()));
    let e = entry_at(&song, 0);
    let _ = play_out(&r, &mut plays, 4.0, |_, _| {
        tick_aud();
        let jobs = aud.borrow_mut().take_load_jobs();
        for job in jobs {
            let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
            let picked = Picked {
                song: SongEntry {
                    id: job.song.clone(),
                    ..e.clone()
                },
                chart: e.charts[0].clone(),
            };
            aud.borrow_mut().finish_load(&job, Ok((picked, prepared.live)));
        }
    });
    assert!(aud.borrow_mut().take_stage_order().is_none(), "begun before it came: Watch hands it over");
    // Watch pressed.
    let order = aud.borrow_mut().watch_now().expect("Watch hands the stage over");
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.opponents = Some(order.setup.clone());
    let host = r.host.clone();
    config.live = Some(crate::battle::live::LiveHandle {
        room: aud.clone(),
        wall_ms: Rc::new({
            let host = host.clone();
            move || wall(*host.borrow())
        }),
        host_s: Rc::new(move || *host.borrow()),
    });
    let mut watched = PlaySession::start(
        &song,
        order.chart.index,
        &settings,
        config,
        FakeAudio::new(&r.host, 0.02),
        110.0,
        FakeInputs::new(&r.host),
    )
    .unwrap();
    // Three seconds on (the audience's delay behind the room's song).
    for _ in 0..180 {
        r.step(1.0 / 60.0, false);
        let host = *r.host.borrow();
        for p in plays.iter_mut() {
            let _ = p.tick(HostTime(host));
        }
        let _ = watched.tick(HostTime(host));
    }
    let b = watched.battle().unwrap();
    let views = b.views();
    let bob_view = views.iter().find(|v| v.participant == bob).expect("bob's field");
    assert!(bob_view.out, "bob, out before the seat came, shown out: {bob_view:?}");
    // Every shock committed before it came is on a field.
    let shocks: usize = b.feeds().map(|f| f.shocks().len()).sum();
    let before: usize = committed_before.iter().map(|(_, n)| n).sum();
    assert!(shocks >= before, "{shocks} shocks on the fields, {before} committed before the seat came");
    // The CPUs computed here judged to about the room's song time.
    let now_us = (song_t() * 1e6) as i64;
    for at in b.cpu_at_us() {
        assert!(now_us - at < 3_000_000, "a CPU at {at} µs, the room's song at {now_us} µs");
    }
}

/// Round D1 (revision 11): a seat that starts watching part-way draws a
/// competitor on the chart of the ladder they are on at once, from the
/// snapshot's word on their last step (before, on the stage's chart until
/// their next step), and one who left the stage is shown as having left,
/// not as out by their life, so that every device ranks them last as the
/// stage does. Alice plays, Bob misses everything and steps down the
/// ladder, Carol plays and quits; the seat comes seconds after Bob's
/// last step and Carol's leaving (past the frames a resume replays).
#[test]
fn a_seat_part_way_draws_each_competitor_on_their_chart_and_one_who_left_as_left() {
    let song = bundled("beatucada");
    const HARD: usize = 5;
    let r = Room::under(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Play),
        ],
        None,
        &[],
        RoomPolicy::default().with_live().with_audience(),
    );
    for _ in 0..10 {
        r.run(0.5);
        if r.rooms.iter().all(|x| x.borrow().room_now().is_some()) {
            break;
        }
    }
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::Adaptive;
    rules.easiest = ddi_room::AtEasiest::Out;
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(1.0);
    let orders = pick_and_ready(&r, &song, true, HARD);
    let (bob, carol) = (orders[1].as_ref().unwrap().me, orders[2].as_ref().unwrap().me);
    let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0, 0.0]);
    // Carol quits a few seconds into the notes; then on until Bob has
    // stepped down and his last step is three seconds old (an audience
    // resume replays two seconds of frames), Bob still in.
    let (mut left, mut steps, mut since) = (false, 0usize, 0.0f64);
    let began = *r.host.borrow();
    loop {
        let _ = play_out(&r, &mut plays, 0.25, |_, plays| {
            if !left && plays[2].player.started() && plays[2].player.tally().taps[0] >= 8 {
                left = true;
                plays[2].leave();
            }
        });
        let t = *r.host.borrow() - began;
        let n = plays[1].player.steps().len();
        if n != steps {
            (steps, since) = (n, t);
        }
        if left && steps >= 1 && t - since >= 3.0 {
            break;
        }
        assert!(t < 80.0, "Carol left ({left}) and Bob stepped down ({steps}) within the song");
    }
    let server_end = |who| r.server.borrow().live().unwrap().stage_or_last().unwrap().end(who);
    assert_eq!(server_end(carol), Some(StreamEnd::Forfeit));
    assert_eq!(server_end(bob), None, "Bob still in");
    let rung_now = plays[1].player.steps().last().map(|s| s.rung);
    let aud = audience_seat(&r, "dora", None);
    let tick_aud = || aud.borrow_mut().tick(wall(*r.host.borrow()));
    let e = entry_at(&song, HARD);
    let _ = play_out(&r, &mut plays, 4.0, |_, _| {
        tick_aud();
        let jobs = aud.borrow_mut().take_load_jobs();
        for job in jobs {
            let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
            let picked = Picked {
                song: SongEntry {
                    id: job.song.clone(),
                    ..e.clone()
                },
                chart: e.charts[0].clone(),
            };
            aud.borrow_mut().finish_load(&job, Ok((picked, prepared.live)));
        }
    });
    let order = aud.borrow_mut().watch_now().expect("Watch hands the stage over");
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.opponents = Some(order.setup.clone());
    let host = r.host.clone();
    config.live = Some(crate::battle::live::LiveHandle {
        room: aud.clone(),
        wall_ms: Rc::new({
            let host = host.clone();
            move || wall(*host.borrow())
        }),
        host_s: Rc::new(move || *host.borrow()),
    });
    let mut watched = PlaySession::start(
        &song,
        order.chart.index,
        &settings,
        config,
        FakeAudio::new(&r.host, 0.02),
        110.0,
        FakeInputs::new(&r.host),
    )
    .unwrap();
    for _ in 0..120 {
        r.step(1.0 / 60.0, false);
        let host = *r.host.borrow();
        for p in plays.iter_mut() {
            let _ = p.tick(HostTime(host));
        }
        let _ = watched.tick(HostTime(host));
    }
    let b = watched.battle().unwrap();
    let views = b.views();
    let at = |who| views.iter().position(|v| v.participant == who).expect("their field");
    // Carol left: out, and said so; Bob, where out by now, by his life.
    let c = &views[at(carol)];
    assert!(c.out && c.left, "Carol shown as having left: {c:?}");
    assert!(!views[at(bob)].left, "{:?}", views[at(bob)]);
    assert!(b.feeds().nth(at(carol)).unwrap().left());
    // Bob's field knows the chart he was on when the seat came.
    let rung = rung_now.expect("Bob stepped down before the seat came");
    let seen: Vec<u8> = b.feeds().nth(at(bob)).unwrap().steps().map(|s| s.2).collect();
    assert!(seen.contains(&rung), "Bob on rung {rung} when the seat came; his field knows {seen:?}");
}

/// An audience seat watching from the start goes back to its page while
/// the stage goes on, then presses Watch again: the stage handed over as
/// it stands, with what the first watch read and what came meanwhile (a
/// player who went out, the attacks committed), not only what came after
/// the second (review finding session-1, the reload's sibling).
#[test]
fn an_audience_seat_that_watches_again_sees_the_stage_as_it_stands() {
    let song = bundled("beatucada");
    let r = Room::under(
        &[("alice", Intent::Play), ("bob", Intent::Play)],
        None,
        &[],
        RoomPolicy::default().with_live().with_audience(),
    );
    let aud = audience_seat(&r, "dora", None);
    let tick_aud = || aud.borrow_mut().tick(wall(*r.host.borrow()));
    tick_aud();
    let orders = pick_and_ready(&r, &song, true, 0);
    let e = entry_at(&song, 0);
    for _ in 0..50 {
        r.step(0.02, true);
        tick_aud();
    }
    let jobs = aud.borrow_mut().take_load_jobs();
    for job in jobs {
        let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
        let picked = Picked {
            song: SongEntry {
                id: job.song.clone(),
                ..e.clone()
            },
            chart: e.charts[0].clone(),
        };
        aud.borrow_mut().finish_load(&job, Ok((picked, prepared.live)));
    }
    // Bob misses everything and goes out early.
    let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0]);
    let bob = orders[1].as_ref().unwrap().me;
    let start = |order: &StageOrder| {
        let settings = Settings::default();
        let mut config = SessionConfig::from_settings(&settings, true, None);
        config.opponents = Some(order.setup.clone());
        let host = r.host.clone();
        config.live = Some(crate::battle::live::LiveHandle {
            room: aud.clone(),
            wall_ms: Rc::new({
                let host = host.clone();
                move || wall(*host.borrow())
            }),
            host_s: Rc::new(move || *host.borrow()),
        });
        PlaySession::start(
            &song,
            order.chart.index,
            &settings,
            config,
            FakeAudio::new(&r.host, 0.02),
            110.0,
            FakeInputs::new(&r.host),
        )
        .unwrap()
    };
    let mut order = None;
    for _ in 0..200 {
        r.step(0.02, false);
        for p in plays.iter_mut() {
            let _ = p.tick(HostTime(*r.host.borrow()));
        }
        tick_aud();
        order = aud.borrow_mut().take_stage_order();
        if order.is_some() {
            break;
        }
    }
    let first = start(&order.expect("the audience's stage"));
    let run = |plays: &mut Vec<PlaySession<FakeAudio, FakeInputs>>, watched: Option<&mut PlaySession<FakeAudio, FakeInputs>>, seconds: f64| {
        let mut watched = watched;
        for _ in 0..(seconds * 60.0) as usize {
            r.step(1.0 / 60.0, false);
            let host = *r.host.borrow();
            for p in plays.iter_mut() {
                let _ = p.tick(HostTime(host));
            }
            match watched.as_deref_mut() {
                Some(w) => {
                    let _ = w.tick(HostTime(host));
                }
                None => tick_aud(),
            }
        }
    };
    let mut first = first;
    // Watched until Bob is out on its field and an attack is on one.
    // (Bob steps down the ladder first: out once on its lowest rung.)
    for _ in 0..30 {
        run(&mut plays, Some(&mut first), 5.0);
        if first.battle().unwrap().views().iter().any(|v| v.participant == bob && v.out) {
            break;
        }
    }
    let views = first.battle().unwrap().views();
    assert!(views.iter().any(|v| v.participant == bob && v.out), "{views:?}");
    let shocks_before: usize = first.battle().unwrap().feeds().map(|f| f.shocks().len()).sum();
    // Back to its page: the play ends, the seat goes on.
    drop(first);
    run(&mut plays, None, 5.0);
    let order = aud.borrow_mut().watch_now().expect("Watch hands the stage over");
    let mut again = start(&order);
    run(&mut plays, Some(&mut again), 3.0);
    let b = again.battle().unwrap();
    let views = b.views();
    let bob_view = views.iter().find(|v| v.participant == bob).expect("bob's field");
    assert!(bob_view.out, "bob, out before the second watch, shown out: {bob_view:?}");
    let shocks: usize = b.feeds().map(|f| f.shocks().len()).sum();
    assert!(shocks >= shocks_before, "{shocks} shocks on the fields, {shocks_before} before");
}

/// The seat a stage is watched through ends during it (the host closes
/// the audience: 4403): the view stops (the music fading, no more frames)
/// and says why, nothing ends it by itself before the song's end, and
/// Enter goes back (the play finished, as a watched stage's end).
#[test]
fn a_seat_closed_during_a_watched_stage_stops_its_view_and_says_why() {
    let song = bundled("beatucada");
    let r = Room::under(
        &[("alice", Intent::Play), ("bob", Intent::Play)],
        None,
        &[],
        RoomPolicy::default().with_live().with_audience(),
    );
    let aud = audience_seat(&r, "dora", None);
    let tick_aud = || aud.borrow_mut().tick(wall(*r.host.borrow()));
    tick_aud();
    let orders = pick_and_ready(&r, &song, false, 0);
    for _ in 0..50 {
        r.step(0.02, true);
        tick_aud();
    }
    let e = entry_at(&song, 0);
    let jobs = aud.borrow_mut().take_load_jobs();
    for job in jobs {
        let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
        let picked = Picked {
            song: SongEntry {
                id: job.song.clone(),
                ..e.clone()
            },
            chart: e.charts[0].clone(),
        };
        aud.borrow_mut().finish_load(&job, Ok((picked, prepared.live)));
    }
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
    let mut order = None;
    for _ in 0..200 {
        r.step(0.02, false);
        for p in plays.iter_mut() {
            let _ = p.tick(HostTime(*r.host.borrow()));
        }
        tick_aud();
        order = aud.borrow_mut().take_stage_order();
        if order.is_some() {
            break;
        }
    }
    let order = order.expect("the audience's stage");
    // Its page gone and the play not started yet: nothing ticks the seat
    // for 0.4 s (the play route's loading). The play still starts on the
    // room's time as of its start.
    for _ in 0..20 {
        r.step(0.02, false);
        for p in plays.iter_mut() {
            let _ = p.tick(HostTime(*r.host.borrow()));
        }
    }
    let delay = aud.borrow().music_delay_ms(order.stage) as f64 / 1_000.0;
    let zero = r.rooms[0].borrow().song_zero_at(order.stage).unwrap();
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.opponents = Some(order.setup.clone());
    let host = r.host.clone();
    config.live = Some(crate::battle::live::LiveHandle {
        room: aud.clone(),
        wall_ms: Rc::new({
            let host = host.clone();
            move || wall(*host.borrow())
        }),
        host_s: Rc::new(move || *host.borrow()),
    });
    plays.push(
        PlaySession::start(
            &song,
            order.chart.index,
            &settings,
            config,
            FakeAudio::new(&r.host, 0.02),
            110.0,
            FakeInputs::new(&r.host),
        )
        .unwrap(),
    );
    let mut closed_at = None;
    let mut ended_at = None;
    let mut combos_at_end = Vec::new();
    let mut frames_at_end = 0;
    let mut pressed = false;
    let mut behind = Vec::new();
    let ended = play_out(&r, &mut plays, 200.0, |t, plays| {
        let host = *r.host.borrow();
        let song_t = (wall(host) as f64 - zero.0 as f64) / 1_000.0;
        if song_t > 2.0 && closed_at.is_none() {
            behind.push(song_t - plays[2].player.judge_time(HostTime(host)));
        }
        if closed_at.is_none() && t > 15.0 {
            closed_at = Some(t);
            r.rooms[0].borrow_mut().set_audience_open(false);
        }
        let a = &plays[2];
        let w = a.watch(host).expect("watched");
        assert_eq!(w.why, Watching::Spectator);
        let end = a.battle().unwrap().seat_end().cloned();
        if let Some(e) = end {
            assert_eq!(e, ddi_ui::state::room::SeatEnd::AudienceClosed);
            if ended_at.is_none() {
                ended_at = Some(t);
                combos_at_end = a.battle().unwrap().views().iter().map(|v| v.combo).collect();
                frames_at_end = aud.borrow().frames();
            }
            assert!(w.ended, "the view says so");
            assert!(!w.over, "nothing ends it by itself");
            // A while later, Enter goes back.
            if !pressed && t > ended_at.unwrap() + 5.0 {
                pressed = true;
                plays[2].inputs.key(host + 0.01, "Enter", true);
                plays[2].inputs.key(host + 0.05, "Enter", false);
            }
        } else {
            assert!(!w.ended);
        }
    });
    let closed_at = closed_at.expect("closed");
    let ended_at = ended_at.expect("the seat ended during the stage");
    eprintln!("seat: closed at {closed_at:.2} s, its view ended at {ended_at:.2} s");
    let (lo, hi) = behind
        .iter()
        .fold((f64::MAX, f64::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
    assert!(
        lo >= delay - 0.01 && hi <= delay + 0.3,
        "the music {lo:.3}..{hi:.3} s behind for {delay} s, started on a seat not ticked for 0.4 s"
    );
    assert!(ended_at - closed_at < 2.0, "said at once: {closed_at} → {ended_at}");
    assert_eq!(aud.borrow().frames(), frames_at_end, "no frame after it");
    assert_eq!(combos_at_end.len(), 2);
    let (event, outcome) = ended[2].as_ref().expect("the audience's play ended");
    assert!(outcome.watched);
    assert!(
        matches!(event, SessionEvent::Finished { .. }),
        "back, as a watched stage ends"
    );
    assert!(pressed, "Enter ended it");
}

/// A member's scripted stream of chart `chart`'s taps, every one hit,
/// to `end_ms` (song ms), or out at `out_ms` (a miss, its life gone):
/// what it sends, and how it stands at its end (combo, out).
struct Scripted {
    moments: Vec<ddi_room::live::Moment>,
    end: StreamEnd,
    end_ms: i64,
    sent: usize,
    ended: bool,
}

impl Scripted {
    fn new(song: &Song, chart: usize, end_ms: i64, out_ms: Option<i64>) -> Scripted {
        use ddi_room::live::{Moment, MomentKind};
        let c = &song.charts[chart];
        let timing = c.timing(song);
        let stop = out_ms.unwrap_or(end_ms);
        let mut combo = 0;
        let mut moments: Vec<Moment> = c
            .notes
            .iter()
            .filter(|n| matches!(n.kind, ddi_chart::NoteKind::Tap))
            .map(|n| (n, (timing.seconds_at(n.tick) * 1_000.0).round() as i64))
            .take_while(|(_, at)| *at < stop)
            .map(|(n, at)| {
                combo += 1;
                Moment {
                    at_ms: at as i32,
                    tick: n.tick.0,
                    lane: n.lane,
                    kind: MomentKind::Tap {
                        tier: 1,
                        offset_ms: 0,
                        w0: true,
                    },
                    life_ppm: 1_000_000,
                    combo,
                    score: i64::from(combo) * 10_100,
                }
            })
            .collect();
        if let Some(out) = out_ms {
            let last = moments.last().copied();
            moments.push(Moment {
                at_ms: out as i32,
                tick: last.map_or(0, |m| m.tick + 1),
                lane: 0,
                kind: MomentKind::Tap {
                    tier: 5,
                    offset_ms: 0,
                    w0: false,
                },
                life_ppm: 0,
                combo: 0,
                score: last.map_or(0, |m| m.score),
            });
        }
        Scripted {
            moments,
            end: match out_ms {
                Some(out) => StreamEnd::Out { at_us: out * 1_000 },
                None => StreamEnd::Finished,
            },
            end_ms: stop,
            sent: 0,
            ended: false,
        }
    }

    /// Streamed to song ms `now` on `room`'s stream of `stage`.
    fn stream(&mut self, room: &SharedRoom, stage: ddi_room::StageId, now: i64) {
        if self.ended {
            return;
        }
        let mut r = room.borrow_mut();
        let Some(out) = r.live_stream(stage) else {
            return;
        };
        while let Some(m) = self.moments.get(self.sent).filter(|m| i64::from(m.at_ms) <= now) {
            out.moment(*m);
            self.sent += 1;
        }
        out.judged_to(now.clamp(0, self.end_ms) * 1_000);
        if now >= self.end_ms {
            out.end(self.end);
            self.ended = true;
        }
    }

    fn combo(&self) -> u32 {
        self.moments.last().map_or(0, |m| m.combo)
    }

    fn out(&self) -> bool {
        matches!(self.end, StreamEnd::Out { .. })
    }
}

/// A stage of 73 competitors (the cap) watched with the room's audience
/// through the session: every member's stream scripted (hits, some going
/// out), the seat's fields at the end equal to what each member sent
/// (combo and out) at the audience's coarser rate (four frames a second),
/// the music and the fields within the audience's two-second ceiling
/// throughout, the grid paged twelve at a time (seven pages, round) and a
/// competitor followed, and the field's numbers as the ladder counts
/// them: 73 in the stage, those not out still in.
#[test]
fn the_audience_watches_seventy_three_players_through_the_session() {
    const N: usize = 73;
    let song = bundled("beatucada");
    // The first the room's owner (the fake's own).
    let names: Vec<&'static str> = (0..N)
        .map(|i| match i {
            0 => "alice",
            _ => &*Box::leak(format!("p{i:02}").into_boxed_str()),
        })
        .collect();
    let people: Vec<(&'static str, Intent)> = names.iter().map(|n| (*n, Intent::Play)).collect();
    let r = Room::under(
        &people,
        Some(Latency {
            down_ms: 20,
            down_jitter_ms: 60,
            up_ms: 20,
            up_jitter_ms: 60,
            seed: 5,
        }),
        &[],
        RoomPolicy::default().with_live().with_audience(),
    );
    let aud = audience_seat(
        &r,
        "dora",
        Some(Latency {
            down_ms: 60,
            down_jitter_ms: 60,
            up_ms: 60,
            up_jitter_ms: 60,
            seed: 13,
        }),
    );
    let tick_aud = || aud.borrow_mut().tick(wall(*r.host.borrow()));
    tick_aud();
    let orders = pick_and_ready(&r, &song, false, 0);
    assert_eq!(orders.iter().flatten().count(), N, "everyone plays");
    for _ in 0..50 {
        r.step(0.02, true);
        tick_aud();
    }
    let e = entry_at(&song, 0);
    let jobs = aud.borrow_mut().take_load_jobs();
    for job in jobs {
        let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
        let picked = Picked {
            song: SongEntry {
                id: job.song.clone(),
                ..e.clone()
            },
            chart: e.charts[0].clone(),
        };
        aud.borrow_mut().finish_load(&job, Ok((picked, prepared.live)));
    }
    let stage = orders[0].as_ref().unwrap().stage;
    for _ in 0..400 {
        if r.rooms[0].borrow().stage_started(stage) {
            break;
        }
        r.step(0.02, true);
        tick_aud();
    }
    let zero = r.rooms[0].borrow().song_zero_at(stage).unwrap();
    // Every member's stream: all hit to 30 s, every sixth out at 8 to
    // 15 s.
    let mut scripts: Vec<Scripted> = (0..N)
        .map(|i| {
            let out = (i % 6 == 5).then(|| 8_000 + i as i64 * 100);
            Scripted::new(&song, 0, 30_000, out)
        })
        .collect();
    let stream = |scripts: &mut [Scripted]| {
        for (s, room) in scripts.iter_mut().zip(&r.rooms) {
            let now = room
                .borrow()
                .room_now()
                .map_or(0, |n| n.0 as i64 - zero.0 as i64);
            s.stream(room, stage, now);
        }
    };
    let mut order = None;
    for _ in 0..200 {
        r.step(0.02, true);
        stream(&mut scripts);
        tick_aud();
        order = aud.borrow_mut().take_stage_order();
        if order.is_some() {
            break;
        }
    }
    let order = order.expect("the audience's stage");
    assert_eq!(order.live.as_ref().unwrap().people.len(), N);
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.opponents = Some(order.setup.clone());
    let host = r.host.clone();
    config.live = Some(crate::battle::live::LiveHandle {
        room: aud.clone(),
        wall_ms: Rc::new({
            let host = host.clone();
            move || wall(*host.borrow())
        }),
        host_s: Rc::new(move || *host.borrow()),
    });
    let mut play = PlaySession::start(
        &song,
        order.chart.index,
        &settings,
        config,
        FakeAudio::new(&r.host, 0.02),
        110.0,
        FakeInputs::new(&r.host),
    )
    .unwrap();
    let music = aud.borrow().music_delay_ms(stage) as f64;
    let ceiling = ddi_room::audience::AUDIENCE_V0.presentation_delay_ms as f64;
    let start = *r.host.borrow();
    let mut pages = Vec::new();
    let mut focus = Vec::new();
    let mut worst: f64 = 0.0;
    let frames_before = aud.borrow().frames();
    let mut ended = None;
    let mut still_in_seen = N;
    while ended.is_none() && *r.host.borrow() - start < 90.0 {
        r.step(1.0 / 60.0, true);
        stream(&mut scripts);
        let host = *r.host.borrow();
        let t = host - start;
        // Page Down six times (seven pages: round to the first), then Tab.
        let k = (t * 60.0).round() as i64;
        if (5 * 60..5 * 60 + 7 * 30).contains(&k) && k % 30 == 0 {
            play.inputs.key(host + 0.001, "PageDown", true);
            play.inputs.key(host + 0.002, "PageDown", false);
        }
        if k == 10 * 60 {
            play.inputs.key(host + 0.001, "Tab", true);
            play.inputs.key(host + 0.002, "Tab", false);
        }
        let (_, event) = play.tick(HostTime(host));
        if let Some(w) = play.watch(host) {
            if pages.last() != Some(&w.page) {
                pages.push(w.page);
            }
            if focus.last() != Some(&w.focus) {
                focus.push(w.focus);
            }
        }
        if let Some(l) = play.battle().and_then(|b| b.live_state()) {
            worst = worst.max(l.delay_ms);
        }
        let views = play.battle().unwrap().views();
        assert_eq!(views.len(), N, "every competitor's field");
        let still_in = views.iter().filter(|v| !v.out).count();
        assert!(still_in <= still_in_seen, "nobody comes back in");
        still_in_seen = still_in;
        if event.is_some() {
            ended = event;
        }
    }
    assert!(ended.is_some(), "the watching ended once everyone had");
    eprintln!(
        "73 watched: music {music} ms behind, the fields at most {worst:.0} ms more; {} audience frames",
        aud.borrow().frames() - frames_before
    );
    assert!(music + worst <= ceiling, "{music} + {worst} within {ceiling}");
    // Four audience frames a second (the room's ten coalesced).
    let frames = f64::from(aud.borrow().frames() - frames_before);
    let seconds = *r.host.borrow() - start;
    assert!(
        (frames / seconds - 4.0).abs() < 0.5,
        "{frames} frames in {seconds:.1} s"
    );
    // The grid's seven pages of twelve, round, then a competitor followed.
    assert_eq!(pages, [0, 1, 2, 3, 4, 5, 6, 0], "{pages:?}");
    assert_eq!(focus, [None, Some(0)], "{focus:?}");
    // Every field as its member sent it.
    let b = play.battle().unwrap();
    let views = b.views();
    for (v, s) in views.iter().zip(&scripts) {
        assert_eq!((v.combo, v.out), (s.combo(), s.out()), "{}", v.name);
    }
    // Those out as their scripts went: of the 73, those not out still in.
    let outs = scripts.iter().filter(|s| s.out()).count();
    assert_eq!(outs, 12);
    assert_eq!(views.iter().filter(|v| !v.out).count(), N - outs);
}

/// A live room whose charts adapt (a match's "Charts: Adaptive"): the
/// picker's plan names the ladder and every device's agrees; Bob, missing
/// everything, steps down the song's ladder, his stream says each step,
/// Alice's view of his field follows the chart he is on; the room ranks
/// Alice, still in, first.
#[test]
fn a_live_stage_steps_down_and_the_others_fields_follow() {
    let song = bundled("beatucada");
    const HARD: usize = 5;
    let r = Room::new(&[("alice", Intent::Play), ("bob", Intent::Play)], None);
    r.run(1.0);
    assert!(r.rooms[0].borrow().adaptive_offered(), "offered live");
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::Adaptive;
    rules.easiest = ddi_room::AtEasiest::Out;
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(1.0);
    let orders = pick_and_ready(&r, &song, true, HARD);
    let o = orders[0].as_ref().unwrap();
    assert!(o.rules.adaptive());
    // The plan names the ladder; both devices made the same.
    let plan = r.rooms[0].borrow().live_prep(o.stage).unwrap().plan.clone().unwrap();
    let ladder = ddi_engine::ladder::Ladder::of(&song, HARD).rungs();
    assert_eq!(
        plan.ladder,
        ladder
            .iter()
            .map(|&c| song.chart_digest(c).to_string())
            .collect::<Vec<_>>()
    );
    let bobs = r.rooms[1].borrow().live_prep(o.stage).unwrap().plan.clone().unwrap();
    assert_eq!(bobs.digest, plan.digest);
    let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0]);
    let mut followed = false;
    let mut ended = play_out(&r, &mut plays, 200.0, |_, plays| {
        let bob_steps = plays[1].player.steps().len();
        let seen = plays[0]
            .battle()
            .unwrap()
            .feeds()
            .next()
            .map_or(0, |f| f.steps().count());
        followed |= bob_steps > 0 && seen > 0;
    });
    let (_, alice) = ended[0].take().expect("Alice's play ended");
    let (_, bob) = ended[1].take().expect("Bob's play ended");
    assert!(plays[1].player.steps().len() >= 2, "{:?}", plays[1].player.steps());
    assert!(followed, "Alice's view of Bob's field stepped down with him");
    let seen: Vec<(f64, f64, u8)> = plays[0].battle().unwrap().feeds().next().unwrap().steps().collect();
    assert_eq!(seen.len(), plays[1].player.steps().len());
    for (s, st) in seen.iter().zip(plays[1].player.steps()) {
        assert_eq!(s.2, st.rung);
        assert!((s.1 - st.boundary).abs() < 1e-6, "the boundary {s:?} {st:?}");
    }
    // Alice first; the room's stream counted Bob's steps.
    assert_eq!(alice.ranking[0][0].participant, r.rooms[0].borrow().me());
    let server = r.server.borrow();
    let stage = server.live().unwrap().stage_or_last().unwrap();
    assert!(stage.steps(r.rooms[1].borrow().me()) >= 2);
    // The room's snapshot says Bob's last step (round D1): the rung he
    // is on, the one he stepped from, its moment and its boundary.
    let bob_id = r.rooms[1].borrow().me();
    let snap = stage.snapshot(1, ddi_room::Millis(0));
    let said = snap.competitors.iter().find(|c| c.participant == bob_id).unwrap().step.unwrap();
    let steps = plays[1].player.steps();
    let (last, before) = (steps[steps.len() - 1], steps[steps.len() - 2]);
    assert_eq!((said.rung, said.from), (last.rung, before.rung));
    assert_eq!(said.tick, last.tick.0);
    assert!((f64::from(said.at_ms) / 1e3 - last.at).abs() < 0.01, "{said:?} {last:?}");
    drop(server);
    match bob.mine {
        ddi_room::Run::Live { steps, .. } => assert!(steps >= 2),
        ddi_room::Run::Out { .. } => {
            assert_eq!(plays[1].player.steps().len(), ddi_engine::ladder::below(&song, HARD).len())
        }
        ref other => panic!("{other:?}"),
    }
}

/// A live room whose charts adapt, from Medium: Alice, playing every
/// note, steps up the ladder above it (Hard, then Challenge), her stream
/// says each step and Bob's view of her field follows her up; nothing on
/// the wire is new for a rung above (a rung's number names it); the room
/// ranks by the score as earned and its stream's last rung is hers.
#[test]
fn a_live_stage_steps_up_and_the_others_fields_follow() {
    let song = bundled("beatucada");
    let medium = song
        .charts
        .iter()
        .position(|c| c.layout == "dance-single" && c.difficulty == ddi_chart::Difficulty::Medium)
        .unwrap();
    let r = Room::new(&[("alice", Intent::Play), ("bob", Intent::Play)], None);
    r.run(1.0);
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::Adaptive;
    rules.easiest = ddi_room::AtEasiest::Out;
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(1.0);
    let orders = pick_and_ready(&r, &song, true, medium);
    let o = orders[0].as_ref().unwrap();
    let plan = r.rooms[0].borrow().live_prep(o.stage).unwrap().plan.clone().unwrap();
    let ladder = ddi_engine::ladder::Ladder::of(&song, medium);
    assert!(!ladder.above.is_empty());
    assert_eq!(
        plan.ladder,
        ladder.rungs().iter().map(|&c| song.chart_digest(c).to_string()).collect::<Vec<_>>()
    );
    let bobs = r.rooms[1].borrow().live_prep(o.stage).unwrap().plan.clone().unwrap();
    assert_eq!(bobs.digest, plan.digest);
    let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0]);
    let mut ended = play_out(&r, &mut plays, 200.0, |_, _| {});
    let (_, alice) = ended[0].take().expect("Alice's play ended");
    let _ = ended[1].take().expect("Bob's play ended");
    let steps = plays[0].player.steps().to_vec();
    assert!(steps.iter().filter(|s| s.up).count() >= 2, "{steps:?}");
    // Bob's view of Alice's field: each step at its boundary, up.
    let seen: Vec<(f64, f64, u8)> = plays[1].battle().unwrap().feeds().next().unwrap().steps().collect();
    assert_eq!(seen.len(), steps.len());
    for (s, st) in seen.iter().zip(&steps) {
        assert_eq!(s.2, st.rung);
        assert!((s.1 - st.boundary).abs() < 1e-6, "the boundary {s:?} {st:?}");
    }
    let field = plays[1].battle().unwrap().feeds().next().unwrap();
    let last = steps.last().unwrap();
    assert_eq!(field.rung_at(last.boundary + 1.0 + field.delay()), last.rung);
    assert_eq!(ladder.level(last.rung), steps.iter().filter(|s| s.up).count() as i8);
    // Alice first; the room's stream says her last rung; her run's score
    // her play's own sum.
    assert_eq!(alice.ranking[0][0].participant, r.rooms[0].borrow().me());
    let server = r.server.borrow();
    let stage = server.live().unwrap().stage_or_last().unwrap();
    assert_eq!(stage.steps(r.rooms[0].borrow().me()), last.rung);
    drop(server);
    match alice.mine {
        ddi_room::Run::Live { score, .. } => {
            assert_eq!(Some(score), plays[0].player.ruleset().score.view().ddi.map(|d| d.score))
        }
        ref other => panic!("{other:?}"),
    }
}

/// Round Y3: under Adaptive charts a remote competitor's percent is
/// worked out against what they were shown, the most and the full combo's
/// part taken again at each of their steps as their own play takes them
/// (`ddi::DdiScore::restep`), never against the stage's chart. Bob misses
/// everything (his life runs out: a step down), then plays every note
/// (steps up); at each frame of his that Alice's view of his field has,
/// its percent is the one his own HUD showed then, exactly (before, it
/// was read against Hard's notes all along, and the moments of one of
/// his frames could show it before the frame's every W0 was counted).
#[test]
fn a_remote_percent_follows_the_competitors_steps_exactly() {
    let song = bundled("beatucada");
    const HARD: usize = 5;
    let r = Room::new(&[("alice", Intent::Play), ("bob", Intent::Play)], None);
    r.run(1.0);
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::Adaptive;
    rules.easiest = ddi_room::AtEasiest::Out;
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(1.0);
    let orders = pick_and_ready(&r, &song, true, HARD);
    let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0]);
    // Bob's own view after each frame: his sum, combo and percent.
    let mut own: Vec<(i64, u32, i64)> = Vec::new();
    let mut cured = false;
    let _ = play_out(&r, &mut plays, 200.0, |_, plays| {
        let bob = &mut plays[1];
        if !cured && !bob.player.steps().is_empty() {
            // From his first step down on he plays every note.
            cured = true;
            let notes = bob.player.judge().notes().to_vec();
            let from = bob.player.steps()[0].boundary - bob.player.ruleset().judge.max_early();
            let a = bob.auto.as_mut().unwrap();
            a.bias = 0.0;
            let fresh: Vec<_> = ddi_engine::autoplay::script(&notes, 0.0)
                .into_iter()
                .filter(|p| p.press >= from)
                .collect();
            a.events.truncate(a.next);
            a.events.extend(fresh);
        }
        let d = bob.player.ruleset().score.view().ddi.unwrap();
        own.push((d.score, bob.player.combo(), d.percent));
    });
    let steps = plays[1].player.steps().to_vec();
    assert!(steps.iter().any(|s| !s.up) && steps.iter().any(|s| s.up), "{steps:?}");
    // Alice's view of Bob's field: each moment of one of his frames (they
    // carry his frame's sum and combo) says his percent as the frame left
    // it, whatever order his song clock's shift puts them in.
    let feed = plays[0].battle().unwrap().feeds().next().unwrap();
    let moments = feed.moments();
    let mut checked = [0usize; 3];
    let mut first_step = None;
    for m in moments {
        let d = m.score.ddi.unwrap();
        if matches!(m.kind, crate::battle::feed::MomentKind::Step(_)) && first_step.is_none() {
            first_step = Some(m.at);
        }
        if matches!(m.kind, crate::battle::feed::MomentKind::Mark | crate::battle::feed::MomentKind::Left) {
            continue;
        }
        let theirs: Vec<i64> = own
            .iter()
            .filter(|(sum, combo, _)| *sum == d.score && *combo == m.combo)
            .map(|o| o.2)
            .collect();
        assert!(!theirs.is_empty(), "no frame of Bob's with sum {} combo {}", d.score, m.combo);
        assert!(theirs.contains(&d.percent), "at {:.2}: seen {:?} his own {theirs:?}", m.at, d);
        let phase = match first_step {
            None => 0,
            Some(_) if m.at < steps.iter().find(|s| s.up).unwrap().at => 1,
            Some(_) => 2,
        };
        checked[phase] += 1;
    }
    assert!(checked.iter().all(|&n| n >= 3), "frames checked before, after the step down and after the step up: {checked:?}");
    // His last percent, as his own play ended it.
    let last = moments.iter().rev().find(|m| !matches!(m.kind, crate::battle::feed::MomentKind::Mark)).unwrap();
    let mine = plays[1].player.ruleset().score.view().ddi.unwrap();
    assert_eq!(last.score.ddi.unwrap().percent, mine.percent);
}

/// [`a_remote_percent_follows_the_competitors_steps_exactly`] for a seat
/// of the audience that comes part-way, after Bob's step down: the
/// snapshot's word on his step puts his field on his rung, and the totals
/// his percent is worked out against are his own from then on, exactly
/// (the most and the full combo's part). His percent itself only nearly:
/// a snapshot tells his sum alone, not the W0s and the combo part of what
/// came before the seat (that would need the stream to say more).
#[test]
fn a_seat_part_way_works_a_percent_out_against_the_competitors_rung() {
    let song = bundled("beatucada");
    const HARD: usize = 5;
    let r = Room::under(
        &[("alice", Intent::Play), ("bob", Intent::Play)],
        None,
        &[],
        RoomPolicy::default().with_live().with_audience(),
    );
    for _ in 0..10 {
        r.run(0.5);
        if r.rooms.iter().all(|x| x.borrow().room_now().is_some()) {
            break;
        }
    }
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::Adaptive;
    rules.easiest = ddi_room::AtEasiest::Out;
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(1.0);
    let orders = pick_and_ready(&r, &song, true, HARD);
    let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0]);
    let bob = orders[1].as_ref().unwrap().me;
    let mut own: Vec<(i64, u32, i64, i64, i64)> = Vec::new();
    let mut cured = false;
    let mut each = |plays: &mut [PlaySession<FakeAudio, FakeInputs>]| {
        let b = &mut plays[1];
        if !cured && !b.player.steps().is_empty() {
            cured = true;
            let notes = b.player.judge().notes().to_vec();
            let from = b.player.steps()[0].boundary - b.player.ruleset().judge.max_early();
            let a = b.auto.as_mut().unwrap();
            a.bias = 0.0;
            let fresh: Vec<_> = ddi_engine::autoplay::script(&notes, 0.0)
                .into_iter()
                .filter(|p| p.press >= from)
                .collect();
            a.events.truncate(a.next);
            a.events.extend(fresh);
        }
        let d = b.player.ruleset().score.view().ddi.unwrap();
        own.push((d.score, b.player.combo(), d.percent, d.most, d.max));
    };
    let began = *r.host.borrow();
    while *r.host.borrow() - began < 16.0 {
        let _ = play_out(&r, &mut plays, 0.25, |_, plays| each(plays));
    }
    assert_eq!(plays[1].player.steps().len(), 1, "Bob stepped down, not yet up");
    let aud = audience_seat(&r, "dora", None);
    let tick_aud = || aud.borrow_mut().tick(wall(*r.host.borrow()));
    let e = entry_at(&song, HARD);
    let _ = play_out(&r, &mut plays, 4.0, |_, plays| {
        each(plays);
        tick_aud();
        let jobs = aud.borrow_mut().take_load_jobs();
        for job in jobs {
            let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
            let picked = Picked {
                song: SongEntry {
                    id: job.song.clone(),
                    ..e.clone()
                },
                chart: e.charts[0].clone(),
            };
            aud.borrow_mut().finish_load(&job, Ok((picked, prepared.live)));
        }
    });
    let order = aud.borrow_mut().watch_now().expect("Watch hands the stage over");
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.opponents = Some(order.setup.clone());
    let host = r.host.clone();
    config.live = Some(crate::battle::live::LiveHandle {
        room: aud.clone(),
        wall_ms: Rc::new({
            let host = host.clone();
            move || wall(*host.borrow())
        }),
        host_s: Rc::new(move || *host.borrow()),
    });
    let mut watched = PlaySession::start(
        &song,
        order.chart.index,
        &settings,
        config,
        FakeAudio::new(&r.host, 0.02),
        110.0,
        FakeInputs::new(&r.host),
    )
    .unwrap();
    let mut done = false;
    for _ in 0..(60 * 120) {
        r.step(1.0 / 60.0, false);
        let host = *r.host.borrow();
        let mut over = true;
        for p in plays.iter_mut() {
            over &= p.tick(HostTime(host)).1.is_some() || p.player.finished();
        }
        each(&mut plays);
        let _ = watched.tick(HostTime(host));
        if over {
            done = true;
            break;
        }
    }
    assert!(done || plays[1].player.steps().iter().any(|s| s.up), "on past a step up");
    let b = watched.battle().unwrap();
    let at = b.views().iter().position(|v| v.participant == bob).unwrap();
    let feed = b.feeds().nth(at).unwrap();
    let (mut checked, mut worst) = (0usize, 0i64);
    for m in feed.moments() {
        if matches!(m.kind, crate::battle::feed::MomentKind::Mark | crate::battle::feed::MomentKind::Left) {
            continue;
        }
        let d = m.score.ddi.unwrap();
        let theirs: Vec<&(i64, u32, i64, i64, i64)> =
            own.iter().filter(|o| o.0 == d.score && o.1 == m.combo).collect();
        let Some(o) = theirs.last() else { continue };
        assert_eq!((d.most, d.max), (o.3, o.4), "at {:.2}: the totals he was shown", m.at);
        worst = worst.max((d.percent - o.2).abs());
        checked += 1;
    }
    assert!(checked >= 20, "{checked} of his frames read by the seat");
    eprintln!("a seat part-way: {checked} frames, the percent within {worst} hundredths of his own");
    assert!(worst <= 5, "{worst}");
}

/// A running live match's rules changed from its next stage on
/// (2026-11-13) while its first stage loads, after that stage's battle
/// plan was worked out: the change lands on stage 2, never on the stage
/// both devices loaded; stage 1 is played under the match's rules on
/// both, stage 2 under the new ones on both, its plan naming them, so a
/// device that would play it under the match's own rules (one from
/// before the change) disagrees on the digest and sits it out.
#[test]
fn a_live_change_of_rules_lands_after_the_stage_loaded_and_both_devices_agree() {
    let song = bundled("beatucada");
    const HARD: usize = 5;
    let r = Room::new(&[("alice", Intent::Play), ("bob", Intent::Play)], None);
    r.run(1.0);
    let mut landed = None;
    let orders = pick_and_ready_staged(&r, &song, true, HARD, 2, |i, _| {
        if i != 0 || landed.is_some() {
            return;
        }
        // Alice, the room's operator, changes the timing to Hard while
        // the stage loads: the plan of stage 1 is being worked out.
        let room = &r.rooms[0];
        assert!(room.borrow().may_change_stage_rules());
        let (from, n) = room.borrow().rules_land_on().unwrap();
        let mut hard = room.borrow().rules_ahead().unwrap();
        hard.difficulty = ddi_room::MatchDifficulty::Hard;
        room.borrow_mut().change_stage_rules(from, &hard).unwrap();
        landed = Some((from, n));
    });
    let (from, n) = landed.expect("changed");
    assert_eq!(n, 2, "never the stage loaded");
    let o1 = orders[0].as_ref().unwrap();
    assert_ne!(o1.stage, from);
    for o in orders.iter().flatten() {
        assert_eq!(o.rules.difficulty, ddi_room::MatchDifficulty::Normal);
        assert!(!o.rules.changed);
    }
    let plan = |i: usize, stage| r.rooms[i].borrow().live_prep(stage).unwrap().plan.clone().unwrap();
    assert_eq!(plan(0, o1.stage).digest, plan(1, o1.stage).digest);
    assert_eq!(plan(0, o1.stage).stage_rules, None, "stage 1's plan as it was");
    // Both mirrors keep the change.
    r.run(1.0);
    for room in &r.rooms {
        let room = room.borrow();
        let m = room.state().current.as_ref().unwrap();
        assert_eq!(m.rules_for(from).difficulty, ddi_room::MatchDifficulty::Hard);
    }
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
    let ended = play_out(&r, &mut plays, 200.0, |_, _| {});
    assert!(ended.iter().all(Option::is_some), "stage 1 played out");
    drop(plays);
    // The runs reported, as the shells report them.
    for (i, e) in ended.into_iter().enumerate() {
        let (_, o) = e.unwrap();
        r.rooms[i]
            .borrow_mut()
            .report_played(o.stage, o.mine, o.ranking, o.confirmed_early, o.details)
            .unwrap();
    }
    for _ in 0..20 {
        r.run(0.5);
        if matches!(r.server.borrow().state().phase, ddi_room::Phase::Intermission { .. }) {
            break;
        }
    }
    assert!(
        matches!(r.server.borrow().state().phase, ddi_room::Phase::Intermission { .. }),
        "{:?}",
        r.server.borrow().state().phase
    );
    // Stage 2: Hard on both devices, the plan naming it, alike.
    let orders = pick_and_ready_staged(&r, &song, true, HARD, 2, |_, _| {});
    let o2 = orders[0].as_ref().unwrap();
    assert_eq!(o2.stage, from);
    for o in orders.iter().flatten() {
        assert_eq!(o.rules.difficulty, ddi_room::MatchDifficulty::Hard);
        assert!(o.rules.changed);
    }
    let (a, b) = (plan(0, o2.stage), plan(1, o2.stage));
    assert_eq!(a.digest, b.digest, "both devices made the same plan");
    assert_eq!(a.stage_rules, o2.rules.changed_tag());
    assert!(a.stage_rules.is_some());
    // The room's server reads the same rules from the room's state as it
    // stands (round SP: `ddi_battle_plan::PlanRules::for_stage`, what it
    // plans a stage under), the change included.
    let state = r.server.borrow().state().clone();
    let (server_rules, attacks) = ddi_battle_plan::PlanRules::for_stage(&state, o2.stage);
    assert!(attacks);
    assert_eq!(server_rules, o2.rules.plan_rules());
    assert!(server_rules.changed.is_some());
    // A device from before the change works the stage out under the
    // match's own rules: another digest, so it sits the stage out.
    let seed = a.seed;
    let older = ddi_ui::state::battle_plan::plan(
        &song,
        HARD,
        &ddi_ui::state::room::StageRules::of(&r.rooms[0].borrow().state().current.as_ref().unwrap().rules),
        seed,
    );
    assert_ne!(older.digest, a.digest);
    // The room took the plan the devices offered.
    let room_plan = r
        .server
        .borrow()
        .state()
        .stage(o2.stage)
        .and_then(|s| s.content.as_ref())
        .and_then(|c| c.battle.clone());
    assert_eq!(room_plan, Some(a.digest.clone()));
}

/// CPUs in an online room (`ddi_room::live::cpus`, `online-cpus-v0`): two
/// players and a watcher, three CPUs of the match's roster, attacks on.
/// Every device computes the CPUs; they are the same on all three to the
/// last tap (the room counts no mismatch), the room's attacks go to and
/// from them, a CPU goes out, the room ranks them with the people and
/// keeps their runs as the devices reported them.
#[test]
fn a_live_stage_with_cpus_plays_them_alike_on_every_device() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Watch),
        ],
        Some(Latency {
            down_ms: 30,
            down_jitter_ms: 60,
            up_ms: 30,
            up_jitter_ms: 60,
            seed: 13,
        }),
    );
    for _ in 0..10 {
        r.run(0.5);
        if r.rooms.iter().all(|x| x.borrow().room_now().is_some()) {
            break;
        }
    }
    assert!(r.rooms[0].borrow().cpus_offered());
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.seats = 5;
    rules.difficulty = ddi_room::MatchDifficulty::Hard;
    rules.cpu.mode = ddi_room::CpuMode::Roster;
    rules.cpu.roster = [(0u8, Some("reckless")), (5, None), (9, Some("evasive"))]
        .into_iter()
        .enumerate()
        .map(|(i, (level, p))| ddi_room::OpponentSpec {
            level,
            seed: 40 + i as u64,
            personality: p.map(str::to_string),
            name: Some(format!("Robo{i}")),
            targeting: None,
        })
        .collect();
    // Attacks of eight, so that a CPU goes out and its knockout is seen
    // to travel (of a new room's four, none does on this chart).
    rules.shocks = ddi_room::ShocksPerAttack::Eight;
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(1.0);
    let orders = pick_and_ready(&r, &song, true, 0);
    let o = orders[0].as_ref().unwrap();
    assert_eq!(o.cpus.len(), 3, "the roster seated");
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.01, 0.0]);
    for p in &plays {
        let b = p.battle().unwrap();
        assert_eq!(b.views().iter().filter(|v| v.level.is_some()).count(), 3);
    }
    let mut ended = play_out(&r, &mut plays, 220.0, |_, _| {});
    let outcomes: Vec<_> = ended
        .iter_mut()
        .map(|e| e.take().expect("ended").1)
        .collect();
    // The same CPUs on every device.
    let states: Vec<Vec<String>> = plays.iter().map(|p| p.battle().unwrap().cpu_states()).collect();
    assert_eq!(states[0], states[1], "alice's and bob's");
    assert_eq!(states[0], states[2], "alice's and the watcher's");
    let ids: Vec<_> = o.cpus.iter().map(|c| c.participant).collect();
    {
        let server = r.server.borrow();
        let live = server.live().unwrap().stage_or_last().unwrap();
        assert_eq!(live.cpu_mismatches(), 0, "{:?}", server.notes());
        let (messages, reports) = live.cpu_traffic();
        eprintln!("CPU news: {messages} messages, {reports} reports; {states:#?}");
        assert!(messages > 10 && reports > 30, "{messages} {reports}");
        let attacks = live.ledger().unwrap().attacks().to_vec();
        assert!(attacks.iter().any(|a| ids.contains(&a.sender)), "{attacks:?}");
        assert!(attacks.iter().any(|a| ids.contains(&a.recipient)), "{attacks:?}");
        for id in &ids {
            assert!(
                matches!(live.end(*id), Some(StreamEnd::Finished | StreamEnd::Out { .. })),
                "{id:?} {:?}",
                live.end(*id)
            );
        }
        assert!(
            ids.iter().any(|id| matches!(live.end(*id), Some(StreamEnd::Out { .. }))),
            "a CPU knocked out: {states:?}"
        );
    }
    // The people's runs reported as the shells report them.
    for (i, o) in outcomes.into_iter().enumerate().take(2) {
        r.rooms[i]
            .borrow_mut()
            .report_played(o.stage, o.mine, o.ranking, o.confirmed_early, o.details)
            .unwrap();
    }
    r.run(3.0);
    let s = r.server.borrow().state().clone();
    let m = s.current.as_ref().or(s.history.last().map(|h| &h.played)).unwrap();
    let play = m.stage(o.stage).unwrap().play.clone().unwrap();
    assert!(play.song_ended, "{:?}", s.phase);
    let result = play.result.unwrap();
    assert_eq!(result.placements.len(), 5);
    for id in &ids {
        assert!(play.reports.contains_key(id), "{id:?}'s run kept");
        assert!(play.details.contains_key(id), "{id:?}'s detail");
        // The attacks a person's device counted for it, as a bot's report
        // and the stage's own outcome have them.
        assert!(play.details[id].attacks.is_some(), "{id:?}'s attacks counted");
    }
}

/// A live stage's battle as every device reads it frame by frame
/// (`super::pinned::trace`: links, warnings, bars, views, the room's
/// decision as told), pinned by digests recorded before the battle's
/// parallel copies were merged: two people and a watcher, with CPUs and
/// without (the room deciding the stage early), a person late on every
/// note going out and watching on. Compared with `live_pinned.txt`
/// (`super::pinned`'s header: how to read a pin that moved, record it
/// again, `DDI_PIN_WRITE=1`, and dump the whole traces, `DDI_PIN_DUMP`).
#[test]
fn a_live_stage_shows_and_decides_as_pinned() {
    let song = bundled("beatucada");
    let mut made = String::new();
    // A room made before round P1b's quiet pings (`quiet_ping_ms` none:
    // a ping every 10 s between stages), as these pins were recorded: a
    // new room's clock is pinged in another rhythm, which moves when each
    // device hears the start by a few hundredths of a second. And one
    // made before round SP's plans by the server (`plans` none: the
    // members' offers alone, as these pins were recorded): the server's
    // answer, or its "no plan" first, moves the start by a tick.
    let mut policy = RoomPolicy::default().with_live();
    if let Some(live) = policy.live.as_mut() {
        live.quiet_ping_ms = None;
        live.plans = None;
    }
    for cpus in [true, false] {
        let r = Room::under(
            &[
                ("alice", Intent::Play),
                ("bob", Intent::Play),
                ("carol", Intent::Watch),
            ],
            Some(Latency {
                down_ms: 30,
                down_jitter_ms: 60,
                up_ms: 30,
                up_jitter_ms: 60,
                seed: 13,
            }),
            &[],
            policy.clone(),
        );
        for _ in 0..10 {
            r.run(0.5);
            if r.rooms.iter().all(|x| x.borrow().room_now().is_some()) {
                break;
            }
        }
        if cpus {
            let mut rules = r.rooms[0].borrow().rules().clone();
            rules.seats = 5;
            rules.difficulty = ddi_room::MatchDifficulty::Hard;
            rules.cpu.mode = ddi_room::CpuMode::Roster;
            rules.cpu.roster = [(0u8, Some("reckless")), (0, None), (1, None)]
                .into_iter()
                .enumerate()
                .map(|(i, (level, p))| ddi_room::OpponentSpec {
                    level,
                    seed: 70 + i as u64,
                    personality: p.map(str::to_string),
                    name: Some(format!("Robo{i}")),
                    targeting: None,
                })
                .collect();
            r.rooms[0].borrow_mut().save_rules(rules).unwrap();
            r.run(1.0);
        }
        let orders = pick_and_ready(&r, &song, true, if cpus { LONG } else { CHART });
        // Bob far late on every note: he misses all, goes out and
        // watches on.
        let mut plays = sessions(&r, &song, &orders, &[0.0, 5.0, 0.0]);
        let mut traces = vec![String::new(); plays.len()];
        let mut frame = 0u64;
        let mut ended = play_out(&r, &mut plays, 240.0, |t, plays| {
            frame += 1;
            if frame.is_multiple_of(6) {
                for (out, p) in traces.iter_mut().zip(plays.iter()) {
                    super::pinned::trace(out, t, p);
                }
            }
        });
        let mut read = Vec::new();
        for ((out, e), p) in traces.iter_mut().zip(ended.iter_mut()).zip(&plays) {
            let (_, outcome) = e.take().expect("ended");
            out.push_str(&format!(
                "outcome {}\ntold {:?}\n",
                super::pinned::outcome_traced(&outcome),
                p.battle_told()
            ));
            read.push(super::pinned::readable(Some(&outcome), p.battle_told()));
        }
        if let Ok(dir) = std::env::var("DDI_PIN_DUMP") {
            for (i, t) in traces.iter().enumerate() {
                std::fs::write(format!("{dir}/live {cpus} {i}.txt"), t)
                    .expect("DDI_PIN_DUMP: an existing folder");
            }
        }
        let who = ["alice (plays)", "bob (late on every note)", "carol (watches)"];
        for ((t, read), who) in traces.iter().zip(&read).zip(who) {
            let name = format!("live, {}, {who}", if cpus { "three CPUs" } else { "no CPUs" });
            made.push_str(&super::pinned::pin(&name, t, read));
        }
    }
    super::pinned::check_pins(&made, include_str!("live_pinned.txt"), "live_pinned.txt");
}

// (The digests were a constant here until round M: recorded before the
// merge; again at room model revision 9; with `battle-voice-v1`, where a
// player's steps under Adaptive charts are told at their boundaries; and
// in round D1, where each view says whether its competitor left the
// stage. `live_pinned.txt` holds them now, unchanged, with what a person
// reads of each: `super::pinned`'s header says how to read and record
// them.)

/// An online stage's prompt left once the room started it: the player's
/// forfeit reported as their own run, which the room keeps (it decides
/// the stage from everyone's reports). (Before its start the room's
/// client withdraws, as in practice.)
#[test]
fn an_online_stage_left_from_its_prompt_reports_the_player_s_forfeit() {
    let song = bundled("beatucada");
    let people = [("alice", Intent::Play), ("bob", Intent::Play)];
    let r = Room::new(&people, None);
    let orders = pick_and_ready(&r, &song, false, 0);
    let order = orders[1].clone().unwrap();
    for _ in 0..20 {
        if r.rooms[1].borrow().stage_started(order.stage) {
            break;
        }
        r.run(0.5);
    }
    assert!(r.rooms[1].borrow().stage_started(order.stage));
    assert_eq!(
        super::leave(&mut r.rooms[1].borrow_mut(), &order, Some(&song)),
        super::Left::Forfeited(true)
    );
    r.run(0.5);
    let server = r.server.borrow();
    let stage = server.state().stage(order.stage).unwrap();
    assert_eq!(
        stage.play.as_ref().unwrap().reports.get(&order.me),
        Some(&ddi_room::ReportedRun::of(ddi_room::Run::Forfeit))
    );
}

/// ui-state-5 (fix round G1): a live stage's prompt opens while its
/// readiness gathers, its order naming every candidate; one who never
/// readies sits it out, and the plays that start draw no field for them:
/// the others' fields are the lineup the room committed.
#[test]
fn a_live_stage_draws_the_lineup_not_the_candidates() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Play),
        ],
        None,
    );
    let orders = pick_and_ready_who(&r, &song, false, 0, 1, |_, _| {}, |i| i < 2);
    let stage = orders[0].as_ref().unwrap().stage;
    assert_eq!(
        orders[0].as_ref().unwrap().live.as_ref().unwrap().people.len(),
        2,
        "the order taken at the prompt names both candidates"
    );
    for _ in 0..200 {
        if r.rooms[0].borrow().stage_started(stage) {
            break;
        }
        r.run(0.5);
    }
    assert!(r.rooms[0].borrow().stage_started(stage));
    let carol = r.rooms[2].borrow().me();
    let lineup = r.server.borrow().state().stage(stage).unwrap().play.clone().unwrap().lineup;
    assert!(!lineup.contains(&carol), "carol sat it out");
    *r.play_devices.borrow_mut() = vec![0, 1];
    let plays: Vec<_> = (0..2)
        .map(|i| session_for(&r, &song, orders[i].as_ref().unwrap(), i, 0.0))
        .collect();
    for p in &plays {
        assert_eq!(p.battle().unwrap().views().len(), 1, "only the other one who plays");
    }
}

/// ui-state-9 (fix round G1): the picker's device offers the stage's
/// battle plan and its socket drops before the room read it: once it is
/// back the plan is offered again, the room takes it and both devices
/// report the song loaded.
#[test]
fn a_battle_plan_lost_with_its_socket_is_offered_again() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[("alice", Intent::Play), ("bob", Intent::Play)],
        Some(Latency {
            down_ms: 30,
            down_jitter_ms: 0,
            up_ms: 300,
            up_jitter_ms: 0,
            seed: 5,
        }),
    );
    for _ in 0..10 {
        r.run(0.5);
        if r.rooms.iter().all(|x| x.borrow().room_now().is_some()) {
            break;
        }
    }
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.set_attacks(true);
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.run(2.0);
    let e = entry_at(&song, 0);
    r.rooms[0].borrow_mut().pick(&e, &e.charts[0]).unwrap();
    r.run(2.0);
    let uploads = r.rooms[0].borrow_mut().take_upload_jobs();
    for j in uploads {
        r.server
            .borrow_mut()
            .authority(Command::SetContentStatus {
                stage: j.stage,
                status: ContentStatus::Available,
                share: Some("abc12345".into()),
            })
            .unwrap();
        r.rooms[0].borrow_mut().upload_finished(j.stage, Ok("abc12345".into()));
    }
    r.run(1.0);
    let stage = r.rooms[0].borrow().stages()[0].id;
    // The picker's load finishes: the plan offered, on its way up as the
    // socket drops.
    let alice = r.rooms[0].borrow().me();
    let jobs = r.rooms[0].borrow_mut().take_load_jobs();
    for job in jobs {
        let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
        r.rooms[0].borrow_mut().finish_load_live(&job, Ok(prepared.live));
    }
    r.step(0.02, true);
    r.server.borrow_mut().drop_socket(alice);
    r.step(0.02, true);
    let jobs = r.rooms[1].borrow_mut().take_load_jobs();
    for job in jobs {
        let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
        let picked = Picked {
            song: SongEntry {
                id: job.song.clone(),
                ..e.clone()
            },
            chart: e.charts[0].clone(),
        };
        r.rooms[1]
            .borrow_mut()
            .finish_shared_load_live(&job, Ok((picked, prepared.live)));
    }
    r.run(6.0);
    let server = r.server.borrow();
    let st = server.state().stage(stage).unwrap();
    assert!(
        st.content.as_ref().unwrap().battle.is_some(),
        "the room has the plan"
    );
    for room in &r.rooms {
        let me = room.borrow().me();
        assert_eq!(st.prep_ref(me).loading, ddi_room::Loading::Loaded, "{me:?}");
    }
}

/// The fields' delay beyond the music over the first `seconds` of a
/// watched play that the audience's seat starts `late` seconds after it
/// was handed the stage (its client ticked meanwhile, as its page and the
/// play host tick it while the song loads): the delay at each frame (ms).
fn watched_delays(late: f64, seconds: f64) -> Vec<f64> {
    let song = bundled("beatucada");
    let latency = |seed| Latency {
        down_ms: 60,
        down_jitter_ms: 40,
        up_ms: 60,
        up_jitter_ms: 40,
        seed,
    };
    let r = Room::under(
        &[("alice", Intent::Play), ("bob", Intent::Play)],
        Some(latency(3)),
        &[],
        RoomPolicy::default().with_live().with_audience(),
    );
    let aud = audience_seat(&r, "dora", Some(latency(11)));
    let tick_aud = || aud.borrow_mut().tick(wall(*r.host.borrow()));
    tick_aud();
    let orders = pick_and_ready(&r, &song, false, 0);
    for _ in 0..50 {
        r.step(0.02, true);
        tick_aud();
    }
    let e = entry_at(&song, 0);
    let jobs = aud.borrow_mut().take_load_jobs();
    for job in jobs {
        let prepared = prepare_stage(&job, &song, &mut |e| panic!("{e}")).unwrap();
        let picked = Picked {
            song: SongEntry {
                id: job.song.clone(),
                ..e.clone()
            },
            chart: e.charts[0].clone(),
        };
        aud.borrow_mut().finish_load(&job, Ok((picked, prepared.live)));
    }
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
    let frame = |plays: &mut [PlaySession<FakeAudio, FakeInputs>]| {
        r.step(1.0 / 60.0, false);
        for p in plays.iter_mut() {
            let _ = p.tick(HostTime(*r.host.borrow()));
        }
    };
    let mut order = None;
    for _ in 0..400 {
        frame(&mut plays);
        tick_aud();
        order = aud.borrow_mut().take_stage_order();
        if order.is_some() {
            break;
        }
    }
    let order = order.expect("the audience's stage");
    // The song loads, the seat's client ticked meanwhile.
    for _ in 0..(late * 60.0).round() as usize {
        frame(&mut plays);
        tick_aud();
    }
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.opponents = Some(order.setup.clone());
    let host = r.host.clone();
    config.live = Some(crate::battle::live::LiveHandle {
        room: aud.clone(),
        wall_ms: Rc::new({
            let host = host.clone();
            move || wall(*host.borrow())
        }),
        host_s: Rc::new(move || *host.borrow()),
    });
    let mut watched = PlaySession::start(
        &song,
        order.chart.index,
        &settings,
        config,
        FakeAudio::new(&r.host, 0.02),
        110.0,
        FakeInputs::new(&r.host),
    )
    .unwrap();
    let mut delays = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        frame(&mut plays);
        let _ = watched.tick(HostTime(*r.host.borrow()));
        let l = watched.battle().unwrap().live_state().unwrap();
        delays.push(l.delay_ms);
    }
    delays
}

/// Round M, item 1: a watched stage whose play starts part-way (the
/// audience's Watch pressed late, a reload, a slow load of the song) draws
/// its fields no further behind than one that starts with the song: the
/// view's delay is measured from frames read as they arrive, never from
/// those that waited in the seat's client while the play was not there to
/// read them. Before the fix a play that started more than the stale time
/// late sampled the last two seconds of its backlog as the network's lag
/// and went to its ceiling (1,200 ms beyond the music), coming down only
/// after the 8 s window, at 50 ms a second.
#[test]
fn a_watched_play_that_starts_late_draws_its_fields_no_further_behind() {
    let on_time = watched_delays(0.0, 12.0);
    let most = |d: &[f64]| d.iter().cloned().fold(0.0, f64::max);
    let base = most(&on_time);
    eprintln!("on time: at most {base:.0} ms, {:.0} ms at the end", on_time.last().unwrap());
    assert!(base < 600.0, "what a 60±40 ms link warrants: {base}");
    for late in [0.5, 1.5, 2.5, 4.0, 9.0] {
        let d = watched_delays(late, 12.0);
        eprintln!(
            "{late} s late: at most {:.0} ms, {:.0} ms at the end",
            most(&d),
            d.last().unwrap()
        );
        assert!(
            most(&d) <= base + 60.0,
            "{late} s late: the fields up to {:.0} ms beyond the music, {base:.0} on time",
            most(&d)
        );
    }
}

/// Round P1b (the maintainer's of 2026-11-16): one who missed the Ready
/// window (Carol, prepared and not ready when the start committed) readies
/// three seconds after the song's time zero: she enters the stage, her
/// play starts late (the notes before missed), and the plays already under
/// way draw a field of her from then on; she is ranked as any starter.
#[test]
fn a_late_entrant_starts_late_and_every_device_draws_her_field() {
    let song = bundled("beatucada");
    let r = Room::new(
        &[
            ("alice", Intent::Play),
            ("bob", Intent::Play),
            ("carol", Intent::Play),
        ],
        None,
    );
    let orders = pick_and_ready_who(&r, &song, false, 0, 1, |_, _| {}, |i| i < 2);
    let stage = orders[0].as_ref().unwrap().stage;
    for _ in 0..200 {
        if r.rooms[0].borrow().stage_started(stage) {
            break;
        }
        r.run(0.5);
    }
    let carol = r.rooms[2].borrow().me();
    let play = || r.server.borrow().state().stage(stage).unwrap().play.clone().unwrap();
    assert!(!play().lineup.contains(&carol), "counted out at the commit");
    *r.play_devices.borrow_mut() = vec![0, 1, 2];
    let mut plays: Vec<_> = (0..2)
        .map(|i| session_for(&r, &song, orders[i].as_ref().unwrap(), i, 0.0))
        .collect();
    for p in &plays {
        assert_eq!(p.battle().unwrap().views().len(), 1, "only the other one who plays");
    }
    let zero = r.rooms[0].borrow().song_zero_at(stage).unwrap();
    // Three seconds into the song Carol's Ready screen is still hers.
    while (wall(*r.host.borrow()) as f64 - zero.0 as f64) / 1_000.0 < 3.0 {
        r.step(1.0 / 60.0, false);
        let now = *r.host.borrow();
        for p in &mut plays {
            let _ = p.tick(HostTime(now));
        }
        r.rooms[2].borrow_mut().tick(wall(now));
    }
    assert!(r.rooms[2].borrow().may_enter_late(stage));
    assert!(!r.rooms[2].borrow().stage_started(stage), "her Ready screen stays");
    r.rooms[2].borrow_mut().set_ready(true).unwrap();
    for _ in 0..30 {
        r.step(1.0 / 60.0, false);
        let now = *r.host.borrow();
        for p in &mut plays {
            let _ = p.tick(HostTime(now));
        }
        r.rooms[2].borrow_mut().tick(wall(now));
    }
    assert!(play().lineup.contains(&carol), "entered");
    assert!(r.rooms[2].borrow().stage_started(stage), "her play starts");
    plays.push(session_for(&r, &song, orders[2].as_ref().unwrap(), 2, 0.0));
    let now = *r.host.borrow();
    let t = plays[2].player.judge_time(HostTime(now));
    assert!(t > 2.5, "she starts late: {t}");
    assert!(plays[2].battle().unwrap().me_in(&plays[2].player));
    assert_eq!(plays[2].battle().unwrap().views().len(), 2, "she sees both");
    let mut drawn = false;
    let ended = play_out(&r, &mut plays, 200.0, |_, plays| {
        drawn |= plays[..2]
            .iter()
            .all(|p| p.battle().unwrap().views().len() == 2);
    });
    assert!(drawn, "Alice's and Bob's plays drew her field");
    assert!(ended.iter().all(Option::is_some));
    // Her run reported as any starter's; the room decides with her in it.
    for (i, e) in ended.into_iter().enumerate() {
        let (_, o) = e.unwrap();
        r.rooms[i]
            .borrow_mut()
            .report_played(o.stage, o.mine, o.ranking, o.confirmed_early, o.details)
            .ok();
    }
    r.run(5.0);
    assert!(play().reports.contains_key(&carol), "her run reported");
    let result = play().result.expect("decided");
    assert!(result.placements.iter().any(|p| p.participant == carol), "ranked");
}

/// Round RM (the code review of 2026-11-30): a start of one's own that is
/// no rung of the stage's ladder (here Easy, given a timing of its own,
/// which a rung never has) plays the rung nearest it
/// (`battle::start_rung`), and every device draws that player's field on
/// the same rung: Bob's device too, which before drew her on the stage's
/// chart (its fields found a start only among the ladder's own charts).
#[test]
fn a_start_that_is_no_rung_plays_its_nearest_rung_on_every_device() {
    use ddi_chart::Difficulty;
    const HARD: usize = 5;
    let mut song = bundled("beatucada");
    let easy = song
        .charts
        .iter()
        .position(|c| c.layout == "dance-single" && c.difficulty == Difficulty::Easy && c.derivation.is_none())
        .unwrap();
    let mut own = song.timing.clone();
    own.offset_seconds += 0.010;
    song.charts[easy].timing = Some(own);
    let ladder = ddi_engine::ladder::Ladder::of(&song, HARD);
    assert_eq!(ladder.rung_of_chart(easy), None, "Easy is no rung");
    let r = Room::new(&[("alice", Intent::Play), ("bob", Intent::Play)], None);
    r.run(1.0);
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::Adaptive;
    rules.easiest = ddi_room::AtEasiest::Out;
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.rooms[0].borrow_mut().set_preferred(Difficulty::Easy);
    r.run(1.0);
    FULL_ENTRY.set(true);
    let orders = pick_and_ready(&r, &song, true, HARD);
    FULL_ENTRY.set(false);
    let stage = orders[0].as_ref().unwrap().stage;
    let alice = r.rooms[0].borrow().me();
    assert_eq!(
        r.server.borrow().state().start_of(stage, alice).map(|k| k.as_str().to_string()),
        Some(song.chart_digest(easy).to_string()),
        "her own start is Easy"
    );
    let plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
    let mine = plays[0].battle().unwrap().my_start();
    assert_ne!(mine, 0, "the rung nearest Easy, not the stage's chart");
    assert_ne!(plays[0].player.chart_now(), easy);
    assert_eq!(plays[0].player.chart_now(), ladder.chart(mine).unwrap(), "her play is on that rung");
    let b = plays[1].battle().unwrap();
    let i = b.views().iter().position(|v| v.participant == alice).unwrap();
    assert_eq!(b.feeds().nth(i).unwrap().start_rung(), mine, "Bob's device draws her on it too");
}

/// Round OC (room model revision 23): a live stage under Adaptive with
/// everyone on their own chart from the first note: Alice on the Easy she
/// usually plays, Bob on the stage's Hard, a five-star CPU on Challenge.
/// Each device draws the others' fields on their own charts from the
/// first frame (Bob sees Alice's Easy, Alice sees Bob's Hard, both see the
/// CPU's Challenge), the room's battle plan and attacks run as ever, the
/// room ranks the runs by the score as earned, and each run's detail says
/// where it started.
#[test]
fn a_live_stage_starts_everyone_on_their_own_chart() {
    use ddi_chart::Difficulty;
    const HARD: usize = 5;
    let song = bundled("beatucada");
    let ladder = ddi_engine::ladder::Ladder::of(&song, HARD);
    let rung = |d: Difficulty| {
        let c = song
            .charts
            .iter()
            .position(|c| c.layout == "dance-single" && c.difficulty == d && c.derivation.is_none())
            .unwrap();
        ladder.rung_of_chart(c).unwrap()
    };
    let r = Room::new(&[("alice", Intent::Play), ("bob", Intent::Play)], None);
    r.run(1.0);
    let mut rules = r.rooms[0].borrow().rules().clone();
    rules.charts = ddi_room::Charts::Adaptive;
    rules.easiest = ddi_room::AtEasiest::Out;
    rules.seats = 3;
    rules.cpu.mode = ddi_room::CpuMode::Roster;
    rules.cpu.roster = vec![ddi_room::OpponentSpec {
        level: 9,
        seed: 77,
        personality: None,
        name: Some("Ace".into()),
        targeting: None,
    }];
    r.rooms[0].borrow_mut().save_rules(rules).unwrap();
    r.rooms[0].borrow_mut().set_preferred(Difficulty::Easy);
    r.run(1.0);
    FULL_ENTRY.set(true);
    let orders = pick_and_ready(&r, &song, true, HARD);
    FULL_ENTRY.set(false);
    let stage = orders[0].as_ref().unwrap().stage;
    let (alice, bob) = (r.rooms[0].borrow().me(), r.rooms[1].borrow().me());
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
    {
        let server = r.server.borrow();
        let s = server.state();
        assert_eq!(s.start_of(stage, alice).map(|k| k.as_str().to_string()),
            Some(song.chart_digest(ladder.chart(rung(Difficulty::Easy)).unwrap()).to_string()));
        assert_eq!(s.start_of(stage, bob), None, "the stage's own Hard");
    }
    // Each one's own play on their own chart.
    assert_eq!(plays[0].battle().unwrap().my_start(), rung(Difficulty::Easy));
    assert_eq!(plays[1].battle().unwrap().my_start(), 0);
    // Every field drawn on its competitor's chart from the first frame.
    let starts = |p: &PlaySession<FakeAudio, FakeInputs>| -> Vec<(ddi_room::ParticipantId, u8)> {
        let b = p.battle().unwrap();
        b.views().iter().zip(b.feeds()).map(|(v, f)| (v.participant, f.start_rung())).collect()
    };
    let challenge = rung(Difficulty::Challenge);
    let a = starts(&plays[0]);
    let b = starts(&plays[1]);
    assert!(a.contains(&(bob, 0)), "{a:?}");
    assert!(b.contains(&(alice, rung(Difficulty::Easy))), "{b:?}");
    assert_eq!(a.iter().filter(|(_, r)| *r == challenge).count(), 1, "the CPU on Challenge: {a:?}");
    assert_eq!(b.iter().filter(|(_, r)| *r == challenge).count(), 1, "{b:?}");
    let mut ended = play_out(&r, &mut plays, 250.0, |_, _| {});
    let outcomes: Vec<crate::battle::StageOutcome> =
        ended.iter_mut().map(|e| e.take().expect("each play ended").1).collect();
    // Alice, perfect from Easy, climbed from there.
    let steps = plays[0].player.steps();
    assert!(!steps.is_empty() && steps[0].from == rung(Difficulty::Easy) && steps[0].up, "{steps:?}");
    // What Bob's device drew of Alice: her steps, on the stage's numbers.
    let bob_saw: Vec<u8> = {
        let b = plays[1].battle().unwrap();
        let i = b.views().iter().position(|v| v.participant == alice).unwrap();
        b.feeds().nth(i).unwrap().steps().map(|s| s.2).collect()
    };
    assert_eq!(bob_saw, steps.iter().map(|s| s.rung).collect::<Vec<_>>());
    for (i, o) in outcomes.into_iter().enumerate() {
        let mine = o.details.iter().find(|(p, _)| *p == r.rooms[i].borrow().me()).unwrap().1.clone();
        if i == 0 {
            assert_eq!(mine.start.as_deref(), Some("Easy"));
        } else {
            assert_eq!(mine.start, None);
        }
        r.rooms[i]
            .borrow_mut()
            .report_played(o.stage, o.mine, o.ranking, o.confirmed_early, o.details)
            .unwrap();
    }
    r.run(5.0);
    // The room ranks those still in by the score as earned.
    let server = r.server.borrow();
    let s = server.state();
    let m = s.current.as_ref().or(s.history.last().map(|h| &h.played)).unwrap();
    let play = m.stage(stage).unwrap().play.clone().unwrap();
    let placed: Vec<ddi_room::ParticipantId> =
        play.result.as_ref().unwrap().placements.iter().map(|p| p.participant).collect();
    let score = |p: &ddi_room::ParticipantId| match play.reports.get(p) {
        Some(ddi_room::ReportedRun::Live { score, .. }) => *score,
        _ => i64::MIN,
    };
    let scores: Vec<i64> = placed.iter().map(score).collect();
    assert!(scores.windows(2).all(|w| w[0] >= w[1]), "{placed:?} {scores:?}");
    assert_eq!(play.details[&alice].start.as_deref(), Some("Easy"));
}

/// The Battle goals of a live stage: the winner's play carries the room's
/// shocks as they went into it, and nothing is awarded until the room has
/// everyone's run and confirms the stage, though the room decided it
/// during the play or the player's own run is in.
#[test]
fn a_live_stages_goals_wait_for_the_rooms_result() {
    use super::goals::{awarded, new_player};
    use crate::battle::report_outcome;
    use ddi_ui::state::achievements::Origin;
    let song = bundled("beatucada");
    new_player();
    let r = Room::new(&[("alice", Intent::Play), ("bob", Intent::Play)], None);
    let orders = pick_and_ready(&r, &song, true, LONG);
    let mut plays = sessions(&r, &song, &orders, &[0.0, 0.0]);
    let mut ended = play_out(&r, &mut plays, 200.0, |_, _| {});
    let (_, mut alice) = ended[0].take().expect("Alice's play ended");
    let (_, bob) = ended[1].take().expect("Bob's play ended");
    let stage = alice.stage;
    let shocks = plays[0].player.results().battle_mines.expect("attacked");
    let own = alice.own.as_mut().expect("her play");
    assert!(own.attacks && own.shocks_avoided > 0);
    assert_eq!(
        (own.shocks_hit, own.shocks_avoided),
        (shocks.hit, shocks.avoided)
    );
    // The test's autoplayer stands in for her hands; Bob's stays one, so
    // that only her device asks for a goal in this one storage.
    assert_eq!(own.origin, Origin::Autoplay);
    own.origin = Origin::Played;
    let told = report_outcome(&mut r.rooms[0].borrow_mut(), alice);
    assert!(told.taken.is_ok());
    r.run(1.0);
    assert!(!r.rooms[0].borrow().stage_confirmed(stage));
    assert!(awarded().is_empty(), "Bob's run is not in yet");
    let told = report_outcome(&mut r.rooms[1].borrow_mut(), bob);
    assert!(told.taken.is_ok());
    r.run(1.0);
    assert!(r.rooms[0].borrow().stage_confirmed(stage));
    let got = awarded();
    for goal in ["BATTLE_FINISH", "BATTLE_SURVIVE", "BATTLE_DODGE"] {
        assert!(got.iter().any(|g| g == goal), "{goal}: {got:?}");
    }
}
