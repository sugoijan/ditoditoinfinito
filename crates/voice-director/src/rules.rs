//! The rules as data, with the draft's recommended values as defaults
//! (plan `announcer-revamp`, sections 2.3 and 2.9). The maintainer
//! studies these with the study page. Decided so far: how the play's end
//! and its results keep apart (D1 to D4, 2026-12-14), the results' lines
//! under DDI (O17, O18, O19 and O21, 2026-12-15; O20 fell away with
//! them), the draft's open choices O1 to O16 (2026-12-15), and the
//! results' follow-ups of 2026-12-16 (the lamp's line alone, Absolute
//! Dito's end, the lamp lines' folders and fallbacks, the landing's
//! order, a battle stage's end). Every number is still provisional: the
//! draft's, to be tuned by ear.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A moment's class, from least to most urgent (the derived order is
/// that rank). Opening lines stand outside the draft's four: placed by a
/// play's start and never cut by default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    Remark,
    Event,
    Outcome,
    Urgent,
    Opening,
}

impl Class {
    pub const ALL: [Class; 5] = [
        Class::Opening,
        Class::Urgent,
        Class::Outcome,
        Class::Event,
        Class::Remark,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Class::Remark => "Remark",
            Class::Event => "Event",
            Class::Outcome => "Outcome",
            Class::Urgent => "Urgent",
            Class::Opening => "Opening",
        }
    }

    /// Its word, as serialized: the announcer log's, a pack script's
    /// and the studio's (`remark`).
    pub fn word(self) -> &'static str {
        match self {
            Class::Remark => "remark",
            Class::Event => "event",
            Class::Outcome => "outcome",
            Class::Urgent => "urgent",
            Class::Opening => "opening",
        }
    }
}

/// Praise, bad news or neutral (section 2.9).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sense {
    Praise,
    BadNews,
    Neutral,
}

impl Sense {
    pub const ALL: [Sense; 3] = [Sense::Praise, Sense::BadNews, Sense::Neutral];

    /// Its word, as serialized: the announcer log's, a pack script's and
    /// the studio's (`bad_news`).
    pub fn word(self) -> &'static str {
        match self {
            Sense::Praise => "praise",
            Sense::BadNews => "bad_news",
            Sense::Neutral => "neutral",
        }
    }

    /// In a sentence: the traces' words and the study's (`bad news`).
    pub fn name(self) -> &'static str {
        match self {
            Sense::Praise => "praise",
            Sense::BadNews => "bad news",
            Sense::Neutral => "neutral",
        }
    }
}

/// What a new moment does to the line being said.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// The line speaking fades out; the new one starts at once.
    Cut,
    /// The new one waits for the line's voiced end, within its window.
    Wait,
    /// The new one is not said.
    Drop,
}

/// A fade's curve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// The gain falls in a straight line.
    Linear,
    /// The gain follows a quarter cosine (equal power): it holds a little
    /// longer, then falls.
    EqualPower,
    /// The gain falls fast, then slowly (exponential in decibels).
    Exponential,
}

/// How a line is ended for another, or for a stop.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    /// The fade, seconds (never under [`crate::MIN_FADE`]).
    pub fade: f64,
    pub shape: Shape,
    /// When the next line starts, seconds after the fade's start: 0 over
    /// the fade, the fade's length at its end, more a gap.
    pub next_after: f64,
}

/// What a place tells.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlaceRule {
    pub place: crate::Place,
    /// The groups of moments told there.
    pub groups: Vec<Group>,
    /// Kinds with these tags are left out there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub without: Vec<Tag>,
}

/// Where a kind of moment is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Group {
    /// A play's own (also told in a stage, which is a play).
    Play,
    /// A battle stage's alone.
    Battle,
    Results,
    Select,
    /// A battle stage's results (decided 2026-12-16): its grade's line,
    /// the player's place in the stage, the change in the standings, the
    /// place in the match. Told in the stage's place, which stands for
    /// its results (the core has no place of their own for them); the
    /// results' rules (D2, D3, O17 to O19) apply to them as to the
    /// results' own.
    StageResults,
}

impl Group {
    /// Said on results: a play's, or a battle stage's.
    pub fn at_results(self) -> bool {
        matches!(self, Group::Results | Group::StageResults)
    }
}

/// Whether a kind is a moment of today's announcer or of the draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Today,
    Draft,
}

/// What a kind is, for the rules that single some out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tag {
    /// About a mistake: may draw the retort, told once.
    Mistake,
    /// A combo milestone (O13).
    Milestone,
    /// The hidden evaluation's remark (O15).
    Evaluation,
    /// Song select's intro.
    Intro,
    /// Song select's comment on a chart started.
    Comment,
    /// The retort (C6), raised by the director itself.
    Retort,
    /// A play's quit or restart: ends the line speaking (with a fade) and
    /// everything waiting.
    Stop,
    /// Needs the player's earlier plays (first clear, new record): left
    /// out where there are none to read (a replay, a playtest).
    Prior,
    /// A play's end line (cleared, failed, the full combo's, and under
    /// DDI the lamp's, or a battle stage's mark): the results' lines
    /// never speak over it (D2, decided 2026-12-14; how,
    /// [`Choices::end_line`]).
    End,
    /// A press that lands the results' grade at once (D3, decided
    /// 2026-12-14): the line being said fades, everything waiting is
    /// dropped, and what the landing raises then is as
    /// [`Choices::after_skip`] says.
    Skip,
    /// Settings opened over the results (D4, decided 2026-12-14): the
    /// line being said fades, everything waiting is dropped, and nothing
    /// more is said there.
    Silence,
    /// The results' cheer: not counted by [`Choices::results_at_most`].
    Cheer,
    /// The comeback (O12, decided 2026-12-15): left out of a battle stage
    /// for now.
    Comeback,
    /// Said only where its voice ends before a time the moment gives
    /// ([`crate::Moment::until`]: a trouble spot's first note, for the
    /// warning before it, O7): the latest start is that time less the
    /// voiced length of the take it would be said with.
    Ahead,
    /// A lamp's line: what the play's judgments came to (DDI's
    /// `ddi::Lamp`: Break Flag, Full Combo...). Decided on 2026-12-15:
    /// said at the play's end in place of today's full combo line
    /// ([`ResultsShape::LampAtEnd`]), and on 2026-12-16 alone, cleared
    /// only its last fallback; round AV6's proposal said it on the
    /// results as the grade lands, before the grade's line.
    Lamp,
    /// Says how a battle stage ended for the player (out of it, won, not
    /// won, drawn; the match's): once such a line has started in a stage,
    /// the play's own outcome ([`Tag::PlayOutcome`]) is not said after it
    /// (today's `battle-voice-v2`, kept by round S2a).
    Settles,
    /// The play's own outcome (cleared, failed): not said in a stage once
    /// a line tagged [`Tag::Settles`] has started there.
    PlayOutcome,
    /// A battle line known to be due at a time ahead (a step decided
    /// before its boundary; the moment's [`crate::Moment::until`]): noted,
    /// never said itself; until then a stage's play lines (a milestone, a
    /// broken combo, the play's end lines) that would still speak at it
    /// are dropped (today's `battle-voice-v1`, kept by round S2a).
    Due,
    /// A remark (round S2d): the periodic comments today, the evaluation
    /// later (step 4), never a milestone. Spaced by [`Rules::spacing`]:
    /// held, not dropped, until the rules let it start.
    Spaced,
    /// About failing (`comment danger`, round S2d): spaced by
    /// [`Spacing::danger`]'s own numbers, never held back for a remark of
    /// another state or for a line expected ahead.
    Failing,
    /// A line expected ahead (round S2d): a marker, never said, the
    /// moment's [`crate::Moment::until`] the time it is expected (the
    /// next milestone the pack has a sound for, if the combo holds; the
    /// play's end line), its line the moment's; one for each
    /// [`crate::Moment::subject`], a newer in its place, one without a
    /// time taking it away. A remark is not started where its voice and
    /// [`Spacing::ahead`] would reach it.
    Expected,
    /// When remarks may begin (round S2d): a marker, never said, the
    /// moment's [`crate::Moment::until`] the time [`Spacing::start`]'s
    /// notes have come by ([`crate::opens`]); with [`Tag::Failing`], the
    /// time [`Spacing::danger`]'s have, for the remarks about failing.
    Opens,
    /// The evaluation does not agree with itself (round S4b, 2.14 item
    /// 30, decided 2026-12-18 "for now"): a marker, never said, the
    /// moment's [`crate::Moment::until`] the time its last ended bar's
    /// band stopped agreeing with its form (none: they agree again). While
    /// it holds, the evaluation's remarks ([`Tag::Evaluation`]) wait
    /// ([`crate::Hold::Unsettled`]).
    Unsettled,
    /// A stretch the remarks keep quiet over (round FD, **proposed**: a
    /// trouble spot from its warning to its end): a marker, never said,
    /// the moment's [`crate::Moment::until`] the stretch's end (none: no
    /// longer). Until then and the spacing's `late` after it no remark
    /// starts ([`crate::Hold::Quiet`]); those about failing
    /// ([`Tag::Failing`]) are not held.
    Quiet,
    /// A remark of the evaluation's form (round S4b; `remark_rough` to
    /// `remark_on_fire`): one the pack has no line for still takes the
    /// place of a remark held back (the state of then has nothing to say:
    /// Rough in a pack without its line), and is not said.
    Form,
    /// Said at most once in a stretch of the evaluation's form (round S9,
    /// 2.14 item 28, decided by the maintainer 2026-12-18: Rough's remark,
    /// "a long bad passage gets one word of encouragement and then
    /// quiet"): the moment's [`crate::Moment::subject`] numbers its
    /// stretch ([`crate::Stretches`]). Once a moment of the kind has been
    /// said (started, cut or not), another of the same stretch is dropped
    /// ([`crate::Reason::SaidThisStretch`]) and takes the place of a
    /// remark held, as one with no line does ([`Tag::Form`]). One raised
    /// and not said (held, then replaced or dropped at the end; behind
    /// another line) leaves its stretch as it was. A moment with no
    /// subject (a log kept before the rule) is not held to it.
    OnceAStretch,
    /// Praise for something done (round S9B, the maintainer's of
    /// 2026-12-19: a trouble spot gone through clean): a mistake after it
    /// does not take it back, so the retort never answers it, while it is
    /// said or after, whatever sense the pack gives the line or its take;
    /// the mistake is told as with no praise before it.
    Done,
}

/// How far apart the remarks are (round S2d, the maintainer's of
/// 2026-12-16: "space out the lines a little better, both statically
/// and dynamically"). Every number PROPOSED, to be tuned by ear; the
/// study shows and changes them. Only kinds tagged [`Tag::Spaced`] are
/// spaced: milestones, events, urgent lines and battle lines keep their
/// own rules. A remark these hold back is held, not dropped: looked at
/// again when its time comes, or at once where what holds it changes
/// (a newer remark takes its place: the state of then).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spacing {
    /// No remark before this much running time of notes since the first
    /// judged note, and this many notes judged or more running time.
    pub start: Start,
    /// No remark until this long after the voiced end of the last line
    /// said, of any kind (a line cut: its cut's end).
    pub after_line: f64,
    /// Seconds from a remark's start to the next's, of the same state.
    pub between: f64,
    /// Seconds from a remark's start to the next's where the state
    /// changed (another kind: hot, good, danger).
    pub between_changed: f64,
    /// A remark is not started where its take's voiced end and this much
    /// more reaches a line expected ([`Tag::Expected`]).
    pub ahead: f64,
    /// How long after its time a line expected may still come (the frame
    /// that raises it) before a remark held for it stops waiting for it.
    pub late: f64,
    /// A remark about failing ([`Tag::Failing`]): its own start and its
    /// own space after any line; neither a remark of another state nor a
    /// line expected holds it back.
    pub danger: Danger,
}

/// When remarks may begin: once `seconds` of running time since the
/// first judged note have come, and either `notes` notes have been judged
/// or `or_seconds` of running time have come (a sparse chart's escape:
/// the coordinator's of 2026-12-16, round S2d). Running time: a gap
/// between two notes longer than the comeback's `break_after` does not
/// count, as for the comeback.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Start {
    pub seconds: f64,
    pub notes: u32,
    pub or_seconds: f64,
}

/// [`Spacing::danger`]'s numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Danger {
    pub start: Start,
    pub after_line: f64,
}

impl Default for Spacing {
    fn default() -> Spacing {
        Spacing {
            start: Start {
                seconds: 15.0,
                notes: 40,
                or_seconds: 20.0,
            },
            after_line: 5.0,
            between: 20.0,
            between_changed: 10.0,
            ahead: 3.0,
            late: 0.5,
            danger: Danger {
                start: Start {
                    seconds: 5.0,
                    notes: 10,
                    or_seconds: 8.0,
                },
                after_line: 2.0,
            },
        }
    }
}

/// D2's part that was open (O17): how a results line raised while the
/// play's end line is still being said keeps from speaking over it.
/// Decided on 2026-12-15: [`EndLine::Cut`] past a bound of 3 s.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndLine {
    /// It waits for the end line's voice to end, however long.
    Queue,
    /// It waits where the end line has at most the bound left to say;
    /// past it, it cuts the end line (and drops the end line waiting
    /// behind it).
    Cut,
    /// It waits where the end line has at most the bound left; past it,
    /// it is dropped.
    Drop,
}

/// D3's part that was open (O18): what the landing raises after a press
/// that skipped the reveal. Decided on 2026-12-15: [`AfterSkip::First`],
/// the grade's line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterSkip {
    /// Every line, as at a landing by itself.
    All,
    /// The first the pack has, in the results' order; the rest dropped.
    First,
    /// Nothing.
    Nothing,
}

/// O21: where the lamp's line is said and the order of the results'
/// lines a landing raises, under DDI. Read by whoever raises them (the
/// game's caller; in the study, its scenarios' plays with their facts),
/// not by the director. Decided on 2026-12-15: [`ResultsShape::LampAtEnd`];
/// the earlier proposals stay selectable for comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResultsShape {
    /// The maintainer's decision of 2026-12-15: the lamp's line at the
    /// play's end, in place of today's full combo line, alone (2026-12-16:
    /// cleared only where the pack has no line for the lamp, as its last
    /// fallback; Absolute Dito as [`Choices::absolute_end`] says); as the
    /// grade lands, the grade's line (Absolute Dito's own), then first
    /// clear or new record, then near the next letter where it applies
    /// (2026-12-16: no longer at most one of the three), then the cheer.
    /// No lamp line on the results.
    LampAtEnd,
    /// An earlier proposal (round AV5): the grade's line by our own
    /// letters first, then at most one of first clear, new record or near
    /// the next letter, then the cheer; the full combo left to the play's
    /// end line.
    GradeFirst,
    /// An earlier proposal (the maintainer's of 2026-12-14, round AV6):
    /// the lamp's line on the results, then the grade's (Absolute Dito,
    /// both the top lamp and the top grade, one line), then at most one
    /// of first clear, new record or near the next letter, then the
    /// cheer.
    LampThenGrade,
}

/// O20 (round AV6): the play's end line against the results' lamp line,
/// where both would say the full combo. Read by whoever raises them, not
/// by the director, and only under [`ResultsShape::LampThenGrade`]: it
/// fell away with the decision of 2026-12-15 (no lamp line on the
/// results), and stays for comparing that earlier proposal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EndFullCombo {
    /// The end says the full combo's line (then cleared) as today, and
    /// the results' lamp line says it again.
    Both,
    /// The end says it as today; the results leave the lamp line out
    /// where the end raised a full combo's line (a Break Flag keeps it).
    ResultsLeave,
    /// The end says only cleared; the full combo waits for the lamp's
    /// line as the grade lands (it is not on the field at the play's end).
    LampWaits,
}

/// Under [`ResultsShape::LampAtEnd`], what the play's end says for
/// Absolute Dito, which has no lamp line there (the maintainer,
/// 2026-12-15: "maybe it's good to build that suspense"). Read by whoever
/// raises the end's lines, not by the director. Decided on 2026-12-16:
/// [`AbsoluteEnd::Cleared`] ("B makes sense now").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AbsoluteEnd {
    /// Nothing: cleared is not said either, and the landing's grade line
    /// is the first word of it. Assumed from 2026-12-15 until the
    /// maintainer's decision of 2026-12-16; kept for comparing.
    Silent,
    /// Cleared, as for a plain Clear (decided 2026-12-16), or in a battle
    /// stage the play's highest mark where it has one; the grade's own
    /// line says the rest as it lands.
    Cleared,
}

/// O3 (decided 2026-12-15: B, [`PackSense::Any`]): what a pack may say
/// of the sense of its own takes and lines. Wherever a pack's sense is
/// not its moment's own, and is not a praise line's take made neutral,
/// the studio warns its author (section 2.12, round S7b): it may be meant (a
/// pack's irony), or a slip.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackSense {
    /// Any sense, on a take or a whole line (decided).
    Any,
    /// The draft's recommendation (A): only neutral, on a take of a praise
    /// line; any other mark is not taken.
    NeutralOnPraise,
    /// None: every take has its moment's sense.
    None,
}

/// O16 (decided 2026-12-15: C, [`PackClass::LowerOrRaise`]): what a
/// pack may say of the class of its own lines. Never the opening class,
/// which is no pack's. Wherever it differs from the moment's own, the
/// studio warns its author (section 2.12, round S7b).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PackClass {
    /// Lower or raise (decided): the line is decided as its new class
    /// (what it cuts, what cuts it, what it waits behind); its window,
    /// its cooldown, its sense and its order stay its moment's.
    LowerOrRaise,
    /// The draft's recommendation (A): only lower.
    Lower,
    /// No: every line keeps its moment's class.
    None,
}

/// The comeback (O12, decided 2026-12-15, the maintainer's own rule):
/// read from the life gauge by [`crate::comebacks`], never by the
/// director, which is told the moment. "After nearly failing and getting
/// back to a stable pace it does feel like a comeback." Every number is
/// a named value to tune by ear.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comeback {
    pub enabled: bool,
    /// A near fail: life below the gauge's danger line for this long in
    /// all, seconds of notes coming ...
    pub near_fail: f64,
    /// ... within the last this many seconds of notes coming (and never
    /// counting from before the last comeback).
    pub within: f64,
    /// Or at once: life falling below this share of the gauge at any
    /// point, notes coming or not (the maintainer, 2026-12-17); 0 for
    /// none.
    #[serde(default)]
    pub brink: f64,
    /// The recovery: life above this share of the gauge ...
    pub above: f64,
    /// ... held this long, seconds of notes coming; at or under it, the
    /// count starts again. No limit on how long the climb takes.
    pub hold: f64,
    /// Notes are coming between two notes at most this far apart,
    /// seconds: a longer gap (a break) stops both counts for its whole
    /// length, as before the first note and after the last.
    pub break_after: f64,
    /// Comebacks a play at most (one a near fail).
    pub per_play: u32,
}

impl Default for Comeback {
    fn default() -> Comeback {
        Comeback {
            enabled: true,
            near_fail: 4.0,
            within: 15.0,
            brink: 0.1,
            above: 0.5,
            hold: 8.0,
            break_after: 2.0,
            per_play: 2,
        }
    }
}

fn default_results_shape() -> ResultsShape {
    ResultsShape::LampAtEnd
}

fn default_absolute_end() -> AbsoluteEnd {
    AbsoluteEnd::Cleared
}

fn default_end_full_combo() -> EndFullCombo {
    EndFullCombo::LampWaits
}

/// A kind of moment.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kind {
    pub id: String,
    pub group: Group,
    pub origin: Origin,
    pub class: Class,
    pub sense: Sense,
    /// The order inside its class: a higher one waiting goes first (the
    /// battle's priorities, `BATTLE_VOICE_V3`).
    #[serde(default)]
    pub order: u8,
    /// Its cooldown's family, in [`Rules::cooldowns`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    /// How long after it is raised it may still start, seconds; none: no
    /// limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worth: Option<f64>,
    /// Its line; none for a marker never said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<Tag>,
}

impl Kind {
    pub fn has(&self, tag: Tag) -> bool {
        self.tags.contains(&tag)
    }

    /// One of round S2d's markers for the remarks' spacing (a line
    /// expected ahead, when the remarks open, while they wait): noted,
    /// never said.
    pub fn is_marker(&self) -> bool {
        self.has(Tag::Expected)
            || self.has(Tag::Opens)
            || self.has(Tag::Unsettled)
            || self.has(Tag::Quiet)
    }

    /// A play's opening line (ready, here we go, a quick restart's):
    /// placed by the play's start, never by its moments.
    pub fn opens_play(&self) -> bool {
        self.group == Group::Play && self.class == Class::Opening && !self.has(Tag::Stop)
    }

    /// A kind of id `id` the rules do not know (a kept play's, said again
    /// by its replay, [`crate::Director::replayed`]): a play's neutral
    /// event, of no family, worth saying whenever.
    pub fn unknown(id: &str) -> Kind {
        Kind {
            id: id.to_string(),
            group: Group::Play,
            origin: Origin::Today,
            class: Class::Event,
            sense: Sense::Neutral,
            order: 0,
            family: None,
            worth: None,
            line: None,
            tags: Vec::new(),
        }
    }
}

/// One value a class.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ByClass<T> {
    pub opening: T,
    pub urgent: T,
    pub outcome: T,
    pub event: T,
    pub remark: T,
}

impl<T: Copy> ByClass<T> {
    pub fn get(&self, class: Class) -> T {
        match class {
            Class::Opening => self.opening,
            Class::Urgent => self.urgent,
            Class::Outcome => self.outcome,
            Class::Event => self.event,
            Class::Remark => self.remark,
        }
    }
}

/// The retort (C6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Retort {
    pub enabled: bool,
    /// O4: it cuts the praise (true) or follows its voiced end (false).
    pub cuts: bool,
    /// O5: how long after the praise's voiced end a mistake still draws
    /// it, seconds.
    pub window: f64,
    /// Seconds between two retorts.
    pub cooldown: f64,
    /// Retorts a play at most.
    pub per_play: u32,
    /// Never in a play's first seconds: this many from its start (the
    /// voice's clock from 0, or from [`crate::Director::play_starts_at`]).
    pub not_before: f64,
    /// In a battle stage, against the player's own praise (never a
    /// battle line).
    pub in_stage: bool,
    /// Round S3c: the part of the praise's voice heard before the
    /// retort cuts it (0 to 1). A mistake earlier still draws it, which
    /// waits till then. The maintainer's "halfway", 0.5: "or some point
    /// that might need adjusting".
    pub heard: f64,
}

/// The draft's choices that change what the director does, each the
/// maintainer's decision where he made one (O3, O4, O5, O13, O15 and O16
/// among these, and O17, O18, O19 and O21, all on 2026-12-15; Absolute
/// Dito's end on 2026-12-16), else the draft's recommendation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Choices {
    /// O13 (decided 2026-12-15: no): in a stage, a battle line cuts a
    /// combo milestone (the table says an Event waits behind a Remark).
    pub battle_cuts_milestones: bool,
    /// O15 (decided 2026-12-15: off): the evaluation's remarks, and the
    /// hot and good comments they take over under DDI (O14), are told in
    /// a battle stage. "Let's keep the hot/good comments out for now and
    /// later replace them with battle-ranking related comments."
    pub evaluation_in_stage: bool,
    /// O16 (decided 2026-12-15: lower or raise).
    pub pack_class: PackClass,
    /// O3 (decided 2026-12-15: any sense).
    pub pack_sense: PackSense,
    /// Section 2.8 (not an O-number): song select's comment on a chart
    /// started cuts the intro.
    pub comment_cuts_intro: bool,
    /// O17 (round AV5; decided 2026-12-15: cut): how D2 is met.
    pub end_line: EndLine,
    /// O17: the most a results line waits for the end line's voice
    /// (with what is queued behind it) before [`EndLine::Cut`] or
    /// [`EndLine::Drop`] acts, seconds (decided 2026-12-15: 3 s).
    pub end_line_bound: f64,
    /// O18 (round AV5; decided 2026-12-15: the first): what is said after
    /// a press skipped the reveal.
    pub after_skip: AfterSkip,
    /// O19 (round AV5; decided 2026-12-15: none): at most this many
    /// results lines of one landing are said, in the order they are
    /// raised, the cheer apart; none: every one that applies, as a queue.
    pub results_at_most: Option<u32>,
    /// O21 (round AV6; decided 2026-12-15: the lamp at the play's end):
    /// where the lamp is said and the results' order under DDI, for the
    /// caller.
    #[serde(default = "default_results_shape")]
    pub results_shape: ResultsShape,
    /// O20 (round AV6; fallen away 2026-12-15): the end's full combo
    /// against the results' lamp line, for the caller, under
    /// [`ResultsShape::LampThenGrade`] alone.
    #[serde(default = "default_end_full_combo")]
    pub end_full_combo: EndFullCombo,
    /// Under [`ResultsShape::LampAtEnd`], Absolute Dito's end (decided
    /// 2026-12-16: cleared), for the caller.
    #[serde(default = "default_absolute_end")]
    pub absolute_end: AbsoluteEnd,
}

/// How much the announcer says while one plays: the player's own
/// setting ("Announcer lines", plan `announcer-revamp`, section 2.24;
/// the maintainer's of 2026-12-18, its sets decided 2026-12-18 and
/// 2026-12-19), never a match rule and never sent to peers. Each level is
/// named rules ([`Rules::at`]): a level moves how often lines are said and
/// which kinds speak, never what a line means.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Nothing said: the only Off (decided 2026-12-19, "A").
    None,
    /// The opening, the milestones, combo stopped, a life lost and the
    /// last life, the spot ahead, the end line and the results' lines,
    /// the remarks at most every 45 s.
    Sparse,
    /// The game as it is.
    #[default]
    Normal,
    /// Every kind Normal has, the remarks spaced closer.
    Noisy,
}

impl Level {
    pub const ALL: [Level; 4] = [Level::None, Level::Sparse, Level::Normal, Level::Noisy];

    /// Its word, as stored and in the rules' name (`sparse`).
    pub fn word(self) -> &'static str {
        match self {
            Level::None => "none",
            Level::Sparse => "sparse",
            Level::Normal => "normal",
            Level::Noisy => "noisy",
        }
    }

    /// Its name in a sentence (the trace's words: `Sparse`).
    pub fn name(self) -> &'static str {
        match self {
            Level::None => "None",
            Level::Sparse => "Sparse",
            Level::Normal => "Normal",
            Level::Noisy => "Noisy",
        }
    }

    /// Normal, the default (not stored where it is).
    pub fn is_normal(&self) -> bool {
        *self == Level::Normal
    }

    /// Anything is said at all (all but None).
    pub fn speaks(self) -> bool {
        self != Level::None
    }
}

/// Everything the director decides by.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rules {
    /// The rules' name for the record ([`crate::RULES`]), a level's
    /// joined to it (`voice-director-v0/sparse`; Normal's as it was).
    pub name: String,
    /// The level these rules are ([`Rules::at`]).
    #[serde(default, skip_serializing_if = "Level::is_normal")]
    pub level: Level,
    /// The kinds the level leaves out, by id, wherever they would be
    /// told: dropped as they are raised ([`crate::Reason::LeftOut`]), the
    /// retort never raised; read by [`Rules::leaves_out`] alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub left_out: Vec<String>,
    /// What a new moment of a class (outer) does to the line speaking of
    /// a class (inner).
    pub table: ByClass<ByClass<Action>>,
    /// The classes in which a strictly higher order cuts a line of the
    /// same class (attack incoming cutting life critical).
    pub higher_order_cuts: Vec<Class>,
    /// How a cut ends the line speaking (section 2.3, "How a cut
    /// sounds").
    pub cut: Cut,
    /// How a quit or a restart ends it (today: `stop_all`).
    pub stop: Cut,
    /// The next line may start over a tail (`voice-tail-v0`); else at the
    /// sound's end.
    pub speak_over_tail: bool,
    /// Each family's cooldown, seconds from a line's start.
    pub cooldowns: BTreeMap<String, f64>,
    pub retort: Retort,
    pub choices: Choices,
    /// The comeback's rule (O12), for whoever raises the moment.
    #[serde(default)]
    pub comeback: Comeback,
    /// How far apart the remarks are (round S2d).
    #[serde(default)]
    pub spacing: Spacing,
    /// What each place tells.
    pub places: Vec<PlaceRule>,
    pub kinds: Vec<Kind>,
}

impl Rules {
    /// The rules of `level` (plan `announcer-revamp`, section 2.24):
    /// Normal's the defaults as they are; Sparse's and Noisy's built from
    /// them with the sets measured in round S8 and decided by the
    /// maintainer; None's Normal's with every kind left out.
    pub fn at(level: Level) -> Rules {
        let mut r = Rules::default();
        if level.is_normal() {
            return r;
        }
        r.name = format!("{}/{}", crate::RULES, level.word());
        r.level = level;
        let s = &mut r.spacing;
        match level {
            Level::Normal | Level::None => {}
            // Decided 2026-12-19 ("B", the measured set (b) "wide"): the
            // remarks at most every 45 s; combo stopped and a life lost
            // kept (the maintainer: "the "Combo broken" is actually
            // useful"); the retort and the spot gone through clean left
            // out (the coordinator's reading, told to the maintainer and
            // not objected to), so a break after praise says combo
            // stopped itself.
            Level::Sparse => {
                s.start.seconds = 30.0;
                s.start.notes = 80;
                s.start.or_seconds = 40.0;
                s.after_line = 10.0;
                s.between = 45.0;
                s.between_changed = 30.0;
                s.danger.after_line = 5.0;
                r.left_out = ["retort", "spot_clean", "spot_clean_first"]
                    .map(str::to_string)
                    .to_vec();
            }
            // Decided 2026-12-19 ("A", as measured): every kind Normal
            // has, spaced closer.
            Level::Noisy => {
                s.start.seconds = 8.0;
                s.start.notes = 20;
                s.start.or_seconds = 12.0;
                s.after_line = 2.5;
                s.between = 10.0;
                s.between_changed = 5.0;
                s.ahead = 2.0;
                s.danger.start.seconds = 3.0;
                s.danger.start.notes = 6;
                s.danger.start.or_seconds = 5.0;
                s.danger.after_line = 1.0;
            }
        }
        r
    }

    /// Whether the level leaves kind `id` out ([`Rules::left_out`]; at
    /// None, every kind).
    pub fn leaves_out(&self, id: &str) -> bool {
        self.level == Level::None || self.left_out.iter().any(|k| k == id)
    }

    pub fn kind(&self, id: &str) -> Option<&Kind> {
        self.kinds.iter().find(|k| k.id == id)
    }

    /// Whether `kind` is told in `place`, by the place's rule (and O15).
    pub fn told_in(&self, kind: &Kind, place: crate::Place) -> bool {
        let Some(rule) = self.places.iter().find(|p| p.place == place) else {
            return false;
        };
        let stage_left_out = place == crate::Place::Stage
            && kind.has(Tag::Evaluation)
            && !self.choices.evaluation_in_stage;
        rule.groups.contains(&kind.group)
            && !kind.tags.iter().any(|t| rule.without.contains(t))
            && !stage_left_out
    }
}

/// The draft's fallbacks for its new lines (section 2.10), by line id:
/// today's lines fall back as `ddi_library::announcer::Line::chain` says,
/// which a pack's builder gives beside these.
pub fn draft_fallbacks() -> BTreeMap<String, Vec<String>> {
    [
        ("gameplay remark even", &["gameplay comment good"][..]),
        ("gameplay remark strong", &["gameplay comment hot"]),
        ("gameplay remark on fire", &["gameplay comment hot"]),
        ("gameplay spot clean first", &["gameplay spot clean"]),
        // Song select's comments of the player model (step 5): in the
        // game each falls back on the comment StepMania's rule gives its
        // chart (`ddi_library::announcer::Asked`, proposed in round S5b);
        // the study, with no chart, on general.
        (
            "select music comment chasing",
            &["select music comment general"],
        ),
        (
            "select music comment favorite",
            &["select music comment general"],
        ),
        (
            "select music comment stretch",
            &["select music comment general"],
        ),
        (
            "select music comment comfortable",
            &["select music comment general"],
        ),
        // Proposed (round AV5): the results' grade by DDI's own letters,
        // each falling back to the folder today's game says for it
        // (`session:old_grade`); the best to Etterna's `aaaaa` first.
        ("evaluation grade d", &["evaluation d"]),
        ("evaluation grade c", &["evaluation d"]),
        ("evaluation grade b", &["evaluation c"]),
        ("evaluation grade a", &["evaluation b"]),
        ("evaluation grade s", &["evaluation a"]),
        ("evaluation grade ss", &["evaluation aa"]),
        ("evaluation grade sss", &["evaluation aaa"]),
        (
            "evaluation grade absolute",
            &["evaluation aaaaa", "evaluation aaaa"],
        ),
        // The lamp's line (round AV6, the maintainer's idea; said at the
        // play's end since his decision of 2026-12-15, alone since
        // 2026-12-16, named `gameplay lamp …` since then). A flag falls
        // back first to the lamp's line of the full combo below it (round
        // AV6: one judgment short of the full combo above it, so it is
        // that one), then, as decided on 2026-12-16, to StepMania's play
        // lines for that full combo's kind (`gameplay full combo w1` to
        // `w3`, then `gameplay full combo`), then its results folder
        // (`evaluation full combo w1` to `w3`), and at last to cleared. A
        // Break Flag is no full combo: cleared.
        ("gameplay lamp break flag", &["gameplay cleared"][..]),
        (
            "gameplay lamp full combo",
            &[
                "gameplay full combo w3",
                "gameplay full combo",
                "evaluation full combo w3",
                "gameplay cleared",
            ],
        ),
        (
            "gameplay lamp great flag",
            &[
                "gameplay lamp full combo",
                "gameplay full combo w3",
                "gameplay full combo",
                "evaluation full combo w3",
                "gameplay cleared",
            ],
        ),
        (
            "gameplay lamp glorious full combo",
            &[
                "gameplay full combo w2",
                "gameplay full combo",
                "evaluation full combo w2",
                "gameplay cleared",
            ],
        ),
        (
            "gameplay lamp glorious flag",
            &[
                "gameplay lamp glorious full combo",
                "gameplay full combo w2",
                "gameplay full combo",
                "evaluation full combo w2",
                "gameplay cleared",
            ],
        ),
        (
            "gameplay lamp amazing full combo",
            &[
                "gameplay full combo w1",
                "gameplay full combo",
                "evaluation full combo w1",
                "gameplay cleared",
            ],
        ),
        // A battle stage's end (decided 2026-12-16): until a pack has the
        // places' lines, first falls back to today's won, a shared first
        // to its first's line, then today's drawn, every other place to
        // today's not won, in the stage and in the match. Outlasting
        // everyone says last one standing in place of today's stage won,
        // which it falls back to. The change in the standings has no
        // fallback: silent where a pack has no line.
        ("battle stage first", &["battle stage won"]),
        (
            "battle stage first shared",
            &["battle stage first", "battle stage drawn"],
        ),
        ("battle stage second", &["battle stage not won"]),
        ("battle stage third", &["battle stage not won"]),
        ("battle stage placed", &["battle stage not won"]),
        ("battle last one standing", &["battle stage won"]),
        ("battle match first", &["battle match won"]),
        (
            "battle match first shared",
            &["battle match first", "battle match drawn"],
        ),
        ("battle match second", &["battle match not won"]),
        ("battle match third", &["battle match not won"]),
        ("battle match placed", &["battle match not won"]),
        // A battle stage's mark (decided 2026-12-16, the marks a design of
        // their own), said at the play's end in place of cleared: where a
        // pack has no line for it, cleared.
        ("battle mark every shock dodged", &["gameplay cleared"]),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.iter().map(|s| s.to_string()).collect()))
    .collect()
}

/// The kinds' table, built: a kind of `id` in `group`, of `class` and
/// `sense`, today's, of order 0, no family, worth or line, and no tags,
/// unless said.
impl Kind {
    fn new(id: &str, group: Group, class: Class, sense: Sense) -> Kind {
        Kind {
            id: id.to_string(),
            group,
            origin: Origin::Today,
            class,
            sense,
            order: 0,
            family: None,
            worth: None,
            line: None,
            tags: Vec::new(),
        }
    }

    fn origin(self, origin: Origin) -> Kind {
        Kind { origin, ..self }
    }

    fn order(self, order: u8) -> Kind {
        Kind { order, ..self }
    }

    fn family(self, family: &str) -> Kind {
        Kind {
            family: Some(family.to_string()),
            ..self
        }
    }

    fn worth(self, worth: f64) -> Kind {
        Kind {
            worth: Some(worth),
            ..self
        }
    }

    fn line(self, line: &str) -> Kind {
        Kind {
            line: Some(line.to_string()),
            ..self
        }
    }

    fn tags(self, tags: &[Tag]) -> Kind {
        Kind {
            tags: tags.to_vec(),
            ..self
        }
    }
}

fn kinds() -> Vec<Kind> {
    use Class::*;
    use Group::*;
    use Origin::*;
    use Sense::*;
    let opening = |id: &str, line: &str| Kind::new(id, Play, Opening, Neutral).line(line);
    // Spaced (round S2d, `Rules::spacing`).
    let remark = |id: &str, origin, sense, line: &str, tags: &[Tag]| {
        let mut tags = tags.to_vec();
        tags.push(Tag::Spaced);
        Kind::new(id, Play, Remark, sense)
            .origin(origin)
            .family("remarks")
            .worth(2.0)
            .line(line)
            .tags(&tags)
    };
    let marker =
        |id: &str, tags: &[Tag]| Kind::new(id, Play, Event, Neutral).origin(Draft).tags(tags);
    let battle = |id: &str, class, sense, order, line: &str, worth| Kind {
        worth,
        ..Kind::new(id, Battle, class, sense).order(order).line(line)
    };
    let result = |id: &str, sense, line: &str| Kind::new(id, Results, Outcome, sense).line(line);
    let stage_result = |id: &str, sense, line: Option<&str>| Kind {
        line: line.map(str::to_string),
        ..Kind::new(id, StageResults, Outcome, sense).origin(Draft)
    };
    let comment = |id: &str, origin, sense, line: &str| {
        Kind::new(id, Select, Event, sense)
            .origin(origin)
            .worth(1.5)
            .line(line)
            .tags(&[Tag::Comment])
    };
    // Says how a stage ended for the player (today's priority of `battle
    // eliminated` and above, `battle-voice-v2`; the last one standing in
    // stage won's place since step 2).
    let settles = |mut k: Kind| {
        k.tags.push(Tag::Settles);
        k
    };
    let ev = Tag::Evaluation;
    let mut k = vec![
        Kind::new("stop", Play, Opening, Neutral)
            .order(255)
            .tags(&[Tag::Stop]),
        opening("ready", "gameplay ready"),
        opening("here_we_go", "gameplay here we go normal"),
        opening("restart", "gameplay restart"),
        Kind::new("milestone", Play, Remark, Praise)
            .worth(1.0)
            .line("gameplay 100 combo")
            .tags(&[Tag::Milestone]),
        Kind::new("combo_broken", Play, Urgent, BadNews)
            .family("combo_broken")
            .worth(0.6)
            .line("gameplay combo stopped")
            .tags(&[Tag::Mistake]),
        Kind::new("mistake", Play, Event, BadNews)
            .origin(Draft)
            .tags(&[Tag::Mistake]),
        Kind::new("life_lost", Play, Event, BadNews)
            .family("life_lost")
            .worth(1.0)
            .line("gameplay life lost"),
        Kind::new("last_life", Play, Urgent, BadNews)
            .worth(1.0)
            .line("gameplay last life"),
        remark(
            "danger",
            Today,
            BadNews,
            "gameplay comment danger",
            &[Tag::Failing],
        ),
        remark("oni", Today, Neutral, "gameplay comment oni", &[]),
        // Under DDI the evaluation takes these over (O14); in a battle
        // stage they are left out with it (O15, decided 2026-12-15).
        remark("comment_hot", Today, Praise, "gameplay comment hot", &[ev]),
        remark(
            "comment_good",
            Today,
            Neutral,
            "gameplay comment good",
            &[ev],
        ),
        // Said once a rough stretch (round S9, 2.14 item 28, decided
        // 2026-12-18).
        remark(
            "remark_rough",
            Draft,
            BadNews,
            "gameplay remark rough",
            &[ev, Tag::Form, Tag::OnceAStretch],
        ),
        remark(
            "remark_even",
            Draft,
            Neutral,
            "gameplay remark even",
            &[ev, Tag::Form],
        ),
        remark(
            "remark_strong",
            Draft,
            Praise,
            "gameplay remark strong",
            &[ev, Tag::Form],
        ),
        remark(
            "remark_on_fire",
            Draft,
            Praise,
            "gameplay remark on fire",
            &[ev, Tag::Form],
        ),
        Kind::new("spot_clean", Play, Event, Praise)
            .origin(Draft)
            .worth(1.5)
            .line("gameplay spot clean")
            .tags(&[Tag::Done]),
        Kind::new("spot_clean_first", Play, Event, Praise)
            .origin(Draft)
            .worth(1.5)
            .line("gameplay spot clean first")
            .tags(&[Tag::Done]),
        // O7 (decided 2026-12-15: supported, silent, later): a warning
        // before a trouble spot, said only where its voice ends before the
        // spot's first note (the moment's `until`). Its class and sense
        // are the draft's proposal (plan section 2.14).
        Kind::new("spot_ahead", Play, Event, Neutral)
            .origin(Draft)
            .line("gameplay spot ahead")
            .tags(&[Tag::Ahead]),
        // O12 (decided 2026-12-15): back from a near fail, by the life
        // gauge (`Rules::comeback`). Its window is the draft's proposal.
        Kind::new("comeback", Play, Event, Praise)
            .origin(Draft)
            .worth(2.0)
            .line("gameplay comeback")
            .tags(&[Tag::Comeback]),
        Kind::new("retort", Play, Event, Neutral)
            .origin(Draft)
            .line("gameplay retort")
            .tags(&[Tag::Retort]),
        Kind::new("failed", Play, Outcome, BadNews)
            .line("gameplay failed")
            .tags(&[Tag::End, Tag::PlayOutcome]),
        Kind::new("cleared", Play, Outcome, Praise)
            .line("gameplay cleared")
            .tags(&[Tag::End, Tag::PlayOutcome]),
        Kind::new("full_combo", Play, Outcome, Praise)
            .line("gameplay full combo")
            .tags(&[Tag::End]),
        // Decided 2026-12-15 (O21, the lamp at the play's end): under DDI,
        // the lamp's line in place of today's full combo line; alone since
        // 2026-12-16, cleared its last fallback; its line given by the
        // moment (`gameplay lamp …`).
        Kind::new("end_lamp", Play, Outcome, Praise)
            .origin(Draft)
            .tags(&[Tag::End, Tag::Lamp]),
        // Absolute Dito's end under the lamp at the play's end, silent
        // (`Choices::absolute_end`: assumed until 2026-12-16, when the
        // maintainer decided on cleared): a marker, never said.
        Kind::new("end_silent", Play, Outcome, Neutral).origin(Draft),
    ];
    k.extend([
        Kind::new("attack_incoming", Battle, Urgent, BadNews)
            .order(30)
            .family("attack_incoming")
            .worth(1.0)
            .line("battle attack incoming"),
        settles(battle(
            "eliminated",
            Urgent,
            BadNews,
            40,
            "battle eliminated",
            Some(1.0),
        )),
        battle(
            "life_critical",
            Urgent,
            BadNews,
            20,
            "battle life critical",
            Some(1.0),
        ),
        battle("step_up", Event, Praise, 12, "battle step up", Some(1.0)),
        battle(
            "step_down",
            Event,
            BadNews,
            12,
            "battle step down",
            Some(1.0),
        ),
        battle(
            "survivors",
            Event,
            Neutral,
            10,
            "battle survivors 2",
            Some(1.0),
        ),
        battle(
            "attack_launched",
            Event,
            Neutral,
            8,
            "battle attack launched",
            Some(1.0),
        ),
        battle(
            "match_begin",
            Event,
            Neutral,
            5,
            "battle match begin",
            Some(1.0),
        ),
        battle(
            "stage_begin",
            Event,
            Neutral,
            5,
            "battle stage begin",
            Some(1.0),
        ),
        battle(
            "final_stage",
            Event,
            Neutral,
            5,
            "battle final stage",
            Some(1.0),
        ),
        battle(
            "song_finished",
            Outcome,
            Neutral,
            5,
            "battle song finished",
            None,
        ),
        settles(battle(
            "stage_won",
            Outcome,
            Praise,
            40,
            "battle stage won",
            None,
        )),
        settles(battle(
            "stage_not_won",
            Outcome,
            BadNews,
            40,
            "battle stage not won",
            None,
        )),
        settles(battle(
            "stage_drawn",
            Outcome,
            Neutral,
            40,
            "battle stage drawn",
            None,
        )),
        settles(battle(
            "match_won",
            Outcome,
            Praise,
            40,
            "battle match won",
            None,
        )),
        settles(battle(
            "match_not_won",
            Outcome,
            BadNews,
            40,
            "battle match not won",
            None,
        )),
        settles(battle(
            "match_drawn",
            Outcome,
            Neutral,
            40,
            "battle match drawn",
            None,
        )),
        // Decided 2026-12-16: outlasting everyone before the song ends
        // says last one standing in place of today's stage won.
        Kind::new("last_one_standing", Battle, Outcome, Praise)
            .origin(Draft)
            .order(40)
            .line("battle last one standing")
            .tags(&[Tag::Settles]),
        // Decided 2026-12-16: a battle stage's mark (a feat shown beside
        // the lamp: every shock received dodged...), the highest the play
        // has, said at the play's end where there is no lamp to tell (a
        // plain Clear, or Absolute Dito, which says cleared there too), in
        // place of cleared; its line given by the moment (`battle mark
        // …`). The marks are a design of their own (plan section 2.23).
        Kind::new("end_mark", Battle, Outcome, Praise)
            .origin(Draft)
            .tags(&[Tag::End]),
        // A battle stage's results (decided 2026-12-16), each in a queue
        // as the results' own lines are: the grade's line as the grade
        // lands (its line given by the moment, the results' grade lines);
        // as the stage's points come in, the player's place in the stage;
        // as the rows slide, the change in the standings (none where
        // unchanged or on the match's first stage), or on its final stage
        // the place in the match instead. A shared place is said as that
        // place. Classes, senses and windows proposed (plan section 2.21).
        stage_result("stage_grade", Neutral, None),
        stage_result("stage_first", Praise, Some("battle stage first")),
        stage_result(
            "stage_first_shared",
            Praise,
            Some("battle stage first shared"),
        ),
        stage_result("stage_second", Neutral, Some("battle stage second")),
        stage_result("stage_third", Neutral, Some("battle stage third")),
        stage_result("stage_placed", Neutral, Some("battle stage placed")),
        stage_result("standings_lead", Praise, Some("battle standings lead")),
        stage_result("standings_up", Praise, Some("battle standings up")),
        stage_result("standings_down", BadNews, Some("battle standings down")),
        stage_result("match_first", Praise, Some("battle match first")),
        stage_result(
            "match_first_shared",
            Praise,
            Some("battle match first shared"),
        ),
        stage_result("match_second", Neutral, Some("battle match second")),
        stage_result("match_third", Neutral, Some("battle match third")),
        stage_result("match_placed", Neutral, Some("battle match placed")),
        Kind::new("first_clear", Results, Outcome, Praise)
            .line("evaluation first clear")
            .tags(&[Tag::Prior]),
        Kind::new("new_record", Results, Outcome, Praise)
            .line("evaluation new record")
            .tags(&[Tag::Prior]),
        result("full_combo_result", Praise, "evaluation full combo w1"),
        result("grade", Neutral, "evaluation aaa"),
        Kind::new("cheer", Results, Outcome, Praise)
            .line("evaluation cheer")
            .tags(&[Tag::Cheer]),
        // Proposed (round AV5): how near the next letter was, from the
        // results' own `next-hint-v1`.
        Kind::new("near_next", Results, Outcome, Praise)
            .origin(Draft)
            .line("evaluation near next"),
        // An earlier proposal (round AV6, under lamp then grade): the
        // lamp's line on the results; its line given by the moment
        // (`gameplay lamp …` since 2026-12-16).
        Kind::new("lamp", Results, Outcome, Praise)
            .origin(Draft)
            .tags(&[Tag::Lamp]),
        // O20's markers (lamp then grade only), never said: the end's full
        // combo left for the lamp (lamp_waits), the lamp left out for the
        // end's (results_leave).
        Kind::new("full_combo_waits", Play, Outcome, Neutral).origin(Draft),
        Kind::new("lamp_told", Results, Outcome, Neutral)
            .origin(Draft)
            .tags(&[Tag::Lamp]),
        result("quit", Neutral, "evaluation quit"),
        Kind::new("skip", Results, Opening, Neutral)
            .origin(Draft)
            .order(255)
            .tags(&[Tag::Skip]),
        Kind::new("covered", Results, Opening, Neutral)
            .origin(Draft)
            .order(255)
            .tags(&[Tag::Silence]),
        Kind::new("intro", Select, Remark, Neutral)
            .worth(1.5)
            .line("select music intro")
            .tags(&[Tag::Intro]),
        comment("comment_new", Today, Neutral, "select music comment new"),
        comment(
            "comment_repeat",
            Today,
            Neutral,
            "select music comment repeat",
        ),
        comment("comment_hard", Today, Neutral, "select music comment hard"),
        comment(
            "comment_general",
            Today,
            Neutral,
            "select music comment general",
        ),
        comment(
            "comment_chasing",
            Draft,
            Praise,
            "select music comment chasing",
        ),
        comment(
            "comment_favorite",
            Draft,
            Neutral,
            "select music comment favorite",
        ),
        comment(
            "comment_stretch",
            Draft,
            Neutral,
            "select music comment stretch",
        ),
        comment(
            "comment_comfortable",
            Draft,
            Neutral,
            "select music comment comfortable",
        ),
        // A step decided ahead of its boundary (round S2a: the game's
        // `battle_due`): noted, its line due at the moment's `until`.
        Kind::new("step_due", Battle, Event, Neutral).tags(&[Tag::Due]),
        // Round S2d's markers for the remarks' spacing (`Spacing`): a line
        // expected ahead, and when the remarks may begin (those about
        // failing apart).
        marker("expected", &[Tag::Expected]),
        marker("remarks_open", &[Tag::Opens]),
        marker("danger_open", &[Tag::Opens, Tag::Failing]),
        // Round S4b's: the evaluation's remarks wait while its last bar
        // does not agree with its form (2.14 item 30).
        marker("remarks_wait", &[Tag::Unsettled]),
        // Round FD's (proposed): no remark from a trouble spot's warning
        // to the spot's end.
        marker("remarks_quiet", &[Tag::Quiet]),
    ]);
    k
}

impl Default for Rules {
    fn default() -> Rules {
        use Action::*;
        let row = |opening, urgent, outcome, event, remark| ByClass {
            opening,
            urgent,
            outcome,
            event,
            remark,
        };
        Rules {
            name: crate::RULES.to_string(),
            level: Level::Normal,
            left_out: Vec::new(),
            table: ByClass {
                opening: row(Wait, Wait, Wait, Wait, Wait),
                urgent: row(Wait, Wait, Wait, Cut, Cut),
                outcome: row(Wait, Wait, Wait, Wait, Cut),
                event: row(Wait, Wait, Wait, Wait, Wait),
                remark: row(Wait, Drop, Drop, Wait, Wait),
            },
            higher_order_cuts: vec![Class::Urgent],
            cut: self::Cut {
                fade: 0.06,
                shape: Shape::Linear,
                next_after: 0.0,
            },
            stop: self::Cut {
                fade: 0.06,
                shape: Shape::Linear,
                next_after: 0.0,
            },
            speak_over_tail: true,
            cooldowns: [
                ("combo_broken", 2.0),
                ("life_lost", 2.0),
                ("attack_incoming", 6.0),
            ]
            .into_iter()
            .map(|(k, v)| (k.to_string(), v))
            .collect(),
            retort: Retort {
                enabled: true,
                cuts: true,
                window: 0.4,
                cooldown: 60.0,
                per_play: 2,
                not_before: 10.0,
                in_stage: true,
                heard: 0.5,
            },
            choices: Choices {
                battle_cuts_milestones: false,
                evaluation_in_stage: false,
                pack_class: PackClass::LowerOrRaise,
                pack_sense: PackSense::Any,
                comment_cuts_intro: true,
                end_line: EndLine::Cut,
                end_line_bound: 3.0,
                after_skip: AfterSkip::First,
                results_at_most: None,
                results_shape: default_results_shape(),
                end_full_combo: default_end_full_combo(),
                absolute_end: default_absolute_end(),
            },
            comeback: Comeback::default(),
            spacing: Spacing::default(),
            places: places(),
            kinds: kinds(),
        }
    }
}

fn places() -> Vec<PlaceRule> {
    use crate::Place;
    let rule = |place, groups: &[Group], without: &[Tag]| PlaceRule {
        place,
        groups: groups.to_vec(),
        without: without.to_vec(),
    };
    vec![
        rule(Place::Play, &[Group::Play], &[]),
        // The comeback is not told in a battle stage for now (O12).
        // A stage's results are told in its place (decided 2026-12-16:
        // the grade, the place, the standings, the match).
        rule(
            Place::Stage,
            &[Group::Play, Group::Battle, Group::StageResults],
            &[Tag::Comeback],
        ),
        rule(Place::Results, &[Group::Results], &[]),
        rule(Place::Select, &[Group::Select], &[]),
        // As today: a replay and a playtest speak in play; they read no
        // earlier plays (`Prior` is none).
        rule(Place::Replay, &[Group::Play], &[Tag::Prior]),
        rule(Place::Playtest, &[Group::Play], &[Tag::Prior]),
        // A watched stage: the battle's lines only, as today; not a
        // stage's mark at the play's end (decided 2026-12-16), the
        // watching player's own play's.
        rule(Place::Watched, &[Group::Battle], &[Tag::End]),
        // Calibration speaks nothing (`Announcer::on` false).
        rule(Place::Calibration, &[], &[]),
    ]
}
