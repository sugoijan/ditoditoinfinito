//! The switches' drawings round ST4 added (`docs/plans/ui-levels.md`,
//! section 24): every On/Off row at either level draws the thing it adds,
//! as `super::options_cards_art`'s first nine do, for its On/Off chooser's
//! tiles and its card alike. Each fills `size` around its middle, in the
//! look's colors, with no words; `on` matters only to a drawing of two
//! sides (Play or watch). The rows about what a play looks like are a
//! scene the game draws since round PX-A (`super::options_scenes`): their
//! drawings went.

use ddi_actor::Actor;

use super::Env;
use super::frame;
use super::options_cards_art::{alpha, bar, piece, ring};
use crate::screen::Cx;

/// An arrow of Single's lane `lane` (Left, Down, Up, Right), `s` across at
/// `at`: the game's own outline, as the touch controls and the start
/// menu's rain draw it.
pub fn arrow(lane: usize, s: f32, at: [f32; 2], color: [f32; 4], cx: &mut Cx) -> Actor {
    let layout = ddi_chart::Layout::dance_single();
    let texture = cx.texture(crate::touch_controls::glyphs::SOURCE, 256.0);
    let mut a = match crate::touch_controls::glyph(&layout, lane) {
        Some(g) => super::prompt_controls::glyph_sprite(g, texture, s, color),
        None => piece("", [s * 0.8, s * 0.8], [0.0, 0.0], color, s * 0.18),
    };
    crate::look::call(&mut a, "xy", &at);
    a
}

/// A small field (`lanes` lanes `w` wide) at `at`, its targets at its top.
fn mini_field(name: &str, env: &Env, [w, h]: [f32; 2], at: [f32; 2]) -> Vec<Actor> {
    let mut c = ring(name, [w, h], at, 1.2, env.color("Line2"));
    let lane = w / 4.0;
    for l in 0..4 {
        c.push(piece(
            &format!("{name}.T{l}"),
            [lane * 0.6, lane * 0.6],
            [at[0] - w / 2.0 + (l as f32 + 0.5) * lane, at[1] - h / 2.0 + lane * 0.6],
            env.color("Secondary"),
            lane * 0.12,
        ));
    }
    c
}

/// A shock: a violet diamond with a spark through it, `s` across.
fn shock(name: &str, env: &Env, s: f32, at: [f32; 2]) -> Vec<Actor> {
    let violet = env.color("Attack.Line");
    let mut d = piece(name, [s * 0.7, s * 0.7], at, violet, s * 0.1);
    crate::look::call(&mut d, "rotationz", &[45.0]);
    vec![
        d,
        bar(
            &format!("{name}.Spark"),
            [at[0] - s * 0.18, at[1] - s * 0.22],
            [at[0] + s * 0.18, at[1] + s * 0.22],
            (s * 0.1).max(1.2),
            env.color("Text"),
        ),
    ]
}

/// Attacks: a field's power sent to another's, shocks landing in its
/// lanes.
pub fn attacks(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let fw = w * 0.36;
    let fh = h * 0.7;
    let mut c = mini_field("From", env, [fw, fh], [-w * 0.3, h * 0.08]);
    c.extend(mini_field("To", env, [fw, fh], [w * 0.3, h * 0.08]));
    // The sender's power, full, along its field's top.
    c.push(piece(
        "Power",
        [fw, (h * 0.05).max(3.0)],
        [-w * 0.3, h * 0.08 - fh / 2.0 - h * 0.06],
        env.color("Attack.Line"),
        1.0,
    ));
    // The way the attack goes, over the top, its glow under it.
    let a = [-w * 0.18, -h * 0.34];
    let b = [w * 0.18, -h * 0.34];
    let thick = (w * 0.03).max(2.0);
    c.push(bar("Glow", a, b, thick * 3.0, alpha(env.color("Attack.Glow"), 0.5)));
    c.push(bar("Line", a, b, thick, env.color("Attack.Line")));
    c.push(bar("Head0", [b[0] - thick * 3.0, b[1] - thick * 2.5], b, thick, env.color("Attack.Line")));
    c.push(bar("Head1", [b[0] - thick * 3.0, b[1] + thick * 2.5], b, thick, env.color("Attack.Line")));
    // Shocks coming down the receiver's lanes.
    let lane = fw / 4.0;
    for (k, (l, y)) in [(0usize, 0.0), (2, 0.18), (3, -0.08)].into_iter().enumerate() {
        let x = w * 0.3 - fw / 2.0 + (l as f32 + 0.5) * lane;
        c.extend(shock(&format!("Shock{k}"), env, lane, [x, h * (0.1 + y)]));
    }
    frame("Attacks", c)
}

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

/// Play or watch: your own field with its notes (Play), or an eye over
/// the others' fields (Watch).
pub fn intent(env: &Env, [w, h]: [f32; 2], play: bool, _cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    if play {
        let fw = w * 0.86;
        let lane = fw / 4.0;
        let s = (lane * 0.9).min(h * 0.22);
        for l in 0..4 {
            let x = -fw / 2.0 + (l as f32 + 0.5) * lane;
            c.push(arrow(l, s, [x, -h / 2.0 + s * 0.62], alpha(env.color("Secondary"), 0.6), _cx));
        }
        for (k, (l, y)) in [(0usize, -0.04), (3, 0.14), (1, 0.32)].into_iter().enumerate() {
            let x = -fw / 2.0 + (l as f32 + 0.5) * lane;
            let color = env.color(if k == 0 { "Accent" } else { "Text" });
            c.push(arrow(l, s, [x, h * y], color, _cx));
        }
        return frame("Play", c);
    }
    // The others' fields, small, under an eye.
    for k in 0..3 {
        let x = (k as f32 - 1.0) * w * 0.3;
        c.extend(mini_field(&format!("Field{k}"), env, [w * 0.24, h * 0.42], [x, h * 0.22]));
    }
    let eye = [w * 0.42, h * 0.24];
    let ey = -h * 0.26;
    c.extend(ring("Eye", eye, [0.0, ey], (h * 0.025).max(1.4), env.color("Text")));
    let pupil = eye[1] * 0.62;
    c.push(piece("Pupil", [pupil, pupil], [0.0, ey], env.color("Accent"), pupil / 2.0));
    frame("Watch", c)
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

/// Pump's five panels, `s` a panel, around `at`: the corners and the
/// center, the center round.
fn pump_pad(env: &Env, s: f32, at: [f32; 2]) -> Vec<Actor> {
    let mut c = Vec::new();
    for (k, (dx, dy)) in [(-1.0f32, -1.0f32), (1.0, -1.0), (0.0, 0.0), (-1.0, 1.0), (1.0, 1.0)]
        .into_iter()
        .enumerate()
    {
        let centre = k == 2;
        c.push(piece(
            &format!("Panel{k}"),
            [s, s],
            [at[0] + dx * s * 1.05, at[1] + dy * s * 1.05],
            env.color(if centre { "Accent" } else { "Secondary" }),
            if centre { s / 2.0 } else { s * 0.18 },
        ));
    }
    c
}

/// Five lanes in a row, `s` a lane, around `at`: the middle one an
/// onigiri (round).
fn five_lanes(env: &Env, s: f32, at: [f32; 2]) -> Vec<Actor> {
    (0..5)
        .map(|k| {
            let centre = k == 2;
            piece(
                &format!("Lane{k}"),
                [s * 0.86, s * 0.86],
                [at[0] + (k as f32 - 2.0) * s, at[1]],
                env.color(if centre { "Accent" } else { "Secondary" }),
                if centre { s * 0.43 } else { s * 0.16 },
            )
        })
        .collect()
}

/// An arrow from `a` to `b`.
fn pointing(env: &Env, a: [f32; 2], b: [f32; 2], thick: f32) -> Vec<Actor> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.5);
    let (ux, uy) = (d[0] / len, d[1] / len);
    let head = thick * 3.0;
    let color = env.color("Muted");
    vec![
        bar("Arrow", a, b, thick, color),
        bar("ArrowA", [b[0] - ux * head - uy * head, b[1] - uy * head + ux * head], b, thick, color),
        bar("ArrowB", [b[0] - ux * head + uy * head, b[1] - uy * head - ux * head], b, thick, color),
    ]
}

/// Pump single's charts on 5 keys: the five panels, an arrow, five lanes
/// in a row (the center on the onigiri).
pub fn pump_on_five(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = (w * 0.13).min(h * 0.17);
    let mut c = pump_pad(env, s, [0.0, -h * 0.2]);
    c.extend(pointing(env, [0.0, h * 0.04], [0.0, h * 0.2], (w * 0.025).max(1.5)));
    c.extend(five_lanes(env, s * 1.05, [0.0, h * 0.34]));
    frame("PumpOnFive", c)
}

/// 5 keys' charts on Pump: five lanes in a row, an arrow, the five
/// panels (the onigiri on the center).
pub fn five_on_pump(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = (w * 0.13).min(h * 0.17);
    let mut c = five_lanes(env, s * 1.05, [0.0, -h * 0.34]);
    c.extend(pointing(env, [0.0, -h * 0.22], [0.0, -h * 0.06], (w * 0.025).max(1.5)));
    c.extend(pump_pad(env, s, [0.0, h * 0.22]));
    frame("FiveOnPump", c)
}

/// Charts without onigiri: five lanes with the onigiri, an arrow, four
/// lanes without it.
pub fn without_onigiri(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w * 0.16;
    let mut c = five_lanes(env, s, [0.0, -h * 0.26]);
    c.extend(pointing(env, [0.0, -h * 0.12], [0.0, h * 0.08], (w * 0.025).max(1.5)));
    for k in 0..4 {
        c.push(piece(
            &format!("Four{k}"),
            [s * 0.86, s * 0.86],
            [(k as f32 - 1.5) * s, h * 0.26],
            env.color("Secondary"),
            s * 0.16,
        ));
    }
    frame("WithoutOnigiri", c)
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

/// The debug overlay: a box in the corner, lines of numbers and a graph
/// of frame times.
pub fn debug(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let bw = w * 0.84;
    let bh = h * 0.72;
    let mut c = vec![piece("Box", [bw, bh], [0.0, 0.0], alpha(env.color("Plate2"), 0.9), 3.0)];
    let line = (h * 0.045).max(2.0);
    for (k, share) in [0.6f32, 0.45, 0.7].into_iter().enumerate() {
        let y = -bh * 0.36 + k as f32 * line * 2.2;
        c.push(piece(&format!("Line{k}"), [bw * share, line], [-bw * 0.42 + bw * share / 2.0, y], env.color("Secondary"), 1.0));
    }
    let n = 14;
    let base = bh * 0.38;
    for k in 0..n {
        let tall = [0.3f32, 0.32, 0.28, 0.3, 0.6, 0.31, 0.29, 0.3, 0.33, 0.3, 0.28, 0.45, 0.3, 0.29][k];
        let bh2 = bh * 0.4 * tall;
        let x = -bw * 0.42 + k as f32 * bw * 0.84 / (n - 1) as f32;
        let color = if tall > 0.4 { env.color("Danger") } else { env.color("Accent") };
        c.push(piece(&format!("Frame{k}"), [bw * 0.04, bh2], [x, base - bh2 / 2.0], color, 0.0));
    }
    frame("Debug", c)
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
