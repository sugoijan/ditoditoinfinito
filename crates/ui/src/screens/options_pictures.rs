//! Settings' last choosers of pictures (round ST5, plan `ui-levels`,
//! section 25: the rest of section 4.5, and three rows the backlog listed
//! among the words): by the template of the earlier rounds, each tile
//! shows the thing the setting changes and nothing else; its framing and
//! whether it moves are its entry's.
//!
//! | Row | Tiles | Drawn by | Live |
//! |---|---|---|---|
//! | Background frame (`background_frame`) | a generated background (the player's look, else the default one) filling a wide screen, the frame's shape lit and the rest darkened, as a play shows the rest blurred | still (`StillPicture::generated`) with a drawing over it | no |
//! | Opponents' fields (`opponent_fields`) | a Battle stage's whole screen, sixteen opponents: every one a field, or eight with the ladder's strip (round PX-H) | the game's renderer (`super::options_battle`) | the focused one |
//! | Chat style (`chat_style`) | Twitch chat in rooms' stage, the game's chat layer behind it crossing from the right or from the left, falling from the top or rising from the bottom, each motion beside its mirror (round PX-M, round BP, `super::options_battle::chat_row`) | a scene | all four, on one clock |
//! | Field + hand layout (`hand_layout`) | the whole play screen over the dusk sky, the field where the layout puts it and the dancing hand playing in its frame (round PX-C) | the game's renderer and the hand's own picture (`super::options_scenes::hand_picture`) | the focused one |
//! | Field position (`field_place`) | the whole play screen, the field where it goes, over the dusk sky (round PX-A) | the game's renderer (`super::options_scenes`) | the focused one |
//! | Bindings for (`bind_layout`) | the style's targets, in its lanes' shapes | 2D pass | no |
//! | A controller's Button hints (`pad_style.N`) | its face buttons as that family's art draws them | 2D pass (the hints' atlas) | no |

use std::rc::Rc;

use ddi_actor::Actor;

use super::Env;
use super::chooser::{DrawFn, Liveness, Picture, Spec, StillPicture, Tile};
use super::data::OptionDef;
use super::frame;
use super::options_cards_art::piece;
use super::options_choosers::Make;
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

/// Row `id`'s chooser from `rows` (the rows shown), with the tiles `make`
/// says.
pub fn spec(model: &OptionsModel, id: &str, rows: &[OptionDef], make: Make) -> Option<Spec> {
    if !is_picture(id) {
        return None;
    }
    let row = rows
        .iter()
        .find(|r| r.is_home(id))
        .filter(|r| r.values().len() >= 2)?
        .clone();
    let n = row.values().len();
    let at = model.previewer();
    // The values whose tiles are made, each with the settings it gives.
    let wanted: Vec<usize> = (0..n).filter(|&i| make.wants(&row, i)).collect();
    let each = || wanted.iter().map(|&i| at(id, i));
    let drawn = |d: DrawFn| Picture::Drawn(d);
    let (picture, columns, live, pictures): ([f32; 2], usize, Liveness, Vec<Picture>) = match id {
        "background_frame" => {
            let pictures = each()
                .map(|s| {
                    // The player's look: a picture to fit, whichever it is.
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
        // A stage the game plays and draws (round PX-H), sixteen
        // opponents beside the player's field.
        "opponent_fields" => {
            let pictures = each().map(super::options_battle::opponent_fields).collect();
            ([400.0, 225.0], 2, Liveness::Focused, pictures)
        }
        // Twitch chat in rooms' stage with the room's chat behind it, the
        // game's own chat layer (round PX-M), each motion beside its
        // mirror (round BP).
        "chat_style" => {
            let pictures = each()
                .map(|s| {
                    let (s, scene) = super::options_battle::chat_row(id, s);
                    StillPicture::scene(s, scene, None)
                })
                .collect();
            ([400.0, 225.0], 2, Liveness::All, pictures)
        }
        "hand_layout" => {
            let pictures = each().map(super::options_scenes::hand_picture).collect();
            ([270.0, 152.0], 4, Liveness::Focused, pictures)
        }
        // The whole play screen the game draws (round PX-A), over the dusk
        // sky, the field's band dark enough to see.
        "field_place" => {
            let pictures = each().map(super::options_scenes::field_place).collect();
            ([300.0, 169.0], 3, Liveness::Focused, pictures)
        }
        "bind_layout" => {
            let layouts = model.bind_layouts();
            let pictures = wanted
                .iter()
                .map(|&i| {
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
            let pictures = wanted
                .iter()
                .map(|&i| {
                    let family = families.get(i).copied().unwrap_or(crate::controller_hints::Family::Generic);
                    drawn(Rc::new(move |env, size, cx| face_buttons(env, size, family, cx)))
                })
                .collect();
            ([280.0, 120.0], 4, Liveness::Stills, pictures)
        }
    };
    let tiles = wanted
        .iter()
        .zip(pictures)
        .map(|(&i, picture)| Tile::of(&row, i, String::new(), picture))
        .collect();
    Some(Spec {
        live,
        ..Spec::of_row(&row, tiles, picture, columns)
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
            c.push(crate::look::outlined("Frame", [fw, h], env.color("Accent"), 0.0, 2.0, [0.0, 0.0]));
        }
    } else {
        c.push(crate::look::outlined("Frame", [w, h], env.color("Accent"), 0.0, 2.0, [0.0, 0.0]));
    }
    let mut f = frame("Over", c);
    f.decoration = true;
    f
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

/// A controller's face buttons as `family`'s art draws them, where its
/// families differ (their letters, shapes and places): South, East, West
/// and North in a diamond, each as the hints show it.
fn face_buttons(env: &Env, [w, h]: [f32; 2], family: crate::controller_hints::Family, cx: &mut Cx) -> Actor {
    use crate::controller_hints::{Cap, Glyph};
    use crate::keycaps::Keycap;
    let places: [(u16, [f32; 2]); 4] = [(3, [0.0, -1.0]), (0, [0.0, 1.0]), (2, [-1.0, 0.0]), (1, [1.0, 0.0])];
    // A hint is 22 tall, its middle where it is put: a step a cap's
    // height, as large as three across and three down allow.
    let k = (w * 0.94 / 3.4 / 22.0).min(h * 0.94 / 3.0 / 22.0);
    let step = 22.0 * k;
    let mut c = Vec::new();
    for (n, (button, [gx, gy])) in places.into_iter().enumerate() {
        let cap = Keycap::Controller(Cap {
            family,
            glyph: Glyph::Button(button),
            side: None,
        });
        let (mut a, _) =
            super::key_hint_prefixed(env, &format!("Face{n}"), &[cap], "", "", k.max(1.0), cx);
        call(&mut a, "zoom", &[k]);
        call(&mut a, "xy", &[gx * step, gy * step]);
        c.push(a);
    }
    frame("Pad", c)
}

#[cfg(test)]
mod tests {
    use ddi_actor::{Kind, Sprite};

    use super::*;
    use crate::controller_hints::{Family, LONGEST_CAP, SHEET, sheet_side};
    use crate::look::{Look, Spec, named};

    /// A look whose hints have one cap, on art of its own.
    struct Caps;

    impl Look for Caps {
        fn component(&self, name: &str, _spec: &Spec) -> Option<Actor> {
            let cap = || Kind::Sprite(Sprite::new(0, Vec::new(), [LONGEST_CAP; 2]));
            let parts = || vec![named(cap(), "Extent"), named(cap(), "Cap0")];
            (name == "KeyHint").then(|| frame("KeyHint", parts()))
        }

        fn image(&self, _name: &str) -> Option<&str> {
            Some("caps")
        }
    }

    /// The parts of the controllers' art under `a`, drawn at `zoom`: how
    /// many, each asked for at the side it is drawn at.
    fn parts_at_their_size(a: &mut Actor, zoom: f32, table: &crate::textures::TextureTable) -> usize {
        let mut parts = 0;
        super::super::sprites_mut(a, &mut |s| {
            let Some(image) = table.source(s.texture).filter(|i| &*i.source == SHEET) else {
                return;
            };
            let needs = sheet_side(s.frame_size[0].max(s.frame_size[1])) * zoom;
            assert!(image.side >= needs, "{image:?}, needs {needs}");
            parts += 1;
        });
        parts
    }

    /// The face buttons, drawn larger than a hint, and the controller of
    /// Settings' home ask for the art at the size they are drawn.
    #[test]
    fn a_pads_pictures_ask_for_their_art_at_the_size_they_are_drawn() {
        let env = Env::new(Rc::new(Caps), Rc::new(|s: &str| s.to_lowercase()));
        // Sideways, and upright, whose layout is drawn larger.
        for (screen, layout) in [([1280.0, 720.0], 1.0), ([844.0, 1827.0], 844.0 / 480.0)] {
            let vp = ddi_actor::screen::Viewport::new(screen, screen, 1.0);
            let table: Rc<std::cell::RefCell<crate::textures::TextureTable>> = Rc::default();
            let mut cx = Cx::new(false, vp, 0.0, 0.0, None, table.clone());
            let mut pad = face_buttons(&env, [280.0, 120.0], Family::Generic, &mut cx);
            for hint in pad.children_mut() {
                let zoom = hint.current().scale[0];
                assert!(zoom > 1.5, "{zoom}");
                assert_eq!(parts_at_their_size(hint, zoom * layout, &table.borrow()), 1);
            }
            let mut tile = super::super::options_home_art::controller(&env, "Pad", 75.6, [0.0; 2], &mut cx);
            assert_eq!(parts_at_their_size(&mut tile, layout, &table.borrow()), 5);
            let sides = table.borrow();
            let largest = (1..=sides.len() as u32).filter_map(|i| sides.source(i)).map(|i| i.side);
            assert!(largest.fold(0.0, f32::max) < 2.0 * sheet_side(LONGEST_CAP) * layout);
        }
    }
}
