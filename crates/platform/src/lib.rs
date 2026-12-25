//! Platform traits and plain data types shared by the engine and the shells.
//!
//! The engine never sees `AudioContext`, DOM events or OS handles; it gets
//! [`ClockSample`]s and [`RawInput`]s. Web and desktop shells implement
//! these; the play session (`ddi-session`) runs on them.
//!
//! See the main plan's §3.5.

/// Seconds on the host's monotonic clock (`performance.now()/1000` on web,
/// `Instant` since app start natively).
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct HostTime(pub f64);

/// One reading that pairs the audio clock with the host clock.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClockSample {
    /// `AudioContext.currentTime` equivalent: seconds of audio that have been
    /// handed to the output path.
    pub context_time: f64,
    /// Host time at which `context_time` was (estimated to be) current.
    pub host_time: HostTime,
    /// Estimated seconds between `context_time` and the sound leaving the
    /// speakers. Zero when unknown.
    pub output_latency: f64,
}

/// A device-level button or key edge.
#[derive(Clone, Debug, PartialEq)]
pub struct RawInput {
    pub device: DeviceId,
    /// `KeyboardEvent.code` for keyboards, a [`gamepad::Control`] string for
    /// gamepads (`button:3`, `axis:1-`, `hat:9:up`), `lane:<n>` for touch.
    pub control: String,
    pub pressed: bool,
    pub host_time: HostTime,
    /// Which of several devices sharing one [`DeviceId`] sent the edge (two
    /// identical pads report the same `Gamepad.id`; this is the pad's
    /// `Gamepad.index`). 0 for the keyboard and touch.
    pub slot: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DeviceId {
    Keyboard,
    /// A gamepad by its description (`Gamepad.id` on the web), which stays
    /// the same across sessions; identical pads share it.
    Gamepad(String),
    Touch,
    Other(String),
}

pub type SoundId = u32;

/// Audio playback and the audio clock: what a play session needs of Web
/// Audio (plan `desktop`, section 1, "AudioBackend grows"). Times
/// are the backend's context time (`AudioContext.currentTime`'s timeline).
pub trait AudioBackend {
    type Buffer;
    type Error: core::fmt::Debug;

    /// The output's sample rate.
    fn sample_rate(&self) -> f64;
    /// Ramps the master gain linearly to `to` over `seconds`: from context
    /// time `at`, where it is set to `from` first (a fade-in from 0, a
    /// fade-out from 1); or, with `at` `None`, from now and the value it
    /// has now, what was scheduled after now cancelled (the fail's fade).
    fn master_ramp(&mut self, from: Option<f32>, to: f32, at: Option<f64>, seconds: f64);
    /// Moves playing sound `id`'s own gain (its [`Self::play`]'s `volume`)
    /// from what it is now to `volume` over `seconds`, a ramp without a
    /// click; nothing for a sound that ended. A play's music when the
    /// player changes its volume: nothing about when it is heard changes.
    fn set_volume(&mut self, id: SoundId, volume: f32, seconds: f64);
    /// Fades playing (or scheduled) sound `id` out over `seconds` from
    /// now, then stops it: the announcer's cut (plan `announcer-revamp`,
    /// section 2.3), never a click. Nothing for a sound that ended. The
    /// default only fades it (its sound runs on silent to its end); the
    /// shells free it at the fade's end.
    fn stop(&mut self, id: SoundId, seconds: f64) {
        self.set_volume(id, 0.0, seconds);
    }
    /// Stops every sound playing or scheduled.
    fn stop_all(&mut self);
    /// Stops every sound but the voice's ([`Self::play_voice`]): a
    /// fail's hold over, the line it said goes on into the results.
    fn stop_music(&mut self);
    /// Whether sound runs (not suspended, interrupted or gone).
    fn running(&self) -> bool;
    /// A buffer from planar PCM at `rate` (calibration's click track).
    fn buffer_from_pcm(
        &self,
        channels: Vec<Vec<f32>>,
        rate: f64,
    ) -> Result<Self::Buffer, Self::Error>;
    /// The output path's identity, once it is known.
    fn fingerprint(&self) -> Option<DeviceFingerprint>;

    /// Current reading of the audio and host clocks.
    fn now(&self) -> ClockSample;
    /// Schedule `buffer` to start at `start_at_context_time`, from `offset`
    /// seconds into the sound. What the shells rely on:
    ///
    /// - `offset` is on the song's timeline: a buffer with a lead (an
    ///   MP3 the web lined up with StepMania's decode, or Chrome's for a
    ///   work; main plan decision 46) is heard that much later than its
    ///   samples say, so `offset` 0 is the lead's start, not the first
    ///   sample (a negative lead starts further in);
    /// - a negative `offset` counts as 0;
    /// - a start in the past plays at once, from `offset` (not from where
    ///   it would be by now).
    fn play(
        &mut self,
        buffer: &Self::Buffer,
        start_at_context_time: f64,
        offset: f64,
        volume: f32,
    ) -> Result<SoundId, Self::Error>;
    /// The sound's length on the song's timeline: its samples' plus its
    /// lead (see [`Self::play`]).
    fn duration(&self, buffer: &Self::Buffer) -> f64;
    /// Plays `buffer` from its start at `start_at_context_time` (at once
    /// if past) on the voice's bus: the announcer
    /// (plan `announcers`, step 3), which the master's ramps
    /// leave alone (a fail's fade must not take `gameplay failed` with
    /// the music) but which [`Self::stop_all`] stops and the master's
    /// volume (a preview's, desktop's `--volume`) scales.
    fn play_voice(
        &mut self,
        buffer: &Self::Buffer,
        start_at_context_time: f64,
        volume: f32,
    ) -> Result<SoundId, Self::Error>;
}

/// Polled source of input edges.
pub trait InputSource {
    fn poll(&mut self, out: &mut Vec<RawInput>);
}

/// An identity for the audio output path or the display the game is shown
/// on. On the web it is derived from observable features (latencies, sample
/// rate, screen geometry); a native shell derives it from the real device
/// id. Offsets are stored per `id`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeviceFingerprint {
    /// Stable key, e.g. `audio:48000:5:170` or `display:1512x982@2`.
    pub id: String,
    /// What the device is, for the screens to word ([`DeviceFacts`]).
    pub facts: DeviceFacts,
}

impl DeviceFingerprint {
    /// The device `id`, what it is `facts` (a description alone, from
    /// text: a test's).
    pub fn new(id: impl Into<String>, facts: impl Into<DeviceFacts>) -> DeviceFingerprint {
        DeviceFingerprint {
            id: id.into(),
            facts: facts.into(),
        }
    }

    /// The device in English, for logs and the play history's record
    /// ([`DeviceFacts::describe`]; the screens word its facts).
    pub fn label(&self) -> String {
        self.facts.describe()
    }
}

/// The audio path and display a session runs on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceProfile {
    pub audio: DeviceFingerprint,
    pub display: DeviceFingerprint,
}

pub mod browser;
#[cfg(feature = "decode")]
pub mod decode;
pub mod devices;
pub mod diagnostics;
pub use devices::{AudioLink, DeviceFacts};
#[cfg(feature = "decode-all")]
pub mod decode_all;
pub mod gamepad;
pub mod history;
pub mod mp3;
pub mod ogg_opus;
#[cfg(feature = "opus")]
pub mod opus;
pub mod profile;
pub mod services;
pub mod steady;
pub mod storage;
pub mod video;
pub mod wav;
pub mod web_clock;
