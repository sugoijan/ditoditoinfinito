//! Web Audio backend.
//!
//! `AudioContext.currentTime` is the master clock. `now()` pairs it with the
//! host clock through `getOutputTimestamp()` (sanity-checked, since Safari has
//! shipped a broken implementation) and reports `outputLatency` when the
//! browser exposes it. Neither has web-sys bindings: a clock reading is
//! one inline-JS call filling a `Float64Array`, as the pads' poll is, and
//! the other reads of `outputLatency` go through `js_sys::Reflect`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use ddi_platform::{AudioBackend, ClockSample, HostTime, SoundId};
use js_sys::{Float64Array, Reflect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AnalyserNode, AudioBuffer, AudioBufferSourceNode, AudioContext, AudioContextLatencyCategory,
    AudioContextOptions, AudioContextState, AudioScheduledSourceNode, BaseAudioContext, GainNode,
};

use super::clock::PerformanceClock;
use super::js_err;

/// Consecutive implausible `getOutputTimestamp()` readings before the
/// implementation is distrusted for the rest of the session. A single bad
/// reading (e.g. zeros right after `resume()`) must not disable it.
const MAX_BAD_TIMESTAMPS: u32 = 5;

/// Samples the output meter reads per frame.
const ANALYSER_SIZE: usize = 2048;

/// Floats [`read_audio_clock`] fills.
const CLOCK_LEN: u32 = 6;

#[wasm_bindgen(inline_js = r#"
// Fills `out` with one reading of the clock, so a tick makes one call into
// JS: [baseLatency, outputLatency, currentTime, performance.now(),
// contextTime, performanceTime]. The latencies are NaN
// where the browser has none; the last two where `stamped` is false, the
// context is not running or the browser has no getOutputTimestamp.
export function ddiReadAudioClock(ctx, out, stamped) {
    out[0] = ctx.baseLatency;
    out[1] = ctx.outputLatency;
    out[2] = ctx.currentTime;
    out[3] = performance.now();
    out[4] = NaN;
    out[5] = NaN;
    if (stamped && ctx.state === "running" && ctx.getOutputTimestamp) {
        try {
            const t = ctx.getOutputTimestamp();
            out[4] = t.contextTime;
            out[5] = t.performanceTime;
        } catch (e) {}
    }
}
"#)]
extern "C" {
    #[wasm_bindgen(js_name = ddiReadAudioClock)]
    fn read_audio_clock(ctx: &AudioContext, out: &Float64Array, stamped: bool);
}

/// A latency property's value in seconds, 0 when unsupported or
/// implausible (anything ≥ 1 s is treated as garbage).
fn plausible_latency(seconds: f64) -> f64 {
    if seconds.is_finite() && (0.0..1.0).contains(&seconds) {
        seconds
    } else {
        0.0
    }
}

struct Voice {
    source: AudioBufferSourceNode,
    gain: GainNode,
    /// Its own gain after `gain`, ramped by nothing but its end (a cut,
    /// [`AudioBackend::stop`], or a stop of everything,
    /// [`WebAudio::stop_all`]), and whether it was ramped.
    cut: GainNode,
    ended: Cell<bool>,
    /// `gain`'s last ramp, as scheduled: from (seconds, value) to
    /// (seconds, value). Its value now is worked out from it, never read
    /// back ([`Voice::gain_at`]).
    ramp: Cell<(f64, f32, f64, f32)>,
    bus: bool,
    /// `onended` handler; dropped with the voice so nothing leaks per sound.
    _on_ended: Closure<dyn FnMut()>,
}

/// How far ahead of the context's `currentTime` a volume ramp or a cut
/// begins: Firefox's `currentTime` now and then trails what it has
/// already rendered by two blocks (5.3 ms at 48 kHz), and a ramp begun in
/// the past starts partway down, a step (round S2a, measured in Chrome,
/// Firefox and WebKit).
const RAMP_LEAD: f64 = 0.01;

/// How long a sound stopped with everything takes to fade out (as
/// desktop's mixer does): stopped at once, a sound clicks.
const SILENCE_FADE: f64 = 0.005;

/// How long a dropped context stays open: its sounds' fades heard out.
const CLOSE_AFTER_MS: u32 = 40;

impl Voice {
    /// `gain`'s value at context time `t` along its last ramp.
    fn gain_at(&self, t: f64) -> f32 {
        let (a, va, b, vb) = self.ramp.get();
        if t >= b || b <= a {
            vb
        } else if t <= a {
            va
        } else {
            va + (vb - va) * ((t - a) / (b - a)) as f32
        }
    }

    /// `gain` ramped from its value at `at` to `volume` by `end`: what is
    /// scheduled after `at` cancelled, the ramp under way kept up to `at`
    /// (a ramp to its own value there), never a value read back, which
    /// Chrome and Firefox hold from the ramp's start until `at` once its
    /// end is cancelled, a step.
    fn ramp_gain(&self, at: f64, volume: f32, end: f64) {
        let gain = self.gain.gain();
        let from = self.gain_at(at);
        let _ = gain.cancel_scheduled_values(at);
        let _ = gain.linear_ramp_to_value_at_time(from, at);
        let _ = gain.linear_ramp_to_value_at_time(volume, end);
        self.ramp.set((at, from, end, volume));
    }

    /// Faded out from `at` to silence at `end`, and stopped there, once:
    /// `false` if it was already.
    fn end(&self, at: f64, end: f64) -> bool {
        if self.ended.replace(true) {
            return false;
        }
        let gain = self.cut.gain();
        let _ = gain.set_value_at_time(1.0, at);
        let _ = gain.linear_ramp_to_value_at_time(0.0, end);
        let scheduled: &AudioScheduledSourceNode = self.source.as_ref();
        let _ = scheduled.stop_with_when(end);
        true
    }
}

#[derive(Default)]
struct Voices {
    live: HashMap<SoundId, Voice>,
    /// Voices whose `onended` fired. The handler cannot drop its own closure
    /// while it runs, so they are parked here and freed on the next call.
    finished: Vec<Voice>,
}

pub(crate) struct WebAudio {
    ctx: AudioContext,
    master: GainNode,
    /// The voice's bus (the announcer's): beside the master, following
    /// its volume ([`Self::set_master_volume`]) but not its ramps
    /// ([`AudioBackend::master_ramp`]).
    bus: GainNode,
    analyser: AnalyserNode,
    voices: Rc<RefCell<Voices>>,
    next_id: SoundId,
    /// Consecutive implausible `getOutputTimestamp` readings; `None` once
    /// the implementation has been given up on.
    bad_timestamps: Cell<Option<u32>>,
    /// Where [`read_audio_clock`] leaves its reading.
    clock: Float64Array,
}

/// Starts `ctx` resuming without waiting, its promise's rejection caught
/// (Firefox rejects it with "Closed before resume completed" when the
/// context closes meanwhile: nothing to report).
fn resume_quietly(ctx: &AudioContext) {
    if let Ok(promise) = ctx.resume() {
        wasm_bindgen_futures::spawn_local(async move {
            let _ = JsFuture::from(promise).await;
        });
    }
}

impl WebAudio {
    /// Must be called from inside a user gesture so the context may start.
    pub(crate) fn new() -> Result<WebAudio, String> {
        let opts = AudioContextOptions::new();
        opts.set_latency_hint_audio_context_latency_category(
            AudioContextLatencyCategory::Interactive,
        );
        let ctx = AudioContext::new_with_context_options(&opts)
            .or_else(|_| AudioContext::new())
            .map_err(|e| js_err("creating AudioContext", e))?;
        // Kick off resuming while still inside the gesture; callers that need
        // the context running await `resume()` as well.
        resume_quietly(&ctx);
        let master = ctx
            .create_gain()
            .map_err(|e| js_err("creating master gain", e))?;
        // The analyser sits in the output path (Safari only processes
        // nodes that reach the destination) and feeds the debug overlay's
        // output meter.
        let analyser = ctx
            .create_analyser()
            .map_err(|e| js_err("creating analyser", e))?;
        analyser.set_fft_size(ANALYSER_SIZE as u32);
        let bus = ctx
            .create_gain()
            .map_err(|e| js_err("creating the voice's gain", e))?;
        master
            .connect_with_audio_node(&analyser)
            .and_then(|_| bus.connect_with_audio_node(&analyser))
            .and_then(|_| analyser.connect_with_audio_node(&ctx.destination()))
            .map_err(|e| js_err("connecting master gain", e))?;
        Ok(WebAudio {
            ctx,
            master,
            bus,
            analyser,
            voices: Rc::new(RefCell::new(Voices::default())),
            next_id: 1,
            bad_timestamps: Cell::new(Some(0)),
            clock: Float64Array::new_with_length(CLOCK_LEN),
        })
    }

    /// One line for the debug overlay: context state, sample rate, master
    /// gain and the peak output level right now, so "no sound" can be told
    /// apart into "the game outputs nothing" and "the output goes nowhere";
    /// then the play's `volume` (`ddi_ui::debug_overlay::audio_line`).
    pub(crate) fn status_line(&self, volume: f32) -> String {
        let mut samples = vec![0.0f32; ANALYSER_SIZE];
        self.analyser.get_float_time_domain_data(&mut samples);
        let peak = samples.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        ddi_ui::debug_overlay::audio_line(
            &format!("{:?}", self.ctx.state()),
            self.ctx.sample_rate(),
            self.master.gain().value(),
            (peak > 0.0).then(|| 20.0 * peak.log10()),
            volume,
        )
    }

    pub(crate) fn context(&self) -> &AudioContext {
        &self.ctx
    }

    /// Asks the context to start without waiting; call it inside the user
    /// gesture that created the context, then await [`Self::resume`].
    pub(crate) fn resume_now(&self) {
        resume_quietly(&self.ctx);
    }

    pub(crate) async fn resume(&self) {
        if !self.running()
            && let Ok(promise) = self.ctx.resume()
        {
            let _ = JsFuture::from(promise).await;
        }
    }

    /// Suspends the context (its output stops, its clock with it) without
    /// waiting; [`Self::resume_now`] starts it again.
    pub(crate) fn suspend_now(&self) {
        if let Ok(promise) = self.ctx.suspend() {
            wasm_bindgen_futures::spawn_local(async move {
                let _ = JsFuture::from(promise).await;
            });
        }
    }

    /// Whether the context is producing sound (not suspended by the browser
    /// or interrupted by the OS).
    pub(crate) fn running(&self) -> bool {
        self.ctx.state() == AudioContextState::Running
    }

    /// A handle that decodes on this context without borrowing it.
    pub(crate) fn decoder(&self) -> AudioDecoder {
        AudioDecoder {
            ctx: self.ctx.clone().into(),
            live: Some(self.ctx.clone()),
        }
    }

    /// Plays `length` seconds of `buffer` from `offset`, fading in and out,
    /// for previews. The fades are on the sound and the volume on the
    /// master, so [`Self::set_master_volume`] can change it while it plays.
    pub(crate) fn play_preview(
        &mut self,
        buffer: &AudioBuffer,
        offset: f64,
        length: f64,
        volume: f32,
    ) -> Result<SoundId, String> {
        use ddi_session::preview::{FADE, LEAD};
        self.set_master_volume(volume);
        let start = self.ctx.current_time() + LEAD;
        let end = start + length.max(2.0 * FADE);
        let id = self.play(buffer, start, offset, 0.0)?;
        if let Some(voice) = self.voices.borrow().live.get(&id) {
            let gain = voice.gain.gain();
            let _ = gain.set_value_at_time(0.0, start);
            let _ = gain.linear_ramp_to_value_at_time(1.0, start + FADE);
            let _ = gain.set_value_at_time(1.0, end - FADE);
            let _ = gain.linear_ramp_to_value_at_time(0.0, end);
            let scheduled: &AudioScheduledSourceNode = voice.source.as_ref();
            let _ = scheduled.stop_with_when(end);
        }
        Ok(id)
    }

    /// Moves the master volume smoothly (no click) to `volume`, the
    /// voice's bus's with it.
    pub(crate) fn set_master_volume(&self, volume: f32) {
        let now = self.ctx.current_time();
        for gain in [self.master.gain(), self.bus.gain()] {
            let _ = gain.cancel_scheduled_values(now);
            let _ = gain.set_target_at_time(volume, now, 0.015);
        }
    }

    /// Sound `id`'s own gain now, while it plays (the debug state's: the
    /// play's music after its volume changed).
    pub(crate) fn sound_gain(&self, id: SoundId) -> Option<f32> {
        self.voices.borrow().live.get(&id).map(|v| v.gain.gain().value())
    }

    /// Stops and forgets every sound but the voice's.
    pub(crate) fn stop_music(&mut self) {
        let mut voices = self.voices.borrow_mut();
        let music: Vec<SoundId> = voices
            .live
            .iter()
            .filter(|(_, v)| !v.bus)
            .map(|(id, _)| *id)
            .collect();
        let gone: Vec<Voice> = music
            .iter()
            .filter_map(|id| voices.live.remove(id))
            .collect();
        drop(voices);
        for voice in gone {
            self.silence(&voice);
        }
    }

    /// Fades out every sound on the voice's bus over `seconds`, as the
    /// announcer's cut does ([`AudioBackend::stop`]).
    pub(crate) fn fade_voices(&mut self, seconds: f64) {
        let voices: Vec<SoundId> = (self.voices.borrow().live.iter())
            .filter(|(_, v)| v.bus)
            .map(|(id, _)| *id)
            .collect();
        for id in voices {
            AudioBackend::stop(self, id, seconds);
        }
    }

    /// Stops and forgets every scheduled or playing sound.
    pub(crate) fn stop_all(&mut self) {
        let mut voices = self.voices.borrow_mut();
        let live: Vec<Voice> = voices.live.drain().map(|(_, v)| v).collect();
        voices.finished.clear();
        drop(voices);
        for voice in live {
            self.silence(&voice);
        }
    }

    /// `voice` forgotten, faded out over [`SILENCE_FADE`] (a cut under way
    /// ends as it was asked to).
    fn silence(&self, voice: &Voice) {
        let scheduled: &AudioScheduledSourceNode = voice.source.as_ref();
        scheduled.set_onended(None);
        let at = self.ctx.current_time() + RAMP_LEAD;
        voice.end(at, at + SILENCE_FADE);
    }

    /// `AudioContext.outputLatency` in seconds, or 0 when unsupported or
    /// implausible (anything ≥ 1 s is treated as garbage).
    fn latency_property(&self, name: &str) -> f64 {
        Reflect::get(&self.ctx, &JsValue::from_str(name))
            .ok()
            .and_then(|v| v.as_f64())
            .map_or(0.0, plausible_latency)
    }

    /// Hardware/OS delay after the audio leaves the graph.
    pub(crate) fn output_latency(&self) -> f64 {
        self.latency_property("outputLatency")
    }

    /// Processing delay inside the graph before the output stage.
    fn base_latency(&self) -> f64 {
        self.latency_property("baseLatency")
    }

    /// Waits (up to ~800 ms) for the output stream to report its hardware
    /// latency, which reads 0 right after the context starts (`baseLatency`
    /// is available immediately and is not what we are waiting for). Browsers
    /// that never report it simply wait out the timeout. The timeout is the
    /// clock's, not a count of timers: a hidden page's timers come a
    /// second apart or more (a minute, in Chrome after five minutes), and
    /// sixteen of them would hold up the music's decode of a stage that
    /// starts while the page is hidden (2026-11-17); it waits one then.
    pub(crate) async fn wait_for_latency(&self) {
        until_latency(|| self.output_latency() > 0.0).await;
        self.tell_output();
    }

    /// The output as the browser gives it (its rate and two latencies), to
    /// the log (`ddi::audio`, info) where it is not what was said last:
    /// a device's settings, never what is unique to it (the rule of
    /// 2026-12-08, plan `logging`, "What a record carries").
    fn tell_output(&self) {
        thread_local! {
            static SAID: std::cell::Cell<Option<(u32, u32, u32)>> = const { std::cell::Cell::new(None) };
        }
        let rate = self.ctx.sample_rate().round() as u32;
        let base_us = (self.base_latency() * 1e6).round() as u32;
        let out_us = (self.output_latency() * 1e6).round() as u32;
        // Its output latency to the millisecond: a few microseconds of
        // jitter is the same output.
        let now = (rate, base_us, out_us / 1000);
        if SAID.get() != Some(now) {
            SAID.set(Some(now));
            ddi_log::info!(
                target: "ddi::audio",
                rate,
                base_ms = f64::from(base_us) / 1000.0,
                output_ms = f64::from(out_us) / 1000.0,
                "sound output"
            );
        }
    }

    /// Identity of the audio output path from what the browser exposes
    /// without any permission: sample rate and the two latencies (output
    /// latency bucketed to 5 ms, so small per-run jitter maps to the same
    /// device), with what the latency suggests of the connection (the
    /// screens word it). Call once the context is running; latencies read
    /// 0 before.
    pub(crate) fn fingerprint(&self) -> ddi_platform::DeviceFingerprint {
        let rate = self.ctx.sample_rate().round() as u32;
        let base_ms = (self.base_latency() * 1000.0).round() as u32;
        let out_ms = (self.output_latency() * 1000.0 / 5.0).round() as u32 * 5;
        ddi_platform::DeviceFingerprint::new(
            ddi_platform::devices::web_audio_id(rate, base_ms, out_ms),
            ddi_platform::DeviceFacts::Audio {
                name: None,
                rate,
                latency_ms: out_ms + base_ms,
                link: Some(ddi_platform::AudioLink::guess(out_ms, base_ms)),
            },
        )
    }

    /// The output's settings for Settings' Diagnostics: its rate, the
    /// channels its destination takes, and the two latencies together,
    /// unbucketed (never anything that names the device).
    pub(crate) fn diagnostics(&self) -> ddi_platform::diagnostics::AudioFacts {
        let latency = (self.output_latency() + self.base_latency()) * 1000.0;
        ddi_platform::diagnostics::AudioFacts {
            rate_hz: Some(self.ctx.sample_rate().round() as u32),
            channels: Some(self.ctx.destination().channel_count()),
            output_latency_ms: (latency > 0.0).then_some(latency),
        }
    }

    /// `(contextTime, performanceTime)` from `getOutputTimestamp()`, as
    /// [`read_audio_clock`] left them with `now_ctx` and `now_perf`, or
    /// `None` if unsupported, implausible, or the context is not running (a
    /// suspended context legitimately reports stale or zero values).
    fn output_timestamp(
        &self,
        context_time: f64,
        performance_time: f64,
        now_ctx: f64,
        now_perf: f64,
    ) -> Option<(f64, f64)> {
        let bad = self.bad_timestamps.get()?;
        if context_time.is_nan() || performance_time.is_nan() {
            return None;
        }
        // Safari 15.1 reported contextTime ~10,000× too small; also reject
        // pairs that disagree with a direct reading by more than half a second.
        let plausible = context_time.is_finite()
            && performance_time.is_finite()
            && (context_time - now_ctx).abs() < 0.5
            && (performance_time - now_perf).abs() < 500.0
            && !(now_ctx > 1.0 && context_time < 0.001);
        if !plausible {
            // Right after start the first render quantum may not have reached
            // the device yet and browsers hand back zeros; only a streak of
            // bad readings means the implementation itself is broken.
            let bad = bad + 1;
            self.bad_timestamps
                .set((bad < MAX_BAD_TIMESTAMPS).then_some(bad));
            return None;
        }
        self.bad_timestamps.set(Some(0));
        Some((context_time, performance_time))
    }
}

/// Decoding and starting on a context, detached from [`WebAudio`] so a
/// decode in flight holds no borrow of it.
/// Waits until an output's latency is `known`, no longer than
/// [`WebAudio::wait_for_latency`] says.
pub(crate) async fn until_latency(known: impl Fn() -> bool) {
    let now = crate::web::clock::PerformanceClock::now_ms;
    let start = now();
    for _ in 0..16 {
        if known() || now() - start >= 800.0 {
            break;
        }
        gloo::timers::future::TimeoutFuture::new(50).await;
    }
}

#[derive(Clone)]
pub(crate) struct AudioDecoder {
    /// What decodes: the live context, or an offline one.
    ctx: BaseAudioContext,
    /// The live context, when it is one.
    live: Option<AudioContext>,
}

impl AudioDecoder {
    /// A decoder on an `OfflineAudioContext` at `rate`, which any page may
    /// make before the player's first input (no audio starts): a song
    /// decodes before there is a context to play it on, and its buffer
    /// plays on that context later (resampled as it plays if the rates
    /// differ). `None` where the browser has none.
    pub(crate) fn offline(rate: f32) -> Option<AudioDecoder> {
        let ctx =
            web_sys::OfflineAudioContext::new_with_number_of_channels_and_length_and_sample_rate(
                2, 1, rate,
            )
            .ok()?;
        Some(AudioDecoder {
            ctx: ctx.into(),
            live: None,
        })
    }

    /// Waits for the context to run (call `resume_now` in the gesture first).
    pub(crate) async fn resume(&self) {
        if let Some(live) = &self.live
            && live.state() != AudioContextState::Running
            && let Ok(promise) = live.resume()
        {
            let _ = JsFuture::from(promise).await;
        }
    }

    /// Decodes a whole song. The browser's `decodeAudioData` comes first
    /// (native speed, off the main thread, PCM kept out of wasm memory);
    /// when it rejects the file, or returns silence, the Symphonia decoder
    /// in `ddi_platform::decode` takes over. Safari since 18.4 accepts Ogg
    /// Vorbis in `decodeAudioData` but decodes it to silence, so a rejection
    /// alone does not catch it.
    ///
    /// MP3s come out as StepMania 5.1 decodes them (`ddi_platform::mp3`,
    /// main plan decision 46): a browser's decode is lined up with ours
    /// ([`Self::align_mp3`]); the built-in decoder decodes them that way.
    ///
    /// Test hook: `window.__DDI_FORCE_WASM_DECODE = true` skips the browser
    /// decoder, so the fallback can be exercised in browsers that decode
    /// Vorbis natively.
    pub(crate) async fn decode(
        &self,
        bytes: &[u8],
        target: ddi_platform::mp3::Target,
    ) -> Result<AudioBuffer, String> {
        self.decode_while(bytes, target, || true).await
    }

    /// [`Self::decode`], the MP3 alignment given up (the browser's decode
    /// returned as it is) once `wanted` says the result is no longer
    /// wanted (a preview of a song the player moved past). `target`:
    /// whose decode the song's notes are timed against (StepMania's, or
    /// Chrome's for a Dancing☆Onigiri work).
    pub(crate) async fn decode_while(
        &self,
        bytes: &[u8],
        target: ddi_platform::mp3::Target,
        wanted: impl Fn() -> bool,
    ) -> Result<AudioBuffer, String> {
        let (buffer, ours) = self.decode_any(bytes, &wanted).await?;
        if ours && ddi_platform::decode::is_mp3(bytes) {
            // Decoded as StepMania does: a work's starts where Chrome's
            // decode has it.
            if let Some(first) = ddi_platform::mp3::first_frame(bytes) {
                let shift = first.target_lag(target) as f64 / f64::from(first.header.rate.max(1));
                if shift != 0.0 {
                    set_lead(&buffer, -shift);
                }
                report_ours(&first, -shift);
            }
            return Ok(buffer);
        }
        if ours || !ddi_platform::decode::is_mp3(bytes) {
            if !ours && ddi_platform::mp3::free_format(bytes) {
                ddi_log::warn!(
                    target: "ddi::audio",
                    "a free-format MP3, which the built-in decoder does not read: the browser's decode kept as it is"
                );
            }
            return Ok(buffer);
        }
        self.align_mp3(bytes, &buffer, target, wanted).await;
        Ok(buffer)
    }

    /// Whether `bytes` decode at all, by the browser's decoder or the
    /// built-in ones ([`Self::decode`] without the MP3 alignment): what
    /// "New song" checks before it makes a song of a music file.
    pub(crate) async fn decodes(&self, bytes: &[u8]) -> Result<(), String> {
        self.decode_any(bytes, &|| true).await.map(|_| ())
    }

    /// The browser's decode, else the built-in one; whether it is the
    /// built-in one. The built-in one stops once `wanted` says no.
    async fn decode_any(
        &self,
        bytes: &[u8],
        wanted: &dyn Fn() -> bool,
    ) -> Result<(AudioBuffer, bool), String> {
        // A preview stopped mid-decode closes its context: give up rather
        // than run the wasm fallback for nothing.
        let closed = |ctx: &BaseAudioContext| ctx.state() == AudioContextState::Closed;
        if closed(&self.ctx) {
            return Err("audio context closed".into());
        }
        let browser_error = if force_wasm_decode() {
            "skipped by window.__DDI_FORCE_WASM_DECODE".to_string()
        } else {
            match self.decode_in_browser(bytes).await {
                Ok(buffer) if !looks_silent(&buffer) => return Ok((buffer, false)),
                Ok(buffer) => match self.decode_in_wasm(bytes, wanted).await {
                    Ok(wasm) => {
                        ddi_log::info!(target: "ddi::audio", "the browser decoded silence: decoded in wasm instead");
                        return Ok((wasm, true));
                    }
                    // Not a format the fallback reads: keep the browser's
                    // result, the song may really be silent there.
                    Err(_) => return Ok((buffer, false)),
                },
                Err(e) => e,
            }
        };
        if closed(&self.ctx) {
            return Err("audio context closed".into());
        }
        match self.decode_in_wasm(bytes, wanted).await {
            Ok(buffer) => {
                ddi_log::info!(
                    target: "ddi::audio",
                    error = %ddi_session::said::js_error(&browser_error),
                    "the browser did not decode the music: decoded in wasm instead"
                );
                Ok((buffer, true))
            }
            // Given up, not failed.
            Err(wasm_error) if !wanted() => Err(wasm_error),
            Err(wasm_error) => Err(format!(
                "could not decode the audio. Browser decoder: {browser_error}. \
                 Built-in decoder: {wasm_error}"
            )),
        }
    }

    /// Moves `buffer` (a browser's decode of the MP3 `bytes`) to where
    /// StepMania 5.1's decode of the file has it. Browsers trim the LAME
    /// delay or part of it and drop an `Info` frame StepMania plays as
    /// silence, each its own way (Chrome all of LAME's delay, Firefox the
    /// decoder's 529 samples, WebKit 529 always and more for some files).
    /// The first frame says which lags are possible
    /// ([`ddi_platform::mp3::FirstFrame::candidates`]); the start of the
    /// song is decoded here as StepMania does and the one the music
    /// agrees on is taken ([`ddi_platform::mp3::align`]), else (a tone, a
    /// loop, silence, a decode that differs) the one this browser was
    /// measured to have ([`ddi_platform::mp3::FirstFrame::expected`]),
    /// logged. The buffer keeps its samples: the lag is kept on it as
    /// its lead ([`set_lead`]), and sounds made from it start that much
    /// later (or further in), so no second copy of the song is made. The
    /// clock, offsets and calibration are untouched. A Dancing☆Onigiri
    /// work (`target` Chromium) goes where Chrome's decode has it instead:
    /// the lag found less Chrome's ([`ddi_platform::mp3::FirstFrame::target_lag`]),
    /// so Chrome's own decode stays as it is. What was done is kept in
    /// `window.__DDI_MP3` for tests.
    async fn align_mp3(
        &self,
        bytes: &[u8],
        buffer: &AudioBuffer,
        target: ddi_platform::mp3::Target,
        wanted: impl Fn() -> bool,
    ) {
        use ddi_platform::mp3;
        /// How far into the song the reference is decoded, at most.
        const STEPS: [f64; 3] = [8.0, 20.0, 40.0];
        const SLICE_MS: f64 = 25.0;
        let started = PerformanceClock::now_ms();
        let Some(first) = mp3::first_frame(bytes) else {
            return;
        };
        let browser = mp3::Browser::from_user_agent(
            &web_sys::window()
                .and_then(|w| w.navigator().user_agent().ok())
                .unwrap_or_default(),
        );
        let candidates = first.candidates();
        // The left channel only, room for the first step (it grows if
        // more is needed), not the song.
        let mut decoder =
            match ddi_platform::decode::Decoder::start_left(bytes, STEPS[0] + first.max_lag()) {
                Ok(d) => d,
                Err(e) => {
                    ddi_log::warn!(target: "ddi::audio", error = %e, "an MP3 was not aligned");
                    return;
                }
            };
        let ref_rate = decoder.sample_rate();
        let rate = buffer.sample_rate() as u32;
        let length = buffer.length() as usize;
        let mut result = Err(mp3::Unsure::Silent);
        let mut done = false;
        for seconds in STEPS {
            let want = (seconds * f64::from(ref_rate)) as usize;
            while !done && decoder.frames() < want {
                let slice = PerformanceClock::now_ms();
                while !done
                    && decoder.frames() < want
                    && PerformanceClock::now_ms() - slice < SLICE_MS
                {
                    match decoder.step(8) {
                        Ok(d) => done = d,
                        Err(_) => done = true,
                    }
                }
                gloo::timers::future::TimeoutFuture::new(0).await;
                if !wanted() {
                    return;
                }
            }
            // The browser's samples only where the stretches are, read
            // from its buffer as they are needed.
            result = mp3::align(
                decoder.left(),
                ref_rate,
                rate,
                &candidates,
                |start, out: &mut [f32]| {
                    let n = length.saturating_sub(start).min(out.len());
                    if n == 0
                        || buffer
                            .copy_from_channel_with_start_in_channel(&mut out[..n], 0, start as u32)
                            .is_err()
                    {
                        out.fill(0.0);
                    } else {
                        out[n..].fill(0.0);
                    }
                },
            );
            if result.is_ok() || done {
                break;
            }
        }
        let took = PerformanceClock::now_ms() - started;
        let lag = match result {
            Ok(a) => a.lag,
            Err(_) => first.expected(browser) as f64 / f64::from(ref_rate),
        };
        let lead = lag - first.target_lag(target) as f64 / f64::from(ref_rate);
        set_lead(buffer, lead);
        report_mp3(&first, browser, result, lag, lead, rate, took);
    }

    async fn decode_in_browser(&self, bytes: &[u8]) -> Result<AudioBuffer, String> {
        // `Uint8Array::from` copies into a fresh JS ArrayBuffer, which
        // `decodeAudioData` detaches; `bytes` stays intact in wasm memory
        // for the fallback.
        let array = js_sys::Uint8Array::from(bytes);
        let promise = self
            .ctx
            .decode_audio_data(&array.buffer())
            .map_err(|e| js_err("decodeAudioData", e))?;
        JsFuture::from(promise)
            .await
            .map_err(|e| js_err("decodeAudioData", e))?
            .dyn_into::<AudioBuffer>()
            .map_err(|e| js_err("decodeAudioData result", e))
    }

    /// Decodes with the built-in decoders: Ogg Opus in the Opus worker
    /// (`super::opus`, fetched only then: main plan decision 9), resampled
    /// there to the context's rate as `decodeAudioData` gives it; Ogg
    /// Vorbis and MP3 here (`ddi_platform::decode`) on the main thread,
    /// yielding to the event loop every few milliseconds so the page keeps
    /// painting, at the file's own rate (the source node resamples it on
    /// playback, as with any buffer). Gives up once `wanted` says no (a
    /// preview of a song the player moved past) or the context closed.
    async fn decode_in_wasm(
        &self,
        bytes: &[u8],
        wanted: &dyn Fn() -> bool,
    ) -> Result<AudioBuffer, String> {
        /// Main-thread time per slice before yielding.
        const SLICE_MS: f64 = 25.0;
        /// Packets per `step` (~20 ms of audio each, well under 1 ms of work).
        const PACKETS_PER_STEP: usize = 8;

        let gone = || !wanted() || self.ctx.state() == AudioContextState::Closed;
        if ddi_platform::decode::is_ogg_opus(bytes) {
            return super::opus::decode(&self.ctx, bytes, &gone).await;
        }
        let mut decoder = ddi_platform::decode::Decoder::new(bytes).map_err(|e| e.to_string())?;
        loop {
            let slice_start = PerformanceClock::now_ms();
            let mut done = false;
            while !done && PerformanceClock::now_ms() - slice_start < SLICE_MS {
                done = decoder.step(PACKETS_PER_STEP).map_err(|e| e.to_string())?;
            }
            if done {
                break;
            }
            gloo::timers::future::TimeoutFuture::new(0).await;
            if gone() {
                return Err("the decode is no longer wanted".into());
            }
        }
        let pcm = decoder.finish().map_err(|e| e.to_string())?;
        if pcm.skipped_packets > 0 {
            ddi_log::warn!(target: "ddi::audio", packets = pcm.skipped_packets, "undecodable packets skipped");
        }
        let frames = u32::try_from(pcm.frames()).map_err(|_| "audio is too long".to_string())?;
        let buffer = self
            .ctx
            .create_buffer(pcm.channels.len() as u32, frames, pcm.sample_rate as f32)
            .map_err(|e| js_err("createBuffer", e))?;
        // Hand each channel over and free it straight away, so wasm memory
        // never holds more than the PCM once.
        for (index, samples) in pcm.channels.into_iter().enumerate() {
            buffer
                .copy_to_channel(&samples, index as i32)
                .map_err(|e| js_err("copyToChannel", e))?;
        }
        Ok(buffer)
    }
}

/// The property an MP3's lead is kept in on its `AudioBuffer`.
const LEAD: &str = "__ddiLead";

/// Keeps on `buffer` the seconds its audio is to be heard later than its
/// samples say (earlier when negative): an MP3's lag against StepMania's
/// decode ([`AudioDecoder::align_mp3`]). [`WebAudio`] honours it when it
/// plays the buffer and in its duration.
fn set_lead(buffer: &AudioBuffer, seconds: f64) {
    let _ = Reflect::set(buffer, &JsValue::from_str(LEAD), &JsValue::from(seconds));
}

/// The lead [`set_lead`] kept on `buffer` (0 without one).
pub(crate) fn lead(buffer: &AudioBuffer) -> f64 {
    Reflect::get(buffer, &JsValue::from_str(LEAD))
        .ok()
        .and_then(|v| v.as_f64())
        .filter(|v| v.is_finite())
        .unwrap_or(0.0)
}

/// `window.__DDI_MP3`: the last MP3's tag, the lag applied (ms and
/// samples at the buffer's rate), whether the music told it or the
/// browser's measured lag stood in (and why), and how long it took.
fn report_mp3(
    first: &ddi_platform::mp3::FirstFrame,
    browser: ddi_platform::mp3::Browser,
    result: Result<ddi_platform::mp3::Alignment, ddi_platform::mp3::Unsure>,
    lag: f64,
    lead: f64,
    rate: u32,
    took_ms: f64,
) {
    use ddi_platform::mp3::{Tag, Unsure};
    let tag = match first.tag {
        Tag::Info => "Info",
        Tag::Xing => "Xing",
        Tag::Vbri => "VBRI",
        Tag::None => "none",
    };
    let how = match result {
        Ok(_) => "found",
        Err(Unsure::Silent) => "expected (no music in the first 40 s)",
        Err(Unsure::NoMatch { .. }) => "expected (the decodes differ)",
        Err(Unsure::Ambiguous { .. }) => "expected (the music cannot tell)",
    };
    let corr = match result {
        Ok(a) => Some(a.corr),
        Err(Unsure::NoMatch { best } | Unsure::Ambiguous { best, .. }) => Some(best),
        Err(Unsure::Silent) => None,
    };
    let o = js_sys::Object::new();
    let set = |k: &str, v: JsValue| {
        let _ = Reflect::set(&o, &JsValue::from_str(k), &v);
    };
    set("tag", JsValue::from_str(tag));
    set(
        "lameDelay",
        first.lame.map_or(JsValue::NULL, |l| JsValue::from(l.0)),
    );
    set("lagMs", JsValue::from(lag * 1000.0));
    set("frames", JsValue::from((lag * f64::from(rate)).round()));
    // What the buffer was moved by: the lag, less Chrome's for a work.
    set("leadMs", JsValue::from(lead * 1000.0));
    set("how", JsValue::from_str(how));
    set("browser", JsValue::from_str(&format!("{browser:?}")));
    set("corr", corr.map_or(JsValue::NULL, JsValue::from));
    set("tookMs", JsValue::from(took_ms));
    if let Some(w) = web_sys::window() {
        let _ = Reflect::set(&w, &JsValue::from_str("__DDI_MP3"), &o);
    }
    // One record a decode, its facts as fields (`__DDI_MP3` has them
    // too): chatter where found (an announcer's every sound), a warning
    // where only expected.
    let lag_ms = (lag * 1e5).round() / 100.0;
    let moved_ms = (lead * 1e5).round() / 100.0;
    let took_ms = took_ms.round();
    if result.is_ok() {
        ddi_log::debug!(target: "ddi::audio", tag, lag_ms, moved_ms, how, took_ms, "an MP3's decode moved to where StepMania's has it");
    } else {
        ddi_log::warn!(target: "ddi::audio", tag, lag_ms, moved_ms, how, took_ms, "an MP3's decode moved to where StepMania's has it");
    }
}

/// `window.__DDI_MP3` for an MP3 the built-in decoder decoded (as
/// StepMania does: no lag to find), and the lead it was given (a work's).
fn report_ours(first: &ddi_platform::mp3::FirstFrame, lead: f64) {
    use ddi_platform::mp3::Tag;
    let tag = match first.tag {
        Tag::Info => "Info",
        Tag::Xing => "Xing",
        Tag::Vbri => "VBRI",
        Tag::None => "none",
    };
    let o = js_sys::Object::new();
    let set = |k: &str, v: JsValue| {
        let _ = Reflect::set(&o, &JsValue::from_str(k), &v);
    };
    set("tag", JsValue::from_str(tag));
    set(
        "lameDelay",
        first.lame.map_or(JsValue::NULL, |l| JsValue::from(l.0)),
    );
    set("lagMs", JsValue::from(0.0));
    set("frames", JsValue::from(0.0));
    set("leadMs", JsValue::from(lead * 1000.0));
    set(
        "how",
        JsValue::from_str("decoded in wasm as StepMania does"),
    );
    set("browser", JsValue::NULL);
    set("corr", JsValue::NULL);
    set("tookMs", JsValue::from(0.0));
    if let Some(w) = web_sys::window() {
        let _ = Reflect::set(&w, &JsValue::from_str("__DDI_MP3"), &o);
    }
}

/// Whether a decoded buffer is all silence, judged from short windows
/// spread over its middle (intros and outros are often silent). Reads a
/// few thousand samples, not the song.
fn looks_silent(buffer: &AudioBuffer) -> bool {
    const WINDOWS: u32 = 24;
    const WINDOW: usize = 1024;
    let frames = buffer.length();
    if frames < 2 * WINDOW as u32 {
        return false;
    }
    let mut window = vec![0.0f32; WINDOW];
    for channel in 0..buffer.number_of_channels() as i32 {
        for i in 0..WINDOWS {
            let start = (u64::from(frames) * u64::from(1 + 2 * i) / u64::from(2 * WINDOWS)) as u32;
            let start = start.min(frames - WINDOW as u32);
            if buffer
                .copy_from_channel_with_start_in_channel(&mut window, channel, start)
                .is_err()
            {
                return false;
            }
            if window.iter().any(|v| v.abs() > 1e-5) {
                return false;
            }
        }
    }
    true
}

/// Whether `window.__DDI_FORCE_WASM_DECODE === true` (debug hook).
fn force_wasm_decode() -> bool {
    super::testing("__DDI_FORCE_WASM_DECODE").and_then(|v| v.as_bool()) == Some(true)
}

impl AudioBackend for WebAudio {
    type Buffer = AudioBuffer;
    type Error = String;

    fn sample_rate(&self) -> f64 {
        f64::from(self.ctx.sample_rate())
    }

    fn master_ramp(&mut self, from: Option<f32>, to: f32, at: Option<f64>, seconds: f64) {
        let gain = self.master.gain();
        match at {
            // `fade_out`'s way: from now and the value now.
            None => {
                let now = self.ctx.current_time();
                let _ = gain.cancel_scheduled_values(now);
                let _ = gain.set_value_at_time(gain.value(), now);
                let _ = gain.linear_ramp_to_value_at_time(to, now + seconds.max(0.01));
            }
            // `fade_in_at`'s and `fade_out_at`'s.
            Some(at) => {
                let _ = gain.set_value_at_time(from.unwrap_or_else(|| gain.value()), at);
                let _ = gain.linear_ramp_to_value_at_time(to, at + seconds.max(0.01));
            }
        }
    }

    fn set_volume(&mut self, id: SoundId, volume: f32, seconds: f64) {
        if let Some(voice) = self.voices.borrow().live.get(&id) {
            let at = self.ctx.current_time() + RAMP_LEAD;
            voice.ramp_gain(at, volume, at + seconds.max(0.005));
        }
    }

    /// The announcer's cut: a voice's own cut gain ramped from 1 to
    /// silence over `seconds` from [`RAMP_LEAD`] ahead, whatever its
    /// volume does meanwhile, its source stopped at the ramp's end (its
    /// `onended` then frees it); one scheduled to start later never
    /// sounds. Once only: a second cut of the same voice changes nothing.
    /// Every sound has its cut gain, on the voice's bus or off it (the
    /// music's, a sample's): the same ramp for each, its own gain left
    /// as it is.
    fn stop(&mut self, id: SoundId, seconds: f64) {
        if let Some(voice) = self.voices.borrow().live.get(&id) {
            let at = self.ctx.current_time() + RAMP_LEAD;
            voice.end(at, at + seconds.max(0.005));
        }
    }

    fn stop_all(&mut self) {
        WebAudio::stop_all(self);
    }

    fn stop_music(&mut self) {
        WebAudio::stop_music(self);
    }

    fn running(&self) -> bool {
        WebAudio::running(self)
    }

    fn buffer_from_pcm(&self, channels: Vec<Vec<f32>>, rate: f64) -> Result<AudioBuffer, String> {
        let frames = channels.first().map_or(0, Vec::len) as u32;
        let buffer = self
            .ctx
            .create_buffer(channels.len().max(1) as u32, frames.max(1), rate as f32)
            .map_err(|e| js_err("createBuffer", e))?;
        for (i, c) in channels.iter().enumerate() {
            buffer
                .copy_to_channel(c, i as i32)
                .map_err(|e| js_err("copyToChannel", e))?;
        }
        Ok(buffer)
    }

    fn fingerprint(&self) -> Option<ddi_platform::DeviceFingerprint> {
        Some(WebAudio::fingerprint(self))
    }

    fn now(&self) -> ClockSample {
        read_audio_clock(&self.ctx, &self.clock, self.bad_timestamps.get().is_some());
        let at = |i| self.clock.get_index(i);
        // Everything between `currentTime` and the speaker: the graph's own
        // buffer (`baseLatency`) plus the hardware/OS path (`outputLatency`).
        let output_latency = plausible_latency(at(0)) + plausible_latency(at(1));
        let (current_time, now_ms) = (at(2), at(3));
        match self.output_timestamp(at(4), at(5), current_time, now_ms) {
            Some((heard_context_time, performance_ms)) => ClockSample {
                // `getOutputTimestamp().contextTime` is meant to be the
                // sample frame leaving the device at `performanceTime`,
                // and in Chrome it is: the whole latency is already taken
                // off. `ClockSample.context_time` is defined as the
                // `currentTime`-equivalent and the engine subtracts
                // `output_latency` itself, so add it back here; otherwise
                // the latency would be counted twice.
                //
                // Not so in Firefox: its pair is (`currentTime` − output
                // latency, now − output latency), the latency in both
                // halves, where it cancels, so nothing takes it off a
                // press's time there (Safari's pair is not measured yet).
                // A known fault, left as it is until it is decided how to
                // mend it: a mend moves the offsets already kept.
                context_time: heard_context_time + output_latency,
                host_time: HostTime(performance_ms / 1000.0),
                output_latency,
            },
            None => ClockSample {
                // Read back to back: both are "now".
                context_time: current_time,
                host_time: HostTime(now_ms / 1000.0),
                output_latency,
            },
        }
    }

    fn play(
        &mut self,
        buffer: &AudioBuffer,
        start_at_context_time: f64,
        offset: f64,
        volume: f32,
    ) -> Result<SoundId, String> {
        self.play_into(false, buffer, start_at_context_time, offset, volume)
    }

    fn duration(&self, buffer: &AudioBuffer) -> f64 {
        buffer.duration() + lead(buffer)
    }

    fn play_voice(
        &mut self,
        buffer: &AudioBuffer,
        start_at_context_time: f64,
        volume: f32,
    ) -> Result<SoundId, String> {
        self.play_into(true, buffer, start_at_context_time, 0.0, volume)
    }
}

impl WebAudio {
    /// [`AudioBackend::play`] into the master, or the voice's `bus`.
    fn play_into(
        &mut self,
        bus: bool,
        buffer: &AudioBuffer,
        start_at_context_time: f64,
        offset: f64,
        volume: f32,
    ) -> Result<SoundId, String> {
        // Free voices whose `onended` has fired since the last call.
        self.voices.borrow_mut().finished.clear();
        let source = self
            .ctx
            .create_buffer_source()
            .map_err(|e| js_err("createBufferSource", e))?;
        source.set_buffer(Some(buffer));
        let gain = self
            .ctx
            .create_gain()
            .map_err(|e| js_err("createGain", e))?;
        gain.gain().set_value(volume);
        source
            .connect_with_audio_node(&gain)
            .map_err(|e| js_err("connect source", e))?;
        let out = if bus { &self.bus } else { &self.master };
        // A sound's end fades a gain of its own, never automated before:
        // cancelling a ramp under way on `gain` (a volume's, a preview's
        // envelope) and holding its value reads back a step in Chrome and
        // Firefox (round S2a).
        let cut = self
            .ctx
            .create_gain()
            .map_err(|e| js_err("createGain", e))?;
        gain.connect_with_audio_node(&cut)
            .map_err(|e| js_err("connect gain", e))?;
        cut.connect_with_audio_node(out)
            .map_err(|e| js_err("connect cut", e))?;
        // An MP3's lead: its audio heard that much later than its
        // samples (or earlier).
        let offset = offset.max(0.0) - lead(buffer);
        let (when, offset) = if offset < 0.0 {
            (start_at_context_time - offset, 0.0)
        } else {
            (start_at_context_time, offset)
        };
        source
            .start_with_when_and_grain_offset(when, offset)
            .map_err(|e| js_err("start", e))?;
        let id = self.next_id;
        self.next_id += 1;
        let voices = self.voices.clone();
        let on_ended = Closure::<dyn FnMut()>::new(move || {
            let mut voices = voices.borrow_mut();
            if let Some(voice) = voices.live.remove(&id) {
                let _ = voice.source.disconnect();
                let _ = voice.gain.disconnect();
                let _ = voice.cut.disconnect();
                voices.finished.push(voice);
            }
        });
        let scheduled: &AudioScheduledSourceNode = source.as_ref();
        scheduled.set_onended(Some(on_ended.as_ref().unchecked_ref()));
        self.voices.borrow_mut().live.insert(
            id,
            Voice {
                source,
                gain,
                cut,
                ended: Cell::new(false),
                ramp: Cell::new((0.0, volume, 0.0, volume)),
                bus,
                _on_ended: on_ended,
            },
        );
        Ok(id)
    }
}

thread_local! {
    /// The context song select handed to the play it opened, by its song
    /// and chart ([`keep_for_play`]).
    static FOR_PLAY: RefCell<Option<((String, usize), WebAudio)>> = const { RefCell::new(None) };
}

/// Keeps `audio` (made or resumed inside the gesture that opens the play,
/// or running already) for the play of `song`'s chart `chart`: its start
/// prompt decodes the music with it, so Start only starts the sound.
pub(crate) fn keep_for_play(song: &str, chart: usize, audio: WebAudio) {
    FOR_PLAY.with_borrow_mut(|k| *k = Some(((song.to_string(), chart), audio)));
}

/// `f` on the context kept for a play, if one is (song select's comment
/// speaks on it: the play takes it, `crates/web/src/announcers.rs`).
pub(crate) fn with_kept_for_play<T>(f: impl FnOnce(&mut WebAudio) -> T) -> Option<T> {
    FOR_PLAY.with_borrow_mut(|k| k.as_mut().map(|(_, audio)| f(audio)))
}

/// The context kept for the play of `song`'s chart `chart`, if it is the
/// one it was kept for (another is let go).
pub(crate) fn take_for_play(song: &str, chart: usize) -> Option<WebAudio> {
    FOR_PLAY
        .with_borrow_mut(Option::take)
        .filter(|((s, c), _)| s == song && *c == chart)
        .map(|(_, audio)| audio)
}

impl Drop for WebAudio {
    fn drop(&mut self) {
        self.stop_all();
        // Browsers cap the number of live AudioContexts (Chrome: 6); release
        // the hardware instead of waiting for GC, once the sounds' fades
        // are heard out (closed at once, it clicks).
        let ctx = self.ctx.clone();
        gloo::timers::callback::Timeout::new(CLOSE_AFTER_MS, move || {
            let _ = ctx.close();
        })
        .forget();
    }
}
