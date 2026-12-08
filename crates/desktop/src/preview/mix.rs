//! A chooser's or a dial's sound preview on desktop (round PX-B,
//! `ddi_ui::state::sound_preview`): a scene's loop played on the audio
//! clock by [`super::Player`], through the mix both shells share
//! (`ddi_session::preview::mix`): the bundled song's excerpt (decoded on
//! the decoder's thread from its preview's start, as long as the loop),
//! the chosen announcer's line on the voice's bus (read and decoded on a
//! thread), and the game's own event sounds made in code. What is the
//! desktop's own: those decodes waited for, the music's ends faded by
//! gain ramps, the device being opened waited for, and each sound stopped
//! by its id.

use std::borrow::Cow;
use std::sync::mpsc::{Receiver, TryRecvError};

use ddi_platform::SoundId;
use ddi_session::preview::mix::{self, Backend, Music};
use ddi_ui::state::sound_preview::{FADE, Heard, Levels, Part, Scene};

use crate::audio::{Audio, Sound};

impl Backend for Audio {
    fn clock(&self) -> f64 {
        self.context_time()
    }

    fn set_master(&mut self, volume: f32) {
        self.set_master_volume(volume);
    }

    fn length(&self, buffer: &Sound) -> f64 {
        buffer.duration()
    }

    fn samples<'a>(&self, buffer: &'a Sound) -> (Cow<'a, [f32]>, usize, f64) {
        (
            Cow::Borrowed(&buffer.data),
            usize::from(buffer.channels),
            f64::from(buffer.rate),
        )
    }

    /// The music to the loop's end (or its own), faded in and out over
    /// [`FADE`] by its gain; none where that leaves nothing between the
    /// fades.
    fn play_music(
        &mut self,
        music: &Sound,
        at: f64,
        into: f64,
        due: f64,
        length: f64,
    ) -> Option<Result<Music, String>> {
        let end = due + length.min(music.duration());
        if end - at <= 2.0 * FADE {
            return None;
        }
        let id = self.play_sound(music, at, into, 0.0);
        self.gain_at(id, 0.0, at);
        self.gain_ramp(id, 1.0, at + FADE);
        self.gain_at(id, 1.0, end - FADE);
        self.gain_ramp(id, 0.0, end);
        self.stop_at(id, Some(end));
        Some(Ok(Music {
            id,
            end,
            seconds: end - at,
        }))
    }
}

/// A scene's loop being played: the shared mix, and the music's decode
/// and the line's thread it waits for.
pub struct Mix {
    pub mix: mix::Mix<Audio>,
    /// The music's decode on the decoder's thread, by its job's id.
    music: Option<u64>,
    line: Option<Receiver<Result<Sound, String>>>,
}

impl Mix {
    /// `scene` at `levels` on `audio`: the music decoded by `music` (the
    /// decoder's job, `None` without music), the line by `line` (`None`
    /// without one), the event sounds made now.
    pub fn new(
        audio: &mut Audio,
        scene: Scene,
        levels: Levels,
        music: Option<u64>,
        line: Option<Receiver<Result<Sound, String>>>,
    ) -> Mix {
        let mix = mix::Mix::new(audio, scene, levels);
        audio.set_master_volume(levels.volume);
        Mix {
            music: music.filter(|_| mix.scene.music),
            line: line.filter(|_| mix.wants(Part::Line)),
            mix,
        }
    }

    /// The decoder's job `id` is done: the music, if it is this one's.
    pub fn decoded(&mut self, id: u64, result: &Result<Sound, String>) -> bool {
        if self.music != Some(id) {
            return false;
        }
        self.music = None;
        self.mix.music_in(result.clone());
        true
    }

    /// Whether it waits for its music's decode or its line.
    pub fn waiting(&self) -> bool {
        self.music.is_some() || self.line.is_some()
    }

    /// The levels from now: the master's, the voices' share.
    pub fn set_levels(&mut self, audio: &mut Audio, levels: Levels) {
        self.mix.set_levels(audio, levels);
    }

    /// Moves it on: the line's decode, the start once all is in, each
    /// loop scheduled ahead of its start.
    pub fn tick(&mut self, audio: &mut Audio) {
        if let Some(rx) = &self.line {
            match rx.try_recv() {
                Ok(line) => {
                    self.line = None;
                    self.mix.line_in(line);
                }
                Err(TryRecvError::Disconnected) => self.line = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        // Nothing scheduled into a device still being opened (round DS-A:
        // a dial opened under the loader's last moments): started once it
        // is in, at the level asked for.
        if self.waiting() || audio.pending() {
            return;
        }
        let now = audio.clock();
        if !self.mix.started() {
            audio.set_master_volume(self.mix.levels().volume);
            self.mix.start_at(now);
            self.mix.make_waves(audio);
        }
        self.mix.schedule(audio, now);
    }

    /// What is heard of it now; `None` until it plays.
    pub fn heard(&self, audio: &Audio) -> Option<Heard> {
        self.mix.heard(audio)
    }

    /// Everything it scheduled stopped (a 5 ms fade).
    pub fn stop(&mut self, audio: &mut Audio) {
        self.mix.stop(|id: SoundId| audio.stop_at(id, None));
    }
}
#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    use ddi_ui::state::sound_preview::{Cue, Levels, Part, Scene};

    use super::Mix;
    use crate::audio::Audio;

    /// A clap's loop on a host clock of the test's own: after a stall of
    /// many loops (a frame long late, the window's thread held up), the
    /// loops already over are passed over, never all scheduled at once,
    /// and nothing is scheduled before the clock's now.
    #[test]
    fn a_stall_never_schedules_the_loops_it_missed_at_once() {
        let now = Arc::new(AtomicU64::new(1_000_000_000));
        let c = now.clone();
        let mut audio = Audio::headless(1.0, Some(Arc::new(move || c.load(Ordering::SeqCst))));
        let scene = Scene {
            name: "claps",
            length: 0.5,
            music: false,
            music_from: 0.0,
            cues: vec![Cue { at: 0.25, part: Part::Clap }],
            voice: None,
        };
        let levels = Levels { volume: 1.0, voice: 1.0 };
        let mut mix = Mix::new(&mut audio, scene, levels, None, None);
        mix.tick(&mut audio);
        let loops = |mix: &Mix| mix.mix.given.iter().filter(|l| l.contains(" clap at ")).count();
        let first = loops(&mix);
        assert!((2..=3).contains(&first), "{:?}", mix.mix.given);
        // Ten seconds held up: twenty loops gone by.
        now.fetch_add(10_000_000_000, Ordering::SeqCst);
        let at = audio.context_time();
        mix.tick(&mut audio);
        let after: Vec<&String> = mix.mix.given.iter().filter(|l| l.contains(" clap at ")).skip(first).collect();
        assert!((2..=3).contains(&after.len()), "{after:?}");
        for l in after {
            let when: f64 = l.split(" at ").nth(1).unwrap().split(' ').next().unwrap().parse().unwrap();
            assert!(when >= at, "{l} before {at}");
        }
        // Music under it, two seconds a loop: after a stall the loop
        // playing is joined part-way, its music from where it is.
        let scene = Scene {
            length: 2.0,
            music: true,
            ..scene_of(&mix)
        };
        let mut mix = Mix::new(&mut audio, scene, levels, Some(1), None);
        let music = audio.buffer_from_pcm(vec![vec![0.1; 96_000]], 48_000).unwrap();
        assert!(mix.decoded(1, &Ok(music)));
        mix.tick(&mut audio);
        let music = |mix: &Mix| mix.mix.given.iter().filter(|l| l.contains(" music at ")).cloned().collect::<Vec<_>>();
        assert_eq!(music(&mix).len(), 1, "{:?}", mix.mix.given);
        now.fetch_add(7_000_000_000, Ordering::SeqCst);
        mix.tick(&mut audio);
        let given = music(&mix);
        assert_eq!(given.len(), 2, "{given:?}");
        // 7 s on from 0.05 s before the first loop: loop 3, 0.95 s in.
        assert!(given[1].starts_with("loop 3 music at ") && given[1].contains(" from 0.950 for 1.050"), "{given:?}");
    }

    fn scene_of(mix: &Mix) -> Scene {
        mix.mix.scene.clone()
    }

    /// What the mixer was given, then the errors, as `Player::given`
    /// reads them.
    fn record(mix: &Mix) -> Vec<String> {
        let mut v = mix.mix.given.clone();
        v.extend(mix.mix.errors.iter().map(|e| format!("error {e}")));
        v
    }

    /// The whole record of two previews on a clock of the test's own,
    /// line for line: its music decoded after a tick, its line in by its
    /// thread, a line cut by the one before, the clap and the mine sound,
    /// the levels moved, a stall, what is heard, the stop; then one whose
    /// music and line both fail.
    #[test]
    fn a_previews_record_is_written_as_before() {
        let now = Arc::new(AtomicU64::new(3_000_000_000));
        let c = now.clone();
        let mut audio = Audio::headless(1.0, Some(Arc::new(move || c.load(Ordering::SeqCst))));
        let scene = Scene {
            name: "pinned",
            length: 2.0,
            music: true,
            music_from: 0.25,
            cues: vec![
                Cue {
                    at: 0.3,
                    part: Part::Line,
                },
                Cue {
                    at: 0.4,
                    part: Part::Line,
                },
                Cue {
                    at: 0.5,
                    part: Part::Clap,
                },
                Cue {
                    at: 1.0,
                    part: Part::Mine,
                },
                Cue {
                    at: 1.25,
                    part: Part::Line,
                },
            ],
            voice: None,
        };
        let levels = Levels {
            volume: 0.7,
            voice: 0.5,
        };
        let (tx, rx) = std::sync::mpsc::channel();
        let mut mix = Mix::new(&mut audio, scene.clone(), levels, Some(7), Some(rx));
        mix.tick(&mut audio);
        assert!(mix.waiting());
        let line = audio
            .buffer_from_pcm(vec![vec![0.2; 24_000]], 48_000)
            .unwrap();
        tx.send(Ok(line)).unwrap();
        mix.tick(&mut audio);
        assert!(mix.waiting(), "the music still decoding");
        assert!(!mix.decoded(8, &Err("not this one".into())));
        let music = audio
            .buffer_from_pcm(vec![vec![0.1; 72_000], vec![-0.1; 72_000]], 48_000)
            .unwrap();
        assert!(mix.decoded(7, &Ok(music)));
        now.fetch_add(10_000_000, Ordering::SeqCst);
        mix.tick(&mut audio);
        assert!(mix.heard(&audio).is_none(), "not heard before its start");
        mix.set_levels(
            &mut audio,
            Levels {
                volume: 0.4,
                voice: 0.5,
            },
        );
        mix.set_levels(
            &mut audio,
            Levels {
                volume: 0.4,
                voice: 0.25,
            },
        );
        mix.set_levels(
            &mut audio,
            Levels {
                volume: 0.4,
                voice: 0.25,
            },
        );
        now.fetch_add(1_500_000_000, Ordering::SeqCst);
        mix.tick(&mut audio);
        let heard = mix.heard(&audio).expect("heard");
        let heard = format!(
            "heard {} at {:.6} levels {:?} rate {}",
            heard.scene, heard.at, heard.levels, heard.waves.rate
        );
        now.fetch_add(7_300_000_000, Ordering::SeqCst);
        mix.tick(&mut audio);
        mix.stop(&mut audio);
        let mut got = record(&mix);
        got.push(heard);
        // Its music and its line both failing.
        let (tx, rx) = std::sync::mpsc::channel();
        let mut mix = Mix::new(&mut audio, scene, levels, Some(9), Some(rx));
        tx.send(Err("no such line".into())).unwrap();
        mix.tick(&mut audio);
        assert!(mix.decoded(9, &Err("no such music".into())));
        mix.tick(&mut audio);
        mix.stop(&mut audio);
        got.extend(record(&mix));
        let want: &[&str] = &[
            "pinned master 0.700",
            "made clap",
            "made mine",
            "loop 0 music at 0.060 for 1.500 gain 1.000",
            "loop 0 line at 0.360 (+0.300) for 0.500 gain 0.500 on the voice's bus",
            "loop 0 clap at 0.560 (+0.500) for 0.120 gain 1.000",
            "loop 0 mine at 1.060 (+1.000) for 0.400 gain 1.000",
            "loop 0 line at 1.310 (+1.250) for 0.500 gain 0.500 on the voice's bus",
            "master 0.400",
            "voice 0.250",
            "loop 1 music at 2.060 for 1.500 gain 1.000",
            "loop 1 line at 2.360 (+0.300) for 0.500 gain 0.250 on the voice's bus",
            "loop 1 clap at 2.560 (+0.500) for 0.120 gain 1.000",
            "loop 1 mine at 3.060 (+1.000) for 0.400 gain 1.000",
            "loop 1 line at 3.310 (+1.250) for 0.500 gain 0.250 on the voice's bus",
            "loop 4 music at 8.810 from 0.750 for 0.750 gain 1.000",
            "loop 4 mine at 9.060 (+1.000) for 0.400 gain 1.000",
            "loop 4 line at 9.310 (+1.250) for 0.500 gain 0.250 on the voice's bus",
            "stopped",
            "heard pinned at 1.450000 levels Levels { volume: 0.4, voice: 0.25 } rate 48000",
            "pinned master 0.700",
            "made clap",
            "made mine",
            "loop 0 clap at 9.360 (+0.500) for 0.120 gain 1.000",
            "loop 0 mine at 9.860 (+1.000) for 0.400 gain 1.000",
            "stopped",
            "error line: no such line",
            "error music: no such music",
        ];
        assert_eq!(got, want, "{}", got.join("\n"));
    }
}
