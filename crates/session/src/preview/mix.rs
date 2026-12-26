//! A chooser's or a dial's sound preview as both shells play it (round
//! PX-B, `ddi_ui::state::sound_preview`): a scene's loop on the audio
//! clock, its music (the sample song's excerpt), the announcer's line on
//! the voice's bus and the game's own event sounds made in code
//! ([`crate::sounds`]), each loop scheduled [`AHEAD`] of its start (after
//! a stall, those already over passed over, the one playing joined
//! part-way); the master following the game's Volume as a dial moves, the
//! voices their share.
//!
//! What is heard ([`Mix::heard`]) is the loop's second at the clock's now
//! less the output's latency, and the waves of the very samples handed to
//! the mixer. What the mixer was given is written down, in order
//! ([`Mix::given`]): nobody can listen in a test, but that can be read
//! (desktop's tests, the web's `__DDI_DEBUG.options.preview`).
//!
//! The music is the loop's excerpt as both shells hand it over: cut to
//! the loop and faded at its ends in its samples, once
//! ([`sound_preview::fade_ends`]); each loop plays it from its start (a
//! loop joined part-way from where it is) to its end at full gain, no
//! ramp of its gain anywhere.
//!
//! Each shell keeps what is its own ([`Backend`]): where the music and
//! the line come from (desktop's decoder and thread, the web's decode on
//! the press's context) and how its excerpt is cut and faded, the clock
//! it schedules by, and how it stops.

use std::borrow::Cow;
use std::rc::Rc;

use ddi_platform::{AudioBackend, SoundId};
use ddi_ui::state::sound_preview::{self, Heard, Levels, Part, Scene, Track, Waves};

/// How far ahead a loop is scheduled (seconds).
pub const AHEAD: f64 = 1.0;

/// How many of the record's last lines are kept, and of its errors
/// (round R4: they grew for as long as Settings stayed open on a
/// preview): far more than a test reads.
pub const KEPT: usize = 256;

/// `lines` to its last [`KEPT`].
pub fn keep_last(lines: &mut Vec<String>) {
    if lines.len() > KEPT {
        lines.drain(..lines.len() - KEPT);
    }
}

/// What a shell's audio does for a preview beyond [`AudioBackend`].
pub trait Backend: AudioBackend<Error = String> {
    /// The clock the loops are scheduled by (context seconds).
    fn clock(&self) -> f64;
    /// The master volume moved smoothly to `volume`, the voice's bus with
    /// it.
    fn set_master(&mut self, volume: f32);
    /// How long `buffer` plays as the preview counts it (its cues' ends,
    /// the record's lengths).
    fn length(&self, buffer: &Self::Buffer) -> f64;
    /// `buffer`'s samples interleaved, its channels and its rate (the
    /// waves').
    fn samples<'a>(&self, buffer: &'a Self::Buffer) -> (Cow<'a, [f32]>, usize, f64);
}

/// A scene's loop being played on a shell's audio `A`.
pub struct Mix<A: Backend> {
    pub scene: Scene,
    levels: Levels,
    music: Option<A::Buffer>,
    line: Option<A::Buffer>,
    clap: Option<A::Buffer>,
    mine: Option<A::Buffer>,
    /// Clock time of the first loop's second 0, once it starts.
    start: Option<f64>,
    /// Loops scheduled.
    loops: u64,
    /// What was scheduled and is not over (its id, its end, on the
    /// voice's bus), as of the last scheduling.
    playing: Vec<(SoundId, f64, bool)>,
    waves: Option<Rc<Waves>>,
    /// What the mixer was given, in order: its last [`KEPT`] lines.
    pub given: Vec<String>,
    /// Its last [`KEPT`] errors.
    pub errors: Vec<String>,
}

/// The sound of `part` among the line, the clap and the mine sound.
fn part_of<'a, B>(
    line: &'a Option<B>,
    clap: &'a Option<B>,
    mine: &'a Option<B>,
    part: Part,
) -> Option<&'a B> {
    match part {
        Part::Line => line.as_ref(),
        Part::Clap => clap.as_ref(),
        Part::Mine => mine.as_ref(),
    }
}

impl<A: Backend> Mix<A> {
    /// `scene` at `levels` on `audio`: the event sounds its cues play
    /// made now, the music and the line to come ([`Mix::music_in`],
    /// [`Mix::line_in`]).
    pub fn new(audio: &A, scene: Scene, levels: Levels) -> Mix<A> {
        let rate = audio.sample_rate();
        let wants = |p: Part| scene.cues.iter().any(|c| c.part == p);
        let make = |on: bool, f: fn(f32) -> Vec<f32>| {
            on.then(|| audio.buffer_from_pcm(vec![f(rate as f32)], rate).ok())
                .flatten()
        };
        let clap = make(wants(Part::Clap), crate::sounds::clap);
        let mine = make(wants(Part::Mine), crate::sounds::mine);
        let mut given = vec![format!("{} master {:.3}", scene.name, levels.volume)];
        if clap.is_some() {
            given.push("made clap".into());
        }
        if mine.is_some() {
            given.push("made mine".into());
        }
        Mix {
            scene,
            levels,
            music: None,
            line: None,
            clap,
            mine,
            start: None,
            loops: 0,
            playing: Vec::new(),
            waves: None,
            given,
            errors: Vec::new(),
        }
    }

    /// A line of its record, the oldest let go past [`KEPT`].
    fn note(&mut self, line: String) {
        self.given.push(line);
        keep_last(&mut self.given);
    }

    /// An error of the mixer's, the oldest let go past [`KEPT`].
    fn failed(&mut self, error: String) {
        self.errors.push(error);
        keep_last(&mut self.errors);
    }

    /// Whether a cue of the scene plays `part`.
    pub fn wants(&self, part: Part) -> bool {
        self.scene.cues.iter().any(|c| c.part == part)
    }

    /// The music handed over: the loop's excerpt, cut and faded.
    pub fn music(&self) -> Option<&A::Buffer> {
        self.music.as_ref()
    }

    /// The music is in (the loop's excerpt, cut to it and faded at its
    /// ends: [`sound_preview::fade_ends`]), or not to be had.
    pub fn music_in(&mut self, music: Result<A::Buffer, String>) {
        match music {
            Ok(b) => self.music = Some(b),
            Err(e) => self.errors.push(format!("music: {e}")),
        }
    }

    /// The line is in, or not to be had.
    pub fn line_in(&mut self, line: Result<A::Buffer, String>) {
        match line {
            Ok(b) => self.line = Some(b),
            Err(e) => self.errors.push(format!("line: {e}")),
        }
    }

    pub fn levels(&self) -> Levels {
        self.levels
    }

    /// Whether its first loop's start is set.
    pub fn started(&self) -> bool {
        self.start.is_some()
    }

    /// Its first loop starts [`crate::preview::LEAD`] after clock time
    /// `now` (once).
    pub fn start_at(&mut self, now: f64) {
        self.start.get_or_insert(now + super::LEAD);
    }

    /// What it scheduled is gone (the shell's output was opened again):
    /// it starts again from its first loop as its start is next set.
    pub fn start_over(&mut self) {
        self.start = None;
        self.loops = 0;
        self.playing.clear();
    }

    /// The waves of what each loop plays, from the sounds' own samples,
    /// and its sounds kept for their outlines, heard or not (round PX-F).
    pub fn make_waves(&mut self, audio: &A) {
        let mut w = Waves::new(self.scene.length);
        if let Some(m) = &self.music {
            let (s, c, r) = audio.samples(m);
            w.add(Track::Music, 0.0, &s, c, r, 1.0);
        }
        for (at, part) in self.plays(audio) {
            if let Some(b) = part_of(&self.line, &self.clap, &self.mine, part) {
                let (s, c, r) = audio.samples(b);
                let track = if part == Part::Line {
                    Track::Voice
                } else {
                    Track::Events
                };
                w.add(track, at, &s, c, r, 1.0);
            }
        }
        let w = Rc::new(w);
        sound_preview::made(&self.scene, &w);
        self.waves = Some(w);
    }

    /// Each cue of the loop as it plays ([`sound_preview::plays`]).
    fn plays(&self, audio: &A) -> Vec<(f64, Part)> {
        sound_preview::plays(&self.scene, |p| {
            part_of(&self.line, &self.clap, &self.mine, p).map(|b| audio.length(b))
        })
    }

    /// Each loop starting within [`AHEAD`] of clock time `now` scheduled
    /// (none before its start is set).
    pub fn schedule(&mut self, audio: &mut A, now: f64) {
        let Some(start) = self.start else {
            return;
        };
        let length = self.scene.length;
        // A loop of no length (or not a number) is never scheduled: the
        // loop below would never end (round R4).
        if length.is_nan() || length <= 0.0 {
            return;
        }
        self.playing.retain(|&(_, end, _)| end > now);
        // After a stall (a frame long late, a tab in the background), the
        // loops already over passed over.
        self.loops = sound_preview::first_due(start, length, self.loops, now);
        while start + self.loops as f64 * length - now < AHEAD {
            let k = self.loops;
            let t0 = start + k as f64 * length;
            self.play_loop(audio, k, t0, now);
            self.loops += 1;
        }
    }

    /// Loop `k` from clock time `t0`, at `now`: a loop joined part-way
    /// after a stall ([`sound_preview::joined`]) has its music from where
    /// it is (while any of it is left) and none of its cues already due.
    fn play_loop(&mut self, audio: &mut A, k: u64, t0: f64, now: f64) {
        let length = self.scene.length;
        if let Some(music) = &self.music {
            let (from, into) = sound_preview::joined(t0, now);
            // The excerpt to its end, the loop's at most.
            let plays = audio.length(music).min(length);
            if into < plays {
                let seconds = plays - into;
                match audio.play(music, from, into, 1.0) {
                    Ok(id) => {
                        self.playing.push((id, from + seconds, false));
                        let part_way = if into > 0.0 {
                            format!(" from {into:.3}")
                        } else {
                            String::new()
                        };
                        self.note(format!(
                            "loop {k} music at {from:.3}{part_way} for {seconds:.3} gain 1.000"
                        ));
                    }
                    Err(e) => self.failed(e),
                }
            }
        }
        for (at, part) in self.plays(audio) {
            let Some(b) = part_of(&self.line, &self.clap, &self.mine, part) else {
                continue;
            };
            let when = t0 + at;
            if when < now {
                continue;
            }
            let seconds = audio.length(b);
            let voice = part == Part::Line;
            let played = if voice {
                audio.play_voice(b, when, self.levels.voice)
            } else {
                audio.play(b, when, 0.0, 1.0)
            };
            match played {
                Ok(id) => {
                    self.playing.push((id, when + seconds, voice));
                    let what = match part {
                        Part::Line => "line",
                        Part::Clap => "clap",
                        Part::Mine => "mine",
                    };
                    let gain = if voice { self.levels.voice } else { 1.0 };
                    self.note(format!(
                        "loop {k} {what} at {when:.3} (+{at:.3}) for {seconds:.3} gain {gain:.3}{}",
                        if voice { " on the voice's bus" } else { "" }
                    ));
                }
                Err(e) => self.failed(e),
            }
        }
    }

    /// The levels from now: the master's, the voices' share (each voice
    /// its last scheduling kept).
    pub fn set_levels(&mut self, audio: &mut A, levels: Levels) {
        if levels.volume != self.levels.volume {
            audio.set_master(levels.volume);
            self.note(format!("master {:.3}", levels.volume));
        }
        if levels.voice != self.levels.voice {
            for &(id, _, voice) in &self.playing {
                if voice {
                    audio.set_volume(id, levels.voice, 0.03);
                }
            }
            self.note(format!("voice {:.3}", levels.voice));
        }
        self.levels = levels;
    }

    /// What is heard of it now: the loop's second at the clock's now less
    /// the output's latency; `None` until it plays.
    pub fn heard(&self, audio: &A) -> Option<Heard> {
        let start = self.start?;
        let now = audio.now();
        let at = sound_preview::loop_second(
            now.context_time - now.output_latency,
            start,
            self.scene.length,
        )?;
        Some(Heard {
            scene: self.scene.name,
            at,
            levels: self.levels,
            waves: self.waves.clone()?,
        })
    }

    /// Its record: what the mixer was given, then the errors.
    pub fn record(&self) -> impl Iterator<Item = String> + '_ {
        self.given
            .iter()
            .cloned()
            .chain(self.errors.iter().map(|e| format!("error {e}")))
    }

    /// It stops: `each` sound it scheduled that is not over handed to the
    /// shell to stop.
    pub fn stop(&mut self, mut each: impl FnMut(SoundId)) {
        for &(id, _, _) in &self.playing {
            each(id);
        }
        self.playing.clear();
        self.note("stopped".into());
    }
}

#[cfg(test)]
mod tests;
