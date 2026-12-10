//! What the next letter up would have taken of a DDI play: the one quiet
//! line under its grade on the results (`next-hint-v1`,
//! `docs/plans/ddi-ruleset.md`, "What the next letter takes"). Many kinds
//! of change are weighed, each at the least number of notes that would
//! have had to go differently, and the one with the fewest is shown.
//!
//! Exact under the engine's own arithmetic ([`ddi::grade`]: the percent,
//! `ddi-percent-v1`, the combo part, `ddi-combo-v0`, and the floors): a
//! kind's count `n` is the least such that every play differing from this
//! one by that change in `n` notes reaches the next letter. The changed
//! notes are taken in the way least favorable to the play that the
//! words still allow (a note made "Amazing or better" an Amazing outside
//! Absolute, a miss "made Great" exactly a Great, and where it was a
//! hold's head the hold let go at once, earning nothing, the misses whose
//! combos would join into the shortest runs); that play reaches the letter
//! with `n` and is the witness that `n − 1` does not. Each kind's effect
//! grows with `n` (more points, a nearer floor, a combo part never
//! smaller), so the first `n` that reaches is the least. Whole numbers
//! only: the same on every device, from a play's log as from the play.
//!
//! Where the combo broke is read from the play's [`Course`], which the
//! player keeps as it scores ([`crate::player::Results::course`]); a play
//! judged again from its log keeps the same.

use serde::{Deserialize, Serialize};

use super::ddi::{
    self, ABSOLUTE_DITO, BOO_POINTS, DdiScoreView, GRADES, MINE_POINTS, TAP_POINTS,
    full_combo_points,
};
use super::{Judgement, ScoreView, Tally};

/// The rule's name: the kinds below, each at its least count, the fewest
/// shown, ties broken by [`Change::kinds`] then [`Change::order`].
pub const NEXT_HINT: &str = "next-hint-v1";

/// The most steps the search for the least favorable breaks of a kind
/// may take ([`least_combo`]): a kind that would need more is searched
/// only as far as this allows, and never offered past it (what is shown
/// stays exact; a kind needing more changes than it reaches is left out
/// of the weighing), so that no play's results wait long on it.
pub const SEARCH_WORK: u64 = 1 << 25;

/// What broke the combo at a place in a [`Course`].
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Breaker {
    /// A tap-like note judged below the combo's lowest tier (W4, W5, Miss).
    Tap(Judgement),
    /// A mine (or a battle's shock, under DDI a mine) stepped on.
    Mine,
}

/// A DDI play's combo as it ran, and what each hold let go cost: what
/// the next letter's hint reads beside the tally ([`next_hint`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Course {
    /// The notes judged in combo between breaks, in judged order:
    /// `runs[i]` before `breaks[i]`, the last after the last break. One
    /// more than the breaks.
    pub runs: Vec<u32>,
    pub breaks: Vec<Breaker>,
    /// The hold units each hold or roll let go lost (its units less those
    /// it earned, at least one), in judged order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dropped: Vec<u32>,
    /// The breaks (their places in `breaks`) that were a hold's or a
    /// roll's head missed: the hold neither kept nor let go. A course
    /// kept before it says none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heads: Vec<u32>,
}

impl Default for Course {
    fn default() -> Course {
        Course::new()
    }
}

impl Course {
    /// A course before anything is judged: one empty run.
    pub fn new() -> Course {
        Course {
            runs: vec![0],
            breaks: Vec::new(),
            dropped: Vec::new(),
            heads: Vec::new(),
        }
    }

    /// The combo now: the last run.
    pub fn combo(&self) -> u32 {
        self.runs.last().copied().unwrap_or(0)
    }

    /// A note judged in combo.
    pub fn continued(&mut self) {
        match self.runs.last_mut() {
            Some(run) => *run += 1,
            None => self.runs.push(1),
        }
    }

    /// The combo broken by `by`.
    pub fn broke(&mut self, by: Breaker) {
        if self.runs.is_empty() {
            self.runs.push(0);
        }
        self.breaks.push(by);
        self.runs.push(0);
    }

    /// The combo broken by a Miss on a hold's or a roll's head.
    pub fn broke_on_head(&mut self) {
        self.broke(Breaker::Tap(Judgement::Miss));
        self.heads.push(self.breaks.len() as u32 - 1);
    }

    /// A hold or roll let go, `lost` units short of its whole.
    pub fn let_go(&mut self, lost: u32) {
        self.dropped.push(lost);
    }

    /// The combo part these runs add ([`ddi::combo_points`]): each run's
    /// full combo's.
    pub fn combo_part(&self) -> i64 {
        self.runs.iter().map(|&r| full_combo_points(r)).sum()
    }

    fn breaks_by(&self, by: Breaker) -> u32 {
        self.breaks.iter().filter(|&&b| b == by).count() as u32
    }
}

/// The tier a hint asks for "or better".
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Aim {
    /// W0, Absolute (nothing is better).
    W0,
    W1,
    W2,
}

impl Aim {
    /// The tier a note made this aim is in the counts (W0 is a W1 inside
    /// W0).
    fn tier(self) -> Judgement {
        match self {
            Aim::W0 | Aim::W1 => Judgement::W1,
            Aim::W2 => Judgement::W2,
        }
    }

    /// How many of the play's notes were at this aim or better.
    fn had(self, t: &Tally) -> u32 {
        match self {
            Aim::W0 => t.w0,
            Aim::W1 => t.count(Judgement::W1),
            Aim::W2 => t.count(Judgement::W1) + t.count(Judgement::W2),
        }
    }
}

/// One kind of change that would have reached the next letter, with its
/// least count.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// `more` more notes at `aim` or better (the play had `had`): the
    /// least favorable taken from the tiers just below it, never from a
    /// tier that breaks the combo (more would be another kind).
    Better { aim: Aim, more: u32, had: u32 },
    /// A full combo: each of the `breaks` notes and mines that broke the
    /// combo hit at least Great or not stepped on (a hold whose head was
    /// missed may then be let go).
    FullCombo { breaks: u32 },
    /// A full combo as [`Change::FullCombo`] and `more` more at `aim` (W1
    /// or W2) or better besides (the play had `had`).
    FullComboAnd {
        aim: Aim,
        breaks: u32,
        more: u32,
        had: u32,
    },
    /// `fewer` fewer notes judged `tier` (W4, W5 or Miss), each hit at
    /// least Great instead (the play had `had`; a hold whose head was
    /// missed may then be let go).
    Fewer {
        tier: Judgement,
        fewer: u32,
        had: u32,
    },
    /// `fewer` fewer mines (and shocks) stepped on, of `had`.
    Mines { fewer: u32, had: u32 },
    /// `fewer` fewer holds and rolls let go, of `had`.
    Dropped { fewer: u32, had: u32 },
    /// `fewer` fewer Boos, of `had`.
    Boos { fewer: u32, had: u32 },
    /// Absolute Dito, from SSS: every tap-like note W0 (`taps` were not),
    /// every hold kept (`dropped` were let go), no mine stepped on
    /// (`mines`) and no Boo (`boos`).
    Absolute {
        taps: u32,
        dropped: u32,
        mines: u32,
        boos: u32,
    },
}

impl Change {
    /// The notes (and mines, holds, Boos) that would have gone
    /// differently: what the hints are weighed by.
    pub fn notes(&self) -> u32 {
        match *self {
            Change::Better { more, .. } => more,
            Change::FullCombo { breaks } => breaks,
            Change::FullComboAnd { breaks, more, .. } => breaks + more,
            Change::Fewer { fewer, .. }
            | Change::Mines { fewer, .. }
            | Change::Dropped { fewer, .. }
            | Change::Boos { fewer, .. } => fewer,
            Change::Absolute {
                taps,
                dropped,
                mines,
                boos,
            } => taps + dropped + mines + boos,
        }
    }

    /// The kinds of change it asks for at once: the first tie-break, fewer
    /// first.
    pub fn kinds(&self) -> u32 {
        match *self {
            Change::FullComboAnd { .. } => 2,
            Change::Absolute {
                taps,
                dropped,
                mines,
                boos,
            } => [taps, dropped, mines, boos].iter().filter(|&&n| n > 0).count() as u32,
            _ => 1,
        }
    }

    /// The fixed order, the last tie-break: what a player acts on most
    /// simply first. A mistake left out (a Boo, a hold kept, the combo
    /// kept whole, a mine, a miss, then the lesser breaks) before more
    /// precision; of precision, the lower tier first, since it asks less
    /// of each note; the two together and Absolute Dito last.
    pub fn order(&self) -> u32 {
        match *self {
            Change::Boos { .. } => 0,
            Change::Dropped { .. } => 1,
            Change::FullCombo { .. } => 2,
            Change::Mines { .. } => 3,
            Change::Fewer { tier, .. } => match tier {
                Judgement::Miss => 4,
                Judgement::W5 => 5,
                _ => 6,
            },
            Change::Better { aim, .. } => match aim {
                Aim::W2 => 7,
                Aim::W1 => 8,
                Aim::W0 => 9,
            },
            Change::FullComboAnd { aim, .. } => match aim {
                Aim::W2 => 10,
                _ => 11,
            },
            Change::Absolute { .. } => 12,
        }
    }

    /// `next-hint-v1`'s key: the fewest notes, then the fewest kinds,
    /// then the fixed order.
    pub fn key(&self) -> (u32, u32, u32) {
        (self.notes(), self.kinds(), self.order())
    }
}

/// The next letter up (`grade`, Absolute Dito's full name) and the change
/// that would have reached it.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    pub grade: &'static str,
    pub change: Change,
}

/// What the next letter up would have taken of a cleared DDI play
/// (`view`, `tally`, `course`): of every kind that reaches it, the one
/// with the fewest notes changed (`next-hint-v1`, [`Change::key`]). None
/// for Absolute Dito, without the view's `max` (a view kept before
/// `ddi-percent-v1`), where the course does not agree with the tally and
/// the combo part (a play staged from part-way) or where nothing reaches
/// it. The caller leaves out failed, quit and autoplayed plays.
pub fn next_hint(view: &DdiScoreView, tally: &Tally, course: &Course) -> Option<Hint> {
    weigh(view, tally, course, true)
        .into_iter()
        .min_by_key(|h| h.change.key())
}

/// Every kind that reaches the next letter, each at its own least count
/// (as far as [`SEARCH_WORK`] reaches): what [`next_hint`] chooses from.
pub fn candidates(view: &DdiScoreView, tally: &Tally, course: &Course) -> Vec<Hint> {
    weigh(view, tally, course, false)
}

/// A play as it would have been: its points, combo part and counts.
#[derive(Copy, Clone, Debug)]
struct Trial {
    points: i64,
    combo: i64,
    tally: Tally,
}

impl Trial {
    /// One tap moved from tier `from` to tier `to` (into W0 too where
    /// `w0`), its points with it.
    fn moved(&mut self, from: Judgement, to: Judgement, w0: bool) {
        self.tally.taps[from.index()] -= 1;
        self.tally.taps[to.index()] += 1;
        self.points += TAP_POINTS[to.index()] - TAP_POINTS[from.index()];
        if w0 {
            self.tally.w0 += 1;
        }
    }
}

/// What a trial is graded against.
struct Judging {
    most: i64,
    max: i64,
    /// The play's place: 0 Absolute Dito, 1 SSS, … ([`place`]).
    now: usize,
}

/// A grade's place, best first: Absolute Dito 0, then [`GRADES`] from 1.
fn place(grade: &str) -> usize {
    if grade == ABSOLUTE_DITO {
        return 0;
    }
    GRADES
        .iter()
        .position(|&(name, _)| name == grade)
        .map_or(GRADES.len(), |p| p + 1)
}

impl Judging {
    fn place_of(&self, t: &Trial) -> usize {
        let v = DdiScoreView::of(t.points, self.most, t.tally.w0)
            .with_max(self.max)
            .with_combo(t.combo);
        let sv = ScoreView {
            ddi: Some(v),
            percent: Some(v.fraction()),
            ..ScoreView::default()
        };
        place(ddi::grade(&sv, &t.tally, false))
    }

    fn reaches(&self, t: &Trial) -> bool {
        self.place_of(t) < self.now
    }

    /// The least `k` in `1..=most` such that `base` changed by `step` for
    /// each of `1..=k` reaches the letter.
    fn first(&self, base: &Trial, most: u32, mut step: impl FnMut(&mut Trial, u32)) -> Option<u32> {
        let mut t = *base;
        for k in 1..=most {
            step(&mut t, k);
            if self.reaches(&t) {
                return Some(k);
            }
        }
        None
    }
}

/// Whether the course says what the tally and the view say: one more run
/// than breaks, the breaks by kind the tally's, the notes the tally's, the
/// combo part the view's, a loss for every hold let go. A hint is made
/// only of a course that agrees.
pub fn agrees(view: &DdiScoreView, tally: &Tally, course: &Course) -> bool {
    let continued: u64 = course.runs.iter().map(|&r| u64::from(r)).sum();
    let broke: u64 = [Judgement::W4, Judgement::W5, Judgement::Miss]
        .iter()
        .map(|&j| u64::from(course.breaks_by(Breaker::Tap(j))))
        .sum();
    course.runs.len() == course.breaks.len() + 1
        && course.breaks.iter().all(|b| match b {
            Breaker::Tap(j) => *j > Judgement::W3,
            Breaker::Mine => true,
        })
        && [Judgement::W4, Judgement::W5, Judgement::Miss]
            .iter()
            .all(|&j| course.breaks_by(Breaker::Tap(j)) == tally.count(j))
        && course.breaks_by(Breaker::Mine) == tally.mine_hit
        && continued + broke == u64::from(tally.total_taps())
        && course.combo_part() == view.combo
        && course.dropped.len() == tally.let_go as usize
        && course.dropped.iter().all(|&l| l > 0)
        && course.heads.windows(2).all(|w| w[0] < w[1])
        && course
            .heads
            .iter()
            .all(|&h| course.breaks.get(h as usize) == Some(&Breaker::Tap(Judgement::Miss)))
        && tally.checkpoint_miss == 0
}

/// The least combo part over every way of taking `k` of the breaks
/// `removable` says out of the course, each joining the runs on either
/// side and adding `weight` notes of its own to them, for every `k` from
/// 0 to `most` (fewer where [`SEARCH_WORK`] would be passed): what the
/// least favorable such play keeps. Runs are cut at the breaks kept and
/// each piece adds its full combo's part, so the least is a shortest-path
/// over where the breaks are kept, in whole numbers.
fn least_combo(
    course: &Course,
    removable: impl Fn(Breaker) -> bool,
    weight: u32,
    most: u32,
) -> Vec<i64> {
    const NONE: i64 = i64::MAX;
    let b = course.breaks.len();
    // The longest stretch of breaks that can go in a row: how far one
    // piece reaches.
    let mut stretch = 0usize;
    let mut longest = 0usize;
    for &by in &course.breaks {
        stretch = if removable(by) { stretch + 1 } else { 0 };
        longest = longest.max(stretch);
    }
    let work = |k: usize| (b as u64 + 1) * (k as u64 + 1) * (k.min(longest) as u64 + 1);
    let mut k = most as usize;
    while k > 0 && work(k) > SEARCH_WORK {
        k -= 1;
    }
    let width = k + 1;
    // Rows of the pieces' starts, kept in a ring: a piece from run `s`
    // reaches at most `longest` breaks on.
    let ring = k.min(longest) + 2;
    let mut rows = vec![NONE; ring * width];
    let mut least = vec![NONE; width];
    rows[0] = 0;
    for s in 0..=b {
        let row = (s % ring) * width;
        for j in 0..width {
            let here = rows[row + j];
            if here == NONE {
                continue;
            }
            let mut len = 0u64;
            let mut end = s;
            let mut taken = 0usize;
            loop {
                len += u64::from(course.runs[end]);
                let cost = here
                    + full_combo_points(u32::try_from(len).unwrap_or(u32::MAX));
                let at = j + taken;
                if end == b {
                    least[at] = least[at].min(cost);
                    break;
                }
                let next = ((end + 1) % ring) * width + at;
                rows[next] = rows[next].min(cost);
                if at >= k || !removable(course.breaks[end]) {
                    break;
                }
                taken += 1;
                len += u64::from(weight);
                end += 1;
            }
        }
        rows[row..row + width].fill(NONE);
    }
    // Every count up to the breaks `removable` names is some way of
    // taking them out; the callers ask no more than the course has, which
    // agrees with the tally.
    debug_assert!(least.iter().all(|&l| l != NONE));
    least
}

/// The combo part with the breaks at `gone` (places in the course's
/// breaks) taken out, each joining the runs on either side and adding
/// `weight` notes of its own to them.
fn combo_without(course: &Course, gone: &[usize], weight: u32) -> i64 {
    let (mut part, mut run) = (0i64, 0u64);
    for (i, &len) in course.runs.iter().enumerate() {
        run += u64::from(len);
        if i == course.breaks.len() {
            break;
        }
        if gone.contains(&i) {
            run += u64::from(weight);
        } else {
            part += full_combo_points(u32::try_from(run).unwrap_or(u32::MAX));
            run = 0;
        }
    }
    part + full_combo_points(u32::try_from(run).unwrap_or(u32::MAX))
}

/// The most Misses a play may have for the floors to matter to fewer of
/// them: each Miss is 6 of the [`ddi::distance`], each made a Great 3, so
/// `m` Misses with any of them made Great leave at least `3m`, and past
/// two that is 9, where the floor is D whatever else the play did. Up to
/// it, fewer Misses is weighed by every way of choosing them (a missed
/// hold head made Great letting its hold go, 6 more, against a plain
/// Miss's shorter runs); past it by the percent alone.
const FLOOR_MISSES: usize = 2;

fn weigh(view: &DdiScoreView, tally: &Tally, course: &Course, bounded: bool) -> Vec<Hint> {
    let mut out = Vec::new();
    if view.max <= 0 || view.most <= 0 || !agrees(view, tally, course) {
        return out;
    }
    let base = Trial {
        points: view.points,
        combo: view.combo,
        tally: *tally,
    };
    let mut judging = Judging {
        most: view.most,
        max: view.max,
        now: usize::MAX,
    };
    judging.now = judging.place_of(&base);
    if judging.now == 0 {
        return out;
    }
    let j = &judging;
    let grade = if j.now == 1 {
        ABSOLUTE_DITO
    } else {
        GRADES[j.now - 2].0
    };
    let hint = |change: Change| Hint { grade, change };
    let count = |t: &Tally, of: Judgement| t.count(of);
    // From SSS only Absolute Dito is above: every note W0 and nothing
    // lost.
    if j.now == 1 {
        let change = Change::Absolute {
            taps: tally.total_taps() - tally.w0,
            dropped: tally.let_go,
            mines: tally.mine_hit,
            boos: tally.boo,
        };
        let mut t = base;
        t.tally.taps = [tally.total_taps(), 0, 0, 0, 0, 0];
        t.tally.w0 = tally.total_taps();
        t.tally.let_go = 0;
        t.tally.mine_hit = 0;
        t.tally.boo = 0;
        if change.notes() > 0 && j.reaches(&t) {
            out.push(hint(change));
        }
        return out;
    }

    // More at a tier or better, from the tiers just below it that keep the
    // combo: the least favorable the nearest first (a W2 made W1 gains
    // less than a W3, and is a lesser step toward the floors).
    let better = |from: &Trial, aim: Aim| -> Option<u32> {
        let mut sources = Vec::new();
        if aim == Aim::W0 {
            sources.push((Judgement::W1, count(&from.tally, Judgement::W1) - from.tally.w0));
        }
        for tier in [Judgement::W2, Judgement::W3] {
            if tier > aim.tier() {
                sources.push((tier, count(&from.tally, tier)));
            }
        }
        let pool: u32 = sources.iter().map(|s| s.1).sum();
        j.first(from, pool, |t, _| {
            let Some(&(tier, _)) = sources.iter().find(|&&(tier, n)| {
                let left = if tier == Judgement::W1 {
                    count(&t.tally, tier) - t.tally.w0
                } else {
                    count(&t.tally, tier)
                };
                n > 0 && left > 0
            }) else {
                return;
            };
            if tier == Judgement::W1 {
                t.tally.w0 += 1;
            } else {
                t.moved(tier, aim.tier(), aim == Aim::W0);
            }
        })
    };
    for aim in [Aim::W2, Aim::W1, Aim::W0] {
        if let Some(more) = better(&base, aim) {
            out.push(hint(Change::Better {
                aim,
                more,
                had: aim.had(tally),
            }));
        }
    }

    // A full combo: every tap that broke it a Great, every mine left.
    let breaks = [Judgement::W4, Judgement::W5, Judgement::Miss]
        .iter()
        .map(|&b| count(tally, b))
        .sum::<u32>()
        + tally.mine_hit;
    if breaks > 0 {
        let mut whole = base;
        for tier in [Judgement::W4, Judgement::W5, Judgement::Miss] {
            for _ in 0..count(tally, tier) {
                whole.moved(tier, Judgement::W3, false);
            }
        }
        whole.points -= MINE_POINTS * i64::from(tally.mine_hit);
        whole.tally.mine_hit = 0;
        // A hold whose head was missed let go at once: nothing earned,
        // a hold dropped to the floors.
        whole.tally.let_go += course.heads.len() as u32;
        whole.combo = full_combo_points(tally.total_taps());
        if j.reaches(&whole) {
            out.push(hint(Change::FullCombo { breaks }));
        } else {
            for aim in [Aim::W2, Aim::W1] {
                if let Some(more) = better(&whole, aim) {
                    out.push(hint(Change::FullComboAnd {
                        aim,
                        breaks,
                        more,
                        had: aim.had(tally),
                    }));
                }
            }
        }
    }

    // Fewer Boos: each one 5 points and a floor's 6.
    if let Some(fewer) = j.first(&base, tally.boo, |t, _| {
        t.tally.boo -= 1;
        t.points -= BOO_POINTS;
    }) {
        out.push(hint(Change::Boos {
            fewer,
            had: tally.boo,
        }));
    }

    // Fewer holds let go: the least favorable those that lost the fewest
    // units.
    let mut lost = course.dropped.clone();
    lost.sort_unstable();
    if let Some(fewer) = j.first(&base, tally.let_go, |t, k| {
        t.tally.let_go -= 1;
        t.tally.held += 1;
        t.tally.hold_units += lost[k as usize - 1];
        t.points += ddi::UNIT_POINTS * i64::from(lost[k as usize - 1]);
    }) {
        out.push(hint(Change::Dropped {
            fewer,
            had: tally.let_go,
        }));
    }

    // The kinds whose least favorable play depends on where the combo
    // broke, searched no further than the fewest found so far needs
    // (`next_hint` keeps the fewest; a tie still counts).
    let bound = |out: &[Hint]| {
        if bounded {
            out.iter().map(|h| h.change.notes()).min().unwrap_or(u32::MAX)
        } else {
            u32::MAX
        }
    };
    let heads = course.heads.len() as u32;
    for tier in [Judgement::Miss, Judgement::W5, Judgement::W4] {
        let had = count(tally, tier);
        let most = had.min(bound(&out));
        if most == 0 {
            continue;
        }
        // The Miss breaks, for every way of choosing them below: as many
        // as the tally's Misses (`agrees`), the guard on what is
        // enumerated all the same (round R4).
        let at: Vec<usize> = if tier == Judgement::Miss {
            (0..course.breaks.len())
                .filter(|&i| course.breaks[i] == Breaker::Tap(Judgement::Miss))
                .collect()
        } else {
            Vec::new()
        };
        let fewer = if tier == Judgement::Miss
            && heads > 0
            && had as usize <= FLOOR_MISSES
            && at.len() <= FLOOR_MISSES
        {
            // Every way of choosing them: each Miss made a Great, a
            // hold's head's hold let go at once.
            (1..=most).find(|&k| {
                (0u32..1 << at.len()).filter(|m| m.count_ones() == k).all(|mask| {
                    let gone: Vec<usize> =
                        (0..at.len()).filter(|i| mask & (1 << i) != 0).map(|i| at[i]).collect();
                    let mut t = base;
                    for &g in &gone {
                        t.moved(tier, Judgement::W3, false);
                        t.tally.let_go += u32::from(course.heads.contains(&(g as u32)));
                    }
                    t.combo = combo_without(course, &gone, 1);
                    j.reaches(&t)
                })
            })
        } else {
            // Past the floors (or no hold's head among them): the shortest
            // runs, the holds let go (which the floors alone would read).
            let least = least_combo(course, |b| b == Breaker::Tap(tier), 1, most);
            let reach = (least.len() - 1) as u32;
            let on_heads = if tier == Judgement::Miss { heads } else { 0 };
            j.first(&base, reach, |t, k| {
                t.moved(tier, Judgement::W3, false);
                t.tally.let_go += u32::from(k <= on_heads);
                t.combo = least[k as usize];
            })
        };
        if let Some(fewer) = fewer {
            out.push(hint(Change::Fewer { tier, fewer, had }));
        }
    }
    let most = tally.mine_hit.min(bound(&out));
    if most > 0 {
        let least = least_combo(course, |b| b == Breaker::Mine, 0, most);
        let reach = (least.len() - 1) as u32;
        if let Some(fewer) = j.first(&base, reach, |t, k| {
            t.tally.mine_hit -= 1;
            t.points -= MINE_POINTS;
            t.combo = least[k as usize];
        }) {
            out.push(hint(Change::Mines {
                fewer,
                had: tally.mine_hit,
            }));
        }
    }
    out
}

#[cfg(test)]
mod tests;
