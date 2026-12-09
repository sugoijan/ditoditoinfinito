//! An imported skin is `imported` in every record, never its key, which is
//! its folder's name, the person's (round LG2, the maintainer's decision
//! of 2026-12-09; `ddi_noteskin::said`): read and built as a play readies
//! it, its Lua failing with an error that names its file and an image of
//! it that does not decode, no record holds its folder's name; a bundled
//! skin's records name it by its key. (Its Lua's stop and a load that
//! failed: `library::noteskins`' tests.)

mod common;

use ddi_chart::Layout;
use ddi_desktop::library::noteskins::{DiskSkin, bundled};
use ddi_noteskin::lua::Env;

/// The imported skin's folder: its name the marker no record may hold.
const NAME: &str = "Someone's Skin";

fn skin_dir() -> std::path::PathBuf {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("ddi-lg2-{}", std::process::id()))
        .join(NAME);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("metrics.ini"), "[Global]\nFallbackNoteSkin=default\n").unwrap();
    // Its Lua stops: what it says names its file, in its folder.
    std::fs::write(
        dir.join("NoteSkin.lua"),
        "local t = {}\nerror(\"no such thing here\")\nreturn t\n",
    )
    .unwrap();
    // An image of it that does not decode.
    std::fs::write(dir.join("Down Tap Note 4x4.png"), b"not an image at all").unwrap();
    dir
}

#[test]
fn an_imported_skin_is_imported_in_every_record() {
    common::indexes();
    let dir = skin_dir();
    let mine = DiskSkin {
        game: "dance".into(),
        name: NAME.into(),
        dir: dir.clone(),
        bundled: false,
        variant_of: None,
    };
    let key = mine.key();
    let mut skins = vec![mine];
    skins.extend(bundled());
    let layout = Layout::dance_single();
    let cap = ddi_log::testing::capture("debug");
    let _ = ddi_desktop::play::skins::prepare(&key, &layout, Env::default(), &skins);
    let records = cap.take();
    let ours: Vec<_> = records
        .iter()
        .filter(|r| r.target.starts_with("ddi::skin"))
        .collect();
    assert!(!ours.is_empty(), "{records:#?}");
    // Its Lua's error a note on its load, with its file in its folder.
    assert!(
        ours.iter()
            .any(|r| r.line().contains("/NoteSkins/dance/imported/NoteSkin.lua:2")),
        "{:#?}",
        ours.iter().map(|r| r.line()).collect::<Vec<_>>()
    );
    for r in &records {
        let line = r.line().to_lowercase();
        assert!(!line.contains("someone"), "{line}");
        if let Some(skin) = r.field("skin") {
            assert_eq!(skin, &ddi_log::Value::Str("imported".into()), "{line}");
        }
    }
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    // A bundled skin's records name it by its key.
    let Some(theirs) = skins
        .iter()
        .find(|s| s.bundled && s.variant_of.is_none() && s.key().contains("peters"))
    else {
        eprintln!("no bundled noteskins' index: the bundled half skipped");
        return;
    };
    let key = theirs.key();
    let ready = ddi_desktop::play::skins::prepare(&key, &layout, Env::default(), &skins);
    assert!(ready.is_some(), "{key} loads");
    let records = cap.take();
    let loaded = records
        .iter()
        .find(|r| r.message == "loaded")
        .unwrap_or_else(|| panic!("{records:#?}"));
    assert_eq!(
        loaded.field("skin"),
        Some(&ddi_log::Value::Str(key.clone()))
    );
}
