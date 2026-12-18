//! What the announcer asks the platform to play over a fixed set of
//! plays, call for call (plan `announcer-revamp`, section 2.16, step 1:
//! the trace and "now speaking" change nothing a player hears). Every call
//! the fake audio is given (`FakeAudio::calls`: the voice's sounds with
//! their start and gain, the music's, every stop and ramp, each at the
//! host second it came, a cut's `stop` among them) is written for each
//! play and compared with `heard.txt`: recorded before the trace replaced
//! the announcer's report (step 1) and again where step 2's director
//! changed what is heard on purpose (round S2a).
//!
//! - A call moved: the test fails saying which lines differ. Where the
//!   change is meant (a rule of what is said changed on purpose), record
//!   again with `DDI_HEARD_WRITE=1 cargo test -p ddi-session --lib
//!   heard_calls` and read `git diff` of the file.
//!
//! The voices' sounds are told apart by their lengths (a buffer is its
//! length in seconds): each line its own, some with a tail.

use super::*;
use ddi_library::announcer::Line;

/// A voice of `lines`, each one sound of a length of its own (its place
/// in `lines`), every third with a tail of a quarter second; and `late`,
/// expected but never decoded (due, it is missing).
///
/// Made as a play's, each sound a take of its own (a file of its line's
/// folder), so that each play's announcer log is kept whole and measured
/// ([`logs_are_as_recorded`]); nothing of it changes what is heard.
fn heard_voice(lines: &[Line], late: &[Line]) -> crate::announcer::SharedVoice<f64> {
    let mut v = crate::announcer::Voice::default();
    for (i, &line) in lines.iter().enumerate() {
        v.expect([line]);
        let tail = if i % 3 == 0 { 0.25 } else { 0.0 };
        let take = crate::announcer::TakeId::of(
            &format!("en/{}/{i:03}.mp3", line.folder()),
            &(i as u64).to_le_bytes(),
        );
        v.add_take(line, take, 0.6 + 0.0125 * i as f64, tail);
    }
    v.expect(late.iter().copied());
    v.set_made(crate::announcer::Made::Play {
        id: "bundled:clank".into(),
        choice: "en".into(),
        seed: 0x5eed,
    });
    Rc::new(RefCell::new(v))
}

thread_local! {
    /// Each play's announcer log, by its heading in `heard.txt`, as
    /// [`heard`] plays them, and its first judged note's song second.
    static LOGS: RefCell<Vec<Kept>> = const { RefCell::new(Vec::new()) };
}

/// A play's heading, its announcer log and its first note.
type Kept = (String, Option<crate::announcer::AnnouncerLog>, Option<f64>);

/// The announcer log of `s`'s play so far, kept under `name`.
fn keep_log(name: &str, s: &PlaySession<FakeAudio, FakeInputs>) {
    let first = s
        .player
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable)
        .map(|n| n.seconds)
        .reduce(f64::min);
    LOGS.with_borrow_mut(|l| l.push((name.to_string(), s.announcer_log(), first)));
}

/// Every line a play of one's own and its results say, and a few combo
/// counts of ours.
fn play_lines() -> Vec<Line> {
    lines_of(
        crate::announcer::speaks,
        false,
        &[Line::Combo(20), Line::Combo(64), Line::Combo(150)],
    )
}

/// Every line a stage says.
fn stage_lines() -> Vec<Line> {
    lines_of(
        crate::announcer::battle::stage_speaks,
        true,
        &[Line::Combo(20), Line::Combo(64)],
    )
}

/// The lines `speaks` says (a stage's, `stage`), then `counts`, then those of step 2 (round
/// S2b: the lamps, DDI's letters, near the next one, a stage's places
/// and standings) and step 3 (rounds S3a and S3b: the comeback, the
/// retort), then step 6's (round S6b: the trouble spots), each sound as
/// long as before they came (a line is told apart by its length).
fn lines_of(speaks: fn(Line) -> bool, stage: bool, counts: &[Line]) -> Vec<Line> {
    use ddi_library::announcer::Battle as B;
    let step_2 = |l: &Line| {
        matches!(
            l,
            Line::Lamp(_)
                | Line::Letter(_)
                | Line::NearNext
                | Line::Battle(
                    B::LastOneStanding
                        | B::StageFirst
                        | B::StageFirstShared
                        | B::StageSecond
                        | B::StageThird
                        | B::StagePlaced
                        | B::StandingsLead
                        | B::StandingsUp
                        | B::StandingsDown
                        | B::MatchFirst
                        | B::MatchFirstShared
                        | B::MatchSecond
                        | B::MatchThird
                        | B::MatchPlaced
                )
        )
    };
    // What a stage spoke before step 2: its grade's lines and DDI's lamps
    // came with it.
    let before = |l: &Line| {
        if !step_2(l) && stage {
            matches!(l, Line::Battle(_) | Line::HereWeGo | Line::Quit)
                || l.is_combo()
                || crate::announcer::battle::end_line(*l)
                || B::ALL.iter().any(|&e| Line::Battle(e).chain().contains(l))
        } else {
            !step_2(l)
        }
    };
    // Step 3's (rounds S3a and S3b) and step 4's remarks (round S4b),
    // last.
    let step_3 = |l: &Line| matches!(l, Line::Comeback | Line::Retort | Line::Remark(_));
    let step_6 = |l: &Line| matches!(l, Line::SpotClean | Line::SpotCleanFirst | Line::SpotAhead);
    let all: Vec<Line> = Line::all()
        .into_iter()
        .filter(|l| speaks(*l) && !step_3(l) && !step_6(l))
        .collect();
    let mut lines: Vec<Line> = all.iter().copied().filter(before).collect();
    lines.extend_from_slice(counts);
    lines.extend(all.into_iter().filter(|l| !before(l)));
    lines.extend(Line::all().into_iter().filter(|l| speaks(*l) && step_3(l)));
    lines.extend(Line::all().into_iter().filter(|l| speaks(*l) && step_6(l)));
    lines
}

/// The calls of `s`'s audio, under a heading.
fn written(out: &mut String, name: &str, calls: &[String]) {
    use std::fmt::Write;
    let _ = writeln!(out, "== {name}");
    for c in calls {
        let _ = writeln!(out, "  {c}");
    }
}

/// A play of one's own of beatucada's chart `chart`, the voice `voice`,
/// set up by `setup`, run to its end at 60 frames a second; then
/// `results` (the clock, the session) on its results.
#[allow(clippy::too_many_arguments)]
fn own_play(
    out: &mut String,
    name: &str,
    chart: usize,
    settings: &Settings,
    auto: bool,
    keys: &[(f64, &str, bool)],
    voice: crate::announcer::SharedVoice<f64>,
    setup: impl FnOnce(&mut SessionConfig),
    results: impl FnOnce(&Clock, &mut PlaySession<FakeAudio, FakeInputs>),
) {
    let song = bundled("beatucada");
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut inputs = FakeInputs::new(&clock);
    for &(at, code, pressed) in keys {
        inputs.key(at, code, pressed);
    }
    let mut config = SessionConfig::from_settings(settings, auto, None);
    config.seed = 7;
    setup(&mut config);
    let mut s = PlaySession::start(
        &song,
        chart,
        settings,
        config,
        FakeAudio::new(&clock, 0.0),
        110.0,
        inputs,
    )
    .unwrap();
    s.set_voice(voice);
    s.announcer.keep_log();
    run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
    keep_log(name, &s);
    results(&clock, &mut s);
    written(out, name, &s.audio().calls);
}

/// A stage of `order` with `voice`, autoplayed or not, its outcome
/// reported to `room` and the session told how it went; the results'
/// line waiting for the grade (said `reveal` seconds later) or not.
#[allow(clippy::too_many_arguments)]
fn stage_play(
    out: &mut String,
    name: &str,
    song: &Song,
    room: &mut RoomClient,
    order: &StageOrder,
    auto: bool,
    voice: crate::announcer::SharedVoice<f64>,
    reveal: Option<f64>,
) {
    let clock: Clock = Rc::new(RefCell::new(0.0));
    let settings = Settings::default();
    let mut config = SessionConfig::from_settings(&settings, auto, None);
    config.opponents = Some(order.setup.clone());
    config.results_line_waits = reveal.is_some();
    let mut s = PlaySession::start(
        song,
        order.chart.index,
        &settings,
        config,
        FakeAudio::new(&clock, 0.0),
        110.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    s.set_voice(voice);
    s.announcer.keep_log();
    run(&mut s, &clock, 60.0, 300.0).expect("the stage ends");
    keep_log(name, &s);
    let o = s.take_stage_outcome().expect("its outcome");
    room.report_stage(o.stage, o.ranking, o.confirmed_early)
        .unwrap();
    if let Some(after) = reveal {
        *clock.borrow_mut() += after;
        s.say_results_line();
    }
    written(out, name, &s.audio().calls);
}

/// Every play's calls, in order.
fn heard() -> String {
    let mut out = String::new();
    let voiced = Settings {
        announcer: Some("voice".into()),
        volume: 0.5,
        announcer_volume: 0.5,
        ..Settings::default()
    };
    let lines = play_lines();
    let prior =
        |p: crate::announcer::Prior| move |c: &mut SessionConfig| c.outlook = Some(p.into());
    let first = crate::announcer::Prior::default();
    let played = crate::announcer::Prior {
        played: true,
        cleared: true,
        best: 0.5,
    };
    let none = |_: &Clock, _: &mut PlaySession<FakeAudio, FakeInputs>| {};

    // A full combo, autoplayed (the Hard chart: 283 notes): ready, here
    // we go, the milestones and comments, the full combo and cleared, the
    // results' line and its cheer as they open.
    own_play(
        &mut out,
        "full combo",
        3,
        &voiced,
        true,
        &[],
        heard_voice(&lines, &[]),
        prior(first),
        none,
    );
    // A clear with breaks: the autoplayer misses notes here and there
    // (a staged play from the song's start), so the combo breaks above
    // 50 and below, a milestone falls inside the shared gap, and the play
    // clears without a full combo.
    for (name, misses) in [
        (
            "breaks and milestones",
            vec![(30.0, 30.4), (52.0, 52.3), (60.0, 60.2), (80.0, 80.3)],
        ),
        ("a clear", vec![(20.0, 22.0)]),
    ] {
        own_play(
            &mut out,
            name,
            3,
            &voiced,
            true,
            &[],
            heard_voice(&lines, &[]),
            |c| {
                c.staging = Some(Staging {
                    touches: misses
                        .iter()
                        .map(|&(from, to)| Touch::miss(from, to))
                        .collect(),
                    ..Staging::default()
                });
            },
            none,
        );
    }
    // A fail (nothing pressed): failed at the fail, the results' grade;
    // a comment due without its sound decoded yet (missing).
    own_play(
        &mut out,
        "a fail",
        1,
        &voiced,
        false,
        &[],
        heard_voice(
            &lines
                .iter()
                .copied()
                .filter(|l| *l != Line::CommentDanger)
                .collect::<Vec<_>>(),
            &[Line::CommentDanger],
        ),
        prior(played),
        none,
    );
    // A quit: Escape held at 20 s; the quit's own line.
    own_play(
        &mut out,
        "a quit",
        3,
        &voiced,
        true,
        &[(120.0, "Escape", true)],
        heard_voice(&lines, &[]),
        prior(first),
        none,
    );
    // A battery's lives counted down, then the fail.
    let battery = Settings {
        ruleset: "itg".into(),
        stepmania: ddi_engine::rules::StepManiaOptions {
            life_type: ddi_engine::rules::LifeType::Battery,
            lives: 4,
            ..ddi_engine::rules::StepManiaOptions::default()
        },
        ..voiced.clone()
    };
    own_play(
        &mut out,
        "a battery",
        3,
        &battery,
        false,
        &[],
        heard_voice(&lines, &[]),
        |_| {},
        none,
    );
    // A quick restart's play, opened by its own line.
    own_play(
        &mut out,
        "a restart",
        1,
        &voiced,
        true,
        &[],
        heard_voice(&lines, &[]),
        |c| c.restart = true,
        none,
    );
    // The results' line waiting for the grade: landed after the reveal,
    // landed at once (a press skipped it), and said on the play's sound
    // outliving the session (desktop's way).
    // A press that skipped the reveal fades what speaks and leaves the
    // cheer out (round S2a: D3 and O18).
    use crate::announcer::Landed;
    for (name, after, landed) in [
        ("results revealed", 2.5, Landed::Revealed),
        ("results skipped", 0.2, Landed::Skipped),
    ] {
        own_play(
            &mut out,
            name,
            3,
            &voiced,
            true,
            &[],
            heard_voice(&lines, &[]),
            |c| c.results_line_waits = true,
            move |clock, s| {
                *clock.borrow_mut() += after;
                s.say_results_line_landed(landed);
                // Once.
                s.say_results_line_landed(landed);
            },
        );
    }
    {
        let song = bundled("beatucada");
        let clock: Clock = Rc::new(RefCell::new(100.0));
        let mut config = SessionConfig::from_settings(&voiced, true, None);
        config.results_line_waits = true;
        let mut s = PlaySession::start(
            &song,
            3,
            &voiced,
            config,
            FakeAudio::new(&clock, 0.0),
            110.0,
            FakeInputs::new(&clock),
        )
        .unwrap();
        s.set_voice(heard_voice(&lines, &[]));
        s.announcer.keep_log();
        run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
        keep_log("results on the play's sound", &s);
        *clock.borrow_mut() += 2.5;
        let (mut sound, line) = s.into_sound_and_line();
        line.expect("the line waits").say(&mut sound);
        written(&mut out, "results on the play's sound", &sound.calls);
    }

    // Battle stages against CPUs: a match of two stages (its opening,
    // the battle's moments, the combo lines, the end lines and the
    // results' outcome lines, at once and after the reveal), one lost
    // for want of presses, and one under the attacks' battle.
    let song = bundled("beatucada");
    let stage = stage_lines();
    let mut now = 0;
    let mut practice = room(2, 3, 2);
    let order = begin(&song, &mut practice, &mut now);
    stage_play(
        &mut out,
        "stage 1 of 2",
        &song,
        &mut practice,
        &order,
        true,
        heard_voice(&stage, &[]),
        None,
    );
    let order = begin(&song, &mut practice, &mut now);
    stage_play(
        &mut out,
        "stage 2 of 2, revealed",
        &song,
        &mut practice,
        &order,
        true,
        heard_voice(&stage, &[]),
        Some(2.5),
    );
    let mut practice = room(1, 3, 2);
    let order = begin(&song, &mut practice, &mut now);
    stage_play(
        &mut out,
        "a stage without presses",
        &song,
        &mut practice,
        &order,
        false,
        heard_voice(&stage, &[]),
        None,
    );
    let mut practice = attacks_room(3, 8);
    let order = begin_at(&song, &mut practice, &mut now, LONG);
    stage_play(
        &mut out,
        "a stage of attacks",
        &song,
        &mut practice,
        &order,
        true,
        heard_voice(&stage, &[]),
        None,
    );
    out
}

/// The calls against `heard.txt`.
#[test]
fn heard_calls_are_as_recorded() {
    let made = heard();
    if std::env::var_os("DDI_HEARD_WRITE").is_some() {
        let path = format!(
            "{}/src/play/tests/stage/heard.txt",
            env!("CARGO_MANIFEST_DIR")
        );
        std::fs::write(&path, &made).unwrap_or_else(|e| panic!("{path}: {e}"));
        eprintln!("{path} written: read its diff");
        return;
    }
    let kept = include_str!("heard.txt").replace("\r\n", "\n");
    if made == kept {
        return;
    }
    let (m, k): (Vec<&str>, Vec<&str>) = (made.lines().collect(), kept.lines().collect());
    let mut said = 0;
    let mut play = "";
    for i in 0..m.len().max(k.len()) {
        let (a, b) = (m.get(i).copied(), k.get(i).copied());
        if let Some(name) = a.and_then(|l| l.strip_prefix("== ")) {
            play = name;
        }
        if a != b && said < 24 {
            said += 1;
            eprintln!(
                "heard.txt:{} ({play})\n  recorded: {}\n  now:      {}",
                i + 1,
                b.unwrap_or("(nothing)"),
                a.unwrap_or("(nothing)")
            );
        }
    }
    panic!("what is heard moved (above, the first lines that differ): see this module's header");
}

/// The announcer logs of [`heard`]'s fourteen plays (plan
/// `announcer-revamp`, section 2.22, "How big"; round S2c): for each, its
/// moments and lines, its packed size, as the record keeps it (base64)
/// and as readable JSON, against `logs.txt` (written again with
/// `DDI_HEARD_WRITE=1`). Each reads back as it was packed, and none
/// comes near a record's few kilobytes.
#[test]
fn logs_are_as_recorded() {
    use std::fmt::Write;
    LOGS.with_borrow_mut(Vec::clear);
    let _ = heard();
    let logs = LOGS.with_borrow_mut(std::mem::take);
    assert_eq!(logs.len(), 14);
    let mut out = String::new();
    let _ = writeln!(
        out,
        "# play: moments, lines, packed bytes, in the record (base64), readable JSON"
    );
    for (name, log, _) in &logs {
        let log = log.as_ref().expect("a log");
        let packed = log.pack();
        assert_eq!(
            crate::announcer::AnnouncerLog::unpack(&packed).as_ref(),
            Some(log)
        );
        let json = serde_json::to_string(log).unwrap();
        assert!(packed.len() < 2048, "{name}: {} bytes", packed.len());
        let _ = writeln!(
            out,
            "{name}: {} moments, {} lines, {} bytes ({} in the record), {} JSON",
            log.moments.len(),
            log.lines.len(),
            packed.len(),
            log.to_text().len(),
            json.len(),
        );
    }
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/play/tests/stage/logs.txt");
    if std::env::var_os("DDI_HEARD_WRITE").is_some() {
        std::fs::write(&path, &out).unwrap();
        return;
    }
    let kept = std::fs::read_to_string(&path).unwrap_or_default();
    assert_eq!(
        out, kept,
        "the logs' sizes moved: DDI_HEARD_WRITE=1 writes them"
    );
}

/// The spacing of [`heard`]'s plays' lines (plan `announcer-revamp`,
/// section 2.16, round S2d), printed for a round's report: for each play,
/// its lines in play (the log's), its remarks among them (the comments,
/// the evaluation's), when the first remark starts after the first note,
/// and the shortest silence between a line's voice ending (or its cut)
/// and the next line's start (negative: the next starts in its tail or
/// over it), of all its lines and of those in play (the results' left
/// out). `cargo test -p ddi-session --lib spacing_table -- --ignored
/// --nocapture`.
#[test]
#[ignore]
fn spacing_table() {
    LOGS.with_borrow_mut(Vec::clear);
    let _ = heard();
    let logs = LOGS.with_borrow_mut(std::mem::take);
    let remark = |kind: &str| {
        matches!(kind, "danger" | "oni" | "comment_hot" | "comment_good")
            || kind.starts_with("remark_")
    };
    // A take's length and tail, by its place in the voice's lines
    // ([`heard_voice`]).
    let sound = |path: &str| {
        let i: usize = path
            .rsplit('/')
            .next()
            .and_then(|f| f.strip_suffix(".mp3"))
            .and_then(|n| n.parse().ok())
            .unwrap_or(0);
        let tail = if i.is_multiple_of(3) { 0.25 } else { 0.0 };
        (0.6 + 0.0125 * i as f64, tail)
    };
    println!(
        "play | lines | remarks | first remark after the first note | shortest space | in play"
    );
    for (name, log, first) in &logs {
        let log = log.as_ref().expect("a log");
        let mut lines: Vec<(f64, f64, &str)> = log
            .lines
            .iter()
            .map(|l| {
                let (length, tail) = sound(&l.take.path);
                let end = l.start + length - tail;
                let end = l.cut.map_or(end, |c| end.min(c.at));
                (l.start, end, log.moments[l.moment as usize].kind.as_str())
            })
            .collect();
        lines.sort_by(|a, b| a.0.total_cmp(&b.0));
        let remarks = lines.iter().filter(|l| remark(l.2)).count();
        let first_remark = lines
            .iter()
            .find(|l| remark(l.2))
            .zip(*first)
            .map_or("none".to_string(), |(l, f)| format!("{:.2} s", l.0 - f));
        let shortest = |lines: &[(f64, f64, &str)]| {
            lines
                .windows(2)
                .map(|w| (w[1].0 - w[0].1, w[0].2, w[1].2))
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map_or("none".to_string(), |(gap, a, b)| {
                    format!("{gap:.2} s ({a} to {b})")
                })
        };
        // The play's own lines, the results' left out.
        let rules = crate::announcer::rules();
        let in_play: Vec<(f64, f64, &str)> = lines
            .iter()
            .copied()
            .filter(|l| rules.kind(l.2).is_none_or(|k| !k.group.at_results()))
            .collect();
        println!(
            "{name} | {} | {remarks} | {first_remark} | {} | {}",
            lines.len(),
            shortest(&lines),
            shortest(&in_play)
        );
    }
}
