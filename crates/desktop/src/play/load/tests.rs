//! Movies taken out of zips into a test's own folder (needs the `zip`
//! command: skipped without it).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::{Files, trim_movies};
use crate::library::files::ZipReader;

thread_local! {
    /// The movies' folder of this test thread's own ([`super::movies_dir`]).
    pub(super) static MOVIES: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// A movie taken out of a zip stays while a play has it, and goes once
/// nothing does: the movies' own trimming (and the cache's cap) may then
/// take it.
#[test]
fn a_movie_is_kept_only_while_it_is_used() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/scratch/cache-tests/movies-in-use");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Song")).unwrap();
    for (name, byte) in [("a.avi", 1u8), ("b.avi", 2u8)] {
        std::fs::write(dir.join("Song").join(name), vec![byte; 100_000]).unwrap();
    }
    let made = std::process::Command::new("zip")
        .current_dir(&dir)
        .args(["-q", "-X", "-9", "pack.zip", "Song/a.avi", "Song/b.avi"])
        .status()
        .is_ok_and(|s| s.success());
    if !made {
        eprintln!("no zip command: skipped");
        return;
    }
    let zip = dir.join("pack.zip");
    let movies = dir.join("movies");
    MOVIES.with(|d| *d.borrow_mut() = Some(movies.clone()));
    let files = Files::Zip {
        zip: zip.clone(),
        reader: Arc::new(ZipReader::open(&zip, &crate::library::legacy_text).unwrap()),
        dir: "Song".into(),
    };
    let playing = files.movie("a.avi").unwrap();
    let done = files.movie("b.avi").unwrap();
    let (a, b) = (playing.path.clone(), done.path.clone());
    assert!(a.starts_with(&movies) && b.starts_with(&movies));
    drop(done);
    trim_movies(&movies, 0);
    assert!(a.is_file(), "the movie a play has stays");
    assert!(!b.exists(), "the one nothing has goes");
    drop(playing);
    trim_movies(&movies, 0);
    assert!(!a.exists(), "let go, it goes too");
    MOVIES.with(|d| *d.borrow_mut() = None);
}
