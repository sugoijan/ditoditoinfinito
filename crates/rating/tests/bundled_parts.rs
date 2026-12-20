//! Every bundled original Single chart's expectation by part, pinned
//! (round E3, proposed), as `bundled_estimates.rs` pins the estimates:
//! the readout reads the engine's CPU players, row demands, timing and
//! judge, so a change there moves it without anything else failing.
//! `bundled_parts.tsv` keeps, for each chart and CPU level, each
//! four-beat part's most and expected loss, the most less the expected
//! points (`loss/most`, to the hundredth of a point, a most's zeros
//! after the point left out), over the trouble spots' parts (every four beats
//! from beat 0 through one part past the last note, as the battle plan's
//! checkpoints cut a chart under the attack rules; made here from the
//! chart's own timing). A value passes within half a hundredth and a
//! millionth of the pinned one, so float noise between platforms cannot
//! fail it; a real change of a hundredth does.

use ddi_chart::{Song, TICKS_PER_BEAT, Tick};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const TSV: &str = "tests/bundled_parts.tsv";
const REGENERATE: &str = "DDI_RATING_PARTS_PIN=write cargo test -p ddi-rating --test bundled_parts";
const HEADER: &str = "song\tindex\tdigest\tlevel\tparts";
/// Half a hundredth, and a millionth for the platforms' float noise.
const TOLERANCE: f64 = 0.005 + 1e-6;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// The trouble spots' parts' bounds (song µs): every four beats from
/// beat 0 through one part past the chart's last note, a hold's end
/// included (`ddi_battle_plan::checkpoints` under the attack rules).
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

/// `v` to the hundredth, without trailing zeros after the point.
fn hundredths(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A chart and level's line as the TSV has it, and its values (loss and
/// most).
type Line = (Vec<String>, Vec<[f64; 2]>);

fn lines() -> (Vec<Line>, Vec<String>) {
    let mut out = Vec::new();
    let mut failures = Vec::new();
    // The bundled songs as `xtask gen-songs` reads them.
    let songs = ddi_library::bundled_charts::songs(&root().join("../..")).unwrap();
    for (id, song) in songs {
        for (i, c) in song.charts.iter().enumerate() {
            if c.layout != "dance-single" || c.derivation.is_some() {
                continue;
            }
            let e = match ddi_rating::expected_parts(&song, i, &bounds(&song, i)) {
                Ok(e) => e,
                Err(e) => {
                    failures.push(format!("{id} {i}: {e}"));
                    continue;
                }
            };
            for (level, parts) in e.levels.iter().enumerate() {
                let values: Vec<[f64; 2]> =
                    parts.iter().map(|p| [p.most - p.points, p.most]).collect();
                let text = values
                    .iter()
                    .map(|[l, m]| format!("{l:.2}/{}", hundredths(*m)))
                    .collect::<Vec<_>>()
                    .join(" ");
                out.push((
                    vec![
                        id.clone(),
                        i.to_string(),
                        song.chart_digest(i).to_string(),
                        (level + 1).to_string(),
                        text,
                    ],
                    values,
                ));
            }
        }
    }
    (out, failures)
}

/// Whether `pinned` (a line's parts as written) holds `values`.
fn parts_hold(pinned: &str, values: &[[f64; 2]]) -> bool {
    let p: Vec<Option<[f64; 2]>> = pinned
        .split(' ')
        .map(|x| {
            let (a, b) = x.split_once('/')?;
            Some([a.parse().ok()?, b.parse().ok()?])
        })
        .collect();
    p.len() == values.len()
        && p.iter().zip(values).all(|(p, v)| {
            p.is_some_and(|p| (p[0] - v[0]).abs() <= TOLERANCE && (p[1] - v[1]).abs() <= TOLERANCE)
        })
}

#[test]
fn bundled_single_charts_keep_their_expectations_by_part() {
    let (now, failures) = lines();
    assert!(
        failures.is_empty(),
        "a bundled Single chart's expectation by part failed (nothing written or compared):\n{}",
        failures.join("\n")
    );
    let path = root().join(TSV);
    if std::env::var("DDI_RATING_PARTS_PIN").as_deref() == Ok("write") {
        let mut text = format!("{HEADER}\n");
        for (cols, values) in &now {
            let _ = writeln!(text, "{}", cols.join("\t"));
            // A value this close to a hundredth's edge may be written
            // either way on another platform (the test still holds it).
            for v in values.iter().flatten() {
                let f = (v * 100.0).fract().abs();
                if (f - 0.5).abs() < 1e-6 {
                    println!("near a hundredth's edge: {} {} {v}", cols[0], cols[1]);
                }
            }
        }
        std::fs::write(&path, text).unwrap();
        return;
    }
    let pinned = std::fs::read_to_string(&path).unwrap();
    let mut lines_pinned = pinned.lines();
    assert_eq!(
        lines_pinned.next(),
        Some(HEADER),
        "regenerate: {REGENERATE}"
    );
    let pinned: Vec<Vec<&str>> = lines_pinned.map(|l| l.split('\t').collect()).collect();
    let mut wrong = Vec::new();
    if pinned.len() != now.len() {
        wrong.push(format!("{} lines pinned, {} now", pinned.len(), now.len()));
    }
    for (p, (cols, values)) in pinned.iter().zip(&now) {
        let name = format!("{} {} level {}", cols[0], cols[1], cols[3]);
        if p.len() != cols.len() {
            wrong.push(format!("{name}: {} columns pinned", p.len()));
            continue;
        }
        for k in 0..4 {
            if p[k] != cols[k] {
                wrong.push(format!(
                    "{name}: {} pinned {:?}, now {:?}",
                    HEADER.split('\t').nth(k).unwrap(),
                    p[k],
                    cols[k]
                ));
            }
        }
        if !parts_hold(p[4], values) {
            wrong.push(format!("{name}: parts moved"));
        }
    }
    assert!(
        wrong.is_empty(),
        "the bundled Single charts' expectations by part moved (the engine's CPU players, demands, timing or judge, or the estimator):\n{}\nIf that is meant, regenerate {TSV}: {REGENERATE}",
        wrong.join("\n")
    );
}

#[test]
fn pinned_parts_hold_float_noise_and_nothing_more() {
    let v = [[10.005, 950.0], [99.995, 0.0]];
    assert!(parts_hold("10.00/950 100.00/0", &v));
    assert!(parts_hold("10.01/950.00 99.99/0", &v));
    assert!(!parts_hold("10.02/950 100.00/0", &v));
    assert!(!parts_hold("10.00/950", &v));
    assert!(!parts_hold("10.00 100.00/0", &v));
    assert_eq!(hundredths(950.0), "950");
    assert_eq!(hundredths(0.0), "0");
    assert_eq!(hundredths(962.504), "962.5");
    assert_eq!(hundredths(1012.3456), "1012.35");
}
