//! The song-select fallback's lane integration read by four-beat part
//! (plan `ddi-estimator`; round E3, proposed, nothing reads it yet): at
//! each balanced CPU level, each part's expected DDI points and the most
//! it could give, so that an expectation over any run of parts (the
//! announcer evaluation's trend over its last eight bars) is their sum.
use crate::{features, technical};
use ddi_chart::{ChartDigest, Song};
use serde::Serialize;

/// The by-part readout's name, for anything that keeps it (PROPOSED).
pub const EXPECTED_PARTS: &str = "lane-parts-v0";

/// The most source notes the readout answers: the song-select fallback's
/// own limit ([`crate::estimate_for_song_select`] integrates through it).
pub const PARTS_MOST_NOTES: usize = 3200;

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
/// It answers what the fallback answers: an original dance-single chart
/// the estimator can read (playable heads, a positive duration,
/// increasing head times, one note a lane a tick, judged times within
/// -60 to 1,800 seconds), with at most [`PARTS_MOST_NOTES`] source notes,
/// lifts read as timed heads (little validated), whose integration
/// resolves at all ten levels. Anything else is an error: never some
/// levels or parts alone.
pub fn expected_parts(song: &Song, index: usize, bounds: &[i64]) -> Result<ExpectedParts, String> {
    if bounds.windows(2).any(|w| w[1] < w[0]) {
        return Err("part bounds must not decrease".into());
    }
    let chart = features::extract(song, index)?;
    if chart.source_notes > PARTS_MOST_NOTES {
        return Err("expected parts answer up to 3,200 source notes".into());
    }
    let levels = technical::by_part(&chart, bounds.len().max(1), |t| part_of(bounds, t))
        .filter(|levels| {
            levels
                .iter()
                .flatten()
                .all(|p| p[0].is_finite() && p[1].is_finite())
        })
        .ok_or("the lane integration did not resolve this chart")?;
    Ok(ExpectedParts {
        model: EXPECTED_PARTS,
        chart_digest: song.chart_digest(index),
        levels: levels.map(|parts| {
            parts
                .into_iter()
                .map(|[points, most]| PartPoints { points, most })
                .collect()
        }),
    })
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
            assert_eq!(parts[25], PartPoints::default());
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
                .flat_map(|p| [p.points.to_bits(), p.most.to_bits()])
                .collect()
        };
        assert_eq!(bits(&a), bits(&b));
        assert_eq!(
            serde_json::to_string(&a).unwrap(),
            serde_json::to_string(&b).unwrap()
        );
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
