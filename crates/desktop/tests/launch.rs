//! The launch resolves standalone whatever the run is given: a Steam
//! launch's argument, the environment variables a Steam client sets for
//! the games it starts, and files beside the executable named as an
//! adapter library, Valve's runtime or an app id file would be. The
//! profile is the standalone one and the platform's services are none.
//! (Its own test executable: the environment it sets is its own.)

use ddi_desktop::launch::{self, Mode};
use ddi_desktop::profile::{self, Profile};
use ddi_platform::services::{self, Capabilities, Identity};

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
    assert!(!s.unlock("FREEPLAY_CLEAR"));
    assert_eq!(
        ddi_desktop::store::default_path(),
        profile::personal_in(Profile::Standalone, profile::Personal::Storage)
    );
}
