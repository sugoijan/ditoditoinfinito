//! A message made into an item (C6, C9, C11): a row of emotes (an
//! emote-only item), or one line of text with its emotes inline, cut at 60
//! graphemes. Every emote is its own piece, drawn by itself: four of the
//! same one are four, never one with a count (`chat-overlay-v1`, round
//! TW5); a message brings at most [`Cut::emotes`] of them, the rest left
//! out. What C11 leaves out never becomes an item: commands (a
//! leading `!`), messages with a link, cheers, and messages from another
//! channel's shared chat.

use unicode_segmentation::UnicodeSegmentation;

use crate::Level;
use crate::emotes::{Emote, EmoteSets};
use crate::eventsub::{ChatMessage, Fragment};

/// A piece of an item, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Piece {
    Text(String),
    /// An emote, drawn by itself.
    Emote(Emote),
}

/// What an item shows, before it is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Content {
    /// The message's id and its chatter's, for the moderation events.
    pub message_id: String,
    pub chatter_id: String,
    /// The chatter's display name leading it ("Chatter names: On").
    pub name: Option<String>,
    pub pieces: Vec<Piece>,
    /// Emotes of the message past [`Cut::emotes`], left out.
    pub left_out: usize,
}

impl Content {
    /// Its emotes, in order, every one (a repeated one as often as it
    /// comes).
    pub fn emotes(&self) -> impl Iterator<Item = &Emote> {
        self.pieces.iter().filter_map(|p| match p {
            Piece::Emote(emote) => Some(emote),
            Piece::Text(_) => None,
        })
    }

    /// Whether it has emotes alone.
    pub fn emote_only(&self) -> bool {
        self.pieces.iter().all(|p| match p {
            Piece::Emote(_) => true,
            Piece::Text(t) => t.trim().is_empty(),
        })
    }
}

/// Why a message is no item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Left {
    Command,
    Link,
    Cheer,
    Shared,
    /// Under "Emotes", a message without one; or nothing left to show.
    Empty,
}

/// The limits an item is cut to (part of `chat-overlay-v1`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    /// Emotes a message brings at most (the first ones; the rest are left
    /// out, never counted on screen).
    pub emotes: usize,
    /// Graphemes of a line (an emote counts as one).
    pub graphemes: usize,
}

/// A message's words, each a run of text or an emote.
enum Word {
    Text(String),
    Emote(Emote),
}

/// Splits `text` into words and the spaces between them, matching
/// `sets`' words as emotes, and each emoji of the rest an emote of its own
/// (round EM2, [`crate::emoji`]: one a grapheme cluster).
fn split_text(text: &str, sets: &EmoteSets, out: &mut Vec<Word>) {
    for token in text.split_keeping_spaces() {
        match sets.word(token).filter(|_| !token.trim().is_empty()) {
            Some(e) => out.push(Word::Emote(e.clone())),
            None => split_emoji(token, out),
        }
    }
}

/// `token`'s emoji as emotes, the text between them as it is; a flag the
/// set has no image for left out whole (round EM3, [`crate::emoji::hidden`]).
fn split_emoji(token: &str, out: &mut Vec<Word>) {
    if token.is_ascii() {
        out.push(Word::Text(token.to_string()));
        return;
    }
    let mut text = String::new();
    for g in token.graphemes(true) {
        match crate::emoji::emote(g) {
            Some(e) => {
                if !text.is_empty() {
                    out.push(Word::Text(std::mem::take(&mut text)));
                }
                out.push(Word::Emote(e));
            }
            None if crate::emoji::hidden(g) => {}
            None => text.push_str(g),
        }
    }
    if !text.is_empty() {
        out.push(Word::Text(text));
    }
}

/// Splitting at whitespace while keeping it (a word of a third-party set
/// is a whole whitespace-separated token: `catJAM`, `:tf:`).
trait SplitWs {
    fn split_keeping_spaces(&self) -> Vec<&str>;
}

impl SplitWs for str {
    fn split_keeping_spaces(&self) -> Vec<&str> {
        let mut out = Vec::new();
        let mut start = 0;
        let mut in_space = None;
        for (i, c) in self.char_indices() {
            let space = c.is_whitespace();
            if in_space.is_some_and(|s| s != space) {
                out.push(&self[start..i]);
                start = i;
            }
            in_space = Some(space);
        }
        if start < self.len() {
            out.push(&self[start..]);
        }
        out
    }
}

/// Whether `word` reads as a link: a scheme, `www.`, or a dotted name
/// ending in a top-level domain chats see links in (with or without a
/// path). PROVISIONAL: what Twitch itself makes clickable is wider.
pub fn is_link(word: &str) -> bool {
    let w = word.trim_matches(|c: char| "()[]<>\"'.,!?".contains(c));
    let lower = w.to_ascii_lowercase();
    if lower.contains("://") || lower.starts_with("www.") {
        return true;
    }
    let host = lower.split(['/', '?', '#']).next().unwrap_or_default();
    let mut parts = host.rsplit('.');
    let (Some(tld), Some(name)) = (parts.next(), parts.next()) else {
        return false;
    };
    const TLDS: &[&str] = &[
        "com", "net", "org", "tv", "gg", "io", "ly", "me", "co", "be", "jp", "uk", "de", "fr",
        "ru", "info", "xyz", "app", "dev", "link", "live", "shop", "site", "online", "to", "cc",
        "us", "ca", "au", "kr", "cn", "br", "es", "it", "nl", "pl", "se", "gl", "ms", "ai",
    ];
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-')
        && TLDS.contains(&tld)
}

/// `message` as an item under `level` (C11's filters, then the cut).
pub fn content(
    message: &ChatMessage,
    sets: &EmoteSets,
    level: Level,
    names: bool,
    cut: Cut,
) -> Result<Content, Left> {
    if level == Level::Off {
        return Err(Left::Empty);
    }
    if message.shared {
        return Err(Left::Shared);
    }
    if message.cheer {
        return Err(Left::Cheer);
    }
    if message.text.trim_start().starts_with('!') {
        return Err(Left::Command);
    }
    let mut words = Vec::new();
    for f in &message.fragments {
        match f {
            Fragment::Text(t) => split_text(t, sets, &mut words),
            Fragment::Emote {
                id,
                still,
                animated,
                text,
            } => {
                if *animated {
                    // Its animated GIF (round TW4).
                    words.push(Word::Emote(Emote::twitch(id.clone()).moving()));
                } else if *still {
                    words.push(Word::Emote(Emote::twitch(id.clone())));
                } else {
                    words.push(Word::Text(text.clone()));
                }
            }
            Fragment::Mention(t) | Fragment::Other(t) => words.push(Word::Text(t.clone())),
            Fragment::Cheermote(_) => return Err(Left::Cheer),
        }
    }
    // A message without fragments (a shape to come): its text.
    if message.fragments.is_empty() {
        split_text(&message.text, sets, &mut words);
    }
    if words.iter().any(|w| match w {
        Word::Text(t) => t.split_whitespace().any(is_link),
        Word::Emote(_) => false,
    }) {
        return Err(Left::Link);
    }
    // Every emote a piece of its own, the first `cut.emotes` of them; the
    // text between them as it came.
    let mut pieces: Vec<Piece> = Vec::new();
    let mut emotes = 0;
    let mut left_out = 0;
    for w in words {
        match w {
            Word::Emote(e) => {
                if emotes == cut.emotes {
                    left_out += 1;
                    continue;
                }
                emotes += 1;
                pieces.push(Piece::Emote(e));
            }
            Word::Text(t) => match pieces.last_mut() {
                Some(Piece::Text(had)) => had.push_str(&t),
                _ => pieces.push(Piece::Text(t)),
            },
        }
    }
    let emote_only = pieces.iter().all(|p| match p {
        Piece::Emote(_) => true,
        Piece::Text(t) => t.trim().is_empty(),
    });
    let pieces = if level == Level::Emotes || emote_only {
        let emotes: Vec<Piece> = pieces
            .into_iter()
            .filter(|p| matches!(p, Piece::Emote(_)))
            .collect();
        if emotes.is_empty() {
            return Err(Left::Empty);
        }
        emotes
    } else {
        cut_line(pieces, cut.graphemes)
    };
    if pieces.is_empty() {
        return Err(Left::Empty);
    }
    Ok(Content {
        message_id: message.id.clone(),
        chatter_id: message.chatter_id.clone(),
        name: (names && !message.chatter_name.is_empty()).then(|| message.chatter_name.clone()),
        pieces,
        left_out,
    })
}

/// The combining marks a grapheme keeps (review 2026-11-22, chat-touch,
/// a suspicion): enough for any script's stacked vowels and tones (Thai
/// takes two, Tibetan's stacks a few), never a "zalgo" grapheme of
/// hundreds drawn far above and below its line.
pub const MOST_MARKS: usize = 4;

/// The characters a grapheme keeps: an emoji's family with its tones is
/// eleven.
const MOST_GRAPHEME_CHARS: usize = 16;

/// `text` with each grapheme's combining marks past [`MOST_MARKS`] (and
/// its characters past [`MOST_GRAPHEME_CHARS`]) left out.
fn tame_marks(text: &str) -> std::borrow::Cow<'_, str> {
    use unicode_normalization::char::is_combining_mark;
    let heavy = text.graphemes(true).any(|g| {
        g.chars().count() > MOST_GRAPHEME_CHARS || g.chars().filter(|c| is_combining_mark(*c)).count() > MOST_MARKS
    });
    if !heavy {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    for g in text.graphemes(true) {
        let mut marks = 0;
        for (i, c) in g.chars().enumerate() {
            if i >= MOST_GRAPHEME_CHARS {
                break;
            }
            if i > 0 && is_combining_mark(c) {
                marks += 1;
                if marks > MOST_MARKS {
                    continue;
                }
            }
            out.push(c);
        }
    }
    std::borrow::Cow::Owned(out)
}

/// One line: whitespace runs made one space, the ends trimmed, each
/// grapheme's marks tamed ([`tame_marks`]), cut at `most` graphemes (an
/// emote one) with an ellipsis.
fn cut_line(pieces: Vec<Piece>, most: usize) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut left = most;
    let n = pieces.len();
    for (i, p) in pieces.into_iter().enumerate() {
        if left == 0 {
            break;
        }
        match p {
            Piece::Text(t) => {
                let mut s = tame_marks(&t).split_whitespace().collect::<Vec<_>>().join(" ");
                if t.starts_with(char::is_whitespace) && i > 0 {
                    s.insert(0, ' ');
                }
                if t.ends_with(char::is_whitespace) && i + 1 < n && !s.is_empty() && !s.ends_with(' ') {
                    s.push(' ');
                }
                if s.trim().is_empty() && (i == 0 || i + 1 == n) {
                    continue;
                }
                let g: Vec<&str> = s.graphemes(true).collect();
                if g.len() > left {
                    let mut kept: String = g[..left].concat().trim_end().to_string();
                    kept.push('…');
                    out.push(Piece::Text(kept));
                    left = 0;
                } else {
                    left -= g.len();
                    out.push(Piece::Text(s));
                }
            }
            e @ Piece::Emote(_) => {
                left -= 1;
                out.push(e);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::emotes::{Image, Provider, Source};

    const CUT: Cut = Cut {
        emotes: 8,
        graphemes: 60,
    };

    fn message(fragments: Vec<Fragment>) -> ChatMessage {
        let text = fragments
            .iter()
            .map(|f| match f {
                Fragment::Text(t)
                | Fragment::Cheermote(t)
                | Fragment::Mention(t)
                | Fragment::Other(t) => t.clone(),
                Fragment::Emote { text, .. } => text.clone(),
            })
            .collect();
        ChatMessage {
            id: "m1".into(),
            chatter_id: "u1".into(),
            chatter_name: "Ann".into(),
            text,
            fragments,
            kind: "text".into(),
            ..ChatMessage::default()
        }
    }

    fn kappa() -> Fragment {
        Fragment::Emote {
            text: "Kappa".into(),
            id: "25".into(),
            still: true,
            animated: false,
        }
    }

    fn sets() -> EmoteSets {
        let mut s = EmoteSets::default();
        s.add(
            Source::Channel(Provider::SevenTv),
            vec![(
                "catJAM".into(),
                Emote::new(Provider::SevenTv, "c"),
                Image {
                    url: "https://cdn.7tv.app/emote/c/2x_static.webp".into(),
                    proxy: None,
                },
            )],
        );
        s
    }

    fn t(s: &str) -> Fragment {
        Fragment::Text(s.into())
    }

    /// Review 2026-11-22 (chat-touch, a suspicion): a grapheme carrying
    /// hundreds of combining marks (a "zalgo" line, within Twitch's 500
    /// characters) keeps a few, so that no line is drawn far above and
    /// below its place; ordinary text with marks (decomposed accents,
    /// Thai, an emoji's family) is kept whole.
    #[test]
    fn a_flood_of_combining_marks_is_cut_to_a_few() {
        let zalgo = format!("Z{}algo", "\u{0336}\u{0301}".repeat(150));
        let m = message(vec![t(&zalgo)]);
        let c = content(&m, &sets(), Level::Messages, false, CUT).unwrap();
        let Piece::Text(text) = &c.pieces[0] else {
            panic!("{:?}", c.pieces)
        };
        let first = text.graphemes(true).next().unwrap();
        assert!(first.chars().count() <= 1 + MOST_MARKS, "{} chars", first.chars().count());
        assert!(text.ends_with("algo"));
        for plain in ["nai\u{0308}ve", "กิ่ง", "क्षि"] {
            let m = message(vec![t(plain)]);
            let c = content(&m, &sets(), Level::Messages, false, CUT).unwrap();
            assert_eq!(c.pieces, [Piece::Text(plain.into())], "{plain}");
        }
        // An emoji's family with its joiners is one piece (round EM2).
        let m = message(vec![t("👨‍👩‍👧‍👦 family")]);
        let c = content(&m, &sets(), Level::Messages, false, CUT).unwrap();
        assert_eq!(
            c.pieces,
            [emoji("1f468_200d_1f469_200d_1f467_200d_1f466"), Piece::Text(" family".into())]
        );
    }

    #[test]
    fn a_message_keeps_its_emotes_inline() {
        let m = message(vec![t("Hi chat "), kappa(), t(" catJAM  nice")]);
        let c = content(&m, &sets(), Level::Messages, false, CUT).unwrap();
        assert_eq!(
            c.pieces,
            [
                Piece::Text("Hi chat ".into()),
                Piece::Emote(Emote::twitch("25")),
                Piece::Text(" ".into()),
                Piece::Emote(Emote::new(Provider::SevenTv, "c")),
                Piece::Text(" nice".into()),
            ]
        );
        assert_eq!(c.name, None);
        assert_eq!(
            content(&m, &sets(), Level::Messages, true, CUT).unwrap().name.as_deref(),
            Some("Ann")
        );
    }

    /// Round TW5: every emote is drawn by itself, a repeated one as often
    /// as it comes, never one with a count.
    #[test]
    fn under_emotes_only_the_emotes_show_each_by_itself() {
        let m = message(vec![
            kappa(),
            t(" "),
            kappa(),
            t(" "),
            kappa(),
            t(" catJAM hello"),
        ]);
        let c = content(&m, &sets(), Level::Emotes, false, CUT).unwrap();
        assert_eq!(
            c.pieces,
            [
                Piece::Emote(Emote::twitch("25")),
                Piece::Emote(Emote::twitch("25")),
                Piece::Emote(Emote::twitch("25")),
                Piece::Emote(Emote::new(Provider::SevenTv, "c")),
            ]
        );
        assert_eq!(c.left_out, 0);
        // No emote: no item.
        assert_eq!(
            content(&message(vec![t("hello")]), &sets(), Level::Emotes, false, CUT),
            Err(Left::Empty)
        );
    }

    /// A message of fifty emotes brings its first eight, the rest left
    /// out (and said so, for the debug state), in an emote-only message
    /// and inline in a line of text alike.
    #[test]
    fn a_message_brings_eight_emotes_at_most() {
        let mut f = Vec::new();
        for i in 0..50 {
            f.push(Fragment::Emote {
                text: "Kappa".into(),
                id: if i % 2 == 0 { "25".into() } else { i.to_string() },
                still: true,
                animated: false,
            });
            f.push(t(" "));
        }
        let c = content(&message(f.clone()), &sets(), Level::Messages, false, CUT).unwrap();
        assert_eq!(c.pieces.len(), 8);
        assert_eq!(c.left_out, 42);
        assert!(c.emote_only());
        assert_eq!(c.emotes().filter(|e| e.id == "25").count(), 4);
        f.insert(0, t("so many "));
        let c = content(&message(f), &sets(), Level::Messages, false, CUT).unwrap();
        assert_eq!(c.emotes().count(), 8);
        assert_eq!(c.left_out, 42);
        assert!(!c.emote_only());
    }

    #[test]
    fn a_line_is_cut_at_sixty_graphemes() {
        let long = "あ".repeat(70);
        let c = content(&message(vec![t(&long)]), &sets(), Level::Messages, false, CUT).unwrap();
        let Piece::Text(s) = &c.pieces[0] else {
            panic!()
        };
        assert_eq!(s.graphemes(true).count(), 61);
        assert!(s.ends_with('…'));
        // A family emoji is one grapheme, an emote of its own (round
        // EM2): a message of 65 is a row of the first ones.
        let family = "👨‍👩‍👧".repeat(65);
        let c = content(&message(vec![t(&family)]), &sets(), Level::Messages, false, CUT).unwrap();
        assert!(c.emote_only());
        assert_eq!(c.pieces.len(), CUT.emotes);
        assert_eq!(c.left_out, 65 - CUT.emotes);
    }

    #[test]
    fn commands_links_cheers_and_shared_chat_are_left_out() {
        let s = sets();
        let c = |m: &ChatMessage| content(m, &s, Level::Messages, false, CUT);
        assert_eq!(c(&message(vec![t("!song")])), Err(Left::Command));
        assert_eq!(c(&message(vec![t("  !drop me")])), Err(Left::Command));
        for link in [
            "see https://example.test/x",
            "www.example.com",
            "go to example.com/abc now",
            "(twitch.tv/foo)",
        ] {
            assert_eq!(c(&message(vec![t(link)])), Err(Left::Link), "{link}");
        }
        for fine in ["3.14 is pi", "lol...", "e.g. this", "v1.2"] {
            assert!(c(&message(vec![t(fine)])).is_ok(), "{fine}");
        }
        let mut cheer = message(vec![Fragment::Cheermote("cheer100".into()), t(" gl")]);
        cheer.cheer = true;
        assert_eq!(c(&cheer), Err(Left::Cheer));
        let mut shared = message(vec![t("hi")]);
        shared.shared = true;
        assert_eq!(c(&shared), Err(Left::Shared));
    }

    #[test]
    fn every_script_stays_text() {
        let s = sets();
        for line in ["مرحبا بالجميع", "こんにちは、みなさん！", "Привет", "1st place (#1) * © ™ ❤ ☺"] {
            let c = content(&message(vec![t(line)]), &s, Level::Messages, false, CUT).unwrap();
            assert_eq!(c.pieces, [Piece::Text(line.into())]);
        }
    }

    fn emoji(stem: &str) -> Piece {
        Piece::Emote(Emote::new(Provider::Emoji, stem))
    }

    /// Round EM2: each emoji in a message's text a piece of its own (its
    /// grapheme cluster: a family, a skin tone, a keycap, a flag), inline
    /// in a line of text; under "Emotes" the emoji alone, as a provider's
    /// emotes; text-presentation characters stay text.
    #[test]
    fn emoji_are_pieces_of_their_own() {
        let s = sets();
        let line = "🎉🎉 nice 🎶";
        let c = content(&message(vec![t(line)]), &s, Level::Messages, false, CUT).unwrap();
        assert_eq!(c.pieces, [emoji("1f389"), emoji("1f389"), Piece::Text(" nice ".into()), emoji("1f3b6")]);
        let family = "👨\u{200d}👩\u{200d}👧\u{200d}👦";
        let line = format!("gg{family} 👍🏽 keys:#\u{fe0f}\u{20e3} 🇯🇵 (#1) ❤ ❤\u{fe0f} catJAM");
        let c = content(&message(vec![t(&line)]), &s, Level::Messages, false, CUT).unwrap();
        assert_eq!(
            c.pieces,
            [
                Piece::Text("gg".into()),
                emoji("1f468_200d_1f469_200d_1f467_200d_1f466"),
                Piece::Text(" ".into()),
                emoji("1f44d_1f3fd"),
                Piece::Text(" keys:".into()),
                emoji("0023_20e3"),
                Piece::Text(" ".into()),
                emoji("1f1ef_1f1f5"),
                Piece::Text(" (#1) ❤ ".into()),
                emoji("2764"),
                Piece::Text(" ".into()),
                Piece::Emote(Emote::new(Provider::SevenTv, "c")),
            ]
        );
        let c = content(&message(vec![t(&line)]), &s, Level::Emotes, false, CUT).unwrap();
        assert_eq!(c.emotes().count(), 6);
        assert!(c.pieces.iter().all(|p| matches!(p, Piece::Emote(_))));
        // A message of emoji alone is a row of emotes, under either level.
        let c = content(&message(vec![t("😂 😂 🔥")]), &s, Level::Messages, false, CUT).unwrap();
        assert!(c.emote_only());
        assert_eq!(c.pieces, [emoji("1f602"), emoji("1f602"), emoji("1f525")]);
        // Text alone, under "Emotes": no item; a word of a set wins.
        assert_eq!(content(&message(vec![t("1 # ©")]), &s, Level::Emotes, false, CUT), Err(Left::Empty));
    }

    /// Round EM2: emoji count against a message's emotes as a provider's
    /// do (`chat-overlay-v2`'s 24): a run of thirty brings its first 24,
    /// the rest left out; with Twitch's emotes they share the budget; a
    /// moderation event takes them with their message (an item's id).
    #[test]
    fn emoji_count_against_a_messages_emotes() {
        let s = sets();
        let cut = Cut { emotes: 24, graphemes: 60 };
        let run = "🔥".repeat(30);
        let c = content(&message(vec![t(&run)]), &s, Level::Messages, false, cut).unwrap();
        assert_eq!(c.pieces.len(), 24);
        assert_eq!(c.left_out, 6);
        let mixed = vec![kappa(), t(&format!(" {}", "😂".repeat(25)))];
        let c = content(&message(mixed), &s, Level::Emotes, false, cut).unwrap();
        assert_eq!(c.emotes().count(), 24);
        assert_eq!(c.emotes().next(), Some(&Emote::twitch("25")));
        assert_eq!(c.left_out, 2);
        assert_eq!(c.message_id, "m1");
        // In a line of text an emoji is one grapheme of its sixty.
        let long = format!("{}{}", "a".repeat(58), "😂😂😂");
        let c = content(&message(vec![t(&long)]), &s, Level::Messages, false, cut).unwrap();
        assert_eq!(c.emotes().count(), 2, "{:?}", c.pieces);
    }

    /// Round EM3: a flag the set has an image for is a piece as any emoji;
    /// one it has none for (a pair of letters Unicode names no flag) is
    /// left out whole, its letters too, so a message of such flags alone
    /// is no item under either level and takes no slot, and it counts
    /// against nothing.
    #[test]
    fn a_flag_without_an_image_is_left_out() {
        let s = sets();
        let c = content(&message(vec![t("🇯🇵🇫🇷")]), &s, Level::Emotes, false, CUT).unwrap();
        assert_eq!(c.pieces, [emoji("1f1ef_1f1f5"), emoji("1f1eb_1f1f7")]);
        for level in [Level::Messages, Level::Emotes] {
            assert_eq!(content(&message(vec![t("🇦🇦 🇿🇿")]), &s, level, false, CUT), Err(Left::Empty));
        }
        let c = content(&message(vec![t("gg 🇦🇦 🇯🇵")]), &s, Level::Messages, false, CUT).unwrap();
        assert_eq!(c.pieces, [Piece::Text("gg ".into()), emoji("1f1ef_1f1f5")]);
        let c = content(&message(vec![t("gg 🇦🇦 🇯🇵")]), &s, Level::Emotes, false, CUT).unwrap();
        assert_eq!(c.pieces, [emoji("1f1ef_1f1f5")]);
        let cut = Cut { emotes: 2, graphemes: 60 };
        let c = content(&message(vec![t("🇦🇦🇯🇵🇦🇦🇫🇷🇩🇪")]), &s, Level::Emotes, false, cut).unwrap();
        assert_eq!(c.pieces, [emoji("1f1ef_1f1f5"), emoji("1f1eb_1f1f7")]);
        assert_eq!(c.left_out, 1);
    }

    /// Round EM2: a message as Twitch sends it (the fake socket's frames,
    /// `tests/fixtures/chat-message-emoji.json`) has its emoji in a text
    /// fragment beside Twitch's own emotes.
    #[test]
    fn a_messages_emoji_from_twitchs_frames() {
        let path = format!("{}/tests/fixtures/chat-message-emoji.json", env!("CARGO_MANIFEST_DIR"));
        let text = std::fs::read_to_string(path).unwrap();
        let crate::eventsub::Message::Notification(crate::eventsub::Event::Message(m)) =
            crate::eventsub::parse(&text).unwrap()
        else {
            panic!("a chat message")
        };
        let c = content(&m, &EmoteSets::default(), Level::Messages, false, CUT).unwrap();
        assert_eq!(
            c.pieces,
            [
                Piece::Text("gg ".into()),
                Piece::Emote(Emote::twitch("25")),
                Piece::Text(" ".into()),
                emoji("1f525"),
                emoji("1f525"),
                Piece::Text(" ".into()),
                emoji("1f469_200d_1f4bb"),
                Piece::Text(" ".into()),
                emoji("1f1fa_1f1f8"),
            ]
        );
    }

    /// Round TW4: a Twitch emote offered animated is drawn from its
    /// animated image; one offered neither way stays its word.
    #[test]
    fn a_twitch_emote_offered_animated_is_its_animation() {
        let f = vec![
            Fragment::Emote {
                text: "Dance".into(),
                id: "emotesv2_9".into(),
                still: true,
                animated: true,
            },
            Fragment::Emote {
                text: "Odd".into(),
                id: "7".into(),
                still: false,
                animated: false,
            },
        ];
        let c = content(&message(f), &sets(), Level::Messages, false, CUT).unwrap();
        assert_eq!(c.pieces[0], Piece::Emote(Emote::twitch("emotesv2_9").moving()));
        assert!(matches!(&c.pieces[1], Piece::Text(t) if t == "Odd"));
    }
}
