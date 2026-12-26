//! The Battle goals of a stage played here (`ddi_ui::state::achievements`):
//! what the play's outcome carries for them, and what is awarded once the
//! stage is reported as the shells report it.

use super::*;
use crate::battle::report_outcome;
use ddi_platform::storage::{self, Area, MemoryStore};
use ddi_ui::state::achievements::{KEY, Origin, OwnStage};

const ALL: [&str; 4] = [
    "BATTLE_FINISH",
    "BATTLE_SURVIVE",
    "BATTLE_DODGE",
    "BATTLE_FIRST",
];

pub(super) fn new_player() {
    storage::install(Rc::new(MemoryStore::default()));
}

/// The goals awarded, as stored.
pub(super) fn awarded() -> Vec<String> {
    let Some(text) = storage::get(Area::Local, KEY) else {
        return Vec::new();
    };
    let list: serde_json::Value = serde_json::from_str(&text).unwrap();
    let goals = list["awarded"].as_array().unwrap().iter();
    goals.map(|a| a["id"].as_str().unwrap().into()).collect()
}

/// The stage of `order` played by hand to its end: the autoplayer's
/// presses on the keyboard, those `pressed` keeps by their song second.
fn by_hand(
    song: &Song,
    order: &StageOrder,
    pressed: impl Fn(f64) -> bool,
) -> PlaySession<FakeAudio, FakeInputs> {
    const KEYS: [&str; 4] = ["ArrowLeft", "ArrowDown", "ArrowUp", "ArrowRight"];
    let (mut s, clock) = stage_session(song, order, false, &[]);
    let script = ddi_engine::autoplay::script(s.player.judge().notes(), 0.0);
    // The song starts this long after the play, on the clock from 0.
    let zero = START_LOOKAHEAD;
    let mut edges: Vec<(f64, &str, bool)> = script
        .iter()
        .filter(|p| pressed(p.press))
        .flat_map(|p| {
            let key = KEYS[usize::from(p.lane)];
            [(zero + p.press, key, true), (zero + p.release, key, false)]
        })
        .collect();
    edges.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
    for (at, key, down) in edges {
        s.inputs.key(at, key, down);
    }
    assert!(run_until(&mut s, &clock, 60.0, 400.0).is_some(), "it ends");
    s
}

/// `s`'s stage reported to `room`; what its outcome carried for the goals.
fn reported(s: &mut PlaySession<FakeAudio, FakeInputs>, room: &mut RoomClient) -> Option<OwnStage> {
    let o = s.take_stage_outcome().expect("its outcome");
    let own = o.own.clone();
    let reported = report_outcome(room, o);
    assert!(reported.taken.is_ok(), "{:?}", reported.taken);
    own
}

/// A practice stage with attacks won by hand, every shock dodged: the four
/// goals. The same autoplayed: none.
#[test]
fn a_practice_stage_won_by_hand_earns_the_battle_goals() {
    let song = bundled("beatucada");
    for auto in [false, true] {
        new_player();
        let mut practice = attacks_room(3, 8);
        let order = begin_at(&song, &mut practice, &mut 0, LONG);
        let mut s = if auto {
            play_at(&song, &order, 60.0)
        } else {
            by_hand(&song, &order, |_| true)
        };
        assert!(awarded().is_empty(), "not confirmed yet");
        let shocks = s.player.results().battle_mines.expect("attacked");
        assert!(shocks.avoided > 0 && shocks.hit == 0, "{shocks:?}");
        let own = reported(&mut s, &mut practice).expect("its play");
        let origin = if auto {
            Origin::Autoplay
        } else {
            Origin::Played
        };
        assert_eq!(
            own,
            OwnStage {
                origin,
                attacks: true,
                shocks_hit: 0,
                shocks_avoided: shocks.avoided,
                assisted: false,
            }
        );
        let all: &[&str] = if auto { &[] } else { &ALL };
        assert_eq!(awarded(), all, "autoplayed: {auto}");
    }
}

/// A stage without attacks says so, and has no shocks.
#[test]
fn a_stage_without_attacks_earns_neither_goal_of_theirs() {
    let song = bundled("beatucada");
    new_player();
    let mut practice = room(1, 2, 2);
    let order = begin(&song, &mut practice, &mut 0);
    let mut s = by_hand(&song, &order, |_| true);
    let own = reported(&mut s, &mut practice).expect("its play");
    assert!(!own.attacks);
    assert_eq!((own.shocks_hit, own.shocks_avoided), (0, 0));
    assert_eq!(awarded(), ["BATTLE_FINISH", "BATTLE_FIRST"]);
}

/// Out of the stage, watched on to its end: a placement still, no more.
#[test]
fn a_player_who_went_out_has_a_placement_alone() {
    let song = bundled("beatucada");
    new_player();
    let mut practice = attacks_room(3, 8);
    let order = begin_at(&song, &mut practice, &mut 0, LONG);
    let mut s = by_hand(&song, &order, |_| false);
    assert!(s.player.failed());
    assert_eq!(
        reported(&mut s, &mut practice).map(|own| own.origin),
        Some(Origin::Played)
    );
    assert_eq!(awarded(), ["BATTLE_FINISH"]);
}

/// A stage left during its play, left at its prompt, or watched earns
/// nothing; the last two have no play of the player's.
#[test]
fn a_stage_left_or_watched_earns_nothing() {
    let song = bundled("beatucada");
    new_player();
    let mut practice = attacks_room(3, 8);
    let order = begin_at(&song, &mut practice, &mut 0, LONG);
    let (mut s, clock) = stage_session(&song, &order, false, &[]);
    assert!(run_until(&mut s, &clock, 60.0, 5.0).is_none());
    let o = s.leave_now(HostTime(5.0)).expect("its outcome");
    assert_eq!(o.mine, ddi_room::Run::Forfeit);
    assert!(o.own.is_some());
    assert!(report_outcome(&mut practice, o).taken.is_ok());
    assert!(practice.stage_confirmed(order.stage));

    let mut practice = attacks_room(3, 8);
    let order = begin_at(&song, &mut practice, &mut 0, LONG);
    assert_eq!(
        leave(&mut practice, &order, Some(&song)),
        Left::Forfeited(true)
    );
    assert!(practice.stage_confirmed(order.stage));

    let mut watching = attacks_room(3, 8);
    let order = begin_watching(&song, &mut watching, &mut 0, LONG);
    let (mut s, clock) = stage_session(&song, &order, false, &[]);
    assert!(run_until(&mut s, &clock, 60.0, 400.0).is_some(), "it ends");
    assert_eq!(reported(&mut s, &mut watching), None);
    assert!(watching.stage_confirmed(order.stage));
    assert_eq!(storage::get(Area::Local, KEY), None);
}
