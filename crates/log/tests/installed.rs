//! The logger as a shell installs it (a process of its own: one test):
//! writers added and taken away, the filter's callsites' interest made
//! again when it changes, spans' opening told, a writer that logs not
//! heard twice.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ddi_log::{Filter, Level, Record, Ring, Writer};

static NOW_MS: AtomicU64 = AtomicU64::new(0);

fn clock() -> Duration {
    Duration::from_millis(NOW_MS.load(Ordering::Relaxed))
}

#[derive(Default)]
struct Opened(Mutex<Vec<(&'static str, Duration)>>);

impl Writer for Opened {
    fn write(&self, _record: &Record) {
        // A writer that logs is not heard again (nor does it deadlock).
        ddi_log::error!(target: "ddi::loop", "from inside a writer");
    }
    fn opened(&self, name: &'static str, _target: &str, at: Duration) {
        self.0.lock().unwrap().push((name, at));
    }
}

fn emit(n: u32) {
    // One callsite, its interest cached between calls.
    ddi_log::debug!(target: "ddi::room", n, "a room's detail");
}

#[test]
fn a_shell_s_logger() {
    let (filter, _) = Filter::parse("info");
    assert!(ddi_log::install(filter, clock));
    assert!(
        !ddi_log::install(Filter::default(), clock),
        "once a process"
    );
    let ring = Arc::new(Ring::default());
    let id = ddi_log::add_writer(ring.clone()).unwrap();
    let opened = Arc::new(Opened::default());
    ddi_log::add_writer(opened.clone()).unwrap();

    emit(1);
    NOW_MS.store(1500, Ordering::Relaxed);
    ddi_log::info!(target: "ddi::room", "joined");
    ddi_log::warn!(target: "wgpu_core", "theirs");
    ddi_log::info!(target: "wgpu_core", "theirs, left out");
    log::warn!(target: "naga::valid", "through log");
    assert!(ddi_log::allows("ddi::room", Level::Info));
    assert!(!ddi_log::allows("ddi::room", Level::Debug));

    // The filter changed at run time: the same callsite now kept (in a
    // debug build; compiled out of a release one).
    let (more, _) = Filter::parse("info,ddi::room=debug");
    ddi_log::set_filter(more.clone());
    assert_eq!(ddi_log::filter(), more);
    emit(2);
    {
        NOW_MS.store(2000, Ordering::Relaxed);
        let _s = ddi_log::info_span!(target: "ddi::room", "stage").entered();
        NOW_MS.store(2250, Ordering::Relaxed);
    }
    // Each line names the test's thread at its end.
    let lines: Vec<String> = ring
        .records()
        .iter()
        .map(|r| r.line().trim_end_matches(" (a_shell_s_logger)").to_string())
        .collect();
    let mut expected = vec![
        "    1.500 INFO  ddi::room: joined".to_string(),
        "    1.500 WARN  wgpu_core: theirs".to_string(),
        "    1.500 WARN  naga::valid: through log".to_string(),
    ];
    if cfg!(debug_assertions) {
        expected.push("    1.500 DEBUG ddi::room: a room's detail n=2".into());
    }
    expected.push("    2.250 INFO  ddi::room: stage took=250.0ms".into());
    assert_eq!(lines, expected);
    assert_eq!(
        *opened.0.lock().unwrap(),
        [("stage", Duration::from_millis(2000))]
    );

    // Taken away: nothing more reaches it.
    ddi_log::remove_writer(id);
    ddi_log::info!(target: "ddi::room", "after");
    assert_eq!(ring.records().len(), expected.len());
    ddi_log::flush();
}
