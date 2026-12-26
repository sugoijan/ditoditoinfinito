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
//! only, none of fewer than [`AT_LEAST_PLAYS`] plays, nor what gives such
//! a one back taken away from the whole ([`printed`]): no song, no path,
//! no date, no play of its own.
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
use ddi_engine::cpu::{
    CPU_LEVELS_V2, CpuPlay, MINE_RESPONSE_V0, Plan, SKILL_NAMES, Skills, Strength,
};
use ddi_engine::player::{PlayOptions, Player};
use ddi_engine::rules::ddi::{self, DdiOptions, Difficulty};
use ddi_engine::transform::Turn;
use ddi_library::manifest::{ChartEstimate, ProfileSpoke};
// A play placed on a curve of the ten levels, and the curve read at a
// level (the expected accuracy there): the game's own.
use ddi_rating::{at_level, placement};
// Whether a play was judged as the estimate is: the game's own.
use ddi_ui::state::expected::level::reads as is_target;
use ddi_ui::state::history::{
    Ask, Ending, PlayEntry, PlayLog, PlayRecord, PlaySummary, RulesetKey, Worked, new_entry,
    play_id, replay, rework,
};
use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

// The songs' and the kept plays' reading, the achievements' tool's too.
#[path = "../../ui/tests/kept/mod.rs"]
mod kept;
use kept::{
    Charts, bundled, chart_key, empty_or_new, logged, made_up_record, read_folder, simfiles,
    write_folder,
};

/// DDI Normal, Boos off, Practice on: what the estimate is of.
const TARGET: DdiOptions = DdiOptions {
    difficulty: Difficulty::Normal,
    boos: false,
    practice: true,
};

fn target_key() -> RulesetKey {
    ddi::ruleset(&TARGET).key()
}

/// The fewest plays (or charts, where a chart gives one number) the tools
/// print a number of; a smaller group's line says a dash and how many it
/// has ([`withheld`]). The tools promise no play's own number, and a line
/// says up to five of its group (a median, two quartiles and two
/// percentiles; two means and three percentiles): of five plays or fewer
/// they give every play's back, and a median of three alone is one play's.
/// From six there are more plays than numbers said of them. A median of
/// more may still be the value of one of its plays: which, nothing says.
const AT_LEAST_PLAYS: usize = 6;

fn enough(n: usize) -> bool {
    n >= AT_LEAST_PLAYS
}

/// Which groups' numbers are printed, of a split into groups of `counts`
/// plays (or charts) where the same numbers are printed of the whole: each
/// group's that is [`enough`]; but where those left out are together fewer
/// than [`AT_LEAST_PLAYS`], the whole less the groups printed would give
/// their numbers back, and the smallest group left is withheld too (the
/// first of two of one size). Every group's count is printed all the same.
fn printed(counts: &[usize]) -> Vec<bool> {
    let mut printed: Vec<bool> = counts.iter().map(|&n| enough(n)).collect();
    let left_out: usize = counts.iter().filter(|&&n| !enough(n)).sum();
    if left_out > 0 && !enough(left_out) {
        let groups = (0..counts.len()).filter(|&i| printed[i]);
        if let Some(smallest) = groups.min_by_key(|&i| counts[i]) {
            printed[smallest] = false;
        }
    }
    printed
}

/// What stands in the place of the numbers of `n` `what` (plays, charts):
/// too few to print ([`AT_LEAST_PLAYS`]), or those that would give too few
/// others' back ([`printed`]).
fn withheld(n: usize, what: &str) -> String {
    let beside = if enough(n) { "beside a group of " } else { "" };
    format!("- ({what}: {n}, {beside}fewer than {AT_LEAST_PLAYS})")
}

/// `value` as a TSV row has it: a dash where it is not `printed`.
fn tsv_of(printed: bool, value: String) -> String {
    if printed { value } else { "-".into() }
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
    /// Its group in each split of the charts, the splits in one order.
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
    /// Over the plays of the charts with two or more, this many.
    within_chart_sd: f64,
    within_chart_plays: usize,
    across_charts_sd: f64,
    /// Held out: the estimate's prediction and no expectation, every
    /// chart; then the three on the charts with earlier plays.
    estimate: Errors,
    none: Errors,
    estimate_repeat: Errors,
    earlier: Errors,
    none_repeat: Errors,
    groups: BTreeMap<&'static str, Group>,
}

/// A group of the charts, one of those a split makes of them all
/// ([`ChartFacts::groups`]).
#[derive(Clone, Copy, Debug, Default)]
struct Group {
    split: usize,
    /// The estimate's held-out errors.
    held_out: Errors,
    /// The placements' median and count.
    median: f64,
    plays: usize,
}

/// The plays kept in `dir` ([`read_folder`]), each with its summary: how
/// many files there were, how many of them did not read, and the plays.
fn read_plays(dir: &Path) -> (usize, usize, Vec<(PlayEntry, PlaySummary)>) {
    let (files, read) = read_folder(dir);
    let plays: Vec<_> = read
        .into_iter()
        .filter_map(|(entry, summary)| Some((entry, summary?)))
        .collect();
    (files, files - plays.len(), plays)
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
    let mut library = Charts::default();
    library.add_folders(songs, &wanted);
    let mut facts: HashMap<ddi_chart::ChartDigest, Option<ChartFacts>> = HashMap::new();
    let mut charts: Vec<ddi_chart::ChartDigest> = Vec::new();
    let mut taken: Vec<Taken> = Vec::new();
    let target = target_key();
    for (entry, summary, record) in first {
        let digest = record.chart.digest;
        let Some((song, index)) = library.find(digest) else {
            left(&mut s, "chart not found");
            continue;
        };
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
        s.within_chart_plays += v.len();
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
        for (split, g) in groups_of(t.chart).into_iter().enumerate() {
            s.groups.entry(g).or_default().split = split;
            placed.entry(g).or_default().push(t.level);
        }
    }
    for (name, g) in &mut s.groups {
        let levels = &placed[name];
        g.held_out = by_group.get(name).map(|v| errors(v)).unwrap_or_default();
        (g.median, g.plays) = (median(levels), levels.len());
    }
    s
}

/// How a report begins, after its title: the plays kept, taken (of how
/// many charts, where it says) and left out by reason, and the same as the
/// TSV's rows.
fn report_head(
    out: &mut String,
    row: &mut impl FnMut(&str, &str, &str, String),
    (files, taken, charts): (usize, usize, Option<usize>),
    left_out: &[(&str, usize)],
) {
    let left: Vec<String> = left_out.iter().map(|(w, n)| format!("{w} {n}")).collect();
    let of = charts.map_or(String::new(), |c| format!(", of {c} charts"));
    let _ = writeln!(
        out,
        "plays: {files} kept, {taken} taken{of}; left out: {}",
        left.join(", ")
    );
    row("counts", "all", "kept", files.to_string());
    row("counts", "all", "taken", taken.to_string());
    if let Some(c) = charts {
        row("counts", "all", "charts", c.to_string());
    }
    for (w, n) in left_out {
        row("left out", w, "plays", n.to_string());
    }
}

/// The plays left out by reason, in [`REASONS`]' order.
fn by_reason(left_out: &BTreeMap<&'static str, usize>) -> Vec<(&'static str, usize)> {
    REASONS
        .iter()
        .map(|w| (*w, left_out.get(w).copied().unwrap_or(0)))
        .collect()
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
    let taking = (s.files, s.taken, None);
    report_head(&mut out, &mut row, taking, &by_reason(&s.left_out));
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
    let placements = if enough(s.taken) {
        format!(
            "below level 1 {}, {}, above level 10 {}",
            s.below,
            hist.join(", "),
            s.above
        )
    } else {
        withheld(s.taken, "plays")
    };
    let _ = writeln!(
        out,
        "placement (the CPU level whose expected accuracy on the chart's curve is the play's): {placements}"
    );
    let count = |n: usize| tsv_of(enough(s.taken), n.to_string());
    row("placement", "all", "below level 1", count(s.below));
    for (i, n) in s.histogram.iter().enumerate() {
        let level = format!("level {}-{}", i + 1, i + 2);
        row("placement", "all", &level, count(*n));
    }
    row("placement", "all", "above level 10", count(s.above));
    let or_withheld = |printed: bool, n: usize, what: &str, text: String| {
        if printed { text } else { withheld(n, what) }
    };
    let (q1, q3) = s.level_quartiles;
    let _ = writeln!(
        out,
        "placement: median {}; SD within a chart {} (charts with two plays or more), SD of the charts' medians {}",
        or_withheld(
            enough(s.taken),
            s.taken,
            "plays",
            format!("{:.2}, quartiles {q1:.2} / {q3:.2}", s.level_median)
        ),
        or_withheld(
            enough(s.within_chart_plays),
            s.within_chart_plays,
            "plays",
            format!("{:.2} levels", s.within_chart_sd)
        ),
        or_withheld(
            enough(s.charts),
            s.charts,
            "charts",
            format!("{:.2}", s.across_charts_sd)
        )
    );
    for (m, n, v) in [
        ("median", s.taken, s.level_median),
        ("quartile 1", s.taken, q1),
        ("quartile 3", s.taken, q3),
        ("SD within a chart", s.within_chart_plays, s.within_chart_sd),
        ("SD of the charts' medians", s.charts, s.across_charts_sd),
    ] {
        row("placement", "all", m, tsv_of(enough(n), format!("{v:.3}")));
    }
    let e = |x: &Errors, printed: bool| {
        if !printed {
            return withheld(x.n, "plays");
        }
        format!(
            "n {}, bias {:+.2}, MAE {:.2}, RMSE {:.2}",
            x.n, x.bias, x.mae, x.rmse
        )
    };
    let mut errs = |g: &str, x: &Errors, printed: bool| {
        row("held out", g, "n", x.n.to_string());
        for (m, v) in [("bias", x.bias), ("MAE", x.mae), ("RMSE", x.rmse)] {
            row("held out", g, m, tsv_of(printed, format!("{v:.3}")));
        }
    };
    let every = enough(s.estimate.n);
    // The charts played once are the rest of them, though no line's.
    let once = s.estimate.n - s.estimate_repeat.n;
    let repeats = printed(&[s.estimate_repeat.n, once])[0];
    let _ = writeln!(
        out,
        "held out, each chart's latest play (actual minus predicted, accuracy points):"
    );
    let _ = writeln!(
        out,
        "  the estimate (the median level on the other charts, read through the chart's curve): {}",
        e(&s.estimate, every)
    );
    let _ = writeln!(
        out,
        "  no expectation (the median accuracy on the other charts): {}",
        e(&s.none, every)
    );
    let _ = writeln!(out, "  on the charts with earlier plays:");
    let estimate = e(&s.estimate_repeat, repeats);
    let _ = writeln!(out, "    the estimate: {estimate}");
    let _ = writeln!(
        out,
        "    the median of the chart's last five earlier plays: {}",
        e(&s.earlier, enough(s.earlier.n))
    );
    let none = e(&s.none_repeat, repeats);
    let _ = writeln!(out, "    no expectation: {none}");
    errs("the estimate", &s.estimate, every);
    errs("no expectation", &s.none, every);
    errs(
        "the estimate, charts with earlier plays",
        &s.estimate_repeat,
        repeats,
    );
    errs("the chart's earlier plays", &s.earlier, enough(s.earlier.n));
    errs(
        "no expectation, charts with earlier plays",
        &s.none_repeat,
        repeats,
    );
    let _ = writeln!(
        out,
        "where it fails (the estimate's held-out errors; the placements' median over every taken play):"
    );
    // Which groups' numbers are printed, their split's counts as `n` has
    // them.
    let groups_printed = |n: fn(&Group) -> usize| {
        let mut splits: BTreeMap<usize, Vec<(&str, usize)>> = BTreeMap::new();
        for (name, g) in &s.groups {
            splits.entry(g.split).or_default().push((*name, n(g)));
        }
        let of_split = |groups: Vec<(&'static str, usize)>| {
            let counts: Vec<usize> = groups.iter().map(|g| g.1).collect();
            groups.into_iter().map(|g| g.0).zip(printed(&counts))
        };
        let all: BTreeMap<&str, bool> = splits.into_values().flat_map(of_split).collect();
        all
    };
    let held_out = groups_printed(|g| g.held_out.n);
    let placed = groups_printed(|g| g.plays);
    for (name, g) in &s.groups {
        let (x, n) = (&g.held_out, g.plays);
        let (held_out, placed) = (held_out[name], placed[name]);
        let median = format!("{:.2} of {n} plays", g.median);
        let median = or_withheld(placed, n, "plays", median);
        let errors = e(x, held_out);
        let _ = writeln!(out, "  {name}: {errors}; placement median {median}");
        row("by group", name, "held-out n", x.n.to_string());
        for (m, v) in [("held-out bias", x.bias), ("held-out MAE", x.mae)] {
            row("by group", name, m, tsv_of(held_out, format!("{v:.3}")));
        }
        let median = tsv_of(placed, format!("{:.3}", g.median));
        row("by group", name, "placement median", median);
        row("by group", name, "plays", n.to_string());
    }
    (out, tsv)
}

fn bundled_songs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs")
}

/// What `study` prints and writes of the plays in the folder `plays`, over
/// the bundled songs and those in the folders `songs` lists; none without
/// a plays folder.
fn tool(
    plays: Option<OsString>,
    songs: Option<OsString>,
    study: impl FnOnce(&Path, &[PathBuf]) -> (String, String),
) -> Option<(String, String)> {
    let plays = plays?;
    let mut dirs = vec![bundled_songs()];
    if let Some(d) = songs {
        dirs.extend(std::env::split_paths(&d));
    }
    Some(study(Path::new(&plays), &dirs))
}

/// An opt-in tool: [`tool`] over the folders `DDI_ESTIMATE_PLAYS` and
/// `DDI_ESTIMATE_SONGS` name, printed, and its TSV written to the file the
/// variable `out_var` names.
fn run_tool(out_var: &str, study: impl FnOnce(&Path, &[PathBuf]) -> (String, String)) {
    let plays = std::env::var_os("DDI_ESTIMATE_PLAYS");
    let songs = std::env::var_os("DDI_ESTIMATE_SONGS");
    let Some((out, tsv)) = tool(plays, songs, study) else {
        println!("DDI_ESTIMATE_PLAYS names no plays folder: nothing to read");
        return;
    };
    print!("{out}");
    if let Some(path) = std::env::var_os(out_var) {
        std::fs::write(path, tsv).unwrap();
    }
}

#[test]
#[ignore = "a study: prints the DDI estimate beside a person's kept plays"]
fn estimate_plays_study() {
    run_tool("DDI_ESTIMATE_OUT", |plays, songs| {
        report(&study(plays, songs))
    });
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
    let log = PlayLog {
        start: 0.0,
        inputs: logged(&presses),
        ..Default::default()
    };
    let results = replay(song, index, rules, &options, &log);
    let chart = chart_key(song_id, song, index);
    let record = made_up_record(chart, rules, options, ended, autoplay, time);
    let (entry, _) = new_entry(play_id(time, seed as u32), &record, &log, &results).unwrap();
    write_folder(dir, &[entry]);
}

/// Every bundled original Single chart: (song folder, song, index).
fn bundled_single() -> Vec<(String, Song, usize)> {
    let mut out = Vec::new();
    for (id, song) in bundled() {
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
    let record = made_up_record(
        chart_key(id, song, double),
        &ddi,
        PlayOptions::default(),
        Ending::Finished,
        false,
        next(),
    );
    let (entry, _) = new_entry(play_id(record.time, 9), &record, &log, &results).unwrap();
    write_folder(&dir, &[entry]);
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
    let mut library = Charts::default();
    library.add_folders(
        &[bundled_songs()],
        &picked.iter().map(|(_, s, i)| s.chart_digest(*i)).collect(),
    );
    for (_, song, index) in picked {
        let (found, i) = library.find(song.chart_digest(*index)).unwrap();
        let curve = chart_facts(found, i).unwrap().curve;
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

/// `n` made-up songs (16 at most) of one Single chart each, in a songs
/// folder of their own under `root`: each the same slow eighths in another
/// order, but the last, alone of twice the notes at twice the tempo, with
/// a mine and a hold.
fn songs_and_an_odd_one(root: &Path, n: usize) -> (PathBuf, Vec<(String, Song, usize)>) {
    let songs = root.join("songs");
    let mut read = Vec::new();
    for i in 0..n {
        let odd = i + 1 == n;
        // Which pairs of a measure's notes are the other two lanes: the
        // bits of the song's number.
        let lane = |k: usize| (k + (i >> (k / 2) & 1) * 2) % 4;
        let mut measures: Vec<String> = (0..24)
            .map(|m| {
                let rows = (0..if odd { 16 } else { 8 }).map(|k| {
                    let at = lane(k + m);
                    (0..4).map(|l| if l == at { '1' } else { '0' }).collect()
                });
                rows.collect::<Vec<String>>().join("\n")
            })
            .collect();
        if odd {
            measures.push("2000\n0000\n3000\n000M".into());
        }
        let (bpm, meter) = if odd { (120, 10) } else { (60, 4) };
        let id = format!("made-up-{i}");
        let file = songs.join(&id).join("song.sm");
        std::fs::create_dir_all(songs.join(&id)).unwrap();
        let text = format!(
            "#TITLE:{id};#OFFSET:0;#BPMS:0={bpm};#NOTES:dance-single::Medium:{meter}::{};",
            measures.join(",\n")
        );
        std::fs::write(&file, text).unwrap();
        read.push((id, kept::read_song(&file).unwrap(), 0));
    }
    (songs, read)
}

/// The values a study's TSV has of `group` in `section`, by measure.
fn values(tsv: &str, section: &str, group: &str) -> BTreeMap<String, String> {
    let of_group = format!("{section}\t{group}\t");
    let rows = tsv.lines().filter_map(|l| l.strip_prefix(&of_group));
    rows.map(|r| r.split_once('\t').unwrap())
        .map(|(m, v)| (m.to_owned(), v.to_owned()))
        .collect()
}

/// Which of a split's groups are printed: those of six or more, but the
/// smallest of them where the others' numbers, taken from the whole's,
/// would leave those of fewer than six.
#[test]
fn a_split_prints_no_group_that_gives_a_small_one_back() {
    for (counts, expected) in [
        (&[1, 6][..], &[false, false][..]),
        (&[5, 40], &[false, false]),
        (&[6, 6], &[true, true]),
        (&[0, 7], &[false, true]),
        (&[20, 1, 9, 30], &[true, false, false, true]),
        // Two left out that are too few together, and two that are not.
        (&[2, 3, 8, 7], &[false, false, true, false]),
        (&[3, 3, 8, 7], &[false, false, true, true]),
        (&[1, 7, 7], &[false, false, true]),
        (&[2, 3], &[false, false]),
        (&[], &[]),
    ] {
        assert_eq!(printed(counts), expected, "{counts:?}");
    }
    assert_eq!(withheld(5, "plays"), "- (plays: 5, fewer than 6)");
    assert_eq!(
        withheld(6, "plays"),
        "- (plays: 6, beside a group of fewer than 6)"
    );
}

/// One chart unlike the eleven others, and one play unlike the six others
/// with a usual: the numbers of the many are withheld with the one's,
/// which the whole's would give back, and every count is printed.
#[test]
fn the_studies_give_no_small_group_back_from_the_whole() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("estimate-back-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let (songs, charts) = songs_and_an_odd_one(&root, 12);
    let songs = [songs];
    let mut time = 1_700_000_000_000.0;
    let mut keep = |dir: &Path, c: usize, level: usize| {
        time += 60_000.0;
        let (id, song, index) = &charts[c];
        let (rules, options) = (target_key(), PlayOptions::default());
        let ended = Ending::Finished;
        keep_cpu_play(
            dir, id, song, *index, level, 1, &rules, options, ended, false, time,
        );
    };

    // Every chart once; then again, all but the last.
    let plays = root.join("plays");
    (0..12).chain(0..11).for_each(|c| keep(&plays, c, 7));
    let s = study(&plays, &songs);
    let (out, tsv) = report(&s);
    let whole = values(&tsv, "held out", "the estimate");
    assert_eq!(whole["n"], "12");
    assert!(whole["bias"].contains('.'), "{whole:?}");
    for (group, held_out, plays) in [("with mines", "1", "1"), ("no mines", "11", "22")] {
        let g = values(&tsv, "by group", group);
        assert_eq!((&*g["held-out n"], &*g["plays"]), (held_out, plays));
        for m in ["held-out bias", "held-out MAE", "placement median"] {
            assert_eq!(g[m], "-", "{group}: {m}");
        }
    }
    assert!(out.contains(&withheld(11, "plays")), "{out}");
    // A split that does not part them is printed; no other is.
    for (name, g) in &s.groups {
        let g_printed = values(&tsv, "by group", name)["held-out bias"] != "-";
        assert_eq!(g_printed, g.held_out.n == 12, "{name}");
    }
    assert!(s.groups.values().any(|g| g.held_out.n == 12));
    // The charts with earlier plays: all but one, then all.
    let repeats = |tsv: &str| {
        ["the estimate", "no expectation"]
            .map(|g| values(tsv, "held out", &format!("{g}, charts with earlier plays")))
            .map(|v| (v["n"].clone(), v["bias"] != "-"))
    };
    assert_eq!(repeats(&tsv), [("11".into(), false), ("11".into(), false)]);
    keep(&plays, 11, 7);
    let (_, tsv) = report(&study(&plays, &songs));
    assert_eq!(repeats(&tsv), [("12".into(), true), ("12".into(), true)]);

    // The remarks: one chart, the same strong play eight times (six with a
    // usual, about it), then a weak one, well under it.
    let plays = root.join("remarks");
    let levels = [7, 7, 7, 7, 7, 7, 7, 7, 0];
    levels.iter().for_each(|&level| keep(&plays, 0, level));
    let s = remarks_study(&plays, &songs);
    assert_eq!(s.split_plays, [7, 1, 6, 0]);
    let (out, tsv) = remarks_report(&s);
    for way in WAYS {
        let said = |split: &str| values(&tsv, "said", &format!("{split}: {way}"));
        assert!(said("all")["Even a play"].contains('.'), "{way}");
        assert!(said("well under").is_empty() && said("about").is_empty());
        for n in [1, 6] {
            let line = format!("  {way}: {}\n", withheld(n, "plays"));
            assert!(out.contains(&line), "{line}{out}");
        }
    }
    assert_eq!(values(&tsv, "split", "about")["plays"], "6");
    let _ = std::fs::remove_dir_all(&root);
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
// aggregates only (none of fewer than `AT_LEAST_PLAYS` plays, nor what
// gives such a one back: `printed`): no song, no title, no path, no date,
// no play's own numbers. `DDI_ESTIMATE_REMARKS_OUT=<file>`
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
    let mut library = Charts::default();
    library.add_folders(songs, &wanted);
    let target = target_key();
    let mut estimated: HashMap<ddi_chart::ChartDigest, bool> = HashMap::new();
    let mut parts: HashMap<ddi_chart::ChartDigest, Option<[Vec<ddi_rating::PartPoints>; 10]>> =
        HashMap::new();
    let mut taken: Vec<Kept> = Vec::new();
    for (entry, summary, record) in first {
        let digest = record.chart.digest;
        let Some((song, index)) = library.find(digest) else {
            left(&mut s, "chart not found");
            continue;
        };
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
    let _ = writeln!(
        out,
        "== the evaluation's rules ({}, {}, {}) on kept plays, judged under DDI Normal; the study's model of what is said (remarks alone)",
        ddi_voice_director::EVALUATION,
        ddi_voice_director::BY_PART,
        ddi_voice_director::HYBRID
    );
    let left: Vec<(&str, usize)> = s.left_out.iter().map(|(w, n)| (*w, *n)).collect();
    report_head(&mut out, &mut row, (s.files, s.taken, None), &left);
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
        "rebuilt judgments against the plays' own DDI Normal accuracy: {}",
        if enough(s.taken) {
            format!("at most {:.3} points apart", s.rebuilt_off)
        } else {
            withheld(s.taken, "plays")
        }
    );
    row(
        "counts",
        "all",
        "rebuilt accuracy off at most (points)",
        tsv_of(enough(s.taken), format!("{:.4}", s.rebuilt_off)),
    );
    let _ = writeln!(
        out,
        "plays with a usual by their result against it (cut {} points): {}",
        ABOUT * 100.0,
        if enough(s.split_plays[0]) {
            SPLITS
                .iter()
                .zip(s.split_plays)
                .map(|(n, c)| format!("{n} {c}"))
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            withheld(s.split_plays[0], "plays")
        }
    );
    for (n, c) in SPLITS.iter().zip(s.split_plays) {
        let plays = tsv_of(enough(s.split_plays[0]), c.to_string());
        row("split", n, "plays", plays);
    }
    // Whether a way's numbers over a split's plays are printed, the plays
    // counted as `n` has them: every play's, or one of the three they
    // split into.
    let said_printed = |w: usize, sp: usize, n: fn(&Said) -> usize| {
        let of = |sp: usize| s.said.get(&(w, sp)).map_or(0, n);
        match sp {
            0 => enough(of(0)),
            _ => printed(&[of(1), of(2), of(3)])[sp - 1],
        }
    };
    for (sp, split) in SPLITS.iter().enumerate() {
        let _ = writeln!(
            out,
            "{split}: remarks a play (Rough / Even / Strong / On fire); plays told Rough, praised; median seconds to the first Rough; Even under 60% a hundred plays"
        );
        for (w, way) in WAYS.iter().enumerate() {
            let Some(c) = s.said.get(&(w, sp)) else {
                continue;
            };
            if !said_printed(w, sp, |c| c.plays) {
                let _ = writeln!(out, "  {way}: {}", withheld(c.plays, "plays"));
                continue;
            }
            let n = c.plays as f64;
            let per: Vec<String> = c
                .forms
                .iter()
                .map(|f| format!("{:.2}", *f as f64 / n))
                .collect();
            let told = c.first_rough.len();
            let first_s = format!("{:.0} s", median(&c.first_rough));
            let first_printed = said_printed(w, sp, |c| c.first_rough.len());
            let first = if first_printed {
                first_s.clone()
            } else {
                withheld(told, "plays")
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
            row(
                "said",
                &g,
                "median s to the first Rough",
                tsv_of(first_printed, first_s),
            );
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
            let few = if enough(*plays) {
                format!("- ({} bar ends)", zs.len())
            } else {
                withheld(*plays, "plays")
            };
            let _ = writeln!(out, "  {b}: {few}");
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
    run_tool("DDI_ESTIMATE_REMARKS_OUT", |plays, songs| {
        remarks_report(&remarks_study(plays, songs))
    });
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
