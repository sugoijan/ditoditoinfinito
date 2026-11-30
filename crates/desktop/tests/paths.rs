//! No test reaches the player's own folders (`ddi_desktop::paths`): a
//! test binary links the crate as any other program does, never as the
//! player's run (only the game's `main` says it is that, through
//! `ddi_desktop::run`), so without `DDI_HOME` its folders are a home of
//! its own process under the system's temporary folder. Each check runs
//! in this test binary started again as [`child`] with no `DDI_HOME`, as
//! a plain `cargo test` would, whatever the environment of this run.

use std::path::PathBuf;
use std::process::Command;

/// Set for [`child`]: `1`, or `claim` to say first that it is the
/// player's own run, as the game's `main` does.
const CHILD: &str = "DDI_PATHS_CHILD";

/// Not a test of its own: the process the test below starts. It does
/// nothing unless [`CHILD`] is set; then it prints the folders it was
/// given, one `ddi-paths name path` a line (the test harness writes its
/// own words before the first, on the same line).
#[test]
fn child() {
    let Some(how) = std::env::var_os(CHILD) else {
        return;
    };
    if how == "claim" {
        // The real guard, in a build of the crate that is not its tests':
        // a test executable is never the player's run. Where it would be,
        // nothing is asked of the folders: the child says so and fails.
        ddi_desktop::paths::players_run();
        if ddi_desktop::paths::players_folders() {
            println!("ddi-paths players true");
            std::process::exit(1);
        }
    }
    let show = |p: Option<PathBuf>| p.map_or_else(|| "-".to_string(), |p| p.display().to_string());
    println!(
        "ddi-paths config {}",
        show(ddi_desktop::paths::config_dir())
    );
    println!("ddi-paths data {}", show(ddi_desktop::paths::data_dir()));
    println!("ddi-paths cache {}", show(ddi_desktop::paths::cache_dir()));
    println!(
        "ddi-paths storage {}",
        show(ddi_desktop::store::default_path())
    );
    println!(
        "ddi-paths plays {}",
        show(ddi_desktop::history::plays_dir())
    );
    println!(
        "ddi-paths library {}",
        show(ddi_desktop::library::cache_dir())
    );
    println!("ddi-paths own {}", show(ddi_desktop::paths::own_home()));
    println!(
        "ddi-paths players {}",
        ddi_desktop::paths::players_folders()
    );
    println!(
        "ddi-paths offer {}",
        ddi_desktop::library::offer::Bases::here().is_some()
    );
    println!("ddi-paths pid {}", std::process::id());
    std::process::exit(0);
}

/// What a [`child`] without `DDI_HOME` printed, by name (`how`: see
/// [`CHILD`]).
fn folders_as(how: &str) -> std::collections::BTreeMap<String, String> {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["child", "--exact", "--nocapture", "--test-threads=1"])
        .env_remove("DDI_HOME")
        .env(CHILD, how)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .filter_map(|l| l.split_once("ddi-paths ")?.1.split_once(' '))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

fn folders() -> std::collections::BTreeMap<String, String> {
    folders_as("1")
}

#[test]
fn a_test_without_ddi_home_has_a_home_of_its_own() {
    let first = folders();
    let own = PathBuf::from(&first["own"]);
    // Its process's, in this user's homes under the system's temporary
    // folder (the child's is this process's: the same environment but
    // `DDI_HOME`).
    assert_eq!(own.parent().unwrap().parent(), Some(&*std::env::temp_dir()));
    let homes = own.parent().unwrap().file_name().unwrap().to_str().unwrap();
    assert!(homes.starts_with("ddi-homes"), "{homes}");
    let name = own.file_name().unwrap().to_str().unwrap();
    assert!(name.starts_with(&format!("{}-", first["pid"])), "{name}");
    for (name, under) in [
        ("config", "config"),
        ("data", "data"),
        ("cache", "cache"),
        ("storage", "config/storage.json"),
        ("plays", "data/plays"),
        ("library", "cache"),
    ] {
        assert_eq!(PathBuf::from(&first[name]), own.join(under), "{name}");
    }
    // Never the player's: neither their folders nor the other games'
    // folders the first start offers.
    assert_eq!(first["players"], "false");
    assert_eq!(first["offer"], "false");
    // Made afresh for every process.
    let second = folders();
    assert_ne!(second["own"], first["own"]);
}

/// A test executable that says it is the player's run, as the game's
/// `main` does through `ddi_desktop::run`, is refused by the guard
/// itself (not the crate's own tests' `cfg`): its folders are its own
/// home's still.
#[test]
fn a_test_executable_claiming_the_players_run_is_refused() {
    let claimed = folders_as("claim");
    assert_eq!(claimed["players"], "false");
    let own = PathBuf::from(&claimed["own"]);
    assert_eq!(PathBuf::from(&claimed["data"]), own.join("data"));
    assert_eq!(claimed["offer"], "false");
}
