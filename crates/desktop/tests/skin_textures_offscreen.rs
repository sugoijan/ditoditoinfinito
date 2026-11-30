//! One copy of a skin's textures a device (`ddi_render::skin_store`,
//! round CH4), the real Options screen and its choosers drawn offscreen
//! on this machine's GPU: with the sharing off (each renderer its own
//! copy, as before) and on, what is held with Note colors and Arrows open
//! and once they closed, what a chooser's tiles look like (the same
//! pixels both ways), and a new device starting with nothing held.
//! Skipped where there is no GPU adapter (CI). Prints the counts and
//! bytes held (`--nocapture`), the costs table's.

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
    gpu: Gpu,
    shared: Rc<ddi_desktop::options::Shared>,
}

impl Rig {
    fn new(adapter: &wgpu::Adapter) -> Rig {
        let (device, queue) = gpu::device(adapter).unwrap();
        let gpu = Gpu::new(device, queue, FORMAT);
        ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
        Settings::default().save();
        let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
        let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
        ui.handle(UiEvent::Resize {
            size: [SIZE[0] as f32, SIZE[1] as f32],
            ratio: 1.0,
        });
        let (screen, shared) = ddi_desktop::options::screen(&env, None, None);
        ui.push(screen);
        let mut rig = Rig {
            ui,
            env,
            gpu,
            shared,
        };
        rig.until("Infinito in Options' preview", |r| {
            r.gpu.field.skin_name().as_deref() == Some("Infinito") && !r.gpu.field.reading()
        });
        rig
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
                UiRequest::Stills(w) => self.gpu.want_stills(&w),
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
        self.gpu.draw_offscreen(&mut self.ui, SIZE, FORMAT)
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
        let mut frames = 0;
        while !done(self) {
            self.tick();
            frames += 1;
            assert!(frames < 100_000, "{what}");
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
        for k in ["ArrowDown", "ArrowUp"] {
            for _ in 0..60 {
                if self.env.state.borrow().option_id == row {
                    break;
                }
                self.key(k);
            }
        }
        assert_eq!(self.env.state.borrow().option_id, row);
        self.key("Enter");
        assert!(self.env.state.borrow().chooser.is_some(), "{row}'s chooser");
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
        self.until("the chooser closed and its skins let go", |r| {
            r.env.state.borrow().chooser.is_none() && r.gpu.chooser.skins_held() == 0
        });
        for _ in 0..5 {
            self.tick();
        }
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
        r.open("Play", "at_once");
        let limit = r.stats();
        let pixels = r.tick();
        pictures.push([1, 2].map(|i| r.tile_pixels(&pixels, i)));
        r.close();
        r.open("Arrows", "skin.Colors");
        let colors = r.stats();
        r.close();
        let after = r.stats();
        r.open("Arrows", "noteskin");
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
    // Once the choosers closed, Options' preview's copy alone, either way.
    for s in [off.3, on.3] {
        assert_eq!((s.skins, s.users), (1, 1), "{s:?}");
    }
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
    r.ui.broadcast(ddi_ui::Message::new("DeviceRecovered"));
    assert_eq!(
        skin_store::stats(&old).skins,
        0,
        "the old device's copies gone"
    );
    assert_eq!(r.stats().skins, 0, "nothing on the new one yet");
    r.until("Infinito again", |r| {
        r.gpu.field.skin_name().as_deref() == Some("Infinito") && !r.gpu.field.reading()
    });
    for _ in 0..3 {
        r.tick();
    }
    assert_eq!(r.stats().skins, 1);
    r.open("Play", "at_once");
    assert_eq!(r.stats().skins, 1, "the stills' preview adopts it");
    r.close();
}
