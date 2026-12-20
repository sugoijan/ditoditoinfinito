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
use ddi_ui::state::settings::Settings;

/// Whether a play of `request`, its chart read as `song`, wants its
/// chart's expectation made behind the prompt under `settings`: the
/// experimental remarks ask for it, the play has an outlook and is not
/// autoplayed (an autoplay never reads it, review 8), it is no song the
/// chart editor holds, and the estimator may read the chart. (Asked
/// once a session: the caller's `expected::ask`.)
pub fn wanted(request: &crate::play::Request, settings: &Settings, song: &Song) -> bool {
    request.edited.is_none()
        && !request.auto
        && expected::wanted(settings)
        && request.purpose().has_outlook()
        && expected::may_read(song, request.chart)
}

/// Chart `chart` of `song` is to be read by part (`expected::ask` said
/// so): made on a thread.
pub fn make(song: &Song, chart: usize) {
    let digest = song.chart_digest(chart);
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
    use super::*;
    use crate::play::Request;
    use ddi_ui::state::settings::AnnouncerRemarks;

    /// A play of a person's own asks under a choice other than today's;
    /// an autoplay (review 8), today's choice, a replay's or the
    /// editor's song, or a chart the estimator never reads does not.
    #[test]
    fn an_autoplay_asks_for_no_expectation() {
        let song = ddi_chart::formats::sm::parse_ssc(include_str!(
            "../../../assets/songs/beatucada/Beatucada.ssc"
        ))
        .unwrap();
        let hybrid = Settings {
            announcer_remarks: AnnouncerRemarks::Hybrid,
            ..Settings::default()
        };
        let asks =
            |chart, auto, s: &Settings| wanted(&Request::song("beatucada", chart, auto), s, &song);
        assert!(asks(0, false, &hybrid));
        assert!(!asks(0, true, &hybrid));
        assert!(!asks(0, false, &Settings::default()));
        // Dance-double.
        assert!(!asks(2, false, &hybrid));
        let edited = Request {
            edited: Some(std::sync::Arc::new(song.clone())),
            ..Request::song("beatucada", 0, false)
        };
        assert!(!wanted(&edited, &hybrid, &song));
    }
}
