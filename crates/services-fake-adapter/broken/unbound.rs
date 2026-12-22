//! A broken adapter for the host's tests: it calls a function of a
//! library it was linked to that no library has, as an adapter would
//! whose platform library is older than the one it was built with. Its
//! entry point would give no table; it is to be refused before that is
//! called. Built by `build.rs`, never packaged.

unsafe extern "C" {
    fn ddi_services_no_such_function();
}

/// The contract's entry point, as far as this library needs it.
///
/// # Safety
///
/// Nothing is asked of the caller: what it is given is not read.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ddi_services_entry(host: *const u32) -> *const u32 {
    if host.is_null() {
        // Never so: the host gives itself.
        // SAFETY: never called.
        unsafe { ddi_services_no_such_function() };
    }
    std::ptr::null()
}
