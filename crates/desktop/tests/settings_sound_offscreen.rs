//! Settings' sound previews and the home's tiles (round PX-B,
//! `docs/plans/ui-levels.md`, section 27) as the desktop window draws
//! them, offscreen on this machine's GPU, with no sound device: the
//! volumes' dials playing the preview through the desktop's player on a
//! clock the test moves a 60th of a second a frame (`Audio::headless`),
//! what the mixer was given read from the player's record, what the
//! waveform draws read from what is heard. Every wait is for a state.
//! Skipped where there is no GPU adapter (CI).
//!
//! `DDI_OFFSCREEN_PPM=<dir>` keeps the pictures (the dials at three levels
//! in English, Japanese and `qps-ploc` at 1280×720 and 780×1688; the home
//! at both levels; each home tile cropped at a scale of 2; the
//! Announcer's card and tiles); `DDI_SOUND_CLIP=<dir>` the clips' frames
//! (`<clip>/<n>.png`, 30 a second) and the mixer's record of each.

mod common;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use common::settings::{FORMAT, Window, close, open_section, phone_ratio, to_row};
use ddi_desktop::audio::Audio;
use ddi_desktop::gpu::{self, Gpu};
use ddi_desktop::preview::{Player, PreviewSong, SharedPlayer};
use ddi_ui::event::UiEvent;
use ddi_ui::state::settings::{Level, Settings};
use ddi_ui::state::sound_preview;

/// The test's clock, nanoseconds, a 60th of a second a frame.
struct Clock(Arc<AtomicU64>);

impl Clock {
    fn new() -> Clock {
        Clock(Arc::new(AtomicU64::new(1_000_000_000)))
    }
}

fn store(level: Level, lang: &str, volume: f32) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let s = Settings {
        level,
        // English as the system's (the tests' system languages).
        language: (lang != "en").then(|| lang.into()),
        volume,
        ..Settings::default()
    };
    s.save();
}

/// Settings over the start menu at `size`, on its home, with a player on
/// the test's clock that the window's loop ticks each frame (as the
/// window does), and the announcers listed.
fn window(gpu: &mut Gpu, size: [u32; 2]) -> (Window, SharedPlayer) {
    let clock = Clock::new();
    let c = clock.0.clone();
    let audio = Audio::headless(1.0, Some(Arc::new(move || c.load(Ordering::Relaxed))));
    let player: SharedPlayer = Rc::new(RefCell::new(Player::with(audio, PreviewSong::bundled)));
    ddi_ui::screens::options::forget_last_section();
    let fold: ddi_ui::dev_widgets::FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    let (mut ui, env, _) = ddi_desktop::shell::theme_ui("start", fold);
    // 2560×1440: the layout's 1280×720 at a scale of 2 (the crops').
    let ratio = if size == [2560, 1440] { 2.0 } else { phone_ratio(size) };
    let css = [size[0] as f32 / ratio, size[1] as f32 / ratio];
    ui.handle(UiEvent::Resize { size: css, ratio });
    ui.set_design(ddi_ui::screens::design_for(&*env.look, css));
    let (screen, shared) = ddi_desktop::options::screen_in(&env, Some(player.clone()), None, None);
    ui.push(screen);
    let mut w = Window {
        shared: Some(shared.clone()),
        settle: 24,
        ..Window::new(ui, env, size)
    };
    let (p, tick) = (player.clone(), clock.0.clone());
    w.each_frame = Some(Box::new(move || {
        tick.fetch_add(1_000_000_000 / 60, Ordering::Relaxed);
        p.borrow_mut().tick();
        shared.take_pending();
    }));
    w.until(gpu, "the home", |env| env.state.borrow().options_view == "home");
    (w, player)
}

/// Frames until the preview is heard with its music and its line in.
fn heard_in(gpu: &mut Gpu, w: &mut Window, player: &SharedPlayer) {
    for _ in 0..common::SKIN_FRAMES {
        let ok = {
            let p = player.borrow();
            let g = p.given();
            p.heard().is_some()
                && g.iter().any(|l| l.starts_with("loop 0 music"))
                && g.iter().any(|l| l.starts_with("loop 0 line"))
        };
        if ok {
            return;
        }
        w.tick(gpu);
        // The decoder's and the line's threads run on the real clock.
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("never heard: {:?}", player.borrow().given());
}

/// The dial's value stepped (Left or Right) until it is `to`.
fn dial_to(gpu: &mut Gpu, w: &mut Window, to: usize) {
    for _ in 0..200 {
        let v = w.env.state.borrow().dial.as_ref().expect("the dial").value;
        if v == to {
            return;
        }
        let k = if v < to { "ArrowRight" } else { "ArrowLeft" };
        w.key(gpu, k, k);
    }
    panic!("never at {to}");
}

/// The announcers listed (the built-in's sounds found on a thread).
fn listed(gpu: &mut Gpu, w: &mut Window) {
    let shared = w.shared.clone().expect("Settings' state");
    for _ in 0..common::SKIN_FRAMES {
        if shared.model.borrow().world.announcers.iter().any(|(k, _)| k == ddi_library::announcer::BUILT_IN) {
            return;
        }
        w.tick(gpu);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the built-in announcer never listed");
}

/// The volumes' dials play the preview: the music and a line given to the
/// mixer, what is heard following the dial's level, the waveform drawn
/// from it (its curves' pieces in the picture), all of it stopped as the
/// dial closes; and the pictures where they are kept.
#[test]
fn the_volume_dials_play_and_draw_what_is_heard() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    let pictures = std::env::var_os("DDI_OFFSCREEN_PPM").is_some();
    for lang in ["en", "ja", "qps-ploc"] {
        assert!(ddi_l10n::set_language(lang));
        for size in [[1280, 720], [780, 1688]] {
            if !pictures && (lang != "en" || size != [1280, 720]) {
                continue;
            }
            for id in ["volume", "announcer_volume"] {
                store(Level::Basic, lang, 1.0);
                let (mut w, player) = window(&mut gpu, size);
                listed(&mut gpu, &mut w);
                open_section(&mut gpu, &mut w, "Sound");
                to_row(&mut gpu, &mut w, id);
                w.key(&mut gpu, "Enter", "Enter");
                w.open_drawn(&mut gpu);
                heard_in(&mut gpu, &mut w, &player);
                let given = player.borrow().given();
                assert!(given[0].starts_with("mix master"), "{given:?}");
                for (name, value) in [("full", 100), ("middle", 50), ("muted", 0)] {
                    dial_to(&mut gpu, &mut w, value);
                    // The line's moment heard with the music.
                    let mut drawn = false;
                    for _ in 0..common::SKIN_FRAMES {
                        w.tick(&mut gpu);
                        let at = player.borrow().heard().map_or(0.0, |h| h.at);
                        drawn = w.ui.bounds_of("DialPicture", "MusicFill0").is_some();
                        if (2.0..2.3).contains(&at) {
                            break;
                        }
                    }
                    let heard = player.borrow().heard().expect("heard");
                    let shown = ddi_ui::state::settings::slider_to_volume(value as f32 / 100.0);
                    let level = if id == "volume" { heard.levels.volume } else { heard.levels.voice };
                    assert!((level - shown).abs() < 1e-6, "{id} {name}: {level} for {shown}");
                    // Muted (the game's Volume at 0): nothing drawn but the
                    // middle line; else the music's curves.
                    let silent = id == "volume" && value == 0;
                    assert_eq!(drawn, !silent, "{id} {name}");
                    w.shot(&mut gpu, &format!("dial-{id}-{name}"), lang);
                }
                close(&mut gpu, &mut w);
                let given = player.borrow().given();
                assert_eq!(given.last().map(String::as_str), Some("stopped"), "{given:?}");
                assert!(player.borrow().heard().is_none());
                assert!(sound_preview::heard().is_none(), "the listener let go");
                if lang == "en" && size == [1280, 720] {
                    let line = given.iter().find(|l| l.starts_with("loop 0 line")).unwrap();
                    println!("{id}: {}", given.len());
                    for l in given.iter().take(12) {
                        println!("  {l}");
                    }
                    assert!(line.contains("on the voice's bus"), "{line}");
                }
            }
        }
    }
    let _ = ddi_l10n::set_language("en");
}

/// The clips (`DDI_SOUND_CLIP`): each volume's dial opened, its level
/// stepped down and up while the waveform moves, and the mixer's record.
#[test]
fn clips() {
    let Some(clips) = std::env::var_os("DDI_SOUND_CLIP").map(PathBuf::from) else {
        return;
    };
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    for id in ["volume", "announcer_volume"] {
        store(Level::Basic, "en", 0.6);
        let (mut w, player) = window(&mut gpu, [1280, 720]);
        listed(&mut gpu, &mut w);
        open_section(&mut gpu, &mut w, "Sound");
        to_row(&mut gpu, &mut w, id);
        w.key(&mut gpu, "Enter", "Enter");
        w.open_drawn(&mut gpu);
        heard_in(&mut gpu, &mut w, &player);
        let dir = clips.join(format!("{id}-dial"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("the clip's folder");
        w.clip = Some((dir.clone(), 0));
        w.frames(&mut gpu, 150);
        for k in ["ArrowLeft"; 6].into_iter().chain(["ArrowRight"; 10]).chain(["ArrowLeft"; 4]) {
            w.key(&mut gpu, k, k);
            w.frames(&mut gpu, 18);
        }
        w.frames(&mut gpu, 90);
        w.clip = None;
        close(&mut gpu, &mut w);
        std::fs::write(dir.join("mixer.txt"), player.borrow().given().join("\n") + "\n").expect("the record");
    }
}

/// The home at both levels (1280×720 and upright, English and Japanese)
/// and each tile cropped at a scale of 2; the Announcer's card and tiles.
#[test]
fn the_home_and_the_announcer() {
    if std::env::var_os("DDI_OFFSCREEN_PPM").is_none() {
        return;
    }
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        for level in [Level::Basic, Level::Advanced] {
            for size in [[1280, 720], [780, 1688], [2560, 1440]] {
                store(level, lang, ddi_ui::state::settings::DEFAULT_VOLUME);
                let (mut w, _player) = window(&mut gpu, size);
                listed(&mut gpu, &mut w);
                let lv = format!("{level:?}").to_lowercase();
                // Look's tile's still once the home has idled.
                let look = w.env.state.borrow().option_sections.iter().position(|s| s == "Look").unwrap();
                for _ in 0..common::SKIN_FRAMES {
                    if w.ui.actor(&format!("Tile{look}.Picture")).is_some() {
                        break;
                    }
                    w.tick(&mut gpu);
                }
                if size == [2560, 1440] {
                    // Each tile cropped (the layout's 1280×720 at a scale of 2).
                    w.frames(&mut gpu, 30);
                    let pixels = w.tick(&mut gpu);
                    let n = w.env.state.borrow().option_sections.len();
                    for i in 0..=n {
                        if let Some(img) = crop(&w, &pixels, &format!("Tile{i}")) {
                            common::shot(&format!("tile-{i}-{lv}-{lang}.png"), &img.0, img.1);
                        }
                    }
                    continue;
                }
                w.shot(&mut gpu, &format!("home-{lv}"), lang);
            }
        }
        // The Announcer's card and its chooser's tiles.
        store(Level::Basic, lang, ddi_ui::state::settings::DEFAULT_VOLUME);
        let (mut w, _player) = window(&mut gpu, [1280, 720]);
        listed(&mut gpu, &mut w);
        open_section(&mut gpu, &mut w, "Sound");
        to_row(&mut gpu, &mut w, "announcer");
        w.shot(&mut gpu, "announcer-card", lang);
        w.key(&mut gpu, "Enter", "Enter");
        w.open_drawn(&mut gpu);
        w.shot(&mut gpu, "announcer-tiles", lang);
        close(&mut gpu, &mut w);
    }
    let _ = ddi_l10n::set_language("en");
}

/// Actor `name` cropped (8 virtual pixels of ground round it) from
/// `pixels`, a frame of `w`: RGBA and its size.
fn crop(w: &Window, pixels: &[u8], name: &str) -> Option<(Vec<u8>, [u32; 2])> {
    let b = w.ui.visible_bounds(name)?;
    let vp = *w.ui.viewport();
    let a = vp.to_physical([b[0] - 8.0, b[1] - 8.0]);
    let c = vp.to_physical([b[2] + 8.0, b[3] + 8.0]);
    let [sw, sh] = w.size;
    let x0 = a[0].floor().clamp(0.0, sw as f32) as u32;
    let y0 = a[1].floor().clamp(0.0, sh as f32) as u32;
    let x1 = c[0].ceil().clamp(0.0, sw as f32) as u32;
    let y1 = c[1].ceil().clamp(0.0, sh as f32) as u32;
    if x1 <= x0 + 2 || y1 <= y0 + 2 {
        return None;
    }
    let mut out = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 4) as usize);
    for y in y0..y1 {
        let i = ((y * sw + x0) * 4) as usize;
        out.extend_from_slice(&pixels[i..i + ((x1 - x0) * 4) as usize]);
    }
    Some((out, [x1 - x0, y1 - y0]))
}
