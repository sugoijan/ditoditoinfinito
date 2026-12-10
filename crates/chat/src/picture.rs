//! The emotes of Settings' pictures of a room's chat (round EM,
//! `docs/plans/multiplayer-twitch.md`, "Round EM"): what the pictures'
//! scripted chat (`ddi_shell::chat_scene`) shows in place of the shapes
//! drawn in code.
//!
//! - **Real global emotes**, read when a chooser that shows a chat
//!   picture is opened, by the real chat's code ([`crate::global::GlobalSets`],
//!   [`crate::cache`]): from each provider's global set [`ANIMATED`]
//!   animated and [`STILL`] still emotes by [`crate::global::GlobalSets::assortment`]'s
//!   rule, never a channel's.
//! - **The fallback**, bundled (`assets/emotes/`): the maintainer's own
//!   sample emotes (`assets/emotes/samples/`, none yet) before a few of
//!   Noto's emoji (`assets/emotes/noto/`), each an image the emote
//!   decoder already takes ([`crate::anim`]: PNG, APNG, GIF, WebP, JPEG).
//!   Its [`Index`] is made from the folders' files by the same rule on
//!   desktop (read in place) and by `xtask gen-emotes` for the web
//!   (`emotes/index.json`).
//!
//! Pure: the shells read the folders and the files.

use serde::{Deserialize, Serialize};

use crate::anim::{self, Verdict};
use crate::emotes::{Emote, Image, List, Provider};

/// Still emotes taken from each provider's global set for the pictures.
pub const STILL: usize = 3;
/// Animated emotes taken from each provider's global set beside them
/// (more still ones where a provider has none: FrankerFaceZ's).
pub const ANIMATED: usize = 1;
/// The maintainer's sample emotes read at most.
pub const SAMPLES_MOST: usize = 24;
/// The sample files looked at at most ([`Index::from_folders`]): twice
/// [`SAMPLES_MOST`], so that a few refused leave room for the rest. One
/// set of limits for every reader of the folder (desktop's in place,
/// `xtask gen-emotes`'s for the web), which says each file past it.
pub const SAMPLE_FILES_MOST: usize = SAMPLES_MOST * 2;
/// A sample file's bytes at most: the emote decoder's bound
/// ([`crate::anim::MOST_BYTES`]); one larger is left out unread.
pub const SAMPLE_BYTES_MOST: u64 = anim::MOST_BYTES as u64;
/// A sample emote's word (its file's name without the extension): 1 to
/// 32 of ASCII letters, digits and underscores, as an emote's word is
/// typed in a chat.
pub const WORD_MOST: usize = 32;
/// The file name extensions a sample may have: the formats the emote
/// decoder takes ([`crate::anim::probe`]).
pub const EXTENSIONS: [&str; 5] = ["png", "gif", "webp", "jpg", "jpeg"];
/// The folders under `emotes/`: the maintainer's samples and Noto's
/// emoji.
pub const SAMPLES: &str = "samples";
pub const NOTO: &str = "noto";
/// The emoji the pictures take of Noto's whole set (round EM2: the folder
/// holds every image, [`crate::emoji`]): eight people send in a chat's
/// hype (😂 🔥 🎉 ❤ 👏 😍 💯 🙌), in file name order.
pub const PICTURE_EMOJI: [&str; 8] = [
    "emoji_u1f389.png",
    "emoji_u1f44f.png",
    "emoji_u1f4af.png",
    "emoji_u1f525.png",
    "emoji_u1f602.png",
    "emoji_u1f60d.png",
    "emoji_u1f64c.png",
    "emoji_u2764.png",
];

/// Where a fallback emote comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The maintainer's own (`emotes/samples/`).
    Sample,
    /// Noto's emoji (`emotes/noto/`).
    Emoji,
}

/// A fallback emote: its word, its file under `emotes/`, whether it moves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub word: String,
    pub file: String,
    pub kind: Kind,
    pub animated: bool,
}

/// The fallback's emotes, samples first, each kind by file name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Index {
    pub emotes: Vec<Entry>,
}

/// Why a file in the folders is not an emote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    /// Its folder under `emotes/` ([`SAMPLES`] or [`NOTO`]).
    pub folder: &'static str,
    pub file: String,
    pub why: Left,
}

/// Why a file in the folders is not an emote, a kind of the crate's own
/// (round LW: what a record says of it, as it is; the word a sample's name
/// gives is never in it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    /// Past the [`SAMPLE_FILES_MOST`] sample files looked at.
    PastFiles,
    /// Larger than [`SAMPLE_BYTES_MOST`].
    TooLarge,
    /// Not read.
    Unreadable,
    /// Its name has no extension.
    NoExtension,
    /// Not one of [`EXTENSIONS`].
    NotAnImage,
    /// Its name is no word.
    NoWord,
    /// Its word is an earlier sample's.
    WordTaken,
    /// Past the [`SAMPLES_MOST`] samples read.
    PastSamples,
    /// An image the emotes refuse.
    Image(anim::Refusal),
    /// In Noto's folder, no emoji image's name.
    NotNoto,
}

impl std::fmt::Display for Left {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Left::PastFiles => write!(f, "past the {SAMPLE_FILES_MOST} sample files looked at"),
            Left::TooLarge => write!(f, "larger than {SAMPLE_BYTES_MOST} bytes"),
            Left::Unreadable => f.write_str("could not be read"),
            Left::NoExtension => f.write_str("no extension"),
            Left::NotAnImage => write!(f, "not an image the emotes take ({})", EXTENSIONS.join(", ")),
            Left::NoWord => write!(f, "its name is no word (1 to {WORD_MOST} of letters, digits and _)"),
            Left::WordTaken => f.write_str("its word is an earlier sample's"),
            Left::PastSamples => write!(f, "past the {SAMPLES_MOST} samples read"),
            Left::Image(r) => r.fmt(f),
            Left::NotNoto => f.write_str("not one of Noto's emoji images (emoji_u<hex>.png)"),
        }
    }
}

/// Whether a file in the folders is read at all: an image's name (one of
/// [`EXTENSIONS`]), not hidden. Notes beside them (a README, a
/// `PROVENANCE.toml`, a licence) are not.
pub fn listed(name: &str) -> bool {
    !name.starts_with('.')
        && name
            .rsplit_once('.')
            .is_some_and(|(_, ext)| EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()))
}

/// A sample's word from its file name, or why not.
pub fn sample_word(name: &str) -> Result<String, Left> {
    let (stem, ext) = name.rsplit_once('.').ok_or(Left::NoExtension)?;
    if !EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()) {
        return Err(Left::NotAnImage);
    }
    if stem.is_empty()
        || stem.len() > WORD_MOST
        || !stem.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(Left::NoWord);
    }
    Ok(stem.to_string())
}

/// The emoji a Noto image file names (`emoji_u1f602.png`: 😂;
/// `emoji_u0023_20e3.png`: #⃣), or none.
pub fn emoji_word(name: &str) -> Option<String> {
    let hex = name.strip_prefix("emoji_u")?.strip_suffix(".png")?;
    hex.split('_')
        .map(|h| u32::from_str_radix(h, 16).ok().and_then(char::from_u32))
        .collect()
}

/// The Noto image file of an emoji (one grapheme): its code points in hex
/// joined by `_`, the emoji presentation selector (U+FE0F) left out as
/// Noto's file names leave it (`❤️`: `emoji_u2764.png`).
pub fn emoji_file(grapheme: &str) -> String {
    crate::emoji::file(&crate::emoji::stem(grapheme))
}

impl Index {
    /// The index of the bundled emotes' folders, as the game reads them
    /// in place and `xtask gen-emotes` writes them for the web: the files
    /// of [`SAMPLES`] and [`NOTO`] (`list` gives a folder's file names)
    /// that are [`listed`], by name; of the samples the first
    /// [`SAMPLE_FILES_MOST`], each at most [`SAMPLE_BYTES_MOST`] (`size`
    /// gives a sample's bytes before it is read, `read` its bytes; none
    /// where it cannot be read), then [`Index::from_files`]. Every sample
    /// left out is said with why, beside the index. The crate reads
    /// nothing itself; each reader its own way with a folder that cannot
    /// be read.
    pub fn from_folders<E>(
        mut list: impl FnMut(&str) -> Result<Vec<String>, E>,
        mut size: impl FnMut(&str) -> Result<Option<u64>, E>,
        mut read: impl FnMut(&str) -> Result<Option<Vec<u8>>, E>,
    ) -> Result<(Index, Vec<Skipped>), E> {
        let mut names = |sub: &str| -> Result<Vec<String>, E> {
            let mut out: Vec<String> = list(sub)?.into_iter().filter(|n| listed(n)).collect();
            out.sort();
            Ok(out)
        };
        let mut skipped = Vec::new();
        let mut samples = Vec::new();
        for (k, n) in names(SAMPLES)?.into_iter().enumerate() {
            let why = if k >= SAMPLE_FILES_MOST {
                Some(Left::PastFiles)
            } else {
                match size(&n)? {
                    None => Some(Left::Unreadable),
                    Some(b) if b > SAMPLE_BYTES_MOST => {
                        Some(Left::TooLarge)
                    }
                    Some(_) => match read(&n)? {
                        None => Some(Left::Unreadable),
                        Some(bytes) if bytes.len() as u64 > SAMPLE_BYTES_MOST => {
                            Some(Left::TooLarge)
                        }
                        Some(bytes) => {
                            samples.push((n.clone(), bytes));
                            None
                        }
                    },
                }
            };
            if let Some(why) = why {
                skipped.push(Skipped {
                    folder: SAMPLES,
                    file: n,
                    why,
                });
            }
        }
        let (index, more) = Index::from_files(&samples, &names(NOTO)?);
        skipped.extend(more);
        Ok((index, skipped))
    }

    /// The index of the folders' files: `samples` (file name and bytes,
    /// each read before it is taken: an image the decoder refuses is
    /// skipped, as is a name that is no word or a word taken), at most
    /// [`SAMPLES_MOST`], then `emoji` (Noto's file names: those of
    /// [`PICTURE_EMOJI`] among them, the rest of the set passed over in
    /// silence); each kind by file name. What was skipped and why, beside
    /// it.
    pub fn from_files(samples: &[(String, Vec<u8>)], emoji: &[String]) -> (Index, Vec<Skipped>) {
        let mut skipped = Vec::new();
        let mut emotes: Vec<Entry> = Vec::new();
        let mut samples: Vec<&(String, Vec<u8>)> = samples.iter().collect();
        samples.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, bytes) in samples {
            let skip = |why: Left| Skipped {
                folder: SAMPLES,
                file: name.clone(),
                why,
            };
            let word = match sample_word(name) {
                Ok(w) => w,
                Err(why) => {
                    skipped.push(skip(why));
                    continue;
                }
            };
            if emotes.iter().any(|e| e.word == word) {
                skipped.push(skip(Left::WordTaken));
                continue;
            }
            if emotes.len() == SAMPLES_MOST {
                skipped.push(skip(Left::PastSamples));
                continue;
            }
            let probe = match anim::probe(bytes) {
                Ok(p) => p,
                Err(e) => {
                    skipped.push(skip(Left::Image(e)));
                    continue;
                }
            };
            emotes.push(Entry {
                word,
                file: format!("{SAMPLES}/{name}"),
                kind: Kind::Sample,
                animated: matches!(probe.verdict(), Verdict::Animated(_)),
            });
        }
        let mut emoji: Vec<&String> = emoji
            .iter()
            .filter(|n| emoji_word(n).is_none() || PICTURE_EMOJI.contains(&n.as_str()))
            .collect();
        emoji.sort();
        for name in emoji {
            match emoji_word(name) {
                Some(word) => emotes.push(Entry {
                    word,
                    file: format!("{NOTO}/{name}"),
                    kind: Kind::Emoji,
                    animated: false,
                }),
                None => skipped.push(Skipped {
                    folder: NOTO,
                    file: name.clone(),
                    why: Left::NotNoto,
                }),
            }
        }
        (Index { emotes }, skipped)
    }

    /// Its emotes as a chat's (word, emote, image): each a test emote
    /// (never a provider's), its id its file, its image `base` and the
    /// file (`base`: the `emotes/` folder's address, ending in `/`).
    pub fn list(&self, base: &str) -> List {
        self.emotes
            .iter()
            .map(|e| {
                let emote = Emote::new(Provider::Test, e.file.clone());
                (
                    e.word.clone(),
                    if e.animated { emote.moving() } else { emote },
                    Image {
                        url: format!("{base}{}", e.file),
                        proxy: None,
                    },
                )
            })
            .collect()
    }

    /// Read from its JSON (`emotes/index.json`), entries that could not
    /// be the generator's left out (a file outside its folder).
    pub fn read(text: &str) -> Option<Index> {
        let mut index: Index = serde_json::from_str(text).ok()?;
        index.emotes.retain(|e| {
            let folder = match e.kind {
                Kind::Sample => SAMPLES,
                Kind::Emoji => NOTO,
            };
            e.file
                .strip_prefix(folder)
                .and_then(|r| r.strip_prefix('/'))
                .is_some_and(|name| !name.is_empty() && !name.contains(['/', '\\']) && !name.starts_with('.'))
        });
        Some(index)
    }
}

/// The emotes a picture shows, in the order its chat's slots take them:
/// the providers' (or the fallback's) turn by turn, so that the first
/// few slots show every provider's.
pub fn interleaved(list: &List) -> List {
    type Item = (String, Emote, Image);
    let mut by: Vec<(Provider, Vec<&Item>)> = Vec::new();
    for item in list {
        match by.iter_mut().find(|(p, _)| *p == item.1.provider) {
            Some((_, v)) => v.push(item),
            None => by.push((item.1.provider, vec![item])),
        }
    }
    let most = by.iter().map(|(_, v)| v.len()).max().unwrap_or(0);
    let mut out = Vec::with_capacity(list.len());
    for k in 0..most {
        for (_, v) in &by {
            if let Some(item) = v.get(k) {
                out.push((*item).clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A one-pixel PNG, made here.
    fn png() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"\x89PNG\r\n\x1a\n");
        let chunk = |out: &mut Vec<u8>, kind: &[u8], data: &[u8]| {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(kind);
            out.extend_from_slice(data);
            out.extend_from_slice(&[0, 0, 0, 0]);
        };
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&1u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &[0]);
        chunk(&mut out, b"IEND", &[]);
        out
    }

    #[test]
    fn emoji_files_and_words_go_both_ways() {
        assert_eq!(emoji_word("emoji_u1f602.png").as_deref(), Some("😂"));
        assert_eq!(emoji_word("emoji_u0023_20e3.png").as_deref(), Some("#\u{20e3}"));
        assert_eq!(emoji_word("emoji_uzz.png"), None);
        assert_eq!(emoji_word("other.png"), None);
        assert_eq!(emoji_file("😂"), "emoji_u1f602.png");
        assert_eq!(emoji_file("❤\u{fe0f}"), "emoji_u2764.png");
        assert_eq!(emoji_file("#\u{fe0f}\u{20e3}"), "emoji_u0023_20e3.png");
        assert_eq!(emoji_file("👍🏽"), "emoji_u1f44d_1f3fd.png");
        assert!(listed("a.PNG") && listed("b.webp") && listed("c.jpeg"));
        assert!(!listed("README.md") && !listed("PROVENANCE.toml") && !listed("LICENSE") && !listed(".x.png"));
    }

    /// Samples first (by name, each read, a refused image or a name that
    /// is no word skipped and said), then the emoji; the index reads back
    /// as written; a file outside its folder is never taken from JSON.
    #[test]
    fn the_index_is_made_from_the_folders() {
        let samples = vec![
            ("zeta.png".to_string(), png()),
            ("alpha.gif".to_string(), b"GIF89a broken".to_vec()),
            ("has space.png".to_string(), png()),
            ("PROVENANCE.toml".to_string(), b"x".to_vec()),
            ("Beta_2.webp".to_string(), b"RIFF\0\0\0\0WEBPnope".to_vec()),
            ("ok.png".to_string(), png()),
        ];
        let emoji = vec![
            "emoji_u1f602.png".to_string(),
            "emoji_u2764.png".into(),
            "LICENSE".into(),
            // Of the set, but not one the pictures take: passed over.
            "emoji_u1f600.png".into(),
            "emoji_u0023_20e3.png".into(),
        ];
        let (index, skipped) = Index::from_files(&samples, &emoji);
        let words: Vec<(&str, Kind)> = index.emotes.iter().map(|e| (e.word.as_str(), e.kind)).collect();
        assert_eq!(
            words,
            [("ok", Kind::Sample), ("zeta", Kind::Sample), ("😂", Kind::Emoji), ("❤", Kind::Emoji)]
        );
        assert_eq!(index.emotes[0].file, "samples/ok.png");
        assert_eq!(index.emotes[2].file, "noto/emoji_u1f602.png");
        let skipped: Vec<&str> = skipped.iter().map(|s| s.file.as_str()).collect();
        assert_eq!(skipped, ["Beta_2.webp", "PROVENANCE.toml", "alpha.gif", "has space.png", "LICENSE"]);
        let text = serde_json::to_string(&index).unwrap();
        assert_eq!(Index::read(&text), Some(index.clone()));
        let hostile = r#"{"emotes":[{"word":"a","file":"samples/../x.png","kind":"sample","animated":false},
            {"word":"b","file":"noto/emoji_u1f602.png","kind":"emoji","animated":false},
            {"word":"c","file":"samples/.hidden.png","kind":"sample","animated":false},
            {"word":"d","file":"noto/sub/x.png","kind":"emoji","animated":false}]}"#;
        let read = Index::read(hostile).unwrap();
        assert_eq!(read.emotes.iter().map(|e| e.word.as_str()).collect::<Vec<_>>(), ["b"]);
        // As a chat's emotes: test emotes, never a provider's, at the base.
        let list = index.list("emotes/");
        assert_eq!(list[0].1, Emote::new(Provider::Test, "samples/ok.png"));
        assert_eq!(list[0].2.url, "emotes/samples/ok.png");
        assert!(list.iter().all(|(_, e, i)| e.provider == Provider::Test && i.proxy.is_none()));
    }

    /// Decision 18 of 2026-12-08: one set of limits for every reader of
    /// the folders, each sample left out said with why: past the files
    /// looked at, too large (never read), not readable.
    #[test]
    fn the_folders_limits_say_each_file_left_out() {
        let mut names: Vec<String> = (0..SAMPLE_FILES_MOST + 2).map(|k| format!("s{k:02}.png")).collect();
        names.push("README.md".into());
        let mut read = Vec::new();
        let (index, skipped) = Index::from_folders(
            |sub| -> Result<Vec<String>, ()> { Ok(if sub == SAMPLES { names.clone() } else { Vec::new() }) },
            |n| {
                Ok(match n {
                    "s00.png" => Some(SAMPLE_BYTES_MOST + 1),
                    "s01.png" => None,
                    _ => Some(10),
                })
            },
            |n| {
                read.push(n.to_string());
                Ok(Some(png()))
            },
        )
        .unwrap();
        assert_eq!(index.emotes.len(), SAMPLES_MOST);
        let why = |f: &str| skipped.iter().find(|s| s.file == f).map(|s| s.why.to_string());
        assert_eq!(why("s00.png"), Some(format!("larger than {SAMPLE_BYTES_MOST} bytes")));
        assert_eq!(why("s01.png").as_deref(), Some("could not be read"));
        let last = format!("s{:02}.png", SAMPLE_FILES_MOST + 1);
        assert_eq!(why(&last), Some(format!("past the {SAMPLE_FILES_MOST} sample files looked at")));
        assert_eq!(why("s30.png"), Some(format!("past the {SAMPLES_MOST} samples read")));
        // The notes beside them are no emote and nothing said; a file too
        // large or past the files looked at is never read.
        assert_eq!(why("README.md"), None);
        assert!(!read.iter().any(|n| n == "s00.png" || *n == last), "{read:?}");
        assert_eq!(read.len(), SAMPLE_FILES_MOST - 2);
        assert_eq!(skipped.len(), 2 + 2 + (SAMPLE_FILES_MOST - 2 - SAMPLES_MOST));
    }

    #[test]
    fn at_most_so_many_samples_are_read() {
        let samples: Vec<(String, Vec<u8>)> = (0..SAMPLES_MOST + 3).map(|k| (format!("s{k:02}.png"), png())).collect();
        let (index, skipped) = Index::from_files(&samples, &[]);
        assert_eq!(index.emotes.len(), SAMPLES_MOST);
        assert_eq!(skipped.len(), 3);
    }

    #[test]
    fn providers_take_turns() {
        let e = |p, id: &str| (id.to_string(), Emote::new(p, id), Image { url: id.into(), proxy: None });
        let list = vec![
            e(Provider::Twitch, "t1"),
            e(Provider::Twitch, "t2"),
            e(Provider::SevenTv, "s1"),
            e(Provider::Ffz, "f1"),
            e(Provider::Ffz, "f2"),
            e(Provider::Ffz, "f3"),
        ];
        let words: Vec<String> = interleaved(&list).into_iter().map(|(w, ..)| w).collect();
        assert_eq!(words, ["t1", "s1", "f1", "t2", "f2", "f3"]);
    }
}
