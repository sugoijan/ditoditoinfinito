//! The contract between the game and a platform services adapter: a
//! dynamic library in the game's package that speaks for a platform
//! (plan `steam`, "Package and adapter"). One C entry point,
//! [`ENTRY`], returns a table of functions that says its version and
//! size; nothing else crosses.
//!
//! The rules both sides keep:
//!
//! - Only fixed-width integers, `#[repr(C)]` structs of them, and
//!   pointers with explicit lengths. No Rust type, no panic crosses: an
//!   adapter written in Rust catches its panics (or aborts) inside each
//!   function.
//! - A pointer the game passes is valid for that call alone: the adapter
//!   copies what it keeps. What the adapter writes goes into buffers the
//!   game owns ([`Table::poll`]).
//! - Requests are named by opaque ids the adapter gives ([`Table::submit`]);
//!   0 is no request.
//! - What belongs to an account carries its generation, the account's
//!   own event and a request's end ([`event::ACCOUNT`], [`event::DONE`]):
//!   the game drops what belongs to an older one. A request's end carries
//!   the generation the request was made under ([`Request::generation`]),
//!   and the game drops one of any generation but the player's now. The
//!   overlay's events belong to none, and their generation is not read.
//! - Versions: a table of another [`MAJOR`] is refused, and the game then
//!   has no platform services at all (fail closed). A newer [`MINOR`] only
//!   appends fields: [`Table::size`] says how far the adapter's table goes,
//!   and the game reads no further than both know.
//! - Every table begins with a [`Header`], whatever its version: the game
//!   reads it alone before it trusts the rest.
//! - Opening the adapter runs nothing it needs a platform for: its
//!   initializers (a constructor, a static) do no work, everything waits
//!   for [`Table::restart_check`] and [`Table::initialize`].
//! - The game opens the adapter by its open file, not by its path. On
//!   Linux `$ORIGIN` in its RUNPATH is therefore not the package's folder,
//!   and a platform library linked to that way is not found: the adapter
//!   opens it itself in [`Table::initialize`], from the folder of the
//!   file its own code is in (`dladdr`, then `readlink`). On macOS
//!   `@loader_path` is the package's folder, and on Windows the
//!   adapter's folder is searched.
//! - The adapter is bound whole as it is opened: one that lacks a symbol
//!   of a library it is linked to is refused.
//! - The table's address is aligned for [`Table`], and every function
//!   of the version is given (none null) and is the adapter's own code,
//!   not another library's: the game refuses any other. In C, make them
//!   `static`: a function named `poll` or `shutdown` that is not may be
//!   the C library's by the time the table is written.
//!
//! Known limits of version 1, for the first real adapter to settle:
//!
//! - Text entry cannot carry its text: [`Event`] is integers only, so
//!   [`request::TEXT_ENTRY`] can be taken but what the player typed has
//!   no way back, and the host never tells the game
//!   `ddi_platform::services::Event::TextEntered`. The text needs a
//!   function of the table's own (a buffer the game owns, its length
//!   given), appended in a minor version.
//! - [`Event`] and [`Request`] say no size of their own, so no minor
//!   version can append to them: [`Table::poll`]'s buffer steps by
//!   `size_of::<Event>()` as this version has it. Anything more comes
//!   through new functions of the table.
//! - Which thread calls is not said. The host calls from one thread at
//!   a time (it is not `Sync`), but it is `Send`, so it may be loaded on
//!   one thread and used on another; an adapter that needs its first
//!   thread for every call cannot count on it.

use std::mem::offset_of;

/// The entry point's symbol, NUL-terminated: an [`Entry`].
pub const ENTRY: &[u8] = b"ddi_services_entry\0";

/// The contract's major version: a change that breaks either side.
pub const MAJOR: u16 = 1;
/// Its minor version: fields appended to [`Table`].
pub const MINOR: u16 = 0;

/// The adapter's file name in the package's folder, by system.
pub const ADAPTER_FILE: &str = if cfg!(target_os = "macos") {
    "libddi_services.dylib"
} else if cfg!(windows) {
    "ddi_services.dll"
} else {
    "libddi_services.so"
};

/// What the game says of itself to the entry point.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct HostInfo {
    /// `size_of::<HostInfo>()` as the game knows it.
    pub size: u32,
    pub major: u16,
    pub minor: u16,
}

impl HostInfo {
    /// This contract's.
    pub const fn current() -> HostInfo {
        HostInfo {
            size: size_of::<HostInfo>() as u32,
            major: MAJOR,
            minor: MINOR,
        }
    }
}

/// The entry point: the adapter's table for a game that says `host`, or
/// null where it has none for it. The table lives until the process ends:
/// the game unloads no library it opened, whatever became of it. The
/// symbol itself is never null: the game refuses an adapter whose
/// [`ENTRY`] is.
pub type Entry = unsafe extern "C" fn(host: *const HostInfo) -> *const Table;

/// What [`Table::restart_check`] answers.
pub mod restart {
    /// Go on starting.
    pub const CONTINUE: u32 = 0;
    /// The platform starts the game again its own way: this process ends.
    pub const RELAUNCHING: u32 = 1;
}

/// What [`Table::initialize`] answers.
pub mod status {
    pub const OK: i32 = 0;
    /// The platform is not there or refused: no services.
    pub const UNAVAILABLE: i32 = 1;
}

/// [`Table::capabilities`]' bits.
pub mod capability {
    /// Goals earned are kept by the platform.
    pub const ACHIEVEMENTS: u64 = 1 << 0;
    /// The platform's overlay over the game.
    pub const OVERLAY: u64 = 1 << 1;
    /// The platform's text entry for controllers.
    pub const TEXT_ENTRY: u64 = 1 << 2;
    /// The platform vouches for the player to the game's server.
    pub const ONLINE_IDENTITY: u64 = 1 << 3;
}

/// [`Request::kind`]s.
pub mod request {
    /// A goal earned: [`super::Request::data`] its stable id's bytes.
    pub const UNLOCK: u32 = 1;
    /// The text entry over a field: `data` four little-endian `f32`s
    /// (x, y, width, height) and a byte, 1 for several lines.
    pub const TEXT_ENTRY: u32 = 2;
}

/// [`Event::kind`]s.
pub mod event {
    /// The player's account: [`super::Event::account`] its id (0:
    /// unknown), `generation` the account's generation, raised each time
    /// the account becomes another. Within one generation the account
    /// may become known or unknown, but never another: the game then
    /// takes the player as unknown until a newer one.
    pub const ACCOUNT: u32 = 1;
    /// The platform's overlay came up over the game; said again while it
    /// is up, it is not news and is passed over (as is
    /// [`OVERLAY_HIDDEN`] while it is down).
    pub const OVERLAY_SHOWN: u32 = 2;
    pub const OVERLAY_HIDDEN: u32 = 3;
    /// A request done: `request` its id, `generation` the one it was made
    /// under ([`super::Request::generation`]), `value` 1 taken, 0 refused.
    pub const DONE: u32 = 4;
}

/// A request the game makes.
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Request {
    pub kind: u32,
    /// The account generation the game made it under.
    pub generation: u32,
    /// `len` bytes, valid during the call alone.
    pub data: *const u8,
    pub len: u32,
}

/// Something the adapter tells the game.
#[repr(C)]
#[derive(Copy, Clone, Default, PartialEq, Eq)]
pub struct Event {
    pub kind: u32,
    /// The account generation it belongs to; not read where it belongs to
    /// none ([`event::OVERLAY_SHOWN`], [`event::OVERLAY_HIDDEN`]).
    pub generation: u32,
    pub request: u64,
    pub account: u64,
    pub value: i64,
}

/// Without the account's id, which is the player's own business: never in
/// a record or in what is printed.
impl std::fmt::Debug for Event {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Event {
            kind,
            generation,
            request,
            account: _,
            value,
        } = self;
        f.debug_struct("Event")
            .field("kind", kind)
            .field("generation", generation)
            .field("request", request)
            .field("value", value)
            .finish_non_exhaustive()
    }
}

/// What every table begins with, whatever its version: all the game reads
/// of one before its size says how much more there is. [`Table`]'s first
/// three fields.
#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// `size_of` the adapter's table.
    pub size: u32,
    pub major: u16,
    pub minor: u16,
}

/// The adapter's functions, major version 1. Later minor versions append
/// fields after these.
///
/// Every function of the version is given: the game refuses a table
/// with a null one before it calls anything. Each is an `Option` so
/// that a null one is a value the game can see (`None` is the null
/// pointer: the layout is C's, one function pointer each).
#[repr(C)]
#[derive(Copy, Clone, Debug)]
pub struct Table {
    /// `size_of` the adapter's table.
    pub size: u32,
    pub major: u16,
    pub minor: u16,
    /// The first call, before the game takes its folder's lock: whether
    /// the platform starts the game again its own way ([`restart`]).
    /// Never called once [`Table::initialize`] was.
    pub restart_check: Option<unsafe extern "C" fn() -> u32>,
    /// Starts the platform's services ([`status`]): called at most once.
    /// After any answer but [`status::OK`] nothing of the adapter is
    /// called again, [`Table::shutdown`] neither.
    pub initialize: Option<unsafe extern "C" fn() -> i32>,
    /// What the services can do now ([`capability`]): asked after each
    /// [`Table::poll`].
    pub capabilities: Option<unsafe extern "C" fn() -> u64>,
    /// Takes a request: its id, 0 where refused.
    pub submit: Option<unsafe extern "C" fn(request: *const Request) -> u64>,
    /// Writes up to `max` events into `out`, in the order they happened:
    /// how many. Called once a frame, and once as the services start;
    /// what does not fit waits for the next call.
    pub poll: Option<unsafe extern "C" fn(out: *mut Event, max: u32) -> u32>,
    /// Ends the services, once, where they had started: pending work
    /// dropped. Nothing is called after.
    pub shutdown: Option<unsafe extern "C" fn()>,
}

/// The size of a major version 1 table with no minor additions: the least
/// a table the game reads may say.
pub const TABLE_V1_SIZE: u32 = size_of::<Table>() as u32;

// The header and six function pointers, each `Option` of one the size of
// a pointer: the layout a C adapter writes.
const _: () = assert!(size_of::<Table>() == 8 + 6 * size_of::<usize>());
const _: () = assert!(align_of::<Table>() == align_of::<usize>());
// A table's first three fields are its header, field for field.
const _: () = assert!(size_of::<Header>() == 8 && align_of::<Header>() <= align_of::<Table>());
const _: () = assert!(
    offset_of!(Header, size) == offset_of!(Table, size)
        && offset_of!(Header, major) == offset_of!(Table, major)
        && offset_of!(Header, minor) == offset_of!(Table, minor)
);
const _: () = assert!(
    offset_of!(Table, size) == 0 && offset_of!(Table, major) == 4 && offset_of!(Table, minor) == 6
);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_event_s_debug_text_says_no_account() {
        let e = Event {
            kind: event::ACCOUNT,
            generation: 2,
            request: 3,
            account: 76_001,
            value: 4,
        };
        assert_eq!(
            format!("{e:?}"),
            "Event { kind: 1, generation: 2, request: 3, value: 4, .. }"
        );
    }
}
