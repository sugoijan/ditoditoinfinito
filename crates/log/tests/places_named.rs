//! What a record carries (code review 3): a path in the game's folders or
//! the home folder, in a dependency's record or one of ours, message or
//! value, is kept by the ring and the file by its place's name; stderr's
//! line is the record as made. A process of its own (one test): the
//! places are the process's.

use std::sync::Arc;
use std::time::Duration;

use ddi_log::redact::{self, Place};
use ddi_log::{Filter, Ring};

fn clock() -> Duration {
    Duration::ZERO
}

#[test]
fn the_ring_and_the_file_keep_places_by_their_names() {
    let base = std::env::temp_dir().join(format!("ddi-log-places-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let home = base.join("home").join("someone");
    let cache = home.join("Library").join("Caches").join("ddi");
    let logs = cache.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    assert!(ddi_log::install(Filter::parse("info").0, clock));
    let ring = Arc::new(Ring::default());
    ddi_log::add_writer(ring.clone());
    let file = ddi_log::file::open(
        ddi_log::file::Options::new(logs.clone(), "ddi-20260101-000000-1".into()),
        &[],
    )
    .unwrap();
    let path = file.path();
    ddi_log::add_writer(Arc::new(file));
    redact::set_places(vec![
        Place::home(&home.display().to_string()),
        Place::folder(&cache.display().to_string(), "cache"),
    ]);
    let font = home.join("Library").join("Fonts").join("a.ttf");
    let song = cache.join("songs").join("x.ogg");
    log::warn!(target: "wgpu_core", "Failed to load font file {}", font.display());
    ddi_log::warn!(target: "ddi::play", file = %song.display(), "a song's file named in {}", song.display());
    ddi_log::flush();
    let text = std::fs::read_to_string(&path).unwrap();
    let sep = std::path::MAIN_SEPARATOR;
    for (what, t) in [("the ring", ring.text()), ("the file", text)] {
        assert!(!t.contains(&home.display().to_string()), "{what}: {t}");
        assert!(
            t.contains(&format!("Failed to load font file ~{sep}Library{sep}Fonts{sep}a.ttf")),
            "{what}: {t}"
        );
        assert!(
            t.contains(&format!("a song's file named in cache:songs{sep}x.ogg file=cache:songs{sep}x.ogg")),
            "{what}: {t}"
        );
    }
    let _ = std::fs::remove_dir_all(&base);
}
