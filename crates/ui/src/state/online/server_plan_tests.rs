//! Round SP (room model revision 25, `authority-plans-v0`): the room's
//! server makes a stage's battle plan, over the fake room with a planner
//! that runs the game's planner as the server does
//! (`ddi_battle_plan::share::plan_song` under
//! `ddi_battle_plan::PlanRules::for_stage`). No device offers; every
//! device compares its own plan with the server's and reports Loaded. A
//! server whose reader finds no chart of the stage's digest (an older or a
//! newer reader) answers "no plan", and the stage plays on its members'
//! offers.

use super::live_tests::{beatucada, entry_of, room_with};
use super::tests::room::{client, person, tick};
use crate::state::room::{Picked, RoomClient, prepare_stage};
use ddi_room::fake::SharedFake;
use ddi_room::live::plan::PlanAsk;
use ddi_room::{
    AttacksAtOnce, Charts, Command, ContentStatus, Loading, ManualClock, MatchRules, RoomPolicy, RoomState,
    ShocksPerAttack,
};

/// A planner over `song` as the server runs one: the stage's rules from
/// the room's state, the chart by its digest.
fn planner(song: ddi_chart::Song) -> ddi_room::fake::Planner {
    Box::new(move |state: &RoomState, ask: &PlanAsk| {
        let (rules, attacks) = ddi_battle_plan::PlanRules::for_stage(state, ask.stage);
        assert!(attacks, "asked only for a stage with attacks");
        ddi_battle_plan::share::plan_song(&song, &ask.content, &rules, ask.seed).map_err(|e| e.to_string())
    })
}

/// Alice picks chart `chart` of Beatucada under `rules` (attacks on) in a
/// live room of three whose server plans with `planner`; the share is made
/// available; each device prepares the stage as a shell does. Whether the
/// room's plan stood before any device finished, and each device's
/// loading after.
fn play(
    chart_of: impl Fn(&ddi_chart::Song) -> usize,
    rules: impl Fn(&mut MatchRules),
    planner: Option<ddi_room::fake::Planner>,
) -> (SharedFake, Vec<RoomClient>, ddi_room::StageId, Option<ddi_room::live::PlanDigest>) {
    let clock = ManualClock::new(1_000);
    let server = room_with(&clock, &["bob", "carol"], RoomPolicy::default().with_live());
    if let Some(p) = planner {
        server.borrow_mut().set_planner(p);
    }
    let mut alice = client(&server, person(&server, "alice"), "alice", 1_000);
    let mut bob = client(&server, person(&server, "bob"), "bob", 1_000);
    let mut carol = client(&server, person(&server, "carol"), "carol", 1_000);
    {
        let mut all = [&mut alice, &mut bob, &mut carol];
        for _ in 0..20 {
            tick(&clock, &mut all, 40);
        }
        let mut r = all[0].rules().clone();
        r.set_attacks(true);
        rules(&mut r);
        all[0].save_rules(r).unwrap();
        tick(&clock, &mut all, 400);
        let (song, _) = beatucada();
        let chart = chart_of(&song);
        let s = entry_of(&song, chart);
        all[0].pick(&s, &s.charts[0]).unwrap();
        tick(&clock, &mut all, 400);
        for j in all[0].take_upload_jobs() {
            server
                .borrow_mut()
                .authority(Command::SetContentStatus {
                    stage: j.stage,
                    status: ContentStatus::Available,
                    share: Some("abc12345".into()),
                })
                .unwrap();
            all[0].upload_finished(j.stage, Ok("abc12345".into()));
        }
        tick(&clock, &mut all, 400);
    }
    let stage = alice.stages()[0].id;
    // What the room had before any device finished loading.
    let before = server
        .borrow()
        .state()
        .stage(stage)
        .and_then(|s| s.content.as_ref())
        .and_then(|c| c.battle.clone());
    let (song, _) = beatucada();
    let mut all = [&mut alice, &mut bob, &mut carol];
    let jobs: Vec<_> = all.iter_mut().map(|r| r.take_load_jobs()).collect();
    let s = entry_of(&song, jobs[0][0].chart);
    for (k, r) in all.iter_mut().enumerate() {
        let prepared = prepare_stage(&jobs[k][0], &song, &mut |_| {}).unwrap();
        let picked = Picked {
            song: crate::screens::data::SongEntry {
                id: "shared:abc12345:0".into(),
                ..s.clone()
            },
            chart: s.charts[0].clone(),
        };
        if k == 0 {
            r.finish_load_live(&jobs[k][0], Ok(prepared.live));
        } else {
            r.finish_shared_load_live(&jobs[k][0], Ok((picked, prepared.live)));
        }
    }
    for _ in 0..12 {
        tick(&clock, &mut all, 200);
    }
    (server, vec![alice, bob, carol], stage, before)
}

fn loading(r: &RoomClient, stage: ddi_room::StageId) -> Loading {
    r.state().stage(stage).unwrap().prep(r.me()).loading.clone()
}

/// The server's plan stands as soon as the song is available, before any
/// device has loaded; no device offers one; every device's own is the
/// same, and all three report Loaded. Under a hosted room's rules, and
/// under Adaptive's ladder with two shocks an attack and one attack at
/// once: the rules the server reads from the room's state are those the
/// devices plan under.
#[test]
fn the_servers_plan_stands_and_every_device_agrees() {
    let first_single = |song: &ddi_chart::Song| beatucada_chart(song);
    for (what, rules) in [
        ("hosted", Box::new(|_: &mut MatchRules| {}) as Box<dyn Fn(&mut MatchRules)>),
        (
            "adaptive, two shocks, one at once",
            Box::new(|r: &mut MatchRules| {
                r.charts = Charts::Adaptive;
                r.shocks = ShocksPerAttack::Two;
                r.at_once = AttacksAtOnce::One;
            }),
        ),
    ] {
        let (song, _) = beatucada();
        let (server, all, stage, before) = play(first_single, rules, Some(planner(song)));
        assert_eq!(server.borrow().plan_asks().len(), 1, "{what}: asked once");
        let stood = before.expect("the server's plan stood before any device loaded");
        let durable = server.borrow().live().unwrap().durable();
        assert_eq!(durable.plans[&stage].digest, stood);
        for r in &all {
            assert_eq!(loading(r, stage), Loading::Loaded, "{what}");
            assert_eq!(r.live_prep(stage).and_then(|p| p.plan.as_ref()).map(|p| &p.digest), Some(&stood));
            assert_eq!(r.load_problem(stage), None);
        }
        let said = &durable.prepared[&stage];
        assert_eq!(said.len(), 3, "{what}: everyone plays live");
    }
}

/// The first four-lane single chart of Beatucada, as [`beatucada`] picks.
fn beatucada_chart(song: &ddi_chart::Song) -> usize {
    (0..song.charts.len())
        .find(|&i| {
            song.layout_of(&song.charts[i])
                .is_some_and(|l| l.lanes.len() == 4 && l.players == 1)
        })
        .unwrap()
}

/// A server whose reader is not the devices' (here an older one, which
/// does not make the generated chart versions) finds no chart of the
/// stage's digest when the stage plays a generated version: it answers
/// "no plan", the room's offers open, the picker's device offers its plan
/// and every device reports Loaded on it, as before revision 25.
#[test]
fn a_server_reader_that_differs_falls_back_to_the_offers() {
    let (song, _) = beatucada();
    let generated = (0..song.charts.len())
        .find(|&i| {
            song.charts[i].derivation.is_some()
                && song
                    .layout_of(&song.charts[i])
                    .is_some_and(|l| l.lanes.len() == 4 && l.players == 1)
        })
        .or_else(|| (0..song.charts.len()).find(|&i| song.charts[i].derivation.is_some()))
        .expect("a generated version");
    let text = include_str!("../../../../../assets/songs/beatucada/Beatucada.ssc");
    let older = ddi_chart::formats::sm::parse_simfile(text, "ssc").unwrap();
    assert!(
        (0..older.charts.len()).all(|c| older.chart_digest(c) != song.chart_digest(generated)),
        "the older reader has no such chart"
    );
    let (server, all, stage, before) = play(move |_| generated, |r| r.charts = Charts::AsPicked, Some(planner(older)));
    assert_eq!(server.borrow().plan_asks().len(), 1);
    assert_eq!(before, None, "no plan from the server");
    assert!(server.borrow().notes().iter().any(|n| n.contains("no chart")), "{:?}", server.borrow().notes());
    let content = server.borrow().state().stage(stage).unwrap().content.clone().unwrap();
    assert!(content.offers_open);
    let digest = content.battle.expect("the picker's offer stood");
    for r in &all {
        assert_eq!(loading(r, stage), Loading::Loaded);
        assert_eq!(r.live_prep(stage).and_then(|p| p.plan.as_ref()).map(|p| &p.digest), Some(&digest));
    }
}

/// Without a planner the fake server answers "no plan": the offers'
/// tests are the fallback's.
#[test]
fn without_a_planner_the_offers_are_the_fallback() {
    let (server, all, stage, before) = play(beatucada_chart, |_| {}, None);
    assert_eq!(before, None);
    let content = server.borrow().state().stage(stage).unwrap().content.clone().unwrap();
    assert!(content.offers_open && content.battle.is_some());
    assert!(all.iter().all(|r| loading(r, stage) == Loading::Loaded));
}
