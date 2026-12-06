//! A stage's standings reordered (round SR, 2026-12-05;
//! `docs/plans/multiplayer-prototype-progress.md`, "The standings
//! reordered"). The maintainer: "the standings should start with the
//! order before the stage, and after the grade is revealed it should show
//! for each player an icon: '-' if no change, a green triangle up if the
//! order went up or a red triangle down if a player fell, while animating
//! the reordering."
//!
//! A stage's results open their Standings on the match as it stood before
//! the stage (its order, places and totals). Once the player's grade has
//! landed (`results_reveal.rs`; at once where nothing is revealed) and the
//! room has confirmed the stage, the stage's places and awards come in,
//! the totals count up to the new ones, then every row slides to its
//! place in the match's new order in one motion, the places in the match
//! changing at its middle and each row's icon coming in with it: a flat
//! dash where its place did not change, a triangle up where it went up, a
//! triangle down where it fell ([`Move`]).
//!
//! Pure: a function of the seconds since the reorder began, so the same at
//! any frame rate. Every timing is the theme's (`Standing.*`).

use ddi_actor::count::ease_out;

/// The reorder's timings (the theme's `Standing.*`, `infinito.toml` says
/// each), in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReorderTiming {
    /// After the grade has landed (or the room confirmed the stage, the
    /// later), before the stage's places and awards come in.
    pub delay: f64,
    /// How long the places and awards take to come in.
    pub award: f64,
    /// How long the totals take to count from before the stage to after
    /// it (from when the awards begin to come in).
    pub count: f64,
    /// A beat between the totals counted and the rows sliding.
    pub pause: f64,
    /// How long the rows take to slide to the match's new order.
    pub slide: f64,
}

impl Default for ReorderTiming {
    fn default() -> ReorderTiming {
        ReorderTiming {
            delay: 0.3,
            award: 0.3,
            count: 0.9,
            pause: 0.15,
            slide: 0.8,
        }
    }
}

impl ReorderTiming {
    /// The look's (`Standing.*`), else the defaults.
    pub fn from_env(env: &super::Env) -> ReorderTiming {
        let d = ReorderTiming::default();
        let m = |name: &str, default: f64| f64::from(env.metric(name, default as f32)).max(0.0);
        ReorderTiming {
            delay: m("Standing.Delay", d.delay),
            award: m("Standing.Award", d.award),
            count: m("Standing.Count", d.count),
            pause: m("Standing.Pause", d.pause),
            slide: m("Standing.Slide", d.slide),
        }
    }

    /// When the rows begin to slide.
    pub fn slide_from(&self) -> f64 {
        self.delay + self.count.max(self.award) + self.pause
    }

    /// When everything is at rest.
    pub fn end(&self) -> f64 {
        self.slide_from() + self.slide
    }
}

/// What the standings show at a moment of their reorder.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// The stage's places and awards' opacity.
    pub awards: f32,
    /// The totals' share of the way from before the stage to after it.
    pub totals: f64,
    /// The rows' share of the way from the order before to the order
    /// after (eased).
    pub slide: f64,
    /// The places in the match shown are those after the stage (from the
    /// slide's middle).
    pub after: bool,
    /// The icons' opacity.
    pub icons: f32,
    /// Everything at rest, as it is.
    pub done: bool,
}

impl Moment {
    /// The match as it stood before the stage.
    pub const BEFORE: Moment = Moment {
        awards: 0.0,
        totals: 0.0,
        slide: 0.0,
        after: false,
        icons: 0.0,
        done: false,
    };

    /// Everything as it is: the match after the stage, the icons shown.
    pub const AFTER: Moment = Moment {
        awards: 1.0,
        totals: 1.0,
        slide: 1.0,
        after: true,
        icons: 1.0,
        done: true,
    };

    /// `t` seconds into the reorder under `timing`.
    pub fn at(t: f64, timing: &ReorderTiming) -> Moment {
        let share = |from: f64, seconds: f64| {
            if seconds <= 0.0 {
                if t >= from { 1.0 } else { 0.0 }
            } else {
                ((t - from) / seconds).clamp(0.0, 1.0)
            }
        };
        let slide = share(timing.slide_from(), timing.slide);
        Moment {
            awards: ease_out(share(timing.delay, timing.award)) as f32,
            totals: ease_out(share(timing.delay, timing.count)),
            slide: ease_in_out(slide),
            after: slide >= 0.5,
            // In over the slide's second half.
            icons: ((slide - 0.5) * 2.0).clamp(0.0, 1.0) as f32,
            done: t >= timing.end(),
        }
    }

    /// `t` seconds into a slide alone: the rows moved again once at rest
    /// (the room's order changed after the reorder), everything else as
    /// it is.
    pub fn sliding(t: f64, timing: &ReorderTiming) -> Moment {
        let slide = if timing.slide <= 0.0 {
            1.0
        } else {
            (t / timing.slide).clamp(0.0, 1.0)
        };
        Moment {
            slide: ease_in_out(slide),
            done: slide >= 1.0,
            ..Moment::AFTER
        }
    }
}

/// The slide's ease: in and out (a cubic's).
pub fn ease_in_out(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    if x < 0.5 {
        4.0 * x * x * x
    } else {
        1.0 - (-2.0 * x + 2.0).powi(3) / 2.0
    }
}

/// How a row's place in the match changed with the stage: by place, not
/// by row (two tied rows have the same place, so the same icon).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// The same place: a flat dash.
    Same,
    /// Up by so many places: a triangle up.
    Up(u16),
    /// Down by so many places: a triangle down.
    Down(u16),
}

impl Move {
    /// From the place `before` the stage to the place `after` it: none
    /// where either is not known (the match's first stage, which had no
    /// place before it; a stage not confirmed).
    pub fn of(before: Option<u16>, after: Option<u16>) -> Option<Move> {
        let (b, a) = (before?, after?);
        Some(if a < b {
            Move::Up(b - a)
        } else if a > b {
            Move::Down(a - b)
        } else {
            Move::Same
        })
    }

    /// Its name, as the debug state says it.
    pub fn name(self) -> &'static str {
        match self {
            Move::Same => "same",
            Move::Up(_) => "up",
            Move::Down(_) => "down",
        }
    }

    /// The places moved (0: none).
    pub fn by(self) -> u16 {
        match self {
            Move::Same => 0,
            Move::Up(n) | Move::Down(n) => n,
        }
    }
}

/// Where a row's line stands while it slides from line `from` to line
/// `to` (`slide` of the way, eased).
pub fn line_at(from: f32, to: f32, slide: f64) -> f32 {
    from + (to - from) * slide as f32
}

/// Where line `slot` of an order shows among the lines `window` shows (as
/// `room::window_keeping` lays them out): its place there; else just
/// outside it, above (-1) or below (the window's length), so that a row
/// coming into the window slides in from its edge.
pub fn line_in(window: &[usize], slot: usize) -> f32 {
    match window.iter().position(|&s| s == slot) {
        Some(p) => p as f32,
        None if window.first().is_some_and(|&f| slot < f) => -1.0,
        None => window.len() as f32,
    }
}

/// The order the rows are drawn in (indexes of `moves`, each a row's line
/// before and after), so that of two rows that overlap the one going up
/// is drawn over: those going down first (the farthest first), then
/// those staying, then those going up (the farthest last).
pub fn drawing_order(moves: &[(f32, f32)]) -> Vec<usize> {
    let mut v: Vec<usize> = (0..moves.len()).collect();
    // Up is a smaller line: from - to, positive going up.
    v.sort_by(|&a, &b| {
        let (ua, ub) = (moves[a].0 - moves[a].1, moves[b].0 - moves[b].1);
        ua.total_cmp(&ub).then(a.cmp(&b))
    });
    v
}

/// A total counted `share` of the way from `before` to `after` (in the
/// points' own words): whole points while both are whole, else to the
/// hundredth.
pub fn counted(before: f64, after: f64, share: f64) -> f64 {
    if share >= 1.0 {
        return (after * 100.0).round() / 100.0;
    }
    let v = before + (after - before) * share.clamp(0.0, 1.0);
    if before.fract() == 0.0 && after.fract() == 0.0 {
        if after >= before { v.floor() } else { v.ceil() }
    } else {
        (v * 100.0).round() / 100.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The reorder's steps in their order: the awards and the totals,
    /// then the slide, the places changing at its middle and the icons
    /// coming in with its second half; at rest by its end.
    #[test]
    fn the_awards_come_then_the_rows_slide() {
        let t = ReorderTiming::default();
        assert_eq!(Moment::at(0.0, &t), Moment::BEFORE);
        assert_eq!(Moment::at(t.delay - 0.01, &t), Moment::BEFORE);
        let counting = Moment::at(t.delay + t.count / 2.0, &t);
        assert!(counting.totals > 0.5 && counting.totals < 1.0, "{counting:?}");
        assert_eq!(counting.awards, 1.0, "{counting:?}");
        assert_eq!((counting.slide, counting.after, counting.icons), (0.0, false, 0.0));
        let counted = Moment::at(t.slide_from(), &t);
        assert_eq!((counted.totals, counted.slide), (1.0, 0.0));
        let early = Moment::at(t.slide_from() + t.slide * 0.25, &t);
        assert!(early.slide > 0.0 && early.slide < 0.5 && !early.after && early.icons == 0.0);
        let late = Moment::at(t.slide_from() + t.slide * 0.75, &t);
        assert!(late.slide > 0.5 && late.after && late.icons > 0.0 && late.icons < 1.0);
        assert!(!late.done);
        let end = Moment::at(t.end(), &t);
        assert_eq!(end, Moment::AFTER);
        // About two seconds in all.
        assert!((t.end() - 2.15).abs() < 1e-9, "{}", t.end());
        // At any rate: the same moment whatever came before.
        let mut s = 0.0;
        let mut last = Moment::BEFORE;
        while s <= t.end() + 0.1 {
            let m = Moment::at(s, &t);
            assert!(m.slide >= last.slide && m.totals >= last.totals && m.icons >= last.icons);
            last = m;
            s += 1.0 / 144.0;
        }
        assert!(last.done);
        // A slide alone: everything as it is but the rows.
        let again = Moment::sliding(t.slide / 2.0, &t);
        assert!(again.slide > 0.0 && again.slide < 1.0 && again.after && again.icons == 1.0);
        assert!(Moment::sliding(t.slide, &t).done);
        // No time at all: at rest at once.
        let none = ReorderTiming {
            delay: 0.0,
            award: 0.0,
            count: 0.0,
            pause: 0.0,
            slide: 0.0,
        };
        assert_eq!(Moment::at(0.0, &none), Moment::AFTER);
    }

    /// The icons by place: up, down, the same; none without a place
    /// before (the first stage) or after (not confirmed).
    #[test]
    fn a_rows_move_is_by_its_place() {
        assert_eq!(Move::of(Some(3), Some(1)), Some(Move::Up(2)));
        assert_eq!(Move::of(Some(1), Some(4)), Some(Move::Down(3)));
        assert_eq!(Move::of(Some(2), Some(2)), Some(Move::Same));
        assert_eq!(Move::of(None, Some(2)), None);
        assert_eq!(Move::of(Some(2), None), None);
        assert_eq!(
            [Move::Same, Move::Up(1), Move::Down(2)].map(Move::name),
            ["same", "up", "down"]
        );
        assert_eq!(Move::Down(2).by(), 2);
    }

    /// The rows' lines while they slide; a line outside the window just
    /// beyond its edge; the one going up drawn over.
    #[test]
    fn rows_slide_between_their_lines() {
        assert_eq!(line_at(4.0, 0.0, 0.0), 4.0);
        assert_eq!(line_at(4.0, 0.0, 0.5), 2.0);
        assert_eq!(line_at(4.0, 0.0, 1.0), 0.0);
        let window = [0, 1, 2, 12];
        assert_eq!(line_in(&window, 2), 2.0);
        assert_eq!(line_in(&window, 12), 3.0);
        assert_eq!(line_in(&window, 7), 4.0);
        assert_eq!(line_in(&[5, 6, 7], 1), -1.0);
        // Rows 0 (down 2), 1 (up 1), 2 (up 1), 3 (the same), 4 (up 3).
        let moves = [(0.0, 2.0), (1.0, 0.0), (2.0, 1.0), (3.0, 3.0), (4.0, 1.0)];
        assert_eq!(drawing_order(&moves), [0, 3, 1, 2, 4]);
        assert_eq!(ease_in_out(0.0), 0.0);
        assert_eq!(ease_in_out(0.5), 0.5);
        assert_eq!(ease_in_out(1.0), 1.0);
    }

    /// Whole points count in whole points, the others to the hundredth;
    /// at the end the total itself.
    #[test]
    fn totals_count_in_their_own_steps() {
        assert_eq!(counted(7.0, 19.0, 0.0), 7.0);
        assert_eq!(counted(7.0, 19.0, 0.5), 13.0);
        assert_eq!(counted(7.0, 19.0, 0.99), 18.0);
        assert_eq!(counted(7.0, 19.0, 1.0), 19.0);
        assert_eq!(counted(7.0, 9.5, 0.5), 8.25);
        assert_eq!(counted(7.0, 9.5, 1.0), 9.5);
        assert_eq!(counted(3.0, 3.0, 0.4), 3.0);
    }
}
