//! One plugin's thread: it starts the plugin's process when there is
//! something to ask, speaks the protocol with it, holds every message to
//! the limits and every operation to its order, and stops the process
//! when it goes quiet, overstays, breaks the protocol, or has nothing to
//! do for a while. Every operation still running when the process ends
//! fails with why; an abnormal end counts toward the plugin's three.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::time::{Duration, Instant};

use ddi_source_protocol::check::{self, Accepted, HelloProblem, plugin_message_problem};
use ddi_source_protocol::limits::{MAX_OPS, MAX_PAGE};
use ddi_source_protocol::text::clean;
use ddi_source_protocol::{
    AppInfo, AppMessage, Capability, Deliver, Delivery, Dirs, FEATURES, ItemMeta, Node, OpId,
    PluginMessage, Reach, Text, VERSIONS,
};

use crate::assemble::{Incoming, Reject, admit};
use crate::host::{Event, Failure, HostConfig, HostFailure, PluginState, Request, Stop};
use crate::installed::Installed;
use crate::managed::{self, Collecting, KeptSong, SharedManaged};
use crate::process::{Connection, SendProblem};
use crate::store::{ItemKey, Origin, SharedStore};

/// How often the thread looks at its timers while a process runs.
const TICK: Duration = Duration::from_millis(20);

/// Progress told the game at most this often per operation.
const PROGRESS_EVERY: Duration = Duration::from_millis(100);

/// How long the diagnostics of a plugin that ended badly are waited for.
const DIAGNOSTICS_SETTLE: Duration = Duration::from_millis(300);

pub(crate) enum Command {
    Start,
    Op { op: OpId, request: Request },
    Cancel { op: OpId },
    Stop,
}

pub(crate) struct Supervisor {
    pub(crate) plugin: Arc<Installed>,
    pub(crate) config: Arc<HostConfig>,
    pub(crate) store: SharedStore,
    pub(crate) events: Sender<Event>,
    pub(crate) wake: Option<Arc<dyn Fn() + Send + Sync>>,
    pub(crate) commands: Receiver<Command>,
    pub(crate) state: Arc<PluginState>,
    /// The songs plugins keep in stores of their own, as admitted.
    pub(crate) managed: SharedManaged,
    /// The plugin's [`crate::managed::Managed::epoch`] when this thread
    /// was started: once its songs are let go of, it lists none again.
    pub(crate) epoch: u64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Open,
    Search,
    Browse,
    Describe,
    Fetch,
    Snapshot,
}

struct Running {
    kind: Kind,
    started: Instant,
    /// When the plugin was told to cancel it.
    cancelled: Option<Instant>,
    /// The game was told how it ended (cancelled, too large): what else
    /// comes of it is let go.
    told: bool,
    /// Items and nodes so far, and the page's size.
    count: usize,
    page: usize,
    fetch: Option<FetchState>,
    progress_at: Option<Instant>,
    /// A snapshot of the plugin's store as it comes (`managed`: a
    /// snapshot's, or a fetch kept in the store).
    collecting: Option<Collecting>,
    /// A fetch's snapshot, whole and admitted, waiting for its
    /// `fetched`: the store's revision and songs.
    kept: Option<(Option<String>, Vec<KeptSong>)>,
}

struct FetchState {
    item: String,
    revision: Option<String>,
    reach: Reach,
    deliver: Deliver,
    /// The cache folder given it (with [`Deliver::CacheDir`]).
    folder: CacheFolder,
    incoming: Option<Incoming>,
}

/// The cache folder a fetch was given: removed however its operation
/// leaves [`Session::ops`] (failed, cancelled, refused, its process
/// ended), unless the item it holds went on ([`CacheFolder::keep`]). Once
/// only a process's end and a told `Cached` removed it, and a fetch that
/// failed or was refused left it on disk, outside the store's count,
/// until the next run (code review 2, plugins 2).
struct CacheFolder(Option<PathBuf>);

impl CacheFolder {
    /// Its item owns it now ([`crate::store::Assembled::owned`]).
    fn keep(&mut self) {
        self.0 = None;
    }
}

impl Drop for CacheFolder {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            let _ = std::fs::remove_dir_all(path);
        }
    }
}

enum Phase {
    Hello(Instant),
    Ready(Accepted),
    /// Shut down: since when, whether it said Bye, and why.
    Stopping(Instant, bool, Stop),
}

struct Session<'a> {
    sup: &'a Supervisor,
    conn: Connection,
    phase: Phase,
    ops: BTreeMap<OpId, Running>,
    /// Asked before its Hello.
    waiting: Vec<(OpId, Request)>,
    /// Asked while it was shutting down: for its next process.
    later: Vec<Command>,
    /// The host stopped it: how many of [`Session::later`] were asked
    /// before (they fail as stopped; those after are for the next).
    stopped_at: Option<usize>,
    /// The host let go of the thread (dropped its end of the commands).
    gone: bool,
    heard: Instant,
    idle_since: Instant,
    /// When the process was first seen exited (its output may stay open:
    /// a child of its own can hold it).
    exit_seen: Option<Instant>,
}

impl Supervisor {
    fn emit(&self, event: Event) {
        let _ = self.events.send(event);
        if let Some(w) = &self.wake {
            w();
        }
    }

    fn fail(&self, op: OpId, why: HostFailure, diagnostics: Option<String>) {
        self.emit(Event::Failed {
            op,
            failure: Failure::Host(why),
            diagnostics,
        });
    }

    /// The thread: a process for each stretch of work, until the host
    /// lets go of it (drops its end of the commands). A stop ends the
    /// process, never the thread: what the host sends after it is read
    /// and answered as ever, by a process started for it. (The thread
    /// once ended with the stop, and a request sent between the stop's
    /// end being told and the thread's end, or behind the stop in the
    /// channel, was never read: no answer at all.)
    ///
    /// Everything waiting when a process is started goes to it, in order
    /// (code review 2, plugins 1: the thread once started a process with
    /// the first command alone and left the rest for a process each, a
    /// whole idle time apart, their cancels let go); a cancel of a command
    /// still waiting fails it at once, and once the host has let go no
    /// process is started: what waits fails as stopped.
    pub(crate) fn run(self) {
        let mut queued: Vec<Command> = Vec::new();
        loop {
            if queued.is_empty() {
                match self.commands.recv() {
                    Ok(c) => queued.push(c),
                    Err(_) => return,
                }
            }
            let mut gone = false;
            loop {
                match self.commands.try_recv() {
                    Ok(c) => queued.push(c),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        gone = true;
                        break;
                    }
                }
            }
            let work = self.settle(std::mem::take(&mut queued));
            if gone {
                self.fail_all(work, HostFailure::Stopped);
                return;
            }
            if work.is_empty() {
                continue;
            }
            if self.state.is_off() {
                self.fail_all(work, HostFailure::OffForTheRun);
                continue;
            }
            let (after, gone) = self.session(work);
            if gone {
                self.fail_all(after, HostFailure::Stopped);
                return;
            }
            queued = after;
        }
    }

    /// Commands waiting with no process: a cancel fails its operation at
    /// once (it never runs), a stop with nothing before it has nothing to
    /// stop, and the rest goes to the process started for it, in order
    /// (a stop among them shuts it down there, as it would any process).
    fn settle(&self, commands: Vec<Command>) -> Vec<Command> {
        let mut out: Vec<Command> = Vec::new();
        for command in commands {
            match command {
                Command::Cancel { op } => {
                    if let Some(i) = out
                        .iter()
                        .position(|c| matches!(c, Command::Op { op: o, .. } if *o == op))
                    {
                        out.remove(i);
                        self.fail(op, HostFailure::Cancelled, None);
                    }
                }
                Command::Stop if out.is_empty() => {}
                c => out.push(c),
            }
        }
        out
    }

    /// Fails every operation among `commands` with `why`.
    fn fail_all(&self, commands: Vec<Command>, why: HostFailure) {
        for c in commands {
            if let Command::Op { op, .. } = c {
                self.fail(op, why.clone(), None);
            }
        }
    }

    /// One process, from its start to its end, given `work` (operations
    /// and a start, in order): the commands left for the next process
    /// (those asked before the host stopped it fail as stopped), and
    /// whether the host let go of the thread meanwhile.
    fn session(&self, work: Vec<Command>) -> (Vec<Command>, bool) {
        // The program run is the program hashed (code review 2, plugins
        // 4): hashed again here, on this thread, before each start, and
        // not run where it is not the one the player's switch was given
        // for; since round SF exactly the bytes hashed are started (a
        // private copy in the store's folder, or on Windows the file held
        // open across the start: `process::prepare`).
        let scratch = match self.store.lock() {
            Ok(mut s) => s.new_folder("program"),
            Err(poisoned) => poisoned.into_inner().new_folder("program"),
        };
        let started =
            crate::process::prepare(&self.plugin.executable, &self.plugin.sha256, scratch)
                .and_then(|program| {
                    Connection::start(program, &self.plugin.dir)
                        .map_err(|e| Stop::StartFailed(e.to_string()))
                });
        let conn = match started {
            Ok(c) => c,
            Err(why) => {
                let off = self.strike(&why);
                self.fail_all(work, why.failure());
                self.emit(Event::Stopped {
                    plugin: self.plugin.id().to_string(),
                    why,
                    off,
                    diagnostics: None,
                });
                return (Vec::new(), false);
            }
        };
        let now = Instant::now();
        let mut s = Session {
            sup: self,
            conn,
            phase: Phase::Hello(now),
            ops: BTreeMap::new(),
            waiting: Vec::new(),
            later: Vec::new(),
            heard: now,
            idle_since: now,
            exit_seen: None,
            stopped_at: None,
            gone: false,
        };
        let id = self.plugin.id();
        // The store's folder, made for a plugin that keeps songs: the one
        // folder its songs may be in.
        let store = self.store_dir();
        if let Some(dir) = &store {
            make_private(dir);
        }
        let own = self.config.folders.get(id);
        let hello = AppMessage::Hello {
            protocols: VERSIONS.to_vec(),
            features: FEATURES.iter().map(|f| f.to_string()).collect(),
            app: AppInfo {
                version: self.config.app_version.clone(),
                language: self.config.language.clone(),
            },
            dirs: Dirs {
                cache: own.map_or_else(|| self.config.plugin_cache.join(id), |o| o.cache.clone()),
                data: own.map_or_else(|| self.config.plugin_data.join(id), |o| o.data.clone()),
                store,
            },
        };
        let end = (|| -> Stop {
            if let Err(stop) = s.send(&hello) {
                return stop;
            }
            for command in work {
                if let Err(stop) = s.command(command) {
                    return stop;
                }
            }
            loop {
                match s.conn.incoming.recv_timeout(TICK) {
                    Ok(Ok(Some((message, attachment)))) => {
                        s.heard = Instant::now();
                        if let Err(stop) = s.on_message(message, attachment) {
                            return stop;
                        }
                        if let Phase::Stopping(_, true, why) = &s.phase {
                            let why = why.clone();
                            // Said Bye: its exit is waited for, then it is
                            // killed.
                            s.conn.wait_exit(self.config.timeouts.stop);
                            return why;
                        }
                    }
                    Ok(Ok(None)) | Err(RecvTimeoutError::Disconnected) => return s.ended(),
                    Ok(Err(e)) => {
                        return match e {
                            ddi_source_protocol::WireError::Io(_) => s.ended(),
                            // A frame cut short is a broken output, never a
                            // clean end.
                            ddi_source_protocol::WireError::Truncated => {
                                let status = s.conn.wait_exit(Duration::from_millis(500));
                                Stop::Crashed(status.map(|s| s.to_string()))
                            }
                            e => Stop::Misbehaved(e.to_string()),
                        };
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                }
                loop {
                    let result = match self.commands.try_recv() {
                        Ok(command) => s.command(command),
                        Err(TryRecvError::Empty) => break,
                        // The host let go: the process is shut down as at
                        // a stop, and nothing is started after it.
                        Err(TryRecvError::Disconnected) if !s.gone => {
                            s.gone = true;
                            s.command(Command::Stop)
                        }
                        Err(TryRecvError::Disconnected) => break,
                    };
                    if let Err(stop) = result {
                        return stop;
                    }
                }
                if let Err(stop) = s.timers() {
                    return stop;
                }
            }
        })();
        let stopped = s.stopped_at.is_some();
        let gone = s.gone;
        let (before, after) = s.finish(end);
        if stopped {
            self.fail_all(before, HostFailure::Stopped);
            return (after, gone);
        }
        let mut next = before;
        next.extend(after);
        (next, gone)
    }

    /// The folder a plugin that keeps songs is given for them (`managed`
    /// in its manifest): the configuration's `plugin_store`'s `<id>/`, or
    /// the store its [`crate::host::PluginFolders`] name.
    fn store_dir(&self) -> Option<PathBuf> {
        let id = self.plugin.id();
        self.plugin.manifest.has(Capability::Managed).then(|| {
            self.config
                .folders
                .get(id)
                .map_or_else(|| self.config.plugin_store.join(id), |o| o.store.clone())
        })
    }

    /// The pack a kept song naming none is listed in: the plugin's name.
    fn fallback_pack(&self) -> String {
        self.plugin.manifest.name.get("en").to_string()
    }

    /// Counts `why` toward the plugin's strikes where it is one, and
    /// turns the plugin off for the run where it must be: whether it is.
    fn strike(&self, why: &Stop) -> bool {
        let mut off = matches!(
            why,
            Stop::Incompatible { .. } | Stop::InvalidHello(_) | Stop::ProgramChanged
        );
        if why.strikes() {
            let n = self.state.strikes.fetch_add(1, Ordering::Relaxed) + 1;
            off |= n >= self.config.strikes;
        }
        if off && let Ok(mut o) = self.state.off.lock() {
            *o = true;
            if let Ok(mut w) = self.state.why.lock() {
                *w = Some(why.clone());
            }
        }
        off
    }
}

impl Session<'_> {
    fn send(&self, message: &AppMessage) -> Result<(), Stop> {
        self.conn.send(message).map_err(|e| match e {
            SendProblem::NotReading => Stop::Misbehaved("it does not read what it is sent".into()),
            SendProblem::Closed => Stop::Crashed(None),
        })
    }

    /// Asks `op` of the plugin, or fails it at once where it cannot be.
    fn accept(&mut self, op: OpId, request: Request) -> Result<(), Stop> {
        let accepted = match &self.phase {
            Phase::Hello(_) => {
                self.waiting.push((op, request));
                return Ok(());
            }
            Phase::Stopping(..) => {
                self.later.push(Command::Op { op, request });
                return Ok(());
            }
            Phase::Ready(a) => a,
        };
        let offered = accepted.capabilities.contains(&request.capability())
            && match &request {
                Request::Open(input) => {
                    accepted.inputs.contains(&input.kind)
                        && input.value.len() <= ddi_source_protocol::limits::MAX_INPUT_BYTES
                }
                Request::Search { filters, query, .. } => {
                    query.chars().count() <= ddi_source_protocol::limits::MAX_QUERY_CHARS
                        && (filters.is_empty()
                            || accepted.capabilities.contains(&Capability::Filters))
                        && check::filter_values_problem(&accepted.filters, filters).is_none()
                }
                _ => true,
            };
        if !offered {
            self.sup.fail(op, HostFailure::Unsupported, None);
            return Ok(());
        }
        if self.ops.len() >= MAX_OPS {
            self.sup.fail(op, HostFailure::Busy, None);
            return Ok(());
        }
        let page = |p: u32| p.clamp(1, MAX_PAGE);
        let (kind, page_size, fetch, message) = match request {
            Request::Open(input) => (Kind::Open, 0, None, AppMessage::Open { op, input }),
            Request::Search {
                scope,
                query,
                filters,
                cursor,
                page_size,
            } => (
                Kind::Search,
                page(page_size),
                None,
                AppMessage::Search {
                    op,
                    scope,
                    query,
                    filters,
                    cursor,
                    page_size: page(page_size),
                },
            ),
            Request::Browse {
                scope,
                node,
                cursor,
                page_size,
            } => (
                Kind::Browse,
                page(page_size),
                None,
                AppMessage::Browse {
                    op,
                    scope,
                    node,
                    cursor,
                    page_size: page(page_size),
                },
            ),
            Request::Describe { item } => {
                (Kind::Describe, 0, None, AppMessage::Describe { op, item })
            }
            Request::Snapshot => (Kind::Snapshot, 0, None, AppMessage::Snapshot { op }),
            Request::Fetch {
                item,
                revision,
                size,
                reach,
            } => {
                let (budget, folder) = match self.sup.store.lock() {
                    Ok(mut s) => {
                        let budget = s.limits().item_memory;
                        let over = size.is_some_and(|n| n > budget);
                        (budget, over.then(|| s.new_folder("cached")))
                    }
                    Err(_) => {
                        self.sup.fail(op, HostFailure::TooLarge, None);
                        return Ok(());
                    }
                };
                let deliver = match folder {
                    Some(path) => {
                        if let Err(e) = std::fs::create_dir_all(&path) {
                            self.sup.fail(op, HostFailure::Start(e.to_string()), None);
                            return Ok(());
                        }
                        Deliver::CacheDir { path }
                    }
                    None => Deliver::Memory { budget },
                };
                // An item's metadata lowers its manifest's level, never
                // raises it.
                let reach = self.sup.plugin.manifest.reach.narrowed(reach);
                let fetch = FetchState {
                    item: item.clone(),
                    revision,
                    reach,
                    folder: CacheFolder(match &deliver {
                        Deliver::CacheDir { path } => Some(path.clone()),
                        Deliver::Memory { .. } => None,
                    }),
                    deliver: deliver.clone(),
                    incoming: Some(Incoming::new(self.sup.store.clone())),
                };
                (
                    Kind::Fetch,
                    0,
                    Some(fetch),
                    AppMessage::Fetch { op, item, deliver },
                )
            }
        };
        if self.ops.is_empty() {
            self.heard = Instant::now();
        }
        self.ops.insert(
            op,
            Running {
                kind,
                started: Instant::now(),
                cancelled: None,
                told: false,
                count: 0,
                page: page_size as usize,
                fetch,
                progress_at: None,
                collecting: None,
                kept: None,
            },
        );
        self.send(&message)
    }

    /// One command of the host's, as it comes.
    fn command(&mut self, command: Command) -> Result<(), Stop> {
        match command {
            Command::Stop => {
                self.stopped_at.get_or_insert(self.later.len());
                self.shut_down(Stop::Asked)
            }
            Command::Cancel { op } => self.cancel(op),
            Command::Start => Ok(()),
            // Shutting down: put off for the next process.
            Command::Op { op, request } => self.accept(op, request),
        }
    }

    fn cancel(&mut self, op: OpId) -> Result<(), Stop> {
        if let Some(i) = self.waiting.iter().position(|(o, _)| *o == op) {
            self.waiting.remove(i);
            self.sup.fail(op, HostFailure::Cancelled, None);
            return Ok(());
        }
        // Put off for the next process: it never runs.
        if let Some(i) = self
            .later
            .iter()
            .position(|c| matches!(c, Command::Op { op: o, .. } if *o == op))
        {
            self.later.remove(i);
            if let Some(at) = &mut self.stopped_at
                && i < *at
            {
                *at -= 1;
            }
            self.sup.fail(op, HostFailure::Cancelled, None);
            return Ok(());
        }
        let Some(run) = self.ops.get_mut(&op) else {
            return Ok(());
        };
        if !run.told {
            run.told = true;
            self.sup.fail(op, HostFailure::Cancelled, None);
        }
        self.stop_op(op)
    }

    /// Tells the plugin to stop `op` (the game has its end already).
    fn stop_op(&mut self, op: OpId) -> Result<(), Stop> {
        let Some(run) = self.ops.get_mut(&op) else {
            return Ok(());
        };
        if let Some(f) = &mut run.fetch {
            f.incoming = None;
        }
        if run.cancelled.is_none() {
            run.cancelled = Some(Instant::now());
            return self.send(&AppMessage::Cancel { op });
        }
        Ok(())
    }

    fn shut_down(&mut self, why: Stop) -> Result<(), Stop> {
        if !matches!(self.phase, Phase::Stopping(..)) {
            self.phase = Phase::Stopping(Instant::now(), false, why);
            return self.send(&AppMessage::Shutdown {});
        }
        Ok(())
    }

    /// The process's output ended: how it ended.
    fn ended(&mut self) -> Stop {
        let status = self.conn.wait_exit(Duration::from_millis(500));
        if let Phase::Stopping(_, _, why) = &self.phase {
            return why.clone();
        }
        match status {
            Some(s) if s.success() && self.ops.is_empty() && self.waiting.is_empty() => {
                Stop::Exited
            }
            status => Stop::Crashed(status.map(|s| s.to_string())),
        }
    }

    fn timers(&mut self) -> Result<(), Stop> {
        let t = self.sup.config.timeouts;
        if self.conn.exited().is_some() {
            let seen = *self.exit_seen.get_or_insert_with(Instant::now);
            if seen.elapsed() > Duration::from_millis(500) {
                return Err(self.ended());
            }
        }
        match &self.phase {
            Phase::Hello(since) if since.elapsed() > t.hello => return Err(Stop::TimedOut),
            Phase::Stopping(since, _, why) if since.elapsed() > t.stop => {
                // Shut down and still running: killed.
                return Err(match why {
                    Stop::Idle | Stop::Asked => Stop::TimedOut,
                    other => other.clone(),
                });
            }
            _ => {}
        }
        if !self.ops.is_empty() && self.heard.elapsed() > t.silence {
            return Err(Stop::TimedOut);
        }
        for run in self.ops.values() {
            let whole = matches!(
                run.kind,
                Kind::Open | Kind::Search | Kind::Browse | Kind::Describe
            );
            if (whole && run.started.elapsed() > t.search)
                || run.cancelled.is_some_and(|c| c.elapsed() > t.cancel)
            {
                return Err(Stop::TimedOut);
            }
        }
        if matches!(self.phase, Phase::Ready(_))
            && self.ops.is_empty()
            && self.idle_since.elapsed() > t.idle
        {
            self.shut_down(Stop::Idle)?;
        }
        Ok(())
    }

    fn on_message(&mut self, message: PluginMessage, attachment: Vec<u8>) -> Result<(), Stop> {
        if let Some(problem) = plugin_message_problem(&message) {
            return Err(Stop::Misbehaved(problem));
        }
        match (&self.phase, message) {
            (Phase::Hello(_), hello @ PluginMessage::Hello { .. }) => {
                let accepted = check::accept_hello(&hello, &self.sup.plugin.manifest, VERSIONS)
                    .map_err(|p| match p {
                        HelloProblem::Incompatible { plugin_newer } => {
                            Stop::Incompatible { plugin_newer }
                        }
                        HelloProblem::Invalid(why) => Stop::InvalidHello(why),
                    })?;
                let mut shown = accepted.clone();
                for f in &mut shown.filters {
                    clean_text(&mut f.label);
                    if let ddi_source_protocol::FilterKind::Choice { choices, .. } = &mut f.kind {
                        for c in choices {
                            clean_text(&mut c.label);
                        }
                    }
                }
                self.sup.emit(Event::Ready {
                    plugin: self.sup.plugin.id().to_string(),
                    accepted: shown,
                });
                self.phase = Phase::Ready(accepted);
                self.idle_since = Instant::now();
                for (op, request) in std::mem::take(&mut self.waiting) {
                    self.accept(op, request)?;
                }
                Ok(())
            }
            (Phase::Hello(_), _) => Err(Stop::Misbehaved("a message before its Hello".into())),
            (Phase::Stopping(since, _, why), PluginMessage::Bye {}) => {
                self.phase = Phase::Stopping(*since, true, why.clone());
                Ok(())
            }
            // Shutting down: what else comes is let go (its Hello too,
            // where it was shut down before it said one).
            (Phase::Stopping(..), _) => Ok(()),
            (_, PluginMessage::Bye {}) => Err(Stop::Misbehaved("Bye unasked".into())),
            (_, PluginMessage::Hello { .. }) => Err(Stop::Misbehaved("a second Hello".into())),
            (Phase::Ready(_), message) => self.on_op_message(message, attachment),
        }
    }

    fn on_op_message(&mut self, message: PluginMessage, attachment: Vec<u8>) -> Result<(), Stop> {
        let op = message.op().expect("not Hello or Bye");
        let keeps =
            matches!(&self.phase, Phase::Ready(a) if a.capabilities.contains(&Capability::Managed));
        let Some(run) = self.ops.get_mut(&op) else {
            return Err(Stop::Misbehaved(format!(
                "a message of an operation not running ({op})"
            )));
        };
        let told = run.told;
        let kind = run.kind;
        let wrong = || Stop::Misbehaved("a message its operation does not take".into());
        let ended = match message {
            PluginMessage::Progress {
                step,
                done,
                total,
                bytes,
                ..
            } => {
                let due = run
                    .progress_at
                    .is_none_or(|at| at.elapsed() >= PROGRESS_EVERY);
                if !told && due {
                    run.progress_at = Some(Instant::now());
                    self.sup.emit(Event::Progress {
                        op,
                        step,
                        done,
                        total,
                        bytes,
                    });
                }
                return Ok(());
            }
            PluginMessage::Failed { code, detail, .. } => Event::Failed {
                op,
                failure: Failure::Plugin {
                    code,
                    detail: detail.map(|d| clean(&d)).filter(|d| !d.is_empty()),
                },
                diagnostics: None,
            },
            PluginMessage::Opened { scope, title, .. } if kind == Kind::Open => Event::Opened {
                op,
                scope,
                title: title.map(|mut t| {
                    clean_text(&mut t);
                    t
                }),
            },
            PluginMessage::Results { mut items, .. }
                if matches!(kind, Kind::Search | Kind::Browse) =>
            {
                run.count += items.len();
                if run.count > run.page {
                    return Err(Stop::Misbehaved("more results than its page".into()));
                }
                if !told {
                    items.iter_mut().for_each(clean_item);
                    self.sup.emit(Event::Results { op, items });
                }
                return Ok(());
            }
            PluginMessage::Nodes { mut nodes, .. } if kind == Kind::Browse => {
                run.count += nodes.len();
                if run.count > run.page {
                    return Err(Stop::Misbehaved("more nodes than its page".into()));
                }
                if !told {
                    nodes.iter_mut().for_each(clean_node);
                    self.sup.emit(Event::Nodes { op, nodes });
                }
                return Ok(());
            }
            PluginMessage::Done { cursor, total, .. }
                if matches!(kind, Kind::Search | Kind::Browse) =>
            {
                Event::Done { op, cursor, total }
            }
            PluginMessage::Item { mut item, .. } if kind == Kind::Describe => {
                clean_item(&mut item);
                Event::Item { op, item }
            }
            PluginMessage::File {
                path,
                size,
                offset,
                last,
                ..
            } if kind == Kind::Fetch => {
                let fetch = run.fetch.as_mut().expect("a fetch has its state");
                if matches!(fetch.deliver, Deliver::CacheDir { .. }) {
                    return Err(Stop::Misbehaved(
                        "files streamed into a cache folder's fetch".into(),
                    ));
                }
                let Some(incoming) = fetch.incoming.as_mut() else {
                    // Let go after its end was told.
                    return Ok(());
                };
                return match incoming.chunk(&path, size, offset, last, &attachment) {
                    Ok(()) => Ok(()),
                    Err(Reject::Violation(why)) => Err(Stop::Misbehaved(why)),
                    Err(other) => {
                        let why = match other {
                            Reject::TooLarge => HostFailure::TooLarge,
                            Reject::Unreadable(why) => HostFailure::Unreadable(vec![(
                                Default::default(),
                                ddi_library::report::Finding::Other(why),
                            )]),
                            Reject::Violation(_) => unreachable!(),
                        };
                        run.told = true;
                        self.sup.fail(op, why, None);
                        self.stop_op(op)
                    }
                };
            }
            PluginMessage::SnapshotBegin { revision, .. }
                if keeps && matches!(kind, Kind::Snapshot | Kind::Fetch) =>
            {
                if run.collecting.is_some() || run.kept.is_some() {
                    return Err(Stop::Misbehaved("a second snapshot in an operation".into()));
                }
                run.collecting = Some(Collecting::new(revision));
                return Ok(());
            }
            PluginMessage::SnapshotSong { song, .. } => {
                let Some(c) = run.collecting.as_mut() else {
                    return Err(wrong());
                };
                return c.push(song).map_err(Stop::Misbehaved);
            }
            PluginMessage::SnapshotEnd { count, .. } => {
                let Some(c) = run.collecting.take() else {
                    return Err(wrong());
                };
                if c.songs.len() != count as usize {
                    return Err(Stop::Misbehaved(
                        "a snapshot's count is not what it sent".into(),
                    ));
                }
                return self.snapshot_ended(op, c);
            }
            PluginMessage::Fetched {
                delivery: Delivery::Managed { songs, unchanged },
                ..
            } if kind == Kind::Fetch && keeps => {
                let Some((revision, kept)) = run.kept.take() else {
                    return Err(Stop::Misbehaved(
                        "kept in its store with no snapshot of it before".into(),
                    ));
                };
                if let Some(id) = songs
                    .iter()
                    .chain(&unchanged)
                    .find(|id| !kept.iter().any(|k| &k.id == *id))
                {
                    return Err(Stop::Misbehaved(format!(
                        "kept song {id:?} is not in its snapshot"
                    )));
                }
                self.ops.remove(&op);
                self.op_ended();
                // What the store holds now, the game told or not (a cancel
                // that came too late changes nothing kept); let go of
                // meanwhile (switched off, gone), nothing.
                if !self.admitted(revision, kept) {
                    if !told {
                        self.sup.fail(op, HostFailure::Stopped, None);
                    }
                    return Ok(());
                }
                Event::Kept {
                    op,
                    plugin: self.sup.plugin.id().to_string(),
                    songs,
                    unchanged,
                }
            }
            PluginMessage::Fetched { .. }
                if kind == Kind::Fetch && (run.collecting.is_some() || run.kept.is_some()) =>
            {
                return Err(Stop::Misbehaved(
                    "a snapshot in a fetch not kept in its store".into(),
                ));
            }
            PluginMessage::Fetched { delivery, .. } if kind == Kind::Fetch => {
                let run = self.ops.remove(&op).expect("looked up above");
                self.op_ended();
                let fetch = run.fetch.expect("a fetch has its state");
                if told {
                    return Ok(());
                }
                return self.fetched(op, fetch, delivery);
            }
            _ => return Err(wrong()),
        };
        // The operation's end.
        if self.ops.remove(&op).is_some() {
            self.op_ended();
        }
        if !told {
            self.sup.emit(ended);
        }
        Ok(())
    }

    /// A snapshot's end, whole: its songs' folders admitted (inside the
    /// store, through no link), then the store listed as that (a
    /// snapshot operation's end) or kept for its fetch's `fetched`. A
    /// folder that is not one refuses the whole snapshot, and stops the
    /// plugin: its songs as admitted before stay.
    fn snapshot_ended(&mut self, op: OpId, c: Collecting) -> Result<(), Stop> {
        let Some(store) = self.sup.store_dir() else {
            return Err(Stop::Misbehaved(
                "a snapshot from a plugin that keeps no songs".into(),
            ));
        };
        let count = c.songs.len();
        let admitted = managed::admit(&store, c.songs, &self.sup.fallback_pack());
        // The folders were looked at on this thread: what the plugin said
        // meanwhile waits, its silence not counted.
        self.heard = Instant::now();
        let kept = admitted.map_err(Stop::Misbehaved)?;
        let Some(run) = self.ops.get_mut(&op) else {
            return Ok(());
        };
        if run.kind == Kind::Fetch {
            run.kept = Some((c.revision, kept));
            return Ok(());
        }
        let told = run.told;
        self.ops.remove(&op);
        self.op_ended();
        if !self.admitted(c.revision, kept) {
            if !told {
                self.sup.fail(op, HostFailure::Stopped, None);
            }
            return Ok(());
        }
        if !told {
            self.sup.emit(Event::Managed {
                op,
                plugin: self.sup.plugin.id().to_string(),
                songs: count,
            });
        }
        Ok(())
    }

    /// The plugin's store is `kept` now, unless the game let go of its
    /// songs since this thread started (switched off, or gone, while the
    /// snapshot was admitted: plugins M1). Whether it is.
    fn admitted(&self, revision: Option<String>, kept: Vec<KeptSong>) -> bool {
        let id = self.sup.plugin.id();
        let epoch = self.sup.epoch;
        let set = match self.sup.managed.lock() {
            Ok(mut m) => m.set(id, epoch, revision, kept),
            Err(poisoned) => poisoned.into_inner().set(id, epoch, revision, kept),
        };
        if set && let Some(w) = &self.sup.wake {
            w();
        }
        set
    }

    fn op_ended(&mut self) {
        if self.ops.is_empty() {
            self.idle_since = Instant::now();
        }
    }

    /// A fetch's end: its files assembled, read as songs, and put in the
    /// store.
    fn fetched(&mut self, op: OpId, mut fetch: FetchState, delivery: Delivery) -> Result<(), Stop> {
        let incoming = fetch
            .incoming
            .take()
            .unwrap_or_else(|| Incoming::new(self.sup.store.clone()));
        let legacy = self.sup.config.legacy;
        let assembled = match incoming.finish(&delivery, &fetch.deliver, &legacy) {
            Ok(a) => {
                // A cached delivery's folder is the item's now (its
                // `owned`), whatever comes of it.
                fetch.folder.keep();
                a
            }
            // Its folder removed before its end is told.
            Err(Reject::Violation(why)) => {
                drop(fetch);
                self.sup
                    .fail(op, HostFailure::Misbehaved(why.clone()), None);
                return Err(Stop::Misbehaved(why));
            }
            Err(other) => {
                drop(fetch);
                let why = match other {
                    Reject::TooLarge => HostFailure::TooLarge,
                    Reject::Unreadable(why) => HostFailure::Unreadable(vec![(
                        Default::default(),
                        ddi_library::report::Finding::Other(why),
                    )]),
                    Reject::Violation(_) => unreachable!(),
                };
                self.sup.fail(op, why, None);
                return Ok(());
            }
        };
        let plugin = self.sup.plugin.id().to_string();
        let key = ItemKey::of(&plugin, &fetch.item, fetch.revision.as_deref());
        let pack = self.sup.plugin.manifest.name.get("en").to_string();
        let origin = Origin {
            plugin,
            item: fetch.item,
            revision: fetch.revision,
            reach: fetch.reach,
        };
        match admit(
            &self.sup.store,
            key,
            origin,
            assembled,
            &pack,
            &legacy,
            self.sup.config.more,
        ) {
            Ok((songs, skipped)) => self.sup.emit(Event::Fetched {
                op,
                key,
                songs,
                skipped,
            }),
            Err(failed) => self.sup.fail(op, HostFailure::Unreadable(failed), None),
        }
        Ok(())
    }

    /// The process's end, for `why`: killed where it still runs, every
    /// operation it was running failed with why, the plugin's strikes
    /// counted. Returns the
    /// commands for later, as those asked before the host's stop (all of
    /// them where it did not stop it) and those after.
    fn finish(mut self, why: Stop) -> (Vec<Command>, Vec<Command>) {
        let clean_end = matches!(why, Stop::Idle | Stop::Asked | Stop::Exited);
        self.conn.kill();
        let diagnostics = if clean_end {
            None
        } else {
            self.conn.diagnostics(DIAGNOSTICS_SETTLE)
        };
        let off = self.sup.strike(&why);
        let failure = why.failure();
        for (op, run) in std::mem::take(&mut self.ops) {
            // A fetch's folder removed before its end is told.
            let told = run.told;
            drop(run);
            if !told {
                self.sup.fail(op, failure.clone(), diagnostics.clone());
            }
        }
        let mut later = std::mem::take(&mut self.later);
        let after = later.split_off(self.stopped_at.unwrap_or(later.len()).min(later.len()));
        let waiting = std::mem::take(&mut self.waiting);
        // Asked before a Hello that never came (or was refused): failed
        // with the rest, unless the plugin may start again.
        let mut again = Vec::new();
        for (op, request) in waiting {
            if off || why.strikes() || !clean_end {
                self.sup.fail(op, failure.clone(), diagnostics.clone());
            } else {
                again.push(Command::Op { op, request });
            }
        }
        self.sup.emit(Event::Stopped {
            plugin: self.sup.plugin.id().to_string(),
            why,
            off,
            diagnostics,
        });
        again.extend(later);
        (again, after)
    }
}

fn clean_text(text: &mut Text) {
    for value in text.0.values_mut() {
        *value = clean(value);
    }
}

fn clean_opt(text: &mut Option<String>) {
    if let Some(t) = text {
        *t = clean(t);
    }
}

/// An item's text as the game shows it: control and direction characters
/// out ([`clean`]).
fn clean_item(item: &mut ItemMeta) {
    item.title = clean(&item.title);
    for t in [
        &mut item.subtitle,
        &mut item.artist,
        &mut item.title_translit,
        &mut item.subtitle_translit,
        &mut item.artist_translit,
        &mut item.pack,
        &mut item.license,
        &mut item.attribution,
        &mut item.updated,
    ] {
        clean_opt(t);
    }
    for chart in &mut item.charts {
        clean_opt(&mut chart.name);
        clean_opt(&mut chart.author);
    }
}

fn clean_node(node: &mut Node) {
    node.title = clean(&node.title);
}

/// `dir` made (and its parents) where it is missing, readable by the
/// player alone where the system has such modes: the songs a plugin
/// keeps are the player's own.
fn make_private(dir: &std::path::Path) {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        builder.mode(0o700);
    }
    let _ = builder.create(dir);
}
