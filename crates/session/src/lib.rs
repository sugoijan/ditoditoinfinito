//! One play session for both shells (`docs/plans/desktop.md`, D1 and step
//! 7.1): what a play does, platform-free, over `ddi_platform`'s traits.
//! The web (`crates/web/src/play.rs`) and the desktop run the same code; each
//! shell brings its audio (`AudioBackend`), its inputs ([`play::Inputs`])
//! and its drawing.
//!
//! - [`play`]: the play itself: the engine's `Player`, the bindings, the
//!   cancel gesture, autoplay (also through a test pad), the fail's fade
//!   and hold, a work's `startFrame`/`endFrame` fades, the facts a play is
//!   recorded with.
//! - [`calibration`]: the converging calibration's modes, generated chart
//!   and click track.
//! - [`listen`]: the chart editor's music from a second on, and the
//!   second heard.
//! - [`backgrounds`]: the frame backgrounds are fitted into, the sides
//!   their images are kept at, the refresh rate measured from frames, the
//!   automatic video setting's step.
//! - [`movies`]: a play's background movies: which segments have a
//!   decoder, their tracks, the frames due and what shows (the shell
//!   opens the decoders and makes the textures).
//! - [`stage`]: a Dancing☆Onigiri work's layers' timeline in a play.
//! - [`battle`]: a multiplayer stage's CPU opponents judged beside the
//!   play, what it shows of them, and its outcome as the room's ranking.
//! - [`scripted`]: a song's scripted backgrounds and foregrounds in a
//!   play: their Lua, the commands at each change, their updates within a
//!   budget, what each draws.
//! - [`record`]: what the play history keeps of a play.
//! - [`preview`]: song select's previews' length and fades; Settings'
//!   sound previews' loops ([`preview::mix`]).
//! - [`sounds`]: the mine sound and the assist clap, made in code.

pub mod announcer;
pub mod backgrounds;
pub mod battle;
pub mod calibration;
pub mod chat;
pub mod hand_load;
pub mod listen;
pub mod movies;
pub mod perf;
pub mod play;
pub mod preview;
pub mod record;
pub mod said;
pub mod scripted;
pub mod sounds;
pub mod stage;
pub mod stutter;

/// Whose decode of an MP3 `song`'s notes are timed against: StepMania's
/// for a simfile, Chrome's for a Dancing☆Onigiri work (danoniplus plays
/// the browser's own decode; PLAN.md decision 46).
pub fn music_target(song: &ddi_chart::Song) -> ddi_platform::mp3::Target {
    if song.source.format == ddi_chart::SourceFormat::Danoni {
        ddi_platform::mp3::Target::Chromium
    } else {
        ddi_platform::mp3::Target::StepMania
    }
}

/// [`music_target`] from what the library knows of a song: its chart
/// stored as a Dancing☆Onigiri work's.
pub fn music_target_of(entry: &ddi_library::manifest::ManifestEntry) -> ddi_platform::mp3::Target {
    if entry.is_danoni_work() {
        ddi_platform::mp3::Target::Chromium
    } else {
        ddi_platform::mp3::Target::StepMania
    }
}

/// TESTS: the bundled songs as the game loads them.
#[cfg(test)]
pub(crate) mod test_songs {
    /// The bundled song in folder `id` of `assets/songs/`, read as the
    /// game reads a simfile (`ddi_library::scan::parse_simfile`: its
    /// generated charts after its own, whose indexes stay theirs).
    pub(crate) fn bundled(id: &str) -> ddi_chart::Song {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/songs")
            .join(id);
        let path = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .find(|p| p.extension().is_some_and(|e| e == "ssc" || e == "sm"))
            .unwrap();
        let ext = path.extension().unwrap().to_string_lossy().into_owned();
        ddi_library::scan::parse_simfile(&std::fs::read_to_string(path).unwrap(), &ext).unwrap()
    }
}
