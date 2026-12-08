//! `gen-emotes`: the bundled emotes' indexes.
//!
//! - The index of those Settings' pictures of a room's chat show where
//!   real ones are not to be had (round EM, `ddi_chat::picture`):
//!   `assets/emotes/samples/` (the maintainer's own drawings, none yet) and
//!   the eight of `assets/emotes/noto/` the pictures take, written to
//!   `target/emotes/index.json`, which the web fetches the first time a
//!   chat picture is wanted. Desktop reads the folders in place by the
//!   same rule (`ddi_chat::picture::Index::from_files`).
//! - The table of Noto's sequences a room's chat draws as emotes (round
//!   EM2, `ddi_chat::emoji`): every `emoji_u<stem>.png` of
//!   `assets/emotes/noto/`, sorted, each single character Unicode presents
//!   as text marked (no `Emoji_Presentation`: an emoji only with U+FE0F
//!   after it), one that is no emoji character at all (a lone combining
//!   keycap) left out; written to `crates/chat/src/emoji/noto.txt`, which
//!   both shells carry (committed, checked fresh by
//!   `the_emoji_table_is_fresh`).

use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use ddi_chat::picture::{Index, SAMPLES};

use crate::repo_root;

/// The index of the folders under `dir` (`assets/emotes/`), and what was
/// skipped and why.
pub(crate) fn index_of(dir: &Path) -> Result<(Index, Vec<ddi_chat::picture::Skipped>)> {
    // Its notes and records are not emotes (`Index::from_folders` keeps
    // the images alone).
    let list = |sub: &str| -> Result<Vec<String>> {
        let path = dir.join(sub);
        if !path.is_dir() {
            return Ok(Vec::new());
        }
        let mut out = Vec::new();
        for e in fs::read_dir(&path).with_context(|| path.display().to_string())? {
            let e = e?;
            if e.file_type()?.is_file() {
                out.push(e.file_name().to_string_lossy().into_owned());
            }
        }
        Ok(out)
    };
    // The game's limits (`ddi_chat::picture::SAMPLE_FILES_MOST`,
    // `SAMPLE_BYTES_MOST`), applied by the index itself: the web gets
    // what desktop reads in place, and each file left out is said.
    let size = |n: &str| -> Result<Option<u64>> { Ok(Some(fs::metadata(dir.join(SAMPLES).join(n))?.len())) };
    let read = |n: &str| -> Result<Option<Vec<u8>>> { Ok(Some(fs::read(dir.join(SAMPLES).join(n))?)) };
    Index::from_folders(list, size, read)
}

/// The line `gen-emotes` prints of a file it left out of the index.
pub(crate) fn left_out(s: &ddi_chat::picture::Skipped) -> String {
    format!("assets/emotes/{}/{}: left out: {}", s.folder, s.file, s.why)
}

/// The chat's emoji table from the file names in `dir`
/// (`assets/emotes/noto/`): its text, and the sequences left out (no emoji
/// character).
pub(crate) fn emoji_table(dir: &Path) -> Result<(String, Vec<String>)> {
    use unicode_properties::{EmojiStatus, UnicodeEmoji};
    let mut stems = Vec::new();
    for e in fs::read_dir(dir).with_context(|| dir.display().to_string())? {
        let name = e?.file_name().to_string_lossy().into_owned();
        if let Some(stem) = name.strip_prefix("emoji_u").and_then(|s| s.strip_suffix(".png")) {
            stems.push(stem.to_string());
        }
    }
    stems.sort();
    let mut lines = Vec::new();
    let mut left_out = Vec::new();
    for stem in stems {
        let cps: Option<Vec<char>> = stem
            .split('_')
            .map(|h| u32::from_str_radix(h, 16).ok().and_then(char::from_u32))
            .collect();
        let Some(cps) = cps else {
            left_out.push(stem);
            continue;
        };
        if stem != ddi_chat::emoji::stem(&cps.iter().collect::<String>()) || cps.contains(&'\u{fe0f}') {
            // Not a name the game would make from a cluster.
            left_out.push(stem);
            continue;
        }
        match cps[..] {
            [c] => match c.emoji_status() {
                EmojiStatus::NonEmoji | EmojiStatus::NonEmojiButEmojiComponent => left_out.push(stem),
                EmojiStatus::EmojiPresentation
                | EmojiStatus::EmojiPresentationAndModifierBase
                | EmojiStatus::EmojiPresentationAndEmojiComponent
                | EmojiStatus::EmojiPresentationAndModifierAndEmojiComponent => lines.push(stem),
                _ => lines.push(format!("{stem} text")),
            },
            _ => lines.push(stem),
        }
    }
    let mut text = format!(
        "// Noto's emoji with an image in assets/emotes/noto/ ({} of its files), by `xtask gen-emotes`: do not edit.\n",
        lines.len()
    );
    for l in &lines {
        text.push_str(l);
        text.push('\n');
    }
    Ok((text, left_out))
}

pub(crate) fn gen_emotes(check: bool) -> Result<()> {
    let root = repo_root();
    let (table, not_emoji) = emoji_table(&root.join("assets/emotes/noto"))?;
    for l in &not_emoji {
        eprintln!("assets/emotes/noto: emoji_u{l}.png: no emoji of its own; not in the chat's table");
    }
    let out = root.join("crates/chat/src/emoji/noto.txt");
    let name = "crates/chat/src/emoji/noto.txt";
    if crate::generated(&out, &table, check, name, "gen-emotes")? {
        println!("wrote {name} ({} sequences)", table.lines().count() - 1);
    }
    let (index, skipped) = index_of(&root.join("assets/emotes"))?;
    for s in &skipped {
        eprintln!("{}", left_out(s));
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

    /// Decision 18 of 2026-12-08: the game's limits for the samples
    /// (`ddi_chat::picture`), each file left out said: past the files
    /// looked at, larger than a sample may be (a sparse file: nothing
    /// written), a name that is no word. Made-up files in a scratch
    /// folder.
    #[test]
    fn the_samples_are_held_to_the_games_limits_and_each_left_out_is_said() {
        use ddi_chat::picture::{SAMPLE_BYTES_MOST, SAMPLE_FILES_MOST, SAMPLES_MOST};
        let dir = std::env::temp_dir().join(format!("ddi-gen-emotes-limits-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("samples")).unwrap();
        fs::create_dir_all(dir.join("noto")).unwrap();
        fs::write(dir.join("samples/README.md"), "x").unwrap();
        fs::File::create(dir.join("samples/a0big.png"))
            .unwrap()
            .set_len(SAMPLE_BYTES_MOST + 1)
            .unwrap();
        fs::write(dir.join("samples/a1 no word.png"), png()).unwrap();
        for k in 0..SAMPLE_FILES_MOST {
            fs::write(dir.join(format!("samples/s{k:02}.png")), png()).unwrap();
        }
        let (index, skipped) = index_of(&dir).unwrap();
        assert_eq!(index.emotes.len(), SAMPLES_MOST);
        let lines: Vec<String> = skipped.iter().map(left_out).collect();
        let said = |line: String| assert!(lines.contains(&line), "{line} in {lines:#?}");
        said(format!("assets/emotes/samples/a0big.png: left out: larger than {SAMPLE_BYTES_MOST} bytes"));
        said(format!(
            "assets/emotes/samples/s{:02}.png: left out: past the {SAMPLE_FILES_MOST} sample files looked at",
            SAMPLE_FILES_MOST - 1
        ));
        said("assets/emotes/samples/a1 no word.png: left out: its name is no word (1 to 32 of letters, digits and _)".into());
        said(format!("assets/emotes/samples/s{SAMPLES_MOST:02}.png: left out: past the {SAMPLES_MOST} samples read"));
        assert!(!lines.iter().any(|l| l.contains("README")), "{lines:#?}");
        // Every file but the notes is an emote or said: none in silence.
        assert_eq!(index.emotes.len() + skipped.len(), SAMPLE_FILES_MOST + 2);
        let _ = fs::remove_dir_all(&dir);
    }

    /// The chat's emoji table is the folder's, as the generator writes it
    /// (committed: both shells carry it); a lone combining keycap and
    /// Noto's private-use character are the files it leaves out.
    #[test]
    fn the_emoji_table_is_fresh() {
        let root = repo_root();
        let (table, left_out) = emoji_table(&root.join("assets/emotes/noto")).unwrap();
        let had = fs::read_to_string(root.join("crates/chat/src/emoji/noto.txt")).unwrap();
        assert!(had == table, "crates/chat/src/emoji/noto.txt is stale: run `cargo run -p xtask -- gen-emotes`");
        assert_eq!(table, ddi_chat::emoji::TABLE);
        assert_eq!(left_out, ["20e3", "fe82b"]);
        // What Unicode presents as text is marked; what it presents as
        // emoji is not.
        for (stem, text) in [("0023", true), ("00a9", true), ("2764", true), ("1f602", false), ("231a", false)] {
            let line = table.lines().find(|l| l.split(' ').next() == Some(stem)).unwrap();
            assert_eq!(line.ends_with(" text"), text, "{line}");
        }
    }

    /// The repository's own folder reads with nothing skipped.
    #[test]
    fn the_bundled_emotes_read() {
        let (index, skipped) = index_of(&repo_root().join("assets/emotes")).unwrap();
        assert!(skipped.is_empty(), "{skipped:?}");
        assert!(index.emotes.iter().any(|e| e.kind == ddi_chat::picture::Kind::Emoji));
        // Of the whole set in the folder, the pictures' eight.
        let files: Vec<&str> = index.emotes.iter().map(|e| e.file.trim_start_matches("noto/")).collect();
        assert_eq!(files, ddi_chat::picture::PICTURE_EMOJI);
    }
}
