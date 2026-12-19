//! A song's scripts loaded a turn at a time, as the host polls them
//! (`ddi_desktop::play::scripts::ScriptLoad`; `play_scripts.rs` and,
//! on a slow clock, `play_scripts_slow_clock.rs`).
//!
//! A poll ends at the first slice of the Lua past its budget
//! ([`LUA_TURN`]); a slice ends at `ddi_noteskin::lua::LOAD_SLICE` fuel or
//! at `LOAD_TURN` on the load's clock (round LT), so how many there are
//! depends on the machine, and only what no clock changes is asserted:
//! with no budget left each poll runs exactly one slice; cut into turns
//! of either size, the Lua spends the same fuel, and no fewer slices than
//! that fuel makes. The turns' counts and wall time are printed only: a
//! shared machine can stall any of them (CI's macOS once took 61 ms over
//! a turn of 6; CI's Linux once cut a slice more by the clock).

use ddi_desktop::play::scripts::{LUA_TURN, ScriptLoad};
use ddi_ui::state::settings::Settings;

use super::offscreen_play::load;

/// A script whose Lua spends most of the load's fuel before it returns
/// its actor.
pub const BURN: &str = "local n = 0\n\
    for i = 1, 8000000 do n = n + i end\n\
    return Def.Quad { OnCommand = cmd(FullScreen) }\n";

/// Loads a song showing [`BURN`] (with `music`, a WAV) twice, in turns of
/// [`LUA_TURN`] and with no budget, and asserts what no clock changes;
/// `tag` names its folder. The slices each way, and the fuel.
pub fn check(tag: &str, music: &[u8]) -> (u32, u32, u64) {
    let dir = std::env::temp_dir().join(format!(
        "ddi-play-scripts-turns{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let song = dir.join("Pack/Burn");
    std::fs::create_dir_all(song.join("Burn")).unwrap();
    std::fs::write(song.join("Burn/default.lua"), BURN).unwrap();
    std::fs::write(
        song.join("song.sm"),
        "#TITLE:Burn;#ARTIST:Test;#MUSIC:music.wav;#OFFSET:0;#BPMS:0=120;\
         #BGCHANGES:0=Burn=1=0=0=0;\
         #NOTES:dance-single:x:Easy:1:0,0,0,0,0:1000\n0100\n0010\n0001\n;",
    )
    .unwrap();
    std::fs::write(song.join("music.wav"), music).unwrap();
    let loaded = load(&dir);
    let settings = Settings {
        bg_brightness: 1.0,
        ..Settings::default()
    };
    // The load polled with `turn` as the host polls it: each poll's
    // slices, and the fuel its Lua spent.
    let run = |turn: std::time::Duration| {
        let mut scripts = ScriptLoad::start(&loaded, &settings, None).expect("scripts to load");
        let started = std::time::Instant::now();
        let (mut slices, mut longest) = (Vec::new(), std::time::Duration::ZERO);
        // Counted in polls, never in seconds: a busy machine's sleeps run
        // long (CI's Mac took a minute over a few thousand of them), and
        // a load that never ends is still caught.
        let mut polls = 0u32;
        let ready = loop {
            let running = scripts.running();
            let at = std::time::Instant::now();
            let polled = scripts.poll(turn);
            // (The poll that finds the files read runs the Lua's first
            // turn too.)
            if running || scripts.slices() > 0 {
                slices.push(scripts.slices());
                longest = longest.max(at.elapsed());
            }
            if let Some(r) = polled {
                break r;
            }
            polls += 1;
            assert!(polls < 200_000, "the load never ended");
            std::thread::sleep(std::time::Duration::from_millis(1));
        };
        let ready = ready.expect("the script to load");
        assert!(ready.view.running());
        let fuel = ready.view.load_fuel();
        eprintln!(
            "turns of {turn:?}{tag}: {} turns, {} slices, at most {} in a turn, the longest {:.1} ms, \
             {:.0} ms in all, {fuel} fuel",
            slices.len(),
            slices.iter().sum::<u32>(),
            slices.iter().max().unwrap_or(&0),
            longest.as_secs_f64() * 1000.0,
            started.elapsed().as_secs_f64() * 1000.0
        );
        (slices, fuel)
    };
    // Cut into turns (how many depends on the machine's speed: 22 on an
    // M-series Mac, more on a slower or busier one), each running a slice
    // at least.
    let (turns, fuel) = run(LUA_TURN);
    assert!(turns.len() > 1, "{} turns", turns.len());
    assert!(turns.iter().all(|&n| n >= 1), "{turns:?}");
    // No budget: the first slice is past it, so every poll runs one, and
    // the load is many of them.
    let (one_each, fuel_one_each) = run(std::time::Duration::ZERO);
    assert!(one_each.iter().all(|&n| n == 1), "{one_each:?}");
    assert!(one_each.len() > 10, "{} turns", one_each.len());
    // The same Lua either way: the same fuel (most of the load's, the
    // script's loop), and at least the slices that fuel makes, a slice
    // being `LOAD_SLICE` and a step of the VM and a call's fee at most
    // (the clock only ever cuts one shorter).
    assert_eq!(fuel, fuel_one_each);
    assert!(fuel > 10_000_000, "{fuel} fuel");
    let most = ddi_noteskin::lua::LOAD_SLICE + 2_000;
    for (what, n) in [
        ("in turns", turns.iter().sum::<u32>()),
        ("one each", one_each.len() as u32),
    ] {
        assert!(
            u64::from(n) * most >= fuel,
            "{what}: {n} slices for {fuel} fuel"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
    (turns.iter().sum(), one_each.len() as u32, fuel)
}
