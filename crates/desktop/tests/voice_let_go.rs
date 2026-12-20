//! The announcer's sounds kept decoded from one play to the next
//! (`ddi_session::announcer::cache`) let go where the game finds no voice
//! to load (review 6, shells L1): song select's lines asked for on the
//! preview player, and a play's prompt as the window runs it (offscreen,
//! skipped where there is no GPU adapter), with the announcer's lines at
//! None. Counted, never timed: its own test binary, so the run's store
//! of sounds is this test's alone.

mod common;
use std::rc::Rc;

use ddi_desktop::gpu;
use ddi_desktop::play::Request;
use ddi_desktop::play::host::{Device, Host};
use ddi_desktop::play::voice::{VoiceLoad, hold_test_voices, kept_sounds, let_go_of_sounds};
use ddi_library::announcer::Line;
use ddi_platform::history::MemoryPlayStore;
use ddi_platform::storage::{self, MemoryStore};
use ddi_ui::state::history::Plays;
use ddi_ui::state::settings::{AnnouncerLines, Settings};

const SIZE: [u32; 2] = [640, 360];

/// The built-in announcer at `lines`, the dancing hand off.
fn speak(lines: AnnouncerLines) {
    let mut s = Settings {
        dancing_hand: false,
        ..Settings::default()
    };
    s.set_lines(lines);
    s.save();
}

/// Song select's sounds of the built-in announcer decoded to the last
/// (and kept): how many are kept.
fn fill() -> usize {
    let mut load = VoiceLoad::start(
        ddi_library::announcer::BUILT_IN.to_string(),
        Vec::new(),
        ddi_session::announcer::For::Menu,
        ddi_session::announcer::kept::Takes::Run,
        None,
        48_000,
        None,
    );
    let until = std::time::Instant::now() + common::rig::HUNG;
    while !load.done() {
        assert!(std::time::Instant::now() < until, "the voice never loaded");
        load.poll();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let (n, bytes) = kept_sounds();
    assert!(
        n > 0 && n == load.sounds() && bytes > 0,
        "{n} kept, {bytes} bytes"
    );
    n
}

#[test]
fn the_sounds_kept_are_let_go_where_no_voice_is_loaded() {
    common::indexes();
    storage::install(Rc::new(MemoryStore::default()));
    speak(AnnouncerLines::Normal);
    fill();
    // Song select's line asked for at None: nothing to say, nothing kept.
    speak(AnnouncerLines::None);
    let mut p = ddi_desktop::preview::Player::with(
        ddi_desktop::audio::Audio::silent(0.8),
        ddi_desktop::preview::PreviewSong::bundled,
    );
    p.announce_menu(Line::SelectMusicIntro);
    assert_eq!(kept_sounds(), (0, 0), "song select at None");

    // Review 7: a voice still loading as they are let go (song select's,
    // the announcer turned off meanwhile) speaks its sounds, and keeps
    // none of them for the game.
    speak(AnnouncerLines::Normal);
    hold_test_voices(true);
    let mut load = VoiceLoad::start(
        ddi_library::announcer::BUILT_IN.to_string(),
        Vec::new(),
        ddi_session::announcer::For::Menu,
        ddi_session::announcer::kept::Takes::Run,
        None,
        48_000,
        None,
    );
    let_go_of_sounds();
    hold_test_voices(false);
    let until = std::time::Instant::now() + common::rig::HUNG;
    while !load.done() {
        assert!(std::time::Instant::now() < until, "the voice never loaded");
        load.poll();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(load.sounds() > 0, "its own sounds");
    assert_eq!(kept_sounds(), (0, 0), "a voice begun before the letting go");

    // A play's prompt at None.
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    speak(AnnouncerLines::Normal);
    fill();
    speak(AnnouncerLines::None);
    let (device, queue) = gpu::device(&adapter).unwrap();
    let (mut ui, env) = common::ui::theme("select", common::ui::lowercase(), SIZE, false);
    ui.update(0.5);
    let store = Rc::new(MemoryPlayStore::default());
    let mut host = Host::new(Rc::default(), Some(Plays::new(store)));
    let _clock = common::rig::fake_clock(&mut host);
    let formats = common::gpu::formats();
    let dev = || Device {
        device: &device,
        queue: &queue,
        formats,
    };
    *host.requested.borrow_mut() = Some(Request::song("beatucada", 2, true));
    let until = std::time::Instant::now() + common::rig::HUNG;
    while !host.prompt_ready() {
        assert!(std::time::Instant::now() < until, "the song was never read");
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        ui.update(0.05);
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(kept_sounds(), (0, 0), "a play's prompt at None");
}
