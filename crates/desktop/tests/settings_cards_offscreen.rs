//! Settings' sections as cards (round ST2, `docs/plans/ui-levels.md`,
//! section 22) as the desktop window draws them, offscreen on this
//! machine's GPU: each section at Basic and at Advanced from its top to
//! its end, at 1280×720 in English and Japanese, Gameplay, Look and the
//! home at 1688×780 and 780×1688 in English; a second place's card, a
//! changed card, the chooser of words, the Preview at three layouts. The
//! cards' stills are waited for as a state. Skipped where there is no GPU
//! adapter (CI). `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
//! (`<what>-<en|ja>-<w>x<h>.png`); `DDI_CARDS_CLIP=<dir>` keeps the clips'
//! frames (`<clip>/<n>.png`, 30 a second); `DDI_CARDS_COSTS=1` prints the
//! costs table's desktop column.

mod common;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::event::{KeyEvent, UiEvent};
use ddi_ui::screens::Env;
use ddi_ui::state::settings::{Level, Settings};
use ddi_ui::{Ui, UiRequest};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The window's UI and what it draws with, at a size.
struct Window {
    ui: Ui,
    env: Env,
    size: [u32; 2],
    /// The clip's frames, where kept, and how many so far.
    clip: Option<(PathBuf, usize)>,
    /// The longest frame since asked, and how many frames.
    longest: f64,
    frames: usize,
}

impl Window {
    fn apply(gpu: &mut Gpu, requests: Vec<UiRequest>) {
        for r in requests {
            match r {
                UiRequest::FieldPreview(rect) => {
                    gpu.field.set_rect(rect);
                    if rect.is_some() {
                        gpu.field.set_settings(&Settings::load());
                    }
                }
                UiRequest::Stills(w) => gpu.want_stills(&w),
                _ => {}
            }
        }
    }

    /// A frame, a 60th of a second on: drawn, and kept in the clip.
    fn tick(&mut self, gpu: &mut Gpu) -> Vec<u8> {
        let t = Instant::now();
        self.ui.update(1.0 / 60.0);
        Self::apply(gpu, self.ui.take_requests());
        let pixels = gpu.draw_offscreen(&mut self.ui, self.size, FORMAT);
        self.longest = self.longest.max(t.elapsed().as_secs_f64());
        self.frames += 1;
        if let Some((dir, n)) = &mut self.clip {
            // 30 a second: every other frame.
            if *n % 2 == 0 {
                let path = dir.join(format!("{:05}.png", *n / 2));
                image::save_buffer(path, &pixels, self.size[0], self.size[1], image::ColorType::Rgba8)
                    .expect("a clip's frame");
            }
            *n += 1;
        }
        pixels
    }

    fn frames(&mut self, gpu: &mut Gpu, n: usize) {
        for _ in 0..n {
            self.tick(gpu);
        }
    }

    fn key(&mut self, gpu: &mut Gpu, code: &str, key: &str) {
        let out = self.ui.handle(UiEvent::Key(KeyEvent::down(code, key)));
        Self::apply(gpu, out.requests);
        let out = self.ui.handle(UiEvent::Key(KeyEvent::up(code, key)));
        Self::apply(gpu, out.requests);
    }

    /// Frames until `done` holds, a bounded number: a state, never a time.
    fn until(&mut self, gpu: &mut Gpu, what: &str, done: impl Fn(&Env) -> bool) {
        for _ in 0..common::SKIN_FRAMES {
            if done(&self.env) {
                return;
            }
            self.tick(gpu);
        }
        panic!("{what}: never ({:?})", self.env.state.borrow().cards);
    }

    /// Frames until the section's cards have their stills.
    fn stills_in(&mut self, gpu: &mut Gpu) {
        self.until(gpu, "the cards' stills", |env| {
            env.state
                .borrow()
                .cards
                .as_ref()
                .is_none_or(|c| c.drawn == c.stills)
        });
    }

    fn shot(&mut self, gpu: &mut Gpu, what: &str, lang: &str) {
        // Every entrance over.
        self.frames(gpu, 30);
        let pixels = self.tick(gpu);
        let [w, h] = self.size;
        common::shot(&format!("{what}-{lang}-{w}x{h}.png"), &pixels, self.size);
    }
}

fn settings_at(level: Level, lang: &str) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let mut settings = Settings {
        level,
        language: Some(lang.into()),
        ..Settings::default()
    };
    // A changed card or two (Speed, Turn at Advanced).
    settings.transform.turn = ddi_engine::Turn::Mirror;
    settings.speed = 3.0;
    settings.save();
}

/// Settings over the start menu, on its home.
fn settings_window(gpu: &mut Gpu, size: [u32; 2]) -> Window {
    ddi_ui::screens::options::forget_last_section();
    let fold: ddi_ui::dev_widgets::FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
    // A phone (its pixels at a ratio of 2): its layout as the web's.
    let ratio = if size[0] < size[1] || size == [1688, 780] {
        2.0
    } else {
        1.0
    };
    let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
    ui.handle(UiEvent::Resize { size: css, ratio });
    ui.set_design(ddi_ui::screens::design_for(&*env.look, css));
    let (screen, _shared) = ddi_desktop::options::screen(&env, None, None);
    ui.push(screen);
    let mut w = Window {
        ui,
        env,
        size,
        clip: None,
        longest: 0.0,
        frames: 0,
    };
    w.until(gpu, "the home", |env| env.state.borrow().options_view == "home");
    w
}

/// Section `i` opened from the home (Tab to its tile, Enter).
fn open_section(gpu: &mut Gpu, w: &mut Window, id: &str) {
    let ids = w.env.state.borrow().option_sections.clone();
    let i = ids.iter().position(|s| s == id).expect("the section");
    for _ in 0..i {
        w.key(gpu, "Tab", "Tab");
    }
    w.frames(gpu, 2);
    w.key(gpu, "Enter", "Enter");
    w.until(gpu, "a section", |env| env.state.borrow().options_view == "section");
    assert_eq!(w.env.state.borrow().section, id);
}

/// The open section from its top to its end, a picture a page.
fn pages(gpu: &mut Gpu, w: &mut Window, what: &str, lang: &str) {
    let mut page = 0;
    loop {
        w.stills_in(gpu);
        w.shot(gpu, &format!("{what}-{page}"), lang);
        let before = w.env.state.borrow().scroll;
        // A page down: lines of cards until the scroll moves on.
        for _ in 0..4 {
            w.key(gpu, "ArrowDown", "ArrowDown");
        }
        w.frames(gpu, 2);
        if w.env.state.borrow().scroll == before {
            break;
        }
        page += 1;
        assert!(page < 12, "{what}: too long");
    }
}

#[test]
fn sections_as_cards() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    // `DDI_CARDS_ONLY=Look,Gameplay` those sections; `DDI_CARDS_QUICK=1`
    // English at 1280×720 alone (a look while working).
    let only = std::env::var("DDI_CARDS_ONLY").ok();
    let quick = std::env::var_os("DDI_CARDS_QUICK").is_some();
    let langs: &[&str] = if quick { &["en"] } else { &["en", "ja"] };
    for &lang in langs {
        assert!(ddi_l10n::set_language(lang));
        let shapes: &[[u32; 2]] = if quick {
            &[[1280, 720]]
        } else if lang == "en" {
            &[[1280, 720], [1688, 780], [780, 1688]]
        } else {
            &[[1280, 720]]
        };
        for &size in shapes {
            let wide = size == [1280, 720];
            for level in [Level::Basic, Level::Advanced] {
                settings_at(level, lang);
                let lv = format!("{level:?}").to_lowercase();
                let w0 = settings_window(&mut gpu, size);
                let ids = w0.env.state.borrow().option_sections.clone();
                drop(w0);
                if !wide {
                    let mut w = settings_window(&mut gpu, size);
                    w.shot(&mut gpu, &format!("home-{lv}"), lang);
                }
                for id in &ids {
                    if !wide && !["Gameplay", "Look"].contains(&id.as_str()) {
                        continue;
                    }
                    if only.as_ref().is_some_and(|o| !o.split(',').any(|x| x == id)) {
                        continue;
                    }
                    let mut w = settings_window(&mut gpu, size);
                    open_section(&mut gpu, &mut w, id);
                    pages(&mut gpu, &mut w, &format!("section-{}-{lv}", id.to_lowercase()), lang);
                }
            }
        }
    }
    let _ = ddi_l10n::set_language("en");
}
