//! Emoji in a room's chat drawn as emotes (round EM2,
//! `docs/plans/multiplayer-twitch.md`, "Round EM2"): an emoji in a
//! message's text (after C11's filters) is a piece of its own, drawn from
//! Noto's 72-pixel image of it (`assets/emotes/noto/`, every image of the
//! set, and since round EM3 every flag an emoji names, from Noto's waved
//! flags), counted by `chat-overlay-v2`'s budgets as a provider's emote is.
//! Emoji are the game's own, not a provider's: they show whatever
//! "Emotes from" says, and nobody else is asked for them.
//!
//! **What is an emoji.** A message's text is cut into extended grapheme
//! clusters (`unicode-segmentation`): an emoji's ZWJ sequence, its skin
//! tone, a keycap, a flag's two regional indicators are each one. A
//! cluster is an emoji where the set has a file for it ([`stem`]: its code
//! points in hex, U+FE0F left out, joined by `_`, Noto's file names),
//! known without asking the disk or the network from [`TABLE`], the
//! sorted list of the set's sequences `xtask gen-emotes` writes from the
//! folder. A character Unicode presents as text unless asked otherwise
//! (©, ™, ❤, the digits, `#`, `*`: no `Emoji_Presentation`) is an emoji
//! only with U+FE0F after it ([`TABLE`]'s ` text` mark), so a plain "1" or
//! "#" stays text; a sequence of several (a keycap's, a ZWJ sequence, a
//! skin tone's) is one where the set has it. A flag (two regional
//! indicators, or a subdivision's tag sequence) is one where the set has
//! it: every flag Unicode names (round EM3). One the set lacks (a pair of
//! letters Unicode names no flag, a subdivision other than England,
//! Scotland or Wales) is [`hidden`]: no piece and no text, nothing drawn
//! and nothing asked for, so a message of such flags alone takes no slot.
//!
//! **Its image** is `<base>noto/emoji_u<stem>.png` ([`image`]): the
//! shell's assets folder on desktop, read in place when first met; the
//! game's own site on the web (`emotes/`, same origin, kept by the
//! browser's cache), fetched one file when first met, never in the first
//! load and never a list. Never a provider, never our proxy.

use std::sync::OnceLock;

use unicode_segmentation::UnicodeSegmentation;

use crate::emotes::{Emote, Image, Provider};

/// Noto's sequences with an image in `assets/emotes/noto/`, one a line
/// (its [`stem`]), sorted by bytes; ` text` after one Unicode presents as
/// text unless U+FE0F follows. Written by `xtask gen-emotes`; a first line
/// of `//` is its note.
pub const TABLE: &str = include_str!("emoji/noto.txt");

/// The folder under `emotes/` the images are in.
pub const FOLDER: &str = "noto";

/// One of [`TABLE`]'s lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    stem: &'static str,
    /// Presented as text unless U+FE0F follows it.
    text: bool,
}

fn table() -> &'static [Entry] {
    static T: OnceLock<Vec<Entry>> = OnceLock::new();
    T.get_or_init(|| {
        // Written sorted (`the_table_is_the_sets`): read as it is.
        TABLE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with("//"))
            .map(|l| match l.split_once(' ') {
                Some((stem, mark)) => Entry {
                    stem,
                    text: mark == "text",
                },
                None => Entry { stem: l, text: false },
            })
            .collect()
    })
}

fn entry(stem: &str) -> Option<Entry> {
    let t = table();
    t.binary_search_by(|e| e.stem.cmp(stem)).ok().map(|i| t[i])
}

/// The sequences in the set (the first call reads the table: a shell
/// calls it as a chat begins, so that no frame of a burst does).
pub fn len() -> usize {
    table().len()
}

/// A cluster's code points in hex (four digits at least), U+FE0F left
/// out, joined by `_`: Noto's file name between `emoji_u` and `.png`
/// (`❤️`: `2764`; `#️⃣`: `0023_20e3`).
pub fn stem(cluster: &str) -> String {
    let mut out = String::with_capacity(cluster.len() * 2);
    for c in cluster.chars().filter(|&c| c != '\u{fe0f}') {
        if !out.is_empty() {
            out.push('_');
        }
        out.push_str(&format!("{:04x}", c as u32));
    }
    out
}

/// Noto's image file of the emoji `stem` names.
pub fn file(stem: &str) -> String {
    format!("emoji_u{stem}.png")
}

fn regional(c: char) -> bool {
    ('\u{1f1e6}'..='\u{1f1ff}').contains(&c)
}

/// Whether `cluster` is a flag: two regional indicators, or a black
/// flag's tag sequence (a subdivision's: 🏴 then tag letters, then the
/// cancel tag).
pub fn is_flag(cluster: &str) -> bool {
    let cs: Vec<char> = cluster.chars().filter(|&c| c != '\u{fe0f}').collect();
    match cs[..] {
        [a, b] => regional(a) && regional(b),
        ['\u{1f3f4}', ref tags @ .., '\u{e007f}'] => {
            !tags.is_empty() && tags.iter().all(|t| ('\u{e0020}'..='\u{e007e}').contains(t))
        }
        _ => false,
    }
}

/// The emote `cluster` (one extended grapheme cluster) is drawn as, if it
/// is an emoji the set has: its id its [`stem`] (hex and `_` alone).
pub fn emote(cluster: &str) -> Option<Emote> {
    // Plain ASCII is never an emoji by itself (its digits and marks are
    // text unless U+FE0F follows, which makes a cluster of two).
    if cluster.len() == 1 {
        return None;
    }
    let stem = stem(cluster);
    let known = match entry(&stem) {
        Some(e) => !e.text || cluster.contains('\u{fe0f}'),
        None => false,
    };
    known.then(|| Emote::new(Provider::Emoji, stem))
}

/// Whether `cluster` is a flag the set has no image for: left out of its
/// message whole (neither a piece nor its letters), so nothing is drawn or
/// asked for, and a message of such flags alone is no item.
pub fn hidden(cluster: &str) -> bool {
    is_flag(cluster) && emote(cluster).is_none()
}

/// Whether `text` holds an emoji at all (a quick look before it is cut).
pub fn any_in(text: &str) -> bool {
    !text.is_ascii() && text.graphemes(true).any(|g| emote(g).is_some())
}

/// An emoji emote's image under `base` (the `emotes/` folder's address,
/// ending in `/`): none where the set has no file for it, or for an id that
/// is no stem.
pub fn image(base: &str, id: &str) -> Option<Image> {
    let stem_like = !id.is_empty() && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'_');
    if !stem_like || entry(id).is_none() {
        return None;
    }
    Some(Image {
        url: format!("{base}{FOLDER}/{}", file(id)),
        proxy: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn is(cluster: &str) -> bool {
        emote(cluster).is_some()
    }

    fn drawn(cluster: &str) -> bool {
        emote(cluster).is_some_and(|e| image("emotes/", &e.id).is_some())
    }

    /// The table is sorted, each line a stem (and maybe its mark), and
    /// holds the set: thousands, the eight Settings' pictures take among
    /// them.
    #[test]
    fn the_table_is_the_sets() {
        let lines: Vec<&str> = TABLE.lines().filter(|l| !l.starts_with("//")).collect();
        assert!(lines.windows(2).all(|w| w[0] < w[1]), "sorted, each once");
        assert!(len() > 3000, "{}", len());
        for l in &lines {
            let (stem, mark) = l.split_once(' ').unwrap_or((l, ""));
            assert!(stem.bytes().all(|b| b.is_ascii_hexdigit() || b == b'_'), "{l}");
            assert!(mark.is_empty() || mark == "text", "{l}");
            assert!(!stem.contains("fe0f"), "{l}");
        }
        for f in crate::picture::PICTURE_EMOJI {
            let stem = f.strip_prefix("emoji_u").and_then(|s| s.strip_suffix(".png")).unwrap();
            assert!(entry(stem).is_some(), "{f}");
        }
    }

    /// Emoji presented as emoji by default, alone, with their selector,
    /// with skin tones (each of the five), in ZWJ sequences (a family, a
    /// profession, a couple with tones), hair and gender: drawn.
    #[test]
    fn emoji_of_every_kind_are_emotes() {
        for e in [
            "😂", "🔥", "🎉", "👍", "🙂\u{fe0f}", "🫠", "🏽",
            "👍🏻", "👍🏼", "👍🏽", "👍🏾", "👍🏿", "✌🏽", "☝🏿",
            "👨\u{200d}👩\u{200d}👧\u{200d}👦", "👩\u{200d}💻", "🧑🏽\u{200d}🚀",
            "👩🏽\u{200d}❤\u{fe0f}\u{200d}💋\u{200d}👨🏿", "🏃\u{200d}♀\u{fe0f}", "👩\u{200d}🦰",
            "🏳\u{fe0f}\u{200d}🌈", "❤\u{fe0f}\u{200d}🔥", "😮\u{200d}💨",
            "#\u{fe0f}\u{20e3}", "1\u{fe0f}\u{20e3}", "*\u{fe0f}\u{20e3}", "🔟",
        ] {
            assert!(drawn(e), "{e} ({})", stem(e));
        }
    }

    /// What Unicode presents as text stays text without its selector: the
    /// digits, `#`, `*`, ©, ®, ™, ‼, ❤, ☺, ↔; with U+FE0F they are emoji.
    /// Letters, punctuation, other scripts, a lone combining keycap and
    /// the text selector (U+FE0E) never are.
    #[test]
    fn text_presentation_stays_text() {
        for t in [
            "1", "0", "9", "#", "*", "a", "!", "©", "®", "™", "‼", "❤", "☺", "↔", "▶", "♥",
            "ℹ", "Ⓜ", "あ", "é", "e\u{301}", "\u{20e3}", "❤\u{fe0e}", "☺\u{fe0e}",
        ] {
            for g in t.graphemes(true) {
                assert!(!is(g), "{g:?} ({})", stem(g));
            }
        }
        for e in ["©\u{fe0f}", "™\u{fe0f}", "❤\u{fe0f}", "☺\u{fe0f}", "↔\u{fe0f}", "1\u{fe0f}"] {
            assert!(drawn(e), "{e:?} ({})", stem(e));
        }
        // A keycap without its selector is a keycap still (the sequence is
        // not a plain digit), as most chat clients draw it.
        assert!(drawn("1\u{20e3}"));
        // Emoji presented as emoji need no selector.
        assert!(drawn("⌚") && drawn("☕") && drawn("⚽"));
    }

    /// Round EM3: every flag Unicode names is drawn from the set (a pair
    /// of regional indicators, England's, Scotland's and Wales' tag
    /// sequences), one piece each; two letters are not one.
    #[test]
    fn flags_are_drawn() {
        for f in [
            "🇯🇵", "🇺🇸", "🇫🇷", "🇪🇺", "🇺🇳", "🇦🇫", "🇲🇷", "🇨🇶", "🇲🇶", "🇧🇻",
            "🏴\u{e0067}\u{e0062}\u{e0065}\u{e006e}\u{e0067}\u{e007f}",
            "🏴\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
            "🏴\u{e0067}\u{e0062}\u{e0077}\u{e006c}\u{e0073}\u{e007f}",
        ] {
            let gs: Vec<&str> = f.graphemes(true).collect();
            assert_eq!(gs.len(), 1, "{f}");
            let e = emote(f).unwrap_or_else(|| panic!("{f}"));
            assert_eq!(e.provider, Provider::Emoji);
            assert!(image("emotes/", &e.id).is_some(), "{f}");
            assert!(!hidden(f), "{f}");
        }
        assert_eq!(image("emotes/", "1f1ef_1f1f5").unwrap().url, "emotes/noto/emoji_u1f1ef_1f1f5.png");
        // A lone regional indicator is the set's letter in a box (it has
        // Emoji_Presentation and Noto draws it), drawn.
        assert!(drawn("🇯"));
        assert!(!is("JP") && !hidden("JP"));
        assert!(is("🏴"), "the black flag itself is in the set");
        assert!(!hidden("🏴"));
    }

    /// Round EM3: a flag the set has no image for (a pair of regional
    /// indicators Unicode names no flag; a subdivision's tag sequence
    /// other than the three) is no emote and is hidden: nothing drawn,
    /// nothing asked for.
    #[test]
    fn a_flag_without_an_image_draws_nothing() {
        for f in [
            "🇦🇦",
            "🇿🇿",
            "🇽🇽",
            "🏴\u{e0075}\u{e0073}\u{e0074}\u{e0078}\u{e007f}",
        ] {
            assert_eq!(f.graphemes(true).count(), 1, "{f}");
            assert!(is_flag(f), "{f}");
            assert!(emote(f).is_none(), "{f}");
            assert!(hidden(f), "{f}");
            assert!(image("emotes/", &stem(f)).is_none(), "{f}");
        }
    }

    /// Unknown sequences (not in the set) stay text, an id that is no
    /// stem makes no address, and the address is the folder's file.
    #[test]
    fn an_image_is_the_sets_file_alone() {
        assert!(!is("🫨\u{200d}🫨"));
        assert_eq!(
            image("emotes/", "1f602").map(|i| i.url),
            Some("emotes/noto/emoji_u1f602.png".to_string())
        );
        assert_eq!(image("/a/emotes/", "0023_20e3").unwrap().url, "/a/emotes/noto/emoji_u0023_20e3.png");
        for bad in ["", "../x", "1f602/../..", "1F602x", "nope"] {
            assert!(image("emotes/", bad).is_none(), "{bad}");
        }
        assert!(image("emotes/", "1f602").unwrap().proxy.is_none());
        assert_eq!(stem("❤\u{fe0f}"), "2764");
        assert_eq!(stem("#\u{fe0f}\u{20e3}"), "0023_20e3");
        assert_eq!(file("1f602"), "emoji_u1f602.png");
        assert!(any_in("gg 🎉") && !any_in("gg 1 # ©") && !any_in("plain"));
    }
}
