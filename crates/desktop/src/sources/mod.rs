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
        };
        if let Some(folders) = folders {
            sources.add_this_computer(folders);
        }
        sources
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

/// The host's configuration for this app's folders, or `None` where it
/// The plugin the DanOni importer is (round DN3): given the store the
/// game's built-in importer keeps, which never runs while it is on.
pub const DANONI: &str = "danoni";

/// has none.
pub fn host_config() -> Option<HostConfig> {
    let mut config = HostConfig::new(
        crate::paths::cache_dir()?.join(crate::cache::plan::PLUGINS),
        crate::paths::data_dir()?.join("plugin-data"),
    );
    config.plugin_store = crate::paths::data_dir()?.join("plugin-songs");
    // The DanOni importer as a plugin keeps the store it kept built in:
    // no import moved (round DN3, the maintainer's answer).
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
