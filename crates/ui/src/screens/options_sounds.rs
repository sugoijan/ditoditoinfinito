//! What a chooser's tiles play while they show (round PX-B,
//! `docs/plans/ui-levels.md`, section 27): for a row, the
//! [`Scene`](crate::state::sound_preview::Scene) each of its values'
//! tiles plays (the music's excerpt, the announcer's lines and the game's
//! own event sounds at given seconds of a loop), which the chooser starts
//! as the tile is focused and stops as it closes
//! (`options_shell::tile_sound`, each shell's `OptionsPlatform::preview`).
//!
//! The volumes' dials play [`crate::state::sound_preview::mix`] through
//! their own host. No tile has a scene yet: Assist clap's and Mine sound's
//! tiles get theirs with their moving pictures (a later round adds a row
//! here, `("assist_clap", clap_scene)`, its scene's cues at the seconds its
//! picture's notes are hit, `Part::Clap`).

use crate::state::sound_preview::Scene;

/// A row's scene for each of its values (`None`: that value's tile plays
/// nothing).
type TileScene = fn(usize) -> Option<Scene>;

/// The rows whose tiles play a scene, by id.
const TILES: &[(&str, TileScene)] = &[];

/// Whether any tile of row `id` plays a scene.
pub fn has_scenes(id: &str) -> bool {
    TILES.iter().any(|(k, _)| *k == id)
}

/// The scene of row `id`'s tile for `value`, where it plays one.
pub fn tile_scene(id: &str, value: usize) -> Option<Scene> {
    TILES.iter().find(|(k, _)| *k == id).and_then(|(_, f)| f(value))
}
