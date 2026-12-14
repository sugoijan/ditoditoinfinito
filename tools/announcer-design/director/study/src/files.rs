//! The new lines' sheets written where a person reads them: above each
//! provisional line in `tools/announcer-design/pack.toml`, and in the
//! revamp document's section 2.19 (`docs/plans/announcer-revamp.md`).
//! Both are made from [`crate::sheets`] by `cargo run -p
//! ddi-director-study --bin sheets -- --write`; `tests/sheets.rs` fails
//! where either differs from what the sheets say now. Native only.

use crate::sheets::{self, Sheet};
use ddi_voice_director::Rules;
use serde::Deserialize;

/// Where the provisional part of `pack.toml` begins: everything from
/// this line to the file's end is made here.
pub const TOML_HEADING: &str =
    "# --- Provisional: lines for moments the game does not raise yet -------------";

/// The markers around the document's generated part.
pub const DOC_BEGIN: &str =
    "<!-- sheets:begin (made by the study's `sheets --write`; edit the sheets, not this) -->";
pub const DOC_END: &str = "<!-- sheets:end -->";

/// A provisional line as `pack.toml` gives it.
#[derive(Clone, Debug, Deserialize)]
pub struct Provisional {
    pub folder: String,
    pub texts: Vec<String>,
}

#[derive(Deserialize)]
struct PackFile {
    #[serde(default)]
    provisional: Vec<Provisional>,
}

/// The provisional lines of a pack file.
pub fn provisional(pack_toml: &str) -> Result<Vec<Provisional>, String> {
    toml::from_str::<PackFile>(pack_toml)
        .map(|p| p.provisional)
        .map_err(|e| e.to_string())
}

/// The sheet of each provisional line, in the file's order.
fn sheets_of<'a>(all: &'a [Sheet], lines: &[Provisional]) -> Result<Vec<&'a Sheet>, String> {
    lines
        .iter()
        .map(|p| {
            all.iter()
                .find(|s| s.origin == "draft" && s.lines.contains(&p.folder.as_str()))
                .ok_or_else(|| format!("{}: no sheet of the draft's says this line", p.folder))
        })
        .collect()
}

fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// `pack.toml`'s provisional part, from its heading to the end.
pub fn toml_section(rules: &Rules, lines: &[Provisional]) -> Result<String, String> {
    let all = sheets::sheets(rules, &crate::packs::lines());
    let of = sheets_of(&all, lines)?;
    let mut out = String::new();
    out.push_str(TOML_HEADING);
    out.push('\n');
    out.push_str(
        "# PROVISIONAL placeholders for the announcer revamp's draft moments
# (docs/plans/announcer-revamp.md, section 2.19), to be rewritten. Never
# bundled: `kokoro.py pack` and `--bundle` skip [[provisional]] (the
# game's catalog does not know these folders, and the built-in pack's
# script would be refused whole for one it does not know). Only
# `kokoro.py --out target/announcer-director/kokoro pack --provisional`
# makes them, for the director's study (tools/announcer-design/director/).
# The comment above each is its line's sheet, as the study shows it, made
# by `cargo run -p ddi-director-study --bin sheets -- --write` (edit the
# sheets in the study's src/sheets.rs; the texts here are kept).
",
    );
    for (p, s) in lines.iter().zip(of) {
        out.push('\n');
        out.push_str(&sheets::pack_comment(s));
        out.push_str("\n[[provisional]]\n");
        out.push_str(&format!("folder = {}  # provisional\n", quoted(&p.folder)));
        out.push_str("texts = [\n");
        for t in &p.texts {
            out.push_str(&format!("  {},\n", quoted(t)));
        }
        out.push_str("]\n");
    }
    Ok(out)
}

/// `pack.toml` with its provisional part made again.
pub fn apply_toml(old: &str, section: &str) -> Result<String, String> {
    let at = old
        .find(TOML_HEADING)
        .ok_or("pack.toml has no provisional heading")?;
    Ok(format!("{}{section}", &old[..at]))
}

/// The document's generated part, between its markers (not included).
pub fn doc_section(rules: &Rules, lines: &[Provisional]) -> Result<String, String> {
    let all = sheets::sheets(rules, &crate::packs::lines());
    let of = sheets_of(&all, lines)?;
    let mut out = String::new();
    for (p, s) in lines.iter().zip(of) {
        out.push('\n');
        out.push_str(&sheets::markdown(s, &p.texts));
    }
    out.push('\n');
    Ok(out)
}

/// The document with its generated part made again.
pub fn apply_doc(old: &str, section: &str) -> Result<String, String> {
    let begin = old
        .find(DOC_BEGIN)
        .ok_or("the document has no sheets' begin marker")?;
    let end = old
        .find(DOC_END)
        .ok_or("the document has no sheets' end marker")?;
    let from = begin + DOC_BEGIN.len();
    if end < from {
        return Err("the sheets' markers are out of order".into());
    }
    Ok(format!("{}\n{section}{}", &old[..from], &old[end..]))
}
