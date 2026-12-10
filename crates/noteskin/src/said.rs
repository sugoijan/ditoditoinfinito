//! A skin as a record names it (`docs/plans/logging.md`, "What a record
//! carries"; round LG2): a bundled skin by its key and the built-in arrows
//! by theirs, the game's own; an imported skin `imported`, never its key,
//! which is its folder's name, the person's. Both shells' records go
//! through here, as an announcer's go through
//! `ddi_session::announcer::said_announcer`. Pure: what a record says, not
//! the record.
//!
//! [`Said`], what every `said` function answers (round S6C), is defined
//! here, the lowest crate with a `said` module, which `ddi_ui::said` and
//! `ddi_session::said` already depend on: one type for the three.

use std::borrow::Cow;
use std::fmt;

/// What a record may write of a thing, as a `said` function decided it
/// (round S6C, `docs/plans/logging.md`, "Who may say what"): the words
/// alone, written by `%` (`error = %said::other(&e)`), never the thing.
/// The record helpers that take one ([`crate::said`]'s,
/// `ddi_shell::play_log`'s, the room's records) cannot be given a raw
/// `String`: what reaches them went through the one place that decides
/// what a record carries of it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Said<'a>(Cow<'a, str>);

impl<'a> Said<'a> {
    /// Words a `said` function decided. Only a module named `said` makes
    /// one (`ddi_noteskin::said`, `ddi_ui::said`, `ddi_session::said`),
    /// and desktop's and the web's `logging` for a path in the game's
    /// folders and a browser's value; `crates/log/tests/census.rs` holds
    /// every other file to it.
    pub fn decided(words: impl Into<Cow<'a, str>>) -> Said<'a> {
        Said(words.into())
    }

    /// The game's own fixed words (`"nothing found"`): anyone may say
    /// these, which can hold nothing of a person's.
    pub const fn ours(words: &'static str) -> Said<'static> {
        Said(Cow::Borrowed(words))
    }

    /// The words.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The same words, owned.
    pub fn into_owned(self) -> Said<'static> {
        Said(Cow::Owned(self.0.into_owned()))
    }

    /// Whether nothing was copied to say them (the words given as they
    /// were).
    pub fn is_borrowed(&self) -> bool {
        matches!(self.0, Cow::Borrowed(_))
    }
}

impl fmt::Display for Said<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl PartialEq<str> for Said<'_> {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for Said<'_> {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for Said<'_> {
    fn eq(&self, other: &String) -> bool {
        self.0 == other.as_str()
    }
}

use crate::bundled::{BUILT_IN, KEY_PREFIX};
use crate::skin::{LoadError, SKINS_ROOT, SONGS_ROOT};

/// What a record says of a skin that is not the game's.
pub const IMPORTED: &str = "imported";

/// Whether skin `key` is the game's own: a bundled skin's, or the
/// built-in arrows'.
pub fn is_ours(key: &str) -> bool {
    key.starts_with(KEY_PREFIX) || key == BUILT_IN
}

/// Skin `key` as a record names it: its key where it is the game's own
/// ([`is_ours`]), else [`IMPORTED`].
pub fn skin(key: &str) -> Said<'_> {
    Said::decided(if is_ours(key) { key } else { IMPORTED })
}

/// What skin `key`'s load or Lua said (a Lua error, a note on its load), as
/// a record carries it: as it is for the game's own skins; for an
/// imported one, every folder of a skin it names, as the Lua host names
/// them (`/NoteSkins/<game>/<skin>/`, any case), written
/// `/NoteSkins/<game>/imported/`, but the stand-ins' (`default`,
/// `common`), StepMania's names. The file inside the folder, the line and
/// the skin's own words stay: they are its author's, and what makes the
/// record useful.
pub fn skin_text<'a>(key: &str, text: &'a str) -> Said<'a> {
    if is_ours(key) {
        return Said::decided(text);
    }
    // The skin's own folder's name, from its key (`<game>/<name>`).
    let own = key.split_once('/').map_or("", |(_, name)| name);
    Said::decided(rewrite(text, SKINS_ROOT, |root, rest| {
        // `<game>/<skin>/`: the game kept, the skin's folder said.
        let game_end = rest.find('/')?;
        let tail = &rest[game_end + 1..];
        // A folder named with no `/` after it (round LG3, code review 4:
        // `…/NoteSkins/dance/Someone's Skin: …`): the skin's own name
        // where it is that, else everything to the end, whose end is not
        // known.
        let (name_len, slash) = match tail.find('/') {
            Some(n) => (n, 1),
            None => {
                let mine = !own.is_empty()
                    && tail.get(..own.len()).is_some_and(|t| t.eq_ignore_ascii_case(own));
                (if mine { own.len() } else { tail.len() }, 0)
            }
        };
        let name = &tail[..name_len];
        let said = if name.eq_ignore_ascii_case(crate::skin::BASE)
            || name.eq_ignore_ascii_case(crate::skin::COMMON)
        {
            name
        } else {
            IMPORTED
        };
        Some((
            format!("{root}{}{said}{}", &rest[..=game_end], if slash == 1 { "/" } else { "" }),
            game_end + 1 + name_len + slash,
        ))
    }))
}

/// A skin's load that ended with no skin, as a record carries it: what
/// [`LoadError`] says for the game's own skins; for an imported one its
/// kind alone (the skins its words name are the person's folders).
pub fn load_error(key: &str, e: &LoadError) -> Said<'static> {
    if is_ours(key) {
        return Said::decided(e.to_string());
    }
    Said::decided(match e {
        LoadError::Missing { .. } => "a skin it falls back to is not there",
        LoadError::Circular(_) => "its fallbacks go round in a circle",
    })
}

/// A file someone named, as a record carries it (round LW): by its kind
/// alone, its extension (`a .png file`; a component's part or gradient of
/// one, `a part of a .svg file`), never its name nor its folders', which
/// are a person's words. A name with no plain extension (one to eight
/// ASCII letters and digits) is `a file`.
pub fn file(path: &str) -> Said<'static> {
    use crate::component::{split_part_path, split_ramp_path};
    let (of, base) = match split_part_path(path) {
        Some((file, ..)) => ("a part of ", file),
        None => match split_ramp_path(path) {
            Some((file, _)) => ("a gradient of ", file),
            None => ("", path),
        },
    };
    let name = base.rsplit(['/', '\\']).next().unwrap_or(base);
    let ext = name
        .rsplit_once('.')
        .map(|(_, ext)| ext)
        .filter(|ext| (1..=8).contains(&ext.len()) && ext.bytes().all(|b| b.is_ascii_alphanumeric()));
    Said::decided(match ext {
        Some(ext) => format!("{of}a .{} file", ext.to_ascii_lowercase()),
        None => format!("{of}a file"),
    })
}

/// File `path` of skin `key` (a path in the skin's folder) as a record
/// carries it (round LW): as it is where the skin is the game's own and the
/// path a plain one inside its folder (printable ASCII, relative, no `..`
/// and no `\` or `:`); else by its kind ([`file`]): an imported skin's
/// files and folders are named by whoever made it.
pub fn skin_file<'a>(key: &str, path: &'a str) -> Said<'a> {
    let plain = !path.is_empty()
        && path.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
        && !path.starts_with('/')
        && !path.contains(['\\', ':'])
        && !path.split('/').any(|part| part == "..");
    if is_ours(key) && plain {
        Said::decided(path)
    } else {
        file(path)
    }
}

/// What a song's scripts' Lua said (an error, a note on their load), as a
/// record carries it: the song's folder, as the Lua host names it
/// (`/Songs/<pack>/<song>/`, any case), written `song:`, its pack's and
/// its own folder's names left out (a library id names a song in a
/// record); the file inside it, the line and the script's own words stay.
pub fn song_text(text: &str) -> Said<'_> {
    Said::decided(rewrite(text, SONGS_ROOT, |_, rest| {
        let pack_end = rest.find('/')?;
        let song_len = rest[pack_end + 1..].find('/')?;
        Some(("song:".to_string(), pack_end + 1 + song_len + 1))
    }))
}

/// `text` with every place `root` starts (any case) handed to `said`
/// (the root as written there, and what follows it), which answers what
/// stands for the root and as much of what follows it as it took, and how
/// much that was; `None` keeps the root as it is.
fn rewrite<'a>(
    text: &'a str,
    root: &str,
    said: impl Fn(&str, &str) -> Option<(String, usize)>,
) -> Cow<'a, str> {
    let lower = text.to_ascii_lowercase();
    let root_lower = root.to_ascii_lowercase();
    if !lower.contains(&root_lower) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = lower[at..].find(&root_lower) {
        let start = at + found;
        let after = start + root.len();
        out.push_str(&text[at..start]);
        match said(&text[start..after], &text[after..]) {
            Some((instead, took)) => {
                out.push_str(&instead);
                at = after + took;
            }
            None => {
                out.push_str(&text[start..after]);
                at = after;
            }
        }
    }
    out.push_str(&text[at..]);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_skins_by_their_keys_an_imported_one_imported() {
        assert_eq!(skin("bundled:dance/infinito"), "bundled:dance/infinito");
        assert_eq!(skin(BUILT_IN), BUILT_IN);
        assert_eq!(skin("dance/someone's skin"), IMPORTED);
        assert_eq!(skin(""), IMPORTED);
    }

    #[test]
    fn an_imported_skins_folders_are_not_named_in_what_it_said() {
        let why = "/NoteSkins/dance/Someone's Skin/NoteSkin.lua:3: attempt to call a nil value \
                   (from /noteskins/dance/SOMEONE'S SKIN/lib/x.lua:9; /NoteSkins/dance/default/NoteSkin.lua:1)";
        let said = skin_text("dance/someone's skin", why);
        assert!(!said.as_str().to_lowercase().contains("someone"), "{said}");
        assert_eq!(
            said,
            "/NoteSkins/dance/imported/NoteSkin.lua:3: attempt to call a nil value \
             (from /noteskins/dance/imported/lib/x.lua:9; /NoteSkins/dance/default/NoteSkin.lua:1)"
        );
        // The game's own skins' words as they are.
        let ours = "/NoteSkins/dance/Infinito/NoteSkin.lua:3: boom";
        assert_eq!(skin_text("bundled:dance/infinito", ours), ours);
        // Nothing to rewrite, nothing copied; a root without a folder after
        // it kept.
        assert!(skin_text("dance/x", "out of fuel").is_borrowed());
        assert_eq!(
            skin_text("dance/x", "at /NoteSkins/dance"),
            "at /NoteSkins/dance"
        );
        // Round LG3 (code review 4): a skin's folder with no `/` after it,
        // its own by its key, another's to the end.
        assert_eq!(
            skin_text("dance/someone's skin", "/NoteSkins/dance/Someone's Skin: not found"),
            "/NoteSkins/dance/imported: not found"
        );
        assert_eq!(
            skin_text("dance/x", "no /NoteSkins/dance/Someone Else: not found"),
            "no /NoteSkins/dance/imported"
        );
        assert_eq!(
            skin_text("dance/x", "/NoteSkins/dance/default"),
            "/NoteSkins/dance/default"
        );
    }

    #[test]
    fn an_imported_skins_load_error_by_its_kind() {
        let e = LoadError::Missing {
            skin: "Someone's Skin".into(),
            missing: "Someone's Base".into(),
        };
        assert_eq!(
            load_error("dance/someone's skin", &e),
            "a skin it falls back to is not there"
        );
        assert_eq!(load_error("bundled:dance/x", &e), e.to_string());
        let e = LoadError::Circular("Someone's Skin".into());
        assert!(!load_error("dance/someone's skin", &e).as_str().contains("Someone"));
    }

    /// Round LW: an imported skin's file by its kind alone, whatever its
    /// name holds (a path out of the folders, the redaction's places,
    /// direction and control characters); the game's own by its path in
    /// its folder, never one that leaves it.
    #[test]
    fn a_skins_file_is_said_by_its_kind_unless_it_is_ours() {
        let imported = "dance/Jan's Skin";
        for (path, said) in [
            ("Down Tap Note 4x4.png", "a .png file"),
            ("../../../Users/jan/Secret Mix.OGG", "a .ogg file"),
            ("/Users/jan/Library/x.svg", "a .svg file"),
            ("C:\\Users\\jan\\x.PNG", "a .png file"),
            ("cache:logs/ddi.log", "a .log file"),
            ("~/Jan\u{202e}gnp.exe", "a .exe file"),
            ("jan\u{1b}[2J.p\u{7}ng", "a file"),
            ("Jan Doe", "a file"),
            ("arrow.svg#Tap/2", "a part of a .svg file"),
            ("arrow.svg#Tap/2/3", "a part of a .svg file"),
            ("Jan/ramps.svg#Jan's gradient", "a gradient of a .svg file"),
            ("", "a file"),
        ] {
            assert_eq!(skin_file(imported, path), said, "{path:?}");
        }
        let ours = "bundled:dance/infinito";
        assert_eq!(skin_file(ours, "Tap Note.svg"), "Tap Note.svg");
        assert!(skin_file(ours, "Tap Note.svg").is_borrowed());
        assert_eq!(skin_file(ours, "parts/arrow.svg#Tap/2"), "parts/arrow.svg#Tap/2");
        assert_eq!(skin_file(BUILT_IN, "x.png"), "x.png");
        for hostile in [
            "../../Users/jan/x.png",
            "/Users/jan/x.png",
            "C:\\x.png",
            "cache:x.png",
            "x\u{202e}.png",
            "x\n.png",
        ] {
            assert_eq!(skin_file(ours, hostile), file(hostile), "{hostile:?}");
            assert!(!skin_file(ours, hostile).as_str().contains("jan"), "{hostile:?}");
        }
    }

    #[test]
    fn a_songs_folder_is_not_named_in_what_its_scripts_said() {
        let why = "/Songs/My Pack/Someone's Song/BG/default.lua:4: boom; /songs/My Pack/Someone's Song/x.lua";
        let said = song_text(why);
        assert_eq!(said, "song:BG/default.lua:4: boom; song:x.lua");
        assert!(song_text("out of fuel").is_borrowed());
    }
}
