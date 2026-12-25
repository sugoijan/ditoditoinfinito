//! The check of a sound output from the start menu to where the player was
//! going, on a made-up list of outputs (no device, no GPU, no window) and a
//! clock the tests step.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ddi_platform::{DeviceId, RawInput};
use ddi_ui::event::{KeyEvent, UiEvent};
use ddi_ui::state::sound_check::Asked;

use super::outputs_tests::Rig;
use super::*;
use crate::audio::Audio;
use crate::audio::outputs_tests::{HEADSET, Made, Out, SPEAKERS, menus, second, system};
use crate::shell::Shell;

const SONGS: &str = "select";
const BATTLE: &str = "multiplayer";

/// The game opened on the start menu with its sound on `sound`, the switch
/// on or off, presses by the autoplayer `bias` seconds late.
fn game(made: &Arc<Made>, sound: Audio, on: bool, bias: Option<f64>) -> Rig {
    crate::audio::set_headless(true);
    let songs = crate::songs::Songs::new(Vec::new());
    // The offer of other games' folders looks for them on this machine.
    songs.skip_offer();
    songs
        .testing
        .set((bias.is_some(), bias.unwrap_or_default()));
    let mut shell = Shell::named_with("start", Some(0.0), Some(songs), true);
    let env = shell.theme.clone().expect("the theme").0;
    Settings {
        dancing_hand: false,
        announcer: None,
        sound_check: on,
        ..Settings::load()
    }
    .save();
    shell.sound.borrow_mut().audio = sound;
    shell.play.headless = true;
    shell.play.outputs = Some(made.clone());
    shell.play.display = Some(DeviceFingerprint::new("display:d", "d"));
    let clock = Arc::new(AtomicU64::new(1_000_000_000));
    let c = clock.clone();
    shell.play.test_clock = Some(Arc::new(move || c.load(Ordering::SeqCst)));
    shell.ui.update(0.5);
    let mut rig = Rig {
        shell,
        env,
        clock: Some(clock),
    };
    // The title's first press: its menu.
    key(&mut rig, "Enter");
    rig
}

fn top(rig: &Rig) -> String {
    (rig.shell.ui.layers().iter().rev())
        .find(|l| !l.overlay)
        .map(|l| l.name.clone())
        .unwrap_or_default()
}

fn key(rig: &mut Rig, code: &str) {
    let ui = &mut rig.shell.ui;
    ui.handle(UiEvent::Key(KeyEvent::down(code, code)));
    ui.handle(UiEvent::Key(KeyEvent::up(code, code)));
    ui.update(0.3);
    (rig.shell.play).poll(&mut rig.shell.ui, &rig.env, None, 48_000);
    rig.shell.ui.update(0.3);
}

fn asked(out: &Out) -> (Option<Asked>, f64, bool) {
    let s = Settings::load();
    (s.audio_profiles.iter())
        .find(|p| p.id.contains(&format!(":{}:", out.name)))
        .map_or((None, 0.0, false), |p| (p.asked, p.offset, p.calibrated))
}

/// Late, asked, run with a player 150 ms late: the output's offset set and
/// the player at song select; the next launch asks nothing.
#[test]
fn a_late_output_is_checked_once_on_the_way_to_song_select() {
    let made = system(&[HEADSET], Some(&HEADSET));
    let mut rig = game(&made, menus(&made), true, Some(0.150));
    let before = Settings::load();
    key(&mut rig, "Enter");
    assert_eq!(top(&rig), "play-prompt");
    assert_eq!(asked(&HEADSET).0, None, "not before an answer");
    rig.until(|h| h.prompt_ready());
    key(&mut rig, "Enter");
    rig.until(|h| h.playing());
    assert!(rig.offsets_of().contains(":Headset:"));
    rig.play_on();
    let Some(PromptStep::Card { actions, .. }) = rig.shell.play.prompt_step() else {
        panic!("{:?}", rig.shell.play.prompt_step());
    };
    assert_eq!(actions[0].0, check_card::ON);
    let (answer, offset, calibrated) = asked(&HEADSET);
    assert_eq!((answer, calibrated), (Some(Asked::Set), true));
    assert!((offset - 0.150).abs() < 0.003, "{offset}");
    // That output's sound, and nothing else (the display is kept as any
    // play keeps it, at the default).
    let mut after = Settings::load();
    assert!(
        after
            .display_profiles
            .iter()
            .all(|p| p.offset == 0.0 && !p.calibrated)
    );
    after.display_profiles = before.display_profiles.clone();
    after.audio_profiles = before.audio_profiles.clone();
    assert_eq!(after, before);
    rig.shell.ui.update(0.5);
    key(&mut rig, "Enter");
    assert_eq!(top(&rig), SONGS);

    // The next launch.
    let mut rig = game(&made, menus(&made), true, None);
    key(&mut rig, "Enter");
    assert_eq!(top(&rig), SONGS);
    assert_eq!(rig.shell.play.prompt_step(), None);
}

/// The output asked about goes while its card is up, and the run is on one
/// that is not to be asked about: nothing is set nor kept of either, no
/// other try is offered, and the one gone is asked about when it is back.
#[test]
fn a_run_on_an_output_that_needs_no_check_changes_nothing() {
    let made = system(&[SPEAKERS, HEADSET], Some(&HEADSET));
    let mut rig = game(&made, menus(&made), true, Some(0.150));
    key(&mut rig, "Enter");
    assert_eq!(top(&rig), "play-prompt");
    rig.until(|h| h.prompt_ready());
    made.unplug(&HEADSET);
    made.fail();
    rig.until(|h| {
        h.play_fingerprint()
            .is_some_and(|f| f.id.contains(":Speakers:"))
            && h.prompt_ready()
    });
    key(&mut rig, "Enter");
    rig.until(|h| h.playing());
    assert!(rig.offsets_of().contains(":Speakers:"));
    rig.play_on();
    let Some(PromptStep::Card { actions, .. }) = rig.shell.play.prompt_step() else {
        panic!("{:?}", rig.shell.play.prompt_step());
    };
    let ids: Vec<&str> = actions.iter().map(|(id, _)| id.as_str()).collect();
    assert_eq!(ids, [check_card::ON], "no other try");
    rig.shell.ui.update(0.5);
    key(&mut rig, "Enter");
    assert_eq!(top(&rig), SONGS);
    for out in [&HEADSET, &SPEAKERS] {
        assert_eq!(asked(out), (None, 0.0, false), "{}", out.name);
    }

    made.plug(&HEADSET);
    let mut rig = game(&made, menus(&made), true, None);
    key(&mut rig, "Enter");
    assert_eq!(top(&rig), "play-prompt", "back, and asked about");
}

/// The output says its delay at the press, and none from the run's
/// beginning to its end: what was measured holds that delay, so that it is
/// kept of the output as it says none, and it is asked about again as it
/// says its own.
#[test]
fn a_run_whose_report_never_came_sets_nothing_of_the_one_that_reports() {
    let made = system(&[HEADSET], Some(&HEADSET));
    let mut rig = game(&made, menus(&made), true, Some(0.150));
    let silent = Out {
        silent: true,
        ..HEADSET
    };
    made.unplug(&HEADSET);
    made.plug(&silent);
    key(&mut rig, "Enter");
    assert_eq!(top(&rig), "play-prompt");
    let output = |s: &str| format!("audio:Test:Headset:44100:{s}");
    let of = |s: &str| {
        (Settings::load().audio_profiles.iter())
            .find(|p| p.id == output(s))
            .map(|p| (p.asked, p.offset))
    };
    rig.until(|h| h.prompt_ready());
    key(&mut rig, "Enter");
    rig.until(|h| h.playing());
    assert_eq!(rig.offsets_of(), output("0"));
    rig.play_on();
    let (asked, offset) = of("0").expect("kept");
    assert_eq!(asked, Some(Asked::Set));
    assert!((offset - 0.150).abs() < 0.003, "{offset}");
    assert_eq!(of("205"), None);

    made.unplug(&silent);
    made.plug(&HEADSET);
    let mut rig = game(&made, menus(&made), true, None);
    key(&mut rig, "Enter");
    assert_eq!(top(&rig), "play-prompt", "asked about again");
}

/// The output says its delay only once the run is on: before its presses
/// count, and it has the run's answer; among them, and nothing is kept of
/// it, nor asked about less. (The devices' watcher sees either as a device
/// changed.)
#[test]
fn a_report_that_comes_among_the_presses_ends_the_run_as_a_changed_output() {
    let silent = Out {
        silent: true,
        ..HEADSET
    };
    for (seconds, kept) in [(3.0, true), (12.0, false)] {
        let made = system(&[HEADSET], Some(&HEADSET));
        let mut rig = game(&made, menus(&made), true, Some(0.150));
        made.unplug(&HEADSET);
        made.plug(&silent);
        key(&mut rig, "Enter");
        rig.until(|h| h.prompt_ready());
        key(&mut rig, "Enter");
        rig.until(|h| h.playing());
        rig.play_for(seconds);
        assert!(rig.shell.play.playing());
        assert!(rig.offsets_of().ends_with(":Headset:44100:0"));
        made.report();
        rig.play_on();
        let Some(PromptStep::Card { actions, .. }) = rig.shell.play.prompt_step() else {
            panic!("{:?}", rig.shell.play.prompt_step());
        };
        let again = actions.iter().any(|(id, _)| id == check_card::AGAIN);
        let answers: Vec<_> = (Settings::load().audio_profiles.iter())
            .map(|p| (!p.id.ends_with(":0"), p.asked, (p.offset * 100.0).round()))
            .collect();
        if kept {
            // (The desktop's id that says none has a copy.)
            let set = Some(Asked::Set);
            assert_eq!(answers, [(false, set, 15.0), (true, set, 15.0)]);
        } else {
            assert_eq!(answers, [(false, None, 0.0)]);
        }
        assert_eq!(again, !kept);
    }
}

/// The system moves the play's sound to `o`.
fn move_to(rig: &mut Rig, made: &Made, o: &Out) {
    made.reroute(o);
    let Stage::Playing(_, play, _) = &mut rig.shell.play.stage else {
        panic!("playing");
    };
    second(play.session.audio_mut());
}

/// The system moves the sound to another output during the run, whether
/// or not the first had said its delay: nothing is kept of either.
#[test]
fn a_run_moved_to_another_output_keeps_nothing() {
    for silent in [false, true] {
        let headset = Out { silent, ..HEADSET };
        let made = system(&[headset, SPEAKERS], None);
        let mut rig = game(&made, menus(&made), true, Some(0.150));
        key(&mut rig, "Enter");
        rig.until(|h| h.prompt_ready());
        key(&mut rig, "Enter");
        rig.until(|h| h.playing());
        rig.play_for(3.0);
        move_to(&mut rig, &made, &SPEAKERS);
        let now = rig.shell.play.play_fingerprint().expect("running").id;
        assert!(now.contains(":Speakers:"), "{now}");
        rig.play_on();
        let Some(PromptStep::Card { actions, .. }) = rig.shell.play.prompt_step() else {
            panic!("{:?}", rig.shell.play.prompt_step());
        };
        assert!(actions.iter().any(|(id, _)| id == check_card::AGAIN));
        for p in Settings::load().audio_profiles {
            assert_eq!((p.asked, p.offset), (None, 0.0), "{}", p.id);
        }
    }
}

/// The report comes before the presses count, and among them the sound is
/// on another output for two seconds, or its report is gone as long: the
/// readings say nothing of it, the devices' watcher does.
#[test]
fn a_run_away_from_its_output_for_a_while_keeps_nothing() {
    let silent = Out {
        silent: true,
        ..HEADSET
    };
    for away in [&SPEAKERS, &silent] {
        let made = system(&[silent.clone(), SPEAKERS], None);
        let mut rig = game(&made, menus(&made), true, Some(0.150));
        key(&mut rig, "Enter");
        rig.until(|h| h.prompt_ready());
        // Seen by the devices' watcher, as each second's look has it.
        let Stage::Prompt(r) = &rig.shell.play.stage else {
            panic!("a prompt");
        };
        let sound = r.audio.as_ref().and_then(|(a, _)| a.fingerprint());
        let display = rig.shell.play.display.clone();
        rig.shell.play.watcher.probe(sound, display);
        key(&mut rig, "Enter");
        rig.until(|h| h.playing());
        assert!(rig.offsets_of().ends_with(":Headset:44100:0"));
        let on = |rig: &Rig| rig.shell.play.play_fingerprint().expect("running").id;
        rig.play_for(3.0);
        made.report();
        rig.play_for(7.0);
        let headset = on(&rig);
        assert!(headset.contains(":Headset:") && !headset.ends_with(":0"));
        if away.id == SPEAKERS.id {
            move_to(&mut rig, &made, away);
        } else {
            made.unreport();
        }
        assert_ne!(on(&rig), headset);
        rig.play_for(2.0);
        if away.id == SPEAKERS.id {
            move_to(&mut rig, &made, &silent);
        }
        made.report();
        assert_eq!(on(&rig), headset);
        assert!(rig.shell.play.playing());
        rig.play_on();
        let Some(PromptStep::Card { actions, .. }) = rig.shell.play.prompt_step() else {
            panic!("{:?}", rig.shell.play.prompt_step());
        };
        for p in Settings::load().audio_profiles {
            assert_eq!((p.asked, p.offset), (None, 0.0), "{} {}", away.name, p.id);
        }
        assert!(actions.iter().any(|(id, _)| id == check_card::AGAIN));
    }
}

/// The output's delay moves among the presses, no step as large as a result:
/// where the least and the greatest are a result apart, some presses held as
/// much more delay than others, and nothing is kept, though the run's
/// readings and any two looks in a row are of one output.
#[test]
fn a_delay_that_moves_by_a_result_in_small_steps_keeps_nothing() {
    for (counted, among, kept) in [(230, [260, 230, 205], false), (215, [230, 215, 200], true)] {
        let made = system(&[HEADSET], Some(&HEADSET));
        let mut rig = game(&made, menus(&made), true, Some(0.150));
        // Its delay is what the stream says now, not what it opened with.
        made.unplug(&HEADSET);
        made.plug(&Out {
            silent: true,
            ..HEADSET
        });
        key(&mut rig, "Enter");
        rig.until(|h| h.prompt_ready());
        made.say(0.200);
        key(&mut rig, "Enter");
        rig.until(|h| h.playing());
        let began = rig.offsets_of();
        assert!(began.ends_with(":200"), "{began}");
        rig.play_for(2.0);
        for (ms, seconds) in [counted].iter().chain(&among).zip([8.0, 2.0, 2.0, 1.0]) {
            made.say(f64::from(*ms) / 1000.0);
            rig.play_for(seconds);
            let now = rig.shell.play.play_fingerprint().expect("running").id;
            assert!(now.ends_with(&format!(":{ms}")), "{now}");
        }
        assert!(rig.shell.play.playing());
        rig.play_on();
        let Some(PromptStep::Card { actions, .. }) = rig.shell.play.prompt_step() else {
            panic!("{:?}", rig.shell.play.prompt_step());
        };
        let again = actions.iter().any(|(id, _)| id == check_card::AGAIN);
        let s = Settings::load();
        let p = s.audio_profile(&began).expect("a play's");
        if kept {
            assert_eq!(p.asked, Some(Asked::Set));
        } else {
            assert_eq!((p.asked, p.offset), (None, 0.0), "{counted} {among:?}");
        }
        assert_eq!(again, !kept);
    }
}

/// Escape on the card, on the way to Battle, and one press of it in the
/// run: on at once, never asked again.
#[test]
fn a_skip_goes_on_and_is_kept() {
    for running in [false, true] {
        let made = system(&[HEADSET], None);
        let mut rig = game(&made, menus(&made), true, None);
        key(&mut rig, "ArrowDown");
        key(&mut rig, "Enter");
        assert_eq!(top(&rig), "play-prompt");
        if running {
            rig.until(|h| h.prompt_ready());
            key(&mut rig, "Enter");
            rig.until(|h| h.playing());
            rig.shell.play.feed.borrow_mut().edges.push(RawInput {
                device: DeviceId::Keyboard,
                control: "Escape".into(),
                pressed: true,
                host_time: rig.now(),
                slot: 0,
            });
            rig.play_on();
            rig.shell.ui.update(0.5);
        } else {
            key(&mut rig, "Escape");
        }
        assert_eq!(top(&rig), BATTLE, "{running}");
        assert_eq!(rig.shell.play.prompt_step(), None);
        assert_eq!(asked(&HEADSET), (Some(Asked::Skipped), 0.0, false));
        let mut rig = game(&made, menus(&made), true, None);
        key(&mut rig, "Enter");
        assert_eq!(top(&rig), SONGS);
    }
}

/// A full sound test that finds the timing right is kept as the answer: the
/// check does not ask about that output any more.
#[test]
fn an_output_a_full_test_found_right_is_not_asked_about() {
    let made = system(&[HEADSET], Some(&HEADSET));
    let mut rig = game(&made, menus(&made), true, None);
    let test = Request::calibration(ddi_session::calibration::CalMode::Audio, true);
    *rig.shell.play.requested.borrow_mut() = Some(test);
    rig.until(|h| h.prompt_ready());
    key(&mut rig, "Enter");
    rig.until(|h| h.playing());
    rig.play_on();
    assert_eq!(asked(&HEADSET), (Some(Asked::Fine), 0.0, false));

    let mut rig = game(&made, menus(&made), true, None);
    key(&mut rig, "Enter");
    assert_eq!(top(&rig), SONGS);
}

/// Never with the switch off, for an output that reports little, nor
/// without one; nothing is then kept.
#[test]
fn nothing_is_asked_otherwise() {
    let unknown = Out {
        cold: true,
        silent: true,
        ..HEADSET
    };
    for (out, on, sound) in [
        (HEADSET, false, true),
        (SPEAKERS, true, true),
        (HEADSET, true, false),
        (unknown, true, true),
    ] {
        let made = system(std::slice::from_ref(&out), None);
        let audio = if sound {
            menus(&made)
        } else {
            Audio::silent(1.0)
        };
        let mut rig = game(&made, audio, on, None);
        let before = Settings::load();
        key(&mut rig, "Enter");
        assert_eq!(top(&rig), SONGS);
        assert_eq!(rig.shell.play.prompt_step(), None);
        assert_eq!(Settings::load(), before);
    }
}
