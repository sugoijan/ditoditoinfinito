//! Whose each stored value is: every key the game keeps through
//! [`crate::storage`] (desktop's `storage.json` and the process's memory;
//! the web's `localStorage` and `sessionStorage`), every key the web's
//! pages read or write themselves, and the web's database's stores, each
//! classified by [`Scope`] (plan `steam`, "Profiles and explicit
//! imports"). Nothing here moves or splits a value: the list says what
//! is there today, and a test in each shell fails on a key it does not
//! know. Desktop's files are listed beside its folders
//! (`ddi_desktop::profile`).

/// Whose a value is.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    /// This computer's, whoever plays: the library, installed skins and
    /// announcers, caches, the devices' calibration, the window.
    Machine,
    /// The player's own: settings, choices, favorites, the history, work
    /// in progress.
    Personal,
    /// The signed-in account's alone: sign-in, rooms, what a trip through
    /// a sign-in carries.
    Account,
}

/// Where a key lives.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    /// [`crate::storage::Area::Local`]: `localStorage`; desktop's
    /// `storage.json`.
    Local,
    /// [`crate::storage::Area::Session`]: `sessionStorage`; desktop's
    /// memory.
    Session,
    /// A store of the web's database (`ddi-library`, IndexedDB).
    Database,
    /// Keys in the web's database's `files` store starting with the name.
    DatabaseFiles,
}

/// One stored key, or a family of keys sharing a prefix.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub name: &'static str,
    pub place: Place,
    pub scope: Scope,
    /// `name` is a prefix: every key that starts with it.
    pub prefix: bool,
    /// The classification is a judgment, not settled (a value of another
    /// scope is inside, or the case could go either way).
    pub proposed: bool,
}

const fn key(name: &'static str, place: Place, scope: Scope) -> Key {
    Key {
        name,
        place,
        scope,
        prefix: false,
        proposed: false,
    }
}

const fn prefix(mut k: Key) -> Key {
    k.prefix = true;
    k
}

const fn proposed(mut k: Key) -> Key {
    k.proposed = true;
    k
}

use Place::{Database, DatabaseFiles, Local, Session};
use Scope::{Account, Machine, Personal};

/// Every key, by place.
pub const KEYS: &[Key] = &[
    // Settings: personal, but the devices' calibration
    // (`audio_profiles`, `display_profiles`) and its sound output
    // (`sound_output`) are this computer's, and the share token and the
    // Twitch room defaults are the account's, all inside this one value.
    proposed(key("ddi.settings.v1", Local, Personal)),
    key("ddi.favorites.v1", Local, Personal),
    // The achievements awarded, and when.
    proposed(key("ddi.achievements.v1", Local, Personal)),
    key("ddi.editor.v1", Local, Personal),
    // A song's own autosave, `ddi.editor.v1:<name>`.
    prefix(key("ddi.editor.v1:", Local, Personal)),
    key("ddi.studio.examples", Local, Personal),
    // Chart ratings worked out from the charts: caches.
    key("ddi.msd.v1", Local, Machine),
    key("ddi.estimate.v1", Local, Machine),
    // The web's loading: what the last load took.
    key("ddi.preload.v1", Local, Machine),
    key("ddi.boot.v1", Local, Machine),
    // Desktop's own.
    proposed(key("ddi.desktop.window.v1", Local, Machine)),
    key("ddi.desktop.start.v1", Local, Machine),
    key("ddi.desktop.folders.v1", Local, Machine),
    proposed(key("ddi.desktop.hidden.v1", Local, Machine)),
    key("ddi.desktop.offer.v1", Local, Machine),
    key("ddi.desktop.sources.v1", Local, Machine),
    // Kept as written by builds that had a URL importer; read by none.
    key("ddi.danoni.origins.v1", Local, Machine),
    // The song list's place: for the session, and as last left.
    key("ddi.menu.v1", Local, Personal),
    key("ddi.menu.v1", Session, Personal),
    key("ddi.room.menu.v1", Session, Personal),
    // Across a trip through a sign-in, and a room's choices for the
    // session.
    key("ddi.mp.twitch", Session, Account),
    key("ddi.mp.twitch.chat", Session, Account),
    key("ddi.mp.host.trip", Session, Account),
    key("ddi.mp.after", Session, Account),
    key("ddi.mp.chatdeclined", Session, Account),
    key("ddi.mp.twitch.lost", Session, Account),
    key("ddi.mp.host.declined", Session, Account),
    // Error reports sent this session, and the tab's testing aids.
    key("ddi.errors.v1", Session, Machine),
    key("ddi.crash.reloads", Session, Machine),
    key("ddi.log", Session, Machine),
    key("ddi.perf", Session, Machine),
    key("ddi.load", Session, Machine),
    key("ddi.touchlook", Session, Machine),
    key("ddi.msdslow", Session, Machine),
    key("ddi.mpfakechat", Session, Machine),
    // The web's database.
    key("songs", Database, Machine),
    key("files", Database, Machine),
    key("noteskins", Database, Machine),
    key("announcers", Database, Machine),
    key("plays", Database, Personal),
    key("play_summaries", Database, Personal),
    // In `files`: the announcer studio's draft and recordings, and the
    // songs an online room's stages read.
    proposed(prefix(key("studio/", DatabaseFiles, Personal))),
    proposed(prefix(key("room/", DatabaseFiles, Account))),
];

/// The web's database's name: not a key, the place of [`Place::Database`].
pub const DATABASE: &str = "ddi-library";

/// The entry that classifies `name` at `place`: the exact key, else the
/// longest prefix entry it starts with. A file in the database's `files`
/// store that no [`Place::DatabaseFiles`] entry names is the `files`
/// store's.
pub fn find(place: Place, name: &str) -> Option<&'static Key> {
    let exact = KEYS
        .iter()
        .find(|k| k.place == place && !k.prefix && k.name == name);
    exact.or_else(|| {
        KEYS.iter()
            .filter(|k| k.place == place && k.prefix && name.starts_with(k.name))
            .max_by_key(|k| k.name.len())
    })
}

/// [`find`] in either storage area (a key's text alone).
pub fn find_stored(name: &str) -> Option<&'static Key> {
    find(Place::Local, name).or_else(|| find(Place::Session, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_key_is_listed_once_in_its_place() {
        for (i, a) in KEYS.iter().enumerate() {
            for b in &KEYS[i + 1..] {
                assert!(
                    !(a.place == b.place && a.name == b.name),
                    "{} twice in {:?}",
                    a.name,
                    a.place
                );
            }
        }
    }

    #[test]
    fn keys_are_found_exactly_or_by_prefix() {
        assert_eq!(
            find_stored("ddi.settings.v1").map(|k| k.scope),
            Some(Scope::Personal)
        );
        assert_eq!(
            find_stored("ddi.editor.v1:a-song").map(|k| k.name),
            Some("ddi.editor.v1:")
        );
        assert_eq!(find_stored("ddi.editor.v1").map(|k| k.prefix), Some(false));
        assert_eq!(
            find(Place::DatabaseFiles, "room/abc/x.ogg").map(|k| k.scope),
            Some(Scope::Account)
        );
        assert_eq!(find_stored(concat!("ddi", ".unknown.v1")), None);
        assert_eq!(find(Place::Local, "ddi.room.menu.v1"), None);
        assert!(find(Place::Session, "ddi.room.menu.v1").is_some());
    }
}
