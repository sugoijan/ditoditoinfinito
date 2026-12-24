//! A multiplayer stage's results in the headless harness (feedback round
//! B, `results_stage.rs`): the Standings and Graphs tabs, their keys, the
//! table for two, four and nine starters, a tie, someone out, someone who
//! left, a result not come yet, the match's result after its last stage,
//! and a phone's fewer columns.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::{Actor, Kind};
use ddi_room::{Finish, Finisher, OpponentSpec, ParticipantId, RunDetail};

use super::data::{ChartEntry, Difficulty, ResultsKind, SongEntry};
use super::results::{ResultsActions, ResultsScreen, Tab};
use super::test_kit::{env, harness, inside, said, there};
use super::{DESIGN, Env, sample};
use crate::hit;
use crate::nav::MenuAction;
use crate::state::room::{RoomClient, SharedRoom, StageOrder};
use crate::testing::Harness;
use crate::{PointerKind, TextMode};

fn song() -> SongEntry {
    SongEntry {
        id: "single".into(),
        title: "Single Song".into(),
        artist: "Artist".into(),
        bpm_text: "150".into(),
        length: 120.0,
        charts: vec![ChartEntry {
            style: "dance-single".into(),
            difficulty: Difficulty::Hard,
            meter: 9,
            notes: 300,
            digest: Some(ddi_chart::ChartDigest(0xabc0)),
            ..ChartEntry::default()
        }],
        ..SongEntry::default()
    }
}

/// A practice room of `stages` stages against `cpus` CPUs, its Attacks
/// rule turned off (the standings as survival has them).
fn practice(stages: u16, cpus: usize) -> SharedRoom {
    practice_with(stages, cpus, false)
}

/// A practice room of `stages` stages against `cpus` CPUs, with or
/// without attacks.
pub(super) fn practice_with(stages: u16, cpus: usize, attacks: bool) -> SharedRoom {
    let room = RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let mut rules = room.borrow().rules().clone();
    rules.set_attacks(attacks);
    rules.stages = stages;
    rules.seats = rules.seats.max(cpus as u16 + 1);
    let first = rules.cpu.roster[0].clone();
    rules.cpu.roster.truncate(cpus);
    while rules.cpu.roster.len() < cpus {
        let n = rules.cpu.roster.len() as u64;
        rules.cpu.roster.push(OpponentSpec {
            name: Some(format!("Cpu {n}")),
            seed: 100 + n,
            level: (n % 10) as u8,
            ..first.clone()
        });
    }
    room.borrow_mut().save_rules(rules).unwrap();
    room
}

/// How a competitor of a test's stage went.
#[derive(Clone)]
pub(super) struct Went {
    pub finish: Finish,
    pub detail: RunDetail,
}

fn went(percent: i32, grade: &str, life: f64, combo: u32, tiers: [u32; 7]) -> Went {
    Went {
        finish: Finish::Survived,
        detail: RunDetail {
            percent: Some(percent),
            grade: grade.into(),
            life_ppm: (life * 1e6) as u32,
            max_combo: combo,
            tiers: tiers.to_vec(),
            ..RunDetail::default()
        },
    }
}

fn out(mut w: Went, at_ms: u64) -> Went {
    w.finish = Finish::Eliminated;
    w.detail.life_ppm = 0;
    w.detail.out_at_ms = Some(at_ms);
    w
}

/// The room's next stage picked, started and reported as a stage runner
/// does: `groups` are the ranking's groups, best first, each the indexes
/// of its starters (0 the local player, then the CPUs as seated), with
/// how each went.
pub(super) fn play(
    room: &SharedRoom,
    groups: &[&[usize]],
    how: &dyn Fn(usize) -> Went,
) -> StageOrder {
    let mut r = room.borrow_mut();
    let s = song();
    r.pick(&s, &s.charts[0]).unwrap();
    for job in r.take_load_jobs() {
        r.finish_load(&job, Ok(()));
    }
    r.set_ready(true).unwrap();
    let now = r.now_ms() + 3_000;
    r.tick(now);
    let order = r.take_stage_order().expect("the stage's order");
    let id = |i: usize| match i {
        0 => order.me,
        i => order.cpus[i - 1].participant,
    };
    let ranking: Vec<Vec<Finisher>> = groups
        .iter()
        .map(|g| {
            g.iter()
                .map(|&i| Finisher {
                    participant: id(i),
                    finish: how(i).finish,
                })
                .collect()
        })
        .collect();
    let details: Vec<(ParticipantId, RunDetail)> = (0..=order.cpus.len())
        .map(|i| (id(i), how(i).detail))
        .collect();
    r.report_played(order.stage, ddi_room::Run::Forfeit, ranking, false, details)
        .unwrap();
    order
}

/// A stage's results over `room`.
fn results(env: &Env, room: &SharedRoom, order: &StageOrder) -> ResultsScreen {
    let mut data = sample::results();
    data.kind = ResultsKind::Stage;
    ResultsScreen::new(env.clone(), data, ResultsActions::default())
        .with_room(room.clone(), order.stage)
}

/// A middle stage of a three-stage practice against three CPUs, with or
/// without attacks: before it the player third, in it first.
fn middle_stage(attacks: bool) -> (SharedRoom, StageOrder) {
    let room = practice_with(3, 3, attacks);
    play(&room, &[&[1], &[2], &[0], &[3]], &descending);
    let order = play(&room, &[&[0], &[3], &[2], &[1]], &descending);
    (room, order)
}

/// `data`'s grade a B, revealed on a ladder of four.
fn reveal_b(data: &mut super::data::ResultsData) {
    data.grade = "B".into();
    data.reveal = Some(super::data::GradeReveal {
        ladder: ["D", "C", "B", "A"].map(String::from).to_vec(),
        earned: 2,
        shares: vec![0.0, 0.5, 0.8, 1.0],
        score: None,
        stats: Vec::new(),
    });
}

/// A stage's results over `room` with `actions`, its grade revealed
/// where `revealed` ([`reveal_b`]).
fn stage_screen(
    env: &Env,
    room: &SharedRoom,
    order: &StageOrder,
    revealed: bool,
    actions: ResultsActions,
) -> ResultsScreen {
    let mut data = sample::results();
    data.kind = ResultsKind::Stage;
    if revealed {
        reveal_b(&mut data);
    }
    ResultsScreen::new(env.clone(), data, actions).with_room(room.clone(), order.stage)
}

/// Actions that log, as words in `log`, the grade landing and each of the
/// announcer's standing cues.
fn logged(log: &Rc<RefCell<Vec<String>>>) -> ResultsActions {
    use super::results::StandingCue;
    let (landed, told) = (log.clone(), log.clone());
    ResultsActions {
        landed: Some(Rc::new(move |_: &Env, _: &mut crate::Cx| {
            landed.borrow_mut().push("landed".into())
        }) as super::results::ActionFn),
        standing: Some(Rc::new(move |cue: StandingCue, _| {
            told.borrow_mut().push(format!("{cue:?}"))
        })),
        ..ResultsActions::default()
    }
}


/// Round RT: Settings → Battle, "Stage results" Combined (the one table
/// the tests before the round were written for) or Split (the default).
fn combined(on: bool) {
    use crate::state::settings::{Settings, StageResults};
    let mut s = Settings::load();
    s.stage_results = if on {
        StageResults::Combined
    } else {
        StageResults::Split
    };
    s.save();
}

/// Long enough for a stage's standings to be at rest after their reorder
/// (`results_reorder.rs`: about 2.2 s where no grade is revealed, as
/// here, the sample results revealing none).
const AT_REST: f32 = 3.0;

fn view(env: &Env) -> super::results::StageView {
    env.state
        .borrow()
        .stage
        .clone()
        .expect("the standings said what they show")
}

/// By place: 0 best. Everyone still in, a little worse each.
pub(super) fn descending(i: usize) -> Went {
    let i = i as u32;
    went(
        9_900 - 300 * i as i32,
        ["AAA", "AA", "A", "B", "C"][(i as usize).min(4)],
        (1.0 - 0.1 * f64::from(i)).max(0.05),
        280u32.saturating_sub(20 * i),
        [
            200u32.saturating_sub(10 * i),
            60,
            10 + 5 * i,
            5,
            2,
            1,
            2 + i,
        ],
    )
}

/// Nine starters after a middle stage: the two tabs (Standings first),
/// every starter on a line in the stage's order with the award, the
/// match's total and place, the score as the ruleset counts it, grade,
/// life, combo and the judgments' bar; the pointed line's counts under
/// the table; Left and Right, the shoulders and taps change the tab,
/// remembered for the next stage's results; the room's song select does
/// not pop the standings up again.
#[test]
fn a_stages_results_have_the_standings_and_the_graphs() {
    combined(true);
    let env = env();
    let room = practice(3, 8);
    // The local player third.
    let order = play(
        &room,
        &[&[1], &[2], &[0], &[3], &[4], &[5], &[6], &[7], &[8]],
        &descending,
    );
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(
        (v.tab, v.number, v.of, v.confirmed),
        (Tab::Standings, 1, 3, true)
    );
    assert_eq!(
        v.columns,
        [
            "award",
            "total",
            "place",
            "score",
            "grade",
            "life",
            "combo",
            "judgments"
        ]
    );
    assert_eq!(v.rows.len(), 9);
    assert!(v.winners.is_empty() && v.result.is_empty(), "not the last");
    // The tabs, inside the panels' place; the standings where the graphs
    // were.
    assert!(there(&h, "Tab.Standings") && there(&h, "Tab.Graphs"));
    assert!(there(&h, "Panel.Standings") && !there(&h, "Panel.Timing"));
    let panel = h.ui.bounds("Panel.Standings").unwrap();
    let bottom = h.ui.bounds("Bottom").unwrap();
    assert!(
        panel[0] >= 464.0 && panel[2] <= 1248.5 && panel[3] <= bottom[1],
        "{panel:?}"
    );
    // Nine lines without scrolling, in the stage's order.
    for k in 0..9 {
        assert!(there(&h, &format!("Stand{k}")), "line {k}");
        assert_eq!(said(&h, &format!("Stand{k}"), "Place"), (k + 1).to_string());
    }
    assert!(!there(&h, "Stand.More"));
    let first = order.cpus[0].name.clone().unwrap();
    assert_eq!(said(&h, "Stand0", "Name"), first);
    assert!(inside(&h, "Stand0", "Stars").is_some(), "a CPU's stars");
    assert_eq!(
        crate::stars::shown(inside(&h, "Stand0", "Stars").unwrap()),
        crate::stars::fills(order.cpus[0].level + 1)
    );
    // The local player's line: marked, third, its award and total, the
    // percent (the match's ruleset counts no score), the rest.
    assert_eq!(said(&h, "Stand2", "Name"), "You");
    assert!(inside(&h, "Stand2", "Me").is_some() && inside(&h, "Stand0", "Me").is_none());
    assert!(inside(&h, "Stand2", "Stars").is_none());
    assert_eq!(said(&h, "Stand2", "Award"), "+7");
    assert_eq!(said(&h, "Stand2", "Total"), "7");
    assert_eq!(said(&h, "Stand2", "Rank"), "3");
    assert!(inside(&h, "Stand2", "Move").is_none(), "no move on the first stage");
    assert!(v.rows.iter().all(|r| r.icon.is_none()));
    assert_eq!(said(&h, "Stand2", "Score"), "99.00%");
    assert_eq!(said(&h, "Stand2", "Grade"), "AAA");
    assert_eq!(said(&h, "Stand2", "Life"), "100%");
    assert_eq!(said(&h, "Stand2", "Combo"), "280");
    assert!(inside(&h, "Stand2", "Strip").is_some());
    assert_eq!(v.rows[2].tiers, vec![200, 60, 10, 5, 2, 1, 2]);
    // Short lines: the counts of one line under the table, the local
    // player's until the pointer is over another.
    assert!(inside(&h, "Stand2", "Counts").is_none());
    assert!(there(&h, "Stand.Detail"));
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "200"), "{texts:?}");
    let at = h.centre("Stand5");
    h.hover(at);
    h.run(0.2);
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "150"), "the sixth's: {texts:?}");
    // The footer says how to change the tab.
    assert!(texts.iter().any(|t| t.ends_with("Change tab")), "{texts:?}");
    // Seen: the room's song select has nothing to pop up.
    assert_eq!(room.borrow().unseen_results(), None);
    // Right, Left; the shoulders; a tap.
    h.key("ArrowRight", "ArrowRight");
    h.run(0.2);
    assert_eq!(view(&env).tab, Tab::Graphs);
    assert!(there(&h, "Panel.Timing") && !there(&h, "Panel.Standings"));
    assert!(there(&h, "Panel.Life") && there(&h, "Panel.Offsets"));
    // The offsets' points in their By beat rows' colors.
    assert!(super::tests::beat_colors_agree(&h) >= 5);
    h.key("ArrowLeft", "ArrowLeft");
    h.run(0.2);
    assert_eq!(view(&env).tab, Tab::Standings);
    for (action, tab) in [
        (MenuAction::Next, Tab::Graphs),
        (MenuAction::Previous, Tab::Standings),
    ] {
        h.pad(action, true);
        h.pad(action, false);
        h.run(0.2);
        assert_eq!(view(&env).tab, tab, "{action:?}");
    }
    h.tap(PointerKind::Mouse, "Tab.Graphs");
    h.run(0.2);
    assert_eq!(view(&env).tab, Tab::Graphs);
    // Remembered for the session: the next stage's results open on the
    // graphs; the last stage's on the standings, whatever was chosen.
    let order = play(
        &room,
        &[&[0], &[1], &[2], &[3], &[4], &[5], &[6], &[7], &[8]],
        &descending,
    );
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    assert_eq!(view(&env).tab, Tab::Graphs);
    // The second stage moved the places: the local player first in it,
    // up to second in the match; the standings' reorder played while the
    // Graphs showed (review 7: whichever tab shows), the lines at rest in
    // the match's order when they show.
    assert_eq!(view(&env).reorder, "after");
    h.tap(PointerKind::Mouse, "Tab.Standings");
    h.run(AT_REST);
    assert_eq!(view(&env).reorder, "after");
    assert_eq!(said(&h, "Stand1", "Name"), "You");
    assert_eq!(said(&h, "Stand1", "Place"), "1");
    assert_eq!(said(&h, "Stand1", "Award"), "+12");
    assert_eq!(said(&h, "Stand1", "Total"), "19");
    assert_eq!(said(&h, "Stand1", "Rank"), "2");
    assert!(inside(&h, "Stand1", "Move").is_some(), "its move's icon");
    assert_eq!(said(&h, "Stand1", "Moved"), "1");
    let v = view(&env);
    assert_eq!(
        v.rows.iter().map(|r| r.icon.as_deref()).collect::<Vec<_>>()[..3],
        [Some("same"), Some("up"), Some("down")]
    );
    assert_eq!(v.rows[1].moved.as_deref(), Some("up"));
    assert_eq!(v.rows[2].moved.as_deref(), Some("down"));
    h.tap(PointerKind::Mouse, "Tab.Graphs");
    h.run(0.2);
    let order = play(
        &room,
        &[&[0], &[1], &[2], &[3], &[4], &[5], &[6], &[7], &[8]],
        &descending,
    );
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    assert_eq!(view(&env).tab, Tab::Standings, "the last stage's");
    // The match's result on top: the winner, everyone's place and total.
    let v = view(&env);
    assert_eq!(v.winners, ["You"]);
    assert_eq!(v.result.len(), 9);
    assert_eq!(v.result[0], ("You".to_string(), 1, "31".to_string()));
    assert_eq!(said(&h, "Panel.Standings", "Final.Winners"), "Winner: You");
    assert_eq!(said(&h, "Panel.Standings", "Final0.Name"), "You");
    assert_eq!(said(&h, "Panel.Standings", "Final0.Total"), "31");
    assert!(there(&h, "Final8.Name"));
    // Still inside its panel, every line of the stage under it.
    let panel = h.ui.bounds("Panel.Standings").unwrap();
    for k in 0..9 {
        let line = h.ui.bounds(&format!("Stand{k}")).unwrap();
        assert!(line[3] <= panel[3] + 0.5, "line {k}: {line:?} in {panel:?}");
    }
    assert_eq!(room.borrow().unseen_results(), None);
    crate::screens::results::forget_tab();
}

/// Two and four starters: taller lines with the counts on a second line;
/// a tie shares its place and points; one whose life ran out says when;
/// one who left says so and earns nothing.
#[test]
fn the_table_says_ties_those_out_and_those_who_left() {
    combined(true);
    crate::screens::results::forget_tab();
    let env = env();
    let room = practice(2, 3);
    let how = |i: usize| match i {
        0 => went(9_512, "AA", 0.64, 120, [100, 40, 9, 0, 0, 0, 1]),
        1 => went(9_512, "AA", 0.64, 118, [99, 41, 9, 0, 0, 0, 1]),
        2 => out(went(4_100, "F", 0.0, 30, [20, 20, 20, 5, 5, 0, 30]), 62_400),
        _ => Went {
            finish: Finish::Forfeit,
            ..went(1_000, "F", 0.3, 8, [5, 2, 0, 0, 0, 0, 0])
        },
    };
    let order = play(&room, &[&[0, 1], &[2], &[3]], &how);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(v.rows.len(), 4);
    // The tie: both first, the two places' points shared.
    assert_eq!((v.rows[0].place, v.rows[1].place), (Some(1), Some(1)));
    assert_eq!(v.rows[0].award, v.rows[1].award);
    assert_eq!(said(&h, "Stand0", "Place"), "1");
    assert_eq!(said(&h, "Stand1", "Place"), "1");
    assert_eq!(said(&h, "Stand2", "Place"), "3");
    assert_eq!(said(&h, "Stand0", "Score"), "95.12%");
    // Out, and when; left, and nothing for it.
    assert_eq!(said(&h, "Stand2", "Life"), "Out 1:02");
    assert_eq!(said(&h, "Stand3", "Life"), "Left");
    assert_eq!(said(&h, "Stand3", "Award"), "+0");
    assert_eq!(said(&h, "Stand0", "Life"), "64%");
    // Room for the counts under each line; none under the table.
    assert!(inside(&h, "Stand0", "Counts").is_some());
    assert!(!there(&h, "Stand.Detail"));
    let texts = h.texts();
    for count in ["100", "40", "9", "99", "41", "30"] {
        assert!(texts.iter().any(|t| t == count), "{count}: {texts:?}");
    }
    // Two starters: the same, taller.
    let room = practice(1, 1);
    let order = play(&room, &[&[1], &[0]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(v.rows.len(), 2);
    assert_eq!(said(&h, "Stand1", "Name"), "You");
    assert!(inside(&h, "Stand1", "Counts").is_some());
    // One stage: its results are the match's.
    assert_eq!(v.winners.len(), 1);
    assert_eq!(v.winners[0], order.cpus[0].name.clone().unwrap());
    // A match tied at the top: both named.
    let room = practice(1, 2);
    let order = play(&room, &[&[0, 2], &[1]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(v.winners.len(), 2);
    let line = said(&h, "Panel.Standings", "Final.Winners");
    assert!(line.starts_with("Winners: You, "), "{line}");
}

/// Round AC: a forfeit never shows the letter of the notes judged before
/// it (a report saying SSS reads QUIT), one out of the stage reads F, and
/// a percent is never shown below 0 % (a failed player's −207.19 %).
#[test]
fn a_forfeit_reads_quit_one_out_f_and_no_percent_is_below_zero() {
    crate::screens::results::forget_tab();
    let env = env();
    let room = practice(2, 3);
    let how = |i: usize| match i {
        0 => went(9_512, "AA", 0.64, 120, [100, 40, 9, 0, 0, 0, 1]),
        1 => went(-20_719, "D", 0.2, 3, [1, 0, 0, 0, 0, 0, 90]),
        2 => out(went(-500, "SSS", 0.0, 30, [20, 0, 0, 0, 0, 0, 0]), 9_400),
        _ => Went {
            finish: Finish::Forfeit,
            ..went(9_990, "SSS", 0.9, 8, [10, 0, 0, 0, 0, 0, 0])
        },
    };
    let order = play(&room, &[&[0], &[1], &[2], &[3]], &how);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    let grades: Vec<_> = v.rows.iter().map(|r| r.grade.clone()).collect();
    assert_eq!(grades, ["AA", "D", "F", "QUIT"]);
    let percents: Vec<_> = v.rows.iter().map(|r| r.score.clone()).collect();
    assert_eq!(percents, ["95.12%", "0.00%", "0.00%", "99.90%"]);
}

/// A match whose zero life steps down: whoever stepped down to an easier
/// chart is marked with the chart they finished on ("↓ Easy"); those on
/// the stage's chart are not.
#[test]
fn the_table_marks_the_chart_a_stepped_player_finished_on() {
    crate::screens::results::forget_tab();
    let env = env();
    let room = practice(1, 2);
    let how = |i: usize| match i {
        1 => Went {
            detail: RunDetail {
                chart: Some("Easy".into()),
                ..went(9_000, "A", 0.5, 80, [60, 20, 5, 0, 0, 0, 30]).detail
            },
            ..went(0, "", 0.0, 0, [0; 7])
        },
        2 => out(went(4_100, "F", 0.0, 30, [20, 20, 20, 5, 5, 0, 30]), 62_400),
        _ => went(9_512, "AA", 0.64, 120, [100, 40, 9, 0, 0, 0, 1]),
    };
    let order = play(&room, &[&[0], &[1], &[2]], &how);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(v.rows[1].stepped.as_deref(), Some("↓ Easy"));
    assert_eq!(said(&h, "Stand1", "Stepped"), "↓ Easy");
    assert!(v.rows[0].stepped.is_none() && v.rows[2].stepped.is_none());
    assert!(inside(&h, "Stand0", "Stepped").is_none());
}

/// Nine starters who all stepped up (Adaptive charts): each name keeps
/// its room, whole, and the mark ("↑ Challenge") goes whole on the line
/// under it (clear of the counts on a tall line); where the name and a
/// CPU's stars do not fit side by side (a phone's), the stars follow the
/// mark there.
#[test]
fn a_stepped_mark_never_cuts_the_name() {
    crate::screens::results::forget_tab();
    let env = env();
    let room = practice(1, 8);
    let how = |i: usize| Went {
        detail: RunDetail {
            chart: Some("Challenge".into()),
            harder: true,
            ..descending(i).detail
        },
        ..descending(i)
    };
    let groups: Vec<Vec<usize>> = (0..9).map(|i| vec![i]).collect();
    let groups: Vec<&[usize]> = groups.iter().map(Vec::as_slice).collect();
    let order = play(&room, &groups, &how);
    let width = |a: &Actor| match &a.kind {
        Kind::Text(t) => (t.max_width, t.ellipsis),
        _ => (0.0, false),
    };
    for (design, size, whole) in [
        (DESIGN, [1280.0, 720.0], true),
        (super::COMPACT, [844.0, 390.0], true),
    ] {
        let mut h = Harness::new(design, size, 1.0, TextMode::Own);
        h.push(results(&env, &room, &order));
        h.run(AT_REST);
        let v = view(&env);
        assert_eq!(v.rows.len(), 9, "{size:?}");
        let mut seen = 0;
        for k in 0..9 {
            let owner = format!("Stand{k}");
            let Some(name) = inside(&h, &owner, "Name") else {
                continue;
            };
            let text = said(&h, &owner, "Name");
            let (room, cut) = width(name);
            assert!(
                !cut || room + 0.5 >= crate::look::mono_width(&text, 14.0),
                "{size:?}: {text} cut to {room}"
            );
            let mark = inside(&h, &owner, "Stepped").expect("the mark");
            assert_eq!(said(&h, &owner, "Stepped"), "↑ Challenge");
            let (room, _) = width(mark);
            if whole {
                assert!(room + 0.5 >= crate::look::mono_width("↑ Challenge", 11.0), "{size:?}");
                let (n, m) = (
                    h.ui.bounds_of(&owner, "Name").unwrap(),
                    h.ui.bounds_of(&owner, "Stepped").unwrap(),
                );
                // Its middle below the name's, at the name's left.
                assert!(
                    (m[1] + m[3]) / 2.0 > n[3] - 2.0 && (m[0] - n[0]).abs() < 0.5,
                    "{size:?}: under the name {n:?} {m:?}"
                );
            } else {
                assert!(room + 0.5 >= crate::look::mono_width("↑", 11.0), "{size:?}");
            }
            seen += 1;
        }
        assert!(seen >= 4, "{size:?}: {seen} lines shown");
    }
}

/// Past what fits (a development practice's field) the lines scroll with
/// Up and Down, the rest counted.
#[test]
fn a_long_table_scrolls() {
    combined(true);
    crate::screens::results::forget_tab();
    let env = env();
    let room = Rc::new(RefCell::new(RoomClient::development(0, 1, 20)));
    room.borrow_mut().set_rules_seen(true);
    let groups: Vec<Vec<usize>> = (0..21).map(|i| vec![i]).collect();
    let groups: Vec<&[usize]> = groups.iter().map(Vec::as_slice).collect();
    let order = play(&room, &groups, &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    assert_eq!(view(&env).rows.len(), 21);
    assert!(there(&h, "Stand0") && !there(&h, "Stand20"));
    assert!(there(&h, "Stand.More"));
    let panel = h.ui.bounds("Panel.Standings").unwrap();
    let more = h.ui.bounds("Stand.More").unwrap();
    assert!(more[3] <= panel[3], "{more:?} in {panel:?}");
    for _ in 0..21 {
        h.key("ArrowDown", "ArrowDown");
        h.run(0.05);
    }
    // The player's own line (first here) stays in view, at the top.
    assert!(there(&h, "Stand20") && !there(&h, "Stand1"));
    assert!(there(&h, "Stand0"), "the player's line kept");
    assert_eq!(said(&h, "Stand0", "Name"), "You");
}

/// An online stage: the lines fill in as the reports come. Before the
/// room confirms, the starters are as seated, one still playing has a
/// quiet line and the panel says it waits; the confirmed order, places
/// and awards come with the last report, with what each said of their
/// play (one said nothing: what the run itself tells).
#[test]
fn an_online_stages_lines_fill_in_as_the_reports_come() {
    use crate::state::online::tests::room::{client, person, song, tick, upload};
    use ddi_room::fake::FakeServer;
    use ddi_room::{Identity, Intent, ManualClock, RoomPolicy, Run};
    crate::screens::results::forget_tab();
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
    step(400);
    // One stage: picked, shared, prepared, both ready, started.
    let mut rules = alice.borrow().rules().clone();
    rules.stages = 1;
    alice.borrow_mut().save_rules(rules).unwrap();
    step(400);
    let s = song();
    alice.borrow_mut().pick(&s, &s.charts[0]).unwrap();
    step(400);
    upload(&server, &mut alice.borrow_mut(), "abc12345");
    step(400);
    crate::state::online::tests::room::prepare(&mut alice.borrow_mut());
    crate::state::online::tests::room::prepare(&mut bob.borrow_mut());
    alice.borrow_mut().set_ready(true).unwrap();
    bob.borrow_mut().set_ready(true).unwrap();
    step(400);
    step(4_000);
    let order = alice.borrow_mut().take_stage_order().expect("alice's");
    let stage = order.stage;
    assert!(alice.borrow().stage_started(stage));
    // Alice's play is over: her report says how she performed; her
    // results show while Bob still plays.
    let detail = went(9_650, "AA", 0.8, 200, [150, 40, 5, 0, 0, 0, 3]).detail;
    alice
        .borrow_mut()
        .report_run(
            stage,
            Run::Live {
                life: 0.8,
                score: 0,
                steps: 0,
            },
            Some(detail),
        )
        .unwrap();
    let env = env();
    let mut h = harness();
    h.push(results(&env, &alice, &order));
    step(400);
    h.run(1.0);
    let v = view(&env);
    assert!(!v.confirmed);
    assert_eq!(v.rows.len(), 2);
    // Not confirmed: the match as it stood before, nothing moving yet
    // (round SR).
    assert_eq!(v.reorder, "before");
    // The player's own line: their signed-in name and the "You" badge.
    assert_eq!(said(&h, "Stand0", "Name"), "alice");
    assert_eq!(said(&h, "Stand0", "Name.BadgeText"), "You");
    crate::screens::test_kit::assert_badge_on_line(&h, Some("Stand0"), "Name", 14.0);
    assert!(v.rows[0].badge && !v.rows[1].badge);
    assert_eq!(
        said(&h, "Stand0", "Place"),
        "",
        "no place before the room's"
    );
    assert_eq!(said(&h, "Stand0", "Award"), "");
    assert_eq!(said(&h, "Stand0", "Score"), "96.50%");
    assert_eq!(said(&h, "Stand1", "Name"), "bob");
    assert_eq!(said(&h, "Stand1", "Waiting"), "Still playing…");
    assert_eq!(said(&h, "Stand1", "Score"), "");
    assert!(
        room_unseen(&alice).is_none(),
        "nothing confirmed to see yet"
    );
    // While it waits, a table a frame (the reorder's look for the room's
    // confirmation), none for whether its results were seen: the room's
    // cheap reads come first. 30 frames.
    let before = crate::state::room::stage_tables_asked();
    for _ in 0..30 {
        h.run(1.0 / 60.0);
    }
    assert_eq!(crate::state::room::stage_tables_asked() - before, 30);
    // Bob's report (an older build's: his run alone) settles the stage:
    // the screen, which keeps the room's messages coming, shows it.
    bob.borrow_mut()
        .report_run(stage, Run::Out { at: 45.0 }, None)
        .unwrap();
    step(400);
    h.run(0.5);
    let v = view(&env);
    assert!(v.confirmed);
    // Confirmed: the reorder plays now, once.
    assert_eq!(v.reorder, "moving");
    assert_eq!(said(&h, "Stand0", "Place"), "1");
    assert_eq!(said(&h, "Stand1", "Place"), "2");
    assert_eq!(said(&h, "Stand1", "Waiting"), "");
    assert_eq!(said(&h, "Stand1", "Life"), "Out 0:45");
    assert_eq!(said(&h, "Stand1", "Grade"), "", "he said nothing more");
    assert_eq!(v.winners, ["alice"], "one stage: the match's result too (her own name)");
    assert_eq!(room_unseen(&alice), None, "seen on the results");
    h.run(AT_REST);
    assert_eq!(view(&env).reorder, "after");
    step(400);
    h.run(0.5);
    assert_eq!(view(&env).reorder, "after", "never twice");
    // Bob, who never opened the standings (the graphs): his song select
    // still pops them up.
    assert!(room_unseen(&bob).is_some());
}

/// With attacks (a practice room's default), the standings have three
/// small columns at the end (attacks launched, attacks received, shocks
/// stepped on) in the combo's place, a number a line, nine lines fitting
/// at 1280×720; and under the lines the local player's own battle in
/// short: whom their attacks went to, who attacked them, the shocks they
/// stepped on, a final attack's draw. Without attacks, none of it.
#[test]
fn with_attacks_the_lines_count_them_and_the_player_s_battle_is_summed_up() {
    combined(true);
    use crate::state::room::AttackSummary;
    crate::screens::results::forget_tab();
    let env = env();
    let room = practice_with(2, 8, true);
    let how = |i: usize| {
        let mut w = descending(i);
        w.detail.attacks = Some(8 - i as u32);
        w.detail.received = Some(i as u32);
        w.detail.shocks = Some(1 + 7 * i as u32);
        w
    };
    let groups: Vec<Vec<usize>> = (0..9).map(|i| vec![i]).collect();
    let groups: Vec<&[usize]> = groups.iter().map(Vec::as_slice).collect();
    let order = play(&room, &groups, &how);
    assert!(order.battle.attacks());
    // The player's own attacks, as the stage's runner sums them up.
    let cpu = |k: usize| order.cpus[k].participant;
    room.borrow_mut().set_stage_summary(
        order.stage,
        Some(AttackSummary {
            sent: vec![(cpu(0), 2), (cpu(3), 1)],
            taken: vec![(cpu(1), 1)],
            shocks: 3,
            drawn_by_final_attack: true,
        }),
    );
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(
        v.columns,
        [
            "award",
            "total",
            "place",
            "score",
            "grade",
            "life",
            "judgments",
            "sent",
            "taken",
            "shocks"
        ]
    );
    assert_eq!(v.rows[0].attacks, Some((8, 0, 1)));
    assert_eq!(v.rows[8].attacks, Some((0, 8, 57)));
    // Nine lines, each with its three numbers under their headings.
    for k in 0..9 {
        assert!(there(&h, &format!("Stand{k}")), "line {k}");
    }
    assert_eq!(said(&h, "Stand0", "Sent"), "8");
    assert_eq!(said(&h, "Stand0", "Taken"), "0");
    assert_eq!(said(&h, "Stand0", "Shocks"), "1");
    assert_eq!(said(&h, "Stand8", "Shocks"), "57");
    for (head, word) in [("sent", "Sent"), ("taken", "Taken"), ("shocks", "Shocks")] {
        let a = h.actor(&format!("Head.{head}"));
        let Kind::Text(t) = &a.kind else {
            panic!("a heading");
        };
        assert_eq!(t.text(), word);
    }
    // The names keep room beside ten columns.
    let name = h.ui.bounds("Stand0").unwrap();
    let head = h.ui.bounds("Head.award").unwrap();
    assert!(head[0] - name[0] > 180.0, "{name:?} {head:?}");
    // The summary, under the lines, inside the panel.
    let names: Vec<String> = [0, 3, 1]
        .iter()
        .map(|k| order.cpus[*k].name.clone().unwrap())
        .collect();
    assert_eq!(
        v.summary,
        [
            format!("Attacks sent: {} ×2, {}", names[0], names[1]),
            format!("Attacks taken: {}", names[2]),
            "Shocks stepped on: 3".to_string(),
            "Drawn: final attack".to_string(),
        ]
    );
    let panel = h.ui.bounds("Panel.Standings").unwrap();
    let last = h.ui.bounds("Stand8").unwrap();
    assert!(last[3] <= panel[3] + 0.5, "the ninth line in the panel");
    // Round RT: the summary is the Stats tab's, under its table (a line a
    // player: the three numbers, in the stage's order).
    let texts = h.texts();
    assert!(
        !texts.iter().any(|t| t.starts_with("Attacks sent: ")),
        "{texts:?}"
    );
    assert_eq!(v.tabs, [Tab::Standings, Tab::Stats, Tab::Graphs]);
    h.key("ArrowRight", "ArrowRight");
    h.run(0.2);
    let v = view(&env);
    assert_eq!(v.tab, Tab::Stats);
    assert_eq!(v.columns, ["sent", "taken", "shocks"]);
    let stats = v.tables.iter().find(|t| t.tab == Tab::Stats).unwrap();
    assert_eq!(stats.order, v.rows.iter().map(|r| r.id).collect::<Vec<_>>());
    assert_eq!(said(&h, "Stand0", "Place"), "1");
    assert_eq!(said(&h, "Stand0", "Sent"), "8");
    assert_eq!(said(&h, "Stand8", "Shocks"), "57");
    let panel = h.ui.bounds("Panel.Stats").unwrap();
    let texts = h.texts();
    assert!(
        texts.iter().any(|t| t.starts_with("Attacks sent: ")),
        "{texts:?}"
    );
    let mut k = 0;
    while let Some(b) = h.ui.bounds(&format!("Stand.Battle{k}")) {
        assert!(b[1] >= panel[1] && b[3] <= panel[3] + 0.5, "line {k}: {b:?} {panel:?}");
        assert!(b[2] <= panel[2] + 0.5, "line {k}: {b:?} {panel:?}");
        k += 1;
    }
    assert!((1..=4).contains(&k), "{k} summary lines");
    let last = h.ui.bounds("Stand8").unwrap();
    assert!(last[3] <= panel[3] + 0.5, "the ninth line in the panel");
    // None sent, none taken: said so.
    room.borrow_mut().set_stage_summary(
        order.stage,
        Some(AttackSummary::default()),
    );
    h.run(0.5);
    assert_eq!(
        view(&env).summary,
        ["No attacks sent", "No attacks taken", "Shocks stepped on: 0"]
    );
    // Without attacks nothing is said of them, whatever a report says.
    let room = practice(2, 1);
    let order = play(&room, &[&[0], &[1]], &how);
    assert!(!order.battle.attacks());
    room.borrow_mut()
        .set_stage_summary(order.stage, Some(AttackSummary::default()));
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(v.rows[0].attacks, None);
    assert!(v.summary.is_empty());
    assert_eq!(v.tabs, [Tab::Standings, Tab::Graphs], "no Stats tab");
    assert!(v.columns.contains(&"combo".to_string()) && !v.columns.contains(&"sent".to_string()));
    assert!(!h.texts().iter().any(|t| t.starts_with("Attacks")));
    // Round TW7: where this device's Twitch chat could not show during
    // the stage, one quiet line says why, wrapped within the panel.
    room.borrow_mut()
        .set_chat_trouble(order.stage, Some(ddi_chat::live::Trouble::Access));
    h.run(0.5);
    let v = view(&env);
    assert_eq!(
        v.summary,
        ["Twitch chat could not show: your Twitch access does not allow reading chat. In the room, More → Allow Twitch chat asks Twitch for it."]
    );
    let panel = h.ui.bounds("Panel.Standings").unwrap();
    assert!(there(&h, "Stand.Battle0"));
    let mut k = 0;
    while let Some(b) = h.ui.bounds(&format!("Stand.Battle{k}")) {
        assert!(b[2] <= panel[2] + 0.5, "line {k}: {b:?} {panel:?}");
        k += 1;
    }
    assert!(k >= 2, "wrapped: {k} lines");
}

fn room_unseen(room: &SharedRoom) -> Option<Option<u16>> {
    room.borrow().unseen_results()
}

/// A phone: the tabs over the scrolling column, the table with fewer
/// columns (the judgments, the combo and life go first, then the grade,
/// round SR: the stage's own place kept beside the match's), its text never
/// smaller; the graphs one under another on the other tab.
#[test]
fn a_phones_table_drops_columns() {
    combined(true);
    crate::screens::results::forget_tab();
    let env = env();
    let room = practice(2, 3);
    let order = play(&room, &[&[1], &[0], &[2], &[3]], &descending);
    for (size, columns) in [
        ([844.0, 390.0], vec!["award", "total", "place", "score"]),
        ([390.0, 844.0], vec!["award", "total", "place", "score"]),
    ] {
        let mut h = Harness::new(super::COMPACT, size, 1.0, TextMode::Own);
        h.push(results(&env, &room, &order));
        h.run(AT_REST);
        let v = view(&env);
        assert_eq!(v.columns, columns, "{size:?}");
        assert!(there(&h, "Tab.Standings") && there(&h, "Panel.Standings"));
        for k in 0..4 {
            assert!(there(&h, &format!("Stand{k}")), "{size:?} line {k}");
        }
        assert_eq!(said(&h, "Stand1", "Name"), "You");
        assert_eq!(said(&h, "Stand1", "Score"), "99.00%");
        assert_eq!(said(&h, "Stand1", "Life"), "");
        // Inside the screen's width.
        let panel = h.ui.bounds("Panel.Standings").unwrap();
        let [x0, _] = h.css([panel[0], panel[1]]);
        let [x1, _] = h.css([panel[2], panel[3]]);
        assert!(x0 >= 0.0 && x1 <= size[0] + 0.5, "{size:?}: {x0} {x1}");
        h.tap(PointerKind::Touch, "Tab.Graphs");
        h.run(0.3);
        assert_eq!(view(&env).tab, Tab::Graphs);
        assert!(there(&h, "Panel.Timing") && !there(&h, "Panel.Standings"));
        // The offsets' points in their By beat rows' colors.
        assert!(super::tests::beat_colors_agree(&h) >= 5, "{size:?}");
        h.tap(PointerKind::Touch, "Tab.Standings");
        h.run(0.3);
    }
    crate::screens::results::forget_tab();
}

/// A stage the player watched (`watch-v0`): its results have no play of
/// their own. The left side names the stage's winner where the grade and
/// the judgments would be and says they watched; the standings list the
/// competitors alone; there is no Graphs tab, Stats the last there is.
#[test]
fn a_watched_stages_results_name_the_winner_and_have_no_graphs() {
    combined(true);
    super::results::forget_tab();
    let env = env();
    let room = practice(2, 3);
    room.borrow_mut()
        .set_intent(ddi_room::Intent::Watch)
        .unwrap();
    // The stage as a watched play reports it: the CPUs alone.
    let order = {
        let mut r = room.borrow_mut();
        let s = song();
        r.pick(&s, &s.charts[0]).unwrap();
        let now = r.now_ms() + 3_000;
        r.tick(now);
        let order = r.take_stage_order().expect("the stage's order");
        assert!(order.watching);
        let ranking: Vec<Vec<Finisher>> = [1, 0, 2]
            .iter()
            .map(|&i: &usize| {
                vec![Finisher {
                    participant: order.cpus[i].participant,
                    finish: Finish::Survived,
                }]
            })
            .collect();
        let details: Vec<(ParticipantId, RunDetail)> = order
            .cpus
            .iter()
            .enumerate()
            .map(|(i, c)| (c.participant, descending(i).detail))
            .collect();
        r.report_played(order.stage, ddi_room::Run::Forfeit, ranking, true, details)
            .unwrap();
        order
    };
    let winner = order.cpus[1].name.clone().unwrap();
    // Marks a session would never keep for a watched stage (round A1):
    // none drawn whatever.
    room.borrow_mut()
        .set_stage_marks(order.stage, vec![BattleMark::Knockout]);
    let mut h = harness();
    h.push(results(&env, &room, &order).watched());
    h.run(0.5);
    assert!(!there(&h, "Marks"));
    let v = view(&env);
    assert!(v.watched && v.confirmed, "{v:?}");
    assert_eq!(v.tab, Tab::Standings);
    assert_eq!(v.stage_winners, std::slice::from_ref(&winner));
    // The competitors alone: no line of the viewer's.
    assert_eq!(v.rows.len(), 3);
    assert!(v.rows.iter().all(|r| !r.me));
    assert_eq!(v.rows[0].name, winner);
    assert!(v.summary.is_empty());
    // The left side: the winner under its heading, and that they watched.
    let texts = h.texts();
    for want in ["Stage winner", winner.as_str(), "You watched this stage."] {
        assert!(texts.iter().any(|t| t == want), "{want}: {texts:?}");
    }
    assert!(there(&h, "Watched.Winner0.Stars"), "a CPU's stars");
    // No grade, no judgments of their own.
    assert!(!there(&h, "ScoreBox") && !there(&h, "Judgement0"));
    // The standings and Stats: the shoulders and Right go no further.
    assert!(there(&h, "Tab.Standings") && !there(&h, "Tab.Graphs"));
    assert_eq!(v.tabs, [Tab::Standings, Tab::Stats]);
    h.run(AT_REST);
    for _ in 0..2 {
        h.pad(MenuAction::Next, true);
        h.pad(MenuAction::Next, false);
        h.run(0.3);
        h.key("ArrowRight", "ArrowRight");
        h.run(0.3);
        assert_eq!(view(&env).tab, Tab::Stats);
    }
    assert!(!there(&h, "Panel.Life"));
    // A phone's: the same, in its one column.
    let mut phone = Harness::new(super::COMPACT, [390.0, 844.0], 1.0, TextMode::Own);
    phone.push(results(&env, &room, &order).watched());
    phone.run(0.5);
    let texts = phone.texts();
    assert!(texts.iter().any(|t| t == "Stage winner"), "{texts:?}");
    assert!(!there(&phone, "Tab.Graphs"));
    // The match goes on: the next stage is the room's to pick.
    assert!(matches!(
        room.borrow().state().phase,
        ddi_room::Phase::Intermission { .. }
    ));
    assert!(room.borrow().mark_of(order.stage).is_none());
}

// Round SR: the standings open on the match before the stage and move to
// it after (`results_reorder.rs`).

/// Where each line of the table stands (its top), by the row it shows.
fn tops(h: &Harness, rows: usize) -> Vec<f32> {
    (0..rows)
        .map(|k| h.ui.bounds(&format!("Stand{k}")).expect("the line")[1])
        .collect()
}

/// The rows' indexes from the top of the table down.
fn drawn_order(h: &Harness, rows: usize) -> Vec<usize> {
    let t = tops(h, rows);
    let mut by: Vec<usize> = (0..rows).collect();
    by.sort_by(|&a, &b| t[a].total_cmp(&t[b]));
    by
}

/// The rows' indexes in the match's order before the stage, as the
/// standings say it (`StageView::order_before`, by id).
fn before_order(v: &super::results::StageView) -> Vec<usize> {
    v.order_before
        .iter()
        .map(|id| v.rows.iter().position(|r| r.id == *id).expect("a row"))
        .collect()
}

/// A match's second stage: the standings open on the match as it stood
/// before it (the order, the places, the totals; no awards, no icons),
/// then the awards come and the totals count, the lines slide to the
/// match's new order and each gets its move: up, down or the same, by its
/// place; at rest as the room says, everything shown.
#[test]
fn the_standings_open_on_the_match_before_the_stage_then_move() {
    combined(true);
    super::results::forget_tab();
    let env = env();
    let room = practice(3, 3);
    // Before: the first CPU, the second, the player, the third.
    play(&room, &[&[1], &[2], &[0], &[3]], &descending);
    // The stage: the player first, the third CPU second, the first last.
    let order = play(&room, &[&[0], &[3], &[2], &[1]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(0.05);
    let v = view(&env);
    assert_eq!((v.reorder.as_str(), v.confirmed), ("moving", true));
    let before = before_order(&v);
    assert_eq!(drawn_order(&h, 4), before, "drawn in the order before");
    let me = v.rows.iter().position(|r| r.me).unwrap();
    assert_eq!(before.iter().position(|&k| k == me), Some(2), "third before");
    for (k, row) in v.rows.iter().enumerate() {
        let line = format!("Stand{k}");
        assert_eq!(said(&h, &line, "Total"), row.total_before, "{line}");
        let rank = row.rank_before.map(|r| r.to_string()).unwrap_or_default();
        assert_eq!(said(&h, &line, "Rank"), rank, "{line}");
        assert_eq!(said(&h, &line, "Award"), "", "{line}: no award yet");
        assert!(inside(&h, &line, "Move").is_none(), "{line}: no move yet");
    }
    // The totals counting: between before and after.
    h.run(0.6);
    let v = view(&env);
    let mine = said(&h, &format!("Stand{me}"), "Total");
    assert!(!mine.is_empty() && mine != v.rows[me].total_before, "{mine}");
    assert_eq!(drawn_order(&h, 4), before, "not moved yet");
    // Sliding: every line between where it was and where it goes.
    h.run(1.1);
    assert_eq!(view(&env).reorder, "moving");
    let mid = tops(&h, 4);
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(v.reorder, "after");
    assert_eq!(drawn_order(&h, 4), [0, 1, 2, 3], "the match's order after");
    let end = tops(&h, 4);
    let start = {
        let row_h = end[1] - end[0];
        let mut t = vec![0.0; 4];
        for (slot, &k) in before.iter().enumerate() {
            t[k] = end[0] + slot as f32 * row_h;
        }
        t
    };
    for k in 0..4 {
        let (lo, hi) = (start[k].min(end[k]), start[k].max(end[k]));
        assert!(mid[k] >= lo - 0.5 && mid[k] <= hi + 0.5, "{k}: {mid:?} {start:?} {end:?}");
    }
    // At rest: the room's ranks and totals, each line's move by its place.
    for (k, row) in v.rows.iter().enumerate() {
        let line = format!("Stand{k}");
        assert_eq!(said(&h, &line, "Total"), row.total.clone().unwrap());
        assert_eq!(said(&h, &line, "Rank"), row.rank.unwrap().to_string());
        let (b, a) = (row.rank_before.unwrap(), row.rank.unwrap());
        let want = match a.cmp(&b) {
            std::cmp::Ordering::Less => "up",
            std::cmp::Ordering::Greater => "down",
            std::cmp::Ordering::Equal => "same",
        };
        assert_eq!(row.icon.as_deref(), Some(want), "{line}");
        assert!(inside(&h, &line, "Move").is_some(), "{line}");
        let moved = if a == b { String::new() } else { a.abs_diff(b).to_string() };
        assert_eq!(said(&h, &line, "Moved"), moved, "{line}");
        assert_eq!(row.moved_by, (a != b).then(|| a.abs_diff(b)));
    }
    assert!(v.rows[me].icon.as_deref() == Some("up"), "{v:?}");
    let icons: Vec<&str> = v.rows.iter().filter_map(|r| r.icon.as_deref()).collect();
    assert!(icons.contains(&"down"), "{icons:?}");
    // Nothing moves twice: at rest it stays.
    h.run(AT_REST);
    assert_eq!(view(&env).reorder, "after");
    assert_eq!(tops(&h, 4), end);
}

/// The match's first stage had no order before it: the standings open
/// with the starters as seated, every total 0 and no place, then move to
/// the stage's order; no icons, since no line had a place to move from.
#[test]
fn a_first_stage_opens_as_seated_and_shows_no_moves() {
    combined(true);
    super::results::forget_tab();
    let env = env();
    let room = practice(3, 3);
    let order = play(&room, &[&[2], &[3], &[0], &[1]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(0.05);
    let v = view(&env);
    // As seated: the player, then the CPUs in their seats (by id).
    let seated: Vec<u64> = std::iter::once(order.me)
        .chain(order.cpus.iter().map(|c| c.participant))
        .map(|p| p.0)
        .collect();
    let mut by_id = seated.clone();
    by_id.sort_unstable();
    assert_eq!(v.order_before, by_id);
    assert_eq!(drawn_order(&h, 4), before_order(&v));
    for k in 0..4 {
        assert_eq!(said(&h, &format!("Stand{k}"), "Total"), "0");
        assert_eq!(said(&h, &format!("Stand{k}"), "Rank"), "");
    }
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(v.reorder, "after");
    assert_eq!(drawn_order(&h, 4), [0, 1, 2, 3]);
    assert_eq!(
        v.rows.iter().map(|r| r.place).collect::<Vec<_>>(),
        [Some(1), Some(2), Some(3), Some(4)]
    );
    assert!(v.rows.iter().all(|r| r.icon.is_none()));
    for k in 0..4 {
        assert!(inside(&h, &format!("Stand{k}"), "Move").is_none());
    }
}

/// Ties: equal totals share a place, before as after, and so their move;
/// tied lines keep the room's order (by seat) and never swap.
#[test]
fn tied_lines_share_their_place_and_their_move() {
    super::results::forget_tab();
    let env = env();
    let room = practice(3, 3);
    // The first two CPUs tied first, twice.
    play(&room, &[&[1, 2], &[0], &[3]], &descending);
    let order = play(&room, &[&[1, 2], &[3], &[0]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    let cpu = |i: usize| {
        v.rows
            .iter()
            .position(|r| r.id == order.cpus[i].participant.0)
            .unwrap()
    };
    let (a, b) = (cpu(0), cpu(1));
    assert_eq!((a, b), (0, 1), "tied first, in seat order");
    assert_eq!(v.rows[a].rank, v.rows[b].rank);
    assert_eq!(v.rows[a].rank_before, v.rows[b].rank_before);
    assert_eq!(v.rows[a].icon, v.rows[b].icon);
    assert_eq!(v.rows[a].icon.as_deref(), Some("same"));
    assert_eq!(said(&h, "Stand0", "Rank"), said(&h, "Stand1", "Rank"));
    let before = before_order(&v);
    assert_eq!(&before[..2], &[a, b], "tied before too, the same order");
}

/// Any press while the standings move shows their end at once; a stage
/// whose grade is revealed opens them on the match before it until the
/// grade lands, and a press that skips the reveal skips them too.
#[test]
fn a_press_skips_the_reorder_to_its_end() {
    combined(true);
    super::results::forget_tab();
    let env = env();
    let (room, order) = middle_stage(false);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    // (A press in the screen's first moments is let go: mashed at the
    // song's end, `results::SETTLE`.)
    h.run(0.8);
    assert_eq!(view(&env).reorder, "moving");
    h.key("KeyQ", "q");
    h.run(0.02);
    let v = view(&env);
    assert_eq!(v.reorder, "after");
    assert_eq!(drawn_order(&h, 4), [0, 1, 2, 3]);
    assert!(v.rows.iter().all(|r| r.icon.is_some()));
    assert_eq!(view(&env).tab, Tab::Standings, "the press did nothing else");
    // With the grade revealed: the match before the stage until it lands.
    let landed: Rc<RefCell<u32>> = Rc::default();
    let log = landed.clone();
    let actions = ResultsActions {
        landed: Some(Rc::new(move |_: &Env, _: &mut crate::Cx| *log.borrow_mut() += 1)
            as super::results::ActionFn),
        ..ResultsActions::default()
    };
    let revealed = || {
        let mut data = sample::results();
        data.kind = ResultsKind::Stage;
        reveal_b(&mut data);
        data
    };
    let mut h = harness();
    h.push(
        ResultsScreen::new(env.clone(), revealed(), actions.clone())
            .with_room(room.clone(), order.stage),
    );
    h.run(2.0);
    assert_eq!(*landed.borrow(), 0, "still revealing");
    let v = view(&env);
    assert_eq!(v.reorder, "before");
    assert_eq!(drawn_order(&h, 4), before_order(&v));
    // Left to run: the grade lands (the line told once), then the move.
    h.run(12.0);
    assert_eq!(*landed.borrow(), 1);
    assert_eq!(view(&env).reorder, "after");
    // Skipped: both at once.
    let mut h = harness();
    h.push(
        ResultsScreen::new(env.clone(), revealed(), actions).with_room(room.clone(), order.stage),
    );
    h.run(1.0);
    h.key("KeyQ", "q");
    h.run(0.02);
    assert_eq!(*landed.borrow(), 2);
    assert_eq!(view(&env).reorder, "after");
    assert_eq!(drawn_order(&h, 4), [0, 1, 2, 3]);
}

/// A modifier alone never skips the grade's reveal: it begins a
/// shortcut (Settings' Ctrl+Comma, which lands the grade covered). The
/// next key does skip it (round S2a, seen in the browsers: Ctrl+Comma
/// over the reveal had it skipped, its line said, then cut at once).
#[test]
fn a_modifier_alone_does_not_skip_the_reveal() {
    use super::results::Landed;
    let env = env();
    let landed: Rc<RefCell<Vec<Landed>>> = Rc::default();
    let log = landed.clone();
    let actions = ResultsActions {
        landed: Some(Rc::new(move |env: &Env, _: &mut crate::Cx| {
            log.borrow_mut().push(env.state.borrow().landed)
        }) as super::results::ActionFn),
        ..ResultsActions::default()
    };
    let mut data = sample::results();
    reveal_b(&mut data);
    let mut h = harness();
    h.push(ResultsScreen::new(env.clone(), data, actions));
    h.run(1.0);
    for (code, key) in [
        ("ControlLeft", "Control"),
        ("ShiftLeft", "Shift"),
        ("MetaLeft", "Meta"),
        ("AltLeft", "Alt"),
    ] {
        h.key_down(code, key);
        h.run(0.02);
    }
    assert!(landed.borrow().is_empty(), "still revealing");
    assert!(env.state.borrow().revealing);
    h.key("KeyQ", "q");
    h.run(0.02);
    assert_eq!(*landed.borrow(), [Landed::Skipped]);
}

/// A stage whose table goes from the room while its lines slide (the
/// room's state another, as a fresh copy of it before its snapshot;
/// review 3, play-results-chat F2): the reorder ends as it would have,
/// nothing left moving to eat the next press.
#[test]
fn a_reorder_whose_table_goes_still_ends() {
    super::results::forget_tab();
    let env = env();
    let (room, order) = middle_stage(false);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(0.8);
    assert_eq!(view(&env).reorder, "moving");
    let other = RoomClient::shared(0, 2);
    std::mem::swap(&mut *room.borrow_mut(), &mut *other.borrow_mut());
    assert!(room.borrow().stage_table(order.stage).is_none(), "the table gone");
    h.run(AT_REST);
    // The next press does what it says (the next tab), never a skip of
    // a reorder long over.
    h.key("ArrowRight", "ArrowRight");
    h.run(0.1);
    std::mem::swap(&mut *room.borrow_mut(), &mut *other.borrow_mut());
    h.run(0.1);
    assert_eq!(view(&env).tab, Tab::Graphs, "the press changed the tab");
    super::results::forget_tab();
}

/// Under reduced motion the standings show their end at once: the
/// match's order after the stage, the icons, the totals not counting.
#[test]
fn reduced_motion_shows_the_standings_at_rest() {
    combined(true);
    super::results::forget_tab();
    let env = env();
    env.follow_motion(crate::state::settings::ReducedMotion::On, false);
    let (room, order) = middle_stage(false);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(0.02);
    let v = view(&env);
    assert_eq!(v.reorder, "after");
    assert_eq!(drawn_order(&h, 4), [0, 1, 2, 3]);
    assert!(v.rows.iter().all(|r| r.icon.is_some()));
    for (k, row) in v.rows.iter().enumerate() {
        assert_eq!(said(&h, &format!("Stand{k}"), "Total"), row.total.clone().unwrap());
    }
}

/// Under reduced motion a stage whose grade is revealed keeps the same
/// waits (the maintainer, 2026-12-14): the grade lands, the shell is told
/// and the standings leave the match before the stage on the same frame
/// as with motion; then they stand at their end, never sliding.
#[test]
fn reduced_motion_waits_for_the_grade_as_motion_does() {
    super::results::forget_tab();
    let (room, order) = middle_stage(false);
    let revealed = || {
        let mut data = sample::results();
        data.kind = ResultsKind::Stage;
        reveal_b(&mut data);
        data
    };
    // Each frame's (told, the standings' state), at 60 a second.
    let run = |reduced: bool| -> Vec<(u32, String)> {
        let env = env();
        if reduced {
            env.follow_motion(crate::state::settings::ReducedMotion::On, false);
        }
        let landed: Rc<RefCell<u32>> = Rc::default();
        let log = landed.clone();
        let actions = ResultsActions {
            landed: Some(
                Rc::new(move |_: &Env, _: &mut crate::Cx| *log.borrow_mut() += 1)
                    as super::results::ActionFn,
            ),
            ..ResultsActions::default()
        };
        let mut h = harness();
        h.push(
            ResultsScreen::new(env.clone(), revealed(), actions)
                .with_room(room.clone(), order.stage),
        );
        (0..600)
            .map(|_| {
                h.run(1.0 / 60.0);
                (*landed.borrow(), view(&env).reorder.to_string())
            })
            .collect()
    };
    let (moving, still) = (run(false), run(true));
    let told = |frames: &[(u32, String)]| frames.iter().position(|(n, _)| *n == 1);
    let left_before = |frames: &[(u32, String)]| frames.iter().position(|(_, r)| r != "before");
    let at = told(&moving).expect("told with motion");
    assert!(at > 60, "a wait before the landing: {at}");
    assert_eq!(told(&still), Some(at), "told on the same frame");
    assert_eq!(left_before(&moving), left_before(&still));
    assert!(left_before(&still).is_some_and(|f| f >= at));
    assert!(still.iter().all(|(_, r)| r != "moving"), "never sliding");
    assert!(moving.iter().any(|(_, r)| r == "moving"));
    assert_eq!(
        still.last().map(|(n, r)| (*n, r.as_str())),
        Some((1, "after"))
    );
}

/// A stage the player watched: no grade of their own, so the standings
/// move at once, as after a reveal.
#[test]
fn a_watched_stages_standings_move_at_once() {
    super::results::forget_tab();
    let env = env();
    let (room, order) = middle_stage(false);
    let mut data = sample::results();
    data.kind = ResultsKind::Stage;
    data.reveal = Some(super::data::GradeReveal {
        ladder: ["D", "C"].map(String::from).to_vec(),
        earned: 1,
        shares: vec![0.0, 1.0],
        score: None,
        stats: Vec::new(),
    });
    let mut h = harness();
    h.push(
        ResultsScreen::new(env.clone(), data, ResultsActions::default())
            .with_room(room.clone(), order.stage)
            .watched(),
    );
    h.run(0.05);
    assert_eq!(view(&env).reorder, "moving");
    h.run(AT_REST);
    assert_eq!(view(&env).reorder, "after");
}

/// The room's song select's pop-up shows the same moves as the results'
/// table, at rest: each line's place, then its icon where it had a place
/// before the stage.
#[test]
fn the_pop_up_shows_the_same_moves() {
    super::results::forget_tab();
    let env = env();
    let (room, order) = middle_stage(false);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    let mut h = harness();
    h.push(super::room_dialogs::StandingsDialog::new(env.clone(), room.clone(), Some(2)));
    h.run(0.5);
    for (k, row) in v.rows.iter().enumerate() {
        let rank = match h.ui.actor(&format!("Rank{k}")).map(|a| &a.kind) {
            Some(Kind::Text(t)) => t.text().to_string(),
            _ => String::new(),
        };
        assert_eq!(rank, row.rank.unwrap().to_string(), "{k}");
        assert!(there(&h, &format!("Move{k}")), "{k}: its move");
        // The same shape: a triangle's cut, or the dash.
        let shape = h.ui.actor(&format!("Move{k}")).unwrap();
        let cut = hit::find(shape, "Shape").is_some();
        assert_eq!(cut, row.icon.as_deref() != Some("same"), "{k}");
    }
}

/// The pop-up for a stage left open (a player who sat the next one out)
/// while a later stage is confirmed, then scrolled or laid out again
/// (review 3, play-results-chat F3): its lines are the match's standings
/// as they are, so its title and its moves are the last confirmed
/// stage's, as that stage's own results have them, never two stages'
/// moves under the first's name.
#[test]
fn the_pop_up_left_open_follows_the_last_confirmed_stage() {
    super::results::forget_tab();
    let env = env();
    let room = practice(3, 3);
    play(&room, &[&[1], &[2], &[0], &[3]], &descending);
    play(&room, &[&[0], &[3], &[2], &[1]], &descending);
    let order = play(&room, &[&[3], &[1], &[0], &[2]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    let mut h = harness();
    h.push(super::room_dialogs::StandingsDialog::new(env.clone(), room.clone(), Some(2)));
    h.run(0.5);
    let texts = h.texts();
    let title = String::from(ddi_l10n::msg::room::standings_title(3));
    assert!(texts.contains(&title), "titled the third stage's: {texts:?}");
    for (k, row) in v.rows.iter().enumerate() {
        let shape = h.ui.actor(&format!("Move{k}")).expect("its move");
        let cut = hit::find(shape, "Shape").is_some();
        assert_eq!(cut, row.icon.as_deref() != Some("same"), "{k}: {:?}", row.icon);
    }
}

/// The standings tell the shell's announcer what they show (round S2b,
/// plan `announcer-revamp`, section 2.21 and section 2.14, items 21 to
/// 26): the points coming in, then the rows beginning to slide, each
/// once, with the local player's standing; under reduced motion both at
/// once; a press during the slide, Pressed and nothing more; a press
/// before, with the stage confirmed, Skipped; nothing for someone who
/// watched.
#[test]
fn the_standings_tell_the_announcer_as_they_move() {
    use super::results::{Standing, StandingCue};
    super::results::forget_tab();
    let env = env();
    // Before: the player third. The stage: the player first.
    let (room, order) = middle_stage(false);
    let told: Rc<RefCell<Vec<(StandingCue, Standing)>>> = Rc::default();
    let screen = |env: &Env, watched: bool, revealed: bool| {
        let log = told.clone();
        let actions = ResultsActions {
            standing: Some(Rc::new(move |cue, st| log.borrow_mut().push((cue, st)))),
            ..ResultsActions::default()
        };
        let s = stage_screen(env, &room, &order, revealed, actions);
        if watched { s.watched() } else { s }
    };
    let want = Standing {
        place: 1,
        shared: false,
        before: Some(3),
        after: 1,
        after_shared: false,
        final_stage: false,
    };
    // Motion: the points, then the rows, once each.
    let mut h = harness();
    h.push(screen(&env, false, false));
    h.run(0.2);
    assert!(told.borrow().is_empty(), "not yet: {:?}", told.borrow());
    h.run(0.15);
    assert_eq!(
        told.borrow().iter().map(|t| t.0).collect::<Vec<_>>(),
        [StandingCue::Points]
    );
    h.run(1.2);
    let cues: Vec<StandingCue> = told.borrow().iter().map(|t| t.0).collect();
    assert_eq!(cues, [StandingCue::Points, StandingCue::Rows]);
    assert!(
        told.borrow().iter().all(|t| t.1 == want),
        "{:?}",
        told.borrow()
    );
    h.run(AT_REST);
    assert_eq!(told.borrow().len(), 2, "once each");
    // A press during the slide: Pressed, nothing more.
    told.borrow_mut().clear();
    let mut h = harness();
    h.push(screen(&env, false, false));
    h.run(0.8);
    h.key("KeyQ", "q");
    h.run(AT_REST);
    let cues: Vec<StandingCue> = told.borrow().iter().map(|t| t.0).collect();
    assert_eq!(cues, [StandingCue::Points, StandingCue::Pressed]);
    // Reduced motion: both at once.
    told.borrow_mut().clear();
    let calm = super::test_kit::env();
    calm.follow_motion(crate::state::settings::ReducedMotion::On, false);
    let mut h = harness();
    h.push(screen(&calm, false, false));
    h.run(0.05);
    let cues: Vec<StandingCue> = told.borrow().iter().map(|t| t.0).collect();
    assert_eq!(cues, [StandingCue::AtOnce]);
    // A press over the grade's reveal, the stage confirmed: skipped.
    told.borrow_mut().clear();
    let mut h = harness();
    h.push(screen(&env, false, true));
    h.run(1.0);
    h.key("KeyQ", "q");
    h.run(AT_REST);
    let cues: Vec<StandingCue> = told.borrow().iter().map(|t| t.0).collect();
    assert_eq!(cues, [StandingCue::Skipped]);
    // Watched: nothing.
    told.borrow_mut().clear();
    let mut h = harness();
    h.push(screen(&env, true, false));
    h.run(AT_REST);
    assert!(told.borrow().is_empty(), "{:?}", told.borrow());
}

/// What a stage's results tell and show, frame by frame at 60 a second
/// for ten seconds (round RT pins it before the tabs split): the frame
/// the shell is told the grade landed, each of the announcer's standing
/// cues, and each change of the standings' reorder; a press of Q at
/// `press` (a frame) where given.
fn timeline(
    env: &Env,
    room: &SharedRoom,
    order: &StageOrder,
    revealed: bool,
    watched: bool,
    press: Option<usize>,
) -> Vec<(usize, String)> {
    timeline_on(env, room, order, revealed, watched, press).0
}

/// [`timeline`], and the tab shown at its end (review 7).
fn timeline_on(
    env: &Env,
    room: &SharedRoom,
    order: &StageOrder,
    revealed: bool,
    watched: bool,
    press: Option<usize>,
) -> (Vec<(usize, String)>, Tab) {
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let s = stage_screen(env, room, order, revealed, logged(&log));
    let mut h = harness();
    h.push(if watched { s.watched() } else { s });
    let mut out = Vec::new();
    let mut reorder = String::new();
    for frame in 0..600 {
        if press == Some(frame) {
            h.key("KeyQ", "q");
        }
        h.run(1.0 / 60.0);
        for e in log.borrow_mut().drain(..) {
            out.push((frame, e));
        }
        let now = view(env).reorder;
        if now != reorder {
            out.push((frame, format!("reorder {now}")));
            reorder = now;
        }
    }
    (out, view(env).tab)
}

/// Round RT: the reveal's times and the announcer's, as they were before
/// the results' tabs split (pinned 2026-12-20 from the code then): the
/// frames each comes on, with and without a grade revealed, with and
/// without motion, watched, and with a press during the slide.
#[test]
fn the_reveal_and_the_announcer_keep_their_times() {
    super::results::forget_tab();
    let (room, order) = middle_stage(false);
    /// A case: its name, its world, revealed, watched, the frame a key is
    /// pressed at, and what happens when.
    type Case<'a> = (&'a str, Env, bool, bool, Option<usize>, &'a [(usize, &'a str)]);
    let want: [Case; 6] = [
        (
            "plain",
            env(),
            false,
            false,
            None,
            &[
                (0, "landed"),
                (0, "reorder moving"),
                (17, "Points"),
                (81, "Rows"),
                (129, "reorder after"),
            ],
        ),
        (
            "revealed",
            env(),
            true,
            false,
            None,
            &[
                (0, "reorder before"),
                (240, "landed"),
                (240, "reorder moving"),
                (258, "Points"),
                (321, "Rows"),
                (369, "reorder after"),
            ],
        ),
        (
            "calm",
            env_calm(),
            false,
            false,
            None,
            &[(0, "landed"), (0, "AtOnce"), (0, "reorder after")],
        ),
        (
            "calm revealed",
            env_calm(),
            true,
            false,
            None,
            &[
                (0, "reorder before"),
                (240, "landed"),
                (240, "AtOnce"),
                (240, "reorder after"),
            ],
        ),
        (
            "watched",
            env(),
            false,
            true,
            None,
            &[(0, "landed"), (0, "reorder moving"), (129, "reorder after")],
        ),
        (
            "pressed",
            env(),
            false,
            false,
            Some(70),
            &[
                (0, "landed"),
                (0, "reorder moving"),
                (17, "Points"),
                (70, "Pressed"),
                (70, "reorder after"),
            ],
        ),
    ];
    // Split (round RT's default: the view moving to the Standings by
    // itself) and Combined alike.
    for split in [true, false] {
        combined(!split);
        for (name, env, revealed, watched, press, want) in &want {
            let got = timeline(env, &room, &order, *revealed, *watched, *press);
            let want: Vec<(usize, String)> =
                want.iter().map(|(f, e)| (*f, e.to_string())).collect();
            assert_eq!(got, want, "{name}, split {split}");
        }
    }
    // Review 7: opened on Stats (a room with attacks has it) or on
    // Graphs, the tab chosen at an earlier stage's results, the same
    // times: the reorder and its lines run whichever tab shows.
    let (room_a, order_a) = middle_stage(true);
    for (chosen, room, order) in [
        (Tab::Stats, &room_a, &order_a),
        (Tab::Graphs, &room, &order),
    ] {
        for split in [true, false] {
            combined(!split);
            for (name, env, revealed, watched, press, want) in &want {
                super::results::choose_tab(chosen);
                let (got, tab) = timeline_on(env, room, order, *revealed, *watched, *press);
                let want: Vec<(usize, String)> =
                    want.iter().map(|(f, e)| (*f, e.to_string())).collect();
                assert_eq!(got, want, "{name}, split {split}, on {chosen:?}");
                if !*watched {
                    assert_eq!(tab, chosen, "{name}, split {split}");
                }
            }
        }
    }
    combined(false);
    super::results::forget_tab();
}

// Round RT: the stage and the match on tabs of their own (Settings →
// Battle, "Stage results": Split, the default).

/// What happens to a split stage's results frame by frame at 60 a
/// second: the tab shown when it changes, the announcer's cues, the grade
/// landing; `press` a key or a tap (`Tab.<name>`) at a frame.
fn split_timeline(
    env: &Env,
    room: &SharedRoom,
    order: &StageOrder,
    revealed: bool,
    press: Option<(usize, &str)>,
    frames: usize,
) -> (Harness, Vec<(usize, String)>) {
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let mut h = harness();
    h.push(stage_screen(env, room, order, revealed, logged(&log)));
    let mut out = Vec::new();
    let mut tab = None;
    for frame in 0..frames {
        if let Some((at, what)) = press
            && at == frame
        {
            if what.starts_with("Tab.") {
                h.tap(PointerKind::Mouse, what);
            } else {
                h.key(what, what);
            }
        }
        h.run(1.0 / 60.0);
        for e in log.borrow_mut().drain(..) {
            out.push((frame, e));
        }
        let now = view(env).tab;
        if tab != Some(now) {
            out.push((frame, format!("{now:?}")));
            tab = Some(now);
        }
    }
    (h, out)
}

/// The frame `what` came on.
fn frame_of(log: &[(usize, String)], what: &str) -> Option<usize> {
    log.iter().find(|(_, e)| e == what).map(|(f, _)| *f)
}

/// A middle stage, split: the Stage tab first (the stage alone, in its
/// order, its places and points coming in), then by itself the Standings
/// (the match alone: its order after the stage, each line's move, the
/// earlier stage's points, this one's and the total) on the very frame
/// the rows begin to slide and the announcer's line of it is asked for,
/// with or without a grade revealed; under reduced motion on the frame
/// the slide would have begun. Never chosen: the next stage's results
/// open on the Stage tab again.
#[test]
fn a_split_stage_shows_the_stage_then_moves_to_the_standings() {
    super::results::forget_tab();
    let env = env();
    let (room, order) = middle_stage(false);
    let (h, log) = split_timeline(&env, &room, &order, false, None, 30);
    assert_eq!(frame_of(&log, "Stage"), Some(0), "{log:?}");
    let v = view(&env);
    assert!(v.split && v.auto == "pending", "{v:?}");
    assert_eq!(v.tabs, [Tab::Stage, Tab::Standings, Tab::Graphs]);
    assert_eq!(
        v.columns,
        ["award", "score", "grade", "life", "combo", "judgments"]
    );
    // The stage's order: the player first in it, third in the match.
    let stage = v.tables.iter().find(|t| t.tab == Tab::Stage).unwrap();
    let me = v.rows.iter().find(|r| r.me).unwrap();
    assert_eq!(stage.order[0], me.id);
    let k = v.rows.iter().position(|r| r.me).unwrap();
    let line = format!("Stand{k}");
    assert_eq!(said(&h, &line, "Place"), "1");
    assert_eq!(said(&h, &line, "Award"), "+12");
    assert!(inside(&h, &line, "Rank").is_none() && inside(&h, &line, "Total").is_none());
    assert!(there(&h, "Panel.Stage") && !there(&h, "Panel.Standings"));
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "Points"), "{texts:?}");
    // On its own: the Standings at the slide's start, with the line.
    let (h, log) = split_timeline(&env, &room, &order, false, None, 200);
    assert_eq!(frame_of(&log, "Standings"), Some(81), "{log:?}");
    assert_eq!(frame_of(&log, "Rows"), Some(81));
    let v = view(&env);
    assert_eq!(v.auto, "done");
    assert_eq!(v.columns, ["stage1", "award", "total"]);
    assert_eq!(said(&h, &line, "Rank"), "1");
    assert_eq!(said(&h, &line, "Earlier1"), "3");
    assert_eq!(said(&h, &line, "Award"), "+12");
    assert_eq!(said(&h, &line, "Total"), "15");
    assert!(inside(&h, &line, "Move").is_some() && inside(&h, &line, "Score").is_none());
    let texts = h.texts();
    assert!(texts.iter().any(|t| t == "Stage 2 standings"), "{texts:?}");
    let standings = v.tables.iter().find(|t| t.tab == Tab::Standings).unwrap();
    assert_eq!(
        standings.order,
        v.rows.iter().map(|r| r.id).collect::<Vec<_>>()
    );
    // With a grade revealed: as the line too.
    let (_h, log) = split_timeline(&env, &room, &order, true, None, 400);
    assert_eq!(
        frame_of(&log, "Standings"),
        frame_of(&log, "Rows"),
        "{log:?}"
    );
    assert_eq!(frame_of(&log, "Standings"), Some(321));
    // Reduced motion: when the slide would have begun.
    for (revealed, at) in [(false, 81), (true, 321)] {
        let calm = env_calm();
        let (_h, log) = split_timeline(&calm, &room, &order, revealed, None, 400);
        assert_eq!(frame_of(&log, "Standings"), Some(at), "{revealed}: {log:?}");
        assert_eq!(view(&calm).reorder, "after");
    }
    // The move chose nothing: the next stage's opens on Stage again.
    let order = play(&room, &[&[0], &[1], &[2], &[3]], &descending);
    let _ = order;
    assert_eq!(super::results::opening_tab(), Tab::Stage);
    super::results::forget_tab();
}

/// Review 7: results opened on Stats (the tab chosen at an earlier
/// stage's) show each line's place in the stage once the room has
/// confirmed it, the grade still being revealed; the reorder and the
/// announcer's lines of it run as on any tab, and the room's results are
/// seen by the same clock (its song select pops nothing up).
#[test]
fn a_stats_tab_shown_first_says_the_places() {
    super::results::forget_tab();
    let env = env();
    let (room, order) = middle_stage(true);
    // The grade still being revealed (it lands at frame 240).
    super::results::choose_tab(Tab::Stats);
    let (h, log) = split_timeline(&env, &room, &order, true, None, 60);
    assert_eq!(frame_of(&log, "Stats"), Some(0), "{log:?}");
    assert_eq!(frame_of(&log, "landed"), None, "{log:?}");
    let v = view(&env);
    let k = v.rows.iter().position(|r| r.me).unwrap();
    let line = format!("Stand{k}");
    assert_eq!(said(&h, &line, "Place"), "1");
    assert!(room.borrow().unseen_results().is_some(), "not seen yet");
    // No grade revealed: at rest, the lines told at their times.
    super::results::choose_tab(Tab::Stats);
    let (h, log) = split_timeline(&env, &room, &order, false, None, 200);
    assert_eq!(frame_of(&log, "Points"), Some(17), "{log:?}");
    assert_eq!(frame_of(&log, "Rows"), Some(81), "{log:?}");
    let v = view(&env);
    assert_eq!(
        (v.tab, v.auto.as_str(), v.reorder.as_str()),
        (Tab::Stats, "off", "after")
    );
    assert_eq!(said(&h, &line, "Place"), "1");
    assert_eq!(room.borrow().unseen_results(), None, "seen");
    super::results::forget_tab();
}

fn env_calm() -> Env {
    let e = env();
    e.follow_motion(crate::state::settings::ReducedMotion::On, false);
    e
}

/// A press on a tab (or a key that changes it) before or during the move
/// stops it for this showing and does what it says; any other press shows
/// the end at once, the Standings at rest; the announcer is told as
/// before (a press during the slide: Pressed).
#[test]
fn a_press_on_a_tab_stops_the_move() {
    super::results::forget_tab();
    let env = env();
    let (room, order) = middle_stage(false);
    // Left on the first tab: stays, stopped; the reorder at its end.
    super::results::forget_tab();
    let (_h, log) = split_timeline(&env, &room, &order, false, Some((60, "ArrowLeft")), 200);
    assert_eq!(frame_of(&log, "Pressed"), Some(60), "{log:?}");
    assert_eq!(frame_of(&log, "Standings"), None, "{log:?}");
    let v = view(&env);
    assert_eq!(
        (v.tab, v.auto.as_str(), v.reorder.as_str()),
        (Tab::Stage, "stopped", "after")
    );
    // Right: to the Standings, at rest.
    super::results::forget_tab();
    let (_h, log) = split_timeline(&env, &room, &order, false, Some((60, "ArrowRight")), 200);
    assert_eq!(frame_of(&log, "Standings"), Some(60), "{log:?}");
    assert_eq!(view(&env).auto, "stopped");
    // A tap on Stats.
    let (room_a, order_a) = middle_stage(true);
    super::results::forget_tab();
    let (_h, log) = split_timeline(&env, &room_a, &order_a, false, Some((60, "Tab.Stats")), 200);
    assert_eq!(frame_of(&log, "Stats"), Some(60), "{log:?}");
    assert_eq!(view(&env).tab, Tab::Stats);
    // Any other press: the end at once, on the Standings.
    super::results::forget_tab();
    let (_h, log) = split_timeline(&env, &room, &order, false, Some((60, "KeyQ")), 200);
    assert_eq!(frame_of(&log, "Standings"), Some(60), "{log:?}");
    assert_eq!(view(&env).auto, "done");
    // Over a grade's reveal: Right skips it and goes to the Standings.
    super::results::forget_tab();
    let (_h, log) = split_timeline(&env, &room, &order, true, Some((60, "ArrowRight")), 200);
    assert_eq!(frame_of(&log, "landed"), Some(60), "{log:?}");
    assert_eq!(frame_of(&log, "Standings"), Some(60), "{log:?}");
    // The press chose: the next stage's results open on the Standings,
    // whose reorder plays there (no move to make).
    assert_eq!(super::results::opening_tab(), Tab::Standings);
    let order = play(&room, &[&[2], &[0], &[1], &[3]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(0.05);
    let v = view(&env);
    assert_eq!(
        (v.tab, v.auto.as_str(), v.reorder.as_str()),
        (Tab::Standings, "off", "moving")
    );
    super::results::forget_tab();
}

/// A press on a tab while the lines move skips the movement and changes
/// the tab alike whether or not the view still has a move of its own to
/// make: before it (an earlier stage's Stage tab), after it (the slide on
/// the Standings), and where there is none (the match's last stage, which
/// opens on the Standings; another tab remembered; Combined).
#[test]
fn a_press_on_a_tab_changes_it_while_the_lines_move() {
    let env = env();
    let (middle, middle_order) = middle_stage(true);
    let last = practice_with(3, 3, true);
    play(&last, &[&[1], &[2], &[0], &[3]], &descending);
    play(&last, &[&[0], &[3], &[2], &[1]], &descending);
    let last_order = play(&last, &[&[0], &[3], &[2], &[1]], &descending);
    // (The view's own move comes on frame 81.)
    for (case, at, open, split) in [
        ("an earlier stage, before the move", 60, Tab::Stage, true),
        ("an earlier stage, during the slide", 90, Tab::Stage, true),
        ("an earlier stage on Standings", 60, Tab::Standings, true),
        ("an earlier stage, combined", 60, Tab::Standings, false),
        ("the last stage", 60, Tab::Stage, true),
        ("the last stage, combined", 60, Tab::Stage, false),
    ] {
        let (room, order) = if case.starts_with("the last") {
            (&last, &last_order)
        } else {
            (&middle, &middle_order)
        };
        for (press, to) in [("Tab.Stats", Tab::Stats), ("Tab.Graphs", Tab::Graphs)] {
            combined(!split);
            super::results::choose_tab(open);
            // Moving until the press.
            let (_h, _) = split_timeline(&env, room, order, false, None, at);
            assert_eq!(view(&env).reorder, "moving", "{case}");
            super::results::choose_tab(open);
            let (_h, log) = split_timeline(&env, room, order, false, Some((at, press)), at + 1);
            assert_eq!(frame_of(&log, "Pressed"), Some(at), "{case}: {log:?}");
            let v = view(&env);
            assert_eq!(
                (v.tab, v.reorder.as_str()),
                (to, "after"),
                "{case}, {press}"
            );
        }
        // By a key too: Left from the last stage's Standings.
        if case == "the last stage" {
            super::results::forget_tab();
            let (_h, _) = split_timeline(&env, room, order, false, Some((at, "ArrowLeft")), at + 1);
            let v = view(&env);
            assert_eq!((v.tab, v.reorder.as_str()), (Tab::Stage, "after"), "{case}");
        }
    }
    combined(false);
    super::results::forget_tab();
}

/// Review 7: under reduced motion, a press that is not a tab's once the
/// grade has landed and before the plain change of tab shows the end at
/// once, the Standings at rest, as it does with motion (with and without
/// a grade revealed); a tab's press there still stops the move.
#[test]
fn reduced_motion_a_press_shows_the_standings_at_once() {
    super::results::forget_tab();
    let calm = env_calm();
    let (room, order) = middle_stage(false);
    // (Landed at 0, or at 240 revealed; the change due at 81, or 321.)
    for (revealed, at) in [(false, 60), (true, 300)] {
        super::results::forget_tab();
        let (_h, log) = split_timeline(&calm, &room, &order, revealed, Some((at, "KeyQ")), 400);
        assert_eq!(frame_of(&log, "Standings"), Some(at), "{revealed}: {log:?}");
        let v = view(&calm);
        assert_eq!((v.auto.as_str(), v.reorder.as_str()), ("done", "after"));
        super::results::forget_tab();
        let (_h, log) =
            split_timeline(&calm, &room, &order, revealed, Some((at, "ArrowLeft")), 400);
        assert_eq!(frame_of(&log, "Standings"), None, "{revealed}: {log:?}");
        assert_eq!(view(&calm).auto, "stopped", "{revealed}: {log:?}");
    }
    super::results::forget_tab();
}

/// A later stage's results open on the tab last chosen (Graphs: the
/// reorder plays there unseen, review 7, the room's results seen by its
/// clock); the match's last stage's on the Standings, whatever was
/// chosen.
#[test]
fn a_later_stage_opens_the_tab_last_chosen_and_the_last_on_the_standings() {
    super::results::forget_tab();
    let env = env();
    let room = practice(3, 3);
    let order = play(&room, &[&[1], &[2], &[0], &[3]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(1.0);
    h.tap(PointerKind::Mouse, "Tab.Graphs");
    h.run(0.2);
    assert_eq!(view(&env).tab, Tab::Graphs);
    let order = play(&room, &[&[0], &[3], &[2], &[1]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(
        (v.tab, v.reorder.as_str(), v.auto.as_str()),
        (Tab::Graphs, "after", "off")
    );
    assert_eq!(room.borrow().unseen_results(), None, "seen on Graphs");
    let order = play(&room, &[&[0], &[3], &[2], &[1]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!((v.tab, v.auto.as_str()), (Tab::Standings, "off"));
    assert_eq!(v.winners, ["You"]);
    assert_eq!(said(&h, "Panel.Standings", "Final.Winners"), "Winner: You");
    assert_eq!(v.columns, ["stage1", "stage2", "award", "total"]);
    assert_eq!(room.borrow().unseen_results(), None);
    super::results::forget_tab();
}

/// A one-stage match: Stage and Standings would say the same, so one
/// table, Stage, the match's result on top; no move to make.
#[test]
fn a_one_stage_match_has_the_stage_alone_with_its_winners() {
    super::results::forget_tab();
    let env = env();
    let room = practice(1, 3);
    let order = play(&room, &[&[2], &[0], &[1], &[3]], &descending);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    let v = view(&env);
    assert_eq!(v.tabs, [Tab::Stage, Tab::Graphs]);
    assert_eq!(
        (v.tab, v.auto.as_str(), v.reorder.as_str()),
        (Tab::Stage, "off", "after")
    );
    assert_eq!(v.winners.len(), 1);
    assert!(there(&h, "Panel.Stage"));
    assert!(inside(&h, "Panel.Stage", "Final.Heading").is_some());
    assert!(inside(&h, "Panel.Stage", "Final.Winners").is_some());
    assert_eq!(room.borrow().unseen_results(), None, "seen there");
    super::results::forget_tab();
}

/// A watched stage, split: Stage and Standings (no Graphs), the move to
/// the Standings made as for a player.
#[test]
fn a_watched_split_stage_moves_to_the_standings() {
    super::results::forget_tab();
    let env = env();
    let (room, order) = middle_stage(false);
    let mut h = harness();
    h.push(results(&env, &room, &order).watched());
    h.run(0.2);
    let v = view(&env);
    assert_eq!(v.tabs, [Tab::Stage, Tab::Standings]);
    assert_eq!((v.tab, v.auto.as_str()), (Tab::Stage, "pending"));
    h.run(AT_REST);
    assert_eq!(
        (view(&env).tab, view(&env).auto.as_str()),
        (Tab::Standings, "done")
    );
    super::results::forget_tab();
}

/// Review 7: the tab a stage's results open on and whether the view
/// moves to the Standings by itself, for every tab remembered from an
/// earlier stage's results and every set of tabs a results screen has
/// (played or watched, with Stats or without, split or combined, a middle
/// stage, the last, a one-stage match): it moves where it opens on a
/// split Stage tab with the Standings beside it, and the room's results
/// are seen wherever it opens.
#[test]
fn every_remembered_tab_opens_and_moves_by_one_rule() {
    use Tab::{Graphs, Stage, Standings, Stats};
    let env = env();
    // The match's stages and the one whose results show.
    for (shape, stages, shown) in [("middle", 3u16, 2u16), ("last", 3, 3), ("one", 1, 1)] {
        for attacks in [true, false] {
            for watched in [false, true] {
                for split in [true, false] {
                    let mut tabs = match (split, stages) {
                        (false, _) => vec![Standings],
                        (true, 1) => vec![Stage],
                        (true, _) => vec![Stage, Standings],
                    };
                    if attacks {
                        tabs.push(Stats);
                    }
                    if !watched {
                        tabs.push(Graphs);
                    }
                    for remembered in [Stage, Standings, Stats, Graphs] {
                        // The last stage's where the match's result is: the
                        // Standings, a one-stage match's Stage.
                        let open = if shown == stages {
                            if tabs.contains(&Standings) {
                                Standings
                            } else {
                                Stage
                            }
                        } else if tabs.contains(&remembered) {
                            remembered
                        } else {
                            tabs[0]
                        };
                        let moves = split && open == Stage && stages > 1;
                        let case = format!(
                            "{shape}, attacks {attacks}, watched {watched}, split {split}, \
                             {remembered:?} remembered"
                        );
                        combined(!split);
                        let room = practice_with(stages, 3, attacks);
                        let mut order = None;
                        for _ in 0..shown {
                            order = Some(play(&room, &[&[0], &[3], &[2], &[1]], &descending));
                        }
                        let order = order.unwrap();
                        super::results::choose_tab(remembered);
                        let s = results(&env, &room, &order);
                        let mut h = harness();
                        h.push(if watched { s.watched() } else { s });
                        h.run(0.05);
                        let v = view(&env);
                        assert_eq!(v.tabs, tabs, "{case}");
                        let auto = if moves { "pending" } else { "off" };
                        assert_eq!((v.tab, v.auto.as_str()), (open, auto), "{case}");
                        h.run(AT_REST);
                        let v = view(&env);
                        let (tab, auto) = if moves {
                            (Standings, "done")
                        } else {
                            (open, "off")
                        };
                        assert_eq!(
                            (v.tab, v.auto.as_str(), v.reorder.as_str()),
                            (tab, auto, "after"),
                            "{case}"
                        );
                        assert_eq!(room.borrow().unseen_results(), None, "{case}");
                    }
                }
            }
        }
    }
    combined(false);
    super::results::forget_tab();
}

/// A phone, split: each tab's columns as the width runs out, its text
/// never smaller.
#[test]
fn a_phones_split_tables_drop_columns() {
    let env = env();
    let room = practice_with(3, 3, true);
    play(&room, &[&[1], &[2], &[0], &[3]], &descending);
    let order = play(&room, &[&[1], &[0], &[2], &[3]], &descending);
    for size in [[844.0, 390.0], [390.0, 844.0]] {
        super::results::forget_tab();
        let mut h = Harness::new(super::COMPACT, size, 1.0, TextMode::Own);
        h.push(results(&env, &room, &order));
        h.run(AT_REST);
        let v = view(&env);
        let cols = |tab: Tab| {
            v.tables
                .iter()
                .find(|t| t.tab == tab)
                .unwrap()
                .columns
                .clone()
        };
        assert_eq!(cols(Tab::Stage), ["award", "score", "grade"], "{size:?}");
        assert_eq!(
            cols(Tab::Standings),
            ["stage1", "award", "total"],
            "{size:?}"
        );
        assert_eq!(cols(Tab::Stats), ["sent", "taken", "shocks"], "{size:?}");
        // The four tabs side by side within the screen.
        assert_eq!(
            v.tabs,
            [Tab::Stage, Tab::Standings, Tab::Stats, Tab::Graphs]
        );
        let last = h.ui.bounds("Tab.Graphs").expect("the last tab");
        assert!(h.css([last[2], last[3]])[0] <= size[0] + 0.5, "{size:?}");
        for tab in ["Tab.Stage", "Tab.Standings", "Tab.Stats"] {
            h.tap(PointerKind::Touch, tab);
            h.run(0.3);
            let panel = h.ui.bounds(&format!("Panel.{}", &tab[4..])).expect(tab);
            let [x0, _] = h.css([panel[0], panel[1]]);
            let [x1, _] = h.css([panel[2], panel[3]]);
            assert!(
                x0 >= 0.0 && x1 <= size[0] + 0.5,
                "{size:?} {tab}: {x0} {x1}"
            );
            for k in 0..4 {
                assert!(there(&h, &format!("Stand{k}")), "{size:?} {tab} line {k}");
            }
        }
    }
    super::results::forget_tab();
}

/// Settings → Battle, "Stage results" (round RT): settings stored before
/// it read Split; its row stores Combined, and a stage's results then
/// have the one table, named Standings, with the Stats tab and the lines
/// moved to it; Split again, the two tables.
#[test]
fn the_stage_results_setting_chooses_split_or_combined() {
    use crate::state::settings::{Settings, StageResults};
    use ddi_platform::storage::{self, MemoryStore};
    storage::install(Rc::new(MemoryStore::default()));
    super::results::forget_tab();
    let old: Settings = serde_json::from_str(r#"{"speed": 2.0}"#).unwrap();
    assert_eq!(old.stage_results, StageResults::Split);
    let mut model = super::options_model::OptionsModel::new(
        Settings::default(),
        super::options_model::World::default(),
    );
    let env = env();
    let (room, order) = middle_stage(true);
    for (i, want) in [(1, StageResults::Combined), (0, StageResults::Split)] {
        model.change("stage_results", i);
        model.settings.save();
        assert_eq!(Settings::load().stage_results, want);
        let mut h = harness();
        h.push(results(&env, &room, &order));
        h.run(AT_REST);
        let v = view(&env);
        if want == StageResults::Combined {
            assert_eq!(v.tabs, [Tab::Standings, Tab::Stats, Tab::Graphs]);
            assert!(!v.split && v.auto == "off");
            assert!(v.columns.contains(&"place".to_string()), "{:?}", v.columns);
        } else {
            assert_eq!(
                v.tabs,
                [Tab::Stage, Tab::Standings, Tab::Stats, Tab::Graphs]
            );
            assert!(v.split && v.auto == "done");
        }
    }
    super::results::forget_tab();
}

/// The tables a stage's results build (`RoomClient::stage_table`): per
/// drawn frame while the rows move on the Stage tab, per frame at rest,
/// and per pointer move over the lines.
#[test]
fn a_stage_s_results_build_their_table_once_a_drawn_frame() {
    use crate::state::room::stage_tables_asked;
    super::results::forget_tab();
    combined(false);
    let env = env();
    let (room, order) = middle_stage(false);
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(0.1);
    // Moving, on the Stage tab (the slide's move to the Standings comes at
    // frame 81).
    let before = stage_tables_asked();
    for _ in 0..30 {
        h.run(1.0 / 60.0);
    }
    let moving = stage_tables_asked() - before;
    assert_eq!(view(&env).tab, Tab::Stage);
    h.run(AT_REST);
    let before = stage_tables_asked();
    for _ in 0..30 {
        h.run(1.0 / 60.0);
    }
    let rest = stage_tables_asked() - before;
    let before = stage_tables_asked();
    for k in 0..4 {
        let at = h.centre(&format!("Stand{k}"));
        h.hover(at);
    }
    let hovers = stage_tables_asked() - before;
    // 30 frames moving, 30 at rest, 4 pointer moves.
    assert_eq!((moving, rest, hovers), (30, 0, 12));
    super::results::forget_tab();
}

// ---- Round A1: the local player's own marks on a stage's results ----

use ddi_library::announcer::BattleMark;

/// Every mark's name, highest first (`BattleMark::ALL`'s order).
const MARK_NAMES: [&str; 4] = [
    "Knockout",
    "Climbed back",
    "Every shock dodged",
    "Never in trouble",
];

/// `room`'s stage `order`'s results at `size`, the Stage tab chosen by a
/// press once the screen has settled (the view's move stopped), at rest.
fn on_stage_tab(env: &Env, room: &SharedRoom, order: &StageOrder, size: [f32; 2]) -> Harness {
    let mut h = if size[0] < 900.0 {
        Harness::new(super::COMPACT, size, 1.0, TextMode::Own)
    } else {
        harness()
    };
    h.push(results(env, room, order));
    h.run(1.0);
    h.key("ArrowLeft", "ArrowLeft");
    h.run(AT_REST);
    assert_eq!(view(env).tab, Tab::Stage);
    h
}

/// The marks drawn in line `line`, in order, each by the name the pointer
/// over its icon shows; and the count after them where some were dropped.
fn marks_in(h: &mut Harness, line: &str) -> (Vec<String>, Option<String>) {
    let mut shown = Vec::new();
    for name in (0..4).map(|k| format!("Mark{k}")) {
        if inside(h, line, &name).is_none() {
            break;
        }
        let at = h.centre(&name);
        h.hover(at);
        h.run(0.05);
        shown.extend(named_marks(h));
    }
    h.hover([1.0, 1.0]);
    h.run(0.05);
    let more = inside(h, line, "Marks.More").and_then(|a| match &a.kind {
        Kind::Text(t) => Some(t.text().to_string()),
        _ => None,
    });
    (shown, more)
}

/// The local player's line's name (`Stand<k>`) in the table.
fn my_line(env: &Env) -> (String, Vec<usize>) {
    let v = view(env);
    let me = v.rows.iter().position(|r| r.me).expect("the player's line");
    let others = (0..v.rows.len()).filter(|&k| k != me).collect();
    (format!("Stand{me}"), others)
}

/// Round A1: the local player's own marks, every one in their order, in
/// their own row of the Stage tab, nobody else's row with any; one line
/// under the Stats tab's table names them; the debug state says them, on
/// the player's row alone. A phone's narrow row drops those that do not
/// fit from the lowest and counts them; the Stats line names them all.
#[test]
fn the_player_s_marks_show_in_order_in_their_own_row_and_under_stats() {
    super::results::forget_tab();
    combined(false);
    let env = env();
    let (room, order) = middle_stage(true);
    room.borrow_mut()
        .set_stage_marks(order.stage, BattleMark::ALL.to_vec());
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    let v = view(&env);
    let names: Vec<String> = BattleMark::ALL
        .iter()
        .map(|m| m.name().to_string())
        .collect();
    assert_eq!(v.marks, names);
    for row in &v.rows {
        assert_eq!(row.marks, if row.me { names.clone() } else { Vec::new() });
    }
    let (line, others) = my_line(&env);
    assert_eq!(
        marks_in(&mut h, &line),
        (MARK_NAMES.map(String::from).to_vec(), None)
    );
    for k in others {
        assert!(
            inside(&h, &format!("Stand{k}"), "Marks").is_none(),
            "line {k}"
        );
    }
    // Inside the player's line, the last before the judgments' column ends.
    let row = h.ui.bounds(&line).unwrap();
    let last = h.ui.bounds("Mark3").unwrap();
    assert!(
        last[1] >= row[1] && last[3] <= row[3] + 0.5,
        "{last:?} {row:?}"
    );
    assert!(
        last[2] <= h.ui.bounds("Head.judgments").unwrap()[2],
        "{last:?}"
    );
    // The Stats tab: the line under its table.
    let line_text = "Marks: Knockout, Climbed back, Every shock dodged, Never in trouble";
    assert_eq!(v.marks_line.as_deref(), Some(line_text));
    h.key("ArrowRight", "ArrowRight");
    h.key("ArrowRight", "ArrowRight");
    h.run(0.3);
    assert_eq!(view(&env).tab, Tab::Stats);
    assert!(
        h.texts().iter().any(|t| t.contains(line_text)),
        "{:?}",
        h.texts()
    );
    assert!(!there(&h, "Marks"), "none on Stats");
    // The Standings: none.
    h.key("ArrowLeft", "ArrowLeft");
    h.run(0.3);
    assert_eq!(view(&env).tab, Tab::Standings);
    assert!(!there(&h, "Marks"));
    // A phone held upright and sideways: as many as fit, the rest counted.
    for size in [[390.0, 844.0], [844.0, 390.0]] {
        super::results::forget_tab();
        let mut h = on_stage_tab(&env, &room, &order, size);
        let (line, _) = my_line(&env);
        let (shown, more) = marks_in(&mut h, &line);
        assert!(!shown.is_empty() || more.is_some(), "{size:?}");
        assert_eq!(
            shown[..],
            MARK_NAMES.map(String::from)[..shown.len()],
            "{size:?}"
        );
        let dropped = 4 - shown.len();
        assert_eq!(
            more,
            (dropped > 0).then(|| format!("+{dropped}")),
            "{size:?}"
        );
        // Inside the panel.
        let panel = h.ui.bounds("Panel.Stage").unwrap();
        let marks = h.ui.bounds("Marks").unwrap();
        assert!(marks[2] <= panel[2] + 0.5, "{size:?}: {marks:?} {panel:?}");
    }
    super::results::forget_tab();
}

/// Combined's one table: the marks in the player's row there too.
#[test]
fn combined_shows_the_player_s_marks_too() {
    super::results::forget_tab();
    combined(true);
    let env = env();
    let (room, order) = middle_stage(true);
    let marks = [BattleMark::Knockout, BattleMark::NeverInTrouble];
    room.borrow_mut()
        .set_stage_marks(order.stage, marks.to_vec());
    let mut h = harness();
    h.push(results(&env, &room, &order));
    h.run(AT_REST);
    assert_eq!(view(&env).tab, Tab::Standings);
    let (line, others) = my_line(&env);
    assert_eq!(
        marks_in(&mut h, &line),
        (
            vec!["Knockout".to_string(), "Never in trouble".to_string()],
            None
        )
    );
    for k in others {
        assert!(
            inside(&h, &format!("Stand{k}"), "Marks").is_none(),
            "line {k}"
        );
    }
    combined(false);
    super::results::forget_tab();
}

/// None where the player earned none (failed, quit, watched or nothing
/// earned: the session keeps none for them, `ddi-session`'s
/// `a_play_left_out_or_watched_has_no_marks`); a stage of two won by a
/// knockout shows Knockout.
#[test]
fn no_marks_without_marks_and_a_knockout_of_two_shows_knockout() {
    super::results::forget_tab();
    combined(false);
    let env = env();
    let (room, order) = middle_stage(true);
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    let v = view(&env);
    assert!(v.marks.is_empty() && v.marks_line.is_none());
    assert!(!there(&h, "Marks"));
    h.key("ArrowRight", "ArrowRight");
    h.key("ArrowRight", "ArrowRight");
    h.run(0.3);
    assert_eq!(view(&env).tab, Tab::Stats);
    assert!(!h.texts().iter().any(|t| t.starts_with("Marks")));
    // A stage of two, the other knocked out by the player's attack.
    super::results::forget_tab();
    let room = practice_with(3, 1, true);
    play(&room, &[&[1], &[0]], &descending);
    let order = play(&room, &[&[0], &[1]], &|i| {
        if i == 1 {
            out(descending(i), 61_000)
        } else {
            descending(i)
        }
    });
    room.borrow_mut()
        .set_stage_marks(order.stage, vec![BattleMark::Knockout]);
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    let (line, _) = my_line(&env);
    assert_eq!(
        marks_in(&mut h, &line),
        (vec!["Knockout".to_string()], None)
    );
    super::results::forget_tab();
}

/// A stage's marks are its own (review 9, F29): the ones earned in an
/// earlier stage never show on a later one's results, though nothing
/// clears them as the later one reports none (nothing earned, or out of
/// the stage), in the same match or in the room's next. They are kept by
/// the stage's id, which a room never gives twice; the earlier stage's
/// table has its own still.
#[test]
fn a_later_stage_never_shows_an_earlier_stage_s_marks() {
    super::results::forget_tab();
    combined(false);
    let env = env();
    let room = practice_with(3, 3, true);
    let earned = play(&room, &[&[0], &[1], &[2], &[3]], &descending);
    room.borrow_mut()
        .set_stage_marks(earned.stage, BattleMark::ALL.to_vec());
    let fell = |i: usize| match i {
        0 => out(descending(i), 61_000),
        _ => descending(i),
    };
    let mut seen = vec![earned.stage];
    // The match's other two, then the next match's first two.
    for how in [
        &descending as &dyn Fn(usize) -> Went,
        &fell,
        &fell,
        &descending,
    ] {
        let order = play(&room, &[&[1], &[2], &[3], &[0]], how);
        assert!(!seen.contains(&order.stage), "an id of its own: {seen:?}");
        seen.push(order.stage);
        // As a play with none reports them.
        room.borrow_mut().set_stage_marks(order.stage, Vec::new());
        assert!(!room.borrow().stage_marks(order.stage));
        let mut h = harness();
        h.push(results(&env, &room, &order));
        h.run(1.0);
        for (tab, button) in [
            (Tab::Standings, "Tab.Standings"),
            (Tab::Stats, "Tab.Stats"),
            (Tab::Stage, "Tab.Stage"),
        ] {
            h.tap(PointerKind::Mouse, button);
            h.run(AT_REST);
            assert_eq!(view(&env).tab, tab);
            assert!(!there(&h, "Marks"), "{tab:?}");
            assert!(!h.texts().iter().any(|t| t.starts_with("Marks")), "{tab:?}");
        }
        let v = view(&env);
        assert!(v.marks.is_empty() && v.marks_line.is_none(), "{v:?}");
    }
    let first = room.borrow().stage_table(earned.stage).expect("its table");
    assert_eq!(first.marks, BattleMark::ALL);
    super::results::forget_tab();
}

/// A stage with a mark has the Stats tab, for its line: climbed back with
/// no attacks, ending on the stage's own chart, which no row names.
#[test]
fn a_stage_with_a_mark_always_has_its_stats_tab() {
    super::results::forget_tab();
    combined(false);
    let env = env();
    let (room, order) = middle_stage(false);
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    assert_eq!(view(&env).tabs, [Tab::Stage, Tab::Standings, Tab::Graphs]);
    room.borrow_mut()
        .set_stage_marks(order.stage, vec![BattleMark::ClimbedBack]);
    h.run(0.5);
    let v = view(&env);
    assert_eq!(
        v.tabs,
        [Tab::Stage, Tab::Standings, Tab::Stats, Tab::Graphs]
    );
    assert_eq!(v.marks_line.as_deref(), Some("Marks: Climbed back"));
    super::results::forget_tab();
}

/// The focus walk, from the first focus down to its end: every name it
/// reaches.
fn walk(h: &mut Harness) -> Vec<String> {
    let mut seen: Vec<String> = h.ui.focused().map(String::from).into_iter().collect();
    for _ in 0..30 {
        h.pad(MenuAction::Down, true);
        h.pad(MenuAction::Down, false);
        h.run(0.05);
        match h.ui.focused() {
            Some(f) if seen.last().map(String::as_str) != Some(f) => seen.push(f.to_string()),
            _ => break,
        }
    }
    seen
}

/// The names on the marks' card, in order, whole and on the screen; none
/// where it is not shown.
fn named_marks(h: &Harness) -> Vec<String> {
    let screen = h.ui.bounds("Card").filter(|_| there(h, "Marks.Names"));
    let names: Vec<String> = (0..4)
        .filter_map(|k| {
            let name = format!("Marks.Name{k}");
            let b = h.ui.bounds(&name)?;
            let card = screen.expect("the names are on their card");
            assert!(b[0] >= card[0] && b[2] <= card[2], "{b:?} {card:?}");
            match &h.actor(&name).kind {
                Kind::Text(t) => Some(t.text().to_string()),
                _ => None,
            }
        })
        .collect();
    names
}

/// A glyph a mark in the player's row, in their order, no name until the
/// pointer is over one (its name) or the focus walk is on them (every
/// one's); the walk reaches them and still every button.
#[test]
fn a_mark_is_named_on_hover_and_focus_and_the_walk_reaches_every_button() {
    super::results::forget_tab();
    combined(false);
    let env = env();
    let (room, order) = middle_stage(true);
    // The walk without marks.
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    let plain = walk(&mut h);
    for name in [
        "SongList",
        "Tab.Stage",
        "Tab.Standings",
        "Tab.Stats",
        "Tab.Graphs",
        "More",
        "Back",
    ] {
        assert!(plain.iter().any(|n| n == name), "{name}: {plain:?}");
    }
    assert!(!plain.iter().any(|n| n == "Marks"), "{plain:?}");
    // With them.
    super::results::forget_tab();
    room.borrow_mut()
        .set_stage_marks(order.stage, BattleMark::ALL.to_vec());
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    let (line, others) = my_line(&env);
    for k in 0..4 {
        assert!(inside(&h, &line, &format!("Mark{k}")).is_some(), "icon {k}");
    }
    for k in others {
        assert!(
            inside(&h, &format!("Stand{k}"), "Marks").is_none(),
            "line {k}"
        );
    }
    assert!(!there(&h, "Marks.Names"), "no name at rest");
    let at = h.centre("Mark1");
    h.hover(at);
    h.run(0.1);
    assert_eq!(named_marks(&h), ["Climbed back"]);
    let away = h.centre("Tab.Graphs");
    h.hover(away);
    h.run(0.1);
    assert!(!there(&h, "Marks.Names"));
    let walked = walk(&mut h);
    let mut want = plain.clone();
    let after = want.iter().position(|n| n == "Tab.Graphs").unwrap();
    want.insert(after + 1, "Marks".to_string());
    assert_eq!(walked, want);
    // Back up onto the icons: every name.
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    while h.ui.focused() != Some("Marks") {
        h.pad(MenuAction::Down, true);
        h.pad(MenuAction::Down, false);
        h.run(0.05);
    }
    h.run(0.2);
    assert_eq!(named_marks(&h), MARK_NAMES);
    super::results::forget_tab();
}

/// A phone, held upright or sideways: every icon in the player's row, no
/// name at rest; a tap on them (anywhere in the row's height) names them
/// all, a second takes the names away, and so does the pointer gone to
/// another tab. A mouse in a narrow window names the one it is over.
#[test]
fn a_tap_on_the_icons_names_them_and_a_second_hides_the_names() {
    super::results::forget_tab();
    combined(false);
    let env = env();
    let (room, order) = middle_stage(true);
    room.borrow_mut()
        .set_stage_marks(order.stage, BattleMark::ALL.to_vec());
    for size in [[390.0, 844.0], [844.0, 390.0]] {
        super::results::forget_tab();
        let mut h = on_stage_tab(&env, &room, &order, size);
        let (line, _) = my_line(&env);
        for k in 0..4 {
            assert!(inside(&h, &line, &format!("Mark{k}")).is_some(), "{size:?}");
        }
        assert!(!there(&h, "Marks.More") && !there(&h, "Marks.Names"));
        // On the row's upper edge over the icons, not on one.
        let icon = h.ui.bounds("Mark0").unwrap();
        let row = h.ui.bounds(&line).unwrap();
        let at = [h.centre("Mark0")[0], row[1] + 3.0];
        assert!(at[1] < icon[1], "{size:?}: {at:?} {icon:?}");
        h.tap_at(PointerKind::Touch, at);
        h.run(0.1);
        assert_eq!(named_marks(&h), MARK_NAMES, "{size:?}");
        h.tap(PointerKind::Touch, "Mark2");
        h.run(0.1);
        assert!(!there(&h, "Marks.Names"), "{size:?}");
        h.tap(PointerKind::Touch, "Mark2");
        h.run(0.1);
        assert_eq!(named_marks(&h), MARK_NAMES, "{size:?}");
        h.tap(PointerKind::Touch, "Tab.Standings");
        h.run(0.3);
        assert!(!there(&h, "Marks.Names"), "{size:?}");
        h.tap(PointerKind::Touch, "Tab.Stage");
        h.run(0.3);
        assert!(!there(&h, "Marks.Names"), "{size:?}");
        let at = h.centre("Mark3");
        h.hover(at);
        h.run(0.1);
        assert_eq!(named_marks(&h), ["Never in trouble"], "{size:?}");
    }
    super::results::forget_tab();
}

/// The icons stand clear of the name (at each size, with 4 players and
/// 11): after it at their full size where every one fits there, else
/// under it, smaller on a short line, the shapes below the name's letters.
#[test]
fn the_icons_never_touch_the_name() {
    combined(false);
    let env = env();
    let (mut after, mut under) = (0, 0);
    for cpus in [3, 10] {
        let room = practice_with(3, cpus, true);
        let order: Vec<Vec<usize>> = (0..=cpus).map(|i| vec![i]).collect();
        let order: Vec<&[usize]> = order.iter().map(Vec::as_slice).collect();
        let order = play(&room, &order, &descending);
        room.borrow_mut()
            .set_stage_marks(order.stage, BattleMark::ALL.to_vec());
        for name in [
            None,
            Some("Aki"),
            Some("A name far too long for any room it has"),
        ] {
            room.borrow_mut().set_own_name(name.map(String::from));
            for size in [[1280.0, 720.0], [390.0, 844.0], [844.0, 390.0]] {
                super::results::forget_tab();
                let h = on_stage_tab(&env, &room, &order, size);
                let (line, _) = my_line(&env);
                let what = format!("{cpus} {name:?} {size:?}");
                let of = |owner: &str, id: &str| {
                    h.ui.bounds_of(owner, id)
                        .unwrap_or_else(|| panic!("{what}: {id}"))
                };
                let (row, text, icon) = (of(&line, "Me"), of(&line, "Name"), of(&line, "Mark0"));
                // In the table's own units (a phone's is zoomed: its lines
                // are 28 tall there, less the gap between two).
                let k = if size[0] < 900.0 {
                    (row[3] - row[1]) / 28.0
                } else {
                    1.0
                };
                let own = |b: [f32; 4]| b.map(|v| v / k);
                let (row, text, icon) = (own(row), own(text), own(icon));
                // (With no icon sheet, plates 3 smaller stand for them.)
                let icon = [icon[0] - 1.5, icon[1] - 1.5, icon[2] + 1.5, icon[3] + 1.5];
                let side = icon[3] - icon[1];
                assert!(
                    icon[1] >= row[1] && icon[3] <= row[3],
                    "{what}: in the line"
                );
                // The letters' top and foot (a Japanese name's), and the
                // icons' shapes, a little inside their boxes.
                let middle = (text[1] + text[3]) / 2.0;
                let letters = [middle - 7.0, middle + 8.3];
                let shape = [icon[1] + side * 0.07, icon[3] - side * 0.07];
                // The outline's inner edge, 2.7 out from the plate.
                let plate = own(of("Marks", "Plate"));
                let ring = [
                    plate[0] - 2.7,
                    plate[1] - 2.7,
                    plate[2] + 2.7,
                    plate[3] + 2.7,
                ];
                assert!(
                    ring[1] <= shape[0] && ring[3] >= shape[1],
                    "{what}: {ring:?}"
                );
                if icon[0] > text[0] + 1.6 {
                    after += 1;
                    assert!((side - 18.0).abs() < 0.1, "{what}: {side}");
                    // Clear of the name with the outline's 3 between them.
                    assert!(ring[0] - 3.0 >= text[2], "{what}: {icon:?} {text:?}");
                } else {
                    under += 1;
                    assert!(shape[0] >= letters[1], "{what}: {icon:?} {text:?}");
                    // The outline is around both.
                    assert!(
                        ring[0] < text[0] && ring[1] <= letters[0],
                        "{what}: {ring:?}"
                    );
                }
            }
        }
    }
    assert!(after > 0 && under > 0, "{after} after, {under} under");
    super::results::forget_tab();
}

/// The focus walk stops at the marks only where the tab shown draws them:
/// not on the Standings or Stats, nor on the Stage tab without any.
#[test]
fn the_focus_walk_stops_at_the_marks_only_where_they_are_drawn() {
    super::results::forget_tab();
    combined(false);
    let env = env();
    let (room, order) = middle_stage(true);
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    assert!(!walk(&mut h).iter().any(|n| n == "Marks"));
    room.borrow_mut()
        .set_stage_marks(order.stage, BattleMark::ALL.to_vec());
    for (button, stops) in [
        ("Tab.Stage", true),
        ("Tab.Standings", false),
        ("Tab.Stats", false),
        ("Tab.Graphs", false),
    ] {
        super::results::forget_tab();
        let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
        h.tap(PointerKind::Mouse, button);
        h.run(0.3);
        assert_eq!(there(&h, "Marks"), stops, "{button}");
        assert_eq!(walk(&mut h).iter().any(|n| n == "Marks"), stops, "{button}");
    }
    super::results::forget_tab();
}

/// The marks' line is joined as the language joins a list.
#[test]
fn the_marks_line_is_joined_by_the_language_s_own_message() {
    combined(false);
    let env = env();
    let (room, order) = middle_stage(true);
    room.borrow_mut()
        .set_stage_marks(order.stage, BattleMark::ALL.to_vec());
    ddi_l10n::set_language("ja");
    let _h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    let line = view(&env).marks_line;
    ddi_l10n::set_language("en");
    let line = line.expect("the player's marks' line");
    assert_eq!(line.matches('、').count(), 3, "{line}");
    assert!(!line.contains(','), "{line}");
    super::results::forget_tab();
}

/// A mark named under the pointer on the Stage tab is not named still
/// after the Graphs tab and back (review 9, F22). The arrows pass the
/// tables between the two, which hear the pointer again; a tab's own
/// button chosen in the focus walk goes straight to the graphs, which
/// hear no hover: the pointer moved off the icon there is never told, nor
/// is it on the way back, what is under it being the same on both tabs
/// (here the bar's button back to the room). The tab's change forgets the
/// mark.
#[test]
fn a_mark_named_on_the_stage_tab_is_not_named_after_graphs_and_back() {
    super::results::forget_tab();
    combined(false);
    let env = env();
    let (room, order) = middle_stage(true);
    room.borrow_mut()
        .set_stage_marks(order.stage, BattleMark::ALL.to_vec());
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    let (line, _) = my_line(&env);
    // The focus walk to a tab's button, and its press.
    let choose = |h: &mut Harness, button: &str| {
        for _ in 0..30 {
            if h.ui.focused() == Some(button) {
                break;
            }
            h.pad(MenuAction::Down, true);
            h.pad(MenuAction::Down, false);
            h.run(0.05);
        }
        assert_eq!(h.ui.focused(), Some(button));
        h.pad(MenuAction::Start, true);
        h.pad(MenuAction::Start, false);
        h.run(0.2);
    };
    let at = h.centre("Mark1");
    h.hover(at);
    h.run(0.1);
    assert_eq!(named_marks(&h), ["Climbed back"]);
    choose(&mut h, "Tab.Graphs");
    assert_eq!(view(&env).tab, Tab::Graphs);
    let away = h.centre("SongList");
    h.hover(away);
    h.run(0.1);
    choose(&mut h, "Tab.Stage");
    assert_eq!(view(&env).tab, Tab::Stage);
    assert_ne!(h.ui.focused(), Some("Marks"), "the walk names none");
    assert!(inside(&h, &line, "Mark1").is_some(), "the icons again");
    assert!(!there(&h, "Marks.Names"));
    super::results::forget_tab();
}

/// The pointer moving along the player's line, off the marks' icons,
/// names nothing new: it builds no table for a redraw, only the one the
/// pointer's target asks (cleanup 11).
#[test]
fn the_pointer_along_the_player_s_line_redraws_nothing() {
    use crate::state::room::stage_tables_asked;
    super::results::forget_tab();
    combined(false);
    let env = env();
    let (room, order) = middle_stage(true);
    room.borrow_mut()
        .set_stage_marks(order.stage, BattleMark::ALL.to_vec());
    let mut h = on_stage_tab(&env, &room, &order, [1280.0, 720.0]);
    let (line, _) = my_line(&env);
    let row = h.ui.bounds(&line).unwrap();
    let y = h.centre("Mark0")[1];
    // The line's own ground at its left end, its points and its score:
    // each a target of its own.
    let ground = [row[0] + 2.0, y];
    let end = |head: &str| [h.ui.bounds(head).unwrap()[2] - 4.0, y];
    let (points, score) = (end("Head.award"), end("Head.score"));
    // Onto the line first: the line pointed at is drawn once.
    h.hover(ground);
    h.run(0.1);
    let before = stage_tables_asked();
    for at in [points, ground, score, ground] {
        h.hover(at);
    }
    // Four pointer moves (12 where each were a hover to draw).
    assert_eq!(stage_tables_asked() - before, 4);
    super::results::forget_tab();
}
