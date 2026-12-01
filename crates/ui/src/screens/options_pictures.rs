//! Settings' last choosers of pictures (round ST5, `docs/plans/ui-levels.md`,
//! section 25: the rest of section 4.5, and three rows the backlog listed
//! among the words): by the template of the earlier rounds, each tile
//! shows the thing the setting changes and nothing else; its framing and
//! whether it moves are its entry's.
//!
//! | Row | Tiles | Drawn by | Live |
//! |---|---|---|---|
//! | Background frame (`background_frame`) | a generated background (the player's look, else the default one) filling a wide screen, the frame's shape lit and the rest darkened, as a play shows the rest blurred | still (`StillPicture::generated`) with a drawing over it | no |
//! | Opponents' fields (`opponent_fields`) | the screen in a Battle stage: your field in its middle, the opponents' small fields at its sides, as many as fit or eight | 2D pass | no |
//! | Chat style (`chat_style`) | the chat crossing the screen behind the field, from the right or falling from the top | 2D pass (`Picture::Moving`) | both |
//! | Field + hand layout (`hand_layout`) | the screen, the field and the hand's frame where each layout puts them | 2D pass | no |
//! | Field position (`field_place`) | the screen and the field where it goes | 2D pass | no |
//! | Bindings for (`bind_layout`) | the style's targets, in its lanes' shapes | 2D pass | no |
//! | A controller's Button hints (`pad_style.N`) | its face buttons and pad as that family's art draws them | 2D pass (the hints' atlas) | no |

use std::rc::Rc;

use ddi_actor::Actor;

use super::Env;
use super::chooser::{DrawFn, Group, Liveness, MovingFn, Picture, Spec, StillPicture, Tile};
use super::data::OptionDef;
use super::frame;
use super::options_cards_art::{alpha, piece, ring};
use super::options_model::OptionsModel;
use crate::look::call;
use crate::screen::Cx;

/// Whether row `id` opens one of these choosers.
pub fn is_picture(id: &str) -> bool {
    matches!(
        id,
        "background_frame" | "opponent_fields" | "chat_style" | "hand_layout" | "field_place" | "bind_layout"
    ) || id.starts_with("pad_style.")
}

/// Row `id`'s chooser from `rows` (the rows shown).
pub fn spec(model: &OptionsModel, id: &str, rows: &[OptionDef]) -> Option<Spec> {
    if !is_picture(id) {
        return None;
    }
    let row = rows
        .iter()
        .find(|r| r.id == id && r.also.is_none())
        .filter(|r| r.values().len() >= 2)?
        .clone();
    let n = row.values().len();
    let at = model.previewer();
    let each: Vec<crate::state::settings::Settings> = (0..n).map(|i| at(id, i)).collect();
    let drawn = |d: DrawFn| Picture::Drawn(d);
    let (picture, columns, live, pictures): ([f32; 2], usize, Liveness, Vec<Picture>) = match id {
        "background_frame" => {
            let pictures = each
                .iter()
                .map(|s| {
                    let mut s = s.clone();
                    // The player's look, or the default one where it is
                    // Off: a picture to fit, whichever it is.
                    if s.generated_background.look().is_none() {
                        s.generated_background = Default::default();
                    }
                    let shape = s.background_frame;
                    let over: DrawFn = Rc::new(move |env, size, _| frame_over(env, size, shape));
                    let mut p = StillPicture::generated(s);
                    if let Picture::Still(still) = &mut p {
                        still.over = Some(over);
                    }
                    p
                })
                .collect();
            // A wide screen (a phone held sideways is about this shape):
            // on a 16:9 one, 16:9 and the whole screen are the same.
            ([290.0, 134.0], 4, Liveness::Stills, pictures)
        }
        "opponent_fields" => {
            let pictures = (0..n)
                .map(|i| drawn(Rc::new(move |env, size, _| opponents(env, size, i == 1))))
                .collect();
            ([400.0, 225.0], 2, Liveness::Stills, pictures)
        }
        "chat_style" => {
            let pictures = (0..n)
                .map(|i| {
                    let m: MovingFn = Rc::new(move |env, size, t, _| chat_moving(env, size, i == 1, t));
                    Picture::Moving(m)
                })
                .collect();
            ([400.0, 225.0], 2, Liveness::All, pictures)
        }
        "hand_layout" | "field_place" => {
            let hand = id == "hand_layout";
            let pictures = each
                .iter()
                .map(|s| {
                    let field = s.hand_layout.field().unwrap_or(s.field_place).center();
                    let frame = hand.then(|| s.hand_frame());
                    drawn(Rc::new(move |env, size, cx| screen(env, size, field, frame, cx)))
                })
                .collect();
            if hand {
                ([270.0, 152.0], 4, Liveness::Stills, pictures)
            } else {
                ([220.0, 124.0], 5, Liveness::Stills, pictures)
            }
        }
        "bind_layout" => {
            let layouts = model.bind_layouts();
            let pictures = (0..n)
                .map(|i| {
                    let layout = layouts.get(i).cloned().unwrap_or_else(ddi_chart::Layout::dance_single);
                    drawn(Rc::new(move |env, size, cx| targets(env, size, &layout, cx)))
                })
                .collect();
            ([260.0, 90.0], 4, Liveness::Stills, pictures)
        }
        _ => {
            // A controller's Button hints.
            let j: usize = id.strip_prefix("pad_style.")?.parse().ok()?;
            let families = model.pad_style_families(j)?;
            let pictures = (0..n)
                .map(|i| {
                    let family = families.get(i).copied().unwrap_or(crate::controller_hints::Family::Generic);
                    drawn(Rc::new(move |env, size, cx| face_buttons(env, size, family, cx)))
                })
                .collect();
            ([220.0, 100.0], 5, Liveness::Stills, pictures)
        }
    };
    let tiles = pictures
        .into_iter()
        .enumerate()
        .map(|(i, picture)| Tile {
            group: 0,
            value: i,
            label: row.values()[i].clone(),
            note: String::new(),
            picture,
        })
        .collect();
    Some(Spec {
        title: row.label.clone(),
        lead: row.description.clone(),
        legend: String::new(),
        groups: vec![Group {
            id: id.to_string(),
            heading: None,
            chosen: row.index,
        }],
        tiles,
        picture,
        columns,
        live,
        notes: 2,
    })
}

/// Over a background's still `size` across: the frame `shape` lit, the
/// rest darkened as a play shows it blurred, the frame's edge.
fn frame_over(env: &Env, [w, h]: [f32; 2], shape: crate::state::settings::BackgroundFrame) -> Actor {
    use crate::state::settings::BackgroundFrame as F;
    let aspect = match shape {
        F::FourThree => Some(4.0 / 3.0),
        F::SixteenNine => Some(16.0 / 9.0),
        F::Screen => None,
        // The song's own: shown as the 4:3 of most songs' pictures, its
        // edge dashed.
        F::Auto => Some(4.0 / 3.0),
    };
    let mut c = Vec::new();
    if let Some(a) = aspect {
        let fw = (h * a).min(w);
        let side = (w - fw) / 2.0;
        let dim = [0.0, 0.0, 0.0, 0.72];
        c.push(piece("Left", [side, h], [-w / 2.0 + side / 2.0, 0.0], dim, 0.0));
        c.push(piece("Right", [side, h], [w / 2.0 - side / 2.0, 0.0], dim, 0.0));
        if shape == F::Auto {
            for k in 0..8 {
                let y = -h / 2.0 + (k as f32 + 0.5) * h / 8.0;
                for x in [-fw / 2.0, fw / 2.0] {
                    c.push(piece(&format!("Dash{k}.{x}"), [2.0, h / 16.0], [x, y], env.color("Accent"), 0.0));
                }
            }
        } else {
            c.extend(ring("Frame", [fw, h], [0.0, 0.0], 2.0, env.color("Accent")));
        }
    } else {
        c.extend(ring("Frame", [w, h], [0.0, 0.0], 2.0, env.color("Accent")));
    }
    let mut f = frame("Over", c);
    f.decoration = true;
    f
}

/// A small field: `lanes` lanes `w` wide and `h` tall at `at`, its targets
/// at its top and a few notes, a life bar over it where `life`.
fn field(name: &str, env: &Env, [w, h]: [f32; 2], at: [f32; 2], life: bool) -> Vec<Actor> {
    let mut c = vec![piece(&format!("{name}.Ground"), [w, h], at, alpha(env.color("Ground"), 0.85), 0.0)];
    let lane = w / 4.0;
    let s = lane * 0.66;
    for l in 0..4 {
        let x = at[0] - w / 2.0 + (l as f32 + 0.5) * lane;
        c.push(piece(&format!("{name}.T{l}"), [s, s], [x, at[1] - h / 2.0 + lane * 0.7], env.color("Secondary"), s * 0.2));
        let y = at[1] - h / 2.0 + lane * 0.7 + (0.25 + 0.17 * ((l * 3) % 4) as f32) * h;
        if y + s / 2.0 < at[1] + h / 2.0 {
            c.push(piece(&format!("{name}.N{l}"), [s, s], [x, y], env.color("Accent"), s * 0.2));
        }
    }
    if life {
        let lh = (h * 0.03).max(1.5);
        c.push(piece(&format!("{name}.Life"), [w * 0.8, lh], [at[0] - w * 0.1, at[1] - h / 2.0 - lh * 1.5], env.color("Graph.Line"), 0.0));
    }
    c
}

/// A wide screen's outline `size` across: its width and height and the
/// parts under it.
fn screen_box(env: &Env, [w, h]: [f32; 2], aspect: f32) -> ([f32; 2], Vec<Actor>) {
    let sw = (w * 0.96).min(h * 0.96 * aspect);
    let sh = sw / aspect;
    let mut c = vec![piece("Screen", [sw, sh], [0.0, 0.0], env.color("Play.Field"), 4.0)];
    c.extend(ring("Edge", [sw, sh], [0.0, 0.0], 1.2, env.color("Line2")));
    ([sw, sh], c)
}

/// A Battle stage's screen: your field in its middle, the opponents'
/// small fields at its sides, eight (`eight`) or as many as fit.
fn opponents(env: &Env, size: [f32; 2], eight: bool) -> Actor {
    let ([sw, sh], mut c) = screen_box(env, size, 16.0 / 9.0);
    let fw = sw * 0.24;
    c.extend(field("You", env, [fw, sh], [0.0, 0.0], true));
    // A side: columns by rows of small fields, each in its field's shape.
    let (cols, rows) = if eight { (2, 2) } else { (3, 4) };
    let room = (sw - fw) / 2.0 - sw * 0.02;
    let gap = sw * 0.01;
    let mh = ((sh - gap * (rows + 1) as f32) / rows as f32).min((room - gap * (cols + 1) as f32) / cols as f32 * 2.0);
    let mw = mh / 2.0;
    for side in [-1.0f32, 1.0] {
        for r in 0..rows {
            for k in 0..cols {
                let x = side * (fw / 2.0 + gap + room / 2.0) + (k as f32 - (cols as f32 - 1.0) / 2.0) * (mw + gap * 2.0);
                let y = (r as f32 - (rows as f32 - 1.0) / 2.0) * (mh + gap * 2.0);
                c.extend(field(&format!("Mini{side}.{r}.{k}"), env, [mw, mh], [x, y], true));
            }
        }
    }
    frame("Opponents", c)
}

/// An emote of the chat: a small round shape with eyes.
fn emote(name: &str, s: f32, at: [f32; 2], color: [f32; 4]) -> Vec<Actor> {
    let eye = [0.0, 0.0, 0.0, 0.7];
    vec![
        piece(name, [s, s], at, color, s * 0.3),
        piece(&format!("{name}.E0"), [s * 0.14, s * 0.2], [at[0] - s * 0.17, at[1] - s * 0.08], eye, s * 0.07),
        piece(&format!("{name}.E1"), [s * 0.14, s * 0.2], [at[0] + s * 0.17, at[1] - s * 0.08], eye, s * 0.07),
    ]
}

/// The chat during a stage, `seconds` in (still at 0): emotes and
/// messages crossing the screen from the right (Across) or falling from
/// the top (`falling`), behind the field.
fn chat_moving(env: &Env, size: [f32; 2], falling: bool, seconds: f64) -> Actor {
    let ([sw, sh], mut c) = screen_box(env, size, 16.0 / 9.0);
    let s = sh * 0.11;
    let line = (sh * 0.04).max(2.0);
    let colors = ["Gold", "Accent", "Graph.Line", "Attack.Line"];
    // Each item: where it starts along its way (0 to 1), its lane across
    // the other way, whether it is a message.
    let items: [(f32, f32, bool); 8] = [
        (0.05, 0.18, false),
        (0.2, 0.62, true),
        (0.33, 0.35, false),
        (0.46, 0.82, false),
        (0.58, 0.12, true),
        (0.7, 0.5, false),
        (0.82, 0.72, true),
        (0.93, 0.28, false),
    ];
    let t = (seconds / 6.0) as f32;
    for (k, &(start, across, message)) in items.iter().enumerate() {
        let along = (start + t).fract();
        let at = if falling {
            [-sw / 2.0 + across * sw, -sh / 2.0 - s + along * (sh + 2.0 * s)]
        } else {
            [sw / 2.0 + s * 2.0 - along * (sw + s * 4.0), -sh / 2.0 + across * sh]
        };
        let color = env.color(colors[k % colors.len()]);
        if message {
            c.push(piece(&format!("Name{k}"), [s * 0.9, line], [at[0] - s * 0.9, at[1]], alpha(color, 0.85), line / 2.0));
            c.push(piece(&format!("Text{k}"), [s * 2.2, line], [at[0] + s * 0.8, at[1]], alpha(env.color("Text"), 0.6), line / 2.0));
        } else {
            c.extend(emote(&format!("Emote{k}"), s, at, color));
        }
    }
    // The field over it: the chat moves behind it.
    c.extend(field("Field", env, [sw * 0.24, sh], [0.0, 0.0], false));
    // Kept to the screen.
    let mut f = frame("Chat", c);
    f.clip = Some([-sw / 2.0, -sh / 2.0, sw / 2.0, sh / 2.0]);
    f
}

/// The screen, the field where `field` (a share of the width) puts its
/// middle, and the hand's frame where it has one.
fn screen(env: &Env, size: [f32; 2], field_at: f32, hand: Option<ddi_character::appearance::HandFrame>, cx: &mut Cx) -> Actor {
    let ([sw, sh], mut c) = screen_box(env, size, 16.0 / 9.0);
    let fw = sw * 0.24;
    let fx = -sw / 2.0 + sw * field_at;
    if let Some(f) = hand {
        let w = sw * f.width;
        let h = sh * f.height;
        let x = -sw / 2.0 + sw * f.center;
        let y = sh / 2.0 - sh * 0.03 - h / 2.0;
        c.push(piece("Frame", [w, h], [x, y], alpha(env.color("Accent"), 0.14), 3.0));
        c.extend(ring("FrameEdge", [w, h], [x, y], 1.6, env.color("Accent")));
        let mut art = super::options_cards_art::hand(env, [w.min(h * 1.4), h * 0.9], true, cx);
        call(&mut art, "xy", &[x, y]);
        c.push(art);
    }
    c.extend(field("Field", env, [fw, sh * 0.98], [fx, 0.0], false));
    frame("Screen", c)
}

/// A style's targets in a row, each lane's shape as play draws its
/// receptor (the touch controls' glyphs).
fn targets(env: &Env, [w, h]: [f32; 2], layout: &ddi_chart::Layout, cx: &mut Cx) -> Actor {
    use crate::touch_controls as tc;
    let order = tc::receptor_order(layout);
    let n = order.len().max(1);
    let lane = (w * 0.94 / n as f32).min(h * 0.8);
    let texture = cx.texture(tc::glyphs::SOURCE, 256.0);
    let mut c = Vec::new();
    for (col, &l) in order.iter().enumerate() {
        let x = (col as f32 - (n as f32 - 1.0) / 2.0) * lane;
        let mut a = match tc::glyph(layout, l) {
            Some(g) => super::prompt_controls::glyph_sprite(g, texture, lane * 0.86, env.color("Text")),
            None => piece("", [lane * 0.6, lane * 0.6], [0.0, 0.0], env.color("Text"), lane * 0.3),
        };
        call(&mut a, "xy", &[x, 0.0]);
        c.push(a);
    }
    frame("Targets", c)
}

/// A controller's face buttons and pad as `family`'s art draws them: the
/// pad's four directions in a cross at the left, the four face buttons
/// (South, East, West, North) in a diamond at the right, each as the
/// hints show it.
fn face_buttons(env: &Env, [w, h]: [f32; 2], family: crate::controller_hints::Family, cx: &mut Cx) -> Actor {
    use crate::controller_hints::{Cap, Glyph};
    use crate::keycaps::Keycap;
    // The pad's cross from -3 to -1 across, the buttons' diamond from 1
    // to 3, each a step of the widest cap.
    let places: [(Glyph, [f32; 2]); 8] = [
        (Glyph::Dpad(1), [-2.0, -1.0]),
        (Glyph::Dpad(2), [-2.0, 1.0]),
        (Glyph::Dpad(4), [-3.0, 0.0]),
        (Glyph::Dpad(8), [-1.0, 0.0]),
        (Glyph::Button(3), [2.0, -1.0]),
        (Glyph::Button(0), [2.0, 1.0]),
        (Glyph::Button(2), [1.0, 0.0]),
        (Glyph::Button(1), [3.0, 0.0]),
    ];
    let caps: Vec<(Actor, f32, [f32; 2])> = places
        .into_iter()
        .enumerate()
        .map(|(n, (glyph, at))| {
            let cap = Keycap::Controller(Cap {
                family,
                glyph,
                side: None,
            });
            let (a, aw) = super::key_hint_prefixed(env, &format!("Cap{n}"), &[cap], "", "", cx);
            (a, aw, at)
        })
        .collect();
    // A hint is 22 tall: a step the widest cap, as large as seven of
    // them across and three down allow.
    let widest = caps.iter().map(|(_, aw, _)| *aw).fold(22.0f32, f32::max);
    let k = (w * 0.94 / 7.0 / widest).min(h * 0.94 / 3.0 / 22.0);
    let step = widest * k;
    let mut c = Vec::new();
    for (mut a, aw, [gx, gy]) in caps {
        call(&mut a, "zoom", &[k]);
        call(&mut a, "xy", &[gx * step - aw * k / 2.0, gy * step * 22.0 / widest]);
        c.push(a);
    }
    frame("Pad", c)
}
