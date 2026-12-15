//! The director's run over a list of moments.

use crate::rules::{
    Action, AfterSkip, Class, Cut, EndLine, Group, Kind, PackClass, PackSense, Rules, Sense, Tag,
};
use crate::{
    Command, Cooldown, CutRule, Entry, Fading, Fate, MIN_FADE, Moment, Pack, PackLine, Place,
    Reason, RetortState, Run, Speaking, State, Step, Waiting,
};
use std::collections::BTreeMap;

/// Runs the director of `place` over `moments` (in any order: taken by
/// time, those of one instant as one frame).
///
/// A moment with a place of its own moves the director there from its
/// instant on ([`Moment::place`]): one voice going on from a play into
/// its results.
pub fn run(rules: &Rules, pack: &Pack, place: Place, moments: &[Moment]) -> Run {
    let mut d = Director::new(rules, pack, place);
    let mut order: Vec<usize> = (0..moments.len()).collect();
    order.sort_by(|&a, &b| moments[a].at.total_cmp(&moments[b].at).then(a.cmp(&b)));
    let mut i = 0;
    while i < order.len() {
        let t = moments[order[i]].at;
        let mut j = i;
        while j < order.len() && moments[order[j]].at == t {
            j += 1;
        }
        d.advance(t);
        d.frame(t, &order[i..j], moments);
        i = j;
    }
    d.advance(f64::INFINITY);
    d.finish()
}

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

#[derive(Clone, Debug)]
struct Queued {
    entry: usize,
    class: Class,
    order: u8,
    until: Option<f64>,
}

struct Director<'a> {
    rules: &'a Rules,
    /// Where it decides now; `started` where it began.
    place: Place,
    started: Place,
    lines: BTreeMap<&'a str, &'a PackLine>,
    pack: &'a Pack,
    now: Option<Now>,
    waiting: Vec<Queued>,
    cooldowns: BTreeMap<String, f64>,
    /// Takes said a line, for its rotation.
    said: BTreeMap<String, usize>,
    retorts: u32,
    last_retort: Option<f64>,
    commands: Vec<Command>,
    trace: Vec<Entry>,
    states: Vec<State>,
    /// What each entry was decided as, for the words.
    pending: BTreeMap<usize, Pending>,
    fades: Vec<Fading>,
    /// A press that skipped the reveal (D3): its entry, its instant, and
    /// whether a line has passed since (O18's First).
    skipped: Option<(usize, f64, bool)>,
    /// Settings opened over the results (D4): its entry and its place.
    silenced: Option<(usize, Place)>,
    /// O19: the results lines that passed at one instant.
    landing: (f64, u32),
}

/// What a queued or speaking entry needs to start.
#[derive(Clone, Debug)]
struct Pending {
    kind: Kind,
    line: String,
    class: Class,
}

impl<'a> Director<'a> {
    fn new(rules: &'a Rules, pack: &'a Pack, place: Place) -> Director<'a> {
        let lines = pack
            .lines
            .iter()
            .filter(|l| !l.takes.is_empty())
            .map(|l| (l.id.as_str(), l))
            .collect();
        Director {
            rules,
            place,
            started: place,
            lines,
            pack,
            now: None,
            waiting: Vec::new(),
            cooldowns: BTreeMap::new(),
            said: BTreeMap::new(),
            retorts: 0,
            last_retort: None,
            commands: Vec::new(),
            trace: Vec::new(),
            states: Vec::new(),
            pending: BTreeMap::new(),
            fades: Vec::new(),
            skipped: None,
            silenced: None,
            landing: (f64::NAN, 0),
        }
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

    /// Runs the time on to `to`: waiting moments whose window closes,
    /// the voice coming free (the best waiting moment starting), a sound
    /// ending.
    fn advance(&mut self, to: f64) {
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
            let next = [expiry, free, quiet]
                .into_iter()
                .flatten()
                .filter(|&x| x <= to)
                .min_by(f64::total_cmp);
            let Some(t) = next else { break };
            if expiry == Some(t) {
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
                self.start_waiting(t);
            } else {
                self.now = None;
            }
            self.snapshot(t);
        }
    }

    /// The voice came free at `t`: the best waiting moment still worth
    /// saying starts.
    fn start_waiting(&mut self, t: f64) {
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
            if let Some(until) = self.cooling(&p.kind, t) {
                let family = p.kind.family.clone().unwrap_or_default();
                self.drop_entry(w.entry, t, Reason::Cooldown { family, until });
                continue;
            }
            self.start(w.entry, t, true);
            return;
        }
    }

    fn cooling(&self, kind: &Kind, t: f64) -> Option<f64> {
        let family = kind.family.as_ref()?;
        self.cooldowns.get(family).copied().filter(|&u| u > t)
    }

    /// The line a moment's line resolves to in the pack.
    fn resolve(&self, line: &str) -> Result<String, Vec<String>> {
        let mut tried = vec![line.to_string()];
        if let Some(more) = self.pack.fallbacks.get(line) {
            tried.extend(more.iter().cloned());
        }
        tried
            .iter()
            .find(|l| self.lines.contains_key(l.as_str()))
            .cloned()
            .ok_or(tried)
    }

    fn frame(&mut self, t: f64, idx: &[usize], moments: &[Moment]) {
        let rules = self.rules;
        let mut frame: Vec<(Option<usize>, Moment)> =
            idx.iter().map(|&i| (Some(i), moments[i].clone())).collect();
        // The voice gone on to another place: decided there from now on.
        if let Some(p) = frame.iter().find_map(|(_, m)| m.place) {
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
            if !retorts.is_empty() {
                break;
            }
            if let Some((entry, praise)) = self.retort_for(t) {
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
            self.decide_retort(id, praise, t);
        }
        for (i, m) in frame {
            let id = self.raise(t, i, &m);
            if let Some(&by) = m.subject.and_then(|s| told.get(&s)) {
                self.drop_entry(id, t, Reason::ToldBy { by });
                continue;
            }
            self.decide(id, &m, t);
        }
        self.snapshot(t);
    }

    /// Opens an entry for a moment.
    fn raise(&mut self, t: f64, index: Option<usize>, m: &Moment) -> usize {
        let id = self.trace.len();
        let k = self.rules.kind(&m.kind);
        let state = self.state(t);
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
    fn retort_for(&self, t: f64) -> Option<(&'a Kind, usize)> {
        let r = &self.rules.retort;
        let kind = self.rules.kinds.iter().find(|k| k.has(Tag::Retort))?;
        if !r.enabled || t < r.not_before || self.retorts >= r.per_play {
            return None;
        }
        if self.last_retort.is_some_and(|l| t - l < r.cooldown) {
            return None;
        }
        let n = self.now.as_ref()?;
        let allowed = match self.place {
            Place::Play => true,
            Place::Stage => r.in_stage && !n.battle,
            Place::Replay | Place::Playtest => true,
            Place::Results | Place::Select | Place::Watched | Place::Calibration => false,
        };
        let line = kind.line.as_deref()?;
        if !allowed || n.sense != Sense::Praise || self.resolve(line).is_err() {
            return None;
        }
        (t >= n.start && t <= n.voiced_end + r.window).then_some((kind, n.entry))
    }

    fn decide_retort(&mut self, id: usize, praise: usize, t: f64) {
        let kind = self.rules.kind(&self.trace[id].kind).cloned();
        let Some(kind) = kind else { return };
        let Some(line) = kind.line.clone().and_then(|l| self.resolve(&l).ok()) else {
            return;
        };
        let voiced_end = self.now.as_ref().map_or(t, |n| n.voiced_end);
        let until = voiced_end + self.rules.retort.window;
        self.trace[id].line = Some(line.clone());
        self.trace[id].until = Some(until);
        self.pending.insert(
            id,
            Pending {
                kind: kind.clone(),
                line,
                class: kind.class,
            },
        );
        let speaking = self.now.as_ref().is_some_and(|n| n.entry == praise) && !self.free(t);
        if !speaking {
            self.start(id, t, false);
        } else if self.rules.retort.cuts {
            let next = self.cut(t, id, CutRule::Retort);
            self.start(id, next, false);
        } else {
            self.queue(id, kind.class, kind.order, Some(until), t);
        }
        self.retorts += 1;
        self.last_retort = Some(t);
    }

    fn decide(&mut self, id: usize, m: &Moment, t: f64) {
        let Some(kind) = self.rules.kind(&m.kind).cloned() else {
            self.drop_entry(id, t, Reason::UnknownKind);
            return;
        };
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
        if kind.group == Group::Results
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
        if !self.rules.told_in(&kind, self.place) {
            self.drop_entry(id, t, Reason::NotHere);
            return;
        }
        if kind.has(Tag::Stop) {
            self.stop(id, t);
            return;
        }
        let Some(wanted) = m.line.clone().or_else(|| kind.line.clone()) else {
            self.trace[id].steps.push(Step::Noted { at: t });
            self.trace[id].fate = Fate::Noted;
            return;
        };
        let line = match self.resolve(&wanted) {
            Ok(line) => line,
            Err(tried) => {
                self.drop_entry(id, t, Reason::NoLine { tried });
                return;
            }
        };
        if line != wanted {
            self.trace[id].steps.push(Step::FellBack {
                wanted,
                said: line.clone(),
            });
        }
        // O16: the pack's class for its line, as the rules allow it (never
        // the opening class, which is no pack's).
        let mut class = kind.class;
        if let Some(own) = self.lines[line.as_str()].class
            && own != class
            && own != Class::Opening
        {
            let taken = match self.rules.choices.pack_class {
                PackClass::LowerOrRaise => true,
                PackClass::Lower => own < class,
                PackClass::None => false,
            };
            if taken {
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
                class = own;
            }
        }
        self.trace[id].class = Some(class);
        self.trace[id].line = Some(line.clone());
        if kind.group == Group::Results
            && let Some((_, at, passed)) = &mut self.skipped
            && *at == t
        {
            *passed = true;
        }
        // O19: at most so many results lines of one landing.
        if kind.group == Group::Results && !kind.has(Tag::Cheer) {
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
        // take it would be said with.
        if kind.has(Tag::Ahead)
            && let Some(by) = m.until
        {
            let voiced = self.next_voiced(&line);
            if by - voiced < t {
                self.drop_entry(id, t, Reason::NoTime { by, voiced });
                return;
            }
            until = Some(by - voiced);
        }
        self.trace[id].until = until;
        if let Some(until) = self.cooling(&kind, t) {
            let family = kind.family.clone().unwrap_or_default();
            self.drop_entry(id, t, Reason::Cooldown { family, until });
            return;
        }
        let order = kind.order;
        self.pending.insert(
            id,
            Pending {
                kind: kind.clone(),
                line,
                class,
            },
        );
        if self.free(t) && self.waiting.is_empty() {
            self.start(id, t, false);
            return;
        }
        let Some(n) = self.now.clone() else {
            self.start(id, t, false);
            return;
        };
        if self.free(t) {
            // Free, with others waiting for this very instant: queue and
            // let the best go.
            self.queue(id, class, order, until, t);
            self.start_waiting(t);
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
        // over it.
        if n.end && kind.group == Group::Results && !kind.has(Tag::End) {
            let left = self.end_left(&n, t);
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
                        self.start(id, next, false);
                    } else {
                        self.queue(id, class, order, until, t);
                        self.start_waiting(next);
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
                self.start(id, next, false);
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
        let fade = if fade.is_finite() {
            fade.max(MIN_FADE)
        } else {
            MIN_FADE
        };
        let next = t + if next_after.is_finite() {
            next_after.max(0.0)
        } else {
            0.0
        };
        let Some(n) = self.now.take() else { return t };
        // Only a sound still playing is faded.
        if n.sound_end > t {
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
        if !n.freed && t < n.voiced_end.max(n.start) {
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
        next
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
        for w in std::mem::take(&mut self.waiting) {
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
    fn end_left(&self, n: &Now, t: f64) -> f64 {
        let mut left = (self.free_at(n) - t).max(0.0);
        for w in &self.waiting {
            let Some(p) = self.pending.get(&w.entry) else {
                continue;
            };
            if !p.kind.has(Tag::End) {
                continue;
            }
            if let Some(l) = self.lines.get(p.line.as_str()) {
                let n_said = self.said.get(&p.line).copied().unwrap_or(0);
                let tk = &l.takes[n_said % l.takes.len()];
                left += tk.voiced.min(tk.length).max(0.0);
            }
        }
        left
    }

    /// The voiced length of the take `line` would be said with next.
    fn next_voiced(&self, line: &str) -> f64 {
        let Some(l) = self.lines.get(line) else {
            return 0.0;
        };
        let n = self.said.get(line).copied().unwrap_or(0);
        let tk = &l.takes[n % l.takes.len()];
        tk.voiced.min(tk.length).max(0.0)
    }

    /// The sense a take is said with: its moment's, or the pack's for the
    /// take or its line as O3 allows (decided 2026-12-15: any).
    fn sense_of(&self, own: Sense, line: &crate::PackLine, take: usize) -> (Sense, bool) {
        let tk = &line.takes[take];
        let (pack, of_take) = match (tk.sense, line.sense) {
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

    fn start(&mut self, id: usize, t: f64, waited: bool) {
        let p = self.pending[&id].clone();
        let pack_line = self.lines[p.line.as_str()];
        let count = self.said.entry(p.line.clone()).or_insert(0);
        let take = *count % pack_line.takes.len();
        *count += 1;
        let tk = &pack_line.takes[take];
        let sound = self.commands.len();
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
        let own = p.kind.sense;
        let (sense, of_take) = self.sense_of(own, pack_line, take);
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
        }
    }

    fn snapshot(&mut self, t: f64) {
        let s = self.state(t);
        match self.states.last_mut() {
            Some(last) if last.at == t => *last = s,
            _ => self.states.push(s),
        }
    }

    fn finish(mut self) -> Run {
        for i in 0..self.trace.len() {
            let at = self.trace[i].place.unwrap_or(self.started);
            let words = crate::words::words(&self.trace[i], &self.trace, at);
            self.trace[i].words = words;
        }
        Run {
            rules: self.rules.name.clone(),
            place: self.started,
            commands: self.commands,
            trace: self.trace,
            states: self.states,
        }
    }
}
