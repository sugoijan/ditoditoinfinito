//! Each profile's things are its own (`ddi_desktop::profile`): two
//! platform accounts, Guest and the standalone profile each keep a
//! setting, a favorite, a play and an autosave through the resolver and
//! the game's own stores, are opened again in turn, and read what is
//! theirs; no file of another moves by a byte. No launch opens any but
//! the standalone one, so each is opened here by name. One test: the
//! home is the process's.

mod common;

use std::collections::BTreeMap;
use std::rc::Rc;

use common::kept::{keep_a_play, listed};
use ddi_desktop::editor::Autosaves;
use ddi_desktop::paths::{cache_dir, config_dir, data_dir};
use ddi_desktop::profile::{Account, Personal, Profile, account_in, personal_in};
use ddi_desktop::store::FileStore;
use ddi_platform::storage;
use ddi_ui::state::editor::{Editor, autosave};
use ddi_ui::state::favorites;
use ddi_ui::state::settings::Settings;

/// Every file (its bytes) and folder in the home.
fn snapshot() -> BTreeMap<String, Option<Vec<u8>>> {
    let mut all = BTreeMap::new();
    for (name, dir) in [
        ("config", config_dir()),
        ("data", data_dir()),
        ("cache", cache_dir()),
    ] {
        let dir = dir.unwrap();
        for f in listed(&dir) {
            let bytes = (!f.ends_with('/')).then(|| std::fs::read(dir.join(&f)).unwrap());
            all.insert(format!("{name}/{f}"), bytes);
        }
    }
    all
}

/// Whether `path`, as [`snapshot`] names it, is `profile`'s to write.
fn is_of(profile: Profile, path: &str) -> bool {
    let (_, inside) = path.split_once('/').unwrap();
    match profile.key() {
        None => !inside.starts_with("profiles"),
        // The folder of every profile's is made by the first.
        Some(key) => inside == "profiles/" || inside.starts_with(&format!("profiles/{key}/")),
    }
}

/// What a profile is known by in this test.
struct Marks {
    profile: Profile,
    speed: f64,
    favorite: &'static str,
    played_at: f64,
}

/// `m`'s profile opened as a run opens it: what it reads checked against
/// what it kept in the `rounds` before (nothing at first), then more
/// kept.
fn a_run(m: &Marks, rounds: u32) {
    storage::install(Rc::new(FileStore::open(
        personal_in(m.profile, Personal::Storage).unwrap(),
    )));
    let mut settings = Settings::load();
    let default = Settings::default().speed;
    let kept = if rounds == 0 {
        default
    } else {
        m.speed + f64::from(rounds)
    };
    assert_eq!(settings.speed, kept);
    let (plays, _rework) = ddi_desktop::history::open_in(m.profile).unwrap();
    let ids = plays.history().ids();
    let ours = |round: u32| ddi_platform::history::play_id(m.played_at + f64::from(round), 7);
    assert_eq!(ids, (0..rounds).map(ours).collect::<Vec<_>>());
    let slots = Autosaves::of(m.profile).unwrap();
    let saved = autosave::load(&slots, "pack:song");
    assert_eq!(
        saved.map(|a| a.song.title),
        (rounds > 0).then(|| m.favorite.to_string())
    );
    for other in ["one", "two", "three", "four"] {
        assert_eq!(
            favorites::is_favorite(other),
            rounds % 2 == 1 && other == m.favorite,
            "{other}"
        );
    }

    settings.speed = m.speed + f64::from(rounds + 1);
    settings.save();
    favorites::toggle(m.favorite);
    storage::flush().unwrap();
    let id = keep_a_play(
        personal_in(m.profile, Personal::Plays).unwrap(),
        m.played_at + f64::from(rounds),
    );
    assert_eq!(id, ours(rounds));
    let mut editor = Editor::new_song(Some("song.ogg".into()), m.favorite);
    editor.toggle_at(1, ddi_chart::Tick::from_beats(2));
    autosave::keep(&slots, &editor.autosave("pack:song", 1.0)).unwrap();
}

#[test]
fn each_profile_reads_its_own_and_touches_no_other_s() {
    // The process's own home, made empty, whatever home the run was given:
    // other tests may have kept things in that one.
    // SAFETY: the binary's one test, before any thread of it reads the
    // environment.
    unsafe { std::env::remove_var("DDI_HOME") };
    common::indexes();
    let marks = |profile, speed, favorite, played_at| Marks {
        profile,
        speed,
        favorite,
        played_at,
    };
    let profiles = [
        marks(Profile::Standalone, 2.0, "one", 1_000.0),
        marks(Profile::Account(76_001), 3.0, "two", 2_000.0),
        marks(Profile::Guest, 4.0, "three", 3_000.0),
        marks(Profile::Account(76_002), 5.0, "four", 4_000.0),
    ];
    // Plays where the game kept them before: the standalone profile's
    // alone to move.
    let old = config_dir().unwrap().join("plays");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("notes.txt"), "old").unwrap();
    let (guest, _) = ddi_desktop::history::open_in(Profile::Guest).unwrap();
    assert!(guest.history().is_empty());
    assert!(old.join("notes.txt").exists(), "not Guest's to move");
    assert!(!data_dir().unwrap().join("profiles").exists());

    let mut before = snapshot();
    for round in 0..3 {
        for m in &profiles {
            a_run(m, round);
            let after = snapshot();
            let changed: Vec<&String> = before
                .keys()
                .chain(after.keys())
                .filter(|f| before.get(*f) != after.get(*f))
                .collect();
            assert!(changed.len() >= 3, "{:?} wrote: {changed:?}", m.profile);
            for f in changed {
                assert!(is_of(m.profile, f), "{:?} changed {f}", m.profile);
            }
            if m.profile == Profile::Standalone && round == 0 {
                assert!(!old.exists() && after.contains_key("data/plays/notes.txt"));
                assert!(
                    !after.keys().any(|f| f.contains("profiles")),
                    "a home with the standalone profile alone: {after:?}"
                );
            }
            before = after;
        }
    }

    // What a record says of a path in an account's folder has no id.
    ddi_desktop::logging::install();
    for path in [
        personal_in(Profile::Account(76_001), Personal::Storage),
        personal_in(Profile::Account(76_001), Personal::Plays),
        account_in(Profile::Account(76_001), Account::OnlineSession),
        account_in(Profile::Account(76_001), Account::RoomSongs),
    ] {
        let path = path.unwrap();
        let said = ddi_desktop::logging::relative(&path).to_string();
        assert!(said.contains(":profiles/account-…/"), "{said}");
        let whole = path.display().to_string();
        let captured = ddi_log::testing::capture("info");
        ddi_log::warn!(target: "ddi::test", file = ?path, "a dependency's, of {whole}");
        let records = captured.records();
        assert_eq!(records.len(), 1);
        for text in [
            format!("{records:?}"),
            format!("{:?}", Profile::Account(76_001)),
            said,
        ] {
            assert!(!text.contains("76001"), "{text}");
        }
    }
}
