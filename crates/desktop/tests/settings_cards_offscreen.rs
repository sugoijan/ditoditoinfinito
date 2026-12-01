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
    /// Settings' shared state: the settings as edited (the Preview's
    /// layout among them, which is no stored setting), handed to the
    /// field preview each frame as the window's loop does.
    shared: Rc<ddi_desktop::options::Shared>,
}

impl Window {
    /// As the window does: the preview told where, on the settings as
    /// edited (the Preview's layout among them) when it shows.
    fn apply(shared: &ddi_desktop::options::Shared, gpu: &mut Gpu, requests: Vec<UiRequest>) {
        for r in requests {
            match r {
                UiRequest::FieldPreview(rect) => {
                    gpu.field.set_rect(rect);
                    if rect.is_some() {
                        gpu.field.set_settings(&shared.preview_settings());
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
        let requests = self.ui.take_requests();
        Self::apply(&self.shared, gpu, requests);
        if let Some(s) = self.shared.take_edited() {
            gpu.field.set_settings(&s);
        }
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
        Self::apply(&self.shared, gpu, out.requests);
        let out = self.ui.handle(UiEvent::Key(KeyEvent::up(code, key)));
        Self::apply(&self.shared, gpu, out.requests);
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
                .is_none_or(|c| {
                    // The section's own asked (as many as its cards' stills),
                    // and all in.
                    let want = c.pictures.iter().filter(|p| *p == "still").count();
                    c.stills == want && c.drawn == c.stills
                })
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
    let (screen, shared) = ddi_desktop::options::screen(&env, None, None);
    ui.push(screen);
    let mut w = Window {
        ui,
        env,
        size,
        clip: None,
        longest: 0.0,
        frames: 0,
        shared,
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
                {
                    let mut w = settings_window(&mut gpu, size);
                    if wide {
                        // Look's tile's arrows (Mock G), once the home idled.
                        let look = ids.iter().position(|s| s == "Look").unwrap();
                        let name = format!("Tile{look}.Picture");
                        for _ in 0..common::SKIN_FRAMES {
                            if w.ui.actor(&name).is_some() {
                                break;
                            }
                            w.tick(&mut gpu);
                        }
                        assert!(w.ui.actor(&name).is_some(), "the home's picture");
                    }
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

/// The pictures besides the pages: a second place's card (Look's Reduced
/// motion, its home General), a changed card, the chooser of words, the
/// Preview at three layouts; and the clips (`DDI_CARDS_CLIP`): moving
/// across a section's cards and bands, stepping with minus and plus,
/// opening a chooser from a card and picking, the Preview opened and its
/// layout changed, and upright the bands folding.
#[test]
fn a_cards_states_the_chooser_of_words_and_the_preview() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    let clips = std::env::var_os("DDI_CARDS_CLIP").map(PathBuf::from);
    let clip = |w: &mut Window, name: &str| {
        w.clip = clips.as_ref().map(|d| {
            let dir = d.join(name);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("the clip's folder");
            (dir, 0)
        });
    };
    settings_at(Level::Advanced, "en");
    let mut w = settings_window(&mut gpu, [1280, 720]);
    open_section(&mut gpu, &mut w, "Look");
    w.stills_in(&mut gpu);
    // A second place: Look's last band.
    let rows = w.env.state.borrow().option_rows.clone();
    let at = rows.iter().position(|r| r == "reduced_motion").expect("reduced motion");
    for _ in 0..at {
        w.key(&mut gpu, "ArrowRight", "ArrowRight");
    }
    assert_eq!(w.env.state.borrow().option_also, "General");
    w.shot(&mut gpu, "card-second-place", "en");
    // Moving across the cards and bands (a clip).
    for _ in 0..at {
        w.key(&mut gpu, "ArrowLeft", "ArrowLeft");
    }
    clip(&mut w, "moving");
    w.frames(&mut gpu, 20);
    for k in [
        "ArrowRight", "ArrowRight", "ArrowDown", "ArrowRight", "ArrowDown", "ArrowDown",
        "ArrowLeft", "ArrowUp", "ArrowUp", "ArrowUp",
    ] {
        w.key(&mut gpu, k, k);
        w.frames(&mut gpu, 18);
    }
    w.clip = None;
    // Minus and plus on Background brightness (a clip), a changed card.
    let at = rows.iter().position(|r| r == "bg_brightness").unwrap();
    let from = rows
        .iter()
        .position(|r| *r == w.env.state.borrow().option_id)
        .unwrap();
    for _ in from..at {
        w.key(&mut gpu, "ArrowRight", "ArrowRight");
    }
    assert_eq!(w.env.state.borrow().option_id, "bg_brightness");
    clip(&mut w, "stepping");
    w.frames(&mut gpu, 15);
    for k in ["Equal", "Equal", "Equal", "Minus", "Minus"] {
        let key = if k == "Equal" { "=" } else { "-" };
        w.key(&mut gpu, k, key);
        w.stills_in(&mut gpu);
        w.frames(&mut gpu, 14);
    }
    w.clip = None;
    assert_ne!(w.env.state.borrow().value, "40%");
    w.shot(&mut gpu, "card-changed", "en");
    w.key(&mut gpu, "Minus", "-");
    w.stills_in(&mut gpu);
    // A chooser from a card, and a pick (a clip): Note colors.
    let at = rows.iter().position(|r| r == "skin.Colors").unwrap();
    while w.env.state.borrow().option_id != rows[at] {
        w.key(&mut gpu, "ArrowLeft", "ArrowLeft");
    }
    clip(&mut w, "chooser");
    w.frames(&mut gpu, 15);
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "the chooser's tiles", |env| {
        env.state
            .borrow()
            .chooser
            .as_ref()
            .is_some_and(|c| c.drawn == c.tiles.len())
    });
    w.frames(&mut gpu, 40);
    w.key(&mut gpu, "ArrowRight", "ArrowRight");
    w.frames(&mut gpu, 30);
    w.key(&mut gpu, "Enter", "Enter");
    w.stills_in(&mut gpu);
    w.frames(&mut gpu, 40);
    w.clip = None;
    assert_eq!(w.env.state.borrow().value, "Rainbow");
    // The chooser of words: Field position.
    let at = rows.iter().position(|r| r == "field_place").unwrap();
    while w.env.state.borrow().option_id != rows[at] {
        w.key(&mut gpu, "ArrowRight", "ArrowRight");
    }
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "the chooser of words", |env| env.state.borrow().chooser.is_some());
    w.shot(&mut gpu, "chooser-words", "en");
    w.key(&mut gpu, "Escape", "Escape");
    w.frames(&mut gpu, 20);
    // The Preview at three layouts (a clip).
    clip(&mut w, "preview");
    w.key(&mut gpu, "KeyP", "p");
    for k in 0..3 {
        let layout = w.env.state.borrow().cards.as_ref().unwrap().layout.clone();
        preview_shows(&mut gpu, &mut w, [4, 6, 8][k]);
        w.frames(&mut gpu, 40);
        w.shot(&mut gpu, &format!("preview-{k}-{}", layout.to_lowercase().replace(' ', "-")), "en");
        w.key(&mut gpu, "ArrowRight", "ArrowRight");
    }
    w.frames(&mut gpu, 30);
    w.key(&mut gpu, "Escape", "Escape");
    w.frames(&mut gpu, 20);
    w.clip = None;
    assert!(!w.env.state.borrow().cards.as_ref().unwrap().preview);
    drop(w);
    // Upright: the bands folding (a clip).
    let mut w = settings_window(&mut gpu, [780, 1688]);
    open_section(&mut gpu, &mut w, "Look");
    w.stills_in(&mut gpu);
    clip(&mut w, "upright");
    w.frames(&mut gpu, 20);
    for _ in 0..8 {
        w.key(&mut gpu, "ArrowDown", "ArrowDown");
        w.stills_in(&mut gpu);
        w.frames(&mut gpu, 22);
    }
    w.clip = None;
    w.shot(&mut gpu, "upright-folded", "en");
    // The phone's Preview (its button is the web walk's and the unit
    // tests' tap): Single, then Solo.
    w.key(&mut gpu, "KeyP", "p");
    for (k, lanes) in [4usize, 6].into_iter().enumerate() {
        preview_shows(&mut gpu, &mut w, lanes);
        w.frames(&mut gpu, 40);
        w.shot(&mut gpu, &format!("preview-upright-{k}"), "en");
        w.key(&mut gpu, "ArrowRight", "ArrowRight");
    }
}

/// Frames until the Preview shows the layout it names, `lanes` lanes,
/// drawn in its skin readied for it (a state, never a time).
fn preview_shows(gpu: &mut Gpu, w: &mut Window, lanes: usize) {
    let style = w.shared.preview_settings().style;
    let mut frames = 0;
    loop {
        let shown = gpu.field.shown_layout().map(|l| (l.id.clone(), l.lane_count()));
        if gpu.field.ready()
            && !gpu.field.reading()
            && gpu.field.frames() > 0
            && shown.as_ref().is_some_and(|(id, _)| *id == style)
        {
            break;
        }
        w.tick(gpu);
        frames += 1;
        assert!(frames < common::SKIN_FRAMES, "the preview never drew {style}: {shown:?}");
    }
    let shown = gpu.field.shown_layout().map(|l| l.lane_count());
    assert_eq!(shown, Some(lanes), "{style}");
    assert!(w.env.state.borrow().cards.as_ref().unwrap().preview);
}

/// The costs table's desktop column (`DDI_CARDS_COSTS=1`, printed): each
/// section opened at Advanced and at Basic, the time until its cards'
/// stills are in, its longest frame meanwhile, a frame at rest, and the
/// skins' copies held (`ddi_render::skin_store`).
#[test]
fn costs() {
    if std::env::var_os("DDI_CARDS_COSTS").is_none() {
        return;
    }
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    for size in [[1280, 720], [1688, 780], [780, 1688]] {
        for level in [Level::Advanced, Level::Basic] {
            settings_at(level, "en");
            let mut w = settings_window(&mut gpu, size);
            let ids = w.env.state.borrow().option_sections.clone();
            for (i, id) in ids.iter().enumerate() {
                if i > 0 {
                    w.key(&mut gpu, "Tab", "Tab");
                    w.frames(&mut gpu, 4);
                }
                w.longest = 0.0;
                let t = Instant::now();
                w.key(&mut gpu, "Enter", "Enter");
                w.until(&mut gpu, "the section", |env| {
                    env.state.borrow().options_view == "section"
                });
                w.stills_in(&mut gpu);
                let fill = t.elapsed().as_secs_f64();
                let longest = w.longest;
                let stills = w.env.state.borrow().cards.as_ref().map_or(0, |c| c.stills);
                // At rest: a second of frames.
                let mut rest = Vec::new();
                for _ in 0..60 {
                    let t = Instant::now();
                    w.tick(&mut gpu);
                    rest.push(t.elapsed().as_secs_f64() * 1000.0);
                }
                rest.sort_by(f64::total_cmp);
                let s = ddi_render::skin_store::stats(&gpu.device);
                println!(
                    "{}x{} {level:?} {id}: {stills} stills in {:.2} s, longest frame {:.0} ms, at rest {:.1} ms (p95 {:.1}), skins {} copies {} renderers {:.0} MB, stills' previews holding {}",
                    size[0],
                    size[1],
                    fill,
                    longest * 1000.0,
                    rest.iter().sum::<f64>() / rest.len() as f64,
                    rest[rest.len() * 95 / 100],
                    s.skins,
                    s.users,
                    s.bytes as f64 / 1e6,
                    gpu.chooser.skins_held(),
                );
                w.key(&mut gpu, "Escape", "Escape");
                w.until(&mut gpu, "the home", |env| env.state.borrow().options_view == "home");
            }
        }
    }
}
