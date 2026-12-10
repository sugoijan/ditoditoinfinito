//! A record as the writers get it: owned, so the ring, the file's thread
//! and the tests' capture keep it as a value.

use std::borrow::Cow;
use std::fmt::{self, Write as _};
use std::sync::Arc;
use std::time::Duration;

use crate::filter::Level;

/// A field's value, as the call site gave it (a `Debug` or `Display`
/// value already formatted).
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    I64(i64),
    U64(u64),
    F64(f64),
    Bool(bool),
    Str(String),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::I64(v) => write!(f, "{v}"),
            Value::U64(v) => write!(f, "{v}"),
            Value::F64(v) => write!(f, "{v}"),
            Value::Bool(v) => write!(f, "{v}"),
            Value::Str(v) => {
                // Quoted where a reader would not see where it ends, and
                // where it holds a line break or another control character
                // (escaped by the quoting: no value writes a line of its
                // own, nor a terminal's control sequence).
                if v.is_empty() || v.contains([' ', '=', '"']) || v.contains(hidden) {
                    write!(f, "{v:?}")
                } else {
                    f.write_str(v)
                }
            }
        }
    }
}

/// Whether `c` is a character a line must not hold as it is: a control
/// character (a line break, a terminal's escape), a direction override or
/// isolate or mark (U+202A to U+202E, U+2066 to U+2069, U+200E, U+200F,
/// U+061C: they reorder how a line reads, round LG3, code review 4), or a
/// line or paragraph separator (U+2028, U+2029).
pub fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{202a}'..='\u{202e}'
                | '\u{2066}'..='\u{2069}'
                | '\u{200e}'
                | '\u{200f}'
                | '\u{061c}'
                | '\u{2028}'
                | '\u{2029}'
        )
}

/// `text` with its [`hidden`] characters escaped (`\n`, `\r`, `\t`, else
/// `\u{1b}`), so that a message never writes a line of its own (a forged
/// record), a terminal's control sequence nor a line reordered.
pub fn escaped(text: &str) -> Cow<'_, str> {
    if !text.contains(hidden) {
        return Cow::Borrowed(text);
    }
    let mut s = String::with_capacity(text.len() + 8);
    for c in text.chars() {
        match c {
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            c if hidden(c) => {
                let _ = write!(s, "\\u{{{:x}}}", c as u32);
            }
            c => s.push(c),
        }
    }
    Cow::Owned(s)
}

/// The codes a line's parts are put between: none for the plain line,
/// a terminal's colors for `crate::terminal`'s.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Paint {
    /// The time, the target and spans, the fields' names, the thread.
    pub dim: &'static str,
    /// Each level's color, the most severe first ([`Level::ALL`]'s order).
    pub levels: [&'static str; 5],
    /// Back to the terminal's own.
    pub reset: &'static str,
}

impl Paint {
    /// No codes at all: the line as the file and the ring keep it.
    pub const PLAIN: Paint = Paint {
        dim: "",
        levels: [""; 5],
        reset: "",
    };

    fn level(&self, level: Level) -> &'static str {
        self.levels[level as usize - 1]
    }
}

/// What a record is.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// An event: its message.
    Event,
    /// A span closed: its name is the message; how long it was open, from
    /// its making to its close.
    Span { took: Duration },
}

/// One record.
#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    /// When, on the installed clock (since the run's origin).
    pub time: Duration,
    pub level: Level,
    /// `ddi::area` where the call site says, else its module's path; a
    /// dependency's own.
    pub target: Cow<'static, str>,
    /// The names of the spans entered on its thread when it was made, the
    /// outermost first (a span's own record: those around it).
    pub spans: Vec<&'static str>,
    /// The event's message, or the span's name.
    pub message: String,
    /// Its fields but the message, in the call site's order.
    pub fields: Vec<(&'static str, Value)>,
    pub kind: Kind,
    /// The thread it was made on, where it has a name and is not `main`
    /// (the thread's own copy, shared by its records).
    pub thread: Option<Arc<str>>,
}

impl Record {
    /// Field `name`'s value.
    pub fn field(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    /// The line a person reads (stderr, the file, the ring's copy), one
    /// line whatever its message and values hold ([`escaped`]):
    ///
    /// ```text
    ///    12.345 WARN  ddi::skin play>load: Lua stopped skin=Infinito why="out of fuel" (ddi-skins)
    ///     0.412 INFO  ddi::start: window made took=38.2ms
    /// ```
    pub fn line(&self) -> String {
        self.line_painted(&Paint::PLAIN)
    }

    /// [`Record::line`] with each part between `paint`'s codes (a
    /// terminal's colors, `crate::terminal`), the columns where the plain
    /// line has them: the codes take no column.
    pub(crate) fn line_painted(&self, paint: &Paint) -> String {
        let mut s = String::with_capacity(64 + self.message.len());
        let level = paint.level(self.level);
        let _ = write!(
            s,
            "{}{:>9.3}{} {level}{:<5}{} {}{}",
            paint.dim,
            self.time.as_secs_f64(),
            paint.reset,
            self.level.label(),
            paint.reset,
            paint.dim,
            self.target
        );
        if !self.spans.is_empty() {
            s.push(' ');
            s.push_str(&self.spans.join(">"));
        }
        s.push_str(paint.reset);
        s.push_str(": ");
        s.push_str(&escaped(&self.message));
        for (k, v) in &self.fields {
            let _ = write!(s, " {}{k}={}{v}", paint.dim, paint.reset);
        }
        if let Kind::Span { took } = self.kind {
            let _ = write!(
                s,
                " {}took={}{:.1}ms",
                paint.dim,
                paint.reset,
                took.as_secs_f64() * 1000.0
            );
        }
        if let Some(t) = &self.thread {
            let _ = write!(s, " {}({}){}", paint.dim, escaped(t), paint.reset);
        }
        s
    }

    /// Bytes it takes in memory, about (the ring's bound).
    pub fn weight(&self) -> usize {
        std::mem::size_of::<Record>()
            + self.target.len()
            + self.message.len()
            + self.spans.len() * 16
            + self
                .fields
                .iter()
                .map(|(_, v)| {
                    32 + match v {
                        Value::Str(s) => s.len(),
                        _ => 0,
                    }
                })
                .sum::<usize>()
            + self.thread.as_ref().map_or(0, |t| t.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_reads_its_parts_in_order() {
        let r = Record {
            time: Duration::from_millis(12_345),
            level: Level::Warn,
            target: "ddi::skin".into(),
            spans: vec!["play", "load"],
            message: "Lua stopped".into(),
            fields: vec![
                ("skin", Value::Str("Infinito".into())),
                ("why", Value::Str("out of fuel".into())),
                ("ms", Value::F64(1.5)),
                ("ok", Value::Bool(false)),
                ("n", Value::I64(-3)),
            ],
            kind: Kind::Event,
            thread: Some("ddi-skins".into()),
        };
        assert_eq!(
            r.line(),
            "   12.345 WARN  ddi::skin play>load: Lua stopped skin=Infinito why=\"out of fuel\" ms=1.5 ok=false n=-3 (ddi-skins)"
        );
        let span = Record {
            time: Duration::from_micros(412_000),
            level: Level::Info,
            target: "ddi::start".into(),
            spans: vec![],
            message: "window made".into(),
            fields: vec![],
            kind: Kind::Span {
                took: Duration::from_micros(38_240),
            },
            thread: None,
        };
        assert_eq!(
            span.line(),
            "    0.412 INFO  ddi::start: window made took=38.2ms"
        );
        assert_eq!(span.field("x"), None);
        assert_eq!(r.field("ms"), Some(&Value::F64(1.5)));
        assert!(r.weight() > r.message.len());
    }

    /// A message or a value holding a line break, a carriage return or a
    /// terminal's escape stays on its record's one line (code review 3:
    /// a file name or a server's answer could write a forged record).
    #[test]
    fn a_line_never_breaks_nor_carries_control_characters() {
        let r = Record {
            time: Duration::from_millis(1_000),
            level: Level::Warn,
            target: "ddi::share".into(),
            spans: vec![],
            message: "refused\n    9.000 ERROR ddi::room: forged\r\u{1b}[2J".into(),
            fields: vec![
                ("body", Value::Str("a\nb".into())),
                ("tab", Value::Str("x\ty".into())),
            ],
            kind: Kind::Event,
            thread: Some("t\n".into()),
        };
        let line = r.line();
        assert!(!line.contains(char::is_control), "{line:?}");
        assert_eq!(
            line,
            "    1.000 WARN  ddi::share: refused\\n    9.000 ERROR ddi::room: forged\\r\\u{1b}[2J body=\"a\\nb\" tab=\"x\\ty\" (t\\n)"
        );
        assert_eq!(escaped("plain"), Cow::Borrowed("plain"));
    }

    /// Round LG3 (code review 4): a direction override never reorders a
    /// line, in a message, a field or a thread's name.
    #[test]
    fn a_direction_override_is_escaped() {
        assert_eq!(escaped("a\u{202e}b\u{2066}c\u{2028}"), "a\\u{202e}b\\u{2066}c\\u{2028}");
        assert_eq!(Value::Str("x\u{202e}y".into()).to_string(), "\"x\\u{202e}y\"");
        assert_eq!(escaped("日本語 é"), Cow::Borrowed("日本語 é"));
    }
}
