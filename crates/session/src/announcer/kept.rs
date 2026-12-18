//! A kept play's announcer log, made as the play goes ([`Recorder`]) and
//! said again by its replay ([`Replayed`]; plan `announcer-revamp`,
//! section 2.22): with the same announcer and every take as it was, the
//! stored lines at their stored times, cut where they were cut, no logic
//! run ([`Made::Stored`]); with another announcer, or a take gone or
//! changed, the stored moments told by the director of the day, its takes
//! drawn from shuffles of the stored seed ([`Made::Seeded`]). How a
//! shell makes a replay's voice: [`replay_voice`], [`values_for`].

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

    /// The log so far, of a voice made as `made` says: a play's alone
    /// ([`Made::Play`]: its announcer and seed), with the takes its voice
    /// drew for the results' lines, `results` ([`super::Voice::results_takes`]).
    pub(super) fn log(
        &self,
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
                &super::rules().name,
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
}

/// The kinds a play's opening is told by: placed by the play's start,
/// never by its moments (a replay over another announcer places it
/// again by that announcer's lengths).
pub(super) fn opening(kind: &str) -> bool {
    matches!(kind, "ready" | "restart" | "here_we_go")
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
        Replayed {
            entries: vec![None; log.lines.len()],
            log,
            steps,
            next_step: 0,
            next_moment: 0,
            began: false,
        }
    }

    /// The play opened with a quick restart's line.
    pub(super) fn restarted(&self) -> bool {
        self.log.moments.iter().any(|m| m.kind == "restart")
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
    /// The kept play's own announcer `key`, its log's takes read and
    /// checked first ([`stored_takes`]): each as it was, the voice says
    /// them ([`Made::Stored`]); else its takes are drawn as
    /// [`ReplayVoice::Seeded`] has it, resolved with the play's own
    /// choices ([`values_for`]).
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

/// The takes a [`ReplayVoice::Stored`] voice decodes: each stored take
/// of each line once, in the order first said, then the results' lines'
/// as drawn (a log of version 2; [`stored_wanted`] draws a version 1
/// log's).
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
    /// ([`takes_as_they_were`], the shell's to check); else from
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

/// A [`ReplayVoice::Stored`] voice's sounds: each stored take's path
/// under its line, in the order first said ([`stored_takes`]: the
/// results' lines' too, which a log of version 2 holds); then the
/// results' lines no log holds (a version 1 log's: the play is kept
/// before they are said), as announcer `kept` draws them `of` the play
/// from shuffles of its `seed` ([`Shuffles`]).
pub fn stored_wanted(
    stored: &[(Line, TakeId)],
    kept: &Kept,
    of: For,
    seed: u64,
) -> Vec<(Line, Vec<RelPathBuf>)> {
    let mut out: Vec<(Line, Vec<RelPathBuf>)> = Vec::new();
    for (line, take) in stored {
        match out.iter_mut().find(|(l, _)| l == line) {
            Some((_, files)) => files.push(RelPathBuf::from(take.path.as_str())),
            None => out.push((*line, vec![RelPathBuf::from(take.path.as_str())])),
        }
    }
    let results = of
        .wanted(kept, &mut Shuffles::new(seed))
        .into_iter()
        .filter(|(line, _)| {
            line.spoken() == ddi_library::announcer::Spoken::Results
                && !out.iter().any(|(l, _)| l == line)
        });
    out.extend(results.collect::<Vec<_>>());
    out
}

/// Whether every stored take reads as it was: `read` gives a take's
/// file's bytes by its path in the pack (`None`: gone).
pub fn takes_as_they_were(
    takes: &[(Line, TakeId)],
    mut read: impl FnMut(&str) -> Option<Vec<u8>>,
) -> bool {
    takes
        .iter()
        .all(|(_, t)| read(&t.path).is_some_and(|b| TakeId::of(&t.path, &b) == *t))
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
        let wanted = stored_wanted(&stored, &kept, OF, 5);
        let drawn = OF.wanted(&kept, &mut Shuffles::new(5));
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
        let read = |p: &str| Some(p.as_bytes().to_vec());
        assert!(takes_as_they_were(&stored, read));
        let changed = |p: &str| Some(format!("{p}!").into_bytes());
        assert!(!takes_as_they_were(&stored, changed));
        let gone = |p: &str| (!p.contains("/1.")).then(|| p.as_bytes().to_vec());
        assert!(!takes_as_they_were(&stored, gone));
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
        assert!(!takes_as_they_were(&stored, gone));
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
