//! The importer as a song source plugin (round DN3): the game's
//! `ddi-source-protocol` through the SDK, started with no arguments by
//! the game's plugin host from its folder `danoni/` (`plugin.toml`, the
//! program in `bin/<platform>/`, the runtime in `runtime/`).
//!
//! - `input.url`: a work's address opens as a scope the game then fetches
//!   as an item (it neither searches nor browses);
//! - `fetch`: the import, the same as the old protocol's (the same
//!   request, runtime, worker sandbox, network limits and checks), kept
//!   in the store and answered `managed`: the ids of its songs new or
//!   changed, and how many were there already as they are;
//! - `managed`: the store's catalog as snapshots, each song's folder
//!   named relative to the store the game gives the plugin, the
//!   catalog's revision as the snapshot's.
//!
//! The store is the one the old protocol keeps: the game gives the plugin
//! `danoni` its folder (`library/` inside it), and its cache folder
//! (`network/` and `staging/` inside it). The old protocol stays
//! (`--stdio`) until the game's own client of it goes (round DN4).

use crate::job::{self, ProgressView};
use ddi_danoni_export::{
    import_host::{Decision, Operation, Outcome as Installed},
    import_job,
    managed_store::Store,
    native,
    network::{NetworkCancel, RobotsPolicy},
    runtime::Installation,
};
use ddi_importer_protocol::Stage;
use ddi_source_sdk::protocol::limits::{MAX_ITEM_TEXT_CHARS, MAX_SONGS};
use ddi_source_sdk::{
    Capability, Context, Delivery, FailCode, Failure, Fetch, Info, Input, InputKind, ManagedSong,
    Opened, Outcome, Snapshot, Source, Step,
};
use std::{
    collections::{BTreeMap, VecDeque},
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// The plugin's id: the game gives the plugin of this id the store the
/// importer kept before it was a plugin.
pub const ID: &str = "danoni";

/// The pack of a song its work's page names none for: the one the game's
/// own client of the old protocol lists such songs in.
pub const PACK: &str = "DanOni imports";

/// The store's folder inside the folder the game gives the plugin.
pub const LIBRARY: &str = "library";

/// What the site callback is answered: the game's own client of the old
/// protocol answers the same for every site (a single work, the player's
/// own request).
const SITE_NOTE: &str = "User-triggered single-work desktop import; no site-terms review claimed";

/// How often the game hears from an import that says nothing new (the
/// game stops a plugin silent for 30 seconds), and how soon a cancel
/// reaches the import.
const HEARTBEAT: Duration = Duration::from_secs(5);
const TICK: Duration = Duration::from_millis(100);

/// The addresses opened, the newest last: the game fetches each right
/// after its `Opened`.
const OPENED: usize = 64;

pub struct Plugin {
    runtime: PathBuf,
    installation: Mutex<Option<Arc<Installation>>>,
    /// One import or snapshot at a time over the store (the store's own
    /// writer lock refuses a second besides).
    store: Mutex<()>,
    opened: Mutex<(u64, VecDeque<(String, String)>)>,
}

impl Plugin {
    /// The plugin with its runtime in `runtime` (read on its first
    /// import).
    pub fn new(runtime: PathBuf) -> Plugin {
        Plugin {
            runtime,
            installation: Mutex::new(None),
            store: Mutex::new(()),
            opened: Mutex::new((0, VecDeque::new())),
        }
    }

    fn installation(&self) -> Outcome<Arc<Installation>> {
        let mut slot = self.installation.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(i) = slot.as_ref() {
            return Ok(i.clone());
        }
        let loaded = Arc::new(Installation::load(&self.runtime).map_err(|e| {
            Failure::with(
                FailCode::Internal,
                format!(
                    "{}: {}; reinstall the complete plugin folder",
                    e.code, e.message
                ),
            )
        })?);
        *slot = Some(loaded.clone());
        Ok(loaded)
    }

    /// The address a scope this process opened stands for.
    fn address(&self, scope: &str) -> Option<String> {
        let opened = self.opened.lock().unwrap_or_else(|e| e.into_inner());
        opened
            .1
            .iter()
            .find(|(s, _)| s == scope)
            .map(|(_, url)| url.clone())
    }
}

/// The plugin's runtime: `runtime/` in the folder the game starts it in
/// (its plugin folder: the game runs a copy of the program from its cache,
/// so the program's own path says nothing of where the runtime is).
pub fn runtime_here() -> std::io::Result<PathBuf> {
    Ok(std::env::current_dir()?.join("runtime"))
}

/// A work's address as the old protocol takes it: HTTP(S), with a host,
/// no credentials, at most the protocol's input.
fn address_problem(url: &str) -> Option<&'static str> {
    let Ok(parsed) = url::Url::parse(url) else {
        return Some("not an address");
    };
    if !matches!(parsed.scheme(), "http" | "https")
        || parsed.host_str().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Some("enter a complete HTTP(S) work address without credentials");
    }
    None
}

/// The closed step the game words for one of the importer's stages; the
/// counts stay.
fn step(stage: Stage) -> Step {
    match stage {
        Stage::OpeningWork => Step::Resolving,
        Stage::Downloading => Step::Downloading,
        Stage::ReadingCharts => Step::Reading,
        Stage::CheckingCharts
        | Stage::CheckingImport
        | Stage::CheckingFiles
        | Stage::VerifyingCharts
        | Stage::AddingDetails
        | Stage::FinishingChecks
        | Stage::CheckingPrepared
        | Stage::CheckingExisting => Step::Checking,
        Stage::ConvertingMusic
        | Stage::MappingTiming
        | Stage::MakingArtwork
        | Stage::PreparingSongs
        | Stage::FinishingPreparation
        | Stage::SavingPrepared => Step::Converting,
        Stage::PreparingUpdate
        | Stage::SavingDetails
        | Stage::AddingSongs
        | Stage::FinishingImport => Step::Saving,
    }
}

/// The importer's failure as the protocol's code, its own words kept as
/// the detail (`code: words`).
fn failed(code: &str, message: impl std::fmt::Display) -> Failure {
    let kind = match code {
        "request-cancelled" | "host-cancelled" => FailCode::Cancelled,
        "importer-busy" | "library-store-busy" | "cache-locked" => FailCode::Busy,
        "invalid-url" => FailCode::InvalidInput,
        "unsupported-url" | "unknown-work" | "unsupported-work" | "url-native-no-movie" => {
            FailCode::UnsupportedInput
        }
        "site-terms-denied"
        | "robots-denied"
        | "fetch-denied"
        | "private-network"
        | "request-context-denied" => FailCode::RefusedBySource,
        "request-timeout"
        | "collection-timeout"
        | "index-timeout"
        | "http-error"
        | "dns-error"
        | "dns-empty"
        | "dns-identity"
        | "partial-response"
        | "redirect-loop"
        | "redirect-limit"
        | "tls-root-bundle"
        | "index-unavailable"
        | "robots-unavailable"
        | "site-policy-unavailable" => FailCode::Unreachable,
        "network-byte-limit"
        | "file-size-limit"
        | "asset-limit"
        | "cache-body-limit"
        | "collection-limit"
        | "collection-work-limit" => FailCode::TooLarge,
        "changed-source" | "changed-asset" | "changed-artifact" => FailCode::SourceChanged,
        code if code.starts_with("invalid-")
            || code.starts_with("unsupported-")
            || code.starts_with("insufficient-") =>
        {
            FailCode::UnreadableContent
        }
        _ => FailCode::Internal,
    };
    Failure::with(kind, format!("{code}: {message}"))
}

fn old(f: ddi_importer_protocol::Failure) -> Failure {
    failed(&f.code, f.message)
}

fn sdk(e: ddi_danoni_export::Error) -> Failure {
    failed(e.code, e.message)
}

/// `path` with its existing part resolved (links and all): the store's
/// checks refuse a link anywhere above it, and the folder a system names
/// may be reached through one (`/var` on macOS).
fn resolved(path: &Path) -> Outcome<PathBuf> {
    if !path.is_absolute() {
        return Err(Failure::with(
            FailCode::Internal,
            "the game gave a folder that is not absolute",
        ));
    }
    let mut rest = Vec::new();
    let mut at = path;
    loop {
        match at.canonicalize() {
            Ok(real) => {
                return Ok(rest.iter().rev().fold(real, |p, c| p.join(c)));
            }
            Err(_) => {
                let (Some(parent), Some(name)) = (at.parent(), at.file_name()) else {
                    return Err(Failure::with(FailCode::Internal, "no folder of it exists"));
                };
                rest.push(name.to_os_string());
                at = parent;
            }
        }
    }
}

/// The store's folder given by the game, resolved.
fn store_root(cx: &Context) -> Outcome<PathBuf> {
    let store = cx.store().ok_or_else(|| {
        Failure::with(
            FailCode::Internal,
            "the game gave no store: it does not keep a plugin's songs",
        )
    })?;
    let root = resolved(store)?;
    if root
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(Failure::with(FailCode::Internal, "the store has dot parts"));
    }
    Ok(root)
}

/// The import's step as last told, told again every [`HEARTBEAT`]; a
/// cancel passed on to the import within [`TICK`].
struct Pump<'a> {
    cx: &'a Context,
    last: Mutex<ProgressView>,
}

impl Pump<'_> {
    fn tell(&self, view: ProgressView) {
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if *last != view {
            let (stage, counts) = view;
            self.cx
                .progress(step(stage), counts.map(|c| c.0), counts.map(|c| c.1), None);
            *last = view;
        }
    }

    fn again(&self) {
        let (stage, counts) = *self.last.lock().unwrap_or_else(|e| e.into_inner());
        self.cx
            .progress(step(stage), counts.map(|c| c.0), counts.map(|c| c.1), None);
    }
}

/// `work` with the pump running beside it.
fn pumped<T>(
    cx: &Context,
    cancel: &NetworkCancel,
    first: Stage,
    work: impl FnOnce(&Pump) -> T,
) -> T {
    let pump = Pump {
        cx,
        last: Mutex::new((first, None)),
    };
    pump.again();
    let done = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let mut told = Instant::now();
            while !done.load(Ordering::Relaxed) {
                std::thread::sleep(TICK);
                if cx.cancelled() {
                    cancel.cancel();
                }
                if told.elapsed() >= HEARTBEAT {
                    pump.again();
                    told = Instant::now();
                }
            }
        });
        let out = work(&pump);
        done.store(true, Ordering::Relaxed);
        out
    })
}

impl Plugin {
    fn import(
        &self,
        cx: &Context,
        url: &str,
        pump: &Pump,
        cancel: &NetworkCancel,
    ) -> Outcome<Delivery> {
        let installation = self.installation()?;
        cx.check()?;
        let cache = resolved(&cx.dirs().cache)?;
        let (network, staging) = (cache.join("network"), cache.join("staging"));
        for dir in [&network, &staging] {
            job::directory(dir).map_err(old)?;
        }
        let root = store_root(cx)?;
        job::directory(&root).map_err(old)?;
        let library = root.join(LIBRARY);
        let mut store = match std::fs::symlink_metadata(&library) {
            Ok(_) => Store::open(&library),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Store::create(&library),
            Err(e) => {
                return Err(Failure::with(
                    FailCode::Internal,
                    format!("filesystem: {e}"),
                ));
            }
        }
        .map_err(sdk)?;
        store.recover().map_err(sdk)?;
        let staging = staging.join(format!(
            "plugin-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|e| Failure::with(FailCode::Internal, format!("clock: {e}")))?
                .as_nanos()
        ));
        let assets = native::DirectorySource::new(BTreeMap::new()).map_err(sdk)?;
        // As the old protocol's import: the installed runtime, never paths
        // chosen by what was fetched; a single work the player asked for.
        let mut request = installation.request(url, false);
        request.preparation.source.fetch.robots_policy = RobotsPolicy::UserInitiated;
        let outcome = import_job::execute(
            &request,
            &import_job::Services {
                cache: &network,
                worker: &installation.worker,
                assets: &assets,
            },
            &staging,
            &mut store,
            cancel,
            &mut |_site| Ok(SITE_NOTE.to_string()),
            &mut |progress| {
                pump.tell(job::progress_view(progress));
                Ok(())
            },
        );
        drop(store);
        let outcome = outcome.map_err(sdk)?;
        match outcome.installation {
            Installed::Installed { .. } | Installed::Unchanged { .. } => {
                Ok(kept(&outcome.review.plan.operations))
            }
            Installed::NeedsRecovery { reason, .. } => Err(Failure::with(
                FailCode::Internal,
                format!("recovery: {reason}"),
            )),
        }
    }
}

impl Source for Plugin {
    fn info(&self) -> Info {
        Info::new(
            ID,
            env!("CARGO_PKG_VERSION"),
            [Capability::Input, Capability::Fetch, Capability::Managed],
        )
        .inputs([InputKind::Url])
    }

    fn open(&self, _cx: &Context, input: Input) -> Outcome<Opened> {
        if input.kind != InputKind::Url {
            return Err(Failure::new(FailCode::UnsupportedInput));
        }
        let url = input.value.trim();
        if let Some(why) = address_problem(url) {
            return Err(Failure::with(FailCode::InvalidInput, why));
        }
        let mut opened = self.opened.lock().unwrap_or_else(|e| e.into_inner());
        opened.0 += 1;
        let scope = format!("work-{}", opened.0);
        if opened.1.len() == OPENED {
            opened.1.pop_front();
        }
        opened.1.push_back((scope.clone(), url.to_string()));
        Ok(Opened { scope, title: None })
    }

    fn fetch(&self, cx: &Context, item: &str, _out: &mut Fetch) -> Outcome<Delivery> {
        let url = self
            .address(item)
            .ok_or_else(|| Failure::with(FailCode::NotFound, "open the work's address first"))?;
        let Ok(_one) = self.store.try_lock() else {
            return Err(Failure::with(FailCode::Busy, "another import is running"));
        };
        let cancel = NetworkCancel::default();
        pumped(cx, &cancel, Stage::OpeningWork, |pump| {
            self.import(cx, &url, pump, &cancel)
        })
    }

    fn snapshot(&self, cx: &Context) -> Outcome<Snapshot> {
        let root = store_root(cx)?;
        let cancel = NetworkCancel::default();
        pumped(cx, &cancel, Stage::CheckingExisting, |_| {
            // After an import running: told meanwhile, so never silent.
            let _one = loop {
                cx.check()?;
                match self.store.try_lock() {
                    Ok(one) => break one,
                    Err(std::sync::TryLockError::Poisoned(p)) => break p.into_inner(),
                    Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(TICK),
                }
            };
            snapshot_of(&root)
        })
    }
}

/// The store's catalog in `root` (its `library/`) as a snapshot: none
/// where nothing was imported yet.
pub fn snapshot_of(root: &Path) -> Outcome<Snapshot> {
    let library = root.join(LIBRARY);
    match std::fs::symlink_metadata(&library) {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Snapshot {
                revision: None,
                songs: Vec::new(),
            });
        }
        Err(e) => {
            return Err(Failure::with(
                FailCode::Internal,
                format!("filesystem: {e}"),
            ));
        }
    }
    let mut store = Store::open(&library).map_err(sdk)?;
    store.recover().map_err(sdk)?;
    let playback = store.playback_snapshot().map_err(sdk)?;
    let songs = playback
        .songs
        .into_iter()
        .map(|song| {
            let folder = song
                .directory
                .strip_prefix(root)
                .ok()
                .and_then(Path::to_str)
                .ok_or_else(|| {
                    Failure::with(FailCode::Internal, "a song's folder is not in the store")
                })?
                .to_string();
            Ok(ManagedSong {
                id: song.entry.id,
                folder,
                pack: Some(
                    song.pack
                        .unwrap_or_else(|| PACK.to_string())
                        .chars()
                        .take(MAX_ITEM_TEXT_CHARS)
                        .collect(),
                ),
            })
        })
        .collect::<Outcome<Vec<_>>>()?;
    Ok(Snapshot {
        revision: Some(playback.revision),
        songs,
    })
}

/// What an installed (or unchanged) import says the game: every song of
/// the work, each once, new or changed apart from those as they were, so
/// that the game brings back any the player had hidden (the old
/// `restore_ids`), at most what one delivery may say (all of them are in
/// the store's snapshot, which the game lists).
fn kept(operations: &[Operation]) -> Delivery {
    let mut songs = Vec::new();
    let mut unchanged = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for op in operations {
        if !seen.insert(op.id.as_str()) {
            continue;
        }
        match op.decision {
            Decision::Add | Decision::Replace => songs.push(op.id.clone()),
            Decision::Unchanged | Decision::KeepExisting => unchanged.push(op.id.clone()),
        }
    }
    songs.truncate(MAX_SONGS);
    unchanged.truncate(MAX_SONGS - songs.len());
    Delivery::Managed { songs, unchanged }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_kept_import_names_every_song_of_the_work() {
        let op = |id: &str, decision| Operation {
            id: id.into(),
            decision,
            previous_revision_sha256: None,
            revision_sha256: String::new(),
        };
        assert_eq!(
            kept(&[
                op("a", Decision::Add),
                op("b", Decision::Unchanged),
                op("c", Decision::Replace),
                op("d", Decision::KeepExisting),
                op("b", Decision::Unchanged),
            ]),
            Delivery::Managed {
                songs: vec!["a".into(), "c".into()],
                unchanged: vec!["b".into(), "d".into()],
            }
        );
        let decision = |n: usize| match n % 2 {
            0 => Decision::Add,
            _ => Decision::Unchanged,
        };
        let many: Vec<Operation> = (0..MAX_SONGS + 5)
            .map(|n| op(&format!("s{n}"), decision(n)))
            .collect();
        let Delivery::Managed { songs, unchanged } = kept(&many) else {
            unreachable!()
        };
        assert_eq!(songs.len() + unchanged.len(), MAX_SONGS);
    }

    #[test]
    fn a_work_address_is_checked_as_the_old_import_checks_it() {
        for ok in [
            "https://example.invalid/danoni/work.html",
            "http://example.invalid/?a=1",
        ] {
            assert_eq!(address_problem(ok), None, "{ok}");
        }
        for bad in [
            "",
            "example.invalid/work",
            "ftp://example.invalid/work",
            "file:///tmp/work.html",
            "https://user:pass@example.invalid/work",
            "https://user@example.invalid/work",
        ] {
            assert!(address_problem(bad).is_some(), "{bad}");
        }
    }

    /// Every stage the player saw is one of the closed steps; the last
    /// ones, writing into the store, the step that says so.
    #[test]
    fn stages_map_onto_the_closed_steps() {
        assert_eq!(step(Stage::OpeningWork), Step::Resolving);
        assert_eq!(step(Stage::Downloading), Step::Downloading);
        assert_eq!(step(Stage::ReadingCharts), Step::Reading);
        assert_eq!(step(Stage::ConvertingMusic), Step::Converting);
        assert_eq!(step(Stage::VerifyingCharts), Step::Checking);
        assert_eq!(step(Stage::AddingSongs), Step::Saving);
        assert_eq!(step(Stage::FinishingImport), Step::Saving);
    }

    #[test]
    fn the_importers_codes_become_the_protocols_with_its_words() {
        let f = failed("site-terms-denied", "Public-access approval denied");
        assert_eq!(f.code, FailCode::RefusedBySource);
        assert_eq!(
            f.detail.as_deref(),
            Some("site-terms-denied: Public-access approval denied")
        );
        assert_eq!(failed("request-cancelled", "x").code, FailCode::Cancelled);
        assert_eq!(failed("dns-error", "x").code, FailCode::Unreachable);
        assert_eq!(failed("library-store-busy", "x").code, FailCode::Busy);
        assert_eq!(
            failed("invalid-chart", "x").code,
            FailCode::UnreadableContent
        );
        assert_eq!(
            failed("library-needs-recovery", "x").code,
            FailCode::Internal
        );
    }

    #[test]
    fn a_folder_is_resolved_where_it_exists_and_kept_beyond() {
        let base = std::env::temp_dir().canonicalize().unwrap();
        let missing = std::env::temp_dir().join(format!(
            "ddi-danoni-plugin-resolved-{}/a/b",
            std::process::id()
        ));
        assert_eq!(
            resolved(&missing).unwrap(),
            base.join(format!(
                "ddi-danoni-plugin-resolved-{}/a/b",
                std::process::id()
            ))
        );
        assert!(resolved(Path::new("relative")).is_err());
    }
}
