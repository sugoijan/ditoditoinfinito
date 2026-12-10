//! Experimental settings' card (round DA): a conical flask, its glass an
//! outline in the theme's colors, the liquid in its lower part painted
//! with the theme's Vivid material (the title's, the focus outline's), its
//! surface a slow wave, and a few bubbles rising through it and leaving it
//! at the top. Every edge a smooth curve of the 2D pass
//! ([`ddi_actor::curve`]): the flask's outline is a function of the height,
//! its half-width ([`profile`]), drawn as the walls' strokes, the glass's
//! faint body and the liquid's fill between the curve and its mirror.
//!
//! It moves on the screens' live clock ([`crate::Cx::clock`], the
//! wordmark's): the card is drawn once at its clock ([`flask`]) and Settings
//! moves it each frame ([`tick`]: the paint's time, the wave and the
//! bubbles). Under reduced motion it stands at the clock's zero and
//! [`tick`] leaves it.

use ddi_actor::curve::{Style, pieces};
use ddi_actor::{Actor, GraphFill, Vivid};

use super::options_cards_art::{alpha, bar, piece};
use super::{Env, frame};
use crate::Cx;
use crate::look::{call, graph_quads};

/// The flask's own box (its units), which the picture is fitted to.
pub const NATURAL: [f32; 2] = [64.0, 86.0];

/// The lip's middle (the top) and the bottom, in its units from the box's
/// middle, down positive.
const TOP: f32 = -40.0;
const BOTTOM: f32 = 40.0;
/// The neck's half-width, where it ends and the cone's half-width at its
/// widest, before the round of its bottom corner (`ROUND`).
const NECK: f32 = 8.0;
const NECK_END: f32 = -15.0;
const CONE: f32 = 28.0;
const ROUND: f32 = 6.5;
/// How round the shoulder is (the smooth maximum's reach).
const SHOULDER: f32 = 7.0;

/// The glass's stroke, half its width.
const GLASS: f32 = 1.15;
/// The liquid's inset from the glass's middle line.
const INSET: f32 = 2.6;
/// The liquid's surface at rest, and the wave's reach about it.
const SURFACE: f32 = 13.0;
const WAVE: f32 = 0.9;

/// The name the flask is found by ([`tick`]).
pub const NAME: &str = "ExperimentalFlask";

/// The cone's straight side: its half-width at `y` and its slope.
fn cone(y: f32) -> (f32, f32) {
    let m = (CONE - NECK) / (BOTTOM - ROUND - NECK_END);
    (NECK + m * (y - NECK_END), m)
}

/// The flask's half-width at height `y`, `inset` in from the glass's middle
/// line (0: the glass; [`INSET`]: the liquid's edge): the neck, a round
/// shoulder into the cone (a smooth maximum of the two), and the cone's
/// bottom corner an arc tangent to its side and to the bottom. Past the
/// bottom, nothing (0).
pub fn profile(y: f32, inset: f32) -> f32 {
    let bottom = BOTTOM - inset;
    if y > bottom {
        return 0.0;
    }
    let (line, m) = cone(y);
    let n = (1.0 + m * m).sqrt();
    let line = line - inset * n;
    let neck = NECK - inset;
    // The corner's circle, tangent to the bottom and the side.
    let r = ROUND - inset;
    let yc = bottom - r;
    let wc = cone(yc).0 - inset * n - r * n;
    let yt = yc - r * m / n;
    if y >= yt {
        return wc + (r * r - (y - yc).powi(2)).max(0.0).sqrt();
    }
    // A smooth maximum of the neck and the side (a polynomial one: the
    // larger of the two exactly where they are `SHOULDER` apart or more,
    // its slope continuous throughout).
    let h = (0.5 + 0.5 * (line - neck) / SHOULDER).clamp(0.0, 1.0);
    neck + (line - neck) * h + SHOULDER * h * (1.0 - h)
}

/// Where the glass's bottom corner turns half its way (its slope one):
/// its height and its half-width.
fn corner_turn() -> (f32, f32) {
    let (_, m) = cone(0.0);
    let n = (1.0 + m * m).sqrt();
    let yc = BOTTOM - ROUND;
    let wc = cone(yc).0 - ROUND * n;
    let half = ROUND * std::f32::consts::FRAC_1_SQRT_2;
    (yc + half, wc + half)
}

/// The glass's bottom's height at `x` across: flat between its corners,
/// each corner the same arc as [`profile`]'s (its lower half is drawn so).
fn bottom(x: f32) -> f32 {
    let wc = profile(BOTTOM, 0.0);
    let x = x.abs();
    if x <= wc { BOTTOM } else { BOTTOM - ROUND + (ROUND * ROUND - (x - wc).powi(2)).max(0.0).sqrt() }
}

/// The glass's two curves' steps: the walls from just under the lip down
/// to where the corners turn halfway (`n` steps from `wall_from`), the
/// bottom across from there to there (`m` steps from `-across`).
fn glass_grid() -> ((f32, usize), (f32, usize), f32) {
    let (turn, across) = corner_turn();
    let m = (2.0 * across / 1.5).ceil() as usize;
    let step = 2.0 * across / m as f32;
    let n = ((turn - (TOP + 1.0)) / step).ceil() as usize;
    ((turn - step * n as f32, n), (-across, m), step)
}

/// The pieces of the curve of `f` from `a`, `n` steps of `step`, its
/// slope at each end `f`'s own: a value put a step past each end where
/// the curve's tangent there (half the difference of its neighbors')
/// is `f`'s slope, and those pieces left out (a curve's pieces repeat its
/// end values otherwise, which halves its slope there). Two such curves
/// meet without a corner where their functions do.
fn inner(f: impl Fn(f32) -> f32, a: f32, step: f32, n: usize, style: Style) -> Vec<ddi_actor::curve::Piece> {
    let b = a + step * n as f32;
    let e = 1e-3;
    let slope = |x: f32| (f(x + e) - f(x - e)) / (2.0 * e);
    let mut values: Vec<f32> = (0..=n).map(|i| f(a + step * i as f32)).collect();
    let before = values[1.min(n)] - 2.0 * step * slope(a);
    let after = values[n.saturating_sub(1)] + 2.0 * step * slope(b);
    values.insert(0, before);
    values.push(after);
    let mut p = pieces(&values, a - step, b + step, style);
    p.pop();
    p.remove(0);
    p
}

/// `profile`'s samples from `y0` to `y1`, `step` apart at most (evenly).
fn samples(y0: f32, y1: f32, step: f32, inset: f32) -> Vec<f32> {
    let n = ((y1 - y0) / step).ceil().max(1.0) as usize;
    (0..=n)
        .map(|i| profile(y0 + (y1 - y0) * i as f32 / n as f32, inset))
        .collect()
}

/// A frame of curve pieces drawn along the height: its local x the
/// flask's height (turned a quarter to stand up).
fn upright(name: &str, parts: Vec<Actor>) -> Actor {
    let mut f = frame(name, parts);
    call(&mut f, "rotationz", &[90.0]);
    f
}

/// The theme's Vivid paint at `time`, anchored to the screen (so the
/// liquid's pieces, upright or not, are one field).
fn vivid(time: f32) -> Vivid {
    Vivid {
        time,
        phase_offset: 0.0,
        evolution_speed: 1.0,
        screen_space: true,
        rect: [-512.0, -512.0, 512.0, 512.0],
    }
}

fn paint(parts: &mut [Actor], time: f32) {
    for q in parts {
        if let ddi_actor::Kind::Sprite(s) = &mut q.kind {
            s.shape.vivid = Some(vivid(time));
        }
    }
}

/// The time the card is drawn at: the live clock, wrapped as the
/// wordmark's ([`super::Live`]), zero under reduced motion.
fn time_of(env: &Env, cx: &Cx) -> f64 {
    if env.reduced() { 0.0 } else { cx.clock().rem_euclid(4096.0) }
}

/// The card's picture `size` around its middle: the flask fitted to it
/// with a margin, at the live clock.
pub fn flask(env: &Env, [w, h]: [f32; 2], cx: &mut Cx) -> Actor {
    let t = time_of(env, cx);
    let k = (w * 0.9 / NATURAL[0]).min(h * 0.92 / NATURAL[1]);
    let mut f = drawn(env, t, k);
    call(&mut f, "zoom", &[k]);
    frame("FlaskCard", vec![f])
}

/// The flask at its own size at second `t`, to be drawn `k` times that
/// size (its bubbles' count and size follow it, [`bubbles_at`]).
pub fn drawn(env: &Env, t: f64, k: f32) -> Actor {
    let glass = env.color("Secondary");
    let none = |stroke| Style {
        stroke,
        fill: GraphFill::None,
        base: 0.0,
    };
    let mirrored = |stroke| Style {
        stroke,
        fill: GraphFill::Mirrored,
        base: 0.0,
    };
    let mut c = Vec::new();
    // The glass's body, faint.
    let y0 = TOP + 1.0;
    let body = pieces(&samples(y0, BOTTOM, 1.5, 0.0), y0, BOTTOM, mirrored(0.0));
    c.push(upright("FlaskTint", graph_quads(body, alpha(glass, 0.07), |k| format!("Tint{k}"))));
    // The liquid below the wave, its fill the paint.
    let top = SURFACE + WAVE;
    let low = BOTTOM - INSET;
    let mut liquid = graph_quads(
        pieces(&samples(top, low, 1.5, INSET), top, low, mirrored(0.0)),
        [1.0; 4],
        |k| format!("Liquid{k}"),
    );
    paint(&mut liquid, t as f32);
    c.push(upright("FlaskLiquid", liquid));
    c.push(wave(env, t));
    c.push(bubbles(env, t, k));
    // The walls: the outline's two sides down to halfway round the bottom's
    // corners (along the height), the bottom from there (across: each
    // curve where its slope is at most one), and the lip's bead.
    let ((wall_from, n), (bottom_from, m), step) = glass_grid();
    let wall = |sign: f32| inner(|y| sign * profile(y, 0.0), wall_from, step, n, none(GLASS));
    let mut sides = graph_quads(wall(1.0), glass, |k| format!("Right{k}"));
    sides.extend(graph_quads(wall(-1.0), glass, |k| format!("Left{k}")));
    c.push(upright("FlaskWalls", sides));
    let mut floor = graph_quads(inner(bottom, bottom_from, step, m, none(GLASS)), glass, |k| format!("Bottom{k}"));
    // Where they meet, a round join: each curve's piece ends square across
    // its own axis there, which leaves a wedge out of the corner's outside.
    let (turn, across) = corner_turn();
    for (k, x) in [-across, across].into_iter().enumerate() {
        floor.push(piece(&format!("Join{k}"), [2.0 * GLASS; 2], [x, turn], glass, GLASS));
    }
    c.push(frame("FlaskBottom", floor));
    c.push(piece("FlaskLip", [2.0 * (NECK + 1.9), 3.0], [0.0, TOP], glass, 1.5));
    // A shine down the glass's left side, and three marks of a scale on
    // its right.
    let (s0, s1) = (NECK_END + 4.0, BOTTOM - ROUND - 3.0);
    let shine: Vec<f32> = samples(s0, s1, 1.5, 0.0).iter().map(|v| v - 3.6).collect();
    let mut shine = graph_quads(pieces(&shine, s0, s1, none(0.6)), alpha(env.color("Text"), 0.5), |k| format!("Shine{k}"));
    // Faded at both ends: each piece its share.
    let n = shine.len().max(1) as f32;
    for (i, q) in shine.iter_mut().enumerate() {
        let u = (i as f32 + 0.5) / n;
        q.base_alpha = (u * 4.0).min((1.0 - u) * 3.0).min(1.0);
    }
    c.push(upright("FlaskShine", shine));
    let marks = [2.0, 12.0, 22.0]
        .iter()
        .enumerate()
        .map(|(i, &y)| {
            let x = profile(y, 0.0) - INSET - 0.6;
            let long = if i == 1 { 6.0 } else { 3.8 };
            bar(&format!("Mark{i}"), [x - long, y], [x, y], 0.9, alpha(env.color("Text"), 0.55))
        })
        .collect();
    c.push(frame("FlaskMarks", marks));
    frame(NAME, c)
}

/// The liquid's surface at second `t`, across the flask: a slow wave of
/// two, its fill the paint down past the body's top, a bright meniscus
/// along it.
fn wave(env: &Env, t: f64) -> Actor {
    let half = profile(SURFACE, INSET);
    let n = 12;
    let at = |i: usize| {
        let x = -half + 2.0 * half * i as f32 / n as f32;
        let t = t as f32;
        let tau = std::f32::consts::TAU;
        SURFACE + 0.55 * WAVE * (tau * x / 24.0 + 1.9 * t).sin() + 0.45 * WAVE * (tau * x / 13.0 - 1.3 * t + 0.7).sin()
    };
    let values: Vec<f32> = (0..=n).map(at).collect();
    let below = Style {
        stroke: 0.0,
        fill: GraphFill::Below,
        base: SURFACE + WAVE + 0.8,
    };
    let mut fill = graph_quads(pieces(&values, -half, half, below), [1.0; 4], |k| format!("Wave{k}"));
    paint(&mut fill, t as f32);
    let line = Style {
        stroke: 0.4,
        fill: GraphFill::None,
        base: 0.0,
    };
    // The meniscus a little in from the glass at each end.
    let inner = half - 0.6;
    let line_values: Vec<f32> = (0..=n)
        .map(|i| {
            let x = -inner + 2.0 * inner * i as f32 / n as f32;
            let j = (x + half) / (2.0 * half) * n as f32;
            let (a, b) = (j.floor() as usize, (j.floor() as usize + 1).min(n));
            let u = j - j.floor();
            values[a] + (values[b] - values[a]) * u
        })
        .collect();
    fill.extend(graph_quads(
        pieces(&line_values, -inner, inner, line),
        alpha(env.color("Text"), 0.6),
        |k| format!("Meniscus{k}"),
    ));
    frame("FlaskWave", fill)
}

/// The least radius a bubble is drawn at, in the picture's own pixels: on
/// a card the flask is small, and a bubble of the flask's own size would
/// be a dot.
const BUBBLE_FLOOR: f32 = 2.0;

/// How many bubbles a flask drawn `k` times its size has: fewer where it
/// is small, so that larger ones have room.
pub fn bubbles_at(k: f32) -> usize {
    if k < 2.0 { 3 } else { BUBBLES }
}

/// Bubble `j`'s radius at `u` of its way up, in a flask drawn `k` times its
/// size: its own (a bubble grows as it rises), or where that would be
/// smaller than [`BUBBLE_FLOOR`] on the screen, from that floor up by as
/// much as its own grows from the least.
fn radius(j: usize, u: f32, k: f32) -> f32 {
    let r0 = 0.95 + 0.42 * ((j * 3) % 4) as f32;
    let own = r0 * (0.8 + 0.3 * u);
    let floor = BUBBLE_FLOOR / k * (1.0 + 0.3 * (r0 - 0.95) / 1.26) * (1.0 + 0.3 * u);
    own.max(floor)
}

/// One bubble at second `t`, of a flask drawn `k` times its size: its
/// middle, radius and opacity, or none while it is gone (between leaving
/// the liquid and rising again).
pub fn bubble(j: usize, t: f64, k: f32) -> Option<([f32; 2], f32, f32)> {
    let jf = j as f32;
    // Where there are few, one way of rising each a third apart, so that one
    // is always in the liquid; else each its own.
    let few = bubbles_at(k) < BUBBLES;
    let (period, phase) = if few {
        (3.3, (j / 2) as f64 / 3.0)
    } else {
        (2.7 + 0.43 * ((j * 5) % 7) as f64 / 2.0, 0.17 + 0.29 * j as f64)
    };
    let u = ((t / period + phase).rem_euclid(1.0)) as f32;
    // A bubble larger than its own starts higher, clear of the bottom.
    let r0 = 0.95 + 0.42 * ((j * 3) % 4) as f32;
    let start = BOTTOM - INSET - 3.0 - 1.4 * (j % 3) as f32 - (radius(j, 1.0, k) - 1.1 * r0).max(0.0);
    let end = SURFACE - 11.0;
    let y = start + (end - start) * u.powf(1.35);
    let r = radius(j, u, k);
    let lane = [-0.45, 0.3, -0.1, 0.55, -0.6, 0.12][j % 6];
    let wobble = 1.2 * (std::f32::consts::TAU * (1.3 * u) + jf).sin();
    let room = profile(y, INSET) - r - 0.6;
    if room <= 0.0 {
        return None;
    }
    let x = (lane * profile(start, INSET) * 0.8 + wobble).clamp(-room, room);
    // Coming in at the bottom, gone once out of the liquid: faded over
    // its way from the surface to its end.
    let born = (u / 0.06).min(1.0);
    let out = if y < SURFACE { 1.0 - (SURFACE - y) / (SURFACE - end) } else { 1.0 };
    let a = born * out.clamp(0.0, 1.0);
    (a > 0.01).then_some(([x, y], r, a))
}

/// How many bubbles there are where the flask is large.
pub const BUBBLES: usize = 6;

/// The bubbles of a flask drawn `k` times its size at second `t`: where it
/// is small, every other one (the larger ones, which had more room).
fn bubbles(env: &Env, t: f64, k: f32) -> Actor {
    let light = env.color("Text");
    let count = bubbles_at(k);
    // Their rings as thick on the screen as at the flask's own size twice.
    let line = 0.45f32.max(0.9 / k);
    let mut c = Vec::new();
    for j in (0..BUBBLES).filter(|j| count == BUBBLES || j % 2 == 1) {
        let Some((at, r, a)) = bubble(j, t, k) else { continue };
        let d = 2.0 * r;
        c.push(piece(&format!("Bubble{j}"), [d, d], at, alpha(light, 0.14 * a), r));
        let mut ring = crate::look::outlined(&format!("Bubble{j}.Edge"), [d, d], alpha(light, 0.8 * a), r, line, at);
        ring.decoration = true;
        c.push(ring);
        let s = (r * 0.5).max(0.5);
        c.push(piece(&format!("Bubble{j}.Shine"), [s, s], [at[0] - r * 0.35, at[1] - r * 0.35], alpha(light, 0.7 * a), s / 2.0));
    }
    frame("FlaskBubbles", c)
}

/// Whether `picture` is the flask, or holds it (a card's picture: Settings'
/// frame moves it then, [`tick`]).
pub fn holds(picture: &Actor) -> bool {
    crate::hit::find(picture, NAME).is_some()
}

/// Settings' frame: the flask under `root` (if a card shows it) moved to
/// the live clock: its paint's time, its wave and its bubbles. Nothing
/// under reduced motion (it stands where it was drawn, at zero).
pub fn tick(root: &mut Actor, env: &Env, cx: &Cx) {
    if env.reduced() {
        return;
    }
    #[cfg(test)]
    LOOKED.set(LOOKED.get() + 1);
    let Some(flask) = crate::hit::find_mut(root, NAME) else {
        return;
    };
    #[cfg(test)]
    MOVED.set(MOVED.get() + 1);
    let t = time_of(env, cx);
    let k = flask.current().scale[0];
    super::sprites_mut(flask, &mut |s| {
        if let Some(v) = &mut s.shape.vivid {
            v.time = t as f32;
        }
    });
    for (name, made) in [("FlaskWave", wave(env, t)), ("FlaskBubbles", bubbles(env, t, k))] {
        if let Some(part) = crate::hit::find_mut(flask, name) {
            part.kind = made.kind;
        }
    }
}

#[cfg(test)]
thread_local! {
    /// TESTS ONLY: how many frames looked for the flask, and moved it.
    pub(crate) static LOOKED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    pub(crate) static MOVED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slope(y: f32, inset: f32) -> f32 {
        let e = 1e-3;
        (profile(y + e, inset) - profile(y - e, inset)) / (2.0 * e)
    }

    /// The outline is one smooth curve: the neck, the shoulder, the cone
    /// and the bottom's round, no corner where they meet, widening all the
    /// way down to the round; the liquid's edge inside it, `INSET` in.
    #[test]
    fn the_flask_is_one_smooth_outline() {
        for inset in [0.0, INSET] {
            let mut y = TOP;
            let mut last = profile(y, inset);
            let mut last_slope = slope(y, inset);
            while y < BOTTOM - inset - 0.05 {
                y += 0.05;
                let w = profile(y, inset);
                let s = slope(y, inset);
                // No step (the round turns to the bottom at its end, where
                // its width falls fast: a quarter circle's).
                if y < BOTTOM - inset - 0.5 {
                    assert!((w - last).abs() < 0.2, "{inset}: a step at {y}");
                }
                if y < BOTTOM - inset - 1.0 {
                    assert!((s - last_slope).abs() < 0.08, "{inset}: a corner at {y}: {last_slope} to {s}");
                }
                if y < BOTTOM - ROUND - 1.0 {
                    assert!(w >= last - 1e-4, "{inset}: narrower at {y}");
                }
                (last, last_slope) = (w, s);
            }
            assert!((profile(TOP, inset) - (NECK - inset)).abs() < 0.05);
        }
        for y in [-38.0, -15.0, 0.0, 20.0, 33.0, 36.0] {
            let gap = profile(y, 0.0) - profile(y, INSET);
            assert!(gap >= INSET - 0.05, "{y}: {gap}");
        }
        assert!(profile(BOTTOM + 0.1, 0.0) == 0.0);
        // The walls and the bottom meet where the corner turns halfway:
        // the same place, each at a slope of one.
        let (turn, across) = corner_turn();
        assert!((profile(turn, 0.0) - across).abs() < 1e-3);
        assert!((slope(turn, 0.0) + 1.0).abs() < 0.01);
        assert!((bottom(across) - turn).abs() < 1e-3 && (bottom(-across) - turn).abs() < 1e-3);
        let e = 1e-3;
        assert!(((bottom(across) - bottom(across - e)) / e + 1.0).abs() < 0.01);
        // The pieces drawn: from end to end, each end's slope the curve's.
        let none = Style {
            stroke: GLASS,
            fill: GraphFill::None,
            base: 0.0,
        };
        let ((from, n), (a, m), step) = glass_grid();
        assert!(from <= TOP + 1.0 && from > TOP + 1.0 - step && (a + across).abs() < 1e-4);
        let end = |p: &[ddi_actor::curve::Piece], last: bool| {
            let q = if last { p[p.len() - 1] } else { p[0] };
            let g = q.graph.y;
            let u = if last { 1.0 } else { 0.0 };
            (g[1] + 2.0 * g[2] * u + 3.0 * g[3] * u * u) / (q.rect[2] - q.rect[0])
        };
        let floor = inner(bottom, a, step, m, none);
        assert_eq!(floor.len(), m);
        assert!((floor[0].rect[0] + across).abs() < 1e-4 && (floor[m - 1].rect[2] - across).abs() < 1e-3);
        let walls = inner(|y| profile(y, 0.0), from, step, n, none);
        assert!((walls[n - 1].rect[2] - turn).abs() < 1e-3);
        // The wall's way down (its width's slope over the height) and the
        // bottom's way across at their meeting, as angles: a right angle
        // between them is the same direction on the screen (each the
        // arc's own, halfway round: a slope of one).
        let (wall, floor) = (end(&walls, true).abs().atan(), end(&floor, false).abs().atan());
        assert!((wall + floor - std::f32::consts::FRAC_PI_2).abs() < 1e-3, "{wall} {floor}");
        // Inside its box.
        const { assert!(CONE + GLASS < NATURAL[0] / 2.0) };
        const { assert!(BOTTOM + GLASS < NATURAL[1] / 2.0 && TOP - 1.5 > -NATURAL[1] / 2.0) };
    }

    /// The drawn glass: the bottom's pieces from one corner's turn to the
    /// other's, joined round to the walls there, the walls from under the
    /// lip down to those turns.
    #[test]
    fn the_glass_is_drawn_from_corner_to_corner() {
        let env = super::super::test_kit::env();
        let mut f = drawn(&env, 0.0, 1.0);
        let (turn, across) = corner_turn();
        let x_of = |a: &Actor| a.current().pos[0];
        let floor = crate::hit::find_mut(&mut f, "FlaskBottom").unwrap();
        let ddi_actor::Kind::Frame(parts) = &floor.kind else { panic!() };
        let (curve, joins): (Vec<&Actor>, Vec<&Actor>) = parts.iter().partition(|a| a.name.starts_with("Bottom"));
        let xs: Vec<f32> = curve.iter().map(|a| x_of(a)).collect();
        let step = xs[1] - xs[0];
        assert!((xs[0] - step / 2.0 + across).abs() < 1e-3, "{xs:?}");
        assert!((xs[xs.len() - 1] + step / 2.0 - across).abs() < 1e-3);
        let at: Vec<[f32; 2]> = joins.iter().map(|a| [a.current().pos[0], a.current().pos[1]]).collect();
        assert_eq!(at, [[-across, turn], [across, turn]]);
        let walls = crate::hit::find_mut(&mut f, "FlaskWalls").unwrap();
        let ddi_actor::Kind::Frame(parts) = &walls.kind else { panic!() };
        let ends: Vec<f32> = parts.iter().filter(|a| a.name.starts_with("Right")).map(x_of).collect();
        let step = ends[1] - ends[0];
        assert!((ends[ends.len() - 1] + step / 2.0 - turn).abs() < 1e-3);
        assert!(ends[0] - step / 2.0 <= TOP + 1.0);
    }

    /// Each bubble rises from the liquid's bottom, stays inside its walls
    /// with room to spare, leaves the liquid at its surface and is gone
    /// before its way ends; every second some are in the liquid. So at
    /// every size the flask is drawn at: the card's, twice it and larger.
    #[test]
    fn the_bubbles_rise_and_leave_the_liquid() {
        for k in [card_scale(), 2.0 * card_scale(), 4.0] {
            let count = bubbles_at(k);
            let shown: Vec<usize> = (0..BUBBLES).filter(|j| count == BUBBLES || j % 2 == 1).collect();
            assert_eq!(shown.len(), count);
            let mut out = [false; BUBBLES];
            for step in 0..2_000 {
                let t = step as f64 * 0.01;
                let mut inside = 0;
                for &j in &shown {
                    let Some(([x, y], r, a)) = bubble(j, t, k) else { continue };
                    assert!(x.abs() + r < profile(y, INSET), "{k}: {j} at {t}: out of the liquid's walls");
                    assert!(y + r < BOTTOM - INSET, "{k}: {j} at {t}");
                    assert!((0.0..=1.0).contains(&a));
                    if y < SURFACE {
                        out[j] = true;
                    } else {
                        inside += 1;
                    }
                    // Gone before the neck.
                    assert!(y > SURFACE - 11.0);
                }
                assert!(inside >= count / 3, "{k} at {t}: {inside} in the liquid");
            }
            assert!(shown.iter().all(|&j| out[j]), "{k}: each leaves the liquid");
        }
    }

    /// The scale the card draws the flask at (its picture, 66 by 84).
    fn card_scale() -> f32 {
        (66.0 * 0.9 / NATURAL[0]).min(84.0 * 0.92 / NATURAL[1])
    }

    /// On the card (and at twice it) the bubbles are three, and none is
    /// drawn smaller than [`BUBBLE_FLOOR`] on the screen; drawn large, six
    /// at the flask's own sizes.
    #[test]
    fn on_a_card_the_bubbles_are_fewer_and_large_enough_to_see() {
        for k in [card_scale(), 2.0 * card_scale() * 0.99] {
            assert_eq!(bubbles_at(k), 3, "{k}");
            for step in 0..600 {
                let t = step as f64 * 0.05;
                for j in (0..BUBBLES).filter(|j| j % 2 == 1) {
                    if let Some((_, r, _)) = bubble(j, t, k) {
                        assert!(r * k >= BUBBLE_FLOOR - 1e-4, "{k}: {j} at {t}: {} on the screen", r * k);
                    }
                }
            }
        }
        assert_eq!(bubbles_at(4.0), BUBBLES);
        // Drawn large, each its own size.
        for j in 0..BUBBLES {
            let r0 = 0.95 + 0.42 * ((j * 3) % 4) as f32;
            assert!((radius(j, 0.5, 4.0) - r0 * (0.8 + 0.3 * 0.5)).abs() < 1e-6);
        }
        // What the card draws: three bubbles' plates at the most.
        let env = super::super::test_kit::env();
        let mut card = flask(&env, [66.0, 84.0], &mut cx(3.0));
        let b = crate::hit::find_mut(&mut card, "FlaskBubbles").unwrap();
        let ddi_actor::Kind::Frame(parts) = &b.kind else { panic!() };
        let plates = parts.iter().filter(|a| a.name.starts_with("Bubble") && !a.name.contains('.')).count();
        assert!((1..=3).contains(&plates), "{plates}");
    }

    fn cx(clock: f64) -> Cx {
        Cx::new(
            false,
            ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
            0.0,
            clock,
            None,
            std::rc::Rc::default(),
        )
    }

    /// It moves on the live clock, and stands still under reduced motion:
    /// drawn at any clock the same, and Settings' frame leaves it.
    #[test]
    fn it_moves_on_the_clock_and_stands_under_reduced_motion() {
        let env = super::super::test_kit::env();
        let at = |clock: f64| format!("{:?}", flask(&env, [66.0, 84.0], &mut cx(clock)));
        assert_ne!(at(1.0), at(2.5));
        // Settings' frame brings a card drawn before to the clock now.
        let mut card = flask(&env, [66.0, 84.0], &mut cx(1.0));
        tick(&mut card, &env, &cx(2.5));
        assert_eq!(format!("{card:?}"), at(2.5));
        env.reduced_motion.set(true);
        assert_eq!(at(1.0), at(2.5));
        let still = at(0.0);
        let mut card = flask(&env, [66.0, 84.0], &mut cx(7.0));
        tick(&mut card, &env, &cx(9.0));
        assert_eq!(format!("{card:?}"), still);
    }

    /// Its paint is the theme's Vivid on the liquid alone, and the card
    /// fits it inside its picture.
    #[test]
    fn its_liquid_is_painted_and_it_fits_its_picture() {
        let env = super::super::test_kit::env();
        let card = flask(&env, [66.0, 84.0], &mut cx(3.0));
        let mut painted = Vec::new();
        fn walk(a: &Actor, under: &str, out: &mut Vec<String>) {
            let under = if a.name.starts_with("Flask") { a.name.as_str() } else { under };
            match &a.kind {
                ddi_actor::Kind::Sprite(s) if s.shape.vivid.is_some() => out.push(under.to_string()),
                ddi_actor::Kind::Frame(c) => c.iter().for_each(|c| walk(c, under, out)),
                _ => {}
            }
        }
        walk(&card, "", &mut painted);
        painted.dedup();
        assert_eq!(painted, ["FlaskLiquid", "FlaskWave"]);
        let k = (66.0 * 0.9 / NATURAL[0]).min(84.0 * 0.92 / NATURAL[1]);
        assert!(NATURAL[0] * k <= 66.0 && NATURAL[1] * k <= 84.0);
    }
}
