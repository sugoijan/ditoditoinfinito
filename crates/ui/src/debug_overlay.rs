//! The debug overlay's lines (Settings → General → Debug overlay): the
//! web's play writes them into its overlay (`ddi_web`'s
//! `GameLoop::debug_text`), and Settings' picture of the row draws them
//! over a play's screen as that overlay shows them (round PX-I,
//! plan `ui-levels`, section 34). One formatting for both, so
//! that the picture's lines are the overlay's own. Logs' English, never
//! translated (numbers and units a developer reads).

/// The first line: the graphics backend, frames a second, the worst
/// frame of the last second (ms) and the canvas's size in pixels.
pub fn frames_line(backend: &str, fps: f64, worst_ms: f64, [w, h]: [u32; 2]) -> String {
    format!("{backend} · {fps:.0} fps · worst {worst_ms:.1} ms · {w}×{h}")
}

/// A play's clock and timing, the overlay's second and third lines: the
/// heard song second, the frame interval, the output latency and the
/// clock's drift (ms), then the last timing error (ms, `None`: none yet),
/// their mean and deviation (ms) and the early and late counts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayFacts {
    pub song: f64,
    pub frame_ms: f64,
    pub latency_ms: f64,
    pub drift_ms: f64,
    pub last_ms: Option<f64>,
    pub mean_ms: f64,
    pub sigma_ms: f64,
    pub fast: u32,
    pub slow: u32,
}

/// [`PlayFacts`]' two lines.
pub fn play_lines(p: &PlayFacts) -> String {
    let last = p
        .last_ms
        .map(|d| format!("{d:+.1}"))
        .unwrap_or_else(|| "—".into());
    format!(
        "song {:.2} s · frame {:.1} ms · out-latency {:.1} ms · drift {:+.1} ms\nerror: last {last} ms · mean {:+.1} ms · σ {:.1} ms · fast/slow {}/{}",
        p.song, p.frame_ms, p.latency_ms, p.drift_ms, p.mean_ms, p.sigma_ms, p.fast, p.slow
    )
}

/// The sound's line: the audio context's state, its rate (Hz), the
/// master gain, the output's peak now (dBFS, `None`: silent) and the
/// play's volume.
pub fn audio_line(
    state: &str,
    rate: f32,
    master: f32,
    peak_dbfs: Option<f32>,
    volume: f32,
) -> String {
    let level = match peak_dbfs {
        Some(db) => format!("{db:.1} dBFS"),
        None => "silent".into(),
    };
    format!(
        "audio: {state} · {rate} Hz · master {master:.2} · output peak {level} · volume {volume:.2}"
    )
}

/// The devices' line: the sound path's and the display's descriptions
/// (`ddi_platform::DeviceFingerprint::label`).
pub fn devices_line(audio: &str, display: &str) -> String {
    format!("audio: {audio} · display: {display}")
}

/// The announcer's line (plan `announcer-revamp`, section 2.11): the
/// line speaking now by its folder (`None`: none), then its last
/// decision and why (its trace's entry in words; `None`: none yet).
pub fn announcer_line(speaking: Option<&str>, last: Option<&str>) -> String {
    format!(
        "announcer: speaking {} · last {}",
        speaking.unwrap_or("nothing"),
        last.unwrap_or("—")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines as the web's overlay wrote them before they were shared
    /// (round PX-I): the same text from the same numbers.
    #[test]
    fn the_lines_are_the_overlay_s() {
        assert_eq!(
            frames_line("WebGPU", 59.6, 17.44, [1280, 720]),
            "WebGPU · 60 fps · worst 17.4 ms · 1280×720"
        );
        let p = PlayFacts {
            song: 23.456,
            frame_ms: 16.67,
            latency_ms: 21.3,
            drift_ms: 0.2,
            last_ms: Some(-4.0),
            mean_ms: 1.6,
            sigma_ms: 9.24,
            fast: 14,
            slow: 11,
        };
        assert_eq!(
            play_lines(&p),
            "song 23.46 s · frame 16.7 ms · out-latency 21.3 ms · drift +0.2 ms\nerror: last -4.0 ms · mean +1.6 ms · σ 9.2 ms · fast/slow 14/11"
        );
        assert!(play_lines(&PlayFacts::default()).contains("last — ms"));
        assert_eq!(
            audio_line("Running", 48000.0, 1.0, Some(-9.84), 0.8),
            "audio: Running · 48000 Hz · master 1.00 · output peak -9.8 dBFS · volume 0.80"
        );
        assert!(audio_line("Suspended", 44100.0, 1.0, None, 1.0).contains("output peak silent"));
        assert_eq!(
            devices_line("48 kHz", "1280×720 (2×)"),
            "audio: 48 kHz · display: 1280×720 (2×)"
        );
        assert_eq!(
            announcer_line(
                Some("gameplay 100 combo"),
                Some("#3 at 10.000 gameplay ready")
            ),
            "announcer: speaking gameplay 100 combo · last #3 at 10.000 gameplay ready"
        );
        assert_eq!(
            announcer_line(None, None),
            "announcer: speaking nothing · last —"
        );
    }
}
