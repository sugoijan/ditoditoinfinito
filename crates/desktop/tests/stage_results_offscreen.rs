//! A room's stage's results in the game's theme, offscreen on this
//! machine's GPU (round SR, `results_reorder.rs`): the player's grade
//! revealed as a play's, then the Standings moving from the match before
//! the stage to the match after it, each line's move shown. Checked by
//! the debug state at each step (the order before, moving, at rest, the
//! icons) on a fixed clock; without a GPU adapter (CI) only the pictures
//! are skipped.
//!
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the last frame of each case
//! (`stage-results-<case>-<w>x<h>-<lang>.png`); `DDI_SR_FRAMES=1` with it
//! keeps every frame at 30 a second as well, as PPM
//! (`sr-<case>-<w>x<h>-<lang>-<nnnn>.ppm`), for the clips (TOOLS ONLY).

mod common;
use std::cell::RefCell;
use std::rc::Rc;

use ddi_room::{Finish, Finisher, OpponentSpec, ParticipantId, RunDetail};
use ddi_ui::Ui;
use ddi_ui::event::UiEvent;
use ddi_ui::screens::data::{
    ChartEntry, CountForm, Counted, Difficulty, GradeReveal, ResultsData, ResultsKind, SongEntry,
};
use ddi_ui::screens::results::{ResultsActions, ResultsScreen, StageView};
use ddi_ui::screens::room_dialogs::StandingsDialog;
use ddi_ui::screens::{Env, sample};
use ddi_ui::state::room::{RoomClient, SharedRoom, StageOrder};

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

/// A practice room of `stages` stages against `cpus` CPUs (past eight: a
/// development room's), its attacks off.
fn room(stages: u16, cpus: usize) -> SharedRoom {
    let room = if cpus > 8 {
        Rc::new(RefCell::new(RoomClient::development(0, 1, cpus as u16)))
    } else {
        RoomClient::shared(0, 1)
    };
    room.borrow_mut().set_rules_seen(true);
    let mut rules = room.borrow().rules().clone();
    rules.set_attacks(false);
    rules.stages = stages;
    if cpus <= 8 {
        rules.seats = rules.seats.max(cpus as u16 + 1);
        let first = rules.cpu.roster[0].clone();
        let names = [
            "Velvet Metronome",
            "Saltglass Rook",
            "Mossy Accordion",
            "Hollow Cadence",
            "Juniper Drift",
            "Quill Sprocket",
            "Plinth Sparrow",
            "Zephyr Abacus",
        ];
        rules.cpu.roster = (0..cpus)
            .map(|n| OpponentSpec {
                name: Some(names[n].into()),
                seed: 100 + n as u64,
                level: (9 - n) as u8,
                ..first.clone()
            })
            .collect();
    }
    room.borrow_mut().save_rules(rules).unwrap();
    room
}

/// The room's next stage played: `order` the starters from first to last
/// (0 the player, then the CPUs as seated).
fn play(room: &SharedRoom, order: &[usize]) -> StageOrder {
    let mut r = room.borrow_mut();
    let s = song();
    r.pick(&s, &s.charts[0]).unwrap();
    for job in r.take_load_jobs() {
        r.finish_load(&job, Ok(()));
    }
    r.set_ready(true).unwrap();
    let now = r.now_ms() + 3_000;
    r.tick(now);
    let stage = r.take_stage_order().expect("the stage's order");
    let id = |i: usize| match i {
        0 => stage.me,
        i => stage.cpus[i - 1].participant,
    };
    let ranking: Vec<Vec<Finisher>> = order
        .iter()
        .map(|&i| {
            vec![Finisher {
                participant: id(i),
                finish: Finish::Survived,
            }]
        })
        .collect();
    let details: Vec<(ParticipantId, RunDetail)> = order
        .iter()
        .enumerate()
        .map(|(place, &i)| {
            let p = place as u32;
            (
                id(i),
                RunDetail {
                    percent: Some(9_900 - 180 * place as i32),
                    grade: ["AAA", "AA", "A", "B", "C"][place.min(4)].into(),
                    life_ppm: 1_000_000 - 40_000 * p.min(20),
                    max_combo: 300u32.saturating_sub(15 * p),
                    tiers: vec![220u32.saturating_sub(8 * p), 60, 10 + 3 * p, 5, 2, 1, 2 + p],
                    ..RunDetail::default()
                },
            )
        })
        .collect();
    r.report_played(stage.stage, ddi_room::Run::Forfeit, ranking, false, details)
        .unwrap();
    stage
}

/// The player's own results as a play just finished gives them: an A at
/// 86.90 %, its grade revealed on DDI's ladder.
fn revealed() -> ResultsData {
    let mut d = sample::results();
    d.kind = ResultsKind::Stage;
    d.grade = "A".into();
    d.score = "6123456".into();
    d.stats = vec![
        ("Percent".into(), "86.90%".into()),
        ("Accuracy".into(), "88.12%".into()),
        ("Max combo".into(), "310".into()),
    ];
    d.reveal = Some(GradeReveal {
        ladder: ["D", "C", "B", "A", "S", "SS", "SSS", "Absolute Dito"]
            .map(String::from)
            .to_vec(),
        earned: 3,
        shares: vec![0.0, 0.483, 0.690, 0.863, 1.0, 1.0, 1.0, 1.0],
        score: Some(Counted {
            value: 6_123_456.0,
            form: CountForm::Whole,
            at_once: true,
        }),
        stats: vec![
            Some(Counted {
                value: 8_690.0,
                form: CountForm::Hundredths,
                at_once: false,
            }),
            Some(Counted {
                value: 8_812.0,
                form: CountForm::Hundredths,
                at_once: false,
            }),
            None,
        ],
    });
    d
}

fn env() -> (Env, Rc<ddi_theme::Infinito>) {
    let look = Rc::new(ddi_theme::Infinito::new());
    let env = Env::new(look.clone(), Rc::new(|s: &str| s.to_string()));
    (env, look)
}

fn ui_for(look: &ddi_theme::Infinito, size: [u32; 2]) -> Ui {
    let css = [size[0] as f32, size[1] as f32];
    let design = ddi_ui::screens::design_for(look, css);
    let mut ui = Ui::new(design, ddi_ui::TextMode::Own, false);
    ui.set_focus_ring(false);
    ui
}

fn view(env: &Env) -> StageView {
    env.state.borrow().stage.clone().expect("the standings")
}

/// The rows' indexes in the match's order before the stage.
fn before_order(v: &StageView) -> Vec<usize> {
    v.order_before
        .iter()
        .map(|id| v.rows.iter().position(|r| r.id == *id).unwrap())
        .collect()
}

/// Every frame kept (`DDI_SR_FRAMES`).
fn every_frame() -> bool {
    std::env::var_os("DDI_SR_FRAMES").is_some()
}

/// One case: `stage` of `room`'s results at `size` in `lang`, from the
/// screen's opening to the standings at rest, checked on the way.
fn case(
    pictures: &mut common::gpu::Pictures,
    name: &str,
    room: &SharedRoom,
    stage: &StageOrder,
    size: [u32; 2],
    lang: &str,
) -> StageView {
    assert!(ddi_l10n::set_language(lang));
    let (env, look) = env();
    let mut ui = ui_for(&look, size);
    ui.push(
        ResultsScreen::new(env.clone(), revealed(), ResultsActions::default())
            .with_room(room.clone(), stage.stage),
    );
    ui.handle(UiEvent::Resize {
        size: [size[0] as f32, size[1] as f32],
        ratio: 1.0,
    });
    let tag = format!("{name}-{}x{}-{lang}", size[0], size[1]);
    let (mut seen, mut frame) = (Vec::<String>::new(), 0);
    // 30 a second, seven and a half seconds: the reveal (about three
    // and a half) and the reorder (about two).
    for step in 0..450 {
        ui.update(1.0 / 60.0);
        let v = view(&env);
        if seen.last() != Some(&v.reorder) {
            seen.push(v.reorder.clone());
        }
        if step % 2 == 1 && every_frame() {
            pictures.shot(&mut ui, size, &format!("sr-{tag}-{frame:04}.ppm"));
            frame += 1;
        }
        // At rest half a second: the rest is the same.
        if v.reorder == "after" && seen.len() == 3 && !every_frame() && step % 30 == 0 {
            break;
        }
    }
    assert_eq!(seen, ["before", "moving", "after"], "{tag}");
    let v = view(&env);
    pictures.shot(&mut ui, size, &format!("stage-results-{tag}.png"));
    v
}

/// The cases the round's pictures show, each checked: a stage the player
/// goes up in, one they fall in, a match's first stage, its last, eight
/// players, a large room (its table scrolled: the lines sliding in and
/// out of the window at its edges), a phone held upright, Japanese; the
/// room's pop-up after it, still.
#[test]
fn a_stages_results_reveal_the_grade_then_move_the_standings() {
    let mut pictures = common::gpu::Pictures::new();
    let wide = [1280, 720];
    // Up: third before, first after.
    let r = room(3, 3);
    play(&r, &[1, 2, 0, 3]);
    let s = play(&r, &[0, 3, 2, 1]);
    let v = case(&mut pictures, "up", &r, &s, wide, "en");
    let me = v.rows.iter().position(|r| r.me).unwrap();
    assert_eq!(v.rows[me].icon.as_deref(), Some("up"));
    assert!(before_order(&v).iter().position(|&k| k == me) > Some(me));
    // Down: first before, falls.
    let r = room(3, 3);
    play(&r, &[0, 1, 2, 3]);
    let s = play(&r, &[1, 3, 2, 0]);
    let v = case(&mut pictures, "down", &r, &s, wide, "en");
    let me = v.rows.iter().position(|r| r.me).unwrap();
    assert_eq!(v.rows[me].icon.as_deref(), Some("down"));
    // The match's first stage: as seated, no moves.
    let r = room(3, 3);
    let s = play(&r, &[2, 0, 3, 1]);
    let v = case(&mut pictures, "first", &r, &s, wide, "en");
    assert!(v.rows.iter().all(|r| r.icon.is_none()));
    // The match's last stage: its result on top.
    let r = room(2, 3);
    play(&r, &[1, 0, 2, 3]);
    let s = play(&r, &[0, 2, 1, 3]);
    let v = case(&mut pictures, "last", &r, &s, wide, "en");
    assert!(!v.winners.is_empty() && !v.result.is_empty());
    // Eight players, in English and Japanese, and on a phone upright.
    let eight = || {
        let r = room(3, 7);
        play(&r, &[3, 1, 5, 0, 7, 2, 6, 4]);
        let s = play(&r, &[0, 3, 4, 2, 1, 7, 6, 5]);
        (r, s)
    };
    let (r, s) = eight();
    let v = case(&mut pictures, "eight", &r, &s, wide, "en");
    for name in ["up", "down", "same"] {
        assert!(v.rows.iter().any(|r| r.icon.as_deref() == Some(name)), "{name}");
    }
    let (r, s) = eight();
    case(&mut pictures, "eight", &r, &s, wide, "ja");
    let (r, s) = eight();
    case(&mut pictures, "eight", &r, &s, [390, 844], "en");
    // The room's pop-up after it, still: the same moves.
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        let (env, look) = env();
        let mut ui = ui_for(&look, wide);
        ui.push(StandingsDialog::new(env, r.clone(), Some(2)));
        ui.handle(UiEvent::Resize {
            size: [1280.0, 720.0],
            ratio: 1.0,
        });
        for _ in 0..30 {
            ui.update(1.0 / 60.0);
        }
        for k in 0..8 {
            assert!(ui.actor(&format!("Move{k}")).is_some(), "{lang}: {k}");
        }
        pictures.shot(&mut ui, wide, &format!("stage-results-popup-1280x720-{lang}.png"));
    }
    // A large room: 24 starters, the player in the middle.
    let r = room(3, 23);
    let mut first: Vec<usize> = (1..24).collect();
    first.insert(12, 0);
    play(&r, &first);
    let mut second: Vec<usize> = (1..24).rev().collect();
    second.insert(3, 0);
    let s = play(&r, &second);
    let v = case(&mut pictures, "large", &r, &s, wide, "en");
    assert_eq!(v.rows.len(), 24);
    assert!(ddi_l10n::set_language("en"));
}

/// Under reduced motion the grade keeps its waits (the maintainer,
/// 2026-12-14: "I think reduced motion should have the same waits, just
/// with a non-animated or less animated wheel"): a play's results and a
/// stage's, drawn at a few instants on a fixed clock (60 a second), the
/// window still: "?" through the laps and the climb's fastest steps
/// (about 1.0 s), B then A in place, dimmed (2.0 s, 2.4 s), A landing
/// (2.8 s, from 2.61 s, the lamp fading in), at rest (3.5 s); a stage's
/// standings the match before it until the grade lands, then the match
/// after it, never sliding (`stage-results-reduced-<case>-<t>.png`).
#[test]
fn under_reduced_motion_the_grade_keeps_its_waits() {
    let mut pictures = common::gpu::Pictures::new();
    let size = [1280, 720];
    assert!(ddi_l10n::set_language("en"));
    let wheel = |ui: &Ui| match ui.actor("WheelA0").map(|a| &a.kind) {
        Some(ddi_actor::Kind::Text(t)) => t.text().to_string(),
        _ => String::new(),
    };
    for case in ["play", "stage"] {
        let (env, look) = env();
        env.reduced_motion.set(true);
        let mut ui = ui_for(&look, size);
        let mut data = revealed();
        let room = (case == "stage").then(|| {
            let r = room(3, 3);
            play(&r, &[1, 2, 0, 3]);
            let s = play(&r, &[0, 3, 2, 1]);
            (r, s)
        });
        let screen = match &room {
            Some((r, s)) => ResultsScreen::new(env.clone(), data, ResultsActions::default())
                .with_room(r.clone(), s.stage),
            None => {
                data.kind = ResultsKind::Play;
                data.lamp = Some("FULL COMBO".into());
                data.next_grade = Some("S with 12 more".into());
                ResultsScreen::new(env.clone(), data, ResultsActions::default())
            }
        };
        ui.push(screen);
        ui.handle(UiEvent::Resize {
            size: [size[0] as f32, size[1] as f32],
            ratio: 1.0,
        });
        // Each instant (in frames): what the window says, revealing still.
        let instants = [
            (60, "?", true),
            (120, "B", true),
            (144, "A", true),
            (168, "A", true),
            (210, "", false),
        ];
        let mut frame = 0;
        for (at, word, revealing) in instants {
            while frame < at {
                ui.update(1.0 / 60.0);
                frame += 1;
            }
            assert_eq!(env.state.borrow().revealing, revealing, "{case} {at}");
            if revealing {
                assert_eq!(wheel(&ui), word, "{case} {at}");
            }
            if let Some(v) = env.state.borrow().stage.clone() {
                let want = if revealing { "before" } else { "after" };
                assert_eq!(v.reorder, want, "{case} {at}");
            }
            let t = format!("{:.1}", f64::from(at) / 60.0);
            pictures.shot(
                &mut ui,
                size,
                &format!("stage-results-reduced-{case}-{t}.png"),
            );
        }
    }
}
