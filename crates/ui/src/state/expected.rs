//! What the estimator expects of a chart part by part, for the
//! announcer's experimental remarks (round E5b; plan `ddi-estimator`, 3b
//! to 3e, plan `announcer-revamp`, section 2.6; every choice PROPOSED):
//! `ddi_rating::expected_parts` at the ten CPU levels over the trouble
//! spots' four-beat parts (the battle plan's checkpoints), made off the
//! main thread (the web's rating worker, a thread of desktop's own) when
//! a play's prompt opens on a chart with the choice on, and kept here in
//! memory for the session by the chart's digest (one readout,
//! [`ddi_rating::EXPECTED_PARTS`]). Nothing of it is stored: the ratings'
//! kept caches hold a few numbers a chart, and this is some kilobytes.
//!
//! A play reads it once, as it begins ([`known_of`]): pending, failed or
//! outside the estimator's domain, that play reads today's bands from its
//! start to its end. The shells ask ([`to_make`]), make it where they make the
//! ratings, and put the answer back ([`put`]).
//!
//! What the player is expected to play it at is their usual on the chart;
//! on a chart's first two plays, which have none, their level on other
//! charts ([`level`]).

pub mod level;

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex};

use ddi_chart::{ChartDigest, Song};
pub use ddi_rating::{EXPECTED_PARTS, PartPoints, parts_at_usual};

use crate::state::settings::{AnnouncerLines, Settings};

/// The ten levels' parts ([`ddi_rating::ExpectedParts::levels`]).
pub type Levels = [Vec<PartPoints>; 10];

/// The most charts kept (the oldest asked let go first).
pub const KEPT: usize = 32;

/// What is known of a chart's expectation.
#[derive(Clone, Debug, PartialEq)]
pub enum Known {
    /// Asked for, not answered yet.
    Pending,
    /// The ten levels by part.
    Ready(Arc<Levels>),
    /// None was made: why.
    Missing(Missing),
}

/// Why the estimator gave none ([`put`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// The estimator does not read the chart (outside its domain): its
    /// words, English, for the log.
    Outside(String),
    /// Making it failed (the worker or the thread): why, by its kind, for
    /// the log.
    Failed(String),
}

#[derive(Default)]
struct Kept {
    known: HashMap<ChartDigest, Known>,
    order: VecDeque<ChartDigest>,
    /// The charts whose making fails however often it is asked, and why
    /// ([`give_up`]): kept past [`KEPT`], for the session.
    given_up: HashMap<ChartDigest, String>,
}

impl Kept {
    /// `key` is `known` now, kept in its place among those asked (the
    /// last if new), the oldest let go past [`KEPT`].
    fn remember(&mut self, key: ChartDigest, known: Known) {
        if !self.known.contains_key(&key) {
            self.order.push_back(key);
        }
        self.known.insert(key, known);
        while self.order.len() > KEPT {
            if let Some(old) = self.order.pop_front() {
                self.known.remove(&old);
            }
        }
    }

    /// [`known`].
    fn known(&self, digest: ChartDigest) -> Option<Known> {
        match self.given_up.get(&digest) {
            Some(why) => Some(Known::Missing(Missing::Failed(why.clone()))),
            None => self.known.get(&digest).cloned(),
        }
    }

    /// [`ask`].
    fn ask(&mut self, digest: ChartDigest) -> bool {
        if self.given_up.contains_key(&digest)
            || matches!(
                self.known.get(&digest),
                Some(Known::Pending | Known::Ready(_) | Known::Missing(Missing::Outside(_)))
            )
        {
            return false;
        }
        self.remember(digest, Known::Pending);
        true
    }

    /// [`give_up`].
    fn give_up(&mut self, digest: ChartDigest, why: &str) {
        self.given_up.insert(digest, why.to_string());
    }
}

static KEPT_NOW: LazyLock<Mutex<Kept>> = LazyLock::new(Mutex::default);

fn with<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    let mut k = KEPT_NOW.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut k)
}

/// The choice asks for it: what the remarks are read against is not
/// today's, and the announcer says remarks at all (lines not None).
fn wanted(settings: &Settings) -> bool {
    !settings.announcer_remarks.is_fixed() && settings.lines() != AnnouncerLines::None
}

/// What is known of chart `digest`'s expectation (none: never asked).
pub fn known(digest: ChartDigest) -> Option<Known> {
    with(|k| k.known(digest))
}

/// What the estimator says of a chart it never reads ([`may_read`]): its
/// own refusal's words, English, for the log.
const NEVER_READ: &str = "estimate requires an original dance-single chart";

/// What is known of the expectation of `song`'s chart `chart`, as a play
/// reads it: outside the estimator's domain where it never reads the
/// chart ([`may_read`]: such a chart is never asked for, so nothing is
/// kept of its digest, and none is hashed), else what is kept
/// ([`known`]).
pub fn known_of(song: &Song, chart: usize) -> Option<Known> {
    if !may_read(song, chart) {
        return Some(Known::Missing(Missing::Outside(NEVER_READ.into())));
    }
    known(song.chart_digest(chart))
}

/// Whether a play about to start should have its chart's expectation
/// made now (both shells, as its chart is read behind the prompt): the
/// choice asks for it ([`wanted`]), the play has an outlook (its
/// purpose's `has_outlook`: a play that is kept, so never a playtest,
/// a replay, a calibration test, a scene, the solo CPU or a stage) and
/// is not autoplayed (an autoplay never reads it, review 8), the
/// estimator may read the chart ([`may_read`]), and it was not asked
/// for already this session ([`ask`], which marks it pending: the
/// caller makes it). The chart's digest where so, as it was asked with:
/// the caller's to make it under, hashed once.
pub fn to_make(
    settings: &Settings,
    has_outlook: bool,
    auto: bool,
    song: &Song,
    chart: usize,
) -> Option<ChartDigest> {
    // The player's level too, from now on, as these settings (a play's of
    // one's own, never a replay's) ask for it.
    if has_outlook {
        level::want(settings);
    }
    if !reads(settings, has_outlook, auto, song, chart) {
        return None;
    }
    let digest = song.chart_digest(chart);
    ask(digest).then_some(digest)
}

/// [`to_make`] but for [`ask`]: whether such a play would read it.
fn reads(settings: &Settings, has_outlook: bool, auto: bool, song: &Song, chart: usize) -> bool {
    !auto && wanted(settings) && has_outlook && may_read(song, chart)
}

/// Chart `digest`'s expectation is to be made: true where the caller
/// should make it now (never asked, or its last making failed for a
/// reason that may pass), marked pending; false where it is pending,
/// made, outside the domain or given up ([`give_up`]).
pub fn ask(digest: ChartDigest) -> bool {
    with(|k| k.ask(digest))
}

/// Chart `digest`'s expectation made (`Ok`), or why there is none.
pub fn put(digest: ChartDigest, made: Result<Levels, Missing>) {
    // A play of the chart is placed on the same levels (its first one
    // counts toward the player's level, [`level`]).
    match &made {
        Ok(levels) => level::learn(digest, ddi_rating::wholes(levels)),
        Err(Missing::Outside(_)) => level::learn(digest, None),
        Err(Missing::Failed(_)) => {}
    }
    let known = match made {
        Ok(levels) => Known::Ready(Arc::new(levels)),
        Err(why) => Known::Missing(why),
    };
    with(|k| k.remember(digest, known));
}

/// Making chart `digest`'s expectation failed (`why`: its kind, as
/// [`Missing::Failed`]'s) for a reason of the chart's own, which asking
/// again this session would only meet again (it did not read, the
/// estimator panicked on it): never asked again. A failure of the worker
/// or the thread, which may pass, is [`put`].
pub fn give_up(digest: ChartDigest, why: &str) {
    with(|k| k.give_up(digest, why));
}

/// Forgets everything (tests).
pub fn forget() {
    with(|k| *k = Kept::default());
}

/// The parts' bounds of `song`'s chart `chart` (its own seconds, µs): the
/// battle plan's checkpoints, every four beats, as the trouble spots cut
/// it, so that part i is the evaluation's bar i.
pub fn bounds(song: &Song, chart: usize) -> Vec<i64> {
    ddi_battle_plan::checkpoints(song, chart, &ddi_room::attacks::ATTACKS)
}

/// Chart `chart` of `song` read by part ([`ddi_rating::expected_parts`]
/// over [`bounds`]): what a thread (desktop's) or the worker (the web's,
/// with the bounds the page sends) runs. An error is the estimator's:
/// outside its domain.
pub fn make(song: &Song, chart: usize) -> Result<Levels, Missing> {
    ddi_rating::expected_parts(song, chart, &bounds(song, chart))
        .map(|e| e.levels)
        .map_err(Missing::Outside)
}

/// Whether a play of `song`'s chart `chart` could read it at all, before
/// anything is made: an original chart (no generated version) of four
/// panels, dance-single's layout. The estimator says the rest.
pub fn may_read(song: &Song, chart: usize) -> bool {
    song.charts
        .get(chart)
        .is_some_and(|c| c.derivation.is_none() && c.layout == "dance-single")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beatucada() -> Song {
        ddi_chart::formats::sm::parse_ssc(include_str!(
            "../../../../assets/songs/beatucada/Beatucada.ssc"
        ))
        .unwrap()
    }

    /// Asked once, pending until put; a failure asked again, a chart
    /// outside the domain never; the oldest let go past [`KEPT`].
    #[test]
    fn a_chart_is_asked_once_and_kept_by_its_digest() {
        forget();
        let song = beatucada();
        let d = song.chart_digest(1);
        assert_eq!(known(d), None);
        assert!(ask(d));
        assert!(!ask(d));
        assert_eq!(known(d), Some(Known::Pending));
        put(d, Err(Missing::Failed("the worker failed".into())));
        assert!(ask(d), "asked again after a failure");
        let levels = make(&song, 1).unwrap();
        assert_eq!(levels[0].len(), bounds(&song, 1).len());
        put(d, Ok(levels.clone()));
        assert_eq!(known(d), Some(Known::Ready(Arc::new(levels))));
        assert!(!ask(d));
        assert_eq!(known_of(&song, 1), known(d));
        let double = song.chart_digest(2);
        assert!(!may_read(&song, 2), "dance-double");
        // Never read, so outside the domain with nothing kept of it.
        assert_eq!(known(double), None);
        assert_eq!(
            known_of(&song, 2),
            Some(Known::Missing(Missing::Outside(NEVER_READ.into())))
        );
        assert!(ask(double));
        let outside = make(&song, 2);
        assert!(matches!(outside, Err(Missing::Outside(_))));
        put(double, outside);
        assert!(matches!(
            known(double),
            Some(Known::Missing(Missing::Outside(_)))
        ));
        assert!(!ask(double));
        for i in 0..KEPT as u8 {
            put(
                ChartDigest(u128::from(i) + 1),
                Err(Missing::Failed(String::new())),
            );
        }
        assert_eq!(known(d), None, "let go");
        forget();
    }

    /// A failure of the chart's own is not asked again, however many
    /// charts are asked after it, and a play is told of it as of any
    /// failure; another's (the worker lost) is.
    #[test]
    fn a_chart_given_up_is_not_asked_again() {
        let mut kept = Kept::default();
        let chart = |i: usize| ChartDigest(i as u128);
        let failed = |why: &str| Some(Known::Missing(Missing::Failed(why.into())));
        assert!(kept.ask(chart(0)) && kept.ask(chart(1)));
        // (Put as any failure, then given up, as the shells do.)
        let unread = Missing::Failed("the chart did not read".into());
        kept.remember(chart(0), Known::Missing(unread));
        kept.give_up(chart(0), "the chart did not read");
        let lost = Missing::Failed("the worker failed".into());
        kept.remember(chart(1), Known::Missing(lost));
        assert_eq!(kept.known(chart(0)), failed("the chart did not read"));
        assert_eq!(kept.known(chart(1)), failed("the worker failed"));
        assert!(!kept.ask(chart(0)), "given up");
        assert!(kept.ask(chart(1)), "asked again");
        for i in 2..KEPT + 3 {
            assert!(kept.ask(chart(i)));
        }
        assert_eq!(kept.known(chart(1)), None, "let go");
        assert!(!kept.ask(chart(0)), "given up for the session");
        assert_eq!(kept.known(chart(0)), failed("the chart did not read"));
    }

    /// A play of a person's own of a chart the estimator reads would read
    /// it under a choice other than today's; an autoplay (review 8),
    /// today's choice, a play with no outlook, or a dance-double chart
    /// would not.
    #[test]
    fn only_a_play_with_an_outlook_not_autoplayed_reads_it() {
        use crate::state::settings::AnnouncerRemarks;
        let song = beatucada();
        let hybrid = Settings {
            announcer_remarks: AnnouncerRemarks::Hybrid,
            ..Settings::default()
        };
        assert!(reads(&hybrid, true, false, &song, 0));
        assert!(!reads(&hybrid, true, true, &song, 0));
        assert!(!reads(&Settings::default(), true, false, &song, 0));
        assert!(!reads(&hybrid, false, false, &song, 0));
        assert!(!reads(&hybrid, true, false, &song, 2), "dance-double");
    }

    /// Only the choice away from today's, with remarks said, asks.
    #[test]
    fn only_the_choice_away_from_today_s_asks() {
        use crate::state::settings::AnnouncerRemarks;
        let mut s = Settings::default();
        assert!(!wanted(&s));
        s.announcer_remarks = AnnouncerRemarks::Hybrid;
        assert!(wanted(&s));
        s.set_lines(AnnouncerLines::None);
        assert!(!wanted(&s));
    }
}
