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

/// The fewest plays a usual is made from (round S5c's `EXPECTED_PLAYS`).
pub const USUAL_FROM: usize = 2;

/// The median of `v`; none where it is empty.
pub fn median(v: &[f64]) -> Option<f64> {
    let mut s: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(s[n / 2]),
        _ => Some((s[n / 2 - 1] + s[n / 2]) / 2.0),
    }
}

fn variance(v: &[f64]) -> Option<f64> {
    if v.len() < 2 {
        return None;
    }
    let m = v.iter().sum::<f64>() / v.len() as f64;
    Some(v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64)
}

/// The usual from a chart's earlier plays (their accuracies, a share,
/// oldest first): the median of the last `last`, from [`USUAL_FROM`]
/// (round S5c's with `last` five; round E5a compares ten).
pub fn usual_of_last(plays: &[f64], last: usize) -> Option<f64> {
    let from = plays.len().saturating_sub(last);
    (plays.len() - from >= USUAL_FROM)
        .then(|| median(&plays[from..]))
        .flatten()
}

/// The levels' whole songs made monotone (each at least the one below),
/// read at `level` (1 to 10, between two in a straight line); none where
/// a level has no most.
pub fn whole_at(levels: &[Vec<PartPoints>; 10], level: f64) -> Option<f64> {
    let m = monotone(levels)?;
    let x = level.clamp(1.0, 10.0) - 1.0;
    let i = (x.floor() as usize).min(8);
    Some(m[i] + (m[i + 1] - m[i]) * (x - i as f64))
}

fn monotone(levels: &[Vec<PartPoints>; 10]) -> Option<[f64; 10]> {
    let mut m = [0.0; 10];
    for (l, parts) in levels.iter().enumerate() {
        m[l] = whole(parts)?;
        if l > 0 {
            m[l] = m[l].max(m[l - 1]);
        }
    }
    Some(m)
}

/// The level (1 to 10) at which the levels' whole songs, made monotone,
/// are `share` (round E1's placement, on this curve): the ends where it
/// is past them.
pub fn level_of(levels: &[Vec<PartPoints>; 10], share: f64) -> Option<f64> {
    let m = monotone(levels)?;
    if !share.is_finite() {
        return None;
    }
    if share <= m[0] {
        return Some(1.0);
    }
    if share >= m[9] {
        return Some(10.0);
    }
    (0..9)
        .find(|&i| share >= m[i] && share <= m[i + 1] && m[i + 1] > m[i])
        .map(|i| i as f64 + 1.0 + (share - m[i]) / (m[i + 1] - m[i]))
}

/// A usual shrunk toward the chart's expectation at the player's level
/// elsewhere (round E5a, PROPOSED).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shrunk {
    /// The usual (a share).
    pub usual: f64,
    /// The chart's own plays' median.
    pub own: f64,
    /// The chart's whole song at the player's level elsewhere.
    pub prior: f64,
    /// The weight of the own median (1: the prior counts for nothing).
    pub weight: f64,
}

/// The median of the chart's own earlier plays `own` (shares, at least
/// [`USUAL_FROM`]) shrunk toward the chart's whole song at the player's
/// level elsewhere, `elsewhere` being the player's levels placed on other
/// charts ([`level_of`], one a chart), each weighed by how far it is
/// known to stray, with no constant fitted (round E5a, PROPOSED):
///
/// - the own median's variance is `(pi / 2) s^2 / n` (the large-sample
///   variance of a median), `s` the own plays' standard deviation, `n`
///   how many;
/// - the prior's is how far the player's level strays from chart to chart
///   (`elsewhere`'s variance, `s_l^2`) and how far their median is from
///   their true level (`(pi / 2) s_l^2 / k`, `k` charts), made accuracy by
///   the chart's whole song's slope there (points a level, read over a
///   level around it): `slope^2 s_l^2 (1 + pi / (2 k))`;
/// - the usual is the two weighed by the inverse of their variances.
///
/// With fewer than two levels elsewhere the own median alone (weight 1);
/// none with fewer than [`USUAL_FROM`] own plays.
pub fn shrunk(own: &[f64], elsewhere: &[f64], levels: &[Vec<PartPoints>; 10]) -> Option<Shrunk> {
    if own.len() < USUAL_FROM {
        return None;
    }
    let m = median(own)?;
    let alone = Shrunk {
        usual: m,
        own: m,
        prior: f64::NAN,
        weight: 1.0,
    };
    let (Some(level), Some(s_l2)) = (median(elsewhere), variance(elsewhere)) else {
        return Some(alone);
    };
    let Some(prior) = whole_at(levels, level) else {
        return Some(alone);
    };
    let (lo, hi) = ((level - 0.5).max(1.0), (level + 0.5).min(10.0));
    let slope = match (whole_at(levels, lo), whole_at(levels, hi)) {
        (Some(a), Some(b)) if hi > lo => (b - a) / (hi - lo),
        _ => 0.0,
    };
    let half_pi = std::f64::consts::FRAC_PI_2;
    let v_own = half_pi * variance(own).unwrap_or(0.0) / own.len() as f64;
    let v_prior = slope * slope * s_l2 * (1.0 + half_pi / elsewhere.len() as f64);
    let weight = if v_own + v_prior > 0.0 {
        v_prior / (v_own + v_prior)
    } else {
        1.0
    };
    Some(Shrunk {
        usual: weight * m + (1.0 - weight) * prior,
        own: m,
        prior,
        weight,
    })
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

    /// Round E5a: the usual of the last plays, from two.
    #[test]
    fn a_usual_is_the_median_of_the_last_plays() {
        let near = |a: Option<f64>, b: f64| a.is_some_and(|a| (a - b).abs() < 1e-12);
        assert_eq!(usual_of_last(&[0.9], 5), None);
        assert!(near(usual_of_last(&[0.9, 0.8], 5), 0.85));
        let plays = [0.5, 0.5, 0.5, 0.9, 0.8, 0.85, 0.7, 0.95];
        assert!(near(usual_of_last(&plays, 5), 0.85));
        assert!(near(usual_of_last(&plays, 10), 0.75));
        assert_eq!(median(&[]), None);
    }

    /// Round E5a: the levels' whole songs read both ways.
    #[test]
    fn a_level_and_its_whole_song_read_both_ways() {
        let levels = levels();
        // Whole songs 0.70 + 0.02 l: level 4.5 is 0.77.
        assert!((whole_at(&levels, 4.5).unwrap() - 0.77).abs() < 1e-9);
        assert!((level_of(&levels, 0.77).unwrap() - 4.5).abs() < 1e-9);
        assert_eq!(level_of(&levels, 0.5), Some(1.0));
        assert_eq!(level_of(&levels, 0.99), Some(10.0));
        assert_eq!(whole_at(&levels, 12.0), whole_at(&levels, 10.0));
    }

    /// Round E5a: the own median shrunk toward the prior by the two
    /// variances; alone where the player has no level elsewhere.
    #[test]
    fn a_usual_shrinks_toward_the_level_elsewhere_by_the_variances() {
        let levels = levels();
        // Own plays around 0.80; elsewhere the player is level 4 (0.76).
        let own = [0.78, 0.80, 0.82, 0.79, 0.81];
        let elsewhere = [3.5, 4.0, 4.5, 4.0, 3.75, 4.25];
        let s = shrunk(&own, &elsewhere, &levels).unwrap();
        assert_eq!(s.own, 0.80);
        assert!((s.prior - 0.76).abs() < 1e-9, "{s:?}");
        // Own: (pi/2) 0.00025 / 5; prior: 0.02^2 x 0.125 x (1 + pi/12).
        let v_own = std::f64::consts::FRAC_PI_2 * 0.00025 / 5.0;
        let v_prior = 0.0004 * 0.125 * (1.0 + std::f64::consts::FRAC_PI_2 / 6.0);
        let w = v_prior / (v_own + v_prior);
        assert!((s.weight - w).abs() < 1e-9, "{s:?} {w}");
        assert!((s.usual - (w * 0.80 + (1.0 - w) * 0.76)).abs() < 1e-9);
        assert!(s.usual < 0.80 && s.usual > 0.76);
        // Noisier own plays lean more on the prior.
        let noisy = shrunk(&[0.70, 0.90, 0.80, 0.75, 0.85], &elsewhere, &levels).unwrap();
        assert!(noisy.weight < s.weight);
        // No level elsewhere, or one chart only: the own median.
        assert_eq!(shrunk(&own, &[], &levels).unwrap().usual, 0.80);
        assert_eq!(shrunk(&own, &[4.0], &levels).unwrap().weight, 1.0);
        assert_eq!(shrunk(&[0.8], &elsewhere, &levels), None);
    }
}
