//! The theme's credits page drawn offscreen on this machine's GPU, as the
//! desktop window draws it (`--screen credits`): the shared header with
//! its Back button and the wordmark, and the column's scrollbar. Skipped
//! where there is no GPU adapter (CI). `DDI_OFFSCREEN_PPM=<dir>` keeps
//! the picture (`credits.ppm`).

mod common;

use ddi_desktop::gpu::{self, Gpu};

#[test]
fn the_credits_draw_with_the_header_and_a_scrollbar() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = Gpu::new(device, queue, format);
    let (mut ui, _env) = common::ui::theme("credits", common::ui::nfkd(), [1280, 720], true);
    for _ in 0..60 {
        ui.update(1.0 / 60.0);
    }
    let size = [1280, 720];
    let pixels = gpu.draw_offscreen(&mut ui, size, format);
    common::shot("credits.ppm", &pixels, size);
    // The header's row: the Back button, the wordmark filling the
    // height, the title after it, all inside the header's 64 pixels.
    let back = ui.bounds("Back").expect("Back");
    assert!(back[0] >= 0.0 && back[3] <= 64.0, "Back {back:?}");
    let mark = ui.bounds("Wordmark").expect("Wordmark");
    let title = ui.bounds("Title").expect("Title");
    assert!(
        mark[0] >= back[2],
        "wordmark {mark:?} right of Back {back:?}"
    );
    assert!(
        mark[1] >= 0.0 && mark[3] <= 64.0 && mark[3] - mark[1] > 40.0,
        "wordmark {mark:?}"
    );
    assert!(
        title[0] >= mark[2],
        "title {title:?} after the wordmark {mark:?}"
    );
    assert!(title[3] <= 64.0, "title {title:?}");
    // The credits are longer than the screen: the scrollbar shows, beside
    // the column, its thumb at the top and shorter than its track.
    let column = ui.bounds("Column").expect("Column");
    let bar = ui.bounds("Column.Bar").expect("Column.Bar");
    let thumb = ui.bounds("Thumb").expect("Thumb");
    assert!(
        bar[0] >= column[2],
        "bar {bar:?} beside the column {column:?}"
    );
    assert!(
        (bar[1] - column[1]).abs() < 1.0,
        "bar {bar:?} at the column's top"
    );
    assert!(
        thumb[1] - bar[1] < 1.0,
        "thumb {thumb:?} at the top of {bar:?}"
    );
    assert!(
        thumb[3] - thumb[1] < (bar[3] - bar[1]) / 2.0,
        "thumb {thumb:?} shorter than {bar:?}"
    );
}

/// The desktop's own credits (`credits-desktop.json`, when `xtask
/// gen-credits` has run): each font links its licence and folds its
/// notice, which opens; the MPL-2.0 libraries link their source; the
/// decoder's fold is there. Laid out without a GPU.
#[test]
fn the_desktop_credits_carry_the_fonts_notices_and_the_mpl_sources() {
    // Where the shell looks from a build's staged assets: the generated
    // file is beside the build's folder only where Cargo's target folder
    // is the repository's own.
    let generated = ddi_desktop::images::assets().join("../../credits/credits-desktop.json");
    if !generated.is_file() {
        eprintln!(
            "skipped: no credits-desktop.json where the shell reads it (run xtask gen-credits)"
        );
        return;
    }
    let (mut ui, env) = common::ui::theme("credits", common::ui::nfkd(), [1280, 720], true);
    for _ in 0..60 {
        ui.update(1.0 / 60.0);
    }
    let items = env.state.borrow().page_items.clone();
    let has = |key: &str| items.iter().any(|i| i == key);
    assert!(has("fold:font-notice0"), "{items:?}");
    assert!(has("link:https://openfontlicense.org/"), "{items:?}");
    assert!(
        has("link:https://crates.io/crates/option-ext/0.2.0"),
        "{items:?}"
    );
    assert!(
        has("link:https://crates.io/crates/symphonia-bundle-flac/0.6.1"),
        "{items:?}"
    );
    assert!(
        has("link:https://github.com/pdeljanov/Symphonia"),
        "{items:?}"
    );
    assert!(has("link:video/ddi-video-helper.LICENSE.txt"), "{items:?}");
    assert!(has("fold:configure"), "{items:?}");
    // The first font's notice opens: focus it and press Enter.
    let at = items.iter().position(|i| i == "fold:font-notice0").unwrap() as i32;
    let before = env.state.borrow().page_height;
    for _ in 0..items.len() {
        if env.state.borrow().page_focus == at {
            break;
        }
        common::ui::key_step(&mut ui, "ArrowDown", "ArrowDown");
    }
    assert_eq!(env.state.borrow().page_focus, at);
    common::ui::key_step(&mut ui, "Enter", "Enter");
    for _ in 0..30 {
        ui.update(1.0 / 60.0);
    }
    let after = env.state.borrow().page_height;
    assert!(
        after > before + 200.0,
        "the notice opened: {before} -> {after}"
    );
}
