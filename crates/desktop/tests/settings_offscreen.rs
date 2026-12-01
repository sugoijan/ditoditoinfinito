//! Settings (round ST1, `docs/plans/ui-levels.md`, section 21) as the
//! desktop window draws it, offscreen on this machine's GPU: its home at
//! both levels, the find field with results and with none, each of the
//! seven sections at Advanced from its top to its end (a second place's
//! group at Look's end), at 1280×720 in English and Japanese and at
//! 1688×780 and 780×1688 in English; the start menu's Settings choice.
//! Skipped where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
//! (`<what>-<en|ja>-<w>x<h>.png`); `DDI_SETTINGS_CLIP=<dir>` keeps the two
//! clips' frames (`walk/<n>.png`, `find/<n>.png`, 30 a second).

mod common;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use ddi_desktop::audio::Audio;
use ddi_desktop::gpu::{self, Gpu};
use ddi_desktop::preview::{Player, PreviewSong};
use ddi_desktop::songs::Songs;
use ddi_ui::event::{KeyEvent, Modifiers, TextEvent, UiEvent};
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
}

impl Window {
    fn apply(gpu: &mut Gpu, requests: Vec<UiRequest>) {
        for r in requests {
            if let UiRequest::FieldPreview(rect) = r {
                gpu.field.set_rect(rect);
                if rect.is_some() {
                    gpu.field.set_settings(&Settings::load());
                }
            }
        }
    }

    /// A frame, a 60th of a second on: drawn, and kept in the clip.
    fn tick(&mut self, gpu: &mut Gpu) -> Vec<u8> {
        self.ui.update(1.0 / 60.0);
        Self::apply(gpu, self.ui.take_requests());
        let pixels = gpu.draw_offscreen(&mut self.ui, self.size, FORMAT);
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

    fn typed(&mut self, gpu: &mut Gpu, text: &str) {
        let out = self.ui.handle(UiEvent::Text(TextEvent::Commit(text.into())));
        Self::apply(gpu, out.requests);
    }

    /// Frames until `done` holds, a bounded number: a state, never a time.
    fn until(&mut self, gpu: &mut Gpu, what: &str, done: impl Fn(&Env) -> bool) {
        for _ in 0..600 {
            if done(&self.env) {
                return;
            }
            self.tick(gpu);
        }
        panic!("{what}: never ({:?})", self.env.state.borrow().options_view);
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
        show_deltas: true,
        ..Settings::default()
    };
    settings.transform.turn = ddi_engine::Turn::Mirror;
    settings.speed = 3.0;
    settings.save();
}

/// Settings over the start menu, on its home, the preview's skin read.
fn settings_window(gpu: &mut Gpu, size: [u32; 2]) -> Window {
    ddi_ui::screens::options::forget_last_section();
    let fold: ddi_ui::dev_widgets::FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
    // An upright phone (780×1688 its pixels, at a ratio of 2): its
    // layout is the web's, its design as the web picks it.
    let ratio = if size[0] < size[1] { 2.0 } else { 1.0 };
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
    };
    w.until(gpu, "the home", |env| env.state.borrow().options_view == "home");
    w
}

/// Every section from its top to its end, a picture a page.
fn sections(gpu: &mut Gpu, w: &mut Window, lang: &str, only: Option<&[&str]>) {
    let ids = w.env.state.borrow().option_sections.clone();
    for (i, id) in ids.iter().enumerate() {
        if only.is_some_and(|o| !o.contains(&id.as_str())) {
            continue;
        }
        w.key(gpu, "Enter", "Enter");
        w.until(gpu, "a section", |env| env.state.borrow().options_view == "section");
        assert_eq!(&w.env.state.borrow().section, id);
        // A page at a time: as far down as the rows go.
        let mut page = 0;
        loop {
            w.shot(gpu, &format!("section-{}-{page}", id.to_lowercase()), lang);
            let rows = w.env.state.borrow().option_rows.clone();
            let at = rows
                .iter()
                .position(|r| *r == w.env.state.borrow().option_id)
                .unwrap_or(0);
            if at + 1 >= rows.len() {
                break;
            }
            let before = w.env.state.borrow().scroll;
            for _ in 0..9 {
                w.key(gpu, "ArrowDown", "ArrowDown");
            }
            w.frames(gpu, 2);
            page += 1;
            if w.env.state.borrow().scroll == before && page > 1 {
                break;
            }
            assert!(page < 12, "{id}: too long");
        }
        // A second place's group: Look's end.
        if id == "Look" {
            let last = w.env.state.borrow().option_rows.last().cloned().unwrap();
            for _ in 0..80 {
                if w.env.state.borrow().option_id == last {
                    break;
                }
                w.key(gpu, "ArrowDown", "ArrowDown");
            }
            assert_ne!(w.env.state.borrow().option_also, "", "{last}");
            w.shot(gpu, "also-look", lang);
        }
        // Back to the home, on its tile.
        w.key(gpu, "Escape", "Escape");
        w.until(gpu, "the home again", |env| env.state.borrow().options_view == "home");
        assert_eq!(w.ui.focused(), Some(format!("Tile{i}").as_str()));
        if i + 1 < ids.len() {
            // On to the next tile (the grid's order).
            w.key(gpu, "Tab", "Tab");
            w.frames(gpu, 2);
        }
    }
}

#[test]
fn settings_drawn_at_every_shape() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        let shapes: &[[u32; 2]] = if lang == "en" {
            &[[1280, 720], [1688, 780], [780, 1688]]
        } else {
            &[[1280, 720]]
        };
        for &size in shapes {
            let wide = size == [1280, 720];
            for level in [Level::Basic, Level::Advanced] {
                settings_at(level, lang);
                let mut w = settings_window(&mut gpu, size);
                w.shot(&mut gpu, &format!("home-{}", format!("{level:?}").to_lowercase()), lang);
                if level == Level::Basic {
                    continue;
                }
                // What the find finds, and nothing.
                w.key(&mut gpu, "Slash", "/");
                w.typed(&mut gpu, if lang == "ja" { "音量" } else { "back" });
                w.until(&mut gpu, "results", |env| !env.state.borrow().found.is_empty());
                w.shot(&mut gpu, "find-results", lang);
                w.typed(&mut gpu, "zzqx");
                w.until(&mut gpu, "nothing found", |env| env.state.borrow().found.is_empty());
                w.shot(&mut gpu, "find-none", lang);
                drop(w);
                // The sections, from a fresh home.
                let mut w = settings_window(&mut gpu, size);
                let only: Option<&[&str]> = if wide {
                    None
                } else {
                    Some(&["Gameplay", "Look"])
                };
                sections(&mut gpu, &mut w, lang, only);
            }
        }
        // The start menu, its Settings choice focused.
        settings_at(Level::Basic, lang);
        let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
        let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
        ui.handle(UiEvent::Resize {
            size: [1280.0, 720.0],
            ratio: 1.0,
        });
        let mut w = Window {
            ui,
            env,
            size: [1280, 720],
            clip: None,
        };
        w.frames(&mut gpu, 30);
        w.key(&mut gpu, "ArrowDown", "ArrowDown");
        for _ in 0..4 {
            if w.ui.focused() == Some("Options") {
                break;
            }
            w.key(&mut gpu, "ArrowDown", "ArrowDown");
        }
        assert_eq!(w.ui.focused(), Some("Options"));
        w.shot(&mut gpu, "start", lang);
    }
    let _ = ddi_l10n::set_language("en");
}

/// The two clips (`DDI_SETTINGS_CLIP`): the start menu, Settings' home,
/// a section, Back to the home; and the find field typed into, a result
/// opened. Also what the settings shortcut may open from where: the
/// start menu, song select, not over Settings, a field typed into or a
/// control being bound (the Mac's menu item reads the same).
#[test]
fn the_walk_and_the_shortcut() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    settings_at(Level::Basic, "en");
    ddi_ui::screens::options::forget_last_section();
    let clip = std::env::var_os("DDI_SETTINGS_CLIP").map(PathBuf::from);
    let start_clip = |name: &str| {
        clip.as_ref().map(|d| {
            let dir = d.join(name);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("the clip's folder");
            (dir, 0)
        })
    };
    let songs = Songs::new(Vec::new());
    songs.skip_offer();
    let sound = Rc::new(RefCell::new(Player::with(
        Audio::silent(0.0),
        PreviewSong::bundled,
    )));
    let fold: ddi_ui::dev_widgets::FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    let (mut ui, env, _) = ddi_desktop::shell::library_ui("start", fold, sound, &songs);
    ui.handle(UiEvent::Resize {
        size: [1280.0, 720.0],
        ratio: 1.0,
    });
    let mut w = Window {
        ui,
        env,
        size: [1280, 720],
        clip: start_clip("walk"),
    };
    w.frames(&mut gpu, 45);
    // The start menu offers it: its Settings choice.
    assert!(w.ui.settings_available());
    w.key(&mut gpu, "ArrowDown", "ArrowDown");
    for _ in 0..4 {
        if w.ui.focused() == Some("Options") {
            break;
        }
        w.key(&mut gpu, "ArrowDown", "ArrowDown");
        w.frames(&mut gpu, 8);
    }
    w.frames(&mut gpu, 15);
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "the home", |env| {
        env.state.borrow().screen == "options" && env.state.borrow().options_view == "home"
    });
    // Open already: the shortcut does nothing.
    assert!(!w.ui.settings_available());
    assert!(!w.ui.open_settings(true));
    w.frames(&mut gpu, 30);
    w.key(&mut gpu, "ArrowRight", "ArrowRight");
    w.frames(&mut gpu, 20);
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "Look", |env| env.state.borrow().section == "Look"
        && env.state.borrow().options_view == "section");
    w.frames(&mut gpu, 30);
    for _ in 0..3 {
        w.key(&mut gpu, "ArrowDown", "ArrowDown");
        w.frames(&mut gpu, 10);
    }
    w.key(&mut gpu, "Escape", "Escape");
    w.until(&mut gpu, "the home again", |env| env.state.borrow().options_view == "home");
    assert_eq!(w.ui.focused(), Some("Tile1"));
    w.frames(&mut gpu, 30);
    // The find: typed, Down to its results, one opened.
    w.clip = start_clip("find");
    w.key(&mut gpu, "Slash", "/");
    w.frames(&mut gpu, 10);
    // Typing: the shortcut is the field's (nothing).
    assert!(!w.ui.settings_available());
    for c in ["r", "e", "v", "e", "r"] {
        w.typed(&mut gpu, c);
        w.frames(&mut gpu, 6);
    }
    w.until(&mut gpu, "Reverse found", |env| {
        env.state.borrow().found.first().map(String::as_str) == Some("Gameplay/reverse")
    });
    w.frames(&mut gpu, 20);
    w.key(&mut gpu, "ArrowDown", "ArrowDown");
    w.frames(&mut gpu, 15);
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "Reverse's row", |env| env.state.borrow().option_id == "reverse");
    w.frames(&mut gpu, 45);
    w.clip = None;
    // Out of Settings: song select, which offers it; Ctrl+Comma where the
    // shell sets it (Windows, Linux; macOS has the menu's ⌘, instead).
    w.key(&mut gpu, "Escape", "Escape");
    w.until(&mut gpu, "the home", |env| env.state.borrow().options_view == "home");
    w.key(&mut gpu, "Escape", "Escape");
    w.until(&mut gpu, "the start menu", |env| env.state.borrow().screen == "start");
    w.frames(&mut gpu, 20);
    w.key(&mut gpu, "ArrowUp", "ArrowUp");
    w.key(&mut gpu, "ArrowUp", "ArrowUp");
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "song select", |env| env.state.borrow().screen == "select");
    w.frames(&mut gpu, 30);
    assert!(w.ui.settings_available());
    w.ui.set_settings_key(ddi_ui::SettingsKey::Ctrl);
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    let mut comma = KeyEvent::down("Comma", ",");
    comma.modifiers = ctrl;
    w.ui.handle(UiEvent::Key(comma.clone()));
    w.until(&mut gpu, "Settings from song select", |env| {
        env.state.borrow().screen == "options"
    });
    w.key(&mut gpu, "Escape", "Escape");
    w.until(&mut gpu, "song select again", |env| env.state.borrow().screen == "select");
    // Typing in song select's search: not the shortcut's.
    w.key(&mut gpu, "Slash", "/");
    w.frames(&mut gpu, 2);
    assert!(!w.ui.settings_available());
    w.ui.handle(UiEvent::Key(comma));
    w.frames(&mut gpu, 10);
    assert_eq!(w.env.state.borrow().screen, "select");
    let _ = ddi_l10n::set_language("en");
}

/// The shortcut never during a play: not on its prompt nor while it plays;
/// on its results where the shell gives them Settings (as song select's
/// opens them).
#[test]
fn not_during_a_play_and_from_the_results() {
    use std::sync::atomic::Ordering;

    use ddi_desktop::play::Request;
    use ddi_desktop::play::host::{Device, Host};
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    const SIZE: [u32; 2] = [960, 540];
    let (device, queue) = gpu::device(&adapter).unwrap();
    let (mut ui, env) = common::ui::theme("select", common::ui::lowercase(), SIZE, false);
    ui.update(0.5);
    let mut host = Host::new(Rc::default(), None);
    let opened = Rc::new(std::cell::Cell::new(0));
    {
        let opened = opened.clone();
        host.settings = Some(Rc::new(move |_env, _cx| opened.set(opened.get() + 1)));
    }
    let clock = common::rig::fake_clock(&mut host);
    let formats = common::gpu::formats();
    let dev = || Device {
        device: &device,
        queue: &queue,
        formats,
    };
    let target = common::gpu::Target::new(&device, SIZE);
    Settings {
        announcer: None,
        ..Settings::load()
    }
    .save();
    assert!(ui.settings_available(), "song select offers it");
    *host.requested.borrow_mut() = Some(Request::song("beatucada", 2, true));
    let mut polls = 0;
    while !host.prompt_ready() {
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        ui.update(0.02);
        std::thread::sleep(std::time::Duration::from_millis(10));
        polls += 1;
        assert!(polls < 2000, "never ready: {:?}", host.prompt_waiting());
    }
    ui.update(0.3);
    assert!(!ui.settings_available(), "not on a play's prompt");
    assert!(!ui.open_settings(true));
    common::ui::key(&mut ui, "Enter", "Enter");
    let mut polls = 0;
    while !host.playing() {
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        ui.update(0.02);
        polls += 1;
        assert!(polls < 2000, "never played");
    }
    let mut frames = 0;
    while host.playing() {
        let now = clock.fetch_add(1_000_000_000 / 60, Ordering::SeqCst) + 1_000_000_000 / 60;
        common::rig::draw(&mut host, &dev(), &target, &mut ui, &env, now);
        if frames % 120 == 0 {
            assert!(!ui.settings_available(), "not during a play");
        }
        frames += 1;
        assert!(frames < 60 * 300, "the play never ended");
    }
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    // The results, once settled: Settings, as the shell gives them.
    for _ in 0..600 {
        if env.state.borrow().screen == "results" && ui.settings_available() {
            break;
        }
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        ui.update(0.02);
    }
    assert_eq!(env.state.borrow().screen, "results");
    assert!(ui.settings_available());
    assert!(ui.open_settings(true));
    assert_eq!(opened.get(), 1);
}

/// Round ST1b's pictures (`DDI_OFFSCREEN_PPM`): the start menu with
/// Freeplay and Battle at a wide window and an upright phone, the Battle
/// home, Settings' home and its Battle section, in English and Japanese;
/// and the Battle names checked on the screens.
#[test]
fn the_modes_named() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        settings_at(Level::Advanced, lang);
        let (freeplay, battle) = if lang == "en" {
            ("Freeplay", "Battle")
        } else {
            ("フリープレイ", "バトル")
        };
        assert_eq!(ddi_l10n::msg::start::singleplayer().as_str(), freeplay);
        assert_eq!(ddi_l10n::msg::start::multiplayer_open().as_str(), battle);
        assert_eq!(ddi_l10n::msg::room::home_title().as_str(), battle);
        assert_eq!(ddi_l10n::msg::options::section_multiplayer().as_str(), battle);
        for size in [[1280, 720], [780, 1688]] {
            let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
            let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
            let ratio = if size[0] < size[1] { 2.0 } else { 1.0 };
            let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
            ui.handle(UiEvent::Resize { size: css, ratio });
            ui.set_design(ddi_ui::screens::design_for(&*env.look, css));
            let mut w = Window {
                ui,
                env,
                size,
                clip: None,
            };
            w.frames(&mut gpu, 40);
            w.key(&mut gpu, "ArrowDown", "ArrowDown");
            w.frames(&mut gpu, 10);
            assert!(w.ui.actor("Singleplayer").is_some());
            w.shot(&mut gpu, "start-freeplay", lang);
        }
        // The Battle home.
        let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
        let (mut ui, env, _) = ddi_desktop::shell::theme_ui("multiplayer", fold);
        ui.handle(UiEvent::Resize {
            size: [1280.0, 720.0],
            ratio: 1.0,
        });
        let mut w = Window {
            ui,
            env,
            size: [1280, 720],
            clip: None,
        };
        w.frames(&mut gpu, 40);
        w.shot(&mut gpu, "battle-home", lang);
        // Settings' home and its Battle section.
        let mut w = settings_window(&mut gpu, [1280, 720]);
        w.shot(&mut gpu, "settings-home", lang);
        for _ in 0..8 {
            if w.env.state.borrow().section == "Multiplayer" {
                break;
            }
            w.key(&mut gpu, "Tab", "Tab");
            w.frames(&mut gpu, 2);
        }
        w.key(&mut gpu, "Enter", "Enter");
        w.until(&mut gpu, "the Battle section", |env| {
            env.state.borrow().view_is_section("Multiplayer")
        });
        w.shot(&mut gpu, "settings-battle", lang);
        // A first heading with its room (Gameplay's, cut before in ja).
        w.key(&mut gpu, "Escape", "Escape");
        w.until(&mut gpu, "the home", |env| env.state.borrow().options_view == "home");
        for _ in 0..8 {
            if w.env.state.borrow().section == "Gameplay" {
                break;
            }
            w.key(&mut gpu, "Tab", "Tab");
            w.frames(&mut gpu, 2);
        }
        w.key(&mut gpu, "Enter", "Enter");
        w.until(&mut gpu, "Gameplay", |env| env.state.borrow().view_is_section("Gameplay"));
        w.shot(&mut gpu, "section-gameplay-0", lang);
    }
    let _ = ddi_l10n::set_language("en");
}

/// The theme's state on a section of Settings.
trait SectionView {
    fn view_is_section(&self, id: &str) -> bool;
}

impl SectionView for ddi_ui::screens::ThemeState {
    fn view_is_section(&self, id: &str) -> bool {
        self.options_view == "section" && self.section == id
    }
}
