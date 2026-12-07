//! Round LR (`docs/plans/ui-levels.md`, section 42) as the desktop window
//! draws it, offscreen on this machine's GPU, with no sound device: a
//! controller's Start and Back cards (Controls, a controller connected),
//! Life difficulty's and DDR gauge's cards and Explained choosers
//! (Gameplay under StepMania's rules, at Advanced, where they show) and
//! the player's own announcer's Mood card and chooser (Sound, Advanced),
//! in English and Japanese, at 1280×720 and on a phone held upright
//! (780×1688), Controls at Basic too; then in English with motion
//! reduced.
//! Each card's picture is checked drawn (not its words); each chooser
//! waits until its tiles are drawn. Skipped where there is no GPU adapter
//! (CI). `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures.

mod common;

use std::rc::Rc;

use common::settings::{FORMAT, Window, close, open_section, pages, phone_ratio, to_row};
use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::state::settings::{Level, ReducedMotion, Settings};

/// The player's own announcer, as the gallery's and the record's worlds
/// have it: a tag and a parameter, Mood, of its own.
const OWN_ANNOUNCER: &str = "mine";

fn own_announcer() -> ddi_library::announcer::Kept {
    let mut kept = ddi_library::announcer::Kept {
        name: "Mine".into(),
        ini: Some("[Parameters]\nList=Mood\n[Parameter Mood]\nType=Choice\nLabel=Mood\nChoices=Normal,Calm\n".into()),
        ..ddi_library::announcer::Kept::default()
    };
    kept.lines
        .insert("gameplay ready".into(), vec!["gameplay ready/a.ogg".into()]);
    kept
}

fn store(level: Level, lang: &str, reduced: bool) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    Settings {
        level,
        language: Some(lang.into()),
        ruleset: "itg".into(),
        announcer: Some(OWN_ANNOUNCER.into()),
        reduced_motion: if reduced { ReducedMotion::On } else { ReducedMotion::Off },
        ..Settings::default()
    }
    .save();
}

/// Settings over the start menu, a controller connected and the player's
/// own announcer known.
fn window(gpu: &mut Gpu, size: [u32; 2]) -> Window {
    let mut w = common::settings::settings_window(gpu, size, phone_ratio(size), |w| {
        w.settle = 24;
        let pad = ddi_engine::ConnectedPad {
            vendor_product: None,
            id: "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)".into(),
            index: 0,
            standard: true,
        };
        let shared = w.shared.clone().expect("Settings' shared state");
        shared.set_pads(vec![pad], &mut w.ui);
    });
    let shared = w.shared.clone().expect("Settings' shared state");
    for _ in 0..common::SKIN_FRAMES {
        if shared.model.borrow().world.noteskins_listed {
            break;
        }
        w.tick(gpu);
    }
    shared.model.borrow_mut().set_announcers_kept(&[own_announcer()], true);
    *shared.feed.borrow_mut() = Some(shared.model.borrow().data());
    w.ui.broadcast(ddi_ui::Message::new(ddi_ui::screens::options::OPTIONS_CHANGED));
    w.tick(gpu);
    w
}

/// Row `id`'s card's picture as the section shows it.
fn card_picture(w: &Window, id: &str) -> String {
    let st = w.env.state.borrow();
    let i = st.option_rows.iter().position(|r| r == id).unwrap_or_else(|| panic!("{id}: no card"));
    st.cards.as_ref().expect("cards").pictures[i].clone()
}

/// Opens row `id`'s card and waits for its tiles.
fn open(gpu: &mut Gpu, w: &mut Window, id: &str) {
    to_row(gpu, w, id);
    w.key(gpu, "Enter", "Enter");
    w.until(gpu, "a chooser", |env| env.state.borrow().chooser.is_some());
    w.open_drawn(gpu);
}

#[test]
fn leftover_rows_drawn() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    for reduced in [false, true] {
        // Motion reduced: English alone.
        for lang in if reduced { &["en"][..] } else { &["en", "ja"][..] } {
            assert!(ddi_l10n::set_language(lang));
            for size in [[1280u32, 720u32], [780, 1688]] {
                let tag = |what: &str| {
                    let motion = if reduced { "-still" } else { "" };
                    format!("lr-{what}{motion}")
                };
                // Controls, at both levels: Start and Back drawn.
                for level in [Level::Basic, Level::Advanced] {
                    store(level, lang, reduced);
                    let mut w = window(&mut gpu, size);
                    open_section(&mut gpu, &mut w, "Controls");
                    for id in ["pad.0.start", "pad.0.back"] {
                        assert_eq!(card_picture(&w, id), "drawn", "{id} at {level:?}, {lang}, {size:?}");
                    }
                    let lv = format!("{level:?}").to_lowercase();
                    pages(&mut gpu, &mut w, &tag(&format!("controls-{lv}")), lang);
                }
                // Gameplay and Sound at Advanced: the gauges and Mood.
                store(Level::Advanced, lang, reduced);
                for (section, ids) in [("Gameplay", &["life", "ddr_gauge"][..]), ("Sound", &["announcer.param.Mood"][..])] {
                    let mut w = window(&mut gpu, size);
                    open_section(&mut gpu, &mut w, section);
                    for id in ids {
                        assert_eq!(card_picture(&w, id), "drawn", "{id}, {lang}, {size:?}");
                    }
                    pages(&mut gpu, &mut w, &tag(&format!("{}-cards", section.to_lowercase())), lang);
                    for id in ids {
                        open(&mut gpu, &mut w, id);
                        {
                            let st = w.env.state.borrow();
                            let c = st.chooser.as_ref().expect("its chooser");
                            assert!(c.tiles.len() >= 2, "{id}: {} tiles", c.tiles.len());
                        }
                        w.shot(&mut gpu, &tag(&id.replace('.', "-")), lang);
                        close(&mut gpu, &mut w);
                    }
                }
            }
        }
    }
    let _ = ddi_l10n::set_language("en");
}
