//! One copy of a skin's textures a device (`ddi_render::skin_store`,
//! round CH4), the real Options screen and its choosers drawn offscreen
//! on this machine's GPU: with the sharing off (each renderer its own
//! copy, as before) and on, what is held with Note colors and Arrows open
//! and once they closed, what a chooser's tiles look like (the same
//! pixels both ways), and a new device starting with nothing held.
//! Then a chooser closed every way (Close, a pick, a tap outside, Done
//! after a pick in a chooser of two strips, a `surface` from a screen
//! under Options), each leaving Options' preview shown and no tile or
//! skin of the chooser held; and a chooser turned with the phone.
//! Skipped where there is no GPU adapter (CI). Prints the counts and
//! bytes held (`--nocapture`), the costs table's. `DDI_OFFSCREEN_PPM`
//! keeps the turned chooser's pictures.

mod common;

use std::rc::Rc;

use ddi_desktop::gpu::{self, Gpu};
use ddi_render::skin_store;
use ddi_ui::event::{KeyEvent, UiEvent};
use ddi_ui::state::settings::Settings;
use ddi_ui::{Ui, UiRequest};

const SIZE: [u32; 2] = [1280, 720];
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Options on the default settings over a GPU of its own (a device of
/// its own, so a store of its own).
struct Rig {
    ui: Ui,
    env: ddi_ui::screens::Env,
    gpu: Box<Gpu>,
    shared: Rc<ddi_desktop::options::Shared>,
    size: [u32; 2],
    /// The stills asked for while Options' preview puts its skin on
    /// ([`Rig::preview_first`]), given once it has shared it.
    held: Option<Vec<ddi_ui::screens::chooser::Stills>>,
}

impl Rig {
    fn new(adapter: &wgpu::Adapter) -> Rig {
        Rig::over(adapter, None, SIZE, 1.0)
    }

    /// Options over `base` where given, at `size` physical pixels at
    /// `ratio`.
    fn over(adapter: &wgpu::Adapter, base: Option<Surfacer>, size: [u32; 2], ratio: f32) -> Rig {
        let (device, queue) = gpu::device(adapter).unwrap();
        let gpu = Gpu::new(device, queue, FORMAT);
        ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
        Settings::default().save();
        let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
        let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
        let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
        ui.handle(UiEvent::Resize { size: css, ratio });
        ui.set_design(ddi_ui::screens::design_for(&*env.look, css));
        if let Some(base) = base {
            ui.push(base);
        }
        ddi_ui::screens::options::forget_last_section();
        let (screen, shared) = ddi_desktop::options::screen(&env, None, None);
        common::ui::push_settings(&mut ui, screen);
        let mut rig = Rig {
            ui,
            env,
            gpu,
            shared,
            size,
            held: Some(Vec::new()),
        };
        // The Preview key shows Options' preview (round ST2): opened for
        // its skin, closed.
        rig.preview_first("Infinito in Options' preview");
        rig.key("Escape");
        rig
    }

    /// Options' preview shown (the Preview key) and its skin put on and
    /// shared before the cards' stills held meanwhile are asked for, as
    /// the loader readies it before Settings opens: the stills' preview
    /// then adopts its copy. (Two renderers that read one skin at once
    /// each upload their own, neither having shared yet; which one starts
    /// first is the frames' timing, which these counts are not about:
    /// code review 3, round R3X.)
    fn preview_first(&mut self, what: &str) {
        for e in [KeyEvent::down("KeyP", "p"), KeyEvent::up("KeyP", "p")] {
            let requests = self.ui.handle(UiEvent::Key(e)).requests;
            self.apply(requests);
        }
        self.until(what, |r| {
            r.gpu.field.skin_name().as_deref() == Some("Infinito")
                && !r.gpu.field.reading()
                && r.stats().skins == 1
        });
        for w in self.held.take().unwrap_or_default() {
            self.gpu.want_stills(&w);
        }
    }

    fn apply(&mut self, requests: Vec<UiRequest>) {
        for r in requests {
            match r {
                UiRequest::FieldPreview(rect) => {
                    self.gpu.field.set_rect(rect);
                    if rect.is_some() {
                        self.gpu.field.set_settings(&Settings::load());
                    }
                }
                UiRequest::Stills(w) => match &mut self.held {
                    Some(held) => held.push(w),
                    None => self.gpu.want_stills(&w),
                },
                _ => {}
            }
        }
    }

    fn tick(&mut self) -> Vec<u8> {
        self.ui.update(1.0 / 60.0);
        let requests = self.ui.take_requests();
        self.apply(requests);
        if let Some(s) = self.shared.take_edited() {
            self.gpu.field.set_settings(&s);
        }
        self.gpu.draw_offscreen(&mut self.ui, self.size, FORMAT)
    }

    fn key(&mut self, code: &str) {
        for e in [KeyEvent::down(code, code), KeyEvent::up(code, code)] {
            let requests = self.ui.handle(UiEvent::Key(e)).requests;
            self.apply(requests);
        }
        self.tick();
    }

    /// Frames until `done` (the skins are read on threads): a state,
    /// never a time.
    fn until(&mut self, what: &str, done: impl Fn(&Rig) -> bool) {
        let (mut frames, mut read) = (0, false);
        while !done(self) {
            self.tick();
            frames += 1;
            common::check_skin(&self.gpu, &mut read, what, frames);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn open(&mut self, section: &str, row: &str) {
        for _ in 0..16 {
            if self.env.state.borrow().section == section {
                break;
            }
            self.key("Tab");
        }
        for k in ["ArrowRight", "ArrowLeft"] {
            for _ in 0..60 {
                if self.env.state.borrow().option_id == row {
                    break;
                }
                self.key(k);
            }
        }
        assert_eq!(self.env.state.borrow().option_id, row);
        self.key("Enter");
        assert!(
            self.env.state.borrow().chooser.is_some(),
            "{row}'s chooser (focused {:?}, layers {:?})",
            self.ui.focused(),
            self.ui
                .layers()
                .iter()
                .map(|l| l.name.clone())
                .collect::<Vec<_>>()
        );
        let live = match row {
            "noteskin" => 1,
            "skin.Colors" => 3,
            _ => 0,
        };
        self.until(row, |r| {
            r.env
                .state
                .borrow()
                .chooser
                .as_ref()
                .is_some_and(|c| c.drawn == c.tiles.len() && c.live == live)
        });
        for _ in 0..5 {
            self.tick();
        }
    }

    fn close(&mut self) {
        self.key("Escape");
        self.closed();
    }

    /// The chooser gone, its tiles and skins let go (the stills'
    /// preview's alone may stay, for the cards' stills: round ST2).
    fn closed(&mut self) {
        self.until("the chooser closed and its skins let go", |r| {
            r.env.state.borrow().chooser.is_none()
                && r.gpu.chooser.skins_held() <= 1
                && !r.gpu.chooser.pending()
                && !r.ui.layers().iter().any(|l| l.name == "chooser")
        });
        for _ in 0..5 {
            self.tick();
        }
    }

    /// A tap (pressed and released) at the middle of `name`.
    fn tap(&mut self, name: &str) {
        let [x0, y0, x1, y1] = self.ui.bounds(name).unwrap_or_else(|| panic!("{name}"));
        self.tap_at([(x0 + x1) / 2.0, (y0 + y1) / 2.0]);
    }

    fn tap_at(&mut self, at: [f32; 2]) {
        use ddi_ui::event::{Modifiers, PointerEvent, PointerKind, PointerPhase, buttons};
        let v = self.ui.viewport();
        let ph = v.to_physical(at);
        let pos = [ph[0] / v.ratio, ph[1] / v.ratio];
        for (phase, held) in [
            (PointerPhase::Down, buttons::PRIMARY),
            (PointerPhase::Up, 0),
        ] {
            let e = PointerEvent {
                id: 1,
                kind: PointerKind::Mouse,
                phase,
                pos,
                buttons: held,
                modifiers: Modifiers::default(),
                time: 0.0,
            };
            let requests = self.ui.handle(UiEvent::Pointer(e)).requests;
            self.apply(requests);
        }
        self.tick();
    }

    fn stats(&self) -> skin_store::Stats {
        skin_store::stats(&self.gpu.device)
    }

    /// Tile `i`'s picture's pixels, a margin in from its edges (the
    /// focused tile's ring outside them), as `(x, y, w, h, rgba)`.
    fn tile_pixels(&self, pixels: &[u8], i: usize) -> Vec<u8> {
        let [x0, y0, x1, _] = self.ui.bounds(&format!("Tile{i}")).expect("the tile");
        let (x0, y0, x1) = (x0 as usize + 12, y0 as usize + 12, x1 as usize - 12);
        let y1 = y0 + 120;
        let mut out = Vec::new();
        for y in y0..y1 {
            let row = y * SIZE[0] as usize * 4;
            out.extend_from_slice(&pixels[row + x0 * 4..row + x1 * 4]);
        }
        out
    }
}

#[test]
fn one_copy_of_a_skin_a_device_drawn_the_same() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    assert!(ddi_l10n::set_language("en"));
    let mut pictures = Vec::new();
    let mut held = Vec::new();
    for sharing in [false, true] {
        skin_store::set_sharing(sharing);
        let mut r = Rig::new(&adapter);
        let options = r.stats();
        // Limit jumps: stills of phrases in Options' own skin (Infinito).
        r.open("Gameplay", "at_once");
        let limit = r.stats();
        let pixels = r.tick();
        pictures.push([1, 2].map(|i| r.tile_pixels(&pixels, i)));
        r.close();
        r.open("Look", "skin.Colors");
        let colors = r.stats();
        r.close();
        let after = r.stats();
        r.open("Look", "noteskin");
        let arrows = r.stats();
        r.close();
        let closed = r.stats();
        for (what, s) in [
            ("Options", options),
            ("Limit jumps open", limit),
            ("Note colors open", colors),
            ("after Note colors", after),
            ("Arrows open", arrows),
            ("after Arrows", closed),
        ] {
            println!(
                "sharing {sharing}: {what}: {} copies, {} renderers, {:.0} MB; shared {}, adopted {}",
                s.skins,
                s.users,
                s.bytes as f64 / 1e6,
                s.shared,
                s.adopted
            );
        }
        held.push((options, colors, arrows, closed));
        skin_store::set_sharing(true);
    }
    // What is drawn is the same whether a renderer uploaded its skin or
    // adopted another's.
    assert!(
        pictures[0] == pictures[1],
        "the tiles drawn alike both ways"
    );
    let (off, on) = (held[0], held[1]);
    // Each renderer its own copy before, one a skin now.
    assert!(
        off.1.skins > on.1.skins,
        "Note colors: {:?} {:?}",
        off.1,
        on.1
    );
    assert!(off.1.bytes > on.1.bytes);
    assert!(on.1.adopted > 0, "adopted rather than uploaded");
    assert_eq!(
        on.1.skins, 1,
        "Note colors' tiles and Options' preview: one copy"
    );
    // Once the choosers closed, the cards' stills' and Options' preview's
    // alone (round ST2: one copy shared, two where nothing is shared).
    assert_eq!(on.3.skins, 1, "{:?}", on.3);
    assert!(off.3.skins <= 2, "{:?}", off.3);
}

/// Two renderers that put the same skin on at once (Options' preview and
/// the cards' stills' preview reading it together as Options opens: each
/// asks the store before the other has shared, so each uploads its own)
/// share both copies: the store forgets neither while it lives, so the
/// one still held is what the next renderer adopts and what is counted
/// once the other is let go (code review 3, round R3X: the second share
/// replaced the first, which then went uncounted and unadoptable for good,
/// every later renderer uploading the skin again beside it).
#[test]
fn a_copy_shared_twice_at_once_is_never_lost() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, _queue) = gpu::device(&adapter).unwrap();
    let key = skin_store::ShareKey {
        content: 7,
        srgb: false,
        plain_textures: false,
        plain_view: false,
    };
    let copy = |bytes| {
        Rc::new(skin_store::SharedSkin {
            pages: Vec::new(),
            textures: Vec::new(),
            by_index: Vec::new(),
            bytes,
        })
    };
    // In the order the frames take them: both uploaded, then shared.
    let (preview, stills) = (copy(1), copy(2));
    skin_store::share(&device, Some(key), &preview);
    skin_store::share(&device, Some(key), &stills);
    let both = skin_store::stats(&device);
    assert_eq!((both.skins, both.bytes), (2, 3), "both copies counted: {both:?}");
    // The stills' preview lets its copy go (a chooser's tile's skin next).
    drop(stills);
    let left = skin_store::stats(&device);
    assert_eq!((left.skins, left.bytes), (1, 1), "the preview's copy counted: {left:?}");
    let found = skin_store::find(&device, &key).expect("the preview's copy adopted");
    assert!(Rc::ptr_eq(&found, &preview));
}

/// A play's renderer and a picture's (the field preview, a chooser's
/// stills, the editor's field) make a skin's textures alike, so that they
/// share one copy (round SKM): on a surface with a plain view (desktop,
/// WebGPU), drawn offscreen (WebGL2's play) or for a picture, on a device
/// whose textures may have a second view, every one an sRGB texture with
/// its plain view, which the skins' quads sample. The web's renderers
/// are made by this same code.
#[test]
fn a_play_and_a_picture_make_a_skin_alike() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    use ddi_render::{Renderer, SkinBlending};
    let srgb = wgpu::TextureFormat::Rgba8UnormSrgb;
    let plain = wgpu::TextureFormat::Rgba8Unorm;
    let half = wgpu::TextureFormat::Rgba16Float;
    let key = |format, blending| {
        Renderer::new(&device, &queue, format, blending, &[ddi_render::HUD_FONT]).share_key(7)
    };
    let play = key(srgb, SkinBlending::PlainView(plain));
    let offscreen = key(srgb, SkinBlending::Offscreen(half));
    let picture = key(plain, SkinBlending::for_picture(Some(half)));
    assert_eq!(
        (play.srgb, play.plain_textures, play.plain_view),
        (true, false, true),
        "a play's: {play:?}"
    );
    assert_eq!(picture, play, "a picture's");
    assert_eq!(offscreen, play, "drawn offscreen");
}

/// A new device holds nothing until its renderers load again, and loads
/// share on it as on the first.
#[test]
fn a_new_device_starts_with_nothing_held() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    assert!(ddi_l10n::set_language("en"));
    let mut r = Rig::new(&adapter);
    assert_eq!(r.stats().skins, 1);
    let old = r.gpu.device.clone();
    // As desktop's recovery does: a new device, everything made again.
    let (device, queue) = gpu::device(&adapter).unwrap();
    let field = r.gpu.field.for_new_device();
    r.gpu = Gpu::new(device, queue, FORMAT);
    r.gpu.field = field;
    r.held = Some(Vec::new());
    r.ui.broadcast(ddi_ui::Message::new("DeviceRecovered"));
    assert_eq!(
        skin_store::stats(&old).skins,
        0,
        "the old device's copies gone"
    );
    assert_eq!(r.stats().skins, 0, "nothing on the new one yet");
    // The Preview shown again (its skin read on the new device).
    r.preview_first("Infinito again");
    for _ in 0..3 {
        r.tick();
    }
    assert_eq!(r.stats().skins, 1);
    r.key("Escape");
    r.open("Gameplay", "at_once");
    assert_eq!(r.stats().skins, 1, "the stills' preview adopts it");
    r.close();
}

/// A screen under Options that brings itself back on demand, as a room's
/// song select does for its due stage's Go (`Cx::surface`).
struct Surfacer {
    go: Rc<std::cell::Cell<bool>>,
}

impl ddi_ui::screen::Screen for Surfacer {
    fn build(&mut self, _cx: &mut ddi_ui::screen::Cx) -> ddi_actor::Actor {
        ddi_ui::screens::frame("Surfacer", Vec::new())
    }

    fn update(&mut self, _dt: f32, _root: &mut ddi_actor::Actor, cx: &mut ddi_ui::screen::Cx) {
        if self.go.take() {
            cx.surface();
        }
    }
}

/// A chooser closed every way leaves nothing of it held: its tiles and
/// their skins let go, one copy of the skin left (the cards' stills', and
/// Options' preview's where it holds it), the cards shown again (review
/// 2, findings 1 to 3; round ST2).
#[test]
fn a_chooser_closed_every_way_leaves_nothing_held() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    assert!(ddi_l10n::set_language("en"));
    let go = Rc::new(std::cell::Cell::new(false));
    let mut r = Rig::over(&adapter, Some(Surfacer { go: go.clone() }), SIZE, 1.0);
    let left = |r: &Rig, how: &str| {
        assert!(r.env.state.borrow().chooser.is_none(), "{how}");
        assert!(!r.gpu.field.shown(), "{how}: no preview beside the cards");
        assert_eq!(r.gpu.chooser.live(), 0, "{how}");
        assert!(r.gpu.chooser.skins_held() <= 1, "{how}");
        let s = r.stats();
        assert_eq!(s.skins, 1, "{how}: {s:?}");
    };
    // Close.
    r.open("Look", "skin.Colors");
    r.tap("Close");
    r.closed();
    left(&r, "Close");
    // A tap outside the panel.
    r.open("Look", "skin.Colors");
    r.tap_at([4.0, 712.0]);
    r.closed();
    left(&r, "a tap outside");
    // A pick (of another tile): stored, closed.
    let before = Settings::load();
    r.open("Look", "skin.Colors");
    r.key("ArrowRight");
    r.key("Enter");
    r.closed();
    left(&r, "a pick");
    assert_ne!(Settings::load(), before, "the pick stored");
    // Done after a pick in a chooser of two strips.
    r.open("Look", "bg_brightness");
    r.tap("Tile0");
    for _ in 0..5 {
        r.tick();
    }
    assert!(r.env.state.borrow().chooser.is_some(), "it stays open");
    r.tap("Close");
    r.closed();
    left(&r, "Done");
    // Closed from outside: the screen under Options surfaces.
    r.open("Look", "skin.Colors");
    go.set(true);
    r.until("Options and its chooser gone", |r| {
        r.env.state.borrow().chooser.is_none() && r.gpu.chooser.skins_held() <= 1
    });
    assert_eq!(r.gpu.chooser.live(), 0, "surface");
}

/// A phone turned upright while Arrows is open: laid out again, its
/// stills drawn at their new sizes (review 2, finding 7).
#[test]
fn a_chooser_is_laid_out_again_when_the_phone_turns() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    assert!(ddi_l10n::set_language("en"));
    let mut r = Rig::over(&adapter, None, [1688, 780], 2.0);
    r.open("Look", "noteskin");
    let at = |r: &Rig, n: &str| r.ui.bounds(n).expect(n);
    let (a, c) = (at(&r, "Tile0"), at(&r, "Tile2"));
    assert!((a[1] - c[1]).abs() < 4.0, "sideways: one row");
    let pixels = r.tick();
    common::shot(
        "chooser-noteskin-en-1688x780-before-turn.png",
        &pixels,
        r.size,
    );
    // Turned upright.
    r.size = [780, 1688];
    r.ui.handle(UiEvent::Resize {
        size: [390.0, 844.0],
        ratio: 2.0,
    });
    r.ui.set_design(ddi_ui::screens::design_for(&*r.env.look, [390.0, 844.0]));
    r.until("its tiles drawn again at their new sizes", |r| {
        r.env
            .state
            .borrow()
            .chooser
            .as_ref()
            .is_some_and(|c| c.drawn == c.tiles.len())
            && !r.gpu.chooser.stills_waiting()
    });
    for _ in 0..5 {
        r.tick();
    }
    let (a, c) = (at(&r, "Tile0"), at(&r, "Tile2"));
    assert!(c[1] > a[3] - 4.0, "upright: two columns {a:?} {c:?}");
    let pixels = r.tick();
    common::shot("chooser-noteskin-en-780x1688-turned.png", &pixels, r.size);
    r.close();
}
