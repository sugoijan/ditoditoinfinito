//! A chooser's or a dial's sound preview on desktop (round PX-B,
//! `ddi_ui::state::sound_preview`): a scene's loop played on the audio
//! clock by [`super::Player`]: the bundled song's excerpt (decoded on the
//! decoder's thread from its preview's start, as long as the loop), the
//! chosen announcer's line on the voice's bus (read and decoded on a
//! thread), and the game's own event sounds made in code
//! (`ddi_session::sounds`), each loop scheduled a second ahead of its
//! start. The master follows the game's Volume as the dial moves, the
//! voices their share.
//!
//! What is heard ([`Mix::heard`]) is the loop's second at the clock's now
//! less the output's latency, and the waves of the very samples handed to
//! the mixer. What the mixer was given is written down, in order
//! ([`Mix::given`]): nobody can listen in a test, but that can be read.

use std::rc::Rc;
use std::sync::mpsc::{Receiver, TryRecvError};

use ddi_platform::{AudioBackend, SoundId};
use ddi_ui::state::sound_preview::{self, FADE, Heard, Levels, Part, Scene, Track, Waves};

use crate::audio::{Audio, Sound};

/// How far ahead a loop is scheduled (seconds).
const AHEAD: f64 = 1.0;

/// A part being made: waiting for it, made, or not to be had.
enum Making<T> {
    Waiting(T),
    Made(Sound),
    Without,
}

impl<T> Making<T> {
    fn sound(&self) -> Option<&Sound> {
        match self {
            Making::Made(s) => Some(s),
            _ => None,
        }
    }

    fn waiting(&self) -> bool {
        matches!(self, Making::Waiting(_))
    }
}

/// A scene's loop being played.
pub struct Mix {
    pub scene: Scene,
    levels: Levels,
    /// The music's decode on the decoder's thread, by its job's id.
    music: Making<u64>,
    line: Making<Receiver<Result<Sound, String>>>,
    clap: Option<Sound>,
    mine: Option<Sound>,
    /// Context time of the first loop's second 0, once everything is in.
    start: Option<f64>,
    /// Loops scheduled.
    loops: u64,
    /// What was scheduled and is not over (its id, its end, on the
    /// voice's bus).
    playing: Vec<(SoundId, f64, bool)>,
    waves: Option<Rc<Waves>>,
    /// What the mixer was given, in order.
    pub given: Vec<String>,
    pub errors: Vec<String>,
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
        let rate = audio.sample_rate();
        let wants = |p: Part| scene.cues.iter().any(|c| c.part == p);
        let make = |on: bool, f: fn(f32) -> Vec<f32>| {
            on.then(|| audio.buffer_from_pcm(vec![f(rate as f32)], rate).ok())
                .flatten()
        };
        let clap = make(wants(Part::Clap), ddi_session::sounds::clap);
        let mine = make(wants(Part::Mine), ddi_session::sounds::mine);
        audio.set_master_volume(levels.volume);
        let mut given = vec![format!("{} master {:.3}", scene.name, levels.volume)];
        if clap.is_some() {
            given.push("made clap".into());
        }
        if mine.is_some() {
            given.push("made mine".into());
        }
        Mix {
            music: match music {
                Some(job) if scene.music => Making::Waiting(job),
                _ => Making::Without,
            },
            line: match line {
                Some(rx) if wants(Part::Line) => Making::Waiting(rx),
                _ => Making::Without,
            },
            scene,
            levels,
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

    /// The decoder's job `id` is done: the music, if it is this one's.
    pub fn decoded(&mut self, id: u64, result: &Result<Sound, String>) -> bool {
        if !matches!(self.music, Making::Waiting(job) if job == id) {
            return false;
        }
        self.music = match result {
            Ok(s) => Making::Made(s.clone()),
            Err(e) => {
                self.errors.push(format!("music: {e}"));
                Making::Without
            }
        };
        true
    }

    /// Whether it waits for its music's decode.
    pub fn waiting(&self) -> bool {
        self.music.waiting() || self.line.waiting()
    }

    /// The levels from now: the master's, the voices' share.
    pub fn set_levels(&mut self, audio: &mut Audio, levels: Levels) {
        if levels.volume != self.levels.volume {
            audio.set_master_volume(levels.volume);
            self.given.push(format!("master {:.3}", levels.volume));
        }
        if levels.voice != self.levels.voice {
            let now = audio.context_time();
            for &(id, end, voice) in &self.playing {
                if voice && end > now {
                    audio.gain_to(id, levels.voice, 0.03);
                }
            }
            self.given.push(format!("voice {:.3}", levels.voice));
        }
        self.levels = levels;
    }

    /// Moves it on: the line's decode, the start once all is in, each
    /// loop scheduled [`AHEAD`] of its start.
    pub fn tick(&mut self, audio: &mut Audio) {
        if let Making::Waiting(rx) = &self.line {
            match rx.try_recv() {
                Ok(Ok(s)) => self.line = Making::Made(s),
                Ok(Err(e)) => {
                    self.errors.push(format!("line: {e}"));
                    self.line = Making::Without;
                }
                Err(TryRecvError::Disconnected) => self.line = Making::Without,
                Err(TryRecvError::Empty) => {}
            }
        }
        // Nothing scheduled into a device still being opened (round DS-A:
        // a dial opened under the loader's last moments): started once it
        // is in, at the level asked for.
        if self.waiting() || audio.pending() {
            return;
        }
        let now = audio.context_time();
        if self.start.is_none() {
            audio.set_master_volume(self.levels.volume);
        }
        let start = *self.start.get_or_insert(now + ddi_session::preview::LEAD);
        if self.waves.is_none() {
            let waves = Rc::new(self.make_waves());
            // Its sounds' outlines kept, heard or not (round PX-F).
            sound_preview::made(&self.scene, &waves);
            self.waves = Some(waves);
        }
        let length = self.scene.length;
        self.playing.retain(|&(_, end, _)| end > now);
        while start + self.loops as f64 * length - now < AHEAD {
            let t0 = start + self.loops as f64 * length;
            self.schedule(audio, self.loops, t0);
            self.loops += 1;
        }
    }

    /// The sound of `part`, where it has one.
    fn sound_of(&self, part: Part) -> Option<&Sound> {
        match part {
            Part::Line => self.line.sound(),
            Part::Clap => self.clap.as_ref(),
            Part::Mine => self.mine.as_ref(),
        }
    }

    /// Each cue of the loop as it plays ([`sound_preview::plays`]).
    fn plays(&self) -> Vec<(f64, Part, &Sound)> {
        sound_preview::plays(&self.scene, |p| self.sound_of(p).map(|s| s.duration()))
            .into_iter()
            .filter_map(|(at, part)| Some((at, part, self.sound_of(part)?)))
            .collect()
    }

    /// Loop `k` from context time `t0`.
    fn schedule(&mut self, audio: &mut Audio, k: u64, t0: f64) {
        let length = self.scene.length;
        if let Some(music) = self.music.sound().cloned() {
            let id = audio.play_sound(&music, t0, 0.0, 0.0);
            let end = t0 + length.min(music.duration());
            audio.gain_at(id, 0.0, t0);
            audio.gain_ramp(id, 1.0, t0 + FADE);
            audio.gain_at(id, 1.0, end - FADE);
            audio.gain_ramp(id, 0.0, end);
            audio.stop_at(id, Some(end));
            self.playing.push((id, end, false));
            self.given
                .push(format!("loop {k} music at {t0:.3} for {:.3} gain 1.000", end - t0));
        }
        let plays: Vec<(f64, Part, Sound)> = self.plays().into_iter().map(|(a, p, s)| (a, p, s.clone())).collect();
        for (at, part, sound) in plays {
            let when = t0 + at;
            let end = when + sound.duration();
            let (id, what, voice) = match part {
                Part::Line => (audio.play_voice_sound(&sound, when, self.levels.voice), "line", true),
                Part::Clap => (audio.play_sound(&sound, when, 0.0, 1.0), "clap", false),
                Part::Mine => (audio.play_sound(&sound, when, 0.0, 1.0), "mine", false),
            };
            self.playing.push((id, end, voice));
            let gain = if voice { self.levels.voice } else { 1.0 };
            self.given.push(format!(
                "loop {k} {what} at {when:.3} (+{at:.3}) for {:.3} gain {gain:.3}{}",
                sound.duration(),
                if voice { " on the voice's bus" } else { "" }
            ));
        }
    }

    /// The waves of what each loop plays, from the sounds' own samples.
    fn make_waves(&self) -> Waves {
        let mut w = Waves::new(self.scene.length);
        let add = |w: &mut Waves, track: Track, at: f64, s: &Sound| {
            w.add(track, at, &s.data, usize::from(s.channels), f64::from(s.rate), 1.0);
        };
        if let Some(m) = self.music.sound() {
            add(&mut w, Track::Music, 0.0, m);
        }
        for (at, part, s) in self.plays() {
            let track = if part == Part::Line { Track::Voice } else { Track::Events };
            add(&mut w, track, at, s);
        }
        w
    }

    /// What is heard of it now: the loop's second at the clock's now less
    /// the output's latency; `None` until it plays.
    pub fn heard(&self, audio: &Audio) -> Option<Heard> {
        let start = self.start?;
        let now = AudioBackend::now(audio);
        let at = sound_preview::loop_second(now.context_time - now.output_latency, start, self.scene.length)?;
        Some(Heard {
            scene: self.scene.name,
            at,
            levels: self.levels,
            waves: self.waves.clone()?,
        })
    }

    /// Everything it scheduled stopped (a 5 ms fade).
    pub fn stop(&mut self, audio: &mut Audio) {
        for &(id, _, _) in &self.playing {
            audio.stop_at(id, None);
        }
        self.playing.clear();
        self.given.push("stopped".into());
    }
}
