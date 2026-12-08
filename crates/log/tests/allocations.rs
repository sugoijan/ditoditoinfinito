//! What a kept record costs in allocations, counted on its thread by an
//! allocator of the test's own: its message, and nothing a record of a
//! named thread handed to two writers need not take (the thread's name
//! and the writers' list taken without an allocation each).

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::time::Duration;

struct Counting;

thread_local! {
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

// SAFETY: System's, each allocation counted on its thread first.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNT.try_with(|c| c.set(c.get() + 1));
        // SAFETY: as the caller's.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: as the caller's.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

struct Quiet;

impl ddi_log::Writer for Quiet {
    fn write(&self, _: &ddi_log::Record) {}
}

/// Allocations a kept record takes on a named thread, two writers
/// installed.
#[test]
fn a_kept_record_takes_its_message_s_allocations_alone() {
    let (filter, _) = ddi_log::Filter::parse("info");
    assert!(ddi_log::install(filter, || Duration::ZERO));
    ddi_log::add_writer(Arc::new(Quiet));
    ddi_log::add_writer(Arc::new(Quiet));
    let taken = std::thread::Builder::new()
        .name("ddi-counted".into())
        .spawn(|| {
            // The thread's first record readies what is kept for it.
            ddi_log::info!(target: "ddi::test", "first");
            let before = COUNT.get();
            ddi_log::info!(target: "ddi::test", "kept");
            COUNT.get() - before
        })
        .unwrap()
        .join()
        .unwrap();
    eprintln!("a kept record: {taken} allocations");
    assert_eq!(taken, 1, "the message alone");
}
