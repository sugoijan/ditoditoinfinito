//! Which of the computer's outputs the game plays on: the system's
//! default, or the one the player chose (`Settings::sound_output`).
//!
//! [`System`] is what the rules here and [`super::Audio`]'s ask of the
//! system: the outputs there are, one's latency, a stream on it.
//! [`Cpal`] is the machine's; the tests' is a made-up list, so no rule
//! needs a sound device to be tried.

use cpal::traits::{DeviceTrait, HostTrait};
use ddi_platform::ClockSample;
use ddi_ui::state::settings::{SoundOutput, SoundOutputs};

use super::{Live, hal};

/// The output a stream is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum On {
    /// The system's default, whichever that is.
    Default,
    /// The output with this id ([`SoundOutput::id`]).
    Chosen(String),
}

impl On {
    /// Where a stream belongs for `choice`.
    pub fn of(choice: Option<&SoundOutput>) -> On {
        choice.map_or(On::Default, |c| On::Chosen(c.id.clone()))
    }
}

/// What is asked of the system's sound, from any thread.
pub(crate) trait System: Send + Sync {
    /// Every output there is now (may be slow: never on the window's
    /// thread).
    fn list(&self) -> Result<SoundOutputs, String>;
    /// The system's default output's name now.
    fn default_name(&self) -> Option<String>;
    /// Whether the system itself moves a stream on its default to the
    /// next default (macOS); elsewhere it is opened again.
    fn moves_streams(&self) -> bool;
    /// The latency the system says of the output a stream is on, and of
    /// no other.
    fn latency(&self, on: &On) -> Option<hal::Latency>;
    /// A stream on `on`, its timeline going on from `now`. The one place
    /// that says whether an output is there now: looking first would list
    /// the devices twice.
    fn open(
        &self,
        on: &On,
        master: f32,
        now: ClockSample,
        hal: Option<hal::Latency>,
    ) -> Result<Live, Unopened>;
}

/// Why an output was not opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unopened {
    /// It is not there, or is one the player is not offered ([`listed`]).
    Missing,
    /// It is there and would not open: its name, and the system's words.
    Refused { device: String, why: String },
}

impl std::fmt::Display for Unopened {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Unopened::Missing => f.write_str("no audio output device"),
            Unopened::Refused { device, why } => write!(f, "{device}: {why}"),
        }
    }
}

/// An output that is there and would not open: which, and the system's
/// words, without its name.
pub(super) type Refusal = (On, String);

/// An output opened.
pub(super) struct Opened {
    pub on: On,
    /// Its latency, read before it.
    pub hal: Option<hal::Latency>,
    pub live: Result<Live, String>,
    /// The chosen one, where this is the default in its place because it
    /// would not open.
    pub refused: Option<Refusal>,
}

/// `on`'s latency, read first, and its stream. A chosen one that is not
/// [`listed`] (stored by a build that still offered it) is missing, as
/// Settings says of it, and never asked for.
fn opened(
    system: &dyn System,
    on: &On,
    master: f32,
    now: ClockSample,
) -> (Option<hal::Latency>, Result<Live, Unopened>) {
    if let On::Chosen(id) = on
        && !listed(id)
    {
        return (None, Err(Unopened::Missing));
    }
    let hal = system.latency(on);
    (hal, system.open(on, master, now, hal))
}

/// The chosen output opened, or the system's default where none is
/// chosen, or the chosen one is not there or will not open.
pub(super) fn open_wanted(
    system: &dyn System,
    choice: Option<&SoundOutput>,
    master: f32,
    now: ClockSample,
) -> Opened {
    let mut refused = None;
    if let Some(c) = choice {
        let on = On::Chosen(c.id.clone());
        match opened(system, &on, master, now) {
            (hal, Ok(live)) => {
                return Opened {
                    on,
                    hal,
                    live: Ok(live),
                    refused,
                };
            }
            (_, Err(Unopened::Refused { why, .. })) => refused = Some((on, why)),
            (_, Err(Unopened::Missing)) => {}
        }
    }
    let (hal, live) = opened(system, &On::Default, master, now);
    Opened {
        on: On::Default,
        hal,
        live: live.map_err(|e| e.to_string()),
        refused,
    }
}

/// An output is there and would not open: said by which of the two it is,
/// never by its name ([`super::Audio`] says it once).
pub(super) fn tell_refused((on, error): &Refusal) {
    let error = error.as_str();
    match on {
        On::Chosen(_) => {
            ddi_log::warn!(target: "ddi::audio", error, "the chosen sound output did not open");
        }
        On::Default => {
            ddi_log::warn!(target: "ddi::audio", error, "the system's default sound output did not open");
        }
    }
}

/// What looking for the chosen output found ([`look`]).
#[derive(Default)]
pub(super) struct Look {
    /// Another output to move to, opened.
    pub opened: Option<(On, Option<hal::Latency>, Live)>,
    /// Those that are there and would not open.
    pub refused: Vec<Refusal>,
}

/// Looks for where sound belongs for `choice` while it plays on `on`,
/// and opens it where that is elsewhere: the chosen output where it is
/// there, else the system's default. Nothing opened where sound is there
/// already, so a missing output costs only the look.
pub(super) fn look(
    system: &dyn System,
    choice: Option<&SoundOutput>,
    on: &On,
    master: f32,
    now: ClockSample,
) -> Look {
    let mut found = Look::default();
    let mut try_on = |want: On| -> bool {
        if want == *on {
            return true;
        }
        match opened(system, &want, master, now) {
            (hal, Ok(live)) => {
                found.opened = Some((want, hal, live));
                return true;
            }
            (_, Err(Unopened::Refused { why, .. })) => found.refused.push((want, why)),
            (_, Err(Unopened::Missing)) => {}
        }
        false
    };
    if let Some(c) = choice
        && try_on(On::Chosen(c.id.clone()))
    {
        return found;
    }
    try_on(On::Default);
    found
}

/// The machine's outputs, through cpal's default host.
pub(crate) struct Cpal;

/// Whether the output with this id is listed for the player to choose, and
/// opened where it is chosen.
/// ALSA lists a card once for each way of opening it. Those that open the
/// hardware itself take one stream, and the game has two at a time (a
/// play's beside the menus'), so the second would be refused: only the
/// ways that share a card are listed. Nor are ALSA's name for the system's
/// default, listed already, and its sink for nothing.
fn listed(id: &str) -> bool {
    let Some(pcm) = id.strip_prefix("alsa:") else {
        return true;
    };
    let way = pcm.split(':').next().unwrap_or(pcm);
    !matches!(pcm, "default" | "null")
        && !matches!(
            way,
            "hw" | "plughw" | "front" | "rear" | "center_lfe" | "side" | "iec958" | "hdmi"
        )
        && !way.starts_with("surround")
}

impl Cpal {
    fn device(on: &On) -> Option<cpal::Device> {
        let host = cpal::default_host();
        match on {
            On::Default => host.default_output_device(),
            // By the id it was listed with. (cpal's own search by id adds a
            // device number to an ALSA name without one, and so never finds
            // `sysdefault:CARD=…`.)
            On::Chosen(id) => {
                (host.devices().ok()?).find(|d| d.id().is_ok_and(|d| d.to_string() == *id))
            }
        }
    }
}

/// A device's name as the system gives it.
pub(super) fn device_name(d: &cpal::Device) -> String {
    d.description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "output".into())
}

impl System for Cpal {
    fn list(&self) -> Result<SoundOutputs, String> {
        let host = cpal::default_host();
        let list = host
            .output_devices()
            .map_err(|e| e.to_string())?
            .filter_map(|d| {
                let id = d.id().ok()?.to_string();
                listed(&id).then(|| SoundOutput {
                    name: device_name(&d),
                    id,
                })
            })
            .collect();
        Ok(SoundOutputs {
            default: self.default_name(),
            list,
        })
    }

    fn default_name(&self) -> Option<String> {
        cpal::default_host()
            .default_output_device()
            .map(|d| device_name(&d))
    }

    fn moves_streams(&self) -> bool {
        cfg!(target_os = "macos")
    }

    fn latency(&self, on: &On) -> Option<hal::Latency> {
        hal::output_latency(on)
    }

    fn open(
        &self,
        on: &On,
        master: f32,
        now: ClockSample,
        hal: Option<hal::Latency>,
    ) -> Result<Live, Unopened> {
        let device = Cpal::device(on).ok_or(Unopened::Missing)?;
        super::open(&device, master, now, hal).map_err(|why| Unopened::Refused {
            device: device_name(&device),
            why,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::listed;

    /// Of ALSA's ways of opening a card, those that share it are listed;
    /// every other system's outputs all are.
    #[test]
    fn only_outputs_that_take_more_than_one_stream_are_listed() {
        for id in [
            "alsa:sysdefault:CARD=PCH",
            "alsa:default:CARD=PCH",
            "alsa:dmix:CARD=PCH,DEV=0",
            "alsa:pipewire",
            "alsa:pulse",
            "alsa:hwmix",
            "coreaudio:hw:0",
            "coreaudio:BuiltInSpeakerDevice",
            "wasapi:{0.0.0.00000000}.{front}",
            "pipewire:surround51",
            "",
        ] {
            assert!(listed(id), "{id}");
        }
        for id in [
            "alsa:default",
            "alsa:null",
            "alsa:hw:CARD=PCH,DEV=0",
            "alsa:hw:CARD=0,DEV=0",
            "alsa:plughw:CARD=0,DEV=3",
            "alsa:front:CARD=PCH,DEV=0",
            "alsa:rear:CARD=PCH,DEV=0",
            "alsa:center_lfe:CARD=PCH,DEV=0",
            "alsa:side:CARD=PCH,DEV=0",
            "alsa:surround21:CARD=PCH,DEV=0",
            "alsa:surround71:CARD=PCH,DEV=0",
            "alsa:iec958:CARD=PCH,DEV=0",
            "alsa:hdmi:CARD=NVidia,DEV=1",
        ] {
            assert!(!listed(id), "{id}");
        }
    }
}
