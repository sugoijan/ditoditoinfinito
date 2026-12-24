//! The desktop's host for a platform services adapter (plan `steam`,
//! "Package and adapter"; the contract is `ddi_services_abi`'s): the
//! adapter found in the package's own folder alone, its table checked,
//! its events read and tagged by account generation, and what it offers
//! as `ddi_platform::services::Services`.
//!
//! Nothing in the game calls this yet: the game does not even link it.
//! A launch that wants platform services would call [`Adapter::load`]
//! from `ddi_desktop::launch::resolve` with the folders
//! `ddi_desktop::paths::package_dirs` gives, before the folder's lock.
//!
//! The adapter is loaded from one place: `<package>/<ADAPTER_FILE>`, by
//! its full path, the package's folder given absolute and without `.` or
//! `..`; the file itself never a link, and the folder it is in the
//! package's own. A package reached through a link (its folder, or one
//! above it) is followed once, by [`locate`]. Any doubt is a refusal, and
//! a refusal leaves the game with no platform services at all.
//!
//! The file checked is the file loaded. [`locate`] opens it once and
//! keeps it open; what it checks (a file, no link, in the package's
//! folder) it asks of that opening, and [`Located::load`] gives the
//! system's loader that opening (macOS, Linux) or a path nobody can give
//! another file meanwhile (Windows). So which file runs is decided before
//! any of its code does, and a file put in the adapter's place after the
//! check is not run. Once the library is open the host still asks the
//! system which file holds the entry point, and every function of the
//! table, and refuses unless it is the file it checked
//! ([`LoadError::Elsewhere`], [`LoadError::Foreign`]).
//!
//! The host looks in no working directory. It reads the environment for
//! one thing, on macOS alone, to refuse: the variables that point the
//! system's loader to other folders (below).
//!
//! A library once opened stays loaded, and its file open, for as long as
//! the process runs, refused or not and after [`Adapter::shutdown`]: its
//! initializers ran, and what they left behind (a thread, a thread's
//! destructor) must keep its code. The file open keeps the name the
//! loader knows it by from naming another.
//!
//! What this does not defend against, by system. An adapter ships only
//! in a package signed with the hardened runtime, where macOS's loader
//! ignores its environment variables; the default package is not, and
//! carries no adapter.
//!
//! - Every system: what the file holds. Nothing here checks its contents
//!   (no signature, no digest), so whoever may write the package's folder
//!   can put a file of theirs there before the check, or write into the
//!   adapter's own. A hard link in the package to a file elsewhere is the
//!   package's file. The package's folder is what the caller gives: once
//!   wired, the executable's folder, which a link (or a hard link) to the
//!   game placed in a folder someone can write moves there. The adapter's
//!   own dependencies are found by the system's usual rules, and their
//!   initializers run with the adapter's.
//! - macOS: `DYLD_INSERT_LIBRARIES` (any library, into the whole
//!   process), and the adapter's dependencies through `@rpath`,
//!   `DYLD_LIBRARY_PATH` and `DYLD_FALLBACK_LIBRARY_PATH`. The loader
//!   looks in those variables' folders for a file of the opening's name
//!   (a number) too: the host refuses before it opens anything where one
//!   is there, but one put there between that look and the opening is
//!   caught only after its initializers ran. That takes someone who sets
//!   the game's environment, and so could insert a library anyway.
//! - Linux: `LD_PRELOAD` (into the whole process), and the adapter's
//!   dependencies through `LD_LIBRARY_PATH`, its RPATH or RUNPATH and
//!   `ld.so.cache`. The adapter itself is never searched for: a path with
//!   a slash is opened as it is. The opening is named through `/proc`:
//!   without it there is no adapter; and `$ORIGIN` in the adapter's
//!   RUNPATH is not the package's folder (`ddi_services_abi` says what an
//!   adapter does instead).
//! - Windows (type-checked only: nothing here has run on Windows): the
//!   file is held so that nobody can write, rename or delete it until the
//!   process ends. The adapter's dependencies are looked for in its
//!   folder and the system's alone, but KnownDLLs still apply, and a
//!   redirection (a `.local` folder under the `DevOverrideEnable` policy,
//!   or a manifest) can stand another file in, which takes an
//!   administrator or write access to the package's folder; one for the
//!   adapter itself is refused, after its initializers ran.

mod file;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::mem::ManuallyDrop;
use std::path::{Component, Path, PathBuf};

use ddi_platform::services::{Capabilities, Event, Identity, Services, TextField};
use ddi_services_abi as abi;
use file::Held;
use libloading::Library;

pub use abi::ADAPTER_FILE;

/// Why no adapter was loaded. What it says names the adapter's file by
/// its name alone ([`ADAPTER_FILE`]), never a folder: a record of it
/// carries no one's path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LoadError {
    /// The package's folder was not given as an absolute path.
    NotAbsolute,
    /// The path has `.` or `..` in it, or the file resolves outside the
    /// package's folder.
    Escapes,
    /// No adapter in the package.
    Missing,
    /// The adapter's name is a link.
    Link,
    /// The adapter's name is not a file.
    NotAFile,
    /// The system would not read or open it.
    Open(Cause),
    /// It has no [`abi::ENTRY`], or a null one.
    NoEntry,
    /// Its entry gave no table for this game.
    NoTable,
    /// Its table is smaller than this major version's.
    TooSmall { size: u32 },
    /// Its table is of another major version.
    Major { major: u16 },
    /// Its table's address is not aligned for a table.
    Misaligned,
    /// A function of this version is null in its table: which one.
    NullEntry { entry: &'static str },
    /// A function of its table lies in another library than the adapter:
    /// which one.
    Foreign { entry: &'static str },
    /// The system holds the entry point in another file than the
    /// package's adapter, or cannot say which file holds it; or its
    /// loader would open another file before the adapter.
    Elsewhere,
}

/// Why the system would not read or open a file: the error's kind or
/// code alone, never the system's message, which names paths.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    /// A file system error, by its kind.
    Io(std::io::ErrorKind),
    /// The system's error code (Windows' loader).
    Code(i32),
    /// The loader refused and says why only in words, which name the
    /// file's path (`dlopen`'s): not kept.
    Refused,
}

impl Cause {
    fn of_io(e: &std::io::Error) -> Cause {
        Cause::Io(e.kind())
    }

    /// The loader's error, as far as it is a kind or a code.
    fn of_loader(e: &libloading::Error) -> Cause {
        std::error::Error::source(e)
            .and_then(|s| s.downcast_ref::<std::io::Error>())
            .and_then(std::io::Error::raw_os_error)
            .map_or(Cause::Refused, Cause::Code)
    }
}

impl std::fmt::Display for Cause {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Cause::Io(kind) => write!(f, "{kind}"),
            Cause::Code(code) => write!(f, "system error {code}"),
            Cause::Refused => f.write_str("refused by the system's loader"),
        }
    }
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let file = ADAPTER_FILE;
        match self {
            LoadError::NotAbsolute => f.write_str("the package's folder is not an absolute path"),
            LoadError::Escapes => write!(f, "the path to {file} leaves the package's folder"),
            LoadError::Missing => write!(f, "no {file} in the package's folder"),
            LoadError::Link => write!(f, "{file} is a link"),
            LoadError::NotAFile => write!(f, "{file} is not a file"),
            LoadError::Open(cause) => write!(f, "the system would not open {file}: {cause}"),
            LoadError::NoEntry => write!(f, "{file} has no entry point"),
            LoadError::NoTable => write!(f, "{file} gave no table for this game"),
            LoadError::TooSmall { size } => write!(
                f,
                "{file}'s table is {size} bytes, less than this version's {}",
                abi::TABLE_V1_SIZE
            ),
            LoadError::Major { major } => write!(
                f,
                "{file}'s table is of major version {major}, not {}",
                abi::MAJOR
            ),
            LoadError::Misaligned => write!(f, "{file}'s table is not aligned"),
            LoadError::NullEntry { entry } => write!(f, "{file}'s table has no {entry} function"),
            LoadError::Foreign { entry } => {
                write!(f, "{file}'s table's {entry} function is not its own")
            }
            LoadError::Elsewhere => write!(
                f,
                "the system loaded or would load another file than the package's {file}, \
                 or cannot say which"
            ),
        }
    }
}

impl std::error::Error for LoadError {}

/// The adapter of a package, found and checked ([`locate`]): its file held
/// open, so that [`Located::load`] loads this file, whatever its path
/// names by then.
#[derive(Debug)]
pub struct Located {
    path: PathBuf,
    file: Held,
}

/// Finds the adapter of the package in `package`, if it is there and may
/// be loaded: `package` absolute with neither `.` nor `..`, the adapter a
/// file there (not a link), in `package` itself.
pub fn locate(package: &Path) -> Result<Located, LoadError> {
    if !package.is_absolute() {
        return Err(LoadError::NotAbsolute);
    }
    if package
        .components()
        .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
    {
        return Err(LoadError::Escapes);
    }
    let missing_or = |e: std::io::Error| match e.kind() {
        std::io::ErrorKind::NotFound => LoadError::Missing,
        _ => LoadError::Open(Cause::of_io(&e)),
    };
    // What is there, for the refusal's own words: what counts is asked
    // again of the file once it is open.
    let named = package.join(ADAPTER_FILE);
    let meta = std::fs::symlink_metadata(&named).map_err(missing_or)?;
    if meta.file_type().is_symlink() {
        return Err(LoadError::Link);
    }
    if !meta.is_file() {
        return Err(LoadError::NotAFile);
    }
    let folder = package
        .canonicalize()
        .map_err(|e| LoadError::Open(Cause::of_io(&e)))?;
    let path = folder.join(ADAPTER_FILE);
    let file = Held::open(&path).map_err(missing_or)?;
    if !file.is_file() {
        return Err(LoadError::NotAFile);
    }
    if file.path().as_deref().and_then(Path::parent) != Some(folder.as_path()) {
        return Err(LoadError::Escapes);
    }
    Ok(Located { path, file })
}

/// Opens the library at `path`, a full path: no search. Everything it
/// needs is bound now, so that a library that lacks a symbol of what it
/// is linked to is refused here instead of ending the game at the first
/// call that wants it (on Windows the loader binds a library's imports at
/// once by itself, but not those it was linked to load late).
fn open(path: &Path) -> Result<Library, LoadError> {
    #[cfg(windows)]
    {
        use libloading::os::windows::{
            LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
        };
        // SAFETY: a library of the game's own package, its initializers
        // run as any library's; its dependencies looked for in its folder
        // and the system's alone.
        unsafe {
            libloading::os::windows::Library::load_with_flags(
                path,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        }
        .map(Library::from)
        .map_err(|e| LoadError::Open(Cause::of_loader(&e)))
    }
    #[cfg(unix)]
    {
        use libloading::os::unix::{RTLD_LOCAL, RTLD_NOW};
        // SAFETY: a library of the game's own package, by its full path,
        // its initializers run as any library's.
        unsafe { libloading::os::unix::Library::open(Some(path), RTLD_NOW | RTLD_LOCAL) }
            .map(Library::from)
            .map_err(|e| LoadError::Open(Cause::of_loader(&e)))
    }
}

/// How far an adapter has gone: each of its functions is called in one of
/// these alone, and none comes back.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
enum Phase {
    /// Loaded: the restart check, then the start.
    #[default]
    Loaded,
    /// Its services started: everything but those two.
    Started,
    /// They did not start, or ended: nothing is called any more.
    Over,
}

/// What the host keeps of the adapter's word.
#[derive(Default)]
struct State {
    phase: Phase,
    /// The player's account; `None` unknown.
    account: Option<u64>,
    /// The first account named under this generation: the only one it may
    /// name.
    named: Option<u64>,
    /// Two were, so nobody can say whose this generation is.
    doubted: bool,
    generation: u32,
    overlay: bool,
    /// What the adapter said it can do when it was last read.
    bits: u64,
    /// Requests made and not done, with the generation they were made
    /// under, at most [`REQUESTS_MOST`].
    pending: VecDeque<(u64, u32)>,
    /// Requests done under the current generation, `(id, taken)`, that
    /// the game has not asked for yet, at most [`REQUESTS_MOST`].
    done: VecDeque<(u64, bool)>,
    /// Requests dropped past [`REQUESTS_MOST`], pending or done.
    forgotten: u64,
    /// What the game has not polled yet, at most [`EVENTS_MOST`].
    events: VecDeque<Event>,
    /// Events dropped past [`EVENTS_MOST`].
    dropped: u64,
}

/// Without the accounts' ids, which are the player's own business: never
/// in a record or in what is printed. Whether one is known is said.
impl std::fmt::Debug for State {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let State {
            phase,
            account,
            named: _,
            doubted,
            generation,
            overlay,
            bits,
            pending,
            done,
            forgotten,
            events,
            dropped,
        } = self;
        f.debug_struct("State")
            .field("phase", phase)
            .field("known", &account.is_some())
            .field("doubted", doubted)
            .field("generation", generation)
            .field("overlay", overlay)
            .field("bits", bits)
            .field("pending", pending)
            .field("done", done)
            .field("forgotten", forgotten)
            .field("events", events)
            .field("dropped", dropped)
            .finish_non_exhaustive()
    }
}

/// Appends `item`, the oldest dropped where [`REQUESTS_MOST`] are kept:
/// how many were.
fn keep<T>(items: &mut VecDeque<T>, item: T) -> u64 {
    let full = items.len() >= REQUESTS_MOST;
    if full {
        items.pop_front();
    }
    items.push_back(item);
    u64::from(full)
}

impl State {
    /// Keeps `e` for the game's next poll. Past [`EVENTS_MOST`] the
    /// oldest goes, an account's change only where nothing else is kept:
    /// each of those is superseded by the ones after it, and the last is
    /// never dropped.
    fn tell(&mut self, e: Event) {
        if self.events.len() >= EVENTS_MOST {
            let oldest = self
                .events
                .iter()
                .position(|e| !matches!(e, Event::AccountChanged { .. }))
                .unwrap_or(0);
            self.events.remove(oldest);
            self.dropped += 1;
        }
        self.events.push_back(e);
    }

    /// The adapter says the player's account (0: unknown) at `generation`,
    /// no older than the last. A newer generation is a change, whoever it
    /// is. Within one generation the account may only become known, or
    /// unknown, which is told as well: another account under it breaks the
    /// contract, and the player is then unknown until a newer generation.
    fn account(&mut self, account: u64, generation: u32) {
        let account = (account != 0).then_some(account);
        let newer = generation > self.generation;
        if newer {
            self.generation = generation;
            self.named = None;
            self.doubted = false;
        }
        let another = account.is_some() && self.named.is_some_and(|n| Some(n) != account);
        self.doubted |= another;
        self.named = self.named.or(account);
        if newer || another {
            self.pending.clear();
            self.done.clear();
        }
        let account = account.filter(|_| !self.doubted);
        if newer || account != self.account {
            self.account = account;
            self.tell(Event::AccountChanged {
                generation: self.generation,
            });
        }
    }

    /// The overlay is `shown` now: told where that is news.
    fn overlay(&mut self, shown: bool) {
        if self.overlay != shown {
            self.overlay = shown;
            self.tell(if shown {
                Event::OverlayShown
            } else {
                Event::OverlayHidden
            });
        }
    }
}

/// The most events kept for the game's next [`Services::poll`]: more than
/// one of them and the start read together today, so a guard.
pub const EVENTS_MOST: usize = 256;

/// The most requests kept that are not done, and the most kept that are
/// and [`Services::done`] has not given yet: an adapter that never says
/// one is done, or a game that never asks, keeps no more.
pub const REQUESTS_MOST: usize = 256;

/// The most events read from the adapter in one [`Services::poll`].
const POLL_MOST: usize = 64;

/// A table's functions, every one given ([`Functions::of`] refuses a
/// table with a null one).
#[derive(Copy, Clone)]
struct Functions {
    restart_check: unsafe extern "C" fn() -> u32,
    initialize: unsafe extern "C" fn() -> i32,
    capabilities: unsafe extern "C" fn() -> u64,
    submit: unsafe extern "C" fn(request: *const abi::Request) -> u64,
    poll: unsafe extern "C" fn(out: *mut abi::Event, max: u32) -> u32,
    shutdown: unsafe extern "C" fn(),
}

impl Functions {
    /// The table's functions, or the first that is null, by name.
    fn of(table: &abi::Table) -> Result<Functions, LoadError> {
        fn given<F>(f: Option<F>, entry: &'static str) -> Result<F, LoadError> {
            f.ok_or(LoadError::NullEntry { entry })
        }
        Ok(Functions {
            restart_check: given(table.restart_check, "restart_check")?,
            initialize: given(table.initialize, "initialize")?,
            capabilities: given(table.capabilities, "capabilities")?,
            submit: given(table.submit, "submit")?,
            poll: given(table.poll, "poll")?,
            shutdown: given(table.shutdown, "shutdown")?,
        })
    }

    /// Whether the system loaded every function from `file`, the
    /// adapter's; else the first that lies elsewhere, by name. An adapter in C that does not make its functions `static`
    /// may have written another library's function of the same name into
    /// its table (on Linux `poll` and `shutdown` are the C library's too).
    fn all_in(&self, file: &Held) -> Result<(), LoadError> {
        for (entry, f) in [
            (
                "restart_check",
                self.restart_check as *const std::ffi::c_void,
            ),
            ("initialize", self.initialize as *const _),
            ("capabilities", self.capabilities as *const _),
            ("submit", self.submit as *const _),
            ("poll", self.poll as *const _),
            ("shutdown", self.shutdown as *const _),
        ] {
            if !file.holds(f) {
                return Err(LoadError::Foreign { entry });
            }
        }
        Ok(())
    }
}

/// A loaded adapter.
pub struct Adapter {
    /// The table's version, `(major, minor)`.
    version: (u16, u16),
    /// Its functions, none null; their library is never unloaded.
    functions: Functions,
    state: RefCell<State>,
}

impl Located {
    /// Where the adapter was found, every link on the way followed.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads the file found, its table checked before any of its
    /// functions is called: aligned, this major version, at least its
    /// size, none of its functions null or another library's.
    pub fn load(self) -> Result<Adapter, LoadError> {
        let name = self.file.loader_name(&self.path);
        // Before anything is opened: what is opened has run its
        // initializers by the time anything can be asked of it.
        #[cfg(target_os = "macos")]
        if file::stood_in_for(&name, |var| std::env::var_os(var)) {
            return Err(LoadError::Elsewhere);
        }
        // Never unloaded, and the file never closed (the module's words).
        let library = ManuallyDrop::new(open(&name)?);
        let file = ManuallyDrop::new(self.file);
        Adapter::of(&library, &file)
    }
}

impl Adapter {
    /// The adapter of the package in `package`: found ([`locate`]) and
    /// loaded ([`Located::load`]).
    pub fn load(package: &Path) -> Result<Adapter, LoadError> {
        locate(package)?.load()
    }

    /// The adapter that `library`, opened from `file`, is.
    fn of(library: &Library, file: &Held) -> Result<Adapter, LoadError> {
        // SAFETY: `ENTRY` is NUL-terminated, and the symbol is read as
        // the type the contract gives it (`Entry`), in an `Option`: the
        // system may answer a symbol whose value is null, which no
        // function pointer may be (`None` here). An adapter that
        // exports something else under that name breaks the contract
        // in a way no check here can see: the adapter is trusted as far
        // as the package that ships it is.
        let entry: abi::Entry = unsafe { library.get::<Option<abi::Entry>>(abi::ENTRY) }
            .ok()
            .and_then(|s| *s)
            .ok_or(LoadError::NoEntry)?;
        // Before anything of it is called: the file the system took it
        // from is the one checked, not another.
        if !file.holds(entry as *const std::ffi::c_void) {
            return Err(LoadError::Elsewhere);
        }
        let host = abi::HostInfo::current();
        // SAFETY: the contract's entry point; `host` lives through the
        // call, and the contract lets the adapter keep no pointer to it.
        let table = unsafe { entry(&host) };
        if table.is_null() {
            return Err(LoadError::NoTable);
        }
        if !table.is_aligned() {
            return Err(LoadError::Misaligned);
        }
        // SAFETY: non-null and aligned for a table (so for its header,
        // whose alignment is no greater), and by the contract the
        // entry's table lives while the library is loaded, which it
        // stays. Only the header is read: every table begins with it,
        // whatever its size.
        let header = unsafe { table.cast::<abi::Header>().read() };
        if header.major != abi::MAJOR {
            return Err(LoadError::Major {
                major: header.major,
            });
        }
        if header.size < abi::TABLE_V1_SIZE {
            return Err(LoadError::TooSmall { size: header.size });
        }
        // SAFETY: as above, and at least this version's table long, as
        // the table says of itself. Every bit pattern is a `Table`: each
        // function is an `Option`, null being `None`.
        let table = unsafe { table.read() };
        let functions = Functions::of(&table)?;
        functions.all_in(file)?;
        Ok(Adapter {
            version: (header.major, header.minor),
            functions,
            state: RefCell::new(State::default()),
        })
    }

    /// The adapter's version, `(major, minor)`.
    pub fn version(&self) -> (u16, u16) {
        self.version
    }

    /// Whether the platform starts the game again its own way (this
    /// process then ends): asked before [`Adapter::initialize`], and
    /// after it never so, the adapter not asked.
    pub fn restart_check(&self) -> bool {
        if self.state.borrow().phase != Phase::Loaded {
            return false;
        }
        // SAFETY: a function of the table, not null (`Functions::of`),
        // its library loaded for good; it takes nothing.
        unsafe { (self.functions.restart_check)() == abi::restart::RELAUNCHING }
    }

    /// Starts the platform's services: whether they are started. Without
    /// them the adapter offers nothing. It is asked once: services that
    /// did not start, or ended, stay so.
    pub fn initialize(&self) -> bool {
        if self.state.borrow().phase == Phase::Loaded {
            // SAFETY: a function of the table, not null, its library
            // loaded for good; it takes nothing.
            let started = unsafe { (self.functions.initialize)() } == abi::status::OK;
            self.state.borrow_mut().phase = if started { Phase::Started } else { Phase::Over };
            self.pump();
        }
        self.state.borrow().phase == Phase::Started
    }

    /// Ends the services: what is pending, done or to be told is dropped,
    /// and nothing of the adapter is called after. Also when dropped.
    pub fn shutdown(&self) {
        if self.state.borrow().phase == Phase::Started {
            // SAFETY: a function of the table, not null, its library
            // loaded for good; it takes nothing, and nothing is called
            // after it (`Phase::Over`).
            unsafe { (self.functions.shutdown)() };
        }
        let mut state = self.state.borrow_mut();
        *state = State {
            phase: Phase::Over,
            generation: state.generation,
            forgotten: state.forgotten,
            dropped: state.dropped,
            ..State::default()
        };
    }

    /// Requests the host dropped so far because more than
    /// [`REQUESTS_MOST`] were kept: whether they were taken is not told.
    pub fn requests_dropped(&self) -> u64 {
        self.state.borrow().forgotten
    }

    /// Reads the adapter's events, a bounded number, and what it can do
    /// now: once a [`Services::poll`] and once as it starts. All that is
    /// asked of the host between two of them is answered from what it
    /// kept, so that every answer of a frame agrees with the others and
    /// with the events told.
    fn pump(&self) {
        if self.state.borrow().phase != Phase::Started {
            return;
        }
        let mut buffer = [abi::Event::default(); POLL_MOST];
        // SAFETY: a function of the table, not null, its library loaded
        // for good; `buffer` is ours, `POLL_MOST` events long, and the
        // contract lets the adapter write at most `max` of them during
        // the call. What it says it wrote is capped below, and every bit
        // pattern is an `Event` (integers only).
        let n = unsafe { (self.functions.poll)(buffer.as_mut_ptr(), POLL_MOST as u32) };
        let n = (n as usize).min(POLL_MOST);
        // SAFETY: a function of the table, not null, its library loaded
        // for good; it takes nothing.
        let bits = unsafe { (self.functions.capabilities)() };
        let mut state = self.state.borrow_mut();
        state.bits = bits;
        for e in &buffer[..n] {
            // The overlay's are of no account: it is whoever's the game is.
            match e.kind {
                // Of an account's past.
                abi::event::ACCOUNT if e.generation < state.generation => {}
                abi::event::ACCOUNT => state.account(e.account, e.generation),
                abi::event::OVERLAY_SHOWN => state.overlay(true),
                abi::event::OVERLAY_HIDDEN => state.overlay(false),
                // Of another account's request than the player's now: an
                // older one's, or one's the adapter has not told of, for
                // which nothing was asked.
                abi::event::DONE if e.generation != state.generation => {}
                abi::event::DONE => {
                    let generation = state.generation;
                    if let Some(at) = state
                        .pending
                        .iter()
                        .position(|&(id, g)| id == e.request && g == generation)
                    {
                        state.pending.remove(at);
                        let full = keep(&mut state.done, (e.request, e.value == 1));
                        state.forgotten += full;
                    }
                }
                _ => {}
            }
        }
    }

    /// A request handed to the adapter: its id, where the adapter took it.
    fn submit(&self, kind: u32, data: &[u8]) -> Option<u64> {
        let generation = self.state.borrow().generation;
        let request = abi::Request {
            kind,
            generation,
            data: data.as_ptr(),
            len: data.len() as u32,
        };
        // SAFETY: a function of the table, not null, its library loaded
        // for good; `request` and the `data.len()` bytes it
        // points at live through the call, and the contract lets the
        // adapter keep no pointer to them.
        let id = unsafe { (self.functions.submit)(&request) };
        if id == 0 {
            return None;
        }
        let mut state = self.state.borrow_mut();
        let full = keep(&mut state.pending, (id, generation));
        state.forgotten += full;
        Some(id)
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Services for Adapter {
    fn identity(&self) -> Identity {
        let state = self.state.borrow();
        match (state.phase, state.account) {
            (Phase::Started, Some(account)) => Identity::Known {
                account,
                generation: state.generation,
            },
            _ => Identity::Unknown,
        }
    }

    /// What the adapter says it can do, less what needs what it cannot
    /// give: nothing before it started, and nothing tied to the player
    /// (goals, the player's identity online) while the player is unknown.
    fn capabilities(&self) -> Capabilities {
        let state = self.state.borrow();
        if state.phase != Phase::Started {
            return Capabilities::NONE;
        }
        let has = |bit: u64| state.bits & bit != 0;
        let known = state.account.is_some();
        Capabilities {
            achievements: known && has(abi::capability::ACHIEVEMENTS),
            overlay: has(abi::capability::OVERLAY),
            text_entry: has(abi::capability::TEXT_ENTRY),
            online_identity: known && has(abi::capability::ONLINE_IDENTITY),
        }
    }

    fn unlock(&self, goal: &str) -> Option<u64> {
        if !self.capabilities().achievements {
            return None;
        }
        self.submit(abi::request::UNLOCK, goal.as_bytes())
    }

    fn overlay_shown(&self) -> bool {
        self.state.borrow().overlay
    }

    fn request_text_entry(&self, field: TextField) -> Option<u64> {
        if !self.capabilities().text_entry {
            return None;
        }
        let mut data = Vec::with_capacity(17);
        for v in [field.x, field.y, field.width, field.height] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        data.push(u8::from(field.multiline));
        self.submit(abi::request::TEXT_ENTRY, &data)
    }

    fn poll(&self) -> Vec<Event> {
        self.pump();
        std::mem::take(&mut self.state.borrow_mut().events).into()
    }

    fn done(&self) -> Vec<(u64, bool)> {
        std::mem::take(&mut self.state.borrow_mut().done).into()
    }

    fn events_dropped(&self) -> u64 {
        self.state.borrow().dropped
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of a test's own, removed with all in it when the test ends,
    /// however it ends.
    pub(crate) struct Scratch(PathBuf);

    impl std::ops::Deref for Scratch {
        type Target = Path;
        fn deref(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            // One a test shut is opened again, to be looked into.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
            }
            // Best effort: Windows keeps a file that is loaded.
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A fresh folder in the workspace's `target/`, said plainly.
    pub(crate) fn scratch(name: &str) -> Scratch {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/scratch/services-host")
            .join(format!("{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir.canonicalize().unwrap())
    }

    /// Too many events for one poll: the oldest goes, an account's change
    /// only once nothing else is kept, and never the last of them.
    #[test]
    fn the_events_kept_are_bounded_and_the_account_s_change_stays() {
        let mut state = State::default();
        state.tell(Event::AccountChanged { generation: 1 });
        for k in 0..EVENTS_MOST {
            state.overlay(k % 2 == 0);
        }
        state.tell(Event::AccountChanged { generation: 2 });
        assert_eq!(state.events.len(), EVENTS_MOST);
        assert_eq!(state.dropped, 2);
        assert_eq!(state.events[0], Event::AccountChanged { generation: 1 });
        for generation in 3..1000 {
            state.tell(Event::AccountChanged { generation });
        }
        assert_eq!(state.events.len(), EVENTS_MOST);
        assert_eq!(
            state.events.back(),
            Some(&Event::AccountChanged { generation: 999 })
        );
        assert!(
            state
                .events
                .iter()
                .all(|e| matches!(e, Event::AccountChanged { .. }))
        );
    }

    /// What the game is told of the account, and what is kept of what was
    /// asked for it: each step `(account, generation)` as the adapter says
    /// it, the account then known, and whether that was told.
    #[test]
    fn an_account_changes_with_its_generation() {
        let mut state = State::default();
        for (step, (account, generation), known, told) in [
            // The first known is told, at generation 0 too.
            (0, (7, 0), Some(7), true),
            (1, (7, 0), Some(7), false),
            // Unknown for a while, then known again.
            (2, (0, 0), None, true),
            (3, (0, 0), None, false),
            (4, (7, 0), Some(7), true),
            // Another account under the same generation: nobody's, and
            // told once, whoever is named then.
            (5, (8, 0), None, true),
            (6, (8, 0), None, false),
            (7, (7, 0), None, false),
            // A newer generation settles it, unknown first or not.
            (8, (0, 1), None, true),
            (9, (8, 1), Some(8), true),
            (10, (0, 1), None, true),
            (11, (7, 1), None, false),
            (12, (7, 2), Some(7), true),
        ] {
            state.events.clear();
            state.account(account, generation);
            assert_eq!(state.account, known, "step {step}");
            let expected = [Event::AccountChanged { generation }];
            assert_eq!(
                state.events,
                if told { &expected[..] } else { &[] },
                "step {step}"
            );
        }
        // What was asked for the account that is in doubt goes.
        state.pending.push_back((1, 2));
        state.done.push_back((2, true));
        state.account(9, 2);
        assert!(state.pending.is_empty() && state.done.is_empty());
    }

    /// Neither the account known nor the one named under its generation.
    #[test]
    fn what_is_kept_says_no_account_in_a_debug_text() {
        let mut state = State::default();
        state.account(76_001, 1);
        let known = format!("{state:?}");
        assert!(known.contains("known: true"), "{known}");
        state.account(0, 1);
        let unknown = format!("{state:?}");
        assert_eq!(state.named, Some(76_001));
        assert!(unknown.contains("known: false"), "{unknown}");
        for said in [known, unknown] {
            assert!(!said.contains("76001"), "{said}");
        }
    }

    #[test]
    fn a_package_without_an_adapter_has_none() {
        let dir = scratch("missing");
        assert_eq!(locate(&dir).err(), Some(LoadError::Missing));
        assert_eq!(Adapter::load(&dir).err(), Some(LoadError::Missing));
    }

    #[test]
    fn a_relative_folder_is_refused_and_no_search_path_is_asked() {
        // The bare name, a relative folder, the working directory: none
        // is looked in.
        for p in ["", ".", "package", "./package"] {
            assert_eq!(
                locate(Path::new(p)).err(),
                Some(LoadError::NotAbsolute),
                "{p:?}"
            );
        }
    }

    #[test]
    fn dots_in_the_folder_are_refused() {
        let dir = scratch("dots");
        std::fs::create_dir_all(dir.join("inner")).unwrap();
        std::fs::write(dir.join(ADAPTER_FILE), b"not a library").unwrap();
        assert_eq!(
            locate(&dir.join("inner").join("..")).err(),
            Some(LoadError::Escapes)
        );
        // The same folder said plainly is found.
        assert!(locate(&dir).is_ok());
    }

    #[test]
    fn a_folder_or_a_link_in_the_adapter_s_place_is_refused() {
        let dir = scratch("folder");
        std::fs::create_dir_all(dir.join(ADAPTER_FILE)).unwrap();
        assert_eq!(locate(&dir).err(), Some(LoadError::NotAFile));
        #[cfg(unix)]
        {
            let outside = scratch("outside");
            std::fs::write(outside.join(ADAPTER_FILE), b"x").unwrap();
            let package = scratch("linked");
            std::os::unix::fs::symlink(outside.join(ADAPTER_FILE), package.join(ADAPTER_FILE))
                .unwrap();
            assert_eq!(locate(&package).err(), Some(LoadError::Link));
            // Even a link to a file inside the package.
            let inside = scratch("inside");
            std::fs::write(inside.join("real"), b"x").unwrap();
            std::os::unix::fs::symlink(inside.join("real"), inside.join(ADAPTER_FILE)).unwrap();
            assert_eq!(locate(&inside).err(), Some(LoadError::Link));
        }
    }

    /// A package reached through a link to its folder is located where it
    /// is, its file the same.
    #[cfg(unix)]
    #[test]
    fn a_package_reached_through_a_link_is_followed() {
        let dir = scratch("behind-a-link");
        std::fs::write(dir.join(ADAPTER_FILE), b"x").unwrap();
        let links = scratch("the-link");
        let link = links.join("package");
        std::os::unix::fs::symlink(&*dir, &link).unwrap();
        assert_eq!(locate(&link).unwrap().path(), dir.join(ADAPTER_FILE));
    }

    #[test]
    fn a_file_that_is_no_library_is_not_opened() {
        let dir = scratch("not-a-library");
        std::fs::write(dir.join(ADAPTER_FILE), b"not a library").unwrap();
        assert!(matches!(
            Adapter::load(&dir).err(),
            Some(LoadError::Open(_))
        ));
    }
}
