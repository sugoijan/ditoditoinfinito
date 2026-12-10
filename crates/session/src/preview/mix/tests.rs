//! The preview's mix on a backend of the tests' own: a clock they move,
//! buffers that are their samples, and every call written down.

use std::borrow::Cow;

use ddi_platform::{AudioBackend, ClockSample, DeviceFingerprint, HostTime, SoundId};
use ddi_ui::state::sound_preview::{Cue, Levels, Part, Scene};

use super::{Backend, Mix};

/// Mono samples at 48 kHz.
#[derive(Clone)]
struct Buf(Vec<f32>);

const RATE: f64 = 48_000.0;

#[derive(Default)]
struct Fake {
    now: f64,
    latency: f64,
    next: SoundId,
    calls: Vec<String>,
}

impl AudioBackend for Fake {
    type Buffer = Buf;
    type Error = String;

    fn sample_rate(&self) -> f64 {
        RATE
    }
    fn master_ramp(&mut self, _: Option<f32>, _: f32, _: Option<f64>, _: f64) {}
    fn set_volume(&mut self, id: SoundId, volume: f32, seconds: f64) {
        self.calls.push(format!("volume {id} {volume} {seconds}"));
    }
    fn stop_all(&mut self) {}
    fn stop_music(&mut self) {}
    fn running(&self) -> bool {
        true
    }
    fn buffer_from_pcm(&self, channels: Vec<Vec<f32>>, _: f64) -> Result<Buf, String> {
        Ok(Buf(channels.into_iter().next().unwrap_or_default()))
    }
    fn fingerprint(&self) -> Option<DeviceFingerprint> {
        None
    }
    fn now(&self) -> ClockSample {
        ClockSample {
            context_time: self.now,
            host_time: HostTime(self.now),
            output_latency: self.latency,
        }
    }
    fn play(&mut self, b: &Buf, at: f64, offset: f64, volume: f32) -> Result<SoundId, String> {
        if b.0.is_empty() {
            return Err("empty".into());
        }
        self.next += 1;
        self.calls.push(format!(
            "play {} at {at:.3} from {offset:.3} gain {volume}",
            self.next
        ));
        Ok(self.next)
    }
    fn duration(&self, b: &Buf) -> f64 {
        b.0.len() as f64 / RATE
    }
    fn play_voice(&mut self, b: &Buf, at: f64, volume: f32) -> Result<SoundId, String> {
        self.next += 1;
        self.calls
            .push(format!("voice {} at {at:.3} gain {volume}", self.next));
        let _ = b;
        Ok(self.next)
    }
}

impl Backend for Fake {
    fn clock(&self) -> f64 {
        self.now
    }
    fn set_master(&mut self, volume: f32) {
        self.calls.push(format!("master {volume}"));
    }
    fn length(&self, b: &Buf) -> f64 {
        self.duration(b)
    }
    fn samples<'a>(&self, b: &'a Buf) -> (Cow<'a, [f32]>, usize, f64) {
        (Cow::Borrowed(&b.0), 1, RATE)
    }
}

fn seconds(s: f64) -> Buf {
    Buf(vec![0.25; (s * RATE) as usize])
}

fn scene() -> Scene {
    Scene {
        name: "fake",
        length: 2.0,
        music: true,
        music_from: 0.0,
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
                at: 1.25,
                part: Part::Line,
            },
        ],
        voice: None,
        take: None,
    }
}

/// A preview from its start to its stop: the record's lines, the loops
/// scheduled a second ahead, a line cut by the one before it, the voices'
/// share given to every voice its last scheduling kept, a stall's loops
/// passed over and the one playing joined, what is heard, and the sounds
/// handed back to be stopped.
#[test]
fn a_preview_is_scheduled_recorded_and_stopped() {
    let mut audio = Fake {
        now: 10.0,
        latency: 0.02,
        ..Fake::default()
    };
    let levels = Levels {
        volume: 0.5,
        voice: 0.8,
    };
    let mut mix = Mix::new(&audio, scene(), levels);
    assert!(mix.wants(Part::Line) && !mix.wants(Part::Mine));
    mix.music_in(Ok(seconds(3.0)));
    mix.line_in(Ok(seconds(0.5)));
    mix.schedule(&mut audio, 10.0);
    assert!(audio.calls.is_empty(), "nothing before its start is set");
    assert!(mix.heard(&audio).is_none());
    let now = audio.clock();
    mix.start_at(now);
    mix.make_waves(&audio);
    mix.schedule(&mut audio, now);
    assert_eq!(
        mix.given,
        [
            "fake master 0.500",
            "made clap",
            "loop 0 music at 10.050 for 2.000 gain 1.000",
            "loop 0 line at 10.350 (+0.300) for 0.500 gain 0.800 on the voice's bus",
            "loop 0 clap at 10.550 (+0.500) for 0.120 gain 1.000",
            "loop 0 line at 11.300 (+1.250) for 0.500 gain 0.800 on the voice's bus",
        ]
    );
    mix.set_levels(
        &mut audio,
        Levels {
            volume: 0.25,
            voice: 0.4,
        },
    );
    assert_eq!(
        audio.calls[audio.calls.len() - 3..],
        ["master 0.25", "volume 2 0.4 0.03", "volume 4 0.4 0.03"]
    );
    audio.now = 10.4;
    let heard = mix.heard(&audio).expect("heard");
    assert!((heard.at - 0.33).abs() < 1e-9, "{}", heard.at);
    assert_eq!(heard.levels.voice, 0.4);
    // Five seconds held up: loop 2 joined 0.55 s in, its line at 0.3 s
    // left out.
    audio.now = 15.6;
    mix.schedule(&mut audio, 15.6);
    let after: Vec<&str> = mix.given[8..].iter().map(String::as_str).collect();
    assert_eq!(
        after,
        [
            "loop 2 music at 15.600 from 1.550 for 0.450 gain 1.000",
            "loop 3 music at 16.050 for 2.000 gain 1.000",
            "loop 3 line at 16.350 (+0.300) for 0.500 gain 0.400 on the voice's bus",
            "loop 3 clap at 16.550 (+0.500) for 0.120 gain 1.000",
            "loop 3 line at 17.300 (+1.250) for 0.500 gain 0.400 on the voice's bus",
        ],
        "{:?}",
        mix.given
    );
    let mut stopped = Vec::new();
    mix.stop(|id| stopped.push(id));
    assert_eq!(stopped, [5, 6, 7, 8, 9], "the sounds not over");
    assert_eq!(mix.given.last().map(String::as_str), Some("stopped"));
}

/// Its music and its line failing, and a cue whose sound will not play:
/// each an error of the record, after what was given.
#[test]
fn what_fails_is_an_error_of_the_record() {
    let mut audio = Fake::default();
    let levels = Levels {
        volume: 1.0,
        voice: 1.0,
    };
    let mut mix = Mix::new(&audio, scene(), levels);
    mix.music_in(Err("no music".into()));
    mix.line_in(Err("no line".into()));
    mix.clap = Some(Buf(Vec::new()));
    mix.start_at(0.0);
    mix.make_waves(&audio);
    mix.schedule(&mut audio, 0.0);
    let record: Vec<String> = mix.record().collect();
    assert_eq!(
        record,
        [
            "fake master 1.000",
            "made clap",
            "error music: no music",
            "error line: no line",
            "error empty"
        ]
    );
}

/// The music each loop plays, the same on both shells (round DS): the
/// excerpt handed over, from its start at the loop's (a loop joined
/// part-way from where it is) to its end, at full gain, one call to the
/// mixer each and nothing else ever said of it (no gain ramped, nothing
/// moved), and none where a loop is joined past its end.
#[test]
fn each_loop_plays_its_music_once_at_full_gain_with_no_ramp() {
    let mut audio = Fake {
        now: 4.0,
        ..Fake::default()
    };
    let levels = Levels {
        volume: 1.0,
        voice: 1.0,
    };
    let scene = Scene {
        cues: Vec::new(),
        ..scene()
    };
    let mut mix = Mix::new(&audio, scene, levels);
    // An excerpt shorter than the loop: 1.5 s of a 2 s loop.
    mix.music_in(Ok(seconds(1.5)));
    mix.start_at(4.0);
    mix.make_waves(&audio);
    mix.schedule(&mut audio, 4.0);
    audio.now = 5.2;
    mix.schedule(&mut audio, 5.2);
    // Loop 3 joined 1.6 s in, past the excerpt's end: none of it; loop 4
    // from its start.
    audio.now = 11.65;
    mix.schedule(&mut audio, 11.65);
    assert_eq!(
        audio.calls,
        [
            "play 1 at 4.050 from 0.000 gain 1",
            "play 2 at 6.050 from 0.000 gain 1",
            "play 3 at 12.050 from 0.000 gain 1",
        ],
        "one play a loop at full gain, nothing else"
    );
    assert_eq!(
        &mix.given[1..],
        [
            "loop 0 music at 4.050 for 1.500 gain 1.000",
            "loop 1 music at 6.050 for 1.500 gain 1.000",
            "loop 4 music at 12.050 for 1.500 gain 1.000",
        ]
    );
    // The levels moved: the master alone, never the music's own gain.
    mix.set_levels(
        &mut audio,
        Levels {
            volume: 0.5,
            voice: 0.5,
        },
    );
    assert_eq!(audio.calls[3..], ["master 0.5"]);
}

/// Round R4 (B4): a scene of no length, or of a length not a number, is
/// never scheduled: nothing given, and the scheduling ends (it never
/// did).
#[test]
fn a_scene_of_no_length_is_never_scheduled() {
    for length in [0.0, -1.0, f64::NAN] {
        let mut audio = Fake {
            now: 10.0,
            ..Fake::default()
        };
        let mut s = scene();
        s.length = length;
        let mut mix = Mix::new(&audio, s, Levels { volume: 0.5, voice: 0.8 });
        mix.music_in(Ok(seconds(3.0)));
        mix.start_at(10.0);
        let before = mix.given.len();
        mix.schedule(&mut audio, 10.0);
        assert_eq!(mix.given.len(), before, "{length}: {:?}", mix.given);
        assert!(audio.calls.iter().all(|c| !c.starts_with("play")), "{length}");
    }
}

/// Round R4 (B7): the record keeps its last [`super::KEPT`] lines, the
/// newest last, however long a preview plays.
#[test]
fn a_long_preview_keeps_its_last_lines() {
    let mut audio = Fake {
        now: 10.0,
        ..Fake::default()
    };
    let mut mix = Mix::new(&audio, scene(), Levels { volume: 0.5, voice: 0.8 });
    mix.music_in(Ok(seconds(3.0)));
    mix.line_in(Ok(seconds(0.5)));
    mix.start_at(10.0);
    // An hour of two-second loops, a frame a second.
    for second in 0..3600 {
        let now = 10.0 + f64::from(second);
        audio.now = now;
        mix.schedule(&mut audio, now);
    }
    assert_eq!(mix.given.len(), super::KEPT);
    assert!(mix.given.last().unwrap().starts_with("loop 1799 "), "{:?}", mix.given.last());
}
