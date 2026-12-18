//! The announcer log (plan `announcer-revamp`, section 2.22, decided
//! 2026-12-15; round S2c): what a kept play's announcer saw and said, kept
//! with the play (`ddi_ui::state::history::PlayRecord::announcer`, packed
//! as below, in base64), so that its replay says the same lines, whatever
//! the director decides by then ("storing the events allows the logic to
//! evolve over time while keeping past plays unchanged"). Here, beside
//! the director whose moments it keeps, as plain data with no
//! dependency, so that a developer's tool reads it too (`cargo xtask
//! announcer log`, round S2d); `ddi_session::announcer` makes and says it.
//!
//! [`AnnouncerLog`] holds its form's version, the play's seed (version 1:
//! the play's takes were drawn from it; since version 2 the run's
//! rotation draws them, and the seed draws another announcer's when a
//! replay tells the moments again), the director's rules' name, the
//! announcer (its id, and what it was resolved with: its languages and
//! the tags left out), every moment the director saw ([`LogMoment`]),
//! every line started ([`LogLine`]: its moment, the line said, its take
//! by path in the pack and a content hash of its bytes, when it started,
//! since version 2 when its voice ends, and where it was cut) and, since
//! version 2, the takes drawn for the
//! results' lines ([`LogTake`]: the play is kept before they are said,
//! so its replay says those). Times are song seconds on the music's
//! timeline (the second of the song heard with it, as the input log's
//! edges are judged), to the microsecond, so a replay places them on its
//! own clock.
//!
//! Packed ([`AnnouncerLog::pack`], version [`LOG_VERSION`]), little
//! endian, a varint LEB128 and a signed one zigzagged:
//!
//! ```text
//! version   varint (1)
//! seed      8 bytes
//! strings   varint n, then n × (varint length, UTF-8 bytes)
//! rules     varint (a string's number)
//! announcer varint id, varint choice (strings' numbers)
//! takes     varint n, then n × (varint path (a string's number), 16 bytes hash)
//! moments   varint n, then n × (
//!             signed varint at − the previous moment's at (µs; the first's from 0),
//!             varint kind (a string's number),
//!             a byte of flags: 1 class, 2 sense, 4 until, 8 subject, 16 line,
//!             [varint class (a string)] [varint sense (a string)]
//!             [signed varint until − at (µs)] [varint subject] [varint line (a string)])
//! lines     varint n, then n × (
//!             varint moment (its number), varint line (a string), varint take (its number),
//!             signed varint start − its moment's at (µs),
//!             (version 2) signed varint voiced end − start (µs),
//!             a byte: 0 not cut, 1 cut, then signed varint cut − start (µs), varint fade (µs))
//! results   (version 2) varint n, then n × (varint line (a string), varint take (its number))
//! ```
//!
//! The takes' table holds the results' takes too (version 2). Version 1
//! has no voiced ends and no results' part; it is read as ever.
//!
//! Read leniently ([`AnnouncerLog::read`]): a log of a version this build
//! does not know, or one that does not read whole (cut short, a number
//! past its table, text that is not UTF-8, a string over [`MAX_STRING`],
//! a take's path out of its pack, bytes left over), is no log,
//! and the play is replayed as one kept before the log was.

use crate::{Class, Sense};
use serde::Serialize;

/// The packed form's version: raised when its form changes; a reader
/// keeps reading every past one and reads one it does not know as none.
/// 2 (round S2d): the results' takes.
pub const LOG_VERSION: u32 = 2;

/// The oldest version read.
const FIRST_VERSION: u32 = 1;

/// The largest packed log read, bytes (a damaged record's is not): a
/// play's is a few thousand.
pub const MAX_PACKED: usize = 1 << 18;

/// The longest string read, bytes: each use of one copies it, so a log
/// made to (a record imported from elsewhere) could name a long one many
/// times over and fill the memory.
pub const MAX_STRING: usize = 1 << 10;

/// The most text a log read makes of its strings, bytes, each use of one
/// counted (review 5, F2): [`MAX_STRING`] bounds a string, this what a
/// log made to (a short string named by every one of some 65,000
/// moments) makes of them all. A play's log makes some kilobytes.
pub const MAX_TEXT: usize = 1 << 23;

/// A play's announcer log.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct AnnouncerLog {
    pub version: u32,
    /// The play's own seed for its takes.
    pub seed: u64,
    /// The director's rules' name (`voice-director-v0`), for the trace
    /// and the studio: nothing chooses by it.
    pub rules: String,
    pub announcer: LogAnnouncer,
    pub moments: Vec<LogMoment>,
    pub lines: Vec<LogLine>,
    /// The takes drawn for the results' lines, each line's in the order
    /// it says them (version 2; none in version 1's).
    pub results: Vec<LogTake>,
}

/// A take drawn for a line.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LogTake {
    /// The line, by folder.
    pub line: String,
    pub take: TakeId,
}

/// The announcer a play spoke with.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct LogAnnouncer {
    /// Its key: ours (`bundled:…`) or an imported one's (which the person
    /// named: it stays in the local record, never logged or sent).
    pub id: String,
    /// What it was resolved with (`ddi_library::announcer::Kept::choice`):
    /// its languages joined by `+`, then ` -tag` for each tag left out;
    /// empty for a pack without choices.
    pub choice: String,
}

/// A moment the director saw, as raised.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LogMoment {
    /// Raised at, song seconds.
    pub at: f64,
    /// The core's kind id.
    pub kind: String,
    /// Its class and sense as the director had them when it was raised.
    pub class: Option<Class>,
    pub sense: Option<Sense>,
    /// The latest it may start, where the moment knew one, song seconds.
    pub until: Option<f64>,
    /// The judgment a mistake is about.
    pub subject: Option<u32>,
    /// The line it named (a milestone's count), by folder.
    pub line: Option<String>,
}

/// A line started.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct LogLine {
    /// Its moment's number in [`AnnouncerLog::moments`].
    pub moment: u32,
    /// The folder said, after any fallback.
    pub line: String,
    pub take: TakeId,
    /// Started at, song seconds.
    pub start: f64,
    /// Its voice's end as the director had it, uncut (the take's length
    /// less its tail, `voice-tail-v0`), song seconds (version 2; none in
    /// version 1's).
    pub end: Option<f64>,
    pub cut: Option<LogCut>,
}

/// A take: its file's path in the pack and a hash of its bytes (FNV-1a
/// 128, the chart digest's), so that a take replaced under the same name
/// is known as changed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize)]
pub struct TakeId {
    pub path: String,
    #[serde(serialize_with = "hex")]
    pub hash: u128,
}

impl TakeId {
    /// The take of the file at `path` whose bytes are `bytes`.
    pub fn of(path: &str, bytes: &[u8]) -> TakeId {
        TakeId {
            path: path.to_string(),
            hash: fnv1a_128(bytes),
        }
    }
}

/// 128-bit FNV-1a of `bytes`: `ddi_chart::digest::fnv1a_128`'s, which
/// `ddi_session`'s tests hold it to (this crate depends on nothing).
fn fnv1a_128(bytes: &[u8]) -> u128 {
    const OFFSET: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    const PRIME: u128 = 0x0000_0000_0100_0000_0000_0000_0000_013b;
    bytes
        .iter()
        .fold(OFFSET, |h, &b| (h ^ u128::from(b)).wrapping_mul(PRIME))
}

fn hex<S: serde::Serializer>(h: &u128, s: S) -> Result<S::Ok, S::Error> {
    s.serialize_str(&format!("{h:032x}"))
}

/// Where a line was cut: when, and over how long its fade.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct LogCut {
    pub at: f64,
    pub fade: f64,
}

/// Seconds to whole microseconds.
fn us(s: f64) -> i64 {
    if s.is_finite() {
        (s * 1e6).round().clamp(-9e15, 9e15) as i64
    } else {
        0
    }
}

/// Seconds as the log keeps them: to the microsecond.
pub fn to_us(s: f64) -> f64 {
    us(s) as f64 / 1e6
}

fn class_name(c: Class) -> &'static str {
    match c {
        Class::Remark => "remark",
        Class::Event => "event",
        Class::Outcome => "outcome",
        Class::Urgent => "urgent",
        Class::Opening => "opening",
    }
}

fn class_of(name: &str) -> Option<Class> {
    Class::ALL.into_iter().find(|&c| class_name(c) == name)
}

fn sense_name(s: Sense) -> &'static str {
    match s {
        Sense::Praise => "praise",
        Sense::BadNews => "bad_news",
        Sense::Neutral => "neutral",
    }
}

fn sense_of(name: &str) -> Option<Sense> {
    [Sense::Praise, Sense::BadNews, Sense::Neutral]
        .into_iter()
        .find(|&s| sense_name(s) == name)
}

/// Strings numbered as first used.
#[derive(Default)]
struct Table<'a> {
    strings: Vec<&'a str>,
}

impl<'a> Table<'a> {
    fn of(&mut self, s: &'a str) -> u64 {
        match self.strings.iter().position(|&x| x == s) {
            Some(i) => i as u64,
            None => {
                self.strings.push(s);
                (self.strings.len() - 1) as u64
            }
        }
    }
}

fn varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

fn signed(out: &mut Vec<u8>, v: i64) {
    varint(out, ((v << 1) ^ (v >> 63)) as u64);
}

/// Reads a packed log, `None` at the first thing that does not read.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Option<u8> {
        let b = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(b)
    }

    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let end = self.at.checked_add(n)?;
        let s = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(s)
    }

    fn varint(&mut self) -> Option<u64> {
        let mut v = 0u64;
        for shift in (0..64).step_by(7) {
            let b = self.byte()?;
            v |= u64::from(b & 0x7f).checked_shl(shift)?;
            if b & 0x80 == 0 {
                return Some(v);
            }
        }
        None
    }

    fn signed(&mut self) -> Option<i64> {
        let v = self.varint()?;
        Some((v >> 1) as i64 ^ -((v & 1) as i64))
    }

    /// A count of things each at least a byte long: never more than the
    /// bytes left.
    fn count(&mut self) -> Option<usize> {
        let n = usize::try_from(self.varint()?).ok()?;
        (n <= self.bytes.len() - self.at).then_some(n)
    }

    fn index(&mut self, len: usize) -> Option<usize> {
        let i = usize::try_from(self.varint()?).ok()?;
        (i < len).then_some(i)
    }
}

/// Whether a take's `path` stays in its pack, written plainly: no `..`,
/// `.` or empty part (a shell reads it as named; what
/// `ddi_library::path::RelPath::normalize` leaves as it was, which
/// `ddi_session`'s tests hold it to).
pub fn within(path: &str) -> bool {
    !path.is_empty()
        && path
            .split('/')
            .all(|c| !c.is_empty() && c != "." && c != "..")
}

fn seconds(us: i64) -> f64 {
    us as f64 / 1e6
}

impl AnnouncerLog {
    /// A log of version [`LOG_VERSION`].
    pub fn new(seed: u64, rules: &str, announcer: LogAnnouncer) -> AnnouncerLog {
        AnnouncerLog {
            version: LOG_VERSION,
            seed,
            rules: rules.to_string(),
            announcer,
            moments: Vec::new(),
            lines: Vec::new(),
            results: Vec::new(),
        }
    }

    /// Its packed form.
    pub fn pack(&self) -> Vec<u8> {
        let mut t = Table::default();
        let rules = t.of(&self.rules);
        let id = t.of(&self.announcer.id);
        let choice = t.of(&self.announcer.choice);
        // The takes, each once: the lines', then the results' (version
        // 2; version 1 has none).
        let results: &[LogTake] = if self.version >= 2 {
            &self.results
        } else {
            &[]
        };
        let mut takes: Vec<&TakeId> = Vec::new();
        let mut take_of = Vec::with_capacity(self.lines.len() + results.len());
        for take in self
            .lines
            .iter()
            .map(|l| &l.take)
            .chain(results.iter().map(|r| &r.take))
        {
            let i = match takes.iter().position(|&k| k == take) {
                Some(i) => i,
                None => {
                    takes.push(take);
                    takes.len() - 1
                }
            };
            take_of.push(i as u64);
        }
        let take_paths: Vec<u64> = takes.iter().map(|k| t.of(&k.path)).collect();
        let mut body = Vec::new();
        varint(&mut body, takes.len() as u64);
        for (k, path) in takes.iter().zip(take_paths) {
            varint(&mut body, path);
            body.extend_from_slice(&k.hash.to_le_bytes());
        }
        varint(&mut body, self.moments.len() as u64);
        let mut last = 0i64;
        for m in &self.moments {
            let at = us(m.at);
            signed(&mut body, at - last);
            last = at;
            varint(&mut body, t.of(&m.kind));
            let flags = u8::from(m.class.is_some())
                | u8::from(m.sense.is_some()) << 1
                | u8::from(m.until.is_some()) << 2
                | u8::from(m.subject.is_some()) << 3
                | u8::from(m.line.is_some()) << 4;
            body.push(flags);
            if let Some(c) = m.class {
                varint(&mut body, t.of(class_name(c)));
            }
            if let Some(s) = m.sense {
                varint(&mut body, t.of(sense_name(s)));
            }
            if let Some(u) = m.until {
                signed(&mut body, us(u) - at);
            }
            if let Some(s) = m.subject {
                varint(&mut body, u64::from(s));
            }
            if let Some(l) = &m.line {
                varint(&mut body, t.of(l));
            }
        }
        varint(&mut body, self.lines.len() as u64);
        for (l, &take) in self.lines.iter().zip(&take_of) {
            varint(&mut body, u64::from(l.moment));
            varint(&mut body, t.of(&l.line));
            varint(&mut body, take);
            let from = self.moments.get(l.moment as usize).map_or(0, |m| us(m.at));
            let start = us(l.start);
            signed(&mut body, start - from);
            if self.version >= 2 {
                signed(&mut body, l.end.map_or(0, |e| us(e) - start));
            }
            match l.cut {
                None => body.push(0),
                Some(c) => {
                    body.push(1);
                    signed(&mut body, us(c.at) - start);
                    varint(&mut body, us(c.fade).max(0) as u64);
                }
            }
        }
        if self.version >= 2 {
            varint(&mut body, results.len() as u64);
            for (r, &take) in results.iter().zip(&take_of[self.lines.len()..]) {
                varint(&mut body, t.of(&r.line));
                varint(&mut body, take);
            }
        }
        let mut out = Vec::with_capacity(body.len() + 64);
        varint(&mut out, u64::from(self.version));
        out.extend_from_slice(&self.seed.to_le_bytes());
        varint(&mut out, t.strings.len() as u64);
        for s in &t.strings {
            varint(&mut out, s.len() as u64);
            out.extend_from_slice(s.as_bytes());
        }
        varint(&mut out, rules);
        varint(&mut out, id);
        varint(&mut out, choice);
        out.extend_from_slice(&body);
        out
    }

    /// A packed log read back: `None` for a version this build does not
    /// know, one that does not read whole or one that makes more than
    /// [`MAX_TEXT`] of its strings.
    pub fn unpack(bytes: &[u8]) -> Option<AnnouncerLog> {
        AnnouncerLog::unpack_within(bytes, MAX_TEXT)
    }

    /// [`AnnouncerLog::unpack`], making at most `budget` bytes of text of
    /// its strings.
    fn unpack_within(bytes: &[u8], budget: usize) -> Option<AnnouncerLog> {
        if bytes.len() > MAX_PACKED {
            return None;
        }
        let mut r = Reader { bytes, at: 0 };
        let version = u32::try_from(r.varint()?).ok()?;
        if !(FIRST_VERSION..=LOG_VERSION).contains(&version) {
            return None;
        }
        let seed = u64::from_le_bytes(r.take(8)?.try_into().ok()?);
        let n = r.count()?;
        let mut strings = Vec::with_capacity(n);
        for _ in 0..n {
            let len = r.count().filter(|&len| len <= MAX_STRING)?;
            strings.push(std::str::from_utf8(r.take(len)?).ok()?.to_string());
        }
        let left = std::cell::Cell::new(budget);
        let s = |r: &mut Reader| {
            let text = &strings[r.index(strings.len())?];
            left.set(left.get().checked_sub(text.len())?);
            Some(text.clone())
        };
        let rules = s(&mut r)?;
        let announcer = LogAnnouncer {
            id: s(&mut r)?,
            choice: s(&mut r)?,
        };
        let n = r.count()?;
        let mut takes = Vec::with_capacity(n);
        for _ in 0..n {
            let path = s(&mut r).filter(|p| within(p))?;
            let hash = u128::from_le_bytes(r.take(16)?.try_into().ok()?);
            takes.push(TakeId { path, hash });
        }
        let t = |r: &mut Reader| {
            let take: &TakeId = &takes[r.index(takes.len())?];
            left.set(left.get().checked_sub(take.path.len())?);
            Some(take.clone())
        };
        let n = r.count()?;
        let mut moments = Vec::with_capacity(n);
        let mut last = 0i64;
        let mut ats = Vec::with_capacity(n);
        for _ in 0..n {
            let at = last.checked_add(r.signed()?)?;
            last = at;
            ats.push(at);
            let kind = s(&mut r)?;
            let flags = r.byte()?;
            if flags & !0x1f != 0 {
                return None;
            }
            let class = if flags & 1 != 0 {
                Some(class_of(&s(&mut r)?))
            } else {
                None
            };
            let sense = if flags & 2 != 0 {
                Some(sense_of(&s(&mut r)?))
            } else {
                None
            };
            let until = if flags & 4 != 0 {
                Some(seconds(at.checked_add(r.signed()?)?))
            } else {
                None
            };
            let subject = if flags & 8 != 0 {
                Some(u32::try_from(r.varint()?).ok()?)
            } else {
                None
            };
            let line = if flags & 16 != 0 {
                Some(s(&mut r)?)
            } else {
                None
            };
            moments.push(LogMoment {
                at: seconds(at),
                kind,
                // A class or sense of a later version's: none.
                class: class.flatten(),
                sense: sense.flatten(),
                until,
                subject,
                line,
            });
        }
        let n = r.count()?;
        let mut lines = Vec::with_capacity(n);
        for _ in 0..n {
            let moment = r.index(moments.len())?;
            let line = s(&mut r)?;
            let take = t(&mut r)?;
            let start = ats[moment].checked_add(r.signed()?)?;
            let end = if version >= 2 {
                Some(seconds(start.checked_add(r.signed()?)?))
            } else {
                None
            };
            let cut = match r.byte()? {
                0 => None,
                1 => {
                    let at = start.checked_add(r.signed()?)?;
                    let fade = i64::try_from(r.varint()?).ok()?;
                    Some(LogCut {
                        at: seconds(at),
                        fade: seconds(fade),
                    })
                }
                _ => return None,
            };
            lines.push(LogLine {
                moment: u32::try_from(moment).ok()?,
                line,
                take,
                start: seconds(start),
                end,
                cut,
            });
        }
        let mut results = Vec::new();
        if version >= 2 {
            let n = r.count()?;
            results.reserve(n);
            for _ in 0..n {
                let line = s(&mut r)?;
                let take = t(&mut r)?;
                results.push(LogTake { line, take });
            }
        }
        (r.at == bytes.len()).then_some(AnnouncerLog {
            version,
            seed,
            rules,
            announcer,
            moments,
            lines,
            results,
        })
    }

    /// Its packed form in base64, as a record keeps it
    /// (`PlayRecord::announcer`).
    pub fn to_text(&self) -> String {
        base64_encode(&self.pack())
    }

    /// A record's log ([`AnnouncerLog::to_text`]'s) read back: `None`
    /// where it is not base64 or does not read ([`AnnouncerLog::unpack`]).
    pub fn read(text: &str) -> Option<AnnouncerLog> {
        if text.len() > MAX_PACKED.div_ceil(3) * 4 {
            return None;
        }
        AnnouncerLog::unpack(&base64_decode(text)?)
    }

    /// The takes its lines said, each of each line once, in the order
    /// first said.
    pub fn takes(&self) -> Vec<(&str, &TakeId)> {
        first_of_each(self.lines.iter().map(|l| (l.line.as_str(), &l.take)))
    }
}

/// Each of `items` once, in the order first given: a set looked at once
/// an item, so that a crafted log's many distinct takes cost as many
/// looks, not their square.
pub fn first_of_each<T: Eq + std::hash::Hash + Clone>(
    items: impl IntoIterator<Item = T>,
) -> Vec<T> {
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter(|t| seen.insert(t.clone()))
        .collect()
}

/// The base64 alphabet (RFC 4648, `ddi_platform::history`'s).
const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `bytes` in base64, padded: `ddi_platform::history::base64_encode`'s,
/// which `ddi_session`'s tests hold it to.
pub fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(BASE64[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// [`base64_encode`]'s text read back (padding optional), `None` where it
/// is not base64.
pub fn base64_decode(text: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = text
        .trim_end_matches('=')
        .bytes()
        .map(|c| BASE64.iter().position(|&d| d == c).map(|p| p as u8))
        .collect::<Option<_>>()?;
    if digits.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.chunks(4) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, d)| n | (u32::from(*d) << (18 - 6 * i)));
        for i in 0..chunk.len() - 1 {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
