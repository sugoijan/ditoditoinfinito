//! The expectation by part against the teacher's simulation (round E3):
//! on three bundled charts, at two CPU levels, plays of the teacher's CPU
//! (its motor, `CpuPlay::FullV1` with the mine avoidance it reads, judged
//! by DDI Normal Practice with Boos off, as `teacher_v1` plays a level) at
//! fixed seeds, each judgment's points and most counted as the announcer's
//! evaluation counts them and placed in the trouble spots' parts as they
//! place a judgment (a tap at its note's time, a hold's end and a mine
//! where it was judged). Read over eight parts with judgments, as the
//! evaluation's trend is, the readout's expectation and the plays' mean
//! agree within [`WINDOW_RMSE`] points (root mean square over every
//! window) and [`WINDOW_MOST`] at any window; their whole songs within
//! [`WHOLE`]. With [`PLAYS`] plays a level the plays' mean is itself a
//! few tenths of a point off a window's expectation, and a seed range's
//! luck (a play's lean and form come from its seed alone) moves every
//! chart alike: three ranges tried gave whole songs 0.0 to 0.8 points
//! under the readout. Against thousands of plays the readout's own error
//! was a third of a point (plan `ddi-estimator`, round E2).

use ddi_chart::{Song, TICKS_PER_BEAT, Tick};
use ddi_engine::autoplay;
use ddi_engine::cpu::{CPU_LEVELS_V2, CpuPlay, MINE_RESPONSE_V0, Plan, Skills, Strength};
use ddi_engine::judge::{JudgeEvent, JudgeEventKind, JudgedNote};
use ddi_engine::player::{PlayOptions, Player};
use ddi_engine::rules::ScoreCtx;
use ddi_engine::rules::ddi::{self, DdiOptions, Difficulty};
use std::path::Path;

/// Plays a level.
const PLAYS: u64 = 400;
/// The first seed, a range of its own (the teacher's are 9,887e9 on).
const SEED: u64 = 33_000_000_000_000;
/// Points of accuracy, root mean square over the windows.
const WINDOW_RMSE: f64 = 1.0;
/// Points of accuracy at any one window.
const WINDOW_MOST: f64 = 2.5;
/// Points of accuracy over the whole song.
const WHOLE: f64 = 1.0;

fn player(song: &Song, index: usize) -> Player {
    Player::new(
        song,
        index,
        ddi::ruleset(&DdiOptions {
            difficulty: Difficulty::Normal,
            practice: true,
            boos: false,
        }),
        PlayOptions::default(),
    )
}

/// The trouble spots' parts' bounds (song µs), as `bundled_parts.rs`.
fn bounds(song: &Song, index: usize) -> Vec<i64> {
    let c = &song.charts[index];
    let timing = c.timing(song);
    let last = c
        .notes
        .iter()
        .map(|n| n.kind.hold_end().unwrap_or(n.tick).0.max(n.tick.0))
        .max()
        .unwrap_or(0);
    let step = 4 * TICKS_PER_BEAT;
    (1..)
        .map(|k| k * step)
        .take_while(|t| *t <= last + step)
        .map(|t| (timing.seconds_at(Tick(t)) * 1e6).round() as i64)
        .collect()
}

/// A judgment's DDI points and most, as the announcer's evaluation counts
/// them (`ddi_session::announcer::evaluation::points_of`, restated).
fn points_of(player: &Player, ev: &JudgeEvent) -> (i64, i64) {
    use ddi_engine::rules::ddi::{MOST_TAP_POINTS, UNIT_POINTS, hold_units, units_earned};
    let note = ev.note_index.and_then(|i| player.judge().note(i));
    let units = |n: &JudgedNote| hold_units(n.end_seconds - n.seconds);
    let points = |units: u32| {
        let ctx = ScoreCtx {
            units,
            ..ScoreCtx::default()
        };
        ddi::points_of(&ev.kind, &ctx)
    };
    match ev.kind {
        JudgeEventKind::Tap(j, _) => {
            let unheld = match note {
                Some(n) if j.is_miss() && n.note.kind.is_long() => {
                    UNIT_POINTS * i64::from(units(n))
                }
                _ => 0,
            };
            (points(0), MOST_TAP_POINTS + unheld)
        }
        JudgeEventKind::Held | JudgeEventKind::LetGo => {
            let Some(n) = note else {
                return (0, 0);
            };
            let all = units(n);
            let earned = match ev.kind {
                JudgeEventKind::LetGo => units_earned(n.seconds, n.end_seconds, Some(ev.song_time)),
                _ => all,
            };
            (points(earned), UNIT_POINTS * i64::from(all))
        }
        _ => (points(0), 0),
    }
}

/// The plays' summed points and most by part at `level` (0-based).
fn simulate(song: &Song, index: usize, level: usize, bounds: &[i64]) -> Vec<[i64; 2]> {
    let plan = Plan::automatic(song, index).unwrap();
    let template = player(song, index);
    let end = template.judge().last_end_seconds().unwrap();
    let mut parts = vec![[0i64; 2]; bounds.len().max(1)];
    for seed in SEED..SEED + PLAYS {
        let presses = plan
            .script_play(
                Strength::Absolute(CPU_LEVELS_V2.levels[level]),
                seed,
                Skills::default(),
                MINE_RESPONSE_V0.avoidance(level),
                CpuPlay::FullV1,
            )
            .unwrap();
        let mut edges = autoplay::edges(presses);
        edges.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| b.2.cmp(&a.2)));
        let mut p = player(song, index);
        p.start(0., 0.);
        let mut last = end;
        let mut events = Vec::new();
        for (time, lane, down) in edges {
            last = last.max(time);
            events.extend(p.input_at(lane, down, time));
        }
        events.extend(p.update_at(last + 2.));
        assert!(p.judge().all_resolved());
        for ev in &events {
            let (points, most) = points_of(&template, ev);
            let at = match ev.kind {
                JudgeEventKind::Tap(_, delta) => ev.song_time - delta,
                JudgeEventKind::Held | JudgeEventKind::LetGo | JudgeEventKind::HitMine => {
                    ev.song_time
                }
                _ => continue,
            };
            let part = &mut parts[ddi_rating::part_of(bounds, at)];
            part[0] += points;
            part[1] += most;
        }
    }
    parts
}

/// Accuracy over each window of eight parts with a most, ending at each
/// such part, the parts between counted too; and over the whole song.
fn windows(parts: &[[f64; 2]], nonempty: &[usize]) -> (Vec<f64>, f64) {
    let acc = |r: std::ops::RangeInclusive<usize>| {
        let (p, m) = parts[r]
            .iter()
            .fold((0., 0.), |(p, m), x| (p + x[0], m + x[1]));
        100. * p / m
    };
    let out = (0..nonempty.len())
        .map(|k| acc(nonempty[k.saturating_sub(7)]..=nonempty[k]))
        .collect();
    (out, acc(0..=parts.len() - 1))
}

#[test]
fn the_expectation_by_part_follows_the_teachers_plays() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let songs = ddi_library::bundled_charts::songs(&root).unwrap();
    let mut report = Vec::new();
    let mut wrong = Vec::new();
    for (id, index) in [("beatucada", 4), ("into-my-dream", 7), ("sweeteners", 6)] {
        let song = &songs.iter().find(|(i, _)| i == id).unwrap().1;
        let bounds = bounds(song, index);
        let expected = ddi_rating::expected_parts(song, index, &bounds).unwrap();
        for level in [4, 7] {
            let played = simulate(song, index, level, &bounds);
            let n = PLAYS as f64;
            let played: Vec<[f64; 2]> = played
                .iter()
                .map(|p| [p[0] as f64 / n, p[1] as f64 / n])
                .collect();
            let readout: Vec<[f64; 2]> = expected.levels[level]
                .iter()
                .map(|p| [p.points, p.most])
                .collect();
            let nonempty: Vec<usize> = (0..played.len()).filter(|&p| played[p][1] > 0.).collect();
            let (sim, sim_whole) = windows(&played, &nonempty);
            let (est, est_whole) = windows(&readout, &nonempty);
            let gaps: Vec<f64> = sim.iter().zip(&est).map(|(s, e)| e - s).collect();
            let rmse = (gaps.iter().map(|g| g * g).sum::<f64>() / gaps.len() as f64).sqrt();
            let most = gaps.iter().fold(0.0_f64, |m, g| m.max(g.abs()));
            let whole = est_whole - sim_whole;
            report.push(format!(
                "{id} {index} level {}: whole {sim_whole:.2} / {est_whole:.2}, windows {} rmse {rmse:.2} most {most:.2}",
                level + 1,
                gaps.len()
            ));
            if rmse > WINDOW_RMSE || most > WINDOW_MOST || whole.abs() > WHOLE {
                wrong.push(report.last().unwrap().clone());
            }
        }
    }
    println!("{}", report.join("\n"));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
