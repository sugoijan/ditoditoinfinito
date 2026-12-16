//! A well-behaved source that keeps songs in a store of its own (the
//! `managed` delivery), written on the SDK: the `ddi-keeping-source`
//! plugin's whole, in the library so that a test binary elsewhere can run
//! as it.
//!
//! - its store, the folder the game gives (`dirs.store`), holds
//!   `songs/<id>/`, a generated song each; at its first snapshot it puts
//!   two there, `k-1` and `k-2` (a small store);
//! - a snapshot lists every folder in `songs/`, the folder's name its id,
//!   in the pack "Kept songs";
//! - search lists the items it can keep, `keep-1` to `keep-4`; fetching
//!   `keep-<n>` writes song `k-<n>` into the store (again, where it is
//!   there) and answers kept, with its id;
//! - nothing else: no network, every song generated.
//!
//! Installed under another name (its executable's file stem), it says it
//! is that plugin ([`KeeperAs`]).
//!
//! [`ByAddress`] keeps the same songs the way the DanOni importer does
//! (round DN3): it neither searches nor browses; a work's address pasted
//! (`https://songs.invalid/keep-<n>`, `input.url`) opens as the scope
//! `keep-<n>`, which the game then fetches as an item, saving it into
//! the store (`saving`) and answering kept, or as there already,
//! unchanged; `https://songs.invalid/again-<n>` opens `again-<n>`, which
//! writes song `k-<n>` again and answers it as changed.

use std::path::Path;

use crate::song_files;
use ddi_source_sdk::*;

/// The items it can keep.
const ITEMS: u32 = 4;

/// The songs its first snapshot finds kept.
const SEEDED: u32 = 2;

/// The pack its songs are listed in.
pub const PACK: &str = "Kept songs";

/// The keeping source, under `id`.
pub struct KeeperAs(pub &'static str);

/// The keeping source as `keeper`.
pub fn keeper() -> KeeperAs {
    KeeperAs("keeper")
}

fn store(cx: &Context) -> Outcome<&Path> {
    cx.store()
        .ok_or_else(|| Failure::with(FailCode::Internal, "the game gave no store"))
}

/// Song `k-<n>` written into `store`'s `songs/` (its files replaced).
fn keep(store: &Path, n: u32) -> Outcome<String> {
    keep_new(store, n).map(|(id, _)| id)
}

/// [`keep`], and whether the song was not there before.
fn keep_new(store: &Path, n: u32) -> Outcome<(String, bool)> {
    let id = format!("k-{n}");
    let dir = store.join("songs").join(&id);
    let new = !dir.exists();
    std::fs::create_dir_all(&dir)?;
    for (path, bytes) in song_files(".", 40 + n) {
        let name = path.rsplit('/').next().unwrap_or(&path);
        std::fs::write(dir.join(name), bytes)?;
    }
    Ok((id, new))
}

/// Item `keep-<n>` or `again-<n>` ([`ByAddress`]): whether it is written
/// again, and its number.
fn by_address(item: &str) -> Outcome<(bool, u32)> {
    match item.strip_prefix("again-") {
        Some(n) => number(&format!("keep-{n}")).map(|n| (true, n)),
        None => number(item).map(|n| (false, n)),
    }
}

/// The item `keep-<n>`'s number.
fn number(item: &str) -> Outcome<u32> {
    item.strip_prefix("keep-")
        .and_then(|n| n.parse().ok())
        .filter(|n| (1..=ITEMS).contains(n))
        .ok_or_else(|| Failure::new(FailCode::NotFound))
}

/// Every song in the store, seeded with two at the first look.
fn snapshot_of(store: &Path) -> Outcome<Snapshot> {
    let songs_dir = store.join("songs");
    if !songs_dir.exists() {
        for n in 1..=SEEDED {
            keep(store, n)?;
        }
    }
    let mut ids: Vec<String> = std::fs::read_dir(&songs_dir)?
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    ids.sort();
    Ok(Snapshot {
        revision: Some(format!("r{}", ids.len())),
        songs: ids
            .into_iter()
            .map(|id| ManagedSong {
                folder: format!("songs/{id}"),
                id,
                pack: Some(PACK.into()),
            })
            .collect(),
    })
}

fn item(n: u32) -> ItemMeta {
    ItemMeta {
        id: format!("keep-{n}"),
        kind: Some(ItemKind::Song),
        title: format!("Generated Song {}", 40 + n),
        pack: Some(PACK.into()),
        ..ItemMeta::default()
    }
}

impl Source for KeeperAs {
    fn info(&self) -> Info {
        Info::new(
            self.0,
            "1.0.0",
            [Capability::Search, Capability::Fetch, Capability::Managed],
        )
    }

    fn search(&self, _cx: &Context, q: SearchQuery) -> Outcome<Page> {
        let items: Vec<ItemMeta> = (1..=ITEMS)
            .map(item)
            .filter(|i| i.title.to_lowercase().contains(&q.query.to_lowercase()))
            .collect();
        Ok(Page {
            total: Some(items.len() as u64),
            items,
            cursor: None,
        })
    }

    fn fetch(&self, cx: &Context, item: &str, _out: &mut Fetch) -> Outcome<Delivery> {
        let n = number(item)?;
        cx.progress(Step::Converting, None, None, None);
        let id = keep(store(cx)?, n)?;
        Ok(Delivery::Managed {
            songs: vec![id],
            unchanged: Vec::new(),
        })
    }

    fn snapshot(&self, cx: &Context) -> Outcome<Snapshot> {
        snapshot_of(store(cx)?)
    }
}

/// The keeping source as a work's address opens it ([`ByAddress`]): the
/// address of item `keep-<n>`.
pub fn address(n: u32) -> String {
    format!("https://songs.invalid/keep-{n}")
}

/// The address of item `again-<n>` ([`ByAddress`]): song `k-<n>` written
/// again, changed.
pub fn address_again(n: u32) -> String {
    format!("https://songs.invalid/again-{n}")
}

/// The keeping source reached by a work's address alone, under `id`
/// (module docs).
pub struct ByAddress(pub &'static str);

impl Source for ByAddress {
    fn info(&self) -> Info {
        Info::new(
            self.0,
            "1.0.0",
            [Capability::Input, Capability::Fetch, Capability::Managed],
        )
        .inputs([InputKind::Url])
    }

    fn open(&self, _cx: &Context, input: Input) -> Outcome<Opened> {
        let item = input
            .value
            .trim()
            .strip_prefix("https://songs.invalid/")
            .ok_or_else(|| Failure::with(FailCode::InvalidInput, "not a work's address"))?;
        let (again, n) = by_address(item)?;
        let what = if again { "again" } else { "keep" };
        Ok(Opened {
            scope: format!("{what}-{n}"),
            title: Some(Text::en(format!("Generated Song {}", 40 + n))),
        })
    }

    fn fetch(&self, cx: &Context, item: &str, _out: &mut Fetch) -> Outcome<Delivery> {
        let (again, n) = by_address(item)?;
        cx.progress(Step::Saving, Some(1), Some(1), None);
        let (id, new) = keep_new(store(cx)?, n)?;
        Ok(if new || again {
            Delivery::Managed {
                songs: vec![id],
                unchanged: Vec::new(),
            }
        } else {
            Delivery::Managed {
                songs: Vec::new(),
                unchanged: vec![id],
            }
        })
    }

    fn snapshot(&self, cx: &Context) -> Outcome<Snapshot> {
        snapshot_of(store(cx)?)
    }
}
