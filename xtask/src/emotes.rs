//! `gen-emotes`: the index of the bundled emotes Settings' pictures of a
//! room's chat show where real ones are not to be had (round EM,
//! `ddi_chat::picture`): `assets/emotes/samples/` (the maintainer's own
//! drawings, none yet) and `assets/emotes/noto/` (a few of Noto's emoji),
//! written to `target/emotes/index.json`, which the web fetches the first
//! time a chat picture is wanted. Desktop reads the folders in place by the
//! same rule (`ddi_chat::picture::Index::from_files`).

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use ddi_chat::picture::{Index, NOTO, SAMPLES};

use crate::repo_root;

/// The index of the folders under `dir` (`assets/emotes/`), and what was
/// skipped and why.
pub(crate) fn index_of(dir: &Path) -> Result<(Index, Vec<ddi_chat::picture::Skipped>)> {
    let names = |sub: &str| -> Result<Vec<String>> {
        let path = dir.join(sub);
        if !path.is_dir() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for e in fs::read_dir(&path).with_context(|| path.display().to_string())? {
            let e = e?;
            let name = e.file_name().to_string_lossy().into_owned();
            // Its notes and records are not emotes.
            if e.file_type()?.is_file() && ddi_chat::picture::listed(&name) {
                out.push(name);
            }
        }
        out.sort();
        Ok(out)
    };
    let samples = names(SAMPLES)?
        .into_iter()
        .map(|n| {
            let bytes = fs::read(dir.join(SAMPLES).join(&n))?;
            Ok((n, bytes))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(Index::from_files(&samples, &names(NOTO)?))
}

pub(crate) fn gen_emotes(check: bool) -> Result<()> {
    let root = repo_root();
    let (index, skipped) = index_of(&root.join("assets/emotes"))?;
    for s in &skipped {
        eprintln!("assets/emotes: {}: {}", s.file, s.why);
    }
    let json = serde_json::to_string(&index)? + "\n";
    let out = root.join("target/emotes/index.json");
    let name = out.display().to_string();
    if crate::generated(&out, &json, check, &name, "gen-emotes")? {
        println!("wrote {name} ({} emotes)", index.emotes.len());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG of one pixel, made here.
    fn png() -> Vec<u8> {
        let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
        let mut chunk = |kind: &[u8], data: &[u8]| {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out.extend_from_slice(&[0; 4]);
        };
        let mut ihdr = 1u32.to_be_bytes().to_vec();
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(b"IHDR", &ihdr);
        chunk(b"IDAT", &[0]);
        chunk(b"IEND", &[]);
        out
    }

    /// The maintainer's folder: empty, the emoji alone; with files, each
    /// image a sample before the emoji, the notes beside them left out.
    #[test]
    fn the_samples_folder_empty_and_with_files() {
        let dir = std::env::temp_dir().join(format!("ddi-gen-emotes-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("samples")).unwrap();
        fs::create_dir_all(dir.join("noto")).unwrap();
        fs::write(dir.join("noto/emoji_u1f602.png"), png()).unwrap();
        fs::write(dir.join("noto/LICENSE"), "x").unwrap();
        fs::write(dir.join("samples/README.md"), "x").unwrap();
        fs::write(dir.join("samples/PROVENANCE.toml"), "x").unwrap();
        let (index, skipped) = index_of(&dir).unwrap();
        assert_eq!(index.emotes.iter().map(|e| e.word.as_str()).collect::<Vec<_>>(), ["😂"]);
        assert!(skipped.is_empty(), "{skipped:?}");
        fs::write(dir.join("samples/ddiHi.png"), png()).unwrap();
        fs::write(dir.join("samples/notes.txt"), "x").unwrap();
        fs::write(dir.join("samples/no word.png"), png()).unwrap();
        let (index, skipped) = index_of(&dir).unwrap();
        assert_eq!(index.emotes.iter().map(|e| e.word.as_str()).collect::<Vec<_>>(), ["ddiHi", "😂"]);
        assert_eq!(index.emotes[0].file, "samples/ddiHi.png");
        assert_eq!(skipped.len(), 1);
        let _ = fs::remove_dir_all(&dir);
        // No folder at all: nothing.
        let (index, _) = index_of(&dir).unwrap();
        assert!(index.emotes.is_empty());
    }

    /// The repository's own folder reads with nothing skipped.
    #[test]
    fn the_bundled_emotes_read() {
        let (index, skipped) = index_of(&repo_root().join("assets/emotes")).unwrap();
        assert!(skipped.is_empty(), "{skipped:?}");
        assert!(index.emotes.iter().any(|e| e.kind == ddi_chat::picture::Kind::Emoji));
    }
}
