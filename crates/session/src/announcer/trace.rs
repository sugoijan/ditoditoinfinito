//! The announcer's trace and what is speaking (plan `announcer-revamp`,
//! sections 2.9 and 2.11, built as step 1 of section 2.16 and taken over
//! by the director in step 2, round S2a): every moment the director
//! decided about leaves an entry, raised at, what it asked for and what
//! came of it (said, with its take, its sound and when its voice and its
//! sound end; waited behind a line, until when; cut by another, and how;
//! dropped, and why). One record: what the announcer's report said
//! ([`Trace::spoken`], [`Trace::ends`], [`Trace::dropped`],
//! [`Trace::missing`], [`Trace::absent`]) is read off it. It decides
//! nothing: the director does (`ddi_voice_director`, `super::Announcer`).
//!
//! The entry is the director core's ([`ddi_voice_director::Entry`])
//! as the game keeps it: its [`Class`], [`Sense`], [`Fate`] and
//! [`Reason`] as they are; its steps those the game's voice has (since
//! round S7a a pack's own class or sense too), a line said naming the shell's
//! sound ([`ddi_platform::SoundId`]) in place of the core's number; its
//! times on the audio clock (`at` when the moment was raised, the rest
//! when a line starts, is cut or is dropped); its `kind` the line the
//! moment asked for, by folder, as before.

use std::collections::VecDeque;

use ddi_platform::SoundId;
use ddi_voice_director::{About, Names, Place};
pub use ddi_voice_director::{Class, CutRule, Fate, Reason, Sense, Shape, Step};
use serde::Serialize;

/// How many entries a voice keeps: the last ones.
pub const TRACE_ENTRIES: usize = 256;

/// One moment's record.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    /// Its number in the voice's trace, from 0, never reused.
    pub id: usize,
    /// When it was raised (the audio clock's now as it was decided).
    pub at: f64,
    /// What it asked for: the line, by folder.
    pub kind: String,
    /// Its class and sense, the core's (the sense the one it was said
    /// with).
    pub class: Option<Class>,
    pub sense: Option<Sense>,
    /// The line said for it, after fallbacks, by folder.
    pub line: Option<String>,
    /// The latest it may start, where it has a deadline or a window.
    pub until: Option<f64>,
    /// What it is about (a judgment): none in the game yet.
    pub subject: Option<u32>,
    /// What happened to it, in order: the core's steps but
    /// [`Step::Raised`], a line said naming the shell's sound
    /// ([`SoundId`]) in place of the core's number, a drop at the audio
    /// clock's time.
    pub steps: Vec<Step>,
    pub fate: Fate,
    /// Where it was decided (its words say a moment not told there so):
    /// not in its serialized form, which is pinned.
    #[serde(skip)]
    pub place: Place,
    /// Its moment's kind, the core's, where the director decided it
    /// (its line may be another kind's: `knockout_standing` asks for the
    /// knockout mark's): its words take that kind's tags. Not in its
    /// serialized form, which is pinned.
    #[serde(skip)]
    pub moment: Option<String>,
}

/// Whether the announcer's report counted it among the lines passed over
/// (the old `Report::dropped`, now [`Trace::dropped`]): all but the
/// pack's lack, a sound not decoded and no room before the first note.
fn passed_over(r: &Reason) -> bool {
    !matches!(
        r,
        Reason::NoLine { .. } | Reason::NotDecoded { .. } | Reason::NoRoom { .. }
    )
}

/// The line last started or scheduled, or the one speaking at a time.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Speaking {
    /// Its entry in the trace.
    pub entry: usize,
    /// What its moment asked for, and the line said, by folder.
    pub kind: String,
    pub line: String,
    pub take: usize,
    /// The shell's handle for its sound ([`ddi_platform::AudioBackend::play_voice`]'s).
    pub sound: SoundId,
    pub start: f64,
    pub voiced_end: f64,
    pub sound_end: f64,
}

impl Speaking {
    /// Whether its voice (not its tail) is being said at `t`.
    pub fn voiced_at(&self, t: f64) -> bool {
        self.start <= t && t < self.voiced_end
    }
}

/// What the entries that left the ring counted, so that the report's
/// views stay whole.
#[derive(Clone, Debug, Default, PartialEq)]
struct Left {
    dropped: u32,
    missing: Vec<String>,
    absent: Vec<String>,
}

/// A voice's trace: the last [`TRACE_ENTRIES`] entries, and the line it
/// last started or scheduled.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    entries: VecDeque<Entry>,
    next: usize,
    left: Left,
    last: Option<Speaking>,
    /// A replay's stored takes replaced, each its line and its path
    /// ([`super::Mended`], round FD).
    pub(super) replaced: Vec<(String, String)>,
}

impl Trace {
    /// The entries it holds, oldest first.
    pub fn entries(&self) -> impl DoubleEndedIterator<Item = &Entry> {
        self.entries.iter()
    }

    /// Nothing was raised.
    pub fn is_empty(&self) -> bool {
        self.next == 0
    }

    /// The number the next entry will have.
    pub fn next_id(&self) -> usize {
        self.next
    }

    /// The entries from number `id` on (those it still holds).
    pub fn since(&self, id: usize) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(move |e| e.id >= id)
    }

    /// What entry `id` asked for, while it is held.
    pub fn kind_of(&self, id: usize) -> Option<String> {
        self.entries
            .iter()
            .rev()
            .find(|e| e.id == id)
            .map(|e| e.kind.clone())
    }

    /// The last decision: the newest entry.
    pub fn last_decision(&self) -> Option<&Entry> {
        self.entries.back()
    }

    /// The line last started or scheduled (it may start later, or have
    /// ended).
    pub fn now_speaking(&self) -> Option<&Speaking> {
        self.last.as_ref()
    }

    /// What is speaking at context time `t`: of the lines started by
    /// then whose sound has not ended (its tail included), the one
    /// started last (lines may play over each other).
    pub fn speaking_at(&self, t: f64) -> Option<Speaking> {
        self.entries
            .iter()
            .rev()
            .filter_map(|e| e.speaking())
            .filter(|s| s.start <= t && t < s.sound_end)
            .reduce(|a, b| if b.start > a.start { b } else { a })
    }

    /// The lines started or scheduled, by folder, and the context time
    /// each starts (one scheduled ahead and cut by a quit is listed), in
    /// the order they start (a remark held back by the spacing starts
    /// after lines raised after it).
    pub fn spoken(&self) -> Vec<(String, f64)> {
        self.said_in_order()
            .into_iter()
            .map(|s| (s.line, s.start))
            .collect()
    }

    /// For each line of [`Trace::spoken`], in its order, when its voice
    /// ends and when its sound does (context time): the voice counts it
    /// as said until the first (`super::voiced_length`), the sound plays
    /// on to the second.
    pub fn ends(&self) -> Vec<(f64, f64)> {
        self.said_in_order()
            .into_iter()
            .map(|s| (s.voiced_end, s.sound_end))
            .collect()
    }

    /// The lines started or scheduled, in the order they start (each
    /// with [`Trace::spoken`]'s folder and start and [`Trace::ends`]'
    /// ends).
    pub fn said_in_order(&self) -> Vec<Speaking> {
        let mut said: Vec<Speaking> = self.entries.iter().filter_map(|e| e.speaking()).collect();
        said.sort_by(|a, b| a.start.total_cmp(&b.start));
        said
    }

    /// Gated lines that came too soon after another (5.1 drops them), and
    /// a stage's lines passed over for one that mattered as much or more,
    /// for their deadline or window, for a battle line due over them, or
    /// for the outcome told elsewhere.
    pub fn dropped(&self) -> u32 {
        self.left.dropped
            + self
                .entries
                .iter()
                .filter(|e| e.dropped().is_some_and(passed_over))
                .count() as u32
    }

    /// A replay's stored takes gone or changed since its play, each its
    /// line and its path in the pack, in the order first said: another
    /// take of the line said in their place, or nothing where the line
    /// has none ([`super::Mended`], round FD, item 6).
    pub fn replaced(&self) -> &[(String, String)] {
        &self.replaced
    }

    /// Lines due that were being decoded but were not yet (the first line
    /// asked for, each once).
    pub fn missing(&self) -> Vec<String> {
        self.named(&self.left.missing, |r| {
            matches!(r, Reason::NotDecoded { .. })
        })
    }

    /// Lines due that the announcer has no sound for (the first line
    /// asked for, each once).
    pub fn absent(&self) -> Vec<String> {
        self.named(&self.left.absent, |r| matches!(r, Reason::NoLine { .. }))
    }

    fn named(&self, left: &[String], which: impl Fn(&Reason) -> bool) -> Vec<String> {
        let mut out = left.to_vec();
        for e in &self.entries {
            if e.dropped().is_some_and(&which) && !out.contains(&e.kind) {
                out.push(e.kind.clone());
            }
        }
        out
    }

    /// Keeps `entry` (numbered here), the oldest let go past
    /// [`TRACE_ENTRIES`] (what it counted kept), and a debug record of it
    /// (`ddi::announcer`). Its number.
    #[cfg(test)]
    pub(super) fn push(&mut self, mut entry: Entry) -> usize {
        entry.id = self.next;
        let id = entry.id;
        self.keep(entry);
        id
    }

    /// Entry `entry.id` as the director has it now: kept anew, or in place
    /// of what was kept of it where that changed (a debug record each
    /// time, `ddi::announcer`). One the ring let go is not kept again.
    pub(super) fn keep(&mut self, entry: Entry) {
        if entry.id < self.next {
            let Some(old) = self.entries.iter_mut().find(|e| e.id == entry.id) else {
                return;
            };
            if *old == entry {
                return;
            }
            *old = entry;
            let e = old.clone();
            self.noted(&e);
            self.started(&e);
            return;
        }
        self.next = entry.id + 1;
        self.started(&entry);
        self.noted(&entry);
        if self.entries.len() == TRACE_ENTRIES
            && let Some(old) = self.entries.pop_front()
            && let Some(r) = old.dropped()
        {
            if passed_over(r) {
                self.left.dropped += 1;
            }
            let list = match r {
                Reason::NotDecoded { .. } => Some(&mut self.left.missing),
                Reason::NoLine { .. } => Some(&mut self.left.absent),
                _ => None,
            };
            if let Some(list) = list
                && !list.contains(&old.kind)
            {
                list.push(old.kind);
            }
        }
        self.entries.push_back(entry);
    }

    /// The line last started follows `entry` where it started it (or is
    /// it, cut since).
    fn started(&mut self, entry: &Entry) {
        if let Some(s) = entry.speaking()
            && self
                .last
                .as_ref()
                .is_none_or(|l| l.entry == s.entry || s.start >= l.start)
        {
            self.last = Some(s);
        }
    }

    /// A debug record of `entry` as it is now.
    fn noted(&self, entry: &Entry) {
        ddi_log::debug!(
            target: "ddi::announcer",
            entry = %crate::said::trace_entry(self, entry),
            "an announcer's moment"
        );
    }
}

impl Entry {
    /// A moment raised at `at` asking for `kind` (a line's folder), its
    /// outcome still to come.
    pub fn raised(at: f64, kind: String) -> Entry {
        Entry {
            id: 0,
            at,
            kind,
            class: None,
            sense: None,
            line: None,
            until: None,
            subject: None,
            steps: Vec::new(),
            fate: Fate::Dropped,
            place: Place::Play,
            moment: None,
        }
    }

    /// Its line, where it was said: as [`Speaking`], its voice and its
    /// sound ending at its cut where one came (the cut's fade the sound's
    /// last).
    pub fn speaking(&self) -> Option<Speaking> {
        let cut = self.steps.iter().find_map(|s| match *s {
            Step::Cut { at, fade, .. } => Some((at, fade)),
            _ => None,
        });
        self.steps.iter().find_map(|s| match *s {
            Step::Said {
                at,
                take,
                voiced_end,
                sound_end,
                sound,
            } => Some(Speaking {
                entry: self.id,
                kind: self.kind.clone(),
                line: self.line.clone().unwrap_or_default(),
                take,
                sound: sound as SoundId,
                start: at,
                voiced_end: cut.map_or(voiced_end, |(c, _)| voiced_end.min(c.max(at))),
                sound_end: cut.map_or(sound_end, |(c, f)| sound_end.min(c.max(at) + f)),
            }),
            _ => None,
        })
    }

    /// Why it was dropped, where it was.
    pub fn dropped(&self) -> Option<&Reason> {
        self.steps.iter().find_map(|s| match s {
            Step::Dropped { reason, .. } => Some(reason),
            _ => None,
        })
    }

    /// The entry in a line of English, naming the entries it points at
    /// by number alone (the trace's own, [`Trace::words`], names them
    /// by their lines too): its number, when it was raised, the line
    /// asked for, then each step in the director's words
    /// ([`ddi_voice_director::sentences`], one set of words with the
    /// study's since round EA, B4). Lines by folder (as
    /// `ddi_ui::said::line` names them), times in context seconds.
    pub fn words(&self) -> String {
        self.words_named(&Alone)
    }

    fn words_named(&self, names: &dyn Names) -> String {
        let mut out = format!("#{} at {:.3} {}", self.id, self.at, line(&self.kind));
        if let Some(until) = self.until {
            out.push_str(&format!(" (until {until:.3})"));
        }
        // Its kind's tags: its moment's kind where the director decided
        // it (a `knockout_standing` asks for the mark's line and is no
        // `end_mark`), else by its kind's id where its line has one (the
        // director's own moments with no line are named by it already).
        let kind: &str = match (&self.moment, ddi_library::announcer::Line::parse(&self.kind)) {
            (Some(kind), _) => kind,
            (None, Some(l)) => super::moments::kind(l),
            (None, None) => &self.kind,
        };
        let about = About {
            tags: super::rules().kind(kind).map_or(&[], |k| &k.tags),
            class: self.class,
            until: self.until,
            line: self.line.as_deref(),
            steps: &self.steps,
        };
        let sentences = ddi_voice_director::sentences(&about, names, self.place);
        for (i, s) in sentences.iter().enumerate() {
            out.push_str(if i == 0 { ": " } else { " " });
            out.push_str(s);
        }
        out
    }
}

/// A folder by its line, as a record may carry it; a moment of the
/// director's own with no line (a battle line due ahead) by its kind's
/// name.
fn line(f: &str) -> String {
    if super::rules().kind(f).is_some() {
        f.to_string()
    } else {
        ddi_ui::said::line(f).as_str().to_string()
    }
}

/// Names for an entry alone: the entries it points at by number.
struct Alone;

impl Names for Alone {
    fn entry(&self, id: usize) -> String {
        format!("#{id}")
    }

    fn class(&self, _id: usize) -> &'static str {
        "unknown"
    }

    fn line(&self, folder: &str) -> String {
        format!("{:?}", line(folder))
    }

    fn sound(&self, sound: usize) -> Option<String> {
        Some(format!("sound {sound}"))
    }
}

/// Names for an entry of a trace: the entries it points at by number
/// and line, where the trace still holds them.
struct Named<'a>(&'a Trace);

impl Names for Named<'_> {
    fn entry(&self, id: usize) -> String {
        match self.0.entries().find(|e| e.id == id) {
            Some(e) => format!("#{id} {}", line(&e.kind)),
            None => format!("#{id}"),
        }
    }

    fn class(&self, id: usize) -> &'static str {
        self.0
            .entries()
            .find(|e| e.id == id)
            .and_then(|e| e.class)
            .map_or("unknown", Class::name)
    }

    fn line(&self, folder: &str) -> String {
        format!("{:?}", line(folder))
    }

    fn sound(&self, sound: usize) -> Option<String> {
        Some(format!("sound {sound}"))
    }
}

impl Trace {
    /// Entry `e` in a line of English ([`Entry::words`]), the entries it
    /// points at named by their lines where this trace holds them: the
    /// debug overlay's, desktop's record's, the golden traces'.
    pub fn words(&self, e: &Entry) -> String {
        e.words_named(&Named(self))
    }
}

#[cfg(test)]
mod tests;
