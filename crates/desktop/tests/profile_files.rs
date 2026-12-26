//! What the game writes in its folders, headless: the window's run made
//! ready as the game's `main` makes it (`ddi_desktop::prepare`, silent, no
//! window), a setting changed, a favorite marked, a play kept, the stored
//! values written; then every file and folder in the run's configuration,
//! data and cache folders is one the profile's inventory knows
//! (`ddi_desktop::profile`). Run under `DDI_HOME`, the folders are its.

mod common;

use std::path::{Path, PathBuf};

use common::kept::{keep_a_play, listed};

/// The run's folders after the game's own start, a setting, a favorite and
/// a play: `(folder's name, its listing)`.
fn written() -> Vec<(&'static str, Vec<String>)> {
    common::indexes();
    // No server is reached: anything that would ask one fails here.
    // SAFETY: before any thread of this test's process reads it.
    unsafe { std::env::set_var("DDI_API_URL", "http://127.0.0.1:9/") };
    let args: Vec<String> = ["--silent", "--screen", "select"]
        .map(String::from)
        .to_vec();
    let prepared = ddi_desktop::prepare(&args).expect("the window's run is made ready");
    let mut settings = ddi_ui::state::settings::Settings::load();
    settings.speed += 0.5;
    settings.save();
    ddi_ui::state::favorites::toggle("beatucada");
    keep_a_play(ddi_desktop::history::plays_dir().unwrap(), 1_000.0);
    ddi_platform::storage::flush().unwrap();
    drop(prepared);
    ddi_platform::storage::flush().unwrap();
    [
        ("config", ddi_desktop::paths::config_dir()),
        ("data", ddi_desktop::paths::data_dir()),
        ("cache", ddi_desktop::paths::cache_dir()),
    ]
    .into_iter()
    .map(|(name, dir)| (name, listed(&dir.unwrap())))
    .collect()
}

#[test]
fn every_file_the_game_writes_is_in_the_inventory() {
    use ddi_desktop::profile::{Folder, Holds, find};
    let written = written();
    let mut unknown = Vec::new();
    for (name, files) in &written {
        let folder = match *name {
            "config" => Folder::Config,
            "data" => Folder::Data,
            _ => Folder::Cache,
        };
        for f in files {
            if find(folder, f).is_none() {
                unknown.push(format!("{name}/{f}"));
            }
        }
    }
    assert!(
        unknown.is_empty(),
        "not in ddi_desktop::profile::FILES: {unknown:?}"
    );
    // The standalone game makes no other profile's folder.
    for (name, files) in &written {
        assert!(
            !files.iter().any(|f| f.starts_with("profiles")),
            "{name}: {files:?}"
        );
    }
    // What the run wrote: the settings and the history at least.
    let config = &written[0].1;
    assert!(config.iter().any(|f| f == "storage.json"), "{config:?}");
    assert!(
        written[1].1.iter().any(|f| f.starts_with("plays/")),
        "{:?}",
        written[1].1
    );
    assert_eq!(
        find(Folder::Config, "storage.json").map(|f| f.holds),
        Some(Holds::Keys)
    );
    // Every key the stored values hold is classified.
    let stored: std::collections::BTreeMap<String, String> = serde_json::from_str(
        &std::fs::read_to_string(
            ddi_desktop::paths::config_dir()
                .unwrap()
                .join("storage.json"),
        )
        .unwrap(),
    )
    .unwrap();
    for key in stored.keys() {
        assert!(
            ddi_platform::profile::find(ddi_platform::profile::Place::Local, key).is_some(),
            "{key} is not in ddi_platform::profile::KEYS"
        );
    }
}

/// Text in the sources written as a key would be (`"ddi.…`) that is not a
/// stored key: Settings' rows of DDI's options, and build products' names.
const NOT_KEYS: &[&str] = &[
    "ddi.boos",
    "ddi.difficulty",
    "ddi.practice",
    "ddi.score",
    "ddi.words",
    "ddi.exe",
    "ddi.res",
];

/// Every key the game's code names, as the constants say it and as any
/// source in the repository writes one (`"ddi.…"` in Rust, the web
/// page's scripts and the tools), is in `ddi_platform::profile::KEYS`
/// (or one of [`NOT_KEYS`]).
#[test]
fn every_key_the_code_names_is_classified() {
    use ddi_platform::profile::{Place, find, find_stored};
    for key in [
        ddi_ui::state::settings::KEY,
        ddi_ui::state::favorites::KEY,
        ddi_ui::state::place::KEY,
        ddi_ui::state::place::ROOM_KEY,
        ddi_ui::state::ratings::KEY,
        ddi_ui::state::ratings::ESTIMATE_KEY,
        ddi_ui::state::editor::autosave::KEY,
        ddi_ui::state::online::TWITCH_WANTED,
        ddi_ui::state::online::CHAT_WANTED,
        ddi_ui::state::online::HOST_TRIP,
        ddi_room::error_report::SENT_KEY,
        ddi_desktop::window_state::KEY,
        ddi_desktop::library::FOLDERS_KEY,
        ddi_desktop::library::HIDDEN_KEY,
        ddi_desktop::library::offer::OFFER_KEY,
        ddi_desktop::sources::SETTING_KEY,
    ] {
        assert!(find_stored(key).is_some(), "{key}");
    }
    assert!(find(Place::Local, "ddi.editor.v1:a-song").is_some());

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut sources = Vec::new();
    let mut stack: Vec<PathBuf> = ["crates", "site", "xtask", "tools"]
        .iter()
        .map(|d| root.join(d))
        .collect();
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if name != "target" && !name.starts_with('.') && name != "node_modules" {
                    stack.push(path);
                }
            } else if [".rs", ".js", ".html", ".py"]
                .iter()
                .any(|x| name.ends_with(x))
            {
                sources.push(path);
            }
        }
    }
    assert!(sources.len() > 100, "the sources are found");
    let mut unknown = std::collections::BTreeSet::new();
    for path in &sources {
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        for (at, _) in text.match_indices("\"ddi.") {
            let rest = &text[at + 1..];
            let end = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || "._:-".contains(c)))
                .unwrap_or(rest.len());
            let key = &rest[..end];
            if key.len() <= "ddi.".len() {
                continue;
            }
            let known = NOT_KEYS.contains(&key)
                || find_stored(key).is_some()
                || ddi_platform::profile::KEYS.iter().any(|k| k.name == key);
            if !known {
                unknown.insert(format!(
                    "{key} ({})",
                    path.strip_prefix(&root).unwrap().display()
                ));
            }
        }
    }
    assert!(
        unknown.is_empty(),
        "keys not in ddi_platform::profile::KEYS: {unknown:?}"
    );
}
