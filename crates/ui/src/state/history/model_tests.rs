//! The player model's tests (`player-model-v0`): pure, no clock; every
//! time is an argument.

use std::cell::OnceCell;
use std::collections::HashMap;

use ddi_engine::rules::presets;

use super::model::*;
use super::tests::{ddi_key, ddi_play, summary};
use super::*;

const DAY: f64 = 86_400_000.0;
/// Today, for the tests: a fixed time.
const NOW: f64 = 1_800_000_000_000.0;

thread_local! {
    static BASE: OnceCell<PlaySummary> = const { OnceCell::new() };
}

/// A DDI play of chart `chart` at `time` (days before [`NOW`]) at
/// `percent` (points of percent), failed or not, assisted or not.
fn ddi(chart: u128, days_ago: f64, percent: f64, failed: bool, assist: bool) -> PlaySummary {
    let mut s = BASE.with(|b| b.get_or_init(|| ddi_play(0.0, 0.5)).clone());
    s.chart.digest = ChartDigest(chart);
    s.time = NOW - days_ago * DAY;
    let w = s.worked.as_mut().unwrap();
    let points = (percent * 100.0).round() as i64;
    let view = ddi_engine::rules::ddi::DdiScoreView::of(points, 10_000, 0);
    w.score.percent = Some(view.fraction());
    w.score.ddi = Some(view);
    w.failed = failed;
    w.assist = assist;
    w.lamp = if failed { Lamp::Failed } else { Lamp::Clear };
    s.ended = if failed {
        Ending::Failed
    } else {
        Ending::Finished
    };
    s
}

fn history(plays: Vec<PlaySummary>) -> History {
    let mut h = History::default();
    for (n, p) in plays.into_iter().enumerate() {
        h.add(format!("{:015}-{n:04}", p.time as u64), p);
    }
    h
}

/// Charts `1..` at meter `level` each, from `meters`.
fn meters(meters: &HashMap<u128, f64>) -> impl Fn(ChartDigest) -> Scales + '_ {
    move |d| Scales {
        meter: meters.get(&d.0).copied(),
        ..Scales::default()
    }
}

fn key(chart: u128, assist: bool) -> BestKey {
    BestKey {
        digest: ChartDigest(chart),
        ruleset: ddi_key().best_key(),
        assist,
    }
}

fn at_meter(m: f64) -> Scales {
    Scales {
        meter: Some(m),
        ..Scales::default()
    }
}

/// A new player: nothing known, Unknown on every chart, nothing to chase.
#[test]
fn a_new_player_is_unknown_everywhere() {
    let model = PlayerModel::make(&History::default(), &|_| at_meter(5.0));
    assert_eq!(model, PlayerModel::default());
    for m in [1.0, 5.0, 12.0] {
        let (stretch, why) = model.stretch(&key(9, false), at_meter(m));
        assert_eq!(stretch, Stretch::Unknown, "{why}");
        let facts = model.facts(&key(9, false), at_meter(m));
        assert_eq!(facts.last_played, None);
        assert!(!facts.chasing(NOW));
    }
    assert_eq!(model.level(&ddi_key().best_key(), Scale::Meter), None);
}

/// Four charts on the meter are not enough; five place the lines where
/// the player's medians cross 90% and 75%, interpolated.
#[test]
fn five_charts_on_a_scale_place_the_lines() {
    // Meters 4 to 8: 97, 93, 87, 80, 70.
    let all = [
        (4.0, 97.0),
        (5.0, 93.0),
        (6.0, 87.0),
        (7.0, 80.0),
        (8.0, 70.0),
    ];
    let levels: HashMap<u128, f64> = all
        .iter()
        .enumerate()
        .map(|(i, (m, _))| (i as u128 + 1, *m))
        .collect();
    let plays = |n: usize| {
        history(
            all[..n]
                .iter()
                .enumerate()
                .map(|(i, (_, p))| ddi(i as u128 + 1, 10.0 - i as f64, *p, false, false))
                .collect(),
        )
    };
    let four = PlayerModel::make(&plays(4), &meters(&levels));
    assert_eq!(four.level(&ddi_key().best_key(), Scale::Meter), None);
    assert_eq!(
        four.stretch(&key(99, false), at_meter(6.0)).0,
        Stretch::Unknown
    );
    let five = PlayerModel::make(&plays(5), &meters(&levels));
    let level = *five.level(&ddi_key().best_key(), Scale::Meter).unwrap();
    assert_eq!(level.charts, 5);
    // 90% between 93 (5) and 87 (6): 5.5; 75% between 80 (7) and 70 (8).
    assert!((level.comfortable - 5.5).abs() < 1e-9, "{level:?}");
    assert!((level.hard - 7.5).abs() < 1e-9, "{level:?}");
    let stretch = |m: f64| five.stretch(&key(99, false), at_meter(m));
    assert_eq!(stretch(5.0).0, Stretch::Comfortable);
    assert_eq!(stretch(7.0).0, Stretch::Fair);
    assert_eq!(stretch(9.0).0, Stretch::AStretch);
    assert_eq!(stretch(10.0).0, Stretch::OutOfReach);
    // The model's words for it.
    let (s, why) = stretch(7.0);
    println!("{} because {why}", s.name());
    assert_eq!(
        why.to_string(),
        "on the meter: comfortable to 5.50, hard to 7.50 over 5 charts; the chart 7.00"
    );
}

/// A chart failed (its only play): Out of reach, whatever its level.
#[test]
fn a_chart_failed_is_out_of_reach() {
    let levels: HashMap<u128, f64> = (1..=6).map(|c| (c, 3.0)).collect();
    let mut plays: Vec<_> = (1..=5).map(|c| ddi(c, 5.0, 96.0, false, false)).collect();
    plays.push(ddi(6, 1.0, 40.0, true, false));
    let model = PlayerModel::make(&history(plays), &meters(&levels));
    let (s, why) = model.stretch(&key(6, false), at_meter(3.0));
    assert_eq!(s, Stretch::OutOfReach, "{why}");
    assert_eq!(
        why.to_string(),
        "its own last 1 plays, 1 failed, failed more often than finished"
    );
    // A failed play is a fail, never averaged in: one fail beside two
    // finished plays at 92% leaves it Comfortable.
    let model = PlayerModel::make(
        &history(vec![
            ddi(7, 3.0, 92.0, false, false),
            ddi(7, 2.0, 20.0, true, false),
            ddi(7, 1.0, 92.0, false, false),
        ]),
        &meters(&levels),
    );
    assert_eq!(
        model.stretch(&key(7, false), at_meter(3.0)).0,
        Stretch::Comfortable
    );
}

/// A chase: three plays in the last 30 days, the best not improved in the
/// last three, the next letter close (S at 89%, the best 87.5%).
#[test]
fn a_chase_is_three_recent_plays_with_no_improvement_and_a_close_letter() {
    let chase = |plays: Vec<PlaySummary>| {
        let model = PlayerModel::make(&history(plays), &|_| Scales::default());
        model.facts(&key(1, false), Scales::default())
    };
    let facts = chase(vec![
        ddi(1, 20.0, 87.5, false, false),
        ddi(1, 9.0, 85.0, false, false),
        ddi(1, 5.0, 86.0, false, false),
        ddi(1, 2.0, 80.0, false, true),
        ddi(1, 1.0, 87.0, false, false),
    ]);
    let c = facts.chase.unwrap();
    assert_eq!((c.plays, c.since_best, c.close), (4, 3, true), "{c:?}");
    assert!(facts.chasing(NOW));
    // The assisted play is another kind's, yet says the chart was played.
    assert_eq!(facts.last_played, Some(NOW - DAY));
    // Thirty days on, the third last play is too old.
    assert!(!facts.chasing(NOW + 26.0 * DAY));
    // Improved in the last three: no chase.
    let improved = chase(vec![
        ddi(1, 20.0, 80.0, false, false),
        ddi(1, 9.0, 85.0, false, false),
        ddi(1, 5.0, 87.5, false, false),
        ddi(1, 1.0, 86.0, false, false),
    ]);
    assert_eq!(improved.chase.unwrap().since_best, 1);
    assert!(!improved.chasing(NOW));
    // Far from the next letter (S at 89%, the best 80%), its stretch
    // Comfortable or Unknown: no chase.
    let far = chase(vec![
        ddi(1, 20.0, 80.0, false, false),
        ddi(1, 9.0, 78.0, false, false),
        ddi(1, 5.0, 77.0, false, false),
        ddi(1, 1.0, 79.0, false, false),
    ]);
    let c = far.chase.unwrap();
    assert!(!c.close && c.since_best == 3, "{c:?}");
    // Its own plays rate it Fair (a median of 78.5%): the chase is on.
    assert_eq!(far.stretch, Stretch::Fair);
    assert!(far.chasing(NOW));
    // At the top (SSS's 99% and up) there is no next letter by percent.
    let top = chase(vec![ddi(1, 3.0, 99.5, false, false)]);
    let model = PlayerModel::make(&history(vec![ddi(1, 3.0, 99.5, false, false)]), &|_| {
        Scales::default()
    });
    assert_eq!(model.key(&key(1, false)).unwrap().gap, None);
    assert!(!top.chasing(NOW));
}

/// An assisted play never places the unassisted key: neither its stats
/// nor the levels.
#[test]
fn an_assisted_play_never_places_the_unassisted_key() {
    let levels: HashMap<u128, f64> = (1..=6).map(|c| (c, c as f64)).collect();
    let plays: Vec<_> = (1..=6).map(|c| ddi(c, 1.0, 95.0, false, true)).collect();
    let model = PlayerModel::make(&history(plays), &meters(&levels));
    assert_eq!(model.level(&ddi_key().best_key(), Scale::Meter), None);
    assert!(model.key(&key(3, false)).is_none());
    assert_eq!(
        model.stretch(&key(3, false), at_meter(3.0)).0,
        Stretch::Unknown
    );
    assert!(model.facts(&key(3, false), at_meter(3.0)).chase.is_none());
    // Its own kind is placed by its own plays.
    assert_eq!(
        model.stretch(&key(3, true), at_meter(3.0)).0,
        Stretch::Comfortable
    );
    // An assisted chart with no plays is never placed by levels.
    let unassisted: Vec<_> = (1..=6).map(|c| ddi(c, 1.0, 95.0, false, false)).collect();
    let model = PlayerModel::make(&history(unassisted), &meters(&levels));
    assert!(model.level(&ddi_key().best_key(), Scale::Meter).is_some());
    let (s, why) = model.stretch(&key(9, true), at_meter(2.0));
    assert_eq!(s, Stretch::Unknown, "{why}");
}

/// Made twice from the same history, the model is the same; other rules
/// than DDI are never placed.
#[test]
fn the_model_made_twice_is_equal_and_other_rules_stay_unknown() {
    let levels: HashMap<u128, f64> = (1..=8).map(|c| (c, c as f64)).collect();
    let mut plays: Vec<_> = (1..=8)
        .map(|c| ddi(c, c as f64, 100.0 - 4.0 * c as f64, c == 8, false))
        .collect();
    let itg = presets::itg().key();
    let mut at_90 = summary(&itg, NOW - DAY, 0.9, Lamp::Clear);
    at_90.worked.as_mut().unwrap().score.grade_percent = None;
    let digest = at_90.chart.digest;
    plays.push(at_90);
    let h = history(plays);
    let a = PlayerModel::make(&h, &meters(&levels));
    let b = PlayerModel::make(&h, &meters(&levels));
    assert_eq!(a, b);
    assert_eq!(a.visited, 9);
    let itg_key = BestKey {
        digest,
        ruleset: itg.best_key(),
        assist: false,
    };
    let (s, why) = a.stretch(&itg_key, at_meter(5.0));
    assert_eq!((s, why), (Stretch::Unknown, Why::NotDdi));
    // ITG has letters: its best's gap is known.
    assert!(a.key(&itg_key).unwrap().gap.is_some());
}

/// The accuracy expected of a chart (round S5c, proposed): the median of
/// the finished ones among its last five plays of the kind, from two
/// finished; a fail never averaged in; an assisted play another kind's.
#[test]
fn the_expected_accuracy_is_the_median_of_the_last_finished_plays() {
    let expected = |plays: Vec<PlaySummary>, assist: bool| {
        PlayerModel::before(&history(plays), &key(1, assist), None).expected
    };
    assert_eq!(expected(vec![], false), None);
    // One finished play: none.
    assert_eq!(expected(vec![ddi(1, 3.0, 90.0, false, false)], false), None);
    // One finished and a fail: none still.
    assert_eq!(
        expected(
            vec![
                ddi(1, 3.0, 90.0, false, false),
                ddi(1, 2.0, 40.0, true, false)
            ],
            false
        ),
        None
    );
    // Two finished: their median.
    assert_eq!(
        expected(
            vec![
                ddi(1, 3.0, 90.0, false, false),
                ddi(1, 2.0, 40.0, true, false),
                ddi(1, 1.0, 94.0, false, false),
            ],
            false
        ),
        Some(92.0)
    );
    // The last five plays alone: the oldest of six is left out.
    let six: Vec<_> = [50.0, 91.0, 93.0, 95.0, 97.0, 99.0]
        .iter()
        .enumerate()
        .map(|(i, p)| ddi(1, 10.0 - i as f64, *p, false, false))
        .collect();
    assert_eq!(expected(six.clone(), false), Some(95.0));
    // Assisted plays are another kind's: none for them, and none of the
    // unassisted plays read for an assisted key.
    assert_eq!(expected(six.clone(), true), None);
    let mut mixed = six;
    mixed.extend([
        ddi(1, 0.5, 70.0, false, true),
        ddi(1, 0.4, 72.0, false, true),
    ]);
    assert_eq!(expected(mixed.clone(), false), Some(95.0));
    assert_eq!(expected(mixed, true), Some(71.0));
}

/// Before a play: the chart's own plays counted (one just kept too: a
/// quick restart's), the stretch from them, else from the levels of song
/// select's model where it made one, else Unknown.
#[test]
fn before_a_play_the_chart_s_plays_and_the_kept_levels_are_read() {
    let levels: HashMap<u128, f64> = (1..=6).map(|c| (c, c as f64)).collect();
    let mut plays: Vec<_> = (1..=5).map(|c| ddi(c, 5.0, 95.0, false, false)).collect();
    let made = Made {
        model: PlayerModel::make(&history(plays.clone()), &meters(&levels)),
        scales: levels
            .iter()
            .map(|(c, m)| (ChartDigest(*c), at_meter(*m)))
            .collect(),
    };
    // Chart 6 never played: Unknown alone, placed by the kept levels.
    let h = history(plays.clone());
    let alone = PlayerModel::before(&h, &key(6, false), None);
    assert_eq!(alone, Before::default());
    let placed = PlayerModel::before(&h, &key(6, false), Some(&made));
    assert_eq!(
        (placed.plays, placed.expected, placed.stretch),
        (0, None, Stretch::AStretch)
    );
    // Played twice since song select's model was made: read from the
    // history now, not from the kept model.
    plays.push(ddi(6, 0.2, 80.0, false, false));
    plays.push(ddi(6, 0.1, 84.0, false, false));
    let h = history(plays);
    let now = PlayerModel::before(&h, &key(6, false), Some(&made));
    assert_eq!(
        (now.plays, now.expected, now.stretch),
        (2, Some(82.0), Stretch::Fair)
    );
    // The same history, the same outlook.
    assert_eq!(now, PlayerModel::before(&h, &key(6, false), Some(&made)));
}

/// The kept model is song select's last, on this thread.
#[test]
fn song_select_s_model_is_kept_for_the_play() {
    let made = std::rc::Rc::new(Made::default());
    keep(made.clone());
    assert!(std::rc::Rc::ptr_eq(&kept().unwrap(), &made));
    let again = std::rc::Rc::new(Made::default());
    keep(again.clone());
    assert!(std::rc::Rc::ptr_eq(&kept().unwrap(), &again));
}

/// What a pass over a large history costs: every summary visited once,
/// counted (a bench that asserts nothing on time:
/// `cargo test -p ddi-ui --lib player_model_pass -- --ignored --nocapture`).
#[test]
#[ignore]
fn player_model_pass() {
    let charts = 2_000u128;
    let levels: HashMap<u128, f64> = (0..charts).map(|c| (c, (c % 15) as f64 + 1.0)).collect();
    let plays: Vec<_> = (0..20_000u32)
        .map(|n| {
            let c = u128::from(n) % charts;
            ddi(
                c,
                f64::from(n) / 100.0,
                60.0 + (n % 40) as f64,
                n % 17 == 0,
                n % 11 == 0,
            )
        })
        .collect();
    let h = history(plays);
    let start = std::time::Instant::now();
    let model = PlayerModel::make(&h, &meters(&levels));
    let took = start.elapsed();
    let facts = (0..charts)
        .map(|c| model.facts(&key(c, false), at_meter(7.0)))
        .filter(|f| f.stretch != Stretch::Unknown)
        .count();
    println!(
        "{} summaries visited, {} charts read, {facts} placed: {took:?}",
        model.visited, charts
    );
    // Before a play (round S5c): one pass over the summaries, those of
    // the chart's content read.
    let made = Made {
        model,
        scales: HashMap::new(),
    };
    let start = std::time::Instant::now();
    let before = PlayerModel::before(&h, &key(7, false), Some(&made));
    let took = start.elapsed();
    println!(
        "before a play: {} summaries visited, {} plays of the chart: {took:?}",
        h.iter().count(),
        before.plays
    );
}

/// The experimental remarks' usual (round E5b, proposed): the median of
/// the last five finished plays of the chart at the same rules, assist,
/// rate and turn, from two; a fail, another rate or turn, an assisted
/// play and a summary kept without its options not among them.
#[test]
fn the_remarks_usual_is_the_median_of_the_last_five_finished_of_the_kind() {
    use ddi_engine::transform::Turn;
    let with = |mut s: PlaySummary, rate: f64, turn: Turn| {
        let mut o = PlayOptions::default();
        o.clock.rate = rate;
        o.transform.turn = turn;
        s.options = Some(o);
        s
    };
    let plain = |days: f64, percent: f64| with(ddi(1, days, percent, false, false), 1.0, Turn::Off);
    let usual =
        |plays: Vec<PlaySummary>| usual_before(&history(plays), &key(1, false), 1.0, Turn::Off);
    assert_eq!(usual(vec![]), Usual::default());
    // One: none, one counted.
    assert_eq!(
        usual(vec![plain(9.0, 90.0)]),
        Usual {
            usual: None,
            finished: 1
        }
    );
    // Two: their median.
    let u = usual(vec![plain(9.0, 90.0), plain(8.0, 80.0)]);
    assert_eq!(u.finished, 2);
    assert!((u.usual.unwrap() - 0.85).abs() < 1e-9, "{u:?}");
    // Seven: the newest five's median (80, 81, 82, 83, 84 -> 82), the
    // others' (10, 20) left out; a fail, another rate, a mirror, an
    // assisted play and one kept without options not counted.
    let mut plays: Vec<PlaySummary> = vec![plain(20.0, 10.0), plain(19.0, 20.0)];
    for (i, p) in [80.0, 81.0, 82.0, 83.0, 84.0].into_iter().enumerate() {
        plays.push(plain(10.0 - i as f64, p));
    }
    plays.push(with(ddi(1, 1.0, 40.0, true, false), 1.0, Turn::Off));
    plays.push(with(ddi(1, 1.0, 99.0, false, false), 1.5, Turn::Off));
    plays.push(with(ddi(1, 1.0, 99.0, false, false), 1.0, Turn::Mirror));
    plays.push(with(ddi(1, 1.0, 99.0, false, true), 1.0, Turn::Off));
    plays.push(ddi(1, 1.0, 99.0, false, false));
    let u = usual(plays);
    assert_eq!(u.finished, 7);
    assert!((u.usual.unwrap() - 0.82).abs() < 1e-9, "{u:?}");
}
