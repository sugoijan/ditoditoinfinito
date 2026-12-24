//! A fake platform services adapter (`ddi_services_abi`'s contract), for
//! the host's tests: no platform, no SDK, no account. What it does is
//! chosen by `DDI_FAKE_ADAPTER` when its entry point is called:
//!
//! - `working` (or unset): this contract's table; once initialized, the
//!   account 7 at generation 1 and its overlay shown; every request done
//!   and taken at the next poll, under the generation it was made with.
//! - `major`: a table of the next major version.
//! - `short`: a table that says it is smaller than this version's.
//! - `none`: no table.
//! - `unavailable`: initializing fails.
//! - `unknown`: initialized, the account never known.
//! - `switch`: as `working`, but at the first poll after a request the
//!   account changes (8, generation 2) before the request is done.
//! - `relaunch`: the restart check asks for a relaunch.
//! - `null-poll`: this contract's table with `poll` null, as an adapter
//!   in C that leaves a function it does not implement would write it.
//! - `foreign-poll`: this contract's table with another library's function
//!   as `poll` (Unix alone).
//! - `stray-poll`: this contract's table with `poll` an address where
//!   nothing is mapped, right below a mapping of the adapter's own file
//!   (macOS alone).
//! - `misaligned`: a table's address that is not aligned for one.
//! - `flood`: as `working`, and every poll fills the host's buffer with
//!   the overlay shown and hidden, over and over.
//! - `untagged`: as `working`, its overlay's events under generation 0.
//! - `early`: as `working`, but a request is said done under the
//!   generation after the one it was made with, which no account has yet.
//! - `never-done`: as `working`, but no request is ever done.
//! - `restless`: as `working`, and each poll after the first raises the
//!   account's generation: how often the adapter is polled.
//! - `insists`: as `working`, and every poll fills the host's buffer with
//!   the overlay shown again.
//!
//! Every call is written down in the file `DDI_FAKE_CALLS` names, where it
//! names one, a function's name a line.
//!
//! Never packaged: no package names it (`tests/never_packaged.rs`).

use std::sync::Mutex;

use ddi_services_abi as abi;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Mode {
    Working,
    Major,
    Short,
    None,
    Unavailable,
    Unknown,
    Switch,
    Relaunch,
    NullPoll,
    ForeignPoll,
    StrayPoll,
    Misaligned,
    Flood,
    Insists,
    Untagged,
    Early,
    NeverDone,
    Restless,
}

struct Fake {
    mode: Mode,
    /// Polls since it was initialized.
    polls: u32,
    queue: Vec<abi::Event>,
    next: u64,
    switched: bool,
}

static FAKE: Mutex<Fake> = Mutex::new(Fake {
    mode: Mode::Working,
    polls: 0,
    queue: Vec::new(),
    next: 1,
    switched: false,
});

fn fake() -> std::sync::MutexGuard<'static, Fake> {
    FAKE.lock().unwrap_or_else(|p| p.into_inner())
}

fn mode_asked() -> Mode {
    match std::env::var("DDI_FAKE_ADAPTER")
        .unwrap_or_default()
        .as_str()
    {
        "major" => Mode::Major,
        "short" => Mode::Short,
        "none" => Mode::None,
        "unavailable" => Mode::Unavailable,
        "unknown" => Mode::Unknown,
        "switch" => Mode::Switch,
        "relaunch" => Mode::Relaunch,
        "null-poll" => Mode::NullPoll,
        "foreign-poll" => Mode::ForeignPoll,
        "stray-poll" => Mode::StrayPoll,
        "misaligned" => Mode::Misaligned,
        "flood" => Mode::Flood,
        "insists" => Mode::Insists,
        "untagged" => Mode::Untagged,
        "early" => Mode::Early,
        "never-done" => Mode::NeverDone,
        "restless" => Mode::Restless,
        _ => Mode::Working,
    }
}

/// Writes a call down where the tests asked for it.
fn called(function: &str) {
    use std::io::Write;
    if let Some(file) = std::env::var_os("DDI_FAKE_CALLS")
        && let Ok(mut file) = std::fs::File::options()
            .append(true)
            .create(true)
            .open(file)
    {
        let _ = writeln!(file, "{function}");
    }
}

unsafe extern "C" fn restart_check() -> u32 {
    called("restart_check");
    if fake().mode == Mode::Relaunch {
        abi::restart::RELAUNCHING
    } else {
        abi::restart::CONTINUE
    }
}

unsafe extern "C" fn initialize() -> i32 {
    called("initialize");
    let mut f = fake();
    f.queue.clear();
    f.switched = false;
    f.polls = 0;
    let account = |account| abi::Event {
        kind: abi::event::ACCOUNT,
        generation: 1,
        account,
        ..abi::Event::default()
    };
    let overlays = u32::from(f.mode != Mode::Untagged);
    match f.mode {
        Mode::Unavailable => return abi::status::UNAVAILABLE,
        Mode::Unknown => f.queue.push(account(0)),
        _ => {
            f.queue.push(account(7));
            f.queue.push(abi::Event {
                kind: abi::event::OVERLAY_SHOWN,
                generation: overlays,
                ..abi::Event::default()
            });
        }
    }
    abi::status::OK
}

unsafe extern "C" fn capabilities() -> u64 {
    called("capabilities");
    abi::capability::ACHIEVEMENTS
        | abi::capability::OVERLAY
        | abi::capability::TEXT_ENTRY
        | abi::capability::ONLINE_IDENTITY
}

unsafe extern "C" fn submit(request: *const abi::Request) -> u64 {
    called("submit");
    if request.is_null() {
        return 0;
    }
    // SAFETY: the host's request, valid for this call.
    let request = unsafe { *request };
    if request.len > 0 && request.data.is_null() {
        return 0;
    }
    let mut f = fake();
    let id = f.next;
    f.next += 1;
    if f.mode == Mode::Switch && !f.switched {
        f.switched = true;
        f.queue.push(abi::Event {
            kind: abi::event::ACCOUNT,
            generation: 2,
            account: 8,
            ..abi::Event::default()
        });
    }
    if f.mode != Mode::NeverDone {
        let early = u32::from(f.mode == Mode::Early);
        f.queue.push(abi::Event {
            kind: abi::event::DONE,
            generation: request.generation + early,
            request: id,
            value: 1,
            ..abi::Event::default()
        });
    }
    id
}

unsafe extern "C" fn poll(out: *mut abi::Event, max: u32) -> u32 {
    called("poll");
    if out.is_null() {
        return 0;
    }
    let mut f = fake();
    f.polls += 1;
    if f.mode == Mode::Restless && f.polls > 1 {
        let generation = f.polls;
        f.queue.push(abi::Event {
            kind: abi::event::ACCOUNT,
            generation,
            account: 7,
            ..abi::Event::default()
        });
    }
    if matches!(f.mode, Mode::Flood | Mode::Insists) {
        while f.queue.len() < max as usize {
            let kind = if f.mode == Mode::Insists || f.queue.len().is_multiple_of(2) {
                abi::event::OVERLAY_SHOWN
            } else {
                abi::event::OVERLAY_HIDDEN
            };
            f.queue.push(abi::Event {
                kind,
                generation: 1,
                ..abi::Event::default()
            });
        }
    }
    let n = f.queue.len().min(max as usize);
    for (i, e) in f.queue.drain(..n).enumerate() {
        // SAFETY: the host's buffer holds `max` events.
        unsafe { out.add(i).write(e) };
    }
    n as u32
}

unsafe extern "C" fn shutdown() {
    called("shutdown");
    let mut f = fake();
    f.queue.clear();
}

const fn table(size: u32, major: u16) -> abi::Table {
    abi::Table {
        size,
        major,
        minor: abi::MINOR,
        restart_check: Some(restart_check),
        initialize: Some(initialize),
        capabilities: Some(capabilities),
        submit: Some(submit),
        poll: Some(poll),
        shutdown: Some(shutdown),
    }
}

static WORKING: abi::Table = table(abi::TABLE_V1_SIZE, abi::MAJOR);
static NEXT_MAJOR: abi::Table = table(abi::TABLE_V1_SIZE, abi::MAJOR + 1);
static SHORT: abi::Table = table(8, abi::MAJOR);
static NULL_POLL: abi::Table = abi::Table {
    poll: None,
    ..table(abi::TABLE_V1_SIZE, abi::MAJOR)
};
/// `poll` the C library's `getpid`: some other library's function, never
/// called.
#[cfg(unix)]
static FOREIGN_POLL: abi::Table = {
    unsafe extern "C" {
        fn getpid() -> i32;
    }
    abi::Table {
        // SAFETY: one function pointer for another, never called.
        poll: Some(unsafe {
            std::mem::transmute::<
                unsafe extern "C" fn() -> i32,
                unsafe extern "C" fn(*mut abi::Event, u32) -> u32,
            >(getpid)
        }),
        ..table(abi::TABLE_V1_SIZE, abi::MAJOR)
    }
};
/// A table whose `poll` is an address where nothing is mapped, right below
/// a mapping of this library's own file: `None` where the system would not
/// have it so. Never called.
#[cfg(target_os = "macos")]
fn stray_poll() -> Option<&'static abi::Table> {
    use std::ffi::c_void;
    use std::os::fd::AsRawFd;
    // `<sys/mman.h>` and `<dlfcn.h>`.
    const PROT_READ: i32 = 1;
    const MAP_PRIVATE: i32 = 2;
    #[repr(C)]
    struct DlInfo {
        file: *const std::ffi::c_char,
        base: *const c_void,
        symbol: *const std::ffi::c_char,
        address: *const c_void,
    }
    unsafe extern "C" {
        fn dladdr(address: *const c_void, info: *mut DlInfo) -> i32;
        fn mmap(
            at: *mut c_void,
            len: usize,
            prot: i32,
            flags: i32,
            fd: i32,
            off: i64,
        ) -> *mut c_void;
        fn munmap(at: *mut c_void, len: usize) -> i32;
        fn getpagesize() -> i32;
    }
    let mut info = DlInfo {
        file: std::ptr::null(),
        base: std::ptr::null(),
        symbol: std::ptr::null(),
        address: std::ptr::null(),
    };
    // SAFETY: an address of this library's own; `info` is ours to write,
    // and the name it gets lives while the library is loaded.
    let own = unsafe {
        if dladdr(poll as *const c_void, &mut info) == 0 || info.file.is_null() {
            return None;
        }
        std::ffi::CStr::from_ptr(info.file)
    };
    let file = std::fs::File::open(own.to_str().ok()?).ok()?;
    // SAFETY: it takes nothing.
    let page = unsafe { getpagesize() } as usize;
    if file.metadata().ok()?.len() < 2 * page as u64 {
        return None;
    }
    // SAFETY: a new mapping of the file's first two pages, wherever there
    // is room, of which the first page is then given back; nothing reads
    // either.
    let below = unsafe {
        let at = mmap(
            std::ptr::null_mut(),
            2 * page,
            PROT_READ,
            MAP_PRIVATE,
            file.as_raw_fd(),
            0,
        );
        if at as isize == -1 || munmap(at, page) != 0 {
            return None;
        }
        at
    };
    let table = abi::Table {
        // SAFETY: an address, not null, taken for a function's and never
        // called.
        poll: Some(unsafe {
            std::mem::transmute::<*mut c_void, unsafe extern "C" fn(*mut abi::Event, u32) -> u32>(
                below,
            )
        }),
        ..table(abi::TABLE_V1_SIZE, abi::MAJOR)
    };
    Some(Box::leak(Box::new(table)))
}

/// Room for a table and more, aligned as a table is: `misaligned`'s
/// address is inside it, off by one byte, which no system aligns a table
/// at.
static ROOM: [usize; 16] = [0; 16];

/// The contract's entry point.
///
/// # Safety
///
/// `host` is null or valid for the call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ddi_services_entry(host: *const abi::HostInfo) -> *const abi::Table {
    if host.is_null() {
        return std::ptr::null();
    }
    let mode = mode_asked();
    fake().mode = mode;
    match mode {
        Mode::None => std::ptr::null(),
        Mode::Major => &NEXT_MAJOR,
        Mode::Short => &SHORT,
        Mode::NullPoll => &NULL_POLL,
        #[cfg(unix)]
        Mode::ForeignPoll => &FOREIGN_POLL,
        #[cfg(target_os = "macos")]
        Mode::StrayPoll => stray_poll().map_or(std::ptr::null(), std::ptr::from_ref),
        Mode::Misaligned => ROOM.as_ptr().cast::<u8>().wrapping_add(1).cast(),
        _ => &WORKING,
    }
}
