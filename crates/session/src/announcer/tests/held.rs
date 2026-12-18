//! A remark held back while the evaluation is unsettled (round S4b),
//! for a long stretch of the play (review 5, S1).

use super::*;

/// The trace takes in each of the director's entries as it comes and
/// again only while it may still change: a remark held back for a long
/// time does not have every frame convert every entry after it again
/// (counted, not timed).
#[test]
fn a_remark_held_long_has_each_entry_after_it_converted_a_few_times() {
    let mut a = announcer(&[(Line::Remark(Remark::Strong), 1.0)], 0.0, None);
    let mut audio = Fake::default();
    let t0 = TIMING.at(10.0);
    a.decide(
        &mut audio,
        t0,
        &[moments::marker("remarks_wait", t0, Some(t0), None, None)],
    );
    let remark = Raised {
        kind: "remark_strong".into(),
        ..moments::of(Line::Remark(Remark::Strong), t0 + 0.1)
    };
    a.decide(&mut audio, t0 + 0.1, &[remark]);
    assert!(
        a.director.held().is_some(),
        "{:?}",
        a.trace.entries().collect::<Vec<_>>()
    );
    let before = a.converted;
    let frames = 200;
    for i in 0..frames {
        let t = t0 + 1.0 + f64::from(i) * 0.1;
        a.decide(
            &mut audio,
            t,
            &[moments::marker("expected", t, None, None, Some(i as u32))],
        );
    }
    assert!(a.director.held().is_some());
    let converted = a.converted - before;
    assert!(
        converted <= 3 * frames as usize,
        "{converted} conversions for {frames} frames"
    );
}
