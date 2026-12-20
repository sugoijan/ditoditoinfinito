//! Whose each thing desktop keeps is, and where a profile's own things
//! are (plan `steam`, "Profiles and explicit imports").
//!
//! [`FILES`] lists every file and folder the game writes in its
//! configuration, data and cache folders ([`crate::paths`]), each
//! classified by [`Scope`] (the keys inside `storage.json` are
//! `ddi_platform::profile`'s); `tests/profile_files.rs` runs the game's
//! own start under a scratch home and fails on anything written there
//! that this list does not know.
//!
//! The things that are not this computer's (the player's settings file
//! and history, the account's session and rooms' songs) are found through
//! one resolver, [`personal`] and [`account`], for the run's profile
//! ([`Profile`]). There is one profile today, the standalone one, whose
//! things are where they have always been: the resolver returns exactly
//! the folders the game used before it. Nothing moves.

use std::path::PathBuf;

pub use ddi_platform::profile::Scope;

/// Whose things a run opens.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Profile {
    /// The game's own profile: the configuration and data folders
    /// themselves.
    Standalone,
}

/// The run's profile: its launch's, resolved before the settings are
/// read ([`crate::launch`]).
pub fn current() -> Profile {
    crate::launch::current().profile()
}

/// A profile's own file or folder.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Personal {
    /// `storage.json`: the stored values ([`crate::store`]).
    Storage,
    /// `plays/`: the history ([`crate::history`]).
    Plays,
}

/// The signed-in account's own file or folder.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Account {
    /// `online-session`: the session with our server ([`crate::online`]).
    OnlineSession,
    /// `rooms/`: online rooms' songs, a folder a room ([`crate::share`]).
    RoomSongs,
}

/// The stored values' file, in the configuration folder: the resolver's
/// and [`FILES`]'.
pub const STORAGE_FILE: &str = "storage.json";
/// The history's folder, in the data folder (in the configuration folder
/// before the plays moved, [`crate::plays::default_dir`]).
pub const PLAYS_FOLDER: &str = "plays";
/// The session with our server's file, in the configuration folder.
pub const ONLINE_SESSION_FILE: &str = "online-session";

/// Where `what` is for the run's profile.
pub fn personal(what: Personal) -> Option<PathBuf> {
    personal_in(current(), what)
}

/// Where `what` is for `profile`.
pub fn personal_in(profile: Profile, what: Personal) -> Option<PathBuf> {
    match (profile, what) {
        (Profile::Standalone, Personal::Storage) => {
            Some(crate::paths::config_dir()?.join(STORAGE_FILE))
        }
        (Profile::Standalone, Personal::Plays) => {
            Some(crate::paths::data_dir()?.join(PLAYS_FOLDER))
        }
    }
}

/// Where `what` is for the run's profile's account.
pub fn account(what: Account) -> Option<PathBuf> {
    account_in(current(), what)
}

/// Where `what` is for `profile`'s account.
pub fn account_in(profile: Profile, what: Account) -> Option<PathBuf> {
    match (profile, what) {
        (Profile::Standalone, Account::OnlineSession) => {
            Some(crate::paths::config_dir()?.join(ONLINE_SESSION_FILE))
        }
        (Profile::Standalone, Account::RoomSongs) => {
            Some(crate::paths::cache_dir()?.join(crate::cache::plan::ROOMS))
        }
    }
}

/// One of the run's three folders ([`crate::paths`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Folder {
    Config,
    Data,
    Cache,
}

/// How a [`File`] names what it covers, relative to its folder,
/// `/`-separated.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Name {
    /// This file.
    Is(&'static str),
    /// Files and folders at the folder's top whose names start with this,
    /// and everything in such a folder.
    Starts(&'static str),
    /// This folder and everything in it.
    Under(&'static str),
}

/// What a file holds.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Holds {
    /// Things of one scope.
    Only(Scope),
    /// Stored values, each of its key's scope (`ddi_platform::profile`).
    Keys,
}

/// One file or folder the game writes.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub folder: Folder,
    pub name: Name,
    pub holds: Holds,
    /// The classification is a judgment, not settled.
    pub proposed: bool,
}

const fn file(folder: Folder, name: Name, scope: Scope) -> File {
    File {
        folder,
        name,
        holds: Holds::Only(scope),
        proposed: false,
    }
}

const fn proposed(mut f: File) -> File {
    f.proposed = true;
    f
}

use Folder::{Cache, Config, Data};
use Name::{Is, Starts, Under};
use Scope::{Account as Acct, Machine, Personal as Own};

/// Every file and folder the game writes in its folders.
pub const FILES: &[File] = &[
    File {
        folder: Config,
        name: Is(STORAGE_FILE),
        holds: Holds::Keys,
        proposed: false,
    },
    // An unreadable `storage.json` kept aside (`storage.json.bad`,
    // `storage.json.bad.<n>`).
    File {
        folder: Config,
        name: Starts("storage.json.bad"),
        holds: Holds::Keys,
        proposed: false,
    },
    file(Config, Is("instance.lock"), Machine),
    file(Config, Is(ONLINE_SESSION_FILE), Acct),
    proposed(file(Config, Is(ddi_source_host::switches::FILE), Machine)),
    // Where plays were kept before they moved to the data folder; moved
    // when the history opens.
    file(Config, Under(PLAYS_FOLDER), Own),
    file(Data, Under(PLAYS_FOLDER), Own),
    file(Data, Is("editor-autosave.json"), Own),
    file(Data, Under("editor-autosave"), Own),
    proposed(file(Data, Under("studio"), Own)),
    file(Data, Under("announcers"), Machine),
    file(Data, Under("Songs"), Machine),
    file(Data, Under("sources"), Machine),
    file(Data, Under("plugins"), Machine),
    proposed(file(Data, Under("plugin-data"), Machine)),
    file(Data, Under("plugin-songs"), Machine),
    file(Data, Under("danoni"), Machine),
    proposed(file(Data, Is(crate::chat::REPORT_FILE), Acct)),
    file(Cache, Is(crate::library::CACHE_FILE), Machine),
    file(Cache, Is("start-log-seen.txt"), Machine),
    file(Cache, Under(crate::cache::plan::PREVIEWS), Machine),
    file(Cache, Under(crate::cache::plan::MOVIES), Machine),
    file(Cache, Under(crate::cache::plan::EMOTES), Machine),
    file(Cache, Under(crate::cache::plan::PLUGINS), Machine),
    file(Cache, Under(crate::cache::plan::DANONI), Machine),
    file(Cache, Under(crate::cache::plan::SOURCES), Machine),
    file(Cache, Starts(crate::cache::plan::SOURCE_CHECK), Machine),
    proposed(file(Cache, Under(crate::cache::plan::SHARES), Machine)),
    file(Cache, Under(crate::cache::plan::ROOMS), Acct),
    file(Cache, Under(crate::cache::plan::LOGS), Machine),
    file(Cache, Under(crate::cache::plan::TRASH), Machine),
    file(Cache, Is(crate::cache::plan::USERS), Machine),
];

/// What a file's name ends with while it is written whole
/// ([`crate::paths::write_whole`]): `<name>.<process>-<n>.tmp`, the scope
/// of the file it becomes.
pub const WRITING: &str = ".tmp";

impl Name {
    fn covers(self, path: &str) -> bool {
        match self {
            Name::Is(n) => path == n,
            Name::Starts(n) => path.split('/').next().is_some_and(|top| top.starts_with(n)),
            Name::Under(n) => {
                path == n
                    || path.strip_suffix('/') == Some(n)
                    || path.strip_prefix(n).is_some_and(|r| r.starts_with('/'))
            }
        }
    }
}

/// The entry that covers `path` (relative to `folder`, `/`-separated, a
/// folder's with or without its trailing `/`); a file being written whole
/// is its target's.
pub fn find(folder: Folder, path: &str) -> Option<&'static File> {
    let path = written_as(path).unwrap_or(path);
    FILES
        .iter()
        .find(|f| f.folder == folder && f.name.covers(path))
}

/// `path` being written whole: the file it becomes.
fn written_as(path: &str) -> Option<&str> {
    let stem = path.strip_suffix(WRITING)?;
    let (target, tag) = stem.rsplit_once('.')?;
    let (process, n) = tag.split_once('-')?;
    (!process.is_empty()
        && process.bytes().all(|b| b.is_ascii_digit())
        && !n.is_empty()
        && n.bytes().all(|b| b.is_ascii_digit()))
    .then_some(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_standalone_profile_is_where_the_game_always_kept_things() {
        let config = crate::paths::config_dir().unwrap();
        let data = crate::paths::data_dir().unwrap();
        let cache = crate::paths::cache_dir().unwrap();
        assert_eq!(current(), Profile::Standalone);
        assert_eq!(
            personal(Personal::Storage),
            Some(config.join("storage.json"))
        );
        assert_eq!(personal(Personal::Plays), Some(data.join("plays")));
        assert_eq!(
            account(Account::OnlineSession),
            Some(config.join("online-session"))
        );
        assert_eq!(account(Account::RoomSongs), Some(cache.join("rooms")));
        // And the modules that use them give the same.
        assert_eq!(
            crate::store::default_path(),
            Some(config.join("storage.json"))
        );
        assert_eq!(crate::history::plays_dir(), Some(data.join("plays")));
        assert_eq!(crate::plays::default_dir(), Some(config.join("plays")));
        assert_eq!(
            crate::share::store_dir("r-1"),
            Some(cache.join("rooms").join("r-1"))
        );
    }

    #[test]
    fn names_cover_files_and_folders() {
        assert_eq!(
            find(Config, "storage.json").map(|f| f.holds),
            Some(Holds::Keys)
        );
        assert!(find(Config, "storage.json.bad.2").is_some());
        assert!(find(Config, "storage.json.12-3.tmp").is_some());
        assert_eq!(
            find(Data, "plays/000000000001000-00000007.json").map(|f| f.holds),
            Some(Holds::Only(Scope::Personal))
        );
        assert!(find(Data, "plays/").is_some());
        assert!(find(Data, "plays").is_some());
        assert!(find(Data, "playsx").is_none());
        assert!(find(Cache, "sources-check-123/x").is_some());
        assert!(find(Cache, "sources-check-123").is_some());
        assert!(find(Cache, "sources/x").is_some());
        assert!(
            find(Cache, "rooms/r-1/s/song.ogg")
                .is_some_and(|f| f.holds == Holds::Only(Scope::Account))
        );
        assert!(find(Config, "online-session.bak").is_none());
        assert!(find(Config, "unknown").is_none());
        assert!(find(Config, "storage.json.x-1.tmp").is_none());
    }

    #[test]
    fn each_file_is_listed_once() {
        for (i, a) in FILES.iter().enumerate() {
            for b in &FILES[i + 1..] {
                assert!(!(a.folder == b.folder && a.name == b.name), "{a:?} twice");
            }
        }
    }
}
