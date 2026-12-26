//! [`curves`] over every bundled song: each of its charts' own [`curve`],
//! in the song's order, none (and still answered) where the estimator
//! reads none.

use ddi_chart::ChartDigest;
use ddi_rating::{curve, curves};
use std::path::Path;

#[test]
fn a_song_s_curves_are_its_charts_own() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let (mut read, mut refused) = (0, 0);
    for (id, mut song) in ddi_library::bundled_charts::songs(&root).unwrap() {
        // Generated versions among them, which the estimator refuses.
        song.add_chart_versions();
        let all: Vec<ChartDigest> = (0..song.charts.len())
            .map(|i| song.chart_digest(i))
            .collect();
        let each: Vec<_> = (0..song.charts.len())
            .map(|i| (all[i], curve(&song, i).ok()))
            .collect();
        read += each.iter().filter(|c| c.1.is_some()).count();
        refused += each.iter().filter(|c| c.1.is_none()).count();
        assert_eq!(curves(&song, &all), each, "{id}");
        // Those wanted alone; one the song has not is not answered.
        let last = *all.last().unwrap();
        let one: Vec<_> = each.iter().copied().filter(|c| c.0 == last).collect();
        assert_eq!(curves(&song, &[ChartDigest(1), last]), one, "{id}");
        assert_eq!(curves(&song, &[]), [], "{id}");
    }
    assert!(read > 0 && refused > 0, "{read} read, {refused} refused");
}
