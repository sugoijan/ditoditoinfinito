//! Opt-in study: the DDI estimate's accuracy curve (`ddi_rating`, the
//! `means` column of balanced Accuracy at the ten CPU levels) against a
//! person's kept plays (round E1, 2026-12-20; plan `play-history`; the
//! shape of the CPU levels' study, `cpu_levels_study`, plan
//! `cpu-player`, "Round V").
//!
//! `DDI_ESTIMATE_PLAYS=<the desktop's plays/ folder>
//! DDI_ESTIMATE_SONGS=<songs folders, ':' between> cargo test --release
//! -p ddi-director-study --test estimate_plays -- --ignored --nocapture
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
// A curve of the ten levels made monotone, and read at a level (the
// expected accuracy there): the study's.
use ddi_director_study::expect::{at_level, monotone};
use ddi_engine::cpu::{
    CPU_LEVELS_V2, CpuPlay, MINE_RESPONSE_V0, Plan, SKILL_NAMES, Skills, Strength,
};
use ddi_engine::player::{PlayOptions, Player};
use ddi_engine::rules::ddi::{self, DdiOptions, Difficulty};
use ddi_engine::transform::Turn;
use ddi_library::manifest::{ChartEstimate, ProfileSpoke};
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
    /// The whole level song select shows: the estimate's where it
    /// qualifies, else the chart's own meter (round C2).
    shown: u32,
    /// Its strongest numeric spoke at its shown level, by name (round C2).
    kind: &'static str,
    /// Its source notes (round C2).
    notes: f64,
}

/// The strongest numeric spoke of a profile, by name.
fn strongest(profile: Option<[ProfileSpoke; 8]>) -> &'static str {
    profile
        .into_iter()
        .flatten()
        .zip(SKILL_NAMES)
        .filter_map(|(s, name)| match s {
            ProfileSpoke::Numeric(v) => Some((v, name)),
            _ => None,
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map_or("no numeric spoke", |(_, name)| name)
}

fn chart_facts(song: &Song, index: usize) -> Result<ChartFacts, String> {
    let e = ddi_rating::estimate_for_song_select(song, index)?;
    // As the game keeps it.
    let kept = serde_json::to_string(&e)
        .ok()
        .and_then(|j| ChartEstimate::from_rating_json(&j));
    let shown = match &kept {
        Some(k) if k.scalar => u32::from(k.level),
        _ => song.charts[index].meter,
    };
    let kind = strongest(kept.and_then(|k| k.profile));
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
        shown,
        kind,
        notes,
    })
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

/// The study's median ([`ddi_director_study::expect::median`]), not a
/// number where `v` is empty. What the tool takes one of is finite: a
/// play's accuracy, a level placed on a curve, seconds.
fn median(v: &[f64]) -> f64 {
    ddi_director_study::expect::median(v).unwrap_or(f64::NAN)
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

/// Why a play is left out by its record's own facts, in [`REASONS`]'s
/// order; none where it is taken so far.
fn left_out_by_record(record: &PlayRecord) -> Option<&'static str> {
    if record.autoplay.is_some() {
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
    }
}

/// A play's DDI Normal judgment: as played where it was DDI Normal (and
/// worked out by today's judge), else as judged again before under DDI
/// Normal, else judged again now; and whether it was judged again.
fn under_target(
    entry: &PlayEntry,
    summary: &PlaySummary,
    record: &PlayRecord,
    song: &Song,
    target: &RulesetKey,
) -> (Option<Worked>, bool) {
    let fresh = |w: &Option<Worked>| w.as_ref().filter(|w| !w.is_stale()).cloned();
    if is_target(&record.ruleset) {
        match fresh(&summary.worked) {
            Some(w) => (Some(w), false),
            None => (
                rework(entry, song, &Ask::default()).ok().map(|j| j.worked),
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
                let judged = rework(entry, song, &ask).ok();
                (judged.and_then(|j| j.rejudged).and_then(|r| r.worked), true)
            }
        }
    }
}

/// The plays taken from `plays` over the songs in `songs`, in the order
/// read; the counts of what was read, taken and left out (in a [`Study`]),
/// each chart's facts by digest, and the charts in the order first taken
/// ([`Taken::chart`] indexes them). The study's and round C2's.
struct Taking {
    counts: Study,
    facts: HashMap<ddi_chart::ChartDigest, Option<ChartFacts>>,
    charts: Vec<ddi_chart::ChartDigest>,
    taken: Vec<Taken>,
}

impl Taking {
    fn facts_of(&self, chart: usize) -> &ChartFacts {
        self.facts[&self.charts[chart]].as_ref().unwrap()
    }
}

/// The plays in `plays` taken over the songs in `songs` ([`Taking`]).
fn take(plays: &Path, songs: &[PathBuf]) -> Taking {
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
        match left_out_by_record(&record) {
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
        let (worked, again) = under_target(&entry, &summary, &record, song, &target);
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
    Taking {
        counts: s,
        facts,
        charts,
        taken,
    }
}

/// The study over the plays in `plays` and the songs in `songs`.
fn study(plays: &Path, songs: &[PathBuf]) -> Study {
    let Taking {
        counts: mut s,
        facts,
        charts,
        taken,
    } = take(plays, songs);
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
        let e = last.accuracy - at_level(curve_of(c), median(&others));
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
        remarks: None,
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
        remarks: None,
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
        let (back, _) = placement(&curve, at_level(&curve, x));
        assert!(
            (back - x).abs() < 1e-9 || at_level(&curve, x) == at_level(&curve, back),
            "{x} {back}"
        );
    }
    assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
    assert_eq!(median(&[4.0, 1.0, 2.0, 3.0]), 2.5);
    let e = errors(&[1.0, -3.0]);
    assert_eq!((e.n, e.bias, e.mae), (2, -1.0, 2.0));
}

// Round E5a: the evaluation's rules counted on kept plays.
//
// `DDI_ESTIMATE_PLAYS=<the desktop's plays/ folder>
// DDI_ESTIMATE_SONGS=<songs folders, ':' between> cargo test --release -p
// ddi-director-study --test estimate_plays -- --ignored --nocapture
// estimate_plays_remarks` reads the same plays as `estimate_plays_study`,
// takes the same ones (and leaves out a play whose chart has no
// expectation by part: past the estimator's 3,200 notes), and prints
// aggregates only (none over fewer than three plays): no song, no title,
// no path, no date, no play's own numbers. `DDI_ESTIMATE_REMARKS_OUT=<file>`
// writes them as TSV. Here, in the same file as round E1's study, so that
// a play is read, taken and judged under DDI Normal exactly as there.
//
// For each taken play, in the order played: its judgments rebuilt from its
// log under DDI Normal, each one's points and most as the game's
// evaluation takes them (`ddi_session`'s `judged_of`), the bars closed at
// their ends; the chart's expectation by part (the game's own,
// `ddi_ui::state::expected::make`: `ddi_rating::expected_parts` over the
// battle plan's checkpoints); the usual as the game would have known it then,
// from the plays of that chart taken before this one: the median of the
// last five (round S5c's), of the last ten, and the five shrunk toward the
// chart's expectation at the player's level on the other charts played
// before (`ddi_director_study::expect::shrunk`), each from two plays. Then
// what each rule would have had said, by the study's model
// (`ddi_director_study::heard`: the evaluation's remarks alone, the
// director's spacing, Rough once a stretch; the game's other lines are not
// in it).

/// The rules counted, by name: the fixed bands; S5c's one number; by part;
/// the hybrid; by part and the hybrid with the usual of ten plays and the
/// shrunk one. A rule with no usual reads the fixed bands.
const WAYS: [&str; 8] = [
    "fixed",
    "one number",
    "by part",
    "hybrid",
    "by part, ten plays",
    "hybrid, ten plays",
    "by part, shrunk",
    "hybrid, shrunk",
];

/// A play's result against its usual: under it by more than this (a
/// share), over it by more, or about (PROPOSED: the rule by part's floor
/// for Rough, three points).
const ABOUT: f64 = 0.03;

const SPLITS: [&str; 4] = ["all", "well under", "about", "well over"];

/// How many earlier plays of its chart a play had.
const EARLIER: [&str; 7] = ["0", "1", "2", "3", "4", "5 to 9", "10 or more"];

/// The level bands a usual's placement falls in, for the trend's spread.
const LEVEL_BANDS: [(&str, f64); 4] = [
    ("levels 1 to 3", 4.0),
    ("levels 4 to 6", 7.0),
    ("levels 7 to 8", 9.0),
    ("levels 9 to 10", f64::INFINITY),
];

/// Fewer plays than this and an aggregate is not printed.
const AT_LEAST_PLAYS: usize = 3;

/// What a rule said over a group of plays.
#[derive(Clone, Debug, Default)]
struct Said {
    plays: usize,
    /// Remarks by form (Rough, Even, Strong, On fire).
    forms: [usize; 4],
    with_rough: usize,
    with_praise: usize,
    /// Seconds from the play's first note to its first Rough.
    first_rough: Vec<f64>,
    /// Even remarks said while the trend was under 60%.
    even_under_60: usize,
}

/// The rules counted on kept plays.
#[derive(Debug, Default)]
struct Remarks {
    files: usize,
    left_out: BTreeMap<&'static str, usize>,
    taken: usize,
    /// Taken plays by how many earlier plays of their chart there were.
    earlier: BTreeMap<&'static str, usize>,
    with_usual: usize,
    /// (way, split) -> what it said.
    said: BTreeMap<(usize, usize), Said>,
    /// By level band: (trend - expected) / spread at each bar end, under
    /// the rule by part with the five plays' usual, and each play's mean
    /// of it.
    wander: BTreeMap<&'static str, (Vec<f64>, usize)>,
    /// Plays by the split of their result against the usual.
    split_plays: [usize; 4],
    /// The rebuilt judgments' accuracy against the play's own DDI Normal
    /// accuracy: the largest difference (points), for the record.
    rebuilt_off: f64,
}

/// A taken play as the remarks' study reads it.
struct Kept {
    chart: ddi_chart::ChartDigest,
    time: f64,
    accuracy: f64,
    judged: Vec<ddi_voice_director::Judged>,
    bar_ends: Vec<f64>,
    notes: Vec<f64>,
    end: f64,
    /// The stretches its life was in danger under DDI Normal, where the
    /// session asks the danger comment in a remark's place (review 8).
    danger: Vec<(f64, f64)>,
}

/// A play's judgments under DDI Normal rebuilt from its log, each as the
/// game's evaluation takes it, with its bars' ends, its judged notes'
/// times, its last note's end (song seconds) and its life's danger
/// stretches. (A spot's warning keeps the remarks quiet too, where the
/// play's voice warned of one: that rests on the history the play's
/// trouble spots were read from, which the study does not rebuild.)
fn rebuilt(entry: &PlayEntry, record: &PlayRecord, song: &Song, index: usize) -> Option<Kept> {
    use ddi_session::announcer::evaluation::judged_of;
    let log = PlayLog::decode(&entry.log).ok()?;
    let song = song.shifted(record.song_offset);
    let mut player = Player::new(&song, index, ddi::ruleset(&TARGET), record.options);
    player.start(0.0, log.start);
    if !log.hazards.is_empty() {
        let cells: Vec<ddi_engine::battle::Hazard> = log
            .hazards
            .iter()
            .map(|h| ddi_engine::battle::Hazard {
                tick: ddi_chart::Tick(h.tick),
                lane: h.lane,
            })
            .collect();
        let _ = player.add_hazards(&cells);
    }
    let mut judged = Vec::new();
    // What the game's evaluation is fed.
    let mut take = |player: &Player, events: Vec<ddi_engine::judge::JudgeEvent>| {
        judged.extend(events.iter().filter_map(|ev| judged_of(player, ev)));
    };
    let mut covers = log.covers.iter().peekable();
    for i in &log.inputs {
        while let Some(c) = covers.next_if(|c| c.time <= i.time) {
            player.set_cover_at(c.cover, c.time);
        }
        let events = player.input_at(i.lane, i.pressed, i.time);
        take(&player, events);
    }
    let last = log.inputs.last().map_or(log.start, |i| i.time);
    let events = player.update_at(last.max(player.song_end_time()));
    take(&player, events);
    let events = player.update_at(player.end_time());
    take(&player, events);
    let bars = judged.iter().map(|j| j.bar).max().unwrap_or(0).max(0) as usize + 1;
    let bar_ends = (0..bars)
        .map(|b| player.timing().seconds_at_beat(4.0 * (b as f64 + 1.0)))
        .collect();
    let notes = player
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable)
        .map(|n| n.seconds)
        .collect();
    let end = player.judge().last_end_seconds().unwrap_or(last);
    let fresh = ddi::ruleset(&TARGET);
    let danger = match fresh.gauge.danger_line() {
        Some(line) if !matches!(fresh.fail, ddi_engine::FailPolicy::Off) => {
            ddi_director_study::heard::danger_spans(
                fresh.gauge.life(),
                &player.results().life,
                line,
                f64::INFINITY,
            )
        }
        _ => Vec::new(),
    };
    Some(Kept {
        chart: record.chart.digest,
        time: record.time,
        accuracy: 0.0,
        judged,
        bar_ends,
        notes,
        end,
        danger,
    })
}

/// The rules of [`WAYS`] for a play whose usuals are `m5`, `m10` and
/// `shrunk` (shares) on a chart of expected `levels`.
fn ways(
    levels: &[Vec<ddi_rating::PartPoints>; 10],
    m5: Option<f64>,
    m10: Option<f64>,
    shrunk: Option<f64>,
) -> [ddi_voice_director::Against; 8] {
    use ddi_session::announcer::evaluation::expectation_at as expectation;
    use ddi_voice_director::{Against, Bands, ByPart, Expectation};
    let bands = Bands::default();
    let rule = ByPart::default();
    let e = |u: Option<f64>| u.and_then(|u| expectation(levels, u));
    [
        Against::Fixed(bands.clone()),
        Against::expecting(
            &bands,
            &ddi_director_study::study::v0_rule(),
            m5.map(Expectation::flat),
        ),
        Against::expecting(&bands, &rule, e(m5)),
        Against::hybrid(&bands, &rule, e(m5)),
        Against::expecting(&bands, &rule, e(m10)),
        Against::hybrid(&bands, &rule, e(m10)),
        Against::expecting(&bands, &rule, e(shrunk)),
        Against::hybrid(&bands, &rule, e(shrunk)),
    ]
}

/// The remarks' study over the plays in `plays` and the songs in `songs`.
fn remarks_study(plays: &Path, songs: &[PathBuf]) -> Remarks {
    use ddi_director_study::{expect, heard};
    use ddi_voice_director::{Evaluation, Form};
    let mut s = Remarks::default();
    let (files, unread, kept) = read_plays(plays);
    s.files = files;
    let left = |s: &mut Remarks, why: &'static str| *s.left_out.entry(why).or_default() += 1;
    for _ in 0..unread {
        left(&mut s, "unreadable");
    }
    let mut first = Vec::new();
    for (entry, summary) in kept {
        let Ok(record) = serde_json::from_str::<PlayRecord>(&entry.record) else {
            left(&mut s, "unreadable");
            continue;
        };
        match left_out_by_record(&record) {
            Some(w) => left(&mut s, w),
            None => first.push((entry, summary, record)),
        }
    }
    let wanted = first.iter().map(|(_, _, r)| r.chart.digest).collect();
    let (library, found) = songs_by_digest(songs, &wanted);
    let target = target_key();
    let mut estimated: HashMap<ddi_chart::ChartDigest, bool> = HashMap::new();
    let mut parts: HashMap<ddi_chart::ChartDigest, Option<[Vec<ddi_rating::PartPoints>; 10]>> =
        HashMap::new();
    let mut taken: Vec<Kept> = Vec::new();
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
        if !*estimated
            .entry(digest)
            .or_insert_with(|| ddi_rating::estimate_for_song_select(song, index).is_ok())
        {
            left(&mut s, "no estimate");
            continue;
        }
        let (worked, _) = under_target(&entry, &summary, &record, song, &target);
        let Some(accuracy) = worked
            .as_ref()
            .and_then(|w| w.score.ddi)
            .map(|d| d.accuracy as f64 / 10_000.0)
        else {
            left(&mut s, "no DDI judgment");
            continue;
        };
        // The game's own: the estimator over the spots' parts.
        let levels = parts
            .entry(digest)
            .or_insert_with(|| ddi_ui::state::expected::make(song, index).ok());
        if levels.is_none() {
            left(&mut s, "no expectation by part");
            continue;
        }
        let Some(mut k) = rebuilt(&entry, &record, song, index) else {
            left(&mut s, "unreadable");
            continue;
        };
        k.accuracy = accuracy;
        let (p, m) = k
            .judged
            .iter()
            .fold((0i64, 0i64), |(p, m), j| (p + j.points, m + j.most));
        if m > 0 {
            s.rebuilt_off = s
                .rebuilt_off
                .max((p as f64 / m as f64 - accuracy).abs() * 100.0);
        }
        taken.push(k);
    }
    for w in REASONS.iter().chain(&["no expectation by part"]) {
        s.left_out.entry(w).or_default();
    }
    s.taken = taken.len();
    taken.sort_by(|a, b| a.time.total_cmp(&b.time));
    for e in EARLIER {
        s.earlier.entry(e).or_default();
    }
    let spacing = ddi_voice_director::Rules::default().spacing;
    let rule = Evaluation::default();
    for (i, k) in taken.iter().enumerate() {
        let levels = parts[&k.chart].as_ref().unwrap();
        let before: Vec<&Kept> = taken[..i].iter().filter(|o| o.chart == k.chart).collect();
        let n = before.len();
        let bucket = match n {
            0..=4 => EARLIER[n],
            5..=9 => EARLIER[5],
            _ => EARLIER[6],
        };
        *s.earlier.get_mut(bucket).unwrap() += 1;
        let own: Vec<f64> = before.iter().map(|o| o.accuracy).collect();
        let m5 = expect::usual_of_last(&own, 5);
        let Some(usual) = m5 else { continue };
        s.with_usual += 1;
        let m10 = expect::usual_of_last(&own, 10);
        // The player's level on each other chart played before: the
        // median of its plays' placements.
        let mut elsewhere: BTreeMap<ddi_chart::ChartDigest, Vec<f64>> = BTreeMap::new();
        for o in taken[..i].iter().filter(|o| o.chart != k.chart) {
            if let Some(l) = expect::level_of(parts[&o.chart].as_ref().unwrap(), o.accuracy) {
                elsewhere.entry(o.chart).or_default().push(l);
            }
        }
        let elsewhere: Vec<f64> = elsewhere
            .values()
            .filter_map(|v| expect::median(v))
            .collect();
        let last5 = &own[own.len().saturating_sub(5)..];
        let shrunk = expect::shrunk(last5, &elsewhere, levels).map(|x| x.usual);
        let split = if k.accuracy < usual - ABOUT {
            1
        } else if k.accuracy > usual + ABOUT {
            3
        } else {
            2
        };
        s.split_plays[0] += 1;
        s.split_plays[split] += 1;
        let open = heard::open_at(&k.notes).unwrap_or(f64::INFINITY);
        let first_note = k.notes.iter().copied().fold(f64::INFINITY, f64::min);
        let ends = &k.bar_ends;
        let bar_end = |b: i64| {
            ends.get(usize::try_from(b.max(0)).unwrap_or(0))
                .copied()
                .unwrap_or(f64::INFINITY)
        };
        for (w, against) in ways(levels, m5, m10, shrunk).iter().enumerate() {
            let bars = heard::bars(&rule, against, &k.judged, bar_end);
            // By part with the five plays' usual (an expectation where
            // the levels have a most): what the watch expected at each bar.
            if w == 2
                && matches!(against, ddi_voice_director::Against::ByPart { .. })
                && let Some(band) = expect::level_of(levels, usual).map(|l| band(l, &LEVEL_BANDS))
            {
                let (zs, plays) = s.wander.entry(band).or_default();
                *plays += 1;
                for b in &bars {
                    if let Some(at) = b.expected.filter(|at| at.spread > 0.0) {
                        zs.push((b.trend - at.expected) / at.spread);
                    }
                }
            }
            let said = heard::remarks(&bars, &spacing, open, 1.1, k.end, &k.danger);
            let trend_at = |t: f64| {
                bars.iter()
                    .take_while(|b| b.at <= t + 1e-9)
                    .last()
                    .map(|b| b.trend)
            };
            for sp in [0, split] {
                let c = s.said.entry((w, sp)).or_default();
                c.plays += 1;
                for r in &said {
                    c.forms[r.form as usize] += 1;
                    if r.form == Form::Even && trend_at(r.at).is_some_and(|t| t < 0.60) {
                        c.even_under_60 += 1;
                    }
                }
                if let Some(r) = said.iter().find(|r| r.form == Form::Rough) {
                    c.with_rough += 1;
                    c.first_rough.push(r.at - first_note);
                }
                if said.iter().any(|r| r.form >= Form::Strong) {
                    c.with_praise += 1;
                }
            }
        }
    }
    s
}

/// The remarks' study's printout and its TSV (section, group, measure,
/// value).
fn remarks_report(s: &Remarks) -> (String, String) {
    let mut out = String::new();
    let mut tsv = String::from("section\tgroup\tmeasure\tvalue\n");
    let mut row = |sec: &str, g: &str, m: &str, v: String| {
        let _ = writeln!(tsv, "{sec}\t{g}\t{m}\t{v}");
    };
    let enough = |n: usize| n >= AT_LEAST_PLAYS;
    let _ = writeln!(
        out,
        "== the evaluation's rules ({}, {}, {}) on kept plays, judged under DDI Normal; the study's model of what is said (remarks alone)",
        ddi_voice_director::EVALUATION,
        ddi_voice_director::BY_PART,
        ddi_voice_director::HYBRID
    );
    let left: Vec<String> = s.left_out.iter().map(|(w, n)| format!("{w} {n}")).collect();
    let _ = writeln!(
        out,
        "plays: {} kept, {} taken; left out: {}",
        s.files,
        s.taken,
        left.join(", ")
    );
    row("counts", "all", "kept", s.files.to_string());
    row("counts", "all", "taken", s.taken.to_string());
    for (w, n) in &s.left_out {
        row("left out", w, "plays", n.to_string());
    }
    let earlier: Vec<String> = s.earlier.iter().map(|(e, n)| format!("{e} {n}")).collect();
    let _ = writeln!(
        out,
        "taken plays by earlier plays of their chart: {}; with a usual (two or more): {}",
        earlier.join(", "),
        s.with_usual
    );
    for (e, n) in &s.earlier {
        row("earlier plays", e, "plays", n.to_string());
    }
    row("counts", "all", "with a usual", s.with_usual.to_string());
    let _ = writeln!(
        out,
        "rebuilt judgments against the plays' own DDI Normal accuracy: at most {:.3} points apart",
        s.rebuilt_off
    );
    row(
        "counts",
        "all",
        "rebuilt accuracy off at most (points)",
        format!("{:.4}", s.rebuilt_off),
    );
    let _ = writeln!(
        out,
        "plays with a usual by their result against it (cut {} points): {}",
        ABOUT * 100.0,
        SPLITS
            .iter()
            .zip(s.split_plays)
            .map(|(n, c)| format!("{n} {c}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    for (n, c) in SPLITS.iter().zip(s.split_plays) {
        row("split", n, "plays", c.to_string());
    }
    for (sp, split) in SPLITS.iter().enumerate() {
        let _ = writeln!(
            out,
            "{split}: remarks a play (Rough / Even / Strong / On fire); plays told Rough, praised; median seconds to the first Rough; Even under 60% a hundred plays"
        );
        for (w, way) in WAYS.iter().enumerate() {
            let Some(c) = s.said.get(&(w, sp)) else {
                continue;
            };
            if !enough(c.plays) {
                let _ = writeln!(out, "  {way}: fewer than {AT_LEAST_PLAYS} plays");
                continue;
            }
            let n = c.plays as f64;
            let per: Vec<String> = c
                .forms
                .iter()
                .map(|f| format!("{:.2}", *f as f64 / n))
                .collect();
            let first = if enough(c.first_rough.len()) {
                format!("{:.0} s", median(&c.first_rough))
            } else {
                "-".into()
            };
            let _ = writeln!(
                out,
                "  {way}: {} plays; {}; Rough {:.0}%, praised {:.0}%; first Rough {first}; Even under 60% {:.1}",
                c.plays,
                per.join(" / "),
                100.0 * c.with_rough as f64 / n,
                100.0 * c.with_praise as f64 / n,
                100.0 * c.even_under_60 as f64 / n
            );
            let g = format!("{split}: {way}");
            row("said", &g, "plays", c.plays.to_string());
            for (f, name) in ["Rough", "Even", "Strong", "On fire"].iter().enumerate() {
                row("said", &g, &format!("{name} a play"), per[f].clone());
            }
            row(
                "said",
                &g,
                "plays told Rough (%)",
                format!("{:.1}", 100.0 * c.with_rough as f64 / n),
            );
            row(
                "said",
                &g,
                "plays praised (%)",
                format!("{:.1}", 100.0 * c.with_praise as f64 / n),
            );
            row("said", &g, "median s to the first Rough", first);
            row(
                "said",
                &g,
                "Even under 60% a hundred plays",
                format!("{:.1}", 100.0 * c.even_under_60 as f64 / n),
            );
        }
    }
    let _ = writeln!(
        out,
        "how a trend wanders: (trend - expected) / the expectation's spread at bar ends, by part with the five plays' usual (1.0: as the CPU's)"
    );
    for (b, (zs, plays)) in &s.wander {
        if !enough(*plays) || zs.len() < 2 {
            let _ = writeln!(out, "  {b}: fewer than {AT_LEAST_PLAYS} plays");
            continue;
        }
        let mean = zs.iter().sum::<f64>() / zs.len() as f64;
        let _ = writeln!(
            out,
            "  {b}: {plays} plays, {} bar ends: SD {:.2}, mean {:+.2}",
            zs.len(),
            sd(zs),
            mean
        );
        row("wander", b, "plays", plays.to_string());
        row("wander", b, "bar ends", zs.len().to_string());
        row("wander", b, "SD", format!("{:.3}", sd(zs)));
        row("wander", b, "mean", format!("{mean:.3}"));
    }
    (out, tsv)
}

#[test]
#[ignore = "a study: counts what each evaluation rule would have said on a person's kept plays"]
fn estimate_plays_remarks() {
    let Some(plays) = std::env::var_os("DDI_ESTIMATE_PLAYS") else {
        println!("DDI_ESTIMATE_PLAYS names no plays folder: nothing to read");
        return;
    };
    let mut songs = vec![bundled_songs()];
    if let Some(dirs) = std::env::var_os("DDI_ESTIMATE_SONGS") {
        songs.extend(std::env::split_paths(&dirs));
    }
    let (out, tsv) = remarks_report(&remarks_study(Path::new(&plays), &songs));
    print!("{out}");
    if let Some(path) = std::env::var_os("DDI_ESTIMATE_REMARKS_OUT") {
        std::fs::write(path, tsv).unwrap();
    }
}

/// Round E5a: a few CPU plays of one chart, kept in a folder of their
/// own: the remarks' study takes them, rebuilds each one's judgments to
/// its own accuracy, gives a usual from the third play on, has by part
/// and the hybrid tell the weak plays after strong ones Rough, splits
/// and counts every play once, and prints nothing that names a song.
#[test]
fn the_remarks_study_counts_cpu_plays() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("estimate-remarks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let charts = bundled_single();
    let pick = |song: &str, difficulty: &str| {
        charts
            .iter()
            .find(|(id, s, i)| id == song && s.charts[*i].difficulty.name() == difficulty)
            .unwrap()
    };
    let (id, song, index) = pick("beatucada", "Medium");
    let ddi = target_key();
    let mut time = 1_700_000_000_000.0;
    // Four plays at level 8, then two at level 3 (well under), then one
    // quit (left out).
    for (k, level) in [7, 7, 7, 7, 2, 2].into_iter().enumerate() {
        time += 60_000.0;
        keep_cpu_play(
            &dir,
            id,
            song,
            *index,
            level,
            k as u64 + 11,
            &ddi,
            PlayOptions::default(),
            Ending::Finished,
            false,
            time,
        );
    }
    keep_cpu_play(
        &dir,
        id,
        song,
        *index,
        7,
        99,
        &ddi,
        PlayOptions::default(),
        Ending::Quit,
        false,
        time + 60_000.0,
    );
    let s = remarks_study(&dir, &[bundled_songs()]);
    assert_eq!((s.files, s.taken, s.with_usual), (7, 6, 4));
    assert_eq!(s.left_out["quit"], 1);
    assert_eq!(s.earlier["0"] + s.earlier["1"], 2);
    // The rebuilt judgments give each play's own DDI Normal accuracy.
    assert!(s.rebuilt_off < 0.01, "{}", s.rebuilt_off);
    // The two at level 3 are well under the level-8 usual (a level-8
    // play may be too: the CPU strays); none is well over it.
    assert_eq!(s.split_plays[0], 4);
    assert!(
        s.split_plays[1] >= 2 && s.split_plays[3] == 0,
        "{:?}",
        s.split_plays
    );
    assert_eq!(s.split_plays[1] + s.split_plays[2], 4);
    let split = |w: usize, sp: usize| s.said.get(&(w, sp)).cloned().unwrap_or_default();
    // By part and the hybrid tell the weak plays Rough; a play about its
    // usual hears no Rough from them.
    for w in [2, 3] {
        assert!(split(w, 1).with_rough >= 2, "{}", WAYS[w]);
        assert_eq!(split(w, 2).with_rough, 0, "{}", WAYS[w]);
    }
    // The hybrid praises at least where by part does, and says the same
    // Rough remarks.
    for sp in 0..4 {
        assert!(split(3, sp).with_praise >= split(2, sp).with_praise);
        assert_eq!(split(3, sp).forms[0], split(2, sp).forms[0]);
    }
    // Split by split, the plays add up to all.
    for (w, way) in WAYS.iter().enumerate() {
        let parts: usize = (1..4).map(|sp| split(w, sp).plays).sum();
        assert_eq!(parts, split(w, 0).plays, "{way}");
        let forms: usize = (1..4)
            .map(|sp| split(w, sp).forms.iter().sum::<usize>())
            .sum();
        assert_eq!(forms, split(w, 0).forms.iter().sum::<usize>(), "{way}");
    }
    // Every rule counted every play with a usual.
    for w in 0..WAYS.len() {
        assert_eq!(s.said[&(w, 0)].plays, 4, "{}", WAYS[w]);
    }
    assert!(s.wander.values().map(|(_, n)| n).sum::<usize>() == 4);
    let (out, tsv) = remarks_report(&s);
    for name in [
        "eatucada",
        "Medium",
        "assets",
        "songs",
        &dir.to_string_lossy(),
    ] {
        assert!(!out.contains(name) && !tsv.contains(name), "{name}");
    }
    assert!(out.contains("hybrid, shrunk"));
    // Made again: the same.
    let again = remarks_study(&dir, &[bundled_songs()]);
    assert_eq!(remarks_report(&again).1, tsv);
    let _ = std::fs::remove_dir_all(&dir);
}

// Round C2: a player's level on the estimate's scale from their kept plays
// (`estimate_plays_level`), in a module of its own beside this file
// (`estimate_plays/level.rs`) that reads, takes and places plays with this
// file's own `take` and `placement`, and makes its made-up plays with
// `keep_cpu_play`.
#[path = "estimate_plays/level.rs"]
mod level;
