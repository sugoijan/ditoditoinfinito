//! The touch controls' pictures (round PX-G, `docs/plans/ui-levels.md`,
//! section 32): Touch controls, Extra button and Touch controls size,
//! each tile a play's screen as a phone held upright shows it, drawn by
//! the game: a scene of notes hit on time over the mock background
//! ([`ddi_engine::demo::scene`], the field preview, the player's skin and
//! options), the touch controls of the tile's choice placed and drawn
//! over it by the shell's own code as a play's view draws them
//! (`ddi_shell::touch_controls`, [`Scene::touch`]), each lit while the
//! scene holds its lane. The still is a jump, its two controls lit.
//!
//! The phone: 390 × 844 CSS pixels (`ddi_shell::touch_controls::PHONE`,
//! the screen of many of today's phones), with its notch's and home
//! indicator's insets.

use ddi_engine::demo::scene::{BEAT as B, Framing, Scene, SceneKind, SceneNote};

use super::chooser::{Picture, StillPicture};
use crate::state::settings::Settings;

/// A tile's picture: a phone's screen held upright (390 × 844), half its
/// CSS size.
pub const PICTURE: [f32; 2] = [195.0, 422.0];

/// The layout Extra button's tiles are played on where the player's
/// style has an even number of lanes: Dancing☆Onigiri's 5 keys, whose
/// fifth lane is the extra button.
pub const ODD_LAYOUT: &str = "danoni-5";

/// The layout the tiles of a row are played on: `style` (the player's),
/// or for Extra button ([`ODD_LAYOUT`]) one with an odd number of lanes
/// where `style` has none.
pub fn layout_for(row: &str, style: &str) -> String {
    let lanes = ddi_chart::Layout::builtin(style).map_or(4, |l| l.lane_count());
    if row == "touch_hand" && lanes.is_multiple_of(2) {
        ODD_LAYOUT.to_string()
    } else {
        style.to_string()
    }
}

/// The tile of row `row` whose choice gives `settings`, played on
/// `layout`: the screen with its touch controls. Extra button's show
/// the buttons whatever the style (the extra button is theirs; a pad
/// upright sits under the field whichever side).
pub fn picture(row: &str, mut settings: Settings, layout: &str) -> Picture {
    if row == "touch_hand" {
        settings.touch_controls = crate::touch_controls::Style::Buttons;
    }
    let (settings, scene) = scene(settings, layout);
    StillPicture::scene(settings, scene, None)
}

/// The scene on `layout` in `s`: a stream of eighths across the lanes and
/// back, a jump on the outer lanes each phrase, hit on time, the whole
/// play screen over the mock background (the field and the background
/// lit enough to read, as Field position's), the touch controls over it;
/// the still just after the second copy's jump.
pub fn scene(mut s: Settings, layout: &str) -> (Settings, Scene) {
    super::options_choosers::plain_notes(&mut s);
    s.transform = Default::default();
    s.style = layout.to_string();
    s.speed = 1.5;
    s.field_filter = s.field_filter.max(0.8);
    s.bg_brightness = s.bg_brightness.max(0.8);
    let n = ddi_chart::Layout::builtin(layout).map_or(4, |l| l.lane_count()).max(1) as u8;
    let last = n - 1;
    // Across and back, every lane once each way, then a jump on the ends.
    let mut pat: Vec<(i64, u8)> = (0..n).chain((1..last).rev()).enumerate().map(|(k, l)| (k as i64 * B / 2, l)).collect();
    let jump = pat.len() as i64 * B / 2;
    pat.push((jump, 0));
    pat.push((jump, last));
    let period = (jump + B + B - 1) / B * B;
    let lead = B;
    let notes: Vec<SceneNote> = (0..4)
        .flat_map(|k| {
            pat.iter().map(move |&(t, lane)| SceneNote {
                tick: lead + k * period + t,
                lane,
                kind: SceneKind::Tap,
            })
        })
        .collect();
    let presses = Scene::hit_all(&notes, &[]);
    let from = lead + period - B / 4;
    // Two ticks after the second copy's jump: both its lanes held.
    let moment = lead + period + jump + 2;
    let mut sc = Scene::new(150.0, notes, presses, period, moment, Framing::Screen);
    sc.from = from;
    sc.layout = Some(layout.to_string());
    sc.touch = true;
    (s, sc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_still_is_a_jump_and_extra_buttons_layout_is_odd() {
        for layout in ["dance-single", "danoni-5", "pump-single"] {
            let (s, sc) = scene(Settings::default(), layout);
            assert!(sc.touch);
            assert_eq!(s.style, layout);
            let at: Vec<u8> = sc.notes.iter().filter(|n| n.tick == sc.moment - 2).map(|n| n.lane).collect();
            let n = ddi_chart::Layout::builtin(layout).unwrap().lane_count() as u8;
            assert_eq!(at, vec![0, n - 1], "{layout}");
            assert!(sc.moment > sc.from && sc.moment < sc.from + sc.length);
        }
        assert_eq!(layout_for("touch_hand", "dance-single"), ODD_LAYOUT);
        assert_eq!(layout_for("touch_hand", "pump-single"), "pump-single");
        assert_eq!(layout_for("touch_size", "dance-single"), "dance-single");
    }
}
