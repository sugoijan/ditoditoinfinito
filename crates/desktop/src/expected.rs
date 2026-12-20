//! A chart's expectation by part made off the main thread, for the
//! announcer's experimental remarks (round E5b, `ddi_ui::state::expected`;
//! every choice PROPOSED): asked as a play's chart is read behind the start
//! prompt where the choice is not today's, made on a thread of its own
//! and put back by the chart's digest. A play reads what is there as it
//! begins; a panic in the making is a failure, said in the log by the
//! play that finds it.

use ddi_chart::Song;
use ddi_ui::state::expected::{self, Missing};

/// Chart `chart` of `song` is to be read by part (`expected::ask` said
/// so): made on a thread.
pub fn make(song: &Song, chart: usize) {
    let digest = song.chart_digest(chart);
    let song = song.clone();
    let spawned = std::thread::Builder::new()
        .name("ddi-expected".into())
        .spawn(move || {
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                expected::make(&song, chart)
            }))
            .unwrap_or_else(|_| Err(Missing::Failed("the estimator panicked".into())));
            expected::put(digest, made);
        });
    if let Err(e) = spawned {
        expected::put(digest, Err(Missing::Failed(format!("no thread: {e}"))));
    }
}
