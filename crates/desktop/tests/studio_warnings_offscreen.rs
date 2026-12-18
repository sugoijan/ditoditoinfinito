//! The announcer studio's rows of a line's moment and its warnings of
//! what a pack's script changes (round S7b, plan `announcer-revamp`,
//! section 2.12), drawn offscreen on this machine's GPU as the desktop
//! window draws the page, in English and Japanese, on the sample of a
//! pack whose script changes them (`sample::studio_marked`): each zone
//! with a warning scrolled into view. Skipped where there is no GPU
//! adapter (CI). `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
//! (`studio-warnings-<lang>-<line>.png`).

mod common;

use std::rc::Rc;

use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::Ui;
use ddi_ui::screens::data::Platform;
use ddi_ui::screens::{DESIGN, Env};
use ddi_ui::state::settings::Settings;

fn env() -> Env {
    let mut env = Env::new(
        Rc::new(ddi_theme::Infinito::new()),
        Rc::new(|s: &str| s.to_string()),
    );
    env.platform = Platform::Desktop;
    env.reduced_motion.set(true);
    env
}

fn frames(ui: &mut Ui, n: usize) {
    for _ in 0..n {
        ui.update(1.0 / 60.0);
    }
}

#[test]
fn the_studio_warns_of_a_packs_classes_senses_and_long_takes() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = Gpu::new(device, queue, format);
    let size = [1280, 720];
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
        Settings {
            language: Some(lang.into()),
            ..Settings::default()
        }
        .save();
        let env = env();
        let mut ui = Ui::new(DESIGN, ddi_ui::TextMode::Own, false);
        ui.set_focus_ring(false);
        common::ui::resize(&mut ui, size);
        ui.push(ddi_ui::screens::sample::studio_marked_screen(&env));
        frames(&mut ui, 30);
        let items = env.state.borrow().page_items.clone();
        // Each zone with a warning: its Add button focused, the page
        // scrolled to it.
        for (folder, name) in [
            ("gameplay 200 combo", "take-sense"),
            ("gameplay combo stopped", "class-lower"),
            ("gameplay life lost", "class-higher-long-urgent"),
            ("gameplay comment good", "sense-praise"),
            ("gameplay lamp full combo", "reaches-landing"),
        ] {
            let button = format!("button:add:{folder}");
            let at = items
                .iter()
                .position(|i| *i == button)
                .unwrap_or_else(|| panic!("{button} not in {items:?}"));
            for _ in 0..items.len() {
                let focus = env.state.borrow().page_focus;
                if focus == at as i32 {
                    break;
                }
                let key = if focus < at as i32 { "ArrowDown" } else { "ArrowUp" };
                common::ui::key_step(&mut ui, key, key);
            }
            assert_eq!(env.state.borrow().page_focus, at as i32, "{folder}");
            frames(&mut ui, 30);
            let pixels = gpu.draw_offscreen(&mut ui, size, format);
            assert!(pixels.chunks(4).any(|p| p[0] != pixels[0]), "{folder}: drawn");
            common::shot(&format!("studio-warnings-{lang}-{name}.png"), &pixels, size);
        }
    }
    assert!(ddi_l10n::set_language("en"));
}
