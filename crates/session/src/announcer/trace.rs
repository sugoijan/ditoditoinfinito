//! The announcer's trace and what is speaking (plan `announcer-revamp`,
//! sections 2.9 and 2.11, built as step 1 of section 2.16): every moment
//! the announcer decided about leaves an entry, raised at, what it asked
//! for and what came of it (said, with its take, its sound and when its
//! voice and its sound end; waited behind a line, until when; dropped,
//! and why). One record: what the announcer's report said
//! ([`Trace::spoken`], [`Trace::ends`], [`Trace::dropped`],
//! [`Trace::missing`], [`Trace::absent`]) is read off it. It decides
//! nothing: the rules of what is said are `super`'s, unchanged.
//!
//! The entry's form is the director core's where today's announcer knows
//! the same thing (`ddi_voice_director`: its [`Class`], [`Sense`] and
//! [`Fate`] as they are; the steps and the reasons under the core's names
//! and fields), so step 2 keeps the record's shape. Where the core's
//! types do not fit today's announcer they are this module's own, and
//! step 2 converts them: a battle stage ranks by a priority, not a class
//! ([`Reason::Outranked`]); a waited line may have no line ahead of it in
//! the trace ([`Step::Waited`], [`Reason::WindowPassed`]); a line not
//! decoded yet, no room before the first note, a battle line due over a
//! line and the stage's outcome told elsewhere are reasons the core does
//! not have. Today's moments have no class or
//! sense (`None`) and no subject, and are named by the line they ask for.

use std::collections::VecDeque;

use ddi_platform::SoundId;
pub use ddi_voice_director::{Class, Fate, Sense};
use serde::Serialize;

/// How many entries a voice keeps: the last ones.
pub const TRACE_ENTRIES: usize = 256;

/// The name the shared gap between gated lines goes by in a
/// [`Reason::Cooldown`] (`COMBO_GAP`, `COMMENT_GAP`: one clock).
pub const SHARED_GAP: &str = "shared gap";

/// One moment's record.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    /// Its number in the voice's trace, from 0, never reused.
    pub id: usize,
    /// When it was raised (the audio clock's now as it was decided).
    pub at: f64,
    /// What it asked for: the first line it tried, by folder (today's
    /// moments are named by their line).
    pub kind: String,
    /// Its class and sense: none today (the announcer has neither).
    pub class: Option<Class>,
    pub sense: Option<Sense>,
    /// Its battle priority in a stage
    /// (`super::battle::VoicePolicy::priority`; the combo and end lines'
    /// `COMBO_PRIORITY`), where today's announcer ranks it.
    pub priority: Option<u8>,
    /// The line said for it, after fallbacks, by folder.
    pub line: Option<String>,
    /// The latest it may start, where it has a deadline or a window.
    pub until: Option<f64>,
    /// What it is about (a judgment): none today.
    pub subject: Option<u32>,
    pub steps: Vec<Step>,
    pub fate: Fate,
}

/// What happened to a moment, in order.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    /// The line it asked for had no sound; said with a later one (a
    /// fallback, or the next of the results' lines in their order).
    FellBack {
        wanted: String,
        said: String,
    },
    /// Queued behind entry `behind` (`None`: a line the trace no longer
    /// holds, or none), from `at`, its window or deadline `until`.
    Waited {
        at: f64,
        behind: Option<usize>,
        until: Option<f64>,
    },
    /// Started (or scheduled) at `at`: take `take` of its line (its place
    /// among the sounds of the line asked for), the shell's `sound`, its
    /// voice ending at `voiced_end`, its sound at `sound_end`.
    Said {
        at: f64,
        take: usize,
        voiced_end: f64,
        sound_end: f64,
        sound: SoundId,
    },
    Dropped {
        at: f64,
        reason: Reason,
    },
}

/// Why a moment was not said. Those today's announcer never gives
/// ([`Reason::NotHere`], [`Reason::ToldBy`]) are kept for the director.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Reason {
    /// The shared gap since the last gated line ([`SHARED_GAP`]) runs
    /// until `until` (counted as the gap is: the frames' host seconds,
    /// each at most a quarter second, from the moment on).
    Cooldown { family: String, until: f64 },
    /// In a stage, a line speaking (entry `by`) of this priority or more.
    Outranked { by: Option<usize>, priority: u8 },
    /// It could not start before `until` (its deadline or window): the
    /// voice was free at `free_at`, behind entry `behind`.
    WindowPassed {
        until: f64,
        free_at: f64,
        behind: Option<usize>,
    },
    /// In a stage, a battle line due at `due` (a step's) while it would
    /// speak.
    DueOver { due: f64 },
    /// In a stage, the outcome for the player said by entry `by`, or
    /// (`None`) to be said by the stage's results.
    OutcomeTold { by: Option<usize> },
    /// No room before the first note: it would have to start before
    /// `start` to end by `by`, or after the line before it.
    NoRoom { start: f64, by: f64 },
    /// No sound of any of `tried` (and their fallbacks) in the pack.
    NoLine { tried: Vec<String> },
    /// Its sound was being decoded and was not yet.
    NotDecoded { tried: Vec<String> },
    /// Not for this purpose (a replay's, a stage's).
    NotHere,
    /// The same moment was told by entry `by`.
    ToldBy { by: usize },
}

impl Reason {
    /// Whether the announcer's report counted it among the lines passed
    /// over (the old `Report::dropped`, now [`Trace::dropped`]): all but
    /// the pack's lack, a sound not decoded and no room before the first
    /// note.
    fn passed_over(&self) -> bool {
        !matches!(
            self,
            Reason::NoLine { .. } | Reason::NotDecoded { .. } | Reason::NoRoom { .. }
        )
    }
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
        self.entries.iter().rev().find_map(|e| {
            let s = e.speaking()?;
            (s.start <= t && t < s.sound_end).then_some(s)
        })
    }

    /// The lines started or scheduled, by folder, and the context time
    /// each starts (one scheduled ahead and cut by a quit is listed).
    pub fn spoken(&self) -> Vec<(String, f64)> {
        self.entries
            .iter()
            .filter_map(|e| e.speaking().map(|s| (s.line, s.start)))
            .collect()
    }

    /// For each line of [`Trace::spoken`], in its order, when its voice
    /// ends and when its sound does (context time): the voice counts it
    /// as said until the first (`super::voiced_length`), the sound plays
    /// on to the second.
    pub fn ends(&self) -> Vec<(f64, f64)> {
        self.entries
            .iter()
            .filter_map(|e| e.speaking().map(|s| (s.voiced_end, s.sound_end)))
            .collect()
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
                .filter(|e| e.dropped().is_some_and(Reason::passed_over))
                .count() as u32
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
    pub(super) fn push(&mut self, mut entry: Entry) -> usize {
        let id = self.next;
        entry.id = id;
        self.next += 1;
        if let Some(s) = entry.speaking() {
            self.last = Some(s);
        }
        ddi_log::debug!(
            target: "ddi::announcer",
            entry = %crate::said::trace_entry(&entry),
            "an announcer's moment"
        );
        if self.entries.len() == TRACE_ENTRIES
            && let Some(old) = self.entries.pop_front()
            && let Some(r) = old.dropped()
        {
            if r.passed_over() {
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
        id
    }
}

impl Entry {
    /// A moment raised at `at` asking for `kind` (a line's folder), its
    /// outcome still to come.
    pub(super) fn raised(at: f64, kind: String) -> Entry {
        Entry {
            id: 0,
            at,
            kind,
            class: None,
            sense: None,
            priority: None,
            line: None,
            until: None,
            subject: None,
            steps: Vec::new(),
            fate: Fate::Dropped,
        }
    }

    /// Its line, where it was said: as [`Speaking`].
    pub fn speaking(&self) -> Option<Speaking> {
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
                sound,
                start: at,
                voiced_end,
                sound_end,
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

    /// The entry in a line of English (the debug overlay's, desktop's
    /// record's, the golden traces'): its number, when it was raised, the
    /// line asked for, then each step. Lines by folder (as
    /// `ddi_ui::said::line` names them), times in context seconds.
    pub fn words(&self) -> String {
        let line = |f: &str| ddi_ui::said::line(f).as_str().to_string();
        let lines = |fs: &[String]| fs.iter().map(|f| line(f)).collect::<Vec<_>>().join(", ");
        let entry = |by: &Option<usize>| match by {
            Some(id) => format!("#{id}"),
            None => "a line".into(),
        };
        let mut out = format!("#{} at {:.3} {}", self.id, self.at, line(&self.kind));
        if let Some(p) = self.priority {
            out.push_str(&format!(" (priority {p})"));
        }
        if let Some(until) = self.until {
            out.push_str(&format!(" (until {until:.3})"));
        }
        for step in &self.steps {
            out.push_str(": ");
            out.push_str(&match step {
                Step::FellBack { wanted, said } => {
                    format!("{} not there, {} instead", line(wanted), line(said))
                }
                Step::Waited { at, behind, until } => format!(
                    "waited from {at:.3} behind {}{}",
                    entry(behind),
                    until.map_or(String::new(), |u| format!(" until {u:.3} at most"))
                ),
                Step::Said {
                    at,
                    take,
                    voiced_end,
                    sound_end,
                    sound,
                } => format!(
                    "said at {at:.3} (take {take}, sound {sound}), voiced to {voiced_end:.3}, sound to {sound_end:.3}"
                ),
                Step::Dropped { at, reason } => format!(
                    "dropped at {at:.3}: {}",
                    match reason {
                        Reason::Cooldown { family, until } => {
                            format!("{family} until {until:.3}")
                        }
                        Reason::Outranked { by, priority } => {
                            format!("{} of priority {priority} speaking", entry(by))
                        }
                        Reason::WindowPassed {
                            until,
                            free_at,
                            behind,
                        } => format!(
                            "the voice free at {free_at:.3} behind {}, past {until:.3}",
                            entry(behind)
                        ),
                        Reason::DueOver { due } => {
                            format!("a battle line due at {due:.3} over it")
                        }
                        Reason::OutcomeTold { by: Some(by) } => {
                            format!("the outcome told by #{by}")
                        }
                        Reason::OutcomeTold { by: None } => {
                            "the outcome to be told by the results".into()
                        }
                        Reason::NoRoom { start, by } => {
                            format!("no room from {start:.3} to end by {by:.3}")
                        }
                        Reason::NoLine { tried } => format!("no sound of {}", lines(tried)),
                        Reason::NotDecoded { tried } => {
                            format!("not decoded yet: {}", lines(tried))
                        }
                        Reason::NotHere => "not for this purpose".into(),
                        Reason::ToldBy { by } => format!("told by #{by}"),
                    }
                ),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests;
