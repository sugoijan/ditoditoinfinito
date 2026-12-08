//! The planner's plans pinned by digest (round SP): the bundled songs'
//! charts under a hosted room's rules and their variations, each plan's
//! digest as `digests.tsv` holds it. The file was written by the planner
//! where it lived before (`ddi_ui::state::battle_plan`, commit "Pin the
//! bundled songs' battle plan digests before the planner moves") and is
//! read here unchanged: the move changed no plan. A change that moves any
//! of them must raise the room model's revision.
//! `DDI_WRITE_PLAN_DIGESTS=1` writes the file again. It holds under WASI
//! too (`cargo test -p ddi-battle-plan --target wasm32-wasip1 --test
//! digests`): the plans the room's server makes in wasm are the devices'.

#[path = "digests/fixture.rs"]
mod fixture;

use fixture::{BUNDLED, fixture_lines};

/// [`BUNDLED`] is every bundled song's simfile (natively, where the
/// folders can be read).
#[cfg(not(target_os = "wasi"))]
#[test]
fn every_bundled_song_is_in_the_fixture() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs");
    let mut found = Vec::new();
    for folder in std::fs::read_dir(&dir).unwrap() {
        let folder = folder.unwrap().path();
        for file in std::fs::read_dir(&folder).unwrap() {
            let ext = file.unwrap().path().extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if ext == "ssc" || ext == "sm" {
                found.push(folder.file_name().unwrap().to_string_lossy().into_owned());
            }
        }
    }
    found.sort();
    let listed: Vec<String> = BUNDLED.iter().map(|(n, _, _)| n.to_string()).collect();
    assert_eq!(found, listed);
}

#[test]
fn the_bundled_songs_plans_have_the_fixtures_digests() {
    let lines = fixture_lines();
    assert!(lines.len() > 200, "{} plans", lines.len());
    let text = lines.join("\n") + "\n";
    #[cfg(not(target_os = "wasi"))]
    if std::env::var_os("DDI_WRITE_PLAN_DIGESTS").is_some() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/digests.tsv");
        std::fs::write(&path, &text).unwrap();
    }
    let fixture = include_str!("digests.tsv");
    for (want, got) in fixture.lines().zip(text.lines()) {
        assert_eq!(got, want, "a plan's digest moved");
    }
    assert_eq!(fixture.lines().count(), text.lines().count());
}
