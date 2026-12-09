//! Holds' and Fail's tiles (round PN, `docs/plans/ui-levels.md`, section
//! 43): each a real play the game stages and judges under the StepMania
//! ruleset the player has (ITG where they play DDI, which has neither
//! row), with the tile's choice, two stills of it side by side
//! ([`StillPicture::pair_above`]), a name under each in a row of its
//! own, clear of the notes.
//!
//! Holds: the same few notes and two long notes, in Single beside Pump
//! single, still just after the first long note's end, the second held.
//! Ticked counts the combo at each tick of a long note; Dance gives it
//! one result at its end (OK under Single's long note; Pump draws none,
//! as StepMania's pump game does, its combo counting the long note
//! once); By game each layout's own (Single's OK, Pump's ticks).
//!
//! Fail: one play at two moments, the life run out on misses and the
//! notes hit again, then missed at the end: a while after the life ran
//! out, and just after the song's end. Immediate has ended the play
//! (FAILED, the field cleared) in both; Delayed keeps playing with the
//! gauge empty, failed at the end; Fail at end fills the gauge again and
//! fails as it ends empty; Off fills it again and never fails.

use std::rc::Rc;

use ddi_engine::demo::scene::{Framing, Scene, SceneKind, SceneNote};

use super::Env;
use super::chooser::{DrawFn, Picture, StillPicture};
use super::options_model::OptionsModel;
use crate::look::{self, call};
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

/// The eighths of Fail's scene, their lanes stepping across and back.
const FAIL_NOTES: i64 = 110;

/// Notes missed at the start (four of them staged before the loop, so
/// the life is low as it starts) and at the end.
const MISSED_FIRST: i64 = 7;
const MISSED_LAST: i64 = 12;

/// The tick of Fail's note `k`.
fn fail_tick(k: i64) -> i64 {
    B + k * B / 2
}

/// The two moments of Fail's scene: a while after the life ran out (the
/// notes hit again for 42 beats, the gauge filled again to more than a
/// third of its width where it may, round PN's follow-up), and just after the song's
/// end (a second past its last note, when the play ends).
pub fn fail_moments() -> [i64; 2] {
    let last = fail_tick(FAIL_NOTES - 1);
    // The play ends a second after the last note (2.5 beats at 150).
    [fail_tick(MISSED_FIRST + 84), last + 5 * B / 2 + B / 4]
}

/// Fail's scene, still at `moment`: eighths, the first ones missed (the
/// life running out a beat into the loop), the rest hit, the last ones
/// missed again.
pub fn fail_scene(moment: i64) -> Scene {
    let lanes = [0u8, 1, 2, 3, 2, 1];
    let notes: Vec<SceneNote> = (0..FAIL_NOTES)
        .map(|k| SceneNote::tap(fail_tick(k), lanes[k as usize % lanes.len()]))
        .collect();
    let misses: Vec<(i64, u8)> = notes
        .iter()
        .enumerate()
        .filter(|(k, _)| {
            let k = *k as i64;
            !(MISSED_FIRST..FAIL_NOTES - MISSED_LAST).contains(&k)
        })
        .map(|(_, n)| (n.tick, n.lane))
        .collect();
    let presses = Scene::hit_all(&notes, &misses);
    let end = fail_moments()[1];
    let from = fail_tick(3) + B / 8;
    let mut sc = Scene::new(150.0, notes, presses, end + B - from, moment, PART);
    sc.from = from;
    // The score says nothing of the rule (0.00% where the play ended):
    // the life gauge alone.
    sc.score = false;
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
    Some(StillPicture::pair_above(a, b, NAMES, Some(names_under(names))))
}

/// Fail's tile for value `i`: its play a while after the life ran out
/// beside it just after the song's end.
pub fn fail(model: &OptionsModel, id: &str, i: usize) -> Option<Picture> {
    use ddi_l10n::msg::options as m;
    let [a, b] = fail_moments().map(|moment| {
        part(
            judged_settings(model, id, i, "dance-single"),
            fail_scene(moment),
        )
    });
    let names = [
        m::explain_fail_part_after().into(),
        m::explain_fail_part_end().into(),
    ];
    Some(StillPicture::pair_above(a, b, NAMES, Some(names_under(names))))
}

/// The names under a pair's two parts, each in the row left clear under
/// its part ([`StillPicture::pair_above`]), never over a note.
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
    use ddi_engine::rules::FailType;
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

    /// Holds' and Fail's choosers' tiles are these pairs of scenes: the
    /// rows' own pictures, drawn by the game.
    #[test]
    fn holds_and_fail_tiles_are_pairs_of_scenes() {
        let m = model();
        for (id, n) in [("holds", 3), ("fail", 4)] {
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

    /// Fail: each rule's two moments tell it apart: Immediate failed and
    /// ended at both; Delayed failed with the gauge empty and the play
    /// going on, then ended; Fail at end with the gauge filling again,
    /// then failed as the song ends empty; Off filling again and never
    /// failed.
    /// The share of the life gauge a life fills as the HUD draws it, less
    /// than life's own below full (`ddi_render::hud`'s `shown`, its
    /// firmness 0.8: half life fills 30%).
    fn drawn(life: f32) -> f32 {
        life * (0.2 + 0.8 * life)
    }

    #[test]
    fn fail_tiles_tell_each_rule_apart() {
        let m = model();
        let types = FailType::ALL;
        for (i, ty) in types.iter().enumerate() {
            let p = fail(&m, "fail", i).expect("a picture");
            let frames: Vec<_> = parts(p)
                .into_iter()
                .map(|(s, sc)| {
                    assert_eq!(s.stepmania.fail, *ty);
                    at_moment(&s, &sc)
                })
                .collect();
            let (after, end) = (&frames[0], &frames[1]);
            let shown = |f: &ddi_engine::frame::Frame| (f.failed, f.finished, f.life);
            match ty {
                FailType::Immediate => {
                    assert!(after.failed && after.finished, "{:?}", shown(after));
                    assert!(end.failed && end.finished, "{:?}", shown(end));
                }
                // Delayed's gauge stays empty; Fail at end's and Off's
                // fill a third of it or more as drawn (round PN's
                // follow-up: a sliver did not tell them apart).
                FailType::ImmediateContinue => {
                    assert!(!after.finished && after.life <= 0.0, "{:?}", shown(after));
                    assert!(end.failed && end.finished, "{:?}", shown(end));
                }
                FailType::EndOfSong => {
                    assert!(!after.finished && drawn(after.life) >= 1.0 / 3.0, "{:?}", shown(after));
                    assert!(end.failed && end.finished, "{:?}", shown(end));
                }
                FailType::Off => {
                    assert!(!after.finished && drawn(after.life) >= 1.0 / 3.0, "{:?}", shown(after));
                    assert!(!end.failed, "{:?}", shown(end));
                }
            }
        }
    }

    /// Fail's tiles (round PN's follow-up) show no score, which says
    /// nothing of the rule: its scenes ask for none and their frames carry
    /// none. Holds' keep theirs.
    #[test]
    fn fail_tiles_show_no_score() {
        let m = model();
        for i in 0..FailType::ALL.len() {
            for (s, sc) in parts(fail(&m, "fail", i).expect("a picture")) {
                assert!(!sc.score);
                assert_eq!(at_moment(&s, &sc).score.text(false), None);
            }
        }
        for (s, sc) in parts(holds(&m, "holds", 0).expect("a picture")) {
            assert!(sc.score);
            assert!(at_moment(&s, &sc).score.text(false).is_some());
        }
    }

    /// Holds' and Fail's names stand in a row of their own under the two
    /// parts, which are asked that much shorter: no note under a name.
    #[test]
    fn the_parts_names_stand_below_the_parts() {
        let m = model();
        for p in [holds(&m, "holds", 0), fail(&m, "fail", 0)] {
            let Some(Picture::Still(p)) = p else { panic!("a still") };
            // Asked at no size and sized after, as a card asks.
            let mut still = p.request("t".into(), [0, 0], false);
            still.size = [330, 230];
            assert!(still.beside.is_some());
            assert_eq!(still.parts(), [[145, 205], [145, 205]]);
        }
    }
}
