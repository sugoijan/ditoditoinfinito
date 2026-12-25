//! Bridge to the boot shell defined inline in `index.html`. All calls are
//! best-effort: if the shell is missing (tests) they silently no-op. What
//! the bar reports after the download and when the shell fades is
//! decided by `crate::opening` (pure, natively tested): this is its glue
//! to the page, its timers and the app's counters.

use std::cell::{Cell, RefCell};

use js_sys::{Function, Reflect};
use wasm_bindgen::{JsCast, JsValue};

use crate::opening::{FrameIn, Opening, Out, PreloadIn, Shell};

thread_local! {
    /// What the opening decides (`crate::opening`: the bar's reports
    /// after the download, the caps, when the shell fades).
    static OPENING: RefCell<Opening> = RefCell::new(Opening::default());
    /// The shell's fade began, the bar's fill done: the screens held
    /// under the shell come in now ([`revealed`], `Ui::reveal`).
    static REVEALED: Cell<bool> = const { Cell::new(false) };
    /// A host has drawn since then ([`drawn`]).
    static DRAWN: Cell<bool> = const { Cell::new(false) };
    /// The first screens' entrance is over ([`entrance_over`]), and the
    /// `resolve` functions of those waiting for it.
    static ENTRANCE_OVER: Cell<bool> = const { Cell::new(false) };
    static ENTRANCE_WAITING: RefCell<Vec<Function>> = const { RefCell::new(Vec::new()) };
}

/// How often the shell is looked at while it fades, ms: longer than its
/// fade and its art's last frame take (`site/styles.css`, `ready` in
/// `site/boot.js`).
const FADED_MS: u32 = 500;

/// The longest [`entrance_over`] waits, ms: the boot's own cap.
const ENTRANCE_CAP_MS: u32 = 12_000;

fn now_ms() -> f64 {
    crate::web::clock::PerformanceClock::now_ms()
}

/// What the opening decided, done in order: the bar's report, the
/// skin's load remembered, a cap's timer, the fade.
fn apply(out: Out) {
    if let Some(ratio) = out.progress {
        progress(ratio);
    }
    if let Some((draws, bytes)) = out.remember {
        crate::preload::remember_load(draws, bytes);
    }
    if let Some(ms) = out.arm {
        arm(ms);
    }
    if out.ready {
        fade();
    }
}

/// A cap's timer, `ms` from now.
fn arm(ms: f64) {
    let at = now_ms() + ms;
    gloo::timers::callback::Timeout::new(ms as u32, move || {
        apply(OPENING.with_borrow_mut(|o| o.cap(now_ms(), at)));
    })
    .forget();
}

/// The app starts with `steps` before the first screen's stretch (the
/// faces and the device): its cap armed.
pub(crate) fn begin(steps: usize) {
    let ms = OPENING.with_borrow_mut(|o| o.begin(now_ms(), steps));
    arm(ms);
}

/// A step done (a face, the device).
pub(crate) fn step_done() {
    let hosts = crate::ui_host::hosts();
    apply(OPENING.with_borrow_mut(|o| o.step_done(now_ms(), hosts)));
}

/// The preload starts (`crate::preload`): whether the skin is waited
/// for.
pub(crate) fn preload(p: PreloadIn) -> bool {
    OPENING.with_borrow_mut(|o| o.preload(now_ms(), p))
}

/// The song manifest is in.
pub(crate) fn manifest_in() {
    OPENING.with_borrow_mut(Opening::manifest_in);
}

/// The skins' index is in; `prefetched`: the bytes of the waited skin's
/// files, asked for now.
pub(crate) fn index_in(prefetched: Option<u64>) {
    OPENING.with_borrow_mut(|o| o.index_in(prefetched));
}

/// What the app's phase took, for the page's next plan
/// (`ddi.boot.v1`), as the shell fades.
pub(crate) fn plan(fetched: u64, texture_bytes: u64) -> Option<(u64, f64)> {
    OPENING.with_borrow(|o| o.plan(now_ms(), fetched, texture_bytes))
}

/// Each frame of a UI host while the shell waits for the first screen
/// (`settled`: at rest): the skin's load, the bar's last stretch, and
/// the fade once all is in.
pub(crate) fn frame(settled: bool) {
    let (fetch_begun, fetched) = crate::noteskins::fetches();
    let (_, drawn) = crate::web::svg::counts();
    let skin_in = crate::field_preview::slot()
        .borrow()
        .as_ref()
        .is_some_and(|f| f.skin_in());
    let (requested, decoded) = crate::web::textures::counts();
    let f = FrameIn {
        skin_in,
        fetch_begun,
        fetched,
        drawn,
        requested,
        decoded,
        settled,
    };
    apply(OPENING.with_borrow_mut(|o| o.frame(now_ms(), f)));
}

/// The link's bandwidth as the shell measured it downloading the game,
/// bytes a second (`__DDI_BOOT.bandwidth`); `None` until it did.
pub(crate) fn bandwidth() -> Option<f64> {
    let mut found = None;
    with_boot(|boot| {
        found = Reflect::get(boot, &JsValue::from_str("bandwidth"))
            .ok()
            .and_then(|v| v.as_f64())
            .filter(|b| *b > 0.0);
    });
    found
}

fn with_boot<F: FnOnce(&js_sys::Object)>(action: F) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let Ok(value) = Reflect::get(&window, &JsValue::from_str("__DDI_BOOT")) else {
        return;
    };
    if value.is_null() || value.is_undefined() {
        return;
    }
    let Ok(obj) = value.dyn_into::<js_sys::Object>() else {
        return;
    };
    action(&obj);
}

fn call(method: &str, args: &[JsValue]) -> Option<JsValue> {
    let mut result = None;
    with_boot(|boot| {
        let Ok(value) = Reflect::get(boot, &JsValue::from_str(method)) else {
            return;
        };
        let Ok(func) = value.dyn_into::<Function>() else {
            return;
        };
        let array = js_sys::Array::new();
        for arg in args {
            array.push(arg);
        }
        result = func.apply(boot, &array).ok();
    });
    result
}

/// Reports a Rust panic to the boot shell, which owns recovery (overlay +
/// reload). The wasm instance is unusable once this is called.
pub(crate) fn crash(message: &str) {
    call("crash", &[JsValue::from_str(message)]);
}

/// How far the game readied what its first screen needs, 0 to 1 (the
/// bar's part after the download).
fn progress(ratio: f64) {
    call("setStartProgress", &[JsValue::from_f64(ratio)]);
}

/// Fades out the boot shell, once its bar has filled (the shell says
/// how long that takes); the screens held under it come in as the fade
/// begins. Once (`crate::opening` says when).
fn fade() {
    crate::preload::finished();
    let fill = call("ready", &[])
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
        .clamp(0.0, 2000.0);
    gloo::timers::callback::Timeout::new(fill as u32, || {
        REVEALED.with(|r| r.set(true));
        crate::ui_host::wake_all();
    })
    .forget();
}

/// No screen comes (the play route's song failed to load): the shell
/// shows the page as it is.
pub(crate) fn fail() {
    apply(OPENING.with_borrow_mut(|o| o.fail(now_ms())));
}

/// Whether the shell's fade has begun: a host's screens held under it
/// come in now (`Ui::reveal`).
pub(crate) fn revealed() -> bool {
    REVEALED.with(Cell::get)
}

/// A UI host's frame is drawn and given to the browser: after the first
/// since the fade began, the shell's art, as large as the window, is let
/// go once none of it shows.
pub(crate) fn drawn() {
    if revealed() && !DRAWN.with(|d| d.replace(true)) {
        let_art_go();
    }
}

/// Lets the shell's art go once the shell has faded out, looked at every
/// [`FADED_MS`] until then: a page too busy to draw fades later than its
/// timers say. A page without the shell, or one it blocks, is looked at
/// no more ([`Shell`]).
fn let_art_go() {
    gloo::timers::callback::Timeout::new(FADED_MS, || {
        let look = web_sys::window().and_then(|w| {
            let shell = w.document()?.get_element_by_id("boot-shell")?;
            let style = w.get_computed_style(&shell).ok()??;
            let opacity = style.get_property_value("opacity").ok()?;
            Some((shell.class_list().contains("is-blocked"), opacity))
        });
        match Shell::seen(look.as_ref().map(|(blocked, o)| (*blocked, o.as_str()))) {
            Shell::Faded => {
                call("letGo", &[]);
            }
            Shell::Fading => let_art_go(),
            Shell::Gone => {}
        }
    })
    .forget();
}

/// Once the shell has faded and the screen under it has come in (a
/// direct play route's prompt, its card's fade included): what would
/// load on the main thread meanwhile (a play's skin, whose components
/// are parsed there) waits for it. At once from song select, the shell
/// long gone; at most [`ENTRANCE_CAP_MS`].
pub(crate) async fn entrance_over() {
    if ENTRANCE_OVER.with(Cell::get) {
        return;
    }
    let first = ENTRANCE_WAITING.with_borrow(Vec::is_empty);
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        ENTRANCE_WAITING.with_borrow_mut(|w| w.push(resolve));
    });
    if first {
        gloo::timers::callback::Timeout::new(ENTRANCE_CAP_MS, entrance_done).forget();
    }
    let _ = wasm_bindgen_futures::JsFuture::from(promise).await;
}

/// The first screens' entrance is over (`ui_host`'s frame, once
/// [`revealed`] and its screen is at rest): [`entrance_over`] resolves.
pub(crate) fn entrance_done() {
    if ENTRANCE_OVER.with(|o| o.replace(true)) {
        return;
    }
    for resolve in ENTRANCE_WAITING.with_borrow_mut(std::mem::take) {
        let _ = resolve.call0(&JsValue::NULL);
    }
}

/// A UI host is coming (the play route's prompt, after its song loads):
/// the shell waits for it as for a page's.
pub(crate) fn expect_host() {
    OPENING.with_borrow_mut(Opening::expect_host);
}

/// Whether the shell waits for a settled first screen (`ui_host`'s
/// frame calls [`frame`] then).
pub(crate) fn waiting() -> bool {
    OPENING.with_borrow(Opening::waiting)
}

/// Whether the shell is still up, its title showing: a start menu built
/// now comes up under it (`StartScreen::in_place`).
pub(crate) fn shown() -> bool {
    OPENING.with_borrow(Opening::shown)
}
