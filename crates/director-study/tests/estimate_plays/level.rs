//! Opt-in study, round C2 (2026-12-21): a player placed on the estimate's
//! ten-level scale from their kept plays, how steady that level is, and
//! whether it predicts a first play of a chart (where the remarks have no
//! usual and fall back to fixed bands).
//!
//! `DDI_ESTIMATE_PLAYS=<the desktop's plays/ folder>
//! DDI_ESTIMATE_SONGS=<songs folders, ':' between> cargo test --release
//! -p ddi-director-study --test estimate_plays -- --ignored --nocapture
//! estimate_plays_level` takes the plays round E1's study takes (its
//! `take`: the same left-out reasons), places each on its chart's curve as
//! that study does (`placement`: a play under level 1's expectation is
//! placed at 1, one over level 10's at 10, and both are counted), and goes
//! through them in the order played, by each play's own time. It prints
//! aggregates only, none of fewer than six plays ([`AT_LEAST_PLAYS`] says
//! why six; a smaller group has a dash and its count, and so has the
//! smallest other one where the whole less the others would give its
//! numbers back, [`printed`]): no song, no path, no date, and nothing said
//! to be one play's own number.
//! `DDI_ESTIMATE_LEVEL_OUT=<file>` writes them as TSV (section, group,
//! measure, value). Without `DDI_ESTIMATE_PLAYS` it does nothing.
//!
//! Its own tests, over made-up CPU plays, are ignored like the tool (they
//! assert a study's outcome, nothing the game reads): `cargo test
//! -p ddi-director-study --test estimate_plays -- --ignored level::`.
//!
//! What it reports:
//!
//! - how placements spread: over every play; by the whole level song
//!   select shows for the chart (the estimate's where it qualifies, else
//!   the chart's meter); by the chart's strongest numeric spoke at that
//!   level and by its notes; by a play's place among its chart's plays,
//!   and how far a chart's placement rises from its first play to its
//!   second, third and fifth;
//! - running levels ([`RUNS`], each PROPOSED), each a function of the
//!   placements before a play alone, made from [`FROM`] of them: how each
//!   moves over the history (where it starts and ends, its range, its
//!   largest jump from one play to the next, and after how many plays it
//!   stays within [`SETTLED`] of its value at the end);
//! - for every first play of a chart with every running level made, the
//!   accuracy each expects (the chart's curve read at it) against the
//!   accuracy played, beside two plain baselines (the history's mean
//!   accuracy so far; the chart's level-5 expectation); the same on plays
//!   with a usual (the median of the chart's last five earlier plays, from
//!   two, as the remarks take it), beside that usual;
//! - what a remark would do with a running level's expectation where there
//!   is no usual: first and second plays of a chart within three points of
//!   it, under by more, over by more (the remarks' study's cut).
//!
//! Here, a module of round E1's study's file, so that a play is read,
//! taken, judged and placed by that file's own code and not a copy, and
//! its tests' made-up plays are kept as there.

use super::*;

/// The fewest earlier placements a running level is made from (PROPOSED).
const FROM: usize = 5;

/// How near its value at the end of the history a running level counts as
/// settled (levels).
const SETTLED: f64 = 0.5;

/// The whole level song select shows for a chart.
const SHOWN_BANDS: [(&str, f64); 4] = [
    ("shown up to 3", 3.5),
    ("shown 4 to 6", 6.5),
    ("shown 7 to 8", 8.5),
    ("shown 9 and up", f64::INFINITY),
];

/// A play's place among its chart's plays.
const ORDINALS: [&str; 7] = [
    "1st",
    "2nd",
    "3rd",
    "4th",
    "5th",
    "6th to 10th",
    "11th or later",
];

/// A chart's placement from its first play to its (k + 1)th.
const RISES: [(&str, usize); 3] = [("second", 1), ("third", 2), ("fifth", 4)];

/// A running level: from the placements before a play alone.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Run {
    /// The median of the last `n` placements; of a chart's first plays
    /// alone where `firsts` (to leave a chart's learning out).
    Last { n: usize, firsts: bool },
    /// Every earlier placement's mean, weighed by `2^(-age / half_life)`,
    /// the age in plays (the latest 0).
    Weighted { half_life: f64 },
}

/// The running levels compared, by name (each PROPOSED).
const RUNS: [(&str, Run); 7] = [
    (
        "median of the last 10",
        Run::Last {
            n: 10,
            firsts: false,
        },
    ),
    (
        "median of the last 20",
        Run::Last {
            n: 20,
            firsts: false,
        },
    ),
    (
        "median of the last 50",
        Run::Last {
            n: 50,
            firsts: false,
        },
    ),
    (
        "first plays: median of the last 10",
        Run::Last {
            n: 10,
            firsts: true,
        },
    ),
    (
        "first plays: median of the last 20",
        Run::Last {
            n: 20,
            firsts: true,
        },
    ),
    (
        "first plays: median of the last 50",
        Run::Last {
            n: 50,
            firsts: true,
        },
    ),
    (
        "weighted, half-life 10 plays",
        Run::Weighted { half_life: 10.0 },
    ),
];

/// What predicts a play beside the running levels.
const BASELINES: [&str; 2] = [
    "the history's mean accuracy so far",
    "the chart's level-5 expectation",
];

/// What predicts a play with a usual before the others.
const USUAL: &str = "the usual (the median of the chart's last five)";

/// `run`'s level from the placements before a play, `all` and those of
/// first plays of a chart, `firsts` (oldest first); none from fewer than
/// [`FROM`].
fn running(run: Run, all: &[f64], firsts: &[f64]) -> Option<f64> {
    match run {
        Run::Last { n, firsts: only } => {
            let v = if only { firsts } else { all };
            ddi_rating::level_of_last(v, n, FROM)
        }
        Run::Weighted { half_life } => (all.len() >= FROM).then(|| {
            let last = all.len() - 1;
            let (mut sum, mut weight) = (0.0, 0.0);
            for (i, x) in all.iter().enumerate() {
                let w = 0.5f64.powf((last - i) as f64 / half_life);
                sum += w * x;
                weight += w;
            }
            sum / weight
        }),
    }
}

/// A taken play as this study reads it, in the order played.
struct Played {
    /// DDI Normal accuracy (points) and placement.
    accuracy: f64,
    level: f64,
    censored: i8,
    /// Earlier plays of its chart.
    earlier: usize,
    shown: &'static str,
    kind: &'static str,
    notes: &'static str,
    /// Each run's level before it.
    before: [Option<f64>; RUNS.len()],
    /// The accuracy each run expects, then each baseline.
    expected: [Option<f64>; RUNS.len() + BASELINES.len()],
    /// The usual before it (points).
    usual: Option<f64>,
}

impl Played {
    fn every_run(&self) -> bool {
        self.before.iter().all(Option::is_some)
    }
}

/// How a group's placements spread.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spread {
    n: usize,
    below: usize,
    above: usize,
    median: f64,
    q1: f64,
    q3: f64,
    p10: f64,
    p90: f64,
}

fn spread<'a>(plays: impl Iterator<Item = &'a Played>) -> Spread {
    let plays: Vec<&Played> = plays.collect();
    let v: Vec<f64> = plays.iter().map(|p| p.level).collect();
    Spread {
        n: v.len(),
        below: plays.iter().filter(|p| p.censored < 0).count(),
        above: plays.iter().filter(|p| p.censored > 0).count(),
        median: median(&v),
        q1: quantile(&v, 0.25),
        q3: quantile(&v, 0.75),
        p10: quantile(&v, 0.1),
        p90: quantile(&v, 0.9),
    }
}

/// A prediction's errors (accuracy played minus expected, points): count,
/// mean, mean absolute, and the absolute errors' 10th, 50th and 90th
/// percentiles.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fit {
    n: usize,
    bias: f64,
    mae: f64,
    p10: f64,
    p50: f64,
    p90: f64,
}

fn fit(e: &[f64]) -> Fit {
    let x = errors(e);
    let a: Vec<f64> = e.iter().map(|v| v.abs()).collect();
    Fit {
        n: x.n,
        bias: x.bias,
        mae: x.mae,
        p10: quantile(&a, 0.1),
        p50: quantile(&a, 0.5),
        p90: quantile(&a, 0.9),
    }
}

/// Plays under their expectation by more than the remarks' cut, about it,
/// over it by more.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Split {
    n: usize,
    under: usize,
    about: usize,
    over: usize,
}

fn split(pairs: impl Iterator<Item = (f64, f64)>) -> Split {
    let cut = ABOUT * 100.0;
    let mut s = Split::default();
    for (played, expected) in pairs {
        s.n += 1;
        if played < expected - cut {
            s.under += 1;
        } else if played > expected + cut {
            s.over += 1;
        } else {
            s.about += 1;
        }
    }
    s
}

/// How a running level moved over the history.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Moves {
    /// Plays it was made before; the first of them (1-based).
    plays: usize,
    from_play: usize,
    /// The placements its value after the whole history has behind it.
    made_of: usize,
    /// Its first value of [`AT_LEAST_PLAYS`] placements (its range and its
    /// jumps are from there on too), and its value after the whole history.
    start: f64,
    end: f64,
    low: f64,
    high: f64,
    /// The largest change from one play to the next.
    jump: f64,
    /// After this many plays it stays within [`SETTLED`] of its end.
    settled_after: usize,
}

/// `values`: before each play, the level and the placements behind it.
fn moves(values: &[Option<(f64, usize)>], end: Option<(f64, usize)>) -> Moves {
    let defined: Vec<(usize, f64)> = values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|(v, _)| (i, v)))
        .collect();
    let (Some((end, made_of)), Some(&(first, _))) = (end, defined.first()) else {
        return Moves::default();
    };
    let path: Vec<f64> = values
        .iter()
        .flatten()
        .filter(|(_, of)| enough(*of))
        .map(|(v, _)| *v)
        .chain([end])
        .collect();
    let off = defined
        .iter()
        .rev()
        .find(|(_, v)| (v - end).abs() > SETTLED)
        .map_or(first, |(i, _)| i + 1);
    Moves {
        plays: defined.len(),
        from_play: first + 1,
        made_of,
        start: path[0],
        end,
        low: path.iter().copied().fold(f64::INFINITY, f64::min),
        high: path.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        jump: path
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max),
        settled_after: off,
    }
}

/// A chart's placement from its first play to a later one.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Rise {
    n: usize,
    mean: f64,
    median: f64,
}

/// What the study computes (the aggregates it prints).
#[derive(Debug, Default)]
struct Level {
    files: usize,
    taken: usize,
    charts: usize,
    left_out: BTreeMap<&'static str, usize>,
    all: Spread,
    by_shown: Vec<(&'static str, Spread)>,
    by_kind: BTreeMap<&'static str, Spread>,
    by_notes: Vec<(&'static str, Spread)>,
    by_ordinal: Vec<(&'static str, Spread)>,
    rises: Vec<(&'static str, Rise)>,
    /// A run's moves, in [`RUNS`]' order.
    moves: Vec<Moves>,
    /// First plays: each run's errors, then each baseline's; and by the
    /// level shown.
    firsts: Vec<Fit>,
    firsts_by_shown: Vec<(&'static str, Vec<Fit>)>,
    /// Plays with a usual: the usual's errors, then as `firsts`.
    repeats: Vec<Fit>,
    /// Each run's expectation against first plays and second plays.
    remarks: Vec<(Split, Split)>,
    /// Plays with a usual against it.
    usual_split: Split,
}

/// The predictors of a first play, by name: the runs, then the baselines.
fn predictors() -> Vec<&'static str> {
    RUNS.iter().map(|r| r.0).chain(BASELINES).collect()
}

/// The study over the plays in `plays` and the songs in `songs`.
fn level_study(plays: &Path, songs: &[PathBuf]) -> Level {
    let t = take(plays, songs);
    let mut s = Level {
        files: t.counts.files,
        taken: t.taken.len(),
        charts: t.charts.len(),
        left_out: t.counts.left_out.clone(),
        ..Default::default()
    };
    // In the order played; plays of the same time in the order read.
    let mut order: Vec<&Taken> = t.taken.iter().collect();
    order.sort_by(|a, b| a.time.total_cmp(&b.time));
    let (mut all, mut firsts, mut so_far) = (Vec::new(), Vec::new(), Vec::new());
    // Each chart's plays so far: (accuracy, placement).
    let mut of_chart: Vec<Vec<(f64, f64)>> = vec![Vec::new(); t.charts.len()];
    let mut played: Vec<Played> = Vec::new();
    for p in order {
        let f = t.facts_of(p.chart);
        let earlier = &of_chart[p.chart];
        let before = RUNS.map(|(_, r)| running(r, &all, &firsts));
        let mut expected = [None; RUNS.len() + BASELINES.len()];
        for (e, b) in expected.iter_mut().zip(before) {
            *e = b.map(|l| at_level(&f.curve, l));
        }
        expected[RUNS.len()] =
            (!so_far.is_empty()).then(|| so_far.iter().sum::<f64>() / so_far.len() as f64);
        expected[RUNS.len() + 1] = Some(at_level(&f.curve, 5.0));
        let own: Vec<f64> = earlier.iter().map(|e| e.0).collect();
        played.push(Played {
            accuracy: p.accuracy,
            level: p.level,
            censored: p.censored,
            earlier: earlier.len(),
            shown: band(f64::from(f.shown), &SHOWN_BANDS),
            kind: f.kind,
            notes: band(f.notes, &NOTE_BANDS),
            before,
            expected,
            usual: ddi_director_study::expect::usual_of_last(&own, 5),
        });
        if earlier.is_empty() {
            firsts.push(p.level);
        }
        all.push(p.level);
        so_far.push(p.accuracy);
        of_chart[p.chart].push((p.accuracy, p.level));
    }
    let end = RUNS.map(|(_, r)| running(r, &all, &firsts));

    // How placements spread.
    s.all = spread(played.iter());
    for (b, _) in SHOWN_BANDS {
        s.by_shown
            .push((b, spread(played.iter().filter(|p| p.shown == b))));
    }
    for p in &played {
        s.by_kind.entry(p.kind).or_default();
    }
    for (k, v) in s.by_kind.iter_mut() {
        *v = spread(played.iter().filter(|p| p.kind == *k));
    }
    for (b, _) in NOTE_BANDS {
        let sp = spread(played.iter().filter(|p| p.notes == b));
        if sp.n > 0 {
            s.by_notes.push((b, sp));
        }
    }
    let ordinal = |earlier: usize| match earlier {
        0..=4 => ORDINALS[earlier],
        5..=9 => ORDINALS[5],
        _ => ORDINALS[6],
    };
    for o in ORDINALS {
        s.by_ordinal
            .push((o, spread(played.iter().filter(|p| ordinal(p.earlier) == o))));
    }
    for (label, k) in RISES {
        let rises: Vec<f64> = of_chart
            .iter()
            .filter(|v| v.len() > k)
            .map(|v| v[k].1 - v[0].1)
            .collect();
        let n = rises.len();
        s.rises.push((
            label,
            Rise {
                n,
                mean: rises.iter().sum::<f64>() / n.max(1) as f64,
                median: median(&rises),
            },
        ));
    }

    // How the running levels move.
    for (r, (_, run)) in RUNS.iter().enumerate() {
        let firsts_alone = matches!(run, Run::Last { firsts: true, .. });
        let mut of = 0;
        let mut values = Vec::new();
        for p in &played {
            values.push(p.before[r].map(|v| (v, of)));
            of += usize::from(!firsts_alone || p.earlier == 0);
        }
        s.moves.push(moves(&values, end[r].map(|v| (v, of))));
    }

    // Does it predict a first play?
    let errs = |plays: &[&Played], j: usize| -> Fit {
        let e: Vec<f64> = plays
            .iter()
            .filter_map(|p| p.expected[j].map(|x| p.accuracy - x))
            .collect();
        fit(&e)
    };
    let first: Vec<&Played> = played
        .iter()
        .filter(|p| p.earlier == 0 && p.every_run())
        .collect();
    let n_predictors = RUNS.len() + BASELINES.len();
    s.firsts = (0..n_predictors).map(|j| errs(&first, j)).collect();
    for (b, _) in SHOWN_BANDS {
        let in_band: Vec<&Played> = first.iter().copied().filter(|p| p.shown == b).collect();
        s.firsts_by_shown
            .push((b, (0..n_predictors).map(|j| errs(&in_band, j)).collect()));
    }
    let repeat: Vec<&Played> = played
        .iter()
        .filter(|p| p.usual.is_some() && p.every_run())
        .collect();
    let usual: Vec<f64> = repeat
        .iter()
        .map(|p| p.accuracy - p.usual.unwrap())
        .collect();
    s.repeats.push(fit(&usual));
    s.repeats
        .extend((0..n_predictors).map(|j| errs(&repeat, j)));

    // What a remark would do with a running level where there is no usual.
    let second: Vec<&Played> = played
        .iter()
        .filter(|p| p.earlier == 1 && p.every_run())
        .collect();
    for r in 0..RUNS.len() {
        let pairs = |v: &[&Played]| {
            v.iter()
                .map(|p| (p.accuracy, p.expected[r].unwrap()))
                .collect::<Vec<_>>()
        };
        s.remarks.push((
            split(pairs(&first).into_iter()),
            split(pairs(&second).into_iter()),
        ));
    }
    s.usual_split = split(repeat.iter().map(|p| (p.accuracy, p.usual.unwrap())));
    s
}

/// The printout and its TSV (section, group, measure, value).
fn level_report(s: &Level) -> (String, String) {
    let mut out = String::new();
    let mut tsv = String::from("section\tgroup\tmeasure\tvalue\n");
    let mut row = |sec: &str, g: &str, m: &str, v: String| {
        let _ = writeln!(tsv, "{sec}\t{g}\t{m}\t{v}");
    };
    let _ = writeln!(
        out,
        "== a player's level on the DDI estimate's scale ({}, {}) from kept plays, judged under DDI Normal, in the order played",
        ddi_rating::ESTIMATOR,
        ddi_rating::SCALE
    );
    let taking = (s.files, s.taken, Some(s.charts));
    report_head(&mut out, &mut row, taking, &by_reason(&s.left_out));

    // Placements.
    let _ = writeln!(
        out,
        "placement (the CPU level whose expected accuracy on the chart's curve is the play's; a play under level 1's expectation placed at 1, over level 10's at 10, counted):"
    );
    let mut spread_line = |sec: &str, g: &str, x: &Spread, printed: bool| -> String {
        row(sec, g, "plays", x.n.to_string());
        if !printed {
            return withheld(x.n, "plays");
        }
        row(sec, g, "below level 1", x.below.to_string());
        row(sec, g, "above level 10", x.above.to_string());
        for (m, v) in [
            ("median", x.median),
            ("quartile 1", x.q1),
            ("quartile 3", x.q3),
            ("percentile 10", x.p10),
            ("percentile 90", x.p90),
        ] {
            row(sec, g, m, format!("{v:.3}"));
        }
        format!(
            "{} plays, under level 1 {}, over level 10 {}; median {:.2}, quartiles {:.2} / {:.2}, 10th / 90th percentiles {:.2} / {:.2}",
            x.n, x.below, x.above, x.median, x.q1, x.q3, x.p10, x.p90
        )
    };
    let all = spread_line("placement", "all", &s.all, enough(s.all.n));
    let _ = writeln!(out, "  all: {all}");
    let groups = [
        (
            "by the whole level song select shows (the estimate's where it qualifies, else the chart's meter)",
            "by level shown",
            s.by_shown.clone(),
        ),
        (
            "by the chart's strongest numeric spoke at its level",
            "by strongest spoke",
            s.by_kind.iter().map(|(k, v)| (*k, *v)).collect::<Vec<_>>(),
        ),
        (
            "by the chart's source notes",
            "by notes",
            s.by_notes.clone(),
        ),
        (
            "by the play's place among its chart's plays",
            "by place among the chart's plays",
            s.by_ordinal.clone(),
        ),
    ];
    for (title, sec, list) in &groups {
        let _ = writeln!(out, "  {title}:");
        let counts: Vec<usize> = list.iter().map(|(_, x)| x.n).collect();
        for ((g, x), printed) in list.iter().zip(printed(&counts)) {
            let _ = writeln!(out, "    {g}: {}", spread_line(sec, g, x, printed));
        }
    }
    let rises: Vec<String> = s
        .rises
        .iter()
        .map(|(label, r)| {
            row("rise", label, "charts", r.n.to_string());
            if !enough(r.n) {
                return format!("to its {label} {}", withheld(r.n, "charts"));
            }
            row("rise", label, "mean", format!("{:.3}", r.mean));
            row("rise", label, "median", format!("{:.3}", r.median));
            format!(
                "to its {label} {} charts, mean {:+.2}, median {:+.2}",
                r.n, r.mean, r.median
            )
        })
        .collect();
    let _ = writeln!(
        out,
        "  a chart's placement from its first play (levels, over the charts played that often): {}",
        rises.join("; ")
    );

    // Running levels.
    let _ = writeln!(
        out,
        "running levels (each from the placements before a play alone, from {FROM} of them; its values from {AT_LEAST_PLAYS} on; settled: within {SETTLED} of its value after the whole history):"
    );
    for ((name, _), m) in RUNS.iter().zip(&s.moves) {
        row("running level", name, "plays", m.plays.to_string());
        let least = m.plays.min(m.made_of);
        if !enough(least) {
            let _ = writeln!(out, "  {name}: {}", withheld(least, "plays"));
            continue;
        }
        for (k, v) in [
            ("from play", m.from_play as f64),
            ("start", m.start),
            ("end", m.end),
            ("low", m.low),
            ("high", m.high),
            ("largest jump", m.jump),
            ("settled after plays", m.settled_after as f64),
        ] {
            row("running level", name, k, format!("{v:.3}"));
        }
        let _ = writeln!(
            out,
            "  {name}: made before {} plays from play {}; at first {:.2}, at the end {:.2}, range {:.2} to {:.2}, largest jump between consecutive plays {:.2}; settled after {} of {} plays",
            m.plays, m.from_play, m.start, m.end, m.low, m.high, m.jump, m.settled_after, s.taken
        );
    }

    // Predictions.
    let names = predictors();
    let mut fit_line = |sec: &str, g: &str, x: &Fit, printed: bool| -> String {
        row(sec, g, "n", x.n.to_string());
        if !printed {
            return withheld(x.n, "plays");
        }
        for (m, v) in [
            ("mean error", x.bias),
            ("MAE", x.mae),
            ("abs error p10", x.p10),
            ("abs error p50", x.p50),
            ("abs error p90", x.p90),
        ] {
            row(sec, g, m, format!("{v:.3}"));
        }
        format!(
            "n {}, mean error {:+.2}, MAE {:.2}, |error| 10th / 50th / 90th percentiles {:.2} / {:.2} / {:.2}",
            x.n, x.bias, x.mae, x.p10, x.p50, x.p90
        )
    };
    let _ = writeln!(
        out,
        "first plays of a chart with every running level made (accuracy played minus expected, points):"
    );
    for (name, x) in names.iter().zip(&s.firsts) {
        let line = fit_line("first plays", name, x, enough(x.n));
        let _ = writeln!(out, "  {name}: {line}");
    }
    let _ = writeln!(out, "  by the whole level song select shows:");
    // Of each predictor, the levels shown whose numbers are printed.
    let by_shown: Vec<Vec<bool>> = (0..names.len())
        .map(|j| {
            let fits = s.firsts_by_shown.iter().map(|(_, fits)| fits[j].n);
            printed(&fits.collect::<Vec<_>>())
        })
        .collect();
    for (i, (b, fits)) in s.firsts_by_shown.iter().enumerate() {
        let _ = writeln!(out, "    {b}:");
        for ((name, x), printed) in names.iter().zip(fits).zip(&by_shown) {
            let g = format!("{b}: {name}");
            let line = fit_line("first plays", &g, x, printed[i]);
            let _ = writeln!(out, "      {name}: {line}");
        }
    }
    let _ = writeln!(
        out,
        "plays with a usual (two or more earlier plays of the chart) and every running level made:"
    );
    for (name, x) in std::iter::once(&USUAL).chain(&names).zip(&s.repeats) {
        let line = fit_line("plays with a usual", name, x, enough(x.n));
        let _ = writeln!(out, "  {name}: {line}");
    }

    // Remarks.
    let _ = writeln!(
        out,
        "a running level's expectation in place of no usual, cut {} points (plays under it by more / about / over it by more):",
        ABOUT * 100.0
    );
    let mut split_text = |g: &str, plays: &str, x: &Split| -> String {
        row("remark", g, &format!("{plays}: plays"), x.n.to_string());
        if !enough(x.n) {
            return format!("{plays} {}", withheld(x.n, "plays"));
        }
        for (m, v) in [("under", x.under), ("about", x.about), ("over", x.over)] {
            row("remark", g, &format!("{plays}: {m}"), v.to_string());
        }
        format!("{plays} {}: {} / {} / {}", x.n, x.under, x.about, x.over)
    };
    for ((name, _), (a, b)) in RUNS.iter().zip(&s.remarks) {
        let a = split_text(name, "first plays", a);
        let b = split_text(name, "second plays", b);
        let _ = writeln!(out, "  {name}: {a}; {b}");
    }
    let u = split_text(USUAL, "plays with a usual", &s.usual_split);
    let _ = writeln!(out, "  for comparison, {USUAL}: {u}");
    (out, tsv)
}

/// The tool's study: its printout and its TSV.
fn level_tool(plays: &Path, songs: &[PathBuf]) -> (String, String) {
    level_report(&level_study(plays, songs))
}

#[test]
#[ignore = "a study: a player's level on the estimate's scale from a person's kept plays"]
fn estimate_plays_level() {
    run_tool("DDI_ESTIMATE_LEVEL_OUT", level_tool);
}

/// CPU plays kept in a new folder under the tests' own: on each chart of
/// `charts` in turn, a play at the CPU level (0 to 9) given, a minute
/// apart, in the order listed.
fn keep_sequence(
    name: &str,
    charts: &[(String, Song, usize)],
    plays: &[(usize, usize)],
) -> PathBuf {
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let rules = target_key();
    for (k, &(c, level)) in plays.iter().enumerate() {
        let (id, song, index) = &charts[c];
        keep_cpu_play(
            &dir,
            id,
            song,
            *index,
            level,
            // A seed of its own a play.
            k as u64 + 1,
            &rules,
            PlayOptions::default(),
            Ending::Finished,
            false,
            1_700_000_000_000.0 + 60_000.0 * k as f64,
        );
    }
    dir
}

/// A steady player: a CPU at level 6 on every bundled chart in turn,
/// three times over. The plays are placed at about level 6 (the seeds'
/// luck against the curve's, round E1, places them a little higher), every
/// running level ends there, and the running levels predict the first
/// plays better than the plain baselines do.
#[test]
#[ignore = "a study: asserts where a steady CPU player's level comes out"]
fn a_steady_cpu_player_is_placed_at_its_level() {
    let charts = bundled_single();
    let n = charts.len();
    let plays: Vec<(usize, usize)> = (0..3).flat_map(|_| (0..n).map(|c| (c, 5))).collect();
    let dir = keep_sequence("estimate-level-steady", &charts, &plays);
    let s = level_study(&dir, &[bundled_songs()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!((s.taken, s.charts), (3 * n, n));
    assert!((s.all.median - 6.0).abs() <= 0.75, "{:?}", s.all);
    assert_eq!(s.by_ordinal[0].1.n, n);
    assert_eq!(s.rises[1].1.n, n);
    for ((name, _), m) in RUNS.iter().zip(&s.moves) {
        assert_eq!((m.plays, m.from_play), (3 * n - FROM, FROM + 1), "{name}");
        assert!((m.end - 6.0).abs() <= 0.75, "{name}: {m:?}");
        assert!(m.low >= 4.5 && m.high <= 7.5, "{name}: {m:?}");
    }
    // First plays: every chart's after the fifth.
    let predicted = RUNS.len();
    for (name, f) in predictors().iter().zip(&s.firsts) {
        assert_eq!(f.n, n - FROM, "{name}");
    }
    for (name, f) in predictors().iter().zip(&s.firsts).take(predicted) {
        assert!(f.mae <= 7.0 && f.bias.abs() <= 3.0, "{name}: {f:?}");
    }
    let best = |fits: &[Fit]| fits.iter().map(|f| f.mae).fold(f64::INFINITY, f64::min);
    assert!(
        best(&s.firsts[..predicted]) < best(&s.firsts[predicted..]),
        "{:?}",
        s.firsts
    );
    // The third round has a usual: two earlier plays of its chart.
    assert!(s.repeats.iter().all(|f| f.n == n), "{:?}", s.repeats);
    for (a, b) in &s.remarks {
        assert_eq!(a.under + a.about + a.over, a.n);
        assert_eq!((a.n, b.n), (n - FROM, n));
    }
    // Made again: the same.
    let again = keep_sequence("estimate-level-steady-again", &charts, &plays);
    let t = level_study(&again, &[bundled_songs()]);
    let _ = std::fs::remove_dir_all(&again);
    assert_eq!(level_report(&t), level_report(&s));
}

/// A player who improved: a CPU at level 3 on the first ten bundled charts,
/// then at level 8 on the others, then at level 8 on all of them again.
/// The running levels start at about 3 and the short ones end at about 8;
/// the long ones over first plays alone lag behind.
#[test]
#[ignore = "a study: asserts how an improving CPU player's level moves"]
fn an_improving_cpu_player_moves_the_running_level() {
    let charts = bundled_single();
    let n = charts.len();
    let plays: Vec<(usize, usize)> = (0..n)
        .map(|c| (c, if c < 10 { 2 } else { 7 }))
        .chain((0..n).map(|c| (c, 7)))
        .collect();
    let dir = keep_sequence("estimate-level-improved", &charts, &plays);
    let s = level_study(&dir, &[bundled_songs()]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(s.taken, 2 * n);
    let named = |name: &str| s.moves[RUNS.iter().position(|r| r.0 == name).unwrap()];
    for (name, _) in RUNS {
        let m = named(name);
        assert!((m.start - 3.0).abs() <= 1.0, "{name}: {m:?}");
        // Not settled before the change.
        assert!(m.settled_after >= 10, "{name}: {m:?}");
    }
    for name in [
        "median of the last 10",
        "median of the last 20",
        "median of the last 50",
        "first plays: median of the last 10",
        "weighted, half-life 10 plays",
    ] {
        let m = named(name);
        assert!((m.end - 8.0).abs() <= 1.0, "{name}: {m:?}");
    }
    // Ten of the nineteen first plays at level 3: the median of all of
    // them lags.
    let lagging = named("first plays: median of the last 20");
    assert!(
        lagging.end < named("first plays: median of the last 10").end - 1.0,
        "{lagging:?}"
    );
    // A chart's second play is at level 8 where its first was at 3 (ten
    // charts) or 8 (nine): the placement rises.
    assert!(s.rises[0].1.mean > 1.5, "{:?}", s.rises);
}

/// A made-up song of a recognizable name, eighths at 120 BPM for 80
/// seconds, in a songs folder of its own under `root`.
fn zebra_song(root: &Path) -> (PathBuf, Song) {
    let lanes = [
        "1000", "0100", "0010", "0001", "0010", "0100", "1000", "0001",
    ];
    let measure = lanes.join("\n");
    let text = format!(
        "#TITLE:Unmistakable Zebra;#ARTIST:Nobody Real;#OFFSET:0;#BPMS:0=120;\
         #NOTES:dance-single::Medium:5::{};",
        vec![measure; 40].join(",\n")
    );
    let songs = root.join("zebra-songs");
    std::fs::create_dir_all(songs.join("zebra-crossing")).unwrap();
    std::fs::write(songs.join("zebra-crossing/zebra.sm"), &text).unwrap();
    let song = kept::read_song(&songs.join("zebra-crossing/zebra.sm")).unwrap();
    (songs, song)
}

/// Of five plays, one short of the floor, each study says how many there
/// are and no number made from them; of six, it says one.
#[test]
#[ignore = "a study: checks what the level tool prints of too few plays"]
fn too_few_plays_are_counted_and_nothing_more() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("estimate-few-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (songs, song) = zebra_song(&root);
    let songs = [songs];
    let plays = root.join("plays");
    let keep = |k: usize| {
        keep_cpu_play(
            &plays,
            "zebra-crossing",
            &song,
            0,
            k,
            k as u64 + 1,
            &target_key(),
            PlayOptions::default(),
            Ending::Finished,
            false,
            1_700_000_000_000.0 + 60_000.0 * k as f64,
        );
    };
    type Tool = fn(&Path, &[PathBuf]) -> (String, String);
    let tools: [Tool; 3] = [
        |p, s| report(&study(p, s)),
        |p, s| remarks_report(&remarks_study(p, s)),
        level_tool,
    ];
    // A count is written whole; every other number has its decimals.
    let numbers = |tsv: &str| {
        tsv.lines()
            .filter(|l| l.rsplit('\t').next().unwrap().contains('.'))
            .map(str::to_owned)
            .collect::<Vec<_>>()
    };
    (0..AT_LEAST_PLAYS - 1).for_each(keep);
    for (i, tool) in tools.iter().enumerate() {
        let (out, tsv) = tool(&plays, &songs);
        assert_eq!(numbers(&tsv), Vec::<String>::new(), "study {i}");
        assert!(out.contains(&withheld(5, "plays")), "study {i}: {out}");
    }
    keep(AT_LEAST_PLAYS - 1);
    for (i, tool) in tools.iter().enumerate() {
        assert!(!numbers(&tool(&plays, &songs).1).is_empty(), "study {i}");
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// One chart unlike the eleven others: the numbers of the many are
/// withheld with the one's, which the whole's would give back.
#[test]
#[ignore = "a study: checks what the level tool prints beside too few plays"]
fn a_small_group_is_not_given_back_from_the_whole() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("estimate-level-back-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (songs, charts) = songs_and_an_odd_one(&root, 12);
    let plays: Vec<(usize, usize)> = (0..12).map(|c| (c, 7)).collect();
    let dir = keep_sequence("estimate-level-back-plays", &charts, &plays);
    let s = level_study(&dir, &[songs]);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&root);
    let (_, tsv) = level_report(&s);
    let of = |group: &str| {
        let placed = values(&tsv, "by level shown", group);
        let name = RUNS[0].0;
        let first = values(&tsv, "first plays", &format!("{group}: {name}"));
        (placed, first)
    };
    assert!(values(&tsv, "placement", "all").contains_key("median"));
    assert!(values(&tsv, "first plays", RUNS[0].0).contains_key("MAE"));
    // Of the twelve and of the seven with every running level made.
    let shown: Vec<_> = SHOWN_BANDS.iter().map(|(b, _)| of(b)).collect();
    let mut counts: Vec<_> = shown
        .iter()
        .map(|(placed, first)| (&*placed["plays"], &*first["n"]))
        .collect();
    counts.sort_unstable();
    assert_eq!(counts, [("0", "0"), ("0", "0"), ("1", "1"), ("11", "6")]);
    // The counts are all there is of any of them.
    let only = |v: &BTreeMap<String, String>| v.len() == 1;
    assert!(shown.iter().all(|(p, f)| only(p) && only(f)), "{shown:?}");
}

/// The tool reads nothing without a plays folder, and what it prints and
/// writes of made-up plays of a recognizable song names no song, folder
/// or date.
#[test]
#[ignore = "a study: checks what the level tool prints and that it names nothing"]
fn the_level_tool_needs_its_folder_and_names_nothing() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("estimate-level-zebra-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (songs, song) = zebra_song(&root);
    let dirs = || Some(songs.clone().into_os_string());
    assert!(tool(None, dirs(), level_tool).is_none());
    let plays = root.join("zebra-plays");
    let rules = target_key();
    for k in 0..12 {
        keep_cpu_play(
            &plays,
            "zebra-crossing",
            &song,
            0,
            if k % 2 == 0 { 2 } else { 7 },
            k + 1,
            &rules,
            PlayOptions::default(),
            Ending::Finished,
            false,
            1_700_000_000_000.0 + 60_000.0 * k as f64,
        );
    }
    let (out, tsv) = tool(Some(plays.clone().into_os_string()), dirs(), level_tool).unwrap();
    assert!(out.contains("12 kept, 12 taken, of 1 charts"), "{out}");
    // Something about the plays is printed.
    assert!(
        out.contains("median of the last 10: made before 7 plays"),
        "{out}"
    );
    for name in [
        "Zebra",
        "zebra",
        "Unmistakable",
        "Nobody",
        "1700000",
        &root.to_string_lossy(),
        &songs.to_string_lossy(),
        &plays.to_string_lossy(),
    ] {
        assert!(!out.contains(name) && !tsv.contains(name), "{name}");
    }
    let _ = std::fs::remove_dir_all(&root);
}
