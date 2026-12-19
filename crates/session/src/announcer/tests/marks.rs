//! A pack's script's new keys in the game (round S7a, plan
//! `announcer-revamp`, section 2.10): a take's `when` choosing among a
//! line's takes at its moment, a take's sense keeping the retort away,
//! a line's class lowered or raised, and a play kept with them replayed
//! with the same takes.

use super::*;
use ddi_library::announcer::pool::{LineMark, Marks, TakeMark};
use ddi_voice_director::{Class, Sense, When};

/// A voice of `takes` (each a line, its file and its voiced length, with
/// a tail of 0.6 s after it), with `marks`, as a play's of announcer
/// "voice" with its log's takes named (`made`: none, a play's own).
fn marked(takes: &[(Line, &str, f64)], marks: &Marks, made: Option<Made>) -> SharedVoice<f64> {
    let voice = voice_of(takes.iter().map(|&(line, file, voiced)| {
        let take = TakeId::of(file, file.as_bytes());
        (line, Sound::take(take, voiced + 0.6, 0.6))
    }));
    {
        let mut v = voice.borrow_mut();
        v.set_marks(marks);
        if let Some(m) = made {
            v.set_made(m);
        }
    }
    voice
}

fn when(pairs: &[(&str, ddi_voice_director::when::Given)]) -> When {
    let pairs: Vec<(String, _)> = pairs.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    When::read(&pairs).unwrap()
}

/// `marks` with take `file` of `line` given `mark`.
fn with_take(mut marks: Marks, line: Line, file: &str, mark: TakeMark) -> Marks {
    marks
        .takes
        .entry(line.folder())
        .or_default()
        .insert(file.to_string(), mark);
    marks
}

/// `marks` with `line` given `mark`.
fn with_line(mut marks: Marks, line: Line, mark: LineMark) -> Marks {
    marks.lines.insert(line.folder(), mark);
    marks
}

/// A play from 0 on `voice`: the combo reaching `n` at song second 20,
/// broken (a mistake) `after` seconds later, `lives` going from 3 to 2
/// with the break where it is given; three seconds after.
fn play(voice: SharedVoice<f64>, n: u32, after: f64, lives: bool) -> (Announcer<f64>, Fake) {
    let mut audio = Fake::default();
    let mut a = Announcer::new(true, 0.5, None, TIMING, Some(0.0))
        .with_ahead(ahead_of(0.0, 0.25, 800))
        .logged();
    a.set_voice(voice);
    let lives_at = |broken: bool| lives.then_some(if broken { 2 } else { 3 });
    run(&mut a, &mut audio, 0.0, 20.0, |m| m.lives = lives_at(false));
    run(&mut a, &mut audio, 20.0, 20.0 + after, |m| {
        m.combo = n;
        m.lives = lives_at(false);
    });
    let miss = 20.0 + after;
    run(&mut a, &mut audio, miss, miss + 1.0 / 60.0, |m| {
        m.combo = 0;
        m.mistake = true;
        m.lives = lives_at(true);
    });
    run(&mut a, &mut audio, miss + 1.0 / 60.0, miss + 3.0, |m| {
        m.lives = lives_at(true);
    });
    (a, audio)
}

/// The take each line was said with (its rank among its line's sounds).
fn takes_said(a: &Announcer<f64>) -> Vec<(String, usize)> {
    a.trace
        .entries()
        .filter_map(|e| {
            let take = e.steps.iter().find_map(|s| match s {
                trace::Step::Said { take, .. } => Some(*take),
                _ => None,
            })?;
            Some((e.line.clone()?, take))
        })
        .collect()
}

/// `when` chooses among a line's takes at its moment: combo stopped's
/// big take for a combo of 200 or more broken, its small one below;
/// each play the same for the same moments.
#[test]
fn when_chooses_among_a_lines_takes_at_its_moment() {
    use ddi_voice_director::when::Given;
    let takes = [
        (Line::Combo(100), "gameplay 100 combo/a.ogg", 1.0),
        (Line::Combo(200), "gameplay 200 combo/a.ogg", 1.0),
        (Line::ComboStopped, "gameplay combo stopped/big.ogg", 1.0),
        (Line::ComboStopped, "gameplay combo stopped/small.ogg", 1.0),
    ];
    let marks = with_take(
        Marks::default(),
        Line::ComboStopped,
        "gameplay combo stopped/big.ogg",
        TakeMark {
            sense: None,
            when: Some(when(&[("broke_at_least", Given::Number(200.0))])),
        },
    );
    let marks = with_take(
        marks,
        Line::ComboStopped,
        "gameplay combo stopped/small.ogg",
        TakeMark {
            sense: None,
            when: Some(when(&[("combo_below", Given::Number(200.0))])),
        },
    );
    let said = |n: u32| takes_said(&play(marked(&takes, &marks, None), n, 3.0, false).0);
    let stopped = |n: u32| {
        said(n)
            .into_iter()
            .find(|(l, _)| l == "gameplay combo stopped")
            .map(|(_, t)| t)
    };
    // The big take (rank 0) for 250, the small one (rank 1) for 120.
    assert_eq!(stopped(250), Some(0));
    assert_eq!(stopped(120), Some(1));
    // In turn they would alternate; the conditions keep each to its own.
    assert_eq!(stopped(250), Some(0));
    assert_eq!(said(250), said(250), "the same moments, the same takes");
    // Without the marks, the line's first in turn, as before.
    let plain = takes_said(&play(marked(&takes, &Marks::default(), None), 120, 3.0, false).0);
    assert!(plain.contains(&("gameplay combo stopped".to_string(), 0)), "{plain:?}");
    // A take whose conditions no moment meets is never said: the line
    // with none left is not had, and nothing speaks for it.
    let never = with_take(
        Marks::default(),
        Line::ComboStopped,
        "gameplay combo stopped/big.ogg",
        TakeMark {
            sense: None,
            when: Some(when(&[("favorite", Given::Bool(true))])),
        },
    );
    let one = [takes[0], takes[2]];
    let (a, _) = play(marked(&one, &never, None), 120, 3.0, false);
    assert_eq!(spoken(&a), ["gameplay 100 combo"]);
    let dropped = a
        .trace
        .entries()
        .find(|e| e.kind == "gameplay combo stopped")
        .and_then(|e| e.dropped().cloned());
    assert!(
        matches!(dropped, Some(Reason::NoLine { .. })),
        "{dropped:?}"
    );
    // The play's outlook known (a favorite): now it is.
    let mut audio = Fake::default();
    let outlook = Outlook {
        favorite: true,
        ..Outlook::default()
    };
    let mut a = Announcer::new(true, 0.5, None, TIMING, Some(0.0))
        .with_ahead(ahead_of(0.0, 0.25, 800))
        .knowing(&outlook);
    a.set_voice(marked(&one, &never, None));
    run(&mut a, &mut audio, 0.0, 20.0, |_| {});
    run(&mut a, &mut audio, 20.0, 23.0, |m| m.combo = 120);
    run(&mut a, &mut audio, 23.0, 25.0, |m| m.combo = 0);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay combo stopped"]);
}

/// A take's sense (O3): the milestone's take made neutral draws no
/// retort, combo stopped said in its place; its line's sense made bad
/// news as a whole does the same; a plain comment made praise may draw
/// one. The trace says the sense set.
#[test]
fn a_takes_sense_stops_a_retort() {
    let takes = [
        (Line::Combo(100), "gameplay 100 combo/sure.ogg", 1.5),
        (Line::ComboStopped, "gameplay combo stopped/a.ogg", 1.0),
        (Line::Retort, "gameplay retort/a.ogg", 1.0),
    ];
    let (a, _) = play(marked(&takes, &Marks::default(), None), 100, 0.5, false);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay retort"]);
    let neutral = with_take(
        Marks::default(),
        Line::Combo(100),
        "gameplay 100 combo/sure.ogg",
        TakeMark {
            sense: Some(Sense::Neutral),
            when: None,
        },
    );
    let (a, _) = play(marked(&takes, &neutral, None), 100, 0.5, false);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay combo stopped"]);
    let milestone = a.trace.entries().find(|e| e.kind == "gameplay 100 combo");
    assert!(
        milestone.is_some_and(|e| e.sense == Some(Sense::Neutral)
            && e.steps.contains(&trace::Step::SenseSet {
                from: Sense::Praise,
                to: Sense::Neutral,
                take: true,
            })),
        "{milestone:?}"
    );
    assert!(
        milestone
            .unwrap()
            .words()
            .contains("The pack gives this take the sense neutral")
    );
    let bad = with_line(
        Marks::default(),
        Line::Combo(100),
        LineMark {
            class: None,
            sense: Some(Sense::BadNews),
        },
    );
    let (a, _) = play(marked(&takes, &bad, None), 100, 0.5, false);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay combo stopped"]);
}

/// A line's class (O16): combo stopped made an event waits for the
/// milestone it would have cut; life lost made urgent cuts the milestone
/// it would have waited behind. The trace says so.
#[test]
fn a_lines_class_lowered_waits_and_raised_cuts() {
    let takes = [
        (Line::Combo(100), "gameplay 100 combo/a.ogg", 1.5),
        (Line::ComboStopped, "gameplay combo stopped/a.ogg", 1.0),
        (Line::LifeLost, "gameplay life lost/a.ogg", 1.0),
    ];
    let fate = |a: &Announcer<f64>, kind: &str| {
        a.trace
            .entries()
            .find(|e| e.kind == kind)
            .map(|e| (e.fate, e.class))
    };
    // As the rules have it: combo stopped (urgent) cuts the milestone.
    let (a, _) = play(marked(&takes[..2], &Marks::default(), None), 100, 1.2, false);
    assert_eq!(
        fate(&a, "gameplay 100 combo").map(|f| f.0),
        Some(trace::Fate::SaidThenCut)
    );
    // Made an event by the pack: it waits (the miss 1.2 s into the
    // milestone's 1.5 s voice, within combo stopped's window after it).
    let lowered = with_line(
        Marks::default(),
        Line::ComboStopped,
        LineMark {
            class: Some(Class::Event),
            sense: None,
        },
    );
    let (a, _) = play(marked(&takes[..2], &lowered, None), 100, 1.2, false);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay combo stopped"]);
    assert_eq!(
        fate(&a, "gameplay 100 combo").map(|f| f.0),
        Some(trace::Fate::Said)
    );
    assert_eq!(
        fate(&a, "gameplay combo stopped"),
        Some((trace::Fate::WaitedThenSaid, Some(Class::Event)))
    );
    let e = a.trace.entries().find(|e| e.kind == "gameplay combo stopped");
    assert!(e.is_some_and(|e| e.steps.contains(&trace::Step::Lowered {
        from: Class::Urgent,
        to: Class::Event,
    })));
    // Life lost (an event) waits behind the milestone; raised to urgent,
    // it cuts it.
    let both = [takes[0], takes[2]];
    let (a, _) = play(marked(&both, &Marks::default(), None), 100, 0.5, true);
    assert_eq!(
        fate(&a, "gameplay 100 combo").map(|f| f.0),
        Some(trace::Fate::Said)
    );
    let raised = with_line(
        Marks::default(),
        Line::LifeLost,
        LineMark {
            class: Some(Class::Urgent),
            sense: None,
        },
    );
    let (a, _) = play(marked(&both, &raised, None), 100, 0.5, true);
    assert_eq!(spoken(&a), ["gameplay 100 combo", "gameplay life lost"]);
    assert_eq!(
        fate(&a, "gameplay 100 combo").map(|f| f.0),
        Some(trace::Fate::SaidThenCut)
    );
    let e = a.trace.entries().find(|e| e.kind == "gameplay life lost");
    assert!(e.is_some_and(|e| e.class == Some(Class::Urgent)
        && e.steps.contains(&trace::Step::ClassRaised {
            from: Class::Event,
            to: Class::Urgent,
        })));
    assert!(
        e.unwrap()
            .words()
            .contains("The pack makes this line Urgent instead of")
    );
}

/// A play whose pack's takes have conditions, kept: its log names the
/// takes said, and its replay with the same announcer says the same
/// takes at the same times (the log's form as before, no facts in it).
#[test]
fn a_play_kept_with_conditions_replays_its_takes() {
    use ddi_voice_director::when::Given;
    let takes = [
        (Line::Combo(100), "gameplay 100 combo/a.ogg", 1.0),
        (Line::Combo(200), "gameplay 200 combo/a.ogg", 1.0),
        (Line::ComboStopped, "gameplay combo stopped/big.ogg", 1.0),
        (Line::ComboStopped, "gameplay combo stopped/small.ogg", 1.0),
    ];
    // The big take for 200 or more alone: the small one said for 120,
    // though the big one is first in turn.
    let marks = with_take(
        Marks::default(),
        Line::ComboStopped,
        "gameplay combo stopped/big.ogg",
        TakeMark {
            sense: None,
            when: Some(when(&[("broke_at_least", Given::Number(200.0))])),
        },
    );
    let made = Made::Play {
        id: "voice".into(),
        choice: String::new(),
        seed: 7,
    };
    let (a, _) = play(marked(&takes, &marks, Some(made)), 120, 3.0, false);
    let log = a.log().expect("a log");
    let said: Vec<(String, String)> = log
        .lines
        .iter()
        .map(|l| (l.line.clone(), l.take.path.clone()))
        .collect();
    assert!(said.contains(&(
        "gameplay combo stopped".to_string(),
        "gameplay combo stopped/small.ogg".to_string()
    )), "{said:?}");
    let read = AnnouncerLog::read(&log.to_text()).expect("read back");
    assert_eq!(read, log);
    let mut audio = Fake::default();
    let mut r = Announcer::new(true, 0.5, None, TIMING, Some(0.0)).replaying(read);
    r.set_voice(marked(&takes, &marks, Some(Made::Stored)));
    run(&mut r, &mut audio, 0.0, 26.0, |_| {});
    let again: Vec<(String, usize)> = takes_said(&r);
    let first: Vec<(String, usize)> = takes_said(&a);
    assert_eq!(again, first);
    let starts = |a: &Announcer<f64>| -> Vec<f64> { a.trace.spoken().iter().map(|s| s.1).collect() };
    for (x, y) in starts(&r).iter().zip(starts(&a)) {
        assert!((x - y).abs() < 1e-6, "{x} {y}");
    }
}

/// Review 5, H1: a line with takes said only under conditions and one
/// plain, as the docs advise for one said always, has its plain take
/// among the sounds a play decodes, whatever the run's turn (eleven
/// conditioned, past a 300 combo, never crowd it out).
#[test]
fn a_conditioned_lines_plain_take_is_always_decoded() {
    use ddi_library::announcer::pool::{Marks, TakeMark};
    use ddi_voice_director::When;
    use ddi_voice_director::when::Given;
    let line = Line::ComboStopped;
    let folder = line.folder();
    // Eleven takes said only past a 300 combo, one plain.
    let files: Vec<RelPathBuf> = (0..12)
        .map(|i| RelPathBuf::from(format!("{folder}/{i}.ogg")))
        .collect();
    let plain = files[11].clone();
    let when = When::read(&[("broke_at_least".to_string(), Given::Number(300.0))]).unwrap();
    let mut marks = Marks::default();
    for f in &files[..11] {
        marks.takes.entry(folder.clone()).or_default().insert(
            f.to_string(),
            TakeMark {
                sense: None,
                when: Some(when.clone()),
            },
        );
    }
    let mut lines = std::collections::BTreeMap::new();
    lines.insert(folder.clone(), files.clone());
    let kept = Kept {
        name: "conditioned".into(),
        lines,
        marks,
        ..Kept::default()
    };
    let mut missing = Vec::new();
    for seed in 0..200u64 {
        let mut bags = Bags::new(seed);
        let wanted = For::Play {
            notes: 500,
            ddi: true,
        }
        .wanted(&kept, &mut bags);
        let got = wanted
            .iter()
            .find(|(l, _)| *l == line)
            .map(|(_, f)| f.clone())
            .unwrap_or_default();
        if !got.contains(&plain) {
            missing.push(seed);
        }
    }
    assert!(
        missing.is_empty(),
        "the plain take is not decoded for seeds {missing:?}: at a break under 300 the line is silent, and stays so for the run"
    );
}

/// Review 5, H1, song select's: no condition holds there (its moments
/// know no facts), so a conditioned take is never decoded for it and its
/// plain one always is.
#[test]
fn song_selects_plain_take_is_always_decoded() {
    use ddi_library::announcer::pool::{Marks, TakeMark};
    use ddi_voice_director::When;
    use ddi_voice_director::when::Given;
    let line = Line::SelectMusicIntro;
    let folder = line.folder();
    let files: Vec<RelPathBuf> = (0..9)
        .map(|i| RelPathBuf::from(format!("{folder}/{i}.ogg")))
        .collect();
    let plain = files[8].clone();
    let when = When::read(&[("favorite".to_string(), Given::Bool(true))]).unwrap();
    let mut marks = Marks::default();
    for f in &files[..8] {
        marks.takes.entry(folder.clone()).or_default().insert(
            f.to_string(),
            TakeMark {
                sense: None,
                when: Some(when.clone()),
            },
        );
    }
    let mut lines = std::collections::BTreeMap::new();
    lines.insert(folder.clone(), files.clone());
    let kept = Kept {
        name: "conditioned".into(),
        lines,
        marks,
        ..Kept::default()
    };
    let missing: Vec<u64> = (0..200u64)
        .filter(|&seed| {
            let wanted = For::Menu.wanted(&kept, &mut Bags::new(seed));
            !wanted.iter().any(|(l, f)| *l == line && f.contains(&plain))
        })
        .collect();
    assert!(
        missing.is_empty(),
        "song select's intro silent for seeds {missing:?}"
    );
}

/// Review 5, L5: a line whose takes decoded so far are all conditioned
/// out, others of it still to come, is still decoding (its moment is
/// dropped as not decoded in time, never as one the pack lacks); once
/// all of them came, and none meets the moment's conditions, it is not
/// had.
#[test]
fn a_line_whose_decoded_takes_are_conditioned_out_is_decoding_until_all_came() {
    use ddi_voice_director::when::Given;
    let line = Line::ComboStopped;
    let folder = line.folder();
    let marks = with_take(
        Marks::default(),
        line,
        &format!("{folder}/0.ogg"),
        TakeMark {
            sense: None,
            when: Some(when(&[("broke_at_least", Given::Number(300.0))])),
        },
    );
    let mut v: Voice<f64> = Voice::default();
    v.set_marks(&marks);
    v.expect_sounds([(line, 2)]);
    let file = format!("{folder}/0.ogg");
    v.add_take(line, TakeId::of(&file, file.as_bytes()), 1.0, 0.1);
    let facts = Facts {
        broke_at: Some(120),
        ..Facts::default()
    };
    let has = |v: &mut Voice<f64>| {
        let mut taken = Vec::new();
        let lines = VoiceLines {
            voice: v,
            asked: None,
            duration: &|d: &f64| *d,
            taken: &mut taken,
        };
        lines.has(&folder, &facts)
    };
    assert_eq!(has(&mut v), Has::Decoding);
    let file = format!("{folder}/1.ogg");
    v.add_take(line, TakeId::of(&file, file.as_bytes()), 1.0, 0.1);
    assert_eq!(has(&mut v), Has::Yes);
    // The other one conditioned too: all came, none met.
    let marks = with_take(
        marks,
        line,
        &file,
        TakeMark {
            sense: None,
            when: Some(when(&[("broke_at_least", Given::Number(300.0))])),
        },
    );
    v.set_marks(&marks);
    assert_eq!(has(&mut v), Has::No);
}

/// Review 5, S2: a kept play's replay with its own takes (the same pack)
/// says each line with the class and the sense the play said it with,
/// the pack's: a take's sense, a line's sense and a line's class.
#[test]
fn a_stored_replay_says_its_lines_with_the_packs_class_and_sense() {
    let takes = [
        (Line::Combo(100), "gameplay 100 combo/a.ogg", 1.5),
        (Line::ComboStopped, "gameplay combo stopped/a.ogg", 1.0),
        (Line::LifeLost, "gameplay life lost/a.ogg", 1.0),
    ];
    let marks = with_take(
        Marks::default(),
        Line::Combo(100),
        "gameplay 100 combo/a.ogg",
        TakeMark {
            sense: Some(Sense::Neutral),
            when: None,
        },
    );
    let marks = with_line(
        marks,
        Line::LifeLost,
        LineMark {
            class: Some(Class::Urgent),
            sense: Some(Sense::Neutral),
        },
    );
    let made = Made::Play {
        id: "voice".into(),
        choice: String::new(),
        seed: 7,
    };
    let played = marked(&takes, &marks, Some(made));
    let (a, _) = play(played.clone(), 100, 0.5, true);
    let decided = |a: &Announcer<f64>| -> Vec<_> {
        a.trace
            .entries()
            .filter(|e| {
                e.steps
                    .iter()
                    .any(|s| matches!(s, trace::Step::Said { .. }))
            })
            .map(|e| {
                let steps: Vec<_> = e
                    .steps
                    .iter()
                    .filter(|s| {
                        matches!(
                            s,
                            trace::Step::SenseSet { .. }
                                | trace::Step::ClassRaised { .. }
                                | trace::Step::Lowered { .. }
                        )
                    })
                    .cloned()
                    .collect();
                (e.kind.clone(), e.class, e.sense, steps)
            })
            .collect()
    };
    let first = decided(&a);
    assert!(
        first.iter().any(|(k, c, s, _)| k == "gameplay life lost"
            && *c == Some(Class::Urgent)
            && *s == Some(Sense::Neutral)),
        "{first:?}"
    );
    assert!(
        first
            .iter()
            .any(|(k, _, s, _)| k == "gameplay 100 combo" && *s == Some(Sense::Neutral)),
        "{first:?}"
    );
    let read = AnnouncerLog::read(&a.log().expect("a log").to_text()).expect("read back");
    let mut audio = Fake::default();
    let mut r = Announcer::new(true, 0.5, None, TIMING, Some(0.0)).replaying(read);
    let stored = marked(&takes, &marks, Some(Made::Stored));
    r.set_voice(stored.clone());
    run(&mut r, &mut audio, 0.0, 26.0, |_| {});
    assert_eq!(decided(&r), first);
    // L3: the take said last is the play's, so that a line decided after
    // them (the results') leaves out the same file.
    let last = played.borrow().last;
    assert!(last.is_some());
    assert_eq!(stored.borrow().last, last);
}

/// Round R5D, item 1 (cleanup 7's reading: a stored replay built its
/// take's info by hand, with no file, where a play's would give one):
/// refuted, a play's take has no file either (the voice tells its files
/// by [`file_id`] alone); pinned that a stored replay says what its play
/// said where a file serves several lines and a line is said twice:
/// each line's file in play, told as it starts (the turns' bags move on
/// by them), the file said last, and the results' lines decided after
/// the stored ones (the cheer's take turns on the file said last). A
/// stored voice decodes the log's takes alone, in the order first said.
#[test]
fn a_stored_replay_says_the_plays_takes_where_a_file_serves_several_lines() {
    let takes = [
        (Line::Combo(100), "gameplay 100 combo/a.ogg", 1.0),
        (Line::ComboStopped, "gameplay combo stopped/a.ogg", 1.0),
        (Line::ComboStopped, "shared/yes.ogg", 1.0),
        (Line::Grade(Grade::Aa), "shared/yes.ogg", 1.0),
        (Line::Grade(Grade::Aa), "evaluation aa/a.ogg", 1.0),
        (Line::Cheer, "shared/yes.ogg", 1.0),
        (Line::Cheer, "evaluation cheer/a.ogg", 1.0),
    ];
    let heard = |voice: &SharedVoice<f64>| {
        let files = Rc::new(RefCell::new(Vec::new()));
        let told = files.clone();
        voice
            .borrow_mut()
            .on_heard(move |line, file| told.borrow_mut().push((line, file)));
        files
    };
    // Two combos of 100 broken; the play kept; then the results of an
    // AA.
    let play = |a: &mut Announcer<f64>, audio: &mut Fake| {
        run(a, audio, 0.0, 20.0, |_| {});
        for k in 0..2 {
            let from = 20.0 + 30.0 * k as f64;
            run(a, audio, from, from + 4.0, |m| m.combo = 100);
            run(a, audio, from + 4.0, from + 4.0 + 1.0 / 60.0, |m| {
                m.mistake = true;
            });
            run(a, audio, from + 4.0 + 1.0 / 60.0, from + 30.0, |_| {});
        }
    };
    let results = |a: &mut Announcer<f64>, audio: &mut Fake| {
        let sm5 = ddi_engine::rules::presets::sm5().grades;
        let e = ending("AA", FullCombo::None, 0.9);
        a.results(audio, TIMING.at(90.0), &e, &sm5);
        run(a, audio, 90.0, 100.0, |_| {});
    };
    let made = Made::Play {
        id: "voice".into(),
        choice: String::new(),
        seed: 7,
    };
    let played = marked(&takes, &Marks::default(), Some(made));
    let told = heard(&played);
    let mut a = Announcer::new(true, 0.5, None, TIMING, Some(0.0))
        .with_ahead(ahead_of(0.0, 0.25, 800))
        .logged();
    a.set_voice(played.clone());
    let mut audio = Fake::default();
    play(&mut a, &mut audio);
    let log = a.log().expect("a log");
    results(&mut a, &mut audio);
    let said = takes_said(&a);
    assert_eq!(
        said.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(),
        [
            "gameplay 100 combo",
            "gameplay combo stopped",
            "gameplay 100 combo",
            "gameplay combo stopped",
            "evaluation aa",
            "evaluation cheer",
        ]
    );
    // The stored voice, as the shells make it from the log.
    let log = AnnouncerLog::read(&log.to_text()).expect("read back");
    let stored = voice_of(crate::announcer::kept::stored_takes(&log).into_iter().map(
        |(line, take)| {
            let (_, _, voiced) = takes
                .iter()
                .find(|(l, f, _)| *l == line && *f == take.path)
                .unwrap();
            (line, Sound::take(take, voiced + 0.6, 0.6))
        },
    ));
    stored.borrow_mut().set_made(Made::Stored);
    let told_again = heard(&stored);
    let mut r = Announcer::new(true, 0.5, None, TIMING, Some(0.0)).replaying(log);
    r.set_voice(stored.clone());
    let mut audio = Fake::default();
    play(&mut r, &mut audio);
    results(&mut r, &mut audio);
    assert_eq!(r.how_told(), "stored");
    let files = |told: &Rc<RefCell<Vec<(Line, u64)>>>| told.borrow().clone();
    assert_eq!(files(&told_again), files(&told));
    assert_eq!(stored.borrow().last, played.borrow().last);
    // The takes by rank: the stored voice's ranks are its own order, so
    // the same files said is the pin; the lines and their count agree.
    let lines = |s: &[(String, usize)]| s.iter().map(|(l, _)| l.clone()).collect::<Vec<_>>();
    assert_eq!(lines(&takes_said(&r)), lines(&said));
}
/// Review 5 (model-and-spots M2): an outlook made without the history
/// (not loaded yet, its read failed, no store) knows nothing of the
/// chart's plays, and a take on them is not said: "never played before"
/// is not said of a chart whose plays are unknown.
#[test]
fn an_outlook_without_the_history_meets_no_condition_on_plays() {
    use ddi_voice_director::when::Given;
    let takes = [
        (Line::Combo(100), "gameplay 100 combo/a.ogg", 1.5),
        (Line::ComboStopped, "gameplay combo stopped/first.ogg", 1.0),
    ];
    let first = with_take(
        Marks::default(),
        Line::ComboStopped,
        "gameplay combo stopped/first.ogg",
        TakeMark {
            sense: None,
            when: Some(when(&[("plays_below", Given::Number(1.0))])),
        },
    );
    let said = |outlook: &Outlook| {
        let mut audio = Fake::default();
        let mut a = Announcer::new(true, 0.5, None, TIMING, Some(0.0))
            .with_ahead(ahead_of(0.0, 0.25, 800))
            .knowing(outlook);
        a.set_voice(marked(&takes, &first, None));
        run(&mut a, &mut audio, 0.0, 20.0, |_| {});
        run(&mut a, &mut audio, 20.0, 23.0, |m| m.combo = 120);
        run(&mut a, &mut audio, 23.0, 25.0, |m| m.combo = 0);
        spoken(&a)
    };
    assert_eq!(said(&Outlook::default()), ["gameplay 100 combo"]);
    // Known never played: said.
    let never = Outlook {
        plays: Some(0),
        ..Outlook::default()
    };
    assert_eq!(
        said(&never),
        ["gameplay 100 combo", "gameplay combo stopped"]
    );
}

/// What each moment a play raises knows, for a pack's `when` (cleanup
/// 7's pin): a milestone, said or expected, its count; a combo broken,
/// and a mistake's marker, the combo it broke at; everything else the
/// frame's facts; over milestones, an overflow, mistakes with and
/// without a break, a break without a mistake, lives lost and the end.
#[test]
fn each_moment_knows_what_it_did() {
    let takes: Vec<(Line, String, f64)> = [
        Line::Combo(100),
        Line::Combo(200),
        Line::ComboOverflow,
        Line::ComboStopped,
        Line::LifeLost,
        Line::LastLife,
        Line::CommentHot,
        Line::CommentGood,
        Line::CommentDanger,
        Line::CommentOni,
        Line::Cleared,
        Line::Failed,
    ]
    .into_iter()
    .map(|l| (l, format!("{}/a.ogg", l.folder()), 1.0))
    .collect();
    let takes: Vec<(Line, &str, f64)> = takes
        .iter()
        .map(|(l, f, v)| (*l, f.as_str(), *v))
        .collect();
    let mut audio = Fake::default();
    let outlook = Outlook {
        plays: Some(3),
        favorite: true,
        stretch: ddi_ui::state::history::model::Stretch::Fair,
        ..Outlook::default()
    };
    let mut a = Announcer::new(true, 0.5, None, TIMING, Some(0.0))
        .with_ahead(ahead_of(0.0, 0.1, 1200))
        .knowing(&outlook)
        .logged();
    a.set_voice(marked(&takes, &Marks::default(), None));
    let mut seen: Vec<String> = Vec::new();
    let mut t = 0.0;
    let mut frame = 0u32;
    while t < 120.0 {
        let mut m = at(t, 1.0 / 60.0);
        let s = frame / 60;
        // The combo: up to 260 by 26 s, broken by a mistake, up again,
        // a mistake keeping it, broken without one, the lives going.
        m.combo = match s {
            0..26 => frame / 6,
            26..30 => 0,
            30..60 => (frame - 30 * 60) / 6,
            60..62 => 300 + (frame - 60 * 60) / 6,
            62..70 => 0,
            70..110 => (frame - 70 * 60) / 3,
            _ => 0,
        };
        m.mistake = matches!(frame, 1560 | 3300 | 3301 | 4000);
        m.lives = Some(match s {
            0..40 => 3,
            40..80 => 2,
            _ => 1,
        });
        m.danger = (90..100).contains(&s);
        m.life = if m.danger { 0.1 } else { 0.8 };
        m.ended = s >= 115;
        a.tick(&mut audio, &m);
        let now: Vec<String> = a
            .batch
            .iter()
            .map(|r| format!("{} {:?} {:?} {:?}", r.kind, r.line, r.subject, r.facts))
            .collect();
        if !now.is_empty() && seen.last() != now.last() {
            seen.extend(now);
        }
        t += 1.0 / 60.0;
        frame += 1;
    }
    let all = seen.join("\n");
    let hash = TakeId::of("", all.as_bytes()).hash;
    assert_eq!(
        (seen.len(), format!("{hash:032x}")),
        (38, "379c975b8b14f36b3a7f65931b8e7dd5".to_string()),
        "{all}"
    );
}

/// Round FD, item 1 (the maintainer, 2026-12-19: a file taken twice for
/// one line is allowed, "maybe to have a placeholder while a final line
/// isn't recorded yet"): one file taken twice for combo stopped is two
/// takes, each said by its own marks, never merged (review 5's M1 would
/// have made the plain take conditioned too): its first said only past
/// a 200 combo broken, its second plain and neutral. A break at 100: the
/// second said (the voice's second sound of the file). A stored replay
/// names a take by its path and bytes, the same for both: it decodes the
/// file once and says it at its time, the sound the same; its marks
/// those of the file's first take (its sense the moment's own, where the
/// play's was the second take's neutral).
#[test]
fn a_file_taken_twice_for_one_line_is_two_takes_each_with_its_own_marks() {
    use ddi_voice_director::when::Given;
    let file = "gameplay combo stopped/f.ogg";
    let takes = [
        (Line::Combo(100), "gameplay 100 combo/a.ogg", 1.0),
        (Line::ComboStopped, file, 1.0),
        (Line::ComboStopped, file, 1.0),
    ];
    let mut marks = Marks::default();
    marks
        .each
        .entry(Line::ComboStopped.folder())
        .or_default()
        .insert(
            file.to_string(),
            vec![
                TakeMark {
                    sense: None,
                    when: Some(when(&[("broke_at_least", Given::Number(200.0))])),
                },
                TakeMark {
                    sense: Some(Sense::Neutral),
                    when: None,
                },
            ],
        );
    let made = Made::Play {
        id: "voice".into(),
        choice: String::new(),
        seed: 7,
    };
    let (a, _) = play(marked(&takes, &marks, Some(made.clone())), 100, 1.5, false);
    let stopped = |a: &Announcer<f64>| {
        a.trace
            .entries()
            .filter(|e| e.kind == "gameplay combo stopped")
            .map(|e| {
                (
                    e.line.clone(),
                    e.sense,
                    e.steps.iter().find_map(|s| match s {
                        trace::Step::Said { take, .. } => Some(*take),
                        _ => None,
                    }),
                )
            })
            .collect::<Vec<_>>()
    };
    let said = stopped(&a);
    assert_eq!(
        said,
        [(
            Some("gameplay combo stopped".into()),
            Some(Sense::Neutral),
            Some(1)
        )],
        "the plain take, its own sense"
    );
    // Past 200: the first meets its condition too, and is said.
    let (big, _) = play(marked(&takes, &marks, Some(made)), 250, 1.5, false);
    assert_eq!(stopped(&big).len(), 1);
    assert!(stopped(&big)[0].2.is_some(), "{:?}", stopped(&big));
    // The stored replay: the file once, at its time.
    let log = AnnouncerLog::read(&a.log().expect("a log").to_text()).expect("read back");
    let stored_takes = crate::announcer::kept::stored_takes(&log);
    assert_eq!(
        stored_takes
            .iter()
            .filter(|(l, _)| *l == Line::ComboStopped)
            .count(),
        1,
        "named once: {stored_takes:?}"
    );
    let stored = voice_of(
        stored_takes
            .into_iter()
            .map(|(line, take)| (line, Sound::take(take, 1.6, 0.6))),
    );
    stored.borrow_mut().set_marks(&marks);
    stored.borrow_mut().set_made(Made::Stored);
    let mut audio = Fake::default();
    let mut r = Announcer::new(true, 0.5, None, TIMING, Some(0.0)).replaying(log);
    r.set_voice(stored);
    run(&mut r, &mut audio, 0.0, 26.0, |_| {});
    let again = stopped(&r);
    assert_eq!(again.len(), 1, "{again:?}");
    assert_eq!(again[0].0, said[0].0);
    assert_eq!(again[0].2, Some(0), "the file's one sound");
    assert_ne!(
        again[0].1,
        Some(Sense::Neutral),
        "the first take's marks: {again:?}"
    );
}

/// Review 6, packs M1: a file a pack's script takes twice for one line,
/// first plain, then under a condition, beside a plain take of its own
/// (round FD's placeholder): every play holds both of the file's takes,
/// whatever its turn, through the path the shells take (the pack
/// resolved, its plan drawn, each job read and added, the marks set), so
/// a moment meeting the condition has the conditioned take to say. Before,
/// a turn drawing the other plain take first left the file out: its
/// copies were judged by its plain mark, the plain quota full.
#[test]
fn a_file_taken_twice_keeps_both_its_takes_through_the_plan() {
    use crate::announcer::kept::{Plan, Read, Takes};
    let folder = Line::Ready.folder();
    let g = RelPathBuf::from(format!("{folder}/g.ogg"));
    let f = RelPathBuf::from(format!("{folder}/f.ogg"));
    let pack = Kept {
        name: "twice".into(),
        lines: [(folder.clone(), vec![g.clone(), f.clone()])].into(),
        script: Some(format!(
            "local pack = Announcer.pack()\n\
             pack:take(\"{g}\")\n\
             pack:take(\"{f}\")\n\
             pack:take(\"{f}\", {{ when = {{ plays_at_least = 2 }} }})\n\
             return pack"
        )),
        ..Kept::default()
    };
    let kept = pack.resolve(&Default::default(), "en");
    assert_eq!(kept.lines[&folder].len(), 3, "{:?}", kept.lines);
    let mut missing = Vec::new();
    for seed in 0..200u64 {
        let mut bags = Bags::new(seed);
        let of = For::Play {
            notes: 500,
            ddi: true,
        };
        let plan = Plan::make(&Takes::Play, &kept.key(), &kept, of, |draw| {
            draw(&mut bags);
            true
        })
        .expect("a plan");
        let mut v: Voice<f64> = Voice::default();
        v.set_marks(&kept.marks);
        let mut reading = plan.reading();
        while let Some(job) = reading.next_job() {
            let path = job.file.as_str();
            if let Read::Decode { take, .. } = reading.read(&job, Some(path.as_bytes()), true) {
                v.add_sound(job.line, Some(job.rank), Some(path), take, 1.0, 0.0);
            }
        }
        let sounds = v.lines.get(&Line::Ready).map_or(&[][..], Vec::as_slice);
        let facts = Facts {
            plays: Some(2),
            ..Facts::default()
        };
        let conditioned = sounds
            .iter()
            .filter(|d| !v.meets(Line::Ready, d, &Facts::default()))
            .filter(|d| v.meets(Line::Ready, d, &facts))
            .count();
        let of_f = sounds
            .iter()
            .filter(|d| d.file == Some(file_id(f.as_str())))
            .count();
        if conditioned != 1 || of_f != 2 {
            missing.push((seed, of_f, conditioned));
        }
    }
    assert!(
        missing.is_empty(),
        "(seed, the file's sounds held, its conditioned take held): {missing:?}"
    );
}

/// Which mark each decoded sound has (cleanup 8, pinned before the
/// voice's two maps of them became one): a take's own; of a file several
/// takes of the line share with other marks, its `k`th sound the `k`th
/// mark, wrapping, its other files' sounds between not counted; such a
/// file's marks over its take's; an empty list its take's; none for a
/// file with none, nor for a file of another line's marks.
#[test]
fn each_sound_s_mark_is_its_take_s_or_its_place_among_its_file_s() {
    use ddi_voice_director::when::Given;
    let line = Line::ComboStopped;
    let path = |name: &str| format!("{}/{name}.ogg", line.folder());
    let (plain, shared, both, empty, none) = (
        path("plain"),
        path("shared"),
        path("both"),
        path("empty"),
        path("none"),
    );
    let mark = |sense: Sense, broke: Option<f64>| TakeMark {
        sense: Some(sense),
        when: broke.map(|n| when(&[("broke_at_least", Given::Number(n))])),
    };
    let mut marks = Marks::default();
    for (file, m) in [
        (&plain, mark(Sense::Praise, None)),
        (&both, mark(Sense::Neutral, None)),
        (&empty, mark(Sense::BadNews, Some(200.0))),
    ] {
        marks = with_take(marks, line, file, m);
    }
    let each = marks.each.entry(line.folder()).or_default();
    each.insert(
        shared.clone(),
        vec![mark(Sense::Neutral, Some(200.0)), mark(Sense::Praise, None)],
    );
    each.insert(both.clone(), vec![mark(Sense::BadNews, None)]);
    each.insert(empty.clone(), Vec::new());
    let takes = [
        (line, shared.as_str(), 1.0),
        (line, plain.as_str(), 1.0),
        (line, shared.as_str(), 1.0),
        (line, both.as_str(), 1.0),
        (line, shared.as_str(), 1.0),
        (line, empty.as_str(), 1.0),
        (line, none.as_str(), 1.0),
        (Line::Combo(100), plain.as_str(), 1.0),
    ];
    let voice = marked(&takes, &marks, None);
    let v = voice.borrow();
    let of = |l: Line| -> Vec<Option<TakeMark>> {
        v.lines[&l]
            .iter()
            .map(|d| v.mark_of(l, d).cloned())
            .collect()
    };
    assert_eq!(
        of(line),
        [
            Some(mark(Sense::Neutral, Some(200.0))),
            Some(mark(Sense::Praise, None)),
            Some(mark(Sense::Praise, None)),
            Some(mark(Sense::BadNews, None)),
            Some(mark(Sense::Neutral, Some(200.0))),
            Some(mark(Sense::BadNews, Some(200.0))),
            None,
        ]
    );
    assert_eq!(of(Line::Combo(100)), [None]);
    // Which a moment's conditions allow: a break of 100, then of 250.
    let allowed = |broke: u32| -> Vec<bool> {
        let facts = Facts {
            broke_at: Some(broke),
            ..Facts::default()
        };
        v.lines[&line]
            .iter()
            .map(|d| v.meets(line, d, &facts))
            .collect()
    };
    assert_eq!(allowed(100), [false, true, true, true, false, false, true]);
    assert_eq!(allowed(250), [true; 7]);
}
