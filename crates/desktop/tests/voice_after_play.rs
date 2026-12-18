//! The announcer's sounds decoded after a play has ended, as the window
//! runs it (`play::host`), offscreen on a fake clock with no sound
//! device: the results take them in, and their line is said with them
//! (review 5: the host took the voice's sounds in only at the prompt and
//! during the play). Skipped where there is no GPU adapter (CI).

mod common;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use ddi_desktop::gpu;
use ddi_desktop::play::Request;
use ddi_desktop::play::host::{Device, Host};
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
fn the_results_take_in_sounds_decoded_after_the_play() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let root = std::env::temp_dir()
        .join("ddi-desktop-tests")
        .join(format!("voice-after-play-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let tone = wav(0.3);
    for line in ["gameplay cleared", "evaluation cheer"] {
        let dir = root.join("Announcers/Tones").join(line);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.wav"), &tone).unwrap();
    }
    storage::install(Rc::new(MemoryStore::default()));
    Settings {
        announcer: Some("tones".into()),
        dancing_hand: false,
        ..Settings::default()
    }
    .save();
    ddi_desktop::library::set_extra_folders(std::slice::from_ref(&root));
    // The voice's thread held until the play is over.
    ddi_desktop::play::voice::hold_test_voices(true);

    let (device, queue) = gpu::device(&adapter).unwrap();
    let (mut ui, env) = common::ui::theme("select", common::ui::lowercase(), SIZE, false);
    ui.update(0.5);
    let store = Rc::new(MemoryPlayStore::default());
    let mut host = Host::new(Rc::default(), Some(Plays::new(store)));
    let records = common::said::Said::new();
    let clock = common::rig::fake_clock(&mut host);
    let formats = common::gpu::formats();
    let dev = || Device {
        device: &device,
        queue: &queue,
        formats,
    };
    let target = common::gpu::Target::new(&device, SIZE);

    *host.requested.borrow_mut() = Some(Request::song("beatucada", 2, true));
    let mut waited = 0;
    while !host.prompt_ready() {
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        ui.update(0.05);
        std::thread::sleep(std::time::Duration::from_millis(20));
        waited += 1;
        assert!(waited < 1000, "the song was never read");
    }
    assert!(!host.voice_loaded());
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
        common::rig::draw(&mut host, &dev(), &target, &mut ui, &env, now);
        frames += 1;
        assert!(frames < 60 * 300, "the play never ended");
    }
    // The play over, nothing said; its sounds come now, before the
    // results' grade lands (the UI's clock still).
    assert!(records.spoken().is_empty(), "{:?}", records.spoken());
    ddi_desktop::play::voice::hold_test_voices(false);
    let until = std::time::Instant::now() + common::rig::HUNG;
    while !host.voice_loaded() {
        assert!(
            std::time::Instant::now() < until,
            "the results never took the sounds in"
        );
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for _ in 0..600 {
        ui.update(1.0 / 60.0);
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        if records.count("the results' line said") > 0 {
            break;
        }
    }
    assert_eq!(
        records.field("the results' line said", "lines"),
        ["evaluation cheer"],
        "{:#?}",
        records.lines()
    );
    let _ = std::fs::remove_dir_all(&root);
}
