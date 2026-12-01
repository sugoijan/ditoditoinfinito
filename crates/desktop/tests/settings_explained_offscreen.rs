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

use common::settings::{FORMAT, Window, close, open_section, pages, phone_ratio, to_row};
use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::state::settings::{Level, Settings};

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

/// Settings over the start menu, on its home (no sound device: nothing
/// is heard), each picture 24 frames after its entrance; a controller
/// connected, so that its rows (its Button hints among them) show.
fn settings_window(gpu: &mut Gpu, size: [u32; 2]) -> Window {
    common::settings::settings_window(gpu, size, phone_ratio(size), |w| {
        w.settle = 24;
        let pad = ddi_engine::ConnectedPad {
            vendor_product: None,
            id: "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)".into(),
            index: 0,
            standard: true,
        };
        let shared = w.shared.clone().expect("Settings' shared state");
        shared.set_pads(vec![pad], &mut w.ui);
    })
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
            pages(&mut gpu, &mut w, &format!("cards-{}-{lv}", id.to_lowercase()), "en");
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
                let (fill, longest) = w.opened(&mut gpu);
                let (open, open_p95) = w.second_of_frames(&mut gpu);
                println!(
                    "{}x{} {id} ({}): drawn in {:.3} s, longest frame {:.0} ms, open {:.1} ms (p95 {:.1})",
                    size[0],
                    size[1],
                    if round == 0 { "first" } else { "again" },
                    fill,
                    longest * 1000.0,
                    open,
                    open_p95,
                );
                close(&mut gpu, &mut w);
            }
        }
    }
}
