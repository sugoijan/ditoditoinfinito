//! `cargo run -p xtask -- announcer log <file>` (round S2d, plan
//! `announcer-revamp`, section 2.22): each kept play's announcer log,
//! printed readably for a developer. The file is a plays export (one
//! play a line, `PlayEntry::to_json`) or one play's record (desktop's
//! `<id>.json`); nothing else is read: never the game's folders, never
//! the pack the takes came from.
//!
//! For each play: its song, chart and when it was played; the announcer,
//! the director's rules and the log's version; then by song time every
//! line said (its folder, its take, when it started, when its voice ends
//! (version 2) and where it was cut, and the silence before it), every
//! moment the director saw that no line was said for, and the takes
//! drawn for the results' lines (version 2). Text from the file is
//! printed with its control characters escaped.

use std::fmt::Write as _;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use anyhow::{Context, Result, bail};
use ddi_voice_director::log::{AnnouncerLog, LogLine};
use serde_json::Value;

/// The largest file read: an export of every play a person kept is a few
/// hundred megabytes at most.
const MAX_FILE: u64 = 1 << 30;

/// The longest line of an export read (a play's entry: its input log is
/// most of it).
const MAX_LINE: usize = 64 << 20;

/// Prints the announcer log of each play in `file`.
pub fn print(file: &Path) -> Result<()> {
    print!("{}", render(file)?);
    Ok(())
}

/// The announcer log of each play in `file`, as printed.
fn render(file: &Path) -> Result<String> {
    let size = std::fs::metadata(file)
        .with_context(|| format!("{}", file.display()))?
        .len();
    if size > MAX_FILE {
        bail!("{}: {size} bytes, more than a plays export", file.display());
    }
    let f = std::fs::File::open(file).with_context(|| format!("{}", file.display()))?;
    let mut out = String::new();
    let mut plays = 0usize;
    // One record (desktop's file): a single JSON object over any number
    // of lines. An export: one object a line.
    if size <= MAX_LINE as u64 {
        let mut whole = Vec::new();
        f.take(MAX_FILE).read_to_end(&mut whole)?;
        if let Ok(v) = serde_json::from_slice::<Value>(&whole) {
            if v.get("record").is_some() {
                play(&mut out, None, &v);
            } else {
                play(&mut out, Some(&v), &Value::Null);
            }
            return Ok(out);
        }
        for (i, line) in whole.split(|&b| b == b'\n').enumerate() {
            plays += entry(&mut out, i + 1, line);
        }
    } else {
        let mut r = BufReader::new(f.take(MAX_FILE));
        let mut line = Vec::new();
        let mut n = 0;
        loop {
            line.clear();
            let read = r
                .by_ref()
                .take(MAX_LINE as u64 + 1)
                .read_until(b'\n', &mut line)?;
            if read == 0 {
                break;
            }
            n += 1;
            if line.len() > MAX_LINE && !line.ends_with(b"\n") {
                let _ = writeln!(out, "line {n}: longer than {MAX_LINE} bytes, not read\n");
                // The rest of that line.
                let mut rest = Vec::new();
                r.read_until(b'\n', &mut rest)?;
                continue;
            }
            plays += entry(&mut out, n, &line);
        }
    }
    if plays == 0 {
        let _ = writeln!(out, "no play in {}", clean(&file.display().to_string()));
    }
    Ok(out)
}

/// Line `n` of an export: a play's entry printed (1), or a note that it
/// is not one (0).
fn entry(out: &mut String, n: usize, line: &[u8]) -> usize {
    if line.iter().all(u8::is_ascii_whitespace) {
        return 0;
    }
    match serde_json::from_slice::<Value>(line) {
        Ok(v) if v.get("record").is_some() => {
            play(out, None, &v);
            1
        }
        _ => {
            let _ = writeln!(out, "line {n}: not a play's entry\n");
            0
        }
    }
}

/// A play: an export's `entry` (its record inside, as JSON or as its
/// text), else its `record` alone.
fn play(out: &mut String, record: Option<&Value>, entry: &Value) {
    let parsed;
    let record = match record {
        Some(r) => r,
        None => match entry.get("record") {
            Some(Value::String(text)) => {
                parsed = serde_json::from_str::<Value>(text).unwrap_or(Value::Null);
                &parsed
            }
            Some(r) => r,
            None => &Value::Null,
        },
    };
    let text = |v: Option<&Value>| v.and_then(Value::as_str).map(clean);
    let id = text(entry.get("id")).unwrap_or_else(|| "(a record)".into());
    let _ = writeln!(out, "play {id}");
    let chart = record.get("chart");
    let song = text(chart.and_then(|c| c.get("song"))).unwrap_or_else(|| "?".into());
    let index = chart
        .and_then(|c| c.get("index"))
        .and_then(Value::as_u64)
        .map_or("?".into(), |i| i.to_string());
    let digest = text(chart.and_then(|c| c.get("digest"))).unwrap_or_default();
    let when = record
        .get("time")
        .and_then(Value::as_f64)
        .map_or("?".into(), utc);
    let ended = text(record.get("ended")).unwrap_or_else(|| "?".into());
    let _ = writeln!(
        out,
        "  song {song}, chart {index} ({digest}), played {when}, {ended}"
    );
    let log = match record.get("announcer") {
        None | Some(Value::Null) => {
            let _ = writeln!(
                out,
                "  no announcer log (the announcer was off, or the play was kept before the log)\n"
            );
            return;
        }
        Some(v) => v.as_str().and_then(AnnouncerLog::read),
    };
    let Some(log) = log else {
        let _ = writeln!(
            out,
            "  an announcer log that does not read (damaged, or of a later version)\n"
        );
        return;
    };
    describe(out, &log);
}

/// A log, readably.
fn describe(out: &mut String, log: &AnnouncerLog) {
    let choice = if log.announcer.choice.is_empty() {
        String::new()
    } else {
        format!(" ({})", clean(&log.announcer.choice))
    };
    let _ = writeln!(
        out,
        "  announcer {}{choice}, rules {}, log version {}, seed {:#018x}",
        clean(&log.announcer.id),
        clean(&log.rules),
        log.version,
        log.seed
    );
    let _ = writeln!(
        out,
        "  {} moments, {} lines said, {} results' takes",
        log.moments.len(),
        log.lines.len(),
        log.results.len()
    );
    // Lines by song time (as started).
    let mut lines: Vec<&LogLine> = log.lines.iter().collect();
    lines.sort_by(|a, b| a.start.total_cmp(&b.start));
    let _ = writeln!(
        out,
        "  said (song seconds; silence: from the voice before it ending)"
    );
    let _ = writeln!(
        out,
        "    {:>9} {:>9} {:>8}  {:<26} {:<34} take",
        "start", "end", "silence", "cut", "line"
    );
    // Where the voice said before ends (`None`: unknown, a version 1
    // log's).
    let mut last_end: Option<Option<f64>> = None;
    for l in &lines {
        let end = l.end.map(|e| l.cut.map_or(e, |c| e.min(c.at + c.fade)));
        let silence = match last_end {
            None => "-".to_string(),
            Some(None) => "?".to_string(),
            Some(Some(e)) => format!("{:.3}", l.start - e),
        };
        let cut = l.cut.map_or("-".to_string(), |c| {
            format!("cut {:.3} fade {:.3}", c.at, c.fade)
        });
        let _ = writeln!(
            out,
            "    {:>9.3} {:>9} {:>8}  {:<26} {:<34} {}",
            l.start,
            l.end.map_or("?".to_string(), |e| format!("{e:.3}")),
            silence,
            cut,
            clean(&l.line),
            clean(&l.take.path),
        );
        last_end = Some(match (last_end, end) {
            (Some(Some(before)), Some(e)) => Some(before.max(e)),
            (_, e) => e,
        });
    }
    // The moments no line was said for.
    let said: std::collections::BTreeSet<u32> = log.lines.iter().map(|l| l.moment).collect();
    let quiet: Vec<_> = log
        .moments
        .iter()
        .enumerate()
        .filter(|(i, _)| !said.contains(&(*i as u32)))
        .collect();
    let _ = writeln!(out, "  not said ({})", quiet.len());
    for (_, m) in quiet {
        let mut about = String::new();
        if let Some(line) = &m.line {
            let _ = write!(about, " line {}", clean(line));
        }
        if let Some(s) = m.subject {
            let _ = write!(about, " subject {s}");
        }
        if let Some(u) = m.until {
            let _ = write!(about, " until {u:.3}");
        }
        let class = m.class.map_or(String::new(), |c| {
            format!(" ({})", format!("{c:?}").to_lowercase())
        });
        let _ = writeln!(out, "    {:>9.3}  {}{class}{about}", m.at, clean(&m.kind));
    }
    if log.version >= 2 {
        let _ = writeln!(out, "  results' takes drawn ({})", log.results.len());
        for r in &log.results {
            let _ = writeln!(out, "    {:<34} {}", clean(&r.line), clean(&r.take.path));
        }
    }
    out.push('\n');
}

/// Text from the file, the characters a line must not hold escaped as
/// the game's log line escapes them (`ddi_log::record::escaped`), and the
/// zero-width ones it keeps (U+200B to U+200D, U+FEFF) escaped too, so
/// that none hides in a name: a record may come from anywhere.
fn clean(s: &str) -> String {
    let escaped = ddi_log::record::escaped(s);
    let mut out = String::with_capacity(escaped.len());
    for c in escaped.chars() {
        if matches!(c, '\u{200b}'..='\u{200d}' | '\u{feff}') {
            let _ = write!(out, "\\u{{{:x}}}", c as u32);
        } else {
            out.push(c);
        }
    }
    out
}

/// Milliseconds since 1970 as a UTC date and time.
fn utc(ms: f64) -> String {
    if !ms.is_finite() || ms.abs() > 1e15 {
        return "?".into();
    }
    let secs = (ms / 1000.0).floor() as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = ddi_library::date::civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02} UTC",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The session's version 1 fixture (an export's line), printed: its
    /// play, its sixteen lines, their ends unknown.
    #[test]
    fn a_version_1_export_prints() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../crates/session/src/play/tests/fixtures/announcer-log-v1.jsonl");
        let out = render(&file).unwrap();
        assert!(out.contains("song beatucada, chart 3"), "{out}");
        assert!(out.contains("log version 1"), "{out}");
        assert!(out.contains("16 moments, 16 lines said"), "{out}");
        assert!(out.contains("gameplay cleared/take.ogg"), "{out}");
        assert!(!out.contains("results' takes drawn"), "{out}");
    }

    /// A record of one's own making: what it names is printed escaped,
    /// a log that does not read said so.
    #[test]
    fn a_made_up_record_prints_escaped() {
        let dir = std::env::temp_dir().join(format!("ddi-xtask-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("record.json");
        let record = serde_json::json!({
            "chart": { "song": "a\u{1b}[31mred", "index": 0 },
            "time": 0.0,
            "ended": "finished",
            "announcer": "not a log",
        });
        std::fs::write(&file, record.to_string()).unwrap();
        let out = render(&file).unwrap();
        assert!(out.contains("a\\u{1b}[31mred"), "{out}");
        assert!(!out.contains('\u{1b}'), "{out}");
        assert!(out.contains("does not read"), "{out}");
        std::fs::remove_file(&file).unwrap();
        std::fs::remove_dir(&dir).unwrap();
    }

    #[test]
    fn dates_and_hidden_characters() {
        assert_eq!(utc(0.0), "1970-01-01 00:00:00 UTC");
        assert_eq!(utc(1_760_000_000_000.0), "2025-10-09 08:53:20 UTC");
        assert_eq!(utc(951_782_400_000.0), "2000-02-29 00:00:00 UTC");
        assert_eq!(clean("a\u{1b}[2Jb\n\u{202e}c"), "a\\u{1b}[2Jb\\n\\u{202e}c");
    }

    /// What the tool writes of each character a record's text may hide:
    /// as the game's log line writes it (`ddi_log::record::escaped`: a
    /// line break, a return and a tab by their short names, the other
    /// controls, the direction marks and the line and paragraph
    /// separators by their numbers), and the zero-width characters the
    /// log line keeps by their numbers too; the rest as it is.
    #[test]
    fn hidden_characters_are_written_as_the_log_writes_them() {
        let cases = [
            ('\n', "\\n"),
            ('\r', "\\r"),
            ('\t', "\\t"),
            ('\u{0}', "\\u{0}"),
            ('\u{1b}', "\\u{1b}"),
            ('\u{7f}', "\\u{7f}"),
            ('\u{85}', "\\u{85}"),
            ('\u{61c}', "\\u{61c}"),
            ('\u{200b}', "\\u{200b}"),
            ('\u{200c}', "\\u{200c}"),
            ('\u{200d}', "\\u{200d}"),
            ('\u{200e}', "\\u{200e}"),
            ('\u{200f}', "\\u{200f}"),
            ('\u{2028}', "\\u{2028}"),
            ('\u{2029}', "\\u{2029}"),
            ('\u{202a}', "\\u{202a}"),
            ('\u{202e}', "\\u{202e}"),
            ('\u{2066}', "\\u{2066}"),
            ('\u{2069}', "\\u{2069}"),
            ('\u{feff}', "\\u{feff}"),
            ('\\', "\\"),
            ('é', "é"),
            ('声', "声"),
        ];
        for (c, written) in cases {
            assert_eq!(clean(&format!("a{c}b")), format!("a{written}b"), "{c:?}");
        }
    }
}
