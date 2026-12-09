//! Life difficulty's and DDR gauge's diagrams (round LR,
//! `docs/plans/ui-levels.md`, section 42): one short made-up run of
//! judgments ([`RUN`]) played through each value's own gauge, the
//! engine's ([`ddi_engine::rules::GaugeRules`] as `Ruleset::with_stepmania`
//! makes it), drawn as the life over the run on one scale for every tile
//! (empty at the bottom, full at the top), or, for a gauge of lives, its
//! lives after it; under it the run itself, a dot a judgment in the
//! ruleset's colors. Nothing here is a copy of a rule's numbers: change a
//! gauge and its diagram changes with it.

use std::rc::Rc;

use ddi_actor::{Actor, GraphFill};
use ddi_chart::Tick;
use ddi_engine::judge::{JudgeEvent, JudgeEventKind};
use ddi_engine::rules::ddr::DdrGauge;
use ddi_engine::rules::{Judgement, LifeType, Ruleset, ScoreCtx, StepManiaOptions};

use super::Env;
use super::chooser::DrawFn;
use super::frame;
use super::options_cards_art::{alpha, piece};

/// The made-up run every tile plays: a stretch of a song played well,
/// two misses in a row, a Good and one miss more, then well again to its
/// end. Only judgments every StepMania and DDR ruleset has (no W5).
pub const RUN: &[Judgement] = {
    use Judgement::{Miss, W1, W2, W3, W4};
    &[
        W1, W1, W2, W1, W1, W1, W2, W1, W1, W3, W1, W1, Miss, Miss, W1, W1, W2, W1, W1, W1, W1, W3,
        W1, W1, W2, W1, W4, Miss, W1, W1, W1, W2, W1, W1, W1, W1, W1, W2, W1, W1, W1, W1, W3, W1,
        W1, W1, W1, W2, W1, W1, W1, W1, W1, W1, W1, W1,
    ]
};

/// What a gauge did over [`RUN`].
#[derive(Clone, Debug, PartialEq)]
pub struct Course {
    /// Its life (`0..=1`, as `GaugeRules::life`) before the run, then
    /// after each judgment.
    pub life: Vec<f32>,
    /// Its lives the same way, where it counts lives (a battery, LIFE4,
    /// RISKY).
    pub lives: Option<Vec<u32>>,
    /// The judgment after which it had failed, if it did.
    pub failed_at: Option<usize>,
    /// The judgments after which a FLOATING FLARE gauge went down a level.
    pub drops: Vec<usize>,
    /// Where it says danger, as the results' life graph draws it.
    pub danger: Option<f32>,
    /// The judgments' colors, the ruleset's own.
    pub colors: Vec<[f32; 4]>,
}

impl Course {
    /// The life as played: to where the gauge emptied (a play failed
    /// there), or the whole run.
    pub fn played(&self) -> &[f32] {
        let end = self.failed_at.map_or(self.life.len(), |i| (i + 2).min(self.life.len()));
        &self.life[..end]
    }

    /// `rules`' gauge, fresh, over [`RUN`]: each judgment fed to it as a
    /// play feeds it, the combo as the ruleset counts it.
    pub fn of(rules: &Ruleset) -> Course {
        let mut gauge = rules.gauge.fresh();
        let mut ctx = ScoreCtx {
            steps: RUN.len() as u32,
            ..ScoreCtx::default()
        };
        gauge.begin(&ctx);
        let keep = rules.combo.continue_min.index();
        let palette = rules.names.palette.colors();
        let mut life = vec![gauge.life()];
        let mut lives = gauge.lives().map(|n| vec![n]);
        let mut failed_at = None;
        let mut drops = Vec::new();
        let mut rank = gauge.flare_rank();
        for (i, &j) in RUN.iter().enumerate() {
            ctx.combo = if j.index() <= keep { ctx.combo + 1 } else { 0 };
            let ev = JudgeEvent {
                note_index: Some(i),
                lane: (i % 4) as u8,
                tick: Tick::ZERO,
                kind: JudgeEventKind::Tap(j, 0.0),
                song_time: i as f64 * 0.25,
            };
            gauge.on_event(&ev, &ctx);
            life.push(gauge.life());
            if let (Some(l), Some(n)) = (lives.as_mut(), gauge.lives()) {
                l.push(n);
            }
            let now = gauge.flare_rank();
            if now.is_some() && rank.is_some() && now < rank {
                drops.push(i);
            }
            rank = now;
            if failed_at.is_none() && gauge.failed() {
                failed_at = Some(i);
            }
        }
        Course {
            life,
            lives,
            failed_at,
            drops,
            danger: gauge.danger_line(),
            colors: RUN.iter().map(|j| palette.tiers[j.index()]).collect(),
        }
    }
}

/// Life difficulty's level `level` (1 to 7) on `rules`, a StepMania
/// preset with the player's `options`.
pub fn life_rules(rules: Ruleset, options: &StepManiaOptions, level: u8) -> Ruleset {
    rules.with_stepmania(&StepManiaOptions { life: level, ..*options })
}

/// DDR gauge `gauge` as it plays: under DDR A's rules with the life
/// meter a bar (the gauge plays under no other), the player's other
/// options kept.
pub fn ddr_rules(options: &StepManiaOptions, gauge: DdrGauge) -> Ruleset {
    ddi_engine::rules::presets::by_id("ddr-a")
        .unwrap_or_else(ddi_engine::rules::presets::ddi)
        .with_stepmania(&StepManiaOptions {
            gauge,
            life_type: LifeType::Bar,
            ..*options
        })
}

/// The tiles' drawings: `courses` a value each, `reference` the one
/// every other tile shows faint behind its own (the ruleset's own level,
/// DDR's normal gauge); each `make` wants.
pub fn drawings(courses: Vec<Course>, reference: usize, wants: impl Fn(usize) -> bool) -> Vec<Option<DrawFn>> {
    let courses: Vec<Rc<Course>> = courses.into_iter().map(Rc::new).collect();
    let behind = courses.get(reference).cloned();
    courses
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let c = c.clone();
            let behind = behind.clone().filter(|_| i != reference);
            let d: DrawFn = Rc::new(move |env, size, _| draw(env, size, &c, behind.as_deref()));
            wants(i).then_some(d)
        })
        .collect()
}

/// Where a course is drawn in a picture `[w, h]` around its middle: the
/// run's first and last x, full life's y and empty's, the dots' y.
struct Plot {
    x: [f32; 2],
    full: f32,
    empty: f32,
    dots: f32,
}

impl Plot {
    fn of([w, h]: [f32; 2]) -> Plot {
        Plot {
            x: [-w * 0.44, w * 0.44],
            full: -h * 0.40,
            empty: h * 0.22,
            dots: h * 0.37,
        }
    }

    fn y(&self, life: f32) -> f32 {
        self.empty + (self.full - self.empty) * life.clamp(0.0, 1.0)
    }

    /// The x of the place after judgment `i` (the life's sample `i + 1`).
    fn x_after(&self, i: usize, samples: usize) -> f32 {
        self.x[0] + (self.x[1] - self.x[0]) * (i + 1) as f32 / (samples - 1).max(1) as f32
    }

    /// The x of judgment `i`'s dot (between its place and the one before).
    fn dot_x(&self, i: usize, samples: usize) -> f32 {
        let step = (self.x[1] - self.x[0]) / (samples - 1).max(1) as f32;
        self.x_after(i, samples) - step / 2.0
    }
}

/// A course drawn: the life as a smooth curve over its fill, from the run's
/// start to its end, or the lives left; `behind` faint under it.
pub fn draw(env: &Env, [w, h]: [f32; 2], c: &Course, behind: Option<&Course>) -> Actor {
    let p = Plot::of([w, h]);
    let thick = (h * 0.018).max(1.2);
    let mut parts = Vec::new();
    // The scale: empty and full, the same in every tile.
    let line = |name: &str, y: f32, color: [f32; 4]| piece(name, [p.x[1] - p.x[0] + thick * 2.0, 1.2], [0.0, y], color, 0.0);
    parts.push(line("Full", p.full, alpha(env.color("Line2"), 0.5)));
    parts.push(line("Empty", p.empty, env.color("Line2")));
    if let Some(d) = c.danger.filter(|_| c.lives.is_none()) {
        parts.push(line("Danger", p.y(d), alpha(env.color("Danger"), 0.35)));
    }
    match &c.lives {
        Some(lives) => parts.push(lives_drawn(env, &p, lives)),
        None => {
            if let Some(b) = behind.filter(|b| b.lives.is_none()) {
                parts.push(life_curve(env, "Behind", &p, b.played(), thick * 0.7, None));
            }
            parts.push(life_curve(env, "Life", &p, c.played(), thick, Some(alpha(env.color("Graph.Line"), 0.2))));
        }
    }
    let n = c.life.len();
    // Where it emptied, and where FLOATING FLARE went down a level.
    let mark = (h * 0.07).max(4.0);
    if let Some(i) = c.failed_at {
        parts.push(piece("Emptied", [mark, mark], [p.x_after(i, n), p.empty], env.color("Danger"), mark / 2.0));
    }
    for (k, &i) in c.drops.iter().enumerate() {
        parts.push(piece(&format!("Drop{k}"), [mark * 0.8, mark * 0.8], [p.x_after(i, n), p.empty], alpha(env.color("Danger"), 0.8), mark * 0.4));
    }
    // The run: a dot a judgment, in the ruleset's colors.
    let step = (p.x[1] - p.x[0]) / (n - 1).max(1) as f32;
    let dot = (step * 0.62).min(h * 0.05).max(1.5);
    let lost = |i: usize| {
        c.lives
            .as_ref()
            .is_some_and(|l| l.get(i + 1).zip(l.get(i)).is_some_and(|(a, b)| a < b))
    };
    let mut dots = Vec::new();
    for (i, color) in c.colors.iter().enumerate() {
        let x = p.dot_x(i, n);
        // Past the judgment it emptied at, the run is not played.
        let color = if c.failed_at.is_some_and(|f| i > f) {
            alpha(*color, 0.3)
        } else {
            *color
        };
        dots.push(piece(&format!("Dot{i}"), [dot, dot], [x, p.dots], color, dot / 2.0));
        if lost(i) {
            dots.push(crate::look::outlined(&format!("Lost{i}"), [dot * 2.2, dot * 2.2], env.color("Danger"), 0.0, 1.0, [x, p.dots]));
        }
    }
    parts.push(frame("Run", dots));
    frame("Gauge", parts)
}

/// The life's samples a place of the run, between two of them this many:
/// the life goes from one value to the next along a judgment's place, and
/// the curve through them keeps that shape (no rise before a fall).
const BETWEEN: usize = 3;

/// The life `values` (from the run's start, as many places as were played)
/// as one smooth curve on `p`'s scale, a fill under it where `fill` is
/// given, kept within the scale.
fn life_curve(env: &Env, name: &str, p: &Plot, values: &[f32], thick: f32, fill: Option<[f32; 4]>) -> Actor {
    let mut ys: Vec<f32> = Vec::with_capacity(values.len() * BETWEEN);
    for w in values.windows(2) {
        for k in 0..BETWEEN {
            let u = k as f32 / BETWEEN as f32;
            ys.push(p.y(w[0] + (w[1] - w[0]) * u));
        }
    }
    ys.extend(values.last().map(|&l| p.y(l)));
    // Its last place: the run's end, or where the gauge emptied.
    let places = (RUN.len() + 1) as f32;
    let x = [p.x[0], p.x[0] + (p.x[1] - p.x[0]) * (values.len() as f32 - 1.0).max(0.0) / (places - 1.0)];
    let mut c = Vec::new();
    if let Some(color) = fill {
        let style = ddi_actor::curve::Style {
            stroke: 0.0,
            fill: GraphFill::Below,
            base: p.empty,
        };
        c.push(crate::look::curve(&format!("{name}Fill"), &ys, x, style, color));
    }
    let style = ddi_actor::curve::Style {
        stroke: thick,
        fill: GraphFill::None,
        base: 0.0,
    };
    let color = if fill.is_some() {
        env.color("Graph.Line")
    } else {
        alpha(env.color("Muted"), 0.55)
    };
    c.push(crate::look::curve(name, &ys, x, style, color));
    let mut f = frame(&format!("{name}Course"), c);
    f.clip = Some([p.x[0] - thick * 2.0, p.full - thick, p.x[1] + thick * 2.0, p.empty + thick / 2.0]);
    f
}

/// The lives at the run's end, a cell each, those lost outlined in red.
fn lives_drawn(env: &Env, p: &Plot, lives: &[u32]) -> Actor {
    let start = lives.first().copied().unwrap_or(0) as usize;
    let left = lives.last().copied().unwrap_or(0) as usize;
    let tall = (p.empty - p.full) * 0.8;
    let width = p.x[1] - p.x[0];
    let gap = width * 0.03;
    let per = start.clamp(1, 10);
    let cw = ((width * 0.7 - gap * (per - 1) as f32) / per as f32).min(tall / 1.5);
    let ch = cw * 1.5;
    let y = (p.full + p.empty) / 2.0;
    let mut c = Vec::new();
    for k in 0..start {
        let x = -(per as f32 * (cw + gap) - gap) / 2.0 + cw / 2.0 + k as f32 * (cw + gap);
        if k >= left {
            c.push(crate::look::outlined(&format!("Gone{k}"), [cw, ch], env.color("Danger"), 0.0, 1.4, [x, y]));
        } else {
            c.push(piece(&format!("Life{k}"), [cw, ch], [x, y], alpha(env.color("Graph.Line"), 0.85), cw * 0.16));
        }
    }
    frame("Lives", c)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_engine::rules::presets;

    fn itg() -> Ruleset {
        presets::by_id("itg").expect("ITG")
    }

    /// Each level's course is its own gauge's, worked out again here from
    /// the engine (so the diagram follows the rule), and the levels differ
    /// in the direction their scale says: the easiest keeps the most life,
    /// the hardest the least.
    #[test]
    fn life_difficulty_follows_the_engines_bar() {
        let options = StepManiaOptions::default();
        let courses: Vec<Course> = (1..=7).map(|l| Course::of(&life_rules(itg(), &options, l))).collect();
        for (k, c) in courses.iter().enumerate() {
            let rules = life_rules(itg(), &options, k as u8 + 1);
            let mut g = rules.gauge.fresh();
            let ctx = ScoreCtx {
                steps: RUN.len() as u32,
                ..ScoreCtx::default()
            };
            g.begin(&ctx);
            assert_eq!(c.life[0], g.life());
            assert_eq!(c.life.len(), RUN.len() + 1);
            assert!(c.lives.is_none());
        }
        let ends: Vec<f32> = courses.iter().map(|c| *c.life.last().unwrap()).collect();
        for w in ends.windows(2) {
            assert!(w[0] >= w[1], "{ends:?}");
        }
        assert!(ends[0] > ends[6], "{ends:?}");
        // The run is hard enough that the hardest level empties.
        assert!(courses[6].failed_at.is_some() && courses[0].failed_at.is_none(), "{ends:?}");
        // Level 4 is the ruleset's own: the same course as the bare preset.
        assert_eq!(courses[3].life, Course::of(&itg()).life);
    }

    /// The battery ignores Life difficulty, as the engine does: every
    /// level the same lives.
    #[test]
    fn a_battery_is_the_same_at_every_level() {
        let options = StepManiaOptions {
            life_type: LifeType::Battery,
            ..StepManiaOptions::default()
        };
        let a = Course::of(&life_rules(itg(), &options, 1));
        let b = Course::of(&life_rules(itg(), &options, 7));
        assert_eq!(a, b);
        assert_eq!(a.lives.as_ref().map(|l| l[0]), Some(u32::from(options.lives)));
    }

    /// DDR's gauges as the engine plays them over the run: LIFE4 keeps
    /// what its battery keeps, RISKY empties at the first miss, the FLARE
    /// levels keep less the higher they are, FLOATING FLARE goes down a
    /// level where FLARE EX empties.
    #[test]
    fn ddr_gauges_follow_the_engines_gauges() {
        let options = StepManiaOptions::default();
        let all: Vec<Course> = DdrGauge::ALL.iter().map(|g| Course::of(&ddr_rules(&options, *g))).collect();
        let first_miss = RUN.iter().position(|j| *j == Judgement::Miss).unwrap();
        let misses = RUN.iter().filter(|j| **j == Judgement::Miss).count() as u32;
        assert!(all[0].lives.is_none() && all[0].danger.is_some());
        assert_eq!(all[1].lives.as_ref().unwrap().last(), Some(&(4 - misses)));
        assert_eq!(all[2].failed_at, Some(first_miss));
        let flare_ends: Vec<f32> = all[3..13].iter().map(|c| *c.life.last().unwrap()).collect();
        for w in flare_ends.windows(2) {
            assert!(w[0] >= w[1], "{flare_ends:?}");
        }
        for c in &all[3..] {
            assert_eq!(c.life[0], 1.0);
        }
        assert!(all[12].failed_at.is_some(), "FLARE EX empties over the run");
        assert!(!all[13].drops.is_empty() && all[13].failed_at.is_none());
        // Each is its gauge's own: a FLARE level's course as the engine's
        // gauge for it gives it.
        let ix = DdrGauge::Flare(9).gauge(Judgement::W4).unwrap();
        let mut g = ix.fresh();
        let ctx = ScoreCtx::default();
        g.begin(&ctx);
        for &j in RUN {
            g.on_event(
                &JudgeEvent {
                    note_index: None,
                    lane: 0,
                    tick: Tick::ZERO,
                    kind: JudgeEventKind::Tap(j, 0.0),
                    song_time: 0.0,
                },
                &ctx,
            );
        }
        assert_eq!(*all[11].life.last().unwrap(), g.life());
    }
}
