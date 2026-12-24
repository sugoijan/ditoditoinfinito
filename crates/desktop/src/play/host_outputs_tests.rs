//! The sound output a play is on, through its prompt, its start and its
//! end, on a made-up list of outputs (no device, no GPU, no window).

use ddi_ui::state::settings::Settings;

use super::*;
use crate::audio::outputs_tests::{HEADSET, Made, SPEAKERS, choose, second, system};
use crate::shell::Shell;

/// Past any machine's slowness: a bound for a test that would never end.
const HUNG: std::time::Duration = std::time::Duration::from_secs(300);

struct Rig {
    shell: Shell,
    env: Env,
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
        Rig { shell, env }
    }

    /// The prompt polled until `done`.
    #[track_caller]
    fn until(&mut self, done: impl Fn(&Host) -> bool) {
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

    /// The play stepped on the host's clock until it is over.
    fn play_on(&mut self) {
        while self.shell.play.playing() {
            let now = crate::clock::now();
            self.shell
                .play
                .step_play(now, &mut self.shell.ui, &self.env);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    /// The output the play's offsets are of, from its start.
    fn offsets_of(&self) -> String {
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
