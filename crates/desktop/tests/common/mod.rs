//! What the desktop's tests share: the bundled songs' and noteskins'
//! indexes (`target/songs/index.json`, `target/noteskins/index.json`),
//! which Trunk's builds and `just test` write, written here when a fresh
//! checkout has none; the GPU or a skip and the picture drawn into
//! ([`gpu`]); the theme's UI and a person's keys and taps ([`ui`]); the
//! play host offscreen on a fake clock ([`rig`]); the practice room
//! ([`practice`]); an online room over the fake room ([`online`]) and
//! the server's shares faked on a loopback port ([`shares`]); a song
//! played offscreen ([`offscreen_play`]); Find songs' plugins, presses
//! and waits ([`sources`]) and a window's run over found songs
//! ([`find`]); a play kept as a file and a folder's listing ([`kept`]); a song's scripts loaded in turns ([`script_turns`]);
//! Settings' window offscreen ([`settings`]); what was said, read from
//! the records ([`said`]); a battle stage's results ([`stage`]); and the
//! pictures kept ([`shot`]).
#![allow(dead_code)]

pub mod find;
pub mod gpu;
pub mod kept;
pub mod offscreen_play;
pub mod online;
pub mod practice;
pub mod rig;
pub mod said;
pub mod script_turns;
pub mod settings;
pub mod shares;
pub mod sources;
pub mod stage;
pub mod ui;

use std::path::Path;
use std::sync::Once;

/// A sine of `hz` for `seconds` at `gain`, 48 kHz mono, as a WAV file's
/// bytes.
pub fn tone(seconds: f64, hz: f64, gain: f64) -> Vec<u8> {
    let n = (48_000.0 * seconds) as usize;
    let samples: Vec<f32> = (0..n)
        .map(|i| ((i as f64 * hz * std::f64::consts::TAU / 48_000.0).sin() * gain) as f32)
        .collect();
    ddi_library::wav::write(&[samples], 48_000)
}

/// The system's languages English (`DDI_SYSTEM_LANGUAGES=en-US`,
/// `ddi_desktop::shell::system_languages`) for every test of a binary
/// that has these helpers, where the run names none: the UI speaks
/// English whatever the machine's languages (a developer's or a CI
/// image's in Japanese would see Japanese in assertions and pictures). A
/// test that means a system in another language sets its own before it
/// makes a UI (`tests/system_language.rs`, which has no helpers). Set
/// before `main`, so before any thread of the run reads the environment.
#[used]
#[cfg_attr(
    any(target_os = "linux", target_os = "android", target_os = "freebsd"),
    unsafe(link_section = ".init_array")
)]
#[cfg_attr(target_vendor = "apple", unsafe(link_section = "__DATA,__mod_init_func"))]
#[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
static ENGLISH_SYSTEM: extern "C" fn() = english_system;

extern "C" fn english_system() {
    if std::env::var_os("DDI_SYSTEM_LANGUAGES").is_none() {
        // SAFETY: run before `main`, while the process has one thread.
        unsafe { std::env::set_var("DDI_SYSTEM_LANGUAGES", "en-US") };
    }
}

/// The stack a test without the harness runs its body on ([`as_a_test`]),
/// bytes: libtest's own threads' 2 MiB, which every test with the
/// harness runs on, twice over. Round VF measured `found_plays`' body
/// in a debug build: Windows' main thread's 1 MiB overflowed in CI; on
/// macOS (arm64) its main thread overflowed at 896 KiB and passed at
/// 960 KiB, 645 KB of it the test's own frame (three runs, each holding
/// a play host, in one function), about 290 KB a play's prompt readied
/// under it (`Host::poll`, `Host::ready`).
pub const TEST_STACK: usize = 4 << 20;

/// The stack `found_plays` runs its body on (round FU): half of
/// Windows' main thread's 1 MiB, which the window's thread has, so that
/// a play's path growing back by value fails here, on every system. Its
/// body took 896 to 960 KiB before round FU (a debug build on macOS,
/// arm64) and takes over 256 and at most 384 KiB since (three runs at
/// 512 KiB, one each at 384 and 448 passed; one at 256 overflowed).
pub const PLAY_TEST_STACK: usize = 512 << 10;

/// Runs a test's `body` as the harness runs a test (round VF): on a
/// thread of its own named `name`, with [`TEST_STACK`] of stack, joined,
/// its panic passed on, so that a test without the harness never runs on
/// the process's main thread, whose stack is the system's (1 MiB on
/// Windows, 8 MiB on macOS and Linux). TESTS ONLY,
/// `DDI_TEST_STACK_KB=N`: that stack instead (Windows' main thread's,
/// `1024`, to see what it takes).
pub fn as_a_test(name: &str, body: impl FnOnce() + Send + 'static) {
    as_a_test_on(name, TEST_STACK, body);
}

/// [`as_a_test`] on `stack` bytes of stack (`DDI_TEST_STACK_KB` still
/// overriding it).
pub fn as_a_test_on(name: &str, stack: usize, body: impl FnOnce() + Send + 'static) {
    let stack = std::env::var("DDI_TEST_STACK_KB")
        .ok()
        .and_then(|kb| kb.parse::<usize>().ok())
        .map_or(stack, |kb| kb << 10);
    let test = std::thread::Builder::new()
        .name(name.to_string())
        .stack_size(stack)
        .spawn(body)
        .expect("the test's thread");
    if let Err(panic) = test.join() {
        std::panic::resume_unwind(panic);
    }
}

/// Writes the indexes the bundled songs and noteskins are listed from,
/// when they are missing (`cargo run -p xtask -- gen-songs`,
/// `gen-noteskins`), once a test binary.
pub fn indexes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for (index, task) in [
            ("target/songs/index.json", "gen-songs"),
            ("target/noteskins/index.json", "gen-noteskins"),
            ("target/announcers/index.json", "gen-announcers"),
        ] {
            if root.join(index).is_file() {
                continue;
            }
            let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
            let ok = std::process::Command::new(cargo)
                .current_dir(&root)
                .args(["run", "-q", "-p", "xtask", "--", task])
                .status()
                .is_ok_and(|s| s.success());
            assert!(ok, "`cargo run -p xtask -- {task}` failed");
        }
    });
}

/// Where the tests keep their pictures: the folder `DDI_OFFSCREEN_PPM`
/// names, else one the older names give (each test's own once).
const PICTURES: [&str; 9] = [
    "DDI_OFFSCREEN_PPM",
    "DDI_ROOM_SHOTS",
    "DDI_AV2_SHOTS",
    "DDI_FIELDS_SHOTS",
    "DDI_POLICY_SHOTS",
    "DDI_MENU_PPM",
    "DDI_PROMPT_PPM",
    "DDI_HUD_SNAPSHOTS",
    "DDI_CONTROLLER_PROOFS",
];

/// A picture (RGBA rows of `size`) kept as `name` in the pictures'
/// folder ([`PICTURES`]) where one is named: a PNG where `name` ends in
/// `.png`, else a PPM (P6, the alpha left out).
pub fn shot(name: &str, rgba: &[u8], size: [u32; 2]) {
    let Some(dir) = PICTURES.iter().find_map(std::env::var_os) else {
        return;
    };
    let dir = Path::new(&dir);
    std::fs::create_dir_all(dir).expect("the pictures' folder");
    let path = dir.join(name);
    if name.ends_with(".png") {
        image::save_buffer(path, rgba, size[0], size[1], image::ColorType::Rgba8).expect("png");
        return;
    }
    let mut ppm = format!("P6\n{} {}\n255\n", size[0], size[1]).into_bytes();
    ppm.extend(
        rgba.as_chunks::<4>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2]]),
    );
    std::fs::write(path, ppm).expect("ppm");
}

/// What went wrong with the skins' loads in this run (a test that waited
/// for a skin in vain says it): each skin whose Lua stopped or whose load
/// ended with nothing, with why.
pub fn skin_trouble() -> String {
    let stops = ddi_desktop::library::noteskins::lua_stops();
    if stops.is_empty() {
        return "no skin load failed".into();
    }
    stops
        .iter()
        .map(|(skin, why, off)| {
            format!("{skin}: {why}{}", if *off { " (its Lua off for the run)" } else { "" })
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// The most frames a test waits for a state that needs a skin (a skin is
/// read on a thread, a frame at a time): past it, it fails saying why.
pub const SKIN_FRAMES: usize = 6000;

/// A test waiting a frame at a time for Options' preview's skin and what
/// needs it, after `frames` frames of waiting for `what`: fails at once,
/// saying why, where the preview's load ended with no skin (`read`: it
/// was seen reading, kept by the caller), and where it waited
/// [`SKIN_FRAMES`] frames; a load that fails never leaves it waiting.
pub fn check_skin(gpu: &ddi_desktop::gpu::Gpu, read: &mut bool, what: &str, frames: usize) {
    *read |= gpu.field.reading();
    let ended_with_none =
        *read && gpu.field.shown() && !gpu.field.reading() && gpu.field.skin_name().is_none();
    assert!(
        !ended_with_none,
        "{what}: the preview's skin load ended with no skin: {}",
        skin_trouble()
    );
    assert!(
        frames < SKIN_FRAMES,
        "{what}: not after {frames} frames (preview {:?}, reading {}): {}",
        gpu.field.skin_name(),
        gpu.field.reading(),
        skin_trouble()
    );
}
