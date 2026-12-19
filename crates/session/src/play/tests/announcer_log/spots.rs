//! The trouble spots in play (plan `announcer-revamp`, section 2.5, C3;
//! step 6, round S6b): a spot played through clean says its line at its
//! end (the first time's where no kept play went through it clean, else
//! spot clean); one gone wrong says nothing; spot ahead only where the
//! voice has it and its take ends before the spot's first note; the play's
//! log keeps their moments in its form of before, and a replay, with no
//! outlook, says them again from it.

use super::*;
use ddi_chart::Tick;
use ddi_ui::state::history::spots::{Span, Trouble};

/// Beatucada's chart the plays here are of (its Hard).
const CHART: usize = 3;

/// A spot of two four-beat parts from the step halfway through the
/// chart (`first`: never gone through clean before), and that chart's
/// tap-like steps' song seconds in it.
fn spot(first: bool, beats: i64) -> (Trouble, Vec<f64>) {
    let song = bundled("beatucada");
    let settings = voiced();
    let config = SessionConfig::from_settings(&settings, false, None);
    let (rules, options) = config.player_spec(&song, CHART, &settings).unwrap();
    let p = ddi_engine::player::Player::new(&song, CHART, rules.fresh(), options);
    let mut steps: Vec<(Tick, f64)> = p
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable && n.note.kind.is_tap_like())
        .map(|n| (n.note.tick, n.seconds))
        .collect();
    steps.sort_by(|a, b| a.1.total_cmp(&b.1));
    let from = steps[steps.len() / 2].0;
    let to = Tick(from.0 + beats * 48);
    let inside = steps
        .iter()
        .filter(|s| s.0 >= from && s.0 < to)
        .map(|s| s.1)
        .collect();
    let trouble = Trouble {
        floor: ddi_engine::rules::Judgement::W5,
        spans: [
            Some(Span {
                from,
                first_note: from,
                to,
                first_time: first,
            }),
            None,
            None,
        ],
    };
    (trouble, inside)
}

/// A play of [`CHART`], every step pressed but `missed`, with `trouble`
/// staged as its outlook would hand it.
fn played(trouble: Trouble, missed: &[f64]) -> Played {
    play(CHART, &voiced(), true, &[], |c| {
        c.staging = Some(Staging {
            touches: missed
                .iter()
                .map(|&m| Touch::miss(m - 0.01, m + 0.01))
                .collect(),
            spots: Some(trouble),
            ..Staging::default()
        })
    })
}

/// [`played`] of beatucada's `chart` under `settings` (the voice's,
/// with another Song ending).
fn played_with(chart: usize, settings: &Settings, trouble: Trouble, missed: &[f64]) -> Played {
    play(chart, settings, true, &[], |c| {
        c.staging = Some(Staging {
            touches: missed
                .iter()
                .map(|&m| Touch::miss(m - 0.01, m + 0.01))
                .collect(),
            spots: Some(trouble),
            ..Staging::default()
        })
    })
}

/// Beatucada's `chart`'s player: its tap-like steps (tick and song
/// second, in order), and the seconds a step can still be missed after
/// its time.
fn steps_and_miss_window(chart: usize) -> (Vec<(Tick, f64)>, f64, ddi_engine::player::Player) {
    let song = bundled("beatucada");
    let settings = voiced();
    let config = SessionConfig::from_settings(&settings, false, None);
    let (rules, options) = config.player_spec(&song, chart, &settings).unwrap();
    let p = ddi_engine::player::Player::new(&song, chart, rules.fresh(), options);
    let mut steps: Vec<(Tick, f64)> = p
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable && n.note.kind.is_tap_like())
        .map(|n| (n.note.tick, n.seconds))
        .collect();
    steps.sort_by(|a, b| a.1.total_cmp(&b.1));
    let miss = p.ruleset().judge.miss_after();
    (steps, miss, p)
}

fn count(said: &[String], folder: &str) -> usize {
    said.iter().filter(|f| *f == folder).count()
}

/// Clean, a spot says spot clean once at its end; never gone through
/// clean before, spot clean first; a step missed inside it, nothing (and
/// a miss elsewhere does not take it away).
#[test]
fn a_spot_played_clean_says_so_and_one_gone_wrong_says_nothing() {
    let (trouble, inside) = spot(false, 8);
    assert!(inside.len() >= 4, "{inside:?}");
    let clean = played(trouble, &[]);
    assert_eq!(
        count(&clean.said, "gameplay spot clean"),
        1,
        "{:?}",
        clean.said
    );
    assert_eq!(count(&clean.said, "gameplay spot clean first"), 0);
    let log = log_of(&clean);
    let moment = log
        .moments
        .iter()
        .find(|m| m.kind == "spot_clean")
        .expect("its moment");
    // Said at the spot's end, once its last step could be missed no more.
    let last = *inside.last().unwrap();
    let at = clean.heard[log
        .lines
        .iter()
        .position(|l| log.moments[l.moment as usize].kind == "spot_clean")
        .unwrap()]
    .1;
    assert!(at > last && at < last + 2.0, "{at} {last} {moment:?}");
    let first = played(spot(true, 8).0, &[]);
    assert_eq!(
        count(&first.said, "gameplay spot clean first"),
        1,
        "{:?}",
        first.said
    );
    assert_eq!(count(&first.said, "gameplay spot clean"), 0);
    let wrong = played(trouble, &[inside[2]]);
    assert!(
        !wrong
            .said
            .iter()
            .any(|f| f.starts_with("gameplay spot clean")),
        "{:?}",
        wrong.said
    );
    assert!(
        !log_of(&wrong)
            .moments
            .iter()
            .any(|m| m.kind.starts_with("spot_clean"))
    );
    // A step missed before the spot leaves it clean.
    let (_, before) = spot(false, 8);
    let early = before[0] - 4.0;
    let elsewhere = played(trouble, &[early]);
    assert_eq!(
        count(&elsewhere.said, "gameplay spot clean"),
        1,
        "{:?}",
        elsewhere.said
    );
}

/// Spot ahead (O7: supported, silent): no moment where the voice lacks
/// the line (every bundled announcer: their plays' logs stay as they
/// were); with it, said before the spot's first step, its voice ending
/// before it; a take of six seconds raised the earlier for it (round
/// S9B: before, raised 4 s ahead, it was dropped for want of time).
#[test]
fn spot_ahead_is_said_only_where_the_voice_has_it_and_it_ends_in_time() {
    let (trouble, inside) = spot(false, 8);
    let first_step = inside[0];
    // Without the line: no moment at all.
    let without = || {
        let mut lacking = crate::announcer::Voice::default();
        for line in Line::all()
            .into_iter()
            .filter(|l| crate::announcer::speaks(*l) && *l != Line::SpotAhead)
        {
            lacking.expect([line]);
            lacking.add(line, 0.8);
        }
        Rc::new(RefCell::new(lacking))
    };
    let song = bundled("beatucada");
    let run_with = |voice: SharedVoice<f64>| {
        let clock: Clock = Rc::new(RefCell::new(100.0));
        let mut config = SessionConfig::from_settings(&voiced(), true, None);
        config.seed = 7;
        config.staging = Some(Staging {
            spots: Some(trouble),
            ..Staging::default()
        });
        let mut s = PlaySession::start(
            &song,
            CHART,
            &voiced(),
            config,
            FakeAudio::new(&clock, 0.0),
            110.0,
            FakeInputs::new(&clock),
        )
        .unwrap();
        s.set_voice(voice);
        s.announcer.keep_log();
        run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
        s
    };
    let s = run_with(without());
    assert!(
        !s.announcer_trace()
            .entries()
            .any(|e| e.kind == "gameplay spot ahead"),
    );
    // With it: said, ending before the spot's first step.
    let s = run_with(play_voice());
    let ahead: Vec<_> = s
        .announcer_trace()
        .entries()
        .filter(|e| e.kind == "gameplay spot ahead")
        .collect();
    assert_eq!(ahead.len(), 1);
    assert!(ahead[0].dropped().is_none(), "{:?}", ahead[0].steps);
    let said: Vec<(String, f64)> = s.announcer_trace().spoken();
    let (_, at) = said
        .iter()
        .find(|(f, _)| f == "gameplay spot ahead")
        .expect("said");
    let at = s.timing.song_at(*at);
    assert!(
        at < first_step && at > first_step - crate::announcer::spots::AIM_MOST - 1.5,
        "{at} {first_step}"
    );
    // A take of six seconds: raised six seconds earlier than its aim,
    // said whole, its voice ending at the aim (a frame after at most).
    let long = voice(
        Made::Play {
            id: KEY.into(),
            choice: "en".into(),
            seed: 7,
        },
        Some(Line::SpotAhead),
        6.0,
    );
    let s = run_with(long);
    let ahead: Vec<_> = s
        .announcer_trace()
        .entries()
        .filter(|e| e.kind == "gameplay spot ahead")
        .collect();
    assert_eq!(ahead.len(), 1);
    let aim = ahead[0].steps.iter().find_map(|st| match *st {
        ddi_voice_director::Step::Aimed { end, .. } => Some(end),
        _ => None,
    });
    let said = ahead[0].speaking().expect("said");
    let aim = aim.expect("its aim noted");
    assert!(
        said.voiced_end >= aim && said.voiced_end < aim + 1.0 / 60.0,
        "{:?}",
        ahead[0].steps
    );
    assert!(said.voiced_end - said.start > 5.0, "said whole: {said:?}");
}

/// Our own announcer as the game reads it from `assets/announcers/`,
/// resolved in English with a value `on` stored for its old Extra lines
/// switch (round S6c, gone in round R5D; `None`: none stored, the
/// Language alone).
fn clank(on: Option<bool>) -> ddi_library::announcer::Kept {
    use ddi_library::announcer::{BUILT_IN_FOLDER, find_announcers, pool, script};
    use ddi_noteskin::params::{Value, Values};
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/announcers");
    let mut listed = Vec::new();
    let mut walk = vec![root.join(BUILT_IN_FOLDER)];
    while let Some(dir) = walk.pop() {
        for e in std::fs::read_dir(&dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk.push(p);
            } else {
                let rel = p
                    .strip_prefix(&root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                listed.push((rel, 1u64));
            }
        }
    }
    let a = &find_announcers(&listed, "root").announcers[0];
    let read = |name: &str| std::fs::read_to_string(root.join(BUILT_IN_FOLDER).join(name)).ok();
    let kept = ddi_library::announcer::Kept {
        ini: read(pool::DECLARATION),
        script: read(script::SCRIPT),
        ..a.kept()
    };
    let mut values = Values::from([(pool::LANGUAGE.to_string(), Value::Text("en".into()))]);
    if let Some(on) = on {
        values.insert("ExtraLines".into(), Value::Bool(on));
    }
    kept.resolve(&values, "en")
}

/// Round R5D (**proposed**, the maintainer's lean of 2026-12-18): our
/// own announcer's spot ahead is one of its main lines: a play with a
/// spot says one before it, ending in time, with no switch; a value
/// stored for its old Extra lines switch (round S6c), on or off, reads
/// and changes nothing.
#[test]
fn our_announcer_says_spot_ahead_whatever_its_old_switch_stored() {
    let (trouble, inside) = spot(false, 8);
    let first_step = inside[0];
    let song = bundled("beatucada");
    let voice_of = |kept: &ddi_library::announcer::Kept| -> SharedVoice<f64> {
        let mut v = crate::announcer::Voice::default();
        let mut bags = crate::announcer::Shuffles::new(7);
        for (line, files) in crate::announcer::wanted(kept, 2000, true, &mut bags) {
            v.expect([line]);
            for f in files {
                // Each take 1 s long, as Clank's spot ahead takes are
                // about.
                v.add_take(
                    line,
                    TakeId::of(f.as_str(), f.as_str().as_bytes()),
                    1.0,
                    0.0,
                );
            }
        }
        v.set_made(Made::Play {
            id: ddi_library::announcer::BUILT_IN.into(),
            choice: "en".into(),
            seed: 7,
        });
        Rc::new(RefCell::new(v))
    };
    let run_with = |voice: SharedVoice<f64>| {
        let clock: Clock = Rc::new(RefCell::new(100.0));
        let mut config = SessionConfig::from_settings(&voiced(), true, None);
        config.seed = 7;
        config.staging = Some(Staging {
            spots: Some(trouble),
            ..Staging::default()
        });
        let mut s = PlaySession::start(
            &song,
            CHART,
            &voiced(),
            config,
            FakeAudio::new(&clock, 0.0),
            110.0,
            FakeInputs::new(&clock),
        )
        .unwrap();
        s.set_voice(voice);
        run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
        s
    };
    let ahead = Line::SpotAhead.folder();
    let plain = clank(None);
    for on in [None, Some(false), Some(true)] {
        let kept = clank(on);
        assert_eq!(kept, plain, "{on:?}: the stray value changes nothing");
        assert_eq!(
            kept.lines.get(&ahead).map(Vec::len),
            Some(2),
            "{on:?}: its two English takes"
        );
        let s = run_with(voice_of(&kept));
        let said = s.announcer_trace().spoken();
        let (_, at) = said
            .iter()
            .find(|(f, _)| *f == ahead)
            .unwrap_or_else(|| panic!("{on:?}: said"));
        let at = s.timing.song_at(*at);
        assert!(
            at < first_step - 1.0 && at > first_step - crate::announcer::spots::AIM_MOST - 1.5,
            "{on:?}: {at} {first_step}"
        );
    }
}

/// A play's spots' lines are kept in its log in the form of before (a
/// moment of a kind, its line), and its replay, which has no outlook (no
/// spots of its own), says them again: as stored, and told again by the
/// director of the day.
#[test]
fn a_play_s_spot_lines_replay_from_its_log_with_no_outlook() {
    let p = played(spot(true, 8).0, &[]);
    assert_eq!(
        count(&p.said, "gameplay spot clean first"),
        1,
        "{:?}",
        p.said
    );
    let log = log_of(&p);
    assert_eq!(AnnouncerLog::unpack(&log.pack()).as_ref(), Some(&log));
    // Spot ahead among them (round S9B: aimed at its voice's end).
    let ahead = p
        .said
        .iter()
        .position(|f| f == "gameplay spot ahead")
        .expect("spot ahead said");
    for made in [Made::Stored, Made::Seeded] {
        let name = format!("{made:?}");
        let (heard, said, s) = replay(&p, |_| {}, Some(voice(made, None, 0.0)), &voiced(), 0.0);
        assert_eq!(said, p.said, "{name}");
        assert!(s.announcer.spots().is_none());
        // Where the play said it, to the frame.
        assert!(
            (heard[ahead].1 - p.heard[ahead].1).abs() < 1e-6,
            "{name}: {:?} {:?}",
            heard[ahead],
            p.heard[ahead]
        );
    }
}

/// The spots reach a play of one's own from its outlook (never from an
/// autoplay's, which has none of the player's), placed on the play's own
/// clock under a song offset: the steps pressed as the chart has them
/// make it clean.
#[test]
fn a_play_of_one_s_own_takes_its_spots_from_the_outlook() {
    let (trouble, inside) = spot(false, 8);
    let song = bundled("beatucada");
    let settings = voiced();
    let config = SessionConfig::from_settings(&settings, false, None);
    let (rules, options) = config.player_spec(&song, CHART, &settings).unwrap();
    let p = ddi_engine::player::Player::new(&song, CHART, rules.fresh(), options);
    let script = ddi_engine::autoplay::script(p.judge().notes(), 0.0);
    let layout = song.layout_of(&song.charts[CHART]).unwrap();
    let host_of = |t: f64| 100.0 + START_LOOKAHEAD + t;
    let mut keys: Vec<(f64, String, bool)> = Vec::new();
    for press in &script {
        let key = layout.lanes[press.lane as usize].default_keys[0].clone();
        keys.push((host_of(press.press), key.clone(), true));
        keys.push((host_of(press.release.max(press.press + 0.03)), key, false));
    }
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    let keys: Vec<(f64, &str, bool)> = keys.iter().map(|(t, k, p)| (*t, k.as_str(), *p)).collect();
    let outlook = crate::announcer::Outlook {
        spots: Some(trouble),
        ..crate::announcer::Outlook::default()
    };
    let own = play(CHART, &settings, false, &keys, |c| {
        c.outlook = Some(outlook)
    });
    assert_eq!(count(&own.said, "gameplay spot clean"), 1, "{:?}", own.said);
    let auto = play(CHART, &settings, true, &[], |c| c.outlook = Some(outlook));
    assert_eq!(
        count(&auto.said, "gameplay spot clean"),
        0,
        "{:?}",
        auto.said
    );
    // On the play's own clock under a song offset (the notes moved later,
    // as the shells move them, `song_shift`): the span holds the steps it
    // was made of, moved with them.
    let shift = 0.25;
    let mut settings = settings;
    settings.set_song_offset("beatucada", shift);
    assert_eq!(
        crate::play::song_shift(&settings, "beatucada", None, false),
        shift
    );
    let shifted = song.shifted(shift);
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&settings, false, None);
    config.outlook = Some(outlook);
    let mut inputs = FakeInputs::new(&clock);
    for &(at, code, pressed) in &keys {
        inputs.key(at + shift, code, pressed);
    }
    let s = PlaySession::start(
        &shifted,
        CHART,
        &settings,
        config,
        FakeAudio::new(&clock, 0.0),
        110.0,
        inputs,
    )
    .unwrap();
    let spans = s.announcer.spots().expect("its spots").spans();
    let (from, to, first, erred) = spans[0];
    assert!(!erred);
    let moved: Vec<f64> = inside.iter().map(|t| t + shift).collect();
    assert!((first - moved[0]).abs() < 1e-9 && (from - moved[0]).abs() < 1e-9);
    assert!(moved.iter().all(|&t| t >= from && t < to));
}

/// A spot's clean line due as the combo reaches 100: the director's
/// classes and spacing decide between them (nothing added for the spots):
/// both are said, the milestone first.
#[test]
fn a_spot_clean_due_with_a_milestone_is_decided_by_the_core_rules() {
    let (hundred, _) = hundred_and_next(CHART, &voiced());
    // A spot of one part whose last step is the hundredth.
    let (base, _) = spot(false, 4);
    let song = bundled("beatucada");
    let settings = voiced();
    let config = SessionConfig::from_settings(&settings, false, None);
    let (rules, options) = config.player_spec(&song, CHART, &settings).unwrap();
    let p = ddi_engine::player::Player::new(&song, CHART, rules.fresh(), options);
    let note = p
        .judge()
        .notes()
        .iter()
        .find(|n| n.judgeable && (n.seconds - hundred).abs() < 1e-6)
        .expect("the hundredth step");
    let to = Tick(note.note.tick.0 + 1);
    let from = Tick((to.0 - 4 * 48).max(0));
    let mut trouble = base;
    trouble.spans[0] = Some(Span {
        from,
        first_note: from,
        to,
        first_time: false,
    });
    let p = played(trouble, &[]);
    let log = log_of(&p);
    let kinds: Vec<&str> = log
        .moments
        .iter()
        .filter(|m| m.kind == "spot_clean" || m.kind == "milestone")
        .map(|m| m.kind.as_str())
        .collect();
    assert!(kinds.contains(&"spot_clean"), "{kinds:?}");
    // Today's rules: the milestone first, the spot's praise waiting
    // behind it inside its window (an Event's 1.5 s), one after the other.
    let at = |f: &str| p.said.iter().position(|s| s == f);
    let (combo, clean) = (at("gameplay 100 combo"), at("gameplay spot clean"));
    assert!(combo.is_some() && clean.is_some(), "{:?}", p.said);
    assert!(combo < clean, "{:?}", p.said);
}

/// Review 5 (model-and-spots M1): a spot's line is due once its last
/// step can no longer be missed (its time plus the miss window, plan
/// `announcer-revamp`, section 2.16, step 6), not at the end of its last
/// four-beat part.
#[test]
fn a_spots_line_is_due_once_its_last_step_can_no_longer_be_missed() {
    let (steps, miss, p) = steps_and_miss_window(CHART);
    let timing = p.timing();
    // A spot from the step halfway through, its end well past its last
    // step's window.
    let from = steps[steps.len() / 2].0;
    let (to, last) = (4..=16)
        .filter_map(|beats| {
            let to = Tick(from.0 + beats * 48);
            let last = steps
                .iter()
                .filter(|s| s.0 >= from && s.0 < to)
                .map(|s| s.1)
                .next_back()?;
            (timing.seconds_at(to) > last + miss + 0.5).then_some((to, last))
        })
        .next()
        .expect("a spot ending well after its last step");
    let trouble = Trouble {
        floor: ddi_engine::rules::Judgement::W5,
        spans: [
            Some(Span {
                from,
                first_note: from,
                to,
                first_time: false,
            }),
            None,
            None,
        ],
    };
    let clean = played(trouble, &[]);
    let log = log_of(&clean);
    let moment = log
        .moments
        .iter()
        .find(|m| m.kind == "spot_clean")
        .expect("its moment");
    // Raised in the frame its window closes as judged (the judge runs
    // `JUDGE_LAG` behind the clock), a frame and the voice's lead at most
    // after it.
    let due = last + miss + ddi_engine::player::JUDGE_LAG;
    assert!(
        moment.at >= due - 0.02 && moment.at < due + 0.25,
        "raised at {} where its last step's window closes at {due} (its end {})",
        moment.at,
        timing.seconds_at(to)
    );
    // Its last step missed: nothing (the miss is known before the line).
    let wrong = played(trouble, &[last]);
    assert!(
        !log_of(&wrong)
            .moments
            .iter()
            .any(|m| m.kind.starts_with("spot_clean")),
        "{:?}",
        wrong.said
    );
}

/// Review 5 (model-and-spots M1): a spot that holds the chart's last
/// step is told by the play's end at the latest, under each Song ending:
/// played clean, its line's moment is raised; a step of it missed,
/// nothing. On a chart whose last step ends well before its four-beat
/// part does.
#[test]
fn a_spot_holding_the_charts_last_step_is_told_by_the_plays_end() {
    // Its parts as the spots cut them: four beats from tick 0.
    let part = 4 * 48;
    let (chart, steps, to) = (0..5)
        .find_map(|chart| {
            let (steps, miss, p) = steps_and_miss_window(chart);
            let last = steps.last()?.0;
            let to = Tick((last.0 / part + 1) * part);
            let end = p
                .judge()
                .notes()
                .iter()
                .filter(|n| n.judgeable)
                .map(|n| n.end_seconds)
                .fold(0.0, f64::max);
            (p.timing().seconds_at(to) > end + miss + 0.5).then_some((chart, steps, to))
        })
        .expect("a chart ending well before its last part");
    let from = Tick(to.0 - 4 * part);
    let inside: Vec<f64> = steps
        .iter()
        .filter(|s| s.0 >= from && s.0 < to)
        .map(|s| s.1)
        .collect();
    assert!(inside.len() >= 2, "{inside:?}");
    let trouble = Trouble {
        floor: ddi_engine::rules::Judgement::W5,
        spans: [
            Some(Span {
                from,
                first_note: from,
                to,
                first_time: true,
            }),
            None,
            None,
        ],
    };
    for (name, settings) in [
        ("after the last note", voiced()),
        (
            "after the last note with a fade",
            Settings {
                song_end_fade: 3.0,
                ..voiced()
            },
        ),
        (
            "when the music ends",
            Settings {
                song_ending: ddi_ui::state::settings::SongEnding::MusicEnds,
                ..voiced()
            },
        ),
    ] {
        let clean = played_with(chart, &settings, trouble, &[]);
        let raised: Vec<String> = log_of(&clean)
            .moments
            .into_iter()
            .map(|m| m.kind)
            .filter(|k| k.starts_with("spot_clean"))
            .collect();
        assert_eq!(raised, ["spot_clean_first"], "{name}: {:?}", clean.said);
        let wrong = played_with(chart, &settings, trouble, &[inside[inside.len() - 1]]);
        assert!(
            !log_of(&wrong)
                .moments
                .iter()
                .any(|m| m.kind.starts_with("spot_clean")),
            "{name}: {:?}",
            wrong.said
        );
    }
}

/// Round S9B (the maintainer's of 2026-12-19): a mistake after the spot's
/// clean line, while it is said or just after its voice ends within the
/// retort's window, draws no retort: the line is about the spot cleared,
/// which the mistake does not take back. It is told as with no praise
/// before it: the combo stopped, which cuts the clean line where it still
/// speaks (an urgent line over an event, as the classes say).
#[test]
fn a_mistake_after_a_spot_s_clean_line_draws_no_retort() {
    let (trouble, _) = spot(false, 8);
    let clean = played(trouble, &[]);
    let log = log_of(&clean);
    let i = log
        .lines
        .iter()
        .position(|l| log.moments[l.moment as usize].kind == "spot_clean")
        .expect("spot clean said");
    let (length, start, _) = clean.heard[i];
    // Its voice's end: its take's length less its tail ([`voice`]: a
    // quarter second on every third line).
    let n = crate::announcer::play_lines()
        .position(|l| l == Line::SpotClean)
        .unwrap();
    let end = start + length - if n % 3 == 0 { 0.25 } else { 0.0 };
    // A step missed is known once its window has closed, as judged.
    let (steps, miss, _) = steps_and_miss_window(CHART);
    let known = miss + ddi_engine::player::JUDGE_LAG;
    let window = crate::announcer::rules().retort.window;
    let step_in = |from: f64, to: f64| {
        steps
            .iter()
            .map(|s| s.1)
            .find(|&s| s + known > from && s + known < to)
    };
    let while_said = step_in(start + 0.3, end - 0.1).expect("a step while it is said");
    let after = step_in(end + 0.02, end + window - 0.02).expect("a step just after it");
    let mut retorted = Vec::new();
    for (name, miss) in [("while it is said", while_said), ("just after it", after)] {
        let p = played(trouble, &[miss]);
        assert!(
            p.said.iter().any(|f| f == "gameplay spot clean"),
            "{name}: {:?}",
            p.said
        );
        if p.said.iter().any(|f| f == "gameplay retort") {
            retorted.push((name, p.said));
            continue;
        }
        assert!(
            p.said.iter().any(|f| f == "gameplay combo stopped"),
            "{name}: {:?}",
            p.said
        );
    }
    assert!(retorted.is_empty(), "{retorted:#?}");
}

