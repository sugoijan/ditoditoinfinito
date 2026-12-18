//! The new lines' sheets written where a person reads them: above each
//! new line in `tools/announcer-design/pack.toml` (those the game says
//! since step 2, then the provisional ones), and in
//! `tools/announcer-design/director/SHEETS.md` ([`DOC_PATH`]), beside the
//! study. Both are made from [`crate::sheets`] by `cargo run -p
//! ddi-director-study --bin sheets -- --write`; `tests/sheets.rs` fails
//! where either differs from what the sheets say now. Native only.

use crate::sheets::{self, Sheet};
use ddi_voice_director::Rules;
use serde::Deserialize;

/// Where the new lines' part of `pack.toml` begins: everything from this
/// line to the file's end is made here, the lines the game says first.
pub const NEW_HEADING: &str =
    "# --- New lines: the announcer revamp's, in the game since its step 2 ------";

/// Where the provisional lines begin, within the new lines' part.
pub const TOML_HEADING: &str =
    "# --- Provisional: lines for moments the game does not raise yet -------------";

/// The sheets' file, from the repository's root: made whole here.
pub const DOC_PATH: &str = "tools/announcer-design/director/SHEETS.md";

/// What the sheets' file says before the sheets.
const DOC_HEAD: &str = "# The new lines' sheets

<!-- Made by `cargo run -p ddi-director-study --bin sheets -- --write` from the study's sheets (`study/src/sheets.rs`); `cargo test -p ddi-director-study --test sheets` fails where this file differs. Edit the sheets, not this. -->

The sheets of the announcer revamp's new lines, with their texts from
`tools/announcer-design/pack.toml`: first those the game says since
steps 2 to 6 (the built-in announcer says them; texts to be rewritten), then
the provisional ones, for moments the game does not raise yet
(placeholders, to be rewritten, never bundled). The study's Lines tab
shows every line's sheet.
";

/// A new line as `pack.toml` gives it, in its new lines' part.
#[derive(Clone, Debug, Deserialize)]
pub struct Provisional {
    pub folder: String,
    pub texts: Vec<String>,
}

impl Provisional {
    /// The game says it: a line of its catalog (since step 2), bundled
    /// as a `[[line]]`; else a `[[provisional]]` placeholder, as a line
    /// our own announcer leaves unsaid is ([`UNSAID`]).
    pub fn built(&self) -> bool {
        ddi_library::announcer::Line::parse(&self.folder).is_some()
            && !UNSAID.contains(&self.folder.as_str())
    }
}

/// Lines of the game's catalog our own announcer has no take of, their
/// placeholders kept provisional: none today. (Spot ahead was here until
/// round S6c gave Clank its takes, behind Extra lines until round R5D;
/// Rough's remark until round S9 gave Clank mild, encouraging takes,
/// said once a rough stretch: plan `announcer-revamp`, 2.14 item 28,
/// decided 2026-12-18.)
pub const UNSAID: [&str; 0] = [];

#[derive(Deserialize)]
struct PackFile {
    #[serde(default)]
    line: Vec<Provisional>,
    #[serde(default)]
    provisional: Vec<Provisional>,
}

/// Where the part made here begins in `pack_toml`.
fn part_at(pack_toml: &str) -> Result<usize, String> {
    pack_toml
        .find(NEW_HEADING)
        .or_else(|| pack_toml.find(TOML_HEADING))
        .ok_or_else(|| "pack.toml has no new lines' heading".to_string())
}

/// The new lines of a pack file, in the file's order: those the game
/// says (each a `[[line]]` of the part made here, or a provisional one
/// the catalog knows now), then the provisional ones.
pub fn provisional(pack_toml: &str) -> Result<Vec<Provisional>, String> {
    let part = &pack_toml[part_at(pack_toml)?..];
    let file = toml::from_str::<PackFile>(part).map_err(|e| e.to_string())?;
    let all: Vec<Provisional> = file.line.into_iter().chain(file.provisional).collect();
    let (built, rest): (Vec<_>, Vec<_>) = all.into_iter().partition(Provisional::built);
    Ok(built.into_iter().chain(rest).collect())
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

/// `pack.toml`'s new lines' part, from its heading to the end.
pub fn toml_section(rules: &Rules, lines: &[Provisional]) -> Result<String, String> {
    let all = sheets::sheets(rules, &crate::packs::lines());
    let of = sheets_of(&all, lines)?;
    let mut out = String::new();
    out.push_str(NEW_HEADING);
    out.push('\n');
    out.push_str(
        "# The announcer revamp's new lines the game says (plan `announcer-revamp`,
# section 2.16's steps 2 to 6), bundled as every [[line]] is, their texts
# drafted to be rewritten. The comment above each is its line's sheet, as
# the study shows it, made by `cargo run -p ddi-director-study --bin
# sheets -- --write` (edit the sheets in the study's src/sheets.rs; the
# texts here are kept).
",
    );
    let mut provisional = false;
    for (p, s) in lines.iter().zip(&of) {
        if p.built() {
            out.push('\n');
            out.push_str(&sheets::pack_comment(s));
            out.push_str("\n[[line]]\n");
            out.push_str(&format!("folder = {}\n", quoted(&p.folder)));
            texts(&mut out, &p.texts);
            continue;
        }
        if !provisional {
            provisional = true;
            out.push('\n');
            provisional_heading(&mut out);
        }
        out.push('\n');
        out.push_str(&sheets::pack_comment(s));
        out.push_str("\n[[provisional]]\n");
        out.push_str(&format!("folder = {}  # provisional\n", quoted(&p.folder)));
        texts(&mut out, &p.texts);
    }
    Ok(out)
}

fn texts(out: &mut String, texts: &[String]) {
    out.push_str("texts = [\n");
    for t in texts {
        out.push_str(&format!("  {},\n", quoted(t)));
    }
    out.push_str("]\n");
}

/// The provisional lines' heading and what it says of them.
fn provisional_heading(out: &mut String) {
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
}

/// `pack.toml` with its new lines' part made again.
pub fn apply_toml(old: &str, section: &str) -> Result<String, String> {
    let at = part_at(old)?;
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
