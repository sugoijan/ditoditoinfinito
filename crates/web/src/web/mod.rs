//! Web implementations of the `ddi-platform` traits plus the wgpu canvas
//! bootstrap, the app's one canvas (`screen`) and what the 2D pass needs
//! of the browser (`text`, `textures`). Nothing in here knows about
//! gameplay.

pub(crate) mod audio;
pub(crate) mod autoplay;
pub(crate) mod clock;
pub(crate) mod devices;
pub(crate) mod display;
pub(crate) mod files;
pub(crate) mod folders;
pub(crate) mod gamepad;
pub(crate) mod gfx;
pub(crate) mod idb;
pub(crate) mod image;
pub(crate) mod keyboard;
pub(crate) mod kv;
pub(crate) mod movie_source;
pub(crate) mod opus;
pub(crate) mod screen;
pub(crate) mod storage;
pub(crate) mod svg;
pub(crate) mod text;
pub(crate) mod textures;
pub(crate) mod touch;
pub(crate) mod video;
pub(crate) mod wasm_worker;
pub(crate) mod webcodecs;

use wasm_bindgen::{JsCast, JsValue};

/// The page's document.
pub(crate) fn document() -> web_sys::Document {
    web_sys::window()
        .and_then(|w| w.document())
        .expect("document")
}

pub(crate) fn js_err(context: &str, err: JsValue) -> String {
    format!("{context}: {err:?}")
}

/// What the browser says went wrong, the error's name first
/// ("QuotaExceededError: …"), by which the screens tell what kind of
/// failure it was (`ddi_ui::screens::errors::kind_of`). A `DOMException`
/// is an `Error` too, and its message alone never says its name (Chrome
/// gives a full store's no message at all).
pub(crate) fn error_words(err: &JsValue) -> String {
    match err.dyn_ref::<js_sys::Error>() {
        Some(e) if e.message().length() == 0 => e.name().into(),
        Some(e) => format!("{}: {}", e.name(), e.message()),
        None => format!("{err:?}"),
    }
}

/// `value` as a plain JS value, through JSON (`null` when it is not one).
pub(crate) fn json(value: &impl serde::Serialize) -> JsValue {
    serde_json::to_string(value)
        .ok()
        .and_then(|s| js_sys::JSON::parse(&s).ok())
        .unwrap_or(JsValue::NULL)
}

/// Runs `f` in a task of its own, after the one running now (and its
/// microtasks): out of a handler, or once whoever borrows what it needs
/// has returned.
pub(crate) fn next_task(f: impl FnOnce() + 'static) {
    gloo::timers::callback::Timeout::new(0, f).forget();
}

/// A testing switch's value as a test set it on the page
/// (`window.__DDI_…`; a worker's own global in a worker).
pub(crate) fn testing(name: &str) -> Option<JsValue> {
    js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str(name)).ok()
}

/// Whether testing switch `name` is set (truthy).
pub(crate) fn testing_flag(name: &str) -> bool {
    testing(name).is_some_and(|v| v.is_truthy())
}

/// Testing switch `name`'s number, where it is one.
pub(crate) fn testing_number(name: &str) -> Option<f64> {
    testing(name)?.as_f64()
}

/// The engine of the browser the page runs in.
pub(crate) fn browser() -> ddi_platform::browser::Browser {
    ddi_platform::browser::Browser::from_user_agent(
        &web_sys::window()
            .and_then(|w| w.navigator().user_agent().ok())
            .unwrap_or_default(),
    )
}

thread_local! {
    static AUTOMATED: std::cell::OnceCell<bool> = const { std::cell::OnceCell::new() };
}

/// A test drives the page (`navigator.webdriver`, read once): the debug
/// state is published as often as tests read it.
pub(crate) fn automated() -> bool {
    AUTOMATED.with(|a| {
        *a.get_or_init(|| {
            web_sys::window().is_some_and(|w| {
                js_sys::Reflect::get(&w.navigator(), &"webdriver".into())
                    .is_ok_and(|v| v.is_truthy())
            })
        })
    })
}

/// `window.__DDI_DEBUG`, what tests read, made when missing; `None`
/// without a window.
pub(crate) fn debug_object() -> Option<js_sys::Object> {
    let window = web_sys::window()?;
    let key = JsValue::from_str("__DDI_DEBUG");
    let debug = js_sys::Reflect::get(&window, &key)
        .ok()
        .filter(JsValue::is_object)
        .map(js_sys::Object::from)
        .unwrap_or_else(|| {
            let o = js_sys::Object::new();
            let _ = js_sys::Reflect::set(&window, &key, &o);
            o
        });
    Some(debug)
}

/// Deletes `keys` from `window.__DDI_DEBUG` (what a page said goes with
/// it), when there is one.
pub(crate) fn forget_debug(keys: &[&str]) {
    if let Some(d) = web_sys::window()
        .and_then(|w| js_sys::Reflect::get(&w, &"__DDI_DEBUG".into()).ok())
        .filter(JsValue::is_object)
    {
        let d = js_sys::Object::from(d);
        for key in keys {
            let _ = js_sys::Reflect::delete_property(&d, &(*key).into());
        }
    }
}
