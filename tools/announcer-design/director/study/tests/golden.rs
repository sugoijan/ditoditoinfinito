//! The study's golden traces: each scenario run with the draft's rules
//! and the built-in pack's English voice (`golden/pack.json`) gives what
//! `golden/<id>.json` holds. The study page's check compares its wasm
//! run of the same inputs with the same files, so the page and the
//! native core are shown to agree.
//!
//! `DDI_WRITE_GOLDEN=1 cargo test -p ddi-director-study --test golden`
//! writes them again (after a deliberate change, read the diff).

use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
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
    // 2.4: the break cuts the milestone (no retort line in the pack).
    let f = fates(&golden("draft-combo-end"));
    assert!(
        f.contains(&("milestone".into(), "said_then_cut".into())),
        "{f:?}"
    );
    assert!(f.contains(&("combo_broken".into(), "said".into())), "{f:?}");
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
