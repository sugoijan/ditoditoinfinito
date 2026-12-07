//! A record as the writers get it: owned, so the ring, the file's thread
//! and the tests' capture keep it as a value.

use std::borrow::Cow;
use std::fmt::{self, Write as _};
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
                // Quoted where a reader would not see where it ends.
                if v.is_empty() || v.contains([' ', '=', '"']) {
                    write!(f, "{v:?}")
                } else {
                    f.write_str(v)
                }
            }
        }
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
    /// The thread it was made on, where it has a name and is not `main`.
    pub thread: Option<String>,
}

impl Record {
    /// Field `name`'s value.
    pub fn field(&self, name: &str) -> Option<&Value> {
        self.fields.iter().find(|(n, _)| *n == name).map(|(_, v)| v)
    }

    /// The line a person reads (stderr, the file, the ring's copy):
    ///
    /// ```text
    ///    12.345 WARN  ddi::skin play>load: Lua stopped skin=Infinito why="out of fuel" (ddi-skins)
    ///     0.412 INFO  ddi::start: window made took=38.2ms
    /// ```
    pub fn line(&self) -> String {
        let mut s = String::with_capacity(64 + self.message.len());
        let _ = write!(
            s,
            "{:>9.3} {:<5} {}",
            self.time.as_secs_f64(),
            self.level.label(),
            self.target
        );
        if !self.spans.is_empty() {
            s.push(' ');
            s.push_str(&self.spans.join(">"));
        }
        s.push_str(": ");
        s.push_str(&self.message);
        for (k, v) in &self.fields {
            let _ = write!(s, " {k}={v}");
        }
        if let Kind::Span { took } = self.kind {
            let _ = write!(s, " took={:.1}ms", took.as_secs_f64() * 1000.0);
        }
        if let Some(t) = &self.thread {
            let _ = write!(s, " ({t})");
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
            + self.thread.as_ref().map_or(0, String::len)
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
}
