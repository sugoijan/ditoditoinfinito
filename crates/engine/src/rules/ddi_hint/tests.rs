//! `next-hint-v1` against made-up plays: each kind where it is the
//! smallest step and where it is not, and over many plays every hint
//! held to every way its words allow (all reach the letter with its
//! count; one with a change fewer does not), with a play's combo judged
//! note by note rather than by the search.

use super::*;
use crate::rules::ddi::{UNIT_POINTS, combo_points};

/// One thing a made-up play judged, in order.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Ev {
    /// A tap-like note: 0 a W0, 1 a W1 outside W0, 2 to 5 W2 to W5, 6 a
    /// Miss.
    Tap(u8),
    /// `n` W0s in a row: what no kind changes.
    Fill(u32),
    /// `n` notes of tier `from` (W1 outside W0 to W3: none breaks the
    /// combo, so where they are does not matter), `to[i]` of them made
    /// tier `i` (W0 to W2) instead.
    Mix { from: u8, n: u32, to: [u32; 3] },
    Mine,
    /// A hold let go, with the units it earned and those it lost.
    Drop { earned: u32, lost: u32 },
    /// A hold kept, its units.
    Held(u32),
    Boo,
    /// A Miss on the head of a hold of `units`: the hold neither kept nor
    /// let go, its units never earned.
    HeadMiss(u32),
    /// A hold's head hit `tier` (W0 to W3), the hold then kept (`earned`
    /// its `units`) or let go having earned `earned`.
    Head { tier: u8, units: u32, earned: u32 },
}

const W0: u8 = 0;
const W1: u8 = 1;
const W2: u8 = 2;
const W3: u8 = 3;
const W4: u8 = 4;
const W5: u8 = 5;
const MISS: u8 = 6;

/// An event left out of a play (a mine not stepped on, a Boo not
/// pressed): a hold kept of no units, which no grade reads.
const GONE: Ev = Ev::Held(0);

fn judgement(t: u8) -> Judgement {
    Judgement::from_index(usize::from(t.max(1) - 1)).unwrap()
}

/// What the engine would make of a play: its view, tally and course,
/// the combo part summed note by note.
fn judged(evs: &[Ev]) -> (DdiScoreView, Tally, Course) {
    let mut t = Tally::default();
    let mut course = Course::new();
    let (mut points, mut units, mut combo, mut part) = (0i64, 0i64, 0u32, 0i64);
    let tap = |tier: u8, n: u32, t: &mut Tally, points: &mut i64| {
        let j = judgement(tier);
        t.taps[j.index()] += n;
        if tier == W0 {
            t.w0 += n;
        }
        *points += TAP_POINTS[j.index()] * i64::from(n);
    };
    let kept = |n: u32, combo: &mut u32, part: &mut i64, course: &mut Course| {
        for _ in 0..n {
            *combo += 1;
            *part += combo_points(*combo);
            course.continued();
        }
    };
    for &e in evs {
        match e {
            Ev::Tap(tier) => {
                tap(tier, 1, &mut t, &mut points);
                if tier <= W3 {
                    kept(1, &mut combo, &mut part, &mut course);
                } else {
                    combo = 0;
                    course.broke(Breaker::Tap(judgement(tier)));
                }
            }
            Ev::Fill(n) => {
                tap(W0, n, &mut t, &mut points);
                kept(n, &mut combo, &mut part, &mut course);
            }
            Ev::Mix { from, n, to } => {
                assert!(from <= W3 && to.iter().sum::<u32>() <= n);
                tap(from, n - to.iter().sum::<u32>(), &mut t, &mut points);
                for (i, &k) in to.iter().enumerate() {
                    tap(i as u8, k, &mut t, &mut points);
                }
                kept(n, &mut combo, &mut part, &mut course);
            }
            Ev::Mine => {
                t.mine_hit += 1;
                points += MINE_POINTS;
                combo = 0;
                course.broke(Breaker::Mine);
            }
            Ev::Drop { earned, lost } => {
                t.let_go += 1;
                t.hold_units += earned;
                points += UNIT_POINTS * i64::from(earned);
                units += i64::from(earned + lost);
                course.let_go(lost);
            }
            Ev::Held(u) => {
                t.held += 1;
                t.hold_units += u;
                points += UNIT_POINTS * i64::from(u);
                units += i64::from(u);
            }
            Ev::Boo => {
                t.boo += 1;
                points += BOO_POINTS;
            }
            Ev::HeadMiss(u) => {
                tap(MISS, 1, &mut t, &mut points);
                combo = 0;
                course.broke_on_head();
                units += i64::from(u);
            }
            Ev::Head { tier, units: u, earned } => {
                assert!(tier <= W3 && earned <= u);
                tap(tier, 1, &mut t, &mut points);
                kept(1, &mut combo, &mut part, &mut course);
                t.hold_units += earned;
                points += UNIT_POINTS * i64::from(earned);
                units += i64::from(u);
                if earned == u {
                    t.held += 1;
                } else {
                    t.let_go += 1;
                    course.let_go(u - earned);
                }
            }
        }
    }
    let taps = t.total_taps();
    let view = DdiScoreView::of(points, 50 * i64::from(taps) + 50 * units, t.w0)
        .with_max(full_combo_points(taps))
        .with_combo(part);
    assert_eq!(course.combo_part(), part);
    (view, t, course)
}

/// A play's place ([`place`]): 0 Absolute Dito, 1 SSS, …
fn placed(evs: &[Ev]) -> usize {
    let (v, t, _) = judged(evs);
    let sv = ScoreView {
        ddi: Some(v),
        percent: Some(v.fraction()),
        ..ScoreView::default()
    };
    place(ddi::grade(&sv, &t, false))
}

fn hint_of(evs: &[Ev]) -> Option<Hint> {
    let (v, t, c) = judged(evs);
    next_hint(&v, &t, &c)
}

fn all_of(evs: &[Ev]) -> Vec<Hint> {
    let (v, t, c) = judged(evs);
    candidates(&v, &t, &c)
}

fn taps(tiers: &[(u8, usize)]) -> Vec<Ev> {
    tiers
        .iter()
        .flat_map(|&(t, n)| std::iter::repeat_n(Ev::Tap(t), n))
        .collect()
}

/// The outcomes a kind's words allow each event.
type Options = Vec<Vec<Ev>>;

/// Every combination of each event's outcomes, handed to `each`.
fn ways(options: &Options, each: &mut dyn FnMut(&[Ev])) {
    let mut at = vec![0usize; options.len()];
    let mut play: Vec<Ev> = options.iter().map(|o| o[0]).collect();
    loop {
        each(&play);
        let mut i = 0;
        loop {
            if i == options.len() {
                return;
            }
            at[i] += 1;
            if at[i] < options[i].len() {
                play[i] = options[i][at[i]];
                break;
            }
            at[i] = 0;
            play[i] = options[i][0];
            i += 1;
        }
    }
}

/// How many changes a play counts as one of a kind (None: not one).
type Counted = Box<dyn Fn(&[Ev]) -> Option<u32>>;

/// A kind of change as its words allow it: each event's outcomes, how
/// many changes a play of them counts (None: not one of the kind), and
/// how far the kind is weighed.
struct Kind {
    options: Options,
    counted: Counted,
    domain: u32,
}

/// The changes a play counts against `orig`: each event changed, a
/// mix's notes moved.
fn changes(orig: &[Ev], p: &[Ev]) -> u32 {
    orig.iter()
        .zip(p)
        .map(|(a, b)| match (a, b) {
            (Ev::Mix { .. }, Ev::Mix { to, .. }) => to.iter().sum(),
            (a, b) => u32::from(a != b),
        })
        .sum()
}

/// A missed hold head hit at least Great: each tier W0 to W3, the hold
/// then kept or let go having earned any of its units; the least
/// favorable last (a Great, let go at once).
fn head_hit(units: u32) -> Vec<Ev> {
    (W0..=W3)
        .flat_map(|tier| (0..=units).rev().map(move |earned| Ev::Head { tier, units, earned }))
        .collect()
}

/// A tap of tier `t` and a mix of notes from `from` made `aim` (a tier,
/// W0 to W2) or better, any number of them.
fn improved(e: Ev, aim: u8) -> Vec<Ev> {
    match e {
        Ev::Tap(t) if t > aim => std::iter::once(e).chain((0..=aim).map(Ev::Tap)).collect(),
        Ev::Head { tier, units, earned } if tier > aim => std::iter::once(e)
            .chain((0..=aim).map(|tier| Ev::Head { tier, units, earned }))
            .collect(),
        Ev::Mix { from, n, .. } if from > aim => {
            let mut out = Vec::new();
            for a in 0..=n {
                for b in 0..=(if aim >= W1 { n - a } else { 0 }) {
                    for c in 0..=(if aim >= W2 { n - a - b } else { 0 }) {
                        out.push(Ev::Mix { from, n, to: [a, b, c] });
                    }
                }
            }
            out
        }
        _ => vec![e],
    }
}

fn aim_tier(aim: Aim) -> u8 {
    match aim {
        Aim::W0 => W0,
        Aim::W1 => W1,
        Aim::W2 => W2,
    }
}

/// The notes of a play below `aim` that keep the combo.
fn kept_below(evs: &[Ev], aim: u8) -> u32 {
    evs.iter()
        .map(|e| match *e {
            Ev::Tap(t) if t > aim && t <= W3 => 1,
            Ev::Mix { from, n, .. } if from > aim => n,
            _ => 0,
        })
        .sum()
}

/// "`m` more at `aim` or better": any note below it (one that broke the
/// combo too) made `aim` or better, the rest as played. Weighed only as
/// far as the notes below it that keep the combo reach.
fn better_kind(evs: &[Ev], aim: Aim) -> Kind {
    let a = aim_tier(aim);
    let orig = evs.to_vec();
    Kind {
        options: evs.iter().map(|&e| improved(e, a)).collect(),
        counted: Box::new(move |p| Some(changes(&orig, p))),
        domain: kept_below(evs, a),
    }
}

/// "`m` fewer `tier`, each hit at least Great".
fn fewer_kind(evs: &[Ev], tier: u8) -> Kind {
    let orig = evs.to_vec();
    Kind {
        options: evs
            .iter()
            .map(|&e| match e {
                Ev::Tap(t) if t == tier => std::iter::once(e).chain((0..=W3).map(Ev::Tap)).collect(),
                Ev::HeadMiss(u) if tier == MISS => std::iter::once(e).chain(head_hit(u)).collect(),
                _ => vec![e],
            })
            .collect(),
        counted: Box::new(move |p| Some(changes(&orig, p))),
        domain: evs
            .iter()
            .filter(|&&e| e == Ev::Tap(tier) || (tier == MISS && matches!(e, Ev::HeadMiss(_))))
            .count() as u32,
    }
}

/// Mines left, holds kept or Boos left out: `pick` says which events and
/// what they become.
fn left_kind(evs: &[Ev], pick: fn(Ev) -> Option<Ev>) -> Kind {
    let orig = evs.to_vec();
    Kind {
        options: evs
            .iter()
            .map(|&e| match pick(e) {
                Some(other) => vec![e, other],
                None => vec![e],
            })
            .collect(),
        counted: Box::new(move |p| Some(changes(&orig, p))),
        domain: evs.iter().filter(|&&e| pick(e).is_some()).count() as u32,
    }
}

fn mine_left(e: Ev) -> Option<Ev> {
    (e == Ev::Mine).then_some(GONE)
}

fn boo_left(e: Ev) -> Option<Ev> {
    (e == Ev::Boo).then_some(GONE)
}

fn hold_kept(e: Ev) -> Option<Ev> {
    match e {
        Ev::Drop { earned, lost } => Some(Ev::Held(earned + lost)),
        _ => None,
    }
}

/// A break hit at least Great, a mine left: what a full combo asks of
/// each.
fn whole(e: Ev) -> Option<Vec<Ev>> {
    match e {
        Ev::Tap(t) if t >= W4 => Some((0..=W3).map(Ev::Tap).collect()),
        Ev::HeadMiss(u) => Some(head_hit(u)),
        Ev::Mine => Some(vec![GONE]),
        _ => None,
    }
}

/// "A full combo": every break hit at least Great, every mine left.
fn full_combo_kind(evs: &[Ev]) -> Kind {
    Kind {
        options: evs.iter().map(|&e| whole(e).unwrap_or(vec![e])).collect(),
        counted: Box::new(|_| Some(0)),
        domain: 0,
    }
}

/// "A full combo and `m` more at `aim` or better".
fn full_combo_and_kind(evs: &[Ev], aim: Aim) -> Kind {
    let a = aim_tier(aim);
    let at_aim = move |p: &[Ev]| -> u32 {
        p.iter()
            .map(|e| match *e {
                Ev::Tap(t) | Ev::Head { tier: t, .. } if t <= a => 1,
                Ev::Fill(n) => n,
                Ev::Mix { from, n, to } => {
                    let moved: u32 = to.iter().take(usize::from(a) + 1).sum();
                    moved + if from <= a { n - to.iter().sum::<u32>() } else { 0 }
                }
                _ => 0,
            })
            .sum()
    };
    let had = at_aim(evs);
    Kind {
        options: evs
            .iter()
            .map(|&e| {
                whole(e).map_or_else(|| improved(e, a), |w| {
                    w.into_iter().flat_map(|e| improved(e, a)).collect()
                })
            })
            .collect(),
        counted: Box::new(move |p| at_aim(p).checked_sub(had)),
        domain: evs
            .iter()
            .map(|e| match *e {
                Ev::Tap(t) | Ev::Head { tier: t, .. } if t > a => 1,
                Ev::HeadMiss(_) => 1,
                Ev::Mix { from, n, .. } if from > a => n,
                _ => 0,
            })
            .sum(),
    }
}

/// For each count of changes, whether some play of the kind counts it
/// and whether every such play reaches a place better than `now`.
fn reach_by_count(kind: &Kind, now: usize) -> Vec<(bool, bool)> {
    let mut by = Vec::<(bool, bool)>::new();
    ways(&kind.options, &mut |p| {
        let Some(m) = (kind.counted)(p) else {
            return;
        };
        let m = m as usize;
        if by.len() <= m {
            by.resize(m + 1, (false, true));
        }
        by[m].0 = true;
        by[m].1 &= placed(p) < now;
    });
    by
}

/// The least count of `kind` within its domain at which every play its
/// words allow reaches the next letter (with one fewer, some then does
/// not: it is the least).
fn least(kind: &Kind, now: usize) -> Option<u32> {
    let by = reach_by_count(kind, now);
    (1..=kind.domain).find(|&m| by.get(m as usize).is_some_and(|&(some, all)| some && all))
}

/// Every hint the search gives for `evs` held to its words, and every
/// kind it leaves out held to reach nothing within its domain.
fn check(evs: &[Ev]) {
    let now = placed(evs);
    let all = all_of(evs);
    let shown = hint_of(evs);
    if now == 0 {
        assert!(all.is_empty() && shown.is_none(), "{evs:?}");
        return;
    }
    let found = |want: &dyn Fn(&Change) -> bool| all.iter().find(|h| want(&h.change)).copied();
    // From SSS, Absolute Dito alone.
    if now == 1 {
        assert_eq!(all.len(), 1, "{evs:?}: {all:?}");
        let Change::Absolute { taps, .. } = all[0].change else {
            panic!("{all:?}");
        };
        assert_eq!(all[0].grade, ABSOLUTE_DITO);
        let (_, t, _) = judged(evs);
        assert_eq!(taps, t.total_taps() - t.w0);
        assert_eq!(shown, Some(all[0]));
        return;
    }
    for aim in [Aim::W0, Aim::W1, Aim::W2] {
        let got = found(&|c| matches!(c, Change::Better { aim: a, .. } if *a == aim));
        let want = least(&better_kind(evs, aim), now);
        assert_eq!(got.map(|h| h.change.notes()), want, "better {aim:?} {evs:?}");
    }
    for tier in [W4, W5, MISS] {
        let j = judgement(tier);
        let got = found(&|c| matches!(c, Change::Fewer { tier: t, .. } if *t == j));
        let want = least(&fewer_kind(evs, tier), now);
        assert_eq!(got.map(|h| h.change.notes()), want, "fewer {tier} {evs:?}");
    }
    type Left = (fn(Ev) -> Option<Ev>, fn(&Change) -> bool);
    let lefts: [Left; 3] = [
        (mine_left, |c| matches!(c, Change::Mines { .. })),
        (hold_kept, |c| matches!(c, Change::Dropped { .. })),
        (boo_left, |c| matches!(c, Change::Boos { .. })),
    ];
    for (pick, is) in lefts {
        let got = found(&|c| is(c));
        let want = least(&left_kind(evs, pick), now);
        assert_eq!(got.map(|h| h.change.notes()), want, "{evs:?}");
    }
    let breaks = evs
        .iter()
        .filter(|e| matches!(e, Ev::Tap(t) if *t >= W4) || matches!(e, Ev::Mine | Ev::HeadMiss(_)))
        .count() as u32;
    let fc = found(&|c| matches!(c, Change::FullCombo { .. }));
    if breaks > 0 {
        let every = reach_by_count(&full_combo_kind(evs), now)[0].1;
        // Every way reaches exactly where the least favorable does.
        let least_favorable: Vec<Ev> = evs
            .iter()
            .map(|&e| whole(e).map_or(e, |w| *w.last().unwrap()))
            .collect();
        assert_eq!(every, placed(&least_favorable) < now, "{evs:?}");
        assert_eq!(fc.map(|h| h.change), every.then_some(Change::FullCombo { breaks }), "{evs:?}");
        for aim in [Aim::W2, Aim::W1] {
            let got = found(&|c| matches!(c, Change::FullComboAnd { aim: a, .. } if *a == aim));
            let want = if every {
                None
            } else {
                least(&full_combo_and_kind(evs, aim), now)
            };
            assert_eq!(
                got.map(|h| h.change.notes() - breaks),
                want,
                "full combo and {aim:?} {evs:?}"
            );
        }
    } else {
        assert_eq!(fc, None);
        assert!(!all.iter().any(|h| matches!(h.change, Change::FullComboAnd { .. })));
    }
    // The one shown: the least key of them all, the next letter up.
    assert_eq!(shown, all.iter().min_by_key(|h| h.change.key()).copied(), "{evs:?}");
    if let Some(h) = shown {
        assert_eq!(h.grade, GRADES[now - 2].0, "{evs:?}");
        assert!(all.iter().all(|o| o.change.notes() >= h.change.notes()));
    }
}

/// A small, seeded generator (splitmix64).
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

/// A made-up play: W0s around a few of each other kind at random places,
/// short enough for the floors to matter, or long with a block of
/// Glorious or Great for the percent to.
fn made_up(r: &mut Rng) -> Vec<Ev> {
    let long = r.below(2) == 0;
    let mut evs: Vec<Ev> = if long {
        (0..2 + r.below(4)).map(|_| Ev::Fill(10 + r.below(90) as u32)).collect()
    } else {
        (0..1 + r.below(4)).map(|_| Ev::Fill(r.below(5) as u32)).collect()
    };
    let mut put = |r: &mut Rng, e: Ev, most: u64| {
        for _ in 0..r.below(most + 1) {
            let at = r.below(evs.len() as u64 + 1) as usize;
            evs.insert(at, e);
        }
    };
    if long && r.below(3) > 0 {
        let from = if r.below(2) == 0 { W2 } else { W3 };
        let n = if from == W2 { 5 + r.below(50) } else { 3 + r.below(15) } as u32;
        put(r, Ev::Mix { from, n, to: [0; 3] }, 1);
    }
    // At most a few explicit notes below W0, so that every way can be
    // tried.
    let mut left = 5;
    for tier in [W1, W2, W3, W4, W5, MISS] {
        if left > 0 && r.below(3) == 0 {
            let n = 1 + r.below(2.min(left));
            put(r, Ev::Tap(tier), n);
            left -= n;
        }
    }
    if r.below(3) == 0 {
        put(r, Ev::Mine, 2);
    }
    if r.below(3) == 0 {
        let lost = 1 + r.below(3) as u32;
        let earned = r.below(3) as u32;
        put(r, Ev::Drop { earned, lost }, 1);
        put(r, Ev::Drop { earned: 0, lost: 1 }, 1);
    }
    if r.below(3) == 0 {
        let units = 1 + r.below(3) as u32;
        put(r, Ev::Held(units), 2);
    }
    if r.below(4) == 0 {
        put(r, Ev::Boo, 2);
    }
    // A Miss on a hold's head: made Great, the hold may then be let go.
    if left > 0 && r.below(3) == 0 {
        let units = 1 + r.below(2) as u32;
        put(r, Ev::HeadMiss(units), 1);
    }
    if !evs.iter().any(|e| matches!(e, Ev::Tap(_) | Ev::Mix { .. }) || matches!(e, Ev::Fill(n) if *n > 0)) {
        evs.push(Ev::Tap(W1));
    }
    evs
}

/// Over many made-up plays, every hint and every kind left out held to
/// every way its words allow, the combo judged note by note.
#[test]
fn every_hint_is_true_and_the_least_over_made_up_plays() {
    let mut r = Rng(0x00dd_1417);
    let mut shown = [0usize; 13];
    let mut weighed = [0usize; 13];
    let mut none = 0;
    for _ in 0..400 {
        let evs = made_up(&mut r);
        check(&evs);
        for h in all_of(&evs) {
            weighed[h.change.order() as usize] += 1;
        }
        match hint_of(&evs) {
            Some(h) => shown[h.change.order() as usize] += 1,
            None => none += 1,
        }
    }
    // Every kind is weighed in some play, most are shown: a check on the
    // generator.
    assert!(weighed.iter().all(|&n| n > 0), "{weighed:?}");
    let kinds = shown.iter().filter(|&&n| n > 0).count();
    assert!(kinds >= 7, "{shown:?} {none}");
}

/// The least combo part kept with `k` breaks taken out, against every
/// way of taking them out.
#[test]
fn the_least_combo_is_every_ways_least() {
    let mut r = Rng(7);
    for _ in 0..300 {
        let b = r.below(9) as usize;
        let mut course = Course::new();
        for _ in 0..b {
            for _ in 0..r.below(130) {
                course.continued();
            }
            course.broke(if r.below(3) == 0 {
                Breaker::Mine
            } else {
                Breaker::Tap(Judgement::Miss)
            });
        }
        for _ in 0..r.below(130) {
            course.continued();
        }
        for (pick, weight) in [(Breaker::Mine, 0u32), (Breaker::Tap(Judgement::Miss), 1)] {
            let at: Vec<usize> = (0..b).filter(|&i| course.breaks[i] == pick).collect();
            let got = least_combo(&course, |x| x == pick, weight, at.len() as u32);
            assert_eq!(got.len(), at.len() + 1);
            let mut want = vec![i64::MAX; at.len() + 1];
            for mask in 0u32..(1 << at.len()) {
                let gone: Vec<usize> = (0..at.len()).filter(|i| mask & (1 << i) != 0).map(|i| at[i]).collect();
                let (mut part, mut run) = (0i64, 0u64);
                for (i, &len) in course.runs.iter().enumerate() {
                    run += u64::from(len);
                    if i == b {
                        break;
                    }
                    if gone.contains(&i) {
                        run += u64::from(weight);
                    } else {
                        part += full_combo_points(run as u32);
                        run = 0;
                    }
                }
                part += full_combo_points(run as u32);
                let k = gone.len();
                want[k] = want[k].min(part);
            }
            assert_eq!(got, want, "{course:?}");
        }
    }
}

/// A long course where the search would pass its work: searched only as
/// far as it allows, and quickly.
#[test]
fn a_long_search_stops_at_its_work() {
    let mut course = Course::new();
    for _ in 0..3_000 {
        course.continued();
        course.broke(Breaker::Tap(Judgement::W4));
    }
    let least = least_combo(&course, |b| b == Breaker::Tap(Judgement::W4), 1, 3_000);
    assert!(least.len() > 1 && least.len() < 3_001, "{}", least.len());
    let k = least.len() as u64 - 1;
    assert!(3_001 * (k + 1) * (k + 1) <= SEARCH_WORK);
    // Taking none keeps every run of one.
    assert_eq!(least[0], 3_000 * full_combo_points(1));
}

// The kinds one by one: where each is the smallest step, and where it
// is not. Blocks of notes that keep the combo are mixes, so that every
// way of them can be tried.

fn mix(from: u8, n: u32) -> Ev {
    Ev::Mix { from, n, to: [0; 3] }
}

fn drop(earned: u32, lost: u32) -> Ev {
    Ev::Drop { earned, lost }
}

/// Where each kind is the smallest step: the play, the letter and the
/// change shown; every one also held to every way its words allow.
#[test]
fn each_kind_where_it_is_the_smallest_step() {
    use Ev::{Boo, Fill, Held, Mine, Tap};
    let cases: Vec<(Vec<Ev>, &str, Change)> = vec![
        // A Boo among 120 notes, a Too late too: the Boo alone holds SSS
        // back.
        (
            vec![Held(1), Fill(116), Tap(W5), Held(1), Boo],
            "SSS",
            Change::Boos { fewer: 1, had: 1 },
        ),
        (
            vec![Fill(15), drop(0, 1), Fill(83), drop(0, 1), Fill(16)],
            "SSS",
            Change::Dropped { fewer: 1, had: 2 },
        ),
        // A Too late in the middle of 120: its break costs more than its
        // points.
        (
            vec![Tap(W1), Fill(51), Tap(W5), Fill(67)],
            "SS",
            Change::FullCombo { breaks: 1 },
        ),
        (
            vec![Fill(88), Mine, Mine, Fill(30)],
            "SS",
            Change::Mines { fewer: 1, had: 2 },
        ),
        (
            vec![Tap(W4), Fill(49), Tap(MISS), Fill(52), Tap(W1), drop(0, 1), drop(0, 3), mix(W2, 10)],
            "S",
            Change::Fewer {
                tier: Judgement::Miss,
                fewer: 1,
                had: 1,
            },
        ),
        (
            vec![Fill(39), Tap(W5), Fill(81), Mine, drop(0, 1)],
            "SS",
            Change::Fewer {
                tier: Judgement::W5,
                fewer: 1,
                had: 1,
            },
        ),
        (
            vec![Mine, Tap(W4), Fill(71), Tap(W4), Fill(48), Mine],
            "SS",
            Change::Fewer {
                tier: Judgement::W4,
                fewer: 2,
                had: 2,
            },
        ),
        (
            vec![Tap(W2), Tap(W2), Fill(84), mix(W3, 14), Fill(26)],
            "SS",
            Change::Better {
                aim: Aim::W2,
                more: 2,
                had: 112,
            },
        ),
        (
            vec![Fill(24), Tap(W2), Fill(86), drop(0, 1), mix(W3, 6)],
            "SSS",
            Change::Better {
                aim: Aim::W1,
                more: 7,
                had: 110,
            },
        ),
        // Four notes, two Great: the floor asks for an Absolute, a better
        // note than it would not do.
        (
            vec![Tap(W3), Fill(2), Tap(W3)],
            "S",
            Change::Better {
                aim: Aim::W0,
                more: 1,
                had: 2,
            },
        ),
        (
            vec![Fill(114), Tap(W3), Tap(W4), Tap(W1), Held(3), Tap(W3)],
            "SSS",
            Change::FullComboAnd {
                aim: Aim::W2,
                breaks: 1,
                more: 1,
                had: 115,
            },
        ),
        (
            vec![Fill(13), Held(3), Tap(W4), Held(3), Fill(51), mix(W2, 49), Tap(W3), Tap(W1)],
            "SS",
            Change::FullComboAnd {
                aim: Aim::W1,
                breaks: 1,
                more: 21,
                had: 65,
            },
        ),
        (
            vec![Fill(91), drop(0, 1), Fill(26)],
            ABSOLUTE_DITO,
            Change::Absolute {
                taps: 0,
                dropped: 1,
                mines: 0,
                boos: 0,
            },
        ),
        (
            vec![Fill(40), Tap(W1), Tap(W2), Fill(40)],
            ABSOLUTE_DITO,
            Change::Absolute {
                taps: 2,
                dropped: 0,
                mines: 0,
                boos: 0,
            },
        ),
    ];
    for (evs, grade, change) in cases {
        check(&evs);
        assert_eq!(hint_of(&evs), Some(Hint { grade, change }), "{evs:?}");
    }
}

/// Where each kind reaches the letter and another is a smaller step, or
/// as small and first by the rule's ties.
#[test]
fn each_kind_where_another_is_smaller() {
    use Ev::{Boo, Mine, Tap};
    let miss = Judgement::Miss;
    let cases: Vec<(Vec<Ev>, Change, Change)> = vec![
        (vec![Boo, Tap(W2), Boo], Change::Boos { fewer: 2, had: 2 }, Change::Better { aim: Aim::W1, more: 1, had: 0 }),
        (vec![drop(0, 1), Tap(MISS), drop(2, 3)], Change::Dropped { fewer: 2, had: 2 }, Change::FullCombo { breaks: 1 }),
        (vec![Tap(W4), Mine], Change::FullCombo { breaks: 2 }, Change::Mines { fewer: 1, had: 1 }),
        // As small: the full combo comes first.
        (vec![Mine, Tap(W2)], Change::Mines { fewer: 1, had: 1 }, Change::FullCombo { breaks: 1 }),
        (vec![Tap(MISS)], Change::Fewer { tier: miss, fewer: 1, had: 1 }, Change::FullCombo { breaks: 1 }),
        (
            vec![Tap(W5)],
            Change::Fewer { tier: Judgement::W5, fewer: 1, had: 1 },
            Change::FullCombo { breaks: 1 },
        ),
        (
            vec![Tap(W4)],
            Change::Fewer { tier: Judgement::W4, fewer: 1, had: 1 },
            Change::FullCombo { breaks: 1 },
        ),
        (vec![Tap(W4), Tap(W3)], Change::Better { aim: Aim::W2, more: 1, had: 0 }, Change::FullCombo { breaks: 1 }),
        // As small: the lower tier asked for comes first.
        (vec![Tap(W3)], Change::Better { aim: Aim::W1, more: 1, had: 0 }, Change::Better { aim: Aim::W2, more: 1, had: 0 }),
        (vec![Tap(W2)], Change::Better { aim: Aim::W0, more: 1, had: 0 }, Change::Better { aim: Aim::W1, more: 1, had: 0 }),
        // Two notes either way: one kind of change before two.
        (
            vec![Boo, Boo, Tap(W5)],
            Change::FullComboAnd { aim: Aim::W2, breaks: 1, more: 1, had: 0 },
            Change::Boos { fewer: 2, had: 2 },
        ),
        (
            vec![Boo, Boo, Tap(W5)],
            Change::FullComboAnd { aim: Aim::W1, breaks: 1, more: 1, had: 0 },
            Change::Boos { fewer: 2, had: 2 },
        ),
    ];
    for (evs, weighed, shown) in cases {
        check(&evs);
        let all: Vec<Change> = all_of(&evs).iter().map(|h| h.change).collect();
        assert!(all.contains(&weighed), "{evs:?}: {all:?}");
        assert_eq!(hint_of(&evs).map(|h| h.change), Some(shown), "{evs:?}");
    }
}

/// The rule's ties: fewer notes, then fewer kinds, then the fixed order.
#[test]
fn ties_go_to_fewer_kinds_then_the_fixed_order() {
    let a = Change::Better {
        aim: Aim::W1,
        more: 3,
        had: 0,
    };
    let b = Change::Better {
        aim: Aim::W2,
        more: 3,
        had: 0,
    };
    let c = Change::FullComboAnd {
        aim: Aim::W2,
        breaks: 1,
        more: 2,
        had: 0,
    };
    let d = Change::Fewer {
        tier: Judgement::Miss,
        fewer: 3,
        had: 3,
    };
    let e = Change::FullCombo { breaks: 3 };
    let mut all = [a, b, c, d, e];
    all.sort_by_key(|c| c.key());
    assert_eq!(all, [e, d, b, a, c]);
    assert_eq!(NEXT_HINT, "next-hint-v1");
}

/// A course that does not agree with the tally (a play staged with a
/// combo given) gives no hint; nor does a view without `max`.
#[test]
fn no_hint_without_a_course_that_agrees() {
    let evs = taps(&[(W1, 180), (W2, 100), (W3, 20)]);
    let (v, t, mut c) = judged(&evs);
    assert!(next_hint(&v, &t, &c).is_some());
    c.runs[0] += 1;
    assert_eq!(next_hint(&v, &t, &c), None);
    let (v, t, c) = judged(&evs);
    let old = DdiScoreView::of(v.points, v.most, 0);
    assert_eq!(next_hint(&old, &t, &c), None);
}

/// A Miss on a hold's head made Great by a hint (fewer Misses, a full
/// combo) leaves the hold free to be let go at once (review 3,
/// play-results-chat F8): every hint held to every such way, over short
/// plays where the floors decide and long ones where the percent does.
#[test]
fn a_missed_hold_head_made_great_may_then_be_let_go() {
    use Ev::{Fill, HeadMiss, Tap};
    for evs in [
        vec![Fill(3), HeadMiss(1)],
        vec![HeadMiss(2)],
        vec![Fill(1), HeadMiss(1), Fill(1)],
        vec![Tap(W2), HeadMiss(1)],
        vec![Fill(2), HeadMiss(1), Tap(MISS)],
        vec![Fill(60), HeadMiss(1), Fill(60)],
    ] {
        check(&evs);
    }
    let mut r = Rng(0x0068_ead5);
    for _ in 0..300 {
        let mut evs = made_up(&mut r);
        let at = r.below(evs.len() as u64 + 1) as usize;
        evs.insert(at, HeadMiss(1 + r.below(2) as u32));
        check(&evs);
    }
}

/// Round R4 (B3): a course carrying more Miss breaks than the tally
/// counts (none does today: every Miss breaks the combo) gives no hint
/// at all, `agrees` refusing it before any search (so the Misses' every
/// way, enumerated over the course's Miss breaks, is never over more
/// than the tally's two), and neither overflows nor hangs.
#[test]
fn more_miss_breaks_than_misses_counted_are_not_enumerated_way_by_way() {
    let (view, tally, mut course) = judged(&[Ev::Fill(200), Ev::HeadMiss(4), Ev::Fill(200)]);
    assert!(!course.heads.is_empty() && agrees(&view, &tally, &course));
    for _ in 0..40 {
        course.breaks.push(Breaker::Tap(Judgement::Miss));
        course.runs.push(5);
    }
    assert!(!agrees(&view, &tally, &course));
    assert!(candidates(&view, &tally, &course).is_empty());
}
