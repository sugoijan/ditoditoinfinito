//! Song sources on desktop (plan `source-plugins`): where
//! plugins and what they keep live, `--source-check` (stage 1), and since
//! stage 2 the sources the game holds ([`Sources`]): the host
//! (`ddi_source_host`) with the plugins switched on and "This computer"
//! ([`this_computer`], behind its own switch), the songs they fetch
//! played without importing ([`fetched`]) or imported ([`import`]), and
//! the Find songs page's model ([`find`]), and since stage 3 added to an
//! online room without importing them ([`rooms`]), each as far as its
//! source's level allows ([`Reach`]: played here, added to rooms, or
//! imported; [`fetched::reach`]). A player with the switch off
//! and no plugin switched on gets no host at all: nothing is started,
//! nothing shows, and the start pays reading the switches' file.
//!
//! - the plugins: the data folder's `plugins/<id>/`;
//! - which are switched on: the configuration folder's `plugins.json`
//!   (`ddi_source_host::switches`);
//! - each plugin's own folders, handed to it: the cache folder's
//!   `plugins/<id>/` and the data folder's `plugin-data/<id>/`; and to a
//!   plugin that keeps songs of its own (`managed`), the data folder's
//!   `plugin-songs/<id>/`, the one folder they may be in (listed in song
//!   select as the library's, `crate::library::managed::plugin_songs`;
//!   let go of when it is switched off, the folder untouched);
//! - songs fetched without importing, where memory will not do: the
//!   cache folder's `sources/`, emptied at each start of the window's run
//!   ([`clear_store`]) and when the store is dropped;
//! - songs imported: the data folder's `sources/items/` (and, as written
//!   before round RS, `sources/library/`; [`import`]);
//! - This computer's switch and folders: the desktop's own setting
//!   [`SETTING_KEY`] (never the settings the web shares).

pub mod fetched;
pub mod find;
pub mod import;
pub mod plugins;
pub mod rooms;
mod said;
pub mod this_computer;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ddi_platform::storage::{self, Area};
use serde::{Deserialize, Serialize};

use ddi_source_host::installed::Found;
pub use ddi_source_host::protocol::Reach;
use ddi_source_host::store::{Store, StoreLimits};
use ddi_source_host::switches::Switches;
use ddi_source_host::{Event, Host, HostConfig};

/// This computer's switch and folders, the desktop's own setting.
pub const SETTING_KEY: &str = "ddi.desktop.sources.v1";

/// "This computer": on (off by default, `--sources on|off`) and the
/// folders it searches (chosen on the Find songs page).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Setting {
    #[serde(default)]
    pub this_computer: bool,
    #[serde(default)]
    pub folders: Vec<PathBuf>,
}

impl Setting {
    pub fn load() -> Setting {
        storage::load(Area::Local, SETTING_KEY).unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = storage::save(Area::Local, SETTING_KEY, self);
    }
}

/// `--sources on|off`: This computer's switch, written at once.
pub fn save_switch(on: bool) {
    let mut s = Setting::load();
    if s.this_computer != on {
        s.this_computer = on;
        s.save();
        let _ = storage::flush();
    }
}

/// The song sources the game holds: the host with This computer (where
/// it is on) and the plugins switched on.
pub struct Sources {
    pub host: Host,
    pub this_computer: Option<Arc<this_computer::ThisComputer>>,
    /// The host's events taken each frame ([`Sources::poll_events`]),
    /// kept for an open Find songs page.
    events: std::collections::VecDeque<Event>,
    /// The snapshots the game asked for itself, by operation: their
    /// plugins ([`Sources::snapshot`]).
    snapshots: std::collections::BTreeMap<ddi_source_host::protocol::OpId, String>,
    /// Find songs pages open (each takes the events: [`Sources::finder`]).
    finders: usize,
}

impl Sources {
    /// The sources at the window's start: none where This computer is
    /// off and no plugin is switched on (nothing else is read then).
    /// `wake` wakes the event loop with their news.
    pub fn start(wake: Option<Arc<dyn Fn() + Send + Sync>>) -> Option<Sources> {
        let setting = Setting::load();
        let on = switched_on();
        if !setting.this_computer && on.is_empty() {
            return None;
        }
        let installed = plugins_dir().map(|d| taken(&d)).unwrap_or_default();
        let plugin_on = installed.iter().any(|p| on.contains(p.id()));
        if !setting.this_computer && !plugin_on {
            return None;
        }
        Sources::make(
            installed,
            &on,
            setting.this_computer.then_some(setting.folders),
            wake,
        )
    }

    /// The sources of `installed` (those in `on` switched on), This
    /// computer on `folders` where given, over this app's folders and a
    /// store of fetched songs emptied as it opens: `None` where the app
    /// has no folders.
    pub fn make(
        installed: Vec<ddi_source_host::Installed>,
        on: &BTreeSet<String>,
        folders: Option<Vec<PathBuf>>,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ) -> Option<Sources> {
        let store = Store::open(store_dir()?, StoreLimits::default()).shared();
        Some(Sources::with(host_config()?, installed, on, store, wake, folders))
    }

    /// The sources of `installed` (those in `on` switched on), This
    /// computer on `folders` where given.
    pub fn with(
        config: HostConfig,
        installed: Vec<ddi_source_host::Installed>,
        on: &BTreeSet<String>,
        store: ddi_source_host::SharedStore,
        wake: Option<Arc<dyn Fn() + Send + Sync>>,
        folders: Option<Vec<PathBuf>>,
    ) -> Sources {
        fetched::set_store(Some(store.clone()));
        // Plugins' own caches in use for the rest of the run, before any
        // plugin may start: the cache's cap never takes one from a
        // plugin running (`crate::cache`).
        crate::cache::keep(&config.plugin_cache);
        for own in config.folders.values() {
            crate::cache::keep(&own.cache);
        }
        let mut sources = Sources {
            host: Host::new(config, installed, on, store, wake),
            this_computer: None,
            events: Default::default(),
            snapshots: Default::default(),
            finders: 0,
        };
        if let Some(folders) = folders {
            sources.add_this_computer(folders);
        }
        sources
    }

    /// Asks `plugin` for the songs it keeps ([`Host::snapshot`]), the
    /// game's own operation: its end said in a record where it fails
    /// ([`Sources::poll_events`]), never a page's.
    pub fn snapshot(&mut self, plugin: &str) -> Option<ddi_source_host::protocol::OpId> {
        let op = self.host.snapshot(plugin)?;
        self.snapshots.insert(op, plugin.to_string());
        Some(op)
    }

    /// [`Sources::snapshot`] of every plugin switched on that keeps
    /// songs: how many were asked.
    pub fn snapshot_all(&mut self) -> usize {
        let ids: Vec<String> = self.host.plugins().map(|p| p.id().to_string()).collect();
        ids.iter().filter(|id| self.snapshot(id).is_some()).count()
    }

    /// A Find songs page opened (`true`) or gone: while one is open, the
    /// host's events are kept for it ([`Sources::next_event`]).
    pub fn finder(&mut self, open: bool) {
        if open {
            self.finders += 1;
        } else {
            self.finders = self.finders.saturating_sub(1);
            if self.finders == 0 {
                self.events.clear();
            }
        }
    }

    /// The host's events taken where they happen, each frame, a page open
    /// or not (code review 5, plugins L5: a keeping plugin's failure at
    /// the start or at a switch was never said, and its old events waited
    /// for the next Find songs page): a plugin stopped badly, and a
    /// snapshot the game asked for that failed, said in a record (the
    /// plugin by its id, what happened by its kind); the rest kept for an
    /// open page, else let go of.
    pub fn poll_events(&mut self) {
        while let Some(event) = self.host.try_event() {
            match &event {
                Event::Stopped { plugin, why, .. } if why.strikes() => {
                    ddi_log::warn!(
                        target: "ddi::sources",
                        plugin = %plugin,
                        why = said::stop(why),
                        status = said::status(why),
                        "a plugin stopped"
                    );
                }
                Event::Failed { op, failure, .. } if self.snapshots.contains_key(op) => {
                    let plugin = self.snapshots.remove(op).unwrap_or_default();
                    if !failure.is_cancelled() {
                        ddi_log::warn!(
                            target: "ddi::sources",
                            plugin = %plugin,
                            failure = said::failure(failure),
                            "the songs a plugin keeps not listed"
                        );
                    }
                    continue;
                }
                Event::Managed { op, .. } if self.snapshots.remove(op).is_some() => continue,
                _ => {}
            }
            if self.finders > 0 {
                self.events.push_back(event);
            }
        }
    }

    /// The next of the host's events for an open Find songs page.
    pub fn next_event(&mut self) -> Option<Event> {
        self.poll_events();
        self.events.pop_front()
    }

    /// This computer on `folders` given to the host and held.
    pub fn add_this_computer(&mut self, folders: Vec<PathBuf>) {
        let t = Arc::new(this_computer::ThisComputer::new(folders));
        self.host.add_builtin(t.clone());
        self.this_computer = Some(t);
    }

    /// This computer let go of by the host and gone.
    pub fn remove_this_computer(&mut self) {
        self.host.remove_builtin(this_computer::ID);
        self.this_computer = None;
    }

    /// How far source `id`'s songs may go by its own level (a plugin's
    /// manifest's; This computer's, the player's own files, everything):
    /// an item's metadata may lower it further, never raise it. A source
    /// not known allows play alone.
    pub fn reach(&self, id: &str) -> Reach {
        if id == this_computer::ID {
            return Reach::Keep;
        }
        self.host.reach(id).unwrap_or(Reach::Play)
    }

    /// The sources a player may ask now, in the page's order: This
    /// computer first, then the plugins switched on (by their names).
    /// What source `id` is asked for by its manifest: whether it is
    /// reached by a work's address alone (`input.url` and `fetch`, neither
    /// searching nor browsing: the DanOni importer), and whether it
    /// searches or browses (This computer searches): the search field.
    pub fn asked_by(&self, id: &str) -> (bool, bool) {
        use ddi_source_host::protocol::{Capability, InputKind};
        match self.host.plugins().find(|p| p.id() == id) {
            Some(p) => {
                let m = &p.manifest;
                let finds = m.has(Capability::Search) || m.has(Capability::Browse);
                (
                    !finds
                        && m.has(Capability::Input)
                        && m.has(Capability::Fetch)
                        && m.inputs.contains(&InputKind::Url),
                    finds,
                )
            }
            None => (false, true),
        }
    }

    pub fn offered(&self) -> Vec<(String, Option<String>)> {
        let mut out = Vec::new();
        if self.this_computer.is_some() {
            out.push((this_computer::ID.to_string(), None));
        }
        for p in self.host.plugins() {
            if self.host.is_on(p.id()) {
                let language = ddi_l10n::current().tag;
                out.push((
                    p.id().to_string(),
                    Some(p.manifest.name.get(language).to_string()),
                ));
            }
        }
        out
    }
}

/// The plugins in `plugins`, the folders that are none said in a record
/// each by no name (a person may have typed it), by why alone.
fn taken(plugins: &std::path::Path) -> Vec<ddi_source_host::Installed> {
    ddi_source_host::discover(plugins)
        .into_iter()
        .filter_map(|f| match f {
            Found::Plugin(p) => Some(p),
            Found::Refused { problem, .. } => {
                ddi_log::warn!(
                    target: "ddi::sources",
                    problem = said::refused(&problem),
                    "a folder in plugins/ is no plugin"
                );
                None
            }
        })
        .collect()
}

/// The plugins' folder, in the data folder.
pub fn plugins_dir() -> Option<PathBuf> {
    crate::paths::data_dir().map(|d| d.join("plugins"))
}

/// The switches' file, in the configuration folder.
pub fn switches_path() -> Option<PathBuf> {
    crate::paths::config_dir().map(|c| c.join(ddi_source_host::switches::FILE))
}

/// The plugins switched on, as the switches' file says.
pub fn switched_on() -> BTreeSet<String> {
    switches_path()
        .map(|p| Switches::read(&p).on)
        .unwrap_or_default()
}

/// Fetched songs' folder, in the cache folder.
pub fn store_dir() -> Option<PathBuf> {
    crate::paths::cache_dir().map(|c| c.join(crate::cache::plan::SOURCES))
}

/// The plugin the DanOni importer is (round DN3): given the store the
/// game's built-in importer kept, which the game no longer has.
pub const DANONI: &str = "danoni";

/// The host's configuration for this app's folders, or `None` where it
/// has none.
pub fn host_config() -> Option<HostConfig> {
    let mut config = HostConfig::new(
        crate::paths::cache_dir()?.join(crate::cache::plan::PLUGINS),
        crate::paths::data_dir()?.join("plugin-data"),
    );
    config.plugin_store = crate::paths::data_dir()?.join("plugin-songs");
    // The DanOni importer as a plugin keeps the store it kept built in:
    // no import moved (round DN3, the maintainer's answer), and a player
    // who imported with the built-in importer finds those songs again
    // with the plugin, under the same ids.
    let danoni = crate::paths::data_dir()?.join("danoni");
    config.folders.insert(
        DANONI.into(),
        ddi_source_host::PluginFolders {
            cache: crate::paths::cache_dir()?.join(crate::cache::plan::DANONI),
            data: danoni.clone(),
            store: danoni,
        },
    );
    config.app_version = env!("CARGO_PKG_VERSION").into();
    config.language = ddi_l10n::current().tag.to_string();
    config.legacy = crate::library::legacy_text;
    config.more = crate::library::item_songs;
    Some(config)
}

/// Fetched songs a run left (one that ended without its exit): deleted
/// by the folder's one app at its start, as rooms' songs are.
pub fn clear_store() {
    let Some(dir) = store_dir() else {
        return;
    };
    match crate::cache::discard(&dir) {
        Ok(true) => ddi_log::info!(
            target: "ddi::sources",
            folder = %crate::logging::relative(&dir),
            "songs fetched before deleted"
        ),
        Ok(false) => {}
        Err(e) => ddi_log::warn!(
            target: "ddi::sources",
            folder = %crate::logging::relative(&dir),
            error = %e.kind(),
            "songs fetched before were not deleted"
        ),
    }
}

/// `--source-check`: lists the installed plugins (their manifests, their
/// executables' SHA-256, whether they are switched on), then starts each,
/// switched on or not (the person asked), and says what it declared, as
/// one JSON document on stdout. No window, no sound, nothing fetched. The
/// exit status: 0 when every plugin found started, 1 otherwise.
pub fn check() -> i32 {
    let (Some(plugins), Some(mut config)) = (plugins_dir(), host_config()) else {
        eprintln!("source check: no data folder");
        return 1;
    };
    let on = switched_on();
    let found = ddi_source_host::discover(&plugins);
    let mut listed = Vec::new();
    let mut installed = Vec::new();
    let mut ok = true;
    for f in found {
        match f {
            Found::Plugin(p) => {
                let m = &p.manifest;
                listed.push(serde_json::json!({
                    "id": m.id,
                    "name": m.name,
                    "publisher": m.publisher,
                    "version": m.version,
                    "homepage": m.homepage,
                    "protocol": m.protocol,
                    "capabilities": m.capabilities,
                    "inputs": m.inputs,
                    "reach": m.reach,
                    "attribution": m.attribution,
                    "dir": p.dir,
                    "executable": p.executable,
                    "sha256": p.sha256,
                    "on": on.contains(&m.id),
                }));
                installed.push(p);
            }
            Found::Refused { dir, problem } => {
                ok = false;
                listed.push(serde_json::json!({
                    "dir": dir,
                    "refused": format!("{problem:?}"),
                }));
            }
        }
    }
    // A store of its own: the check runs beside an open app, whose
    // `sources/` it must not empty.
    let Some(scratch) = crate::paths::cache_dir()
        .map(|c| c.join(format!("{}{}", crate::cache::plan::SOURCE_CHECK, std::process::id())))
    else {
        return 1;
    };
    config.timeouts.idle = Duration::from_secs(5);
    let ids: BTreeSet<String> = installed.iter().map(|p| p.id().to_string()).collect();
    let store = Store::open(scratch, StoreLimits::default()).shared();
    let mut host = Host::new(config.clone(), installed, &ids, store, None);
    let mut started = BTreeSet::new();
    for id in &ids {
        if host.start(id) {
            started.insert(id.clone());
        }
    }
    let mut reports = std::collections::BTreeMap::new();
    let deadline = Instant::now() + config.timeouts.hello + Duration::from_secs(5);
    while reports.len() < started.len() && Instant::now() < deadline {
        match host.wait_event(Duration::from_millis(100)) {
            Some(Event::Ready { plugin, accepted }) => {
                let filters: Vec<&str> = accepted.filters.iter().map(|f| f.id.as_str()).collect();
                reports.insert(
                    plugin,
                    serde_json::json!({
                        "ready": true,
                        "protocol": accepted.protocol,
                        "capabilities": accepted.capabilities,
                        "inputs": accepted.inputs,
                        "filters": filters,
                    }),
                );
            }
            Some(Event::Stopped {
                plugin,
                why,
                diagnostics,
                ..
            }) => {
                reports.entry(plugin).or_insert_with(|| {
                    serde_json::json!({
                        "ready": false,
                        "stopped": format!("{why:?}"),
                        "diagnostics": diagnostics,
                    })
                });
            }
            _ => {}
        }
    }
    host.shutdown();
    for entry in &mut listed {
        let Some(id) = entry.get("id").and_then(|i| i.as_str()).map(str::to_string) else {
            continue;
        };
        let report = reports.remove(&id).unwrap_or_else(|| {
            serde_json::json!({"ready": false, "stopped": "no answer in time"})
        });
        ok &= report["ready"] == true;
        entry["started"] = report;
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "folder": plugins,
            "platform": ddi_source_host::installed::platform(),
            "protocols": ddi_source_host::protocol::VERSIONS,
            "plugins": listed,
        }))
        .unwrap_or_default()
    );
    i32::from(!ok)
}

/// A source's level as the game's screens and a play's origin have it.
pub fn shown_reach(reach: Reach) -> ddi_ui::state::history::OriginReach {
    use ddi_ui::state::history::OriginReach as Shown;
    match reach {
        Reach::Play => Shown::Play,
        Reach::Rooms => Shown::Rooms,
        Reach::Keep => Shown::Keep,
    }
}

/// A level a play's origin kept, as the sources have it.
pub fn reach_kept(reach: ddi_ui::state::history::OriginReach) -> Reach {
    use ddi_ui::state::history::OriginReach as Shown;
    match reach {
        Shown::Play => Reach::Play,
        Shown::Rooms => Reach::Rooms,
        Shown::Keep => Reach::Keep,
    }
}

#[cfg(all(test, unix))]
mod events_tests {
    use super::*;

    /// A keeping plugin whose program dies at once (no Hello): installed
    /// in `root`'s `plugins/`.
    fn dying(root: &std::path::Path) -> ddi_source_host::Installed {
        use std::os::unix::fs::PermissionsExt;
        let dir = root.join("plugins/dying");
        let bin = dir.join("bin").join(ddi_source_host::installed::platform());
        std::fs::create_dir_all(&bin).unwrap();
        std::fs::write(
            dir.join("plugin.toml"),
            "id = \"dying\"\nname = { en = \"Dying\" }\npublisher = \"Tests\"\nversion = \"1.0.0\"\nprotocol = [1]\nexecutable = \"dying\"\ncapabilities = [\"fetch\", \"managed\"]\ninputs = []\nreach = \"keep\"\n",
        )
        .unwrap();
        let exe = bin.join("dying");
        std::fs::write(&exe, "#!/bin/sh\nexit 3\n").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        match ddi_source_host::discover(&root.join("plugins")).pop() {
            Some(Found::Plugin(p)) => p,
            other => panic!("{other:?}"),
        }
    }

    /// A keeping plugin failing the snapshot the game asks for itself (at
    /// the start, at a switch, at Look again) is said where it happens,
    /// no Find songs page open: the plugin stopped, the songs it keeps not
    /// listed, by its id and their kinds (code review 5, plugins L5); its
    /// events wait for no page; an open page is handed what is not the
    /// game's own.
    #[test]
    fn a_keeping_plugin_failing_its_snapshot_is_said_with_no_page_open() {
        let root = std::env::temp_dir().join(format!("ddi-source-events-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let installed = dying(&root);
        let mut config = HostConfig::new(root.join("cache/plugins"), root.join("data/plugin-data"));
        config.app_version = "test".into();
        let store = Store::open(root.join("cache/sources"), StoreLimits::default()).shared();
        let on: BTreeSet<String> = ["dying".to_string()].into();
        let mut s = Sources {
            host: Host::new(config, vec![installed], &on, store, None),
            this_computer: None,
            events: Default::default(),
            snapshots: Default::default(),
            finders: 0,
        };
        let cap = ddi_log::testing::capture("ddi::sources=debug");
        let said = |cap: &ddi_log::testing::Capture, message: &str| -> Vec<Vec<(String, String)>> {
            cap.records()
                .iter()
                .filter(|r| r.message == message)
                .map(|r| {
                    r.fields
                        .iter()
                        .map(|(n, _)| {
                            (
                                n.to_string(),
                                ddi_log::testing::text(r, n).unwrap_or_default(),
                            )
                        })
                        .collect()
                })
                .collect()
        };
        let until = |s: &mut Sources, cap: &ddi_log::testing::Capture, n: usize| {
            let deadline = Instant::now() + Duration::from_secs(60);
            while said(cap, "the songs a plugin keeps not listed").len() < n {
                assert!(Instant::now() < deadline, "never said: {:?}", cap.records());
                s.poll_events();
                std::thread::sleep(Duration::from_millis(20));
            }
        };
        assert_eq!(s.snapshot_all(), 1);
        until(&mut s, &cap, 1);
        let stopped = said(&cap, "a plugin stopped");
        assert_eq!(stopped.len(), 1, "{:?}", cap.records());
        assert_eq!(stopped[0][0], ("plugin".to_string(), "dying".to_string()));
        assert_eq!(stopped[0][1], ("why".to_string(), "Crashed".to_string()));
        assert_eq!(
            said(&cap, "the songs a plugin keeps not listed")[0],
            [
                ("plugin".to_string(), "dying".to_string()),
                ("failure".to_string(), "Crashed".to_string())
            ]
        );
        assert!(s.next_event().is_none(), "nothing waits for a page");
        // A page open: what is not the game's own is handed to it.
        s.finder(true);
        assert!(s.snapshot("dying").is_some());
        until(&mut s, &cap, 2);
        let mut handed = Vec::new();
        while let Some(e) = s.next_event() {
            handed.push(e);
        }
        assert!(
            matches!(handed.as_slice(), [Event::Stopped { plugin, .. }] if plugin == "dying"),
            "{handed:?}"
        );
        s.finder(false);
        s.host.shutdown();
        let _ = std::fs::remove_dir_all(&root);
    }
}
