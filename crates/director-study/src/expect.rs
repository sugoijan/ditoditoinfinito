//! What the evaluation expects of a player at each bar, made from the
//! estimator's expected points by part (`ddi_rating::expected_parts`,
//! `lane-parts-v0`) and the player's own usual on the chart (round E4,
//! plan `announcer-revamp`, section 2.6; every choice PROPOSED). The
//! director's core takes the numbers alone
//! ([`ddi_voice_director::Expectation`]) and does not know the estimator;
//! this is the study's piece between the two. Nothing in the game calls
//! it.
//!
//! - **The height** is the usual (a share of the most points).
//! - **The shape** is the estimator's at the CPU level a player of that
//!   usual stands at: between the two levels whose whole-song values the
//!   usual falls between, each part's points, most and spread
//!   interpolated by where the usual falls ([`placed`]); at the nearer
//!   end level outside them. Interpolated rather than the nearest level
//!   so that the shape and its spread move smoothly with the usual: the
//!   levels' shapes differ most where a chart is a stretch (round E2),
//!   and a usual halfway between two levels would otherwise take one of
//!   them whole.
//! - **The spread** is the estimator's `trend_sd` (points of accuracy)
//!   as a share.

use ddi_rating::PartPoints;
use ddi_voice_director::{Expectation, PartExpected};

/// Where a usual stands among the levels: the two levels read (from 0,
/// level 1) and the weight of the second.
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

/// Where `usual` (a share) stands among `levels`' whole songs: between
/// the first two neighboring levels whose whole songs it falls between,
/// weighted by where; else at the level whose whole song is nearest.
/// None where no level has a most or the usual is not a number.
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

/// What is expected at each bar of a player whose usual on the chart is
/// `usual` (a share), from the estimator's expected points by part at
/// the ten levels: the parts are the bars, from bar 0. None as
/// [`placed`].
pub fn expectation(levels: &[Vec<PartPoints>; 10], usual: f64) -> Option<Expectation> {
    let at = placed(levels, usual)?;
    let (a, b) = (&levels[at.lower], &levels[at.upper]);
    let w = at.weight;
    let mix = |x: f64, y: f64| (1.0 - w) * x + w * y;
    let parts = a
        .iter()
        .zip(b)
        .map(|(x, y)| PartExpected {
            points: mix(x.points, y.points),
            most: mix(x.most, y.most),
            spread: mix(x.trend_sd, y.trend_sd) / 100.0,
        })
        .collect();
    Some(Expectation { usual, parts })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(shares: &[f64], sd: f64) -> Vec<PartPoints> {
        shares
            .iter()
            .map(|s| PartPoints {
                points: s * 500.0,
                most: 500.0,
                trend_sd: sd,
            })
            .collect()
    }

    /// Ten levels, each two points better than the last, an easy first
    /// half (ten points over) and a hard second half.
    fn levels() -> [Vec<PartPoints>; 10] {
        std::array::from_fn(|l| {
            let w = 0.70 + 0.02 * l as f64;
            level(&[w + 0.1, w + 0.1, w - 0.1, w - 0.1], 8.0 - 0.5 * l as f64)
        })
    }

    #[test]
    fn a_usual_between_two_levels_reads_both() {
        let levels = levels();
        let at = placed(&levels, 0.775).unwrap();
        assert_eq!((at.lower, at.upper), (3, 4));
        assert!((at.weight - 0.75).abs() < 1e-9);
        let e = expectation(&levels, 0.775).unwrap();
        assert_eq!(e.usual, 0.775);
        assert_eq!(e.parts.len(), 4);
        // The shape is the levels' (ten points either side), the spread
        // between theirs as a share.
        let first = e.at(0, 1);
        assert!((first.expected - 0.875).abs() < 1e-9, "{first:?}");
        assert!((first.spread - 0.06125).abs() < 1e-9, "{first:?}");
        assert!((e.at(2, 3).expected - 0.675).abs() < 1e-9);
    }

    #[test]
    fn a_usual_past_the_levels_reads_the_nearer_end() {
        let levels = levels();
        let low = placed(&levels, 0.40).unwrap();
        assert_eq!((low.lower, low.upper, low.weight), (0, 0, 0.0));
        let high = placed(&levels, 0.99).unwrap();
        assert_eq!((high.lower, high.upper, high.weight), (9, 9, 0.0));
        let e = expectation(&levels, 0.99).unwrap();
        assert!((e.at(2, 3).expected - 0.89).abs() < 1e-9);
        assert_eq!(e.at(0, 1).expected, ddi_voice_director::MOST_EXPECTED);
        assert!((e.parts[0].spread - 0.035).abs() < 1e-12);
        // On a level exactly: that level's shape and spread.
        let on = expectation(&levels, 0.74).unwrap();
        assert!((on.parts[0].spread - 0.07).abs() < 1e-9);
        assert!((on.at(0, 1).expected - 0.84).abs() < 1e-9);
        assert_eq!(placed(&levels, f64::NAN), None);
        let empty: [Vec<PartPoints>; 10] = std::array::from_fn(|_| Vec::new());
        assert_eq!(expectation(&empty, 0.8), None);
    }
}
