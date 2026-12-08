//! A chooser's or a dial's sound preview on the web (round PX-B,
//! `ddi_ui::state::sound_preview`): a scene's loop on an audio context of
//! its own, made (and resumed) inside the press that opened the dial, with
//! no `await` before it (Safari starts sound only there), played through
//! the mix both shells share (`ddi_session::preview::mix`). Then, off the
//! press: the sample song's excerpt read and decoded on that context, cut
//! to the loop and faded at its ends; a line of the chosen announcer read
//! and decoded; the game's event sounds made in code. Once all are in,
//! each loop is scheduled a second ahead of its start on the context's
//! clock, from a timer.
//!
//! What is heard ([`heard`]) is the loop's second at the clock's now less
//! the output's latency, while the context runs (a browser that refused
//! the sound leaves it suspended: nothing is heard, the picture rests,
//! though its sounds are decoded and their outlines kept all the same,
//! `sound_preview::made`), and
//! the waves of the very buffers handed to the graph. What the graph was
//! given is written down ([`debug`], `__DDI_DEBUG.options.preview`).

use std::borrow::Cow;
use std::cell::RefCell;

use ddi_platform::AudioBackend;
use ddi_session::preview::mix::{self, Backend, Mix};
use ddi_ui::state::sound_preview::{self, Heard, Levels, Part, Scene};
use gloo::timers::callback::Interval;
use web_sys::AudioBuffer;

use crate::songs::ManifestEntry;
use crate::web::audio::WebAudio;

impl Backend for WebAudio {
    fn clock(&self) -> f64 {
        self.context().current_time()
    }

    fn set_master(&mut self, volume: f32) {
        self.set_master_volume(volume);
    }

    /// The buffer's own length (an MP3's lead not counted).
    fn length(&self, buffer: &AudioBuffer) -> f64 {
        buffer.duration()
    }

    fn samples<'a>(&self, buffer: &'a AudioBuffer) -> (Cow<'a, [f32]>, usize, f64) {
        let (s, c, r) = interleaved(buffer);
        (Cow::Owned(s), c, r)
    }

    /// The excerpt as it is (faded at its ends already), from `into`, while
    /// any of it is left.
    fn play_music(&mut self, music: &AudioBuffer, at: f64, into: f64, _due: f64, length: f64) -> Option<Result<mix::Music, String>> {
        let seconds = music.duration() - into;
        (into < music.duration().min(length)).then(|| {
            self.play(music, at, into, 1.0).map(|id| mix::Music {
                id,
                end: at + seconds,
                seconds,
            })
        })
    }
}

/// The preview playing.
struct Preview {
    /// Which start this is (a decode finishing for an earlier one is
    /// dropped).
    generation: u64,
    audio: WebAudio,
    mix: Mix<WebAudio>,
    _timer: Option<Interval>,
}

/// The previews' sounds decoded this session (round S5C): the same bytes
/// decode to the same samples, so a dial or a tile opened again starts
/// as soon as its files are read. At most [`KEPT_EXCERPTS`] excerpts and
/// [`KEPT_LINES`] lines, the oldest let go first; each kept by its file's
/// bytes' fingerprint and length and how it was cut and decoded.
type ExcerptKey = (u64, usize, u64, u64, u64, ddi_platform::mp3::Target);
type LineKey = (u64, usize, u64);

/// The excerpts kept: a session sees a sample song or two.
const KEPT_EXCERPTS: usize = 2;
/// The lines kept: an announcer's parameter's tiles, a few lines each.
const KEPT_LINES: usize = 16;

fn keep_at_most<K, V>(list: &mut Vec<(K, V)>, key: K, value: V, most: usize) {
    if list.len() >= most {
        list.remove(0);
    }
    list.push((key, value));
}

/// A file's bytes' fingerprint (FNV-1a), with their length its key.
fn fingerprint(bytes: &[u8]) -> (u64, usize) {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    }
    (h, bytes.len())
}

thread_local! {
    static MIX: RefCell<Option<Preview>> = const { RefCell::new(None) };
    static EXCERPTS: RefCell<Vec<(ExcerptKey, AudioBuffer)>> = const { RefCell::new(Vec::new()) };
    static LINES: RefCell<Vec<(LineKey, AudioBuffer)>> = const { RefCell::new(Vec::new()) };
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
    let mix = Mix::new(&audio, scene, levels);
    let decoder = audio.decoder();
    let rate = audio.sample_rate().to_bits();
    let (length, music_on, line_on) = (mix.scene.length, mix.scene.music, mix.wants(Part::Line));
    let music_from = mix.scene.music_from;
    // Its line resolved with the scene's own choices where it has them
    // (an announcer's parameter's tile, round LR).
    let voice = mix.scene.voice.clone();
    MIX.with_borrow_mut(|m| {
        *m = Some(Preview {
            generation,
            audio,
            mix,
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
            let target = ddi_session::music_target_of(&entry);
            let (print, len) = fingerprint(&bytes);
            let key = (print, len, from.to_bits(), length.to_bits(), rate, target);
            if let Some(kept) =
                EXCERPTS.with_borrow(|k| k.iter().find(|(k, _)| *k == key).map(|(_, b)| b.clone()))
            {
                return Ok(Music::Kept(kept));
            }
            // Decoded whether or not the context runs (round PX-F: where
            // the browser refused the sound, its waves are still made, for
            // the spectra's outline; a suspended context decodes).
            let buffer = decoder.decode(&bytes, target).await?;
            Ok::<_, String>(Music::Decoded(buffer, from, key))
        };
        let music = if music_on { Some(music.await) } else { None };
        let line = match announcer.filter(|_| line_on) {
            Some(key) => Some(
                async {
                    let (_, bytes) = crate::announcers::sample_line(&key, voice.as_ref()).await?;
                    let (print, len) = fingerprint(&bytes);
                    let key = (print, len, rate);
                    if let Some(kept) = LINES
                        .with_borrow(|k| k.iter().find(|(k, _)| *k == key).map(|(_, b)| b.clone()))
                    {
                        return Ok(kept);
                    }
                    let buffer = decoder.decode(&bytes, Default::default()).await?;
                    LINES.with_borrow_mut(|k| keep_at_most(k, key, buffer.clone(), KEPT_LINES));
                    Ok(buffer)
                }
                .await,
            ),
            None => None,
        };
        MIX.with_borrow_mut(|m| {
            let Some(m) = m.as_mut().filter(|m| m.generation == generation) else {
                return;
            };
            if let Some(music) = music {
                let music = music.and_then(|music| match music {
                    Music::Kept(kept) => Ok(kept),
                    Music::Decoded(buffer, from, key) => {
                        let cut = excerpt(&m.audio, &buffer, from, length)?;
                        EXCERPTS
                            .with_borrow_mut(|k| keep_at_most(k, key, cut.clone(), KEPT_EXCERPTS));
                        Ok(cut)
                    }
                });
                m.mix.music_in(music);
            }
            if let Some(line) = line {
                m.mix.line_in(line);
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

/// The sample song's music for a preview: its excerpt kept from before,
/// or the song decoded, where to cut it from and how it is kept.
enum Music {
    Kept(AudioBuffer),
    Decoded(AudioBuffer, f64, ExcerptKey),
}

/// `length` seconds of `buffer` from `from`, faded at its ends, as a
/// buffer of its own on `audio`.
fn excerpt(
    audio: &WebAudio,
    buffer: &AudioBuffer,
    from: f64,
    length: f64,
) -> Result<AudioBuffer, String> {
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

impl Preview {
    /// Everything in: its waves made, its first loops scheduled.
    fn begin(&mut self) {
        self.mix.make_waves(&self.audio);
        let now = self.audio.clock();
        self.mix.start_at(now);
        self.schedule_ahead();
    }

    /// Each loop starting within the mix's lead scheduled.
    fn schedule_ahead(&mut self) {
        let now = self.audio.clock();
        self.mix.schedule(&mut self.audio, now);
    }
}

/// The preview playing follows `levels`.
pub(crate) fn set_levels(levels: Levels) {
    MIX.with_borrow_mut(|m| {
        if let Some(m) = m.as_mut() {
            m.mix.set_levels(&mut m.audio, levels);
        }
    });
}

/// Stops the preview playing (its context closed).
pub(crate) fn stop() {
    if let Some(mut m) = MIX.with_borrow_mut(Option::take) {
        m.mix.stop(|_| {});
        let kept = m.mix.record().collect();
        LAST.with_borrow_mut(|l| *l = kept);
    }
}

/// What is heard of the preview playing: `None` until it plays, and
/// while its context does not run (the browser refused it).
pub(crate) fn heard() -> Option<Heard> {
    MIX.with_borrow(|m| {
        let m = m.as_ref()?;
        if !m.audio.running() {
            return None;
        }
        m.mix.heard(&m.audio)
    })
}

/// For `__DDI_DEBUG.options.preview`: the scene playing, its context's
/// state, what the graph was given (the last preview's once it stopped)
/// and what is heard.
pub(crate) fn debug() -> serde_json::Value {
    MIX.with_borrow(|m| match m {
        Some(m) => serde_json::json!({
            "scene": m.mix.scene.name,
            "context": format!("{:?}", m.audio.context().state()),
            "levels": [m.mix.levels().volume, m.mix.levels().voice],
            "started": m.mix.started(),
            "given": m.mix.given,
            "errors": m.mix.errors,
            // The scene's own cues and where its music starts (round
            // PX-D: the walks compare them with what the graph was given).
            "cues": m.mix.scene.cues.iter().map(|c| serde_json::json!([c.at, format!("{:?}", c.part)])).collect::<Vec<_>>(),
            "musicFrom": m.mix.scene.music_from,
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
