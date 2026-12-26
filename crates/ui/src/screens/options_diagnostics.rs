//! Settings → General → Troubleshooting's Diagnostics (plan `steam`:
//! a local preview and Copy): what a bug report
//! needs to know of the game's build and of this device, from a fixed
//! list of fields and nothing else, shown in the player's language and
//! copied in English, the same facts in the same order. Nothing is sent
//! and nothing is written: Copy hands the text to the shell's clipboard
//! (`UiRequest::CopyText`) and only when pressed.
//!
//! The fields: the game's version, its build (web or desktop) and the
//! build's profile, the system and its version as the platform reports
//! them (the web: the system's family and the browser), the graphics
//! backend, the sound output's sample rate, channels and latency, that
//! latency's parts and what of it is taken off a press's time, the
//! display's refresh rate, the audio and visual offsets in effect, and
//! how many controllers are connected with and without the standard
//! layout. A field the shell does not know is left out. Never in it: a
//! name (the player's, the machine's, a device's), a path, an id, the
//! room or account, a song.

use ddi_engine::ConnectedPad;
use ddi_l10n::UiText;
use ddi_l10n::msg::options as m;
use ddi_platform::diagnostics::{Delay, Facts, Shell};

use super::calibration::InUse;
use super::data::{Platform, trim_number};
use crate::state::settings::Settings;

/// The dialog's name among the layers.
pub const DIAGNOSTICS_DIALOG: &str = "options-diagnostics";

/// The row's id (Troubleshooting).
pub const DIAGNOSTICS: &str = "diagnostics";

/// What the dialog shows and copies.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub facts: Facts,
    /// The offsets in effect now on the devices in use (their profiles',
    /// else the defaults), milliseconds.
    pub audio_offset_ms: f64,
    pub visual_offset_ms: f64,
    /// Controllers connected now, with the standard layout and without.
    pub gamepads: usize,
    pub other_pads: usize,
}

/// The report from what the shell says (`facts`), the settings' offsets
/// on the devices `in_use`, and the controllers `connected`: of a device
/// only its offset is taken, never its id or its name.
pub fn report(
    settings: &Settings,
    connected: &[ConnectedPad],
    facts: Facts,
    in_use: &InUse,
) -> Report {
    let gamepads = connected.iter().filter(|p| p.standard).count();
    Report {
        facts,
        audio_offset_ms: settings.audio_offset_of(in_use.audio.as_deref()) * 1000.0,
        visual_offset_ms: settings.visual_offset_of(in_use.display.as_deref()) * 1000.0,
        gamepads,
        other_pads: connected.len() - gamepads,
    }
}

/// One line of the report: a fact and its value, as written.
#[derive(Clone, Debug, PartialEq)]
enum Line {
    Version(String),
    Build(Shell),
    Profile(String),
    System(String),
    Architecture(String),
    Browser(String),
    Graphics(&'static str),
    Rate(String),
    Channels(String),
    Latency(String),
    /// The latency's parts, then what is taken off (`Delay`'s).
    DelayUnmeasured,
    DelayWeb([String; 3]),
    DelayCoreAudio([String; 4]),
    DelayWhole([String; 2]),
    Refresh(String),
    AudioOffset(String),
    VisualOffset(String),
    Gamepads(String),
    OtherPads(String),
}

impl Line {
    /// The line as copied: English, the same in every language.
    fn english(&self) -> String {
        match self {
            Line::Version(v) => format!("Version: {v}"),
            Line::Build(Shell::Web) => "Build: web".into(),
            Line::Build(Shell::Desktop) => "Build: desktop".into(),
            Line::Profile(v) => format!("Build profile: {v}"),
            Line::System(v) => format!("System: {v}"),
            Line::Architecture(v) => format!("Architecture: {v}"),
            Line::Browser(v) => format!("Browser: {v}"),
            Line::Graphics(v) => format!("Graphics: {v}"),
            Line::Rate(v) => format!("Sample rate: {v} Hz"),
            Line::Channels(v) => format!("Output channels: {v}"),
            Line::Latency(v) => format!("Output latency: {v} ms"),
            Line::DelayUnmeasured => "Delay parts: not measured yet".into(),
            Line::DelayWeb([base, output, taken]) => {
                format!("Delay parts: base {base} ms · output {output} ms · taken off {taken} ms")
            }
            Line::DelayCoreAudio([buffer, safety, device, taken]) => format!(
                "Delay parts: buffer {buffer} ms · safety {safety} ms · device {device} ms · taken off {taken} ms"
            ),
            Line::DelayWhole([output, taken]) => {
                format!("Delay parts: output {output} ms · taken off {taken} ms")
            }
            Line::Refresh(v) => format!("Refresh rate: {v} Hz"),
            Line::AudioOffset(v) => format!("Audio offset: {v} ms"),
            Line::VisualOffset(v) => format!("Visual offset: {v} ms"),
            Line::Gamepads(v) => format!("Standard controllers: {v}"),
            Line::OtherPads(v) => format!("Other controllers: {v}"),
        }
    }

    /// The line as the dialog shows it, in the player's language.
    fn shown(&self) -> UiText {
        let d = |v: &str| UiText::data(v);
        match self {
            Line::Version(v) => m::diagnostics_version(d(v)),
            Line::Build(s) => m::diagnostics_build(
                match s {
                    Shell::Web => Platform::Web,
                    Shell::Desktop => Platform::Desktop,
                }
                .l10n(),
            ),
            Line::Profile(v) => m::diagnostics_profile(d(v)),
            Line::System(v) => m::diagnostics_system(d(v)),
            Line::Architecture(v) => m::diagnostics_architecture(d(v)),
            Line::Browser(v) => m::diagnostics_browser(d(v)),
            Line::Graphics(v) => m::diagnostics_graphics(d(v)),
            Line::Rate(v) => m::diagnostics_rate(d(v)),
            Line::Channels(v) => m::diagnostics_channels(d(v)),
            Line::Latency(v) => m::diagnostics_latency(d(v)),
            Line::DelayUnmeasured => m::diagnostics_delay_unmeasured(),
            Line::DelayWeb([base, output, taken]) => {
                m::diagnostics_delay_web(d(base), d(output), d(taken))
            }
            Line::DelayCoreAudio([buffer, safety, device, taken]) => {
                m::diagnostics_delay_coreaudio(d(buffer), d(safety), d(device), d(taken))
            }
            Line::DelayWhole([output, taken]) => m::diagnostics_delay_whole(d(output), d(taken)),
            Line::Refresh(v) => m::diagnostics_refresh(d(v)),
            Line::AudioOffset(v) => m::diagnostics_audio_offset(d(v)),
            Line::VisualOffset(v) => m::diagnostics_visual_offset(d(v)),
            Line::Gamepads(v) => m::diagnostics_gamepads(d(v)),
            Line::OtherPads(v) => m::diagnostics_other_pads(d(v)),
        }
    }
}

/// A word the platform reported, kept where it is one short line of
/// plain text (else left out: never a paragraph of someone's data).
fn word(v: &Option<String>) -> Option<String> {
    let v = v.as_deref()?.trim();
    (!v.is_empty() && v.chars().count() <= 64 && !v.chars().any(char::is_control))
        .then(|| v.to_string())
}

/// An offset in milliseconds with its sign ("+12", "-3.5", "0").
fn signed(ms: f64) -> String {
    let s = trim_number(ms, 1);
    if s == "0" || s.starts_with('-') {
        s
    } else {
        format!("+{s}")
    }
}

/// The line of the output latency's parts, `None` where one is no number.
fn delay_line(delay: Delay) -> Option<Line> {
    fn ms<const N: usize>(parts: [f64; N]) -> Option<[String; N]> {
        (parts.iter().all(|v| v.is_finite())).then(|| parts.map(|v| trim_number(v, 1)))
    }
    match delay {
        Delay::Unmeasured => Some(Line::DelayUnmeasured),
        Delay::Web {
            base_ms,
            output_ms,
            taken_off_ms,
        } => ms([base_ms, output_ms, taken_off_ms]).map(Line::DelayWeb),
        Delay::CoreAudio {
            buffer_ms,
            safety_ms,
            device_ms,
            taken_off_ms,
        } => ms([buffer_ms, safety_ms, device_ms, taken_off_ms]).map(Line::DelayCoreAudio),
        Delay::Whole {
            output_ms,
            taken_off_ms,
        } => ms([output_ms, taken_off_ms]).map(Line::DelayWhole),
    }
}

/// The report's lines, in their order, the unknown left out.
fn lines(r: &Report) -> Vec<Line> {
    let f = &r.facts;
    let mut out = Vec::new();
    if let Some(v) = word(&Some(f.version.clone())) {
        out.push(Line::Version(v));
    }
    out.push(Line::Build(f.shell));
    out.extend(word(&f.profile).map(Line::Profile));
    out.extend(word(&f.system).map(Line::System));
    out.extend(word(&f.architecture).map(Line::Architecture));
    out.extend(word(&f.browser).map(Line::Browser));
    out.extend(f.graphics.map(|g| Line::Graphics(g.name())));
    let a = &f.audio;
    out.extend(
        a.rate_hz
            .filter(|r| *r > 0)
            .map(|r| Line::Rate(r.to_string())),
    );
    out.extend(
        a.channels
            .filter(|c| *c > 0)
            .map(|c| Line::Channels(c.to_string())),
    );
    out.extend(
        a.output_latency_ms
            .filter(|l| l.is_finite() && *l >= 0.0)
            .map(|l| Line::Latency(trim_number(l, 1))),
    );
    out.extend(a.delay.and_then(delay_line));
    out.extend(
        f.refresh_hz
            .filter(|hz| hz.is_finite() && *hz > 0.0)
            .map(|hz| Line::Refresh(trim_number(hz, 2))),
    );
    if r.audio_offset_ms.is_finite() {
        out.push(Line::AudioOffset(signed(r.audio_offset_ms)));
    }
    if r.visual_offset_ms.is_finite() {
        out.push(Line::VisualOffset(signed(r.visual_offset_ms)));
    }
    out.push(Line::Gamepads(r.gamepads.to_string()));
    out.push(Line::OtherPads(r.other_pads.to_string()));
    out
}

/// What Copy copies: the lines in English, one a line.
pub fn copy_text(r: &Report) -> String {
    lines(r)
        .iter()
        .map(Line::english)
        .collect::<Vec<_>>()
        .join("\n")
}

/// The lines as the dialog shows them, in the player's language.
pub fn shown(r: &Report) -> Vec<UiText> {
    lines(r).iter().map(Line::shown).collect()
}

/// The dialog over Settings: its title, a note (nothing is sent, the copy
/// is English), the lines, Close (chosen first) and Copy.
pub fn dialog(env: super::Env, report: Report) -> super::dialog::DetailsDialog {
    use super::dialog::{Details, DetailsDialog, Paragraph};
    DetailsDialog::new(env, DIAGNOSTICS_DIALOG, move || {
        let mut paragraphs = vec![Paragraph::new(m::diagnostics_note(), "Muted")];
        paragraphs.extend(shown(&report).into_iter().map(|l| Paragraph {
            text: l.into(),
            color: "Text",
            gap_after: false,
        }));
        Details {
            title: m::diagnostics_title().into(),
            paragraphs,
            page: None,
            copy: [m::diagnostics_copy().into(), m::diagnostics_copied().into()],
            copy_text: copy_text(&report),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_platform::diagnostics::{AudioFacts, Graphics};
    use ddi_platform::storage::{self, MemoryStore};

    /// The headphone jack's at 256 frames.
    const CORE_AUDIO: Delay = Delay::CoreAudio {
        buffer_ms: 5.805,
        safety_ms: 1.587,
        device_ms: 2.041,
        taken_off_ms: 9.42,
    };

    fn pad(id: &str, standard: bool) -> ConnectedPad {
        ConnectedPad {
            id: id.into(),
            index: 0,
            standard,
            vendor_product: Some([0x045e, 0x0b13]),
        }
    }

    fn desktop() -> Facts {
        Facts {
            shell: Shell::Desktop,
            version: "0.1.0".into(),
            profile: Some("desktop".into()),
            system: Some("macOS 26.1".into()),
            architecture: Some("aarch64".into()),
            browser: None,
            graphics: Some(Graphics::Metal),
            audio: AudioFacts {
                rate_hz: Some(48_000),
                channels: Some(2),
                output_latency_ms: Some(10.7),
                delay: Some(CORE_AUDIO),
            },
            refresh_hz: Some(120.0),
        }
    }

    /// Settings with a device of each kind named after a person, their
    /// offsets set, and the in-use ids carrying those names.
    fn personal() -> (Settings, InUse) {
        let mut s = Settings::default();
        let audio = ddi_platform::DeviceFingerprint::new(
            ddi_platform::devices::desktop_audio_id(
                "CoreAudio",
                "Ada Example's AirPods",
                48_000,
                165,
            ),
            ddi_platform::DeviceFacts::Audio {
                name: Some("Ada Example's AirPods".into()),
                rate: 48_000,
                latency_ms: 165,
                link: None,
            },
        );
        let display = ddi_platform::DeviceFingerprint::new(
            ddi_platform::devices::desktop_display_id(
                Some("Ada Example's Studio Display"),
                2560,
                1440,
                2.0,
            ),
            "Ada Example's Studio Display",
        );
        Settings::set_profile_offset(&mut s.audio_profiles, &audio, 0.012);
        Settings::set_profile_offset(&mut s.display_profiles, &display, -0.0035);
        let in_use = InUse {
            audio: Some(audio.id.clone()),
            display: Some(display.id.clone()),
        };
        (s, in_use)
    }

    #[test]
    fn the_copy_is_the_fixed_fields_in_english() {
        storage::install(std::rc::Rc::new(MemoryStore::default()));
        ddi_l10n::set_language("en");
        let (s, in_use) = personal();
        let pads = [
            pad("Ada Example's Pad (Vendor: 045e Product: 0b13)", true),
            pad("Dance pad", false),
        ];
        let r = report(&s, &pads, desktop(), &in_use);
        assert_eq!(
            copy_text(&r),
            "Version: 0.1.0\nBuild: desktop\nBuild profile: desktop\nSystem: macOS 26.1\n\
             Architecture: aarch64\nGraphics: Metal\nSample rate: 48000 Hz\nOutput channels: 2\n\
             Output latency: 10.7 ms\n\
             Delay parts: buffer 5.8 ms · safety 1.6 ms · device 2 ms · taken off 9.4 ms\n\
             Refresh rate: 120 Hz\nAudio offset: +12 ms\n\
             Visual offset: -3.5 ms\nStandard controllers: 1\nOther controllers: 1"
        );
    }

    /// In English the preview is the copy, line for line.
    #[test]
    fn the_english_preview_is_the_copy() {
        storage::install(std::rc::Rc::new(MemoryStore::default()));
        ddi_l10n::set_language("en");
        let (s, in_use) = personal();
        let mut web = desktop();
        web.shell = Shell::Web;
        web.profile = None;
        web.system = Some("macOS".into());
        web.architecture = None;
        web.browser = Some("Firefox 146".into());
        web.graphics = Some(Graphics::WebGpu);
        for facts in [desktop(), web, Facts::default()] {
            let r = report(&s, &[pad("x", true)], facts, &in_use);
            let shown: Vec<String> = shown(&r).into_iter().map(String::from).collect();
            assert_eq!(shown.join("\n"), copy_text(&r));
        }
    }

    /// Each form of the delay's line, as shown (which is as copied, in
    /// English).
    #[test]
    fn the_delay_s_line_has_the_parts_a_shell_knows() {
        storage::install(std::rc::Rc::new(MemoryStore::default()));
        ddi_l10n::set_language("en");
        let line = |delay| {
            let mut f = desktop();
            f.audio.delay = delay;
            let r = report(&Settings::default(), &[], f, &InUse::default());
            let shown: Vec<String> = shown(&r).into_iter().map(String::from).collect();
            assert_eq!(shown.join("\n"), copy_text(&r));
            shown.into_iter().find(|l| l.starts_with("Delay parts"))
        };
        let web = |taken_off_ms| Delay::Web {
            base_ms: 5.333,
            output_ms: 16.0,
            taken_off_ms,
        };
        for (delay, want) in [
            (
                web(17.04),
                "Delay parts: base 5.3 ms · output 16 ms · taken off 17 ms",
            ),
            // Firefox's clock steps about nothing: never "-0".
            (
                web(-0.02),
                "Delay parts: base 5.3 ms · output 16 ms · taken off 0 ms",
            ),
            (
                CORE_AUDIO,
                "Delay parts: buffer 5.8 ms · safety 1.6 ms · device 2 ms · taken off 9.4 ms",
            ),
            (
                Delay::Whole {
                    output_ms: 21.3,
                    taken_off_ms: 21.3,
                },
                "Delay parts: output 21.3 ms · taken off 21.3 ms",
            ),
            (Delay::Unmeasured, "Delay parts: not measured yet"),
        ] {
            assert_eq!(line(Some(delay)).as_deref(), Some(want));
        }
        assert_eq!(line(Some(web(f64::NAN))), None);
        assert_eq!(line(None), None);
    }

    /// The copy is English in any language; the preview is the player's.
    #[test]
    fn the_copy_stays_english_in_japanese() {
        storage::install(std::rc::Rc::new(MemoryStore::default()));
        ddi_l10n::set_language("ja");
        let r = report(&Settings::default(), &[], desktop(), &InUse::default());
        let copied = copy_text(&r);
        ddi_l10n::set_language("en");
        let english = copy_text(&r);
        assert_eq!(copied, english);
        ddi_l10n::set_language("ja");
        let shown: Vec<String> = shown(&r).into_iter().map(String::from).collect();
        assert!(shown[0].starts_with("バージョン"), "{shown:?}");
        ddi_l10n::set_language("en");
    }

    /// No device's name, no id, no path, no controller's description: a
    /// name of a person in each of them never reaches the text, shown or
    /// copied.
    #[test]
    fn no_name_path_or_id_appears() {
        storage::install(std::rc::Rc::new(MemoryStore::default()));
        ddi_l10n::set_language("en");
        let (mut s, in_use) = personal();
        s.noteskin = Some("folder:/Users/adaexample/Songs/Skin".into());
        let pads = [pad("Ada Example's Pad (Vendor: 045e Product: 0b13)", true)];
        let r = report(&s, &pads, desktop(), &in_use);
        let shown: Vec<String> = shown(&r).into_iter().map(String::from).collect();
        for text in [copy_text(&r), shown.join("\n")] {
            for never in [
                "Ada",
                "Example",
                "AirPods",
                "Studio Display",
                "/Users",
                "045e",
                "045E",
                "audio:",
                "display:",
                "CoreAudio",
            ] {
                assert!(!text.contains(never), "{never} in {text}");
            }
        }
    }

    /// What the shell does not know is left out, never guessed: no refresh
    /// rate, no line for it; no sound opened, no sound lines.
    #[test]
    fn an_unknown_field_is_left_out() {
        storage::install(std::rc::Rc::new(MemoryStore::default()));
        ddi_l10n::set_language("en");
        let mut f = desktop();
        f.refresh_hz = None;
        f.audio = AudioFacts::default();
        f.graphics = None;
        f.system = Some("  ".into());
        let r = report(&Settings::default(), &[], f, &InUse::default());
        let text = copy_text(&r);
        for gone in [
            "Refresh rate",
            "Sample rate",
            "Output channels",
            "Output latency",
            "Delay parts",
            "Graphics",
            "System",
        ] {
            assert!(!text.contains(gone), "{gone} in {text}");
        }
        // The offsets in effect are known: the defaults where no device is.
        assert!(
            text.contains("Audio offset: 0 ms\nVisual offset: 0 ms"),
            "{text}"
        );
        // A word longer than a line, or with a line break, is no word.
        let mut f = desktop();
        f.system = Some("macOS\n/Users/someone".into());
        f.profile = Some("x".repeat(65));
        let text = copy_text(&report(&Settings::default(), &[], f, &InUse::default()));
        assert!(
            !text.contains("System") && !text.contains("Build profile"),
            "{text}"
        );
    }

    #[test]
    fn numbers_are_written_plainly() {
        assert_eq!(trim_number(59.94, 2), "59.94");
        assert_eq!(trim_number(120.0, 2), "120");
        assert_eq!(trim_number(10.70, 1), "10.7");
        assert_eq!(signed(12.0), "+12");
        assert_eq!(signed(-3.5), "-3.5");
        assert_eq!(signed(0.0), "0");
        assert_eq!(signed(-0.01), "0");
    }
}
