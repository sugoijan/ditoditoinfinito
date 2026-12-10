//! Records both shells write, written once (round S6C,
//! `docs/plans/logging.md`, "Who may say what"): each shell's copy of the
//! same record, its target, level, message and fields, moved here, so the
//! two cannot drift apart. What a shell alone knows comes in as a value
//! already said (a [`Said`]: an error in the words its `said` function
//! gives it, desktop's `ddi_session::said::other`, the web's `js_error`),
//! or as the skin's key, said here. The census
//! (`crates/log/tests/census.rs`) reads this file with the shells'.

use std::fmt::Display;

use ddi_noteskin::said::{self, Said};

/// A skin `key` did not load (`ddi_noteskin::Skin::load`'s error, said
/// by `ddi_noteskin::said::load_error`).
pub fn skin_not_loaded(key: &str, e: &ddi_noteskin::LoadError) {
    ddi_log::warn!(
        target: "ddi::skin",
        skin = %said::skin(key),
        error = %said::load_error(key, e),
        "not loaded"
    );
}

/// Skin `key`'s Lua off for this load, `why` its stop's words.
pub fn skin_lua_off(key: &str, why: &str) {
    ddi_log::info!(
        target: "ddi::skin",
        skin = %said::skin(key),
        why = %said::skin_text(key, why),
        "its Lua is off"
    );
}

/// Skin `key`'s Lua stopped (at a load or in a play) by `cause`.
pub fn skin_lua_stopped(key: &str, cause: ddi_noteskin::stops::Cause, why: &str) {
    ddi_log::warn!(
        target: "ddi::skin",
        skin = %said::skin(key),
        cause = match cause {
            ddi_noteskin::stops::Cause::Clock => "clock",
            ddi_noteskin::stops::Cause::Skin => "skin",
        },
        why = %said::skin_text(key, why),
        "its Lua stopped"
    );
}

/// A note skin `key`'s load left (its Lua's words).
pub fn skin_note(key: &str, note: &str) {
    ddi_log::info!(
        target: "ddi::skin",
        skin = %said::skin(key),
        note = %said::skin_text(key, note),
        "a note on its load"
    );
}

/// Skin `key` loaded, its images' report in short (counts and sizes).
pub fn skin_loaded(key: &str, report: &dyn Display) {
    ddi_log::info!(target: "ddi::skin", skin = %said::skin(key), report = %report, "loaded");
}

/// A component's file `file` of skin `skin` (said) not read: `error`,
/// the component reader's words.
pub fn skin_parts_unread(skin: &Said, file: &str, error: &dyn Display) {
    ddi_log::warn!(
        target: "ddi::skin",
        skin = %skin,
        file = %file,
        error = %error,
        "a component's parts were not read"
    );
}

/// Image `file` of skin `skin` (said) left out: the skin's images too
/// large together.
pub fn skin_too_large(skin: &Said, file: &str) {
    ddi_log::warn!(
        target: "ddi::skin",
        skin = %skin,
        file = %file,
        "left out: its images are too large together"
    );
}

/// Image `file` of skin `skin` (said) not read: `error`, the image
/// reader's words.
pub fn skin_image_unread(skin: &Said, file: &str, error: &dyn Display) {
    ddi_log::warn!(
        target: "ddi::skin",
        skin = %skin,
        file = %file,
        error = %error,
        "an image was not read"
    );
}

/// A note a song's scripts' load left (`note`, its words, said by
/// `ddi_noteskin::said::song_text`).
pub fn scripts_note(note: &str) {
    ddi_log::info!(
        target: "ddi::scripts",
        note = %said::song_text(note),
        "a note on their load"
    );
}

/// A song's scripts did not load, `why` their loader's words.
pub fn scripts_unloaded(why: &str) {
    ddi_log::warn!(
        target: "ddi::scripts",
        why = %said::song_text(why),
        "the song's scripts did not load"
    );
}

/// A sound a song's scripts name not read, by its kind (`not read`, `not
/// decoded`).
pub fn script_sound_unread(kind: &'static str) {
    ddi_log::warn!(target: "ddi::scripts", kind, "a sound was not read");
}

/// A sound a song's script asked for not played (said once a play).
pub fn script_sound_failed(error: &Said) {
    ddi_log::warn!(target: "ddi::scripts", error = %error, "a script's sound was not played");
}

/// An emote of a room's chat not fetched (`via`: straight or through
/// our server's proxy).
pub fn emote_unfetched(via: ddi_chat::cache::Via, error: &Said) {
    ddi_log::warn!(target: "ddi::chat", via = ?via, error = %error, "an emote was not fetched");
}

/// Settings' chat pictures: a provider's global set read (`answer`: its
/// size in bytes, or why not).
pub fn picture_set_read(provider: &str, via: ddi_chat::cache::Via, answer: Result<usize, Said<'_>>) {
    ddi_log::debug!(
        target: "ddi::chat",
        provider,
        via = ?via,
        answer = %match answer {
            Ok(bytes) => format!("{bytes} bytes"),
            Err(e) => e.to_string(),
        },
        "picture emotes: a global set read"
    );
}

/// Settings' chat pictures: an emote not fetched.
pub fn picture_emote_unfetched(via: ddi_chat::cache::Via, error: &Said) {
    ddi_log::warn!(
        target: "ddi::chat",
        via = ?via,
        error = %error,
        "picture emotes: an emote was not fetched"
    );
}

/// The choosers' music or picture (`what`) not made.
pub fn chooser_music_unmade(what: &'static str, error: &Said) {
    ddi_log::warn!(target: "ddi::chooser_music", what, error = %error, "not made");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An imported skin is said `imported` by every record both shells
    /// write of it, never by its key (a folder's name).
    #[test]
    fn an_imported_skin_is_never_named() {
        let cap = ddi_log::testing::capture("debug");
        let key = "imported:My Own Skin";
        skin_note(key, "a note");
        skin_lua_off(key, "stopped");
        skin_loaded(key, &"2 images");
        let records = cap.take();
        assert_eq!(records.len(), 3);
        for r in records {
            assert_eq!(r.field("skin").map(|v| v.to_string()).as_deref(), Some("imported"));
        }
    }

    /// A play the history did not keep is an `error` from either shell
    /// (round S6C: the web's was a warning).
    #[test]
    fn a_play_not_kept_is_an_error() {
        let cap = ddi_log::testing::capture("debug");
        crate::play_log::not_kept(&Said::ours("failed"));
        let records = cap.take();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].level, ddi_log::Level::Error);
        assert_eq!(records[0].message, "the play was not kept");
    }
}
