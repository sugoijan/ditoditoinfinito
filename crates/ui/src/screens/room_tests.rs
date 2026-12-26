//! The multiplayer prototype's screens in the headless harness, bound to
//! the practice authority (`state::room`), as the maintainer's match flow
//! has them (M7b): the gated start menu, the Rules pop-up first (Reset and
//! OK), song select as the room (the host's pick starting the match, a
//! chart the CPUs cannot play refused), the CPU roster (Add random, Add
//! custom by level and by name, the cap), the stage's prompt with Ready
//! and its players, the standings after a stage and the match's results,
//! and an online room's host and follower.

use std::cell::RefCell;
use std::rc::Rc;

use super::data::{ChartEntry, Difficulty, SelectData, SongEntry};
use super::prompt::{PromptChoice, PromptScreen, PromptState};
use super::room::{RoomCall, RoomShell};
use super::start::{Choice, StartScreen};
use super::test_kit::{Orders, Uploads, env, harness, shell, shell_with, there, top};
use super::{DESIGN, Env, sample};
use crate::state::room::{RoomClient, SharedRoom, StageOrder};
use crate::testing::Harness;
use crate::{PointerKind, TextMode};
use ddi_room::Phase;

fn chart(style: &str, index: usize, meter: u32) -> ChartEntry {
    ChartEntry {
        style: style.into(),
        difficulty: Difficulty::Hard,
        meter,
        notes: 300,
        index,
        digest: Some(ddi_chart::ChartDigest(0xabc0 + index as u128)),
        ..ChartEntry::default()
    }
}

/// A library of two songs: one with a Single chart, one with a Double
/// chart alone; song select shows `style` first.
fn library(style: &str) -> SelectData {
    let mut data = SelectData {
        styles: sample::styles(),
        songs: vec![
            SongEntry {
                id: "single".into(),
                title: "Single Song".into(),
                artist: "Artist".into(),
                bpm_text: "150".into(),
                length: 120.0,
                charts: vec![chart("dance-single", 0, 9)],
                ..SongEntry::default()
            },
            SongEntry {
                id: "double".into(),
                title: "Double Song".into(),
                artist: "Artist".into(),
                bpm_text: "170".into(),
                length: 100.0,
                charts: vec![chart("dance-double", 0, 11)],
                ..SongEntry::default()
            },
        ],
        style: Some(style.into()),
        ..SelectData::default()
    };
    if style == "dance-double" {
        data.songs.reverse();
    }
    data
}

/// The room's song select over [`library`] in `style`.
fn room_select(
    env: &Env,
    room: SharedRoom,
    style: &str,
    orders: &Orders,
) -> super::select::SelectScreen {
    sample::room_select(env, room.clone(), library(style))
        .with_room(room.clone(), shell(&room, orders))
}


pub(super) fn view(env: &Env) -> super::room::RoomView {
    env.state
        .borrow()
        .room
        .clone()
        .expect("the room said what it shows")
}

/// Taps `name`, as a mouse would.
fn press(h: &mut Harness, name: &str) {
    h.tap(PointerKind::Mouse, name);
    h.run(0.5);
}

/// Settings on This room from the room's button (round ST3; More's item
/// on a phone).
fn settings(h: &mut Harness) {
    if h.ui.bounds(super::select::ROOM_SETTINGS).is_some() {
        h.tap(PointerKind::Mouse, super::select::ROOM_SETTINGS);
    } else {
        h.tap(PointerKind::Mouse, "More");
        h.run(0.3);
        h.tap(PointerKind::Mouse, "Item.rules");
    }
    h.run(0.6);
    assert_eq!(top(h), "options", "{:?}", h.ui.layers());
}

/// `more` CPUs of the roster's own added to practice's next match.
fn add_cpus(room: &SharedRoom, more: u64) {
    use crate::state::cpu_roster::{self, RosterAim};
    let mut r = room.borrow_mut();
    let mut roster = cpu_roster::roster_of(r.rules(), 1);
    for k in 0..more {
        roster.push(cpu_roster::random_cpu(&roster, RosterAim::Any, k).unwrap());
    }
    let rules = cpu_roster::with_roster(r.state().next.rules.clone(), roster, 1);
    r.save_rules(rules).unwrap();
}

/// The Players pop-up: a tap on the wide layout's panel's head (L folds
/// that panel, round SLB), else L (a phone's strip and More open it too).
fn open_players(h: &mut Harness) {
    if h.ui.bounds(super::select::PANEL_HEAD).is_some() {
        h.tap(PointerKind::Mouse, super::select::PANEL_HEAD);
    } else {
        h.key("KeyL", "l");
    }
    h.run(0.5);
}

/// What the wide layout's players panel's pop-over says of row `k` (a
/// mouse over it): its lines, the name first.
fn popover_says(h: &mut Harness, k: usize) -> Vec<String> {
    let at = h.centre(&format!("Players.Row{k}"));
    h.hover(at);
    h.run(0.1);
    let lines = (0..6)
        .map(|i| format!("Popover.Line{i}"))
        .take_while(|n| there(h, n))
        .map(|n| said(h, &n))
        .collect();
    h.hover([2.0, 2.0]);
    h.run(0.1);
    lines
}

/// The marks the wide layout's players panel draws before `name`'s name
/// (`Host`, `CoHost`, `Admin`, `Picking`), in order; `None` where no row
/// shows that name.
fn row_marks(h: &Harness, name: &str) -> Option<Vec<&'static str>> {
    let k = (0..80).find(|k| {
        h.ui.actor(&format!("Players{k}.Name"))
            .is_some_and(|_| said(h, &format!("Players{k}.Name")) == name)
    })?;
    Some(
        ["Host", "CoHost", "Admin", "Picking"]
            .into_iter()
            .filter(|m| there(h, &format!("Players{k}.{m}")))
            .collect(),
    )
}

pub(super) fn has(h: &Harness, text: &str) -> bool {
    h.texts().iter().any(|t| t == text)
}

/// Whether `words` are said, on one line or wrapped over several.
fn says_words(h: &Harness, words: &str) -> bool {
    h.texts().join(" ").contains(words)
}

/// Multiplayer is no longer behind a switch (2026-11-14): the start menu
/// opens its home (the switch's Coming soon went in round HY).
#[test]
fn the_start_menu_opens_multiplayer() {
    let calls = Rc::new(RefCell::new(Vec::new()));
    let sink = calls.clone();
    let mut h = harness();
    h.push(StartScreen::new(
        env(),
        false,
        Rc::new(move |c, _| sink.borrow_mut().push(c)),
    ));
    h.run(0.3);
    h.key("a", "a");
    h.key("ArrowDown", "ArrowDown");
    assert_eq!(h.ui.focused(), Some("Multiplayer"));
    h.key("Enter", "Enter");
    h.tap(PointerKind::Touch, "Multiplayer");
    let texts = h.texts();
    assert_eq!(*calls.borrow(), [Choice::Multiplayer, Choice::Multiplayer]);
    assert!(texts.iter().any(|t| t == "Battle"), "{texts:?}");
    assert!(!texts.iter().any(|t| t.contains("Coming soon")));
}

/// The multiplayer home's order (the maintainer, 2026-11-14: "CPU
/// practice could be the last option"): Quickplay and Public rooms
/// (Coming soon), New room, Join room, CPU practice; the first key
/// focuses New room, the first that opens something.
#[test]
fn the_home_lists_cpu_practice_last_and_the_first_key_focuses_private_room() {
    let env = env();
    let mut h = harness();
    h.push(sample::start_screen(&env, false));
    h.run(0.3);
    h.key("a", "a");
    h.key("ArrowDown", "ArrowDown");
    h.key("Enter", "Enter");
    h.run(0.5);
    assert_eq!(top(&h), "multiplayer");
    let ys: Vec<f32> = ["find", "browse", "private", "join", "practice"]
        .iter()
        .map(|id| h.centre(&format!("Choice.{id}"))[1])
        .collect();
    assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
    assert_eq!(h.ui.focused(), None, "no focus until a key");
    h.key("ArrowDown", "ArrowDown");
    assert_eq!(h.ui.focused(), Some("Choice.private"));
    h.key("ArrowDown", "ArrowDown");
    h.key("ArrowDown", "ArrowDown");
    assert_eq!(h.ui.focused(), Some("Choice.practice"));
}

/// CPU practice opens straight on the room's song select, with the
/// default rules and roster and no pop-up (the maintainer, 2026-11-12);
/// the Rules are behind their button, in their one form there (Cancel and
/// Apply), and stay closed when the player leaves the room and comes back.
#[test]
fn practice_opens_straight_on_song_select_with_its_settings_behind_their_button() {
    let env = env();
    let mut h = harness();
    h.push(sample::start_screen(&env, false));
    h.run(0.3);
    h.key("a", "a");
    h.key("ArrowDown", "ArrowDown");
    h.key("Enter", "Enter");
    h.run(0.5);
    assert_eq!(top(&h), "multiplayer");
    press(&mut h, "Choice.practice");
    assert_eq!(top(&h), "select");
    let v = view(&env);
    assert_eq!((v.view.as_str(), v.phase.as_str()), ("select", "lobby"));
    assert!(v.host);
    // The defaults: four stages, three CPUs, on the players panel.
    assert_eq!((v.stage_count, v.cpus), (4, 3));
    assert_eq!(said(&h, "Players.Count"), "4 / 73");
    assert_eq!(v.status, "Pick a song to start the match.");
    assert!(
        has(&h, "Pick a song to start the match."),
        "{:?}",
        h.texts()
    );
    assert!(has(&h, "CPU PRACTICE") || h.texts().iter().any(|t| t.contains("PRACTICE")));
    // Nobody is "Not ready" before a pick gathers readiness.
    assert!(!has(&h, "Not ready"), "{:?}", h.texts());
    // The rules in Settings → This room from the room's button (round
    // ST3); Back returns to the room.
    press(&mut h, super::select::ROOM_SETTINGS);
    assert_eq!(top(&h), "options");
    assert_eq!(env.state.borrow().section, super::options_room::SECTION);
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(top(&h), "select");
    // Back to the home; practice again: song select, no pop-up.
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(top(&h), "multiplayer");
    press(&mut h, "Choice.practice");
    assert_eq!(top(&h), "select");
    h.run(0.5);
    assert_eq!(top(&h), "select");
}

/// The host's Start on a song is the pick. The room's song select offers
/// only the styles its CPUs can play (feedback round B): a library kept
/// on Double opens on Single, a song without a Single chart is grayed and
/// Start on it picks nothing; a chart the CPUs cannot play is refused in a
/// pop-up wherever it is picked all the same; a playable one starts the
/// match and the stage's prompt opens.
#[test]
fn the_hosts_start_picks_the_song_and_starts_the_match() {
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-double", &orders));
    h.run(0.5);
    assert_eq!(top(&h), "select");
    let texts = h.texts();
    assert!(
        texts.iter().any(|t| t == "No Single charts for this song."),
        "{texts:?}"
    );
    assert!(!texts.iter().any(|t| t.contains("Double ·")), "{texts:?}");
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(top(&h), "select", "nothing to pick on a grayed song");
    assert_eq!(view(&env).phase, "lobby", "nothing started");
    // Picked all the same (an older build's song select, a direct call).
    let double = library("dance-double").songs[0].clone();
    let why = room
        .borrow_mut()
        .pick(&double, &double.charts[0])
        .expect_err("the CPUs cannot play Double");
    h.push(super::room_dialogs::NoticeDialog::refusal(
        env.clone(),
        &why,
    ));
    room.borrow_mut().clear_refusal();
    h.run(0.3);
    assert_eq!(top(&h), "room-notice");
    assert!(
        h.texts()
            .iter()
            .any(|t| t.contains("one-player charts with four lanes")),
        "{:?}",
        h.texts()
    );
    h.key("Enter", "Enter");
    h.run(0.3);
    assert_eq!(view(&env).phase, "lobby", "nothing started");
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    h.key("Enter", "Enter");
    h.run(0.5);
    let v = view(&env);
    assert_eq!(v.phase, "preparing", "{v:?}");
    assert!(v.locked);
    assert_eq!(v.stages[0].song.as_deref(), Some("single"));
    assert!(!v.ready, "picking never readies");
    assert_eq!(orders.borrow().len(), 1, "the stage's prompt opened");
    assert_eq!(orders.borrow()[0].song.id, "single");
    assert_eq!(orders.borrow()[0].cpus.len(), 3);
    assert!(
        v.picks[0].starts_with("Stage 1: Single Song"),
        "{:?}",
        v.picks
    );
}

/// The rules' summary says what differs from the usual: attacks are On by
/// default where they are offered, so it says "No attacks" where the
/// match has them turned off, and nothing of them where it has them or
/// where the room offers none (an online room).
#[test]
fn the_rules_summary_says_no_attacks_only_where_they_are_turned_off() {
    use super::room::rules_words;
    // The usual rules: Adaptive charts, a new room's (Play on when life
    // runs out).
    let rules = crate::state::room::StageRules {
        charts: ddi_room::Charts::Adaptive,
        ..Default::default()
    };
    let words = |r: &crate::state::room::StageRules, attacks| String::from(rules_words(r, attacks));
    assert_eq!(words(&rules, Some(true)), "DDI");
    // Round AC: Out said where it is chosen.
    let out = crate::state::room::StageRules {
        easiest: ddi_room::AtEasiest::Out,
        ..rules.clone()
    };
    assert_eq!(words(&out, Some(true)), "DDI · Out when life runs out");
    assert_eq!(words(&rules, Some(false)), "DDI · No attacks");
    assert_eq!(words(&rules, None), "DDI");
    let hard = crate::state::room::StageRules {
        difficulty: ddi_room::MatchDifficulty::Hard,
        boos: true,
        ..rules.clone()
    };
    assert_eq!(
        words(&hard, Some(false)),
        "DDI · Hard timing · Boos · No attacks"
    );
    // A stage's prompt: the same words after the stage's line.
    use super::prompt::{PromptInfo, StageLine};
    let line = |attacks| StageLine {
        number: 1,
        stages: 4,
        cpus: 3,
        others: 0,
        rules: &rules,
        attacks,
        adaptive_offered: true,
    };
    let mut info = PromptInfo::default();
    info.set_stage(line(Some(false)));
    assert!(info.mods.ends_with("Rules: DDI · No attacks"), "{}", info.mods);
    let mut info = PromptInfo::default();
    info.set_stage(line(Some(true)));
    assert!(info.mods.ends_with("Rules: DDI"), "{}", info.mods);
    // A new practice room has attacks, and Reset's defaults too.
    let room = RoomClient::shared(0, 1);
    assert!(room.borrow().rules().attacks() && room.borrow().attacks_on());
    // Round AC: a match's Stages Open and Joining during a match Off said
    // where they are chosen, as When life runs out: Out.
    let mut m = room.borrow().rules().clone();
    assert_eq!(String::from(super::room::match_rules_words(&room.borrow(), &m)), "DDI");
    m.open_ended = true;
    m.mid_match_entry = false;
    m.set_life_out(ddi_room::AtEasiest::Out);
    assert_eq!(
        String::from(super::room::match_rules_words(&room.borrow(), &m)),
        "DDI · Out when life runs out · Open stages · No joining during a match"
    );
}

/// The stage's prompt in a room: Start is Ready (toggled, the shell told
/// inside the press), the players listed with their readiness, and the
/// stage started by the room (Start chosen for the shell) once everyone
/// is ready.
#[test]
fn the_prompt_is_ready_lists_the_players_and_starts_with_the_room() {
    let env = env();
    let room = RoomClient::shared(0, 1);
    let orders = Orders::default();
    let s = &library("dance-single").songs[0];
    room.borrow_mut().pick(s, &s.charts[0]).unwrap();
    let order = room.borrow_mut().take_stage_order().unwrap();
    let seen: Rc<RefCell<Vec<PromptChoice>>> = Rc::default();
    let sink = seen.clone();
    let state = Rc::new(RefCell::new(PromptState::default()));
    state.borrow_mut().info.title = "Single Song".into();
    let mut h = harness();
    h.push(
        PromptScreen::new(
            env.clone(),
            state.clone(),
            Rc::new(move |c, _| sink.borrow_mut().push(c)),
        )
        .with_room(room.clone(), order.stage, shell(&room, &orders)),
    );
    h.run(0.5);
    assert!(has(&h, "Ready"), "{:?}", h.texts());
    assert!(has(&h, "You"), "{:?}", h.texts());
    let cpu = order.cpus[0].name.clone().unwrap();
    assert!(has(&h, &cpu), "{cpu}: {:?}", h.texts());
    assert!(
        h.texts()
            .iter()
            .any(|t| t.starts_with("Stage 1 starts once everyone is ready")),
        "{:?}",
        h.texts()
    );
    // Ready and back: toggled, the shell told each time.
    press(&mut h, "Start");
    assert!(room.borrow().ready());
    // Alone with CPUs, ready and loaded: the countdown.
    assert!(matches!(
        room.borrow().state().phase,
        Phase::Countdown { .. }
    ));
    assert_eq!(*seen.borrow(), [PromptChoice::Ready]);
    assert!(has(&h, "Cancel ready"), "{:?}", h.texts());
    h.run(3.5);
    assert_eq!(
        seen.borrow().last(),
        Some(&PromptChoice::Start),
        "the room started it"
    );
    assert!(room.borrow().stage_started(order.stage));
}

/// A practice room with the Attacks rule on, its first song picked: the
/// stage's order and its prompt on the harness.
fn attacks_prompt(env: &Env, room: &SharedRoom, h: &mut Harness) -> StageOrder {
    let mut rules = room.borrow().rules().clone();
    rules.set_attacks(true);
    room.borrow_mut().save_rules(rules).unwrap();
    let s = &library("dance-single").songs[0];
    room.borrow_mut().pick(s, &s.charts[0]).unwrap();
    let order = room.borrow_mut().take_stage_order().unwrap();
    let state = Rc::new(RefCell::new(PromptState::default()));
    state.borrow_mut().info.title = "Single Song".into();
    h.push(
        PromptScreen::new(env.clone(), state, Rc::new(|_, _| {})).with_room(
            room.clone(),
            order.stage,
            shell(room, &Orders::default()),
        ),
    );
    h.run(0.5);
    order
}

/// The policy row says how to change it during play (the maintainer,
/// 2026-11-13): Shift's cap and "during play" from the keyboard; the
/// controller's Back once a controller is the hints' source; nothing on a
/// touch screen, where the label is tapped.
#[test]
fn the_prompt_s_policy_row_says_how_to_change_it_during_play() {
    let row = "Opt.room.targeting";
    let key = format!("{row}.Key");
    let room = RoomClient::shared(0, 1);
    let mut h = harness();
    let e = env();
    attacks_prompt(&e, &room, &mut h);
    assert!(there(&h, &key), "{:?}", h.texts());
    assert!(h.texts().iter().any(|t| t.contains("during play")), "{:?}", h.texts());
    assert!(h.texts().iter().any(|t| t.contains("shift")), "{:?}", h.texts());
    // A controller's edge: its Back's cap.
    let controls = ddi_engine::ControlBindings::default();
    h.controller(&controls, "Pad", true, "button:12", true);
    h.controller(&controls, "Pad", true, "button:12", false);
    h.run(0.2);
    assert!(h.ui.hints().active());
    assert!(there(&h, &key));
    assert!(!h.texts().iter().any(|t| t.contains("shift")), "{:?}", h.texts());
    assert!(h.texts().iter().any(|t| t.contains("during play")));
    // A touch screen: none (the row is there, its hint not).
    let room = RoomClient::shared(0, 1);
    let mut rules = room.borrow().rules().clone();
    rules.set_attacks(true);
    room.borrow_mut().save_rules(rules).unwrap();
    let s = &library("dance-single").songs[0];
    room.borrow_mut().pick(s, &s.charts[0]).unwrap();
    let order = room.borrow_mut().take_stage_order().unwrap();
    let state = Rc::new(RefCell::new(PromptState::default()));
    state.borrow_mut().touch = true;
    let mut h = harness();
    h.push(
        PromptScreen::new(env(), state, Rc::new(|_, _| {})).with_room(
            room.clone(),
            order.stage,
            shell(&room, &Orders::default()),
        ),
    );
    h.run(0.5);
    assert!(there(&h, row));
    assert!(!there(&h, &key));
}

/// M8 round 3 (D8): where the match has attacks, the stage's prompt has
/// the player's attack policy as one quiet row with what it does: Left
/// and Right, a tap on its arrows or on the row, and Enter change it
/// (Spread, Retaliate, Leader, in a ring), the room told each time,
/// readiness untouched. Without attacks the row is not there.
#[test]
fn the_prompt_has_the_attack_policy_where_the_match_has_attacks() {
    use crate::MenuAction;
    use ddi_room::attacks::Targeting;
    let row = "Opt.room.targeting";
    // Without attacks (the rule turned off): no row.
    let plain = RoomClient::shared(0, 1);
    {
        let mut rules = plain.borrow().rules().clone();
        rules.set_attacks(false);
        plain.borrow_mut().save_rules(rules).unwrap();
    }
    let mut h = harness();
    let s = &library("dance-single").songs[0];
    plain.borrow_mut().pick(s, &s.charts[0]).unwrap();
    let order = plain.borrow_mut().take_stage_order().unwrap();
    h.push(
        PromptScreen::new(
            env(),
            Rc::new(RefCell::new(PromptState::default())),
            Rc::new(|_, _| {}),
        )
        .with_room(plain.clone(), order.stage, shell(&plain, &Orders::default())),
    );
    h.run(0.5);
    assert!(!there(&h, row));
    assert!(!has(&h, "Targeting"));
    // With attacks.
    let room = RoomClient::shared(0, 1);
    let mut h = harness();
    let e = env();
    let order = attacks_prompt(&e, &room, &mut h);
    assert_eq!(order.targeting, Targeting::Spread);
    assert!(there(&h, row));
    assert_eq!(said(&h, &format!("{row}.Label")), "Targeting");
    assert_eq!(said(&h, &format!("{row}.Value")), "Spread");
    assert!(
        has(&h, "Your attacks go to whoever has been attacked least."),
        "{:?}",
        h.texts()
    );
    // Up from Ready reaches the row; Right and Left step it.
    assert_eq!(h.ui.focused(), Some("Start"));
    h.pad(MenuAction::Up, true);
    h.pad(MenuAction::Up, false);
    h.run(0.2);
    assert_eq!(h.ui.focused(), Some(row));
    h.pad(MenuAction::Right, true);
    h.pad(MenuAction::Right, false);
    h.run(0.2);
    assert_eq!(room.borrow().my_targeting(), Targeting::Retaliate);
    assert_eq!(said(&h, &format!("{row}.Value")), "Retaliate");
    assert!(has(&h, "Your attacks go to whoever attacked you last."));
    h.pad(MenuAction::Left, true);
    h.pad(MenuAction::Left, false);
    h.pad(MenuAction::Left, true);
    h.pad(MenuAction::Left, false);
    h.run(0.2);
    assert_eq!(room.borrow().my_targeting(), Targeting::Leader, "a ring");
    assert!(has(&h, "Your attacks go to whoever has the highest score."));
    // A tap on the row cycles; on its arrows steps.
    press(&mut h, &format!("{row}.Label"));
    assert_eq!(room.borrow().my_targeting(), Targeting::Spread);
    press(&mut h, &format!("{row}.Up"));
    assert_eq!(room.borrow().my_targeting(), Targeting::Retaliate);
    press(&mut h, &format!("{row}.Down"));
    assert_eq!(room.borrow().my_targeting(), Targeting::Spread);
    // Ready, then changed: still ready (the countdown goes on), and the
    // room has the policy for the play.
    press(&mut h, "Start");
    assert!(room.borrow().ready());
    assert!(matches!(
        room.borrow().state().phase,
        Phase::Countdown { .. }
    ));
    press(&mut h, &format!("{row}.Up"));
    assert_eq!(room.borrow().my_targeting(), Targeting::Retaliate);
    assert!(room.borrow().ready());
    assert!(matches!(
        room.borrow().state().phase,
        Phase::Countdown { .. }
    ));
    // The debug state says it.
    assert_eq!(
        e.state.borrow().room.as_ref().unwrap().targeting,
        "retaliate"
    );
    // The stage in play: the room refuses a change (the play's own), and
    // takes what the play left the policy at afterwards.
    h.run(3.5);
    assert!(room.borrow().stage_started(order.stage));
    assert!(room.borrow_mut().set_targeting(Targeting::Leader).is_err());
    room.borrow_mut().clear_refusal();
    assert_eq!(room.borrow().my_targeting(), Targeting::Retaliate);
}

/// The players' rows say each one's attack policy, quietly, where the
/// match has attacks (the panel beside the song, the Players pop-up),
/// and nothing of it where it has none; a roster CPU's is its own.
#[test]
fn the_players_rows_say_each_policy_where_the_match_has_attacks() {
    use super::room::player_rows;
    use ddi_room::attacks::Targeting;
    let room = RoomClient::shared(0, 1);
    let mut rules = room.borrow().rules().clone();
    rules.set_attacks(false);
    room.borrow_mut().save_rules(rules.clone()).unwrap();
    assert!(player_rows(&room.borrow()).iter().all(|p| p.policy.is_empty()));
    rules.set_attacks(true);
    // A roster CPU with a policy of its own.
    rules.cpu.roster[0].targeting = Some(Targeting::Leader);
    rules.cpu.roster[1].targeting = None;
    room.borrow_mut().save_rules(rules).unwrap();
    room.borrow_mut().set_targeting(Targeting::Retaliate).unwrap();
    let rows = player_rows(&room.borrow());
    assert_eq!(rows[0].policy, "Retaliate", "You");
    assert_eq!(rows[1].policy, "Top score");
    assert_eq!(rows[2].policy, "Spread");
    // Drawn in the pop-up (the panel beside the song says it in its
    // pop-over, `the_players_panel_marks_folds_and_says_a_rows_words`).
    let e = env();
    fn collect(a: &ddi_actor::Actor, out: &mut Vec<String>) {
        if let ddi_actor::Kind::Text(t) = &a.kind {
            out.push(t.text().to_string());
        }
        for c in a.children() {
            collect(c, out);
        }
    }
    let texts = |a: &ddi_actor::Actor| {
        let mut out = Vec::new();
        collect(a, &mut out);
        out
    };
    let rows = {
        let r = room.borrow();
        super::room::panel_rows(&r, super::room::player_rows(&r))
    };
    let (popup, _) = super::room::panel(&e, &rows, 0, [0.0, 0.0, 420.0, 600.0]);
    let t = texts(&popup);
    assert!(t.contains(&"Retaliate".to_string()) && t.contains(&"Top score".to_string()), "{t:?}");
}

/// Scrolled into the middle of a long list, the panel's rows end above
/// its "N more below" mark: both marks have their room.
#[test]
fn the_panels_rows_stay_clear_of_both_marks() {
    use super::room::PanelRow;
    let e = env();
    let rows: Vec<PanelRow> = (0..20)
        .map(|k| PanelRow::Heading(format!("Row {k}"), String::new()))
        .collect();
    let height = 204.0;
    let (panel, first) = super::room::panel(&e, &rows, 5, [0.0, 0.0, 300.0, height]);
    assert_eq!(first, 5);
    let drawn: Vec<usize> = (0..rows.len())
        .filter(|k| crate::hit::find(&panel, &format!("Panel{k}.Heading")).is_some())
        .collect();
    assert!(crate::hit::find(&panel, "Panel.Up").is_some());
    assert!(crate::hit::find(&panel, "Panel.Down").is_some());
    // Rows of 30 from under the top mark (24), the bottom mark's 24 kept.
    let end = 24.0 + drawn.len() as f32 * 30.0;
    assert!(end <= height - 24.0, "{drawn:?} end at {end}");
    assert_eq!(drawn.first(), Some(&5));
}

/// One not ready at the deadline sits the stage out: the prompt says so
/// and goes back to the room.
#[test]
fn not_ready_in_time_sits_out_and_the_prompt_goes_back() {
    use crate::state::online::tests::room::{client, person, prepare, song, tick};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    for who in ["bob", "carol"] {
        server
            .borrow_mut()
            .join(Identity::new(format!("dev:{who}")), who, Intent::Play)
            .unwrap();
    }
    let alice = Rc::new(RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    let bob = Rc::new(RefCell::new(client(
        &server,
        person(&server, "bob"),
        "bob",
        1_000,
    )));
    let carol = Rc::new(RefCell::new(client(
        &server,
        person(&server, "carol"),
        "carol",
        1_000,
    )));
    let step = |ms: u64| {
        tick(
            &clock,
            &mut [
                &mut alice.borrow_mut(),
                &mut bob.borrow_mut(),
                &mut carol.borrow_mut(),
            ],
            ms,
        )
    };
    step(400);
    let s = song();
    alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
    step(400);
    crate::state::online::tests::room::upload(&server, &mut alice.borrow_mut(), "abc12345");
    step(400);
    for r in [&alice, &bob, &carol] {
        prepare(&mut r.borrow_mut());
    }
    step(400);
    let order = bob.borrow_mut().take_stage_order().unwrap();
    let seen: Rc<RefCell<Vec<PromptChoice>>> = Rc::default();
    let sink = seen.clone();
    let orders = Orders::default();
    let eb = env();
    let mut hb = harness();
    hb.push(
        PromptScreen::new(
            eb.clone(),
            Rc::new(RefCell::new(PromptState::default())),
            Rc::new(move |c, _| sink.borrow_mut().push(c)),
        )
        .with_room(bob.clone(), order.stage, shell(&bob, &orders)),
    );
    hb.run(0.3);
    assert!(has(&hb, "alice") && has(&hb, "carol"), "{:?}", hb.texts());
    alice.borrow_mut().set_ready(true).unwrap();
    carol.borrow_mut().set_ready(true).unwrap();
    step(400);
    hb.run(0.3);
    assert_eq!(
        bob.borrow().state().phase.kind(),
        ddi_room::PhaseKind::Preparing
    );
    // Bob never readies: at the deadline he sits out.
    step(30_000);
    step(4_000);
    hb.run(0.3);
    assert!(
        has(&hb, "You weren't ready when stage 1 started. You play the next one."),
        "{:?}",
        hb.texts()
    );
    hb.run(3.0);
    assert_eq!(seen.borrow().last(), Some(&PromptChoice::Back));
    assert!(!seen.borrow().contains(&PromptChoice::Start));
}

/// Round P1b (the maintainer's of 2026-11-16): a follower's failed
/// download of the stage's song is tried again by itself twice, after 2 s
/// and 5 s (`LOAD_RETRY_V0_MS`), the room hearing "retrying" all along
/// (revision 16, round AC: the others told whom it waits for);
/// once the tries are spent the failure is reported (everyone's lists say
/// "Download failed") and the follower's song select has Retry beside its
/// status line (and More's item) while the window is open, which loads
/// again and, this time, readies the song.
#[test]
fn a_followers_failed_download_is_tried_again_then_offers_retry() {
    use crate::state::online::tests::room::{client, person, prepare, song, tick};
    use super::room;
    use crate::state::room::{LOAD_RETRY_V0_MS, LoadProblem};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, Loading, ManualClock, ParticipantId, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    server
        .borrow_mut()
        .join(Identity::new("dev:bob"), "bob", Intent::Play)
        .unwrap();
    let alice = Rc::new(RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    let bob = Rc::new(RefCell::new(client(
        &server,
        person(&server, "bob"),
        "bob",
        1_000,
    )));
    let step = |ms: u64| {
        tick(
            &clock,
            &mut [&mut alice.borrow_mut(), &mut bob.borrow_mut()],
            ms,
        )
    };
    step(400);
    let s = song();
    alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
    step(400);
    crate::state::online::tests::room::upload(&server, &mut alice.borrow_mut(), "abc12345");
    step(400);
    prepare(&mut alice.borrow_mut());
    step(400);
    let stage = bob.borrow().state().upcoming_stage().unwrap();
    let bobs = || {
        server
            .borrow()
            .state()
            .stage(stage)
            .unwrap()
            .prep(ParticipantId(2))
            .loading
            .clone()
    };
    // Every download fails: each failure but the last is tried again.
    let fail = |bob: &Rc<RefCell<crate::state::room::RoomClient>>| {
        let jobs = bob.borrow_mut().take_load_jobs();
        assert_eq!(jobs.len(), 1, "one job");
        bob.borrow_mut()
            .finish_shared_load(&jobs[0], Err(LoadProblem::Download));
    };
    fail(&bob);
    step(400);
    // Round AC (revision 16): the room hears that it is tried again, and
    // Alice is told whom the room waits for; Bob's row says so.
    assert_eq!(bobs(), Loading::Retrying);
    let status = String::from(room::status_line(&alice.borrow()));
    assert!(
        status.starts_with("Waiting for bob: trying their download again · "),
        "{status}"
    );
    assert_eq!(room::retry_waits(&alice.borrow()), ["bob"]);
    assert!(room::retry_waits(&bob.borrow()).is_empty(), "not to bob himself");
    assert!(bob.borrow_mut().take_load_jobs().is_empty(), "not before its wait");
    step(LOAD_RETRY_V0_MS[0]);
    fail(&bob);
    step(LOAD_RETRY_V0_MS[1]);
    assert_eq!(bobs(), Loading::Retrying);
    assert!(!bob.borrow().may_retry_load(stage));
    fail(&bob);
    step(400);
    assert_eq!(
        bobs(),
        Loading::Failed {
            code: LoadProblem::Download.code().into()
        }
    );
    assert!(bob.borrow().may_retry_load(stage));
    // Bob's song select: the failure and Retry.
    let orders = Orders::default();
    let eb = env();
    let mut hb = harness();
    hb.push(
        sample::room_screen(&eb, bob.clone())
            .with_room(bob.clone(), shell(&bob, &orders)),
    );
    hb.run(0.5);
    assert!(has(&hb, "The room's song could not be downloaded."), "{:?}", hb.texts());
    assert!(has(&hb, "Retry"), "{:?}", hb.texts());
    let items: Vec<String> = room::more_items(&bob.borrow(), false)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert!(items.contains(&room::RETRY_LOAD.to_string()), "{items:?}");
    // (This shell prepares what it is handed at once, from the share.)
    press(&mut hb, room::RETRY_LOAD);
    assert!(!bob.borrow().may_retry_load(stage));
    step(400);
    assert_eq!(bobs(), Loading::Loaded);
    hb.run(0.5);
    assert!(!has(&hb, "Retry"), "{:?}", hb.texts());
}

/// Round P1b (the maintainer's of 2026-11-16): a member who missed the
/// Ready window keeps the stage's Ready screen for the late join after
/// its start (it used to turn into "sitting out"): its Ready enters them
/// (`EnteredLate`) and the play starts, late; one who lets the late join
/// pass watches as before.
#[test]
fn a_member_who_missed_the_window_may_still_ready_within_the_late_join() {
    use crate::state::online::tests::room::{client, person, prepare, song, tick};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, ParticipantId, RoomPolicy};
    for press in [true, false] {
        let clock = ManualClock::new(1_000);
        let server = FakeServer::hosted(
            "Room000001",
            Identity::new("dev:alice"),
            "alice",
            RoomPolicy::default().with_live(),
            clock.clone(),
        )
        .shared();
        for who in ["bob", "carol"] {
            server
                .borrow_mut()
                .join(Identity::new(format!("dev:{who}")), who, Intent::Play)
                .unwrap();
        }
        let alice = Rc::new(RefCell::new(client(
            &server,
            person(&server, "alice"),
            "alice",
            1_000,
        )));
        let bob = Rc::new(RefCell::new(client(
            &server,
            person(&server, "bob"),
            "bob",
            1_000,
        )));
        let carol = Rc::new(RefCell::new(client(
            &server,
            person(&server, "carol"),
            "carol",
            1_000,
        )));
        let step = |ms: u64| {
            for _ in 0..ms / 100 {
                tick(
                    &clock,
                    &mut [
                        &mut alice.borrow_mut(),
                        &mut bob.borrow_mut(),
                        &mut carol.borrow_mut(),
                    ],
                    100,
                );
            }
        };
        step(2_000);
        let s = song();
        alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
        step(400);
        crate::state::online::tests::room::upload(&server, &mut alice.borrow_mut(), "abc12345");
        step(400);
        for r in [&alice, &bob, &carol] {
            prepare(&mut r.borrow_mut());
        }
        step(400);
        let order = bob.borrow_mut().take_stage_order().unwrap();
        let seen: Rc<RefCell<Vec<PromptChoice>>> = Rc::default();
        let sink = seen.clone();
        let orders = Orders::default();
        let mut hb = harness();
        hb.push(
            PromptScreen::new(
                env(),
                Rc::new(RefCell::new(PromptState::default())),
                Rc::new(move |c, _| sink.borrow_mut().push(c)),
            )
            .with_room(bob.clone(), order.stage, shell(&bob, &orders)),
        );
        hb.run(0.3);
        alice.borrow_mut().set_ready(true).unwrap();
        carol.borrow_mut().set_ready(true).unwrap();
        // Bob lets the window run out: the stage commits without him.
        for _ in 0..80 {
            step(500);
            hb.run(0.05);
            if matches!(
                server.borrow().state().phase,
                ddi_room::Phase::Countdown { .. }
            ) {
                break;
            }
        }
        let stage = order.stage;
        let play = || server.borrow().state().stage(stage).unwrap().play.clone().unwrap();
        assert!(!play().lineup.contains(&ParticipantId(2)));
        // Past the countdown and two seconds into the song: still his
        // Ready screen, its Ready on offer.
        step(6_000);
        hb.run(0.3);
        assert_eq!(
            server.borrow().state().phase.kind(),
            ddi_room::PhaseKind::Stage
        );
        assert!(bob.borrow().may_enter_late(stage), "{press}");
        assert!(has(&hb, "Ready"), "{press}: {:?}", hb.texts());
        // Round Y3: the card says Ready still enters, never that he is
        // watching (it said "You weren't ready when stage 1 started.
        // You're watching this stage…" beside the Ready it offered).
        let line = |hb: &Harness| hb.texts().join(" | ");
        assert!(
            line(&hb).contains("Stage 1 has started. Press Ready now to play it from here."),
            "{press}: {}",
            line(&hb)
        );
        assert!(!line(&hb).contains("watching this stage"), "{}", line(&hb));
        assert!(!seen.borrow().contains(&PromptChoice::Start));
        if press {
            hb.key("Enter", "Enter");
            step(400);
            hb.run(0.3);
            assert!(play().lineup.contains(&ParticipantId(2)), "entered");
            assert!(seen.borrow().contains(&PromptChoice::Start), "the play starts");
        } else {
            // The late join passes: watched as before.
            step(4_000);
            hb.run(0.3);
            assert!(!bob.borrow().may_enter_late(stage));
            assert!(!play().lineup.contains(&ParticipantId(2)));
        }
    }
}

/// Round P1b: an online room's committed start is past taking Ready
/// back, and its prompt says so: during the countdown the button says
/// "Starting…" (never "Cancel ready"), no hint says how to cancel, and
/// Enter twice asks the room nothing (no refusal on the status line).
#[test]
fn an_online_rooms_countdown_says_starting_and_offers_no_cancel() {
    use crate::state::online::tests::room::{client, person, prepare, song, tick};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    server
        .borrow_mut()
        .join(Identity::new("dev:bob"), "bob", Intent::Play)
        .unwrap();
    let alice = Rc::new(RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    let bob = Rc::new(RefCell::new(client(
        &server,
        person(&server, "bob"),
        "bob",
        1_000,
    )));
    let step = |ms: u64| {
        tick(
            &clock,
            &mut [&mut alice.borrow_mut(), &mut bob.borrow_mut()],
            ms,
        )
    };
    step(400);
    let s = song();
    alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
    step(400);
    crate::state::online::tests::room::upload(&server, &mut alice.borrow_mut(), "abc12345");
    step(400);
    for r in [&alice, &bob] {
        prepare(&mut r.borrow_mut());
    }
    step(400);
    let order = bob.borrow_mut().take_stage_order().unwrap();
    let orders = Orders::default();
    let mut hb = harness();
    hb.push(
        PromptScreen::new(
            env(),
            Rc::new(RefCell::new(PromptState::default())),
            Rc::new(|_, _| {}),
        )
        .with_room(bob.clone(), order.stage, shell(&bob, &orders)),
    );
    hb.run(0.3);
    hb.key("Enter", "Enter");
    hb.run(0.2);
    assert!(bob.borrow().ready());
    assert!(has(&hb, "Cancel ready"), "{:?}", hb.texts());
    assert!(hb.ui.visible_bounds("Room.UnreadyHint").is_some());
    alice.borrow_mut().set_ready(true).unwrap();
    step(200);
    hb.run(0.3);
    assert_eq!(
        bob.borrow().state().phase.kind(),
        ddi_room::PhaseKind::Countdown
    );
    assert!(!bob.borrow().may_take_ready_back());
    assert!(has(&hb, "Starting…"), "{:?}", hb.texts());
    assert!(!has(&hb, "Cancel ready"), "{:?}", hb.texts());
    assert!(hb.ui.visible_bounds("Room.UnreadyHint").is_none());
    for _ in 0..2 {
        hb.key("Enter", "Enter");
        hb.run(0.1);
    }
    assert!(bob.borrow().refusal().is_none(), "nothing asked of the room");
    assert!(bob.borrow().ready());
    assert_eq!(
        bob.borrow().state().phase.kind(),
        ddi_room::PhaseKind::Countdown
    );
}

/// Stages reported as a stage runner does: back on song select the
/// stage's standings pop up once, Continue, the next pick; after the
/// last, the match's results, and a pick opens the next match.
#[test]
fn standings_follow_each_stage_and_the_matchs_results_then_the_next_match() {
    use ddi_room::{Finish, Finisher};
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let rules = ddi_room::MatchRules {
        stages: 2,
        ..room.borrow().rules().clone()
    };
    room.borrow_mut().save_rules(rules).unwrap();
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    let mut now = 0;
    let mut play = |h: &mut Harness, place: usize| {
        h.key("Enter", "Enter");
        h.run(0.3);
        let order = orders.borrow_mut().pop().expect("a prompt");
        room.borrow_mut().set_ready(true).unwrap();
        now += 4_000;
        room.borrow_mut().tick(now);
        let mut ids: Vec<_> = order.cpus.iter().map(|c| c.participant).collect();
        ids.insert(place - 1, order.me);
        let ranking = ids
            .into_iter()
            .map(|participant| {
                vec![Finisher {
                    participant,
                    finish: Finish::Survived,
                }]
            })
            .collect();
        room.borrow_mut()
            .report_stage(order.stage, ranking, false)
            .unwrap();
        h.run(0.5);
    };
    play(&mut h, 1);
    assert_eq!(top(&h), "room-standings");
    assert!(view(&env).standings_open);
    assert!(has(&h, "Stage 1 standings"), "{:?}", h.texts());
    assert!(
        h.texts()
            .iter()
            .any(|t| t.starts_with("Stage 1: place 1 of 4")),
        "{:?}",
        h.texts()
    );
    press(&mut h, "Continue");
    assert_eq!(top(&h), "select", "{:?}", h.texts());
    h.run(0.5);
    assert_eq!(top(&h), "select", "once");
    assert_eq!(view(&env).status, "Pick stage 2's song.");
    play(&mut h, 4);
    assert_eq!(top(&h), "room-standings");
    assert!(has(&h, "Match results"), "{:?}", h.texts());
    press(&mut h, "Continue");
    assert_eq!(
        view(&env).status,
        "Match over. Pick a song to start the next match."
    );
    h.key("Enter", "Enter");
    h.run(0.3);
    let v = view(&env);
    assert_eq!((v.phase.as_str(), v.history), ("preparing", 1));
}

/// A room of 73 (the player and 72 CPUs): the player's line first in the
/// panel, the rest counted; a stage settled by the top-biased table; the
/// standings keep the player's line in view however far down they are.
#[test]
fn a_room_of_seventy_three_keeps_the_player_in_view_in_its_lists() {
    use ddi_room::{Finish, Finisher};
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    {
        let roster = crate::state::cpu_roster::at_level(&[], 4, 72, 3);
        let mut rules = crate::state::cpu_roster::with_roster(room.borrow().rules().clone(), roster, 1);
        rules.stages = 2;
        room.borrow_mut().save_rules(rules).unwrap();
    }
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    assert_eq!(said(&h, "Players.Count"), "73 / 73");
    assert_eq!(said(&h, "Players0.Name"), "You", "the player's line first");
    assert!(
        h.texts().iter().any(|t| t.starts_with("▼ ") && t.ends_with(" more")),
        "{:?}",
        h.texts()
    );
    let [.., y1] = h.ui.bounds("RoomPlayers").unwrap();
    assert!(y1 <= 680.0, "{y1}");
    // The stage: the player 50th of 73.
    h.key("Enter", "Enter");
    h.run(0.3);
    let order = orders.borrow_mut().pop().expect("a prompt");
    assert_eq!(order.cpus.len(), 72);
    room.borrow_mut().set_ready(true).unwrap();
    room.borrow_mut().tick(4_000);
    let mut ids: Vec<_> = order.cpus.iter().map(|c| c.participant).collect();
    ids.insert(49, order.me);
    let ranking = ids
        .into_iter()
        .map(|participant| {
            vec![Finisher {
                participant,
                finish: Finish::Survived,
            }]
        })
        .collect();
    room.borrow_mut()
        .report_stage(order.stage, ranking, false)
        .unwrap();
    h.run(0.5);
    assert_eq!(top(&h), "room-standings");
    assert!(
        h.texts().iter().any(|t| t.starts_with("Stage 1: place 50 of 73 · +2 pts")),
        "{:?}",
        h.texts()
    );
    // Not an experimental rule any more.
    assert!(!h.texts().iter().any(|t| t.contains("experimental")), "{:?}", h.texts());
    // Nine lines at a time, the player's among them though far down.
    let lines: Vec<usize> = (0..73).filter(|k| there(&h, &format!("Name{k}"))).collect();
    assert_eq!(lines.len(), 9, "{lines:?}");
    let mine = *lines.last().unwrap();
    assert!(mine > 9, "{mine}");
    assert_eq!(said(&h, &format!("Name{mine}")), "You");
}

/// The prompt's players are in the room's order (by place once a stage
/// is confirmed), as the panel and the Standings have them, the local
/// player's line kept in view however far the column is scrolled
/// (2026-11-14: one ordering everywhere, never the player moved first).
#[test]
fn the_prompts_players_keep_the_rooms_order_and_the_player_in_view() {
    use ddi_room::{Finish, Finisher};
    let prompt = |room: &SharedRoom, h: &mut Harness| {
        let s = &library("dance-single").songs[0];
        room.borrow_mut().pick(s, &s.charts[0]).unwrap();
        let order = room.borrow_mut().take_stage_order().unwrap();
        let state = Rc::new(RefCell::new(PromptState::default()));
        h.push(
            PromptScreen::new(env(), state, Rc::new(|_, _| {}))
                .with_room(room.clone(), order.stage, shell(room, &Orders::default())),
        );
        h.run(0.5);
        order
    };
    // A room of four, the player last of stage 1: last in stage 2's list.
    let room: SharedRoom = Rc::new(RefCell::new(RoomClient::new(0, 1)));
    let rules = ddi_room::MatchRules {
        stages: 2,
        ..room.borrow().rules().clone()
    };
    room.borrow_mut().save_rules(rules).unwrap();
    let mut h = harness();
    let order = prompt(&room, &mut h);
    room.borrow_mut().set_ready(true).unwrap();
    room.borrow_mut().tick(4_000);
    let mut ids: Vec<_> = order.cpus.iter().map(|c| c.participant).collect();
    ids.push(order.me);
    let ranking = ids
        .into_iter()
        .map(|participant| vec![Finisher { participant, finish: Finish::Survived }])
        .collect();
    room.borrow_mut().report_stage(order.stage, ranking, true).unwrap();
    let mut h = harness();
    prompt(&room, &mut h);
    assert_eq!(said(&h, "Room.Player3.Name"), "You", "{:?}", h.texts());
    let first = order.cpus[0].name.clone().unwrap();
    assert_eq!(said(&h, "Room.Player0.Name"), first);
    // The Ready card's players part (`ready-card-v1`) at 1280×720: one
    // column for a few, more for many, every one of 24 in view; 73 in
    // two columns, the rest a scroll away (the wheel, its mark, Page
    // Down), the player's own line always in view.
    let column_count = |h: &Harness, n: usize| {
        let mut xs: Vec<i32> = (0..n)
            .filter(|k| there(h, &format!("Room.Player{k}.Name")))
            .map(|k| h.ui.bounds(&format!("Room.Player{k}.Name")).unwrap()[0].round() as i32)
            .collect();
        xs.sort_unstable();
        xs.dedup_by(|a, b| (*a - *b).abs() < 40);
        xs.len()
    };
    let shown = |h: &Harness, n: usize| (0..n).filter(|k| there(h, &format!("Room.Player{k}.Name"))).count();
    for (players, columns, all) in [(8_u16, 1, true), (24, 2, true), (73, 2, false)] {
        let room: SharedRoom = Rc::new(RefCell::new(RoomClient::new(0, 1)));
        let roster = crate::state::cpu_roster::at_level(&[], 4, usize::from(players) - 1, 3);
        let rules = crate::state::cpu_roster::with_roster(room.borrow().rules().clone(), roster, 1);
        room.borrow_mut().save_rules(rules).unwrap();
        let mut h = harness();
        prompt(&room, &mut h);
        let n = usize::from(players);
        assert_eq!(column_count(&h, n), columns, "{players}");
        let before = shown(&h, n);
        if all {
            assert_eq!(before, n, "{players}");
            continue;
        }
        assert!((24..n).contains(&before), "{before}");
        let mine = |h: &Harness| (0..n).find(|k| there(h, &format!("Room.Player{k}.Me"))).is_some();
        assert!(mine(&h));
        // Page Down: a column on; to the end by the wheel.
        h.key("PageDown", "PageDown");
        h.run(0.05);
        assert!(mine(&h), "the player's line kept");
        for _ in 0..30 {
            let at = h.centre("Room.Players");
            h.wheel(at, [0.0, 40.0], crate::event::WheelSource::Pixels);
            h.run(0.05);
        }
        assert!(there(&h, &format!("Room.Player{}.Name", n - 1)), "scrolled to the end");
        assert_eq!(shown(&h, n), before);
        assert!(mine(&h));
    }
}

/// A CPU without a roster name is "CPU n" in the language shown, on the
/// screens and in the debug view alike, never in English written in code.
#[test]
fn a_nameless_cpu_is_named_in_the_language_shown() {
    let mut room = RoomClient::development(0, 1, 3);
    let song = &library("dance-single").songs[0];
    room.pick(song, &song.charts[0]).unwrap();
    let s = room.state();
    let cpu = s.members.values().find(|m| m.is_cpu()).expect("a CPU seated");
    let ddi_room::MemberKind::Cpu { ordinal, opponent } = &cpu.kind else {
        unreachable!()
    };
    assert!(opponent.name.is_none());
    assert!(ddi_l10n::set_language("qps-ploc"));
    let words: String = ddi_l10n::msg::room::cpu_name(*ordinal).into();
    let (named, shown) = (super::room::member_name(cpu), super::room::person_name(cpu));
    ddi_l10n::set_language("en");
    assert_eq!((named.as_str(), shown.as_str()), (words.as_str(), words.as_str()));
    assert!(!words.starts_with("CPU"), "{words}");
}

/// What the text actor named `name` says.
pub(super) fn said(h: &Harness, name: &str) -> String {
    match &h.actor(name).kind {
        ddi_actor::Kind::Text(t) => t.text().to_string(),
        _ => panic!("{name} is not text"),
    }
}

/// The texts in the header's pills, in order.
fn pills(h: &Harness) -> Vec<String> {
    fn texts(a: &ddi_actor::Actor, out: &mut Vec<String>) {
        match &a.kind {
            ddi_actor::Kind::Text(t) => out.push(t.text().to_string()),
            ddi_actor::Kind::Frame(children) => children.iter().for_each(|c| texts(c, out)),
            _ => {}
        }
    }
    (0..)
        .map_while(|i| h.ui.actor(&format!("Mod{i}")))
        .map(|pill| {
            let mut out = Vec::new();
            texts(pill, &mut out);
            out.join(" ")
        })
        .collect()
}

/// A room's header has the player's own speed and modifiers (they apply
/// in a stage) and nothing of a ruleset: where singleplayer shows the
/// player's ruleset's options a room shows none, the match's rules being
/// the Rules button's and the status line's to say (the maintainer,
/// 2026-11-20: "Playing with DDI" there was too much information).
#[test]
fn a_rooms_header_shows_the_players_modifiers_and_no_ruleset() {
    let env = env();
    let mut data = library("dance-single");
    data.mods = vec!["×2.5".into(), "Reverse".into()];
    data.rules = vec!["ITG".into(), "Fail off".into()];
    // Singleplayer: the player's own.
    let mut h = harness();
    h.push(super::select::SelectScreen::new(
        env.clone(),
        data.clone(),
        None,
        Rc::new(|_, _, _, _| {}),
        Rc::new(|_, _| {}),
    ));
    h.run(0.5);
    assert_eq!(pills(&h), ["×2.5", "Reverse", "ITG", "Fail off"]);
    // A room: the modifiers alone, whatever the match's rules.
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(sample::room_select(&env, room.clone(), data.clone()).with_room(room.clone(), shell(&room, &orders)));
    h.run(0.5);
    assert_eq!(pills(&h), ["×2.5", "Reverse"]);
    let mut rules = room.borrow().rules().clone();
    rules.difficulty = ddi_room::MatchDifficulty::Hard;
    rules.boos = true;
    room.borrow_mut().save_rules(rules).unwrap();
    let mut h = harness();
    h.push(sample::room_select(&env, room.clone(), data).with_room(room.clone(), shell(&room, &orders)));
    h.run(0.5);
    assert_eq!(pills(&h), ["×2.5", "Reverse"]);
}

/// Feedback round B, as built in round SLB: the players are always on the
/// room's song select. The wide layout is in three parts: the song's side
/// as solo has it (the cover and the radar, the chart buttons, no ladder),
/// the list, and the players panel at the screen's right, from the
/// header's bar to the footer's: nine rows without scrolling, You marked,
/// a CPU's level as pips, each one's state as an icon, and, once a stage
/// is confirmed, the place in the match's order (the points in the
/// pop-over and the Players pop-up).
#[test]
fn the_players_are_always_beside_the_song() {
    use ddi_room::{Finish, Finisher};
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    add_cpus(&room, 5);
    h.run(0.5);
    assert_eq!(top(&h), "select");
    assert_eq!(view(&env).cpus, 8);
    assert_eq!(view(&env).panel.as_deref(), Some("open"));
    // The panel: at the right, past the list, between the bars; the
    // song's side where solo has it.
    let [x0, y0, x1, y1] = h.ui.visible_bounds("Panel.Ground").expect("the panel");
    let wheel = h.ui.bounds("Wheel").expect("the list");
    let info = h.ui.bounds("Info").expect("the song");
    assert!(x0 >= wheel[2] && x1 >= 1279.0 && y0 >= 63.0 && y1 <= 681.0, "{x0} {y0} {x1} {y1}");
    assert!(info[0] >= 31.0 && info[2] <= wheel[0], "{info:?} {wheel:?}");
    assert_eq!(said(&h, "Players.Count"), "9 / 73");
    assert!(!there(&h, "Players.More"), "nine fit without scrolling");
    assert_eq!(said(&h, "Players0.Name"), "You");
    assert!(there(&h, "Players0.Me"), "You is marked");
    let roster = room.borrow().rules().cpu.roster.clone();
    assert_eq!(roster.len(), 8);
    let rows = super::room::panel_order(super::room::player_rows(&room.borrow()));
    for (k, spec) in roster.iter().enumerate() {
        let id = format!("Players{}", k + 1);
        assert_eq!(said(&h, &format!("{id}.Name")), spec.name.clone().unwrap());
        assert!(there(&h, &format!("{id}.Icon")));
        assert_eq!(rows[k + 1].icon, super::room::StateIcon::Ready, "a CPU needs no readiness");
        assert!(!there(&h, &format!("{id}.Place")), "no place before a stage");
    }
    // The song's side: chart buttons, no ladder; the cover square and the
    // radar's place (solo's).
    assert!(there(&h, "Chart0") && !there(&h, "Ladder.Row0"));
    assert!(there(&h, "Cover") && there(&h, "RadarSlot"));
    // A row clicked opens the full list (the pop-up stays for the picks).
    press(&mut h, "Players.Row3");
    assert_eq!(top(&h), "room-players");
    h.key("Escape", "Escape");
    h.run(0.5);
    // A stage: the local player second.
    h.key("Enter", "Enter");
    h.run(0.3);
    let order = orders.borrow_mut().pop().expect("a prompt");
    // Ready, on the panel, while the stage gathers.
    room.borrow_mut().set_ready(true).unwrap();
    h.run(0.3);
    assert_eq!(super::room::player_rows(&room.borrow())[0].icon, super::room::StateIcon::Ready);
    room.borrow_mut().tick(20_000);
    let mut ids: Vec<_> = order.cpus.iter().map(|c| c.participant).collect();
    ids.insert(1, order.me);
    let first = ids[0];
    let ranking = ids
        .into_iter()
        .map(|participant| {
            vec![Finisher {
                participant,
                finish: Finish::Survived,
            }]
        })
        .collect();
    room.borrow_mut()
        .report_stage(order.stage, ranking, false)
        .unwrap();
    h.run(0.5);
    press(&mut h, "Continue");
    assert_eq!(top(&h), "select");
    // By place now: the winner, then You; the points in the pop-over.
    let winner = order
        .cpus
        .iter()
        .find(|c| c.participant == first)
        .and_then(|c| c.name.clone())
        .unwrap();
    assert_eq!(
        (said(&h, "Players0.Place"), said(&h, "Players0.Name")),
        ("1".to_string(), winner)
    );
    assert_eq!(
        (said(&h, "Players1.Place"), said(&h, "Players1.Name")),
        ("2".to_string(), "You".to_string())
    );
    assert!(there(&h, "Players1.Me") && !there(&h, "Players0.Me"));
    let says = popover_says(&mut h, 0);
    assert!(says.iter().any(|l| l.contains("12")), "{says:?}");
}

/// Past what fits (a development practice's field), the panel counts the
/// rest on a line that opens the full list.
#[test]
fn the_players_panel_counts_those_that_do_not_fit() {
    let env = env();
    let room = Rc::new(RefCell::new(RoomClient::development(0, 1, 30)));
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    let rows = super::room::player_rows(&room.borrow()).len();
    assert!(rows > 24, "{rows}");
    let shown = (0..rows)
        .filter(|k| there(&h, &format!("Players{k}.Name")))
        .count();
    assert!(shown >= 9 && shown < rows, "{shown} of {rows}");
    assert_eq!(
        h.texts()
            .iter()
            .filter(|t| **t == format!("▼ {} more", rows - shown))
            .count(),
        1,
        "{:?}",
        h.texts()
    );
    let [.., y1] = h.ui.bounds("RoomPlayers").unwrap();
    assert!(y1 <= 680.0, "{y1}");
    press(&mut h, "Players.More");
    assert_eq!(top(&h), "room-players");
}

/// A library of one Single song of `n` charts, Beginner to Challenge then
/// Edits, meters 2, 4, … (round AF's chart row).
fn many_charts(n: usize) -> SelectData {
    let difficulties = [
        Difficulty::Beginner,
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
        Difficulty::Challenge,
    ];
    let mut data = library("dance-single");
    data.songs.truncate(1);
    data.songs[0].charts = (0..n)
        .map(|k| ChartEntry {
            difficulty: *difficulties.get(k).unwrap_or(&Difficulty::Edit),
            ..chart("dance-single", k, 2 + 2 * k as u32)
        })
        .collect();
    data
}

/// The chart shown, as song select says it ("Edit 14").
fn chart_shown(env: &Env) -> String {
    env.state.borrow().chart.clone().unwrap_or_default()
}

/// Round AF ("Yes, fixed places in rooms too"): a room's row of chart
/// buttons has a place per chart, up to eight, as song select's radar
/// side has: a click on the right-most of seven chooses it and no button
/// moves; the keyboard's Left and Right and a controller's shoulders
/// change the chart one at a time as before, nothing moving either;
/// eight charts are eight buttons; past eight the row is a window of
/// eight following the chart chosen. On a phone the same.
#[test]
fn a_rooms_chart_row_keeps_a_place_per_chart() {
    use crate::nav::MenuAction;
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    // As picked: under Adaptive the chart chosen is remembered for the
    // song (round OC, its own test), which would carry from one size to
    // the next.
    {
        let mut rules = room.borrow().rules().clone();
        rules.charts = ddi_room::Charts::AsPicked;
        room.borrow_mut().save_rules(rules).unwrap();
    }
    let orders = Orders::default();
    let places = |h: &Harness| -> Vec<[f32; 4]> {
        (0..8).filter_map(|k| h.ui.bounds(&format!("Chart{k}"))).collect()
    };
    let screen = |env: &Env, data: SelectData| {
        sample::room_select(env, room.clone(), data)
            .with_room(room.clone(), shell(&room, &orders))
    };
    for size in [[1280.0, 720.0], [844.0, 390.0], [390.0, 844.0]] {
        let design = if size[0] == 1280.0 { DESIGN } else { super::COMPACT };
        let env = env();
        let mut h = Harness::new(design, size, 1.0, TextMode::Own);
        h.push(screen(&env, many_charts(7)));
        h.run(0.5);
        let before = places(&h);
        assert_eq!(before.len(), 7, "{size:?}: a place per chart");
        assert!(h.ui.bounds("Chart7").is_none());
        // Every button inside the song's side, none overlapping.
        for pair in before.windows(2) {
            assert!(pair[0][2] <= pair[1][0], "{size:?}: {pair:?}");
        }
        // The keyboard on the list (an arrow twice: a harder or an
        // easier chart, `select_navigation`): one chart at a time,
        // nothing moving.
        let twice = |h: &mut Harness, key: &str| {
            for _ in 0..2 {
                h.key(key, key);
                h.run(0.05);
            }
            h.run(0.8);
        };
        let first = chart_shown(&env);
        twice(&mut h, "ArrowRight");
        let next = chart_shown(&env);
        assert_ne!(next, first, "{size:?}");
        twice(&mut h, "ArrowLeft");
        assert_eq!(chart_shown(&env), first, "{size:?}");
        assert_eq!(places(&h), before, "{size:?}: the keyboard moved the row");
        // A controller's shoulders, the same.
        h.pad(MenuAction::Next, true);
        h.pad(MenuAction::Next, false);
        h.run(0.3);
        assert_eq!(chart_shown(&env), next, "{size:?}");
        h.pad(MenuAction::Previous, true);
        h.pad(MenuAction::Previous, false);
        h.run(0.3);
        assert_eq!(chart_shown(&env), first, "{size:?}");
        assert_eq!(places(&h), before, "{size:?}: the shoulders moved the row");
        // A click on the right-most button: its chart, nothing moving.
        h.tap(PointerKind::Mouse, "Chart6");
        h.run(0.3);
        assert_eq!(chart_shown(&env), "Edit 14", "{size:?}");
        assert_eq!(places(&h), before, "{size:?}: the click moved the row");
        assert_eq!(top(&h), "select", "{size:?}: nothing picked");
        // Each button in turn chooses its own chart.
        for k in 0..7 {
            h.tap(PointerKind::Mouse, &format!("Chart{k}"));
            h.run(0.3);
            let name = ["Beginner", "Easy", "Medium", "Hard", "Challenge"]
                .get(k)
                .unwrap_or(&"Edit");
            assert_eq!(
                chart_shown(&env),
                format!("{name} {}", 2 + 2 * k),
                "{size:?} Chart{k}"
            );
            assert_eq!(places(&h), before, "{size:?}: Chart{k} moved the row");
        }
    }
    // Eight charts, eight buttons; nine, a window of eight following the
    // chart chosen.
    let eight = env();
    let mut h = harness();
    h.push(screen(&eight, many_charts(8)));
    h.run(0.5);
    assert_eq!(places(&h).len(), 8);
    let nine = env();
    let mut h = harness();
    h.push(screen(&nine, many_charts(9)));
    h.run(0.5);
    assert_eq!(places(&h).len(), 8);
    h.tap(PointerKind::Mouse, "Chart7");
    h.run(0.3);
    assert_eq!(chart_shown(&nine), "Edit 16");
    h.pad(MenuAction::Next, true);
    h.pad(MenuAction::Next, false);
    h.run(0.3);
    assert_eq!(chart_shown(&nine), "Edit 18", "the ninth, in view");
    assert_eq!(places(&h).len(), 8);
}

/// A phone has no room for the panel beside the song and the list: the
/// host's players are one line over the list (their initials, You whole,
/// how many they are), and a tap on it opens the full list.
#[test]
fn a_phone_shows_the_players_as_a_strip_that_opens_the_list() {
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    for size in [[844.0, 390.0], [390.0, 844.0]] {
        let mut h = Harness::new(super::COMPACT, size, 1.0, TextMode::Own);
        h.push(room_select(&env, room.clone(), "dance-single", &orders));
        h.run(0.5);
        assert!(!there(&h, "Players0.Name"), "no panel on a phone");
        let [x0, y0, x1, y1] = h.ui.bounds("Players.Strip").expect("the strip");
        let [x0, y0] = h.css([x0, y0]);
        let [x1, y1] = h.css([x1, y1]);
        assert!(
            x0 >= 0.0 && y0 >= 0.0 && x1 <= size[0] && y1 <= size[1],
            "{size:?}: {x0} {y0} {x1} {y1}"
        );
        // Clear of the list under it and the status over it.
        let wheel = h.ui.visible_bounds("Wheel").expect("the list");
        let strip = h.ui.bounds("Players.Strip").unwrap();
        assert!(strip[3] <= wheel[1] + 0.5, "{strip:?} {wheel:?}");
        let texts = h.texts();
        assert!(has(&h, "You") && has(&h, "4 / 73"), "{texts:?}");
        let roster = room.borrow().rules().cpu.roster.clone();
        for spec in &roster {
            let name = spec.name.clone().unwrap();
            let initials: String = name
                .split_whitespace()
                .filter_map(|w| w.chars().next())
                .take(2)
                .collect::<String>()
                .to_uppercase();
            assert!(has(&h, &initials), "{initials}: {texts:?}");
        }
        h.tap(PointerKind::Touch, "Players.Strip");
        h.run(0.5);
        assert_eq!(top(&h), "room-players", "{size:?}");
        h.key("Escape", "Escape");
        h.run(0.5);
        assert_eq!(top(&h), "select");
    }
}

#[test]
fn the_room_fits_a_phone_and_more_holds_rules_and_players() {
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    for (size, design, compact) in [
        ([844.0, 390.0], super::COMPACT, true),
        ([1280.0, 720.0], DESIGN, false),
    ] {
        let mut h = Harness::new(design, size, 1.0, TextMode::Own);
        h.push(room_select(&env, room.clone(), "dance-single", &orders));
        h.run(0.5);
        let names: &[&str] = if compact {
            &["More", "Back"]
        } else {
            &[super::select::ROOM_SETTINGS, "More", "Back"]
        };
        for name in names {
            let [x0, y0, x1, y1] = h.ui.bounds(name).unwrap_or_else(|| panic!("{name}"));
            let [x0, y0] = h.css([x0, y0]);
            let [x1, y1] = h.css([x1, y1]);
            assert!(
                x0 >= 0.0 && y0 >= 0.0 && x1 <= size[0] && y1 <= size[1],
                "{name} {size:?}"
            );
        }
        // Controller: More opens the room's More.
        h.pad(crate::nav::MenuAction::More, true);
        h.pad(crate::nav::MenuAction::More, false);
        h.run(0.3);
        assert!(
            has(&h, "Leave room") && has(&h, "Players"),
            "{:?}",
            h.texts()
        );
        h.key("Escape", "Escape");
        h.run(0.3);
        assert_eq!(top(&h), "select");
        // The players' pop-up: the picks, then the players.
        if !compact {
            open_players(&mut h);
            assert_eq!(top(&h), "room-players");
            assert!(has(&h, "Picks") && has(&h, "You"), "{:?}", h.texts());
            h.key("Escape", "Escape");
            h.run(0.5);
            assert_eq!(top(&h), "select", "Back closes it");
            open_players(&mut h);
            h.key("Enter", "Enter");
            h.run(0.5);
            assert_eq!(top(&h), "select", "Enter closes it");
            let before = view(&env).revision;
            h.key("Enter", "Enter");
            h.run(0.5);
            assert_ne!(view(&env).phase, "lobby", "{before}");
        }
    }
}

#[test]
fn a_stages_results_go_back_to_the_room_and_never_retry() {
    use super::data::ResultsKind;
    use super::results::{ResultsActions, ResultsScreen};
    let env = env();
    let mut data = sample::results();
    data.kind = ResultsKind::Stage;
    let back = Rc::new(RefCell::new(0));
    let retried = Rc::new(RefCell::new(0));
    let (b, r) = (back.clone(), retried.clone());
    let mut h = harness();
    h.push(ResultsScreen::new(
        env.clone(),
        data,
        ResultsActions {
            retry: Some(Rc::new(move |_, _| *r.borrow_mut() += 1)),
            song_list: Some(Rc::new(move |_, _| *b.borrow_mut() += 1)),
            replay: None,
            offset: None,
            landed: None,
            standing: None,
        },
    ));
    h.run(1.0);
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "Back to room"), "{texts:?}");
    assert!(!texts.iter().any(|t| t == "Again"), "{texts:?}");
    h.key("r", "KeyR");
    h.run(0.2);
    assert_eq!(*retried.borrow(), 0, "a stage is played once");
    press(&mut h, "SongList");
    assert_eq!(*back.borrow(), 1);
}

/// An online room's host whose screen is built before the room's first
/// snapshot comes (a real server's latency: the role is not known yet, so
/// they are a follower for a moment) has their own songs to pick from
/// once it comes.
#[test]
fn an_online_rooms_host_has_their_songs_though_the_room_answers_late() {
    use crate::state::online::tests::room::{client, person, song, tick};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, ManualClock, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    let alice = Rc::new(RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    // The room's first answer (its snapshot) is a second on its way.
    server
        .borrow_mut()
        .fault(ddi_room::ParticipantId(1), ddi_room::fake::Fault::Delay(1_000));
    let ea = env();
    let orders = Orders::default();
    let uploads = Uploads::default();
    let mut data = library("dance-single");
    data.songs.insert(0, song());
    let mut ha = harness();
    ha.push(
        sample::room_select(&ea, alice.clone(), data)
            .with_room(alice.clone(), shell_with(&alice, &orders, &uploads)),
    );
    // Frames before anything came from the room: nobody's role is known.
    tick(&clock, &mut [&mut alice.borrow_mut()], 200);
    ha.run(0.3);
    assert!(!view(&ea).host, "not known as the host yet");
    // The snapshot comes: the host picks, from their own list.
    for _ in 0..4 {
        tick(&clock, &mut [&mut alice.borrow_mut()], 400);
        ha.run(0.3);
    }
    assert!(view(&ea).host);
    // The room's songs first (none yet), the host's own on My songs.
    assert_eq!(view(&ea).tab.as_deref(), Some("room"));
    assert!(says_words(&ha, "No songs in the room yet. Add songs from My songs."), "{:?}", ha.texts());
    ha.key("KeyM", "m");
    ha.run(0.3);
    assert_eq!(view(&ea).tab.as_deref(), Some("mine"));
    assert!(has(&ha, "Single Song"), "{:?}", ha.texts());
    assert!(ha.ui.actor("Wheel").is_some_and(|w| w.visible), "the list shows");
}

/// An online room over the fake room: the host's song select and the
/// member's following one; the member's Rules read only; the host's
/// resting song shown to the member (its card, then the song once read
/// from the share), the picks and players in the member's panel; the
/// link's states on the status line.
#[test]
fn an_online_room_shows_the_host_and_the_follower_and_its_link() {
    use crate::state::online::tests::room::{client, person, song, tick};
    use ddi_room::fake::{FakeServer, Fault};
    use ddi_room::{Identity, Intent, ManualClock, ParticipantId, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    server
        .borrow_mut()
        .join(Identity::new("dev:bob"), "bob", Intent::Play)
        .unwrap();
    let alice = Rc::new(RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    let bob = Rc::new(RefCell::new(client(
        &server,
        person(&server, "bob"),
        "bob",
        1_000,
    )));
    let step = |ms: u64| {
        tick(
            &clock,
            &mut [&mut alice.borrow_mut(), &mut bob.borrow_mut()],
            ms,
        )
    };
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut data = library("dance-single");
    // An imported song (a bundled one is uploaded the same since round DB).
    let mut a = song();
    a.pack = Some("Pack".into());
    data.songs.insert(0, a);
    let uploads = Uploads::default();
    let mut ha = harness();
    ha.push(
        sample::room_select(&ea, alice.clone(), data)
            .with_room(alice.clone(), shell_with(&alice, &orders, &uploads)),
    );
    let mut hb = harness();
    hb.push(
        sample::room_select(&eb, bob.clone(), SelectData::default())
            .with_room(bob.clone(), shell(&bob, &orders)),
    );
    step(400);
    step(400);
    ha.run(0.3);
    hb.run(0.3);
    // Both open on song select, no settings by themselves. From their
    // button (Settings → This room, round ST3), Bob reads the rules and
    // changes nothing; Alice's are hers to change.
    use super::options_room::testing;
    assert_eq!((top(&ha), top(&hb)), ("select".into(), "select".into()));
    assert!(!view(&ea).attacks_offered);
    settings(&mut hb);
    assert_eq!(testing::value(&mut hb, &eb, "room.difficulty"), "Normal", "a member reads them");
    testing::step(&mut hb, &eb, "room.difficulty", 1);
    assert_eq!(testing::value(&mut hb, &eb, "room.difficulty"), "Normal", "and changes nothing");
    assert!(!testing::has(&eb, super::options_room::APPLY));
    hb.key("Escape", "Escape");
    hb.run(0.5);
    settings(&mut ha);
    // An online room's rules: DDI's difficulty and Boos are the host's to
    // set, through the room; Attacks are not offered where they would do
    // nothing yet (no ledger from the members' reports, no shocks
    // delivered to their plays), said plainly.
    assert_eq!(
        testing::value(&mut ha, &ea, "room.attacks"),
        "Off · not in online rooms yet"
    );
    testing::step(&mut ha, &ea, "room.difficulty", 1);
    testing::step(&mut ha, &ea, "room.boos", 1);
    testing::press(&mut ha, &ea, super::options_room::APPLY, 1);
    ha.key("Escape", "Escape");
    step(200);
    step(200);
    ha.run(0.3);
    hb.run(0.3);
    for v in [view(&ea), view(&eb)] {
        assert_eq!((v.difficulty.as_str(), v.boos, v.attacks), ("hard", true, false));
    }
    settings(&mut ha);
    testing::step(&mut ha, &ea, "room.difficulty", -1);
    testing::step(&mut ha, &ea, "room.boos", -1);
    testing::press(&mut ha, &ea, super::options_room::APPLY, 1);
    ha.key("Escape", "Escape");
    step(200);
    step(200);
    ha.run(0.3);
    hb.run(0.3);
    assert_eq!(view(&eb).difficulty, "normal");
    assert_eq!((top(&ha), top(&hb)), ("select".into(), "select".into()));
    let (a, b) = (view(&ea), view(&eb));
    let online = a.online.as_ref().unwrap();
    assert_eq!(
        (online.link.as_str(), online.role.as_str()),
        ("connected", "owner")
    );
    assert!(a.host && !b.host);
    assert_eq!(b.status, "alice is choosing the first song.");
    assert!(online.can_invite && online.can_rotate);
    assert!(!b.online.as_ref().unwrap().can_invite);
    assert!(has(&ha, "AFTER HOURS"), "{:?}", ha.texts());
    // Bob's players beside the list (the host's role); the room's list
    // empty, said to each as they may act on it (revision 17).
    assert_eq!(row_marks(&hb, "alice"), Some(vec!["Host", "Picking"]), "{:?}", hb.texts());
    assert!(says_words(&hb, "The host hasn't added any songs yet."), "{:?}", hb.texts());
    assert!(says_words(&ha, "No songs in the room yet. Add songs from My songs."));
    assert!(view(&ea).may_add && !view(&eb).may_add);
    // Alice adds her first song from My songs: Enter only adds it.
    ha.key("KeyM", "m");
    ha.run(0.3);
    assert_eq!(view(&ea).tab.as_deref(), Some("mine"));
    assert!(ea.state.borrow().hints.iter().any(|h| h.contains("Add to the room")));
    ha.key("Enter", "Enter");
    ha.run(0.1);
    step(400);
    step(400);
    ha.run(0.3);
    hb.run(0.3);
    assert_eq!(view(&eb).phase, "lobby", "nothing picked");
    let songs = view(&eb).songs;
    assert_eq!(songs.len(), 1);
    assert_eq!((songs[0].title.as_str(), songs[0].state.as_str(), songs[0].by.as_str()), ("A", "uploading", "alice"));
    assert!(has(&hb, "Uploading · Added by alice") || hb.texts().iter().any(|t| t.contains("Uploading")), "{:?}", hb.texts());
    assert!(ea.state.borrow().hints.iter().any(|h| h.contains("In the room")));
    // Its upload (the shell's), finished as the server does.
    let job = uploads.borrow_mut().pop().expect("the song's upload");
    let entry = job.entry.expect("an entry's");
    server
        .borrow_mut()
        .authority(ddi_room::Command::SetSongContent {
            song: entry,
            status: ddi_room::ContentStatus::Available,
            share: Some("abc12345".into()),
            charts: None,
        })
        .unwrap();
    alice
        .borrow_mut()
        .song_upload_finished(entry, Ok("abc12345".into()));
    step(400);
    hb.run(0.3);
    step(400);
    hb.run(0.3);
    let songs = view(&eb).songs;
    assert_eq!((songs[0].state.as_str(), songs[0].share.as_deref()), ("not_loaded", Some("abc12345")));
    assert!(has(&hb, "A"), "{:?}", hb.texts());
    // Bob's My songs: his own library, nothing to add.
    hb.key("KeyM", "m");
    hb.run(0.3);
    assert_eq!(view(&eb).tab.as_deref(), Some("mine"));
    assert!(!eb.state.borrow().hints.iter().any(|h| h.contains("Add to the room")));
    hb.key("KeyM", "m");
    hb.run(0.3);
    // Bob's Enter picks nothing.
    hb.key("Enter", "Enter");
    hb.run(0.3);
    assert_eq!(view(&eb).phase, "lobby");
    // Bob's socket drops: his row says Reconnecting to Alice.
    server.borrow_mut().drop_socket(ParticipantId(2));
    step(100);
    hb.run(0.3);
    assert_eq!(view(&eb).status, "Connection lost. Reconnecting…");
    open_players(&mut ha);
    assert!(has(&ha, "Reconnecting"), "{:?}", ha.texts());
    press(&mut ha, "Close");
    step(1_000);
    hb.run(0.3);
    assert_eq!(view(&eb).online.unwrap().link, "connected");
    // 4401: Sign in again, offered in More.
    // The session gone (feedback round AA: a 4401 alone asks for a
    // ticket first, and only a refused one ends the link).
    server
        .borrow_mut()
        .sign_out(&ddi_room::Identity::new("dev:alice"));
    server.borrow_mut().fault(
        ParticipantId(1),
        Fault::Close(ddi_room::online::close::SIGN_IN_AGAIN),
    );
    step(100);
    ha.run(0.3);
    assert_eq!(
        view(&ea).status,
        "Your sign-in ended. Sign in again to return to the room."
    );
    press(&mut ha, "More");
    assert!(has(&ha, "Sign in again"), "{:?}", ha.texts());
}

/// The players panel's lines in an online room, each state in words: the
/// host's role, watching, not ready, ready, loading, why a song did not
/// load, reconnecting, playing and sitting out; the follower's song select
/// shows the same panel beside the song, and the picks in the list's
/// place.
#[test]
fn the_panels_lines_say_what_each_player_is_doing() {
    use super::room::{PlayerRow, Tone, player_rows};
    use crate::state::online::tests::room::{client, person, song, tick, upload};
    use crate::state::room::LoadProblem;
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, ParticipantId, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    for (who, intent) in [
        ("bob", Intent::Play),
        ("carol", Intent::Play),
        ("dave", Intent::Watch),
    ] {
        server
            .borrow_mut()
            .join(Identity::new(format!("dev:{who}")), who, intent)
            .unwrap();
    }
    let alice = Rc::new(RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    let bob = Rc::new(RefCell::new(client(
        &server,
        person(&server, "bob"),
        "bob",
        1_000,
    )));
    let mut carol = client(&server, person(&server, "carol"), "carol", 1_000);
    let mut dave = client(&server, person(&server, "dave"), "dave", 1_000);
    let mut step = |carol: &mut RoomClient, ms: u64| {
        tick(
            &clock,
            &mut [
                &mut alice.borrow_mut(),
                &mut bob.borrow_mut(),
                carol,
                &mut dave,
            ],
            ms,
        )
    };
    step(&mut carol, 400);
    step(&mut carol, 400);
    let row = |room: &SharedRoom, name: &str| -> PlayerRow {
        player_rows(&room.borrow())
            .into_iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("no row {name}"))
    };
    let says = |room: &SharedRoom, name: &str| {
        let p = row(room, name);
        (p.status, p.tone)
    };
    // Before a pick: the host's role, the one watching.
    let host = row(&bob, "alice");
    assert_eq!(
        (host.role.as_str(), host.status.as_str()),
        ("Host · Picking", "")
    );
    // Alice's own row: her signed-in name with the "You" badge.
    let mine = row(&alice, "alice");
    assert!(mine.me && mine.badge);
    assert!(!row(&bob, "alice").badge);
    assert_eq!(says(&alice, "dave"), ("Watching".into(), Tone::Plain));
    assert_eq!(row(&alice, "bob").place, None);
    // The pick: its song shared, then everyone prepares it.
    let s = song();
    alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
    step(&mut carol, 400);
    upload(&server, &mut alice.borrow_mut(), "abc12345");
    step(&mut carol, 400);
    // Not loaded yet: Loading (`hosted-deadline-v2`: everyone sees who
    // is loading).
    assert_eq!(says(&alice, "bob"), ("Loading".into(), Tone::Plain));
    let a = alice.borrow_mut().take_load_jobs();
    alice.borrow_mut().finish_load(&a[0], Ok(()));
    alice.borrow_mut().set_ready(true).unwrap();
    // Bob is ready and still loading; Carol's download failed.
    let b = bob.borrow_mut().take_load_jobs();
    bob.borrow_mut().set_ready(true).unwrap();
    // (Round P1b: a failed download is tried again twice by itself, the
    // room hearing "retrying" meanwhile, round AC; the third failure is
    // reported.)
    for (i, wait) in crate::state::room::LOAD_RETRY_V0_MS
        .into_iter()
        .chain([400])
        .enumerate()
    {
        let c = carol.take_load_jobs();
        carol.finish_shared_load(&c[0], Err(LoadProblem::Download));
        if i < 2 {
            step(&mut carol, 400);
            assert_eq!(says(&alice, "carol"), ("Retrying download".into(), Tone::Plain));
        }
        step(&mut carol, wait);
    }
    assert_eq!(says(&bob, "alice"), ("Ready".into(), Tone::Good));
    assert_eq!(says(&alice, "bob"), ("Loading".into(), Tone::Plain));
    assert_eq!(
        says(&alice, "carol"),
        ("Download failed".into(), Tone::Failed)
    );
    // The same panel for the host and the follower, beside the song; the
    // follower's list's place holds the picks.
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    alice.borrow_mut().set_rules_seen(true);
    bob.borrow_mut().set_rules_seen(true);
    let mut data = library("dance-single");
    data.songs.insert(0, s.clone());
    let mut ha = harness();
    ha.push(
        sample::room_select(&ea, alice.clone(), data)
            .with_room(alice.clone(), shell(&alice, &orders)),
    );
    let mut hb = harness();
    hb.push(
        sample::room_select(&eb, bob.clone(), SelectData::default())
            .with_room(bob.clone(), shell(&bob, &orders)),
    );
    ha.run(0.4);
    hb.run(0.4);
    // Each one's own row: their name with the "You" badge (alice's the
    // first line, bob's the second).
    for (h, first, other, state, at, own) in [
        (&mut ha, "alice", "bob", "Loading", 1, 0),
        (&mut hb, "alice", "bob", "Ready", 0, 1),
    ] {
        // Dave watches: three of them play (fix round G1, ui-screens-4).
        assert_eq!(said(h, "Players.Count"), "3 / 73");
        assert_eq!(said(h, "Players0.Name"), first);
        // The host's marks (a house, the note), the words in the row's
        // pop-over (round SLB).
        assert_eq!(row_marks(h, first), Some(vec!["Host", "Picking"]));
        let says = popover_says(h, 0);
        assert!(says.iter().any(|l| l.starts_with("Host · Picking")), "{says:?}");
        assert_eq!(said(h, "Players1.Name"), other);
        assert!(popover_says(h, at).contains(&state.to_string()), "{state}");
        assert_eq!(said(h, &format!("Players{own}.Name.BadgeText")), "You");
        super::test_kit::assert_badge_on_line(h, None, &format!("Players{own}.Name"), 13.0);
        assert!(!there(h, &format!("Players{}.Name.Badge", 1 - own)));
        assert!(popover_says(h, 2).contains(&"Download failed".to_string()));
        assert!(popover_says(h, 3).iter().any(|l| l.contains("Watching")));
    }
    assert_eq!(ha.ui.bounds("RoomPlayers"), hb.ui.bounds("RoomPlayers"));
    assert_eq!(
        hb.texts().iter().filter(|t| *t == "Players").count(),
        1,
        "the panel's heading (no button since follow-up round F): {:?}",
        hb.texts()
    );
    // Bob's socket drops: reconnecting, his line dimmed.
    server.borrow_mut().drop_socket(ParticipantId(2));
    step(&mut carol, 100);
    assert_eq!(says(&alice, "bob"), ("Reconnecting".into(), Tone::Away));
    step(&mut carol, 2_000);
    bob.borrow_mut().finish_shared_load(
        &b[0],
        Ok(crate::state::room::Picked {
            song: crate::screens::data::SongEntry {
                id: "shared:abc12345:0".into(),
                ..s.clone()
            },
            chart: s.charts[0].clone(),
        }),
    );
    // The deadline starts the stage with the two ready: playing; Carol
    // sits it out.
    step(&mut carol, 30_000);
    step(&mut carol, 4_000);
    assert_eq!(says(&alice, "bob"), ("Playing".into(), Tone::Plain));
    // (With why: her song did not load.)
    assert_eq!(
        says(&alice, "carol"),
        ("Sat out: load failed".into(), Tone::Plain)
    );
}

/// Feedback round N1: the room's order of a player's states for a stage,
/// the same in the row's state and the panel's line: nothing before a
/// pick; Waiting for song once it is picked and until their device says it
/// is loading (never "Not ready" there); Loading; Not ready once loaded;
/// Ready; then Playing, or that they sit it out and why.
#[test]
fn a_players_states_go_in_the_rooms_order() {
    use crate::screens::room::{player_rows, status};
    use crate::state::online::tests::room::{client, person, song, tick, upload};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    for who in ["bob", "carol"] {
        server
            .borrow_mut()
            .join(Identity::new(format!("dev:{who}")), who, Intent::Play)
            .unwrap();
    }
    let mut alice = client(&server, person(&server, "alice"), "alice", 1_000);
    let mut bob = client(&server, person(&server, "bob"), "bob", 1_000);
    let mut carol = client(&server, person(&server, "carol"), "carol", 1_000);
    macro_rules! step {
        ($ms:expr) => {
            tick(&clock, &mut [&mut alice, &mut bob, &mut carol], $ms)
        };
    }
    step!(400);
    step!(400);
    // Bob's row as Alice's lists have it: the row's state and the panel's
    // line.
    let says = |room: &RoomClient, name: &str| {
        let p = player_rows(room)
            .into_iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("no row {name}"));
        (p.state, p.status)
    };
    let both = |word: &str| (word.to_string(), word.to_string());
    // 1. Nothing picked: nothing said of readiness.
    assert_eq!(says(&alice, "bob"), both(""));
    // 2. Picked, the song on its way to the room: waiting for it.
    let s = song();
    alice.pick(&s, &s.charts[0]).unwrap();
    step!(400);
    assert!(alice.state().content_pending(alice.stages()[0].id));
    assert_eq!(says(&alice, "bob"), both("Waiting for song"));
    assert_eq!(says(&bob, "carol"), both("Waiting for song"));
    // 3. There, and their devices say they load it.
    upload(&server, &mut alice, "abc12345");
    step!(400);
    assert_eq!(says(&alice, "bob"), both("Loading"));
    // 4. Loaded: the Ready screen is theirs to press.
    for j in alice.take_load_jobs() {
        alice.finish_load(&j, Ok(()));
    }
    for j in bob.take_load_jobs() {
        bob.finish_shared_load(&j, Ok(crate::state::online::tests::room::shared_pick(&s)));
    }
    let slow = carol.take_load_jobs();
    step!(400);
    assert_eq!(says(&alice, "bob"), both("Not ready"));
    assert_eq!(says(&alice, "carol"), both("Loading"));
    // 5. Ready.
    bob.set_ready(true).unwrap();
    alice.set_ready(true).unwrap();
    step!(400);
    assert_eq!(says(&alice, "bob"), both("Ready"));
    // 6. The stage starts without Carol, still loading: said with why, in
    // the lists and on her own status line.
    step!(60_000);
    step!(30_000);
    step!(4_000);
    assert_eq!(says(&alice, "bob"), both("Playing"));
    assert_eq!(says(&alice, "carol"), both("Sat out: loading"));
    assert_eq!(
        String::from(status(&carol)),
        "Stage 1's song was still loading here when it started. You play the next one."
    );
    drop(slow);
}

/// M7d: a bot (`bot:<name>`) is a person's seat labeled Bot wherever the
/// players are listed (the room's panel and Players, the prompt's rows,
/// which share `player_rows`; the standings; an invite's host), and in the
/// debug state.
#[test]
fn bots_are_labeled_wherever_players_are_listed() {
    use crate::state::online::tests::room::{client, person, tick};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    server
        .borrow_mut()
        .join(Identity::bot("lumen-kite"), "Lumen Kite", Intent::Play)
        .unwrap();
    let alice = Rc::new(RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    let ea = env();
    let orders = Orders::default();
    let mut ha = harness();
    ha.push(
        sample::room_select(&ea, alice.clone(), library("dance-single"))
            .with_room(alice.clone(), shell(&alice, &orders)),
    );
    tick(&clock, &mut [&mut alice.borrow_mut()], 400);
    tick(&clock, &mut [&mut alice.borrow_mut()], 400);
    ha.run(0.3);
    assert_eq!(top(&ha), "select", "no Rules by themselves");
    ha.run(0.3);
    let a = view(&ea);
    let bot = a
        .members
        .iter()
        .find(|m| m.name == "Lumen Kite")
        .expect("the bot in the debug state");
    assert!(bot.bot && !bot.cpu && !bot.admin, "{bot:?}");
    assert!(!a.members.iter().find(|m| m.name == "alice").unwrap().bot);
    let rows = super::room::player_rows(&alice.borrow());
    assert!(
        rows.iter().any(|r| r.name == "Lumen Kite (Bot)" && !r.cpu),
        "{:?}",
        rows.iter().map(|r| &r.name).collect::<Vec<_>>()
    );
    let member = alice
        .borrow()
        .state()
        .member_by_identity(&Identity::bot("lumen-kite"))
        .cloned()
        .unwrap();
    assert_eq!(super::room::person_name(&member), "Lumen Kite (Bot)");
    assert_eq!(super::room::shown_name("Alice", false), "Alice");
    assert_eq!(
        String::from(ddi_l10n::msg::room::invite_host(super::room::shown_name(
            "Lumen Kite",
            true
        ))),
        "Hosted by Lumen Kite (Bot)"
    );
}

/// Match points show as the language writes a number, the room keeping
/// the exact fraction: a tied place's share is 1.5, not "3/2".
#[test]
fn points_show_as_decimals() {
    use super::room::points_text;
    use ddi_room::Points;
    assert_eq!(points_text(Points::ratio(3, 2)).as_str(), "1.5");
    assert_eq!(points_text(Points::ratio(28, 3)).as_str(), "9.33");
    assert_eq!(points_text(Points::whole(12)).as_str(), "12");
    assert_eq!(points_text(Points::ZERO).as_str(), "0");
}

/// An online room over the fake room with alice (its owner), bob and
/// carol in it, each with a client; bob a co-host where `co_host`.
pub(super) struct Three {
    pub(super) clock: ddi_room::ManualClock,
    pub(super) server: ddi_room::fake::SharedFake,
    pub(super) alice: SharedRoom,
    pub(super) bob: SharedRoom,
    pub(super) carol: SharedRoom,
}

impl Three {
    pub(super) fn new(co_host: bool) -> Three {
        Three::over(|_| {}, co_host)
    }

    /// [`Three::new`] over the room's state as `change` leaves it.
    pub(super) fn over(change: impl FnOnce(&mut ddi_room::RoomState), co_host: bool) -> Three {
        use crate::state::online::tests::room::{client, person};
        use ddi_room::fake::FakeServer;
        use ddi_room::{Command, Connection, Identity, Intent, ParticipantId, RoomPolicy};
        let clock = ddi_room::ManualClock::new(1_000);
        let mut state = ddi_room::RoomState::new(
            ddi_room::RoomId::new("Room000001"),
            Identity::new("dev:alice"),
            "alice".into(),
            RoomPolicy::default(),
            ddi_room::MatchRules::hosted(),
            ddi_room::ContentSource::Shared,
        );
        change(&mut state);
        let mut fake = FakeServer::with_state(state, clock.clone());
        fake.authority(Command::SetConnection {
            participant: ParticipantId(1),
            connection: Connection::Joining,
        })
        .unwrap();
        let server = fake.shared();
        for who in ["bob", "carol"] {
            server
                .borrow_mut()
                .join(Identity::new(format!("dev:{who}")), who, Intent::Play)
                .unwrap();
        }
        if co_host {
            server
                .borrow_mut()
                .authority(Command::SetCoHost {
                    participant: ParticipantId(2),
                    on: true,
                })
                .unwrap();
        }
        let room = |who: &'static str| {
            Rc::new(RefCell::new(client(
                &server,
                person(&server, who),
                who,
                1_000,
            )))
        };
        let (alice, bob, carol) = (room("alice"), room("bob"), room("carol"));
        Three {
            clock,
            server,
            alice,
            bob,
            carol,
        }
    }

    /// Time passes for the three clients.
    pub(super) fn step(&self, ms: u64) {
        crate::state::online::tests::room::tick(
            &self.clock,
            &mut [
                &mut self.alice.borrow_mut(),
                &mut self.bob.borrow_mut(),
                &mut self.carol.borrow_mut(),
            ],
            ms,
        );
    }

    /// Time passes and every screen runs.
    pub(super) fn settle(&self, ms: u64, screens: &mut [&mut Harness]) {
        self.step(ms);
        for h in screens.iter_mut() {
            h.run(0.3);
        }
        self.step(200);
        for h in screens.iter_mut() {
            h.run(0.3);
        }
    }
}

/// Round TU (a draft for the maintainer's approval): an online room's list
/// says under its status line what its songs are; on My songs, to whoever
/// may add, what adding does and the condition; the terms of use's button
/// at the tabs' row's end opens their page in the press. Neither moves the
/// list when the tab changes.
#[test]
fn an_online_rooms_list_says_what_uploading_does() {
    let t = Three::new(false);
    let orders = Orders::default();
    let (ea, eb) = (env(), env());
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb]);
    ha.run(2.0);
    hb.run(2.0);
    let room = "The room's songs are uploaded by whoever added them, and deleted when the room ends.";
    let upload = "Songs you add are uploaded so this room can play them, and deleted when it ends. \
        Add only songs you may share.";
    assert!(says_words(&ha, room), "{:?}", ha.texts());
    let wheel = ha.ui.bounds("Wheel").expect("the list");
    // Alice may add: My songs says what adding does.
    ha.key("KeyM", "m");
    ha.run(0.5);
    assert_eq!(view(&ea).tab.as_deref(), Some("mine"));
    assert!(says_words(&ha, upload), "{:?}", ha.texts());
    assert!(!says_words(&ha, room));
    assert_eq!(ha.ui.bounds("Wheel"), Some(wheel), "the list stays put");
    let r = ha.tap(PointerKind::Mouse, super::select::TERMS_NAME);
    assert!(r.contains(&crate::UiRequest::OpenUrl("terms.html".into())), "{r:?}");
    // Bob may not add: his own songs, and what the room's are.
    hb.key("KeyM", "m");
    hb.run(0.5);
    assert_eq!(view(&eb).tab.as_deref(), Some("mine"));
    assert!(says_words(&hb, room), "{:?}", hb.texts());
    assert!(!says_words(&hb, upload));
}

/// A library of `titles`, each a Single song with a chart of its own
/// digest.
pub(super) fn songs_of(titles: &[&str]) -> SelectData {
    SelectData {
        styles: sample::styles(),
        songs: titles
            .iter()
            .enumerate()
            .map(|(i, title)| SongEntry {
                id: title.to_lowercase().replace(' ', "-"),
                title: (*title).into(),
                artist: "Artist".into(),
                bpm_text: "150".into(),
                length: 120.0,
                charts: vec![ChartEntry {
                    // (Each title its own: the room's list tells songs
                    // apart by their charts' digests.)
                    digest: Some(ddi_chart::ChartDigest(
                        0x5000
                            + title.bytes().map(u128::from).sum::<u128>() * 16
                            + i as u128,
                    )),
                    ..chart("dance-single", 0, 9)
                }],
                ..SongEntry::default()
            })
            .collect(),
        style: Some("dance-single".into()),
        ..SelectData::default()
    }
}

/// The room's song select of `room` over `data`, on a harness of its own.
pub(super) fn online_select(env: &Env, room: &SharedRoom, data: SelectData, orders: &Orders) -> Harness {
    let mut h = harness();
    h.push(
        sample::room_select(env, room.clone(), data).with_room(room.clone(), shell(room, orders)),
    );
    h
}

fn list_shows(h: &Harness) -> bool {
    h.ui.actor("Wheel").is_some_and(|w| w.visible)
}

/// Songs `titles` (as [`songs_of`] makes them) in the fake room's list
/// (revision 17), added by participant `by` and uploaded.
pub(super) fn listed(t: &Three, titles: &[&str], by: u64) {
    let songs = songs_of(titles).songs;
    t.server.borrow_mut().rewrite(|s| {
        let list = std::sync::Arc::make_mut(&mut s.songs);
        for (i, song) in songs.iter().enumerate() {
            let new = crate::state::room::new_song(song).expect("digests");
            let id = ddi_room::RoomSongId(list.next.max(1));
            list.next = id.0 + 1;
            list.entries.push(ddi_room::RoomSong {
                id,
                key: new.key,
                card: new.card,
                charts: new.charts,
                by: ddi_room::ParticipantId(by),
                added_at: s.revision,
                status: ddi_room::ContentStatus::Available,
                share: Some(format!("share{i:03}")),
                bundled: false,
            });
        }
    });
}

/// Round RL3 (revision 21): Who can add songs, a room setting (This
/// room's since round ST3, Host options' before), what it means said for
/// it; a member's My songs under each value: browsing only under Hosts,
/// a host's under Everyone (Enter adds, the status line counts their songs
/// against their half), their own row saying Added by you with Remove in
/// More; turned back to Hosts, browsing only again and the song kept.
#[test]
fn who_can_add_songs_in_this_room_and_a_members_my_songs() {
    let t = Three::new(false);
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One", "Bravo Two"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb]);
    let adds_here = |e: &Env| e.state.borrow().hints.iter().any(|h| h.contains("Add to the room"));
    // Bob's My songs under Hosts: his library to browse, nothing to add.
    hb.key("KeyM", "m");
    hb.run(0.3);
    assert_eq!(view(&eb).tab.as_deref(), Some("mine"));
    assert_eq!(view(&eb).who_adds, "hosts");
    assert!(!view(&eb).may_add && !adds_here(&eb));
    // Alice's This room (round ST3; Host options before): the card at
    // Hosts, what it means said for it.
    use super::options_room::testing;
    settings(&mut ha);
    testing::card(&mut ha, &ea, "room.who_adds");
    assert_eq!(ea.state.borrow().option, "Who can add songs");
    assert_eq!(testing::value(&mut ha, &ea, "room.who_adds"), "Hosts");
    assert!(says_words(&ha, "Only hosts and co-hosts add songs, and they may fill the whole list."), "{:?}", ha.texts());
    testing::step(&mut ha, &ea, "room.who_adds", 1);
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert_eq!(testing::value(&mut ha, &ea, "room.who_adds"), "Everyone");
    assert!(says_words(&ha, "anyone else may add up to 50 songs and remove their own."), "{:?}", ha.texts());
    ha.key("Escape", "Escape");
    ha.run(0.6);
    // Bob's My songs reads as a host's: Enter adds, his count said.
    assert_eq!(view(&eb).who_adds, "everyone");
    assert!(view(&eb).may_add && adds_here(&eb));
    assert_eq!(view(&eb).my_songs, Some([0, 50]));
    assert!(says_words(&hb, "You've added 0 of the 50 songs you can add."), "{:?}", hb.texts());
    hb.key("Enter", "Enter");
    hb.run(0.1);
    t.settle(400, &mut [&mut ha, &mut hb]);
    let songs = view(&ea).songs;
    assert_eq!(songs.len(), 1);
    assert_eq!((songs[0].title.as_str(), songs[0].by.as_str()), ("Bravo One", "bob"));
    assert_eq!(view(&eb).my_songs, Some([1, 50]));
    assert!(eb.state.borrow().hints.iter().any(|h| h.contains("In the room")));
    // His row on Room songs: Added by you, Remove in More.
    hb.key("KeyM", "m");
    hb.run(0.3);
    assert!(hb.texts().iter().any(|t| t.contains("Added by you")), "{:?}", hb.texts());
    let entry = t.bob.borrow().room_songs()[0].id;
    assert!(t.bob.borrow().may_remove(entry));
    // Back to Hosts: his song stays; his My songs is browsing only.
    settings(&mut ha);
    testing::step(&mut ha, &ea, "room.who_adds", -1);
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert_eq!(testing::value(&mut ha, &ea, "room.who_adds"), "Hosts");
    ha.key("Escape", "Escape");
    ha.run(0.6);
    assert_eq!(view(&eb).songs.len(), 1);
    hb.key("KeyM", "m");
    hb.run(0.3);
    assert!(!view(&eb).may_add && !adds_here(&eb));
    assert!(t.bob.borrow().may_remove(entry), "his own still");
}

/// Round DB: a Room songs row shows the player's best grade (with its
/// lamp) or NEW where the listed song is in their library, matched by its
/// content, exactly as their library's row does; nothing where they lack
/// it (a song not here yet). The history read after the screen showed
/// (the shell's data sent again) fills the rows' bests, and the tab stays
/// the room's list.
#[test]
fn a_room_row_shows_the_players_best_or_new_where_their_library_has_it() {
    use super::data::Best;
    use super::select::{FEED, Feed, SharedFeed};
    let t = Three::new(false);
    listed(&t, &["Alpha One", "Bravo One", "Charlie One"], 1);
    t.step(400);
    // Bob's library has Alpha (played, a best on its chart) and Bravo
    // (never played); not Charlie.
    let mut mine = songs_of(&["Alpha One", "Bravo One"]);
    mine.songs[0].played = true;
    mine.songs[0].charts[0].best = Some(Best {
        grade: "AA".into(),
        lamp: "FullCombo".into(),
        plays: 1,
        ..Best::default()
    });
    let orders = Orders::default();
    let env = env();
    let screen = sample::room_select(&env, t.bob.clone(), mine.clone()).with_room(t.bob.clone(), shell(&t.bob, &orders));
    let (data, _) = screen.room_songs_data();
    let row = |title: &str| data.songs.iter().find(|s| s.title == title).cloned().unwrap();
    let alpha = row("Alpha One");
    assert_eq!(alpha.charts[0].best.as_ref().map(|b| b.grade.as_str()), Some("AA"));
    assert!(!alpha.is_new());
    assert!(row("Bravo One").is_new(), "never played: NEW");
    let charlie = row("Charlie One");
    assert!(charlie.away() && !charlie.is_new() && charlie.charts.iter().all(|c| c.best.is_none()));
    // A song this device has only from the room (downloaded ahead): no
    // best, never NEW.
    let ahead = SongEntry {
        room_only: true,
        ..row("Bravo One")
    };
    assert!(!ahead.is_new());
    // Bravo played later: the shell's data sent again while Room songs
    // shows.
    let feed: SharedFeed = Rc::new(RefCell::new(Feed::default()));
    let mut h = harness();
    h.push(
        sample::room_select(&env, t.bob.clone(), songs_of(&["Alpha One", "Bravo One"]))
            .with_room(t.bob.clone(), shell(&t.bob, &orders))
            .with_shell(Rc::new(|_, _| {}), feed.clone()),
    );
    t.settle(400, &mut [&mut h]);
    assert_eq!(env.state.borrow().items, 3, "the room's three songs");
    let mut later = songs_of(&["Alpha One", "Bravo One"]);
    later.songs[1].played = true;
    later.songs[1].charts[0].best = Some(Best {
        grade: "A".into(),
        lamp: "Clear".into(),
        plays: 1,
        ..Best::default()
    });
    feed.borrow_mut().data = Some(later);
    h.ui.broadcast(crate::Message::new(FEED));
    t.settle(400, &mut [&mut h]);
    assert_eq!(env.state.borrow().items, 3, "still the room's list, not the library");
    let bob = t.bob.borrow();
    let bravo = bob.room_songs().iter().find(|e| e.card.title == "Bravo One").unwrap().clone();
    assert_eq!(
        bob.library_song(&bravo).and_then(|s| s.charts[0].best.as_ref()).map(|b| b.grade.as_str()),
        Some("A")
    );
}

/// Round DB (item 9): the announcer's first-time notice ("An announcer
/// now speaks in plays…") sits on the room's song select where it does in
/// singleplayer, the wide layout's and a phone's both ways up, and covers
/// nothing of the room's (its song side, its tabs, its status line, a
/// phone's players strip) nor is covered by them. (The defect reported
/// from round TW3's picture did not reproduce: the notice was where
/// singleplayer has it there too, under the Players pop-up; this keeps it
/// so.)
#[test]
fn the_announcer_notice_sits_in_a_room_where_singleplayer_has_it() {
    use super::data::Notice;
    // (Bounds as `[left, top, right, bottom]`.)
    let overlap = |a: [f32; 4], b: [f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let t = Three::new(false);
    listed(&t, &["Alpha One", "Bravo One"], 1);
    t.step(400);
    let with_notice = || {
        let mut d = songs_of(&["Alpha One", "Bravo One"]);
        d.notices = vec![Notice::announcer_on()];
        d
    };
    let orders = Orders::default();
    for size in [[1280.0, 720.0], [844.0, 390.0], [390.0, 844.0]] {
        let design = if size[0] == 1280.0 { DESIGN } else { super::COMPACT };
        let solo = {
            let env = env();
            let mut h = Harness::new(design, size, 1.0, TextMode::Own);
            h.push(super::select::SelectScreen::new(
                env,
                with_notice(),
                Some("alpha-one"),
                Rc::new(|_, _, _, _| {}),
                Rc::new(|_, _| {}),
            ));
            h.run(0.8);
            h.ui.bounds("Notice").expect("solo's notice")
        };
        let env = env();
        let mut h = Harness::new(design, size, 1.0, TextMode::Own);
        h.push(sample::room_select(&env, t.bob.clone(), with_notice()).with_room(t.bob.clone(), shell(&t.bob, &orders)));
        t.settle(400, &mut [&mut h]);
        let notice = h.ui.bounds("Notice").expect("the room's notice");
        assert_eq!(notice[..2], solo[..2], "{size:?}: where singleplayer has it");
        let link = h.ui.bounds("Notice.Link0").expect("its link");
        // (The song side's frame reaches a little above its title, under
        // the link's box, in singleplayer as here: its parts are checked.)
        let mut others = Vec::new();
        for name in [
            "Room.Tab.Room",
            "Room.Tab.Mine",
            "Room.Status",
            "Players.More",
            "Chart0",
            "Wheel",
        ] {
            others.push((name, h.ui.bounds(name)));
        }
        others.push(("Title", h.ui.bounds_of("Info", "Title")));
        others.push(("Cover", h.ui.bounds_of("Info", "Cover")));
        assert!(
            ["Chart0", "Room.Tab.Room", "Room.Status", if design == DESIGN { "Title" } else { "Wheel" }]
                .iter()
                .all(|want| others.iter().any(|(n, b)| n == want && b.is_some())),
            "{size:?}: the song side, the tabs and the status line show: {others:?}"
        );
        for (name, b) in others {
            let Some(b) = b else { continue };
            for (part, r) in [("text", notice), ("link", link)] {
                assert!(!overlap(r, b), "{size:?}: the notice's {part} {r:?} over {name} {b:?}");
            }
        }
    }
}

/// One picker at a time (2026-11-12). The owner picks and everyone else
/// follows their resting song, the co-host included, who alone has Pick
/// songs (the header's button, the footer's T). The co-host takes the
/// pick: their own list comes back and their resting song is the room's;
/// the owner follows it, with the same action, and takes the pick back
/// with T: their list is as they left it (the song, the search). The
/// status line names who chooses and the players' rows mark them; a
/// member has no action.
#[test]
fn a_co_host_takes_the_pick_over_and_the_owner_takes_it_back() {
    let t = Three::new(true);
    let (ea, eb, ec) = (env(), env(), env());
    let orders = Orders::default();
    let mut ha = online_select(
        &ea,
        &t.alice,
        songs_of(&["Alpha One", "Alpha Two", "Alpha Three"]),
        &orders,
    );
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One", "Bravo Two"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    listed(&t, &["Alpha One", "Alpha Two", "Alpha Three"], 1);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    // The owner picks; everyone browses the room's songs (revision 17).
    let (a, b, c) = (view(&ea), view(&eb), view(&ec));
    assert!(a.host && !b.host && !c.host);
    assert_eq!((a.picker, b.picker, c.picker), (Some(1), Some(1), Some(1)));
    assert!(!a.can_take_pick && b.can_take_pick && !c.can_take_pick);
    assert!(list_shows(&ha) && list_shows(&hb) && list_shows(&hc));
    assert!(has(&ha, "Alpha One") && has(&hb, "Alpha One") && has(&hc, "Alpha One"));
    assert!(!has(&hb, "Bravo One"), "the room's songs, not Bob's");
    for v in [&b, &c] {
        assert_eq!(v.status, "alice is choosing the first song.");
    }
    assert_eq!(a.status, "Pick a song to start the match.");
    // The action: a following operator's alone.
    assert!(there(&hb, "Room.TakePick") && has(&hb, "Pick songs"));
    assert!(!there(&ha, "Room.TakePick") && !there(&hc, "Room.TakePick"));
    assert!(view(&eb).items.iter().any(|i| i == "Room.TakePick"));
    let hint = |e: &Env| e.state.borrow().hints.iter().any(|h| h.contains("Pick songs"));
    assert!(hint(&eb) && !hint(&ea) && !hint(&ec), "{:?}", eb.state.borrow().hints);
    // The players' rows mark who chooses, quietly.
    assert_eq!(row_marks(&hb, "alice"), Some(vec!["Host", "Picking"]), "{:?}", hb.texts());
    assert_eq!(row_marks(&hb, "bob"), Some(vec!["CoHost"]), "{:?}", hb.texts());
    assert!(b.members.iter().any(|m| m.picker && m.name == "alice"));
    // Alice moves to her second song, searches and rests there: the
    // others see it.
    ha.key("Slash", "/");
    ha.send(crate::UiEvent::Text(crate::event::TextEvent::Commit(
        "alpha".into(),
    )));
    ha.run(0.1);
    ha.key("Enter", "Enter");
    ha.run(0.3);
    ha.key("ArrowDown", "ArrowDown");
    ha.run(0.5);
    assert_eq!(ea.state.borrow().song, "Alpha Two");
    assert_eq!(ea.state.borrow().search, "alpha");
    for _ in 0..8 {
        t.step(500);
        ha.run(0.1);
    }
    t.settle(200, &mut [&mut hb, &mut hc]);
    assert_eq!(view(&eb).spotlight.as_deref(), Some("Alpha Two"));
    // Marked on its row for the others; nobody's place moves.
    assert!(
        hb.texts().iter().any(|t| t.starts_with("alice is on it")),
        "{:?}",
        hb.texts()
    );
    // A member's T, and their Enter, do nothing.
    hc.key("KeyT", "t");
    hc.key("Enter", "Enter");
    t.settle(200, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(view(&ec).picker, Some(1));
    // The co-host takes the pick, at once: their own list, the owner's
    // resting song gone; the owner follows, with the action.
    press(&mut hb, "Room.TakePick");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    let (a, b, c) = (view(&ea), view(&eb), view(&ec));
    assert!(!a.host && b.host && !c.host);
    assert_eq!((a.picker, c.picker), (Some(2), Some(2)));
    assert!(a.can_take_pick && !b.can_take_pick);
    assert!(list_shows(&hb) && list_shows(&ha));
    assert!(there(&ha, "Room.TakePick") && !there(&hb, "Room.TakePick"));
    assert!(hint(&ea) && !hint(&eb));
    assert_eq!(a.spotlight, None, "the last picker's song went with them");
    for v in [&a, &c] {
        assert_eq!(v.status, "bob is choosing the first song.");
    }
    assert_eq!(row_marks(&ha, "alice"), Some(vec!["Host"]), "{:?}", ha.texts());
    assert_eq!(row_marks(&ha, "bob"), Some(vec!["CoHost", "Picking"]), "{:?}", ha.texts());
    // What the co-host's song select rests on is the room's now.
    for _ in 0..8 {
        t.step(500);
        hb.run(0.1);
    }
    t.settle(200, &mut [&mut ha, &mut hc]);
    assert_eq!(view(&ea).spotlight.as_deref(), Some("Alpha One"));
    // The owner's Enter picks nothing while they follow.
    ha.key("Enter", "Enter");
    t.settle(200, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(view(&ea).phase, "lobby");
    // T: the owner takes the pick back, and has their list as they left
    // it: the song they were on, their search.
    ha.key("KeyT", "t");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    let (a, b) = (view(&ea), view(&eb));
    assert!(a.host && !b.host && b.can_take_pick);
    assert!(list_shows(&ha) && list_shows(&hb));
    assert_eq!(ea.state.borrow().song, "Alpha Two");
    assert_eq!(ea.state.borrow().search, "alpha");
    assert_eq!(b.status, "alice is choosing the first song.");
    // Her song, rested on again, is the room's again; her Enter picks it.
    for _ in 0..8 {
        t.step(500);
        ha.run(0.1);
    }
    t.settle(200, &mut [&mut hb]);
    assert_eq!(view(&eb).spotlight.as_deref(), Some("Alpha Two"));
    ha.key("Enter", "Enter");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(view(&ec).phase, "preparing");
    // (Carol's is the test shell's song read from the share.)
    assert_eq!(view(&ea).picks[0], "Stage 1: Alpha Two Hard 9");
}

/// On a phone the following operator's Pick songs is in the room's More
/// (a controller's way to it on every layout); a member's More has none.
#[test]
fn a_phones_more_takes_the_pick() {
    let t = Three::new(true);
    let (eb, ec) = (env(), env());
    let orders = Orders::default();
    let phone = |env: &Env, room: &SharedRoom| {
        let mut h = Harness::new(super::COMPACT, [844.0, 390.0], 1.0, TextMode::Own);
        h.push(
            sample::room_select(env, room.clone(), songs_of(&["Bravo One"]))
                .with_room(room.clone(), shell(room, &orders)),
        );
        h
    };
    let mut hb = phone(&eb, &t.bob);
    let mut hc = phone(&ec, &t.carol);
    t.settle(400, &mut [&mut hb, &mut hc]);
    // At the status line's end (revision 17), and in More.
    assert!(there(&hb, "Room.TakePick") && !there(&hc, "Room.TakePick"));
    press(&mut hc, "More");
    assert!(!has(&hc, "Pick songs"), "{:?}", hc.texts());
    hb.pad(crate::nav::MenuAction::More, true);
    hb.pad(crate::nav::MenuAction::More, false);
    hb.run(0.3);
    assert!(has(&hb, "Pick songs"), "{:?}", hb.texts());
    press(&mut hb, "Item.takepick");
    t.settle(400, &mut [&mut hb, &mut hc]);
    assert!(view(&eb).host && list_shows(&hb));
    assert_eq!(view(&ec).status, "bob is choosing the first song.");
}

/// The pick's holder gone: it is the owner's again; with the owner gone
/// too it is nobody's, said to everyone, with how to take it to those who
/// may.
#[test]
fn a_pick_left_behind_goes_to_the_owner_or_is_there_to_take() {
    use ddi_room::{Command, Connection, ParticipantId};
    let t = Three::new(true);
    let (ea, eb, ec) = (env(), env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    press(&mut hb, "Room.TakePick");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert!(view(&eb).host);
    // The co-host loses the role: the owner picks again, their list back.
    t.server
        .borrow_mut()
        .authority(Command::SetCoHost {
            participant: ParticipantId(2),
            on: false,
        })
        .unwrap();
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    let (a, b) = (view(&ea), view(&eb));
    assert!(a.host && !b.host && !b.can_take_pick);
    assert!(list_shows(&ha) && list_shows(&hb));
    assert!(!there(&hb, "Room.TakePick"));
    // Nobody chooses (its owner away past its patience, a co-host there,
    // before the room has passed on): said to everyone, with how to take
    // the pick to those who may.
    let co_host = |on| {
        t.server
            .borrow_mut()
            .authority(Command::SetCoHost {
                participant: ParticipantId(2),
                on,
            })
            .unwrap();
    };
    co_host(true);
    t.server.borrow_mut().rewrite(|s| {
        s.members.get_mut(&ParticipantId(1)).unwrap().connection = Connection::Disconnected;
        s.picking.picker = None;
    });
    t.settle(400, &mut [&mut hb, &mut hc]);
    let (b, c) = (view(&eb), view(&ec));
    assert_eq!((b.picker, c.picker), (None, None));
    assert_eq!(
        b.status,
        "Nobody is choosing songs. Use Pick songs to choose them."
    );
    assert_eq!(c.status, "Nobody is choosing songs right now.");
    assert!(b.can_take_pick && !c.can_take_pick);
    press(&mut hb, "Room.TakePick");
    t.settle(400, &mut [&mut hb, &mut hc]);
    assert!(view(&eb).host && list_shows(&hb));
    assert_eq!(view(&ec).status, "bob is choosing the first song.");
}

/// A part's alpha as drawn now (0 where it is not there, hidden, or a
/// frame with nothing in it).
fn alpha(h: &Harness, name: &str) -> f32 {
    h.ui.actor(name)
        .filter(|a| a.visible)
        .filter(|a| !matches!(&a.kind, ddi_actor::Kind::Frame(c) if c.is_empty()))
        .map_or(0.0, |a| a.current().diffuse()[3])
}

/// How a part's alpha went over frames: how many times it began to
/// rise from nothing (an entrance begun), and how many times it fell.
fn runs(alphas: &[f32]) -> (usize, usize) {
    let mut rises = 0;
    let mut falls = 0;
    let mut rising = false;
    let mut falling = false;
    for w in alphas.windows(2) {
        if w[1] > w[0] + 1e-4 {
            if !rising && w[0] < 0.05 {
                rises += 1;
            }
            rising = true;
            falling = false;
        } else if w[1] < w[0] - 1e-4 {
            if !falling {
                falls += 1;
            }
            falling = true;
            rising = false;
        }
    }
    (rises, falls)
}

/// Whether nothing of a view shows: no list, no song's side, no status
/// line, no panel, no players, no room buttons.
fn no_view(h: &Harness) -> bool {
    !list_shows(h)
        && h.ui.actor("Song").is_none_or(|s| !s.visible)
        && !there(h, "Room.Status")
        // (The song's side's own panels, the radar's, are inside the
        // hidden song's side.)
        && h.ui.visible_bounds("Panel").is_none()
        && !there(h, "Panel.Ground")
        && !there(h, "Players.Heading")
        && !there(h, super::select::ROOM_SETTINGS)
        && !there(h, "Room.TakePick")
}

/// An online room alone with its owner, whose first answer is `delay` ms
/// on its way; the owner's song select on a harness.
fn late_room(delay: u64, env: &Env) -> (ddi_room::ManualClock, SharedRoom, Harness) {
    use crate::state::online::tests::room::{client, person};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, RoomPolicy};
    let clock = ddi_room::ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    let alice = Rc::new(RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    if delay > 0 {
        server
            .borrow_mut()
            .fault(ddi_room::ParticipantId(1), ddi_room::fake::Fault::Delay(delay));
    }
    let h = online_select(env, &alice, songs_of(&["Alpha One", "Alpha Two"]), &Orders::default());
    (clock, alice, h)
}

/// Frames of a 60th of a second for `seconds`, the room's time passing
/// with them; each frame's alpha of `parts`.
fn frames(
    clock: &ddi_room::ManualClock,
    rooms: &[&SharedRoom],
    h: &mut Harness,
    seconds: f32,
    parts: &[&str],
) -> Vec<Vec<f32>> {
    let mut out = vec![Vec::new(); parts.len()];
    for _ in 0..(seconds * 60.0).round() as usize {
        clock.advance(16);
        let now = ddi_room::Clock::now(clock).0;
        for r in rooms {
            r.borrow_mut().tick(now);
        }
        h.frame(1.0 / 60.0);
        for (k, name) in parts.iter().enumerate() {
            out[k].push(alpha(h, name));
        }
    }
    out
}

/// Creating a private room (the maintainer, 2026-11-12: "some animation
/// flicker"). The room's first answer comes after the screen is built:
/// until then nothing of a view shows, only the bars and, after a
/// moment, one quiet line. Then the host's view comes in, once: each of
/// its parts begins one entrance and never falls back, the bars stay as
/// they are, the line goes.
#[test]
fn a_room_made_shows_no_view_until_it_answers_and_then_the_hosts_once() {
    let env = env();
    let (clock, alice, mut h) = late_room(1_600, &env);
    // Before the answer.
    let mut seen = Vec::new();
    for _ in 0..84 {
        seen.extend(frames(&clock, &[&alice], &mut h, 1.0 / 60.0, &["RoomJoining", "Header"]));
        assert!(no_view(&h), "{:?}", h.texts());
        assert!(!view(&env).host);
    }
    assert!(has(&h, "Joining the room…"), "{:?}", h.texts());
    assert_eq!(alpha(&h, "RoomJoining"), 1.0, "shown after a moment");
    assert_eq!(alpha(&h, "Header"), 1.0);
    // The answer comes (1.6 s after the socket opened).
    let parts = ["Wheel", "Song", "RoomParts", "RoomPlayers", "Header", "RoomJoining", "Footer"];
    let after = frames(&clock, &[&alice], &mut h, 1.2, &parts);
    assert!(view(&env).host && list_shows(&h));
    assert!(has(&h, "Room songs") && there(&h, "Room.Status"), "{:?}", h.texts());
    // (An empty Room songs tab has no song's side, revision 17.)
    assert!(!h.ui.actor("Song").is_some_and(|s| s.visible));
    for (k, name) in parts.iter().enumerate().take(4).filter(|(_, n)| **n != "Song") {
        assert_eq!(runs(&after[k]), (1, 0), "{name}: {:?}", after[k]);
        assert_eq!(after[k].last(), Some(&1.0), "{name}");
    }
    // The bars never moved; the line went, once.
    assert!(after[4].iter().all(|a| *a == 1.0), "{:?}", after[4]);
    assert!(after[6].iter().all(|a| *a == 1.0), "{:?}", after[6]);
    assert_eq!(runs(&after[5]), (0, 1), "{:?}", after[5]);
    assert_eq!(alpha(&h, "RoomJoining"), 0.0);
    // Nothing after: at rest.
    let rest = frames(&clock, &[&alice], &mut h, 0.5, &parts);
    for (k, name) in parts.iter().enumerate() {
        assert_eq!(runs(&rest[k]), (0, 0), "{name}: {:?}", rest[k]);
    }
}

/// Round SF, item 5 (the maintainer, 2026-11-20: "I think we should
/// support clicking on the tab to switch between them, and not just the
/// 'M' shortcut"): a click or a tap on a tab, on its words or on the
/// plate around them, shows that tab; the tabs show a hand under the
/// mouse, as a button does; the focus stays on the list (M and the
/// arrows as they were).
#[test]
fn a_click_or_a_tap_on_a_tab_shows_it() {
    use super::select::{TAB_MINE_NAME, TAB_ROOM_NAME};
    let titles = ["Alpha One", "Alpha Two"];
    let t = Three::new(false);
    let orders = Orders::default();
    let ea = env();
    let mut ha = online_select(&ea, &t.alice, songs_of(&titles), &orders);
    listed(&t, &titles, 1);
    t.settle(600, &mut [&mut ha]);
    let rooms = [&t.alice, &t.bob, &t.carol];
    assert_eq!(view(&ea).tab.as_deref(), Some("room"));
    let mut tab = "room";
    for kind in [PointerKind::Mouse, PointerKind::Touch] {
        for words in [true, false] {
            let (name, to) = if tab == "room" {
                (TAB_MINE_NAME, "mine")
            } else {
                (TAB_ROOM_NAME, "room")
            };
            let b = ha.ui.bounds(name).expect("the tab");
            let at = if words {
                ha.centre(name)
            } else {
                [b[0] + 3.0, b[1] + 3.0]
            };
            if kind == PointerKind::Mouse {
                ha.hover(at);
                frames(&t.clock, &rooms, &mut ha, 0.1, &[]);
                let cursor = ha.requests.iter().rev().find_map(|r| match r {
                    crate::UiRequest::SetCursor(c) => Some(*c),
                    _ => None,
                });
                assert_eq!(cursor, Some(crate::request::Cursor::Pointer), "{name} {words}: a hand");
            }
            ha.tap_at(kind, at);
            frames(&t.clock, &rooms, &mut ha, 0.5, &[]);
            assert_eq!(view(&ea).tab.as_deref(), Some(to), "{kind:?} {name} words {words}");
            assert_eq!(ha.ui.focused(), Some("Wheel"));
            tab = to;
        }
    }
    // M as before.
    ha.key("KeyM", "m");
    frames(&t.clock, &rooms, &mut ha, 0.5, &[]);
    assert_eq!(view(&ea).tab.as_deref(), Some(if tab == "room" { "mine" } else { "room" }));
}

/// A look over the plain one that keeps how open song select left the
/// wheel's room for its selected row (`Look::set_wheel_open`).
struct Opening(std::cell::Cell<f32>);

impl crate::look::Look for Opening {
    fn component(&self, name: &str, spec: &crate::look::Spec) -> Option<ddi_actor::Actor> {
        crate::look::Plain.component(name, spec)
    }
    fn color(&self, name: &str) -> Option<ddi_actor::Rgba> {
        crate::look::Plain.color(name)
    }
    fn wheel(&self, list: &str, distance: f32) -> Option<crate::look::WheelPlace> {
        crate::look::Plain.wheel(list, distance)
    }
    fn set_wheel_open(&self, _list: &str, open: f32) {
        self.0.set(open);
    }
    fn wheel_open(&self, _list: &str) -> f32 {
        self.0.get()
    }
}

/// Round SF, item 4 (the maintainer, 2026-11-20: "on a private room, the
/// song in focus gets a larger card only when changing focus, but then it
/// returns to the normal size"): the selected row's room on the wheel's
/// line stays open at rest on both of an online room's tabs, as in
/// singleplayer and practice. The screen took the row for off its line
/// by the whole wheel's middle, not the room's list's (under its tabs
/// and status line), and closed it once the glide ended.
#[test]
fn the_selected_row_stays_large_at_rest_in_an_online_room() {
    let opening = || {
        Env::new(
            Rc::new(Opening(std::cell::Cell::new(0.0))),
            Rc::new(|s: &str| s.to_string()),
        )
    };
    let open = |env: &Env| env.look.wheel_open("Wheel");
    let titles = ["Alpha One", "Alpha Two", "Alpha Three", "Alpha Four"];
    let t = Three::new(false);
    let orders = Orders::default();
    let ea = opening();
    let mut ha = online_select(&ea, &t.alice, songs_of(&titles), &orders);
    listed(&t, &titles, 1);
    t.settle(600, &mut [&mut ha]);
    let rooms = [&t.alice, &t.bob, &t.carol];
    for tab in ["room", "mine"] {
        assert_eq!(view(&ea).tab.as_deref(), Some(tab));
        frames(&t.clock, &rooms, &mut ha, 1.0, &[]);
        assert_eq!(open(&ea), 1.0, "{tab}: at rest");
        for key in ["ArrowDown", "ArrowDown", "ArrowUp"] {
            ha.key(key, key);
            frames(&t.clock, &rooms, &mut ha, 1.0, &[]);
            assert_eq!(open(&ea), 1.0, "{tab}: at rest after {key}");
        }
        ha.key("KeyM", "m");
        frames(&t.clock, &rooms, &mut ha, 0.5, &[]);
    }
    // CPU practice, the same.
    let ep = opening();
    let room = RoomClient::shared(0, 1);
    let mut hp = harness();
    hp.push(room_select(&ep, room.clone(), "dance-single", &orders));
    hp.run(1.0);
    hp.key("ArrowDown", "ArrowDown");
    hp.run(1.0);
    assert_eq!(open(&ep), 1.0, "practice");
}

/// Round SF (the maintainer, 2026-11-20: "I keep seeing a 'Joining the
/// room...' message drawn on top of the song list even though I *am*
/// already connected"). Desktop keeps the room's song select under the
/// screens opened over it (Options, Calibrate, a stage's prompt, its play
/// and results), and a screen uncovered plays `On` over its whole tree
/// again: the joining line, kept after the view came in, came in again
/// with its last words a second later. It leaves the tree once it has
/// gone: covered and back, nothing says joining, whether the room
/// answered at once or after the line showed.
#[test]
fn the_joining_line_never_comes_back_over_a_known_room() {
    for delay in [0, 1_600] {
        let env = env();
        let (clock, alice, mut h) = late_room(delay, &env);
        frames(&clock, &[&alice], &mut h, 3.0, &[]);
        assert!(list_shows(&h), "{delay}");
        assert!(h.ui.actor("RoomJoining").is_none(), "{delay}: gone from the tree");
        h.push(sample::options_screen(&env, None));
        frames(&clock, &[&alice], &mut h, 0.6, &[]);
        assert_eq!(top(&h), "options");
        h.key("Escape", "Escape");
        let seen = frames(&clock, &[&alice], &mut h, 3.0, &["RoomJoining"]);
        assert_eq!(top(&h), "select", "{delay}");
        assert!(list_shows(&h), "{delay}");
        assert!(seen[0].iter().all(|a| *a == 0.0), "{delay}: {:?}", seen[0]);
        assert!(!has(&h, "Joining the room…"), "{delay}: {:?}", h.texts());
    }
}

/// A room that answers at once, or while the screen is still coming in
/// (a server nearby): the line never shows, the bars' own entrance goes
/// on from where it was (never begun again, never cut short), and the
/// view comes in once.
#[test]
fn a_room_that_answers_at_once_shows_no_line_and_keeps_the_bars_coming_in() {
    for delay in [0, 50, 120] {
        let env = env();
        let (clock, alice, mut h) = late_room(delay, &env);
        // Known within the first frame, or a few frames in.
        assert_eq!(no_view(&h), delay > 0, "{delay}");
        let parts = ["Wheel", "Song", "RoomParts", "Header", "RoomJoining"];
        let seen = frames(&clock, &[&alice], &mut h, 1.0, &parts);
        assert!(view(&env).host && list_shows(&h), "{delay}");
        // (An empty Room songs tab has no song's side, revision 17.)
        assert!(!h.ui.actor("Song").is_some_and(|s| s.visible));
        for (k, name) in parts.iter().enumerate().take(3).filter(|(_, n)| **n != "Song") {
            assert_eq!(runs(&seen[k]), (1, 0), "{delay} {name}: {:?}", seen[k]);
            assert_eq!(seen[k].last(), Some(&1.0), "{delay} {name}");
        }
        // The header: one entrance, as smooth as any screen's.
        let header = &seen[3];
        assert!(runs(header).0 <= 1 && runs(header).1 == 0, "{delay}: {header:?}");
        assert_eq!(header.last(), Some(&1.0));
        assert!(
            header.windows(2).all(|w| w[1] - w[0] < 0.25),
            "{delay}: no jump {header:?}"
        );
        assert!(seen[4].iter().all(|a| *a == 0.0), "{delay}: {:?}", seen[4]);
    }
}

/// A member joining: nothing of a view before the room answers, then
/// the room's songs (revision 17), once.
#[test]
fn a_member_joining_gets_the_rooms_songs_once() {
    use ddi_room::fake::Fault;
    let t = Three::new(false);
    t.server
        .borrow_mut()
        .fault(ddi_room::ParticipantId(2), Fault::Delay(600));
    let env = env();
    let mut h = online_select(&env, &t.bob, songs_of(&["Bravo One"]), &Orders::default());
    let rooms = [&t.alice, &t.bob, &t.carol];
    for _ in 0..30 {
        frames(&t.clock, &rooms, &mut h, 1.0 / 60.0, &[]);
        assert!(no_view(&h), "{:?}", h.texts());
    }
    let parts = ["Song", "RoomParts", "RoomPlayers", "Header"];
    let after = frames(&t.clock, &rooms, &mut h, 1.2, &parts);
    assert!(!view(&env).host && list_shows(&h));
    assert!(there(&h, "Room.Tab.Room") && there(&h, "Room.Status"), "{:?}", h.texts());
    assert_eq!(view(&env).status, "alice is choosing the first song.");
    // (An empty Room songs tab has no song's side, revision 17.)
    assert!(!h.ui.actor("Song").is_some_and(|s| s.visible));
    for (k, name) in parts.iter().enumerate().take(3).filter(|(_, n)| **n != "Song") {
        assert_eq!(runs(&after[k]), (1, 0), "{name}: {:?}", after[k]);
        assert_eq!(after[k].last(), Some(&1.0), "{name}");
    }
    assert!(after[3].iter().all(|a| *a == 1.0), "{:?}", after[3]);
}

/// A change of hands moves nothing (revision 17: everyone has the same
/// view, the room's songs and their own): the list, the room's parts and
/// the song's side stay as they are on both screens; the status line and
/// Pick songs follow who chooses.
#[test]
fn a_change_of_hands_moves_nothing() {
    let t = Three::new(true);
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    listed(&t, &["Alpha One"], 1);
    t.settle(600, &mut [&mut ha, &mut hb]);
    let rooms = [&t.alice, &t.bob, &t.carol];
    t.bob.borrow_mut().take_pick().unwrap();
    let parts = ["Wheel", "RoomParts", "Song", "Header", "Footer"];
    for h in [&mut ha, &mut hb] {
        let seen = frames(&t.clock, &rooms, h, 1.0, &parts);
        for (k, s) in seen.iter().enumerate() {
            assert!(s.iter().all(|a| *a == 1.0), "{}: {s:?}", parts[k]);
        }
        assert!(list_shows(h) && has(h, "Alpha One"), "{:?}", h.texts());
    }
    assert!(!view(&ea).host && there(&ha, "Room.TakePick"));
    assert!(view(&eb).host && !there(&hb, "Room.TakePick"));
    assert_eq!(view(&ea).status, "bob is choosing the first song.");
}

/// CPU practice is known from its first frame: its view is built at once
/// and comes in with the screen, once, with no joining line.
#[test]
fn practice_is_known_from_its_first_frame() {
    let env = env();
    let room = RoomClient::shared(0, 1);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    let clock = ddi_room::ManualClock::new(0);
    let parts = ["Wheel", "Song", "RoomParts", "RoomPlayers", "Header"];
    let first = frames(&clock, &[], &mut h, 1.0 / 60.0, &parts);
    assert!(list_shows(&h) && there(&h, "Room.Status") && !there(&h, "RoomJoining"));
    assert!(view(&env).host);
    let seen = frames(&clock, &[], &mut h, 1.0, &parts);
    for (k, name) in parts.iter().enumerate() {
        let all: Vec<f32> = first[k].iter().chain(&seen[k]).copied().collect();
        assert!(runs(&all).0 <= 1 && runs(&all).1 == 0, "{name}: {all:?}");
        assert_eq!(all.last(), Some(&1.0), "{name}");
    }
}

/// A link that ends before the room is known (not a member, the room
/// closed, the sign-in ended) says so where the joining line is: never
/// "Joining the room…" for good. Since feedback round AA a person who was
/// never in the room is told that, with its notice, never "You left";
/// since round BM that notice's one button, OK, leaves for the
/// multiplayer home.
#[test]
fn a_room_that_cannot_be_joined_says_why() {
    use crate::state::online::tests::room::{client, person};
    let t = Three::new(false);
    let dave: SharedRoom = Rc::new(RefCell::new(client(
        &t.server,
        person(&t.server, "dave"),
        "dave",
        1_000,
    )));
    let env = env();
    let calls: Calls = Rc::default();
    let mut h = harness();
    h.push(
        sample::room_select(&env, dave.clone(), songs_of(&["Delta One"]))
            .with_room(dave.clone(), leaving_shell(&dave, &Orders::default(), &calls)),
    );
    frames(&t.clock, &[&dave], &mut h, 1.5, &[]);
    assert_eq!(super::test_kit::top(&h), super::room::NEVER_IN);
    let never = "You're not in this room. Ask its host for the invite link.";
    assert_eq!(said(&h, "RoomJoining"), never);
    assert_eq!(view(&env).status, never);
    assert!(there(&h, super::room::ENDED_OK) && !there(&h, "Cancel"), "{:?}", h.texts());
    h.tap(PointerKind::Mouse, super::room::ENDED_OK);
    frames(&t.clock, &[&dave], &mut h, 0.5, &[]);
    assert_eq!(*calls.borrow(), ["discard"]);
}

/// Round BM (the maintainer's run of 2026-11-25: a removed person's
/// "Close" left a room screen where Ready and the rest did nothing): every
/// end of a room for its member shows one notice with one button, OK,
/// and leaves for the multiplayer home (the room forgotten) by it, by
/// Escape (the browser's Back is the same), and by a press beside it;
/// nothing stays on the dead room. Removed by a host (4403), kept out by
/// the host's Twitch lists (4406), the room closed (4410), no member any
/// more by another way than this device's Leave (4000). No stage's prompt
/// is theirs once the room is gone.
#[test]
fn each_end_of_a_room_shows_one_ok_and_leaves_for_the_home() {
    use ddi_room::online::close;
    use ddi_room::{LinkState, ParticipantId};
    let ends = [
        (close::KICKED, LinkState::Kicked, super::room::REMOVED, "The host removed you from the room."),
        (close::NOT_ADMITTED, LinkState::NotAdmitted, super::room::REMOVED, "You can't join this room."),
        (close::ROOM_CLOSED, LinkState::Closed, super::room::ENDED, "This room has closed."),
        (close::LEFT, LinkState::Left, super::room::ENDED, "You left this room."),
    ];
    for (k, (code, state, layer, title)) in ends.into_iter().enumerate() {
        for how in ["ok", "escape", "outside"] {
            let t = Three::new(false);
            let env = env();
            let calls: Calls = Rc::default();
            let mut h = harness();
            h.push(
                sample::room_select(&env, t.carol.clone(), songs_of(&["Charlie One"]))
                    .with_room(t.carol.clone(), leaving_shell(&t.carol, &Orders::default(), &calls)),
            );
            t.settle(400, &mut [&mut h]);
            t.server
                .borrow_mut()
                .fault(ParticipantId(3), ddi_room::fake::Fault::Close(code));
            t.settle(400, &mut [&mut h]);
            assert_eq!(t.carol.borrow().link_state(), state, "{k}");
            assert!(t.carol.borrow().room_gone());
            assert_eq!(t.carol.borrow().view(), crate::state::room::RoomView::Select);
            assert_eq!(top(&h), layer, "{k} {:?}", h.texts());
            let texts = h.texts();
            assert!(has(&h, title), "{k} {texts:?}");
            assert!(has(&h, "OK"), "{k} {texts:?}");
            for not in ["Close", "Multiplayer home", "Cancel", "Not now"] {
                assert!(!texts.iter().any(|t| t == not), "{k} {not}: {texts:?}");
            }
            assert!(there(&h, super::room::ENDED_OK) && !there(&h, super::room::ENDED_ACTION));
            let _ = match how {
                "ok" => h.tap(PointerKind::Mouse, super::room::ENDED_OK),
                "escape" => h.key("Escape", "Escape"),
                _ => h.tap_at(PointerKind::Mouse, [30.0, 400.0]),
            };
            t.settle(400, &mut [&mut h]);
            assert_eq!(*calls.borrow(), ["discard"], "{k} {how}");
            assert_ne!(top(&h), layer, "{k} {how}: told once");
        }
    }
}

/// Round BM: removed while their stage's prompt shows (the Ready card),
/// a member is not left on it: no notice over the prompt, which goes back
/// to the room (`RoomClient::view`, its line the room's own), whose song
/// select tells the end with its one OK, the home.
#[test]
fn removed_on_a_stages_prompt_goes_back_and_is_told_once() {
    use crate::state::online::tests::room::{prepare, upload};
    use ddi_room::ParticipantId;
    let t = Three::new(false);
    let ec = env();
    let orders = Orders::default();
    let everyone = [&t.alice, &t.bob, &t.carol];
    t.step(400);
    t.step(400);
    let song = songs_of(&["Alpha One"]).songs.remove(0);
    t.alice.borrow_mut().pick(&song, &song.charts[0]).unwrap();
    t.step(400);
    upload(&t.server, &mut t.alice.borrow_mut(), "abc12340");
    t.step(400);
    for r in everyone {
        prepare(&mut r.borrow_mut());
    }
    t.step(400);
    let order = t.carol.borrow_mut().take_stage_order().expect("her prompt");
    let calls: Calls = Rc::default();
    let chose: Rc<RefCell<Vec<PromptChoice>>> = Rc::default();
    let mut h = harness();
    h.push(
        sample::room_select(&ec, t.carol.clone(), songs_of(&["Alpha One"]))
            .with_room(t.carol.clone(), leaving_shell(&t.carol, &orders, &calls)),
    );
    let state = Rc::new(RefCell::new(PromptState::default()));
    let sink = chose.clone();
    h.push(
        PromptScreen::new(ec.clone(), state, Rc::new(move |c, cx| {
            let back = c == PromptChoice::Back;
            sink.borrow_mut().push(c);
            if back {
                cx.close(true);
            }
        }))
        .with_room(t.carol.clone(), order.stage, leaving_shell(&t.carol, &orders, &calls)),
    );
    t.settle(400, &mut [&mut h]);
    assert_eq!(top(&h), "play-prompt");
    t.server
        .borrow_mut()
        .fault(ParticipantId(3), ddi_room::fake::Fault::Close(ddi_room::online::close::KICKED));
    t.settle(400, &mut [&mut h]);
    assert_ne!(top(&h), super::room::REMOVED, "never over the prompt");
    assert!(has(&h, "The host removed you from the room."), "{:?}", h.texts());
    for _ in 0..12 {
        t.settle(200, &mut [&mut h]);
    }
    assert!(chose.borrow().contains(&PromptChoice::Back), "{:?}", chose.borrow());
    assert_eq!(top(&h), super::room::REMOVED, "{:?}", h.texts());
    h.tap(PointerKind::Mouse, super::room::ENDED_OK);
    t.settle(400, &mut [&mut h]);
    assert_eq!(*calls.borrow(), ["discard"]);
}

/// Round BM: leaving by this device's own Leave is no end to be told:
/// the room's answer (4000) after More's Leave room brings no notice.
#[test]
fn ones_own_leave_is_not_told_as_an_end() {
    let t = Three::new(false);
    let env = env();
    let calls: Calls = Rc::default();
    let mut h = harness();
    h.push(
        sample::room_select(&env, t.carol.clone(), songs_of(&["Charlie One"]))
            .with_room(t.carol.clone(), leaving_shell(&t.carol, &Orders::default(), &calls)),
    );
    t.settle(400, &mut [&mut h]);
    press(&mut h, "More");
    h.tap(PointerKind::Mouse, "Item.leave");
    t.settle(400, &mut [&mut h]);
    t.settle(400, &mut [&mut h]);
    assert_eq!(t.carol.borrow().link_state(), ddi_room::LinkState::Left);
    assert!(!t.carol.borrow().room_gone());
    assert_eq!(*calls.borrow(), ["discard"]);
    assert_ne!(top(&h), super::room::ENDED, "{:?}", h.texts());
}

fn role_of(v: &super::room::RoomView, id: u64) -> String {
    v.members
        .iter()
        .find(|m| m.id == id)
        .map(|m| m.role.clone())
        .unwrap_or_default()
}

/// The host's controls (2026-11-12). An online room's owner alone has
/// Roles in the Players pop-up (Host options before round ST3): Make
/// co-host and Remove co-host, and Make host, asked once more; the room's
/// "If the host leaves" setting is This room's, each value said in a
/// sentence (said to everyone in their Players pop-up). After each, the views of the owner, of the one
/// promoted and of a member say the roles as the room has them; the one
/// made a co-host gets Pick songs, and a handed-over room's new owner
/// the controls.
#[test]
fn the_host_makes_co_hosts_sets_what_leaving_does_and_hands_the_room_over() {
    let t = Three::new(false);
    let (ea, eb, ec) = (env(), env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    let (a, b, c) = (view(&ea), view(&eb), view(&ec));
    assert!(a.manages_hosts && !b.manages_hosts && !c.manages_hosts);
    for v in [&a, &b, &c] {
        assert_eq!(v.host_leaves.as_deref(), Some("pass_on"));
    }
    let pass = "If the host leaves, a co-host becomes the host, or else the player who joined first.";
    let close = "If the host leaves, the room closes for everyone.";
    // A member's Players pop-up says what the room does, and has no
    // controls; a tap on someone's row does nothing.
    open_players(&mut hb);
    assert_eq!(top(&hb), "room-players");
    assert!(has(&hb, pass) && !there(&hb, "HostOptions"));
    assert!(!there(&hb, "Person.1") && !there(&hb, "Person.3"));
    press(&mut hb, "Close");
    // The owner's: the others' rows to tap, never their own, and Host
    // options.
    open_players(&mut ha);
    assert!(has(&ha, pass) && there(&ha, "HostOptions"));
    assert!(there(&ha, "Person.2") && there(&ha, "Person.3") && !there(&ha, "Person.1"));
    press(&mut ha, "HostOptions");
    assert_eq!(top(&ha), "room-host");
    assert!(view(&ea).host_open);
    assert!(has(&ha, "bob") && has(&ha, "carol") && has(&ha, "Roles"));
    // Make co-host: everyone's rows say so, and Bob may pick songs.
    press(&mut ha, "CoHost.2");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    for e in [&ea, &eb, &ec] {
        assert_eq!(role_of(&view(e), 2), "co_host");
    }
    assert!(has(&ha, "Remove co-host") && has(&ha, "Co-host"));
    assert!(there(&hb, "Room.TakePick") && view(&eb).can_take_pick);
    assert!(!view(&eb).manages_hosts, "a co-host has no such controls");
    assert_eq!(row_marks(&hc, "bob"), Some(vec!["CoHost"]), "the member's players panel marks it");
    // Remove co-host.
    press(&mut ha, "CoHost.2");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    for e in [&ea, &eb, &ec] {
        assert_eq!(role_of(&view(e), 2), "member");
    }
    assert!(!there(&hb, "Room.TakePick") && !has(&ha, "Remove co-host"));
    // The setting, in Settings → This room (round ST3), to Close and
    // back: each value in its sentence, told everyone.
    press(&mut ha, "Close");
    press(&mut ha, "Close");
    use super::options_room::testing;
    settings(&mut ha);
    testing::step(&mut ha, &ea, "room.host_leaves", 1);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(testing::value(&mut ha, &ea, "room.host_leaves"), "Close the room");
    assert!(says_words(&ha, close), "{:?}", ha.texts());
    assert_eq!(view(&ec).host_leaves.as_deref(), Some("close"));
    open_players(&mut hc);
    assert!(has(&hc, close));
    press(&mut hc, "Close");
    testing::step(&mut ha, &ea, "room.host_leaves", -1);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(testing::value(&mut ha, &ea, "room.host_leaves"), "Pass it on");
    assert!(says_words(&ha, pass), "{:?}", ha.texts());
    assert_eq!(view(&eb).host_leaves.as_deref(), Some("pass_on"));
    ha.key("Escape", "Escape");
    ha.run(0.6);
    open_players(&mut ha);
    press(&mut ha, "HostOptions");
    // Make host is asked once more; Cancel changes nothing.
    press(&mut ha, "MakeHost.3");
    assert_eq!(top(&ha), "confirm");
    assert!(has(&ha, "Make carol the host?"));
    assert_eq!(ha.ui.focused(), Some("Cancel"));
    press(&mut ha, "Cancel");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(role_of(&view(&ec), 1), "owner");
    press(&mut ha, "MakeHost.3");
    press(&mut ha, "Confirm");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    // Carol owns the room; Alice is a co-host and her Host options are
    // gone with the role; Bob is a member as before.
    for e in [&ea, &eb, &ec] {
        let v = view(e);
        assert_eq!(
            (role_of(&v, 1), role_of(&v, 2), role_of(&v, 3)),
            ("co_host".into(), "member".into(), "owner".into())
        );
    }
    assert_eq!(top(&ha), "room-players");
    assert!(!view(&ea).host_open && !there(&ha, "HostOptions"));
    assert_eq!(ha.ui.focused(), Some("Close"));
    press(&mut ha, "Close");
    assert!(view(&ec).manages_hosts && !view(&ea).manages_hosts);
    // The pick stays with whoever has it: Alice still chooses; the new
    // owner has Pick songs.
    assert!(view(&ea).host && list_shows(&ha));
    assert!(!view(&ec).host && there(&hc, "Room.TakePick"));
    assert_eq!(view(&ec).status, "alice is choosing the first song.");
    // The new owner hands it back with the same controls.
    open_players(&mut hc);
    press(&mut hc, "HostOptions");
    assert!(has(&hc, "Remove co-host"), "Alice, a co-host");
    press(&mut hc, "MakeHost.1");
    press(&mut hc, "Confirm");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(role_of(&view(&eb), 1), "owner");
    assert_eq!(role_of(&view(&eb), 3), "co_host");
}

/// Roles by keyboard and by controller, and a tap on a person's row: the
/// Players pop-up's Roles beside Close, a person's two buttons side by
/// side, the question's Cancel first.
#[test]
fn roles_work_by_keyboard_controller_and_a_tap_on_a_row() {
    use crate::nav::MenuAction;
    let t = Three::new(false);
    let (ea, eb, ec) = (env(), env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    let step = |h: &mut Harness, action: MenuAction, pad: bool| {
        if pad {
            h.pad(action, true);
            h.pad(action, false);
        } else {
            let code = match action {
                MenuAction::Left => "ArrowLeft",
                MenuAction::Right => "ArrowRight",
                MenuAction::Up => "ArrowUp",
                MenuAction::Down => "ArrowDown",
                _ => "Enter",
            };
            h.key(code, code);
        }
        h.run(0.2);
    };
    let walk = |h: &mut Harness, name: &str, action: MenuAction, pad: bool| {
        for _ in 0..12 {
            if h.ui.focused() == Some(name) {
                return;
            }
            step(h, action, pad);
        }
        panic!("never reached {name}: {:?}", h.ui.focused());
    };
    // A keyboard: Players, Left to Roles, Enter.
    open_players(&mut ha);
    assert_eq!(ha.ui.focused(), Some("Close"));
    walk(&mut ha, "HostOptions", MenuAction::Left, false);
    step(&mut ha, MenuAction::Start, false);
    assert_eq!(top(&ha), "room-host");
    let names: Vec<String> = ea.state.borrow().page_items.clone();
    // The people alone (round ST3: the room's settings are This room's).
    assert_eq!(names, ["CoHost.2", "MakeHost.2", "CoHost.3", "MakeHost.3", "Close"]);
    // Up to Bob's row: Make co-host, then along it to Make host.
    walk(&mut ha, "CoHost.2", MenuAction::Up, false);
    step(&mut ha, MenuAction::Start, false);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(role_of(&view(&ec), 2), "co_host");
    assert_eq!(ha.ui.focused(), Some("CoHost.2"));
    // A controller: along the row to Make host, Start, then the question
    // (Cancel first; Right, Start).
    walk(&mut ha, "MakeHost.2", MenuAction::Right, true);
    step(&mut ha, MenuAction::Start, true);
    assert_eq!(top(&ha), "confirm");
    assert_eq!(ha.ui.focused(), Some("Cancel"));
    walk(&mut ha, "Confirm", MenuAction::Right, true);
    step(&mut ha, MenuAction::Start, true);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(role_of(&view(&ec), 2), "owner");
    assert_eq!(top(&ha), "room-players");
    // Back in the pop-up closes it, as before.
    step(&mut ha, MenuAction::Back, true);
    ha.run(0.3);
    assert_eq!(top(&ha), "select");
    // Touch: the new owner taps Carol's name in their Players pop-up,
    // which covers most of her row, and Host options opens on her; then
    // the row's plate does the same.
    open_players(&mut hb);
    let name = (0..12)
        .map(|k| format!("Panel{k}.Name"))
        .find(|n| there(&hb, n) && said(&hb, n) == "carol")
        .expect("Carol's name in the pop-up");
    hb.tap(PointerKind::Touch, &name);
    hb.run(0.5);
    assert_eq!(top(&hb), "room-host", "a tap on the name opens Host options");
    assert_eq!(hb.ui.focused(), Some("CoHost.3"));
    step(&mut hb, MenuAction::Back, true);
    hb.run(0.3);
    assert_eq!(top(&hb), "room-players");
    hb.tap(PointerKind::Touch, "Person.3");
    hb.run(0.5);
    assert_eq!(top(&hb), "room-host");
    assert_eq!(hb.ui.focused(), Some("CoHost.3"));
    hb.tap(PointerKind::Touch, "CoHost.3");
    hb.run(0.3);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(role_of(&view(&ea), 3), "co_host");
}

/// Who may be promoted and where: never a bot (its row has no controls),
/// and someone away cannot be handed the room.
#[test]
fn host_options_leave_out_bots_and_the_away() {
    use ddi_room::{Command, Connection, Identity, Intent, ParticipantId};
    let t = Three::new(false);
    t.server
        .borrow_mut()
        .join(Identity::new("bot:robo"), "robo", Intent::Play)
        .unwrap();
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb]);
    // Carol's connection is lost past the room's patience.
    t.server
        .borrow_mut()
        .authority(Command::SetConnection {
            participant: ParticipantId(3),
            connection: Connection::Disconnected,
        })
        .unwrap();
    t.settle(400, &mut [&mut ha, &mut hb]);
    open_players(&mut ha);
    assert!(there(&ha, "Person.2") && there(&ha, "Person.3"));
    assert!(!there(&ha, "Person.4"), "a bot's row has no controls");
    press(&mut ha, "HostOptions");
    assert!(there(&ha, "CoHost.2") && there(&ha, "CoHost.3") && !there(&ha, "CoHost.4"));
    assert!(!has(&ha, "robo"));
    // Away: a co-host still, never the host.
    press(&mut ha, "MakeHost.3");
    assert_eq!(top(&ha), "room-host", "nothing is asked");
    press(&mut ha, "CoHost.3");
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert_eq!(role_of(&view(&eb), 3), "co_host");
    press(&mut ha, "Close");
    press(&mut ha, "Close");
}

/// The succession on the screens: the owner leaves and the room passes
/// to the co-host, whose view changes hands by the one swap (their own
/// list coming in, the bars kept); the member's rows name the new host;
/// the one before comes back a co-host, following, with Pick songs.
#[test]
fn a_room_passed_on_changes_hands_on_everyones_screens() {
    let t = Three::new(true);
    let (ea, eb, ec) = (env(), env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert!(view(&ea).host && !view(&eb).host && list_shows(&hb));
    t.alice.borrow_mut().leave();
    t.settle(400, &mut [&mut hb, &mut hc]);
    t.settle(400, &mut [&mut hb, &mut hc]);
    let (b, c) = (view(&eb), view(&ec));
    assert_eq!(b.online.as_ref().unwrap().role, "owner");
    assert!(b.host && b.manages_hosts && list_shows(&hb));
    assert_eq!(c.status, "bob is choosing the first song.");
    assert_eq!((role_of(&c, 2), c.picker), ("owner".into(), Some(2)));
    assert!(!c.members.iter().any(|m| m.id == 1), "alice is gone");
    assert_eq!(row_marks(&hc, "bob"), Some(vec!["Host", "Picking"]));
    // Bob's link is as it was: the room did not close.
    assert_eq!(b.online.as_ref().unwrap().link, "connected");
}

/// What a room's screen asked of its shell about leaving: `leave` (the
/// home, the room kept) or `discard` (the room forgotten).
type Calls = Rc<RefCell<Vec<&'static str>>>;

/// [`shell`], its leaving kept in `calls` (the screen stays up: a test
/// looks at it after).
fn leaving_shell(room: &SharedRoom, orders: &Orders, calls: &Calls) -> RoomShell {
    let inner = shell(room, orders);
    let calls = calls.clone();
    Rc::new(move |call, cx| match call {
        RoomCall::Leave => calls.borrow_mut().push("leave"),
        RoomCall::Discard => calls.borrow_mut().push("discard"),
        other => inner(other, cx),
    })
}

fn asked(h: &Harness) -> bool {
    top(h) == crate::LEAVE_QUESTION
}

/// CPU practice never asks before it is left (the maintainer,
/// 2026-11-12: "even silently dropping the match is fine … a prompt
/// would be annoying"). Between matches Back leaves at once, the room
/// kept, as it was. With a match running every way out leaves at once
/// too, with no question, and the practice and its unfinished match are
/// forgotten: Escape, Backspace, the header's Back, a controller's Back,
/// More's Leave room.
#[test]
fn practice_never_asks_and_forgets_a_match_left_running() {
    use crate::nav::MenuAction;
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let (orders, calls) = (Orders::default(), Calls::default());
    let screen = |room: &SharedRoom| {
        sample::room_select(&env, room.clone(), library("dance-single"))
            .with_room(room.clone(), leaving_shell(room, &orders, &calls))
    };
    let mut h = harness();
    h.push(screen(&room));
    h.run(0.5);
    // No match: nothing guarded, Back leaves at once, the room kept.
    assert_eq!(view(&env).leave_cost, None);
    assert!(!h.ui.guards_leaving());
    h.key("Escape", "Escape");
    h.run(0.3);
    assert!(!asked(&h));
    assert_eq!(*calls.borrow(), ["leave"]);
    // A match running: still nothing asked or guarded (the window's
    // close, the tab's and the browser's Back are then as anywhere), and
    // each way out forgets the practice.
    let s = &library("dance-single").songs[0];
    type Way = fn(&mut Harness);
    let ways: [(&str, Way); 5] = [
        ("Escape", |h| {
            h.key("Escape", "Escape");
        }),
        ("Backspace", |h| {
            h.key("Backspace", "Backspace");
        }),
        ("the header's Back", |h| {
            h.tap(PointerKind::Mouse, "Back");
        }),
        ("a controller's Back", |h| {
            h.pad(MenuAction::Back, true);
            h.pad(MenuAction::Back, false);
        }),
        ("More's Leave room", |h| {
            h.tap(PointerKind::Mouse, "More");
            h.run(0.5);
            h.tap(PointerKind::Mouse, "Item.leave");
        }),
    ];
    for (how, leave) in ways {
        calls.borrow_mut().clear();
        let room = RoomClient::shared(0, 1);
        room.borrow_mut().set_rules_seen(true);
        room.borrow_mut().pick(s, &s.charts[0]).unwrap();
        assert!(room.borrow().state().phase.kind().match_running());
        let mut h = harness();
        h.push(screen(&room));
        h.run(0.5);
        let v = view(&env);
        assert_eq!(v.leave_cost, None, "{how}");
        assert_eq!(v.leave_text, None, "{how}");
        assert!(!h.ui.guards_leaving(), "{how}");
        leave(&mut h);
        h.run(0.5);
        assert!(!asked(&h) && !view(&env).leave_open, "{how}: asked");
        assert!(!has(&h, "Leave the room?"), "{how}: {:?}", h.texts());
        assert_eq!(*calls.borrow(), ["discard"], "{how}: forgotten");
    }
    // After the match (stopped): kept on Back, as between matches.
    calls.borrow_mut().clear();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    room.borrow_mut().pick(s, &s.charts[0]).unwrap();
    room.borrow_mut().stop_match().unwrap();
    assert_eq!(room.borrow().leave_cost(), None);
    let mut h = harness();
    h.push(screen(&room));
    h.run(0.5);
    // (A match stopped before any stage was finished has no results to
    // pop up; closed if they do.)
    for _ in 0..3 {
        if top(&h) == "select" {
            break;
        }
        h.key("Escape", "Escape");
        h.run(0.5);
    }
    assert_eq!(top(&h), "select");
    assert!(calls.borrow().is_empty());
    h.key("Escape", "Escape");
    h.run(0.3);
    assert_eq!(*calls.borrow(), ["leave"]);
}

/// Asking before leaving, an online room: its host always (what the room
/// will do, by name where there is one), a member only while a match is
/// running; each case's sentence; Leave tells the room and the room does
/// what was said; nothing is asked once the link has ended.
#[test]
fn an_online_room_asks_its_host_always_and_the_others_during_a_match() {
    use ddi_room::fake::Fault;
    use ddi_room::{Command, ParticipantId};
    let t = Three::new(false);
    let (ea, eb, ec) = (env(), env(), env());
    let (orders, calls) = (Orders::default(), Calls::default());
    let select = |e: &Env, room: &SharedRoom, title: &str| {
        let mut h = harness();
        h.push(
            sample::room_select(e, room.clone(), songs_of(&[title]))
                .with_room(room.clone(), leaving_shell(room, &orders, &calls)),
        );
        h
    };
    let mut ha = select(&ea, &t.alice, "Alpha One");
    let mut hb = select(&eb, &t.bob, "Bravo One");
    let mut hc = select(&ec, &t.carol, "Charlie One");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    let cost = |e: &Env| view(e).leave_cost;
    let text = |e: &Env| view(e).leave_text.unwrap_or_default();
    // The host, between matches: the room passes to whoever joined first.
    assert_eq!(cost(&ea).as_deref(), Some("host_pass"));
    assert_eq!(text(&ea), "You are the host. bob will become the host.");
    assert!(ha.ui.guards_leaving());
    // A member between matches: nothing, and nothing guarded.
    assert_eq!((cost(&eb), cost(&ec)), (None, None));
    assert!(!hb.ui.guards_leaving());
    // A co-host comes first.
    t.alice.borrow_mut().set_co_host(ParticipantId(3), true).unwrap();
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(text(&ea), "You are the host. carol will become the host.");
    assert_eq!(cost(&ec), None, "a co-host between matches is not asked");
    // The setting says Close.
    t.alice
        .borrow_mut()
        .set_host_leaves(ddi_room::HostLeaves::Close)
        .unwrap();
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(cost(&ea).as_deref(), Some("host_close"));
    assert_eq!(text(&ea), "You are the host. The room will close for everyone.");
    t.alice
        .borrow_mut()
        .set_host_leaves(ddi_room::HostLeaves::PassOn)
        .unwrap();
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);

    // A match running (the host picked; the song is being shared).
    let song = songs_of(&["Alpha One"]).songs.remove(0);
    t.alice.borrow_mut().pick(&song, &song.charts[0]).unwrap();
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert!(t.server.borrow().state().phase.kind().match_running());
    assert_eq!(
        text(&ea),
        "You are the host. carol will become the host, and the match goes on without you."
    );
    assert_eq!(cost(&eb).as_deref(), Some("playing"));
    assert_eq!(
        text(&eb),
        "You are in the match in progress. It goes on without you, and you score nothing for the stages you miss."
    );
    assert!(hb.ui.guards_leaving());
    // Someone who is not in the match: the one choosing its songs, a
    // co-host, and a member who only watches.
    t.server.borrow_mut().rewrite(|s| {
        let m = s.current.as_mut().unwrap();
        m.roster.remove(&ParticipantId(2));
        m.roster.remove(&ParticipantId(3));
        // Nobody seated during this match (revision 15's joining during
        // a match would seat them again for its stage not begun).
        m.rules.mid_match_entry = false;
    });
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(cost(&eb), None, "a member not in the match");
    assert_eq!(cost(&ec).as_deref(), Some("co_host"));
    assert_eq!(
        text(&ec),
        "You are a co-host. The match in progress goes on without you."
    );
    t.carol.borrow_mut().take_pick().unwrap();
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert_eq!(cost(&ec).as_deref(), Some("picking"));
    assert_eq!(
        text(&ec),
        "You are choosing the songs. The host will choose them instead, and the match goes on without you."
    );
    // The member's Back leaves at once, the room told; the co-host's
    // asks, and Stay keeps them in it.
    hb.key("Escape", "Escape");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert!(!asked(&hb));
    assert_eq!(*calls.borrow(), ["discard"]);
    assert!(t.server.borrow().state().member(ParticipantId(2)).unwrap().left);
    calls.borrow_mut().clear();
    hc.key("Escape", "Escape");
    hc.run(0.3);
    assert!(asked(&hc));
    assert_eq!(hc.ui.focused(), Some("Cancel"));
    hc.key("Escape", "Escape");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    assert!(!asked(&hc) && calls.borrow().is_empty());
    assert!(!t.server.borrow().state().member(ParticipantId(3)).unwrap().left);
    assert_eq!(view(&ec).picker, Some(3), "still choosing");
    // The host leaves: asked, then the room does what was said.
    let revision = t.server.borrow().state().revision;
    ha.key("Backspace", "Backspace");
    ha.run(0.3);
    assert!(asked(&ha));
    assert!(
        ha.texts()
            .iter()
            .any(|t| t.starts_with("You are the host. carol will become")),
        "{:?}",
        ha.texts()
    );
    assert_eq!(t.server.borrow().state().revision, revision, "nothing sent yet");
    press(&mut ha, "Confirm");
    t.settle(400, &mut [&mut hc]);
    assert_eq!(*calls.borrow(), ["discard"]);
    let s = t.server.borrow().state().clone();
    assert!(s.member(ParticipantId(1)).unwrap().left);
    assert_eq!(s.owner().map(|m| m.id), Some(ParticipantId(3)));
    assert!(s.phase.kind().match_running(), "the match goes on");
    assert_eq!(view(&ec).online.unwrap().role, "owner");
    // The new host, alone now: the room will close; and it does.
    assert_eq!(cost(&ec).as_deref(), Some("host_alone"));
    assert_eq!(text(&ec), "You are the only one here. The room will close.");
    calls.borrow_mut().clear();
    press(&mut hc, "More");
    press(&mut hc, "Item.leave");
    assert!(asked(&hc));
    press(&mut hc, "Confirm");
    t.step(400);
    assert_eq!(*calls.borrow(), ["discard"]);
    assert_eq!(
        t.server.borrow().state().closed,
        Some(ddi_room::Closure::HostLeft)
    );

    // A link that ended asks nothing: the room closed under its host.
    let t = Three::new(false);
    let ea = env();
    let calls = Calls::default();
    let mut ha = harness();
    ha.push(
        sample::room_select(&ea, t.alice.clone(), songs_of(&["Alpha One"]))
            .with_room(t.alice.clone(), leaving_shell(&t.alice, &orders, &calls)),
    );
    t.settle(400, &mut [&mut ha]);
    assert!(ha.ui.guards_leaving());
    t.server.borrow_mut().fault(
        ParticipantId(1),
        Fault::Close(ddi_room::online::close::ROOM_CLOSED),
    );
    t.settle(400, &mut [&mut ha]);
    assert_eq!(view(&ea).online.unwrap().link, "closed");
    assert_eq!(cost(&ea), None);
    assert!(!ha.ui.guards_leaving());
    ha.key("Escape", "Escape");
    ha.run(0.3);
    assert!(!asked(&ha));
    assert_eq!(*calls.borrow(), ["discard"]);
    let _ = Command::Leave;
}

/// The window asked to close (desktop's close button and Quit,
/// `CLOSE_REQUESTED`): the room's screen asks, the stage's prompt too;
/// Stay keeps the game; Leave tells the room and quits once it has
/// answered. Where nothing guards the screen the shell is not held.
#[test]
fn a_close_request_asks_and_quits_only_on_leave() {
    use crate::UiRequest;
    let quits = |h: &Harness| h.requested(|r| matches!(r, UiRequest::Quit));
    let close = |h: &mut Harness| {
        h.ui.broadcast(crate::Message::new(crate::CLOSE_REQUESTED));
        h.run(0.3);
    };
    // Practice with a match running, on its song select: nothing guards
    // it (the shell quits at once, as anywhere); told all the same, it
    // asks nothing and quits.
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let (orders, calls) = (Orders::default(), Calls::default());
    let s = &library("dance-single").songs[0];
    room.borrow_mut().pick(s, &s.charts[0]).unwrap();
    let mut h = harness();
    h.push(
        sample::room_select(&env, room.clone(), library("dance-single"))
            .with_room(room.clone(), leaving_shell(&room, &orders, &calls)),
    );
    h.run(0.5);
    assert!(!h.ui.guards_leaving());
    close(&mut h);
    assert!(!asked(&h));
    assert_eq!(quits(&h), 1);

    // Its stage's prompt: the same.
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().pick(s, &s.charts[0]).unwrap();
    let order = room.borrow_mut().take_stage_order().unwrap();
    let state = Rc::new(RefCell::new(PromptState::default()));
    let mut h = harness();
    h.push(
        PromptScreen::new(env.clone(), state, Rc::new(|_, _| {}))
            .with_room(room.clone(), order.stage, shell(&room, &orders)),
    );
    h.run(0.5);
    assert!(!h.ui.guards_leaving());
    close(&mut h);
    assert!(!asked(&h));
    assert_eq!(quits(&h), 1);

    // An online room's host: asked; Stay keeps the room; asked again
    // while the question is open, it stays one (the shell closes without
    // it); Leave tells the room, then the game quits.
    let t = Three::new(true);
    let ea = env.clone();
    let mut ha = harness();
    ha.push(
        sample::room_select(&ea, t.alice.clone(), songs_of(&["Alpha One"]))
            .with_room(t.alice.clone(), leaving_shell(&t.alice, &orders, &calls)),
    );
    t.settle(400, &mut [&mut ha]);
    assert!(ha.ui.guards_leaving());
    close(&mut ha);
    assert!(asked(&ha) && has(&ha, "You are the host. bob will become the host."));
    assert_eq!(quits(&ha), 0);
    close(&mut ha);
    assert_eq!(
        ha.ui
            .layers()
            .iter()
            .filter(|l| l.name == crate::LEAVE_QUESTION)
            .count(),
        1
    );
    press(&mut ha, "Cancel");
    assert_eq!((quits(&ha), top(&ha).as_str()), (0, "select"));
    close(&mut ha);
    press(&mut ha, "Confirm");
    t.settle(400, &mut [&mut ha]);
    ha.run(1.0);
    assert_eq!(quits(&ha), 1, "once the room answered (or a moment passed)");
    assert!(calls.borrow().is_empty(), "the game quits; no home");
    let s = t.server.borrow().state().clone();
    assert!(s.member(ddi_room::ParticipantId(1)).unwrap().left);
    assert_eq!(s.owner().map(|m| m.id), Some(ddi_room::ParticipantId(2)));
}

/// Watching (`watch-v0`): the player chooses Play or Watch for
/// themselves, from More (a controller's way too) and from the Players
/// pop-up's button; their line says Watching; a pick then starts a stage
/// of the CPUs alone at once, its prompt says Watching in Ready's place
/// and readies nothing, has no attack policy, and starts with the room;
/// its order says the player watches.
#[test]
fn a_player_chooses_to_watch_and_the_stage_starts_without_them() {
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    let v = view(&env);
    assert!(!v.watching && v.can_choose_intent, "{v:?}");
    // More, by a controller: Watch only.
    h.pad(crate::nav::MenuAction::More, true);
    h.pad(crate::nav::MenuAction::More, false);
    h.run(0.3);
    assert!(has(&h, "Watch only"), "{:?}", h.texts());
    press(&mut h, "Item.intent");
    assert!(room.borrow().watching());
    assert!(view(&env).watching);
    let me = view(&env)
        .members
        .iter()
        .find(|m| !m.cpu)
        .unwrap()
        .participation
        .clone();
    assert_eq!(me, "watching");
    // The Players pop-up: their line says so, and its button plays again.
    open_players(&mut h);
    assert_eq!(top(&h), "room-players");
    assert!(has(&h, "Watching") && has(&h, "Play"), "{:?}", h.texts());
    // By keys: Left from Close reaches the button, Enter presses it.
    h.key("ArrowLeft", "ArrowLeft");
    h.key("Enter", "Enter");
    h.run(0.3);
    assert!(!room.borrow().watching());
    assert_eq!(top(&h), "room-players", "the pop-up stays");
    assert!(has(&h, "Watch only"), "{:?}", h.texts());
    press(&mut h, super::room_dialogs::INTENT);
    assert!(room.borrow().watching());
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(top(&h), "select");
    // The watching host picks: the match starts with the CPUs alone,
    // committed at once (nobody is waited for), and its prompt opens.
    h.key("Enter", "Enter");
    h.run(0.5);
    let v = view(&env);
    assert_eq!(v.phase, "countdown", "{v:?}");
    assert_eq!(orders.borrow().len(), 1, "the stage's prompt opened");
    let order = orders.borrow()[0].clone();
    assert!(order.watching);
    assert_eq!(order.cpus.len(), 3);
    assert_eq!(order.others, 0);

    // Its prompt: Watching where Ready is, no policy row, the CPUs listed.
    let seen: Rc<RefCell<Vec<PromptChoice>>> = Rc::default();
    let sink = seen.clone();
    let state = Rc::new(RefCell::new(PromptState::default()));
    state.borrow_mut().info.title = "Single Song".into();
    let mut p = harness();
    p.push(
        PromptScreen::new(
            env.clone(),
            state.clone(),
            Rc::new(move |c, _| sink.borrow_mut().push(c)),
        )
        .with_room(room.clone(), order.stage, shell(&room, &orders)),
    );
    p.run(0.3);
    assert!(has(&p, "Watching"), "{:?}", p.texts());
    assert!(!has(&p, "Ready") && !has(&p, "Targeting"), "{:?}", p.texts());
    let cpu = order.cpus[0].name.clone().unwrap();
    assert!(has(&p, &cpu), "{cpu}: {:?}", p.texts());
    // A press readies nothing; the shell is told (its sound).
    press(&mut p, "Start");
    assert!(!room.borrow().ready());
    assert_eq!(*seen.borrow(), [PromptChoice::Ready]);
    // (This harness's clock starts behind the room's: past it, and the
    // countdown.)
    p.run(12.0);
    assert_eq!(
        seen.borrow().last(),
        Some(&PromptChoice::Start),
        "the room started it"
    );
    assert!(room.borrow().stage_started(order.stage));
}

/// Leaving a watched stage's prompt before its start cancels the start
/// (no stage runs unwatched); and a room where everyone watches and no
/// CPU plays says so in a plain sentence.
#[test]
fn a_watcher_leaving_the_prompt_cancels_the_start_and_all_watching_is_refused_plainly() {
    use crate::state::room::{PromptExit, Refusal, RoomView};
    let mut room = RoomClient::new(0, 1);
    room.set_intent(ddi_room::Intent::Watch).unwrap();
    let s = &library("dance-single").songs[0];
    room.pick(s, &s.charts[0]).unwrap();
    let first = room.stages()[0].id;
    assert!(matches!(room.state().phase, Phase::Countdown { .. }));
    assert_eq!(room.view(), RoomView::Prompt(first));
    assert!(room.take_stage_order().unwrap().watching);
    assert_eq!(room.leave_prompt(first), PromptExit::Withdraw);
    assert!(matches!(
        room.state().phase,
        Phase::Preparing { window: None, .. }
    ));
    assert_eq!(room.view(), RoomView::Select);
    // Nothing runs behind song select.
    room.tick(10_000);
    assert!(matches!(
        room.state().phase,
        Phase::Preparing { window: None, .. }
    ));
    // The sentence for a room where nobody plays.
    let text: String = super::room::refusal_text(&Refusal::Room(
        ddi_room::Rejection::NoPlayingHumans,
    ))
    .into();
    assert_eq!(text, "Everyone is watching. Someone has to play.");
}

/// A close request during a stage's play forfeits the stage and comes to
/// its results (the shells: nothing can be asked over a running play);
/// there the question is asked, saying first that the stage was left,
/// then what leaving the room does. Stay keeps the results (the forfeit
/// is not undone); Leave tells the room and the game quits. A stage's
/// results reached the ordinary way ask too, without the first sentence.
/// CPU practice's results ask nothing.
#[test]
fn a_stages_results_ask_before_the_game_closes_and_say_the_stage_was_left() {
    use super::data::ResultsKind;
    use super::results::{ResultsActions, ResultsScreen};
    use crate::UiRequest;
    let quits = |h: &Harness| h.requested(|r| matches!(r, UiRequest::Quit));
    let close = |h: &mut Harness| {
        h.ui.broadcast(crate::Message::new(crate::CLOSE_REQUESTED));
        h.run(0.3);
    };
    let env = env();
    let results = |room: &SharedRoom, quit: bool| {
        let mut data = sample::results();
        data.kind = ResultsKind::Stage;
        data.quit = quit;
        ResultsScreen::new(env.clone(), data, ResultsActions::default())
            .with_room(room.clone(), ddi_room::StageId(1))
    };
    // An online room's host, on the results of a stage they left.
    let t = Three::new(true);
    let mut h = harness();
    h.push(results(&t.alice, true));
    t.settle(400, &mut [&mut h]);
    assert!(h.ui.guards_leaving());
    close(&mut h);
    assert!(asked(&h), "{}", top(&h));
    let texts = h.texts();
    let line = |want: &str| texts.iter().position(|t| t == want);
    let (left, cost) = (
        line("You left this stage: no points for it."),
        line("You are the host. bob will become the host."),
    );
    assert!(left.is_some() && cost.is_some() && left < cost, "{texts:?}");
    assert_eq!(h.ui.focused(), Some("Cancel"), "Stay is chosen first");
    // Stay: the results as they were.
    h.key("Escape", "Escape");
    h.run(0.3);
    assert_eq!((quits(&h), top(&h).as_str()), (0, "results"));
    // Leave: the room told, then the game quits.
    close(&mut h);
    press(&mut h, "Confirm");
    t.settle(400, &mut [&mut h]);
    h.run(1.0);
    assert_eq!(quits(&h), 1);
    let s = t.server.borrow().state().clone();
    assert!(s.member(ddi_room::ParticipantId(1)).unwrap().left);
    // Reached the ordinary way: asked without the stage's sentence.
    let t = Three::new(true);
    let mut h = harness();
    h.push(results(&t.alice, false));
    t.settle(400, &mut [&mut h]);
    close(&mut h);
    assert!(asked(&h));
    assert!(!has(&h, "You left this stage: no points for it."));
    assert!(has(&h, "You are the host. bob will become the host."));
    // CPU practice: nothing guarded, nothing asked.
    let room = RoomClient::shared(0, 1);
    let s = &library("dance-single").songs[0];
    room.borrow_mut().pick(s, &s.charts[0]).unwrap();
    let mut h = harness();
    h.push(results(&room, true));
    h.run(0.5);
    assert!(!h.ui.guards_leaving());
    close(&mut h);
    assert!(!asked(&h));
    assert_eq!(quits(&h), 1);
}

/// The browser's Back during an online stage's play (the web): the stage
/// is forfeited and watched on, and once its results are up the room's
/// question is asked by itself, saying first that the stage was left
/// (`ResultsScreen::after_back`). Stay keeps the results (and they are
/// not asked again); Leave tells the room and leaves it through the
/// shell (the home). CPU practice's results ask nothing.
#[test]
fn a_stages_results_after_the_browsers_back_ask_and_leave_only_on_leave() {
    use super::data::ResultsKind;
    use super::results::{ResultsActions, ResultsScreen};
    let env = env();
    let left: Rc<RefCell<u32>> = Rc::default();
    let shell = |left: &Rc<RefCell<u32>>| -> RoomShell {
        let left = left.clone();
        Rc::new(move |call, _cx| {
            if matches!(call, RoomCall::Leave | RoomCall::Discard) {
                *left.borrow_mut() += 1;
            }
        })
    };
    let results = |room: &SharedRoom| {
        let mut data = sample::results();
        data.kind = ResultsKind::Stage;
        data.quit = true;
        ResultsScreen::new(env.clone(), data, ResultsActions::default())
            .with_room(room.clone(), ddi_room::StageId(1))
            .after_back(shell(&left))
    };
    let t = Three::new(true);
    let mut h = harness();
    h.push(results(&t.alice));
    t.settle(400, &mut [&mut h]);
    h.run(0.3);
    assert!(asked(&h), "asked by itself: {}", top(&h));
    let texts = h.texts();
    let line = |want: &str| texts.iter().position(|t| t == want);
    assert!(
        line("You left this stage: no points for it.") < line("You are the host. bob will become the host."),
        "{texts:?}"
    );
    assert_eq!(h.ui.focused(), Some("Cancel"), "Stay is chosen first");
    // Stay: the results, not asked again.
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(top(&h), "results");
    assert!(!asked(&h));
    assert_eq!(*left.borrow(), 0);
    // Asked again by a second Back's way: the results' own question (the
    // close request's path) and Leave: the room told and left.
    h.ui.broadcast(crate::Message::new(crate::CLOSE_REQUESTED));
    h.run(0.3);
    assert!(asked(&h));
    let t2 = Three::new(true);
    let mut h = harness();
    h.push(results(&t2.alice));
    t2.settle(400, &mut [&mut h]);
    h.run(0.3);
    press(&mut h, "Confirm");
    t2.settle(400, &mut [&mut h]);
    h.run(0.5);
    assert_eq!(*left.borrow(), 1, "left through the shell");
    let s = t2.server.borrow().state().clone();
    assert!(s.member(ddi_room::ParticipantId(1)).unwrap().left, "the room told");
    // CPU practice: nothing asked.
    let room = RoomClient::shared(0, 1);
    let s = &library("dance-single").songs[0];
    room.borrow_mut().pick(s, &s.charts[0]).unwrap();
    let mut h = harness();
    h.push(results(&room));
    h.run(0.5);
    assert!(!asked(&h));
    assert_eq!(*left.borrow(), 1);
}

/// A private online room that plays live (the maintainer, 2026-11-13):
/// This room shows Attacks On by default, and the host turns them Off
/// (the summary then says "No attacks"). A room that does not play live
/// keeps its row as before (tested above).
#[test]
fn a_live_online_rooms_attacks_are_on_by_default_and_this_room_turns_them_off() {
    use super::room::rules_words;
    use crate::state::online::tests::room::{client, person, song, tick};
    use crate::state::room::StageRules;
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default().with_live(),
        clock.clone(),
    )
    .shared();
    server
        .borrow_mut()
        .join(Identity::new("dev:bob"), "bob", Intent::Play)
        .unwrap();
    assert!(server.borrow().state().next.rules.attacks());
    let alice = Rc::new(RefCell::new(client(
        &server,
        person(&server, "alice"),
        "alice",
        1_000,
    )));
    let step = |ms: u64| tick(&clock, &mut [&mut alice.borrow_mut()], ms);
    let ea = env();
    let orders = Orders::default();
    let mut data = library("dance-single");
    data.songs.insert(0, song());
    let uploads = Uploads::default();
    let mut ha = harness();
    ha.push(
        sample::room_select(&ea, alice.clone(), data)
            .with_room(alice.clone(), shell_with(&alice, &orders, &uploads)),
    );
    step(400);
    step(400);
    ha.run(0.3);
    assert!(alice.borrow().plays_live());
    assert!(view(&ea).attacks_offered);
    assert!(alice.borrow().attacks_on());
    use super::options_room::testing;
    settings(&mut ha);
    assert_eq!(testing::value(&mut ha, &ea, "room.attacks"), "On");
    testing::step(&mut ha, &ea, "room.attacks", -1);
    assert_eq!(testing::value(&mut ha, &ea, "room.attacks"), "Off");
    testing::press(&mut ha, &ea, super::options_room::APPLY, 1);
    ha.key("Escape", "Escape");
    step(200);
    step(200);
    ha.run(0.3);
    assert!(!alice.borrow().attacks_on());
    assert!(!server.borrow().state().next.rules.attacks());
    let words = {
        let r = alice.borrow();
        String::from(rules_words(
            &StageRules::of(r.rules()),
            r.attacks_offered().then(|| r.rules().attacks()),
        ))
    };
    assert_eq!(words, "DDI · No attacks");
}

/// CPUs in an online room (`ddi_room::live::cpus`, `online-cpus-v0`):
/// This room offers the roster as practice's where the room plays live;
/// the roster saved keeps the room's seats for people still to come; a
/// room that does not play live is offered none and sent none.
#[test]
fn an_online_rooms_rules_offer_the_roster_where_it_plays_live() {
    use ddi_room::RoomPolicy;
    for (policy, offered) in [
        (RoomPolicy::default().with_live(), true),
        (RoomPolicy::default(), false),
    ] {
        let p = policy.clone();
        let t = Three::over(move |s| s.policy = p, false);
        let (ea, eb, ec) = (env(), env(), env());
        let orders = Orders::default();
        let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
        let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
        let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
        t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
        use super::options_room::{APPLY, CPUS, testing};
        settings(&mut ha);
        assert_eq!(testing::has(&ea, CPUS), offered, "{policy:?}");
        if !offered {
            ha.key("Escape", "Escape");
            ha.run(0.5);
            continue;
        }
        testing::press(&mut ha, &ea, CPUS, 0);
        assert_eq!(top(&ha), "room-roster");
        press(&mut ha, "AddRandom");
        press(&mut ha, "AddRandom");
        press(&mut ha, "Done");
        testing::press(&mut ha, &ea, APPLY, 1);
        ha.key("Escape", "Escape");
        t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
        let server = t.server.borrow().state().clone();
        assert_eq!(server.next.rules.cpu.roster.len(), 2);
        assert_eq!(
            server.next.rules.seats,
            RoomPolicy::INITIAL_COMPETITOR_CAP,
            "the seats kept for people still to come"
        );
        // Everyone sees them, as stars, never as Bot.
        for (room, h) in [(&t.alice, &ha), (&t.bob, &hb), (&t.carol, &hc)] {
            assert!(room.borrow().has_cpus());
            assert!(!h.texts().iter().any(|x| x.contains("Bot")), "{:?}", h.texts());
        }
    }
}

/// The player's own name and its "You" badge at narrow widths: both where
/// both fit; the badge dropped first, the name whole; only then the name
/// cut (round D, item 5).
#[test]
fn the_you_badge_goes_before_the_name_is_cut() {
    let env = env();
    let name = "alice_the_long";
    let full = crate::look::mono_width(name, 15.0);
    let chip = super::room::badge_width(15.0);
    let named = |room: f32| {
        let (parts, w) =
            super::room::name_and_badge(&env, "N", name, true, (15.0, 600, "Text"), [0.0, 0.0], room);
        let names: Vec<String> = parts.iter().map(|a| a.name.clone()).collect();
        (names, w)
    };
    let (both, w) = named(full + chip + 1.0);
    assert_eq!(both, ["N", "N.Badge", "N.BadgeText"]);
    assert!((w - (full + chip)).abs() < 0.01);
    let (dropped, w) = named(full + chip - 1.0);
    assert_eq!(dropped, ["N"], "the badge goes first");
    assert!((w - full).abs() < 0.01, "the name whole");
    let (cut, w) = named(full - 20.0);
    assert_eq!(cut, ["N"]);
    assert!(w < full, "then the name is cut");
    // Nobody else's row has one.
    let (none, _) =
        super::room::name_and_badge(&env, "N", name, false, (15.0, 600, "Text"), [0.0, 0.0], 999.0);
    assert_eq!(none.len(), 1);
}

/// A pick backed out of (follow-up round F, item 2): the picker's prompt
/// left, the room back to choosing with stage 1 not played, This room's
/// change lands on stage 1 (it said stage 2 before the fix), and
/// stage 1's prompt then carries the changed rules; picked again, a
/// change lands on stage 2 as before.
#[test]
fn a_pick_backed_out_of_leaves_the_rules_for_stage_one() {
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    h.key("Enter", "Enter");
    h.run(0.3);
    let order1 = orders.borrow_mut().pop().expect("a prompt");
    use super::options_room::{APPLY, testing};
    settings(&mut h);
    assert_eq!(testing::value(&mut h, &env, "room.dest"), "From stage 2", "picked: the stage after");
    h.key("Escape", "Escape");
    h.run(0.5);
    // Backed out of the prompt: the match runs, stage 1 unplayed.
    room.borrow_mut().leave_prompt(order1.stage);
    h.run(0.3);
    assert!(room.borrow().state().current.is_some());
    settings(&mut h);
    assert_eq!(testing::value(&mut h, &env, "room.dest"), "From stage 1");
    testing::step(&mut h, &env, "room.difficulty", 1);
    testing::press(&mut h, &env, APPLY, 2);
    h.key("Escape", "Escape");
    h.run(0.5);
    let r = room.borrow();
    let m = r.state().current.clone().unwrap();
    assert_eq!(m.rules_for(order1.stage).difficulty, ddi_room::MatchDifficulty::Hard);
    drop(r);
    // Picked again: its prompt plays under them; a change lands on 2.
    h.key("Enter", "Enter");
    h.run(0.3);
    let again = orders.borrow_mut().pop().expect("a prompt again");
    assert_eq!(again.stage, order1.stage);
    assert_eq!(again.rules.difficulty, ddi_room::MatchDifficulty::Hard);
    assert_eq!(room.borrow().rules_land_on().map(|(_, n)| n), Some(2));
}

/// The same online (over the fake server): stage 1 picked, its share up,
/// a member loaded and ready for it, then the picker backed out and
/// another song rests under the spotlight, shared: a co-host's This room
/// says From stage 1, and the change lands there for everyone.
#[test]
fn an_online_pick_backed_out_of_leaves_the_rules_for_stage_one() {
    use ddi_room::{
        Actor, ChartKey, Command, ContentId, ContentStatus, Loading, Millis, ParticipantId,
        SongKey,
    };
    let content = |n: u32| ContentId {
        song: SongKey::new(format!("song-{n}")),
        chart: ChartKey::new(format!("digest-{n}")),
    };
    let t = Three::new(true);
    let (ea, eb, ec) = (env(), env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    t.server.borrow_mut().rewrite(move |s| {
        let by = |s: &mut ddi_room::RoomState, who: u64, cmd: Command| {
            let rev = s.revision;
            s.apply(Actor::Member(ParticipantId(who)), Some(rev), &cmd, Millis(1_000))
                .unwrap();
        };
        by(s, 1, Command::Pick { content: content(1), card: None });
        let stage = s.upcoming_stage().unwrap();
        s.apply(
            Actor::Authority,
            None,
            &Command::SetContentStatus {
                stage,
                status: ContentStatus::Available,
                share: Some("share-1".into()),
            },
            Millis(1_000),
        )
        .unwrap();
        let rev = s.stage(stage).unwrap().readiness_rev;
        by(s, 3, Command::ReportLoading { stage, readiness_rev: rev, loading: Loading::Loaded });
        by(s, 3, Command::SetReady { stage, readiness_rev: rev, ready: true });
        by(s, 1, Command::CancelStart { stage });
        by(s, 1, Command::Spotlight { content: Some(content(2)), card: None });
    });
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    use super::options_room::{APPLY, testing};
    settings(&mut hb);
    assert_eq!(testing::value(&mut hb, &eb, "room.dest"), "From stage 1");
    testing::step(&mut hb, &eb, "room.boos", 1);
    // A co-host: Apply and restart is the owner's and theirs (Stop
    // match): the bar's last button is Apply.
    let i = super::options_room::card_index(&eb, APPLY);
    let last = (0..4).filter(|k| there(&hb, &format!("Option{i}.Button{k}"))).count() - 1;
    testing::press(&mut hb, &eb, APPLY, last);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    let server = t.server.borrow().state().clone();
    let m = server.current.as_ref().unwrap();
    assert!(m.rules_for(m.stages[0].id).boos, "stage 1 under them");
}

/// `hosted-deadline-v2` (follow-up round F, item 3) on everyone's screens:
/// after the pick the status line says how many the room waits for to
/// load and the grace's seconds, a slow loader's row says Loading, the
/// prompt's rows too; once everyone has loaded the line is the Ready
/// countdown's 15 s.
#[test]
fn everyone_sees_who_is_loading_and_then_the_ready_countdown() {
    use crate::state::online::tests::room::{client, person, prepare, song, tick, upload};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let mut policy = RoomPolicy::default();
    policy.readiness.window_ms = 15_000;
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        policy,
        clock.clone(),
    )
    .shared();
    for who in ["bob", "carol"] {
        server
            .borrow_mut()
            .join(Identity::new(format!("dev:{who}")), who, Intent::Play)
            .unwrap();
    }
    let mk = |who: &'static str| Rc::new(RefCell::new(client(&server, person(&server, who), who, 1_000)));
    let (alice, bob, carol) = (mk("alice"), mk("bob"), mk("carol"));
    let step = |ms: u64| {
        tick(
            &clock,
            &mut [&mut alice.borrow_mut(), &mut bob.borrow_mut(), &mut carol.borrow_mut()],
            ms,
        )
    };
    step(400);
    let s = song();
    alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
    step(400);
    upload(&server, &mut alice.borrow_mut(), "abc12345");
    step(400);
    // Alice and bob load; carol's device is slow.
    prepare(&mut alice.borrow_mut());
    prepare(&mut bob.borrow_mut());
    step(400);
    let line: String = super::room::status(&bob.borrow()).into();
    assert!(line.starts_with("Waiting for 1 player to load · "), "{line}");
    assert!(line.ends_with(" s"), "{line}");
    let seconds = super::room::seconds_left(&bob.borrow()).unwrap();
    assert!((43..=45).contains(&seconds), "{seconds}");
    let rows = super::room::player_rows(&bob.borrow());
    let carol_row = rows.iter().find(|r| r.name == "carol").expect("carol's row");
    assert_eq!(carol_row.state, "Loading", "{rows:?}");
    // The prompt says so too.
    let order = bob.borrow_mut().take_stage_order().unwrap();
    let orders = Orders::default();
    let eb = env();
    let mut hb = harness();
    hb.push(
        PromptScreen::new(
            eb.clone(),
            Rc::new(RefCell::new(PromptState::default())),
            Rc::new(|_, _| {}),
        )
        .with_room(bob.clone(), order.stage, shell(&bob, &orders)),
    );
    hb.run(0.3);
    assert!(has(&hb, "Loading"), "{:?}", hb.texts());
    // Carol loads: the Ready countdown, 15 s.
    prepare(&mut carol.borrow_mut());
    step(400);
    let line: String = super::room::status(&bob.borrow()).into();
    assert!(line.starts_with("Stage 1 starts once everyone is ready · "), "{line}");
    let seconds = super::room::seconds_left(&bob.borrow()).unwrap();
    assert!((14..=15).contains(&seconds), "{seconds}");
}

/// Round D1: a room the server's operator closed says so to its members
/// ("The room was closed.", not "This room has closed."), on the status
/// line of everyone in it, and asks nothing more of them; a room that
/// ended under its host says what it said before.
#[test]
fn a_room_closed_by_the_operator_says_so_to_its_members() {
    let t = Three::new(false);
    t.step(400);
    t.server
        .borrow_mut()
        .authority(ddi_room::Command::CloseRoom {
            reason: ddi_room::Closure::ByAdministrator,
        })
        .unwrap();
    t.step(400);
    for room in [&t.alice, &t.bob, &t.carol] {
        let r = room.borrow();
        assert_eq!(r.link_state(), ddi_room::LinkState::Closed);
        assert_eq!(String::from(super::room::status(&r)), "The room was closed.");
    }
    // Under its host (the setting Close, the host leaving): as before.
    let t = Three::new(false);
    t.step(400);
    t.alice
        .borrow_mut()
        .set_host_leaves(ddi_room::HostLeaves::Close)
        .unwrap();
    t.step(400);
    t.alice.borrow_mut().leave();
    t.step(400);
    assert_eq!(String::from(super::room::status(&t.bob.borrow())), "This room has closed.");
}

/// Round D1: why a private room could not be made, each of the server's
/// operator's switches and caps in a sentence of its own (no bare code),
/// any other reason with its code.
#[test]
fn a_room_that_could_not_be_made_says_why_in_a_sentence() {
    use super::online_home::create_problem;
    let said = |code: &str| String::from(create_problem(code));
    assert_eq!(said("new_rooms_paused"), "New rooms are paused for now. Try again later.");
    assert_eq!(
        said("server_busy"),
        "The server has as many rooms as it can hold right now. Try again later."
    );
    assert_eq!(
        said("too_many_rooms"),
        "You already host as many rooms as one person can at once. Close one, or try again later."
    );
    assert_eq!(said("room_name"), "Couldn't make the room (room_name).");
}

/// PIN (simplify, round 2): the room's song select and its pop-ups (Rules,
/// Add CPUs, Players, Standings, an online host's options) draw exactly
/// what they drew before their parts were shared: a hash of each draw
/// list (its fractions rounded, `crate::testing::rounded`: a CPU's stars
/// are drawn round), recorded on the code before. The online ones again
/// in feedback round H: the player's "You" badge moved onto its name's
/// line; the Rules pop-up's (and the Add CPU pop-up's over it) for
/// Adaptive's sentence (`adaptive-v3`, and again for `adaptive-v4`'s in
/// round D1), nothing else. Every one but the follower's again in round W
/// (favorites): the picker's song select under them draws the song's
/// heart and the footer's F; a follower's draws neither.
/// Round DC moved them all: the room's balance (squares of 208, a
/// players panel of 168, the list wider) under every pop-up, and the
/// rows' own fix.
#[test]
fn the_rooms_screens_draw_as_pinned() {
    use ddi_room::{Finish, Finisher};
    use std::hash::{DefaultHasher, Hash, Hasher};
    let hash = |h: &Harness| {
        let mut s = DefaultHasher::new();
        crate::testing::rounded(&format!("{:?}", h.drawn)).hash(&mut s);
        s.finish()
    };
    let mut got: Vec<(&str, u64)> = Vec::new();
    let e = env();
    let room: SharedRoom = Rc::new(RefCell::new(RoomClient::new(0, 1)));
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&e, room.clone(), "dance-single", &orders));
    h.run(2.0);
    got.push(("select", hash(&h)));
    settings(&mut h);
    h.run(2.0);
    got.push(("settings", hash(&h)));
    super::options_room::testing::press(&mut h, &e, super::options_room::CPUS, 0);
    h.run(2.0);
    got.push(("roster", hash(&h)));
    press(&mut h, "AddCustom");
    h.run(2.0);
    got.push(("add", hash(&h)));
    press(&mut h, "Inc.level");
    h.run(2.0);
    got.push(("add-level", hash(&h)));
    press(&mut h, "Close");
    h.run(2.0);
    press(&mut h, "Done");
    h.run(2.0);
    h.key("Escape", "Escape");
    h.run(2.0);
    open_players(&mut h);
    h.run(2.0);
    got.push(("players", hash(&h)));
    press(&mut h, "Close");
    h.run(2.0);
    // A stage played: its standings.
    h.key("Enter", "Enter");
    h.run(0.3);
    let order = orders.borrow_mut().pop().expect("a prompt");
    room.borrow_mut().set_ready(true).unwrap();
    h.run(4.0);
    let mut ids: Vec<_> = order.cpus.iter().map(|c| c.participant).collect();
    ids.insert(1, order.me);
    let ranking = ids
        .into_iter()
        .map(|participant| {
            vec![Finisher {
                participant,
                finish: Finish::Survived,
            }]
        })
        .collect();
    room.borrow_mut()
        .report_stage(order.stage, ranking, false)
        .unwrap();
    h.run(2.0);
    // The footer's Enter says the next stage (its words are part of the
    // hints' key since revision 17: they said stage 1 still before).
    assert!(h.texts().iter().any(|t| t == "enter Pick for stage 2"), "{:?}", h.texts());
    got.push(("standings", hash(&h)));
    // An online room's host: its options.
    let t = Three::new(false);
    let (ea, eb, ec) = (env(), env(), env());
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    ha.run(2.0);
    got.push(("online-select", hash(&ha)));
    hb.run(2.0);
    got.push(("online-member", hash(&hb)));
    open_players(&mut ha);
    ha.run(2.0);
    got.push(("online-players", hash(&ha)));
    press(&mut ha, super::room_dialogs::HOST_OPTIONS);
    ha.run(2.0);
    got.push(("roles", hash(&ha)));
    assert_eq!(got, PINNED);
}

/// Round AA (revision 15) moved "rules" (its new rows: Joining during a
/// match; under Adaptive, On the easiest chart) and the two pop-ups drawn
/// over it, "add" and "add-level"; round AC (revision 16) moved the same
/// three (When life runs out, its row under As picked too, and the As
/// picked sentence). Round RL1 (revision 17) moved "standings" (the
/// footer's Enter now says the next stage's number under it) and the
/// online room's four (the two tabs, the empty list's words, a member
/// browsing the room's songs where they followed, Host options' song
/// list rows). Round SLB moved all ten: the room's song select under
/// every one of them is in three parts now (the song's side as solo has
/// it, the list, the players panel at the right). Round TW1 (revision 18)
/// moved "online-players" and the "host" drawn over it: the host's
/// Players pop-up has Moderate at its title's right (practice's has none:
/// "players" stays), and Host options its Twitch rows. Round TW3 moved
/// "host": its "Show my Twitch chat" row shows only under the testing
/// switch now (the test runs without it). Round DB moved "host": its
/// song list's note says hosts and co-hosts may fill the whole list.
/// 2026-11-20 moved all ten: a room's header no longer says "Playing
/// with DDI", and in practice's six the selected row is drawn after the
/// others so that its outline lies over the next row. Round SF moved the
/// online room's four: each tab has a faint plate of its own under its
/// words, so a click on the plate around them is the tab's. Round RL3
/// (revision 21) moved "host": its Who can add songs row, and the list's
/// note under Hosts saying only hosts and co-hosts add songs. Round TW7
/// moved "host": its Show my Twitch chat row, shown to every host, and
/// the line under the Twitch rows saying what it does. Round OC
/// (revision 23) moved "rules" and the two pop-ups drawn over it, "add"
/// and "add-level": Adaptive's sentence says each player starts on their
/// own chart. Round RD moved "host": the line under the Twitch rows
/// saying the next room starts with them as left. Round UL3 moved
/// "host": that Show my Twitch chat line names Options → Multiplayer.
/// Round TU moved the online room's four: the upload notice under the
/// status line and the terms of use's button at the tabs' row's right
/// end. Round ST1 moved all ten: the footer's link says Settings, the
/// Rules pop-up's sentence "their own settings", Host options' Twitch
/// line Settings → Multiplayer, and again in round ST1b: Settings →
/// Battle. Round ST3 moved all of them: the footer's link says Room
/// settings in Rules' place (and its key R among the hints), Settings → This room ("settings") with the
/// CPU opponents' roster over it ("roster", "add" and "add-level" over
/// that) in the Rules pop-up's place, the Players pop-up's Roles in Host
/// options' and Roles ("roles", the people alone) in Host options'.
/// Round ST4 moved "settings" and the three drawn over it ("roster",
/// "add", "add-level"): This room's cards draw their pictures (Stray
/// presses, Attacks and Joining during a match their On/Off drawings, the
/// match's Stages, Shocks per attack and Attacks at once their dials').
/// Round ST5 moved the same four: This room's Explained rules (Timing
/// difficulty, Charts, When life runs out, Points, the attack policy)
/// draw their diagrams on their cards. Round PX-F moved the same four:
/// Stray presses' card is Boos' scene with its ring, Charts' rungs are
/// numbered in their difficulty's colors with Adaptive's way one curve,
/// Points' first place is named and the bars' lengths follow a curve.
/// Round PX-H moved the same four again:
/// This room's Attacks, Shocks per attack, Attacks at once and When life
/// runs out show a stage the game plays (`options_battle`) on their cards
/// in their drawings' place. Round PX-I moved the same four: Play or
/// watch's card and Show my Twitch chat's are a stage the game plays in
/// their drawings' place (`options_battle::intent`, `host_chat`). Round
/// PX-J moved the same four: Joining during a match's card is the room's
/// players panel with someone come in during the match, the panel's
/// pop-over saying when they play. Round PX-K moved the same four: the
/// arrows drawn on Song choice's, If the host leaves', When the list is
/// full's and the attack policy's cards are one shape
/// (`options_cards_art::arrow`); and again: the attack policy's card is
/// a stage the game plays, the player's attack sent where the policy
/// sends it (`options_battle::policy`). Round SR moved "standings" (a first
/// stage's, so no moves): the names further right, after the room a later
/// stage's lines take for their move in the match (a triangle up or down
/// and the places moved, or a dash). Round DA moved the same four as
/// round PX-K did: Joining during a match's card fitted as the room's
/// other pictures are, and Timing difficulty's life gauge outlined by its
/// sprite's own outline rather than four bars. Round BP moved the same
/// four: This room's Stages card is the room's Picks part-way through a
/// match of that many stages (`options_room_art::stages`). Round SM2
/// moved the same four: Settings' cards are cut at their area's edge,
/// where nothing stands with the focus. Round SM4 moved "select" and the
/// two drawn over it, "players" and "standings": practice's chosen row is
/// on the focus line of the list under the status line, 20 px further up.
const PINNED: [(&str, u64); 11] = [
    ("select", 3159143320840399367),
    ("settings", 16164398350622114021),
    ("roster", 12841275685131553966),
    ("add", 7972007899023905651),
    ("add-level", 1875662287431740815),
    ("players", 1871991853773976456),
    ("standings", 4786041735073997159),
    ("online-select", 11709184829505241454),
    ("online-member", 156942511563482286),
    ("online-players", 1607281157864589186),
    ("roles", 15266922521144225413),
];

/// The first `make(k)` whose "You" badge is drawn (the local player's
/// own line), for [`super::test_kit::assert_badge_on_line`].
fn badged(h: &Harness, make: impl Fn(usize) -> String) -> String {
    (0..80)
        .map(make)
        .find(|id| there(h, &format!("{id}.Badge")))
        .unwrap_or_else(|| panic!("no badge drawn: {:?}", h.texts()))
}

/// The "You" badge on its name's line wherever the player's own line has
/// it (feedback round H, item 1): the players panel beside the song, the
/// Players pop-up, the stage's prompt's players and the stage's
/// Standings pop-up, each read from the frame's rects (the results'
/// Standings tab: `results_stage_tests`).
#[test]
fn the_you_badge_sits_on_its_names_line_wherever_players_are_listed() {
    use super::test_kit::assert_badge_on_line;
    use ddi_room::{Finish, Finisher};
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    room.borrow_mut().set_own_name(Some("alice".into()));
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    let own = badged(&h, |k| format!("Players{k}.Name"));
    // The wide layout's panel's names are 13 px (round SLB).
    assert_badge_on_line(&h, None, &own, 13.0);
    open_players(&mut h);
    assert_eq!(top(&h), "room-players");
    let own = badged(&h, |k| format!("Panel{k}.Name"));
    assert_badge_on_line(&h, None, &own, 15.0);
    h.key("Escape", "Escape");
    h.run(0.5);
    // The stage's prompt.
    h.key("Enter", "Enter");
    h.run(0.3);
    let order = orders.borrow_mut().pop().expect("a prompt");
    let mut hp = harness();
    hp.push(
        PromptScreen::new(env.clone(), Rc::new(RefCell::new(PromptState::default())), Rc::new(|_, _| {}))
            .with_room(room.clone(), order.stage, shell(&room, &Orders::default())),
    );
    hp.run(0.5);
    let own = badged(&hp, |k| format!("Room.Player{k}.Name"));
    assert_badge_on_line(&hp, None, &own, 15.0);
    // The stage's Standings, popped up on song select.
    // (Ready already: the prompt's countdown runs.)
    let _ = room.borrow_mut().set_ready(true);
    let now = room.borrow().now_ms();
    room.borrow_mut().tick(now + 10_000);
    let mut ids: Vec<_> = order.cpus.iter().map(|c| c.participant).collect();
    ids.insert(0, order.me);
    let ranking = ids
        .into_iter()
        .map(|participant| {
            vec![Finisher {
                participant,
                finish: Finish::Survived,
            }]
        })
        .collect();
    room.borrow_mut().report_stage(order.stage, ranking, false).unwrap();
    h.run(0.5);
    assert_eq!(top(&h), "room-standings");
    let own = badged(&h, |k| format!("Name{k}"));
    assert_badge_on_line(&h, None, &own, 14.0);
}

/// A notice the room's status line says (More's Copy audience link) lives
/// its few seconds once (feedback round H, item 2): gone from the room's
/// song select after [`crate::state::online::link::NOTICE_MS`]; a stage's
/// prompt opens with none from before it, whether it is still showing
/// when the prompt opens or has faded, the prompt a page of its own (the
/// web: a `Ui` a page) or on the same stack (desktop); and one raised
/// while the prompt is open is not on the room's song select after the
/// stage.
#[test]
fn a_notice_lives_once_and_never_crosses_a_stages_prompt() {
    use crate::state::online::link::{LinkNotice, NOTICE_MS};
    use crate::state::online::tests::room::{client, person, prepare, song, tick, upload};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, RoomPolicy, Run};
    const COPIED: &str = "Audience link copied: anyone with it can watch.";
    for desktop in [false, true] {
        let clock = ManualClock::new(1_000);
        let server = FakeServer::hosted(
            "Room000001",
            Identity::new("dev:alice"),
            "alice",
            RoomPolicy::default(),
            clock.clone(),
        )
        .shared();
        server
            .borrow_mut()
            .join(Identity::new("dev:bob"), "bob", Intent::Play)
            .unwrap();
        let alice = Rc::new(RefCell::new(client(&server, person(&server, "alice"), "alice", 1_000)));
        let bob = Rc::new(RefCell::new(client(&server, person(&server, "bob"), "bob", 1_000)));
        let step = |ms: u64| tick(&clock, &mut [&mut alice.borrow_mut(), &mut bob.borrow_mut()], ms);
        step(400);
        step(400);
        let mut rules = alice.borrow().rules().clone();
        rules.stages = 2;
        alice.borrow_mut().save_rules(rules).unwrap();
        alice.borrow_mut().set_rules_seen(true);
        step(400);
        let e = env();
        let orders = Orders::default();
        let mut data = library("dance-single");
        data.songs.insert(0, song());
        let mut h = harness();
        h.push(sample::room_select(&e, alice.clone(), data).with_room(alice.clone(), shell(&alice, &orders)));
        h.run(0.3);
        let shows = |h: &Harness| h.texts().iter().any(|t| t.contains(COPIED));
        let status = |r: &SharedRoom| String::from(super::room::status_line(&r.borrow()));
        // Raised: said, then gone after its few seconds.
        alice.borrow_mut().set_link_notice(Some(LinkNotice::AudienceInviteCopied));
        h.run(0.3);
        assert!(shows(&h), "{:?}", h.texts());
        step(400);
        h.run(0.1);
        assert!(shows(&h), "still within its time");
        step(NOTICE_MS);
        h.run(0.3);
        assert!(!shows(&h), "{:?}", h.texts());
        // Faded: the stage's prompt does not bring it back. Raised again
        // just before the pick: the prompt opens without it.
        for (k, fresh) in [(0usize, false), (1, true)] {
            if fresh {
                alice.borrow_mut().set_link_notice(Some(LinkNotice::AudienceInviteCopied));
                step(100);
                h.run(0.1);
                assert!(shows(&h), "{:?}", h.texts());
            }
            let s = song();
            alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
            step(400);
            upload(&server, &mut alice.borrow_mut(), &format!("abc1234{k}"));
            step(400);
            prepare(&mut alice.borrow_mut());
            prepare(&mut bob.borrow_mut());
            step(400);
            let order = alice.borrow_mut().take_stage_order().expect("the prompt's stage");
            assert!(!status(&alice).contains(COPIED), "{}", status(&alice));
            let prompt = PromptScreen::new(e.clone(), Rc::new(RefCell::new(PromptState::default())), Rc::new(|_, _| {}))
                .with_room(alice.clone(), order.stage, shell(&alice, &orders));
            // The web: the prompt a page (a `Ui`) of its own; desktop:
            // pushed over the room's song select on one stack.
            let mut page = harness();
            if desktop {
                page.push(
                    sample::room_select(&e, alice.clone(), library("dance-single"))
                        .with_room(alice.clone(), shell(&alice, &orders)),
                );
                page.run(0.3);
            }
            page.push(prompt);
            let on = &mut page;
            on.run(0.5);
            assert_eq!(top(on), "play-prompt");
            assert!(!shows(on), "{k}: {:?}", on.texts());
            // A notice raised on the prompt: said there, not after the
            // stage.
            alice.borrow_mut().set_link_notice(Some(LinkNotice::InviteCopied));
            on.run(0.2);
            assert!(status(&alice).starts_with("Invite link copied"), "{}", status(&alice));
            alice.borrow_mut().set_ready(true).unwrap();
            bob.borrow_mut().set_ready(true).unwrap();
            step(400);
            step(4_000);
            for r in [&alice, &bob] {
                let stage = order.stage;
                r.borrow_mut()
                    .report_run(stage, Run::Live { life: 0.8, score: 0, steps: 0 }, None)
                    .unwrap();
            }
            step(400);
            step(400);
            drop(page);
            h.run(0.5);
            assert!(alice.borrow().link_notice().is_none(), "{k}");
            assert!(!h.texts().iter().any(|t| t.starts_with("Invite link copied")), "{:?}", h.texts());
            // Its Standings (popped up on song select) closed.
            if top(&h) == "room-standings" {
                h.key("Escape", "Escape");
                h.run(0.5);
            }
        }
    }
}

/// ui-screens-4 (fix round G1): the rooms' counts are of who can play.
/// With one of three watching, the players panel says two of the cap and
/// the stage's Ready card counts the two who play it, so that it
/// completes once both are ready.
#[test]
fn the_counts_are_of_who_can_play() {
    use crate::state::online::tests::room::{prepare, song, upload};
    let t = Three::new(false);
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    t.carol.borrow_mut().set_intent(ddi_room::Intent::Watch).unwrap();
    t.settle(400, &mut [&mut ha]);
    assert_eq!(said(&ha, "Players.Count"), "2 / 73", "the watcher not counted");
    let s = song();
    t.alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
    t.step(400);
    upload(&t.server, &mut t.alice.borrow_mut(), "abc12345");
    t.step(400);
    for r in [&t.alice, &t.bob, &t.carol] {
        prepare(&mut r.borrow_mut());
    }
    t.step(400);
    let order = t.alice.borrow_mut().take_stage_order().unwrap();
    t.alice.borrow_mut().set_ready(true).unwrap();
    t.step(400);
    let state = Rc::new(RefCell::new(PromptState::default()));
    let mut hp = harness();
    hp.push(
        PromptScreen::new(eb, state, Rc::new(|_, _| {})).with_room(
            t.alice.clone(),
            order.stage,
            shell(&t.alice, &Orders::default()),
        ),
    );
    hp.run(0.5);
    assert_eq!(said(&hp, "Room.Ready"), "1 / 2", "{:?}", hp.texts());
}

/// ui-screens-5, ui-screens-9 and the life line (fix round G4): a stage's
/// prompt names the room's CPUs beside the other people, says what
/// running out of life does under the match's Charts rule (out, or an
/// easier chart under Adaptive) and no longer that the others play on
/// their own devices, and names the Charts rule only where the room
/// offers Adaptive. Before: "against 2 other players, each on their own
/// device · out when your life runs out" for all three, with "Charts as
/// picked" where the room offers no Adaptive.
#[test]
fn a_stage_prompt_says_whom_it_is_against_and_what_zero_life_does() {
    use super::prompt::{PromptInfo, StageLine};
    let adaptive = crate::state::room::StageRules {
        charts: ddi_room::Charts::Adaptive,
        ..Default::default()
    };
    let as_picked = crate::state::room::StageRules::default();
    let said = |cpus, others, rules, attacks, adaptive_offered| {
        let mut info = PromptInfo::default();
        info.set_stage(StageLine {
            number: 1,
            stages: 3,
            cpus,
            others,
            rules,
            attacks,
            adaptive_offered,
        });
        info.mods
    };
    assert_eq!(
        said(4, 2, &adaptive, None, true),
        "Stage 1 of 3 · against 2 other players and 4 CPUs · \
         the chart changes with your skill · Rules: DDI"
    );
    assert_eq!(
        said(4, 0, &adaptive, Some(true), true),
        "Stage 1 of 3 · against 4 CPUs · the chart changes with your skill · Rules: DDI"
    );
    // Under Adaptive nothing is said of life running out, nor of how the
    // chart changes (the maintainer, 2026-11-15).
    for word in ["life", "easier", "harder", "bar"] {
        assert!(!said(4, 0, &adaptive, Some(true), true).contains(word), "{word}");
    }
    // As picked: a new room's Play on when life runs out (round AC), or
    // out; said once, by the line.
    assert_eq!(
        said(1, 0, &as_picked, Some(true), true),
        "Stage 1 of 3 · against one CPU · failed but playing on when your life runs out · \
         Rules: DDI · Charts as picked"
    );
    let out = crate::state::room::StageRules {
        easiest: ddi_room::AtEasiest::Out,
        ..as_picked.clone()
    };
    assert_eq!(
        said(1, 0, &out, Some(true), true),
        "Stage 1 of 3 · against one CPU · out when your life runs out · \
         Rules: DDI · Charts as picked"
    );
    assert_eq!(
        said(0, 2, &out, None, false),
        "Stage 1 of 3 · against 2 other players · out when your life runs out · Rules: DDI"
    );
}

/// ui-screens-8: the standings dismissed with Back (Escape) are seen as
/// with Continue: a room's song select built afterwards does not pop them
/// up again.
#[test]
fn standings_closed_with_back_are_seen() {
    use ddi_room::{Finish, Finisher};
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    h.key("Enter", "Enter");
    h.run(0.3);
    let order = orders.borrow_mut().pop().expect("a prompt");
    room.borrow_mut().set_ready(true).unwrap();
    room.borrow_mut().tick(4_000);
    let mut ids: Vec<_> = order.cpus.iter().map(|c| c.participant).collect();
    ids.insert(0, order.me);
    let ranking = ids
        .into_iter()
        .map(|participant| {
            vec![Finisher {
                participant,
                finish: Finish::Survived,
            }]
        })
        .collect();
    room.borrow_mut()
        .report_stage(order.stage, ranking, false)
        .unwrap();
    h.run(0.5);
    assert_eq!(top(&h), "room-standings");
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(top(&h), "select");
    assert_eq!(room.borrow().unseen_results(), None, "seen");
    // A new song select of the room (the web builds one per visit).
    let mut again = harness();
    again.push(room_select(&env, room.clone(), "dance-single", &orders));
    again.run(0.5);
    assert_eq!(top(&again), "select", "not popped up again");
}

/// ui-screens-7: a leave question left open when the room hands the
/// player a stage's prompt is closed as the prompt opens (its cost was
/// for song select; under the prompt it would be buried, and a window's
/// close would find it and quit without the prompt's own question).
#[test]
fn a_leave_question_open_when_a_stage_opens_is_closed() {
    use crate::state::online::tests::room::upload;
    let t = Three::new(false);
    let eb = env();
    let (orders, calls) = (Orders::default(), Calls::default());
    let mut hb = harness();
    hb.push(
        sample::room_select(&eb, t.bob.clone(), songs_of(&["Bravo One"]))
            .with_room(t.bob.clone(), leaving_shell(&t.bob, &orders, &calls)),
    );
    t.settle(400, &mut [&mut hb]);
    let song = songs_of(&["Alpha One"]).songs.remove(0);
    t.alice.borrow_mut().pick(&song, &song.charts[0]).unwrap();
    t.settle(400, &mut [&mut hb]);
    hb.key("Escape", "Escape");
    hb.run(0.3);
    assert!(asked(&hb), "a player in the match is asked");
    upload(&t.server, &mut t.alice.borrow_mut(), "abc12345");
    for _ in 0..4 {
        t.settle(400, &mut [&mut hb]);
    }
    assert_eq!(orders.borrow().len(), 1, "the stage's prompt handed over");
    let open = hb
        .ui
        .layers()
        .iter()
        .filter(|l| l.name == crate::LEAVE_QUESTION)
        .count();
    assert_eq!(open, 0, "the question went with it");
    assert!(!t.bob.borrow().asking_leave().get());
    assert!(calls.borrow().is_empty(), "nobody left");
}

/// Fix round G4: the field's band is not drawn behind a room's Ready card
/// (through its translucent plate it showed as a dark stripe); the
/// backdrop is the song's picture alone until the play starts. A single
/// play's prompt keeps it.
#[test]
fn a_rooms_ready_card_has_no_field_band_behind_it() {
    use super::prompt::PromptPicture;
    let picture = PromptPicture {
        source: "play:picture".into(),
        aspect: 4.0 / 3.0,
        frame: Some(4.0 / 3.0),
        brightness: 0.75,
        filter: Some(([0.5, 0.3], 0.4)),
    };
    let room = RoomClient::shared(0, 1);
    let s = &library("dance-single").songs[0];
    room.borrow_mut().pick(s, &s.charts[0]).unwrap();
    let order = room.borrow_mut().take_stage_order().unwrap();
    let state = Rc::new(RefCell::new(PromptState::default()));
    state.borrow_mut().set_picture(Some(picture.clone()));
    let mut h = harness();
    h.push(
        PromptScreen::new(env(), state.clone(), Rc::new(|_, _| {})).with_room(
            room.clone(),
            order.stage,
            shell(&room, &Orders::default()),
        ),
    );
    h.run(1.0);
    assert!(there(&h, "Picture"), "the song's picture");
    assert!(!there(&h, "Filter"), "no band behind the Ready card");
    // A single play's prompt: the band, as the play will have it.
    let single = Rc::new(RefCell::new(PromptState::default()));
    single.borrow_mut().set_picture(Some(picture));
    let mut h = harness();
    h.push(PromptScreen::new(env(), single, Rc::new(|_, _| {})));
    h.run(1.0);
    assert!(there(&h, "Filter"));
}

/// The room's screens tick it on the wall clock the shell gives
/// (`Ui::set_wall_ms`), never on the live art's (review3 desktop-1): with
/// the art's clock a minute behind (the host clock stood still while the
/// computer slept), the room still moves on with the wall clock.
#[test]
fn the_rooms_screens_tick_it_on_the_wall_clock() {
    let env = env();
    let wall = 1_800_000_000_000u64;
    let room = RoomClient::shared(wall, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    for frame in 0..30u64 {
        h.ui.set_clock((wall - 60_000) as f64 / 1000.0 + frame as f64 / 60.0);
        h.ui.set_wall_ms(wall + frame * 100);
        h.run(1.0 / 60.0);
    }
    assert_eq!(room.borrow().now_ms(), wall + 29 * 100);
}

/// Bob, a member of the online room, on its song select with Options
/// opened over it; alice picks, and the stage's song is shared: the
/// stage is due for bob.
fn bob_on_options(t: &Three, eb: &Env, orders: &Orders) -> Harness {
    use crate::state::online::tests::room::upload;
    let mut hb = harness();
    hb.push(
        sample::room_select(eb, t.bob.clone(), songs_of(&["Bravo One"]))
            .with_room(t.bob.clone(), shell(&t.bob, orders)),
    );
    t.settle(400, &mut [&mut hb]);
    hb.push(sample::options_screen(eb, None));
    hb.run(0.5);
    assert_eq!(top(&hb), "options");
    let song = songs_of(&["Alpha One"]).songs.remove(0);
    t.alice.borrow_mut().pick(&song, &song.charts[0]).unwrap();
    t.settle(400, &mut [&mut hb]);
    upload(&t.server, &mut t.alice.borrow_mut(), "abc12345");
    for _ in 0..4 {
        t.settle(400, &mut [&mut hb]);
    }
    hb
}

fn notices(h: &Harness) -> usize {
    h.ui
        .layers()
        .iter()
        .filter(|l| l.name == super::room::DUE_NOTICE)
        .count()
}

/// Decisions round D2, item 1 (the maintainer, 2026-11-15: "Tell them"):
/// a member on Options when their room's stage is due is told so over
/// Options, with the room's countdown and a button that goes to the
/// stage's Ready screen; Options is never closed for them. Desktop's
/// path: the room's screen under Options on the UI's stack.
#[test]
fn a_member_on_options_is_told_their_stage_is_due_and_goes_to_ready() {
    let t = Three::new(false);
    let eb = env();
    let orders = Orders::default();
    let mut hb = bob_on_options(&t, &eb, &orders);
    assert!(orders.borrow().is_empty(), "no prompt opens under Options");
    assert_eq!(top(&hb), super::room::DUE_NOTICE, "{:?}", hb.ui.layers());
    assert_eq!(notices(&hb), 1, "told once");
    assert_eq!(view(&eb).due_open, Some((1, false)));
    assert!(has(&hb, "Stage 1 is starting"), "{:?}", hb.texts());
    assert!(
        has(&hb, "Your room's next stage is starting. Go to Ready to play it."),
        "{:?}",
        hb.texts()
    );
    // The room's status line under it, counting.
    let counted = |h: &Harness| {
        h.texts()
            .iter()
            .find(|t| t.contains(" · ") && t.ends_with(" s"))
            .cloned()
            .unwrap_or_else(|| panic!("no countdown in {:?}", h.texts()))
    };
    let before = counted(&hb);
    for _ in 0..3 {
        t.settle(800, &mut [&mut hb]);
    }
    assert_ne!(counted(&hb), before, "the seconds count down");
    assert_eq!(notices(&hb), 1);
    assert!(hb.ui.layers().iter().any(|l| l.name == "options"), "Options stays");
    // Go to Ready is chosen first: Options leaves by its own Back, and
    // the prompt opens once the room's screen shows again.
    assert_eq!(hb.ui.focused(), Some("Go"));
    hb.key("Enter", "Enter");
    for _ in 0..4 {
        t.settle(200, &mut [&mut hb]);
    }
    assert_eq!(notices(&hb), 0);
    assert!(!hb.ui.layers().iter().any(|l| l.name == "options"), "{:?}", hb.ui.layers());
    assert_eq!(orders.borrow().len(), 1, "the stage's prompt handed over");
    assert_eq!(view(&eb).due_open, None);
    assert_eq!(eb.state.borrow().over, 0, "Options left as its Back leaves it");
}

/// Decisions round D4, item C (the maintainer, 2026-11-15: "during a
/// key bind it waits until the bind finishes or is canceled"): a member
/// binding a control in Options when their stage comes due is not told
/// over the binding (the notice would take the press it waits for, and
/// its Go would cancel what was bound); once the binding is canceled (or
/// saved: the dialog gone either way) the notice opens. Desktop's path
/// (the room's screen under Options) and what the web's asks first
/// (`Ui::notices_wait`).
#[test]
fn the_due_notice_waits_for_a_control_being_bound() {
    use super::options_dialogs::{BindDialog, KeyDialog};
    use crate::state::bind::BindFlow;
    use ddi_platform::DeviceId;
    for one_key in [false, true] {
        let t = Three::new(false);
        let eb = env();
        let orders = Orders::default();
        let mut hb = harness();
        hb.push(
            sample::room_select(&eb, t.bob.clone(), songs_of(&["Bravo One"]))
                .with_room(t.bob.clone(), shell(&t.bob, &orders)),
        );
        t.settle(400, &mut [&mut hb]);
        hb.push(sample::options_screen(&eb, None));
        hb.run(0.5);
        assert!(!hb.ui.notices_wait());
        // The guided binding of the keyboard, or one more key for a lane.
        let opened = if one_key {
            hb.ui.push_dialog(KeyDialog::new(eb.clone(), "Left", Rc::new(|_, _| {})))
        } else {
            let layout = ddi_chart::Layout::builtin("dance-single").unwrap();
            let flow = BindFlow::new(
                Some(DeviceId::Keyboard),
                &layout,
                Default::default(),
                Vec::new(),
                Default::default(),
            );
            hb.ui
                .push_dialog(BindDialog::new(eb.clone(), flow, "Single", Rc::new(|_, _| {})))
        };
        assert!(opened);
        hb.run(0.5);
        let binding = if one_key { "key" } else { "bind" };
        assert_eq!(hb.ui.layers().last().unwrap().name, binding);
        assert!(hb.ui.notices_wait());
        // The stage comes due meanwhile.
        let song = songs_of(&["Alpha One"]).songs.remove(0);
        t.alice.borrow_mut().pick(&song, &song.charts[0]).unwrap();
        t.settle(400, &mut [&mut hb]);
        crate::state::online::tests::room::upload(&t.server, &mut t.alice.borrow_mut(), "abc12345");
        for _ in 0..6 {
            t.settle(400, &mut [&mut hb]);
        }
        assert!(t.bob.borrow().stage_due().is_some(), "{:?}", t.bob.borrow().state().phase);
        assert_eq!(notices(&hb), 0, "{one_key}: not over the binding: {:?}", hb.ui.layers());
        assert_eq!(hb.ui.layers().last().unwrap().name, binding);
        assert!(t.bob.borrow().telling_due().get().is_none());
        assert!(orders.borrow().is_empty());
        // The binding canceled: told at once.
        hb.tap(PointerKind::Mouse, "Cancel");
        t.settle(300, &mut [&mut hb]);
        assert!(!hb.ui.notices_wait());
        assert_eq!(notices(&hb), 1, "{one_key}: {:?}", hb.ui.layers());
        assert_eq!(hb.ui.layers().last().unwrap().name, super::room::DUE_NOTICE);
        assert!(has(&hb, "Stage 1 is starting"), "{:?}", hb.texts());
    }
}

/// Decisions round D4, item C ("Tell them the same way"): a member still
/// on a stage's results when the room's next stage comes due is told
/// over the results, as over Options; the notice's button goes back to
/// the room as the results' own does, and the stage's prompt opens
/// there. On one stack over the room's song select (desktop) and as a
/// page of its own, the room run beside it (the web); Stay keeps the
/// results and is not asked again.
#[test]
fn a_member_on_a_stages_results_is_told_the_next_stage_is_due() {
    use super::data::ResultsKind;
    use super::results::{ResultsActions, ResultsScreen};
    use crate::state::online::tests::room::{prepare, upload};
    use ddi_room::Run;
    for (desktop, stay) in [(true, false), (false, false), (true, true)] {
        let t = Three::new(false);
        let eb = env();
        let orders = Orders::default();
        let everyone = [&t.alice, &t.bob, &t.carol];
        t.step(400);
        t.step(400);
        let mut rules = t.alice.borrow().rules().clone();
        rules.stages = 2;
        t.alice.borrow_mut().save_rules(rules).unwrap();
        t.step(400);
        // Stage 1, played by everyone.
        let song = songs_of(&["Alpha One"]).songs.remove(0);
        t.alice.borrow_mut().pick(&song, &song.charts[0]).unwrap();
        t.step(400);
        upload(&t.server, &mut t.alice.borrow_mut(), "abc12340");
        t.step(400);
        for r in everyone {
            prepare(&mut r.borrow_mut());
        }
        t.step(400);
        let first = t.bob.borrow_mut().take_stage_order().expect("stage 1's prompt");
        for r in everyone {
            let _ = r.borrow_mut().take_stage_order();
            r.borrow_mut().set_ready(true).unwrap();
        }
        t.step(400);
        t.step(4_000);
        for r in everyone {
            r.borrow_mut()
                .report_run(first.stage, Run::Live { life: 0.8, score: 0, steps: 0 }, None)
                .unwrap();
        }
        t.step(400);
        t.step(400);
        // Bob stays on its results.
        let went = Rc::new(std::cell::Cell::new(0));
        let mut hb = harness();
        if desktop {
            hb.push(
                sample::room_select(&eb, t.bob.clone(), songs_of(&["Bravo One"]))
                    .with_room(t.bob.clone(), shell(&t.bob, &orders)),
            );
            hb.run(0.3);
        }
        let mut data = sample::results();
        data.kind = ResultsKind::Stage;
        let actions = if desktop {
            ResultsActions::default()
        } else {
            // The web's button navigates to the room's song select.
            let went = went.clone();
            ResultsActions {
                song_list: Some(Rc::new(move |_, _| went.set(went.get() + 1))),
                ..Default::default()
            }
        };
        hb.push(ResultsScreen::new(eb.clone(), data, actions).with_room(t.bob.clone(), first.stage));
        t.settle(400, &mut [&mut hb]);
        assert_eq!(top(&hb), "results");
        assert_eq!(notices(&hb), 0);
        // Stage 2 picked while he is there.
        let song = songs_of(&["Alpha One", "Alpha Two"]).songs.remove(1);
        t.alice.borrow_mut().pick(&song, &song.charts[0]).unwrap();
        t.settle(400, &mut [&mut hb]);
        upload(&t.server, &mut t.alice.borrow_mut(), "abc12341");
        for _ in 0..6 {
            t.step(400);
            if !desktop {
                // (The web's timer under the page prepares the song.)
                prepare(&mut t.bob.borrow_mut());
            }
            t.settle(200, &mut [&mut hb]);
        }
        assert!(t.bob.borrow().stage_due().is_some(), "{:?}", t.bob.borrow().state().phase);
        assert_eq!(notices(&hb), 1, "{desktop}: told once: {:?}", hb.ui.layers());
        assert_eq!(hb.ui.layers().last().unwrap().name, super::room::DUE_NOTICE);
        assert!(has(&hb, "Stage 2 is starting"), "{:?}", hb.texts());
        assert!(orders.borrow().is_empty(), "no prompt under the results");
        if stay {
            hb.key("Escape", "Escape");
            for _ in 0..4 {
                t.settle(300, &mut [&mut hb]);
            }
            assert_eq!(notices(&hb), 0, "not told again");
            assert_eq!(top(&hb), "results");
            assert!(orders.borrow().is_empty());
            continue;
        }
        assert_eq!(hb.ui.focused(), Some("Go"));
        hb.key("Enter", "Enter");
        for _ in 0..4 {
            t.settle(200, &mut [&mut hb]);
        }
        assert_eq!(notices(&hb), 0);
        if desktop {
            // (Stage 1's standings, where the results' Graphs tab was
            // the one shown: closed as the player closes them.)
            if hb.ui.layers().last().unwrap().name == "room-standings" {
                hb.key("Escape", "Escape");
                for _ in 0..4 {
                    t.settle(200, &mut [&mut hb]);
                }
            }
            assert_eq!(top(&hb), "select", "{:?}", hb.ui.layers());
            assert_eq!(orders.borrow().len(), 1, "stage 2's prompt handed over");
        } else {
            assert_eq!(went.get(), 1, "the results' own way back to the room");
        }
    }
}

/// Stay here keeps Options and is not asked again for the stage; its
/// prompt still opens by itself once the player is back on the room.
#[test]
fn staying_on_options_is_told_once_and_the_prompt_opens_on_the_way_back() {
    let t = Three::new(false);
    let eb = env();
    let orders = Orders::default();
    let mut hb = bob_on_options(&t, &eb, &orders);
    assert_eq!(top(&hb), super::room::DUE_NOTICE);
    // Escape is Stay.
    hb.key("Escape", "Escape");
    for _ in 0..4 {
        t.settle(300, &mut [&mut hb]);
    }
    assert_eq!(notices(&hb), 0, "not told again");
    assert_eq!(top(&hb), "options");
    assert!(orders.borrow().is_empty());
    assert!(t.bob.borrow().stage_due().is_none());
    hb.key("Escape", "Escape");
    for _ in 0..4 {
        t.settle(300, &mut [&mut hb]);
    }
    assert_eq!(orders.borrow().len(), 1, "back on the room: its prompt");
}

/// The notice goes by itself when the stage is no longer theirs to go
/// to (the pick backed out of); Options stays.
#[test]
fn the_due_notice_goes_when_the_stage_is_no_longer_due() {
    let t = Three::new(false);
    let eb = env();
    let orders = Orders::default();
    let mut hb = bob_on_options(&t, &eb, &orders);
    assert_eq!(top(&hb), super::room::DUE_NOTICE);
    let stage = t.alice.borrow().state().upcoming_stage().unwrap();
    let _ = t.alice.borrow_mut().take_stage_order();
    let _ = t.alice.borrow_mut().leave_prompt(stage);
    for _ in 0..4 {
        t.settle(300, &mut [&mut hb]);
    }
    assert!(t.bob.borrow().stage_due().is_none(), "{:?}", t.bob.borrow().state().phase);
    assert_eq!(notices(&hb), 0);
    assert_eq!(top(&hb), "options");
    assert!(!t.bob.borrow().telling_due().get().is_some());
}

/// The web's path: Options is a page of its own (no room screen under
/// it); the shell pushes the notice over it from the kept room, and its
/// button asks the shell to go (the web navigates to the room's route).
/// A stage the player only watches says so.
#[test]
fn a_shell_pushes_the_due_notice_over_a_page_of_its_own() {
    use super::room::DueDialog;
    let t = Three::new(false);
    let eb = env();
    let orders = Orders::default();
    // Bob's room runs without a screen (the web's timer under the page).
    let mut hb = harness();
    hb.push(sample::options_screen(&eb, None));
    hb.run(0.5);
    let went = Rc::new(std::cell::Cell::new(0));
    let go = |went: &Rc<std::cell::Cell<u32>>| -> super::room::DueGo {
        let went = went.clone();
        Rc::new(move |_| went.set(went.get() + 1))
    };
    t.step(400);
    t.step(200);
    assert!(DueDialog::due(&eb, &t.bob, go(&went)).is_none(), "nothing due yet");
    let song = songs_of(&["Alpha One"]).songs.remove(0);
    t.alice.borrow_mut().pick(&song, &song.charts[0]).unwrap();
    t.step(400);
    t.step(200);
    crate::state::online::tests::room::upload(&t.server, &mut t.alice.borrow_mut(), "abc12345");
    for _ in 0..4 {
        t.step(400);
        crate::state::online::tests::room::prepare(&mut t.bob.borrow_mut());
        t.step(200);
    }
    assert!(
        t.bob.borrow().stage_due().is_some(),
        "{:?} {:?}",
        t.bob.borrow().state().phase,
        t.bob.borrow().view()
    );
    assert!(orders.borrow().is_empty());
    let d = DueDialog::due(&eb, &t.bob, go(&went)).expect("due");
    assert!(DueDialog::due(&eb, &t.bob, go(&went)).is_none(), "told once while it is open");
    assert!(hb.ui.push_dialog(d));
    hb.run(0.5);
    assert_eq!(top(&hb), super::room::DUE_NOTICE);
    assert!(has(&hb, "Go to Ready") && has(&hb, "Stay here"), "{:?}", hb.texts());
    hb.key("Enter", "Enter");
    hb.run(0.5);
    assert_eq!(went.get(), 1);
    assert_eq!(top(&hb), "options", "the shell goes; the notice only asks");
    assert!(t.bob.borrow().telling_due().get().is_none());
    assert!(t.bob.borrow().stage_due().is_some(), "still due until the prompt takes it");

    // A stage to watch: CPU practice with the player watching.
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    room.borrow_mut().set_intent(ddi_room::Intent::Watch).unwrap();
    let data = library("dance-single");
    room.borrow_mut().pick(&data.songs[0], &data.songs[0].charts[0]).unwrap();
    let jobs = room.borrow_mut().take_load_jobs();
    for job in jobs {
        room.borrow_mut().finish_load(&job, Ok(()));
    }
    let due = room.borrow().stage_due().expect("a watcher's stage");
    assert!(due.watching);
    let ew = env();
    let mut hw = harness();
    hw.push(sample::options_screen(&ew, None));
    hw.run(0.5);
    assert!(hw.ui.push_dialog(DueDialog::due(&ew, &room, go(&went)).unwrap()));
    hw.run(0.5);
    assert!(
        has(&hw, "A stage you are not playing is starting. You can watch it."),
        "{:?}",
        hw.texts()
    );
    assert!(has(&hw, "Watch"), "{:?}", hw.texts());
    assert_eq!(view(&ew).due_open, Some((1, true)));
}

/// Feedback round P2: the line that tells the player why they sit a
/// stage out says what comes next too: whether this device shows them
/// the stage (practice, or a room that plays live) and whether they play
/// the next one (there is one, the match brings everyone back each stage,
/// they had not chosen Watch).
#[test]
fn sitting_out_says_what_comes_next() {
    use super::room::{SatOutThen, sat_out_line};
    use ddi_room::SitOutReason::{Left, LoadFailed, NotConnected, NotReady, StillLoading, Watching};
    let line = |reason, then| String::from(sat_out_line(2, reason, then));
    let next = SatOutThen::Next { watching: true };
    for (reason, why) in [
        (NotReady, "You weren't ready when stage 2 started."),
        (StillLoading, "Stage 2's song was still loading here when it started."),
        (LoadFailed, "Stage 2's song couldn't be loaded here."),
        (NotConnected, "Your connection was lost when stage 2 started."),
        (Left, "You're sitting out stage 2; the others are playing it."),
    ] {
        assert_eq!(line(reason, next), format!("{why} You're watching this stage and play the next one."));
    }
    for (then, says) in [
        (SatOutThen::Next { watching: false }, "You play the next one."),
        (SatOutThen::Last { watching: true }, "You're watching this stage, the match's last."),
        (SatOutThen::Last { watching: false }, "It's the match's last stage."),
        (SatOutThen::Out { watching: true }, "You're watching this stage; missing it ends the match for you."),
        (SatOutThen::Out { watching: false }, "Missing it ends the match for you."),
        (SatOutThen::Chosen { watching: true }, "You're watching this stage; choose Play to play the next one."),
        (SatOutThen::Chosen { watching: false }, "Choose Play to play the next one."),
    ] {
        assert_eq!(line(NotReady, then), format!("You weren't ready when stage 2 started. {says}"));
    }
    // Decided from the room: practice shows the stage on this device.
    let of = |stages: u16, back: bool, reason| {
        let room = RoomClient::shared(0, 1);
        let mut rules = room.borrow().rules().clone();
        rules.stages = stages;
        rules.return_each_stage = back;
        // Persistent elimination never combines with joining during a
        // match (revision 15's default On).
        rules.mid_match_entry = back;
        room.borrow_mut().save_rules(rules).unwrap();
        let s = &library("dance-single").songs[0];
        room.borrow_mut().pick(s, &s.charts[0]).unwrap();
        let stage = room.borrow().stages()[0].id;
        SatOutThen::of(&room.borrow(), stage, reason)
    };
    assert_eq!(of(4, true, NotReady), SatOutThen::Next { watching: true });
    assert_eq!(of(1, true, NotReady), SatOutThen::Last { watching: true }, "the match's last stage");
    assert_eq!(of(4, false, StillLoading), SatOutThen::Out { watching: true }, "a missed stage ends it");
    assert_eq!(of(4, true, Watching), SatOutThen::Chosen { watching: true });
    assert_eq!(of(1, true, Watching), SatOutThen::Last { watching: true });
}

/// Found by round P1b (2026-11-16), fixed 2026-11-18: a press right after
/// the one that readied was read as a second Ready while the room had not
/// answered the first (an online room's round trip: 160 ms here), so it
/// never counted as the first press of taking Ready back; and one right
/// after taking it back was read as a second take-back instead of a Ready.
/// What the player asked last counts (`RoomClient::ready_as_asked`): the
/// press that readies is never also the first of the gesture, and every
/// press after it counts.
#[test]
fn a_press_within_the_rooms_round_trip_after_ready_is_never_lost() {
    use crate::state::online::tests::room::{client, person, prepare, song, tick};
    use ddi_room::fake::{FakeServer, Latency};
    use ddi_room::{Identity, Intent, ManualClock, RoomPolicy};
    let clock = ManualClock::new(1_000);
    let server = FakeServer::hosted(
        "Room000001",
        Identity::new("dev:alice"),
        "alice",
        RoomPolicy::default(),
        clock.clone(),
    )
    .shared();
    server
        .borrow_mut()
        .join(Identity::new("dev:bob"), "bob", Intent::Play)
        .unwrap();
    let alice = Rc::new(RefCell::new(client(&server, person(&server, "alice"), "alice", 1_000)));
    let bob = Rc::new(RefCell::new(client(&server, person(&server, "bob"), "bob", 1_000)));
    let step = |ms: u64| tick(&clock, &mut [&mut alice.borrow_mut(), &mut bob.borrow_mut()], ms);
    step(400);
    let s = song();
    alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
    step(400);
    crate::state::online::tests::room::upload(&server, &mut alice.borrow_mut(), "abc12345");
    step(400);
    for r in [&alice, &bob] {
        prepare(&mut r.borrow_mut());
    }
    step(400);
    let order = bob.borrow_mut().take_stage_order().unwrap();
    let orders = Orders::default();
    let seen: Rc<RefCell<Vec<PromptChoice>>> = Rc::default();
    let sink = seen.clone();
    let mut hb = harness();
    hb.push(
        PromptScreen::new(
            env(),
            Rc::new(RefCell::new(PromptState::default())),
            Rc::new(move |c, _| sink.borrow_mut().push(c)),
        )
        .with_room(bob.clone(), order.stage, shell(&bob, &orders)),
    );
    hb.run(0.3);
    let me = bob.borrow().me();
    server.borrow_mut().set_latency(
        me,
        Latency {
            down_ms: 80,
            down_jitter_ms: 0,
            up_ms: 80,
            up_jitter_ms: 0,
            seed: 1,
        },
    );
    // Frames of 16 ms with the room's clock along.
    let frames = |hb: &mut Harness, n: usize| {
        for _ in 0..n {
            step(16);
            hb.frame(0.016);
        }
    };
    // Ready, and in the same frame a first press of taking it back; the
    // room answers the Ready 160 ms later.
    hb.key("Enter", "Enter");
    hb.key("Enter", "Enter");
    assert!(!bob.borrow().ready(), "the room has not answered yet");
    assert!(bob.borrow().ready_as_asked());
    hb.frame(0.0);
    assert!(has(&hb, "Cancel ready"), "{:?}", hb.texts());
    frames(&mut hb, 15);
    assert!(bob.borrow().ready(), "answered");
    assert_eq!(*seen.borrow(), [PromptChoice::Ready], "one Ready told the shell");
    // The second press of the gesture, 0.24 s after the first: taken back.
    hb.key("Enter", "Enter");
    assert!(!bob.borrow().ready_as_asked(), "taken back as asked");
    // At once a press again, the take-back not answered: it readies.
    hb.key("Enter", "Enter");
    assert!(bob.borrow().ready_as_asked(), "ready again as asked");
    frames(&mut hb, 30);
    assert!(bob.borrow().ready(), "the room says ready");
    assert!(bob.borrow().refusal().is_none(), "{:?}", bob.borrow().refusal());
    assert_eq!(seen.borrow().len(), 2, "{:?}", seen.borrow());
    // Then the gesture as ever: twice in time, answered late, not ready.
    hb.key("Enter", "Enter");
    frames(&mut hb, 5);
    hb.key("Enter", "Enter");
    frames(&mut hb, 30);
    assert!(!bob.borrow().ready());
    assert!(has(&hb, "Ready"), "{:?}", hb.texts());
}

/// Round SLB: the wide layout's players panel marks the host with a
/// golden house, a co-host with a silver one, an administrator with a
/// wrench (both where a co-host is one) and the one choosing with the
/// note, the marks displacing the name; a row tapped on a touch screen
/// says its words in a pop-over, tapped again opens the Players pop-up; L
/// folds the panel to its rail and opens it again, the list taking the
/// width, the fold kept on this device and in a new screen; the handle
/// and the room's More do the same.
#[test]
fn the_players_panel_marks_folds_and_says_a_rows_words() {
    use ddi_room::ParticipantId;
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let t = Three::new(true);
    let ea = env();
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    t.settle(400, &mut [&mut ha]);
    // Bob (a co-host) and Carol are the server's administrators.
    t.server.borrow_mut().rewrite(|s| {
        for id in [2, 3] {
            if let Some(m) = s.members.get_mut(&ParticipantId(id)) {
                m.admin = true;
            }
        }
    });
    t.settle(400, &mut [&mut ha]);
    assert_eq!(view(&ea).panel.as_deref(), Some("open"));
    assert_eq!(row_marks(&ha, "alice"), Some(vec!["Host", "Picking"]));
    assert_eq!(row_marks(&ha, "bob"), Some(vec!["CoHost", "Admin"]));
    assert_eq!(row_marks(&ha, "carol"), Some(vec!["Admin"]));
    // The marks displace the name: two marks put it one mark further in
    // than one.
    let at = |name: &str| {
        let k = (0..8)
            .find(|k| there(&ha, &format!("Players{k}.Name")) && said(&ha, &format!("Players{k}.Name")) == name)
            .unwrap();
        (k, ha.ui.bounds(&format!("Players{k}.Name")).unwrap()[0])
    };
    let ((bob, bob_x), (carol, carol_x)) = (at("bob"), at("carol"));
    assert!((bob_x - carol_x - 15.0).abs() < 0.5, "{bob_x} {carol_x}");
    // Both in words too.
    let says = popover_says(&mut ha, bob);
    assert!(says.iter().any(|l| l.starts_with("Co-host · Admin")), "{says:?}");
    // A touch: the words first, then the pop-up.
    ha.tap(PointerKind::Touch, &format!("Players.Row{carol}"));
    ha.run(0.3);
    assert_eq!(top(&ha), "select");
    assert_eq!(view(&ea).popover, Some(carol));
    assert_eq!(said(&ha, "Popover.Line0"), "carol");
    assert!(there(&ha, "Popover.Line1"), "her role in words");
    ha.tap(PointerKind::Touch, &format!("Players.Row{carol}"));
    ha.run(0.5);
    assert_eq!(top(&ha), "room-players");
    ha.key("Escape", "Escape");
    ha.run(0.5);
    // L folds: the rail of icons, the list wider, kept on this device.
    let wide = ha.ui.bounds("Wheel").unwrap();
    ha.key("KeyL", "l");
    ha.run(0.5);
    assert_eq!(top(&ha), "select");
    assert_eq!(view(&ea).panel.as_deref(), Some("folded"));
    assert!(there(&ha, "Panel.Rail") && !there(&ha, "Players0.Name"));
    let folded = ha.ui.bounds("Wheel").unwrap();
    assert!(folded[2] - wide[2] > 150.0, "{wide:?} {folded:?}");
    assert!(crate::state::settings::Settings::load().players_folded);
    // A new screen keeps the fold.
    let eb = env();
    let mut hb = online_select(&eb, &t.alice, songs_of(&["Alpha One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    assert_eq!(view(&eb).panel.as_deref(), Some("folded"));
    // The handle opens it again.
    press(&mut ha, super::select::PANEL_HANDLE);
    assert_eq!(view(&ea).panel.as_deref(), Some("open"));
    assert!(!crate::state::settings::Settings::load().players_folded);
    assert_eq!(ha.ui.bounds("Wheel").unwrap(), wide);
    // More folds it too (a controller's way: West).
    press(&mut ha, "More");
    assert!(has(&ha, "Fold the players"), "{:?}", ha.texts());
}

/// Revision 18 (round TW1, B9): the Players pop-up's Moderate, the host's
/// and the co-hosts', off each time it opens; while on, Kick on each row
/// they may remove (a co-host never the host). A kick removes at once:
/// the one kicked is told "The host removed you from the room." with the
/// way home, the others who removed whom; the invite admits them again.
#[test]
fn moderate_shows_kick_and_a_kick_removes_at_once() {
    use ddi_room::{Identity, Intent, LinkState, ParticipantId};
    let t = Three::new(true);
    let (ea, eb, ec) = (env(), env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    let mut hc = online_select(&ec, &t.carol, songs_of(&["Charlie One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    // Carol, a member, has no Moderate.
    open_players(&mut hc);
    assert_eq!(top(&hc), "room-players");
    assert!(!there(&hc, super::room_dialogs::MODERATE));
    hc.key("Escape", "Escape");
    hc.run(0.3);
    // Bob, a co-host: Moderate off at first, no Kick anywhere.
    open_players(&mut hb);
    assert!(there(&hb, super::room_dialogs::MODERATE));
    assert!(has(&hb, "Moderate: Off"), "{:?}", hb.texts());
    assert!(!there(&hb, "Kick.3") && !there(&hb, "Kick.1"));
    hb.tap(PointerKind::Mouse, super::room_dialogs::MODERATE);
    hb.run(0.3);
    assert!(has(&hb, "Moderate: On"), "{:?}", hb.texts());
    // A co-host kicks a member, never the host.
    assert!(there(&hb, "Kick.3") && !there(&hb, "Kick.1") && !there(&hb, "Kick.2"));
    hb.key("Escape", "Escape");
    hb.run(0.3);
    // Opened again: off again.
    open_players(&mut hb);
    assert!(has(&hb, "Moderate: Off"), "{:?}", hb.texts());
    hb.key("Escape", "Escape");
    hb.run(0.3);
    // Alice, the host, by keyboard: Moderate, then Kick on Carol's row.
    open_players(&mut ha);
    for _ in 0..8 {
        if ha.ui.focused() == Some(super::room_dialogs::MODERATE) {
            break;
        }
        ha.key("ArrowLeft", "ArrowLeft");
        ha.run(0.2);
    }
    assert_eq!(ha.ui.focused(), Some(super::room_dialogs::MODERATE));
    ha.key("Enter", "Enter");
    ha.run(0.3);
    assert!(there(&ha, "Kick.2") && there(&ha, "Kick.3"), "the host kicks a co-host too");
    for _ in 0..8 {
        if ha.ui.focused() == Some("Kick.3") {
            break;
        }
        ha.key("ArrowLeft", "ArrowLeft");
        ha.run(0.2);
    }
    assert_eq!(ha.ui.focused(), Some("Kick.3"));
    ha.key("Enter", "Enter");
    t.settle(400, &mut [&mut ha, &mut hb, &mut hc]);
    // Carol is out, told so with the way home; the others told who.
    assert_eq!(t.carol.borrow().link_state(), LinkState::Kicked);
    assert!(t.alice.borrow().state().member(ParticipantId(3)).unwrap().left);
    assert_eq!(top(&hc), super::room::REMOVED, "{:?}", hc.texts());
    assert!(has(&hc, "The host removed you from the room."), "{:?}", hc.texts());
    assert!(!there(&ha, "Kick.3"), "her row is gone");
    hb.run(0.3);
    assert!(has(&hb, "alice removed carol from the room."), "{:?}", hb.texts());
    // Back by the invite: in again.
    t.server
        .borrow_mut()
        .join(Identity::new("dev:carol"), "carol", Intent::Play)
        .unwrap();
    assert!(!t.server.borrow().state().member(ParticipantId(3)).unwrap().left);
}

/// CPU practice has nobody to kick: its Players pop-up shows the players,
/// the picks and Play or Watch, never Moderate.
#[test]
fn practice_has_no_moderate() {
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    open_players(&mut h);
    assert_eq!(top(&h), "room-players");
    assert!(!there(&h, super::room_dialogs::MODERATE));
    assert!(!h.texts().iter().any(|t| t.starts_with("Kick")));
}

/// Round TW3: a mouse on the players panel's head word ("Players") opens
/// the Players pop-up; the words over the head once took the tap, so only
/// a row opened it.
#[test]
fn a_tap_on_the_panels_head_words_opens_the_players() {
    let env = env();
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let mut h = harness();
    h.push(room_select(&env, room.clone(), "dance-single", &orders));
    h.run(0.5);
    let at = h.centre("Players.Heading");
    h.tap_at(PointerKind::Mouse, at);
    h.run(0.5);
    assert_eq!(top(&h), "room-players");
}

/// Revision 18 (round TW1, B1, C1): the host's This room (Host options'
/// before round ST3) has Twitch bans and Show my Twitch chat; a step that needs Twitch access not yet
/// connected starts the trip through Twitch (back to the room), and once
/// connected it sets the room's setting, said to everyone; a member has
/// no such rows.
#[test]
fn this_room_sets_the_rooms_twitch_after_the_trip() {
    use ddi_room::{Identity, TwitchMirror};
    let t = Three::new(false);
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert!(!t.bob.borrow().may_set_twitch());
    use super::options_room::testing;
    settings(&mut ha);
    // Show my Twitch chat is every host's (round TW7).
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert!(testing::has(&ea, "room.twitch_bans") && testing::has(&ea, "room.twitch_chat"));
    // No Twitch access yet: the step asks for the trip.
    testing::step(&mut ha, &ea, "room.twitch_bans", 1);
    t.settle(400, &mut [&mut ha, &mut hb]);
    let trip = {
        let r = t.alice.borrow();
        let o = r.online_link().unwrap().online().clone();
        o.borrow().sign_in_state().clone()
    };
    assert!(
        !matches!(trip, crate::state::online::SignIn::Idle),
        "the trip through Twitch started: {trip:?}"
    );
    assert_eq!(t.server.borrow().state().twitch, None);
    // Round TW1b: back from Twitch with the access, the setting is made
    // by itself (no second press), for everyone.
    t.server
        .borrow_mut()
        .grant_twitch(&Identity::new("dev:alice"), &["bans"]);
    let online = t.alice.borrow().online_link().unwrap().online().clone();
    online
        .borrow_mut()
        .returned(crate::state::online::Dest::Room("Room000001".into()));
    t.settle(400, &mut [&mut ha, &mut hb]);
    t.settle(400, &mut [&mut ha, &mut hb]);
    let set = t.server.borrow().state().twitch.clone().expect("set");
    assert_eq!(set.mirror, TwitchMirror::Bans);
    assert_eq!(t.bob.borrow().twitch().map(|t| t.mirror), Some(TwitchMirror::Bans));
    testing::card(&mut ha, &ea, "room.twitch_bans");
    assert!(says_words(&ha, "alice's Twitch bans and chat apply."), "{:?}", ha.texts());
}

/// Round TB (the maintainer, 2026-11-22: "Does the 'Twitch bans' work
/// together with 'Show my Twitch chat'?"): in Host options a second row
/// changed before the room has said the first change keeps the first:
/// each press asks for the whole setting, and the second once read the
/// first row from the room's state, so "Twitch bans" then "Show my Twitch
/// chat" pressed within the room's round trip turned the bans off again.
/// The rows show what was asked until the room says it.
#[test]
fn this_rooms_second_twitch_row_keeps_the_first_rows_change_in_flight() {
    use ddi_room::{Identity, TwitchChat, TwitchMirror};
    let t = Three::new(false);
    let ea = env();
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    t.settle(400, &mut [&mut ha]);
    t.server
        .borrow_mut()
        .grant_twitch(&Identity::new("dev:alice"), &["bans", "chat"]);
    use super::options_room::testing;
    settings(&mut ha);
    // Two steps before the room has said the first.
    testing::step(&mut ha, &ea, "room.twitch_bans", 1);
    assert_eq!(testing::value(&mut ha, &ea, "room.twitch_bans"), "Bans", "the card shows what was asked");
    testing::step(&mut ha, &ea, "room.twitch_chat", 1);
    t.settle(400, &mut [&mut ha]);
    t.settle(400, &mut [&mut ha]);
    let set = t.server.borrow().state().twitch.clone().expect("set");
    assert_eq!((set.mirror, set.chat), (TwitchMirror::Bans, TwitchChat::Emotes));
    assert_eq!(testing::value(&mut ha, &ea, "room.twitch_bans"), "Bans");
    assert_eq!(testing::value(&mut ha, &ea, "room.twitch_chat"), "Emotes");
}

/// Desktop's online state over the fake room as `who` (round TB): the
/// fake room's answers, and sign-in attempts numbered from 1 that the
/// "browser" finishes by raising `done` to their number.
fn desktop_person(
    server: &ddi_room::fake::SharedFake,
    who: &'static str,
    done: Rc<std::cell::Cell<u32>>,
    attempts: Rc<std::cell::Cell<u32>>,
) -> crate::state::online::SharedOnline {
    use crate::state::online::api::{ApiResponse, Method};
    use crate::state::online::tests::room::handler_of;
    use crate::state::online::tests::{FakeHttp, Handler, ok};
    use crate::state::online::{Online, OnlineConfig, Platform};
    let mut inner = handler_of(server, who);
    let rooms_server = server.clone();
    let handler: Handler = Box::new(move |req| match (req.method, req.path.as_str()) {
        (Method::Post, "/auth/attempts") => {
            attempts.set(attempts.get() + 1);
            let n = attempts.get();
            Some(ApiResponse {
                status: 201,
                body: format!(
                    r#"{{"attempt_id":"a{n}","poll_secret":"s{n}","open_url":"http://api/auth/attempts/a{n}/open","user_code":"ABC23{n}","expires_at_ms":9}}"#
                ),
                session: None,
            })
        }
        (Method::Delete, p) if p.starts_with("/auth/attempts/a") => Some(ApiResponse {
            status: 204,
            body: String::new(),
            session: None,
        }),
        // Round RD: a room made, its Twitch setting as far as the access
        // the fake grants allows the one asked.
        (Method::Post, "/rooms") => {
            let body: serde_json::Value =
                serde_json::from_str(req.body.as_deref().unwrap_or("{}")).unwrap_or_default();
            let has = rooms_server.borrow().twitch_features(&ddi_room::Identity::new(format!("dev:{who}")));
            let wanted = &body["twitch"];
            let mirror = if wanted["mirror"] != "off" && has.iter().any(|f| f == "bans") {
                "bans"
            } else {
                "off"
            };
            Some(ApiResponse {
                status: 201,
                body: format!(
                    r#"{{"room_id":"Room000001","invite":"Room000001.abcdefghijABCDEFGHIJ01","twitch":{{"mirror":"{mirror}","chat":{}}}}}"#,
                    wanted["chat"]
                ),
                session: None,
            })
        }
        (Method::Get, p) if p.starts_with("/auth/attempts/a") => {
            let n: u32 = p["/auth/attempts/a".len()..].parse().unwrap();
            if done.get() >= n {
                ok(r#"{"status":"done","session_token":"tok","return":"/mp","expires_at_ms":9}"#)
            } else {
                ok(r#"{"status":"pending","return":"/mp","expires_at_ms":9}"#)
            }
        }
        _ => inner(req),
    });
    let http = FakeHttp {
        handler: Rc::new(RefCell::new(handler)),
        log: Rc::new(RefCell::new(Vec::new())),
        out: std::collections::VecDeque::new(),
    };
    let online = Online::new(
        Box::new(http),
        OnlineConfig {
            platform: Platform::Desktop,
            site: "http://localhost:8080/".into(),
        },
    )
    .with_token(Some("tok".into()), Rc::new(|_| {}))
    .shared();
    online.borrow_mut().check();
    online.borrow_mut().poll(0);
    online
}

/// Round TB (the maintainer, 2026-11-22, desktop: "creating a private
/// room, turning on 'Twitch chat' which goes through the flow and works,
/// trying to turn on 'Twitch bans', doesn't even open the pop-up with the
/// code, but opens the web page to sign-in", and "when I closed the room
/// the Sign in pop up appeared"): desktop stacks the room over the
/// multiplayer home. A trip through Twitch ends as a sign-in does, with
/// the room it came back to "entered"; the home under the room took that
/// as a room to show and pushed a second room screen over Host options,
/// so the next trip's dialog with its code was opened by the first room
/// screen's Host options, under the second, with only the browser to show
/// for it. Two trips in a row each show their code over Host options, the
/// home shows nothing of them, and both settings are made.
#[test]
fn desktops_second_twitch_trip_shows_its_code_over_this_room() {
    use crate::state::online::tests::room::client;
    use crate::state::online::{Dest, SignIn};
    use ddi_room::{Identity, TwitchChat, TwitchMirror};
    use std::cell::Cell;
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let t = Three::new(false);
    let (done, attempts) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let online = desktop_person(&t.server, "alice", done.clone(), attempts.clone());
    let alice: SharedRoom = Rc::new(RefCell::new(client(&t.server, online.clone(), "alice", 1_000)));
    let env = env();
    let orders = Orders::default();
    // As desktop's shell: a room entered from the home is pushed over it.
    let entered = Rc::new(Cell::new(0));
    let rooms = Rc::new(RefCell::new(Vec::new()));
    let home_shell: super::online::OnlineShell = {
        let (entered, env, alice, orders, rooms) =
            (entered.clone(), env.clone(), alice.clone(), orders.clone(), rooms.clone());
        Rc::new(move |call, cx| {
            if let super::online::OnlineCall::EnterRoom(_) = call {
                entered.set(entered.get() + 1);
                rooms.borrow_mut().push(());
                cx.push(
                    sample::room_select(&env, alice.clone(), songs_of(&["Alpha One"]))
                        .with_room(alice.clone(), shell(&alice, &orders)),
                );
            }
        })
    };
    let mut h = harness();
    h.push(super::online_home::Home::new(env.clone(), online.clone(), home_shell));
    h.run(0.5);
    h.push(
        sample::room_select(&env, alice.clone(), songs_of(&["Alpha One"]))
            .with_room(alice.clone(), shell(&alice, &orders)),
    );
    let settle = |h: &mut Harness| {
        for _ in 0..4 {
            t.clock.advance(100);
            alice.borrow_mut().tick(ddi_room::Clock::now(&t.clock).0);
            h.run(0.2);
        }
    };
    settle(&mut h);
    use super::options_room::testing;
    settings(&mut h);
    // Round RD: the room's chat asks nothing of its host: no trip.
    testing::step(&mut h, &env, "room.twitch_chat", 1);
    settle(&mut h);
    assert_eq!(top(&h), "options", "the chat: no trip: {:?}", h.ui.layers());
    assert_eq!(attempts.get(), 0);
    let set = t.server.borrow().state().twitch.clone().expect("set");
    assert_eq!((set.mirror, set.chat), (TwitchMirror::Off, TwitchChat::Emotes));
    // A trip for each feature in turn, each as the person takes it.
    for (feature, k, granted) in [
        ("bans", 1, vec!["bans"]),
        ("blocks", 2, vec!["bans", "blocks"]),
    ] {
        testing::step(&mut h, &env, "room.twitch_bans", 1);
        settle(&mut h);
        assert_eq!(top(&h), "sign-in", "{feature}: its dialog over This room: {:?}", h.ui.layers());
        let code = crate::state::online::api::grouped_code(&format!("ABC23{k}"));
        assert!(h.texts().iter().any(|s| s.contains(&code)), "{feature}: its code shown: {:?}", h.texts());
        assert_eq!(attempts.get(), k, "{feature}: one attempt");
        // The browser: the code typed, Twitch's consent, back.
        t.server.borrow_mut().grant_twitch(&Identity::new("dev:alice"), &granted);
        done.set(k);
        settle(&mut h);
        settle(&mut h);
        assert_eq!(top(&h), "options", "{feature}: back on This room: {:?}", h.ui.layers());
        assert_eq!(entered.get(), 0, "{feature}: no room entered again over it");
        assert!(matches!(online.borrow().sign_in_state(), SignIn::Idle));
    }
    let set = t.server.borrow().state().twitch.clone().expect("set");
    assert_eq!((set.mirror, set.chat), (TwitchMirror::BansAndBlocks, TwitchChat::Emotes));
    // A third trip asked (the access gone meanwhile), canceled, and the
    // room closed: the home shown under it asks nothing (it once showed
    // its own sign-in dialog for a trip left so).
    t.server.borrow_mut().grant_twitch(&Identity::new("dev:alice"), &[]);
    testing::step(&mut h, &env, "room.twitch_bans", -1);
    settle(&mut h);
    assert_eq!(top(&h), "sign-in");
    assert_eq!(attempts.get(), 3);
    for _ in 0..8 {
        if top(&h) == "multiplayer" {
            break;
        }
        if top(&h) == crate::LEAVE_QUESTION {
            h.tap(PointerKind::Mouse, "Confirm");
        } else {
            h.key("Escape", "Escape");
        }
        settle(&mut h);
    }
    assert_eq!(top(&h), "multiplayer", "{:?}", h.ui.layers());
    h.run(1.0);
    assert!(!h.ui.layers().iter().any(|l| l.name == "sign-in"), "{:?}", h.ui.layers());
    assert!(matches!(online.borrow().sign_in_state(), SignIn::Idle));
    // A trip still waiting whose dialog went with the screen that asked
    // for it is stopped once the home shows, never shown there.
    online
        .borrow_mut()
        .connect_twitch_for(Dest::Room("Room000001".into()), "blocks", None);
    h.run(1.0);
    assert_eq!(attempts.get(), 4);
    assert!(!h.ui.layers().iter().any(|l| l.name == "sign-in"), "{:?}", h.ui.layers());
    assert!(matches!(online.borrow().sign_in_state(), SignIn::Idle));
}

/// Round RD2 (the maintainer, 2026-11-25): desktop, a host whose Twitch
/// access ended in their room: the room's song select says so on its
/// status line with "Allow on Twitch" beside it; the button opens the
/// code's dialog for the permissions the access had, and once Twitch
/// allows them the room's bans are back as they were (the chat never
/// left), Host options untouched.
#[test]
fn desktops_host_puts_the_bans_back_from_the_status_line() {
    use crate::state::online::tests::room::client;
    use ddi_room::{Identity, TwitchChat, TwitchMirror};
    use std::cell::Cell;
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let t = Three::new(false);
    let (done, attempts) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let online = desktop_person(&t.server, "alice", done.clone(), attempts.clone());
    let alice: SharedRoom = Rc::new(RefCell::new(client(&t.server, online.clone(), "alice", 1_000)));
    let her = Identity::new("dev:alice");
    let env = env();
    let orders = Orders::default();
    let mut h = harness();
    h.push(
        sample::room_select(&env, alice.clone(), songs_of(&["Alpha One"]))
            .with_room(alice.clone(), shell(&alice, &orders)),
    );
    let settle = |h: &mut Harness| {
        for _ in 0..4 {
            t.clock.advance(100);
            alice.borrow_mut().tick(ddi_room::Clock::now(&t.clock).0);
            h.run(0.2);
        }
    };
    settle(&mut h);
    t.server.borrow_mut().grant_twitch(&her, &["bans"]);
    online.borrow_mut().read_me_again();
    settle(&mut h);
    alice.borrow_mut().choose_twitch(TwitchMirror::Bans, TwitchChat::Emotes);
    settle(&mut h);
    let level = || t.server.borrow().state().twitch.clone().map(|s| (s.mirror, s.chat));
    assert_eq!(level(), Some((TwitchMirror::Bans, TwitchChat::Emotes)));
    t.server.borrow_mut().end_twitch(&her);
    settle(&mut h);
    settle(&mut h);
    assert_eq!(level(), Some((TwitchMirror::Off, TwitchChat::Emotes)), "the chat stays");
    let line = String::from(ddi_l10n::msg::room::twitch_ended());
    assert!(h.texts().iter().any(|s| s.contains(&line)), "{:?}", h.texts());
    assert!(h.ui.actor(super::room::RESTORE_BANS).is_some_and(|a| a.visible));
    press(&mut h, super::room::RESTORE_BANS);
    settle(&mut h);
    assert_eq!(top(&h), "sign-in", "{:?}", h.ui.layers());
    assert_eq!(attempts.get(), 1);
    let code = crate::state::online::api::grouped_code("ABC231");
    assert!(h.texts().iter().any(|s| s.contains(&code)), "{:?}", h.texts());
    t.server.borrow_mut().grant_twitch(&her, &["bans"]);
    done.set(1);
    settle(&mut h);
    settle(&mut h);
    assert!(!h.ui.layers().iter().any(|l| l.name == "sign-in"), "{:?}", h.ui.layers());
    assert_eq!(level(), Some((TwitchMirror::Bans, TwitchChat::Emotes)), "back as it was");
    assert!(!alice.borrow().bans_restore_offered());
    assert_eq!(
        crate::state::twitch::host_wanted(),
        crate::state::twitch::HostTwitch { mirror: TwitchMirror::Bans, chat: TwitchChat::Emotes }
    );
}

/// Round RD (the maintainer, 2026-11-25): desktop, a host signed in
/// without what their new room's Twitch bans need makes a private room:
/// the home shows the trip through Twitch with its code and why, and the
/// room is made when it ends, with the bans where Twitch allowed them and
/// without where the person canceled (then nothing more is asked this
/// session); Host options' rows are remembered for the next room, Off
/// included, and a room made without the bans asked for says so once.
#[test]
fn desktops_private_room_asks_for_the_bans_at_creation_and_the_room_is_made_either_way() {
    use crate::state::online::SignIn;
    use crate::state::settings::Settings;
    use crate::state::twitch::{HOST_DEFAULT, HostTwitch, host_declined};
    use ddi_room::{Identity, TwitchChat, TwitchMirror};
    use std::cell::Cell;
    for cancel in [false, true] {
        ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
        let t = Three::new(false);
        let (done, attempts) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let online = desktop_person(&t.server, "alice", done.clone(), attempts.clone());
        let env = env();
        let entered = Rc::new(Cell::new(0));
        let home_shell: super::online::OnlineShell = {
            let entered = entered.clone();
            Rc::new(move |call, _cx| {
                if let super::online::OnlineCall::EnterRoom(_) = call {
                    entered.set(entered.get() + 1);
                }
            })
        };
        let mut h = harness();
        h.push(super::online_home::Home::new(env.clone(), online.clone(), home_shell));
        h.run(0.5);
        assert!(online.borrow().me().is_some(), "signed in, no Twitch access");
        h.tap(PointerKind::Mouse, "Choice.private");
        h.run(0.5);
        assert_eq!(top(&h), "sign-in", "cancel {cancel}: {:?}", h.ui.layers());
        assert_eq!(attempts.get(), 1);
        let texts = h.texts().join(" ");
        assert!(texts.contains("ABC-231"), "its code: {texts}");
        assert!(texts.contains(&String::from(ddi_l10n::msg::room::host_trip_why())), "{texts}");
        if cancel {
            h.tap(PointerKind::Mouse, "Cancel");
        } else {
            t.server.borrow_mut().grant_twitch(&Identity::new("dev:alice"), &["bans"]);
            done.set(1);
        }
        for _ in 0..6 {
            h.run(0.3);
        }
        assert!(!h.ui.layers().iter().any(|l| l.name == "sign-in"), "{:?}", h.ui.layers());
        assert_eq!(entered.get(), 1, "cancel {cancel}: the room made and entered");
        assert!(matches!(online.borrow().sign_in_state(), SignIn::Idle));
        assert_eq!(host_declined(), cancel);
        let mirror = if cancel { TwitchMirror::Off } else { TwitchMirror::Bans };
        assert_eq!(
            online.borrow_mut().take_made("Room000001"),
            Some((HOST_DEFAULT, Some(HostTwitch { mirror, chat: TwitchChat::Emotes })))
        );
        // Round RD2: canceled, the next room starts with the bans off
        // (the chat's choice untouched); allowed, nothing saved.
        assert_eq!(
            Settings::load().host_defaults().twitch,
            cancel.then_some(HostTwitch { mirror: TwitchMirror::Off, chat: TwitchChat::Emotes }),
            "cancel {cancel}"
        );
    }
    // A room's rows are not the next room's (round ST3: Battle → When you
    // host is, and This room's Keep as my defaults); a room made asking
    // for the bans without them says so once.
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let t = Three::new(false);
    t.server.borrow_mut().grant_twitch(&Identity::new("dev:alice"), &["bans"]);
    let settle = |t: &Three| {
        for _ in 0..4 {
            t.clock.advance(100);
            let now = ddi_room::Clock::now(&t.clock).0;
            t.alice.borrow_mut().tick(now);
        }
    };
    settle(&t);
    t.alice.borrow_mut().choose_twitch(TwitchMirror::Bans, TwitchChat::Off);
    assert_eq!(Settings::load().host_defaults().twitch, None, "the room's alone");
    t.alice.borrow_mut().choose_twitch(TwitchMirror::Off, TwitchChat::Off);
    assert_eq!(crate::state::twitch::host_wanted(), HOST_DEFAULT);
    // Bob may not change it: nothing remembered on his device.
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    t.bob.borrow_mut().choose_twitch(TwitchMirror::Bans, TwitchChat::Emotes);
    assert_eq!(Settings::load().host_defaults().twitch, None);
    let online = t.alice.borrow().online_link().unwrap().online().clone();
    online.borrow_mut().set_made(
        "Room000001",
        HOST_DEFAULT,
        Some(HostTwitch { mirror: TwitchMirror::Off, chat: TwitchChat::Emotes }),
    );
    settle(&t);
    assert_eq!(
        t.alice.borrow().link_notice(),
        Some(crate::state::online::link::LinkNotice::TwitchBansOff)
    );
    assert_eq!(online.borrow_mut().take_made("Room000001"), None, "once");
}

thread_local! {
    static TB_NOW: std::cell::Cell<f64> = const { std::cell::Cell::new(1_800_000_000_000.0) };
}

fn tb_now() -> f64 {
    TB_NOW.with(std::cell::Cell::get)
}

/// Round TB: what marks a Twitch permission used on this device, for its
/// next sign-in to ask for again: a room this person hosts with the
/// feature on (bans, blocks; since round RD not the chat, which asks
/// nothing of the host), and a room whose host's chat this device shows
/// (its "Twitch chat in rooms" on, its access allowing chat). Turning a
/// feature off gives nothing up.
#[test]
fn hosting_with_twitch_on_and_showing_a_hosts_chat_mark_permissions_used() {
    use crate::state::online::tests::room::tick;
    use crate::state::online::Dest;
    use crate::state::settings::Settings;
    use ddi_room::{Identity, TwitchChat, TwitchMirror};
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    ddi_platform::storage::install_clock(tb_now);
    let t = Three::new(false);
    let used = || Settings::load().twitch_used.keys().cloned().collect::<Vec<_>>();
    t.server
        .borrow_mut()
        .grant_twitch(&Identity::new("dev:alice"), &["blocks", "bans", "chat"]);
    let alice = |ms| tick(&t.clock, &mut [&mut t.alice.borrow_mut()], ms);
    alice(400);
    assert!(used().is_empty(), "nothing on: nothing used");
    t.alice.borrow_mut().set_twitch(TwitchMirror::BansAndBlocks, TwitchChat::Off);
    alice(400);
    assert_eq!(used(), ["blocks"]);
    // Round RD: the room's chat asks nothing of its host, so hosting it
    // marks nothing (this device's own option is off).
    t.alice.borrow_mut().set_twitch(TwitchMirror::Off, TwitchChat::Emotes);
    alice(400);
    assert_eq!(used(), ["blocks"], "off keeps what was used; the chat asks nothing");
    t.alice.borrow_mut().set_twitch(TwitchMirror::Off, TwitchChat::Off);
    alice(400);
    assert_eq!(used(), ["blocks"]);
    // Bob's device (its own settings) in a room that shows alice's chat.
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    t.alice.borrow_mut().set_twitch(TwitchMirror::Off, TwitchChat::Emotes);
    alice(400);
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let bob = |ms| tick(&t.clock, &mut [&mut t.bob.borrow_mut()], ms);
    bob(400);
    assert!(used().is_empty(), "the device's option off: nothing used");
    let mut s = Settings::load();
    s.twitch_chat = ddi_chat::Level::Emotes;
    s.save();
    bob(400);
    assert!(used().is_empty(), "no access to chat: nothing shown");
    t.server
        .borrow_mut()
        .grant_twitch(&Identity::new("dev:bob"), &["chat"]);
    let online = t.bob.borrow().online_link().unwrap().online().clone();
    online.borrow_mut().returned(Dest::Room("Room000001".into()));
    bob(400);
    assert_eq!(used(), ["chat"]);
}

/// Round TW1b: a trip through Twitch canceled changes nothing and the
/// status line says so; the setting asked is forgotten.
#[test]
fn a_canceled_trip_changes_nothing_and_says_so() {
    let t = Three::new(false);
    let ea = env();
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    t.settle(400, &mut [&mut ha]);
    settings(&mut ha);
    // (The bans: the room's chat asks no trip since round RD.)
    super::options_room::testing::step(&mut ha, &ea, "room.twitch_bans", 1);
    t.settle(400, &mut [&mut ha]);
    let online = t.alice.borrow().online_link().unwrap().online().clone();
    online
        .borrow_mut()
        .sign_in_canceled(crate::state::online::Dest::Room("Room000001".into()));
    t.settle(400, &mut [&mut ha]);
    assert_eq!(t.server.borrow().state().twitch, None);
    assert_eq!(
        t.alice.borrow().link_notice(),
        Some(crate::state::online::link::LinkNotice::TwitchNotConnected)
    );
}

/// Round SF, item 2 (the maintainer, 2026-11-20: "On the desktop app,
/// with the twitch device code flow the code should be rendered with
/// emphasis and with copy on click behavior"): desktop's sign-in dialog
/// shows the attempt's code large on a plate of its own, and a click, a
/// tap, Enter on it or a pad's confirm copies it (the shell's clipboard,
/// never the real one here: a request), "Copied" in the plate's place
/// for two seconds, said once however often it is pressed. The first
/// focus stays the dialog's action; the arrows reach the plate. It fits
/// a small window.
#[test]
fn desktops_sign_in_code_is_large_and_copied_when_pressed() {
    use crate::nav::MenuAction;
    use crate::screens::online_home::{CODE, SignInDialog};
    use crate::state::online::api::{ApiResponse, Method};
    use crate::state::online::tests::{err, ok, rig};
    use crate::state::online::{Dest, Platform};
    use std::cell::Cell;
    for size in [[1280.0, 720.0], [640.0, 400.0]] {
        let r = rig(
            Platform::Desktop,
            Box::new(|req| match (req.method, req.path.as_str()) {
                (Method::Get, "/me") => err(401, "signed_out"),
                (Method::Post, "/auth/attempts") => Some(ApiResponse {
                    status: 201,
                    body: r#"{"attempt_id":"a1","poll_secret":"s1","open_url":"http://api/auth/attempts/a1/open","user_code":"K7MX3Q","expires_at_ms":9}"#.into(),
                    session: None,
                }),
                (Method::Get, "/auth/attempts/a1") => {
                    ok(r#"{"status":"pending","return":"/mp","expires_at_ms":9}"#)
                }
                _ => None,
            }),
        );
        r.online.borrow_mut().check();
        r.online.borrow_mut().poll(0);
        r.online.borrow_mut().sign_in(Dest::Home);
        r.online.borrow_mut().poll(0);
        let env = env();
        let mut h = crate::testing::Harness::with_gestures(
            super::DESIGN,
            size,
            1.0,
            crate::TextMode::Own,
            false,
        );
        h.push(SignInDialog::new(
            env.clone(),
            r.online.clone(),
            Dest::Home,
            Rc::new(Cell::new(true)),
        ));
        h.run(0.3);
        let copies = |h: &Harness| -> Vec<String> {
            h.requests
                .iter()
                .filter_map(|q| match q {
                    crate::UiRequest::CopyText(t, _) => Some(t.clone()),
                    _ => None,
                })
                .collect()
        };
        // The code large, on its own plate, inside the dialog.
        assert_eq!(said(&h, "Code.Text"), "K7M-X3Q");
        assert!(
            has(&h, "Type this code in the page your browser opened."),
            "{:?}",
            h.texts()
        );
        let text = h.ui.bounds("Code.Text").expect("drawn");
        let plate = h.ui.bounds(CODE).expect("its plate");
        let panel = h.ui.bounds("Panel").expect("the dialog");
        assert!(text[3] - text[1] >= 30.0, "large: {text:?}");
        assert!(plate[0] >= panel[0] && plate[2] <= panel[2] && plate[3] <= panel[3], "{size:?}");
        assert!(text[0] > plate[0] && text[2] < plate[2], "{text:?} in {plate:?}");
        assert_eq!(said(&h, "Code.Hint"), "Copy");
        assert_eq!(h.ui.focused(), Some("Browser"), "the first focus");
        // A click on its words: copied, said.
        h.tap(PointerKind::Mouse, "Code.Text");
        h.run(0.2);
        assert_eq!(copies(&h), ["K7M-X3Q"]);
        assert_eq!(said(&h, "Code.Hint"), "Copy", "the shell has not said yet");
        h.answer_copy(true);
        h.run(0.2);
        assert_eq!(said(&h, "Code.Hint"), "Copied");
        // A tap on the plate's edge, then Enter on it: copied again, the
        // words as they were.
        h.tap_at(PointerKind::Touch, [plate[0] + 4.0, plate[1] + 4.0]);
        h.answer_copy(true);
        h.run(1.0);
        assert_eq!(h.ui.focused(), Some(CODE));
        h.key("Enter", "Enter");
        h.answer_copy(true);
        h.run(1.5);
        assert_eq!(copies(&h).len(), 3);
        assert_eq!(said(&h, "Code.Hint"), "Copied");
        h.run(0.6);
        assert_eq!(said(&h, "Code.Hint"), "Copy", "gone after a moment");
        // From the buttons by the arrows, and a pad's confirm.
        h.key("ArrowDown", "ArrowDown");
        h.run(0.2);
        assert_ne!(h.ui.focused(), Some(CODE));
        h.key("ArrowUp", "ArrowUp");
        h.run(0.2);
        assert_eq!(h.ui.focused(), Some(CODE));
        h.pad(MenuAction::Start, true);
        h.pad(MenuAction::Start, false);
        h.run(0.2);
        assert_eq!(copies(&h).len(), 4);
        assert!(copies(&h).iter().all(|c| c == "K7M-X3Q"));
    }
}

/// Round DC (the maintainer, 2026-11-20: "yes, the same plate"): joining a
/// room by its link while signed out on desktop shows the attempt's code
/// on the invite's page as the sign-in dialog does
/// ([`super::code_plate`]): large on its plate under the line that says
/// to type it; a click, a tap, Enter or a pad's confirm on it copies it
/// (a request: the real clipboard is never written by a test), Copied in
/// place of Copy for two seconds once the shell says it is copied.
#[test]
fn an_invites_page_shows_the_sign_in_code_on_its_plate() {
    use crate::nav::MenuAction;
    use crate::screens::online::{OnlinePage, OnlineScreen};
    use crate::state::online::api::{ApiResponse, Method};
    use crate::state::online::tests::{INVITE, err, ok, rig};
    use crate::state::online::Platform;
    for size in [[1280.0, 720.0], [640.0, 400.0]] {
        let r = rig(
            Platform::Desktop,
            Box::new(|req| match (req.method, req.path.as_str()) {
                (Method::Get, "/me") => err(401, "signed_out"),
                (Method::Get, p) if p.starts_with("/invites/") => ok(
                    r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"open","members":2}"#,
                ),
                (Method::Post, "/auth/attempts") => Some(ApiResponse {
                    status: 201,
                    body: r#"{"attempt_id":"a1","poll_secret":"s1","open_url":"http://api/auth/attempts/a1/open","user_code":"K7MX3Q","expires_at_ms":9}"#.into(),
                    session: None,
                }),
                (Method::Get, "/auth/attempts/a1") => {
                    ok(r#"{"status":"pending","return":"/mp","expires_at_ms":9}"#)
                }
                _ => None,
            }),
        );
        r.online.borrow_mut().check();
        r.online.borrow_mut().poll(0);
        let mut h = crate::testing::Harness::with_gestures(
            super::DESIGN,
            size,
            1.0,
            crate::TextMode::Own,
            false,
        );
        h.push(OnlineScreen::new(
            env(),
            r.online.clone(),
            OnlinePage::Invite(INVITE.into()),
            Rc::new(|_, _| {}),
        ));
        h.run(0.5);
        assert!(h.ui.bounds("Code.Text").is_none(), "no code before signing in");
        // Sign in (the page's Join, signed out).
        r.online.borrow_mut().join_invite();
        r.online.borrow_mut().poll(0);
        h.run(0.5);
        let copies = |h: &Harness| -> Vec<String> {
            h.requests
                .iter()
                .filter_map(|q| match q {
                    crate::UiRequest::CopyText(t, _) => Some(t.clone()),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(said(&h, "Code.Text"), "K7M-X3Q", "{size:?}");
        assert!(
            has(&h, "Type this code in the page your browser opened."),
            "{:?}",
            h.texts()
        );
        let text = h.ui.bounds("Code.Text").expect("drawn");
        assert!(text[3] - text[1] >= 30.0, "large: {text:?}");
        assert_eq!(said(&h, "Code.Hint"), "Copy");
        // A click on its words: copied, said.
        h.tap(PointerKind::Mouse, "Code.Text");
        h.run(0.3);
        assert_eq!(copies(&h), ["K7M-X3Q"]);
        assert_eq!(said(&h, "Code.Hint"), "Copy", "the shell has not said yet");
        h.answer_copy(true);
        h.run(0.3);
        assert_eq!(said(&h, "Code.Hint"), "Copied");
        // A tap on the plate's edge, then Enter on it: copied again; the
        // words back after their moment.
        let plate = h.ui.bounds("Code.Text").map(|t| [t[0] - 30.0, t[1] - 10.0]).unwrap();
        h.tap_at(PointerKind::Touch, plate);
        h.answer_copy(true);
        h.run(0.5);
        h.key("Enter", "Enter");
        h.answer_copy(true);
        h.run(0.3);
        assert_eq!(copies(&h).len(), 3, "{size:?}");
        assert_eq!(said(&h, "Code.Hint"), "Copied");
        h.run(2.2);
        assert_eq!(said(&h, "Code.Hint"), "Copy", "gone after a moment");
        // A pad's confirm on the focused plate.
        h.pad(MenuAction::Start, true);
        h.pad(MenuAction::Start, false);
        h.run(0.3);
        assert_eq!(copies(&h).len(), 4);
        assert!(copies(&h).iter().all(|c| c == "K7M-X3Q"));
    }
}

/// Round TU2 (the maintainer, 2026-11-27: "Let's go with the quiet
/// line"): wherever a person signs in, one muted line says that signing
/// in means agreeing to the terms of use, the terms and the privacy note
/// as links after it, and nothing more to press. The sign-in dialog has
/// it before its press (the web's, which leaves for Twitch) and under
/// desktop's code; a trip for Twitch access, made signed in, has none.
/// An invite's page has it under its Sign in with Twitch to join, and
/// not once signed in. Its links open the pages in the press.
#[test]
fn signing_in_says_it_agrees_to_the_terms() {
    use crate::screens::online::{OnlinePage, OnlineScreen};
    use crate::screens::online_home::{CODE, SIGN_IN_PRIVACY, SIGN_IN_TERMS, SignInDialog};
    use crate::state::online::api::{ApiResponse, Method};
    use crate::state::online::tests::{INVITE, err, ok, rig};
    use crate::state::online::{Dest, Platform};
    use std::cell::Cell;
    let line = "Signing in means that you agree to the terms of use.";
    let opened = |h: &Harness| -> Vec<String> {
        h.requests
            .iter()
            .filter_map(|q| match q {
                crate::UiRequest::OpenUrl(u) => Some(u.clone()),
                _ => None,
            })
            .collect()
    };
    let harness = |size: [f32; 2]| {
        crate::testing::Harness::with_gestures(super::DESIGN, size, 1.0, crate::TextMode::Own, false)
    };
    for platform in [Platform::Web, Platform::Desktop] {
        for size in [[1280.0, 720.0], [390.0, 844.0]] {
            let r = rig(
                platform,
                Box::new(|req| match (req.method, req.path.as_str()) {
                    (Method::Get, "/me") => err(401, "signed_out"),
                    (Method::Get, p) if p.starts_with("/invites/") => ok(
                        r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"open","members":2}"#,
                    ),
                    (Method::Post, "/auth/attempts") => Some(ApiResponse {
                        status: 201,
                        body: r#"{"attempt_id":"a1","poll_secret":"s1","open_url":"http://api/auth/attempts/a1/open","user_code":"K7MX3Q","expires_at_ms":9}"#.into(),
                        session: None,
                    }),
                    (Method::Get, "/auth/attempts/a1") => {
                        ok(r#"{"status":"pending","return":"/mp","expires_at_ms":9}"#)
                    }
                    _ => None,
                }),
            );
            r.online.borrow_mut().check();
            r.online.borrow_mut().poll(0);
            // The dialog before its press: the line inside the panel,
            // above the buttons; its links open the pages.
            let mut h = harness(size);
            h.push(SignInDialog::new(
                env(),
                r.online.clone(),
                Dest::Home,
                Rc::new(Cell::new(true)),
            ));
            h.run(0.3);
            assert!(says_words(&h, line), "{platform:?} {size:?}: {:?}", h.texts());
            let panel = h.ui.bounds("Panel").expect("the dialog");
            let confirm = h.ui.bounds("Confirm").expect("its press");
            for name in ["SignIn.Agree0", SIGN_IN_TERMS, SIGN_IN_PRIVACY] {
                let b = h.ui.bounds(name).unwrap_or_else(|| panic!("{name}"));
                assert!(b[0] >= panel[0] && b[2] <= panel[2], "{name} {b:?} in {panel:?}");
                assert!(b[3] <= confirm[1], "{name} {b:?} above {confirm:?}");
            }
            assert_eq!(h.ui.focused(), Some("Confirm"), "the first focus stays the press");
            h.tap(PointerKind::Mouse, SIGN_IN_TERMS);
            h.tap(PointerKind::Mouse, SIGN_IN_PRIVACY);
            h.run(0.2);
            assert_eq!(opened(&h), ["terms.html", "privacy.html"]);
            assert!(h.ui.bounds("Panel").is_some(), "the dialog stays");
            if platform == Platform::Desktop {
                // Desktop's wait for the browser: the line under the code.
                r.online.borrow_mut().sign_in(Dest::Home);
                r.online.borrow_mut().poll(0);
                h.run(0.5);
                let plate = h.ui.bounds(CODE).expect("the code's plate");
                let agree = h.ui.bounds("SignIn.Agree0").expect("the line");
                assert!(agree[1] >= plate[3], "{agree:?} under {plate:?}");
                r.online.borrow_mut().cancel_sign_in();
                r.online.borrow_mut().clear_sign_in();
            }
            // An invite's page, signed out: under its sign-in.
            let mut h = harness(size);
            let e = env();
            h.push(OnlineScreen::new(
                e.clone(),
                r.online.clone(),
                OnlinePage::Invite(INVITE.into()),
                Rc::new(|_, _| {}),
            ));
            h.run(0.5);
            assert!(says_words(&h, line), "{platform:?} {size:?}: {:?}", h.texts());
            let (_, actions) = crate::screens::online::invite_page(&r.online.borrow());
            assert!(actions.contains(&"join".to_string()));
            let items = e.state.borrow().page_items.clone();
            assert!(items.iter().any(|i| i == "link:terms.html"), "{items:?}");
            assert!(items.iter().any(|i| i == "link:privacy.html"), "{items:?}");
        }
    }
    // A trip for Twitch access (signed in): no line.
    let r = rig(
        Platform::Desktop,
        Box::new(|req| match (req.method, req.path.as_str()) {
            (Method::Get, "/me") => ok(crate::state::online::tests::ME),
            _ => None,
        }),
    );
    r.online.borrow_mut().check();
    r.online.borrow_mut().poll(0);
    let mut h = harness([1280.0, 720.0]);
    h.push(SignInDialog::connecting(env(), r.online.clone(), Dest::Home, "chat", None));
    h.run(0.3);
    assert!(!says_words(&h, line), "{:?}", h.texts());
    assert!(h.ui.bounds(SIGN_IN_TERMS).is_none());
}

/// Round TW3: desktop's trip through Twitch for a Twitch feature (Options'
/// "Twitch chat in rooms", a room's Host options) shows its own dialog:
/// the attempt's code to type in the browser's page (which no screen
/// showed before, so the trip could not be finished), the browser opened,
/// and, once the access grants the scope, it closes and says so.
#[test]
fn desktops_twitch_trip_shows_its_code_and_ends_connected() {
    use crate::screens::online_home::SignInDialog;
    use crate::state::online::api::{ApiResponse, Method};
    use crate::state::online::tests::{ME, ok, rig};
    use crate::state::online::{Dest, Platform};
    use std::cell::RefCell;
    use std::rc::Rc;
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let polls = Rc::new(RefCell::new(0));
    let p = polls.clone();
    let r = rig(
        Platform::Desktop,
        Box::new(move |req| match (req.method, req.path.as_str()) {
            (Method::Post, "/auth/attempts") => {
                assert!(req.body.as_deref().unwrap_or("").contains(r#""scopes":"chat""#), "{req:?}");
                Some(ApiResponse {
                    status: 201,
                    body: r#"{"attempt_id":"a1","poll_secret":"s1","open_url":"http://api/auth/attempts/a1/open","user_code":"ABC234","expires_at_ms":9}"#.into(),
                    session: None,
                })
            }
            (Method::Get, "/auth/attempts/a1") => {
                *p.borrow_mut() += 1;
                if *p.borrow() < 4 {
                    ok(r#"{"status":"pending","return":"/mp","expires_at_ms":9}"#)
                } else {
                    ok(r#"{"status":"done","session_token":"tok","return":"/mp","expires_at_ms":9}"#)
                }
            }
            (Method::Get, "/me") => {
                let mut me: serde_json::Value = serde_json::from_str(ME).unwrap();
                let features: Vec<&str> = if *p.borrow() >= 4 { vec!["chat"] } else { vec![] };
                me["twitch"] = serde_json::json!({ "features": features, "login": "carol" });
                ok(&me.to_string())
            }
            _ => None,
        }),
    );
    r.online.borrow_mut().check();
    r.online.borrow_mut().poll(0);
    assert!(r.online.borrow().me().is_some());
    r.online
        .borrow_mut()
        .connect_twitch_chat(Dest::Home, ddi_chat::Level::Messages);
    let told = Rc::new(RefCell::new(None));
    let t = told.clone();
    let env = env();
    // Desktop's UI: no gesture asked of what opens the browser.
    let mut h = crate::testing::Harness::with_gestures(
        super::DESIGN,
        [1280.0, 720.0],
        1.0,
        crate::TextMode::Own,
        false,
    );
    h.push(SignInDialog::connecting(
        env.clone(),
        r.online.clone(),
        Dest::Home,
        "chat",
        Some(Rc::new(move |connected, _| *t.borrow_mut() = Some(connected))),
    ));
    h.frame(0.016);
    h.frame(0.016);
    let code = crate::state::online::api::grouped_code("ABC234");
    assert!(h.texts().iter().any(|t| t.contains(&code)), "{:?}", h.texts());
    assert!(
        h.requests
            .iter()
            .any(|q| matches!(q, crate::UiRequest::OpenUrl(u) if u.ends_with("/a1/open"))),
        "the browser opened"
    );
    for _ in 0..40 {
        h.run(0.5);
        if told.borrow().is_some() {
            break;
        }
    }
    assert_eq!(*told.borrow(), Some(true));
    assert_eq!(
        crate::state::settings::Settings::load().twitch_chat,
        ddi_chat::Level::Messages,
        "made by itself"
    );
}


/// Round RL4 (revision 22): choosing by the group on Room songs. Under
/// Song choice: Group a member's Enter marks the song shown as their
/// choice (his row "Chosen by you", the host's "Chosen by bob"; the status
/// line counts the choices and says that a host's choice starts the
/// draw); the host's hint says her Enter starts it, and it does: the
/// countdown on everyone's status line, named as hers; a watcher's Enter
/// is told why it does nothing; everyone who may choose has, so the draw
/// comes three seconds after the opening, its reveal over both screens
/// (`room-draw`), and the stage's Ready card only once it is over; the
/// choices are empty for the next stage.
#[test]
fn choosing_by_the_group_on_room_songs() {
    let t = Three::over(|s| s.next.rules.choice = ddi_room::SongChoice::Group, false);
    listed(&t, &["Alpha One", "Bravo One", "Charlie One"], 1);
    t.step(400);
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb]);
    // Carol watches: she may not choose, and is told why.
    t.carol.borrow_mut().set_intent(ddi_room::Intent::Watch).unwrap();
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert_eq!(view(&eb).choice, "group");
    assert_eq!(view(&eb).status, "Choose stage 1's song. The draw starts when a host or co-host chooses.");
    assert_eq!(view(&ea).status, "Choose stage 1's song. Your choice starts the draw.");
    assert!(ea.state.borrow().hints.iter().any(|h| h.contains("Choose this song and start the draw")), "{:?}", ea.state.borrow().hints);
    assert!(eb.state.borrow().hints.iter().any(|h| h == "Choose this song" || h.ends_with("Choose this song")), "{:?}", eb.state.borrow().hints);
    // Bob's Enter: his choice.
    hb.key("Enter", "Enter");
    hb.run(0.1);
    t.settle(400, &mut [&mut ha, &mut hb]);
    let bobs = view(&eb).my_choice.expect("Bob chose");
    assert!(hb.texts().iter().any(|x| x.starts_with("Chosen by you")), "{:?}", hb.texts());
    assert!(ha.texts().iter().any(|x| x.starts_with("Chosen by bob")), "{:?}", ha.texts());
    hb.run(0.1);
    assert!(eb.state.borrow().hints.iter().any(|h| h.contains("Take back your choice")), "{:?}", eb.state.borrow().hints);
    assert_eq!(view(&ea).status, "1 of 2 chose stage 1's song. Your choice starts the draw.");
    assert!(view(&ea).draw.is_none(), "a member's choice starts nothing");
    // A watcher's Enter does nothing but say why.
    let chart = t.carol.borrow().room_songs()[0].charts[0].chart.clone();
    let refused = t.carol.borrow_mut().choose(ddi_room::RoomSongId(bobs), &chart).unwrap_err();
    assert_eq!(
        String::from(super::room::refusal_text(&refused)),
        "You're watching, so you don't choose: only players choose the next song."
    );
    t.carol.borrow_mut().clear_refusal();
    assert_eq!(
        String::from(super::room::group_status(&t.carol.borrow())),
        "1 of 2 players chose stage 1's song. Only players choose."
    );
    // The host's Enter starts the draw.
    ha.key("Enter", "Enter");
    ha.run(0.1);
    t.step(100);
    ha.run(0.1);
    hb.run(0.1);
    assert_eq!(view(&ea).draw_by, Some(1));
    let status = view(&eb).status;
    assert!(status.starts_with("The draw in ") && status.ends_with("· 2 of 2 chose · started by alice"), "{status}");
    assert!(view(&ea).status.ends_with("started by you"), "{}", view(&ea).status);
    // Everyone who may chose: the draw three seconds after its opening,
    // its reveal over both screens before any prompt.
    let mut revealed = (false, false);
    for _ in 0..30 {
        t.step(200);
        ha.run(0.2);
        hb.run(0.2);
        if top(&ha) == "room-draw" {
            assert!(orders.borrow().is_empty(), "no prompt during the reveal");
            assert!(view(&ea).reveal.is_some());
            revealed.0 = true;
        }
        revealed.1 |= top(&hb) == "room-draw";
        if !orders.borrow().is_empty() {
            break;
        }
    }
    assert_eq!(revealed, (true, true), "the reveal over both screens");
    let s = t.server.borrow().state().clone();
    let record = s.drawn.clone().expect("a draw");
    assert_eq!(record.entries.len(), 2);
    assert!(s.choices.is_empty() && s.draw.is_none());
    // The reveal over both screens; the prompt only after it.
    for _ in 0..10 {
        t.settle(400, &mut [&mut ha, &mut hb]);
    }
    assert_eq!(orders.borrow().len(), 2, "both stages' prompts after the reveal");
    assert!(view(&ea).reveal.is_none());
    assert!(t.alice.borrow().state().choices.is_empty());
}

/// Round RL4b (revision 22): the words of choosing by the group that a
/// first look found missing or untrue. A song in use is said to be
/// chosen too; a draw that waits says whether for players or for the
/// rules; a host who watches is told what starts the draw (switch to
/// Play, or a co-host), and the others that nobody who plays can start
/// it; a choice the room took away (Song choice turned to Host) is told
/// to its maker on the status line; a song the Repeats rule excludes
/// says so in Enter's hint.
#[test]
fn group_choice_says_what_starts_the_draw_and_what_took_a_choice() {
    use ddi_room::{Intent, Rejection};
    assert_eq!(
        String::from(super::room::refusal_text(&crate::state::room::Refusal::Room(Rejection::SongInUse))),
        "That song is picked for a stage or chosen by a player, so it stays for now."
    );
    assert_eq!(
        super::room::draw_waits_why(&Rejection::NotEnoughReady { ready_humans: 1, competitors: 1 }),
        "players"
    );
    assert_eq!(
        super::room::draw_waits_why(&Rejection::RulesNeedReview(ddi_room::RulesProblem::GroupNeedsList)),
        "rules"
    );
    assert_eq!(
        String::from(ddi_l10n::msg::room::status_draw_waits("rules")),
        "The draw waits: a host must check the next match's rules in Room settings first."
    );
    let t = Three::over(|s| s.next.rules.choice = ddi_room::SongChoice::Group, false);
    listed(&t, &["Alpha One", "Bravo One", "Charlie One"], 1);
    t.step(400);
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb]);
    // The host watches: she is told what starts the draw; the others that
    // nobody who plays can.
    t.alice.borrow_mut().set_intent(Intent::Watch).unwrap();
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert_eq!(
        view(&ea).status,
        "You're watching. To start the draw, switch to Play and choose a song."
    );
    assert_eq!(
        view(&eb).status,
        "0 of 2 chose stage 1's song. The draw needs a host or co-host who plays."
    );
    // Bob a co-host: he can start it, and she is told so.
    t.alice.borrow_mut().set_co_host(ddi_room::ParticipantId(2), true).unwrap();
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert_eq!(
        view(&ea).status,
        "You're watching. To start the draw, switch to Play and choose a song, or ask a co-host."
    );
    assert_eq!(view(&eb).status, "Choose stage 1's song. Your choice starts the draw.");
    t.alice.borrow_mut().set_co_host(ddi_room::ParticipantId(2), false).unwrap();
    t.alice.borrow_mut().set_intent(Intent::Play).unwrap();
    t.settle(400, &mut [&mut ha, &mut hb]);
    // Bob chooses; the host turns Song choice to Host: Bob is told.
    let song = t.bob.borrow().room_songs()[0].clone();
    t.bob.borrow_mut().choose(song.id, &song.charts[0].chart).unwrap();
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert!(view(&eb).my_choice.is_some());
    let mut rules = t.alice.borrow().state().next.rules.clone();
    rules.choice = ddi_room::SongChoice::Host;
    t.alice.borrow_mut().save_rules(rules.clone()).unwrap();
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert!(view(&eb).my_choice.is_none());
    assert_eq!(
        view(&eb).status,
        "Your song choice was cleared: the host picks the songs now."
    );
    assert_ne!(view(&ea).status, view(&eb).status, "the host, who changed it, is not told");
    // A match under Not in a row, its first song picked by the host; Song
    // choice: Group from its next stage: the picked song's hint says why
    // it can't be chosen.
    let pick = t.alice.borrow().room_songs()[0].clone();
    t.alice.borrow_mut().pick_listed(pick.id, &pick.charts[0].chart).unwrap();
    t.settle(400, &mut [&mut ha, &mut hb]);
    t.server.borrow_mut().rewrite(|s| {
        let m = s.current.as_mut().expect("a match");
        m.rules.choice = ddi_room::SongChoice::Group;
        m.rules.repeats = ddi_room::Repeats::NotInARow;
    });
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert_eq!(t.bob.borrow().repeat_refused(pick.id), Some(ddi_room::Repeats::NotInARow));
    let mut said = false;
    for _ in 0..3 {
        hb.run(0.1);
        if eb.state.borrow().hints.iter().any(|h| h.contains("Can't choose: the last stage's song")) {
            said = true;
            break;
        }
        hb.key("ArrowDown", "ArrowDown");
        hb.run(0.3);
    }
    assert!(said, "{:?}", eb.state.borrow().hints);
}

/// Round FX: a host's choice made while the last stage was played waits
/// (`ddi_room::Choice::waits`): between stages nothing counts down; her
/// status line says how to start the draw and her chosen song's hint
/// reads "Start the draw"; Bob's says the draw waits for a host; her
/// Enter on the song starts it.
#[test]
fn a_hosts_waiting_choice_says_how_to_start_the_draw() {
    let t = Three::over(|s| s.next.rules.choice = ddi_room::SongChoice::Group, false);
    listed(&t, &["Alpha One", "Bravo One", "Charlie One"], 1);
    t.step(400);
    let (ea, eb) = (env(), env());
    let orders = Orders::default();
    let mut ha = online_select(&ea, &t.alice, songs_of(&["Alpha One"]), &orders);
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut ha, &mut hb]);
    t.carol.borrow_mut().set_intent(ddi_room::Intent::Watch).unwrap();
    hb.key("Enter", "Enter");
    hb.run(0.1);
    ha.key("Enter", "Enter");
    ha.run(0.1);
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert!(view(&ea).my_choice.is_some() && view(&eb).my_choice.is_some());
    // As the room has it where both chose during the last stage's play:
    // the choices waiting, nothing counting down.
    t.server.borrow_mut().rewrite(|s| {
        s.draw = None;
        for c in s.choices.values_mut() {
            c.waits = true;
        }
    });
    for _ in 0..3 {
        t.settle(400, &mut [&mut ha, &mut hb]);
    }
    assert!(view(&ea).draw.is_none(), "nothing counts down by itself");
    assert_eq!(
        view(&ea).status,
        "2 of 2 chose stage 1's song. Your choice waits: press Enter or tap your song to start the draw."
    );
    assert_eq!(
        view(&eb).status,
        "2 of 2 chose stage 1's song. The draw starts when a host or co-host starts it."
    );
    ha.run(0.1);
    assert!(
        ea.state.borrow().hints.iter().any(|h| h.contains("Start the draw")),
        "{:?}",
        ea.state.borrow().hints
    );
    hb.run(0.1);
    assert!(
        eb.state.borrow().hints.iter().any(|h| h.contains("Take back your choice")),
        "Bob's Enter takes his back as ever: {:?}",
        eb.state.borrow().hints
    );
    // Her Enter on her song starts the draw, her choice kept.
    let mine = view(&ea).my_choice;
    ha.key("Enter", "Enter");
    ha.run(0.1);
    t.settle(400, &mut [&mut ha, &mut hb]);
    assert_eq!(view(&ea).draw_by, Some(1));
    assert_eq!(view(&ea).my_choice, mine);
    assert!(view(&ea).status.ends_with("started by you"), "{}", view(&ea).status);
}

/// Round FX: Bob's device has "Twitch chat in rooms" on, the room shows
/// its host's chat and his Twitch access does not allow reading chat: the
/// status line says to allow it on Twitch with the step beside it ("Allow
/// on Twitch"); his press starts the trip through Twitch back to this
/// room (the web's: the server's page with the chat's scope).
#[test]
fn the_rooms_line_offers_the_trip_that_allows_chat() {
    use ddi_room::Identity;
    let mut s = crate::state::settings::Settings::load();
    s.twitch_chat = ddi_chat::Level::Messages;
    s.save();
    let t = Three::new(false);
    t.server.borrow_mut().grant_twitch(&Identity::new("dev:alice"), &["chat"]);
    t.server.borrow_mut().grant_twitch(&Identity::new("dev:bob"), &["bans"]);
    t.step(400);
    let eb = env();
    let orders = Orders::default();
    let mut hb = online_select(&eb, &t.bob, songs_of(&["Bravo One"]), &orders);
    t.settle(400, &mut [&mut hb]);
    assert!(!there(&hb, super::room::ALLOW_CHAT), "no chat shown: nothing offered");
    let me = t.alice.borrow().me();
    t.server
        .borrow_mut()
        .set_twitch(
            me,
            Some(ddi_room::TwitchSetting {
                by: me,
                mirror: ddi_room::TwitchMirror::Off,
                chat: ddi_room::TwitchChat::Emotes,
                user_id: "1".into(),
                login: "alice".into(),
            }),
        )
        .unwrap();
    t.settle(400, &mut [&mut hb]);
    hb.run(0.2);
    assert_eq!(view(&eb).status, "To see the host's chat, allow it on Twitch.");
    assert!(there(&hb, super::room::ALLOW_CHAT), "the step beside the line");
    assert!(hb.texts().iter().any(|x| x == "Allow on Twitch"), "{:?}", hb.texts());
    hb.tap(PointerKind::Mouse, super::room::ALLOW_CHAT);
    hb.run(0.1);
    let online = t.bob.borrow().online_link().unwrap().online().clone();
    assert_eq!(
        online.borrow().sign_in_state(),
        &crate::state::online::SignIn::Completing {
            dest: crate::state::online::Dest::Room("Room000001".into())
        },
        "through Twitch, back to this room"
    );
    crate::state::settings::Settings::default().save();
}

/// Round OC (room model revision 23): under Charts: Adaptive the stage's
/// Ready card has the player's own chart as one row: the chart they
/// usually play preselected (their Medium, the picker's Hard
/// notwithstanding), told the room at once; Left and Right (a pad's or the
/// keyboard's), a tap on its arrows, Enter on the row step it through the
/// song's charts without wrapping, each told; Ready locks it (its arrows
/// go, presses change nothing). The players' rows say each one's chart:
/// the player's and the CPUs' by their level.
#[test]
fn the_ready_card_has_the_players_own_chart_under_adaptive() {
    use crate::MenuAction;
    use ddi_chart::Difficulty::*;
    let row = "Opt.room.chart";
    let room = RoomClient::shared(0, 1);
    assert_eq!(room.borrow().rules().charts, ddi_room::Charts::Adaptive);
    let of = |index: usize, difficulty, meter| ChartEntry {
        difficulty,
        ..chart("dance-single", index, meter)
    };
    let song = SongEntry {
        id: "four".into(),
        title: "Four Charts".into(),
        charts: vec![of(0, Easy, 3), of(1, Medium, 6), of(2, Hard, 9), of(3, Challenge, 12)],
        ..SongEntry::default()
    };
    room.borrow_mut().set_preferred(Medium);
    room.borrow_mut().pick(&song, &song.charts[2]).unwrap();
    let order = room.borrow_mut().take_stage_order().unwrap();
    let stage = order.stage;
    let mut h = harness();
    h.push(
        PromptScreen::new(
            env(),
            Rc::new(RefCell::new({
                let mut st = PromptState::default();
                st.info.chart = "Hard 9 · Single".into();
                st.info.difficulty = "Hard".into();
                st
            })),
            Rc::new(|_, _| {}),
        )
        .with_room(room.clone(), stage, shell(&room, &Orders::default())),
    );
    h.run(0.5);
    let key = |i: usize| song.charts[i].digest.map(|d| ddi_room::ChartKey::new(d.to_string()));
    let start = |room: &SharedRoom| {
        let r = room.borrow();
        r.state().start_of(stage, r.me()).cloned()
    };
    assert!(there(&h, row));
    assert_eq!(said(&h, &format!("{row}.Label")), "Your chart");
    assert!(said(&h, &format!("{row}.Value")).starts_with("MEDIUM"), "{}", said(&h, &format!("{row}.Value")));
    // The card's chart line names the player's own, not the pick's.
    assert!(has(&h, "Medium 6 · Single"), "{:?}", h.texts());
    assert!(!has(&h, "Hard 9 · Single"));
    assert_eq!(start(&room), key(1), "told the room before any press");
    // Up from Ready reaches the row; Right steps it harder, to the end.
    for _ in 0..4 {
        if h.ui.focused() == Some(row) {
            break;
        }
        h.pad(MenuAction::Up, true);
        h.pad(MenuAction::Up, false);
        h.run(0.1);
    }
    assert_eq!(h.ui.focused(), Some(row));
    h.pad(MenuAction::Right, true);
    h.pad(MenuAction::Right, false);
    h.run(0.2);
    assert_eq!(start(&room), None, "the stage's own Hard");
    assert!(said(&h, &format!("{row}.Value")).starts_with("HARD"));
    h.pad(MenuAction::Right, true);
    h.pad(MenuAction::Right, false);
    h.pad(MenuAction::Right, true);
    h.pad(MenuAction::Right, false);
    h.run(0.2);
    assert_eq!(start(&room), key(3), "Challenge, and no further");
    // A tap on its arrows; Enter on the row.
    press(&mut h, &format!("{row}.Down"));
    press(&mut h, &format!("{row}.Down"));
    assert_eq!(start(&room), key(1));
    assert_eq!(h.ui.focused(), Some(row), "a tap focuses the row");
    h.pad(MenuAction::Start, true);
    h.pad(MenuAction::Start, false);
    h.run(0.2);
    assert_eq!(start(&room), None, "Enter: the next harder");
    assert!(!room.borrow().ready(), "never Ready from the row");
    // The players' rows: the player's chart, each CPU's by its level.
    let rows = super::room::player_rows(&room.borrow());
    let me = rows.iter().find(|p| p.me).unwrap();
    assert_eq!(me.chart, Some((9, Hard)));
    assert!(rows.iter().filter(|p| p.cpu).all(|p| p.chart.is_some()), "{rows:?}");
    // Ready: locked, its arrows gone.
    press(&mut h, "Start");
    assert!(room.borrow().ready());
    assert!(!there(&h, &format!("{row}.Down")));
    press(&mut h, &format!("{row}.Label"));
    h.pad(MenuAction::Left, true);
    h.pad(MenuAction::Left, false);
    h.run(0.2);
    assert_eq!(start(&room), None, "locked while ready");
}

/// Round OC: under Charts: Adaptive the chart chosen on a song's side in
/// the room's song select is this player's own for that song, remembered
/// for the session (the song shown again shows it), and their start when
/// the song is picked.
#[test]
fn a_songs_chart_chosen_in_the_room_is_remembered_as_ones_own() {
    use crate::nav::MenuAction;
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let orders = Orders::default();
    let env = env();
    let mut h = harness();
    let mut data = many_charts(4);
    let second = SongEntry {
        id: "second".into(),
        title: "Second Song".into(),
        charts: vec![chart("dance-single", 0, 5)],
        ..SongEntry::default()
    };
    data.songs.push(second);
    let song = data.songs[0].clone();
    h.push(sample::room_select(&env, room.clone(), data).with_room(room.clone(), shell(&room, &orders)));
    h.run(0.5);
    let first = chart_shown(&env);
    h.pad(MenuAction::Previous, true);
    h.pad(MenuAction::Previous, false);
    h.run(0.3);
    let chosen = chart_shown(&env);
    assert_ne!(chosen, first);
    let key = room.borrow().remembered_start(&song).cloned();
    assert!(key.is_some(), "remembered for the song");
    // Away and back: the same chart.
    h.key("ArrowDown", "ArrowDown");
    h.run(0.8);
    assert_ne!(chart_shown(&env), chosen);
    h.key("ArrowUp", "ArrowUp");
    h.run(0.8);
    assert_eq!(chart_shown(&env), chosen, "the song shown again shows its own");
}

/// The last copy asked of the shell: its text and its request's number.
fn copy_asked(h: &Harness) -> (String, Option<u32>) {
    h.requests
        .iter()
        .rev()
        .find_map(|q| match q {
            crate::UiRequest::CopyText(t, n) => Some((t.clone(), *n)),
            _ => None,
        })
        .expect("a copy asked")
}

/// A desktop sign-in whose attempt waits for the browser: its server.
fn code_waits() -> crate::state::online::tests::Rig {
    use crate::state::online::api::{ApiResponse, Method};
    use crate::state::online::tests::{err, ok, rig};
    let r = rig(
        crate::state::online::Platform::Desktop,
        Box::new(|req| {
            match (req.method, req.path.as_str()) {
            (Method::Get, "/me") => err(401, "signed_out"),
            (Method::Get, p) if p.starts_with("/invites/") => ok(
                r#"{"room_id":"Room000001","room_name":"After Hours","host_display_name":"Alice","phase":"lobby","admission":"open","members":2}"#,
            ),
            (Method::Post, "/auth/attempts") => Some(ApiResponse {
                status: 201,
                body: r#"{"attempt_id":"a1","poll_secret":"s1","open_url":"http://api/auth/attempts/a1/open","user_code":"K7MX3Q","expires_at_ms":9}"#.into(),
                session: None,
            }),
            (Method::Get, "/auth/attempts/a1") => {
                ok(r#"{"status":"pending","return":"/mp","expires_at_ms":9}"#)
            }
            _ => None,
        }
        }),
    );
    r.online.borrow_mut().check();
    r.online.borrow_mut().poll(0);
    r
}

/// The sign-in code's plate, in the dialog and on an invite's page, says
/// what the clipboard did: nothing until the shell answers; a refusal in
/// a sentence of its own, the code still shown, until another press; an
/// answer to an earlier press passed over; a press that gives the
/// clipboard no gesture (a controller's, where gestures are required)
/// refused at once; and another attempt's code says nothing of the last
/// one's copy.
#[test]
fn a_sign_in_codes_plate_says_what_the_clipboard_did() {
    use crate::nav::MenuAction;
    use crate::request::copy_answer;
    use crate::screens::online::{OnlinePage, OnlineScreen};
    use crate::screens::online_home::SignInDialog;
    use crate::state::online::Dest;
    use crate::state::online::tests::INVITE;
    let refusal = String::from(ddi_l10n::msg::common::copy_refused());
    for (page, size) in [
        (false, [1280.0, 720.0]),
        (false, [640.0, 400.0]),
        (true, [1280.0, 720.0]),
        (true, [640.0, 400.0]),
    ] {
        let what = format!("page {page}, {size:?}");
        let r = code_waits();
        // Where gestures are required, as the web requires them.
        let mut h = Harness::new(DESIGN, size, 1.0, TextMode::Own);
        if page {
            h.push(OnlineScreen::new(
                env(),
                r.online.clone(),
                OnlinePage::Invite(INVITE.into()),
                Rc::new(|_, _| {}),
            ));
            h.run(0.5);
            r.online.borrow_mut().join_invite();
        } else {
            r.online.borrow_mut().sign_in(Dest::Home);
            r.online.borrow_mut().poll(0);
            h.push(SignInDialog::new(
                env(),
                r.online.clone(),
                Dest::Home,
                Rc::new(std::cell::Cell::new(true)),
            ));
        }
        r.online.borrow_mut().poll(0);
        h.run(0.5);
        // `(Copied, refused)`, the code there whatever is said.
        let says = |h: &Harness| {
            assert_eq!(said(h, "Code.Text"), "K7M-X3Q", "{what}");
            let copied = said(h, "Code.Hint") == "Copied";
            (copied, h.texts().contains(&refusal))
        };
        let press = |h: &mut Harness| {
            h.tap(PointerKind::Touch, "Code.Text");
            h.run(0.2);
            let (text, number) = copy_asked(h);
            assert_eq!(text, "K7M-X3Q");
            assert!(number.is_some(), "{what}: an answer waited for");
            number
        };
        let hear = |h: &mut Harness, copied, number| {
            h.ui.broadcast(copy_answer(copied, number));
            h.run(0.2);
        };
        assert_eq!(says(&h), (false, false), "{what}");
        // Two presses before an answer: the first's is passed over.
        let first = press(&mut h);
        let second = press(&mut h);
        assert_eq!(says(&h), (false, false), "{what}: not answered yet");
        hear(&mut h, true, first);
        assert_eq!(says(&h), (false, false), "{what}: the first press's");
        hear(&mut h, false, second);
        assert_eq!(says(&h), (false, true), "{what}");
        if !page {
            // Inside the dialog, under the plate and over its buttons.
            let line = (0..9)
                .map(|i| format!("Body{i}"))
                .find(|n| h.ui.actor(n).is_some() && said(&h, n) == refusal)
                .expect("the sentence");
            let b = h.ui.bounds(&line).unwrap();
            let panel = h.ui.bounds("Panel").unwrap();
            assert!(
                b[0] >= panel[0] && b[2] <= panel[2],
                "{what}: {b:?} in {panel:?}"
            );
            assert!(b[1] >= h.ui.bounds("Code").unwrap()[3], "{what}: {b:?}");
            assert!(b[3] <= h.ui.bounds("Browser").unwrap()[1], "{what}: {b:?}");
            assert!(
                panel[1] >= 0.0 && panel[3] <= h.ui.viewport().screen.height,
                "{what}: {panel:?}"
            );
        }
        // It stays to be read; another press takes it away, then copies.
        h.run(5.0);
        assert_eq!(says(&h), (false, true), "{what}");
        let third = press(&mut h);
        assert_eq!(says(&h), (false, false), "{what}");
        hear(&mut h, true, third);
        assert_eq!(says(&h), (true, false), "{what}");
        h.run(2.2);
        assert_eq!(says(&h), (false, false), "{what}: its moment over");
        // A controller's press: the shell is asked for nothing.
        let asked = h.requested(|q| matches!(q, crate::UiRequest::CopyText(..)));
        h.pad(MenuAction::Start, true);
        h.pad(MenuAction::Start, false);
        h.run(0.2);
        assert_eq!(
            h.requested(|q| matches!(q, crate::UiRequest::CopyText(..))),
            asked,
            "{what}"
        );
        assert_eq!(says(&h), (false, true), "{what}: refused at once");
        // Canceled and tried again: the new attempt's plate says nothing
        // of it.
        r.online.borrow_mut().cancel_sign_in();
        h.run(0.3);
        assert!(h.ui.actor("Code.Text").is_none(), "{what}");
        if page {
            r.online.borrow_mut().join_invite();
        } else {
            r.online.borrow_mut().sign_in(Dest::Home);
        }
        r.online.borrow_mut().poll(0);
        h.run(0.5);
        assert_eq!(says(&h), (false, false), "{what}: another attempt");
    }
}

/// Alice's room, hosted, its three links read and its song select shown
/// ([`a_rooms_link_is_said_to_be_copied_once_it_is`] and its like).
struct Links {
    clock: ddi_room::ManualClock,
    alice: SharedRoom,
    e: Env,
    h: Harness,
}

impl Links {
    fn new() -> Links {
        use crate::state::online::api::Method;
        use crate::state::online::tests::{INVITE, ok, room, signed_in};
        let mut settings = crate::state::settings::Settings::load();
        settings.multiplayer_watch_link = true;
        settings.save();
        let clock = ddi_room::ManualClock::new(1_000);
        let server = ddi_room::fake::FakeServer::hosted(
            "Room000001",
            ddi_room::Identity::new("dev:alice"),
            "alice",
            ddi_room::RoomPolicy::default().with_live().with_audience(),
            clock.clone(),
        )
        .shared();
        // Alice's server, with the room's three links.
        let mut rest = room::handler_of(&server, "alice");
        let online = signed_in(Box::new(move |req| match (req.method, req.path.as_str()) {
            (Method::Get, "/rooms/Room000001/invite") => ok(&format!(
                r#"{{"invite":"{INVITE}","watch_invite":"{INVITE}w","audience_invite":"{INVITE}a","expires_at_ms":9,"admission":"open"}}"#
            )),
            _ => rest(req),
        }));
        let alice = Rc::new(RefCell::new(room::client(&server, online, "alice", 1_000)));
        let e = env();
        let mut h = harness();
        room::tick(&clock, &mut [&mut alice.borrow_mut()], 400);
        alice.borrow_mut().set_rules_seen(true);
        alice.borrow_mut().fetch_invite();
        room::tick(&clock, &mut [&mut alice.borrow_mut()], 400);
        h.push(
            sample::room_select(&e, alice.clone(), library("dance-single"))
                .with_room(alice.clone(), shell(&alice, &Orders::default())),
        );
        h.run(0.5);
        Links { clock, alice, e, h }
    }

    /// The room run for `ms`, then a frame.
    fn step(&mut self, ms: u64) {
        use crate::state::online::tests::room::tick;
        tick(&self.clock, &mut [&mut self.alice.borrow_mut()], ms);
        self.h.run(0.1);
    }

    fn status(&self) -> String {
        super::room::status_line(&self.alice.borrow()).into()
    }

    /// More's `item` pressed.
    fn more(&mut self, item: &str) {
        self.h.tap(PointerKind::Mouse, "More");
        self.h.run(0.3);
        self.h.tap(PointerKind::Mouse, &format!("Item.{item}"));
        self.h.run(0.3);
    }

    /// More's `item`, a link's copy: its request's number.
    fn copy(&mut self, item: &str) -> Option<u32> {
        self.more(item);
        let (text, number) = copy_asked(&self.h);
        assert!(text.contains(crate::state::online::tests::INVITE), "{text}");
        assert!(number.is_some(), "{item}: an answer waited for");
        number
    }

    /// The shell's answer to a copy.
    fn hear(&mut self, copied: bool, number: Option<u32>) {
        self.h
            .ui
            .broadcast(crate::request::copy_answer(copied, number));
        self.h.run(0.2);
    }
}

/// More's Copy of a room's link (the invite, the watch-only and the
/// audience one) says what the clipboard did in the status line: nothing
/// until the shell answers, then the link copied or not; an answer to an
/// earlier press is passed over; a controller's press where gestures are
/// required is refused at once; and an answer that comes once a stage's
/// prompt is over the room says nothing there.
#[test]
fn a_rooms_link_is_said_to_be_copied_once_it_is() {
    use crate::nav::MenuAction;
    use crate::state::online::link::LinkNotice;
    let mut t = Links::new();
    let quiet = t.status();
    const REFUSED: &str = "Couldn't copy the link.";
    for (item, copied) in [
        (
            "copy",
            "Invite link copied. The room stays open while someone is in it.",
        ),
        ("copywatch", "Watch-only link copied."),
        (
            "copyaudience",
            "Audience link copied: anyone with it can watch.",
        ),
    ] {
        // Two presses before an answer: the first's is passed over.
        let first = t.copy(item);
        let second = t.copy(item);
        assert_eq!(t.status(), quiet, "{item}: not answered yet");
        t.hear(true, first);
        assert_eq!(t.status(), quiet, "{item}: the first press's");
        t.hear(false, second);
        assert_eq!(t.status(), REFUSED, "{item}");
        assert!(
            t.h.texts().iter().any(|t| t.contains(REFUSED)),
            "{:?}",
            t.h.texts()
        );
        let third = t.copy(item);
        t.hear(true, third);
        assert_eq!(t.status(), copied);
        assert!(
            t.h.texts().iter().any(|t| t.contains(copied)),
            "{:?}",
            t.h.texts()
        );
        t.alice.borrow_mut().set_link_notice(None);
        t.hear(true, third);
        assert_eq!(t.status(), quiet, "{item}: said once");
    }
    // A controller's press: the shell is asked for nothing.
    let asked =
        t.h.requested(|q| matches!(q, crate::UiRequest::CopyText(..)));
    t.h.tap(PointerKind::Mouse, "More");
    t.h.run(0.3);
    for _ in 0..12 {
        if t.h.ui.focused() == Some("Item.copy") {
            break;
        }
        t.h.pad(MenuAction::Down, true);
        t.h.pad(MenuAction::Down, false);
        t.h.run(0.1);
    }
    assert_eq!(t.h.ui.focused(), Some("Item.copy"));
    t.h.pad(MenuAction::Start, true);
    t.h.pad(MenuAction::Start, false);
    t.h.run(0.3);
    assert_eq!(
        t.h.requested(|q| matches!(q, crate::UiRequest::CopyText(..))),
        asked
    );
    assert_eq!(
        t.alice.borrow().link_notice(),
        Some(LinkNotice::LinkNotCopied)
    );
    t.alice.borrow_mut().set_link_notice(None);
    // Answered once another screen is over the room's.
    let late = t.copy("copy");
    t.h.push(PromptScreen::new(
        t.e.clone(),
        Rc::new(RefCell::new(PromptState::default())),
        Rc::new(|_, _| {}),
    ));
    t.h.run(0.5);
    t.hear(true, late);
    assert_eq!(t.alice.borrow().link_notice(), None);
}

/// The word on a copied link that comes late says nothing over what the
/// room said since the press (its audience closed), be it read already,
/// nor once another of More's actions was taken. A notice that only ends
/// meanwhile is no news: the link's copy is said.
#[test]
fn a_links_late_answer_says_nothing_over_newer_news() {
    use crate::state::online::link::{LinkNotice, NOTICE_MS};
    for copied in [true, false] {
        let mut t = Links::new();
        let quiet = t.status();
        let asked = t.copy("copy");
        t.alice.borrow_mut().set_audience_open(false);
        let news = t.status();
        assert_ne!(news, quiet);
        t.hear(copied, asked);
        assert_eq!(t.status(), news, "copied {copied}");
        // Read, and gone at its time, before the answer.
        let asked = t.copy("copy");
        t.alice.borrow_mut().set_audience_open(true);
        t.step(100);
        t.step(NOTICE_MS);
        assert_eq!(t.status(), quiet);
        t.hear(copied, asked);
        assert_eq!(t.status(), quiet, "copied {copied}");
        // Another action of More's, its dialog closed again.
        let asked = t.copy("copy");
        t.more("players");
        t.h.key("Escape", "Escape");
        t.h.run(0.5);
        t.hear(copied, asked);
        assert_eq!(t.status(), quiet, "copied {copied}");
        // A notice from before the press ends.
        t.alice
            .borrow_mut()
            .set_link_notice(Some(LinkNotice::InviteReplaced));
        t.step(100);
        let asked = t.copy("copy");
        t.step(NOTICE_MS);
        assert_eq!(t.status(), quiet);
        t.hear(copied, asked);
        let said = if copied {
            LinkNotice::InviteCopied
        } else {
            LinkNotice::LinkNotCopied
        };
        assert_eq!(t.alice.borrow().link_notice(), Some(said));
    }
}
