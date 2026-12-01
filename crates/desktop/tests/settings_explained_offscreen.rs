//! Settings' Explained choosers, its last picture choosers and its lists
//! and actions (round ST5, `docs/plans/ui-levels.md`, section 25) as the
//! desktop window draws them, offscreen on this machine's GPU, with no
//! sound device: every Explained chooser and every new picture chooser at
//! 1280×720 in English (under DDI, then under StepMania's rules and
//! Dancing☆Onigiri's for their own rows), four of them in Japanese and at
//! 1688×780 and 780×1688, each list or action opened from its card, and
//! each section's cards at both levels. Each picture waits for its state
//! (the chooser's tiles drawn, its stills in), never for a number of
//! frames. Skipped where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures; `DDI_ST5_CLIP=<dir>` the
//! clips' frames (`<clip>/<n>.png`, 30 a second); `DDI_ST5_COSTS=1`
//! prints the costs table's desktop column; `DDI_ST5_QUICK=1` English at
//! 1280×720 alone.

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

    /// The chooser open, every tile drawn (its live ones moving).
    fn open_drawn(&mut self, gpu: &mut Gpu) {
        self.until(gpu, "the chooser drawn", |env| {
            let st = env.state.borrow();
            match (&st.dial, &st.chooser) {
                (Some(d), _) => d.drawn,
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

/// The rules the settings play under, so that each ruleset's own rows show.
#[derive(Clone, Copy, PartialEq)]
enum Rules {
    Ddi,
    StepMania,
    Danoni,
}

fn settings_at(level: Level, lang: &str, rules: Rules) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let mut settings = Settings {
        level,
        language: Some(lang.into()),
        ..Settings::default()
    };
    match rules {
        Rules::Ddi => {}
        Rules::StepMania => settings.ruleset = "itg".into(),
        Rules::Danoni => settings.ruleset_mode = ddi_engine::rules::presets::RulesetMode::AllDanoni,
    }
    // The chat's rows show where the chat is on; the dancing hand's where
    // it is.
    settings.twitch_chat = ddi_chat::Level::Messages;
    settings.dancing_hand = true;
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
    // A controller connected, so that its rows (its Button hints among
    // them) show.
    let pad = ddi_engine::ConnectedPad {
        vendor_product: None,
        id: "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)".into(),
        index: 0,
        standard: true,
    };
    w.shared.set_pads(vec![pad], &mut w.ui);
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
    panic!("never reached {id}");
}

/// What round ST5 gave row `id`: an Explained chooser, a picture chooser,
/// or its lists and actions opened from its card.
fn kind_of(id: &str) -> Option<&'static str> {
    if ddi_ui::screens::options_explained::diagram(id).is_some() {
        Some("explained")
    } else if ddi_ui::screens::options_pictures::is_picture(id) {
        Some("pictures")
    } else {
        None
    }
}

/// Opens row `id`'s card (Enter): whether something opened, drawn.
fn open(gpu: &mut Gpu, w: &mut Window, id: &str) -> bool {
    to_row(gpu, w, id);
    w.key(gpu, "Enter", "Enter");
    for _ in 0..30 {
        if w.env.state.borrow().chooser.is_some() {
            break;
        }
        w.tick(gpu);
    }
    if w.env.state.borrow().chooser.is_none() {
        return false;
    }
    w.open_drawn(gpu);
    true
}

fn close(gpu: &mut Gpu, w: &mut Window) {
    w.key(gpu, "Escape", "Escape");
    w.until(gpu, "closed", |env| {
        let st = env.state.borrow();
        st.chooser.is_none() && st.dial.is_none()
    });
    gone(gpu, w);
}

/// Frames until the chooser's layer has left.
fn gone(gpu: &mut Gpu, w: &mut Window) {
    for _ in 0..common::SKIN_FRAMES {
        if !w.ui.layers().iter().any(|l| l.name == "chooser") {
            return;
        }
        w.tick(gpu);
    }
    panic!("the chooser's layer never left");
}

/// The five shown in Japanese and on phones too: Timing difficulty,
/// Charts, Points, Turn and Scroll action.
const FOUR: [&str; 5] = ["ddi.difficulty", "host.charts", "host.points", "turn", "scroll_action"];

#[test]
fn explained_and_picture_choosers() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    let quick = std::env::var_os("DDI_ST5_QUICK").is_some();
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
            for rules in [Rules::Ddi, Rules::StepMania, Rules::Danoni] {
                if !all && rules != Rules::Ddi {
                    continue;
                }
                settings_at(Level::Advanced, lang, rules);
                let w0 = settings_window(&mut gpu, size);
                let ids = w0.env.state.borrow().option_sections.clone();
                drop(w0);
                for section in &ids {
                    let mut w = settings_window(&mut gpu, size);
                    open_section(&mut gpu, &mut w, section);
                    let rows = w.env.state.borrow().option_rows.clone();
                    let mut done: Vec<String> = Vec::new();
                    for id in rows {
                        if done.contains(&id) || seen.iter().any(|(_, s)| *s == id) && all {
                            continue;
                        }
                        done.push(id.clone());
                        let Some(kind) = kind_of(&id) else {
                            continue;
                        };
                        if !all && !FOUR.contains(&id.as_str()) {
                            continue;
                        }
                        if !open(&mut gpu, &mut w, &id) {
                            continue;
                        }
                        w.shot(&mut gpu, &format!("{kind}-{}", id.replace('.', "-")), lang);
                        if all {
                            seen.push((kind, id.clone()));
                        }
                        close(&mut gpu, &mut w);
                    }
                }
            }
        }
        if quick {
            break;
        }
    }
    let _ = ddi_l10n::set_language("en");
    println!(
        "opened: {}",
        seen.iter().map(|(k, i)| format!("{k} {i}")).collect::<Vec<_>>().join(", ")
    );
    for want in ["ddi.difficulty", "turn", "host.points", "judge", "danoni.range"] {
        assert!(seen.iter().any(|(_, s)| s == want), "{want} not opened: {seen:?}");
    }
}

/// Each card of lists and actions opened from its card (round ST5): a
/// card of several opens its panel (shot, then left by Escape); a card of
/// one opens what its action opens, shown where it is a dialog over
/// Settings (a question), never one that leaves Settings (a page, a
/// picker) nor one that does something at once (the sample, an export).
#[test]
fn lists_and_actions_opened_from_their_cards() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    settings_at(Level::Advanced, "en", Rules::Ddi);
    let w0 = settings_window(&mut gpu, [1280, 720]);
    let ids = w0.env.state.borrow().option_sections.clone();
    drop(w0);
    // A card of one action that opens a question over Settings.
    let questions = ["reset.settings", "reset.songs", "reset.everything"];
    let mut panels = Vec::new();
    for section in &ids {
        let mut w = settings_window(&mut gpu, [1280, 720]);
        open_section(&mut gpu, &mut w, section);
        let rows = w.env.state.borrow().option_rows.clone();
        let actions = w.env.state.borrow().cards.as_ref().map(|c| c.actions.clone()).unwrap_or_default();
        for (i, id) in rows.iter().enumerate() {
            if id.starts_with("advanced.changed.") || kind_of(id).is_some() {
                continue;
            }
            let buttons = actions.get(i).copied().unwrap_or(0);
            let question = questions.contains(&id.as_str());
            if buttons < 2 && !question {
                continue;
            }
            to_row(&mut gpu, &mut w, id);
            let before = w.ui.layers().len();
            w.key(&mut gpu, "Enter", "Enter");
            w.frames(&mut gpu, 20);
            if w.ui.layers().len() <= before {
                // Nothing opened over Settings (an action done at once).
                continue;
            }
            let top = w.ui.layers().last().map(|l| l.name.clone()).unwrap_or_default();
            w.shot(&mut gpu, &format!("things-{}", id.replace('.', "-")), "en");
            panels.push(format!("{id} ({top})"));
            w.key(&mut gpu, "Escape", "Escape");
            w.frames(&mut gpu, 30);
        }
    }
    println!("opened: {}", panels.join(", "));
    assert!(panels.iter().any(|p| p == "keys (chooser)"), "{panels:?}");
}

/// Each section's cards at both levels (English, 1280×720): the
/// Explained rows' and the new choosers' pictures on their cards.
#[test]
fn cards_at_both_levels() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    for level in [Level::Basic, Level::Advanced] {
        settings_at(level, "en", Rules::Ddi);
        let lv = format!("{level:?}").to_lowercase();
        let w0 = settings_window(&mut gpu, [1280, 720]);
        let ids = w0.env.state.borrow().option_sections.clone();
        drop(w0);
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

/// The clips (`DDI_ST5_CLIP`): an Explained chooser picked (Timing
/// difficulty: Right, Enter, Hard; then back to Normal), a card's lists and
/// actions opened and closed (Keyboard), and the four new choosers of
/// pictures with the focus moving (Background frame, Field + hand layout,
/// Opponents' fields, Chat style).
#[test]
fn clips() {
    let Some(clips) = std::env::var_os("DDI_ST5_CLIP").map(PathBuf::from) else {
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
    settings_at(Level::Advanced, "en", Rules::Ddi);
    // An Explained chooser picked.
    let mut w = settings_window(&mut gpu, [1280, 720]);
    open_section(&mut gpu, &mut w, "Gameplay");
    to_row(&mut gpu, &mut w, "ddi.difficulty");
    clip(&mut w, "explained-picked");
    w.frames(&mut gpu, 20);
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    w.frames(&mut gpu, 50);
    w.key(&mut gpu, "ArrowRight", "ArrowRight");
    w.frames(&mut gpu, 40);
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "closed", |env| env.state.borrow().chooser.is_none());
    w.frames(&mut gpu, 40);
    assert_eq!(w.env.state.borrow().value, "Hard");
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    w.frames(&mut gpu, 30);
    w.key(&mut gpu, "ArrowLeft", "ArrowLeft");
    w.frames(&mut gpu, 25);
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "closed", |env| env.state.borrow().chooser.is_none());
    w.frames(&mut gpu, 40);
    w.clip = None;
    // A card's lists and actions opened and closed.
    let mut w = settings_window(&mut gpu, [1280, 720]);
    open_section(&mut gpu, &mut w, "Controls");
    to_row(&mut gpu, &mut w, "keys");
    clip(&mut w, "list-opened");
    w.frames(&mut gpu, 20);
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    w.frames(&mut gpu, 40);
    w.key(&mut gpu, "ArrowRight", "ArrowRight");
    w.frames(&mut gpu, 30);
    w.key(&mut gpu, "ArrowLeft", "ArrowLeft");
    w.frames(&mut gpu, 30);
    w.key(&mut gpu, "Escape", "Escape");
    w.until(&mut gpu, "closed", |env| env.state.borrow().chooser.is_none());
    w.frames(&mut gpu, 40);
    w.clip = None;
    // The four choosers of pictures, the focus moving along each.
    for (section, id, name) in [
        ("Look", "background_frame", "pictures-background-frame"),
        ("Look", "hand_layout", "pictures-hand-layout"),
        ("Multiplayer", "opponent_fields", "pictures-opponent-fields"),
        ("Multiplayer", "chat_style", "pictures-chat-style"),
    ] {
        let mut w = settings_window(&mut gpu, [1280, 720]);
        open_section(&mut gpu, &mut w, section);
        to_row(&mut gpu, &mut w, id);
        clip(&mut w, name);
        w.frames(&mut gpu, 15);
        w.key(&mut gpu, "Enter", "Enter");
        w.open_drawn(&mut gpu);
        w.frames(&mut gpu, 40);
        for k in ["ArrowRight", "ArrowRight", "ArrowRight", "ArrowLeft"] {
            w.key(&mut gpu, k, k);
            w.frames(&mut gpu, 30);
        }
        w.key(&mut gpu, "Escape", "Escape");
        w.until(&mut gpu, "closed", |env| env.state.borrow().chooser.is_none());
        w.frames(&mut gpu, 25);
        w.clip = None;
    }
}

/// The costs table's desktop column (`DDI_ST5_COSTS=1`, printed): each
/// new chooser of pictures (and an Explained one and a card's actions)
/// opened, the time until it is drawn, its longest frame meanwhile, a
/// frame while it is open (mean, p95), at the three shapes.
#[test]
fn costs() {
    if std::env::var_os("DDI_ST5_COSTS").is_none() {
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
        settings_at(Level::Advanced, "en", Rules::Ddi);
        for (section, id) in [
            ("Look", "background_frame"),
            ("Look", "hand_layout"),
            ("Multiplayer", "opponent_fields"),
            ("Multiplayer", "chat_style"),
            ("Gameplay", "ddi.difficulty"),
            ("Controls", "keys"),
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
                println!(
                    "{}x{} {id} ({}): drawn in {:.3} s, longest frame {:.0} ms, open {:.1} ms (p95 {:.1})",
                    size[0],
                    size[1],
                    if round == 0 { "first" } else { "again" },
                    fill,
                    longest * 1000.0,
                    open.iter().sum::<f64>() / open.len() as f64,
                    open[open.len() * 95 / 100],
                );
                close(&mut gpu, &mut w);
            }
        }
    }
}
