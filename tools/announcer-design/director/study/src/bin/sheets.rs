//! Every line's sheet, for a person who writes its text (round AV3).
//!
//! ```sh
//! cargo run -p ddi-director-study --bin sheets            # every sheet, as text
//! cargo run -p ddi-director-study --bin sheets -- --write # pack.toml and section 2.19
//! cargo run -p ddi-director-study --bin sheets -- --rules # the rules in sentences
//! ```
//!
//! `--write` makes the comments above `pack.toml`'s provisional lines and
//! the revamp document's section 2.19 again from the sheets; their texts
//! are kept. `tests/sheets.rs` checks both are as the sheets say.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    if let Err(e) = native::main() {
        eprintln!("sheets: {e}");
        std::process::exit(1);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use ddi_director_study::{explain, files, packs, sheets};
    use ddi_voice_director::Rules;
    use std::path::{Path, PathBuf};

    fn root() -> PathBuf {
        let up = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
        up.canonicalize().unwrap_or(up)
    }

    fn read(p: &Path) -> Result<String, String> {
        std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
    }

    fn write(p: &Path, text: &str) -> Result<(), String> {
        if read(p)? == text {
            println!("as it was: {}", p.display());
            return Ok(());
        }
        std::fs::write(p, text).map_err(|e| format!("{}: {e}", p.display()))?;
        println!("wrote {}", p.display());
        Ok(())
    }

    pub fn main() -> Result<(), String> {
        let rules = Rules::default();
        let root = root();
        if std::env::args().any(|a| a == "--write") {
            let toml_path = root.join("tools/announcer-design/pack.toml");
            let doc_path = root.join("docs/plans/announcer-revamp.md");
            let toml = read(&toml_path)?;
            let lines = files::provisional(&toml)?;
            let section = files::toml_section(&rules, &lines)?;
            write(&toml_path, &files::apply_toml(&toml, &section)?)?;
            let doc = read(&doc_path)?;
            let section = files::doc_section(&rules, &lines)?;
            write(&doc_path, &files::apply_doc(&doc, &section)?)?;
            return Ok(());
        }
        if std::env::args().any(|a| a == "--rules") {
            for p in explain::sentences(&rules) {
                println!("{}", p.title);
                for s in p.sentences {
                    println!("- {s}");
                }
                println!();
            }
            return Ok(());
        }
        for s in sheets::sheets(&rules, &packs::lines()) {
            println!("{}\n", sheets::markdown(&s, &[]));
        }
        Ok(())
    }
}
