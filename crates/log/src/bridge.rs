//! The dependencies' `log` records (wgpu, naga, cosmic-text, symphonia,
//! gilrs, tungstenite, ureq…) handed to the same writers as ours, by the
//! same filter: a `log::Log` of our own (no `tracing-log`). Their records
//! carry their target and message; `log`'s key-values are not read (its
//! `kv` feature stays off). Nothing is set where the logger is not
//! installed, so a process without it keeps `log`'s ceiling at `Off`.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::filter::{Level, Max};
use crate::record::{Kind, Record};

struct Bridge;

static BRIDGE: Bridge = Bridge;
static SET: AtomicBool = AtomicBool::new(false);

/// The bridge set as `log`'s logger (once a process; another logger set
/// first is left as it is).
pub(crate) fn install() {
    if log::set_logger(&BRIDGE).is_ok() {
        SET.store(true, Ordering::Relaxed);
    }
}

/// `log`'s run-time ceiling, `max` (only where the bridge is `log`'s).
pub(crate) fn set_max(max: Max) {
    if !SET.load(Ordering::Relaxed) {
        return;
    }
    log::set_max_level(match max {
        Max::Off => log::LevelFilter::Off,
        Max::Up(Level::Error) => log::LevelFilter::Error,
        Max::Up(Level::Warn) => log::LevelFilter::Warn,
        Max::Up(Level::Info) => log::LevelFilter::Info,
        Max::Up(Level::Debug) => log::LevelFilter::Debug,
        Max::Up(Level::Trace) => log::LevelFilter::Trace,
    });
}

fn keeps(target: &str, level: Level) -> bool {
    match crate::testing::allows(target, level) {
        Some(captured) => captured,
        None => crate::allows(target, level),
    }
}

impl log::Log for Bridge {
    fn enabled(&self, meta: &log::Metadata<'_>) -> bool {
        keeps(meta.target(), Level::from_log(meta.level()))
    }

    fn log(&self, record: &log::Record<'_>) {
        let level = Level::from_log(record.level());
        if !keeps(record.target(), level) {
            return;
        }
        crate::dispatch(Record {
            time: crate::now(),
            level,
            target: record.target().to_string().into(),
            spans: crate::entered_path(),
            message: record.args().to_string(),
            fields: Vec::new(),
            kind: Kind::Event,
            thread: crate::thread_name(),
        });
    }

    fn flush(&self) {}
}
