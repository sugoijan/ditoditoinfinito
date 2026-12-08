//! A writer that panics (and is caught) leaves its thread logging (code
//! review 3: the re-entrancy flag was set and never cleared). A process
//! of its own: one test.

use std::sync::Arc;
use std::time::Duration;

use ddi_log::{Filter, Record, Ring, Writer};

struct Panics;

impl Writer for Panics {
    fn write(&self, record: &Record) {
        if record.message == "boom" {
            panic!("a writer's bug");
        }
    }
}

#[test]
fn a_writer_s_panic_leaves_its_thread_heard() {
    assert!(ddi_log::install(Filter::default(), || Duration::ZERO));
    let ring = Arc::new(Ring::default());
    ddi_log::add_writer(Arc::new(Panics));
    ddi_log::add_writer(ring.clone());
    let caught = std::panic::catch_unwind(|| {
        ddi_log::warn!(target: "ddi::test", "boom");
    });
    assert!(caught.is_err());
    ddi_log::warn!(target: "ddi::test", "after");
    let messages: Vec<String> = ring.records().into_iter().map(|r| r.message).collect();
    assert_eq!(messages, ["after"]);
}
