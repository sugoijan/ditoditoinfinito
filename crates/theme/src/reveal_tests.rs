//! The results' grade revealed on the screen (round AN,
//! `ddi_ui::screens::results_reveal`): where it runs, the skip, the shell told once
//! when the grade lands. On the harness's clock alone.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_ui::screens::data::{CountForm, Counted, GradeReveal, ResultsData, ResultsKind};
use ddi_ui::screens::results::{ActionFn, ResultsActions, ResultsScreen};
use ddi_ui::screens::{DESIGN, Env, sample};
use ddi_ui::testing::Harness;
use ddi_ui::{PointerKind, TextMode};

use crate::Infinito;

/// The screens in the theme (the score box's parts are its).
fn env() -> Env {
    let fold: ddi_ui::dev_widgets::FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    Env::new(Rc::new(Infinito::new()), fold)
}

/// DDI's ladder, an A earned at 86.90 % with a score of 6,123,456.
fn revealed() -> ResultsData {
    let mut d = sample::results();
    d.kind = ResultsKind::Play;
    d.grade = "A".into();
    d.score = "6123456".into();
    d.stats = vec![
        ("Percent".into(), "86.90%".into()),
        ("Accuracy".into(), "88.12%".into()),
        ("Max combo".into(), "310".into()),
    ];
    d.lamp = Some("FULL COMBO".into());
    d.next_grade = Some("S with 12 more".into());
    d.reveal = Some(GradeReveal {
        ladder: ["D", "C", "B", "A", "S", "SS", "SSS", "Absolute Dito"]
            .map(String::from)
            .to_vec(),
        earned: 3,
        shares: vec![0.0, 0.483, 0.690, 0.863, 1.0, 1.0, 1.0, 1.0],
        score: Some(Counted {
            value: 6_123_456.0,
            form: CountForm::Whole,
            at_once: true,
        }),
        stats: vec![
            Some(Counted {
                value: 8_690.0,
                form: CountForm::Hundredths,
                at_once: false,
            }),
            Some(Counted {
                value: 8_812.0,
                form: CountForm::Hundredths,
                at_once: false,
            }),
            None,
        ],
    });
    d
}

type Log = Rc<RefCell<Vec<String>>>;

fn actions(log: &Log) -> ResultsActions {
    let l = |what: &'static str| {
        let log = log.clone();
        Rc::new(move |_: &Env, _: &mut ddi_ui::Cx| log.borrow_mut().push(what.into())) as ActionFn
    };
    ResultsActions {
        retry: Some(l("retry")),
        song_list: Some(l("song list")),
        landed: Some(l("landed")),
        ..ResultsActions::default()
    }
}

fn text(h: &Harness, name: &str) -> String {
    match &h.actor(name).kind {
        ddi_actor::Kind::Text(t) => t.text().to_string(),
        _ => String::new(),
    }
}

fn grade(h: &Harness) -> String {
    text(h, "Grade")
}

/// The grade climbs from D and stops on A; the numbers count with it,
/// never past their values, and are theirs by the end; the lamp and the
/// next letter come in then; the shell is told once, at the stop.
#[test]
fn the_grade_climbs_and_lands() {
    let env = env();
    let state = env.state.clone();
    let log: Log = Rc::default();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(env, revealed(), actions(&log)));
    h.run(0.1);
    assert!(state.borrow().revealing);
    assert_eq!(grade(&h), "D");
    // The score counts from the opening; the percent waits at the
    // grade's floor (D's: 0).
    let first: i64 = text(&h, "Score").parse().unwrap();
    assert!(first > 0 && first < 6_123_456, "{first}");
    assert_eq!(text(&h, "StatValue0"), "0.00%");
    let mut seen = vec![grade(&h)];
    let mut last_score = 0_i64;
    // Whether the reveal still ran when the shell was told.
    let mut told_at: Option<bool> = None;
    for i in 0..400 {
        h.run(1.0 / 60.0);
        let now = 0.1 + f64::from(i + 1) / 60.0;
        let g = grade(&h);
        if seen.last() != Some(&g) {
            seen.push(g);
        }
        let score: i64 = text(&h, "Score").parse().unwrap();
        assert!(score >= last_score && score <= 6_123_456, "{score}");
        last_score = score;
        // The score is the play's by 1.6 s, the grade still climbing and
        // the percent held at its floor.
        if (1.7..1.8).contains(&now) {
            assert_eq!(text(&h, "Score"), "6123456");
            assert!(state.borrow().revealing);
            assert_ne!(text(&h, "StatValue0"), "86.90%");
        }
        // The line waits for the whole reveal: said once A is at rest
        // and every number has finished counting.
        if !log.borrow().is_empty() && told_at.is_none() {
            assert_eq!(grade(&h), "A");
            assert_eq!(text(&h, "StatValue0"), "86.90%");
            told_at = Some(state.borrow().revealing);
        }
    }
    assert_eq!(seen, ["D", "C", "B", "A"]);
    assert_eq!(told_at, Some(false), "told once the reveal is over");
    assert!(!state.borrow().revealing);
    assert_eq!(*log.borrow(), ["landed"]);
    assert_eq!(text(&h, "Score"), "6123456");
    assert_eq!(text(&h, "StatValue0"), "86.90%");
    assert_eq!(text(&h, "StatValue1"), "88.12%");
    assert_eq!(h.actor("Lamp").base_alpha, 1.0);
}

/// Any press shows everything at once and does nothing else; the next
/// does what it does.
#[test]
fn a_press_skips_and_does_nothing_else() {
    for press in ["key", "pad", "tap"] {
        let env = env();
        let state = env.state.clone();
        let log: Log = Rc::default();
        let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.push(ResultsScreen::new(env, revealed(), actions(&log)));
        // Past the settle (presses before it are let go, as ever).
        h.run(0.8);
        assert!(state.borrow().revealing, "{press}");
        assert!(log.borrow().is_empty());
        match press {
            "key" => {
                h.key("Enter", "Enter");
            }
            "pad" => {
                h.pad(ddi_ui::MenuAction::Start, true);
                h.pad(ddi_ui::MenuAction::Start, false);
            }
            _ => {
                h.tap(PointerKind::Mouse, "Retry");
            }
        }
        h.run(0.05);
        assert!(!state.borrow().revealing, "{press}");
        assert_eq!(*log.borrow(), ["landed"], "{press}");
        assert_eq!(grade(&h), "A");
        assert_eq!(text(&h, "Score"), "6123456");
        // The next press does what it does.
        h.key("Enter", "Enter");
        assert_eq!(*log.borrow(), ["landed", "song list"], "{press}");
    }
}

/// Nothing revealed on a replay's or a kept play's results: the grade as
/// it is from the first frame, the shell told at once. (Reduced motion
/// was a case here until 2026-12-14; it keeps the reveal's waits now,
/// [`reduced_motion_keeps_the_waits`].)
#[test]
fn shown_at_once_where_it_is_not_revealed() {
    for case in ["replay", "kept", "none"] {
        let env = env();
        let state = env.state.clone();
        let mut data = revealed();
        match case {
            "replay" => data.kind = ResultsKind::Replay,
            "kept" => data.kind = ResultsKind::Kept,
            _ => data.reveal = None,
        }
        let log: Log = Rc::default();
        let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.push(ResultsScreen::new(env, data, actions(&log)));
        h.run(0.05);
        assert!(!state.borrow().revealing, "{case}");
        assert_eq!(*log.borrow(), ["landed"], "{case}");
        assert_eq!(grade(&h), "A", "{case}");
        assert_eq!(text(&h, "Score"), "6123456", "{case}");
    }
}

/// One frame of the screen as a test reads it: the grade it says, the
/// window's first place's word and height, the percent, the score, the
/// lamp's opacity, whether it reveals, whether the shell was told.
type Seen = (String, String, f32, String, String, f32, bool, bool);

/// The screen's frames at 60 a second for 6 s, under reduced motion or
/// not, a key pressed at `press` (a frame's index) where given.
fn frames(reduced: bool, press: Option<usize>) -> Vec<Seen> {
    let env = env();
    env.reduced_motion.set(reduced);
    let state = env.state.clone();
    let log: Log = Rc::default();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(env, revealed(), actions(&log)));
    (0..360)
        .map(|i| {
            if press == Some(i) {
                h.key("Enter", "Enter");
            }
            h.run(1.0 / 60.0);
            (
                grade(&h),
                text(&h, "WheelA0"),
                h.actor("WheelA0").current().pos[1],
                text(&h, "StatValue0"),
                text(&h, "Score"),
                h.actor("Lamp").base_alpha,
                state.borrow().revealing,
                log.borrow().iter().any(|l| l == "landed"),
            )
        })
        .collect()
}

/// Under reduced motion the reveal keeps its waits (the maintainer,
/// 2026-12-14: "I think reduced motion should have the same waits, just
/// with a non-animated or less animated wheel"): the grade the screen
/// says, the end of the reveal and the shell told, frame for frame as
/// with motion; a press skips it at the same moment; only the drawing
/// differs: the window at rest, a placeholder through the laps and the
/// climb's fastest steps, then each grade of it in place, the percent at
/// each grade's floor
/// and the score at its value without counting, the lamp in at the
/// landing.
#[test]
fn reduced_motion_keeps_the_waits() {
    let (moving, still) = (frames(false, None), frames(true, None));
    let moments = |f: &[Seen]| -> Vec<(String, bool, bool)> {
        f.iter().map(|s| (s.0.clone(), s.6, s.7)).collect()
    };
    assert_eq!(moments(&moving), moments(&still));
    let told = still.iter().position(|s| s.7).expect("told");
    // The best lands about 5 s in, the worst about 2.3 s: A between.
    assert!((120..300).contains(&told), "{told}");
    // Drawn still: the window at rest, the placeholder, then B and A (D
    // and C would stand less than `Reveal.ReducedHold`).
    assert!(still.iter().all(|s| s.2 == 0.0));
    let mut words: Vec<String> = Vec::new();
    for s in still.iter().filter(|s| s.6) {
        if words.last() != Some(&s.1) {
            words.push(s.1.clone());
        }
    }
    assert_eq!(words, ["?", "B", "A"]);
    // The numbers never count: the score at its value from the first
    // frame, the percent changing only with the grade (its floor) or to
    // its value at the landing.
    assert!(still.iter().all(|s| s.4 == "6123456"));
    assert_eq!(still[0].3, "0.00%");
    for w in still.windows(2) {
        if w[0].3 != w[1].3 {
            assert!(w[0].0 != w[1].0 || w[1].3 == "86.90%", "{w:?}");
        }
    }
    assert!(
        moving[..60].iter().any(|s| s.4 != "6123456"),
        "motion counts"
    );
    // The lamp out until the grade lands, in once it is told.
    let landing = still.iter().position(|s| s.5 > 0.0).expect("the lamp");
    assert!(still[..landing].iter().all(|s| s.5 == 0.0) && landing < told);
    assert_eq!(still[told].5, 1.0);
    // A press skips it on the same frame either way.
    let (moving, still) = (frames(false, Some(60)), frames(true, Some(60)));
    assert_eq!(moments(&moving), moments(&still));
    assert!(still[60].7 && !still[59].7 && !still[60].6);
    assert_eq!(still[60].0, "A");
}

/// A top grade of two words lands on two lines, as built.
#[test]
fn a_grade_of_two_words_lands_on_two_lines() {
    let env = env();
    let mut data = revealed();
    data.grade = "Absolute Dito".into();
    if let Some(r) = data.reveal.as_mut() {
        r.earned = 7;
    }
    let log: Log = Rc::default();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(env.clone(), data.clone(), actions(&log)));
    h.run(0.1);
    // On the wheel until it lands: the grade's own place hidden.
    assert_eq!(
        (text(&h, "WheelA0"), text(&h, "WheelB0")),
        ("D".into(), String::new())
    );
    assert!(!h.actor("Grade").visible && !h.actor("Grade2").visible);
    assert!(h.actor("GradeWheel").visible);
    // The best rolls in as one unit on its two lines: both slide
    // together, never zoomed.
    let mut both = Vec::new();
    for _ in 0..400 {
        h.run(1.0 / 60.0);
        if text(&h, "WheelA1") == "Absolute" {
            let (a, b) = (h.actor("WheelA1").current(), h.actor("WheelB1").current());
            assert_eq!(text(&h, "WheelB1"), "Dito");
            assert_eq!((a.pos[0], b.pos[0]), (0.0, 0.0));
            assert!(((b.pos[1] - a.pos[1]) - 2.0 * 0.52 * 64.0 * a.scale[1]).abs() < 0.01);
            both.push((a.pos[1], a.scale[1]));
        }
    }
    assert!(both.len() > 3, "{both:?}");
    assert!(
        both.windows(2).all(|w| w[0].1 == w[1].1),
        "never zoomed: {both:?}"
    );
    assert!(
        both.windows(2).any(|w| w[0].0 != w[1].0),
        "it slides: {both:?}"
    );
    h.run(1.0);
    assert_eq!(*log.borrow(), ["landed"]);
    assert!(h.actor("Grade").visible && h.actor("Grade2").visible);
    assert!(!h.actor("GradeWheel").visible);
    let revealed = (
        grade(&h),
        text(&h, "Grade2"),
        h.actor("Grade").current().pos,
    );
    // As the same results shown at once.
    data.reveal = None;
    let mut at_once = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    at_once.push(ResultsScreen::new(env, data, ResultsActions::default()));
    at_once.run(4.1);
    assert_eq!(revealed.0, "Absolute");
    assert_eq!(revealed.1, "Dito");
    assert_eq!(revealed.2, at_once.actor("Grade").current().pos);
}

/// A room's stage, started and not yet confirmed, of a practice room of
/// one CPU (round SR: its results reveal the grade too).
fn stage() -> (ddi_ui::state::room::SharedRoom, ddi_ui::state::room::StageOrder) {
    use ddi_ui::screens::data::{ChartEntry, Difficulty, SongEntry};
    let room = ddi_ui::state::room::RoomClient::shared(0, 1);
    let song = SongEntry {
        id: "single".into(),
        title: "Single Song".into(),
        charts: vec![ChartEntry {
            style: "dance-single".into(),
            difficulty: Difficulty::Hard,
            meter: 9,
            notes: 300,
            digest: Some(ddi_chart::ChartDigest(0xabc0)),
            ..ChartEntry::default()
        }],
        ..SongEntry::default()
    };
    let order = {
        let mut r = room.borrow_mut();
        r.set_rules_seen(true);
        r.pick(&song, &song.charts[0]).unwrap();
        for job in r.take_load_jobs() {
            r.finish_load(&job, Ok(()));
        }
        r.set_ready(true).unwrap();
        let now = r.now_ms() + 3_000;
        r.tick(now);
        r.take_stage_order().expect("the stage's order")
    };
    (room, order)
}

/// Round SR: a room's stage's results reveal the grade as a play's do,
/// in the same parts (the wheel, the score counting, the lamp), the
/// shell told once as it lands; its standings wait for it.
#[test]
fn a_stages_grade_climbs_and_lands_too() {
    let env = env();
    let state = env.state.clone();
    let log: Log = Rc::default();
    let (room, order) = stage();
    let mut data = revealed();
    data.kind = ResultsKind::Stage;
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ResultsScreen::new(env, data, actions(&log)).with_room(room, order.stage));
    h.run(0.1);
    assert!(state.borrow().revealing);
    assert_eq!(grade(&h), "D");
    assert!(h.actor("GradeWheel").visible);
    let mut seen = vec![grade(&h)];
    for _ in 0..400 {
        h.run(1.0 / 60.0);
        let g = grade(&h);
        if seen.last() != Some(&g) {
            seen.push(g);
        }
    }
    assert_eq!(seen, ["D", "C", "B", "A"]);
    assert_eq!(*log.borrow(), ["landed"]);
    assert_eq!(text(&h, "Score"), "6123456");
    assert_eq!(h.actor("Lamp").base_alpha, 1.0);
    let stage = state.borrow().stage.clone().expect("the standings");
    assert_eq!(stage.reorder, "before", "the room has not confirmed it");
}
