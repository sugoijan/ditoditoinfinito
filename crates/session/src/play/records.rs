//! A play's start and its end in the log (round LP,
//! `docs/plans/logging.md`, "A play's records"): one record each, made at
//! the play's edges ([`super::PlaySession::start`], and the tick that
//! ends it), never in a frame of its own. A song by its library id
//! ([`super::SessionConfig::song_id`]), never a path or a title; the
//! devices by what the timing model reads of them (a rate, a latency,
//! the offsets and whether they were calibrated), never their names.

use ddi_ui::state::history::InputDevice;

use super::{SessionConfig, SessionEvent};

/// `x` rounded to the nearest `1 / per` (`per` 10: a tenth), as a
/// record carries a measured number: the play's records' and the play
/// log's (`ddi_shell::play_log`) one rounding (round S6C).
pub fn rounded(x: f64, per: f64) -> f64 {
    (x * per).round() / per
}

/// Seconds as milliseconds, to a tenth.
fn ms(seconds: f64) -> f64 {
    rounded(seconds * 1000.0, 10.0)
}

/// Seconds to a hundredth.
fn s(seconds: f64) -> f64 {
    rounded(seconds, 100.0)
}

/// What a play started with.
pub(super) struct Start<'a> {
    pub song: Option<ddi_ui::said::Song<'a>>,
    pub chart: usize,
    pub layout: &'a str,
    pub ruleset: &'a str,
    pub purpose: &'static str,
    pub restart: bool,
    pub rate: f64,
    pub sample_rate: f64,
    /// The output ran as the play started (its latency known).
    pub running: bool,
    pub latency: f64,
    pub audio_offset: f64,
    pub visual_offset: f64,
    /// Whether this device's offsets came from a calibration run (`None`:
    /// no profile for the device, the defaults).
    pub audio_calibrated: Option<bool>,
    pub display_calibrated: Option<bool>,
    /// Controllers connected at the start.
    pub pads: usize,
    /// The song second it starts from, and the music's length.
    pub from: f64,
    pub length: f64,
}

pub(super) fn started(p: &Start<'_>) {
    ddi_log::info!(
        target: "ddi::play",
        song = p.song.map(|s| s.to_string()).as_deref(),
        chart = p.chart,
        layout = p.layout,
        ruleset = p.ruleset,
        purpose = p.purpose,
        restart = p.restart,
        rate = p.rate,
        sample_rate = p.sample_rate,
        running = p.running,
        latency_ms = ms(p.latency),
        audio_offset_ms = ms(p.audio_offset),
        visual_offset_ms = ms(p.visual_offset),
        audio_calibrated = p.audio_calibrated,
        display_calibrated = p.display_calibrated,
        pads = p.pads,
        from_s = s(p.from),
        length_s = s(p.length),
        "play started"
    );
}

/// What became of a play.
pub(super) struct End<'a> {
    pub song: Option<ddi_ui::said::Song<'a>>,
    pub chart: usize,
    pub outcome: &'static str,
    /// It ended watched (a spectator's, or a player's out of a stage).
    pub watched: bool,
    /// Host seconds from its start, and the song second it ended at.
    pub ran: f64,
    pub song_at: f64,
    /// The audio clock jumped this many times (re-anchored: the sound
    /// stalled or skipped, `ddi_engine::clock`).
    pub clock_jumps: u32,
    /// The output latency's range over the play (`None`: never known).
    pub latency: Option<(f64, f64)>,
    pub inputs: &'a [InputDevice],
}

pub(super) fn ended(p: &End<'_>) {
    let mut kinds: Vec<&str> = Vec::new();
    for d in p.inputs {
        let kind = match d {
            InputDevice::Keyboard => "keyboard",
            InputDevice::Touch => "touch",
            InputDevice::Pad { .. } => "pad",
            InputDevice::Other { .. } => "other",
        };
        if !kinds.contains(&kind) {
            kinds.push(kind);
        }
    }
    ddi_log::info!(
        target: "ddi::play",
        song = p.song.map(|s| s.to_string()).as_deref(),
        chart = p.chart,
        outcome = p.outcome,
        watched = p.watched,
        ran_s = s(p.ran),
        song_s = s(p.song_at),
        clock_jumps = p.clock_jumps,
        latency_min_ms = p.latency.map(|l| ms(l.0)),
        latency_max_ms = p.latency.map(|l| ms(l.1)),
        inputs = (!kinds.is_empty()).then(|| kinds.join(",")),
        "play ended"
    );
}

/// What the play is for, in a word: a calibration test, a kept play's
/// replay, the announcer studio's staged scene, a stage watched, a stage
/// played, the solo CPU's play, a seat's log, autoplay, a playtest from
/// a second of the song (the chart editor's), else a play.
pub(super) fn purpose(
    config: &SessionConfig,
    staged: bool,
    watched: bool,
    cpu: bool,
) -> &'static str {
    if config.calibration.is_some() {
        "calibration"
    } else if config.replay.is_some() {
        "replay"
    } else if staged {
        "scene"
    } else if watched {
        "watch"
    } else if config.opponents.is_some() {
        "stage"
    } else if cpu {
        "cpu"
    } else if config.seat.is_some() {
        "seat"
    } else if config.auto {
        "autoplay"
    } else if config.start.is_some() {
        "playtest"
    } else {
        "play"
    }
}

/// The outcome's word for the session's event (a fail's results come
/// with `Finished` after its hold, or `Aborted` where a quit cut it short).
pub(super) fn outcome(event: &SessionEvent, failed: bool) -> &'static str {
    match event {
        SessionEvent::Finished { .. } | SessionEvent::Failed { .. } if failed => "failed",
        SessionEvent::Finished { .. } | SessionEvent::Failed { .. } => "finished",
        SessionEvent::Aborted { .. } => "quit",
        SessionEvent::Interrupted => "interrupted",
        SessionEvent::Restart => "restarted",
        SessionEvent::SceneOver => "scene over",
    }
}
