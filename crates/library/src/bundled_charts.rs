//! The bundled songs' charts as the game ships them (`assets/songs/`):
//! for each chart the game lists, its song's id, its index, its digest
//! ([`Song::chart_digest`]), its layout, difficulty and meter, and, for a
//! version the game generates, what it was made from.
//!
//! `cargo run -p xtask -- gen-songs` writes the list into
//! `bundled_charts.tsv` beside this file, which is compiled in: telling an
//! original bundled chart from an edited one (for rooms that take the
//! bundled songs only, or a label for a play of one) never reads the
//! installed song files, which anyone may change. An edited chart's digest
//! is not in the list, nor is a bundled chart's under another song's id,
//! and a label or meter edited in the file is not the one listed. The
//! list holds digests and labels only, no chart content.
//!
//! `crates/library/tests/bundled_charts.rs` fails when the list differs
//! from a fresh reading of the bundled songs.

use std::sync::OnceLock;

use ddi_chart::simplify::{Derivation, Kind};
use ddi_chart::{ChartDigest, Difficulty, Song};

/// The list's path from the repository's root, where `xtask gen-songs`
/// writes it.
pub const PATH: &str = "crates/library/src/bundled_charts.tsv";

/// The command that writes the list again.
pub const REGENERATE: &str = "cargo run -p xtask -- gen-songs";

/// The list as compiled in.
pub const TSV: &str = include_str!("bundled_charts.tsv");

/// The list's first line, a comment for whoever opens it.
const NOTE: &str =
    "# The bundled songs' charts: written by `cargo run -p xtask -- gen-songs`, not by hand.";

/// The columns, the line after [`NOTE`].
const HEADER: &str = "song\tindex\tdigest\tlayout\tdifficulty\tmeter\tgenerated";

/// What the `generated` column says of a chart its simfile has.
const NOT_GENERATED: &str = "-";

/// One chart of a bundled song, as the game ships it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BundledChart {
    /// The song's id: its folder's name under `assets/songs/`, as the
    /// bundled songs' manifest has it (`ManifestEntry::id`).
    pub song: &'static str,
    /// Its place in the song's charts as the library reads them
    /// (`crate::scan::parse_simfile`, generated versions appended).
    pub index: usize,
    pub digest: ChartDigest,
    /// Its layout's id (`dance-single`, `pump-double`, ...).
    pub layout: &'static str,
    pub difficulty: Difficulty,
    pub meter: u32,
    /// A version the game generates, from which of the song's charts
    /// (`Chart::derivation`); `None` for a chart its simfile has.
    pub derivation: Option<Derivation>,
}

/// Every chart of every bundled song, by song id and then index.
///
/// # Panics
/// If the compiled-in list does not read, which its test rules out.
pub fn charts() -> &'static [BundledChart] {
    static CHARTS: OnceLock<Vec<BundledChart>> = OnceLock::new();
    CHARTS.get_or_init(|| {
        parse(TSV).unwrap_or_else(|e| panic!("{PATH} does not read ({e}); run `{REGENERATE}`"))
    })
}

/// The bundled song `song`'s chart with this content, if it is one as
/// shipped (or a version the game generates from one).
pub fn find(song: &str, digest: ChartDigest) -> Option<&'static BundledChart> {
    let charts = charts();
    let from = charts.partition_point(|c| c.song < song);
    charts[from..]
        .iter()
        .take_while(|c| c.song == song)
        .find(|c| c.digest == digest)
}

/// Whether `digest` is an original chart of the bundled song `song`: one
/// of its charts as shipped, or a version the game generates from one
/// ([`BundledChart::derivation`]). An edited chart is not, nor is a
/// bundled chart under another song's id.
pub fn is_original(song: &str, digest: ChartDigest) -> bool {
    find(song, digest).is_some()
}

/// The list's text for `songs` (each song's id and the song as the library
/// reads its simfile): every chart the song has a layout for, by song id
/// and then index. An id or a layout that a line could not hold, or an id
/// given twice, is refused.
pub fn write<'a>(songs: impl IntoIterator<Item = (&'a str, &'a Song)>) -> Result<String, String> {
    let mut rows: Vec<(&str, usize, String)> = Vec::new();
    let mut ids: Vec<&str> = Vec::new();
    for (id, song) in songs {
        field("song id", id)?;
        if ids.contains(&id) {
            return Err(format!("song id `{id}` given twice"));
        }
        ids.push(id);
        for (index, chart) in song.charts.iter().enumerate() {
            if !song.has_layout(chart) {
                continue;
            }
            field("layout", &chart.layout)?;
            rows.push((
                id,
                index,
                format!(
                    "{id}\t{index}\t{}\t{}\t{}\t{}\t{}",
                    song.chart_digest(index),
                    chart.layout,
                    chart.difficulty.name(),
                    chart.meter,
                    generated(chart.derivation.as_ref()),
                ),
            ));
        }
    }
    rows.sort_by(|a, b| a.0.cmp(b.0).then(a.1.cmp(&b.1)));
    let mut text = format!("{NOTE}\n{HEADER}\n");
    for (_, _, line) in rows {
        text.push_str(&line);
        text.push('\n');
    }
    Ok(text)
}

/// The `generated` column: the kind of version and its source's index.
fn generated(derivation: Option<&Derivation>) -> String {
    derivation.map_or(NOT_GENERATED.to_string(), |d| {
        format!("{}:{}", d.kind().key(), d.source())
    })
}

/// Refuses a song id or layout that a line could not hold.
fn field(what: &str, value: &str) -> Result<(), String> {
    if value.is_empty() || value.starts_with('#') || value.contains(['\t', '\n', '\r']) {
        return Err(format!("{what} {value:?} cannot be a column of the list"));
    }
    Ok(())
}

/// The list read from `text`, as [`write`] writes it.
fn parse(text: &'static str) -> Result<Vec<BundledChart>, String> {
    let mut lines = text
        .lines()
        .enumerate()
        .filter(|(_, l)| !l.starts_with('#'));
    match lines.next() {
        Some((_, HEADER)) => {}
        _ => return Err("its columns are not the ones expected".into()),
    }
    let mut out = Vec::new();
    for (n, line) in lines {
        let n = n + 1;
        let cols: Vec<&'static str> = line.split('\t').collect();
        let [song, index, digest, layout, difficulty, meter, generated] = cols[..] else {
            return Err(format!("line {n} has {} columns", cols.len()));
        };
        let bad = |what: &str| format!("line {n}: {what}");
        out.push(BundledChart {
            song,
            index: index.parse().map_err(|_| bad("index"))?,
            digest: digest.parse().map_err(|_| bad("digest"))?,
            layout,
            difficulty: Difficulty::from_name(difficulty).ok_or_else(|| bad("difficulty"))?,
            meter: meter.parse().map_err(|_| bad("meter"))?,
            derivation: derivation(generated).ok_or_else(|| bad("generated"))?,
        });
    }
    let sorted = out
        .windows(2)
        .all(|w| (w[0].song, w[0].index) < (w[1].song, w[1].index));
    if !sorted {
        return Err("its charts are not in order, or one is listed twice".into());
    }
    Ok(out)
}

/// The `generated` column read: `Some(None)` for a chart its simfile has.
fn derivation(column: &str) -> Option<Option<Derivation>> {
    if column == NOT_GENERATED {
        return Some(None);
    }
    let (key, source) = column.split_once(':')?;
    let source = source.parse().ok()?;
    let kind = [
        Kind::WithoutOnigiri,
        Kind::WithoutCenter,
        Kind::FromPumpSingle,
        Kind::FromFiveKeys,
    ]
    .into_iter()
    .find(|k| k.key() == key)?;
    Some(Some(match kind {
        Kind::WithoutOnigiri => Derivation::WithoutOnigiri { source },
        Kind::WithoutCenter => Derivation::WithoutCenter { source },
        Kind::FromPumpSingle => Derivation::FromPumpSingle { source },
        Kind::FromFiveKeys => Derivation::FromFiveKeys { source },
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leak(s: String) -> &'static str {
        Box::leak(s.into_boxed_str())
    }

    #[test]
    fn the_compiled_in_list_reads_and_is_written_back_the_same() {
        let charts = charts();
        assert!(!charts.is_empty());
        let mut text = format!("{NOTE}\n{HEADER}\n");
        for c in charts {
            text.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                c.song,
                c.index,
                c.digest,
                c.layout,
                c.difficulty.name(),
                c.meter,
                generated(c.derivation.as_ref()),
            ));
        }
        assert_eq!(text, TSV);
    }

    #[test]
    fn every_generated_kind_reads_back() {
        for d in [
            Derivation::WithoutOnigiri { source: 1 },
            Derivation::WithoutCenter { source: 2 },
            Derivation::FromPumpSingle { source: 3 },
            Derivation::FromFiveKeys { source: 4 },
        ] {
            assert_eq!(derivation(&generated(Some(&d))), Some(Some(d)));
        }
        assert_eq!(derivation("-"), Some(None));
        assert_eq!(derivation("sideways:1"), None);
        assert_eq!(derivation("without-center"), None);
        assert_eq!(derivation("without-center:x"), None);
    }

    #[test]
    fn a_list_out_of_order_or_malformed_does_not_read() {
        let line = |song: &str, index: usize| {
            format!(
                "{song}\t{index}\t{:032x}\tdance-single\tHard\t9\t-\n",
                index + 1
            )
        };
        let good = leak(format!("{HEADER}\n{}{}", line("a", 0), line("a", 1)));
        assert_eq!(parse(good).unwrap().len(), 2);
        let swapped = leak(format!("{HEADER}\n{}{}", line("a", 1), line("a", 0)));
        assert!(parse(swapped).is_err());
        let twice = leak(format!("{HEADER}\n{}{}", line("a", 0), line("a", 0)));
        assert!(parse(twice).is_err());
        assert!(parse(leak(line("a", 0))).is_err(), "no header");
        let short = leak(format!("{HEADER}\na\t0\n"));
        assert!(parse(short).is_err());
        let level = leak(format!(
            "{HEADER}\n{}",
            line("a", 0).replace("Hard", "Expert")
        ));
        assert!(parse(level).is_err());
    }

    #[test]
    fn a_column_a_line_cannot_hold_is_refused() {
        for bad in ["", "#x", "a\tb", "a\nb", "a\rb"] {
            assert!(field("song id", bad).is_err(), "{bad:?}");
        }
        assert!(field("song id", "into-my-dream").is_ok());
        let song = crate::scan::parse_simfile("#TITLE:Nothing;\n", "sm").unwrap();
        assert!(write([("a", &song), ("a", &song)]).is_err());
        assert_eq!(
            write([("a", &song)]).unwrap(),
            format!("{NOTE}\n{HEADER}\n")
        );
    }
}
