//! The check of a sound output the game asks for by itself, once, where
//! the sound may be heard late (an experiment, the experimental settings'
//! `sound.check`, [`Settings::sound_check`], Off by default; every number
//! and name PROPOSED): when it is asked ([`why`]), what is kept of the
//! answer ([`Asked`], with the output's profile) and what a run changes
//! ([`Check::settle`]): that output's sound offset, and nothing else, and
//! nothing at all of another output that is known already.
//!
//! The run itself is [`ddi_engine::calibration::rough`]'s, its words
//! `crate::screens::sound_check`'s.
//!
//! # An output whose report comes late
//!
//! A wireless output that wakes up says no delay for a moment, then its
//! own. To this check it is one output seen under two ids that differ in
//! their last field alone: the one that reported, which is the output's,
//! and its unreported twin, which says 0 ms.
//!
//! - The clock takes a report off from when it comes, so that what is
//!   measured without one holds the whole delay. The output is read as the
//!   run begins, as its presses begin to count, and as it ends ([`Ran`]).
//! - Where the report is there as the run begins, or came before the
//!   presses that count, the answer and the offset belong to the id that
//!   reported. The twin has the same answer, whichever of a check's tries
//!   saw it, or the check would ask again at each press its report is
//!   late. (Where nobody can say how it was as they began to count, one
//!   missing as the run begins and there at its end is taken to have come
//!   before them.)
//! - Where it came among the presses that count, some of them hold the
//!   delay and some do not: the run ends as one whose output changed
//!   ([`End::DeviceChanged`]), and nothing is kept of it on either id, but
//!   where the output needed no check ([`End::NotNeeded`]). So does a run
//!   two of whose readings are of two outputs, whatever the shell noticed:
//!   on two paths, or on one with a report that went, or that moved by as
//!   much as the smallest result a check sets.
//! - Where it is missing as the run begins and at the last reading the
//!   shell has, the answer and the offset are the unreported id's alone.
//!   If the press's reading had it, the id that reported has nothing of
//!   that run, and is asked about again.
//! - What is said of an unreported id is kept under that very id, made
//!   where no profile has it, never in the profile of one a few
//!   milliseconds from it ([`Settings::audio_profile`] takes that for the
//!   same output): the web's ids name no output, so all of them share
//!   their path, and another's profile is as it was.
//! - A play may start before the report comes, and is then on the twin to
//!   its end. Where the twin's id names the output (desktop's), it has a
//!   copy of that one's offset, as it is when a check ends (PROPOSED: it
//!   does not follow a later calibration), but never over one calibrated
//!   on that id. The web's names none, and is within a few milliseconds of
//!   outputs that report little: a copy there would move other outputs'
//!   plays, so that there is none.
//! - Where a play on either id goes by one profile (they are a few
//!   milliseconds apart), that one has the answer, and there is no twin.
//! - The run's readings are later than the press's: the profile's label
//!   and facts are those the run began with, or those at its end where the
//!   report came during it.
//! - The twin is never the output seen last: the one that reported is.
//!
//! # An output whose delay wanders
//!
//! Its readings may differ by less than a result and by more than a
//! profile's reach, and a play finds its offset only near the id it is kept
//! under. Which of them are one output's:
//!
//! - What a run itself read, no change noticed: less than a result apart on
//!   one path, on both shells.
//! - What was read before the run, as its output was asked about or in an
//!   earlier try: by that rule only where the id names its output
//!   (desktop's). The web's names none, and two outputs as near to each
//!   other share a path there as two readings of one do. Such an id is the
//!   run's only within a profile's reach of it, or as its unreported twin;
//!   any other is left as it is, and asked about again.
//!
//! They are twins as well: each has the same answer and the same offset, on
//! the web too, as they say a delay. Nothing is measured over an offset one
//! of them has already: the output needs no check ([`End::NotNeeded`]), and
//! that offset is the others' too. A later calibration is of the id it ran
//! on alone (PROPOSED). Where their ids name the output, they are one device
//! of the list ([`devices`]) for as long as they say the same; the web's are
//! a line each there, as nothing kept tells them from two outputs.

use ddi_engine::calibration::rough::{FLOOR, Measured, Verdict};
use ddi_platform::{DeviceFacts, DeviceFingerprint, DeviceProfile};
use serde::{Deserialize, Serialize};

use super::settings::{OffsetProfile, Settings, audio_parts, same_audio_device};

/// An output that reports this much delay or more is asked about (whole
/// milliseconds): the longer the report, the likelier it is not all of it.
/// PROPOSED.
pub const LATE_MS: u32 = 50;

/// What came of asking about an output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Asked {
    /// Its offset was set.
    Set,
    /// There was nothing to set (a full calibration's word too,
    /// [`found_right`], and the unreported twin's of an output that was
    /// known already, [`End::NotNeeded`]).
    Fine,
    Skipped,
    /// It ran without a result.
    Failed,
}

/// Why an output is asked about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// It reports this many milliseconds of delay, [`LATE_MS`] or more.
    Late(u32),
    /// It reports none.
    Unknown,
}

/// Why the output in use is asked about, if it is: nothing is known of it
/// (never calibrated nor asked, no offset set by hand, for it or for every
/// output), and what it reports is long, or nothing.
pub fn why(settings: &Settings, output: &DeviceFingerprint) -> Option<Why> {
    if !settings.sound_check || known(settings, output) {
        return None;
    }
    // The web's own delay is in every output's report, so that one whose
    // output says nothing is told by its id.
    if says_nothing(output) {
        return Some(Why::Unknown);
    }
    match output.facts {
        DeviceFacts::Audio { latency_ms, .. } if latency_ms >= LATE_MS => {
            Some(Why::Late(latency_ms))
        }
        _ => None,
    }
}

/// Whether an output says no delay of its own: its id's is 0, which is one
/// under 2.5 ms too, and its facts, where they are the output's alone
/// (desktop's, which name it), say none either. (The web's have the web's
/// own delay in them, and the output's no finer than the id.)
fn unreported(id: &str, facts: Option<&DeviceFacts>) -> bool {
    let says = matches!(
        facts,
        Some(DeviceFacts::Audio { name: Some(_), latency_ms, .. }) if *latency_ms > 0
    );
    !says && audio_parts(id).is_some_and(|(_, said)| said == 0)
}

fn says_nothing(output: &DeviceFingerprint) -> bool {
    unreported(&output.id, Some(&output.facts))
}

/// An audio id but for the delay it says.
fn path(id: &str) -> Option<&str> {
    audio_parts(id).map(|(path, _)| path)
}

/// Whether an audio id is one output's alone: desktop's, which has the
/// device's name in it. The web's, a rate and a base latency before the
/// delay, is any output's that says as much. (Told by its form, which a
/// profile kept without facts has too.)
fn names_its_output(id: &str) -> bool {
    path(id).is_some_and(|path| path.split(':').count() > 2)
}

/// Whether something is known of `output`: calibrated, asked about, or an
/// offset set by hand, for it or for every output.
fn known(settings: &Settings, output: &DeviceFingerprint) -> bool {
    settings.audio_offset != 0.0 || settings.audio_profile(&output.id).is_some_and(answered)
}

fn answered(p: &OffsetProfile) -> bool {
    p.asked.is_some() || has_offset(p)
}

/// Whether a profile's offset was measured, set by hand or copied to it.
fn has_offset(p: &OffsetProfile) -> bool {
    p.calibrated || p.offset != 0.0
}

/// Whether all that is known of `output` is that a run had no result.
fn only_failed(settings: &Settings, output: &DeviceFingerprint) -> bool {
    (settings.audio_profile(&output.id))
        .is_some_and(|p| p.asked == Some(Asked::Failed) && !has_offset(p))
}

/// The devices of `profiles`, sound outputs or displays, that a player
/// knows, with their places: all but the twins, which hold nothing of their
/// own beside another profile: the unreported ones, beside that of the
/// output that reported, and the marks a check left where a delay wandered,
/// where their ids name the output and while they say the same as the one it
/// wandered from.
pub fn devices(profiles: &[OffsetProfile]) -> impl Iterator<Item = (usize, &OffsetProfile)> {
    let nothing_said = |p: &OffsetProfile| unreported(&p.id, p.facts.as_ref());
    let twin = move |i: usize, p: &OffsetProfile| {
        p.asked.is_some()
            && !p.calibrated
            && (profiles.iter().enumerate()).any(|(j, other)| {
                let same = if nothing_said(p) {
                    path(&other.id) == path(&p.id)
                } else {
                    // Of two alike the first is the device.
                    (other.calibrated || j < i)
                        && names_its_output(&p.id)
                        && other.offset == p.offset
                        && less_than_a_result_apart(&other.id, &p.id)
                };
                same && !nothing_said(other) && answered(other)
            })
    };
    (profiles.iter().enumerate()).filter(move |(i, p)| !twin(*i, p))
}

/// Takes the twins out of `profiles` ([`devices`]): before
/// their marks go, which alone tell them from a device.
pub fn drop_twins(profiles: &mut Vec<OffsetProfile>) {
    *profiles = devices(profiles).map(|(_, p)| p.clone()).collect();
}

/// Forgets the device at `n` of `profiles`, and its twins ([`devices`]),
/// which would be devices of their own without it.
pub fn forget(profiles: &mut Vec<OffsetProfile>, n: usize) {
    let mut shown: Vec<bool> = vec![false; profiles.len()];
    devices(profiles).for_each(|(i, _)| shown[i] = true);
    let mut gone = Some(n);
    while let Some(i) = gone {
        profiles.remove(i);
        shown.remove(i);
        gone = devices(profiles).map(|(i, _)| i).find(|i| !shown[*i]);
    }
}

/// Whether `now` is the output `before` was, whose report had not come
/// then (a wireless one waking up): the same but for the delay it says.
fn reports_late(before: &DeviceFingerprint, now: &DeviceFingerprint) -> bool {
    says_nothing(before) && !says_nothing(now) && path(&before.id) == path(&now.id)
}

/// Whether `now`, seen after `before` in one run, is the same output to the
/// check: its report has come since, or both say one on the same path less
/// than a result ([`FLOOR`]) apart, so that no press held as much more delay
/// than another. (A profile's few milliseconds would be too narrow: a report
/// may wander during a run.)
fn same_output(before: &DeviceFingerprint, now: &DeviceFingerprint) -> bool {
    same_by_any_id(before, now)
        || (!says_nothing(now) && less_than_a_result_apart(&before.id, &now.id))
}

/// Whether `now` is taken for the output `before` was, whether or not their
/// ids name it: within a profile's reach, or its report has come since.
fn same_by_any_id(before: &DeviceFingerprint, now: &DeviceFingerprint) -> bool {
    same_audio_device(&before.id, &now.id) || reports_late(before, now)
}

/// Whether `before`, an output as it was read before a run, is the one the
/// run was on: as in one run where its id names it, else by the narrower
/// rule alone (the module's head).
fn known_to_be(before: &DeviceFingerprint, ran_on: &DeviceFingerprint) -> bool {
    same_by_any_id(before, ran_on) || (names_its_output(&before.id) && same_output(before, ran_on))
}

/// Whether two ids are of one path, the delays they say less than the
/// smallest result a check sets apart.
fn less_than_a_result_apart(a: &str, b: &str) -> bool {
    let both = audio_parts(a).zip(audio_parts(b));
    both.is_some_and(|((path, x), (other, y))| {
        path == other && x.abs_diff(y) as f64 / 1000.0 < FLOOR
    })
}

/// Whether plays on `a` and on `b` go by two profiles.
fn apart(settings: &Settings, a: &DeviceFingerprint, b: &DeviceFingerprint) -> bool {
    let id = |o: &DeviceFingerprint| settings.audio_profile(&o.id).map(|p| &p.id);
    id(a) != id(b)
}

/// Where the player was going as they were asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// Freeplay's song select.
    Songs,
    /// Battle's home.
    Multiplayer,
}

/// A check asked for: of which output, why, and what follows it.
#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub output: DeviceFingerprint,
    pub why: Why,
    pub next: Next,
    /// A run was too uneven already: another is the last.
    pub uneven: bool,
    /// A run came to [`End::NotNeeded`]: the way on is no skip.
    pub not_needed: bool,
    /// The outputs its tries without a result were on, their unreported
    /// twins too.
    pub failed: Vec<DeviceFingerprint>,
}

/// The output a check's run was on, as each reading of it said.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ran<'a> {
    /// As the run began: the one its play's offset was of (`None`, not
    /// known: the one asked about).
    pub began: Option<&'a DeviceFingerprint>,
    /// As its presses began to count
    /// ([`ddi_engine::calibration::rough::Rough::counts`]; `None`: the
    /// shell cannot say, or the run never got there).
    pub counted: Option<&'a DeviceFingerprint>,
    /// As it ended (`None`: the shell cannot say, and it is taken to be as
    /// it was then).
    pub ended: Option<&'a DeviceFingerprint>,
}

impl<'a> Ran<'a> {
    /// Whether every reading is of one output, but for a report that had
    /// not come at an earlier one.
    fn on_one_output(&self) -> bool {
        let read: Vec<_> = [self.began, self.counted, self.ended]
            .into_iter()
            .flatten()
            .collect();
        (read.iter().enumerate())
            .all(|(i, now)| read[..i].iter().all(|before| same_output(before, now)))
    }

    /// The output as its presses began to count, where its report came
    /// only after that. (Not one of less than a result, which moves the
    /// measure by no more than a delay that wanders may.)
    fn unreported_among_the_presses(&self) -> Option<&'a DeviceFingerprint> {
        let (counted, ended) = (self.counted?, self.ended?);
        (reports_late(counted, ended) && !less_than_a_result_apart(&counted.id, &ended.id))
            .then_some(counted)
    }
}

/// What a shell that looks at the devices now and then saw of them during a
/// run, whatever the run's own readings ([`Ran`]) say: whether they changed
/// by more than the output's own report coming, one look to the next or over
/// all of them.
#[derive(Clone, Debug, Default)]
pub struct Looks {
    /// The display, and the output at the least and at the greatest delay it
    /// said, once it said one.
    seen: Option<(String, [DeviceFingerprint; 2])>,
    pub moved: bool,
}

impl Looks {
    /// From the devices the run's play is on (`None`, not known: its first
    /// look says).
    pub fn of(devices: Option<&DeviceProfile>) -> Looks {
        let mut looks = Looks::default();
        if let Some(d) = devices {
            looks.see(&d.audio, &d.display);
        }
        looks
    }

    pub fn see(&mut self, audio: &DeviceFingerprint, display: &DeviceFingerprint) {
        let Some((on, range)) = &mut self.seen else {
            self.seen = Some((display.id.clone(), [audio.clone(), audio.clone()]));
            return;
        };
        self.moved |= *on != display.id || !range.iter().all(|o| same_output(o, audio));
        let says = |o: &DeviceFingerprint| audio_parts(&o.id).map(|(_, ms)| ms);
        let [least, most] = range;
        if says_nothing(most) {
            *range = [audio.clone(), audio.clone()];
        } else if !says_nothing(audio) {
            if says(audio) < says(least) {
                *least = audio.clone();
            } else if says(audio) > says(most) {
                *most = audio.clone();
            }
        }
    }
}

/// How a run ended, for the player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum End {
    /// The output's offset is now this (seconds).
    Set(f64),
    Fine,
    Silent,
    TooLate,
    /// Too uneven; whether it may be tried once more.
    Uneven {
        again: bool,
    },
    /// The output changed during it, or its report came among the presses
    /// that count: it measured neither, and nothing is kept.
    DeviceChanged,
    /// It was on an output that is not to be asked about, and nothing is
    /// set there: another than the one asked about ([`why`]), or that one,
    /// something known of it under another id it had. Its twins alone are
    /// kept, as [`Asked::Fine`] (the module's head).
    NotNeeded {
        /// Its report came among the presses that count: they measured
        /// nothing.
        void: bool,
        /// The output's offset (seconds), where the run was not played at it
        /// and a play like it is from now on.
        now: Option<f64>,
    },
}

impl End {
    /// Whether the run's measure is of nothing, and not to be shown.
    pub fn is_void(self) -> bool {
        matches!(self, End::DeviceChanged | End::NotNeeded { void: true, .. })
    }
}

impl Check {
    /// The check to run before going on to `next`, if the output in use
    /// (`None`: no sound, or not known yet) is asked about.
    pub fn wanted(
        settings: &Settings,
        output: Option<DeviceFingerprint>,
        next: Next,
    ) -> Option<Check> {
        let output = output?;
        Some(Check {
            why: why(settings, &output)?,
            output,
            next,
            uneven: false,
            not_needed: false,
            failed: Vec::new(),
        })
    }

    /// A run's measure taken into `settings` (save them): the offset of
    /// the output it ran on ([`Ran`]) for a result worth it, and that it
    /// was asked. Nothing at all where the output changed meanwhile, and
    /// its twins' marks alone where it is not to be asked about ([`why`]),
    /// the one asked about or another it had changed to before the run. One
    /// whose report came late, by the run's end, is the one asked about, but
    /// nothing is measured of it where that was among the presses that
    /// count; one whose report was there before the run and not in it is
    /// asked about again (the module's head).
    pub fn settle(
        &mut self,
        settings: &mut Settings,
        measured: &Measured,
        ran: Ran<'_>,
        device_changed: bool,
    ) -> End {
        let began = ran.began.unwrap_or(&self.output).clone();
        let ran = Ran {
            began: Some(&began),
            ..ran
        };
        if device_changed || !ran.on_one_output() {
            return End::DeviceChanged;
        }
        // The measure is of what the run was played with.
        let offset = settings.audio_offset_for(Some(&began)) + measured.mean;
        let among = ran.unreported_among_the_presses().cloned();
        // A report that came during the run says whose it was.
        let ran_on = match ran.ended.or(ran.counted) {
            Some(last) if reports_late(&began, last) => last,
            _ => &began,
        }
        .clone();
        let mut others = self.seen_otherwise(&ran, &ran_on);
        let one_asked_about = (others.iter().chain([&ran_on])).any(|o| o.id == self.output.id);
        let leave = if one_asked_about {
            apart(settings, &self.output, &ran_on) && known(settings, &ran_on)
        } else {
            let short = |o: &DeviceFingerprint| says_nothing(o) || why(settings, o).is_none();
            why(settings, &ran_on).is_none()
                && (known(settings, &ran_on) || others.iter().all(short))
        };
        // One whose delay wandered may be known at another reading.
        let set_at = |o: &DeviceFingerprint| {
            !says_nothing(o) && settings.audio_profile(&o.id).is_some_and(has_offset)
        };
        let known_as = if leave && !self.only_tried(settings, &ran_on) {
            Some(&ran_on)
        } else {
            (others.iter()).find(|o| apart(settings, o, &ran_on) && set_at(o))
        };
        if let Some(known_as) = known_as {
            let at = |s: &Settings| [&ran_on, &began].map(|o| s.audio_offset_for(Some(o)));
            let was = at(settings);
            for o in others.iter().chain([&ran_on]) {
                keep_twin(settings, o, known_as, Asked::Fine);
            }
            self.not_needed = true;
            let now = at(settings);
            return End::NotNeeded {
                void: among.is_some(),
                now: (now != was).then_some(now[0]),
            };
        }
        if let Some(twin) = among {
            // (What was known of it before is no try's of this check.)
            if why(settings, &twin).is_some() {
                self.failed.push(twin);
            }
            return End::DeviceChanged;
        }
        self.output = ran_on;
        let output = &self.output;
        let asked = match measured.verdict {
            Verdict::Off => Asked::Set,
            Verdict::Fine => Asked::Fine,
            Verdict::Silent | Verdict::TooLate | Verdict::Uneven => Asked::Failed,
        };
        keep(settings, output, asked);
        let end = match measured.verdict {
            Verdict::Off => {
                // Its profile is there by now, by its very id.
                Settings::set_profile_offset(&mut settings.audio_profiles, output, offset);
                End::Set(settings.audio_offset_for(Some(output)))
            }
            Verdict::Fine => End::Fine,
            Verdict::Silent => End::Silent,
            Verdict::TooLate => End::TooLate,
            Verdict::Uneven => End::Uneven {
                again: !std::mem::replace(&mut self.uneven, true),
            },
        };
        for twin in &others {
            keep_twin(settings, twin, output, asked);
        }
        if asked == Asked::Failed {
            others.push(self.output.clone());
            others.retain(|o| self.failed.iter().all(|f| f.id != o.id));
            self.failed.append(&mut others);
        }
        end
    }

    /// The output `ran_on` as it was seen under other ids: in this run, and
    /// before it or in an earlier try where those are known to be its.
    fn seen_otherwise(&self, ran: &Ran<'_>, ran_on: &DeviceFingerprint) -> Vec<DeviceFingerprint> {
        let mut others: Vec<DeviceFingerprint> = Vec::new();
        let read = [ran.began, ran.counted, ran.ended].into_iter().flatten();
        let before = [&self.output].into_iter().chain(&self.failed);
        for o in read.chain(before.filter(|o| known_to_be(o, ran_on))) {
            if o.id != ran_on.id && others.iter().all(|other| other.id != o.id) {
                others.push(o.clone());
            }
        }
        others
    }

    /// Whether all that is known of `output` is an earlier try's of this
    /// check, which had no result: no answer yet.
    fn only_tried(&self, settings: &Settings, output: &DeviceFingerprint) -> bool {
        (self.failed.iter()).any(|t| same_audio_device(&t.id, &output.id))
            && only_failed(settings, output)
    }

    /// Skipped, before a run or during one: kept (save the settings), but
    /// never over what an earlier run came to, nor after one there was no
    /// need of.
    pub fn skip(&self, settings: &mut Settings) {
        let asked = settings
            .audio_profile(&self.output.id)
            .and_then(|p| p.asked);
        if asked.is_none() && !self.not_needed {
            keep(settings, &self.output, Asked::Skipped);
        }
    }
}

/// What the web's sound context says of the output it plays on.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    pub running: bool,
    /// The output's delay (seconds; 0: not said yet); `None` in a browser
    /// that has no such report.
    pub delay: Option<f64>,
}

impl Heard {
    /// It runs, and has said the delay it has to say.
    fn says_all(&self) -> bool {
        self.running && self.delay.is_none_or(|d| d > 0.0)
    }
}

/// The web's wait for one sound context to run and say its output's delay,
/// before the output is looked at. What it waited for in vain it does not
/// wait for again, but once for a context that ran after all
/// ([`Self::ran_after_all`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct Wait {
    /// Whether the context ran as the last wait ended in vain.
    ran_in_vain: Option<bool>,
    /// It ran after all, and was given its second wait.
    second: bool,
}

impl Wait {
    /// Whether there is nothing more to wait for (`None`: no context).
    pub fn over(&self, heard: Option<Heard>) -> bool {
        heard.is_none_or(|h| h.says_all() || self.ran_in_vain == Some(h.running))
    }

    /// The wait ended (over, or as long as it may be) with this.
    pub fn ended(&mut self, heard: Option<Heard>) {
        self.ran_in_vain = heard.filter(|h| !h.says_all()).map(|h| h.running);
    }

    /// The context runs now: where the last wait ended before it did, it is
    /// waited for again, once in its life. An output late at every resume
    /// thus costs two waits and none after, and is not asked about while
    /// that context lives.
    pub fn ran_after_all(&mut self) {
        if self.ran_in_vain == Some(false) && !self.second {
            self.ran_in_vain = None;
            self.second = true;
        }
    }
}

/// A full calibration found `output`'s sound right as it is: an answer to
/// this check too, kept in `settings` while it is on, where `output` has
/// none yet. Whether it was (save them).
pub fn found_right(settings: &mut Settings, output: &DeviceFingerprint) -> bool {
    let answered = settings
        .audio_profile(&output.id)
        .is_some_and(|p| p.asked.is_some());
    let keeps = settings.sound_check && !answered;
    if keeps {
        keep(settings, output, Asked::Fine);
    }
    keeps
}

/// `asked` kept of `output`: in the profile a play on it goes by, but for
/// one that says no delay in its very own, new at the offset such a play
/// had (a mark moves none).
fn keep<'a>(
    settings: &'a mut Settings,
    output: &DeviceFingerprint,
    asked: Asked,
) -> &'a mut OffsetProfile {
    let initial = settings.audio_offset_for(Some(output));
    let profiles = &mut settings.audio_profiles;
    let p = if says_nothing(output) {
        Settings::touch_exact_profile(profiles, output, initial)
    } else {
        Settings::touch_profile(profiles, output, initial)
    };
    p.asked = Some(asked);
    p
}

/// [`keep`] of `twin`, the output `reported` as it was seen without its
/// report or at another delay: with its offset where the twin's id is no
/// other output's too, and never the output seen last, which is the one that
/// reported. One at another delay with an offset of its own stays as it is.
fn keep_twin(
    settings: &mut Settings,
    twin: &DeviceFingerprint,
    reported: &DeviceFingerprint,
    asked: Asked,
) {
    let of = |o: &DeviceFingerprint| settings.audio_profile(&o.id);
    let same = |p: &OffsetProfile| of(reported).is_some_and(|r| r.id == p.id);
    let as_it_is = |p: &OffsetProfile| same(p) || (has_offset(p) && !says_nothing(twin));
    if twin.id == reported.id || of(twin).is_some_and(as_it_is) {
        return;
    }
    let offset = settings.audio_offset_for(Some(reported));
    let p = keep(settings, twin, asked);
    p.last_seen = 0.0;
    if (names_its_output(&twin.id) || !says_nothing(twin)) && !p.calibrated {
        p.offset = offset;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_platform::AudioLink;
    use ddi_platform::devices::{desktop_audio_id, web_audio_id};

    fn on() -> Settings {
        Settings {
            sound_check: true,
            ..Settings::default()
        }
    }

    fn web(base: u32, out: u32) -> DeviceFingerprint {
        DeviceFingerprint::new(
            web_audio_id(48_000, base, out),
            DeviceFacts::Audio {
                name: None,
                rate: 48_000,
                latency_ms: base + out,
                link: Some(AudioLink::guess(out, base)),
            },
        )
    }

    fn desktop(name: &str, ms: u32) -> DeviceFingerprint {
        DeviceFingerprint::new(
            desktop_audio_id("CoreAudio", name, 44_100, (ms + 2) / 5 * 5),
            DeviceFacts::Audio {
                name: Some(name.into()),
                rate: 44_100,
                latency_ms: ms,
                link: None,
            },
        )
    }

    /// The run was on an output that needs no check, and moved no offset
    /// of its play's.
    const NOT_NEEDED: End = End::NotNeeded {
        void: false,
        now: None,
    };

    fn measured(verdict: Verdict, mean: f64) -> Measured {
        Measured {
            verdict,
            mean,
            sd: 0.01,
            hits: 15,
            misses: 0,
        }
    }

    /// An output that says so many milliseconds, on the web and on desktop.
    const SHELLS: [fn(u32) -> DeviceFingerprint; 2] = [|ms| web(10, ms), |ms| desktop("Odd", ms)];

    /// Whether it is told its name (desktop's).
    fn named(output: &DeviceFingerprint) -> bool {
        matches!(output.facts, DeviceFacts::Audio { name: Some(_), .. })
    }

    /// What is kept of `output`, and the offset a play on it has.
    fn kept_of(s: &Settings, output: &DeviceFingerprint) -> Option<(Option<Asked>, f64)> {
        s.audio_profile(&output.id).map(|p| (p.asked, p.offset))
    }

    /// How many devices the list has of one output's profiles: a line each
    /// that says a delay where their ids name none (the web's).
    fn lines(s: &Settings) -> usize {
        let says = |p: &&OffsetProfile| audio_parts(&p.id).is_some_and(|(_, ms)| ms > 0);
        match &s.audio_profiles[0].facts {
            Some(DeviceFacts::Audio { name: None, .. }) => {
                s.audio_profiles.iter().filter(says).count().max(1)
            }
            _ => 1,
        }
    }

    /// A run on `output` from its beginning to its end.
    fn ran(output: &DeviceFingerprint) -> Ran<'_> {
        came_late(output, output)
    }

    /// A run on `silent`, whose report `says` came before it ended.
    fn came_late<'a>(silent: &'a DeviceFingerprint, says: &'a DeviceFingerprint) -> Ran<'a> {
        Ran {
            began: Some(silent),
            counted: None,
            ended: Some(says),
        }
    }

    fn check(output: &DeviceFingerprint) -> Check {
        Check::wanted(&on(), Some(output.clone()), Next::Songs).expect("asked")
    }

    /// The first requirement: with the switch off nothing is asked, and
    /// the settings are stored as they were before it.
    #[test]
    fn off_nothing_is_asked_nor_stored() {
        let mut s = Settings::default();
        assert!(!s.sound_check);
        for output in [web(10, 200), web(10, 0), desktop("Headset", 205)] {
            assert_eq!(why(&s, &output), None);
            assert_eq!(Check::wanted(&s, Some(output.clone()), Next::Songs), None);
            Settings::touch_profile(&mut s.audio_profiles, &output, 0.0);
        }
        let text = serde_json::to_string(&s).unwrap();
        assert!(
            !text.contains("sound_check") && !text.contains("asked"),
            "{text}"
        );
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(serde_json::to_string(&back).unwrap(), text);
    }

    #[test]
    fn a_long_report_or_none_is_asked_about() {
        let s = on();
        for (output, want) in [
            (web(10, 15), None),
            (web(10, 35), None),
            (web(10, 40), Some(Why::Late(50))),
            (web(10, 160), Some(Why::Late(170))),
            // Its own delay known, the output's not.
            (web(10, 0), Some(Why::Unknown)),
            (web(0, 0), Some(Why::Unknown)),
            (desktop("Speakers", 12), None),
            (desktop("Speakers", 49), None),
            (desktop("Headset", 205), Some(Why::Late(205))),
            (desktop("Odd", 0), Some(Why::Unknown)),
            // Its id is the same, and it says how short its delay is.
            (desktop("Interface", 1), None),
            (desktop("Interface", 2), None),
            // Of no shell's form: nothing is known to be wrong.
            (DeviceFingerprint::new("audio:x", "a test's"), None),
        ] {
            assert_eq!(why(&s, &output), want, "{}", output.id);
        }
        assert_eq!(Check::wanted(&s, None, Next::Songs), None, "no sound");
    }

    #[test]
    fn an_output_with_an_answer_is_not_asked_about() {
        let headset = desktop("Headset", 205);
        // An offset set by hand for every output, or for this one.
        let mut s = on();
        s.audio_offset = 0.02;
        assert_eq!(why(&s, &headset), None);
        let mut s = on();
        Settings::touch_profile(&mut s.audio_profiles, &headset, 0.0);
        assert!(why(&s, &headset).is_some(), "only seen");
        s.audio_profiles[0].offset = -0.01;
        assert_eq!(why(&s, &headset), None);
        // Calibrated to nothing.
        let mut s = on();
        Settings::set_profile_offset(&mut s.audio_profiles, &headset, 0.0);
        assert_eq!(why(&s, &headset), None);
        // Asked, whatever came of it; another output still is.
        for asked in [Asked::Set, Asked::Fine, Asked::Skipped, Asked::Failed] {
            let mut s = on();
            keep(&mut s, &headset, asked);
            let text = serde_json::to_string(&s).unwrap();
            let s: Settings = serde_json::from_str(&text).unwrap();
            assert_eq!(s.audio_profiles[0].asked, Some(asked));
            assert_eq!(why(&s, &headset), None);
            // Its report a little different at the next start.
            assert_eq!(why(&s, &desktop("Headset", 198)), None);
            assert!(why(&s, &desktop("Another", 205)).is_some());
        }
        // An answer of a later build is no answer, and loses no settings.
        let mut s = on();
        keep(&mut s, &headset, Asked::Fine);
        let text = serde_json::to_string(&s)
            .unwrap()
            .replace("\"fine\"", "\"maybe\"");
        let s: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(
            (s.audio_profiles.len(), s.audio_profiles[0].asked),
            (1, None)
        );
    }

    /// A result sets that output's sound offset, and nothing else.
    #[test]
    fn a_result_sets_the_output_s_offset_alone() {
        let headset = desktop("Headset", 205);
        let mut s = on();
        let end =
            check(&headset).settle(&mut s, &measured(Verdict::Off, 0.15), ran(&headset), false);
        assert_eq!(end, End::Set(0.15));
        let p = &s.audio_profiles[0];
        assert_eq!(
            (p.offset, p.calibrated, p.asked),
            (0.15, true, Some(Asked::Set))
        );
        let rest = Settings {
            audio_profiles: Vec::new(),
            ..s.clone()
        };
        assert_eq!(rest, on());
        // Any other end sets no offset.
        for (verdict, end, asked) in [
            (Verdict::Fine, End::Fine, Asked::Fine),
            (Verdict::Silent, End::Silent, Asked::Failed),
            (Verdict::TooLate, End::TooLate, Asked::Failed),
            (Verdict::Uneven, End::Uneven { again: true }, Asked::Failed),
        ] {
            let mut s = on();
            let mut c = check(&headset);
            assert_eq!(
                c.settle(&mut s, &measured(verdict, 0.2), Ran::default(), false),
                end
            );
            let p = &s.audio_profiles[0];
            assert_eq!((p.offset, p.calibrated, p.asked), (0.0, false, Some(asked)));
            // Skipped after it: what it came to stays.
            c.skip(&mut s);
            assert_eq!(s.audio_profiles[0].asked, Some(asked));
        }
    }

    /// The output asked about went before the run, which was on another:
    /// one that is not to be asked about itself is left as it is, and
    /// neither has a mark, not of the way on either; one that is has the
    /// run's answer.
    #[test]
    fn a_run_on_another_output_leaves_a_known_one_alone() {
        let headset = desktop("Headset", 205);
        let other = desktop("Another", 205);
        let mut calibrated = on();
        Settings::set_profile_offset(&mut calibrated.audio_profiles, &other, 0.045);
        let mut by_hand = on();
        Settings::touch_profile(&mut by_hand.audio_profiles, &other, 0.0).offset = -0.01;
        let mut skipped = on();
        keep(&mut skipped, &other, Asked::Skipped);
        for (settings, ran_on) in [
            (calibrated, &other),
            (by_hand, &other),
            (skipped, &other),
            (on(), &desktop("Speakers", 12)),
        ] {
            for verdict in [Verdict::Off, Verdict::Fine, Verdict::Silent] {
                let mut s = settings.clone();
                let mut c = check(&headset);
                let end = c.settle(&mut s, &measured(verdict, 0.045), ran(ran_on), false);
                assert_eq!((end, &s), (NOT_NEEDED, &settings), "{verdict:?}");
                c.skip(&mut s);
                assert_eq!(s, settings, "on, kept as no skip");
            }
        }
        let mut s = on();
        let end = check(&headset).settle(&mut s, &measured(Verdict::Off, 0.1), ran(&other), false);
        assert_eq!(end, End::Set(0.1));
        assert_eq!(s.audio_profiles.len(), 1);
        assert_eq!(s.audio_profiles[0].asked, Some(Asked::Set));
        assert!(why(&s, &headset).is_some(), "asked about when it is back");
    }

    /// An output asked about as it said nothing, whose report came by the
    /// run: the same output, so neither what it is known by then is asked
    /// about again, and what was set of it before stays.
    #[test]
    fn a_report_that_comes_late_is_the_same_output_s() {
        for (silent, says) in [
            (web(10, 0), web(10, 30)),
            (desktop("Odd", 0), desktop("Odd", 205)),
        ] {
            for (verdict, asked, offset) in [
                (Verdict::Off, Asked::Set, 0.1),
                (Verdict::Fine, Asked::Fine, 0.0),
                (Verdict::Silent, Asked::Failed, 0.0),
            ] {
                let mut s = on();
                let mut c = check(&silent);
                c.settle(&mut s, &measured(verdict, 0.1), ran(&says), false);
                let of = |o: &DeviceFingerprint| s.audio_profile(&o.id).expect("kept");
                assert_eq!((of(&says).asked, of(&says).offset), (Some(asked), offset));
                assert_eq!(of(&silent).asked, Some(asked));
                assert_eq!((why(&s, &silent), why(&s, &says)), (None, None));
            }
            // Calibrated before.
            let mut s = on();
            Settings::set_profile_offset(&mut s.audio_profiles, &says, 0.02);
            s.audio_profiles[0].last_seen = 1.0;
            let before = s.clone();
            let mut c = check(&silent);
            let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), ran(&says), false);
            assert_eq!(end, NOT_NEEDED);
            assert_eq!(why(&s, &silent), None, "not asked at every press");
            // Its twin's mark, and nothing else.
            let mut but_the_twin = s.clone();
            let twin = but_the_twin.audio_profiles.pop().expect("kept");
            assert_eq!((&twin.id, twin.asked), (&silent.id, Some(Asked::Fine)));
            assert_eq!(but_the_twin, before);
            // The one in use is the one seen last still.
            s.display_profiles = s.audio_profiles.clone();
            assert_eq!(s.last_devices().map(|d| d.0), Some(says.id.clone()));
        }
        // Another device that says nothing is another output.
        let mut s = on();
        let end = check(&desktop("Odd", 0)).settle(
            &mut s,
            &measured(Verdict::Off, 0.1),
            ran(&desktop("Speakers", 12)),
            false,
        );
        assert_eq!((end, s), (NOT_NEEDED, on()));
    }

    /// The report was there at the press, and the run's own sound had none
    /// as it began: the same output still, whose answer and offset are kept
    /// under the id that reported, over what the run was played with.
    #[test]
    fn a_report_the_run_did_not_have_is_the_same_output_s() {
        for (silent, says) in [
            (web(10, 0), web(10, 200)),
            (desktop("Odd", 0), desktop("Odd", 205)),
        ] {
            for (verdict, want, asked, offset) in [
                (Verdict::Off, End::Set(0.1), Asked::Set, 0.1),
                (Verdict::Fine, End::Fine, Asked::Fine, 0.0),
                (Verdict::Silent, End::Silent, Asked::Failed, 0.0),
            ] {
                // The report came during the run, whether or not it was
                // there at the press.
                for asked_as in [&says, &silent] {
                    let mut s = on();
                    let mut c = check(asked_as);
                    // The run's play keeps what it is on.
                    Settings::touch_profile(&mut s.audio_profiles, &silent, 0.0).last_seen = 5.0;
                    let run = came_late(&silent, &says);
                    let end = c.settle(&mut s, &measured(verdict, 0.1), run, false);
                    assert_eq!((end, &c.output), (want, &says), "{}", asked_as.id);
                    let p = s.audio_profile(&says.id).expect("kept");
                    assert_eq!((p.asked, p.offset), (Some(asked), offset));
                    assert_eq!((why(&s, &silent), why(&s, &says)), (None, None));
                    assert_eq!(s.audio_profiles[0].last_seen, 0.0, "not the one seen last");
                }
            }
            // Tried again, its report there in one run and not in the other.
            for runs in [[&silent, &says], [&says, &silent]] {
                for asked_as in [&silent, &says] {
                    let mut s = on();
                    let mut c = check(asked_as);
                    let uneven = measured(Verdict::Uneven, 0.0);
                    c.settle(&mut s, &uneven, came_late(runs[0], &says), false);
                    let run = came_late(runs[1], &says);
                    let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), run, false);
                    assert_eq!(end, End::Set(0.1), "{} {runs:?}", asked_as.id);
                    assert_eq!(s.audio_offset_for(Some(&says)), 0.1);
                    assert_eq!((why(&s, &silent), why(&s, &says)), (None, None));
                }
            }
        }
        // Played at an offset the unreported id had: the measure adds to it.
        let mut s = on();
        Settings::set_profile_offset(&mut s.audio_profiles, &web(10, 0), 0.03);
        let end = check(&web(10, 200)).settle(
            &mut s,
            &measured(Verdict::Off, 0.1),
            came_late(&web(10, 0), &web(10, 200)),
            false,
        );
        assert_eq!(end, End::Set(0.13));
        // The one that reported at last is another output, not to be asked
        // about: nor is its unreported twin from now on.
        let (silent, speakers) = (web(10, 0), web(10, 15));
        let mut s = on();
        let run = came_late(&silent, &speakers);
        let end = check(&web(10, 200)).settle(&mut s, &measured(Verdict::Off, 0.1), run, false);
        assert_eq!(end, NOT_NEEDED);
        let kept: Vec<_> = (s.audio_profiles.iter())
            .map(|p| (&p.id, p.asked, p.offset))
            .collect();
        assert_eq!(kept, [(&silent.id, Some(Asked::Fine), 0.0)]);
    }

    /// The report was there at the press, and never came in the run: what
    /// was measured holds the whole delay, so that it is the unreported
    /// id's alone, and the one that reported is asked about again.
    #[test]
    fn a_report_that_never_came_in_the_run_leaves_its_id_alone() {
        for (silent, says) in [
            (web(10, 0), web(10, 200)),
            (desktop("Odd", 0), desktop("Odd", 205)),
        ] {
            let of = |s: &Settings, o: &DeviceFingerprint| {
                s.audio_profile(&o.id).map(|p| (p.asked, p.offset))
            };
            // It is not there at the end, or the shell cannot say.
            for ended in [Some(&silent), None] {
                let never = Ran {
                    began: Some(&silent),
                    counted: Some(&silent),
                    ended,
                };
                for (verdict, want, asked, offset) in [
                    (Verdict::Off, End::Set(0.2), Asked::Set, 0.2),
                    (Verdict::Fine, End::Fine, Asked::Fine, 0.0),
                    (Verdict::Silent, End::Silent, Asked::Failed, 0.0),
                ] {
                    let mut s = on();
                    let mut c = check(&says);
                    let end = c.settle(&mut s, &measured(verdict, 0.2), never, false);
                    assert_eq!((end, &c.output), (want, &silent));
                    assert_eq!(of(&s, &silent), Some((Some(asked), offset)));
                    assert_eq!((of(&s, &says), why(&s, &silent)), (None, None));
                    assert!(why(&s, &says).is_some(), "asked about again");
                }
                let uneven = measured(Verdict::Uneven, 0.0);
                let off = measured(Verdict::Off, 0.2);
                // Tried again: with its report, it is the output's own.
                let mut s = on();
                let mut c = check(&says);
                c.settle(&mut s, &uneven, never, false);
                let end = c.settle(&mut s, &off, ran(&says), false);
                assert_eq!((end, of(&s, &says).unwrap().1), (End::Set(0.2), 0.2));
                // Without it after a run that had it, or had it at last:
                // that run's mark on the unreported id is no answer.
                for first in [ran(&says), came_late(&silent, &says)] {
                    let mut s = on();
                    let mut c = check(&says);
                    c.settle(&mut s, &uneven, first, false);
                    let end = c.settle(&mut s, &off, never, false);
                    assert_eq!((end, of(&s, &silent).unwrap().1), (End::Set(0.2), 0.2));
                    assert_eq!(of(&s, &says), Some((Some(Asked::Failed), 0.0)));
                }
                // Known already under the id that says nothing: left alone,
                // after an uneven run too.
                let mut s = on();
                Settings::set_profile_offset(&mut s.audio_profiles, &silent, 0.03);
                let before = s.clone();
                let end = check(&says).settle(&mut s, &off, never, false);
                assert_eq!((end, &s), (NOT_NEEDED, &before));
                let mut c = check(&says);
                c.settle(&mut s, &uneven, came_late(&silent, &says), false);
                assert_eq!(c.settle(&mut s, &off, never, false), NOT_NEEDED);
                assert_eq!(s.audio_offset_for(Some(&silent)), 0.03);
            }
        }
    }

    /// The report came among the presses that count: some of them hold the
    /// delay and some do not, so that nothing is kept, whatever they came
    /// to. One that came before them, or of which nobody can say, is the
    /// output's as ever.
    #[test]
    fn a_report_that_came_among_the_presses_that_count_keeps_nothing() {
        for (silent, says) in [
            (web(10, 0), web(10, 200)),
            (desktop("Odd", 0), desktop("Odd", 205)),
        ] {
            for asked_as in [&says, &silent] {
                let run = |counted| Ran {
                    counted,
                    ..came_late(&silent, &says)
                };
                for verdict in [
                    Verdict::Off,
                    Verdict::Fine,
                    Verdict::Silent,
                    Verdict::TooLate,
                    Verdict::Uneven,
                ] {
                    let mut s = on();
                    let mut c = check(asked_as);
                    let end = c.settle(&mut s, &measured(verdict, 0.1), run(Some(&silent)), false);
                    assert_eq!((end, &s), (End::DeviceChanged, &on()), "{verdict:?}");
                    assert_eq!((&c.output, c.uneven), (asked_as, false), "no try gone");
                    assert!(why(&s, &silent).is_some() && why(&s, &says).is_some());
                }
                let off = measured(Verdict::Off, 0.1);
                for counted in [Some(&says), None] {
                    let mut s = on();
                    let end = check(asked_as).settle(&mut s, &off, run(counted), false);
                    assert_eq!(end, End::Set(0.1), "{counted:?}");
                    assert_eq!(s.audio_offset_for(Some(&says)), 0.1);
                    assert_eq!((why(&s, &silent), why(&s, &says)), (None, None));
                }
            }
        }
        // An output known already under the id it reported needs no check,
        // measured or not: its twin alone is kept, as after any other run.
        for (silent, says) in [
            (web(10, 0), web(10, 200)),
            (desktop("Odd", 0), desktop("Odd", 205)),
        ] {
            let mut s = on();
            Settings::set_profile_offset(&mut s.audio_profiles, &says, 0.02);
            let run = Ran {
                counted: Some(&silent),
                ..came_late(&silent, &says)
            };
            let mut c = check(&silent);
            let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), run, false);
            // (Its play's id has the offset now, where it names the output.)
            let now = named(&silent).then_some(0.02);
            let known = End::NotNeeded { void: true, now };
            assert_eq!((end, c.not_needed), (known, true));
            assert_eq!(s.audio_offset_for(Some(&says)), 0.02);
            let twin = s.audio_profile(&silent.id).map(|p| p.asked);
            assert_eq!(twin, Some(Some(Asked::Fine)));
        }
        // A delay of a step or two, now under the first and now over it,
        // is no report that came: it moves no measure by more than itself.
        let mut s = on();
        let run = Ran {
            began: Some(&web(10, 0)),
            counted: Some(&web(10, 0)),
            ended: Some(&web(10, 5)),
        };
        let end = check(&web(10, 0)).settle(&mut s, &measured(Verdict::Off, 0.1), run, false);
        assert_eq!(end, End::Set(0.1));
    }

    /// The first try had no result, its report late: the second's answer,
    /// of a run that had the report throughout, is its unreported twin's
    /// too, with the offset where the twin's id names the output.
    #[test]
    fn a_second_try_s_answer_is_the_twin_s_too() {
        for (silent, says, copy) in [
            (web(10, 0), web(10, 200), 0.0),
            (desktop("Odd", 0), desktop("Odd", 205), 0.1),
        ] {
            for first in [Verdict::Silent, Verdict::TooLate, Verdict::Uneven] {
                for (asked_as, run) in [
                    (&says, came_late(&silent, &says)),
                    (&silent, came_late(&silent, &says)),
                    (&silent, ran(&says)),
                ] {
                    let mut s = on();
                    let mut c = check(asked_as);
                    c.settle(&mut s, &measured(first, 0.0), run, false);
                    let of = |s: &Settings, o: &DeviceFingerprint| {
                        let p = s.audio_profiles.iter().find(|p| p.id == o.id);
                        p.map(|p| (p.asked, p.offset))
                    };
                    let failed = Some((Some(Asked::Failed), 0.0));
                    assert_eq!((of(&s, &silent), of(&s, &says)), (failed, failed));
                    let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), ran(&says), false);
                    assert_eq!(end, End::Set(0.1), "{first:?}");
                    assert_eq!(of(&s, &says), Some((Some(Asked::Set), 0.1)));
                    assert_eq!(of(&s, &silent), Some((Some(Asked::Set), copy)), "{first:?}");
                }
            }
            // The first's report came among the presses that count.
            let (mut s, mut c) = (on(), check(&says));
            let off = measured(Verdict::Off, 0.1);
            let among = Ran {
                counted: Some(&silent),
                ..came_late(&silent, &says)
            };
            assert_eq!(c.settle(&mut s, &off, among, false), End::DeviceChanged);
            assert_eq!(c.settle(&mut s, &off, ran(&says), false), End::Set(0.1));
            let twin = (why(&s, &silent), s.audio_offset_for(Some(&silent)));
            assert_eq!(twin, (None, copy));
        }
    }

    /// Every end the card offers another try after, however its run was,
    /// against every second try: that one's result is kept of the output it
    /// was on, whatever the first came to, but for an output that is not to
    /// be asked about.
    #[test]
    fn a_second_try_is_kept_whatever_the_first_came_to() {
        #[derive(Clone, Copy, Debug, PartialEq)]
        enum Report {
            There,
            Late,
            Never,
        }
        for (silent, says, other, speakers) in [
            (web(10, 0), web(10, 200), web(20, 180), web(20, 15)),
            (
                desktop("Odd", 0),
                desktop("Odd", 205),
                desktop("Another", 205),
                desktop("Speakers", 12),
            ),
        ] {
            let run = |report| match report {
                Report::There => ran(&says),
                Report::Late => came_late(&silent, &says),
                Report::Never => ran(&silent),
            };
            let changed = Ran {
                counted: Some(&silent),
                ..came_late(&silent, &says)
            };
            // The first's verdict, `None` for an output that changed.
            let firsts = [
                Some(Verdict::Silent),
                Some(Verdict::TooLate),
                Some(Verdict::Uneven),
                None,
            ];
            for asked_as in [&says, &silent] {
                for verdict in firsts {
                    for first in [Report::There, Report::Late, Report::Never] {
                        let tried = || {
                            let (mut s, mut c) = (on(), check(asked_as));
                            let (m, r) = match verdict {
                                Some(v) => (measured(v, 0.0), run(first)),
                                None => (measured(Verdict::Off, 0.1), changed),
                            };
                            let end = c.settle(&mut s, &m, r, false);
                            let again = [
                                End::Silent,
                                End::TooLate,
                                End::Uneven { again: true },
                                End::DeviceChanged,
                            ];
                            assert!(again.contains(&end), "{end:?}");
                            (s, c)
                        };
                        let off = measured(Verdict::Off, 0.1);
                        let what = format!("{} {verdict:?} {first:?}", asked_as.id);
                        for second in [Report::There, Report::Late, Report::Never] {
                            let (mut s, mut c) = tried();
                            let end = c.settle(&mut s, &off, run(second), false);
                            assert_eq!(end, End::Set(0.1), "{what}, then {second:?}");
                            let its = if second == Report::Never {
                                &silent
                            } else {
                                &says
                            };
                            let p = s.audio_profile(&its.id).expect("kept");
                            assert_eq!((p.asked, p.offset), (Some(Asked::Set), 0.1), "{what}");
                            // Its twin too, where the press or a try saw it.
                            let seen = asked_as == &silent
                                || verdict.is_none()
                                || [first, second] != [Report::There; 2];
                            let asks = why(&s, &silent).is_some();
                            assert_eq!(asks, !seen, "{what}, then {second:?}");
                        }
                        let (mut s, mut c) = tried();
                        let end = c.settle(&mut s, &off, ran(&other), false);
                        assert_eq!(end, End::Set(0.1), "{what}, then another");
                        assert_eq!(s.audio_offset_for(Some(&other)), 0.1);
                        assert_eq!(s.audio_offset_for(Some(&says)), 0.0);
                        let (mut s, mut c) = tried();
                        let before = s.clone();
                        let end = c.settle(&mut s, &off, ran(&speakers), false);
                        assert_eq!((end, &s), (NOT_NEEDED, &before), "{what}");
                    }
                }
            }
            // Three without a result: with the report, without it, with it.
            let (mut s, mut c) = (on(), check(&says));
            for run in [ran(&says), ran(&silent)] {
                let end = c.settle(&mut s, &measured(Verdict::Silent, 0.0), run, false);
                assert_eq!(end, End::Silent);
            }
            let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), ran(&says), false);
            assert_eq!((end, s.audio_offset_for(Some(&says))), (End::Set(0.1), 0.1));
        }
    }

    /// The readings say another output than one before them in the run, or
    /// that its report went, whatever the shell noticed: what was measured
    /// is of neither.
    #[test]
    fn a_run_whose_readings_are_of_two_outputs_keeps_nothing() {
        let (silent, says) = (web(10, 0), web(10, 200));
        let (speakers, other) = (web(10, 15), web(20, 200));
        let off = measured(Verdict::Off, 0.1);
        for (began, counted, ended) in [
            (&says, None, &speakers),
            (&says, None, &other),
            (&says, None, &silent),
            (&says, Some(&says), &speakers),
            (&says, Some(&speakers), &speakers),
            (&says, Some(&speakers), &says),
            (&says, Some(&silent), &says),
            (&silent, Some(&says), &speakers),
            (&silent, Some(&speakers), &says),
            (&silent, Some(&says), &silent),
        ] {
            let run = Ran {
                began: Some(began),
                counted,
                ended: Some(ended),
            };
            for asked_as in [&says, &silent] {
                let (mut s, mut c) = (on(), check(asked_as));
                let end = c.settle(&mut s, &off, run, false);
                assert_eq!((end, &s), (End::DeviceChanged, &on()), "{run:?}");
                assert_eq!(c, check(asked_as), "no try gone");
            }
        }
        // It began on nobody knows what: the one asked about.
        let run = Ran {
            ended: Some(&speakers),
            ..Ran::default()
        };
        let mut s = on();
        let end = check(&says).settle(&mut s, &off, run, false);
        assert_eq!((end, s), (End::DeviceChanged, on()));
    }

    /// The devices as looked at during a run: its output's own report, and a
    /// delay that wanders by less than a result over all the looks, are no
    /// change; anything else is, for good.
    #[test]
    fn a_shell_s_looks_say_whether_the_output_changed() {
        let display = |id: &str| DeviceFingerprint::new(id, id);
        for output in SHELLS {
            for (looks, moved) in [
                (&[200, 215, 230, 215, 200][..], false),
                (&[0, 0, 200, 230, 195], false),
                (&[5, 0, 5], false),
                (&[200, 230, 260, 260, 230, 205], true),
                (&[230, 215, 200, 190, 200], true),
                (&[0, 200, 230, 190], true),
                (&[200, 0, 200], true),
            ] {
                let mut seen = Looks::default();
                for ms in looks {
                    seen.see(&output(*ms), &display("a"));
                }
                assert_eq!(seen.moved, moved, "{looks:?}");
            }
        }
        let on = DeviceProfile {
            audio: desktop("Odd", 0),
            display: display("a"),
        };
        for (audio, shown, moved) in [
            (desktop("Odd", 200), "a", false),
            (desktop("Odd", 0), "b", true),
            (desktop("Speakers", 0), "a", true),
        ] {
            let mut seen = Looks::of(Some(&on));
            seen.see(&audio, &display(shown));
            assert_eq!(seen.moved, moved, "{} {shown}", audio.id);
            let mut seen = Looks::of(None);
            seen.see(&audio, &display(shown));
            assert!(!seen.moved, "the first is what it is on");
        }
    }

    /// An output's report that wanders during a run is one output's while it
    /// moves the measure by less than a result the check would set; at that,
    /// or gone, some presses held another delay than the rest.
    #[test]
    fn a_report_that_wanders_less_than_a_result_is_one_output_s() {
        let off = measured(Verdict::Off, 0.1);
        // The three readings, and the one that has the answer, if any.
        let runs = [
            ([185, 195, 200], Some(185)),
            ([205, 195, 200], Some(205)),
            ([200, 185, 200], Some(200)),
            ([205, 170, 180], Some(205)),
            // Its report late, then a wander.
            ([0, 205, 200], Some(200)),
            ([0, 185, 200], Some(200)),
            ([0, 0, 0], Some(0)),
            // As far as a result, whichever two readings say it.
            ([185, 230, 230], None),
            ([185, 230, 185], None),
            ([200, 200, 160], None),
            ([170, 190, 210], None),
            ([0, 180, 220], None),
            // Its report went.
            ([200, 200, 0], None),
            ([200, 0, 0], None),
            ([200, 0, 200], None),
        ];
        // Known under each of its ids.
        let one = |s: &Settings, ids: &[&DeviceFingerprint], offset: f64, what: &str| {
            for o in ids {
                assert_eq!(why(s, o), None, "{what}: {}", o.id);
                // (The web's id that says nothing is every output's.)
                let shared = says_nothing(o) && ids.iter().any(|t| !says_nothing(t));
                let want = if shared && !named(o) { 0.0 } else { offset };
                assert_eq!(s.audio_offset_for(Some(o)), want, "{what}: {}", o.id);
            }
            assert_eq!(devices(&s.audio_profiles).count(), lines(s), "{what}");
        };
        for output in SHELLS {
            for (ms, kept) in runs {
                let [began, counted, ended] = ms.map(output);
                let run = Ran {
                    began: Some(&began),
                    counted: Some(&counted),
                    ended: Some(&ended),
                };
                for asked_as in [output(200), output(0)] {
                    let (mut s, mut c) = (on(), check(&asked_as));
                    let end = c.settle(&mut s, &off, run, false);
                    let what = format!("{} {ms:?}", asked_as.id);
                    let Some(kept) = kept.map(output) else {
                        assert_eq!((end, &s), (End::DeviceChanged, &on()), "{what}");
                        continue;
                    };
                    assert_eq!(end, End::Set(0.1), "{what}");
                    let set = s.audio_profiles.iter().find(|p| p.calibrated);
                    assert_eq!(set.map(|p| &p.id), Some(&kept.id), "{what}");
                    let mut ids = vec![&began, &counted, &ended];
                    ids.extend(same_output(&asked_as, &kept).then_some(&asked_as));
                    one(&s, &ids, 0.1, &what);
                    // As many after calibration's Reset, asked anew.
                    let listed = lines(&s);
                    drop_twins(&mut s.audio_profiles);
                    assert_eq!(s.audio_profiles.len(), listed, "{what}");

                    // No result, or nothing to set: the same.
                    for (verdict, asked) in [
                        (Verdict::Silent, Asked::Failed),
                        (Verdict::Fine, Asked::Fine),
                    ] {
                        let (mut s, mut c) = (on(), check(&asked_as));
                        c.settle(&mut s, &measured(verdict, 0.0), run, false);
                        one(&s, &ids, 0.0, &what);
                        assert!(s.audio_profiles.iter().all(|p| p.asked == Some(asked)));
                    }
                }
            }
        }
        for output in SHELLS {
            let of = |ms: u32| output(ms);
            let calibrated = |ms: u32| {
                let mut s = on();
                Settings::set_profile_offset(&mut s.audio_profiles, &of(ms), 0.045);
                s
            };
            // Known already at one of its delays, where the run began or came
            // to be: that answer is the others' too.
            // One it began on or reported at last is told of it.
            for (known, asked_as, readings, told) in [
                (185, 200, [185, 200, 200], false),
                (200, 185, [185, 195, 200], true),
                (200, 185, [185, 200, 185], true),
                (185, 0, [0, 185, 200], true),
            ] {
                let (mut s, mut c) = (calibrated(known), check(&of(asked_as)));
                let before = s.audio_profiles[0].clone();
                let [began, counted, ended] = readings.map(of);
                let run = Ran {
                    began: Some(&began),
                    counted: Some(&counted),
                    ended: Some(&ended),
                };
                let end = c.settle(&mut s, &off, run, false);
                let what = format!("{known} known, {asked_as} {readings:?}");
                let now = told.then_some(0.045);
                assert_eq!(end, End::NotNeeded { void: false, now }, "{what}");
                assert!(c.not_needed, "{what}");
                assert_eq!(s.audio_profiles[0], before, "{what}");
                one(&s, &[&began, &counted, &ended, &of(asked_as)], 0.045, &what);
            }
            // One device for as long as they say the same.
            let (began, ended) = (of(185), of(200));
            let run = Ran {
                ended: Some(&ended),
                ..ran(&began)
            };
            let mut s = on();
            check(&began).settle(&mut s, &off, run, false);
            Settings::set_profile_offset(&mut s.audio_profiles, &began, 0.02);
            assert_eq!(devices(&s.audio_profiles).count(), 2);
            // Another output than the one asked about, its delay about the
            // shortest asked about: measured, as it is one to ask about.
            let (began, ended) = (of(35), of(60));
            let run = Ran {
                ended: Some(&ended),
                ..ran(&began)
            };
            let mut s = on();
            let end = check(&of(200)).settle(&mut s, &off, run, false);
            assert_eq!(end, End::Set(0.1));
            one(&s, &[&began, &ended], 0.1, "about the shortest");
        }
    }

    /// An id its output was asked about under, less than a result from the
    /// run's: the run's output where it names it (desktop's). The web's names
    /// none and may be another's, of which the run says nothing: this one is
    /// too short to be asked about.
    #[test]
    fn an_id_asked_about_is_not_another_s_by_its_delay() {
        for output in SHELLS {
            let (asked_as, short) = (output(60), output(25));
            let mut s = on();
            let off = measured(Verdict::Off, 0.1);
            let end = check(&asked_as).settle(&mut s, &off, ran(&short), false);
            if named(&short) {
                let set = Some((Some(Asked::Set), 0.1));
                assert_eq!(end, End::Set(0.1));
                assert_eq!((kept_of(&s, &short), kept_of(&s, &asked_as)), (set, set));
            } else {
                assert_eq!((end, &s), (NOT_NEEDED, &on()));
                assert!(why(&s, &asked_as).is_some(), "asked about again");
            }
        }
    }

    /// The same where the run was on one that is known: its offset is the
    /// other id's too where that names the output, and else nothing is kept.
    #[test]
    fn an_id_asked_about_has_a_known_one_s_offset_by_name_alone() {
        for output in SHELLS {
            let (asked_as, known) = (output(200), output(185));
            let mut s = on();
            Settings::set_profile_offset(&mut s.audio_profiles, &known, 0.045);
            let before = s.clone();
            let mut c = check(&asked_as);
            let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), ran(&known), false);
            assert_eq!((end, c.not_needed), (NOT_NEEDED, true));
            assert_eq!(s.audio_profiles[0], before.audio_profiles[0]);
            if named(&known) {
                assert_eq!(kept_of(&s, &asked_as), Some((Some(Asked::Fine), 0.045)));
            } else {
                assert_eq!(s, before);
                assert!(why(&s, &asked_as).is_some(), "asked about again");
            }
        }
    }

    /// The same of an earlier try's ids, which had no result: a later try on
    /// one that says nearly as much answers for them by name alone.
    #[test]
    fn an_earlier_try_s_id_has_a_later_one_s_answer_by_name_alone() {
        for output in SHELLS {
            for (first, second, other) in [
                ([200, 200], 180, 200),
                ([185, 200], 200, 185),
                ([185, 200], 185, 200),
            ] {
                let what = format!("{} {first:?} {second}", output(0).id);
                let ([began, ended], second, other) =
                    (first.map(output), output(second), output(other));
                let run = Ran {
                    ended: Some(&ended),
                    ..ran(&began)
                };
                let (mut s, mut c) = (on(), check(&began));
                c.settle(&mut s, &measured(Verdict::TooLate, 0.0), run, false);
                let failed = Some((Some(Asked::Failed), 0.0));
                assert_eq!(kept_of(&s, &other), failed, "{what}");
                let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), ran(&second), false);
                let set = Some((Some(Asked::Set), 0.1));
                assert_eq!((end, kept_of(&s, &second)), (End::Set(0.1), set), "{what}");
                let its = if named(&other) { set } else { failed };
                assert_eq!(kept_of(&s, &other), its, "{what}");
            }
        }
    }

    /// Two outputs of the web's, their delays less than a result apart, and
    /// the same known of both: each is a device of the list, to forget by
    /// itself, and there still after calibration's Reset.
    #[test]
    fn two_outputs_of_no_name_are_two_devices() {
        for asked in [Asked::Skipped, Asked::Fine] {
            let mut s = on();
            for output in [web(10, 60), web(10, 85)] {
                keep(&mut s, &output, asked);
            }
            let both = s.audio_profiles.clone();
            assert_eq!(devices(&both).count(), 2, "{asked:?}");
            drop_twins(&mut s.audio_profiles);
            assert_eq!(s.audio_profiles, both, "{asked:?}");
            forget(&mut s.audio_profiles, 0);
            assert_eq!(s.audio_profiles, both[1..], "{asked:?}");
        }
    }

    /// The readings a run kept are one device where their ids name it, which
    /// its Forget takes whole. Where they do not, each is a line, with the
    /// same offset, and Forget takes the one.
    #[test]
    fn a_run_s_readings_are_one_device_by_name_alone() {
        for output in SHELLS {
            let [began, counted, ended] = [185, 195, 200].map(output);
            let run = Ran {
                began: Some(&began),
                counted: Some(&counted),
                ended: Some(&ended),
            };
            let mut s = on();
            check(&ended).settle(&mut s, &measured(Verdict::Off, 0.1), run, false);
            let listed: Vec<_> = devices(&s.audio_profiles)
                .map(|(_, p)| (p.id.clone(), p.offset))
                .collect();
            let (first, last) = ((began.id.clone(), 0.1), (ended.id.clone(), 0.1));
            forget(&mut s.audio_profiles, 0);
            if named(&began) {
                assert_eq!((listed, s.audio_profiles), (vec![first], Vec::new()));
            } else {
                assert_eq!(listed, [first, last]);
                assert_eq!((s.audio_profiles.len(), why(&s, &ended)), (1, None));
            }
        }
    }

    /// An unreported twin is hidden on both shells, kept before a check left
    /// any other twin or a profile had its facts, too.
    #[test]
    fn an_unreported_twin_is_no_device_on_either_shell() {
        for output in SHELLS {
            for facts in [true, false] {
                let mut s = on();
                keep(&mut s, &output(0), Asked::Fine);
                Settings::set_profile_offset(&mut s.audio_profiles, &output(200), 0.1);
                if !facts {
                    s.audio_profiles.iter_mut().for_each(|p| p.facts = None);
                }
                let listed: Vec<_> = devices(&s.audio_profiles).map(|(i, _)| i).collect();
                assert_eq!(listed, [1], "{} {facts}", output(0).id);
                forget(&mut s.audio_profiles, 1);
                assert_eq!(s.audio_profiles, []);
            }
        }
    }

    /// Two profiles of one output, each with an offset of its own that no
    /// test measured, and a run that reads both: neither takes the other's.
    #[test]
    fn an_offset_of_its_own_is_never_another_reading_s() {
        for output in SHELLS {
            for readings in [[185, 215], [215, 185]] {
                let [began, ended] = readings.map(output);
                let mut s = on();
                for (o, offset) in [(output(185), 0.03), (output(215), 0.05)] {
                    Settings::touch_profile(&mut s.audio_profiles, &o, 0.0).offset = offset;
                }
                let before = s.audio_profiles.clone();
                let run = Ran {
                    ended: Some(&ended),
                    ..ran(&began)
                };
                let end =
                    check(&output(200)).settle(&mut s, &measured(Verdict::Off, 0.1), run, false);
                assert_eq!(end, NOT_NEEDED, "{readings:?}");
                assert_eq!(s.audio_profiles[..2], before, "{readings:?}");
            }
        }
    }

    /// A first report among the presses that count moves the measure as a
    /// wander there does: by less than a result it is one output's, kept for
    /// the id that reports with the unreported its twin; from there on it is
    /// a change.
    #[test]
    fn a_short_first_report_among_the_presses_is_no_more_than_a_wander() {
        for output in SHELLS {
            for (ms, kept) in [
                ([0, 0, 15], Some(15)),
                ([0, 0, 30], Some(30)),
                ([200, 200, 230], Some(200)),
                ([0, 0, 40], None),
                ([200, 200, 240], None),
            ] {
                let [began, counted, ended] = ms.map(output);
                let run = Ran {
                    began: Some(&began),
                    counted: Some(&counted),
                    ended: Some(&ended),
                };
                let (mut s, mut c) = (on(), check(&began));
                let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), run, false);
                let Some(kept) = kept.map(output) else {
                    assert_eq!((end, s), (End::DeviceChanged, on()), "{ms:?}");
                    continue;
                };
                assert_eq!((end, &c.output), (End::Set(0.1), &kept), "{ms:?}");
                assert_eq!(s.audio_offset_for(Some(&kept)), 0.1, "{ms:?}");
                assert_eq!((why(&s, &began), why(&s, &ended)), (None, None));
                assert_eq!(devices(&s.audio_profiles).count(), lines(&s), "{ms:?}");
            }
        }
    }

    /// The shell cannot read the output as the run ends, and its report was
    /// there as the presses began to count: they were measured with it, so
    /// that the answer is the reporting id's, the other its twin.
    #[test]
    fn a_report_there_as_the_presses_count_is_enough() {
        for (silent, says, copy) in [
            (web(10, 0), web(10, 200), 0.0),
            (desktop("Odd", 0), desktop("Odd", 205), 0.1),
        ] {
            let run = Ran {
                began: Some(&silent),
                counted: Some(&says),
                ended: None,
            };
            for asked_as in [&says, &silent] {
                let (mut s, mut c) = (on(), check(asked_as));
                let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), run, false);
                assert_eq!((end, &c.output), (End::Set(0.1), &says));
                assert_eq!(s.audio_offset_for(Some(&says)), 0.1);
                assert_eq!(s.audio_offset_for(Some(&silent)), copy);
                assert_eq!((why(&s, &silent), why(&s, &says)), (None, None));
            }
        }
    }

    /// A play that starts before the report comes is at the offset of the
    /// output that reports, where the unreported id names it (desktop's),
    /// but for one calibrated on that id itself.
    #[test]
    fn an_unreported_id_that_names_its_output_has_its_offset() {
        let (silent, says) = (desktop("Odd", 0), desktop("Odd", 205));
        let off = measured(Verdict::Off, 0.15);
        let at = |s: &Settings| s.audio_offset_for(Some(&silent));
        let mut s = on();
        check(&silent).settle(&mut s, &off, ran(&says), false);
        assert_eq!(at(&s), 0.15);
        let copy = s.audio_profile(&silent.id).unwrap();
        assert!(!copy.calibrated, "no run's own result");
        let mut s = on();
        check(&says).settle(&mut s, &off, came_late(&silent, &says), false);
        assert_eq!(at(&s), 0.15);
        // Known already, not measured anew.
        let mut s = on();
        Settings::set_profile_offset(&mut s.audio_profiles, &says, 0.045);
        let end = check(&silent).settle(&mut s, &off, ran(&says), false);
        assert_eq!((end, at(&s)), (NOT_NEEDED, 0.045));
        // Calibrated as it says nothing.
        let mut s = on();
        Settings::set_profile_offset(&mut s.audio_profiles, &silent, 0.03);
        check(&says).settle(&mut s, &off, came_late(&silent, &says), false);
        assert_eq!((at(&s), s.audio_offset_for(Some(&says))), (0.03, 0.18));
    }

    /// The web's unreported id is every output's whose report has not come,
    /// and within a step of the ones that report little: with one output's
    /// offset it would move the plays of another, never calibrated.
    #[test]
    fn an_unreported_id_of_no_name_takes_no_offset() {
        let mut s = on();
        check(&web(10, 0)).settle(
            &mut s,
            &measured(Verdict::Off, 0.15),
            ran(&web(10, 200)),
            false,
        );
        assert_eq!(s.audio_offset_for(Some(&web(10, 200))), 0.15);
        for speakers in [web(10, 10), web(10, 5), web(10, 0)] {
            assert_eq!(s.audio_offset_for(Some(&speakers)), 0.0, "{}", speakers.id);
        }
    }

    /// An output that says a delay too short for its id to tell it from
    /// none is no unreported twin, and has the answer of any other.
    #[test]
    fn a_short_report_is_a_report() {
        let (long, short) = (desktop("Odd", 205), desktop("Odd", 1));
        let mut s = on();
        let end = check(&long).settle(&mut s, &measured(Verdict::Off, 0.1), ran(&short), false);
        assert_eq!((end, s), (NOT_NEEDED, on()));
        // The report that came late may be as short.
        let mut s = on();
        let mut c = check(&desktop("Odd", 0));
        let end = c.settle(&mut s, &measured(Verdict::Off, 0.1), ran(&short), false);
        assert_eq!((end, &c.output), (End::Set(0.1), &short));
        assert_eq!((s.audio_profiles.len(), why(&s, &short)), (1, None));
    }

    /// The run on the same output, its report a little different or come
    /// at last and short: its profile says what the run saw, as the play
    /// had it, and where one profile is both ids', nothing else is kept.
    #[test]
    fn a_profile_says_what_the_run_saw() {
        for (before, now) in [
            (desktop("Headset", 205), desktop("Headset", 198)),
            (desktop("Odd", 0), desktop("Odd", 9)),
            (web(10, 0), web(10, 10)),
        ] {
            for seen_before in [false, true] {
                let mut s = on();
                if seen_before {
                    Settings::touch_profile(&mut s.audio_profiles, &before, 0.0);
                }
                let mut c = check(&before);
                for (verdict, offset) in [(Verdict::Uneven, 0.0), (Verdict::Off, 0.1)] {
                    // The run's play keeps what it is on.
                    Settings::touch_profile(&mut s.audio_profiles, &now, 0.0).last_seen = 5.0;
                    let end = c.settle(&mut s, &measured(verdict, 0.1), ran(&now), false);
                    assert!(!matches!(end, End::NotNeeded { .. }), "{}", now.id);
                    assert_eq!((s.audio_profiles.len(), &c.output), (1, &now));
                    let p = &s.audio_profiles[0];
                    assert_eq!(
                        (&p.facts, &p.label, p.offset),
                        (&Some(now.facts.clone()), &now.label(), offset)
                    );
                    assert_eq!((why(&s, &before), why(&s, &now)), (None, None));
                }
            }
        }
    }

    /// What is kept under the id an output had before its report is kept
    /// under that very id: the web's outputs share a path, so that one
    /// whose delay is short is no more than a step from it, and stays as it
    /// is, its place among the ones seen too. The mark changes no play's
    /// offset on that id.
    #[test]
    fn a_neighbor_of_an_unreported_id_keeps_its_profile() {
        let (silent, says) = (web(10, 0), web(10, 200));
        for near in [web(10, 5), web(10, 10)] {
            let mut s = on();
            Settings::touch_profile(&mut s.audio_profiles, &near, 0.0).last_seen = 5.0;
            let neighbor = s.audio_profiles[0].clone();
            let kept = |s: &Settings| {
                assert_eq!(s.audio_profiles[0], neighbor, "{}", near.id);
                s.audio_profiles[1..]
                    .iter()
                    .map(|p| (p.id.clone(), p.asked))
                    .collect::<Vec<_>>()
            };
            // Its report came late.
            let mut late = s.clone();
            check(&silent).settle(&mut late, &measured(Verdict::Fine, 0.0), ran(&says), false);
            assert_eq!(
                kept(&late),
                [
                    (says.id.clone(), Some(Asked::Fine)),
                    (silent.id.clone(), Some(Asked::Fine))
                ]
            );
            // It never came, or nobody waited for it.
            let mut never = s.clone();
            let end = check(&silent).settle(
                &mut never,
                &measured(Verdict::Off, 0.1),
                Ran::default(),
                false,
            );
            assert_eq!(end, End::Set(0.1));
            assert_eq!(kept(&never), [(silent.id.clone(), Some(Asked::Set))]);
            let mut skipped = s.clone();
            check(&silent).skip(&mut skipped);
            assert_eq!(kept(&skipped), [(silent.id.clone(), Some(Asked::Skipped))]);
        }
        // One a step away with an offset of its own, on which a play on the
        // unreported id was too.
        let mut s = on();
        let mut c = check(&silent);
        Settings::set_profile_offset(&mut s.audio_profiles, &web(10, 10), -0.02);
        c.settle(&mut s, &measured(Verdict::Fine, 0.0), ran(&says), false);
        assert_eq!(s.audio_offset_for(Some(&silent)), -0.02);
    }

    /// The web's wait is over once the output's delay is said, or where
    /// the browser never says one; a delay still at 0 as one wait ends is
    /// not waited for again, and no other context is taken to be the same.
    #[test]
    fn a_wait_for_a_delay_ends_with_it() {
        let says = |delay| {
            Some(Heard {
                running: true,
                delay,
            })
        };
        let mut wait = Wait::default();
        assert!(!wait.over(says(Some(0.0))));
        assert!(wait.over(says(Some(0.03))));
        assert!(wait.over(says(None)), "a browser that has none to say");
        wait.ended(says(Some(0.0)));
        assert!(wait.over(says(Some(0.0))), "waited for already");
        wait.ended(says(Some(0.03)));
        assert!(!wait.over(says(Some(0.0))), "it does say one");
    }

    /// Nothing is waited for without a context, and one that does not run
    /// is waited for once: not again while it does not, but for its delay
    /// once it does.
    #[test]
    fn a_wait_for_a_context_that_does_not_run_is_not_made_twice() {
        let context = |running, delay| Some(Heard { running, delay });
        let mut wait = Wait::default();
        assert!(wait.over(None), "none could be made");
        for delay in [None, Some(0.0)] {
            wait = Wait::default();
            assert!(!wait.over(context(false, delay)), "it may be starting");
            wait.ended(context(false, delay));
            assert!(wait.over(context(false, delay)), "it did not");
            assert!(!wait.over(context(true, Some(0.0))), "it runs now");
            assert!(wait.over(context(true, Some(0.03))));
        }
        // Resumed after a wait that ran out as it ran: it is starting.
        wait.ended(context(true, Some(0.0)));
        assert!(!wait.over(context(false, Some(0.0))));
    }

    /// A context that ran only after its wait is waited for once more,
    /// however often it is late, and another one anew; one that did run in
    /// its wait has nothing to make up for.
    #[test]
    fn a_context_late_at_every_resume_is_waited_for_twice() {
        let context = |running, delay| Some(Heard { running, delay });
        let late = context(false, Some(0.0));
        let mut wait = Wait::default();
        for again in [true, false, false] {
            wait.ended(late);
            assert!(wait.over(late), "it may never run");
            // It runs as its page goes, which may be said twice.
            wait.ran_after_all();
            assert_eq!(!wait.over(late), again);
            wait.ran_after_all();
            assert_eq!(!wait.over(late), again);
        }
        assert!(!Wait::default().over(late), "another context");
        // It ran in time and said its delay: over as soon as it does again.
        let says = context(true, Some(0.03));
        let mut wait = Wait::default();
        wait.ended(says);
        wait.ran_after_all();
        assert!(wait.over(says));
        wait.ended(late);
        wait.ran_after_all();
        assert!(!wait.over(late), "late for the first time");
        // It ran and never said one: not for want of running.
        let silent = context(true, Some(0.0));
        let mut wait = Wait::default();
        wait.ended(silent);
        wait.ran_after_all();
        assert!(wait.over(silent));
    }

    #[test]
    fn one_retry_after_an_uneven_run_and_none_kept_of_a_changed_output() {
        let headset = desktop("Headset", 205);
        let mut s = on();
        let mut c = check(&headset);
        let uneven = measured(Verdict::Uneven, 0.0);
        assert_eq!(
            c.settle(&mut s, &uneven, Ran::default(), false),
            End::Uneven { again: true }
        );
        assert_eq!(
            c.settle(&mut s, &uneven, Ran::default(), false),
            End::Uneven { again: false }
        );
        // Tried again with a result: that is what is kept.
        let mut s = on();
        let mut c = check(&headset);
        c.settle(&mut s, &uneven, Ran::default(), false);
        assert_eq!(
            c.settle(&mut s, &measured(Verdict::Off, 0.1), Ran::default(), false),
            End::Set(0.1)
        );
        assert_eq!(s.audio_profiles[0].asked, Some(Asked::Set));

        let mut s = on();
        let end =
            check(&headset).settle(&mut s, &measured(Verdict::Off, 0.1), Ran::default(), true);
        assert_eq!((end, s), (End::DeviceChanged, on()));
        // Skipped: kept, and nothing set.
        let mut s = on();
        check(&headset).skip(&mut s);
        let p = &s.audio_profiles[0];
        assert_eq!((p.offset, p.asked), (0.0, Some(Asked::Skipped)));
    }
}
