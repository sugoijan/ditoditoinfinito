//! Options' choosers (`docs/plans/ui-levels.md`, stage 5), the real screen
//! on the player's settings drawn offscreen on this machine's GPU as the
//! desktop window draws it: each chooser opened from its row by Enter on
//! a wide screen and on a phone held sideways and upright, in English and
//! Japanese, its stills filling in as the stills' preview draws them
//! (waited for as a state, never a time), the focus moved with the field
//! preview following, and Escape leaving with nothing changed. Skipped
//! where there is no GPU adapter (CI). `DDI_OFFSCREEN_PPM=<dir>` keeps the
//! pictures (`chooser-<row>-<lang>-<w>x<h>-<part|full|moved>.png`).

mod common;

use std::rc::Rc;

use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::event::{KeyEvent, UiEvent};
use ddi_ui::state::settings::Settings;
use ddi_ui::{Ui, UiRequest};

/// The choosers built, by the section and the row that open them.
const CHOOSERS: [(&str, &str); 8] = [
    ("Arrows", "noteskin"),
    ("Arrows", "skin.Colors"),
    ("Backgrounds", "bg_brightness"),
    ("Play", "at_once"),
    ("Play", "cut"),
    ("Play", "no_holds"),
    ("Screen", "ddi.words"),
    // Where the platform shows the touch rows.
    ("Controls", "touch_controls"),
];

#[test]
fn choosers_open_fill_in_follow_and_leave_nothing_changed() {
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
            let settings = Settings {
                language: Some(lang.into()),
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
            let (screen, shared) = ddi_desktop::options::screen(&env, None, None);
            ui.push(screen);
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
            let wait = |ui: &mut Ui, gpu: &mut Gpu, what: &str, done: &dyn Fn(&Gpu) -> bool| {
                let mut frames = 0;
                while !done(gpu) {
                    tick(ui, gpu);
                    frames += 1;
                    assert!(frames < 100_000, "{what}");
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
            };
            wait(&mut ui, &mut gpu, "Infinito in the preview", &|g| {
                g.field.skin_name().as_deref() == Some("Infinito") && !g.field.reading()
            });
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
                if at.is_none() && row.starts_with("touch") {
                    continue;
                }
                let at = at.unwrap_or_else(|| panic!("{row} in {section}: {rows:?}"));
                let from = rows
                    .iter()
                    .position(|r| *r == env.state.borrow().option_id)
                    .unwrap_or(0);
                for _ in at..from {
                    key(&mut ui, &mut gpu, "ArrowUp");
                }
                for _ in from..at {
                    key(&mut ui, &mut gpu, "ArrowDown");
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
                // The field preview's skin in for the focused choice.
                wait(&mut ui, &mut gpu, "the preview's skin", &|g| {
                    g.field.ready()
                });
                for _ in 0..20 {
                    tick(&mut ui, &mut gpu);
                }
                let pixels = tick(&mut ui, &mut gpu);
                common::shot(&name("full"), &pixels, size);
                // The focus moved: the preview follows the next choice.
                let focus = env.state.borrow().chooser.as_ref().map(|c| c.focus);
                key(&mut ui, &mut gpu, "ArrowRight");
                let moved = env.state.borrow().chooser.as_ref().map(|c| c.focus);
                if all > 1 {
                    assert_ne!(focus, moved, "{row}");
                }
                wait(&mut ui, &mut gpu, "the preview's skin", &|g| {
                    g.field.ready()
                });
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
                assert_eq!(env.state.borrow().option_id, row);
                assert_eq!(env.state.borrow().value, value);
                assert_eq!(Settings::load(), before, "{row}");
            }
        }
    }
}
