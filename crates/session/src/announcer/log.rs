//! The announcer log (plan `announcer-revamp`, section 2.22, decided
//! 2026-12-15; round S2c): what a kept play's announcer saw and said, kept
//! with the play (`ddi_ui::state::history::PlayRecord::announcer`, packed
//! as below, in base64), so that its replay says the same lines, whatever
//! the director decides by then ("storing the events allows the logic to
//! evolve over time while keeping past plays unchanged").
//!
//! [`AnnouncerLog`] holds its form's version, the play's own seed for its
//! takes (the play's [`super::Bags`] were made from it), the director's
//! rules' name, the announcer (its id, and what it was resolved with:
//! its languages and the tags left out), every moment the director saw
//! ([`LogMoment`]) and every line started ([`LogLine`]: its moment, the
//! line said, its take by path in the pack and a content hash of its
//! bytes, when it started and where it was cut). Times are song seconds
//! on the music's timeline (the second of the song heard with it, as the
//! input log's edges are judged), to the microsecond, so a replay places
//! them on its own clock. The results' lines are not in it: the play is
//! kept before they are said.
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
//!             a byte: 0 not cut, 1 cut, then signed varint cut − start (µs), varint fade (µs))
//! ```
//!
//! Read leniently ([`AnnouncerLog::read`]): a log of a version this build
//! does not know, or one that does not read whole (cut short, a number
//! past its table, text that is not UTF-8, a string over [`MAX_STRING`],
//! a take's path out of its pack, bytes left over), is no log,
//! and the play is replayed as one kept before the log was.

use ddi_library::path::RelPath;
use ddi_voice_director::{Class, Sense};
use serde::Serialize;

/// The packed form's version: raised when its form changes; a reader
/// keeps reading every past one and reads one it does not know as none.
pub const LOG_VERSION: u32 = 1;

/// The largest packed log read, bytes (a damaged record's is not): a
/// play's is a few thousand.
pub const MAX_PACKED: usize = 1 << 18;

/// The longest string read, bytes: each use of one copies it, so a log
/// made to (a record imported from elsewhere) could name a long one many
/// times over and fill the memory.
pub const MAX_STRING: usize = 1 << 10;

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
            hash: ddi_chart::digest::fnv1a_128(bytes),
        }
    }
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
/// `.` or empty part (a shell reads it as named).
fn within(path: &str) -> bool {
    RelPath::new(path)
        .normalize()
        .is_some_and(|p| !p.as_str().is_empty() && p.as_str() == path)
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
        }
    }

    /// Its packed form.
    pub fn pack(&self) -> Vec<u8> {
        let mut t = Table::default();
        let rules = t.of(&self.rules);
        let id = t.of(&self.announcer.id);
        let choice = t.of(&self.announcer.choice);
        // The takes, each once.
        let mut takes: Vec<&TakeId> = Vec::new();
        let mut take_of = Vec::with_capacity(self.lines.len());
        for l in &self.lines {
            let i = match takes.iter().position(|&k| *k == l.take) {
                Some(i) => i,
                None => {
                    takes.push(&l.take);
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
        for (l, take) in self.lines.iter().zip(take_of) {
            varint(&mut body, u64::from(l.moment));
            varint(&mut body, t.of(&l.line));
            varint(&mut body, take);
            let from = self.moments.get(l.moment as usize).map_or(0, |m| us(m.at));
            let start = us(l.start);
            signed(&mut body, start - from);
            match l.cut {
                None => body.push(0),
                Some(c) => {
                    body.push(1);
                    signed(&mut body, us(c.at) - start);
                    varint(&mut body, us(c.fade).max(0) as u64);
                }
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
    /// know or one that does not read whole.
    pub fn unpack(bytes: &[u8]) -> Option<AnnouncerLog> {
        if bytes.len() > MAX_PACKED {
            return None;
        }
        let mut r = Reader { bytes, at: 0 };
        let version = u32::try_from(r.varint()?).ok()?;
        if version != LOG_VERSION {
            return None;
        }
        let seed = u64::from_le_bytes(r.take(8)?.try_into().ok()?);
        let n = r.count()?;
        let mut strings = Vec::with_capacity(n);
        for _ in 0..n {
            let len = r.count().filter(|&len| len <= MAX_STRING)?;
            strings.push(std::str::from_utf8(r.take(len)?).ok()?.to_string());
        }
        let s = |r: &mut Reader| r.index(strings.len()).map(|i| strings[i].clone());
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
            let take = takes.get(r.index(takes.len())?)?.clone();
            let start = ats[moment].checked_add(r.signed()?)?;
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
                cut,
            });
        }
        (r.at == bytes.len()).then_some(AnnouncerLog {
            version,
            seed,
            rules,
            announcer,
            moments,
            lines,
        })
    }

    /// Its packed form in base64, as a record keeps it
    /// (`PlayRecord::announcer`).
    pub fn to_text(&self) -> String {
        ddi_platform::history::base64_encode(&self.pack())
    }

    /// A record's log ([`AnnouncerLog::to_text`]'s) read back: `None`
    /// where it is not base64 or does not read ([`AnnouncerLog::unpack`]).
    pub fn read(text: &str) -> Option<AnnouncerLog> {
        if text.len() > MAX_PACKED.div_ceil(3) * 4 {
            return None;
        }
        AnnouncerLog::unpack(&ddi_platform::history::base64_decode(text).ok()?)
    }

    /// The takes its lines said, each of each line once, in the order
    /// first said.
    pub fn takes(&self) -> Vec<(&str, &TakeId)> {
        let mut out: Vec<(&str, &TakeId)> = Vec::new();
        for l in &self.lines {
            if !out.iter().any(|(line, t)| *line == l.line && **t == l.take) {
                out.push((&l.line, &l.take));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests;
