//! A noteskin in a song folder the settings list (a StepMania root's
//! `NoteSkins/`), read on its thread as play and Options' preview read
//! it: found (the settings are the calling thread's, taken there); and a
//! skin of components drawing no part its layout has no lane for.

mod common;

use std::path::Path;
use std::rc::Rc;

use ddi_desktop::library;
use ddi_desktop::play::skins;
use ddi_noteskin::build::TextureKey;

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

#[test]
fn a_song_folders_skin_is_read_on_its_thread() {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let root = std::env::temp_dir().join(format!("ddi-skins-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("Songs")).unwrap();
    let delta = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/noteskins/dance/Delta");
    copy(&delta, &root.join("NoteSkins/dance/Mine"));
    // In the settings' folders, not this run's own.
    library::set_folders(std::slice::from_ref(&root));
    let layout = ddi_chart::Layout::dance_single();
    let reading = skins::Reading::start("dance/mine", &layout, Default::default(), None);
    let read = loop {
        if let Some(r) = reading.poll() {
            break r;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    let made = skins::build(
        read.expect("the folder's skin, read on the thread"),
        &layout,
    )
    .expect("made");
    assert_eq!(made.play.name, "Mine");
    let _ = std::fs::remove_dir_all(&root);
}

/// Infinito's files hold the components of every button: a load draws
/// those of its layout's lanes, each a texture's, and no other.
#[test]
fn a_load_draws_only_the_components_its_lanes_ask_for() {
    common::indexes();
    let bundled = library::noteskins::bundled();
    let drawn = |layout: &str| {
        let layout = ddi_chart::Layout::builtin(layout).unwrap();
        let key = ddi_noteskin::bundled::INFINITO;
        let made = skins::prepare(key, &layout, Default::default(), &bundled).expect("made");
        let keys = made.play.texture_keys();
        let textures: std::collections::HashSet<&str> = keys
            .iter()
            .filter_map(|k| match k {
                TextureKey::Skin { path, .. } => Some(path.as_str()),
                TextureKey::BuiltIn(_) => None,
            })
            .collect();
        for image in &made.report.images {
            assert!(textures.contains(image.path.as_str()), "{}", image.path);
        }
        assert_eq!(made.play.notes, Vec::<String>::new());
        made.report.images.len()
    };
    // The center panel's too.
    assert!(drawn("dance-single") < drawn("pump-single"));
}
