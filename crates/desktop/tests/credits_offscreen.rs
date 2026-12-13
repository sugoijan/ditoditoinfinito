//! The theme's credits, a roll (`docs/plans/credits.md`, round CR1),
//! drawn offscreen on this machine's GPU as the desktop window draws it
//! (`--screen credits`): the shared header with its Back button and the
//! wordmark, the roll over the menu's rain on its band, its scrollbar,
//! and an entry's pop-up. Skipped where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures (`credits.ppm`,
//! `credits-rolling.ppm`, `credits-pop-up.ppm`).

mod common;

use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::Ui;
use ddi_ui::screens::Env;
use ddi_ui::screens::credits_roll::CreditsView;

fn view(env: &Env) -> CreditsView {
    env.state.borrow().credits.clone().expect("the roll's view")
}

fn frames(ui: &mut Ui, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        ui.update(1.0 / 60.0);
    }
}

/// Up or Down until the entry `key` is focused, then Enter.
fn open(ui: &mut Ui, env: &Env, key: &str) {
    let want = view(env).entries.iter().position(|e| e == key).expect(key) as i32;
    for _ in 0..200 {
        let f = view(env).focus;
        if f == want {
            break;
        }
        let down = f < want;
        let k = if down { "ArrowDown" } else { "ArrowUp" };
        common::ui::key_step(ui, k, k);
    }
    assert_eq!(view(env).focus, want, "{key}");
    common::ui::key_step(ui, "Enter", "Enter");
    frames(ui, 0.5);
}

#[test]
fn the_credits_roll_draws_with_the_header_a_scrollbar_and_a_pop_up() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = Gpu::new(device, queue, format);
    let (mut ui, env) = common::ui::theme("credits", common::ui::nfkd(), [1280, 720], true);
    frames(&mut ui, 1.0);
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
    // Under reduced motion (the helper's), still, the bars shown.
    let v = view(&env);
    assert_eq!(v.state, "still");
    assert!(v.bars);
    // Longer than the screen: the scrollbar shows, its thumb at the top
    // and shorter than its track. No band under the column (round CR1d:
    // `Credits.Band` 0 draws none).
    assert!(ui.bounds("Band").is_none(), "a band drawn");
    let bar = ui.bounds("Roll.Bar").expect("Roll.Bar");
    let thumb = ui.bounds("Thumb").expect("Thumb");
    // At the screen's right edge (round CR1b), never beside the column
    // (720 wide in the middle of 1280).
    assert!(
        bar[0] >= 1000.0 && bar[2] <= 1280.0 && bar[2] >= 1264.0,
        "bar {bar:?}"
    );
    assert!(
        thumb[1] - bar[1] < 1.0,
        "thumb {thumb:?} at the top of {bar:?}"
    );
    assert!(
        thumb[3] - thumb[1] < (bar[3] - bar[1]) / 2.0,
        "thumb {thumb:?} shorter than {bar:?}"
    );
    // The libraries' pop-up over the roll, then one library's notice.
    open(&mut ui, &env, &libraries(&env));
    let v = view(&env);
    assert_eq!(v.levels.len(), 1, "{v:?}");
    let pixels = gpu.draw_offscreen(&mut ui, size, format);
    common::shot("credits-pop-up.ppm", &pixels, size);
    let panel = ui.bounds("Panel").expect("the pop-up's panel");
    assert!(panel[2] - panel[0] <= 721.0 && panel[0] >= 0.0, "{panel:?}");
    assert!(ui.bounds("Close").is_some());
}

/// The key of the libraries' line.
fn libraries(env: &Env) -> String {
    // The libraries are the "Built with" line after the hand's (the
    // groups' order is the generator's).
    let entries = view(env).entries;
    let groups: Vec<&String> = entries.iter().filter(|e| e.starts_with("group:")).collect();
    // fonts, video, code, (importer,) emoji, hand, libraries…: the one
    // whose pop-up is titled Libraries.
    for g in &groups {
        if let Some(n) = ddi_ui::screens::credits_detail::level(
            &credits(),
            g,
            ddi_ui::screens::data::Platform::Desktop,
        ) && n.title == "Libraries"
        {
            return g.to_string();
        }
    }
    panic!("no libraries line in {entries:?}");
}

/// The credits the shell shows: its compiled-in roll over the details
/// it reads, where they are this build's.
fn credits() -> ddi_ui::screens::credits::Credits {
    use ddi_ui::screens::credits;
    let compiled = credits::compiled(include_str!("../../../credits/roll-desktop.json"));
    let assets = ddi_desktop::images::assets();
    let read = [
        assets.join("../target/credits/credits-desktop.json"),
        assets.join("../../credits/credits-desktop.json"),
        assets.join("credits/credits-desktop.json"),
    ]
    .iter()
    .find_map(|p| std::fs::read_to_string(p).ok())
    .ok_or_else(|| "absent".to_string())
    .and_then(|t| credits::parse(&t));
    credits::Credits::over(compiled.roll, &compiled.key, read)
}

#[test]
fn the_credits_roll_rolls_with_its_bars_hidden() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).expect("device");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut gpu = Gpu::new(device, queue, format);
    let (mut ui, env) = common::ui::theme("credits", common::ui::nfkd(), [1280, 720], false);
    // Rolling from its first frame, the bars hidden.
    frames(&mut ui, 0.1);
    assert_eq!(view(&env).state, "rolling");
    frames(&mut ui, 6.0);
    let v = view(&env);
    assert_eq!(v.state, "rolling", "{v:?}");
    assert!(!v.bars);
    let size = [1280, 720];
    let pixels = gpu.draw_offscreen(&mut ui, size, format);
    common::shot("credits-rolling.ppm", &pixels, size);
}

/// The desktop's own credits (`credits-desktop.json`, when `xtask
/// gen-credits` has run): a font's notice, the MPL-2.0 libraries'
/// sources and the decoder's licences in the pop-ups. Laid out without
/// a GPU.
#[test]
fn the_desktop_credits_carry_the_fonts_notices_and_the_mpl_sources() {
    let generated = ddi_desktop::images::assets().join("../../credits/credits-desktop.json");
    if !generated.is_file() {
        eprintln!(
            "skipped: no credits-desktop.json where the shell reads it (run xtask gen-credits)"
        );
        return;
    }
    let (mut ui, env) = common::ui::theme("credits", common::ui::nfkd(), [1280, 720], true);
    frames(&mut ui, 1.0);
    let c = credits();
    let p = ddi_ui::screens::data::Platform::Desktop;
    let mut links = Vec::new();
    let mut notices = 0;
    for key in ddi_ui::screens::credits_detail::every_key(&c, p) {
        let n = ddi_ui::screens::credits_detail::level(&c, &key, p).unwrap();
        for b in &n.blocks {
            match b {
                ddi_ui::screens::page::Block::Link { url, .. } => links.push(url.clone()),
                ddi_ui::screens::page::Block::Mono(_) => notices += 1,
                _ => {}
            }
        }
    }
    let has = |u: &str| links.iter().any(|l| l == u);
    assert!(has("https://openfontlicense.org/"));
    assert!(has("https://crates.io/crates/option-ext/0.2.0"));
    assert!(has("https://crates.io/crates/symphonia-bundle-flac/0.6.1"));
    assert!(has("https://github.com/pdeljanov/Symphonia"));
    assert!(has("video/ddi-video-helper.LICENSE.txt"));
    assert!(notices > 300, "{notices}");
    // The libraries' pop-up lists every crate: the MPL-2.0 libraries'
    // source a row away first, then the standard library.
    assert_eq!(
        c.details,
        ddi_ui::screens::credits::Details::Here,
        "run `cargo run -p xtask -- gen-credits`"
    );
    open(&mut ui, &env, &libraries(&env));
    let v = view(&env);
    let rows: Vec<&String> = v.rows.iter().collect();
    assert!(rows[0].ends_with("/mpl"), "{rows:?}");
    assert!(rows[1].ends_with("/std"), "{rows:?}");
    assert_eq!(rows.len(), 2 + c.rust.as_ref().unwrap().crates.len());
}
