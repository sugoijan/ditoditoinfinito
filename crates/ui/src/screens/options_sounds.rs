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
//! The volumes' dials play [`crate::state::sound_preview::mix`] through
//! their own host.

use std::cell::RefCell;
use std::collections::HashMap;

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

/// A row's scene for each of its values (`None`: that value's tile plays
/// nothing).
type TileScene = fn(usize) -> Option<Scene>;

/// The rows whose tiles play a scene, by id.
const TILES: &[(&str, TileScene)] = &[
    ("assist_clap", |v| scene_tile("assist_clap", v)),
    ("mine_sound", |v| scene_tile("mine_sound", v)),
];

/// Whether any tile of row `id` plays a scene.
pub fn has_scenes(id: &str) -> bool {
    TILES.iter().any(|(k, _)| *k == id)
}

/// The scene of row `id`'s tile for `value`, where it plays one.
pub fn tile_scene(id: &str, value: usize) -> Option<Scene> {
    TILES.iter().find(|(k, _)| *k == id).and_then(|(_, f)| f(value))
}

/// The name of row `id`'s tile's scene for `value` (what is heard says
/// it: a tile's strip moves only while its own is heard).
pub fn scene_name(id: &str, value: usize) -> &'static str {
    match (id, value) {
        ("assist_clap", 0) => "assist_clap.off",
        ("assist_clap", _) => "assist_clap.on",
        ("mine_sound", 0) => "mine_sound.off",
        ("mine_sound", _) => "mine_sound.on",
        _ => "tile",
    }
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
    let part = if id == "mine_sound" { Part::Mine } else { Part::Clap };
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
    })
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
