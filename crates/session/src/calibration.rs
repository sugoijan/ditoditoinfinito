//! Calibration through the real gameplay path (moved from
//! `crates/web/src/calibration.rs` in plan `desktop` step 7.1).
//!
//! A generated 120 BPM chart with a click baked into the audio at every note
//! is played with a wide-window ruleset so each hit's signed error is
//! recorded. While the test runs, the session applies the mean error of each
//! batch of hits as a temporary offset and keeps measuring, until the
//! residual mean is no longer statistically distinguishable from zero
//! (|mean| ≤ 2σ/√n) or the chart ends. Saving adds the accumulated
//! correction to the setting.
//!
//! The two offsets are separable: changing the audio offset moves the judged
//! timeline and the drawn arrows together, so the **arrows-only** (muted)
//! test measures display lag independently of the audio offset, and the
//! **sound-only** test (arrows hidden, any key accepted) measures the audio
//! path independently of the visual offset. The **combined** test is a check
//! that should read near zero after both; a significant remainder can be
//! applied as a fine-tune to the audio offset.

use ddi_chart::{Chart, Difficulty, Note, NoteKind, Song, Tick, TimingMap};
use ddi_engine::calibration::rough::Measured;
use ddi_platform::AudioBackend;
use ddi_ui::screens::prompt::PromptState;
use ddi_ui::state::settings::Settings;
use ddi_ui::state::sound_check::{self, Check, Ran};

/// Beat grid. Notes sit on beats 0, 1 and 2 of every four-beat group with a
/// rest on beat 3: gaps of 0.6 s, 0.6 s and 1.2 s. Every gap exceeds twice
/// `MAX_OFFSET` (0.5 s) so windows never overlap, and the pattern is not
/// periodic at the note spacing, so a press stream one note late lines up
/// after the short gaps but misses after every rest and is flagged.
pub const BPM: f64 = 100.0;
/// Beats of lead-in (clicks only, no notes): one full group.
pub const LEAD_IN_BEATS: i64 = 4;
/// Groups of three notes; the test ends early on convergence.
pub const GROUPS: i64 = 24;
pub const NOTES: i64 = GROUPS * 3;
/// Lane used by the sound-only test (any key maps to it).
pub const AUDIO_LANE: u8 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalMode {
    Combined,
    Audio,
    Visual,
    /// The rough check of a sound output, which the game asks for by
    /// itself (`ddi_ui::state::sound_check`, an experiment): its own chart
    /// and range, nothing moved while it runs
    /// ([`ddi_engine::calibration::rough`]).
    Rough,
}

/// The rough check's clicks: three and a pause, as the tests', slower.
/// Its gaps (0.67 s) are wider than twice its range (0.6 s). PROPOSED.
pub const ROUGH_BPM: f64 = 90.0;
/// Its groups of three, the first only listened to. PROPOSED.
pub const ROUGH_GROUPS: i64 = 6;
/// The silence before its first click, seconds. PROPOSED.
pub const ROUGH_LEAD_IN: f64 = 1.5;

impl CalMode {
    /// The test `s` names (never the rough check, which only the start
    /// menu opens).
    pub fn parse(s: &str) -> CalMode {
        match s {
            "audio" => CalMode::Audio,
            "visual" => CalMode::Visual,
            _ => CalMode::Combined,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            CalMode::Combined => "combined",
            CalMode::Audio => "audio",
            CalMode::Visual => "visual",
            CalMode::Rough => "rough",
        }
    }

    /// The test's name, as its start prompt titles it.
    pub fn title(self) -> String {
        use ddi_l10n::msg::pages as m;
        match self {
            CalMode::Combined => m::calibration_run_combined_title(),
            CalMode::Audio => m::calibration_run_audio_title(),
            CalMode::Visual => m::calibration_run_visual_title(),
            CalMode::Rough => m::sound_check_title(),
        }
        .into()
    }

    /// What to do in it, under the title.
    pub fn hint(self) -> String {
        use ddi_l10n::msg::pages as m;
        match self {
            CalMode::Combined => m::calibration_run_combined_hint(),
            CalMode::Audio => m::calibration_run_audio_hint(),
            CalMode::Visual => m::calibration_run_visual_hint(),
            CalMode::Rough => m::sound_check_what("keys"),
        }
        .into()
    }

    /// The step that follows in the guided flow.
    pub fn next(self) -> Option<CalMode> {
        match self {
            CalMode::Visual => Some(CalMode::Audio),
            CalMode::Audio => Some(CalMode::Combined),
            CalMode::Combined | CalMode::Rough => None,
        }
    }

    pub fn hide_notes(self) -> bool {
        self.any_key()
    }

    pub fn muted(self) -> bool {
        self == CalMode::Visual
    }

    /// Whether any bound key should count for the single calibration lane.
    pub fn any_key(self) -> bool {
        matches!(self, CalMode::Audio | CalMode::Rough)
    }

    /// Its clicks' speed.
    pub fn bpm(self) -> f64 {
        self.grid().0
    }

    /// Its clicks' speed, and its groups of three.
    fn grid(self) -> (f64, i64) {
        match self {
            CalMode::Rough => (ROUGH_BPM, ROUGH_GROUPS),
            _ => (BPM, GROUPS),
        }
    }

    /// Adds `correction` to the offset in effect: the active device's
    /// profile when one is known, else the default for unknown devices.
    pub fn apply(
        self,
        settings: &mut Settings,
        devices: Option<&ddi_platform::DeviceProfile>,
        correction: f64,
    ) {
        match self {
            CalMode::Combined | CalMode::Audio | CalMode::Rough => {
                let current = settings.audio_offset_for(devices.map(|d| &d.audio));
                match devices {
                    Some(d) => Settings::set_profile_offset(
                        &mut settings.audio_profiles,
                        &d.audio,
                        current + correction,
                    ),
                    None => settings.audio_offset = (current + correction).clamp(-0.5, 0.5),
                }
            }
            CalMode::Visual => {
                let current = settings.visual_offset_for(devices.map(|d| &d.display));
                match devices {
                    Some(d) => Settings::set_profile_offset(
                        &mut settings.display_profiles,
                        &d.display,
                        current + correction,
                    ),
                    None => settings.visual_offset = (current + correction).clamp(-0.5, 0.5),
                }
            }
        }
    }
}

pub use ddi_engine::calibration::{Calibrator, MAX_OFFSET, MIN_RESIDUAL, MIN_STEP, Outcome};

/// Whether run `o`'s correction is worth saving: enough hits, none of it
/// unreliable, more than noise.
pub fn meaningful(o: &Outcome) -> bool {
    o.hits >= MIN_RESIDUAL as u32
        && !o.out_of_range
        && !o.unreliable()
        && o.total().abs() >= MIN_STEP
        && (o.rounds > 0 || o.residual_significant())
}

/// What a run came to, settled (plan `quiet-calibration`): a
/// meaningful correction added to the offset in effect
/// ([`CalMode::apply`]), nothing otherwise (but the sound check's answer,
/// [`sound_check::found_right`]), and a line for calibration's
/// menu saying so plainly (`ddi_ui::screens::calibration::note_last_run`,
/// its message `run_line`'s).
pub struct Settled {
    /// The correction was added.
    pub applied: bool,
    /// The settings changed: save them.
    pub changed: bool,
    pub line: String,
}

/// Settles run `o` of `mode` on `settings` for `devices` (`None`: the
/// defaults); `device_changed`: a device changed during the run, so its
/// measure is of nothing.
pub fn settle(
    o: &Outcome,
    mode: CalMode,
    settings: &mut Settings,
    devices: Option<&ddi_platform::DeviceProfile>,
    device_changed: bool,
) -> Settled {
    use ddi_ui::screens::calibration::{RunEnd, run_line};
    if device_changed {
        return Settled {
            applied: false,
            changed: false,
            line: run_line(mode.id(), RunEnd::DeviceChanged),
        };
    }
    let unusable = o.out_of_range || o.unreliable() || o.hits < MIN_RESIDUAL as u32;
    if unusable {
        return Settled {
            applied: false,
            changed: false,
            line: run_line(
                mode.id(),
                RunEnd::Unreliable {
                    out_of_range: o.out_of_range,
                },
            ),
        };
    }
    if !meaningful(o) {
        // An output found right needs no check of the game's own.
        let answered = matches!(mode, CalMode::Audio | CalMode::Combined)
            && devices.is_some_and(|d| sound_check::found_right(settings, &d.audio));
        return Settled {
            applied: false,
            changed: answered,
            line: run_line(mode.id(), RunEnd::Right),
        };
    }
    mode.apply(settings, devices, o.total());
    let now = match mode {
        CalMode::Visual => settings.visual_offset_for(devices.map(|d| &d.display)),
        _ => settings.audio_offset_for(devices.map(|d| &d.audio)),
    };
    Settled {
        applied: true,
        changed: true,
        line: run_line(mode.id(), RunEnd::Set { seconds: now }),
    }
}

/// A sound check's run is over: what it `measured` on the output `ran`
/// names settled ([`Check::settle`]) and kept, and its card put on
/// `prompt`. The settings as they are now. To the log go numbers alone,
/// never the output's name.
pub fn settle_check(
    check: &mut Check,
    measured: &Measured,
    ran: Ran<'_>,
    device_changed: bool,
    prompt: &mut PromptState,
) -> Settings {
    let mut settings = Settings::load();
    let end = check.settle(&mut settings, measured, ran, device_changed);
    settings.save();
    ddi_ui::screens::sound_check::show_end(prompt, end, measured);
    let tenths = |s: f64| (s * 10_000.0).round() / 10.0;
    ddi_log::debug!(
        target: "ddi::play",
        verdict = ?measured.verdict,
        end = ?end,
        mean_ms = tenths(measured.mean),
        spread_ms = tenths(measured.sd),
        hits = measured.hits,
        misses = measured.misses,
        "a sound check measured"
    );
    settings
}

/// The generated song: beat 0 at 0 s, notes on beats `LEAD_IN_BEATS..`
/// (the rough check's: from beat 0, after its silence).
pub fn song(mode: CalMode) -> Song {
    let lanes = [0u8, 1, 2, 3, 1, 0, 3, 2];
    let (bpm, groups) = mode.grid();
    let (first, start) = match mode {
        CalMode::Rough => (0, ROUGH_LEAD_IN),
        _ => (LEAD_IN_BEATS, 0.0),
    };
    let notes = (0..groups * 3)
        .map(|i| {
            let lane = if mode.any_key() {
                AUDIO_LANE
            } else {
                lanes[(i as usize) % lanes.len()]
            };
            // Three notes then a rest: beats 0, 1, 2 of each four-beat group.
            let beat = first + (i / 3) * 4 + (i % 3);
            Note::new(Tick::from_beats(beat), lane, NoteKind::Tap)
        })
        .collect();
    let timing = TimingMap::constant(bpm, -start);
    Song::generated(
        "Calibration",
        timing,
        Chart {
            name: "calibration".into(),
            ..Chart::plain("dance-single", Difficulty::Beginner, 1, notes)
        },
        "generated",
    )
}

/// The click and the click on a note, as Settings' Calibration picture
/// draws them.
pub use ddi_ui::screens::options_calibration::{NOTE_CLICK, click};
/// The softer click on a lead-in beat (the metronome's on other beats).
pub const BEAT_CLICK: (f32, f32) = (0.35, 660.0);

/// The click track's samples at `rate`: a sharp click at every note (and
/// a softer one on each lead-in beat), 1 s of silence after the last
/// group.
pub fn click_samples(rate: f32, song: &Song) -> Vec<f32> {
    let notes = &song.charts[0].notes;
    let at = |beat: i64| song.timing.seconds_at(Tick::from_beats(beat));
    let beat_of = |n: Option<&Note>| n.map_or(0, |n| n.tick.beat() as i64);
    let (first, last) = (beat_of(notes.first()), beat_of(notes.last()));
    let total = at(last + 2) + 1.0;
    let len = (total * rate as f64) as usize;
    let mut data = vec![0.0f32; len];
    let (soft, sharp) = (click(rate, BEAT_CLICK), click(rate, NOTE_CLICK));
    let mut add = |at: f64, click: &[f32]| {
        let start = (at * rate as f64) as usize;
        for (v, c) in data.iter_mut().skip(start).zip(click) {
            *v += c;
        }
    };
    for b in 0..first {
        add(at(b), &soft);
    }
    for n in notes {
        add(song.timing.seconds_at(n.tick), &sharp);
    }
    data
}

/// The click track as a mono buffer of `audio`, at its rate.
pub fn click_track<A: AudioBackend>(audio: &A, song: &Song) -> Option<A::Buffer> {
    let rate = audio.sample_rate() as f32;
    audio
        .buffer_from_pcm(vec![click_samples(rate, song)], f64::from(rate))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gaps must all exceed twice the judge window (no overlap) and must not
    /// be uniform (a press stream one note off has to produce misses).
    #[test]
    fn chart_is_non_periodic_and_windows_never_overlap() {
        let song = song(CalMode::Combined);
        let t: Vec<f64> = song.charts[0]
            .notes
            .iter()
            .map(|n| song.timing.seconds_at(n.tick))
            .collect();
        let gaps: Vec<f64> = t.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().all(|g| *g > 2.0 * MAX_OFFSET + 0.05));
        assert!((gaps[0] - 0.6).abs() < 1e-9 && (gaps[2] - 1.2).abs() < 1e-9);
    }

    /// The rough check's gaps are wider than twice its own range, its
    /// first click comes after a silence with no softer clicks, and its
    /// counted presses are 15.
    #[test]
    fn the_rough_check_s_chart_keeps_its_range() {
        use ddi_engine::calibration::rough;
        let song = song(CalMode::Rough);
        let t: Vec<f64> = song.charts[0]
            .notes
            .iter()
            .map(|n| song.timing.seconds_at(n.tick))
            .collect();
        assert!((t[0] - ROUGH_LEAD_IN).abs() < 1e-9);
        let gaps: Vec<f64> = t.windows(2).map(|w| w[1] - w[0]).collect();
        assert!(gaps.iter().all(|g| *g > 2.0 * rough::RANGE + 0.05));
        assert!((gaps[0] - 2.0 / 3.0).abs() < 1e-9 && (gaps[2] - 4.0 / 3.0).abs() < 1e-9);
        assert_eq!(t.len() - rough::LISTEN, 15);
        assert!(t[t.len() - 1] < 18.0, "short");
        let data = click_samples(48_000.0, &song);
        assert!(data[..70_000].iter().all(|s| s.abs() < 1e-3));
        assert!(data[72_000..72_200].iter().any(|s| s.abs() > 0.5));
        // An address or `--calibrate` never names it.
        assert_eq!(CalMode::parse("rough"), CalMode::Combined);
    }

    #[test]
    fn the_sound_only_test_uses_one_lane_and_the_track_clicks_on_notes() {
        let song = song(CalMode::Audio);
        assert!(song.charts[0].notes.iter().all(|n| n.lane == AUDIO_LANE));
        assert_eq!(song.charts[0].notes.len() as i64, NOTES);
        let data = click_samples(48_000.0, &song);
        let beat = 60.0 / BPM;
        let total = (LEAD_IN_BEATS + GROUPS * 4) as f64 * beat + 1.0;
        assert_eq!(data.len(), (total * 48_000.0) as usize);
        // Loud at the first note, silent just before it.
        let at = (song.timing.seconds_at(song.charts[0].notes[0].tick) * 48_000.0) as usize;
        assert!(data[at..at + 200].iter().any(|s| s.abs() > 0.5));
        assert!(data[at - 2000..at].iter().all(|s| s.abs() < 1e-3));
    }

    /// A run that found the timing right.
    fn right() -> Outcome {
        Outcome {
            correction: 0.0,
            residual_mean: 0.001,
            residual_sd: 0.005,
            residual_n: 40,
            trimmed: 0,
            ignored: 0,
            rounds: 0,
            converged: true,
            out_of_range: false,
            hits: 40,
            misses: 0,
        }
    }

    /// Found right by a sound test, an output is known to the sound check
    /// as one it measured fine, while its switch is on; with the switch off
    /// such a run changes nothing at all, as before the check.
    #[test]
    fn a_run_that_found_the_sound_right_answers_the_sound_check() {
        use ddi_ui::state::sound_check::{Asked, why};
        assert!(!meaningful(&right()));
        let tv = devices();
        for (on, mode, answered) in [
            (true, CalMode::Audio, true),
            (true, CalMode::Combined, true),
            (true, CalMode::Visual, false),
            (false, CalMode::Audio, false),
            (false, CalMode::Combined, false),
        ] {
            let mut s = Settings {
                sound_check: on,
                ..Settings::default()
            };
            s.register_devices(&tv);
            let before = s.clone();
            let settled = settle(&right(), mode, &mut s, Some(&tv), false);
            assert!(!settled.applied);
            assert_eq!(settled.changed, answered, "{mode:?}, {on}");
            assert_eq!(s != before, answered);
            assert_eq!(on && why(&s, &tv.audio).is_none(), answered);
            if answered {
                let p = &s.audio_profiles[0];
                assert_eq!((p.asked, p.calibrated), (Some(Asked::Fine), false));
                // Found right again: nothing more to keep.
                let again = settle(&right(), mode, &mut s, Some(&tv), false);
                assert!(!again.changed);
            }
        }
        // An answer there already stays.
        let mut s = Settings {
            sound_check: true,
            ..Settings::default()
        };
        s.register_devices(&tv);
        s.audio_profiles[0].asked = Some(Asked::Skipped);
        let before = s.clone();
        assert!(!settle(&right(), CalMode::Audio, &mut s, Some(&tv), false).changed);
        assert_eq!(s, before);
    }

    /// A television that says 60 ms.
    fn devices() -> ddi_platform::DeviceProfile {
        use ddi_platform::DeviceFingerprint;
        let audio = DeviceFingerprint::new(
            ddi_platform::devices::desktop_audio_id("CoreAudio", "TV", 48_000, 60),
            ddi_platform::DeviceFacts::Audio {
                name: Some("TV".into()),
                rate: 48_000,
                latency_ms: 60,
                link: None,
            },
        );
        ddi_platform::DeviceProfile {
            audio,
            display: DeviceFingerprint::new("display:tv", "TV"),
        }
    }
}
