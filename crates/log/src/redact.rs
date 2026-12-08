//! The backstop of "What a record carries" (`docs/plans/logging.md`;
//! code review 3): before a record is kept (the ring, the file), the
//! places the shell names ([`set_places`]: the game's folders, the home
//! folder) are written by their names in its message and its values, so
//! that a path nobody read the call site of (a dependency's) never
//! carries the account's name into what a player may send. stderr shows
//! what a developer's terminal always showed.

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

/// `text` with the places named.
pub fn text(text: &str) -> Cow<'_, str> {
    let places = PLACES.read().unwrap_or_else(PoisonError::into_inner);
    named(text, &places)
}

/// `record` with the places named, where it names one.
pub fn record(record: &Record) -> Cow<'_, Record> {
    let places = PLACES.read().unwrap_or_else(PoisonError::into_inner);
    if places.is_empty() {
        return Cow::Borrowed(record);
    }
    let message = named(&record.message, &places);
    let changed = |v: &Value| matches!(v, Value::Str(s) if matches!(named(s, &places), Cow::Owned(_)));
    if matches!(message, Cow::Borrowed(_)) && !record.fields.iter().any(|(_, v)| changed(v)) {
        return Cow::Borrowed(record);
    }
    let mut r = record.clone();
    r.message = message.into_owned();
    for (_, v) in &mut r.fields {
        if let Value::Str(s) = v
            && let Cow::Owned(n) = named(s, &places)
        {
            *s = n;
        }
    }
    Cow::Owned(r)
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
