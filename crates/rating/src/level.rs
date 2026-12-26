//! A player on the ten CPU levels: a play placed on its chart's curve (the
//! accuracy expected at each level), a level made of placements, and a
//! curve read back at it (round C2's study of kept plays, moved here in
//! round MC so that the game's experimental remarks and the study read one
//! copy; PROPOSED). Whatever a curve's values are in (points of accuracy,
//! or a share), the accuracy placed on it is in the same.
use crate::parts::{PartPoints, expected_parts, whole};
use ddi_chart::{ChartDigest, Song};

/// The median of `v`'s finite values; none where it has none.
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

/// A curve of the ten levels' values made monotone (each at least the
/// one below it).
pub fn monotone(curve: &[f64; 10]) -> [f64; 10] {
    let mut m = *curve;
    for i in 1..10 {
        m[i] = m[i].max(m[i - 1]);
    }
    m
}

/// `curve` made monotone, read at `level` (1 to 10, between two in a
/// straight line; past them, the end).
pub fn at_level(curve: &[f64; 10], level: f64) -> f64 {
    let m = monotone(curve);
    let x = level.clamp(1.0, 10.0) - 1.0;
    let i = (x.floor() as usize).min(8);
    m[i] + (m[i + 1] - m[i]) * (x - i as f64)
}

/// The CPU level (1 to 10) whose expected accuracy on `curve` is `acc`,
/// and whether it was below level 1's (-1) or above level 10's (1).
pub fn placement(curve: &[f64; 10], acc: f64) -> (f64, i8) {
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

/// A player's level from their `placements` (oldest first): the median of
/// the last `last`; none from fewer than `from`.
pub fn level_of_last(placements: &[f64], last: usize, from: usize) -> Option<f64> {
    (placements.len() >= from)
        .then(|| median(&placements[placements.len().saturating_sub(last)..]))
        .flatten()
}

/// The ten levels' whole songs ([`whole`]): the curve, in shares, that
/// [`crate::parts_at_usual`] reads a usual between; none where a level has
/// no most.
pub fn wholes(levels: &[Vec<PartPoints>; 10]) -> Option<[f64; 10]> {
    let mut m = [0.0; 10];
    for (l, parts) in levels.iter().enumerate() {
        m[l] = whole(parts)?;
    }
    Some(m)
}

/// Chart `index` of `song`'s curve in shares: [`wholes`] of its
/// [`expected_parts`], the whole song one part. An error where that is
/// one (a chart outside its domain).
pub fn curve(song: &Song, index: usize) -> Result<[f64; 10], String> {
    wholes(&expected_parts(song, index, &[])?.levels)
        .ok_or_else(|| "a level has no most".to_string())
}

/// The curves ([`curve`]) of `song`'s charts whose contents are `wanted`,
/// in the song's order: every one of them the song has is answered, with
/// none where the estimator refuses it, never left out.
pub fn curves(song: &Song, wanted: &[ChartDigest]) -> Vec<(ChartDigest, Option<[f64; 10]>)> {
    (0..song.charts.len())
        .map(|i| (song.chart_digest(i), i))
        .filter(|(d, _)| wanted.contains(d))
        .map(|(d, i)| (d, curve(song, i).ok()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A curve in points, level 6 below level 5.
    const CURVE: [f64; 10] = [50., 60., 70., 80., 86., 85., 90., 94., 96., 98.];

    #[test]
    fn a_play_is_placed_where_the_curve_expects_it() {
        assert_eq!(placement(&CURVE, 40.), (1., -1));
        assert_eq!(placement(&CURVE, 99.), (10., 1));
        assert_eq!(placement(&CURVE, 65.), (2.5, 0));
        assert_eq!(placement(&CURVE, 88.), (6.5, 0)); // monotone: from 86 at level 6
        assert_eq!(placement(&[7.; 10], 7.), (1., 0));
        for level in [1., 2.5, 4.25, 6.5, 9.9, 10.] {
            let (back, off) = placement(&CURVE, at_level(&CURVE, level));
            assert!((back - level).abs() < 1e-9 && off == 0, "{level} {back}");
        }
        // The same in shares.
        let shares = CURVE.map(|v| v / 100.);
        assert!((placement(&shares, 0.65).0 - 2.5).abs() < 1e-9);
    }

    #[test]
    fn a_level_is_the_median_of_the_last_placements() {
        assert_eq!(level_of_last(&[], 50, 0), None);
        assert_eq!(level_of_last(&[4., 5.], 50, 3), None);
        assert_eq!(level_of_last(&[4., 9., 5.], 50, 3), Some(5.));
        // The last two alone: the first is let go.
        assert_eq!(level_of_last(&[1., 6., 7.], 2, 1), Some(6.5));
        assert_eq!(median(&[3., f64::NAN, 1.]), Some(2.));
    }

    /// The curve is the by-part levels' whole songs, however many parts;
    /// a chart outside the domain has none.
    #[test]
    fn a_chart_s_curve_is_its_parts_summed() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let songs = ddi_library::bundled_charts::songs(&root).unwrap();
        let (_, song) = songs.iter().find(|(id, _)| id == "beatucada").unwrap();
        let bounds: Vec<i64> = (1..60).map(|i| i * 2_000_000).collect();
        let by_part = wholes(&expected_parts(song, 0, &bounds).unwrap().levels).unwrap();
        let at_once = curve(song, 0).unwrap();
        for (a, b) in by_part.iter().zip(at_once) {
            assert!((a - b).abs() < 1e-9, "{a} {b}");
        }
        assert!(at_once.windows(2).all(|w| w[0] < w[1]), "{at_once:?}");
        assert!(curve(song, 2).is_err(), "dance-double");
        let none: [Vec<PartPoints>; 10] = std::array::from_fn(|_| Vec::new());
        assert_eq!(wholes(&none), None);
    }
}
