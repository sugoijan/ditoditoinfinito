//! The switches' drawings round ST4 added (`docs/plans/ui-levels.md`,
//! section 24): every On/Off row at either level draws the thing it adds,
//! as `super::options_cards_art`'s first nine do, for its On/Off chooser's
//! tiles and its card alike. Each fills `size` around its middle, in the
//! look's colors, with no words. The rows about what a play looks like
//! are a scene the game draws since round PX-A (`super::options_scenes`):
//! their drawings went, and Play or watch's and Debug overlay's in round
//! PX-I.

use ddi_actor::Actor;

use super::Env;
use super::frame;
use super::options_cards_art::{alpha, bar, piece, ring};
use crate::screen::Cx;

/// Joining during a match: the stages in a row, those played filled, and
/// a person coming in at the next one.
pub fn mid_match(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let n = 5;
    let gap = w * 0.03;
    let s = ((w * 0.9 - gap * (n - 1) as f32) / n as f32).min(h * 0.3);
    let y = h * 0.22;
    let mut c = Vec::new();
    let x0 = -(s * n as f32 + gap * (n - 1) as f32) / 2.0 + s / 2.0;
    for k in 0..n {
        let x = x0 + k as f32 * (s + gap);
        if k < 2 {
            c.push(piece(&format!("Stage{k}"), [s, s], [x, y], env.color("Secondary"), s * 0.18));
        } else {
            let color = if k == 2 { env.color("Accent") } else { env.color("Line2") };
            c.extend(ring(&format!("Stage{k}"), [s, s], [x, y], (s * 0.07).max(1.2), color));
        }
    }
    // A person over the next stage, an arrow down into it.
    let x = x0 + 2.0 * (s + gap);
    let head = s * 0.42;
    c.push(piece("Head", [head, head], [x, -h * 0.34], env.color("Text"), head / 2.0));
    c.push(piece("Body", [head * 1.7, head * 1.1], [x, -h * 0.34 + head * 1.05], env.color("Text"), head * 0.5));
    let thick = (s * 0.08).max(1.5);
    let tip = [x, y - s * 0.62];
    c.push(bar("Arrow", [x, -h * 0.34 + head * 1.8], tip, thick, env.color("Accent")));
    c.push(bar("ArrowL", [x - s * 0.18, tip[1] - s * 0.18], tip, thick, env.color("Accent")));
    c.push(bar("ArrowR", [x + s * 0.18, tip[1] - s * 0.18], tip, thick, env.color("Accent")));
    frame("MidMatch", c)
}

/// Where a controller is read along [`fast_poll`]'s time, in shares of
/// its width: every millisecond, close and even; or as the system's own
/// polling does, sparse and uneven.
const POLLS_ON: usize = 22;
const POLLS_OFF: &[f32] = &[0.02, 0.17, 0.38, 0.47, 0.71, 0.9];
/// [`fast_poll`]'s press, a share of its time.
const POLL_PRESS: f32 = 0.5;

/// Controllers read every millisecond (round PX-F): the controller (the
/// home's Controls tile's, `options_home_art::controller`) over a line of
/// time, a mark each time it is read: close and even On, sparse and
/// uneven Off (each side a thing of its own). A press under the line, and
/// the reading that catches it lit: at once On, late Off.
pub fn fast_poll(env: &Env, [w, h]: [f32; 2], on: bool, cx: &mut Cx) -> Actor {
    let cw = (w * 0.66).min(h * 0.5 / super::options_home_art::controller_height());
    let mut c = vec![super::options_home_art::controller("Controller", cw, [0.0, -h * 0.16], cx)];
    let (x0, x1) = (-w * 0.42, w * 0.42);
    let y = h * 0.3;
    let tall = h * 0.16;
    let thin = (w * 0.008).max(1.0);
    c.push(piece("Time", [x1 - x0, thin], [0.0, y], env.color("Line2"), 0.0));
    let polls: Vec<f32> = if on {
        (0..POLLS_ON).map(|k| k as f32 / (POLLS_ON - 1) as f32).collect()
    } else {
        POLLS_OFF.to_vec()
    };
    let caught = polls.iter().copied().find(|&t| t >= POLL_PRESS).unwrap_or(1.0);
    let x = |t: f32| x0 + (x1 - x0) * t;
    for (k, &t) in polls.iter().enumerate() {
        let lit = t == caught;
        let (color, tall) = if lit { (env.color("Gold"), tall * 1.3) } else { (env.color("Accent"), tall) };
        c.push(piece(&format!("Poll{k}"), [(w * 0.009).max(1.2), tall], [x(t), y - tall / 2.0], color, 0.0));
    }
    // The press: a mark under the line, and the wait until it is read.
    let s = h * 0.05;
    c.push(piece("Press", [s, s], [x(POLL_PRESS), y + s * 1.2], env.color("Gold"), s / 2.0));
    if caught > POLL_PRESS {
        c.push(piece(
            "Wait",
            [x(caught) - x(POLL_PRESS), thin * 2.0],
            [(x(caught) + x(POLL_PRESS)) / 2.0, y + s * 1.2],
            alpha(env.color("Gold"), 0.6),
            thin,
        ));
    }
    frame(if on { "FastPoll" } else { "SlowPoll" }, c)
}

/// A chat message: its writer's name, then its words.
pub fn chat_names(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let line = (h * 0.08).max(3.0);
    let mut c = Vec::new();
    for (k, (name, text, color)) in [(0.22f32, 0.42f32, "Accent"), (0.3, 0.3, "Gold"), (0.18, 0.5, "Attack.Line")]
        .into_iter()
        .enumerate()
    {
        let y = (k as f32 - 1.0) * h * 0.26;
        let x0 = -w * 0.44;
        c.push(piece(&format!("Name{k}"), [w * name, line], [x0 + w * name / 2.0, y], env.color(color), line / 2.0));
        let tx = x0 + w * name + w * 0.04;
        c.push(piece(&format!("Text{k}"), [w * text, line], [tx + w * text / 2.0, y], alpha(env.color("Text"), 0.8), line / 2.0));
    }
    frame("ChatNames", c)
}

/// The announcer's coarse words: a speech bubble with marks in it.
pub fn profanity(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let bw = w * 0.8;
    let bh = h * 0.5;
    let y = -h * 0.06;
    let mut c = vec![piece("Bubble", [bw, bh], [0.0, y], env.color("Plate2"), bh * 0.3)];
    c.extend(ring("Edge", [bw, bh], [0.0, y], 1.2, env.color("Line2")));
    let thick = (w * 0.03).max(1.5);
    c.push(bar("Tail", [-bw * 0.2, y + bh / 2.0 - 1.0], [-bw * 0.32, y + bh / 2.0 + h * 0.16], thick * 2.0, env.color("Plate2")));
    // A star, a grid and a zigzag.
    let s = bh * 0.22;
    let at = [-bw * 0.26, y];
    for k in 0..4 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let (sin, cos) = a.sin_cos();
        c.push(bar(&format!("Star{k}"), [at[0] - cos * s, at[1] - sin * s], [at[0] + cos * s, at[1] + sin * s], thick, env.color("Gold")));
    }
    for k in 0..2 {
        let dx = (k as f32 - 0.5) * s * 0.8;
        c.push(bar(&format!("GridV{k}"), [dx, y - s], [dx, y + s], thick, env.color("Danger")));
        c.push(bar(&format!("GridH{k}"), [-s, y + dx], [s, y + dx], thick, env.color("Danger")));
    }
    let zx = bw * 0.26;
    for k in 0..3 {
        let x = zx - s + k as f32 * s * 0.66;
        let (a, b) = if k % 2 == 0 { (y - s * 0.7, y + s * 0.7) } else { (y + s * 0.7, y - s * 0.7) };
        c.push(bar(&format!("Zig{k}"), [x, a], [x + s * 0.66, b], thick, env.color("Accent")));
    }
    frame("Profanity", c)
}
