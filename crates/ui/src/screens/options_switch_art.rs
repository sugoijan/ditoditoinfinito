//! The switches' drawings round ST4 added (`docs/plans/ui-levels.md`,
//! section 24): every On/Off row at either level draws the thing it adds,
//! as `super::options_cards_art`'s first nine do, for its On/Off chooser's
//! tiles and its card alike. Each fills `size` around its middle, in the
//! look's colors, with no words; `on` matters only to a drawing of two
//! sides (Play or watch).

use ddi_actor::Actor;

use super::Env;
use super::frame;
use super::options_cards_art::{alpha, bar, hand, piece, ring};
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

/// A target's outline (a receptor), `s` across at `at`.
fn target(name: &str, s: f32, at: [f32; 2], env: &Env) -> Vec<Actor> {
    ring(name, [s, s], at, (s * 0.06).max(1.2), env.color("Secondary"))
}

/// A field of `lanes` lanes `w` wide, its targets at `y`.
fn targets(env: &Env, lanes: usize, w: f32, x0: f32, y: f32) -> (Vec<Actor>, f32) {
    let lane = w / lanes as f32;
    let s = lane * 0.78;
    let mut c = Vec::new();
    for l in 0..lanes {
        c.extend(target(
            &format!("Target{l}"),
            s,
            [x0 - w / 2.0 + (l as f32 + 0.5) * lane, y],
            env,
        ));
    }
    (c, lane)
}

/// A press that hits no note counts: a target pressed (lit) with no note
/// near it, a piece of the life gone.
pub fn boos(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    let gauge = [w * 0.8, (h * 0.09).max(4.0)];
    let gy = -h * 0.34;
    c.extend(ring("Gauge", gauge, [0.0, gy], 1.4, env.color("Line2")));
    let full = gauge[0] - 4.0;
    c.push(piece(
        "Life",
        [full * 0.62, gauge[1] - 4.0],
        [-full / 2.0 + full * 0.31, gy],
        env.color("Accent"),
        0.0,
    ));
    c.push(piece(
        "Lost",
        [full * 0.14, gauge[1] - 4.0],
        [-full / 2.0 + full * 0.69, gy],
        env.color("Danger"),
        0.0,
    ));
    let (t, lane) = targets(env, 4, w * 0.92, 0.0, h * 0.3);
    c.extend(t);
    // The second lane pressed: its target lit, a flash above it.
    let x = -w * 0.46 + 1.5 * lane;
    let s = lane * 0.78;
    c.push(piece("Pressed", [s * 0.86, s * 0.86], [x, h * 0.3], alpha(env.color("Danger"), 0.55), s * 0.16));
    for k in 0..3 {
        let a = (k as f32 - 1.0) * 0.5;
        c.push(bar(
            &format!("Flash{k}"),
            [x + a * s * 0.4, h * 0.3 - s * 0.62],
            [x + a * s * 0.9, h * 0.3 - s * 1.1],
            (s * 0.08).max(1.5),
            env.color("Danger"),
        ));
    }
    frame("Boos", c)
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

/// The timing error of each hit: a note on its target, under it a bar
/// with the beat's middle marked and the hit a little early of it.
pub fn deltas(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w * 0.3;
    let mut c = target("Target", s, [0.0, -h * 0.16], env);
    c.push(piece("Note", [s * 0.8, s * 0.8], [0.0, -h * 0.16], env.color("Accent"), s * 0.18));
    let track = [w * 0.8, (h * 0.03).max(2.0)];
    let y = h * 0.26;
    c.push(piece("Scale", track, [0.0, y], env.color("Line2"), track[1] / 2.0));
    c.push(piece("Middle", [2.0, h * 0.14], [0.0, y], env.color("Secondary"), 0.0));
    c.push(piece("Hit", [(w * 0.05).max(3.0), h * 0.18], [-w * 0.16, y], env.color("Gold"), 1.5));
    frame("Deltas", c)
}

/// Receptor snap: a note exactly on its target, the places it would have
/// been drawn a frame before and after faint above and below.
pub fn snap(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w * 0.42;
    let mut c = Vec::new();
    for (k, dy) in [-0.22f32, 0.22].into_iter().enumerate() {
        c.push(piece(
            &format!("Ghost{k}"),
            [s * 0.8, s * 0.8],
            [0.0, h * dy],
            alpha(env.color("Text"), 0.22),
            s * 0.18,
        ));
    }
    c.extend(target("Target", s, [0.0, 0.0], env));
    c.push(piece("Note", [s * 0.8, s * 0.8], [0.0, 0.0], env.color("Accent"), s * 0.18));
    // Two marks from the faint places to the target.
    let thick = (w * 0.03).max(1.5);
    for (k, from) in [-0.34f32, 0.34].into_iter().enumerate() {
        c.push(bar(
            &format!("To{k}"),
            [s * 0.75, h * from],
            [s * 0.75, h * from * 0.4],
            thick,
            env.color("Muted"),
        ));
    }
    frame("Snap", c)
}

/// A strip of film, `size` at `at`: its frame, its sprocket holes, a
/// picture in it.
fn film(name: &str, env: &Env, [w, h]: [f32; 2], at: [f32; 2], tint: [f32; 4]) -> Vec<Actor> {
    let mut c = vec![piece(name, [w, h], at, env.color("Plate2"), 3.0)];
    c.push(piece(&format!("{name}.Picture"), [w * 0.72, h * 0.62], at, tint, 2.0));
    for k in 0..4 {
        let x = at[0] - w * 0.36 + k as f32 * w * 0.24;
        for (j, y) in [-0.42f32, 0.42].into_iter().enumerate() {
            c.push(piece(
                &format!("{name}.Hole{k}.{j}"),
                [w * 0.08, h * 0.08],
                [x, at[1] + h * y],
                env.color("Line2"),
                1.0,
            ));
        }
    }
    c
}

/// Random movies: films one behind another, a new one coming to the
/// front.
pub fn movies(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let size = [w * 0.62, h * 0.42];
    let mut c = Vec::new();
    for (k, (dx, dy, tint)) in [
        (-0.14, -0.2, alpha(env.color("Muted"), 0.6)),
        (0.0, 0.0, alpha(env.color("Secondary"), 0.7)),
        (0.14, 0.2, alpha(env.color("Accent"), 0.85)),
    ]
    .into_iter()
    .enumerate()
    {
        let mut f = frame(&format!("Film{k}"), film(&format!("F{k}"), env, size, [w * dx, h * dy], tint));
        crate::look::call(&mut f, "rotationz", &[(k as f32 - 1.0) * 6.0]);
        c.push(f);
    }
    frame("Movies", c)
}

/// The generated background over a song's own picture: a picture (hills
/// and a sun) with the music's lines across it.
pub fn over_pictures(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let pw = w * 0.84;
    let ph = h * 0.6;
    let mut c = vec![piece("Picture", [pw, ph], [0.0, 0.0], env.color("Plate2"), 3.0)];
    c.push(piece("Sun", [ph * 0.26, ph * 0.26], [pw * 0.26, -ph * 0.2], env.color("Gold"), ph * 0.13));
    let thick = (h * 0.04).max(2.0);
    c.push(bar("Hill0", [-pw * 0.42, ph * 0.38], [-pw * 0.1, -ph * 0.1], thick, env.color("Secondary")));
    c.push(bar("Hill1", [-pw * 0.1, -ph * 0.1], [pw * 0.2, ph * 0.38], thick, env.color("Secondary")));
    // The lines, drawn over it.
    for (k, (y, color)) in [(-0.3f32, "Accent"), (0.0, "Attack.Line"), (0.28, "Accent")]
        .into_iter()
        .enumerate()
    {
        let y0 = ph * y;
        c.push(bar(
            &format!("Line{k}"),
            [-pw * 0.48, y0 + ph * 0.08],
            [pw * 0.48, y0 - ph * 0.08],
            (thick * 0.8).max(1.5),
            alpha(env.color(color), 0.85),
        ));
    }
    frame("OverPictures", c)
}

/// A mine, its spikes round it, `s` across at `at`.
fn mine(env: &Env, s: f32, at: [f32; 2]) -> Vec<Actor> {
    let mut c = vec![piece("Mine", [s * 0.62, s * 0.62], at, env.color("Danger"), s * 0.31)];
    let thick = (s * 0.08).max(1.4);
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        let (sin, cos) = a.sin_cos();
        c.push(bar(
            &format!("Spike{k}"),
            [at[0] + cos * s * 0.3, at[1] + sin * s * 0.3],
            [at[0] + cos * s * 0.48, at[1] + sin * s * 0.48],
            thick,
            env.color("Danger"),
        ));
    }
    c
}

/// Waves going out from `at`, larger as they go (a sound).
fn waves(env: &Env, at: [f32; 2], w: f32, h: f32) -> Vec<Actor> {
    let thick = (w * 0.045).max(2.0);
    let mut c = Vec::new();
    for k in 0..3 {
        let x = at[0] + k as f32 * w * 0.12;
        let r = h * (0.08 + 0.06 * k as f32);
        let color = alpha(env.color("Text"), 0.9 - 0.22 * k as f32);
        c.push(bar(&format!("Wave{k}.Up"), [x, at[1] - r], [x + r * 0.45, at[1]], thick, color));
        c.push(bar(&format!("Wave{k}.Down"), [x + r * 0.45, at[1]], [x, at[1] + r], thick, color));
    }
    c
}

/// A sound when a mine is stepped on: the mine, sound going out from it.
pub fn mine_sound(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w * 0.36;
    let mut c = mine(env, s, [-w * 0.2, 0.0]);
    c.extend(waves(env, [-w * 0.2 + s * 0.62, 0.0], w, h));
    frame("MineSound", c)
}

/// Controllers read every millisecond: a controller under a close comb of
/// ticks.
pub fn fast_poll(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let body = [w * 0.62, h * 0.24];
    let y = h * 0.16;
    let mut c = vec![
        piece("Body", body, [0.0, y], env.color("Secondary"), body[1] * 0.45),
        piece("GripL", [body[1] * 0.9, body[1] * 1.3], [-body[0] * 0.38, y + body[1] * 0.35], env.color("Secondary"), body[1] * 0.45),
        piece("GripR", [body[1] * 0.9, body[1] * 1.3], [body[0] * 0.38, y + body[1] * 0.35], env.color("Secondary"), body[1] * 0.45),
        piece("Pad", [body[1] * 0.4, body[1] * 0.4], [-body[0] * 0.22, y], env.color("Plate2"), 1.5),
        piece("Button", [body[1] * 0.32, body[1] * 0.32], [body[0] * 0.22, y], env.color("Accent"), body[1] * 0.16),
    ];
    let n = 12;
    for k in 0..n {
        let x = -w * 0.4 + k as f32 * w * 0.8 / (n - 1) as f32;
        let tall = if k % 4 == 0 { 0.16 } else { 0.1 };
        c.push(piece(&format!("Tick{k}"), [(w * 0.012).max(1.2), h * tall], [x, -h * 0.3], env.color("Accent"), 0.0));
    }
    frame("FastPoll", c)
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

/// No stretch: two pads side by side, a combination across both (its far
/// note faint, left out) outlined as Limit jumps outlines what it changes.
pub fn no_stretch(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let fw = w * 0.92;
    let (mut c, lane) = targets(env, 8, fw, 0.0, -h * 0.3);
    let s = lane * 0.76;
    let y = h * 0.14;
    let near = -fw / 2.0 + 0.5 * lane;
    let far = -fw / 2.0 + 7.5 * lane;
    c.push(piece("Near", [s, s], [near, y], env.color("Accent"), s * 0.18));
    c.push(piece("Far", [s, s], [far, y], alpha(env.color("Text"), 0.22), s * 0.18));
    let ring_w = far - near + lane;
    c.extend(ring("Outline", [ring_w, lane * 1.1], [0.0, y], (lane * 0.08).max(1.2), env.color("Chooser.Simplified")));
    frame("NoStretch", c)
}

/// The hand in a Battle stage: the hand on its mat, the others' small
/// fields at each side.
pub fn hand_in_battle(env: &Env, [w, h]: [f32; 2], on: bool, _cx: &mut Cx) -> Actor {
    let mut c = mini_field("Left", env, [w * 0.2, h * 0.5], [-w * 0.38, -h * 0.1]);
    c.extend(mini_field("Right", env, [w * 0.2, h * 0.5], [w * 0.38, -h * 0.1]));
    let mut hand = hand(env, [w * 0.6, h], on, _cx);
    hand.name = "Hand".into();
    c.push(hand);
    frame("HandInBattle", c)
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

/// An arrow (a chevron pointing up), `s` across at `at`.
fn chevron(name: &str, s: f32, at: [f32; 2], thick: f32, color: [f32; 4]) -> Vec<Actor> {
    let tip = [at[0], at[1] - s * 0.36];
    vec![
        bar(&format!("{name}.L"), [at[0] - s * 0.4, at[1] + s * 0.1], tip, thick, color),
        bar(&format!("{name}.R"), [at[0] + s * 0.4, at[1] + s * 0.1], tip, thick, color),
        bar(&format!("{name}.Stem"), [at[0], at[1] + s * 0.42], tip, thick, color),
    ]
}

/// Each note charged by its timing: arrows of a phrase, each glowing more
/// as it nears its beat.
pub fn charge(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w * 0.36;
    let mut c = Vec::new();
    for (k, (y, glow)) in [(-0.28f32, 0.2f32), (0.02, 0.5), (0.3, 0.9)].into_iter().enumerate() {
        let at = [0.0, h * y];
        c.push(piece(&format!("Glow{k}"), [s * (0.8 + glow * 0.5), s * (0.8 + glow * 0.5)], at, alpha(env.color("Accent"), 0.15 + 0.35 * glow), s * 0.4));
        c.extend(chevron(&format!("Arrow{k}"), s * 0.8, at, (s * 0.12).max(1.5), env.color("Text")));
    }
    frame("Charge", c)
}

/// The onigiri note: a rice ball, its band of nori.
pub fn onigiri(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w.min(h) * 0.62;
    let mut ball = piece("Ball", [s, s * 0.92], [0.0, 0.0], env.color("Text"), s * 0.42);
    crate::look::call(&mut ball, "zoomy", &[1.0]);
    let band = piece("Nori", [s * 0.5, s * 0.36], [0.0, s * 0.24], env.color("Plate2"), s * 0.06);
    frame("Onigiri", vec![ball, band])
}

/// Shock arrows: an arrow drawn violet, a spark through it.
pub fn shock_arrows(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w.min(h) * 0.62;
    let violet = env.color("Attack.Line");
    let mut c = vec![piece("Glow", [s, s], [0.0, 0.0], alpha(env.color("Attack.Glow"), 0.45), s * 0.3)];
    c.extend(chevron("Arrow", s, [0.0, 0.0], (s * 0.12).max(1.5), violet));
    c.push(bar("Spark0", [-s * 0.2, -s * 0.05], [0.0, s * 0.08], (s * 0.06).max(1.2), env.color("Text")));
    c.push(bar("Spark1", [0.0, s * 0.08], [s * 0.2, -s * 0.05], (s * 0.06).max(1.2), env.color("Text")));
    frame("ShockArrows", c)
}

/// A burst on a target: its rays out from it, `s` across at `at`, turned
/// by `turn` degrees.
fn burst(name: &str, env: &Env, s: f32, at: [f32; 2], turn: f32, color: [f32; 4]) -> Vec<Actor> {
    let thick = (s * 0.07).max(1.4);
    let mut c = target(&format!("{name}.Target"), s * 0.6, at, env);
    for k in 0..8 {
        let a = (k as f32 * 45.0 + turn).to_radians();
        let (sin, cos) = a.sin_cos();
        let (r0, r1) = (s * 0.36, s * if k % 2 == 0 { 0.6 } else { 0.5 });
        c.push(bar(
            &format!("{name}.Ray{k}"),
            [at[0] + cos * r0, at[1] + sin * r0],
            [at[0] + cos * r1, at[1] + sin * r1],
            thick,
            color,
        ));
    }
    c
}

/// Explosions: a hit's burst on its target.
pub fn explosions(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w.min(h) * 0.8;
    frame("Explosions", burst("Burst", env, s, [0.0, 0.0], 0.0, env.color("Gold")))
}

/// The receptors' insides filled.
pub fn receptor_fill(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let lane = w * 0.92 / 2.0;
    let s = (lane * 0.78).min(h * 0.6);
    let mut c = Vec::new();
    for l in 0..2 {
        let x = (l as f32 - 0.5) * lane;
        c.push(piece(&format!("Fill{l}"), [s, s], [x, 0.0], alpha(env.color("Accent"), 0.4), s * 0.18));
        c.extend(target(&format!("Target{l}"), s, [x, 0.0], env));
    }
    frame("ReceptorFill", c)
}

/// Bursts that vary: three, each turned and sized its own way.
pub fn hit_variation(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w * 0.32;
    let mut c = Vec::new();
    for (k, (turn, scale, y)) in [(0.0f32, 1.0f32, -0.24f32), (20.0, 0.8, 0.02), (35.0, 1.1, 0.28)]
        .into_iter()
        .enumerate()
    {
        let x = (k as f32 - 1.0) * w * 0.28;
        c.extend(burst(&format!("Burst{k}"), env, s * scale, [x, h * y], turn, env.color(if k == 1 { "Accent" } else { "Gold" })));
    }
    frame("HitVariation", c)
}
