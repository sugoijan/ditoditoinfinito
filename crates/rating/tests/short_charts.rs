//! The estimate's two entry points side by side (round C1, 2026-12-21; a
//! measurement, nothing here moves the estimator): `estimate`, the
//! bundled songs' manifest's then, and `estimate_for_song_select`, the
//! rating workers' (and since 2026-12-23 the manifest's too), on every
//! bundled chart, on short Single charts made here
//! (under 48 heads, from quarters at 100 BPM to jumpstreams) beside the
//! same patterns continued past 48, and on charts outside the network's
//! other limits (lifts, under 15 seconds, past 180 and 600 seconds).
//!
//! The song-select fallback's own number is read where the fallback does
//! not answer too: its lane curve is `expected_parts` over the whole
//! chart ([`lane_curve`]), mapped to 1 to 19 as the estimator maps a
//! curve ([`lane_decimal`], a copy of its mapping and constants that
//! [`the_lane_number_here_is_the_fallbacks`] holds equal to the
//! fallback's own wherever the fallback answers).
//!
//! The tables are opt-in tools (`#[ignore]`):
//! `DDI_RATING_C1_OUT=<folder> cargo test --release -p ddi-rating --test
//! short_charts -- --ignored` writes `bundled.tsv`, `short.tsv` and
//! `limits.tsv` there (printed without the variable).

use ddi_chart::formats::sm::parse_sm;
use ddi_chart::{NoteKind, Song};
use ddi_engine::player::{PlayOptions, Player};
use ddi_engine::rules::ddi::{self, DdiOptions, Difficulty};
use ddi_library::manifest::ChartEstimate;
use std::fmt::Write as _;
use std::path::Path;

/// The estimator's reference curve (`coefficients::REFERENCE`), copied.
const REFERENCE: [f64; 10] = [
    71.89984374999999,
    74.21124999999998,
    77.29171874999999,
    79.39390624999999,
    81.66656249999998,
    83.61562499999998,
    87.14421874999996,
    90.22812499999998,
    93.60703124999998,
    97.25437499999995,
];
/// The estimator's 1-to-19 knots (`coefficients::KNOTS`), copied.
const KNOTS: [(f64, f64); 9] = [
    (1.068655147707228, 1.0),
    (2.4890430289685663, 3.0),
    (4.6927433910127005, 5.0),
    (12.90131012940711, 8.0),
    (27.459056030741607, 11.0),
    (65.54366828279673, 14.0),
    (95.98265775927152, 16.0),
    (131.55034876257412, 18.0),
    (152.5611612880219, 19.0),
];

/// What the estimator counts of a chart: playable heads, hold units,
/// source notes, lifts and the judged span in seconds (as its feature
/// extraction reads them, under DDI Normal Practice).
#[derive(Clone, Copy, Debug)]
struct Facts {
    heads: f64,
    units: f64,
    notes: usize,
    lifts: usize,
    duration: f64,
}

fn facts(song: &Song, index: usize) -> Facts {
    let player = Player::new(
        song,
        index,
        ddi::ruleset(&DdiOptions {
            difficulty: Difficulty::Normal,
            practice: true,
            boos: false,
        }),
        PlayOptions::default(),
    );
    let (mut heads, mut units, mut lifts) = (0.0, 0.0, 0);
    let (mut first, mut last) = (f64::INFINITY, f64::NEG_INFINITY);
    for n in player.judge().notes().iter().filter(|n| n.judgeable) {
        match n.note.kind {
            NoteKind::Tap => heads += 1.0,
            NoteKind::Lift => {
                heads += 1.0;
                lifts += 1;
            }
            NoteKind::HoldHead { .. } | NoteKind::RollHead { .. } => {
                heads += 1.0;
                let d = n.end_seconds - n.seconds;
                units += ((d * 1e6).round() / 1e6).ceil().max(1.0);
            }
            NoteKind::Mine | NoteKind::Shock => {}
            _ => continue,
        }
        first = first.min(n.seconds);
        last = last.max(n.end_seconds);
    }
    Facts {
        heads,
        units,
        notes: song.charts[index].notes.len(),
        lifts,
        duration: last - first,
    }
}

/// The song-select fallback's balanced curve (Accuracy at CPU levels 1 to
/// 10) over the whole chart: `expected_parts` in one part.
fn lane_curve(song: &Song, index: usize) -> Option<[f64; 10]> {
    let parts = ddi_rating::expected_parts(song, index, &[]).ok()?;
    let mut out = [0.0; 10];
    for (o, level) in out.iter_mut().zip(&parts.levels) {
        *o = 100.0 * ddi_rating::whole(level)?;
    }
    Some(out)
}

/// A curve mapped to 1 to 19 as the estimator maps one (`map_rating`).
fn lane_decimal(f: &Facts, curve: &[f64; 10]) -> f64 {
    let loss = curve
        .iter()
        .zip(REFERENCE)
        .map(|(r, e)| ((100. - r) * (1. + f.units / f.heads) - (100. - e)).max(0.))
        .sum::<f64>()
        / 10.;
    let signal = loss + 2. * f.heads / f.duration;
    let i = KNOTS.partition_point(|&(x, _)| x <= signal);
    if i == 0 {
        return KNOTS[0].1;
    }
    if i == KNOTS.len() {
        return KNOTS[i - 1].1;
    }
    let ((x0, y0), (x1, y1)) = (KNOTS[i - 1], KNOTS[i]);
    y0 + (y1 - y0) * (signal - x0) / (x1 - x0)
}

/// What song select shows of an estimate: its decimal to a tenth where
/// it qualifies (`ChartEstimate::scalar`), else `meter` (the song's own
/// number, drawn fainter).
fn shown(e: Option<&ddi_rating::Estimate>) -> Option<f32> {
    let json = serde_json::to_string(e?).ok()?;
    let kept = ChartEstimate::from_rating_json(&json)?;
    kept.scalar.then_some(kept.decimal)
}

fn number(shown: Option<f32>, meter: u32) -> String {
    shown.map_or(format!("meter {meter}"), |d| format!("{d:.1}"))
}

/// A synthetic pattern: a tempo and a cycle of rows on a sixteenth grid.
struct Pattern {
    name: &'static str,
    bpm: f64,
    rows: &'static [&'static str],
}

const PATTERNS: &[Pattern] = &[
    Pattern {
        name: "quarters",
        bpm: 100.0,
        rows: &[
            "1000", "0000", "0000", "0000", "0100", "0000", "0000", "0000", "0010", "0000", "0000",
            "0000", "0001", "0000", "0000", "0000",
        ],
    },
    Pattern {
        name: "eighths",
        bpm: 150.0,
        rows: &[
            "1000", "0000", "0100", "0000", "0001", "0000", "0010", "0000",
        ],
    },
    Pattern {
        name: "sixteenths",
        bpm: 150.0,
        rows: &["1000", "0100", "0001", "0010"],
    },
    Pattern {
        name: "sixteenths",
        bpm: 180.0,
        rows: &["1000", "0100", "0001", "0010"],
    },
    Pattern {
        name: "jumps",
        bpm: 150.0,
        rows: &["1001", "0000", "0110", "0000"],
    },
    // Four sixteenth jacks on a lane, four on another, a beat's rest.
    Pattern {
        name: "jack-burst",
        bpm: 150.0,
        rows: &[
            "1000", "1000", "1000", "1000", "0001", "0001", "0001", "0001", "0000", "0000", "0000",
            "0000",
        ],
    },
    // Sixteenths with a jump every fourth row.
    Pattern {
        name: "jumpstream",
        bpm: 170.0,
        rows: &[
            "1100", "0010", "0001", "0100", "1001", "0010", "0100", "0001",
        ],
    },
];

const SIZES: [usize; 10] = [16, 24, 32, 40, 47, 48, 64, 96, 192, 384];

/// A Single chart of `rows` (a sixteenth grid) at `bpm`.
fn chart(bpm: f64, rows: &[String]) -> Song {
    let mut rows = rows.to_vec();
    rows.resize(rows.len().next_multiple_of(16), "0000".into());
    let measures: Vec<_> = rows.chunks(16).map(|r| r.join("\n")).collect();
    parse_sm(&format!(
        "#OFFSET:0;#BPMS:0={bpm};#NOTES:dance-single::Hard:1::{};",
        measures.join(",\n")
    ))
    .unwrap()
}

fn heads_of(row: &str) -> usize {
    row.chars()
        .filter(|c| matches!(c, '1' | '2' | '4' | 'L'))
        .count()
}

/// The pattern's rows from its start until it has `heads` heads (a last
/// row with more keeps its first heads alone).
fn pattern_rows(p: &Pattern, heads: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut count = 0;
    for row in p.rows.iter().cycle() {
        if count == heads {
            break;
        }
        let n = heads_of(row);
        if count + n <= heads {
            out.push(row.to_string());
            count += n;
        } else {
            let mut keep = heads - count;
            out.push(
                row.chars()
                    .map(|c| {
                        if c != '0' && keep > 0 {
                            keep -= 1;
                            c
                        } else {
                            '0'
                        }
                    })
                    .collect(),
            );
            count = heads;
        }
    }
    out
}

/// Quarter-note freezes at 120 BPM, each held to the next head (lanes
/// left, down, up, right).
fn holds(heads: usize) -> Vec<String> {
    let mut grid = vec![['0'; 4]; heads * 4 + 1];
    for i in 0..heads {
        grid[i * 4][i % 4] = '2';
        grid[(i + 1) * 4][i % 4] = '3';
    }
    grid.into_iter().map(|r| r.iter().collect()).collect()
}

/// A chart's line: both entry points and the fallback's own number.
struct Line {
    facts: Facts,
    network: f64,
    network_ok: bool,
    select: f64,
    select_ok: bool,
    /// Whether the song-select fallback answered.
    lane_answered: bool,
    /// The fallback's number whether it answered or not.
    lane: Option<f64>,
}

fn line(song: &Song, index: usize) -> Result<Line, String> {
    let e = ddi_rating::estimate(song, index)?;
    let s = ddi_rating::estimate_for_song_select(song, index)?;
    let facts = facts(song, index);
    let lane = lane_curve(song, index).map(|c| lane_decimal(&facts, &c));
    Ok(Line {
        facts,
        network: e.decimal,
        network_ok: e.within_scalar_domain,
        select: s.decimal,
        select_ok: s.within_scalar_domain,
        lane_answered: s.lane_accuracy.is_some(),
        lane,
    })
}

fn fmt_opt(v: Option<f64>) -> String {
    v.map_or("-".into(), |v| format!("{v:.2}"))
}

fn write(name: &str, text: &str) {
    match std::env::var_os("DDI_RATING_C1_OUT") {
        Some(dir) => std::fs::write(Path::new(&dir).join(name), text).unwrap(),
        None => println!("{name}\n{text}"),
    }
}

/// Every chart of the bundled songs, both ways, and what song select
/// shows of each: bundled as the manifest had it when this was measured
/// (`gen-songs` wrote it with `estimate`) and the same chart rated as an
/// imported one (both shells' workers, `estimate_for_song_select`, which
/// the manifest is written with now).
#[test]
#[ignore = "a table: DDI_RATING_C1_OUT=<folder> to write it"]
fn bundled_both_ways() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let songs = ddi_library::bundled_charts::songs(&root).unwrap();
    let mut out = String::from(
        "song\tindex\tlayout\tdifficulty\tmeter\theads\tlifts\tnotes\tseconds\testimate\testimate_qualifies\tselect\tselect_method\tlane_own\tshown_bundled\tshown_imported\tdiffers\tshown_if_lane\n",
    );
    for (id, song) in &songs {
        for (i, c) in song.charts.iter().enumerate() {
            let layout = if c.derivation.is_some() {
                format!("{} (generated)", c.layout)
            } else {
                c.layout.clone()
            };
            let head = format!("{id}\t{i}\t{layout}\t{}\t{}", c.difficulty.name(), c.meter);
            let e = ddi_rating::estimate(song, i);
            let s = ddi_rating::estimate_for_song_select(song, i);
            let (Ok(e), Ok(s)) = (&e, &s) else {
                let why = e.err().or(s.err()).unwrap_or_default();
                let _ = writeln!(
                    out,
                    "{head}\t-\t-\t-\t-\terror: {why}\t-\terror\t-\t-\tmeter {m}\tmeter {m}\tno\t-",
                    m = c.meter
                );
                continue;
            };
            let f = facts(song, i);
            let lane = lane_curve(song, i).map(|c| lane_decimal(&f, &c));
            let bundled = number(shown(Some(e)), c.meter);
            let imported = number(shown(Some(s)), c.meter);
            let _ = writeln!(
                out,
                "{head}\t{}\t{}\t{}\t{:.1}\t{:.2}\t{}\t{:.2}\t{}\t{}\t{bundled}\t{imported}\t{}\t{}",
                f.heads,
                f.lifts,
                f.notes,
                f.duration,
                e.decimal,
                e.within_scalar_domain,
                s.decimal,
                if s.lane_accuracy.is_some() {
                    "lane"
                } else {
                    "network"
                },
                fmt_opt(lane),
                if bundled == imported { "no" } else { "YES" },
                // As the game keeps a decimal (to the hundredth) and shows it.
                lane.map_or("-".into(), |d| format!(
                    "{:.1}",
                    ((d * 100.0).round() / 100.0) as f32
                )),
            );
        }
    }
    write("bundled.tsv", &out);
}

/// The synthetic patterns at 16 to 47 heads and continued to 384.
#[test]
#[ignore = "a table: DDI_RATING_C1_OUT=<folder> to write it"]
fn short_patterns() {
    let mut out = String::from(
        "pattern\tbpm\theads\tseconds\tnetwork\tnetwork_qualifies\tselect\tselect_method\tlane_own\n",
    );
    let mut row = |name: &str, bpm: f64, song: &Song| {
        let l = line(song, 0).unwrap();
        let _ = writeln!(
            out,
            "{name}\t{bpm}\t{}\t{:.2}\t{:.2}\t{}\t{:.2}\t{}\t{}",
            l.facts.heads,
            l.facts.duration,
            l.network,
            l.network_ok,
            l.select,
            if l.lane_answered { "lane" } else { "network" },
            fmt_opt(l.lane),
        );
    };
    for p in PATTERNS {
        for n in SIZES {
            row(p.name, p.bpm, &chart(p.bpm, &pattern_rows(p, n)));
        }
    }
    for n in SIZES {
        row("holds", 120.0, &chart(120.0, &holds(n)));
    }
    write("short.tsv", &out);
}

/// The network's other limits the fallback does not keep: lifts, under
/// 15 seconds, past 180 seconds (to 1,200 notes) and past 600 (to 3,200).
#[test]
#[ignore = "a table: DDI_RATING_C1_OUT=<folder> to write it"]
fn other_limits() {
    let mut out = String::from(
        "chart\theads\tlifts\tnotes\tseconds\tnetwork\tnetwork_qualifies\tselect\tselect_method\tselect_qualifies\tlane_own\n",
    );
    let sixteenths = &PATTERNS[2];
    let lifted: Vec<String> = pattern_rows(sixteenths, 192)
        .into_iter()
        .enumerate()
        .map(|(i, r)| if i % 8 == 7 { r.replace('1', "L") } else { r })
        .collect();
    let all_lifts: Vec<String> = pattern_rows(&PATTERNS[1], 96)
        .into_iter()
        .map(|r| r.replace('1', "L"))
        .collect();
    let charts: Vec<(String, Song)> = vec![
        (
            "sixteenths 150, 192 heads (control)".into(),
            chart(150.0, &pattern_rows(sixteenths, 192)),
        ),
        (
            "sixteenths 150, 192 heads, every 8th a lift".into(),
            chart(150.0, &lifted),
        ),
        (
            "eighths 150, 96 heads (control)".into(),
            chart(150.0, &pattern_rows(&PATTERNS[1], 96)),
        ),
        (
            "eighths 150, 96 heads, all lifts".into(),
            chart(150.0, &all_lifts),
        ),
        (
            "eighths 150, 64 heads (12.6 s)".into(),
            chart(150.0, &pattern_rows(&PATTERNS[1], 64)),
        ),
        (
            "sixteenths 180, 96 heads (7.9 s)".into(),
            chart(180.0, &pattern_rows(&PATTERNS[3], 96)),
        ),
        (
            "quarters 100, 300 heads (179.4 s, control)".into(),
            chart(100.0, &pattern_rows(&PATTERNS[0], 300)),
        ),
        (
            "quarters 100, 320 heads (191.4 s)".into(),
            chart(100.0, &pattern_rows(&PATTERNS[0], 320)),
        ),
        (
            "quarters 100, 1000 heads (599.4 s)".into(),
            chart(100.0, &pattern_rows(&PATTERNS[0], 1000)),
        ),
        (
            "eighths 120, 1250 heads (312 s, control)".into(),
            chart(120.0, &eighths_at(1250)),
        ),
        (
            "quarters 120, 1250 heads (624.5 s)".into(),
            chart(120.0, &pattern_rows(&PATTERNS[0], 1250)),
        ),
        (
            "quarters 120, 3200 heads (1599.5 s)".into(),
            chart(120.0, &pattern_rows(&PATTERNS[0], 3200)),
        ),
    ];
    for (name, song) in &charts {
        match line(song, 0) {
            Ok(l) => {
                let _ = writeln!(
                    out,
                    "{name}\t{}\t{}\t{}\t{:.1}\t{:.2}\t{}\t{:.2}\t{}\t{}\t{}",
                    l.facts.heads,
                    l.facts.lifts,
                    l.facts.notes,
                    l.facts.duration,
                    l.network,
                    l.network_ok,
                    l.select,
                    if l.lane_answered { "lane" } else { "network" },
                    l.select_ok,
                    fmt_opt(l.lane),
                );
            }
            Err(e) => {
                let _ = writeln!(out, "{name}\terror: {e}");
            }
        }
    }
    write("limits.tsv", &out);
}

fn eighths_at(heads: usize) -> Vec<String> {
    pattern_rows(&PATTERNS[1], heads)
}

/// The copied mapping and the whole-chart parts give the fallback's own
/// curve and number wherever the fallback answers, so the tables' lane
/// column is the fallback's number where it does not.
#[test]
fn the_lane_number_here_is_the_fallbacks() {
    let mut answered = 0;
    let mut songs: Vec<Song> = Vec::new();
    for p in PATTERNS {
        for n in [16, 47] {
            songs.push(chart(p.bpm, &pattern_rows(p, n)));
        }
    }
    songs.push(chart(120.0, &holds(24)));
    for song in &songs {
        let s = ddi_rating::estimate_for_song_select(song, 0).unwrap();
        let curve = lane_curve(song, 0).unwrap();
        let Some(fallback) = s.lane_accuracy else {
            continue;
        };
        answered += 1;
        for (a, b) in curve.iter().zip(fallback) {
            assert!((a - b).abs() < 1e-6, "{a} against {b}");
        }
        let mine = lane_decimal(&facts(song, 0), &fallback);
        assert!(
            (mine - s.decimal).abs() < 1e-9,
            "{mine} against {}",
            s.decimal
        );
    }
    assert_eq!(
        answered,
        songs.len(),
        "the fallback answers every short chart"
    );
}

/// Under 48 heads `estimate` never qualifies a number and song select's
/// fallback always gives one (the two ways the same short chart arrives).
#[test]
fn short_charts_have_a_number_only_through_song_select() {
    for p in PATTERNS {
        for n in [16, 32, 47] {
            let song = chart(p.bpm, &pattern_rows(p, n));
            let e = ddi_rating::estimate(&song, 0).unwrap();
            let s = ddi_rating::estimate_for_song_select(&song, 0).unwrap();
            assert!(!e.within_scalar_domain, "{} {n}", p.name);
            assert!(
                s.within_scalar_domain && s.lane_accuracy.is_some(),
                "{} {n}",
                p.name
            );
            assert_eq!(shown(Some(&e)), None);
            assert!(shown(Some(&s)).is_some());
        }
    }
}

#[test]
fn a_pattern_is_cut_at_its_heads() {
    let jumps = &PATTERNS[4];
    let rows = pattern_rows(jumps, 5);
    assert_eq!(rows, ["1001", "0000", "0110", "0000", "1000"]);
    assert_eq!(rows.iter().map(|r| heads_of(r)).sum::<usize>(), 5);
    let h = holds(2);
    assert_eq!(h.len(), 9);
    assert_eq!(
        (h[0].as_str(), h[4].as_str(), h[8].as_str()),
        ("2000", "3200", "0300")
    );
}
