//! Settings' dials and On/Off choosers (round ST4, `docs/plans/ui-levels.md`,
//! section 24) as the desktop window draws them, offscreen on this
//! machine's GPU, with no sound device (Settings' sample has none to play
//! on): every dial and every On/Off chooser at 1280×720 in English, five of
//! them (Speed, Volume, Reverse, Sudden+ height, Dancing hand) in Japanese
//! too and at 1688×780 and 780×1688, each section's cards and the home at
//! both levels. Each picture waits for its state (the dial's still in and
//! moving, the chooser's tiles drawn, the cards' stills in), never for a
//! number of frames. Skipped where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures; `DDI_DIALS_CLIP=<dir>`
//! the clips' frames (`<clip>/<n>.png`, 30 a second); `DDI_DIALS_COSTS=1`
//! prints the costs table's desktop column.

mod common;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::event::{KeyEvent, Modifiers, UiEvent};
use ddi_ui::screens::Env;
use ddi_ui::state::settings::{Level, Settings};
use ddi_ui::{Ui, UiRequest};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

struct Window {
    ui: Ui,
    env: Env,
    size: [u32; 2],
    clip: Option<(PathBuf, usize)>,
    longest: f64,
    shared: Rc<ddi_desktop::options::Shared>,
}

impl Window {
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
        if let Some((dir, n)) = &mut self.clip {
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

    fn key_with(&mut self, gpu: &mut Gpu, code: &str, key: &str, modifiers: Modifiers) {
        let mut e = KeyEvent::down(code, key);
        e.modifiers = modifiers;
        let out = self.ui.handle(UiEvent::Key(e.clone()));
        Self::apply(&self.shared, gpu, out.requests);
        e.down = false;
        let out = self.ui.handle(UiEvent::Key(e));
        Self::apply(&self.shared, gpu, out.requests);
    }

    fn key(&mut self, gpu: &mut Gpu, code: &str, key: &str) {
        self.key_with(gpu, code, key, Modifiers::default());
    }

    /// Frames until `done` holds, a bounded number: a state, never a time.
    fn until(&mut self, gpu: &mut Gpu, what: &str, done: impl Fn(&Env) -> bool) {
        for _ in 0..common::SKIN_FRAMES {
            if done(&self.env) {
                return;
            }
            self.tick(gpu);
        }
        let st = self.env.state.borrow();
        panic!("{what}: never ({:?} {:?} {:?})", st.dial, st.chooser, st.cards);
    }

    fn stills_in(&mut self, gpu: &mut Gpu) {
        self.until(gpu, "the cards' stills", |env| {
            env.state.borrow().cards.as_ref().is_none_or(|c| {
                let want = c.pictures.iter().filter(|p| *p == "still").count();
                c.stills == want && c.drawn == c.stills
            })
        });
    }

    /// The dial open drawn: its still in (and moving where it moves), or
    /// its drawing; the chooser open, every tile drawn.
    fn open_drawn(&mut self, gpu: &mut Gpu) {
        self.until(gpu, "the chooser drawn", |env| {
            let st = env.state.borrow();
            match (&st.dial, &st.chooser) {
                (Some(d), _) => d.drawn && (d.picture != "still" || d.live || env.reduced()),
                (None, Some(c)) => c.drawn == c.tiles.len(),
                _ => false,
            }
        });
    }

    fn shot(&mut self, gpu: &mut Gpu, what: &str, lang: &str) {
        // Every entrance over, then the frame kept.
        self.frames(gpu, 24);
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
    // A switch On and one Off on the cards (Reverse On, the rest as new),
    // a cover at a height of its own.
    settings.reverse = true;
    settings.lane_cover.mode = ddi_engine::CoverMode::HiddenSudden;
    settings.lane_cover.sudden = 35;
    settings.lane_cover.hidden = 20;
    // The chat's rows show where the chat is on.
    settings.twitch_chat = ddi_chat::Level::Messages;
    settings.save();
}

fn settings_window(gpu: &mut Gpu, size: [u32; 2]) -> Window {
    ddi_ui::screens::options::forget_last_section();
    let fold: ddi_ui::dev_widgets::FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
    let ratio = if size[0] < size[1] || size == [1688, 780] {
        2.0
    } else {
        1.0
    };
    let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
    ui.handle(UiEvent::Resize { size: css, ratio });
    ui.set_design(ddi_ui::screens::design_for(&*env.look, css));
    // No sound device: nothing is heard.
    let (screen, shared) = ddi_desktop::options::screen(&env, None, None);
    ui.push(screen);
    let mut w = Window {
        ui,
        env,
        size,
        clip: None,
        longest: 0.0,
        shared,
    };
    w.until(gpu, "the home", |env| env.state.borrow().options_view == "home");
    w
}

fn open_section(gpu: &mut Gpu, w: &mut Window, id: &str) {
    let ids = w.env.state.borrow().option_sections.clone();
    let i = ids.iter().position(|s| s == id).expect("the section");
    for _ in 0..i {
        w.key(gpu, "Tab", "Tab");
    }
    w.frames(gpu, 2);
    w.key(gpu, "Enter", "Enter");
    w.until(gpu, "a section", |env| env.state.borrow().options_view == "section");
    w.stills_in(gpu);
}

/// The focus moved along the cards to row `id` (its home card).
fn to_row(gpu: &mut Gpu, w: &mut Window, id: &str) {
    let rows = w.env.state.borrow().option_rows.clone();
    let at = rows.iter().position(|r| r == id).expect("the row");
    for _ in 0..200 {
        let here = {
            let st = w.env.state.borrow();
            rows.iter().position(|r| *r == st.option_id).unwrap_or(0)
        };
        if here == at {
            return;
        }
        let k = if here < at { "ArrowRight" } else { "ArrowLeft" };
        w.key(gpu, k, k);
    }
    let st = w.env.state.borrow();
    panic!(
        "never reached {id}: at {} in {:?}, focus {:?}",
        st.option_id,
        rows,
        w.ui.focused()
    );
}

/// The rows of the open section that open a dial or an On/Off chooser.
fn targets(w: &Window) -> Vec<(String, &'static str)> {
    let st = w.env.state.borrow();
    let pictures = st.cards.as_ref().map(|c| c.pictures.clone()).unwrap_or_default();
    let mut out = Vec::new();
    for (i, id) in st.option_rows.iter().enumerate() {
        if out.iter().any(|(o, _)| o == id) {
            continue;
        }
        if ddi_ui::screens::options_dials::is_dial(id) {
            out.push((id.clone(), "dial"));
        } else if pictures.get(i).is_some_and(|p| p.starts_with("drawn")) {
            out.push((id.clone(), "switch?"));
        }
    }
    out
}

/// Opens row `id`'s card (Enter): whether it opened a dial or a chooser
/// of two tiles (an On/Off row's), drawn; `None` (closed again) where it
/// opened something else.
fn open(gpu: &mut Gpu, w: &mut Window, id: &str) -> Option<&'static str> {
    to_row(gpu, w, id);
    w.key(gpu, "Enter", "Enter");
    w.until(gpu, "something opened", |env| {
        let st = env.state.borrow();
        st.dial.is_some() || st.chooser.is_some()
    });
    let kind = {
        let st = w.env.state.borrow();
        match (&st.dial, &st.chooser) {
            (Some(_), _) => Some("dial"),
            (None, Some(c)) if c.tiles.len() == 2 && c.rows == [id.to_string()] => Some("switch"),
            _ => None,
        }
    };
    if kind.is_none() {
        // Something else (a chooser of pictures): left as it was.
        w.key(gpu, "Escape", "Escape");
        w.until(gpu, "closed", |env| env.state.borrow().chooser.is_none());
        gone(gpu, w);
        return None;
    }
    w.open_drawn(gpu);
    kind
}

fn close(gpu: &mut Gpu, w: &mut Window) {
    w.key(gpu, "Escape", "Escape");
    w.until(gpu, "closed", |env| {
        let st = env.state.borrow();
        st.chooser.is_none() && st.dial.is_none()
    });
    gone(gpu, w);
}

/// Frames until the chooser's layer has left (its exit over: the focus is
/// the cards' again).
fn gone(gpu: &mut Gpu, w: &mut Window) {
    for _ in 0..common::SKIN_FRAMES {
        if !w.ui.layers().iter().any(|l| l.name == "chooser") {
            return;
        }
        w.tick(gpu);
    }
    panic!("the chooser's layer never left");
}

/// The five shown in Japanese and on phones too.
const FIVE: [&str; 5] = ["speed", "volume", "reverse", "cover_sudden", "dancing_hand"];

#[test]
fn dials_and_on_off_choosers() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    let quick = std::env::var_os("DDI_DIALS_QUICK").is_some();
    let mut seen = Vec::new();
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        let shapes: &[[u32; 2]] = if quick {
            &[[1280, 720]]
        } else {
            &[[1280, 720], [1688, 780], [780, 1688]]
        };
        for &size in shapes {
            let all = lang == "en" && size == [1280, 720];
            settings_at(Level::Advanced, lang);
            let w0 = settings_window(&mut gpu, size);
            let ids = w0.env.state.borrow().option_sections.clone();
            drop(w0);
            for section in &ids {
                let mut w = settings_window(&mut gpu, size);
                open_section(&mut gpu, &mut w, section);
                for (id, _) in targets(&w) {
                    if !all && !FIVE.contains(&id.as_str()) {
                        continue;
                    }
                    let Some(kind) = open(&mut gpu, &mut w, &id) else {
                        continue;
                    };
                    w.shot(&mut gpu, &format!("{kind}-{}", id.replace('.', "-")), lang);
                    if all {
                        seen.push(format!("{kind} {id}"));
                    }
                    close(&mut gpu, &mut w);
                }
            }
        }
        if quick {
            break;
        }
    }
    let _ = ddi_l10n::set_language("en");
    println!("opened: {}", seen.join(", "));
    for want in ["dial speed", "dial volume", "switch reverse", "dial cover_sudden", "switch dancing_hand"] {
        assert!(seen.iter().any(|s| s == want), "{want} not opened: {seen:?}");
    }
}

/// Each section's cards at both levels with the new drawings, and the
/// home's tiles' pictures (English, 1280×720).
#[test]
fn cards_and_home_with_the_drawings() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    for level in [Level::Basic, Level::Advanced] {
        settings_at(level, "en");
        let lv = format!("{level:?}").to_lowercase();
        let mut w = settings_window(&mut gpu, [1280, 720]);
        let ids = w.env.state.borrow().option_sections.clone();
        // The home's pictures: Look's once idled, the drawings at once.
        let look = ids.iter().position(|s| s == "Look").unwrap();
        let name = format!("Tile{look}.Picture");
        for _ in 0..common::SKIN_FRAMES {
            if w.ui.actor(&name).is_some() {
                break;
            }
            w.tick(&mut gpu);
        }
        let pictures = (0..ids.len())
            .filter(|i| w.ui.actor(&format!("Tile{i}.Picture")).is_some())
            .count();
        println!("{lv}: {pictures} of {} home tiles with a picture", ids.len());
        assert!(pictures >= 4, "{pictures}");
        w.shot(&mut gpu, &format!("home-{lv}"), "en");
        drop(w);
        for id in &ids {
            let mut w = settings_window(&mut gpu, [1280, 720]);
            open_section(&mut gpu, &mut w, id);
            let mut page = 0;
            loop {
                w.stills_in(&mut gpu);
                w.shot(&mut gpu, &format!("cards-{}-{lv}-{page}", id.to_lowercase()), "en");
                let before = w.env.state.borrow().scroll;
                for _ in 0..4 {
                    w.key(&mut gpu, "ArrowDown", "ArrowDown");
                }
                w.frames(&mut gpu, 2);
                if w.env.state.borrow().scroll == before {
                    break;
                }
                page += 1;
                assert!(page < 12);
            }
        }
    }
}

/// The clips (`DDI_DIALS_CLIP`): Speed's dial changing (Right, Right,
/// Shift+Right, Left, Enter), Reverse's On/Off chooser picked (Enter,
/// Left, Enter), and a card stepped by minus and plus (Speed's, then
/// Sudden+ height's).
#[test]
fn clips() {
    let Some(clips) = std::env::var_os("DDI_DIALS_CLIP").map(PathBuf::from) else {
        return;
    };
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    let clip = |w: &mut Window, name: &str| {
        let dir = clips.join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the clip's folder");
        w.clip = Some((dir, 0));
    };
    settings_at(Level::Advanced, "en");
    let mut w = settings_window(&mut gpu, [1280, 720]);
    open_section(&mut gpu, &mut w, "Gameplay");
    to_row(&mut gpu, &mut w, "speed");
    clip(&mut w, "speed-dial");
    w.frames(&mut gpu, 20);
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    w.frames(&mut gpu, 60);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    for (k, m) in [
        ("ArrowRight", Modifiers::default()),
        ("ArrowRight", Modifiers::default()),
        ("ArrowRight", shift),
        ("ArrowLeft", Modifiers::default()),
        ("ArrowLeft", Modifiers::default()),
        ("ArrowLeft", Modifiers::default()),
    ] {
        w.key_with(&mut gpu, k, k, m);
        w.open_drawn(&mut gpu);
        w.frames(&mut gpu, 50);
    }
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "closed", |env| env.state.borrow().dial.is_none());
    w.stills_in(&mut gpu);
    w.frames(&mut gpu, 30);
    w.clip = None;
    // Reverse's On/Off chooser: On to Off.
    to_row(&mut gpu, &mut w, "reverse");
    clip(&mut w, "on-off");
    w.frames(&mut gpu, 20);
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    w.frames(&mut gpu, 50);
    w.key(&mut gpu, "ArrowLeft", "ArrowLeft");
    w.frames(&mut gpu, 40);
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "closed", |env| env.state.borrow().chooser.is_none());
    w.frames(&mut gpu, 50);
    w.clip = None;
    assert_eq!(w.env.state.borrow().value, "Off");
    // A card stepped: Speed's minus and plus, then Sudden+ height's.
    to_row(&mut gpu, &mut w, "speed");
    clip(&mut w, "card-stepping");
    w.frames(&mut gpu, 15);
    for (code, key) in [("Equal", "="), ("Equal", "="), ("Minus", "-")] {
        w.key(&mut gpu, code, key);
        w.stills_in(&mut gpu);
        w.frames(&mut gpu, 20);
    }
    to_row(&mut gpu, &mut w, "cover_sudden");
    w.stills_in(&mut gpu);
    w.frames(&mut gpu, 15);
    for (code, key) in [("Equal", "="), ("Equal", "="), ("Equal", "="), ("Minus", "-")] {
        w.key(&mut gpu, code, key);
        w.stills_in(&mut gpu);
        w.frames(&mut gpu, 20);
    }
    w.clip = None;
}

/// The costs table's desktop column (`DDI_DIALS_COSTS=1`, printed): each
/// new chooser opened, the time until it is drawn, its longest frame
/// meanwhile, a frame while it is open (mean, p95).
#[test]
fn costs() {
    if std::env::var_os("DDI_DIALS_COSTS").is_none() {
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
        settings_at(Level::Advanced, "en");
        for (section, id) in [
            ("Gameplay", "speed"),
            ("Gameplay", "cover_sudden"),
            ("Gameplay", "reverse"),
            ("Sound", "volume"),
            ("Sound", "audio_offset"),
            ("Look", "dancing_hand"),
            ("General", "cursor_size"),
            ("Songs", "start_countdown"),
        ] {
            let mut w = settings_window(&mut gpu, size);
            open_section(&mut gpu, &mut w, section);
            to_row(&mut gpu, &mut w, id);
            w.frames(&mut gpu, 10);
            for round in 0..2 {
                w.longest = 0.0;
                let t = Instant::now();
                w.key(&mut gpu, "Enter", "Enter");
                w.open_drawn(&mut gpu);
                let fill = t.elapsed().as_secs_f64();
                let longest = w.longest;
                let mut open = Vec::new();
                for _ in 0..60 {
                    let t = Instant::now();
                    w.tick(&mut gpu);
                    open.push(t.elapsed().as_secs_f64() * 1000.0);
                }
                open.sort_by(f64::total_cmp);
                // A step's answer (its next still where it has one).
                let t = Instant::now();
                w.key(&mut gpu, "ArrowRight", "ArrowRight");
                w.open_drawn(&mut gpu);
                let step = t.elapsed().as_secs_f64();
                println!(
                    "{}x{} {id} ({}): drawn in {:.3} s, longest frame {:.0} ms, open {:.1} ms (p95 {:.1}), a step drawn in {:.3} s",
                    size[0],
                    size[1],
                    if round == 0 { "first" } else { "again" },
                    fill,
                    longest * 1000.0,
                    open.iter().sum::<f64>() / open.len() as f64,
                    open[open.len() * 95 / 100],
                    step,
                );
                close(&mut gpu, &mut w);
            }
        }
    }
}
