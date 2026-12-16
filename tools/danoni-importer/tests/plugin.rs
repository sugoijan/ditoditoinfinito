//! The importer as a song source plugin (round DN3), its real program run
//! by the game's own plugin host over a store today's code made: the
//! songs it lists are the ones the game's built-in client lists, by id,
//! pack and chart digests. No network, no runtime: the store's songs are
//! the DanOni SDK's synthetic fixtures, installed as its own tests do.

#[path = "../../danoni-dump/rust/tests/support/import_fixture.rs"]
#[allow(dead_code)]
mod fixture;

use ddi_danoni_export::{
    import_host as host,
    import_job::{self, Candidate, Resume},
    managed_store::Store,
    network::NetworkCancel,
};
use ddi_source_host::host::{Event, Failure, Request};
use ddi_source_host::installed::{Found, discover, platform};
use ddi_source_host::protocol::{FailCode, Input, InputKind, OpId};
use ddi_source_host::store::{Store as ItemStore, StoreLimits};
use ddi_source_host::{Host, HostConfig, PluginFolders, Timeouts};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const HELPER: &str = env!("CARGO_BIN_EXE_ddi-danoni-importer");
const LONG: Duration = Duration::from_secs(60);

/// A folder outside any checkout (the store refuses one inside), its
/// links resolved.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ddi-danoni-plugin-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A prepared work written where the store's import reads it.
fn candidate(root: &Path, memory: fixture::Memory) -> Candidate {
    for ((namespace, path), bytes) in memory.files {
        let p = root.join(namespace).join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    Candidate::bind(&root.join("candidate")).unwrap()
}

/// Imports `candidate` into the store at `library` as today's importer
/// does after preparing a work.
fn install(library: &Path, candidate: Candidate) -> host::Outcome {
    let mut store = Store::open(library).unwrap();
    import_job::resume(
        &Resume::new(candidate),
        &mut store,
        &NetworkCancel::default(),
        &mut |_| Ok(()),
    )
    .unwrap()
    .installation
}

/// What a listed song is known by: its id (bests, offsets and hidden
/// songs follow it), its pack, and each chart's digest (the chart's
/// bests follow it).
type Known = BTreeMap<String, (String, Vec<String>)>;

fn digests(entry: &ddi_library::manifest::ManifestEntry) -> Vec<String> {
    entry
        .charts
        .iter()
        .map(|c| format!("{:?}", c.digest))
        .collect()
}

/// The songs as the game's built-in client lists them: the store's
/// playback snapshot, each entry admitted by the library's own adapter
/// (`ddi_library::manifest::admitted_entry`, as the desktop's).
fn built_in(library: &Path) -> Known {
    let store = Store::open(library).unwrap();
    store
        .playback_snapshot()
        .unwrap()
        .songs
        .into_iter()
        .map(|song| {
            let chart = song.entry.chart.to_path(&song.directory).unwrap();
            let text = std::fs::read_to_string(chart).unwrap();
            let entry = ddi_library::manifest::admitted_entry(&song.entry, &text).unwrap();
            let pack = song.pack.unwrap_or_else(|| "DanOni imports".into());
            (entry.id.clone(), (pack, digests(&entry)))
        })
        .collect()
}

/// The helper installed as plugin `danoni` in `plugins` (no runtime:
/// nothing here imports from a site).
fn install_plugin(plugins: &Path) {
    let dir = plugins.join("danoni");
    let bin = dir.join("bin").join(platform());
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::copy(HELPER, bin.join("ddi-danoni-importer")).unwrap();
    std::fs::write(dir.join("plugin.toml"), MANIFEST).unwrap();
}

/// The manifest `build.py plugin` writes (its Python tests hold it to
/// this, byte for byte).
const MANIFEST: &str = r#"id = "danoni"
name = { en = "Dancing☆Onigiri works", ja = "Dancing☆Onigiri の作品" }
publisher = "Dito Dito Infinito"
version = "0.1.0"
protocol = [1]
executable = "ddi-danoni-importer"
capabilities = ["input", "fetch", "managed"]
inputs = ["url"]
reach = "keep"
"#;

/// A host over the plugin, switched on, given the store the importer
/// keeps today (`data/danoni`, its cache `cache/danoni`), as the game
/// gives it.
fn host(root: &Path) -> Host {
    let plugins = root.join("data/plugins");
    install_plugin(&plugins);
    let installed = discover(&plugins)
        .into_iter()
        .map(|f| match f {
            Found::Plugin(p) => p,
            Found::Refused { dir, problem } => panic!("{dir:?}: {problem:?}"),
        })
        .collect();
    let mut config = HostConfig::new(root.join("cache/plugins"), root.join("data/plugin-data"));
    config.app_version = "test".into();
    config.timeouts = Timeouts {
        hello: LONG,
        silence: LONG,
        search: LONG,
        cancel: LONG,
        stop: LONG,
        idle: LONG,
    };
    config.folders.insert(
        "danoni".into(),
        PluginFolders {
            cache: root.join("cache/danoni"),
            data: root.join("data/danoni"),
            store: root.join("data/danoni"),
        },
    );
    let items = ItemStore::open(root.join("cache/sources"), StoreLimits::default()).shared();
    Host::new(
        config,
        installed,
        &BTreeSet::from(["danoni".to_string()]),
        items,
        None,
    )
}

fn until_end(host: &mut Host, op: OpId) -> Vec<Event> {
    let deadline = Instant::now() + LONG;
    let mut out = Vec::new();
    while Instant::now() < deadline {
        let Some(e) = host.wait_event(Duration::from_millis(50)) else {
            continue;
        };
        let ends = e.ends() == Some(op);
        out.push(e);
        if ends {
            return out;
        }
    }
    panic!("{op} did not end: {out:#?}");
}

/// The songs as the plugin lists them: its snapshot, admitted by the
/// host, each folder read by the library's scanner.
fn listed(host: &mut Host) -> Known {
    let op = host.snapshot("danoni").expect("keeps songs");
    let events = until_end(host, op);
    assert!(
        matches!(events.last(), Some(Event::Managed { .. })),
        "{events:#?}"
    );
    let m = host.managed().lock().unwrap();
    m.of("danoni")
        .map(|k| {
            k.songs
                .iter()
                .map(|song| {
                    let read =
                        ddi_source_host::managed::read(song, &ddi_library::legacy::none).unwrap();
                    assert_eq!(read.entry.id, song.id);
                    (
                        read.entry.id.clone(),
                        (read.pack.clone(), digests(&read.entry)),
                    )
                })
                .collect()
        })
        .unwrap_or_default()
}

/// Over a store today's importer made (a work of two songs, one whose
/// page names its pack): the plugin lists the same songs as the built-in
/// client, by the same ids, in the same packs, with the same charts'
/// digests, and changes nothing in it. An empty store lists none.
#[test]
fn the_plugin_lists_what_the_built_in_importer_lists() {
    let root = Scratch(scratch("same"));
    let store = root.0.join("data/danoni");
    std::fs::create_dir_all(&store).unwrap();
    let mut empty = host(&root.0);
    assert!(listed(&mut empty).is_empty(), "nothing imported yet");
    assert!(!store.join("library").exists(), "no store made by a look");
    empty.shutdown();

    let library = store.join("library");
    drop(Store::create(&library).unwrap());
    let (memory, _) = fixture::fixture(&[0, 1], true, "Two songs");
    assert!(matches!(
        install(&library, candidate(&root.0.join("first"), memory)),
        host::Outcome::Installed { added: 2, .. }
    ));
    // Its first song again, its page naming the collection it is in.
    let (mut memory, ready) = fixture::fixture(&[0], true, "Two songs");
    fixture::with_page_pack(&mut memory, &ready, "Collection");
    let outcome = install(&library, candidate(&root.0.join("second"), memory));
    assert!(
        matches!(outcome, host::Outcome::Installed { .. }),
        "{outcome:?}"
    );
    let today = built_in(&library);
    assert!(today.len() >= 2, "{today:#?}");
    assert!(
        today.values().any(|(pack, _)| pack == "Collection"),
        "{today:#?}"
    );
    assert!(
        today.values().any(|(pack, _)| pack == "DanOni imports"),
        "{today:#?}"
    );
    assert!(
        today
            .values()
            .all(|(_, d)| !d.is_empty() && d.iter().all(|d| d != "None")),
        "{today:#?}"
    );
    let catalog = std::fs::read(library.join("catalog.json")).unwrap();

    let mut h = host(&root.0);
    assert_eq!(listed(&mut h), today);
    h.shutdown();
    assert_eq!(
        std::fs::read(library.join("catalog.json")).unwrap(),
        catalog,
        "the store's catalog untouched"
    );
}

/// A work's address opens as a scope; what is not one is refused as the
/// player's input. Fetched where no runtime is installed, the import
/// fails as the plugin's own failure, saying why, and the store is
/// neither made nor touched.
#[test]
fn an_address_opens_and_a_missing_runtime_fails_plainly() {
    let root = Scratch(scratch("open"));
    let mut h = host(&root.0);
    let open = |h: &mut Host, value: &str| {
        let op = h.request(
            "danoni",
            Request::Open(Input {
                kind: InputKind::Url,
                value: value.into(),
            }),
        );
        until_end(h, op).pop().unwrap()
    };
    let scope = match open(&mut h, "https://example.invalid/danoni/work.html") {
        Event::Opened { scope, .. } => scope,
        other => panic!("{other:#?}"),
    };
    for bad in ["not an address", "https://user:pw@example.invalid/w"] {
        assert!(
            matches!(
                open(&mut h, bad),
                Event::Failed {
                    failure: Failure::Plugin {
                        code: FailCode::InvalidInput,
                        ..
                    },
                    ..
                }
            ),
            "{bad}"
        );
    }
    let op = h.request(
        "danoni",
        Request::Fetch {
            item: scope,
            revision: None,
            size: None,
            reach: None,
        },
    );
    match until_end(&mut h, op).pop().unwrap() {
        Event::Failed {
            failure:
                Failure::Plugin {
                    code: FailCode::Internal,
                    detail: Some(detail),
                },
            ..
        } => assert!(detail.contains("plugin folder"), "{detail}"),
        other => panic!("{other:#?}"),
    }
    let op = h.request(
        "danoni",
        Request::Fetch {
            item: "work-404".into(),
            revision: None,
            size: None,
            reach: None,
        },
    );
    assert!(matches!(
        until_end(&mut h, op).pop().unwrap(),
        Event::Failed {
            failure: Failure::Plugin {
                code: FailCode::NotFound,
                ..
            },
            ..
        }
    ));
    h.shutdown();
    assert!(!root.0.join("data/danoni/library").exists());
}
