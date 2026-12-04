//! Settings' pictures drawn by the game itself (round PX-A,
//! `docs/plans/ui-levels.md`, section 26) as the desktop window draws
//! them, offscreen on this machine's GPU, with no sound device: every row
//! whose tiles are a scene (`ddi_ui::screens::options_scenes`) opened from
//! its card, under DDI and, for Dancing☆Onigiri's own rows, its rules;
//! each waits for its tiles' stills and its live tiles' frames (a state,
//! never a number of frames). Skipped where there is no GPU adapter (CI).
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures; `DDI_SCENES_CLIP=<dir>`
//! the clips' frames (`<row>/<n>.png`, 30 a second: the chooser opened,
//! the focus on each tile in turn); `DDI_SCENES_COSTS=1` prints the costs
//! table's desktop column; `DDI_SCENES_ONLY=<id>,…` those rows alone.

mod common;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use common::settings::{FORMAT, Window, close, open_section, to_row};
use ddi_desktop::gpu::{self, Gpu};
use ddi_ui::state::settings::{Level, Settings};

/// The rows a scene draws, by section, and whether they show under
/// Dancing☆Onigiri's rules alone.
const ROWS: &[(&str, &str, bool)] = &[
    ("Gameplay", "reverse", false),
    ("Gameplay", "scroll_action", false),
    ("Gameplay", "no_stretch", false),
    ("Gameplay", "turn", false),
    ("Gameplay", "ddi.practice", false),
    ("Gameplay", "ddi.boos", false),
    ("Gameplay", "danoni.gauge", true),
    ("Gameplay", "danoni.excessive", true),
    ("Look", "skin.NoteTimedCharge", false),
    ("Look", "skin.Onigiri", false),
    ("Look", "skin.ShockArrows", false),
    ("Look", "skin.Explosions", false),
    ("Look", "skin.ReceptorFill", false),
    ("Look", "skin.HitVariation", false),
    ("Look", "field_place", false),
    ("Look", "ghost", false),
    ("Look", "lyrics", false),
    ("Look", "show_deltas", false),
    ("Look", "receptor_snap", false),
    ("Look", "video", false),
    ("Look", "random_movies", false),
    ("Look", "generated_over_pictures", false),
    ("Look", "dancing_hand", false),
    ("Look", "hand_layout", false),
    ("Multiplayer", "dancing_hand_multiplayer", false),
    // A match's Stray presses: Boos' scene under the match's rule (round
    // PX-F).
    ("Multiplayer", "host.boos", false),
    // A Battle stage's (round PX-H, `ddi_ui::screens::options_battle`).
    ("Multiplayer", "opponent_fields", false),
    ("Multiplayer", "twitch_chat", false),
    ("Multiplayer", "host.attacks", false),
    ("Multiplayer", "host.easiest", false),
    // Show my Twitch chat: Twitch chat in rooms' stage (round PX-I).
    ("Multiplayer", "host.twitch_chat", false),
    // Debug overlay: the play's screen's corner, cut from a still of it
    // (round PX-I, `Scene::part`).
    ("General", "debug", false),
    ("Sound", "assist_clap", false),
    ("Sound", "mine_sound", false),
];

fn settings_at(danoni: bool) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let mut settings = Settings {
        level: Level::Advanced,
        language: Some("en".into()),
        ..Settings::default()
    };
    if danoni {
        settings.ruleset_mode = ddi_engine::rules::presets::RulesetMode::AllDanoni;
    }
    settings.save();
}

/// Frames until the chooser's every tile is drawn and its live tiles'
/// frames have come.
fn drawn(gpu: &mut Gpu, w: &mut Window) {
    w.open_drawn(gpu);
    for _ in 0..common::SKIN_FRAMES {
        let shown = w.env.state.borrow().chooser.as_ref().map_or(0, |c| c.live);
        if shown >= gpu.chooser.live() {
            return;
        }
        w.tick(gpu);
    }
    panic!("the live tiles never came");
}

#[test]
fn every_scene_row_opens_its_scenes() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    let clips = std::env::var_os("DDI_SCENES_CLIP").map(PathBuf::from);
    let costs = std::env::var_os("DDI_SCENES_COSTS").is_some();
    let only: Option<Vec<String>> = std::env::var("DDI_SCENES_ONLY")
        .ok()
        .map(|v| v.split(',').map(str::to_string).collect());
    for danoni in [false, true] {
        settings_at(danoni);
        for section in ["Gameplay", "Look", "Sound", "Multiplayer", "General"] {
            let rows: Vec<&str> = ROWS
                .iter()
                .filter(|(s, _, d)| *s == section && *d == danoni)
                .filter(|(_, r, _)| only.as_ref().is_none_or(|o| o.iter().any(|x| x == r)))
                .map(|(_, r, _)| *r)
                .collect();
            if rows.is_empty() {
                continue;
            }
            let mut w = common::settings::settings_window(&mut gpu, [1280, 720], 1.0, |_| {});
            // The home drawn first: the process's first frame (its fonts
            // and the painter's first images) is not the pictures'.
            w.longest = 0.0;
            w.frames(&mut gpu, 2);
            if costs {
                println!("the home's first frames: longest {:.0} ms", w.longest * 1000.0);
            }
            w.longest = 0.0;
            let (t, frames) = (Instant::now(), w.frames);
            open_section(&mut gpu, &mut w, section);
            w.stills_in(&mut gpu);
            if costs {
                println!(
                    "{section}: its cards' pictures in {:.2} s, {} frames, longest frame {:.0} ms",
                    t.elapsed().as_secs_f64(),
                    w.frames - frames,
                    w.longest * 1000.0
                );
            }
            for id in rows {
                to_row(&mut gpu, &mut w, id);
                let (open, longest) = w.opened(&mut gpu);
                drawn(&mut gpu, &mut w);
                let c = w.env.state.borrow().chooser.clone().expect("the chooser");
                assert_eq!(c.rows, [id], "{id}");
                assert_eq!(c.stills, c.tiles.len(), "{id}: every tile a scene's still");
                w.shot(&mut gpu, &format!("scene-{}", id.replace('.', "-")), "en");
                if costs {
                    let (rest, p95) = w.second_of_frames(&mut gpu);
                    println!(
                        "{id}: {} tiles, {} live, drawn in {open:.2} s, longest frame {:.0} ms, a frame with them {rest:.1} ms (p95 {p95:.1}), stills' previews holding a skin {}, live {}",
                        c.tiles.len(),
                        gpu.chooser.live(),
                        longest * 1000.0,
                        gpu.chooser.skins_held(),
                        gpu.chooser.live(),
                    );
                    // The dancing hand's loops (round PX-C): ready, the
                    // seconds their preparation took and its longest slice.
                    for (ready, spent, most, failed) in gpu.chooser.hands_report() {
                        println!(
                            "  hand loop: ready {ready}, prepared in {:.0} ms, longest slice {:.1} ms, {failed:?}",
                            spent * 1000.0,
                            most * 1000.0
                        );
                    }
                }
                if let Some(dir) = &clips {
                    let dir = dir.join(id.replace('.', "-"));
                    let _ = std::fs::remove_dir_all(&dir);
                    std::fs::create_dir_all(&dir).expect("the clip's folder");
                    w.clip = Some((dir, 0));
                    w.frames(&mut gpu, 72);
                    for _ in 1..c.tiles.len() {
                        w.key(&mut gpu, "ArrowRight", "ArrowRight");
                        drawn(&mut gpu, &mut w);
                        w.frames(&mut gpu, 72);
                    }
                    w.clip = None;
                }
                close(&mut gpu, &mut w);
            }
        }
    }
}

/// A scene's still is the same each time it is drawn (its skin's effects
/// played in from the loop's start): the cards' stills of Look asked
/// twice, from two windows, come out the same size and are drawn once,
/// kept by what they show (`ddi_shell::stills::KEPT`).
#[test]
fn a_scenes_still_is_drawn_once_and_kept() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    settings_at(false);
    let mut w = common::settings::settings_window(&mut gpu, [1280, 720], 1.0, |_| {});
    open_section(&mut gpu, &mut w, "Look");
    w.stills_in(&mut gpu);
    drop(w);
    let mut w = common::settings::settings_window(&mut gpu, [1280, 720], 1.0, |_| {});
    open_section(&mut gpu, &mut w, "Look");
    // Asked again: every still there at once, nothing to draw.
    let t = Instant::now();
    w.tick(&mut gpu);
    w.tick(&mut gpu);
    w.stills_in(&mut gpu);
    assert!(!gpu.chooser.stills_waiting(), "drawn again ({:?})", t.elapsed());
}
