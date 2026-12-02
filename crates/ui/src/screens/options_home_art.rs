//! The pictures of Settings' home's tiles (round PX-B,
//! `docs/plans/ui-levels.md`, section 27; round ST4's Mock G before it):
//! for five sections a drawing of its own of what the section holds, at
//! its current choice where it has one, from the game's own art where it
//! has it. Gameplay's (its arrows falling, Reverse's drawing), Look's (the
//! arrows' still) and This room's stay as they were (a row's card's
//! picture, `options_tree::Branch::picture`).
//!
//! - **Sound**: the volume's speaker at the level set (song select's own
//!   icon, `ui/volume.svg`) over a waveform in smooth curves, as loud as the
//!   level set.
//! - **Controls**: a controller (its D-pad and face buttons from the
//!   controller hints' art, `ui/controllers.png`) over the arrow keys as
//!   the footer's key caps draw them.
//! - **Songs**: song select's list in small: its rows' plates, banners,
//!   titles and the chosen row raised and outlined.
//! - **Battle**: Gameplay's tile's field with four small fields round it,
//!   as a stage shows its opponents, each with its life above it.
//! - **General**: the cursor chosen (its chooser's drawing), 語 (the
//!   language; `ui/language.svg`, the glyph's outline from the bundled
//!   Noto Sans CJK JP Bold, so it shows in every language) and an eye
//!   struck through (privacy).
//!
//! Each fills its picture `size` around its middle, as a chooser's
//! [`DrawFn`] does, with no words.

use std::rc::Rc;

use ddi_actor::curve::Style;
use ddi_actor::{Actor, GraphFill, Kind, Sprite};

use super::Env;
use super::chooser::DrawFn;
use super::data::OptionDef;
use super::frame;
use super::options_cards_art::{alpha, bar, piece, ring};
use crate::look::{call, quad};
use crate::screen::Cx;

/// Section `id`'s tile's drawing, from its rows (their values as chosen)
/// and, for a row's own card picture, `art_of`; `None` where the section
/// keeps a row's picture.
pub fn art(id: &str, rows: &[OptionDef], art_of: &dyn Fn(&str) -> Option<DrawFn>) -> Option<DrawFn> {
    match id {
        "Sound" => {
            // The volume's slider position, a hundredth a step.
            let p = rows
                .iter()
                .find(|o| o.is_home("volume"))
                .map_or(0.7, |o| o.index as f32 / 100.0);
            Some(Rc::new(move |env, size, cx| sound(env, size, p, cx)))
        }
        "Controls" => Some(Rc::new(controls)),
        "Songs" => Some(Rc::new(|env, size, _| songs(env, size))),
        "Multiplayer" => Some(Rc::new(battle)),
        "General" => {
            let cursor = art_of("cursor_style");
            Some(Rc::new(move |env, size, cx| general(env, size, cursor.as_ref(), cx)))
        }
        _ => None,
    }
}

/// A sprite of `source`'s cell `[u0, v0, u1, v1]`, `size` at `at`, tinted.
fn cell(source: &str, side: f32, uv: [f32; 4], size: [f32; 2], at: [f32; 2], color: [f32; 4], cx: &mut Cx) -> Actor {
    let mut s = Sprite::new(cx.texture(source, side), Vec::new(), size);
    s.custom = Some(uv);
    s.shape.hide_unloaded = true;
    let mut a = crate::look::named(Kind::Sprite(s), "");
    call(&mut a, "diffuse", &color);
    call(&mut a, "xy", &at);
    a
}

/// A still waveform `w` wide at `y`: a phrase of music, `reach` its
/// loudest half-height, in smooth curves (filled, and its edges).
fn wave(env: &Env, w: f32, y: f32, reach: f32, line: f32) -> Vec<Actor> {
    let n = 21;
    let v: Vec<f32> = (0..n)
        .map(|k| {
            let u = k as f32 / (n - 1) as f32;
            let beat = (u * 5.0 * std::f32::consts::PI).sin().abs();
            let ends = (u * std::f32::consts::PI).sin().powf(0.35);
            (0.5 + 0.38 * beat + 0.12 * (u * 13.0).sin()) * ends * reach
        })
        .collect();
    let x = [-w / 2.0, w / 2.0];
    let color = env.color("Accent");
    let mut out = Vec::new();
    let mut fill = crate::look::curve(
        "WaveFill",
        &v,
        x,
        Style {
            stroke: 0.0,
            fill: GraphFill::Mirrored,
            base: 0.0,
        },
        alpha(color, 0.3),
    );
    call(&mut fill, "y", &[y]);
    out.push(fill);
    let edge = Style {
        stroke: line,
        fill: GraphFill::None,
        base: 0.0,
    };
    let up: Vec<f32> = v.iter().map(|y| -y).collect();
    for (name, values) in [("WaveTop", up), ("WaveBottom", v)] {
        let mut c = crate::look::curve(name, &values, x, edge, color);
        call(&mut c, "y", &[y]);
        out.push(c);
    }
    out
}

/// Sound: the speaker at the level set over the music's waveform.
fn sound(env: &Env, [w, h]: [f32; 2], position: f32, cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    // The quick volume's own icon, its cell of the level (0 muted to 3).
    let level = crate::widgets::volume::icon_level(position) as f32;
    let s = (w * 0.62).min(h * 0.42);
    if let Some(source) = env.look.image("Volume.Icon") {
        let icon = cell(
            source,
            s * 4.0,
            [level / 4.0, 0.0, (level + 1.0) / 4.0, 1.0],
            [s, s],
            [0.0, -h * 0.2],
            env.color("Text"),
            cx,
        );
        c.push(icon);
    }
    // The waveform as loud as the level set (a decibel scale, as the
    // dial's): muted, the middle line alone.
    let gain = crate::state::settings::slider_to_volume(position);
    let reach = crate::state::sound_preview::shown(gain * 0.7) * h * 0.17;
    let y = h * 0.22;
    c.push(piece("Middle", [w * 0.86, 1.0], [0.0, y], alpha(env.color("Muted"), 0.7), 0.0));
    if reach > 0.5 {
        c.extend(wave(env, w * 0.86, y, reach, (h * 0.008).max(0.7)));
    }
    frame("SoundTile", c)
}

/// The controller atlas's cell of column `col` on row `row` (a family's,
/// unpressed: 0 the Xbox face buttons, 6 the plus-shaped D-pad).
fn pad_cell(col: usize, row: usize) -> [f32; 4] {
    [
        col as f32 / 29.0,
        row as f32 / 10.0,
        (col + 1) as f32 / 29.0,
        (row + 1) as f32 / 10.0,
    ]
}

/// Controls: a controller over the arrow keys.
fn controls(env: &Env, [w, h]: [f32; 2], cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    // The controller: a body and its grips, in the plates' colors.
    let bw = w * 0.94;
    let bh = bw * 0.5;
    let cy = -h * 0.17;
    let body = env.color("Plate2");
    let edge = env.color("Line2");
    for side in [-1.0f32, 1.0] {
        let mut grip = piece(&format!("Grip{side}"), [bw * 0.3, bh * 1.05], [side * bw * 0.31, cy + bh * 0.32], body, bw * 0.15);
        call(&mut grip, "rotationz", &[side * -18.0]);
        c.push(grip);
    }
    c.push(piece("Body", [bw, bh], [0.0, cy], body, bh * 0.42));
    let mut outline = quad("Outline", [bw, bh], edge);
    call(&mut outline, "cornerradius", &[bh * 0.42]);
    call(&mut outline, "outline", &[1.2]);
    call(&mut outline, "xy", &[0.0, cy]);
    c.push(outline);
    // Its D-pad and face buttons, the hints' own art.
    let source = "ui/controllers.png";
    let d = bh * 0.66;
    c.push(cell(source, 2048.0, pad_cell(12, 6), [d, d], [-bw * 0.25, cy], [1.0; 4], cx));
    let b = bh * 0.32;
    let face = [bw * 0.25, cy];
    for (col, [dx, dy]) in [(0usize, [0.0, 1.0]), (1, [1.0, 0.0]), (2, [-1.0, 0.0]), (3, [0.0, -1.0])] {
        c.push(cell(source, 2048.0, pad_cell(col, 0), [b, b], [face[0] + dx * b * 0.92, face[1] + dy * b * 0.92], [1.0; 4], cx));
    }
    // The arrow keys as the footer's caps draw them: Up over Left, Down,
    // Right.
    use crate::keycaps::{Arrow, Keycap, KeyboardKey};
    let key = |a| Keycap::Key(KeyboardKey::Arrow(a));
    let (mut up, _) = super::key_hint(env, "KeyUp", &[key(Arrow::Up)], "", cx);
    let (mut row, rw) = super::key_hint(env, "KeyRow", &[key(Arrow::Left), key(Arrow::Down), key(Arrow::Right)], "", cx);
    let k = (w * 0.86 / rw.max(1.0)).min(1.4);
    let cap = 22.0 * k;
    let ky = h * 0.3;
    // Each hint's middle at its place.
    for (a, y) in [(&mut up, ky - cap * 0.5), (&mut row, ky + cap * 0.5)] {
        call(a, "zoom", &[k]);
        call(a, "xy", &[0.0, y]);
    }
    c.push(up);
    c.push(row);
    frame("ControlsTile", c)
}

/// Songs: song select's list in small, its rows' parts in the look's
/// colors, the chosen one raised and outlined.
fn songs(env: &Env, [w, h]: [f32; 2]) -> Actor {
    let mut c = Vec::new();
    let n = 5;
    let gap = (h * 0.025).max(2.0);
    let row_h = (h - gap * (n as f32 + 0.5)) / (n as f32 + 0.25);
    let hues = ["Accent", "Gold", "Secondary", "Attack.Line", "Accent"];
    let mut y = -h / 2.0 + gap;
    for k in 0..n {
        let chosen = k == 2;
        let rh = if chosen { row_h * 1.25 } else { row_h };
        let at = [0.0, y + rh / 2.0];
        let rw = w * 0.96;
        let plate = env.color(if chosen { "Raised" } else { "Row" });
        c.push(piece(&format!("Row{k}"), [rw, rh], at, plate, (rh * 0.2).min(4.0)));
        if chosen {
            let mut o = quad(&format!("Chosen{k}"), [rw + 3.0, rh + 3.0], env.color("Accent"));
            call(&mut o, "cornerradius", &[(rh * 0.2).min(4.0) + 1.5]);
            call(&mut o, "outline", &[1.4]);
            call(&mut o, "xy", &at);
            c.push(o);
        }
        // Its banner at the left (a song's colors, faint), its title and
        // its artist beside it.
        let bh = rh * 0.62;
        let bw = (bh * 2.2).min(rw * 0.38);
        let bx = -rw / 2.0 + rh * 0.19 + bw / 2.0;
        c.push(piece(&format!("Banner{k}"), [bw, bh], [bx, at[1]], env.color("BannerEmpty"), 2.0));
        c.push(piece(&format!("Art{k}"), [bw * 0.7, bh * 0.5], [bx, at[1]], alpha(env.color(hues[k]), 0.45), 1.5));
        let tx = bx + bw / 2.0 + rh * 0.2;
        let room = rw / 2.0 - tx - rh * 0.2;
        let line = (rh * 0.13).max(1.6);
        let title = room * [0.86, 0.7, 0.92, 0.64, 0.8][k];
        c.push(piece(&format!("Title{k}"), [title, line], [tx + title / 2.0, at[1] - rh * 0.14], alpha(env.color("Text"), if chosen { 0.95 } else { 0.7 }), line / 2.0));
        let sub = title * 0.62;
        c.push(piece(&format!("Artist{k}"), [sub, line * 0.8], [tx + sub / 2.0, at[1] + rh * 0.16], env.color("Muted"), line / 2.0));
        y += rh + gap;
    }
    frame("SongsTile", c)
}

/// Battle: Gameplay's tile's field in the middle, four small fields round
/// it (two a side), each with its life above it.
fn battle(env: &Env, [w, h]: [f32; 2], cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    let field = |env: &Env, size: [f32; 2], cx: &mut Cx| -> Option<Actor> {
        let art = super::options_cards_art::switch("reverse", true)?;
        Some((art.draw?)(env, size, false, cx))
    };
    let life = |name: &str, width: f32, at: [f32; 2], share: f32, env: &Env| -> Vec<Actor> {
        let t = (width * 0.07).max(1.5);
        vec![
            piece(&format!("{name}.Track"), [width, t], at, env.color("Line2"), t / 2.0),
            piece(
                &format!("{name}.Life"),
                [width * share, t],
                [at[0] - width * (1.0 - share) / 2.0, at[1]],
                env.color("Accent"),
                t / 2.0,
            ),
        ]
    };
    // The play's own field.
    let mw = w * 0.5;
    let mh = h * 0.86;
    if let Some(mut f) = field(env, [mw, mh], cx) {
        call(&mut f, "y", &[h * 0.05]);
        c.push(f);
    }
    c.extend(life("Main", mw * 0.9, [0.0, -h * 0.43], 0.8, env));
    // The opponents', smaller, in their slots at each side.
    let sw = w * 0.21;
    let sh = h * 0.42;
    let lives = [0.55, 0.9, 0.3, 0.7];
    for (k, (side, row)) in [(-1.0f32, 0), (-1.0, 1), (1.0, 0), (1.0, 1)].into_iter().enumerate() {
        let x = side * (mw / 2.0 + w * 0.03 + sw / 2.0);
        let y = -h * 0.22 + row as f32 * h * 0.47;
        c.extend(ring(&format!("Mini{k}.Edge"), [sw + 2.0, sh], [x, y], 0.8, alpha(env.color("Line2"), 0.8)));
        if let Some(mut f) = field(env, [sw, sh * 0.92], cx) {
            call(&mut f, "xy", &[x, y + sh * 0.04]);
            f.base_alpha = 0.85;
            c.push(f);
        }
        c.extend(life(&format!("Mini{k}"), sw * 0.86, [x, y - sh / 2.0 + 2.5], lives[k], env));
    }
    frame("BattleTile", c)
}

/// General: the cursor chosen, the language's kanji and an eye struck
/// through (privacy).
fn general(env: &Env, [w, h]: [f32; 2], cursor: Option<&DrawFn>, cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    let s = (w * 0.46).min(h * 0.3);
    // 語, the language: our drawing of its outline (no text that may fall
    // back to another face).
    let kanji = cell(
        "ui/language.svg",
        s * 2.0,
        [0.0, 0.0, 1.0, 1.0],
        [s, s],
        [-w * 0.24, -h * 0.26],
        env.color("Secondary"),
        cx,
    );
    c.push(kanji);
    c.push(eye(env, s, [w * 0.24, -h * 0.26]));
    // The cursor chosen, as its chooser draws it.
    if let Some(draw) = cursor {
        let mut p = draw(env, [w, h * 0.56], cx);
        call(&mut p, "y", &[h * 0.2]);
        c.push(p);
    }
    frame("GeneralTile", c)
}

/// An eye `s` across at `at`, struck through: its lids in smooth curves,
/// its pupil, and a stroke across it.
fn eye(env: &Env, s: f32, at: [f32; 2]) -> Actor {
    let color = env.color("Secondary");
    let n = 9;
    let reach = s * 0.26;
    let lid: Vec<f32> = (0..n)
        .map(|k| {
            let t = k as f32 / (n - 1) as f32 * 2.0 - 1.0;
            (1.0 - t * t) * reach
        })
        .collect();
    let line = Style {
        stroke: (s * 0.045).max(0.8),
        fill: GraphFill::None,
        base: 0.0,
    };
    let x = [-s * 0.46, s * 0.46];
    let up: Vec<f32> = lid.iter().map(|y| -y).collect();
    let mut c = vec![
        crate::look::curve("LidTop", &up, x, line, color),
        crate::look::curve("LidBottom", &lid, x, line, color),
    ];
    let p = s * 0.3;
    c.push(piece("Pupil", [p, p], [0.0, 0.0], color, p / 2.0));
    // Struck through: the ground's gap, then the stroke.
    let a = [-s * 0.4, -s * 0.38];
    let b = [s * 0.4, s * 0.38];
    c.push(bar("Gap", a, b, s * 0.16, env.color("Preview")));
    c.push(bar("Slash", a, b, (s * 0.07).max(1.2), color));
    let mut f = frame("Eye", c);
    call(&mut f, "xy", &at);
    f
}
