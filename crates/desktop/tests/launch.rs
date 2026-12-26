//! The launch resolves standalone whatever the run is given: a Steam
//! launch's argument, the environment variables a Steam client sets for
//! the games it starts, and files beside the executable named as the
//! adapter library is or once was, or as Valve's runtime or an app id file
//! would be. The profile is the standalone one and the platform's services
//! are none. (Its own test executable: the environment it sets is its own.)

use std::path::Path;

use ddi_desktop::launch::{self, Mode};
use ddi_desktop::profile::{self, Profile};
use ddi_platform::services::{self, Capabilities, Identity};

/// The adapter library's file name on each system, as its contract has it
/// (`ddi_services_abi::ADAPTER_FILE`; the game does not know that crate).
const ADAPTERS: [&str; 3] = [
    "libddi_services.dylib",
    "libddi_services.so",
    "ddi_services.dll",
];

#[test]
fn a_steam_launch_s_signs_still_resolve_standalone() {
    // SAFETY: before anything else in this process reads the environment.
    unsafe {
        for (k, v) in [
            ("SteamAppId", "480"),
            ("SteamGameId", "480"),
            ("SteamEnv", "1"),
            ("SteamClientLaunch", "1"),
            ("SteamOverlayGameId", "480"),
        ] {
            std::env::set_var(k, v);
        }
    }
    let beside = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let contract = Path::new(env!("CARGO_MANIFEST_DIR")).join("../services-abi/src/lib.rs");
    let contract = std::fs::read_to_string(contract).unwrap();
    for name in ADAPTERS {
        assert!(
            contract.contains(&format!("\"{name}\"")),
            "{name} is the contract's name"
        );
    }
    let planted: Vec<_> = [
        "libddi_steam.dylib",
        "libddi_steam.so",
        "ddi_steam.dll",
        "libsteam_api.dylib",
        "libsteam_api.so",
        "steam_api64.dll",
        "steam_appid.txt",
    ]
    .iter()
    .chain(&ADAPTERS)
    .map(|name| beside.join(name))
    .filter(|p| !p.exists())
    .collect();
    for p in &planted {
        std::fs::write(p, b"480").unwrap();
    }
    let args: Vec<String> = ["--steam", "--screen", "select"].map(String::from).to_vec();
    let resolved = launch::resolve(&args);
    let started = launch::start(&args);
    for p in &planted {
        let _ = std::fs::remove_file(p);
    }
    assert_eq!(resolved.mode, Mode::Standalone);
    assert_eq!(started.mode, Mode::Standalone);
    assert_eq!(launch::current().mode, Mode::Standalone);
    assert_eq!(profile::current(), Profile::Standalone);
    let s = services::current();
    assert_eq!(s.identity(), Identity::None);
    assert_eq!(s.capabilities(), Capabilities::NONE);
    assert_eq!(s.unlock("FREEPLAY_CLEAR"), None);
    assert_eq!(
        ddi_desktop::store::default_path(),
        profile::personal_in(Profile::Standalone, profile::Personal::Storage)
    );
}

/// The string literals of `text` before its tests (`#[cfg(test)]`), comments
/// left out: what a build of it carries.
fn literals(text: &str) -> Vec<String> {
    let code = text.split("#[cfg(test)]").next().unwrap_or("");
    let mut out = Vec::new();
    for line in code.lines() {
        let line = line.trim_start();
        if line.starts_with("//") {
            continue;
        }
        let mut chars = line.chars();
        let mut current: Option<String> = None;
        while let Some(c) = chars.next() {
            match (&mut current, c) {
                (None, '/') if chars.as_str().starts_with('/') => break,
                (None, '"') => current = Some(String::new()),
                (Some(s), '\\') => {
                    if let Some(next) = chars.next() {
                        s.push(next);
                    }
                }
                (Some(_), '"') => out.extend(current.take()),
                (Some(s), c) => s.push(c),
                (None, _) => {}
            }
        }
    }
    out
}

/// No text a standalone or web build carries from this work names the
/// platform: every message of every language (`locales/`), and the
/// string literals of the modules the platform services seam added to
/// the game (the profile's inventory and resolver, the launch, the
/// services' trait, the achievements' rules and what the game keeps of
/// them). The adapter's host, its contract and the fake adapter are not in
/// the game. Not covered: the game's other modules and its dependencies,
/// and text made at run time.
#[test]
fn the_game_s_new_text_does_not_name_the_platform() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut said = Vec::new();
    let mut messages = 0;
    for language in std::fs::read_dir(root.join("locales")).unwrap().flatten() {
        let Ok(files) = std::fs::read_dir(language.path()) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            if path.extension().is_some_and(|x| x == "ftl") {
                let text = std::fs::read_to_string(&path).unwrap();
                for line in text.lines().filter(|l| !l.trim_start().starts_with('#')) {
                    messages += 1;
                    if line.to_lowercase().contains("steam") {
                        said.push(format!("{}: {line}", path.display()));
                    }
                }
            }
        }
    }
    assert!(messages > 1000, "the locales are read");
    for module in [
        "crates/platform/src/profile.rs",
        "crates/platform/src/services.rs",
        "crates/desktop/src/profile.rs",
        "crates/desktop/src/launch.rs",
        "crates/achievements/src/lib.rs",
        "crates/achievements/src/goals.rs",
        "crates/achievements/src/play.rs",
        "crates/achievements/src/progress.rs",
        "crates/achievements/src/stage.rs",
        "crates/ui/src/state/achievements.rs",
    ] {
        let text = std::fs::read_to_string(root.join(module)).unwrap();
        for literal in literals(&text) {
            if literal.to_lowercase().contains("steam") {
                said.push(format!("{module}: {literal:?}"));
            }
        }
    }
    assert!(said.is_empty(), "{said:#?}");
    // The reading itself: a literal is seen, a comment is not.
    assert_eq!(
        literals("let a = \"x \\\" y\"; // \"z\"\n/// \"w\"\n#[cfg(test)]\n\"t\""),
        ["x \" y"]
    );
}
