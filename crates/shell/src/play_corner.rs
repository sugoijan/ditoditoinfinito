//! The play's quit button and the music's volume in the screen's top-left
//! corner (round PC, 2026-12-05, the maintainer: "The X and volume
//! controls mid-stage should move to the top-left corner"): the quit
//! button in the corner, kept 8 logical pixels in from the edges and the
//! safe area, the volume's button beside it on its row (below it where
//! the row would reach the field's band: a phone held upright) and its
//! slider dropping from it into the screen. The same buttons and the same
//! behavior as in their old place (`ddi_render::scene::quit_button`,
//! `crate::play_volume`): shown throughout on a touch screen, for two
//! seconds after the mouse moves otherwise; only where they are drawn and
//! hit-tested changes.
//!
//! Across the screen from the score, the corner is what a stage's
//! miniatures keep clear of at the top left, as the score is at the top
//! right ([`Corner::keep_out`]; `crate::opponents`).

use ddi_chart::Layout;
use ddi_render::FieldGeometry;

use crate::play_volume::Place;

/// The quit button's radius and its margin from the edges, logical
/// pixels (`ddi_render::scene::quit_button`'s).
const RADIUS: f32 = 22.0;
const MARGIN: f32 = 8.0;

/// Where the corner's controls are, target pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Corner {
    /// The quit button's middle and radius.
    pub quit: [f32; 3],
    /// The volume's button and its slider.
    pub volume: Place,
    /// The volume's button is beside the quit button, on its row (else
    /// below it).
    pub beside: bool,
}

impl Corner {
    /// What a stage's miniatures, the lyrics and the lines of who attacks
    /// whom keep clear of, `[left, top, right, bottom]`: the quit button
    /// and the volume's button where it is on the quit button's row (it
    /// costs the miniatures no height there). Kept whether they show or
    /// not, so that nothing moves when they come and go; a volume below
    /// the quit button (a phone held upright) is drawn over what is there
    /// while it shows, as before (`docs/plans/play-hud.md`, "No keep-out
    /// of its own").
    pub fn keep_out(&self) -> [f32; 4] {
        let [x, y, r] = self.quit;
        let right = if self.beside {
            let [vx, _, vr] = self.volume.button;
            vx + vr
        } else {
            x + r
        };
        [x - r, y - r, right, y + r]
    }
}

/// The controls in the top-left corner of the play `geo` of `layout`, at
/// `ratio` target pixels a logical one, clear of the safe area's `insets`
/// (logical pixels: top, right, bottom, left); none where the quit button
/// there would reach the field's band (a field too wide for its screen:
/// a Double on a phone held upright), where it keeps its old place.
pub fn place(geo: &FieldGeometry, layout: &Layout, ratio: f32, insets: [f32; 4]) -> Option<Corner> {
    let (r, m) = (RADIUS * ratio, MARGIN * ratio);
    let [top, _, _, left] = insets.map(|v| v.max(0.0) * ratio);
    let quit = [left.max(m) + r, top.max(m) + r, r];
    let span = ddi_render::scene::field_span(layout);
    let [mid, band] = ddi_render::scene::filter_band(geo, span);
    let field = geo.left.min(mid - band / 2.0);
    if quit[0] + r > field {
        return None;
    }
    let size = [geo.width, geo.height];
    let beside = crate::play_volume::beside(quit, ratio)[0] + r <= field;
    let volume = if beside {
        crate::play_volume::place_beside(quit, size, ratio)
    } else {
        crate::play_volume::place_way(quit, size, ratio, true)
    };
    Some(Corner {
        quit,
        volume,
        beside,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn geo(w: f32, h: f32, span: f32, reverse: bool) -> FieldGeometry {
        FieldGeometry::placed(w, h, span, reverse, Default::default())
    }

    /// The quit button in the top-left corner at every size, its volume
    /// beside it on its row where that stays left of the field, else
    /// below it; the slider dropping into the screen, on it; the safe
    /// area's insets kept.
    #[test]
    fn the_controls_sit_in_the_top_left_corner() {
        let single = Layout::dance_single();
        for (w, h, ratio) in [
            (1280.0, 720.0, 1.0),
            (1920.0, 1080.0, 1.0),
            (2560.0, 1080.0, 1.0),
            (1024.0, 768.0, 1.0),
            (1280.0, 720.0, 2.0),
            (844.0, 390.0, 3.0),
            (390.0, 844.0, 3.0),
        ] {
            for reverse in [false, true] {
                let g = geo(w * ratio, h * ratio, 4.0, reverse);
                let what = format!("{w}x{h}@{ratio} reverse {reverse}");
                let c = place(&g, &single, ratio, [0.0; 4]).unwrap_or_else(|| panic!("{what}"));
                assert_eq!(c.quit, [30.0 * ratio, 30.0 * ratio, 22.0 * ratio], "{what}");
                let [vx, vy, vr] = c.volume.button;
                assert_eq!(vr, c.quit[2], "{what}");
                let band = ddi_render::scene::band_box(&g, 4.0);
                if c.beside {
                    assert_eq!(vy, c.quit[1], "{what}: on the quit button's row");
                    assert!(vx > c.quit[0] && vx + vr <= band[0], "{what}");
                } else {
                    assert_eq!(vx, c.quit[0], "{what}: under the quit button");
                    assert!(vy > c.quit[1], "{what}");
                }
                // A phone held upright has no room beside it; the rest do.
                assert_eq!(c.beside, w > h, "{what}");
                // The slider drops from the volume's button, on the screen.
                let [l, t, rr, b] = c.volume.plate;
                assert!(
                    t > vy && l >= 0.0 && rr <= g.width && b <= g.height,
                    "{what}"
                );
                assert!(
                    rr <= band[0] || !c.beside,
                    "{what}: the slider left of the field"
                );
                // The keep-out holds both buttons on one row where beside.
                let k = c.keep_out();
                assert_eq!(k[1], c.quit[1] - c.quit[2]);
                assert_eq!(k[3], c.quit[1] + c.quit[2]);
                assert!(k[2] <= band[0], "{what}: clear of the field");
            }
        }
        // The safe area: in from a notch at the left and a status bar.
        let g = geo(2532.0, 1170.0, 4.0, false);
        let c = place(&g, &single, 3.0, [20.0, 0.0, 0.0, 47.0]).unwrap();
        assert_eq!(c.quit, [(47.0 + 22.0) * 3.0, (20.0 + 22.0) * 3.0, 66.0]);
        // A Double on a phone held upright: no corner clear of its field
        // (the quit button keeps its old place there).
        let double = Layout::builtin("dance-double").unwrap();
        let g = geo(390.0 * 3.0, 844.0 * 3.0, 8.0, false);
        assert!(place(&g, &double, 3.0, [0.0; 4]).is_none());
    }

    /// The corner's controls clear of every target of the touch controls
    /// (each style, hand and size; single, solo, Pump single and a
    /// Double; a phone held either way and a tablet), and of the volume's
    /// slider too where it may show: the corner is never under a thumb.
    #[test]
    fn the_corner_is_clear_of_the_touch_controls() {
        use ddi_ui::touch_controls::{Choice, Hand, Screen, Size, Style, plan};
        let layouts = [
            Layout::dance_single(),
            Layout::builtin("dance-solo").unwrap(),
            Layout::builtin("pump-single").unwrap(),
            Layout::builtin("dance-double").unwrap(),
        ];
        let mut checked = 0;
        for (w, h, ratio) in [(844.0, 390.0, 3.0), (390.0, 844.0, 3.0), (1024.0, 768.0, 2.0), (768.0, 1024.0, 2.0)] {
            for layout in &layouts {
                let span = ddi_render::scene::field_span(layout);
                for reverse in [false, true] {
                    let g = geo(w * ratio, h * ratio, span, reverse);
                    let Some(c) = place(&g, layout, ratio, [0.0; 4]) else {
                        continue;
                    };
                    let field = [g.left / ratio, (g.left + g.arrow * span) / ratio];
                    for style in [Style::Buttons, Style::Pad, Style::Columns] {
                        for hand in [Hand::Right, Hand::Left] {
                            for size in [Size::Smaller, Size::Standard, Size::Larger] {
                                let choice = Choice { style, hand, size };
                                let screen = Screen::new([w, h], [0.0; 4]).with_field(field);
                                let Some(t) = plan(layout, screen, choice) else {
                                    continue;
                                };
                                let what = format!("{w}x{h} {} {choice:?} reverse {reverse}", layout.name);
                                let [l, tp, r, b] = c.keep_out().map(|v| v / ratio);
                                for target in &t.targets {
                                    let [x0, y0, x1, y1] = target.rect;
                                    let clear = x1 <= l || x0 >= r || y1 <= tp || y0 >= b;
                                    assert!(clear, "{what}: {:?} under the corner {:?}", target.rect, c);
                                }
                                checked += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(checked > 100, "{checked}");
    }
}
