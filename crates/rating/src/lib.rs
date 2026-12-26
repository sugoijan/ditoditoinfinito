//! Frozen whole-chart keyboard 4K estimates under DDI Normal Practice at 1×.
//! Call [`estimate`] with an imported chart. Run outside the play loop.
mod coefficients;
mod features;
mod jumpstream;
mod level;
mod network;
mod parts;
mod prior;
pub mod radar;
#[rustfmt::skip] // Generated percentile knots retain their tabular layout.
pub mod radar_table;
mod technical;

use ddi_chart::{ChartDigest, Song};
use ddi_engine::cpu::{
    SKILL_NAMES,
    teacher_v1::{Target, TargetStatus},
};
use serde::Serialize;
use std::array;

pub use level::{at_level, curve, curves, level_of_last, median, monotone, placement, wholes};
pub use parts::{
    EXPECTED_PARTS, ExpectedParts, PARTS_MOST_NOTES, PLACE_SLACK, PartPoints, Placed, TREND_PARTS,
    expected_parts, part_of, parts_at_usual, placed, whole,
};

pub const ESTIMATOR: &str = "single-pass-rating-v1";
pub const SCALE: &str = "ddi-ddr19-prototype-v1";

#[derive(Debug, Serialize)]
pub struct Estimate {
    pub estimator: &'static str,
    pub scale: &'static str,
    pub chart_digest: ChartDigest,
    /// The decimal estimate and its round-half-up display level.
    pub decimal: f64,
    pub level: u8,
    /// Qualification for `decimal` and `level`. The original network requires 48+ heads and no
    /// lifts. Through 1,200 source notes the duration is 15–180 seconds.
    /// At 1,201–4,800 notes duration and playable-head density determine
    /// qualification within the tested 15–600 second range. At 4,801–8,000
    /// notes the same rule qualifies only an exact decimal of 19.0.
    pub within_scalar_domain: bool,
    /// Qualification for the score curve and skill readouts. Requires 48+
    /// heads, at most 900 source notes, 15–180 seconds and no lifts.
    pub within_studied_domain: bool,
    /// Qualification for the complete song-select profile at the chart's
    /// decimal-matched CPU level. Use `matched_spokes` for partial profiles.
    pub within_matched_profile_domain: bool,
    /// Per-skill qualification at the displayed chart level, in SKILL_NAMES order.
    pub matched_spokes: Option<MatchedSpokes>,
    /// When present, this balanced lane curve determined the song-select
    /// decimal. The original network predictions remain available in `means`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane_accuracy: Option<[f64; 10]>,
    /// At balanced CPU levels 1–10: mean raw Accuracy, then eight skill costs
    /// (balanced minus weakened Accuracy in percentage points, SKILL_NAMES order).
    pub means: [[f64; 9]; 10],
    /// Calibrated against the expected score curve.
    pub expected: Option<Readout>,
    /// Wider intervals calibrated against the simulation teacher's batch uncertainty.
    pub conservative: Option<Readout>,
}

/// Bit k describes skill k. A skill in neither mask has no qualified value.
#[derive(Debug, Default, Serialize)]
pub struct MatchedSpokes {
    pub numeric: u8,
    pub inactive: u8,
    /// Signed costs of the complete lane readout, in skill order. Inactive
    /// entries remain zero. Supersedes the network and per-skill overrides.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane_costs_pp: Option<[f64; 8]>,
    /// Signed display cost for a qualified 1,201–3,200-note Jumpstream spoke.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jumpstream_cost_pp: Option<f64>,
    /// Signed Stamina fallback cost when the network cost fails the display-stability check.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamina_cost_pp: Option<f64>,
    /// Signed JackSpeed cost when weakening JackSpeed alone at the displayed level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jackspeed_cost_pp: Option<f64>,
    /// Signed Chordjack cost when weakening Chordjack alone at the displayed level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chordjack_cost_pp: Option<f64>,
    /// Signed Technical cost from the qualified lane readout at this chart level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub technical_cost_pp: Option<f64>,
    /// Signed cost when weakening Evasion alone on a qualified mine-bearing chart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evasion_cost_pp: Option<f64>,
}

impl MatchedSpokes {
    fn for_chart(
        chart: &features::Chart,
        opportunity: [bool; 8],
        decimal: f64,
        means: &[[f64; 9]; 10],
    ) -> Self {
        Self::original(chart, opportunity, decimal, means, false).unwrap()
    }

    // When the cheap checks already require a complete lane pass, avoid
    // calculating the subset of lane costs that would be discarded.
    fn original(
        chart: &features::Chart,
        opportunity: [bool; 8],
        decimal: f64,
        means: &[[f64; 9]; 10],
        skip_partial: bool,
    ) -> Option<Self> {
        let mut jumpstream_cost_pp = None;
        let mut stamina_cost_pp = None;
        let mut jackspeed_cost_pp = None;
        let mut chordjack_cost_pp = None;
        let mut technical_cost_pp = None;
        let mut evasion_cost_pp = None;
        let mines_per_head = chart.mines as f64 / chart.heads;
        let validated = match chart.source_notes {
            _ if chart.matched_profile_studied => u8::MAX,
            901..=1200 if chart.mines > 0 => {
                let chordjack = opportunity[5] && (decimal == 19.0 || !chart.has_long_chord_run());
                let technical = opportunity[6] && decimal == 19.0;
                let evasion = opportunity[7] && mines_per_head < 0.20;
                let stream = opportunity[0]
                    && decimal < 19.0
                    && mines_per_head <= 1.0
                    && radar::stream_display_stable(decimal, means);
                let jumpstream =
                    opportunity[1] && (decimal == 19.0 || !chart.has_clustered_triples());
                let stamina = decimal == 19.0 || mines_per_head < 0.20;
                if skip_partial
                    && ((opportunity[0] && !stream)
                        || (opportunity[1] && !jumpstream)
                        || (opportunity[5] && !chordjack)
                        || (opportunity[7] && !evasion))
                {
                    return None;
                }
                [
                    _,
                    jackspeed_cost_pp,
                    chordjack_cost_pp,
                    technical_cost_pp,
                    evasion_cost_pp,
                ] = technical::display_costs(
                    chart,
                    decimal,
                    [false, opportunity[4], chordjack, technical, evasion],
                );
                0b0100 // Handstream
                    | (u8::from(stamina) << 3)
                    | u8::from(stream)
                    | (u8::from(jumpstream) << 1)
                    | (u8::from(evasion_cost_pp.is_some()) << 7)
                    | (u8::from(decimal < 19.0 || technical_cost_pp.is_some()) << 6)
                    | (u8::from(jackspeed_cost_pp.is_some()) << 4)
                    | (u8::from(chordjack_cost_pp.is_some()) << 5)
            }
            1201..=3200 => {
                let stream = opportunity[0] && radar::stream_display_stable(decimal, means);
                let stable_stamina = radar::stamina_display_stable(decimal, means);
                if opportunity[1] {
                    jumpstream_cost_pp = jumpstream::display_cost(chart, decimal, means);
                }
                let evasion = opportunity[7]
                    && (mines_per_head < 0.20
                        || (decimal == 19. && (0.25..=1.).contains(&mines_per_head)));
                if skip_partial
                    && ((opportunity[0] && !stream)
                        || (opportunity[1] && jumpstream_cost_pp.is_none())
                        || (opportunity[7] && !evasion))
                {
                    return None;
                }
                [
                    stamina_cost_pp,
                    jackspeed_cost_pp,
                    chordjack_cost_pp,
                    technical_cost_pp,
                    evasion_cost_pp,
                ] = technical::display_costs(
                    chart,
                    decimal,
                    [
                        opportunity[3] && !stable_stamina,
                        opportunity[4],
                        opportunity[5],
                        opportunity[6],
                        evasion,
                    ],
                );
                (u8::from(evasion_cost_pp.is_some()) << 7)
                    | (u8::from(technical_cost_pp.is_some()) << 6)
                    | (u8::from(chordjack_cost_pp.is_some()) << 5)
                    | (u8::from(jackspeed_cost_pp.is_some()) << 4)
                    | (u8::from(stable_stamina || stamina_cost_pp.is_some()) << 3)
                    | 0b0000_0100
                    | (u8::from(jumpstream_cost_pp.is_some()) << 1)
                    | u8::from(stream)
            }
            3201..=4800 => 0b0000_1101, // also Stream, Stamina
            4801..=8000 => 0b0001_1111, // also Jumpstream, JackSpeed
            _ => 0,
        };
        let mut inactive = 0;
        for (k, present) in opportunity.into_iter().enumerate() {
            if !present {
                inactive |= 1 << k;
            }
        }
        Some(Self {
            lane_costs_pp: None,
            numeric: validated & !inactive,
            inactive,
            jumpstream_cost_pp,
            stamina_cost_pp,
            jackspeed_cost_pp,
            chordjack_cost_pp,
            technical_cost_pp,
            evasion_cost_pp,
        })
    }
}

#[derive(Debug, Serialize)]
pub struct Readout {
    pub targets: [Target; 3],
    /// Present only when the 95% crossing resolves to one CPU level.
    pub profile: Option<Profile>,
}
#[derive(Debug, Serialize)]
pub struct Profile {
    pub anchor_level: u8,
    pub skill_multiplier: f64,
    pub axes: [Axis; 8],
}
#[derive(Debug, Serialize)]
pub struct Axis {
    pub axis: &'static str,
    pub cost_pp: f64,
    pub interval: Option<[f64; 2]>,
    pub status: AxisStatus,
}
#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AxisStatus {
    Relevant,
    Reversed,
    Neutral,
    Unresolved,
    StructuralZero,
    InsufficientCalibration,
}

fn readout(
    means: &[[f64; 9]; 10],
    widths: &[[f64; 9]; 10],
    has_mines: bool,
    three_keys: bool,
) -> Readout {
    let bounds = |i: usize, j: usize| {
        let v = means[i][j];
        let shape = if j == 0 {
            0.4 + (100. - v).abs() / 20.
        } else {
            0.04 + v.abs() / 4.
        };
        let radius = if j == 8 && !has_mines {
            0.
        } else {
            shape * widths[i][j]
        };
        [
            v - radius,
            if j == 0 {
                (v + radius).min(100.)
            } else {
                v + radius
            },
        ]
    };
    let reversed = (1..10).any(|i| bounds(i, 0)[1] < bounds(i - 1, 0)[0] - 0.5);
    let targets = [90u8, 95, 98].map(|goal| {
        let mut target = Target {
            target_pct: goal,
            level: None,
            status: TargetStatus::Nonmonotone,
            bracket_levels: [None, None],
        };
        if reversed {
            return target;
        }
        let below = (0..10)
            .take_while(|&i| bounds(i, 0)[1] < f64::from(goal))
            .count() as u8;
        let meets = (0..10)
            .find(|&i| bounds(i, 0)[0] >= f64::from(goal))
            .map(|i| i as u8 + 1);
        target.bracket_levels = [(below > 0).then_some(below), meets];
        target.status = if meets == Some(1) {
            TargetStatus::AtOrBelowRange
        } else if below == 10 {
            TargetStatus::AboveRange
        } else if meets == Some(below + 1) {
            target.level = meets;
            TargetStatus::Qualified
        } else {
            TargetStatus::Unresolved
        };
        target
    });
    let profile = targets[1].level.map(|level| Profile {
        anchor_level: level,
        skill_multiplier: 0.75,
        axes: array::from_fn(|k| {
            let i = usize::from(level - 1);
            let [lo, hi] = bounds(i, k + 1);
            let status = if k == 2 && three_keys {
                AxisStatus::InsufficientCalibration
            } else if k == 7 && !has_mines {
                AxisStatus::StructuralZero
            } else if lo > 0.1 {
                AxisStatus::Relevant
            } else if hi < -0.1 {
                AxisStatus::Reversed
            } else if lo >= -0.1 && hi <= 0.1 {
                AxisStatus::Neutral
            } else {
                AxisStatus::Unresolved
            };
            Axis {
                axis: SKILL_NAMES[k],
                cost_pp: means[i][k + 1],
                interval: (status != AxisStatus::InsufficientCalibration).then_some([lo, hi]),
                status,
            }
        }),
    });
    Readout { targets, profile }
}

fn map_rating(chart: &features::Chart, accuracy: [f64; 10]) -> f64 {
    let loss = accuracy
        .into_iter()
        .zip(coefficients::REFERENCE)
        .map(|(r, e)| ((100. - r) * (1. + chart.units / chart.heads) - (100. - e)).max(0.))
        .sum::<f64>()
        / 10.;
    let signal = loss + 2. * chart.heads / chart.duration;
    let knots = &coefficients::KNOTS;
    let i = knots.partition_point(|&(x, _)| x <= signal);
    if i == 0 {
        return knots[0].1;
    }
    if i == knots.len() {
        return knots[i - 1].1;
    }
    let (x0, y0) = knots[i - 1];
    let (x1, y1) = knots[i];
    y0 + (y1 - y0) * (signal - x0) / (x1 - x0)
}

/// Estimate an original dance-single chart without simulating plays.
/// `index` is its zero-based index in the imported song.
pub fn estimate(song: &Song, index: usize) -> Result<Estimate, String> {
    evaluate(song, index, false)
}

/// Prefer the original estimate. If the level or an active spoke is missing,
/// compute the full matched profile and its own level through 3,200 notes.
/// Run in the ratings worker and cache by chart digest.
pub fn estimate_for_song_select(song: &Song, index: usize) -> Result<Estimate, String> {
    evaluate(song, index, true)
}

fn evaluate(song: &Song, index: usize, complete: bool) -> Result<Estimate, String> {
    let chart = features::extract(song, index)?;
    let (means, opportunity) = network::predict(&chart);
    let decimal = map_rating(&chart, means.map(|row| row[0]));
    let scalar_qualified = chart.qualifies_scalar(decimal);
    let complete = complete && chart.source_notes <= 3200;
    let three_keys = opportunity[2];
    let calibrated = |widths| {
        chart
            .readouts_studied
            .then(|| readout(&means, widths, chart.mines > 0, three_keys))
    };
    let mut result = Estimate {
        estimator: ESTIMATOR,
        scale: SCALE,
        chart_digest: song.chart_digest(index),
        within_scalar_domain: scalar_qualified,
        within_studied_domain: chart.readouts_studied,
        within_matched_profile_domain: chart.matched_profile_studied,
        matched_spokes: if scalar_qualified {
            MatchedSpokes::original(&chart, opportunity, decimal, &means, complete)
        } else {
            None
        },
        lane_accuracy: None,
        decimal,
        level: decimal.round() as u8,
        expected: calibrated(&coefficients::EXPECTED),
        conservative: calibrated(&coefficients::TEACHER),
        means,
    };
    if complete
        && !result
            .matched_spokes
            .as_ref()
            .is_some_and(|s| s.numeric | s.inactive == u8::MAX)
        && let Some(lane) = technical::complete(&chart, opportunity)
    {
        let numeric = opportunity
            .iter()
            .enumerate()
            .fold(0u8, |mask, (i, &present)| mask | (u8::from(present) << i));
        result.decimal = lane.decimal;
        result.level = lane.decimal.round() as u8;
        result.within_scalar_domain = true;
        result.within_matched_profile_domain = true;
        result.lane_accuracy = Some(lane.accuracy);
        result.matched_spokes = Some(MatchedSpokes {
            numeric,
            inactive: !numeric,
            lane_costs_pp: Some(lane.costs),
            ..Default::default()
        });
    } else if scalar_qualified && result.matched_spokes.is_none() {
        // If numerical integration failed, preserve the original partial profile.
        result.matched_spokes = Some(MatchedSpokes::for_chart(
            &chart,
            opportunity,
            decimal,
            &means,
        ));
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_chart::formats::sm::{parse_sm, parse_ssc};

    #[test]
    fn song_select_reuses_complete_estimates_and_stops_at_3200() {
        for (n, bpm, fallback) in [(128usize, 120, false), (3200, 60, true), (3201, 60, false)] {
            let mut rows = vec!["1000"; n];
            rows.resize(n.next_multiple_of(16), "0000");
            let measures: Vec<_> = rows.chunks(16).map(|rows| rows.join("\n")).collect();
            let song = parse_sm(&format!(
                "#BPMS:0={bpm};#NOTES:dance-single::Hard:1::{};",
                measures.join(",\n")
            ))
            .unwrap();
            let original = estimate(&song, 0).unwrap();
            let selected = estimate_for_song_select(&song, 0).unwrap();
            assert_eq!(selected.lane_accuracy.is_some(), fallback);
            if fallback {
                assert!(!original.within_scalar_domain);
                assert!(selected.within_scalar_domain && selected.within_matched_profile_domain);
                assert!(!selected.within_studied_domain);
                let spokes = selected.matched_spokes.unwrap();
                assert_eq!(spokes.inactive, 0b1010_0110);
                assert_eq!(spokes.numeric, !spokes.inactive);
            } else {
                assert_eq!(
                    serde_json::to_string(&selected).unwrap(),
                    serde_json::to_string(&original).unwrap()
                );
            }
        }
    }

    #[test]
    fn song_select_rematches_every_active_cost_when_only_part_was_qualified() {
        use ddi_library::manifest::{ChartEstimate, ProfileSpoke};

        // All eight skills have opportunities. The mine ratio withholds
        // Evasion, and the triples share the same two-second window.
        let rows = ["1M00", "0101", "1110", "00M1"].repeat(4).join("\n");
        let song = parse_sm(&format!(
            "#BPMS:0=130;#NOTES:dance-single::Hard:1::{};",
            vec![rows; 30].join(",\n")
        ))
        .unwrap();
        let original = estimate(&song, 0).unwrap();
        assert_eq!(original.matched_spokes.unwrap().numeric & 128, 0);
        let selected = estimate_for_song_select(&song, 0).unwrap();
        assert_eq!(selected.means, original.means);
        let chart = features::extract(&song, 0).unwrap();
        assert_eq!(
            selected.decimal,
            map_rating(&chart, selected.lane_accuracy.unwrap())
        );
        let costs = selected
            .matched_spokes
            .as_ref()
            .unwrap()
            .lane_costs_pp
            .unwrap();
        let cached =
            ChartEstimate::from_rating_json(&serde_json::to_string(&selected).unwrap()).unwrap();
        assert_eq!(
            cached.profile.unwrap(),
            costs.map(|cost| {
                ProfileSpoke::Numeric(((cost.max(0.) * 100.).round() / 100.) as f32)
            })
        );
    }

    #[test]
    fn short_mine_charts_withhold_only_long_chord_runs_below_the_ceiling() {
        for (split, long) in [("0000", true), ("M000", true), ("1000", false)] {
            let mut rows = vec!["1000"; 912];
            rows[..9].copy_from_slice(&[
                "1100", "1100", "1100", "1100", split, "0110", "0110", "0110", "0110",
            ]);
            rows[10] = "M000";
            let measures: Vec<_> = rows.chunks(16).map(|rows| rows.join("\n")).collect();
            // The empty or mine-only row leaves 150 ms between the two middle chords.
            let song = parse_sm(&format!(
                "#BPMS:0=200;#NOTES:dance-single::Hard:1::{};",
                measures.join(",\n")
            ))
            .unwrap();
            let chart = features::extract(&song, 0).unwrap();
            assert_eq!(chart.has_long_chord_run(), long);
            let (means, opportunity) = network::predict(&chart);
            for (level, qualified) in [(18.999, !long), (19.0, true)] {
                let spokes = MatchedSpokes::for_chart(&chart, opportunity, level, &means);
                assert_eq!(spokes.numeric & (1 << 5) != 0, qualified);
                assert_eq!(spokes.chordjack_cost_pp.is_some(), qualified);
            }
        }
    }

    #[test]
    fn short_mine_chart_jumpstream_uses_a_closed_two_second_window_below_19() {
        for (last_triple, double, below_19) in
            [(48, true, false), (49, true, true), (49, false, false)]
        {
            let mut rows = vec!["1000"; 912];
            rows[0] = "M000";
            if double {
                rows[1] = "1100";
            }
            // At 125 ms per row the last three triples span 2 s or 2.125 s.
            for index in [8, 32, 40, last_triple] {
                rows[index] = "1110";
            }
            rows[40] = "1111"; // Four heads count as a single triple row.
            let measures: Vec<_> = rows.chunks(16).map(|rows| rows.join("\n")).collect();
            let song = parse_sm(&format!(
                "#BPMS:0=120;#NOTES:dance-single::Hard:1::{};",
                measures.join(",\n")
            ))
            .unwrap();
            let chart = features::extract(&song, 0).unwrap();
            let (means, opportunity) = network::predict(&chart);
            for (decimal, numeric) in [(18.999, below_19), (19.0, double)] {
                let spokes = MatchedSpokes::for_chart(&chart, opportunity, decimal, &means);
                assert_eq!(spokes.numeric & 2 != 0, numeric);
                assert_eq!(spokes.inactive & 2 != 0, !double);
                assert!(spokes.jumpstream_cost_pp.is_none());
            }
        }
    }

    #[test]
    fn jackspeed_is_inactive_on_a_mine_chart_with_only_chord_heads() {
        let measure = ["1100", "0011"].repeat(8).join("\n");
        let chart = vec![measure; 29].join(",\n");
        let song = parse_sm(&format!(
            "#BPMS:0=120;#NOTES:dance-single::Hard:1::{chart},M000;"
        ))
        .unwrap();
        let e = estimate(&song, 0).unwrap();
        let spokes = e.matched_spokes.unwrap();
        assert_ne!(spokes.inactive & (1 << 4), 0);
        assert_eq!(spokes.numeric & (1 << 4), 0);
        assert_eq!(spokes.jackspeed_cost_pp, None);
    }

    #[test]
    fn scalar_matched_profile_and_all_level_qualification() {
        for (notes, bpm, last_note, scalar, matched, readouts) in [
            (900, 120, "1000", true, true, true),
            (900, 120, "M000", true, true, true),
            (901, 120, "1000", true, true, false),
            (901, 120, "M000", true, false, false),
            (1200, 120, "1000", true, true, false),
            (1200, 120, "M000", true, false, false),
            (1201, 120, "1000", false, false, false), // just outside the risk cutoff
            (1201, 125, "1000", true, false, false),
            (3200, 120, "1000", true, false, false), // almost 400 seconds
            (3200, 60, "1000", false, false, false), // over 600 seconds
            (3200, 120, "L000", false, false, false),
            (3201, 120, "1000", true, false, false),
            (4800, 120, "1000", true, false, false),
            (4801, 120, "1000", false, false, false), // below the ceiling at 600 seconds
            (4801, 150, "1000", true, false, false),
            (8000, 250, "1000", true, false, false),
            (8001, 250, "1000", false, false, false),
            (901, 60, "1000", false, false, false), // over 180 seconds
            (901, 120, "L000", false, false, false),
        ] {
            let mut rows = vec!["1000"; notes];
            rows[notes - 1] = last_note;
            if matches!(notes, 901 | 1200) && last_note == "M000" {
                // Both chord opportunities, with the same source note count.
                rows[..5].copy_from_slice(&["1100", "1110", "0000", "0000", "0000"]);
            }
            rows.resize(notes.next_multiple_of(16), "0000");
            let measures: Vec<_> = rows.chunks(16).map(|rows| rows.join("\n")).collect();
            let song = parse_sm(&format!(
                "#BPMS:0={bpm};#NOTES:dance-single::Hard:1::{};",
                measures.join(",\n")
            ))
            .unwrap();
            let estimate = estimate(&song, 0).unwrap();
            assert_eq!(estimate.within_scalar_domain, scalar);
            if notes > 4800 && scalar {
                assert_eq!(estimate.decimal, 19.0);
                let chart = features::extract(&song, 0).unwrap();
                assert!(!chart.qualifies_scalar(18.999)); // rounds to the same displayed tenth
            }
            assert_eq!(estimate.within_matched_profile_domain, matched);
            let json = serde_json::to_string(&estimate).unwrap();
            let stored = ddi_library::manifest::ChartEstimate::from_rating_json(&json).unwrap();
            assert_eq!(stored.scalar, scalar);
            assert_eq!(stored.profile.is_some(), scalar);
            assert_eq!(stored.studied, matched);
            if scalar && matches!(notes, 901 | 1200) && last_note == "M000" {
                let chart = features::extract(&song, 0).unwrap();
                let (_, opportunity) = network::predict(&chart);
                for (decimal, numeric) in [(18.999, 0b1111_1111), (19.0, 0b1111_1110)] {
                    let spokes =
                        MatchedSpokes::for_chart(&chart, opportunity, decimal, &estimate.means);
                    assert_eq!(spokes.numeric, numeric);
                    assert!(spokes.jackspeed_cost_pp.is_some());
                    assert!(spokes.chordjack_cost_pp.is_some());
                    assert_eq!(spokes.technical_cost_pp.is_some(), decimal == 19.0);
                    assert!(spokes.evasion_cost_pp.is_some());
                    assert!(spokes.jumpstream_cost_pp.is_none());
                    assert!(spokes.stamina_cost_pp.is_none());
                }
            }
            if scalar && matches!(notes, 1201 | 3200) {
                use ddi_library::manifest::ProfileSpoke;
                // These single-head charts pass the Stream display-sensitivity check at the band edges.
                let profile = stored.profile.unwrap();
                assert!(matches!(profile[0], ProfileSpoke::Numeric(_)));
                assert_eq!(profile[1], ProfileSpoke::Inactive);
                assert!(matches!(profile[6], ProfileSpoke::Numeric(_)));
            }
            let mut legacy = serde_json::to_value(&estimate).unwrap();
            legacy
                .as_object_mut()
                .unwrap()
                .remove("within_matched_profile_domain");
            legacy.as_object_mut().unwrap().remove("matched_spokes");
            let old = ddi_library::manifest::ChartEstimate::from_rating_json(&legacy.to_string())
                .unwrap();
            assert_eq!(old.profile.is_some(), readouts);
            assert_eq!(estimate.within_studied_domain, readouts);
            assert_eq!(estimate.expected.is_some(), readouts);
            assert_eq!(estimate.conservative.is_some(), readouts);
        }
    }

    #[test]
    fn lower_band_jumpstream_uses_the_qualified_cost_in_song_select() {
        use ddi_library::manifest::{ChartEstimate, ProfileSpoke};

        // Single heads around one two-head row every 40 sixteenths.
        let rows: Vec<_> = (0..1600)
            .map(|i| {
                if i % 40 == 0 {
                    "1001"
                } else {
                    ["1000", "0100", "0010", "0001"][i % 4]
                }
            })
            .collect();
        let measures = rows.chunks(16).map(|r| r.join("\n")).collect::<Vec<_>>();
        let song = parse_sm(&format!(
            "#BPMS:0=204;#NOTES:dance-single::Hard:1::{};",
            measures.join(",\n")
        ))
        .unwrap();
        let estimate = estimate(&song, 0).unwrap();
        let stored =
            ChartEstimate::from_rating_json(&serde_json::to_string(&estimate).unwrap()).unwrap();
        assert_eq!(estimate.decimal, 19.0);
        assert!((estimate.means[9][2] - 0.42114535).abs() < 1e-5);
        assert_eq!(stored.profile.unwrap()[1], ProfileSpoke::Numeric(0.50));

        let chart = features::extract(&song, 0).unwrap();
        let mut means = [[0.; 9]; 10];
        // At 9.5 the matched row is level 5. The unrounded raw cost decides
        // eligibility, even when both costs would display as 1.00.
        means[4][2] = 1.;
        let opportunity = [true; 8];
        let at = MatchedSpokes::for_chart(&chart, opportunity, 9.5, &means);
        assert_ne!(at.numeric & 2, 0);
        assert!((0.9..=1.1).contains(&at.jumpstream_cost_pp.unwrap()));
        means[4][2] = 1.00001;
        let above = MatchedSpokes::for_chart(&chart, opportunity, 9.5, &means);
        assert_eq!(above.numeric & 2, 0);
        assert!(above.jumpstream_cost_pp.is_none());

        // Both sides of the lower level cutoff display as 16.0.
        means[7][2] = 1.5;
        means[8][2] = 2.5;
        means[9][2] = 3.5;
        let below = MatchedSpokes::for_chart(&chart, opportunity, 15.999, &means);
        assert_eq!(below.numeric & 2, 0);
        assert!(below.jumpstream_cost_pp.is_none());
        for decimal in [16.0, 17.5, 19.0] {
            let spokes = MatchedSpokes::for_chart(&chart, opportunity, decimal, &means);
            let raw = ddi_library::manifest::matched_profile(decimal, &means)[1];
            assert_ne!(spokes.numeric & 2, 0);
            assert_eq!(spokes.jumpstream_cost_pp, Some(raw));
        }
    }

    #[test]
    fn short_mine_chart_stream_checks_density_level_and_display_sensitivity() {
        let measure = ["1M00"; 16].join("\n");
        let measures = vec![measure; 30].join(",\n");
        for (extra, equal_counts) in [("0000", true), ("00M0", false)] {
            let song = parse_sm(&format!(
                "#BPMS:0=120;#NOTES:dance-single::Hard:1::{measures},{extra};"
            ))
            .unwrap();
            let chart = features::extract(&song, 0).unwrap();
            let mut opportunity = [false; 8];
            opportunity[0] = true;
            for (level, cost, numeric) in [
                (18.999, 17.38, equal_counts),
                (19.0, 17.38, false),
                (18.999, 6.15, false),
            ] {
                let mut means = [[0.; 9]; 10];
                means[9][1] = cost;
                let spokes = MatchedSpokes::for_chart(&chart, opportunity, level, &means);
                assert_eq!(spokes.numeric & 1 != 0, numeric);
                assert_eq!(spokes.inactive & 1, 0);
            }
        }
    }

    #[test]
    fn evasion_and_stamina_use_playable_heads_and_the_unrounded_chart_level() {
        for (heads, mines, decimal, numeric) in [
            (800, 159, 18.999, true),
            (800, 160, 18.999, false),
            (800, 160, 19., false),
            (800, 200, 19., false), // The longer band alone qualifies these mine-heavy charts.
            (1199, 1, 16., true),
            (1200, 1, 16., true),
            (1600, 319, 16., true),
            (1600, 320, 19., false),
            (1600, 399, 19., false),
            (1600, 400, 18.999, false),
            (1600, 400, 19., true),
            (1600, 1600, 19., true),
            (1500, 1501, 19., false),
            (1601, 1600, 19., false),
        ] {
            let mut rows: Vec<_> = (0..heads)
                .map(|i| {
                    if heads + i < mines {
                        "1MM0"
                    } else if i < mines {
                        "1M00"
                    } else {
                        "1000"
                    }
                })
                .collect();
            rows.resize(rows.len().next_multiple_of(16), "0000");
            let measures = rows
                .chunks(16)
                .map(|r| r.join("\n"))
                .collect::<Vec<_>>()
                .join(",\n");
            let song = parse_sm(&format!(
                "#BPMS:0=180;#NOTES:dance-single::Hard:1::{measures};"
            ))
            .unwrap();
            let chart = features::extract(&song, 0).unwrap();
            assert_eq!(chart.source_notes, heads + mines);
            let mut opportunity = [false; 8];
            opportunity[3] = true;
            opportunity[7] = true;
            let spokes = MatchedSpokes::for_chart(&chart, opportunity, decimal, &[[0.; 9]; 10]);
            assert_eq!(
                spokes.evasion_cost_pp.is_some(),
                numeric,
                "{mines} / {decimal}"
            );
            assert_eq!(spokes.numeric & 128 != 0, numeric);
            assert_eq!(spokes.inactive & 128, 0);
            if chart.source_notes <= 1200 {
                assert_eq!(spokes.numeric & 8 != 0, numeric || decimal == 19.0);
                assert_eq!(spokes.inactive & 8, 0);
                assert!(spokes.stamina_cost_pp.is_none());
            }
        }
    }

    #[test]
    fn lane_spokes_match_the_frozen_readouts_and_survive_display_rounding() {
        use ddi_library::manifest::{ChartEstimate, ProfileSpoke};

        // Repeated taps, chords and mine conflicts during both a hold and a roll.
        let measure = [
            "2000", "0100", "0011", "M000", "3000", "0101", "0004", "0010", "000M", "1100", "0010",
            "0003", "0100", "0011", "1000", "0001",
        ]
        .join("\n");
        let measures = vec![measure; 88].join(",\n");
        let song_at = |bpm| {
            parse_sm(&format!(
                "#BPMS:0={bpm};#NOTES:dance-single::Hard:1::{measures};"
            ))
            .unwrap()
        };
        let song = song_at(210);
        let chart = features::extract(&song, 0).unwrap();
        // Independently recorded with the qualified reference, at a fractional
        // ability (both adjacent levels needed) and the upper plateau.
        for (decimal, stamina, jack, technical, evasion) in [
            (
                17.37,
                38.02939256667603,
                2.07030734264083,
                2.924199507873387,
                2.9713698762280427,
            ),
            (
                19.,
                30.598072189021526,
                3.583873665408298,
                2.3965194803164795,
                1.2126272335377495,
            ),
        ] {
            let [s, j, c, t, e] = technical::display_costs(&chart, decimal, [true; 5]);
            assert!((s.unwrap() - stamina).abs() < 1e-8);
            assert!((j.unwrap() - jack).abs() < 1e-8);
            assert_eq!(c, Some(0.));
            assert!((t.unwrap() - technical).abs() < 1e-8);
            assert!((e.unwrap() - evasion).abs() < 1e-8);
        }
        let estimate = estimate(&song, 0).unwrap();
        let matched = estimate.matched_spokes.as_ref().unwrap();
        let stored =
            ChartEstimate::from_rating_json(&serde_json::to_string(&estimate).unwrap()).unwrap();
        assert!(matched.stamina_cost_pp.is_none()); // The network spoke is stable on this chart.
        for (axis, cost) in [
            (4, matched.jackspeed_cost_pp),
            (5, matched.chordjack_cost_pp),
            (6, matched.technical_cost_pp),
            (7, matched.evasion_cost_pp),
        ] {
            assert_eq!(
                stored.profile.unwrap()[axis],
                ProfileSpoke::Numeric(((cost.unwrap().max(0.) * 100.).round() / 100.) as f32)
            );
        }

        // At this tempo the network fails the Stamina display check on the same pattern.
        let fallback = super::estimate(&song_at(135), 0).unwrap();
        let cost = fallback
            .matched_spokes
            .as_ref()
            .unwrap()
            .stamina_cost_pp
            .unwrap();
        assert!((cost - 3.7282580467347253).abs() < 1e-8);
        let stored =
            ChartEstimate::from_rating_json(&serde_json::to_string(&fallback).unwrap()).unwrap();
        assert_eq!(stored.profile.unwrap()[3], ProfileSpoke::Numeric(3.73));
    }

    #[test]
    fn partial_spokes_follow_the_qualified_band_and_chart_opportunities() {
        use ddi_library::manifest::{ChartEstimate, ProfileSpoke};
        for (notes, numeric) in [
            (1200, 255),
            (1201, 127),
            (3200, 127),
            (3201, 13),
            (4800, 13),
            (4801, 31),
            (8000, 31),
        ] {
            // One, two and three simultaneous heads. Only Evasion is structurally inactive.
            let mut remaining = notes;
            let mut rows = Vec::new();
            for (row, count) in [("1000", 1), ("0110", 2), ("1110", 3)].into_iter().cycle() {
                if remaining < count {
                    break;
                }
                rows.push(row);
                remaining -= count;
            }
            rows.extend(std::iter::repeat_n("1000", remaining));
            rows.resize(rows.len().next_multiple_of(16), "0000");
            let measures = rows.chunks(16).map(|r| r.join("\n")).collect::<Vec<_>>();
            let song = parse_sm(&format!(
                "#BPMS:0=180;#NOTES:dance-single::Hard:1::{};",
                measures.join(",\n")
            ))
            .unwrap();
            let e = estimate(&song, 0).unwrap();
            assert!(e.within_scalar_domain, "{notes}");
            let profile = ChartEstimate::from_rating_json(&serde_json::to_string(&e).unwrap())
                .unwrap()
                .profile
                .unwrap();
            if matches!(notes, 1201 | 3200) {
                assert_eq!(e.decimal, 19.0);
                // Independent frozen lane readout on these repeated-chord fixtures.
                let chordjack = if notes == 1201 {
                    1.9910085938355433
                } else {
                    0.7480055173857898
                };
                let matched = e.matched_spokes.unwrap().chordjack_cost_pp.unwrap();
                assert!((matched - chordjack).abs() < 1e-8);
                assert_eq!(
                    profile[5],
                    ProfileSpoke::Numeric(((chordjack * 100.).round() / 100.) as f32)
                );
                let raw = e.means[9][2];
                assert!(raw > 1.0);
                assert_eq!(
                    profile[1],
                    ProfileSpoke::Numeric(((raw * 100.).round() / 100.) as f32)
                );
            }
            for (k, state) in profile.iter().enumerate() {
                match (k, numeric & (1 << k) != 0) {
                    (7, _) => assert_eq!(*state, ProfileSpoke::Inactive),
                    (_, true) => {
                        assert!(matches!(state, ProfileSpoke::Numeric(_)), "{notes} / {k}")
                    }
                    _ => assert_eq!(*state, ProfileSpoke::Unavailable),
                }
            }
        }
    }

    #[test]
    fn long_scalar_uses_playable_heads_for_density() {
        let charts = ["1000", "M000"].map(|row| {
            let measure = ["0100", row].repeat(8).join("\n");
            vec![measure; 125].join(",\n")
        });
        let song = parse_sm(&format!(
            "#BPMS:0=90;#NOTES:dance-single::Hard:1::{};#NOTES:dance-single::Hard:1::{};",
            charts[0], charts[1]
        ))
        .unwrap();
        let taps = features::extract(&song, 0).unwrap();
        let mines = features::extract(&song, 1).unwrap();
        assert_eq!(taps.duration, mines.duration);
        assert_eq!(taps.heads, 2.0 * mines.heads);
        assert!(taps.qualifies_scalar(19.));
        assert!(!mines.qualifies_scalar(19.));
    }

    #[test]
    fn bundled_chart_matches_the_frozen_scalar_curve_and_radar() {
        let song = parse_ssc(include_str!(
            "../../../assets/songs/beatucada/Beatucada.ssc"
        ))
        .unwrap();
        let r = estimate(&song, 5).unwrap();
        assert_eq!(
            r.chart_digest.to_string(),
            "b94f32ea53af58eb5e7fdf0f2eee315d"
        );
        assert!(r.within_studied_domain);
        assert!((r.decimal - 10.49627296).abs() < 1e-5);
        assert_eq!(r.level, 10);
        assert!((r.means[4][0] - 77.35601044).abs() < 1e-5);
        let p = r.expected.unwrap().profile.unwrap();
        assert_eq!(p.anchor_level, 10);
        assert_eq!(p.axes[7].status, AxisStatus::StructuralZero);
        assert!((p.axes[6].cost_pp - 0.10523347).abs() < 1e-5);
        assert!(r.conservative.unwrap().profile.is_none());
        assert!(estimate(&song, 2).is_err()); // dance-double
        assert!(estimate(&song, usize::MAX).is_err());
    }

    #[test]
    fn short_chart_estimates_and_unqualified_spokes_stay_distinct() {
        let song =
            parse_sm("#BPMS:0=120;#NOTES:dance-single::Easy:1::1000\n0100\n0010\n000L;").unwrap();
        let r = estimate(&song, 0).unwrap();
        assert!(!r.within_studied_domain);
        assert!(!r.within_scalar_domain);
        assert!(r.expected.is_none() && r.conservative.is_none());
        assert!((r.decimal - 5.51752514).abs() < 1e-5);
        // A unique 95% crossing does not qualify Handstream on three-key rows.
        let mut means = [[0.; 9]; 10];
        for (i, row) in means.iter_mut().enumerate() {
            row[0] = 90. + i as f64;
        }
        let p = readout(&means, &[[0.; 9]; 10], false, true)
            .profile
            .unwrap();
        assert_eq!(p.axes[2].status, AxisStatus::InsufficientCalibration);
        assert!(p.axes[2].interval.is_none());
    }
}
