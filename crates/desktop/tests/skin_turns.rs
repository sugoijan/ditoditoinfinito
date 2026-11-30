//! A hostile skin's Lua on desktop's window thread (round LT,
//! `docs/plans/lua.md`, "Slowness is not the skin's"): a skin whose Lua
//! behaves in the reading's pass (on its own thread) and loops forever in
//! the second, which runs on the window's thread (a skin's Lua stays on
//! the thread it was made on). Made in turns (`skins::Building`, what the
//! preview and the play do), no poll holds the thread for long; made
//! straight through (`skins::build`, what both did before, tests and
//! tools now), the whole of its fuel at once. Either way the fuel stops
//! it and it counts against the skin: twice, and its Lua is off for the
//! run. `--nocapture` prints the times.

use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use ddi_desktop::library;
use ddi_desktop::play::skins::{self, Readying, Reading};

/// The skin, in a StepMania root's `NoteSkins/` under `root`: its tap
/// note's sprite loops once its image has its own size (64 × 32), which
/// the reading's pass, sizing every image 128 square, never gives it.
fn write_skin(root: &Path) {
    let dir = root.join("NoteSkins/dance/Turns");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(root.join("Songs")).unwrap();
    std::fs::write(
        dir.join("metrics.ini"),
        "[Global]\nFallbackNoteSkin=default\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("Down Tap Note.lua"),
        "local t = Def.Sprite {\n\
           Texture = 'x.png';\n\
           InitCommand = function(self)\n\
             if self:GetWidth() == 64 then while true do end end\n\
           end;\n\
         }\n\
         return t\n",
    )
    .unwrap();
    image::save_buffer(
        dir.join("x.png"),
        &[255u8; 64 * 32 * 4],
        64,
        32,
        image::ColorType::Rgba8,
    )
    .unwrap();
}

fn read(layout: &ddi_chart::Layout) -> Reading {
    Reading::start("dance/turns", layout, Default::default(), None)
}

#[test]
fn a_hostile_second_pass_never_holds_the_window_for_long() {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("lt-turns-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    write_skin(&root);
    library::set_folders(std::slice::from_ref(&root));
    let layout = ddi_chart::Layout::dance_single();
    let strike = "dance/turns";
    // In turns: each poll timed, until it is made (bounded).
    let mut readying = Readying::new(read(&layout), &layout);
    let (mut polls, mut longest, mut made) = (0u32, Duration::ZERO, None);
    for _ in 0..200_000 {
        let t = Instant::now();
        let r = readying.poll();
        longest = longest.max(t.elapsed());
        polls += 1;
        if let Some(r) = r {
            made = Some(r);
            break;
        }
        std::thread::sleep(Duration::from_micros(200));
    }
    let made = made.expect("made").expect("a skin");
    println!("in turns: {polls} polls, the longest {longest:?}");
    // Stopped by its fuel: built natively, no stand-in (the skin's own
    // doing), and counted once.
    assert!(!made.play.runs_lua() && !made.play.stand_in());
    assert!(made.load_error.as_deref().is_some_and(|e| e.contains("fuel")));
    assert_eq!(library::noteskins::lua_off(strike), None);
    assert!(
        polls > 10,
        "the second pass ran in {polls} polls: not in turns"
    );
    // (How long a poll held the thread is printed, not asserted: a busy
    // machine can stall any of them. What a turn holds, in work, is
    // `ddi-noteskin`'s `hostile_holds`.)
    // Straight through, as before: the whole pass at once.
    let reading = read(&layout);
    let mut r = None;
    for _ in 0..200_000 {
        if let Some(read) = reading.poll() {
            r = read;
            break;
        }
        std::thread::sleep(Duration::from_micros(200));
    }
    let r = r.expect("read");
    let t = Instant::now();
    let made = skins::build(r, &layout).expect("a skin");
    let straight = t.elapsed();
    println!("straight through: {straight:?}");
    assert!(!made.play.runs_lua());
    // It did loop there, on this thread, to the end of its fuel (20
    // million: over 5 ms on any machine, a quarter of a nanosecond a
    // fuel; a slower one only takes longer).
    assert!(straight > Duration::from_millis(5), "{straight:?}");
    // Its second strike: its Lua is off for the run.
    assert!(
        library::noteskins::lua_off(strike).is_some_and(|why| why.contains("fuel")),
        "{:?}",
        library::noteskins::lua_stops()
    );
    let _ = std::fs::remove_dir_all(&root);
}
