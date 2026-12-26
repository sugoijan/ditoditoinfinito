//! The study's golden traces: each scenario run with the draft's rules
//! and the built-in pack's English voice (`golden/pack.json`) gives what
//! `golden/<id>.json` holds. The study's page, which the maintainers
//! keep, compared its wasm run of the same inputs with the same files.
//!
//! `DDI_WRITE_GOLDEN=1 cargo test -p ddi-director-study --test golden`
//! writes them again (after a deliberate change, read the diff), and
//! `--bin pack -- --fixture golden/pack.json` (from this folder) the pack.

use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf()
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Compact JSON laid out a value a line, its numbers and strings kept
/// as they are (the page takes the white space out again to compare).
fn indent(json: &str) -> String {
    let mut out = String::new();
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    let newline = |out: &mut String, depth: usize| {
        out.push('\n');
        out.push_str(&"  ".repeat(depth));
    };
    for c in json.chars() {
        if in_string {
            out.push(c);
            match (escaped, c) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => {
                in_string = true;
                out.push(c);
            }
            '{' | '[' => {
                out.push(c);
                depth += 1;
                newline(&mut out, depth);
            }
            '}' | ']' => {
                depth = depth.saturating_sub(1);
                newline(&mut out, depth);
                out.push(c);
            }
            ',' => {
                out.push(c);
                newline(&mut out, depth);
            }
            ':' => out.push_str(": "),
            _ => out.push(c),
        }
    }
    out.push('\n');
    out
}

#[test]
fn every_scenario_gives_its_golden_trace() {
    let dir = dir();
    let pack: serde_json::Value =
        serde_json::from_str(&read(&dir.join("golden/pack.json"))).unwrap();
    let index: Vec<serde_json::Value> =
        serde_json::from_str(&read(&dir.join("scenarios/index.json"))).unwrap();
    let write = std::env::var_os("DDI_WRITE_GOLDEN").is_some();
    assert!(index.len() >= 12);
    for entry in index {
        let id = entry["id"].as_str().unwrap();
        let scenario: serde_json::Value =
            serde_json::from_str(&read(&dir.join(format!("scenarios/{id}.json")))).unwrap();
        let input = serde_json::json!({ "pack": pack, "scenario": scenario });
        let out = ddi_director_study::run_json(&input.to_string());
        assert!(!out.starts_with("{\"error\""), "{id}: {out}");
        let path = dir.join(format!("golden/{id}.json"));
        if write {
            std::fs::write(&path, indent(&out)).unwrap();
            continue;
        }
        // Compared as text: every number exactly as printed (a parse
        // would round some of them).
        assert!(
            indent(&out) == read(&path),
            "{id}: the trace changed (DDI_WRITE_GOLDEN=1 to write it)"
        );
    }
}

#[test]
fn the_draft_cases_come_out_as_the_draft_says() {
    let dir = dir();
    let golden = |id: &str| -> serde_json::Value {
        serde_json::from_str(&read(&dir.join(format!("golden/{id}.json")))).unwrap()
    };
    let fates = |v: &serde_json::Value| -> Vec<(String, String)> {
        v["run"]["trace"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["kind"].as_str().unwrap().into(),
                    e["fate"].as_str().unwrap().into(),
                )
            })
            .collect()
    };
    // 2.4: the miss cuts the milestone, by the retort now the pack has
    // its line (2.9), which tells the break.
    let f = fates(&golden("draft-combo-end"));
    assert_eq!(
        f,
        [
            ("milestone".into(), "said_then_cut".into()),
            ("retort".into(), "said".into()),
            ("combo_broken".into(), "told".into()),
            ("mistake".into(), "told".into()),
        ]
    );
    let v = golden("draft-combo-end");
    assert_eq!(v["run"]["trace"][0]["steps"][1]["rule"], "retort");
    assert_eq!(v["run"]["trace"][1]["steps"][1]["at"], 61.2);
    // 2.9: the retort cuts the praise and tells the break.
    let f = fates(&golden("draft-retort"));
    assert!(f.contains(&("retort".into(), "said".into())), "{f:?}");
    assert!(f.contains(&("combo_broken".into(), "told".into())), "{f:?}");
    // 2.8: the results are a queue, nothing cut.
    let f = fates(&golden("draft-results"));
    assert!(
        f.iter()
            .all(|(_, fate)| fate != "said_then_cut" && fate != "dropped"),
        "{f:?}"
    );
    // 2.8: the comment cuts the intro.
    let f = fates(&golden("draft-select"));
    assert_eq!(f[0], ("intro".into(), "said_then_cut".into()));
}

/// Golden `id`'s remarks: each one's kind, fate and time.
fn remarks_of(id: &str) -> Vec<(String, String, f64)> {
    let v: serde_json::Value =
        serde_json::from_str(&read(&dir().join(format!("golden/{id}.json")))).unwrap();
    v["run"]["trace"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["kind"].as_str().unwrap().starts_with("remark_"))
        .map(|e| {
            (
                e["kind"].as_str().unwrap().into(),
                e["fate"].as_str().unwrap().into(),
                e["at"].as_f64().unwrap(),
            )
        })
        .collect()
}

/// Round E4 (proposed): the core's evaluation run by the study over the
/// same bars of an uneven chart played as expected but for a collapse,
/// against the fixed bands, against one number for the whole song
/// (round S5c's rule) and against an expectation by part: one number
/// praises the easy part and calls the whole hard part rough; by part
/// the play is even but for the collapse.
#[test]
fn a_trend_against_an_expectation_by_part_comes_out_as_proposed() {
    let told = |id: &str| -> Vec<(String, String)> {
        remarks_of(id).into_iter().map(|(k, f, _)| (k, f)).collect()
    };
    let pair = |k: &str, f: &str| (k.to_string(), f.to_string());
    assert_eq!(
        told("trend-fixed"),
        [
            pair("remark_strong", "said"),
            pair("remark_even", "said"),
            pair("remark_rough", "said"),
            pair("remark_even", "said"),
        ]
    );
    assert_eq!(
        told("trend-v0"),
        [
            pair("remark_on_fire", "said"),
            pair("remark_strong", "said"),
            pair("remark_even", "dropped"),
            pair("remark_rough", "said"),
        ]
    );
    assert_eq!(
        told("trend-by-part"),
        [
            pair("remark_even", "said"),
            pair("remark_rough", "said"),
            pair("remark_even", "said"),
        ]
    );
    // By part, Rough is the collapse's (bars 20 to 23, 44 to 52 s), and
    // over once the play is as expected again.
    let by_part = remarks_of("trend-by-part");
    assert!((50.0..=54.0).contains(&by_part[1].2), "{by_part:?}");
    assert!(by_part[2].2 < 68.0, "{by_part:?}");
}

/// Round E5a (proposed): the same bars read by the hybrid keep the fixed
/// bands' praise on the easy part, where by part says Even, and tell the
/// collapse when by part does.
#[test]
fn a_trend_against_the_hybrid_comes_out_as_proposed() {
    let hybrid = remarks_of("trend-hybrid");
    let kinds: Vec<(&str, &str)> = hybrid
        .iter()
        .map(|(k, f, _)| (k.as_str(), f.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            ("remark_strong", "said"),
            ("remark_even", "said"),
            ("remark_rough", "said"),
            ("remark_even", "said"),
        ]
    );
    let by_part = remarks_of("trend-by-part");
    let fixed = remarks_of("trend-fixed");
    // The praise is the fixed bands', at their time; Rough by part's.
    assert_eq!(hybrid[0], fixed[0]);
    assert_eq!(hybrid[2], by_part[1]);
    assert!(hybrid[2].2 < fixed[2].2, "{hybrid:?} {fixed:?}");
}

/// The maintainer's decisions of 2026-12-15 on the results' lines, with
/// his follow-ups of 2026-12-16 (the lamp's line alone, Absolute Dito's
/// end cleared), as the golden traces show them under the defaults (plan
/// `announcer-revamp`, sections 2.13 and 2.21).
#[test]
fn the_results_decisions_come_out_as_decided() {
    let dir = dir();
    let trace = |id: &str| -> Vec<(String, String, Option<String>)> {
        let v: serde_json::Value =
            serde_json::from_str(&read(&dir.join(format!("golden/{id}.json")))).unwrap();
        v["run"]["trace"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["kind"] != "milestone")
            .map(|e| {
                (
                    e["kind"].as_str().unwrap().into(),
                    e["fate"].as_str().unwrap().into(),
                    e["line"].as_str().map(String::from),
                )
            })
            .collect()
    };
    let kinds = |id: &str| -> Vec<(String, String)> {
        trace(id).into_iter().map(|(k, f, _)| (k, f)).collect()
    };
    let p = |k: &str, f: &str| (k.to_string(), f.to_string());
    // O21: the lamp's line at the play's end, alone (2026-12-16); as the
    // grade lands, the grade's line, then today's lines; no lamp line on
    // the results.
    for (id, lamp) in [
        ("lamp-break-flag-b", "gameplay lamp break flag"),
        ("lamp-full-combo-a", "gameplay lamp full combo"),
        ("lamp-great-flag-s", "gameplay lamp great flag"),
        (
            "lamp-glorious-full-combo-sss",
            "gameplay lamp glorious full combo",
        ),
        ("lamp-glorious-flag-ss", "gameplay lamp glorious flag"),
        (
            "lamp-amazing-full-combo-sss",
            "gameplay lamp amazing full combo",
        ),
        // A stray press made the lamp a Break Flag: the end reads it.
        ("lamp-stray-press", "gameplay lamp break flag"),
    ] {
        let t = trace(id);
        assert_eq!(
            (t[0].0.as_str(), t[0].2.as_deref()),
            ("end_lamp", Some(lamp)),
            "{id}: {t:?}"
        );
        assert_eq!(t[1].0, "grade", "{id}: {t:?}");
        assert!(
            t.iter()
                .all(|(k, _, _)| k != "lamp" && k != "full_combo" && k != "full_combo_waits"),
            "{id}: {t:?}"
        );
    }
    // A plain Clear says cleared; a fail failed, then the fail's line.
    assert_eq!(kinds("lamp-clear-c")[0], p("cleared", "said"));
    assert_eq!(
        kinds("lamp-failed"),
        [p("failed", "said"), p("grade", "said")]
    );
    // Absolute Dito: cleared at the end (decided 2026-12-16), its own
    // line as it lands.
    assert_eq!(
        kinds("lamp-absolute"),
        [
            p("cleared", "said"),
            p("grade", "said"),
            p("new_record", "waited_then_said"),
            p("cheer", "waited_then_said"),
        ]
    );
    // O17: 3 s left, the grade's line waits; more, it cuts the end.
    assert_eq!(kinds("end-long-waits")[1], p("grade", "waited_then_said"));
    assert_eq!(
        kinds("end-long-cut"),
        [p("end_lamp", "said_then_cut"), p("grade", "said")]
    );
    // O18: a skip while the end still talks: the grade's line alone.
    assert_eq!(
        kinds("lamp-skip"),
        [
            p("end_lamp", "said_then_cut"),
            p("skip", "noted"),
            p("grade", "said"),
            p("new_record", "dropped"),
            p("cheer", "dropped"),
        ]
    );
}

/// The maintainer's decisions of 2026-12-15 on O3, O7, O12 and O16 (round
/// AV9), as the new scenarios show them under the defaults, and each
/// decided switch's other answer.
#[test]
fn the_decisions_of_round_av9_come_out_as_decided() {
    let dir = dir();
    let pack: serde_json::Value =
        serde_json::from_str(&read(&dir.join("golden/pack.json"))).unwrap();
    let run = |id: &str, set: Option<(&str, serde_json::Value)>| -> serde_json::Value {
        let scenario: serde_json::Value =
            serde_json::from_str(&read(&dir.join(format!("scenarios/{id}.json")))).unwrap();
        let mut rules = serde_json::to_value(ddi_voice_director::Rules::default()).unwrap();
        if let Some((name, value)) = set {
            rules["choices"][name] = value;
        }
        let input = serde_json::json!({ "rules": rules, "pack": pack, "scenario": scenario });
        serde_json::from_str(&ddi_director_study::run_json(&input.to_string())).unwrap()
    };
    let fates = |v: &serde_json::Value| -> Vec<(String, String)> {
        v["run"]["trace"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| {
                (
                    e["kind"].as_str().unwrap().into(),
                    e["fate"].as_str().unwrap().into(),
                )
            })
            .collect()
    };
    let p = |k: &str, f: &str| (k.to_string(), f.to_string());
    let times = |v: &serde_json::Value, key: &str| -> Vec<f64> {
        v["gauge"][key]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_f64().unwrap())
            .collect()
    };
    // O12: the comeback after a near fail, once life held 8 s; none for
    // dips that are no near fail; a break stops the counts.
    let v = run("comeback", None);
    assert_eq!(
        (times(&v, "near_fails"), times(&v, "comebacks")),
        (vec![21.0], vec![39.0])
    );
    assert!(fates(&v).contains(&p("comeback", "said")));
    let v = run("comeback-dip", None);
    assert!(times(&v, "near_fails").is_empty() && times(&v, "comebacks").is_empty());
    assert!(fates(&v).iter().all(|(k, _)| k != "comeback"));
    let v = run("comeback-break", None);
    assert_eq!(
        (times(&v, "near_fails"), times(&v, "comebacks")),
        (vec![41.0], vec![58.0])
    );
    // O7: the warning waits behind the milestone and ends before the spot;
    // the one raised too late is not said.
    let v = run("spot-ahead", None);
    assert_eq!(
        fates(&v),
        vec![
            p("milestone", "said"),
            p("spot_ahead", "waited_then_said"),
            p("spot_clean", "said"),
            p("spot_ahead", "dropped"),
        ]
    );
    assert!(v["run"]["trace"][1]["until"].as_f64().unwrap() <= 20.0);
    // 2.14 item 28 (decided 2026-12-18): Rough's remark once a rough
    // stretch; Even's between as ever.
    let v = run("remark-rough-once", None);
    assert_eq!(
        fates(&v)
            .into_iter()
            .filter(|(k, _)| k.starts_with("remark_"))
            .collect::<Vec<_>>(),
        vec![
            p("remark_rough", "said"),
            p("remark_rough", "dropped"),
            p("remark_even", "said"),
            p("remark_rough", "said"),
            p("remark_rough", "dropped"),
        ]
    );
    let why: Vec<&str> = v["run"]["trace"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["fate"] == "dropped")
        .filter_map(|e| e["steps"].as_array()?.last()?["reason"]["why"].as_str())
        .collect();
    assert_eq!(why, ["said_this_stretch", "said_this_stretch"]);
    // O16: raised, life lost cuts the comment; lower only, it waits for
    // the comment's voice. Lowered, last life is cut by failed; with no class of
    // the pack's, failed waits for it.
    let f = fates(&run("class-raised", None));
    assert_eq!(
        f,
        vec![p("comment_good", "said_then_cut"), p("life_lost", "said")]
    );
    let f = fates(&run("class-raised", Some(("pack_class", "lower".into()))));
    assert_eq!(
        f,
        vec![
            p("comment_good", "said"),
            p("life_lost", "waited_then_said")
        ]
    );
    let f = fates(&run("class-lowered-urgent", None));
    assert_eq!(
        f,
        vec![p("last_life", "said_then_cut"), p("failed", "said")]
    );
    let f = fates(&run(
        "class-lowered-urgent",
        Some(("pack_class", "none".into())),
    ));
    assert_eq!(
        f,
        vec![p("last_life", "said"), p("failed", "waited_then_said")]
    );
    // O3: a praise take made bad news draws no retort; under the draft's
    // answer, the retort.
    let f = fates(&run("sense-against-event", None));
    assert!(f.contains(&p("combo_broken", "said")), "{f:?}");
    assert!(f.iter().all(|(k, _)| k != "retort"), "{f:?}");
    let f = fates(&run(
        "sense-against-event",
        Some(("pack_sense", "neutral_on_praise".into())),
    ));
    // The miss half a second into the milestone's 1.5 s voice: the
    // retort waits for its half to be heard (round S3c), then cuts it.
    assert!(f.contains(&p("retort", "waited_then_said")), "{f:?}");
    assert!(f.contains(&p("milestone", "said_then_cut")), "{f:?}");
}

/// The maintainer's follow-ups of 2026-12-16 (round AV10), as the new
/// scenarios show them under the defaults: the lamp's line alone and its
/// fallbacks, the landing's order, a battle stage's end, a mark in place
/// of cleared, a faded end (Absolute Dito's earlier silent end, a switch
/// until round EA, B3, is no more).
#[test]
fn the_decisions_of_2026_12_16_come_out_as_decided() {
    let dir = dir();
    let pack: serde_json::Value =
        serde_json::from_str(&read(&dir.join("golden/pack.json"))).unwrap();
    let run = |id: &str, set: Option<(&str, serde_json::Value)>| -> serde_json::Value {
        let scenario: serde_json::Value =
            serde_json::from_str(&read(&dir.join(format!("scenarios/{id}.json")))).unwrap();
        let mut rules = serde_json::to_value(ddi_voice_director::Rules::default()).unwrap();
        if let Some((name, value)) = set {
            rules["choices"][name] = value;
        }
        let input = serde_json::json!({ "rules": rules, "pack": pack, "scenario": scenario });
        serde_json::from_str(&ddi_director_study::run_json(&input.to_string())).unwrap()
    };
    // (kind, fate, line, when said), the milestones and the stage's
    // opening left out.
    type Said = (String, String, Option<String>, Option<f64>);
    let trace = |v: &serde_json::Value| -> Vec<Said> {
        v["run"]["trace"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| {
                !["milestone", "stage_begin", "attack_incoming"]
                    .contains(&e["kind"].as_str().unwrap())
            })
            .map(|e| {
                let at = e["steps"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|s| s["step"] == "said")
                    .and_then(|s| s["at"].as_f64());
                (
                    e["kind"].as_str().unwrap().into(),
                    e["fate"].as_str().unwrap().into(),
                    e["line"].as_str().map(String::from),
                    at.map(|t| (t * 100.0).round() / 100.0),
                )
            })
            .collect()
    };
    let kinds = |v: &serde_json::Value| -> Vec<(String, String)> {
        trace(v).into_iter().map(|(k, f, _, _)| (k, f)).collect()
    };
    let p = |k: &str, f: &str| (k.to_string(), f.to_string());
    let line = |v: &serde_json::Value, kind: &str| -> Option<String> {
        trace(v).into_iter().find(|t| t.0 == kind).and_then(|t| t.2)
    };
    // The lamp alone: the Great Flag's line, then nothing more at the end
    // (the pack has the lamp's lines now, so no fallback is taken).
    let v = run("lamp-alone-fallback", None);
    assert_eq!(kinds(&v), [p("end_lamp", "said"), p("grade", "said")]);
    assert_eq!(
        line(&v, "end_lamp").as_deref(),
        Some("gameplay lamp great flag")
    );
    // The landing: the grade's, the record's, then near next.
    let v = run("record-near-next", None);
    assert_eq!(
        kinds(&v)[2..],
        [
            p("cleared", "said"),
            p("grade", "said"),
            p("new_record", "waited_then_said"),
            p("near_next", "waited_then_said"),
        ]
    );
    // A faded end: the lamp's line at the end moment.
    let v = run("end-faded", None);
    assert_eq!(trace(&v)[0].3, Some(33.0));
    assert_eq!(trace(&v)[0].0, "end_lamp");
    // A battle stage's end: the grade's line, the place, then the change
    // in the standings or the place in the match, each in its queue.
    for (id, want) in [
        (
            "stage-middle-up",
            &["stage_grade", "stage_second", "standings_up"][..],
        ),
        ("stage-unchanged", &["stage_grade", "stage_first"]),
        ("stage-first-stage", &["stage_grade", "stage_third"]),
        (
            "stage-final",
            &["stage_grade", "stage_first", "match_first"],
        ),
        (
            "stage-shared-first",
            &["stage_grade", "stage_first_shared", "match_first_shared"],
        ),
        (
            "stage-no-lines",
            &["stage_grade", "stage_placed", "match_placed"],
        ),
        (
            "stage-confirmed-late",
            &["stage_grade", "stage_second", "match_second"],
        ),
        (
            "stage-reduced",
            &["stage_grade", "stage_third", "match_third"],
        ),
        (
            "stage-mark",
            &["stage_grade", "stage_placed", "standings_down"],
        ),
        (
            "stage-last-one-standing",
            &["stage_grade", "stage_first", "standings_lead"],
        ),
    ] {
        let t = trace(&run(id, None));
        let results: Vec<&str> = t
            .iter()
            .filter(|e| {
                e.0.starts_with("stage_")
                    || e.0.starts_with("standings_")
                    || e.0.starts_with("match_")
            })
            .map(|e| e.0.as_str())
            .collect();
        assert_eq!(results, want, "{id}: {t:?}");
        // (The last one standing settles the stage since step 2: cleared
        // after it is not said, as after `eliminated`.)
        assert!(
            t.iter().all(|e| e.1 == "said"
                || e.1 == "waited_then_said"
                || (id == "stage-last-one-standing" && e.0 == "cleared" && e.1 == "dropped")),
            "{id}: {t:?}"
        );
    }
    // The points 0.3 s and the rows 1.35 s after the grade landed and the
    // room confirmed, the later: confirmed 6 s in, at 37.3 and 38.35; the
    // rows' line waits for the place's voice, to 38.89.
    let t = trace(&run("stage-confirmed-late", None));
    assert_eq!((t[2].3, t[3].3), (Some(37.3), Some(38.89)));
    assert_eq!(t[3].1, "waited_then_said");
    // Fourth: placed, in the stage and the match (the pack has the new
    // lines now, so today's not won, their fallback, is not taken).
    let v = run("stage-no-lines", None);
    assert_eq!(
        line(&v, "stage_placed").as_deref(),
        Some("battle stage placed")
    );
    assert_eq!(
        line(&v, "match_placed").as_deref(),
        Some("battle match placed")
    );
    // A press: the grade's line alone (O18).
    assert_eq!(
        kinds(&run("stage-skip", None)),
        [
            p("cleared", "said"),
            p("skip", "noted"),
            p("stage_grade", "said"),
            p("stage_first", "dropped"),
            p("standings_lead", "dropped"),
        ]
    );
    // A mark in place of cleared.
    let v = run("stage-mark", None);
    assert_eq!(trace(&v)[0].0, "end_mark");
    assert!(kinds(&v).iter().all(|(k, _)| k != "cleared"));
    // Round MK2's marks, Clank's own takes: each in cleared's place, the
    // higher of two, cleared where the pack lacks the highest's line
    // (never a lower mark), none under a lamp above Clear.
    for (id, kind, said) in [
        ("stage-mark-knockout", "end_mark", "battle mark knockout"),
        (
            "stage-mark-climbed-back",
            "end_mark",
            "battle mark climbed back",
        ),
        (
            "stage-mark-never-in-trouble",
            "end_mark",
            "battle mark never in trouble",
        ),
        (
            "stage-mark-two",
            "end_mark",
            "battle mark every shock dodged",
        ),
        (
            "stage-mark-under-lamp",
            "end_lamp",
            "gameplay lamp full combo",
        ),
        ("stage-mark-no-line", "end_mark", "gameplay cleared"),
    ] {
        let v = run(id, None);
        let end = &trace(&v)[0];
        assert_eq!(
            (end.0.as_str(), end.1.as_str(), end.2.as_deref(), end.3),
            (kind, "said", Some(said), Some(30.0)),
            "{id}"
        );
        assert!(v["assumed"].as_array().unwrap().is_empty(), "{id}: Clank's own");
    }
    // Review 8: after the last one standing settled the stage, the mark
    // is dropped as cleared would be.
    let v = run("stage-mark-after-last-standing", None);
    let t = trace(&v);
    let standing = t.iter().find(|e| e.0 == "last_one_standing").unwrap();
    assert_eq!(standing.1, "said");
    let mark = t.iter().find(|e| e.0 == "end_mark").unwrap();
    assert_eq!(mark.1, "dropped", "{t:?}");
    assert!(t.iter().all(|e| e.0 != "cleared"));
    assert!(v["assumed"].as_array().unwrap().is_empty(), "Clank's own");
    // A lamp above Clear is said there, by its own line alone: where the
    // pack lacks it and it would come down to cleared, nothing is.
    for (id, fate) in [
        ("stage-lamp-after-last-standing", "said"),
        ("stage-lamp-after-last-standing-no-line", "dropped"),
    ] {
        let v = run(id, None);
        let t = trace(&v);
        let lamp = t.iter().find(|e| e.0 == "end_lamp").unwrap();
        assert_eq!(lamp.1, fate, "{id}: {t:?}");
        assert!(
            t.iter()
                .all(|e| e.1 != "said" || e.2.as_deref() != Some("gameplay cleared")),
            "{id}: {t:?}"
        );
    }
    // Review 8's follow-up: a stage of two won by a knockout says the
    // knockout's line in place of last one standing (where the pack lacks
    // it, last one standing, never cleared), settling the stage: the mark
    // at the end is dropped.
    for (id, said) in [
        ("stage-knockout-of-two", "battle mark knockout"),
        ("stage-knockout-of-two-no-line", "battle last one standing"),
    ] {
        let v = run(id, None);
        let t = trace(&v);
        let knockout = t.iter().find(|e| e.0 == "knockout_standing").unwrap();
        assert_eq!(
            (knockout.1.as_str(), knockout.2.as_deref(), knockout.3),
            ("said", Some(said), Some(22.0)),
            "{id}: {t:?}"
        );
        assert!(t.iter().all(|e| e.0 != "last_one_standing"), "{id}");
        let mark = t.iter().find(|e| e.0 == "end_mark").unwrap();
        assert_eq!(mark.1, "dropped", "{id}: {t:?}");
        assert!(t.iter().all(|e| e.0 != "cleared"), "{id}");
        assert!(
            v["assumed"].as_array().unwrap().is_empty(),
            "{id}: Clank's own"
        );
    }
}
