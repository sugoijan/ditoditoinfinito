//! An adapter that works and says when it was opened: its initializer,
//! which the system runs as it opens the library and before anyone can ask
//! which file it is, writes the file `DDI_FAKE_MARKER` names. The host's
//! tests put it where the real one is, to see that none of its code runs.
//! Never packaged.

/// Writes the marker.
extern "C" fn opened() {
    if let Some(marker) = std::env::var_os("DDI_FAKE_MARKER") {
        let _ = std::fs::write(marker, b"opened");
    }
}

/// Where the system looks for what it runs as it opens a library.
#[used]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
#[cfg_attr(
    all(unix, not(target_os = "macos")),
    unsafe(link_section = ".init_array")
)]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
static OPENED: extern "C" fn() = opened;

/// The fake adapter's entry point, linked in with all that is behind it:
/// this library exports it as its own.
#[used]
static ENTRY: ddi_services_abi::Entry = ddi_services_fake_adapter::ddi_services_entry;
