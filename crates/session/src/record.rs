//! What the play history keeps of a play (plan `play-history`),
//! built the same way by both shells from the session's [`PlayFacts`]:
//! what it was of, every parameter it ran with, its timing and its devices.

use ddi_chart::Song;
use ddi_engine::player::Results;
use ddi_platform::DeviceProfile;
use ddi_ui::state::history::{
    Autoplay, ChartKey, ClockSetup, Device, DrawSetup, Ending, OffsetSource, PlayRecord, PlaySetup,
    RECORD_VERSION, leave_out_no_plays,
};
use ddi_ui::state::settings::{OffsetProfile, Settings};

use crate::announcer::AnnouncerLog;
use crate::play::PlayFacts;

/// What a shell knows of a play beyond the session's facts.
pub struct Played<'a> {
    /// The song's id, and the song as stored (unshifted).
    pub song_id: &'a str,
    pub song: &'a Song,
    pub chart: usize,
    pub settings: &'a Settings,
    /// The settings as stored, so fields this version does not know are
    /// kept (`None`: `settings` written out).
    pub stored_settings: Option<serde_json::Value>,
    pub devices: Option<&'a DeviceProfile>,
    /// The display's refresh rate as the play started.
    pub refresh_hz: f64,
    /// The graphics backend's name.
    pub graphics: String,
    /// The song offset the play was shifted by, seconds.
    pub song_offset: f64,
    pub autoplay: Option<Autoplay>,
    /// Milliseconds since the Unix epoch.
    pub time: f64,
    pub app_version: &'a str,
}

/// The settings a play keeps: as stored, but for those that are no
/// play's ([`leave_out_no_plays`]).
fn kept_settings(p: &Played) -> serde_json::Value {
    let mut kept = (p.stored_settings.clone())
        .unwrap_or_else(|| serde_json::to_value(p.settings).unwrap_or_default());
    leave_out_no_plays(&mut kept);
    kept
}

/// A setting's name as stored (its serde name).
fn setting_name(v: &impl serde::Serialize) -> String {
    match serde_json::to_value(v) {
        Ok(serde_json::Value::String(s)) => s,
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

/// The record of a play; `None` when the chart is not the song's.
pub fn play_record(p: &Played, results: &Results, facts: &PlayFacts) -> Option<PlayRecord> {
    // The chart as stored (the song offset is kept apart).
    if p.chart >= p.song.charts.len() {
        return None;
    }
    let digest = p.song.chart_digest(p.chart);
    let settings = p.settings;
    let source = |o: Option<&OffsetProfile>| match o {
        Some(o) if o.calibrated => OffsetSource::Calibrated,
        Some(_) => OffsetSource::Profile,
        None => OffsetSource::Default,
    };
    let devices = p.devices;
    let clock = ClockSetup {
        audio_offset: facts.options.clock.audio_offset,
        audio_source: source(devices.and_then(|d| settings.audio_profile(&d.audio.id))),
        visual_offset: facts.options.clock.visual_offset,
        visual_source: source(devices.and_then(|d| settings.display_profile(&d.display.id))),
        audio: devices.map(|d| Device {
            id: d.audio.id.clone(),
            label: d.audio.label(),
        }),
        display: devices.map(|d| Device {
            id: d.display.id.clone(),
            label: d.display.label(),
        }),
        output_latency: facts.output_latency,
        sample_rate: facts.sample_rate,
        refresh_hz: p.refresh_hz,
        latency_min: facts.latency_min,
        latency_max: facts.latency_max,
    };
    // The skin the chart's layout is drawn with (pump's own choice for a
    // pump layout).
    let noteskin = settings.noteskin_for(&p.song.charts[p.chart].layout);
    let drawn = DrawSetup {
        noteskin: noteskin.map(str::to_string),
        note_colors: setting_name(&settings.note_colors()),
        // No skin draws a chart's own colors now.
        chart_colors: false,
        skin_params: settings.skin_params(noteskin.unwrap_or(ddi_ui::state::settings::INFINITO)),
        field_filter: settings.field_filter,
        bg_brightness: settings.bg_brightness,
        background_frame: setting_name(&settings.background_frame),
        video: setting_name(&settings.video),
        show_deltas: settings.show_deltas,
        graphics: p.graphics.clone(),
    };
    Some(PlayRecord {
        version: RECORD_VERSION,
        chart: ChartKey {
            song: p.song_id.to_string(),
            digest,
            index: p.chart as u32,
        },
        ruleset: facts.ruleset.clone(),
        options: facts.options,
        song_offset: p.song_offset,
        setup: PlaySetup {
            clock,
            drawn,
            inputs: facts.inputs.clone(),
        },
        settings: kept_settings(p),
        ended: if results.quit {
            Ending::Quit
        } else if results.failed {
            Ending::Failed
        } else {
            Ending::Finished
        },
        autoplay: p.autoplay,
        time: p.time,
        app_version: p.app_version.to_string(),
        judge_version: ddi_engine::JUDGE_VERSION,
        origin: None,
        announcer: facts.announcer.as_ref().map(AnnouncerLog::to_text),
        remarks: facts.remarks.clone(),
        presses: facts.presses.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A play keeps every setting as stored, one this version does not
    /// know too, but the sound output chosen by hand and the token the
    /// uploads carry.
    #[test]
    fn a_play_keeps_the_settings_without_what_is_no_plays() {
        let song = Song::generated(
            "",
            ddi_chart::TimingMap::constant(120.0, 0.0),
            ddi_chart::Chart::plain("dance-single", ddi_chart::Difficulty::Easy, 1, Vec::new()),
            "test",
        );
        let settings = Settings {
            speed: 2.5,
            sound_output: Some(ddi_ui::state::settings::SoundOutput {
                id: "test:one".into(),
                name: "Output One".into(),
            }),
            share_token: "token-1".into(),
            ..Settings::default()
        };
        let mut played = Played {
            song_id: "test",
            song: &song,
            chart: 0,
            settings: &settings,
            stored_settings: None,
            devices: None,
            refresh_hz: 60.0,
            graphics: String::new(),
            song_offset: 0.0,
            autoplay: None,
            time: 0.0,
            app_version: "test",
        };
        let kept = kept_settings(&played);
        assert_eq!(kept["speed"], 2.5);
        assert!(!kept.to_string().contains("Output One"), "{kept}");
        assert!(!kept.to_string().contains("token-1"), "{kept}");
        let mut stored = serde_json::to_value(&settings).unwrap();
        stored["a_field_added_later"] = 3.into();
        played.stored_settings = Some(stored.clone());
        let kept = kept_settings(&played);
        for gone in ["sound_output", "share_token"] {
            assert!(stored.as_object_mut().unwrap().remove(gone).is_some());
        }
        assert_eq!(kept, stored);
        assert_eq!(kept["a_field_added_later"], 3);
    }
}
