//! What failed, as a record says it, for both shells
//! (`docs/plans/logging.md`, "What a record carries"; desktop's round DL
//! and the web's round LG2): never an address's path or query, a song's
//! title or a file's path in it, nor what a browser said of a person's
//! file. Pure: the words, not the record. An announcer's and a skin's
//! names are `crate::announcer::said_announcer` and
//! `ddi_noteskin::said`.

use ddi_library::share::ShareError;
use ddi_ui::screens::failures::LoadFailure;

/// `text` (an error's words) with every web address in it cut to its
/// host (`https://example.com/…`): a record never carries an address's
/// path or query, where a share's id, a ticket, an invite or a song's
/// file can be. A `blob:` address is the browser's own, and kept.
pub fn without_addresses(text: &str) -> String {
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
pub fn share_error(e: &ShareError) -> String {
    match e.root() {
        ShareError::NoChart(_) => "a song's chart could not be read".into(),
        ShareError::BadPath(_) => "a path a share cannot keep".into(),
        ShareError::Status { status, .. } => format!("HTTP {status}"),
        other => js_error(&other.to_string()),
    }
}

/// An API request's path as a record carries it: its fixed words, every
/// other part (a room's id, an invite, a sign-in's attempt) `*`, its
/// query left out.
pub fn api_path(path: &str) -> String {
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
    path.split('/')
        .map(|p| {
            if p.is_empty() || WORDS.contains(&p) {
                p
            } else {
                "*"
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// An error's words as the web shell made them (`js_err`'s
/// `context: JsValue(…)`, a browser's value written as Rust writes it)
/// as a record carries them: our words kept, each browser value cut to
/// its error's name (`JsValue(NotReadableError)`), its message and stack
/// left out, which may name a person's file or carry an address; a
/// value that is no error `JsValue(…)`; then [`without_addresses`].
pub fn js_error(text: &str) -> String {
    const VALUE: &str = "JsValue(";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(VALUE) {
        out.push_str(&rest[..at + VALUE.len()]);
        let inner = &rest[at + VALUE.len()..];
        // To its closing parenthesis (the message's own counted), else
        // the end.
        let mut depth = 1usize;
        let mut end = inner.len();
        for (i, c) in inner.char_indices() {
            match c {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i;
                        break;
                    }
                }
                _ => {}
            }
        }
        out.push_str(&error_name(&inner[..end]).unwrap_or_else(|| "…".into()));
        out.push(')');
        rest = inner.get(end + 1..).unwrap_or_default();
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
pub fn load_failure(e: &LoadFailure) -> String {
    match e {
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
        LoadFailure::Other(e) => js_error(e),
    }
}

/// Why a kept play could not be replayed or be a ghost, as a record
/// carries it: an imported skin by no name
/// (`ddi_noteskin::said::skin`), the song's failure by its kind
/// ([`load_failure`]), the storage's words by their errors' names.
pub fn refusal(r: &ddi_ui::state::history::Refusal) -> String {
    use ddi_ui::state::history::Refusal;
    match r {
        Refusal::MissingSkin(key) => {
            format!("its noteskin {} is not installed", ddi_noteskin::said::skin(key))
        }
        Refusal::Song(e) => format!("its song could not be read: {}", load_failure(e)),
        Refusal::History(e) => format!("the play history could not be read: {}", js_error(e)),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_is_cut_to_its_host() {
        assert_eq!(without_addresses("io: timed out"), "io: timed out");
        assert_eq!(
            without_addresses("GET https://x.test/api/shares/ab12/files/song.ogg failed"),
            "GET https://x.test/… failed"
        );
        assert_eq!(
            without_addresses("(wss://x.test/sockets/r1?ticket=t)"),
            "(wss://x.test/…)"
        );
    }

    #[test]
    fn an_api_path_keeps_its_fixed_words() {
        assert_eq!(api_path("/invites/aB3dEf"), "/invites/*");
        assert_eq!(api_path("/auth/attempts/9f2c?x=1"), "/auth/attempts/*");
        assert_eq!(api_path("/rooms/R1/songs/grant"), "/rooms/*/songs/grant");
    }

    #[test]
    fn a_browsers_error_by_its_name_alone() {
        let said = js_error(
            "reading: JsValue(NotReadableError: The file “Jan's mix (final).ogg” could not be read\n    at x (https://x.test/app.js:1:2))",
        );
        assert_eq!(said, "reading: JsValue(NotReadableError)");
        assert_eq!(
            js_error("Blob: JsValue(\"C:\\\\Users\\\\jan\\\\song.ogg\"); decoded with the defaults"),
            "Blob: JsValue(…); decoded with the defaults"
        );
        assert_eq!(
            js_error("fetch: JsValue(TypeError: Failed to fetch https://x.test/s/ab/My Song.ogg"),
            "fetch: JsValue(TypeError)"
        );
        assert_eq!(js_error("the audio context closed"), "the audio context closed");
    }

    #[test]
    fn a_load_failure_by_its_kind_alone() {
        let file = LoadFailure::File {
            file: "Someone's Song.ogg".into(),
            error: "JsValue(NotFoundError: Someone's Song.ogg)".into(),
        };
        assert_eq!(load_failure(&file), "a file not read");
        let folder = LoadFailure::NotInFolder {
            file: "a.ogg".into(),
            folder: "Jan's Songs".into(),
        };
        assert!(!load_failure(&folder).contains("Jan"));
        assert_eq!(
            load_failure(&LoadFailure::Other("idb: JsValue(QuotaExceededError: …)".into())),
            "idb: JsValue(QuotaExceededError)"
        );
    }

    #[test]
    fn a_refusal_names_no_imported_skin_and_no_file() {
        use ddi_ui::state::history::Refusal;
        assert_eq!(
            refusal(&Refusal::MissingSkin("dance/someone's skin".into())),
            "its noteskin imported is not installed"
        );
        assert_eq!(
            refusal(&Refusal::MissingSkin("bundled:dance/infinito".into())),
            "its noteskin bundled:dance/infinito is not installed"
        );
        let song = Refusal::Song(LoadFailure::Missing {
            file: "Someone's Song.ogg".into(),
        });
        assert!(!refusal(&song).contains("Someone"));
        assert_eq!(refusal(&Refusal::Gone), "this play is no longer kept");
    }

    /// A record made of these words holds nothing of the person's
    /// (`ddi_log::testing::capture`, as the shells' records are).
    #[test]
    fn a_record_of_these_words_holds_no_file_and_no_address() {
        let cap = ddi_log::testing::capture("info");
        let e = LoadFailure::Chart {
            file: "Secret Pack/Someone's Song.ssc".into(),
            error: "line 3".into(),
        };
        ddi_log::warn!(target: "ddi::play", error = %load_failure(&e), "the song did not load");
        ddi_log::warn!(
            target: "ddi::room",
            error = %js_error("downloading: JsValue(TypeError: https://x.test/api/s/Ab/files/Secret%20Pack/x.ogg)"),
            "a room's song was not downloaded"
        );
        let records = cap.take();
        assert_eq!(records.len(), 2);
        for r in &records {
            let line = r.line();
            for bad in ["Secret", "Someone", "x.ogg", "/api/"] {
                assert!(!line.contains(bad), "{bad} in {line}");
            }
        }
    }
}
