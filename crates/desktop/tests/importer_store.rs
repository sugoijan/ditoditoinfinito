//! The songs the game's built-in DanOni importer kept, in a game that
//! does not run it (plan `source-plugins`, the importer's removal): its
//! store, the data folder's `danoni/` (the SDK's `library/` with its
//! catalog and each song's folder), is never read, listed, moved or
//! rewritten by the game, and the player's choices about those songs (a
//! hidden one, by its id) stay stored. They are listed again only through
//! the song source plugin `danoni`, to which the game gives that store
//! (`tests/find_songs_address.rs`).
//!
//! No test harness: `main` runs the test on a thread of its own, so that
//! `DDI_HOME` is set before anything else reads the environment.

mod common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ddi_desktop::songs::Songs;

use common::sources::{scratch, silence};

/// An id as the importer's SDK gives its songs (`u-<sha256>`).
const ID: &str = "u-0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn main() {
    common::as_a_test("importer_store", an_importers_store_is_left_as_it_was);
    println!("importer_store: ok");
}

/// Every file under `root`, by its path, with its bytes.
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                found.insert(path.clone(), std::fs::read(&path).unwrap());
            }
        }
    }
    found
}

fn an_importers_store_is_left_as_it_was() {
    common::indexes();
    let dir = scratch("importer-store");
    // SAFETY: set before any other thread of this run reads the
    // environment (`main` waits on this one).
    unsafe { std::env::set_var("DDI_HOME", dir.join("home")) };
    ddi_desktop::audio::set_headless(true);

    // The store as the importer left it: a catalog, and a song's folder
    // in a published transaction.
    let store = ddi_desktop::paths::data_dir().unwrap().join("danoni");
    let song = store.join("library/transactions/1/songs").join(ID);
    std::fs::create_dir_all(&song).unwrap();
    std::fs::write(
        song.join("song.ssc"),
        "#VERSION:0.83;#TITLE:Imported Work;#ARTIST:Test;#MUSIC:music.wav;#OFFSET:0;\
         #BPMS:0=120;\n#NOTEDATA:;#STEPSTYPE:dance-single;#DIFFICULTY:Easy;#METER:1;\
         #NOTES:\n1000\n0100\n0010\n0001\n;",
    )
    .unwrap();
    std::fs::write(song.join("music.wav"), silence()).unwrap();
    std::fs::write(
        store.join("library/catalog.json"),
        format!(
            r#"{{"revision":1,"songs":[{{"id":"{ID}","directory":"transactions/1/songs/{ID}"}}]}}"#
        ),
    )
    .unwrap();
    let before = files(&store);

    let library = dir.join("library");
    std::fs::create_dir_all(&library).unwrap();
    let songs = Songs::new(vec![library]).with_sources();
    songs.skip_offer();
    // The player had hidden it.
    songs.hidden.borrow_mut().hide_song(ID);
    songs.hidden.borrow().save();
    songs.start(Arc::new(|| {}));
    if let Some(l) = songs.library.borrow_mut().as_mut() {
        l.wait();
    }
    // What the window's reveal asks for (the songs plugins keep: none).
    songs.start_importer();
    for _ in 0..20 {
        songs.poll_kept();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }

    // Not listed, not found by its id.
    let listed = songs
        .library
        .borrow()
        .as_ref()
        .map(|l| l.songs.iter().any(|s| s.entry.id == ID));
    assert_eq!(listed, Some(false));
    assert!(ddi_desktop::library::song(ID).is_none());
    assert!(songs.shutdown());

    // Its files as they were, and the player's choice still stored.
    assert_eq!(files(&store), before, "the importer's store is untouched");
    assert!(
        ddi_desktop::library::Hidden::load()
            .songs
            .iter()
            .any(|s| s == ID)
    );
    let _ = std::fs::remove_dir_all(&dir);
}
