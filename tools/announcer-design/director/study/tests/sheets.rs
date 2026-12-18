//! The sheets (round AV3): every line has one, every sheet's scenario
//! exists and raises its moment, the open choices' scenarios show a
//! difference, and what `pack.toml` and `director/SHEETS.md` say of the
//! new lines is what the sheets say now.

use ddi_director_study::{explain, files, packs, sheets};
use ddi_voice_director::Rules;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..")
}

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn every_line_the_pack_or_the_draft_has_a_sheet() {
    let rules = Rules::default();
    let all = sheets::sheets(&rules, &packs::lines());
    assert_eq!(
        all.len(),
        sheets::situations().len(),
        "a sheet's kind is unknown"
    );
    let covered: Vec<&str> = all.iter().flat_map(|s| s.lines.iter().copied()).collect();
    for line in packs::lines() {
        assert!(
            covered.contains(&line.id.as_str()),
            "{} has no sheet",
            line.id
        );
    }
    // Every kind with a line, too.
    for k in &rules.kinds {
        if let Some(line) = &k.line {
            assert!(covered.contains(&line.as_str()), "{} has no sheet", k.id);
        }
    }
    for s in &all {
        assert!(
            s.rows.iter().any(|r| r.label == "Said when"),
            "{}: no condition",
            s.id
        );
        if s.origin == "draft" {
            assert!(
                s.rows[0]
                    .items
                    .iter()
                    .all(|i| i.starts_with("Proposed") || i.starts_with("Decided")),
                "{}: a draft line's condition must say it is proposed or decided",
                s.id
            );
        }
    }
}

fn trace(rules: Option<&serde_json::Value>, id: &str) -> Vec<serde_json::Value> {
    let dir = dir();
    let pack: serde_json::Value =
        serde_json::from_str(&read(&dir.join("golden/pack.json"))).unwrap();
    let scenario: serde_json::Value =
        serde_json::from_str(&read(&dir.join(format!("scenarios/{id}.json")))).unwrap();
    let mut input = serde_json::json!({ "pack": pack, "scenario": scenario });
    if let Some(r) = rules {
        input["rules"] = r.clone();
    }
    let out: serde_json::Value =
        serde_json::from_str(&ddi_director_study::run_json(&input.to_string())).unwrap();
    assert!(out.get("error").is_none(), "{id}: {out}");
    out["run"]["trace"].as_array().unwrap().clone()
}

#[test]
fn every_sheet_shows_its_moment() {
    let index: Vec<serde_json::Value> =
        serde_json::from_str(&read(&dir().join("scenarios/index.json"))).unwrap();
    let ids: Vec<&str> = index.iter().map(|e| e["id"].as_str().unwrap()).collect();
    for s in sheets::sheets(&Rules::default(), &packs::lines()) {
        assert!(ids.contains(&s.show), "{}: no scenario {}", s.id, s.show);
        let t = trace(None, s.show);
        assert!(
            t.iter().any(|e| e["kind"] == s.kind),
            "{}: {} raises no {}",
            s.id,
            s.show,
            s.kind
        );
    }
}

fn fates(t: &[serde_json::Value]) -> Vec<(String, String)> {
    t.iter()
        .map(|e| {
            (
                e["kind"].as_str().unwrap().to_string(),
                e["fate"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn every_open_choice_shows_a_difference() {
    let defaults = serde_json::to_value(Rules::default()).unwrap();
    for c in explain::choices() {
        let mut b = defaults.clone();
        let mut at = &mut b;
        for p in c.path {
            at = at.get_mut(*p).unwrap_or_else(|| panic!("{}: no {p}", c.id));
        }
        assert_ne!(*at, c.value, "{}: B is the default", c.id);
        *at = c.value.clone();
        let a = fates(&trace(None, c.show));
        let changed = fates(&trace(Some(&b), c.show));
        assert_ne!(a, changed, "{}: {} is the same under A and B", c.id, c.show);
    }
}

#[test]
fn the_rules_in_sentences_follow_the_rules() {
    let rules = Rules::default();
    let text = explain::sentences(&rules)
        .iter()
        .flat_map(|p| p.sentences.clone())
        .collect::<Vec<_>>()
        .join(" ");
    // The question a reader should answer: the combo breaks during praise.
    assert!(
        text.contains(
            "An urgent line cuts an event line or a remark being said: a 60 ms straight fade"
        ),
        "{text}"
    );
    assert!(text.contains("cuts the praise"), "{text}");
    let mut other = rules.clone();
    other.cut.fade = 0.12;
    other.retort.cuts = false;
    let changed = explain::sentences(&other)
        .iter()
        .flat_map(|p| p.sentences.clone())
        .collect::<Vec<_>>()
        .join(" ");
    assert!(changed.contains("a 120 ms straight fade"), "{changed}");
    assert!(
        changed.contains("follows the praise's voiced end"),
        "{changed}"
    );
}

#[test]
fn pack_toml_and_the_sheets_file_say_what_the_sheets_say() {
    let rules = Rules::default();
    let root = root();
    let toml = read(&root.join("tools/announcer-design/pack.toml"));
    let lines = files::provisional(&toml).unwrap();
    assert_eq!(lines.len(), 43);
    // Step 2's (round S2b), step 3's comeback (round S3a) and retort
    // (round S3b), step 4's remarks (round S4b; Rough's since round S9,
    // said once a rough stretch), step 5's comments of song select (round
    // S5b) and step 6's spot clean and spot clean first (round S6b) in the
    // game, bundled, and spot ahead since round S6c (Clank's, one of its
    // main lines since round R5D); the rest provisional.
    assert_eq!(lines.iter().filter(|l| l.built()).count(), 42);
    let made = files::apply_toml(&toml, &files::toml_section(&rules, &lines).unwrap()).unwrap();
    assert!(
        made == toml,
        "pack.toml's provisional part is not as the sheets say \
         (cargo run -p ddi-director-study --bin sheets -- --write)"
    );
    let doc = read(&root.join(files::DOC_PATH));
    let made = files::doc_file(&rules, &lines).unwrap();
    assert!(
        made == doc,
        "SHEETS.md is not as the sheets say \
         (cargo run -p ddi-director-study --bin sheets -- --write)"
    );
}
