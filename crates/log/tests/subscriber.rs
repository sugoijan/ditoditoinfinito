//! The subscriber through the tests' capture: levels, targets, fields,
//! spans nested and timed on the fake clock, the dependencies' `log`
//! records, the capture kept to its thread, and the release ceiling. Run
//! in release too (`cargo test --release -p ddi-log`) for the ceiling.

use std::time::Duration;

use ddi_log::testing::{advance, capture};
use ddi_log::{Kind, Level, Value};

#[test]
fn levels_and_targets_follow_the_capture_s_filter() {
    let cap = capture("info,ddi::room=warn,wgpu=info");
    ddi_log::info!(target: "ddi::play", "kept");
    ddi_log::warn!(target: "ddi::room", "kept too");
    ddi_log::info!(target: "ddi::room", "left out: the room at warn");
    ddi_log::info!(target: "naga::front", "left out: theirs at warn");
    ddi_log::error!(target: "naga::front", "kept: theirs at error");
    ddi_log::info!(target: "wgpu_core::device", "kept: wgpu named");
    let got: Vec<(Level, String, String)> = cap
        .records()
        .into_iter()
        .map(|r| (r.level, r.target.to_string(), r.message))
        .collect();
    assert_eq!(
        got,
        [
            (Level::Info, "ddi::play".into(), "kept".into()),
            (Level::Warn, "ddi::room".into(), "kept too".into()),
            (
                Level::Error,
                "naga::front".into(),
                "kept: theirs at error".into()
            ),
            (
                Level::Info,
                "wgpu_core::device".into(),
                "kept: wgpu named".into()
            ),
        ]
    );
}

#[test]
fn a_call_site_without_a_target_is_its_module_s() {
    let cap = capture("info");
    // Not a `ddi` target: a dependency's, at warn.
    ddi_log::info!("left out");
    ddi_log::warn!("from the test");
    let r = cap.records();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].target, "subscriber");
}

#[test]
fn fields_are_values_in_their_order() {
    let cap = capture("info");
    let why = "out of fuel";
    ddi_log::warn!(
        target: "ddi::skin",
        skin = "Infinito",
        frames = 3u64,
        late = -2i64,
        ms = 1.5,
        stopped = true,
        why = %why,
        list = ?[1, 2],
        "Lua stopped"
    );
    let r = &cap.records()[0];
    assert_eq!(r.message, "Lua stopped");
    assert_eq!(
        r.fields,
        [
            ("skin", Value::Str("Infinito".into())),
            ("frames", Value::U64(3)),
            ("late", Value::I64(-2)),
            ("ms", Value::F64(1.5)),
            ("stopped", Value::Bool(true)),
            ("why", Value::Str("out of fuel".into())),
            ("list", Value::Str("[1, 2]".into())),
        ]
    );
    assert_eq!(r.kind, Kind::Event);
}

#[test]
fn spans_nest_and_their_lengths_come_from_the_clock() {
    let cap = capture("info");
    {
        let _play = ddi_log::info_span!(target: "ddi::play", "play", song = "s1").entered();
        advance(Duration::from_millis(5));
        {
            let load = ddi_log::warn_span!(target: "ddi::play", "load");
            let _in = load.enter();
            advance(Duration::from_millis(20));
            ddi_log::info!(target: "ddi::play", "inside");
        }
        advance(Duration::from_millis(7));
        ddi_log::info!(target: "ddi::play", "after");
    }
    let r = cap.records();
    let seen: Vec<(String, Vec<&str>, Option<Duration>)> = r
        .iter()
        .map(|r| {
            (
                r.message.clone(),
                r.spans.clone(),
                match r.kind {
                    Kind::Span { took } => Some(took),
                    Kind::Event => None,
                },
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            ("inside".into(), vec!["play", "load"], None),
            ("load".into(), vec!["play"], Some(Duration::from_millis(20))),
            ("after".into(), vec!["play"], None),
            ("play".into(), vec![], Some(Duration::from_millis(32))),
        ]
    );
    assert_eq!(r[3].field("song"), Some(&Value::Str("s1".into())));
    assert_eq!(r[1].level, Level::Warn);
}

#[test]
fn a_span_s_fields_recorded_later_and_a_span_left_out() {
    let cap = capture("info");
    let s = ddi_log::info_span!(target: "ddi::room", "stage", n = ddi_log::field::Empty);
    s.record("n", 4u64);
    drop(s);
    // Below the filter: no span, nothing recorded, its events still are.
    {
        let _quiet = ddi_log::debug_span!(target: "ddi::room", "quiet").entered();
        ddi_log::info!(target: "ddi::room", "outside any kept span");
    }
    let r = cap.records();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].field("n"), Some(&Value::U64(4)));
    assert!(r[1].spans.is_empty());
}

#[test]
fn the_dependencies_log_records_arrive_by_the_same_filter() {
    let cap = capture("info");
    log::warn!(target: "wgpu_hal::metal", "a dependency's warning {}", 7);
    log::info!(target: "wgpu_hal::metal", "left out: theirs at warn");
    log::info!(target: "ddi::bridge", "ours through log");
    let r = cap.records();
    let got: Vec<(&str, &str)> = r
        .iter()
        .map(|r| (r.target.as_ref(), r.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("wgpu_hal::metal", "a dependency's warning 7"),
            ("ddi::bridge", "ours through log"),
        ]
    );
}

#[test]
fn each_thread_captures_its_own_records() {
    let threads: Vec<_> = (0..8)
        .map(|i| {
            std::thread::spawn(move || {
                let cap = capture("info");
                for k in 0..50 {
                    ddi_log::info!(target: "ddi::thread", i, k, "made");
                    if k % 7 == 0 {
                        std::thread::yield_now();
                    }
                }
                let r = cap.records();
                assert_eq!(r.len(), 50);
                assert!(r.iter().all(|r| r.field("i") == Some(&Value::I64(i))));
            })
        })
        .collect();
    // This thread does not capture: nothing of the others' reaches it.
    let cap = capture("info");
    for t in threads {
        t.join().unwrap();
    }
    assert!(cap.records().is_empty());
}

#[test]
fn a_thread_that_does_not_capture_records_nothing() {
    let cap = capture("trace");
    std::thread::spawn(|| ddi_log::error!(target: "ddi::elsewhere", "on another thread"))
        .join()
        .unwrap();
    assert!(cap.records().is_empty());
    drop(cap);
    ddi_log::error!(target: "ddi::after", "after the capture");
}

#[test]
fn the_release_ceiling_compiles_debug_and_trace_out() {
    let cap = capture("trace");
    ddi_log::debug!(target: "ddi::ceiling", "debug");
    ddi_log::trace!(target: "ddi::ceiling", "trace");
    ddi_log::info!(target: "ddi::ceiling", "info");
    log::debug!(target: "ddi::ceiling", "log's debug");
    let n = cap.records().len();
    if cfg!(debug_assertions) {
        assert_eq!(ddi_log::compiled_max(), Level::Trace);
        assert_eq!(n, 4);
    } else {
        // `release_max_level_info`: the calls are not in the program.
        assert_eq!(ddi_log::compiled_max(), Level::Info);
        assert_eq!(n, 1);
        assert!(!ddi_log::allows("ddi::ceiling", Level::Debug));
    }
}

/// Stderr's exceptions are targets by whole segments, as the filter's
/// (code review 3): `ddi::start` is not `ddi::starting`.
#[test]
fn stderr_s_exceptions_are_whole_targets() {
    let stderr = ddi_log::Stderr::new().except("ddi::start");
    let at = |target: &'static str| ddi_log::Record {
        time: Duration::ZERO,
        level: Level::Warn,
        target: target.into(),
        spans: vec![],
        message: String::new(),
        fields: vec![],
        kind: Kind::Event,
        thread: None,
    };
    assert!(!stderr.shows(&at("ddi::start")));
    assert!(!stderr.shows(&at("ddi::start::fonts")));
    assert!(stderr.shows(&at("ddi::starting")));
}

/// A record made by a thread-local's destructor as its thread ends (a GPU
/// device's, as a test's thread ends with one held) after the thread's
/// capture is gone: nothing taken, and no panic (round QL). Whichever way
/// the platform orders the thread-locals' destructors, the thread ends
/// cleanly.
#[test]
fn a_record_made_as_its_thread_s_locals_go_ends_the_thread_cleanly() {
    struct LogsAsItGoes;
    impl Drop for LogsAsItGoes {
        fn drop(&mut self) {
            log::warn!(target: "wgpu_core::device", "dropped as the thread ends");
            ddi_log::warn!(target: "ddi::render", "dropped as the thread ends");
        }
    }
    thread_local! {
        static GOES: std::cell::RefCell<Option<LogsAsItGoes>> = const { std::cell::RefCell::new(None) };
    }
    let ended = std::thread::spawn(|| {
        // Made before the capture, so destroyed after it where the
        // destructors run in reverse.
        GOES.with_borrow_mut(|g| *g = Some(LogsAsItGoes));
        let cap = capture("debug");
        ddi_log::info!(target: "ddi::play", "kept");
        assert_eq!(cap.records().len(), 1);
    })
    .join();
    assert!(ended.is_ok(), "the thread ended in a panic");
}
