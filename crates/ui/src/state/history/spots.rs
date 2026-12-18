//! A chart's trouble spots (plan `announcer-revamp`, section 2.5, C3;
//! step 6, round S6a; [`SPOTS`], of `player-model-v0`'s family): the
//! passages where the player's own kept plays of a chart keep going
//! wrong, worked out from those plays' input logs judged again (the
//! reworker's judging, [`super::replay`], never the judgments a record
//! stored), never stored, made again from what is kept.
//!
//! A chart is cut into four-beat parts by the battle plan's checkpoints
//! (`ddi_battle_plan::checkpoints`, read-only use). Every kept play of the
//! chart's comparable key (its content, [`RulesetKey::best_key`], the
//! assist; not autoplayed; a quit too) counts to where it ended, its last
//! passage included (O8), unless one of three outlier tests leaves it out
//! ([`Outlier`]). An error is a judgment worse than the player's floor on
//! the chart (O9: the worst judgment still within [`FLOOR_SHARE`] of the
//! notes of their last [`FLOOR_PLAYS`] counted plays, at worst the worst
//! hit), a miss, a hold let go and a mine stepped on always; each placed by its note's time, in the
//! song's own seconds (the event's time less its offset, less the play's
//! song offset), so that plays under different song offsets agree. A
//! trouble part ([`is_trouble`]) is reached by at least
//! [`TROUBLE_REACHED`] counted plays, erred in at least [`TROUBLE_ERRED`]
//! of the last [`TROUBLE_RECENT`] that reached it, at a rate at least
//! [`TROUBLE_RATE`] times the player's own mean part rate on the chart
//! (so that a chart hard all through has none). A spot is two or more
//! trouble parts in a row, joined across one part that is not, at most
//! [`SPOT_BEATS`] beats; at most [`MAX_SPOTS`] a chart, the worst first.
//!
//! When (section 2.5, "Where and when"): for a song song select shows,
//! off the frame (desktop's history thread, the web's asynchronous
//! reads), [`Finder`] saying what to read and [`work`] judging it; kept
//! in memory by its key for the session ([`keep`]), made again once a
//! play of the chart is kept (the plays read changed: [`kept`] gives
//! none meanwhile), each play judged once: those judged for a key's
//! spots are kept with them ([`Judged`], by the play, its rules and the
//! chart) and only the others read and judged again (cleanup 7,
//! efficiency 1). Never in a play, never on a start's path: a play
//! started before they are ready has none. At most the last
//! [`SPOT_PLAYS`] plays of a key are read.
//!
//! Every number is a named value below, each **proposed** (round S6a,
//! from section 2.14's items 17 and 18), none decided by the maintainer.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use ddi_chart::{Song, TICKS_PER_BEAT, Tick};
use ddi_engine::judge::JudgeEventKind;
use ddi_engine::rules::{GradeBasis, Judgement, RulesetKey, ddi};
use ddi_platform::history::PlayEntry;

use super::model::{self, Scale, median};
use super::{BestKey, ChartDigest, History, JudgedBy, PlayLog, PlaySummary, replay};

/// The spots' name, raised whenever how they are made changes.
pub const SPOTS: &str = "trouble-spots-v0";

/// Proposed: the most plays of a key read, the newest (a bound on a
/// chart's cost: records read, notes judged).
pub const SPOT_PLAYS: usize = 20;
/// Proposed (item 18, O9's "about 90%"): the floor is the worst judgment
/// still within this share of the notes ...
pub const FLOOR_SHARE: f64 = 0.90;
/// ... over the last so many counted plays.
pub const FLOOR_PLAYS: usize = 5;
/// Proposed (C3): a trouble part is reached by at least this many
/// counted plays ...
pub const TROUBLE_REACHED: usize = 3;
/// ... erred in at least [`TROUBLE_ERRED`] of the last so many that
/// reached it ...
pub const TROUBLE_RECENT: usize = 3;
pub const TROUBLE_ERRED: usize = 2;
/// ... at a rate at least so many times the player's own mean part rate
/// on the chart.
pub const TROUBLE_RATE: f64 = 2.0;
/// Proposed (C3): a spot is at most this many beats long ...
pub const SPOT_BEATS: u32 = 16;
/// ... and a chart has at most so many, the worst first.
pub const MAX_SPOTS: usize = 3;
/// Proposed (item 17): a play's median offset more than this far from the
/// player's usual on the chart (the median of its plays' medians) is
/// timing shifted, ms ...
pub const SHIFTED_MS: f64 = 25.0;
/// ... where at least so many plays have hits to tell the usual by.
pub const SHIFT_PLAYS: usize = 3;
/// Proposed (item 17): a play's error rate over the parts it reached more
/// than so many times the median of the plays' own is far above their
/// own ...
pub const ERRORS_TIMES: f64 = 3.0;
/// ... once there are so many plays ...
pub const ERRORS_PLAYS: usize = 5;
/// ... and only above this rate (added in round S6a: against plays with
/// almost no errors, a single slip is no outlier).
pub const ERRORS_FROM: f64 = 0.05;
/// Proposed (item 17): a finished play under DDI whose percent is under
/// what a player this many levels below the skill estimate would make of
/// the chart is far below it ...
pub const SKILL_LEVELS: f64 = 2.0;
/// ... where the estimate is confident: the player's level on the scale
/// fitted over at least so many charts.
pub const SKILL_CHARTS: usize = 10;
/// A judgment's place is its note's time and this much more, seconds, so
/// that a note on a part's first beat falls in that part whatever a
/// record's rounding (the timeline keeps times as `f32`).
pub const PLACE_SLACK: f64 = 0.001;

/// Why a play was left out ([`Why::left_out`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outlier {
    /// Its median offset is far from the usual (a wrong audio offset,
    /// another device), ms.
    TimingShifted { offset_ms: f64, usual_ms: f64 },
    /// Its error rate over the parts it reached is far above the plays'
    /// own median.
    Errors { rate: f64, median: f64 },
    /// Its percent is far below what the skill estimate expects of the
    /// player on the chart.
    BelowSkill { percent: f64, under: f64 },
}

impl fmt::Display for Outlier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Outlier::TimingShifted {
                offset_ms,
                usual_ms,
            } => write!(
                f,
                "timing shifted: its median offset {offset_ms:+.1} ms against the usual {usual_ms:+.1} ms"
            ),
            Outlier::Errors { rate, median } => write!(
                f,
                "errors far above their own: {:.1}% against a median {:.1}%",
                rate * 100.0,
                median * 100.0
            ),
            Outlier::BelowSkill { percent, under } => write!(
                f,
                "far below the skill estimate: {percent:.2}% where {SKILL_LEVELS} levels below it makes {under:.2}%"
            ),
        }
    }
}

/// The player's level on the scale the chart is placed by, and the
/// chart's on it, for the skill test ([`Outlier::BelowSkill`]): the player
/// model's, where it is confident ([`Skill::of`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skill {
    pub scale: Scale,
    /// Where the player's fitted percent crosses the comfortable and the
    /// hard lines (`model::Level`).
    pub comfortable: f64,
    pub hard: f64,
    /// The chart's level on the scale.
    pub at: f64,
}

impl Skill {
    /// `key`'s skill as `made` (song select's player model) places its
    /// chart: under DDI, unassisted, on the first scale the chart is rated
    /// on where the player's level is known (the stretch's order), and
    /// only where that level was fitted over at least [`SKILL_CHARTS`]
    /// charts.
    pub fn of(made: &model::Made, key: &BestKey) -> Option<Skill> {
        if key.ruleset.id != ddi::ID || key.assist {
            return None;
        }
        let scales = made.scales.get(&key.digest)?;
        let (scale, at, level) = Scale::ALL.into_iter().find_map(|scale| {
            Some((
                scale,
                scales.on(scale)?,
                made.model.level(&key.ruleset, scale)?,
            ))
        })?;
        (level.charts >= SKILL_CHARTS && level.hard - level.comfortable > 1e-6).then_some(Skill {
            scale,
            comfortable: level.comfortable,
            hard: level.hard,
            at,
        })
    }

    /// The percent a player [`SKILL_LEVELS`] levels below this one would
    /// make of the chart: the line through the comfortable and the hard
    /// lines, moved that many levels.
    pub fn under(&self) -> f64 {
        let slope = (model::COMFORTABLE_LINE - model::HARD_LINE) / (self.hard - self.comfortable);
        model::COMFORTABLE_LINE - slope * (self.at - self.comfortable + SKILL_LEVELS)
    }
}

/// A play's judgments in one part.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PartTally {
    /// Tap-like notes by tier ([`Judgement::index`]).
    taps: [u32; 6],
    held: u32,
    let_go: u32,
    mines: u32,
}

impl PartTally {
    fn notes(&self) -> u32 {
        self.taps.iter().sum::<u32>() + self.held + self.let_go + self.mines
    }

    /// Judgments worse than `floor`, holds let go and mines stepped on.
    fn errors(&self, floor: Judgement) -> u32 {
        self.taps[floor.index() + 1..].iter().sum::<u32>() + self.let_go + self.mines
    }
}

/// A play judged again for a key's spots, its judgments in parts: what
/// its record, the chart (by its digest) and the rules it is judged
/// under give, so that it is kept with the spots ([`Made::judged`]) and
/// never judged again for them ([`ToRead::judged`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Judged {
    id: String,
    /// The rules it was judged under (its [`ToRead::ruleset`]).
    ruleset: RulesetKey,
    /// The notes judged ([`Why::judged`]'s share).
    notes: usize,
    parts: Vec<PartTally>,
    /// Its hits' median offset, seconds (none: no hit).
    offset: Option<f64>,
    /// Under DDI, finished: its percent.
    percent: Option<f64>,
    /// Where it ended, the song's own seconds (infinite: it ran on to the
    /// end).
    end: f64,
}

impl Judged {
    fn errors(&self, part: usize, floor: Judgement) -> u32 {
        self.parts.get(part).map_or(0, |p| p.errors(floor))
    }

    fn reached(&self, part: usize) -> bool {
        self.parts.get(part).is_some_and(|p| p.notes() > 0)
    }

    /// Its errors over the notes of the parts it reached.
    fn rate(&self, floor: Judgement) -> f64 {
        let (e, n) = self
            .parts
            .iter()
            .fold((0, 0), |(e, n), p| (e + p.errors(floor), n + p.notes()));
        if n == 0 {
            0.0
        } else {
            f64::from(e) / f64::from(n)
        }
    }
}

/// One trouble spot.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    /// Its parts, first and last (four beats each, from the chart's
    /// start).
    pub first_part: usize,
    pub last_part: usize,
    /// From its first part's start to its last part's end, ticks.
    pub from: Tick,
    pub to: Tick,
    /// Its first note's tick.
    pub first_note: Tick,
    /// Each part's rate (errors over notes, over the plays counted), and
    /// the spot's.
    pub rates: Vec<f64>,
    pub rate: f64,
    /// A play read went all through it with no error.
    pub clean_before: bool,
}

/// A chart's trouble spots for one key, and why ([`make`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Spots {
    /// The worst first.
    pub spots: Vec<Spot>,
    /// The player's floor on the chart: a judgment worse than it is an
    /// error.
    pub floor: Judgement,
    pub why: Why,
}

impl Default for Spots {
    fn default() -> Spots {
        Spots {
            spots: Vec::new(),
            floor: Judgement::W5,
            why: Why::default(),
        }
    }
}

/// How the spots were found, for the trace, the study and the tests: the
/// plays read, those counted, those left out and by which test, the
/// player's mean part rate, notes judged; [`Spots`]'s parts and rates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Why {
    /// Plays read (their records, or judged before: [`ToRead::judged`]).
    pub read: usize,
    /// Notes judged again, over every play read.
    pub judged: usize,
    /// Plays that did not judge again (a record that does not read, a
    /// chart not found), by id.
    pub unread: Vec<String>,
    pub counted: Vec<String>,
    pub left_out: Vec<(String, Outlier)>,
    /// The mean of the part rates over the parts reached.
    pub mean_rate: f64,
    /// The trouble parts.
    pub trouble: Vec<usize>,
}

impl fmt::Display for Spots {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let w = &self.why;
        write!(
            f,
            "{SPOTS}: {} plays read, {} counted, {} left out",
            w.read,
            w.counted.len(),
            w.left_out.len()
        )?;
        // Which play, by its reason alone: a record names no play.
        for (_, o) in &w.left_out {
            write!(f, "; a play left out, {o}")?;
        }
        if !w.unread.is_empty() {
            write!(f, "; {} not judged again", w.unread.len())?;
        }
        write!(
            f,
            "; floor {:?}; the mean part rate {:.1}%; trouble parts {:?}",
            self.floor,
            w.mean_rate * 100.0,
            w.trouble
        )?;
        if self.spots.is_empty() {
            return write!(f, "; no spot");
        }
        for (i, s) in self.spots.iter().enumerate() {
            let rates: Vec<String> = s
                .rates
                .iter()
                .map(|r| format!("{:.1}%", r * 100.0))
                .collect();
            write!(
                f,
                "; spot {}: parts {} to {} (beats {} to {}), rates {}, {:.1}% over it, {}",
                i + 1,
                s.first_part,
                s.last_part,
                s.from.0 / TICKS_PER_BEAT,
                s.to.0 / TICKS_PER_BEAT,
                rates.join(" "),
                s.rate * 100.0,
                if s.clean_before {
                    "gone through clean before"
                } else {
                    "never clean before"
                }
            )?;
        }
        Ok(())
    }
}

/// A spot as a play is handed it (the outlook's, `Copy`): its ticks, and
/// whether going through it clean would be the first time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub from: Tick,
    pub first_note: Tick,
    pub to: Tick,
    pub first_time: bool,
}

/// A chart's spots as a play is handed them: the player's floor and up to
/// [`MAX_SPOTS`] spans, in the chart's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trouble {
    pub floor: Judgement,
    pub spans: [Option<Span>; MAX_SPOTS],
}

impl Spots {
    /// What a play is handed of them (none: no spot).
    pub fn trouble(&self) -> Option<Trouble> {
        let mut spans: Vec<Span> = self
            .spots
            .iter()
            .map(|s| Span {
                from: s.from,
                first_note: s.first_note,
                to: s.to,
                first_time: !s.clean_before,
            })
            .collect();
        if spans.is_empty() {
            return None;
        }
        spans.sort_by_key(|s| s.from);
        let mut out = [None; MAX_SPOTS];
        for (o, s) in out.iter_mut().zip(spans) {
            *o = Some(s);
        }
        Some(Trouble {
            floor: self.floor,
            spans: out,
        })
    }
}

/// A play to read for a key: its id and the rules it is judged again
/// under (its own, or those it was judged again under before, whichever
/// the key's are).
#[derive(Clone, Debug, PartialEq)]
pub struct ToRead {
    pub id: String,
    pub ruleset: RulesetKey,
    /// It judged under them for the key's spots made before (kept with
    /// them, [`Job::of`]): its record is not read, nor judged again.
    pub judged: Option<Judged>,
}

/// `key`'s plays to read, the newest first, at most [`SPOT_PLAYS`]: not
/// autoplayed, a quit too, as played or as judged again under the key's
/// rules, of its assist.
pub fn plays_of(history: &History, key: &BestKey) -> Vec<ToRead> {
    let mut found: Vec<Found> = Vec::new();
    for (id, s) in history.iter() {
        if s.autoplay || s.chart.digest != key.digest {
            continue;
        }
        if let Some(ruleset) = rules_for(s, key) {
            found.push((s.time, id, ruleset));
        }
    }
    newest(found)
}

/// A play found for a key: its time, its id, the rules it is read under.
type Found<'a> = (f64, &'a str, &'a RulesetKey);

/// The rules `s` (a play of `key`'s chart) is read under for `key`: the
/// first of its own and those it was judged again under that are the
/// key's, of its assist (none: it is not of the key).
fn rules_for<'a>(s: &'a PlaySummary, key: &BestKey) -> Option<&'a RulesetKey> {
    let again = s.rejudged.as_ref().map(|r| (&r.ruleset, r.worked.as_ref()));
    std::iter::once((&s.ruleset, s.worked.as_ref()))
        .chain(again)
        .find(|(r, w)| r.best_key() == key.ruleset && w.is_some_and(|w| w.assist == key.assist))
        .map(|(r, _)| r)
}

/// The plays `found` for a key to read, the newest first, at most
/// [`SPOT_PLAYS`].
fn newest(mut found: Vec<Found>) -> Vec<ToRead> {
    found.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(a.1)));
    found.truncate(SPOT_PLAYS);
    found
        .into_iter()
        .map(|(_, id, ruleset)| ToRead {
            id: id.to_string(),
            ruleset: ruleset.clone(),
            judged: None,
        })
        .collect()
}

/// A play read for [`make`].
#[derive(Clone, Copy, Debug)]
pub struct Read<'a> {
    pub id: &'a str,
    pub ruleset: &'a RulesetKey,
    pub entry: &'a PlayEntry,
}

/// The parts' bounds of `song`'s chart `chart` (its own seconds, µs):
/// the battle plan's checkpoints, every four beats.
fn bounds(song: &Song, chart: usize) -> Vec<i64> {
    ddi_battle_plan::checkpoints(song, chart, &ddi_room::attacks::ATTACKS)
}

/// The ticks a part spans.
fn part_ticks() -> i64 {
    i64::from(ddi_room::attacks::ATTACKS.checkpoint_beats) * TICKS_PER_BEAT
}

#[cfg(test)]
thread_local! {
    /// TESTS ONLY: the plays replayed on this thread ([`judge`]).
    pub(super) static REPLAYS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// `read` judged again on `song`'s chart `chart` (as stored, before any
/// song offset), its judgments placed in the parts `bounds` makes.
fn judge(song: &Song, chart: usize, read: &Read, bounds: &[i64]) -> Result<Judged, String> {
    let by: JudgedBy = serde_json::from_str(&read.entry.record).map_err(|e| e.to_string())?;
    if by.chart.digest != song.chart_digest(chart) {
        return Err("another chart".into());
    }
    let log = PlayLog::decode(&read.entry.log).map_err(|e| e.to_string())?;
    #[cfg(test)]
    REPLAYS.with(|n| n.set(n.get() + 1));
    let shifted = song.shifted(by.song_offset);
    let r = replay(&shifted, chart, read.ruleset, &by.options, &log);
    let mut parts = vec![PartTally::default(); bounds.len().max(1)];
    let mut offsets = Vec::new();
    for j in &r.timeline {
        let time = f64::from(j.time);
        let at = match j.kind {
            JudgeEventKind::Tap(_, delta) => time - delta,
            JudgeEventKind::Held | JudgeEventKind::LetGo | JudgeEventKind::HitMine => time,
            _ => continue,
        } - by.song_offset;
        let us = ddi_battle_plan::micros(at + PLACE_SLACK);
        let part = bounds.partition_point(|&b| b <= us).min(parts.len() - 1);
        let p = &mut parts[part];
        match j.kind {
            JudgeEventKind::Tap(t, delta) => {
                p.taps[t.index()] += 1;
                if !t.is_miss() {
                    offsets.push(delta);
                }
            }
            JudgeEventKind::Held => p.held += 1,
            JudgeEventKind::LetGo => p.let_go += 1,
            _ => p.mines += 1,
        }
    }
    let notes = r.timeline.len();
    let finished = !r.failed && !r.quit;
    let percent = (read.ruleset.id == ddi::ID && finished)
        .then(|| model::percent(&r.score, GradeBasis::Percent))
        .flatten();
    let end = r
        .ended_at
        .map_or(f64::INFINITY, |e| f64::from(e) - by.song_offset);
    Ok(Judged {
        id: read.id.to_string(),
        ruleset: read.ruleset.clone(),
        notes,
        parts,
        offset: (!offsets.is_empty()).then(|| median(&mut offsets)),
        percent,
        end,
    })
}

/// The worst judgment still within [`FLOOR_SHARE`] of `plays`' tap-like
/// notes, at worst the worst hit ([`Judgement::W5`]: a miss is always an
/// error, as a hold let go is; proposed in round S6a, else a player who
/// misses more than a tenth of a chart's notes would have no error but
/// holds and mines). With no notes, W5.
fn floor_of<'a>(plays: impl Iterator<Item = &'a Judged>) -> Judgement {
    let mut by_tier = [0u64; 6];
    for p in plays {
        for part in &p.parts {
            for (t, n) in by_tier.iter_mut().zip(part.taps) {
                *t += u64::from(n);
            }
        }
    }
    let total: u64 = by_tier.iter().sum();
    let mut within = 0;
    for (i, n) in by_tier.iter().enumerate().take(Judgement::W5.index()) {
        within += n;
        if total > 0 && within as f64 >= FLOOR_SHARE * total as f64 - 1e-9 {
            return Judgement::from_index(i).unwrap_or(Judgement::W5);
        }
    }
    Judgement::W5
}

/// Chart `digest`'s trouble spots in `song` (as stored, before any song
/// offset) from `plays` of one key, the newest first, its skill estimate
/// `skill` where the model is confident of it. Pure: the same plays give
/// the same spots.
pub fn make(song: &Song, digest: ChartDigest, plays: &[Read], skill: Option<Skill>) -> Spots {
    let mut making = Making::new(song, digest, skill);
    for p in plays {
        making.judge(song, p);
    }
    making.finish(song)
}

/// [`make`] a play at a time, its answer the same: each play judged again
/// by [`Making::judge`] (the costly part, a whole play replayed), the
/// spots of them all by [`Making::finish`]. The web judges one play a
/// turn on its page's thread (code review 5, spots M3).
#[derive(Debug)]
pub struct Making {
    /// The chart of the digest in the song (none: no such chart).
    chart: Option<usize>,
    bounds: Vec<i64>,
    skill: Option<Skill>,
    why: Why,
    judged: Vec<Judged>,
}

impl Making {
    /// Chart `digest`'s spots in `song` to be made, `skill` as [`make`]'s.
    pub fn new(song: &Song, digest: ChartDigest, skill: Option<Skill>) -> Making {
        let chart = (0..song.charts.len()).find(|&i| song.chart_digest(i) == digest);
        Making {
            chart,
            bounds: chart.map(|c| bounds(song, c)).unwrap_or_default(),
            skill,
            why: Why::default(),
            judged: Vec::new(),
        }
    }

    /// One more play (the newest first, as [`make`]'s), judged again on
    /// `song` (the one [`Making::new`] was given).
    pub fn judge(&mut self, song: &Song, read: &Read) {
        self.why.read += 1;
        let Some(chart) = self.chart else {
            self.why.unread.push(read.id.to_string());
            return;
        };
        match judge(song, chart, read, &self.bounds) {
            Ok(j) => self.judged_before(j),
            Err(_) => self.why.unread.push(read.id.to_string()),
        }
    }

    /// One more play judged already (for this chart, under its rules),
    /// counted as [`Making::judge`] counts it.
    fn judged_before(&mut self, j: Judged) {
        self.why.judged += j.notes;
        self.judged.push(j);
    }

    /// A job's play `p`: as judged before ([`ToRead::judged`]), else
    /// judged again from its record `entry`; left out where that was not
    /// read. Whether it was judged again (a turn's work).
    fn take(&mut self, song: &Song, p: &ToRead, entry: Option<&PlayEntry>) -> bool {
        if let Some(j) = &p.judged {
            self.why.read += 1;
            match self.chart {
                Some(_) => self.judged_before(j.clone()),
                None => self.why.unread.push(p.id.clone()),
            }
            return false;
        }
        let Some(entry) = entry else { return false };
        self.judge(
            song,
            &Read {
                id: &p.id,
                ruleset: &p.ruleset,
                entry,
            },
        );
        true
    }

    /// The spots of the plays judged.
    pub fn finish(self, song: &Song) -> Spots {
        self.finished(song).0
    }

    /// [`Making::finish`], and the plays judged.
    fn finished(self, song: &Song) -> (Spots, Vec<Judged>) {
        let Making {
            chart,
            bounds,
            skill,
            why,
            judged,
        } = self;
        let Some(chart) = chart else {
            let spots = Spots {
                why,
                ..Spots::default()
            };
            return (spots, judged);
        };
        (
            spots_of_judged(song, chart, &bounds, skill, why, &judged),
            judged,
        )
    }
}

/// [`make`]'s answer from its plays judged.
fn spots_of_judged(
    song: &Song,
    chart: usize,
    bounds: &[i64],
    skill: Option<Skill>,
    mut why: Why,
    judged: &[Judged],
) -> Spots {
    let mut out: Vec<bool> = vec![false; judged.len()];
    // 1. Timing shifted.
    let mut offsets: Vec<f64> = judged.iter().filter_map(|j| j.offset).collect();
    if offsets.len() >= SHIFT_PLAYS {
        let usual = median(&mut offsets);
        for (j, o) in judged.iter().zip(out.iter_mut()) {
            if let Some(off) = j.offset
                && (off - usual).abs() * 1000.0 > SHIFTED_MS
            {
                *o = true;
                why.left_out.push((
                    j.id.clone(),
                    Outlier::TimingShifted {
                        offset_ms: off * 1000.0,
                        usual_ms: usual * 1000.0,
                    },
                ));
            }
        }
    }
    // 2. Far below the skill estimate, where it is confident.
    if let Some(skill) = skill {
        let under = skill.under();
        for (j, o) in judged.iter().zip(out.iter_mut()) {
            if !*o
                && let Some(p) = j.percent
                && p < under
            {
                *o = true;
                why.left_out
                    .push((j.id.clone(), Outlier::BelowSkill { percent: p, under }));
            }
        }
    }
    // The floor, over the last plays still counted.
    let floor = floor_of(
        judged
            .iter()
            .zip(&out)
            .filter(|(_, o)| !**o)
            .map(|(j, _)| j)
            .take(FLOOR_PLAYS),
    );
    // 3. Errors far above their own, once there are enough plays.
    let kept: Vec<usize> = (0..judged.len()).filter(|&i| !out[i]).collect();
    if kept.len() >= ERRORS_PLAYS {
        let mut rates: Vec<f64> = kept.iter().map(|&i| judged[i].rate(floor)).collect();
        let m = median(&mut rates);
        for &i in &kept {
            let rate = judged[i].rate(floor);
            if rate > ERRORS_TIMES * m && rate > ERRORS_FROM {
                out[i] = true;
                why.left_out
                    .push((judged[i].id.clone(), Outlier::Errors { rate, median: m }));
            }
        }
    }
    let counted: Vec<&Judged> = judged
        .iter()
        .zip(&out)
        .filter(|(_, o)| !**o)
        .map(|(j, _)| j)
        .collect();
    why.counted = counted.iter().map(|j| j.id.clone()).collect();
    // Each part's rate over the counted plays that reached it.
    let parts = bounds.len().max(1);
    let rates: Vec<Option<f64>> = (0..parts)
        .map(|p| {
            let (e, n) = counted
                .iter()
                .filter(|j| j.reached(p))
                .fold((0u32, 0u32), |(e, n), j| {
                    (e + j.errors(p, floor), n + j.parts[p].notes())
                });
            (n > 0).then(|| f64::from(e) / f64::from(n))
        })
        .collect();
    let reached: Vec<f64> = rates.iter().flatten().copied().collect();
    why.mean_rate = if reached.is_empty() {
        0.0
    } else {
        reached.iter().sum::<f64>() / reached.len() as f64
    };
    let trouble: Vec<bool> = (0..parts)
        .map(|p| is_trouble(&counted, p, floor, rates[p], why.mean_rate))
        .collect();
    why.trouble = (0..parts).filter(|&p| trouble[p]).collect();
    // Runs of trouble parts, joined across one part that is not, at most
    // `SPOT_BEATS` long, at least two trouble parts each.
    let most = (SPOT_BEATS / ddi_room::attacks::ATTACKS.checkpoint_beats.max(1)).max(1) as usize;
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut p = 0;
    while p < parts {
        if !trouble[p] {
            p += 1;
            continue;
        }
        let (first, mut last) = (p, p);
        loop {
            if last + 1 < parts && trouble[last + 1] && last + 1 - first < most {
                last += 1;
            } else if last + 2 < parts
                && !trouble[last + 1]
                && trouble[last + 2]
                && last + 2 - first < most
            {
                last += 2;
            } else {
                break;
            }
        }
        if (first..=last).filter(|&q| trouble[q]).count() >= 2 {
            runs.push((first, last));
        }
        p = last + 1;
    }
    let step = part_ticks();
    let notes = &song.charts[chart].notes;
    let mut spots: Vec<Spot> = runs
        .into_iter()
        .map(|(first, last)| {
            let (e, n) = counted.iter().fold((0u32, 0u32), |(e, n), j| {
                (first..=last).fold((e, n), |(e, n), q| {
                    (
                        e + j.errors(q, floor),
                        n + j.parts.get(q).map_or(0, PartTally::notes),
                    )
                })
            });
            let from = Tick(first as i64 * step);
            let to = Tick((last as i64 + 1) * step);
            let first_note = notes
                .iter()
                .filter(|n| n.kind.is_tap_like() && n.tick >= from && n.tick < to)
                .map(|n| n.tick)
                .min()
                .unwrap_or(from);
            // Went all through it with no error: any play read, counted
            // or not (never "the first time" where one did).
            let end = bounds.get(last).map_or(f64::INFINITY, |&b| b as f64 / 1e6);
            let clean_before = judged.iter().any(|j| {
                j.end >= end
                    && (first..=last).any(|q| j.reached(q))
                    && (first..=last).all(|q| j.errors(q, floor) == 0)
            });
            Spot {
                first_part: first,
                last_part: last,
                from,
                to,
                first_note,
                rates: (first..=last).map(|q| rates[q].unwrap_or(0.0)).collect(),
                rate: if n == 0 {
                    0.0
                } else {
                    f64::from(e) / f64::from(n)
                },
                clean_before,
            }
        })
        .collect();
    spots.sort_by(|a, b| {
        b.rate
            .total_cmp(&a.rate)
            .then(a.first_part.cmp(&b.first_part))
    });
    spots.truncate(MAX_SPOTS);
    Spots { spots, floor, why }
}

/// Whether part `part` is a trouble part among `counted` (the newest
/// first), its rate `rate`, the player's mean part rate `mean`: reached by
/// at least [`TROUBLE_REACHED`] plays, erred in at least
/// [`TROUBLE_ERRED`] of the last [`TROUBLE_RECENT`] that reached it, at
/// least [`TROUBLE_RATE`] times the mean.
fn is_trouble(
    counted: &[&Judged],
    part: usize,
    floor: Judgement,
    rate: Option<f64>,
    mean: f64,
) -> bool {
    let Some(rate) = rate else { return false };
    let reaching: Vec<&&Judged> = counted.iter().filter(|j| j.reached(part)).collect();
    if reaching.len() < TROUBLE_REACHED {
        return false;
    }
    let erred = reaching
        .iter()
        .take(TROUBLE_RECENT)
        .filter(|j| j.errors(part, floor) > 0)
        .count();
    erred >= TROUBLE_ERRED && rate > 0.0 && rate >= TROUBLE_RATE * mean
}

/// The keys to read for a song and what for ([`Job::of`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Want {
    pub key: BestKey,
    pub plays: Vec<ToRead>,
    pub skill: Option<Skill>,
}

/// What to read and judge for a song's spots, off the frame: the song's
/// chart alone (by its id, else by one of `digests`), then the records of
/// each [`Want`]'s plays; then [`work`].
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub song: String,
    pub digests: Vec<ChartDigest>,
    pub wants: Vec<Want>,
}

impl Job {
    /// What song `song`'s spots need now: each comparable key of its
    /// charts' plays that has at least [`TROUBLE_REACHED`] (fewer have no
    /// spot) and whose spots are not kept for its plays now ([`kept`]),
    /// with its skill from `made` (song select's model, where it made
    /// one). `None`: nothing to make.
    pub fn of(history: &History, song: &str, made: Option<&model::Made>) -> Option<Job> {
        // The song's keys, as its plays list them.
        let mut keys: Vec<BestKey> = Vec::new();
        for (_, s) in history.iter() {
            if s.autoplay || s.chart.song != song {
                continue;
            }
            let again = s.rejudged.as_ref().map(|r| (&r.ruleset, r.worked.as_ref()));
            for (ruleset, worked) in std::iter::once((&s.ruleset, s.worked.as_ref())).chain(again) {
                let Some(w) = worked else { continue };
                let key = BestKey {
                    digest: s.chart.digest,
                    ruleset: ruleset.best_key(),
                    assist: w.assist,
                };
                if !keys.contains(&key) {
                    keys.push(key);
                }
            }
        }
        // Each key's plays ([`plays_of`]'s), in one more pass: by its
        // chart's digest, under any song id.
        let mut found: Vec<Vec<Found>> = keys.iter().map(|_| Vec::new()).collect();
        for (id, s) in history.iter().filter(|(_, s)| !s.autoplay) {
            for (key, f) in keys.iter().zip(&mut found) {
                if s.chart.digest == key.digest
                    && let Some(ruleset) = rules_for(s, key)
                {
                    f.push((s.time, id, ruleset));
                }
            }
        }
        let wants: Vec<Want> = keys
            .into_iter()
            .zip(found)
            .filter_map(|(key, found)| {
                let mut plays = newest(found);
                if plays.len() < TROUBLE_REACHED || is_kept(&key, &plays) {
                    return None;
                }
                judged_before(&key, &mut plays);
                let skill = made.and_then(|m| Skill::of(m, &key));
                Some(Want { key, plays, skill })
            })
            .collect();
        if wants.is_empty() {
            return None;
        }
        let mut digests: Vec<ChartDigest> = wants.iter().map(|w| w.key.digest).collect();
        digests.dedup();
        Some(Job {
            song: song.to_string(),
            digests,
            wants,
        })
    }

    /// Every play's id to read (not judged before for its key), once.
    pub fn ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = Vec::new();
        for w in &self.wants {
            for p in &w.plays {
                if p.judged.is_none() && !ids.contains(&p.id) {
                    ids.push(p.id.clone());
                }
            }
        }
        ids
    }
}

impl Want {
    /// Its spots from `making` (its plays judged).
    fn made(&self, making: Making, song: &Song) -> Made {
        let (spots, judged) = making.finished(song);
        Made {
            key: self.key.clone(),
            ids: self.plays.iter().map(|p| p.id.clone()).collect(),
            spots,
            judged,
        }
    }
}

/// A key's spots as made from its plays (their ids, newest first).
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub key: BestKey,
    pub ids: Vec<String>,
    pub spots: Spots,
    /// Its plays judged, kept with the spots ([`keep`]) so that none is
    /// judged again when they are made again.
    pub judged: Vec<Judged>,
}

/// `job`'s spots from its song `song` (as stored) and the records read
/// (`entries`, any order; a play missing from them is left out, one
/// judged before taken as it was).
pub fn work(job: &Job, song: &Song, entries: &[PlayEntry]) -> Vec<Made> {
    let by_id: HashMap<&str, &PlayEntry> = entries.iter().map(|e| (e.id.as_str(), e)).collect();
    job.wants
        .iter()
        .map(|w| {
            let mut making = Making::new(song, w.key.digest, w.skill);
            for p in &w.plays {
                making.take(song, p, by_id.get(p.id.as_str()).copied());
            }
            w.made(making, song)
        })
        .collect()
}

/// [`work`] a play at a time, its answer the same: the job and its
/// records held between turns, at most one play judged a
/// [`Working::step`] (code review 5, spots M3: the web judged a whole
/// job, up to [`SPOT_PLAYS`] plays of each key, in one task on its page's
/// thread).
#[derive(Debug)]
pub struct Working {
    job: Job,
    entries: HashMap<String, PlayEntry>,
    /// The want being made, and its next play.
    want: usize,
    play: usize,
    making: Option<Making>,
    made: Vec<Made>,
}

impl Working {
    /// `job` to be worked with the records read (`entries`, any order; a
    /// play missing from them is left out).
    pub fn new(job: Job, entries: Vec<PlayEntry>) -> Working {
        Working {
            job,
            entries: entries.into_iter().map(|e| (e.id.clone(), e)).collect(),
            want: 0,
            play: 0,
            making: None,
            made: Vec::new(),
        }
    }

    pub fn job(&self) -> &Job {
        &self.job
    }

    /// One turn on `song` (the job's song, as stored): at most one play
    /// judged again; once none is left, the job's spots.
    pub fn step(&mut self, song: &Song) -> Option<Vec<Made>> {
        loop {
            let Some(w) = self.job.wants.get(self.want) else {
                return Some(std::mem::take(&mut self.made));
            };
            let making = self
                .making
                .get_or_insert_with(|| Making::new(song, w.key.digest, w.skill));
            while let Some(p) = w.plays.get(self.play) {
                self.play += 1;
                if making.take(song, p, self.entries.get(&p.id)) {
                    return None;
                }
            }
            let making = self.making.take().expect("made above");
            self.made.push(w.made(making, song));
            self.want += 1;
            self.play = 0;
        }
    }
}

/// A key's spots kept, with the plays they were made from (their ids)
/// and those plays judged.
type KeptSpots = (Vec<String>, Rc<Spots>, Vec<Judged>);

thread_local! {
    /// The spots made this session, by key.
    static KEPT: RefCell<HashMap<BestKey, KeptSpots>> = RefCell::new(HashMap::new());
}

/// Keeps `made` for the session (this thread's: the one the shell's
/// screens and plays run on).
pub fn keep(made: Made) {
    KEPT.with_borrow_mut(|k| {
        k.insert(made.key, (made.ids, Rc::new(made.spots), made.judged));
    });
}

/// Each of `plays` (of `key`) as judged for its spots kept, where it was
/// under the same rules.
fn judged_before(key: &BestKey, plays: &mut [ToRead]) {
    KEPT.with_borrow(|k| {
        let Some((_, _, judged)) = k.get(key) else {
            return;
        };
        for p in plays {
            p.judged = judged
                .iter()
                .find(|j| j.id == p.id && j.ruleset == p.ruleset)
                .cloned();
        }
    });
}

fn is_kept(key: &BestKey, plays: &[ToRead]) -> bool {
    KEPT.with_borrow(|k| {
        k.get(key).is_some_and(|(ids, ..)| {
            ids.len() == plays.len() && ids.iter().zip(plays).all(|(a, b)| *a == b.id)
        })
    })
}

/// `key`'s spots, where they were made from its plays in `history` now
/// (none where they were not made, or a play was kept since).
pub fn kept(history: &History, key: &BestKey) -> Option<Rc<Spots>> {
    let plays = plays_of(history, key);
    if !is_kept(key, &plays) {
        return None;
    }
    KEPT.with_borrow(|k| k.get(key).map(|(_, s, _)| s.clone()))
}

/// TESTS ONLY: forget every spot kept on this thread.
pub fn forget() {
    KEPT.with_borrow_mut(HashMap::clear);
}

/// When a song's spots are made, for both shells, sans IO (as
/// [`super::Reworker`] is for stale plays): the song song select shows
/// ([`Finder::select`]), again once the history changes
/// ([`Finder::changed`]: a play kept), one [`Job`] at a time; the shell
/// runs it off the frame and answers with [`Finder::done`].
#[derive(Debug, Default)]
pub struct Finder {
    song: Option<String>,
    busy: bool,
    generation: Option<u64>,
    /// A play runs: no job begins ([`Finder::set_playing`]).
    playing: bool,
    /// The song whose last job could not read its chart or records: not
    /// asked again until it is shown again or the history changes
    /// ([`Finder::failed`]).
    failed: Option<String>,
}

impl Finder {
    /// Song select shows `song` (`None`: no song): the job to run now, if
    /// one is needed and none is under way (else it waits for that one's
    /// end).
    pub fn select(&mut self, history: &History, loaded: bool, song: Option<&str>) -> Option<Job> {
        self.song = song.map(str::to_string);
        self.failed = None;
        self.next(history, loaded)
    }

    /// The history is at `generation` (a play kept, one judged again): the
    /// song's spots made again where its plays changed.
    pub fn changed(&mut self, history: &History, loaded: bool, generation: u64) -> Option<Job> {
        if self.generation == Some(generation) {
            return None;
        }
        self.generation = Some(generation);
        self.failed = None;
        self.next(history, loaded)
    }

    /// A job's spots made (kept now), and the next job, if one is needed.
    pub fn done(&mut self, history: &History, loaded: bool, made: Vec<Made>) -> Option<Job> {
        self.busy = false;
        for m in made {
            keep(m);
        }
        self.next(history, loaded)
    }

    /// `job` could not read its chart or its records (desktop's library
    /// still being read, the web's storage away for a moment): nothing
    /// kept for its plays, so that its song is asked again when it is
    /// shown again or the history changes, never at once (code review 5,
    /// spots L5); the next job, if another song's is needed.
    pub fn failed(&mut self, job: &Job, history: &History, loaded: bool) -> Option<Job> {
        self.busy = false;
        self.failed = Some(job.song.clone());
        self.next(history, loaded)
    }

    /// A job is under way.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// A play runs (`true`) or is over: while it runs no job begins
    /// (plan `announcer-revamp`, 2.5: the spots are never made while a
    /// play runs; desktop asks nothing then, the web holds its work: code
    /// review 5, spots M3); over, the job due then, if one is.
    pub fn set_playing(&mut self, history: &History, loaded: bool, playing: bool) -> Option<Job> {
        self.playing = playing;
        self.next(history, loaded)
    }

    /// A play runs ([`Finder::set_playing`]).
    pub fn playing(&self) -> bool {
        self.playing
    }

    fn next(&mut self, history: &History, loaded: bool) -> Option<Job> {
        if self.busy || !loaded || self.playing || self.failed == self.song {
            return None;
        }
        let job = Job::of(history, self.song.as_deref()?, model::kept().as_deref())?;
        self.busy = true;
        Some(job)
    }
}
