//! The experimental settings screen (plan `ui-levels`, stage 4)
//! drawn offscreen on this machine's GPU as the desktop window draws it
//! (`--screen experimental`), wide and at a phone's sizes, in English and
//! Japanese: the warning first, a switch turned on (marked in gold, its
//! Reset on), the announcer's remarks chosen against the usual, and the
//! end of the page with Reset all and Forget this screen; then Options'
//! Interface at Advanced listing it under Troubleshooting. Skipped where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
//! (`experimental-<lang>-<w>x<h>-<part>.png`).

mod common;

use std::rc::Rc;

use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::Ui;
use ddi_ui::screens::{COMPACT, DESIGN};
use ddi_ui::state::settings::{Level, Settings};

#[test]
fn the_experimental_settings_draw_wide_and_on_a_phone() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = Gpu::new(device, queue, format);
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        for size in [[1280, 720], [390, 844]] {
            ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
            Settings {
                multiplayer_rules_first: true,
                language: Some(lang.into()),
                ..Settings::default()
            }
            .save();
            let compact = size[0] < 600 || size[1] < 480;
            let env = common::ui::env();
            let mut ui = Ui::new(if compact { COMPACT } else { DESIGN }, ddi_ui::TextMode::Own, false);
            ui.set_focus_ring(false);
            common::ui::resize(&mut ui, size);
            ui.push(ddi_desktop::shell::experimental_screen(&env));
            common::ui::frames(&mut ui, 0.5);
            assert_eq!(env.state.borrow().screen, "experimental");
            assert!(Settings::load().experimental_seen, "opening it marks it seen");
            let name = |part: &str| format!("experimental-{lang}-{}x{}-{part}.png", size[0], size[1]);
            let pixels = gpu.draw_offscreen(&mut ui, size, format);
            common::shot(&name("top"), &pixels, size);
            // Down to the page's last button: its end in view.
            let items = env.state.borrow().page_items.clone();
            assert!(items.contains(&"button:turn:rooms.rules_first".to_string()), "{items:?}");
            assert_eq!(items.last().map(String::as_str), Some("button:forget"));
            // The announcer's remarks (round E5b): "Against your usual"
            // chosen, marked, its Reset on.
            let hybrid = items
                .iter()
                .position(|i| i == "button:choice:announcer.remarks:hybrid")
                .expect("the remarks' choice");
            for _ in 0..=hybrid {
                if env.state.borrow().page_focus == hybrid as i32 {
                    break;
                }
                common::ui::key_step(&mut ui, "ArrowDown", "ArrowDown");
            }
            assert_eq!(env.state.borrow().page_focus, hybrid as i32);
            common::ui::key_step(&mut ui, "Enter", "Enter");
            common::ui::frames(&mut ui, 0.5);
            assert_eq!(
                Settings::load().announcer_remarks,
                ddi_ui::state::settings::AnnouncerRemarks::Hybrid
            );
            let pixels = gpu.draw_offscreen(&mut ui, size, format);
            common::shot(&name("remarks"), &pixels, size);
            // Desktop's cache size: its choices and Clear now, in view.
            let clear = items.iter().position(|i| i == "button:clear-cache").expect("Clear now");
            assert!(items.contains(&"button:size:cache.cap:4".to_string()), "{items:?}");
            for _ in 0..=clear {
                if env.state.borrow().page_focus == clear as i32 {
                    break;
                }
                common::ui::key_step(&mut ui, "ArrowDown", "ArrowDown");
            }
            assert_eq!(env.state.borrow().page_focus, clear as i32);
            common::ui::frames(&mut ui, 0.5);
            let pixels = gpu.draw_offscreen(&mut ui, size, format);
            common::shot(&name("cache"), &pixels, size);
            for _ in 0..items.len() {
                if env.state.borrow().page_focus == items.len() as i32 - 1 {
                    break;
                }
                common::ui::key_step(&mut ui, "ArrowDown", "ArrowDown");
            }
            assert_eq!(env.state.borrow().page_focus, items.len() as i32 - 1);
            common::ui::frames(&mut ui, 0.5);
            let pixels = gpu.draw_offscreen(&mut ui, size, format);
            common::shot(&name("end"), &pixels, size);
        }
    }
    // Options' Interface at Advanced, the row under Troubleshooting.
    assert!(ddi_l10n::set_language("en"));
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    Settings {
        level: Level::Advanced,
        experimental_seen: true,
        multiplayer_rules_first: true,
        ..Settings::default()
    }
    .save();
    let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
    let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
    common::ui::resize(&mut ui, [1280, 720]);
    ddi_ui::screens::options::forget_last_section();
    let (screen, _shared) = ddi_desktop::options::screen(&env, None, None);
    common::ui::push_settings(&mut ui, screen);
    common::ui::frames(&mut ui, 0.5);
    let sections = env.state.borrow().option_sections.clone();
    let at = sections.iter().position(|s| s == "General").expect("General");
    for _ in 0..at {
        common::ui::key_step(&mut ui, "Tab", "Tab");
    }
    assert_eq!(env.state.borrow().section, "General");
    let rows = env.state.borrow().option_rows.clone();
    assert_eq!(rows.last().map(String::as_str), Some("experimental"), "{rows:?}");
    let mut moves = 0;
    while env.state.borrow().option_id != "experimental" {
        common::ui::key_step(&mut ui, "ArrowRight", "ArrowRight");
        moves += 1;
        assert!(moves <= rows.len(), "{rows:?}");
    }
    common::ui::frames(&mut ui, 0.5);
    let pixels = gpu.draw_offscreen(&mut ui, [1280, 720], format);
    common::shot("experimental-options-general.png", &pixels, [1280, 720]);
    // Its Open: the screen over Options, and Back to Options.
    common::ui::key_step(&mut ui, "Enter", "Enter");
    common::ui::frames(&mut ui, 0.5);
    assert_eq!(env.state.borrow().screen, "experimental");
    common::ui::key_step(&mut ui, "Escape", "Escape");
    common::ui::frames(&mut ui, 0.5);
    assert_eq!(env.state.borrow().section, "General");
}
