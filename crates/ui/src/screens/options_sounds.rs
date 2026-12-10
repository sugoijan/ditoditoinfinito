//! What a chooser's tiles play while they show (round PX-B,
//! `docs/plans/ui-levels.md`, section 27; round PX-D, section 29): for a
//! row, the [`Scene`] each of its values' tiles plays (the music's
//! excerpt, the announcer's lines and the game's own event sounds at given
//! seconds of a loop), which the chooser starts as the tile is focused and
//! stops as it closes (`options_shell::tile_sound`, each shell's
//! `OptionsPlatform::preview`).
//!
//! - **Assist clap**, **Mine sound**: the music of the sample song (the
//!   first bundled one, [`SAMPLE_BPM`]) under the tile's scene
//!   (`options_scenes`), its notes on the music's beats; On, the clap on
//!   every row of notes as the scene's play hits it (the mine sound as its
//!   mine is stepped on), at the seconds the scene's play says
//!   (`ScenePlay::sounds`); Off, the music alone. A loop of the sound is
//!   [`LOOPS`] loops of the scene, and the chooser's live tiles move on
//!   the second of it heard ([`clock`]): the picture follows the audio
//!   clock.
//!
//! - **An announcer's own parameter** (round LR, section 42: a pack's
//!   `[Parameter …]` of choices or a switch, Mood in the record's own
//!   pack): each value's tile the volumes' mix, the music with a line of
//!   the announcer chosen said over it, the line picked from the pack as
//!   its script resolves it with that value set and the player's other
//!   choices as stored ([`param_scene`], `Scene::voice`), so that what a
//!   value changes in what is said is heard tile by tile.
//!
//! The volumes' dials play [`crate::state::sound_preview::mix`] through
//! their own host.

use std::cell::RefCell;
use std::collections::HashMap;

use ddi_engine::demo::scene::SceneSound;

use super::options_model::OptionsModel;
use crate::state::settings::Settings;
use crate::state::sound_preview::{Cue, Part, Scene};

/// The sample song's tempo (Beatucada, the first bundled song, whose
/// preview starts on a downbeat): the tiles' scenes are played at it, so
/// that their notes fall on its beats (desktop's tests hold the song to
/// it).
pub const SAMPLE_BPM: f64 = 122.0;

/// The scene's loops a loop of its sound holds (a bar each: four bars of
/// music, which loop at a bar line).
pub const LOOPS: usize = 4;

/// The rows whose tiles play a scene, by id: the game's sound its scene
/// makes where the row is On (the clap on its rows, the mine sound on its
/// mine) and the names of its Off and On tiles' scenes.
const TILES: &[(&str, SceneSound, [&str; 2])] = &[
    ("assist_clap", SceneSound::Clap, ["assist_clap.off", "assist_clap.on"]),
    ("mine_sound", SceneSound::Mine, ["mine_sound.off", "mine_sound.on"]),
];

/// The sound row `id`'s tiles play, where they play a scene.
pub fn sound_of(id: &str) -> Option<SceneSound> {
    TILES.iter().find(|(k, ..)| *k == id).map(|&(_, sound, _)| sound)
}

/// Whether any tile of row `id` plays a scene.
pub fn has_scenes(id: &str) -> bool {
    sound_of(id).is_some()
}

/// The scene of row `id`'s tile for `value`, where it plays one.
pub fn tile_scene(id: &str, value: usize) -> Option<Scene> {
    sound_of(id)?;
    scene_tile(id, value)
}

/// An announcer's parameter's tiles' scenes' names, one a value (a
/// pack's choices are at most [`ddi_noteskin::params::MAX_CHOICES`]).
const PARAM_SCENES: [&str; 32] = [
    "announcer.param.0", "announcer.param.1", "announcer.param.2", "announcer.param.3",
    "announcer.param.4", "announcer.param.5", "announcer.param.6", "announcer.param.7",
    "announcer.param.8", "announcer.param.9", "announcer.param.10", "announcer.param.11",
    "announcer.param.12", "announcer.param.13", "announcer.param.14", "announcer.param.15",
    "announcer.param.16", "announcer.param.17", "announcer.param.18", "announcer.param.19",
    "announcer.param.20", "announcer.param.21", "announcer.param.22", "announcer.param.23",
    "announcer.param.24", "announcer.param.25", "announcer.param.26", "announcer.param.27",
    "announcer.param.28", "announcer.param.29", "announcer.param.30", "announcer.param.31",
];

/// Whether announcer parameter row `id`'s tiles each play a line said
/// under their value (round LR): a choice or a switch of the announcer
/// chosen, never a number; its Language row where the pack says the line
/// in each of its languages (round BP).
pub fn param_has_sound(model: &OptionsModel, id: &str) -> bool {
    model.announcer_values_with(id, 0).is_some()
}

/// Announcer parameter row `id`'s tile for `value`: the volumes' mix
/// ([`crate::state::sound_preview::mix`]), its line said with that value
/// set ([`OptionsModel::announcer_values_with`]).
pub fn param_scene(model: &OptionsModel, id: &str, value: usize) -> Option<Scene> {
    let voice = model.announcer_values_with(id, value)?;
    Some(Scene {
        name: param_scene_name(value),
        voice: Some(voice),
        ..crate::state::sound_preview::mix()
    })
}

/// Whether an announcer's tag row's tiles each say one of their own
/// takes (round PN, `super::options_takes`).
pub fn tag_has_sound(model: &OptionsModel, id: &str) -> bool {
    use super::options_choosers::{Kind, SwitchDraw, kind};
    kind(model, id) == Some(Kind::Switch(SwitchDraw::Takes))
}

/// An announcer's tag row's tile for `value`: the volumes' mix, the take
/// it says (Off one the tag leaves, On one carrying it) said over it.
pub fn take_scene(model: &OptionsModel, id: &str, value: usize) -> Option<Scene> {
    let take = super::options_takes::take_said(model, id, value == 1)?;
    Some(Scene {
        name: if value == 1 { "announcer.tag.on" } else { "announcer.tag.off" },
        take: Some(take),
        ..crate::state::sound_preview::mix()
    })
}

/// The name of an announcer parameter's tile's scene for `value`.
pub fn param_scene_name(value: usize) -> &'static str {
    PARAM_SCENES[value % PARAM_SCENES.len()]
}

/// The scene a chooser's tile of row `id` for `value` plays: its scene
/// ([`tile_scene`]), an announcer parameter's ([`param_scene`]) or an
/// announcer tag's ([`take_scene`]).
pub fn scene_for(model: &OptionsModel, id: &str, value: usize) -> Option<Scene> {
    tile_scene(id, value)
        .or_else(|| param_scene(model, id, value))
        .or_else(|| take_scene(model, id, value))
}

/// The name of row `id`'s tile's scene for `value` (what is heard says
/// it: a tile's strip moves only while its own is heard).
pub fn scene_name(id: &str, value: usize) -> &'static str {
    TILES
        .iter()
        .find(|(k, ..)| *k == id)
        .map_or("tile", |(_, _, names)| names[usize::from(value != 0)])
}

/// The live tiles' clock of a chooser of row `id` that plays its tiles'
/// scenes: the second of the sound heard now, 0 while none of its is (not
/// decoded yet, refused by the browser: the tiles stand at their
/// moment); `None` for another row.
pub fn clock(id: &str) -> Option<f64> {
    if !has_scenes(id) {
        return None;
    }
    let heard = crate::state::sound_preview::heard();
    Some(
        heard
            .filter(|h| h.scene == scene_name(id, 0) || h.scene == scene_name(id, 1))
            .map_or(0.0, |h| h.at),
    )
}

thread_local! {
    static MADE: RefCell<HashMap<(String, usize), Option<Scene>>> = RefCell::default();
}

/// Row `id`'s scene's sound for `value` (made once: the scene's play is
/// judged to know when its sounds fall).
fn scene_tile(id: &str, value: usize) -> Option<Scene> {
    let key = (id.to_string(), value);
    if let Some(s) = MADE.with_borrow(|m| m.get(&key).cloned()) {
        return s;
    }
    let made = make(id, value);
    MADE.with_borrow_mut(|m| m.insert(key, made.clone()));
    made
}

fn make(id: &str, value: usize) -> Option<Scene> {
    let part = part_of(sound_of(id)?);
    // The scene as the tiles draw it, its sounds with the row On.
    let on = Settings {
        assist_clap: true,
        mine_sound: true,
        ..Settings::default()
    };
    let (_, picture) = super::options_scenes::scene_of(id, on.clone())?;
    let times = super::options_scenes::scene_sounds(id, on);
    let l = picture.seconds();
    let moment = picture.moment_seconds();
    // The sound's second 0 is the picture's still moment ([`clock`] is a
    // live tile's clock from it): the music from a point of its bar as far
    // into a bar as the moment is into the scene's.
    let beat = picture.moment as f64 / ddi_chart::TICKS_PER_BEAT as f64;
    let music_from = (beat.rem_euclid(4.0) - 4.0) * 60.0 / picture.bpm;
    let mut cues: Vec<Cue> = if value == 0 {
        Vec::new()
    } else {
        (0..LOOPS)
            .flat_map(|k| {
                times
                    .iter()
                    .map(move |&t| Cue {
                        at: (t - moment).rem_euclid(l) + k as f64 * l,
                        part,
                    })
            })
            .collect()
    };
    cues.sort_by(|a, b| a.at.total_cmp(&b.at));
    Some(Scene {
        name: scene_name(id, value),
        length: l * LOOPS as f64,
        music: true,
        music_from,
        cues,
        voice: None,
        take: None,
    })
}

/// The part of a scene's sound that plays `sound`.
fn part_of(sound: SceneSound) -> Part {
    match sound {
        SceneSound::Clap => Part::Clap,
        SceneSound::Mine => Part::Mine,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Assist clap's On tile claps on every beat of its four bars, in
    /// step with its picture's rows; Off plays the music alone; Mine
    /// sound's On once a bar where its picture steps on the mine.
    #[test]
    fn a_tiles_sound_falls_where_its_picture_makes_it() {
        let beat = 60.0 / SAMPLE_BPM;
        let on = tile_scene("assist_clap", 1).unwrap();
        let off = tile_scene("assist_clap", 0).unwrap();
        assert!((on.length - 16.0 * beat).abs() < 1e-9, "{}", on.length);
        assert!(off.cues.is_empty() && off.music && on.music);
        assert_eq!((on.name, off.name), ("assist_clap.on", "assist_clap.off"));
        assert_eq!(on.cues.len(), 16, "{:?}", on.cues);
        // On the music's beats: the still's moment, the loop's second 0,
        // is an eighth of a beat before one (`options_scenes`), so each
        // clap falls an eighth of a beat into a beat of the loop; the
        // music starts so far into a bar.
        for c in &on.cues {
            assert_eq!(c.part, Part::Clap);
            let b = c.at / beat - 0.125;
            assert!((b.round() - b).abs() < 1e-6, "{b}");
        }
        assert!((on.music_from / beat - (6.875f64.rem_euclid(4.0) - 4.0)).abs() < 1e-9);
        let mine = tile_scene("mine_sound", 1).unwrap();
        assert_eq!(mine.cues.len(), 4, "{:?}", mine.cues);
        assert!(mine.cues.iter().all(|c| c.part == Part::Mine));
        // A bar apart, the first at the still's moment less its lead.
        for w in mine.cues.windows(2) {
            assert!((w[1].at - w[0].at - 4.0 * beat).abs() < 1e-9);
        }
        assert!(tile_scene("mine_sound", 0).unwrap().cues.is_empty());
        assert!(tile_scene("volume", 1).is_none());
    }
}
