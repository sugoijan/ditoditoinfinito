//! Every bundled original Single chart's estimate, pinned (round E1,
//! 2026-12-20): the estimator reads the engine's CPU players, row
//! demands, timing and judge, so a change there moves the estimates
//! without anything else failing. `bundled_estimates.tsv` keeps, for each
//! chart, the number song select shows (as the game keeps and writes it:
//! `ChartEstimate::from_rating_json`, to a tenth; `-` where it is not
//! qualified) for `estimate` (the bundled manifest's) and for
//! `estimate_for_song_select` (the workers'), each form's spokes
//! (numeric, inactive or unavailable, in `SKILL_NAMES` order), and the
//! accuracy curve (`means`' balanced Accuracy at the ten CPU levels) and,
//! where the song-select fallback answered, its lane curve, to the
//! hundredth. A curve value passes within half a hundredth and a
//! millionth of the pinned one, so float noise between platforms cannot
//! fail it; a real change of a hundredth does.

use ddi_library::manifest::{ChartEstimate, ProfileSpoke};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

const TSV: &str = "tests/bundled_estimates.tsv";
const REGENERATE: &str = "DDI_RATING_PIN=write cargo test -p ddi-rating --test bundled_estimates";
const HEADER: &str = "song\tindex\tdigest\tdifficulty\tshown\tshown_select\tspokes\tspokes_select\tcurve\tlane_curve";
/// Half a hundredth, and a millionth for the platforms' float noise.
const TOLERANCE: f64 = 0.005 + 1e-6;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

/// The song folders' simfiles (`.ssc` before `.sm`), in order.
fn simfiles() -> Vec<(String, PathBuf)> {
    let songs = root().join("../../assets/songs");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(&songs)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs.into_iter()
        .filter_map(|d| {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&d)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .collect();
            files.sort();
            let f = ["ssc", "sm"].into_iter().find_map(|ext| {
                files
                    .iter()
                    .find(|p| p.extension().is_some_and(|e| e == ext))
                    .cloned()
            })?;
            Some((d.file_name()?.to_string_lossy().to_string(), f))
        })
        .collect()
}

/// What song select shows of an estimate, and its spokes.
fn shown(e: &Result<ddi_rating::Estimate, String>) -> (String, String) {
    let Ok(e) = e else {
        return ("error".into(), "error".into());
    };
    let kept = ChartEstimate::from_rating_json(&serde_json::to_string(e).unwrap()).unwrap();
    let number = if kept.scalar {
        format!("{:.1}", kept.decimal)
    } else {
        "-".into()
    };
    let spokes = kept.profile.map_or("none".into(), |p| {
        p.iter()
            .map(|s| match s {
                ProfileSpoke::Numeric(_) => 'N',
                ProfileSpoke::Inactive => 'I',
                ProfileSpoke::Unavailable => 'U',
            })
            .collect()
    });
    (number, spokes)
}

fn curve(values: &[f64]) -> String {
    values
        .iter()
        .map(|v| format!("{v:.2}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A chart's line as the TSV has it, and its curve and lane curve at full
/// precision.
type Line = (Vec<String>, [f64; 10], Option<[f64; 10]>);

/// What failed of the chart `name`'s two estimates, said by its name
/// (review 7: a failed estimate fails the test, written or compared,
/// never pinned as a curve of NaN).
fn failed(
    name: &str,
    original: &Result<ddi_rating::Estimate, String>,
    select: &Result<ddi_rating::Estimate, String>,
) -> Vec<String> {
    [("estimate", original), ("estimate_for_song_select", select)]
        .into_iter()
        .filter_map(|(what, r)| {
            r.as_ref()
                .err()
                .map(|e| format!("{name}: {what} failed: {e}"))
        })
        .collect()
}

/// Each bundled original Single chart's line, and what failed of their
/// estimates.
fn lines() -> (Vec<Line>, Vec<String>) {
    let mut out = Vec::new();
    let mut failures = Vec::new();
    for (id, path) in simfiles() {
        let ext = path.extension().unwrap().to_str().unwrap().to_string();
        let text = ddi_library::pack::decode_text(&std::fs::read(&path).unwrap());
        let song = ddi_library::scan::parse_simfile(&text, &ext).unwrap();
        for (i, c) in song.charts.iter().enumerate() {
            if c.layout != "dance-single" || c.derivation.is_some() {
                continue;
            }
            let original = ddi_rating::estimate(&song, i);
            let select = ddi_rating::estimate_for_song_select(&song, i);
            failures.extend(failed(&format!("{id} {i}"), &original, &select));
            let (shown_o, spokes_o) = shown(&original);
            let (shown_s, spokes_s) = shown(&select);
            let means = original
                .as_ref()
                .map(|e| e.means.map(|r| r[0]))
                .unwrap_or([f64::NAN; 10]);
            let lane = select.as_ref().ok().and_then(|e| e.lane_accuracy);
            out.push((
                vec![
                    id.clone(),
                    i.to_string(),
                    song.chart_digest(i).to_string(),
                    c.difficulty.name().to_string(),
                    shown_o,
                    shown_s,
                    spokes_o,
                    spokes_s,
                    curve(&means),
                    lane.map_or("-".into(), |l| curve(&l)),
                ],
                means,
                lane,
            ));
        }
    }
    (out, failures)
}

/// Whether `pinned` (a curve as written) holds `values`.
fn curve_holds(pinned: &str, values: Option<&[f64; 10]>) -> bool {
    match values {
        None => pinned == "-",
        Some(v) => {
            let p: Vec<f64> = pinned.split(' ').filter_map(|x| x.parse().ok()).collect();
            p.len() == 10 && p.iter().zip(v).all(|(a, b)| (a - b).abs() <= TOLERANCE)
        }
    }
}

#[test]
fn bundled_single_charts_keep_their_estimates() {
    let (now, failures) = lines();
    assert!(
        failures.is_empty(),
        "a bundled Single chart's estimate failed (nothing written or compared):\n{}",
        failures.join("\n")
    );
    let path = root().join(TSV);
    if std::env::var("DDI_RATING_PIN").as_deref() == Ok("write") {
        let mut text = format!("{HEADER}\n");
        for (cols, means, lane) in &now {
            let _ = writeln!(text, "{}", cols.join("\t"));
            // A value this close to a hundredth's edge may be written
            // either way on another platform (the test still holds it).
            for v in means.iter().chain(lane.iter().flatten()) {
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
        wrong.push(format!("{} charts pinned, {} now", pinned.len(), now.len()));
    }
    for (p, (cols, means, lane)) in pinned.iter().zip(&now) {
        let name = format!("{} {}", cols[0], cols[1]);
        if p.len() != cols.len() {
            wrong.push(format!("{name}: {} columns pinned", p.len()));
            continue;
        }
        for k in 0..8 {
            if p[k] != cols[k] {
                wrong.push(format!(
                    "{name}: {} pinned {:?}, now {:?}",
                    HEADER.split('\t').nth(k).unwrap(),
                    p[k],
                    cols[k]
                ));
            }
        }
        if !curve_holds(p[8], Some(means)) {
            wrong.push(format!(
                "{name}: curve pinned {:?}, now {:?}",
                p[8], cols[8]
            ));
        }
        if !curve_holds(p[9], lane.as_ref()) {
            wrong.push(format!(
                "{name}: lane curve pinned {:?}, now {:?}",
                p[9], cols[9]
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "the bundled Single charts' estimates moved (the engine's CPU players, demands, timing or judge, or the estimator):\n{}\nIf that is meant, regenerate {TSV}: {REGENERATE}",
        wrong.join("\n")
    );
}

#[test]
fn a_pinned_curve_holds_float_noise_and_nothing_more() {
    let v = [
        10.005, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 99.995,
    ];
    assert!(curve_holds(
        "10.00 20.00 30.00 40.00 50.00 60.00 70.00 80.00 90.00 100.00",
        Some(&v)
    ));
    assert!(curve_holds(
        "10.01 20.00 30.00 40.00 50.00 60.00 70.00 80.00 90.00 99.99",
        Some(&v)
    ));
    assert!(!curve_holds(
        "10.02 20.00 30.00 40.00 50.00 60.00 70.00 80.00 90.00 100.00",
        Some(&v)
    ));
    assert!(!curve_holds("10.00 20.00", Some(&v)));
    assert!(!curve_holds("-", Some(&v)));
    assert!(curve_holds("-", None));
}

/// Review 7: each failed estimate of a chart is named, with the chart.
#[test]
fn a_failed_estimate_is_named_by_its_chart() {
    let f = failed("song 2", &Err("too long".into()), &Err("no lanes".into()));
    assert_eq!(
        f,
        [
            "song 2: estimate failed: too long",
            "song 2: estimate_for_song_select failed: no lanes"
        ]
    );
}
