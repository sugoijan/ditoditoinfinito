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

/// How long a preview of `length` is heard: no shorter than its fades.
pub fn heard(length: f64) -> f64 {
    length.max(2.0 * FADE)
}

/// How long after a preview of `length` started it starts again, ms: once
/// it was heard to its end, and the pause.
pub fn again(length: f64) -> u32 {
    (heard(length) * 1000.0) as u32 + AGAIN_MS
}

/// Kept on both sides of what a preview plays, seconds: what a browser
/// that plays it at another rate reads past its end, and the parts of a
/// sample that rounding moves. At another rate Chrome and WebKit add up
/// where they read, rounded the coarser the further into a buffer it is:
/// the whole decode drifts from the exact place more than its part does,
/// by far less than a sample, and more the later the preview starts (no
/// bound is promised).
const SPARE: f64 = 0.1;

/// The part of a decoded song its preview plays ([`part`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Its frames in the song's decode.
    pub frames: std::ops::Range<usize>,
    /// Where in the part the preview starts, seconds, and what the part
    /// is to be heard later than its samples say: together they are the
    /// same place in the decode as `from` with the whole song's lead.
    pub from: f64,
    pub lead: f64,
}

/// What to keep of a decode of `frames` at `rate`, heard `lead` seconds
/// later than its samples say (an MP3's), for a preview that plays
/// `length` seconds from `from`, however often: the same samples at the
/// same moments, the place between two of them included (Chrome and
/// Firefox start at the sample nearest to it, WebKit between them).
pub fn part(from: f64, length: f64, lead: f64, rate: f64, frames: usize) -> Part {
    let at = from.max(0.0) - lead;
    let first = (((at - SPARE) * rate).floor().max(0.0) as usize).min(frames);
    let end = ((at + heard(length) + SPARE) * rate).ceil().max(0.0) as usize;
    let frames = first..end.clamp(first, frames);
    if first == 0 {
        return Part { frames, from, lead };
    }
    Part {
        frames,
        from: (at * rate - first as f64) / rate,
        lead: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How long a start of `p` waits, and the frame of the decode it
    /// begins at: as Firefox (the nearest sample) and Chrome (the nearest
    /// to 1/1024 of one) take it, and as WebKit does (between two).
    fn begins(p: &Part, rate: f64) -> ((f64, [f64; 2]), f64) {
        let at = p.from.max(0.0) - p.lead;
        let place = at.max(0.0) * rate;
        let first = p.frames.start as f64;
        let near = [place, (place * 1024.0).round() / 1024.0].map(|n| n.round() + first);
        (((-at).max(0.0), near), place + first)
    }

    #[test]
    fn a_part_plays_what_the_whole_song_does() {
        let mut cut = 0;
        for rate in [44_100.0, 48_000.0, 22_050.0] {
            for frames in [rate as usize / 2, 9 * rate as usize, 5_206_784] {
                let duration = frames as f64 / rate;
                // An MP3's lead, a work's (earlier), none; past the start.
                for lead in [0.0, 0.026_122_448_979_591_837, -0.011_995_464, 1.5] {
                    // Every 5 ms: at 44.1 kHz every other is halfway
                    // between two samples.
                    for n in (0..20_000).step_by(7) {
                        let from = start(f64::from(n) * 0.005, duration);
                        let length = length(f64::from(n % 40));
                        let whole = Part {
                            frames: 0..frames,
                            from,
                            lead,
                        };
                        let part = part(from, length, lead, rate, frames);
                        let what = format!(
                            "{from} s, {length} s, lead {lead}, {frames} at {rate}: {part:?}"
                        );
                        let (near, between) = begins(&part, rate);
                        let (whole_near, whole_between) = begins(&whole, rate);
                        assert_eq!(near, whole_near, "{what}");
                        assert!((between - whole_between).abs() < 1e-6, "{what}");
                        // All it plays is there, or the song ends before.
                        let last = (from - lead + heard(length)) * rate + 1.0;
                        assert!(part.frames.end as f64 >= last.min(frames as f64), "{what}");
                        assert!(
                            part.frames.len() as f64 <= (heard(length) + 1.0) * rate,
                            "{what}"
                        );
                        cut += usize::from(part.frames.start > 0);
                    }
                }
            }
        }
        assert!(cut > 10_000, "{cut}");
    }

    #[test]
    fn a_preview_starts_again_after_its_end() {
        assert_eq!(again(15.738), 16_338);
        // Shorter than its fades: it is heard for as long as they take.
        assert_eq!(again(0.3), 1_600);
        for tenths in 0..=300 {
            let length = f64::from(tenths) / 10.0;
            assert!(
                f64::from(again(length)) >= heard(length) * 1000.0,
                "{length}"
            );
        }
    }

    #[test]
    fn a_song_shorter_than_its_preview_is_kept_whole() {
        let whole = Part {
            frames: 0..240_000,
            from: 0.05,
            lead: 0.01,
        };
        assert_eq!(part(0.05, 12.0, 0.01, 48_000.0, 240_000), whole);
    }
}
