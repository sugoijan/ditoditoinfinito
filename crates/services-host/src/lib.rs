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
//! package's own. No search path is asked, no environment variable read,
//! no working directory looked in. Any doubt is a refusal, and a refusal
//! leaves the game with no platform services at all.

use std::cell::RefCell;
use std::path::{Component, Path, PathBuf};

use ddi_platform::services::{Capabilities, Event, Identity, Services, TextField};
use ddi_services_abi as abi;
use libloading::Library;

pub use abi::ADAPTER_FILE;

/// Why no adapter was loaded.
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
    /// The system would not open it.
    Open(String),
    /// It has no [`abi::ENTRY`].
    NoEntry,
    /// Its entry gave no table for this game.
    NoTable,
    /// Its table is smaller than this major version's.
    TooSmall { size: u32 },
    /// Its table is of another major version.
    Major { major: u16 },
}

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
        Err(e) => return Err(LoadError::Open(e.kind().to_string())),
    };
    if meta.file_type().is_symlink() {
        return Err(LoadError::Link);
    }
    if !meta.is_file() {
        return Err(LoadError::NotAFile);
    }
    let folder = package
        .canonicalize()
        .map_err(|e| LoadError::Open(e.kind().to_string()))?;
    let resolved = file
        .canonicalize()
        .map_err(|e| LoadError::Open(e.kind().to_string()))?;
    if resolved.parent() != Some(folder.as_path()) {
        return Err(LoadError::Escapes);
    }
    Ok(resolved)
}

/// Opens the library at `path`, a full path: no search.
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
        .map_err(|e| LoadError::Open(e.to_string()))
    }
    #[cfg(not(windows))]
    {
        // SAFETY: a library of the game's own package, by its full path,
        // its initializers run as any library's.
        unsafe { Library::new(path) }.map_err(|e| LoadError::Open(e.to_string()))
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
    events: Vec<Event>,
}

/// The most events read from the adapter in one [`Services::poll`].
const POLL_MOST: usize = 64;

/// A loaded adapter.
pub struct Adapter {
    table: abi::Table,
    state: RefCell<State>,
    /// Kept loaded while the table is used: dropped last.
    _library: Library,
}

impl Adapter {
    /// The adapter of the package in `package` ([`locate`]), its table
    /// checked: this major version, at least its size.
    pub fn load(package: &Path) -> Result<Adapter, LoadError> {
        let path = locate(package)?;
        let library = open(&path)?;
        // SAFETY: the symbol is the contract's entry point, of its type.
        let entry: abi::Entry = unsafe { library.get::<abi::Entry>(abi::ENTRY) }
            .map(|s| *s)
            .map_err(|_| LoadError::NoEntry)?;
        let host = abi::HostInfo::current();
        // SAFETY: the entry takes a pointer valid for the call.
        let table = unsafe { entry(&host) };
        if table.is_null() {
            return Err(LoadError::NoTable);
        }
        // SAFETY: a table begins with its size and version, whatever its
        // size; the rest is read only once the size says it is there.
        let (size, major) = unsafe { ((*table).size, (*table).major) };
        if major != abi::MAJOR {
            return Err(LoadError::Major { major });
        }
        if size < abi::TABLE_V1_SIZE {
            return Err(LoadError::TooSmall { size });
        }
        // SAFETY: as large as this version's table, living while the
        // library is loaded, which the adapter keeps.
        let table = unsafe { *table };
        Ok(Adapter {
            table,
            state: RefCell::new(State::default()),
            _library: library,
        })
    }

    /// The adapter's version, `(major, minor)`.
    pub fn version(&self) -> (u16, u16) {
        (self.table.major, self.table.minor)
    }

    /// Whether the platform starts the game again its own way (this
    /// process then ends): the first call.
    pub fn restart_check(&self) -> bool {
        // SAFETY: the table's function, its library loaded.
        unsafe { (self.table.restart_check)() == abi::restart::RELAUNCHING }
    }

    /// Starts the platform's services: whether they started. Without
    /// them the adapter offers nothing.
    pub fn initialize(&self) -> bool {
        let mut state = self.state.borrow_mut();
        if !state.initialized && !state.shut {
            // SAFETY: the table's function, its library loaded.
            state.initialized = unsafe { (self.table.initialize)() } == abi::status::OK;
        }
        state.initialized
    }

    /// Ends the services: what is pending is dropped. Also when dropped.
    pub fn shutdown(&self) {
        let mut state = self.state.borrow_mut();
        if state.initialized && !state.shut {
            // SAFETY: the table's function, its library loaded.
            unsafe { (self.table.shutdown)() };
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

    /// Reads the adapter's events, a bounded number.
    fn pump(&self) {
        if !self.state.borrow().initialized {
            return;
        }
        let mut buffer = [abi::Event::default(); POLL_MOST];
        // SAFETY: the table's function, its library loaded, writing at
        // most `POLL_MOST` events into the buffer.
        let n = unsafe { (self.table.poll)(buffer.as_mut_ptr(), POLL_MOST as u32) };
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
                        state.events.push(Event::AccountChanged { generation });
                    }
                }
                abi::event::OVERLAY_SHOWN => {
                    state.overlay = true;
                    state.events.push(Event::OverlayShown);
                }
                abi::event::OVERLAY_HIDDEN => {
                    state.overlay = false;
                    state.events.push(Event::OverlayHidden);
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
        // SAFETY: the table's function, its library loaded; the request
        // and its bytes valid for the call.
        let id = unsafe { (self.table.submit)(&request) };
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
        // SAFETY: the table's function, its library loaded.
        let bits = unsafe { (self.table.capabilities)() };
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
        std::mem::take(&mut self.state.borrow_mut().events)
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
