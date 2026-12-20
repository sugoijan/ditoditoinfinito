//! The song-select fallback's lane integration read by four-beat part
//! (plan `ddi-estimator`; round E3, proposed; read in the game by the
//! announcer's experimental remarks, `announcer.remarks`, off by
//! default, since round E5b): at
//! each balanced CPU level, each part's expected DDI points and the most
//! it could give, so that an expectation over any run of parts (the
//! announcer evaluation's trend over its last eight bars) is their sum,
//! and how far one play's trend there strays from it.
use crate::{features, technical};
use ddi_chart::{ChartDigest, Song};
use serde::Serialize;

/// The by-part readout's name, for anything that keeps it (PROPOSED).
pub const EXPECTED_PARTS: &str = "lane-parts-v0";

/// The most source notes the readout answers: the song-select fallback's
/// own limit ([`crate::estimate_for_song_select`] integrates through it).
pub const PARTS_MOST_NOTES: usize = 3200;

/// The parts with a most the trend's spread reads (the evaluation's
/// trend reads its last eight bars).
pub const TREND_PARTS: usize = 8;

/// The slack the trouble spots place a judgment with (song seconds): a
/// time is read 1 ms later before it is put in its part, so that a note
/// on a part's bound is the next part's.
pub const PLACE_SLACK: f64 = 0.001;

/// One part's expectation at one CPU level, in DDI points (a perfect
/// head or hold unit gives 50, a miss -120, a mine stepped on -50).
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct PartPoints {
    /// The expected points of what is placed in the part.
    pub points: f64,
    /// The most those judgments could give: 50 a head, 50 a hold unit.
    /// Zero where the part has no head and no hold's end: then its
    /// points are a mine's expected cost or zero.
    pub most: f64,
    /// The standard deviation from play to play, in points of accuracy
    /// (percent), of the trend whose window ends at this part: the last
    /// [`TREND_PARTS`] parts with a most up to it and the parts between
    /// ([`expected_parts`]). Zero where no part up to it has a most.
    pub trend_sd: f64,
}

/// A chart's expected points and most by part ([`expected_parts`]).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ExpectedParts {
    pub model: &'static str,
    pub chart_digest: ChartDigest,
    /// At balanced CPU levels 1 to 10, each part's expectation, in the
    /// parts' order: as many parts as bounds, one where none are given.
    pub levels: [Vec<PartPoints>; 10],
}

/// The part song second `seconds` is in, among the parts `bounds` makes
/// (song microseconds, not decreasing): as the trouble spots place a
/// judgment, the time with [`PLACE_SLACK`] rounded to the microsecond,
/// part i holding what is at or after bound i-1 and before bound i, the
/// first part everything before the first bound and the last part
/// everything from the bound before it on.
pub fn part_of(bounds: &[i64], seconds: f64) -> usize {
    let us = ((seconds + PLACE_SLACK) * 1e6).round() as i64;
    bounds
        .partition_point(|&b| b <= us)
        .min(bounds.len().saturating_sub(1))
}

/// Chart `index` of `song`, read by the parts `bounds` makes: the
/// expected DDI points and most of each part at each balanced CPU level,
/// and the spread of the trend over [`TREND_PARTS`] parts ending there,
/// under DDI Normal Practice at 1× with Boos off, from the song-select
/// fallback's lane integration (balanced skills, its cross quadrature
/// over timing lean and play form).
///
/// `bounds` are the parts' ends in song microseconds; the trouble spots'
/// four-beat parts are the battle plan's checkpoints under the attack
/// rules (`ddi_battle_plan::checkpoints(song, index, &ATTACKS)`, as
/// `history/spots.rs` cuts a chart). What falls in a part follows
/// [`part_of`]: a head at its note's time, a hold's or roll's units
/// earned at its end (where the game judges it held; a hold let go
/// earlier is still put at its end), a mine at its own time. The most of
/// a hold's units goes with its head where the head is missed, as the
/// evaluation counts it, else to its end. Summed over every part, points
/// over most give the fallback's whole-song accuracy at that level.
///
/// The trend's spread (`trend_sd`) reads the window the evaluation's
/// trend reads, [`TREND_PARTS`] parts with a most (its eight bars), with
/// any part between the one before them and the part it ends at (a
/// mines-only part's cost counts). Its variance is the quadrature's: at
/// each of its nodes (a timing lean and play form, which a play draws
/// once and which move every note together) the notes' variances as if
/// they were independent, plus how far the nodes' expectations spread;
/// over the window's expected most. Nothing in it is fitted.
///
/// It answers what the fallback answers: an original dance-single chart
/// the estimator can read (playable heads, a positive duration,
/// increasing head times, one note a lane a tick, judged times within
/// -60 to 1,800 seconds), with at most [`PARTS_MOST_NOTES`] source notes,
/// lifts read as timed heads (little validated), whose integration
/// resolves at all ten levels. Anything else is an error: never some
/// levels or parts alone.
pub fn expected_parts(song: &Song, index: usize, bounds: &[i64]) -> Result<ExpectedParts, String> {
    expected_parts_over(song, index, bounds, TREND_PARTS)
}

/// [`expected_parts`] with the trend's spread over `trend_parts` parts.
fn expected_parts_over(
    song: &Song,
    index: usize,
    bounds: &[i64],
    trend_parts: usize,
) -> Result<ExpectedParts, String> {
    if bounds.windows(2).any(|w| w[1] < w[0]) {
        return Err("part bounds must not decrease".into());
    }
    let chart = features::extract(song, index)?;
    if chart.source_notes > PARTS_MOST_NOTES {
        return Err("expected parts answer up to 3,200 source notes".into());
    }
    let levels = technical::by_part(&chart, bounds.len().max(1), |t| part_of(bounds, t))
        .map(|levels| {
            levels.map(|at| {
                let spread = trend_sd(&at, trend_parts);
                at.parts
                    .iter()
                    .zip(spread)
                    .map(|(&[points, most], trend_sd)| PartPoints {
                        points,
                        most,
                        trend_sd,
                    })
                    .collect::<Vec<_>>()
            })
        })
        .filter(|levels| {
            levels
                .iter()
                .flatten()
                .all(|p| p.points.is_finite() && p.most.is_finite() && p.trend_sd.is_finite())
        })
        .ok_or("the lane integration did not resolve this chart")?;
    Ok(ExpectedParts {
        model: EXPECTED_PARTS,
        chart_digest: song.chart_digest(index),
        levels,
    })
}

/// Where a player's usual on a chart stands among the ten levels
/// ([`placed`]): the two levels read (from 0, level 1) and the weight of
/// the second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub lower: usize,
    pub upper: usize,
    pub weight: f64,
}

/// A level's whole song: its points over its most; none where it has no
/// most.
pub fn whole(parts: &[PartPoints]) -> Option<f64> {
    let (p, m) = parts
        .iter()
        .fold((0.0, 0.0), |(p, m), x| (p + x.points, m + x.most));
    (m > 0.0).then(|| p / m)
}

/// Where `usual` (a share of the most points) stands among `levels`'
/// whole songs (round E4, moved here from the director study in round
/// E5b so that the game can read it; PROPOSED): between the first two
/// neighboring levels whose whole songs it falls between, weighted by
/// where; else at the level whose whole song is nearest. None where no
/// level has a most or the usual is not a number.
pub fn placed(levels: &[Vec<PartPoints>; 10], usual: f64) -> Option<Placed> {
    if !usual.is_finite() {
        return None;
    }
    let wholes: Vec<Option<f64>> = levels.iter().map(|l| whole(l)).collect();
    for l in 0..levels.len() - 1 {
        let (Some(a), Some(b)) = (wholes[l], wholes[l + 1]) else {
            continue;
        };
        let (lo, hi) = (a.min(b), a.max(b));
        if (lo..=hi).contains(&usual) {
            let weight = if hi > lo { (usual - a) / (b - a) } else { 0.0 };
            return Some(Placed {
                lower: l,
                upper: l + 1,
                weight,
            });
        }
    }
    let nearest = wholes
        .iter()
        .enumerate()
        .filter_map(|(l, w)| w.map(|w| (l, (w - usual).abs())))
        .min_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    Some(Placed {
        lower: nearest,
        upper: nearest,
        weight: 0.0,
    })
}

/// The parts expected of a player whose usual on the chart is `usual` (a
/// share), from `levels` ([`ExpectedParts::levels`]): each part's points,
/// most and trend spread (points of accuracy, as [`PartPoints`] has it)
/// read between the two levels [`placed`] finds, by its weight (round E4,
/// the director study's `expect::expectation`, moved here in round E5b;
/// PROPOSED). Interpolated rather than the nearest level so that the
/// shape and its spread move smoothly with the usual. None as [`placed`].
pub fn parts_at_usual(levels: &[Vec<PartPoints>; 10], usual: f64) -> Option<Vec<PartPoints>> {
    let at = placed(levels, usual)?;
    let (a, b) = (&levels[at.lower], &levels[at.upper]);
    let w = at.weight;
    let mix = |x: f64, y: f64| (1.0 - w) * x + w * y;
    Some(
        a.iter()
            .zip(b)
            .map(|(x, y)| PartPoints {
                points: mix(x.points, y.points),
                most: mix(x.most, y.most),
                trend_sd: mix(x.trend_sd, y.trend_sd),
            })
            .collect(),
    )
}

/// Each part's trend spread at one level ([`PartPoints::trend_sd`]).
fn trend_sd(at: &technical::PartsAt, trend_parts: usize) -> Vec<f64> {
    let n = at.parts.len();
    // Running sums from the first part: the most, and each node's points and variance.
    let mut most = vec![0.; n + 1];
    let mut nodes = vec![vec![[0.; 2]; n + 1]; at.nodes.len()];
    for p in 0..n {
        most[p + 1] = most[p] + at.parts[p][1];
        for (sums, (_, parts)) in nodes.iter_mut().zip(&at.nodes) {
            sums[p + 1] = [sums[p][0] + parts[p][0], sums[p][1] + parts[p][1]];
        }
    }
    let mut with_most = Vec::new();
    (0..n)
        .map(|p| {
            if at.parts[p][1] > 0. {
                with_most.push(p);
            }
            let k = with_most.len();
            if k == 0 {
                return 0.;
            }
            let from = if k > trend_parts {
                with_most[k - trend_parts - 1] + 1
            } else {
                0
            };
            let window_most = most[p + 1] - most[from];
            let sums: Vec<[f64; 2]> = nodes
                .iter()
                .map(|s| [s[p + 1][0] - s[from][0], s[p + 1][1] - s[from][1]])
                .collect();
            let weights = at.nodes.iter().map(|(w, _)| *w);
            let mean: f64 = weights.clone().zip(&sums).map(|(w, s)| w * s[0]).sum();
            let variance: f64 = weights
                .zip(&sums)
                .map(|(w, s)| w * (s[1] + (s[0] - mean).powi(2)))
                .sum();
            100. * variance.max(0.).sqrt() / window_most
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_chart::formats::sm::{parse_sm, parse_ssc};

    /// Taps, jumps, a hold and a roll with mines during both, a lift, and
    /// a mines-only stretch at the end, at 150 BPM.
    fn mixed() -> Song {
        let measure = [
            "2000", "0100", "0011", "M000", "3000", "0101", "0004", "0010", "000M", "1100", "0010",
            "0003", "0100", "0L11", "1000", "0001",
        ]
        .join("\n");
        let mut measures = vec![measure; 24];
        measures.push(["M00M", "0000", "0M00", "0000"].join("\n"));
        parse_sm(&format!(
            "#BPMS:0=150;#NOTES:dance-single::Hard:1::{};",
            measures.join(",\n")
        ))
        .unwrap()
    }

    fn beatucada() -> Song {
        parse_ssc(include_str!(
            "../../../assets/songs/beatucada/Beatucada.ssc"
        ))
        .unwrap()
    }

    /// Every four beats at a constant `bpm` from beat 0, through one
    /// part past `beats`, in µs, as the battle plan's checkpoints are.
    fn every_four_beats(bpm: f64, beats: f64) -> Vec<i64> {
        (1..)
            .map(|k| 4. * f64::from(k))
            .take_while(|b| *b <= beats + 4.)
            .map(|b| (b * 60. / bpm * 1e6).round() as i64)
            .collect()
    }

    /// Points over most, as a percent.
    fn accuracy<'a>(parts: impl IntoIterator<Item = &'a PartPoints>) -> f64 {
        let (p, m) = parts
            .into_iter()
            .fold((0., 0.), |(p, m), x| (p + x.points, m + x.most));
        100. * p / m
    }

    /// Summed over its parts, every level gives back the fallback's own
    /// whole-song accuracy (`lane_accuracy`) to a billionth of a point,
    /// whatever the parts.
    #[test]
    fn the_parts_sum_back_to_the_whole_song() {
        for (song, index, bpm) in [(mixed(), 0, 150.), (beatucada(), 5, 0.)] {
            let chart = features::extract(&song, index).unwrap();
            let whole = technical::complete(&chart, [false; 8]).unwrap().accuracy;
            let beats = 25. * 4.;
            let cuts = [
                vec![],
                vec![i64::MIN, i64::MAX],
                if bpm > 0. {
                    every_four_beats(bpm, beats)
                } else {
                    (1..60).map(|k| k * 1_700_000).collect()
                },
            ];
            for bounds in cuts {
                let e = expected_parts(&song, index, &bounds).unwrap();
                for (level, parts) in e.levels.iter().enumerate() {
                    assert_eq!(parts.len(), bounds.len().max(1));
                    let most: f64 = parts.iter().map(|p| p.most).sum();
                    assert!(
                        (most - 50. * (chart.heads + chart.units)).abs() < 1e-6,
                        "level {level}"
                    );
                    let sum = accuracy(parts);
                    assert!(
                        (sum - whole[level]).abs() < 1e-9,
                        "level {} parts {} whole {}",
                        level + 1,
                        sum,
                        whole[level]
                    );
                }
            }
        }
    }

    /// The mixed chart's parts: each measure's 17 heads and two hold units
    /// (each hold ends in the measure it starts in) give 950 at most, the
    /// mines-only part no most and a cost, a part past the notes nothing;
    /// the levels rise.
    #[test]
    fn a_part_holds_what_falls_in_it() {
        let song = mixed();
        let bounds = every_four_beats(150., 100.);
        let e = expected_parts(&song, 0, &bounds).unwrap();
        for parts in &e.levels {
            for p in &parts[..24] {
                assert!((p.most - 950.).abs() < 1e-9, "{p:?}");
                assert!(p.points < p.most);
            }
            assert_eq!(parts[24].most, 0.);
            assert!(parts[24].points < 0.);
            assert_eq!((parts[25].points, parts[25].most), (0., 0.));
        }
        let first = accuracy(&e.levels[0]);
        let last = accuracy(&e.levels[9]);
        assert!(first < last, "{first} {last}");
    }

    /// The same chart and bounds give the same bits, twice.
    #[test]
    fn the_same_input_gives_the_same_bits() {
        let song = mixed();
        let bounds = every_four_beats(150., 100.);
        let a = expected_parts(&song, 0, &bounds).unwrap();
        let b = expected_parts(&song, 0, &bounds).unwrap();
        let bits = |e: &ExpectedParts| -> Vec<u64> {
            e.levels
                .iter()
                .flatten()
                .flat_map(|p| [p.points, p.most, p.trend_sd].map(f64::to_bits))
                .collect()
        };
        assert_eq!(bits(&a), bits(&b));
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
    }

    /// The trend's spread: none before the first part with a most, then
    /// some; over the mixed chart's even measures one part's trend strays
    /// more than eight parts', eight's more than the whole song's; a part
    /// after the last with a most keeps the window that ends there.
    #[test]
    fn the_trend_spread_narrows_as_its_window_grows() {
        let song = mixed();
        let mut bounds = vec![-1_000_000];
        bounds.extend(every_four_beats(150., 100.));
        let mean = |w: usize, level: usize| {
            let e = expected_parts_over(&song, 0, &bounds, w).unwrap();
            let parts = &e.levels[level];
            assert_eq!(parts[0].trend_sd, 0.);
            assert!(parts[1..].iter().all(|p| p.trend_sd > 0.), "{parts:?}");
            assert_eq!(parts[26].trend_sd, parts[25].trend_sd);
            parts[1..25].iter().map(|p| p.trend_sd).sum::<f64>() / 24.
        };
        for level in [0, 4, 9] {
            let (one, eight, all) = (mean(1, level), mean(8, level), mean(100, level));
            assert!(one > eight && eight > all, "{level}: {one} {eight} {all}");
        }
    }

    /// Outside its domain it answers nothing: another layout, a missing
    /// chart, bounds that go back, more notes than the fallback takes.
    #[test]
    fn outside_its_domain_it_is_an_error() {
        let song = beatucada();
        assert!(expected_parts(&song, 2, &[]).is_err()); // dance-double
        assert!(expected_parts(&song, usize::MAX, &[]).is_err());
        assert!(expected_parts(&song, 5, &[2_000_000, 1_000_000]).is_err());
        let rows = vec!["1000"; 3201]
            .chunks(16)
            .map(|r| r.join("\n"))
            .collect::<Vec<_>>();
        let long = parse_sm(&format!(
            "#BPMS:0=120;#NOTES:dance-single::Hard:1::{};",
            rows.join(",\n")
        ))
        .unwrap();
        assert!(expected_parts(&long, 0, &[]).is_err());
    }

    /// Ten made-up levels, each two points better than the last, an easy
    /// first half (ten points over) and a hard second half (round E4's,
    /// moved with [`parts_at_usual`]).
    fn made_up_levels() -> [Vec<PartPoints>; 10] {
        std::array::from_fn(|l| {
            let w = 0.70 + 0.02 * l as f64;
            [w + 0.1, w + 0.1, w - 0.1, w - 0.1]
                .iter()
                .map(|s| PartPoints {
                    points: s * 500.0,
                    most: 500.0,
                    trend_sd: 8.0 - 0.5 * l as f64,
                })
                .collect()
        })
    }

    /// A usual between two levels reads both, by where it falls; the
    /// spread stays in points of accuracy.
    #[test]
    fn a_usual_between_two_levels_reads_both() {
        let levels = made_up_levels();
        let at = placed(&levels, 0.775).unwrap();
        assert_eq!((at.lower, at.upper), (3, 4));
        assert!((at.weight - 0.75).abs() < 1e-9);
        let parts = parts_at_usual(&levels, 0.775).unwrap();
        assert_eq!(parts.len(), 4);
        assert!((whole(&parts).unwrap() - 0.775).abs() < 1e-9);
        assert!((parts[0].points / parts[0].most - 0.875).abs() < 1e-9);
        assert!((parts[0].trend_sd - 6.125).abs() < 1e-9);
        assert!((parts[3].points / parts[3].most - 0.675).abs() < 1e-9);
    }

    /// Past the levels the nearer end is read whole; on a level, that
    /// level; no number or no most, none.
    #[test]
    fn a_usual_past_the_levels_reads_the_nearer_end() {
        let levels = made_up_levels();
        let low = placed(&levels, 0.40).unwrap();
        assert_eq!((low.lower, low.upper, low.weight), (0, 0, 0.0));
        let high = placed(&levels, 0.99).unwrap();
        assert_eq!((high.lower, high.upper, high.weight), (9, 9, 0.0));
        assert_eq!(parts_at_usual(&levels, 0.99).unwrap(), levels[9]);
        let on = parts_at_usual(&levels, 0.74).unwrap();
        assert!((on[0].trend_sd - 7.0).abs() < 1e-9);
        assert_eq!(placed(&levels, f64::NAN), None);
        let empty: [Vec<PartPoints>; 10] = std::array::from_fn(|_| Vec::new());
        assert_eq!(parts_at_usual(&empty, 0.8), None);
        assert_eq!(whole(&[]), None);
    }

    /// A time is placed as the trouble spots place a judgment: 1 ms of
    /// slack, rounded to the microsecond, the last part taking the rest.
    #[test]
    fn a_time_is_placed_as_the_trouble_spots_place_it() {
        let bounds = [1_000_000, 2_000_000, 2_000_000, 3_000_000];
        assert_eq!(part_of(&bounds, -5.), 0);
        assert_eq!(part_of(&bounds, 0.998_999), 0);
        assert_eq!(part_of(&bounds, 0.999), 1);
        assert_eq!(part_of(&bounds, 1.0), 1);
        assert_eq!(part_of(&bounds, 1.999), 3); // past the empty part
        assert_eq!(part_of(&bounds, 2.5), 3);
        assert_eq!(part_of(&bounds, 99.), 3);
        assert_eq!(part_of(&[], 1.), 0);
    }
}
