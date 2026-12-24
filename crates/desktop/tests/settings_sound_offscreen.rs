//! Settings' sound previews and the home's tiles (round PX-B,
//! plan `ui-levels`, section 27) as the desktop window draws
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
    common::settings::store(level, lang, |settings| {
        // English as the system's (the tests' system languages).
        settings.language = (lang != "en").then(|| lang.into());
        settings.volume = volume;
    });
}

/// Settings over the start menu at `size`, on its home, with a player on
/// the test's clock that the window's loop ticks each frame (as the
/// window does), and the announcers listed.
fn window(gpu: &mut Gpu, size: [u32; 2]) -> (Window, SharedPlayer) {
    window_over(gpu, size, None)
}

/// A screen under Settings that brings itself back on demand, as a room's
/// song select does for its due stage's Go (`Cx::surface`).
struct Surfacer {
    go: Rc<std::cell::Cell<bool>>,
}

impl ddi_ui::screen::Screen for Surfacer {
    fn build(&mut self, _cx: &mut ddi_ui::screen::Cx) -> ddi_actor::Actor {
        ddi_ui::screens::frame("Surfacer", Vec::new())
    }

    fn update(&mut self, _dt: f32, _root: &mut ddi_actor::Actor, cx: &mut ddi_ui::screen::Cx) {
        if self.go.take() {
            cx.surface();
        }
    }
}

/// [`window`], Settings over `base` where given.
fn window_over(gpu: &mut Gpu, size: [u32; 2], base: Option<Surfacer>) -> (Window, SharedPlayer) {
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
    if let Some(base) = base {
        ui.push(base);
    }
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

/// Frames until scene `name` is heard (its music decoded on a thread).
fn heard_scene(gpu: &mut Gpu, w: &mut Window, name: &str) {
    for _ in 0..common::SKIN_FRAMES {
        if sound_preview::heard().is_some_and(|h| h.scene == name) {
            return;
        }
        w.tick(gpu);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("{name} never heard");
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
                        // The music's outline (round PX-F): its loudest
                        // over the whole loop, at the level shown, once
                        // read whole.
                        drawn = w.ui.bounds_of("DialPicture", "MusicOutlineFill0").is_some();
                        if (2.0..2.3).contains(&at) {
                            break;
                        }
                    }
                    let heard = player.borrow().heard().expect("heard");
                    let shown = ddi_ui::state::settings::slider_to_volume(value as f32 / 100.0);
                    let level = if id == "volume" { heard.levels.volume } else { heard.levels.voice };
                    assert!((level - shown).abs() < 1e-6, "{id} {name}: {level} for {shown}");
                    // Muted (the game's Volume at 0): the lines rest flat,
                    // no outline; else the music's outline.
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

/// A volume's dial closed from outside (a room's due stage's Go
/// surfacing the room under Settings; review 3, settings-sound-motion F1):
/// the preview stopped and the game's Volume given back to the one stored,
/// as the dial's own Back gives it.
#[test]
fn a_volume_dial_closed_from_outside_puts_the_volume_back() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    store(Level::Basic, "en", 1.0);
    let go = Rc::new(std::cell::Cell::new(false));
    let (mut w, player) = window_over(&mut gpu, [1280, 720], Some(Surfacer { go: go.clone() }));
    listed(&mut gpu, &mut w);
    open_section(&mut gpu, &mut w, "Sound");
    to_row(&mut gpu, &mut w, "volume");
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    heard_in(&mut gpu, &mut w, &player);
    dial_to(&mut gpu, &mut w, 10);
    let shown = ddi_ui::state::settings::slider_to_volume(0.1);
    assert_eq!(player.borrow().volume(), Some(shown), "the dial's level heard");
    go.set(true);
    for _ in 0..240 {
        if !w.ui.layers().iter().any(|l| l.name == "options") {
            break;
        }
        w.tick(&mut gpu);
    }
    assert!(!w.ui.layers().iter().any(|l| l.name == "options"), "Settings left: {:?}", w.ui.layers());
    assert!(w.env.state.borrow().dial.is_none());
    w.frames(&mut gpu, 4);
    let given = player.borrow().given();
    assert_eq!(given.last().map(String::as_str), Some("stopped"), "{given:?}");
    assert!(player.borrow().heard().is_none());
    assert_eq!(player.borrow().volume(), Some(1.0), "the Volume stored, heard again");
    assert_eq!(Settings::load().volume, 1.0, "nothing stored");
}

/// A preview's line (a volume's dial, an announcer parameter's tile)
/// picked by resolving the announcer's choices off the window's thread
/// (review 3, settings-sound-motion F4: a pack's script never run in a
/// key's handler), and still said.
#[test]
fn a_previews_line_is_picked_off_the_window_thread() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    store(Level::Basic, "en", 1.0);
    let (mut w, player) = window(&mut gpu, [1280, 720]);
    listed(&mut gpu, &mut w);
    open_section(&mut gpu, &mut w, "Sound");
    to_row(&mut gpu, &mut w, "announcer_volume");
    let before = ddi_desktop::preview::resolved_on_this_thread();
    w.key(&mut gpu, "Enter", "Enter");
    w.open_drawn(&mut gpu);
    heard_in(&mut gpu, &mut w, &player);
    assert_eq!(ddi_desktop::preview::resolved_on_this_thread(), before, "resolved on the window's thread");
    close(&mut gpu, &mut w);
}

/// The announcer's line said as its share of the volume is stepped on its
/// card (Settings' press that chooses or tunes the announcer): picked by
/// resolving the announcer's choices off the window's thread, as a
/// preview's is, and still said.
#[test]
fn an_announcer_press_picks_its_line_off_the_window_thread() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    store(Level::Basic, "en", 1.0);
    let (mut w, _player) = window(&mut gpu, [1280, 720]);
    listed(&mut gpu, &mut w);
    open_section(&mut gpu, &mut w, "Sound");
    to_row(&mut gpu, &mut w, "announcer_volume");
    let before = ddi_desktop::preview::resolved_on_this_thread();
    // What it says, as records (round QL).
    let said = common::said::Said::new();
    w.key(&mut gpu, "NumpadSubtract", "-");
    let told = || {
        said.count("the announcer's sample said") + said.count("the announcer's sample was not played")
    };
    for _ in 0..common::SKIN_FRAMES {
        if told() > 0 {
            break;
        }
        w.tick(&mut gpu);
        // The line's thread runs on the real clock.
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(said.count("the announcer's sample was not played"), 0, "{:#?}", said.lines());
    assert_eq!(said.count("the announcer's sample said"), 1, "the line said");
    assert_eq!(ddi_desktop::preview::resolved_on_this_thread(), before, "resolved on the window's thread");
}

/// Assist clap's and Mine sound's tiles (round PX-D): the focused tile
/// plays its scene (the sample song's music from where the scene's bar
/// is, and on the On tile the game's clap or mine sound at the seconds
/// the scene's play makes them), given to the mixer at exactly those
/// seconds; the Off tile the music alone; the live tiles' clock the
/// second heard; the strip under the On tile drawing the sound's outline
/// (round PX-F) whether it sounds or not, under the Off tile none; all of
/// it stopped as the chooser closes.
#[test]
fn the_clap_and_mine_tiles_play_their_scenes() {
    use ddi_ui::screens::options_sounds;
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    assert!(ddi_l10n::set_language("en"));
    for (id, what) in [("assist_clap", "clap"), ("mine_sound", "mine")] {
        store(Level::Advanced, "en", 0.6);
        let (mut w, player) = window(&mut gpu, [1280, 720]);
        open_section(&mut gpu, &mut w, "Sound");
        to_row(&mut gpu, &mut w, id);
        w.key(&mut gpu, "Enter", "Enter");
        w.open_drawn(&mut gpu);
        // The chosen tile focused and heard (Mine sound is On by
        // default), then Off: the music alone.
        let chosen = usize::from(id == "mine_sound" && Settings::default().mine_sound);
        heard_scene(&mut gpu, &mut w, options_sounds::scene_name(id, chosen));
        if chosen == 1 {
            w.key(&mut gpu, "ArrowLeft", "ArrowLeft");
        }
        let off = options_sounds::scene_name(id, 0);
        heard_scene(&mut gpu, &mut w, off);
        let given = player.borrow().given();
        let from = given.iter().rposition(|l| l.starts_with(&format!("{off} master"))).expect("Off's mix");
        let given = &given[from..];
        assert!(given.iter().any(|l| l.starts_with(&format!("{off} master 0.600"))), "{given:?}");
        assert!(!given.iter().any(|l| l.contains(&format!(" {what} at "))), "{given:?}");
        // On: the cues at the scene's seconds, each loop.
        w.key(&mut gpu, "ArrowRight", "ArrowRight");
        let on = options_sounds::scene_name(id, 1);
        heard_scene(&mut gpu, &mut w, on);
        let scene = options_sounds::tile_scene(id, 1).expect("its scene");
        let given = player.borrow().given();
        let start = given.iter().rposition(|l| l.starts_with(&format!("{on} master"))).expect("the On tile's mix");
        let given = &given[start..];
        assert!(given.iter().any(|l| l == &format!("made {what}")), "{given:?}");
        let ats: Vec<f64> = given
            .iter()
            .filter(|l| l.starts_with("loop 0 ") && l.contains(&format!(" {what} at ")))
            .map(|l| {
                let plus = l.split("(+").nth(1).expect("its second");
                plus.split(')').next().unwrap().parse().unwrap()
            })
            .collect();
        let want: Vec<f64> = scene.cues.iter().map(|c| c.at).collect();
        assert_eq!(ats.len(), want.len(), "{given:?}");
        for (a, b) in ats.iter().zip(&want) {
            assert!((a - b).abs() < 0.0006, "{a} for {b}");
        }
        assert!(given.iter().any(|l| l.starts_with("loop 0 music")), "{given:?}");
        if std::env::var_os("DDI_OFFSCREEN_PPM").is_some() {
            let record: Vec<String> = given.iter().take(24).cloned().collect();
            println!("{id}:\n  {}", record.join("\n  "));
        }
        // The live tiles' clock is the second heard; the strip draws the
        // sound's outline, read whole within a few frames, and the music's
        // under both (some thirty-four frames' reading from when the music
        // was made: the On tile, its music kept, may be heard before).
        let mut outlined = false;
        for _ in 0..(scene.length * 60.0) as usize + 30 {
            w.tick(&mut gpu);
            let heard = sound_preview::heard().expect("heard");
            assert_eq!(options_sounds::clock(id), Some(heard.at));
            if w.ui.bounds_of("Tile1", "EventsOutlineFill0").is_some()
                && w.ui.bounds_of("Tile0", "MusicOutlineFill0").is_some()
            {
                outlined = true;
                break;
            }
        }
        assert!(
            w.ui.bounds_of("Tile1", "EventsOutlineFill0").is_some(),
            "{id}: the strip never drew its sound's outline"
        );
        assert!(outlined, "Off: the music's outline");
        assert!(w.ui.bounds_of("Tile0", "EventsOutlineFill0").is_none(), "Off shows no sound");
        if std::env::var_os("DDI_OFFSCREEN_PPM").is_some() {
            w.shot(&mut gpu, &format!("{id}-tiles"), "en");
        }
        // A clip of the On tile heard for one loop of its sound.
        if let Some(clips) = std::env::var_os("DDI_SOUND_CLIP").map(PathBuf::from) {
            let dir = clips.join(id);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("the clip's folder");
            w.clip = Some((dir, 0));
            w.frames(&mut gpu, (scene.length * 60.0) as usize);
            w.clip = None;
        }
        close(&mut gpu, &mut w);
        let given = player.borrow().given();
        assert_eq!(given.last().map(String::as_str), Some("stopped"), "{given:?}");
        assert!(sound_preview::heard().is_none());
    }
}

/// The sample song the clap's and the mine's tiles play is the one their
/// scenes are timed for: [`options_sounds::SAMPLE_BPM`] through its
/// preview's first four bars, its preview starting on a bar line.
#[test]
fn the_sample_song_keeps_the_scenes_tempo() {
    let id = ddi_ui::screens::sample::bundled().into_iter().map(|s| s.id).next().expect("a bundled song");
    let song = PreviewSong::bundled(&id).expect("its preview");
    let dir = song.music.parent().unwrap();
    let chart = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|e| e == "ssc" || e == "sm"))
        .expect("its simfile");
    let ext = chart.extension().unwrap().to_str().unwrap().to_string();
    let parsed = ddi_chart::formats::sm::parse_simfile(&std::fs::read_to_string(&chart).unwrap(), &ext).unwrap();
    let bpm = ddi_ui::screens::options_sounds::SAMPLE_BPM;
    let beat = parsed.timing.beat_at(song.from);
    assert!((beat / 4.0 - (beat / 4.0).round()).abs() < 1e-3, "{id}: preview at beat {beat}");
    let later = parsed.timing.beat_at(song.from + 16.0 * 60.0 / bpm);
    assert!((later - beat - 16.0).abs() < 1e-3, "{id}: {beat} → {later}");
}

/// Calibration's picture (round PX-D) in its two forms, drawn as the
/// game draws a chooser's tiles: the still (the card's) and the
/// animation (a beat at a quarter speed), side by side, the animation the
/// focused, live tile; with `DDI_OFFSCREEN_PPM` their pictures and, with
/// `DDI_SOUND_CLIP`, the animation's frames. Its card's still is the
/// gallery's. The longest frame while they come, and over a second of the
/// animation, printed.
#[test]
fn calibration_pictures() {
    use ddi_ui::screens::chooser::{Area, ChooserDialog, Group, Host, Liveness, Spec, Tile};
    use ddi_ui::screens::options_calibration as cal;
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut gpu = Gpu::new(device, queue, FORMAT);
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        store(Level::Basic, lang, 0.6);
        let (mut w, _player) = window(&mut gpu, [2560, 1440]);
        open_section(&mut gpu, &mut w, "Sound");
        to_row(&mut gpu, &mut w, "calibrate");
        let settings = w.shared.as_ref().unwrap().model.borrow().settings.clone();
        let tile = |value, picture| Tile {
            group: 0,
            value,
            label: String::new(),
            note: String::new(),
            key: String::new(),
            picture,
        };
        let spec = Spec {
            title: String::from(ddi_l10n::msg::options::calibration()),
            lead: String::from(ddi_l10n::msg::options::calibration_description()),
            legend: String::new(),
            groups: vec![Group {
                id: "calibrate".into(),
                heading: None,
                chosen: 1,
            }],
            tiles: vec![tile(0, cal::still(&settings)), tile(1, cal::animated(&settings))],
            picture: cal::NATURAL,
            columns: 2,
            live: Liveness::Focused,
            notes: 2,
            pointer: None,
        };
        let area = Area {
            screen: [1280.0, 720.0],
            zoom: 1.0,
            panel: [0.0, 56.0, 1280.0, 608.0],
            upright: false,
        };
        let host = Host {
            pick: Rc::new(|_, _, _| {}),
            respec: Rc::new(|| None),
            sound: None,
            clock: None,
        };
        let longest = w.longest;
        w.longest = 0.0;
        assert!(w.ui.push_dialog(ChooserDialog::new(w.env.clone(), spec, area, host)));
        w.open_drawn(&mut gpu);
        w.frames(&mut gpu, 60);
        println!("calibration {lang}: longest frame while it came {:.1} ms (before: {:.1})", w.longest * 1e3, longest * 1e3);
        let pixels = w.tick(&mut gpu);
        for (k, name) in ["still", "animated"].into_iter().enumerate() {
            if let Some(c) = common::settings::crop(&w, &pixels, &format!("Tile{k}"), 8.0) {
                common::shot(&format!("calibration-{name}-{lang}.png"), &c.rgba, c.size);
            }
        }
        w.shot(&mut gpu, "calibration-tiles", lang);
        w.longest = 0.0;
        if lang == "en"
            && let Some(clips) = std::env::var_os("DDI_SOUND_CLIP").map(PathBuf::from)
        {
            let dir = clips.join("calibration");
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("the clip's folder");
            w.clip = Some((dir, 0));
            w.frames(&mut gpu, 480);
            w.clip = None;
        } else {
            w.frames(&mut gpu, 60);
        }
        println!("calibration {lang}: longest frame while it moved {:.1} ms", w.longest * 1e3);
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
                        if let Some(c) =
                            common::settings::crop(&w, &pixels, &format!("Tile{i}"), 8.0)
                        {
                            common::shot(&format!("tile-{i}-{lv}-{lang}.png"), &c.rgba, c.size);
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
