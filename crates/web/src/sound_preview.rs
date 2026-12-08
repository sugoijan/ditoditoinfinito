//! A chooser's or a dial's sound preview on the web (round PX-B,
//! `ddi_ui::state::sound_preview`): a scene's loop on an audio context of
//! its own, made (and resumed) inside the press that opened the dial, with
//! no `await` before it (Safari starts sound only there). Then, off the
//! press: the sample song's excerpt read and decoded on that context, cut
//! to the loop and faded at its ends; a line of the chosen announcer read
//! and decoded; the game's event sounds made in code
//! (`ddi_session::sounds`). Once all are in, each loop is scheduled a
//! second ahead of its start on the context's clock, from a timer.
//!
//! What is heard ([`heard`]) is the loop's second at the clock's now less
//! the output's latency, while the context runs (a browser that refused
//! the sound leaves it suspended: nothing is heard, the picture rests,
//! though its sounds are decoded and their outlines kept all the same,
//! `sound_preview::made`), and
//! the waves of the very buffers handed to the graph. What the graph was
//! given is written down ([`debug`], `__DDI_DEBUG.options.preview`).

use std::cell::RefCell;
use std::rc::Rc;

use ddi_platform::AudioBackend;
use ddi_ui::state::sound_preview::{self, Heard, Levels, Part, Scene, Track, Waves};
use gloo::timers::callback::Interval;
use web_sys::AudioBuffer;

use crate::songs::ManifestEntry;
use crate::web::audio::WebAudio;

/// How far ahead a loop is scheduled (seconds).
const AHEAD: f64 = 1.0;

/// The preview playing.
struct Mix {
    /// Which start this is (a decode finishing for an earlier one is
    /// dropped).
    generation: u64,
    audio: WebAudio,
    scene: Scene,
    levels: Levels,
    music: Option<AudioBuffer>,
    line: Option<AudioBuffer>,
    clap: Option<AudioBuffer>,
    mine: Option<AudioBuffer>,
    /// The context time of the first loop's second 0, once all is in.
    start: Option<f64>,
    loops: u64,
    /// The voice's sounds scheduled (their ids and ends), for its share.
    voices: Vec<(ddi_platform::SoundId, f64)>,
    waves: Option<Rc<Waves>>,
    given: Vec<String>,
    errors: Vec<String>,
    _timer: Option<Interval>,
}

thread_local! {
    static MIX: RefCell<Option<Mix>> = const { RefCell::new(None) };
    static GENERATION: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// The last preview's record, kept once it stops (for the debug state).
    static LAST: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Plays `scene` at `levels`, its music `song`'s excerpt, its lines the
/// announcer `announcer`'s; call it inside the press (the context is made
/// and resumed here). Whether it is on its way.
pub(crate) fn start(scene: Scene, levels: Levels, song: Option<ManifestEntry>, announcer: Option<String>) -> bool {
    stop();
    let audio = match WebAudio::new() {
        Ok(a) => a,
        Err(e) => {
            web_sys::console::warn_1(&format!("sound preview: {e}").into());
            return false;
        }
    };
    audio.resume_now();
    audio.set_master_volume(levels.volume);
    let generation = GENERATION.with(|g| {
        g.set(g.get() + 1);
        g.get()
    });
    let rate = audio.sample_rate();
    let wants = |p: Part| scene.cues.iter().any(|c| c.part == p);
    let make = |on: bool, f: fn(f32) -> Vec<f32>| {
        on.then(|| audio.buffer_from_pcm(vec![f(rate as f32)], rate).ok())
            .flatten()
    };
    let clap = make(wants(Part::Clap), ddi_session::sounds::clap);
    let mine = make(wants(Part::Mine), ddi_session::sounds::mine);
    let decoder = audio.decoder();
    let mut given = vec![format!("{} master {:.3}", scene.name, levels.volume)];
    if clap.is_some() {
        given.push("made clap".into());
    }
    if mine.is_some() {
        given.push("made mine".into());
    }
    let (length, music_on, line_on) = (scene.length, scene.music, wants(Part::Line));
    let music_from = scene.music_from;
    // Its line resolved with the scene's own choices where it has them
    // (an announcer's parameter's tile, round LR).
    let voice = scene.voice.clone();
    MIX.with_borrow_mut(|m| {
        *m = Some(Mix {
            generation,
            audio,
            scene,
            levels,
            music: None,
            line: None,
            clap,
            mine,
            start: None,
            loops: 0,
            voices: Vec::new(),
            waves: None,
            given,
            errors: Vec::new(),
            _timer: None,
        })
    });
    wasm_bindgen_futures::spawn_local(async move {
        let music = async {
            let entry = song.ok_or("no song")?;
            let (mut from, _, _) = ddi_shell::stills::excerpt_of(&entry);
            if entry.preview.is_some() {
                from = 0.0;
            }
            // From where the scene puts its beats (round PX-D).
            let from = (from + music_from).max(0.0);
            let bytes = crate::songs::load_preview_music(&entry).await?;
            // Decoded whether or not the context runs (round PX-F: where
            // the browser refused the sound, its waves are still made, for
            // the spectra's outline; a suspended context decodes).
            let target = ddi_session::music_target_of(&entry);
            let buffer = decoder.decode(&bytes, target).await?;
            Ok::<_, String>((buffer, from))
        };
        let music = if music_on { Some(music.await) } else { None };
        let line = match announcer.filter(|_| line_on) {
            Some(key) => Some(
                async {
                    let (_, bytes) = crate::announcers::sample_line(&key, voice.as_ref()).await?;
                    decoder.decode(&bytes, Default::default()).await
                }
                .await,
            ),
            None => None,
        };
        MIX.with_borrow_mut(|m| {
            let Some(m) = m.as_mut().filter(|m| m.generation == generation) else {
                return;
            };
            match music {
                Some(Ok((buffer, from))) => match excerpt(&m.audio, &buffer, from, length) {
                    Ok(b) => m.music = Some(b),
                    Err(e) => m.errors.push(format!("music: {e}")),
                },
                Some(Err(e)) => m.errors.push(format!("music: {e}")),
                None => {}
            }
            match line {
                Some(Ok(b)) => m.line = Some(b),
                Some(Err(e)) => m.errors.push(format!("line: {e}")),
                None => {}
            }
            m.begin();
        });
        // Its loops scheduled from a timer while it plays.
        let timer = Interval::new(100, move || {
            MIX.with_borrow_mut(|m| {
                if let Some(m) = m.as_mut().filter(|m| m.generation == generation) {
                    m.schedule_ahead();
                }
            });
        });
        MIX.with_borrow_mut(|m| {
            if let Some(m) = m.as_mut().filter(|m| m.generation == generation) {
                m._timer = Some(timer);
            }
        });
    });
    true
}

/// `length` seconds of `buffer` from `from`, faded at its ends, as a
/// buffer of its own on `audio`.
fn excerpt(audio: &WebAudio, buffer: &AudioBuffer, from: f64, length: f64) -> Result<AudioBuffer, String> {
    let rate = f64::from(buffer.sample_rate());
    let total = buffer.length() as usize;
    // An MP3's lead: its audio later than its samples.
    let first = (((from + crate::web::audio::lead(buffer)) * rate).max(0.0) as usize).min(total);
    let frames = ((length * rate) as usize).min(total - first);
    let channels = (buffer.number_of_channels() as usize).max(1);
    let mut planar = vec![vec![0.0f32; frames]; channels];
    for (c, data) in planar.iter_mut().enumerate() {
        buffer
            .copy_from_channel_with_start_in_channel(data, c as i32, first as u32)
            .map_err(|_| "copyFromChannel".to_string())?;
        sound_preview::fade_ends(data, 1, rate);
    }
    audio.buffer_from_pcm(planar, rate)
}

/// A buffer's samples interleaved, for the waves.
fn interleaved(b: &AudioBuffer) -> (Vec<f32>, usize, f64) {
    let channels = (b.number_of_channels() as usize).max(1);
    let frames = b.length() as usize;
    let mut out = vec![0.0f32; frames * channels];
    let mut data = vec![0.0f32; frames];
    for c in 0..channels {
        if b.copy_from_channel(&mut data, c as i32).is_ok() {
            for (i, v) in data.iter().enumerate() {
                out[i * channels + c] = *v;
            }
        }
    }
    (out, channels, f64::from(b.sample_rate()))
}

impl Mix {
    fn buffer_of(&self, part: Part) -> Option<&AudioBuffer> {
        match part {
            Part::Line => self.line.as_ref(),
            Part::Clap => self.clap.as_ref(),
            Part::Mine => self.mine.as_ref(),
        }
    }

    fn plays(&self) -> Vec<(f64, Part)> {
        sound_preview::plays(&self.scene, |p| self.buffer_of(p).map(AudioBuffer::duration))
    }

    /// Everything in: its waves made, its first loops scheduled.
    fn begin(&mut self) {
        let mut w = Waves::new(self.scene.length);
        if let Some(m) = &self.music {
            let (s, c, r) = interleaved(m);
            w.add(Track::Music, 0.0, &s, c, r, 1.0);
        }
        for (at, part) in self.plays() {
            if let Some(b) = self.buffer_of(part) {
                let (s, c, r) = interleaved(b);
                let track = if part == Part::Line { Track::Voice } else { Track::Events };
                w.add(track, at, &s, c, r, 1.0);
            }
        }
        let w = Rc::new(w);
        // Its sounds' outlines kept, heard or not (round PX-F).
        sound_preview::made(&self.scene, &w);
        self.waves = Some(w);
        self.start = Some(self.audio.context().current_time() + ddi_session::preview::LEAD);
        self.schedule_ahead();
    }

    /// Each loop starting within [`AHEAD`] scheduled.
    fn schedule_ahead(&mut self) {
        let Some(start) = self.start else { return };
        let now = self.audio.context().current_time();
        let length = self.scene.length;
        self.voices.retain(|&(_, end)| end > now);
        // After a stall (a tab in the background, a long frame), the
        // loops already over passed over, the one playing joined part-way
        // with none of its cues already due.
        self.loops = sound_preview::first_due(start, length, self.loops, now);
        while start + self.loops as f64 * length - now < AHEAD {
            let k = self.loops;
            let t0 = start + k as f64 * length;
            if let Some(m) = self.music.clone() {
                let (from, into) = sound_preview::joined(t0, now);
                if into < m.duration().min(length) {
                    match self.audio.play(&m, from, into, 1.0) {
                        Ok(_) => {
                            let part_way = if into > 0.0 { format!(" from {into:.3}") } else { String::new() };
                            self.given.push(format!(
                                "loop {k} music at {from:.3}{part_way} for {:.3} gain 1.000",
                                m.duration() - into
                            ))
                        }
                        Err(e) => self.errors.push(e),
                    }
                }
            }
            for (at, part) in self.plays() {
                let Some(b) = self.buffer_of(part).cloned() else { continue };
                let when = t0 + at;
                if when < now {
                    continue;
                }
                let (r, what, gain) = match part {
                    Part::Line => (self.audio.play_voice(&b, when, self.levels.voice), "line", self.levels.voice),
                    Part::Clap => (self.audio.play(&b, when, 0.0, 1.0), "clap", 1.0),
                    Part::Mine => (self.audio.play(&b, when, 0.0, 1.0), "mine", 1.0),
                };
                match r {
                    Ok(id) => {
                        if part == Part::Line {
                            self.voices.push((id, when + b.duration()));
                        }
                        self.given.push(format!(
                            "loop {k} {what} at {when:.3} (+{at:.3}) for {:.3} gain {gain:.3}{}",
                            b.duration(),
                            if part == Part::Line { " on the voice's bus" } else { "" }
                        ));
                    }
                    Err(e) => self.errors.push(e),
                }
            }
            self.loops += 1;
        }
    }

    fn set_levels(&mut self, levels: Levels) {
        if levels.volume != self.levels.volume {
            self.audio.set_master_volume(levels.volume);
            self.given.push(format!("master {:.3}", levels.volume));
        }
        if levels.voice != self.levels.voice {
            for &(id, _) in &self.voices {
                self.audio.set_volume(id, levels.voice, 0.03);
            }
            self.given.push(format!("voice {:.3}", levels.voice));
        }
        self.levels = levels;
    }
}

/// The preview playing follows `levels`.
pub(crate) fn set_levels(levels: Levels) {
    MIX.with_borrow_mut(|m| {
        if let Some(m) = m.as_mut() {
            m.set_levels(levels);
        }
    });
}

/// Stops the preview playing (its context closed).
pub(crate) fn stop() {
    if let Some(mut m) = MIX.with_borrow_mut(Option::take) {
        m.given.push("stopped".into());
        let mut kept = std::mem::take(&mut m.given);
        kept.extend(m.errors.iter().map(|e| format!("error {e}")));
        LAST.with_borrow_mut(|l| *l = kept);
    }
}

/// What is heard of the preview playing: `None` until it plays, and
/// while its context does not run (the browser refused it).
pub(crate) fn heard() -> Option<Heard> {
    MIX.with_borrow(|m| {
        let m = m.as_ref()?;
        let start = m.start?;
        if !m.audio.running() {
            return None;
        }
        let now = m.audio.now();
        let at = sound_preview::loop_second(now.context_time - now.output_latency, start, m.scene.length)?;
        Some(Heard {
            scene: m.scene.name,
            at,
            levels: m.levels,
            waves: m.waves.clone()?,
        })
    })
}

/// For `__DDI_DEBUG.options.preview`: the scene playing, its context's
/// state, what the graph was given (the last preview's once it stopped)
/// and what is heard.
pub(crate) fn debug() -> serde_json::Value {
    MIX.with_borrow(|m| match m {
        Some(m) => serde_json::json!({
            "scene": m.scene.name,
            "context": format!("{:?}", m.audio.context().state()),
            "levels": [m.levels.volume, m.levels.voice],
            "started": m.start.is_some(),
            "given": m.given,
            "errors": m.errors,
            // The scene's own cues and where its music starts (round
            // PX-D: the walks compare them with what the graph was given).
            "cues": m.scene.cues.iter().map(|c| serde_json::json!([c.at, format!("{:?}", c.part)])).collect::<Vec<_>>(),
            "musicFrom": m.scene.music_from,
        }),
        None => serde_json::json!({
            "scene": null,
            "given": LAST.with_borrow(Clone::clone),
        }),
    })
    .as_object()
    .cloned()
    .map(|mut o| {
        if let Some(h) = heard() {
            o.insert("heard".into(), serde_json::json!({ "at": h.at, "volume": h.levels.volume, "voice": h.levels.voice }));
        }
        serde_json::Value::Object(o)
    })
    .unwrap_or_default()
}
