use super::*;

/// An entry raised at `at` for `kind`, said at `at + 0.03` for `length`
/// seconds (voiced `voiced`), on sound `sound`.
fn said(at: f64, kind: &str, voiced: f64, length: f64, sound: SoundId) -> Entry {
    let mut e = Entry::raised(at, kind.into());
    e.line = Some(kind.into());
    e.fate = Fate::Said;
    e.steps.push(Step::Said {
        at: at + 0.03,
        take: 0,
        voiced_end: at + 0.03 + voiced,
        sound_end: at + 0.03 + length,
        sound: sound as usize,
    });
    e
}

fn dropped(at: f64, kind: &str, reason: Reason) -> Entry {
    let mut e = Entry::raised(at, kind.into());
    e.steps.push(Step::Dropped { at, reason });
    e
}

/// The ring keeps the last entries, numbered on; what those let go
/// counted stays in the report's views (the drops, the lines missing or
/// absent), while the lines said are those it still holds.
#[test]
fn the_ring_keeps_the_last_entries_and_the_views_whole() {
    let mut t = Trace::default();
    let gap = || Reason::Cooldown {
        family: "combo_broken".into(),
        until: 0.0,
    };
    t.push(dropped(
        1.0,
        "gameplay ready",
        Reason::NoLine { tried: vec![] },
    ));
    t.push(dropped(
        2.0,
        "gameplay comment good",
        Reason::NotDecoded { tried: vec![] },
    ));
    t.push(dropped(3.0, "gameplay 100 combo", gap()));
    t.push(dropped(
        3.5,
        "gameplay here we go normal",
        Reason::NoRoom {
            start: 0.0,
            by: 0.0,
        },
    ));
    for i in 0..TRACE_ENTRIES {
        t.push(said(
            10.0 + i as f64,
            "gameplay 200 combo",
            0.5,
            1.0,
            i as SoundId,
        ));
    }
    assert_eq!(t.entries().count(), TRACE_ENTRIES);
    assert_eq!(t.next_id(), TRACE_ENTRIES + 4);
    assert_eq!(t.entries().next().map(|e| e.id), Some(4));
    // Let go, still counted: one passed over (no room is not), one
    // missing, one absent.
    assert_eq!(t.dropped(), 1);
    assert_eq!(t.missing(), ["gameplay comment good"]);
    assert_eq!(t.absent(), ["gameplay ready"]);
    assert_eq!(t.spoken().len(), TRACE_ENTRIES);
    assert_eq!(t.ends().len(), TRACE_ENTRIES);
    // Each name once, those let go first.
    t.push(dropped(
        300.0,
        "gameplay ready",
        Reason::NoLine { tried: vec![] },
    ));
    t.push(dropped(
        301.0,
        "evaluation b",
        Reason::NoLine { tried: vec![] },
    ));
    assert_eq!(t.absent(), ["gameplay ready", "evaluation b"]);
    assert_eq!(t.since(TRACE_ENTRIES + 4).count(), 2);
}

/// What is speaking at a time: the line started last whose sound has not
/// ended, its voice or its tail; the line last started or scheduled
/// kept apart (it may start later).
#[test]
fn what_speaks_is_the_last_line_started_whose_sound_goes_on() {
    let mut t = Trace::default();
    assert!(t.speaking_at(0.0).is_none() && t.now_speaking().is_none());
    t.push(said(10.0, "gameplay comment good", 1.5, 2.0, 7));
    t.push(said(11.0, "gameplay 100 combo", 1.0, 1.4, 8));
    // Scheduled ahead (here we go), not yet speaking.
    t.push(said(20.0, "gameplay here we go normal", 1.0, 1.0, 9));
    assert_eq!(t.now_speaking().map(|s| s.sound), Some(9));
    let at = |x: f64| {
        t.speaking_at(x)
            .map(|s| (s.voiced_at(x), s))
            .map(|(v, s)| (s.line, s.entry, v))
    };
    assert_eq!(at(10.5), Some(("gameplay comment good".into(), 0, true)));
    // Over it, the later line; the first's tail under it.
    assert_eq!(at(11.2), Some(("gameplay 100 combo".into(), 1, true)));
    assert_eq!(at(12.2), Some(("gameplay 100 combo".into(), 1, false)));
    assert_eq!(at(13.0), None);
    assert_eq!(
        at(20.5).map(|s| s.0),
        Some("gameplay here we go normal".into())
    );
    assert_eq!(t.last_decision().map(|e| e.id), Some(2));
}

/// `__DDI_DEBUG.announcer.trace`'s entries are plain objects: the
/// director core's names for their parts, a step and a reason by a tag.
#[test]
fn an_entry_is_a_plain_object() {
    let mut t = Trace::default();
    let mut e = said(10.0, "battle survivors 2", 1.0, 1.2, 3);
    e.class = Some(Class::Event);
    e.steps.insert(
        0,
        Step::Waited {
            at: 10.03,
            behind: 0,
            until: None,
        },
    );
    e.fate = Fate::WaitedThenSaid;
    t.push(e);
    t.push(dropped(
        11.0,
        "gameplay 100 combo",
        Reason::Outranked {
            by: 0,
            class: Class::Urgent,
        },
    ));
    let json = serde_json::to_value(t.entries().collect::<Vec<_>>()).unwrap();
    assert_eq!(json[0]["id"], 0);
    assert_eq!(json[0]["kind"], "battle survivors 2");
    assert_eq!(json[0]["line"], "battle survivors 2");
    assert_eq!(json[0]["class"], "event");
    assert_eq!(json[0]["fate"], "waited_then_said");
    assert_eq!(json[0]["steps"][0]["step"], "waited");
    assert_eq!(json[0]["steps"][1]["step"], "said");
    assert_eq!(json[0]["steps"][1]["sound"], 3);
    assert_eq!(json[1]["fate"], "dropped");
    assert_eq!(json[1]["steps"][0]["reason"]["why"], "outranked");
    assert_eq!(json[1]["steps"][0]["reason"]["class"], "urgent");
    let speaking = serde_json::to_value(t.now_speaking()).unwrap();
    assert_eq!(speaking["sound"], 3);
    assert_eq!(speaking["voiced_end"], 11.03);
}

/// Each entry is a record at debug under `ddi::announcer` as it is kept,
/// in a line of its words: lines by folder, numbers, nothing else.
#[test]
fn each_entry_is_a_debug_record_of_its_words() {
    let cap = ddi_log::testing::capture("ddi::announcer=debug");
    let mut t = Trace::default();
    t.push(said(10.0, "gameplay 100 combo", 1.0, 1.4, 8));
    t.push(dropped(
        10.5,
        "gameplay combo stopped",
        Reason::Cooldown {
            family: "combo_broken".into(),
            until: 12.0,
        },
    ));
    let records = cap.records();
    assert_eq!(records.len(), 2, "{records:#?}");
    let words: Vec<String> = records
        .iter()
        .map(|r| {
            assert_eq!(
                (r.level, r.target.as_ref()),
                (ddi_log::Level::Debug, "ddi::announcer")
            );
            assert_eq!(r.message, "an announcer's moment");
            ddi_log::testing::text(r, "entry").unwrap()
        })
        .collect();
    assert_eq!(
        words,
        [
            "#0 at 10.000 gameplay 100 combo: Said at 10.03 (take 1, sound 8): its voice to 11.03, its sound to 11.43.",
            "#1 at 10.500 gameplay combo stopped: Dropped at 10.50: its family \"combo_broken\" cools down until 12.00.",
        ]
    );
}

/// A folder the game does not know is never written as it is.
#[test]
fn a_line_the_game_does_not_know_is_another_line() {
    let e = said(1.0, "My Secret Folder", 1.0, 1.0, 1);
    let w = e.words();
    assert!(!w.contains("Secret"), "{w}");
    assert!(w.contains("another line"), "{w}");
}

/// An entry holding every step the trace keeps, serialized as the
/// debug state and desktop's records have it, and in words (cleanup 7's
/// pin, byte for byte).
#[test]
fn an_entry_of_every_step_serializes_as_it_did() {
    let mut e = Entry::raised(1.5, "gameplay comment hot".into());
    e.id = 7;
    e.class = Some(Class::Remark);
    e.sense = Some(Sense::BadNews);
    e.line = Some("gameplay comment good".into());
    e.until = Some(9.25);
    e.subject = Some(3);
    e.fate = Fate::SaidThenCut;
    e.steps = vec![
        Step::Lowered {
            from: Class::Urgent,
            to: Class::Remark,
        },
        Step::ClassRaised {
            from: Class::Remark,
            to: Class::Event,
        },
        Step::SenseSet {
            from: Sense::Praise,
            to: Sense::BadNews,
            take: true,
        },
        Step::FellBack {
            wanted: "gameplay comment hot".into(),
            said: "gameplay comment good".into(),
        },
        Step::Waited {
            at: 1.5,
            behind: 6,
            until: Some(2.0),
        },
        Step::Held {
            at: 1.6,
            why: ddi_voice_director::Hold::Between {
                by: 5,
                at: 1.0,
                changed: true,
            },
            until: 2.5,
        },
        Step::Said {
            at: 2.5,
            take: 2,
            voiced_end: 3.0,
            sound_end: 3.75,
            sound: 4_000_000_000,
        },
        Step::Cut {
            at: 2.75,
            by: 8,
            fade: 0.125,
            shape: Shape::EqualPower,
            rule: CutRule::Table,
            next: 2.875,
        },
        Step::Dropped {
            at: 4.0,
            reason: Reason::NoLine {
                tried: vec!["gameplay comment hot".into()],
            },
        },
        Step::Noted { at: 4.5 },
        Step::Heard {
            at: 5.0,
            until: 5.5,
        },
    ];
    assert_eq!(
        serde_json::to_string(&e).unwrap(),
        concat!(
            r#"{"id":7,"at":1.5,"kind":"gameplay comment hot","class":"remark","sense":"bad_news","line":"gameplay comment good","until":9.25,"subject":3,"steps":[{"step":"lowered","from":"urgent","to":"remark"},{"step":"class_raised","from":"remark","to":"event"},{"step":"sense_set","from":"praise","to":"bad_news","take":true},{"step":"fell_back","wanted":"gameplay comment hot","said":"gameplay comment good"},{"#,
            r#""step":"waited","at":1.5,"behind":6,"until":2.0},{"step":"held","at":1.6,"why":{"rule":"between","by":5,"at":1.0,"changed":true},"until":2.5},{"step":"said","at":2.5,"take":2,"voiced_end":3.0,"sound_end":3.75,"sound":4000000000},{"step":"cut","at":2.75,"by":8,"fade":0.125,"shape":"equal_power","rule":"table","next":2.875},{"step":"dropped","at":4.0,"reason":{"why":"no_line","tried":["gameplay comment hot"]}},{"step":"noted","at":4.5},{"step":"heard","at":5.0,"until":5.5}],"fate":"said_then_cut"}"#
        )
    );
    assert_eq!(
        e.words(),
        concat!(
            "#7 at 1.500 gameplay comment hot (until 9.250): ",
            "The pack makes this line Remark instead of Urgent (O16). ",
            "The pack makes this line Event instead of Remark (O16, decided 2026-12-15: a pack may raise a line's class too; the studio warns of it). ",
            "The pack gives this take the sense bad news instead of praise (O3, decided 2026-12-15: any sense; the studio warns of a sense other than a praise line's take made neutral). ",
            "The pack has no \"gameplay comment hot\"; its fallback \"gameplay comment good\" is said instead. ",
            "At 1.50, #6 (unknown) was speaking: a new Remark waits for its voiced end, still worth saying until 2.00. ",
            "At 1.60 held back: the last remark, #5, started at 1.00 in another state (the spacing between remarks); looked at again at 2.50. ",
            "Said at 2.50 (take 3, sound 4000000000): its voice to 3.00, its sound to 3.75. ",
            "Cut at 2.75 by #8: the table cuts a Remark line for a new unknown; faded over 125 ms (equal-power); the next line starts as the fade ends. ",
            "Dropped at 4.00: the pack has none of \"gameplay comment hot\". ",
            "Noted at 4.50, never said itself: a mistake's marker, which may draw the retort. ",
            "Decided at 5.00, it lets the praise be heard first: it cuts in at 5.50, once the rules' part of the praise's voice is heard (round S3c).",
        )
    );
}

/// Round S9: a rough remark dropped as said already in its stretch, as
/// the debug state and the records have it, and in words.
#[test]
fn a_remark_said_this_stretch_already_is_said_so() {
    let mut e = Entry::raised(40.0, "gameplay remark rough".into());
    e.id = 9;
    e.subject = Some(2);
    e.fate = Fate::Dropped;
    e.steps = vec![Step::Dropped {
        at: 40.0,
        reason: Reason::SaidThisStretch { by: 4 },
    }];
    let json = serde_json::to_string(&e).unwrap();
    assert!(
        json.contains(
            r#"{"step":"dropped","at":40.0,"reason":{"why":"said_this_stretch","by":4}}"#
        ),
        "{json}"
    );
    assert!(
        e.words().ends_with(
            "Dropped at 40.00: already said this stretch, by #4: said once in each stretch of its form (2.14 item 28, decided 2026-12-18)."
        ),
        "{}",
        e.words()
    );
}

/// Round S10: a moment of a kind the level leaves out (plan section
/// 2.24), as the debug state and the records have it, and in words.
#[test]
fn a_kind_the_level_leaves_out_is_said_so() {
    let mut e = Entry::raised(40.0, "gameplay spot clean".into());
    e.id = 3;
    e.fate = Fate::Dropped;
    e.steps = vec![Step::Dropped {
        at: 40.0,
        reason: Reason::LeftOut {
            level: ddi_voice_director::Level::Sparse,
        },
    }];
    let json = serde_json::to_string(&e).unwrap();
    assert!(
        json.contains(
            r#"{"step":"dropped","at":40.0,"reason":{"why":"left_out","level":"sparse"}}"#
        ),
        "{json}"
    );
    assert!(
        e.words().ends_with("Dropped at 40.00: left out at Sparse."),
        "{}",
        e.words()
    );
}

/// Round S9B: spot ahead's aim, as the debug state and the records have
/// it, and in words: four beats there, the least or the most where the
/// beats gave less or more.
#[test]
fn spot_ahead_s_aim_is_said_in_its_trace() {
    let mut e = Entry::raised(40.0, "gameplay spot ahead".into());
    e.id = 3;
    e.until = Some(42.5);
    let aimed = |before: f64, beats: f64| Step::Aimed {
        end: 44.0 - before,
        before,
        beats,
    };
    e.steps = vec![aimed(1.6, 1.6)];
    let json = serde_json::to_string(&e).unwrap();
    assert!(
        json.contains(r#"{"step":"aimed","end":42.4,"before":1.6,"beats":1.6}"#),
        "{json}"
    );
    assert_eq!(
        e.words(),
        "#3 at 40.000 gameplay spot ahead (until 42.500): Raised for its voice, said at once, to end at 42.40: 1.60 s before where it must have ended (the beats counted there take 1.60 s)."
    );
    e.steps = vec![aimed(2.0, 2.8)];
    assert!(
        e.words()
            .ends_with("(the beats counted there take 2.80 s, kept to the most, 2.00 s)."),
        "{}",
        e.words()
    );
    e.steps = vec![aimed(1.0, 0.8)];
    assert!(
        e.words()
            .ends_with("(the beats counted there take 0.80 s, kept to the least, 1.00 s)."),
        "{}",
        e.words()
    );
}
