//! What the credits' pop-ups hold: every level, and every obligation
//! the page before the roll carried, found again.

use std::collections::BTreeSet;

use super::{Node, every_key, level, rows_of};
use crate::screens::credits::{self, Credits};
use crate::screens::data::Platform;
use crate::screens::page::Block;

/// The sample, and the generated files where `xtask gen-credits` ran,
/// each with its shell.
fn all_credits() -> Vec<(String, Credits, Platform)> {
    let mut v = vec![
        ("sample (web)".into(), credits::sample(), Platform::Web),
        (
            "sample (desktop)".into(),
            credits::sample(),
            Platform::Desktop,
        ),
    ];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/credits");
    for (f, p) in [
        ("credits.json", Platform::Web),
        ("credits-desktop.json", Platform::Desktop),
    ] {
        if let Ok(text) = std::fs::read_to_string(dir.join(f)) {
            v.push((f.into(), credits::parse(&text).expect(f), p));
        }
    }
    v
}

#[derive(Default)]
struct Found {
    notices: BTreeSet<String>,
    links: BTreeSet<String>,
    muted: BTreeSet<String>,
    texts: BTreeSet<String>,
}

fn collect(blocks: &[Block], f: &mut Found) {
    for b in blocks {
        match b {
            Block::Mono(t) => {
                f.notices.insert(t.clone());
            }
            Block::Link { url, label } => {
                f.links.insert(url.clone());
                f.texts.insert(label.clone());
            }
            Block::Muted(t) => {
                f.muted.insert(t.clone());
                f.texts.insert(t.clone());
            }
            Block::Text(t) | Block::Subheading(t) | Block::Heading(t) => {
                f.texts.insert(t.clone());
            }
            Block::Action { label, .. } => {
                f.texts.insert(label.clone());
            }
            Block::Fold { body, .. } | Block::Zone { body, .. } => collect(body, f),
            _ => {}
        }
    }
}

/// The levels of every entry, with how many presses from the roll open
/// each (the entry 1, a row of it 2).
fn levels(c: &Credits, p: Platform) -> Vec<(String, usize, Node)> {
    every_key(c, p)
        .into_iter()
        .map(|k| {
            let depth = 1 + k.matches('/').count();
            let n = level(c, &k, p).unwrap_or_else(|| panic!("{k}"));
            (k, depth, n)
        })
        .collect()
}

#[test]
fn every_obligation_of_the_page_before_is_in_a_pop_up() {
    ddi_l10n::at_level(true, || {
        for (what, c, p) in all_credits() {
            let mut before = Found::default();
            collect(&credits::doc(&c, p).blocks, &mut before);
            let mut now = Found::default();
            for (_, _, n) in levels(&c, p) {
                collect(&n.blocks, &mut now);
            }
            // Each notice (the licences' texts, the copyright lines).
            let lost: Vec<_> = before.notices.difference(&now.notices).collect();
            assert!(lost.is_empty(), "{what}: notices lost: {lost:?}");
            // Each licence's link, source and where a licence is declared.
            let lost: Vec<_> = before.links.difference(&now.links).collect();
            assert!(lost.is_empty(), "{what}: links lost: {lost:?}");
            // Each modification and file left out, commit and folder.
            let lost: Vec<_> = before
                .muted
                .iter()
                .filter(|m| !now.muted.contains(*m) && !now.texts.contains(*m))
                // The crates' list, now one row each (checked below).
                .filter(|m| {
                    !c.rust
                        .as_ref()
                        .is_some_and(|r| r.crates.iter().any(|k| m.contains(&k.name)))
                })
                .collect();
            assert!(lost.is_empty(), "{what}: lines lost: {lost:?}");
            // Every library, a row of its own.
            if let Some(r) = &c.rust {
                for k in &r.crates {
                    assert!(
                        now.texts
                            .iter()
                            .any(|t| t.starts_with(&format!("{} {} — ", k.name, k.version))),
                        "{what}: {} {}",
                        k.name,
                        k.version
                    );
                }
            }
        }
    });
}

#[test]
fn every_licence_text_is_at_most_three_presses_away() {
    ddi_l10n::at_level(false, || {
        for (what, c, p) in all_credits() {
            for (key, depth, n) in levels(&c, p) {
                assert!(depth <= 2, "{what}: {key} is {depth} levels in");
                let mut f = Found::default();
                collect(&n.blocks, &mut f);
                // A notice on the level a press opened; a link one press
                // more.
                assert!(
                    depth + usize::from(!f.links.is_empty()) <= 3,
                    "{what}: {key}"
                );
                // A notice alone on its level, but a library's two
                // licences' texts where it ships both.
                let most = if key.contains("/crate:") { 2 } else { 1 };
                assert!(
                    f.notices.len() <= most,
                    "{what}: {key} has {} notices",
                    f.notices.len()
                );
            }
        }
    });
}

#[test]
fn every_row_opens_a_level_or_does_something() {
    for (what, c, p) in all_credits() {
        for (key, depth, n) in levels(&c, p) {
            for id in rows_of(&n.blocks) {
                let goes = id.starts_with(super::GO_TO_SONG);
                assert!(
                    goes || (depth == 1 && level(&c, &id, p).is_some()),
                    "{what}: {key}'s {id} opens nothing"
                );
            }
        }
    }
}

#[test]
fn his_pop_up_has_his_page_and_his_works() {
    let c = credits::sample();
    let n = level(&c, "person:0", Platform::Web).unwrap();
    let mut f = Found::default();
    collect(&n.blocks, &mut f);
    assert!(f.links.contains("https://example.org/maker"));
    assert_eq!(rows_of(&n.blocks), ["person:0/work:0", "person:0/work:1"]);
    let w = level(&c, "person:0/work:0", Platform::Web).unwrap();
    assert!(matches!(w.blocks.last(), Some(Block::Mono(t)) if t.starts_with("MIT License")));
}

#[test]
fn advanced_adds_the_technical_lines() {
    let c = credits::sample();
    let at = |advanced: bool, key: &str| {
        ddi_l10n::at_level(advanced, || {
            let mut f = Found::default();
            collect(&level(&c, key, Platform::Web).unwrap().blocks, &mut f);
            f
        })
    };
    // A song's commit and folder, the files left out.
    assert!(at(true, "song:0").muted.len() > at(false, "song:0").muted.len());
    // The decoder's configure flags.
    assert!(
        at(true, "group:1")
            .notices
            .iter()
            .any(|n| n.contains("--enable-decoder=h264"))
    );
    assert!(at(false, "group:1").notices.is_empty());
}

#[test]
fn a_charts_part_names_each_chart_in_song_selects_words() {
    let c = credits::sample();
    let n = level(&c, "song:0/part:1", Platform::Web).unwrap();
    let mut f = Found::default();
    collect(&n.blocks, &mut f);
    assert!(
        f.muted.iter().any(|m| m.contains("Daniel Rotwind")),
        "{:?}",
        f.muted
    );
    // An uncredited chart is left out.
    assert_eq!(f.muted.len(), 1, "{:?}", f.muted);
}
