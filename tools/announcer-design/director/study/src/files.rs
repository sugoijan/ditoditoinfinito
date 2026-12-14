//! The new lines' sheets written where a person reads them: above each
//! provisional line in `tools/announcer-design/pack.toml`, and in
//! `tools/announcer-design/director/SHEETS.md` ([`DOC_PATH`]), beside the
//! study. Both are made from [`crate::sheets`] by `cargo run -p
//! ddi-director-study --bin sheets -- --write`; `tests/sheets.rs` fails
//! where either differs from what the sheets say now. Native only.

use crate::sheets::{self, Sheet};
use ddi_voice_director::Rules;
use serde::Deserialize;

/// Where the provisional part of `pack.toml` begins: everything from
/// this line to the file's end is made here.
pub const TOML_HEADING: &str =
    "# --- Provisional: lines for moments the game does not raise yet -------------";

/// The sheets' file, from the repository's root: made whole here.
pub const DOC_PATH: &str = "tools/announcer-design/director/SHEETS.md";

/// What the sheets' file says before the sheets.
const DOC_HEAD: &str = "# The new lines' sheets

<!-- Made by `cargo run -p ddi-director-study --bin sheets -- --write` from the study's sheets (`study/src/sheets.rs`); `cargo test -p ddi-director-study --test sheets` fails where this file differs. Edit the sheets, not this. -->

The sheets of the provisional lines, for moments the game does not
raise yet, with their provisional texts from
`tools/announcer-design/pack.toml`: placeholders, to be rewritten, never
bundled. The study's Lines tab shows every line's sheet.
";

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
# (plan `announcer-revamp`, section 2.19), to be rewritten. Never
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

/// The sheets of the provisional lines, each after a blank line.
fn doc_section(rules: &Rules, lines: &[Provisional]) -> Result<String, String> {
    let all = sheets::sheets(rules, &crate::packs::lines());
    let of = sheets_of(&all, lines)?;
    let mut out = String::new();
    for (p, s) in lines.iter().zip(of) {
        out.push('\n');
        out.push_str(&sheets::markdown(s, &p.texts));
    }
    Ok(out)
}

/// The sheets' file ([`DOC_PATH`]), whole.
pub fn doc_file(rules: &Rules, lines: &[Provisional]) -> Result<String, String> {
    let section = doc_section(rules, lines)?;
    Ok(format!("{DOC_HEAD}{}\n", section.trim_end()))
}
