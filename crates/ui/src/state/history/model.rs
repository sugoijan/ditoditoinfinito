//! The player model (plan `announcer-revamp`, section 2.5, C2 and C4;
//! [`MODEL`]): what the kept plays say of the player, worked out from the
//! history's summaries and the charts' ratings at hand, never stored,
//! always made again from what is kept. Nothing in it reads a clock: a
//! time is always an argument.
//!
//! It holds, for each comparable key (the history's own: a chart's
//! content, [`RulesetKey::best_key`], the assist; counting plays alone, not
//! autoplayed, not quit), the plays, the last played, the plays since the
//! best last improved, the last five plays' percents (a failed play is a
//! fail, never averaged in), the best and its plain gap to the next
//! letter (O10's A); and the player's level on each scale a chart has
//! under DDI ([`Scale`]: the song's meter, MSD's overall, the estimate's
//! level), from which a chart's [`Stretch`] is read. Song select reads it
//! through [`ChartFacts`], made with its data (`crate::state::select_view`).
//!
//! Before a play (round S5c), what it says of the one chart to be played
//! ([`PlayerModel::before`], [`Before`]): its plays, the accuracy expected
//! of it ([`KeyStats::expected`]) and its stretch, for the play's outlook
//! (`ddi_session::announcer::Outlook`).
//!
//! Every number is a named value below, each proposed (rounds S5a and
//! S5c), none decided by the maintainer: [`CLOSE_GAP`],
//! [`COMFORTABLE_LINE`], [`HARD_LINE`], [`RECENT_CHARTS`], [`MIN_CHARTS`],
//! [`OUT_OF_REACH`], [`RECENT_PLAYS`], [`CHASE_PLAYS`], [`CHASE_DAYS`],
//! [`CHASE_STALE`], [`EXPECTED_PLAYS`].

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use ddi_engine::rules::{GradeBasis, GradeTable, RulesetKey, ScoreView, ddi, presets};

use super::{BestKey, ChartDigest, History, Worked, better_score};

/// The model's name, raised whenever how it is made changes.
pub const MODEL: &str = "player-model-v0";

/// Proposed: a best this many points of percent or fewer below the next
/// letter's floor is close to it (plan section 2.5, O10's A: "within 3
/// points").
pub const CLOSE_GAP: f64 = 3.0;
/// Proposed: the comfortable line, DDI's percent (about an S, 89%).
pub const COMFORTABLE_LINE: f64 = 90.0;
/// Proposed: the hard line, DDI's percent (an A's floor).
pub const HARD_LINE: f64 = 75.0;
/// Proposed: the charts a scale's level is fitted over, the most
/// recently played.
pub const RECENT_CHARTS: usize = 50;
/// Proposed: fewer charts than this on a scale leave the player's level
/// on it unknown.
pub const MIN_CHARTS: usize = 5;
/// Proposed: a chart more levels than this past the hard line is out of
/// reach.
pub const OUT_OF_REACH: f64 = 2.0;
/// Proposed: the plays of a chart its own percents are read from.
pub const RECENT_PLAYS: usize = 5;
/// Proposed: a chase needs this many plays of the chart ...
pub const CHASE_PLAYS: usize = 3;
/// ... within so many days ...
pub const CHASE_DAYS: f64 = 30.0;
/// ... and the best not improved in the last so many.
pub const CHASE_STALE: u32 = 3;
/// Proposed (round S5c): a chart's expected accuracy needs at least this
/// many finished plays of its kind among its last [`RECENT_PLAYS`].
pub const EXPECTED_PLAYS: usize = 2;

const DAY_MS: f64 = 86_400_000.0;

/// A scale a chart's difficulty is read on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Scale {
    /// The song's own meter.
    Meter,
    /// MSD's overall rating, as a level number like the meter.
    Msd,
    /// The DDI estimate's level (its decimal, 1 to 19).
    Estimate,
}

impl Scale {
    /// Best first: the order a chart's stretch is read in, the first
    /// scale it is rated on where the player's level is known.
    pub const ALL: [Scale; 3] = [Scale::Estimate, Scale::Msd, Scale::Meter];

    pub fn name(self) -> &'static str {
        match self {
            Scale::Meter => "the meter",
            Scale::Msd => "MSD",
            Scale::Estimate => "the estimate",
        }
    }
}

/// A chart's levels on the scales at hand (none where not rated).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Scales {
    pub meter: Option<f64>,
    pub msd: Option<f64>,
    pub estimate: Option<f64>,
}

impl Scales {
    pub fn on(&self, scale: Scale) -> Option<f64> {
        match scale {
            Scale::Meter => self.meter,
            Scale::Msd => self.msd,
            Scale::Estimate => self.estimate,
        }
        .filter(|v| v.is_finite())
    }
}

/// How much of a stretch a chart is for the player (section 2.5, C2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stretch {
    /// Too little is known: says nothing.
    #[default]
    Unknown,
    Comfortable,
    Fair,
    AStretch,
    /// Failed more often than finished, or past the hard line by more than
    /// [`OUT_OF_REACH`] levels.
    OutOfReach,
}

impl Stretch {
    pub fn name(self) -> &'static str {
        match self {
            Stretch::Unknown => "Unknown",
            Stretch::Comfortable => "Comfortable",
            Stretch::Fair => "Fair",
            Stretch::AStretch => "A stretch",
            Stretch::OutOfReach => "Out of reach",
        }
    }
}

/// One counting play of a key, as the model keeps the last few.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recent {
    /// Milliseconds since the Unix epoch.
    pub time: f64,
    /// Its percent ([`percent`]); `None`: failed.
    pub percent: Option<f64>,
    /// Its DDI accuracy (points over the most, as the results' Accuracy
    /// line), points of percent; `None`: failed, or not under DDI.
    pub accuracy: Option<f64>,
}

/// What the model holds of a comparable key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyStats {
    /// Counting plays, fails among them.
    pub plays: u32,
    /// Milliseconds since the Unix epoch.
    pub last_played: f64,
    /// Plays after the one the best score is from.
    pub since_best: u32,
    /// The last [`RECENT_PLAYS`] plays, newest first.
    pub recent: Vec<Recent>,
    /// The best score's percent, points of percent.
    pub best: Option<f64>,
    /// The best's gap to the next letter's floor, points of percent:
    /// `None` where there is no next letter (the top, or no letters).
    pub gap: Option<f64>,
    /// The best's own score, for the next play's comparisons.
    best_score: Option<ScoreView>,
}

/// The player's level on a scale, under one ruleset's bests.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// Charts it was fitted over.
    pub charts: usize,
    /// Where the fitted percent crosses [`COMFORTABLE_LINE`] and
    /// [`HARD_LINE`], in the scale's levels.
    pub comfortable: f64,
    pub hard: f64,
}

/// The player model, [`MODEL`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerModel {
    keys: HashMap<BestKey, KeyStats>,
    levels: HashMap<(RulesetKey, Scale), Level>,
    /// Summaries visited making it (a pass's work).
    pub visited: usize,
}

/// A counting, finished or failed, unassisted DDI play's chart as the
/// levels read it.
struct Tried {
    last: f64,
    best: Option<f64>,
}

/// A play's percent, points of percent, by the grades' basis: DDI's
/// percent (what its letters read), money as a share of a million, else
/// the grade percent.
pub fn percent(view: &ScoreView, basis: GradeBasis) -> Option<f64> {
    if let Some(d) = &view.ddi {
        return Some(d.percent as f64 / 100.0);
    }
    match basis {
        GradeBasis::Money => view.money.map(|m| m as f64 / 10_000.0),
        GradeBasis::Percent => view.grade_percent.or(view.percent).map(|p| p * 100.0),
    }
}

/// The letters of a ruleset that are the same for every chart (none for
/// DDR X's, which go by the chart's difficulty, Dancing☆Onigiri's and
/// calibration), and fewer than two: no letters.
fn letters(key: &RulesetKey) -> Option<GradeTable> {
    let table = match key.id.as_str() {
        ddi::ID => ddi::ruleset(&key.ddi.unwrap_or_default()).grades,
        "ddr-x" | "danoni" | "calibration" => return None,
        id => presets::by_id(id)?.grades,
    };
    (table.tiers.len() >= 2).then_some(table)
}

/// The plain gap from `best` (points of percent) to the next letter's
/// floor in `table`, where there is one above it.
fn gap(best: f64, table: &GradeTable) -> Option<f64> {
    let floor = |min: f64| match table.basis {
        GradeBasis::Money => min / 10_000.0,
        GradeBasis::Percent => min * 100.0,
    };
    table
        .tiers
        .iter()
        .map(|(_, min)| floor(*min))
        .filter(|&f| f > best + 1e-9)
        .reduce(f64::min)
        .map(|f| f - best)
}

/// The median of `v` (not empty).
pub(super) fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 {
        v[n / 2]
    } else {
        (v[n / 2 - 1] + v[n / 2]) / 2.0
    }
}

/// The levels where a non-increasing fit of `points` (a level, a
/// percent) crosses the comfortable and the hard lines: a median per
/// whole level, made non-increasing (pooled where a higher level did
/// better, weighted by its charts), then interpolated between levels.
fn fit(points: &[(f64, f64)]) -> (f64, f64) {
    let mut by_level: Vec<(f64, Vec<f64>)> = Vec::new();
    for &(level, p) in points {
        let l = level.round();
        match by_level.iter_mut().find(|(at, _)| *at == l) {
            Some((_, v)) => v.push(p),
            None => by_level.push((l, vec![p])),
        }
    }
    by_level.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Pool adjacent violators: (levels pooled, value, weight).
    let mut blocks: Vec<(Vec<f64>, f64, f64)> = Vec::new();
    for (level, mut v) in by_level {
        let w = v.len() as f64;
        blocks.push((vec![level], median(&mut v), w));
        while blocks.len() >= 2 {
            let n = blocks.len();
            if blocks[n - 2].1 >= blocks[n - 1].1 {
                break;
            }
            let (levels, value, weight) = blocks.pop().unwrap();
            let last = blocks.last_mut().unwrap();
            last.1 = (last.1 * last.2 + value * weight) / (last.2 + weight);
            last.2 += weight;
            last.0.extend(levels);
        }
    }
    let curve: Vec<(f64, f64)> = blocks
        .iter()
        .flat_map(|(levels, value, _)| levels.iter().map(move |l| (*l, *value)))
        .collect();
    (cross(&curve, COMFORTABLE_LINE), cross(&curve, HARD_LINE))
}

/// Where a non-increasing `curve` (by level) crosses `line`: below its
/// lowest level, one level under it; never crossed, its highest level
/// (no more is shown).
fn cross(curve: &[(f64, f64)], line: f64) -> f64 {
    let (first, last) = (curve[0], curve[curve.len() - 1]);
    if first.1 < line {
        return first.0 - 1.0;
    }
    if last.1 >= line {
        return last.0;
    }
    for pair in curve.windows(2) {
        let ((l0, v0), (l1, v1)) = (pair[0], pair[1]);
        if v0 >= line && v1 < line {
            return l0 + (v0 - line) / (v0 - v1) * (l1 - l0);
        }
    }
    last.0
}

impl PlayerModel {
    /// The model of `history`'s summaries, each played chart's levels on
    /// the scales at hand given by `scales` (by its content).
    pub fn make(history: &History, scales: &dyn Fn(ChartDigest) -> Scales) -> PlayerModel {
        MADE.with(|n| n.set(n.get() + 1));
        PlayerModel::make_where(history, scales, &|_| true)
    }

    /// [`PlayerModel::make`] of the summaries `keep` keeps.
    fn make_where(
        history: &History,
        scales: &dyn Fn(ChartDigest) -> Scales,
        keep: &dyn Fn(&super::PlaySummary) -> bool,
    ) -> PlayerModel {
        let mut plays: Vec<(f64, &str, BestKey, &Worked)> = Vec::new();
        let mut visited = 0;
        for (id, s) in history.iter() {
            visited += 1;
            if !s.counts() || !keep(s) {
                continue;
            }
            // As played, and under the rules it was judged again by.
            for (key, _, w) in s.keyed() {
                plays.push((s.time, id.as_str(), key, w));
            }
        }
        // Oldest first (ties by id), so "since the best" counts in order.
        plays.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(b.1)));
        let mut tables: HashMap<RulesetKey, Option<GradeTable>> = HashMap::new();
        let mut keys: HashMap<BestKey, KeyStats> = HashMap::new();
        let mut tried: HashMap<(RulesetKey, ChartDigest), Tried> = HashMap::new();
        for (time, _, key, w) in plays {
            let table = tables
                .entry(key.ruleset.clone())
                .or_insert_with(|| letters(&key.ruleset));
            let basis = table.as_ref().map_or(GradeBasis::Percent, |t| t.basis);
            let p = percent(&w.score, basis);
            let finished = (!w.failed).then_some(p).flatten();
            if key.ruleset.id == ddi::ID && !key.assist {
                let t = tried
                    .entry((key.ruleset.clone(), key.digest))
                    .or_insert(Tried {
                        last: time,
                        best: None,
                    });
                t.last = t.last.max(time);
                if let Some(f) = finished {
                    t.best = Some(t.best.map_or(f, |b: f64| b.max(f)));
                }
            }
            let k = keys.entry(key).or_default();
            k.plays += 1;
            k.last_played = k.last_played.max(time);
            k.recent.insert(
                0,
                Recent {
                    time,
                    percent: finished,
                    accuracy: w
                        .score
                        .ddi
                        .filter(|_| !w.failed)
                        .map(|d| d.accuracy as f64 / 100.0),
                },
            );
            k.recent.truncate(RECENT_PLAYS);
            if k.best_score.is_none_or(|b| better_score(&w.score, &b)) {
                k.best_score = Some(w.score);
                k.best = p;
                k.gap = p.zip(table.as_ref()).and_then(|(p, t)| gap(p, t));
                k.since_best = 0;
            } else {
                k.since_best += 1;
            }
        }
        // The levels: per ruleset and scale, the most recent charts.
        let mut charts: HashMap<RulesetKey, Vec<(ChartDigest, Tried)>> = HashMap::new();
        for ((ruleset, digest), t) in tried {
            charts.entry(ruleset).or_default().push((digest, t));
        }
        let mut levels = HashMap::new();
        for (ruleset, mut list) in charts {
            list.sort_by(|a, b| b.1.last.total_cmp(&a.1.last).then(a.0.0.cmp(&b.0.0)));
            let rated: Vec<(Scales, Option<f64>)> =
                list.iter().map(|(d, t)| (scales(*d), t.best)).collect();
            for scale in Scale::ALL {
                // A chart failed every time is below both lines.
                let points: Vec<(f64, f64)> = rated
                    .iter()
                    .filter_map(|(s, best)| Some((s.on(scale)?, best.unwrap_or(0.0))))
                    .take(RECENT_CHARTS)
                    .collect();
                if points.len() < MIN_CHARTS {
                    continue;
                }
                let (comfortable, hard) = fit(&points);
                levels.insert(
                    (ruleset.clone(), scale),
                    Level {
                        charts: points.len(),
                        comfortable,
                        hard: hard.max(comfortable),
                    },
                );
            }
        }
        PlayerModel {
            keys,
            levels,
            visited,
        }
    }

    /// What it holds of a key.
    pub fn key(&self, key: &BestKey) -> Option<&KeyStats> {
        self.keys.get(key)
    }

    /// The player's level on `scale` under `ruleset` (a best key).
    pub fn level(&self, ruleset: &RulesetKey, scale: Scale) -> Option<&Level> {
        self.levels.get(&(ruleset.clone(), scale))
    }

    /// How much of a stretch `key`'s chart, at `scales`, is, and why.
    /// Under DDI alone (its lines are DDI's percents): the chart's own
    /// recent plays decide where it has them; else its level on the best
    /// scale it has where the player's level is known, an assisted play
    /// never placed by unassisted levels.
    pub fn stretch(&self, key: &BestKey, scales: Scales) -> (Stretch, Why) {
        self.stretch_by(key, scales, &self.levels)
    }

    /// [`PlayerModel::stretch`] by the player's levels `levels` (another
    /// model's: [`PlayerModel::before`]).
    fn stretch_by(
        &self,
        key: &BestKey,
        scales: Scales,
        levels: &HashMap<(RulesetKey, Scale), Level>,
    ) -> (Stretch, Why) {
        if key.ruleset.id != ddi::ID {
            return (Stretch::Unknown, Why::NotDdi);
        }
        if let Some(k) = self.keys.get(key)
            && !k.recent.is_empty()
        {
            let mut finished: Vec<f64> = k.recent.iter().filter_map(|r| r.percent).collect();
            let fails = k.recent.len() - finished.len();
            if fails > finished.len() {
                return (
                    Stretch::OutOfReach,
                    Why::Own {
                        plays: k.recent.len(),
                        fails,
                        median: None,
                    },
                );
            }
            let m = median(&mut finished);
            let stretch = if m >= COMFORTABLE_LINE {
                Stretch::Comfortable
            } else if m >= HARD_LINE {
                Stretch::Fair
            } else {
                Stretch::AStretch
            };
            return (
                stretch,
                Why::Own {
                    plays: k.recent.len(),
                    fails,
                    median: Some(m),
                },
            );
        }
        if key.assist {
            return (Stretch::Unknown, Why::Assisted);
        }
        for scale in Scale::ALL {
            let (Some(at), Some(level)) =
                (scales.on(scale), levels.get(&(key.ruleset.clone(), scale)))
            else {
                continue;
            };
            let stretch = if at <= level.comfortable {
                Stretch::Comfortable
            } else if at <= level.hard {
                Stretch::Fair
            } else if at <= level.hard + OUT_OF_REACH {
                Stretch::AStretch
            } else {
                Stretch::OutOfReach
            };
            return (
                stretch,
                Why::Scale {
                    scale,
                    level: *level,
                    at,
                },
            );
        }
        (Stretch::Unknown, Why::Unplaced)
    }

    /// What song select reads of a chart started as `key` (the rules and
    /// the assist it is played with), at `scales`: new and repeat from any
    /// play of it under these rules, assisted or not; the chase from plays
    /// of the same kind (plan section 2.14, item 7, settled 2026-12-16).
    pub fn facts(&self, key: &BestKey, scales: Scales) -> ChartFacts {
        let any = [false, true]
            .into_iter()
            .filter_map(|assist| {
                self.keys.get(&BestKey {
                    assist,
                    ..key.clone()
                })
            })
            .map(|k| k.last_played)
            .reduce(f64::max);
        let (stretch, _) = self.stretch(key, scales);
        let chase = self.keys.get(key).map(|k| Chase {
            plays: k.plays,
            third_last: k.recent.get(CHASE_PLAYS - 1).map(|r| r.time),
            since_best: k.since_best,
            close: k.gap.is_some_and(|g| g <= CLOSE_GAP),
        });
        ChartFacts {
            last_played: any,
            chase,
            stretch,
        }
    }
    /// What the model says of `key`'s chart before a play of it (plan
    /// section 2.5, "The outlook"; round S5c): its plays and its expected
    /// accuracy made from `history`'s summaries of that chart alone (a
    /// pass over the summaries as [`History::best`] makes, so a quick
    /// restart's play counts the one before it), its stretch read with
    /// the levels and the chart's scales of the model song select made
    /// last (`song_select`, [`kept`]; without it, from the chart's own
    /// plays alone, else Unknown).
    pub fn before(history: &History, key: &BestKey, song_select: Option<&Made>) -> Before {
        let own = PlayerModel::make_where(history, &|_| Scales::default(), &|s| {
            s.chart.digest == key.digest
        });
        // Song select's levels where it made a model, read where they are.
        let levels = song_select.map_or(&own.levels, |m| &m.model.levels);
        let scales = song_select
            .and_then(|m| m.scales.get(&key.digest).copied())
            .unwrap_or_default();
        let stats = own.keys.get(key);
        Before {
            plays: stats.map_or(0, |k| k.plays),
            expected: stats.and_then(KeyStats::expected),
            stretch: own.stretch_by(key, scales, levels).0,
        }
    }
}

/// What the model says of one chart before a play of it
/// ([`PlayerModel::before`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Before {
    /// Counting plays of the key, fails among them.
    pub plays: u32,
    /// The accuracy expected of the play, points of percent
    /// ([`KeyStats::expected`]).
    pub expected: Option<f64>,
    pub stretch: Stretch,
}

impl KeyStats {
    /// The accuracy expected of the next play of the key (round S5c,
    /// proposed): the median of the DDI accuracies of the finished plays
    /// among its last [`RECENT_PLAYS`], where at least [`EXPECTED_PLAYS`]
    /// finished; points of percent. A failed play is not averaged in (it
    /// stopped early). The accuracy, not the percent: it is what the
    /// play's evaluation measures (points over the most), with no share
    /// of the combo in it.
    pub fn expected(&self) -> Option<f64> {
        let mut finished: Vec<f64> = self.recent.iter().filter_map(|r| r.accuracy).collect();
        (finished.len() >= EXPECTED_PLAYS).then(|| median(&mut finished))
    }
}

/// Round E5b (PROPOSED, the coordinator's addendum to the round): the
/// experimental remarks' usual is the median of the chart's last so many
/// finished plays of the kind ...
pub const USUAL_PLAYS: usize = 5;

/// What a play's experimental remarks read as the player's usual on its
/// chart ([`usual_before`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Usual {
    /// The median DDI accuracy (a share of the most points) of the last
    /// [`USUAL_PLAYS`] finished plays of the kind; none from fewer than
    /// [`EXPECTED_PLAYS`].
    pub usual: Option<f64>,
    /// The finished plays of the kind there were (all, not only the last).
    pub finished: usize,
}

/// The usual of a play of `key`'s chart at music rate `rate` and turn
/// `turn` (round E5b, PROPOSED): from `history`'s summaries, the plays
/// that count (not autoplayed, not quit) of the same chart, rules (as
/// bests are kept: the difficulty and Boos), assist, rate and turn,
/// finished (a fail stops early), as each is judged now; the median DDI
/// accuracy of the newest [`USUAL_PLAYS`] of them, from
/// [`EXPECTED_PLAYS`]. A summary kept before its options were is left
/// out (its rate and turn are not known). One pass over the summaries,
/// as [`PlayerModel::before`] makes.
pub fn usual_before(
    history: &History,
    key: &BestKey,
    rate: f64,
    turn: ddi_engine::transform::Turn,
) -> Usual {
    let mut finished: Vec<(f64, f64)> = Vec::new();
    for (_, s) in history.iter() {
        if !s.counts() || s.chart.digest != key.digest {
            continue;
        }
        let Some(o) = s.options.as_ref() else {
            continue;
        };
        if o.clock.rate != rate || o.transform.turn != turn {
            continue;
        }
        for (k, _, w) in s.keyed() {
            if k != *key || w.failed {
                continue;
            }
            if let Some(d) = w.score.ddi.as_ref() {
                finished.push((s.time, d.accuracy as f64 / 10_000.0));
            }
        }
    }
    finished.sort_by(|a, b| a.0.total_cmp(&b.0));
    let n = finished.len();
    let mut last: Vec<f64> = finished[n.saturating_sub(USUAL_PLAYS)..]
        .iter()
        .map(|(_, a)| *a)
        .collect();
    Usual {
        usual: (last.len() >= EXPECTED_PLAYS).then(|| median(&mut last)),
        finished: n,
    }
}

/// A player model as song select made it, with the charts' levels it was
/// made with ([`kept`]).
#[derive(Debug, Default)]
pub struct Made {
    pub model: PlayerModel,
    pub scales: HashMap<ChartDigest, Scales>,
}

thread_local! {
    static KEPT: RefCell<Option<Rc<Made>>> = const { RefCell::new(None) };
    /// The models [`PlayerModel::make`] made on this thread.
    static MADE: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// TESTS ONLY: how many models [`PlayerModel::make`] made on this thread
/// (song select's, made again only where what they read changed: cleanup
/// 7, efficiency 3).
pub fn models_made_for_tests() -> u64 {
    MADE.with(std::cell::Cell::get)
}

/// Keeps `made`, the model song select made last (where the history is
/// loaded), for a play's outlook to read the player's levels from.
pub fn keep(made: Rc<Made>) {
    KEPT.with_borrow_mut(|k| *k = Some(made));
}

/// The model song select made last on this thread, if it made one.
pub fn kept() -> Option<Rc<Made>> {
    KEPT.with_borrow(|k| k.clone())
}

/// Why a chart's stretch is what it is ([`PlayerModel::stretch`]): the
/// model's words for it, which the trace and tests print.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Why {
    /// Not under DDI: the lines are DDI's percents.
    NotDdi,
    /// Its own last plays: how many, the fails among them, the finished
    /// ones' median.
    Own {
        plays: usize,
        fails: usize,
        median: Option<f64>,
    },
    /// An assisted play with no plays of its own kind.
    Assisted,
    /// On a scale: the player's level on it and the chart's.
    Scale { scale: Scale, level: Level, at: f64 },
    /// No scale it is rated on has the player's level.
    Unplaced,
}

impl fmt::Display for Why {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Why::NotDdi => write!(f, "not under DDI"),
            Why::Own {
                plays,
                fails,
                median,
            } => {
                write!(f, "its own last {plays} plays, {fails} failed")?;
                match median {
                    Some(m) => write!(f, ", the finished ones' median {m:.2}%"),
                    None => write!(f, ", failed more often than finished"),
                }
            }
            Why::Assisted => write!(f, "an assisted play with none of its kind"),
            Why::Scale { scale, level, at } => write!(
                f,
                "on {}: comfortable to {:.2}, hard to {:.2} over {} charts; the chart {at:.2}",
                scale.name(),
                level.comfortable,
                level.hard,
                level.charts
            ),
            Why::Unplaced => write!(
                f,
                "fewer than {MIN_CHARTS} charts on every scale it is rated on, and none of its plays"
            ),
        }
    }
}

/// The chase's facts of a key ([`ChartFacts::chasing`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chase {
    pub plays: u32,
    /// The [`CHASE_PLAYS`]th last play's time.
    pub third_last: Option<f64>,
    pub since_best: u32,
    /// The best within [`CLOSE_GAP`] of the next letter.
    pub close: bool,
}

/// What song select reads of a chart ([`PlayerModel::facts`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChartFacts {
    /// The last play of it under these rules, assisted or not.
    pub last_played: Option<f64>,
    /// Of plays of the same kind.
    pub chase: Option<Chase>,
    pub stretch: Stretch,
}

impl ChartFacts {
    /// Chasing at `now` (milliseconds since the Unix epoch): at least
    /// [`CHASE_PLAYS`] plays in the last [`CHASE_DAYS`] days, the best not
    /// improved in the last [`CHASE_STALE`], and the next letter close or
    /// the chart Fair or A stretch.
    pub fn chasing(&self, now: f64) -> bool {
        self.chase.is_some_and(|c| {
            c.third_last.is_some_and(|t| now - t <= CHASE_DAYS * DAY_MS)
                && c.since_best >= CHASE_STALE
                && (c.close || matches!(self.stretch, Stretch::Fair | Stretch::AStretch))
        })
    }
}
