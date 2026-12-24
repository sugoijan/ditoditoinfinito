//! The backstop of "What a record carries" (plan `logging`;
//! code review 3): before a record is kept (the ring, the file), the
//! places the shell names ([`set_places`]: the game's folders, the home
//! folder) are written by their names in its message and its values, so
//! that a path nobody read the call site of (a dependency's) never
//! carries the account's name into what a player may send; and a shared
//! song's id written without its share's (`shared:<share>:<n>` as
//! `shared:<n>`, round LG3: the records say it so through
//! `ddi_ui::said::Song`, this the last net). stderr shows what a
//! developer's terminal always showed. One thing no writer is given,
//! stderr neither: the platform account's id in a profile's folder's name
//! ([`accountless`]).

use std::borrow::Cow;
use std::sync::{PoisonError, RwLock};

use crate::record::{Record, Value};

/// A place written by its name: `path` (absolute, without a separator at
/// its end) as `name` (`cache:` for the game's folders, whose paths
/// below it follow at once, `cache:songs/x.ogg`, as desktop's
/// `logging::relative` writes them; `~` for the home folder, whose follow
/// a separator, `~/Music`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub path: String,
    pub name: String,
    /// The separator after `path` is the name's (`cache:` + `songs/…`),
    /// else kept (`~` + `/Music`).
    pub eats_separator: bool,
}

impl Place {
    /// One of the game's folders, as `cache:`.
    pub fn folder(path: &str, name: &str) -> Place {
        Place {
            path: trimmed(path),
            name: format!("{name}:"),
            eats_separator: true,
        }
    }

    /// The home folder, as `~`.
    pub fn home(path: &str) -> Place {
        Place {
            path: trimmed(path),
            name: "~".into(),
            eats_separator: false,
        }
    }
}

fn trimmed(path: &str) -> String {
    path.trim_end_matches(['/', '\\']).to_string()
}

static PLACES: RwLock<Vec<Place>> = RwLock::new(Vec::new());

/// The places written by their names from now (the longest first, so that
/// the cache folder inside the home folder is the cache's). A place of
/// one character or none (`/`) is left out.
pub fn set_places(places: Vec<Place>) {
    let mut places: Vec<Place> = places.into_iter().filter(|p| p.path.len() > 1).collect();
    places.sort_by(|a, b| b.path.len().cmp(&a.path.len()).then_with(|| a.path.cmp(&b.path)));
    places.dedup_by(|a, b| a.path == b.path);
    *PLACES.write().unwrap_or_else(PoisonError::into_inner) = places;
}

/// The places named now.
pub fn places() -> Vec<Place> {
    PLACES.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// `text` with the places named and the shares' ids left out.
pub fn text(text: &str) -> Cow<'_, str> {
    let places = PLACES.read().unwrap_or_else(PoisonError::into_inner);
    kept(text, &places)
}

/// `record` with the places named and the shares' ids left out, where it
/// has one.
pub fn record(record: &Record) -> Cow<'_, Record> {
    let places = PLACES.read().unwrap_or_else(PoisonError::into_inner);
    let message = kept(&record.message, &places);
    let changed = |v: &Value| matches!(v, Value::Str(s) if matches!(kept(s, &places), Cow::Owned(_)));
    if matches!(message, Cow::Borrowed(_)) && !record.fields.iter().any(|(_, v)| changed(v)) {
        return Cow::Borrowed(record);
    }
    let mut r = record.clone();
    r.message = message.into_owned();
    for (_, v) in &mut r.fields {
        if let Value::Str(s) = v
            && let Cow::Owned(n) = kept(s, &places)
        {
            *s = n;
        }
    }
    Cow::Owned(r)
}

/// The folder that holds the other profiles' folders, and what a platform
/// account's folder's name in it starts with, its id in decimal after:
/// here, where the id is left out of what is written ([`accountless`]),
/// for desktop to name its folders by.
pub const PROFILES: &str = "profiles";
pub const ACCOUNT_KEY: &str = "account-";

/// `text` with the id left out of each path in a platform account's
/// profile's folder: `profiles/account-<digits>` (either separator, or a
/// doubled one, as a path's `Debug` writes Windows') as
/// `profiles/account-…`; nothing else changed.
pub fn accountless(text: &str) -> Cow<'_, str> {
    if !text.contains(ACCOUNT_KEY) {
        return Cow::Borrowed(text);
    }
    let mut out = String::new();
    let mut done = 0;
    for (at, _) in text.match_indices(ACCOUNT_KEY) {
        let digits = at + ACCOUNT_KEY.len();
        let id = text[digits..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        let before = &text[..at];
        let folder = before.trim_end_matches(['/', '\\']);
        if id > 0 && folder.len() < before.len() && folder.ends_with(PROFILES) {
            out.push_str(&text[done..digits]);
            out.push('…');
            done = digits + id;
        }
    }
    if done == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

/// `record`'s message and values as [`accountless`] writes them.
pub(crate) fn forget_accounts(record: &mut Record) {
    let texts = record.fields.iter_mut().filter_map(|(_, v)| match v {
        Value::Str(s) => Some(s),
        _ => None,
    });
    for text in std::iter::once(&mut record.message).chain(texts) {
        if let Cow::Owned(t) = accountless(text) {
            *text = t;
        }
    }
}

/// [`named`], then [`unshared`].
fn kept<'a>(text: &'a str, places: &[Place]) -> Cow<'a, str> {
    match named(text, places) {
        Cow::Borrowed(t) => unshared(t),
        Cow::Owned(t) => Cow::Owned(unshared(&t).into_owned()),
    }
}

/// A shared song's id (`shared:<share>:<n>`, the share's id 1 to 32
/// letters and digits, as `ddi_share_protocol::valid_id` reads one, `n`
/// digits; `shared` not part of a longer word) written `shared:<n>`;
/// nothing else changed.
fn unshared(text: &str) -> Cow<'_, str> {
    const MARK: &str = "shared:";
    if !text.contains(MARK) {
        return Cow::Borrowed(text);
    }
    let mut out = String::new();
    let mut done = 0;
    let mut from = 0;
    while let Some(at) = text[from..].find(MARK).map(|i| i + from) {
        from = at + MARK.len();
        let starts = text[..at].chars().next_back().is_none_or(|c| !c.is_alphanumeric());
        let rest = &text[from..];
        let share = rest.bytes().take_while(u8::is_ascii_alphanumeric).count();
        let digits = rest[share..]
            .strip_prefix(':')
            .map_or(0, |r| r.bytes().take_while(u8::is_ascii_digit).count());
        // Its number ends the id (`shared:Ab12:0x` is no id).
        let ends = rest[share..]
            .get(1 + digits..)
            .and_then(|r| r.chars().next())
            .is_none_or(|c| !c.is_alphanumeric());
        if starts && (1..=32).contains(&share) && digits > 0 && ends {
            out.push_str(&text[done..from]);
            done = from + share + 1;
            from = done + digits;
        }
    }
    if done == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

/// A character that may go on a path's last part (after it a place is
/// another folder's name, `/Users/jan` is not `/Users/janet`).
fn in_name(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '~' | '@' | '+')
}

fn named<'a>(text: &'a str, places: &[Place]) -> Cow<'a, str> {
    if !places.iter().any(|p| text.contains(p.path.as_str())) {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    'scan: while !rest.is_empty() {
        for p in places {
            if let Some(after) = rest.strip_prefix(p.path.as_str()) {
                let next = after.chars().next();
                match next {
                    Some('/' | '\\') => {
                        out.push_str(&p.name);
                        rest = if p.eats_separator { &after[1..] } else { after };
                        continue 'scan;
                    }
                    Some(c) if in_name(c) => {}
                    _ => {
                        out.push_str(&p.name);
                        rest = after;
                        continue 'scan;
                    }
                }
            }
        }
        let c = rest.chars().next().unwrap_or_default();
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places() -> Vec<Place> {
        let mut p = vec![
            Place::home("/Users/someone/"),
            Place::folder("/Users/someone/Library/Caches/ddi", "cache"),
            Place::folder("C:\\Users\\someone\\AppData\\Local\\ddi", "data"),
        ];
        p.sort_by_key(|p| std::cmp::Reverse(p.path.len()));
        p
    }

    /// Round LG3: a shared song's id without its share's, every other id
    /// as it was.
    #[test]
    fn a_shared_songs_id_loses_its_share() {
        let u = |t: &str| unshared(t).into_owned();
        assert_eq!(u("song=shared:AbCd1234:0"), "song=shared:0");
        assert_eq!(u("shared:AbCd1234:12 and shared:Zz9:3."), "shared:12 and shared:3.");
        for kept in [
            "song=beatucada",
            "song=u-0123456789abcdef",
            "song=src:0123456789abcdef:2",
            "song=shared:0",
            "overshared:AbCd:1",
            "shared:AbCd:1x",
            "shared:Ab-Cd:1",
            "shared:AbCd:",
            "shared:",
            "shared:0123456789abcdef0123456789abcdef0:1",
            "ü shared: 日本語",
        ] {
            assert_eq!(u(kept), kept);
            assert!(matches!(unshared(kept), Cow::Borrowed(_)), "{kept}");
        }
        // The places first, then the share.
        let p = places();
        assert_eq!(
            kept("/Users/someone/Library/Caches/ddi/shares/x shared:AbCd1234:0", &p),
            "cache:shares/x shared:0"
        );
    }

    #[test]
    fn an_accounts_folder_loses_its_id() {
        let a = |t: &str| accountless(t).into_owned();
        assert_eq!(
            a("data:profiles/account-76001/plays/1.json"),
            "data:profiles/account-…/plays/1.json"
        );
        assert_eq!(
            a(
                "moved C:\\d\\profiles\\account-1\\plays to \"D:\\\\profiles\\\\account-18446744073709551615\", x"
            ),
            "moved C:\\d\\profiles\\account-…\\plays to \"D:\\\\profiles\\\\account-…\", x"
        );
        for kept in [
            "account-76001",
            "profiles/guest/plays",
            "profiles/account-",
            "profiles/account-x1",
            "profiles account-1",
            "other/account-1",
            "日本語 account- profiles/",
        ] {
            assert_eq!(a(kept), kept);
            assert!(matches!(accountless(kept), Cow::Borrowed(_)), "{kept}");
        }
    }

    #[test]
    fn the_places_are_named_by_whole_names() {
        let p = places();
        let n = |t: &str| named(t, &p).into_owned();
        assert_eq!(
            n("Failed to load '/Users/someone/Library/Caches/ddi/songs/x.ogg'"),
            "Failed to load 'cache:songs/x.ogg'"
        );
        assert_eq!(n("font /Users/someone/Library/Fonts/a.ttf bad"), "font ~/Library/Fonts/a.ttf bad");
        assert_eq!(n("in /Users/someone"), "in ~");
        assert_eq!(n("(/Users/someone/Library/Caches/ddi)"), "(cache:)");
        assert_eq!(n("/Users/someoneelse/x"), "/Users/someoneelse/x", "another account");
        assert_eq!(
            n("C:\\Users\\someone\\AppData\\Local\\ddi\\songs\\a.sm"),
            "data:songs\\a.sm"
        );
        assert_eq!(n("nothing here"), "nothing here");
        assert!(matches!(named("nothing here", &p), Cow::Borrowed(_)));
        assert_eq!(n("ü /Users/someone/ü"), "ü ~/ü");
    }
}
