//! Sound previews a chooser or a dial plays (round PX-B,
//! `docs/plans/ui-levels.md`, section 27): a loop of a bundled song's
//! music with the announcer's lines and the game's own event sounds (the
//! assist clap, the mine sound) at given moments of it, played by each
//! shell on its audio clock while a dial or a tile is shown, and what is
//! heard of it now, for the pictures that follow it.
//!
//! - A [`Scene`] says what plays: how long its loop is, and each sound at
//!   its second of the loop ([`Cue`]). The music runs the whole loop.
//! - [`Levels`]: the game's Volume (the master's gain; muted is 0) and the
//!   announcer's share of it, followed live as a dial moves.
//! - Each shell plays a scene (desktop's `crate::preview`, the web's
//!   `crate::sound_preview`) and, while it plays, answers [`heard`] through
//!   the listener it installs ([`listen`]): the second of the loop heard
//!   now (by its audio clock, the output's latency taken off: the picture
//!   follows what is heard, as a play's does) and the [`Waves`] of what it
//!   plays, made from the very samples it handed its mixer.
//! - A picture reads [`heard`] each frame; where nothing plays (the sound
//!   refused, not decoded yet, reduced motion) it gets `None` and rests.
//!
//! Nothing here plays a sound: the shells do. Pure, natively tested.

use std::cell::RefCell;
use std::rc::Rc;

/// What a cue plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    /// A line of the announcer chosen, on the voice's bus (its share of
    /// the volume).
    Line,
    /// The assist clap (`ddi_session::sounds::clap`).
    Clap,
    /// The mine sound (`ddi_session::sounds::mine`).
    Mine,
}

/// A sound at a second of the loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub at: f64,
    pub part: Part,
}

/// A preview: a loop of `length` seconds of the music (a bundled song's
/// preview from its start, faded in and out at the loop's ends) and the
/// cues over it.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// What it is, for the record (`__DDI_DEBUG`, the desktop's log).
    pub name: &'static str,
    pub length: f64,
    /// Whether the music plays under the cues.
    pub music: bool,
    pub cues: Vec<Cue>,
}

/// The music fades in and out at the loop's ends over this (seconds), so
/// that its seam makes no click.
pub const FADE: f64 = 0.08;

/// The volumes' preview: eight seconds of the music, the announcer saying
/// a line a second and a half in (heard against the music, as in a play).
pub fn mix() -> Scene {
    Scene {
        name: "mix",
        length: 8.0,
        music: true,
        cues: vec![Cue {
            at: 1.5,
            part: Part::Line,
        }],
    }
}

/// The cues of `scene` as each loop plays them, with what each plays
/// (`length` of each part's sound, `None` where the shell has none): a line
/// only once the line before it has ended (the voice says one at a time),
/// a part without its sound left out. Both shells schedule these.
pub fn plays(scene: &Scene, length: impl Fn(Part) -> Option<f64>) -> Vec<(f64, Part)> {
    let mut out = Vec::new();
    let mut voice_free = f64::NEG_INFINITY;
    for c in &scene.cues {
        let Some(l) = length(c.part) else { continue };
        if c.part == Part::Line {
            if c.at < voice_free {
                continue;
            }
            voice_free = c.at + l;
        }
        out.push((c.at, c.part));
    }
    out
}

/// The music's samples (interleaved over `channels`, at `rate`) faded in
/// and out over [`FADE`] at the loop's ends, so that each loop's seam
/// makes no click: the shells hand the mixer the excerpt so.
pub fn fade_ends(samples: &mut [f32], channels: usize, rate: f64) {
    let channels = channels.max(1);
    let frames = samples.len() / channels;
    let n = ((FADE * rate) as usize).min(frames / 2);
    for i in 0..n {
        let g = i as f32 / n as f32;
        for c in 0..channels {
            samples[i * channels + c] *= g;
            samples[(frames - 1 - i) * channels + c] *= g;
        }
    }
}

/// The levels a preview plays at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    /// The game's Volume (the master's gain, 0 to 1; muted is 0).
    pub volume: f32,
    /// The announcer's share of it (0 to 1).
    pub voice: f32,
}

/// How loud what a preview plays is, before its levels: each part's mean
/// square in each [`Waves::BIN`] of the loop (the music, the voice, and
/// the event sounds; sounds on one track add), from the samples the
/// shell's mixer is handed. Its root ([`Waves::level`]) is the sound's
/// RMS, which follows the beat as the ear does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waves {
    pub length: f64,
    pub music: Vec<f32>,
    pub voice: Vec<f32>,
    pub events: Vec<f32>,
}

/// Which track of [`Waves`] a sound goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Music,
    Voice,
    Events,
}

impl Waves {
    /// Seconds a bin.
    pub const BIN: f64 = 0.01;

    /// Empty peaks for a loop of `length` seconds.
    pub fn new(length: f64) -> Waves {
        let n = (length / Self::BIN).ceil().max(1.0) as usize;
        Waves {
            length,
            music: vec![0.0; n],
            voice: vec![0.0; n],
            events: vec![0.0; n],
        }
    }

    fn track(&mut self, t: Track) -> &mut Vec<f32> {
        match t {
            Track::Music => &mut self.music,
            Track::Voice => &mut self.voice,
            Track::Events => &mut self.events,
        }
    }

    /// A sound of `frames` frames at `rate` Hz starting `at` seconds into
    /// the loop, its samples interleaved over `channels` (`gain` its own
    /// gain on its track), cut at the loop's end.
    pub fn add(&mut self, track: Track, at: f64, samples: &[f32], channels: usize, rate: f64, gain: f32) {
        let channels = channels.max(1);
        if rate <= 0.0 {
            return;
        }
        let per = 1.0 / (Self::BIN * rate) as f32;
        let bins = self.track(track);
        let n = bins.len();
        for (i, frame) in samples.chunks(channels).enumerate() {
            let t = at + i as f64 / rate;
            if t < 0.0 {
                continue;
            }
            let b = (t / Self::BIN) as usize;
            if b >= n {
                break;
            }
            let x = frame.iter().sum::<f32>() / frame.len() as f32 * gain;
            bins[b] += x * x * per;
        }
    }

    /// `track`'s RMS at loop second `t` (round the loop) over the bins
    /// within `smooth` seconds each way.
    pub fn level(&self, track: Track, t: f64, smooth: f64) -> f32 {
        let bins = match track {
            Track::Music => &self.music,
            Track::Voice => &self.voice,
            Track::Events => &self.events,
        };
        let n = bins.len();
        if n == 0 {
            return 0.0;
        }
        let reach = (smooth / Self::BIN).round().max(0.0) as isize;
        let at = (t.rem_euclid(self.length.max(Self::BIN)) / Self::BIN) as isize;
        let sum: f32 = (-reach..=reach)
            .map(|d| bins[(at + d).rem_euclid(n as isize) as usize])
            .sum();
        (sum / (2 * reach + 1) as f32).sqrt()
    }
}

/// What a preview plays now, as heard.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub scene: &'static str,
    /// The loop's second heard now.
    pub at: f64,
    pub levels: Levels,
    pub waves: Rc<Waves>,
}

impl Heard {
    /// The gain `track` is heard at (the master's and the voice's share).
    pub fn gain(&self, track: Track) -> f32 {
        match track {
            Track::Voice => self.levels.volume * self.levels.voice,
            _ => self.levels.volume,
        }
    }

    /// `track`'s level heard `ago` seconds before now (its RMS times its
    /// gain; 0 to 1 and over).
    pub fn level(&self, track: Track, ago: f64) -> f32 {
        self.waves.level(track, self.at - ago, 0.02) * self.gain(track)
    }
}

/// A level as a picture shows it: its decibels over the range a picture
/// draws (−54 dB to 0) as a share, 0 for silence.
pub fn shown(level: f32) -> f32 {
    if level <= 0.0 {
        return 0.0;
    }
    ((20.0 * level.log10() + RANGE_DB) / RANGE_DB).clamp(0.0, 1.0)
}

/// The decibels a picture's height spans.
pub const RANGE_DB: f32 = 54.0;

/// What a shell answers while it plays a preview.
pub type Listener = Rc<dyn Fn() -> Option<Heard>>;

thread_local! {
    static LISTENER: RefCell<Option<Listener>> = const { RefCell::new(None) };
}

/// The shell's listener while it plays a preview (`None`: none plays).
pub fn listen(listener: Option<Listener>) {
    LISTENER.with_borrow_mut(|l| *l = listener);
}

/// What is heard of the preview playing now; `None` where none plays (or
/// it is not heard yet: decoding, the browser refused it).
pub fn heard() -> Option<Heard> {
    let l = LISTENER.with_borrow(Clone::clone)?;
    l()
}

/// A loop's second heard at context time `heard` (the clock's now less the
/// output's latency) for a loop whose second 0 plays at `start` and runs
/// `length`; `None` before it starts.
pub fn loop_second(heard: f64, start: f64, length: f64) -> Option<f64> {
    (heard >= start && length > 0.0).then(|| (heard - start).rem_euclid(length))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_are_kept_by_bin_and_read_round_the_loop() {
        let mut w = Waves::new(1.0);
        assert_eq!(w.music.len(), 100);
        // 0.1 s of a stereo sound at 1 kHz from 0.5 s, its channels the
        // same: a square of 0.5 from 0.53 s on, silence before.
        let samples: Vec<f32> = (0..100)
            .flat_map(|i| {
                let x = if i >= 30 { if i % 2 == 0 { 0.5 } else { -0.5 } } else { 0.0 };
                [x, x]
            })
            .collect();
        w.add(Track::Music, 0.5, &samples, 2, 1000.0, 1.0);
        assert!((w.level(Track::Music, 0.535, 0.0) - 0.5).abs() < 1e-4);
        assert_eq!(w.level(Track::Music, 0.515, 0.0), 0.0);
        assert_eq!(w.level(Track::Music, 0.7, 0.0), 0.0);
        // Round the loop: 1.535 is 0.535.
        assert!((w.level(Track::Music, 1.535, 0.0) - 0.5).abs() < 1e-4);
        // Smoothed over a bin each way: half of the energy.
        assert!((w.level(Track::Music, 0.525, 0.01) - (0.25f32 / 3.0).sqrt()).abs() < 1e-4);
        // Past the loop's end: cut; a gain of its own.
        w.add(Track::Voice, 0.95, &[1.0; 200], 1, 1000.0, 0.5);
        assert!((w.level(Track::Voice, 0.995, 0.0) - 0.5).abs() < 1e-4);
        assert_eq!(w.level(Track::Voice, 0.0, 0.0), 0.0);
    }

    #[test]
    fn what_is_heard_follows_the_levels() {
        let mut w = Waves::new(2.0);
        w.add(Track::Music, 0.0, &[0.5; 100], 1, 100.0, 1.0);
        w.add(Track::Voice, 0.0, &[1.0; 100], 1, 100.0, 1.0);
        let h = Heard {
            scene: "mix",
            at: 0.5,
            levels: Levels { volume: 0.5, voice: 0.25 },
            waves: Rc::new(w),
        };
        assert!((h.level(Track::Music, 0.1) - 0.25).abs() < 1e-6);
        assert!((h.level(Track::Voice, 0.1) - 0.125).abs() < 1e-6);
        // Muted: nothing.
        let muted = Heard {
            levels: Levels { volume: 0.0, voice: 1.0 },
            ..h
        };
        assert_eq!(muted.level(Track::Music, 0.1), 0.0);
        assert_eq!(shown(0.0), 0.0);
        assert_eq!(shown(1.0), 1.0);
        assert!((shown(0.5) - (1.0 - 6.0206 / 54.0)).abs() < 1e-3);
    }

    #[test]
    fn a_line_waits_for_the_one_before_and_a_part_without_a_sound_is_left_out() {
        let scene = Scene {
            name: "t",
            length: 6.0,
            music: true,
            cues: vec![
                Cue { at: 0.5, part: Part::Line },
                Cue { at: 1.0, part: Part::Line },
                Cue { at: 2.0, part: Part::Clap },
                Cue { at: 2.5, part: Part::Mine },
                Cue { at: 3.0, part: Part::Line },
            ],
        };
        let p = plays(&scene, |part| match part {
            Part::Line => Some(2.0),
            Part::Clap => Some(0.1),
            Part::Mine => None,
        });
        assert_eq!(p, vec![(0.5, Part::Line), (2.0, Part::Clap), (3.0, Part::Line)]);
        // A second of stereo: faded over FADE at each end, whole between.
        let mut s = vec![1.0f32; 2 * 48_000];
        fade_ends(&mut s, 2, 48_000.0);
        assert_eq!((s[0], s[1]), (0.0, 0.0));
        assert_eq!(s[s.len() - 1], 0.0);
        assert!((s[2 * 1920] - 0.5).abs() < 1e-3, "half way into the fade");
        assert_eq!(s[2 * 24_000], 1.0);
    }

    #[test]
    fn the_loop_second_comes_from_the_clock() {
        assert_eq!(loop_second(9.0, 10.0, 8.0), None);
        assert_eq!(loop_second(10.0, 10.0, 8.0), Some(0.0));
        assert_eq!(loop_second(19.5, 10.0, 8.0), Some(1.5));
    }

    #[test]
    fn a_listener_answers_until_it_is_taken_away() {
        assert!(heard().is_none());
        let waves = Rc::new(Waves::new(1.0));
        listen(Some(Rc::new(move || {
            Some(Heard {
                scene: "mix",
                at: 0.25,
                levels: Levels { volume: 1.0, voice: 1.0 },
                waves: waves.clone(),
            })
        })));
        assert_eq!(heard().map(|h| h.at), Some(0.25));
        listen(None);
        assert!(heard().is_none());
    }
}
