//! The announcer over a play as the window runs it (`play::host`,
//! plan `announcers`, step 4), offscreen on a fake clock with no
//! sound device: an announcer of generated tones in a song folder's
//! `Announcers/`, chosen in the settings, its sounds decoded behind the
//! prompt; an autoplayed play, quickly restarted two seconds in, speaks
//! `gameplay restart` (ours, step 6), cleared for its Absolute Dito at
//! its end (DDI's lamp's line alone, plan `announcer-revamp`, step 2),
//! and the results' cheer; song select's intro and a chosen song's
//! comment speak on the preview player (step 5).
//! Skipped where there is no GPU adapter (CI).

mod common;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use ddi_desktop::gpu;
use ddi_desktop::play::Request;
use ddi_desktop::play::host::{Device, Host};
use ddi_platform::HostTime;
use ddi_platform::history::MemoryPlayStore;
use ddi_platform::storage::{self, MemoryStore};
use ddi_ui::event::UiEvent;
use ddi_ui::state::history::Plays;
use ddi_ui::state::settings::Settings;

const SIZE: [u32; 2] = [640, 360];

/// `seconds` of a 16-bit mono WAV tone at 48 kHz.
fn wav(seconds: f64) -> Vec<u8> {
    let n = (48_000.0 * seconds) as usize;
    let samples: Vec<f32> = (0..n)
        .map(|i| ((i as f64 * 440.0 * std::f64::consts::TAU / 48_000.0).sin() * 0.25) as f32)
        .collect();
    ddi_library::wav::write(&[samples], 48_000)
}

#[test]
fn an_announcer_speaks_over_a_play_and_its_results() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    // A song folder with an announcer of tones.
    let root = std::env::temp_dir()
        .join("ddi-desktop-tests")
        .join(format!("announcer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let tone = wav(0.3);
    for line in [
        "gameplay ready",
        "gameplay here we go normal",
        "gameplay comment good",
        "gameplay cleared",
        "evaluation full combo w1",
        "evaluation cheer",
        "select music intro",
        "select music comment new",
        "gameplay restart",
        "gameplay full combo w1",
    ] {
        let dir = root.join("Announcers/Tones").join(line);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.wav"), &tone).unwrap();
    }
    storage::install(Rc::new(MemoryStore::default()));
    // Without the dancing hand: with it, a quick restart goes back
    // through its prompt to warm a fresh hand (`play::host`'s restart),
    // so the play this test follows would end at the restart.
    Settings {
        announcer: Some("tones".into()),
        dancing_hand: false,
        ..Settings::default()
    }
    .save();
    ddi_desktop::library::set_extra_folders(std::slice::from_ref(&root));

    let (device, queue) = gpu::device(&adapter).unwrap();
    let (mut ui, env) = common::ui::theme("select", common::ui::lowercase(), SIZE, false);
    ui.update(0.5);
    let store = Rc::new(MemoryPlayStore::default());
    let mut host = Host::new(Rc::default(), Some(Plays::new(store)));
    // What the play and song select say, as records (round QL).
    let records = common::said::Said::new();
    let clock = common::rig::fake_clock(&mut host);
    let formats = common::gpu::formats();
    let dev = || Device {
        device: &device,
        queue: &queue,
        formats,
    };
    let target = common::gpu::Target::new(&device, SIZE);

    // Read, and the voice decoded (it never holds Start): waited for by
    // asking, never by counting (review tests-1).
    *host.requested.borrow_mut() = Some(Request::song("beatucada", 2, true));
    let mut waited = 0;
    while !host.prompt_ready() || !host.voice_loaded() {
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        ui.update(0.05);
        std::thread::sleep(std::time::Duration::from_millis(20));
        waited += 1;
        assert!(waited < 1000, "the song was never read");
    }
    ui.handle(UiEvent::Key(ddi_ui::event::KeyEvent::down(
        "Enter", "Enter",
    )));
    ui.handle(UiEvent::Key(ddi_ui::event::KeyEvent::up("Enter", "Enter")));
    ui.update(0.05);
    host.poll(&mut ui, &env, Some(dev()), 48_000);
    assert!(host.playing(), "{:?}", ui.layers());
    let mut frames = 0;
    while host.playing() {
        let now = clock.fetch_add(1_000_000_000 / 60, Ordering::SeqCst) + 1_000_000_000 / 60;
        // R pressed twice, two seconds in: the play starts again.
        if let Some(pressed) = match frames {
            120 | 130 => Some(true),
            121 | 131 => Some(false),
            _ => None,
        } {
            host.feed.borrow_mut().edges.push(ddi_platform::RawInput {
                device: ddi_platform::DeviceId::Keyboard,
                control: "KeyR".into(),
                pressed,
                host_time: HostTime(now as f64 / 1e9),
                slot: 0,
            });
        }
        common::rig::draw(&mut host, &dev(), &target, &mut ui, &env, now);
        frames += 1;
        assert!(frames < 60 * 300, "the play never ended");
    }
    let said = records.spoken();
    assert!(
        records.endings().iter().any(|e| e.starts_with("restarted")),
        "{:#?}",
        records.lines()
    );
    // The play begun again: opened by its own line.
    assert_eq!(said.first().map(String::as_str), Some("gameplay restart"), "{said:?}");
    // Under DDI the play's end says its lamp's line alone: the autoplay's
    // Absolute Dito, cleared (plan `announcer-revamp`, section 2.21).
    assert_eq!(said.last().map(String::as_str), Some("gameplay cleared"), "{said:?}");
    assert!(!said.iter().any(|l| l.contains("full combo")), "{said:?}");
    eprintln!("{said:?}");
    let summary = records.last("the play's announcer").expect("the play's announcer");
    assert_eq!(common::said::text(&summary, "not_decoded").as_deref(), Some("none"));
    // The results' line waits for their grade to land (round AN): said
    // once the reveal ends, not as the play ended.
    assert!(!said.iter().any(|l| l.contains("evaluation")), "{said:?}");
    for _ in 0..600 {
        ui.update(1.0 / 60.0);
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        if records.count("the results' line said") > 0 {
            break;
        }
    }
    // Said once the reveal was over: the grade at rest, every number
    // counted.
    assert!(!env.state.borrow().revealing);
    assert_eq!(
        records.field("the results' line said", "lines"),
        // Under DDI the grade's line, Absolute Dito's falling back on
        // `aaaaa` and `aaaa`, none of which this pack has; no full
        // combo line on the results (the play's end told the lamp).
        ["evaluation cheer"],
        "{:#?}",
        records.lines()
    );

    // Song select's lines on the preview player: the intro, asked before
    // its sound was decoded, spoken once it is; then a comment at once.
    use ddi_library::announcer::{Comment, Line};
    let mut p = ddi_desktop::preview::Player::with(
        ddi_desktop::audio::Audio::silent(0.8),
        ddi_desktop::preview::PreviewSong::bundled,
    );
    let menu = || records.field("song select's line said", "line");
    p.announce_menu(Line::SelectMusicIntro);
    // Decoded on a thread: waited for, bounded only against a hang.
    let until = std::time::Instant::now() + common::rig::HUNG;
    while menu().is_empty() && std::time::Instant::now() < until {
        p.tick();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    p.announce_menu(Line::SelectMusic(Comment::New));
    // The pack has no `hard`: nothing.
    p.announce_menu(Line::SelectMusic(Comment::Hard));
    assert_eq!(menu(), ["select music intro", "select music comment new"]);
    let _ = std::fs::remove_dir_all(&root);
}

/// Ours, which comes with the game, in each of its languages: song
/// select's lines read from the assets and decoded, with no song folder
/// at all (plan `announcers`, "Packs of our own", "One built-in
/// announcer").
#[test]
fn ours_speak_from_the_assets() {
    use ddi_library::announcer::{Comment, Line};
    use ddi_ui::state::settings::ParamValue;
    common::indexes();
    storage::install(Rc::new(MemoryStore::default()));
    for key in ["en", "ja"] {
        let mut settings = Settings::default();
        assert_eq!(settings.announcer.as_deref(), Some("bundled:clank"));
        settings.set_announcer_param(
            "bundled:clank",
            "Language",
            Some(ParamValue::Text(key.into())),
            None,
        );
        settings.save();
        let mut p = ddi_desktop::preview::Player::with(
            ddi_desktop::audio::Audio::silent(0.8),
            ddi_desktop::preview::PreviewSong::bundled,
        );
        // What it says, as records (round QL).
        let records = common::said::Said::new();
        let spoken = || records.field("song select's line said", "line");
        p.announce_menu(Line::SelectMusicIntro);
        let until = std::time::Instant::now() + common::rig::HUNG;
        while spoken().is_empty() && std::time::Instant::now() < until {
            p.tick();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        p.announce_menu(Line::SelectMusic(Comment::Hard));
        // (Decoded after the intro's sounds, all of them now: spoken once
        // decoded, while it is due.)
        while spoken().len() < 2 && std::time::Instant::now() < until {
            p.tick();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(
            spoken(),
            ["select music intro", "select music comment hard"],
            "{key}"
        );
        // Each entering of song select speaks its intro once (round D):
        // six more enterings, six more lines on the mixer, never two. Each
        // once the line before is over (round S2a: one asked for while
        // another speaks waits for it).
        for n in 1..=6 {
            p.run_menu_clock(std::time::Duration::from_secs(10));
            p.announce_menu(Line::SelectMusicIntro);
            p.tick();
            assert_eq!(spoken().len(), 2 + n, "{key}: {:?}", spoken());
        }
    }
}
