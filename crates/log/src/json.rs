//! A record as one JSON object on one line (round LG3,
//! `docs/plans/logging.md`, "The file as JSON lines"): desktop's log
//! file's second form, for a program to read. Written here by hand, as
//! the plain line is (no serializer in the logging's path; the game's
//! `serde_json` is in both shells' trees, never this crate's): `time`
//! (seconds since the run's start), `level`, `target`, `spans` (where
//! any), `message`, `fields` (an object, its values numbers, booleans or
//! strings), `took_ms` (a span's) and `thread` (where named). Every
//! string escaped as JSON says, and each character a line must not hold
//! as it is ([`crate::record::hidden`]: control characters, direction
//! overrides, line separators) as `\uXXXX`, so a line is one line and
//! reads in its order.

use std::fmt::Write as _;

use crate::filter::Level;
use crate::record::{Kind, Record, Value, hidden};

/// `r` as one JSON object, without a line break.
pub fn line(r: &Record) -> String {
    let mut s = String::with_capacity(96 + r.message.len() + r.target.len());
    let _ = write!(
        s,
        "{{\"time\":{:.6},\"level\":\"{}\",\"target\":",
        r.time.as_secs_f64(),
        name(r.level)
    );
    string(&mut s, &r.target);
    if !r.spans.is_empty() {
        s.push_str(",\"spans\":[");
        for (i, span) in r.spans.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            string(&mut s, span);
        }
        s.push(']');
    }
    s.push_str(",\"message\":");
    string(&mut s, &r.message);
    s.push_str(",\"fields\":{");
    for (i, (k, v)) in r.fields.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        string(&mut s, k);
        s.push(':');
        value(&mut s, v);
    }
    s.push('}');
    if let Kind::Span { took } = r.kind {
        let _ = write!(s, ",\"took_ms\":{:.3}", took.as_secs_f64() * 1000.0);
    }
    if let Some(t) = &r.thread {
        s.push_str(",\"thread\":");
        string(&mut s, t);
    }
    s.push('}');
    s
}

/// A file's first line in this form: `{"header":"…"}`.
pub fn header(text: &str) -> String {
    let mut s = String::from("{\"header\":");
    string(&mut s, text);
    s.push('}');
    s
}

/// The file writer's own line in this form: `{"note":"…"}` (a part
/// going on from the one before, records left out).
pub fn note(text: &str) -> String {
    let mut s = String::from("{\"note\":");
    string(&mut s, text);
    s.push('}');
    s
}

/// A level as a word in lower case.
fn name(l: Level) -> &'static str {
    match l {
        Level::Error => "error",
        Level::Warn => "warn",
        Level::Info => "info",
        Level::Debug => "debug",
        Level::Trace => "trace",
    }
}

fn value(s: &mut String, v: &Value) {
    match v {
        Value::I64(v) => {
            let _ = write!(s, "{v}");
        }
        Value::U64(v) => {
            let _ = write!(s, "{v}");
        }
        // A number where JSON has one (Rust writes no exponent), else
        // what it is in words.
        Value::F64(v) if v.is_finite() => {
            let _ = write!(s, "{v}");
        }
        Value::F64(v) => string(s, &v.to_string()),
        Value::Bool(v) => s.push_str(if *v { "true" } else { "false" }),
        Value::Str(v) => string(s, v),
    }
}

/// `text` as a JSON string.
fn string(s: &mut String, text: &str) {
    s.push('"');
    for c in text.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            // Every hidden character is in the first plane: one escape.
            c if hidden(c) => {
                let _ = write!(s, "\\u{:04x}", c as u32);
            }
            c => s.push(c),
        }
    }
    s.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    fn record(message: &str, fields: Vec<(&'static str, Value)>) -> Record {
        Record {
            time: Duration::from_millis(1_500),
            level: Level::Warn,
            target: "ddi::room".into(),
            spans: Vec::new(),
            message: message.into(),
            fields,
            kind: Kind::Event,
            thread: None,
        }
    }

    #[test]
    fn a_record_is_one_object_on_one_line() {
        let r = record(
            "said \"so\"\nand\u{202e}more",
            vec![
                ("n", Value::U64(7)),
                ("delta", Value::I64(-3)),
                ("ratio", Value::F64(0.25)),
                ("odd", Value::F64(f64::NAN)),
                ("ok", Value::Bool(true)),
                ("why", Value::Str("a\\b\u{0}c \u{1b}[2J 日本語 🎵".into())),
            ],
        );
        let line = line(&r);
        assert!(!line.contains('\n') && !line.contains(hidden), "{line}");
        assert_eq!(
            line,
            r#"{"time":1.500000,"level":"warn","target":"ddi::room","message":"said \"so\"\nand\u202emore","fields":{"n":7,"delta":-3,"ratio":0.25,"odd":"NaN","ok":true,"why":"a\\b\u0000c \u001b[2J 日本語 🎵"}}"#
        );
        let span = Record {
            spans: vec!["load", "chart"],
            kind: Kind::Span {
                took: Duration::from_micros(12_345),
            },
            thread: Some(Arc::from("ddi-log-file")),
            ..record("read", Vec::new())
        };
        assert_eq!(
            super::line(&span),
            r#"{"time":1.500000,"level":"warn","target":"ddi::room","spans":["load","chart"],"message":"read","fields":{},"took_ms":12.345,"thread":"ddi-log-file"}"#
        );
        assert_eq!(header("Dito \"1\""), r#"{"header":"Dito \"1\""}"#);
    }
}
