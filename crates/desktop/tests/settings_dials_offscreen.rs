//! Settings' dials and On/Off choosers (round ST4, `docs/plans/ui-levels.md`,
//! section 24) as the desktop window draws them, offscreen on this
//! machine's GPU, with no sound device (Settings' sample has none to play
//! on): every dial and every On/Off chooser at 1280×720 in English, five of
//! them (Speed, Volume, Reverse, Sudden+ height, Dancing hand) in Japanese
//! too and at 1688×780 and 780×1688, each section's cards and the home at
//! both levels. Each picture waits for its state (the dial's still in and
//! moving, the chooser's tiles drawn, the cards' stills in), never for a
//! number of frames. Skipped where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures; `DDI_DIALS_CLIP=<dir>`
//! the clips' frames (`<clip>/<n>.png`, 30 a second); `DDI_DIALS_COSTS=1`
//! prints the costs table's desktop column.

mod common;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use common::settings::{FORMAT, Window, close, gone, open_section, pages, phone_ratio, to_row};
use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::event::Modifiers;
use ddi_ui::state::settings::{Level, Settings};

fn settings_at(level: Level, lang: &str) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let mut settings = Settings {
        level,
        language: Some(lang.into()),
        ..Settings::default()
    };
    // A switch On and one Off on the cards (Reverse On, the rest as new),
    // a cover at a height of its own.
    settings.reverse = true;
    settings.lane_cover.mode = ddi_engine::CoverMode::HiddenSudden;
    settings.lane_cover.sudden = 35;
    settings.lane_cover.hidden = 20;
    // The chat's rows show where the chat is on.
    settings.twitch_chat = ddi_chat::Level::Messages;
    settings.save();
}

/// Settings over the start menu, on its home (no sound device: nothing
/// is heard), each picture 24 frames after its entrance.
fn settings_window(gpu: &mut Gpu, size: [u32; 2]) -> Window {
    common::settings::settings_window(gpu, size, phone_ratio(size), |w| w.settle = 24)
}

/// The rows of the open section that open a dial or an On/Off chooser.
fn targets(w: &Window) -> Vec<(String, &'static str)> {
    let st = w.env.state.borrow();
    let pictures = st.cards.as_ref().map(|c| c.pictures.clone()).unwrap_or_default();
    let mut out = Vec::new();
    for (i, id) in st.option_rows.iter().enumerate() {
        if out.iter().any(|(o, _)| o == id) {
            continue;
        }
        if ddi_ui::screens::options_dials::is_dial(id) {
            out.push((id.clone(), "dial"));
        } else if pictures.get(i).is_some_and(|p| p.starts_with("drawn"))
            // A switch the game draws a scene for (round PX-A): its card
            // a still.
            || ddi_ui::screens::options_scenes::switch_picture(id).is_some()
        {
            out.push((id.clone(), "switch?"));
        }
    }
    out
}

/// Opens row `id`'s card (Enter): whether it opened a dial or a chooser
/// of two tiles (an On/Off row's), drawn; `None` (closed again) where it
/// opened something else.
fn open(gpu: &mut Gpu, w: &mut Window, id: &str) -> Option<&'static str> {
    to_row(gpu, w, id);
    w.key(gpu, "Enter", "Enter");
    w.until(gpu, "something opened", |env| {
        let st = env.state.borrow();
        st.dial.is_some() || st.chooser.is_some()
    });
    let kind = {
        let st = w.env.state.borrow();
        match (&st.dial, &st.chooser) {
            (Some(_), _) => Some("dial"),
            (None, Some(c)) if c.tiles.len() == 2 && c.rows == [id.to_string()] => Some("switch"),
            _ => None,
        }
    };
    if kind.is_none() {
        // Something else (a chooser of pictures): left as it was.
        w.key(gpu, "Escape", "Escape");
        w.until(gpu, "closed", |env| env.state.borrow().chooser.is_none());
        gone(gpu, w);
        return None;
    }
    w.open_drawn(gpu);
    kind
}

/// The parts Start countdown's picture shown now cuts (round PX-I,
/// again: none), its text measured by the painter (a live dial's picture
/// is made again after the frame's measuring): the topmost one, a dial's
/// over the cards.
fn countdown_cuts(gpu: &mut Gpu, w: &Window) -> Vec<String> {
    let mut picture = w.ui.actor("StartCountdown").expect("Start countdown's picture").clone();
    picture.measure(&mut gpu.painter.measure(1.0));
    ddi_ui::screens::options_countdown::cut_parts(&picture)
}

/// Start countdown's picture as the window draws it, in the theme's look
/// and faces (round PX-I, again): its edges through no word and no
/// control, on its card in Songs and in Gameplay's "From other sections"
/// and in its dial, at 1280×720, 1688×780 and 780×1688, in English and
/// Japanese; judged from the parts' rects as measured.
#[test]
fn start_countdown_cuts_no_word() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        for size in [[1280, 720], [1688, 780], [780, 1688]] {
            settings_at(Level::Advanced, lang);
            for section in ["Gameplay", "Songs"] {
                let mut w = settings_window(&mut gpu, size);
                open_section(&mut gpu, &mut w, section);
                to_row(&mut gpu, &mut w, "start_countdown");
                w.frames(&mut gpu, 4);
                let cuts = countdown_cuts(&mut gpu, &w);
                assert!(cuts.is_empty(), "{lang} {size:?} {section}'s card: {cuts:#?}");
                if section == "Songs" {
                    assert_eq!(open(&mut gpu, &mut w, "start_countdown"), Some("dial"));
                    let cuts = countdown_cuts(&mut gpu, &w);
                    assert!(cuts.is_empty(), "{lang} {size:?} the dial: {cuts:#?}");
                }
            }
        }
    }
    assert!(ddi_l10n::set_language("en"));
}

/// The five shown in Japanese and on phones too.
const FIVE: [&str; 5] = ["speed", "volume", "reverse", "cover_sudden", "dancing_hand"];

#[test]
fn dials_and_on_off_choosers() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    let quick = std::env::var_os("DDI_DIALS_QUICK").is_some();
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
            settings_at(Level::Advanced, lang);
            let w0 = settings_window(&mut gpu, size);
            let ids = w0.env.state.borrow().option_sections.clone();
            drop(w0);
            for section in &ids {
                let mut w = settings_window(&mut gpu, size);
                open_section(&mut gpu, &mut w, section);
                for (id, _) in targets(&w) {
                    if !all && !FIVE.contains(&id.as_str()) {
                        continue;
                    }
                    let Some(kind) = open(&mut gpu, &mut w, &id) else {
                        continue;
                    };
                    w.shot(&mut gpu, &format!("{kind}-{}", id.replace('.', "-")), lang);
                    if all {
                        seen.push(format!("{kind} {id}"));
                    }
                    close(&mut gpu, &mut w);
                }
            }
        }
        if quick {
            break;
        }
    }
    let _ = ddi_l10n::set_language("en");
    println!("opened: {}", seen.join(", "));
    for want in ["dial speed", "dial volume", "switch reverse", "dial cover_sudden", "switch dancing_hand"] {
        assert!(seen.iter().any(|s| s == want), "{want} not opened: {seen:?}");
    }
}

/// Each section's cards at both levels with the new drawings, and the
/// home's tiles' pictures (English, 1280×720).
#[test]
fn cards_and_home_with_the_drawings() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    for level in [Level::Basic, Level::Advanced] {
        settings_at(level, "en");
        let lv = format!("{level:?}").to_lowercase();
        let mut w = settings_window(&mut gpu, [1280, 720]);
        let ids = w.env.state.borrow().option_sections.clone();
        // The home's pictures: Look's once idled, the drawings at once.
        let look = ids.iter().position(|s| s == "Look").unwrap();
        let name = format!("Tile{look}.Picture");
        for _ in 0..common::SKIN_FRAMES {
            if w.ui.actor(&name).is_some() {
                break;
            }
            w.tick(&mut gpu);
        }
        let pictures = (0..ids.len())
            .filter(|i| w.ui.actor(&format!("Tile{i}.Picture")).is_some())
            .count();
        println!("{lv}: {pictures} of {} home tiles with a picture", ids.len());
        assert!(pictures >= 4, "{pictures}");
        w.shot(&mut gpu, &format!("home-{lv}"), "en");
        drop(w);
        for id in &ids {
            let mut w = settings_window(&mut gpu, [1280, 720]);
            open_section(&mut gpu, &mut w, id);
            pages(&mut gpu, &mut w, &format!("cards-{}-{lv}", id.to_lowercase()), "en");
        }
    }
}

/// The clips (`DDI_DIALS_CLIP`): Speed's dial changing (Right, Right,
/// Shift+Right, Left, Enter), Reverse's On/Off chooser picked (Enter,
/// Left, Enter), a card stepped by minus and plus (Speed's, then
/// Sudden+ height's), and the hand frame's dials stepped (round PX-C).
#[test]
fn clips() {
    let Some(clips) = std::env::var_os("DDI_DIALS_CLIP").map(PathBuf::from) else {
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
    settings_at(Level::Advanced, "en");
    let mut w = settings_window(&mut gpu, [1280, 720]);
    open_section(&mut gpu, &mut w, "Gameplay");
    to_row(&mut gpu, &mut w, "speed");
    clip(&mut w, "speed-dial");
    w.frames(&mut gpu, 20);
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    w.frames(&mut gpu, 60);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    for (k, m) in [
        ("ArrowRight", Modifiers::default()),
        ("ArrowRight", Modifiers::default()),
        ("ArrowRight", shift),
        ("ArrowLeft", Modifiers::default()),
        ("ArrowLeft", Modifiers::default()),
        ("ArrowLeft", Modifiers::default()),
    ] {
        w.key_with(&mut gpu, k, k, m);
        w.open_drawn(&mut gpu);
        w.frames(&mut gpu, 50);
    }
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "closed", |env| env.state.borrow().dial.is_none());
    w.stills_in(&mut gpu);
    w.frames(&mut gpu, 30);
    w.clip = None;
    // Reverse's On/Off chooser: On to Off.
    to_row(&mut gpu, &mut w, "reverse");
    clip(&mut w, "on-off");
    w.frames(&mut gpu, 20);
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    w.frames(&mut gpu, 50);
    w.key(&mut gpu, "ArrowLeft", "ArrowLeft");
    w.frames(&mut gpu, 40);
    w.key(&mut gpu, "Enter", "Enter");
    w.until(&mut gpu, "closed", |env| env.state.borrow().chooser.is_none());
    w.frames(&mut gpu, 50);
    w.clip = None;
    assert_eq!(w.env.state.borrow().value, "Off");
    // A card stepped: Speed's minus and plus, then Sudden+ height's.
    to_row(&mut gpu, &mut w, "speed");
    clip(&mut w, "card-stepping");
    w.frames(&mut gpu, 15);
    for (code, key) in [("Equal", "="), ("Equal", "="), ("Minus", "-")] {
        w.key(&mut gpu, code, key);
        w.stills_in(&mut gpu);
        w.frames(&mut gpu, 20);
    }
    to_row(&mut gpu, &mut w, "cover_sudden");
    w.stills_in(&mut gpu);
    w.frames(&mut gpu, 15);
    for (code, key) in [("Equal", "="), ("Equal", "="), ("Equal", "="), ("Minus", "-")] {
        w.key(&mut gpu, code, key);
        w.stills_in(&mut gpu);
        w.frames(&mut gpu, 20);
    }
    w.clip = None;    // The hand's frame (round PX-C): each dial stepped down and back up,
    // the hand playing in its frame at each size.
    let mut w = settings_window(&mut gpu, [1280, 720]);
    open_section(&mut gpu, &mut w, "Look");
    for id in ["hand_frame_width", "hand_frame_height"] {
        to_row(&mut gpu, &mut w, id);
        clip(&mut w, &format!("{id}-dial"));
        w.key(&mut gpu, "Enter", "Enter");
        w.open_drawn(&mut gpu);
        w.frames(&mut gpu, 60);
        for k in ["ArrowLeft", "ArrowLeft", "ArrowLeft", "ArrowRight", "ArrowRight", "ArrowRight"] {
            w.key(&mut gpu, k, k);
            w.open_drawn(&mut gpu);
            w.frames(&mut gpu, 45);
        }
        w.key(&mut gpu, "Enter", "Enter");
        w.until(&mut gpu, "closed", |env| env.state.borrow().dial.is_none());
        w.stills_in(&mut gpu);
        w.frames(&mut gpu, 15);
        w.clip = None;
    }
    // Start countdown (round PX-G): the prompt's Start filling at 3 s,
    // then at 5 s, Off, and 3 s again.
    let mut w = settings_window(&mut gpu, [1280, 720]);
    open_section(&mut gpu, &mut w, "Songs");
    to_row(&mut gpu, &mut w, "start_countdown");
    clip(&mut w, "start_countdown-dial");
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    w.frames(&mut gpu, 240);
    for (k, n) in [("ArrowRight", 200), ("ArrowLeft", 20), ("ArrowLeft", 75), ("ArrowRight", 130)] {
        w.key(&mut gpu, k, k);
        w.open_drawn(&mut gpu);
        w.frames(&mut gpu, n);
    }
    w.key(&mut gpu, "Escape", "Escape");
    w.until(&mut gpu, "closed", |env| env.state.borrow().dial.is_none());
    w.frames(&mut gpu, 15);
    w.clip = None;
    // A match's Shocks per attack and Attacks at once (round PX-H): the
    // stage played at each value, stepped up and back.
    let mut w = settings_window(&mut gpu, [1280, 720]);
    open_section(&mut gpu, &mut w, "Multiplayer");
    for id in ["host.shocks", "host.at_once"] {
        to_row(&mut gpu, &mut w, id);
        clip(&mut w, &format!("{id}-dial"));
        w.key(&mut gpu, "Enter", "Enter");
        w.open_drawn(&mut gpu);
        w.frames(&mut gpu, 60);
        for k in ["ArrowLeft", "ArrowRight", "ArrowRight", "ArrowRight", "ArrowLeft"] {
            w.key(&mut gpu, k, k);
            w.open_drawn(&mut gpu);
            w.frames(&mut gpu, 60);
        }
        w.key(&mut gpu, "Escape", "Escape");
        w.until(&mut gpu, "closed", |env| env.state.borrow().dial.is_none());
        w.frames(&mut gpu, 15);
        w.clip = None;
    }
}

/// The costs table's desktop column (`DDI_DIALS_COSTS=1`, printed): each
/// new chooser opened, the time until it is drawn, its longest frame
/// meanwhile, a frame while it is open (mean, p95).
#[test]
fn costs() {
    if std::env::var_os("DDI_DIALS_COSTS").is_none() {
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
        settings_at(Level::Advanced, "en");
        for (section, id) in [
            ("Gameplay", "speed"),
            ("Gameplay", "cover_sudden"),
            ("Gameplay", "reverse"),
            ("Sound", "volume"),
            ("Sound", "audio_offset"),
            ("Look", "dancing_hand"),
            ("General", "cursor_size"),
            ("Songs", "start_countdown"),
            ("Multiplayer", "host.shocks"),
            ("Multiplayer", "host.at_once"),
        ] {
            let mut w = settings_window(&mut gpu, size);
            open_section(&mut gpu, &mut w, section);
            to_row(&mut gpu, &mut w, id);
            w.frames(&mut gpu, 10);
            for round in 0..2 {
                let (fill, longest) = w.opened(&mut gpu);
                let (open, open_p95) = w.second_of_frames(&mut gpu);
                // A step's answer (its next still where it has one).
                let t = Instant::now();
                w.key(&mut gpu, "ArrowRight", "ArrowRight");
                w.open_drawn(&mut gpu);
                let step = t.elapsed().as_secs_f64();
                println!(
                    "{}x{} {id} ({}): drawn in {:.3} s, longest frame {:.0} ms, open {:.1} ms (p95 {:.1}), a step drawn in {:.3} s",
                    size[0],
                    size[1],
                    if round == 0 { "first" } else { "again" },
                    fill,
                    longest * 1000.0,
                    open,
                    open_p95,
                    step,
                );
                close(&mut gpu, &mut w);
            }
        }
    }
}
