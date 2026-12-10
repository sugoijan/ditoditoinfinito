//! The web's logging (`ddi_log`, `docs/plans/logging.md`, round LG-1):
//! installed first in `start` (before anything logs), the filter from the
//! settings' level, or the address's `log=` over it (`log=debug`,
//! `log=info,ddi::room=debug`; kept for the tab's session, `log=` alone
//! ending it); the records to the browser's console by level, to a ring
//! in memory (`__DDI_DEBUG.log`, the experimental settings' Copy the last
//! lines), and, only where `log=` was given, each span to the Performance
//! panel's timeline (`performance.measure`). Nothing is sent anywhere.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ddi_log::{Filter, Kind, Level, Record, Ring, Writer};
use wasm_bindgen::JsValue;

/// `sessionStorage`: `log=` as last given, for the tab's session.
const KEPT: &str = "ddi.log";

static GIVEN: OnceLock<Option<String>> = OnceLock::new();
static RING: OnceLock<Arc<Ring>> = OnceLock::new();

/// `log=` as the page's address gives it, else as the tab's session kept
/// it; `log=` alone (or `log=0`) forgets it.
fn read_given() -> Option<String> {
    let window = web_sys::window()?;
    let session = window.session_storage().ok().flatten();
    let hash = window.location().hash().unwrap_or_default();
    let query = hash.split_once('?').map_or("", |(_, q)| q);
    let at_load = crate::route::params(query)
        .find_map(|(k, v)| (k == "log").then(|| v.unwrap_or_default().to_string()));
    match at_load {
        Some(v) => {
            let v = js_sys::decode_uri_component(&v)
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or(v);
            if let Some(s) = &session {
                let _ = if v.is_empty() || v == "0" {
                    s.remove_item(KEPT)
                } else {
                    s.set_item(KEPT, &v)
                };
            }
            (!v.is_empty() && v != "0").then_some(v)
        }
        None => session?.get_item(KEPT).ok()?.filter(|v| !v.is_empty()),
    }
}

/// `log=` in effect for the page.
pub(crate) fn given() -> Option<&'static str> {
    GIVEN.get_or_init(read_given).as_deref()
}

/// The filter for `level` (the settings'), `log=` over it.
fn filter_for(level: &str) -> (Filter, Vec<String>) {
    let (mut filter, _) = Filter::parse(level);
    let unread = given().map(|g| filter.apply(g).0).unwrap_or_default();
    (filter, unread)
}

/// The page's clock: `performance.now()`, so the Performance panel's
/// times are the records'.
fn clock() -> Duration {
    Duration::from_secs_f64(crate::web::clock::PerformanceClock::now_ms().max(0.0) / 1000.0)
}

/// The logger installed: the first thing `start` does.
pub(crate) fn install() {
    let (filter, unread) = filter_for("info");
    if !ddi_log::install(filter, clock) {
        return;
    }
    ddi_log::add_writer(Arc::new(Console));
    ddi_log::add_writer(ring());
    if given().is_some() {
        ddi_log::add_writer(Arc::new(Timeline));
    }
    if !unread.is_empty() {
        ddi_log::warn!(target: "ddi::log", unread = %unread.join(","), "log=: parts not understood, left out");
    }
}

/// The settings' level followed (`log=` over it).
pub(crate) fn follow(settings: &ddi_ui::state::settings::Settings) {
    let (filter, _) = filter_for(settings.log_level.name());
    if filter != ddi_log::filter() {
        ddi_log::set_filter(filter);
    }
}

fn ring() -> Arc<Ring> {
    RING.get_or_init(|| Arc::new(Ring::default())).clone()
}

/// A browser's value (an error) as a record carries it: its error's name
/// alone (`ddi_session::said::js_error`), never its message or stack,
/// which may name a person's file or carry an address.
pub(crate) fn js(e: &JsValue) -> ddi_session::said::Said<'static> {
    ddi_session::said::js_error(&format!("{e:?}"))
}

/// The browser's console, by level.
struct Console;

impl Writer for Console {
    fn write(&self, record: &Record) {
        let line = JsValue::from_str(&record.line());
        match record.level {
            Level::Error => web_sys::console::error_1(&line),
            Level::Warn => web_sys::console::warn_1(&line),
            Level::Info => web_sys::console::info_1(&line),
            Level::Debug | Level::Trace => web_sys::console::debug_1(&line),
        }
    }
}

/// Each span on the Performance panel's timeline (`log=` given alone):
/// a measure from its opening to its close, named by its target and name.
struct Timeline;

impl Writer for Timeline {
    fn write(&self, record: &Record) {
        let Kind::Span { took } = record.kind else {
            return;
        };
        let Some(performance) = web_sys::window().and_then(|w| w.performance()) else {
            return;
        };
        let end = record.time.as_secs_f64() * 1000.0;
        let start = end - took.as_secs_f64() * 1000.0;
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"start".into(), &start.into());
        let _ = js_sys::Reflect::set(&options, &"end".into(), &end.into());
        let name = JsValue::from_str(&format!("{} {}", record.target, record.message));
        if let Ok(measure) = js_sys::Reflect::get(&performance, &"measure".into())
            && let Ok(measure) = measure.dyn_into::<js_sys::Function>()
        {
            let _ = measure.call2(&performance, &name, &options);
        }
    }
}

use wasm_bindgen::JsCast as _;

/// `__DDI_DEBUG.log`: the filter in effect, `log=` where given, the ring's
/// last lines and its counts.
pub(crate) fn debug_into(obj: &js_sys::Object) {
    let ring = ring();
    let (records, dropped) = ring.counts();
    let log = js_sys::Object::new();
    let set = |k: &str, v: JsValue| {
        let _ = js_sys::Reflect::set(&log, &JsValue::from_str(k), &v);
    };
    set("filter", ddi_log::filter().text().into());
    set("given", given().map_or(JsValue::NULL, JsValue::from_str));
    set("records", (records as f64).into());
    set("dropped", (dropped as f64).into());
    set("lines", ring.text().into());
    let _ = js_sys::Reflect::set(obj, &"log".into(), &log);
}

/// The experimental settings' logging, for the web.
pub(crate) struct Host;

impl ddi_ui::screens::experimental::LogHost for Host {
    fn view(&self) -> ddi_ui::screens::experimental::LogView {
        ddi_ui::screens::experimental::LogView {
            given: given().map(|g| format!("log={g}")),
            file: None,
        }
    }

    fn follow(&self, settings: &ddi_ui::state::settings::Settings) {
        follow(settings);
    }

    fn act(&self, id: &str) -> Option<String> {
        (id == "log.copy").then(|| ring().text())
    }
}
