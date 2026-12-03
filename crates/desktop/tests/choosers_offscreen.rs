//! Options' choosers (`docs/plans/ui-levels.md`, stage 5), the real screen
//! on the player's settings drawn offscreen on this machine's GPU as the
//! desktop window draws it: each chooser opened from its row by Enter on
//! a wide screen and on a phone held sideways and upright, in English and
//! Japanese, over the whole area between the header and the footer (the
//! field preview covered and not drawn), its stills filling in as the
//! stills' preview draws them and its live tiles moving (waited for as a
//! state, never a time), the focus moved (Arrows' live tile with it), and
//! Escape leaving with nothing changed. Skipped
//! where there is no GPU adapter (CI). `DDI_OFFSCREEN_PPM=<dir>` keeps the
//! pictures (`chooser-<row>-<lang>-<w>x<h>-<part|full|moved>.png`).

mod common;

use std::rc::Rc;

use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::event::{KeyEvent, UiEvent};
use ddi_ui::state::settings::Settings;
use ddi_ui::{Ui, UiRequest};

/// The choosers built, by the section and the row that open them.
const CHOOSERS: [(&str, &str); 14] = [
    ("Look", "noteskin"),
    ("Look", "skin.Colors"),
    // Where pump skins are there to choose (none is bundled).
    ("Look", "pump_noteskin"),
    ("Look", "bg_brightness"),
    ("Look", "generated_background"),
    ("Look", "generated_palette"),
    ("Gameplay", "at_once"),
    ("Gameplay", "cut"),
    ("Gameplay", "no_holds"),
    ("Gameplay", "appearance"),
    ("Gameplay", "lane_cover"),
    ("Look", "ddi.words"),
    // Where the platform shows the touch rows.
    ("Controls", "touch_controls"),
    ("General", "cursor_style"),
];

/// How many of a chooser's tiles move (its entry's `Liveness`), and how
/// many of them the shell draws (the cursor's are the 2D pass's).
fn live_tiles(row: &str, tiles: usize) -> (usize, usize) {
    match row {
        "noteskin" | "pump_noteskin" | "appearance" | "generated_background"
        | "generated_palette" => (1, 1),
        "skin.Colors" | "lane_cover" => (tiles, tiles),
        // A phone's screen with its touch controls (round PX-G).
        "touch_controls" => (1, 1),
        "cursor_style" => (1, 0),
        _ => (0, 0),
    }
}

#[test]
fn choosers_open_fill_in_and_leave_nothing_changed() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = Gpu::new(device, queue, format);
    // A wide window, and a phone held sideways and upright (at twice its
    // pixels).
    let only = std::env::var("DDI_CHOOSER_ONLY").ok();
    // The phrases' mark, for pictures of both (`DDI_CHOOSER_MARK=outline`).
    if let Ok(mark) = std::env::var("DDI_CHOOSER_MARK") {
        use ddi_ui::screens::options_choosers::{PhraseMark, set_phrase_mark};
        set_phrase_mark(match mark.as_str() {
            "outline" => PhraseMark::Outline,
            _ => PhraseMark::Darken,
        });
    }
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        for (size, ratio) in [([1280, 720], 1.0), ([1688, 780], 2.0), ([780, 1688], 2.0)] {
            ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
            // At Advanced: every row with a chooser shows.
            let settings = Settings {
                language: Some(lang.into()),
                level: ddi_ui::state::settings::Level::Advanced,
                ..Settings::default()
            };
            settings.save();
            let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
            let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
            // CSS pixels, at the ratio (the picture is the physical size).
            let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
            ui.handle(UiEvent::Resize { size: css, ratio });
            // A phone's layout is the web's: its design, as the web picks it.
            ui.set_design(ddi_ui::screens::design_for(&*env.look, css));
            ddi_ui::screens::options::forget_last_section();
            let (screen, shared) = ddi_desktop::options::screen(&env, None, None);
            common::ui::push_settings(&mut ui, screen);
            let apply = |gpu: &mut Gpu, requests: Vec<UiRequest>| {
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
            };
            let tick = |ui: &mut Ui, gpu: &mut Gpu| {
                ui.update(1.0 / 60.0);
                apply(gpu, ui.take_requests());
                if let Some(s) = shared.take_edited() {
                    gpu.field.set_settings(&s);
                }
                gpu.draw_offscreen(ui, size, format)
            };
            let key = |ui: &mut Ui, gpu: &mut Gpu, code: &str| {
                apply(
                    gpu,
                    ui.handle(UiEvent::Key(KeyEvent::down(code, code))).requests,
                );
                apply(
                    gpu,
                    ui.handle(UiEvent::Key(KeyEvent::up(code, code))).requests,
                );
                tick(ui, gpu);
            };
            // Waits for `done`, a frame at a time (the skins are read on
            // threads): a state, never a time.
            // A load that fails ends it at once, saying why
            // (`common::check_skin`).
            let wait = |ui: &mut Ui, gpu: &mut Gpu, what: &str, done: &dyn Fn(&Gpu) -> bool| {
                let (mut frames, mut read) = (0, false);
                while !done(gpu) {
                    tick(ui, gpu);
                    frames += 1;
                    common::check_skin(gpu, &mut read, what, frames);
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            };
            // The skin read once: the Preview opened (round ST2: the field
            // preview shows only there), waited for, closed.
            key(&mut ui, &mut gpu, "KeyP");
            wait(&mut ui, &mut gpu, "Infinito in the preview", &|g| {
                g.field.skin_name().as_deref() == Some("Infinito") && !g.field.reading()
            });
            key(&mut ui, &mut gpu, "Escape");
            let before = Settings::load();
            let shape = format!("{}x{}", size[0], size[1]);
            for (section, row) in CHOOSERS {
                if only.as_deref().is_some_and(|o| o != row) {
                    continue;
                }
                // To the section by Tab, to the row by Down.
                for _ in 0..16 {
                    if env.state.borrow().section == section {
                        break;
                    }
                    key(&mut ui, &mut gpu, "Tab");
                }
                assert_eq!(env.state.borrow().section, section);
                let rows = env.state.borrow().option_rows.clone();
                let at = rows.iter().position(|r| r == row);
                if at.is_none() && (row.starts_with("touch") || row == "pump_noteskin") {
                    continue;
                }
                let at = at.unwrap_or_else(|| panic!("{row} in {section}: {rows:?}"));
                let from = rows
                    .iter()
                    .position(|r| *r == env.state.borrow().option_id)
                    .unwrap_or(0);
                for _ in at..from {
                    key(&mut ui, &mut gpu, "ArrowLeft");
                }
                for _ in from..at {
                    key(&mut ui, &mut gpu, "ArrowRight");
                }
                assert_eq!(env.state.borrow().option_id, row);
                let value = env.state.borrow().value.clone();
                key(&mut ui, &mut gpu, "Enter");
                let chooser = env.state.borrow().chooser.clone();
                let chooser = chooser.unwrap_or_else(|| panic!("{row}'s chooser"));
                assert!(chooser.rows.iter().any(|r| r == row), "{chooser:?}");
                for _ in 0..12 {
                    tick(&mut ui, &mut gpu);
                }
                // The field preview covered: nowhere, nothing drawn.
                assert!(!gpu.field.shown(), "{row}");
                // Its live tiles: Arrows' focused one, every Note colors
                // tile, ... ([`live_tiles`]).
                let (live, drawn_live) = live_tiles(row, chooser.tiles.len());
                let name = |part: &str| format!("chooser-{row}-{lang}-{shape}-{part}.png");
                let state = env.state.clone();
                let drawn = move || state.borrow().chooser.as_ref().map_or(0, |c| c.drawn);
                // Part-filled: as it opens, before its stills are all in.
                if drawn() < chooser.tiles.len() {
                    let pixels = tick(&mut ui, &mut gpu);
                    common::shot(&name("part"), &pixels, size);
                }
                let all = chooser.tiles.len();
                let state = env.state.clone();
                wait(&mut ui, &mut gpu, row, &move |_| {
                    state
                        .borrow()
                        .chooser
                        .as_ref()
                        .is_some_and(|c| c.drawn == all)
                });
                let state = env.state.clone();
                wait(&mut ui, &mut gpu, "the live tiles", &move |_| {
                    state
                        .borrow()
                        .chooser
                        .as_ref()
                        .is_some_and(|c| c.live == live)
                });
                assert_eq!(gpu.chooser.live(), drawn_live, "{row}");
                for _ in 0..20 {
                    tick(&mut ui, &mut gpu);
                }
                let pixels = tick(&mut ui, &mut gpu);
                common::shot(&name("full"), &pixels, size);
                // The focus moved (Arrows' live tile with it).
                let focus = env.state.borrow().chooser.as_ref().map(|c| c.focus);
                key(&mut ui, &mut gpu, "ArrowRight");
                let moved = env.state.borrow().chooser.as_ref().map(|c| c.focus);
                if all > 1 {
                    assert_ne!(focus, moved, "{row}");
                }
                let state = env.state.clone();
                wait(&mut ui, &mut gpu, "the live tiles", &move |_| {
                    state
                        .borrow()
                        .chooser
                        .as_ref()
                        .is_some_and(|c| c.live == live)
                });
                assert!(!gpu.field.shown(), "{row}");
                for _ in 0..20 {
                    tick(&mut ui, &mut gpu);
                }
                let pixels = tick(&mut ui, &mut gpu);
                common::shot(&name("moved"), &pixels, size);
                // Escape: closed, the row as it was, nothing stored.
                key(&mut ui, &mut gpu, "Escape");
                for _ in 0..12 {
                    tick(&mut ui, &mut gpu);
                }
                assert!(env.state.borrow().chooser.is_none(), "{row}");
                // The cards again (no field preview beside them: round
                // ST2), the live tiles let go.
                assert!(!gpu.field.shown(), "{row}");
                assert_eq!(gpu.chooser.live(), 0, "{row}");
                // Their skins let go too, within a few frames: the stills'
                // preview's alone may stay, the cards' stills' (one copy,
                // shared: `ddi_render::skin_store`).
                for _ in 0..30 {
                    if gpu.chooser.skins_held() <= 1 {
                        break;
                    }
                    tick(&mut ui, &mut gpu);
                }
                assert!(
                    gpu.chooser.skins_held() <= 1,
                    "{row}: skins held after it closed"
                );
                assert_eq!(env.state.borrow().option_id, row);
                assert_eq!(env.state.borrow().value, value);
                assert_eq!(Settings::load(), before, "{row}");
            }
        }
    }
}

/// What the choosers cost on this machine's GPU (round CH3), and the
/// frames of two clips: opt-in, `DDI_CHOOSER_COSTS=1 cargo test --release
/// -p ddi-desktop --test choosers_offscreen costs -- --ignored
/// --nocapture`. For each chooser with stills drawn by the field preview
/// and each shape: the time from Enter to its last still (and the frames
/// and the longest of them), then a frame's cost with its live tiles
/// moving against Options idle with the chooser closed (a frame: the UI
/// updated, drawn, submitted and waited for). `DDI_CHOOSER_CLIPS=<dir>`
/// writes the frames of Note colors moving and of Arrows' focus moving
/// across three tiles, at 30 a second, for `ffmpeg` to make the clips.
#[test]
#[ignore = "opt-in: measures"]
fn costs() {
    use std::time::Instant;
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = Gpu::new(device, queue, format);
    let clips = std::env::var_os("DDI_CHOOSER_CLIPS").map(std::path::PathBuf::from);
    // `DDI_SKIN_SHARING=0`: each renderer its own copy of a skin's
    // textures, as before round CH4 (the costs both ways).
    let sharing = std::env::var("DDI_SKIN_SHARING").map_or(true, |v| v != "0");
    ddi_render::skin_store::set_sharing(sharing);
    println!("skins' textures shared: {sharing}");
    assert!(ddi_l10n::set_language("en"));
    for (size, ratio) in [([1280, 720], 1.0), ([1688, 780], 2.0), ([780, 1688], 2.0)] {
        ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
        Settings {
            level: ddi_ui::state::settings::Level::Advanced,
            ..Settings::default()
        }
        .save();
        let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
        let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
        let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
        ui.handle(UiEvent::Resize { size: css, ratio });
        ui.set_design(ddi_ui::screens::design_for(&*env.look, css));
        ddi_ui::screens::options::forget_last_section();
        let (screen, shared) = ddi_desktop::options::screen(&env, None, None);
        common::ui::push_settings(&mut ui, screen);
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("costs"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let apply = |gpu: &mut Gpu, requests: Vec<UiRequest>| {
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
        };
        // A frame, timed: updated, drawn, submitted and done on the GPU.
        let frame = |ui: &mut Ui, gpu: &mut Gpu| {
            let t = Instant::now();
            ui.update(1.0 / 60.0);
            apply(gpu, ui.take_requests());
            if let Some(s) = shared.take_edited() {
                gpu.field.set_settings(&s);
            }
            gpu.draw(ui, &view, size);
            let _ = gpu.device.poll(wgpu::PollType::wait_indefinitely());
            t.elapsed().as_secs_f64() * 1000.0
        };
        let key = |ui: &mut Ui, gpu: &mut Gpu, code: &str| {
            for e in [KeyEvent::down(code, code), KeyEvent::up(code, code)] {
                apply(gpu, ui.handle(UiEvent::Key(e)).requests);
            }
        };
        let until = |ui: &mut Ui, gpu: &mut Gpu, done: &dyn Fn(&Gpu) -> bool| {
            let (mut frames, mut read) = (0, false);
            while !done(gpu) {
                frame(ui, gpu);
                frames += 1;
                common::check_skin(gpu, &mut read, "the costs' state", frames);
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        };
        key(&mut ui, &mut gpu, "KeyP");
        until(&mut ui, &mut gpu, &|g| {
            g.field.skin_name().as_deref() == Some("Infinito") && !g.field.reading()
        });
        key(&mut ui, &mut gpu, "Escape");
        // Options idle (and its renderers made ahead), the baseline.
        for _ in 0..90 {
            frame(&mut ui, &mut gpu);
        }
        let stats = |v: &[f64]| {
            let mut s = v.to_vec();
            s.sort_by(f64::total_cmp);
            let mean = s.iter().sum::<f64>() / s.len().max(1) as f64;
            (mean, s[s.len() * 95 / 100], s[s.len() - 1])
        };
        let idle: Vec<f64> = (0..120).map(|_| frame(&mut ui, &mut gpu)).collect();
        let (m, p, x) = stats(&idle);
        let shape = format!("{}x{}", size[0], size[1]);
        println!("{shape} options idle: mean {m:.2} ms, p95 {p:.2}, max {x:.2}");
        let only = std::env::var("DDI_CHOOSER_ONLY").ok();
        for (section, row) in [
            ("Look", "noteskin"),
            ("Look", "skin.Colors"),
            ("Gameplay", "at_once"),
            ("Gameplay", "appearance"),
            ("Gameplay", "lane_cover"),
            ("Look", "generated_background"),
            ("Look", "generated_palette"),
            ("General", "cursor_style"),
            // Round PX-G: a phone's screen; a chart beside its version.
            ("Controls", "touch_controls"),
            ("Songs", "simplify_onigiri"),
            ("Songs", "convert_pump_single"),
            ("Songs", "simplify_center"),
        ] {
            if only.as_deref().is_some_and(|o| !o.split(',').any(|o| o == row)) {
                continue;
            }
            for _ in 0..16 {
                if env.state.borrow().section == section {
                    break;
                }
                key(&mut ui, &mut gpu, "Tab");
                frame(&mut ui, &mut gpu);
            }
            let rows = env.state.borrow().option_rows.clone();
            // A row the platform does not show (the touch rows).
            let Some(at) = rows.iter().position(|r| r == row) else {
                println!("{row}: not shown here");
                continue;
            };
            let from = rows
                .iter()
                .position(|r| *r == env.state.borrow().option_id)
                .unwrap_or(0);
            for _ in at..from {
                key(&mut ui, &mut gpu, "ArrowLeft");
            }
            for _ in from..at {
                key(&mut ui, &mut gpu, "ArrowRight");
            }
            for _ in 0..30 {
                frame(&mut ui, &mut gpu);
            }
            // Opened: to its last still.
            let opened = Instant::now();
            key(&mut ui, &mut gpu, "Enter");
            let mut frames = Vec::new();
            let all = |e: &ddi_ui::screens::Env| {
                e.state
                    .borrow()
                    .chooser
                    .as_ref()
                    .is_some_and(|c| c.drawn == c.tiles.len())
            };
            frames.push(frame(&mut ui, &mut gpu));
            while !all(&env) {
                frames.push(frame(&mut ui, &mut gpu));
                assert!(
                    frames.len() < common::SKIN_FRAMES,
                    "{row}'s stills: {}",
                    common::skin_trouble()
                );
            }
            let fill = opened.elapsed().as_secs_f64() * 1000.0;
            let longest = frames.iter().copied().fold(0.0, f64::max);
            let live = live_tiles(row, env.state.borrow().chooser.as_ref().map_or(0, |c| c.tiles.len())).0;
            let lived = Instant::now();
            while env
                .state
                .borrow()
                .chooser
                .as_ref()
                .is_some_and(|c| c.live < live)
            {
                frame(&mut ui, &mut gpu);
            }
            let to_live = lived.elapsed().as_secs_f64() * 1000.0;
            for _ in 0..30 {
                frame(&mut ui, &mut gpu);
            }
            let open: Vec<f64> = (0..120).map(|_| frame(&mut ui, &mut gpu)).collect();
            let (m, p, x) = stats(&open);
            let held = ddi_render::skin_store::stats(&gpu.device);
            println!(
                "{shape} {row}: last still {fill:.0} ms over {} frames, longest {longest:.1} ms; \
                 live in {to_live:.0} ms more; then {live} live: mean {m:.2} ms, p95 {p:.2}, max {x:.2}; \
                 skins held {} ({:.0} MB, {} renderers)",
                frames.len(),
                held.skins,
                held.bytes as f64 / 1e6,
                held.users
            );
            // The clips, at 1280×720: Note colors moving, Arrows' focus
            // moving across three tiles.
            if let Some(dir) = clips.as_ref().filter(|_| size == [1280, 720]) {
                let (name, steps) = match row {
                    "skin.Colors" => ("colors", 0),
                    "noteskin" => ("arrows", 3),
                    "generated_background" => ("generated", 2),
                    "appearance" => ("appearance", 2),
                    "cursor_style" => ("cursor", 0),
                    "touch_controls" => ("touch", 2),
                    _ => ("", 0),
                };
                if !name.is_empty() {
                    let out = dir.join(name);
                    std::fs::create_dir_all(&out).unwrap();
                    let mut n = 0;
                    for step in 0..=steps {
                        if step > 0 {
                            key(&mut ui, &mut gpu, "ArrowRight");
                        }
                        // Two seconds a tile (three for Note colors), at 30.
                        let length = if steps == 0 { 180 } else { 120 };
                        for f in 0..length {
                            frame(&mut ui, &mut gpu);
                            if f % 2 == 1 {
                                let pixels = gpu.draw_offscreen(&mut ui, size, format);
                                let path = out.join(format!("{n:04}.png"));
                                image::save_buffer(
                                    path,
                                    &pixels,
                                    size[0],
                                    size[1],
                                    image::ColorType::Rgba8,
                                )
                                .unwrap();
                                n += 1;
                            }
                        }
                    }
                }
            }
            key(&mut ui, &mut gpu, "Escape");
            for _ in 0..30 {
                frame(&mut ui, &mut gpu);
            }
        }
    }
}
