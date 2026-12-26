//! What went wrong outside the game (the system, the browser, the
//! network), as the screens say it (plan `localization`, step 4).
//!
//! Errors from outside reach the screens as the system wrote them ("No
//! such file or directory (os error 2)", a `QuotaExceededError`): their
//! words are the system's, in its language or in English. [`error_text`]
//! reads what kind of failure it was from the names and codes systems
//! give (a DOMException's name, an OS error's code, an HTTP status) and
//! says that in the player's language, the system's words after it as
//! data; a failure of no kind it knows is the system's words alone. Our
//! own reports (what an import found, why a song did not load) are never
//! passed through here: they are values the screens word themselves.

use ddi_l10n::UiText;
use ddi_l10n::msg::errors as m;

/// A kind of failure outside the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureKind {
    /// A file, a folder, a record or a page is not there.
    NotFound,
    /// The system or the browser refused access.
    Denied,
    /// Out of storage (a disk, the browser's quota).
    Full,
    /// The network failed or the server could not be reached.
    Network,
    /// It took too long.
    Timeout,
    /// The data is damaged or not what it should be.
    Unreadable,
    /// This browser or system cannot do it.
    Unsupported,
    /// The browser keeps no files for the game ([`FILES_REFUSED`]).
    FilesRefused,
    /// The library was opened by a newer version of the game in another
    /// tab: this page is the older one.
    Updated,
}

/// What the web's song library says where a trial showed that the browser
/// refuses to store files (a private window may): what the browser itself
/// says there names its storage's workings, so [`failure`] leaves it out.
pub const FILES_REFUSED: &str = "the browser refuses to store files";

/// The kind of failure `raw` (an error as the system wrote it) says,
/// from the names and codes it carries; `None` when it says none known.
pub fn kind_of(raw: &str) -> Option<FailureKind> {
    use FailureKind::*;
    let has = |needles: &[&str]| needles.iter().any(|n| raw.contains(n));
    if raw.contains(FILES_REFUSED) {
        return Some(FilesRefused);
    }
    if raw.contains("VersionError") {
        return Some(Updated);
    }
    // Most specific first: a quota error is also a DOM error, a timeout
    // also a network one.
    if has(&[
        "QuotaExceeded",
        "os error 28)",
        "os error 112)",
        "No space left",
        "disk is full",
    ]) {
        Some(Full)
    } else if has(&["TimeoutError", "timed out", "os error 60)", "os error 110)"]) {
        Some(Timeout)
    } else if has(&[
        "NotAllowedError",
        "SecurityError",
        "os error 13)",
        "os error 1)",
        "os error 5)",
        "Permission denied",
        "Access is denied",
        "HTTP 401",
        "HTTP 403",
        "status 401",
        "status 403",
    ]) {
        Some(Denied)
    } else if has(&[
        "NotFoundError",
        "os error 2)",
        "os error 3)",
        "No such file",
        "cannot find the",
        "HTTP 404",
        "HTTP 410",
        "status 404",
        "status 410",
    ]) {
        Some(NotFound)
    } else if has(&[
        "NetworkError",
        "Failed to fetch",
        // WebKit's words for a fetch that failed.
        "TypeError: Load failed",
        "Connection refused",
        "connection refused",
        "os error 61)",
        "os error 111)",
        "dns error",
        "Network is unreachable",
    ]) {
        Some(Network)
    } else if has(&["NotSupportedError", "not supported"]) {
        Some(Unsupported)
    } else if has(&[
        "NotReadableError",
        "DataError",
        "EncodingError",
        "invalid data",
        "InvalidData",
        "stream did not contain valid UTF-8",
        "corrupt",
    ]) || names_a_place(raw)
    {
        Some(Unreadable)
    } else {
        None
    }
}

/// Whether `raw` names the place a reader stopped at as the JSON reader
/// does ("… at line 183 column 17"): data cut short or not what it
/// should be. Anywhere in its words: a browser's own reader goes on after
/// the place ("… of the JSON data").
fn names_a_place(raw: &str) -> bool {
    // How many digits `s` starts with.
    let digits = |s: &str| s.len() - s.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    raw.split(" at line ").skip(1).any(|rest| {
        let line = digits(rest);
        line > 0
            && rest[line..]
                .strip_prefix(" column ")
                .is_some_and(|column| digits(column) > 0)
    })
}

/// `raw`, an error as the system wrote it, as the screens show it: its
/// kind in the player's language and the system's words after it, else
/// the system's words alone (data).
pub fn error_text(raw: &str) -> UiText {
    let raw = raw.trim();
    match kind_of(raw) {
        Some(kind) => failure(kind, raw),
        None => UiText::data(raw),
    }
}

/// A failure of `kind`, with what the system said (`detail`, data).
pub fn failure(kind: FailureKind, detail: &str) -> UiText {
    match kind {
        FailureKind::NotFound => m::not_found(detail),
        FailureKind::Denied => m::denied(detail),
        FailureKind::Full => m::full(detail),
        FailureKind::Network => m::network(detail),
        FailureKind::Timeout => m::timeout(detail),
        FailureKind::Unreadable => m::unreadable(detail),
        FailureKind::Unsupported => m::unsupported(detail),
        FailureKind::FilesRefused => m::files_refused(),
        FailureKind::Updated => m::updated(),
    }
}

/// An I/O error (desktop's files, the share client's connection) as the
/// screens show it: its kind read from the error's own kind first.
pub fn io_error_text(e: &std::io::Error) -> UiText {
    use std::io::ErrorKind as K;
    let detail = e.to_string();
    let kind = match e.kind() {
        K::NotFound => Some(FailureKind::NotFound),
        K::PermissionDenied => Some(FailureKind::Denied),
        K::StorageFull | K::QuotaExceeded => Some(FailureKind::Full),
        K::TimedOut => Some(FailureKind::Timeout),
        K::ConnectionRefused
        | K::ConnectionReset
        | K::ConnectionAborted
        | K::NotConnected
        | K::HostUnreachable
        | K::NetworkUnreachable
        | K::NetworkDown => Some(FailureKind::Network),
        K::InvalidData | K::UnexpectedEof => Some(FailureKind::Unreadable),
        K::Unsupported => Some(FailureKind::Unsupported),
        _ => kind_of(&detail),
    };
    match kind {
        Some(kind) => failure(kind, &detail),
        None => UiText::data(detail),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_are_read_from_their_names_and_codes() {
        use FailureKind::*;
        for (raw, kind) in [
            (
                "writing the song library: JsValue(QuotaExceededError: …)",
                Some(Full),
            ),
            // As the web's song library says them (`error_words`).
            ("writing the song library: QuotaExceededError", Some(Full)),
            (
                "opening the song library: VersionError: The requested version (6) is less than the existing version (7).",
                Some(Updated),
            ),
            (
                "indexedDB: SecurityError: The operation is insecure.",
                Some(Denied),
            ),
            ("No such file or directory (os error 2)", Some(NotFound)),
            ("Permission denied (os error 13)", Some(Denied)),
            (
                "JsValue(NotAllowedError: The request is not allowed)",
                Some(Denied),
            ),
            ("TypeError: Failed to fetch", Some(Network)),
            // WebKit's words for the same.
            (
                "GET songs/index.json: TypeError: Load failed",
                Some(Network),
            ),
            ("connection timed out", Some(Timeout)),
            ("HTTP 404 Not Found", Some(NotFound)),
            ("JsValue(NotReadableError: …)", Some(Unreadable)),
            // The JSON reader's, with the place it stopped at.
            (
                "songs/index.json: EOF while parsing a string at line 183 column 17",
                Some(Unreadable),
            ),
            ("expected value at line 1 column 1", Some(Unreadable)),
            // Firefox's own reader's.
            (
                "SyntaxError: JSON.parse: unexpected character at line 1 column 1 of the JSON data",
                Some(Unreadable),
            ),
            // Words that name no such place say nothing.
            ("it stopped at line three", None),
            ("it stopped at line  column 5", None),
            ("it stopped at line 5 column x", None),
            ("a load failed", None),
            (
                &format!("{FILES_REFUSED}: Error preparing Blob/File data"),
                Some(FilesRefused),
            ),
            // The same words of a browser that stores files (one of them
            // lost before it was stored) say no more than themselves.
            ("Error preparing Blob/File data", None),
            ("something else", None),
        ] {
            assert_eq!(kind_of(raw), kind, "{raw}");
        }
    }

    #[test]
    fn a_failure_says_its_kind_and_the_system_s_words() {
        ddi_l10n::set_language("en");
        assert_eq!(
            &*error_text("No such file or directory (os error 2)"),
            "not found (No such file or directory (os error 2))"
        );
        assert_eq!(&*error_text("odd"), "odd");
        assert_eq!(
            &*error_text(&format!("{FILES_REFUSED}: Error preparing Blob/File data")),
            "the browser did not let the game store the files, which can happen in a private window"
        );
        let e = std::io::Error::new(std::io::ErrorKind::PermissionDenied, "nope");
        assert_eq!(&*io_error_text(&e), "access was refused (nope)");
        let updated = "opening the song library: VersionError: …";
        assert_eq!(
            &*error_text(updated),
            "the game was updated in another tab, so load this page again"
        );
        ddi_l10n::set_language("ja");
        assert!(error_text("QuotaExceededError").starts_with("保存容量"));
        assert!(error_text(updated).starts_with("ほかのタブ"));
        ddi_l10n::set_language("en");
    }
}
