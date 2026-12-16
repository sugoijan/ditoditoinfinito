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
fn heard_voice(lines: &[Line], late: &[Line]) -> crate::announcer::SharedVoice<f64> {
    let mut v = crate::announcer::Voice::default();
    for (i, &line) in lines.iter().enumerate() {
        v.expect([line]);
        let tail = if i % 3 == 0 { 0.25 } else { 0.0 };
        v.add_tailed(line, 0.6 + 0.0125 * i as f64, tail);
    }
    v.expect(late.iter().copied());
    Rc::new(RefCell::new(v))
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
/// and standings), each sound as long as before they came (a line is
/// told apart by its length).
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
    let all: Vec<Line> = Line::all().into_iter().filter(|l| speaks(*l)).collect();
    let mut lines: Vec<Line> = all.iter().copied().filter(before).collect();
    lines.extend_from_slice(counts);
    lines.extend(all.into_iter().filter(|l| !before(l)));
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
    run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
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
    run(&mut s, &clock, 60.0, 300.0).expect("the stage ends");
    let o = s.take_stage_outcome().expect("its outcome");
    room.report_stage(o.stage, o.ranking, o.confirmed_early)
        .unwrap();
    s.stage_reported(room.match_end());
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
    let prior = |p: crate::announcer::Prior| move |c: &mut SessionConfig| c.prior = Some(p);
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
        run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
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
