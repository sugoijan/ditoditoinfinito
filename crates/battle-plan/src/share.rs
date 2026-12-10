//! A stage's battle plan from a room's shared song (round SP,
//! `docs/plans/multiplayer-online-play.md`, "Who makes the plan"): what the
//! room's server runs between its I/O. The share lists the song's record
//! (its library entry, which names its chart file) and its files with
//! their sizes; the server fetches the one file the plan reads
//! ([`chart_file`]), bounded before anything is read, and hands its bytes
//! here ([`plan_from_chart`]), which reads it with the library's own
//! readers (a simfile with its generated chart versions, as
//! `ddi_library::scan::parse_simfile` reads it on a device; an FFR level;
//! a Dancing☆Onigiri work stored with its fields), finds the stage's chart
//! by its digest and plans it.
//!
//! The share's content is untrusted: every size is bounded before it is
//! read ([`MAX_CHART_BYTES`], [`MAX_WORK_BYTES`], [`MAX_LEVEL_BYTES`]), the song's work before it is planned
//! ([`MAX_SONG_CHARTS`], [`MAX_PLAN_NOTES`]), and every failure is a
//! [`Refusal`], never a panic. A reader older or newer than a device's
//! finds no chart of the device's digest ([`Refusal::NoChart`]), which the
//! room takes as "no plan" and opens its offers.
//!
//! The parsed song ([`read_song`]) is what a later check of a report
//! against the chart would read again: nothing of it is kept here.

use ddi_chart::{ChartDigest, Song};
pub use ddi_library::manifest::ManifestEntry;
use ddi_library::path::RelPath;
use ddi_room::ContentId;
use ddi_room::live::plan::BattlePlan;
use ddi_share_protocol::ShareSongDoc;

use crate::PlanRules;

/// The largest simfile read (bytes, as listed and as fetched; an FFR
/// level's is [`MAX_LEVEL_BYTES`]). A simfile of many charts is a few
/// hundred kilobytes; reading one of this size of the densest notes takes
/// about 36 MiB at its peak (`examples/measure.rs`). Anything larger is
/// refused before a byte of it is read.
pub const MAX_CHART_BYTES: u64 = 4 * 1024 * 1024;

/// The largest Dancing☆Onigiri work's song stored with its fields
/// (`chart.danoni`): its import takes about sixty bytes a byte at its
/// peak, so a smaller bound than a simfile's. A work's fields are tens to
/// a few hundred kilobytes.
pub const MAX_WORK_BYTES: u64 = 512 * 1024;

/// The largest FFR level read (bytes, as listed and as fetched): in place
/// as text (`.txt`, `.as`, `.beatbox`) or as the web stores it
/// (`chart.beatbox`, JSON). Its readers keep forty to eighty bytes a byte
/// of the smallest values (a stored level's `[0,0,…]` is read whole as
/// JSON before its notes are), so that a level of a simfile's bound could
/// take over 300 MiB, beyond what the server's isolate has; at this
/// bound, 20 to 40 MiB (`examples/measure.rs`). A level's notes are a few
/// thousand, tens to a couple of hundred kilobytes.
pub const MAX_LEVEL_BYTES: u64 = 512 * 1024;

/// The most work a plan may take: its charts' notes times the stage's
/// checkpoints and the timing events of the busiest of their timings.
/// The placement looks over the notes for each of its slots (a slot a
/// checkpoint), and each second worked out walks the timing's events
/// before it, so the plan's time grows with both products: a single chart
/// of 20,000 notes over 625 checkpoints (12.5 million) is planned in about
/// 0.14 s natively, 40,000 over 1,250 in 0.55 s (`examples/measure.rs`).
/// A ten-minute marathon's five charts are about six million.
pub const MAX_PLAN_WORK: usize = 24_000_000;

/// The most charts a song read may have (its generated versions
/// included): far above any real song (a bundled one has 38 with its
/// versions), a bound on the digests worked out to find the stage's. A
/// simfile is held to it before it is read too, by the charts its text
/// opens ([`Census::charts`]): a file of the bound's size could open a
/// hundred thousand tiny charts, each read and given its versions.
pub const MAX_SONG_CHARTS: usize = 512;

/// The most pieces a simfile's text may hold ([`Census::pieces`]: its
/// tags, their parameters and the commas in their values, each a value
/// or a list's entry its reader keeps), counted before it is read. A
/// piece of a byte or a few is read into a hundred bytes or more (a tag
/// about 190, a background change's entry about 380), so that a file of
/// the bound's size made of nothing else would take hundreds of
/// megabytes, beyond what the server's isolate has; at this bound such a
/// file takes under 30 MiB, less than the bound's size of a chart's
/// shortest rows (about 60 MiB, `examples/measure.rs`). A real simfile
/// holds a few thousand (the bundled ones 1,100 to 3,100).
pub const MAX_SIMFILE_PIECES: usize = 100_000;

/// The most notes the plan's charts (the stage's chart, and under Charts:
/// Adaptive every rung its ladder may take) may have together: a bound on
/// the placement's work and on the ladder's, which plans each rung as a
/// CPU plays it (`ddi_engine::cpu::planned_ladder`, about a kilobyte a
/// note at its peak). A two-minute song's five charts are a few thousand
/// notes; ten minutes of a marathon's, under twenty thousand.
pub const MAX_PLAN_NOTES: usize = 40_000;

/// The most timing events (BPM changes, stops, delays and warps) the
/// timing of any of the plan's charts may have: each time a note's or a
/// checkpoint's second is worked out the events before it are walked
/// (`ddi_chart::TimingMap::seconds_at`), so the plan's work grows with
/// their product. A gimmick chart has a few hundred.
pub const MAX_TIMING_EVENTS: usize = 2_048;

/// The most rungs Adaptive's ladder may be offered
/// (`ddi_engine::ladder::below` and `above`, before the CPU plans them):
/// a real song's single charts are a handful of slots, a few Edits each.
pub const MAX_RUNGS: usize = 16;

/// Which of a shared song's bounds it is over ([`Limits`]): what a device
/// tells its player, and what the server's [`Refusal`] says as
/// [`Refusal::TooLarge`] and [`Refusal::TooMuch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    /// Its chart file is larger than its kind's bound.
    Bytes,
    /// It opens or makes more charts than [`MAX_SONG_CHARTS`].
    Charts,
    /// Its simfile's text holds more pieces than [`MAX_SIMFILE_PIECES`].
    Pieces,
}

impl Limit {
    /// Every bound.
    pub const ALL: [Limit; 3] = [Limit::Bytes, Limit::Charts, Limit::Pieces];

    /// What a [`Refusal::TooMuch`] over it names.
    pub fn code(self) -> &'static str {
        match self {
            Limit::Bytes => "bytes",
            Limit::Charts => "charts",
            Limit::Pieces => "pieces",
        }
    }
}

/// The bounds a song someone else shared is held to before it is read
/// (decision 4 of 2026-12-08): the server's ([`Limits::SHARED`]), on every
/// device too, wherever it reads a room's share or a song shared by link
/// ([`check_shared`]). A test holds a device to smaller ones
/// ([`check_shared_with`]) rather than make files of the real sizes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// A simfile's bytes ([`MAX_CHART_BYTES`]).
    pub chart_bytes: u64,
    /// A stored Dancing☆Onigiri work's ([`MAX_WORK_BYTES`]).
    pub work_bytes: u64,
    /// An FFR level's ([`MAX_LEVEL_BYTES`]).
    pub level_bytes: u64,
    /// The charts a song opens and makes ([`MAX_SONG_CHARTS`]).
    pub song_charts: usize,
    /// A simfile's pieces ([`MAX_SIMFILE_PIECES`]).
    pub simfile_pieces: usize,
}

impl Limits {
    /// The server's bounds.
    pub const SHARED: Limits = Limits {
        chart_bytes: MAX_CHART_BYTES,
        work_bytes: MAX_WORK_BYTES,
        level_bytes: MAX_LEVEL_BYTES,
        song_charts: MAX_SONG_CHARTS,
        simfile_pieces: MAX_SIMFILE_PIECES,
    };

    /// The most bytes of a chart file of kind `kind` read.
    pub fn bytes_of(&self, kind: Kind) -> u64 {
        match kind {
            Kind::StoredWork => self.work_bytes,
            Kind::StoredLevel | Kind::Level => self.level_bytes,
            Kind::Simfile => self.chart_bytes,
        }
    }

    /// Simfile text `text` of extension `ext` within the charts it opens
    /// and the pieces it holds ([`census`]), counted before it is read.
    pub fn check_text(&self, text: &str, ext: &str) -> Result<(), Limit> {
        let census = census(text, ext);
        if census.charts > self.song_charts {
            return Err(Limit::Charts);
        }
        if census.pieces() > self.simfile_pieces {
            return Err(Limit::Pieces);
        }
        Ok(())
    }

    /// A song read within the charts it may make (its generated versions
    /// included).
    pub fn check_song(&self, song: &Song) -> Result<(), Limit> {
        if song.charts.len() > self.song_charts {
            return Err(Limit::Charts);
        }
        Ok(())
    }
}

/// A song someone else shared (a room's share, a song shared by link),
/// checked before a device reads its chart file `chart` (its path as the
/// song's entry names it), of `bytes`: within its kind's bound and, for a
/// simfile, its text within the charts it opens and the pieces it holds,
/// by the server's own bounds, decoding and counting ([`read_song`]). A
/// kind the server does not read (an FFR level's SWF) is left to the
/// device's reader. After the read, [`Limits::check_song`].
pub fn check_shared(chart: &RelPath, bytes: &[u8]) -> Result<(), Limit> {
    check_shared_with(&Limits::SHARED, chart, bytes)
}

/// [`check_shared`] under `limits`.
pub fn check_shared_with(limits: &Limits, chart: &RelPath, bytes: &[u8]) -> Result<(), Limit> {
    let Ok(kind) = kind_of(chart) else {
        return Ok(());
    };
    if bytes.len() as u64 > limits.bytes_of(kind) {
        return Err(Limit::Bytes);
    }
    if kind == Kind::Simfile {
        let text = ddi_library::pack::decode_text(bytes);
        let ext = chart.extension().unwrap_or("sm").to_ascii_lowercase();
        limits.check_text(&text, &ext)?;
    }
    Ok(())
}

/// Why a shared song gave no plan: the room's server then answers "no
/// plan" and the room's offers open (`plan-offers-v2`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The share has no song, or its record names no entry.
    NoSong,
    /// The file the entry names is not in the share (or could not be
    /// fetched).
    FileMissing { path: String },
    /// The file is larger than its kind's bound ([`ChartFile::max`]: as
    /// listed, or as fetched).
    TooLarge { path: String, bytes: u64 },
    /// The file did not read as a chart: what its reader said.
    NotAChart(String),
    /// A kind of song this reader does not read (a Dancing☆Onigiri work
    /// whose fields are stored apart from the song, a page, another
    /// extension): what it is.
    KindNotRead(String),
    /// None of the song's charts has the stage's digest (another reader's
    /// chart, or another song).
    NoChart,
    /// The song is more than the planner takes ([`MAX_SONG_CHARTS`],
    /// [`MAX_SIMFILE_PIECES`], [`MAX_RUNGS`], [`MAX_PLAN_NOTES`], [`MAX_TIMING_EVENTS`],
    /// [`MAX_PLAN_WORK`], or a
    /// rung more than twice as long as a plan may be).
    TooMuch(&'static str),
    /// The plan made is not one a room takes (`BattlePlan::check`).
    Plan(ddi_room::live::PlanProblem),
}

impl Refusal {
    /// A song over `limit`, counted ([`Limit::Bytes`] is
    /// [`Refusal::TooLarge`] where the bytes are known).
    pub fn too_much(limit: Limit) -> Refusal {
        Refusal::TooMuch(limit.code())
    }

    /// The bound a song is over, where this refuses it for one
    /// ([`Limits`]).
    pub fn limit(&self) -> Option<Limit> {
        match self {
            Refusal::TooLarge { .. } => Some(Limit::Bytes),
            Refusal::TooMuch(what) => Limit::ALL.into_iter().find(|l| l.code() == *what),
            _ => None,
        }
    }

    /// A short code for the logs and counters.
    pub fn code(&self) -> &'static str {
        match self {
            Refusal::NoSong => "no_song",
            Refusal::FileMissing { .. } => "file_missing",
            Refusal::TooLarge { .. } => "too_large",
            Refusal::NotAChart(_) => "not_a_chart",
            Refusal::KindNotRead(_) => "kind_not_read",
            Refusal::NoChart => "no_chart",
            Refusal::TooMuch(_) => "too_much",
            Refusal::Plan(_) => "bad_plan",
        }
    }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refusal::NoSong => f.write_str("the share names no song"),
            Refusal::FileMissing { path } => write!(f, "{path}: not in the share"),
            Refusal::TooLarge { path, bytes } => write!(f, "{path}: {bytes} bytes, too large"),
            Refusal::NotAChart(e) => write!(f, "not a chart: {e}"),
            Refusal::KindNotRead(k) => write!(f, "a kind of song not read here: {k}"),
            Refusal::NoChart => f.write_str("no chart of the stage's digest"),
            Refusal::TooMuch(what) => write!(f, "too much to plan: {what}"),
            Refusal::Plan(p) => write!(f, "the plan made is refused: {p:?}"),
        }
    }
}

/// How a song's chart file is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A simfile (`.sm`, `.ssc`, `.dwi`), with its generated versions.
    Simfile,
    /// An FFR level as the web stores it (`ddi_library::ffr::STORED_CHART`).
    StoredLevel,
    /// An FFR level in place as text (`.txt`, `.as`, `.beatbox`); never
    /// a SWF ([`chart_file`]).
    Level,
    /// A Dancing☆Onigiri work's song stored with its fields
    /// (`ddi_library::danoni::StoredWork`).
    StoredWork,
}

/// The file a shared song's plan reads: where the share keeps it, its
/// size as listed, and how it is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChartFile {
    /// The share's path (`ddi_share_protocol::share_path`).
    pub path: String,
    pub bytes: u64,
    pub kind: Kind,
    /// The most bytes of it read ([`MAX_CHART_BYTES`], [`MAX_WORK_BYTES`]
    /// for a work, [`MAX_LEVEL_BYTES`] for a level).
    pub max: u64,
}

/// A shared song's entry, from its record.
pub fn entry_of(song: &ShareSongDoc) -> Result<ManifestEntry, Refusal> {
    ddi_library::share::record_entry(&song.record)
        .map(|(e, _)| e)
        .ok_or(Refusal::NoSong)
}

/// The file shared song `song`'s plan reads and how, once its entry is
/// read ([`entry_of`]): refused where the share does not list it, where
/// it is listed larger than its kind's bound, or where its kind is not
/// read here (an FFR level's SWF: its reader inflates up to 256 MiB and
/// runs its ActionScript, three quarters of a gigabyte at its peak for a
/// quarter megabyte of SWF, far beyond what the server's isolate has).
pub fn chart_file(song: &ShareSongDoc, entry: &ManifestEntry) -> Result<ChartFile, Refusal> {
    let named = entry.chart.as_rel_path();
    let path = ddi_library::share::share_path(named.as_str());
    let kind = kind_of(named)?;
    let listed = song
        .files
        .iter()
        .find(|f| f.path == path)
        .ok_or_else(|| Refusal::FileMissing { path: path.clone() })?;
    let bytes = if listed.bytes.is_finite() && listed.bytes >= 0.0 {
        listed.bytes as u64
    } else {
        u64::MAX
    };
    let max = Limits::SHARED.bytes_of(kind);
    if bytes > max {
        return Err(Refusal::TooLarge { path, bytes });
    }
    Ok(ChartFile { path, bytes, kind, max })
}

/// How the chart file `chart` (its path as a song's entry names it) is
/// read, or why it is not.
pub fn kind_of(chart: &RelPath) -> Result<Kind, Refusal> {
    if ddi_library::ffr::is_level_chart(chart) {
        return if chart.file_name() == ddi_library::ffr::STORED_CHART {
            Ok(Kind::StoredLevel)
        } else if ddi_library::ffr::is_swf_name(chart) {
            Err(Refusal::KindNotRead("an FFR level's SWF".into()))
        } else {
            Ok(Kind::Level)
        };
    }
    match chart.extension().map(str::to_ascii_lowercase).as_deref() {
        Some("sm" | "ssc" | "dwi") => Ok(Kind::Simfile),
        Some(ddi_library::danoni::STORED_EXT) => Ok(Kind::StoredWork),
        Some(other) => Err(Refusal::KindNotRead(format!(".{other}"))),
        None => Err(Refusal::KindNotRead("a file without an extension".into())),
    }
}

/// What a simfile's text holds as its reader sees it, counted without
/// keeping any of it: what [`read_song`] bounds before the text is read.
/// It walks the text as the readers' lexer does
/// (`ddi_chart::formats::msd`: `//` comments, `\` escapes, a `#` that
/// starts a line ending a value left open, a value left open at the end
/// kept), so that its counts are exactly that lexer's (the tests hold it
/// to them).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Census {
    /// The tags (`#NAME:…;`).
    pub tags: usize,
    /// The tags that open a chart, by their name as the reader takes it
    /// (trimmed, any case): `#NOTES` and `#NOTES2` in a `.sm` or `.ssc`
    /// (an `.ssc` chart's `#NOTEDATA` makes none until its `#NOTES`), a
    /// style's (`#SINGLE`, `#DOUBLE`, `#COUPLE`, `#SOLO`) in a `.dwi`.
    /// The reader makes at most one chart of each.
    pub charts: usize,
    /// The tags' parameters, each tag's name included.
    pub params: usize,
    /// The commas in the tags' values as read (an escaped one included):
    /// the entries of a list (BPMs, stops, background changes, a chart's
    /// measures) are as many, and one more.
    pub commas: usize,
}

impl Census {
    /// The values and entries the reader keeps a piece each of.
    pub fn pieces(&self) -> usize {
        self.tags + self.params + self.commas
    }
}

/// A tag's name as the reader compares it, built as its characters come
/// without keeping more of it than a chart's tag's name could be: the
/// whitespace about it left out, any within it one space.
#[derive(Default)]
struct Name {
    text: String,
    space: bool,
    long: bool,
}

impl Name {
    fn push(&mut self, c: char) {
        if self.long {
            return;
        }
        if c.is_whitespace() {
            self.space = !self.text.is_empty();
            return;
        }
        if std::mem::take(&mut self.space) {
            self.text.push(' ');
        }
        self.text.push(c);
        self.long = self.text.len() > 8;
    }

    fn is(&self, names: &[&str]) -> bool {
        !self.long && names.iter().any(|n| self.text.eq_ignore_ascii_case(n))
    }
}

/// [`Census`] of simfile text `text` of extension `ext` (`sm`, `ssc`,
/// `dwi`), as `ddi_chart::formats::sm::parse_simfile` would lex it.
///
/// The text is decoded by `ddi_library::pack::decode_text` wherever a
/// shared song is counted (the server, the web, every device reading a
/// share, and desktop's check before a song is added), so the room's
/// decision is one. Desktop's library reads its own songs through its
/// legacy decoder instead (`decode_text_with`): a Shift-JIS file whose
/// trail byte is `\` (the lexer's escape) may be counted here otherwise
/// than desktop's reader parses it, which matters only at a bound (code
/// review 4, round R4).
pub fn census(text: &str, ext: &str) -> Census {
    let dwi = ext.trim_start_matches('.').eq_ignore_ascii_case("dwi");
    // `.dwi` is lexed raw: an escape keeps its backslash.
    let unescape = !dwi;
    let charts: &[&str] = if dwi {
        &["SINGLE", "DOUBLE", "COUPLE", "SOLO"]
    } else {
        &["NOTES", "NOTES2"]
    };
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut out = Census::default();
    let mut reading = false;
    // Of the value being read: its parameter, its name, and whether its
    // parameter's text since its last line break is blank.
    let mut param = 0usize;
    let mut name = Name::default();
    let mut blank = true;
    let push = |c: char, param: usize, name: &mut Name, blank: &mut bool, commas: &mut usize| {
        match c {
            '\r' | '\n' => *blank = true,
            ' ' | '\t' => {}
            _ => *blank = false,
        }
        if c == ',' {
            *commas += 1;
        }
        if param == 0 {
            name.push(c);
        }
    };
    let end_value = |param: usize, name: &Name, out: &mut Census| {
        out.tags += 1;
        out.params += param + 1;
        if name.is(charts) {
            out.charts += 1;
        }
    };
    let mut i = 0;
    while i < len {
        let c = bytes[i];
        if c == b'/' && bytes.get(i + 1) == Some(&b'/') {
            i += bytes[i..].iter().position(|&b| b == b'\n').unwrap_or(len - i);
            continue;
        }
        if reading && c == b'#' {
            if !blank {
                push('#', param, &mut name, &mut blank, &mut out.commas);
                i += 1;
                continue;
            }
            end_value(param, &name, &mut out);
            reading = false;
        }
        if !reading && c == b'#' {
            reading = true;
            param = 0;
            name = Name::default();
            blank = true;
            i += 1;
            continue;
        }
        if !reading {
            i += 1;
            if unescape && c == b'\\' {
                i += text[i..].chars().next().map_or(0, char::len_utf8);
            }
            continue;
        }
        match c {
            b':' => {
                param += 1;
                blank = true;
                i += 1;
            }
            b';' => {
                end_value(param, &name, &mut out);
                reading = false;
                i += 1;
            }
            b'\\' => {
                if !unescape {
                    push('\\', param, &mut name, &mut blank, &mut out.commas);
                }
                i += 1;
                if let Some(escaped) = text[i..].chars().next() {
                    push(escaped, param, &mut name, &mut blank, &mut out.commas);
                    i += escaped.len_utf8();
                }
            }
            _ => {
                let end = bytes[i + 1..]
                    .iter()
                    .position(|b| matches!(b, b'/' | b'#' | b':' | b';' | b'\\'))
                    .map_or(len, |n| i + 1 + n);
                for ch in text[i..end].chars() {
                    push(ch, param, &mut name, &mut blank, &mut out.commas);
                }
                i = end;
            }
        }
    }
    if reading {
        end_value(param, &name, &mut out);
    }
    out
}

/// Simfile text `text` of extension `ext` read by `parse` (the library's
/// reader, with its generated versions), once its [`census`] is within
/// the bounds: more charts opened than [`MAX_SONG_CHARTS`] or more pieces
/// than [`MAX_SIMFILE_PIECES`] are refused before it is read.
fn read_simfile(
    text: &str,
    ext: &str,
    parse: impl FnOnce(&str, &str) -> Result<Song, ddi_chart::formats::ParseError>,
) -> Result<Song, Refusal> {
    Limits::SHARED.check_text(text, ext).map_err(Refusal::too_much)?;
    parse(text, ext).map_err(|e| Refusal::NotAChart(e.to_string()))
}

/// The song chart file `file` holds (`bytes`, as fetched), read as a
/// device reads a shared song's: refused where the bytes are larger than
/// its kind's bound, where a simfile's text holds more than its bounds
/// ([`read_simfile`]: counted before it is read), where they do not read,
/// or where they make more charts than [`MAX_SONG_CHARTS`].
pub fn read_song(entry: &ManifestEntry, file: &ChartFile, bytes: &[u8]) -> Result<Song, Refusal> {
    if bytes.len() as u64 > file.max {
        return Err(Refusal::TooLarge {
            path: file.path.clone(),
            bytes: bytes.len() as u64,
        });
    }
    let chart = entry.chart.as_rel_path();
    let song = match file.kind {
        Kind::Simfile => {
            let text = ddi_library::pack::decode_text(bytes);
            let ext = chart.extension().unwrap_or("sm").to_ascii_lowercase();
            read_simfile(&text, &ext, ddi_library::scan::parse_simfile)?
        }
        Kind::StoredLevel => ddi_library::ffr::stored_chart_song(bytes, &entry.title).map_err(Refusal::NotAChart)?,
        Kind::Level => ddi_library::ffr::chart_song(chart, bytes, &entry.title).map_err(Refusal::NotAChart)?,
        Kind::StoredWork => {
            let text = ddi_library::pack::decode_text(bytes);
            let stored = ddi_library::danoni::StoredWork::parse(&text).map_err(Refusal::NotAChart)?;
            if stored.work.is_some() {
                // Its work's fields are stored apart, where only the
                // device that imported it has them.
                return Err(Refusal::KindNotRead(
                    "a Dancing☆Onigiri work's song whose work is stored apart".into(),
                ));
            }
            stored.song(None).map_err(Refusal::NotAChart)?
        }
    };
    Limits::SHARED.check_song(&song).map_err(Refusal::too_much)?;
    Ok(song)
}

/// The index of `song`'s chart whose digest is `digest` (as the room's
/// content names it, written as a digest is written: 32 lowercase hex
/// digits), if any.
pub fn chart_of(song: &Song, digest: &str) -> Option<usize> {
    let d = digest
        .parse::<ChartDigest>()
        .ok()
        .filter(|d| d.to_string() == digest)?;
    chart_with_digest(song, d)
}

/// The index of `song`'s chart whose digest is `digest`, if any: a
/// shared song's chart, as a member's device and the room's server find
/// it.
pub fn chart_with_digest(song: &Song, digest: ChartDigest) -> Option<usize> {
    (0..song.charts.len()).find(|&c| song.chart_digest(c) == digest)
}

/// Stage battle plan of `song`'s chart whose digest is the stage's
/// content's (`content.chart`) under `rules`, from the stage's `seed`:
/// what a member's device would make of the same chart
/// ([`crate::plan`]), checked as a room checks an offered one. Refused
/// where no chart has that digest, where its charts' notes are more than
/// [`MAX_PLAN_NOTES`], or where the plan is not one a room takes.
pub fn plan_song(song: &Song, content: &ContentId, rules: &PlanRules, seed: u64) -> Result<BattlePlan, Refusal> {
    let chart = chart_of(song, content.chart.as_str()).ok_or(Refusal::NoChart)?;
    // Bounded before the ladder is planned: the rungs it may take are
    // found cheaply first (`ddi_engine::ladder`), then the CPU plans them.
    let rungs: Vec<usize> = if rules.adaptive() {
        let mut r = ddi_engine::ladder::below(song, chart);
        r.extend(ddi_engine::ladder::above(song, chart));
        r
    } else {
        Vec::new()
    };
    if rungs.len() > MAX_RUNGS {
        return Err(Refusal::TooMuch("rungs"));
    }
    let charts: Vec<&ddi_chart::Chart> = std::iter::once(chart)
        .chain(rungs)
        .filter_map(|c| song.charts.get(c))
        .collect();
    let notes = charts.iter().map(|c| c.notes.len()).fold(0usize, usize::saturating_add);
    if notes > MAX_PLAN_NOTES {
        return Err(Refusal::TooMuch("notes"));
    }
    let events = charts
        .iter()
        .map(|c| {
            let t = c.timing(song);
            t.bpms.len() + t.stops.len() + t.delays.len() + t.warps.len()
        })
        .max()
        .unwrap_or(0);
    if events > MAX_TIMING_EVENTS {
        return Err(Refusal::TooMuch("timing"));
    }
    // Longer than the checkpoints a room takes: refused as the plan's
    // check would refuse it, before its seconds are worked out; a rung
    // far longer than the stage's chart, by the planner's own bound.
    let step = i64::from(ddi_room::attacks::ATTACKS.checkpoint_beats) * ddi_chart::TICKS_PER_BEAT;
    let last = |c: &ddi_chart::Chart| {
        c.notes
            .iter()
            .map(|n| n.kind.hold_end().unwrap_or(n.tick).0.max(n.tick.0))
            .max()
            .unwrap_or(0)
    };
    let room = BattlePlan::MAX_CHECKPOINTS as i64;
    let checkpoints = last(charts[0]).max(0) / step.max(1) + 1;
    if checkpoints > room {
        return Err(Refusal::Plan(ddi_room::live::PlanProblem::TooLarge));
    }
    if charts.iter().any(|c| last(c) / step.max(1) > 2 * room) {
        return Err(Refusal::TooMuch("length"));
    }
    if notes.saturating_mul(checkpoints as usize + events) > MAX_PLAN_WORK {
        return Err(Refusal::TooMuch("work"));
    }
    let plan = crate::plan(song, chart, rules, seed);
    plan.check().map_err(Refusal::Plan)?;
    Ok(plan)
}

/// [`read_song`] then [`plan_song`]: the plan from the bytes of shared
/// song `song`'s chart file `file`.
pub fn plan_from_chart(
    entry: &ManifestEntry,
    file: &ChartFile,
    bytes: &[u8],
    content: &ContentId,
    rules: &PlanRules,
    seed: u64,
) -> Result<BattlePlan, Refusal> {
    let song = read_song(entry, file, bytes)?;
    plan_song(&song, content, rules, seed)
}

/// The whole way from a shared song to its plan, `read` fetching a file
/// by the share's path (at most the bytes given; `None` where it is not
/// there): what a host that reads synchronously runs, and the tests.
pub fn plan_from_share(
    song: &ShareSongDoc,
    read: &mut dyn FnMut(&str, u64) -> Option<Vec<u8>>,
    content: &ContentId,
    rules: &PlanRules,
    seed: u64,
) -> Result<BattlePlan, Refusal> {
    let entry = entry_of(song)?;
    let file = chart_file(song, &entry)?;
    let bytes = read(&file.path, file.max).ok_or_else(|| Refusal::FileMissing {
        path: file.path.clone(),
    })?;
    plan_from_chart(&entry, &file, &bytes, content, rules, seed)
}

/// Song `song` as a share lists it when its chart file is `chart` (its
/// path in the song's folder) of `bytes` bytes: its record as the game's
/// upload writes it (`ddi_library::share::record_of` of its entry) and
/// that one file. What a test or a tool makes a share's listing of.
pub fn listed(song: &Song, chart: &str, bytes: u64) -> ShareSongDoc {
    let entry = ddi_library::manifest::summarize(
        ddi_library::manifest::EntryMeta {
            id: "listed".into(),
            title: song.title.clone(),
            chart: chart.into(),
            music: "music.ogg".into(),
            ..Default::default()
        },
        song,
    );
    ShareSongDoc {
        record: ddi_library::share::record_of(&entry, "", 0.0, bytes as f64),
        files: vec![ddi_share_protocol::ShareFileDoc {
            path: ddi_library::share::share_path(chart),
            bytes: bytes as f64,
            url: String::new(),
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` of the smallest charts a `.sm` reader takes, each a chart of
    /// pump single of one note (which gets two versions).
    fn tiny_charts(n: usize) -> String {
        "#NOTES:pump-single::Hard:1::10000;".repeat(n)
    }

    /// Round S6B: each bound named once; a refusal over it says it back,
    /// in the words it had.
    #[test]
    fn a_refusal_over_a_bound_says_which() {
        for (limit, code) in [(Limit::Charts, "charts"), (Limit::Pieces, "pieces")] {
            assert_eq!(Refusal::too_much(limit), Refusal::TooMuch(code));
            assert_eq!(Refusal::TooMuch(code).limit(), Some(limit));
        }
        let large = Refusal::TooLarge { path: "a.sm".into(), bytes: 1 };
        assert_eq!(large.limit(), Some(Limit::Bytes));
        for other in ["rungs", "notes", "timing", "length", "work"] {
            assert_eq!(Refusal::TooMuch(other).limit(), None, "{other}");
        }
    }

    #[test]
    fn a_simfile_of_too_many_charts_is_refused_before_it_is_read() {
        // A file near the bytes' bound made of nothing but the smallest
        // charts: about 123,000 of them. The reader is never called.
        let text = tiny_charts(MAX_CHART_BYTES as usize / 34);
        assert!(text.len() as u64 <= MAX_CHART_BYTES);
        let mut called = false;
        let got = read_simfile(&text, "sm", |t, e| {
            called = true;
            ddi_library::scan::parse_simfile(t, e)
        });
        assert_eq!(got.map(|s| s.charts.len()), Err(Refusal::TooMuch("charts")));
        assert!(!called, "the reader was called");
        // Just past the bound, the same; at it, read (and then refused by
        // the versions it makes, as before).
        let mut called = false;
        let got = read_simfile(&tiny_charts(MAX_SONG_CHARTS + 1), "sm", |t, e| {
            called = true;
            ddi_library::scan::parse_simfile(t, e)
        });
        assert_eq!(got.map(|s| s.charts.len()), Err(Refusal::TooMuch("charts")));
        assert!(!called);
        let mut called = false;
        let got = read_simfile(&tiny_charts(MAX_SONG_CHARTS), "sm", |t, e| {
            called = true;
            ddi_library::scan::parse_simfile(t, e)
        });
        assert!(called);
        assert_eq!(got.map(|s| s.charts.len()), Ok(3 * MAX_SONG_CHARTS));
    }

    #[test]
    fn a_simfile_of_too_many_pieces_is_refused_before_it_is_read() {
        for (what, text) in [
            ("tags", "#X;".repeat(MAX_SIMFILE_PIECES / 2 + 1)),
            ("params", format!("#X{};", ":".repeat(MAX_SIMFILE_PIECES))),
            ("changes", format!("#BGCHANGES:{};", "1=a,".repeat(MAX_SIMFILE_PIECES))),
        ] {
            let mut called = false;
            let got = read_simfile(&text, "sm", |t, e| {
                called = true;
                ddi_library::scan::parse_simfile(t, e)
            });
            assert_eq!(got.map(|s| s.charts.len()), Err(Refusal::TooMuch("pieces")), "{what}");
            assert!(!called, "{what}: the reader was called");
        }
    }
}
