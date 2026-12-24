//! The game's logging (plan `logging`, round LG-1): the
//! `tracing` facade at the call sites (events and spans with fields,
//! re-exported here: `ddi_log::warn!(target: "ddi::skin", skin, "Lua
//! stopped")`), and a subscriber of our own behind one global dispatcher
//! ([`install`]) that hands each record to the writers the shell chose
//! ([`Writer`]): stderr ([`Stderr`]), the browser's console (the web
//! shell's), a ring in memory ([`Ring`]), the file ([`file`], desktop's),
//! a capture for tests ([`testing`]). The dependencies' `log` records reach
//! the same writers ([`bridge`]). Nothing here sends a record off the
//! device.
//!
//! Which records are kept is one [`Filter`], read from one string
//! (`DDI_LOG`, the web's `log=`, the experimental settings' level). The
//! release build's ceiling is `info` (`tracing`'s and `log`'s
//! `release_max_level_info`): `debug!` and `trace!` are compiled out of
//! what players run. A record's time and a span's length come from the
//! clock the shell installs ([`Clock`]), so tests need none.
//!
//! The deterministic crates (chart, engine, room, battle-plan, msd,
//! rating and their like) never log; the hot paths (the audio callback,
//! the judge, the CPUs' and the battle's steps, the renderer's loops, the
//! decoders' frames) emit nothing: counters there, records at their edge.

pub mod bridge;
#[cfg(not(target_arch = "wasm32"))]
pub mod file;
pub mod filter;
pub mod json;
pub mod record;
pub mod redact;
pub mod ring;
pub mod terminal;
pub mod testing;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, RwLock};
use std::time::Duration;

use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record as SpanValues};
use tracing::subscriber::Interest;
use tracing::{Event, Metadata, Subscriber};

pub use filter::{Filter, Level, Max};
pub use record::{Kind, Record, Value};
pub use ring::Ring;
pub use tracing::{
    Span, debug, debug_span, enabled, error, error_span, field, info, info_span, trace, trace_span,
    warn, warn_span,
};

/// The time since the run's origin (desktop: `start_log`'s origin; the
/// web: the page's `performance.now()`; tests: the thread's fake clock).
pub type Clock = fn() -> Duration;

/// Where records go. A writer locks or does I/O as it likes: records are
/// made only off the hot threads.
pub trait Writer: Send + Sync {
    fn write(&self, record: &Record);
    /// A span was made (`at` on the installed clock); its record comes when
    /// it closes. For the web's Performance marks; nothing by default.
    fn opened(&self, _name: &'static str, _target: &str, _at: Duration) {}
    /// What it holds written out (the process ends).
    fn flush(&self) {}
}

/// The most severe level compiled into this build (`info` in a release
/// build, `trace` otherwise).
pub fn compiled_max() -> Level {
    match tracing::level_filters::STATIC_MAX_LEVEL.into_level() {
        Some(l) => Level::from_tracing(l),
        None => Level::Error,
    }
}

/// A writer's handle, to take it away ([`remove_writer`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WriterId(u64);

/// What a span holds while it is open.
struct SpanData {
    meta: &'static Metadata<'static>,
    /// The names of the spans around it, the outermost first.
    path: Vec<&'static str>,
    fields: Vec<(&'static str, Value)>,
    opened: Duration,
    refs: usize,
    /// It is a captured thread's (its records go to that capture).
    captured: bool,
}

/// The installed logger: one a process.
struct Logger {
    filter: RwLock<Filter>,
    /// Replaced whole when one comes or goes, so that a record takes the
    /// list as it is with one count.
    writers: RwLock<Writers>,
    clock: Clock,
    spans: Mutex<HashMap<u64, SpanData>>,
    next: AtomicU64,
}

type Writers = Arc<[(WriterId, Arc<dyn Writer>)]>;

static LOGGER: OnceLock<Logger> = OnceLock::new();
/// A capture was ever made in this process ([`testing::capture`]): every
/// callsite then asks on each call.
static CAPTURING: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// The spans entered on this thread, the innermost last.
    static ENTERED: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    /// This thread is handing a record to the writers (a writer that logs
    /// is not heard again).
    static WRITING: Cell<bool> = const { Cell::new(false) };
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Installs the global dispatcher, `filter` deciding and `clock` timing,
/// with no writer yet ([`add_writer`]), and the bridge for the
/// dependencies' `log` records. `false` where a dispatcher was installed
/// already (this one or another): nothing changes then.
pub fn install(filter: Filter, clock: Clock) -> bool {
    // One caller at a time, to the end: a second one (tests' captures on
    // their threads) returns only once the dispatcher is in, or its first
    // records would meet no subscriber and their callsites be left out.
    static INSTALLING: Mutex<()> = Mutex::new(());
    let _one = lock(&INSTALLING);
    let mut ours = false;
    LOGGER.get_or_init(|| {
        ours = true;
        Logger {
            filter: RwLock::new(filter),
            writers: RwLock::new(Arc::new([])),
            clock,
            spans: Mutex::new(HashMap::new()),
            next: AtomicU64::new(1),
        }
    });
    if !ours {
        return false;
    }
    if tracing::dispatcher::set_global_default(tracing::Dispatch::new(Sub)).is_err() {
        return false;
    }
    bridge::install();
    refresh();
    true
}

/// Whether this process installed its logger ([`install`]).
pub fn installed() -> bool {
    LOGGER.get().is_some()
}

/// The filter in effect (the default where none is installed).
pub fn filter() -> Filter {
    LOGGER.get().map_or_else(Filter::default, |l| {
        l.filter
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    })
}

/// `filter` in effect from now.
pub fn set_filter(filter: Filter) {
    let Some(l) = LOGGER.get() else {
        return;
    };
    *l.filter.write().unwrap_or_else(PoisonError::into_inner) = filter;
    refresh();
}

/// A record of `level` at `target` would be kept now (and is compiled
/// into this build).
pub fn allows(target: &str, level: Level) -> bool {
    level <= compiled_max()
        && LOGGER.get().is_some_and(|l| {
            l.filter
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .allows(target, level)
        })
}

/// The callsites' cached interest and both facades' run-time ceilings
/// made again from the filter.
fn refresh() {
    tracing::callsite::rebuild_interest_cache();
    bridge::set_max(most());
}

/// The most any record may be now: the filter's, or everything while a
/// capture may want it.
fn most() -> Max {
    if CAPTURING.load(Ordering::Relaxed) {
        return Max::Up(Level::Trace);
    }
    LOGGER.get().map_or(Max::Off, |l| {
        l.filter
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .most()
    })
}

/// `writer` given every record from now.
pub fn add_writer(writer: Arc<dyn Writer>) -> Option<WriterId> {
    let l = LOGGER.get()?;
    let id = WriterId(l.next.fetch_add(1, Ordering::Relaxed));
    let mut w = l.writers.write().unwrap_or_else(PoisonError::into_inner);
    *w = w.iter().cloned().chain([(id, writer)]).collect();
    Some(id)
}

/// Writer `id` taken away (flushed first).
pub fn remove_writer(id: WriterId) {
    let Some(l) = LOGGER.get() else {
        return;
    };
    let gone: Vec<_> = {
        let mut w = l.writers.write().unwrap_or_else(PoisonError::into_inner);
        let (gone, kept): (Vec<_>, Vec<_>) = w.iter().cloned().partition(|(i, _)| *i == id);
        *w = kept.into();
        gone
    };
    for (_, w) in gone {
        w.flush();
    }
}

/// Every writer's buffer written out (the process is ending).
pub fn flush() {
    for (_, w) in writers().iter() {
        w.flush();
    }
}

/// The writers now (a count taken, nothing copied).
fn writers() -> Writers {
    LOGGER.get().map_or_else(
        || Arc::new([]) as Writers,
        |l| {
            l.writers
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .clone()
        },
    )
}

/// Now on the installed clock, or on this thread's fake one while it
/// captures.
fn now() -> Duration {
    if let Some(t) = testing::fake_now() {
        return t;
    }
    LOGGER.get().map_or(Duration::ZERO, |l| (l.clock)())
}

/// This thread's name where it has one and is not `main`, made once a
/// thread (a thread's name never changes).
fn thread_name() -> Option<Arc<str>> {
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        fn named() -> Option<Arc<str>> {
            std::thread::current()
                .name()
                .filter(|n| *n != "main")
                .map(Arc::from)
        }
        thread_local! {
            static NAME: Option<Arc<str>> = named();
        }
        // Made again where the thread's own copy is gone (a record from
        // a destructor as the thread ends).
        NAME.try_with(Clone::clone).unwrap_or_else(|_| named())
    }
}

/// `record`, without the id a profile's folder has in its name
/// ([`redact::accountless`]), to this thread's capture where it captures,
/// else to every writer; never again from inside a writer.
pub(crate) fn dispatch(mut record: Record) {
    if WRITING.get() {
        return;
    }
    redact::forget_accounts(&mut record);
    if testing::take(&record) {
        return;
    }
    // Cleared however the writers end (one that panics included): this
    // thread's records are heard again after.
    struct Writing;
    impl Drop for Writing {
        fn drop(&mut self) {
            WRITING.set(false);
        }
    }
    WRITING.set(true);
    let _writing = Writing;
    for (_, w) in writers().iter() {
        w.write(&record);
    }
}

/// The names of the spans entered on this thread, the outermost first.
pub(crate) fn entered_path() -> Vec<&'static str> {
    let Some(l) = LOGGER.get() else {
        return Vec::new();
    };
    let ids = ENTERED.with_borrow(|e| e.clone());
    if ids.is_empty() {
        return Vec::new();
    }
    let spans = lock(&l.spans);
    ids.iter()
        .filter_map(|id| spans.get(id).map(|s| s.meta.name()))
        .collect()
}

/// The fields of an event or a span, its message apart.
#[derive(Default)]
struct Fields {
    message: Option<String>,
    fields: Vec<(&'static str, Value)>,
}

impl Fields {
    fn put(&mut self, field: &Field, value: Value) {
        if field.name() == "message" {
            self.message = Some(match value {
                Value::Str(s) => s,
                v => v.to_string(),
            });
        } else {
            self.fields.push((field.name(), value));
        }
    }
}

impl Visit for Fields {
    fn record_f64(&mut self, field: &Field, value: f64) {
        self.put(field, Value::F64(value));
    }
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.put(field, Value::I64(value));
    }
    fn record_u64(&mut self, field: &Field, value: u64) {
        self.put(field, Value::U64(value));
    }
    fn record_bool(&mut self, field: &Field, value: bool) {
        self.put(field, Value::Bool(value));
    }
    fn record_str(&mut self, field: &Field, value: &str) {
        self.put(field, Value::Str(value.to_string()));
    }
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.put(field, Value::Str(format!("{value:?}")));
    }
}

/// The subscriber the global dispatcher holds; its state is [`LOGGER`]'s.
struct Sub;

impl Sub {
    fn logger(&self) -> Option<&'static Logger> {
        LOGGER.get()
    }

    fn keeps(&self, meta: &Metadata<'_>) -> bool {
        let level = Level::from_tracing(*meta.level());
        if let Some(captured) = testing::allows(meta.target(), level) {
            return captured;
        }
        self.logger().is_some_and(|l| {
            l.filter
                .read()
                .unwrap_or_else(PoisonError::into_inner)
                .allows(meta.target(), level)
        })
    }
}

impl Subscriber for Sub {
    fn register_callsite(&self, meta: &'static Metadata<'static>) -> Interest {
        if CAPTURING.load(Ordering::Relaxed) {
            return Interest::sometimes();
        }
        if self.keeps(meta) {
            Interest::always()
        } else {
            Interest::never()
        }
    }

    fn max_level_hint(&self) -> Option<tracing::level_filters::LevelFilter> {
        use tracing::level_filters::LevelFilter;
        Some(match most() {
            Max::Off => LevelFilter::OFF,
            Max::Up(Level::Error) => LevelFilter::ERROR,
            Max::Up(Level::Warn) => LevelFilter::WARN,
            Max::Up(Level::Info) => LevelFilter::INFO,
            Max::Up(Level::Debug) => LevelFilter::DEBUG,
            Max::Up(Level::Trace) => LevelFilter::TRACE,
        })
    }

    fn enabled(&self, meta: &Metadata<'_>) -> bool {
        self.keeps(meta)
    }

    fn new_span(&self, attrs: &Attributes<'_>) -> Id {
        let Some(l) = self.logger() else {
            return Id::from_u64(u64::MAX);
        };
        let id = l.next.fetch_add(1, Ordering::Relaxed);
        let mut f = Fields::default();
        attrs.record(&mut f);
        let opened = now();
        let path = match attrs.parent() {
            Some(parent) => {
                let spans = lock(&l.spans);
                spans
                    .get(&parent.into_u64())
                    .map(|p| {
                        let mut path = p.path.clone();
                        path.push(p.meta.name());
                        path
                    })
                    .unwrap_or_default()
            }
            None if attrs.is_contextual() => entered_path(),
            None => Vec::new(),
        };
        let meta = attrs.metadata();
        lock(&l.spans).insert(
            id,
            SpanData {
                meta,
                path,
                fields: f.fields,
                opened,
                refs: 1,
                captured: testing::capturing(),
            },
        );
        if !testing::capturing() && !WRITING.get() {
            for (_, w) in writers().iter() {
                w.opened(meta.name(), meta.target(), opened);
            }
        }
        Id::from_u64(id)
    }

    fn record(&self, span: &Id, values: &SpanValues<'_>) {
        let Some(l) = self.logger() else {
            return;
        };
        let mut f = Fields::default();
        values.record(&mut f);
        if let Some(s) = lock(&l.spans).get_mut(&span.into_u64()) {
            for (k, v) in f.fields {
                match s.fields.iter_mut().find(|(n, _)| *n == k) {
                    Some((_, old)) => *old = v,
                    None => s.fields.push((k, v)),
                }
            }
        }
    }

    fn record_follows_from(&self, _span: &Id, _follows: &Id) {}

    fn event(&self, event: &Event<'_>) {
        let meta = event.metadata();
        let mut f = Fields::default();
        event.record(&mut f);
        dispatch(Record {
            time: now(),
            level: Level::from_tracing(*meta.level()),
            target: meta.target().into(),
            spans: entered_path(),
            message: f.message.unwrap_or_default(),
            fields: f.fields,
            kind: Kind::Event,
            thread: thread_name(),
        });
    }

    fn enter(&self, span: &Id) {
        ENTERED.with_borrow_mut(|e| e.push(span.into_u64()));
    }

    fn exit(&self, span: &Id) {
        let id = span.into_u64();
        ENTERED.with_borrow_mut(|e| {
            if let Some(at) = e.iter().rposition(|x| *x == id) {
                e.remove(at);
            }
        });
    }

    fn clone_span(&self, id: &Id) -> Id {
        if let Some(l) = self.logger()
            && let Some(s) = lock(&l.spans).get_mut(&id.into_u64())
        {
            s.refs += 1;
        }
        id.clone()
    }

    fn try_close(&self, id: Id) -> bool {
        let Some(l) = self.logger() else {
            return false;
        };
        let closed = {
            let mut spans = lock(&l.spans);
            let key = id.into_u64();
            match spans.get_mut(&key) {
                Some(s) if s.refs > 1 => {
                    s.refs -= 1;
                    None
                }
                Some(_) => spans.remove(&key),
                None => None,
            }
        };
        let Some(s) = closed else {
            return false;
        };
        let at = now();
        let record = Record {
            time: at,
            level: Level::from_tracing(*s.meta.level()),
            target: s.meta.target().into(),
            spans: s.path,
            message: s.meta.name().to_string(),
            fields: s.fields,
            kind: Kind::Span {
                took: at.saturating_sub(s.opened),
            },
            thread: thread_name(),
        };
        // A captured thread's span closed elsewhere is that capture's
        // alone: dropped here rather than written.
        if s.captured && !testing::capturing() {
            return true;
        }
        dispatch(record);
        true
    }

    fn current_span(&self) -> tracing_core::span::Current {
        let Some(l) = self.logger() else {
            return tracing_core::span::Current::none();
        };
        let Some(id) = ENTERED.with_borrow(|e| e.last().copied()) else {
            return tracing_core::span::Current::none();
        };
        match lock(&l.spans).get(&id) {
            Some(s) => tracing_core::span::Current::new(Id::from_u64(id), s.meta),
            None => tracing_core::span::Current::none(),
        }
    }
}

/// stderr, a line a record ([`Record::line`]), but the targets another
/// writer shows on stderr in its own way (desktop's start timeline), and
/// up to a level of its own (desktop: warn, unless `DDI_LOG` asks for
/// more, so that the terminal stays as quiet as it was).
#[cfg(not(target_arch = "wasm32"))]
pub struct Stderr {
    except: Vec<&'static str>,
    most: Max,
    colored: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl Stderr {
    pub fn new() -> Stderr {
        Stderr {
            except: Vec::new(),
            most: Max::Up(Level::Trace),
            colored: false,
        }
    }

    /// Its lines in a terminal's colors ([`terminal::colored_line`]) where
    /// `colored`, which the shell decides ([`terminal::colors_wanted`]);
    /// plain otherwise, as they always were.
    pub fn colored(mut self, colored: bool) -> Stderr {
        self.colored = colored;
        self
    }

    /// `record`'s line as it writes it: colored or plain.
    pub fn line(&self, record: &Record) -> String {
        if self.colored {
            terminal::colored_line(record)
        } else {
            record.line()
        }
    }

    /// Records at `target` (and under it) left to another writer.
    pub fn except(mut self, target: &'static str) -> Stderr {
        self.except.push(target);
        self
    }

    /// Records below `most` left out (whatever the filter keeps for the
    /// other writers).
    pub fn up_to(mut self, most: Max) -> Stderr {
        self.most = most;
        self
    }

    /// It writes `record` ([`Stderr::except`], [`Stderr::up_to`]).
    pub fn shows(&self, record: &Record) -> bool {
        self.most.allows(record.level)
            && !self
                .except
                .iter()
                .any(|t| filter::target_covers(t, &record.target))
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for Stderr {
    fn default() -> Stderr {
        Stderr::new()
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Writer for Stderr {
    fn write(&self, record: &Record) {
        if !self.shows(record) {
            return;
        }
        use std::io::Write as _;
        let _ = writeln!(std::io::stderr().lock(), "{}", self.line(record));
    }
}
