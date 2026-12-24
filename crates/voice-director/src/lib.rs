//! The announcer's director (plan `announcer-revamp`, part 2,
//! sections 2.2, 2.3, 2.8 and 2.9), as a pure state machine: rules, a
//! pack's lines and timed moments in; commands (start this take at t, fade
//! that sound from t) and a trace (every moment's fate and why, with the
//! state it was decided in) out. No clock, no audio, no I/O, no logging.
//!
//! PROVISIONAL. The game's announcer runs it (round S2a: a play, a battle
//! stage, the results and song select, `ddi_session::announcer`), one
//! moment at a time through [`Director`]; the study page
//! (which the maintainers keep) runs this crate compiled to wasm
//! over a whole scenario ([`run`], the same [`Director`]), so that what it
//! shows is what the game decides, never a second copy of the rules.
//!
//! Every number and every open choice of the draft that changes what the
//! director does is data in [`Rules`], each defaulting to the draft's
//! recommendation ([`Rules::default`]), or to the maintainer's decision
//! where he made one: the play's end and its results (D1 to D4,
//! 2026-12-14; O17, O18, O19 and O21, 2026-12-15) and the draft's open
//! choices O1 to O16 (2026-12-15). Its numbers are still the draft's,
//! to be tuned by ear.
//!
//! The comeback's rule over the life gauge ([`comebacks`], O12) is here
//! too, as a pure function, and as a play goes for whoever raises the
//! moment ([`Watch`], round S3a); so is when a
//! play's remarks may begin ([`opens`], round S2d). So is the announcer
//! log's form ([`log`]), what a kept play's director saw and said. So is
//! the hidden evaluation against fixed bands ([`evaluate`], [`Form`],
//! round S4a), and against an expectation by part ([`Against`], round
//! E4; read in the game only behind the experimental remarks,
//! `announcer.remarks`, off by default).

mod comeback;
mod evaluation;
pub mod log;
mod plays;
mod rules;
mod run;
mod spacing;
pub mod when;
mod words;

pub use comeback::{Comebacks, Gauge, Watch, comebacks};
pub use evaluation::{
    Against, BY_PART, Bands, ByPart, EVALUATION, Evaluation, Expectation, ExpectedAt, Form, HYBRID,
    Judged, MOST_EXPECTED, PartExpected, Point as EvaluationPoint, Stretches,
    Watch as EvaluationWatch, evaluate, evaluate_against,
};
pub use plays::{Branch, Edge, Phase, PlayType, plays};
pub use rules::{
    Action, AfterSkip, ByClass, Choices, Class, Comeback, Cut, Danger, EndLine, Group, Kind, Level,
    Origin, PackClass, PackSense, PlaceRule, Retort, Rules, Sense, Shape, Spacing, Start, Tag,
    draft_fallbacks,
};
pub use run::{Director, Has, Lines, PackLines, TakeInfo, run};
pub use spacing::opens;
pub use when::{Facts, When};
pub use words::{About, Names, sentences};

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The rules' name, for the record (provisional).
pub const RULES: &str = "voice-director-v0";

/// The shortest fade the director asks for, seconds, whatever the rules
/// say: never a stop without a fade.
pub const MIN_FADE: f64 = 0.005;

/// An Urgent take voiced longer than this, seconds, holds the voice that
/// long, as nothing but a more urgent line cuts it: the studio warns of
/// it (plan `announcer-revamp`, sections 2.3 and 2.12; the draft's
/// proposal, built in round S7b).
pub const LONG_URGENT: f64 = 1.5;

/// Where a voice speaks: each has its own director.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    /// A play of one's own.
    Play,
    /// A battle stage.
    Stage,
    /// The results.
    Results,
    /// Song select.
    Select,
    /// A kept play's replay.
    Replay,
    /// A stage watched (a spectator's, or a player out of it).
    Watched,
    /// Calibration's test.
    Calibration,
    /// The chart editor's playtest.
    Playtest,
}

impl Place {
    pub const ALL: [Place; 8] = [
        Place::Play,
        Place::Stage,
        Place::Results,
        Place::Select,
        Place::Replay,
        Place::Watched,
        Place::Calibration,
        Place::Playtest,
    ];

    /// Its name in a sentence.
    pub fn name(self) -> &'static str {
        match self {
            Place::Play => "a play",
            Place::Stage => "a battle stage",
            Place::Results => "the results",
            Place::Select => "song select",
            Place::Replay => "a replay",
            Place::Watched => "a watched stage",
            Place::Calibration => "calibration",
            Place::Playtest => "a playtest",
        }
    }
}

/// A pack as the director needs it: which lines it has, their takes'
/// lengths, and the fallbacks of every line, present or not.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Pack {
    pub name: String,
    pub lines: Vec<PackLine>,
    /// A line's id to the lines said in its place, in order, where the
    /// pack lacks it (the line itself not listed).
    #[serde(default)]
    pub fallbacks: BTreeMap<String, Vec<String>>,
}

/// One line a pack has.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackLine {
    /// The line's id: its folder's name (`gameplay combo stopped`).
    pub id: String,
    pub takes: Vec<Take>,
    /// A class the pack gives the line, taken as the rules allow it
    /// (O16, decided 2026-12-15: lower or raise; never the opening class).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<Class>,
    /// A sense the pack gives every take of the line, where a take does
    /// not give its own (O3, decided 2026-12-15: any sense).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sense: Option<Sense>,
}

/// One sound of a line.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Take {
    /// The sound's path in the pack, where there is a sound.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    /// Its whole length, seconds.
    pub length: f64,
    /// Its voiced length (the length less its tail), seconds.
    pub voiced: f64,
    /// A sense the pack gives this take, whatever its line's (O3, decided
    /// 2026-12-15: any; the draft had only neutral, on a praise line).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sense: Option<Sense>,
    /// Its conditions (round S7a, plan section 2.10): said only for a
    /// moment that meets them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<When>,
}

/// A moment worth telling, at a time on the voice's clock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Moment {
    pub at: f64,
    /// A [`Kind`]'s id.
    pub kind: String,
    /// The line to say, where the kind's own is not it (a milestone's
    /// count, a results grade).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// The judgment a mistake's moments are about: one mistake, one line.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<u32>,
    /// The latest time it may start, where the moment knows one (an
    /// attack's first shock coming into view); else its kind's worth. For
    /// a kind tagged [`Tag::Ahead`], the time its voice must have ended
    /// by (a trouble spot's first note).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<f64>,
    /// What raised it, for the study (a happening's index).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<usize>,
    /// Where it is raised, where the voice has gone on from the run's
    /// place (a play's results opening while its end line is still
    /// being said): the director's place from this moment on, the line
    /// speaking going on as it was (round AV4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    /// What the game knows of the play as it is raised, for a pack's
    /// `when` (round S7a): which of a line's takes may be said for it.
    #[serde(default, skip_serializing_if = "Facts::is_empty")]
    pub facts: Facts,
}

/// The subject of a line expected ahead ([`Tag::Expected`]) that is the
/// next milestone.
pub const EXPECTED_MILESTONE: u32 = 0;
/// The subject of a line expected ahead that is the play's end line.
pub const EXPECTED_END: u32 = 1;
/// The subject of a line expected ahead that is a trouble spot's warning
/// (round FD, proposed): its start, the voice's aim less its take.
pub const EXPECTED_SPOT: u32 = 2;

impl Moment {
    /// A marker of the spacing (round S2d) raised at `at`: `kind`
    /// (`expected`, `remarks_open`, `danger_open`, `remarks_wait`) with
    /// its time `until` (none: no longer expected), the `line` expected
    /// and its `subject` ([`EXPECTED_MILESTONE`], [`EXPECTED_END`]).
    pub fn marker(
        kind: &str,
        at: f64,
        until: Option<f64>,
        line: Option<String>,
        subject: Option<u32>,
    ) -> Moment {
        Moment {
            at,
            kind: kind.into(),
            line,
            subject,
            until,
            source: None,
            place: None,
            facts: Facts::default(),
        }
    }
}

/// What the director asks of the voice.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum Command {
    /// Start take `take` of `line` at `at`; `sound` names it for a fade.
    Start {
        sound: usize,
        entry: usize,
        at: f64,
        line: String,
        take: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        file: Option<String>,
        voiced_end: f64,
        sound_end: f64,
    },
    /// Fade sound `sound` out from `at` over `seconds` along `shape`,
    /// then stop it. Every stop is one: the director asks for no stop
    /// without a fade ([`MIN_FADE`]).
    Fade {
        sound: usize,
        entry: usize,
        at: f64,
        seconds: f64,
        shape: Shape,
    },
}

/// A run's result.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub rules: String,
    /// The place it started in (a moment may move it on: [`Moment::place`]).
    pub place: Place,
    pub commands: Vec<Command>,
    pub trace: Vec<Entry>,
    /// The director's state after each instant something changed.
    pub states: Vec<State>,
}

/// One moment's record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    pub id: usize,
    pub at: f64,
    pub kind: String,
    /// Its index among the moments given; none for one the director
    /// raised (the retort).
    pub moment: Option<usize>,
    pub source: Option<usize>,
    pub class: Option<Class>,
    pub sense: Option<Sense>,
    /// The line it resolved to in the pack, after fallbacks.
    pub line: Option<String>,
    pub until: Option<f64>,
    pub subject: Option<u32>,
    /// Where it was decided, where that is not the run's place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub place: Option<Place>,
    pub steps: Vec<Step>,
    pub fate: Fate,
    /// The trace's own words for what was decided and why.
    pub words: Vec<String>,
    /// The director's state when it was decided.
    pub state: State,
}

impl Entry {
    /// Dropped for want of a sound: the pack has none of its line, or
    /// none decoded yet.
    pub fn unsounded(&self) -> bool {
        self.steps.iter().any(|s| {
            matches!(
                s,
                Step::Dropped {
                    reason: Reason::NoLine { .. } | Reason::NotDecoded { .. },
                    ..
                }
            )
        })
    }
}

/// What happened to a moment, in order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    /// The director raised it, answering entry `answering` (the retort).
    Raised {
        answering: usize,
    },
    /// The pack's class taken in place of the moment's (O16).
    Lowered {
        from: Class,
        to: Class,
    },
    /// The pack's class, higher than the moment's, taken in its place
    /// (O16, decided 2026-12-15: a pack may raise it too).
    ClassRaised {
        from: Class,
        to: Class,
    },
    /// The take said has a sense of the pack's in place of the moment's
    /// (O3, decided 2026-12-15: any sense): `take` its own, else its
    /// line's.
    SenseSet {
        from: Sense,
        to: Sense,
        take: bool,
    },
    /// Its line was not in the pack; said with a fallback.
    FellBack {
        wanted: String,
        said: String,
    },
    /// Queued behind entry `behind`.
    Waited {
        at: f64,
        behind: usize,
        until: Option<f64>,
    },
    /// A remark held back from `at` by the rules' spacing (round S2d,
    /// [`crate::Spacing`]): `why`, looked at again at `until` (or at
    /// once where what holds it changes).
    Held {
        at: f64,
        why: Hold,
        until: f64,
    },
    Said {
        at: f64,
        take: usize,
        voiced_end: f64,
        sound_end: f64,
        sound: usize,
    },
    /// Cut by entry `by`, under `rule`: faded out from `at` over
    /// `fade`, the next line starting at `next`.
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
    /// Known to the director, never said itself (a mistake's marker).
    Noted {
        at: f64,
    },
    /// A retort decided at `at` that lets the praise it answers be heard
    /// first (round S3c, [`crate::Retort::heard`]): it cuts in at
    /// `until`.
    Heard {
        at: f64,
        until: f64,
    },
    /// A warning ahead of a time ([`crate::Tag::Ahead`]) raised by the
    /// game for its voice, said at once, to end at `end`: `before` seconds
    /// before the time it must have ended by, where the beats the game
    /// counts there take `beats` seconds (round S9B: a trouble spot's
    /// warning, aimed four beats before the spot within one to two
    /// seconds). Noted by the game ([`crate::Director::aimed`]).
    Aimed {
        end: f64,
        before: f64,
        beats: f64,
    },
}

/// What holds a remark back (round S2d, [`crate::Spacing`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum Hold {
    /// The play's start: not before `from`, when enough notes have come
    /// ([`crate::Spacing::start`]).
    Start { from: f64 },
    /// The last line said (entry `by`), its voice ending at `end`
    /// ([`crate::Spacing::after_line`]).
    AfterLine { by: usize, end: f64 },
    /// The last remark (entry `by`), started at `at`; `changed`: of
    /// another state ([`crate::Spacing::between`],
    /// [`crate::Spacing::between_changed`]).
    Between { by: usize, at: f64, changed: bool },
    /// A line expected at `at` ([`crate::Tag::Expected`]): its voice and
    /// [`crate::Spacing::ahead`] would reach it.
    Ahead { line: String, at: f64 },
    /// The evaluation's remark, while its last ended bar's band has not
    /// agreed with its form since `since` ([`crate::Tag::Unsettled`],
    /// round S4b): until they agree again ([`UNSETTLED`]).
    Unsettled { since: f64 },
    /// A stretch the remarks keep quiet over until `until` ([`crate::Tag::Quiet`],
    /// round FD, proposed: a trouble spot from its warning to its end).
    Quiet { until: f64 },
}

/// The time a remark held by [`Hold::Unsettled`] is looked at again: none
/// of its own (it is looked at again when the evaluation agrees with
/// itself, a marker), a finite number so that traces stay plain numbers.
pub const UNSETTLED: f64 = f64::MAX;

/// Which rule made a cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CutRule {
    /// The table's cell for the two classes.
    Table,
    /// A strictly higher order in a class where that cuts.
    HigherOrder,
    /// O13: a battle line over a milestone.
    BattleOverMilestone,
    /// Section 2.8: song select's comment over the intro.
    CommentOverIntro,
    /// The retort over the praise it answers (O4).
    Retort,
    /// A play's quit or restart: everything ends.
    Stop,
    /// A press skipped the results' reveal (D3).
    Skip,
    /// Settings opened over the results (D4).
    Covered,
    /// A results line over the play's end line, past O17's bound.
    EndLine,
    /// Where a kept play's line was cut, said again by its replay as it
    /// was (its announcer log, plan `announcer-revamp`, section 2.22).
    Replayed,
}

/// Why a moment was not said.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "why", rename_all = "snake_case")]
pub enum Reason {
    /// No kind of that id in the rules.
    UnknownKind,
    /// Its kind is not said in this place, or the rules leave it out here.
    NotHere,
    /// Neither its line nor any fallback is in the pack.
    NoLine { tried: Vec<String> },
    /// Its family cools down until then.
    Cooldown { family: String, until: f64 },
    /// The table drops it while entry `by` of that class speaks.
    Outranked { by: usize, class: Class },
    /// It could not start before its window closed.
    WindowPassed {
        until: f64,
        free_at: f64,
        behind: usize,
    },
    /// The same mistake was told by entry `by`.
    ToldBy { by: usize },
    /// The play was quit or restarted (entry `by`) while it waited.
    Stopped { by: usize },
    /// A press skipped the reveal (entry `by`) while it waited, or it was
    /// raised by the landing after it and O18 leaves it out.
    Skipped { by: usize },
    /// Settings opened over the results (entry `by`): nothing more there.
    Silenced { by: usize },
    /// O17: the play's end line (entry `by`) had more than the bound left
    /// to say (`left`, seconds), so this results line was dropped.
    BehindEndLine { by: usize, left: f64 },
    /// O17: a results line (entry `by`) cut the play's end line, and this
    /// end line, waiting behind it, went with it.
    EndLineCut { by: usize },
    /// O19: the landing's results lines were already as many as the most.
    ResultsFull { most: u32 },
    /// Its voice (`voiced`, seconds) could not end by `by`, where a kind
    /// tagged [`Tag::Ahead`] must have ended (O7: the warning before a
    /// trouble spot ends before the spot).
    NoTime { by: f64, voiced: f64 },
    /// Its line (or a fallback) is the pack's but its sound was not
    /// decoded yet (the game's: a shell decodes a pack's sounds as a play
    /// opens).
    NotDecoded { tried: Vec<String> },
    /// No room before the first note (the game's opening, placed as
    /// today: ready from `start`, here we go ending
    /// `ddi_library::announcer::GO_BEFORE` before the first note): it
    /// would have to end by `by`.
    NoRoom { start: f64, by: f64 },
    /// In a stage, a battle line due at `due` ([`Tag::Due`]) while it
    /// would speak.
    DueOver { due: f64 },
    /// Its latest start (a deadline the game gave it: an attack against
    /// the player before its first shock comes into view) already past
    /// as it was raised: never said late.
    Late { until: f64 },
    /// In a stage, the outcome for the player said by entry `by` (a line
    /// tagged [`Tag::Settles`], or the play's own outcome where that was
    /// told with this very line), or (`None`) to be said by the stage's
    /// results (the game knows which lines its pack has for them).
    OutcomeTold { by: Option<usize> },
    /// A remark held back by the spacing ([`Step::Held`]) gave its place
    /// to a newer one, entry `by` (the state of then).
    Replaced { by: usize },
    /// A remark held back by the spacing when the play ended (its end
    /// line, entry `by`), or the voice went on elsewhere.
    HeldAtEnd { by: usize },
    /// A retort waiting for its praise to be heard (round S3c): entry
    /// `by` (an urgent line, an outcome) took the praise first.
    PraiseTaken { by: usize },
    /// A remark said once a stretch of the evaluation's form
    /// ([`crate::Tag::OnceAStretch`], round S9: Rough's) was said in this
    /// stretch already, by entry `by`.
    SaidThisStretch { by: usize },
    /// Its kind is one `level` leaves out ([`crate::Rules::leaves_out`],
    /// plan `announcer-revamp`, section 2.24).
    LeftOut { level: Level },
}

/// A moment's end, in one word.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fate {
    Said,
    WaitedThenSaid,
    SaidThenCut,
    Dropped,
    Told,
    Noted,
}

impl Fate {
    /// Said, at once or after waiting, cut or not.
    pub fn said(self) -> bool {
        matches!(self, Fate::Said | Fate::WaitedThenSaid | Fate::SaidThenCut)
    }
}

/// The director's state at an instant.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct State {
    pub at: f64,
    /// The line said last, until its sound ends (in its tail after its
    /// voiced end).
    pub speaking: Option<Speaking>,
    pub waiting: Vec<Waiting>,
    /// The families cooling down, each until when.
    pub cooldowns: Vec<Cooldown>,
    pub retort: RetortState,
    /// Sounds fading out (cut or stopped), each until when.
    pub fading: Vec<Fading>,
    /// A remark held back by the spacing (round S2d), until when.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held: Option<Waiting>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Fading {
    pub entry: usize,
    pub line: String,
    pub from: f64,
    pub until: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Speaking {
    pub entry: usize,
    pub kind: String,
    pub line: String,
    pub class: Class,
    pub sense: Sense,
    pub start: f64,
    pub voiced_end: f64,
    pub sound_end: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Waiting {
    pub entry: usize,
    pub kind: String,
    pub class: Class,
    pub until: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cooldown {
    pub family: String,
    pub until: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct RetortState {
    pub used: u32,
    pub limit: u32,
    pub last: Option<f64>,
}

#[cfg(test)]
mod tests;
