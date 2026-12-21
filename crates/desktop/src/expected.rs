//! A chart's expectation by part made off the main thread, for the
//! announcer's experimental remarks (round E5b, `ddi_ui::state::expected`;
//! every choice PROPOSED): asked as a play's chart is read behind the start
//! prompt where the choice is not today's, made on a thread of its own
//! and put back by the chart's digest. A play reads what is there as it
//! begins; a panic in the making, or no thread, is a failure, logged by
//! its kind as it fails ([`failed`]) and named again by the play that
//! falls back on it.

use ddi_chart::Song;
use ddi_ui::state::expected::{self, Missing};

/// Chart `chart` of `song` is to be read by part (`expected::to_make`
/// said so, with its `digest`): made on a thread.
pub fn make(song: &Song, chart: usize, digest: ddi_chart::ChartDigest) {
    let song = song.clone();
    let spawned = std::thread::Builder::new()
        .name("ddi-expected".into())
        .spawn(move || {
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                expected::make(&song, chart)
            })) {
                Ok(made) => expected::put(digest, made),
                Err(_) => failed(digest, "the estimator panicked", None),
            }
        });
    if let Err(e) = spawned {
        failed(digest, "no thread", Some(&e));
    }
}

/// Chart `digest`'s expectation failed (`why`: its kind, fixed English
/// words): one warning (the system's error by its words alone, no path),
/// and the failure put back.
fn failed(digest: ddi_chart::ChartDigest, why: &'static str, error: Option<&std::io::Error>) {
    let error = error.map_or_else(
        || "none".to_string(),
        |e| ddi_session::said::io(e).to_string(),
    );
    ddi_log::warn!(
        target: "ddi::announcer",
        reason = why,
        error = %error,
        "the remarks' expectation failed"
    );
    expected::put(digest, Err(Missing::Failed(why.into())));
}

#[cfg(test)]
mod tests {
    use crate::play::Request;

    /// The chart editor's playtest has no outlook (`Request::purpose`
    /// sets `playtest` from `edited`), so `expected::to_make` never asks
    /// for its song's chart, the play of a person's own does.
    #[test]
    fn a_playtest_has_no_outlook_so_asks_for_no_expectation() {
        let song = ddi_chart::formats::sm::parse_ssc(include_str!(
            "../../../assets/songs/beatucada/Beatucada.ssc"
        ))
        .unwrap();
        assert!(Request::song("beatucada", 0, false).purpose().has_outlook());
        let edited = Request {
            edited: Some(std::sync::Arc::new(song)),
            ..Request::song("beatucada", 0, false)
        };
        assert!(!edited.purpose().has_outlook());
    }
}
