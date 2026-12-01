//! Live play's fixes from the code review of 2026-11-22 (round RFa): the
//! room's live side fed what a modified client could send, each case
//! reproduced first with small numbers (never the attack itself).

#![allow(dead_code)]

mod common;

use common::{Room, plan_under, song};
use ddi_room::attacks::ATTACKS;
use ddi_room::live::plan::{BattlePlan, seed_for};
use ddi_room::live::server::{LiveOut, LiveReply, LiveServer};
use ddi_room::live::stream::{Batch, Moment, MomentKind};
use ddi_room::live::{ClientLive, LIVE_V2, LiveRefusal, ServerLive, wire};
use ddi_room::*;

/// A stage played live: the room's state through the reducer, its live
/// side beside it, as the server holds them.
struct Live {
    r: Room,
    server: LiveServer,
    stage: StageId,
    host: ParticipantId,
    ana: ParticipantId,
    watcher: ParticipantId,
    cpus: Vec<ParticipantId>,
}

/// The stage's ladder: two rungs besides its chart.
const LADDER: [&str; 2] = ["digest-1-easy", "digest-1-hard"];

impl Live {
    /// A hosted live room of the host, ana and a watcher (with `cpus`
    /// CPUs of a roster), its first stage started: with attacks, a battle
    /// plan of two rungs offered by the host and taken.
    fn new(attacks: bool, cpus: usize) -> Live {
        Self::build(attacks, cpus, None)
    }

    /// [`Live::new`] under Charts: Adaptive, ana starting on `start` of
    /// the ladder where given.
    fn build(attacks: bool, cpus: usize, start: Option<&str>) -> Live {
        let mut policy = RoomPolicy::default().with_live().with_audience();
        policy.readiness.window_ms = 15_000;
        let mut rules = MatchRules::hosted();
        rules.stages = 2;
        rules.set_attacks(attacks);
        rules.seats = 2 + cpus as u16;
        if start.is_some() {
            rules.charts = Charts::Adaptive;
        }
        if cpus > 0 {
            rules.cpu.mode = CpuMode::Roster;
            rules.cpu.roster = (0..cpus)
                .map(|i| OpponentSpec {
                    level: 5,
                    seed: 1_000 + i as u64,
                    personality: None,
                    name: Some(format!("Cpu{i}")),
                    targeting: None,
                })
                .collect();
        }
        let mut r = Room::open("host", "Host", policy, rules, ContentSource::Shared);
        let host = r.host;
        let ana = r.join_as("ana", Intent::Play, false).unwrap();
        let watcher = r.join_as("wes", Intent::Watch, false).unwrap();
        r.by(host, Command::Pick { content: song(1), card: None }).unwrap();
        let stage = r.s.upcoming_stage().unwrap();
        r.sys(Command::SetContentStatus {
            stage,
            status: ContentStatus::Available,
            share: Some("sh".into()),
        })
        .unwrap();
        let mut server = LiveServer::new(LIVE_V2);
        // The authority has no plan of its own (room model revision 25):
        // the offers are the fallback, as these tests take them.
        if attacks {
            r.sys(Command::OpenPlanOffers { stage }).unwrap();
        }
        let digest = attacks.then(|| {
            let plan = Self::plan(&r, stage);
            let out = server.receive(
                &r.s,
                host,
                ClientLive::OfferPlan { stage, plan: Box::new(plan.clone()) },
                Millis(r.now),
            );
            assert!(out.reply.is_empty(), "{:?}", out.reply);
            for c in out.commands {
                r.sys(c).unwrap();
            }
            plan.digest
        });
        if let Some(start) = start {
            let readiness_rev = r.rev(stage);
            r.by(ana, Command::SetStart { stage, readiness_rev, chart: Some(ChartKey::new(start)) })
                .unwrap();
        }
        for p in [host, ana] {
            server.receive(
                &r.s,
                p,
                ClientLive::Prepared { stage, horizon_us: 2_000_000, plan: digest.clone() },
                Millis(r.now),
            );
            r.load_for(p, stage, Loading::Loaded).unwrap();
            r.ready_for(p, stage, true).unwrap();
        }
        let mut live = Live { r, server, stage, host, ana, watcher, cpus: Vec::new() };
        for _ in 0..2_000 {
            if matches!(live.r.s.phase, Phase::Stage { .. }) {
                break;
            }
            live.wait(50);
        }
        assert!(matches!(live.r.s.phase, Phase::Stage { .. }), "{:?}", live.r.s.phase);
        live.cpus = live
            .r
            .s
            .stage(stage)
            .unwrap()
            .play
            .as_ref()
            .unwrap()
            .lineup
            .iter()
            .copied()
            .filter(|p| live.r.s.member(*p).is_some_and(Member::is_cpu))
            .collect();
        live
    }

    /// The stage's plan as every device works it out: its seed the
    /// stage's, two rungs.
    fn plan(r: &Room, stage: StageId) -> BattlePlan {
        let seed = seed_for(&r.s.room, stage, &song(1).chart);
        plan_under(ATTACKS.id, 60, seed, |j| j % 2 == 1)
            .with_at_once(Some(3))
            .with_ladder(LADDER.iter().map(|d| d.to_string()).collect())
    }

    /// `ms` pass on the room's clock, its live side ticking.
    fn wait(&mut self, ms: u64) -> LiveOut {
        let to = self.r.now + ms;
        self.r.wait_to(to);
        let out = self.server.tick(&self.r.s, Millis(self.r.now));
        self.apply(&out);
        out
    }

    fn apply(&mut self, out: &LiveOut) {
        for c in &out.commands {
            let _ = self.r.sys(c.clone());
        }
    }

    fn song_ms(&self) -> i32 {
        let zero = self.r.s.stage(self.stage).unwrap().play.as_ref().unwrap().song_zero_at.unwrap();
        (self.r.now as i64 - zero.0 as i64) as i32
    }

    /// `from`'s batch, as its bytes come.
    fn send(&mut self, from: ParticipantId, b: &Batch) -> LiveOut {
        let out = self
            .server
            .receive_binary(&self.r.s, from, &wire::encode_batch(b), Millis(self.r.now));
        self.apply(&out);
        out
    }

    fn batch(&self, seq: u32, moments: Vec<Moment>) -> Batch {
        let through_us = moments.last().map_or(0, |m| i64::from(m.at_ms) * 1_000);
        Batch { stage: self.stage, seq, through_us, moments, reports: Vec::new(), end: None }
    }

    fn seq(&self, p: ParticipantId) -> u32 {
        self.server
            .stage()
            .unwrap()
            .snapshot(1, Millis(self.r.now))
            .competitors
            .iter()
            .find(|c| c.participant == p)
            .unwrap()
            .seq
    }
}

fn tap(at_ms: i32, combo: u32) -> Moment {
    Moment {
        at_ms,
        tick: i64::from(at_ms),
        lane: (at_ms % 4) as u8,
        kind: MomentKind::Tap { tier: 1, offset_ms: -5, w0: false },
        life_ppm: 900_000,
        combo,
        score: 100,
    }
}

fn refused(out: &LiveOut) -> Option<LiveRefusal> {
    out.reply.iter().find_map(|r| match r {
        LiveReply::Message(ServerLive::Refused { refusal }) => Some(refusal.clone()),
        _ => None,
    })
}

/// Finding 1: the room relayed a member's moments verbatim; it refuses a
/// batch whose moments no play says: a life past a full gauge, a step to
/// a rung past the plan's ladder, more steps than a whole play could
/// make (`LiveRules::steps_a_batch`). An honest batch, a step to the
/// ladder's last rung among them, is taken.
#[test]
fn a_batch_no_play_could_send_is_refused() {
    let mut l = Live::new(true, 0);
    let (ana, stage) = (l.ana, l.stage);
    let at = l.song_ms();
    let mut life = tap(at, 1);
    life.life_ppm = 1_000_001;
    assert_eq!(refused(&l.send(ana, &l.batch(1, vec![life]))), Some(LiveRefusal::BadBatch { stage }));
    assert_eq!(l.seq(ana), 0, "nothing of it taken");
    let step = |at_ms: i32, rung: u8| Moment { kind: MomentKind::Step { rung }, ..tap(at_ms, 1) };
    assert_eq!(
        refused(&l.send(ana, &l.batch(1, vec![step(at, 3)]))),
        Some(LiveRefusal::BadBatch { stage })
    );
    let many: Vec<Moment> = (0..100).map(|i| step(at + i, 1 + (i % 2) as u8)).collect();
    assert_eq!(refused(&l.send(ana, &l.batch(1, many))), Some(LiveRefusal::BadBatch { stage }));
    assert_eq!(l.seq(ana), 0);
    // An honest batch: a full gauge, a step to the last rung.
    let mut full = tap(at, 2);
    full.life_ppm = 1_000_000;
    let out = l.send(ana, &l.batch(1, vec![full, step(at + 1, 2)]));
    assert_eq!(refused(&out), None);
    assert_eq!(l.seq(ana), 1);
    assert_eq!(l.server.stage().unwrap().steps(ana), 2);
}

/// `n` taps from `at`, a millisecond apart.
fn taps(at: i32, n: usize) -> Vec<Moment> {
    (0..n).map(|i| tap(at + i as i32, i as u32)).collect()
}

/// Finding 2: the room took a member's batches as fast as they came and
/// sent them all in its next frame, kept 120 times; it takes at most
/// `LiveRules::max_tick_moments_each` moments of one member a tick
/// (four full batches: an honest reconnect's resend of every batch not
/// acknowledged is taken over a few ticks) and `max_tick_moments` of
/// everyone's; a batch past them is not taken yet, as one that came out
/// of order, and is taken when sent again. Proven with a room's total
/// of 3,000 moments a tick.
#[test]
fn a_tick_takes_a_bounded_number_of_moments() {
    let mut l = Live::new(true, 0);
    let rules = ddi_room::live::LiveRules { max_tick_moments: 3_000, ..LIVE_V2 };
    assert_eq!(LIVE_V2.max_tick_moments_each, 4 * LIVE_V2.max_batch_moments);
    l.server = LiveServer::new(rules);
    l.wait(100);
    let (ana, host) = (l.ana, l.host);
    let at = l.song_ms();
    let full = LIVE_V2.max_batch_moments;
    for seq in 1..=5 {
        let b = l.batch(seq, taps(at, full));
        assert_eq!(refused(&l.send(ana, &b)), None);
    }
    assert_eq!(l.seq(ana), 4, "four full batches a tick from one member");
    // Everyone's: the host's first two batches fit, the third does not.
    for seq in 1..=3 {
        let b = l.batch(seq, taps(at, 400));
        l.send(host, &b);
    }
    assert_eq!(l.seq(host), 2);
    let out = l.wait(100);
    let sent: usize = out.broadcast.iter().flat_map(|f| &f.frame.entries).map(|e| e.moments.len()).sum();
    assert_eq!(sent, 4 * full + 800);
    // Sent again, the rest is taken in the next tick.
    let b = l.batch(5, taps(at, full));
    l.send(ana, &b);
    let b = l.batch(3, taps(at, 400));
    l.send(host, &b);
    assert_eq!((l.seq(ana), l.seq(host)), (5, 3));
}

/// Finding 2: `Resume` was answered at any rate with a snapshot and up to
/// 120 kept frames; a member is answered at most
/// `LiveRules::resumes_each` times in `LiveRules::resume_window_ms`
/// (an honest device asks on each new socket and at most once in 2 s
/// after a gap), the rest passed over (its reader asks again).
#[test]
fn resumes_are_answered_at_a_bounded_rate() {
    let mut l = Live::new(true, 0);
    l.wait(100);
    let (ana, stage) = (l.ana, l.stage);
    let mut answered = 0;
    for _ in 0..10 {
        let out = l.server.receive(&l.r.s, ana, ClientLive::Resume { stage, after: None }, Millis(l.r.now));
        if !out.reply.is_empty() {
            answered += 1;
        }
    }
    assert_eq!(answered, LIVE_V2.resumes_each);
    // The host is answered still.
    let out = l.server.receive(&l.r.s, l.host, ClientLive::Resume { stage, after: None }, Millis(l.r.now));
    assert!(!out.reply.is_empty());
    l.wait(LIVE_V2.resume_window_ms);
    let out = l.server.receive(&l.r.s, ana, ClientLive::Resume { stage, after: None }, Millis(l.r.now));
    assert!(!out.reply.is_empty(), "answered again after the window");
}

/// Finding 3: the CPUs' news and runs were taken from anyone present, the
/// first kept: a watcher's forged ends put every CPU out at song zero.
/// They are taken from those `cpu-reporters-v0` names, as every device
/// reads it (`sends_for_cpus`): a person of the lineup, or, with none of
/// them connected, the watchers it names.
#[test]
fn the_cpus_news_is_taken_from_those_who_send_it() {
    use ddi_room::live::cpus::{CpuEntry, CpuNews, CpuRun, sends_for_cpus};
    use ddi_room::live::stream::StreamEnd;
    let mut l = Live::new(true, 2);
    l.wait(100);
    let (stage, wes, host) = (l.stage, l.watcher, l.host);
    assert_eq!(l.cpus.len(), 2);
    assert!(!sends_for_cpus(&l.r.s, stage, wes));
    let out_at_zero = CpuNews {
        stage,
        entries: l
            .cpus
            .iter()
            .map(|c| CpuEntry { end: Some(StreamEnd::Out { at_us: 0 }), ..CpuEntry::new(*c, 0) })
            .collect(),
    };
    let out = l.server.receive_binary(&l.r.s, wes, &wire::encode_cpus(&out_at_zero), Millis(l.r.now));
    assert_eq!(refused(&out), Some(LiveRefusal::NotInLineup { stage }));
    for c in &l.cpus {
        assert_eq!(l.server.stage().unwrap().end(*c), None, "the watcher's end not taken");
    }
    let run = CpuRun { cpu: l.cpus[0], run: ReportedRun::Out { at_ms: 0 }, detail: None };
    let out = l.server.receive(&l.r.s, wes, ClientLive::CpuRuns { stage, runs: vec![run.clone()] }, Millis(l.r.now));
    assert_eq!(refused(&out), Some(LiveRefusal::NotInLineup { stage }));
    assert!(out.commands.is_empty());
    // A player of the stage sends it.
    let news = CpuNews { stage, entries: vec![CpuEntry::new(l.cpus[0], 1_000)] };
    let out = l.server.receive_binary(&l.r.s, host, &wire::encode_cpus(&news), Millis(l.r.now));
    assert_eq!(refused(&out), None);
    // With no player of the stage connected, the watcher it names does.
    for p in [l.host, l.ana] {
        l.r.sys(Command::SetConnection { participant: p, connection: Connection::Reconnecting }).unwrap();
    }
    assert!(sends_for_cpus(&l.r.s, stage, wes));
    let out = l.server.receive_binary(&l.r.s, wes, &wire::encode_cpus(&news), Millis(l.r.now));
    assert_eq!(refused(&out), None);
}

/// Finding 4: after a long stall (a laptop asleep inside the reconnect
/// grace) one tick judged the whole gap and the stream cut it all into
/// one batch, past the room's bounds: refused, and every later batch out
/// of order, the stream frozen for good. Batches are cut within the
/// bounds, the rest in the batches after it at once, each taken in order;
/// the stream's end goes with the last.
#[test]
fn a_stalls_backlog_is_cut_within_the_rooms_bounds() {
    use ddi_room::live::stream::{LiveReport, Outbox, StreamEnd};
    let mut l = Live::new(true, 0);
    l.wait(100);
    let (ana, stage) = (l.ana, l.stage);
    let at = l.song_ms();
    let mut o = Outbox::new(stage, LIVE_V2);
    for m in taps(at, 1_300) {
        o.moment(m);
    }
    for k in 0..40 {
        o.report(LiveReport {
            k,
            judged: Vec::new(),
            life_ppm: 900_000,
            out_at_us: None,
            targeting: None,
            score: 100,
        });
    }
    o.judged_to(i64::from(at + 1_300) * 1_000);
    o.end(StreamEnd::Finished);
    let batches = o.due(0);
    assert_eq!(batches.len(), 3, "1,300 moments and 40 reports in three batches");
    for (i, b) in batches.iter().enumerate() {
        assert!(b.moments.len() <= LIVE_V2.max_batch_moments);
        assert!(b.reports.len() <= LIVE_V2.max_batch_reports);
        assert_eq!(b.seq, i as u32 + 1);
        assert_eq!(b.end.is_some(), i == 2, "the end with the last");
    }
    assert_eq!(batches.iter().map(|b| b.moments.len()).sum::<usize>(), 1_300);
    assert_eq!(batches.iter().map(|b| b.reports.len()).sum::<usize>(), 40);
    // Each batch says it was judged no further than its moments.
    assert!(batches[0].through_us < i64::from(batches[1].moments[0].at_ms) * 1_000);
    for b in &batches {
        assert_eq!(refused(&l.send(ana, b)), None);
    }
    assert_eq!(l.seq(ana), 3);
    assert_eq!(l.server.stage().unwrap().end(ana), Some(StreamEnd::Finished));
}

/// Finding 5: the audience's frames carried the players' changes of
/// attack policy during a play (`AttackEvent::Retargeted` in the
/// checkpoints' records), which the public view promises never to show
/// (targeting); the coalesced frame leaves them out, the rest of each
/// record as it was.
#[test]
fn the_audiences_frames_never_say_a_players_attack_policy() {
    use ddi_room::attacks::{AttackEvent, CheckpointRecord, Targeting};
    use ddi_room::audience::frames::coalesce;
    use ddi_room::live::stream::{CheckpointNews, Frame};
    let record = CheckpointRecord {
        at_us: 2_000_000,
        power: vec![(ParticipantId(1), 40), (ParticipantId(2), 60)],
        events: vec![
            AttackEvent::Retargeted { participant: ParticipantId(2), targeting: Targeting::Leader },
            AttackEvent::Cleared { attack: 3 },
        ],
    };
    let frame = Frame {
        stage: StageId(1),
        n: 7,
        at: Millis(10),
        entries: Vec::new(),
        commitments: Vec::new(),
        checkpoints: vec![CheckpointNews { k: 0, record }],
        settling: None,
    };
    let f = coalesce(StageId(1), 1, Millis(20), &[frame]);
    assert_eq!(f.checkpoints.len(), 1);
    let events = &f.checkpoints[0].record.events;
    assert_eq!(events, &vec![AttackEvent::Cleared { attack: 3 }]);
    assert_eq!(f.checkpoints[0].record.power.len(), 2);
}

/// Finding 6: a relay folds the frames onto the room's snapshot for a seat
/// that arrives mid-stage; its steps were folded as if every competitor
/// started on the stage's chart, so a player who started on their own
/// chart (revision 23) was said to have stepped from the stage's. The
/// room's snapshot says where each started (`CompetitorStatus::start`,
/// additive), and the fold steps from it: the same step the room's own
/// snapshot says.
#[test]
fn a_relays_fold_steps_from_where_each_started() {
    use ddi_room::audience::frames::fold;
    use ddi_room::live::stream::{Frame, FrameEntry};
    let mut l = Live::build(true, 0, Some(LADDER[0]));
    l.wait(100);
    let (ana, stage) = (l.ana, l.stage);
    // A relay's copy: the room's snapshot before any step.
    let mut relay = l.server.stage().unwrap().snapshot(1, Millis(l.r.now));
    let at = l.song_ms();
    let step = Moment { kind: MomentKind::Step { rung: 2 }, ..tap(at, 1) };
    let b = l.batch(1, vec![step]);
    assert_eq!(refused(&l.send(ana, &b)), None);
    let room = l.server.stage().unwrap().snapshot(1, Millis(l.r.now));
    let theirs = |s: &ddi_room::live::server::LiveSnapshot| {
        s.competitors.iter().find(|c| c.participant == ana).unwrap().step
    };
    assert_eq!(theirs(&room).map(|s| (s.rung, s.from)), Some((2, 1)), "the room's: from her start");
    let frame = Frame {
        stage,
        n: 1,
        at: Millis(l.r.now),
        entries: vec![FrameEntry { moments: b.moments.clone(), seq: 1, through_us: b.through_us, ..FrameEntry::new(ana) }],
        commitments: Vec::new(),
        checkpoints: Vec::new(),
        settling: None,
    };
    fold(&mut relay, &frame);
    assert_eq!(theirs(&relay), theirs(&room));
    // A snapshot from a room that predates the field reads as before.
    let json = serde_json::to_string(&room).unwrap();
    assert!(json.contains("\"start\":1"));
    let old: ddi_room::live::server::LiveSnapshot =
        serde_json::from_str(&json.replace(",\"start\":1", "")).unwrap();
    assert_eq!(old.competitors.len(), room.competitors.len());
}

/// The review's cheap bounds on what is self-reported: a stream's judged
/// time is taken no further than `LiveRules::ahead_us` past the room's
/// own song time (a recipient's judged time clears attacks against them),
/// and a report of a checkpoint that far ahead is passed over (it was
/// kept until its checkpoint, crediting power for whatever it said). An
/// honest device is judged to its song time, its clock the room's within
/// a fraction of a second.
#[test]
fn a_stream_is_taken_no_further_than_the_rooms_song_time() {
    use ddi_room::attacks::Judged;
    use ddi_room::live::stream::LiveReport;
    let mut l = Live::new(true, 0);
    l.wait(100);
    let ana = l.ana;
    let song_us = i64::from(l.song_ms()) * 1_000;
    let ahead = LIVE_V2.ahead_us;
    assert!(ahead >= 5_000_000);
    let far = LiveReport {
        k: 20,
        judged: (0..300).map(|i| Judged { at_us: 40_000_000 + i * 1_000, tier: 0 }).collect(),
        life_ppm: 1_000_000,
        out_at_us: None,
        targeting: None,
        score: 1,
    };
    let b = Batch {
        stage: l.stage,
        seq: 1,
        through_us: song_us + 60_000_000,
        moments: Vec::new(),
        reports: vec![far],
        end: None,
    };
    assert_eq!(refused(&l.send(ana, &b)), None);
    let through = |l: &Live| {
        l.server
            .stage()
            .unwrap()
            .snapshot(1, Millis(l.r.now))
            .competitors
            .iter()
            .find(|c| c.participant == ana)
            .unwrap()
            .through_us
    };
    assert!(through(&l) <= song_us + ahead, "{} {}", through(&l), song_us);
    // To past checkpoint 20's deadline: nothing of the report credited.
    for _ in 0..500 {
        l.wait(100);
    }
    let power = l.server.stage().unwrap().ledger().unwrap().power(ana);
    assert_eq!(power, 0);
}

/// The review's third suspicion, confirmed: the room took a plan of any
/// seed whose digest was its own, though the seed is the stage's
/// (`seed_for`, which every device works out): a picker's plan of
/// another seed made every other device's digest differ, each sitting
/// the stage out. Refused; the stage's seed's is taken.
#[test]
fn a_plan_of_another_seed_is_refused() {
    use ddi_room::live::PlanProblem;
    let mut policy = RoomPolicy::default().with_live();
    policy.readiness.window_ms = 15_000;
    let mut rules = MatchRules::hosted();
    rules.set_attacks(true);
    let mut r = Room::open("host", "Host", policy, rules, ContentSource::Shared);
    let host = r.host;
    r.join_as("ana", Intent::Play, false).unwrap();
    r.by(host, Command::Pick { content: song(1), card: None }).unwrap();
    let stage = r.s.upcoming_stage().unwrap();
    r.sys(Command::OpenPlanOffers { stage }).unwrap();
    let mut server = LiveServer::new(LIVE_V2);
    let good = Live::plan(&r, stage);
    let other = plan_under(ATTACKS.id, 60, good.seed ^ 1, |j| j % 2 == 1)
        .with_at_once(Some(3))
        .with_ladder(LADDER.iter().map(|d| d.to_string()).collect());
    assert_eq!(other.check(), Ok(()), "its digest its own");
    let out = server.receive(&r.s, host, ClientLive::OfferPlan { stage, plan: Box::new(other) }, Millis(0));
    assert_eq!(refused(&out), Some(LiveRefusal::BadPlan { stage, problem: PlanProblem::Digest }));
    assert!(out.commands.is_empty());
    let out = server.receive(&r.s, host, ClientLive::OfferPlan { stage, plan: Box::new(good) }, Millis(0));
    assert_eq!(refused(&out), None);
    assert_eq!(out.commands.len(), 1);
}

/// Room model revision 24 (round R24): a stage's live side credits a
/// member's reports no more judgments than the battle plan's notes allow
/// by each checkpoint. Ana's modified client reports the wire's most,
/// 4,096 judgments of the best tier, for the first checkpoint; the plan
/// says 256 notes by then (`common::notes`), so she is credited 512
/// power's worth (two a judgment), the most a play of full accuracy
/// earns there, the cap keeping 100 of it.
#[test]
fn a_forged_report_is_credited_no_more_than_the_plans_notes() {
    use ddi_room::attacks::Judged;
    use ddi_room::live::stream::LiveReport;
    let mut l = Live::new(true, 0);
    l.wait(100);
    let ana = l.ana;
    let ledger = l.server.stage().unwrap().ledger().unwrap();
    assert_eq!(ledger.notes_by(0), Some(256), "the plan's notes bound the ledger");
    let forged = LiveReport {
        k: 0,
        judged: (0..4_096).map(|i| Judged { at_us: i * 400, tier: 0 }).collect(),
        life_ppm: 1_000_000,
        out_at_us: None,
        targeting: None,
        score: 1,
    };
    let b = Batch {
        stage: l.stage,
        seq: 1,
        through_us: 1_990_000,
        moments: Vec::new(),
        reports: vec![forged],
        end: None,
    };
    assert_eq!(refused(&l.send(ana, &b)), None);
    for _ in 0..100 {
        l.wait(100);
    }
    let ledger = l.server.stage().unwrap().ledger().unwrap();
    assert!(ledger.next_checkpoint().is_some_and(|(k, _)| k >= 1), "checkpoint 0 ran");
    // Credited at checkpoint 0 (a report that came after its deadline
    // would be credited at a later one, within that one's notes).
    let credited =
        ledger.power(ana) + ledger.overflow(ana) + ledger.stats(ana).launched * ledger.rules().cost;
    assert_eq!(credited, 2 * 256);
}
