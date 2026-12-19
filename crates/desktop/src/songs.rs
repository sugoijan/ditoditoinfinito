//! Song select on the library on disk (plan `desktop`, 7.3):
//! the bundled songs and the song folders' (`crate::library`), listed as
//! the web lists its library (`ddi_ui::state::select_view`), with the
//! player's bests from the history in the data folder
//! (`crate::history`). The list shows the cache's songs at once and
//! follows the scan through song select's feed. Song select's calls on
//! desktop: previews from disk, a folder or zips added through the
//! system's picker (read in place), a pack read again, packs and songs
//! taken off the list (files untouched).

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use ddi_library::manifest::ManifestEntry;
use ddi_ui::message::Message;
use ddi_ui::screens::Env;
use ddi_ui::screens::data::{ANNOUNCER_OFF, Notice, SelectData, ShareState, ShareView, SharedView};
use ddi_ui::screens::select::{
    FEED, OpenFn, PlayFn, SelectCall, SelectScreen, SharedFeed, ShellFn,
};
use ddi_ui::state::history::Plays;
use ddi_ui::state::place::MenuPlace;
use ddi_ui::state::select_view::{self, Listed};
use ddi_ui::state::settings::Settings;
use ddi_ui::{Cx, Ui};

use crate::library::{Hidden, LibSong, Library};
use crate::preview::SharedPlayer;

/// What wakes the event loop (news from a thread).
type Wake = Arc<dyn Fn() + Send + Sync>;

/// How often song select gets the history's bests while it keeps changing.
const HISTORY_EVERY: std::time::Duration = std::time::Duration::from_secs(1);

/// What song select, options and the shell share of the library.
pub struct Songs {
    #[cfg(danoni_importer)]
    imports: RefCell<crate::danoni::Imports>,
    pub library: RefCell<Option<Library>>,
    pub plays: Option<Rc<Plays>>,
    /// The plays' stale summaries worked out again (`crate::history`).
    pub rework: RefCell<Option<crate::history::Rework>>,
    pub feed: SharedFeed,
    pub hidden: RefCell<Hidden>,
    /// Folders added for this run only (`--songs`).
    pub extra: RefCell<Vec<PathBuf>>,
    /// Folders just added or read again: what the player hid from them
    /// comes back once the scan has them.
    show_from: RefCell<Vec<PathBuf>>,
    /// The first start's offer was looked at (once a run).
    offered: Cell<bool>,
    /// Song select shows: no screen over it ([`SelectCall::Shown`]).
    pub select_shown: Cell<bool>,
    /// Wakes the event loop (news from a thread).
    pub wake: RefCell<Option<Arc<dyn Fn() + Send + Sync>>>,
    /// Song select's notices (zips refused by the picker).
    notices: RefCell<Vec<Notice>>,
    pub bundled: Vec<ManifestEntry>,
    place: RefCell<MenuPlace>,
    /// The chart song select shows, for the shell to ready its prompt's
    /// diagram's skin ahead (taken each loop).
    pub warm: RefCell<Option<Rc<ddi_ui::screens::prompt_controls::Controls>>>,
    history_seen: Cell<u64>,
    /// When song select last got the history's bests: a change within
    /// [`HISTORY_EVERY`] of it waits (a pass working out stale plays
    /// changes the history every few milliseconds).
    history_sent: Cell<Option<std::time::Instant>>,
    /// How many times song select was sent the list ([`Songs::send`]):
    /// the play history (`crate::play_history`) names its songs again
    /// once it moves.
    pub listing: Cell<u64>,
    /// The options screen while it is open (its song folders' rows).
    pub options: Rc<RefCell<Option<Rc<crate::options::Shared>>>>,
    /// The announcer studio, while it is open.
    pub studio: Rc<RefCell<Option<Rc<crate::studio::Studio>>>>,
    /// What song select asked to play (`crate::play::host` takes it).
    pub play: Rc<RefCell<Option<crate::play::Request>>>,
    /// Song select's autoplay switch.
    pub autoplay: Cell<bool>,
    /// Calibration's tests autoplayed, and how late (`--auto`, `--bias`:
    /// the web's testing parameters).
    pub testing: Cell<(bool, f64)>,
    /// The editor asked for by `--edit SONG [--chart N]`: opened once the
    /// library knows the song ([`Songs::edit_ready`]).
    pub edit: RefCell<Option<(String, usize)>>,
    /// The share its own song select shows (`--shared`, Options' Shares
    /// → Open; `crate::share`, [`shared_screen`]), its songs alone.
    share: RefCell<Option<ShareHost>>,
    /// That screen's feed (the library's song select keeps its own).
    pub share_feed: SharedFeed,
    /// An upload's progress, from its thread.
    share_upload: RefCell<Option<std::sync::mpsc::Receiver<ShareView>>>,
    /// What the upload token may do, asked for the Share dialog
    /// ([`SelectCall::ShareAccess`]): the token and the server's listing.
    share_access: RefCell<Option<std::sync::mpsc::Receiver<crate::share::ListingAnswer>>>,
    /// The share's download as last sent to the list.
    download_seen: RefCell<Option<crate::share::Download>>,
    /// The song sources the game holds (`crate::sources`): none where
    /// This computer is off and no plugin is switched on.
    pub sources: RefCell<Option<crate::sources::Sources>>,
    /// What wakes the event loop for the sources' news, once
    /// [`Songs::start`] has it (the host is made before).
    sources_wake: Arc<std::sync::Mutex<Option<Wake>>>,
    /// Song sources may be made while the run goes on (the window's run,
    /// [`Songs::with_sources`]): Options → Plugins switching the first one
    /// on ([`Songs::make_sources`]).
    sources_allowed: Cell<bool>,
    /// An online room's song select while it is there: fed the library
    /// and this run's fetched songs again when they change
    /// ([`Songs::room_data_at`], `crate::sources::rooms`).
    room_select: RefCell<Option<RoomSelect>>,
    /// [`Songs::library_keys`] as last worked out, and the library's size
    /// then (worked out again when it changes, or the scan reads it).
    keys: RefCell<Option<(usize, Rc<std::collections::HashSet<String>>)>>,
    /// The store of fetched songs' generation as last seen: an item come
    /// or gone, the history's stale plays look for their charts again (a
    /// found song's play, by its chart's content).
    store_seen: Cell<u64>,
    /// Imports of found items running, finished here whoever watches
    /// ([`Songs::poll_source_imports`]).
    pub source_imports: RefCell<crate::sources::import::Running>,
    /// The songs plugins keep in stores of their own (`managed`), as the
    /// list has them ([`Songs::poll_kept`]).
    kept: RefCell<KeptRead>,
}

/// The plugins' kept songs as read into the library: the host's
/// registry's generation last looked at, each plugin's store as read
/// ([`PluginRead`]), each plugin's store's generation listed, the reads
/// running, each on a thread (what it gives: `None` where it ended
/// without the songs), and the songs a fetch kept to bring back once
/// their store's generation is listed ([`Songs::show_kept`]).
#[derive(Default)]
struct KeptRead {
    seen: Option<u64>,
    plugins: std::collections::BTreeMap<String, PluginRead>,
    listed: std::collections::BTreeMap<String, u64>,
    running: Vec<(String, u64, std::sync::mpsc::Receiver<Option<KeptGot>>)>,
    shown: Vec<(String, u64, Vec<String>)>,
}

/// One plugin's store as read ([`KeptRead`]), all of it let go of with
/// the plugin: its generation read (or being read; `None`: not, or
/// forgotten), its reads lost (their thread ended without the songs, or
/// did not start: the store's generation and how many were lost), and its
/// folders as last read (a folder that reads the same is not read again,
/// `managed::plugin_songs`).
#[derive(Default)]
struct PluginRead {
    read: Option<u64>,
    lost: Option<(u64, u32)>,
    reads: Arc<crate::library::managed::KeptReads>,
}

/// What a read of a plugin's store gives: its songs, and what each
/// folder's read went by.
type KeptGot = (Vec<LibSong>, crate::library::managed::KeptReads);

/// How many times one admission of a plugin's store is read at most: a
/// read lost (its thread ended without the songs, or did not start) is
/// started again on the next look, until this many were.
const KEPT_READS: u32 = 3;

/// The plugins' stores as the host's registry has them
/// (`ddi_source_host::managed`): its generation, and each plugin's
/// store's generation and songs.
struct Stores {
    generation: u64,
    all: Vec<(String, u64, Arc<Vec<ddi_source_host::KeptSong>>)>,
}

impl Stores {
    /// The registry as it is now; `None` where it cannot be read.
    fn of(registry: &ddi_source_host::managed::SharedManaged) -> Option<Stores> {
        let r = registry.lock().ok()?;
        Some(Stores {
            generation: r.generation(),
            all: r
                .all()
                .iter()
                .map(|(p, k)| (p.clone(), k.generation, k.songs.clone()))
                .collect(),
        })
    }

    /// `plugin`'s store's generation, where it has one.
    fn current(&self, plugin: &str) -> Option<u64> {
        self.all
            .iter()
            .find(|(p, ..)| p == plugin)
            .map(|(_, generation, _)| *generation)
    }
}

/// What a look at the plugins' stores found ([`KeptRead::poll`]): the
/// reads done whose store is still the one read (the plugin, its store's
/// generation, its songs), and the plugins let go of.
#[derive(Default)]
struct Polled {
    done: Vec<(String, u64, Vec<LibSong>)>,
    gone: Vec<String>,
}

impl KeptRead {
    /// The reads done taken, a read lost started again (a few times,
    /// [`KEPT_READS`], then said in a record: review 5, R5C, the store
    /// stayed unlisted until its next admission), and each store whose
    /// generation changed read again on a thread of its own (`taken`: the
    /// ids the bundled songs have); `stores` as the registry is now
    /// (`None`: none, or it cannot be read).
    fn poll(
        &mut self,
        stores: Option<&Stores>,
        taken: impl Fn() -> std::collections::HashSet<String>,
        wake: Option<Wake>,
    ) -> Polled {
        let mut polled = Polled::default();
        let current = |plugin: &str| stores.and_then(|s| s.current(plugin));
        // Reads done: kept where the store is still the one read.
        let mut lost: Vec<(String, u64)> = Vec::new();
        let mut i = 0;
        while i < self.running.len() {
            let got = match self.running[i].2.try_recv() {
                Ok(got) => got,
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    i += 1;
                    continue;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => None,
            };
            let (plugin, generation, _) = self.running.remove(i);
            if stores.is_none() {
                // The registry unreadable: not known to be listed, so read
                // again once it can be read (review 6, item 7).
                self.forget(&plugin, generation);
                continue;
            }
            if current(&plugin) != Some(generation) {
                continue;
            }
            match got {
                Some((songs, reads)) => {
                    let p = self.plugins.entry(plugin.clone()).or_default();
                    p.lost = None;
                    p.reads = Arc::new(reads);
                    polled.done.push((plugin, generation, songs));
                }
                None => lost.push((plugin, generation)),
            }
        }
        let Some(stores) = stores else {
            return polled;
        };
        let mut taken_once = None;
        // Lost: started again, a few times.
        for (plugin, generation) in lost {
            let p = self.plugins.entry(plugin.clone()).or_default();
            let tries = match p.lost {
                Some((g, n)) if g == generation => n + 1,
                _ => 1,
            };
            p.lost = Some((generation, tries));
            if tries >= KEPT_READS {
                ddi_log::warn!(
                    target: "ddi::sources",
                    plugin = %plugin,
                    tries,
                    "a plugin's kept songs not read"
                );
                continue;
            }
            if let Some((_, _, songs)) = stores.all.iter().find(|(p, ..)| *p == plugin) {
                let taken = taken_once.get_or_insert_with(&taken).clone();
                self.start(&plugin, generation, songs.clone(), taken, wake.clone());
            }
        }
        if self.seen == Some(stores.generation) {
            return polled;
        }
        self.seen = Some(stores.generation);
        // Let go of.
        polled.gone = (self.plugins.iter())
            .filter(|(p, read)| read.read.is_some() && stores.current(p).is_none())
            .map(|(p, _)| p.clone())
            .collect();
        for plugin in &polled.gone {
            self.plugins.remove(plugin);
        }
        // Changed: read again, off this thread.
        for (plugin, generation, songs) in &stores.all {
            let p = self.plugins.entry(plugin.clone()).or_default();
            if p.read == Some(*generation) {
                continue;
            }
            p.read = Some(*generation);
            let taken = taken_once.get_or_insert_with(&taken).clone();
            self.start(plugin, *generation, songs.clone(), taken, wake.clone());
        }
        polled
    }

    /// `plugin`'s read of `generation` ended unlisted while the registry
    /// could not be read: the store is read again on the next look that
    /// can read it.
    fn forget(&mut self, plugin: &str, generation: u64) {
        if let Some(p) = self.plugins.get_mut(plugin)
            && p.read == Some(generation)
        {
            p.read = None;
        }
        self.seen = None;
    }

    /// `plugin`'s store (`songs`, at `generation`) read on a thread of
    /// its own: a panic in the read ends it without the songs, and a
    /// thread that does not start wakes the loop, so that the next look
    /// finds the read lost.
    fn start(
        &mut self,
        plugin: &str,
        generation: u64,
        songs: Arc<Vec<ddi_source_host::KeptSong>>,
        taken: std::collections::HashSet<String>,
        wake: Option<Wake>,
    ) {
        #[cfg(test)]
        let hook = kept_hook::started(plugin);
        let p = plugin.to_string();
        let before = (self.plugins.get(plugin)).map_or_else(Default::default, |p| p.reads.clone());
        let read = move || {
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                #[cfg(test)]
                if hook == Some(kept_hook::Fail::Die) {
                    panic!("a kept store's read dies (a test's hook)");
                }
                crate::library::managed::plugin_songs(&p, &songs, &taken, &before)
            }))
            .ok()
        };
        #[cfg(test)]
        let spawned = if hook == Some(kept_hook::Fail::Spawn) {
            Err(std::io::Error::other("a test's hook"))
        } else {
            crate::os::spawn_waking("ddi-kept-songs", wake.clone(), read)
        };
        #[cfg(not(test))]
        let spawned = crate::os::spawn_waking("ddi-kept-songs", wake.clone(), read);
        let rx = spawned.unwrap_or_else(|_| {
            if let Some(w) = &wake {
                w();
            }
            std::sync::mpsc::channel().1
        });
        self.running.push((plugin.to_string(), generation, rx));
    }
}

/// Test only: a plugin's store's next reads made to go wrong (their
/// thread dying, or not starting), and the reads started counted, by
/// plugin (each test its own plugin's name).
#[cfg(test)]
mod kept_hook {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    /// How a read goes wrong.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Fail {
        /// Its thread does not start.
        Spawn,
        /// Its thread dies (panics) before it gives the songs.
        Die,
    }

    /// By plugin: the reads to come that go wrong, and the reads started.
    static HOOKS: Mutex<BTreeMap<String, (Vec<Fail>, usize)>> = Mutex::new(BTreeMap::new());

    /// `plugin`'s next `times` reads go wrong as `how`.
    pub fn fail(plugin: &str, how: Fail, times: usize) {
        let mut hooks = HOOKS.lock().unwrap();
        let entry = hooks.entry(plugin.to_string()).or_default();
        entry.0.extend(std::iter::repeat_n(how, times));
    }

    /// A read of `plugin`'s store started: counted, and how it goes wrong.
    pub fn started(plugin: &str) -> Option<Fail> {
        let mut hooks = HOOKS.lock().unwrap();
        let entry = hooks.entry(plugin.to_string()).or_default();
        entry.1 += 1;
        (!entry.0.is_empty()).then(|| entry.0.remove(0))
    }

    /// How many reads of `plugin`'s store were started.
    pub fn reads(plugin: &str) -> usize {
        HOOKS.lock().unwrap().get(plugin).map_or(0, |e| e.1)
    }
}

/// What the player hid of `ids` among `songs` brought back, as importing
/// them again does; whether anything was.
fn show_again(hidden: &RefCell<Hidden>, songs: &[LibSong], ids: &[&str]) -> bool {
    if ids.is_empty() || !hidden.borrow_mut().show_selected(songs, ids) {
        return false;
    }
    hidden.borrow().save();
    true
}

/// An online room's song select as the library feeds it.
struct RoomSelect {
    feed: std::rc::Weak<RefCell<ddi_ui::screens::select::Feed>>,
    place: std::rc::Weak<RefCell<MenuPlace>>,
    /// The fetched songs its My songs was given last, by id, and the
    /// store's generation and the library's size they were read at.
    fetched: Vec<String>,
    read_at: (u64, usize),
}

/// A share being read, or read.
struct ShareHost {
    id: String,
    pack: String,
    expires_at: Option<f64>,
    loading: bool,
    /// Why it could not be read.
    notices: Vec<Notice>,
    rx: Option<
        std::sync::mpsc::Receiver<
            Result<crate::share::LoadedShare, ddi_library::share::ShareError>,
        >,
    >,
}

impl LibSong {
    /// As song select lists it.
    pub(crate) fn listed(&self, removable: bool) -> Listed<'_> {
        Listed {
            entry: &self.entry,
            pack: Some(self.pack.clone()),
            pack_banner: self.pack_banner.as_deref().map(|p| self.root_source(p)),
            banner: self.entry.banner.as_deref().map(|b| self.source(b)),
            background: self.entry.background.as_deref().map(|b| self.source(b)),
            jacket: self.entry.jacket.as_deref().map(|b| self.source(b)),
            cd_title: self.entry.cd_title.as_deref().map(|b| self.source(b)),
            removable,
        }
    }
}

impl Songs {
    pub fn new(extra: Vec<PathBuf>) -> Rc<Songs> {
        // Their noteskins too.
        crate::library::set_extra_folders(&extra);
        let (plays, rework) =
            crate::start_log::span("play history's thread started", crate::history::open).unzip();
        Rc::new(Songs {
            #[cfg(danoni_importer)]
            imports: RefCell::default(),
            library: RefCell::new(None),
            plays,
            rework: RefCell::new(rework),
            feed: SharedFeed::default(),
            hidden: RefCell::new(crate::start_log::span(
                "songs removed from the list read",
                Hidden::load,
            )),
            extra: RefCell::new(extra),
            show_from: RefCell::default(),
            wake: RefCell::default(),
            offered: Cell::new(false),
            select_shown: Cell::new(false),
            notices: RefCell::default(),
            bundled: crate::start_log::span("bundled songs' index read", crate::library::bundled),
            place: RefCell::new(crate::start_log::span(
                "song list's place read",
                MenuPlace::load,
            )),
            warm: RefCell::default(),
            history_seen: Cell::new(u64::MAX),
            history_sent: Cell::new(None),
            listing: Cell::new(0),
            options: Rc::default(),
            studio: Rc::default(),
            play: Rc::default(),
            autoplay: Cell::new(false),
            testing: Cell::new((false, 0.0)),
            edit: RefCell::default(),
            share: RefCell::default(),
            share_feed: SharedFeed::default(),
            share_upload: RefCell::default(),
            share_access: RefCell::default(),
            download_seen: RefCell::default(),
            sources: RefCell::default(),
            sources_wake: Arc::default(),
            sources_allowed: Cell::new(false),
            room_select: RefCell::default(),
            keys: RefCell::default(),
            store_seen: Cell::new(0),
            source_imports: RefCell::default(),
            kept: RefCell::default(),
        })
    }

    /// The song sources made, where any is on (`crate::sources`), woken
    /// through the loop's wake once [`Songs::start`] has it: the window's
    /// run alone (a run without a window, beside an open app, must not
    /// empty the app's store of fetched songs).
    pub fn with_sources(self: Rc<Self>) -> Rc<Self> {
        *self.sources.borrow_mut() = crate::sources::Sources::start(Some(self.sources_wake()));
        self.sources_allowed.set(true);
        self
    }

    /// What wakes the event loop for the sources' news.
    fn sources_wake(&self) -> Arc<dyn Fn() + Send + Sync> {
        let relay = self.sources_wake.clone();
        Arc::new(move || {
            let w = relay.lock().ok().and_then(|w| w.clone());
            if let Some(w) = w {
                w();
            }
        })
    }

    /// The song sources made while the run goes on (the first switched on
    /// in Options → Plugins), where this run may hold them and holds none
    /// yet: `installed`, those in `on` switched on, This computer on
    /// `folders` where given. Nothing is started.
    pub fn make_sources(
        &self,
        installed: Vec<ddi_source_host::Installed>,
        on: &std::collections::BTreeSet<String>,
        folders: Option<Vec<PathBuf>>,
    ) {
        if !self.sources_allowed.get() || self.sources.borrow().is_some() {
            return;
        }
        *self.sources.borrow_mut() =
            crate::sources::Sources::make(installed, on, folders, Some(self.sources_wake()));
        self.hand_over_store();
        // Made after the start: the songs the plugins keep asked for now.
        self.ask_kept();
    }

    /// Whether the built-in importer gave its store up to the plugin
    /// `danoni` ([`Songs::hand_over_store`]).
    pub fn store_given_up(&self) -> bool {
        #[cfg(danoni_importer)]
        {
            self.imports.borrow().yielded()
        }
        #[cfg(not(danoni_importer))]
        false
    }

    /// Never two programs on the DanOni importer's store (round DN3): with
    /// the plugin `danoni` on, the built-in importer gives it up (its
    /// import cancelled, its songs out of the list, its URL tab gone), and
    /// the plugin waits (held, `ddi_source_host::Host::hold`) while the
    /// built-in's helper still runs; switched off (or off for the run),
    /// the store comes back once the plugin's process is gone. Whether
    /// the list changed. Without the built-in importer, nothing to do.
    pub fn hand_over_store(&self) -> bool {
        #[cfg(danoni_importer)]
        {
            use crate::sources::DANONI;
            let mut sources = self.sources.borrow_mut();
            let mut imports = self.imports.borrow_mut();
            let Some(s) = sources.as_mut() else {
                return false;
            };
            let host = &mut s.host;
            let wanted = host.is_on(DANONI) && !host.is_off_for_the_run(DANONI);
            let mut changed = false;
            if wanted && !imports.yielded() {
                ddi_log::info!(
                    target: "ddi::sources",
                    "the DanOni importer's store given to its plugin"
                );
                imports.yield_store();
                if let Some(library) = self.library.borrow_mut().as_mut() {
                    changed |= library.set_managed(Vec::new());
                }
            }
            // Whatever the switch: the plugin never starts while the
            // built-in's helper runs.
            let busy = imports.busy();
            if host.is_held(DANONI) != busy {
                host.hold(DANONI, busy);
            }
            if !wanted && imports.yielded() && !busy && !host.may_run(DANONI) {
                ddi_log::info!(
                    target: "ddi::sources",
                    "the DanOni importer's store taken back from its plugin"
                );
                imports.take_back_store();
                if let Some(wake) = self.wake.borrow().clone() {
                    imports.load(wake);
                }
            }
            changed
        }
        #[cfg(not(danoni_importer))]
        false
    }

    /// Every plugin switched on that keeps songs of its own asked for
    /// them (`ddi_source_host::Host::snapshot_all`): listed once each
    /// snapshot is admitted ([`Songs::poll_kept`]).
    pub fn ask_kept(&self) {
        if let Some(s) = self.sources.borrow_mut().as_mut() {
            let asked = s.snapshot_all();
            if asked > 0 {
                ddi_log::info!(
                    target: "ddi::sources",
                    plugins = asked,
                    "the songs plugins keep asked for"
                );
            }
        }
    }

    /// Every song of an item `plugin` kept in its store (new, changed or
    /// as it was: `Event::Kept`) brought back where the player had hidden
    /// it, as the built-in importer's import does, once the list has the
    /// store as it is now ([`Songs::poll_kept`]).
    pub fn show_kept(&self, plugin: &str, ids: Vec<String>) {
        let generation = self.sources.borrow().as_ref().and_then(|s| {
            let registry = s.host.managed().clone();
            let r = registry.lock().ok()?;
            r.of(plugin).map(|k| k.generation)
        });
        if let Some(generation) = generation
            && !ids.is_empty()
        {
            self.kept
                .borrow_mut()
                .shown
                .push((plugin.to_string(), generation, ids));
        }
    }

    /// Whether songs a fetch kept wait for their store to be listed, to be
    /// brought back ([`Songs::show_kept`]).
    pub fn showing_kept(&self) -> bool {
        !self.kept.borrow().shown.is_empty()
    }

    /// The songs plugins keep (`managed`) as the host last admitted them,
    /// read into the library: a plugin's store read again on a thread of
    /// its own when its snapshot changed, its songs taken out of the list
    /// when it has none now (switched off, gone). Whether the list
    /// changed.
    pub fn poll_kept(&self) -> bool {
        let stores = self
            .sources
            .borrow()
            .as_ref()
            .and_then(|s| Stores::of(s.host.managed()));
        let wake = self.wake.borrow().clone();
        let mut kept = self.kept.borrow_mut();
        let polled = kept.poll(
            stores.as_ref(),
            || self.bundled.iter().map(|e| e.id.clone()).collect(),
            wake,
        );
        let mut changed = false;
        // Reads done: listed.
        for (plugin, generation, songs) in polled.done {
            if let Some(library) = self.library.borrow_mut().as_mut() {
                ddi_log::info!(
                    target: "ddi::sources",
                    plugin = %plugin,
                    songs = songs.len(),
                    "a plugin's kept songs listed"
                );
                changed |= library.set_plugin_songs(&plugin, songs);
                kept.listed.insert(plugin, generation);
            }
        }
        // What a fetch kept, brought back once its store is listed.
        let current = |plugin: &str| stores.as_ref().and_then(|s| s.current(plugin));
        let KeptRead { listed, shown, .. } = &mut *kept;
        shown.retain(|(plugin, generation, ids)| {
            if current(plugin).is_none() {
                return false;
            }
            if listed.get(plugin).is_none_or(|l| l < generation) {
                return true;
            }
            if let Some(library) = self.library.borrow().as_ref() {
                let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
                changed |= show_again(&self.hidden, &library.songs, &ids);
            }
            false
        });
        // Let go of: out of the list at once.
        for plugin in polled.gone {
            kept.listed.remove(&plugin);
            if let Some(library) = self.library.borrow_mut().as_mut() {
                changed |= library.set_plugin_songs(&plugin, Vec::new());
            }
        }
        changed
    }

    /// Whether song select offers Find songs (a source is on).
    pub fn finding(&self) -> bool {
        self.sources
            .borrow()
            .as_ref()
            .is_some_and(|s| !s.offered().is_empty())
    }

    /// Nothing new starts in a source while a play runs, and This
    /// computer's work waits (`ddi_source_host::Host::set_quiet`).
    pub fn sources_quiet(&self, playing: bool) {
        if let Some(s) = self.sources.borrow_mut().as_mut()
            && s.host.is_quiet() != playing
        {
            s.host.set_quiet(playing);
        }
    }

    /// Song select on share `id`'s songs alone: read on a thread, listed
    /// once its songs' charts, music and pictures are in the cache.
    pub fn open_share(&self, id: String) {
        let wake = self.wake.borrow().clone();
        let job = id.clone();
        let progress_wake = wake.clone();
        let rx = crate::os::background("ddi-share", wake, move || {
            let progress = || {
                if let Some(w) = &progress_wake {
                    w();
                }
            };
            crate::share::load(&job, &progress)
        });
        *self.share.borrow_mut() = Some(ShareHost {
            id,
            pack: String::new(),
            expires_at: None,
            loading: true,
            notices: Vec::new(),
            rx: Some(rx),
        });
        // Its screen starts empty, on its first song when they come.
        self.share_feed.borrow_mut().data = Some(self.share_data());
    }

    /// A share is open (its screen shows it).
    pub fn shared(&self) -> bool {
        self.share.borrow().is_some()
    }

    /// The share's screen left: its songs leave the library's registry.
    pub fn close_share(&self) {
        *self.share.borrow_mut() = None;
        if let Some(l) = self.library.borrow_mut().as_mut() {
            l.set_shared(Vec::new());
        }
    }

    /// The headless report's line on the share shown.
    pub fn share_line(&self) -> Option<String> {
        let share = self.share.borrow();
        let s = share.as_ref()?;
        let songs = self
            .library
            .borrow()
            .as_ref()
            .map_or(0, |l| l.shared_songs.len());
        Some(format!(
            "share: {} “{}”, {} songs{}, {}",
            s.id,
            s.pack,
            songs,
            if s.loading { " (still reading)" } else { "" },
            ddi_library::share::expires_in(s.expires_at, now_secs())
                .unwrap_or_else(|| "never expires".into())
        ))
    }

    /// The share's news from its thread: its songs into the library, or
    /// why it could not be read as a notice.
    fn poll_share(&self) -> bool {
        let got = {
            let mut share = self.share.borrow_mut();
            let Some(s) = share.as_mut() else {
                return false;
            };
            match s.rx.as_ref().map(|rx| rx.try_recv()) {
                Some(Ok(r)) => {
                    s.rx = None;
                    s.loading = false;
                    r
                }
                _ => return false,
            }
        };
        match got {
            Ok(loaded) => {
                if let Some(s) = self.share.borrow_mut().as_mut() {
                    s.pack = loaded.pack.clone();
                    s.expires_at = loaded.expires_at;
                }
                if let Some(l) = self.library.borrow_mut().as_mut() {
                    l.set_shared(loaded.songs);
                }
            }
            Err(e) => {
                if let Some(s) = self.share.borrow_mut().as_mut() {
                    s.notices
                        .push(Notice::error(ddi_ui::screens::failures::share_load_text(
                            &e,
                        )));
                }
            }
        }
        true
    }

    /// `f` of the share's screen's list: its songs alone, nothing to
    /// remove.
    fn listed_share<R>(&self, f: impl FnOnce(&[Listed<'_>]) -> R) -> R {
        let library = self.library.borrow();
        let listed: Vec<Listed<'_>> = library
            .as_ref()
            .map(|l| l.shared_songs.iter())
            .into_iter()
            .flatten()
            .map(|s| s.listed(false))
            .collect();
        f(&listed)
    }

    /// The share's screen's data now: its songs, the pack and the time
    /// left, the download's line while it comes; a place of its own (the
    /// library's is not moved).
    pub fn share_data(&self) -> SelectData {
        let settings = Settings::load();
        let empty = ddi_ui::state::history::History::default();
        let history = self.plays.as_ref().map(|p| p.history());
        let mut data = self.listed_share(|songs| {
            select_view::select_data(
                songs,
                &|_| false,
                &settings,
                history.as_deref().unwrap_or(&empty),
                // A share's songs alone: no player model.
                false,
                &MenuPlace::default(),
            )
        });
        if let Some(s) = self.share.borrow().as_ref() {
            data.shared = Some(SharedView::new(s.pack.clone(), s.expires_at, now_secs()));
            data.loading = s.loading;
            data.notices = s.notices.clone();
            // Where the share's download is, quietly.
            if s.loading
                && let Some(line) = crate::share::download_line(&s.id)
            {
                data.notices.push(Notice::quiet(line));
            }
        }
        data.autoplay = self.autoplay.get();
        data
    }

    /// Cancel and drain native jobs without joining a live worker on the UI thread.
    pub fn shutdown(&self) -> bool {
        if let Some(s) = self.sources.borrow_mut().as_mut() {
            s.host.shutdown();
        }
        #[cfg(danoni_importer)]
        {
            self.imports.borrow_mut().shutdown()
        }
        #[cfg(not(danoni_importer))]
        {
            true
        }
    }
    pub fn drained(&self) -> bool {
        #[cfg(danoni_importer)]
        {
            self.imports.borrow().drained()
        }
        #[cfg(not(danoni_importer))]
        {
            false
        }
    }
    pub fn importing(&self) -> bool {
        #[cfg(danoni_importer)]
        {
            self.imports.borrow().busy()
        }
        #[cfg(not(danoni_importer))]
        {
            false
        }
    }

    /// Every folder read: the settings' then this run's.
    pub fn folders(&self) -> Vec<PathBuf> {
        let mut f = crate::library::folders();
        for e in self.extra.borrow().iter() {
            if !f.contains(e) {
                f.push(e.clone());
            }
        }
        f
    }

    /// Every folder the library reads: [`Songs::folders`], then the
    /// songs imported from sources (`crate::sources::import`), which
    /// Options does not list.
    pub fn scanned(&self) -> Vec<PathBuf> {
        let mut f = self.folders();
        for r in crate::sources::import::roots() {
            if !f.contains(&r) {
                f.push(r);
            }
        }
        f
    }

    /// Starts the scan (the cache's list first); `wake` wakes the loop.
    pub fn start(&self, wake: Arc<dyn Fn() + Send + Sync>) {
        *self.wake.borrow_mut() = Some(wake.clone());
        crate::history::set_wake(wake.clone());
        if let Ok(mut w) = self.sources_wake.lock() {
            *w = Some(wake.clone());
        }
        // The importer's catalog: under the window's loader not before the
        // menu has come in (`Songs::start_importer`, round DS-A: its
        // bundle's hash and its helper ran beside the first frame).
        #[cfg(danoni_importer)]
        if !crate::boot::window_run() {
            self.hand_over_store();
            self.imports.borrow_mut().load(wake.clone());
        }
        crate::library::set_preview_wake(wake.clone());
        let library = Library::start(
            self.scanned(),
            crate::library::cache_dir().map(|d| d.join(crate::library::CACHE_FILE)),
            wake,
        );
        *self.library.borrow_mut() = Some(library);
    }

    /// Songs read outside a scan in the list at once, and `remove`d ones
    /// out (a new song made or taken away, `crate::editor::new_song`); a
    /// scan follows.
    pub fn put_songs(&self, songs: Vec<LibSong>, remove: &[String]) {
        if let Some(l) = self.library.borrow_mut().as_mut() {
            l.put_songs(songs, remove);
        }
        self.rescan(Vec::new());
    }

    /// The song and chart `--edit` asked for, once the library knows the
    /// song (or has read every folder without it).
    pub fn edit_ready(&self) -> Option<(String, usize)> {
        let known = self.edit.borrow().as_ref().is_some_and(|(id, _)| {
            crate::library::song(id).is_some() || self.bundled.iter().any(|e| &e.id == id)
        });
        if known || self.listed_all() {
            self.edit.borrow_mut().take()
        } else {
            None
        }
    }

    /// Scans again (`force`: these folders whole).
    /// Imports of found items that ended: the library reads its import
    /// store again for those that succeeded, and their fetched copies are
    /// let go (`crate::sources::import::Running`), the Find songs page
    /// that started them open or not.
    pub fn poll_source_imports(&self) {
        let ok = self.source_imports.borrow_mut().poll();
        if ok.is_empty() {
            return;
        }
        self.rescan(Vec::new());
        if let Some(store) = crate::sources::fetched::store()
            && let Ok(mut s) = store.lock()
        {
            for key in ok {
                s.remove(key);
            }
        }
    }

    pub fn rescan(&self, force: Vec<PathBuf>) {
        let folders = self.scanned();
        if let Some(l) = self.library.borrow_mut().as_mut() {
            l.scan(folders, force, false);
        }
        self.tell_options();
    }

    /// `f` of the library's songs the list shows, in the library's order
    /// (by pack and title): what the player removed left out, a share's
    /// songs too (their screen lists them, [`Songs::share_data`]).
    fn shown<R>(&self, f: impl FnOnce(&[&LibSong]) -> R) -> R {
        let hidden = self.hidden.borrow();
        let library = self.library.borrow();
        let songs: Vec<&LibSong> = library
            .as_ref()
            .map(|l| {
                l.songs
                    .iter()
                    .filter(|s| !hidden.hides(s) && !ddi_library::share::is_shared_id(&s.entry.id))
                    .collect()
            })
            .unwrap_or_default();
        f(&songs)
    }

    /// `f` of the list now: the bundled songs, then the library's by
    /// pack and title, what the player removed left out.
    pub fn listed<R>(&self, f: impl FnOnce(&[Listed<'_>]) -> R) -> R {
        self.shown(|songs| {
            let listed: Vec<Listed<'_>> = self
                .bundled
                .iter()
                .map(Listed::bundled)
                .chain(songs.iter().map(|s| s.listed(true)))
                .collect();
            f(&listed)
        })
    }

    /// The layouts with charts in the list ([`Songs::listed`]'s songs, in
    /// its order).
    pub fn library_styles(&self) -> Vec<ddi_chart::Layout> {
        self.shown(|songs| {
            select_view::library_styles(self.bundled.iter().chain(songs.iter().map(|s| &s.entry)))
        })
    }

    /// The play history's "Go to the song": song select's place moved
    /// to `song`'s chart `chart` in `style`, its pack open, the search
    /// gone (`ddi_ui::state::place::go_to`), and kept.
    pub fn go_to(&self, song: &str, chart: usize, pack: Option<&str>, style: &str) {
        let mut place = self.place.borrow_mut();
        ddi_ui::state::place::go_to(&mut place, song, chart, pack, style);
        place.save();
    }

    /// Song select's data now.
    pub fn data(&self) -> SelectData {
        self.data_at(&self.place.borrow())
    }

    /// [`Songs::data`] without the player model: a lookup of one song (Find
    /// songs adding a library song to a room) reads none, and makes none
    /// (cleanup 7, efficiency 3).
    pub fn lookup_data(&self) -> SelectData {
        self.data_with(&self.place.borrow(), false)
    }

    /// [`Songs::data`] at `place` (a room's song select has its own,
    /// `ddi_ui::state::place::ROOM_KEY`: [`Songs::room_data_at`]).
    pub fn data_at(&self, place: &MenuPlace) -> SelectData {
        let loaded = self.plays.as_ref().is_some_and(|p| p.loaded());
        self.data_with(place, loaded)
    }

    /// The library's songs at `place`, with the player model where
    /// `player` (singleplayer's song select, the history in; a room's has
    /// none: code review 5, spots L2).
    fn data_with(&self, place: &MenuPlace, player: bool) -> SelectData {
        let settings = Settings::load();
        let empty = ddi_ui::state::history::History::default();
        let history = self.plays.as_ref().map(|p| p.history());
        let rereadable = self
            .library
            .borrow()
            .as_ref()
            .map(|l| l.rereadable_packs())
            .unwrap_or_default();
        let mut data = self.listed(|songs| {
            select_view::select_data(
                songs,
                // Managed snapshots are published by imports; only folders re-read.
                &|pack| rereadable.contains(&pack.to_lowercase()),
                &settings,
                history.as_deref().unwrap_or(&empty),
                player,
                place,
            )
        });
        data.loading =
            self.library.borrow().as_ref().is_none_or(|l| l.scanning) || self.importing();
        data.autoplay = self.autoplay.get();
        #[cfg(danoni_importer)]
        self.imports.borrow().view(&mut data.import);
        data
    }

    /// Every song's `song_key` the library and the bundled songs have (a
    /// room's list names a song by it): what is "In your library", and
    /// what a room's fetched songs leave out.
    pub fn library_keys(&self) -> Rc<std::collections::HashSet<String>> {
        let size = self.library.borrow().as_ref().map_or(0, |l| l.songs.len());
        if let Some((n, keys)) = self.keys.borrow().as_ref()
            && *n == size
        {
            return keys.clone();
        }
        let keys = Rc::new(self.work_out_keys());
        *self.keys.borrow_mut() = Some((size, keys.clone()));
        keys
    }

    fn work_out_keys(&self) -> std::collections::HashSet<String> {
        let library = self.library.borrow();
        let songs: Vec<&ManifestEntry> = library
            .as_ref()
            .map(|l| {
                l.songs
                    .iter()
                    .filter(|s| s.fetched.is_none())
                    .map(|s| &s.entry)
                    .collect()
            })
            .unwrap_or_default();
        songs
            .into_iter()
            .chain(self.bundled.iter())
            .filter_map(|e| e.song_key())
            .collect()
    }

    /// The library's songs at `place` for an offline room's song select
    /// (no fetched songs): no player model, as a room's has none.
    pub fn room_library_data_at(&self, place: &MenuPlace) -> SelectData {
        self.data_with(place, false)
    }

    /// An online room's song select's data at `place`: the library's, and
    /// where a song source is on the songs fetched in this run that a room
    /// may be given (`crate::sources::fetched::for_rooms`), in a pack of
    /// their own at the top ("Fetched this session",
    /// `ddi_ui::state::place::FETCHED_PACK`), so that the room's client
    /// knows them (`RoomClient::set_library`) and they can be added from
    /// My songs (plan `source-plugins`, stage 3).
    pub fn room_data_at(&self, place: &MenuPlace) -> SelectData {
        // A room's song select comments on nothing: no player model.
        if !self.finding() {
            return self.data_with(place, false);
        }
        let fetched = crate::sources::fetched::for_rooms(&self.library_keys());
        if fetched.is_empty() {
            return self.data_with(place, false);
        }
        let settings = Settings::load();
        let empty = ddi_ui::state::history::History::default();
        let history = self.plays.as_ref().map(|p| p.history());
        let mut data = self.listed(|songs| {
            let all: Vec<Listed<'_>> = fetched
                .iter()
                .map(|s| Listed {
                    pack: Some(ddi_ui::state::place::FETCHED_PACK.into()),
                    pack_banner: None,
                    ..s.listed(false)
                })
                .chain(songs.iter().cloned())
                .collect();
            select_view::select_data(
                &all,
                &|_| false,
                &settings,
                history.as_deref().unwrap_or(&empty),
                false,
                place,
            )
        });
        data.loading = self.library.borrow().as_ref().is_none_or(|l| l.scanning);
        data.autoplay = self.autoplay.get();
        data
    }

    /// An online room's song select is fed from `feed` at `place` from
    /// now on ([`Songs::send_room`]).
    pub fn feed_room(&self, feed: &SharedFeed, place: &Rc<RefCell<MenuPlace>>) {
        *self.room_select.borrow_mut() = Some(RoomSelect {
            feed: Rc::downgrade(feed),
            place: Rc::downgrade(place),
            fetched: self.room_fetched(),
            read_at: self.room_read_at(),
        });
    }

    /// The store's generation and the library's size: the fetched songs a
    /// room is given move only with them.
    fn room_read_at(&self) -> (u64, usize) {
        let store = crate::sources::fetched::store()
            .and_then(|s| s.lock().ok().map(|s| s.generation()))
            .unwrap_or(0);
        let size = self.library.borrow().as_ref().map_or(0, |l| l.songs.len());
        (store, size)
    }

    /// The fetched songs a room's My songs shows now, by id.
    fn room_fetched(&self) -> Vec<String> {
        if !self.finding() {
            return Vec::new();
        }
        crate::sources::fetched::for_rooms(&self.library_keys())
            .into_iter()
            .map(|s| s.entry.id)
            .collect()
    }

    /// The room's songs kept checked (`crate::sources::rooms::sync`), and
    /// its song select fed again where the library changed (`library`) or
    /// the fetched songs it may be given did; whether it was.
    fn poll_room(&self, ui: &mut Ui, library: bool) -> bool {
        crate::sources::rooms::sync();
        if library {
            *self.keys.borrow_mut() = None;
        }
        let (feed, place) = {
            let select = self.room_select.borrow();
            let Some(r) = select.as_ref() else {
                return false;
            };
            match (r.feed.upgrade(), r.place.upgrade()) {
                (Some(f), Some(p)) => (f, p),
                _ => {
                    drop(select);
                    *self.room_select.borrow_mut() = None;
                    return false;
                }
            }
        };
        let read_at = self.room_read_at();
        let unread = self
            .room_select
            .borrow()
            .as_ref()
            .is_some_and(|r| r.read_at != read_at);
        if !unread && !library {
            return false;
        }
        let fetched = self.room_fetched();
        let moved = self
            .room_select
            .borrow()
            .as_ref()
            .is_some_and(|r| r.fetched != fetched);
        if let Some(r) = self.room_select.borrow_mut().as_mut() {
            r.fetched = fetched;
            r.read_at = read_at;
        }
        if !moved && !library {
            return false;
        }
        let data = self.room_data_at(&place.borrow());
        feed.borrow_mut().data = Some(data);
        ui.broadcast(Message::new(FEED));
        true
    }

    /// The chart `place` shows: its prompt's diagram's skin readied ahead
    /// (the shell's field preview, `Field::warm`).
    pub fn warm_shown(&self, place: &ddi_ui::screens::select::SelectPlace, settings: &Settings) {
        let (Some(song), Some(chart)) = (&place.song, place.chart) else {
            return;
        };
        let library = self.library.borrow();
        let entry = library
            .as_ref()
            .and_then(|l| l.songs.iter().find(|s| s.entry.id == *song))
            .map(|s| &s.entry)
            .or_else(|| self.bundled.iter().find(|e| e.id == *song));
        if let Some(c) = entry
            .and_then(|e| ddi_ui::screens::prompt_controls::Controls::for_chart(e, chart, settings))
        {
            *self.warm.borrow_mut() = Some(Rc::new(c));
        }
    }

    /// Hands song select the list now.
    pub fn send(&self, ui: &mut Ui) {
        self.listing.set(self.listing.get() + 1);
        self.feed.borrow_mut().data = Some(self.data());
        ui.broadcast(Message::new(FEED));
    }

    /// [`Songs::send`] from a screen's input.
    pub fn refresh(&self, cx: &mut Cx) {
        self.listing.set(self.listing.get() + 1);
        self.feed.borrow_mut().data = Some(self.data());
        cx.broadcast(Message::new(FEED));
    }

    /// No first start's offer in this run (one opened from the command
    /// line, `--play`, `--calibrate`: its prompt would be under it).
    pub fn skip_offer(&self) {
        self.offered.set(true);
    }

    /// The first start's offer (`crate::library::offer`): with no song
    /// folder and no answer yet, the other games' song folders found are
    /// offered in a dialog over song select; the answer is kept.
    pub fn offer(self: &Rc<Self>, ui: &mut Ui) {
        use crate::library::offer;
        use ddi_platform::storage::{self, Area};
        if self.offered.replace(true)
            || !self.folders().is_empty()
            || storage::load::<String>(Area::Local, offer::OFFER_KEY).is_some()
        {
            return;
        }
        let Some(bases) = offer::Bases::here() else {
            return;
        };
        let found = offer::find(offer::Os::this(), &bases);
        if found.is_empty() {
            return;
        }
        let shown: Vec<String> = found.iter().map(|p| p.display().to_string()).collect();
        let me = Rc::downgrade(self);
        self.feed.borrow_mut().overlay = Some(Box::new(move |env: &Env, cx: &mut Cx| {
            let answer: ddi_ui::screens::folders_offer::AnswerFn = Rc::new(move |add, _cx| {
                let _ = storage::save(
                    Area::Local,
                    offer::OFFER_KEY,
                    &if add { "added" } else { "declined" },
                );
                if add && let Some(songs) = me.upgrade() {
                    songs.add_folders(found.clone());
                }
            });
            cx.overlay(
                ddi_ui::screens::folders_offer::FoldersOfferDialog::new(env.clone(), shown, answer),
                true,
            );
        }));
        ui.broadcast(Message::new(FEED));
    }

    /// The scan's and the history's news; whether the list was sent.
    pub fn poll(self: &Rc<Self>, ui: &mut Ui) -> bool {
        if self.select_shown.get() {
            self.offer(ui);
        }
        self.poll_source_imports();
        #[cfg(danoni_importer)]
        {
            let news = self.imports.borrow_mut().poll();
            // An import ended after its store went to the plugin `danoni`
            // (cancelled late): its songs are the plugin's to list.
            let yielded = self.imports.borrow().yielded();
            if let Some(news) = news {
                if let (Some(songs), Some(library), false) =
                    (news.songs, self.library.borrow_mut().as_mut(), yielded)
                {
                    crate::start_log::once("importer: its songs listed");
                    library.set_managed(songs);
                    let ids = news.restore.iter().map(String::as_str).collect::<Vec<_>>();
                    show_again(&self.hidden, &library.songs, &ids);
                }
                let data = self.data();
                {
                    let mut feed = self.feed.borrow_mut();
                    feed.import = Some(data.import.clone());
                    feed.data = Some(data);
                }
                ui.broadcast(Message::new(FEED));
            }
            // Build just the import view; rebuilding the complete library each
            // frame is expensive on large song collections.
            if let Some(view) = self.imports.borrow_mut().changed_view() {
                self.feed.borrow_mut().import = Some(view);
                ui.broadcast(Message::new(FEED));
            }
        }
        // An upload's progress to its dialog.
        let uploading = {
            let rx = self.share_upload.borrow();
            let mut last = None;
            if let Some(rx) = rx.as_ref() {
                while let Ok(v) = rx.try_recv() {
                    last = Some(v);
                }
            }
            last
        };
        if let Some(v) = uploading {
            if matches!(v.state, ShareState::Done | ShareState::Failed) {
                *self.share_upload.borrow_mut() = None;
            }
            self.feed.borrow_mut().share = Some(v);
            ui.broadcast(Message::new(FEED));
        }
        // What the upload token may do: the Share dialog's choices.
        let access = self
            .share_access
            .borrow()
            .as_ref()
            .and_then(|rx| rx.try_recv().ok());
        if let Some((token, result)) = access {
            *self.share_access.borrow_mut() = None;
            if let Err(e) = crate::share::told(&token, result) {
                ddi_log::warn!(target: "ddi::share", error = %ddi_session::said::share_error(&e), "what the token may do was not read");
            }
            self.feed.borrow_mut().share_access = true;
            ui.broadcast(Message::new(FEED));
        }
        // The share's songs came, or its download moved: its screen told.
        let shared = self.poll_share();
        let download = self
            .share
            .borrow()
            .as_ref()
            .and_then(|s| crate::share::download(&s.id));
        let moved = self.shared() && self.download_seen.replace(download.clone()) != download;
        if shared || moved {
            self.share_feed.borrow_mut().data = Some(self.share_data());
            ui.broadcast(Message::new(FEED));
        }
        let scanned = self
            .library
            .borrow_mut()
            .as_mut()
            .is_some_and(Library::take);
        // The songs plugins keep, as the list has them now; the DanOni
        // importer's store with the one program on it.
        let handed = self.hand_over_store();
        // The host's events said where they happen, a page open or not.
        if let Some(s) = self.sources.borrow_mut().as_mut() {
            s.poll_events();
        }
        let kept = self.poll_kept() | handed;
        let generation = self.plays.as_ref().map_or(0, |p| p.generation());
        // A change soon after the last one sent waits for its turn
        // (`history_due`), as the web publishes at most once a second.
        let history = generation != self.history_seen.get()
            && self
                .history_due()
                .is_none_or(|at| at <= std::time::Instant::now());
        if history {
            self.history_seen.set(generation);
            self.history_sent.set(Some(std::time::Instant::now()));
        }
        let store = crate::sources::fetched::store()
            .and_then(|s| s.lock().ok().map(|s| s.generation()))
            .unwrap_or(0);
        let fetched = self.store_seen.replace(store) != store;
        if scanned {
            self.show_again();
            self.tell_options();
        }
        if (scanned || fetched || kept)
            && let Some(r) = self.rework.borrow_mut().as_mut()
        {
            r.library_changed();
        }
        let room = self.poll_room(ui, scanned || history || kept);
        if scanned || history || kept {
            self.send(ui);
            return true;
        }
        room
    }

    /// The importer's catalog read once the window's loader has revealed
    /// the menu (`Shell`'s reveal): its bundle hashed in full and its
    /// helper run, on its thread, below the game's priority
    /// (`crate::boot::lower_this_thread`). An import asked for before
    /// starts its own, as before.
    pub fn start_importer(&self) {
        self.hand_over_store();
        #[cfg(danoni_importer)]
        if let Some(wake) = self.wake.borrow().clone() {
            self.imports.borrow_mut().load(wake);
        }
        // And the songs plugins keep, at the same time (plan
        // `source-plugins`, the `managed` delivery).
        self.ask_kept();
    }

    /// Song select has a list to show: the cache's, or a scan's (the
    /// loader waits for it, `crate::boot`).
    pub fn has_list(&self) -> bool {
        self.library.borrow().as_ref().is_some_and(Library::listed)
    }

    /// The library knows its songs (no scan running): the history's
    /// stale plays look for their charts only then.
    fn listed_all(&self) -> bool {
        self.library.borrow().as_ref().is_some_and(|l| !l.scanning)
    }

    /// The history's stale plays worked out again (`crate::history::
    /// Rework`): its thread's answers taken, its next step when due.
    /// `playing` and `shown`: a song's play is on, its prompt, play or
    /// results are up. Before [`Songs::poll`], which sends song select the
    /// bests that changed.
    pub fn rework(&self, playing: bool, shown: bool) {
        let mut rework = self.rework.borrow_mut();
        let (Some(plays), Some(rework)) = (&self.plays, rework.as_mut()) else {
            return;
        };
        let wake = self.wake.borrow().clone();
        rework.poll(plays, playing, shown, self.listed_all(), wake.as_ref());
        // An import's progress and report, to options while it is open.
        if let Some(o) = self.options.borrow().as_ref() {
            let report = rework.take_imported();
            o.set_import(rework.importing(), report, plays.history().len());
        }
    }

    /// Imports the plays of the export at `path` (`crate::history::
    /// Rework::import`); whether it started (none while one runs).
    pub fn import_plays(&self, path: PathBuf) -> bool {
        let mut rework = self.rework.borrow_mut();
        let (Some(plays), Some(rework)) = (&self.plays, rework.as_mut()) else {
            return false;
        };
        let wake = self.wake.borrow().clone();
        rework.import(path, plays, wake.as_ref())
    }

    /// When [`Songs::rework`] has a step to take, or [`Songs::poll`] bests
    /// it held back to send.
    pub fn rework_due(&self) -> Option<std::time::Instant> {
        let history = self.history_due().filter(|_| {
            self.plays.as_ref().map_or(0, |p| p.generation()) != self.history_seen.get()
        });
        let rework = if self.listed_all() {
            self.rework.borrow().as_ref().and_then(|r| r.due())
        } else {
            None
        };
        history.into_iter().chain(rework).min()
    }

    /// When song select may next get the history's bests.
    fn history_due(&self) -> Option<std::time::Instant> {
        self.history_sent.get().map(|t| t + HISTORY_EVERY)
    }

    /// Song `id`'s chart read for its play: its stale plays come first.
    pub fn chart_loaded(&self, id: &str, song: &ddi_chart::Song) {
        if let (Some(plays), Some(rework)) = (&self.plays, self.rework.borrow_mut().as_mut()) {
            rework.chart_loaded(plays, id, song);
        }
    }

    /// What options shows of the folders and the last scan.
    pub fn folders_note(&self) -> String {
        let library = self.library.borrow();
        let Some(l) = library.as_ref() else {
            return String::new();
        };
        use ddi_l10n::msg::options as m;
        let r = &l.report;
        // A line of tags.
        let mut parts: Vec<String> = vec![
            if l.scanning {
                m::folders_songs_reading(l.songs.len())
            } else {
                m::folders_songs(l.songs.len())
            }
            .into(),
        ];
        if !r.failed.is_empty() {
            parts.push(m::folders_failed(r.failed.len()).into());
        }
        if !r.duplicates.is_empty() {
            parts.push(m::folders_duplicates(r.duplicates.len()).into());
        }
        if !r.missing.is_empty() {
            parts.push(m::folders_missing(r.missing.len()).into());
        }
        parts.join(" · ")
    }

    /// The options screen's rows follow the folders.
    pub fn tell_options(&self) {
        if let Some(o) = self.options.borrow().as_ref() {
            o.set_folders(
                self.folders()
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect(),
                self.folders_note(),
            );
        }
    }

    /// Puts back on the list what the player hid from the folders just
    /// added or read again (`show_from`), now the scan has them.
    fn show_again(&self) {
        let from = std::mem::take(&mut *self.show_from.borrow_mut());
        if from.is_empty() {
            return;
        }
        let library = self.library.borrow();
        let Some(l) = library.as_ref() else {
            return;
        };
        let mut hidden = self.hidden.borrow_mut();
        let mut changed = false;
        let mut packs: Vec<&str> = l
            .songs
            .iter()
            .filter(|s| from.iter().any(|f| s.root.starts_with(f)))
            .map(|s| s.pack.as_str())
            .collect();
        packs.sort_unstable();
        packs.dedup();
        for pack in packs {
            changed |= hidden.show_pack(&l.songs, pack);
        }
        if changed {
            hidden.save();
        }
    }

    /// Adds `paths` (folders or zips) to the settings' folders and reads
    /// them; what was hidden from them comes back.
    pub fn add_folders(&self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let mut list = crate::library::folders();
        for p in &paths {
            if !list.contains(p) {
                list.push(p.clone());
            }
        }
        crate::library::set_folders(&list);
        self.show_from.borrow_mut().extend(paths);
        self.rescan(Vec::new());
    }

    /// Takes folder `index` of [`Songs::folders`] off the list (the
    /// settings', or this run's `--songs`); nothing is deleted.
    pub fn remove_folder(&self, index: usize) {
        let Some(path) = self.folders().get(index).cloned() else {
            return;
        };
        let mut list = crate::library::folders();
        if list.contains(&path) {
            list.retain(|p| p != &path);
            crate::library::set_folders(&list);
        }
        self.extra.borrow_mut().retain(|p| p != &path);
        crate::library::set_extra_folders(&self.extra.borrow());
        self.rescan(Vec::new());
    }

    /// Forgets every song folder, what was hidden and the cache (options'
    /// reset; nothing in the folders is deleted).
    pub fn forget_all(&self) {
        crate::library::set_folders(&[]);
        self.extra.borrow_mut().clear();
        crate::library::set_extra_folders(&[]);
        *self.hidden.borrow_mut() = Hidden::default();
        self.hidden.borrow().save();
        if let Some(dir) = crate::library::cache_dir() {
            let _ = std::fs::remove_file(dir.join(crate::library::CACHE_FILE));
            let _ = std::fs::remove_dir_all(dir.join(crate::cache::plan::PREVIEWS));
        }
        self.rescan(Vec::new());
    }

    /// Song select's notices now.
    fn send_notices(&self, cx: &mut Cx) {
        self.feed.borrow_mut().notices = Some(self.notices.borrow().clone());
        cx.broadcast(Message::new(FEED));
    }

    /// Song select's calls.
    pub fn call(self: &Rc<Self>, call: SelectCall, sound: Option<&SharedPlayer>, cx: &mut Cx) {
        match call {
            SelectCall::ImportDanoni { url, offline } => {
                #[cfg(danoni_importer)]
                if let Some(wake) = self.wake.borrow().clone() {
                    self.imports.borrow_mut().start(url, offline, wake);
                    self.hand_over_store();
                    self.feed.borrow_mut().import = Some(self.imports.borrow().current_view());
                    cx.broadcast(Message::new(FEED));
                }
                #[cfg(not(danoni_importer))]
                let _ = (url, offline);
            }
            SelectCall::DanoniOriginDecision {
                request_id,
                allow,
                remember,
            } => {
                #[cfg(danoni_importer)]
                self.imports
                    .borrow_mut()
                    .origin_decision(request_id, allow, remember);
                #[cfg(not(danoni_importer))]
                let _ = (request_id, allow, remember);
            }
            SelectCall::CancelDanoni => {
                #[cfg(danoni_importer)]
                self.imports.borrow().cancel();
            }
            // Its preview stops as it leaves (`SelectCall::Shown`).
            SelectCall::Leave => cx.close(true),
            SelectCall::Selected { song, .. } => {
                if let Some(p) = sound {
                    p.borrow_mut().select(song.as_deref());
                }
                // Its trouble spots worked out off the frame (round S6a).
                if let (Some(plays), Some(rework)) =
                    (&self.plays, self.rework.borrow_mut().as_mut())
                {
                    let wake = self.wake.borrow().clone();
                    rework.spots_for(plays, song.as_deref(), wake.as_ref());
                }
            }
            SelectCall::Volume(volume) => {
                if let Some(p) = sound {
                    p.borrow_mut().set_volume(volume);
                }
            }
            SelectCall::Shown(shown) => {
                self.select_shown.set(shown);
                if let Some(p) = sound {
                    if shown {
                        p.borrow_mut().resume();
                    } else {
                        p.borrow_mut().pause();
                    }
                }
            }
            SelectCall::PickFolder => self.add_folders(crate::os::pick(true)),
            SelectCall::PickFiles => {
                let (zips, other): (Vec<PathBuf>, Vec<PathBuf>) =
                    crate::os::pick(false).into_iter().partition(|p| {
                        p.file_name()
                            .and_then(|n| n.to_str())
                            .is_some_and(|n| ddi_library::zip::archive_stem(n).is_some())
                    });
                if !other.is_empty() {
                    let names: Vec<String> = other
                        .iter()
                        .filter_map(|p| p.file_name())
                        .map(|n| n.to_string_lossy().into_owned())
                        .collect();
                    self.notices.borrow_mut().push(Notice::error(
                        ddi_l10n::msg::notices::only_zips(names.join(", ")),
                    ));
                    self.send_notices(cx);
                }
                self.add_folders(zips);
            }
            SelectCall::Reread(pack) => {
                // That pack read whole, the rest from the cache; hidden
                // songs of it come back.
                let folders = self.scanned();
                if let Some(l) = self.library.borrow_mut().as_mut() {
                    if self.hidden.borrow_mut().show_pack(&l.songs, &pack) {
                        self.hidden.borrow().save();
                    }
                    l.reread_pack(folders, &pack);
                }
                self.tell_options();
            }
            SelectCall::RemovePack(name) => {
                self.hidden.borrow_mut().hide_pack(&name);
                self.hidden.borrow().save();
            }
            SelectCall::RemoveSong(id) => {
                self.hidden.borrow_mut().hide_song(&id);
                self.hidden.borrow().save();
            }
            SelectCall::Place(p) => {
                let mut settings = Settings::cached();
                ddi_ui::state::place::apply(&p, &mut self.place.borrow_mut(), &mut settings);
                self.warm_shown(&p, &settings);
            }
            // A kept play (plan `play-history`, Replays): its
            // replay or its results through the play's host; forgotten.
            SelectCall::WatchPlay(ref id) | SelectCall::ShowPlay(ref id) => {
                let results = matches!(call, SelectCall::ShowPlay(_));
                if let Some(plays) = &self.plays {
                    *self.play.borrow_mut() =
                        Some(crate::play::replays::request(plays, id, results));
                }
            }
            SelectCall::RemovePlay(id) => {
                if let Some(plays) = &self.plays {
                    plays.remove_play(&id, |r| {
                        if let Err(e) = r {
                            ddi_shell::play_log::not_removed(&ddi_session::said::other(&e));
                        }
                    });
                }
            }
            // Songs shared by link (`crate::share`): uploaded on a thread,
            // its progress polled into the dialog.
            SelectCall::Share {
                pack,
                songs,
                expires,
            } => {
                let token = Settings::load().share_token;
                let (tx, rx) = std::sync::mpsc::channel();
                let wake = self.wake.borrow().clone();
                *self.share_upload.borrow_mut() = Some(rx);
                let _ = std::thread::Builder::new()
                    .name("ddi-share-upload".into())
                    .spawn(move || {
                        let tell = |v: &ShareView| {
                            let _ = tx.send(v.clone());
                            if let Some(w) = &wake {
                                w();
                            }
                        };
                        let mut progress = |v: &ShareView| tell(v);
                        let mut view = ShareView {
                            state: ShareState::Uploading,
                            songs: songs.len(),
                            ..Default::default()
                        };
                        match crate::share::upload(&pack, &songs, &expires, &token, &mut progress) {
                            Ok(link) => {
                                view.state = ShareState::Done;
                                view.done_songs = songs.len();
                                view.link = link;
                            }
                            Err(e) => {
                                view.state = ShareState::Failed;
                                view.error = Some(e);
                            }
                        }
                        tell(&view);
                    });
            }
            // What the upload token may do, read on a thread.
            SelectCall::ShareAccess => {
                let token = Settings::load().share_token;
                let wake = self.wake.borrow().clone();
                *self.share_access.borrow_mut() =
                    Some(crate::os::background("ddi-share-access", wake, move || {
                        let result = crate::share::shares_listing(&token);
                        (token, result)
                    }));
            }
            // The editor is opened by `screen`'s calls.
            SelectCall::Open(_)
            | SelectCall::ImportOption(..)
            | SelectCall::Notice(_)
            | SelectCall::Edit { .. }
            | SelectCall::NewSong => {}
        }
    }
}

/// A chart chosen on song select: played (`crate::play::host`),
/// autoplayed when the switch says so, its prompt counting down
/// (`Settings::start_countdown`).
fn play_fn(songs: &Rc<Songs>) -> PlayFn {
    let songs = songs.clone();
    Rc::new(move |song, chart, _env, _cx| {
        let mut request = crate::play::Request::song(&song.id, chart.index, songs.autoplay.get());
        request.backdrop = song.background.clone();
        request.countdown = true;
        *songs.play.borrow_mut() = Some(request);
    })
}

/// Song select's Options: the options on the settings, over it.
pub(crate) fn open_fn(songs: &Rc<Songs>, sound: Option<SharedPlayer>) -> OpenFn {
    open_fn_in(songs, sound, None)
}

/// [`open_fn`] from a room's screens (round ST3): Settings on This room.
pub(crate) fn open_fn_in(
    songs: &Rc<Songs>,
    sound: Option<SharedPlayer>,
    room: Option<ddi_ui::state::room::SharedRoom>,
) -> OpenFn {
    let songs = songs.clone();
    Rc::new(move |env: &Env, cx: &mut Cx| {
        let (screen, shared) =
            crate::options::screen_in(env, sound.clone(), Some(songs.clone()), room.clone());
        *songs.options.borrow_mut() = Some(shared);
        songs.tell_options();
        cx.push(screen);
    })
}

/// Song select on the library: Options opens the options on the
/// settings; a chart chosen is played (`crate::play::host`), autoplayed
/// when the switch says so.
pub fn screen(env: &Env, songs: &Rc<Songs>, sound: Option<SharedPlayer>) -> SelectScreen {
    let play = play_fn(songs);
    let open = open_fn(songs, sound.clone());
    let calls: ShellFn = {
        let (songs, env) = (songs.clone(), env.clone());
        Rc::new(move |call, cx| {
            if matches!(&call, SelectCall::Open(what) if what == "calibrate") {
                cx.push(crate::calibrate::menu(&env, &songs, sound.clone()));
                return;
            }
            // The play history (`crate::play_history`), in song select's
            // place: its Back and Go to the song bring song select back.
            if matches!(&call, SelectCall::Open(what) if what == "history") {
                if let Some(screen) =
                    crate::play_history::screen(&env, &songs, sound.clone(), true)
                {
                    cx.replace(screen);
                }
                return;
            }
            // Find songs (`crate::sources`), while a source is on.
            if matches!(&call, SelectCall::Open(what) if what == "find-songs") {
                if songs.finding() {
                    cx.push(crate::sources::find::screen(
                        &env,
                        &songs,
                        sound.clone(),
                        None,
                    ));
                }
                return;
            }
            // The chart editor (plan `editor`).
            if let SelectCall::Edit { song, chart } = &call {
                match crate::editor::screen(&env, &songs, song, *chart) {
                    Ok(screen) => cx.push(screen),
                    Err(e) => {
                        ddi_log::warn!(
                            target: "ddi::editor",
                            song = %ddi_ui::said::song(song),
                            error = %ddi_ui::said::other(&e),
                            "the editor did not open"
                        )
                    }
                }
                return;
            }
            // A new song from a music file, in the editor.
            if matches!(call, SelectCall::NewSong) {
                match crate::editor::new_song::pick(&env, &songs) {
                    Some(Ok(screen)) => {
                        songs.refresh(cx);
                        cx.push(screen);
                    }
                    Some(Err(e)) => {
                        // By its kind: its words name the music file
                        // picked and the folder made from its title
                        // (round LG3, code review 4); the notice is short.
                        let kind = match &e {
                            ddi_ui::state::editor::new_song::Failure::Music(_) => "its music not decoded",
                            ddi_ui::state::editor::new_song::Failure::Other(_) => "not made",
                        };
                        ddi_log::warn!(target: "ddi::editor", kind, "no new song");
                        songs.notices.borrow_mut().push(Notice::error(
                            ddi_ui::screens::failures::new_song_notice(&e),
                        ));
                        songs.send_notices(cx);
                    }
                    None => {}
                }
                return;
            }
            // The announcer turned off from its notice.
            if matches!(&call, SelectCall::Notice(id) if id == ANNOUNCER_OFF) {
                ddi_ui::screens::data::turn_announcer_off();
                songs
                    .notices
                    .borrow_mut()
                    .retain(|n| n.link.as_ref().is_none_or(|(_, id)| id != ANNOUNCER_OFF));
                songs.send_notices(cx);
                return;
            }
            let rows_change = matches!(
                call,
                SelectCall::RemovePack(_) | SelectCall::RemoveSong(_) | SelectCall::Reread(_)
            );
            songs.call(call, sound.as_ref(), cx);
            if rows_change {
                songs.refresh(cx);
            }
        })
    };
    // That an announcer now speaks, told once.
    let mut settings = Settings::load();
    if settings.take_announcer_notice() {
        settings.save();
        songs.notices.borrow_mut().push(Notice::announcer_on());
    }
    let mut data = songs.data();
    data.notices = songs.notices.borrow().clone();
    let screen = SelectScreen::new(env.clone(), data, None, play, open)
        .with_shell(calls, songs.feed.clone())
        .with_editing()
        // Share… while the hidden switch is on (`crate::share`).
        .with_sharing_if(Settings::load().sharing_on())
        // Find songs… while a song source is on (`crate::sources`).
        .with_finding_by({
            let songs = Rc::downgrade(songs);
            Rc::new(move || songs.upgrade().is_some_and(|s| s.finding()))
        });
    with_plays(screen, songs)
}

/// `screen` with a chart's kept plays (plan `play-history`,
/// Replays), where the history is there.
fn with_plays(screen: SelectScreen, songs: &Songs) -> SelectScreen {
    match &songs.plays {
        Some(plays) => screen.with_plays(ddi_ui::state::history::plays_list(
            plays.clone(),
            Rc::new(crate::play::replays::tz_minutes),
        )),
        None => screen,
    }
}

/// Unix seconds now.
fn now_secs() -> f64 {
    crate::clock::epoch_ms() / 1000.0
}

/// Song select on the share open (`Songs::open_share`): its songs alone,
/// played as the library's are; Back closes the share and leaves (to the
/// screen it was opened over: song select, or Options' Shares).
pub fn shared_screen(env: &Env, songs: &Rc<Songs>, sound: Option<SharedPlayer>) -> SelectScreen {
    let play = play_fn(songs);
    let open = open_fn(songs, sound.clone());
    let calls: ShellFn = {
        let (songs, env) = (songs.clone(), env.clone());
        Rc::new(move |call, cx| match call {
            SelectCall::Leave => {
                songs.close_share();
                songs.call(SelectCall::Leave, sound.as_ref(), cx);
            }
            SelectCall::Open(what) if what == "calibrate" => {
                cx.push(crate::calibrate::menu(&env, &songs, sound.clone()));
            }
            // The share's place is its own: the library's is kept.
            SelectCall::Place(_) => {}
            call @ (SelectCall::Selected { .. }
            | SelectCall::Volume(_)
            | SelectCall::Shown(_)
            | SelectCall::WatchPlay(_)
            | SelectCall::ShowPlay(_)
            | SelectCall::RemovePlay(_)) => songs.call(call, sound.as_ref(), cx),
            _ => {}
        })
    };
    let data = songs
        .share_feed
        .borrow_mut()
        .data
        .take()
        .unwrap_or_else(|| songs.share_data());
    let screen = SelectScreen::new(env.clone(), data, None, play, open)
        .with_shell(calls, songs.share_feed.clone());
    with_plays(screen, songs)
}

/// Song select on songs a source fetched (`crate::sources::find`): `ids`
/// alone, from `source` (its name, for the header's line), played as the
/// library's are without importing them, each play holding its item
/// (`crate::sources::fetched`); Back goes back to Find songs.
pub fn found_screen(
    env: &Env,
    songs: &Rc<Songs>,
    sound: Option<SharedPlayer>,
    source: String,
    ids: Vec<String>,
) -> SelectScreen {
    let play: PlayFn = {
        let songs = songs.clone();
        Rc::new(move |song, chart, _env, _cx| {
            let mut request =
                crate::play::Request::song(&song.id, chart.index, songs.autoplay.get());
            request.backdrop = song.background.clone();
            request.countdown = true;
            request.held = crate::sources::fetched::hold(&song.id);
            *songs.play.borrow_mut() = Some(request);
        })
    };
    let open = open_fn(songs, sound.clone());
    // The item kept while its songs are listed.
    let held: Vec<_> = ids
        .iter()
        .filter_map(|id| crate::sources::fetched::hold(id))
        .take(1)
        .collect();
    let calls: ShellFn = {
        let (songs, env) = (songs.clone(), env.clone());
        Rc::new(move |call, cx| {
            let _ = &held;
            match call {
                SelectCall::Open(what) if what == "calibrate" => {
                    cx.push(crate::calibrate::menu(&env, &songs, sound.clone()));
                }
                // Its place is its own: the library's is kept.
                SelectCall::Place(_) => {}
                call @ (SelectCall::Leave
                | SelectCall::Selected { .. }
                | SelectCall::Volume(_)
                | SelectCall::Shown(_)
                | SelectCall::WatchPlay(_)
                | SelectCall::ShowPlay(_)
                | SelectCall::RemovePlay(_)) => songs.call(call, sound.as_ref(), cx),
                _ => {}
            }
        })
    };
    let data = found_data(songs, source, &ids);
    let screen = SelectScreen::new(env.clone(), data, None, play, open)
        .with_shell(calls, SharedFeed::default());
    with_plays(screen, songs)
}

/// [`found_screen`]'s list: the fetched songs `ids`, as song select
/// lists the library's.
pub fn found_data(songs: &Songs, source: String, ids: &[String]) -> SelectData {
    let settings = Settings::load();
    let empty = ddi_ui::state::history::History::default();
    let history = songs.plays.as_ref().map(|p| p.history());
    let found: Vec<LibSong> = ids
        .iter()
        .filter_map(|id| crate::sources::fetched::song(id))
        .collect();
    let listed: Vec<Listed<'_>> = found.iter().map(|s| s.listed(false)).collect();
    let mut data = select_view::select_data(
        &listed,
        &|_| false,
        &settings,
        history.as_deref().unwrap_or(&empty),
        // A source's found songs alone: no player model.
        false,
        &MenuPlace::default(),
    );
    data.shared = Some(ddi_ui::screens::data::SharedView::found(source));
    data.autoplay = songs.autoplay.get();
    data
}

#[cfg(test)]
mod kept_tests {
    use super::*;
    use std::collections::HashSet;

    const SSC: &str = "#TITLE:Kept;#ARTIST:Someone;#MUSIC:song.ogg;#BPMS:0=120;\n#NOTEDATA:;#STEPSTYPE:dance-single;#DIFFICULTY:Hard;#METER:5;#NOTES:\n1000\n0100\n0010\n0001\n;\n";

    /// A store of `plugin`'s with songs `k-1` and `k-2`, each in a folder
    /// of its own, as the host admits it.
    fn store(plugin: &str) -> (PathBuf, Arc<Vec<ddi_source_host::KeptSong>>) {
        let root =
            std::env::temp_dir().join(format!("ddi-kept-read-{plugin}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["a", "b"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join("song.ssc"), SSC).unwrap();
            std::fs::write(root.join(dir).join("song.ogg"), b"OggS").unwrap();
        }
        let root = root.canonicalize().unwrap();
        let kept = |id: &str, dir: &str| ddi_source_host::KeptSong {
            id: id.into(),
            folder: root.join(dir),
            pack: "Kept".into(),
            store: root.clone(),
        };
        (
            root.clone(),
            Arc::new(vec![kept("k-1", "a"), kept("k-2", "b")]),
        )
    }

    /// The registry with `plugin`'s store alone, at `generation`.
    fn stores(
        plugin: &str,
        generation: u64,
        songs: &Arc<Vec<ddi_source_host::KeptSong>>,
    ) -> Stores {
        Stores {
            generation,
            all: vec![(plugin.to_string(), generation, songs.clone())],
        }
    }

    /// `kept` looked at until no read runs: every read done, by its
    /// store's generation, with its songs.
    fn until_idle_songs(kept: &mut KeptRead, stores: &Stores) -> Vec<(u64, Vec<LibSong>)> {
        let started = std::time::Instant::now();
        let mut done = Vec::new();
        loop {
            let polled = kept.poll(Some(stores), HashSet::new, None);
            done.extend(
                polled
                    .done
                    .into_iter()
                    .map(|(_, generation, songs)| (generation, songs)),
            );
            if kept.running.is_empty() {
                return done;
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(60),
                "a read never ended"
            );
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// [`until_idle_songs`], by its songs' ids.
    fn until_idle(kept: &mut KeptRead, stores: &Stores) -> Vec<(u64, Vec<String>)> {
        until_idle_songs(kept, stores)
            .into_iter()
            .map(|(generation, songs)| {
                (generation, songs.into_iter().map(|s| s.entry.id).collect())
            })
            .collect()
    }

    /// A store's read whose thread dies, or does not start, is started
    /// again on a later look: the store's songs are listed (review 5,
    /// R5C: they stayed unlisted until the store's next admission).
    #[test]
    fn a_kept_stores_read_lost_is_started_again() {
        for (plugin, how) in [
            ("lost-read-dies", kept_hook::Fail::Die),
            ("lost-read-unstarted", kept_hook::Fail::Spawn),
        ] {
            let (root, songs) = store(plugin);
            kept_hook::fail(plugin, how, 1);
            let mut kept = KeptRead::default();
            let done = until_idle(&mut kept, &stores(plugin, 1, &songs));
            assert_eq!(
                done,
                [(1, vec!["k-1".to_string(), "k-2".to_string()])],
                "{how:?}"
            );
            assert_eq!(kept_hook::reads(plugin), 2, "{how:?}");
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    /// A store whose read is lost every time is tried a few times, said
    /// once in a record, and not again until it is admitted again.
    #[test]
    fn a_kept_stores_read_lost_every_time_is_tried_a_few_times() {
        let plugin = "lost-read-always";
        let cap = ddi_log::testing::capture("ddi::sources=debug");
        let (root, songs) = store(plugin);
        kept_hook::fail(plugin, kept_hook::Fail::Die, 3);
        let mut kept = KeptRead::default();
        let first = stores(plugin, 1, &songs);
        assert_eq!(until_idle(&mut kept, &first), []);
        assert_eq!(kept_hook::reads(plugin), 3);
        // Looked at again: nothing more is started.
        assert_eq!(until_idle(&mut kept, &first), []);
        assert_eq!(kept_hook::reads(plugin), 3);
        let said: Vec<(String, String)> = cap
            .take()
            .iter()
            .filter(|r| r.message == "a plugin's kept songs not read")
            .map(|r| {
                let names: Vec<&str> = r.fields.iter().map(|(n, _)| *n).collect();
                assert_eq!(names, ["plugin", "tries"]);
                let field = |n: &str| ddi_log::testing::text(r, n).unwrap_or_default();
                (field("plugin"), field("tries"))
            })
            .collect();
        assert_eq!(said, [(plugin.to_string(), "3".to_string())]);
        // Admitted again: read, and listed.
        let again = stores(plugin, 2, &songs);
        assert_eq!(
            until_idle(&mut kept, &again),
            [(2, vec!["k-1".to_string(), "k-2".to_string()])]
        );
        assert_eq!(kept_hook::reads(plugin), 4);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A read that ends, or is lost, while the stores cannot be read is
    /// not kept as listed: once they can be read again at the same
    /// generation, the store is read again and its songs listed (review
    /// 6, item 7: they were dropped with `read` keeping their generation,
    /// so the store stayed unlisted until its next admission).
    #[test]
    fn a_kept_read_ended_while_the_stores_are_unreadable_is_read_again() {
        for (plugin, fail) in [
            ("unreadable-done", None),
            ("unreadable-lost", Some(kept_hook::Fail::Die)),
        ] {
            let (root, songs) = store(plugin);
            if let Some(how) = fail {
                kept_hook::fail(plugin, how, 1);
            }
            let mut kept = KeptRead::default();
            let at = stores(plugin, 1, &songs);
            let polled = kept.poll(Some(&at), HashSet::new, None);
            assert!(polled.done.is_empty() && kept.running.len() == 1);
            // The read ends while the registry cannot be read.
            let started = std::time::Instant::now();
            while !kept.running.is_empty() {
                assert!(kept.poll(None, HashSet::new, None).done.is_empty());
                assert!(
                    started.elapsed() < std::time::Duration::from_secs(60),
                    "a read never ended"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(
                until_idle(&mut kept, &at),
                [(1, vec!["k-1".to_string(), "k-2".to_string()])],
                "{plugin}"
            );
            let _ = std::fs::remove_dir_all(&root);
        }
    }

    /// After a store's admission, only the songs whose folders read
    /// differently are read again: one changed in place (its size and
    /// its time as they were) is, the others are not; one added is read,
    /// one gone leaves the list (the cleanup's efficiency finding: every
    /// kept song was read again).
    #[test]
    fn only_a_kept_stores_changed_songs_are_read_again() {
        let plugin = "changed-only";
        let (root, songs) = store(plugin);
        let mut kept = KeptRead::default();
        let ids = |done: &[(u64, Vec<LibSong>)]| -> Vec<(u64, Vec<String>)> {
            done.iter()
                .map(|(g, songs)| (*g, songs.iter().map(|s| s.entry.id.clone()).collect()))
                .collect()
        };
        let meter = |done: &[(u64, Vec<LibSong>)], id: &str| {
            done.last()
                .and_then(|(_, songs)| songs.iter().find(|s| s.entry.id == id))
                .map(|s| s.entry.charts[0].meter)
        };
        let done = until_idle_songs(&mut kept, &stores(plugin, 1, &songs));
        assert_eq!(
            ids(&done),
            [(1, vec!["k-1".to_string(), "k-2".to_string()])]
        );
        assert_eq!(crate::library::managed::scans::of(plugin), 2);
        // The same store admitted again: nothing read.
        let done = until_idle_songs(&mut kept, &stores(plugin, 2, &songs));
        assert_eq!(
            ids(&done),
            [(2, vec!["k-1".to_string(), "k-2".to_string()])]
        );
        assert_eq!(crate::library::managed::scans::of(plugin), 2);
        // `k-2`'s chart changed in place: the same size, its time put back.
        let chart = root.join("b/song.ssc");
        let time = std::fs::metadata(&chart).unwrap().modified().unwrap();
        std::fs::write(&chart, SSC.replace("#METER:5;", "#METER:6;")).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&chart)
            .unwrap()
            .set_modified(time)
            .unwrap();
        assert_eq!(std::fs::metadata(&chart).unwrap().len(), SSC.len() as u64);
        let done = until_idle_songs(&mut kept, &stores(plugin, 3, &songs));
        assert_eq!(
            ids(&done),
            [(3, vec!["k-1".to_string(), "k-2".to_string()])]
        );
        assert_eq!(
            (meter(&done, "k-1"), meter(&done, "k-2")),
            (Some(5), Some(6))
        );
        assert_eq!(crate::library::managed::scans::of(plugin), 3);
        // `k-3` added and `k-1` gone.
        std::fs::create_dir_all(root.join("c")).unwrap();
        std::fs::write(root.join("c/song.ssc"), SSC).unwrap();
        std::fs::write(root.join("c/song.ogg"), b"OggS").unwrap();
        let mut now = vec![songs[1].clone()];
        now.push(ddi_source_host::KeptSong {
            id: "k-3".into(),
            folder: root.join("c"),
            ..songs[1].clone()
        });
        let now = Arc::new(now);
        let done = until_idle_songs(&mut kept, &stores(plugin, 4, &now));
        assert_eq!(
            ids(&done),
            [(4, vec!["k-2".to_string(), "k-3".to_string()])]
        );
        assert_eq!(meter(&done, "k-2"), Some(6));
        assert_eq!(crate::library::managed::scans::of(plugin), 4);
        let _ = std::fs::remove_dir_all(&root);
    }
}
