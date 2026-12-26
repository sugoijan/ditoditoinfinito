//! What the page's wasm workers (the Opus decoder, `opus`; the SVG
//! drawing, `svg`; the rating worker, `crate::ratings` and
//! `crate::expected`) start alike: their files' names as index.html gives
//! them, the worker's own script, which loads wasm-bindgen's glue and
//! starts the module the page sends, and that module fetched and
//! compiled; and the worker started and hooked ([`spawn`]) and kept
//! until dropped ([`Running`]). The rating worker's files and answers are
//! waited for alike too ([`files_awaited`], [`answer_awaited`]).

use gloo::timers::callback::Timeout;
use js_sys::{Object, Reflect, Uint8Array, WebAssembly};
use wasm_bindgen::prelude::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{Event, MessageEvent, Worker};

use super::js_err;

/// The worker's glue and module addresses: their stem from index.html's
/// `meta` named `meta` (the stage step's, with their content's hash),
/// else `default` (a build without it).
pub(crate) fn urls(meta: &str, default: &str) -> (String, String) {
    let stem = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| {
            d.query_selector(&format!("meta[name=\"{meta}\"]"))
                .ok()
                .flatten()
        })
        .and_then(|m| m.get_attribute("content"))
        .filter(|s| !s.is_empty() && !s.contains('/'))
        .unwrap_or_else(|| default.to_string());
    (
        crate::songs::asset_url(&format!("{stem}.js")),
        crate::songs::asset_url(&format!("{stem}_bg.wasm")),
    )
}

/// The worker's own script as a blob's address: it loads the glue and
/// starts the module the page sends (compiled, or its address), or posts
/// `{<error_key>: why}` naming `what` when it cannot.
pub(crate) fn boot_url(error_key: &str, what: &str) -> Result<String, String> {
    let script = format!(
        r#"self.onmessage = async (e) => {{
  self.onmessage = null;
  try {{
    importScripts(e.data.glue);
    await wasm_bindgen({{ module_or_path: e.data.module || e.data.wasm }});
  }} catch (err) {{
    postMessage({{ {error_key}: '{what} could not start: ' + ((err && err.message) || err) }});
  }}
}};"#
    );
    let blob = super::files::bytes_blob(script.as_bytes(), "text/javascript")?;
    web_sys::Url::create_object_url_with_blob(&blob)
        .map_err(|e| js_err(&format!("{what}'s script"), e))
}

/// The module at `url` fetched and compiled (`what` names it in errors).
pub(crate) async fn compile(url: &str, what: &str) -> Result<WebAssembly::Module, String> {
    let fetch_err = |e: String| format!("{what} could not be fetched: {e}");
    let resp = gloo::net::http::Request::get(url)
        .send()
        .await
        .map_err(|e| fetch_err(e.to_string()))?;
    if !resp.ok() {
        return Err(fetch_err(format!("HTTP {}", resp.status())));
    }
    let bytes = resp.binary().await.map_err(|e| fetch_err(e.to_string()))?;
    let compiled = JsFuture::from(WebAssembly::compile(&Uint8Array::from(&bytes[..])))
        .await
        .map_err(|e| js_err(&format!("compiling {what}"), e))?;
    compiled
        .dyn_into()
        .map_err(|e| js_err(&format!("compiling {what}"), e))
}

/// Starts `worker` on its glue: the module sent over compiled, or, where
/// a browser cannot send one, its address (the worker fetches it from
/// the HTTP cache).
fn post_start(
    worker: &web_sys::Worker,
    glue: &str,
    wasm: &str,
    module: &WebAssembly::Module,
) -> Result<(), JsValue> {
    let start = |with_module: bool| {
        let msg = Object::new();
        let _ = Reflect::set(&msg, &"glue".into(), &JsValue::from_str(glue));
        if with_module {
            let _ = Reflect::set(&msg, &"module".into(), module);
        } else {
            let _ = Reflect::set(&msg, &"wasm".into(), &JsValue::from_str(wasm));
        }
        worker.post_message(&msg)
    };
    start(true).or_else(|_| start(false))
}

/// What a worker's `error` event says went wrong.
pub(crate) fn error_detail(event: &web_sys::Event) -> String {
    Reflect::get(event, &JsValue::from_str("message"))
        .ok()
        .and_then(|m| m.as_string())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "it could not be loaded or stopped".into())
}

/// A worker [`spawn`]ed: unhooked and ended when dropped.
pub(crate) struct Running {
    pub(crate) worker: Worker,
    /// It said it is ready (its module started): set by
    /// [`Running::now_ready`], which the Opus decoder's one job a worker
    /// never calls (`opus` waits for the word itself).
    pub(crate) ready: bool,
    /// Its start's timer ([`Running::ready_within`]): kept here, so it
    /// goes once the worker is ready and with the worker itself.
    late: Option<Timeout>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_error: Closure<dyn FnMut(Event)>,
}

impl Running {
    /// `on_late` is called if it has not said it is ready `ms` from now:
    /// never once it is ([`Running::now_ready`]), nor once it is dropped
    /// (ended idle, lost), so one worker's time never fails another
    /// started after it (review 9: each user kept a count of its own for
    /// that, and one had none).
    pub(crate) fn ready_within(mut self, ms: u32, on_late: impl FnOnce() + 'static) -> Running {
        self.late = Some(Timeout::new(ms, on_late));
        self
    }

    /// It said it is ready: `queued` sent, in order; whether each was
    /// (none after the first refused).
    pub(crate) fn now_ready(&mut self, queued: &[Object]) -> bool {
        self.ready = true;
        self.late = None;
        queued.iter().all(|m| self.worker.post_message(m).is_ok())
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.worker.set_onmessage(None);
        self.worker.set_onerror(None);
        self.worker.terminate();
    }
}

/// How long the rating worker's files may take to be fetched and
/// compiled, ms (0.6 MB, on a slow connection).
const FILES_MS: u32 = 60_000;

/// The timer of the rating worker's files, asked for now: `on_late` is
/// called if they are not there in [`FILES_MS`], never once the timer is
/// dropped (as they come, or their fetch fails).
pub(crate) fn files_awaited(on_late: impl FnOnce() + 'static) -> Timeout {
    Timeout::new(FILES_MS, on_late)
}

/// How long the rating worker may take to answer what it was sent, ms
/// (PROPOSED): past it the worker is taken for lost. No less than 30 s,
/// nor than twenty times the longest measured, in headless Chrome on a
/// Mac: 0.11 s from sent to answered for a chart's expectation (every
/// bundled Single chart, 0.08 s of it the worker's, on the one with the
/// most notes, 831), and 0.03 s of the worker's for a song's ratings (the
/// bundled songs imported, six charts at most). Twice the 30 s, for a
/// device far slower and an imported song far longer: a wait too short
/// fails an answer that would have come (a chart's expectation is asked
/// for again at every prompt, a song keeps its own numbers for the
/// session), one too long costs nothing a play waits for. A song's read
/// before it may take as long (`crate::ratings::in_time`).
pub(crate) const ANSWER_MS: u32 = 60_000;

/// The timer of a message sent to the rating worker now: `on_late` is
/// called if its answer has not come in [`ANSWER_MS`], never once the
/// timer is dropped (as the answer comes, or the worker is lost).
pub(crate) fn answer_awaited(on_late: impl FnOnce() + 'static) -> Timeout {
    Timeout::new(ANSWER_MS, on_late)
}

/// A worker started on `boot` (its [`boot_url`]) with `glue` and
/// `module` ([`post_start`]), not ready yet: each message's data to
/// `on_data`, its `error` event (kept from the page's console) to
/// `on_error`. `what` names it in errors (`starting <what>`).
pub(crate) fn spawn(
    boot: &str,
    glue: &str,
    wasm: &str,
    module: &WebAssembly::Module,
    what: &str,
    mut on_data: impl FnMut(JsValue) + 'static,
    mut on_error: impl FnMut(&Event) + 'static,
) -> Result<Running, String> {
    let starting = format!("starting {what}");
    let worker = Worker::new(boot).map_err(|e| js_err(&starting, e))?;
    let on_message = Closure::<dyn FnMut(MessageEvent)>::new(move |event: MessageEvent| {
        on_data(event.data());
    });
    let on_error = Closure::<dyn FnMut(Event)>::new(move |event: Event| {
        event.prevent_default();
        on_error(&event);
    });
    worker.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
    worker.set_onerror(Some(on_error.as_ref().unchecked_ref()));
    // Kept from here on, so that a start the worker refuses ends it and
    // unhooks it (dropped) in place of leaving it running on handlers
    // that are gone.
    let running = Running {
        worker,
        ready: false,
        late: None,
        _on_message: on_message,
        _on_error: on_error,
    };
    post_start(&running.worker, glue, wasm, module).map_err(|e| js_err(&starting, e))?;
    Ok(running)
}
