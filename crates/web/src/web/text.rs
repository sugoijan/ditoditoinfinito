//! Text runs drawn by the browser (plan `ui-core`, P4): the
//! web's [`RunRasterizer`]. Canvas2D sets and draws each run (system
//! fonts and their fallback, Japanese included, nothing downloaded) on a
//! hidden staging canvas a page large ([`Staging`], one for all who draw
//! text), and the runs drawn in a frame go up to their page's texture in
//! one copy (step 0's findings):
//!
//! - WebGPU copies the canvas's dirty rectangle with
//!   `copyExternalImageToTexture`, which reads the canvas when it is
//!   called, so the rectangle is cleared right after for the next runs.
//! - WebKit's WebGPU sometimes reads it after the call returned: the page
//!   got what was on the canvas by then, the cleared rectangle, and the
//!   words were missing from the screen with no error. WebGL2: wgpu runs
//!   that copy at the next submit, from a source origin of zero only (and
//!   never from an `OffscreenCanvas`). In both the rectangle is read with
//!   `getImageData` and written with `write_texture`, at any origin.
//!
//! Runs are white, so the page keeps coverage alone (`R8Unorm`): copied
//! premultiplied, red is alpha. Bundled faces reach the canvas as
//! `FontFace`s: the HUD's from the wasm's bytes ([`load_bundled_font`]),
//! the theme's text face from files served next to the app
//! ([`load_theme_fonts`], fetched at start; the boot shell stays until
//! every face settled, [`faces`]), and the UI language's faces
//! (`ddi_l10n::FACES`, Japanese's Noto Sans CJK JP) the same way once
//! the language is chosen, at boot or later ([`load_language_faces`]),
//! never before: the font stack names them for that language alone
//! (`ddi_l10n::font_stack`). Runs drawn
//! before a face loaded are drawn again once it has
//! ([`RunRasterizer::fonts_version`]), and pages drawing on demand are
//! woken for it ([`on_fonts_loaded`]).

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use ddi_actor::text::{RunMetrics, TextStyle};
use ddi_platform::browser::Browser;
use ddi_render::atlas::PageRect;
use ddi_render::text_atlas::{PAGE, RunRasterizer};
use gloo::events::EventListener;
use wasm_bindgen::prelude::*;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

/// The bundled font's family, as styles name it (its own name, so a
/// style reads the same to cosmic-text on desktop).
pub(crate) const BUNDLED_FAMILY: &str = "Iosevka Custom";

/// The theme's text face (`ddi_theme`'s `fonts.text`): its weights and
/// where they are served (`index.html` copies them from `assets/fonts`).
pub(crate) const THEME_FAMILY: &str = "Iosevka Term";
const THEME_FACES: [(&str, &str, &str); 4] = [
    ("400 500", "normal", "fonts/IosevkaTerm-Regular-latin.ttf"),
    ("400", "italic", "fonts/IosevkaTerm-Italic-latin.ttf"),
    ("600", "normal", "fonts/IosevkaTerm-SemiBold-latin.ttf"),
    ("700 900", "normal", "fonts/IosevkaTerm-Bold-latin.ttf"),
];

thread_local! {
    /// Bumped when a bundled face finishes loading, and when a lost
    /// staging canvas is back ([`Staging::restored`]).
    static FONTS_VERSION: Rc<Cell<u64>> = Rc::new(Cell::new(0));
    /// The theme's faces were asked for.
    static THEME_ASKED: Cell<bool> = const { Cell::new(false) };
    /// The display face was asked for.
    static DISPLAY_ASKED: Cell<bool> = const { Cell::new(false) };
    /// The languages' face files asked for.
    static LANGUAGE_ASKED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    /// The face files whose bytes were asked for (the HUD's).
    static BYTES_ASKED: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
    /// Each face's load, as asked for.
    static FACES: RefCell<Vec<js_sys::Promise>> = const { RefCell::new(Vec::new()) };
    /// Called when a face finishes loading; dropped once they answer
    /// false (their page is gone).
    static WAKERS: RefCell<Vec<Box<dyn Fn() -> bool>>> = RefCell::new(Vec::new());
    /// The staging canvas read back and the one that is not (its index
    /// [`Staging::read_back`]), while a rasterizer has it.
    static STAGING: RefCell<[Weak<Staging>; 2]> = const { RefCell::new([Weak::new(), Weak::new()]) };
    /// [`blank_reads`].
    static BLANK_READS: Cell<Option<u32>> = const { Cell::new(None) };
}

/// How many times runs were drawn and what was read back of them for
/// their page held no ink (words lost: `__DDI_DEBUG.text.blank`); `None`
/// where nothing was read back (pages copied from the canvas, whose
/// texels the game never sees).
pub(crate) fn blank_reads() -> Option<u32> {
    BLANK_READS.get()
}

/// Calls `f` each time a face finishes loading (a page drawing only on
/// demand asks for a frame then), until it returns false.
pub(crate) fn on_fonts_loaded(f: impl Fn() -> bool + 'static) {
    WAKERS.with(|w| w.borrow_mut().push(Box::new(f)));
}

fn loaded() {
    FONTS_VERSION.with(|v| v.set(v.get() + 1));
    // Not borrowed while they run: a waker may draw.
    let mut wakers = WAKERS.with(|w| std::mem::take(&mut *w.borrow_mut()));
    wakers.retain(|f| f());
    WAKERS.with(|w| {
        let mut w = w.borrow_mut();
        let added = std::mem::take(&mut *w);
        *w = wakers;
        w.extend(added);
    });
}

/// Registers the theme's text face, three upright weights and regular italic from their
/// files (27 KB each, not in the wasm); once.
pub(crate) fn load_theme_fonts() {
    if THEME_ASKED.with(|a| a.replace(true)) {
        return;
    }
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    for (weight, style, url) in THEME_FACES {
        load_face(&document, THEME_FAMILY, weight, style, url.to_string());
    }
    // The language chosen at boot: the first screen waits for its faces too.
    load_language_faces(ddi_l10n::current().tag);
}

/// The display face (the theme's `fonts.display`: the credits' closing
/// line in the logo's Dosis at 800, round CR1d) and where it is served.
pub(crate) const DISPLAY_FAMILY: &str = "Dosis";
const DISPLAY_FACE: (&str, &str) = ("800", "fonts/Dosis-ExtraBold-latin.ttf");

/// Registers the display face; once, when the credits open, never on the
/// first screens (the boot shell waits only for what was asked before it
/// faded, `app.rs`). Text drawn before it loaded is drawn again
/// ([`fonts_version`]).
pub(crate) fn load_display_face() {
    if DISPLAY_ASKED.with(|a| a.replace(true)) {
        return;
    }
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let (weight, url) = DISPLAY_FACE;
    load_face(&document, DISPLAY_FAMILY, weight, "normal", url.to_string());
}

/// Registers the faces of language `tag` not registered yet
/// (`fonts/<file>`, copied there by `index.html`), each under its family
/// at the weight the theme asks for it by.
pub(crate) fn load_language_faces(tag: &str) {
    let Some(language) = ddi_l10n::find(tag) else {
        return;
    };
    let Some(document) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    for face in language.face_files() {
        let asked = LANGUAGE_ASKED.with_borrow_mut(|asked| {
            let before = asked.contains(&face.file);
            if !before {
                asked.push(face.file);
            }
            before
        });
        if asked {
            continue;
        }
        load_face(
            &document,
            face.family,
            &face.weight.to_string(),
            "normal",
            format!("fonts/{}", face.file),
        );
        // The bold one's bytes too, for the play's HUD text (glyphon's,
        // which takes faces as bytes: DDI's judgment words in the
        // language's script, round 4); the browser's cache has the file.
        if face.weight == 700 {
            load_face_bytes(face.file);
        }
    }
}

/// The bytes of the bold faces of language `tag`, for the play's HUD text
/// alone: DDI's judgment words in that language under menus in another
/// (`RunRasterizer::words_language`); the faces are not registered for
/// the menus' text, whose stacks never name them.
fn load_words_faces(tag: &str) {
    let Some(language) = ddi_l10n::find(tag) else {
        return;
    };
    for face in language.face_files().filter(|f| f.weight == 700) {
        load_face_bytes(face.file);
    }
}

/// Fetches face file `file`'s bytes for the drawers that take faces as
/// bytes (`ddi_l10n::add_face_bytes`), once.
fn load_face_bytes(file: &'static str) {
    if BYTES_ASKED.with_borrow_mut(|asked| {
        let before = asked.contains(&file);
        if !before {
            asked.push(file);
        }
        before
    }) {
        return;
    }
    wasm_bindgen_futures::spawn_local(async move {
        match crate::songs::fetch_bytes(&format!("fonts/{file}")).await {
            Ok(bytes) => ddi_l10n::add_face_bytes(file, bytes),
            Err(e) => ddi_log::warn!(
                target: "ddi::screen",
                file,
                error = %ddi_session::said::js_error(&e),
                "a language's face was not fetched"
            ),
        }
    });
}

/// Registers the face at `url` under `family`, `weight` and `style`, and
/// loads it ([`faces`], [`fonts_version`] once loaded).
fn load_face(document: &web_sys::Document, family: &str, weight: &str, style: &str, url: String) {
    let descriptors = web_sys::FontFaceDescriptors::new();
    descriptors.set_weight(weight);
    descriptors.set_style(style);
    let face = match web_sys::FontFace::new_with_str_and_descriptors(
        family,
        &format!("url({url})"),
        &descriptors,
    ) {
        Ok(f) => f,
        Err(e) => {
            ddi_log::warn!(target: "ddi::screen", family, error = %crate::logging::js(&e), "a face was not made");
            return;
        }
    };
    let _ = document.fonts().add(&face);
    let Ok(promise) = face.load() else {
        return;
    };
    FACES.with(|f| f.borrow_mut().push(promise.clone()));
    wasm_bindgen_futures::spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(promise).await {
            Ok(_) => loaded(),
            Err(e) => ddi_log::warn!(target: "ddi::screen", error = %crate::logging::js(&e), "a face was not loaded"),
        }
    });
}

/// The loads of the faces asked for so far, each settling when its face
/// loaded or failed to.
pub(crate) fn faces() -> Vec<js_sys::Promise> {
    FACES.with(|f| f.borrow().clone())
}

/// Faces loaded so far (a page compares it with the last it drew with).
pub(crate) fn fonts_version() -> u64 {
    FONTS_VERSION.with(|v| v.get())
}

/// Registers the bundled font with the document (`FontFace` from its
/// bytes, 1–3 ms in step 0); text drawn meanwhile uses the fallback and
/// is drawn again when it is ready.
pub(crate) fn load_bundled_font() {
    let descriptors = web_sys::FontFaceDescriptors::new();
    descriptors.set_weight("800");
    let face = match web_sys::FontFace::new_with_u8_array_and_descriptors(
        BUNDLED_FAMILY,
        ddi_render::HUD_FONT,
        &descriptors,
    ) {
        Ok(f) => f,
        Err(e) => {
            ddi_log::warn!(target: "ddi::screen", error = %crate::logging::js(&e), "the bundled face was not made");
            return;
        }
    };
    if let Some(document) = web_sys::window().and_then(|w| w.document()) {
        let _ = document.fonts().add(&face);
    }
    let Ok(promise) = face.load() else {
        return;
    };
    FACES.with(|f| f.borrow_mut().push(promise.clone()));
    wasm_bindgen_futures::spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(promise).await {
            Ok(_) => loaded(),
            Err(e) => ddi_log::warn!(target: "ddi::screen", error = %crate::logging::js(&e), "the bundled face was not loaded"),
        }
    });
}

/// The staging canvas, a page large (16.8 MB): one for every rasterizer
/// (the menus', a play's overlay's, Settings' scenes'). What one draws on
/// it never meets another's: `Painter::draw` places a frame's runs and
/// copies them to their pages before it returns, waiting for nothing and
/// calling nobody in between, and a copy leaves the canvas clear.
///
/// A canvas the browser draws on the GPU loses its context when the GPU's
/// process goes, and has it back later as a new one would be, black
/// ([`Staging::restored`]).
struct Staging {
    ctx: CanvasRenderingContext2d,
    canvas: HtmlCanvasElement,
    /// Pages are filled from `getImageData`, not copied from the canvas
    /// ([`CanvasRasterizer::new`]).
    read_back: bool,
    /// The CSS font last set, and the letter spacing (pixels).
    font: RefCell<String>,
    spacing: Cell<f32>,
    /// Calls [`Staging::restored`].
    _restored: EventListener,
}

#[wasm_bindgen]
extern "C" {
    /// A 2D context's `isContextLost`, which not every browser has.
    type MayBeLost;
    #[wasm_bindgen(method, catch, js_name = isContextLost)]
    fn is_context_lost(this: &MayBeLost) -> Result<bool, JsValue>;
}

impl Staging {
    /// The one there is, or a new one: also where its context is lost (a
    /// painter made again on a new device would draw nothing until it is
    /// restored, if it ever is).
    fn shared(read_back: bool) -> Result<Rc<Staging>, String> {
        let kind = usize::from(read_back);
        let kept = STAGING.with_borrow(|s| s[kind].upgrade());
        if let Some(kept) = kept.filter(|s| !s.lost()) {
            return Ok(kept);
        }
        let made = Staging::new(read_back)?;
        STAGING.with_borrow_mut(|s| s[kind] = Rc::downgrade(&made));
        Ok(made)
    }

    fn lost(&self) -> bool {
        let ctx: &MayBeLost = self.ctx.unchecked_ref();
        ctx.is_context_lost().unwrap_or(false)
    }

    /// The context came back in its default state: white and with no font
    /// known to be set again, and every run is drawn again (those drawn
    /// while it was lost are blank on their pages).
    fn restored(&self) {
        self.ctx.set_fill_style_str("#ffffff");
        self.font.take();
        self.spacing.set(0.0);
        loaded();
    }

    fn new(read_back: bool) -> Result<Rc<Staging>, String> {
        let document = web_sys::window()
            .and_then(|w| w.document())
            .ok_or("no document")?;
        let canvas: HtmlCanvasElement = document
            .create_element("canvas")
            .map_err(|e| format!("canvas: {e:?}"))?
            .dyn_into()
            .map_err(|_| "not a canvas")?;
        canvas.set_width(PAGE);
        canvas.set_height(PAGE);
        let options = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&options, &"willReadFrequently".into(), &read_back.into());
        let ctx: CanvasRenderingContext2d = canvas
            .get_context_with_context_options("2d", &options)
            .map_err(|e| format!("2D canvas: {e:?}"))?
            .ok_or("no 2D canvas")?
            .dyn_into()
            .map_err(|_| "no 2D canvas")?;
        ctx.set_fill_style_str("#ffffff");
        Ok(Rc::new_cyclic(|staging: &Weak<Staging>| {
            let staging = staging.clone();
            let restored = EventListener::new(&canvas, "contextrestored", move |_| {
                if let Some(s) = staging.upgrade() {
                    s.restored();
                }
            });
            Staging {
                ctx,
                canvas,
                read_back,
                font: RefCell::default(),
                spacing: Cell::new(0.0),
                _restored: restored,
            }
        }))
    }

    fn set_font(&self, style: &TextStyle, scale: f32) {
        let font = format!(
            "{}{} {}px {}",
            if style.italic { "italic " } else { "" },
            style.weight,
            style.size() * scale,
            style.family
        );
        if font != *self.font.borrow() {
            self.ctx.set_font(&font);
            self.font.replace(font);
        }
        // Letter spacing (the theme's small capitals): `letterSpacing`
        // where the browser has it, none where it does not.
        let spacing = f32::from(style.tracking) / 1000.0 * style.size() * scale;
        if spacing != self.spacing.get() {
            let _ = js_sys::Reflect::set(
                &self.ctx,
                &"letterSpacing".into(),
                &format!("{spacing}px").into(),
            );
            self.spacing.set(spacing);
        }
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        // Frees the page's memory now rather than at collection.
        self.canvas.set_width(0);
        self.canvas.set_height(0);
    }
}

pub(crate) struct CanvasRasterizer(Rc<Staging>);

impl CanvasRasterizer {
    /// On the staging canvas, for WebGL2 (`gl`) or WebGPU: read back on
    /// WebGL2 and in WebKit, where a copy may read it late (the canvas is
    /// then kept in memory, `willReadFrequently`).
    pub(crate) fn new(gl: bool) -> Result<CanvasRasterizer, String> {
        let read_back = gl || super::browser() == Browser::WebKit;
        Staging::shared(read_back).map(CanvasRasterizer)
    }
}

/// `v`, or `fallback` where the browser gives no number.
fn or(v: f64, fallback: f64) -> f32 {
    if v.is_finite() {
        v as f32
    } else {
        fallback as f32
    }
}

impl RunRasterizer for CanvasRasterizer {
    fn measure(&mut self, text: &str, style: &TextStyle, scale: f32) -> RunMetrics {
        self.0.set_font(style, scale);
        let size = f64::from(style.size() * scale);
        let Ok(m) = self.0.ctx.measure_text(text) else {
            return RunMetrics::default();
        };
        let advance = m.width() as f32;
        // The primary font's box centres the baseline in our line box (the
        // box covers that font alone: its height is not the line's, P4).
        let ascent = or(m.font_bounding_box_ascent(), size * 0.8);
        let descent = or(m.font_bounding_box_descent(), size * 0.2);
        let line = style.line_height() * scale;
        RunMetrics {
            advance,
            ink: [
                -or(m.actual_bounding_box_left(), 0.0),
                -or(m.actual_bounding_box_ascent(), size * 0.8),
                or(m.actual_bounding_box_right(), f64::from(advance)),
                or(m.actual_bounding_box_descent(), size * 0.2),
            ],
            baseline: (line + ascent - descent) / 2.0,
        }
    }

    fn draw(&mut self, text: &str, style: &TextStyle, scale: f32, pen: [f32; 2], cell: PageRect) {
        self.0.set_font(style, scale);
        // Clipped to the cell: ink past it would never be cleared.
        self.0.ctx.save();
        self.0.ctx.begin_path();
        self.0.ctx.rect(
            f64::from(cell.x),
            f64::from(cell.y),
            f64::from(cell.width),
            f64::from(cell.height),
        );
        self.0.ctx.clip();
        let _ = self
            .0
            .ctx
            .fill_text(text, f64::from(pen[0]), f64::from(pen[1]));
        self.0.ctx.restore();
    }

    fn upload(&mut self, queue: &wgpu::Queue, texture: &wgpu::Texture, rect: PageRect) {
        let (x, y, w, h) = (rect.x, rect.y, rect.width, rect.height);
        if w == 0 || h == 0 {
            return;
        }
        if self.0.read_back {
            let data = self
                .0
                .ctx
                .get_image_data(f64::from(x), f64::from(y), f64::from(w), f64::from(h))
                .map(|d| d.data().0)
                .unwrap_or_default();
            // White runs: coverage is alpha.
            let alpha: Vec<u8> = data.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
            let blank = alpha.iter().all(|a| *a == 0);
            BLANK_READS.set(Some(BLANK_READS.get().unwrap_or(0) + u32::from(blank)));
            if !alpha.is_empty() {
                queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &alpha,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(w),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                );
            }
        } else {
            queue.copy_external_image_to_texture(
                &wgpu::CopyExternalImageSourceInfo {
                    source: wgpu::ExternalImageSource::HTMLCanvasElement(self.0.canvas.clone()),
                    origin: wgpu::Origin2d { x, y },
                    flip_y: false,
                },
                wgpu::CopyExternalImageDestInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                    color_space: wgpu::PredefinedColorSpace::Srgb,
                    // White premultiplied: red carries the coverage.
                    premultiplied_alpha: true,
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
        self.0
            .ctx
            .clear_rect(f64::from(x), f64::from(y), f64::from(w), f64::from(h));
    }

    fn words_language(&mut self, tag: &str) {
        load_words_faces(tag);
    }

    fn set_language(&mut self, tag: &str) {
        // Its faces; the canvas's language (the browser's choice of the
        // system's faces for Han characters, where it takes one: the
        // context's `lang`, else the canvas's and the page's).
        load_language_faces(tag);
        if js_sys::Reflect::has(&self.0.ctx, &"lang".into()).unwrap_or(false) {
            let _ = js_sys::Reflect::set(&self.0.ctx, &"lang".into(), &tag.into());
        }
        let _ = self.0.canvas.set_attribute("lang", tag);
        if let Some(root) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        {
            let _ = root.set_attribute("lang", tag);
        }
    }

    fn fonts_version(&self) -> u64 {
        FONTS_VERSION.with(|v| v.get())
    }
}

/// The browser's NFKD (`String.prototype.normalize`), which the search
/// folds with on the web.
pub(crate) fn nfkd(text: &str) -> String {
    js_sys::JsString::from(text)
        .normalize("NFKD")
        .as_string()
        .unwrap_or_else(|| text.to_string())
}
