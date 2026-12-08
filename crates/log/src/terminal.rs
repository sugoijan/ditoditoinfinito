//! stderr's lines in a terminal's colors (desktop; the maintainer's wish
//! of 2026-12-08, `docs/plans/logging.md`, "The terminal's colors"): the
//! time dim, the level in its color (error red, warn yellow, info green,
//! debug blue, trace dim), the target and the spans dim, the message
//! plain, each field's name dim and its value plain, the thread dim; the
//! columns where the plain line has them. Plain, byte for byte, wherever
//! [`colors_wanted`] says no: stderr not a terminal (a pipe or a file,
//! which tests and tools read), `NO_COLOR` set and not empty, or
//! `TERM=dumb`. The ring and the file are always plain.
//!
//! The codes are SGR's own (no crate: std's `IsTerminal` decides whether
//! stderr is a terminal, and desktop turns a Windows console's escape
//! codes on itself, `ddi_desktop::logging`); nothing here reads the
//! environment, so the tests give it.

use crate::record::{Paint, Record};

/// Whether stderr's lines are colored: stderr is a terminal (`terminal`:
/// `std::io::IsTerminal`, and on Windows a console that takes escape
/// codes), `NO_COLOR` is not set or empty (<https://no-color.org>), and
/// `TERM` is not `dumb`.
pub fn colors_wanted(terminal: bool, no_color: Option<&str>, term: Option<&str>) -> bool {
    terminal && no_color.is_none_or(str::is_empty) && term != Some("dumb")
}

/// The terminal's codes ([`colored_line`]).
const COLORS: Paint = Paint {
    dim: "\u{1b}[2m",
    levels: [
        "\u{1b}[31m",
        "\u{1b}[33m",
        "\u{1b}[32m",
        "\u{1b}[34m",
        "\u{1b}[2m",
    ],
    reset: "\u{1b}[0m",
};

/// `record`'s line ([`Record::line`]) in the terminal's colors. Only the
/// codes are added: what the record holds is escaped as in the plain line
/// (`record::escaped`), so no message or value writes a code of its own.
pub fn colored_line(record: &Record) -> String {
    record.line_painted(&COLORS)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{Kind, Level, Value};

    fn record() -> Record {
        Record {
            time: Duration::from_millis(12_345),
            level: Level::Warn,
            target: "ddi::skin".into(),
            spans: vec!["play", "load"],
            message: "Lua stopped".into(),
            fields: vec![
                ("skin", Value::Str("Infinito".into())),
                ("n", Value::I64(3)),
            ],
            kind: Kind::Event,
            thread: Some("ddi-skins".into()),
        }
    }

    /// The colored line: each part between its codes, nothing else
    /// changed; without the codes it is the plain line.
    #[test]
    fn a_colored_line_paints_its_parts_and_keeps_the_plain_one_s_columns() {
        let r = record();
        let colored = colored_line(&r);
        assert_eq!(
            colored,
            "\u{1b}[2m   12.345\u{1b}[0m \u{1b}[33mWARN \u{1b}[0m \u{1b}[2mddi::skin play>load\u{1b}[0m: Lua stopped \u{1b}[2mskin=\u{1b}[0mInfinito \u{1b}[2mn=\u{1b}[0m3 \u{1b}[2m(ddi-skins)\u{1b}[0m"
        );
        let stripped = colored
            .replace("\u{1b}[2m", "")
            .replace("\u{1b}[33m", "")
            .replace("\u{1b}[0m", "");
        assert_eq!(stripped, r.line(), "the plain line, codes taken out");
        assert_eq!(
            r.line(),
            "   12.345 WARN  ddi::skin play>load: Lua stopped skin=Infinito n=3 (ddi-skins)"
        );
    }

    /// Each level its color; a span's length dim as a field's name.
    #[test]
    fn each_level_its_color() {
        for (level, code) in [
            (Level::Error, "\u{1b}[31m"),
            (Level::Warn, "\u{1b}[33m"),
            (Level::Info, "\u{1b}[32m"),
            (Level::Debug, "\u{1b}[34m"),
            (Level::Trace, "\u{1b}[2m"),
        ] {
            let line = colored_line(&Record { level, ..record() });
            assert!(
                line.contains(&format!("{code}{:<5}\u{1b}[0m", level.label())),
                "{line:?}"
            );
        }
        let span = Record {
            kind: Kind::Span {
                took: Duration::from_micros(38_240),
            },
            fields: vec![],
            spans: vec![],
            thread: None,
            ..record()
        };
        assert!(
            colored_line(&span).ends_with(": Lua stopped \u{1b}[2mtook=\u{1b}[0m38.2ms"),
            "{:?}",
            colored_line(&span)
        );
    }

    /// A message's own escape stays escaped in the colored line too.
    #[test]
    fn a_message_writes_no_code_of_its_own() {
        let line = colored_line(&Record {
            message: "x\u{1b}[2Jy".into(),
            ..record()
        });
        assert!(line.contains(": x\\u{1b}[2Jy "), "{line:?}");
    }

    /// stderr's writer colors its lines only where it is told to: the
    /// plain line otherwise, byte for byte.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn stderr_writes_the_plain_line_unless_told_to_color() {
        let r = record();
        assert_eq!(crate::Stderr::new().line(&r), r.line());
        assert_eq!(crate::Stderr::new().colored(false).line(&r), r.line());
        assert_eq!(
            crate::Stderr::new().colored(true).line(&r),
            colored_line(&r)
        );
        assert_ne!(colored_line(&r), r.line());
    }

    /// Colors only on a terminal, without `NO_COLOR` (an empty one is
    /// none) and not on `TERM=dumb`.
    #[test]
    fn colors_where_the_terminal_and_its_reader_want_them() {
        assert!(colors_wanted(true, None, None));
        assert!(colors_wanted(true, Some(""), Some("xterm-256color")));
        assert!(!colors_wanted(false, None, None), "a pipe or a file");
        assert!(!colors_wanted(true, Some("1"), None), "NO_COLOR");
        assert!(!colors_wanted(true, None, Some("dumb")), "TERM=dumb");
    }
}
