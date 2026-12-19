//! Round EA, part A2 (review 5, L2): a stored replay's voice is a stored
//! one from the start, and each stored take is ready for its lines once
//! it is read, checked and decoded, in the order the log first says them
//! (the opening's first); a line whose take is not ready at its time is
//! said late within [`crate::announcer::LATE_AT_MOST`] where it still
//! ends before the next line the log starts, else left out, the trace
//! saying it was not decoded in time; never out of order. The loader
//! here is scripted as the shells load (a file read, or a sound decoded,
//! at each step), its steps taken at frames of the test's own clock,
//! never by sleeping.

use std::collections::VecDeque;

use super::mended::{Day, pack_of, sound_of};
use super::*;
use crate::announcer::Voice;
use crate::announcer::kept::{Plan, PlayVoice, Read, Takes, stored_takes};

/// What the loader does at a step.
type Step = Box<dyn FnOnce(&mut Voice<f64>)>;

/// The steps the shells take to load the replay's voice of the play's own
/// announcer from `log`, the pack as `day` has it ([`crate::announcer::kept::Reading`]):
/// each file read and checked, then decoded, a step each; `never`'s sound
/// never decoded.
fn loader(p: &Played, log: &AnnouncerLog, day: Day, never: Option<Line>) -> VecDeque<Step> {
    let (kept, bytes) = pack_of(day);
    let read = move |path: &str| {
        bytes
            .iter()
            .find(|(f, _)| f == path)
            .map(|(_, b)| b.clone().into_bytes())
    };
    let of = PlayVoice::of_play(KEY.into(), &voiced(), &p.song, 3, false, None, || None).of;
    let takes = Takes::Replay {
        seed: log.seed,
        stored: Some(stored_takes(log)),
    };
    let plan = Plan::make(&takes, KEY, &kept, of, |_| true).expect("planned");
    let mut steps: VecDeque<Step> = VecDeque::new();
    // A stored voice from the start.
    let made = plan.made.clone();
    let expect: Vec<(Line, usize)> = plan.wanted.iter().map(|(l, f)| (*l, f.len())).collect();
    steps.push_back(Box::new(move |v| {
        if let Some(made) = made {
            v.set_made(made);
        }
        v.expect_sounds(expect);
    }));
    // Each take read and checked, then decoded, a step each.
    let mut reading = plan.reading();
    while let Some(job) = reading.next_job() {
        let b = read(job.file.as_str());
        let read = reading.read(&job, b.as_deref(), true);
        steps.push_back(Box::new(|_| {}));
        let line = job.line;
        steps.push_back(Box::new(move |v| match read {
            Read::Decode { take, .. } if Some(line) != never => {
                let b = b.unwrap();
                let (len, tail) = sound_of(std::str::from_utf8(&b).unwrap());
                let path = job.file.as_str();
                v.add_sound(line, Some(job.rank), Some(path), take, len, tail);
            }
            Read::Mend(m) => v.mend(&m),
            _ => {}
        }));
    }
    steps
}

/// The replay of `p` told by `log`, its voice loaded by `steps`, a step
/// each frame from its first: its session.
fn replayed(
    p: &Played,
    log: &AnnouncerLog,
    mut steps: VecDeque<Step>,
) -> PlaySession<FakeAudio, FakeInputs> {
    let voice: SharedVoice<f64> = Default::default();
    let text = log.to_text();
    let (mut s, clock) = replay_session(
        p,
        |r| r["announcer"] = serde_json::Value::String(text),
        Some(voice.clone()),
        &voiced(),
        0.04,
    );
    let start = *clock.borrow();
    loop {
        if let Some(step) = steps.pop_front() {
            step(&mut voice.borrow_mut());
        }
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        let (_, event) = s.tick(HostTime(now));
        if event.is_some() {
            return s;
        }
        assert!(now - start < 300.0, "the replay ends");
    }
}

/// The kept full combo and its log.
fn kept() -> (Played, AnnouncerLog) {
    let p = play(3, &voiced(), true, &[], |_| {});
    let log = log_of(&p);
    (p, log)
}

/// The lines the replay said in play, in order (not the results').
fn said(s: &PlaySession<FakeAudio, FakeInputs>, log: &AnnouncerLog) -> Vec<String> {
    let end = log.lines.last().unwrap().start;
    s.announcer_trace()
        .said_in_order()
        .into_iter()
        .filter(|sp| s.timing.song_at(sp.start) <= end + 1e-6)
        .map(|sp| sp.line)
        .collect()
}

/// The replay starts with its voice still loading: the opening's takes,
/// the first the log says, are ready first, and the opening is said (at
/// most [`crate::announcer::LATE_AT_MOST`] late); every line of the log
/// is said, in its order.
#[test]
fn a_replay_says_its_opening_while_its_voice_loads() {
    let (p, log) = kept();
    let s = replayed(&p, &log, loader(&p, &log, Day::Same, None));
    let lines: Vec<String> = log.lines.iter().map(|l| l.line.clone()).collect();
    assert_eq!(said(&s, &log), lines);
    let first = s.announcer_trace().said_in_order()[0].start;
    let at = s.timing.at(log.lines[0].start);
    assert!(
        first >= at && first <= at + crate::announcer::LATE_AT_MOST,
        "the opening at {first} for {at}"
    );
}

/// A take never decoded: its line is left out, the trace saying it was
/// not decoded in time; the rest are said, in the log's order.
#[test]
fn a_take_never_ready_leaves_its_line_out_and_the_rest_go_on() {
    let (p, log) = kept();
    let never = Line::parse(&log.lines[3].line).unwrap();
    let s = replayed(&p, &log, loader(&p, &log, Day::Same, Some(never)));
    let lines: Vec<String> = (log.lines.iter())
        .filter(|l| l.line != never.folder())
        .map(|l| l.line.clone())
        .collect();
    assert_eq!(said(&s, &log), lines);
    assert!(
        s.announcer_trace().missing().contains(&never.folder()),
        "{:?}",
        s.announcer_trace().missing()
    );
}

/// A take found changed as the voice loads, after the opening was said
/// with the takes as they were: replaced for its own sayings alone (round
/// FD's rule, take by take as they come); every line of the log said, in
/// its order, the trace naming the take replaced.
#[test]
fn a_take_found_changed_as_the_voice_loads_is_replaced_for_its_own_sayings() {
    let (p, log) = kept();
    let changed = Line::parse(&log.lines.last().unwrap().line).unwrap();
    let s = replayed(&p, &log, loader(&p, &log, Day::Changed(changed), None));
    let lines: Vec<String> = log.lines.iter().map(|l| l.line.clone()).collect();
    assert_eq!(said(&s, &log), lines);
    assert_eq!(s.announcer_told(), "stored");
    assert_eq!(
        s.announcer_trace().replaced(),
        [(changed.folder(), format!("{}/take.ogg", changed.folder()))]
    );
}

/// What ends a replay in [`waiting_at_its_end`].
#[derive(Clone, Copy, Debug)]
enum End {
    /// The viewer leaves.
    Quit,
    /// No frame runs it on (the play's end: [`crate::announcer::Announcer::flush`]).
    Flush,
}

/// The replay of `p` told by `log`, its voice loaded by `steps`, ended
/// as `end` says at the first frame `after` seconds past line `k`'s time
/// on the audio clock: its session.
fn waiting_at_its_end(
    p: &Played,
    log: &AnnouncerLog,
    mut steps: VecDeque<Step>,
    k: usize,
    after: f64,
    end: End,
) -> PlaySession<FakeAudio, FakeInputs> {
    let voice: SharedVoice<f64> = Default::default();
    let text = log.to_text();
    let (mut s, clock) = replay_session(
        p,
        |r| r["announcer"] = serde_json::Value::String(text),
        Some(voice.clone()),
        &voiced(),
        0.04,
    );
    let latency = s.audio().latency;
    let at = s.timing.at(log.lines[k].start);
    let start = *clock.borrow();
    loop {
        if let Some(step) = steps.pop_front() {
            step(&mut voice.borrow_mut());
        }
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        let (_, event) = s.tick(HostTime(now));
        assert!(event.is_none(), "the replay goes on to line {k}");
        if now + EPOCH + latency >= at + after {
            break;
        }
        assert!(now - start < 300.0, "the replay reaches line {k}");
    }
    match end {
        End::Quit => {
            s.leave();
            *clock.borrow_mut() += 1.0 / 60.0;
            let now = *clock.borrow();
            let (_, event) = s.tick(HostTime(now));
            assert!(event.is_some(), "the replay ends at the quit");
        }
        End::Flush => s.announcer.flush(&mut *s.audio),
    }
    s
}

/// Review 6, L2: a stored line whose take is not decoded at its time
/// waits for it; the replay ending 0.2 s later (inside
/// [`crate::announcer::LATE_AT_MOST`]: the viewer leaving, or no frame
/// running it on) leaves it out, the trace saying it was not decoded in
/// time, as where the replay goes on. Before, it had no entry at all.
#[test]
fn a_line_waiting_for_its_take_as_the_replay_ends_is_traced_as_left_out() {
    let (p, log) = kept();
    let k = 3;
    let never = Line::parse(&log.lines[k].line).unwrap();
    let first = log.lines.iter().position(|l| l.line == never.folder());
    assert_eq!(first, Some(k), "line {k} its line's first saying");
    for end in [End::Quit, End::Flush] {
        let loading = loader(&p, &log, Day::Same, Some(never));
        let s = waiting_at_its_end(&p, &log, loading, k, 0.2, end);
        let entry = s
            .announcer_trace()
            .entries()
            .find(|e| e.line.as_deref() == Some(never.folder().as_str()))
            .unwrap_or_else(|| panic!("{end:?}: no entry for line {k}"));
        assert!(
            matches!(
                entry.dropped(),
                Some(ddi_voice_director::Reason::NotDecoded { .. })
            ),
            "{end:?}: {entry:?}"
        );
        assert!(
            s.announcer_trace().missing().contains(&never.folder()),
            "{end:?}: {:?}",
            s.announcer_trace().missing()
        );
    }
}
