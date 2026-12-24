//! Sound on desktop (plan `desktop`, section 1 and step 7.2):
//! the default output device through cpal, our own [`mixer`] in its
//! callback, the [`clock`] the timing model trusts, and a [`decoder`]
//! thread.
//!
//! [`Audio`] is the backend: `ddi_platform::AudioBackend` (the clock,
//! voices started at a context time) and, as inherent methods named as
//! the trait will name them when step 7.1 grows it, what the play session
//! uses Web Audio for: the sample rate, the master volume and its ramps,
//! stopping everything, whether sound runs, buffers from PCM, the
//! device's fingerprint.
//!
//! Times are the web's: `context_time` is the stream's timeline in
//! seconds (`currentTime`), sounds start on a frame of it, and
//! [`Audio::now`] pairs it with host time as `getOutputTimestamp` does.
//! The stream opens at the device's own rate (decoders resample to it),
//! `f32` where offered, with a 256-frame buffer where the device allows
//! one (about 5 ms). Without a device (CI) nothing sounds and the clock
//! is the host's.
//!
//! When the device goes (unplugged) or, outside macOS, the default
//! output changes, the stream is opened again on the new default within
//! a second ([`Audio::tick`]); its timeline goes on from where the old
//! one was. Sounds playing then stop (song select's preview starts
//! again). On macOS the system moves the stream itself and only the
//! latencies are read again.
//!
//! That is where the player leaves the output to the system. An output
//! chosen by hand (`Settings::sound_output`, read here and handed by no
//! caller) is opened by its id instead, and a change of the system's
//! default is nothing to it. While it is not there, sound is on the
//! system's default, the choice kept. The menus' output, and a start
//! prompt's, move back to it once it is there ([`Audio::follow`]); a
//! play's never moves to it while it runs ([`Audio::hold`]): the next
//! play opens it. A play whose output goes is interrupted, as ever, the
//! timeline going on on the system's default.

pub mod clock;
pub mod decoder;
pub mod hal;
pub mod mixer;
pub mod outputs;
#[cfg(test)]
pub(crate) mod outputs_tests;

use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, StreamTrait};
use ddi_platform::diagnostics::Delay;
use ddi_platform::{AudioBackend, ClockSample, DeviceFingerprint, SoundId};
use ddi_ui::state::settings::{Settings, SoundOutput, SoundOutputs};

use self::clock::{Callback, ClockMath, Published, Reading, Timebase};
use self::mixer::{Command, Mixer, Voice};
pub use self::mixer::{Event, Pcm, Sound};
use self::outputs::{Cpal, Look, On, Opened, Refusal, System, device_name};

/// The buffer asked for, frames (about 5 ms at 48 kHz).
const BUFFER_FRAMES: u32 = 256;
/// Commands in flight to the audio thread.
const RING: usize = 256;
/// Voices handed back. The main thread empties this ring before every
/// command it sends, so it never holds more than the voices that exist
/// (those in the command ring, at most [`RING`], and the mixer's, at most
/// [`mixer::MAX_VOICES`]): it cannot fill, and the audio thread never
/// frees a voice.
const RETURNED: usize = RING + mixer::MAX_VOICES + 64;
/// Frames mixed at a time in the callback (its scratch buffer).
const SCRATCH: usize = 4096;
/// The master volume's smoothing (Web Audio's `setTargetAtTime(…, 0.015)`).
const MASTER_TAU: f64 = 0.015;
/// How often [`Audio::tick`] looks at the device.
const CHECK: Duration = Duration::from_secs(1);
/// How many checks from one look for a chosen output that is not there to
/// the next, and how many after it was there and would not open.
const LOOK_AGAIN: u32 = 3;
const REFUSED_AGAIN: u32 = 60;

/// What the audio thread shares with the others.
#[derive(Debug, Default)]
struct Shared {
    published: Published,
    /// CoreAudio's device and stream latency, nanoseconds; -1: unknown.
    hal_ns: AtomicI64,
    /// The stream failed (the device went, the host or the stream is
    /// gone): open it again.
    failed: AtomicBool,
    /// Underruns and overloads the host reported (cpal's `Xrun`); the
    /// stream goes on.
    xruns: AtomicU64,
    /// Other errors that need nothing done (busy, unsupported…).
    other_errors: AtomicU64,
    /// Voices the return ring had no room for (never, by its size),
    /// leaked rather than freed on the audio thread.
    leaked: AtomicU64,
    /// The system moved the stream to another device (macOS).
    rerouted: AtomicBool,
    /// Host nanoseconds of the last callback, and how many there were.
    last_entry: AtomicU64,
    callbacks: AtomicU64,
    /// The loudest sample since read ([`Audio::take_peak`]), `f32` bits
    /// (the web's output meter: "no sound" told apart).
    peak: AtomicU64,
}

/// The open stream.
pub(crate) struct Live {
    /// `None`: a test's, on no device.
    _stream: Option<cpal::Stream>,
    rate: u32,
    channels: u16,
    /// The buffer asked for (`None`: the device's default).
    buffer: Option<u32>,
    host: &'static str,
    device: String,
    commands: rtrb::Producer<Command>,
    returned: rtrb::Consumer<Box<Voice>>,
    shared: Arc<Shared>,
    timebase: Timebase,
}

/// What a stream is, for the record.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamInfo {
    pub host: String,
    pub device: String,
    pub rate: u32,
    pub channels: u16,
    pub buffer: Option<u32>,
    /// `true`: heard times from CoreAudio's host time and the HAL's
    /// latencies; `false`: cpal's `playback`, anchored.
    pub host_clock: bool,
    pub hal: Option<hal::Latency>,
}

/// The desktop's audio backend.
pub struct Audio {
    live: Option<Live>,
    next_id: SoundId,
    master: f32,
    hal: Option<hal::Latency>,
    /// When [`Audio::tick`] last looked at the device; `None`: due now.
    checked: Option<Instant>,
    /// Why there is no stream, when there is none.
    pub error: Option<String>,
    /// Commands dropped because the ring was full (never, in practice).
    pub dropped: u64,
    /// The timeline as last read: what the clock goes on from while no
    /// stream gives readings (none open, or a new one not yet called), so
    /// `context_time` never jumps when a stream reopens.
    timeline: Cell<Reading>,
    /// Underruns of streams closed since (added to the open one's).
    xruns_before: u64,
    /// What opens its device; `None`: it never opens one
    /// ([`Audio::silent`]), tests staying off the machine's sound.
    system: Option<Arc<dyn System>>,
    /// The output the player chose, as it was last read (`None`: the
    /// system's default), and the one the stream is on.
    choice: Option<SoundOutput>,
    on: On,
    /// It moves to where the choice says as that changes or comes back
    /// ([`Audio::follow`]).
    follows: bool,
    /// Not now, a play runs ([`Audio::set_quiet`]).
    quiet: bool,
    /// The chosen output looked for on a thread, and the checks left
    /// before it is looked for again.
    looking: Option<std::sync::mpsc::Receiver<Look>>,
    wait: u32,
    /// An output is chosen and sound is on the system's default instead.
    away: bool,
    /// The outputs said to be there and not open, by why, since sound was
    /// last where it belongs ([`Audio::tell_refused`]).
    refused: Vec<Refusal>,
    /// Plays with no device ([`Audio::headless`]): running, silent, its
    /// timeline the host clock's (or `clock`'s).
    headless: bool,
    /// Where the host clock is read (`crate::clock::now_ns`, or a test's).
    clock: Option<HostClock>,
    /// Its device being opened on a thread ([`Audio::deferred`]), taken
    /// by [`Audio::tick`].
    opening: Option<std::sync::mpsc::Receiver<Opened>>,
}

/// The output chosen in the settings now: the one place it is read.
fn chosen() -> Option<SoundOutput> {
    Settings::cached().sound_output
}

/// No device is opened by this process ([`set_headless`]).
static HEADLESS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// From now on every [`Audio::new`] is [`Audio::headless`]: no sound
/// device is opened (`--silent`), plays run on the host clock.
pub fn set_headless(on: bool) {
    HEADLESS.store(on, Ordering::Relaxed);
}

/// A host clock in nanoseconds, from any thread (a test's fake one).
pub type HostClock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// The clock every [`Audio::new`] runs on under [`set_headless`]
/// (`None`: the host's).
static HEADLESS_CLOCK: std::sync::Mutex<Option<HostClock>> = std::sync::Mutex::new(None);

/// Under [`set_headless`], [`Audio::new`] runs on `clock` (a test's fake
/// one) from now on.
pub fn set_headless_clock(clock: Option<HostClock>) {
    if let Ok(mut c) = HEADLESS_CLOCK.lock() {
        *c = clock;
    }
}

impl Audio {
    /// Opens the output chosen, else the default, at master volume
    /// `master` (none under [`set_headless`]: [`Audio::headless`]
    /// instead).
    pub fn new(master: f32) -> Audio {
        if HEADLESS.load(Ordering::Relaxed) {
            let clock = HEADLESS_CLOCK.lock().ok().and_then(|c| c.clone());
            return Audio::headless(master, clock);
        }
        Audio::on_system(master, Arc::new(Cpal))
    }

    /// [`Audio::new`] on `system`'s outputs.
    fn on_system(master: f32, system: Arc<dyn System>) -> Audio {
        let mut audio = Audio::closed(master, system);
        audio.reopen();
        audio
    }

    /// An output of `system`'s, not opened yet.
    fn closed(master: f32, system: Arc<dyn System>) -> Audio {
        let mut audio = Audio::silent(master);
        audio.error = None;
        audio.system = Some(system);
        audio.choice = chosen();
        audio
    }

    /// [`Audio::new`] with its device opened on a thread (round DS-A:
    /// 0.6 s on this Mac, before the window). The same device, opened by
    /// the same call with the same readings ([`Audio::reopen`]'s), only
    /// not on the window's thread; until [`Audio::tick`] takes it in it is
    /// silent and not running (no fingerprint, so no device profile is
    /// kept for it). Under [`set_headless`], [`Audio::new`]'s at once.
    /// TESTS ONLY: `crate::boot::hold`'s `Sound` holds it back.
    pub fn deferred(master: f32) -> Audio {
        if HEADLESS.load(Ordering::Relaxed) {
            return Audio::new(master);
        }
        let system: Arc<dyn System> = Arc::new(Cpal);
        let mut audio = Audio::closed(master, system.clone());
        audio.error = Some("being opened".into());
        let now = AudioBackend::now(&audio);
        let gain = audio.master;
        let choice = audio.choice.clone();
        let opening = crate::os::thread("ddi-sound-open", move || {
            let opened = crate::start_log::span("sound device opened (on its thread)", || {
                outputs::open_wanted(&*system, choice.as_ref(), gain, now)
            });
            crate::boot::hold::wait(crate::boot::hold::Step::Sound);
            opened
        });
        match opening {
            Ok(rx) => audio.opening = Some(rx),
            Err(_) => audio.reopen(),
        }
        audio
    }

    /// TESTS ONLY: a silent output being opened, as [`Audio::deferred`]'s
    /// is, until the closure returned is called (then silent, never
    /// opened: no device is touched).
    pub fn opening_for_tests(master: f32) -> (Audio, impl FnOnce()) {
        let mut audio = Audio::silent(master);
        let (tx, rx) = std::sync::mpsc::channel::<Opened>();
        audio.opening = Some(rx);
        (audio, move || {
            let _ = tx.send(Opened {
                on: On::Default,
                hal: None,
                live: Err("no output (a test's)".into()),
                refused: None,
            });
        })
    }

    /// Whether the device is still being opened ([`Audio::deferred`]).
    pub fn pending(&self) -> bool {
        self.opening.is_some()
    }

    /// The device [`Audio::deferred`] opened, taken in once it is.
    fn take_opened(&mut self) -> bool {
        let Some(rx) = &self.opening else {
            return false;
        };
        let opened = match rx.try_recv() {
            Ok(o) => o,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Opened {
                on: On::Default,
                hal: None,
                live: Err("the sound device's thread ended".into()),
                refused: None,
            },
        };
        self.opening = None;
        self.take_in(opened);
        true
    }

    /// An output opened is the one sound is on from here.
    fn take_in(&mut self, o: Opened) {
        self.tell_refused(o.refused);
        self.on = o.on;
        self.hal = o.hal;
        self.opened(o.live);
        self.checked = Some(Instant::now());
        self.tell_away();
        if self.live.is_some() && self.on == On::of(self.choice.as_ref()) {
            self.refused.clear();
        }
    }

    /// Outputs that are there and would not open, each said once: tried
    /// again every second while nothing opens, and every minute beside a
    /// default that plays, they are said again only for another reason, or
    /// once sound was where it belongs meanwhile.
    fn tell_refused(&mut self, refused: impl IntoIterator<Item = Refusal>) {
        for r in refused {
            if self.refused.contains(&r) {
                continue;
            }
            outputs::tell_refused(&r);
            self.refused.retain(|(on, _)| *on != r.0);
            self.refused.push(r);
        }
    }

    /// Whether sound is away from the chosen output, said once as that
    /// begins, by no name.
    fn tell_away(&mut self) {
        let away = self.choice.is_some() && self.on == On::Default;
        if away && !self.away {
            ddi_log::info!(target: "ddi::audio", "the chosen sound output is not used: the system's default is, until it can be");
        }
        self.away = away;
    }

    /// From now on it moves to where the player's choice says, as the
    /// choice changes and as the chosen output comes back (the menus'
    /// output, a start prompt's): looked for and opened on a thread, the
    /// old stream playing meanwhile, taken in by [`Audio::tick`].
    pub fn follow(&mut self) {
        self.follows = true;
    }

    /// From now on it stays on the output it is on (a play's as it
    /// starts): it only ever leaves one that is gone, for the system's
    /// default. One not open yet still opens where the choice says.
    pub fn hold(&mut self) {
        self.follows = false;
        self.looking = None;
        // A choice taken up by the look let go: sound is away from it.
        if self.live.is_some() {
            self.tell_away();
        }
    }

    /// While a play runs (`on`), the menus' output looks for nothing and
    /// moves nowhere: no device is opened beside the play's. One being
    /// opened as the play starts is let go, its stream closed (here, or on
    /// its thread where it is still at it; either may), and looked for
    /// again after the play.
    pub fn set_quiet(&mut self, on: bool) {
        self.quiet = on;
        if on && self.looking.take().is_some() {
            self.wait = 0;
        }
    }

    /// Whether an output is chosen by hand.
    pub fn has_choice(&self) -> bool {
        self.choice.is_some()
    }

    /// The settings were changed: where they choose another output now,
    /// it is looked for at the next [`Audio::tick`].
    pub fn settings_changed(&mut self) {
        if self.follows && self.system.is_some() && chosen() != self.choice {
            self.checked = None;
        }
    }

    /// What lists the outputs for Settings, on a thread of the caller's;
    /// `None` where no device is ever opened.
    pub fn lister(&self) -> Option<impl FnOnce() -> Result<SoundOutputs, String> + Send + use<>> {
        let system = self.system.clone()?;
        Some(move || system.list())
    }

    /// Whether the chosen output is being looked for on a thread.
    pub fn looking(&self) -> bool {
        self.looking.is_some()
    }

    /// Starts to look for where sound belongs, where it is elsewhere: at
    /// once for a new choice, every few checks for an output away.
    fn look(&mut self) {
        if !self.follows || self.quiet || self.looking.is_some() {
            return;
        }
        let Some(system) = self.system.clone() else {
            return;
        };
        let choice = chosen();
        if choice != self.choice {
            self.choice = choice;
            self.wait = 0;
        }
        if On::of(self.choice.as_ref()) == self.on {
            return;
        }
        self.wait = self.wait.saturating_sub(1);
        if self.wait > 0 {
            return;
        }
        self.wait = LOOK_AGAIN;
        let (choice, on) = (self.choice.clone(), self.on.clone());
        let (gain, now) = (self.master, AudioBackend::now(self));
        self.looking = crate::os::thread("ddi-sound-look", move || {
            outputs::look(&*system, choice.as_ref(), &on, gain, now)
        })
        .ok();
    }

    /// What [`Audio::look`]'s thread found, taken in once it is there:
    /// whether sound moved.
    fn take_look(&mut self) -> bool {
        let Some(rx) = &self.looking else {
            return false;
        };
        let look = match rx.try_recv() {
            Ok(look) => look,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Look::default(),
        };
        self.looking = None;
        if !look.refused.is_empty() {
            self.tell_refused(look.refused);
            self.wait = REFUSED_AGAIN;
        }
        // Chosen again meanwhile: looked for anew.
        if chosen() != self.choice {
            self.checked = None;
            return false;
        }
        let Some((on, hal, live)) = look.opened else {
            self.tell_away();
            return false;
        };
        self.close();
        self.take_in(Opened {
            on,
            hal,
            live: Ok(live),
            refused: None,
        });
        // The volume may have moved while it was opened.
        self.set_master_volume(self.master);
        true
    }

    /// Lets go of the stream, its underruns kept.
    fn close(&mut self) {
        if let Some(l) = self.live.take() {
            self.xruns_before += l.shared.xruns.load(Ordering::Relaxed);
        }
    }

    /// A device's opening taken in, and said to the log once
    /// ([`tell_opened`]; a failure only where it is not the one before,
    /// since a missing device is tried again every second).
    fn opened(&mut self, opened: Result<Live, String>) {
        match opened {
            Ok(live) => {
                self.live = Some(live);
                self.error = None;
                if let Some(info) = self.info() {
                    let nominal = self
                        .live
                        .as_ref()
                        .and_then(|l| nominal_latency_ms(l, self.hal));
                    tell_opened(&info, nominal);
                }
            }
            Err(e) => {
                if self.error.as_deref() != Some(e.as_str()) {
                    ddi_log::warn!(target: "ddi::audio", error = %e, "no sound device opened");
                }
                self.error = Some(e);
            }
        }
    }

    /// No device, and none ever opened: silent; the timeline starts at 0
    /// now and runs with the host's clock (tests).
    pub fn silent(master: f32) -> Audio {
        Audio {
            live: None,
            next_id: 1,
            master: mixer::gain(master),
            hal: None,
            checked: Some(Instant::now()),
            error: Some("no output (silent)".into()),
            dropped: 0,
            timeline: Cell::new(Reading {
                frame: 0,
                heard_ns: crate::clock::now_ns() as i64,
                latency_ns: 0,
                rate: 48_000,
            }),
            xruns_before: 0,
            system: None,
            choice: None,
            on: On::Default,
            follows: false,
            quiet: false,
            looking: None,
            wait: 0,
            away: false,
            refused: Vec::new(),
            headless: false,
            clock: None,
            opening: None,
        }
    }

    /// No device, but running: sounds are dropped, and the timeline is
    /// the host clock's, with no latency (`--silent`, and plays in tests,
    /// where `clock`, when given, stands for the host clock). A play on it
    /// is judged as on a device that is always on time.
    pub fn headless(master: f32, clock: Option<HostClock>) -> Audio {
        let mut audio = Audio::silent(master);
        audio.headless = true;
        audio.error = Some("no output (headless)".into());
        audio.run_on(clock);
        audio
    }

    /// `clock`, when given, stands for the host clock from here on (before
    /// anything opens), the timeline at 0 now.
    fn run_on(&mut self, clock: Option<HostClock>) {
        if let Some(c) = &clock {
            self.timeline.set(Reading {
                frame: 0,
                heard_ns: c() as i64,
                latency_ns: 0,
                rate: 48_000,
            });
        }
        self.clock = clock;
    }

    /// The host clock now, nanoseconds.
    fn now_ns(&self) -> u64 {
        match &self.clock {
            Some(c) => c(),
            None => crate::clock::now_ns(),
        }
    }

    /// Closes the stream and opens its output again, the timeline going
    /// on (what a failed device does; for tests).
    pub fn force_reopen(&mut self) {
        self.reopen();
    }

    fn reopen(&mut self) {
        let now = AudioBackend::now(self);
        self.close();
        let Some(system) = self.system.clone() else {
            return;
        };
        self.looking = None;
        if self.follows {
            self.choice = chosen();
        }
        // A play's that left the chosen output stays off it.
        let choice = if !self.follows && self.away {
            None
        } else {
            self.choice.as_ref()
        };
        let opened = outputs::open_wanted(&*system, choice, self.master, now);
        self.take_in(opened);
    }

    /// The output's rate (48 kHz without one).
    pub fn sample_rate(&self) -> u32 {
        self.live.as_ref().map_or(48_000, |l| l.rate)
    }

    /// The stream's timeline now (`currentTime`).
    pub fn context_time(&self) -> f64 {
        self.now().context_time
    }

    /// The output frame at context time `t`.
    fn frame(&self, t: f64) -> u64 {
        (t.max(0.0) * f64::from(self.sample_rate())).round() as u64
    }

    fn send(&mut self, c: Command) {
        if let Some(live) = &mut self.live {
            // Room for whatever comes back (see `RETURNED`).
            while live.returned.pop().is_ok() {}
            if live.commands.push(c).is_err() {
                self.dropped += 1;
            }
        }
    }

    /// Plays `sound` from `offset` seconds into it, starting at context
    /// time `at` (at once if that is past), at `gain`.
    pub fn play_sound(&mut self, sound: &Sound, at: f64, offset: f64, gain: f32) -> SoundId {
        let gain = mixer::gain(gain);
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let rate = self.sample_rate();
        let voice = Voice::new(id, sound.clone(), self.frame(at), offset, gain, rate);
        self.send(Command::Play(Box::new(voice)));
        id
    }

    /// Plays `sound` from its start at context time `at` on the voice's
    /// bus (the announcer's: past the master's ramps), at `gain`.
    pub fn play_voice_sound(&mut self, sound: &Sound, at: f64, gain: f32) -> SoundId {
        let gain = mixer::gain(gain);
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let rate = self.sample_rate();
        let mut voice = Voice::new(id, sound.clone(), self.frame(at), 0.0, gain, rate);
        voice.bus = true;
        self.send(Command::Play(Box::new(voice)));
        id
    }

    /// Sound `id`'s gain becomes `value` at context time `at`.
    pub fn gain_at(&mut self, id: SoundId, value: f32, at: f64) {
        let at = self.frame(at);
        self.send(Command::Gain {
            id,
            event: Event::Set { at, value },
        });
    }

    /// Sound `id`'s gain ramps linearly to `value`, reaching it at
    /// context time `end`, from its previous event.
    pub fn gain_ramp(&mut self, id: SoundId, value: f32, end: f64) {
        let end = self.frame(end);
        self.send(Command::Gain {
            id,
            event: Event::Ramp { end, value },
        });
    }

    /// Sound `id`'s gain moves from what it is now to `value` over
    /// `seconds`, what was scheduled for it from now cancelled (a play's
    /// music when its volume changes: no click).
    pub fn gain_to(&mut self, id: SoundId, value: f32, seconds: f64) {
        let now = self.context_time();
        let (start, end) = (self.frame(now), self.frame(now + seconds.max(0.005)));
        self.send(Command::CancelGain { id, from: start });
        self.send(Command::Gain {
            id,
            event: Event::Hold { at: start },
        });
        self.send(Command::Gain {
            id,
            event: Event::Ramp {
                end,
                value: mixer::gain(value),
            },
        });
    }

    /// Stops sound `id` at context time `at`, or at once (with a 5 ms
    /// fade).
    pub fn stop_at(&mut self, id: SoundId, at: Option<f64>) {
        let at = at.map(|t| self.frame(t));
        self.send(Command::Stop { id, at });
    }

    /// Stops every sound (each with a 5 ms fade).
    pub fn stop_all(&mut self) {
        self.send(Command::StopAll);
    }

    /// Stops every sound but the voice's bus's (each with a 5 ms fade).
    pub fn stop_music(&mut self) {
        self.send(Command::StopMusic);
    }

    /// Moves the master volume smoothly to `volume` (15 ms), cancelling
    /// what was scheduled.
    pub fn set_master_volume(&mut self, volume: f32) {
        let volume = mixer::gain(volume);
        self.master = volume;
        let now = self.frame(self.context_time());
        let tau = (MASTER_TAU * f64::from(self.sample_rate())) as f32;
        self.send(Command::CancelMaster { from: 0 });
        self.send(Command::Master(Event::Target {
            at: now,
            value: volume,
            tau,
        }));
        // The voice's bus follows the volume, not the ramps.
        self.send(Command::CancelBus { from: 0 });
        self.send(Command::Bus(Event::Target {
            at: now,
            value: volume,
            tau,
        }));
    }

    /// The master gain becomes `value` at context time `at`.
    pub fn master_set_at(&mut self, value: f32, at: f64) {
        let at = self.frame(at);
        self.send(Command::Master(Event::Set {
            at,
            value: mixer::gain(value),
        }));
    }

    /// From context time `at`, the master gain ramps from what it is then
    /// to `to` over `seconds` (the fail fade, `#STARTFRAME`'s fade-in,
    /// `#ENDFRAME`'s stop).
    pub fn master_ramp(&mut self, to: f32, at: f64, seconds: f64) {
        let start = self.frame(at);
        let end = self.frame(at + seconds.max(0.01));
        self.send(Command::CancelMaster { from: start });
        self.send(Command::Master(Event::Hold { at: start }));
        self.send(Command::Master(Event::Ramp {
            end,
            value: mixer::gain(to),
        }));
    }

    /// Whether sound is running: callbacks came in the last half second.
    pub fn running(&self) -> bool {
        if self.headless {
            return true;
        }
        self.live.as_ref().is_some_and(|l| {
            let last = l.shared.last_entry.load(Ordering::Relaxed);
            l.shared.callbacks.load(Ordering::Relaxed) > 0
                && crate::clock::now_ns().saturating_sub(last) < 500_000_000
        })
    }

    /// A sound from planar PCM at `rate`, resampled to the output's
    /// (calibration's click track, the developer screen's tone).
    pub fn buffer_from_pcm(&self, channels: Vec<Vec<f32>>, rate: u32) -> Result<Sound, String> {
        let audio = ddi_platform::decode_all::DecodedAudio {
            sample_rate: rate,
            channels,
            skipped_packets: 0,
        };
        let audio = Pcm::fold(audio);
        let channels = audio.channels.len() as u16;
        let rate = self.sample_rate();
        let data = ddi_platform::decode_all::resample_interleaved(audio, rate)
            .map_err(|e| e.to_string())?;
        Ok(Arc::new(Pcm {
            rate,
            channels,
            data,
        }))
    }

    /// Underruns and overloads reported since the start (the stream
    /// goes on; a play can be flagged by the change over it).
    pub fn xruns(&self) -> u64 {
        self.xruns_before
            + self
                .live
                .as_ref()
                .map_or(0, |l| l.shared.xruns.load(Ordering::Relaxed))
    }

    /// The output path's identity, once sound runs (`None` before): host,
    /// device, rate and the latency in 5 ms buckets (offsets are kept per
    /// fingerprint). The latency is the stream's nominal one, so a device
    /// near a bucket's edge cannot flip between profiles: on CoreAudio
    /// the buffer, safety offset and the HAL's latencies; elsewhere
    /// cpal's `playback − callback`, fixed for a stream.
    pub fn fingerprint(&self) -> Option<DeviceFingerprint> {
        if !self.running() {
            return None;
        }
        let live = self.live.as_ref()?;
        let latency = nominal_latency_ms(live, self.hal)
            .unwrap_or_else(|| self.now().output_latency * 1000.0);
        Some(identity(live, latency))
    }

    /// [`Audio::fingerprint`], and where the stream opened has not called
    /// back yet, the one it will have: made of the same readings, so an
    /// offset kept for its output is found by it. `None` where its latency
    /// is known only once it plays (outside CoreAudio) and it has not:
    /// what [`Audio::now`] says until then is the latency of the output
    /// before it.
    pub fn opened_fingerprint(&self) -> Option<DeviceFingerprint> {
        self.fingerprint().or_else(|| {
            let live = self.live.as_ref()?;
            Some(identity(live, nominal_latency_ms(live, self.hal)?))
        })
    }

    /// Whether the stream open now, running or not, is on the output `seen`
    /// is of: the same host, device and rate. `seen`'s latency is taken as
    /// this stream's.
    pub fn is_on(&self, seen: &DeviceFingerprint) -> bool {
        let ddi_platform::DeviceFacts::Audio { latency_ms, .. } = seen.facts else {
            return false;
        };
        (self.live.as_ref()).is_some_and(|l| identity(l, latency_ms.into()) == *seen)
    }

    /// The output the stream is on.
    pub fn output(&self) -> &On {
        &self.on
    }

    /// Whether the stream open now has ever called back.
    pub fn has_run(&self) -> bool {
        (self.live.as_ref()).is_some_and(|l| l.shared.callbacks.load(Ordering::Relaxed) > 0)
    }

    /// What the stream is.
    pub fn info(&self) -> Option<StreamInfo> {
        self.live.as_ref().map(|l| StreamInfo {
            host: l.host.to_string(),
            device: l.device.clone(),
            rate: l.rate,
            channels: l.channels,
            buffer: l.buffer,
            host_clock: matches!(l.timebase, Timebase::Host { .. }),
            hal: self.hal,
        })
    }

    /// The output's delay for Settings' Diagnostics: the parts of its
    /// nominal latency (elsewhere than on CoreAudio the clock's one
    /// figure), and what the clock takes off now; `None` without an
    /// output.
    pub fn delay(&self) -> Option<Delay> {
        let live = self.live.as_ref()?;
        if !self.running() {
            return Some(Delay::Unmeasured);
        }
        let taken_off_ms = self.now().output_latency * 1000.0;
        Some(match nominal(live, self.hal) {
            Some(h) => Delay::CoreAudio {
                buffer_ms: h.ms(h.buffer),
                safety_ms: h.ms(h.safety),
                device_ms: h.ms(h.frames),
                taken_off_ms,
            },
            None => Delay::Whole {
                output_ms: taken_off_ms,
                taken_off_ms,
            },
        })
    }

    /// The clock, readable from any thread (measurements).
    pub fn probe(&self) -> Option<ClockProbe> {
        self.live.as_ref().map(|l| ClockProbe(l.shared.clone()))
    }

    /// The loudest sample output since last asked (0: silence).
    pub fn take_peak(&self) -> f32 {
        self.live.as_ref().map_or(0.0, |l| {
            f32::from_bits(l.shared.peak.swap(0, Ordering::Relaxed) as u32)
        })
    }

    /// One line for logs and the debug overlay; the output's peak since
    /// the last.
    pub fn status_line(&self) -> String {
        match self.info() {
            Some(i) => {
                let s = self.now();
                let peak = self.take_peak();
                let level = if peak > 0.0 {
                    format!("{:.1} dBFS", 20.0 * peak.log10())
                } else {
                    "silent".into()
                };
                format!(
                    "audio: {} · {} · {} Hz · {} ch · buffer {} · latency {:.2} ms{} · master {:.3} · output peak {level} · xruns {}",
                    i.host,
                    i.device,
                    i.rate,
                    i.channels,
                    i.buffer.map_or("default".into(), |b| b.to_string()),
                    s.output_latency * 1000.0,
                    if i.host_clock {
                        " (host clock + HAL)"
                    } else {
                        " (anchored)"
                    },
                    self.master,
                    self.xruns(),
                )
            }
            None => format!(
                "audio: none ({})",
                self.error.as_deref().unwrap_or("not opened")
            ),
        }
    }

    /// Housekeeping, called from the event loop: voices that ended are
    /// dropped here; about once a second the HAL's latencies are read
    /// again and a failed or replaced device is opened again, or sound
    /// moved to the output chosen ([`Audio::follow`]) (whether it was:
    /// the sounds playing are gone).
    pub fn tick(&mut self) -> bool {
        if self.opening.is_some() {
            return self.take_opened();
        }
        if let Some(live) = &mut self.live {
            while live.returned.pop().is_ok() {}
        }
        // No device, and none to open.
        let Some(system) = self.system.clone() else {
            return false;
        };
        if self.take_look() {
            return true;
        }
        let rerouted = self
            .live
            .as_ref()
            .is_some_and(|l| l.shared.rerouted.swap(false, Ordering::Relaxed));
        if !rerouted && self.checked.is_some_and(|c| c.elapsed() < CHECK) {
            return false;
        }
        self.checked = Some(Instant::now());
        let failed = self
            .live
            .as_ref()
            .is_none_or(|l| l.shared.failed.load(Ordering::Relaxed));
        // On the system's default, which is another output now, where the
        // system does not move the stream itself. One chosen by hand
        // stays where it is.
        let follows_system = self.on == On::Default;
        let replaced = !failed
            && follows_system
            && !system.moves_streams()
            && (self.live.as_ref())
                .is_some_and(|l| system.default_name().is_some_and(|n| n != l.device));
        if failed || replaced {
            self.reopen();
            return true;
        }
        self.hal = system.latency(&self.on);
        if let Some(live) = &mut self.live {
            live.shared
                .hal_ns
                .store(self.hal.map_or(-1, |h| h.nanos()), Ordering::Relaxed);
            if rerouted
                && follows_system
                && let Some(name) = system.default_name()
            {
                if name != live.device {
                    ddi_log::info!(target: "ddi::audio", device = %name, "sound device changed (the system moved the stream)");
                }
                live.device = name;
            }
        }
        self.look();
        false
    }
}

/// The clock from another thread.
#[derive(Clone)]
pub struct ClockProbe(Arc<Shared>);

impl ClockProbe {
    pub fn now(&self) -> Option<ClockSample> {
        let r = self.0.published.read()?;
        Some(r.sample(crate::clock::now_ns()))
    }
}

/// How steady the clock was: `context_time − host_time` against host
/// time, about a fitted line (the jitter), the line's slope (the device's
/// drift against the host) and the latency reported.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ClockStats {
    pub samples: usize,
    pub jitter_sd: f64,
    pub jitter_max: f64,
    pub drift_ppm: f64,
    pub latency_mean: f64,
    pub latency_min: f64,
    pub latency_max: f64,
}

impl ClockStats {
    /// From clock samples (taken a millisecond or so apart).
    pub fn of(samples: &[ClockSample]) -> ClockStats {
        let n = samples.len();
        if n < 3 {
            return ClockStats {
                samples: n,
                ..ClockStats::default()
            };
        }
        let x: Vec<f64> = samples.iter().map(|s| s.host_time.0).collect();
        let y: Vec<f64> = samples
            .iter()
            .map(|s| s.context_time - s.output_latency - s.host_time.0)
            .collect();
        let mx = x.iter().sum::<f64>() / n as f64;
        let my = y.iter().sum::<f64>() / n as f64;
        let (mut sxy, mut sxx) = (0.0, 0.0);
        for (a, b) in x.iter().zip(&y) {
            sxy += (a - mx) * (b - my);
            sxx += (a - mx) * (a - mx);
        }
        let slope = if sxx > 0.0 { sxy / sxx } else { 0.0 };
        let resid: Vec<f64> = x
            .iter()
            .zip(&y)
            .map(|(a, b)| b - (my + slope * (a - mx)))
            .collect();
        let sd = (resid.iter().map(|r| r * r).sum::<f64>() / n as f64).sqrt();
        let lat: Vec<f64> = samples.iter().map(|s| s.output_latency).collect();
        ClockStats {
            samples: n,
            jitter_sd: sd,
            jitter_max: resid.iter().fold(0f64, |m, r| m.max(r.abs())),
            drift_ppm: slope * 1e6,
            latency_mean: lat.iter().sum::<f64>() / n as f64,
            latency_min: lat.iter().copied().fold(f64::INFINITY, f64::min),
            latency_max: lat.iter().copied().fold(0f64, f64::max),
        }
    }
}

impl AudioBackend for Audio {
    type Buffer = Sound;
    type Error = String;

    fn sample_rate(&self) -> f64 {
        f64::from(Audio::sample_rate(self))
    }

    fn master_ramp(&mut self, from: Option<f32>, to: f32, at: Option<f64>, seconds: f64) {
        match (at, from) {
            (None, _) => {
                let now = self.context_time();
                Audio::master_ramp(self, to, now, seconds);
            }
            (Some(at), None) => Audio::master_ramp(self, to, at, seconds),
            (Some(at), Some(from)) => {
                let end = self.frame(at + seconds.max(0.01));
                self.master_set_at(from, at);
                self.send(Command::Master(Event::Ramp {
                    end,
                    value: mixer::gain(to),
                }));
            }
        }
    }

    fn set_volume(&mut self, id: SoundId, volume: f32, seconds: f64) {
        self.gain_to(id, volume, seconds);
    }

    fn stop(&mut self, id: SoundId, seconds: f64) {
        let now = self.context_time();
        let (from, end) = (self.frame(now), self.frame(now + seconds.max(0.005)));
        for c in mixer::stop_commands(id, from, end) {
            self.send(c);
        }
    }

    fn stop_all(&mut self) {
        Audio::stop_all(self);
    }

    fn stop_music(&mut self) {
        Audio::stop_music(self);
    }

    fn running(&self) -> bool {
        Audio::running(self)
    }

    fn buffer_from_pcm(&self, channels: Vec<Vec<f32>>, rate: f64) -> Result<Sound, String> {
        Audio::buffer_from_pcm(self, channels, rate.round() as u32)
    }

    fn fingerprint(&self) -> Option<DeviceFingerprint> {
        Audio::fingerprint(self)
    }

    fn now(&self) -> ClockSample {
        // The stream's latest reading (a new stream's is seeded from the
        // old timeline), else the timeline as last read, extrapolated.
        if let Some(r) = self.live.as_ref().and_then(|l| l.shared.published.read()) {
            self.timeline.set(r);
        }
        self.timeline.get().sample(self.now_ns())
    }

    fn play(
        &mut self,
        buffer: &Sound,
        start_at_context_time: f64,
        offset: f64,
        volume: f32,
    ) -> Result<SoundId, String> {
        Ok(self.play_sound(buffer, start_at_context_time, offset, volume))
    }

    fn duration(&self, buffer: &Sound) -> f64 {
        buffer.duration()
    }

    fn play_voice(
        &mut self,
        buffer: &Sound,
        start_at_context_time: f64,
        volume: f32,
    ) -> Result<SoundId, String> {
        Ok(self.play_voice_sound(buffer, start_at_context_time, volume))
    }
}

/// The device profile's identity of an output: `live`'s, at `latency`
/// milliseconds.
fn identity(live: &Live, latency: f64) -> DeviceFingerprint {
    let bucket = (latency / 5.0).round() as u32 * 5;
    DeviceFingerprint::new(
        ddi_platform::devices::desktop_audio_id(live.host, &live.device, live.rate, bucket),
        ddi_platform::DeviceFacts::Audio {
            name: Some(live.device.clone()),
            rate: live.rate,
            latency_ms: latency.round().max(0.0) as u32,
            link: None,
        },
    )
}

/// The stream's nominal latency, milliseconds, as the device profiles
/// take it: on CoreAudio its buffer, the safety offset and the HAL's
/// latencies; `None` elsewhere (cpal's `playback − callback`, known once
/// it plays).
fn nominal_latency_ms(live: &Live, hal: Option<hal::Latency>) -> Option<f64> {
    nominal(live, hal).map(|h| h.ms(h.frames + h.safety + h.buffer))
}

/// What [`nominal_latency_ms`] adds up: the HAL's reading, its buffer the
/// stream's own (the reading can predate it).
fn nominal(live: &Live, hal: Option<hal::Latency>) -> Option<hal::Latency> {
    let h = hal.filter(|_| matches!(live.timebase, Timebase::Host { .. }))?;
    Some(hal::Latency {
        buffer: live.buffer.unwrap_or(h.buffer),
        ..h
    })
}

/// The sound device opened, said once (`ddi::audio`, info): its host and
/// name as the system gives them, rate, channels, buffer, how the clock
/// reads it and its latency where known (`nominal_ms`). A device's name
/// and settings, never what is unique to its unit (the rule of
/// 2026-12-08, plan `logging`, "What a record carries").
pub fn tell_opened(info: &StreamInfo, nominal_ms: Option<f64>) {
    let buffer = info.buffer.map_or("default".into(), |b| b.to_string());
    let clock = if info.host_clock {
        "host clock + HAL"
    } else {
        "anchored"
    };
    let latency = nominal_ms.map_or("known once it plays".into(), |ms| format!("{ms:.2}ms"));
    ddi_log::info!(
        target: "ddi::audio",
        host = %info.host,
        device = %info.device,
        rate = info.rate,
        channels = info.channels,
        buffer = %buffer,
        clock,
        latency = %latency,
        "sound device opened"
    );
}

/// A new stream's reading before its own first, at `rate`, its timeline
/// going on from `now`: frame `now.context_time` counts as current now and
/// is heard after the latency the old timeline had.
fn seeded(now: ClockSample, rate: u32) -> Reading {
    let latency_ns = (now.output_latency * 1e9).round() as i64;
    Reading {
        frame: (now.context_time.max(0.0) * f64::from(rate)).round() as u64,
        heard_ns: (now.host_time.0 * 1e9).round() as i64 + latency_ns,
        latency_ns,
        rate,
    }
}

/// Opens `device`, its timeline going on from `now` (the old one's
/// reading): its first frame is `now`'s context time, and its clock reads
/// on from there until its first callback. The system's words where it
/// will not.
fn open(
    device: &cpal::Device,
    master: f32,
    now: ClockSample,
    hal: Option<hal::Latency>,
) -> Result<Live, String> {
    let host = cpal::default_host().id().name();
    let name = device_name(device);
    let supported = device.default_output_config().map_err(|e| e.to_string())?;
    let rate = supported.sample_rate();
    let channels = supported.channels().max(1);
    let mut config: cpal::StreamConfig = supported.config();
    let buffer = match supported.buffer_size() {
        cpal::SupportedBufferSize::Range { min, max } if min <= max => {
            Some(BUFFER_FRAMES.clamp(*min, *max))
        }
        _ => None,
    };
    config.buffer_size = buffer.map_or(cpal::BufferSize::Default, cpal::BufferSize::Fixed);
    let host_clock = cfg!(target_os = "macos") && host == "CoreAudio";
    let shared = Arc::new(Shared {
        hal_ns: AtomicI64::new(if host_clock {
            hal.map_or(-1, |h| h.nanos())
        } else {
            -1
        }),
        ..Shared::default()
    });
    // Seeded before the stream runs (the callback is the only writer
    // after).
    let seed = seeded(now, rate);
    shared.published.write(&seed);
    let (commands, rx) = rtrb::RingBuffer::new(RING);
    let (back, returned) = rtrb::RingBuffer::new(RETURNED);
    // The stream's instants on the host's clock: measured once the
    // stream exists (its `now()`), so a placeholder until then.
    let timebase_cell = Arc::new(AtomicI64::new(i64::MIN));
    let state = Callbacks {
        mixer: Mixer::new(rate, master),
        commands: rx,
        back,
        shared: shared.clone(),
        frame: seed.frame,
        seed: Some(seed),
        math: None,
        timebase: timebase_cell.clone(),
        host_clock,
        rate,
        channels: usize::from(channels),
        scratch: vec![0.0; SCRATCH * 2],
    };
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => build::<f32>(device, config, state),
        cpal::SampleFormat::I16 => build::<i16>(device, config, state),
        cpal::SampleFormat::I32 => build::<i32>(device, config, state),
        cpal::SampleFormat::U16 => build::<u16>(device, config, state),
        other => build::<f32>(device, config, state)
            .map_err(|e| format!("{other:?} output not supported, f32 refused: {e}")),
    }?;
    let timebase = if host_clock {
        let offset = stream_offset(&stream);
        timebase_cell.store(offset, Ordering::Release);
        Timebase::Host { offset_ns: offset }
    } else {
        Timebase::Anchored
    };
    stream.play().map_err(|e| e.to_string())?;
    Ok(Live {
        _stream: Some(stream),
        rate,
        channels,
        buffer,
        host,
        device: name,
        commands,
        returned,
        shared,
        timebase,
    })
}

/// TESTS ONLY: a stream on no device, named `device`, as [`open`]'s is
/// before its first callback; `runs`: but running. `host_clock`: its
/// clock read as CoreAudio's is.
#[cfg(test)]
fn made_up(
    device: &str,
    rate: u32,
    now: ClockSample,
    hal: Option<hal::Latency>,
    (runs, host_clock): (bool, bool),
) -> Live {
    let shared = Arc::new(Shared {
        hal_ns: AtomicI64::new(hal.map_or(-1, |h| h.nanos())),
        ..Shared::default()
    });
    shared.published.write(&seeded(now, rate));
    if runs {
        made_up_call(&shared);
    }
    Live {
        _stream: None,
        rate,
        channels: 2,
        buffer: Some(BUFFER_FRAMES),
        host: "Test",
        device: device.into(),
        commands: rtrb::RingBuffer::new(RING).0,
        returned: rtrb::RingBuffer::new(RETURNED).1,
        shared,
        timebase: if host_clock {
            Timebase::Host { offset_ns: 0 }
        } else {
            Timebase::Anchored
        },
    }
}

/// TESTS ONLY: a [`made_up`] stream's first callback, and running from
/// then on.
#[cfg(test)]
fn made_up_call(shared: &Shared) {
    shared.last_entry.store(u64::MAX, Ordering::Relaxed);
    shared.callbacks.fetch_add(1, Ordering::Relaxed);
}

/// The stream's clock less the host's, nanoseconds, from the tightest of
/// a few back-to-back readings of both.
fn stream_offset(stream: &cpal::Stream) -> i64 {
    let mut best = (u64::MAX, 0i64);
    for _ in 0..16 {
        let a = crate::clock::now_ns();
        let s = stream.now().as_nanos() as i64;
        let b = crate::clock::now_ns();
        if b - a < best.0 {
            best = (b - a, s - (a + (b - a) / 2) as i64);
        }
    }
    best.1
}

/// What the callback owns.
struct Callbacks {
    mixer: Mixer,
    commands: rtrb::Consumer<Command>,
    back: rtrb::Producer<Box<Voice>>,
    shared: Arc<Shared>,
    /// The output frame the next buffer starts on.
    frame: u64,
    /// The timeline the stream continues, until its first reading: that
    /// reading's frames are renumbered so heard time goes on from it
    /// (the time the stream took to start is not a jump).
    seed: Option<Reading>,
    math: Option<ClockMath>,
    /// The stream's offset from the host clock once known (`Host`
    /// timebase), `i64::MIN` before.
    timebase: Arc<AtomicI64>,
    host_clock: bool,
    rate: u32,
    channels: usize,
    scratch: Vec<f32>,
}

impl Callbacks {
    fn run<T: cpal::SizedSample + cpal::FromSample<f32>>(
        &mut self,
        data: &mut [T],
        info: &cpal::OutputCallbackInfo,
    ) {
        let entry = crate::clock::now_ns();
        flush_denormals();
        let ts = info.timestamp();
        let n = data.len() / self.channels;
        // The clock: once the timebase is known.
        if self.math.is_none() {
            let offset = self.timebase.load(Ordering::Acquire);
            self.math = match (self.host_clock, offset) {
                (true, i64::MIN) => None,
                (true, offset_ns) => Some(ClockMath::new(Timebase::Host { offset_ns }, self.rate)),
                (false, _) => Some(ClockMath::new(Timebase::Anchored, self.rate)),
            };
        }
        if let Some(math) = &mut self.math {
            let hal = self.shared.hal_ns.load(Ordering::Relaxed);
            let mut r: Reading = math.on_callback(&Callback {
                frame: self.frame,
                callback_ns: ts.callback.as_nanos() as u64,
                playback_ns: ts.playback.as_nanos() as u64,
                entry_ns: entry,
                hal_ns: (hal >= 0).then_some(hal),
            });
            if let Some(seed) = self.seed.take() {
                // Where the old timeline is when this frame is heard.
                let at = seed.frame as i64
                    + ((r.heard_ns - seed.heard_ns) as f64 * f64::from(self.rate) / 1e9).round()
                        as i64;
                let shift = at - r.frame as i64;
                self.frame = (self.frame as i64 + shift).max(0) as u64;
                r.frame = self.frame;
            }
            self.shared.published.write(&r);
        }
        let now = self.frame;
        let back = &mut self.back;
        let shared = &self.shared;
        // A voice is never freed here (see `RETURNED`).
        let mut give_back = |v: Box<Voice>| {
            if let Err(rtrb::PushError::Full(v)) = back.push(v) {
                std::mem::forget(v);
                shared.leaked.fetch_add(1, Ordering::Relaxed);
            }
        };
        while let Ok(c) = self.commands.pop() {
            self.mixer.apply(c, now, &mut give_back);
        }
        let mut done = 0;
        let mut peak = 0f32;
        while done < n {
            let k = (n - done).min(SCRATCH);
            let buf = &mut self.scratch[..k * 2];
            self.mixer.render(buf, now + done as u64, &mut give_back);
            peak = buf.iter().fold(peak, |m, s| m.max(s.abs()));
            let out = &mut data[done * self.channels..(done + k) * self.channels];
            match self.channels {
                1 => {
                    for (o, p) in out.iter_mut().zip(buf.as_chunks::<2>().0) {
                        *o = T::from_sample_((p[0] + p[1]) * 0.5);
                    }
                }
                ch => {
                    for (o, p) in out.chunks_exact_mut(ch).zip(buf.as_chunks::<2>().0) {
                        o[0] = T::from_sample_(p[0]);
                        o[1] = T::from_sample_(p[1]);
                        for x in &mut o[2..] {
                            *x = T::EQUILIBRIUM;
                        }
                    }
                }
            }
            done += k;
        }
        self.frame += n as u64;
        if peak > f32::from_bits(self.shared.peak.load(Ordering::Relaxed) as u32) {
            self.shared
                .peak
                .store(u64::from(peak.to_bits()), Ordering::Relaxed);
        }
        self.shared.last_entry.store(entry, Ordering::Relaxed);
        self.shared.callbacks.fetch_add(1, Ordering::Relaxed);
    }
}

/// What a stream error asks of us.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StreamError {
    /// The system moved the stream to another device (macOS).
    Rerouted,
    /// An underrun or overload: counted, the stream goes on (cpal reports
    /// it on CoreAudio overloads and on WASAPI, ALSA and PipeWire).
    Xrun,
    /// The device, the stream or the host is gone: open it again.
    Failed,
    /// Nothing to do (real-time priority refused, busy, …).
    Ignored,
}

fn stream_error(kind: cpal::ErrorKind) -> StreamError {
    use cpal::ErrorKind as K;
    match kind {
        K::DeviceChanged => StreamError::Rerouted,
        K::Xrun => StreamError::Xrun,
        K::DeviceNotAvailable | K::StreamInvalidated | K::HostUnavailable | K::BackendError => {
            StreamError::Failed
        }
        _ => StreamError::Ignored,
    }
}

/// Subnormal floats flushed to zero on this thread (x86, where they are
/// slow; Arm's are as fast as any).
#[inline]
fn flush_denormals() {
    #[cfg(target_arch = "x86_64")]
    // SAFETY: reads and writes this thread's MXCSR, setting FTZ (bit 15)
    // and DAZ (bit 6), which every x86-64 CPU has; nothing else changes.
    unsafe {
        let mut csr: u32 = 0;
        std::arch::asm!("stmxcsr [{}]", in(reg) &mut csr, options(nostack));
        csr |= 0x8040;
        std::arch::asm!("ldmxcsr [{}]", in(reg) &csr, options(nostack, readonly));
    }
}

fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    mut state: Callbacks,
) -> Result<cpal::Stream, String> {
    let shared = state.shared.clone();
    device
        .build_output_stream::<T, _, _>(
            config,
            move |data: &mut [T], info: &cpal::OutputCallbackInfo| state.run(data, info),
            move |e: cpal::Error| match stream_error(e.kind()) {
                StreamError::Rerouted => shared.rerouted.store(true, Ordering::Relaxed),
                StreamError::Xrun => {
                    shared.xruns.fetch_add(1, Ordering::Relaxed);
                }
                StreamError::Failed => shared.failed.store(true, Ordering::Relaxed),
                StreamError::Ignored => {
                    shared.other_errors.fetch_add(1, Ordering::Relaxed);
                }
            },
            None,
        )
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_platform::HostTime;

    #[test]
    fn clock_stats_see_drift_and_jitter() {
        // 100 ppm fast, ±10 µs alternating, 9 ms of latency.
        let samples: Vec<ClockSample> = (0..1000)
            .map(|i| {
                let host = 1.0 + i as f64 * 0.001;
                let wobble = if i % 2 == 0 { 10e-6 } else { -10e-6 };
                ClockSample {
                    context_time: host * (1.0 + 100e-6) + wobble + 0.009 + 3.0,
                    host_time: HostTime(host),
                    output_latency: 0.009,
                }
            })
            .collect();
        let s = ClockStats::of(&samples);
        assert_eq!(s.samples, 1000);
        assert!((s.drift_ppm - 100.0).abs() < 0.5, "{}", s.drift_ppm);
        assert!((s.jitter_sd - 10e-6).abs() < 1e-7, "{}", s.jitter_sd);
        assert!((s.jitter_max - 10e-6).abs() < 1e-7);
        assert!((s.latency_mean - 0.009).abs() < 1e-12);
    }

    #[test]
    fn stream_errors_reopen_only_when_the_stream_is_gone() {
        use cpal::ErrorKind as K;
        assert_eq!(stream_error(K::Xrun), StreamError::Xrun);
        assert_eq!(stream_error(K::DeviceChanged), StreamError::Rerouted);
        for k in [
            K::DeviceNotAvailable,
            K::StreamInvalidated,
            K::HostUnavailable,
            K::BackendError,
        ] {
            assert_eq!(stream_error(k), StreamError::Failed, "{k:?}");
        }
        for k in [K::RealtimeDenied, K::DeviceBusy, K::Other] {
            assert_eq!(stream_error(k), StreamError::Ignored, "{k:?}");
        }
    }

    #[test]
    fn the_timeline_goes_on_across_a_reopen() {
        // Context time never jumps or reads 0 again. On the machine's
        // real output (master 0: digital silence) only when asked
        // (`DDI_AUDIO_DEVICE_TESTS=1`): a test run should not open the
        // sound device; otherwise without one, the reopens failing.
        let device = std::env::var_os("DDI_AUDIO_DEVICE_TESTS").is_some();
        let mut a = if device {
            Audio::new(0.0)
        } else {
            Audio::silent(0.0)
        };
        std::thread::sleep(std::time::Duration::from_millis(300));
        for _ in 0..3 {
            let before = a.now();
            a.force_reopen();
            let mut last = before;
            let until = Instant::now() + std::time::Duration::from_millis(150);
            while Instant::now() < until {
                let s = a.now();
                let elapsed = s.host_time.0 - before.host_time.0;
                let heard = |s: ClockSample| s.context_time - s.output_latency;
                // Heard time moves with the host's, within a few ms (the
                // new device's first readings).
                assert!(
                    (heard(s) - heard(before) - elapsed).abs() < 0.02,
                    "{before:?} → {s:?}"
                );
                assert!(s.context_time > 0.1 || before.context_time < 0.1);
                last = s;
            }
            assert!(last.context_time >= before.context_time);
        }
        // Its identity holds still once it runs (the latency it buckets
        // is the stream's nominal one, not the measured lead).
        if a.running() {
            let f = a.fingerprint();
            assert!(f.is_some());
            std::thread::sleep(std::time::Duration::from_millis(1100));
            a.tick();
            assert_eq!(a.fingerprint(), f);
        }
        // No device: it starts at 0 and runs.
        let a = Audio::silent(1.0);
        let s0 = a.now();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let s1 = a.now();
        assert!(s0.context_time < 0.01);
        assert!(
            (s1.context_time - s0.context_time - (s1.host_time.0 - s0.host_time.0)).abs() < 1e-9
        );
    }

    #[test]
    fn without_a_device_nothing_breaks() {
        let mut a = Audio::silent(0.8);
        let s0 = a.now();
        assert_eq!(s0.output_latency, 0.0);
        let pcm = a.buffer_from_pcm(vec![vec![0.0; 441]], 44_100).unwrap();
        assert_eq!(pcm.rate, 48_000);
        assert!((pcm.frames() as i64 - 480).abs() <= 1, "{}", pcm.frames());
        let id = a.play_sound(&pcm, 0.0, 0.0, 1.0);
        a.gain_ramp(id, 0.0, 1.0);
        a.set_master_volume(0.5);
        a.master_ramp(0.0, 1.0, 0.5);
        a.stop_all();
        a.tick();
        assert!(!a.running());
        assert_eq!(a.fingerprint(), None);
        assert_eq!(a.xruns(), 0);
        assert!(a.status_line().starts_with("audio: none"));
    }

    /// The sound device opened is one info record at `ddi::audio`: its
    /// name and settings and the latency the clock takes, or that it is
    /// known once it plays (the rule of 2026-12-08).
    #[test]
    fn the_sound_device_opened_is_said_with_its_settings() {
        let cap = ddi_log::testing::capture("info");
        let info = StreamInfo {
            host: "CoreAudio".into(),
            device: "MacBook Pro Speakers".into(),
            rate: 48_000,
            channels: 2,
            buffer: Some(256),
            host_clock: true,
            hal: None,
        };
        tell_opened(&info, Some(16.354));
        tell_opened(
            &StreamInfo {
                host: "ALSA".into(),
                device: "default".into(),
                buffer: None,
                host_clock: false,
                ..info
            },
            None,
        );
        let r = cap.take();
        assert_eq!(
            ddi_log::testing::plain_line(&r[0]),
            "    0.000 INFO  ddi::audio: sound device opened host=CoreAudio device=\"MacBook Pro Speakers\" rate=48000 channels=2 buffer=256 clock=\"host clock + HAL\" latency=16.35ms"
        );
        assert_eq!(
            ddi_log::testing::plain_line(&r[1]),
            "    0.000 INFO  ddi::audio: sound device opened host=ALSA device=default rate=48000 channels=2 buffer=default clock=anchored latency=\"known once it plays\""
        );
    }

    /// A device that cannot be opened is said once, not at each second's
    /// try again.
    #[test]
    fn a_device_that_will_not_open_is_said_once() {
        let cap = ddi_log::testing::capture("info");
        let mut a = Audio::silent(1.0);
        a.error = None;
        for _ in 0..3 {
            a.opened(Err("no audio output device".into()));
        }
        a.opened(Err("another reason".into()));
        let said: Vec<_> = cap.take().into_iter().map(|r| ddi_log::testing::plain_line(&r)).collect();
        assert_eq!(
            said,
            [
                "    0.000 WARN  ddi::audio: no sound device opened error=\"no audio output device\"",
                "    0.000 WARN  ddi::audio: no sound device opened error=\"another reason\""
            ]
        );
    }
}
