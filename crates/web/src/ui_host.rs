//! The web shell of the UI core (plan `ui-core`, step 3): the
//! host of every page whose UI is on the app's one canvas (song select,
//! Options, the editor, the studio, the plain pages, the play route's
//! results, the developer page `components::ui_dev`).
//!
//! The shell turns DOM events into `UiEvent`s and calls `Ui::handle`
//! inside each handler, carrying out the requests it returns there and
//! then (P2): the audio context is made and a sound started, the hidden
//! file input clicked, the hidden textarea focused, a window opened, all
//! still inside the gesture. `preventDefault` follows `Outcome::consumed`
//! (the canvas's own presses and wheels always).
//!
//! - **Pointers** on the canvas (`touch-action: none`, no context menu
//!   or iOS callout; captured on press), the **wheel** (ctrl+wheel and
//!   pinch kept from zooming the page), **keys** on the window,
//!   **focus**: `blur` and a hidden page release held input.
//! - **Typing** (P5) through a hidden `<textarea>` placed at the caret
//!   (step 0's recipe: opacity 0, 16 px, autocomplete, autocapitalize and
//!   autocorrect off, no spellcheck, `inputmode`, `enterkeyhint`,
//!   focused with `preventScroll` inside the gesture). Its value,
//!   selection and composition are read again on every composition,
//!   input, key and selection event; the composition's range is what
//!   changed since `compositionstart`; a key is the IME's while
//!   `isComposing` or with key code 229 (Safari's committing Enter); the
//!   textarea's `blur` ends typing.
//! - **Controllers** through the app's poller, by the player's menu
//!   bindings; a press counts as a gesture in Chrome and Firefox, not in
//!   WebKit (P2).
//! - **Back**: a dialog opened pushes a history entry, so the browser's
//!   Back (and Android's back gesture) closes it.
//! - **Size**: the visual viewport (a phone's keyboard shrinks it) less
//!   the safe-area insets, at the device pixel ratio; orientation flips
//!   are resizes.
//! - **Frames on demand** (P13): `requestAnimationFrame` only while
//!   `Ui::needs_redraw` (the poller keeps its own frames while a pad is
//!   connected and wakes this one on an edge).
//!
//! `window.__DDI_DEBUG.ui` publishes the screen stack, focus, the field,
//! the last requests, frames drawn, sounds played and where the named
//! actors are (CSS pixels), for the headless tests.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::{Rc, Weak};

use crate::component::{Component, Context};
use ddi_render::DrawList;
use ddi_ui::dev::Shared;
use ddi_ui::dev_widgets::{FoldFn, SharedWidgets};
use ddi_ui::event::{
    DeltaMode, KeyEvent, MenuEvent, Modifiers, PointerEvent, PointerKind, PointerPhase, TextEvent,
    TextSync, UiEvent, WheelEvent, wheel_pixels,
};
use ddi_ui::request::{Cursor, EnterKey, InputMode};
use ddi_ui::screens::{self as theme_screens, Env as ThemeEnv};
use ddi_ui::text_field::composition_range;
use ddi_ui::{Message, TextMode, Ui, UiRequest};
use gloo::events::{EventListener, EventListenerOptions};
use gloo::render::{AnimationFrame, request_animation_frame};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{HtmlCanvasElement, HtmlElement, HtmlInputElement, HtmlTextAreaElement};

use crate::web::audio::WebAudio;
use crate::web::display::{reduced_motion_query, safe_insets, system_reduced};
use crate::web::document;
use crate::web::gamepad::{Gamepads, PadNews};
use crate::web::gfx::{Gfx, SurfaceMode};
use crate::web::screen;
use crate::web::text::nfkd;

/// Requests kept for the debug view.
const KEPT_REQUESTS: usize = 24;

/// A frame's work past which the debug view counts it slow (ms): above a
/// 60 Hz frame with room, the frame drawing ahead may never reach.
const SLOW_FRAME_MS: f64 = 20.0;
/// The theme screens' actors whose places the debug view gives.
const THEME_NAMED: &[&str] = &[
    // Replays: the results' button, song select's plays list.
    "WatchReplay",
    "Watch",
    "Open",
    "Remove",
    "Newer",
    "Older",
    "Link.Manage",
    "Link.Calibrate",
    "Notice.Link0",
    "Notice.Link1",
    "Mod0",
    "PickFolder",
    "PickFiles",
    "NewSong",
    "Option.copy",
    "Option.videos",
    "Option.details",
    "Close",
    "Confirm",
    "Cancel",
    "RemovePack",
    "RemoveSong",
    "Reread",
    "AddIcon",
    "Ladder.Row1",
    "Ladder.Row2",
    "Ladder.Row4",
    "Tab3",
    "Tab4",
    "Chart1",
    "OffsetDown",
    "UseMean",
    "ResetOffset",
    "PanelSet2",
    "Wheel",
    "Search",
    "Info",
    "Tab0",
    "Tab1",
    "Tab2",
    "Ladder.Row0",
    "Ladder.Row3",
    "Ladder.Empty",
    "Link.Options",
    "Link.Add",
    "Play",
    "Chart0",
    "Chart2",
    "StyleButton",
    "SearchIcon",
    "SongList",
    "Retry",
    "OffsetUp",
    "PanelSet1",
    "Section1",
    "Option0",
    "Option2",
    "Link.Back",
    "OptionsIcon",
    "Back",
    "ResultsClip",
    "PanelSet0",
    "Extra",
    // A multiplayer stage's results: its tabs and its tables (Stage and
    // Stats since round RT).
    "Tab.Stage",
    "Tab.Standings",
    "Tab.Stats",
    "Tab.Graphs",
    "Panel.Stage",
    "Panel.Standings",
    "Panel.Stats",
];

/// The actors whose places the debug view gives.
const NAMED: [&str; 31] = [
    "Beep",
    "Link",
    "Files",
    "Dialog",
    "Popup",
    "Count",
    "Field",
    "FieldText",
    "Strip",
    "Row0",
    "Row3",
    "Yes",
    "No",
    "PopA",
    "PopB",
    "Status",
    "Title",
    "Widgets",
    "Songs",
    "Search",
    "Search.Item0",
    "Search.Item1",
    "Style",
    "Speed",
    "Speed.Choice0",
    "Panels",
    "Panels.Choice1",
    "Reverse",
    "Volume",
    "Panel.Timing",
    "Songs.Bar",
];

/// What the composition started from.
struct Composition {
    before: String,
    data: String,
}

pub(crate) struct Host {
    pub(crate) ui: Ui,
    pub(crate) dev: Shared,
    pub(crate) gfx: Option<Rc<Gfx>>,
    pub(crate) attachment: Option<screen::Attachment>,
    canvas: HtmlCanvasElement,
    /// The frame the canvas is placed in (the route's own); `None` when
    /// embedded in another screen's canvas ([`embed`]).
    frame_el: Option<HtmlElement>,
    pub(crate) textarea: HtmlTextAreaElement,
    files: HtmlInputElement,
    pub(crate) raf: Option<AnimationFrame>,
    last_ms: Option<f64>,
    /// Frames stopped (idle) since, seconds on the performance timeline,
    /// and the timer that wakes them for a screen's deadline
    /// ([`ddi_ui::Ui::idle_wake`]).
    idle_since: Option<f64>,
    wake: Option<gloo::timers::callback::Timeout>,
    frames: u64,
    requests: VecDeque<String>,
    audio: Option<WebAudio>,
    beep: Option<web_sys::AudioBuffer>,
    sounds: u32,
    composition: Option<Composition>,
    /// The input the hints followed in the host before, a pad its hub has
    /// not listed yet: taken with its first list ([`hand_over`]).
    pending_source: Option<ddi_ui::controller_hints::Source>,
    /// History entries pushed for the layers over the first, and pops of
    /// ours on their way (one thing at a time: `ddi_ui::back_stack`).
    entries: ddi_ui::back_stack::Entries,
    /// A navigation asked for while our own entries are popped (a dialog
    /// closing as it navigates): done once they are, or the pop, which
    /// Firefox carries out later, would undo it.
    navigate_after_pops: Option<String>,
    /// What hears whether the page goes where [`navigate`] sent it.
    as_it_goes: Option<Box<dyn FnOnce(bool)>>,
    /// The route this host runs on (`crate::router::current_page` as it
    /// was made): the history's entries of that route alone are its own.
    route: crate::router::Route,
    files_picked: u32,
    last_consumed: bool,
    /// The pointer's shape the screen asked for (`screen::set_shape`,
    /// written again when the canvas comes back).
    cursor: &'static str,
    /// A mouse button is held (the pointer is not hidden then).
    mouse_held: bool,
    /// A page's host: drawn on the app's new device when the old one is
    /// lost, its screens as they were ([`device_lost`]).
    lost: Option<screen::Listener>,
    list: DrawList,
    pub(crate) closed: bool,
    /// Where the caret was last put (CSS pixels of the canvas).
    caret: Option<[f32; 4]>,
    pub(crate) widgets: SharedWidgets,
    /// Textures were being loaded at the last frame: frames go on until
    /// they are in.
    loading: bool,
    /// The last frame's work and the slowest since the last report, ms.
    cpu_ms: f64,
    worst_ms: f64,
    /// Work of every frame drawn so far, ms (with `frames`, the mean).
    total_ms: f64,
    /// Frames whose work took over [`SLOW_FRAME_MS`], and of the frames
    /// that took a step of drawing Settings' pictures ahead, how many and
    /// how many of them took over it (round PL follow-up).
    over: [u64; 3],
    /// Those frames by what their step did
    /// (`ddi_shell::stills::take_ahead_step`): frames, over
    /// [`SLOW_FRAME_MS`], the longest (ms).
    ahead_took: Vec<(&'static str, u64, u64, f64)>,
    texture_stats: Option<ddi_render::texture_cache::TextureStats>,
    /// Options' field preview (`crate::field_preview`), made when first
    /// shown ([`Host::field_preview`] says where; frames go on while it
    /// shows).
    field: Rc<RefCell<Option<crate::field_preview::FieldPreviewHost>>>,
    /// The theme's screens, when the route asked for them.
    theme: Option<ThemeHost>,
    /// Over another screen's canvas ([`embed`]): its size is the canvas's,
    /// history is the route's, the debug state is added to the page's.
    embedded: bool,
    /// What the embedding screen adds to `__DDI_DEBUG`.
    extra: Option<DebugFn>,
    /// Embedded: where the canvas goes after a lost device, and the
    /// listeners on the canvas (made again with it).
    slot: Option<HtmlElement>,
    listeners: Vec<EventListener>,
    /// Where the options screen shows the field's preview, physical
    /// pixels of the canvas ([`UiRequest::FieldPreview`]).
    pub(crate) field_preview: Option<[f32; 4]>,
    receptor_preview: Option<ddi_ui::screens::prompt_controls::Picture>,
    /// The chart song select shows ([`warm_cell`]), its prompt's
    /// diagram's skin to ready ahead on the app's preview at the next
    /// frame (which has the device).
    warm: WarmCell,
    /// The settings the options page is editing, handed over as they
    /// change (taken by the next frame); the preview reads the stored
    /// ones on the developer routes, where nothing hands them over.
    field_settings: Rc<RefCell<Option<crate::settings::Settings>>>,
    field_last: Option<crate::settings::Settings>,
    /// Under reduced motion the preview is one still frame: frames are
    /// drawn only this many more times (after a change, while a skin
    /// loads), then none.
    field_busy: u32,
    field_size: [u32; 2],
    /// A chooser's stills asked for, handed to the stills at the next
    /// frame (which has the device; `crate::chooser_stills`): the frame's
    /// requests merged as both shells merge them, a warm never erasing a
    /// want or a give-up.
    stills_wanted: ddi_ui::screens::chooser::StillsInbox,
    /// A page's own drawing before the 2D pass ([`set_frame_hook`]), and
    /// whether it wanted frames to go on at the last frame.
    frame_hook: Option<FrameHook>,
    hook_busy: bool,
    /// When the debug state was last published (ms on the performance
    /// timeline), the layers it named, whether it has missed a change
    /// since, and the timer that publishes that change ([`publish`]).
    debug_at: std::cell::Cell<f64>,
    debug_layers: RefCell<Vec<String>>,
    debug_stale: std::cell::Cell<bool>,
    debug_flush: Option<gloo::timers::callback::Timeout>,
}

/// A page's drawing in each frame, before the 2D pass (song select's
/// preview movie, `crate::preview_movie`): given the device, the frame's
/// encoder, the UI and the frame's time (ms); whether frames are to go on.
pub(crate) type FrameHook = Box<dyn FnMut(&Gfx, &mut wgpu::CommandEncoder, &Ui, f64) -> bool>;

/// The demo's moment the still preview shows (ms).
const FIELD_STILL_MS: f64 = 2500.0;

/// Adds an embedding screen's state to `__DDI_DEBUG`.
pub(crate) type DebugFn = Box<dyn Fn(&js_sys::Object)>;

/// What the theme's screens run with.
pub(crate) struct ThemeHost {
    pub(crate) env: ThemeEnv,
    look: Rc<ddi_theme::Infinito>,
    /// The system asks for reduced motion (`prefers-reduced-motion`).
    system_reduced: Rc<std::cell::Cell<bool>>,
}

pub(crate) type Started = (Rc<RefCell<Host>>, Vec<EventListener>, Option<Gamepads>);

/// What a page with its UI on the canvas keeps and does alike (song
/// select, Options, the editor, the studio, the plain pages).
#[derive(Default)]
pub(crate) struct UiPage {
    /// The UI, once started.
    pub(crate) started: Option<Started>,
    /// Why the UI cannot run; the page says it instead.
    failure: Option<String>,
}

impl UiPage {
    /// Runs `ui` in the page's root ([`start_ui`]), the device to come
    /// ([`attach_gfx`]); what started, for the page's own hooks. Why it
    /// could not start, or the device did not come, goes to `failed`.
    pub(crate) fn start<C: Component>(
        &mut self,
        ctx: &Context<C>,
        ui: Ui,
        theme: Option<ThemeHost>,
        extra: Option<DebugFn>,
        failed: fn(String) -> C::Message,
    ) -> Option<&mut Started> {
        match start_ui(ctx.root(), ui, theme, extra) {
            Ok(started) => {
                let link = ctx.link().clone();
                attach_gfx(started.0.clone(), move |e| link.send_message(failed(e)));
                Some(self.started.insert(started))
            }
            Err(e) => {
                ctx.link().send_message(failed(e));
                None
            }
        }
    }

    /// The UI stopped, for `reason`: [`UiPage::view`] says it from now on.
    pub(crate) fn fail(&mut self, reason: String) {
        self.failure = Some(reason);
        self.stop();
    }

    /// The page's root as `class`, where the UI runs (`true`); else the
    /// page saying why it does not.
    pub(crate) fn view<C: Component>(&self, ctx: &Context<C>, class: &str) -> bool {
        match &self.failure {
            Some(reason) => {
                crate::component::no_gpu(ctx.root(), reason);
                false
            }
            None => {
                ctx.root().set_class_name(class);
                true
            }
        }
    }

    /// The route left: the UI stopped, what it wrote under `debug_keys`
    /// forgotten.
    pub(crate) fn destroy(&self, debug_keys: &[&str]) {
        self.stop();
        crate::web::forget_debug(debug_keys);
    }

    fn stop(&self) {
        if let Some((host, _, pads)) = &self.started {
            stop_ui(host, pads.as_ref());
        }
    }
}

/// A page's UI on the theme's design: under the boot shell its screen
/// comes in as the shell fades; the theme draws its own focus.
pub(crate) fn theme_ui() -> Ui {
    let mut ui = Ui::new(theme_screens::DESIGN, TextMode::Mirror, true);
    ui.hold_entrances(crate::boot::shown());
    ui.set_focus_ring(false);
    // Ctrl and the comma open Settings where the browser hands them over
    // (on a Mac, ⌘, stays the browser's).
    ui.set_settings_key(ddi_ui::SettingsKey::Ctrl);
    // The shared header and footer stay put from page to page where both
    // have them: a page leaving for one keeps its bars, and the next
    // page's show at once.
    ui.set_bars_route(Rc::new(|request| match request {
        UiRequest::Navigate(route) => crate::router::has_bars(&crate::router::Route::parse(route)),
        UiRequest::Back => {
            crate::router::has_bars(&crate::router::Route::parse(&crate::router::back_target()))
        }
        _ => false,
    }));
    ui.carry_bars(BARS_CARRIED.with(|c| c.replace(false)));
    ui
}

thread_local! {
    /// The last page left with its bars shown, for the next page's UI
    /// ([`theme_ui`]).
    static BARS_CARRIED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Gives the host the app's device once it is there; `failed` hears why it
/// is not.
fn attach_gfx(host: Rc<RefCell<Host>>, failed: impl FnOnce(String) + 'static) {
    wasm_bindgen_futures::spawn_local(async move {
        match screen::gfx().await {
            Ok(gfx) => {
                let Ok(mut h) = host.try_borrow_mut() else {
                    return;
                };
                if h.closed {
                    return;
                }
                gfx.set_mode(SurfaceMode::Plain);
                h.gfx = Some(gfx);
                drop(h);
                schedule(&host);
            }
            Err(e) => failed(e),
        }
    });
}

/// Stops a host [`start_ui`] made (the route left).
pub(crate) fn stop_ui(host: &Rc<RefCell<Host>>, pads: Option<&Gamepads>) {
    if let Some(pads) = pads {
        pads.set_listener(None);
    }
    if let Ok(mut h) = host.try_borrow_mut() {
        keep_source(h.ui.hints().source().clone());
        h.closed = true;
        h.raf = None;
        h.attachment = None;
        let _ = h.textarea.blur();
        drop_field(&h);
        h.frame_hook = None;
        if let Some(gfx) = h.gfx.take() {
            gfx.set_mode(SurfaceMode::Scene);
        }
        let as_it_goes = h.as_it_goes.take();
        drop(h);
        if let Some(f) = as_it_goes {
            f(false);
        }
    }
}

/// The field's preview outlives the page (its skin stays in for the
/// next screen that draws it: Options, the start prompt), but the 2D
/// pass forgets its image and its textures go.
pub(crate) fn drop_field(h: &Host) {
    let mut slot = h.field.borrow_mut();
    if let (Some(f), Some(gfx)) = (slot.as_mut(), h.gfx.as_ref())
        && f.on(gfx)
    {
        f.release(gfx);
    }
}

/// Where song select puts the controls of the chart it shows (set from
/// its calls, inside the host's own frame): the start prompt's
/// diagram's skin is readied for them ahead on the app's field preview
/// at the host's next frame, so the prompt shows its receptors at once.
pub(crate) type WarmCell = Rc<RefCell<Option<Rc<ddi_ui::screens::prompt_controls::Controls>>>>;

/// Gives the host song select's [`WarmCell`] (the page's own, filled
/// from the screen's first calls, before the host was handed out).
pub(crate) fn use_warm_cell(host: &Rc<RefCell<Host>>, cell: WarmCell) {
    host.borrow_mut().warm = cell;
}

/// Where a page editing the settings hands them to the field's preview
/// ([`Host::field_settings`]): set it whenever they change.
pub(crate) fn field_settings(
    host: &Rc<RefCell<Host>>,
) -> Rc<RefCell<Option<crate::settings::Settings>>> {
    host.borrow().field_settings.clone()
}

/// Draws `hook` in each frame from now on (`None`: no more), before the
/// 2D pass.
pub(crate) fn set_frame_hook(host: &Rc<RefCell<Host>>, hook: Option<FrameHook>) {
    if let Ok(mut h) = host.try_borrow_mut() {
        h.frame_hook = hook;
        h.hook_busy = false;
    }
    schedule(host);
}

/// Broadcasts message `name` to the host's screens and wakes it, as soon
/// as the host is free (after the handler that asked returns); nothing
/// once it is gone.
/// A point in the window (a drop's `clientX`, `clientY`) on the UI's
/// screen, in the virtual pixels [`ddi_ui::Ui::visible_bounds`] gives.
pub(crate) fn virtual_point(host: &Rc<RefCell<Host>>, client: [f64; 2]) -> [f32; 2] {
    let h = host.borrow();
    let origin = h.canvas.get_bounding_client_rect();
    h.ui.viewport().to_virtual([
        (client[0] - origin.left()) as f32,
        (client[1] - origin.top()) as f32,
    ])
}

pub(crate) fn broadcast_soon(host: Weak<RefCell<Host>>, name: &'static str) {
    broadcast_message_soon(host, Message::new(name));
}

/// [`broadcast_soon`] with a message's parameters.
pub(crate) fn broadcast_message_soon(host: Weak<RefCell<Host>>, message: Message) {
    crate::web::next_task(move || {
        let Some(h) = host.upgrade() else { return };
        if let Ok(mut hm) = h.try_borrow_mut() {
            hm.ui.broadcast(message);
        }
        wake(&h);
    });
}

/// `host`'s screen leaves for `route` from outside its events, by the way
/// its own [`UiRequest::Navigate`] takes ([`ddi_ui::Ui::navigate`]).
/// `as_it_goes` is called once: with true as the address changes, once the
/// screen has left; with false where it does not leave for it, at once, or
/// where the page goes another way meanwhile, the address changed already.
pub(crate) fn navigate(
    host: &Weak<RefCell<Host>>,
    route: String,
    as_it_goes: impl FnOnce(bool) + 'static,
) {
    let leaving = host.upgrade().filter(|rc| {
        rc.try_borrow_mut()
            .is_ok_and(|mut h| !h.closed && h.ui.navigate(route))
    });
    let Some(rc) = leaving else {
        as_it_goes(false);
        return;
    };
    rc.borrow_mut().as_it_goes = Some(Box::new(as_it_goes));
    wake(&rc);
}

/// Puts `text` on the clipboard (inside the gesture that asked, as
/// browsers want), then tells the hosts' screens how it went once the
/// browser says (`ddi_ui::request::copy_answer`, with the request's
/// `number`): copied, or refused where the page has no clipboard (not a
/// secure context) or the browser refuses it the write. The refusal is answered here, never left to the
/// page's unhandled rejections.
fn copy_text(text: String, number: Option<u32>) {
    let written = web_sys::window().and_then(|w| {
        let nav = w.navigator();
        let cb = js_sys::Reflect::get(&nav, &"clipboard".into()).ok()?;
        let write = js_sys::Reflect::get(&cb, &"writeText".into())
            .ok()?
            .dyn_into::<js_sys::Function>()
            .ok()?;
        write
            .call1(&cb, &text.into())
            .ok()?
            .dyn_into::<js_sys::Promise>()
            .ok()
    });
    let tell = move |copied: bool| {
        for host in UP.with_borrow(|up| up.clone()) {
            broadcast_message_soon(host, ddi_ui::request::copy_answer(copied, number));
        }
    };
    match written {
        Some(promise) => wasm_bindgen_futures::spawn_local(async move {
            tell(wasm_bindgen_futures::JsFuture::from(promise).await.is_ok());
        }),
        None => tell(false),
    }
}

/// Draws a frame soon (the UI changed outside its events: a message
/// broadcast by the shell).
pub(crate) fn wake(host: &Rc<RefCell<Host>>) {
    schedule(host);
}

/// A step of `host`'s screens while the page is hidden and the browser
/// gives it no frame (`ddi_ui::Ui::step_unseen`: what must not wait for
/// the page to be seen again, nothing drawn): its clocks set as a frame
/// sets them, what the screens asked for carried out. A room's stage's
/// prompt starts the play its player readied for once the room starts
/// the stage (the maintainer, 2026-11-17).
pub(crate) fn step_unseen(host: &Rc<RefCell<Host>>) {
    let Ok(mut h) = host.try_borrow_mut() else {
        return;
    };
    if h.closed {
        return;
    }
    let (origin, now) = web_sys::window()
        .and_then(|w| w.performance())
        .map_or((0.0, 0.0), |p| (p.time_origin(), p.now()));
    h.ui.set_clock((origin + now) / 1000.0);
    h.ui.set_wall_ms(crate::room::now_ms());
    h.ui.step_unseen();
    let requests = h.ui.take_requests();
    h.run(requests);
    h.navigate_now();
}

/// Runs `ui` (with `theme`'s env, when given) on the app's canvas over the
/// whole window in `el`, a route of its own: its frame, the hidden inputs,
/// the listeners, the pads, history for its dialogs; `extra` adds to
/// `__DDI_DEBUG`. The device comes later ([`attach_gfx`]).
pub(crate) fn start_ui(
    el: &HtmlElement,
    ui: Ui,
    theme: Option<ThemeHost>,
    extra: Option<DebugFn>,
) -> Result<Started, String> {
    let doc = document();
    let make = |tag: &str| doc.create_element(tag).map_err(|e| format!("{e:?}"));
    let frame_el: HtmlElement = make("div")?.unchecked_into();
    frame_el.set_class_name("ui-dev-frame");
    el.append_child(&frame_el).map_err(|e| format!("{e:?}"))?;
    let attachment = screen::attach(&frame_el, "ui-dev-canvas").ok_or("no canvas")?;
    let canvas = screen::canvas().ok_or("no canvas")?;
    let (textarea, files) = host_inputs(el)?;
    let host = new_host(
        ui,
        canvas.clone(),
        Some(attachment),
        Some(frame_el),
        textarea.clone(),
        files.clone(),
        theme,
    );
    host.borrow_mut().extra = extra;
    {
        let weak = Rc::downgrade(&host);
        let lost = screen::on_lost(move || {
            if let Some(h) = weak.upgrade() {
                device_lost(&h);
            }
        });
        host.borrow_mut().lost = Some(lost);
    }
    resize(&host);
    // Back into an entry pushed for a dialog of an earlier visit (a reload,
    // the route left with a dialog open): that dialog is gone, so step back
    // to the route's own entry.
    if let Some(n) = pushed_depth()
        && let Some(history) = web_sys::window().and_then(|w| w.history().ok())
    {
        host.borrow_mut().entries.went(history_now());
        let _ = history.go_with_delta(-(n as i32));
    }
    let mut listeners = listen(&host, &canvas, &textarea, &files);
    theme_listeners(&host, &mut listeners);
    let pads = Gamepads::new();
    if let Some(p) = &pads {
        p.for_page();
        // Edges go to the listener alone: nothing drains a queue here.
        p.set_queue(false);
        let weak = Rc::downgrade(&host);
        p.set_listener(Some(Box::new(move |news| pad_news(&weak, news))));
        hand_over(&host, p.connected());
    } else {
        hand_over(&host, Vec::new());
    }
    publish(&host.borrow());
    Ok((host, listeners, pads))
}

/// The hidden textarea (typing, P5) and file input, in `el`.
fn host_inputs(el: &HtmlElement) -> Result<(HtmlTextAreaElement, HtmlInputElement), String> {
    let doc = document();
    let make = |tag: &str| doc.create_element(tag).map_err(|e| format!("{e:?}"));
    let textarea: HtmlTextAreaElement = make("textarea")?.unchecked_into();
    textarea.set_class_name("ui-dev-input");
    for (k, v) in [
        ("autocomplete", "off"),
        ("autocapitalize", "off"),
        ("autocorrect", "off"),
        ("spellcheck", "false"),
        ("rows", "1"),
        ("aria-hidden", "true"),
        ("tabindex", "-1"),
    ] {
        let _ = textarea.set_attribute(k, v);
    }
    el.append_child(&textarea).map_err(|e| format!("{e:?}"))?;
    let files: HtmlInputElement = make("input")?.unchecked_into();
    files.set_type("file");
    files.set_multiple(true);
    files.set_class_name("ui-dev-files");
    // Out of the Tab order, as the textarea.
    let _ = files.set_attribute("tabindex", "-1");
    el.append_child(&files).map_err(|e| format!("{e:?}"))?;
    Ok((textarea, files))
}

/// The theme for a page: [`theme_host_with`] the library's search fold,
/// [`nfkd`].
pub(crate) fn theme_host() -> ThemeHost {
    theme_host_with(Rc::new(nfkd))
}

/// The theme, motion as the settings and the system say (its faces are
/// asked for at start, `crate::start`), searches folded by `fold`.
pub(crate) fn theme_host_with(fold: FoldFn) -> ThemeHost {
    let settings = crate::settings::Settings::load();
    let look = Rc::new(ddi_theme::Infinito::new());
    let env = ThemeEnv::new(look.clone(), fold);
    let system = system_reduced();
    // The screens' and plays' shared code reads it too (round PX-M).
    ddi_ui::state::settings::set_system_motion(Some(system));
    env.follow_motion(settings.reduced_motion, system);
    env.follow_cursor(&settings);
    ThemeHost {
        env,
        look,
        system_reduced: Rc::new(std::cell::Cell::new(system)),
    }
}

impl ThemeHost {
    pub(crate) fn env(&self) -> &ThemeEnv {
        &self.env
    }
}

fn new_host(
    ui: Ui,
    canvas: HtmlCanvasElement,
    attachment: Option<screen::Attachment>,
    frame_el: Option<HtmlElement>,
    textarea: HtmlTextAreaElement,
    files: HtmlInputElement,
    theme: Option<ThemeHost>,
) -> Rc<RefCell<Host>> {
    HOSTS.with(|h| h.set(h.get() + 1));
    let settings = crate::settings::Settings::load();
    let embedded = frame_el.is_none();
    let mut ui = ui;
    // The menus' controller bindings (Options gives the UI its edits),
    // and whether a pad's press is a user gesture here (not in WebKit).
    ui.set_controls(settings.controls, settings.controller_styles);
    ui.set_pad_gesture(!is_webkit());
    let host = Rc::new(RefCell::new(Host {
        ui,
        dev: Shared::default(),
        widgets: SharedWidgets::default(),
        gfx: None,
        attachment,
        canvas,
        frame_el,
        textarea,
        files,
        raf: None,
        last_ms: None,
        idle_since: None,
        wake: None,
        frames: 0,
        requests: VecDeque::new(),
        audio: None,
        beep: None,
        sounds: 0,
        composition: None,
        pending_source: None,
        entries: Default::default(),
        navigate_after_pops: None,
        as_it_goes: None,
        route: crate::router::current_page(),
        files_picked: 0,
        last_consumed: false,
        cursor: "default",
        mouse_held: false,
        lost: None,
        list: DrawList::new(),
        closed: false,
        caret: None,
        loading: false,
        field: crate::field_preview::slot(),
        cpu_ms: 0.0,
        worst_ms: 0.0,
        total_ms: 0.0,
        over: [0; 3],
        ahead_took: Vec::new(),
        texture_stats: None,
        theme,
        embedded,
        extra: None,
        slot: None,
        listeners: Vec::new(),
        field_preview: None,
        receptor_preview: None,
        warm: Rc::default(),
        field_settings: Rc::default(),
        field_last: None,
        field_busy: 0,
        stills_wanted: Default::default(),
        field_size: [0, 0],
        frame_hook: None,
        hook_busy: false,
        debug_at: std::cell::Cell::new(f64::NEG_INFINITY),
        debug_layers: RefCell::default(),
        debug_stale: std::cell::Cell::new(false),
        debug_flush: None,
    }));
    // A pointer a host before this one hid (a key's press on the start
    // prompt) stays hidden until the mouse moves.
    screen::set_shape("default");
    UP.with_borrow_mut(|up| {
        up.retain(|w| w.strong_count() > 0);
        up.push(Rc::downgrade(&host));
    });
    host
}

/// The theme's listeners: faces loading, the system's reduced motion.
fn theme_listeners(host: &Rc<RefCell<Host>>, listeners: &mut Vec<EventListener>) {
    if host.borrow().theme.is_none() {
        return;
    }
    // A face loaded: the runs drawn meanwhile are drawn again.
    let weak = Rc::downgrade(host);
    crate::web::text::on_fonts_loaded(move || {
        let Some(rc) = weak.upgrade() else {
            // The page is gone: no more calls.
            return false;
        };
        if let Ok(mut h) = rc.try_borrow_mut() {
            h.ui.forget_metrics();
            h.ui.broadcast(Message::new("FontsLoaded"));
        }
        schedule(&rc);
        true
    });
    // The system's reduced motion changed.
    if let Some(q) = reduced_motion_query() {
        let weak = Rc::downgrade(host);
        listeners.push(EventListener::new(&q, "change", move |e| {
            let reduce = js_sys::Reflect::get(e, &"matches".into())
                .ok()
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let Some(rc) = weak.upgrade() else { return };
            if let Ok(mut h) = rc.try_borrow_mut()
                && let Some(t) = &h.theme
            {
                t.system_reduced.set(reduce);
                ddi_ui::state::settings::set_system_motion(Some(reduce));
                let setting = crate::settings::Settings::load().reduced_motion;
                t.env.reduced_motion.set(setting.reduced(reduce));
                h.ui.broadcast(Message::new("ReducedMotion"));
            }
            schedule(&rc);
        }));
    }
}

/// A theme screen drawn on another screen's canvas (the play route's
/// results): its own input, frames on demand, the theme; the canvas, its
/// place and the route stay the embedding screen's. Dropping it stops
/// it.
pub(crate) struct Embedded {
    pub(crate) host: Rc<RefCell<Host>>,
    /// The theme's (fonts, reduced motion).
    _listeners: Vec<EventListener>,
}

/// Runs `ui` (built with `theme`'s env) on the app's canvas, already in
/// the page; the hidden inputs go in `container`; `extra` adds to
/// `__DDI_DEBUG` what the embedding screen shows.
pub(crate) fn embed(
    container: &HtmlElement,
    ui: Ui,
    theme: ThemeHost,
    extra: DebugFn,
) -> Result<Embedded, String> {
    let canvas = screen::canvas().ok_or("no canvas")?;
    let (textarea, files) = host_inputs(container)?;
    let host = new_host(
        ui,
        canvas.clone(),
        None,
        None,
        textarea.clone(),
        files.clone(),
        Some(theme),
    );
    host.borrow_mut().extra = Some(extra);
    host.borrow_mut().slot = Some(container.clone());
    resize(&host);
    let canvas_listeners = listen(&host, &canvas, &textarea, &files);
    host.borrow_mut().listeners = canvas_listeners;
    let mut listeners = Vec::new();
    theme_listeners(&host, &mut listeners);
    let weak = Rc::downgrade(&host);
    wasm_bindgen_futures::spawn_local(async move {
        if let Ok(gfx) = screen::gfx().await {
            embedded_gfx(&weak, gfx, false);
        }
    });
    publish(&host.borrow());
    Ok(Embedded {
        host,
        _listeners: listeners,
    })
}

fn embedded_gfx(weak: &Weak<RefCell<Host>>, gfx: Rc<Gfx>, again: bool) {
    let Some(rc) = weak.upgrade() else { return };
    if again {
        // The device came with a new canvas: into the slot (an embedded
        // screen's) or the page's frame, listened to.
        let parts = rc.try_borrow().ok().and_then(|h| {
            let (place, id) = match (&h.slot, &h.frame_el) {
                (Some(s), _) => (s.clone(), "game-canvas"),
                (None, Some(f)) => (f.clone(), "ui-dev-canvas"),
                _ => return None,
            };
            Some((place, id, h.textarea.clone(), h.files.clone(), h.closed))
        });
        let Some((slot, id, textarea, files, closed)) = parts else {
            return;
        };
        if closed {
            return;
        }
        let attachment = screen::attach(&slot, id);
        let Some(canvas) = screen::canvas() else {
            return;
        };
        if let Ok(mut h) = rc.try_borrow_mut() {
            h.attachment = attachment;
            h.canvas = canvas.clone();
            screen::set_shape(h.cursor);
            h.listeners.clear();
        }
        let listeners = listen(&rc, &canvas, &textarea, &files);
        if let Ok(mut h) = rc.try_borrow_mut() {
            h.listeners = listeners;
        }
        resize(&rc);
    }
    {
        let Ok(mut h) = rc.try_borrow_mut() else {
            return;
        };
        if h.closed {
            return;
        }
        gfx.set_mode(SurfaceMode::Plain);
        h.gfx = Some(gfx);
        // Everything again on the new device (the cache reloads what is
        // drawn).
        h.ui.broadcast(Message::new("DeviceChanged"));
    }
    schedule(&rc);
}

impl Embedded {
    /// The app's device was made again: drawn on the new one.
    pub(crate) fn device_lost(&self) {
        device_lost(&self.host);
    }
}

/// The app's device was made again: the host's screens, as they are (the
/// section, the row, a dialog open), drawn on the new one.
pub(crate) fn device_lost(host: &Rc<RefCell<Host>>) {
    if let Ok(mut h) = host.try_borrow_mut() {
        h.gfx = None;
        h.raf = None;
    }
    let weak = Rc::downgrade(host);
    wasm_bindgen_futures::spawn_local(async move {
        // The new device, once it is made (the lost one may still be
        // the current one for a moment).
        for _ in 0..100 {
            match screen::gfx().await {
                Ok(gfx) if !gfx.is_lost() => {
                    embedded_gfx(&weak, gfx, true);
                    return;
                }
                Ok(_) => gloo::timers::future::TimeoutFuture::new(100).await,
                Err(_) => return,
            }
            if weak.upgrade().is_none_or(|h| h.borrow().closed) {
                return;
            }
        }
    });
}

thread_local! {
    /// The hosts alive: whether a UI screen draws on the canvas
    /// (`crate::opening` waits for its screen).
    static HOSTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// The input the hints followed when the last host closed (or in the
    /// play since): the next host's UI starts from it ([`hand_over`]).
    /// Before any input, a touch screen where a finger is the primary
    /// pointer (`pointer: coarse`: phones, tablets), else the keyboard.
    static LAST_SOURCE: RefCell<ddi_ui::controller_hints::Source> = RefCell::new(first_source());
    /// The hosts up, to wake for the shell's fade ([`wake_all`]).
    static UP: RefCell<Vec<Weak<RefCell<Host>>>> = const { RefCell::new(Vec::new()) };
}

/// The input source before any input: touch where a finger is the
/// primary pointer (plan `touch-controls`).
fn first_source() -> ddi_ui::controller_hints::Source {
    let coarse = web_sys::window()
        .and_then(|w| w.match_media("(pointer: coarse)").ok().flatten())
        .is_some_and(|q| q.matches());
    if coarse {
        ddi_ui::controller_hints::Source::Touch
    } else {
        ddi_ui::controller_hints::Source::Keyboard
    }
}

/// How many UI hosts are alive.
pub(crate) fn hosts() -> usize {
    HOSTS.with(std::cell::Cell::get)
}

/// The input the hints follow, kept for the next host (a host closing,
/// a play's key or pad press).
pub(crate) fn keep_source(source: ddi_ui::controller_hints::Source) {
    LAST_SOURCE.with_borrow_mut(|s| *s = source);
}

/// Whether the input the hints follow now, as last kept, is touch: touch
/// shows a play's touch controls (plan `touch-controls`).
pub(crate) fn kept_source_is_touch() -> bool {
    LAST_SOURCE.with_borrow(ddi_ui::controller_hints::Source::is_touch)
}

/// A new host's UI: the pads connected (`pads`, its hub's) and the input
/// the hints followed last.
pub(crate) fn hand_over(host: &Rc<RefCell<Host>>, pads: Vec<ddi_engine::ConnectedPad>) {
    if let Ok(mut h) = host.try_borrow_mut() {
        h.ui.set_pads(pads);
        let source = LAST_SOURCE.with_borrow(Clone::clone);
        h.ui.set_source(source.clone());
        // A hub just made has read no pads yet.
        if h.ui.hints().source() != &source {
            h.pending_source = Some(source);
        }
    }
}

/// A dialog over the page's screen from outside its events (a room's
/// notice that its stage is due, `crate::room`): made with the theme's
/// environment of the first host up that has one, opened over its
/// current screen. Whether one was opened.
pub(crate) fn push_dialog<S: ddi_ui::Screen + 'static>(
    make: impl FnOnce(&ThemeEnv) -> Option<S>,
) -> bool {
    let up: Vec<Rc<RefCell<Host>>> =
        UP.with_borrow_mut(|up| up.iter().filter_map(Weak::upgrade).collect());
    for host in &up {
        let Ok(mut h) = host.try_borrow_mut() else {
            continue;
        };
        if h.closed {
            continue;
        }
        let Some(env) = h.theme.as_ref().map(|t| t.env.clone()) else {
            continue;
        };
        // Not over a control being bound: asked again once it is done.
        if h.ui.notices_wait() {
            return false;
        }
        let Some(dialog) = make(&env) else {
            return false;
        };
        let pushed = h.ui.push_dialog(dialog);
        drop(h);
        schedule(host);
        return pushed;
    }
    false
}

/// A frame for every host up (the shell's fade begins: the screens
/// held under it come in, `Ui::reveal`).
pub(crate) fn wake_all() {
    let up: Vec<Rc<RefCell<Host>>> =
        UP.with_borrow_mut(|up| up.iter().filter_map(Weak::upgrade).collect());
    for host in &up {
        schedule(host);
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        HOSTS.with(|h| h.set(h.get().saturating_sub(1)));
    }
}

impl Drop for Embedded {
    fn drop(&mut self) {
        if let Ok(mut h) = self.host.try_borrow_mut() {
            keep_source(h.ui.hints().source().clone());
            h.closed = true;
            h.raf = None;
            h.listeners.clear();
            let _ = h.textarea.blur();
            // The canvas is the app's one: a pointer this host's screen
            // asked for (over the prompt's Start, pressed) would stay on
            // whatever draws next (a play) with no host to change it. A
            // hidden pointer stays hidden until the mouse moves.
            screen::set_shape("default");
            drop_field(&h);
            h.textarea.remove();
            h.files.remove();
        }
    }
}

/// WebKit (Safari, and every browser on iOS) does not count a pad press
/// as a user gesture.
fn is_webkit() -> bool {
    let ua = web_sys::window()
        .and_then(|w| w.navigator().user_agent().ok())
        .unwrap_or_default();
    ua.contains("AppleWebKit") && !ua.contains("Chrome/") && !ua.contains("Chromium/")
}

fn modifiers(e: &web_sys::MouseEvent) -> Modifiers {
    Modifiers {
        shift: e.shift_key(),
        ctrl: e.ctrl_key(),
        alt: e.alt_key(),
        meta: e.meta_key(),
    }
}

fn num(v: &JsValue, key: &str) -> f64 {
    js_sys::Reflect::get(v, &key.into())
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0)
}

fn listen(
    host: &Rc<RefCell<Host>>,
    canvas: &HtmlCanvasElement,
    textarea: &HtmlTextAreaElement,
    files: &HtmlInputElement,
) -> Vec<EventListener> {
    let window = web_sys::window().expect("window");
    let doc = document();
    let active = EventListenerOptions::enable_prevent_default();
    let mut out = Vec::new();
    let weak = Rc::downgrade(host);

    for (name, phase) in [
        ("pointerdown", PointerPhase::Down),
        ("pointermove", PointerPhase::Move),
        ("pointerup", PointerPhase::Up),
        ("pointercancel", PointerPhase::Cancel),
        ("pointerleave", PointerPhase::Leave),
    ] {
        let weak = weak.clone();
        let canvas2 = canvas.clone();
        out.push(EventListener::new_with_options(
            canvas,
            name,
            active,
            move |e| {
                let Some(e) = e.dyn_ref::<web_sys::PointerEvent>() else {
                    return;
                };
                let rect = canvas2.get_bounding_client_rect();
                let kind = match e.pointer_type().as_str() {
                    "touch" => PointerKind::Touch,
                    "pen" => PointerKind::Pen,
                    _ => PointerKind::Mouse,
                };
                if phase == PointerPhase::Down {
                    let _ = canvas2.set_pointer_capture(e.pointer_id());
                }
                let event = UiEvent::Pointer(PointerEvent {
                    id: e.pointer_id() as u64,
                    kind,
                    phase,
                    pos: [
                        (num(e, "clientX") - rect.left()) as f32,
                        (num(e, "clientY") - rect.top()) as f32,
                    ],
                    buttons: u32::from(e.buttons()),
                    modifiers: modifiers(e),
                    time: e.time_stamp(),
                });
                let consumed = dispatch(&weak, event);
                // A press on the canvas is the game's: no focus change (the
                // textarea keeps it while typing), no compatibility mouse
                // events, no text selection.
                if consumed || phase == PointerPhase::Down {
                    e.prevent_default();
                }
            },
        ));
    }
    out.push(EventListener::new_with_options(
        canvas,
        "contextmenu",
        active,
        |e| e.prevent_default(),
    ));
    // A touch's end makes no click: the press was the game's, and a click
    // would land on whatever the press's action put in its place (the
    // play's start prompt after Retry). Only where it may be canceled: a
    // touch that became a drag ends uncancelable and makes no click
    // anyway (Chrome warns of a cancel tried then).
    out.push(EventListener::new_with_options(
        canvas,
        "touchend",
        active,
        |e| {
            if e.cancelable() {
                e.prevent_default();
            }
        },
    ));
    // Safari's pinch.
    out.push(EventListener::new_with_options(
        canvas,
        "gesturestart",
        active,
        |e| e.prevent_default(),
    ));
    {
        let weak = weak.clone();
        let canvas2 = canvas.clone();
        out.push(EventListener::new_with_options(
            canvas,
            "wheel",
            active,
            move |e| {
                let Some(e) = e.dyn_ref::<web_sys::WheelEvent>() else {
                    return;
                };
                // With Ctrl or ⌘ (a trackpad's pinch), the page zooms; the
                // UI leaves such wheels. Never the page's scroll.
                if e.ctrl_key() || e.meta_key() {
                    return;
                }
                e.prevent_default();
                let rect = canvas2.get_bounding_client_rect();
                let mode = match e.delta_mode() {
                    1 => DeltaMode::Line,
                    2 => DeltaMode::Page,
                    _ => DeltaMode::Pixel,
                };
                let delta = wheel_pixels(
                    [e.delta_x() as f32, e.delta_y() as f32],
                    mode,
                    [rect.width() as f32, rect.height() as f32],
                );
                dispatch(
                    &weak,
                    UiEvent::Wheel(WheelEvent {
                        pos: [
                            (num(e, "clientX") - rect.left()) as f32,
                            (num(e, "clientY") - rect.top()) as f32,
                        ],
                        delta,
                        source: ddi_ui::event::WheelSource::of(mode),
                        modifiers: modifiers(e),
                        time: e.time_stamp(),
                    }),
                );
            },
        ));
    }
    for name in ["keydown", "keyup"] {
        let weak = weak.clone();
        out.push(EventListener::new_with_options(
            &window,
            name,
            active,
            move |e| {
                let Some(e) = e.dyn_ref::<web_sys::KeyboardEvent>() else {
                    return;
                };
                let event = UiEvent::Key(KeyEvent {
                    code: e.code(),
                    key: e.key(),
                    down: e.type_() == "keydown",
                    repeat: e.repeat(),
                    modifiers: Modifiers {
                        shift: e.shift_key(),
                        ctrl: e.ctrl_key(),
                        alt: e.alt_key(),
                        meta: e.meta_key(),
                    },
                    // Safari sends the Enter that commits after
                    // `compositionend` with `isComposing` false, key code 229.
                    composing: e.is_composing() || e.key_code() == 229,
                    time: e.time_stamp(),
                });
                if dispatch(&weak, event) {
                    e.prevent_default();
                }
                sync_text(&weak);
                // And once the key's default action has moved the caret
                // (Chrome fires no `selectionchange` on arrows).
                let weak = weak.clone();
                crate::web::next_task(move || sync_text(&weak));
            },
        ));
    }
    {
        let weak = weak.clone();
        let ta = textarea.clone();
        out.push(EventListener::new(
            textarea,
            "compositionstart",
            move |_| {
                if let Some(h) = weak.upgrade()
                    && let Ok(mut h) = h.try_borrow_mut()
                {
                    h.composition = Some(Composition {
                        before: ta.value(),
                        data: String::new(),
                    });
                }
                sync_text(&weak);
            },
        ));
    }
    {
        let weak = weak.clone();
        out.push(EventListener::new(
            textarea,
            "compositionupdate",
            move |e| {
                let data = e
                    .dyn_ref::<web_sys::CompositionEvent>()
                    .and_then(|c| c.data())
                    .unwrap_or_default();
                if let Some(h) = weak.upgrade()
                    && let Ok(mut h) = h.try_borrow_mut()
                    && let Some(c) = &mut h.composition
                {
                    c.data = data;
                }
                sync_text(&weak);
            },
        ));
    }
    {
        let weak = weak.clone();
        out.push(EventListener::new(textarea, "compositionend", move |_| {
            if let Some(h) = weak.upgrade()
                && let Ok(mut h) = h.try_borrow_mut()
            {
                h.composition = None;
            }
            sync_text(&weak);
        }));
    }
    for name in ["input", "select", "keyup", "selectionchange"] {
        let weak = weak.clone();
        out.push(EventListener::new(textarea, name, move |_| {
            sync_text(&weak)
        }));
    }
    {
        // Chrome fires no `selectionchange` on arrows, but this catches the
        // rest (a tap moving the caret).
        let weak = weak.clone();
        out.push(EventListener::new(&doc, "selectionchange", move |_| {
            sync_text(&weak)
        }));
    }
    {
        let weak = weak.clone();
        out.push(EventListener::new(textarea, "blur", move |_| {
            if let Some(h) = weak.upgrade()
                && let Ok(mut h) = h.try_borrow_mut()
            {
                h.composition = None;
            }
            dispatch(&weak, UiEvent::Text(TextEvent::Blurred));
        }));
    }
    {
        let weak = weak.clone();
        let input = files.clone();
        out.push(EventListener::new(files, "change", move |_| {
            let n = input.files().map_or(0, |f| f.length());
            input.set_value("");
            // The picker may answer while the host is busy (Firefox under
            // automation, inside the click): handled after this task.
            let weak = weak.clone();
            wasm_bindgen_futures::spawn_local(async move {
                if let Some(h) = weak.upgrade()
                    && let Ok(mut h) = h.try_borrow_mut()
                {
                    h.files_picked += n;
                    h.dev.borrow_mut().status = format!("{n} file(s) picked");
                    h.ui.broadcast(Message::new("FilesPicked"));
                    publish(&h);
                }
                schedule_weak(&weak);
            });
        }));
    }
    for name in ["blur", "pagehide"] {
        let weak = weak.clone();
        out.push(EventListener::new(&window, name, move |_| {
            dispatch(&weak, UiEvent::Focus(false));
        }));
    }
    {
        let weak = weak.clone();
        out.push(EventListener::new(&window, "focus", move |_| {
            dispatch(&weak, UiEvent::Focus(true));
        }));
    }
    {
        let weak = weak.clone();
        out.push(EventListener::new(&doc, "visibilitychange", move |_| {
            let hidden = document().visibility_state() == web_sys::VisibilityState::Hidden;
            dispatch(&weak, UiEvent::Focus(!hidden));
        }));
    }
    if !host.borrow().embedded {
        let weak = weak.clone();
        // A pop to another route than this host's is a navigation away
        // (Firefox fires `popstate` at once when the hash is set), not
        // the browser's Back out of a dialog.
        let route = host.borrow().route.clone();
        out.push(EventListener::new(&window, "popstate", move |_| {
            if crate::router::current_page() != route {
                return;
            }
            let Some(h) = weak.upgrade() else { return };
            {
                let Ok(mut h) = h.try_borrow_mut() else {
                    return;
                };
                // Back only when the pop leaves a dialog's own entry (the
                // entry reached is below it); Forward into an entry of a
                // dialog already closed goes back again, quietly.
                use ddi_ui::back_stack::Pop;
                let reached = pushed_depth().unwrap_or(0) as usize;
                match h.entries.popped(reached) {
                    Pop::Ours => {
                        // What waited for it: the layers' entries, then a
                        // navigation.
                        h.sync_history();
                        h.navigate_now();
                        return;
                    }
                    Pop::Forward(n) => {
                        if let Some(history) = web_sys::window().and_then(|w| w.history().ok()) {
                            // One `go`, one `popstate`.
                            h.entries.went(history_now());
                            let _ = history.go_with_delta(-(n as i32));
                        }
                        return;
                    }
                    Pop::Nothing => return,
                    Pop::Back => {}
                }
            }
            // The browser's Back: the menu's Back (no gesture).
            for down in [true, false] {
                dispatch(
                    &weak,
                    UiEvent::Menu(MenuEvent {
                        action: ddi_ui::MenuAction::Back,
                        down,
                        source: u32::MAX,
                        gesture: false,
                        time: 0.0,
                    }),
                );
            }
        }));
    }
    let resize_targets: Vec<web_sys::EventTarget> = {
        let mut t: Vec<web_sys::EventTarget> = vec![window.clone().into()];
        if let Some(vv) = window.visual_viewport() {
            t.push(vv.into());
        }
        t
    };
    for target in resize_targets {
        for name in ["resize", "scroll", "orientationchange"] {
            let weak = weak.clone();
            out.push(EventListener::new(&target, name, move |_| {
                if let Some(h) = weak.upgrade() {
                    resize(&h);
                    schedule(&h);
                }
            }));
        }
    }
    out
}

/// Places the canvas over the visible area less the safe-area insets and
/// tells the UI its size.
fn resize(host: &Rc<RefCell<Host>>) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let (x, y, w, h) = match window.visual_viewport() {
        Some(vv) => (vv.offset_left(), vv.offset_top(), vv.width(), vv.height()),
        None => (
            0.0,
            0.0,
            window
                .inner_width()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0),
            window
                .inner_height()
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0),
        ),
    };
    let [t, r, b, l] = safe_insets();
    let Ok(mut host) = host.try_borrow_mut() else {
        return;
    };
    let (x, y, mut w, mut h) = (x + l, y + t, (w - l - r).max(1.0), (h - t - b).max(1.0));
    let ratio = window.device_pixel_ratio() as f32;
    // Embedded: the canvas is where its screen put it.
    if host.embedded {
        let rect = host.canvas.get_bounding_client_rect();
        w = rect.width().max(1.0);
        h = rect.height().max(1.0);
    }
    // The theme's design for this size: the compact one for a small
    // window.
    if let Some(t) = &host.theme {
        let design = theme_screens::design_for(&*t.look, [w as f32, h as f32]);
        host.ui.set_design(design);
    }
    if let Some(frame_el) = &host.frame_el {
        let style = frame_el.style();
        let _ = style.set_property("left", &format!("{x}px"));
        let _ = style.set_property("top", &format!("{y}px"));
        let _ = style.set_property("width", &format!("{w}px"));
        let _ = style.set_property("height", &format!("{h}px"));
    }
    let out = host.ui.handle(UiEvent::Resize {
        size: [w as f32, h as f32],
        ratio,
    });
    host.run(out.requests);
    // The visual viewport may have moved under a caret that did not.
    if host.ui.text_field().is_some()
        && let Some(caret) = host.caret
    {
        host.place_textarea(caret);
    }
}

/// Hands an event to the UI inside the platform's handler; whether it
/// was consumed.
pub(crate) fn dispatch(weak: &Weak<RefCell<Host>>, event: UiEvent) -> bool {
    let Some(rc) = weak.upgrade() else {
        return false;
    };
    let consumed = {
        // Busy: an event the shell's own request caused (the textarea's
        // blur when typing stops), already accounted for.
        let Ok(mut h) = rc.try_borrow_mut() else {
            return false;
        };
        if h.closed {
            return false;
        }
        // Keys and pads hide the mouse pointer (not while a mouse button
        // is held: a drag goes on); the mouse moving shows it.
        if let UiEvent::Pointer(p) = &event
            && p.kind == ddi_ui::PointerKind::Mouse
        {
            h.mouse_held = p.buttons != 0;
        }
        let held = h.mouse_held;
        let hide = match &event {
            UiEvent::Key(k) => (k.down && !held).then_some(true),
            UiEvent::Menu(m) => (m.down && !held).then_some(true),
            UiEvent::Pointer(p) if p.kind == ddi_ui::PointerKind::Mouse => Some(false),
            UiEvent::Wheel(_) => Some(false),
            _ => None,
        };
        match hide {
            Some(true) => screen::hide_until_move(),
            Some(false) => screen::mouse_moved(),
            None => {}
        }
        let out = h.ui.handle(event);
        h.last_consumed = out.consumed;
        h.run(out.requests);
        h.sync_history();
        h.navigate_now();
        publish(&h);
        out.consumed
    };
    schedule(&rc);
    consumed
}

/// The textarea's state, read again.
fn sync_text(weak: &Weak<RefCell<Host>>) {
    let Some(rc) = weak.upgrade() else { return };
    let sync = {
        let Ok(h) = rc.try_borrow() else { return };
        if h.ui.text_field().is_none() {
            return;
        }
        let ta = &h.textarea;
        let value = ta.value();
        let start = ta.selection_start().ok().flatten().unwrap_or(0) as usize;
        let end = ta.selection_end().ok().flatten().unwrap_or(0) as usize;
        let backward = ta.selection_direction().ok().flatten().as_deref() == Some("backward");
        let selection = if backward { [end, start] } else { [start, end] };
        let composition = h
            .composition
            .as_ref()
            .and_then(|c| composition_range(&c.before, &value, &c.data, end));
        TextSync {
            text: value,
            selection,
            composition,
        }
    };
    dispatch(weak, UiEvent::Text(TextEvent::Sync(sync)));
}

/// A gamepad hub's news for the UI of `weak`, as it is: the pads
/// connected, or an edge (the UI resolves it to a menu action, or hands it
/// on to a screen binding controls).
pub(crate) fn pad_news(weak: &Weak<RefCell<Host>>, news: PadNews<'_>) {
    match news {
        PadNews::Pads(pads) => {
            if let Some(rc) = weak.upgrade()
                && let Ok(mut h) = rc.try_borrow_mut()
            {
                h.ui.set_pads(pads.to_vec());
                if let Some(source) = h.pending_source.take() {
                    h.ui.set_source(source);
                }
            }
            schedule_weak(weak);
        }
        PadNews::Edge(edge) => {
            dispatch(weak, UiEvent::Pad(edge.clone()));
        }
    }
}

fn schedule_weak(weak: &Weak<RefCell<Host>>) {
    if let Some(rc) = weak.upgrade() {
        schedule(&rc);
    }
}

/// A frame, if the UI needs one and none is coming (P13).
pub(crate) fn schedule(rc: &Rc<RefCell<Host>>) {
    let Ok(mut h) = rc.try_borrow_mut() else {
        return;
    };
    if h.closed || h.raf.is_some() || h.gfx.is_none() {
        return;
    }
    // The field preview moves, unless motion is reduced (then a still
    // frame, drawn again only when it changes).
    let field = h.field_preview.is_some() && (!h.field_still() || h.field_busy > 0);
    let field =
        field || h.hook_busy || !h.stills_wanted.is_empty() || crate::chooser_stills::pending();
    // While the shell waits for the first screen, frames poll what is
    // still coming (`crate::boot::frame`): a still screen under
    // reduced motion asks for none; and one comes for the held
    // entrances once the shell fades (`Ui::reveal`).
    let reveal = h.ui.holding() && crate::boot::revealed();
    // A `go` of ours on its way: frames go on until its pop has come (or
    // is given up), so what waits for it is looked at again.
    let popping = h.entries.busy();
    if !h.ui.needs_redraw()
        && !h.loading
        && !field
        && !crate::boot::waiting()
        && !reveal
        && !popping
    {
        // Idle: the next frame starts its clock afresh, and a screen's
        // deadline wakes frames (the UI needs one once it is met).
        h.last_ms = None;
        let now = crate::web::clock::PerformanceClock::now_ms() / 1000.0;
        let mut since = h.idle_since;
        let at = h.ui.idle_wake(&mut since, now);
        h.idle_since = since;
        h.wake = at.map(|at| {
            let weak = Rc::downgrade(rc);
            let ms = ((at - now) * 1000.0).ceil().clamp(0.0, f64::from(u32::MAX));
            gloo::timers::callback::Timeout::new(ms as u32, move || {
                if let Some(rc) = weak.upgrade() {
                    if let Ok(mut h) = rc.try_borrow_mut() {
                        h.wake = None;
                    }
                    schedule(&rc);
                }
            })
        });
        if !h.ui.needs_redraw() {
            flush_debug_later(rc, &mut h);
            return;
        }
    }
    h.idle_since = None;
    h.wake = None;
    let weak = Rc::downgrade(rc);
    h.raf = Some(request_animation_frame(move |time_ms| {
        let Some(rc) = weak.upgrade() else { return };
        {
            let Ok(mut h) = rc.try_borrow_mut() else {
                return;
            };
            h.raf = None;
            h.frame(time_ms);
            publish(&h);
        }
        schedule(&rc);
    }));
}

impl Host {
    /// Whether the field preview is a still frame (reduced motion).
    fn field_still(&self) -> bool {
        self.receptor_preview.is_some()
            || self
                .theme
                .as_ref()
                .is_some_and(|t| t.env.reduced_motion.get())
    }

    /// Carries out requests (inside the platform's handler when they come
    /// from an event).
    fn run(&mut self, requests: Vec<UiRequest>) {
        for r in requests {
            self.requests.push_back(match &r {
                UiRequest::ReceptorPreview(p) => {
                    format!("ReceptorPreview({:?})", p.as_ref().map(|p| p.active))
                }
                _ => format!("{r:?}"),
            });
            while self.requests.len() > KEPT_REQUESTS {
                self.requests.pop_front();
            }
            match r {
                UiRequest::StartTextInput {
                    caret,
                    text,
                    selection,
                    hints,
                } => {
                    let ta = self.textarea.clone();
                    ta.set_value(&text);
                    let (a, b) = (selection[0] as u32, selection[1] as u32);
                    let dir = if a > b { "backward" } else { "forward" };
                    let _ = ta.set_selection_range_with_direction(a.min(b), a.max(b), dir);
                    let mode = match hints.mode {
                        InputMode::Text => "text",
                        InputMode::Search => "search",
                        InputMode::Numeric => "numeric",
                        InputMode::Decimal => "decimal",
                        InputMode::Url => "url",
                        InputMode::Email => "email",
                    };
                    let enter = match hints.enter {
                        EnterKey::Enter => "enter",
                        EnterKey::Done => "done",
                        EnterKey::Go => "go",
                        EnterKey::Next => "next",
                        EnterKey::Search => "search",
                        EnterKey::Send => "send",
                    };
                    let _ = ta.set_attribute("inputmode", mode);
                    let _ = ta.set_attribute("enterkeyhint", enter);
                    self.place_textarea(caret);
                    let opts = web_sys::FocusOptions::new();
                    opts.set_prevent_scroll(true);
                    let _ = ta.focus_with_options(&opts);
                }
                UiRequest::StopTextInput => {
                    self.composition = None;
                    let _ = self.textarea.blur();
                }
                UiRequest::SetImeCursorArea(rect) => self.place_textarea(rect),
                UiRequest::SetText { text, selection } => {
                    self.textarea.set_value(&text);
                    let (a, b) = (selection[0] as u32, selection[1] as u32);
                    let _ = self.textarea.set_selection_range(a.min(b), a.max(b));
                }
                UiRequest::PickFiles { folder } => {
                    let _ = if folder {
                        self.files.set_attribute("webkitdirectory", "")
                    } else {
                        self.files.remove_attribute("webkitdirectory")
                    };
                    self.files.click();
                }
                UiRequest::OpenUrl(url) => {
                    if let Some(w) = web_sys::window() {
                        let _ = w.open_with_url_and_target_and_features(&url, "_blank", "noopener");
                    }
                }
                // After our own entries' pops (`navigate_now`).
                UiRequest::Navigate(route) => {
                    if let Some(theme) = &self.theme {
                        crate::router::save_view(
                            self.ui.page_focused(),
                            Some(&theme.env.state.borrow()),
                            self.entries.busy(),
                            true,
                            &self.route,
                        );
                    }
                    if matches!(crate::router::Route::current(), crate::router::Route::Songs) {
                        crate::select_preview::close();
                    }
                    BARS_CARRIED.with(|c| c.set(self.ui.bars_kept()));
                    self.navigate_after_pops = Some(route);
                }
                UiRequest::Back => {
                    // As before a navigation: a change held back since the
                    // last write is what the browser's Forward comes back
                    // to. (The browser's own Back is heard of only once
                    // the history stands on another entry: what was held
                    // then is lost.)
                    self.save_view(true);
                    BARS_CARRIED.with(|c| c.set(self.ui.bars_kept()));
                    if matches!(crate::router::Route::current(), crate::router::Route::Songs) {
                        crate::select_preview::close();
                    }
                    self.navigate_after_pops = Some("back".into());
                }
                UiRequest::Quit => {}
                // A newer game for a room whose authority is ahead.
                UiRequest::Reload => {
                    if let Some(w) = web_sys::window() {
                        let _ = w.location().reload();
                    }
                }
                UiRequest::StartAudio => self.beep(),
                UiRequest::Announce(line) => crate::announcers::announce(line),
                UiRequest::SetCursor(c) => {
                    let css = match c {
                        Cursor::Hidden => "none",
                        Cursor::Default => "default",
                        Cursor::Pointer => "pointer",
                        Cursor::Text => "text",
                        Cursor::Grab => "grab",
                        Cursor::Grabbing => "grabbing",
                    };
                    self.cursor = css;
                    screen::set_shape(css);
                }
                UiRequest::CopyText(text, number) => copy_text(text, number),
                // The textarea pastes by itself.
                UiRequest::Paste => {}
                // Where the options screen shows the field (the preview
                // is drawn by the play's renderer: kept for it and the
                // debug state).
                UiRequest::FieldPreview(rect) => {
                    self.field_preview = rect;
                    self.receptor_preview = None;
                }
                UiRequest::Stills(wanted) => self.stills_wanted.push(wanted),
                UiRequest::ReceptorPreview(picture) => {
                    self.field_preview = picture.as_ref().map(|p| [0.0, 0.0, p.size[0], p.size[1]]);
                    if self.receptor_preview != picture {
                        self.field_busy = 2;
                    }
                    self.receptor_preview = picture;
                }
            }
        }
    }

    /// Plays a short tone: the context is made (or resumed) here, inside
    /// the gesture, with no `await` before it (`AGENTS.md`).
    fn beep(&mut self) {
        if self.audio.is_none() {
            match WebAudio::new() {
                Ok(a) => self.audio = Some(a),
                Err(e) => {
                    self.dev.borrow_mut().status = e;
                    return;
                }
            }
        }
        let Some(audio) = self.audio.as_mut() else {
            return;
        };
        audio.resume_now();
        if self.beep.is_none() {
            let ctx = audio.context();
            let rate = ctx.sample_rate();
            // 0.2 s of 880 Hz: 5 ms in, then fading out, peaking at −14 dBFS.
            let n = (rate * 0.2) as u32;
            if let Ok(buf) = ctx.create_buffer(1, n, rate) {
                let samples: Vec<f32> = (0..n)
                    .map(|i| {
                        let t = i as f32 / rate;
                        let envelope = (t / 0.005).min(1.0) * (-t * 18.0).exp();
                        (t * 880.0 * std::f32::consts::TAU).sin() * 0.2 * envelope
                    })
                    .collect();
                let _ = buf.copy_to_channel(&samples, 0);
                self.beep = Some(buf);
            }
        }
        // Straight to the output, at a modest level: a click of a tone.
        let ctx = audio.context();
        if let Some(buf) = &self.beep
            && let Ok(source) = ctx.create_buffer_source()
        {
            source.set_buffer(Some(buf));
            let scheduled: &web_sys::AudioScheduledSourceNode = source.as_ref();
            if source.connect_with_audio_node(&ctx.destination()).is_ok()
                && scheduled.start().is_ok()
            {
                self.sounds += 1;
            }
        }
    }

    /// The textarea at the caret (CSS pixels of the canvas's frame).
    fn place_textarea(&mut self, [x, y, w, h]: [f32; 4]) {
        self.caret = Some([x, y, w, h]);
        let rect = self.canvas.get_bounding_client_rect();
        let style = self.textarea.style();
        let _ = style.set_property("left", &format!("{}px", rect.left() + f64::from(x)));
        let _ = style.set_property("top", &format!("{}px", rect.top() + f64::from(y)));
        let _ = style.set_property("width", &format!("{}px", w.max(2.0)));
        let _ = style.set_property("height", &format!("{}px", h.max(16.0)));
    }

    /// The navigation asked for, once no pop of ours is under way: out of
    /// the handler that asked (setting the hash fires `popstate` at once
    /// in Firefox, into this host's listener).
    fn navigate_now(&mut self) {
        if self.entries.busy() {
            return;
        }
        if let Some(route) = self.navigate_after_pops.take() {
            let as_it_goes = self.as_it_goes.take();
            crate::web::next_task(move || {
                if let Some(f) = as_it_goes {
                    f(true);
                }
                if route == "back" {
                    crate::router::back();
                } else {
                    crate::router::navigate(&route);
                }
            });
        }
    }

    /// The page's view kept in the history's entry
    /// ([`crate::router::save_view`]; `must`, at once). The focus is the
    /// page's own screen's, never its dialog's: a dialog's entry is a
    /// copy of its page's, and a page made on either looks for the name
    /// among its own (the start menu, `crate::router::saved_focus`).
    fn save_view(&self, must: bool) {
        if let Some(theme) = &self.theme {
            crate::router::save_view(
                self.ui.page_focused(),
                Some(&theme.env.state.borrow()),
                self.entries.busy(),
                must,
                &self.route,
            );
        }
    }

    /// A history entry for each layer over the first, so Back closes it;
    /// entries of layers closed otherwise go back quietly.
    fn sync_history(&mut self) {
        // Embedded: history is the route's.
        if self.embedded {
            return;
        }
        let Some(history) = web_sys::window().and_then(|w| w.history().ok()) else {
            return;
        };
        let now = history_now();
        // A `go` of ours whose pop never came (its traversal dropped by
        // something else): nothing waits on it forever. The entries are
        // read again from where the history is.
        if self.entries.overdue(now) {
            ddi_log::warn!(target: "ddi::ui", "a history pop of ours never came: the history read again");
            self.entries.lost(pushed_depth().unwrap_or(0) as usize);
        }
        // Screens and dialogs shown (`ddi_ui::back_stack`): nothing while
        // a `go` of ours is on its way (an entry pushed before its pop
        // makes Firefox drop the `go` and Chrome the entry). A screen
        // that asks before it is left (a room whose leaving costs
        // something, `Screen::guards_leaving`) has one entry more, over
        // the route's own: the browser's Back then pops that one and
        // reaches the screen as the menu's Back (which asks and stays)
        // instead of navigating away; the entry is pushed again with the
        // question's.
        // And a screen's steps of its own over its route (Settings'
        // section over its home): an entry each, the browser's Back
        // reaching the screen as the menu's.
        let depth = ddi_ui::back_stack::depth(&self.ui.layers())
            + usize::from(self.ui.guards_leaving())
            + self.ui.back_steps();
        let step = self.entries.sync(depth, now);
        // The view held back written into the entry being left first.
        if !step.push.is_empty() {
            self.save_view(true);
        }
        for mark in step.push {
            let marker = crate::router::history_state();
            let _ =
                js_sys::Reflect::set(&marker, &HISTORY_MARK.into(), &JsValue::from(mark as f64));
            let _ = history.push_state(&marker, "");
            crate::router::history_changed();
        }
        if let Some(n) = step.back {
            // One `go`, one `popstate`, however far.
            let _ = history.go_with_delta(-(n as i32));
        }
    }

    fn frame(&mut self, time_ms: f64) {
        let began = web_sys::window()
            .and_then(|w| w.performance())
            .map_or(0.0, |p| p.now());
        let _ = ddi_shell::stills::take_ahead_step();
        self.draw_frame(time_ms);
        let ms = web_sys::window()
            .and_then(|w| w.performance())
            .map_or(0.0, |p| p.now())
            - began;
        crate::chooser_stills::frame_took(ms / 1000.0);
        let slow = ms > SLOW_FRAME_MS;
        self.over[0] += u64::from(slow);
        if let Some(what) = ddi_shell::stills::take_ahead_step() {
            self.over[1] += 1;
            self.over[2] += u64::from(slow);
            let i = self.ahead_took.iter().position(|e| e.0 == what).unwrap_or_else(|| {
                self.ahead_took.push((what, 0, 0, 0.0));
                self.ahead_took.len() - 1
            });
            let e = &mut self.ahead_took[i];
            e.1 += 1;
            e.2 += u64::from(slow);
            e.3 = e.3.max(ms);
        }
        self.cpu_ms = ms;
        self.worst_ms = self.worst_ms.max(ms);
        self.total_ms += ms;
    }

    fn draw_frame(&mut self, time_ms: f64) {
        // The browser's own question before the tab closes, exactly while
        // leaving a room costs something.
        crate::room::sync_unload_guard();
        let Some(gfx) = self.gfx.clone() else {
            return;
        };
        if gfx.is_lost() || !(self.embedded || self.attachment.as_ref().is_some_and(|a| a.holds()))
        {
            return;
        }
        let dt = match self.last_ms {
            Some(last) => ((time_ms - last) / 1000.0).clamp(0.0, 0.25) as f32,
            None => 1.0 / 60.0,
        };
        self.last_ms = Some(time_ms);
        // The wall clock, seconds since the epoch: the page's time origin
        // plus the frame's timestamp, what the page's loader runs its art
        // on (site/boot-art.js), and a reload does not start the art
        // over from the same state.
        let origin = web_sys::window()
            .and_then(|w| w.performance())
            .map_or(0.0, |p| p.time_origin());
        self.ui.set_clock((origin + time_ms) / 1000.0);
        // The rooms' steady clock (round P1b): what they are made and a
        // live play reads them on (`crate::room::now_ms`), never backwards
        // whatever the device's wall clock does.
        self.ui.set_wall_ms(crate::room::now_ms());
        self.ui.update(dt);
        // What the first screens need, loaded under the shell from the
        // first frame on (`preload`); the loader's bar runs its last
        // stretch on it and the loader fades once the screen is at rest
        // with it all in, so the menu shows whole under it, its rain
        // where the loader's stood.
        if let Some(theme) = &self.theme {
            crate::preload::start(theme.env(), self.ui.viewport().screen, &gfx, !self.embedded);
        }
        if crate::boot::waiting() {
            crate::boot::frame(self.ui.settled());
        }
        if crate::boot::revealed() {
            self.ui.reveal();
            // Its entrance played out: a play's skin may load now.
            if self.ui.settled() {
                crate::boot::entrance_done();
            }
        }
        if !self.embedded {
            self.save_view(false);
        }
        let frame_requests = self.ui.take_requests();
        self.run(frame_requests);
        // The stills asked for this frame that are kept already given the
        // painter before the frame is laid out, the screens updated again
        // (no time passed) to show them: a screen shows what is kept on
        // the first frame it is drawn (round PL follow-up).
        if crate::chooser_stills::give_kept(&gfx, &self.stills_wanted) {
            self.ui.update(0.0);
            let r = self.ui.take_requests();
            self.run(r);
        }
        self.sync_history();
        self.navigate_now();

        let canvas = &self.canvas;
        let vp = *self.ui.viewport();
        let (w, h) = (
            vp.physical[0].round().max(1.0) as u32,
            vp.physical[1].round().max(1.0) as u32,
        );
        if canvas.width() != w || canvas.height() != h {
            canvas.set_width(w);
            canvas.set_height(h);
        }
        gfx.set_mode(SurfaceMode::Plain);
        gfx.resize(w, h);
        screen::prepare_textures(&gfx);
        let Some(format) = gfx.menu_format() else {
            return;
        };
        let scale = vp.scale;
        let ui = &mut self.ui;
        let list = &mut self.list;
        let prepared = screen::with_painter(&gfx, |p| {
            ddi_shell::ui_list(ui, p, list);
            p.stats().textures
        });
        let Some(stats) = prepared else {
            return;
        };
        self.loading = stats.loading > 0;
        self.texture_stats = Some(stats);
        let draw_requests = self.ui.take_requests();
        self.run(draw_requests);
        let Some(surface) = gfx.frame() else {
            return;
        };
        let view = surface.texture.create_view(&wgpu::TextureViewDescriptor {
            format: Some(format),
            ..Default::default()
        });
        let mut encoder = gfx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("ui-dev"),
            });
        // The chart song select shows: its prompt's diagram's skin
        // readied ahead on the app's preview ([`warm_cell`]).
        let warm = self.warm.borrow_mut().take();
        if let Some(c) = warm {
            let mut slot = self.field.borrow_mut();
            if slot.as_ref().is_none_or(|f| !f.on(&gfx)) {
                *slot = Some(crate::field_preview::FieldPreviewHost::new(&gfx));
            }
            if let Some(f) = slot.as_mut() {
                f.warm(&gfx, &Rc::downgrade(&self.field), &c);
            }
        }
        // Options' field preview: its frame first, then the 2D pass that
        // shows it.
        if let Some([_, _, pw, ph]) = self.field_preview {
            let size = [pw.round().max(1.0) as u32, ph.round().max(1.0) as u32];
            let mut slot = self.field.borrow_mut();
            let mut fresh = false;
            if let Some(s) = self.field_settings.borrow_mut().take() {
                self.field_last = Some(s);
                fresh = true;
            }
            if slot.as_ref().is_none_or(|f| !f.on(&gfx)) {
                *slot = Some(crate::field_preview::FieldPreviewHost::new(&gfx));
                fresh = true;
            }
            let still = self.field_still();
            if fresh || size != self.field_size {
                // A change: draw it (and the skin it may load).
                self.field_busy = 30;
                self.field_size = size;
            }
            if let Some(f) = slot.as_mut() {
                if let Some(picture) = &self.receptor_preview {
                    f.set_receptors(picture);
                } else {
                    match &self.field_last {
                        Some(s) if fresh => f.set_settings(s),
                        Some(_) => {}
                        None => f.poll_settings(time_ms),
                    }
                }
                if still && self.receptor_preview.is_none() {
                    f.seek(FIELD_STILL_MS / 1000.0);
                }
                f.draw(
                    &gfx,
                    &mut encoder,
                    size,
                    if still { FIELD_STILL_MS } else { time_ms },
                    &Rc::downgrade(&self.field),
                );
                if let Some(picture) = &self.receptor_preview {
                    picture.ready.set(f.ready());
                }
                if f.status.contains("loading") {
                    self.field_busy = self.field_busy.max(2);
                }
            }
            self.field_busy = self.field_busy.saturating_sub(1);
        } else if let Some(f) = self.field.borrow_mut().as_mut()
            && f.on(&gfx)
        {
            f.release(&gfx);
        }
        // Settings' pictures drawn ahead (round PL, round PA2): never
        // under the loader, during gameplay (the play's prompt, its
        // loading and countdown, the play, a watched stage: the play's
        // route's screens say so, `ddi_ui::Ahead::Play`, and the skin
        // drawing ahead readied is let go), on the play's route only in
        // its own screens (its results, once their grade has landed) and
        // never in the announcer studio's scene, with a room's stage due
        // or the page hidden.
        if let Some(env) = self.theme.as_ref().map(|t| t.env().clone()) {
            let hidden = web_sys::window()
                .and_then(|w| w.document())
                .is_some_and(|d| d.hidden());
            let (play_route, scene) = match crate::router::Route::current() {
                crate::router::Route::Play(p) => (true, p.scene.is_some()),
                _ => (false, false),
            };
            let gates = (!play_route || self.embedded)
                && !hidden
                && crate::boot::revealed()
                && !crate::chooser_stills::room_due();
            crate::chooser_stills::follow_ahead(&gfx, &mut self.ui, &env, gates, scene);
        }
        // A chooser's stills, one a frame, before the 2D pass shows them.
        crate::chooser_stills::frame(&gfx, &mut encoder, &mut self.stills_wanted, self.ui.viewport().scale);
        if let Some(hook) = self.frame_hook.as_mut() {
            self.hook_busy = hook(&gfx, &mut encoder, &self.ui, time_ms);
        }
        let list = &self.list;
        let after = screen::with_painter(&gfx, |p| {
            p.draw(
                &gfx.device,
                &gfx.queue,
                &mut encoder,
                &view,
                [w, h],
                scale,
                Some(wgpu::Color {
                    r: 12.0 / 255.0,
                    g: 12.0 / 255.0,
                    b: 18.0 / 255.0,
                    a: 1.0,
                }),
                list,
                &mut |_slot, _encoder| {},
            );
            p.stats().textures
        });
        gfx.queue.submit(Some(encoder.finish()));
        gfx.queue.present(surface);
        screen::after_submit();
        self.frames += 1;
        // The draw asks for the images it lacks: frames go on until they
        // are in (a first display, a new device, a new size).
        if let Some(stats) = after {
            self.loading = stats.loading > 0;
            self.texture_stats = Some(stats);
        }
    }
}

/// The key of the history entries pushed for dialogs.
const HISTORY_MARK: &str = "ddiUiDepth";

/// The clock the history's pops are waited for on, seconds
/// (`ddi_ui::back_stack::Entries`).
fn history_now() -> f64 {
    web_sys::window()
        .and_then(|w| w.performance())
        .map_or(0.0, |p| p.now() / 1000.0)
}

/// The depth marked on the current history entry, if it is one pushed for
/// a dialog ([`Host::sync_history`]).
fn pushed_depth() -> Option<u32> {
    let state = web_sys::window()?.history().ok()?.state().ok()?;
    let n = js_sys::Reflect::get(&state, &HISTORY_MARK.into())
        .ok()?
        .as_f64()?;
    (n >= 1.0).then_some(n as u32)
}

/// How often the debug state is published where nothing reads it as it
/// changes (ms): a person's console sees it this stale at most.
const DEBUG_PERIOD_MS: f64 = 1000.0;

/// Publishes `__DDI_DEBUG.ui` where it is due: every frame and after every
/// event where a test drives the page (`crate::web::automated`) or on the
/// developer screen, else at most once a [`DEBUG_PERIOD_MS`] and at once
/// whenever a screen or dialog comes or goes; a change missed meanwhile
/// is published once the period is over ([`schedule`]'s flush).
pub(crate) fn publish(h: &Host) {
    let now = crate::web::clock::PerformanceClock::now_ms();
    if !crate::web::automated() && h.theme.is_some() {
        let layers = h.ui.layers();
        let same = {
            let kept = h.debug_layers.borrow();
            let kept = kept.iter().map(String::as_str);
            layers.iter().map(|l| l.name.as_str()).eq(kept)
        };
        if same && now - h.debug_at.get() < DEBUG_PERIOD_MS {
            h.debug_stale.set(true);
            return;
        }
        if !same {
            *h.debug_layers.borrow_mut() = layers.into_iter().map(|l| l.name).collect();
        }
    }
    h.debug_at.set(now);
    h.debug_stale.set(false);
    publish_now(h);
}

/// A change [`publish`] held back, published once its period is over:
/// where frames stop, nothing else would.
fn flush_debug_later(rc: &Rc<RefCell<Host>>, h: &mut Host) {
    if !h.debug_stale.get() || h.debug_flush.is_some() {
        return;
    }
    let now = crate::web::clock::PerformanceClock::now_ms();
    let ms = (DEBUG_PERIOD_MS - (now - h.debug_at.get())).clamp(0.0, DEBUG_PERIOD_MS);
    let weak = Rc::downgrade(rc);
    h.debug_flush = Some(gloo::timers::callback::Timeout::new(
        ms.ceil() as u32 + 1,
        move || {
            if let Some(rc) = weak.upgrade()
                && let Ok(mut h) = rc.try_borrow_mut()
            {
                h.debug_flush = None;
                if h.debug_stale.get() {
                    publish(&h);
                }
            }
        },
    ));
}

fn publish_now(h: &Host) {
    let Some(window) = web_sys::window() else {
        return;
    };
    let set = |o: &js_sys::Object, k: &str, v: JsValue| {
        let _ = js_sys::Reflect::set(o, &k.into(), &v);
    };
    // Embedded: added to the page's own debug state (the play's).
    let page = js_sys::Reflect::get(&window, &"__DDI_DEBUG".into())
        .ok()
        .filter(|v| v.is_object())
        .map(js_sys::Object::from);
    let obj = match (h.embedded, page) {
        (true, Some(page)) => page,
        _ => js_sys::Object::new(),
    };
    if !h.embedded {
        set(&obj, "frames", (h.frames as f64).into());
        if let Some(gfx) = &h.gfx {
            set(&obj, "backend", gfx.backend_name().into());
        }
    }
    let ui = js_sys::Object::new();
    let layers = js_sys::Array::new();
    for l in h.ui.layers() {
        let o = js_sys::Object::new();
        set(&o, "name", l.name.into());
        set(&o, "phase", l.phase.into());
        set(&o, "overlay", l.overlay.into());
        set(&o, "modal", l.modal.into());
        set(&o, "focused", l.focused.map_or(JsValue::NULL, |f| f.into()));
        layers.push(&o);
    }
    set(&ui, "layers", layers.into());
    set(
        &ui,
        "focused",
        h.ui.focused().map_or(JsValue::NULL, |f| f.into()),
    );
    set(&ui, "ring", h.ui.focus_ring_shown().into());
    // The pointer as it shows (round PX-J: a chooser's tile previews its
    // own): the page's CSS cursor, the style and size drawn or asked for,
    // whether the theme draws it, and in which form.
    let pointer = js_sys::Object::new();
    set(&pointer, "css", h.cursor.into());
    if let Some((style, size)) = h.ui.pointer_shown() {
        set(&pointer, "style", format!("{style:?}").into());
        set(&pointer, "size", f64::from(size).into());
    }
    set(&pointer, "drawn", h.ui.pointer_drawn().into());
    // Its form over what can be pressed (round PX-L).
    set(&pointer, "pressable", h.ui.pointer_pressable().into());
    set(&ui, "pointer", pointer.into());
    if let Some((name, field)) = h.ui.text_field() {
        let t = js_sys::Object::new();
        set(&t, "name", name.into());
        set(&t, "text", field.text().into());
        let [a, b] = field.selection_utf16();
        set(
            &t,
            "selection",
            js_sys::Array::of2(&(a as f64).into(), &(b as f64).into()).into(),
        );
        set(&t, "composing", field.is_composing().into());
        let d = field.display();
        if let Some(p) = d.preedit {
            set(&t, "preedit", d.text[p].into());
        }
        set(&ui, "text", t.into());
    } else {
        set(&ui, "text", JsValue::NULL);
    }
    let requests = js_sys::Array::new();
    for r in &h.requests {
        requests.push(&r.as_str().into());
    }
    set(&ui, "requests", requests.into());
    set(&ui, "frames", (h.frames as f64).into());
    set(
        &ui,
        "chromeFocus",
        h.ui.chrome_focused().map_or(JsValue::NULL, |s| s.into()),
    );
    set(
        &ui,
        "fieldPreview",
        h.field_preview.map_or(JsValue::NULL, |r| {
            let a = js_sys::Array::new();
            for v in r {
                a.push(&v.into());
            }
            a.into()
        }),
    );
    // What draws it: `{frames, status, skin, layout, demoTime, texture}`.
    {
        let f = js_sys::Object::new();
        if let Ok(slot) = h.field.try_borrow()
            && let Some(fp) = slot.as_ref()
        {
            let p = fp.preview();
            set(&f, "frames", (p.frames() as f64).into());
            set(&f, "status", fp.status.as_str().into());
            set(
                &f,
                "skin",
                p.noteskin()
                    .map_or(JsValue::NULL, |s| s.name.as_str().into()),
            );
            // The values its Lua reads for the skin's parameters.
            set(
                &f,
                "params",
                p.noteskin()
                    .map_or(JsValue::NULL, |s| crate::web::json(&s.parameters())),
            );
            set(&f, "layout", p.options().layout.as_str().into());
            set(&f, "demoTime", p.demo_time().into());
            set(&f, "textShaped", (p.text_shaped() as f64).into());
            // Skin loads finished and given up (stepping through skins).
            let (done, given_up) = crate::noteskins::loads();
            set(&f, "loads", (done as f64).into());
            set(&f, "loadsGivenUp", (given_up as f64).into());
            set(&f, "wants", fp.debug_wants().as_str().into());
            if let Some(t) = p.texture() {
                let a = js_sys::Array::new();
                a.push(&f64::from(t.width()).into());
                a.push(&f64::from(t.height()).into());
                set(&f, "texture", a.into());
            }
        }
        set(&ui, "fieldPreviewDrawn", f.into());
    }
    // The Settings scenes' dancing hands (round PX-C): `[{ready,
    // spentMs, mostMs, failure}]`, a loop each.
    {
        let a = js_sys::Array::new();
        for (ready, spent, most, failure) in crate::chooser_stills::hands() {
            let o = js_sys::Object::new();
            set(&o, "ready", ready.into());
            set(&o, "spentMs", (spent * 1000.0).into());
            set(&o, "mostMs", (most * 1000.0).into());
            set(&o, "failure", failure.map_or(JsValue::NULL, |f| f.as_str().into()));
            a.push(&o);
        }
        set(&ui, "sceneHands", a.into());
    }
    // Settings' stills kept (round PL): `{kept, bytes, sources}`, the
    // sources the painter holds one of them for.
    {
        let (kept, bytes, sources) = crate::chooser_stills::held();
        let o = js_sys::Object::new();
        set(&o, "kept", (kept as u32).into());
        set(&o, "bytes", (bytes as f64).into());
        set(&o, "sources", (sources as u32).into());
        // Drawn ahead (round PL): how many so far this session, how many
        // left on the list, whether it is open now, memory tight here.
        let (left, open, [gates, screens, off]) = crate::chooser_stills::ahead();
        set(&o, "aheadGates", gates.into());
        set(&o, "aheadScreens", screens.into());
        set(&o, "aheadOff", off.into());
        set(&o, "drawnAhead", (ddi_shell::stills::drawn_ahead() as f64).into());
        set(&o, "aheadLeft", (left as u32).into());
        set(&o, "aheadOpen", open.into());
        set(&o, "small", crate::chooser_stills::small().into());
        // Frames over 20 ms of work: all, then those that drew ahead and
        // how many of them were over.
        set(&o, "over20", (h.over[0] as f64).into());
        set(&o, "aheadFrames", (h.over[1] as f64).into());
        set(&o, "aheadOver20", (h.over[2] as f64).into());
        // Those frames by what their step did: `{what: [frames, over
        // 20 ms, longest ms]}`.
        let took = js_sys::Object::new();
        for &(what, steps, over, most) in &h.ahead_took {
            let a = js_sys::Array::new();
            a.push(&(steps as f64).into());
            a.push(&(over as f64).into());
            a.push(&most.round().into());
            set(&took, what, a.into());
        }
        set(&o, "took", took.into());
        // Their skins' loads' turns between the frames (round VF):
        // `[turns, over 50 ms, longest ms, all ms]`.
        let (n, over, most, all) = crate::noteskins::turns_took();
        let a = js_sys::Array::new();
        a.push(&f64::from(n).into());
        a.push(&f64::from(over).into());
        a.push(&most.round().into());
        a.push(&all.round().into());
        set(&o, "skinLoad", a.into());
        set(&ui, "stills", o.into());
    }
    // The skins' textures held on the device, one copy a skin
    // (`ddi_render::skin_store`): `{skins, users, bytes, shared, adopted}`.
    {
        let st = ddi_render::skin_store::stats_all();
        let o = js_sys::Object::new();
        set(&o, "skins", (st.skins as u32).into());
        set(&o, "users", (st.users as u32).into());
        set(&o, "bytes", (st.bytes as f64).into());
        set(&o, "shared", (st.shared as f64).into());
        set(&o, "adopted", (st.adopted as f64).into());
        set(&ui, "skinTextures", o.into());
    }
    // Settings' pictures' emotes (round EM): what they show, whom they
    // asked, the requests and bytes, what is kept.
    if let Ok(v) = js_sys::JSON::parse(&ddi_shell::picture_emotes::report().to_string()) {
        set(&ui, "pictureEmotes", v);
    }
    set(&ui, "sounds", (h.sounds as f64).into());
    set(
        &ui,
        "audio",
        h.audio.as_ref().map_or(JsValue::NULL, |a| {
            format!("{:?}", a.context().state()).into()
        }),
    );
    set(&ui, "files", (h.files_picked as f64).into());
    set(&ui, "consumed", h.last_consumed.into());
    set(&ui, "needsRedraw", h.ui.needs_redraw().into());
    // The history's entries for the layers, and whether a `go` of ours is
    // still on its way (a navigation waits for it).
    set(&ui, "historyDepth", (h.entries.depth() as f64).into());
    set(&ui, "historyBusy", h.entries.busy().into());
    // Leaving the screen asks first (a history entry keeps the browser's
    // Back on it), and whether `beforeunload` is registered for it.
    set(&ui, "leaveGuard", h.ui.guards_leaving().into());
    set(&ui, "unloadGuard", crate::room::unload_guarded().into());
    // The online room kept for the session, wherever the page is (a page
    // over it runs it: Options, Calibrate).
    set(&ui, "keptRoom", crate::room::kept_debug());
    set(&ui, "padGesture", (!is_webkit()).into());
    {
        let d = h.dev.borrow();
        set(&ui, "status", d.status.as_str().into());
        set(&ui, "count", d.count.into());
        set(&ui, "beeps", d.beeps.into());
        set(&ui, "refused", d.refused.into());
        set(&ui, "field", d.field.as_str().into());
        let sub = js_sys::Array::new();
        for s in &d.submitted {
            sub.push(&s.as_str().into());
        }
        set(&ui, "submitted", sub.into());
        set(&ui, "strip", d.strip.into());
        set(&ui, "velocity", d.velocity.into());
        set(&ui, "songs", (d.songs.len() as f64).into());
    }
    // Where the named actors are on view, CSS pixels `[x, y, w, h]` in
    // the window.
    let rects = js_sys::Object::new();
    let vp = h.ui.viewport();
    let origin = h.canvas.get_bounding_client_rect();
    let names: &[&str] = if h.theme.is_some() {
        THEME_NAMED
    } else {
        &NAMED
    };
    let mut names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
    // The announcer studio's frame around a scene (`screens::stage`).
    names.extend(
        [
            "Stage.Back",
            "Stage.Caption",
            "Stage.Progress",
            "Stage.Subtitle",
        ]
        .map(String::from),
    );
    // Options: its rows and what they hold, its sections; a page's items;
    // the notices' buttons.
    if let Some(t) = &h.theme {
        let st = t.env.state.borrow();
        names.extend(st.page_items.iter().cloned());
        // The multiplayer room's controls, under its dialogs too.
        if let Some(room) = &st.room {
            names.extend(room.items.iter().cloned());
        }
        names.extend(
            [
                "More",
                "PreviousPage",
                "NextPage",
                "Capture",
                "Number0",
                "Number1",
                "Units",
                "Step",
                "Type",
                "Reset",
                "Remove",
                "Tap",
                "Apply",
                "ApplyOffset",
            ]
            .into_iter()
            .map(str::to_string),
        );
        names.push("AppNotice".into());
        // The plays list's rows (by their place in the list).
        names.extend((0..st.plays.len()).map(|i| format!("Row{i}")));
        names.push("ClearSearch".into());
        // Song select's heart for the song shown.
        names.push("Favorite".into());
        // Song select's skill radar (a rated chart, Skill radar On), the
        // line in its place where the chart has none, and the chart
        // buttons above it (a room's and a phone's too).
        names.extend(["Radar", "RadarNote"].map(str::to_string));
        names.extend((1..8).filter(|k| *k != 2).map(|k| format!("Chart{k}")));
        // Song select's quick volume and its slider.
        names.extend(["Volume", "Volume.Popup"].map(str::to_string));
        if st.screen == "start" {
            names.extend(st.page_items.iter().cloned());
            names.push("Multiplayer".into());
        } else if st.screen == "prompt" {
            // The start prompt's buttons, by name (`Start`, `Device.defaults`),
            // its play options' rows (`Opt.<id>`, their `.Down` and `.Up`)
            // and `SaveOptions`.
            names.extend(st.page_items.iter().cloned());
            names.push("Card".into());
            names.push("SaveOptions".into());
            names.push("Receptors0".into());
            names.push("OptionsHeading".into());
            names.push("TimingHint0".into());
            names.push("Calibrate".into());
            if let Some(p) = &st.prompt {
                names.extend((0..p.bindings.len()).map(|i| format!("BindingKey{i}")));
                for o in &p.options {
                    let id = o.split('=').next().unwrap_or_default();
                    for part in ["", ".Down", ".Up"] {
                        names.push(format!("Opt.{id}{part}"));
                    }
                }
            }
            // A room's stage with attacks: the attack policy's row; an
            // open-ended match's Last song; under Adaptive the player's own
            // chart (round OC).
            for row in ["targeting", "last", "chart"] {
                for part in ["", ".Down", ".Up", ".Value", ".Label"] {
                    names.push(format!("Opt.room.{row}{part}"));
                }
            }
        } else if st.screen == "editor" {
            // The chart editor's buttons, field and dialogs (a list's
            // `Item.<id>` in `page_items`).
            names.extend(
                [
                    "Button.Menu",
                    "Button.Save",
                    "Button.Play",
                    "FieldLayer",
                    "Cursor",
                    "OverviewPlate",
                    "AudioColumn",
                    "AudioPicture",
                    "Button.Audio",
                    "Panel.Sounds",
                    "Panel.Tap",
                    "Value",
                    "Ok",
                    "Cancel",
                    "Confirm",
                ]
                .map(String::from),
            );
            names.extend(st.page_items.iter().cloned());
        } else if st.screen == "history" {
            // The play history's list, switches and the chosen play's
            // actions (round HS).
            names.extend(
                [
                    "List",
                    "Search",
                    "Filter.Rules",
                    "Filter.Bests",
                    "Filter.Quits",
                    "Results",
                    "Watch",
                    "GoTo",
                    "Play",
                    "Remove",
                    "Back",
                    "Link.Back",
                ]
                .map(String::from),
            );
        } else if !st.page_items.is_empty() {
            names.extend(["Column".to_string(), "Back".into()]);
            names.extend((0..st.page_items.len()).map(|i| format!("Item{i}")));
        }
        if st.screen == "options" {
            names.extend(
                [
                    "Back",
                    "RowsClip",
                    "Description",
                    // The Preview (round ST2): its link or button, and its
                    // pane's parts while it is open.
                    "Link.Preview",
                    "PreviewPane.Panel",
                    "PreviewPane.Down",
                    "PreviewPane.Up",
                    "PreviewPane.Close",
                    "Preview.Field",
                ]
                .map(String::from),
            );
            // Upright, the bands' lines (round ST2).
            names.extend((0..24).map(|i| format!("Fold{i}")));
            // The tree's twelve sections and those a shell adds.
            names.extend((0..16).map(|i| format!("Section{i}")));
            // A chooser's tiles and its Close, while it is up.
            if let Some(c) = &st.chooser {
                names.push("Close".into());
                names.push("Panel".into());
                names.extend((0..c.tiles.len()).map(|i| format!("Tile{i}")));
            }
            // A dial's track and its stops (round ST4).
            if st.dial.is_some() {
                names.extend(["Track", "TrackLine", "Knob", "DialPicture"].map(String::from));
                names.extend((0..24).map(|i| format!("Stop{i}")));
            }
            for i in 0..st.option_rows.len() {
                names.push(format!("Option{i}"));
                names.push(format!("Option{i}.Down"));
                names.push(format!("Option{i}.Up"));
                names.push(format!("Option{i}.Track"));
                for part in ["Button"] {
                    for j in 0.. {
                        let n = format!("Option{i}.{part}{j}");
                        if h.ui.bounds(&n).is_none() {
                            break;
                        }
                        names.push(n);
                    }
                }
            }
        }
    }
    // Only what is on view: shown, and cut by the clips around it (a
    // row scrolled under a header is not there to tap).
    for name in &names {
        if let Some(b) = h.ui.visible_bounds(name) {
            let a = vp.to_physical([b[0], b[1]]);
            let c = vp.to_physical([b[2], b[3]]);
            let r = f64::from(vp.ratio);
            let arr = js_sys::Array::new();
            for v in [
                origin.left() + f64::from(a[0]) / r,
                origin.top() + f64::from(a[1]) / r,
                f64::from(c[0] - a[0]) / r,
                f64::from(c[1] - a[1]) / r,
            ] {
                arr.push(&v.into());
            }
            set(&rects, name.as_str(), arr.into());
        }
    }
    set(&ui, "rects", rects.into());
    // What `Ui::mark` rings (the announcer studio's scenes), as the rects.
    let mark = h.ui.mark_bounds().map_or(JsValue::NULL, |b| {
        let a = vp.to_physical([b[0], b[1]]);
        let c = vp.to_physical([b[2], b[3]]);
        let r = f64::from(vp.ratio);
        let arr = js_sys::Array::new();
        for v in [
            origin.left() + f64::from(a[0]) / r,
            origin.top() + f64::from(a[1]) / r,
            f64::from(c[0] - a[0]) / r,
            f64::from(c[1] - a[1]) / r,
        ] {
            arr.push(&v.into());
        }
        arr.into()
    });
    set(&ui, "mark", mark);
    // The entrances held under the boot shell (`Ui::hold_entrances`):
    // whether they still are, and a part's alpha, for the verify skill.
    set(&ui, "holding", h.ui.holding().into());
    set(&ui, "revealed", crate::boot::revealed().into());
    let alpha = |name: &str| {
        h.ui.actor(name).map_or(JsValue::NULL, |a| {
            JsValue::from_f64(f64::from(a.current().diffuse()[3]))
        })
    };
    set(&ui, "choicesAlpha", alpha("MenuChoices"));
    set(&ui, "cardAlpha", alpha("Prompt"));
    {
        let w = h.widgets.borrow();
        let o = js_sys::Object::new();
        set(&o, "status", w.status.as_str().into());
        set(&o, "selected", (w.selected as f64).into());
        set(&o, "scroll", w.scroll.into());
        set(&o, "blur", w.blur.into());
        set(&o, "items", (w.items as f64).into());
        set(&o, "pool", (w.pool as f64).into());
        set(&o, "reverse", w.reverse.into());
        set(&o, "search", w.search.as_str().into());
        set(&o, "popup", w.popup.into());
        let a = js_sys::Array::new();
        for x in &w.suggestions {
            a.push(&x.as_str().into());
        }
        set(&o, "suggestions", a.into());
        let a = js_sys::Array::new();
        for x in &w.submitted {
            a.push(&x.as_str().into());
        }
        set(&o, "submitted", a.into());
        set(&ui, "widgets", o.into());
    }
    if let Some(t) = &h.theme {
        let st = t.env.state.borrow();
        let o = js_sys::Object::new();
        let strings = |v: &[String]| {
            let a = js_sys::Array::new();
            for x in v {
                a.push(&x.as_str().into());
            }
            JsValue::from(a)
        };
        set(&o, "screen", st.screen.as_str().into());
        set(&o, "compact", st.compact.into());
        set(&o, "reducedMotion", st.reduced_motion.into());
        set(&o, "song", st.song.as_str().into());
        set(&o, "songId", st.song_id.as_str().into());
        set(
            &o,
            "sharedPack",
            st.shared_pack
                .as_deref()
                .map_or(JsValue::NULL, |s| s.into()),
        );
        set(&o, "toShare", strings(&st.to_share));
        set(
            &o,
            "favorite",
            st.favorite.map_or(JsValue::NULL, JsValue::from),
        );
        set(&o, "favorites", strings(&st.favorites));
        set(
            &o,
            "header",
            st.header.as_deref().map_or(JsValue::NULL, |s| s.into()),
        );
        set(&o, "greyed", st.greyed.into());
        set(&o, "style", st.style.as_str().into());
        set(
            &o,
            "chart",
            st.chart.as_deref().map_or(JsValue::NULL, |s| s.into()),
        );
        set(&o, "preferred", st.preferred.as_str().into());
        set(&o, "ladder", strings(&st.ladder));
        set(&o, "radar", st.radar.as_str().into());
        let counts = js_sys::Object::new();
        for (name, n) in &st.style_counts {
            set(&counts, name, (*n as f64).into());
        }
        set(&o, "styleCounts", counts.into());
        set(&o, "items", (st.items as f64).into());
        set(&o, "closed", strings(&st.closed));
        set(&o, "greyedRows", (st.greyed_rows as f64).into());
        set(&o, "search", st.search.as_str().into());
        set(&o, "popup", st.popup.into());
        set(&o, "suggestions", strings(&st.suggestions));
        set(&o, "matches", (st.matches as f64).into());
        set(&o, "hints", strings(&st.hints));
        set(
            &o,
            "backdrop",
            st.backdrop.as_deref().map_or(JsValue::NULL, |s| s.into()),
        );
        set(&o, "panels", st.panels.as_str().into());
        set(&o, "songOffset", st.song_offset.into());
        // The results' grade being revealed (round AN).
        set(&o, "revealing", st.revealing.into());
        set(&o, "section", st.section.as_str().into());
        set(&o, "option", st.option.as_str().into());
        set(&o, "optionId", st.option_id.as_str().into());
        set(&o, "value", st.value.as_str().into());
        set(&o, "rows", strings(&st.option_rows));
        // A chooser over Options, while it is up (`ddi_ui::screens::chooser`).
        set(
            &o,
            "chooser",
            st.chooser.as_ref().map_or(JsValue::NULL, |c| {
                let v = js_sys::Object::new();
                set(&v, "rows", strings(&c.rows));
                set(&v, "tiles", strings(&c.tiles));
                set(&v, "focus", (c.focus as u32).into());
                set(&v, "drawn", (c.drawn as u32).into());
                set(&v, "stills", (c.stills as u32).into());
                set(&v, "live", (c.live as u32).into());
                v.into()
            }),
        );
        // A dial over Settings, while it is up (`ddi_ui::screens::dial`,
        // round ST4): its row, the value shown and the one it opened with,
        // its sentence, its picture's kind, in and moving.
        set(
            &o,
            "dial",
            st.dial.as_ref().map_or(JsValue::NULL, |d| {
                let v = js_sys::Object::new();
                set(&v, "row", d.row.as_str().into());
                set(&v, "value", (d.value as u32).into());
                set(&v, "label", d.label.as_str().into());
                set(&v, "opened", (d.opened as u32).into());
                set(&v, "sentence", d.sentence.as_str().into());
                set(&v, "picture", d.picture.as_str().into());
                set(&v, "drawn", d.drawn.into());
                set(&v, "live", d.live.into());
                v.into()
            }),
        );
        // Settings' section as cards (round ST2): each card's picture, the
        // stills asked and in, the band open upright, the Preview open.
        set(
            &o,
            "cards",
            st.cards.as_ref().map_or(JsValue::NULL, |c| {
                let v = js_sys::Object::new();
                set(&v, "pictures", strings(&c.pictures));
                set(&v, "stills", (c.stills as u32).into());
                set(&v, "drawn", (c.drawn as u32).into());
                set(&v, "shown", (c.shown as u32).into());
                set(
                    &v,
                    "openBand",
                    c.open_band.as_deref().map_or(JsValue::NULL, |b| b.into()),
                );
                set(&v, "preview", c.preview.into());
                set(&v, "layout", c.layout.as_str().into());
                set(&v, "columns", (c.columns as u32).into());
                // Each card's buttons (round ST5: two or more open its
                // lists and actions' panel).
                let actions = js_sys::Array::new();
                for n in &c.actions {
                    actions.push(&(*n as u32).into());
                }
                set(&v, "actions", actions.into());
                // The controllers' first cards lit while pressed (round PB).
                set(&v, "lit", strings(&c.lit));
                v.into()
            }),
        );
        set(&o, "level", st.options_level.as_str().into());
        set(&o, "sections", strings(&st.option_sections));
        // The home's stills asked and in (round PX-E).
        let home = js_sys::Array::new();
        for n in st.home_stills {
            home.push(&(n as u32).into());
        }
        set(&o, "homeStills", home.into());
        set(&o, "homeShown", (st.home_shown as u32).into());
        // Settings' home or a section (round ST1), a second showing's
        // home, and the home's find field: what is typed, what it found
        // (`section/id`), the result focused.
        set(&o, "view", st.options_view.as_str().into());
        set(&o, "optionAlso", st.option_also.as_str().into());
        set(&o, "find", st.find.as_str().into());
        set(&o, "found", strings(&st.found));
        set(
            &o,
            "foundFocus",
            st.found_focus.map_or(JsValue::NULL, |f| (f as u32).into()),
        );
        set(&o, "scroll", st.scroll.into());
        set(&o, "notice", st.notice.as_str().into());
        set(&o, "pageItems", strings(&st.page_items));
        // A Details dialog's paragraphs as drawn and what its Copy copies
        // (Settings' Diagnostics, a controller's Details).
        set(&o, "details", strings(&st.details));
        set(&o, "detailsCopy", st.details_copy.as_str().into());
        // The start prompt (plan `start-prompt`).
        set(
            &o,
            "prompt",
            st.prompt.as_ref().map_or(JsValue::NULL, |p| {
                let v = js_sys::Object::new();
                set(&v, "loading", p.loading.into());
                set(&v, "label", p.label.into());
                set(
                    &v,
                    "countdown",
                    p.countdown.map_or(JsValue::NULL, |s| s.into()),
                );
                set(&v, "countdownState", p.countdown_state.as_str().into());
                set(
                    &v,
                    "volume",
                    p.volume.map_or(JsValue::NULL, |v| f64::from(v).into()),
                );
                set(&v, "musicMuted", p.music_muted.into());
                set(&v, "options", strings(&p.options));
                set(&v, "optionsDiffer", p.options_differ.into());
                set(&v, "bindings", strings(&p.bindings));
                set(
                    &v,
                    "activeLane",
                    p.active_lane.map_or(JsValue::NULL, |i| (i as f64).into()),
                );
                set(&v, "saved", p.options_saved.into());
                set(&v, "waiting", strings(&p.waiting));
                set(
                    &v,
                    "timing",
                    p.timing.as_deref().map_or(JsValue::NULL, JsValue::from),
                );
                v.into()
            }),
        );
        // The multiplayer prototype's room (`ddi_ui::screens::room::RoomView`).
        set(
            &o,
            "room",
            st.room
                .as_ref()
                .and_then(|r| serde_json::to_string(r).ok())
                .and_then(|j| js_sys::JSON::parse(&j).ok())
                .unwrap_or(JsValue::NULL),
        );
        // A room watched with its audience
        // (`ddi_ui::screens::audience::AudienceView`: the seat, the count,
        // frames, sockets, the music's delay).
        set(
            &o,
            "audience",
            st.audience
                .as_ref()
                .and_then(|r| serde_json::to_string(r).ok())
                .and_then(|j| js_sys::JSON::parse(&j).ok())
                .unwrap_or(JsValue::NULL),
        );
        // A multiplayer stage's standings on its results
        // (`ddi_ui::screens::results::StageView`).
        set(
            &o,
            "stage",
            st.stage
                .as_ref()
                .and_then(|r| serde_json::to_string(r).ok())
                .and_then(|j| js_sys::JSON::parse(&j).ok())
                .unwrap_or(JsValue::NULL),
        );
        set(&o, "autoplay", st.autoplay.into());
        set(&o, "pageFocus", st.page_focus.into());
        // Song select's plays list: its rows and the chosen one.
        set(&o, "plays", strings(&st.plays));
        set(
            &o,
            "playsSelected",
            st.plays_selected
                .as_deref()
                .map_or(JsValue::NULL, |s| s.into()),
        );
        // The play history (`ddi_ui::screens::history`): its lines,
        // counts, chosen play, actions and switches.
        set(
            &o,
            "history",
            st.history
                .as_ref()
                .and_then(|h| serde_json::to_string(h).ok())
                .and_then(|j| js_sys::JSON::parse(&j).ok())
                .unwrap_or(JsValue::NULL),
        );
        // The credits' roll (`ddi_ui::screens::credits_roll::CreditsView`):
        // its state, scroll, entries and pop-up.
        set(
            &o,
            "credits",
            st.credits
                .as_ref()
                .and_then(|c| serde_json::to_string(c).ok())
                .and_then(|j| js_sys::JSON::parse(&j).ok())
                .unwrap_or(JsValue::NULL),
        );
        set(&o, "pageHeight", st.page_height.into());
        set(
            &o,
            "preview",
            st.preview.map_or(JsValue::NULL, |r| {
                let a = js_sys::Array::new();
                for v in r {
                    a.push(&v.into());
                }
                a.into()
            }),
        );
        set(&o, "status", st.status.as_str().into());
        // The chart editor's view (plan `editor`).
        set(
            &o,
            "editor",
            st.editor.as_ref().map_or(JsValue::NULL, |e| {
                let v = js_sys::Object::new();
                set(&v, "song", e.song.as_str().into());
                set(&v, "chart", (e.chart as f64).into());
                set(&v, "charts", (e.charts as f64).into());
                set(&v, "layout", e.layout.as_str().into());
                set(&v, "cursor", (e.cursor as f64).into());
                set(&v, "snap", (e.snap as f64).into());
                set(&v, "tool", e.tool.as_str().into());
                set(&v, "notes", (e.notes as f64).into());
                set(&v, "dirty", e.dirty.into());
                set(&v, "canUndo", e.can_undo.into());
                set(&v, "listening", e.listening.into());
                set(&v, "shown", e.shown.into());
                set(&v, "segments", strings(&e.segments));
                set(&v, "metronome", e.metronome.into());
                set(&v, "clap", e.clap.into());
                set(&v, "taps", (e.taps as f64).into());
                set(&v, "tapped", e.tapped.map_or(JsValue::NULL, JsValue::from));
                set(&v, "overview", (e.overview as f64).into());
                set(&v, "view", e.view.as_str().into());
                set(&v, "plates", e.plates.into());
                set(&v, "beatHeight", e.beat_h.into());
                set(
                    &v,
                    "record",
                    e.record.as_ref().map_or(JsValue::NULL, |r| {
                        let o = js_sys::Object::new();
                        set(&o, "active", r.active.into());
                        set(&o, "mode", r.mode.as_str().into());
                        set(&o, "start", (r.start as f64).into());
                        set(&o, "notes", (r.notes as f64).into());
                        set(&o, "presses", (r.presses as f64).into());
                        let ms = |v: Option<f64>| v.map_or(JsValue::NULL, JsValue::from);
                        set(&o, "meanMs", ms(r.mean_ms));
                        set(&o, "spreadMs", ms(r.spread_ms));
                        let rows = js_sys::Array::new();
                        for &(tick, lane, end) in &r.rows {
                            let row = js_sys::Array::of3(
                                &(tick as f64).into(),
                                &f64::from(lane).into(),
                                &end.map_or(JsValue::NULL, |e| (e as f64).into()),
                            );
                            rows.push(&row);
                        }
                        set(&o, "rows", rows.into());
                        o.into()
                    }),
                );
                let (skin, frames) = crate::editor_field::status();
                set(&v, "skin", skin.map_or(JsValue::NULL, |s| s.into()));
                set(&v, "fieldFrames", (frames as f64).into());
                let a = &e.audio;
                let audio = js_sys::Object::new();
                set(&audio, "ready", a.ready.into());
                set(&audio, "coming", a.coming.into());
                set(&audio, "shown", a.shown.into());
                set(&audio, "mode", a.mode.as_str().into());
                set(&audio, "layout", a.layout.as_str().into());
                let numbers = |v: &[f32]| {
                    v.iter()
                        .map(|x| JsValue::from(*x))
                        .collect::<js_sys::Array>()
                        .into()
                };
                set(&audio, "rect", numbers(&a.rect));
                set(&audio, "onsets", numbers(&a.onsets));
                set(&audio, "painted", (a.painted as f64).into());
                set(&audio, "micros", a.micros.into());
                set(&v, "audioView", audio.into());
                v.into()
            }),
        );
        set(
            &o,
            "best",
            st.best.as_deref().map_or(JsValue::NULL, |s| s.into()),
        );
        set(&o, "notices", strings(&st.notices));
        set(
            &o,
            "selectedRow",
            st.selected_row
                .as_deref()
                .map_or(JsValue::NULL, |s| s.into()),
        );
        set(&o, "over", (st.over as f64).into());
        set(
            &o,
            "fontsVersion",
            (crate::web::text::fonts_version() as f64).into(),
        );
        let d = h.ui.design();
        set(
            &o,
            "design",
            js_sys::Array::of2(&d[0].into(), &d[1].into()).into(),
        );
        set(&ui, "theme", o.into());
    }
    set(&ui, "cpuMs", h.cpu_ms.into());
    set(&ui, "worstMs", h.worst_ms.into());
    set(&ui, "totalMs", h.total_ms.into());
    set(&ui, "imagesAsked", (h.ui.texture_count() as f64).into());
    if let Some(t) = &h.texture_stats {
        set(&ui, "texturesLoaded", (t.loaded as f64).into());
        set(&ui, "texturesLoading", (t.loading as f64).into());
        set(&ui, "textureEntries", (t.entries as f64).into());
    }
    set(&obj, "ui", ui.into());
    screen::debug_into(&obj);
    if let Some(extra) = &h.extra {
        extra(&obj);
    }
    let _ = js_sys::Reflect::set(&window, &"__DDI_DEBUG".into(), &obj);
}
