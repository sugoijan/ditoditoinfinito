//! Song select's previews, as both shells play them: a simfile's
//! `#SAMPLELENGTH` (12 s when it gives none, 30 s at most), faded in and
//! out; and Settings' sound previews' loops ([`mix`]).

pub mod mix;

/// Preview length when the simfile gives none, and the longest one played.
pub const DEFAULT_LENGTH: f64 = 12.0;
pub const MAX_LENGTH: f64 = 30.0;
/// The fades in and out, seconds.
pub const FADE: f64 = 0.5;
/// After the start is asked for, when it starts (context seconds).
pub const LEAD: f64 = 0.05;
/// Wait after a selection before its preview loads, ms: once the wheel
/// has settled.
pub const SETTLE_MS: u32 = 300;
/// The pause between a preview's loops, ms.
pub const AGAIN_MS: u32 = 600;

/// Where a preview starts in music `duration` seconds long: the
/// simfile's `#SAMPLESTART`, kept a second before the end.
pub fn start(sample_start: f64, duration: f64) -> f64 {
    sample_start.clamp(0.0, (duration - 1.0).max(0.0))
}

/// How long a preview plays, from the simfile's `#SAMPLELENGTH`.
pub fn length(sample_length: f64) -> f64 {
    if sample_length > 1.0 {
        sample_length.min(MAX_LENGTH)
    } else {
        DEFAULT_LENGTH
    }
}

/// How long a separate preview file (`.ssc` `#PREVIEW`) plays, from its
/// start: its `#SAMPLELENGTH` when it gives one, else the whole file
/// (StepMania takes the file's length then, `Song::TidyUpData`), at most
/// [`MAX_LENGTH`] either way; a shorter file ends sooner.
pub fn file_length(sample_length: f64) -> f64 {
    if sample_length > 0.0 {
        sample_length.min(MAX_LENGTH)
    } else {
        MAX_LENGTH
    }
}
