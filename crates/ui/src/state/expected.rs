//! What the estimator expects of a chart part by part, for the
//! announcer's experimental remarks (round E5b; plan `ddi-estimator`, 3b
//! to 3e, plan `announcer-revamp`, section 2.6; every choice PROPOSED):
//! `ddi_rating::expected_parts` at the ten CPU levels over the trouble
//! spots' four-beat parts (the battle plan's checkpoints), made off the
//! main thread (the web's rating worker, a thread of desktop's own) when
//! a play's prompt opens on a chart with the choice on, and kept here in
//! memory for the session by the chart's digest and the readout's name
//! ([`ddi_rating::EXPECTED_PARTS`]). Nothing of it is stored: the ratings'
//! kept caches hold a few numbers a chart, and this is some kilobytes.
//!
//! A play reads it once, as it begins ([`known`]): pending, failed or
//! outside the estimator's domain, that play reads today's bands from its
//! start to its end. The shells ask ([`ask`]), make it where they make the
//! ratings, and put the answer back ([`put`]).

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
    /// The estimator does not read the chart (outside its domain): its
    /// words, English, for the log.
    Outside(String),
    /// Making it failed (the worker or the thread): why, for the log.
    Failed(String),
}

/// Why the estimator gave none ([`put`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// Outside its domain: its own words.
    Outside(String),
    /// The worker or the thread failed.
    Failed(String),
}

type Key = (ChartDigest, &'static str);

#[derive(Default)]
struct Kept {
    known: HashMap<Key, Known>,
    order: VecDeque<Key>,
}

static KEPT_NOW: LazyLock<Mutex<Kept>> = LazyLock::new(Mutex::default);

fn with<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    let mut k = KEPT_NOW.lock().unwrap_or_else(|e| e.into_inner());
    f(&mut k)
}

/// The choice asks for it: what the remarks are read against is not
/// today's, and the announcer says remarks at all (lines not None).
pub fn wanted(settings: &Settings) -> bool {
    !settings.announcer_remarks.is_fixed() && settings.lines() != AnnouncerLines::None
}

/// What is known of chart `digest`'s expectation (none: never asked).
pub fn known(digest: ChartDigest) -> Option<Known> {
    with(|k| k.known.get(&(digest, EXPECTED_PARTS)).cloned())
}

/// Chart `digest`'s expectation is to be made: true where the caller
/// should make it now (never asked, or its last making failed), marked
/// pending; false where it is pending, made or outside the domain.
pub fn ask(digest: ChartDigest) -> bool {
    let key = (digest, EXPECTED_PARTS);
    with(|k| {
        if matches!(
            k.known.get(&key),
            Some(Known::Pending | Known::Ready(_) | Known::Outside(_))
        ) {
            return false;
        }
        if !k.known.contains_key(&key) {
            k.order.push_back(key);
        }
        k.known.insert(key, Known::Pending);
        while k.order.len() > KEPT {
            if let Some(old) = k.order.pop_front() {
                k.known.remove(&old);
            }
        }
        true
    })
}

/// Chart `digest`'s expectation made (`Ok`), or why there is none.
pub fn put(digest: ChartDigest, made: Result<Levels, Missing>) {
    let key = (digest, EXPECTED_PARTS);
    with(|k| {
        if !k.known.contains_key(&key) {
            k.order.push_back(key);
        }
        k.known.insert(
            key,
            match made {
                Ok(levels) => Known::Ready(Arc::new(levels)),
                Err(Missing::Outside(why)) => Known::Outside(why),
                Err(Missing::Failed(why)) => Known::Failed(why),
            },
        );
        while k.order.len() > KEPT {
            if let Some(old) = k.order.pop_front() {
                k.known.remove(&old);
            }
        }
    })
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
        let double = song.chart_digest(2);
        assert!(!may_read(&song, 2), "dance-double");
        assert!(ask(double));
        let outside = make(&song, 2);
        assert!(matches!(outside, Err(Missing::Outside(_))));
        put(double, outside);
        assert!(matches!(known(double), Some(Known::Outside(_))));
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
