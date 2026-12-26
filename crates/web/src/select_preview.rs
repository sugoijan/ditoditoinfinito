//! Song select's previews: the selected song's preview plays, looping,
//! until another is selected or the page goes.
//!
//! One audio context for the page, made (or resumed) inside the first user
//! gesture and every one after (a key, a click, a tap: listeners the page
//! adds): Safari starts audio only within a gesture, and a context that
//! runs keeps running. It is kept, suspended, when song select goes (a
//! play, options: no second live output beside the play's) and resumed
//! when the player comes back (from the results by Enter, a wheel then
//! changing songs), which the browsers allow once the page has had input
//! (its sticky activation: Chrome, Firefox; Safari is the maintainer's
//! check). Coming back with none (the session began on a play's
//! address), one is made at once where the page has had input. A selection starts its preview a
//! moment later, once the wheel has settled; the song's music and its
//! chart (whose decode an MP3 lines up with) are read then. Before the
//! first gesture the music is decoded on an `OfflineAudioContext` (any
//! page may make one; no audio starts), so the gesture only starts the
//! sound. A play opened from song select takes
//! the context ([`hand_over`]), running, to ready its music before Start.

use std::cell::{Cell, RefCell};

use gloo::timers::callback::Timeout;
use web_sys::AudioBuffer;

use crate::songs::{ManifestEntry, load_chart, load_preview_music};
use crate::web::audio::WebAudio;
use ddi_platform::SoundId;
use ddi_ui::state::sound_check::{Heard, Wait};

/// The rate a preview decodes at before there is a context (the usual
/// output's, and Opus's own): a context at another rate resamples it as
/// it plays.
const OFFLINE_RATE: f32 = 48_000.0;

/// A song's music, read, not decoded yet.
struct Fetched {
    load: u64,
    entry: ManifestEntry,
    bytes: Vec<u8>,
    target: ddi_platform::mp3::Target,
}

/// A song's preview, decoded: what of it is played, and no more.
#[derive(Clone)]
struct Preview {
    id: String,
    buffer: AudioBuffer,
    /// Where in `buffer` it starts, seconds, and how long it plays.
    at: f64,
    length: f64,
    /// The song's second it starts at, and its file's length (for tests).
    from: f64,
    duration: f64,
}

#[derive(Default)]
struct State {
    audio: Option<WebAudio>,
    /// The wait for what `audio` says of its output ([`output`]).
    wait: Wait,
    /// The song wanted, and loads told apart.
    wanted: Option<ManifestEntry>,
    load: u64,
    timer: Option<Timeout>,
    /// The decoded preview, kept for its loops, and whether it plays.
    preview: Option<Preview>,
    playing: bool,
    /// Read before there was a context (no gesture yet) where the browser
    /// has no `OfflineAudioContext`: decoded at the first one, at once.
    fetched: Option<Fetched>,
    /// The song whose music could not be read, and its load: read again
    /// at the next gesture (the network may be back).
    failed: Option<(u64, ManifestEntry)>,
    volume: f32,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State {
        volume: ddi_ui::state::settings::DEFAULT_VOLUME,
        ..State::default()
    });
}

/// In a gesture's handler: the context made, or resumed.
pub(crate) fn gesture() {
    let made = STATE.with(|s| {
        let mut s = s.borrow_mut();
        match &s.audio {
            Some(a) => {
                a.resume_now();
                false
            }
            None => match WebAudio::new() {
                Ok(a) => {
                    a.resume_now();
                    a.set_master_volume(s.volume);
                    s.audio = Some(a);
                    s.wait = Wait::default();
                    true
                }
                Err(_) => false,
            },
        }
    });
    // A read that failed is tried again.
    let failed = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let load = s.load;
        s.failed.take().filter(|(l, _)| *l == load)
    });
    if let Some((load, entry)) = failed {
        wasm_bindgen_futures::spawn_local(fetch(entry, load));
    }
    if made {
        // The song selected before there was a context: read already, it
        // decodes now (a read still going on, or the settle's wait, find
        // the context themselves).
        let fetched = STATE.with(|s| {
            let mut s = s.borrow_mut();
            let load = s.load;
            s.fetched.take().filter(|f| f.load == load)
        });
        if let Some(f) = fetched
            && let Some(decoder) = STATE.with(|s| s.borrow().audio.as_ref().map(WebAudio::decoder))
        {
            wasm_bindgen_futures::spawn_local(decode(decoder, f));
            return;
        }
    }
    // A preview that waited for the context (decoded before it, offline,
    // or while it was held back) starts now, in this handler (the context
    // resumes with it).
    if waiting() {
        play(true);
    }
}

/// Whether the decoded preview waits to be started: none plays, and none
/// is about to again.
fn waiting() -> bool {
    STATE.with(|s| {
        let s = s.borrow();
        !s.playing && s.timer.is_none() && s.preview.is_some()
    })
}

/// What the page's context says of its output, for [`output`]'s wait.
fn heard(audio: &WebAudio) -> Heard {
    // Absent in a browser that has no such report.
    let reports = js_sys::Reflect::get(audio.context(), &"outputLatency".into())
        .is_ok_and(|v| v.as_f64().is_some_and(f64::is_finite));
    Heard {
        running: audio.running(),
        delay: reports.then(|| audio.output_latency()),
    }
}

/// The output the context made in this gesture ([`gesture`]) plays on,
/// once it runs and says its latency (a moment; what one context does not
/// do is not waited for at every press, [`Wait`]); `None` where none runs.
pub(crate) async fn output() -> Option<ddi_platform::DeviceFingerprint> {
    crate::web::audio::until_latency(|| {
        STATE.with(|s| {
            let s = s.borrow();
            s.wait.over(s.audio.as_ref().map(heard))
        })
    })
    .await;
    STATE.with(|s| {
        let s = &mut *s.borrow_mut();
        s.wait.ended(s.audio.as_ref().map(heard));
        s.audio
            .as_ref()
            .filter(|a| a.running())
            .map(WebAudio::fingerprint)
    })
}

pub(crate) fn set_volume(volume: f32) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.volume = volume;
        if let Some(a) = &s.audio {
            a.set_master_volume(volume);
        }
    });
}

/// The song selected now (`None`: none): what plays changes after a
/// moment.
pub(crate) fn select(entry: Option<ManifestEntry>) {
    let same = STATE.with(|s| {
        let s = s.borrow();
        s.wanted.as_ref().map(|e| &e.id) == entry.as_ref().map(|e| &e.id)
    });
    if same {
        return;
    }
    stop();
    let load = STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.wanted = entry.clone();
        s.load += 1;
        s.preview = None;
        s.load
    });
    let Some(entry) = entry else {
        return;
    };
    let timer = Timeout::new(ddi_session::preview::SETTLE_MS, move || {
        STATE.with(|s| s.borrow_mut().timer = None);
        wasm_bindgen_futures::spawn_local(fetch(entry, load));
    });
    STATE.with(|s| s.borrow_mut().timer = Some(timer));
}

/// Stops what plays (the page goes, an import starts): the preview,
/// not the announcer's line.
pub(crate) fn stop() {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.timer = None;
        s.playing = false;
        if let Some(a) = s.audio.as_mut() {
            a.stop_music();
        }
    });
}

/// What a play opening from song select stops ([`hand_over`]): the
/// preview, and the intro still speaking (the announcer studio's scenes
/// on song select, which keep the context).
pub(crate) fn hush() {
    stop();
    STATE.with(|s| {
        if let Some(a) = s.borrow_mut().audio.as_mut() {
            a.stop_all();
        }
    });
}

/// Speaks `buffer` at `share` of the music's volume on song select's
/// context, running or about to (made in the press that showed it):
/// the announcer studio's scenes. Its length, if it was scheduled.
pub(crate) fn speak_staged(buffer: &AudioBuffer, share: f32) -> Option<f64> {
    use ddi_platform::AudioBackend;
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        let a = s.audio.as_mut()?;
        let at = a.context().current_time() + 0.02;
        a.play_voice(buffer, at, share).ok()?;
        Some(buffer.duration())
    })
}

/// `channels` at `rate` as a buffer of song select's context (`None`:
/// none yet).
pub(crate) fn make_buffer(channels: Vec<Vec<f32>>, rate: u32) -> Option<AudioBuffer> {
    use ddi_platform::AudioBackend;
    STATE.with(|s| {
        s.borrow()
            .audio
            .as_ref()?
            .buffer_from_pcm(channels, f64::from(rate))
            .ok()
    })
}

/// Speaks an announcer's `buffer` now at `share` of the music's volume
/// `volume`: on song select's context where it runs (its master at the
/// music's volume), else on the one a play took from it
/// ([`hand_over`]; at full volume): its sound, where it was spoken.
pub(crate) fn speak(buffer: &AudioBuffer, share: f32, volume: f32) -> Option<SoundId> {
    use ddi_platform::AudioBackend;
    let here = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let a = s.audio.as_mut().filter(|a| a.running())?;
        let at = a.context().current_time() + 0.02;
        Some(a.play_voice(buffer, at, share).ok().map(|id| (id, true)))
    });
    let spoken = here.unwrap_or_else(|| {
        crate::web::audio::with_kept_for_play(|a| {
            let at = a.context().current_time() + 0.02;
            a.play_voice(buffer, at, volume * share)
                .ok()
                .map(|id| (id, false))
        })
        .flatten()
    });
    SPOKEN_ON.with(|o| o.set(spoken));
    spoken.map(|(id, _)| id)
}

thread_local! {
    /// The context song select's last line was spoken on: its sound, and
    /// whether it was song select's own (else the one kept for a play).
    static SPOKEN_ON: Cell<Option<(SoundId, bool)>> = const { Cell::new(None) };
}

/// Song select's line `id` faded out over `seconds` (the start's comment
/// cutting the intro, round S2a), on the context it was spoken on.
pub(crate) fn cut(id: SoundId, seconds: f64) {
    use ddi_platform::AudioBackend;
    let Some((spoken, here)) = SPOKEN_ON.with(Cell::get).filter(|(s, _)| *s == id) else {
        return;
    };
    if here {
        STATE.with(|s| {
            if let Some(a) = s.borrow_mut().audio.as_mut() {
                a.stop(spoken, seconds);
            }
        });
    } else {
        crate::web::audio::with_kept_for_play(|a| a.stop(spoken, seconds));
    }
}

/// A play opens: the page's context for it, running (made or resumed in
/// this gesture, `in_gesture`, or running since an earlier one: a pad's
/// press); `None` where none may start. Song select makes another when it
/// shows again ([`arrive`]).
pub(crate) fn hand_over(in_gesture: bool) -> Option<WebAudio> {
    stop();
    let audio = STATE.with(|s| {
        let mut s = s.borrow_mut();
        if s.audio.as_ref().is_some_and(|a| in_gesture || a.running()) {
            s.audio.take()
        } else {
            None
        }
    });
    let mut audio = match audio {
        Some(a) => Some(a),
        None if in_gesture => WebAudio::new().ok(),
        None => None,
    }?;
    // The intro still speaking fades out as a cut does (the chosen
    // song's comment comes; round S2a): stopped at once, it clicked.
    audio.stop_music();
    audio.fade_voices(ddi_session::announcer::CUT_FADE);
    audio.resume_now();
    // A play's master is at full volume (its sounds have their own).
    audio.set_master_volume(1.0);
    Some(audio)
}

/// The page went: nothing plays; the context is kept, suspended, for the
/// next time song select shows ([`arrive`]).
pub(crate) fn close() {
    stop();
    STATE.with(|s| {
        let s = &mut *s.borrow_mut();
        s.wanted = None;
        s.preview = None;
        // A decode in flight ends (its worker with it) and keeps nothing.
        s.load += 1;
        // A song read for a gesture that never came: not kept.
        s.fetched = None;
        s.failed = None;
        if let Some(a) = &s.audio {
            // It may have run only after a wait for it ([`output`]). One
            // that never ran is not waited for again, whoever holds it back.
            if a.running() {
                s.wait.ran_after_all();
            }
            a.suspend_now();
        }
    });
}

/// Song select shows: where the browser lets audio start now (the
/// results' Enter that came here counted: Chrome, Firefox), the context
/// is made or the one kept is resumed, so the selected song's preview
/// plays without another input; elsewhere the next gesture does it
/// ([`gesture`]), never asked before (Firefox would refuse, and say so).
pub(crate) fn arrive() {
    if crate::web::autoplay::may_start() {
        gesture();
    }
}

async fn fetch(entry: ManifestEntry, load: u64) {
    let current = || STATE.with(|s| s.borrow().load == load);
    let (music, chart) = futures_join(load_preview_music(&entry), load_chart(&entry.id)).await;
    if !current() {
        return;
    }
    let bytes = match music {
        Ok(b) => b,
        Err(e) => {
            ddi_log::warn!(
                target: "ddi::audio",
                error = %ddi_session::said::js_error(&e),
                "song select's preview music was not read"
            );
            STATE.with(|s| s.borrow_mut().failed = Some((load, entry.clone())));
            return;
        }
    };
    // A work's MP3 where Chrome's decode has it (by its stored chart's
    // extension when the chart did not load).
    let target = chart.as_ref().map_or_else(
        |_| ddi_session::music_target_of(&entry),
        ddi_session::music_target,
    );
    let fetched = Fetched {
        load,
        entry,
        bytes,
        target,
    };
    // No context yet (no gesture): decoded offline now, so the first
    // gesture only starts it; without an offline context, kept for the
    // first gesture, which decodes it at once ([`gesture`]).
    let decoder = STATE
        .with(|s| s.borrow().audio.as_ref().map(WebAudio::decoder))
        .or_else(|| crate::web::audio::AudioDecoder::offline(OFFLINE_RATE));
    let Some(decoder) = decoder else {
        STATE.with(|s| s.borrow_mut().fetched = Some(fetched));
        return;
    };
    decode(decoder, fetched).await;
}

/// Decodes what was read; plays it when the context runs.
async fn decode(decoder: crate::web::audio::AudioDecoder, f: Fetched) {
    let current = || STATE.with(|s| s.borrow().load == f.load);
    // Running already, or allowed to: decoding waits for it (a context
    // the browser holds back decodes as well, and plays at the gesture).
    if crate::web::autoplay::may_start() {
        decoder.resume().await;
        // The player moved on in that wait (a context held back for long):
        // a song left is not decoded for nothing.
        if !current() {
            return;
        }
    }
    // The MP3 alignment stops when the player moved on.
    let buffer = match decoder.decode_while(&f.bytes, f.target, current).await {
        Ok(b) => b,
        // Given up because the player moved on: nothing to say.
        Err(_) if !current() => return,
        Err(e) => {
            ddi_log::warn!(
                target: "ddi::audio",
                error = %ddi_session::said::js_error(&e),
                "song select's preview music was not decoded"
            );
            return;
        }
    };
    if !current() {
        return;
    }
    // Made before the state is borrowed: memory may be short, and what the
    // browser throws then would leave it borrowed for good.
    let preview = preview_of(&f.entry, buffer, &decoder);
    STATE.with(|s| s.borrow_mut().preview = Some(preview));
    // Decoded offline while a gesture made the context: it plays once that
    // runs.
    if crate::web::autoplay::may_start()
        && let Some(live) = STATE.with(|s| s.borrow().audio.as_ref().map(WebAudio::decoder))
    {
        live.resume().await;
        if !current() {
            return;
        }
    }
    // Unless a gesture in that wait started it already ([`gesture`]): it
    // would sound twice over itself.
    if waiting() {
        replay();
    }
}

/// The preview of `entry`, whose music (or file for it) is `song`: the
/// part it plays, for as many loops as it is selected.
fn preview_of(
    entry: &ManifestEntry,
    song: AudioBuffer,
    decoder: &crate::web::audio::AudioDecoder,
) -> Preview {
    let duration = song.duration();
    // A separate preview file (`#PREVIEW`) from its start, else the
    // music's sample.
    let (from, length) = if entry.preview.is_some() {
        let length = ddi_session::preview::file_length(entry.preview_length);
        (0.0, length.min(duration))
    } else {
        let from = ddi_session::preview::start(entry.preview_start, duration);
        (from, ddi_session::preview::length(entry.preview_length))
    };
    let (buffer, at) = decoder.part(&song, from, length).unwrap_or((song, from));
    Preview {
        id: entry.id.clone(),
        buffer,
        at,
        length,
        from,
        duration,
    }
}

/// Waits for both.
async fn futures_join<A, B>(
    a: impl std::future::Future<Output = A>,
    b: impl std::future::Future<Output = B>,
) -> (A, B) {
    // Sequential is enough: the chart is small and read from the same
    // place.
    let a = a.await;
    let b = b.await;
    (a, b)
}

/// Plays the decoded preview from its start, and again when it ends.
fn replay() {
    play(false);
}

/// [`replay`]; `in_gesture`: inside a gesture's handler, whose resume
/// lets the context run (it may not say so yet).
fn play(in_gesture: bool) {
    let played = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let preview = s.preview.clone()?;
        let volume = s.volume;
        let audio = s.audio.as_mut()?;
        if !audio.running() && !in_gesture {
            // Waits for a gesture ([`gesture`]).
            return None;
        }
        let Preview { at, length, .. } = preview;
        audio
            .play_preview(&preview.buffer, at, length, volume)
            .ok()?;
        s.playing = true;
        Some((s.load, length))
    });
    let Some((load, length)) = played else {
        return;
    };
    // Again once it is over (a pause between, as cabinets do).
    let timer = Timeout::new(ddi_session::preview::again(length), move || {
        let again = STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.timer = None;
            s.load == load
        });
        if again {
            STATE.with(|s| s.borrow_mut().playing = false);
            replay();
        }
    });
    STATE.with(|s| s.borrow_mut().timer = Some(timer));
}

/// A preview playing: its song, and from, length and its file's length.
pub(crate) type PlayingWindow = (String, [f64; 3]);

/// For the debug state: the song playing (from, length and its file's
/// length), and whether the context runs.
pub(crate) fn status() -> (Option<String>, Option<PlayingWindow>, bool) {
    STATE.with(|s| {
        let s = s.borrow();
        (
            s.wanted.as_ref().map(|e| e.id.clone()),
            (s.preview.as_ref().filter(|_| s.playing))
                .map(|p| (p.id.clone(), [p.from, p.length, p.duration])),
            s.audio.as_ref().is_some_and(WebAudio::running),
        )
    })
}
