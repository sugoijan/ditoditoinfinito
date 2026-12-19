//! The shared screens' wording fits the platform the shell says: on
//! desktop (song folders read in place, nothing stored to remove) no
//! screen talks of the browser, its storage or the page.

use std::rc::Rc;

use ddi_platform::storage::{self, MemoryStore};

use super::credits;
use super::data::{PackEntry, Platform};
use super::options_model::{OptionsModel, Reset, Sample, World};
use super::select_dialogs::{ImportDialog, Manage, ManageDialog};
use super::test_kit::{env, harness};
use super::{COMPACT, DESIGN, Env, sample};
use crate::state::settings::Settings;
use crate::testing::Harness;
use crate::{PointerKind, TextMode};

/// Words a desktop screen must not say.
const WEB_ONLY: &[&str] = &["browser", "this page", "IndexedDB", "site", "download"];

/// [`env`] in `platform`'s wording.
fn env_on(platform: Platform) -> Env {
    let mut e = env();
    e.platform = platform;
    e
}

fn check(what: &str, text: &str) {
    let lower = text.to_lowercase();
    for w in WEB_ONLY {
        assert!(
            !lower.contains(&w.to_lowercase()),
            "{what} says “{w}” on desktop: {text}"
        );
    }
}

#[test]
fn desktop_screens_do_not_talk_of_the_browser() {
    storage::install(Rc::new(MemoryStore::default()));
    let env = env_on(Platform::Desktop);
    for (size, design) in [([1280.0, 720.0], DESIGN), ([844.0, 390.0], COMPACT)] {
        // The import dialog.
        let mut h = Harness::new(design, size, 1.0, TextMode::Own);
        let view = super::data::ImportView::default();
        h.push(ImportDialog::new(
            env.clone(),
            Rc::new(std::cell::RefCell::new(view)),
            None,
        ));
        h.run(0.3);
        for t in h.texts() {
            check("the import dialog", &t);
        }
        assert!(h.ui.bounds("Option.copy").is_none(), "no browser options");
        // Managing a pack and a song: hidden, never deleted.
        let pack = PackEntry {
            name: Some("Pack".into()),
            removable: true,
            rereadable: true,
            banner: None,
        };
        for (what, button) in [
            (
                Manage::Pack {
                    pack: pack.clone(),
                    songs: 3,
                },
                "RemovePack",
            ),
            (
                Manage::Song {
                    id: "s".into(),
                    title: "Song".into(),
                    pack: pack.clone(),
                    songs: 3,
                },
                "RemoveSong",
            ),
            (Manage::Unreadable { count: 2 }, ""),
        ] {
            let mut h = Harness::new(design, size, 1.0, TextMode::Own);
            h.push(ManageDialog::new(env.clone(), what, None, false));
            h.run(0.3);
            for t in h.texts() {
                check("the manage dialog", &t);
            }
            if !button.is_empty() {
                h.tap(PointerKind::Mouse, button);
                h.run(0.3);
                let texts = h.texts();
                assert!(texts.iter().any(|t| t.starts_with("Hide")), "{texts:?}");
                for t in texts {
                    check("the manage dialog's confirmation", &t);
                }
            }
        }
    }
    // Options: every section's rows, and every confirmation.
    let world = World {
        platform: Platform::Desktop,
        pads_supported: true,
        sample: Sample::Ready,
        plays: 3,
        folders: Some(vec!["/Songs".into()]),
        noteskins: vec![("folder:x".into(), "X".into())],
        ..World::default()
    };
    let settings = Settings {
        noteskin: Some("folder:x".into()),
        ..Settings::default()
    };
    let model = OptionsModel::new(settings, world);
    let data = model.data();
    for s in &data.sections {
        for o in &s.options {
            for t in [&o.label, &o.note, &o.description]
                .into_iter()
                .chain(o.values())
            {
                check(&format!("options' {}", o.id), t);
            }
        }
    }
    for r in [
        Reset::Settings,
        Reset::Songs,
        Reset::Everything,
        Reset::History,
    ] {
        let (title, body, yes) = r.texts(&model);
        for t in [title, body, yes] {
            check(&format!("{r:?}"), &t);
        }
    }
    // The credits.
    let c = credits::sample();
    let mut h = harness();
    h.push(sample::credits_screen(&env, &c));
    h.run(0.3);
    let doc = format!("{:?}", credits::doc(&c, Platform::Desktop));
    for w in ["the browser", "served next to"] {
        assert!(!doc.contains(w), "the credits say “{w}” on desktop");
    }
    // Calibration's menu.
    let mut h = harness();
    h.push(sample::calibration_screen(&env));
    h.run(0.3);
    for t in h.texts() {
        check("calibration's menu", &t);
    }
}

#[test]
fn the_web_keeps_its_wording() {
    let env = env();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ImportDialog::new(env, Rc::default(), None));
    h.run(0.3);
    assert!(h.texts().iter().any(|t| t.contains("browser")));
}

/// Add songs is its files alone, on either platform: no tabs, no
/// address field (the game has no URL importer of its own; a plugin
/// that takes a work's address is reached at Find songs). An import
/// running takes no other, and closing the dialog leaves it running.
#[test]
fn add_songs_is_files_alone_and_a_busy_import_takes_no_other() {
    use super::data::{ImportRunning, ImportView};
    use std::cell::RefCell;
    for platform in [Platform::Web, Platform::Desktop] {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let seen = calls.clone();
        let shell = Rc::new(move |call, _: &mut crate::Cx| seen.borrow_mut().push(call));
        let view = Rc::new(RefCell::new(ImportView {
            running: Some(ImportRunning::Files(
                ddi_library::report::ImportStep::ReadingFiles,
            )),
            ..Default::default()
        }));
        let env = env_on(platform);
        let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.push(ImportDialog::new(env.clone(), view.clone(), Some(shell)));
        h.run(0.2);
        for gone in ["TabFiles", "TabDanoni", "DanoniUrlField", "ImportDanoni"] {
            assert!(h.ui.bounds(gone).is_none(), "{gone} on {platform:?}");
        }
        assert!(h.ui.bounds("PickFolder").is_some());
        h.tap(PointerKind::Mouse, "PickFolder");
        assert!(
            calls.borrow().is_empty(),
            "a busy import cannot start another"
        );
        h.tap(PointerKind::Mouse, "Close");
        h.run(0.2);
        assert!(!env.state.borrow().import_open);
        assert!(
            view.borrow().running.is_some(),
            "closing never changes the job"
        );
    }
}
