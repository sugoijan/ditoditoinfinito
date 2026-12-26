//! The director: one voice's decisions, moment by moment ([`Director`]),
//! and its run over a whole list of moments ([`run`], the study's).

use crate::rules::{
    Action, AfterSkip, Class, Cut, EndLine, Group, Kind, PackClass, PackSense, Rules, Sense, Shape,
    Tag,
};
use crate::{
    Command, Cooldown, CutRule, Entry, Facts, Fading, Fate, Hold, MIN_FADE, Moment, Pack, PackLine,
    Place, Reason, RetortState, Run, Speaking, State, Step, Waiting,
};
use std::collections::{BTreeMap, VecDeque};

/// Runs the director of `place` over `moments` (in any order: taken by
/// time, those of one instant as one frame).
///
/// A moment with a place of its own moves the director there from its
/// instant on ([`Moment::place`]): one voice going on from a play into
/// its results. One at a time that is no time (not finite) is left out
/// (review 5, F4).
pub fn run(rules: &Rules, pack: &Pack, place: Place, moments: &[Moment]) -> Run {
    let mut lines = PackLines::new(pack);
    let mut d = Director::new(rules, place);
    d.keep_states = true;
    let mut order: Vec<usize> = (0..moments.len())
        .filter(|&i| moments[i].at.is_finite())
        .collect();
    order.sort_by(|&a, &b| moments[a].at.total_cmp(&moments[b].at).then(a.cmp(&b)));
    let mut i = 0;
    while i < order.len() {
        let t = moments[order[i]].at;
        let mut j = i;
        while j < order.len() && moments[order[j]].at == t {
            j += 1;
        }
        d.advance(t, &mut lines);
        d.frame_of(t, &order[i..j], moments, true, &mut lines);
        i = j;
    }
    d.advance(f64::INFINITY, &mut lines);
    d.finish()
}

/// Whether a voice has a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Has {
    /// A take of it can be said now.
    Yes,
    /// It is the pack's, its sounds not decoded yet.
    Decoding,
    /// The pack lacks it.
    No,
}

/// One take as the director needs it.
#[derive(Clone, Debug, PartialEq)]
pub struct TakeInfo {
    /// Its place among the line's takes (the trace's).
    pub take: usize,
    /// Its file in the pack, where the voice names one.
    pub file: Option<String>,
    /// Its whole length and its voiced length (less its tail), seconds.
    pub length: f64,
    pub voiced: f64,
    /// A sense the pack gives the take itself (O3).
    pub sense: Option<Sense>,
}

/// A voice's lines as the director asks after them: the study's pack
/// ([`PackLines`]) or the game's decoded sounds. Which take is said next
/// is the voice's own choice (the study's in turn, the game's from its
/// shuffle); `said` is how many times the director has said the line.
/// `facts`: what the moment the line is asked for knows, for a take's
/// conditions (a pack's `when`, round S7a): a take whose conditions they
/// do not meet is not said, and a line with no take left is not had.
pub trait Lines {
    fn has(&self, line: &str, facts: &Facts) -> Has;
    /// The lines said in its place, in order, where the voice lacks it.
    fn fallbacks(&self, line: &str) -> Vec<String>;
    /// A class the pack gives the line (O16).
    fn class(&self, _line: &str) -> Option<Class> {
        None
    }
    /// A sense the pack gives every take of the line (O3).
    fn sense(&self, _line: &str) -> Option<Sense> {
        None
    }
    /// The take the line would be said with next.
    fn peek(&self, line: &str, said: usize, facts: &Facts) -> Option<TakeInfo>;
    /// That take, said now: the voice moves on to its next.
    fn take(&mut self, line: &str, said: usize, facts: &Facts) -> Option<TakeInfo>;
}

/// A [`Pack`]'s lines: each line's takes in turn, as the game's voice
/// takes them (review 5, S4): from the one after the take said last of
/// the line, the first whose conditions the moment meets, past one of
/// the file said last (of any line) where another meets them.
pub struct PackLines<'a> {
    pack: &'a Pack,
    lines: BTreeMap<&'a str, &'a PackLine>,
    /// Each line's next take, unwrapped (the game's `Voice::cursor`).
    cursor: BTreeMap<String, usize>,
    /// The file said last.
    last: Option<String>,
}

impl<'a> PackLines<'a> {
    pub fn new(pack: &'a Pack) -> PackLines<'a> {
        let lines = pack
            .lines
            .iter()
            .filter(|l| !l.takes.is_empty())
            .map(|l| (l.id.as_str(), l))
            .collect();
        PackLines {
            pack,
            lines,
            cursor: BTreeMap::new(),
            last: None,
        }
    }
}

impl PackLines<'_> {
    /// Whether a take of `line` meets `facts`.
    fn has_for(&self, line: &str, facts: &Facts) -> bool {
        self.lines.get(line).is_some_and(|l| {
            l.takes
                .iter()
                .any(|t| t.when.as_ref().is_none_or(|w| w.holds(facts)))
        })
    }

    /// The take `line` says next for a moment that knows `facts`,
    /// unwrapped (the game's `Voice::pick_given`).
    fn pick(&self, line: &str, facts: &Facts) -> Option<usize> {
        let l = self.lines.get(line)?;
        let n = l.takes.len();
        let next = self.cursor.get(line).copied().unwrap_or(0);
        let tk = |skip: usize| &l.takes[(next + skip) % n];
        let meets = |skip: usize| tk(skip).when.as_ref().is_none_or(|w| w.holds(facts));
        let first = (0..n).find(|&skip| meets(skip))?;
        if self.last.is_some() {
            for skip in first..n {
                if meets(skip) && tk(skip).file != self.last {
                    return Some(next + skip);
                }
            }
        }
        Some(next + first)
    }

    fn info(&self, line: &str, at: usize) -> Option<TakeInfo> {
        let l = self.lines.get(line)?;
        let take = at % l.takes.len();
        let tk = &l.takes[take];
        Some(TakeInfo {
            take,
            file: tk.file.clone(),
            length: tk.length,
            voiced: tk.voiced,
            sense: tk.sense,
        })
    }
}

impl Lines for PackLines<'_> {
    fn has(&self, line: &str, facts: &Facts) -> Has {
        if self.has_for(line, facts) {
            Has::Yes
        } else {
            Has::No
        }
    }

    fn fallbacks(&self, line: &str) -> Vec<String> {
        self.pack.fallbacks.get(line).cloned().unwrap_or_default()
    }

    fn class(&self, line: &str) -> Option<Class> {
        self.lines.get(line).and_then(|l| l.class)
    }

    fn sense(&self, line: &str) -> Option<Sense> {
        self.lines.get(line).and_then(|l| l.sense)
    }

    fn peek(&self, line: &str, _said: usize, facts: &Facts) -> Option<TakeInfo> {
        self.info(line, self.pick(line, facts)?)
    }

    fn take(&mut self, line: &str, _said: usize, facts: &Facts) -> Option<TakeInfo> {
        let at = self.pick(line, facts)?;
        let tk = self.info(line, at)?;
        self.cursor.insert(line.to_string(), at + 1);
        self.last = tk.file.clone();
        Some(tk)
    }
}

/// The trace kept: entries numbered from `first`, the older let go
/// ([`Director::trim`]).
#[derive(Clone, Debug, Default)]
struct Book {
    first: usize,
    entries: VecDeque<Entry>,
}

impl Book {
    fn len(&self) -> usize {
        self.first + self.entries.len()
    }

    fn push(&mut self, e: Entry) {
        self.entries.push_back(e);
    }

    fn get(&self, id: usize) -> Option<&Entry> {
        id.checked_sub(self.first).and_then(|i| self.entries.get(i))
    }
}

impl std::ops::Index<usize> for Book {
    type Output = Entry;
    fn index(&self, id: usize) -> &Entry {
        &self.entries[id - self.first]
    }
}

impl std::ops::IndexMut<usize> for Book {
    fn index_mut(&mut self, id: usize) -> &mut Entry {
        &mut self.entries[id - self.first]
    }
}

/// The most lines said before the one said last a director keeps while
/// time is run on ahead ([`Director::flush`]).
const BEFORE: usize = 8;

/// The line said last, while its sound lasts.
#[derive(Clone, Debug)]
struct Now {
    entry: usize,
    sound: usize,
    class: Class,
    order: u8,
    sense: Sense,
    kind: String,
    line: String,
    start: f64,
    voiced_end: f64,
    sound_end: f64,
    /// Its voice is over and the director has said so.
    freed: bool,
    milestone: bool,
    intro: bool,
    battle: bool,
    /// A play's end line (D2).
    end: bool,
}

/// A retort waiting for the praise it answers to be heard (round S3c):
/// entry `entry`, cutting entry `praise` at `at`.
#[derive(Clone, Copy, Debug)]
struct RetortWait {
    entry: usize,
    praise: usize,
    at: f64,
}

#[derive(Clone, Debug)]
struct Queued {
    entry: usize,
    class: Class,
    order: u8,
    until: Option<f64>,
}

/// One voice's director: moments in as they come ([`Director::frame`]),
/// time run on ([`Director::advance`]); commands out
/// ([`Director::commands`]) and its trace ([`Director::entries_from`]).
/// A pure function of the moments and the times it is given.
pub struct Director<'a> {
    rules: &'a Rules,
    /// Where it decides now; `started` where it began.
    place: Place,
    started: Place,
    now: Option<Now>,
    /// The line last said whole, once its sound is over: a mistake just
    /// after its voice may still draw the retort (C6's window, for a
    /// sound whose tail is shorter than it).
    ended: Option<Now>,
    /// The lines said before `now` while time was run on ahead of the
    /// caller ([`Director::flush`]: the play's end, the results' lines),
    /// each kept until a later instant is past its sound: at an instant
    /// before `now` begins, one of them is the line sounding, and those
    /// after it have not begun (review 5, M2).
    before: Vec<Now>,
    /// Time is being run on ahead ([`Director::flush`]).
    flushing: bool,
    waiting: Vec<Queued>,
    cooldowns: BTreeMap<String, f64>,
    /// Takes said a line, for its rotation.
    said: BTreeMap<String, usize>,
    retorts: u32,
    last_retort: Option<f64>,
    /// A retort decided over praise not yet heard for long enough
    /// ([`crate::Retort::heard`], round S3c): it cuts in at its time.
    retort_wait: Option<RetortWait>,
    /// The voice's time its play started at: the retort's first seconds
    /// count from it ([`Director::play_starts_at`]).
    play_from: f64,
    commands: Vec<Command>,
    /// The commands given so far, drained or not: a started sound's
    /// number.
    issued: usize,
    trace: Book,
    /// The state after each instant something changed (the study's).
    keep_states: bool,
    states: Vec<State>,
    /// What each entry still to start was decided as.
    pending: BTreeMap<usize, Pending>,
    fades: Vec<Fading>,
    /// A press that skipped the reveal (D3): its entry, its instant, and
    /// whether a line has passed since (O18's First).
    skipped: Option<(usize, f64, bool)>,
    /// Settings opened over the results (D4): its entry and its place.
    silenced: Option<(usize, Place)>,
    /// O19: the results lines that passed at one instant.
    landing: (f64, u32),
    /// Battle lines due ahead ([`Tag::Due`]), in a stage.
    dues: Vec<f64>,
    /// The line that said how the stage ended for the player
    /// ([`Tag::Settles`]).
    settled: Option<usize>,
    /// The line that told the play's own outcome in a stage
    /// ([`Tag::PlayOutcome`]): its entry and the line.
    play_told: Option<(usize, String)>,
    /// Round S2d's spacing ([`crate::Spacing`]): when the remarks may
    /// begin, those about failing second ([`Tag::Opens`]).
    opens: [Option<f64>; 2],
    /// The voiced end of the last line said (a cut one's cut), and its
    /// entry.
    last_end: Option<(f64, usize)>,
    /// The last remark started: when, its entry and its kind.
    last_remark: Option<(f64, usize, String)>,
    /// The lines expected ahead ([`Tag::Expected`]): each subject's
    /// time and line.
    expected: Vec<(u32, f64, String)>,
    /// Since when the evaluation does not agree with itself
    /// ([`Tag::Unsettled`], round S4b): its remarks wait.
    unsettled: Option<f64>,
    /// Until when the remarks keep quiet ([`Tag::Quiet`], round FD).
    quiet: Option<f64>,
    /// Each kind said once a stretch ([`Tag::OnceAStretch`], round S9):
    /// the stretch it was last said in, and by which entry.
    stretch_said: BTreeMap<String, (u32, usize)>,
    /// A remark the spacing holds back.
    held: Option<Held>,
    /// A marker changed the spacing in this frame: a remark held is
    /// looked at again once the frame's moments are decided.
    respaced: bool,
}

/// A remark held back by the spacing: its entry, why, and when it is
/// looked at again.
#[derive(Clone, Debug)]
struct Held {
    entry: usize,
    why: Hold,
    until: f64,
}

/// What a queued or speaking entry needs to start.
#[derive(Clone, Debug)]
struct Pending {
    kind: Kind,
    line: String,
    class: Class,
    /// Its moment's, for its take's conditions.
    facts: Facts,
    /// A warning ahead's time (O7): its voice, with the take it is said
    /// with when it starts, ends by then, else it is dropped (review 5,
    /// F1).
    by: Option<f64>,
}

impl<'a> Director<'a> {
    /// A director of `place` under `rules`.
    pub fn new(rules: &'a Rules, place: Place) -> Director<'a> {
        Director {
            rules,
            place,
            started: place,
            now: None,
            ended: None,
            before: Vec::new(),
            flushing: false,
            waiting: Vec::new(),
            cooldowns: BTreeMap::new(),
            said: BTreeMap::new(),
            retorts: 0,
            last_retort: None,
            retort_wait: None,
            play_from: 0.0,
            commands: Vec::new(),
            issued: 0,
            trace: Book::default(),
            keep_states: false,
            states: Vec::new(),
            pending: BTreeMap::new(),
            fades: Vec::new(),
            skipped: None,
            silenced: None,
            landing: (f64::NAN, 0),
            dues: Vec::new(),
            settled: None,
            play_told: None,
            opens: [None; 2],
            last_end: None,
            last_remark: None,
            expected: Vec::new(),
            unsettled: None,
            quiet: None,
            stretch_said: BTreeMap::new(),
            held: None,
            respaced: false,
        }
    }

    pub fn rules(&self) -> &'a Rules {
        self.rules
    }

    /// The voice's time `t` its play starts at (the game's audio clock):
    /// no retort in the play's first [`crate::Retort::not_before`]
    /// seconds from it. 0 where not given, as the study's plays start.
    pub fn play_starts_at(&mut self, t: f64) {
        debug_assert!(t.is_finite(), "a play starting at no time: {t}");
        self.play_from = t;
    }

    /// Where it decides now.
    pub fn place(&self) -> Place {
        self.place
    }

    /// Where it began deciding: an entry's place where it has none of
    /// its own ([`crate::Entry::place`]).
    pub fn started(&self) -> Place {
        self.started
    }

    /// The commands given since the last call, in order.
    pub fn commands(&mut self) -> std::vec::Drain<'_, Command> {
        self.commands.drain(..)
    }

    /// The number the next entry will have.
    pub fn next_id(&self) -> usize {
        self.trace.len()
    }

    /// Entry `id`, while it is kept.
    pub fn entry(&self, id: usize) -> Option<&Entry> {
        self.trace.get(id)
    }

    /// Entry `id` (a warning ahead the game raised for its voice to end
    /// at an aim of its own, round S9B) notes that aim, before what came
    /// of it ([`Step::Aimed`]).
    pub fn aimed(&mut self, id: usize, end: f64, before: f64, beats: f64) {
        if self.trace.get(id).is_some() {
            self.trace[id]
                .steps
                .insert(0, Step::Aimed { end, before, beats });
        }
    }

    /// The entries kept from number `id` on.
    pub fn entries_from(&self, id: usize) -> impl Iterator<Item = &Entry> {
        let skip = id.saturating_sub(self.trace.first);
        self.trace.entries.iter().skip(skip)
    }

    /// The first entry that may still change: the line speaking in its
    /// voice (a cut may come), those waiting; else the next to come.
    pub fn unsettled_from(&self) -> usize {
        let speaking = self.now.as_ref().filter(|n| !n.freed).map(|n| n.entry);
        speaking
            .into_iter()
            .chain(self.before.iter().map(|n| n.entry))
            .chain(self.waiting.iter().map(|w| w.entry))
            .chain(self.skipped.map(|(id, _, _)| id))
            .chain(self.held.as_ref().map(|h| h.entry))
            .min()
            .unwrap_or(self.trace.len())
            .min(self.trace.len())
    }

    /// The entries that may still change, each as [`Director::unsettled_from`]
    /// counts them, and the retort waiting to cut in: every other entry
    /// is as it will stay (a caller converting the trace converts these
    /// again and the new ones alone; review 5, S1).
    pub fn unsettled(&self) -> Vec<usize> {
        let speaking = self.now.as_ref().filter(|n| !n.freed).map(|n| n.entry);
        let mut ids: Vec<usize> = speaking
            .into_iter()
            .chain(self.before.iter().map(|n| n.entry))
            .chain(self.waiting.iter().map(|w| w.entry))
            .chain(self.skipped.map(|(id, _, _)| id))
            .chain(self.held.as_ref().map(|h| h.entry))
            .chain(self.retort_wait.map(|w| w.entry))
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// Lets go of the oldest entries past the last `keep` that can no
    /// longer change.
    pub fn trim(&mut self, keep: usize) {
        let settled = self.unsettled_from();
        while self.trace.entries.len() > keep && self.trace.first < settled {
            self.trace.entries.pop_front();
            self.trace.first += 1;
        }
    }

    /// The line said last, while its sound lasts.
    pub fn speaking(&self) -> Option<Speaking> {
        self.now.as_ref().map(|n| Speaking {
            entry: n.entry,
            kind: n.kind.clone(),
            line: n.line.clone(),
            class: n.class,
            sense: n.sense,
            start: n.start,
            voiced_end: n.voiced_end,
            sound_end: n.sound_end,
        })
    }

    /// Runs the time on until no line waits (each started as the voice
    /// comes free, or dropped as its window passes), no further: what
    /// the game does as the frames that would run it stop (a play's
    /// end, the results' lines), the starts given for the times ahead.
    pub fn flush(&mut self, lines: &mut dyn Lines) -> bool {
        let mut changed = false;
        self.flushing = true;
        while !self.waiting.is_empty() || self.retort_wait.is_some() {
            let free = self
                .now
                .as_ref()
                .filter(|n| !n.freed)
                .map(|n| self.free_at(n));
            let expiry = self
                .waiting
                .iter()
                .filter_map(|w| w.until)
                .min_by(f64::total_cmp);
            let retort = self.retort_wait.map(|w| w.at);
            let Some(t) = [free, expiry, retort]
                .into_iter()
                .flatten()
                .min_by(f64::total_cmp)
            else {
                break;
            };
            if !self.advance(t, lines) {
                break;
            }
            changed = true;
        }
        self.flushing = false;
        changed
    }

    /// Whether a line waits to be said.
    pub fn has_waiting(&self) -> bool {
        !self.waiting.is_empty() || self.retort_wait.is_some()
    }

    /// Whether entry `id` waits to be said (queued, or a remark the
    /// spacing holds back).
    pub fn is_waiting(&self, id: usize) -> bool {
        self.waiting.iter().any(|w| w.entry == id)
            || self.held.as_ref().is_some_and(|h| h.entry == id)
            || self.retort_wait.is_some_and(|w| w.entry == id)
    }

    /// The remark the spacing holds back (round S2d): its entry and its
    /// kind.
    pub fn held(&self) -> Option<(usize, &str)> {
        let h = self.held.as_ref()?;
        Some((h.entry, self.trace.get(h.entry)?.kind.as_str()))
    }

    /// The earliest a remark of kind `kind` could start by the spacing's
    /// rules that do not depend on its take (round S2d: the start, the
    /// last line's end, the last remark): a lower bound, for a caller
    /// that would raise one (a line expected ahead may hold it longer).
    pub fn remarks_from(&self, kind: &str) -> f64 {
        self.rules
            .kind(kind)
            .and_then(|k| self.spaced(k, f64::NEG_INFINITY))
            .map_or(f64::NEG_INFINITY, |(_, until)| until)
    }

    /// The moments of instant `t` (no earlier than the last), decided as
    /// one frame: their entries numbered from [`Director::next_id`] as it
    /// was. Time is run on to `t` first.
    pub fn frame(&mut self, t: f64, moments: &[Moment], lines: &mut dyn Lines) {
        debug_assert!(t.is_finite(), "a frame at no time: {t}");
        self.advance(t, lines);
        let idx: Vec<usize> = (0..moments.len()).collect();
        self.frame_of(t, &idx, moments, true, lines);
    }

    /// A moment of instant `t` the game decided itself not to say (no room
    /// before the first note, the outcome told elsewhere): its entry,
    /// dropped for `reason`.
    pub fn dropped(&mut self, t: f64, moment: &Moment, reason: Reason) -> usize {
        debug_assert!(t.is_finite(), "a moment dropped at no time: {t}");
        let id = self.raise(t, None, moment);
        if let Some(line) = moment
            .line
            .clone()
            .or_else(|| self.rules.kind(&moment.kind).and_then(|k| k.line.clone()))
        {
            self.trace[id].line = Some(line);
        }
        self.drop_entry(id, t, reason);
        self.snapshot(t);
        id
    }

    /// A line a kept play said, said again as the play said it (its
    /// replay over its announcer log, plan `announcer-revamp`, section
    /// 2.22): `moment` raised at `t` and its `line` started at `t` with
    /// take `take`, no rule asked (a kind the rules no longer know is said
    /// too, as an event). Whatever comes after it is decided by the rules
    /// as after any line said (a results line over the play's end line,
    /// D2 and O17). Time is not run on: the caller runs it to `t` first
    /// ([`Director::advance`]). Its class and sense as the play decided
    /// them, with `lines`' pack's (O16, O3; review 5, S2): the caller's
    /// `lines` are the play's own pack, or one that says none. Its entry.
    pub fn replayed(
        &mut self,
        t: f64,
        moment: &Moment,
        line: &str,
        take: TakeInfo,
        lines: &dyn Lines,
    ) -> usize {
        debug_assert!(t.is_finite(), "a line said again at no time: {t}");
        let id = self.raise(t, None, moment);
        let known = self.rules.kind(&moment.kind).cloned();
        let kind = known.clone().unwrap_or_else(|| Kind::unknown(&moment.kind));
        let mut class = kind.class;
        if known.is_some() {
            class = self.pack_class(id, class, line, lines);
            self.trace[id].class = Some(class);
        }
        self.trace[id].line = Some(line.to_string());
        // Whatever spoke before it has had its say: the play started this
        // one here.
        self.now = None;
        self.ended = None;
        self.before.clear();
        let p = Pending {
            class,
            kind,
            line: line.to_string(),
            facts: moment.facts,
            by: None,
        };
        let sense = lines.sense(line);
        self.start_with(id, t, false, p, take, sense);
        self.snapshot(t);
        id
    }

    /// The line said again last ([`Director::replayed`]) cut at `t` as the
    /// kept play cut it, faded out over `fade` seconds along the rules'
    /// cut's shape ([`CutRule::Replayed`]).
    pub fn replayed_cut(&mut self, t: f64, fade: f64) {
        debug_assert!(t.is_finite(), "a line cut again at no time: {t}");
        let by = self.trace.len();
        let shape = self.rules.cut.shape;
        self.cut_as(t, by, CutRule::Replayed, fade, shape, t);
        self.snapshot(t);
    }

    fn free_at(&self, n: &Now) -> f64 {
        if self.rules.speak_over_tail {
            n.voiced_end
        } else {
            n.sound_end
        }
    }

    /// Whether nothing holds the voice at `t`.
    fn free(&self, t: f64) -> bool {
        match &self.now {
            None => true,
            Some(n) => n.freed || self.free_at(n) <= t,
        }
    }

    /// Whether [`Director::advance`] to `to` could change anything: a
    /// window closing, the voice coming free, a sound ending or a due
    /// passing by then (a frame with no moment skips it where not).
    pub fn changes_by(&self, to: f64) -> bool {
        self.waiting
            .iter()
            .any(|w| w.until.is_some_and(|u| u <= to))
            || self.now.as_ref().is_some_and(|n| {
                let at = if n.freed {
                    n.sound_end
                } else {
                    self.free_at(n)
                };
                at <= to
            })
            || self.dues.iter().any(|&d| d < to - 1e-9)
            || self.held.as_ref().is_some_and(|h| h.until <= to)
            || self.retort_wait.is_some_and(|w| w.at <= to)
    }

    /// Runs the time on to `to`: waiting moments whose window closes,
    /// the voice coming free (the best waiting moment starting), a sound
    /// ending.
    pub fn advance(&mut self, to: f64, lines: &mut dyn Lines) -> bool {
        // Run on to no time, a line would never come free (review 5, S3);
        // to the end of time (the study's run's end) it may.
        debug_assert!(!to.is_nan(), "time run on to no time");
        let mut changed = false;
        // A due passed is no longer ahead.
        self.dues.retain(|&d| d >= to - 1e-9);
        // A line said before the one said last, its sound over by now.
        if !self.flushing {
            self.before.retain(|n| n.sound_end > to);
        }
        loop {
            let free = self
                .now
                .as_ref()
                .filter(|n| !n.freed)
                .map(|n| self.free_at(n));
            let expiry = self
                .waiting
                .iter()
                .filter_map(|w| w.until)
                .filter(|&u| free.is_none_or(|f| u < f))
                .min_by(f64::total_cmp);
            let quiet = self.now.as_ref().filter(|n| n.freed).map(|n| n.sound_end);
            // Held till the evaluation settles: never released by time
            // alone (the study's run's end at infinity; review 5, F6).
            let release = self
                .held
                .as_ref()
                .map(|h| h.until)
                .filter(|&u| u < crate::UNSETTLED);
            let retort = self.retort_wait.map(|w| w.at);
            let next = [retort, expiry, free, quiet, release]
                .into_iter()
                .flatten()
                .filter(|&x| x <= to)
                .min_by(f64::total_cmp);
            let Some(t) = next else { break };
            changed = true;
            if retort == Some(t) {
                self.retort_cuts_in(t, lines);
            } else if expiry == Some(t) {
                let behind = self.now.as_ref().map_or(0, |n| n.entry);
                let free_at = free.unwrap_or(t);
                let gone: Vec<Queued> = self
                    .waiting
                    .iter()
                    .filter(|w| w.until == Some(t))
                    .cloned()
                    .collect();
                self.waiting.retain(|w| w.until != Some(t));
                for w in gone {
                    self.drop_entry(
                        w.entry,
                        t,
                        Reason::WindowPassed {
                            until: t,
                            free_at,
                            behind,
                        },
                    );
                }
            } else if free == Some(t) {
                if let Some(n) = &mut self.now {
                    n.freed = true;
                }
                self.start_waiting(t, lines);
            } else if quiet == Some(t) {
                self.ended = self.now.take();
            } else {
                self.look_again(t, lines);
            }
            self.snapshot(t);
        }
        changed
    }

    /// The voice came free at `t`: the best waiting moment still worth
    /// saying starts.
    fn start_waiting(&mut self, t: f64, lines: &mut dyn Lines) {
        while !self.waiting.is_empty() {
            let best = (0..self.waiting.len())
                .max_by(|&a, &b| {
                    let (x, y) = (&self.waiting[a], &self.waiting[b]);
                    x.class
                        .cmp(&y.class)
                        .then(x.order.cmp(&y.order))
                        .then(y.entry.cmp(&x.entry))
                })
                .unwrap_or(0);
            let w = self.waiting.remove(best);
            let p = self.pending[&w.entry].clone();
            // The stage's outcome for the player said while it waited:
            // the play's own is not said after it, as where it is placed
            // after (review 9: one raised before the line that settles
            // the stage started said the knockout of two a second time).
            if let Some(by) = self.outcome_told(&p.kind, &p.line) {
                self.drop_entry(w.entry, t, Reason::OutcomeTold { by: Some(by) });
                continue;
            }
            if let Some(until) = self.cooling_kind(&p.kind, t) {
                let family = p.kind.family.clone().unwrap_or_default();
                self.drop_entry(w.entry, t, Reason::Cooldown { family, until });
                continue;
            }
            if let Some(due) = self.due_over(&p.kind, &p.line, t, &p.facts, lines) {
                self.drop_entry(w.entry, t, Reason::DueOver { due });
                continue;
            }
            // O7, the take it starts with (review 5, F1).
            if let Some(by) = p.by {
                let voiced = self.next_voiced(&p.line, &p.facts, lines);
                if by - voiced < t {
                    self.drop_entry(w.entry, t, Reason::NoTime { by, voiced });
                    continue;
                }
            }
            if p.kind.has(Tag::Spaced)
                && let Some((why, until)) = self.spacing_hold(&p.kind, &p.line, t, &p.facts, lines)
            {
                if let Some(h) = self.held.take() {
                    self.drop_entry(h.entry, t, Reason::Replaced { by: w.entry });
                }
                self.hold(w.entry, t, why, until);
                continue;
            }
            // One whose take is gone as it would start is dropped, and the
            // next waiting goes in its place (review 5, F3).
            if self.start(w.entry, t, true, lines) {
                return;
            }
        }
    }

    /// The entry after which a moment of `kind`, come to `line`, is not
    /// said in a stage: the play's own outcome after the line that settled
    /// the stage; and the line that settles it where the play's own
    /// outcome was told with that very line (a play ended on the
    /// knockout's mark before the room decided the stage, then won by that
    /// knockout: "Knockout!" once).
    fn outcome_told(&self, kind: &Kind, line: &str) -> Option<usize> {
        if self.place != Place::Stage {
            return None;
        }
        let settled = self
            .settled
            .filter(|_| self.rules.tells_play_outcome(kind, line));
        // Asked of the play's own line too: a settling moment may have
        // fallen back on it.
        let told = self
            .play_told
            .as_ref()
            .filter(|(_, told)| kind.has(Tag::Settles) && told == line);
        settled.or(told.map(|&(by, _)| by))
    }

    fn cooling_kind(&self, kind: &Kind, t: f64) -> Option<f64> {
        let family = kind.family.as_ref()?;
        self.cooldowns.get(family).copied().filter(|&u| u > t)
    }

    /// A battle line due ([`Tag::Due`]) while a stage's play line of
    /// `kind` would speak, said with `line` from `start`: a line of the
    /// play's group, or the play's own outcome ([`Tag::PlayOutcome`]: a
    /// mark, a battle line, in cleared's place).
    fn due_over(
        &self,
        kind: &Kind,
        line: &str,
        start: f64,
        facts: &Facts,
        lines: &dyn Lines,
    ) -> Option<f64> {
        let play = kind.group == Group::Play || kind.has(Tag::PlayOutcome);
        if self.place != Place::Stage || !play || self.dues.is_empty() {
            return None;
        }
        let end = start + self.next_voiced(line, facts, lines);
        self.dues
            .iter()
            .copied()
            .filter(|&d| d >= start - 1e-9 && d < end)
            .reduce(f64::min)
    }

    /// The line a moment's line resolves to in the pack: else why not.
    /// `instead`: the line it is said in place of ([`Kind::in_place_of`]),
    /// whose fallbacks are tried after it in place of the line's own.
    fn resolve(
        &self,
        line: &str,
        instead: Option<&str>,
        facts: &Facts,
        lines: &dyn Lines,
    ) -> Result<String, Reason> {
        let mut tried = vec![line.to_string()];
        match instead {
            Some(other) => {
                tried.push(other.to_string());
                tried.extend(lines.fallbacks(other));
            }
            None => tried.extend(lines.fallbacks(line)),
        }
        let mut decoding = false;
        for l in &tried {
            match lines.has(l, facts) {
                Has::Yes => return Ok(l.clone()),
                Has::Decoding => decoding = true,
                Has::No => {}
            }
        }
        Err(if decoding {
            Reason::NotDecoded { tried }
        } else {
            Reason::NoLine { tried }
        })
    }

    fn frame_of(
        &mut self,
        t: f64,
        idx: &[usize],
        moments: &[Moment],
        numbered: bool,
        lines: &mut dyn Lines,
    ) {
        let rules = self.rules;
        let mut frame: Vec<(Option<usize>, Moment)> = idx
            .iter()
            .map(|&i| (numbered.then_some(i), moments[i].clone()))
            .collect();
        // The voice gone on to another place: decided there from now on
        // (a remark held back is not said there).
        if let Some(p) = frame.iter().find_map(|(_, m)| m.place) {
            if p != self.place
                && let Some(h) = self.held.take()
            {
                self.drop_entry(h.entry, t, Reason::NotHere);
            }
            self.place = p;
        }
        // One mistake, one line: a mistake landing inside praise draws
        // the retort, which tells it for every moment about it.
        let mut told: BTreeMap<u32, usize> = BTreeMap::new();
        let mut retorts: Vec<(usize, Moment)> = Vec::new();
        for (_, m) in &frame {
            let (Some(s), Some(k)) = (m.subject, rules.kind(&m.kind)) else {
                continue;
            };
            if !k.has(Tag::Mistake) || told.contains_key(&s) {
                continue;
            }
            // Another mistake while a retort waits to cut in (round S3c):
            // nothing new, told by it.
            if let Some(w) = self.retort_wait {
                told.insert(s, w.entry);
                continue;
            }
            if !retorts.is_empty() {
                break;
            }
            if let Some((entry, praise)) = self.retort_for(t, &m.facts, lines) {
                let id = self.trace.len() + retorts.len();
                told.insert(s, id);
                retorts.push((
                    praise,
                    Moment {
                        at: t,
                        kind: entry.id.clone(),
                        line: None,
                        subject: Some(s),
                        until: None,
                        source: m.source,
                        place: None,
                        facts: m.facts,
                    },
                ));
            }
        }
        // Taken by class, then order, then as given.
        let rank = |m: &Moment| {
            rules
                .kind(&m.kind)
                .map_or((None, 0), |k| (Some(k.class), k.order))
        };
        frame.sort_by(|a, b| {
            let (ca, oa) = rank(&a.1);
            let (cb, ob) = rank(&b.1);
            cb.cmp(&ca).then(ob.cmp(&oa))
        });
        // The retorts first: each tells the moments of its mistake.
        for (praise, m) in retorts {
            let id = self.raise(t, None, &m);
            self.trace[id]
                .steps
                .push(Step::Raised { answering: praise });
            self.decide_retort(id, praise, t, &m.facts, lines);
        }
        for (i, m) in frame {
            let id = self.raise(t, i, &m);
            // A subject names a mistake only on a mistake's moments (a
            // rough remark's is its stretch, round S9).
            let about_a_mistake = rules.kind(&m.kind).is_some_and(|k| k.has(Tag::Mistake));
            if let Some(&by) = m
                .subject
                .filter(|_| about_a_mistake)
                .and_then(|s| told.get(&s))
            {
                self.drop_entry(id, t, Reason::ToldBy { by });
                continue;
            }
            self.decide(id, &m, t, lines);
        }
        // A marker changed the spacing: the remark held looked at again,
        // after the frame's lines (a milestone raised with the next one's
        // marker speaks first).
        if std::mem::take(&mut self.respaced) {
            self.look_again(t, lines);
        }
        self.snapshot(t);
    }

    /// Opens an entry for a moment.
    fn raise(&mut self, t: f64, index: Option<usize>, m: &Moment) -> usize {
        let id = self.trace.len();
        let k = self.rules.kind(&m.kind);
        let state = if self.keep_states {
            self.state(t)
        } else {
            State::default()
        };
        self.trace.push(Entry {
            id,
            at: t,
            kind: m.kind.clone(),
            moment: index,
            source: m.source,
            class: k.map(|k| k.class),
            sense: k.map(|k| k.sense),
            line: None,
            until: None,
            subject: m.subject,
            place: (self.place != self.started).then_some(self.place),
            steps: Vec::new(),
            fate: Fate::Dropped,
            words: Vec::new(),
            state,
        });
        id
    }

    /// The retort's kind and the praise it would answer, where a mistake
    /// at `t` may draw one.
    fn retort_for(&self, t: f64, facts: &Facts, lines: &dyn Lines) -> Option<(&'a Kind, usize)> {
        let r = &self.rules.retort;
        let kind = self.rules.kinds.iter().find(|k| k.has(Tag::Retort))?;
        if !r.enabled
            || self.rules.leaves_out(&kind.id)
            || t - self.play_from < r.not_before
            || self.retorts >= r.per_play
            || self.retort_wait.is_some()
        {
            return None;
        }
        if self.last_retort.is_some_and(|l| t - l < r.cooldown) {
            return None;
        }
        let n = self.now.as_ref().or(self.ended.as_ref())?;
        let allowed = match self.place {
            Place::Play => true,
            Place::Stage => r.in_stage && !n.battle,
            Place::Replay | Place::Playtest => true,
            Place::Results | Place::Select | Place::Watched | Place::Calibration => false,
        };
        let line = kind.line.as_deref()?;
        // Praise for something done (round S9B): never answered.
        let done = self.rules.kind(&n.kind).is_some_and(|k| k.has(Tag::Done));
        if !allowed
            || n.sense != Sense::Praise
            || done
            || self.resolve(line, None, facts, lines).is_err()
        {
            return None;
        }
        (t >= n.start && t <= n.voiced_end + r.window).then_some((kind, n.entry))
    }

    fn decide_retort(
        &mut self,
        id: usize,
        praise: usize,
        t: f64,
        facts: &Facts,
        lines: &mut dyn Lines,
    ) {
        let kind = self.rules.kind(&self.trace[id].kind).cloned();
        let Some(kind) = kind else { return };
        let Some(line) = kind
            .line
            .clone()
            .and_then(|l| self.resolve(&l, None, facts, lines).ok())
        else {
            return;
        };
        let voiced_end = self.now.as_ref().map_or(t, |n| n.voiced_end);
        let until = voiced_end + self.rules.retort.window;
        // O16: its pack's class, as any line's (review 5, F7).
        let class = self.pack_class(id, kind.class, &line, lines);
        self.trace[id].class = Some(class);
        self.trace[id].line = Some(line.clone());
        self.trace[id].until = Some(until);
        self.pending.insert(
            id,
            Pending {
                kind: kind.clone(),
                line,
                class,
                facts: *facts,
                by: None,
            },
        );
        let speaking = self.now.as_ref().is_some_and(|n| n.entry == praise) && !self.free(t);
        // Round S3c: never before the praise has been heard for its
        // part `heard` of its voice; decided now, it waits till then.
        let heard = self
            .now
            .as_ref()
            .filter(|_| speaking)
            .map(|n| n.start + self.rules.retort.heard.clamp(0.0, 1.0) * (n.voiced_end - n.start))
            .filter(|&at| at > t);
        if !speaking {
            self.start(id, t, false, lines);
        } else if self.rules.retort.cuts
            && let Some(at) = heard
        {
            self.trace[id].steps.push(Step::Heard { at: t, until: at });
            self.retort_wait = Some(RetortWait {
                entry: id,
                praise,
                at,
            });
        } else if self.rules.retort.cuts {
            let next = self.cut(t, id, CutRule::Retort);
            self.start(id, next, false, lines);
        } else {
            self.queue(id, class, kind.order, Some(until), t);
        }
        self.retorts += 1;
        self.last_retort = Some(t);
    }

    /// The retort waiting (round S3c) cuts in at `t`: the praise heard
    /// for long enough, it cuts it as a retort does at once.
    fn retort_cuts_in(&mut self, t: f64, lines: &mut dyn Lines) {
        let Some(w) = self.retort_wait.take() else {
            return;
        };
        let next = if self.now.as_ref().is_some_and(|n| n.entry == w.praise) && !self.free(t) {
            self.cut(t, w.entry, CutRule::Retort)
        } else {
            t
        };
        self.start(w.entry, next, true, lines);
    }

    fn decide(&mut self, id: usize, m: &Moment, t: f64, lines: &mut dyn Lines) {
        let Some(kind) = self.rules.kind(&m.kind).cloned() else {
            self.drop_entry(id, t, Reason::UnknownKind);
            return;
        };
        // A battle line due ahead: noted, the stage's play lines kept from
        // speaking over it.
        if kind.has(Tag::Due) {
            if let Some(due) = m.until.filter(|&d| d >= t) {
                self.dues.push(due);
            }
            self.trace[id].until = m.until;
            self.trace[id].steps.push(Step::Noted { at: t });
            self.trace[id].fate = Fate::Noted;
            return;
        }
        // Round S2d's markers: a line expected ahead, when the remarks
        // may begin; noted.
        if kind.is_marker() {
            self.mark(&kind, m);
            self.trace[id].until = m.until;
            self.trace[id].line = m.line.clone();
            self.trace[id].steps.push(Step::Noted { at: t });
            self.trace[id].fate = Fate::Noted;
            return;
        }
        // D4: nothing more where Settings covered the results.
        if let Some((by, at)) = self.silenced
            && at == self.place
        {
            self.drop_entry(id, t, Reason::Silenced { by });
            return;
        }
        // D3 and D4 end what is being said wherever the results are shown
        // (a stage's results are in the stage's place).
        if kind.has(Tag::Skip) || kind.has(Tag::Silence) {
            let (rule, skip) = if kind.has(Tag::Skip) {
                (CutRule::Skip, true)
            } else {
                (CutRule::Covered, false)
            };
            self.stop_with(id, t, rule);
            if skip {
                self.skipped = Some((id, t, false));
            } else {
                self.silenced = Some((id, self.place));
            }
            return;
        }
        // O18: what the landing raises after a skip, at its instant.
        if kind.group.at_results()
            && let Some((by, at, passed)) = self.skipped
            && at == t
        {
            let leave_out = match self.rules.choices.after_skip {
                AfterSkip::All => false,
                AfterSkip::First => passed,
                AfterSkip::Nothing => true,
            };
            if leave_out {
                self.drop_entry(id, t, Reason::Skipped { by });
                return;
            }
        }
        if self.rules.leaves_out(&kind.id) {
            self.drop_entry(
                id,
                t,
                Reason::LeftOut {
                    level: self.rules.level,
                },
            );
            return;
        }
        if !self.rules.told_in(&kind, self.place) {
            self.drop_entry(id, t, Reason::NotHere);
            return;
        }
        if kind.has(Tag::Stop) {
            self.stop(id, t);
            return;
        }
        // The play's end: a remark still held back is not said.
        if kind.has(Tag::End)
            && let Some(h) = self.held.take()
        {
            self.drop_entry(h.entry, t, Reason::HeldAtEnd { by: id });
        }
        let Some(wanted) = m.line.clone().or_else(|| kind.line.clone()) else {
            self.trace[id].steps.push(Step::Noted { at: t });
            self.trace[id].fate = Fate::Noted;
            return;
        };
        let line = match self.resolve(&wanted, kind.in_place_of.as_deref(), &m.facts, lines) {
            Ok(line) => line,
            Err(reason) => {
                // Round S4b: the evaluation's remark with no line still
                // takes the place of one held (the state of then).
                if kind.has(Tag::Form)
                    && matches!(reason, Reason::NoLine { .. })
                    && let Some(h) = self.held.take()
                {
                    self.drop_entry(h.entry, t, Reason::Replaced { by: id });
                }
                self.drop_entry(id, t, reason);
                return;
            }
        };
        // Round S9 (2.14 item 28, decided 2026-12-18): said once a stretch
        // of its form; another of the stretch takes the place of a remark
        // held, as one with no line does, and is dropped.
        if kind.has(Tag::OnceAStretch)
            && let Some(by) = self.said_this_stretch(&kind.id, m.subject)
        {
            if let Some(h) = self.held.take() {
                self.drop_entry(h.entry, t, Reason::Replaced { by: id });
            }
            self.drop_entry(id, t, Reason::SaidThisStretch { by });
            return;
        }
        if line != wanted {
            self.trace[id].steps.push(Step::FellBack {
                wanted,
                said: line.clone(),
            });
        }
        let class = self.pack_class(id, kind.class, &line, lines);
        self.trace[id].class = Some(class);
        self.trace[id].line = Some(line.clone());
        if kind.group.at_results()
            && let Some((_, at, passed)) = &mut self.skipped
            && *at == t
        {
            *passed = true;
        }
        // O19: at most so many results lines of one landing.
        if kind.group.at_results() && !kind.has(Tag::Cheer) {
            if self.landing.0 != t {
                self.landing = (t, 0);
            }
            if let Some(most) = self.rules.choices.results_at_most
                && self.landing.1 >= most
            {
                self.drop_entry(id, t, Reason::ResultsFull { most });
                return;
            }
            self.landing.1 += 1;
        }
        let mut until = m.until.or(kind.worth.map(|w| t + w));
        // O7: a warning ahead of a time is said only where its voice ends
        // by then: its latest start is that time less the voice of the
        // take it would be said with (checked again as it starts after
        // waiting, the take then perhaps another).
        let ahead = m.until.filter(|_| kind.has(Tag::Ahead));
        if let Some(by) = ahead {
            let voiced = self.next_voiced(&line, &m.facts, lines);
            if by - voiced < t {
                self.drop_entry(id, t, Reason::NoTime { by, voiced });
                return;
            }
            until = Some(by - voiced);
        }
        self.trace[id].until = until;
        // A deadline already past: never late.
        if let Some(until) = m.until.filter(|&u| u < t) {
            self.drop_entry(id, t, Reason::Late { until });
            return;
        }
        if let Some(until) = self.cooling_kind(&kind, t) {
            let family = kind.family.clone().unwrap_or_default();
            self.drop_entry(id, t, Reason::Cooldown { family, until });
            return;
        }
        // Round S2d: a remark spaced; a newer one takes the place of one
        // held back (the state of then), and is held back itself where the
        // spacing says.
        if kind.has(Tag::Spaced) {
            if let Some(h) = self.held.take() {
                self.drop_entry(h.entry, t, Reason::Replaced { by: id });
            }
            if let Some((why, until)) = self.spacing_hold(&kind, &line, t, &m.facts, lines) {
                let facts = m.facts;
                self.pending.insert(
                    id,
                    Pending {
                        kind,
                        line,
                        class,
                        facts,
                        by: None,
                    },
                );
                self.hold(id, t, why, until);
                return;
            }
        }
        let p = Pending {
            kind,
            line,
            class,
            facts: m.facts,
            by: None,
        };
        self.place_entry(id, p, until, t, lines);
        if let Some(p) = self.pending.get_mut(&id) {
            p.by = ahead;
        }
    }

    /// Entry `id`, of its pending kind, said with its line in its class
    /// within `until`, placed at `t`: started, queued, cut in or dropped
    /// as the line speaking and the table say (kept pending meanwhile,
    /// its time ahead unset).
    fn place_entry(
        &mut self,
        id: usize,
        p: Pending,
        until: Option<f64>,
        t: f64,
        lines: &mut dyn Lines,
    ) {
        let Pending {
            kind,
            line,
            class,
            facts,
            ..
        } = p;
        // The stage's outcome for the player already said: the play's own
        // is not said after it, whichever moment came to its line.
        if let Some(by) = self.outcome_told(&kind, &line) {
            self.drop_entry(id, t, Reason::OutcomeTold { by: Some(by) });
            return;
        }
        // A battle line due while it would speak, from when it could
        // start.
        let could_start = match &self.now {
            Some(n) if !self.free(t) => self.free_at(n),
            _ => t,
        };
        if let Some(due) = self.due_over(&kind, &line, could_start, &facts, lines) {
            self.drop_entry(id, t, Reason::DueOver { due });
            return;
        }
        let order = kind.order;
        self.pending.insert(
            id,
            Pending {
                kind: kind.clone(),
                line,
                class,
                facts,
                by: None,
            },
        );
        if self.free(t) && self.waiting.is_empty() {
            self.start(id, t, false, lines);
            return;
        }
        let Some(n) = self.now.clone() else {
            self.start(id, t, false, lines);
            return;
        };
        if self.free(t) {
            // Free, with others waiting for this very instant: queue and
            // let the best go.
            self.queue(id, class, order, until, t);
            self.start_waiting(t, lines);
            return;
        }
        let choices = &self.rules.choices;
        let mut action = self.rules.table.get(class).get(n.class);
        let mut rule = CutRule::Table;
        if class == n.class && order > n.order && self.rules.higher_order_cuts.contains(&class) {
            (action, rule) = (Action::Cut, CutRule::HigherOrder);
        }
        if self.place == Place::Stage
            && kind.group == Group::Battle
            && n.milestone
            && choices.battle_cuts_milestones
        {
            (action, rule) = (Action::Cut, CutRule::BattleOverMilestone);
        }
        if kind.has(Tag::Comment) && n.intro && choices.comment_cuts_intro {
            (action, rule) = (Action::Cut, CutRule::CommentOverIntro);
        }
        // D2 and O17: a results line against the play's end line, never
        // over it (time run on ahead, the end line may be sounding under
        // a line said after it that has not begun).
        let end = n.end
            || (n.start > t
                && self
                    .before
                    .iter()
                    .any(|p| p.end && p.start <= t && t < p.sound_end));
        if end && kind.group.at_results() && !kind.has(Tag::End) {
            let left = self.end_left(&n, t, lines);
            let past = left > choices.end_line_bound;
            match choices.end_line {
                EndLine::Queue => action = Action::Wait,
                EndLine::Cut if past => {
                    let next = self.cut(t, id, CutRule::EndLine);
                    for w in self.waiting.clone() {
                        let ends = self
                            .rules
                            .kind(&self.trace[w.entry].kind)
                            .is_some_and(|k| k.has(Tag::End));
                        if ends {
                            self.waiting.retain(|x| x.entry != w.entry);
                            self.drop_entry(w.entry, t, Reason::EndLineCut { by: id });
                        }
                    }
                    if self.waiting.is_empty() {
                        self.start(id, next, false, lines);
                    } else {
                        self.queue(id, class, order, until, t);
                        self.start_waiting(next, lines);
                    }
                    return;
                }
                EndLine::Drop if past => {
                    if !kind.has(Tag::Cheer) && self.landing.0 == t {
                        self.landing.1 = self.landing.1.saturating_sub(1);
                    }
                    self.drop_entry(id, t, Reason::BehindEndLine { by: n.entry, left });
                    return;
                }
                EndLine::Cut | EndLine::Drop => action = Action::Wait,
            }
        }
        match action {
            Action::Cut => {
                let next = self.cut(t, id, rule);
                self.start(id, next, false, lines);
            }
            Action::Wait => {
                let free_at = self.free_at(&n);
                match until {
                    Some(u) if u < free_at => self.drop_entry(
                        id,
                        t,
                        Reason::WindowPassed {
                            until: u,
                            free_at,
                            behind: n.entry,
                        },
                    ),
                    _ => self.queue(id, class, order, until, t),
                }
            }
            Action::Drop => self.drop_entry(
                id,
                t,
                Reason::Outranked {
                    by: n.entry,
                    class: n.class,
                },
            ),
        }
    }

    /// A marker of round S2d's spacing ([`Tag::Expected`],
    /// [`Tag::Opens`]) taken in.
    fn mark(&mut self, kind: &Kind, m: &Moment) {
        if kind.has(Tag::Opens) {
            self.opens[usize::from(kind.has(Tag::Failing))] = m.until;
        } else if kind.has(Tag::Unsettled) {
            self.unsettled = m.until;
        } else if kind.has(Tag::Quiet) {
            self.quiet = m.until;
        } else {
            let subject = m.subject.unwrap_or(0);
            self.expected.retain(|e| e.0 != subject);
            if let Some(at) = m.until {
                let line = m.line.clone().unwrap_or_default();
                self.expected.push((subject, at, line));
            }
        }
        self.respaced = true;
    }

    /// The entry that said a moment of kind `kind` in stretch `stretch`
    /// already ([`Tag::OnceAStretch`]); none for a moment with no stretch.
    fn said_this_stretch(&self, kind: &str, stretch: Option<u32>) -> Option<usize> {
        let stretch = stretch?;
        self.stretch_said
            .get(kind)
            .filter(|(s, _)| *s == stretch)
            .map(|&(_, by)| by)
    }

    /// Entry `id` held back by the spacing from `t`, for `why`, until
    /// `until`.
    fn hold(&mut self, id: usize, t: f64, why: Hold, until: f64) {
        self.trace[id].steps.push(Step::Held {
            at: t,
            why: why.clone(),
            until,
        });
        self.held = Some(Held {
            entry: id,
            why,
            until,
        });
    }

    /// The remark held back looked at again at `t`: held on (a new step
    /// where why or until changed), else placed as a moment of `t`, its
    /// window from then.
    fn look_again(&mut self, t: f64, lines: &mut dyn Lines) {
        let Some(h) = self.held.take() else { return };
        let Some(p) = self.pending.get(&h.entry).cloned() else {
            return;
        };
        if let Some((why, until)) = self.spacing_hold(&p.kind, &p.line, t, &p.facts, lines) {
            if why != h.why || until != h.until {
                self.hold(h.entry, t, why, until);
            } else {
                self.held = Some(h);
            }
            return;
        }
        let until = p.kind.worth.map(|w| t + w);
        self.trace[h.entry].until = until;
        self.place_entry(h.entry, p, until, t, lines);
    }

    /// What of the spacing that does not depend on the take holds a
    /// remark of `kind` back at `t` (the start, the last line's end, the
    /// last remark), and until when: the latest of them.
    fn spaced(&self, kind: &Kind, t: f64) -> Option<(Hold, f64)> {
        let s = &self.rules.spacing;
        let failing = kind.has(Tag::Failing);
        let mut hold: Option<(Hold, f64)> = None;
        let mut later = |why: Hold, until: f64| {
            if until > t && hold.as_ref().is_none_or(|(_, u)| until > *u) {
                hold = Some((why, until));
            }
        };
        if let Some(from) = self.opens[usize::from(failing)] {
            later(Hold::Start { from }, from);
        }
        // Round S4b: the evaluation's remark waits while it does not
        // agree with itself.
        if let Some(since) = self.unsettled.filter(|_| kind.has(Tag::Evaluation)) {
            later(Hold::Unsettled { since }, crate::UNSETTLED);
        }
        // Round FD (proposed): none over a quiet stretch, but about
        // failing, nor `late` after it, so that a line due as it ends
        // (a spot's clean line) comes first.
        if let Some(until) = self.quiet.filter(|_| !failing) {
            later(Hold::Quiet { until }, until + s.late);
        }
        if let Some((end, by)) = self.last_end {
            let after = if failing {
                s.danger.after_line
            } else {
                s.after_line
            };
            later(Hold::AfterLine { by, end }, end + after);
        }
        if let Some((at, by, last)) = &self.last_remark {
            let changed = *last != kind.id;
            // About failing: never held back for another state's remark.
            if !(failing && changed) {
                let gap = if changed {
                    s.between_changed
                } else {
                    s.between
                };
                later(
                    Hold::Between {
                        by: *by,
                        at: *at,
                        changed,
                    },
                    at + gap,
                );
            }
        }
        hold
    }

    /// What of the spacing holds a remark of `kind` said with `line` back
    /// at `t`, and until when ([`Director::spaced`]; then a line expected
    /// that its voice and [`crate::Spacing::ahead`] would reach, the
    /// earliest, held until it is due and [`crate::Spacing::late`] more).
    fn spacing_hold(
        &self,
        kind: &Kind,
        line: &str,
        t: f64,
        facts: &Facts,
        lines: &dyn Lines,
    ) -> Option<(Hold, f64)> {
        if let Some(h) = self.spaced(kind, t) {
            return Some(h);
        }
        if kind.has(Tag::Failing) || self.expected.is_empty() {
            return None;
        }
        let s = &self.rules.spacing;
        let reach = t + self.next_voiced(line, facts, lines) + s.ahead;
        self.expected
            .iter()
            .filter(|e| e.1 >= t && e.1 < reach)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|e| {
                (
                    Hold::Ahead {
                        line: e.2.clone(),
                        at: e.1,
                    },
                    e.1 + s.late.max(0.0) + 1e-9,
                )
            })
    }

    fn queue(&mut self, id: usize, class: Class, order: u8, until: Option<f64>, t: f64) {
        let behind = self.now.as_ref().map_or(id, |n| n.entry);
        self.trace[id].steps.push(Step::Waited {
            at: t,
            behind,
            until,
        });
        self.waiting.push(Queued {
            entry: id,
            class,
            order,
            until,
        });
    }

    /// Cuts the line speaking at `t` for entry `by`; when the next line
    /// starts.
    fn cut(&mut self, t: f64, by: usize, rule: CutRule) -> f64 {
        let how = if matches!(rule, CutRule::Stop | CutRule::Skip | CutRule::Covered) {
            &self.rules.stop
        } else {
            &self.rules.cut
        };
        let Cut {
            fade,
            shape,
            next_after,
        } = how.clone();
        let next = t + if next_after.is_finite() {
            next_after.max(0.0)
        } else {
            0.0
        };
        self.cut_as(t, by, rule, fade, shape, next)
    }

    /// [`Director::cut`] over `fade` seconds along `shape`, the next line
    /// starting at `next`.
    fn cut_as(
        &mut self,
        t: f64,
        by: usize,
        rule: CutRule,
        fade: f64,
        shape: Shape,
        next: f64,
    ) -> f64 {
        let fade = if fade.is_finite() {
            fade.max(MIN_FADE)
        } else {
            MIN_FADE
        };
        let Some(n) = self.now.take() else { return t };
        self.ended = None;
        // The praise a retort waits to cut (round S3c) taken by another
        // line first: the retort is not said after it.
        if let Some(w) = self.retort_wait
            && w.praise == n.entry
            && w.entry != by
        {
            self.retort_wait = None;
            let reason = match rule {
                CutRule::Skip => Reason::Skipped { by },
                CutRule::Covered => Reason::Silenced { by },
                CutRule::Stop => Reason::Stopped { by },
                _ => Reason::PraiseTaken { by },
            };
            self.drop_entry(w.entry, t, reason);
        }
        self.fades.retain(|f| f.until > t);
        // Time was run on ahead and the line said last has not begun
        // (review 5, M2): the line sounding at `t` among those said before
        // it is cut with it, and those after that, not begun either.
        let before = std::mem::take(&mut self.before);
        if n.start > t {
            let sounding = before
                .iter()
                .filter(|p| p.start <= t)
                .max_by(|a, b| a.start.total_cmp(&b.start))
                .map(|p| p.entry);
            for p in before {
                if p.entry != n.entry && (p.start > t || Some(p.entry) == sounding) {
                    let voice = t < p.voiced_end.max(p.start);
                    self.fade_out(&p, t, by, rule, fade, shape, next, voice);
                }
            }
        }
        let voice = !n.freed && t < n.voiced_end.max(n.start);
        self.fade_out(&n, t, by, rule, fade, shape, next, voice);
        next
    }

    /// Line `n` faded out at `t` for entry `by` ([`Director::cut_as`]):
    /// cut in its voice where `voice` (in its tail, it was said whole).
    #[allow(clippy::too_many_arguments)]
    fn fade_out(
        &mut self,
        n: &Now,
        t: f64,
        by: usize,
        rule: CutRule,
        fade: f64,
        shape: Shape,
        next: f64,
        voice: bool,
    ) {
        // A line cut ends with its fade.
        if let Some((end, by)) = self.last_end
            && by == n.entry
        {
            self.last_end = Some((end.min(t + fade), by));
        }
        // Only a sound still playing is faded.
        if n.sound_end > t {
            self.issued += 1;
            self.commands.push(Command::Fade {
                sound: n.sound,
                entry: n.entry,
                at: t,
                seconds: fade,
                shape,
            });
            self.fades.push(Fading {
                entry: n.entry,
                line: n.line.clone(),
                from: t,
                until: (t + fade).min(n.sound_end),
            });
        }
        // Cut in its voice: in its tail, it was said whole.
        if voice {
            self.trace[n.entry].steps.push(Step::Cut {
                at: t,
                by,
                fade,
                shape,
                rule,
                next,
            });
            self.trace[n.entry].fate = Fate::SaidThenCut;
        }
    }

    /// A quit or a restart (entry `id`) at `t`: the line speaking faded,
    /// everything waiting dropped.
    fn stop(&mut self, id: usize, t: f64) {
        self.stop_with(id, t, CutRule::Stop);
    }

    /// A stop of any kind: a quit, a skip (D3), Settings over the results
    /// (D4).
    fn stop_with(&mut self, id: usize, t: f64, rule: CutRule) {
        self.cut(t, id, rule);
        let held = self.held.take().map(|h| Queued {
            entry: h.entry,
            class: Class::Remark,
            order: 0,
            until: None,
        });
        for w in std::mem::take(&mut self.waiting).into_iter().chain(held) {
            let reason = match rule {
                CutRule::Skip => Reason::Skipped { by: id },
                CutRule::Covered => Reason::Silenced { by: id },
                _ => Reason::Stopped { by: id },
            };
            self.drop_entry(w.entry, t, reason);
        }
        self.trace[id].steps.push(Step::Noted { at: t });
        self.trace[id].fate = Fate::Noted;
    }

    /// How long the play's end lines have left to say at `t`: the one
    /// speaking's voice, and the voice of each waiting behind it.
    fn end_left(&self, n: &Now, t: f64, lines: &dyn Lines) -> f64 {
        let mut left = (self.free_at(n) - t).max(0.0);
        for w in &self.waiting {
            let Some(p) = self.pending.get(&w.entry) else {
                continue;
            };
            if !p.kind.has(Tag::End) {
                continue;
            }
            left += self.next_voiced(&p.line, &p.facts, lines);
        }
        left
    }

    /// O16: entry `id`'s class, its kind's `class` or the pack's for its
    /// `line` as the rules allow it (never the opening class, which is no
    /// pack's), the trace told where the pack's is taken.
    fn pack_class(&mut self, id: usize, class: Class, line: &str, lines: &dyn Lines) -> Class {
        let Some(own) = lines
            .class(line)
            .filter(|&own| own != class && own != Class::Opening)
        else {
            return class;
        };
        let taken = match self.rules.choices.pack_class {
            PackClass::LowerOrRaise => true,
            PackClass::Lower => own < class,
            PackClass::None => false,
        };
        if !taken {
            return class;
        }
        self.trace[id].steps.push(if own < class {
            Step::Lowered {
                from: class,
                to: own,
            }
        } else {
            Step::ClassRaised {
                from: class,
                to: own,
            }
        });
        own
    }

    /// The voiced length of the take `line` would be said with next.
    fn next_voiced(&self, line: &str, facts: &Facts, lines: &dyn Lines) -> f64 {
        let n = self.said.get(line).copied().unwrap_or(0);
        lines
            .peek(line, n, facts)
            .map_or(0.0, |tk| tk.voiced.min(tk.length).max(0.0))
    }

    /// The sense a take is said with: its moment's, or the pack's for the
    /// take or its line as O3 allows (decided 2026-12-15: any).
    fn sense_of(&self, own: Sense, take: Option<Sense>, line: Option<Sense>) -> (Sense, bool) {
        let (pack, of_take) = match (take, line) {
            (Some(s), _) => (s, true),
            (None, Some(s)) => (s, false),
            (None, None) => return (own, false),
        };
        let taken = match self.rules.choices.pack_sense {
            PackSense::Any => true,
            PackSense::NeutralOnPraise => pack == Sense::Neutral && own == Sense::Praise,
            PackSense::None => false,
        };
        if taken { (pack, of_take) } else { (own, false) }
    }

    /// Entry `id` starts at `t`: whether it did (its take gone from the
    /// voice since it was decided, it is dropped).
    fn start(&mut self, id: usize, t: f64, waited: bool, lines: &mut dyn Lines) -> bool {
        let Some(p) = self.pending.remove(&id) else {
            return false;
        };
        let count = self.said.get(&p.line).copied().unwrap_or(0);
        let Some(tk) = lines.take(&p.line, count, &p.facts) else {
            // Gone from the voice since it was decided.
            let tried = vec![p.line.clone()];
            self.drop_entry(id, t, Reason::NoLine { tried });
            return false;
        };
        let sense = lines.sense(&p.line);
        self.start_with(id, t, waited, p, tk, sense);
        true
    }

    /// Entry `id`, decided as `p`, starts at `t` with take `tk` (its line
    /// given sense `line_sense` by the pack).
    fn start_with(
        &mut self,
        id: usize,
        t: f64,
        waited: bool,
        p: Pending,
        tk: TakeInfo,
        line_sense: Option<Sense>,
    ) {
        let count = self.said.get(&p.line).copied().unwrap_or(0);
        self.said.insert(p.line.clone(), count + 1);
        let take = tk.take;
        let sound = self.issued;
        self.issued += 1;
        let voiced_end = t + tk.voiced.min(tk.length).max(0.0);
        let sound_end = t + tk.length.max(0.0);
        self.commands.push(Command::Start {
            sound,
            entry: id,
            at: t,
            line: p.line.clone(),
            take,
            file: tk.file.clone(),
            voiced_end,
            sound_end,
        });
        if let Some(f) = &p.kind.family
            && let Some(&secs) = self.rules.cooldowns.get(f)
        {
            self.cooldowns.insert(f.clone(), t + secs);
        }
        if self.place == Place::Stage {
            if p.kind.has(Tag::Settles) {
                self.settled = Some(id);
            }
            if p.kind.has(Tag::PlayOutcome) {
                self.play_told = Some((id, p.line.clone()));
            }
        }
        if self.last_end.is_none_or(|(end, _)| voiced_end >= end) {
            self.last_end = Some((voiced_end, id));
        }
        if p.kind.has(Tag::Spaced) {
            self.last_remark = Some((t, id, p.kind.id.clone()));
        }
        if p.kind.has(Tag::OnceAStretch)
            && let Some(stretch) = self.trace[id].subject
        {
            self.stretch_said.insert(p.kind.id.clone(), (stretch, id));
        }
        let own = p.kind.sense;
        let (sense, of_take) = self.sense_of(own, tk.sense, line_sense);
        let e = &mut self.trace[id];
        if sense != own {
            e.steps.push(Step::SenseSet {
                from: own,
                to: sense,
                take: of_take,
            });
        }
        let waited = waited || e.steps.iter().any(|s| matches!(s, Step::Waited { .. }));
        e.steps.push(Step::Said {
            at: t,
            take,
            voiced_end,
            sound_end,
            sound,
        });
        e.fate = if waited {
            Fate::WaitedThenSaid
        } else {
            Fate::Said
        };
        e.sense = Some(sense);
        // Time run on ahead: the line said before this one may still be
        // the one sounding at a later instant (review 5, M2).
        if self.flushing
            && let Some(old) = self.now.take()
        {
            if self.before.len() == BEFORE {
                self.before.remove(0);
            }
            self.before.push(old);
        }
        self.now = Some(Now {
            entry: id,
            sound,
            class: p.class,
            order: p.kind.order,
            sense,
            kind: p.kind.id.clone(),
            line: p.line,
            start: t,
            voiced_end,
            sound_end,
            freed: false,
            milestone: p.kind.has(Tag::Milestone),
            intro: p.kind.has(Tag::Intro),
            battle: p.kind.group == Group::Battle,
            end: p.kind.has(Tag::End),
        });
    }

    fn drop_entry(&mut self, id: usize, t: f64, reason: Reason) {
        self.pending.remove(&id);
        let e = &mut self.trace[id];
        e.fate = if matches!(reason, Reason::ToldBy { .. }) {
            Fate::Told
        } else {
            Fate::Dropped
        };
        e.steps.push(Step::Dropped { at: t, reason });
    }

    fn state(&self, t: f64) -> State {
        State {
            at: t,
            speaking: self.now.as_ref().map(|n| Speaking {
                entry: n.entry,
                kind: n.kind.clone(),
                line: n.line.clone(),
                class: n.class,
                sense: n.sense,
                start: n.start,
                voiced_end: n.voiced_end,
                sound_end: n.sound_end,
            }),
            waiting: self
                .waiting
                .iter()
                .map(|w| Waiting {
                    entry: w.entry,
                    kind: self.trace[w.entry].kind.clone(),
                    class: w.class,
                    until: w.until,
                })
                .collect(),
            cooldowns: self
                .cooldowns
                .iter()
                .filter(|&(_, &u)| u > t)
                .map(|(f, &u)| Cooldown {
                    family: f.clone(),
                    until: u,
                })
                .collect(),
            retort: RetortState {
                used: self.retorts,
                limit: self.rules.retort.per_play,
                last: self.last_retort,
            },
            fading: self.fades.iter().filter(|f| f.until > t).cloned().collect(),
            held: self.held.as_ref().map(|h| Waiting {
                entry: h.entry,
                kind: self.trace[h.entry].kind.clone(),
                class: self.trace[h.entry].class.unwrap_or(Class::Remark),
                until: Some(h.until),
            }),
        }
    }

    fn snapshot(&mut self, t: f64) {
        if !self.keep_states {
            return;
        }
        let s = self.state(t);
        match self.states.last_mut() {
            Some(last) if last.at == t => *last = s,
            _ => self.states.push(s),
        }
    }

    /// Its run: the commands not drained, the trace kept with its words,
    /// the states kept.
    pub fn finish(self) -> Run {
        let mut trace: Vec<Entry> = self.trace.entries.into_iter().collect();
        if self.trace.first == 0 {
            for i in 0..trace.len() {
                let at = trace[i].place.unwrap_or(self.started);
                let words = crate::words::words(&trace[i], &trace, at, self.rules);
                trace[i].words = words;
            }
        }
        Run {
            rules: self.rules.name.clone(),
            place: self.started,
            commands: self.commands,
            trace,
            states: self.states,
        }
    }
}
