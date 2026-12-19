//! A kept play's announcer log, made as the play goes ([`Recorder`]) and
//! said again by its replay ([`Replayed`]; plan `announcer-revamp`,
//! section 2.22): with the same announcer and every take as it was, the
//! stored lines at their stored times, cut where they were cut, no logic
//! run ([`Made::Stored`]); with another announcer, or a take gone or
//! changed, the stored moments told by the director of the day, its takes
//! drawn from shuffles of the stored seed ([`Made::Seeded`]). How a
//! shell makes a play's or a replay's voice: [`PlayVoice`],
//! [`ReplayAsk::decide`], [`Plan::make`], [`values_for`].

use ddi_library::announcer::{Kept, Line};
use ddi_library::path::RelPathBuf;
use ddi_ui::state::settings::{ParamValue, Values};
use ddi_voice_director::Moment as Raised;

use super::log::{AnnouncerLog, LogAnnouncer, LogCut, LogLine, LogMoment, LogTake, TakeId, to_us};
use super::{Bags, For, Made, Shuffles, Timing};

/// The moments and lines a play may keep before its log's vectors grow.
const RESERVED: usize = 64;

/// The director's sounds the recorder remembers by number, for a cut:
/// the last started.
const SOUNDS: usize = 8;

/// What a play's announcer saw and said, as it goes: its log once the
/// play is kept ([`Recorder::log`]).
#[derive(Clone, Debug)]
pub(super) struct Recorder {
    moments: Vec<LogMoment>,
    /// The director's entry of each moment, rising.
    entries: Vec<usize>,
    lines: Vec<LogLine>,
    /// The director's sound of each line said last, and the line.
    sounds: Vec<(usize, usize)>,
}

impl Recorder {
    pub(super) fn new() -> Recorder {
        Recorder {
            moments: Vec::with_capacity(RESERVED),
            entries: Vec::with_capacity(RESERVED),
            lines: Vec::with_capacity(RESERVED),
            sounds: Vec::with_capacity(SOUNDS),
        }
    }

    /// Moment `m`, raised as the director's entry `entry`.
    pub(super) fn moment(&mut self, entry: usize, m: &Raised, timing: &Timing) {
        if self.entries.last().is_some_and(|&e| e >= entry) {
            return;
        }
        let kind = super::rules().kind(&m.kind);
        self.entries.push(entry);
        self.moments.push(LogMoment {
            at: to_us(timing.song_at(m.at)),
            kind: m.kind.clone(),
            class: kind.map(|k| k.class),
            sense: kind.map(|k| k.sense),
            until: m.until.map(|u| to_us(timing.song_at(u))),
            subject: m.subject,
            line: m.line.clone(),
        });
    }

    /// The line of entry `entry` started at `at` (the audio clock), its
    /// voice ending at `end`, as the director's sound `sound`, with take
    /// `take` (none: the shell named no file, and the line is not kept).
    pub(super) fn start(
        &mut self,
        entry: usize,
        sound: usize,
        line: &str,
        take: Option<&TakeId>,
        (at, end): (f64, f64),
        timing: &Timing,
    ) {
        let (Ok(moment), Some(take)) = (self.entries.binary_search(&entry), take) else {
            return;
        };
        if self.sounds.len() == SOUNDS {
            self.sounds.remove(0);
        }
        self.sounds.push((sound, self.lines.len()));
        self.lines.push(LogLine {
            moment: moment as u32,
            line: line.to_string(),
            take: take.clone(),
            start: to_us(timing.song_at(at)),
            end: Some(to_us(timing.song_at(end))),
            cut: None,
        });
    }

    /// The director's sound `sound` faded out from `at` over `fade`
    /// seconds.
    pub(super) fn cut(&mut self, sound: usize, at: f64, fade: f64, timing: &Timing) {
        if let Some(&(_, i)) = self.sounds.iter().find(|(s, _)| *s == sound)
            && let Some(l) = self.lines.get_mut(i)
        {
            l.cut = Some(LogCut {
                at: to_us(timing.song_at(at)),
                fade: to_us(fade),
            });
        }
    }

    /// The log so far, by the rules named `rules` (its level's), of a
    /// voice made as `made` says: a play's alone
    /// ([`Made::Play`]: its announcer and seed), with the takes its voice
    /// drew for the results' lines, `results` ([`super::Voice::results_takes`]).
    pub(super) fn log(
        &self,
        rules: &str,
        made: Option<&Made>,
        results: Vec<(Line, TakeId)>,
    ) -> Option<AnnouncerLog> {
        let Some(Made::Play { id, choice, seed }) = made else {
            return None;
        };
        Some(AnnouncerLog {
            moments: self.moments.clone(),
            lines: self.lines.clone(),
            results: results
                .into_iter()
                .map(|(line, take)| LogTake {
                    line: line.folder(),
                    take,
                })
                .collect(),
            ..AnnouncerLog::new(
                *seed,
                rules,
                LogAnnouncer {
                    id: id.clone(),
                    choice: choice.clone(),
                },
            )
        })
    }
}

/// What a replay does in its time with a kept play's log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// Line `i` starts.
    Start(usize),
    /// Line `i` is cut.
    Cut(usize),
}

/// A kept play's log, said again.
#[derive(Clone, Debug)]
pub(super) struct Replayed {
    pub(super) log: AnnouncerLog,
    /// The stored lines' starts and cuts, in their order (a cut before a
    /// start of the same instant), each at its song second.
    pub(super) steps: Vec<(f64, Step)>,
    pub(super) next_step: usize,
    pub(super) next_moment: usize,
    /// Each line's entry as said again.
    pub(super) entries: Vec<Option<usize>>,
    /// The voice said how it was made, and what had passed by then was
    /// let go.
    pub(super) began: bool,
    /// The entry last said by a take replaced ([`super::Mended`]), cut
    /// where the log starts the next line while it still speaks.
    pub(super) replacing: Option<usize>,
    /// Its lines put on the audio clock ahead of the frame that reaches
    /// them (round EA, A1), and the voice's gain they were put there at
    /// (`None` before the first frame).
    pub(super) ahead: Vec<Ahead>,
    pub(super) ahead_volume: Option<f32>,
    /// The stored line waiting for its take not decoded at its time
    /// (round EA, A2): its index in the log and its audio time.
    pub(super) late: Option<(usize, f64)>,
    /// The voice's time of its last frame (review 6, L2: where a line
    /// still waiting is left out at the replay's end).
    pub(super) frame: f64,
    /// Each line's saying of its folder, from 0: how many lines before it
    /// the log says it (review 6, M1: worked out once, never per frame).
    said: Vec<usize>,
    /// The first step not put on the audio clock ahead for good
    /// ([`super::Announcer::start_ahead`]'s cursor; review 6, M1): those
    /// before it from [`Replayed::next_step`] are on the clock, or never
    /// will be.
    pub(super) looked: usize,
    /// TESTS: the steps [`super::Announcer::start_ahead`] looked at and
    /// the sounds ahead looked through, every frame summed.
    #[cfg(test)]
    pub(super) work: usize,
}

/// A stored line put on the audio clock ahead ([`super::REPLAY_AHEAD`]):
/// its index in the log, its take, its sound and its audio time.
#[derive(Clone, Debug)]
pub(super) struct Ahead {
    pub(super) line: usize,
    pub(super) take: Option<TakeId>,
    pub(super) sound: ddi_platform::SoundId,
    pub(super) at: f64,
}

/// The kinds a play's opening is told by: placed by the play's start,
/// never by its moments (a replay over another announcer places it
/// again by that announcer's lengths), as the rules say
/// ([`ddi_voice_director::Kind::opens_play`]).
pub(super) fn opening(kind: &str) -> bool {
    super::rules().kind(kind).is_some_and(|k| k.opens_play())
}

impl Replayed {
    pub(super) fn new(log: AnnouncerLog) -> Replayed {
        let mut steps: Vec<(f64, Step)> = Vec::with_capacity(log.lines.len() * 2);
        for (i, l) in log.lines.iter().enumerate() {
            steps.push((l.start, Step::Start(i)));
            if let Some(c) = l.cut {
                steps.push((c.at, Step::Cut(i)));
            }
        }
        steps.sort_by(|a, b| {
            a.0.total_cmp(&b.0)
                .then_with(|| matches!(b.1, Step::Cut(_)).cmp(&matches!(a.1, Step::Cut(_))))
        });
        let mut sayings = std::collections::HashMap::<&str, usize>::new();
        let said = (log.lines.iter())
            .map(|l| {
                let n = sayings.entry(l.line.as_str()).or_default();
                *n += 1;
                *n - 1
            })
            .collect();
        Replayed {
            entries: vec![None; log.lines.len()],
            said,
            looked: 0,
            log,
            steps,
            next_step: 0,
            next_moment: 0,
            began: false,
            replacing: None,
            ahead: Vec::new(),
            ahead_volume: None,
            late: None,
            frame: f64::NEG_INFINITY,
            #[cfg(test)]
            work: 0,
        }
    }

    /// What says stored line `i` on `voice` (the one place a stored
    /// replay asks; review 6, M1): its line and its take as it was, or
    /// what replaces it in this saying ([`super::Voice::stored_slot`]);
    /// `None` where its folder is no line or its take is not decoded yet.
    pub(super) fn sound_of<B>(
        &self,
        voice: &super::Voice<B>,
        i: usize,
    ) -> Option<(Line, super::Replacement)> {
        let l = &self.log.lines[i];
        let line = Line::parse(&l.line)?;
        Some((line, voice.stored_slot(line, &l.take, self.said[i])?))
    }

    /// The play opened with a quick restart's line (a moment of a kind
    /// the rules tag [`ddi_voice_director::Tag::Restart`]).
    pub(super) fn restarted(&self) -> bool {
        self.log.moments.iter().any(|m| {
            super::rules()
                .kind(&m.kind)
                .is_some_and(|k| k.has(ddi_voice_director::Tag::Restart))
        })
    }

    /// Lets go of what was due before `now` (the audio clock): the voice
    /// said how it was made only then.
    pub(super) fn begin(&mut self, now: f64, timing: &Timing) {
        if std::mem::replace(&mut self.began, true) {
            return;
        }
        while self
            .steps
            .get(self.next_step)
            .is_some_and(|(at, _)| timing.at(*at) < now)
        {
            self.next_step += 1;
        }
        while self
            .log
            .moments
            .get(self.next_moment)
            .is_some_and(|m| timing.at(m.at) < now)
        {
            self.next_moment += 1;
        }
    }
}

/// The kinds the director raises itself (the retort, answering a
/// mistake): kept in the log for their lines, never raised again by a
/// replay that tells the stored moments.
pub(super) fn by_director(kind: &str) -> bool {
    super::rules()
        .kind(kind)
        .is_some_and(|k| k.has(ddi_voice_director::Tag::Retort))
}

/// The moment of an entry the director raised itself, as the log keeps
/// it.
pub(super) fn of_entry(e: &ddi_voice_director::Entry) -> Raised {
    Raised {
        at: e.at,
        kind: e.kind.clone(),
        line: None,
        subject: e.subject,
        until: None,
        source: None,
        place: None,
        facts: Default::default(),
    }
}

/// Stored moment `m` raised again at `at` on this play's audio clock.
pub(super) fn raised(m: &LogMoment, at: f64, timing: &Timing) -> Raised {
    Raised {
        at,
        kind: m.kind.clone(),
        line: m.line.clone(),
        subject: m.subject,
        until: m.until.map(|u| timing.at(u)),
        source: None,
        place: None,
        facts: Default::default(),
    }
}

/// How a replay's voice is made (plan `announcer-revamp`, section 2.22).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReplayVoice {
    /// The kept play's own announcer `key`, its log's takes
    /// ([`stored_takes`]) each checked as it is read ([`Reading`]): each
    /// as it was, the voice says it ([`Made::Stored`]); one gone or
    /// changed replaced by its line's takes as [`ReplayVoice::Seeded`]
    /// draws them, resolved with the play's own choices ([`values_for`]).
    Stored { key: String, seed: u64 },
    /// Announcer `key`, not the play's, its takes drawn from shuffles
    /// of the kept play's `seed` ([`Made::Seeded`]).
    Seeded { key: String, seed: u64 },
    /// No log that tells this replay: announcer `key` as a play's, its
    /// lines worked out from the play's inputs as before the log.
    Fresh { key: String },
}

/// A replay's voice: the play's own announcer `own` where `installed`
/// says it is (the log's, else the one the record's settings name), else
/// the player's `current` one; none where the player's announcer is off,
/// whatever the play had. `log`: the play's announcer log, where it tells
/// this replay (`ddi_ui::state::history::Replaying::told`).
pub fn replay_voice(
    log: Option<&AnnouncerLog>,
    own: Option<&str>,
    current: Option<&str>,
    installed: impl Fn(&str) -> bool,
) -> Option<ReplayVoice> {
    let current = current?;
    let own = log.map(|l| l.announcer.id.as_str()).or(own);
    let key = own.filter(|k| installed(k)).unwrap_or(current).to_string();
    Some(match log {
        Some(l) if Some(key.as_str()) == own => ReplayVoice::Stored { key, seed: l.seed },
        Some(l) => ReplayVoice::Seeded { key, seed: l.seed },
        None => ReplayVoice::Fresh { key },
    })
}

/// A kept play's replay's voice, asked for (both shells': [`PlayVoice`]).
#[derive(Clone, Debug)]
pub struct ReplayAsk {
    /// Its announcer log, where it tells the replay
    /// (`ddi_ui::state::history::Replay::announcer_log`).
    pub log: Option<AnnouncerLog>,
    /// The announcer its record's settings name (a play kept before the
    /// log, or without one).
    pub own: Option<String>,
}

impl ReplayAsk {
    /// The announcer, its takes and its play's choices (its own
    /// announcer's), the player's announcer `current`, `installed` saying
    /// which are ([`replay_voice`]).
    pub fn decide(
        self,
        current: String,
        installed: impl Fn(&str) -> bool,
    ) -> (String, Takes, Option<String>) {
        let Some(voice) = replay_voice(
            self.log.as_ref(),
            self.own.as_deref(),
            Some(&current),
            installed,
        ) else {
            return (current, Takes::Play, None);
        };
        let takes = Takes::of_replay(&voice, self.log.as_ref());
        match voice {
            ReplayVoice::Stored { key, .. } => (key, takes, self.log.map(|l| l.announcer.choice)),
            ReplayVoice::Seeded { key, .. } | ReplayVoice::Fresh { key } => (key, takes, None),
        }
    }
}

/// The announcers a shell listed: those whose records read, and whether
/// it read every one it holds (round R5D). A listing that failed is not
/// an empty one, nor one that left a record unread a whole one: an
/// announcer missing from either may well be installed, and nothing is
/// decided as if it were not (the player's choice let go of, a replay
/// told by another announcer than its own).
#[derive(Clone, Debug, Default)]
pub struct Listed {
    pub kept: Vec<Kept>,
    /// Every record read.
    pub whole: bool,
}

impl Listed {
    /// The announcers of `records` as a store keeps them, each its
    /// JSON (`None`: not text): whole where every one reads.
    pub fn of_records(records: impl IntoIterator<Item = Option<String>>) -> Listed {
        let mut whole = true;
        let kept = records
            .into_iter()
            .filter_map(|r| {
                let read = serde_json::from_str(&r?).ok();
                whole &= read.is_some();
                read
            })
            .collect();
        Listed { kept, whole }
    }

    /// Whether announcer `key` is known not to be installed by
    /// `listing` (`Err`: the listing failed, why): only a whole listing
    /// without it says so.
    pub fn lacks(listing: &Result<Listed, String>, key: &str) -> bool {
        listing
            .as_ref()
            .is_ok_and(|l| l.whole && !l.kept.iter().any(|k| k.key() == key))
    }
}

impl ReplayAsk {
    /// [`ReplayAsk::decide`] by a shell's `listing` of its announcers
    /// (the web's): the play's own announcer asked for unless the
    /// listing says it is gone ([`Listed::lacks`]); where it cannot be
    /// opened after all, the voice is not loaded, and said so as any
    /// voice's failure is.
    pub fn decide_listed(
        self,
        current: String,
        listing: &Result<Listed, String>,
    ) -> (String, Takes, Option<String>) {
        self.decide(current, |k| !Listed::lacks(listing, k))
    }
}

/// A play's voice, as both shells ask for it: announcer `key`'s sounds
/// `of` the play, drawn as `takes` says; a kept play's `replay` decided
/// where the announcers are looked for ([`ReplayAsk::decide`]).
#[derive(Clone, Debug)]
pub struct PlayVoice {
    pub key: String,
    pub of: For,
    pub takes: Takes,
    pub replay: Option<ReplayAsk>,
}

impl PlayVoice {
    /// The voice of a play of `song`'s chart `chart` under `settings`,
    /// with their announcer `key`: a practice stage's (`stage`) the
    /// battle's lines, not a play's routine. A kept play's `replay`: its
    /// own announcer where it is installed, as its log has it (plan
    /// `announcer-revamp`, section 2.22), else the player's (`current`,
    /// asked for a replay alone; none: `key`).
    pub fn of_play(
        key: String,
        settings: &ddi_ui::state::settings::Settings,
        song: &ddi_chart::Song,
        chart: usize,
        stage: bool,
        replay: Option<&ddi_ui::state::history::Replay>,
        current: impl FnOnce() -> Option<String>,
    ) -> PlayVoice {
        let played = song.charts.get(chart);
        let notes = played.map_or(0, |c| c.notes.len() as u32);
        let ddi = played.is_some_and(|c| super::plays_ddi(settings, c));
        let (of, takes) = if stage {
            (For::Stage, Takes::Run)
        } else {
            (For::Play { notes, ddi }, Takes::Play)
        };
        let replay = replay.map(|r| ReplayAsk {
            log: r
                .announcer_log(song)
                .as_deref()
                .and_then(AnnouncerLog::read),
            own: Some(key.clone()),
        });
        let key = match &replay {
            Some(_) => current().unwrap_or(key),
            None => key,
        };
        PlayVoice {
            key,
            of,
            takes,
            replay,
        }
    }
}

/// What a voice decodes and how it was made (both shells').
#[derive(Clone, Debug)]
pub struct Plan {
    /// How it was made, where it says ([`super::Voice::set_made`]).
    pub made: Option<Made>,
    /// The sounds to decode, by line.
    pub wanted: Vec<(Line, Vec<RelPathBuf>)>,
    /// A stored voice's takes, each checked as it is read
    /// ([`Made::Stored`], [`Reading`]).
    pub checks: Checks,
}

impl Plan {
    /// Announcer `key`'s sounds, resolved as `kept`, `of` a play, a stage
    /// or song select, drawn as `takes` says: a replay's own announcer's
    /// stored takes (plan `announcer-revamp`, section 2.22), the voice a
    /// stored one from the start, each take checked as it is read
    /// ([`Reading`]: round EA, A2); else drawn ([`draw`]) from the run's
    /// turns, which `run` hands to what it is given (`false`: not at
    /// hand, and no plan).
    pub fn make(
        takes: &Takes,
        key: &str,
        kept: &Kept,
        of: For,
        run: impl FnOnce(&mut dyn FnMut(&mut Bags)) -> bool,
    ) -> Option<Plan> {
        if let Takes::Replay {
            stored: Some(stored),
            seed,
        } = takes
        {
            let draws = of.wanted(kept, &mut Shuffles::new(*seed));
            return Some(Plan {
                made: Some(Made::Stored),
                wanted: stored_wanted_of(stored, &draws),
                checks: Checks::new(stored, draws),
            });
        }
        let mut drawn = None;
        if !run(&mut |bags| drawn = Some(draw(takes, key, kept, of, bags))) {
            return None;
        }
        let (made, wanted) = drawn?;
        Some(Plan {
            made,
            wanted,
            checks: Checks::default(),
        })
    }

    /// Its sounds to read, in the order asked for ([`Reading`]).
    pub fn reading(&self) -> Reading {
        Reading::new(&self.wanted, self.checks.clone())
    }
}

/// A stored voice's takes (round FD, item 6; round EA, A2): each found
/// at its path with its bytes as they were said as it was; one gone or
/// changed replaced for its own sayings by its line's takes as a replay
/// with another announcer draws them ([`super::Mended`]), take by take as each
/// is read.
#[derive(Clone, Debug, Default)]
pub struct Checks {
    /// Each stored take, in the order first said ([`stored_takes`]).
    stored: Vec<(Line, TakeId)>,
    /// Each one's check so far.
    checked: Vec<Check>,
    /// Each line's takes as drawn from the play's seed.
    draws: Vec<(Line, Vec<RelPathBuf>)>,
    /// The drawn takes asked for, by line and path.
    asked: std::collections::BTreeSet<(Line, String)>,
}

impl Checks {
    fn new(stored: &[(Line, TakeId)], draws: Vec<(Line, Vec<RelPathBuf>)>) -> Checks {
        Checks {
            stored: stored.to_vec(),
            checked: vec![Check::Pending; stored.len()],
            draws,
            asked: Default::default(),
        }
    }
}

/// A stored take's check ([`Checks`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Check {
    /// Not read yet.
    Pending,
    /// Read, and found as it was.
    Found,
    /// Read, gone or changed: replaced ([`Mend`]).
    Replaced,
}

/// A stored take found gone or changed as it was read ([`Reading::read`]):
/// what replaces it ([`super::Voice::mend`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mend {
    /// Its place among the stored takes, in the order first said.
    pub order: usize,
    pub line: Line,
    /// The take as stored.
    pub take: TakeId,
    /// Its line's takes as drawn from the play's seed, by path (none:
    /// the line has none any more).
    pub drawn: Vec<String>,
    /// How many of them are read and decoded for it (asked for next).
    pub more: usize,
}

/// A sound to read ([`Reading`]): of `line`, the `rank`th of those asked
/// for of it, from `file`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Job {
    pub line: Line,
    pub rank: usize,
    pub file: RelPathBuf,
    /// The stored take it checks, by its place ([`Checks`]).
    check: Option<usize>,
}

/// What a sound read is ([`Reading::read`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Read {
    /// To decode: its file's take, worked out once from its bytes (the
    /// shells' key for the sounds kept decoded, [`super::cache`]), and
    /// again as `take` where named ([`Takes::named`]; a stored take
    /// checked always).
    Decode { id: TakeId, take: Option<TakeId> },
    /// A stored take not as it was: replaced so (its line's takes drawn
    /// asked for next).
    Mend(Mend),
    /// Not read.
    Failed,
}

/// A voice's sounds still to read, in the order asked for, both shells'
/// (round EA, A2): a stored voice's takes checked as each is read, so
/// that each is ready for its lines as soon as it is decoded, the
/// opening's first (the order the log first says them).
#[derive(Clone, Debug, Default)]
pub struct Reading {
    jobs: std::collections::VecDeque<Job>,
    checks: Checks,
}

impl Reading {
    /// The sounds `wanted`, by line, each its rank among its line's; a
    /// stored take among them checked by `checks`.
    pub fn new(wanted: &[(Line, Vec<RelPathBuf>)], mut checks: Checks) -> Reading {
        let mut jobs = std::collections::VecDeque::new();
        let mut checking = vec![false; checks.stored.len()];
        for (line, files) in wanted {
            for (rank, file) in files.iter().enumerate() {
                let check = (checks.stored.iter().zip(&checking))
                    .position(|((l, t), &c)| !c && l == line && t.path == file.as_str());
                match check {
                    Some(k) => checking[k] = true,
                    None => {
                        checks.asked.insert((*line, file.to_string()));
                    }
                }
                jobs.push_back(Job {
                    line: *line,
                    rank,
                    file: file.clone(),
                    check,
                });
            }
        }
        Reading { jobs, checks }
    }

    /// The next sound to read.
    pub fn next_job(&mut self) -> Option<Job> {
        self.jobs.pop_front()
    }

    /// `job`'s file read as `bytes` (`None`: gone or not read), its take
    /// named where `named` ([`Takes::named`]): a stored take checked (as
    /// it was: decoded as such; else replaced, its line's drawn takes
    /// asked for next), any other decoded.
    pub fn read(&mut self, job: &Job, bytes: Option<&[u8]>, named: bool) -> Read {
        let Some(k) = job.check else {
            return match bytes {
                Some(b) => {
                    let id = TakeId::of(job.file.as_str(), b);
                    let take = named.then(|| id.clone());
                    Read::Decode { id, take }
                }
                None => Read::Failed,
            };
        };
        let c = &mut self.checks;
        let (line, take) = c.stored[k].clone();
        if bytes.is_some_and(|b| TakeId::of(&take.path, b) == take) {
            c.checked[k] = Check::Found;
            return Read::Decode {
                id: take.clone(),
                take: Some(take),
            };
        }
        c.checked[k] = Check::Replaced;
        let files = (c.draws.iter())
            .find(|(l, _)| *l == line)
            .map(|(_, f)| f.clone())
            .unwrap_or_default();
        let ranked = (c.stored.iter()).filter(|(l, _)| *l == line).count();
        let mut more = Vec::new();
        for (i, f) in files.iter().enumerate() {
            let standing = (c.stored.iter().zip(&c.checked)).any(|((l, t), &check)| {
                *l == line && t.path == f.as_str() && check != Check::Replaced
            });
            if !standing && c.asked.insert((line, f.to_string())) {
                more.push(Job {
                    line,
                    rank: ranked + i,
                    file: f.clone(),
                    check: None,
                });
            }
        }
        let mend = Mend {
            order: k,
            line,
            take,
            drawn: files.iter().map(ToString::to_string).collect(),
            more: more.len(),
        };
        for j in more.into_iter().rev() {
            self.jobs.push_front(j);
        }
        Read::Mend(mend)
    }
}

/// The takes a [`ReplayVoice::Stored`] voice decodes: each stored take
/// of each line once, in the order first said, then the results' lines'
/// as drawn (a log of version 2; a version 1 log's are drawn,
/// [`stored_wanted_of`]).
pub fn stored_takes(log: &AnnouncerLog) -> Vec<(Line, TakeId)> {
    ddi_voice_director::log::first_of_each(
        log.takes()
            .into_iter()
            .chain(log.results.iter().map(|r| (r.line.as_str(), &r.take)))
            .filter_map(|(line, take)| Some((Line::parse(line)?, take.clone()))),
    )
}

/// How a voice's takes are drawn (plan `announcer-revamp`, section 2.22).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Takes {
    /// From the run's turns ([`Bags`]): song select's, a stage's.
    Run,
    /// A play's: from the run's turns too; its log keeps the takes said
    /// and those drawn for the results, and a seed of its own drawn from
    /// the run's ([`Bags::play_seed`], [`Made::Play`]) for a replay
    /// told with another announcer.
    Play,
    /// A kept play's replay ([`ReplayVoice`]): its `stored` takes where
    /// there are (the play's own announcer) and each reads as it was
    /// ([`Plan::make`], the shell reading them); else from
    /// shuffles of the play's `seed` ([`Shuffles`], [`Made::Seeded`]).
    Replay {
        seed: u64,
        stored: Option<Vec<(Line, TakeId)>>,
    },
}

impl Takes {
    /// A replay's, as [`replay_voice`] has it made: `None` for one whose
    /// log does not tell it (a play's, as before the log).
    pub fn of_replay(voice: &ReplayVoice, log: Option<&AnnouncerLog>) -> Takes {
        match (voice, log) {
            (ReplayVoice::Stored { seed, .. }, Some(log)) => Takes::Replay {
                seed: *seed,
                stored: Some(stored_takes(log)),
            },
            (ReplayVoice::Seeded { seed, .. }, _) | (ReplayVoice::Stored { seed, .. }, None) => {
                Takes::Replay {
                    seed: *seed,
                    stored: None,
                }
            }
            (ReplayVoice::Fresh { .. }, _) => Takes::Play,
        }
    }

    /// Each sound's take (its path and a hash of its bytes) is wanted:
    /// a play's, for its log.
    pub fn named(&self) -> bool {
        !matches!(self, Takes::Run)
    }
}

/// The sounds announcer `key`, resolved as `kept`, decodes `of` a play,
/// a stage or song select, drawn as `takes` says (the stored takes
/// already found otherwise: [`Made::Stored`] is the shell's), and how the
/// voice was made: `run` the run's turns, looked at (the voice's
/// [`super::Voice::on_heard`] moves them on).
pub fn draw(
    takes: &Takes,
    key: &str,
    kept: &Kept,
    of: For,
    run: &mut Bags,
) -> (Option<Made>, Vec<(Line, Vec<RelPathBuf>)>) {
    match takes {
        Takes::Run => (None, of.wanted(kept, run)),
        Takes::Play => {
            let seed = run.play_seed();
            let made = Made::Play {
                id: key.to_string(),
                choice: kept.choice.clone(),
                seed,
            };
            (Some(made), of.wanted(kept, run))
        }
        Takes::Replay { seed, .. } => (
            Some(Made::Seeded),
            of.wanted(kept, &mut Shuffles::new(*seed)),
        ),
    }
}

/// TESTS: a [`ReplayVoice::Stored`] voice's sounds:
/// [`stored_wanted_of`] the takes announcer `kept` draws `of` the play
/// from shuffles of its `seed` (as [`Plan::make`] makes them).
#[cfg(test)]
pub(crate) fn stored_wanted(
    stored: &[(Line, TakeId)],
    kept: &Kept,
    of: For,
    seed: u64,
) -> Vec<(Line, Vec<RelPathBuf>)> {
    stored_wanted_of(stored, &of.wanted(kept, &mut Shuffles::new(seed)))
}

/// A [`ReplayVoice::Stored`] voice's sounds: each stored take's path
/// under its line, in the order first said ([`stored_takes`]: the
/// results' lines' too, which a log of version 2 holds); then the
/// results' lines no log holds (a version 1 log's: the play is kept
/// before they are said), as `draws` has them (the play's announcer's
/// takes drawn `of` the play from shuffles of its seed, [`Shuffles`]).
fn stored_wanted_of(
    stored: &[(Line, TakeId)],
    draws: &[(Line, Vec<RelPathBuf>)],
) -> Vec<(Line, Vec<RelPathBuf>)> {
    let mut out: Vec<(Line, Vec<RelPathBuf>)> = Vec::new();
    for (line, take) in stored {
        match out.iter_mut().find(|(l, _)| l == line) {
            Some((_, files)) => files.push(RelPathBuf::from(take.path.as_str())),
            None => out.push((*line, vec![RelPathBuf::from(take.path.as_str())])),
        }
    }
    let results = draws.iter().filter(|(line, _)| {
        line.spoken() == ddi_library::announcer::Spoken::Results
            && !out.iter().any(|(l, _)| l == line)
    });
    out.extend(results.cloned().collect::<Vec<_>>());
    out
}

/// The player's values `current` for the play's own announcer, its
/// languages and tags as the play resolved them (its log's `choice`):
/// the Language its languages make (one, or mixed), each tag left out
/// switched off, each tag the player has switched off since switched on.
/// (A tag off by default that the play had on is not known from its
/// choice: it stays as `current` has it.)
pub fn values_for(choice: &str, current: &Values) -> Values {
    use ddi_library::announcer::pool::{LANGUAGE, MIXED, tag_value_name};
    let mut parts = choice.split(" -");
    let languages: Vec<&str> = parts
        .next()
        .unwrap_or_default()
        .split('+')
        .filter(|l| !l.is_empty())
        .collect();
    let off: Vec<String> = parts.map(tag_value_name).collect();
    let mut values = current.clone();
    for (name, v) in values.iter_mut() {
        if name.starts_with("tag.") && *v == ParamValue::Bool(false) && !off.contains(name) {
            *v = ParamValue::Bool(true);
        }
    }
    for name in off {
        values.insert(name, ParamValue::Bool(false));
    }
    match languages.as_slice() {
        [] => {}
        [one] => {
            values.insert(LANGUAGE.into(), ParamValue::Text((*one).to_string()));
        }
        _ => {
            values.insert(LANGUAGE.into(), ParamValue::Text(MIXED.into()));
        }
    }
    values
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::announcer::log::LogAnnouncer;

    /// An announcer of three lines, several takes each.
    fn pack() -> Kept {
        let files = |dir: &str, n: usize| -> Vec<RelPathBuf> {
            (0..n)
                .map(|i| RelPathBuf::from(format!("{dir}/{i}.ogg")))
                .collect()
        };
        let mut kept = Kept {
            name: "Pack".into(),
            choice: "en".into(),
            ..Kept::default()
        };
        for (line, n) in [
            ("gameplay ready", 3),
            ("gameplay comment hot", 6),
            ("evaluation cheer", 4),
            ("gameplay cleared", 2),
        ] {
            kept.lines.insert(line.into(), files(line, n));
        }
        kept
    }

    const OF: For = For::Play {
        notes: 300,
        ddi: true,
    };

    fn log(id: &str, seed: u64) -> AnnouncerLog {
        AnnouncerLog::new(
            seed,
            "voice-director-v0",
            LogAnnouncer {
                id: id.into(),
                choice: "en".into(),
            },
        )
    }

    /// The play's own announcer where it is installed, else the
    /// player's; the player's off is off; no log, a play's as before.
    #[test]
    fn a_replay_speaks_with_the_plays_own_announcer_where_installed() {
        let l = log("own", 9);
        let all = |_: &str| true;
        let none = |k: &str| k != "own";
        assert_eq!(
            replay_voice(Some(&l), Some("other"), Some("mine"), all),
            Some(ReplayVoice::Stored {
                key: "own".into(),
                seed: 9
            })
        );
        assert_eq!(
            replay_voice(Some(&l), None, Some("mine"), none),
            Some(ReplayVoice::Seeded {
                key: "mine".into(),
                seed: 9
            })
        );
        assert_eq!(replay_voice(Some(&l), None, None, all), None);
        assert_eq!(
            replay_voice(None, Some("own"), Some("mine"), all),
            Some(ReplayVoice::Fresh { key: "own".into() })
        );
        assert_eq!(
            replay_voice(None, Some("own"), Some("mine"), none),
            Some(ReplayVoice::Fresh { key: "mine".into() })
        );
        assert_eq!(replay_voice(None, Some("own"), None, all), None);
    }

    /// A replay's voice decided (as both shells had it
    /// before cleanup 7): the play's own announcer where installed, its stored takes
    /// and choice where its log tells it; else the player's, its takes
    /// drawn from the play's seed, or a play's where no log tells it.
    #[test]
    fn a_replays_voice_is_decided_as_the_shells_decide_it() {
        let mut log = AnnouncerLog::new(
            9,
            "voice-director-v0",
            LogAnnouncer {
                id: "own".into(),
                choice: "en -rude".into(),
            },
        );
        log.moments.push(LogMoment {
            at: 1.0,
            kind: "ready".into(),
            class: None,
            sense: None,
            until: None,
            subject: None,
            line: None,
        });
        log.lines.push(LogLine {
            moment: 0,
            line: "gameplay ready".into(),
            take: TakeId::of("gameplay ready/1.ogg", b"take"),
            start: 1.0,
            end: None,
            cut: None,
        });
        let stored = Some(stored_takes(&log));
        assert_eq!(stored.as_ref().map(Vec::len), Some(1));
        let ask = |log: Option<&AnnouncerLog>, own: Option<&str>| ReplayAsk {
            log: log.cloned(),
            own: own.map(str::to_string),
        };
        let all = |_: &str| true;
        let not_own = |k: &str| k != "own";
        let cases = [
            (
                ask(Some(&log), Some("own")).decide("mine".into(), all),
                (
                    "own",
                    Takes::Replay {
                        seed: 9,
                        stored: stored.clone(),
                    },
                    Some("en -rude"),
                ),
            ),
            (
                ask(Some(&log), Some("other")).decide("mine".into(), all),
                (
                    "own",
                    Takes::Replay {
                        seed: 9,
                        stored: stored.clone(),
                    },
                    Some("en -rude"),
                ),
            ),
            (
                ask(Some(&log), None).decide("mine".into(), not_own),
                (
                    "mine",
                    Takes::Replay {
                        seed: 9,
                        stored: None,
                    },
                    None,
                ),
            ),
            (
                ask(None, Some("own")).decide("mine".into(), all),
                ("own", Takes::Play, None),
            ),
            (
                ask(None, Some("own")).decide("mine".into(), not_own),
                ("mine", Takes::Play, None),
            ),
            (
                ask(None, None).decide("mine".into(), all),
                ("mine", Takes::Play, None),
            ),
        ];
        for (i, ((key, takes, choice), (want_key, want_takes, want_choice))) in
            cases.into_iter().enumerate()
        {
            assert_eq!(key, want_key, "case {i}");
            assert_eq!(takes, want_takes, "case {i}");
            assert_eq!(choice.as_deref(), want_choice, "case {i}");
        }
    }

    /// Round R5D: a listing of the announcers that failed is not an
    /// empty one, nor one that left a record unread a whole one: a
    /// replay asks for its own announcer where the listing cannot say it
    /// is gone (its voice failing to load is said as such, never another
    /// announcer's lines told in its place), and the player's choice is
    /// never let go of for a record that did not read.
    #[test]
    fn a_listing_that_failed_is_not_an_empty_one() {
        use ddi_ui::screens::options_model::{OptionsModel, World};
        use ddi_ui::state::settings::Settings;
        let named = |name: &str| Kept {
            name: name.into(),
            choice: "en".into(),
            ..Kept::default()
        };
        let record = |name: &str| Some(serde_json::to_string(&named(name)).unwrap());
        let own = named("Own").key();
        let mut log = AnnouncerLog::new(
            9,
            "voice-director-v0",
            LogAnnouncer {
                id: own.clone(),
                choice: "en".into(),
            },
        );
        log.lines.push(LogLine {
            moment: 0,
            line: "gameplay ready".into(),
            take: TakeId::of("gameplay ready/1.ogg", b"take"),
            start: 1.0,
            end: None,
            cut: None,
        });
        let its_own = Takes::Replay {
            seed: 9,
            stored: Some(stored_takes(&log)),
        };
        let decide = |listing: &Result<Listed, String>| {
            let ask = ReplayAsk {
                log: Some(log.clone()),
                own: Some(own.clone()),
            };
            let (key, takes, _) = ask.decide_listed("mine".into(), listing);
            (key, takes)
        };
        // Listed with it: its own, its stored takes.
        let listed = Ok(Listed::of_records([record("Own")]));
        assert_eq!(decide(&listed), (own.clone(), its_own.clone()));
        // Listed whole without it: the player's.
        let without = Ok(Listed::of_records([record("Other")]));
        assert_eq!(decide(&without).0, "mine");
        // The listing failed: its own still, not the player's.
        let failed = Err("NetworkError: fetch failed".to_string());
        assert_eq!(decide(&failed), (own.clone(), its_own.clone()));
        // A record that did not read: the listing is not whole; its own
        // still, and Options keeps the choice.
        let unread = Listed::of_records([record("Other"), Some("{\"name\":".into()), None]);
        assert_eq!((unread.kept.len(), unread.whole), (1, false));
        assert_eq!(decide(&Ok(unread.clone())), (own.clone(), its_own));
        let settings = Settings {
            announcer: Some(own.clone()),
            ..Settings::default()
        };
        let mut m = OptionsModel::new(settings, World::default());
        m.set_announcers_kept(&unread.kept, unread.whole);
        assert_eq!(m.settings.announcer.as_deref(), Some(own.as_str()));
        // A whole listing without it lets it go (as before).
        let whole = Listed::of_records([record("Other")]);
        m.set_announcers_kept(&whole.kept, whole.whole);
        assert_ne!(m.settings.announcer.as_deref(), Some(own.as_str()));
    }

    /// A play's voice as both shells asked for it: a stage's the battle's
    /// lines from the run's turns, a play's its notes and whether it
    /// plays DDI; a replay's key the player's announcer (asked for a
    /// replay alone), the play's own its `own`.
    #[test]
    fn a_plays_voice_is_asked_for_as_the_shells_asked_for_it() {
        use ddi_ui::state::settings::Settings;
        let song = crate::test_songs::bundled("beatucada");
        let settings = Settings::default();
        let chart = 1;
        let notes = song.charts[chart].notes.len() as u32;
        assert!(notes > 0);
        let asked = std::cell::Cell::new(0);
        let current = || {
            asked.set(asked.get() + 1);
            Some("mine".to_string())
        };
        let v = PlayVoice::of_play("own".into(), &settings, &song, chart, false, None, current);
        assert_eq!(
            (v.key.as_str(), v.of, v.takes, v.replay.is_none()),
            ("own", For::Play { notes, ddi: true }, Takes::Play, true)
        );
        let v = PlayVoice::of_play("own".into(), &settings, &song, chart, true, None, current);
        assert_eq!(
            (v.key.as_str(), v.of, v.takes),
            ("own", For::Stage, Takes::Run)
        );
        let itg = Settings {
            ruleset: "itg".into(),
            ..Settings::default()
        };
        let v = PlayVoice::of_play("own".into(), &itg, &song, chart, false, None, current);
        assert_eq!(v.of, For::Play { notes, ddi: false });
        let v = PlayVoice::of_play("own".into(), &settings, &song, 99, false, None, current);
        assert_eq!(
            v.of,
            For::Play {
                notes: 0,
                ddi: false
            }
        );
        assert_eq!(
            asked.get(),
            0,
            "the player's announcer asked for a replay alone"
        );
    }

    /// `plan` read to its end as both shells read it ([`Reading`]),
    /// `read` giving each file's bytes: how the voice was made at the
    /// end, the paths read in order, and each line's sounds decoded in
    /// their order among its own.
    fn read_all(
        plan: &Plan,
        mut read: impl FnMut(&str) -> Option<Vec<u8>>,
    ) -> (
        Option<Made>,
        Vec<String>,
        std::collections::BTreeMap<Line, Vec<String>>,
    ) {
        let mut v: super::super::Voice<()> = Default::default();
        if let Some(m) = plan.made.clone() {
            v.set_made(m);
        }
        let mut reading = plan.reading();
        let mut asked = Vec::new();
        let mut decoded: Vec<(Line, usize, String)> = Vec::new();
        while let Some(job) = reading.next_job() {
            asked.push(job.file.to_string());
            let b = read(job.file.as_str());
            match reading.read(&job, b.as_deref(), true) {
                Read::Decode { take, .. } => {
                    let path = job.file.as_str();
                    v.add_sound(job.line, Some(job.rank), Some(path), take, (), 0.0);
                    decoded.push((job.line, job.rank, path.to_string()));
                }
                Read::Mend(m) => v.mend(&m),
                Read::Failed => {}
            }
        }
        decoded.sort_by_key(|(l, rank, _)| (*l, *rank));
        let mut lines = std::collections::BTreeMap::<Line, Vec<String>>::new();
        for (l, _, p) in decoded {
            lines.entry(l).or_default().push(p);
        }
        (v.made().cloned(), asked, lines)
    }

    /// A voice's plan: a replay's stored takes, the voice a stored one
    /// from the start, each take read and checked as it comes (round EA,
    /// A2): each as it was decoded as such, those gone or changed
    /// replaced by their lines' takes as drawn from the play's seed
    /// (round FD, item 6), what is made at the end as round FD made it
    /// with every take read first; else drawn from the run's turns as
    /// [`draw`] has it, and none where they are not at hand.
    #[test]
    fn a_voice_is_planned_from_its_stored_takes_or_drawn() {
        let kept = pack();
        let take = |p: &str| TakeId::of(p, p.as_bytes());
        let stored = vec![
            (Line::Ready, take("gameplay ready/2.ogg")),
            (Line::CommentHot, take("gameplay comment hot/4.ogg")),
            (Line::Cheer, take("gameplay comment hot/4.ogg")),
            (Line::CommentHot, take("gameplay comment hot/1.ogg")),
        ];
        let takes = Takes::Replay {
            seed: 5,
            stored: Some(stored.clone()),
        };
        let mut run = Bags::new(3);
        let plan = Plan::make(&takes, "own", &kept, OF, |draw| {
            draw(&mut run);
            true
        })
        .unwrap();
        let draws = OF.wanted(&kept, &mut Shuffles::new(5));
        assert_eq!(plan.made, Some(Made::Stored), "stored before any is read");
        assert_eq!(plan.wanted, stored_wanted(&stored, &kept, OF, 5));
        let (made, asked, lines) = read_all(&plan, |p| Some(p.as_bytes().to_vec()));
        // Each line's takes read in the order first said (a file two
        // lines take read for each).
        assert_eq!(
            asked,
            [
                "gameplay ready/2.ogg",
                "gameplay comment hot/4.ogg",
                "gameplay comment hot/1.ogg",
                "gameplay comment hot/4.ogg",
            ]
        );
        assert_eq!(made, Some(Made::Stored));
        assert_eq!(lines[&Line::Cheer], ["gameplay comment hot/4.ogg"]);
        // Every one changed: every take replaced by its line's as drawn
        // from the play's seed, those decoded.
        let of = |line: Line| {
            draws
                .iter()
                .find(|(l, _)| *l == line)
                .map(|(_, f)| f.clone())
                .unwrap()
        };
        let names = |f: Vec<RelPathBuf>| f.iter().map(ToString::to_string).collect::<Vec<_>>();
        let (made, _, lines) = read_all(&plan, |p| Some(format!("{p}!").into_bytes()));
        let Some(Made::Mended(m)) = &made else {
            panic!("{made:?}");
        };
        assert_eq!(m.replaced, stored);
        assert_eq!(
            m.drawn,
            [
                (Line::Ready, names(of(Line::Ready))),
                (Line::CommentHot, names(of(Line::CommentHot))),
                (Line::Cheer, names(of(Line::Cheer))),
            ]
        );
        for line in [Line::Ready, Line::CommentHot, Line::Cheer] {
            assert_eq!(lines[&line], names(of(line)), "{line:?}");
        }
        // One gone: the others as they were, its line's takes as drawn
        // after them (those not among them; the gone one asked for again,
        // and not read).
        let gone = |p: &str| (!p.contains("/1.")).then(|| p.as_bytes().to_vec());
        let (made, asked, lines) = read_all(&plan, gone);
        assert_eq!(asked.iter().filter(|p| p.contains("/1.")).count(), 2);
        let Some(Made::Mended(m)) = &made else {
            panic!("{made:?}");
        };
        assert_eq!(
            m.replaced,
            [(Line::CommentHot, take("gameplay comment hot/1.ogg"))]
        );
        assert_eq!(m.drawn, [(Line::CommentHot, names(of(Line::CommentHot)))]);
        let four = "gameplay comment hot/4.ogg".to_string();
        let mut hot = vec![four.clone()];
        hot.extend(
            names(of(Line::CommentHot))
                .into_iter()
                .filter(|f| *f != four && !f.contains("/1.")),
        );
        assert_eq!(lines[&Line::CommentHot], hot);
        assert_eq!(lines[&Line::Cheer], [four]);
        // A play's, from the run's turns as drawn; none without them.
        let plan = Plan::make(&Takes::Play, "own", &kept, OF, |draw| {
            draw(&mut run);
            true
        })
        .unwrap();
        assert!(matches!(plan.made, Some(Made::Play { .. })));
        assert!(Plan::make(&Takes::Run, "own", &kept, OF, |_| false).is_none());
    }

    /// Every sound to decode carries its file's take, the one key the
    /// shells keep its decoded sound by ([`super::super::cache`]): a
    /// replay's stored take found as it was, a drawn one, a run's (not
    /// named) alike; `take` is that id where named, else none.
    #[test]
    fn every_sound_to_decode_carries_its_file_s_take() {
        let kept = pack();
        let bytes = |p: &str| format!("{p}!").into_bytes();
        let stored = vec![
            (
                Line::Ready,
                TakeId::of("gameplay ready/2.ogg", &bytes("gameplay ready/2.ogg")),
            ),
            (
                Line::CommentHot,
                TakeId::of("gameplay comment hot/4.ogg", b"changed"),
            ),
        ];
        let replay = Takes::Replay {
            seed: 5,
            stored: Some(stored),
        };
        let mut run = Bags::new(42);
        for (takes, named) in [(replay, true), (Takes::Play, true), (Takes::Run, false)] {
            let plan = Plan::make(&takes, "own", &kept, OF, |draw| {
                draw(&mut run);
                true
            })
            .unwrap();
            let mut reading = plan.reading();
            let mut decoded = 0;
            while let Some(job) = reading.next_job() {
                let b = bytes(job.file.as_str());
                if let Read::Decode { id, take } = reading.read(&job, Some(&b), named) {
                    assert_eq!(id, TakeId::of(job.file.as_str(), &b), "{takes:?}");
                    assert_eq!(take, named.then_some(id), "{takes:?}");
                    decoded += 1;
                }
            }
            assert!(decoded > 0, "{takes:?}");
        }
    }

    /// Takes read as they come in any order (the web reads a few at
    /// once): what replaces those not as they were lists them in the
    /// order first said, as one read in order does.
    #[test]
    fn takes_mended_out_of_order_are_listed_in_the_order_first_said() {
        let kept = pack();
        let take = |p: &str| TakeId::of(p, p.as_bytes());
        let stored = vec![
            (Line::Ready, take("gameplay ready/2.ogg")),
            (Line::CommentHot, take("gameplay comment hot/4.ogg")),
            (Line::CommentHot, take("gameplay comment hot/1.ogg")),
        ];
        let takes = Takes::Replay {
            seed: 5,
            stored: Some(stored.clone()),
        };
        let plan = Plan::make(&takes, "own", &kept, OF, |_| true).unwrap();
        let mut reading = plan.reading();
        let jobs: Vec<Job> = std::iter::from_fn(|| reading.next_job()).collect();
        let mut v: super::super::Voice<()> = Default::default();
        v.set_made(Made::Stored);
        for job in jobs.iter().rev() {
            if let Read::Mend(m) = reading.read(job, None, true) {
                v.mend(&m);
            }
        }
        let Some(Made::Mended(m)) = v.made() else {
            panic!();
        };
        assert_eq!(m.replaced, stored);
        assert_eq!(m.drawn[0].0, Line::Ready);
        assert_eq!(m.drawn[1].0, Line::CommentHot);
    }

    /// A play's takes come from the run's turns, looked at and taken
    /// only as heard (round S2d): two plays drawn with nothing said
    /// between draw the same; one heard, the next draws on. Each play
    /// draws a seed of its own, which a replay with another announcer
    /// draws from ([`Shuffles`]), whatever the run said since.
    #[test]
    fn a_play_draws_from_the_run_and_keeps_a_seed_for_another_announcer() {
        let kept = pack();
        let mut run = Bags::new(42);
        let (made, first) = draw(&Takes::Play, "own", &kept, OF, &mut run);
        let Some(Made::Play { id, choice, seed }) = made else {
            panic!("{made:?}");
        };
        assert_eq!((id.as_str(), choice.as_str()), ("own", "en"));
        let (made, again) = draw(&Takes::Play, "own", &kept, OF, &mut run);
        let Some(Made::Play { seed: second, .. }) = made else {
            panic!();
        };
        assert_ne!(seed, second);
        assert_eq!(again, first, "nothing heard, nothing taken");
        let ready = |w: &[(Line, Vec<RelPathBuf>)]| {
            w.iter().find(|(l, _)| *l == Line::Ready).unwrap().1[0].clone()
        };
        let said = ready(&first);
        run.heard(
            &kept.bag_key(),
            Line::Ready,
            super::super::file_id(said.as_str()),
        );
        let (_, next) = draw(&Takes::Play, "own", &kept, OF, &mut run);
        assert_ne!(ready(&next), said);
        // Another run, another state: a replay with another announcer
        // draws from the play's seed.
        let mut later = Bags::new(7);
        let _ = draw(&Takes::Run, "own", &kept, OF, &mut later);
        let (made, retold) = draw(
            &Takes::Replay { seed, stored: None },
            "own",
            &kept,
            OF,
            &mut later,
        );
        assert_eq!(made, Some(Made::Seeded));
        assert_eq!(retold, OF.wanted(&kept, &mut Shuffles::new(seed)));
        // Song select and stages keep the run's.
        let (made, _) = draw(&Takes::Run, "own", &kept, For::Menu, &mut run);
        assert_eq!(made, None);
    }

    /// A stored voice decodes the stored takes and the results' lines as
    /// the play drew them (a version 1 log holds none: from the play's
    /// seed, as that play drew them; a version 2 log's, as it holds
    /// them); each stored take found by its path and its bytes, any gone
    /// or changed telling them again.
    #[test]
    fn a_stored_voice_decodes_the_stored_takes_and_the_results_lines() {
        let kept = pack();
        let mut l = log("own", 5);
        let take = |p: &str| TakeId::of(p, p.as_bytes());
        for (moment, line, path) in [
            (0, "gameplay ready", "gameplay ready/2.ogg"),
            (1, "gameplay comment hot", "gameplay comment hot/4.ogg"),
            (2, "gameplay comment hot", "gameplay comment hot/1.ogg"),
            (3, "gameplay comment hot", "gameplay comment hot/4.ogg"),
        ] {
            l.moments.push(super::super::log::LogMoment {
                at: moment as f64,
                kind: "x".into(),
                class: None,
                sense: None,
                until: None,
                subject: None,
                line: None,
            });
            l.lines.push(LogLine {
                moment,
                line: line.into(),
                take: take(path),
                start: moment as f64,
                end: None,
                cut: None,
            });
        }
        let stored = stored_takes(&l);
        assert_eq!(stored.len(), 3);
        let drawn = OF.wanted(&kept, &mut Shuffles::new(5));
        let wanted = stored_wanted(&stored, &kept, OF, 5);
        let cheer = drawn
            .iter()
            .find(|(l, _)| *l == Line::Cheer)
            .cloned()
            .unwrap();
        assert_eq!(
            wanted,
            vec![
                (Line::Ready, vec![RelPathBuf::from("gameplay ready/2.ogg")]),
                (
                    Line::CommentHot,
                    vec![
                        RelPathBuf::from("gameplay comment hot/4.ogg"),
                        RelPathBuf::from("gameplay comment hot/1.ogg"),
                    ]
                ),
                cheer,
            ]
        );
        // Each take as it was, or replaced (round FD, item 6): every one
        // changed, or the one gone.
        let replaced = |l: &AnnouncerLog, read: &dyn Fn(&str) -> Option<Vec<u8>>| {
            let takes = Takes::Replay {
                seed: 5,
                stored: Some(stored_takes(l)),
            };
            let plan = Plan::make(&takes, "own", &kept, OF, |_| true).unwrap();
            match read_all(&plan, read).0 {
                Some(Made::Mended(m)) => m.replaced,
                Some(Made::Stored) => Vec::new(),
                made => panic!("{made:?}"),
            }
        };
        assert!(replaced(&l, &|p| Some(p.as_bytes().to_vec())).is_empty());
        let changed = |p: &str| Some(format!("{p}!").into_bytes());
        assert_eq!(replaced(&l, &changed), stored);
        let gone = |p: &str| (!p.contains("/1.")).then(|| p.as_bytes().to_vec());
        assert_eq!(
            replaced(&l, &gone),
            [(Line::CommentHot, take("gameplay comment hot/1.ogg"))]
        );
        // Version 2: the results' takes it holds, checked as the others.
        l.results.push(LogTake {
            line: "evaluation cheer".into(),
            take: take("evaluation cheer/3.ogg"),
        });
        let stored = stored_takes(&l);
        assert_eq!(stored.len(), 4);
        let wanted = stored_wanted(&stored, &kept, OF, 5);
        assert_eq!(
            wanted.last(),
            Some(&(
                Line::Cheer,
                vec![RelPathBuf::from("evaluation cheer/3.ogg")]
            ))
        );
        assert_eq!(wanted.iter().filter(|(l, _)| *l == Line::Cheer).count(), 1);
        let gone = |p: &str| (!p.contains("cheer")).then(|| p.as_bytes().to_vec());
        assert_eq!(
            replaced(&l, &gone),
            [(Line::Cheer, take("evaluation cheer/3.ogg"))]
        );
    }

    /// The play's own announcer resolved as the play had it: its
    /// languages, the tags it left out off, those switched off since on.
    #[test]
    fn the_plays_own_announcer_is_resolved_with_its_choices() {
        use ddi_library::announcer::pool::LANGUAGE;
        let mut now = Values::new();
        now.insert(LANGUAGE.into(), ParamValue::Text("ja".into()));
        now.insert("tag.calm".into(), ParamValue::Bool(false));
        now.insert("Speed".into(), ParamValue::Number(2.0));
        let v = values_for("en+ja -rude", &now);
        assert_eq!(v[LANGUAGE], ParamValue::Text("mixed".into()));
        assert_eq!(v["tag.rude"], ParamValue::Bool(false));
        assert_eq!(v["tag.calm"], ParamValue::Bool(true));
        assert_eq!(v["Speed"], ParamValue::Number(2.0));
        let v = values_for("en", &now);
        assert_eq!(v[LANGUAGE], ParamValue::Text("en".into()));
        // A pack without choices: as the player has it.
        let v = values_for("", &now);
        assert_eq!(v[LANGUAGE], ParamValue::Text("ja".into()));
    }
}
