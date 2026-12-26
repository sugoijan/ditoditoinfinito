//! The sound output a play is on, through its prompt, its start and its
//! end, on a made-up list of outputs (no device, no GPU, no window).

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ddi_ui::state::settings::Settings;

use super::*;
use crate::audio::outputs_tests::{HEADSET, Made, Out, SPEAKERS, choose, second, system};
use crate::shell::Shell;

/// Past any machine's slowness: a bound for a test that would never end.
const HUNG: std::time::Duration = std::time::Duration::from_secs(300);

pub(super) struct Rig {
    pub(super) shell: Shell,
    pub(super) env: Env,
    /// Its plays' clock (`Host::test_clock`), nanoseconds, which
    /// [`Rig::play_on`] moves on; the host's where there is none.
    pub(super) clock: Option<Arc<AtomicU64>>,
}

impl Rig {
    fn new(made: &std::sync::Arc<Made>) -> Rig {
        crate::audio::set_headless(true);
        let mut shell = Shell::named_at("select", Some(0.0));
        let env = shell.theme.clone().expect("the theme").0;
        Settings {
            dancing_hand: false,
            announcer: None,
            ..Settings::load()
        }
        .save();
        choose(Some(&HEADSET));
        shell.play.headless = true;
        shell.play.outputs = Some(made.clone());
        shell.play.display = Some(DeviceFingerprint::new("display:d", "d"));
        *shell.play.requested.borrow_mut() = Some(Request::song("beatucada", 2, true));
        Rig {
            shell,
            env,
            clock: None,
        }
    }

    /// The prompt polled until `done`.
    #[track_caller]
    pub(super) fn until(&mut self, done: impl Fn(&Host) -> bool) {
        let started = std::time::Instant::now();
        while !done(&self.shell.play) {
            let h = &self.shell.play;
            assert!(
                started.elapsed() < HUNG,
                "{:?}, waiting {:?}, on {:?}",
                h.prompt_step(),
                h.prompt_waiting(),
                h.play_fingerprint().map(|f| f.id)
            );
            (self.shell.play).poll(&mut self.shell.ui, &self.env, None, 48_000);
            self.shell.ui.update(0.0);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// Start pressed, once the prompt offers it (after an interrupted play,
    /// its Retry first).
    #[track_caller]
    fn start(&mut self) {
        if self.shell.play.prompt_step() == Some(PromptStep::Interrupted) {
            *self.shell.play.choice.borrow_mut() = Some(PromptChoice::Retry);
        }
        self.until(|h| h.prompt_ready());
        *self.shell.play.choice.borrow_mut() = Some(PromptChoice::Start);
        self.until(|h| h.playing());
    }

    /// The prompt's sound opened longer ago than Start waits for it.
    fn wait_out_the_sound(&mut self) {
        let Stage::Prompt(r) = &mut self.shell.play.stage else {
            panic!("a prompt");
        };
        let (_, at) = r.audio.as_mut().expect("opened");
        *at = at.checked_sub(SOUND_WAIT).expect("a machine up for longer");
    }

    /// The time its plays are at.
    pub(super) fn now(&self) -> HostTime {
        (self.clock.as_ref()).map_or_else(crate::clock::now, |c| {
            HostTime(c.load(Ordering::SeqCst) as f64 / 1e9)
        })
    }

    /// The play stepped until it is over, a few milliseconds of its clock
    /// at a time (waited for on the host's, at once on the rig's own), the
    /// devices looked at each second, as the shell does.
    #[track_caller]
    pub(super) fn play_on(&mut self) {
        self.play_for(f64::INFINITY);
    }

    /// [`Rig::play_on`], for so many seconds of its clock at most.
    #[track_caller]
    pub(super) fn play_for(&mut self, seconds: f64) {
        const STEP: std::time::Duration = std::time::Duration::from_millis(5);
        let began = self.now().0;
        let mut look = began;
        while self.shell.play.playing() && self.now().0 - began < seconds {
            match &self.clock {
                Some(c) => {
                    c.fetch_add(STEP.as_nanos() as u64, Ordering::SeqCst);
                }
                None => std::thread::sleep(STEP),
            }
            let now = self.now();
            let play = &mut self.shell.play;
            play.step_play(now, &mut self.shell.ui, &self.env);
            // Each second, the shell's look at the devices.
            if now.0 >= look {
                look += 1.0;
                play.devices_seen(play.play_fingerprint(), play.display.clone());
            }
            assert!(now.0 - began < HUNG.as_secs_f64(), "the play never ends");
        }
    }

    /// The output the play's offsets are of, from its start.
    pub(super) fn offsets_of(&self) -> String {
        let play = self.shell.play.running().expect("playing");
        play.session
            .devices
            .as_ref()
            .expect("known")
            .audio
            .id
            .clone()
    }
}

/// The output the prompt's sound was opened on, running or not.
fn opened_on(h: &Host, name: &str) -> bool {
    let Stage::Prompt(r) = &h.stage else {
        return false;
    };
    (r.audio.as_ref()).is_some_and(|(a, _)| a.info().is_some_and(|i| i.device == name))
}

fn plays_on(h: &Host, name: &str) -> bool {
    h.play_fingerprint()
        .is_some_and(|f| f.id.contains(&format!(":{name}:")))
}

#[test]
fn a_play_keeps_its_output_and_the_next_one_is_on_the_chosen_again() {
    let made = system(&[SPEAKERS], Some(&HEADSET));
    let mut rig = Rig::new(&made);
    // Missing: the prompt's sound is on the default; back while it
    // waits: there, and the play with it, at its offset.
    rig.until(|h| h.prompt_ready());
    assert!(plays_on(&rig.shell.play, "Speakers"));
    made.plug(&HEADSET);
    rig.until(|h| plays_on(h, "Headset"));
    rig.start();
    assert!(rig.offsets_of().contains(":Headset:"));

    // Unplugged: the play stops as interrupted, its prompt's sound on
    // the default.
    made.unplug(&HEADSET);
    made.fail();
    rig.play_on();
    assert_eq!(rig.shell.play.prompt_step(), Some(PromptStep::Interrupted));
    rig.until(|h| plays_on(h, "Speakers"));
    rig.start();
    assert!(rig.offsets_of().contains(":Speakers:"));

    // Back during that play: it stays where it is, to its end.
    made.plug(&HEADSET);
    let play = match &mut rig.shell.play.stage {
        Stage::Playing(_, play, _) => play,
        _ => panic!("playing"),
    };
    for _ in 0..10 {
        assert!(!second(play.session.audio_mut()));
    }
    assert!(plays_on(&rig.shell.play, "Speakers"));

    // Its next: on the chosen one again.
    made.fail();
    rig.play_on();
    rig.until(|h| plays_on(h, "Headset"));
    rig.start();
    assert!(rig.offsets_of().contains(":Headset:"));
}

/// An output that comes as the prompt has waited longer than its first
/// sound was given: Start waits for its first callback, and the play is
/// at its offset.
#[test]
fn start_waits_for_the_output_just_moved_to() {
    let made = system(&[SPEAKERS], Some(&HEADSET));
    let mut rig = Rig::new(&made);
    rig.until(|h| h.prompt_ready());
    rig.wait_out_the_sound();
    made.plug(&Out {
        cold: true,
        silent: true,
        ..HEADSET
    });
    rig.until(|h| opened_on(h, "Headset"));
    assert!(!rig.shell.play.prompt_ready());
    // Start pressed meanwhile starts nothing yet.
    *rig.shell.play.choice.borrow_mut() = Some(PromptChoice::Start);
    rig.until(|h| h.prompt_step() == Some(PromptStep::Loading));
    assert_eq!(rig.shell.play.prompt_waiting(), ["audio"]);
    made.warm();
    rig.until(|h| h.playing());
    assert!(rig.offsets_of().contains(":Headset:"));
}

/// The same as the one it is on goes: the system's default opened in that
/// very poll has its time too.
#[test]
fn start_waits_for_the_default_an_unplugged_output_left_it_to() {
    let made = system(&[SPEAKERS, HEADSET], Some(&HEADSET));
    let mut rig = Rig::new(&made);
    rig.until(|h| h.prompt_ready());
    assert!(plays_on(&rig.shell.play, "Headset"));
    rig.wait_out_the_sound();
    made.unplug(&HEADSET);
    made.unplug(&SPEAKERS);
    made.plug(&Out {
        cold: true,
        ..SPEAKERS
    });
    made.fail();
    rig.until(|h| opened_on(h, "Speakers"));
    assert!(!rig.shell.play.prompt_ready());
    made.warm();
    rig.start();
    assert!(rig.offsets_of().contains(":Speakers:"));
}

/// One that never calls back is waited for no longer than the first: the
/// play is then never at the offset of the output left, but at that of
/// the one it is on, or, where nothing says which it is, at none's.
#[test]
fn a_play_is_never_at_the_offset_of_an_output_it_is_not_on() {
    for silent in [false, true] {
        let made = system(&[SPEAKERS], Some(&HEADSET));
        let mut rig = Rig::new(&made);
        rig.until(|h| h.prompt_ready());
        // Seen by the devices' watcher, as each second's look has it.
        let speakers = rig.shell.play.play_fingerprint();
        let display = rig.shell.play.display.clone();
        rig.shell.play.watcher.probe(speakers, display);
        made.plug(&Out {
            cold: true,
            silent,
            ..HEADSET
        });
        rig.until(|h| opened_on(h, "Headset"));
        rig.wait_out_the_sound();
        rig.start();
        let play = rig.shell.play.running().expect("playing");
        let devices = play.session.devices.clone().map(|d| d.audio);
        let expected = (!silent).then(|| "audio:Test:Headset:44100:205".to_string());
        assert_eq!(devices.as_ref().map(|d| d.id.clone()), expected);
        // Known, it is the one it has once it runs.
        made.warm();
        let running = rig.shell.play.play_fingerprint();
        assert!(devices.is_none() || devices == running);
    }
}

/// Outside CoreAudio nothing says a stream's latency before it plays:
/// opened on the output seen last, the play is at that one's offset all the
/// same; on another, at the default one.
#[test]
fn a_play_before_its_first_callback_is_at_the_offset_of_the_output_seen_last_if_on_it() {
    let headset = Out {
        cold: true,
        silent: true,
        ..HEADSET
    };
    for on_it in [true, false] {
        let made = system(&[SPEAKERS], Some(&HEADSET));
        if on_it {
            made.plug(&headset);
        }
        let mut rig = Rig::new(&made);
        rig.until(|h| opened_on(h, if on_it { "Headset" } else { "Speakers" }));
        if on_it {
            made.warm();
        }
        // Seen by the devices' watcher, and calibrated.
        let seen = rig.shell.play.play_fingerprint().expect("running");
        let display = rig.shell.play.display.clone();
        (rig.shell.play.watcher).probe(Some(seen.clone()), display.clone());
        let mut s = Settings::load();
        Settings::touch_profile(&mut s.audio_profiles, &seen, 0.0).offset = 0.08;
        s.save();
        // The headset's stream opened anew, or for the first time.
        let opened = made.opened();
        if on_it {
            made.fail();
        } else {
            made.plug(&headset);
        }
        rig.until(|h| made.opened() > opened && opened_on(h, "Headset"));
        rig.wait_out_the_sound();
        rig.start();
        assert!(rig.shell.play.play_fingerprint().is_none());
        let play = rig.shell.play.running().expect("playing");
        let devices = play.session.devices.clone().map(|d| d.audio);
        assert_eq!(devices, on_it.then_some(seen));
        let s = Settings::load();
        let offset = if on_it { 0.08 } else { s.audio_offset };
        assert_eq!(s.audio_offset_for(devices.as_ref()), offset);
        // It runs a moment later: a change of devices only where it is one.
        made.warm();
        let running = rig.shell.play.play_fingerprint();
        assert!(running.is_some());
        let changed = rig.shell.play.watcher.probe(running, display);
        assert_eq!(changed, !on_it);
    }
}

/// An output says its delay during an ordinary play: its clock moves by
/// it, so that the play is flagged as one whose device changed.
#[test]
fn a_report_that_comes_during_a_play_flags_it() {
    let made = system(
        &[Out {
            silent: true,
            ..HEADSET
        }],
        Some(&HEADSET),
    );
    let mut rig = Rig::new(&made);
    let clock = Arc::new(AtomicU64::new(1_000_000_000));
    let c = clock.clone();
    rig.shell.play.test_clock = Some(Arc::new(move || c.load(Ordering::SeqCst)));
    rig.clock = Some(clock);
    rig.start();
    let flagged = |rig: &Rig| rig.shell.play.feed.borrow().device_changed;
    rig.play_for(2.0);
    assert!(rig.offsets_of().ends_with(":Headset:44100:0"));
    assert!(!flagged(&rig));
    made.report();
    rig.play_for(2.0);
    assert!(flagged(&rig));
}

/// An output that opens and fails before it ever runs, again and again,
/// does not hold Start back for ever.
#[test]
fn an_output_that_only_fails_has_the_one_wait() {
    let cold = Out {
        cold: true,
        ..HEADSET
    };
    let made = system(&[SPEAKERS, cold], Some(&HEADSET));
    let mut rig = Rig::new(&made);
    rig.until(|h| h.prompt_waiting() == ["audio"]);
    assert!(opened_on(&rig.shell.play, "Headset"));
    rig.wait_out_the_sound();
    rig.until(|h| h.prompt_ready());
    for _ in 0..2 {
        let opened = made.opened();
        made.fail();
        rig.until(|_| made.opened() > opened);
        assert!(rig.shell.play.prompt_ready());
    }
}
