//! The announcer log (plan `announcer-revamp`, section 2.22; round S2c),
//! kept with a play so that its replay says the same lines: its form is
//! the director core's (`ddi_voice_director::log`, round S2d, so that a
//! developer's tool reads it with nothing of the game's), made here as
//! the play goes ([`super::kept::Recorder`]) and said again by its replay.

pub use ddi_voice_director::log::{
    AnnouncerLog, LOG_VERSION, LogAnnouncer, LogCut, LogLine, LogMoment, LogTake, MAX_PACKED,
    MAX_STRING, TakeId, to_us,
};

#[cfg(test)]
mod tests {
    use ddi_library::path::RelPath;
    use ddi_voice_director::log::{base64_decode, base64_encode, within};

    /// A class's and a sense's words are their serialized names (the
    /// rules', the trace's and the log's form, cleanup 7).
    #[test]
    fn class_and_sense_words_are_their_serialized_names() {
        use ddi_voice_director::{Class, Sense};
        for c in Class::ALL {
            assert_eq!(
                serde_json::to_string(&c).unwrap(),
                format!("\"{}\"", c.word())
            );
        }
        for s in Sense::ALL {
            assert_eq!(
                serde_json::to_string(&s).unwrap(),
                format!("\"{}\"", s.word())
            );
        }
    }

    /// The core's copies of the game's helpers say what the game's say:
    /// a take's hash, base64 and a path that stays in its pack.
    #[test]
    fn the_core_reads_and_hashes_as_the_game_does() {
        for bytes in [
            &b""[..],
            b"a",
            b"take 1",
            &[0xff; 70],
            &(0..=255).collect::<Vec<u8>>(),
        ] {
            assert_eq!(
                super::TakeId::of("p", bytes).hash,
                ddi_chart::digest::fnv1a_128(bytes)
            );
            let text = base64_encode(bytes);
            assert_eq!(text, ddi_platform::history::base64_encode(bytes));
            assert_eq!(base64_decode(&text).as_deref(), Some(bytes));
        }
        for text in ["", "!!!", "A", "AAAA", "AB==", "Af//", "a-b"] {
            assert_eq!(
                base64_decode(text),
                ddi_platform::history::base64_decode(text).ok(),
                "{text}"
            );
        }
        for path in [
            "a.mp3",
            "en/gameplay ready/1.ogg",
            "ja/gameplay ready/a..b (1).mp3",
            "../a.mp3",
            "a/../../b.mp3",
            "a/../b.mp3",
            "/etc/a.mp3",
            "a//b.mp3",
            "./a.mp3",
            "a/./b",
            "a/",
            ".",
            "..",
            "",
            "a\\b.mp3",
            "C:/a.mp3",
        ] {
            let game = RelPath::new(path)
                .normalize()
                .is_some_and(|p| !p.as_str().is_empty() && p.as_str() == path);
            assert_eq!(within(path), game, "{path}");
        }
    }
}
