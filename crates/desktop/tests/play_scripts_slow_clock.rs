//! A song's scripts loaded a turn at a time on a load's clock a hundred
//! times as fast (`ddi_desktop::play::skins::scale_load_clock_for_tests`,
//! a seam: nothing waits), as a slow or busy machine runs them: every
//! slice of `ddi_noteskin::lua::LOAD_SLICE` fuel runs past
//! `ddi_noteskin::lua::LOAD_TURN` (80 µs here), so the clock cuts each
//! one short, many times over (round LT; CI's Linux cut one), and what
//! `common::script_turns` asserts holds all the same. A binary of its
//! own: the seam is the process's. No GPU, no window.

mod common;

#[test]
fn scripts_load_a_turn_at_a_time_on_a_slow_clock() {
    ddi_desktop::play::skins::scale_load_clock_for_tests(1e2);
    // Sixteen silent seconds of 16-bit stereo at 44.1 kHz, as
    // `play_scripts.rs`'s.
    let rate = 44_100u32;
    let data = vec![0u8; (rate * 4 * 16) as usize];
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + data.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * 4).to_le_bytes());
    wav.extend(4u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((data.len() as u32).to_le_bytes());
    wav.extend(data);
    let (turns, one_each, fuel) = common::script_turns::check("-slow", &wav);
    ddi_desktop::play::skins::scale_load_clock_for_tests(1.0);
    // The clock did cut the slices: more than twice the fuel's.
    let fuels = u32::try_from(fuel / ddi_noteskin::lua::LOAD_SLICE).unwrap();
    assert!(turns > 2 * fuels && one_each > 2 * fuels, "{turns}, {one_each} slices");
}
