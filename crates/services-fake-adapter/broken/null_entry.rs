//! A broken adapter for the host's tests: its entry point's symbol is
//! there and null, which the system's loader answers without an error.
//! macOS alone: elsewhere Rust's linking keeps a symbol written in
//! assembly out of the library, so it has no entry point at all. Built
//! by `build.rs`, never packaged.

#[cfg(target_os = "macos")]
std::arch::global_asm!(".globl _ddi_services_entry", "_ddi_services_entry = 0");
