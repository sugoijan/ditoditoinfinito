//! A chart's expectation by part made off the main thread, for the
//! announcer's experimental remarks (round E5b, `ddi_ui::state::expected`;
//! every choice PROPOSED): asked as a play's chart is read behind the start
//! prompt where the choice is not today's, made on a thread of its own
//! and put back by the chart's digest. A play reads what is there as it
//! begins; a panic in the making, or no thread, is a failure, logged by
//! its kind as it fails ([`failed`]) and named again by the play that
//! falls back on it. A chart the estimator panicked on is not asked again
//! this session (it would panic again); one no thread was had for is.
//!
//! And the player's level, which a chart's first two plays read in the
//! usual's place (round MC, `ddi_ui::state::expected::level`): the curves
//! of the charts first played, made a song at a time on one thread of
//! their own ([`LevelCurves::poll`], from the event loop beside the
//! ratings), apart from the ratings' and from the thread a prompt's own
//! expectation is made on, so that neither waits for the other.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use ddi_chart::{ChartDigest, Song};
use ddi_ui::state::expected::level::{self, Curve, Job};
use ddi_ui::state::expected::{self, Levels, Missing};
use ddi_ui::state::history::Plays;

/// Chart `chart` of `song` is to be read by part (`expected::to_make`
/// said so, with its `digest`): made on a thread.
pub fn make(song: &Song, chart: usize, digest: ChartDigest) {
    let song = song.clone();
    let spawned = std::thread::Builder::new()
        .name("ddi-expected".into())
        .spawn(move || {
            let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                expected::make(&song, chart)
            }));
            put(digest, made);
        });
    if let Err(e) = spawned {
        failed(digest, "no thread", Some(&e));
    }
}

/// What the thread made of chart `digest`: its expectation, why the
/// estimator gives none, or a panic (`Err`), which the same chart would
/// only meet again.
fn put(digest: ChartDigest, made: std::thread::Result<Result<Levels, Missing>>) {
    match made {
        Ok(made) => expected::put(digest, made),
        Err(_) => {
            let why = "the estimator panicked";
            failed(digest, why, None);
            expected::give_up(digest, why);
        }
    }
}

/// Chart `digest`'s expectation failed (`why`: its kind, fixed English
/// words): one warning (the system's error by its words alone, no path),
/// and the failure put back.
fn failed(digest: ChartDigest, why: &'static str, error: Option<&std::io::Error>) {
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

/// The level's thread: the songs it is handed, and what it made of each.
type LevelThread = (Sender<Job>, Receiver<(Job, Vec<Curve>)>);

/// The curves the player's level is made of, made on a thread started with
/// the first song it wants.
#[derive(Default)]
pub struct LevelCurves {
    worker: Option<LevelThread>,
}

impl LevelCurves {
    /// Takes the thread's answers, and hands it the next song the level
    /// wants (none while `playing`, before `plays` are read, or before the
    /// library is `ready`: a song is not looked for while it is scanned).
    /// Nothing at all where no level is asked for (the choice at its
    /// default). `wake` wakes the loop when the thread answers.
    pub fn poll(
        &mut self,
        plays: Option<&Plays>,
        playing: bool,
        ready: bool,
        wake: Option<&Arc<dyn Fn() + Send + Sync>>,
    ) {
        if !level::wanted() && self.worker.is_none() {
            return;
        }
        if let Some((_, answers)) = &self.worker {
            while let Ok((job, made)) = answers.try_recv() {
                level::done(&job, &made);
            }
        }
        let Some(plays) = plays.filter(|_| ready) else {
            return;
        };
        let Some(job) = level::next(&plays.history(), plays.loaded(), playing) else {
            return;
        };
        if self.worker.is_none() {
            self.worker = level_thread(wake.cloned());
        }
        let gone = match &self.worker {
            Some((jobs, _)) => jobs.send(job).err().map(|e| e.0),
            None => Some(job),
        };
        if let Some(job) = gone {
            level::stop(&job);
            self.worker = None;
        }
    }
}

/// The thread the level's curves are made on, and its answers; none (said
/// in the log) where there is no thread to be had.
fn level_thread(wake: Option<Arc<dyn Fn() + Send + Sync>>) -> Option<LevelThread> {
    let (jobs, take) = channel::<Job>();
    let (give, answers) = channel();
    let spawned = std::thread::Builder::new()
        .name("ddi-level".into())
        .spawn(move || {
            for job in take {
                // A song that does not read, or panics: its charts left out.
                let made = std::panic::catch_unwind(|| {
                    crate::history::read_chart(&job.song, &job.digests)
                        .map(|song| level::make(&song, &job.digests))
                        .unwrap_or_default()
                })
                .unwrap_or_default();
                if give.send((job, made)).is_err() {
                    return;
                }
                if let Some(w) = &wake {
                    w();
                }
            }
        });
    if let Err(e) = spawned {
        ddi_log::warn!(
            target: "ddi::announcer",
            error = %ddi_session::said::io(&e),
            "no thread: no level of the player's for the remarks"
        );
        return None;
    }
    Some((jobs, answers))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::Request;

    /// A chart the estimator panicked on fails at its first prompt and is
    /// not asked for at the next; one no thread was had for is.
    #[test]
    fn a_chart_the_estimator_panicked_on_is_not_asked_again() {
        use expected::Known;
        // (Digests of this test's own: what is kept is the process's.)
        let [panicked, no_thread] = [0x1b_0001, 0x1b_0002].map(ChartDigest);
        assert!(expected::ask(panicked) && expected::ask(no_thread));
        put(panicked, Err(Box::new("a panic")));
        failed(no_thread, "no thread", None);
        for (digest, why) in [
            (panicked, "the estimator panicked"),
            (no_thread, "no thread"),
        ] {
            let failed = Missing::Failed(why.into());
            assert_eq!(expected::known(digest), Some(Known::Missing(failed)));
        }
        assert!(!expected::ask(panicked), "given up");
        assert!(expected::ask(no_thread), "asked again");
    }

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
