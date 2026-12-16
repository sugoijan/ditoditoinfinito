//! The results' grade revealed, as the game times it (round AN,
//! `crates/ui/src/screens/results_reveal.rs`, the theme's `Reveal.*` in
//! `crates/theme/src/infinito.toml`), restated here so that the study's
//! wasm stays small: `tests/reveal.rs` reads the theme's values and runs
//! the game's own schedule natively and fails where this differs.
//!
//! What the announcer hears of it: the results' line is said as the grade
//! lands (`ResultsScreen::tell_landed`, `ResultsActions::landed`,
//! `PlaySession::say_results_line`), which is when the wheel comes to rest
//! and every number tied to it has counted (`Schedule::end`), plus
//! `Reveal.SayAfter` (0). Nothing is revealed, and the line is said as
//! the results open, for a failed or quit play (no grade to climb), and
//! for a replay, a calibration test or a studio scene
//! (`Purpose::reveals_grade`). Under reduced motion the game today reveals
//! nothing either; the maintainer decided on 2026-12-14 (D1) that it keeps
//! the same waits, its wheel drawn still or nearly, which round RM is
//! building: the study shows it so. Any press lands it at once, but a key, a
//! pad's button or a tap's activation in the results' first
//! [`SETTLE`] seconds is swallowed and skips nothing; a pointer's press
//! skips at any time.

use serde::{Deserialize, Serialize};

/// The reveal's timings, seconds (the theme's `Reveal.*`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Timing {
    pub delay: f64,
    pub laps: usize,
    pub lap_step: f64,
    pub lap_grades: usize,
    pub total: f64,
    pub first: f64,
    pub last: f64,
    pub land: f64,
    pub count: f64,
    pub say_after: f64,
}

/// The theme's values today (`infinito.toml`).
pub const THEME: Timing = Timing {
    delay: 0.3,
    laps: 2,
    lap_step: 0.12,
    lap_grades: 5,
    total: 3.0,
    first: 0.12,
    last: 0.75,
    land: 0.5,
    count: 1.6,
    say_after: 0.0,
};

/// The results' first seconds, in which a key, a pad's button or a tap's
/// activation is let go (`ddi_ui::screens::results::SETTLE`).
pub const SETTLE: f64 = 0.6;

/// A battle stage's standings reordered on its results (round SR,
/// `ddi_ui::screens::results_reorder::ReorderTiming`, the theme's
/// `Standing.*`), seconds: from the grade landed and the room's
/// confirmation, the later, the stage's points come in after `delay`,
/// the rows slide from `delay + max(count, award) + pause` for `slide`.
/// The stage's lines (decided 2026-12-16) are raised as the points come
/// in and as the rows begin to slide.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Standing {
    pub delay: f64,
    pub award: f64,
    pub count: f64,
    pub pause: f64,
    pub slide: f64,
}

impl Standing {
    /// When the stage's points come in, after the reorder begins.
    pub fn points(&self) -> f64 {
        self.delay
    }

    /// When the rows begin to slide, after the reorder begins.
    pub fn rows(&self) -> f64 {
        self.delay + self.count.max(self.award) + self.pause
    }
}

/// The theme's values today (`infinito.toml`).
pub const STANDING: Standing = Standing {
    delay: 0.3,
    award: 0.3,
    count: 0.9,
    pause: 0.15,
    slide: 0.8,
};

/// After a play's last note's end, before the play finishes and its
/// results open (`ddi_engine`'s `END_MARGIN`; later while a hold's or a
/// shock's outcome still shows).
pub const END_MARGIN: f64 = 1.0;

/// After a fail, before the results open (`ddi_session::play::FAIL_HOLD`).
pub const FAIL_HOLD: f64 = 1.8;

/// DDI's grades, worst first, as the results climb them
/// (`ddi_ui::screens::play::grade_reveal`).
pub const DDI: [&str; 8] = ["D", "C", "B", "A", "S", "SS", "SSS", "Absolute Dito"];

/// A ruleset's ladder by its id (DDI's alone for now).
pub fn ladder(ruleset: &str) -> Option<&'static [&'static str]> {
    (ruleset == "ddi").then_some(&DDI[..])
}

/// How many grades a lap runs through (`results_reveal::lap_grades`):
/// the ladder's grades of one character, `most` at most; where it has
/// fewer than two, its `most` lowest.
pub fn lap_grades(ladder: &[&str], most: usize) -> usize {
    let single = ladder
        .iter()
        .filter(|g| g.chars().count() == 1)
        .take(most)
        .count();
    if single >= 2 {
        single
    } else {
        ladder.len().min(most)
    }
}

/// The waits of `n` steps, growing from `first` to `last` as `(i / n)^p`
/// so that they add up to `total` (`results_reveal::waits`, the same
/// bisection).
fn waits(n: usize, t: &Timing) -> Vec<f64> {
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![t.last];
    }
    let (first, last) = (t.first, t.last.max(t.first));
    let at = |p: f64| -> Vec<f64> {
        (1..=n)
            .map(|i| first + (last - first) * (i as f64 / n as f64).powf(p))
            .collect()
    };
    let sum = |p: f64| at(p).iter().sum::<f64>();
    let (mut lo, mut hi) = (0.0_f64, 64.0_f64);
    if sum(lo) <= t.total {
        return at(lo);
    }
    if sum(hi) >= t.total {
        return at(hi);
    }
    for _ in 0..60 {
        let mid = (lo + hi) / 2.0;
        if sum(mid) > t.total {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    at(hi)
}

/// When each grade comes, and where the climb stops
/// (`results_reveal::Schedule`), in seconds since the results opened.
#[derive(Clone, Debug, PartialEq)]
pub struct Schedule {
    pub timing: Timing,
    /// When the wheel's place `j + 1` comes: the laps' places, then each
    /// grade above the worst.
    pub steps: Vec<f64>,
    /// The laps' places, before the ladder's worst grade.
    pub laps: usize,
    /// The grade earned's place on the wheel.
    pub earned: usize,
}

impl Schedule {
    pub fn new(len: usize, earned: usize, lap: usize, timing: Timing) -> Schedule {
        let laps = if len > 1 { lap * timing.laps } else { 0 };
        let mut at = timing.delay;
        let steps = std::iter::repeat_n(timing.lap_step, laps)
            .chain(waits(len.saturating_sub(1), &timing))
            .map(|w| {
                at += w;
                at
            })
            .collect();
        Schedule {
            timing,
            steps,
            laps,
            earned: laps + earned.min(len.saturating_sub(1)),
        }
    }

    /// When the climb stops.
    pub fn stop(&self) -> f64 {
        self.steps
            .get(self.earned)
            .or(self.steps.last())
            .copied()
            .unwrap_or(self.timing.delay)
    }

    /// When everything is shown as it is.
    pub fn end(&self) -> f64 {
        (self.stop() + self.timing.land).max(self.timing.count)
    }

    /// When the grade is told landed (the line said): the end, and the
    /// beat after it.
    pub fn landed(&self) -> f64 {
        self.end() + self.timing.say_after
    }
}

/// A grade's schedule on a ladder, under the theme's timings.
pub fn schedule(ladder: &[&str], grade: &str) -> Option<Schedule> {
    let earned = ladder.iter().position(|g| *g == grade)?;
    (ladder.len() >= 2).then(|| {
        Schedule::new(
            ladder.len(),
            earned,
            lap_grades(ladder, THEME.lap_grades),
            THEME,
        )
    })
}

/// How a results screen shows its grade.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// The wheel (a play finished, a room's stage).
    #[default]
    Wheel,
    /// Under reduced motion: the same waits as the wheel's, its wheel
    /// drawn still (D1, decided 2026-12-14, built in round RM:
    /// `Schedule::still_at`).
    ReducedMotion,
    /// Results that reveal nothing: a replay, a calibration test, a scene.
    None,
}

/// What presses the results during the reveal.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum By {
    /// A key, a pad's button or a tap's activation: swallowed in the
    /// first [`SETTLE`] seconds.
    #[default]
    Key,
    /// A pointer's press (a mouse button, a finger down): at any time.
    Pointer,
}

/// A press during the reveal, `at` seconds after the results opened.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Skip {
    pub at: f64,
    #[serde(default)]
    pub by: By,
}

/// The reveal as the study shows it: when it lands and the wheel's
/// phases, on the scenario's clock.
#[derive(Clone, Debug, Serialize)]
pub struct Shown {
    pub opened: f64,
    /// When the grade lands and the results' line is told.
    pub landed: f64,
    /// When it would have landed by itself (none where nothing is
    /// revealed).
    pub natural: Option<f64>,
    /// Landed by a press.
    pub skipped: bool,
    /// A press that skipped nothing (swallowed in the first seconds).
    pub swallowed: bool,
    /// Why nothing is revealed, where it is not.
    pub none_because: Option<&'static str>,
    /// Under reduced motion (D1): the same waits, drawn still.
    pub reduced: bool,
    /// Settings opened over the results, then (D4): it lands the grade
    /// where it had not landed, and nothing more is said there.
    pub covered: Option<f64>,
    /// The wheel's phases: (from, name).
    pub wheel: Vec<(f64, String)>,
}

/// The reveal of results opened at `opened` with `grade` earned on
/// `ladder` (none: failed or quit), shown `how`, pressed by `skip`, and
/// covered by Settings `covered` seconds after it opened.
pub fn shown(
    opened: f64,
    ladder: &[&str],
    grade: Option<&str>,
    how: How,
    skip: Option<Skip>,
    covered: Option<f64>,
) -> Shown {
    let covered = covered.map(|c| opened + c.max(0.0));
    let none = |why: &'static str| Shown {
        opened,
        landed: opened,
        natural: None,
        skipped: false,
        swallowed: false,
        none_because: Some(why),
        reduced: how == How::ReducedMotion,
        covered,
        wheel: vec![(opened, "nothing revealed".into())],
    };
    if how == How::None {
        return none("results that reveal nothing");
    }
    let Some(grade) = grade else {
        return none("no grade to climb (failed or quit)");
    };
    let Some(s) = schedule(ladder, grade) else {
        return none("a grade outside the ladder");
    };
    let natural = opened + s.landed();
    let mut wheel = vec![(opened, "wait".to_string())];
    wheel.push((opened + s.timing.delay, "laps".into()));
    let worst = s.laps;
    let top = s.earned >= s.steps.len();
    let rolled = if top { s.earned - 1 } else { s.earned };
    // The ladder's worst at the laps' end, then each grade as it comes.
    for j in worst.saturating_sub(1)..rolled {
        let g = j + 1 - s.laps;
        wheel.push((opened + s.steps[j], ladder[g].to_string()));
    }
    wheel.push((
        opened + s.stop(),
        format!("lands on {}", ladder[s.earned - s.laps]),
    ));
    wheel.push((natural, "at rest".into()));
    if how == How::ReducedMotion {
        for (_, name) in &mut wheel {
            *name = format!("{name} (still)");
        }
    }
    let mut out = Shown {
        opened,
        landed: natural,
        natural: Some(natural),
        skipped: false,
        swallowed: false,
        none_because: None,
        reduced: how == How::ReducedMotion,
        covered,
        wheel,
    };
    if let Some(k) = skip {
        let at = opened + k.at.max(0.0);
        if k.by == By::Key && k.at < SETTLE {
            out.swallowed = true;
        } else if at < natural {
            out.wheel.retain(|(t, _)| *t < at);
            out.wheel.push((at, "pressed: at rest".into()));
            out.landed = at;
            out.skipped = true;
        }
    }
    // Settings over the results land the grade at once (`shown(false)`
    // finishes the reveal).
    if let Some(c) = covered
        && c < out.landed
    {
        out.wheel.retain(|(t, _)| *t < c);
        out.wheel.push((c, "covered: at rest".into()));
        out.landed = c;
        out.skipped = false;
    }
    out
}

/// Each of DDI's grades with when it lands, seconds after the results
/// open.
pub fn ddi_landings() -> Vec<(&'static str, f64)> {
    DDI.iter()
        .filter_map(|g| schedule(&DDI, g).map(|s| (*g, s.landed())))
        .collect()
}

/// How long after the last note's end DDI's grade lands at the earliest,
/// with no press: the results open [`END_MARGIN`] after it and the lowest
/// grade (a D) lands first. The play's end line begins as the last note
/// is judged (decided 2026-12-16 with Song ending: at the end moment, the
/// results opening [`END_MARGIN`] after it, so the same bound counted
/// from the end moment), so an end line whose voice lasts this long
/// still speaks as the grade lands, and the grade's line waits for it or
/// cuts it (O17): the studio's warning's bound (plan `announcer-revamp`,
/// section 2.12).
pub fn earliest_landing_after_last_note() -> f64 {
    let first = ddi_landings().first().map_or(f64::INFINITY, |&(_, at)| at);
    END_MARGIN + first
}
