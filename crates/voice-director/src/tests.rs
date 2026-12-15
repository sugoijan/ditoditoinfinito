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
            neutral: false,
        }],
        class: None,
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
        fallbacks: draft_fallbacks(),
    }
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

#[test]
fn a_remark_family_cools_down() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[m(30.0, "comment_good"), m(35.0, "comment_hot")],
    );
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::Cooldown { .. },
            ..
        })
    ));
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
    rules.choices.pack_may_lower_class = false;
    let r = run(&rules, &p, Place::Play, &moments);
    assert_eq!(r.trace[0].fate, Fate::SaidThenCut);
}

#[test]
fn o3_a_neutral_take_draws_no_retort() {
    let mut p = pack(true);
    for l in &mut p.lines {
        if l.id == "gameplay comment hot" {
            l.takes[0].neutral = true;
        }
    }
    let r = run(
        &Rules::default(),
        &p,
        Place::Play,
        &[m(40.0, "comment_hot"), about(40.8, "mistake", 1)],
    );
    assert!(r.trace.iter().all(|e| e.kind != "retort"));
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

#[test]
fn a_lamp_line_falls_back_to_the_full_combo_it_is_and_a_break_flag_to_nothing() {
    let mut p = pack(false);
    p.lines.push(line("evaluation full combo w2", 2.0, 1.4));
    let lamp = |at: f64, l: &str| Moment {
        line: Some(format!("evaluation lamp {l}")),
        ..m(at, "lamp")
    };
    let r = run(
        &Rules::default(),
        &p,
        Place::Results,
        &[lamp(5.0, "glorious flag"), lamp(20.0, "break flag")],
    );
    // A Glorious Flag is a glorious full combo: StepMania's w2 folder.
    assert_eq!(r.trace[0].line.as_deref(), Some("evaluation full combo w2"));
    assert!(matches!(
        r.trace[1].steps.last(),
        Some(Step::Dropped {
            reason: Reason::NoLine { tried },
            ..
        }) if tried == &["evaluation lamp break flag".to_string()]
    ));
}

#[test]
fn o20s_markers_are_noted_and_never_said() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            m(30.0, "full_combo_waits"),
            m(30.0, "cleared"),
            Moment {
                place: Some(Place::Results),
                ..m(35.0, "lamp_told")
            },
        ],
    );
    let f = fates(&r);
    assert_eq!(f[0], ("full_combo_waits".into(), Fate::Noted));
    assert_eq!(f[1], ("cleared".into(), Fate::Said));
    assert_eq!(f[2], ("lamp_told".into(), Fate::Noted));
    assert!(r.commands.len() == 1, "only cleared is said");
}

/// The maintainer's decisions of 2026-12-15 are the defaults: O17 cut
/// past 3 s, O18 the first line, O19 no cap, O21 the lamp at the play's
/// end; Absolute Dito's silent end is assumed.
#[test]
fn the_results_decisions_are_the_defaults() {
    let c = Rules::default().choices;
    assert_eq!(c.end_line, EndLine::Cut);
    assert_eq!(c.end_line_bound, 3.0);
    assert_eq!(c.after_skip, AfterSkip::First);
    assert_eq!(c.results_at_most, None);
    assert_eq!(c.results_shape, ResultsShape::LampAtEnd);
    assert_eq!(c.absolute_end, AbsoluteEnd::Silent);
}

/// The lamp's line at the play's end is an end line: cleared follows it,
/// and a results line waits behind both within O17's bound and cuts them
/// past it.
#[test]
fn the_lamps_line_at_the_end_is_an_end_line() {
    let mut p = pack(false);
    p.lines.push(line("evaluation lamp great flag", 2.0, 1.5));
    let end = |at: f64| {
        [
            Moment {
                line: Some("evaluation lamp great flag".into()),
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
        .find(|l| l.id == "evaluation lamp great flag")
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

#[test]
fn absolute_ditos_silent_end_is_noted_and_never_said() {
    let r = run(
        &Rules::default(),
        &pack(false),
        Place::Play,
        &[
            m(30.0, "end_silent"),
            Moment {
                line: Some("evaluation aaa".into()),
                place: Some(Place::Results),
                ..m(36.0, "grade")
            },
        ],
    );
    assert_eq!(
        fates(&r),
        [
            ("end_silent".into(), Fate::Noted),
            ("grade".into(), Fate::Said)
        ]
    );
    assert_eq!(r.commands.len(), 1, "only the grade's line is said");
    assert!(r.trace[0].words.iter().any(|w| w.contains("assumed")));
}
