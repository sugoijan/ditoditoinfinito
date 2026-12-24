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
//! ([`Profile`]). The standalone profile's are where they have always
//! been, the folders themselves; every other profile's are in a folder of
//! its own beside them, [`PROFILES`]`/<key>/` in each of the three. No
//! launch opens another profile today ([`crate::launch`]). A platform
//! account's id is the player's own business: it is in its folder's name
//! and nowhere else, never in a record or in what is printed
//! ([`Profile`]'s `Debug`, `ddi_log::redact::accountless`).

use std::path::PathBuf;

pub use ddi_platform::profile::Scope;

/// Whose things a run opens.
#[derive(Copy, Clone, PartialEq, Eq, Hash)]
pub enum Profile {
    /// The game's own profile: the configuration, data and cache folders
    /// themselves.
    Standalone,
    /// Whoever plays where a platform should know the player and cannot
    /// say: one a home, shared by all of them.
    Guest,
    /// A platform's local account, by its id, opaque to the game
    /// (`ddi_platform::services::Identity::Known`).
    Account(u64),
}

/// An account's without its id.
impl std::fmt::Debug for Profile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Profile::Standalone => "Standalone",
            Profile::Guest => "Guest",
            Profile::Account(_) => "Account(…)",
        })
    }
}

/// The folder beside the standalone profile's things that holds the other
/// profiles' folders, in the configuration, data and cache folders alike.
pub const PROFILES: &str = "profiles";
const GUEST_KEY: &str = "guest";
/// What an account's folder's name starts with, its id in decimal after
/// (`ddi_log::redact` leaves the id out of what is written).
const ACCOUNT_KEY: &str = "account-";

impl Profile {
    /// The profile's folder's name in [`PROFILES`]: none for the
    /// standalone one.
    pub fn key(self) -> Option<String> {
        match self {
            Profile::Standalone => None,
            Profile::Guest => Some(GUEST_KEY.into()),
            Profile::Account(id) => Some(format!("{ACCOUNT_KEY}{id}")),
        }
    }

    /// The profile whose folder's name is `key`, exactly as
    /// [`Profile::key`] writes it.
    pub fn from_key(key: &str) -> Option<Profile> {
        let profile = match key.strip_prefix(ACCOUNT_KEY) {
            Some(id) => Profile::Account(id.parse().ok()?),
            None => Profile::Guest,
        };
        (profile.key().as_deref() == Some(key)).then_some(profile)
    }

    /// The profile's own folder in `folder`: `folder` itself for the
    /// standalone one.
    fn within(self, folder: PathBuf) -> PathBuf {
        match self.key() {
            None => folder,
            Some(key) => folder.join(PROFILES).join(key),
        }
    }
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
    /// `editor-autosave/`: the chart editor's autosaves, one a song
    /// ([`crate::editor`]).
    Autosaves,
    /// `editor-autosave.json`: the one autosave of earlier builds.
    OldAutosave,
    /// `studio/`: the announcer studio's draft ([`crate::studio`]).
    Studio,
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
/// before the plays moved, [`old_plays_in`]).
pub const PLAYS_FOLDER: &str = "plays";
/// The editor's autosaves' folder, and the one file of earlier builds, in
/// the data folder.
pub const AUTOSAVES_FOLDER: &str = "editor-autosave";
pub const OLD_AUTOSAVE_FILE: &str = "editor-autosave.json";
/// The announcer studio's folder, in the data folder.
pub const STUDIO_FOLDER: &str = "studio";
/// The session with our server's file, in the configuration folder.
pub const ONLINE_SESSION_FILE: &str = "online-session";

/// Where `what` is for the run's profile.
pub fn personal(what: Personal) -> Option<PathBuf> {
    personal_in(current(), what)
}

/// Where `what` is for `profile`.
pub fn personal_in(profile: Profile, what: Personal) -> Option<PathBuf> {
    let (folder, name) = match what {
        Personal::Storage => (Folder::Config, STORAGE_FILE),
        Personal::Plays => (Folder::Data, PLAYS_FOLDER),
        Personal::Autosaves => (Folder::Data, AUTOSAVES_FOLDER),
        Personal::OldAutosave => (Folder::Data, OLD_AUTOSAVE_FILE),
        Personal::Studio => (Folder::Data, STUDIO_FOLDER),
    };
    Some(profile.within(folder.path()?).join(name))
}

/// Where `profile`'s plays were kept before they moved to the data
/// folder: the standalone profile's alone, the only one there was.
pub fn old_plays_in(profile: Profile) -> Option<PathBuf> {
    match profile {
        Profile::Standalone => Some(crate::paths::config_dir()?.join(PLAYS_FOLDER)),
        Profile::Guest | Profile::Account(_) => None,
    }
}

/// Where `what` is for the run's profile's account.
pub fn account(what: Account) -> Option<PathBuf> {
    account_in(current(), what)
}

/// Where `what` is for `profile`'s account.
pub fn account_in(profile: Profile, what: Account) -> Option<PathBuf> {
    let (folder, name) = match what {
        Account::OnlineSession => (Folder::Config, ONLINE_SESSION_FILE),
        Account::RoomSongs => (Folder::Cache, crate::cache::plan::ROOMS),
    };
    Some(profile.within(folder.path()?).join(name))
}

/// One of the run's three folders ([`crate::paths`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Folder {
    Config,
    Data,
    Cache,
}

impl Folder {
    /// Where it is for this run.
    fn path(self) -> Option<PathBuf> {
        match self {
            Folder::Config => crate::paths::config_dir(),
            Folder::Data => crate::paths::data_dir(),
            Folder::Cache => crate::paths::cache_dir(),
        }
    }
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
    /// [`PROFILES`] and a profile's folder in it, themselves alone: what
    /// is in a profile's folder is what it would be outside ([`find`]).
    Profiles,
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
use Name::{Is, Profiles, Starts, Under};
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
    file(Data, Is(OLD_AUTOSAVE_FILE), Own),
    file(Data, Under(AUTOSAVES_FOLDER), Own),
    proposed(file(Data, Under(STUDIO_FOLDER), Own)),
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
    // The other profiles' folders.
    proposed(file(Config, Profiles, Own)),
    proposed(file(Data, Profiles, Own)),
    proposed(file(Cache, Profiles, Own)),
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
            Name::Profiles => {
                path.strip_suffix('/').unwrap_or(path) == PROFILES
                    || in_profile(path).is_some_and(|(_, rest)| rest.is_empty())
            }
        }
    }
}

/// The entry that covers `path` (relative to `folder`, `/`-separated, a
/// folder's with or without its trailing `/`); a file being written whole
/// is its target's. What is in a profile's folder is what the rest of its
/// path is, where that is a profile's to have (the player's own or the
/// account's): this computer's things are never in one.
pub fn find(folder: Folder, path: &str) -> Option<&'static File> {
    let path = written_as(path).unwrap_or(path);
    let listed = |path: &str| {
        FILES
            .iter()
            .find(|f| f.folder == folder && f.name.covers(path))
    };
    match in_profile(path) {
        Some((_, rest)) if !rest.is_empty() => {
            listed(rest).filter(|f| f.name != Profiles && f.holds != Holds::Only(Machine))
        }
        _ => listed(path),
    }
}

/// `path` in a profile's folder (`profiles/<key>/…`, or the folder
/// itself): the profile and the rest of the path.
fn in_profile(path: &str) -> Option<(Profile, &str)> {
    let inside = path.strip_prefix(PROFILES)?.strip_prefix('/')?;
    let (key, rest) = inside.split_once('/').unwrap_or((inside, ""));
    Some((Profile::from_key(key)?, rest))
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
        assert_eq!(
            personal(Personal::Autosaves),
            Some(data.join("editor-autosave"))
        );
        assert_eq!(
            personal(Personal::OldAutosave),
            Some(data.join("editor-autosave.json"))
        );
        assert_eq!(personal(Personal::Studio), Some(data.join("studio")));
        assert_eq!(
            old_plays_in(Profile::Standalone),
            Some(config.join("plays"))
        );
        // And the modules that use them give the same.
        assert_eq!(
            crate::store::default_path(),
            Some(config.join("storage.json"))
        );
        assert_eq!(crate::history::plays_dir(), Some(data.join("plays")));
        assert_eq!(
            crate::share::store_dir("r-1"),
            Some(cache.join("rooms").join("r-1"))
        );
    }

    #[test]
    fn every_other_profile_is_in_a_folder_of_its_own_beside_it() {
        let config = crate::paths::config_dir().unwrap();
        let data = crate::paths::data_dir().unwrap();
        let cache = crate::paths::cache_dir().unwrap();
        for (profile, key) in [
            (Profile::Guest, "guest"),
            (Profile::Account(0), "account-0"),
            (Profile::Account(76_001), "account-76001"),
            (Profile::Account(u64::MAX), "account-18446744073709551615"),
        ] {
            let own = |folder: &std::path::Path| folder.join("profiles").join(key);
            for (what, place) in [
                (Personal::Storage, own(&config).join("storage.json")),
                (Personal::Plays, own(&data).join("plays")),
                (Personal::Autosaves, own(&data).join("editor-autosave")),
                (
                    Personal::OldAutosave,
                    own(&data).join("editor-autosave.json"),
                ),
                (Personal::Studio, own(&data).join("studio")),
            ] {
                assert_eq!(personal_in(profile, what), Some(place));
            }
            assert_eq!(
                account_in(profile, Account::OnlineSession),
                Some(own(&config).join("online-session"))
            );
            assert_eq!(
                account_in(profile, Account::RoomSongs),
                Some(own(&cache).join("rooms"))
            );
            assert_eq!(old_plays_in(profile), None);
            assert_eq!(profile.key().as_deref(), Some(key));
            assert_eq!(Profile::from_key(key), Some(profile));
        }
        assert_eq!(Profile::Standalone.key(), None);
        for no in [
            "",
            "Guest",
            "guests",
            "standalone",
            "account",
            "account-",
            "account-x",
            "account-+1",
            "account--1",
            "account-01",
            "account-1.bak",
            "account-18446744073709551616",
            "..",
        ] {
            assert_eq!(Profile::from_key(no), None, "{no}");
        }
        assert_eq!(format!("{:?}", Profile::Account(76_001)), "Account(…)");
    }

    #[test]
    fn a_profile_s_folder_holds_what_is_a_profile_s() {
        let scope = |folder, path: &str| find(folder, path).map(|f| f.holds);
        for key in ["guest", "account-76001"] {
            let at = |rest: &str| format!("profiles/{key}/{rest}");
            assert_eq!(scope(Config, &at("storage.json")), Some(Holds::Keys));
            for rest in ["storage.json.bad.2", "storage.json.12-3.tmp"] {
                assert_eq!(scope(Config, &at(rest)), Some(Holds::Keys), "{rest}");
            }
            let own = Some(Holds::Only(Scope::Personal));
            let account = Some(Holds::Only(Scope::Account));
            assert_eq!(scope(Config, &at("online-session")), account);
            for rest in [
                "plays",
                "plays/",
                "plays/1-2.json",
                "plays/1-2.json.12-3.tmp",
                "editor-autosave/a.json",
                "editor-autosave.json",
                "studio/take/1",
            ] {
                assert_eq!(scope(Data, &at(rest)), own, "{rest}");
            }
            assert_eq!(scope(Cache, &at("rooms/r-1/s/song.ogg")), account);
            // This computer's things, unknown ones, and a profile in a
            // profile.
            for (folder, rest) in [
                (Config, "instance.lock"),
                (Config, "plugins.json"),
                (Config, "unknown"),
                (Data, "announcers/x"),
                (Data, "Songs/"),
                (Data, "storage.json"),
                (Cache, "movies/a.mp4"),
                (Cache, "shares/s"),
                (Cache, "logs/a.log"),
                (Data, "profiles"),
                (Data, "profiles/guest"),
                (Data, "profiles/guest/plays/1.json"),
            ] {
                assert_eq!(scope(folder, &at(rest)), None, "{rest}");
            }
        }
        for folder in [Config, Data, Cache] {
            for known in [
                "profiles",
                "profiles/",
                "profiles/guest",
                "profiles/guest/",
                "profiles/account-76001/",
            ] {
                assert!(find(folder, known).is_some(), "{known}");
            }
            for unknown in [
                "profilesx",
                "profiles/other",
                "profiles/other/",
                "profiles/other/plays/1.json",
                "profiles/account-/plays/1.json",
                "profiles/account-007/plays/1.json",
                "profiles/plays/1.json",
                "profiles/storage.json",
            ] {
                assert!(find(folder, unknown).is_none(), "{unknown}");
            }
        }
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
