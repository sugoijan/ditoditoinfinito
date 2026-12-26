//! Plugins that misbehave, for the host's tests: one program, its way of
//! misbehaving the name it is installed under (its executable's file
//! stem). Written on the protocol crate directly, not the SDK, which
//! would not let them.
//!
//! | name | what it does |
//! |---|---|
//! | `hang-hello` | never answers the Hello |
//! | `hang-search` | answers nothing it is asked |
//! | `ignore-cancel` | answers nothing, cancels included |
//! | `crash` | floods its diagnostics, then exits with 101 when asked anything |
//! | `crash-mid-fetch` | sends a fetch's first chunk, then exits |
//! | `flood-progress` | answers a search with progress, forever |
//! | `flood-results` | answers a search with page after page |
//! | `unknown-op` | answers for an operation never asked |
//! | `oversized` | announces a 64 MiB frame |
//! | `malformed` | sends a frame that is not JSON |
//! | `garbage` | writes a log line to its output |
//! | `truncated` | sends half a frame and exits |
//! | `newer` | speaks only protocol 99 |
//! | `wrong-id` | says it is another plugin |
//! | `lie-size` | fetches 4 bytes and says it sent 2 files |
//! | `hostile-path` | fetches a file named `../../escape.ssc` |
//! | `hostile-content` | fetches files that are not a song |
//! | `huge-fetch` | streams a 1 GiB file until cancelled |
//! | `wrong-delivery` | answers a fetch with files it never sent |
//! | `slow-exit` | says Bye and does not exit |
//! | `orphan` | leaves a child holding its pipes, then exits (Unix) |
//! | `exit-quietly` | exits after its Hello with nothing running |
//!
//! One behaves, as the first plugins did: `first` names no feature, tells
//! a search's step by a name of version 1's own, and answers it.
//!
//! And those that keep songs of their own (`managed`): each answers its
//! first snapshot well (one song, `s-1`, in its store's `good/`), then
//! misbehaves as named.
//!
//! | name | what it does |
//! |---|---|
//! | `snapshot-outside` | names a folder reached through a link out of its store (Unix; elsewhere one that leaves it) |
//! | `snapshot-missing` | names a folder that is not there |
//! | `snapshot-twice` | names one song twice |
//! | `snapshot-count` | ends a snapshot of one song saying five |
//! | `snapshot-crash` | sends half a snapshot, then exits |
//! | `snapshot-hang` | sends half a snapshot, then nothing |
//! | `snapshot-big` | answers its first snapshot with the most songs a snapshot may hold, each folder deep in its store (made by the test), and says in its data folder's `sent` once the host has taken it whole; the fetch asked before it is never answered |
//! | `kept-unlisted` | answers a fetch kept with a song its snapshot does not have |
//! | `kept-unlisted-unchanged` | the same, the song named as there already, unchanged |

use std::io::{BufReader, Write};
use std::sync::mpsc;
use std::time::Duration;

use ddi_source_protocol::frame;
use ddi_source_protocol::*;

fn forever() -> ! {
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

fn write(out: &mut impl Write, m: &PluginMessage, attachment: &[u8]) {
    if frame::write(out, m, attachment).is_err() {
        std::process::exit(0);
    }
}

fn main() {
    let mode = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let mode = mode.as_str();
    let mut input = BufReader::new(std::io::stdin());
    let mut out = std::io::stdout().lock();
    if mode == "hang-hello" {
        forever();
    }
    let Ok(Some(AppMessage::Hello { dirs, .. })) = frame::read_app(&mut input) else {
        std::process::exit(2);
    };
    let keeps = mode.starts_with("snapshot-") || mode.starts_with("kept-unlisted");
    match mode {
        "garbage" => {
            let _ = out.write_all(b"starting up, version 1.0\n");
            let _ = out.flush();
            forever();
        }
        "oversized" => {
            let _ = out.write_all(&(64u32 << 20).to_be_bytes());
            let _ = out.write_all(&[0; 16]);
            let _ = out.flush();
            forever();
        }
        "malformed" => {
            let bytes = frame::encode_frame(b"{this is not json", &[]).unwrap();
            let _ = out.write_all(&bytes);
            let _ = out.flush();
            forever();
        }
        "truncated" => {
            let bytes = frame::encode(&PluginMessage::Bye {}, &[]).unwrap();
            let _ = out.write_all(&bytes[..bytes.len() / 2]);
            let _ = out.flush();
            std::process::exit(0);
        }
        _ => {}
    }
    let mut capabilities = vec![Capability::Search, Capability::Metadata, Capability::Fetch];
    if keeps {
        capabilities.push(Capability::Managed);
    }
    let hello = PluginMessage::Hello {
        protocol: if mode == "newer" { 99 } else { 1 },
        features: if keeps {
            vec![FEATURE_MANAGED.into()]
        } else {
            vec![]
        },
        plugin: PluginInfo {
            id: if mode == "wrong-id" {
                "someone-else".into()
            } else {
                mode.into()
            },
            version: "1.0.0".into(),
        },
        capabilities,
        inputs: vec![],
        filters: vec![],
    };
    write(&mut out, &hello, &[]);
    if mode == "newer" {
        std::process::exit(0);
    }
    if mode == "exit-quietly" {
        std::process::exit(0);
    }
    // What the game sends, read on a thread so a stream can look for a
    // cancel between its chunks.
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(Some(m)) = frame::read_app(&mut input) {
            if tx.send(m).is_err() {
                break;
            }
        }
        std::process::exit(0);
    });
    let item = |n: u32| ItemMeta {
        id: format!("song-{n}"),
        title: format!("Song {n}"),
        ..ItemMeta::default()
    };
    let store = dirs.store.unwrap_or_default();
    let mut snapshots = 0;
    // The fetch `snapshot-big` was asked, running throughout.
    let mut held = None;
    while let Ok(message) = rx.recv() {
        match message {
            AppMessage::Snapshot { op } => {
                snapshots += 1;
                if snapshots == 1 && mode == "snapshot-big" {
                    big_snapshot(&mut out, op, held.expect("a fetch asked first"), &dirs.data);
                    continue;
                }
                if snapshots == 1 {
                    good_snapshot(&mut out, op, &store);
                    continue;
                }
                let song = |id: &str, folder: &str| PluginMessage::SnapshotSong {
                    op,
                    song: ManagedSong {
                        id: id.into(),
                        folder: folder.into(),
                        pack: None,
                    },
                };
                let begin = PluginMessage::SnapshotBegin { op, revision: None };
                write(&mut out, &begin, &[]);
                write(&mut out, &song("s-1", "good/s-1"), &[]);
                match mode {
                    "snapshot-outside" => {
                        let elsewhere = dirs.data.join("elsewhere");
                        let _ = std::fs::create_dir_all(elsewhere.join("s-2"));
                        #[cfg(unix)]
                        let folder = {
                            let _ = std::os::unix::fs::symlink(&elsewhere, store.join("out"));
                            "out/s-2"
                        };
                        #[cfg(not(unix))]
                        let folder = "good/../../elsewhere/s-2";
                        write(&mut out, &song("s-2", folder), &[]);
                    }
                    "snapshot-missing" => write(&mut out, &song("s-2", "nowhere/s-2"), &[]),
                    "snapshot-twice" => write(&mut out, &song("s-1", "good/s-1"), &[]),
                    "snapshot-crash" => std::process::exit(5),
                    "snapshot-hang" => forever(),
                    _ => {}
                }
                let count = if mode == "snapshot-count" { 5 } else { 2 };
                write(&mut out, &PluginMessage::SnapshotEnd { op, count }, &[]);
            }
            AppMessage::Shutdown {} => {
                write(&mut out, &PluginMessage::Bye {}, &[]);
                if mode == "slow-exit" {
                    forever();
                }
                std::process::exit(0);
            }
            AppMessage::Cancel { op } => {
                if mode != "ignore-cancel" {
                    let failed = PluginMessage::Failed {
                        op,
                        code: FailCode::Cancelled,
                        detail: None,
                    };
                    write(&mut out, &failed, &[]);
                }
            }
            AppMessage::Search { op, .. } | AppMessage::Describe { op, .. } => match mode {
                "hang-search" | "ignore-cancel" => {}
                "crash" => crash(),
                "orphan" => orphan(),
                "flood-progress" => loop {
                    let p = PluginMessage::Progress {
                        op,
                        step: Step::Searching,
                        done: None,
                        total: None,
                        bytes: None,
                    };
                    write(&mut out, &p, &[]);
                },
                "flood-results" => loop {
                    let page = PluginMessage::Results {
                        op,
                        items: (1..=50).map(item).collect(),
                    };
                    write(&mut out, &page, &[]);
                },
                "unknown-op" => {
                    let r = PluginMessage::Results {
                        op: op + 1000,
                        items: vec![item(1)],
                    };
                    write(&mut out, &r, &[]);
                }
                _ => {
                    if mode == "first" {
                        let p = PluginMessage::Progress {
                            op,
                            step: Step::Converting,
                            done: Some(1),
                            total: Some(3),
                            bytes: None,
                        };
                        write(&mut out, &p, &[]);
                    }
                    write(
                        &mut out,
                        &PluginMessage::Results {
                            op,
                            items: vec![item(1)],
                        },
                        &[],
                    );
                    write(
                        &mut out,
                        &PluginMessage::Done {
                            op,
                            cursor: None,
                            total: Some(1),
                        },
                        &[],
                    );
                }
            },
            AppMessage::Fetch { op, .. } if mode == "snapshot-big" => held = Some(op),
            AppMessage::Fetch { op, .. } => {
                let file = |path: &str, size: u64, offset: u64, last: bool| PluginMessage::File {
                    op,
                    path: path.into(),
                    size,
                    offset,
                    last,
                };
                match mode {
                    "kept-unlisted" => {
                        good_snapshot(&mut out, op, &store);
                        let fetched = PluginMessage::Fetched {
                            op,
                            delivery: Delivery::Managed {
                                songs: vec!["s-1".into(), "ghost".into()],
                                unchanged: vec![],
                            },
                        };
                        write(&mut out, &fetched, &[]);
                    }
                    // A song it names as there already, unchanged, that
                    // its store's snapshot does not list.
                    "kept-unlisted-unchanged" => {
                        good_snapshot(&mut out, op, &store);
                        let fetched = PluginMessage::Fetched {
                            op,
                            delivery: Delivery::Managed {
                                songs: vec!["s-1".into()],
                                unchanged: vec!["ghost".into()],
                            },
                        };
                        write(&mut out, &fetched, &[]);
                    }
                    "crash" => crash(),
                    "crash-mid-fetch" => {
                        write(&mut out, &file("a/song.ssc", 100, 0, false), &[b'#'; 10]);
                        std::process::exit(3);
                    }
                    "lie-size" => {
                        write(&mut out, &file("a/song.ssc", 4, 0, true), b"abcd");
                        let fetched = PluginMessage::Fetched {
                            op,
                            delivery: Delivery::Files { files: 2, bytes: 4 },
                        };
                        write(&mut out, &fetched, &[]);
                    }
                    "wrong-delivery" => {
                        let fetched = PluginMessage::Fetched {
                            op,
                            delivery: Delivery::Files { files: 1, bytes: 1 },
                        };
                        write(&mut out, &fetched, &[]);
                    }
                    "hostile-path" => {
                        write(&mut out, &file("../../escape.ssc", 1, 0, true), b"x");
                    }
                    "hostile-content" => {
                        let junk: Vec<u8> = (0..4096u32).map(|i| (i * 7919 % 251) as u8).collect();
                        let notes = "#TITLE:\u{202E}x;#NOTES:\n".to_string() + &"9".repeat(4000);
                        write(
                            &mut out,
                            &file("Bad/song.ssc", notes.len() as u64, 0, true),
                            notes.as_bytes(),
                        );
                        write(
                            &mut out,
                            &file("Bad/song.ogg", junk.len() as u64, 0, true),
                            &junk,
                        );
                        write(
                            &mut out,
                            &file("Worse/x.sm", junk.len() as u64, 0, true),
                            &junk,
                        );
                        let fetched = PluginMessage::Fetched {
                            op,
                            delivery: Delivery::Files {
                                files: 3,
                                bytes: notes.len() as u64 + 2 * junk.len() as u64,
                            },
                        };
                        write(&mut out, &fetched, &[]);
                    }
                    "huge-fetch" => {
                        let chunk = vec![0u8; 1 << 20];
                        let size = 1u64 << 30;
                        let mut at = 0;
                        loop {
                            if let Ok(AppMessage::Cancel { op: c }) = rx.try_recv()
                                && c == op
                            {
                                let failed = PluginMessage::Failed {
                                    op,
                                    code: FailCode::Cancelled,
                                    detail: None,
                                };
                                write(&mut out, &failed, &[]);
                                break;
                            }
                            write(&mut out, &file("Huge/song.ogg", size, at, false), &chunk);
                            at += chunk.len() as u64;
                        }
                    }
                    _ => {}
                }
            }
            AppMessage::Open { .. } | AppMessage::Browse { .. } | AppMessage::Hello { .. } => {}
        }
    }
}

/// A whole snapshot of one song, `s-1`, written into `store`'s `good/`.
fn good_snapshot(out: &mut impl Write, op: OpId, store: &std::path::Path) {
    let dir = store.join("good/s-1");
    let _ = std::fs::create_dir_all(&dir);
    for (path, bytes) in ddi_source_test_plugins::song_files(".", 1) {
        let name = path.rsplit('/').next().unwrap_or(&path);
        let _ = std::fs::write(dir.join(name), bytes);
    }
    write(
        out,
        &PluginMessage::SnapshotBegin { op, revision: None },
        &[],
    );
    let song = PluginMessage::SnapshotSong {
        op,
        song: ManagedSong {
            id: "s-1".into(),
            folder: "good/s-1".into(),
            pack: None,
        },
    };
    write(out, &song, &[]);
    write(out, &PluginMessage::SnapshotEnd { op, count: 1 }, &[]);
}

/// A snapshot as large as one may be, its songs' folders those the test
/// made ([`ddi_source_test_plugins::big_folder`]), then `sent` made in
/// `data` once the host's supervisor has taken the snapshot's end, and so
/// admits it: written after three chunks of a file of the fetch `held`.
/// The host's reader has two messages waiting and one in hand at most, and
/// a chunk is larger than what a pipe and the reader's buffer hold, so the
/// third is written only once the end before them is taken.
fn big_snapshot(out: &mut impl Write, op: OpId, held: OpId, data: &std::path::Path) {
    let n = ddi_source_protocol::limits::MAX_MANAGED_SONGS;
    write(
        out,
        &PluginMessage::SnapshotBegin { op, revision: None },
        &[],
    );
    for i in 0..n {
        let song = PluginMessage::SnapshotSong {
            op,
            song: ManagedSong {
                id: format!("s-{i}"),
                folder: ddi_source_test_plugins::big_folder(i),
                pack: None,
            },
        };
        write(out, &song, &[]);
    }
    let end = PluginMessage::SnapshotEnd {
        op,
        count: n as u32,
    };
    write(out, &end, &[]);
    let chunk = vec![0; ddi_source_protocol::limits::MAX_ATTACHMENT_BYTES];
    for i in 0..3 {
        let file = PluginMessage::File {
            op: held,
            path: "a/held.bin".into(),
            size: 4 * chunk.len() as u64,
            offset: i * chunk.len() as u64,
            last: false,
        };
        write(out, &file, &chunk);
    }
    let _ = std::fs::create_dir_all(data);
    let _ = std::fs::write(data.join("sent"), b"");
}

fn crash() -> ! {
    let mut err = std::io::stderr().lock();
    let _ = err.write_all(&vec![b'X'; 100 << 10]);
    let _ = err.write_all(b"\nboom: crashed on purpose\n");
    let _ = err.flush();
    std::process::exit(101);
}

/// Leaves a child holding the pipes (Unix's `sleep`, which inherits
/// them) for longer than the host's tests wait, then exits.
fn orphan() -> ! {
    #[cfg(unix)]
    let _ = std::process::Command::new("sleep").arg("30").spawn();
    std::process::exit(4);
}
