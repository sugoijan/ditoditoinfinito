//! The director on scripted time: moments at given seconds, a pack of
//! made-up lengths. Nothing waits on a clock.

use super::*;

fn line(id: &str, length: f64, voiced: f64) -> PackLine {
    PackLine {
        id: id.to_string(),
        takes: vec![Take {
            file: None,
            length,
            voiced,
            sense: None,
            when: None,
        }],
        class: None,
        sense: None,
    }
}

fn pack(with_retort: bool) -> Pack {
    let mut lines = vec![
        line("gameplay 100 combo", 2.1, 1.5),
        line("gameplay 200 combo", 2.1, 1.5),
        line("gameplay combo stopped", 2.1, 1.4),
        line("gameplay comment hot", 1.9, 1.2),
        line("gameplay comment good", 1.9, 1.3),
        line("gameplay life lost", 1.5, 1.0),
        line("gameplay cleared", 2.0, 1.4),
        line("battle attack incoming", 2.0, 1.4),
        line("battle life critical", 2.2, 1.6),
        line("battle survivors 2", 1.9, 1.3),
        line("evaluation aaa", 1.5, 1.0),
        line("evaluation new record", 1.8, 1.2),
        line("evaluation cheer", 1.6, 1.1),
        line("select music intro", 1.8, 1.2),
        line("select music comment general", 1.7, 1.1),
    ];
    if with_retort {
        lines.push(line("gameplay retort", 1.6, 1.0));
    }
    Pack {
        name: "test".into(),
        lines,
        fallbacks: fallbacks(),
    }
}

/// The test pack's fallbacks: the draft's, and those of the game's lines
/// these tests ask for as the game's chains give them
/// (`ddi_library::announcer::Line::chain`, the one table of them since
/// round EA, B2).
fn fallbacks() -> BTreeMap<String, Vec<String>> {
    let mut f = draft_fallbacks();
    let cleared = "gameplay cleared";
    let glorious = [
        "gameplay full combo w2",
        "gameplay full combo",
        "evaluation full combo w2",
        cleared,
    ];
    let flag = std::iter::once("gameplay lamp glorious full combo").chain(glorious);
    for (line, chain) in [
        ("gameplay remark even", vec!["gameplay comment good"]),
        ("gameplay remark strong", vec!["gameplay comment hot"]),
        ("gameplay remark on fire", vec!["gameplay comment hot"]),
        ("gameplay lamp break flag", vec![cleared]),
        ("gameplay lamp glorious full combo", glorious.to_vec()),
        ("gameplay lamp glorious flag", flag.collect()),
        ("evaluation grade sss", vec!["evaluation aaa"]),
        ("battle stage second", vec!["battle stage not won"]),
        ("battle mark every shock dodged", vec![cleared]),
    ] {
        f.insert(
            line.to_string(),
            chain.into_iter().map(str::to_string).collect(),
        );
    }
    f
}

fn m(at: f64, kind: &str) -> Moment {
    Moment {
        at,
        kind: kind.into(),
        line: None,
        subject: None,
        until: None,
        source: None,
        place: None,
        facts: Facts::default(),
    }
}

fn about(at: f64, kind: &str, subject: u32) -> Moment {
    Moment {
        subject: Some(subject),
        ..m(at, kind)
    }
}

fn fates(r: &Run) -> Vec<(String, Fate)> {
    r.trace.iter().map(|e| (e.kind.clone(), e.fate)).collect()
}

fn said_at(r: &Run, id: usize) -> Option<f64> {
    r.trace[id].steps.iter().find_map(|s| match s {
        Step::Said { at, .. } => Some(*at),
        _ => None,
    })
}

#[test]
fn a_combo_break_cuts_a_milestone_where_the_pack_has_no_retort() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            m(60.0, "milestone"),
            about(61.2, "combo_broken", 1),
            about(61.2, "mistake", 1),
        ],
    );
    assert_eq!(r.trace[0].fate, Fate::SaidThenCut);
    let broken = r.trace.iter().find(|e| e.kind == "combo_broken").unwrap();
    assert_eq!(broken.fate, Fate::Said);
    assert!(r.commands.iter().any(
        |c| matches!(c, Command::Fade { at, seconds, .. } if *at == 61.2 && *seconds == 0.06)
    ));
}

#[test]
fn the_retort_tells_the_mistake_once_and_cuts_the_praise() {
    let r = run(
        &Rules::default(),
        &pack(true),
        Place::Play,
        &[
            m(40.0, "comment_hot"),
            about(40.8, "combo_broken", 7),
            about(40.8, "mistake", 7),
        ],
    );
    let f = fates(&r);
    assert_eq!(f[0], ("comment_hot".into(), Fate::SaidThenCut));
    assert_eq!(f[1], ("retort".into(), Fate::Said));
    assert_eq!(f[2].1, Fate::Told);
    assert_eq!(f[3].1, Fate::Told);
    assert_eq!(r.states.last().unwrap().retort.used, 1);
}

#[test]
fn a_retort_that_follows_waits_for_the_praise_voiced_end() {
    let mut rules = Rules::default();
    rules.retort.cuts = false;
    let r = run(
        &rules,
        &pack(true),
        Place::Play,
        &[m(40.0, "comment_hot"), about(40.8, "mistake", 1)],
    );
    assert_eq!(r.trace[0].fate, Fate::Said);
    assert_eq!(r.trace[1].fate, Fate::WaitedThenSaid);
    assert_eq!(said_at(&r, 1), Some(41.2));
}

#[test]
fn no_retort_before_its_first_second_nor_past_its_budget() {
    let r = run(
        &Rules::default(),
        &pack(true),
        Place::Play,
        &[m(1.0, "comment_hot"), about(1.5, "mistake", 1)],
    );
    assert!(r.trace.iter().all(|e| e.kind != "retort"));
    let r = run(
        &Rules::default(),
        &pack(true),
        Place::Play,
        &[
            m(20.0, "comment_hot"),
            about(20.5, "mistake", 1),
            m(40.0, "comment_hot"),
            about(40.5, "mistake", 2),
        ],
    );
    assert_eq!(r.trace.iter().filter(|e| e.kind == "retort").count(), 1);
}

/// Round S3c: the retort lets the praise be heard first. The milestone
/// says 1.5 s of voice from 30.0: a mistake before 30.75 (half of it,
/// `Retort::heard`) draws the retort then, which cuts in at 30.75; at
/// or after it, at once as before.
#[test]
fn the_retort_lets_the_praise_be_heard_halfway_first() {
    for (miss, cuts_at, waits) in [
        (30.15, 30.75, true),
        (30.75, 30.75, false),
        (31.2, 31.2, false),
    ] {
        let r = run(
            &Rules::default(),
            &pack(true),
            Place::Play,
            &[
                m(30.0, "milestone"),
                about(miss, "combo_broken", 1),
                about(miss, "mistake", 1),
            ],
        );
        let retort = r.trace.iter().find(|e| e.kind == "retort").unwrap();
        assert_eq!(said_at(&r, retort.id), Some(cuts_at), "{miss}");
        let heard = retort.steps.iter().find_map(|s| match s {
            Step::Heard { at, until } => Some((*at, *until)),
            _ => None,
        });
        assert_eq!(heard, waits.then_some((miss, 30.75)), "{miss}");
        assert_eq!(
            retort.fate,
            if waits {
                Fate::WaitedThenSaid
            } else {
                Fate::Said
            },
            "{miss}"
        );
        // The praise cut as the retort cuts in; the mistake told by it,
        // the retort counted from the mistake.
        assert_eq!(r.trace[0].fate, Fate::SaidThenCut);
        assert!(
            r.trace[0].steps.iter().any(
                |s| matches!(s, Step::Cut { at, by, .. } if *at == cuts_at && *by == retort.id)
            )
        );
        assert!(
            r.trace
                .iter()
                .filter(|e| e.kind != "retort" && e.subject == Some(1))
                .all(|e| e.fate == Fate::Told)
        );
        assert_eq!(r.states.last().unwrap().retort.last, Some(miss));
    }
    // A part of none: at once, as before round S3c.
    let mut rules = Rules::default();
    rules.retort.heard = 0.0;
    let r = run(
        &rules,
        &pack(true),
        Place::Play,
        &[m(30.0, "milestone"), about(30.15, "mistake", 1)],
    );
    let retort = r.trace.iter().find(|e| e.kind == "retort").unwrap();
    assert_eq!(said_at(&r, retort.id), Some(30.15));
}

/// While the retort waits (round S3c), an urgent line or the play's end
/// takes the praise as its class says, and the retort is dropped, never
/// said after it; another mistake raises nothing new.
#[test]
fn a_waiting_retort_gives_way_and_tells_a_second_mistake() {
    let mut p = pack(true);
    p.lines.push(line("gameplay last life", 1.6, 1.1));
    for (kind, line) in [
        ("last_life", "gameplay last life"),
        ("cleared", "gameplay cleared"),
    ] {
        let r = run(
            &Rules::default(),
            &p,
            Place::Play,
            &[
                m(30.0, "milestone"),
                about(30.15, "mistake", 1),
                m(30.4, kind),
            ],
        );
        let retort = r.trace.iter().find(|e| e.kind == "retort").unwrap();
        let taker = r.trace.iter().find(|e| e.kind == kind).unwrap();
        assert_eq!(taker.line.as_deref(), Some(line));
        assert_eq!(said_at(&r, taker.id), Some(30.4), "{kind}");
        assert_eq!(retort.fate, Fate::Dropped, "{kind}");
        assert!(retort.steps.iter().any(|s| matches!(
            s,
            Step::Dropped { at, reason: Reason::PraiseTaken { by } } if *at == 30.4 && *by == taker.id
        )));
        assert!(
            !r.commands
                .iter()
                .any(|c| matches!(c, Command::Start { entry, .. } if *entry == retort.id))
        );
    }
    // Two mistakes while it waits: one retort, at halfway, telling both.
    let r = run(
        &Rules::default(),
        &p,
        Place::Play,
        &[
            m(30.0, "milestone"),
            about(30.15, "mistake", 1),
            about(30.4, "combo_broken", 2),
            about(30.4, "mistake", 2),
        ],
    );
    let retorts: Vec<&Entry> = r.trace.iter().filter(|e| e.kind == "retort").collect();
    assert_eq!(retorts.len(), 1);
    assert_eq!(said_at(&r, retorts[0].id), Some(30.75));
    let told: Vec<(&str, Option<u32>, Fate)> = r
        .trace
        .iter()
        .filter(|e| e.kind != "retort" && e.subject.is_some())
        .map(|e| (e.kind.as_str(), e.subject, e.fate))
        .collect();
    assert!(told.iter().all(|e| e.2 == Fate::Told), "{told:?}");
    assert_eq!(told.len(), 3, "{told:?}");
    assert_eq!(r.states.last().unwrap().retort.used, 1);
}

/// A retort waiting (round S3c) wakes the frame it cuts in at.
#[test]
fn a_waiting_retort_is_a_change_by_its_time() {
    let rules = Rules::default();
    let p = pack(true);
    let mut lines = PackLines::new(&p);
    let mut d = Director::new(&rules, Place::Play);
    d.frame(30.0, &[m(30.0, "milestone")], &mut lines);
    d.frame(30.15, &[about(30.15, "mistake", 1)], &mut lines);
    assert!(d.has_waiting());
    assert!(!d.changes_by(30.7));
    assert!(d.changes_by(30.75));
    d.advance(30.75, &mut lines);
    assert!(!d.has_waiting());
    assert_eq!(d.speaking().map(|s| s.kind), Some("retort".to_string()));
}

/// The game's voice runs on the audio clock, its play starting anywhere
/// on it (round S3b): the retort's first 10 s count from the play's
/// start, as given ([`Director::play_starts_at`]).
#[test]
fn no_retort_in_a_play_s_first_seconds_wherever_it_starts() {
    let rules = Rules::default();
    let p = pack(true);
    for (start, praise, retort) in [(1000.0, 1005.0, false), (1000.0, 1015.0, true)] {
        let mut lines = PackLines::new(&p);
        let mut d = Director::new(&rules, Place::Play);
        d.play_starts_at(start);
        d.frame(praise, &[m(praise, "milestone")], &mut lines);
        d.advance(praise + 0.5, &mut lines);
        d.frame(
            praise + 0.5,
            &[about(praise + 0.5, "combo_broken", 1)],
            &mut lines,
        );
        let kinds: Vec<String> = d.entries_from(0).map(|e| e.kind.clone()).collect();
        assert_eq!(
            kinds.iter().any(|k| k == "retort"),
            retort,
            "{praise}: {kinds:?}"
        );
    }
}

/// A praise whose sound has no tail is over as its voice is: a mistake
/// up to 0.4 s later still draws the retort (C6's window, round S3b),
/// said at once, nothing left to cut; later, combo stopped.
#[test]
fn the_retort_s_window_outlasts_a_praise_without_a_tail() {
    let rules = Rules::default();
    let mut p = pack(true);
    p.lines[0] = line("gameplay 100 combo", 1.5, 1.5);
    for (after, retort) in [(0.3, true), (0.5, false)] {
        let mut lines = PackLines::new(&p);
        let mut d = Director::new(&rules, Place::Play);
        d.frame(30.0, &[m(30.0, "milestone")], &mut lines);
        let miss = 30.0 + 1.5 + after;
        d.advance(miss, &mut lines);
        d.frame(miss, &[about(miss, "combo_broken", 1)], &mut lines);
        let fates: Vec<(String, Fate)> = d
            .entries_from(0)
            .map(|e| (e.kind.clone(), e.fate))
            .collect();
        let said = |k: &str| fates.contains(&(k.to_string(), Fate::Said));
        assert_eq!(said("retort"), retort, "{after}: {fates:?}");
        assert_eq!(said("combo_broken"), !retort, "{after}: {fates:?}");
        assert!(said("milestone"), "{after}: {fates:?}");
    }
}

#[test]
fn a_milestone_waits_behind_a_remark_within_its_window() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[m(30.0, "comment_good"), m(31.0, "milestone")],
    );
    assert_eq!(r.trace[1].fate, Fate::WaitedThenSaid);
    assert_eq!(said_at(&r, 1), Some(31.3));
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[m(30.0, "comment_good"), m(30.1, "milestone")],
    );
    assert_eq!(r.trace[1].fate, Fate::Dropped);
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::WindowPassed { .. },
            ..
        })
    ));
}

/// A marker of round S2d's spacing: `kind` with `until` (and a line).
fn marker(at: f64, kind: &str, until: Option<f64>, line: Option<&str>) -> Moment {
    Moment {
        until,
        line: line.map(str::to_string),
        subject: Some(0),
        ..m(at, kind)
    }
}

/// Round S2d: a remark comes no sooner than the spacing's numbers after
/// the last line said and the last remark (another state sooner), held
/// back, not dropped, until then.
#[test]
fn remarks_are_spaced_and_held_not_dropped() {
    let s = Rules::default().spacing;
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            m(30.0, "comment_good"),
            m(35.0, "comment_hot"),
            m(45.0, "comment_hot"),
        ],
    );
    assert_eq!(said_at(&r, 0), Some(30.0));
    // Another state: the space between remarks of another state from
    // the first's start (later than the space after its voice).
    assert!(matches!(
        r.trace[1].steps[0],
        Step::Held {
            why: Hold::Between { changed: true, .. },
            ..
        }
    ));
    assert_eq!(said_at(&r, 1), Some(30.0 + s.between_changed));
    // The same state again: the whole space between remarks.
    assert_eq!(said_at(&r, 2), Some(30.0 + s.between_changed + s.between));
    // No remark sooner than the space after any line: a milestone's.
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            Moment {
                line: Some("gameplay 100 combo".into()),
                ..m(10.0, "milestone")
            },
            m(12.0, "comment_good"),
        ],
    );
    assert_eq!(said_at(&r, 1), Some(10.0 + 1.5 + s.after_line));
}

/// Round S2d: no remark before the play's start says (the marker's
/// time); a newer remark held takes the place of an older one (the
/// state of then); the play's end drops one still held.
#[test]
fn the_start_holds_remarks_and_a_newer_takes_the_older_s_place() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            marker(0.0, "remarks_open", Some(20.0), None),
            m(10.0, "comment_good"),
            m(14.0, "comment_hot"),
        ],
    );
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::Replaced { by: 2 },
            ..
        })
    ));
    assert!(matches!(
        r.trace[2].steps[0],
        Step::Held {
            why: Hold::Start { from: 20.0 },
            until: 20.0,
            ..
        }
    ));
    assert_eq!(said_at(&r, 2), Some(20.0));
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            marker(0.0, "remarks_open", Some(20.0), None),
            m(10.0, "comment_good"),
            m(15.0, "cleared"),
        ],
    );
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::HeldAtEnd { by: 2 },
            ..
        })
    ));
}

/// Round FD (proposed): over a quiet stretch (a trouble spot from its
/// warning to its end) a remark waits until its end and the spacing's
/// `late` (0.5 s) and is said then;
/// danger, about failing, is not held by it; a stretch ended early
/// (`until` none) lets the remark go at once.
#[test]
fn a_remark_waits_out_a_quiet_stretch() {
    let quiet = |at: f64, until: Option<f64>| marker(at, "remarks_quiet", until, None);
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[quiet(29.0, Some(40.0)), m(30.0, "comment_good")],
    );
    assert!(matches!(
        r.trace[1].steps[0],
        Step::Held {
            why: Hold::Quiet { until: 40.0 },
            until: 40.5,
            ..
        }
    ));
    assert_eq!(said_at(&r, 1), Some(40.5));
    let mut with_danger = pack(false);
    with_danger
        .lines
        .push(line("gameplay comment danger", 1.9, 1.3));
    let r = run(
        &Rules::default(),
        &with_danger,
        Place::Play,
        &[quiet(29.0, Some(40.0)), m(31.0, "danger")],
    );
    assert_eq!(said_at(&r, 1), Some(31.0));
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            quiet(29.0, Some(40.0)),
            m(30.0, "comment_good"),
            quiet(33.0, None),
        ],
    );
    assert_eq!(said_at(&r, 1), Some(33.0));
}

/// Review 6 (item 7): the quiet stretch's marker is told as what it is,
/// never as a mistake's marker: from when to when no remark starts, and
/// that a stretch ended early lets them go.
#[test]
fn the_quiet_stretch_s_marker_says_what_it_is() {
    let quiet = |at: f64, until: Option<f64>| marker(at, "remarks_quiet", until, None);
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[quiet(29.0, Some(40.0)), quiet(33.0, None)],
    );
    assert_eq!(
        r.trace[0].words,
        [
            "At 29.00: no remark starts until 40.00 (a trouble spot from its warning to its end); those about failing may."
        ]
    );
    assert_eq!(
        r.trace[1].words,
        ["At 33.00: the quiet stretch ended early; the remarks may be said."]
    );
}

/// Round S4b (2.14 item 30): while the evaluation does not agree with
/// itself its remarks wait, with no time of their own, and are said once
/// it agrees again; danger is not held by it; the play's end drops one
/// still waiting.
#[test]
fn the_evaluation_s_remarks_wait_while_it_is_unsettled() {
    let wait = |at: f64, since: Option<f64>| marker(at, "remarks_wait", since, None);
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            wait(29.0, Some(29.0)),
            m(30.0, "comment_good"),
            wait(44.0, None),
        ],
    );
    assert!(matches!(
        r.trace[1].steps[0],
        Step::Held {
            why: Hold::Unsettled { since: 29.0 },
            until: crate::UNSETTLED,
            ..
        }
    ));
    // Agreeing again at 44: said then.
    assert_eq!(said_at(&r, 1), Some(44.0));
    // Danger, about failing, is not the evaluation's: never held by it.
    let mut with_danger = pack(false);
    with_danger
        .lines
        .push(line("gameplay comment danger", 1.9, 1.3));
    let r = run(
        &Rules::default(),
        &with_danger,
        Place::Play,
        &[wait(29.0, Some(29.0)), m(31.0, "danger")],
    );
    assert_eq!(said_at(&r, 1), Some(31.0));
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            wait(29.0, Some(29.0)),
            m(30.0, "comment_good"),
            m(80.0, "cleared"),
        ],
    );
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::HeldAtEnd { by: 2 },
            ..
        })
    ));
    // Not unsettled: said at once.
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            wait(20.0, Some(20.0)),
            wait(25.0, None),
            m(30.0, "comment_good"),
        ],
    );
    assert_eq!(said_at(&r, 2), Some(30.0));
}

/// Round S4b (2.14 item 28): Rough, a remark of the evaluation's form
/// the pack has no line for, is not said and takes the place of a remark
/// held (the state of then); today's comments keep theirs.
#[test]
fn a_rough_remark_with_no_line_takes_the_held_one_s_place() {
    let open = marker(0.0, "remarks_open", Some(20.0), None);
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            open.clone(),
            m(10.0, "remark_even"),
            m(14.0, "remark_rough"),
        ],
    );
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::Replaced { by: 2 },
            ..
        })
    ));
    assert!(matches!(
        r.trace[2].steps.last(),
        Some(Step::Dropped {
            reason: Reason::NoLine { .. },
            ..
        })
    ));
    // Even said with comment good, its fallback, where nothing replaces
    // it.
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[open.clone(), m(10.0, "remark_even")],
    );
    assert_eq!(said_at(&r, 1), Some(20.0));
    assert_eq!(r.trace[1].line.as_deref(), Some("gameplay comment good"));
    // Today's comment with no line leaves the held one as it was.
    let mut no_hot = pack(false);
    no_hot.lines.retain(|l| l.id != "gameplay comment hot");
    let r = run(
        &Rules::default(),
        &no_hot,
        Place::Play,
        &[open, m(10.0, "comment_good"), m(14.0, "comment_hot")],
    );
    assert_eq!(said_at(&r, 1), Some(20.0));
}

/// A pack with Rough's remark (round S9), and a rough remark of stretch
/// `stretch` raised at `at`.
fn with_rough() -> Pack {
    let mut p = pack(true);
    p.lines.push(line("gameplay remark rough", 1.4, 0.9));
    p
}

fn rough(at: f64, stretch: u32) -> Moment {
    Moment {
        subject: Some(stretch),
        ..m(at, "remark_rough")
    }
}

/// The rough remarks said in `r`, by their time.
fn roughs_said(r: &Run) -> Vec<f64> {
    r.trace
        .iter()
        .filter(|e| e.kind == "remark_rough")
        .filter_map(|e| said_at(r, e.id))
        .collect()
}

/// Round S9 (2.14 item 28, decided 2026-12-18): the rough remark is said
/// once a rough stretch. Three raised in one stretch, each far enough
/// from the last by the spacing, say one; another stretch, after an even
/// remark, says it again; the later ones of a stretch are dropped as
/// already said, the even remark between them as today.
#[test]
fn the_rough_remark_is_said_once_a_stretch() {
    let open = marker(0.0, "remarks_open", Some(5.0), None);
    let r = run(
        &Rules::default(),
        &with_rough(),
        Place::Play,
        &[
            open.clone(),
            rough(10.0, 1),
            rough(40.0, 1),
            rough(70.0, 1),
            m(85.0, "remark_even"),
            rough(110.0, 2),
            rough(140.0, 2),
        ],
    );
    assert_eq!(roughs_said(&r), [10.0, 110.0], "{:#?}", fates(&r));
    for id in [2, 3, 6] {
        assert_eq!(r.trace[id].fate, Fate::Dropped, "{id}");
        assert!(
            matches!(
                r.trace[id].steps.last(),
                Some(Step::Dropped {
                    reason: Reason::SaidThisStretch { by: 1 | 5 },
                    ..
                })
            ),
            "{:?}",
            r.trace[id].steps
        );
    }
    // The even remark is said where it was before.
    let mut no_rule = Rules::default();
    for k in &mut no_rule.kinds {
        k.tags.retain(|t| *t != Tag::OnceAStretch);
    }
    let before = run(
        &no_rule,
        &with_rough(),
        Place::Play,
        &[open, rough(10.0, 1), m(85.0, "remark_even")],
    );
    assert_eq!(said_at(&r, 4), said_at(&before, 2));
    // Its words say why.
    assert!(
        r.trace[2]
            .words
            .iter()
            .any(|w| w.contains("already said this stretch")),
        "{:?}",
        r.trace[2].words
    );
}

/// Round S9: a rough remark held by the spacing and then said uses its
/// stretch up; one that could not be said (held, then its place taken
/// by danger's comment) does not, and the next of the stretch is said.
#[test]
fn a_rough_remark_counts_once_it_is_said() {
    // Held from 10 until the remarks open at 20, said then.
    let r = run(
        &Rules::default(),
        &with_rough(),
        Place::Play,
        &[
            marker(0.0, "remarks_open", Some(20.0), None),
            rough(10.0, 1),
            rough(45.0, 1),
        ],
    );
    assert!(matches!(r.trace[1].steps[0], Step::Held { .. }));
    assert_eq!(roughs_said(&r), [20.0]);
    // Held, then danger's comment takes its place: the stretch is not
    // used up.
    let mut p = with_rough();
    p.lines.push(line("gameplay comment danger", 1.9, 1.3));
    let r = run(
        &Rules::default(),
        &p,
        Place::Play,
        &[
            marker(0.0, "remarks_open", Some(20.0), None),
            rough(10.0, 1),
            m(15.0, "danger"),
            rough(40.0, 1),
        ],
    );
    assert!(
        matches!(
            r.trace[1].steps.last(),
            Some(Step::Dropped {
                reason: Reason::Replaced { by: 2 },
                ..
            })
        ),
        "{:?}",
        r.trace[1].steps
    );
    assert_eq!(roughs_said(&r), [40.0]);
}

/// Round S9: a pack without Rough's line hears nothing of the rule:
/// every rough remark is dropped for want of a line, takes a held
/// remark's place, and no remark after it is held back for it.
#[test]
fn a_pack_without_the_rough_line_hears_nothing_of_the_rule() {
    let moments = [
        marker(0.0, "remarks_open", Some(20.0), None),
        m(10.0, "remark_even"),
        rough(14.0, 1),
        rough(40.0, 1),
        rough(70.0, 1),
        m(80.0, "remark_even"),
        rough(95.0, 2),
    ];
    let mut no_rule = Rules::default();
    for k in &mut no_rule.kinds {
        k.tags.retain(|t| *t != Tag::OnceAStretch);
    }
    let now = run(&Rules::default(), &pack(true), Place::Play, &moments);
    let before = run(&no_rule, &pack(true), Place::Play, &moments);
    assert_eq!(now.trace, before.trace);
    assert_eq!(now.commands, before.commands);
    assert!(matches!(
        now.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::Replaced { by: 2 },
            ..
        })
    ));
    for id in [2, 3, 4, 6] {
        assert!(now.trace[id].unsounded(), "{id}");
    }
    assert_eq!(said_at(&now, 5), Some(80.0));
}

/// Round S9: the rough remark is bad news, so a mistake while it is said
/// draws no retort (the retort answers praise alone); and a rough
/// remark whose stretch's number is a mistake's, in the frame the
/// retort tells that mistake, is not told by it (a subject names a
/// mistake only on a mistake's moments).
#[test]
fn the_rough_remark_never_brings_the_retort() {
    let open = marker(0.0, "remarks_open", Some(5.0), None);
    let r = run(
        &Rules::default(),
        &with_rough(),
        Place::Play,
        &[open.clone(), rough(30.0, 1), about(30.4, "mistake", 1)],
    );
    assert_eq!(r.trace[1].sense, Some(Sense::BadNews));
    assert_eq!(roughs_said(&r), [30.0]);
    assert!(
        r.trace.iter().all(|e| e.kind != "retort"),
        "{:#?}",
        fates(&r)
    );
    // Praise speaking, mistake 1 draws the retort; the rough remark of
    // stretch 1 in its frame is its own.
    let r = run(
        &Rules::default(),
        &with_rough(),
        Place::Play,
        &[
            open,
            m(30.0, "comment_hot"),
            about(30.8, "mistake", 1),
            rough(30.8, 1),
        ],
    );
    assert!(
        r.trace.iter().any(|e| e.kind == "retort"),
        "{:#?}",
        fates(&r)
    );
    let e = r.trace.iter().find(|e| e.kind == "remark_rough").unwrap();
    assert_ne!(e.fate, Fate::Told, "{:?}", e.steps);
}

/// Round S9B (the maintainer's of 2026-12-19: "when succeeding a trouble
/// spot, the spoken line shouldn't count to trigger a retort"): a spot
/// gone through clean is praise for something done, which a later
/// mistake does not take back. A mistake while spot clean or spot clean
/// first is said, or just after its voice ends within the retort's
/// window, draws no retort: it is told as with no praise before it (the
/// combo stopped, an urgent line, cutting it where it still speaks).
/// Also where the pack makes the line or its take praise. A milestone's
/// praise before the same mistake still draws it.
#[test]
fn a_spot_gone_through_clean_never_draws_the_retort() {
    let mut p = pack(true);
    p.lines.push(line("gameplay spot clean", 1.9, 1.3));
    p.lines.push(line("gameplay spot clean first", 1.9, 1.3));
    let mut marked = p.clone();
    for l in &mut marked.lines {
        if l.id == "gameplay spot clean" {
            l.sense = Some(Sense::Praise);
        }
        if l.id == "gameplay spot clean first" {
            l.takes[0].sense = Some(Sense::Praise);
        }
    }
    for (pack, name) in [(&p, "the pack as it is"), (&marked, "praise by the pack")] {
        for praise in ["spot_clean", "spot_clean_first"] {
            // While it is said (0.8 s in, past half its voice), and 0.2 s
            // after its voice ends (inside the retort's 0.4 s).
            for after in [0.8, 1.5] {
                let r = run(
                    &Rules::default(),
                    pack,
                    Place::Play,
                    &[
                        m(40.0, praise),
                        about(40.0 + after, "combo_broken", 1),
                        about(40.0 + after, "mistake", 1),
                    ],
                );
                let what = format!("{name}, {praise}, {after} s on");
                assert!(
                    r.trace.iter().all(|e| e.kind != "retort"),
                    "{what}: {:#?}",
                    fates(&r)
                );
                let broken = r.trace.iter().find(|e| e.kind == "combo_broken").unwrap();
                assert_eq!(broken.fate, Fate::Said, "{what}");
                // Still speaking: the combo stopped cuts it, as the
                // classes say (urgent over an event).
                let cut = after < 1.3;
                assert_eq!(
                    r.trace[0].fate == Fate::SaidThenCut,
                    cut,
                    "{what}: {:?}",
                    r.trace[0].steps
                );
            }
        }
    }
    // A milestone's or a remark's praise, the same mistake: the retort.
    for praise in ["milestone", "comment_hot"] {
        let r = run(
            &Rules::default(),
            &p,
            Place::Play,
            &[
                m(40.0, praise),
                about(40.8, "combo_broken", 1),
                about(40.8, "mistake", 1),
            ],
        );
        assert!(
            r.trace.iter().any(|e| e.kind == "retort"),
            "{praise}: {:#?}",
            fates(&r)
        );
    }
}

/// Round S2d: a remark is not started where its voice and the space
/// ahead reach a line expected; it is held, said after that line (and
/// the space after it), or at once where the line is no longer
/// expected (the combo broke).
#[test]
fn a_remark_waits_for_a_line_expected() {
    let s = Rules::default().spacing;
    let expect =
        |at: f64, until: Option<f64>| marker(at, "expected", until, Some("gameplay 100 combo"));
    let milestone = |at: f64| Moment {
        line: Some("gameplay 100 combo".into()),
        ..m(at, "milestone")
    };
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            expect(0.0, Some(50.0)),
            m(48.0, "comment_good"),
            milestone(50.0),
        ],
    );
    assert!(matches!(
        r.trace[1].steps[0],
        Step::Held {
            why: Hold::Ahead { at: 50.0, .. },
            ..
        }
    ));
    assert_eq!(said_at(&r, 2), Some(50.0));
    assert_eq!(said_at(&r, 1), Some(50.0 + 1.5 + s.after_line));
    // Far enough ahead: said at once.
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[expect(0.0, Some(60.0)), m(48.0, "comment_good")],
    );
    assert_eq!(said_at(&r, 1), Some(48.0));
    // The combo broke at 49: no longer expected, said then.
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            expect(0.0, Some(50.0)),
            m(48.0, "comment_good"),
            expect(49.0, None),
        ],
    );
    assert_eq!(said_at(&r, 1), Some(49.0));
}

/// Round S2d: a remark about failing keeps its own numbers: its own
/// start and space after any line; never held back by another state's
/// remark or a line expected; the same state's space between remarks.
#[test]
fn danger_keeps_its_own_spacing() {
    let s = Rules::default().spacing;
    let mut p = pack(false);
    p.lines.push(line("gameplay comment danger", 1.9, 1.4));
    let r = run(
        &Rules::default(),
        &p,
        Place::Play,
        &[
            marker(0.0, "remarks_open", Some(20.0), None),
            marker(0.0, "danger_open", Some(8.0), None),
            marker(0.0, "expected", Some(31.0), Some("gameplay 100 combo")),
            m(9.0, "danger"),
            m(25.0, "comment_good"),
            m(29.0, "danger"),
            m(40.0, "danger"),
        ],
    );
    assert_eq!(said_at(&r, 3), Some(9.0));
    assert_eq!(said_at(&r, 4), Some(25.0));
    // Another state's remark 4 s before, a line expected in 2 s: its own
    // space after the good comment's voice alone.
    assert_eq!(said_at(&r, 5), Some(29.0));
    assert!(1.3 + s.danger.after_line < 4.0);
    // Danger again: the same state's space between remarks.
    assert_eq!(said_at(&r, 6), Some(29.0 + s.between));
}

#[test]
fn in_a_frame_the_urgent_goes_first_and_the_milestone_is_dropped() {
    let mut attack = m(60.0, "attack_incoming");
    attack.until = Some(63.0);
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Stage,
        &[m(60.0, "milestone"), attack],
    );
    let incoming = r
        .trace
        .iter()
        .find(|e| e.kind == "attack_incoming")
        .unwrap();
    assert_eq!(incoming.fate, Fate::Said);
    let milestone = r.trace.iter().find(|e| e.kind == "milestone").unwrap();
    assert!(matches!(
        milestone.steps.last(),
        Some(Step::Dropped {
            reason: Reason::Outranked { .. },
            ..
        })
    ));
}

#[test]
fn o13_lets_a_battle_line_cut_a_milestone() {
    let moments = [m(60.0, "milestone"), m(60.5, "survivors")];
    let r = run(&Rules::default(), &pack(false), Place::Stage, &moments);
    assert_eq!(r.trace[1].fate, Fate::WaitedThenSaid);
    let mut rules = Rules::default();
    rules.choices.battle_cuts_milestones = true;
    let r = run(&rules, &pack(false), Place::Stage, &moments);
    assert_eq!(r.trace[0].fate, Fate::SaidThenCut);
    assert_eq!(r.trace[1].fate, Fate::Said);
}

#[test]
fn a_higher_urgent_cuts_a_lower_one() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Stage,
        &[m(10.0, "life_critical"), m(10.5, "attack_incoming")],
    );
    assert_eq!(r.trace[0].fate, Fate::SaidThenCut);
    assert!(matches!(
        r.trace[0].steps.last(),
        Some(Step::Cut {
            rule: CutRule::HigherOrder,
            ..
        })
    ));
}

#[test]
fn o16_a_pack_lowers_combo_broken_so_it_never_cuts() {
    let mut p = pack(false);
    for l in &mut p.lines {
        if l.id == "gameplay combo stopped" {
            l.class = Some(Class::Event);
        }
    }
    let moments = [m(60.0, "milestone"), about(61.0, "combo_broken", 1)];
    let r = run(&Rules::default(), &p, Place::Play, &moments);
    assert_eq!(r.trace[0].fate, Fate::Said);
    assert_eq!(r.trace[1].fate, Fate::WaitedThenSaid);
    let mut rules = Rules::default();
    rules.choices.pack_class = PackClass::None;
    let r = run(&rules, &p, Place::Play, &moments);
    assert_eq!(r.trace[0].fate, Fate::SaidThenCut);
    // The draft's answer, lower only, lowers it as well.
    rules.choices.pack_class = PackClass::Lower;
    let r = run(&rules, &p, Place::Play, &moments);
    assert_eq!(r.trace[1].fate, Fate::WaitedThenSaid);
}

/// O16, decided 2026-12-15: a pack may raise a line's class too. Life
/// lost made urgent cuts the comment it would have waited behind; only
/// lower, it waits, and its window closes first.
#[test]
fn o16_a_pack_may_raise_a_line_and_it_then_cuts() {
    let mut p = pack(false);
    for l in &mut p.lines {
        if l.id == "gameplay life lost" {
            l.class = Some(Class::Urgent);
        }
    }
    let moments = [m(40.0, "comment_good"), m(40.2, "life_lost")];
    let r = run(&Rules::default(), &p, Place::Play, &moments);
    assert_eq!(r.trace[0].fate, Fate::SaidThenCut);
    assert_eq!(r.trace[1].fate, Fate::Said);
    assert_eq!(r.trace[1].class, Some(Class::Urgent));
    assert!(r.trace[1].steps.iter().any(|s| matches!(
        s,
        Step::ClassRaised {
            from: Class::Event,
            to: Class::Urgent
        }
    )));
    // Its window and cooldown stay its own: a second loss within 2 s is
    // in life lost's cooldown.
    let r = run(
        &Rules::default(),
        &p,
        Place::Play,
        &[m(40.0, "life_lost"), m(41.0, "life_lost")],
    );
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::Cooldown { .. },
            ..
        })
    ));
    let mut rules = Rules::default();
    rules.choices.pack_class = PackClass::Lower;
    let r = run(&rules, &p, Place::Play, &moments);
    assert_eq!(r.trace[0].fate, Fate::Said);
    assert_eq!(r.trace[1].fate, Fate::Dropped);
    // Never the opening class, which is no pack's.
    for l in &mut p.lines {
        if l.id == "gameplay life lost" {
            l.class = Some(Class::Opening);
        }
    }
    let r = run(&Rules::default(), &p, Place::Play, &moments);
    assert_eq!(r.trace[1].class, Some(Class::Event));
}

#[test]
fn o3_a_neutral_take_draws_no_retort() {
    let mut p = pack(true);
    for l in &mut p.lines {
        if l.id == "gameplay comment hot" {
            l.takes[0].sense = Some(Sense::Neutral);
        }
    }
    let moments = [m(40.0, "comment_hot"), about(40.8, "mistake", 1)];
    for pack_sense in [PackSense::Any, PackSense::NeutralOnPraise] {
        let mut rules = Rules::default();
        rules.choices.pack_sense = pack_sense;
        let r = run(&rules, &p, Place::Play, &moments);
        assert!(r.trace.iter().all(|e| e.kind != "retort"), "{pack_sense:?}");
        assert_eq!(r.trace[0].sense, Some(Sense::Neutral));
    }
    let mut rules = Rules::default();
    rules.choices.pack_sense = PackSense::None;
    let r = run(&rules, &p, Place::Play, &moments);
    assert!(r.trace.iter().any(|e| e.kind == "retort"));
}

/// O3, decided 2026-12-15: a pack may give a take or a line any sense. A
/// plain comment's line made praise draws the retort; a milestone's take
/// made bad news draws none, and the draft's answer (only neutral, on
/// praise) takes neither.
#[test]
fn o3_a_pack_may_set_any_sense() {
    let mut p = pack(true);
    for l in &mut p.lines {
        if l.id == "gameplay comment good" {
            l.sense = Some(Sense::Praise);
        }
        if l.id == "gameplay 100 combo" {
            l.takes[0].sense = Some(Sense::BadNews);
        }
    }
    let good = [m(40.0, "comment_good"), about(40.8, "mistake", 1)];
    let milestone = [m(40.0, "milestone"), about(40.8, "mistake", 1)];
    let r = run(&Rules::default(), &p, Place::Play, &good);
    assert!(r.trace.iter().any(|e| e.kind == "retort"));
    assert!(r.trace[0].steps.iter().any(|s| matches!(
        s,
        Step::SenseSet {
            from: Sense::Neutral,
            to: Sense::Praise,
            take: false
        }
    )));
    let r = run(&Rules::default(), &p, Place::Play, &milestone);
    assert!(r.trace.iter().all(|e| e.kind != "retort"));
    assert_eq!(r.trace[0].sense, Some(Sense::BadNews));
    let mut rules = Rules::default();
    rules.choices.pack_sense = PackSense::NeutralOnPraise;
    let r = run(&rules, &p, Place::Play, &good);
    assert!(r.trace.iter().all(|e| e.kind != "retort"));
    let r = run(&rules, &p, Place::Play, &milestone);
    assert!(r.trace.iter().any(|e| e.kind == "retort"));
    assert!(
        r.trace[0]
            .steps
            .iter()
            .all(|s| !matches!(s, Step::SenseSet { .. }))
    );
}

/// Round S9B: the game notes the aim it raised a warning ahead for on its
/// entry, before what came of it, and the trace says it in words.
#[test]
fn a_warning_ahead_notes_the_aim_the_game_raised_it_for() {
    let rules = Rules::default();
    let mut p = pack(false);
    p.lines.push(line("gameplay spot ahead", 1.8, 1.2));
    let mut lines = PackLines::new(&p);
    let mut d = Director::new(&rules, Place::Play);
    let first = d.next_id();
    d.frame(
        20.8,
        &[Moment {
            until: Some(24.0),
            ..m(20.8, "spot_ahead")
        }],
        &mut lines,
    );
    d.aimed(first, 22.0, 2.0, 2.8);
    // An entry no longer (or never) kept: nothing.
    d.aimed(first + 5, 1.0, 1.0, 1.0);
    let r = d.finish();
    assert!(
        matches!(
            r.trace[0].steps[..],
            [
                Step::Aimed {
                    end: 22.0,
                    before: 2.0,
                    beats: 2.8
                },
                Step::Said { .. }
            ]
        ),
        "{:?}",
        r.trace[0].steps
    );
    assert_eq!(
        r.trace[0].words[0],
        "Raised for its voice, said at once, to end at 22.00: 2.00 s before where it must have ended (the beats counted there take 2.80 s, kept to the most, 2.00 s)."
    );
}

/// O7, decided 2026-12-15: the warning before a trouble spot is said only
/// where its voice ends before the spot; it waits no later than that.
#[test]
fn o7_a_spot_ahead_ends_before_the_spot_or_is_not_said() {
    let mut p = pack(false);
    p.lines.push(line("gameplay spot ahead", 1.8, 1.2));
    let ahead = |at: f64, spot: f64| Moment {
        until: Some(spot),
        ..m(at, "spot_ahead")
    };
    // Raised 4 s ahead: said at once, its voice ending 2.8 s before.
    let r = run(&Rules::default(), &p, Place::Play, &[ahead(20.0, 24.0)]);
    assert_eq!(r.trace[0].fate, Fate::Said);
    assert_eq!(r.trace[0].until, Some(24.0 - 1.2));
    // Raised 1 s ahead: its 1.2 s of voice cannot end before the spot.
    let r = run(&Rules::default(), &p, Place::Play, &[ahead(23.0, 24.0)]);
    assert!(matches!(
        r.trace[0].steps.last(),
        Some(Step::Dropped {
            reason: Reason::NoTime { .. },
            ..
        })
    ));
    // Behind a milestone (voiced 1.5 s) said at 20.5: it waits until 22.0
    // and is said, ending at 23.2; behind one said at 21.5, the voice is
    // free at 23.0, past its latest start (22.8): not said.
    for (at, said) in [(20.5, true), (21.5, false)] {
        let r = run(
            &Rules::default(),
            &p,
            Place::Play,
            &[m(at, "milestone"), ahead(at + 0.5, 24.0)],
        );
        assert_eq!(r.trace[1].fate == Fate::WaitedThenSaid, said, "{at}");
    }
    // No line in the pack: silent, no fallback.
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[ahead(20.0, 24.0)],
    );
    assert!(matches!(
        r.trace[0].steps.last(),
        Some(Step::Dropped {
            reason: Reason::NoLine { .. },
            ..
        })
    ));
}

/// O12: the comeback is an event of praise, not told in a battle stage.
#[test]
fn o12_the_comeback_is_praise_and_not_told_in_a_stage() {
    let mut p = pack(false);
    p.lines.push(line("gameplay comeback", 1.8, 1.2));
    let r = run(&Rules::default(), &p, Place::Play, &[m(60.0, "comeback")]);
    assert_eq!(r.trace[0].fate, Fate::Said);
    assert_eq!(r.trace[0].class, Some(Class::Event));
    assert_eq!(r.trace[0].sense, Some(Sense::Praise));
    let r = run(&Rules::default(), &p, Place::Stage, &[m(60.0, "comeback")]);
    assert!(matches!(
        r.trace[0].steps.last(),
        Some(Step::Dropped {
            reason: Reason::NotHere,
            ..
        })
    ));
    // Without its line: silent.
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[m(60.0, "comeback")],
    );
    assert_eq!(r.trace[0].fate, Fate::Dropped);
}

/// O15, decided 2026-12-15: the hot and good comments stay out of a
/// battle stage with the evaluation that takes them over.
#[test]
fn o15_hot_and_good_are_not_told_in_a_stage() {
    for kind in ["comment_hot", "comment_good"] {
        let r = run(
            &Rules::default(),
            &pack(false),
            Place::Stage,
            &[m(40.0, kind)],
        );
        assert_eq!(r.trace[0].fate, Fate::Dropped, "{kind}");
        let r = run(
            &Rules::default(),
            &pack(false),
            Place::Play,
            &[m(40.0, kind)],
        );
        assert_eq!(r.trace[0].fate, Fate::Said, "{kind}");
    }
}

/// Notes every quarter second from `from` to `to`.
fn notes(from: f64, to: f64) -> Vec<f64> {
    let n = ((to - from) / 0.25).round() as usize;
    (0..=n).map(|i| from + i as f64 * 0.25).collect()
}

fn near(a: &[f64], b: &[f64]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-6)
}

/// O12's rule over the life gauge: a gauge bouncing around the danger
/// line comes to a near fail once 4 s below it add up within 15 s; the
/// recovery restarts at every fall to 50%, and the comeback comes once
/// it holds 8 s.
#[test]
fn a_comeback_needs_a_near_fail_then_eight_seconds_held() {
    let rule = Comeback::default();
    let gauge = Gauge::life_bar();
    let n = notes(0.0, 120.0);
    let life = [
        (0.0, 0.6),
        (10.0, 0.15), // below for 1.5 s
        (11.5, 0.3),
        (13.0, 0.1), // 1.5 s more: 3 s in all
        (14.5, 0.25),
        (16.0, 0.18), // the fourth second reached at 17.0
        (18.0, 0.4),
        (20.0, 0.55), // above 50% for 5 s ...
        (25.0, 0.45), // ... then under it: the count starts again
        (27.0, 0.6),  // held from 27.0: the comeback at 35.0
    ];
    let c = comebacks(&rule, &gauge, &life, &n);
    assert!(near(&c.near_fails, &[17.0]), "{c:?}");
    assert!(near(&c.comebacks, &[35.0]), "{c:?}");
    // At exactly 50% it is not above: the count starts again there too.
    let mut flat = life.to_vec();
    flat[8] = (25.0, 0.5);
    let c = comebacks(&rule, &gauge, &flat, &n);
    assert!(near(&c.comebacks, &[35.0]), "{c:?}");
}

/// One dip that is none: 3 s below the line, then a long climb back, is
/// no near fail; nor is 4 s below spread over more than 15 s.
#[test]
fn a_short_dip_is_no_near_fail() {
    let rule = Comeback::default();
    let gauge = Gauge::life_bar();
    let n = notes(0.0, 120.0);
    let c = comebacks(&rule, &gauge, &[(0.0, 0.6), (10.0, 0.1), (13.0, 0.7)], &n);
    assert!(c.near_fails.is_empty() && c.comebacks.is_empty(), "{c:?}");
    let spread = [
        (0.0, 0.6),
        (10.0, 0.1),
        (12.0, 0.4),
        (27.5, 0.1), // 2 s more, 17.5 s after the first began
        (29.5, 0.7),
    ];
    let c = comebacks(&rule, &gauge, &spread, &n);
    assert!(c.near_fails.is_empty(), "{c:?}");
}

/// A break in the notes stops both counts for its whole length: time
/// below the line in a break counts nothing, and the recovery's count
/// pauses through one and goes on after it.
#[test]
fn a_break_in_the_notes_stops_the_counts() {
    let rule = Comeback::default();
    let gauge = Gauge::life_bar();
    // Notes to 22.0, a break to 30.0, notes again.
    let mut n = notes(0.0, 22.0);
    n.extend(notes(30.0, 120.0));
    // Below from 20.0 to 33.0: 2 s before the break, none in it, 2 s
    // after: the near fail at 32.0, not at 24.0.
    let life = [(0.0, 0.6), (20.0, 0.1), (33.0, 0.7)];
    let c = comebacks(&rule, &gauge, &life, &n);
    assert!(near(&c.near_fails, &[32.0]), "{c:?}");
    assert!(near(&c.comebacks, &[41.0]), "{c:?}");
    // The recovery held 5 s before a break and 3 s after it: the count
    // goes on, the comeback 3 s after the notes come back.
    let life = [(0.0, 0.1), (4.0, 0.6)];
    let mut n = notes(0.0, 9.0);
    n.extend(notes(20.0, 60.0));
    let c = comebacks(&rule, &gauge, &life, &n);
    assert!(near(&c.near_fails, &[4.0]), "{c:?}");
    assert!(near(&c.comebacks, &[23.0]), "{c:?}");
    assert_eq!(c.running, vec![(0.0, 9.0), (20.0, 60.0)]);
    // A gap of 2 s is no break; of more, it is.
    assert_eq!(
        comebacks(&rule, &gauge, &[], &[0.0, 2.0, 4.5]).running,
        vec![(0.0, 2.0)]
    );
}

/// At most twice a play, a near fail each; never on a gauge that cannot
/// fail, has no danger line or counts lives.
#[test]
fn at_most_two_comebacks_and_only_where_the_gauge_can_fail() {
    let rule = Comeback::default();
    let n = notes(0.0, 200.0);
    let mut life = vec![(0.0, 0.6)];
    for k in 0..3 {
        let t = 10.0 + 30.0 * k as f64;
        life.extend([(t, 0.1), (t + 5.0, 0.7)]);
    }
    let c = comebacks(&rule, &Gauge::life_bar(), &life, &n);
    assert!(near(&c.near_fails, &[14.0, 44.0]), "{c:?}");
    assert!(near(&c.comebacks, &[23.0, 53.0]), "{c:?}");
    // A comeback answers one near fail: what was below before it counts
    // for no later one.
    let life = [
        (0.0, 0.1),
        (4.0, 0.6),
        (12.0, 0.1),
        (12.5, 0.6),
        (30.0, 0.1),
        (30.5, 0.6),
    ];
    let c = comebacks(&rule, &Gauge::life_bar(), &life, &n);
    assert!(near(&c.comebacks, &[12.0]), "{c:?}");
    for gauge in [
        Gauge {
            can_fail: false,
            ..Gauge::life_bar()
        },
        Gauge {
            danger: None,
            ..Gauge::life_bar()
        },
        Gauge {
            lives: true,
            ..Gauge::life_bar()
        },
    ] {
        let c = comebacks(&rule, &gauge, &life, &n);
        assert!(
            c.comebacks.is_empty() && c.near_fails.is_empty(),
            "{gauge:?}"
        );
    }
}

/// [`Watch`] fed `life` a value at a time, then finished: what it said
/// at each call, and what it found.
fn watched(rule: &Comeback, gauge: &Gauge, life: &[(f64, f64)], notes: &[f64]) -> Comebacks {
    let mut w = Watch::new(rule, gauge, notes);
    let mut said = Vec::new();
    for &(t, l) in life {
        let new = w.life(t, l).to_vec();
        // Said by the call that reaches it, never before its time.
        assert!(new.iter().all(|&c| c <= t + 1e-9), "{new:?} at {t}");
        said.extend(new);
    }
    said.extend(w.finish().to_vec());
    assert_eq!(said, w.found().comebacks);
    w.found().clone()
}

fn same(a: &Comebacks, b: &Comebacks) -> bool {
    near(&a.near_fails, &b.near_fails) && near(&a.comebacks, &b.comebacks) && a.running == b.running
}

/// The maintainer, 2026-12-17: life falling below 10% at any point is a
/// near fail at once, for however short a time, in a break too; the climb
/// after it may take as long as it takes. At 10% it is none; a play that
/// starts below it has not fallen there.
#[test]
fn a_fall_below_ten_percent_is_a_near_fail_at_once() {
    let rule = Rules::default().comeback;
    let gauge = Gauge::life_bar();
    let n: Vec<f64> = (0..=400).map(|i| f64::from(i) * 0.5).collect();
    // Below it for 0.2 s, then two minutes of climbing.
    let life = [(0.0, 0.5), (10.0, 0.08), (10.2, 0.25), (130.0, 0.55)];
    let c = comebacks(&rule, &gauge, &life, &n);
    assert!(near(&c.near_fails, &[10.0]), "{c:?}");
    assert!(near(&c.comebacks, &[138.0]), "{c:?}");
    for life in [
        [(0.0, 0.5), (10.0, 0.1), (10.2, 0.6)],
        [(0.0, 0.05), (1.0, 0.3), (10.2, 0.6)],
    ] {
        let c = comebacks(&rule, &gauge, &life, &n);
        assert!(c.near_fails.is_empty(), "{life:?}: {c:?}");
    }
    // In a break (no notes from 20 to 40): counted, the recovery's 8 s
    // only once notes come again. Watched as it goes, the same.
    let n: Vec<f64> = n
        .into_iter()
        .filter(|t| !(20.1..39.9).contains(t))
        .collect();
    let life = [(0.0, 0.6), (25.0, 0.05), (26.0, 0.6)];
    let c = comebacks(&rule, &gauge, &life, &n);
    assert!(near(&c.near_fails, &[25.0]), "{c:?}");
    assert!(near(&c.comebacks, &[48.0]), "{c:?}");
    let mut w = Watch::new(&rule, &gauge, &n);
    for (t, l) in life {
        w.life(t, l);
    }
    w.finish();
    assert!(near(&w.found().near_fails, &c.near_fails) && near(&w.found().comebacks, &c.comebacks));
}

/// Round S3a: the comeback worked out as the play goes ([`Watch`]) is
/// [`comebacks`] over the whole play, on the rule's own cases and on
/// plays made up from a seed: gauges wandering about the danger line and
/// the recovery's, notes with breaks, the life given a frame at a time
/// or only where it changes.
#[test]
fn the_comeback_as_the_play_goes_is_the_whole_play_s() {
    let rule = Comeback::default();
    let gauge = Gauge::life_bar();
    let n = notes(0.0, 120.0);
    let mut breaks = notes(0.0, 22.0);
    breaks.extend(notes(30.0, 120.0));
    // Each case: the life given, and the notes.
    type Case = (Vec<(f64, f64)>, Vec<f64>);
    let cases: Vec<Case> = vec![
        (
            vec![
                (0.0, 0.6),
                (10.0, 0.15),
                (11.5, 0.3),
                (13.0, 0.1),
                (14.5, 0.25),
                (16.0, 0.18),
                (18.0, 0.4),
                (20.0, 0.55),
                (25.0, 0.45),
                (27.0, 0.6),
            ],
            n.clone(),
        ),
        (vec![(0.0, 0.6), (20.0, 0.1), (33.0, 0.7)], breaks),
        (
            vec![(0.0, 0.1), (4.0, 0.6), (12.0, 0.1), (12.5, 0.6)],
            n.clone(),
        ),
        (vec![(5.0, 0.1), (9.5, 0.7)], n.clone()),
    ];
    for (life, notes) in &cases {
        let whole = comebacks(&rule, &gauge, life, notes);
        assert!(!whole.comebacks.is_empty(), "{life:?}");
        assert!(
            same(&watched(&rule, &gauge, life, notes), &whole),
            "{life:?}"
        );
    }
    // Made-up plays (a fixed generator: the same plays every run).
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut found = 0;
    for _ in 0..300 {
        let mut notes = Vec::new();
        let mut t = next() * 3.0;
        while t < 150.0 {
            notes.push(t);
            t += if next() < 0.03 {
                2.0 + next() * 6.0
            } else {
                0.05 + next() * 0.6
            };
        }
        // A frame's life: a walk, now and then pushed down hard.
        let mut life = Vec::new();
        let mut l = 0.5;
        let mut t = 0.0;
        while t < 155.0 {
            let drop = if next() < 0.004 { -0.3 } else { 0.0 };
            l = (l + (next() - 0.47) * 0.02 + drop).clamp(0.0, 1.0);
            life.push((t, l));
            t += 1.0 / 60.0;
        }
        for frames in [true, false] {
            let given: Vec<(f64, f64)> = if frames {
                life.clone()
            } else {
                // Only where it changes by a step (a gauge's judgments).
                let mut out: Vec<(f64, f64)> = Vec::new();
                for &(t, l) in &life {
                    let l = (l * 50.0).round() / 50.0;
                    if out.last().is_none_or(|&(_, o)| o != l) {
                        out.push((t, l));
                    }
                }
                out
            };
            let whole = comebacks(&rule, &gauge, &given, &notes);
            found += whole.comebacks.len();
            let live = watched(&rule, &gauge, &given, &notes);
            assert!(same(&live, &whole), "{live:?}\n{whole:?}");
        }
    }
    // The made-up plays come to comebacks, not only to none.
    assert!(found > 20, "{found}");
    // Off where the gauge cannot have one.
    let life = &cases[0].0;
    for g in [
        Gauge {
            can_fail: false,
            ..Gauge::life_bar()
        },
        Gauge {
            lives: true,
            ..Gauge::life_bar()
        },
    ] {
        let mut w = Watch::new(&rule, &g, &n);
        assert!(!w.on());
        assert!(life.iter().all(|&(t, l)| w.life(t, l).is_empty()));
    }
}

#[test]
fn a_new_line_falls_back_or_is_not_said() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[m(20.0, "remark_strong"), m(40.0, "remark_rough")],
    );
    assert_eq!(r.trace[0].line.as_deref(), Some("gameplay comment hot"));
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::NoLine { .. },
            ..
        })
    ));
}

#[test]
fn the_results_are_a_queue() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Results,
        &[m(0.0, "new_record"), m(0.0, "grade"), m(0.0, "cheer")],
    );
    let starts: Vec<f64> = (0..3).map(|i| said_at(&r, i).unwrap()).collect();
    assert_eq!(starts, vec![0.0, 1.2, 2.2]);
}

#[test]
fn the_comment_cuts_the_intro() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Select,
        &[m(0.4, "intro"), m(1.0, "comment_general")],
    );
    assert_eq!(r.trace[0].fate, Fate::SaidThenCut);
    assert_eq!(r.trace[1].fate, Fate::Said);
}

#[test]
fn every_entry_has_words_and_a_run_is_the_same_twice() {
    let moments = [
        m(60.0, "milestone"),
        about(60.4, "combo_broken", 1),
        about(60.4, "mistake", 1),
        m(61.0, "life_lost"),
        m(61.0, "comment_hot"),
        m(61.0, "remark_rough"),
    ];
    let a = run(&Rules::default(), &pack(true), Place::Play, &moments);
    let b = run(&Rules::default(), &pack(true), Place::Play, &moments);
    assert_eq!(a, b);
    assert!(a.trace.iter().all(|e| !e.words.is_empty()));
}

#[test]
fn a_cut_is_a_fade_and_the_next_line_starts_as_the_rules_say() {
    let mut rules = Rules::default();
    rules.cut.fade = 0.12;
    rules.cut.shape = Shape::EqualPower;
    rules.cut.next_after = 0.15;
    let r = run(
        &rules,
        &pack(false),
        Place::Play,
        &[m(60.0, "milestone"), about(60.5, "combo_broken", 1)],
    );
    assert!(r.commands.iter().any(|c| matches!(
        c,
        Command::Fade { at, seconds, shape: Shape::EqualPower, .. } if *at == 60.5 && *seconds == 0.12
    )));
    assert_eq!(said_at(&r, 1), Some(60.65));
    // Never a fade under the least, whatever the rules say.
    rules.cut.fade = 0.0;
    let r = run(
        &rules,
        &pack(false),
        Place::Play,
        &[m(60.0, "milestone"), about(60.5, "combo_broken", 1)],
    );
    assert!(r.commands.iter().all(|c| match c {
        Command::Fade { seconds, .. } => *seconds >= MIN_FADE,
        _ => true,
    }));
}

#[test]
fn a_quit_fades_the_line_and_drops_what_waits() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            m(30.0, "comment_good"),
            m(30.5, "milestone"),
            m(30.8, "stop"),
        ],
    );
    assert_eq!(r.trace[0].fate, Fate::SaidThenCut);
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::Stopped { by: 2 },
            ..
        })
    ));
    assert!(
        r.commands
            .iter()
            .any(|c| matches!(c, Command::Fade { at, .. } if *at == 30.8))
    );
}

#[test]
fn calibration_speaks_nothing_and_a_replay_reads_no_earlier_plays() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Calibration,
        &[m(20.0, "milestone")],
    );
    assert_eq!(r.trace[0].fate, Fate::Dropped);
    let mut p = pack(false);
    p.lines.push(line("evaluation first clear", 1.5, 1.0));
    let r = run(
        &Rules::default(),
        &p,
        Place::Results,
        &[m(0.0, "first_clear")],
    );
    assert_eq!(r.trace[0].fate, Fate::Said);
    let rules = Rules::default();
    assert!(!rules.told_in(rules.kind("first_clear").unwrap(), Place::Replay));
}

/// One voice from a play into its results (round AV4): the play's end
/// line still being said as the results' grade lands; the results' line
/// told there, waiting for it under the draft's table (an outcome line
/// behind an outcome line), never over it. Without the move it is not
/// told at all in a play.
#[test]
fn a_moment_moves_the_voice_on_to_the_results() {
    let moments = [
        m(10.0, "cleared"),
        Moment {
            line: Some("evaluation aaa".into()),
            place: Some(Place::Results),
            ..m(11.0, "grade")
        },
    ];
    let r = run(&Rules::default(), &pack(false), Place::Play, &moments);
    assert_eq!(r.place, Place::Play);
    assert_eq!(r.trace[0].fate, Fate::Said);
    assert_eq!(r.trace[1].fate, Fate::WaitedThenSaid);
    assert_eq!(said_at(&r, 1), Some(11.4));
    assert_eq!(
        (r.trace[0].place, r.trace[1].place),
        (None, Some(Place::Results))
    );
    let stayed = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[m(10.0, "cleared"), m(11.0, "grade")],
    );
    assert_eq!(stayed.trace[1].fate, Fate::Dropped);
    assert!(
        stayed.trace[1].words[0].contains("not told in a play"),
        "{:?}",
        stayed.trace[1].words
    );
}

/// The results opening at 31.0 while the play's end line is said:
/// cleared at 30.0 (voiced 1.4 s), or a long one (4.4 s, a StepMania
/// pack's sized to its theme's transition) where `long`.
fn end_into_results(rules: &Rules, long: bool, results: &[Moment]) -> Run {
    let mut p = pack(false);
    p.lines.push(line("evaluation first clear", 1.5, 1.0));
    if long {
        let l = p
            .lines
            .iter_mut()
            .find(|l| l.id == "gameplay cleared")
            .unwrap();
        l.takes[0].length = 5.0;
        l.takes[0].voiced = 4.4;
    }
    let mut moments = vec![m(30.0, "cleared")];
    moments.extend(results.iter().cloned());
    moments[1].place = Some(Place::Results);
    run(rules, &p, Place::Play, &moments)
}

/// D2 and O17: never over the end line; past the bound (3 s) the
/// recommendation cuts it, the alternatives wait or drop.
#[test]
fn the_results_line_never_speaks_over_the_end_line() {
    let grade = Moment {
        line: Some("evaluation aaa".into()),
        ..m(31.0, "grade")
    };
    // Within the bound (0.4 s left): it waits, under every answer.
    for e in [EndLine::Queue, EndLine::Cut, EndLine::Drop] {
        let mut rules = Rules::default();
        rules.choices.end_line = e;
        let r = end_into_results(&rules, false, std::slice::from_ref(&grade));
        assert_eq!(r.trace[1].fate, Fate::WaitedThenSaid, "{e:?}");
        assert_eq!(said_at(&r, 1), Some(31.4));
    }
    // Past it (3.4 s left).
    let mut rules = Rules::default();
    let r = end_into_results(&rules, true, std::slice::from_ref(&grade));
    assert_eq!(
        (r.trace[0].fate, r.trace[1].fate),
        (Fate::SaidThenCut, Fate::Said)
    );
    assert_eq!(said_at(&r, 1), Some(31.0));
    rules.choices.end_line = EndLine::Queue;
    let r = end_into_results(&rules, true, std::slice::from_ref(&grade));
    assert_eq!(said_at(&r, 1), Some(34.4));
    rules.choices.end_line = EndLine::Drop;
    let r = end_into_results(&rules, true, std::slice::from_ref(&grade));
    assert_eq!(
        (r.trace[0].fate, r.trace[1].fate),
        (Fate::Said, Fate::Dropped)
    );
    // Never between two of the play's own end lines.
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[m(30.0, "life_lost"), m(30.1, "cleared")],
    );
    assert_ne!(r.trace[0].fate, Fate::SaidThenCut);
}

/// D3: a skip fades the end line and drops what waits; O18 says what the
/// landing raises then.
#[test]
fn a_skip_ends_the_lines_and_the_landing_says_as_o18_says() {
    let at = |kind: &str, line: Option<&str>| Moment {
        line: line.map(String::from),
        ..m(31.5, kind)
    };
    let landing = [
        at("skip", None),
        at("first_clear", None),
        at("grade", Some("evaluation aaa")),
        at("cheer", None),
    ];
    let fates = |a: AfterSkip| {
        let mut rules = Rules::default();
        rules.choices.after_skip = a;
        let r = end_into_results(&rules, true, &landing);
        assert_eq!(r.trace[0].fate, Fate::SaidThenCut, "{a:?}");
        r.trace[2..].iter().map(|e| e.fate).collect::<Vec<_>>()
    };
    use Fate::*;
    assert_eq!(fates(AfterSkip::First), [Said, Dropped, Dropped]);
    assert_eq!(
        fates(AfterSkip::All),
        [Said, WaitedThenSaid, WaitedThenSaid]
    );
    assert_eq!(fates(AfterSkip::Nothing), [Dropped, Dropped, Dropped]);
}

/// D4: Settings over the results: the line fades, what waits goes, and
/// nothing later is said there.
#[test]
fn settings_over_the_results_silence_them() {
    let mut p = pack(false);
    p.lines.push(line("evaluation first clear", 1.5, 1.0));
    let mv = |mut x: Moment| {
        x.place = Some(Place::Results);
        x
    };
    let r = run(
        &Rules::default(),
        &p,
        Place::Results,
        &[
            m(5.0, "first_clear"),
            Moment {
                line: Some("evaluation aaa".into()),
                ..m(5.0, "grade")
            },
            mv(m(5.5, "covered")),
            m(7.5, "cheer"),
        ],
    );
    let f: Vec<_> = r.trace.iter().map(|e| e.fate).collect();
    assert_eq!(
        f,
        [Fate::SaidThenCut, Fate::Dropped, Fate::Noted, Fate::Dropped]
    );
}

/// O19 (proposed): at most two results lines of one landing, the cheer
/// apart; none (the default, today's): the whole queue.
#[test]
fn a_landing_says_at_most_two_lines_and_the_cheer() {
    let mut p = pack(false);
    p.lines.push(line("evaluation first clear", 1.5, 1.0));
    let landing = [
        m(5.0, "first_clear"),
        m(5.0, "new_record"),
        Moment {
            line: Some("evaluation aaa".into()),
            ..m(5.0, "grade")
        },
        m(5.0, "cheer"),
    ];
    let mut rules = Rules::default();
    rules.choices.results_at_most = Some(2);
    let r = run(&rules, &p, Place::Results, &landing);
    let f: Vec<_> = r.trace.iter().map(|e| e.fate).collect();
    use Fate::*;
    assert_eq!(f, [Said, WaitedThenSaid, Dropped, WaitedThenSaid]);
    let r = run(&Rules::default(), &p, Place::Results, &landing);
    assert!(r.trace.iter().all(|e| e.fate != Dropped));
}

#[test]
fn every_branch_names_a_kind_and_a_phase_of_its_play() {
    let rules = Rules::default();
    for play in plays() {
        for b in &play.branches {
            assert!(rules.kind(&b.kind).is_some(), "{}: {}", play.title, b.kind);
            for p in &b.phases {
                assert!(
                    play.phases.iter().any(|x| &x.id == p),
                    "{}: {p}",
                    play.title
                );
            }
        }
        for e in &play.edges {
            for p in [&e.from, &e.to] {
                assert!(
                    play.phases.iter().any(|x| &x.id == p),
                    "{}: {p}",
                    play.title
                );
            }
        }
    }
}

/// The lamp's line's fallbacks (decided 2026-12-16): the lamp's line of
/// the full combo below a flag, then StepMania's play lines for the full
/// combo's kind, then its results folder, then cleared; a Break Flag
/// straight to cleared.
#[test]
fn a_lamp_line_falls_back_to_the_play_s_full_combo_then_the_results_then_cleared() {
    let lamp = |at: f64, l: &str| Moment {
        line: Some(format!("gameplay lamp {l}")),
        ..m(at, "end_lamp")
    };
    let said = |p: &Pack, l: &str| {
        run(&Rules::default(), p, Place::Play, &[lamp(5.0, l)]).trace[0]
            .line
            .clone()
    };
    // The test pack has cleared alone of these.
    let mut p = pack(false);
    assert_eq!(
        said(&p, "glorious flag").as_deref(),
        Some("gameplay cleared")
    );
    assert_eq!(said(&p, "break flag").as_deref(), Some("gameplay cleared"));
    // StepMania's results folder before cleared.
    p.lines.push(line("evaluation full combo w2", 2.0, 1.4));
    assert_eq!(
        said(&p, "glorious flag").as_deref(),
        Some("evaluation full combo w2")
    );
    // The play's own full combo lines before the results' folder.
    p.lines.push(line("gameplay full combo", 2.0, 1.4));
    assert_eq!(
        said(&p, "glorious flag").as_deref(),
        Some("gameplay full combo")
    );
    p.lines.push(line("gameplay full combo w2", 2.0, 1.4));
    assert_eq!(
        said(&p, "glorious flag").as_deref(),
        Some("gameplay full combo w2")
    );
    // The full combo below the flag before them all.
    p.lines
        .push(line("gameplay lamp glorious full combo", 2.0, 1.4));
    assert_eq!(
        said(&p, "glorious flag").as_deref(),
        Some("gameplay lamp glorious full combo")
    );
    // A Break Flag is no full combo: cleared, whatever full combo lines.
    assert_eq!(said(&p, "break flag").as_deref(), Some("gameplay cleared"));
    let r = run(
        &Rules::default(),
        &p,
        Place::Play,
        &[lamp(5.0, "break flag")],
    );
    assert!(matches!(
        &r.trace[0].steps[0],
        Step::FellBack { wanted, said }
            if wanted == "gameplay lamp break flag" && said == "gameplay cleared"
    ));
}

/// The maintainer's decisions of 2026-12-15 are the defaults: O17 cut
/// past 3 s, O18 the first line, O19 no cap.
#[test]
fn the_results_decisions_are_the_defaults() {
    let c = Rules::default().choices;
    assert_eq!(c.end_line, EndLine::Cut);
    assert_eq!(c.end_line_bound, 3.0);
    assert_eq!(c.after_skip, AfterSkip::First);
    assert_eq!(c.results_at_most, None);
}

/// The lamp's line at the play's end is an end line: a results line
/// waits behind it within O17's bound and cuts it past it, with any end
/// line waiting behind it (cleared after it, round AV8's way: since
/// 2026-12-16 the lamp's line stands alone, but the director takes what
/// it is told).
#[test]
fn the_lamps_line_at_the_end_is_an_end_line() {
    let mut p = pack(false);
    p.lines.push(line("gameplay lamp great flag", 2.0, 1.5));
    let end = |at: f64| {
        [
            Moment {
                line: Some("gameplay lamp great flag".into()),
                ..m(at, "end_lamp")
            },
            m(at, "cleared"),
        ]
    };
    let grade = |at: f64| Moment {
        line: Some("evaluation aaa".into()),
        place: Some(Place::Results),
        ..m(at, "grade")
    };
    // The grade lands at 32.0 with 0.9 s of the end left (cleared's
    // voice until 32.9): it waits.
    let mut moments = end(30.0).to_vec();
    moments.push(grade(32.0));
    let r = run(&Rules::default(), &p, Place::Play, &moments);
    use Fate::*;
    assert_eq!(
        fates(&r),
        [
            ("end_lamp".into(), Said),
            ("cleared".into(), WaitedThenSaid),
            ("grade".into(), WaitedThenSaid),
        ]
    );
    assert_eq!(said_at(&r, 1), Some(31.5));
    assert_eq!(said_at(&r, 2), Some(32.9));
    // At 30.1, 2.8 s of the lamp's and cleared's voices left: within the
    // bound, it waits.
    let mut moments = end(30.0).to_vec();
    moments.push(grade(30.1));
    let r = run(&Rules::default(), &p, Place::Play, &moments);
    assert_eq!(r.trace[2].fate, WaitedThenSaid);
    // With a longer lamp line (3.0 s voiced: 4.3 s of the end left, past
    // the bound of 3 s): the grade's line cuts the lamp's, and cleared,
    // waiting behind it, goes too.
    let l = p
        .lines
        .iter_mut()
        .find(|l| l.id == "gameplay lamp great flag")
        .unwrap();
    l.takes[0].length = 3.5;
    l.takes[0].voiced = 3.0;
    let r = run(&Rules::default(), &p, Place::Play, &moments);
    assert_eq!(
        fates(&r),
        [
            ("end_lamp".into(), SaidThenCut),
            ("cleared".into(), Dropped),
            ("grade".into(), Said),
        ]
    );
    assert_eq!(said_at(&r, 2), Some(30.1));
}

/// A battle stage's results (decided 2026-12-16) are told in the stage's
/// place, as results: never over the play's end line (D2), a queue among
/// themselves, and after a skip only the first raised at its instant
/// (O18); the place falls back to today's outcome lines.
#[test]
fn a_stage_s_results_are_told_in_the_stage_as_results() {
    let mut p = pack(false);
    p.lines.push(line("battle stage not won", 1.8, 1.2));
    p.lines.push(line("battle standings up", 1.5, 1.0));
    let grade = |at: f64| Moment {
        line: Some("evaluation aaa".into()),
        ..m(at, "stage_grade")
    };
    // The end's cleared at 30 (voiced to 31.4); the grade lands at 31.0,
    // the place at 31.3, the rows at 32.35.
    let moments = [
        m(30.0, "cleared"),
        grade(31.0),
        m(31.3, "stage_second"),
        m(32.35, "standings_up"),
    ];
    let r = run(&Rules::default(), &p, Place::Stage, &moments);
    use Fate::*;
    assert_eq!(
        fates(&r),
        [
            ("cleared".into(), Said),
            ("stage_grade".into(), WaitedThenSaid),
            ("stage_second".into(), WaitedThenSaid),
            ("standings_up".into(), WaitedThenSaid),
        ]
    );
    assert_eq!(said_at(&r, 1), Some(31.4));
    assert_eq!(said_at(&r, 2), Some(32.4));
    assert_eq!(r.trace[2].line.as_deref(), Some("battle stage not won"));
    // Not told on a play's results, nor in a watched stage.
    let r = run(
        &Rules::default(),
        &p,
        Place::Watched,
        &[m(1.0, "stage_second")],
    );
    assert_eq!(r.trace[0].fate, Dropped);
    // A press that skipped the reveal: the stage's lines raised at its
    // instant, the first alone.
    let skipped = [
        m(30.0, "cleared"),
        m(30.5, "skip"),
        grade(30.5),
        m(30.5, "stage_second"),
        m(30.5, "standings_up"),
    ];
    let r = run(&Rules::default(), &p, Place::Stage, &skipped);
    assert_eq!(
        fates(&r),
        [
            ("cleared".into(), SaidThenCut),
            ("skip".into(), Noted),
            ("stage_grade".into(), Said),
            ("stage_second".into(), Dropped),
            ("standings_up".into(), Dropped),
        ]
    );
}

/// A battle stage's mark, in place of cleared (decided 2026-12-16), is an
/// end line of the stage, falling back to cleared.
#[test]
fn a_mark_is_an_end_line_of_the_stage_falling_back_to_cleared() {
    let mark = Moment {
        line: Some("battle mark every shock dodged".into()),
        ..m(30.0, "end_mark")
    };
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Stage,
        std::slice::from_ref(&mark),
    );
    assert_eq!(r.trace[0].line.as_deref(), Some("gameplay cleared"));
    assert_eq!(r.trace[0].fate, Fate::Said);
    // Not in a play of one's own, nor in a watched stage.
    for place in [Place::Play, Place::Watched] {
        let r = run(
            &Rules::default(),
            &pack(false),
            place,
            std::slice::from_ref(&mark),
        );
        assert_eq!(r.trace[0].fate, Fate::Dropped, "{place:?}");
    }
}

/// A mark is dropped where cleared, whose place it takes, is: after a
/// line that settled the stage for the player (the last one standing),
/// and where a step's line falls due while it would speak; so is its
/// fallback, cleared, in a pack without the mark's line.
#[test]
fn a_mark_is_dropped_where_cleared_would_be() {
    let mut p = pack(false);
    p.lines.push(line("battle last one standing", 2.0, 1.4));
    p.lines.push(line("battle mark knockout", 1.8, 1.2));
    p.fallbacks.insert(
        "battle mark knockout".into(),
        vec!["gameplay cleared".into()],
    );
    let mark = Moment {
        line: Some("battle mark knockout".into()),
        ..m(30.0, "end_mark")
    };
    let settled = |end: &Moment| vec![m(20.0, "last_one_standing"), end.clone()];
    let due = |end: &Moment| {
        vec![
            Moment {
                until: Some(30.5),
                ..m(29.0, "step_due")
            },
            end.clone(),
        ]
    };
    for (what, p) in [
        ("its line", p.clone()),
        ("cleared in its place", {
            let mut q = p.clone();
            q.lines.retain(|l| l.id != "battle mark knockout");
            q
        }),
    ] {
        for end in [m(30.0, "cleared"), mark.clone()] {
            let r = run(&Rules::default(), &p, Place::Stage, &settled(&end));
            assert_eq!(r.trace[0].fate, Fate::Said, "{what}");
            assert!(
                matches!(
                    r.trace[1].steps.last(),
                    Some(Step::Dropped {
                        reason: Reason::OutcomeTold { .. },
                        ..
                    })
                ),
                "{what}, {}: {:?}",
                end.kind,
                r.trace[1]
            );
            let r = run(&Rules::default(), &p, Place::Stage, &due(&end));
            assert!(
                matches!(
                    r.trace[1].steps.last(),
                    Some(Step::Dropped {
                        reason: Reason::DueOver { .. },
                        ..
                    })
                ),
                "{what}, {}: {:?}",
                end.kind,
                r.trace[1]
            );
        }
    }
    // Neither: said.
    let r = run(
        &Rules::default(),
        &p,
        Place::Stage,
        std::slice::from_ref(&mark),
    );
    assert_eq!(r.trace[0].line.as_deref(), Some("battle mark knockout"));
    assert_eq!(r.trace[0].fate, Fate::Said);
}

/// A stage of two won during the play by the player's knockout (review
/// 8's follow-up, proposed): the knockout mark's line in place of last
/// one standing, falling back on it, then on stage won, never on the
/// mark's own fallback (cleared); it settles the stage as last one
/// standing does, so the play's end says nothing more for it.
#[test]
fn a_knockout_in_a_stage_of_two_is_said_in_place_of_last_one_standing() {
    let mut p = pack(false);
    for (id, length) in [
        ("battle mark knockout", 1.8),
        ("battle last one standing", 2.0),
        ("battle stage won", 1.6),
    ] {
        p.lines.push(line(id, length, length - 0.6));
    }
    p.fallbacks.insert(
        "battle mark knockout".into(),
        vec!["gameplay cleared".into()],
    );
    p.fallbacks.insert(
        "battle last one standing".into(),
        vec!["battle stage won".into()],
    );
    let moments = [
        m(20.0, "knockout_standing"),
        Moment {
            line: Some("battle mark knockout".into()),
            ..m(30.0, "end_mark")
        },
        m(30.0, "cleared"),
    ];
    let without = |lacking: &[&str]| {
        let mut q = p.clone();
        q.lines.retain(|l| !lacking.contains(&l.id.as_str()));
        q
    };
    for (lacking, said) in [
        (&[][..], Some("battle mark knockout")),
        (
            &["battle mark knockout"][..],
            Some("battle last one standing"),
        ),
        (
            &["battle mark knockout", "battle last one standing"][..],
            Some("battle stage won"),
        ),
    ] {
        let r = run(&Rules::default(), &without(lacking), Place::Stage, &moments);
        assert_eq!(r.trace[0].line.as_deref(), said, "{lacking:?}");
        assert_eq!(r.trace[0].fate, Fate::Said, "{lacking:?}");
        for end in &r.trace[1..] {
            assert!(
                matches!(
                    end.steps.last(),
                    Some(Step::Dropped {
                        reason: Reason::OutcomeTold { .. },
                        ..
                    })
                ),
                "{lacking:?}: {end:?}"
            );
        }
    }
    // None of the three: nothing said for it (never cleared in its
    // place), nothing settled, and the play's end says its mark.
    let r = run(
        &Rules::default(),
        &without(&[
            "battle mark knockout",
            "battle last one standing",
            "battle stage won",
        ]),
        Place::Stage,
        &moments[..2],
    );
    assert_eq!(r.trace[0].fate, Fate::Dropped);
    assert!(
        matches!(r.trace[0].steps.last(), Some(Step::Dropped { reason: Reason::NoLine { tried }, .. })
            if tried == &["battle mark knockout", "battle last one standing", "battle stage won"]),
        "{:?}",
        r.trace[0]
    );
    assert_eq!(r.trace[1].line.as_deref(), Some("gameplay cleared"));
    assert_eq!(r.trace[1].fate, Fate::Said);
}

/// What the play's end still says once a line has settled the stage (the
/// last one standing; the knockout of two in its place), decided by the
/// line it comes to and not by the moment that asked: a lamp above a plain
/// Clear is told; a plain Clear, Absolute Dito (cleared is its line) and a
/// mark are not; nor is a lamp whose line the pack lacks and which comes
/// down to cleared (a clear is never heard after a win). The same where
/// the end's line waited behind the settling one. Settled by nothing, each
/// is said.
#[test]
fn after_a_win_a_lamp_is_told_and_cleared_never() {
    const FULL_COMBO: &str = "gameplay lamp full combo";
    const BREAK_FLAG: &str = "gameplay lamp break flag";
    const DODGED: &str = "battle mark every shock dodged";
    let mut p = pack(false);
    for id in [
        FULL_COMBO,
        BREAK_FLAG,
        DODGED,
        "battle mark knockout",
        "battle last one standing",
    ] {
        p.lines.retain(|l| l.id != id);
        p.lines.push(line(id, 1.6, 1.0));
    }
    p.lines.retain(|l| !l.id.contains("full combo w"));
    p.fallbacks.insert(
        FULL_COMBO.into(),
        vec!["gameplay full combo w3".into(), "gameplay cleared".into()],
    );
    let bare = {
        let mut q = p.clone();
        let lacks = [FULL_COMBO, BREAK_FLAG, DODGED];
        q.lines.retain(|l| !lacks.contains(&l.id.as_str()));
        q
    };
    let end = |kind: &str, line: Option<&str>| Moment {
        line: line.map(str::to_string),
        ..m(30.0, kind)
    };
    let cleared = "gameplay cleared";
    for (pack, moment, comes_to, after_a_win) in [
        (&p, end("end_lamp", Some(FULL_COMBO)), FULL_COMBO, true),
        (&p, end("end_lamp", Some(BREAK_FLAG)), BREAK_FLAG, true),
        // A plain Clear, and Absolute Dito.
        (&p, end("cleared", None), cleared, false),
        (&p, end("end_mark", Some(DODGED)), DODGED, false),
        // A pack without the lamp's line, the mark's.
        (&bare, end("end_lamp", Some(FULL_COMBO)), cleared, false),
        (&bare, end("end_lamp", Some(BREAK_FLAG)), cleared, false),
        (&bare, end("end_mark", Some(DODGED)), cleared, false),
    ] {
        let rules = Rules::default();
        let alone = run(&rules, pack, Place::Stage, std::slice::from_ref(&moment));
        assert_eq!(alone.trace[0].line.as_deref(), Some(comes_to));
        assert_eq!(alone.trace[0].fate, Fate::Said, "{comes_to}");
        for settles in ["last_one_standing", "knockout_standing"] {
            // Long before the end; and at the end's own second, behind an
            // attack's line, the settling one waiting too.
            let long = vec![m(20.0, settles), moment.clone()];
            let close = vec![m(28.8, "attack_incoming"), m(29.4, settles), moment.clone()];
            for moments in [long, close] {
                let r = run(&rules, pack, Place::Stage, &moments);
                let n = moments.len();
                let what = format!("{settles}, {comes_to}, of {n}: {:?}", r.trace);
                let said = |e: &Entry| matches!(e.fate, Fate::Said | Fate::WaitedThenSaid);
                assert!(said(&r.trace[n - 2]), "{what}");
                assert_eq!(said(&r.trace[n - 1]), after_a_win, "{what}");
                if !after_a_win {
                    assert!(
                        matches!(
                            r.trace[n - 1].steps.last(),
                            Some(Step::Dropped {
                                reason: Reason::OutcomeTold { .. },
                                ..
                            })
                        ),
                        "{what}"
                    );
                }
            }
        }
    }
}

/// The stage's outcome is told once (review 9): decided within a line's
/// length of the play's end while another line speaks, the knockout of
/// two waits, and the play's own outcome (its mark, cleared) is raised
/// while nothing has settled the stage yet and waits behind it. Once the
/// knockout's line starts, those waiting are dropped as one placed after
/// it would be: "Knockout!" is not said a second time as the end's mark.
#[test]
fn an_outcome_waiting_as_the_stage_is_settled_is_not_said_after_it() {
    let mut p = pack(false);
    for (id, length) in [
        ("battle mark knockout", 1.8),
        ("battle last one standing", 2.0),
    ] {
        p.lines.push(line(id, length, length - 0.6));
    }
    p.fallbacks.insert(
        "battle mark knockout".into(),
        vec!["gameplay cleared".into()],
    );
    let mark = Moment {
        line: Some("battle mark knockout".into()),
        ..m(29.2, "end_mark")
    };
    for settles in ["knockout_standing", "last_one_standing"] {
        for end in [mark.clone(), m(29.2, "cleared")] {
            let moments = [m(28.0, "attack_incoming"), m(28.6, settles), end.clone()];
            let r = run(&Rules::default(), &p, Place::Stage, &moments);
            let what = format!("{settles}, {}: {:?}", end.kind, r.trace);
            assert_eq!(r.trace[0].fate, Fate::Said, "{what}");
            // It waited behind the attack's line, and the end's behind it.
            assert_eq!(r.trace[1].fate, Fate::WaitedThenSaid, "{what}");
            assert!(
                r.trace[2]
                    .steps
                    .iter()
                    .any(|s| matches!(s, Step::Waited { .. })),
                "{what}"
            );
            assert!(
                matches!(
                    r.trace[2].steps.last(),
                    Some(Step::Dropped {
                        reason: Reason::OutcomeTold { .. },
                        ..
                    })
                ),
                "{what}"
            );
            let said = |id: &str| {
                r.trace
                    .iter()
                    .filter(|e| {
                        e.line.as_deref() == Some(id)
                            && matches!(e.fate, Fate::Said | Fate::WaitedThenSaid)
                    })
                    .count()
            };
            assert!(said("battle mark knockout") <= 1, "{what}");
            assert_eq!(said("gameplay cleared"), 0, "{what}");
        }
    }
}

/// The other way round (an online stage of two decided after the end
/// moment of the winner's play): the play's end has said "Knockout!" as
/// its mark, so the win by that knockout, whose line it is, is dropped,
/// as the mark's line speaks and once it is over.
/// Another line of the play's end leaves the win's as it is.
#[test]
fn a_win_is_not_said_with_the_line_the_play_s_end_was_told_with() {
    const KNOCKOUT: &str = "battle mark knockout";
    const DODGED: &str = "battle mark every shock dodged";
    const STANDING: &str = "battle last one standing";
    let mut p = pack(false);
    for id in [KNOCKOUT, DODGED, STANDING] {
        p.lines.push(line(id, 1.8, 1.2));
    }
    let mark = |line: &str| Moment {
        line: Some(line.into()),
        ..m(30.0, "end_mark")
    };
    for (end, win, says) in [
        (mark(KNOCKOUT), "knockout_standing", None),
        (mark(KNOCKOUT), "last_one_standing", Some(STANDING)),
        (mark(DODGED), "knockout_standing", Some(KNOCKOUT)),
        (m(30.0, "cleared"), "knockout_standing", Some(KNOCKOUT)),
    ] {
        for at in [30.4, 40.0] {
            let moments = [end.clone(), m(at, win)];
            let r = run(&Rules::default(), &p, Place::Stage, &moments);
            let what = format!("{win} at {at}: {:?}", r.trace);
            assert_eq!(r.trace[0].fate, Fate::Said, "{what}");
            assert_eq!(line_said(&r.trace[1]), says, "{what}");
            assert_eq!(told_by_the_first(&r.trace[1]), says.is_none(), "{what}");
        }
    }
}

/// The line `e` was said with, if it was said.
fn line_said(e: &Entry) -> Option<&str> {
    let said = matches!(e.fate, Fate::Said | Fate::WaitedThenSaid);
    e.line.as_deref().filter(|_| said)
}

/// Whether `e` was dropped as the first entry had told the outcome.
fn told_by_the_first(e: &Entry) -> bool {
    matches!(
        e.steps.last(),
        Some(Step::Dropped {
            reason: Reason::OutcomeTold { by: Some(0) },
            ..
        })
    )
}

/// The same where the settling line is a play outcome kind's own, fallen
/// back on: out of the stage in a pack without `battle eliminated`, after
/// the play's end was told with `gameplay failed`. Told with another
/// line, the settling one is said; in a pack with a line for it, too.
#[test]
fn a_settling_line_fallen_back_on_the_play_s_own_is_not_said_after_it() {
    const FAILED: &str = "gameplay failed";
    const ELIMINATED: &str = "battle eliminated";
    let mut without = pack(false);
    without.lines.push(line(FAILED, 1.8, 1.2));
    without
        .fallbacks
        .insert(ELIMINATED.into(), vec![FAILED.into()]);
    let mut with = without.clone();
    with.lines.push(line(ELIMINATED, 1.8, 1.2));
    for (pack, end, says) in [
        (&without, "failed", None),
        (&without, "cleared", Some(FAILED)),
        (&with, "failed", Some(ELIMINATED)),
    ] {
        for at in [30.4, 40.0] {
            let moments = [m(30.0, end), m(at, "eliminated")];
            let r = run(&Rules::default(), pack, Place::Stage, &moments);
            let what = format!("{end}, then out at {at}: {:?}", r.trace);
            assert!(
                matches!(r.trace[0].fate, Fate::Said | Fate::SaidThenCut),
                "{what}"
            );
            assert_eq!(line_said(&r.trace[1]), says, "{what}");
            assert_eq!(told_by_the_first(&r.trace[1]), says.is_none(), "{what}");
        }
    }
}

/// A frame that raises nothing may skip [`Director::advance`] where
/// [`Director::changes_by`] says nothing comes due: stepping a busy
/// timeline a sixtieth of a second at a time, advance never changes
/// anything where it said so, and the run decides as the study's.
#[test]
fn changes_by_never_misses_what_advance_does() {
    let rules = Rules::default();
    let p = pack(false);
    let milestone = |at: f64, n: u32| Moment {
        line: Some(format!("gameplay {n} combo")),
        ..m(at, "milestone")
    };
    let moments = [
        m(10.0, "comment_hot"),
        m(10.5, "life_lost"),
        milestone(12.0, 100),
        m(13.0, "combo_broken"),
        milestone(14.0, 200),
        m(16.0, "comment_good"),
        m(20.0, "cleared"),
    ];
    let mut lines = PackLines::new(&p);
    let mut d = Director::new(&rules, Place::Play);
    let mut i = 0;
    for f in 0..(25 * 60) {
        let t = f64::from(f) / 60.0;
        let mut now = Vec::new();
        while i < moments.len() && moments[i].at <= t {
            now.push(Moment {
                at: t,
                ..moments[i].clone()
            });
            i += 1;
        }
        if now.is_empty() {
            let quiet = !d.changes_by(t);
            let changed = d.advance(t, &mut lines);
            assert!(!(quiet && changed), "at {t}");
        } else {
            d.frame(t, &now, &mut lines);
        }
    }
    let fates: Vec<Fate> = d.entries_from(0).map(|e| e.fate).collect();
    assert!(fates.contains(&Fate::WaitedThenSaid), "{fates:?}");
    assert!(fates.contains(&Fate::SaidThenCut), "{fates:?}");
}

/// A kept play's lines said again by its replay (plan `announcer-revamp`,
/// section 2.22): each started at its time with its take whatever the
/// rules would say now (a comment under a cooldown, a kind they no longer
/// know), a cut where the play cut it with its fade; the results' line
/// after the play's end line still waits for its voice (D2), as after
/// any line said.
#[test]
fn a_replay_says_the_stored_lines_and_the_results_wait_for_them() {
    let rules = Rules::default();
    let p = pack(false);
    let mut lines = PackLines::new(&p);
    let mut d = Director::new(&rules, Place::Play);
    let take = |length: f64, voiced: f64, take: usize| TakeInfo {
        take,
        file: Some(format!("take {take}")),
        length,
        voiced,
        sense: None,
    };
    let hot = d.replayed(
        10.0,
        &m(10.0, "comment_hot"),
        "gameplay comment hot",
        take(1.9, 1.2, 3),
        &lines,
    );
    // Another comment inside the remarks' cooldown: said, as the play said it.
    d.advance(12.0, &mut lines);
    let good = d.replayed(
        12.0,
        &m(12.0, "comment_good"),
        "gameplay comment good",
        take(1.9, 1.3, 0),
        &lines,
    );
    d.advance(12.5, &mut lines);
    d.replayed_cut(12.5, 0.06);
    let odd = d.replayed(
        12.5,
        &m(12.5, "a later kind"),
        "gameplay 100 combo",
        take(2.1, 1.5, 0),
        &lines,
    );
    let end = d.replayed(
        20.0,
        &m(20.0, "cleared"),
        "gameplay cleared",
        take(2.0, 1.4, 0),
        &lines,
    );
    let commands: Vec<Command> = d.commands().collect();
    let starts: Vec<(f64, usize)> = commands
        .iter()
        .filter_map(|c| match c {
            Command::Start { at, take, .. } => Some((*at, *take)),
            _ => None,
        })
        .collect();
    assert_eq!(starts, [(10.0, 3), (12.0, 0), (12.5, 0), (20.0, 0)]);
    assert!(commands.iter().any(|c| matches!(
        c,
        Command::Fade { at, seconds, entry, .. } if *at == 12.5 && *seconds == 0.06 && *entry == good
    )));
    assert_eq!(d.entry(hot).unwrap().fate, Fate::Said);
    assert_eq!(d.entry(good).unwrap().fate, Fate::SaidThenCut);
    assert!(d.entry(good).unwrap().steps.iter().any(|s| matches!(
        s,
        Step::Cut { rule: CutRule::Replayed, fade, .. } if *fade == 0.06
    )));
    assert_eq!(d.entry(odd).unwrap().fate, Fate::Said);
    assert_eq!(d.entry(odd).unwrap().class, None);
    // The results open as the end line speaks: their line waits for its
    // voice (D2), as after the play's own.
    let grade = Moment {
        line: Some("evaluation aaa".into()),
        place: Some(Place::Results),
        ..m(20.5, "grade")
    };
    d.frame(20.5, &[grade], &mut lines);
    d.flush(&mut lines);
    let said = d
        .entries_from(end + 1)
        .find(|e| e.kind == "grade")
        .and_then(|e| {
            e.steps.iter().find_map(|s| match s {
                Step::Said { at, .. } => Some(*at),
                _ => None,
            })
        });
    assert_eq!(said, Some(21.4));
}

/// Review 5, M2: time run on ahead (`flush`, a play's end) starts the
/// line waiting behind the one speaking; a skip at an instant before it
/// begins ends both: the line sounding then faded, the one started ahead
/// stopped before it begins, and the voice free at once.
#[test]
fn a_skip_after_time_ran_on_ends_every_line_started() {
    let rules = Rules::default();
    let p = pack(false);
    let mut lines = PackLines::new(&p);
    let mut d = Director::new(&rules, Place::Play);
    d.frame(10.0, &[m(10.0, "life_lost")], &mut lines);
    d.frame(10.1, &[m(10.1, "cleared")], &mut lines);
    assert!(d.has_waiting());
    assert!(d.flush(&mut lines));
    let started: Vec<(usize, f64)> = d
        .commands()
        .filter_map(|c| match c {
            Command::Start { sound, at, .. } => Some((sound, at)),
            _ => None,
        })
        .collect();
    assert_eq!(started, [(0, 10.0), (1, 11.0)]);
    let skip = Moment {
        place: Some(Place::Results),
        ..m(10.5, "skip")
    };
    d.frame(10.5, &[skip], &mut lines);
    let faded: Vec<usize> = d
        .commands()
        .filter_map(|c| match c {
            Command::Fade {
                sound, at: 10.5, ..
            } => Some(sound),
            _ => None,
        })
        .collect();
    assert_eq!(faded.len(), 2, "{faded:?}");
    assert!(faded.contains(&0) && faded.contains(&1), "{faded:?}");
    assert!(d.speaking().is_none());
    assert_eq!(d.entry(0).unwrap().fate, Fate::SaidThenCut);
    assert_eq!(d.entry(1).unwrap().fate, Fate::SaidThenCut);
}

/// Review 5, F1 (O7): a second spot-ahead warning waiting behind the
/// first, decided with the take the first is said with, is said with the
/// next: its voice must still end by its spot, else it is dropped.
#[test]
fn a_second_spot_ahead_said_with_another_take_still_ends_before_its_spot() {
    let mut p = pack(false);
    p.lines.push(PackLine {
        id: "gameplay spot ahead".into(),
        takes: vec![
            Take {
                file: None,
                length: 1.2,
                voiced: 1.0,
                sense: None,
                when: None,
            },
            Take {
                file: None,
                length: 2.8,
                voiced: 2.5,
                sense: None,
                when: None,
            },
        ],
        class: None,
        sense: None,
    });
    let ahead = |at: f64, spot: f64| Moment {
        until: Some(spot),
        ..m(at, "spot_ahead")
    };
    // A milestone (voiced 1.5 s) from 20.0: the voice is free at 21.5.
    // Warning 1 (spot at 25.0) and warning 2 (spot at 24.0) wait behind it,
    // both decided with take 0 (1.0 s): latest starts 24.0 and 23.0.
    let r = run(
        &Rules::default(),
        &p,
        Place::Play,
        &[m(20.0, "milestone"), ahead(20.1, 25.0), ahead(20.2, 24.0)],
    );
    for (id, spot) in [(1usize, 25.0f64), (2, 24.0)] {
        if let Some(Step::Said { voiced_end, .. }) = r.trace[id]
            .steps
            .iter()
            .find(|s| matches!(s, Step::Said { .. }))
        {
            assert!(
                *voiced_end <= spot + 1e-9,
                "entry {id}: voice ends {voiced_end}, after its spot {spot}"
            );
        }
    }
}

struct Losing {
    gone: &'static str,
}

impl Lines for Losing {
    fn has(&self, _line: &str, _facts: &Facts) -> Has {
        Has::Yes
    }
    fn fallbacks(&self, _line: &str) -> Vec<String> {
        Vec::new()
    }
    fn peek(&self, _line: &str, _said: usize, _facts: &Facts) -> Option<TakeInfo> {
        Some(TakeInfo {
            take: 0,
            file: None,
            length: 2.0,
            voiced: 1.5,
            sense: None,
        })
    }
    fn take(&mut self, line: &str, said: usize, facts: &Facts) -> Option<TakeInfo> {
        (line != self.gone)
            .then(|| self.peek(line, said, facts))
            .flatten()
    }
}

/// Review 5, F3: a waiting line whose take is gone as it would start is
/// dropped, and the next waiting starts in its place.
#[test]
fn a_take_gone_at_its_start_never_strands_what_waits_behind_it() {
    let rules = Rules::default();
    let mut lines = Losing {
        gone: "evaluation new record",
    };
    let mut d = Director::new(&rules, Place::Results);
    // The grade's line speaks from 0; new record and the cheer wait behind
    // it (Outcome behind Outcome: Wait; no window).
    d.frame(0.0, &[m(0.0, "grade")], &mut lines);
    d.frame(0.1, &[m(0.1, "new_record"), m(0.1, "cheer")], &mut lines);
    assert!(d.has_waiting());
    d.flush(&mut lines);
    assert!(!d.has_waiting(), "the cheer was left waiting");
}

/// Review 5, S2: a line said again by a replay is said with the class and
/// the sense its pack gives it, as the play decided it (O16, O3): the
/// trace says the pack raised it and set its sense, and a line after it
/// is decided against that class.
#[test]
fn a_replayed_line_has_its_packs_class_and_sense() {
    let rules = Rules::default();
    let mut p = pack(false);
    let lost = p
        .lines
        .iter_mut()
        .find(|l| l.id == "gameplay life lost")
        .unwrap();
    lost.class = Some(Class::Urgent);
    lost.sense = Some(Sense::Neutral);
    let lines = PackLines::new(&p);
    let mut d = Director::new(&rules, Place::Play);
    let take = TakeInfo {
        take: 0,
        file: None,
        length: 1.2,
        voiced: 1.0,
        sense: None,
    };
    let id = d.replayed(
        5.0,
        &m(5.0, "life_lost"),
        "gameplay life lost",
        take.clone(),
        &lines,
    );
    let e = d.entry(id).unwrap();
    assert_eq!(e.class, Some(Class::Urgent));
    assert_eq!(e.sense, Some(Sense::Neutral));
    assert!(e.steps.contains(&Step::ClassRaised {
        from: Class::Event,
        to: Class::Urgent,
    }));
    // A pack that says none: the kind's.
    let plain = pack(false);
    let lines = PackLines::new(&plain);
    let mut d = Director::new(&rules, Place::Play);
    let id = d.replayed(
        5.0,
        &m(5.0, "life_lost"),
        "gameplay life lost",
        take,
        &lines,
    );
    let e = d.entry(id).unwrap();
    assert_eq!(e.class, Some(Class::Event));
    assert_eq!(e.sense, Some(Sense::BadNews));
}

/// Review 5, F7 (O16): a pack's class for the retort's line is taken as
/// any line's: raised to urgent, a combo break while it speaks waits
/// behind it, where as an event it is cut.
#[test]
fn the_retorts_line_takes_its_packs_class() {
    let moments = [
        m(40.0, "comment_hot"),
        about(40.8, "combo_broken", 7),
        about(40.8, "mistake", 7),
        about(41.2, "combo_broken", 8),
    ];
    let r = run(&Rules::default(), &pack(true), Place::Play, &moments);
    let retort = r.trace.iter().find(|e| e.kind == "retort").unwrap();
    assert_eq!(retort.fate, Fate::SaidThenCut);
    let mut p = pack(true);
    p.lines.last_mut().unwrap().class = Some(Class::Urgent);
    let r = run(&Rules::default(), &p, Place::Play, &moments);
    let retort = r.trace.iter().find(|e| e.kind == "retort").unwrap();
    assert_eq!(retort.class, Some(Class::Urgent));
    assert!(retort.steps.contains(&Step::ClassRaised {
        from: Class::Event,
        to: Class::Urgent,
    }));
    assert_eq!(retort.fate, Fate::Said, "{:?}", fates(&r));
}

/// Review 5, P3: a pack lowering an opening line (ready) to a remark:
/// it starts where it would as the opening, the trace saying it was
/// lowered; what changes is that a line the table lets cut a remark (an
/// urgent one) cuts it, where nothing cuts an opening.
#[test]
fn an_opening_line_lowered_by_its_pack_starts_where_it_would_and_may_be_cut() {
    let moments = [m(0.0, "ready"), about(0.5, "combo_broken", 1)];
    let mut p = pack(false);
    p.lines.push(line("gameplay ready", 1.6, 1.2));
    let r = run(&Rules::default(), &p, Place::Play, &moments);
    assert_eq!(said_at(&r, 0), Some(0.0));
    assert_eq!(r.trace[0].fate, Fate::Said, "{:?}", fates(&r));
    p.lines.last_mut().unwrap().class = Some(Class::Remark);
    let r = run(&Rules::default(), &p, Place::Play, &moments);
    assert_eq!(said_at(&r, 0), Some(0.0));
    assert!(r.trace[0].steps.contains(&Step::Lowered {
        from: Class::Opening,
        to: Class::Remark,
    }));
    assert_eq!(r.trace[0].fate, Fate::SaidThenCut, "{:?}", fates(&r));
}

/// Review 5, F4: a moment at NaN never moves `run`'s loop on (`at == t` is false for
/// NaN, so `j` stays `i`).
#[test]
fn run_ends_on_a_moment_at_nan() {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let r = run(
            &Rules::default(),
            &pack(false),
            Place::Play,
            &[m(1.0, "milestone"), m(f64::NAN, "milestone")],
        );
        let _ = tx.send(r.trace.len());
    });
    assert!(
        rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok(),
        "run never ended"
    );
}

/// Review 5, F6: a remark the evaluation's marker holds (`Hold::Unsettled`, until
/// `UNSETTLED = f64::MAX`) with no end after it is said by `run`'s final
/// `advance(f64::INFINITY)` at f64::MAX (a start at 1.8e308 in the study).
#[test]
fn run_never_says_a_line_at_unsettled() {
    let marker = Moment {
        until: Some(10.0),
        ..m(10.0, "remarks_wait")
    };
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[marker, m(30.0, "comment_hot")],
    );
    for c in &r.commands {
        if let Command::Start { at, .. } = c {
            assert!(*at < 1e12, "a line started at {at}");
        }
    }
}

/// Review 5, S3: a time that is no time given the director is caught in
/// a debug build, where it would leave a line never free.
#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "no time")]
fn a_time_that_is_no_time_is_caught() {
    let rules = Rules::default();
    let p = pack(false);
    let mut lines = PackLines::new(&p);
    let mut d = Director::new(&rules, Place::Play);
    d.frame(f64::NAN, &[m(f64::NAN, "milestone")], &mut lines);
}

/// Review 5, S4: the study takes a line's takes as the game's voice does:
/// from the one after the take said last, the first whose conditions the
/// moment meets. A take for big breaks and two plain ones: a small break
/// then a big one say two takes, never the same twice in a row.
#[test]
fn the_studys_takes_come_round_as_the_games() {
    use crate::when::Given;
    let big = When::read(&[("broke_at_least".to_string(), Given::Number(200.0))]).unwrap();
    let mut p = pack(false);
    let stopped = p
        .lines
        .iter_mut()
        .find(|l| l.id == "gameplay combo stopped")
        .unwrap();
    let take = |file: &str, when: Option<When>| Take {
        file: Some(file.to_string()),
        length: 2.1,
        voiced: 1.4,
        sense: None,
        when,
    };
    stopped.takes = vec![
        take("big", Some(big)),
        take("plain 1", None),
        take("plain 2", None),
    ];
    let mut lines = PackLines::new(&p);
    let broke = |n: u32| Facts {
        broke_at: Some(n),
        ..Facts::default()
    };
    let said: Vec<usize> = [100, 300, 300, 100]
        .iter()
        .enumerate()
        .map(|(i, &n)| {
            lines
                .take("gameplay combo stopped", i, &broke(n))
                .unwrap()
                .take
        })
        .collect();
    assert_eq!(said, [1, 2, 0, 1]);
}

/// A class's and a sense's words, as the announcer log stores them
/// (cleanup 7: one table, byte for byte the old ones; `ddi-session`'s
/// log tests hold them to the serialized names).
#[test]
fn class_and_sense_words_are_their_serialized_names() {
    let classes: Vec<&str> = Class::ALL.iter().map(|c| c.word()).collect();
    assert_eq!(classes, ["opening", "urgent", "outcome", "event", "remark"]);
    for c in Class::ALL {
        assert_eq!(c.word(), c.name().to_lowercase());
    }
    let senses: Vec<(&str, &str)> = Sense::ALL.iter().map(|s| (s.word(), s.name())).collect();
    assert_eq!(
        senses,
        [
            ("praise", "praise"),
            ("bad_news", "bad news"),
            ("neutral", "neutral")
        ]
    );
    // The log's stored strings: a moment of every class and sense, read
    // back as packed.
    let mut log = crate::log::AnnouncerLog::new(
        1,
        "voice-director-v0",
        crate::log::LogAnnouncer {
            id: "a".into(),
            choice: "en".into(),
        },
    );
    for (i, c) in Class::ALL.into_iter().enumerate() {
        log.moments.push(crate::log::LogMoment {
            at: i as f64,
            kind: "x".into(),
            class: Some(c),
            sense: Some(Sense::ALL[i % 3]),
            until: None,
            subject: None,
            line: None,
        });
    }
    let packed = log.pack();
    for w in classes.iter().chain(&["praise", "bad_news", "neutral"]) {
        assert!(
            packed.windows(w.len()).any(|x| x == w.as_bytes()),
            "{w} not stored as itself"
        );
    }
    assert_eq!(crate::log::AnnouncerLog::unpack(&packed), Some(log));
}

/// Plan section 2.24 (decided 2026-12-18 and 2026-12-19): the levels are
/// named rules, Normal's the defaults as they are; Sparse's and Noisy's
/// built from them with the measured sets (Sparse's remarks at most
/// every 45 s, "B"; Noisy's spaced closer, "A"), each named for the log.
#[test]
fn the_levels_are_named_rules_built_from_normal() {
    assert_eq!(Rules::at(Level::Normal), Rules::default());
    assert_eq!(Rules::default().level, Level::Normal);
    assert_eq!(Rules::default().name, RULES);
    let normal = Spacing::default();
    let sparse = Rules::at(Level::Sparse);
    assert_eq!(sparse.name, "voice-director-v0/sparse");
    assert_eq!(sparse.level, Level::Sparse);
    let s = &sparse.spacing;
    assert_eq!(
        (s.start.seconds, s.start.notes, s.start.or_seconds),
        (30.0, 80, 40.0)
    );
    assert_eq!(
        (
            s.after_line,
            s.between,
            s.between_changed,
            s.danger.after_line
        ),
        (10.0, 45.0, 30.0, 5.0)
    );
    assert_eq!(
        (s.ahead, s.late, &s.danger.start),
        (normal.ahead, normal.late, &normal.danger.start)
    );
    assert_eq!(
        sparse.left_out,
        ["retort", "spot_clean", "spot_clean_first"]
    );
    let noisy = Rules::at(Level::Noisy);
    assert_eq!(noisy.name, "voice-director-v0/noisy");
    assert!(noisy.left_out.is_empty());
    let s = &noisy.spacing;
    assert_eq!(
        (s.start.seconds, s.start.notes, s.start.or_seconds),
        (8.0, 20, 12.0)
    );
    assert_eq!(
        (s.after_line, s.between, s.between_changed, s.ahead, s.late),
        (2.5, 10.0, 5.0, 2.0, normal.late)
    );
    assert_eq!(
        (
            s.danger.start.seconds,
            s.danger.start.notes,
            s.danger.start.or_seconds,
            s.danger.after_line
        ),
        (3.0, 6, 5.0, 1.0)
    );
    // Nothing else of Normal's moves at either level.
    for mut r in [sparse, noisy] {
        r.name = RULES.into();
        r.level = Level::Normal;
        r.left_out.clear();
        r.spacing = Spacing::default();
        assert_eq!(r, Rules::default());
    }
    // None leaves every kind out; the others leave out only their own.
    let none = Rules::at(Level::None);
    assert!(none.kinds.iter().all(|k| none.leaves_out(&k.id)));
    let sparse = Rules::at(Level::Sparse);
    for k in &Rules::default().kinds {
        assert!(!Rules::default().leaves_out(&k.id));
        assert!(!Rules::at(Level::Noisy).leaves_out(&k.id));
        assert_eq!(
            sparse.leaves_out(&k.id),
            ["retort", "spot_clean", "spot_clean_first"].contains(&k.id.as_str()),
            "{}",
            k.id
        );
    }
}

/// At Sparse a kind the level leaves out is dropped as it is raised, the
/// trace saying so in its own words; at Normal it is said.
#[test]
fn a_kind_a_level_leaves_out_is_dropped_in_its_own_words() {
    let mut p = pack(false);
    p.lines.push(line("gameplay spot clean", 1.9, 1.3));
    let moments = [m(40.0, "spot_clean")];
    let normal = run(&Rules::default(), &p, Place::Play, &moments);
    assert_eq!(normal.trace[0].fate, Fate::Said);
    let sparse = run(&Rules::at(Level::Sparse), &p, Place::Play, &moments);
    let e = &sparse.trace[0];
    assert_eq!(e.fate, Fate::Dropped);
    assert_eq!(
        e.steps.last(),
        Some(&Step::Dropped {
            at: 40.0,
            reason: Reason::LeftOut {
                level: Level::Sparse
            }
        })
    );
    assert_eq!(e.words, ["Dropped at 40.00: left out at Sparse."]);
    assert!(sparse.commands.is_empty());
}

/// At Sparse the retort is never raised (the coordinator's reading, told
/// to the maintainer and not objected to): a break after praise says
/// "Combo broken" itself, which cuts the praise as an urgent line does.
#[test]
fn at_sparse_a_break_after_praise_says_combo_broken_itself() {
    let moments = [
        m(40.0, "comment_hot"),
        about(40.8, "combo_broken", 7),
        about(40.8, "mistake", 7),
    ];
    let normal = run(&Rules::default(), &pack(true), Place::Play, &moments);
    assert!(normal.trace.iter().any(|e| e.kind == "retort"));
    let sparse = run(
        &Rules::at(Level::Sparse),
        &pack(true),
        Place::Play,
        &moments,
    );
    assert!(
        sparse.trace.iter().all(|e| e.kind != "retort"),
        "{:#?}",
        fates(&sparse)
    );
    let f = fates(&sparse);
    assert_eq!(f[0], ("comment_hot".into(), Fate::SaidThenCut));
    assert_eq!(f[1], ("combo_broken".into(), Fate::Said));
    // The mistake's marker, as where a pack has no retort.
    assert_eq!(f[2].1, Fate::Noted);
    assert_eq!(sparse.states.last().unwrap().retort.used, 0);
}

/// The words tell a kind by the rules' tags, never by its id (round EA,
/// B5): a marker noted, whatever its name, says what its tags make it.
#[test]
fn the_words_tell_a_kind_by_its_tags() {
    struct Plain;
    impl Names for Plain {
        fn entry(&self, id: usize) -> String {
            format!("#{id}")
        }
        fn class(&self, _id: usize) -> &'static str {
            "unknown"
        }
    }
    let steps = [Step::Noted { at: 1.0 }];
    let said = |tags: &[Tag]| {
        let about = About {
            tags,
            class: None,
            until: Some(2.0),
            line: None,
            steps: &steps,
        };
        sentences(&about, &Plain, Place::Play).remove(0)
    };
    assert!(said(&[Tag::Stop]).contains("quit or restarted"));
    assert!(said(&[Tag::Skip]).contains("skipped the results' reveal"));
    assert!(said(&[Tag::Silence]).contains("Settings opened over the results"));
    assert!(said(&[Tag::Due]).contains("a step's line became due at 2.00"));
    assert!(said(&[Tag::Opens]).contains("the play's remarks begin at 2.00"));
    assert!(said(&[Tag::Opens, Tag::Failing]).contains("the remarks about failing begin"));
    assert!(said(&[Tag::Unsettled]).contains("does not agree"));
    assert!(said(&[]).contains("a mistake's marker"));
}
