//! The press correction's rule on made-up plays, kept and read back as a
//! shell keeps them.

use std::rc::Rc;

use ddi_engine::clock::{ClockOptions, SongClock};
use ddi_engine::player::PlayOptions;
use ddi_platform::history::MemoryPlayStore;
use ddi_platform::{ClockSample, HostTime};

use super::*;
use crate::state::history::tests::{itg, play, record, song};
use crate::state::history::{Autoplay, Ending, Plays, new_entry, play_id};
use crate::state::settings::Settings;

/// Milliseconds as seconds.
fn ms(x: f64) -> f64 {
    x / 1000.0
}

/// `a` is `b` to the microsecond.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1.5e-6
}

fn on() -> Settings {
    Settings {
        press_correction: true,
        ..Settings::default()
    }
}

/// Plays over a store with nothing in it, read.
fn plays_in(store: &Rc<MemoryPlayStore>) -> Rc<Plays> {
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    plays
}

/// Keeps a play that began `minute` minutes in, of `hits` taps `mean`
/// seconds off, edited by `edit`.
fn keep(
    plays: &Rc<Plays>,
    minute: usize,
    hits: u32,
    mean: f64,
    edit: impl FnOnce(&mut PlayRecord),
) {
    let song = song();
    let (log, mut results) = play(&song, 0, &itg(), Some(0.0));
    (results.hits, results.mean_delta) = (hits, mean);
    let time = 1_760_000_000_000.0 + minute as f64 * 60_000.0;
    let mut record = record(&song, 0, &itg(), time, false);
    edit(&mut record);
    plays
        .record(play_id(time, minute as u32), &record, &log, &results, |r| {
            r.unwrap()
        })
        .unwrap();
}

/// The corrections a play begun now has, the plays read first.
fn corrections(plays: &Rc<Plays>) -> Corrections {
    corrections_under(plays, 0.0)
}

/// [`corrections`] of a play drawn under `visual_offset`.
fn corrections_under(plays: &Rc<Plays>, visual_offset: f64) -> Corrections {
    plays.read_presses(&on());
    plays.press_corrections(&on(), visual_offset).unwrap()
}

fn keyboard(plays: &Rc<Plays>) -> f64 {
    corrections(plays).of(Some(PressKind::Keyboard))
}

fn pad(model: &str) -> InputDevice {
    InputDevice::Pad {
        model: model.into(),
    }
}

/// The weights halve every ten plays, the newest first; the cap holds
/// either way; too few plays give none.
#[test]
fn the_rule_weighs_the_newest_most_within_its_cap() {
    assert_eq!(correction(&[ms(-9.0); FROM - 1]), 0.0);
    assert!(near(correction(&[ms(-9.0); FROM]), ms(9.0)));
    // Ten new plays at 0 and ten before them at -12: a third of the
    // weight is the older ten's.
    let mut centers = vec![0.0; 10];
    centers.extend([ms(-12.0); 10]);
    assert!(near(correction(&centers), ms(4.0)));
    centers.reverse();
    assert!(near(correction(&centers), ms(8.0)));
    assert_eq!(correction(&[ms(-80.0); 9]), CAP);
    assert_eq!(correction(&[ms(80.0); 9]), -CAP);
}

/// Off, nothing is worked out; on, plays kept with the switch off count by
/// the one kind they were played with, read back by another session.
#[test]
fn plays_kept_before_the_switch_count_by_their_one_kind() {
    let store = Rc::new(MemoryPlayStore::default());
    let plays = plays_in(&store);
    for i in 0..FROM {
        keep(&plays, i, 300, ms(-9.0), |_| {});
        keep(&plays, 100 + i, 300, ms(14.0), |r| {
            // Two controllers of different models are one kind.
            r.setup.inputs = vec![pad("one"), pad("two")];
        });
        // Which taps were which device's is not known.
        keep(&plays, 200 + i, 300, ms(25.0), |r| {
            r.setup.inputs = vec![InputDevice::Keyboard, InputDevice::Touch];
        });
        keep(&plays, 300 + i, 300, ms(25.0), |r| {
            r.setup.inputs = vec![InputDevice::Other { name: "x".into() }];
        });
    }
    for plays in [plays, plays_in(&store)] {
        assert_eq!(plays.press_corrections(&Settings::default(), 0.0), None);
        let by = corrections(&plays);
        assert!(near(by.of(Some(PressKind::Keyboard)), ms(9.0)), "{by:?}");
        assert!(near(by.of(Some(PressKind::Pad)), ms(-14.0)), "{by:?}");
        assert_eq!(by.of(Some(PressKind::Touch)), 0.0);
        assert_eq!(by.of(None), 0.0);
    }
}

/// Where a press `lead` seconds after a note's arrow crosses the receptors
/// is judged from the note, by the game's own clock under `options`.
fn center_under(options: ClockOptions, lead: f64) -> f64 {
    let (note, latency) = (5.0, 0.05);
    let mut clock = SongClock::new(options);
    clock.update(ClockSample {
        context_time: 0.0,
        host_time: HostTime(0.0),
        output_latency: latency,
    });
    clock.start(0.0, 0.0);
    let crosses = note + latency + options.audio_offset - options.visual_offset;
    assert!((clock.render_time(HostTime(crosses)) - note).abs() < 1e-9);
    clock.song_time_at_host(HostTime(crosses + lead)) - note
}

/// The player follows the arrows, which the visual offset moves: drawn
/// `v` seconds ahead of the song, the same player presses `v` earlier, so
/// a play under another visual offset counts as it would have been under
/// the one in force. The correction differs by exactly the change, up to
/// its cap, and the corrected press is judged where it was.
#[test]
fn a_play_counts_as_under_the_visual_offset_in_force() {
    // The sign, by the clock: one lead under two visual offsets.
    let center = |v| {
        let options = ClockOptions {
            visual_offset: v,
            ..ClockOptions::default()
        };
        center_under(options, ms(-9.0))
    };
    let (then, now) = (ms(12.0), ms(-7.0));
    assert!(near(center(then), ms(-21.0)));
    assert!(near(center_now(center(then), then, now), center(now)));
    let under = |then: f64| {
        let plays = plays_in(&Rc::default());
        for i in 0..FROM {
            keep(&plays, i, 300, ms(-9.0), |r| {
                r.options.clock.visual_offset = then;
            });
        }
        plays
    };
    let by =
        |then: f64, now: f64| corrections_under(&under(then), now).of(Some(PressKind::Keyboard));
    // The same offset, whichever: as without one.
    for v in [0.0, ms(12.0), ms(-40.0)] {
        assert_eq!(by(v, v), by(0.0, 0.0), "{v}");
    }
    assert!(near(by(0.0, 0.0), ms(9.0)));
    // The same presses kept under another: apart by the change.
    assert!(near(by(ms(12.0), 0.0), ms(-3.0)));
    assert!(near(by(ms(-12.0), 0.0), ms(21.0)));
    // And with the offset changed since: arrows 12 ms further ahead bring
    // the presses 12 ms earlier, which count that much later.
    assert!(near(by(0.0, ms(12.0)), ms(21.0)));
    assert!(near(by(ms(5.0), ms(-7.0)), ms(-3.0)));
    assert_eq!(by(0.0, ms(50.0)), CAP);
    assert_eq!(by(ms(50.0), 0.0), -CAP);
    // Plays from before and after a change say the same of a player whose
    // presses moved with the arrows.
    let plays = plays_in(&Rc::default());
    for i in 0..2 * FROM {
        let v = if i < FROM { 0.0 } else { ms(12.0) };
        keep(&plays, i, 300, ms(-9.0) - v, |r| {
            r.options.clock.visual_offset = v;
        });
    }
    let now = corrections_under(&plays, ms(12.0));
    assert!(near(now.of(Some(PressKind::Keyboard)), ms(21.0)), "{now:?}");
}

/// Plays under any sound offset, on any sound output, are pooled on
/// purpose: the player follows the arrows, which the sound's offset moves
/// together with what is judged. Two histories apart in nothing else give
/// the same correction.
#[test]
fn the_sound_s_offset_and_output_change_nothing() {
    use crate::state::history::Device;
    for audio_offset in [0.0, ms(100.0)] {
        let options = ClockOptions {
            audio_offset,
            ..ClockOptions::default()
        };
        assert!(near(center_under(options, ms(-9.0)), ms(-9.0)));
    }
    let of = |offset: fn(usize) -> f64, output: fn(usize) -> &'static str| {
        let plays = plays_in(&Rc::default());
        for i in 0..2 * FROM {
            keep(&plays, i, 300, ms(-9.0 + i as f64), |r| {
                r.options.clock.audio_offset = offset(i);
                r.setup.clock.audio_offset = offset(i);
                r.setup.clock.audio = Some(Device {
                    id: output(i).into(),
                    label: output(i).into(),
                });
            });
        }
        keyboard(&plays)
    };
    let one = of(|_| 0.0, |_| "speakers");
    let many = of(
        |i| ms(100.0) * (i % 3) as f64,
        |i| ["speakers", "headphones"][i % 2],
    );
    assert!(one != 0.0);
    assert_eq!(one, many);
}

/// Until the kept plays are read there is no correction rather than one
/// from a part of them.
#[test]
fn a_correction_waits_for_the_plays_to_be_read() {
    let store = Rc::new(MemoryPlayStore::default());
    let plays = plays_in(&store);
    for i in 0..FROM {
        keep(&plays, i, 300, ms(-9.0), |_| {});
    }
    let later = Plays::new(store);
    let none = Some(Corrections::default());
    assert_eq!(later.press_corrections(&on(), 0.0), none, "no history yet");
    later.load(|r| r.unwrap());
    assert_eq!(later.press_corrections(&on(), 0.0), none, "not read");
    // Off reads nothing.
    later.read_presses(&Settings::default());
    assert_eq!(later.press_corrections(&on(), 0.0), none);
    // One play kept meanwhile is known, the others still are not.
    keep(&later, 50, 300, ms(-9.0), |_| {});
    assert_eq!(later.press_corrections(&on(), 0.0), none);
    assert!(near(keyboard(&later), ms(9.0)));
}

/// What does not count: a quit, the game's own play, another rate, too few
/// taps.
#[test]
fn only_a_whole_play_of_ones_own_counts() {
    let plays = plays_in(&Rc::default());
    for i in 0..FROM - 1 {
        keep(&plays, i, 300, ms(-9.0), |_| {});
    }
    keep(&plays, 10, 300, ms(-9.0), |r| r.ended = Ending::Quit);
    keep(&plays, 11, 300, ms(-9.0), |r| {
        r.autoplay = Some(Autoplay::default())
    });
    keep(&plays, 12, 300, ms(-9.0), |r| {
        r.options = PlayOptions::default();
        r.options.clock.rate = 1.5;
    });
    keep(&plays, 13, TAPS - 1, ms(-9.0), |_| {});
    keep(&plays, 14, 300, ms(-9.0), |r| {
        r.presses = vec![KeptPress {
            kind: PressKind::Keyboard,
            by: 0.0,
            hits: TAPS - 1,
            mean: ms(-9.0),
        }];
    });
    assert_eq!(keyboard(&plays), 0.0);
    // A failed play does.
    keep(&plays, 15, TAPS, ms(-9.0), |r| r.ended = Ending::Failed);
    assert!(near(keyboard(&plays), ms(9.0)));
}

/// Twenty plays in a row through the rule. A steady player's correction
/// settles where they press; without taking the earlier corrections out it
/// would not. One who follows the whole of each correction stops at the
/// cap.
#[test]
fn a_steady_player_s_correction_settles_and_never_runs_away() {
    // How much of its correction the player follows: the corrections of
    // the plays.
    let twenty = |follows: f64| -> Vec<f64> {
        let plays = plays_in(&Rc::default());
        (0..20)
            .map(|i| {
                let by = keyboard(&plays);
                let wobble = [0.0, 3.0, -2.0, 1.0, -3.0, 2.0, -1.0][i % 7];
                let own = ms(-12.0 + wobble) - follows * by;
                keep(&plays, i, 300, own + by, |r| {
                    r.presses = vec![KeptPress {
                        kind: PressKind::Keyboard,
                        by,
                        hits: 300,
                        mean: own + by,
                    }];
                });
                by
            })
            .collect()
    };
    let steady = twenty(0.0);
    assert!(steady[..FROM].iter().all(|by| *by == 0.0), "{steady:?}");
    for by in &steady[FROM..] {
        assert!((by - ms(12.0)).abs() < ms(1.0), "{steady:?}");
    }
    let follower = twenty(1.0);
    assert!(follower.iter().all(|by| (0.0..=CAP).contains(by)));
    assert_eq!(follower[19], CAP, "{follower:?}");
}

/// The part a play keeps: left out where there is none, read back as
/// written, and one that does not read is none.
#[test]
fn a_record_keeps_its_presses_only_where_there_are_any() {
    let song = song();
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    let plain = record(&song, 0, &itg(), 1.0, false);
    let text = |r: &PlayRecord| new_entry("a".into(), r, &log, &results).unwrap().0.record;
    assert!(!text(&plain).contains("presses"));
    let kept = PlayRecord {
        presses: vec![KeptPress {
            kind: PressKind::Pad,
            by: ms(9.0),
            hits: 8,
            mean: ms(-1.0),
        }],
        ..plain.clone()
    };
    let written = text(&kept);
    let part = r#","presses":[{"kind":"pad","by":0.009,"hits":8,"mean":-0.001}]"#;
    assert_eq!(written.replace(part, ""), text(&plain));
    assert_eq!(serde_json::from_str::<PlayRecord>(&written).unwrap(), kept);
    let odd = written.replace(r#""kind":"pad""#, r#""kind":"later""#);
    assert_eq!(serde_json::from_str::<PlayRecord>(&odd).unwrap(), plain);
}
