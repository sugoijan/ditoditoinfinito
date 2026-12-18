//! What failed, as a record says it, for every crate that logs
//! (plan `logging`, "What a record carries"; desktop's round DL,
//! the web's round LG2 and the rooms' round LG3, which moved these words
//! here from `ddi_session::said` so that the room client says them too):
//! never an address's path or query, a song's title or a file's path in
//! it, nor what a browser said of a person's file. Pure: the words, not
//! the record. An announcer's and a skin's names are
//! `ddi_session::announcer::said_announcer` and `ddi_noteskin::said`.

use ddi_library::share::ShareError;

use crate::screens::failures::LoadFailure;

/// What every `said` function answers (round S6C): one type for the
/// three crates' `said` modules, `ddi_noteskin::said`'s.
pub use ddi_noteskin::said::Said;

/// A file someone named, by its kind alone (round LW,
/// `ddi_noteskin::said::file`).
pub use ddi_noteskin::said::file;

/// An I/O error as a record carries it (round LW): the operating system's
/// own words and number (`Permission denied (os error 13)`, as
/// [`other`] keeps them) where the system made the error, else its kind
/// in the standard library's words (`entity not found`); never words a
/// program put in one, which may name a file.
pub fn io(e: &std::io::Error) -> Said<'static> {
    if e.raw_os_error().is_some()
        && let Some(words) = os_error(&e.to_string())
    {
        return Said::decided(words);
    }
    Said::decided(e.kind().to_string())
}

/// A JSON reader's error as a record carries it (round LW): what kind of
/// error and where (`not JSON at line 3 column 9`); never its words, which
/// may quote what was read.
pub fn json(e: &serde_json::Error) -> Said<'static> {
    use serde_json::error::Category;
    let what = match e.classify() {
        Category::Io => "not read",
        Category::Syntax => "not JSON",
        Category::Data => "JSON of another shape",
        Category::Eof => "JSON cut short",
    };
    Said::decided(if e.line() > 0 {
        format!("{what} at line {} column {}", e.line(), e.column())
    } else {
        what.to_string()
    })
}

/// `text` (an error's words) with every web address in it cut to its
/// host (`https://example.com/…`): a record never carries an address's
/// path or query, where a share's id, a ticket, an invite or a song's
/// file can be. A `blob:` address is the browser's own, and kept.
pub fn without_addresses(text: &str) -> Said<'static> {
    Said::decided(cut_addresses(text))
}

fn cut_addresses(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = ["http://", "https://", "ws://", "wss://"]
        .iter()
        .filter_map(|scheme| rest.find(scheme).map(|i| (i, scheme.len())))
        .min()
    {
        let (start, scheme) = at;
        out.push_str(&rest[..start + scheme]);
        let address = &rest[start + scheme..];
        let end = address
            .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | '>' | ','))
            .unwrap_or(address.len());
        let host_end = address[..end].find(['/', '?', '#']).unwrap_or(end);
        out.push_str(&address[..host_end]);
        if host_end < end {
            out.push_str("/…");
        }
        rest = &address[end..];
    }
    out.push_str(rest);
    out
}

/// A share's failure as a record carries it: never the song's title nor
/// a file's path it names, and the system's words without their
/// addresses ([`without_addresses`]).
pub fn share_error(e: &ShareError) -> Said<'static> {
    match e.root() {
        ShareError::NoChart(_) => Said::decided("a song's chart could not be read"),
        ShareError::BadPath(_) => Said::decided("a path a share cannot keep"),
        ShareError::Status { status, .. } => Said::decided(format!("HTTP {status}")),
        // What the system said, by its error's name alone: the web's
        // upload puts a song's failure there, which names its file and
        // its folder (round LG3, code review 4).
        ShareError::Failed { doing, error } => Said::decided(format!("{doing}: {}", other(error))),
        // The reader's words may quote the server's answer.
        ShareError::Answer(_) => Said::decided("the server's answer did not read"),
        other => js_error(&other.to_string()),
    }
}

/// An API request's path as a record carries it: its fixed words, every
/// other part (a room's id, an invite, a sign-in's attempt) `*`, its
/// query left out.
pub fn api_path(path: &str) -> Said<'static> {
    const WORDS: [&str; 22] = [
        "api",
        "attempts",
        "audience",
        "auth",
        "bots",
        "chat",
        "emotes",
        "grant",
        "invite",
        "invites",
        "join",
        "login",
        "me",
        "recheck",
        "rooms",
        "s",
        "sockets",
        "songs",
        "subscribe",
        "ticket",
        "twitch",
        "ws",
    ];
    let path = path.split(['?', '#']).next().unwrap_or_default();
    Said::decided(
        path.split('/')
            .map(|p| {
                if p.is_empty() || WORDS.contains(&p) {
                    p
                } else {
                    "*"
                }
            })
            .collect::<Vec<_>>()
            .join("/"),
    )
}

/// An error's words as the web shell made them (`js_err`'s
/// `context: JsValue(…)`, a browser's value written as Rust writes it)
/// as a record carries them: our words kept, each browser value cut to
/// its error's name (`JsValue(NotReadableError)`), its message and stack
/// left out, which may name a person's file or carry an address; a
/// value that is no error `JsValue(…)`; then [`without_addresses`]. A
/// string value (`JsValue("…")`) ends at its closing quote; any other
/// value at the end of the text (round LG3, code review 4: a `)` in its
/// message, `01) Someone's Song.ogg`, would end it early), our words
/// after it left out with it.
pub fn js_error(text: &str) -> Said<'static> {
    const VALUE: &str = "JsValue(";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(VALUE) {
        out.push_str(&rest[..at + VALUE.len()]);
        let inner = &rest[at + VALUE.len()..];
        if let Some(string) = inner.strip_prefix('"') {
            // To its closing quote and parenthesis, its escapes passed
            // over; else the end.
            let mut escaped = false;
            let mut end = None;
            for (i, c) in string.char_indices() {
                match c {
                    _ if escaped => escaped = false,
                    '\\' => escaped = true,
                    '"' if string[i + 1..].starts_with(')') => {
                        end = Some(i + 2);
                        break;
                    }
                    _ => {}
                }
            }
            out.push_str("…)");
            rest = end.map_or("", |e| &string[e..]);
            continue;
        }
        out.push_str(&error_name(inner).unwrap_or_else(|| "…".into()));
        out.push(')');
        rest = "";
    }
    out.push_str(rest);
    without_addresses(&out)
}

/// The name a browser's error starts with (`TypeError: …`,
/// `NotAllowedError: …`, `Error`): a word of letters ending in `Error` or
/// `Exception`, or `Error` itself.
fn error_name(value: &str) -> Option<String> {
    let head = value.split([':', '\n']).next()?.trim();
    let word = head.chars().all(|c| c.is_ascii_alphabetic());
    (word && (head.ends_with("Error") || head.ends_with("Exception"))).then(|| head.to_string())
}

/// A song's load that failed, as a record carries it: what failed in a
/// few words, never the file, the folder or what was said of either (a
/// share's failure by [`share_error`]).
pub fn load_failure(e: &LoadFailure) -> Said<'static> {
    Said::decided(match e {
        LoadFailure::NoSong => "no such song".into(),
        LoadFailure::File { .. } => "a file not read".into(),
        LoadFailure::Missing { .. } => "a file no longer stored".into(),
        LoadFailure::FolderUnknown => "its folder not known".into(),
        LoadFailure::FolderGone => "its folder no longer kept".into(),
        LoadFailure::NotInFolder { .. } => "a file no longer in its folder".into(),
        LoadFailure::Chart { .. } => "its chart not read".into(),
        LoadFailure::Music(_) => "its music not decoded".into(),
        LoadFailure::WorkGone => "its work no longer stored".into(),
        LoadFailure::Work(_) => "its work not read".into(),
        LoadFailure::Share(e) => format!("its share: {}", share_error(e)),
        LoadFailure::OverLimit(_) => "over a shared song's limits".into(),
        LoadFailure::Audio(e) => format!("the sound: {}", js_error(e)),
        LoadFailure::Other(e) => return other(e),
    })
}

/// A failure the shells wrote as words of their own (`LoadFailure::Other`,
/// a share's `Failed`: `context: what the system said`), as a record
/// carries it (round LG3, code review 4): the context where it is plain
/// words (letters, digits, spaces, `-` and `_`; a file's name, a key or
/// an id has a dot, a slash, a quote or a colon), and the system's error
/// by its name alone; words with no context, the system's or a person's,
/// `failed`. A desktop's `?` of an I/O error may name its file, the web's
/// IndexedDB error its key, the web's upload a song's folder.
pub fn other(text: &str) -> Said<'static> {
    let (head, rest) = text.split_once(": ").unwrap_or(("", text));
    let plain = !head.is_empty()
        && head.len() <= 40
        && head.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_'));
    let head = if plain { head } else { "failed" };
    let name = match rest.find("JsValue(") {
        Some(at) => error_name(&rest[at + "JsValue(".len()..]).map(|n| format!("JsValue({n})")),
        None => os_error(rest).or_else(|| error_name(rest)),
    };
    Said::decided(match name {
        Some(name) => format!("{head}: {name}"),
        None => head.to_string(),
    })
}

/// The system's own words for an I/O error, as Rust's `io::Error` writes
/// an operating system's (`No such file or directory (os error 2)`): a
/// description of the system's, letters and spaces alone, then its
/// number; never a path, which those words never hold.
fn os_error(text: &str) -> Option<String> {
    let (words, number) = text.trim_end().strip_suffix(')')?.rsplit_once(" (os error ")?;
    let plain = !words.is_empty()
        && words.len() <= 60
        && words.chars().all(|c| c.is_ascii_alphabetic() || matches!(c, ' ' | '-' | '\''));
    let number_ok = !number.is_empty() && number.len() <= 6
        && number.trim_start_matches('-').bytes().all(|b| b.is_ascii_digit());
    (plain && number_ok).then(|| format!("{words} (os error {number})"))
}

/// An announcer's line as a record carries it (round QL): by its folder's
/// name, the game's own words (`gameplay ready`, `gameplay 100 combo`,
/// `select music comment new`), StepMania's alias written as the game's
/// name for it; any other name (a pack's own folder, a sound's file, a
/// person's words) `another line`, never as it was written. A sound's
/// place in its pack (`select music intro/a.wav`) is its line alone.
pub fn line(folder: &str) -> Said<'static> {
    let folder = folder.split('/').next().unwrap_or_default();
    match ddi_library::announcer::Line::parse(folder) {
        Some(l) => Said::decided(l.folder()),
        None => Said::ours("another line"),
    }
}

/// [`line`] of each of `folders`, in their order, by `,` (`none`: no
/// line).
pub fn lines<'a>(folders: impl IntoIterator<Item = &'a str>) -> Said<'static> {
    let said: Vec<String> = folders
        .into_iter()
        .map(|f| line(f).as_str().to_string())
        .collect();
    if said.is_empty() {
        Said::ours("none")
    } else {
        Said::decided(said.join(","))
    }
}

/// A song's id as a record carries it (round LG3, code review 4): a
/// library's id as it is (a bundled song's name, an imported song's
/// hash, a source's fetched song `src:<16 hex>:<n>`, the hash of its
/// source's and item's ids, which opens nothing), a song shared by link
/// or a room's share (`shared:<share>:<n>`) `shared:<n>`: the share's id
/// is what reads it, never in a record; a song a plugin keeps in its own
/// store whose id is the plugin's own words ([`kept_ids`]) `kept:<16
/// hex>`, a hash of that id (code review 5, plugins L2). The play's and
/// the room's records take a [`Song`], never the id as text, so that a
/// record of one is written through this alone.
pub fn song(id: &str) -> Song<'_> {
    Song(id)
}

/// The ids songs kept by plugins in stores of their own were listed
/// with this run (the plugin's choice, up to 128 letters, digits, `.`,
/// `_` and `-`: a title, a person's name), those that are not an id of
/// the game's own shape: a record says each by a hash ([`song`]). Kept
/// for the run, a plugin switched off included: its plays and replays
/// are said the same.
pub fn kept_ids<'a>(ids: impl IntoIterator<Item = &'a str>) {
    let ids: Vec<&str> = ids.into_iter().filter(|id| !games_own(id)).collect();
    if ids.is_empty() {
        return;
    }
    if let Ok(mut kept) = kept().write() {
        kept.extend(ids.into_iter().map(str::to_string));
    }
}

fn kept() -> &'static std::sync::RwLock<std::collections::HashSet<String>> {
    static KEPT: std::sync::OnceLock<std::sync::RwLock<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    KEPT.get_or_init(Default::default)
}

/// An id of a shape the game makes, a hash that opens nothing: an
/// imported song's `u-<16 hex>`, the DanOni importer's `u-<64 hex>`, a
/// fetched song's `src:…`, a share's `shared:…`.
fn games_own(id: &str) -> bool {
    let hex = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    match id.strip_prefix("u-") {
        Some(h) => (h.len() == 16 || h.len() == 64) && hex(h),
        None => id.starts_with("src:") || id.starts_with("shared:"),
    }
}

/// A song's library id for a record: written ([`std::fmt::Display`]) as
/// [`song`] says, the share's id left out. The id itself, for what is not
/// a record, is [`Song::id`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Song<'a>(&'a str);

impl<'a> Song<'a> {
    /// The library id, whole: never for a record.
    pub fn id(self) -> &'a str {
        self.0
    }
}

impl std::fmt::Display for Song<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match ddi_library::share::parse_song_id(self.0) {
            Some((_, n)) => write!(f, "shared:{n}"),
            // A malformed one: what follows may be an id still.
            None if self.0.starts_with("shared:") => f.write_str("shared"),
            None if kept().read().is_ok_and(|k| k.contains(self.0)) => write!(
                f,
                "kept:{:016x}",
                ddi_library::pack::fnv1a64(self.0.as_bytes())
            ),
            None => f.write_str(self.0),
        }
    }
}
