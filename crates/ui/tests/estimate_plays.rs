//! Opt-in study: the DDI estimate's accuracy curve (`ddi_rating`, the
//! `means` column of balanced Accuracy at the ten CPU levels) against a
//! person's kept plays (round E1, 2026-12-20; plan `play-history`; the
//! shape of the CPU levels' study, `cpu_levels_study`, plan
//! `cpu-player`, "Round V").
//!
//! `DDI_ESTIMATE_PLAYS=<the desktop's plays/ folder>
//! DDI_ESTIMATE_SONGS=<songs folders, ':' between> cargo test --release
//! -p ddi-ui --test estimate_plays -- --ignored --nocapture
//! estimate_plays_study` reads the plays in place, read-only, finds each
//! one's chart by its digest among the bundled songs and the simfiles
//! under `DDI_ESTIMATE_SONGS` (read in place), and prints aggregates
//! only: no song, no path, no date, no play of its own.
//! `DDI_ESTIMATE_OUT=<file>` writes the same aggregates as TSV. Without
//! `DDI_ESTIMATE_PLAYS` it does nothing.
//!
//! A play is taken when it was played to the end (a Practice play at zero
//! life too: the estimate is of Practice, the whole chart judged), by a
//! person (not autoplayed), unassisted, as written or mirrored, at 1×, of
//! an original Single chart; its DDI Normal accuracy (Boos off) is the
//! one it was judged under where that was DDI Normal, else it is judged
//! again from its log under DDI Normal (`history::rework`, which says the
//! play did not react to those rules). Its placement is the CPU level
//! whose expected accuracy on its chart's curve is the play's (the curve
//! made monotone, read between levels in a straight line; a play below
//! level 1's or above level 10's is placed at the end and counted).
//!
//! What it reports: the counts (and what was left out, and why); the
//! placements' distribution, their spread within a chart and across
//! charts; each chart's latest play predicted from the player's median
//! level on the other charts read through that chart's curve, beside the
//! median of that chart's last five earlier plays (round S5c's baseline)
//! and no expectation (the player's median accuracy on the other charts,
//! the same for every chart); where the prediction fails, by the chart's
//! notes, density, mines, holds, whether the curve is in the estimate's
//! studied domain and which path gave the song-select number (the
//! network, or the lane fallback).
//!
//! MEASUREMENTS: one person's plays, mostly on charts they know; the CPU
//! scale was fitted to targets, not to people.
//!
//! `DDI_ESTIMATE_MAKE=<a plays folder>` (`estimate_plays_make`, also
//! ignored) keeps made-up plays to try it on: CPU players of the levels
//! in `DDI_ESTIMATE_MAKE_LEVELS` (`3,8`) on every bundled original Single
//! chart, `DDI_ESTIMATE_MAKE_PLAYS` (2) a chart and level, each kept as
//! the desktop keeps a play (`history::new_entry`, the two files of its
//! `FilePlayStore`).

use ddi_chart::{NoteKind, Song};
use ddi_engine::cpu::{CPU_LEVELS_V2, CpuPlay, MINE_RESPONSE_V0, Plan, Skills, Strength};
use ddi_engine::player::{PlayOptions, Player};
use ddi_engine::rules::ddi::{self, DdiOptions, Difficulty};
use ddi_engine::transform::Turn;
use ddi_ui::state::history::{
    Ask, ChartKey, Ending, JUDGE_VERSION, LoggedInput, PlayEntry, PlayLog, PlayRecord, PlaySetup,
    PlaySummary, RECORD_VERSION, RulesetKey, Worked, new_entry, play_id, replay, rework,
};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

/// DDI Normal, Boos off, Practice on: what the estimate is of.
const TARGET: DdiOptions = DdiOptions {
    difficulty: Difficulty::Normal,
    boos: false,
    practice: true,
};

fn target_key() -> RulesetKey {
    ddi::ruleset(&TARGET).key()
}

/// Whether `key` judges as DDI Normal with Boos off (Practice either way:
/// it changes only what zero life does).
fn is_target(key: &RulesetKey) -> bool {
    key.id == ddi::ID
        && key
            .ddi
            .is_some_and(|o| o.difficulty == Difficulty::Normal && !o.boos)
}

/// Why a play was left out, in the order they are tried.
const REASONS: [&str; 11] = [
    "unreadable",
    "autoplay",
    "quit",
    "failed",
    "rate not 1x",
    "assisted",
    "turned",
    "chart not found",
    "not an original Single chart",
    "no estimate",
    "no DDI judgment",
];

/// A chart's source notes.
const NOTE_BANDS: [(&str, f64); 6] = [
    ("notes <=300", 300.5),
    ("notes 301-600", 600.5),
    ("notes 601-900", 900.5),
    ("notes 901-1200", 1200.5),
    ("notes 1201-3200", 3200.5),
    ("notes >3200", f64::INFINITY),
];

/// A chart's heads a second (the levels' study's bands).
const DENSITY_BANDS: [(&str, f64); 5] = [
    ("under 2 heads/s", 2.0),
    ("2 to 3 heads/s", 3.0),
    ("3 to 4.5 heads/s", 4.5),
    ("4.5 to 6 heads/s", 6.0),
    ("6 heads/s and more", f64::INFINITY),
];

fn band(v: f64, edges: &[(&'static str, f64)]) -> &'static str {
    edges
        .iter()
        .find(|e| v < e.1)
        .unwrap_or(&edges[edges.len() - 1])
        .0
}

/// What the study keeps of a chart: its curve and the facts it groups by.
struct ChartFacts {
    curve: [f64; 10],
    groups: Vec<&'static str>,
}

fn chart_facts(song: &Song, index: usize) -> Result<ChartFacts, String> {
    let e = ddi_rating::estimate_for_song_select(song, index)?;
    let player = Player::new(song, index, ddi::ruleset(&TARGET), PlayOptions::default());
    let (mut first, mut last) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut heads, mut mines, mut long) = (0u32, 0u32, 0u32);
    for n in player.judge().notes().iter().filter(|n| n.judgeable) {
        match n.note.kind {
            NoteKind::Tap | NoteKind::Lift => heads += 1,
            NoteKind::HoldHead { .. } | NoteKind::RollHead { .. } => {
                heads += 1;
                long += 1;
            }
            NoteKind::Mine | NoteKind::Shock => mines += 1,
            _ => continue,
        }
        first = first.min(n.seconds);
        last = last.max(n.end_seconds);
    }
    let density = f64::from(heads) / (last - first).max(1.0);
    let notes = song.charts[index].notes.len() as f64;
    Ok(ChartFacts {
        curve: e.means.map(|row| row[0]),
        groups: vec![
            band(notes, &NOTE_BANDS),
            band(density, &DENSITY_BANDS),
            if mines > 0 { "with mines" } else { "no mines" },
            if long > 0 {
                "with holds or rolls"
            } else {
                "no holds or rolls"
            },
            if e.within_studied_domain {
                "curve in the studied domain"
            } else {
                "curve outside the studied domain"
            },
            if e.lane_accuracy.is_some() {
                "number from the lane fallback"
            } else {
                "number from the network"
            },
        ],
    })
}

/// The curve made monotone (each level at least the one below it).
fn monotone(curve: &[f64; 10]) -> [f64; 10] {
    let mut m = *curve;
    for i in 1..10 {
        m[i] = m[i].max(m[i - 1]);
    }
    m
}

/// The CPU level (1 to 10) whose expected accuracy on `curve` is `acc`,
/// and whether it was below level 1's (-1) or above level 10's (1).
fn placement(curve: &[f64; 10], acc: f64) -> (f64, i8) {
    let m = monotone(curve);
    if acc < m[0] {
        return (1.0, -1);
    }
    if acc > m[9] {
        return (10.0, 1);
    }
    for i in 0..9 {
        if acc <= m[i + 1] && m[i + 1] > m[i] && acc >= m[i] {
            return (i as f64 + 1.0 + (acc - m[i]) / (m[i + 1] - m[i]), 0);
        }
    }
    // Flat at `acc` from level 1 (it equals level 1's).
    (1.0, 0)
}

/// The expected accuracy at level `x` (1 to 10) on `curve`.
fn expected(curve: &[f64; 10], x: f64) -> f64 {
    let m = monotone(curve);
    let x = x.clamp(1.0, 10.0) - 1.0;
    let i = (x.floor() as usize).min(8);
    m[i] + (m[i + 1] - m[i]) * (x - i as f64)
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    match s.len() {
        0 => f64::NAN,
        n if n % 2 == 1 => s[n / 2],
        n => (s[n / 2 - 1] + s[n / 2]) / 2.0,
    }
}

fn quantile(v: &[f64], p: f64) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    if s.is_empty() {
        return f64::NAN;
    }
    let x = (s.len() - 1) as f64 * p;
    let (i, f) = (x.floor() as usize, x - x.floor());
    s[i] + (s[(i + 1).min(s.len() - 1)] - s[i]) * f
}

fn sd(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return f64::NAN;
    }
    let m = v.iter().sum::<f64>() / v.len() as f64;
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
}

/// Errors (actual minus predicted, points): count, mean, mean absolute,
/// root mean square.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Errors {
    n: usize,
    bias: f64,
    mae: f64,
    rmse: f64,
}

fn errors(e: &[f64]) -> Errors {
    let n = e.len();
    if n == 0 {
        return Errors::default();
    }
    let k = n as f64;
    Errors {
        n,
        bias: e.iter().sum::<f64>() / k,
        mae: e.iter().map(|x| x.abs()).sum::<f64>() / k,
        rmse: (e.iter().map(|x| x * x).sum::<f64>() / k).sqrt(),
    }
}

/// One taken play: its chart (by digest), when, its DDI Normal accuracy
/// and its placement.
struct Taken {
    chart: usize,
    time: f64,
    accuracy: f64,
    level: f64,
    censored: i8,
}

/// What the study computes (the aggregates it prints).
#[derive(Debug, Default)]
struct Study {
    files: usize,
    left_out: BTreeMap<&'static str, usize>,
    taken: usize,
    as_played: usize,
    judged_again: usize,
    practice_at_zero: usize,
    charts: usize,
    charts_twice: usize,
    below: usize,
    above: usize,
    /// Placements in whole levels: index 0 is 1 to 2, … 8 is 9 to 10.
    histogram: [usize; 9],
    level_median: f64,
    level_quartiles: (f64, f64),
    within_chart_sd: f64,
    across_charts_sd: f64,
    /// Held out: the estimate's prediction and no expectation, every
    /// chart; then the three on the charts with earlier plays.
    estimate: Errors,
    none: Errors,
    estimate_repeat: Errors,
    earlier: Errors,
    none_repeat: Errors,
    /// By group: the estimate's held-out errors, and the placements'
    /// median and count.
    groups: BTreeMap<&'static str, (Errors, f64, usize)>,
}

/// Every simfile under `dir` (one a folder, `.ssc` before `.sm`), never
/// through a symlinked folder (review 7).
fn simfiles(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    let pick = ["ssc", "sm"].into_iter().find_map(|ext| {
        entries
            .iter()
            .find(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext)))
    });
    if let Some(p) = pick {
        out.push(p.clone());
    }
    let folder = |p: &&PathBuf| std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir());
    for p in entries.iter().filter(folder) {
        simfiles(p, out);
    }
}

fn read_song(path: &Path) -> Option<Song> {
    let bytes = std::fs::read(path).ok()?;
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    ddi_library::scan::parse_simfile(&ddi_library::pack::decode_text(&bytes), &ext).ok()
}

/// The charts of the songs in `dirs` whose digests are in `wanted`.
fn songs_by_digest(
    dirs: &[PathBuf],
    wanted: &std::collections::HashSet<ddi_chart::ChartDigest>,
) -> (Vec<Song>, HashMap<ddi_chart::ChartDigest, (usize, usize)>) {
    let mut files = Vec::new();
    for d in dirs {
        simfiles(d, &mut files);
    }
    let (mut songs, mut found) = (Vec::new(), HashMap::new());
    for f in files {
        let Some(song) = read_song(&f) else { continue };
        let hits: Vec<(ddi_chart::ChartDigest, usize)> = (0..song.charts.len())
            .map(|i| (song.chart_digest(i), i))
            .filter(|(d, _)| wanted.contains(d) && !found.contains_key(d))
            .collect();
        if hits.is_empty() {
            continue;
        }
        for (d, i) in hits {
            found.insert(d, (songs.len(), i));
        }
        songs.push(song);
    }
    (songs, found)
}

/// A kept play as the desktop's store has it: the play, and its summary
/// where there is one that reads.
fn read_plays(dir: &Path) -> (usize, usize, Vec<(PlayEntry, PlaySummary)>) {
    let mut names: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    names.sort();
    let (mut files, mut unread, mut out) = (0, 0, Vec::new());
    for path in names {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if !name.ends_with(".json") || name.ends_with(".summary.json") {
            continue;
        }
        files += 1;
        let read = || -> Option<(PlayEntry, PlaySummary)> {
            let entry = PlayEntry::from_json(&std::fs::read_to_string(&path).ok()?).ok()?;
            let summary = std::fs::read_to_string(
                path.with_file_name(name.replace(".json", ".summary.json")),
            )
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .or_else(|| PlaySummary::from_record(&entry.record).ok())?;
            Some((entry, summary))
        };
        match read() {
            Some(p) => out.push(p),
            None => unread += 1,
        }
    }
    (files, unread, out)
}

/// The study over the plays in `plays` and the songs in `songs`.
fn study(plays: &Path, songs: &[PathBuf]) -> Study {
    let mut s = Study::default();
    let (files, unread, kept) = read_plays(plays);
    s.files = files;
    let left = |s: &mut Study, why: &'static str| *s.left_out.entry(why).or_default() += 1;
    for _ in 0..unread {
        left(&mut s, "unreadable");
    }
    // First the record's own facts; the chart's are read after.
    let mut first = Vec::new();
    for (entry, summary) in kept {
        let Ok(record) = serde_json::from_str::<PlayRecord>(&entry.record) else {
            left(&mut s, "unreadable");
            continue;
        };
        let why = if record.autoplay.is_some() {
            Some("autoplay")
        } else if record.ended == Ending::Quit {
            Some("quit")
        } else if record.ended == Ending::Failed {
            Some("failed")
        } else if record.options.clock.rate != 1.0 {
            Some("rate not 1x")
        } else if record.options.transform.is_assist() {
            Some("assisted")
        } else if !matches!(record.options.transform.turn, Turn::Off | Turn::Mirror) {
            Some("turned")
        } else {
            None
        };
        match why {
            Some(w) => left(&mut s, w),
            None => first.push((entry, summary, record)),
        }
    }
    let wanted = first.iter().map(|(_, _, r)| r.chart.digest).collect();
    let (library, found) = songs_by_digest(songs, &wanted);
    let mut facts: HashMap<ddi_chart::ChartDigest, Option<ChartFacts>> = HashMap::new();
    let mut charts: Vec<ddi_chart::ChartDigest> = Vec::new();
    let mut taken: Vec<Taken> = Vec::new();
    let target = target_key();
    for (entry, summary, record) in first {
        let digest = record.chart.digest;
        let Some(&(song_i, index)) = found.get(&digest) else {
            left(&mut s, "chart not found");
            continue;
        };
        let song = &library[song_i];
        let chart = &song.charts[index];
        if chart.layout != "dance-single" || chart.derivation.is_some() {
            left(&mut s, "not an original Single chart");
            continue;
        }
        let f = facts
            .entry(digest)
            .or_insert_with(|| chart_facts(song, index).ok());
        let Some(f) = f else {
            left(&mut s, "no estimate");
            continue;
        };
        // Its DDI Normal judgment: as played where it was DDI Normal (and
        // worked out by today's judge), else as judged again before
        // under DDI Normal, else judged again now.
        let fresh = |w: &Option<Worked>| w.as_ref().filter(|w| !w.is_stale()).cloned();
        let (worked, again) = if is_target(&record.ruleset) {
            match fresh(&summary.worked) {
                Some(w) => (Some(w), false),
                None => (
                    rework(&entry, song, &Ask::default()).ok().map(|j| j.worked),
                    false,
                ),
            }
        } else {
            let before = summary
                .rejudged
                .as_ref()
                .filter(|r| is_target(&r.ruleset))
                .and_then(|r| fresh(&r.worked));
            match before {
                Some(w) => (Some(w), true),
                None => {
                    let ask = Ask {
                        rules: None,
                        rejudged: Some(target.clone()),
                    };
                    let judged = rework(&entry, song, &ask).ok();
                    (judged.and_then(|j| j.rejudged).and_then(|r| r.worked), true)
                }
            }
        };
        let Some(accuracy) = worked
            .as_ref()
            .and_then(|w| w.score.ddi)
            .map(|d| d.accuracy as f64 / 100.0)
        else {
            left(&mut s, "no DDI judgment");
            continue;
        };
        if worked.as_ref().is_some_and(|w| w.failed) {
            s.practice_at_zero += 1;
        }
        if again {
            s.judged_again += 1;
        } else {
            s.as_played += 1;
        }
        let at = charts.iter().position(|d| *d == digest).unwrap_or_else(|| {
            charts.push(digest);
            charts.len() - 1
        });
        let (level, censored) = placement(&f.curve, accuracy);
        taken.push(Taken {
            chart: at,
            time: record.time,
            accuracy,
            level,
            censored,
        });
    }
    for w in REASONS {
        s.left_out.entry(w).or_default();
    }
    s.taken = taken.len();
    s.charts = charts.len();
    let curve_of = |c: usize| &facts[&charts[c]].as_ref().unwrap().curve;
    let groups_of = |c: usize| facts[&charts[c]].as_ref().unwrap().groups.clone();
    let levels: Vec<f64> = taken.iter().map(|t| t.level).collect();
    s.below = taken.iter().filter(|t| t.censored < 0).count();
    s.above = taken.iter().filter(|t| t.censored > 0).count();
    for t in taken.iter().filter(|t| t.censored == 0) {
        s.histogram[((t.level - 1.0).floor() as usize).min(8)] += 1;
    }
    s.level_median = median(&levels);
    s.level_quartiles = (quantile(&levels, 0.25), quantile(&levels, 0.75));
    let by_chart: Vec<Vec<&Taken>> = (0..charts.len())
        .map(|c| {
            let mut v: Vec<&Taken> = taken.iter().filter(|t| t.chart == c).collect();
            v.sort_by(|a, b| a.time.total_cmp(&b.time));
            v
        })
        .collect();
    s.charts_twice = by_chart.iter().filter(|v| v.len() >= 2).count();
    // Within a chart: the plays about their chart's mean, pooled.
    let (mut ss, mut df) = (0.0, 0.0);
    for v in by_chart.iter().filter(|v| v.len() >= 2) {
        let m = v.iter().map(|t| t.level).sum::<f64>() / v.len() as f64;
        ss += v.iter().map(|t| (t.level - m).powi(2)).sum::<f64>();
        df += v.len() as f64 - 1.0;
    }
    s.within_chart_sd = if df > 0.0 { (ss / df).sqrt() } else { f64::NAN };
    let chart_medians: Vec<f64> = by_chart
        .iter()
        .map(|v| median(&v.iter().map(|t| t.level).collect::<Vec<_>>()))
        .collect();
    s.across_charts_sd = sd(&chart_medians);
    // Held out: each chart's latest play.
    let (mut est, mut none, mut est_r, mut earlier, mut none_r) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut by_group: BTreeMap<&'static str, Vec<f64>> = BTreeMap::new();
    for (c, plays) in by_chart.iter().enumerate() {
        let Some(last) = plays.last() else { continue };
        let others: Vec<f64> = (0..charts.len())
            .filter(|&o| o != c)
            .map(|o| chart_medians[o])
            .collect();
        if others.is_empty() {
            continue;
        }
        let other_acc: Vec<f64> = taken
            .iter()
            .filter(|t| t.chart != c)
            .map(|t| t.accuracy)
            .collect();
        let e = last.accuracy - expected(curve_of(c), median(&others));
        let n = last.accuracy - median(&other_acc);
        est.push(e);
        none.push(n);
        for g in groups_of(c) {
            by_group.entry(g).or_default().push(e);
        }
        if plays.len() >= 2 {
            let before: Vec<f64> = plays[..plays.len() - 1]
                .iter()
                .rev()
                .take(5)
                .map(|t| t.accuracy)
                .collect();
            est_r.push(e);
            none_r.push(n);
            earlier.push(last.accuracy - median(&before));
        }
    }
    s.estimate = errors(&est);
    s.none = errors(&none);
    s.estimate_repeat = errors(&est_r);
    s.earlier = errors(&earlier);
    s.none_repeat = errors(&none_r);
    let mut placed: BTreeMap<&'static str, Vec<f64>> = BTreeMap::new();
    for t in &taken {
        for g in groups_of(t.chart) {
            placed.entry(g).or_default().push(t.level);
        }
    }
    for (g, levels) in placed {
        let e = by_group.get(g).map(|v| errors(v)).unwrap_or_default();
        s.groups.insert(g, (e, median(&levels), levels.len()));
    }
    s
}

/// The printout and its TSV (section, group, measure, value).
fn report(s: &Study) -> (String, String) {
    let mut out = String::new();
    let mut tsv = String::from("section\tgroup\tmeasure\tvalue\n");
    let mut row = |sec: &str, g: &str, m: &str, v: String| {
        let _ = writeln!(tsv, "{sec}\t{g}\t{m}\t{v}");
    };
    let _ = writeln!(
        out,
        "== the DDI estimate ({}, {}) against kept plays, judged under DDI Normal",
        ddi_rating::ESTIMATOR,
        ddi_rating::SCALE
    );
    let left: Vec<String> = REASONS
        .iter()
        .map(|w| format!("{w} {}", s.left_out.get(w).copied().unwrap_or(0)))
        .collect();
    let _ = writeln!(
        out,
        "plays: {} kept, {} taken; left out: {}",
        s.files,
        s.taken,
        left.join(", ")
    );
    row("counts", "all", "kept", s.files.to_string());
    row("counts", "all", "taken", s.taken.to_string());
    for w in REASONS {
        row(
            "left out",
            w,
            "plays",
            s.left_out.get(w).copied().unwrap_or(0).to_string(),
        );
    }
    let _ = writeln!(
        out,
        "taken: {} as played under DDI Normal, {} judged again under it; {} played to the end at zero life (Practice); {} charts, {} with two plays or more",
        s.as_played, s.judged_again, s.practice_at_zero, s.charts, s.charts_twice
    );
    row("counts", "all", "as played", s.as_played.to_string());
    row("counts", "all", "judged again", s.judged_again.to_string());
    row(
        "counts",
        "all",
        "practice at zero life",
        s.practice_at_zero.to_string(),
    );
    row("counts", "all", "charts", s.charts.to_string());
    row(
        "counts",
        "all",
        "charts with two plays or more",
        s.charts_twice.to_string(),
    );
    let hist: Vec<String> = s
        .histogram
        .iter()
        .enumerate()
        .map(|(i, n)| format!("{}-{} {n}", i + 1, i + 2))
        .collect();
    let _ = writeln!(
        out,
        "placement (the CPU level whose expected accuracy on the chart's curve is the play's): below level 1 {}, {}, above level 10 {}",
        s.below,
        hist.join(", "),
        s.above
    );
    row("placement", "all", "below level 1", s.below.to_string());
    for (i, n) in s.histogram.iter().enumerate() {
        row(
            "placement",
            "all",
            &format!("level {}-{}", i + 1, i + 2),
            n.to_string(),
        );
    }
    row("placement", "all", "above level 10", s.above.to_string());
    let _ = writeln!(
        out,
        "placement: median {:.2}, quartiles {:.2} / {:.2}; SD within a chart {:.2} levels (charts with two plays or more), SD of the charts' medians {:.2}",
        s.level_median,
        s.level_quartiles.0,
        s.level_quartiles.1,
        s.within_chart_sd,
        s.across_charts_sd
    );
    row(
        "placement",
        "all",
        "median",
        format!("{:.3}", s.level_median),
    );
    row(
        "placement",
        "all",
        "quartile 1",
        format!("{:.3}", s.level_quartiles.0),
    );
    row(
        "placement",
        "all",
        "quartile 3",
        format!("{:.3}", s.level_quartiles.1),
    );
    row(
        "placement",
        "all",
        "SD within a chart",
        format!("{:.3}", s.within_chart_sd),
    );
    row(
        "placement",
        "all",
        "SD of the charts' medians",
        format!("{:.3}", s.across_charts_sd),
    );
    let e = |x: &Errors| {
        format!(
            "n {}, bias {:+.2}, MAE {:.2}, RMSE {:.2}",
            x.n, x.bias, x.mae, x.rmse
        )
    };
    let mut errs = |g: &str, x: &Errors| {
        row("held out", g, "n", x.n.to_string());
        row("held out", g, "bias", format!("{:.3}", x.bias));
        row("held out", g, "MAE", format!("{:.3}", x.mae));
        row("held out", g, "RMSE", format!("{:.3}", x.rmse));
    };
    let _ = writeln!(
        out,
        "held out, each chart's latest play (actual minus predicted, accuracy points):"
    );
    let _ = writeln!(
        out,
        "  the estimate (the median level on the other charts, read through the chart's curve): {}",
        e(&s.estimate)
    );
    let _ = writeln!(
        out,
        "  no expectation (the median accuracy on the other charts): {}",
        e(&s.none)
    );
    let _ = writeln!(out, "  on the charts with earlier plays:");
    let _ = writeln!(out, "    the estimate: {}", e(&s.estimate_repeat));
    let _ = writeln!(
        out,
        "    the median of the chart's last five earlier plays: {}",
        e(&s.earlier)
    );
    let _ = writeln!(out, "    no expectation: {}", e(&s.none_repeat));
    errs("the estimate", &s.estimate);
    errs("no expectation", &s.none);
    errs(
        "the estimate, charts with earlier plays",
        &s.estimate_repeat,
    );
    errs("the chart's earlier plays", &s.earlier);
    errs("no expectation, charts with earlier plays", &s.none_repeat);
    let _ = writeln!(
        out,
        "where it fails (the estimate's held-out errors; the placements' median over every taken play):"
    );
    for (g, (x, m, n)) in &s.groups {
        let _ = writeln!(out, "  {g}: {}; placement median {m:.2} of {n} plays", e(x));
        row("by group", g, "held-out n", x.n.to_string());
        row("by group", g, "held-out bias", format!("{:.3}", x.bias));
        row("by group", g, "held-out MAE", format!("{:.3}", x.mae));
        row("by group", g, "placement median", format!("{m:.3}"));
        row("by group", g, "plays", n.to_string());
    }
    (out, tsv)
}

fn bundled_songs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs")
}

#[test]
#[ignore = "a study: prints the DDI estimate beside a person's kept plays"]
fn estimate_plays_study() {
    let Some(plays) = std::env::var_os("DDI_ESTIMATE_PLAYS") else {
        println!("DDI_ESTIMATE_PLAYS names no plays folder: nothing to read");
        return;
    };
    let mut songs = vec![bundled_songs()];
    if let Some(dirs) = std::env::var_os("DDI_ESTIMATE_SONGS") {
        songs.extend(std::env::split_paths(&dirs));
    }
    let (out, tsv) = report(&study(Path::new(&plays), &songs));
    print!("{out}");
    if let Some(path) = std::env::var_os("DDI_ESTIMATE_OUT") {
        std::fs::write(path, tsv).unwrap();
    }
}

/// A CPU player's play of chart `index` of `song` at `level` (0 to 9)
/// with `seed`, kept in `dir` as the desktop keeps a play, under `rules`
/// with `options`, ended as `ended`.
#[allow(clippy::too_many_arguments)]
fn keep_cpu_play(
    dir: &Path,
    song_id: &str,
    song: &Song,
    index: usize,
    level: usize,
    seed: u64,
    rules: &RulesetKey,
    options: PlayOptions,
    ended: Ending,
    autoplay: bool,
    time: f64,
) {
    let presses = Plan::automatic(song, index)
        .and_then(|p| {
            p.script_play(
                Strength::Absolute(CPU_LEVELS_V2.levels[level]),
                seed,
                Skills::default(),
                MINE_RESPONSE_V0.avoidance(level),
                CpuPlay::FullV1,
            )
        })
        .unwrap();
    let mut inputs: Vec<LoggedInput> = presses
        .iter()
        .flat_map(|p| {
            [(p.press, true), (p.release, false)].map(|(time, pressed)| LoggedInput {
                time,
                lane: p.lane,
                pressed,
            })
        })
        .collect();
    // Presses before releases at the same time, as teacher-v1 feeds them.
    inputs.sort_by(|a, b| a.time.total_cmp(&b.time).then(b.pressed.cmp(&a.pressed)));
    let log = PlayLog {
        start: 0.0,
        inputs,
        ..Default::default()
    };
    let results = replay(song, index, rules, &options, &log);
    let record = PlayRecord {
        version: RECORD_VERSION,
        chart: ChartKey {
            song: song_id.to_string(),
            digest: song.chart_digest(index),
            index: index as u32,
        },
        ruleset: rules.clone(),
        options,
        song_offset: 0.0,
        setup: PlaySetup::default(),
        settings: serde_json::Value::Null,
        ended,
        autoplay: autoplay.then(Default::default),
        time,
        app_version: String::new(),
        judge_version: JUDGE_VERSION,
        origin: None,
        announcer: None,
    };
    let (entry, _) = new_entry(play_id(time, seed as u32), &record, &log, &results).unwrap();
    // `ddi_desktop::plays::FilePlayStore::append`'s two files.
    std::fs::create_dir_all(dir).unwrap();
    let summary = entry.summary.clone().unwrap();
    let played = PlayEntry {
        summary: None,
        ..entry
    };
    std::fs::write(dir.join(format!("{}.json", played.id)), played.to_json()).unwrap();
    std::fs::write(dir.join(format!("{}.summary.json", played.id)), summary).unwrap();
}

/// Every bundled original Single chart: (song folder, song, index).
fn bundled_single() -> Vec<(String, Song, usize)> {
    let mut files = Vec::new();
    simfiles(&bundled_songs(), &mut files);
    let mut out = Vec::new();
    for f in files {
        let id = f
            .parent()
            .unwrap()
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        let song = read_song(&f).unwrap();
        for (i, c) in song.charts.iter().enumerate() {
            if c.layout == "dance-single" && c.derivation.is_none() {
                out.push((id.clone(), song.clone(), i));
            }
        }
    }
    out
}

/// Review 7: a symlinked folder is not walked into (a link to an ancestor
/// would never end; one to a sibling would count its songs twice).
#[cfg(unix)]
#[test]
fn the_walk_of_song_folders_follows_no_link() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("estimate-walk-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("x")).unwrap();
    std::fs::write(root.join("x/song.sm"), "#TITLE:x;").unwrap();
    std::os::unix::fs::symlink(root.join("x"), root.join("y")).unwrap();
    std::os::unix::fs::symlink(&root, root.join("x/up")).unwrap();
    let mut files = Vec::new();
    simfiles(&root, &mut files);
    assert_eq!(files, [root.join("x/song.sm")]);
    let _ = std::fs::remove_dir_all(&root);
}

/// Whether `dir` may take made-up plays: a folder not there yet, or an
/// empty one (review 7: never beside a person's own plays).
fn empty_or_new(dir: &Path) -> bool {
    match std::fs::read_dir(dir) {
        Ok(mut entries) => entries.next().is_none(),
        Err(e) => e.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Review 7: made-up plays go only to a folder not there yet or empty.
#[test]
fn made_up_plays_go_to_an_empty_folder_alone() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("estimate-make-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    assert!(empty_or_new(&root.join("new")));
    std::fs::create_dir_all(root.join("empty")).unwrap();
    assert!(empty_or_new(&root.join("empty")));
    std::fs::create_dir_all(root.join("plays")).unwrap();
    std::fs::write(root.join("plays/a.json"), "{}").unwrap();
    assert!(!empty_or_new(&root.join("plays")));
    assert!(!empty_or_new(&root.join("plays/a.json")), "a file");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
#[ignore = "keeps made-up CPU plays to try the study on"]
fn estimate_plays_make() {
    let Some(dir) = std::env::var_os("DDI_ESTIMATE_MAKE") else {
        println!("DDI_ESTIMATE_MAKE names no plays folder: nothing kept");
        return;
    };
    assert!(
        empty_or_new(Path::new(&dir)),
        "DDI_ESTIMATE_MAKE names a folder that is not empty: made-up plays \
         go to a new or empty one, never beside kept plays"
    );
    let levels: Vec<usize> = std::env::var("DDI_ESTIMATE_MAKE_LEVELS")
        .unwrap_or_else(|_| "3,8".into())
        .split(',')
        .map(|l| l.trim().parse::<usize>().unwrap().clamp(1, 10) - 1)
        .collect();
    let plays: u64 = std::env::var("DDI_ESTIMATE_MAKE_PLAYS")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(2);
    let rules = target_key();
    let mut time = 1_700_000_000_000.0;
    let mut kept = 0;
    for (c, (id, song, index)) in bundled_single().into_iter().enumerate() {
        for &level in &levels {
            for k in 0..plays {
                time += 60_000.0;
                // A seed of its own: a play's form and lean are drawn
                // from its seed alone, the same on every chart.
                let seed = 1_000_000 * (c as u64 + 1) + 1_000 * level as u64 + k + 1;
                keep_cpu_play(
                    Path::new(&dir),
                    &id,
                    &song,
                    index,
                    level,
                    seed,
                    &rules,
                    PlayOptions::default(),
                    Ending::Finished,
                    false,
                    time,
                );
                kept += 1;
            }
        }
    }
    println!("{kept} plays kept");
}

/// A handful of CPU plays kept in a folder of their own: the study takes
/// the ones it should, judges again the ones played under other rules,
/// places the strong CPU above the weak one on every chart, and prints
/// nothing that names a song.
#[test]
fn the_study_places_cpu_plays_by_their_level() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("estimate-plays-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let charts = bundled_single();
    // Beatucada's Hard and Medium, Into My Dream's Medium: by digest, so
    // that a chart moved in its file is still the same one.
    let pick = |song: &str, difficulty: &str| {
        charts
            .iter()
            .find(|(id, s, i)| id == song && s.charts[*i].difficulty.name() == difficulty)
            .unwrap()
    };
    let picked = [
        pick("beatucada", "Hard"),
        pick("beatucada", "Medium"),
        pick("into-my-dream", "Medium"),
    ];
    let ddi = target_key();
    let itg = ddi_engine::rules::presets::itg().key();
    let mut time = 1_700_000_000_000.0;
    let mut next = || {
        time += 60_000.0;
        time
    };
    for (id, song, index) in picked {
        for (level, seed) in [(2, 1), (2, 2), (7, 1), (7, 2)] {
            keep_cpu_play(
                &dir,
                id,
                song,
                *index,
                level,
                seed,
                &ddi,
                PlayOptions::default(),
                Ending::Finished,
                false,
                next(),
            );
        }
        // Under ITG: judged again under DDI Normal.
        keep_cpu_play(
            &dir,
            id,
            song,
            *index,
            7,
            3,
            &itg,
            PlayOptions::default(),
            Ending::Finished,
            false,
            next(),
        );
    }
    // Left out: autoplayed, quit, at 1.5x, and a Double chart.
    let (id, song, index) = picked[0];
    keep_cpu_play(
        &dir,
        id,
        song,
        *index,
        7,
        4,
        &ddi,
        PlayOptions::default(),
        Ending::Finished,
        true,
        next(),
    );
    keep_cpu_play(
        &dir,
        id,
        song,
        *index,
        7,
        5,
        &ddi,
        PlayOptions::default(),
        Ending::Quit,
        false,
        next(),
    );
    let mut fast = PlayOptions::default();
    fast.clock.rate = 1.5;
    keep_cpu_play(
        &dir,
        id,
        song,
        *index,
        7,
        6,
        &ddi,
        fast,
        Ending::Finished,
        false,
        next(),
    );
    let double = song
        .charts
        .iter()
        .position(|c| c.layout == "dance-double")
        .unwrap();
    // A CPU plays Single alone: a Double play of no presses.
    let log = PlayLog::default();
    let results = replay(song, double, &ddi, &PlayOptions::default(), &log);
    let record = PlayRecord {
        version: RECORD_VERSION,
        chart: ChartKey {
            song: id.clone(),
            digest: song.chart_digest(double),
            index: double as u32,
        },
        ruleset: ddi.clone(),
        options: PlayOptions::default(),
        song_offset: 0.0,
        setup: PlaySetup::default(),
        settings: serde_json::Value::Null,
        ended: Ending::Finished,
        autoplay: None,
        time: next(),
        app_version: String::new(),
        judge_version: JUDGE_VERSION,
        origin: None,
        announcer: None,
    };
    let (entry, _) = new_entry(play_id(record.time, 9), &record, &log, &results).unwrap();
    let summary = entry.summary.clone().unwrap();
    let played = PlayEntry {
        summary: None,
        ..entry
    };
    std::fs::write(dir.join(format!("{}.json", played.id)), played.to_json()).unwrap();
    std::fs::write(dir.join(format!("{}.summary.json", played.id)), summary).unwrap();
    // A file that does not read.
    std::fs::write(dir.join(format!("{}.json", play_id(next(), 10))), "{").unwrap();

    let s = study(&dir, &[bundled_songs()]);
    assert_eq!(s.files, 20);
    assert_eq!(s.taken, 15);
    assert_eq!((s.as_played, s.judged_again), (12, 3));
    assert_eq!(s.charts, 3);
    assert_eq!(s.charts_twice, 3);
    for (why, n) in [
        ("unreadable", 1),
        ("autoplay", 1),
        ("quit", 1),
        ("rate not 1x", 1),
        ("not an original Single chart", 1),
        ("chart not found", 0),
        ("assisted", 0),
    ] {
        assert_eq!(s.left_out[why], n, "{why}");
    }
    assert_eq!(s.below + s.above + s.histogram.iter().sum::<usize>(), 15);
    // The strong CPU (level 8) placed above the weak one (level 3) on
    // every chart, each about its own level.
    let songs = [bundled_songs()];
    let (library, found) = songs_by_digest(
        &songs,
        &picked.iter().map(|(_, s, i)| s.chart_digest(*i)).collect(),
    );
    for (_, song, index) in picked {
        let (si, i) = found[&song.chart_digest(*index)];
        let curve = chart_facts(&library[si], i).unwrap().curve;
        let place = |level, seed| {
            let tmp = dir.join(format!("one-{level}-{seed}"));
            let _ = std::fs::remove_dir_all(&tmp);
            keep_cpu_play(
                &tmp,
                "x",
                song,
                *index,
                level,
                seed,
                &ddi,
                PlayOptions::default(),
                Ending::Finished,
                false,
                1.0,
            );
            let one = study(&tmp, &[bundled_songs()]);
            assert_eq!(one.taken, 1);
            one.level_median
        };
        let weak = (place(2, 1) + place(2, 2)) / 2.0;
        let strong = (place(7, 1) + place(7, 2)) / 2.0;
        assert!(strong > weak + 2.0, "{strong} {weak} {curve:?}");
        assert!((1.0..=6.0).contains(&weak), "{weak}");
        assert!((6.0..=10.0).contains(&strong), "{strong}");
    }
    // The held-out predictions are made for every chart, and the
    // baselines on the same charts.
    assert_eq!((s.estimate.n, s.none.n), (3, 3));
    assert_eq!(
        (s.estimate_repeat.n, s.earlier.n, s.none_repeat.n),
        (3, 3, 3)
    );
    let (out, tsv) = report(&s);
    for name in [
        "eatucada",
        "ream",
        "assets",
        "songs",
        &dir.to_string_lossy(),
    ] {
        assert!(!out.contains(name) && !tsv.contains(name), "{name}");
    }
    assert!(out.contains("taken"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_placement_reads_the_curve_both_ways() {
    let curve = [50.0, 60.0, 70.0, 80.0, 85.0, 84.0, 90.0, 93.0, 96.0, 98.0];
    assert_eq!(placement(&curve, 40.0), (1.0, -1));
    assert_eq!(placement(&curve, 99.0), (10.0, 1));
    assert_eq!(placement(&curve, 65.0), (2.5, 0));
    // Level 6 below level 5: made monotone, read from level 6 up.
    let (x, c) = placement(&curve, 87.5);
    assert_eq!(c, 0);
    assert!((x - 6.5).abs() < 1e-12, "{x}");
    for x in [1.0, 2.25, 4.5, 6.5, 9.75, 10.0] {
        let (back, _) = placement(&curve, expected(&curve, x));
        assert!(
            (back - x).abs() < 1e-9 || expected(&curve, x) == expected(&curve, back),
            "{x} {back}"
        );
    }
    assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
    assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
    let e = errors(&[1.0, -3.0]);
    assert_eq!((e.n, e.bias, e.mae), (2, -1.0, 2.0));
}
