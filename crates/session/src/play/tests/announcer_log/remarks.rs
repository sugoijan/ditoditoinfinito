//! The announcer's experimental remarks (round E5b, every choice
//! PROPOSED): what a play's remarks are read against is decided once as
//! it begins, by part (`evaluation-hybrid-v0`, `evaluation-by-part-v0`)
//! only in a Freeplay play of a person's own under DDI with its remarks
//! said, at 1x as written, with a usual and the chart's expectation at
//! hand; every other play reads today's bands from its start to its end.
//! The record keeps the rule where another than today's was chosen, and
//! nothing new where today's was; a replay says the play's lines whatever
//! the choice is now.

use super::*;
use crate::announcer::evaluation::{AnnouncerRemarks, Fallback, Remarks, expectation_at};

/// Beatucada's chart the plays here are of (its Easy, 408 notes, in the
/// estimator's domain).
const CHART: usize = 0;

/// The keys of a person's play of [`CHART`] under `settings`: the
/// autoplayer's script (holds and rolls held), each step on time up to
/// `clean` of the way through its steps, a step in [`MISS`] after that
/// never pressed.
fn presses(settings: &Settings, clean: f64) -> Vec<(f64, &'static str, bool)> {
    let song = bundled("beatucada");
    let config = SessionConfig::from_settings(settings, false, None);
    let (rules, options) = config.player_spec(&song, CHART, settings).unwrap();
    let p = ddi_engine::player::Player::new(&song, CHART, rules.fresh(), options);
    let mut script = ddi_engine::autoplay::script(p.judge().notes(), 0.0);
    script.sort_by(|a, b| a.press.total_cmp(&b.press));
    let keys = ["ArrowLeft", "ArrowDown", "ArrowUp", "ArrowRight"];
    // Heard at song second `t`: host `100 + START_LOOKAHEAD + t` (no
    // output latency).
    let host = |t: f64| 100.0 + START_LOOKAHEAD + t;
    let until = (script.len() as f64 * clean) as usize;
    let mut out = Vec::new();
    for (i, press) in script.iter().enumerate() {
        if i >= until && i % MISS == 1 {
            continue;
        }
        let key = keys[usize::from(press.lane)];
        out.push((host(press.press), key, true));
        out.push((host(press.release), key, false));
    }
    out
}

/// After the clean start, a step in so many is missed: about 94% of the
/// points over the chart from no clean start, a trend today's bands call
/// strong all through.
const MISS: usize = 60;

/// The chart's expectation at `usual` as the shells find it made.
fn expected_at(usual: f64) -> ddi_voice_director::Expectation {
    let song = bundled("beatucada");
    let levels = ddi_ui::state::expected::make(&song, CHART).expect("in the domain");
    expectation_at(&levels, usual).expect("a most")
}

/// Remarks chosen as `chosen`, the shell having found `found`.
fn remarks(
    chosen: AnnouncerRemarks,
    found: Option<Result<ddi_voice_director::Expectation, Fallback>>,
) -> Remarks {
    Remarks {
        chosen,
        expectation: found,
    }
}

/// [`voiced`] with the remarks chosen as `chosen`.
fn choosing(chosen: AnnouncerRemarks) -> Settings {
    Settings {
        announcer_remarks: chosen,
        ..voiced()
    }
}

/// A person's play of [`CHART`] under `settings` read as `r`, clean up
/// to `clean` of its steps.
fn played(settings: &Settings, r: Remarks, clean: f64) -> (Played, Vec<String>) {
    let keys = presses(settings, clean);
    let mut said = Vec::new();
    let p = play(CHART, settings, false, &keys, |c| c.remarks = r);
    said.extend(p.said.iter().cloned());
    (p, said)
}

/// The rule a kept play says it was read against.
fn kept_rule(p: &Played) -> Option<(String, Option<String>)> {
    p.record
        .remarks
        .as_ref()
        .map(|r| (r.rule.clone(), r.fallback.clone()))
}

/// Today's chosen: today's bands, nothing new kept (the record's JSON has
/// no `remarks`, its settings no `announcer_remarks`).
#[test]
fn today_s_chosen_reads_the_bands_and_keeps_nothing_new() {
    let settings = choosing(AnnouncerRemarks::Fixed);
    let (p, _) = played(
        &settings,
        remarks(AnnouncerRemarks::Fixed, Some(Ok(expected_at(0.9)))),
        1.0,
    );
    assert_eq!(p.record.remarks, None);
    assert!(!p.entry.record.contains("remarks"), "{}", p.entry.record);
}

/// Each choice by part, with a usual and the expectation: its rule in
/// force and kept, with the usual and the readout; a play well under a
/// high usual hears none of the praise today's bands give it, under the
/// strict rule.
#[test]
fn each_choice_by_part_is_in_force_and_kept() {
    for (chosen, rule) in [
        (AnnouncerRemarks::Hybrid, ddi_voice_director::HYBRID),
        (AnnouncerRemarks::ByPart, ddi_voice_director::BY_PART),
    ] {
        let settings = choosing(chosen);
        let (p, _) = played(&settings, remarks(chosen, Some(Ok(expected_at(0.95)))), 0.5);
        let kept = p.record.remarks.clone().expect("kept");
        assert_eq!(kept.rule, rule);
        assert_eq!(kept.chosen, chosen.name());
        assert_eq!(kept.fallback, None);
        assert_eq!(kept.usual, Some(0.95));
        assert_eq!(kept.model.as_deref(), Some("lane-parts-v0"));
        assert!(p.entry.record.contains(&format!("\"rule\":\"{rule}\"")));
    }
}

/// Every fallback: today's bands start to end, the reason kept.
#[test]
fn each_fallback_reads_today_s_bands_and_says_why() {
    let chosen = AnnouncerRemarks::Hybrid;
    let ready = || Some(Ok(expected_at(0.9)));
    let bands = ddi_voice_director::EVALUATION;
    let cases: Vec<(&str, Settings, bool, Remarks)> = vec![
        (
            "no usual",
            choosing(chosen),
            false,
            remarks(chosen, Some(Err(Fallback::NoUsual { finished: 1 }))),
        ),
        (
            "no expectation yet",
            choosing(chosen),
            false,
            remarks(chosen, None),
        ),
        (
            "expectation failed",
            choosing(chosen),
            false,
            remarks(
                chosen,
                Some(Err(Fallback::Failed("the worker failed".into()))),
            ),
        ),
        (
            "outside the domain",
            choosing(chosen),
            false,
            remarks(
                chosen,
                Some(Err(Fallback::Outside("too many notes".into()))),
            ),
        ),
        (
            "not freeplay",
            choosing(chosen),
            true,
            remarks(chosen, ready()),
        ),
        (
            "not ddi",
            Settings {
                ruleset: "itg".into(),
                ..choosing(chosen)
            },
            false,
            remarks(chosen, ready()),
        ),
        (
            "rate or notes changed",
            Settings {
                transform: ddi_engine::transform::TransformOptions {
                    turn: ddi_engine::transform::Turn::Mirror,
                    ..Default::default()
                },
                ..choosing(chosen)
            },
            false,
            remarks(chosen, ready()),
        ),
    ];
    for (why, settings, auto, r) in cases {
        let keys = if auto {
            Vec::new()
        } else {
            presses(&settings, 0.5)
        };
        let p = play(CHART, &settings, auto, &keys, |c| c.remarks = r);
        assert_eq!(
            kept_rule(&p),
            Some((bands.to_string(), Some(why.to_string()))),
            "{why}"
        );
    }
}

/// The announcer saying no remarks (its lines None): today's, and no
/// voice asked.
#[test]
fn no_remarks_said_reads_today_s_bands() {
    let mut settings = choosing(AnnouncerRemarks::ByPart);
    settings.set_lines(AnnouncerLines::None);
    let keys = presses(&settings, 0.5);
    let p = play(CHART, &settings, false, &keys, |c| {
        c.remarks = remarks(AnnouncerRemarks::ByPart, Some(Ok(expected_at(0.9))))
    });
    assert_eq!(
        kept_rule(&p),
        Some((
            ddi_voice_director::EVALUATION.to_string(),
            Some("no remarks said".into())
        ))
    );
}

/// A play under the hybrid, replayed with the choice back at today's,
/// says the same lines at the same song times: its log's, with its stored
/// voice ("stored") or another made from its seed ("told again": the
/// stored moments, their kinds as the play decided them).
#[test]
fn a_play_under_the_hybrid_replays_its_lines_under_today_s() {
    let settings = choosing(AnnouncerRemarks::Hybrid);
    let (p, _) = played(
        &settings,
        remarks(AnnouncerRemarks::Hybrid, Some(Ok(expected_at(0.99)))),
        0.0,
    );
    assert_eq!(
        kept_rule(&p),
        Some((ddi_voice_director::HYBRID.into(), None))
    );
    // Today's bands would have said other remarks of this play.
    let today = played(&voiced(), Remarks::default(), 0.0).0;
    assert_ne!(today.said, p.said, "the rules differ on this play");
    for (made, told) in [(Made::Stored, "stored"), (Made::Seeded, "told again")] {
        let (heard, said, s) = replay(&p, |_| {}, Some(voice(made, None, 0.0)), &voiced(), 0.03);
        assert_eq!(said, p.said, "{told}");
        assert_eq!(s.announcer_told(), told);
        // The lines of its log (the results' are drawn as a replay's).
        let n = log_of(&p).lines.len();
        assert!(heard.len() >= n, "{told}");
        for (a, b) in heard[..n].iter().zip(&p.heard[..n]) {
            assert_eq!(a.0, b.0, "{told}");
            assert!((a.1 - b.1).abs() < 2e-6, "{told}: {a:?} {b:?}");
        }
        // The replay itself is read against today's bands (a replay is
        // never kept: what it would keep says why).
        assert_eq!(s.announcer_remarks().rule(), ddi_voice_director::EVALUATION);
        assert!(matches!(
            s.announcer_remarks().fallback,
            None | Some(Fallback::NotFreeplay)
        ));
    }
}

/// The rules differ where they should: the same play, about 94% of the
/// points all through, against a usual far above it (99%): today's bands
/// call every stretch strong; the strict rule calls it rough or even with
/// the usual, never strong; the hybrid keeps today's praise where the
/// trend is strong by the bands and the usual's rough elsewhere.
#[test]
fn the_same_play_is_heard_against_the_bands_and_against_the_usual() {
    let remarks_of = |chosen: AnnouncerRemarks| -> Vec<String> {
        let settings = choosing(chosen);
        let (p, _) = played(&settings, remarks(chosen, Some(Ok(expected_at(0.99)))), 0.0);
        assert!(!p.said.iter().any(|l| l.ends_with("failed")));
        p.said
            .into_iter()
            .filter_map(|l| l.strip_prefix("gameplay remark ").map(str::to_string))
            .collect()
    };
    let fixed = remarks_of(AnnouncerRemarks::Fixed);
    let strict = remarks_of(AnnouncerRemarks::ByPart);
    let hybrid = remarks_of(AnnouncerRemarks::Hybrid);
    assert!(
        !fixed.is_empty() && fixed.iter().all(|l| l == "strong"),
        "{fixed:?}"
    );
    assert!(strict.iter().any(|l| l == "rough"), "{strict:?}");
    assert!(!strict.iter().any(|l| l == "strong"), "{strict:?}");
    assert!(hybrid.iter().any(|l| l == "strong"), "{hybrid:?}");
    assert!(hybrid.iter().any(|l| l == "rough"), "{hybrid:?}");
}

/// What the shells find as a play begins ([`Remarks::before`]): nothing
/// under today's; else the usual from the kept plays of the kind and the
/// expectation made before the play, or why there is none.
#[test]
fn the_shells_find_the_usual_and_the_expectation_before_a_play() {
    use ddi_ui::state::expected::{self, Missing};
    use ddi_ui::state::history::{History, PlaySummary};
    let song = bundled("beatucada");
    let digest = song.chart_digest(CHART);
    let settings = choosing(AnnouncerRemarks::Hybrid);
    let before =
        |h: &History, loaded: bool, s: &Settings| Remarks::before(h, loaded, &song, CHART, s);
    // Today's: nothing looked for.
    let today = before(&History::default(), true, &voiced());
    assert_eq!(today.expectation, None);
    assert!(today.chosen.is_fixed());
    // No plays kept, or the history not read: no usual.
    for loaded in [true, false] {
        assert_eq!(
            before(&History::default(), loaded, &settings).expectation,
            Some(Err(Fallback::NoUsual { finished: 0 }))
        );
    }
    // Two plays of the kind kept: a usual; the expectation not made yet.
    let mut history = History::default();
    let mut accuracies = Vec::new();
    for (i, clean) in [0.8, 1.0].into_iter().enumerate() {
        let (p, _) = played(&settings, Remarks::default(), clean);
        let summary: PlaySummary =
            serde_json::from_str(p.entry.summary.as_deref().unwrap()).unwrap();
        let w = summary.worked.as_ref().unwrap();
        assert!(!w.failed);
        accuracies.push(w.score.ddi.as_ref().unwrap().accuracy_fraction());
        history.add(format!("{:015}-{i:04}", 1_000 + i), summary);
    }
    let usual = (accuracies[0] + accuracies[1]) / 2.0;
    expected::forget();
    assert_eq!(
        before(&history, true, &settings).expectation,
        Some(Err(Fallback::NotReady))
    );
    assert!(expected::ask(digest));
    assert_eq!(
        before(&history, true, &settings).expectation,
        Some(Err(Fallback::NotReady)),
        "pending"
    );
    // Made: the expectation at the usual, and the readout's name.
    expected::put(digest, expected::make(&song, CHART));
    let found = before(&history, true, &settings);
    let e = found.expectation.clone().unwrap().unwrap();
    assert!((e.usual - usual).abs() < 1e-12, "{} {usual}", e.usual);
    assert_eq!(e.parts.len(), expected::bounds(&song, CHART).len());
    // Turned: the estimator reads the chart as written.
    let mirrored = Settings {
        transform: ddi_engine::transform::TransformOptions {
            turn: ddi_engine::transform::Turn::Mirror,
            ..Default::default()
        },
        ..settings.clone()
    };
    assert_eq!(
        before(&history, true, &mirrored).expectation,
        Some(Err(Fallback::Options))
    );
    // Its making failed, or the chart is outside the domain.
    expected::put(digest, Err(Missing::Failed("the worker failed".into())));
    assert_eq!(
        before(&history, true, &settings).expectation,
        Some(Err(Fallback::Failed("the worker failed".into())))
    );
    expected::put(digest, Err(Missing::Outside("too many notes".into())));
    assert_eq!(
        before(&history, true, &settings).expectation,
        Some(Err(Fallback::Outside("too many notes".into())))
    );
    expected::forget();
}

/// A chart the estimator never reads (review 8, L1), Beatucada's
/// dance-double chart here, is never asked for (`expected::may_read`):
/// with a usual on it, its play falls back as outside the domain, not as
/// "no expectation yet", whatever is kept of its digest.
#[test]
fn a_chart_the_estimator_never_reads_falls_back_as_outside() {
    use ddi_ui::state::expected;
    use ddi_ui::state::history::{History, PlaySummary};
    const DOUBLE: usize = 2;
    let song = bundled("beatucada");
    assert!(!expected::may_read(&song, DOUBLE));
    let settings = choosing(AnnouncerRemarks::Hybrid);
    // Two finished plays of the kind (autoplayed, kept as the player's
    // own here): a usual.
    let mut history = History::default();
    for i in 0..2 {
        let p = play(DOUBLE, &settings, true, &[], |_| {});
        let mut summary: PlaySummary =
            serde_json::from_str(p.entry.summary.as_deref().unwrap()).unwrap();
        assert!(!summary.worked.as_ref().unwrap().failed);
        summary.autoplay = false;
        history.add(format!("{:015}-{i:04}", 2_000 + i), summary);
    }
    let found = Remarks::before(&history, true, &song, DOUBLE, &settings);
    // In the estimator's own words (the log's).
    assert!(
        matches!(
            &found.expectation,
            Some(Err(Fallback::Outside(why)))
                if why == "estimate requires an original dance-single chart"
        ),
        "{found:?}"
    );
    // Kept with that reason.
    let p = play(DOUBLE, &settings, false, &[], |c| c.remarks = found);
    assert_eq!(
        kept_rule(&p),
        Some((
            ddi_voice_director::EVALUATION.to_string(),
            Some("outside the domain".into())
        ))
    );
}

/// The default kept exactly as before (round E5b's first law): the kept
/// play of version 1's form (its record's keys sorted by the export)
/// reads with no remarks and writes back the same JSON; a play under
/// today's writes neither `remarks` nor `announcer_remarks`, and its
/// record reads and writes back byte for byte.
#[test]
fn the_default_keeps_a_play_byte_for_byte() {
    let entry = PlayEntry::from_json(V1_ENTRY.trim()).unwrap();
    let record: PlayRecord = serde_json::from_str(&entry.record).unwrap();
    assert_eq!(record.remarks, None);
    let back: serde_json::Value = serde_json::to_value(&record).unwrap();
    let kept: serde_json::Value = serde_json::from_str(&entry.record).unwrap();
    fn differ(a: &serde_json::Value, b: &serde_json::Value, at: String, out: &mut Vec<String>) {
        match (a, b) {
            (serde_json::Value::Object(x), serde_json::Value::Object(y)) => {
                for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                    match (x.get(k), y.get(k)) {
                        (Some(p), Some(q)) => differ(p, q, format!("{at}/{k}"), out),
                        _ => out.push(format!("{at}/{k}")),
                    }
                }
            }
            _ if a != b => out.push(at),
            _ => {}
        }
    }
    let mut paths = Vec::new();
    differ(&back, &kept, String::new(), &mut paths);
    // The export's two floats of the drawn setup are as written then
    // (an `f32` read back as more digits): nothing else differs.
    assert!(
        paths.iter().all(|p| p.starts_with("/setup/drawn/")),
        "{paths:?}"
    );
    assert!(back.get("remarks").is_none());
    let (p, _) = played(&voiced(), Remarks::default(), 1.0);
    assert!(!p.entry.record.contains("remarks"), "{}", p.entry.record);
    let reread: PlayRecord = serde_json::from_str(&p.entry.record).unwrap();
    assert_eq!(serde_json::to_string(&reread).unwrap(), p.entry.record);
}

/// The log (`ddi::announcer`, debug): the rule decided as the play
/// begins, with the choice, why today's where it falls back and the usual;
/// under a rule by part, each remark raised with its trend, what was
/// expected and the spread. Numbers and names alone (no song, no path).
/// Under today's chosen, the decision's one line and no remark's.
#[test]
fn the_rule_and_each_remark_are_in_the_log() {
    use ddi_log::testing::{capture, plain_line, text};
    let lines = |chosen: AnnouncerRemarks, found| {
        let cap = capture("ddi::announcer=debug");
        let settings = choosing(chosen);
        played(&settings, remarks(chosen, found), 0.0);
        let records: Vec<_> = cap
            .records()
            .into_iter()
            .filter(|r| r.message.contains("read against"))
            .collect();
        records
    };
    let today = lines(AnnouncerRemarks::Fixed, None);
    assert_eq!(today.len(), 1, "{today:?}");
    assert_eq!(
        text(&today[0], "rule").as_deref(),
        Some("evaluation-bands-v0")
    );
    assert_eq!(text(&today[0], "fallback").as_deref(), Some("none"));
    let fell = lines(
        AnnouncerRemarks::Hybrid,
        Some(Err(Fallback::NoUsual { finished: 1 })),
    );
    assert_eq!(fell.len(), 1, "{fell:?}");
    assert_eq!(text(&fell[0], "fallback").as_deref(), Some("no usual"));
    assert_eq!(text(&fell[0], "finished").as_deref(), Some("Some(1)"));
    assert_eq!(text(&fell[0], "failed").as_deref(), Some("none"));
    // A failed expectation names its failure's kind (review 8).
    let failed = lines(
        AnnouncerRemarks::Hybrid,
        Some(Err(Fallback::Failed("the rating worker failed".into()))),
    );
    assert_eq!(
        text(&failed[0], "fallback").as_deref(),
        Some("expectation failed")
    );
    assert_eq!(
        text(&failed[0], "failed").as_deref(),
        Some("the rating worker failed")
    );
    let by_part = lines(AnnouncerRemarks::Hybrid, Some(Ok(expected_at(0.99))));
    assert_eq!(
        text(&by_part[0], "rule").as_deref(),
        Some("evaluation-hybrid-v0")
    );
    assert_eq!(text(&by_part[0], "usual").as_deref(), Some("Some(0.99)"));
    assert_eq!(text(&by_part[0], "model").as_deref(), Some("lane-parts-v0"));
    let remarks: Vec<_> = by_part[1..].iter().collect();
    assert!(!remarks.is_empty());
    for r in remarks {
        assert_eq!(r.message, "a remark read against the usual");
        assert!(
            text(r, "trend").is_some_and(|t| t.starts_with("Some(")),
            "{}",
            plain_line(r)
        );
        assert!(
            text(r, "expected").is_some_and(|t| t.starts_with("Some(")),
            "{}",
            plain_line(r)
        );
        assert!(
            text(r, "spread").is_some_and(|t| t.starts_with("Some(")),
            "{}",
            plain_line(r)
        );
        assert!(!plain_line(r).contains("beatucada"), "{}", plain_line(r));
    }
}

/// What a decision gives the kept record, its log line and the web's
/// debug state (`announcer_debug`'s `remarks`, built here as it builds
/// it), field for field, for each way a play's remarks are decided:
/// today's chosen, each fallback (with the expectation found or not), each
/// rule by part.
#[test]
fn each_decision_keeps_logs_and_shows_the_same_fields() {
    use ddi_log::testing::{capture, text};
    let e = expected_at(0.9);
    let n = e.parts.len().to_string();
    let ok = || Some(Ok(e.clone()));
    let bands = r#"{"rule":"evaluation-bands-v0","chosen":"hybrid","fallback":"#;
    let shown = |fallback: &str| {
        format!(
            r#"{{"chosen":"hybrid","fallback":{fallback},"model":null,"rule":"evaluation-bands-v0","usual":null}}"#
        )
    };
    // (chosen, found, freeplay, ddi, said, as written; the record's
    // remarks, the debug state's, the log's model and parts)
    let cases = [
        (
            AnnouncerRemarks::Fixed,
            ok(),
            [true; 4],
            "null".to_string(),
            r#"{"chosen":"fixed","fallback":null,"model":null,"rule":"evaluation-bands-v0","usual":null}"#.to_string(),
            "none",
            n.as_str(),
        ),
        (
            AnnouncerRemarks::Hybrid,
            ok(),
            [false, true, true, true],
            format!(r#"{bands}"not freeplay"}}"#),
            shown(r#""not freeplay""#),
            "none",
            n.as_str(),
        ),
        (
            AnnouncerRemarks::Hybrid,
            ok(),
            [true, false, true, true],
            format!(r#"{bands}"not ddi"}}"#),
            shown(r#""not ddi""#),
            "none",
            n.as_str(),
        ),
        (
            AnnouncerRemarks::Hybrid,
            ok(),
            [true, true, false, true],
            format!(r#"{bands}"no remarks said"}}"#),
            shown(r#""no remarks said""#),
            "none",
            n.as_str(),
        ),
        (
            AnnouncerRemarks::Hybrid,
            ok(),
            [true, true, true, false],
            format!(r#"{bands}"rate or notes changed"}}"#),
            shown(r#""rate or notes changed""#),
            "none",
            n.as_str(),
        ),
        (
            AnnouncerRemarks::Hybrid,
            None,
            [true; 4],
            format!(r#"{bands}"no expectation yet"}}"#),
            shown(r#""no expectation yet""#),
            "none",
            "0",
        ),
        (
            AnnouncerRemarks::Hybrid,
            Some(Err(Fallback::NoUsual { finished: 1 })),
            [true; 4],
            format!(r#"{bands}"no usual"}}"#),
            shown(r#""no usual""#),
            "none",
            "0",
        ),
        (
            AnnouncerRemarks::Hybrid,
            Some(Err(Fallback::Failed("the worker failed".into()))),
            [true; 4],
            format!(r#"{bands}"expectation failed"}}"#),
            shown(r#""expectation failed""#),
            "none",
            "0",
        ),
        (
            AnnouncerRemarks::Hybrid,
            Some(Err(Fallback::Outside("too many notes".into()))),
            [true; 4],
            format!(r#"{bands}"outside the domain"}}"#),
            shown(r#""outside the domain""#),
            "none",
            "0",
        ),
        (
            AnnouncerRemarks::Hybrid,
            ok(),
            [true; 4],
            r#"{"rule":"evaluation-hybrid-v0","chosen":"hybrid","usual":0.9,"model":"lane-parts-v0"}"#.to_string(),
            r#"{"chosen":"hybrid","fallback":null,"model":"lane-parts-v0","rule":"evaluation-hybrid-v0","usual":0.9}"#.to_string(),
            "lane-parts-v0",
            n.as_str(),
        ),
        (
            AnnouncerRemarks::ByPart,
            ok(),
            [true; 4],
            r#"{"rule":"evaluation-by-part-v0","chosen":"by_part","usual":0.9,"model":"lane-parts-v0"}"#.to_string(),
            r#"{"chosen":"by_part","fallback":null,"model":"lane-parts-v0","rule":"evaluation-by-part-v0","usual":0.9}"#.to_string(),
            "lane-parts-v0",
            n.as_str(),
        ),
    ];
    for (chosen, found, [freeplay, ddi, said, as_written], kept, debug, model, parts) in cases {
        let r = remarks(chosen, found);
        let d = r.decide(freeplay, ddi, said, as_written);
        let case = format!("{chosen:?} {:?}", d.fallback);
        assert_eq!(serde_json::to_string(&d.kept()).unwrap(), kept, "{case}");
        let shown = serde_json::json!({
            "rule": d.rule(),
            "chosen": d.chosen.name(),
            "fallback": d.fallback.as_ref().map(|f| f.name()),
            "usual": d.usual(),
            "model": d.model(),
        });
        assert_eq!(shown.to_string(), debug, "{case}");
        let cap = capture("ddi::announcer=debug");
        crate::announcer::evaluation::log_decided(&d, r.parts_found());
        let records = cap.records();
        assert_eq!(records.len(), 1, "{case}");
        assert_eq!(records[0].message, "the remarks are read against a rule");
        assert_eq!(text(&records[0], "model").as_deref(), Some(model), "{case}");
        assert_eq!(text(&records[0], "parts").as_deref(), Some(parts), "{case}");
    }
}
