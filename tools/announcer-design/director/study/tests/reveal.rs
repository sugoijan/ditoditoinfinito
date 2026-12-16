//! The study's restatement of the results' reveal (`src/reveal.rs`)
//! against the game's own: the theme's `Reveal.*` values read from
//! `infinito.toml`, the game's schedule run on them
//! (`ddi_ui::screens::results_reveal`), DDI's ladder from the engine's
//! grade table, and the constants around it. Fails where the game
//! changed and the study did not.

use ddi_director_study::reveal::{self, DDI, THEME};
use ddi_ui::screens::results_reveal::{RevealTiming, Schedule, lap_grades};
use std::path::Path;

/// The theme's `Reveal.*` metrics, by name.
fn theme_metrics() -> toml::Table {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../crates/theme/src/infinito.toml");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let doc: toml::Table = text.parse().unwrap();
    doc["metrics"].as_table().unwrap().clone()
}

fn metric(m: &toml::Table, name: &str) -> f64 {
    match &m[name] {
        toml::Value::Float(f) => *f,
        toml::Value::Integer(i) => *i as f64,
        v => panic!("{name}: {v:?}"),
    }
}

/// The game's timing as the theme gives it (`RevealTiming::from_env`'s
/// reading of the look).
fn game_timing() -> RevealTiming {
    let m = theme_metrics();
    let d = RevealTiming::default();
    RevealTiming {
        delay: metric(&m, "Reveal.Delay"),
        laps: metric(&m, "Reveal.Laps") as usize,
        lap_step: metric(&m, "Reveal.LapStep"),
        lap_grades: metric(&m, "Reveal.LapGrades") as usize,
        total: metric(&m, "Reveal.Total"),
        first: metric(&m, "Reveal.First"),
        last: metric(&m, "Reveal.Last"),
        breath: metric(&m, "Reveal.Breath"),
        breath_share: metric(&m, "Reveal.BreathShare"),
        creep: metric(&m, "Reveal.Creep"),
        roll: metric(&m, "Reveal.Roll"),
        land: metric(&m, "Reveal.Land"),
        count: metric(&m, "Reveal.Count"),
        say_after: metric(&m, "Reveal.SayAfter"),
        ..d
    }
}

#[test]
fn the_study_times_the_reveal_as_the_game_does() {
    let g = game_timing();
    // The theme's values, as the study states them.
    let t = THEME;
    assert_eq!(
        (t.delay, t.laps, t.lap_step, t.lap_grades, t.total),
        (g.delay, g.laps, g.lap_step, g.lap_grades, g.total)
    );
    assert_eq!(
        (t.first, t.last, t.land, t.count, t.say_after),
        (g.first, g.last, g.land, g.count, g.say_after)
    );
    // DDI's ladder, as the results build it from the engine's table.
    let table = ddi_engine::rules::presets::ddi().grades;
    let mut ladder: Vec<String> = table.tiers.iter().rev().map(|(n, _)| n.clone()).collect();
    ladder.extend(table.all_w2.iter().cloned());
    ladder.extend(table.all_w1.iter().cloned());
    ladder.push(ddi_engine::rules::ddi::ABSOLUTE_DITO.to_string());
    assert_eq!(ladder, DDI.map(String::from).to_vec());
    let lap = lap_grades(&ladder, g.lap_grades).len();
    assert_eq!(lap, reveal::lap_grades(&DDI, t.lap_grades));
    // Every grade: the same schedule, and its line told when the game's
    // frames say the reveal is done (within a millisecond of a frame).
    let shares: Vec<f64> = (0..ladder.len())
        .map(|i| i as f64 / ladder.len() as f64)
        .collect();
    for (earned, name) in DDI.iter().enumerate() {
        let game = Schedule::new(ladder.len(), earned, lap, g);
        let ours = reveal::schedule(&DDI, name).unwrap();
        assert_eq!(ours.stop(), game.stop(), "{name}");
        assert_eq!(ours.end(), game.end(), "{name}");
        let mut i = 0u32;
        let done = loop {
            let at = f64::from(i) / 1000.0;
            if game.at(at, &shares).done {
                break at;
            }
            i += 1;
            assert!(i < 20_000, "{name}: never done");
        };
        assert!(
            (done - ours.landed()).abs() <= 0.001 + 1e-9,
            "{name}: done at {done}, the study says {}",
            ours.landed()
        );
    }
    // The constants around it.
    assert_eq!(reveal::SETTLE as f32, ddi_ui::screens::results::SETTLE);
    assert_eq!(reveal::FAIL_HOLD, ddi_session::play::FAIL_HOLD);
}

/// The landing times by grade, printed for the report and the document
/// (`cargo test -p ddi-director-study --test reveal -- --nocapture`).
#[test]
fn the_landings_by_grade() {
    let all = reveal::ddi_landings();
    for (g, at) in &all {
        println!("{g}: {at:.3} s");
    }
    // A little over two seconds at the lowest, five at the best; SSS
    // lands with Absolute Dito (its stop is when the best would come:
    // the wheel falls back there, or rolls on).
    assert!(all[0].1 > 2.0 && all[0].1 < 2.6, "{all:?}");
    assert!((all[7].1 - 5.0).abs() < 0.05, "{all:?}");
    assert_eq!(all[6].1, all[7].1);
    assert!(all[..7].windows(2).all(|w| w[1].1 > w[0].1));
}

/// The stage's reorder as the study times its lines (decided 2026-12-16)
/// against the game's: the theme's `Standing.*` values, and when the
/// points come in and the rows begin to slide.
#[test]
fn the_study_times_a_stage_s_reorder_as_the_game_does() {
    use ddi_ui::screens::results_reorder::{Moment, ReorderTiming};
    let m = theme_metrics();
    let game = ReorderTiming {
        delay: metric(&m, "Standing.Delay"),
        award: metric(&m, "Standing.Award"),
        count: metric(&m, "Standing.Count"),
        pause: metric(&m, "Standing.Pause"),
        slide: metric(&m, "Standing.Slide"),
    };
    let s = reveal::STANDING;
    assert_eq!(
        (s.delay, s.award, s.count, s.pause, s.slide),
        (game.delay, game.award, game.count, game.pause, game.slide)
    );
    assert_eq!(s.rows(), game.slide_from());
    assert_eq!(s.rows() + s.slide, game.end());
    // The awards begin to come in at the points' time, and the rows to
    // move at the rows' time, not before.
    assert_eq!(Moment::at(s.points(), &game).awards, 0.0);
    assert!(Moment::at(s.points() + 0.01, &game).awards > 0.0);
    assert_eq!(Moment::at(s.rows(), &game).slide, 0.0);
    assert!(Moment::at(s.rows() + 0.01, &game).slide > 0.0);
}
