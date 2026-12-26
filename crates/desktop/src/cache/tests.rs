//! The cache's passes on plain data and on made-up folders under
//! `target/scratch/cache-tests/` (never the app's own cache folder).

use std::path::{Path, PathBuf};

use super::plan::{self, Kind, Tried, Unit};
use super::{Done, hold, in_use, keep, pass};

/// A fresh folder of the test's own.
fn folder(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/scratch/cache-tests")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A file of `bytes` bytes at `path` (its folders made).
fn file(path: &Path, bytes: usize) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![7u8; bytes]).unwrap();
}

/// A file's or folder's last write set to `secs` since the epoch.
fn written_at(path: &Path, secs: u64) {
    let t = std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs);
    std::fs::File::options()
        .append(true)
        .open(path)
        .unwrap()
        .set_modified(t)
        .unwrap();
}

fn unit(path: &str, kind: Kind, bytes: u64, used: u64) -> Unit {
    Unit {
        path: PathBuf::from(path),
        kind,
        bytes,
        used,
    }
}

const NOW: u64 = 2_000_000_000;

/// Least recently used first, until under the cap; ties by path; what is
/// in use or kept by its nature stays, the pass going on past it.
#[test]
fn the_least_recently_used_go_first_until_under_the_cap() {
    let units = vec![
        unit("/c/shares/b", Kind::Share, 300, 20),
        unit("/c/movies/m", Kind::Movie, 500, 10),
        unit("/c/shares/a", Kind::Share, 300, 20),
        unit("/c/previews/p", Kind::Preview, 100, 5),
        unit("/c/library-v1.json", Kind::Library, 50, 1),
        unit("/c/rooms", Kind::RoomStores, 1000, 1),
        unit("/c/sources", Kind::Fetched, 1000, 1),
        unit("/c/movies/x.part", Kind::Partial, 200, 1),
        unit("/c/plugins/p", Kind::PluginCache, 40, 30),
    ];
    assert_eq!(plan::total(&units), 3490);
    // The order: the oldest first, the tie by path; the kept never.
    let order: Vec<&str> = plan::order(&units, NOW, 1)
        .into_iter()
        .map(|i| units[i].path.to_str().unwrap())
        .collect();
    assert_eq!(
        order,
        [
            "/c/previews/p",
            "/c/movies/m",
            "/c/shares/a",
            "/c/shares/b",
            "/c/plugins/p"
        ]
    );
    // Over by 300: the preview and the movie go (the second takes it
    // under), nothing more.
    let mut asked = Vec::new();
    let p = plan::prune(&units, 3190, NOW, 1, |u| {
        asked.push(u.path.clone());
        Tried::Gone
    });
    assert_eq!(asked.len(), 2);
    assert_eq!(p.gone, [3, 1]);
    assert_eq!((p.before, p.after), (3490, 2890));
    // Under the cap: nothing asked.
    let p = plan::prune(&units, 3490, NOW, 1, |_| panic!("nothing goes"));
    assert!(p.gone.is_empty());
    // The movie in use, a share that cannot move: the pass goes on past
    // them to the next.
    let p = plan::prune(&units, 3190, NOW, 1, |u| match u.kind {
        Kind::Movie => Tried::InUse,
        Kind::Share if u.path.ends_with("a") => Tried::Failed,
        _ => Tried::Gone,
    });
    assert_eq!(p.gone, [3, 0]);
    assert_eq!(p.after, 3090);
    // Clear now (a cap of nothing): everything that may go, what is kept
    // by its nature left.
    let p = plan::prune(&units, 0, NOW, 1, |_| Tried::Gone);
    assert_eq!(p.gone.len(), 5);
    assert_eq!(p.after, 50 + 1000 + 1000 + 200);
    assert_eq!(
        plan::kept(&units, NOW, 1, |u| u.kind == Kind::Movie),
        50 + 1000 + 1000 + 200 + 500
    );
}

/// `--source-check`'s store: this process's never, another's only once
/// it has rested an hour.
#[test]
fn a_source_check_s_store_goes_only_once_it_rests() {
    let mine = unit("/c/sources-check-42", Kind::SourceCheck, 10, 0);
    let fresh = unit("/c/sources-check-43", Kind::SourceCheck, 10, NOW - 60);
    let old = unit(
        "/c/sources-check-44",
        Kind::SourceCheck,
        10,
        NOW - plan::SOURCE_CHECK_IDLE_S,
    );
    assert!(!plan::may_go(&mine, NOW, 42));
    assert!(!plan::may_go(&fresh, NOW, 42));
    assert!(plan::may_go(&old, NOW, 42));
}

/// The app's kinds found by name, each measured; an unknown folder, a
/// stray file and the importer's build cache neither counted nor touched,
/// even by Clear now.
#[test]
fn only_the_app_s_kinds_are_counted_and_cleared() {
    let root = folder("kinds");
    file(&root.join("shares/S1/0/song/a.ogg"), 1000);
    file(&root.join("shares/S1/0/song/a.ssc"), 100);
    file(&root.join("rooms/R1/S2/0/song/b.ogg"), 2000);
    file(&root.join("sources/1/c.ogg"), 3000);
    file(&root.join("sources-check-99999/x"), 10);
    file(&root.join("movies/0123.mp4"), 400);
    file(&root.join("movies/0124.mp4-1-0.part"), 40);
    file(&root.join("previews/song-1-2.ogg"), 50);
    file(&root.join("previews/.song-9.part"), 5);
    file(&root.join("plugins/example/state"), 60);
    file(&root.join("emotes/00112233aabbccdd"), 30);
    file(&root.join("danoni/network/index.json"), 70);
    file(&root.join("danoni/network/blobs/sha256/ab"), 700);
    file(&root.join("danoni/staging/ipc-1-2-3/out"), 80);
    file(&root.join("danoni/elsewhere/keep"), 90);
    file(&root.join(crate::library::CACHE_FILE), 5);
    file(&root.join("danoni-importer/bundles/x/big"), 9000);
    file(&root.join("unknown/thing"), 8000);
    file(&root.join("notes.txt"), 7000);
    file(&root.join("logs/ddi-20261207-120000-1.001.log"), 6000);
    let units = plan::scan(&root);
    let mut found: Vec<(String, Kind, u64)> = units
        .iter()
        .map(|u| {
            let rel = u.path.strip_prefix(&root).unwrap();
            (rel.to_string_lossy().replace('\\', "/"), u.kind, u.bytes)
        })
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            ("danoni/network".to_string(), Kind::ImportDownloads, 770),
            ("danoni/staging/ipc-1-2-3".into(), Kind::ImportWork, 80),
            ("emotes/00112233aabbccdd".into(), Kind::Emote, 30),
            (crate::library::CACHE_FILE.into(), Kind::Library, 5),
            ("movies/0123.mp4".into(), Kind::Movie, 400),
            ("movies/0124.mp4-1-0.part".into(), Kind::Partial, 40),
            ("plugins/example".into(), Kind::PluginCache, 60),
            ("previews/.song-9.part".into(), Kind::Partial, 5),
            ("previews/song-1-2.ogg".into(), Kind::Preview, 50),
            ("rooms".into(), Kind::RoomStores, 2000),
            ("shares/S1".into(), Kind::Share, 1100),
            ("sources".into(), Kind::Fetched, 3000),
            ("sources-check-99999".into(), Kind::SourceCheck, 10),
        ]
    );
    // Clear now, the source check's store an hour idle.
    let Done {
        used, kept, freed, ..
    } = pass(&root, Some(0), u64::MAX / 2);
    assert_eq!(freed, 770 + 80 + 400 + 60 + 50 + 1100 + 10 + 30);
    assert_eq!(used, 5 + 40 + 5 + 2000 + 3000);
    assert_eq!(kept, used);
    for gone in [
        "shares/S1",
        "movies/0123.mp4",
        "previews/song-1-2.ogg",
        "plugins/example",
        "danoni/network",
        "danoni/staging/ipc-1-2-3",
        "sources-check-99999",
        "emotes/00112233aabbccdd",
    ] {
        assert!(!root.join(gone).exists(), "{gone}");
    }
    for stays in [
        "rooms/R1/S2/0/song/b.ogg",
        "sources/1/c.ogg",
        "movies/0124.mp4-1-0.part",
        "previews/.song-9.part",
        crate::library::CACHE_FILE,
        "danoni/elsewhere/keep",
        "danoni-importer/bundles/x/big",
        "unknown/thing",
        "notes.txt",
        "logs/ddi-20261207-120000-1.001.log",
    ] {
        assert!(root.join(stays).exists(), "{stays}");
    }
    // The trash emptied.
    assert_eq!(
        std::fs::read_dir(root.join(plan::TRASH)).unwrap().count(),
        0
    );
}

/// A pass over the cap on real folders: the least recently used share
/// goes; the one in use for the run, and the movie held, stay; let go,
/// the movie may go.
#[test]
fn a_pass_keeps_what_is_in_use() {
    let root = folder("in-use");
    for (name, at) in [("old", 100), ("mid", 200), ("new", 300)] {
        let f = root.join("shares").join(name).join("0/song/a.ogg");
        file(&f, 1000);
        written_at(&f, at);
    }
    let movie = root.join("movies/m.mp4");
    file(&movie, 1000);
    written_at(&movie, 50);
    keep(&root.join("shares/old"));
    let held = hold(&root.join("movies"));
    assert!(in_use(&movie), "in a held folder");
    // 4000 bytes, a cap of 2500: the oldest free share goes, then the
    // next; the kept share and the held movie stay.
    let d = pass(&root, Some(2500), NOW);
    assert_eq!(d.freed, 2000);
    assert!(root.join("shares/old").exists() && movie.exists());
    assert!(!root.join("shares/mid").exists() && !root.join("shares/new").exists());
    assert_eq!((d.used, d.kept), (2000, 2000));
    drop(held);
    let d = pass(&root, Some(1500), NOW);
    assert_eq!(d.freed, 1000);
    assert!(!movie.exists() && root.join("shares/old").exists());
}

/// A link in the cache folder is never followed: a kind's folder that is
/// a link is not read, a unit that is a link counts nothing and goes as
/// itself, and what they point at is left whole.
#[cfg(unix)]
#[test]
fn links_are_never_followed_out() {
    use std::os::unix::fs::symlink;
    let root = folder("links/cache");
    let outside = folder("links/outside");
    file(&outside.join("precious/a"), 5000);
    file(&outside.join("movie.mp4"), 6000);
    // `movies` itself a link, a share a link to a folder, a share's
    // file a link, a plugin's folder a link to a file.
    symlink(&outside, root.join("movies")).unwrap();
    std::fs::create_dir_all(root.join("shares")).unwrap();
    symlink(outside.join("precious"), root.join("shares/away")).unwrap();
    file(&root.join("shares/real/0/song/a.ogg"), 100);
    symlink(
        outside.join("movie.mp4"),
        root.join("shares/real/0/song/b.mp4"),
    )
    .unwrap();
    std::fs::create_dir_all(root.join("plugins")).unwrap();
    symlink(outside.join("movie.mp4"), root.join("plugins/p")).unwrap();
    let units = plan::scan(&root);
    let bytes = |rel: &str| {
        units
            .iter()
            .find(|u| u.path == root.join(rel))
            .map(|u| u.bytes)
    };
    assert_eq!(bytes("shares/away"), Some(0));
    assert_eq!(bytes("shares/real"), Some(100));
    assert_eq!(bytes("plugins/p"), Some(0));
    assert!(
        units
            .iter()
            .all(|u| !u.path.starts_with(root.join("movies")))
    );
    let d = pass(&root, Some(0), NOW);
    assert_eq!(d.freed, 100);
    assert!(!root.join("shares/away").exists() && !root.join("shares/real").exists());
    assert!(!root.join("plugins/p").exists());
    // Outside, everything as it was; the link to it as it was.
    assert_eq!(plan::measure(&outside).map(|m| m.0), Some(11000));
    assert!(outside.join("precious/a").exists() && outside.join("movie.mp4").exists());
    assert!(
        std::fs::symlink_metadata(root.join("movies"))
            .unwrap()
            .is_symlink()
    );
}

/// A link left in the trash is removed as itself.
#[cfg(unix)]
#[test]
fn the_trash_removes_links_as_themselves() {
    let root = folder("trash-link/cache");
    let outside = folder("trash-link/outside");
    file(&outside.join("a"), 10);
    std::fs::create_dir_all(root.join(plan::TRASH)).unwrap();
    std::os::unix::fs::symlink(&outside, root.join(plan::TRASH).join("x")).unwrap();
    super::empty_trash(&root, &|| false);
    assert!(!root.join(plan::TRASH).join("x").exists());
    assert!(outside.join("a").exists());
}

/// Names a share's folder could never be made with by the app (a line
/// break, dots, bytes that are not UTF-8) are units as any, and go
/// without anything outside moving.
#[cfg(unix)]
#[test]
fn hostile_names_go_as_any_other() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let root = folder("hostile/cache");
    let outside = folder("hostile/outside");
    file(&outside.join("keep"), 10);
    let names: [&OsStr; 4] = [
        OsStr::new("line\nbreak"),
        OsStr::new("..."),
        OsStr::from_bytes(b"\xff\xfe-not-utf8"),
        OsStr::new("-rf"),
    ];
    // A name the file system refuses (APFS takes UTF-8 alone) cannot be
    // there to find: only those it took count.
    let made = |path: &Path| {
        std::fs::create_dir_all(path).is_ok() && std::fs::write(path.join("f"), [7u8; 10]).is_ok()
    };
    let shares = names
        .iter()
        .filter(|n| made(&root.join("shares").join(n)))
        .count();
    assert!(shares >= 3, "the UTF-8 names everywhere");
    // A kind's own name not in UTF-8 at the top is no kind of the app's.
    let odd_top = root.join(OsStr::from_bytes(b"shares\xff"));
    let top = made(&odd_top);
    let units = plan::scan(&root);
    assert_eq!(units.len(), shares);
    let d = pass(&root, Some(0), NOW);
    assert_eq!(d.freed, 10 * shares as u64);
    assert_eq!(std::fs::read_dir(root.join("shares")).unwrap().count(), 0);
    assert_eq!(odd_top.join("f").exists(), top);
    assert!(outside.join("keep").exists());
}

/// Moving into the trash refuses anything not under the cache folder, or
/// through a link.
#[cfg(unix)]
#[test]
fn nothing_outside_moves_into_the_trash() {
    let root = folder("outside-refused/cache");
    let outside = folder("outside-refused/outside");
    file(&outside.join("a/b"), 10);
    assert!(super::to_trash(&root, &outside.join("a")).is_err());
    assert!(super::to_trash(&root, &root).is_err());
    assert!(super::to_trash(&root, &root.join("shares/../../outside/a")).is_err());
    std::os::unix::fs::symlink(&outside, root.join("shares")).unwrap();
    assert!(super::to_trash(&root, &root.join("shares/a")).is_err());
    assert!(outside.join("a/b").exists());
}

/// A file's last use set now; a folder's by its mark, which counts in
/// its size as nothing.
#[test]
fn a_touch_makes_it_the_newest() {
    let root = folder("touch");
    let f = root.join("movies/m.mp4");
    file(&f, 10);
    written_at(&f, 100);
    let s = root.join("shares/s/0/song/a");
    file(&s, 10);
    written_at(&s, 100);
    super::touch(&f);
    super::touch(&root.join("shares/s"));
    let units = plan::scan(&root);
    assert!(units.iter().all(|u| u.used > 100), "{units:?}");
    assert_eq!(plan::total(&units), 20);
}

/// A folder discarded below a link (`rooms` a link to elsewhere) is
/// refused whole, by the thread or in place: what the link points at is
/// untouched.
#[cfg(unix)]
#[test]
fn discard_never_deletes_through_a_link() {
    let root = folder("discard-link/cache");
    let outside = folder("discard-link/outside");
    file(&outside.join("store/a"), 10);
    std::os::unix::fs::symlink(&outside, root.join("rooms")).unwrap();
    for threaded in [true, false] {
        assert!(super::discard_in(&root, &root.join("rooms/store"), threaded).is_err());
        assert!(outside.join("store/a").exists(), "threaded {threaded}");
    }
    // The link itself goes as itself.
    assert!(super::discard_in(&root, &root.join("rooms"), false).unwrap());
    assert!(std::fs::symlink_metadata(root.join("rooms")).is_err());
    assert!(outside.join("store/a").exists());
}

/// A play that starts during a pass stops it at the next unit: what is
/// left (and the trash) waits for the next pass.
#[test]
fn a_pass_yields_to_a_play_that_starts_during_it() {
    let root = folder("yields");
    for (name, at) in [("a", 100), ("b", 200), ("c", 300)] {
        let f = root.join("shares").join(name).join("0/song/a.ogg");
        file(&f, 1000);
        written_at(&f, at);
    }
    // Quiet from the second ask on: the play started as the first went.
    let asked = std::cell::Cell::new(0);
    let quiet = || {
        asked.set(asked.get() + 1);
        asked.get() > 1
    };
    super::pass_unless(&root, Some(0), NOW, &quiet);
    let left = |dir: &str| std::fs::read_dir(root.join(dir)).map_or(0, |d| d.count());
    assert_eq!(left("shares"), 2, "one went, the rest wait");
    assert_eq!(left(plan::TRASH), 1, "nothing deleted during the play");
    let d = super::pass_unless(&root, Some(0), NOW, &|| false);
    assert_eq!(d.freed, 2000);
    assert_eq!((left("shares"), left(plan::TRASH)), (0, 0));
}

/// Another process's use (the lock it holds shared on a `.ddi-users`
/// file, as [`super::using`] takes it: here a lock this process does not
/// know as its own) keeps what is under it: a pass and Clear now pass
/// over it, the start's emptying of the rooms' stores keeps that store.
#[test]
fn another_process_s_use_keeps_what_it_uses() {
    let root = folder("theirs");
    file(&root.join("plugins/p/state"), 100);
    file(&root.join("danoni/staging/job/out"), 100);
    file(&root.join("rooms/theirs/S/0/song/a"), 100);
    file(&root.join("rooms/left/S/0/song/a"), 100);
    let theirs = |dir: &Path| {
        let f = std::fs::File::create(dir.join(plan::USERS)).unwrap();
        f.lock_shared().unwrap();
        f
    };
    let plugins = theirs(&root.join("plugins"));
    let danoni = theirs(&root.join("danoni"));
    let store = theirs(&root.join("rooms/theirs"));
    pass(&root, Some(0), NOW);
    assert!(root.join("plugins/p/state").exists());
    assert!(root.join("danoni/staging/job/out").exists());
    assert!(super::discard_in(&root, &root.join("rooms"), true).unwrap());
    assert!(
        root.join("rooms/theirs/S/0/song/a").exists(),
        "their store kept"
    );
    assert!(!root.join("rooms/left").exists(), "a store nobody has goes");
    // Their uses over: everything goes as ever, the lock files with what
    // they were in (a kind's own left in its folder, counted as nothing).
    drop((plugins, danoni, store));
    // Each lock waited for first, and the pass tried again where a child
    // another test forked took one up between (`crate::os::lock_comes_free`).
    let locks = ["plugins", "danoni", "rooms/theirs"].map(|d| root.join(d).join(plan::USERS));
    let gone = || {
        !root.join("plugins/p").exists()
            && !root.join("danoni/staging/job").exists()
            && !root.join("rooms/theirs").exists()
    };
    for _ in 0..10 {
        assert!(locks.iter().all(|l| crate::os::lock_comes_free(l)));
        pass(&root, Some(0), NOW);
        super::discard_in(&root, &root.join("rooms"), true).unwrap();
        if gone() {
            break;
        }
    }
    assert!(gone());
}

/// This process's own uses ([`super::using`]) never keep anything from
/// itself (a bot deletes a song of its own store), while another
/// process's claim on what it uses fails until it lets go.
#[test]
fn a_process_s_own_use_is_its_own() {
    let root = folder("own-use");
    let store = root.join("rooms/mine");
    file(&store.join("S/0/song/a"), 10);
    let mine = super::using(&store).unwrap();
    let lock = store.join(plan::USERS);
    assert!(lock.is_file());
    assert!(super::discard_in(&root, &store.join("S"), false).unwrap());
    assert!(super::claim_way(&root, &store, true).is_ok());
    // As another process tries it.
    let theirs = std::fs::File::options().write(true).open(&lock).unwrap();
    assert!(theirs.try_lock().is_err());
    drop(theirs);
    drop(mine);
    // Free once let go: waited for, since a child another test forks
    // holds it too until its exec (`crate::os::lock_comes_free`).
    assert!(crate::os::lock_comes_free(&lock));
}

/// A folder touched again (its mark there already, empty) is the newest
/// again: the mark's time moves each time.
#[test]
fn a_second_touch_moves_the_mark() {
    let root = folder("touch-again");
    let s = root.join("shares/s/0/song/a");
    file(&s, 10);
    written_at(&s, 100);
    let share = root.join("shares/s");
    super::touch(&share);
    let mark = share.join(plan::USED_MARK);
    written_at(&mark, 200);
    super::touch(&share);
    let used = plan::scan(&root)[0].used;
    assert!(used > 200, "{used}");
}

/// A mark that is a link is never written through: what it points at
/// keeps its bytes and its time.
#[cfg(unix)]
#[test]
fn a_touch_never_writes_through_a_link() {
    let root = folder("touch-link/cache");
    let outside = folder("touch-link/outside");
    file(&outside.join("precious"), 10);
    written_at(&outside.join("precious"), 100);
    file(&root.join("shares/s/0/song/a"), 10);
    std::os::unix::fs::symlink(
        outside.join("precious"),
        root.join("shares/s").join(plan::USED_MARK),
    )
    .unwrap();
    super::touch(&root.join("shares/s"));
    let m = std::fs::metadata(outside.join("precious")).unwrap();
    assert_eq!(m.len(), 10);
    assert_eq!(
        super::plan::measure(&outside.join("precious")).unwrap().1,
        100
    );
}

/// Asks for passes after writes are answered together: those that come
/// while the thread waits gathered into one pass (ten writes 10 ms apart:
/// one pass, where each came alone before); a Clear or a Measure ends the
/// wait at once; the wait never passes its cap.
#[test]
fn writes_close_together_are_one_pass_and_clear_or_measure_never_wait() {
    use super::{Ask, gather_written};
    use std::sync::mpsc;
    use std::time::Duration;
    let long = Duration::from_secs(600);
    // Ten writes, the first taken, the rest coming while it waits.
    let (tx, rx) = mpsc::channel();
    let sender = std::thread::spawn(move || {
        for _ in 0..10 {
            tx.send(Ask::Written).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        tx
    });
    let mut asks = vec![rx.recv().unwrap()];
    gather_written(&rx, &mut asks, Duration::from_secs(2), long);
    let tx = sender.join().unwrap();
    assert_eq!(asks.len(), 10, "one pass for all ten");
    // A Measure among them: answered at once (a wait of ten minutes
    // otherwise).
    for a in [Ask::Written, Ask::Measure, Ask::Written] {
        tx.send(a).unwrap();
    }
    let mut asks = vec![rx.recv().unwrap()];
    gather_written(&rx, &mut asks, long, long);
    assert_eq!(asks, [Ask::Written, Ask::Measure]);
    assert_eq!(rx.try_recv().ok(), Some(Ask::Written), "left for the next");
    // A Clear first: no wait at all.
    let mut asks = vec![Ask::Clear];
    gather_written(&rx, &mut asks, long, long);
    assert_eq!(asks, [Ask::Clear]);
    // Nothing more coming: the cap ends the wait.
    let mut asks = vec![Ask::Written];
    gather_written(&rx, &mut asks, long, Duration::from_millis(50));
    assert_eq!(asks, [Ask::Written]);
    drop(tx);
}

/// Another profile's rooms' stores are what the standalone one's are:
/// counted, never gone to keep the cap, emptied store by store, one
/// another process uses kept. Nothing else in a profile's folder, nor a
/// folder that is no profile's, is counted or touched.
#[test]
fn a_profile_s_rooms_are_as_the_standalone_one_s() {
    let root = folder("profiles");
    let rooms = [
        "rooms",
        "profiles/account-76001/rooms",
        "profiles/guest/rooms",
    ];
    for (n, at) in rooms.iter().enumerate() {
        file(&root.join(at).join("left/S/0/song/a"), 1000 << n);
        file(&root.join(at).join("theirs/S/0/song/a"), 10);
    }
    let others = [
        "profiles/account-76001/notes",
        "profiles/guest/movies/m.mp4",
        "profiles/account-01/rooms/R/a",
        "profiles/other/rooms/R/a",
        "profiles/rooms/R/a",
        "profiles/loose",
    ];
    for f in others {
        file(&root.join(f), 5000);
    }
    let folders = rooms.map(|r| root.join(r));
    assert_eq!(plan::rooms_folders(&root), folders);
    let units: Vec<_> = plan::scan(&root);
    for (n, at) in folders.iter().enumerate() {
        let u = units.iter().find(|u| u.path == *at).expect("counted");
        assert_eq!((u.kind, u.bytes), (Kind::RoomStores, (1000 << n) + 10));
    }
    assert_eq!(units.len(), rooms.len(), "{units:?}");
    let d = pass(&root, Some(0), NOW);
    assert_eq!((d.freed, d.used, d.kept), (0, 7030, 7030));
    for at in &folders {
        let lock = at.join("theirs").join(plan::USERS);
        let theirs = std::fs::File::create(&lock).unwrap();
        theirs.lock_shared().unwrap();
        assert!(super::discard_in(&root, at, false).unwrap());
        assert!(!at.join("left").exists());
        assert!(at.join("theirs/S/0/song/a").exists());
        drop(theirs);
        // As `another_process_s_use_keeps_what_it_uses` waits.
        for _ in 0..10 {
            assert!(crate::os::lock_comes_free(&lock));
            super::discard_in(&root, at, false).unwrap();
            if !at.join("theirs").exists() {
                break;
            }
        }
        assert!(!at.join("theirs").exists());
    }
    for f in others {
        assert!(root.join(f).exists(), "{f}");
    }
    // A profile's folder that is a link is not the cache's to read.
    #[cfg(unix)]
    {
        let outside = folder("profiles-outside");
        file(&outside.join("rooms/R/a"), 1);
        std::os::unix::fs::symlink(&outside, root.join("profiles/account-9")).unwrap();
        assert_eq!(plan::rooms_folders(&root), folders);
    }
}

/// A link on the way to a profile's rooms leads the emptying of leftover
/// ones nowhere: `profiles` itself a link is not looked into, and `rooms` a
/// link in a profile's folder goes as itself. (A profile's folder that is a
/// link: above.)
#[cfg(unix)]
#[test]
fn a_link_on_the_way_to_a_profile_s_rooms_is_not_followed() {
    use std::os::unix::fs::symlink;
    for threaded in [true, false] {
        // As the start of a run empties them (`crate::share::clear_stores`).
        let empty = |root: &Path| {
            for dir in plan::rooms_folders(root) {
                super::discard_in(root, &dir, threaded).unwrap();
            }
            assert!(super::empty_trash(root, &|| false));
        };

        let root = folder("profiles-link/cache");
        let outside = folder("profiles-link/outside");
        let theirs = outside.join("guest/rooms/R/a");
        file(&theirs, 1);
        file(&root.join("rooms/R/a"), 1);
        symlink(&outside, root.join("profiles")).unwrap();
        assert_eq!(plan::rooms_folders(&root), [root.join("rooms")]);
        empty(&root);
        assert!(!root.join("rooms/R").exists(), "threaded {threaded}");
        assert!(theirs.exists(), "threaded {threaded}");
        // Named by hand, it is refused.
        let through = root.join("profiles/guest/rooms");
        assert!(super::discard_in(&root, &through, threaded).is_err());
        assert!(theirs.exists(), "threaded {threaded}");

        let root = folder("profile-rooms-link/cache");
        let outside = folder("profile-rooms-link/outside");
        let theirs = outside.join("R/a");
        file(&theirs, 1);
        std::fs::create_dir_all(root.join("profiles/guest")).unwrap();
        let rooms = root.join("profiles/guest/rooms");
        symlink(&outside, &rooms).unwrap();
        assert_eq!(
            plan::rooms_folders(&root),
            [root.join("rooms"), rooms.clone()]
        );
        empty(&root);
        assert!(
            std::fs::symlink_metadata(&rooms).is_err(),
            "the link itself went"
        );
        assert!(theirs.exists(), "threaded {threaded}");
    }
}
