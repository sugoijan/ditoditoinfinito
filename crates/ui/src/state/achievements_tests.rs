//! The Battle goals as a stage's result is confirmed: CPU practice's as
//! its authority confirms it, an online room's over the fake room; asked
//! once a stage, of the player's own play alone.

use std::cell::Cell;
use std::rc::Rc;

use ddi_platform::storage::{MemoryStore, Store};
use ddi_room::{Finisher, LinkState, ManualClock, MatchRules, Run, StageId};

use super::*;
use crate::state::online::review_tests::picked_and_prompted;
use crate::state::online::tests::room::{client, person, room_of, tick};
use crate::state::room::RoomClient;

const FINISH: &str = "BATTLE_FINISH";
const SURVIVE: &str = "BATTLE_SURVIVE";
const DODGE: &str = "BATTLE_DODGE";
const FIRST: &str = "BATTLE_FIRST";

thread_local! {
    static NOW: Cell<f64> = const { Cell::new(0.0) };
}

/// A new player's storage, the wall clock at `ms`.
fn new_player(ms: f64) {
    storage::install(Rc::new(MemoryStore::default()));
    storage::install_clock(|| NOW.get());
    NOW.set(ms);
}

/// The goals awarded as stored, each with when, in their order.
fn awarded() -> Vec<(String, u64)> {
    let Some(text) = storage::get(Area::Local, KEY) else {
        return Vec::new();
    };
    let list: Value = serde_json::from_str(&text).unwrap();
    let goals = list["awarded"].as_array().unwrap().iter();
    goals
        .map(|a| (a["id"].as_str().unwrap().into(), a["at"].as_u64().unwrap()))
        .collect()
}

fn ids() -> Vec<String> {
    awarded().into_iter().map(|a| a.0).collect()
}

/// The player's own play of a stage with attacks, three shocks dodged:
/// with an outright win, all four goals.
fn dodged() -> OwnStage {
    OwnStage {
        origin: Origin::Played,
        attacks: true,
        shocks_hit: 0,
        shocks_avoided: 3,
        assisted: false,
    }
}

/// A practice room against three CPUs, in matches of `stages`.
fn practice(stages: u16) -> RoomClient {
    let mut room = RoomClient::new(0, 7);
    let rules = MatchRules {
        stages,
        ..room.rules().clone()
    };
    room.save_rules(rules).unwrap();
    room
}

/// The next stage of `room`, started.
fn started(room: &mut RoomClient) -> StageId {
    let s = crate::state::online::tests::room::song();
    room.pick(&s, &s.charts[0]).unwrap();
    let stage = room.take_stage_order().unwrap().stage;
    for job in room.take_load_jobs() {
        room.finish_load(&job, Ok(()));
    }
    room.set_ready(true).unwrap();
    room.tick(room.now_ms() + 3_000);
    assert!(room.stage_started(stage));
    stage
}

/// How the seats end, best first and tied in groups: `Me`, or a CPU by
/// how it finished.
#[derive(Clone, Copy)]
enum End {
    Me(Finish),
    Cpu(Finish),
}

use End::{Cpu, Me};
use Finish::{Eliminated, Failed, Forfeit, Survived};

/// `room`'s ranking as `ends` says it.
fn ranking(room: &RoomClient, ends: &[&[End]]) -> Vec<Vec<Finisher>> {
    let me = room.me();
    let all = room.state().candidates();
    let mut cpus = all.into_iter().filter(|id| *id != me);
    let mut finisher = |end: &End| match *end {
        Me(finish) => Finisher {
            participant: me,
            finish,
        },
        Cpu(finish) => Finisher {
            participant: cpus.next().unwrap(),
            finish,
        },
    };
    ends.iter()
        .map(|group| group.iter().map(&mut finisher).collect())
        .collect()
}

const WON: &[&[End]] = &[
    &[Me(Survived)],
    &[Cpu(Survived)],
    &[Cpu(Eliminated)],
    &[Cpu(Eliminated)],
];

/// What a new player is awarded for a practice stage that ends so.
fn earned(ends: &[&[End]], own: Option<OwnStage>) -> Vec<String> {
    new_player(1_000.0);
    let mut room = practice(1);
    let stage = started(&mut room);
    let ranking = ranking(&room, ends);
    if let Some(own) = own {
        room.set_own_stage(stage, own);
    }
    room.report_stage(stage, ranking, false).unwrap();
    ids()
}

/// Each goal earned, and missed by the one thing it asks.
#[test]
fn each_battle_goal_is_earned_and_missed_in_practice() {
    let own = |f: fn(&mut OwnStage)| {
        let mut own = dodged();
        f(&mut own);
        Some(own)
    };
    assert_eq!(earned(WON, own(|_| ())), [FINISH, SURVIVE, DODGE, FIRST]);
    // As the play was.
    let quiet = own(|o| {
        o.attacks = false;
        o.shocks_avoided = 0;
    });
    assert_eq!(earned(WON, quiet), [FINISH, FIRST]);
    let hit = own(|o| o.shocks_hit = 1);
    assert_eq!(earned(WON, hit), [FINISH, SURVIVE, FIRST]);
    let none_came = own(|o| o.shocks_avoided = 0);
    assert_eq!(earned(WON, none_came), [FINISH, SURVIVE, FIRST]);
    assert_eq!(earned(WON, own(|o| o.assisted = true)), [FINISH]);
    for origin in [Origin::Autoplay, Origin::Replay] {
        let own = OwnStage { origin, ..dodged() };
        assert!(earned(WON, Some(own)).is_empty(), "{origin:?}");
    }
    // As the room placed the seats.
    let rest = [Cpu(Eliminated); 2];
    let shared: &[&[End]] = &[&[Me(Survived), Cpu(Survived)], &rest];
    assert_eq!(earned(shared, own(|_| ())), [FINISH, SURVIVE, DODGE]);
    let second: &[&[End]] = &[&[Cpu(Survived)], &[Me(Survived)], &rest];
    assert_eq!(earned(second, own(|_| ())), [FINISH, SURVIVE, DODGE]);
    for out in [Eliminated, Failed] {
        let ends: &[&[End]] = &[&[Cpu(Survived)], &[Me(out)], &rest];
        assert_eq!(earned(ends, own(|_| ())), [FINISH], "{out:?}");
    }
    let left: &[&[End]] = &[&[Cpu(Survived)], &rest, &[Me(Forfeit)]];
    assert!(earned(left, own(|_| ())).is_empty(), "a forfeit");
    let alone: &[&[End]] = &[&[Me(Survived)], &[Cpu(Forfeit); 3]];
    assert!(earned(alone, own(|_| ())).is_empty(), "no opponent left");
    let one_stayed: &[&[End]] = &[&[Me(Survived)], &[Cpu(Eliminated)], &[Cpu(Forfeit); 2]];
    assert_eq!(earned(one_stayed, own(|_| ())).len(), 4);
}

/// A stage the player watched has no play of theirs to ask of.
#[test]
fn a_stage_without_a_play_here_is_not_asked() {
    assert!(earned(WON, None).is_empty());
    assert_eq!(storage::get(Area::Local, KEY), None, "nothing is written");
}

/// Nothing is asked before the result is confirmed, and once it was,
/// never again; what is kept is a Freeplay award's list and nothing else.
#[test]
fn a_practice_stage_is_asked_once_as_it_is_confirmed() {
    new_player(1_000.0);
    let cap = ddi_log::testing::capture("debug");
    let mut room = practice(1);
    let stage = started(&mut room);
    let ranking = ranking(&room, WON);
    room.set_own_stage(stage, dodged());
    room.tick(room.now_ms() + 1_000);
    assert_eq!(storage::get(Area::Local, KEY), None);
    NOW.set(90_000.5);
    room.report_stage(stage, ranking.clone(), true).unwrap();
    let kept = storage::get(Area::Local, KEY).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&kept).unwrap(),
        json!({
            "version": 1,
            "awarded": [
                { "id": FINISH, "at": 90_000 },
                { "id": SURVIVE, "at": 90_000 },
                { "id": DODGE, "at": 90_000 },
                { "id": FIRST, "at": 90_000 },
            ],
        })
    );
    let mut said = cap.take();
    said.retain(|r| r.target == "ddi::achievements");
    let said: Vec<_> = said.iter().map(|r| r.message.as_str()).collect();
    assert_eq!(said, ["goals awarded"]);
    // Told again, the list gone meanwhile: a second ask would show.
    storage::remove(Area::Local, KEY);
    room.set_own_stage(stage, dodged());
    room.report_stage(stage, ranking, true).unwrap_err();
    room.tick(room.now_ms() + 1_000);
    assert_eq!(storage::get(Area::Local, KEY), None);
}

/// Storage that is full for now, as the browser's says it.
struct Full {
    values: MemoryStore,
    full: Cell<bool>,
}

impl Store for Full {
    fn get(&self, area: Area, key: &str) -> Option<String> {
        self.values.get(area, key)
    }
    fn set(&self, area: Area, key: &str, value: &str) -> Result<(), String> {
        if self.full.get() {
            return Err("full".into());
        }
        self.values.set(area, key, value)
    }
    fn remove(&self, area: Area, key: &str) {
        self.values.remove(area, key);
    }
}

/// What the store refuses of a stage is owed as a play's is: awarded as of
/// that stage with the next ask it takes, another room's stage or a
/// Freeplay play's end.
#[test]
fn a_stages_award_the_store_refused_is_owed() {
    for by_a_stage in [true, false] {
        new_player(1_000.0);
        let store = Rc::new(Full {
            values: MemoryStore::default(),
            full: Cell::new(true),
        });
        storage::install(store.clone());
        let mut room = practice(1);
        let stage = started(&mut room);
        let won = ranking(&room, WON);
        room.set_own_stage(stage, dodged());
        room.report_stage(stage, won, false).unwrap();
        drop(room);
        assert!(awarded().is_empty());
        store.full.set(false);
        NOW.set(2_000.0);
        if by_a_stage {
            let mut room = practice(1);
            let stage = started(&mut room);
            let left = ranking(&room, &[&[Cpu(Survived); 3], &[Me(Forfeit)]]);
            room.set_own_stage(stage, dodged());
            room.report_stage(stage, left, false).unwrap();
        } else {
            award(None, &History::default(), &Lives::default(), 2_000.0);
        }
        let all = [FINISH, SURVIVE, DODGE, FIRST].map(|id| (id.to_string(), 1_000));
        assert_eq!(awarded(), all, "by a stage: {by_a_stage}");
    }
}

/// An online stage is asked as the room's result arrives, whichever of
/// the result and the player's own play is told here first; once across
/// reconnects, and not by a page loaded after it.
#[test]
fn an_online_stage_is_asked_once_as_the_room_confirms_it() {
    for result_first in [false, true] {
        new_player(5_000.0);
        let clock = ManualClock::new(1_000);
        let server = room_of(&clock, &["bob"]);
        let mut alice = client(&server, person(&server, "alice"), "alice", 1_000);
        let mut bob = client(&server, person(&server, "bob"), "bob", 1_000);
        let stage = picked_and_prompted(&clock, &server, &mut alice, &mut bob);
        alice.set_ready(true).unwrap();
        bob.set_ready(true).unwrap();
        tick(&clock, &mut [&mut alice, &mut bob], 400);
        tick(&clock, &mut [&mut alice, &mut bob], 6_000);
        assert!(alice.stage_started(stage) && bob.stage_started(stage));
        let live = Run::Live {
            life: 0.4,
            score: 5,
            steps: 0,
        };
        if !result_first {
            alice.set_own_stage(stage, dodged());
        }
        alice.report_run(stage, live, None).unwrap();
        // Away and back while the other still plays.
        let away_and_back = |alice: &mut RoomClient, bob: &mut RoomClient| {
            server.borrow_mut().drop_socket(alice.me());
            tick(&clock, &mut [&mut *alice, &mut *bob], 4);
            assert_ne!(alice.link_state(), LinkState::Connected);
            tick(&clock, &mut [&mut *alice, &mut *bob], 8_000);
            assert_eq!(alice.link_state(), LinkState::Connected);
        };
        away_and_back(&mut alice, &mut bob);
        assert!(!alice.stage_confirmed(stage));
        assert_eq!(storage::get(Area::Local, KEY), None);
        NOW.set(6_000.0);
        bob.report_run(stage, Run::Out { at: 12.5 }, None).unwrap();
        tick(&clock, &mut [&mut alice, &mut bob], 400);
        assert!(alice.stage_confirmed(stage));
        if result_first {
            assert_eq!(storage::get(Area::Local, KEY), None);
            alice.set_own_stage(stage, dodged());
        }
        let all = [FINISH, SURVIVE, DODGE, FIRST].map(|id| (id.to_string(), 6_000));
        assert_eq!(awarded(), all);
        // The result read again: a second ask would write the list anew.
        storage::remove(Area::Local, KEY);
        away_and_back(&mut alice, &mut bob);
        alice.set_own_stage(stage, dodged());
        let mut reloaded = client(&server, person(&server, "alice"), "alice-again", 1_000);
        tick(&clock, &mut [&mut reloaded, &mut bob], 800);
        assert!(alice.stage_confirmed(stage) && reloaded.stage_confirmed(stage));
        assert_eq!(storage::get(Area::Local, KEY), None);
    }
}
