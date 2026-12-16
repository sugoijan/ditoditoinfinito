//! When a play's remarks may begin (round S2d, [`crate::Spacing::start`]):
//! read from the notes' times alone, as a pure function, for whoever
//! raises the marker ([`crate::Tag::Opens`]). The director is told the
//! time; it never reads notes.

use crate::rules::Start;

/// The song time by which `start` is reached: `start.seconds` of
/// running time since the first note (from a note to the next where they
/// are at most `break_after` apart, as the comeback counts it: a break
/// pauses the count, it does not empty it), and either `start.notes`
/// notes judged or `start.or_seconds` of running time, whichever comes
/// first; `notes` every judged note's time, in any order. `None` where
/// the play never reaches it.
pub fn opens(start: &Start, break_after: f64, notes: &[f64]) -> Option<f64> {
    let mut notes: Vec<f64> = notes.iter().copied().filter(|t| t.is_finite()).collect();
    notes.sort_by(f64::total_cmp);
    let counted = match start.notes {
        0 => notes.first().copied(),
        n => notes.get(n as usize - 1).copied(),
    };
    let ran = running(&notes, break_after, start.seconds)?;
    let either = match (counted, running(&notes, break_after, start.or_seconds)) {
        (Some(a), Some(b)) => a.min(b),
        (a, b) => a.or(b)?,
    };
    Some(ran.max(either))
}

/// The song time at which `seconds` of running time since the first of
/// `notes` (sorted) have come, gaps longer than `break_after` not
/// counting; `None` where they never do.
fn running(notes: &[f64], break_after: f64, seconds: f64) -> Option<f64> {
    let first = *notes.first()?;
    if seconds <= 0.0 {
        return Some(first);
    }
    let mut ran = 0.0;
    for w in notes.windows(2) {
        let gap = w[1] - w[0];
        if gap > break_after {
            continue;
        }
        if ran + gap >= seconds {
            return Some(w[0] + (seconds - ran));
        }
        ran += gap;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every(from: f64, to: f64, step: f64) -> Vec<f64> {
        let n = ((to - from) / step).round() as usize;
        (0..=n).map(|k| from + k as f64 * step).collect()
    }

    fn start() -> Start {
        Start {
            seconds: 15.0,
            notes: 40,
            or_seconds: 20.0,
        }
    }

    /// A dense chart: 15 s of notes and the fortieth note decide (the
    /// notes long before 20 s).
    #[test]
    fn on_a_dense_chart_the_notes_decide() {
        // A note a quarter second from 2 s: the fortieth at 11.75 s, 15 s
        // of notes at 17 s.
        assert_eq!(opens(&start(), 2.0, &every(2.0, 60.0, 0.25)), Some(17.0));
        // A note every 0.45 s: the fortieth at 2 + 39 × 0.45 = 19.55 s,
        // past 15 s of notes and before 20.
        let notes = every(2.0, 60.0, 0.45);
        let at = opens(&start(), 2.0, &notes).unwrap();
        assert!((at - 19.55).abs() < 1e-9, "{at}");
    }

    /// A sparse chart: 20 s of notes come before its fortieth note.
    #[test]
    fn on_a_sparse_chart_twenty_seconds_decide() {
        // A note every 1.5 s from 2 s: the fortieth at 60.5 s, 20 s of
        // notes at 22 s.
        assert_eq!(opens(&start(), 2.0, &every(2.0, 120.0, 1.5)), Some(22.0));
        // Thirty notes over 40 s (a note every 1.38 s or so) opens at
        // 20 s of notes.
        let thirty: Vec<f64> = (0..30).map(|k| 1.0 + k as f64 * 40.0 / 29.0).collect();
        assert_eq!(opens(&start(), 2.0, &thirty), Some(21.0));
    }

    /// Less than 15 s of notes: never, however many notes.
    #[test]
    fn a_chart_of_less_than_fifteen_seconds_of_notes_never_opens() {
        assert_eq!(opens(&start(), 2.0, &every(0.0, 14.0, 0.1)), None);
        assert_eq!(opens(&start(), 2.0, &[]), None);
        // Fewer than 40 notes and less than 20 s of notes: never either.
        assert_eq!(opens(&start(), 2.0, &every(0.0, 18.0, 1.0)), None);
    }

    /// A break pauses both counts of time.
    #[test]
    fn a_break_pauses_both_counts() {
        // 10 s of notes, a 20 s break, then a note every second: 15 s of
        // notes at 35 s, 20 s at 40 s (the fortieth note at 59 s).
        let mut notes = every(0.0, 10.0, 1.0);
        notes.extend(every(30.0, 120.0, 1.0));
        assert_eq!(opens(&start(), 2.0, &notes), Some(40.0));
        // In any order.
        notes.reverse();
        assert_eq!(opens(&start(), 2.0, &notes), Some(40.0));
        // The notes may decide past a break: a note every half second,
        // 21 before it; 15 s of notes at 35 s, the fortieth note at 39 s,
        // 20 s of notes at 40 s.
        let mut dense = every(0.0, 10.0, 0.5);
        dense.extend(every(30.0, 60.0, 0.5));
        assert_eq!(opens(&start(), 2.0, &dense), Some(39.0));
    }

    /// Danger: 5 s and 10 notes, or 8 s.
    #[test]
    fn danger_opens_at_five_seconds_and_ten_notes_or_eight_seconds() {
        let danger = crate::Spacing::default().danger.start;
        assert_eq!(opens(&danger, 2.0, &every(0.0, 30.0, 0.25)), Some(5.0));
        assert_eq!(opens(&danger, 2.0, &every(0.0, 30.0, 1.5)), Some(8.0));
    }
}
