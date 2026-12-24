//! The press correction's rule on made-up plays, kept and read back as a
//! shell keeps them.

use std::rc::Rc;

use ddi_engine::player::PlayOptions;
use ddi_platform::history::MemoryPlayStore;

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
    plays.read_presses(&on());
    plays.press_corrections(&on()).unwrap()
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
        assert_eq!(plays.press_corrections(&Settings::default()), None);
        let by = corrections(&plays);
        assert!(near(by.of(Some(PressKind::Keyboard)), ms(9.0)), "{by:?}");
        assert!(near(by.of(Some(PressKind::Pad)), ms(-14.0)), "{by:?}");
        assert_eq!(by.of(Some(PressKind::Touch)), 0.0);
        assert_eq!(by.of(None), 0.0);
    }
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
    assert_eq!(later.press_corrections(&on()), none, "no history yet");
    later.load(|r| r.unwrap());
    assert_eq!(later.press_corrections(&on()), none, "not read");
    // Off reads nothing.
    later.read_presses(&Settings::default());
    assert_eq!(later.press_corrections(&on()), none);
    // One play kept meanwhile is known, the others still are not.
    keep(&later, 50, 300, ms(-9.0), |_| {});
    assert_eq!(later.press_corrections(&on()), none);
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
