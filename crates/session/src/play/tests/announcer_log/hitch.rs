//! Round EA, part A1 (review 5, L1): a stored replay's lines are put on
//! the audio clock a short window ahead of their times
//! ([`crate::announcer::REPLAY_AHEAD`]), at the times its log says, so a
//! frame that stalls over a line's time does not start it late; what is
//! scheduled is taken back where the replay stops before its time (a
//! quit); with no stall every line starts at the audio time it always
//! did, and the trace says each line at the log's time. The clock here is
//! scripted: a frame is a step of the test's own, never the wall clock.

use super::*;

/// The frame rate the replays run at.
const FPS: f64 = 60.0;

/// What the replay asked the platform for of the voice, in order: each
/// sound's requested context time, the context time it was asked at, and
/// the context time it was stopped at (by its own stop or a `stop_all`).
#[derive(Debug)]
struct Asked {
    at: f64,
    asked: f64,
    stopped: Option<f64>,
    /// Its gain as asked, then as moved (by `set_volume`) before it
    /// starts.
    gain: f32,
}

impl Asked {
    /// When it starts sounding: its time, or at once where that had
    /// passed (both backends: [`ddi_platform::AudioBackend::play_voice`]).
    fn starts(&self) -> f64 {
        self.at.max(self.asked)
    }

    /// Whether it is heard at all: not stopped before it starts.
    fn heard(&self) -> bool {
        self.stopped.is_none_or(|s| s > self.starts())
    }
}

/// The voice's sounds `audio` was asked for.
fn asked(audio: &FakeAudio) -> Vec<Asked> {
    let mut out: Vec<Asked> = Vec::new();
    for c in &audio.calls {
        let words: Vec<&str> = c.split(' ').collect();
        let host: f64 = words[0].parse().unwrap();
        let now = host + EPOCH + audio.latency;
        match words.get(1).copied() {
            Some("play_voice") => out.push(Asked {
                at: words[4].parse().unwrap(),
                asked: now,
                stopped: None,
                gain: words[6].parse().unwrap(),
            }),
            Some("set_volume") => {
                let id: usize = words[2].parse().unwrap();
                if let Some(a) = id.checked_sub(1001).and_then(|i| out.get_mut(i))
                    && now < a.starts()
                {
                    a.gain = words[4].parse().unwrap();
                }
            }
            Some("stop") => {
                let id: usize = words[2].parse().unwrap();
                if let Some(a) = id.checked_sub(1001).and_then(|i| out.get_mut(i)) {
                    a.stopped.get_or_insert(now);
                }
            }
            Some("stop_all") => {
                for a in &mut out {
                    a.stopped.get_or_insert(now);
                }
            }
            _ => {}
        }
    }
    out
}

/// The kept full combo, its log, and the line the stall is put over: the
/// first one well into the chart that no cut comes with.
fn kept() -> (Played, AnnouncerLog, usize) {
    let p = play(3, &voiced(), true, &[], |_| {});
    let log = log_of(&p);
    let cut_at = |t: f64| log.lines.iter().any(|l| l.cut.is_some_and(|c| c.at == t));
    let i = (2..log.lines.len())
        .find(|&i| log.lines[i].start > 10.0 && !cut_at(log.lines[i].start))
        .expect("a line well into the chart");
    (p, log, i)
}

/// The replay of `p` with the play's own takes, run at [`FPS`] but for
/// the frame at `before` seconds of the audio clock before line `i`'s
/// time, after which `then` happens: the clock jumps `jump` seconds
/// (a stall), or the viewer quits there. Its session.
fn replayed(
    p: &Played,
    log: &AnnouncerLog,
    i: usize,
    before: f64,
    then: Then,
) -> PlaySession<FakeAudio, FakeInputs> {
    let (mut s, clock) = replay_session(
        p,
        |_| {},
        Some(voice(Made::Stored, None, 0.0)),
        &voiced(),
        0.04,
    );
    let latency = s.audio().latency;
    let mut fired = false;
    let start = *clock.borrow();
    loop {
        let mut next = *clock.borrow() + 1.0 / FPS;
        let mut here = false;
        // The frame at `before` seconds before line `i`'s time on the
        // audio clock.
        let at = s.timing.at(log.lines[i].start);
        if !fired && next + EPOCH + latency >= at - before {
            next = at - before - EPOCH - latency;
            here = true;
        }
        *clock.borrow_mut() = next;
        let (_, event) = s.tick(HostTime(next));
        if event.is_some() {
            break;
        }
        if here {
            fired = true;
            match then {
                Then::Jump(by) => *clock.borrow_mut() += by - 1.0 / FPS,
                Then::Quit => s.leave(),
                Then::Volume(v) => s.set_volume(v, 1.0),
                Then::Nothing => {}
            }
        }
        assert!(next - start < 300.0, "the replay ends");
    }
    s
}

/// What happens at the frame before the line.
#[derive(Clone, Copy, Debug)]
enum Then {
    Nothing,
    /// The clock jumps this many seconds.
    Jump(f64),
    Quit,
    /// The viewer moves the volume to this (the voice's share whole).
    Volume(f32),
}

/// A frame that jumps 200 ms over a stored line's time (from 100 ms
/// before it to 100 ms after) still starts the line at the log's time:
/// it was on the audio clock before the stall. The trace says it at the
/// log's time.
#[test]
fn a_stall_over_a_stored_line_starts_it_on_time() {
    let (p, log, i) = kept();
    let s = replayed(&p, &log, i, 0.1, Then::Jump(0.2));
    let asked = asked(s.audio());
    let at = s.timing.at(log.lines[i].start);
    let a = &asked[i];
    assert_eq!(a.at, at, "line {i} asked for at its time");
    assert!(
        (a.starts() - at).abs() < 1e-9,
        "line {i} starts at {} for {at}: {:.3} s late",
        a.starts(),
        a.starts() - at
    );
    assert!(a.heard());
    let trace = s.announcer_trace();
    let said = trace.said_in_order();
    let line = said
        .iter()
        .find(|sp| (sp.start - at).abs() < 1e-9)
        .expect("the trace says the line at the log's time");
    assert_eq!(line.line, log.lines[i].line);
}

/// The viewer quits 100 ms before a stored line's time: the line, put on
/// the audio clock already, is taken back and never heard; nor is any
/// stored line after it.
#[test]
fn a_quit_inside_the_window_says_nothing_of_the_lines_ahead() {
    let (p, log, i) = kept();
    let s = replayed(&p, &log, i, 0.1, Then::Quit);
    let at = s.timing.at(log.lines[i].start);
    let asked = asked(s.audio());
    for (k, a) in asked.iter().enumerate() {
        if a.at >= at - 1e-9 && a.asked < at {
            assert!(!a.heard(), "sound {k} at {} heard after the quit", a.at);
        }
    }
    let trace = s.announcer_trace();
    assert!(
        trace
            .said_in_order()
            .iter()
            .all(|sp| sp.start < at - 1e-9 || sp.line != log.lines[i].line),
        "the trace says no line of the log's past the quit"
    );
}

/// With no stall, each stored line is asked for at the audio time the
/// log says, to the last bit of its time (both backends turn that time
/// into the same sample), before that time comes; the trace's lines
/// start at those times.
#[test]
fn a_replay_with_no_stall_starts_each_line_where_it_always_did() {
    let (p, log, i) = kept();
    let s = replayed(&p, &log, i, 0.1, Then::Nothing);
    let asked = asked(s.audio());
    let said = s.announcer_trace().said_in_order();
    for (k, l) in log.lines.iter().enumerate() {
        let at = s.timing.at(l.start);
        assert_eq!(asked[k].at, at, "line {k}");
        assert!(asked[k].asked <= at, "line {k} asked for after its time");
        assert!(asked[k].heard(), "line {k}");
        assert!(
            said.iter().any(|sp| sp.start == at && sp.line == l.line),
            "line {k} in the trace at {at}"
        );
    }
}

/// The viewer moves the volume 100 ms before a stored line's time: the
/// line, on the audio clock already, is said at the new volume, as a
/// line started after the move is.
#[test]
fn a_line_ahead_follows_the_volume_moved_before_it_starts() {
    let (p, log, i) = kept();
    let s = replayed(&p, &log, i, 0.1, Then::Volume(0.2));
    let asked = asked(s.audio());
    assert_eq!(asked[i].gain, 0.2, "line {i}");
    assert!(asked[..i].iter().all(|a| a.gain != 0.2));
}

/// Review 6, M1: a kept play's log is data an import brings in, so a
/// crafted one of many lines at one instant (each line `i`, its take and
/// its time; within the reader's bounds) puts at most
/// [`crate::announcer::AHEAD_AT_MOST`] sounds on the clock ahead, and
/// each frame looks at a bounded number of steps: no scan of the lines
/// ahead, nor of the lines before for each one's saying. Every line is
/// still said, at its time. Work and sounds are counted, never time.
#[test]
fn a_crafted_log_of_many_lines_at_once_is_replayed_in_bounded_work() {
    const N: usize = 2000;
    let (p, log, i) = kept();
    let mut big = log.clone();
    let mut line = log.lines[i].clone();
    line.cut = None;
    big.lines = vec![line; N];
    let text = big.to_text();
    assert_eq!(AnnouncerLog::read(&text).map(|l| l.lines.len()), Some(N));
    let (mut s, clock) = replay_session(
        &p,
        |r| r["announcer"] = serde_json::Value::String(text),
        Some(voice(Made::Stored, None, 0.0)),
        &voiced(),
        0.04,
    );
    let latency = s.audio().latency;
    let at = s.timing.at(log.lines[i].start);
    let mut frames = 0;
    let mut most = 0;
    loop {
        let next = *clock.borrow() + 1.0 / FPS;
        *clock.borrow_mut() = next;
        let (_, event) = s.tick(HostTime(next));
        assert!(event.is_none(), "the replay goes on past the lines");
        let now = next + EPOCH + latency;
        if now > at - crate::announcer::REPLAY_AHEAD - 0.1 {
            frames += 1;
            most = most.max(s.announcer.replay_work());
        }
        if now > at + 0.1 {
            break;
        }
    }
    let asked = asked(s.audio());
    let ahead = asked
        .iter()
        .filter(|a| a.at == at && a.asked < at - crate::announcer::LEAD - 1e-9)
        .count();
    assert!(
        ahead <= crate::announcer::AHEAD_AT_MOST,
        "{ahead} sounds put on the clock ahead"
    );
    assert_eq!(
        asked.iter().filter(|a| a.at == at).count(),
        N,
        "every line said"
    );
    let work = s.announcer.replay_work();
    let bound = 4 * N + frames * 2 * crate::announcer::AHEAD_AT_MOST.pow(2);
    assert!(
        work <= bound,
        "{work} looked at over {frames} frames (most {most}), bound {bound}"
    );
}

/// Review 6, L1: the viewer moves the volume one frame before a stored
/// line on the clock is claimed by its frame (40 ms before its time: the
/// frame at 60 Hz, `LEAD` 30 ms): the line, not sounding yet, is said at
/// the new volume, as a line started after the move is.
#[test]
fn a_line_claimed_in_the_frame_after_the_volume_moved_follows_it() {
    let (p, log, i) = kept();
    let s = replayed(&p, &log, i, 0.04, Then::Volume(0.2));
    let asked = asked(s.audio());
    assert_eq!(asked[i].gain, 0.2, "line {i}");
    assert!(asked[..i].iter().all(|a| a.gain != 0.2));
}
