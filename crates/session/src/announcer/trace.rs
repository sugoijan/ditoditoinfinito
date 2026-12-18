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
pub use ddi_voice_director::{Class, CutRule, Fate, Reason, Sense, Shape};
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
    pub steps: Vec<Step>,
    pub fate: Fate,
}

/// What happened to a moment, in order.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    /// The pack's class for its line, lower than its moment's, taken in
    /// its place (`pack:line`, round S7a; O16).
    Lowered {
        from: Class,
        to: Class,
    },
    /// The pack's class, higher than its moment's, taken in its place.
    ClassRaised {
        from: Class,
        to: Class,
    },
    /// The take said has a sense of the pack's in place of the moment's
    /// (round S7a; O3): `take` its own, else its line's.
    SenseSet {
        from: Sense,
        to: Sense,
        take: bool,
    },
    /// The line it asked for had no sound; said with a fallback.
    FellBack {
        wanted: String,
        said: String,
    },
    /// Queued behind entry `behind` from `at`, its window or deadline
    /// `until`.
    Waited {
        at: f64,
        behind: usize,
        until: Option<f64>,
    },
    /// A remark held back from `at` by the director's spacing (round
    /// S2d): `why`, looked at again at `until`.
    Held {
        at: f64,
        why: ddi_voice_director::Hold,
        until: f64,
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
    /// Cut at `at` by entry `by` under `rule`: faded out over `fade`
    /// seconds along `shape` ([`ddi_platform::AudioBackend::stop`]), the
    /// next line starting at `next`.
    Cut {
        at: f64,
        by: usize,
        fade: f64,
        shape: Shape,
        rule: CutRule,
        next: f64,
    },
    Dropped {
        at: f64,
        reason: Reason,
    },
    /// Known to the director, never said itself (a press that skipped
    /// the results' reveal, a step's line due).
    Noted {
        at: f64,
    },
    /// A retort decided at `at` lets the praise be heard first (round
    /// S3c): it cuts in at `until`.
    Heard {
        at: f64,
        until: f64,
    },
}

/// A sense in a sentence.
fn sense_name(s: Sense) -> &'static str {
    match s {
        Sense::Praise => "praise",
        Sense::BadNews => "bad news",
        Sense::Neutral => "neutral",
    }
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
        self.in_order()
            .into_iter()
            .map(|s| (s.line, s.start))
            .collect()
    }

    /// For each line of [`Trace::spoken`], in its order, when its voice
    /// ends and when its sound does (context time): the voice counts it
    /// as said until the first (`super::voiced_length`), the sound plays
    /// on to the second.
    pub fn ends(&self) -> Vec<(f64, f64)> {
        self.in_order()
            .into_iter()
            .map(|s| (s.voiced_end, s.sound_end))
            .collect()
    }

    /// The lines started or scheduled, in the order they start.
    fn in_order(&self) -> Vec<Speaking> {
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
            entry = %crate::said::trace_entry(entry),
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
                sound,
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

    /// The entry in a line of English (the debug overlay's, desktop's
    /// record's, the golden traces'): its number, when it was raised, the
    /// line asked for, then each step. Lines by folder (as
    /// `ddi_ui::said::line` names them), times in context seconds.
    pub fn words(&self) -> String {
        // A folder by its line; a moment of the director's own with no
        // line (a battle line due ahead) by its kind's name.
        let line = |f: &str| {
            if super::rules().kind(f).is_some() {
                f.to_string()
            } else {
                ddi_ui::said::line(f).as_str().to_string()
            }
        };
        let lines = |fs: &[String]| fs.iter().map(|f| line(f)).collect::<Vec<_>>().join(", ");
        let mut out = format!("#{} at {:.3} {}", self.id, self.at, line(&self.kind));
        if let Some(until) = self.until {
            out.push_str(&format!(" (until {until:.3})"));
        }
        for step in &self.steps {
            out.push_str(": ");
            out.push_str(&match step {
                Step::Lowered { from, to } => format!(
                    "the pack's {} line, not {}",
                    to.name().to_lowercase(),
                    from.name().to_lowercase()
                ),
                Step::ClassRaised { from, to } => format!(
                    "raised by the pack to {}, from {}",
                    to.name().to_lowercase(),
                    from.name().to_lowercase()
                ),
                Step::SenseSet { from, to, take } => format!(
                    "said as {} by the pack's {}, not {}",
                    sense_name(*to),
                    if *take { "take" } else { "line" },
                    sense_name(*from)
                ),
                Step::FellBack { wanted, said } => {
                    format!("{} not there, {} instead", line(wanted), line(said))
                }
                Step::Waited { at, behind, until } => format!(
                    "waited from {at:.3} behind #{behind}{}",
                    until.map_or(String::new(), |u| format!(" until {u:.3} at most"))
                ),
                Step::Held { at, why, until } => format!(
                    "held from {at:.3} for {} until {until:.3}",
                    held(why)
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
                Step::Cut {
                    at,
                    by,
                    fade,
                    rule,
                    ..
                } => format!(
                    "cut at {at:.3} by #{by} ({}), faded over {:.0} ms",
                    cut_rule(*rule),
                    fade * 1000.0
                ),
                Step::Noted { at } => format!("noted at {at:.3}"),
                Step::Heard { at, until } => {
                    format!("decided at {at:.3}, the praise heard until {until:.3}")
                }
                Step::Dropped { at, reason } => format!(
                    "dropped at {at:.3}: {}",
                    match reason {
                        Reason::Cooldown { family, until } => {
                            format!("{family} until {until:.3}")
                        }
                        Reason::Outranked { by, class } => {
                            format!("#{by}, {} line, speaking", class.name().to_lowercase())
                        }
                        Reason::WindowPassed {
                            until,
                            free_at,
                            behind,
                        } => format!(
                            "the voice free at {free_at:.3} behind #{behind}, past {until:.3}"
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
                        Reason::Late { until } => {
                            format!("its latest start {until:.3} already past")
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
                        Reason::UnknownKind => "a moment the rules do not know".into(),
                        Reason::Stopped { by } => format!("stopped by #{by}"),
                        Reason::Skipped { by } => format!("the reveal skipped by #{by}"),
                        Reason::Silenced { by } => format!("Settings over the results, #{by}"),
                        Reason::BehindEndLine { by, left } => {
                            format!("#{by}, the play's end line, had {left:.3} s left")
                        }
                        Reason::EndLineCut { by } => {
                            format!("the play's end line cut by #{by}")
                        }
                        Reason::ResultsFull { most } => {
                            format!("{most} results lines already")
                        }
                        Reason::NoTime { by, voiced } => {
                            format!("its {voiced:.3} s could not end by {by:.3}")
                        }
                        Reason::Replaced { by } => format!("held, its place taken by #{by}"),
                        Reason::HeldAtEnd { by } => format!("still held at the end, #{by}"),
                        Reason::PraiseTaken { by } => {
                            format!("#{by} took the praise first")
                        }
                    }
                ),
            });
        }
        out
    }
}

/// What held a remark back, in a few words.
fn held(why: &ddi_voice_director::Hold) -> String {
    use ddi_voice_director::Hold;
    match why {
        Hold::Start { from } => format!("the play's start, its remarks from {from:.3}"),
        Hold::AfterLine { by, end } => format!("the space after #{by}, voiced to {end:.3}"),
        Hold::Between { by, at, changed } => format!(
            "the space after the remark #{by} at {at:.3}{}",
            if *changed { ", another state" } else { "" }
        ),
        Hold::Ahead { line, at } => format!("{line} expected at {at:.3}"),
        Hold::Unsettled { since } => {
            format!("the evaluation's last bar not agreeing with it since {since:.3}")
        }
    }
}

/// A cut's rule, in a few words.
fn cut_rule(rule: CutRule) -> &'static str {
    match rule {
        CutRule::Table => "the class table",
        CutRule::HigherOrder => "a higher order",
        CutRule::BattleOverMilestone => "a battle line over a milestone",
        CutRule::CommentOverIntro => "the comment over the intro",
        CutRule::Retort => "the retort",
        CutRule::Stop => "a stop",
        CutRule::Skip => "the reveal skipped",
        CutRule::Covered => "Settings over the results",
        CutRule::EndLine => "a results line over the end line",
        CutRule::Replayed => "where the kept play cut it",
    }
}

#[cfg(test)]
mod tests;
