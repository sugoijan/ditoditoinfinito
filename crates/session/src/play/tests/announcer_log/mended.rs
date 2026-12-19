//! Round FD, item 6 (the maintainer's C4 "B", 2026-12-19): a replay with
//! the play's own announcer keeps every stored take still there, take by
//! take. A take found at its path with its bytes is said as it was; one
//! gone or changed is said by a take of the same line drawn as a replay
//! with another announcer draws them (from the play's seed, resolved with
//! the play's own choices); a line with no take any more is not said
//! there. Every line at its stored song time. The voices here are made as
//! both shells make them ([`Plan::make`]: the stored takes read by their
//! paths, the rest decoded), on a log of version 2 and the same log
//! written as version 1 (no voices' ends, no results' takes).

use super::*;
use crate::announcer::kept::{Job, Plan, PlayVoice, Read, Takes, stored_takes};
use crate::announcer::{Bags, LEAD, Voice};
use ddi_library::path::RelPathBuf;

/// How the pack has changed since the play.
#[derive(Clone, Copy, Debug)]
pub(super) enum Day {
    /// Not at all.
    Same,
    /// Each line has a take more.
    Added,
    /// The line's take changed under the same name (half a second
    /// longer).
    Changed(Line),
    /// The line's take removed, another of its own in its place (shorter).
    Removed(Line),
    /// The line removed whole.
    Gone(Line),
}

/// [`voice`]'s take of the `i`th line of [`crate::announcer::play_lines`]:
/// its length and tail.
fn length(i: usize) -> (f64, f64) {
    (0.6 + 0.0125 * i as f64, if i.is_multiple_of(3) { 0.25 } else { 0.0 })
}

/// The `i`th line's take added or put in another's place: shorter.
fn new_length(i: usize) -> f64 {
    0.3 + 0.0125 * i as f64
}

/// The pack as `day` has it: each line's files, and each file's bytes.
pub(super) fn pack_of(day: Day) -> (ddi_library::announcer::Kept, Vec<(String, String)>) {
    let mut kept = ddi_library::announcer::Kept {
        name: "Voice".into(),
        choice: "en".into(),
        ..Default::default()
    };
    let mut bytes = Vec::new();
    for (i, line) in crate::announcer::play_lines().enumerate() {
        let folder = line.folder();
        let (take, new) = (format!("{folder}/take.ogg"), format!("{folder}/new.ogg"));
        let mut files = Vec::new();
        match day {
            Day::Gone(l) if l == line => {}
            Day::Removed(l) if l == line => files.push(new),
            Day::Added => files.extend([take, new]),
            _ => files.push(take),
        }
        for f in files {
            let b = if f.ends_with("new.ogg") {
                format!("new {i}")
            } else if matches!(day, Day::Changed(l) if l == line) {
                format!("take {i} again")
            } else {
                format!("take {i}")
            };
            kept.lines
                .entry(folder.clone())
                .or_default()
                .push(RelPathBuf::from(f.as_str()));
            bytes.push((f, b));
        }
    }
    (kept, bytes)
}

/// The sound of a file of `bytes` (`take i`, `take i again`, `new i`):
/// its length and tail.
pub(super) fn sound_of(bytes: &str) -> (f64, f64) {
    let words: Vec<&str> = bytes.split(' ').collect();
    let i: usize = words[1].parse().unwrap();
    match (words[0], words.len()) {
        ("new", _) => (new_length(i), 0.0),
        (_, 3) => (length(i).0 + 0.5, length(i).1),
        _ => length(i),
    }
}

/// The replay's voice of the play's own announcer from `log`, the pack as
/// `day` has it, planned as both shells plan it (`drawn`: from a run's
/// turns; else nothing drawn), and each of its files read as they read
/// them, in order ([`crate::announcer::kept::Reading`]): the plan, and
/// each sound to read with what its read was and its bytes.
#[allow(clippy::type_complexity)]
pub(super) fn plan_reads(
    p: &Played,
    log: &AnnouncerLog,
    day: Day,
    drawn: bool,
) -> (Plan, Vec<(Job, Read, Option<Vec<u8>>)>) {
    let (kept, bytes) = pack_of(day);
    let read = |path: &str| {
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
    let mut run = Bags::new(1);
    let plan = Plan::make(&takes, KEY, &kept, of, |draw| {
        if drawn {
            draw(&mut run);
        }
        true
    })
    .expect("planned");
    let mut reads = Vec::new();
    let mut reading = plan.reading();
    while let Some(job) = reading.next_job() {
        let b = read(job.file.as_str());
        let r = reading.read(&job, b.as_deref(), true);
        reads.push((job, r, b));
    }
    (plan, reads)
}

/// The replay's voice of the play's own announcer as `day` has it, made
/// as both shells make it from `log`.
fn planned(p: &Played, log: &AnnouncerLog, day: Day) -> (SharedVoice<f64>, Option<Made>) {
    let (plan, reads) = plan_reads(p, log, day, true);
    let mut v = Voice::default();
    if let Some(made) = plan.made.clone() {
        v.set_made(made);
    }
    v.expect_sounds(plan.wanted.iter().map(|(l, f)| (*l, f.len())));
    for (job, read, b) in reads {
        match read {
            Read::Decode { take, .. } => {
                let b = b.unwrap();
                let (len, tail) = sound_of(std::str::from_utf8(&b).unwrap());
                let path = job.file.as_str();
                v.add_sound(job.line, Some(job.rank), Some(path), take, len, tail);
            }
            Read::Mend(m) => v.mend(&m),
            Read::Failed => {}
        }
    }
    let made = v.made().cloned();
    (Rc::new(RefCell::new(v)), made)
}

/// The play, its log with its line `j`'s next line moved to start as line
/// `j`'s voice ends (the case of a line that waited behind it), and the
/// line `j` said: the second line said, uncut.
fn played() -> (Played, AnnouncerLog, usize) {
    let p = play(3, &voiced(), true, &[], |_| {});
    let mut log = log_of(&p);
    let j = (1..log.lines.len() - 1)
        .find(|&j| log.lines[j].cut.is_none() && log.lines[j].end.is_some())
        .expect("a line said whole");
    log.lines[j + 1].start = log.lines[j].end.unwrap();
    (p, log, j)
}

/// The saying `i` is the replaced take's, cut where none was logged.
fn l_cut(log: &AnnouncerLog, i: usize, j: usize, day: Day) -> bool {
    i == j && log.lines[i].cut.is_none() && matches!(day, Day::Changed(_))
}

/// `log` as version 1 writes it: no voices' ends, no results' takes.
fn version_1(log: &AnnouncerLog) -> AnnouncerLog {
    let mut v1 = log.clone();
    v1.version = 1;
    v1.results.clear();
    AnnouncerLog::read(&v1.to_text()).expect("reads")
}

/// `p` replayed with `log` and the voice of `day`: each line the log
/// started is said at its song time (within two microseconds), with its
/// take, or its replacement's, cut where the log cut it; the line `j`'s
/// replacement, longer, cut as the next line starts (the rules' cut's
/// fade). A line gone is not said. Its trace says which takes were
/// replaced.
fn replays(name: &str, p: &Played, log: &AnnouncerLog, j: usize, day: Day) {
    let text = log.to_text();
    let log = AnnouncerLog::read(&text).unwrap();
    let (v, made) = planned(p, &log, day);
    let (heard, _, s) = replay(
        p,
        |r| r["announcer"] = serde_json::Value::String(text),
        Some(v),
        &voiced(),
        0.04,
    );
    assert_eq!(s.announcer_told(), "stored", "{name}: {made:?}");
    let index = |line: Line| {
        crate::announcer::play_lines()
            .position(|l| l == line)
            .unwrap()
    };
    let fade = crate::announcer::rules().cut.fade;
    let mut expected: Heard = Vec::new();
    for (i, l) in log.lines.iter().enumerate() {
        let line = Line::parse(&l.line).unwrap();
        let k = index(line);
        let b = match day {
            Day::Gone(g) if g == line => continue,
            Day::Changed(c) if c == line => length(k).0 + 0.5,
            Day::Removed(r) if r == line => new_length(k),
            _ => length(k).0,
        };
        let mut cut = l.cut.map(|c| (c.at, c.fade));
        if i == j && matches!(day, Day::Changed(c) if c == line) {
            cut = Some((log.lines[j + 1].start, fade));
        }
        expected.push((b, l.start, cut));
    }
    assert!(heard.len() >= expected.len(), "{name}: {heard:?}");
    for (i, (e, h)) in expected.iter().zip(&heard).enumerate() {
        assert_eq!(e.0, h.0, "{name}: saying {i}'s sound");
        assert!(
            (e.1 - h.1).abs() < 2e-6,
            "{name}: saying {i} at {} and {}",
            e.1,
            h.1
        );
        match (e.2, h.2) {
            (None, None) => {}
            (Some((at, fade)), Some((bt, bfade))) => {
                assert_eq!(fade, bfade, "{name}: saying {i}'s fade");
                // A cut is carried out in the frame that reaches it, the
                // voice's time a little ahead of the clock's: the
                // replaced take's (none logged) up to that much before.
                let early = if l_cut(&log, i, j, day) { LEAD } else { 0.0 };
                assert!(
                    bt <= at + 1.0 / 60.0 + 1e-6 && bt >= at - early - 1.0 / 60.0 - 1e-6,
                    "{name}: cut {at} {bt}"
                );
            }
            (a, b) => panic!("{name}: saying {i} cut {a:?} and {b:?}"),
        }
    }
    // The replaced take's cut, in the trace: at the next line's start,
    // as the rules cut.
    if matches!(day, Day::Changed(_)) {
        let trace = s.announcer_trace();
        let said: Vec<_> = trace.said_in_order();
        let cut = trace
            .entries()
            .find(|e| e.id == said[j].entry)
            .and_then(|e| {
                e.steps.iter().find_map(|st| match st {
                    ddi_voice_director::Step::Cut { at, fade: f, .. } => Some((*at, *f)),
                    _ => None,
                })
            });
        assert_eq!(cut, Some((said[j + 1].start, fade)), "{name}");
    }
    let replaced: Vec<(String, String)> = match day {
        Day::Changed(l) | Day::Removed(l) | Day::Gone(l) => {
            vec![(l.folder(), format!("{}/take.ogg", l.folder()))]
        }
        Day::Same | Day::Added => Vec::new(),
    };
    assert_eq!(s.announcer_trace().replaced(), replaced, "{name}");
    // The lines after the play's: the results', as the voice has them.
    let n = expected.len();
    assert!(
        heard[n..]
            .iter()
            .all(|h| h.1 > log.lines.last().unwrap().start),
        "{name}"
    );
}

/// Each case on a log of version 2 and of version 1: a take changed
/// (said in its new form, longer, and cut as the next line starts where
/// the log started it as the old one's voice ended), a take removed (its
/// line's other take said there, shorter: the next line at its time all
/// the same), a line gone whole (not said there), takes added (nothing
/// replaced: as stored).
#[test]
fn a_replay_keeps_each_stored_take_still_there_and_replaces_the_others() {
    let (p, log, j) = played();
    let line = Line::parse(&log.lines[j].line).unwrap();
    for (version, log) in [("v2", log.clone()), ("v1", version_1(&log))] {
        for day in [
            Day::Same,
            Day::Added,
            Day::Changed(line),
            Day::Removed(line),
            Day::Gone(line),
        ] {
            replays(&format!("{version} {day:?}"), &p, &log, j, day);
        }
    }
}
