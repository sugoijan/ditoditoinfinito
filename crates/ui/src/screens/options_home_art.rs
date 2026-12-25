//! The pictures of Settings' home's tiles (round PX-B,
//! plan `ui-levels`, section 27; round ST4's Mock G before it;
//! round PX-E, section 30): for four sections a drawing of its own of what
//! the section holds, at its current choice where it has one, from the
//! game's own art where it has it; for three the game's own render, a
//! still asked of the shell's stills ([`home_still`]). This room's stays a
//! row's card's picture (`options_tree::Branch::picture`).
//!
//! - **Gameplay** (a still): the play's field in the player's skin and
//!   settings, a stream of notes reaching the receptors.
//! - **Look** (stills): [`LOOK_SKINS`] bundled skins' showcases of the same
//!   notes on Single, the player's first, cut by the 2D pass a lane each.
//! - **Sound**: the volume's speaker at the level set (song select's own
//!   icon, `ui/volume.svg`) over a waveform in smooth curves, as loud as the
//!   level set.
//! - **Controls**: a controller (its D-pad and face buttons from the
//!   controller hints' art, `ui/controllers.png`; its body one shaded
//!   silhouette, `ui/controller.svg`, round PX-F) over the arrow keys as the footer's key caps draw
//!   them.
//! - **Songs**: song select's list in small, its rows placed and faded on
//!   the list's own curve round the chosen one (`look::wheel`, the theme's
//!   `Wheel.*`): plates, banners, titles, the chosen row raised and
//!   outlined.
//! - **Battle**: a field among four small ones, as a stage shows its
//!   opponents, each with its life above it; the field the game's still
//!   of a play in the player's skin (`home.Multiplayer`), the small ones
//!   four moments of a calmer play, one still (`home.Multiplayer.others`).
//! - **General**: three rows by two columns on the picture's uniform
//!   ground (round PX-F: no board of squares): 語 top right (the language; `ui/language.svg`,
//!   the glyph's outline from the bundled Noto Sans CJK JP Bold, so it
//!   shows in every language), the cursor chosen middle left (its
//!   chooser's drawing), an eye struck through bottom right (privacy).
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
use super::options_cards_art::{alpha, bar, piece};
use crate::controller_hints;
use crate::look::call;
use crate::screen::Cx;

/// Look's tile: how many skins it shows, a lane each (Single's four),
/// the player's first (round PX-E: by lanes read better than by bands
/// across the picture, which cut the notes in two).
pub const LOOK_SKINS: usize = 4;

/// The bundled skins Look's tile shows beside the player's, in this
/// order (those the player's is not), as far as [`LOOK_SKINS`] goes:
/// skins unlike each other and the default (flat, layered, outlined).
const LOOK_OTHERS: [&str; 5] = ["Dake", "Peters-DDR", "DanOni", "Delta", "Alpha-Arrows"];

/// Gameplay's tile's still: its natural size.
pub const GAMEPLAY_PICTURE: [f32; 2] = [200.0, 300.0];

/// Battle's tile's fields' still: its natural size (a field narrower than
/// Gameplay's, the miniatures' shape).
pub const BATTLE_PICTURE: [f32; 2] = [100.0, 270.0];

/// Battle's tile's opponents' still: four fields side by side, each a
/// cell of [`BATTLE_PICTURE`]'s size, one still for the four.
pub const BATTLE_OTHERS: [f32; 2] = [4.0 * BATTLE_PICTURE[0], BATTLE_PICTURE[1]];

/// The opponents' fields' scroll speed (theirs, not the player's).
const OTHERS_SPEED: f64 = 4.0;

/// Seconds between the opponents' fields' moments of their play.
const OTHERS_APART: f64 = 1.3 * 60.0 / 150.0;

/// The home's tiles' stills the game draws (round PX-E), asked by a name
/// of their own through the shell's pictures (`options_choosers::card`):
/// `home.Gameplay`, the play's field in the player's skin and settings, a
/// stream of notes reaching the receptors (Reverse as chosen); and
/// `home.Multiplayer`, the same play in a narrower field for Battle's
/// tile's own field, and `home.Multiplayer.others` its opponents'
/// ([`opponents_scene`]); `home.Look.<k>`, Look's skins' showcase of notes on Single (0 the
/// player's skin, then the others of [`LOOK_OTHERS`]).
pub fn home_still(model: &super::options_model::OptionsModel, id: &str) -> Option<super::options::CardPicture> {
    use super::chooser::Tile;
    let tile = |picture| Tile {
        group: 0,
        value: 0,
        label: String::new(),
        note: String::new(),
        key: String::new(),
        picture,
    };
    if id == "home.Multiplayer.others" {
        let (mut settings, _) = super::options_scenes::scene_of("reverse", model.settings.clone())?;
        // Spread out, so that a few notes read in a field a fifth of the
        // tile wide.
        settings.speed = OTHERS_SPEED;
        let picture = super::chooser::StillPicture::scene(settings, opponents_scene(), None);
        return Some(super::options::CardPicture::Tile(tile(picture), BATTLE_OTHERS));
    }
    if id == "home.Multiplayer" {
        let (settings, mut scene) = super::options_scenes::scene_of("reverse", model.settings.clone())?;
        scene.framing = ddi_engine::demo::scene::Framing::Field {
            lane: 0.245,
            at: 0.5,
            receptors: 0.07,
            hud: false,
        };
        let picture = super::chooser::StillPicture::scene(settings, scene, None);
        return Some(super::options::CardPicture::Tile(tile(picture), BATTLE_PICTURE));
    }
    if id == "home.Gameplay" {
        let (settings, scene) = super::options_scenes::scene_of("reverse", model.settings.clone())?;
        let picture = super::chooser::StillPicture::scene(settings, scene, None);
        return Some(super::options::CardPicture::Tile(tile(picture), GAMEPLAY_PICTURE));
    }
    let k: usize = id.strip_prefix("home.Look.")?.parse().ok()?;
    let mut settings = match k {
        0 => model.settings.clone(),
        k => model.preview_settings_with("noteskin", look_skin(model, k)?),
    };
    // On Single's four lanes, whatever the player plays, so that the
    // skins' lanes line up.
    settings.style = "dance-single".into();
    let picture = super::options_choosers::showcase_in(settings, false, super::options_choosers::ARROWS_PICTURE);
    Some(super::options::CardPicture::Tile(tile(picture), super::options_choosers::ARROWS_PICTURE))
}

/// Battle's tile's opponents: a calmer play than the player's stream
/// (quarter notes and eighths' rests, a jump now and then, taps alone: a
/// hold's body is a blob at their size; nothing repeating within the
/// loop), drawn as a strip of four frames of it [`OTHERS_APART`]
/// seconds apart, a cell an opponent: four plays of the same chart at
/// other places in it, one still.
fn opponents_scene() -> ddi_engine::demo::scene::Scene {
    use ddi_engine::demo::scene::{BEAT as B, Framing, Scene};
    let notes = super::options_battle::others();
    let presses = Scene::hit_all(&notes, &[]);
    let from = 4 * B;
    let framing = Framing::Strip {
        frames: 4,
        lane: 0.245,
        at: 0.5,
        receptors: 0.07,
        pane: 0.0,
    };
    let mut sc = Scene::new(150.0, notes, presses, 8 * B, from + 5 * B, framing);
    sc.from = from;
    sc.fps = 1.0 / OTHERS_APART;
    sc
}

/// The Arrows row's value of Look's tile's `k`th other skin (from 1),
/// `None` past them.
fn look_skin(model: &super::options_model::OptionsModel, k: usize) -> Option<usize> {
    if k == 0 || k >= LOOK_SKINS {
        return None;
    }
    let player = model.settings.noteskin.as_deref().unwrap_or(crate::state::settings::INFINITO);
    let keys: Vec<(usize, String)> = (1..).map_while(|i| model.arrows_skin(i).map(|key| (i, key))).collect();
    LOOK_OTHERS
        .iter()
        .map(|name| ddi_noteskin::bundled::key("dance", name, true))
        .filter(|key| key != player)
        .filter_map(|key| keys.iter().find(|(_, k)| *k == key).map(|(i, _)| *i))
        .nth(k - 1)
}

/// Section `id`'s tile's drawing, from its rows (their values as
/// chosen); `None` where the section keeps a row's picture.
pub fn art(id: &str, rows: &[OptionDef]) -> Option<DrawFn> {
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
        "General" => {
            // The cursor chosen alone, at its size, as large as its place
            // allows (not its card's picture, which since round PX-L
            // shows it over a button).
            let cursor: Option<DrawFn> = rows.iter().find(|o| o.is_home("cursor_style")).map(|o| {
                let style = super::options_model::cursor_at(o.index);
                let px = rows
                    .iter()
                    .find(|o| o.is_home("cursor_size"))
                    .map_or(crate::state::settings::Settings::default().cursor_size, |o| (o.index.min(48) + 16) as f32);
                let draw: DrawFn = Rc::new(move |env, size, cx| {
                    super::options_choosers::draw_cursor_at(env, style, px, size, 0.0, true, cx)
                });
                draw
            });
            Some(Rc::new(move |env, size, cx| general(env, size, cursor.as_ref(), cx)))
        }
        _ => None,
    }
}

/// A sprite of `source`'s cell `[u0, v0, u1, v1]`, `size` at `at`, tinted.
fn cell(source: &str, side: f32, uv: [f32; 4], size: [f32; 2], at: [f32; 2], color: [f32; 4], cx: &mut Cx) -> Actor {
    cell_of(cx.texture(source, side), uv, size, at, color)
}

/// [`cell`] of an image already asked for.
fn cell_of(texture: u32, uv: [f32; 4], size: [f32; 2], at: [f32; 2], color: [f32; 4]) -> Actor {
    let mut s = Sprite::new(texture, Vec::new(), size);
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

/// The images files give the home's drawings, at the sides they ask for
/// them ([`Cx::texture`]'s, virtual pixels) in a picture of `size`
/// (round VF): Sound's speaker, Controls' controller, General's 語. A
/// shell loads them with the home's stills (`options::ahead::Planner::
/// images`), so they are in on Settings' first frame.
pub(super) fn images(env: &Env, size: [f32; 2]) -> Vec<(String, f32)> {
    let mut v = Vec::new();
    if let Some(source) = env.look.image("Volume.Icon") {
        v.push((source.to_string(), speaker_side(size) * 4.0));
    }
    v.push(("ui/controller.svg".to_string(), controller_width(size) * 2.0));
    v.push(("ui/language.svg".to_string(), language_side(size) * 2.0));
    v
}

/// Sound's speaker's side in a picture of `[w, h]`.
fn speaker_side([w, h]: [f32; 2]) -> f32 {
    (w * 0.62).min(h * 0.42)
}

/// Controls' controller's width in a picture of `[w, h]`.
fn controller_width([w, _]: [f32; 2]) -> f32 {
    w * 0.9
}

/// General's board's square, and its 語's side, in a picture of `[w, h]`.
fn board_square([w, h]: [f32; 2]) -> f32 {
    let rows = 6 / BOARD_COLUMNS;
    (w / BOARD_COLUMNS as f32).min(h / rows as f32).floor()
}

fn language_side(size: [f32; 2]) -> f32 {
    board_square(size) * 0.62
}

/// Sound: the speaker at the level set over the music's waveform.
fn sound(env: &Env, [w, h]: [f32; 2], position: f32, cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    // The quick volume's own icon, its cell of the level (0 muted to 3).
    let level = crate::widgets::volume::icon_level(position) as f32;
    let s = speaker_side([w, h]);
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

/// The controller body's picture (`assets/ui/controller.svg`, made by
/// the controller hints' art study): its box's width and height in its
/// own units (the wall under the face included), and the middles of its
/// D-pad and face buttons there.
const CONTROLLER_BOX: [f32; 2] = [200.0, 141.0];
const CONTROLLER_DPAD: [f32; 2] = [60.0, 50.0];
const CONTROLLER_FACE: [f32; 2] = [140.0, 50.0];

/// A controller `width` across, its picture's middle at `at` (round PX-F):
/// one body, its shoulders and grips joined by their tangents and shaded
/// as the keycaps are (a lighter top face over a darker wall), with the
/// controller hints' own D-pad and face buttons (`ui/controllers.png`)
/// on it. Its height is `width` × [`controller_height`].
pub(super) fn controller(env: &Env, name: &str, width: f32, at: [f32; 2], cx: &mut Cx) -> Actor {
    let [bw, bh] = CONTROLLER_BOX;
    let k = width / bw;
    let place = |p: [f32; 2]| [at[0] + (p[0] - bw / 2.0) * k, at[1] + (p[1] - bh / 2.0) * k];
    let mut c = vec![cell("ui/controller.svg", width * 2.0, [0.0, 0.0, 1.0, 1.0], [width, bh * k], at, [1.0; 4], cx)];
    let d = 58.0 * k;
    // At the side its largest part, the D-pad, needs in a layout drawn at
    // the screen's zoom.
    let zoom = super::narrow_fit(env, cx.viewport().screen).1;
    let sheet = cx.atlas_texture(
        controller_hints::SHEET,
        controller_hints::sheet_side(d) * zoom,
    );
    c.push(cell_of(
        sheet,
        pad_cell(12, 6),
        [d, d],
        place(CONTROLLER_DPAD),
        [1.0; 4],
    ));
    // The face buttons in a tight diamond, as a controller has them.
    let b = 30.0 * k;
    let face = place(CONTROLLER_FACE);
    for (col, [dx, dy]) in [(0usize, [0.0, 1.0]), (1, [1.0, 0.0]), (2, [-1.0, 0.0]), (3, [0.0, -1.0])] {
        c.push(cell_of(sheet, pad_cell(col, 0), [b, b], [face[0] + dx * b * 0.76, face[1] + dy * b * 0.76], [1.0; 4]));
    }
    frame(name, c)
}

/// A [`controller`]'s height over its width.
pub(super) fn controller_height() -> f32 {
    CONTROLLER_BOX[1] / CONTROLLER_BOX[0]
}

/// Controls: a controller over the arrow keys.
fn controls(env: &Env, [w, h]: [f32; 2], cx: &mut Cx) -> Actor {
    let bw = controller_width([w, h]);
    let mut c = vec![controller(
        env,
        "Controller",
        bw,
        [0.0, -h * 0.19 + bw * 0.12],
        cx,
    )];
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

/// Songs: song select's list in small, placed by the list's own wheel
/// (`look::wheel`, the look's `Select.Wheel.*` rows: each row's drift
/// right and fade by its distance from the chosen one, the chosen one
/// taller, raised and outlined), its rows' parts in the look's colors.
fn songs(env: &Env, size: [f32; 2]) -> Actor {
    let (rows, _) = song_list(env, size, "Accent", 3);
    frame("SongsTile", rows)
}

/// Song select's list in small, `size` around its middle, `reach` rows
/// either side of the chosen one (outlined in `outline`): the rows' actors,
/// and each row's middle and size by its distance from the chosen one
/// (`-reach..=reach`), for marks placed beside them (round PX-F: Songs'
/// tile and a room's Song choice draw the same list).
pub(super) fn song_list(env: &Env, [w, h]: [f32; 2], outline: &str, reach: i32) -> (Vec<Actor>, Vec<(i32, [f32; 4])>) {
    let look = &*env.look;
    let pitch = crate::look::metric(look, "Select.Wheel.Row", 56.0);
    let big = crate::look::metric(look, "Select.Wheel.Selected", 76.0);
    let row = pitch - crate::look::metric(look, "Select.Wheel.Gap", 6.0);
    // Each row's top and height in the list's own units, as the list
    // places them: its middle a pitch a row from the chosen one's, moved
    // by the wheel, its plate growing down from its top.
    let rows: Vec<(i32, crate::look::WheelPlace, f32, f32)> = (-reach..=reach)
        .map(|d| {
            let place = crate::look::wheel(look, "Wheel", d as f32);
            let height = if d == 0 { big } else { row };
            (d, place, d as f32 * pitch + place.y - row / 2.0, height)
        })
        .collect();
    let top = rows.iter().map(|r| r.2).fold(f32::INFINITY, f32::min);
    let bottom = rows.iter().map(|r| r.2 + r.3).fold(f32::NEG_INFINITY, f32::max);
    // The list's units to the picture's.
    let k = h * 0.96 / (bottom - top);
    let list_w = w * 0.96 / k;
    let mid = (top + bottom) / 2.0;
    let hues = ["Gold", "Accent", "Gold", "Secondary", "Attack.Line", "Accent", "Secondary"];
    let lengths = [0.74, 0.86, 0.7, 0.92, 0.64, 0.8, 0.68];
    let mut c = Vec::new();
    let mut places = Vec::new();
    for (d, place, y, height) in rows {
        let n = (d + 3).clamp(0, 6) as usize;
        let chosen = d == 0;
        // Moved right, the row keeps its right edge (the list's plates
        // narrow so).
        let rw = (list_w - place.x) * k;
        let rh = height * k;
        let at = [(-list_w / 2.0 + place.x) * k + rw / 2.0, (y - mid) * k + rh / 2.0];
        places.push((d, [at[0], at[1], rw, rh]));
        let mut parts = Vec::new();
        let plate = env.color(if chosen { "Raised" } else { "Row" });
        parts.push(piece(&format!("Row{n}"), [rw, rh], at, plate, (rh * 0.2).min(4.0)));
        if chosen {
            let (size, radius) = ([rw + 3.0, rh + 3.0], (rh * 0.2).min(4.0) + 1.5);
            parts.push(crate::look::outlined(&format!("Chosen{n}"), size, env.color(outline), radius, 1.4, at));
        }
        // Its banner at the left (a song's colors, faint), its title and
        // its artist beside it.
        let bh = rh * 0.7;
        let bw = (bh * 2.6).min(rw * 0.42);
        let bx = at[0] - rw / 2.0 + rh * 0.15 + bw / 2.0;
        parts.push(piece(&format!("Banner{n}"), [bw, bh], [bx, at[1]], env.color("BannerEmpty"), 1.5));
        parts.push(piece(&format!("Art{n}"), [bw * 0.7, bh * 0.5], [bx, at[1]], alpha(env.color(hues[n]), 0.45), 1.0));
        let tx = bx + bw / 2.0 + rh * 0.2;
        let room = at[0] + rw / 2.0 - tx - rh * 0.2;
        let line = (rh * 0.13).max(1.4);
        let title = room * lengths[n];
        parts.push(piece(&format!("Title{n}"), [title, line], [tx + title / 2.0, at[1] - rh * 0.14], alpha(env.color("Text"), if chosen { 0.95 } else { 0.75 }), line / 2.0));
        let sub = title * 0.62;
        parts.push(piece(&format!("Artist{n}"), [sub, line * 0.8], [tx + sub / 2.0, at[1] + rh * 0.16], env.color("Muted"), line / 2.0));
        // Faded by its distance, as the wheel fades it.
        let mut r = frame(&format!("Song{n}"), parts);
        r.base_alpha = place.alpha;
        c.push(r);
    }
    (c, places)
}

/// Draws Battle's tile's field `k` (`None` the player's own, `Some(k)` an
/// opponent's) `size` big, around its middle.
pub type BattleField<'a> = &'a dyn Fn(Option<usize>, [f32; 2], &mut Cx) -> Option<Actor>;

/// Battle: Gameplay's tile's field in the middle (`field(None, …)`), four
/// small fields round it (two a side, `field(Some(k), …)`), each with its
/// life above it.
pub fn battle(env: &Env, [w, h]: [f32; 2], field: BattleField, cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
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
    if let Some(mut f) = field(None, [mw, mh], cx) {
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
        c.push(crate::look::outlined(&format!("Mini{k}.Edge"), [sw + 2.0, sh], alpha(env.color("Line2"), 0.8), 0.0, 0.8, [x, y]));
        if let Some(mut f) = field(Some(k), [sw, sh * 0.92], cx) {
            call(&mut f, "xy", &[x, y + sh * 0.04]);
            f.base_alpha = 0.85;
            c.push(f);
        }
        c.extend(life(&format!("Mini{k}"), sw * 0.86, [x, y - sh / 2.0 + 2.5], lives[k], env));
    }
    frame("BattleTile", c)
}

/// General's places: its columns (two, three rows; or three, two rows).
const BOARD_COLUMNS: usize = 2;

/// General: on the picture's uniform ground, the language's kanji, the
/// cursor chosen and an eye struck through (privacy), placed as on a
/// board, read as lines: blank, language; cursor, blank; blank,
/// privacy (on three columns: language, blank, cursor; blank, privacy,
/// blank).
fn general(env: &Env, [w, h]: [f32; 2], cursor: Option<&DrawFn>, cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    let cols = BOARD_COLUMNS;
    let rows = 6 / cols;
    let q = board_square([w, h]);
    let at = |r: usize, k: usize| {
        [
            (k as f32 - (cols as f32 - 1.0) / 2.0) * q,
            (r as f32 - (rows as f32 - 1.0) / 2.0) * q,
        ]
    };
    // The symbols on the picture's own ground, uniform (no board of
    // squares, round PX-F).
    let (lang, pointer, privacy) = if cols == 2 { ((0, 1), (1, 0), (2, 1)) } else { ((0, 0), (0, 2), (1, 1)) };
    let s = language_side([w, h]);
    // 語, the language: our drawing of its outline (no text that may fall
    // back to another face).
    let kanji = cell("ui/language.svg", s * 2.0, [0.0, 0.0, 1.0, 1.0], [s, s], at(lang.0, lang.1), env.color("Secondary"), cx);
    c.push(kanji);
    c.push(eye(env, q * 0.78, at(privacy.0, privacy.1)));
    // The cursor chosen, as its chooser draws it.
    if let Some(draw) = cursor {
        let mut p = draw(env, [q * 1.5, q * 1.5], cx);
        call(&mut p, "xy", &at(pointer.0, pointer.1));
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
    // Struck through: the picture's ground as a gap, then the stroke.
    let a = [-s * 0.4, -s * 0.38];
    let b = [s * 0.4, s * 0.38];
    c.push(bar("Gap", a, b, s * 0.16, env.color("Preview")));
    c.push(bar("Slash", a, b, (s * 0.07).max(1.2), color));
    let mut f = frame("Eye", c);
    call(&mut f, "xy", &at);
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_engine::demo::scene::{BEAT, Framing};

    /// Battle's opponents: four moments of their play, each inside its
    /// loop, each showing notes on their way, no two alike (as the strip
    /// times its cells: a third of a frame before each step from the
    /// moment, `field_preview::scene`).
    #[test]
    fn the_opponents_fields_show_four_other_moments() {
        let sc = opponents_scene();
        let Framing::Strip { frames, .. } = sc.framing else {
            panic!("a strip")
        };
        assert_eq!(frames, 4);
        let beat = 60.0 / sc.bpm;
        let shown: Vec<Vec<(i64, u8)>> = (0..4)
            .map(|k| {
                let t = sc.moment_seconds() - 0.35 / sc.fps + (k as f64 - 2.0) / sc.fps;
                assert!(t > 0.0 && t < sc.seconds(), "{t}");
                // Song ticks at the cell's second, and the notes within the
                // two beats coming.
                let now = sc.from as f64 + t / beat * BEAT as f64;
                let mut on: Vec<(i64, u8)> = sc
                    .notes
                    .iter()
                    .filter(|n| (n.tick as f64) >= now && (n.tick as f64) < now + 2.0 * BEAT as f64)
                    .map(|n| (((n.tick as f64 - now) / (BEAT as f64 / 4.0)).round() as i64, n.lane))
                    .collect();
                on.sort();
                assert!(!on.is_empty(), "cell {k}");
                on
            })
            .collect();
        for a in 0..4 {
            for b in a + 1..4 {
                assert_ne!(shown[a], shown[b], "cells {a} and {b}");
            }
        }
    }
}
