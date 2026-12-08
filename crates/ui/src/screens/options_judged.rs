//! Holds' tiles (round PN, `docs/plans/ui-levels.md`, section
//! 43): each a real play the game stages and judges under the StepMania
//! ruleset the player has (ITG where they play DDI, which has neither
//! row), with the tile's choice, two stills of it side by side
//! ([`StillPicture::pair`]), a name under each.
//!
//! Holds: the same few notes and two long notes, in Single beside Pump
//! single, still just after the first long note's end, the second held.
//! Ticked counts the combo at each tick of a long note; Dance gives it
//! one result at its end (OK under Single's long note; Pump draws none,
//! as StepMania's pump game does, its combo counting the long note
//! once); By game each layout's own (Single's OK, Pump's ticks).

use std::rc::Rc;

use ddi_engine::demo::scene::{Framing, Scene, SceneKind, SceneNote};

use super::Env;
use super::chooser::{DrawFn, Picture, StillPicture};
use super::options_model::OptionsModel;
use crate::look::{self, call, quad};
use crate::screen::Cx;
use crate::state::settings::Settings;

const B: i64 = ddi_chart::TICKS_PER_BEAT;

/// The tiles' picture: two fields with their HUD side by side, a name
/// under each.
pub const PICTURE: [f32; 2] = [330.0, 230.0];

/// The share of the picture's height the names take under the parts.
const NAMES: f32 = 0.11;

/// A part's framing: its field and HUD (the gauge over the receptors, the
/// judgment and combo in the middle), the field a little left of the
/// middle so the score clears its last lane.
const PART: Framing = Framing::Field {
    lane: 0.15,
    at: 0.4,
    receptors: 0.2,
    hud: true,
};

/// The two layouts Holds' tiles show.
pub const HOLDS_LAYOUTS: [&str; 2] = ["dance-single", "pump-single"];

/// Holds' two long notes: the first's start and length, the second's
/// start and length (it starts while the first is held and is held past
/// the still).
pub const HOLD_AT: i64 = 4 * B;
pub const HOLD_LEN: i64 = 2 * B;
const SECOND_AT: i64 = 5 * B;
const SECOND_LEN: i64 = 3 * B;

/// `id`'s settings for value `i`, judged under a StepMania ruleset (ITG
/// where the player's is DDI) and played on `layout` as the scenes are.
pub fn judged_settings(model: &OptionsModel, id: &str, i: usize, layout: &str) -> Settings {
    let mut s = model.preview_settings_with(id, i);
    if s.ruleset == ddi_engine::rules::ddi::ID {
        s.ruleset = "itg".into();
    }
    super::options_scenes::scene_settings(&mut s, layout, 1.5);
    s.reverse = false;
    s
}

/// Holds' scene on a layout of `lanes` lanes: four taps on the outer
/// lanes, then two long notes side by side in the middle, the second
/// starting while the first is held, all hit; still just after the first
/// one's end (its OK up, where it has one) with the second still held,
/// its body in view.
pub fn holds_scene(lanes: u8) -> Scene {
    let middle = lanes / 2;
    let outer = [0, lanes - 1, 0, lanes - 1];
    let mut notes: Vec<SceneNote> = (0..4)
        .map(|k| SceneNote::tap(2 * B + k * B / 2, outer[k as usize]))
        .collect();
    for (tick, lane, len) in [
        (HOLD_AT, middle - 1, HOLD_LEN),
        (SECOND_AT, middle, SECOND_LEN),
    ] {
        notes.push(SceneNote {
            tick,
            lane,
            kind: SceneKind::Hold(len),
        });
    }
    let after = SECOND_AT + SECOND_LEN + B;
    notes.push(SceneNote::tap(after, 0));
    notes.push(SceneNote::tap(after + B / 2, lanes - 1));
    let presses = Scene::hit_all(&notes, &[]);
    let mut sc = Scene::new(
        150.0,
        notes,
        presses,
        9 * B,
        HOLD_AT + HOLD_LEN + B / 4,
        PART,
    );
    sc.from = B;
    sc
}

/// A part of a tile: `scene` played in `settings`.
fn part(settings: Settings, scene: Scene) -> StillPicture {
    match StillPicture::scene(settings, scene, None) {
        Picture::Still(p) => *p,
        _ => unreachable!("a scene is a still"),
    }
}

/// Holds' tile for value `i`: Single beside Pump single.
pub fn holds(model: &OptionsModel, id: &str, i: usize) -> Option<Picture> {
    let [a, b] = HOLDS_LAYOUTS.map(|layout| {
        let lanes = ddi_chart::Layout::builtin(layout).map_or(4, |l| l.lane_count()) as u8;
        part(judged_settings(model, id, i, layout), holds_scene(lanes))
    });
    let names = HOLDS_LAYOUTS.map(|l| String::from(super::data::style_name(l, "")));
    Some(StillPicture::pair(a, b, Some(names_under(names))))
}

/// The names under a pair's two parts, each on a plate at the foot of
/// its part.
fn names_under(names: [String; 2]) -> DrawFn {
    Rc::new(move |env: &Env, [w, h]: [f32; 2], _: &mut Cx| {
        let k = w / PICTURE[0];
        let half = w * (1.0 - super::chooser::PAIR_GAP) / 2.0;
        let band = h * NAMES;
        let y = h / 2.0 - band / 2.0;
        let mut parts = Vec::new();
        for (j, name) in names.iter().enumerate() {
            let x = if j == 0 {
                -w / 2.0 + half / 2.0
            } else {
                w / 2.0 - half / 2.0
            };
            let mut plate = quad(&format!("Plate{j}"), [half, band], env.color("Preview"));
            plate.base_alpha = 0.82;
            call(&mut plate, "xy", &[x, y]);
            parts.push(plate);
            let mut t = env.text(&format!("Name{j}"), name, 12.0 * k, 600, "Text");
            look::ellipsized(&mut t, half - 8.0 * k);
            call(&mut t, "xy", &[x, y]);
            parts.push(t);
        }
        super::frame("Parts", parts)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::options_model::World;
    use ddi_engine::demo::scene::ScenePlay;
    use ddi_engine::rules::presets::HoldStyle;

    fn model() -> OptionsModel {
        let s = Settings {
            ruleset: "itg".into(),
            ..Settings::default()
        };
        OptionsModel::new(s, World::default())
    }

    /// The scene's frame at its still's moment, played as the shells
    /// play it: in `s`, on its style, judged by the rules `s` gives it.
    fn at_moment(s: &Settings, sc: &Scene) -> ddi_engine::frame::Frame {
        let rules = s.demo_rules(&s.style);
        let mut play = ScenePlay::new(sc, &s.style, s.play_options(None), &rules).expect("a play");
        let t = sc.moment_seconds();
        play.step(t).frame
    }

    /// The parts of a tile: each still's settings and scene.
    fn parts(p: Picture) -> Vec<(Settings, Scene)> {
        let Picture::Still(p) = p else {
            panic!("a still")
        };
        let beside = p.beside.clone().expect("a pair");
        [*p, *beside]
            .into_iter()
            .map(|p| {
                (
                    p.settings.clone(),
                    p.subject.scene().expect("a scene").clone(),
                )
            })
            .collect()
    }

    /// Holds' chooser's tiles are these pairs of scenes: the
    /// rows' own pictures, drawn by the game.
    #[test]
    fn holds_tiles_are_pairs_of_scenes() {
        let m = model();
        for (id, n) in [("holds", 3)] {
            let tiles = super::super::options_scenes::explained(&m, id, n, |_| true);
            assert_eq!(tiles.len(), n);
            for t in tiles {
                assert_eq!(parts(t.expect(id)).len(), 2, "{id}");
            }
        }
    }

    /// Holds: under Ticked the combo counts the long note's ticks on both
    /// layouts; under Dance one result, OK, at its end on both; By game
    /// Single's OK beside Pump's ticks.
    #[test]
    fn holds_tiles_show_each_rule_on_both_layouts() {
        let m = model();
        let styles = HoldStyle::ALL;
        let mut seen = Vec::new();
        for (i, style) in styles.iter().enumerate() {
            let p = holds(&m, "holds", i).expect("a picture");
            let mut row = Vec::new();
            for (s, sc) in parts(p) {
                assert_eq!(s.holds, *style);
                assert_eq!(s.ruleset, "itg");
                let f = at_moment(&s, &sc);
                let ok = f.holds.flashes.iter().any(|h| h.held);
                row.push((s.style.clone(), f.combo, ok));
            }
            seen.push(row);
        }
        let by = |i: usize, j: usize| seen[i][j].clone();
        let game = styles.iter().position(|s| *s == HoldStyle::ByGame).unwrap();
        let dance = styles.iter().position(|s| *s == HoldStyle::Dance).unwrap();
        let ticked = styles.iter().position(|s| *s == HoldStyle::Ticked).unwrap();
        for j in 0..2 {
            // Four taps and the two heads: 6; the ticks more.
            assert_eq!(by(dance, j).1, 6, "{seen:?}");
            assert!(by(ticked, j).1 > 9, "Ticked's ticks: {seen:?}");
            assert!(!by(ticked, j).2, "no OK when ticked: {seen:?}");
        }
        // Dance's OK under Single's long note; Pump shows none, as
        // StepMania's pump game draws no hold judgment.
        assert!(by(dance, 0).2, "Dance's OK: {seen:?}");
        assert!(!by(dance, 1).2, "{seen:?}");
        assert_eq!((by(game, 0).1, by(game, 0).2), (6, true), "{seen:?}");
        assert!(by(game, 1).1 > 9 && !by(game, 1).2, "{seen:?}");
    }
}
