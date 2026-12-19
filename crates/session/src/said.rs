//! What failed, as a record says it, for both shells
//! (plan `logging`, "What a record carries"; desktop's round DL
//! and the web's round LG2): never an address's path or query, a song's
//! title or a file's path in it, nor what a browser said of a person's
//! file. Pure: the words, not the record. The words themselves are
//! `ddi_ui::said`'s since round LG3 (the room client says them too),
//! re-exported here; a replay's refusal is this crate's. An announcer's
//! and a skin's names are `crate::announcer::said_announcer` and
//! `ddi_noteskin::said`.

#[cfg(test)]
use ddi_ui::screens::failures::LoadFailure;

/// The words moved to `ddi_ui::said` in round LG3 (the room client says
/// them too), kept here under their names for both shells.
pub use ddi_ui::said::{
    Said, Song, api_path, file, io, js_error, json, line, lines, load_failure, other, share_error, song,
    without_addresses,
};

/// Why a kept play could not be replayed or be a ghost, as a record
/// carries it: an imported skin by no name
/// (`ddi_noteskin::said::skin`), the song's failure by its kind
/// ([`load_failure`]), the storage's words by their errors' names.
pub fn refusal(r: &ddi_ui::state::history::Refusal) -> Said<'static> {
    use ddi_ui::state::history::Refusal;
    Said::decided(match r {
        Refusal::MissingSkin(key) => {
            format!("its noteskin {} is not installed", ddi_noteskin::said::skin(key))
        }
        Refusal::Song(e) => format!("its song could not be read: {}", load_failure(e)),
        Refusal::History(e) => format!("the play history could not be read: {}", js_error(e)),
        other => other.to_string(),
    })
}

/// An entry of `trace` as a record carries it (`ddi::announcer` at
/// debug, plan `announcer-revamp`, section 2.11): its words
/// ([`crate::announcer::trace::Trace::words`]), which hold the lines by
/// the folder names the game knows (`line`'s), numbers and the
/// director's fixed words, never a pack's or a song's names.
pub fn trace_entry(
    trace: &crate::announcer::trace::Trace,
    e: &crate::announcer::trace::Entry,
) -> Said<'static> {
    Said::decided(trace.words(e))
}

/// A line the video decoder wrote (desktop's helper's FFmpeg, round VF)
/// as a record carries it: FFmpeg's own words (`[h264 @ 0x6000…] error
/// while decoding MB 12 4, bytestream -5`) kept; whatever may be a path or
/// a name left out, each run of it one `…`. A path (a word with `/` or
/// `\`) or a file's name (`song.mp4`: letters, a dot, two to five letters
/// or digits) takes with it every word before it back to FFmpeg's
/// `[component @ 0x…]` and after it up to the `:` that ends it (a name
/// with spaces, `My Song.mp4: …`), or to the line's end; then a quoted
/// span (`'…'`, `"…"`, `` `…` ``, `‘…’`, `“…”`) and a word with a
/// character beyond ASCII's printable ones (a name in another script, a
/// control or direction character) are left out. At most
/// [`DECODER_LINE`] characters.
pub fn decoder_line(text: &str) -> Said<'static> {
    let words: Vec<&str> = text.split_whitespace().collect();
    // FFmpeg's `[component @ 0x…]`, kept as it is.
    let prefix = if words.first().is_some_and(|w| w.starts_with('[')) {
        words.iter().position(|w| w.ends_with(']')).map_or(0, |i| i + 1)
    } else {
        0
    };
    let mut out: Vec<&str> = Vec::new();
    let mut left_out = false;
    for w in &words[..prefix] {
        if decoder_word(w) {
            out.push(w);
        } else {
            left_out = true;
        }
    }
    // A path or a file's name, and every word it may be a part of.
    let rest = &words[prefix..];
    let from = match rest.iter().rposition(|w| path_word(w) || file_name(w)) {
        Some(last) => {
            left_out = true;
            rest[last..].iter().position(|w| w.ends_with(':')).map_or(rest.len(), |c| last + c + 1)
        }
        None => 0,
    };
    let mut quote: Option<char> = None;
    for word in &rest[from..] {
        // Inside a quoted span: everything to its closing quote.
        if let Some(q) = quote {
            left_out = true;
            if closes(word, q) {
                quote = None;
            }
            continue;
        }
        let opens = word.chars().next().and_then(|c| match c {
            '\'' | '"' | '`' => Some(c),
            '‘' => Some('’'),
            '“' => Some('”'),
            _ => None,
        });
        if let Some(q) = opens {
            left_out = true;
            let rest = &word[word.chars().next().map_or(0, char::len_utf8)..];
            if !closes(rest, q) {
                quote = Some(q);
            }
            continue;
        }
        if decoder_word(word) {
            if std::mem::take(&mut left_out) {
                out.push("…");
            }
            out.push(word);
        } else {
            left_out = true;
        }
    }
    if left_out {
        out.push("…");
    }
    let mut line = out.join(" ");
    if line.chars().count() > DECODER_LINE {
        line = line.chars().take(DECODER_LINE).collect::<String>() + "…";
    }
    Said::decided(line)
}

/// The most characters of a decoder's line a record keeps
/// ([`decoder_line`]).
pub const DECODER_LINE: usize = 200;

/// Whether `word` ends a quoted span opened by `q` (its punctuation after
/// the quote aside).
fn closes(word: &str, q: char) -> bool {
    word.trim_end_matches([':', ',', '.', ')', ']', ';']).ends_with(q)
}

/// Whether `word` of a decoder's line is FFmpeg's to keep: printable
/// ASCII without a quote or a path's separator.
fn decoder_word(word: &str) -> bool {
    word.chars()
        .all(|c| c.is_ascii_graphic() && !matches!(c, '/' | '\\' | '\'' | '"' | '`'))
}

/// Whether `word` holds a path's separator.
fn path_word(word: &str) -> bool {
    word.contains(['/', '\\'])
}

/// Whether `word` reads as a file's name: letters, then a dot and two to
/// five letters or digits (punctuation around it aside).
fn file_name(word: &str) -> bool {
    let w = word.trim_matches(|c: char| !c.is_ascii_alphanumeric());
    let Some((stem, ext)) = w.rsplit_once('.') else {
        return false;
    };
    (2..=5).contains(&ext.len())
        && ext.chars().all(|c| c.is_ascii_alphanumeric())
        && ext.chars().any(|c| c.is_ascii_alphabetic())
        && stem.chars().any(|c| c.is_ascii_alphabetic())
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

    /// Round LG3 (code review 4): a `)` in a string value's text ends
    /// nothing early.
    #[test]
    fn a_js_values_string_with_a_parenthesis_is_cut_whole() {
        let said = js_error(r#"reading: JsValue("01) Someone's Song.ogg is gone")"#);
        assert_eq!(said, "reading: JsValue(…)");
        let said = js_error("reading: JsValue(Error: 01) Someone's Song.ogg is gone)");
        assert_eq!(said, "reading: JsValue(Error)");
    }

    /// Round LG3 (code review 4): the web's upload puts a song's failure
    /// in a share's error, under its title and its file.
    #[test]
    fn a_shares_failure_names_no_file_nor_folder() {
        use ddi_library::share::ShareError;
        let e = ShareError::of(
            "Someone's Title",
            ShareError::of(
                "Song.ogg",
                ShareError::failed("reading")("Song.ogg is no longer in the folder “Someone's Pack”"),
            ),
        );
        assert_eq!(share_error(&e), "reading: failed");
        let e = ShareError::failed("uploading")("NetworkError: https://x.test/Someone");
        assert_eq!(share_error(&e), "uploading: NetworkError");
        let e = ShareError::Answer("invalid type: string \"Someone\", expected u64".into());
        assert!(!share_error(&e).as_str().contains("Someone"));
    }

    /// Round LG3 (code review 4): the shells' own words name a file or a
    /// key before what the system said; the context kept only where it
    /// names none.
    #[test]
    fn an_other_failure_keeps_its_context_and_the_errors_name() {
        let said = |t: &str| load_failure(&LoadFailure::Other(t.into()));
        assert_eq!(said("reading songs: InvalidStateError: the connection closed"), "reading songs: InvalidStateError");
        assert_eq!(said("reading u-1/Songs/Someone/x.ogg: InvalidStateError: …"), "failed: InvalidStateError");
        assert_eq!(said("idb: JsValue(QuotaExceededError: …)"), "idb: JsValue(QuotaExceededError)");
        assert_eq!(said("stored song `Someone`: EOF while parsing"), "failed");
        assert_eq!(said("the song could not be read"), "failed");
        assert_eq!(said("Someone Song is gone"), "failed");
        assert_eq!(said("no song shared:AbCdEf:0"), "failed");
        // An I/O error's own words (desktop's history, its store's), never
        // the file before them (round LG3, the cleanup review).
        assert_eq!(said("No such file or directory (os error 2)"), "failed: No such file or directory (os error 2)");
        assert_eq!(
            said("/Users/someone/x.jsonl: Permission denied (os error 13)"),
            "failed: Permission denied (os error 13)"
        );
        assert_eq!(said("appending: Someone's: Song (os error 2)"), "appending");
        assert_eq!(said("Someone/x (os error 2)"), "failed");
    }

    /// Round LW: an I/O error by the system's words and number, or by its
    /// kind; never the words a program wrapped in it (a path, a person's
    /// name, the redaction's places, direction and control characters).
    #[test]
    fn an_io_error_by_the_systems_words_or_its_kind() {
        use std::io::{Error, ErrorKind};
        let os = Error::from_raw_os_error(13);
        let said = io(&os);
        assert!(said.as_str().ends_with("(os error 13)"), "{said}");
        assert_eq!(said, os.to_string());
        for hostile in [
            "/Users/jan/Library/Caches/x.json: denied",
            "cache:logs/x ~/Music/Jan's Pack",
            "Jan\u{202e}txt.exe\n\u{1b}[2J",
        ] {
            assert_eq!(io(&Error::other(hostile)), "other error");
            assert_eq!(io(&Error::new(ErrorKind::NotFound, hostile)), "entity not found");
        }
    }

    /// Round VF: the video decoder's lines keep FFmpeg's words, never a
    /// path, a file's name, a quoted name, a name in another script nor a
    /// control or direction character.
    #[test]
    fn a_decoder_line_keeps_ffmpegs_words_alone() {
        for (line, said) in [
            (
                "[h264 @ 0x600001234] error while decoding MB 12 4, bytestream -5",
                "[h264 @ 0x600001234] error while decoding MB 12 4, bytestream -5",
            ),
            (
                "[mov,mp4,m4a,3gp,3g2,mj2 @ 0x7f8] moov atom not found",
                "[mov,mp4,m4a,3gp,3g2,mj2 @ 0x7f8] moov atom not found",
            ),
            (
                "/Users/jan/Music/Simfiles/Jan's Pack/song.mp4: Invalid data found when processing input",
                "… Invalid data found when processing input",
            ),
            ("C:\\Users\\jan\\x.avi: Invalid data", "… Invalid data"),
            ("Jan's Song.webm: No such file", "… No such file"),
            ("[mov @ 0x7f8] My Great Song.mp4: moov atom not found", "[mov @ 0x7f8] … moov atom not found"),
            ("Unknown encoder 'Jan Smith special' found", "Unknown encoder … found"),
            ("title ‘Someone’s mix’: skipped", "title … skipped"),
            ("Stream \"My Song (final)\" has no video", "Stream … has no video"),
            ("名前 のタイトル broken", "… broken"),
            ("Jan\u{202e}txt.exe\u{1b}[2J missing", "… missing"),
            ("song.mp4 truncated", "…"),
            ("/Users/x/My Great Song/a.mp4 is gone", "…"),
            ("frame 1.5 seconds late", "frame 1.5 seconds late"),
        ] {
            assert_eq!(decoder_line(line), *said, "{line}");
        }
        let long = "x ".repeat(400);
        assert_eq!(decoder_line(&long).as_str().chars().count(), DECODER_LINE + 1);
        for (line, said) in [("cache:logs/x ~/Music/Jan's Pack", "…"), ("frame \u{2066}Jan\u{2069} late", "frame … late")] {
            let s = decoder_line(line);
            assert_eq!(s, *said);
            assert!(!s.as_str().chars().any(ddi_log::record::hidden));
        }
    }

    /// Round LW: a JSON reader's error by its kind and place, never what
    /// it quoted of what it read.
    #[test]
    fn a_json_error_by_its_kind_and_place() {
        let e = serde_json::from_str::<serde_json::Value>("{\"jan\": /Users/jan}").unwrap_err();
        assert_eq!(json(&e), "not JSON at line 1 column 9");
        let e = serde_json::from_str::<u32>("\"Jan\u{202e}'s /Users/jan\"").unwrap_err();
        let said = json(&e);
        assert!(said.as_str().starts_with("JSON of another shape at line 1"), "{said}");
        assert!(!said.as_str().contains("jan") && !said.as_str().contains("Jan"), "{said}");
        let e = serde_json::from_str::<serde_json::Value>("[1, 2").unwrap_err();
        assert!(json(&e).as_str().starts_with("JSON cut short"), "{}", json(&e));
    }

    /// Round QL: an announcer's line by the game's own name for it, never
    /// a pack's own folder, a sound's file, a person's words, a path or a
    /// control or direction character.
    #[test]
    fn a_line_by_the_games_own_name() {
        for (folder, said) in [
            ("gameplay ready", "gameplay ready"),
            ("Gameplay Ready", "gameplay ready"),
            ("gameplay combo 100", "gameplay 100 combo"),
            ("select music comment new", "select music comment new"),
            ("evaluation full combo w1", "evaluation full combo w1"),
            ("battle attack incoming", "battle attack incoming"),
            ("select music intro/a.wav", "select music intro"),
            ("select music intro/Jan's take.ogg", "select music intro"),
            ("Jan's lines", "another line"),
            ("/Users/jan/Music/Announcers/Voice/gameplay ready", "another line"),
            ("cache:logs/x ~/Music/Jan's Pack", "another line"),
            ("gameplay ready\u{202e}\n\u{1b}[2J", "another line"),
            ("", "another line"),
        ] {
            let s = line(folder);
            assert_eq!(s, said, "{folder:?}");
            assert!(!s.as_str().chars().any(ddi_log::record::hidden), "{folder:?}");
        }
        assert_eq!(
            lines(["gameplay ready", "Jan", "evaluation cheer"]),
            "gameplay ready,another line,evaluation cheer"
        );
        assert_eq!(lines([]), "none");
    }

    /// Round LW: a file by its kind alone, as `ddi_noteskin::said::file`.
    #[test]
    fn a_file_by_its_kind_alone() {
        assert_eq!(file("/Users/jan/Music/Jan's Pack/bn.PNG"), "a .png file");
        assert_eq!(file("cache:rooms/~\u{202e}x"), "a file");
    }

    /// Round LG3: a song's id as a record writes it ([`ddi_ui::said::Song`]).
    #[test]
    fn a_songs_id_is_written_without_its_share() {
        let shown = |id: &str| ddi_ui::said::song(id).to_string();
        assert_eq!(shown("shared:AbCdEf12:3"), "shared:3");
        assert_eq!(shown("shared:not an id:3"), "shared");
        assert_eq!(shown("beatucada"), "beatucada");
        assert_eq!(shown("u-0123456789abcdef"), "u-0123456789abcdef");
        assert_eq!(shown("src:0123456789abcdef:2"), "src:0123456789abcdef:2");
        assert_eq!(ddi_ui::said::song("shared:AbCdEf12:3").id(), "shared:AbCdEf12:3");
        // A song a plugin keeps, its id the plugin's words (code review 5,
        // plugins L2): by a hash; the game's own shapes as they are.
        let danoni = format!("u-{}", "0123456789abcdef".repeat(4));
        ddi_ui::said::kept_ids([
            "a-persons-private-mix",
            "u-0123456789abcdef",
            danoni.as_str(),
        ]);
        assert_eq!(
            shown("a-persons-private-mix"),
            format!(
                "kept:{:016x}",
                ddi_library::pack::fnv1a64(b"a-persons-private-mix")
            )
        );
        assert_eq!(shown("u-0123456789abcdef"), "u-0123456789abcdef");
        assert_eq!(shown(&danoni), danoni);
        assert_eq!(
            ddi_ui::said::song("a-persons-private-mix").id(),
            "a-persons-private-mix"
        );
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
        assert!(!load_failure(&folder).as_str().contains("Jan"));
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
        assert!(!refusal(&song).as_str().contains("Someone"));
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
