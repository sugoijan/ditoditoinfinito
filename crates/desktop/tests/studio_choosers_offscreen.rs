//! The announcer studio's choosers of a line's class and sense and of a
//! take's sense (round S8, plan `announcer-revamp`, section 2.12), drawn
//! offscreen on this machine's GPU as the desktop window draws the page,
//! in English and Japanese, on the sample of a pack whose script changes
//! them (`sample::studio_marked`): combo stopped's zone with its choosers
//! (the details on), its class chooser open, a take's Tags dialog with
//! its sense, and the same zone with the details off (as before round
//! S8). Skipped where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures
//! (`studio-choosers-<lang>-<what>.png`).

mod common;

use std::rc::Rc;

use ddi_desktop::gpu::{self, Gpu};
use ddi_library::announcer::Line;
use ddi_ui::Ui;
use ddi_ui::screens::data::Platform;
use ddi_ui::screens::page::PageScreen;
use ddi_ui::screens::studio::{self, View};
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

/// The page of the marked sample with the details on or off, its button
/// `button` focused (the page scrolled to it).
fn page_at(env: &Env, details: bool, button: &str, size: [u32; 2]) -> Ui {
    let (draft, view, examples) = ddi_ui::screens::sample::studio_marked();
    let view = View { details, ..view };
    let mut ui = Ui::new(DESIGN, ddi_ui::TextMode::Own, false);
    ui.set_focus_ring(false);
    common::ui::resize(&mut ui, size);
    ui.push(PageScreen::new(
        env.clone(),
        studio::NAME,
        studio::doc(&draft, &view, &examples, env.platform),
    ));
    frames(&mut ui, 30);
    let items = env.state.borrow().page_items.clone();
    let at = items
        .iter()
        .position(|i| *i == button)
        .unwrap_or_else(|| panic!("{button} not in {items:?}"));
    for _ in 0..items.len() {
        let focus = env.state.borrow().page_focus;
        if focus == at as i32 {
            break;
        }
        let key = if focus < at as i32 {
            "ArrowDown"
        } else {
            "ArrowUp"
        };
        common::ui::key_step(&mut ui, key, key);
    }
    assert_eq!(env.state.borrow().page_focus, at as i32, "{button}");
    frames(&mut ui, 30);
    ui
}

#[test]
fn the_studio_chooses_a_lines_class_and_sense_and_a_takes_sense() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = Gpu::new(device, queue, format);
    let size = [1280, 720];
    let stopped = Line::ComboStopped.folder();
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
        Settings {
            language: Some(lang.into()),
            ..Settings::default()
        }
        .save();
        let env = env();
        let mut shoot = |ui: &mut Ui, name: &str| {
            let pixels = gpu.draw_offscreen(ui, size, format);
            assert!(pixels.chunks(4).any(|p| p[0] != pixels[0]), "{name}: drawn");
            common::shot(&format!("studio-choosers-{lang}-{name}.png"), &pixels, size);
        };
        // Combo stopped's zone with its choosers, the class's focused.
        let mut ui = page_at(&env, true, &format!("button:class:{stopped}"), size);
        shoot(&mut ui, "advanced");
        // Its class chooser open over the page.
        let (draft, _, _) = ddi_ui::screens::sample::studio_marked();
        let dialog =
            studio::class_dialog(env.clone(), &draft, Line::ComboStopped, Rc::new(|_, _| {}))
                .expect("a moment");
        assert!(ui.push_dialog(dialog));
        frames(&mut ui, 30);
        shoot(&mut ui, "class-open");
        // A take's Tags dialog with its sense (the 100 combo's, made
        // neutral by the pack).
        let take = draft
            .takes
            .iter()
            .find(|t| t.line == Some(Line::Combo(100)))
            .expect("the 100 combo's take")
            .id;
        let mut ui = page_at(&env, true, &format!("button:tags:{take}"), size);
        let dialog = studio::tags_dialog(env.clone(), &draft, take, true, Rc::new(|_, _| {}))
            .expect("a take");
        assert!(dialog.items().iter().any(|(id, _)| id == "sense:neutral"));
        assert!(ui.push_dialog(dialog));
        frames(&mut ui, 30);
        shoot(&mut ui, "tags-sense");
        // The same zone with the details off: as before, no chooser.
        let mut ui = page_at(&env, false, &format!("button:add:{stopped}"), size);
        let items = env.state.borrow().page_items.clone();
        assert!(
            !items.iter().any(|i| i.starts_with("button:class:")),
            "{items:?}"
        );
        shoot(&mut ui, "basic");
    }
    assert!(ddi_l10n::set_language("en"));
}
