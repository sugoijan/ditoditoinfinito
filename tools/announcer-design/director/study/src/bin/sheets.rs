//! Every line's sheet, for a person who writes its text (round AV3).
//!
//! ```sh
//! cargo run -p ddi-director-study --bin sheets            # every sheet, as text
//! cargo run -p ddi-director-study --bin sheets -- --write # pack.toml and SHEETS.md
//! cargo run -p ddi-director-study --bin sheets -- --rules # the rules in sentences
//! ```
//!
//! `--write` makes the comments above `pack.toml`'s provisional lines and
//! the sheets' file beside the study, `director/SHEETS.md`, again from the
//! sheets; their texts are kept. `tests/sheets.rs` checks both are as the
//! sheets say.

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
        if read(p).ok().as_deref() == Some(text) {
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
            let toml = read(&toml_path)?;
            let lines = files::provisional(&toml)?;
            let section = files::toml_section(&rules, &lines)?;
            write(&toml_path, &files::apply_toml(&toml, &section)?)?;
            write(
                &root.join(files::DOC_PATH),
                &files::doc_file(&rules, &lines)?,
            )?;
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
