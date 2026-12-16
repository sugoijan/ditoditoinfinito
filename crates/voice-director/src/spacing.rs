//! When a play's remarks may begin (round S2d, [`crate::Spacing::start`]):
//! read from the notes' times alone, as a pure function, for whoever
//! raises the marker ([`crate::Tag::Opens`]). The director is told the
//! time; it never reads notes.

use crate::rules::Start;

/// The song time by which `start` is reached: `start.seconds` of running
/// time since the first note (from a note to the next where they are at
/// most `break_after` apart, as the comeback counts it: a break pauses
/// the count, it does not empty it) and `start.notes` notes judged, both;
/// `notes` every judged note's time, in any order. `None` where the play
/// never reaches it.
pub fn opens(start: &Start, break_after: f64, notes: &[f64]) -> Option<f64> {
    let mut notes: Vec<f64> = notes.iter().copied().filter(|t| t.is_finite()).collect();
    notes.sort_by(f64::total_cmp);
    let first = *notes.first()?;
    let counted = match start.notes {
        0 => first,
        n => *notes.get(n as usize - 1)?,
    };
    let mut ran = 0.0;
    let mut running = (start.seconds <= 0.0).then_some(first);
    for w in notes.windows(2) {
        if running.is_some() {
            break;
        }
        let gap = w[1] - w[0];
        if gap > break_after {
            continue;
        }
        if ran + gap >= start.seconds {
            running = Some(w[0] + (start.seconds - ran));
        }
        ran += gap;
    }
    Some(running?.max(counted))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn every(from: f64, to: f64, step: f64) -> Vec<f64> {
        let n = ((to - from) / step).round() as usize;
        (0..=n).map(|k| from + k as f64 * step).collect()
    }

    #[test]
    fn both_the_running_time_and_the_notes_are_reached() {
        let start = Start {
            seconds: 15.0,
            notes: 40,
        };
        // A note a quarter second from 2 s: 15 s of notes at 17 s, the
        // fortieth note at 11.75 s.
        let notes = every(2.0, 60.0, 0.25);
        assert_eq!(opens(&start, 2.0, &notes), Some(17.0));
        // A note every two seconds: the fortieth note comes later.
        let sparse = every(2.0, 120.0, 2.0);
        assert_eq!(opens(&start, 2.0, &sparse), Some(80.0));
        // Too few notes: never.
        assert_eq!(opens(&start, 2.0, &every(0.0, 5.0, 0.25)), None);
        assert_eq!(opens(&start, 2.0, &[]), None);
    }

    #[test]
    fn a_break_pauses_the_count() {
        let start = Start {
            seconds: 15.0,
            notes: 10,
        };
        // 10 s of notes, a 20 s break, then notes again: the count goes
        // on 5 s after the break.
        let mut notes = every(0.0, 10.0, 0.5);
        notes.extend(every(30.0, 60.0, 0.5));
        assert_eq!(opens(&start, 2.0, &notes), Some(35.0));
        // In any order.
        notes.reverse();
        assert_eq!(opens(&start, 2.0, &notes), Some(35.0));
    }
}
