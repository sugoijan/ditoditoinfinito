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
//! `..`; the file itself never a link, and the folder it resolves to the
//! package's own. The host reads no environment variable and looks in no
//! working directory. The system's loader may still map another file of
//! the adapter's name (macOS's looks in `DYLD_LIBRARY_PATH` by the file's
//! name before the full path it is given), so once the library is open
//! the host asks the system which file holds the entry point and refuses
//! unless it is the file it located, both paths canonical
//! ([`LoadError::Elsewhere`]). A package reached through a link (its
//! folder, or one above it) is followed once, by [`locate`]: the
//! adapter is opened by its resolved path, which is what the system then
//! names, so such a package loads. Any doubt is a refusal, and a refusal
//! leaves the game with no platform services at all.
//!
//! What this does not defend against, by system. An adapter ships only
//! in a package signed with the hardened runtime, where macOS's loader
//! ignores its environment variables; the default package is not, and
//! carries no adapter.
//!
//! - Every system: opening a library runs its initializers, before
//!   anything can check which file was opened, so a file refused for
//!   being another has already run its code. A hard link in the package
//!   to a file elsewhere is the package's file. Between [`locate`] and
//!   the opening, whoever may write the package's folder can replace
//!   the file (the comparison is by path, not by content). The package's
//!   folder is what the caller gives: once wired, the executable's
//!   folder, which a link (or a hard link) to the game placed in a
//!   folder someone can write moves there. The adapter's own
//!   dependencies are found by the system's usual rules.
//! - macOS: `DYLD_INSERT_LIBRARIES` (any library, into the whole
//!   process), and the adapter's dependencies through `@rpath`,
//!   `DYLD_LIBRARY_PATH` and `DYLD_FALLBACK_LIBRARY_PATH`. The adapter
//!   itself, mapped from `DYLD_LIBRARY_PATH`, is refused, after its
//!   initializers ran.
//! - Linux: `LD_PRELOAD` (into the whole process), and the adapter's
//!   dependencies through `LD_LIBRARY_PATH`, its RPATH or RUNPATH and
//!   `ld.so.cache`. The adapter itself is never searched for: a path with
//!   a slash is opened as it is.
//! - Windows (type-checked only: nothing here has run on Windows): the
//!   adapter's dependencies are looked for in its folder and the
//!   system's alone, but KnownDLLs still apply, and a redirection (a
//!   `.local` folder under the `DevOverrideEnable` policy, or a manifest)
//!   can stand another file in, which takes an administrator or write
//!   access to the package's folder.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::{Component, Path, PathBuf};

use ddi_platform::services::{Capabilities, Event, Identity, Services, TextField};
use ddi_services_abi as abi;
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
    /// package's adapter, or cannot say which file holds it.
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
                "the system loaded another file than the package's {file}, or cannot say which"
            ),
        }
    }
}

impl std::error::Error for LoadError {}

/// Where the adapter of the package in `package` is, if it is there and
/// may be loaded: `package` absolute with neither `.` nor `..`, the
/// adapter a file there (not a link) resolving into `package` itself.
pub fn locate(package: &Path) -> Result<PathBuf, LoadError> {
    if !package.is_absolute() {
        return Err(LoadError::NotAbsolute);
    }
    if package
        .components()
        .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
    {
        return Err(LoadError::Escapes);
    }
    let file = package.join(ADAPTER_FILE);
    let meta = match std::fs::symlink_metadata(&file) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(LoadError::Missing),
        Err(e) => return Err(LoadError::Open(Cause::of_io(&e))),
    };
    if meta.file_type().is_symlink() {
        return Err(LoadError::Link);
    }
    if !meta.is_file() {
        return Err(LoadError::NotAFile);
    }
    let folder = package
        .canonicalize()
        .map_err(|e| LoadError::Open(Cause::of_io(&e)))?;
    let resolved = file
        .canonicalize()
        .map_err(|e| LoadError::Open(Cause::of_io(&e)))?;
    if resolved.parent() != Some(folder.as_path()) {
        return Err(LoadError::Escapes);
    }
    Ok(resolved)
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

/// The file the system holds the code at `address` in, as the system
/// names it; `None` where it cannot say.
#[cfg(unix)]
fn image_of(address: *const std::ffi::c_void) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    // SAFETY: `Dl_info` is plain data (integers and pointers), for which
    // all zeros is a value.
    let mut info: libc::Dl_info = unsafe { std::mem::zeroed() };
    // SAFETY: `dladdr` only looks `address` up among the images loaded
    // (it reads nothing at it) and writes `info`, ours.
    if unsafe { libc::dladdr(address, &mut info) } == 0 || info.dli_fname.is_null() {
        return None;
    }
    // SAFETY: `dli_fname` is a NUL-terminated string the loader keeps
    // while the image stays loaded, which the caller's library keeps it;
    // it is copied here at once.
    let name = unsafe { std::ffi::CStr::from_ptr(info.dli_fname) };
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(name.to_bytes())))
}

/// The file the system holds the code at `address` in, as the system
/// names it; `None` where it cannot say.
#[cfg(windows)]
fn image_of(address: *const std::ffi::c_void) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::HMODULE;
    use windows_sys::Win32::System::LibraryLoader::{
        GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        GetModuleFileNameW, GetModuleHandleExW,
    };
    let mut module: HMODULE = std::ptr::null_mut();
    // SAFETY: with `FROM_ADDRESS` the name argument is an address looked
    // up among the modules loaded (nothing is read at it); `module` is
    // ours to write; `UNCHANGED_REFCOUNT` takes no reference, the
    // caller's library keeping the module loaded.
    let found = unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            address.cast(),
            &mut module,
        )
    };
    if found == 0 || module.is_null() {
        return None;
    }
    let mut name = vec![0u16; 32_768];
    // SAFETY: `name` is ours, as long as the length given; the system
    // writes at most that many units into it.
    let n = unsafe { GetModuleFileNameW(module, name.as_mut_ptr(), name.len() as u32) } as usize;
    // 0: failed; the whole buffer: cut short.
    if n == 0 || n >= name.len() {
        return None;
    }
    Some(PathBuf::from(std::ffi::OsString::from_wide(&name[..n])))
}

/// Whether `held`, the file the system says it loaded, is `located`, the
/// adapter [`locate`] found (canonical): `held` made canonical first, so
/// that a link on the way to either is followed alike.
fn same_file(located: &Path, held: Option<&Path>) -> Result<(), LoadError> {
    let held = held
        .and_then(|h| h.canonicalize().ok())
        .ok_or(LoadError::Elsewhere)?;
    if held == located {
        Ok(())
    } else {
        Err(LoadError::Elsewhere)
    }
}

/// What the host keeps of the adapter's word.
#[derive(Debug, Default)]
struct State {
    initialized: bool,
    shut: bool,
    /// The player's account; `None` unknown.
    account: Option<u64>,
    generation: u32,
    overlay: bool,
    /// Requests made and not done, with the generation they were made
    /// under.
    pending: Vec<(u64, u32)>,
    /// Requests done under the current generation: `(id, taken)`.
    done: Vec<(u64, bool)>,
    /// What the game has not polled yet, the newest [`EVENTS_MOST`].
    events: VecDeque<Event>,
    /// Events dropped, oldest first, past [`EVENTS_MOST`].
    dropped: u64,
}

impl State {
    /// Keeps `e` for the game's next poll, dropping the oldest past
    /// [`EVENTS_MOST`] (a game that asks every frame and never polls,
    /// an adapter that repeats itself).
    fn tell(&mut self, e: Event) {
        if self.events.len() >= EVENTS_MOST {
            self.events.pop_front();
            self.dropped += 1;
        }
        self.events.push_back(e);
    }
}

/// The most events kept for the game's next [`Services::poll`].
pub const EVENTS_MOST: usize = 256;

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

    /// Whether the system holds every function in `image`, the file it
    /// holds the entry point in; else the first that lies elsewhere, by
    /// name. An adapter in C that does not make its functions `static`
    /// may have written another library's function of the same name into
    /// its table (on Linux `poll` and `shutdown` are the C library's too).
    fn all_in(&self, image: &Path) -> Result<(), LoadError> {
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
            if image_of(f).as_deref() != Some(image) {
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
    /// Its functions, none null. Each is called only while `_library`
    /// is loaded: fields drop in their order, the library last, and
    /// [`Adapter`]'s `Drop` (shutdown) runs before any of them.
    functions: Functions,
    state: RefCell<State>,
    /// Kept loaded while the table is used: dropped last.
    _library: Library,
}

impl Adapter {
    /// The adapter of the package in `package` ([`locate`]), its table
    /// checked before any of its functions is called: aligned, this
    /// major version, at least its size, none of its functions null or
    /// another library's.
    pub fn load(package: &Path) -> Result<Adapter, LoadError> {
        let path = locate(package)?;
        let library = open(&path)?;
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
        // from is the one located, not another of the same name.
        let image = image_of(entry as *const std::ffi::c_void);
        same_file(&path, image.as_deref())?;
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
        // entry's table lives while the library is loaded, which
        // `library` keeps it. Only the header is read: every table
        // begins with it, whatever its size.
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
        functions.all_in(&image.ok_or(LoadError::Elsewhere)?)?;
        Ok(Adapter {
            version: (header.major, header.minor),
            functions,
            state: RefCell::new(State::default()),
            _library: library,
        })
    }

    /// The adapter's version, `(major, minor)`.
    pub fn version(&self) -> (u16, u16) {
        self.version
    }

    /// Whether the platform starts the game again its own way (this
    /// process then ends): the first call.
    pub fn restart_check(&self) -> bool {
        // SAFETY: a function of the table, not null (`Functions::of`),
        // its library loaded while `self` lives; it takes nothing.
        unsafe { (self.functions.restart_check)() == abi::restart::RELAUNCHING }
    }

    /// Starts the platform's services: whether they started. Without
    /// them the adapter offers nothing.
    pub fn initialize(&self) -> bool {
        let mut state = self.state.borrow_mut();
        if !state.initialized && !state.shut {
            // SAFETY: a function of the table, not null, its library
            // loaded while `self` lives; it takes nothing.
            state.initialized = unsafe { (self.functions.initialize)() } == abi::status::OK;
        }
        state.initialized
    }

    /// Ends the services: what is pending is dropped. Also when dropped.
    pub fn shutdown(&self) {
        let mut state = self.state.borrow_mut();
        if state.initialized && !state.shut {
            // SAFETY: a function of the table, not null, its library
            // loaded while `self` lives (`Drop` calls this before the
            // library goes); it takes nothing, and nothing is called
            // after it (`shut`).
            unsafe { (self.functions.shutdown)() };
        }
        state.shut = true;
        state.initialized = false;
        state.pending.clear();
    }

    /// Requests done since the last call, under the current account
    /// generation: `(id, taken)`. What an older generation asked is
    /// never reported.
    pub fn done(&self) -> Vec<(u64, bool)> {
        self.pump();
        std::mem::take(&mut self.state.borrow_mut().done)
    }

    /// Events dropped so far, past [`EVENTS_MOST`] kept for the game.
    pub fn events_dropped(&self) -> u64 {
        self.state.borrow().dropped
    }

    /// Reads the adapter's events, a bounded number.
    fn pump(&self) {
        if !self.state.borrow().initialized {
            return;
        }
        let mut buffer = [abi::Event::default(); POLL_MOST];
        // SAFETY: a function of the table, not null, its library loaded
        // while `self` lives; `buffer` is ours, `POLL_MOST` events long,
        // and the contract lets the adapter write at most `max` of them
        // during the call. What it says it wrote is capped below, and
        // every bit pattern is an `Event` (integers only).
        let n = unsafe { (self.functions.poll)(buffer.as_mut_ptr(), POLL_MOST as u32) };
        let n = (n as usize).min(POLL_MOST);
        let mut state = self.state.borrow_mut();
        for e in &buffer[..n] {
            if e.generation < state.generation {
                continue;
            }
            match e.kind {
                abi::event::ACCOUNT => {
                    let changed = e.generation > state.generation;
                    state.generation = e.generation;
                    state.account = (e.account != 0).then_some(e.account);
                    if changed {
                        let generation = state.generation;
                        state.pending.retain(|&(_, g)| g == generation);
                        state.done.clear();
                        state.tell(Event::AccountChanged { generation });
                    }
                }
                abi::event::OVERLAY_SHOWN => {
                    state.overlay = true;
                    state.tell(Event::OverlayShown);
                }
                abi::event::OVERLAY_HIDDEN => {
                    state.overlay = false;
                    state.tell(Event::OverlayHidden);
                }
                abi::event::DONE => {
                    let generation = state.generation;
                    if let Some(at) = state
                        .pending
                        .iter()
                        .position(|&(id, g)| id == e.request && g == generation)
                    {
                        state.pending.remove(at);
                        state.done.push((e.request, e.value == 1));
                    }
                }
                _ => {}
            }
        }
    }

    fn submit(&self, kind: u32, data: &[u8]) -> bool {
        let generation = self.state.borrow().generation;
        let request = abi::Request {
            kind,
            generation,
            data: data.as_ptr(),
            len: data.len() as u32,
        };
        // SAFETY: a function of the table, not null, its library loaded
        // while `self` lives; `request` and the `data.len()` bytes it
        // points at live through the call, and the contract lets the
        // adapter keep no pointer to them.
        let id = unsafe { (self.functions.submit)(&request) };
        if id == 0 {
            return false;
        }
        self.state.borrow_mut().pending.push((id, generation));
        true
    }
}

impl Drop for Adapter {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl Services for Adapter {
    fn identity(&self) -> Identity {
        self.pump();
        let state = self.state.borrow();
        match (state.initialized, state.account) {
            (true, Some(account)) => Identity::Known {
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
        self.pump();
        let state = self.state.borrow();
        if !state.initialized {
            return Capabilities::NONE;
        }
        // SAFETY: a function of the table, not null, its library loaded
        // while `self` lives; it takes nothing.
        let bits = unsafe { (self.functions.capabilities)() };
        let has = |bit: u64| bits & bit != 0;
        let known = state.account.is_some();
        Capabilities {
            achievements: known && has(abi::capability::ACHIEVEMENTS),
            overlay: has(abi::capability::OVERLAY),
            text_entry: has(abi::capability::TEXT_ENTRY),
            online_identity: known && has(abi::capability::ONLINE_IDENTITY),
        }
    }

    fn unlock(&self, goal: &str) -> bool {
        self.capabilities().achievements && self.submit(abi::request::UNLOCK, goal.as_bytes())
    }

    fn overlay_shown(&self) -> bool {
        self.pump();
        self.state.borrow().overlay
    }

    fn request_text_entry(&self, field: TextField) -> bool {
        if !self.capabilities().text_entry {
            return false;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder in the workspace's `target/`, said plainly.
    fn scratch(name: &str) -> PathBuf {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/scratch/services-host")
            .join(format!("{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    #[test]
    fn a_package_without_an_adapter_has_none() {
        let dir = scratch("missing");
        assert_eq!(locate(&dir), Err(LoadError::Missing));
        assert_eq!(Adapter::load(&dir).err(), Some(LoadError::Missing));
    }

    #[test]
    fn a_relative_folder_is_refused_and_no_search_path_is_asked() {
        // The bare name, a relative folder, the working directory: none
        // is looked in.
        for p in ["", ".", "package", "./package"] {
            assert_eq!(locate(Path::new(p)), Err(LoadError::NotAbsolute), "{p:?}");
        }
    }

    #[test]
    fn dots_in_the_folder_are_refused() {
        let dir = scratch("dots");
        std::fs::create_dir_all(dir.join("inner")).unwrap();
        std::fs::write(dir.join(ADAPTER_FILE), b"not a library").unwrap();
        assert_eq!(
            locate(&dir.join("inner").join("..")),
            Err(LoadError::Escapes)
        );
        // The same folder said plainly is found.
        assert!(locate(&dir).is_ok());
    }

    #[test]
    fn a_folder_or_a_link_in_the_adapter_s_place_is_refused() {
        let dir = scratch("folder");
        std::fs::create_dir_all(dir.join(ADAPTER_FILE)).unwrap();
        assert_eq!(locate(&dir), Err(LoadError::NotAFile));
        #[cfg(unix)]
        {
            let outside = scratch("outside");
            std::fs::write(outside.join(ADAPTER_FILE), b"x").unwrap();
            let package = scratch("linked");
            std::os::unix::fs::symlink(outside.join(ADAPTER_FILE), package.join(ADAPTER_FILE))
                .unwrap();
            assert_eq!(locate(&package), Err(LoadError::Link));
            // Even a link to a file inside the package.
            let inside = scratch("inside");
            std::fs::write(inside.join("real"), b"x").unwrap();
            std::os::unix::fs::symlink(inside.join("real"), inside.join(ADAPTER_FILE)).unwrap();
            assert_eq!(locate(&inside), Err(LoadError::Link));
        }
    }

    /// The comparison the host makes once a library is open: the file
    /// the system says it loaded is the located one, canonical both, or
    /// the library is refused. The system's own answer for code of this
    /// test is this test's executable.
    #[test]
    fn only_the_located_file_is_kept() {
        let dir = scratch("same-file");
        std::fs::write(dir.join(ADAPTER_FILE), b"x").unwrap();
        let located = locate(&dir).unwrap();
        assert_eq!(same_file(&located, Some(&located)), Ok(()));
        // A file of the same name in another folder.
        let other = scratch("same-file-other");
        std::fs::write(other.join(ADAPTER_FILE), b"x").unwrap();
        assert_eq!(
            same_file(&located, Some(&other.join(ADAPTER_FILE))),
            Err(LoadError::Elsewhere)
        );
        // No answer, or a file that is not there.
        assert_eq!(same_file(&located, None), Err(LoadError::Elsewhere));
        assert_eq!(
            same_file(&located, Some(&other.join("gone"))),
            Err(LoadError::Elsewhere)
        );
        #[cfg(unix)]
        {
            // A package reached through a link to its folder: located
            // as its resolved path, and the system's name for the file
            // through the link is the same file.
            let link = scratch("same-file-link").join("package");
            std::os::unix::fs::symlink(&dir, &link).unwrap();
            let through = locate(&link).unwrap();
            assert_eq!(through, located);
            assert_eq!(same_file(&through, Some(&link.join(ADAPTER_FILE))), Ok(()));
        }
        fn here() {}
        let exe = std::env::current_exe().unwrap().canonicalize().unwrap();
        assert_eq!(
            same_file(&exe, image_of(here as *const std::ffi::c_void).as_deref()),
            Ok(())
        );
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
