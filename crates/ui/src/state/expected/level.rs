//! The player's level on the estimator's ten CPU levels, for the
//! experimental remarks on a chart's first two plays, where there is no
//! usual yet (round MC, after round C2's study; plan `ddi-estimator`, 3h;
//! every number and name PROPOSED).
//!
//! - **The placements** are of first plays alone: a chart's first finished
//!   play ([`firsts`]) placed at the level that chart's curve expects its
//!   accuracy at ([`ddi_rating::placement`]). Later plays would lift it (a
//!   chart is learned: in one history a chart's second play placed 0.42
//!   higher than its first, its eleventh and later 1.2), and the level is
//!   read on charts the player does not know.
//! - **The level** is their median over the newest [`LAST`] charts first
//!   played ([`ddi_rating::level_of_last`]), from [`FROM`] of them.
//! - **The curve** is the by-part expectation's whole songs
//!   ([`ddi_rating::curve`]): what the expectation at the level is then
//!   read from, so that a curve that sits high or low on every chart does
//!   so on both sides.
//!
//! The curves are made off the main thread, a song at a time, only while
//! the choice asks for them ([`want`]) and never during a play
//! ([`next`], [`done`]; the shells' `expected.rs` run them), and kept in
//! memory by the chart's digest: nothing of the level is stored, and it is
//! worked out again each session. A curve made for a play's own
//! expectation is kept here too ([`super::put`]), so that a play counts
//! as soon as it is kept, with nothing made again. A play reads what is
//! there as it begins ([`read`]) and waits for nothing.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

use ddi_chart::{ChartDigest, Song};
use ddi_engine::player::PlayOptions;
use ddi_engine::rules::RulesetKey;
use ddi_engine::rules::ddi::{self, Difficulty};
use ddi_engine::transform::Turn;

use crate::state::history::{Ending, History, PlaySummary};
use crate::state::ratings::READ_TRIES;
use crate::state::settings::Settings;

/// The charts first played whose placements the level is the median of,
/// the newest (PROPOSED). Of the lengths round C2 compared over first
/// plays alone, the longest: the least error on a chart's first play (4.7
/// points on average, against 4.9 over 20 and 5.2 over 10) and no lean.
pub const LAST: usize = 50;

/// The fewest it is made from (PROPOSED). A median of ten first plays
/// predicted a first play in round C2's history to 5.2 points, a tenth
/// worse than fifty's; fewer were not measured there, and with first plays
/// placing 0.86 of a level apart (that history's quartiles, as a standard
/// deviation) a median of five would stray by half a level, of ten by a
/// third.
pub const FROM: usize = 10;

/// The level as a play reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// The CPU level, 1 to 10.
    pub at: f64,
    /// The charts first played it is the median of.
    pub charts: usize,
}

/// Why a play has no level to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoLevel {
    /// The play is not under DDI Normal with no Boos, which the
    /// estimator's accuracies are of ([`reads`]).
    Rules,
    /// The history is not read yet, or its charts' curves are still being
    /// made.
    NotReady,
    /// Fewer than [`FROM`] first plays that can be placed.
    Few { charts: usize },
}

impl NoLevel {
    /// Its name in the log.
    pub fn name(self) -> &'static str {
        match self {
            NoLevel::Rules => "other rules",
            NoLevel::NotReady => "not ready",
            NoLevel::Few { .. } => "too few first plays",
        }
    }
}

/// Whether `key` judges as the estimator's accuracies are judged: DDI
/// Normal with no Boos (Practice either way: it changes only what zero
/// life does).
pub fn reads(key: &RulesetKey) -> bool {
    key.id == ddi::ID
        && key
            .ddi
            .is_some_and(|o| o.difficulty == Difficulty::Normal && !o.boos)
}

/// Whether the estimator's curve is of a chart played so: at 1x with no
/// notes changed, as written or mirrored.
fn as_written(o: &PlayOptions) -> bool {
    o.clock.rate == 1.0
        && !o.transform.is_assist()
        && matches!(o.transform.turn, Turn::Off | Turn::Mirror)
}

/// A chart's first finished play of a person's own, as the level reads it.
#[derive(Clone, Debug, PartialEq)]
pub struct First {
    pub song: String,
    pub digest: ChartDigest,
    /// When (milliseconds since the Unix epoch).
    pub time: f64,
    /// Its accuracy under DDI Normal (a share); none where it was judged
    /// under other rules alone, or it is not known how it was played (a
    /// summary kept before its options were): the chart is left out, since
    /// a later play of it is no first play.
    pub accuracy: Option<f64>,
}

/// Each chart's first play in `history`, the newest first: of the plays to
/// the end, not autoplayed, at 1x, unassisted, as written or mirrored (as
/// round C2's study takes them; a play that is none of these does not make
/// the next one a second play).
pub fn firsts(history: &History) -> Vec<First> {
    let mut of: HashMap<ChartDigest, (f64, &PlaySummary)> = HashMap::new();
    for (_, s) in history.iter() {
        let taken =
            s.counts() && s.ended == Ending::Finished && s.options.as_ref().is_none_or(as_written);
        if !taken {
            continue;
        }
        let first = of.entry(s.chart.digest).or_insert((s.time, s));
        if s.time < first.0 {
            *first = (s.time, s);
        }
    }
    let mut out: Vec<First> = of
        .into_values()
        .map(|(time, s)| First {
            song: s.chart.song.clone(),
            digest: s.chart.digest,
            time,
            accuracy: s.options.as_ref().and_then(|_| {
                s.views()
                    .filter(|(rules, _)| reads(rules))
                    .find_map(|(_, w)| w?.score.ddi.as_ref())
                    .map(|d| d.accuracy as f64 / 10_000.0)
            }),
        })
        .collect();
    // (By the digest where two were of one time: the order never by the
    // map's.)
    out.sort_by(|a, b| b.time.total_cmp(&a.time).then(a.digest.0.cmp(&b.digest.0)));
    out
}

/// A song whose charts' curves are to be made ([`next`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// The song's id, as its plays kept it.
    pub song: String,
    /// Its charts wanted, by content (looked for by content where the song
    /// is gone).
    pub digests: Vec<ChartDigest>,
}

/// What a shell found of a chart asked for ([`done`]): its curve, or none
/// where the estimator reads none.
pub type Curve = (ChartDigest, Option<[f64; 10]>);

/// The curves known, and what is being made.
#[derive(Default)]
struct Curves {
    /// By chart: its curve, or none (left out: outside the estimator's
    /// domain, or its song did not read this session).
    of: HashMap<ChartDigest, Option<[f64; 10]>>,
    /// The first plays of the history of a stamp ([`History::stamp`]).
    firsts: Option<(u64, Arc<Vec<First>>)>,
    /// The charts being made.
    busy: HashSet<ChartDigest>,
    /// How often a song's read did not end in time ([`put_off`]), until
    /// one does.
    unread: HashMap<String, u32>,
    /// Nothing is left to make for the history of this stamp.
    over: Option<u64>,
    /// None can be made this session ([`stop`]).
    stopped: bool,
}

impl Curves {
    fn firsts(&mut self, history: &History) -> Arc<Vec<First>> {
        let stamp = history.stamp();
        match &self.firsts {
            Some((s, f)) if *s == stamp => f.clone(),
            _ => {
                let f = Arc::new(firsts(history));
                self.firsts = Some((stamp, f.clone()));
                f
            }
        }
    }

    /// The newest first plays that can be placed, at most [`LAST`], as
    /// placed (the newest first), and those among them whose curves are
    /// not known yet.
    fn placed(&mut self, history: &History) -> (Vec<f64>, Vec<First>) {
        let (mut placed, mut unknown) = (Vec::new(), Vec::new());
        for f in self.firsts(history).iter() {
            if placed.len() + unknown.len() >= LAST {
                break;
            }
            let Some(accuracy) = f.accuracy else { continue };
            match self.of.get(&f.digest) {
                Some(Some(curve)) => placed.push(ddi_rating::placement(curve, accuracy).0),
                Some(None) => {}
                None => unknown.push(f.clone()),
            }
        }
        (placed, unknown)
    }

    /// [`read`].
    fn read(&mut self, history: &History) -> Result<Level, NoLevel> {
        let (mut placed, unknown) = self.placed(history);
        if !unknown.is_empty() {
            return Err(NoLevel::NotReady);
        }
        placed.reverse();
        let charts = placed.len();
        ddi_rating::level_of_last(&placed, LAST, FROM)
            .map(|at| Level { at, charts })
            .ok_or(NoLevel::Few { charts })
    }

    /// [`next`], once it is asked for.
    fn next(&mut self, history: &History) -> Option<Job> {
        if self.stopped || !self.busy.is_empty() || self.over == Some(history.stamp()) {
            return None;
        }
        let (_, unknown) = self.placed(history);
        // (The first of those put off the least.)
        let put_off = |f: &&First| self.unread.get(&f.song).copied().unwrap_or(0);
        let Some(song) = unknown.iter().min_by_key(put_off).map(|f| f.song.clone()) else {
            self.over = Some(history.stamp());
            return None;
        };
        let digests: Vec<ChartDigest> = unknown
            .iter()
            .filter(|f| f.song == song)
            .map(|f| f.digest)
            .collect();
        self.busy = digests.iter().copied().collect();
        Some(Job { song, digests })
    }

    /// [`put_off`].
    fn put_off(&mut self, job: &Job) -> bool {
        let times = self.unread.entry(job.song.clone()).or_default();
        *times += 1;
        let again = *times < READ_TRIES;
        if again {
            self.give_back(job);
        } else {
            self.done(job, &[]);
        }
        again
    }

    /// [`give_back`].
    fn give_back(&mut self, job: &Job) {
        for d in &job.digests {
            self.busy.remove(d);
        }
    }

    /// [`done`].
    fn done(&mut self, job: &Job, made: &[Curve]) {
        if !made.is_empty() {
            // Its song was read.
            self.unread.remove(&job.song);
        }
        for d in &job.digests {
            self.busy.remove(d);
            let curve = made.iter().find(|m| m.0 == *d).and_then(|m| m.1);
            self.learn(*d, curve);
        }
    }

    /// [`learn`].
    fn learn(&mut self, digest: ChartDigest, curve: Option<[f64; 10]>) {
        let known = self.of.entry(digest).or_default();
        if curve.is_some() {
            *known = curve;
        }
    }
}

static CURVES: LazyLock<Mutex<Curves>> = LazyLock::new(Mutex::default);

fn with<R>(f: impl FnOnce(&mut Curves) -> R) -> R {
    f(&mut CURVES.lock().unwrap_or_else(|e| e.into_inner()))
}

thread_local! {
    /// Whether the choice asks for a level ([`want`]; the shells' own
    /// thread, which reads the settings and asks for the curves).
    static WANTED: Cell<bool> = const { Cell::new(false) };
}

/// `settings` are those in effect: a level is worked out from now on where
/// they choose the experimental remarks and the announcer says any (at the
/// start, as they are chosen, and as a play's chart is read), and nothing
/// where they do not.
pub fn want(settings: &Settings) {
    WANTED.set(super::wanted(settings));
}

/// Whether a level is asked for: false costs a shell nothing more.
pub fn wanted() -> bool {
    WANTED.get()
}

/// The next song whose charts' curves the level of `history` (`loaded` or
/// not) wants, the newest first plays' first, marked as being made: one at
/// a time, none while `playing`, none where no level is asked for. The
/// caller answers with [`done`].
pub fn next(history: &History, loaded: bool, playing: bool) -> Option<Job> {
    (wanted() && loaded && !playing)
        .then(|| with(|c| c.next(history)))
        .flatten()
}

/// `job`'s charts made: their curves, a chart of it missing from `made`
/// left out for the session (its song did not read, or has no such chart).
pub fn done(job: &Job, made: &[Curve]) {
    with(|c| c.done(job, made));
}

/// `job` was not made (a play began before its song was read): its charts
/// are asked for again with the next [`next`].
pub fn give_back(job: &Job) {
    with(|c| c.give_back(job));
}

/// `job`'s song was not read in time: read again once every other song has
/// had its turn, or left out for the session ([`done`]) where that was its
/// last of [`READ_TRIES`]. Whether it is read again.
pub fn put_off(job: &Job) -> bool {
    with(|c| c.put_off(job))
}

/// No curve can be made this session (no thread, or a worker that never
/// started): `job`, being made, is given back, and no other is asked for.
pub fn stop(job: &Job) {
    give_back(job);
    with(|c| c.stopped = true);
}

/// Chart `digest`'s curve as its own expectation gave it, or none where
/// the estimator reads none (a curve known stays).
pub(super) fn learn(digest: ChartDigest, curve: Option<[f64; 10]>) {
    with(|c| c.learn(digest, curve));
}

/// The curves of `song`'s charts whose contents are `digests`: what a
/// shell's thread makes of a [`Job`] whose song it read
/// ([`ddi_rating::curves`], as the web's worker).
pub fn make(song: &Song, digests: &[ChartDigest]) -> Vec<Curve> {
    ddi_rating::curves(song, digests)
}

/// The player's level before a play under `rules`, from the plays of
/// `history` (`loaded` or not) and the curves made by now; else why there
/// is none. Never makes anything.
pub fn read(history: &History, loaded: bool, rules: &RulesetKey) -> Result<Level, NoLevel> {
    if !reads(rules) {
        return Err(NoLevel::Rules);
    }
    if !loaded {
        return Err(NoLevel::NotReady);
    }
    with(|c| c.read(history))
}

/// What a player of `level` is expected to play a chart of these ten
/// `levels` at (a share of the most points): the chart's own curve read at
/// it ([`ddi_rating::at_level`]), the height
/// [`ddi_rating::parts_at_usual`] is then read at as at a usual. None
/// where a level has no most.
pub fn expected(levels: &super::Levels, level: Level) -> Option<f64> {
    Some(ddi_rating::at_level(&ddi_rating::wholes(levels)?, level.at))
}

/// For the debug state and the tests: the curves known, the charts left
/// out among them, those being made, and whether nothing is left to make.
pub fn status() -> (usize, usize, usize, bool) {
    with(|c| {
        (
            c.of.len(),
            c.of.values().filter(|v| v.is_none()).count(),
            c.busy.len(),
            c.over.is_some(),
        )
    })
}

/// Forgets every curve (tests).
pub fn forget() {
    with(|c| *c = Curves::default());
}

#[cfg(test)]
#[path = "level_tests.rs"]
mod tests;
