//! Scripted scenarios for the study, and the thin piece that turns their
//! happenings into the director's moments. FOR THE STUDY ONLY: these are
//! not plays, and this is not how the game will make moments (the
//! evaluation, trouble spots and the player model come from real plays in
//! later steps of the build order).

use crate::reveal::{How, Shown, Skip};
use ddi_library::announcer::{Battle, BattleMark, Lamp, Line, kinds};
use ddi_voice_director::Facts as Told;
use ddi_voice_director::{Class, Gauge, Moment, Pack, PackLine, Place, Rules, Sense};
use serde::{Deserialize, Serialize};

/// A scenario: what happens, when, and where.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Scenario {
    pub id: String,
    pub title: String,
    /// What it shows, for the page.
    #[serde(default)]
    pub about: String,
    pub place: Place,
    /// The stretch of time shown, seconds.
    pub from: f64,
    pub to: f64,
    pub happenings: Vec<Happening>,
    /// Lines the scenario assumes a pack has where it lacks them (a
    /// placeholder for a new moment's line, its lengths made up): added
    /// to the pack for this scenario alone, and said so on the page.
    #[serde(default)]
    pub assumes: Vec<PackLine>,
    /// Lines the scenario's pack lacks (round MK2: a pack without a
    /// mark's line): taken out of the pack for this scenario alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lacks: Vec<String>,
    /// What the scenario's pack says of lines it has (a class, its takes
    /// not praise), to show O16 and O3: applied to the pack for this
    /// scenario alone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
    /// Rules this scenario sets for itself, over the page's (round AV5:
    /// a choice's third answer, the proposal's O19): a path of fields and
    /// a value each.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<Set>,
    /// The play's gauge, for the comeback (O12): a life bar that can fail,
    /// its danger line at 20%, where missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gauge: Option<Gauge>,
}

/// A rule a scenario sets for itself.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Set {
    pub path: Vec<String>,
    pub value: serde_json::Value,
}

/// `rules` with the scenario's own [`Set`]s over them.
pub fn with_sets(
    s: &Scenario,
    rules: &ddi_voice_director::Rules,
) -> Result<ddi_voice_director::Rules, String> {
    if s.sets.is_empty() {
        return Ok(rules.clone());
    }
    let mut v = serde_json::to_value(rules).map_err(|e| e.to_string())?;
    for set in &s.sets {
        let mut at = &mut v;
        for key in &set.path {
            at = at
                .get_mut(key)
                .ok_or_else(|| format!("{}: no rule {key}", s.id))?;
        }
        *at = set.value.clone();
    }
    serde_json::from_value(v).map_err(|e| format!("{}: {e}", s.id))
}

/// A pack's own word on one of its lines, for a scenario.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Mark {
    pub line: String,
    /// The class the pack gives it (O16).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<Class>,
    /// Its takes marked as not praise (O3): the sense neutral on each.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub neutral: bool,
    /// The sense the pack gives each of its takes (O3, decided
    /// 2026-12-15: any sense).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sense: Option<Sense>,
    /// Its own takes, in the pack's place (a StepMania pack's long
    /// `gameplay cleared`, to show O17).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<Vec<ddi_voice_director::Take>>,
}

/// One happening, at the level a person thinks in.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum Happening {
    /// A note hit, leaving the combo at `combo`: each hundred a milestone.
    Hit { at: f64, combo: u32 },
    /// A note missed (or a hold let go) breaking a combo of `combo`: a
    /// mistake; combo broken where the combo was more than 50.
    Miss { at: f64, combo: u32 },
    /// A life of a gauge of lives lost, `left` remaining: the last life
    /// at one.
    LifeLost { at: f64, left: u32 },
    /// The first note's time: the play starts.
    FirstNote { at: f64 },
    /// Life fell into danger (a phase; today's danger comment is a
    /// `Comment`).
    Danger { at: f64 },
    /// Life climbed out of danger.
    Safe { at: f64 },
    /// The play quit (Escape held, the quit button).
    Quit { at: f64 },
    /// The play restarted (R held): a stop, then the restart's opening.
    Restart { at: f64 },
    /// The results' grade landed (a time written by hand: the scenarios
    /// before round AV4; [`Happening::ResultsOpen`] times it as the game
    /// does).
    Landed { at: f64 },
    /// The results open (round AV4): the grade revealed as the game times
    /// it ([`crate::reveal`]), the lines raised as it lands, a stage's
    /// battle line once the room has confirmed the stage too.
    ResultsOpen {
        at: f64,
        /// The grade earned, by its name on the ladder; none: failed or
        /// quit (nothing to climb).
        #[serde(default)]
        grade: Option<String>,
        /// The ruleset whose ladder it climbs (DDI's where missing).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ruleset: Option<String>,
        #[serde(default)]
        reveal: How,
        /// A press during the reveal, seconds after the results opened.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        skip: Option<Skip>,
        /// Settings opened over the results, seconds after they opened
        /// (D4).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        covered: Option<f64>,
        /// The results' lines raised as the grade lands, in order.
        #[serde(default)]
        says: Vec<Say>,
        /// What the play came to under DDI (round AV6): where given, the
        /// lines are raised from it by the rules' O21 (where the lamp is
        /// said and the results' order; under the decision of 2026-12-15
        /// the play's end lines too, read from the lamp, in place of the
        /// scenario's `play_end`s) and, under round AV6's lamp then grade,
        /// O20; `says` is left empty.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        facts: Option<Facts>,
        /// A room's stage's battle line, today's: raised as the grade
        /// lands, or once the room confirms the stage where that is later.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stage: Option<StageSay>,
        /// A room's stage's standing, for its results' lines as decided on
        /// 2026-12-16 (in place of `stage`): the grade's line as it lands,
        /// the place as the points come in, the change in the standings
        /// (or the place in the match) as the rows slide.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        standing: Option<Standing>,
        /// The place the voice goes on to: the results (a stage's results
        /// stay in the stage's place: the core has no place for them).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<Place>,
    },
    /// Today's comment, as today's announcer would raise it (hot, good,
    /// danger or oni).
    Comment { at: f64, which: String },
    /// The draft's hidden evaluation came to a state (rough, even,
    /// strong, on_fire): its remark. The same state again goes on with
    /// its stretch; another begins a new one (round S9: Rough's remark
    /// is said once a stretch).
    Evaluation { at: f64, state: String },
    /// The hidden evaluation run by the core (round E4, proposed): bars
    /// of `every` seconds from `at`, each bar's accuracy in `shares`
    /// (none: a bar of a break), read against `against` where given, else
    /// the fixed bands (`evaluation-bands-v0`). Its settled form's remark
    /// is raised as it changes (the game raises it again as the spacing
    /// allows; the study once), Rough's with its stretch, and the wait
    /// while the last bar disagrees with the form (`remarks_wait`).
    Trend {
        at: f64,
        every: f64,
        shares: Vec<Option<f64>>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        against: Option<TrendAgainst>,
    },
    /// A trouble spot ended clean (C3).
    SpotClean {
        at: f64,
        #[serde(default)]
        first: bool,
    },
    /// The warning before a trouble spot (O7), raised at `at`, the spot's
    /// first note at `spot`: said only where its voice ends by then.
    SpotAhead { at: f64, spot: f64 },
    /// The life gauge from `at` on (0 to 1), for the comeback (O12); its
    /// falls below the gauge's danger line and climbs back are the play's
    /// danger phase too.
    Life { at: f64, life: f64 },
    /// Notes from `at` to `to`, one every `every` seconds: the comeback's
    /// counts run only while notes are coming (a gap longer than the
    /// rules' `break_after` between them stops them).
    Notes { at: f64, to: f64, every: f64 },
    /// The play's opening (ready, here_we_go, restart).
    Opening { at: f64, which: String },
    /// The play ended (failed, cleared, full_combo), with the line where
    /// it is not the kind's own (`gameplay full combo w1`).
    PlayEnd {
        at: f64,
        outcome: String,
        #[serde(default)]
        line: Option<String>,
    },
    /// A battle's moment, by its kind (attack_incoming, survivors...),
    /// with its own deadline where it has one (an attack's first shock
    /// coming into view, a step's boundary).
    Battle {
        at: f64,
        event: String,
        #[serde(default)]
        until: Option<f64>,
        #[serde(default)]
        line: Option<String>,
    },
    /// A results line (first_clear, new_record, full_combo_result, grade,
    /// cheer, quit), with its line where it is not the kind's own.
    Results {
        at: f64,
        kind: String,
        #[serde(default)]
        line: Option<String>,
    },
    /// Song select: its intro shown, or a chart started with a comment
    /// (comment_new, comment_chasing...).
    Select { at: f64, which: String },
}

/// What a DDI play came to, for the results' lines to be raised from
/// (round AV6). The grade is the opening's own.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Facts {
    /// The play's lamp (`ddi::Lamp`): failed, clear, break_flag,
    /// full_combo, great_flag, glorious_full_combo, glorious_flag,
    /// amazing_full_combo, absolute_dito.
    pub lamp: String,
    /// The chart's first clear under these rules.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first_clear: bool,
    /// A new best after an earlier play.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new_record: bool,
    /// The next letter one change away (`next-hint-v1`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub near_next: bool,
    /// A battle stage's marks (decided 2026-12-16, a design of their own:
    /// plan section 2.23; the first set decided 2026-12-20), by their
    /// words: `knockout`, `climbed_back`, `every_shock_dodged`,
    /// `never_in_trouble`. The highest is said, in that order
    /// (`ddi_library::announcer::BattleMark::ALL`), whatever their order
    /// here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<String>,
}

/// A battle stage's standing at its results (decided 2026-12-16).
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Standing {
    /// The player's place in the stage, from 1.
    pub place: u16,
    /// That place shared with another: said as that place.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared: bool,
    /// Their place in the match before the stage; none on its first stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<u16>,
    /// Their place in the match after it.
    pub after: u16,
    /// That place shared.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub after_shared: bool,
    /// The match's final stage: the place in the match in place of the
    /// change in the standings.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub final_stage: bool,
    /// When the room confirmed the stage, seconds after the results
    /// opened: its places are known only then (an online stage whose
    /// others are still playing).
    #[serde(default)]
    pub confirmed: f64,
}

/// The stage's place's kind (a shared place said as that place, a shared
/// first with a line of its own that falls back to first's).
pub fn stage_place_kind(place: u16, shared: bool) -> &'static str {
    kinds::battle_kind(Battle::stage_place(place, shared))
}

/// The match's place's kind, on its final stage.
pub fn match_place_kind(place: u16, shared: bool) -> &'static str {
    kinds::battle_kind(Battle::match_place(place, shared))
}

/// The change in the standings' kind, where there is one: none on the
/// match's first stage (no place before it) or where unchanged.
pub fn standings_kind(before: Option<u16>, after: u16) -> Option<&'static str> {
    Battle::standings(before, after).map(kinds::battle_kind)
}

/// A mark's line (`every_shock_dodged`: `battle mark every shock dodged`).
pub fn mark_line(mark: &str) -> String {
    format!("battle mark {}", mark.replace('_', " "))
}

/// The lamp's own line, where the lamp has one: Failed and Clear none
/// (the end line says them), Absolute Dito none (the grade's line says
/// it, one line for the top lamp and the top grade).
pub fn lamp_line(lamp: &str) -> Option<String> {
    Lamp::of_word(lamp).map(|l| Line::Lamp(l).folder())
}

/// Whether a lamp is a full combo (Absolute Dito too): the play's end
/// says a full combo's line for it today.
pub fn lamp_is_full_combo(lamp: &str) -> bool {
    matches!(
        lamp,
        "full_combo"
            | "great_flag"
            | "glorious_full_combo"
            | "glorious_flag"
            | "amazing_full_combo"
            | "absolute_dito"
    )
}

/// The grade's line by DDI's own letters (round AV5), `evaluation e`
/// after a fail.
pub fn grade_line(grade: Option<&str>, lamp: &str) -> Option<String> {
    if lamp == "failed" {
        return Some("evaluation e".into());
    }
    let g = grade?;
    Some(if g == "Absolute Dito" {
        "evaluation grade absolute".into()
    } else {
        format!("evaluation grade {}", g.to_lowercase())
    })
}

/// The results' lines a landing raises from a play's facts, in order.
/// With the lamp at the play's end (O21, decided 2026-12-15) no lamp
/// line: the grade's, then first clear or new record, then near the next
/// letter where it applies (decided 2026-12-16: no longer at most one of
/// the three), then the cheer. (O21's earlier proposals, which the study
/// could still select, left with its switch in round EA, B3.)
pub fn says_of(facts: &Facts, grade: Option<&str>) -> Vec<Say> {
    let say = |kind: &str, line: Option<String>| Say {
        kind: kind.into(),
        line,
    };
    let mut out = Vec::new();
    if let Some(l) = grade_line(grade, &facts.lamp) {
        out.push(say("grade", Some(l)));
    }
    if facts.lamp == "failed" {
        return out;
    }
    if facts.first_clear {
        out.push(say("first_clear", None));
    } else if facts.new_record {
        out.push(say("new_record", None));
    } else if facts.near_next {
        out.push(say("near_next", None));
    }
    // Decided 2026-12-16: near next follows the record line too.
    if facts.near_next && (facts.first_clear || facts.new_record) {
        out.push(say("near_next", None));
    }
    // The cheer from SS up (today's: aa or better).
    if matches!(grade, Some("SS" | "SSS" | "Absolute Dito")) {
        out.push(say("cheer", None));
    }
    out
}

/// The play's end line read from its lamp, with the lamp at the play's
/// end (O21, decided 2026-12-15), as kinds and their lines: failed; the
/// lamp's line alone (decided 2026-12-16; cleared its last fallback);
/// cleared for a plain Clear and for Absolute Dito (decided 2026-12-16).
/// In a battle stage (`stage`), the play's highest mark in place of
/// cleared where it has one (decided 2026-12-16).
pub fn end_of(facts: &Facts, stage: bool) -> Vec<(&'static str, Option<String>)> {
    // A mark's rank is its number (`BattleMark::ALL`'s order); a word
    // that names none, last.
    let rank = |m: &&String| BattleMark::of_word(m).map_or(usize::MAX, |b| b as usize);
    let plain = || match facts.marks.iter().min_by_key(rank) {
        Some(m) if stage => ("end_mark", Some(mark_line(m))),
        _ => ("cleared", None),
    };
    match facts.lamp.as_str() {
        "failed" => vec![("failed", None)],
        "absolute_dito" => vec![plain()],
        lamp => vec![match lamp_line(lamp) {
            Some(l) => ("end_lamp", Some(l)),
            None => plain(),
        }],
    }
}

/// The facts of a scenario's results, where it tells them from a play's
/// facts.
fn facts_of(s: &Scenario) -> Option<&Facts> {
    s.happenings.iter().find_map(|h| match h {
        Happening::ResultsOpen { facts, .. } => facts.as_ref(),
        _ => None,
    })
}

/// A results line raised as the grade lands.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Say {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
}

/// A stage's battle line at its results.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StageSay {
    pub event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// When the room confirmed the stage, seconds after the results
    /// opened.
    #[serde(default)]
    pub confirmed: f64,
}

impl Happening {
    pub fn at(&self) -> f64 {
        match self {
            Happening::Hit { at, .. }
            | Happening::Miss { at, .. }
            | Happening::LifeLost { at, .. }
            | Happening::FirstNote { at }
            | Happening::Danger { at }
            | Happening::Safe { at }
            | Happening::Quit { at }
            | Happening::Restart { at }
            | Happening::Landed { at }
            | Happening::ResultsOpen { at, .. }
            | Happening::Comment { at, .. }
            | Happening::Evaluation { at, .. }
            | Happening::Trend { at, .. }
            | Happening::SpotClean { at, .. }
            | Happening::SpotAhead { at, .. }
            | Happening::Life { at, .. }
            | Happening::Notes { at, .. }
            | Happening::Opening { at, .. }
            | Happening::PlayEnd { at, .. }
            | Happening::Battle { at, .. }
            | Happening::Results { at, .. }
            | Happening::Select { at, .. } => *at,
        }
    }
}

/// Which rule a [`Happening::Trend`] is read against an expectation by
/// (round E4, every number proposed).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrendRule {
    /// The expectation by part, its bands as wide as the trend's spread
    /// (`evaluation-by-part-v0`, the core's defaults).
    #[default]
    ByPart,
    /// Round S5c's rule rebuilt for comparison (`evaluation-expected-v0`):
    /// one number for the whole song (the shape left out) and fixed bands
    /// of 3, 2 and 5 points (no spread), [`v0_rule`].
    V0,
    /// Round E5a's hybrid (`evaluation-hybrid-v0`): the expectation by
    /// part, the fixed bands' praise kept where it says Even.
    Hybrid,
}

/// Round S5c's rule as a variant of the core's ([`TrendRule::V0`]): the
/// bands' floors alone, no spread read.
pub fn v0_rule() -> ddi_voice_director::ByPart {
    ddi_voice_director::ByPart {
        k: 0.0,
        ..ddi_voice_director::ByPart::default()
    }
}

/// What a [`Happening::Trend`]'s bars are read against (round E4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct TrendAgainst {
    /// The player's own usual on the chart, a share of the most points.
    pub usual: f64,
    /// What is expected of each bar from bar 0 (its points, its most, the
    /// trend's spread there as a share); none: flat.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<ddi_voice_director::PartExpected>,
    #[serde(default)]
    pub rule: TrendRule,
}

impl TrendAgainst {
    /// The core's reading of it.
    pub fn against(&self) -> ddi_voice_director::Against {
        use ddi_voice_director::{Against, Bands, ByPart, Expectation};
        let expectation = || Expectation {
            usual: self.usual,
            parts: self.parts.clone(),
        };
        match self.rule {
            TrendRule::ByPart => Against::ByPart {
                rule: ByPart::default(),
                expectation: expectation(),
            },
            TrendRule::V0 => Against::ByPart {
                rule: v0_rule(),
                expectation: Expectation::flat(self.usual),
            },
            TrendRule::Hybrid => Against::Hybrid {
                rule: ByPart::default(),
                bands: Bands::default(),
                expectation: expectation(),
            },
        }
    }
}

/// What the core's evaluation came to over a [`Happening::Trend`]'s bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Evaluated {
    /// The form moved (its phase).
    Form(f64, ddi_voice_director::Form),
    /// The settled form changed: its remark.
    Settled(f64, ddi_voice_director::Form),
    /// The remarks wait (the last bar disagrees with the form), or no
    /// longer.
    Waits(f64, bool),
}

/// The core's evaluation of a trend's bars, `every` seconds from `at`,
/// each bar's share of the most points, against `against` where given
/// (else the fixed bands).
pub fn evaluated(
    at: f64,
    every: f64,
    shares: &[Option<f64>],
    against: Option<&TrendAgainst>,
) -> Vec<Evaluated> {
    use ddi_voice_director::{Against, Evaluation, EvaluationWatch, Judged};
    let rule = Evaluation::default();
    let against = against.map_or_else(|| Against::Fixed(rule.bands.clone()), |a| a.against());
    let mut w = EvaluationWatch::against(&rule, against);
    let mut out = Vec::new();
    let (mut form, mut settled, mut waits) = (None, None, false);
    for (k, share) in shares.iter().enumerate() {
        let start = at + k as f64 * every;
        if let Some(share) = share {
            w.judged(&Judged {
                at: start,
                bar: k as i64,
                points: (share * 1000.0).round() as i64,
                most: 1000,
            });
        }
        let end = start + every;
        w.close_before(k as i64 + 1, end);
        if w.form() != form {
            form = w.form();
            out.extend(form.map(|f| Evaluated::Form(end, f)));
        }
        if w.unsettled() != waits {
            waits = w.unsettled();
            out.push(Evaluated::Waits(end, waits));
        }
        if w.settled().is_some() && w.settled() != settled {
            out.extend(w.settled().map(|f| Evaluated::Settled(end, f)));
        }
        settled = w.settled().or(settled);
    }
    out
}

/// A combo whose break is told is longer than this (the game's `COMBO_BROKEN_AT`,
/// today's: from more than 50 to less than 50).
pub const COMBO_BROKEN_ABOVE: u32 = 50;

fn moment(at: f64, kind: &str, source: usize) -> Moment {
    Moment {
        at,
        kind: kind.to_string(),
        line: None,
        subject: None,
        until: None,
        source: Some(source),
        place: None,
        facts: Default::default(),
    }
}

/// When a stage's points come in and its rows begin to slide, by its
/// reorder (`ddi_ui::screens::results_reorder`): once the grade has landed
/// and the room has confirmed the stage, the later, then the theme's
/// `Standing.*` times; at its end at once where a press skipped the
/// reveal, under reduced motion, or where nothing was revealed.
pub fn reorder(shown: &Shown, st: &Standing) -> (f64, f64) {
    use crate::reveal::STANDING;
    let from = shown.landed.max(shown.opened + st.confirmed.max(0.0));
    if shown.skipped || shown.reduced || shown.none_because.is_some() {
        (from, from)
    } else {
        (from + STANDING.points(), from + STANDING.rows())
    }
}

/// The reveal of a results opening (none for any other happening).
pub fn revealed(h: &Happening) -> Option<Shown> {
    let Happening::ResultsOpen {
        at,
        grade,
        ruleset,
        reveal,
        skip,
        covered,
        ..
    } = h
    else {
        return None;
    };
    let ladder = crate::reveal::ladder(ruleset.as_deref().unwrap_or("ddi")).unwrap_or(&[]);
    Some(crate::reveal::shown(
        *at,
        ladder,
        grade.as_deref(),
        *reveal,
        *skip,
        *covered,
    ))
}

/// The moments a scenario's happenings raise, in order, under `rules`
/// (read here for the spacing's markers).
pub fn moments(s: &Scenario, rules: &Rules) -> Vec<Moment> {
    let mut out = spacing_markers(s, rules);
    // With the lamp at the play's end, the end's lines are read from the
    // lamp, at the first `play_end`, where the scenario tells its results
    // from a play's facts; else the scenario's own (today's, by
    // StepMania's full combo rule).
    let lamp_end = facts_of(s);
    let mut ended = false;
    let mut stretches = ddi_voice_director::Stretches::default();
    for (i, h) in s.happenings.iter().enumerate() {
        match h {
            Happening::Hit { at, combo } => {
                if *combo > 0 && combo.is_multiple_of(100) {
                    out.push(Moment {
                        line: Some(format!("gameplay {combo} combo")),
                        // What a pack's `when` reads as the game tells it
                        // (round S7a): the count.
                        facts: Told {
                            combo: Some(*combo),
                            ..Told::default()
                        },
                        ..moment(*at, "milestone", i)
                    });
                }
            }
            Happening::Miss { at, combo } => {
                let subject = Some(i as u32);
                // The combo it broke at, as the game tells it (round S7a).
                let facts = Told {
                    combo: Some(*combo),
                    broke_at: (*combo > 0).then_some(*combo),
                    ..Told::default()
                };
                if *combo > COMBO_BROKEN_ABOVE {
                    out.push(Moment {
                        subject,
                        facts,
                        ..moment(*at, "combo_broken", i)
                    });
                }
                out.push(Moment {
                    subject,
                    facts,
                    ..moment(*at, "mistake", i)
                });
            }
            Happening::LifeLost { at, left } => {
                let kind = if *left == 1 { "last_life" } else { "life_lost" };
                out.push(moment(*at, kind, i));
            }
            Happening::FirstNote { .. }
            | Happening::Danger { .. }
            | Happening::Safe { .. }
            | Happening::Life { .. }
            | Happening::Notes { .. }
            | Happening::Landed { .. } => {}
            Happening::SpotAhead { at, spot } => out.push(Moment {
                until: Some(*spot),
                ..moment(*at, "spot_ahead", i)
            }),
            Happening::Quit { at } => out.push(moment(*at, "stop", i)),
            Happening::Restart { at } => {
                out.push(moment(*at, "stop", i));
                out.push(moment(*at, "restart", i));
            }
            Happening::Comment { at, which } => {
                let kind = match which.as_str() {
                    "danger" => "danger".to_string(),
                    "oni" => "oni".to_string(),
                    w => format!("comment_{w}"),
                };
                out.push(moment(*at, &kind, i));
            }
            Happening::Evaluation { at, state } => {
                // A state the evaluation came to: its stretch numbered as
                // the game's watch numbers them (round S9), the subject
                // of a remark said once a stretch (Rough's).
                let kind = format!("remark_{state}");
                let stretch = ddi_voice_director::Form::ALL
                    .into_iter()
                    .find(|f| f.kind() == kind)
                    .map(|f| stretches.settled(f));
                let once = rules
                    .kind(&kind)
                    .is_some_and(|k| k.has(ddi_voice_director::Tag::OnceAStretch));
                out.push(Moment {
                    subject: stretch.filter(|_| once),
                    ..moment(*at, &kind, i)
                })
            }
            Happening::Trend {
                at,
                every,
                shares,
                against,
            } => {
                for e in evaluated(*at, *every, shares, against.as_ref()) {
                    match e {
                        Evaluated::Settled(t, f) => {
                            let stretch = stretches.settled(f);
                            let once = rules
                                .kind(f.kind())
                                .is_some_and(|k| k.has(ddi_voice_director::Tag::OnceAStretch));
                            out.push(Moment {
                                subject: once.then_some(stretch),
                                ..moment(t, f.kind(), i)
                            });
                        }
                        Evaluated::Waits(t, waits) => out.push(Moment {
                            until: waits.then_some(t),
                            ..moment(t, "remarks_wait", i)
                        }),
                        Evaluated::Form(..) => {}
                    }
                }
            }
            Happening::SpotClean { at, first } => {
                let kind = if *first {
                    "spot_clean_first"
                } else {
                    "spot_clean"
                };
                out.push(moment(*at, kind, i));
            }
            Happening::Opening { at, which } => out.push(moment(*at, which, i)),
            Happening::PlayEnd { at, outcome, line } => {
                if let Some(f) = lamp_end {
                    if !std::mem::replace(&mut ended, true) {
                        for (kind, line) in end_of(f, s.place == Place::Stage) {
                            out.push(Moment {
                                line,
                                ..moment(*at, kind, i)
                            });
                        }
                    }
                    continue;
                }
                out.push(Moment {
                    line: line.clone(),
                    ..moment(*at, outcome, i)
                })
            }
            Happening::Battle {
                at,
                event,
                until,
                line,
            } => out.push(Moment {
                until: *until,
                line: line.clone(),
                ..moment(*at, event, i)
            }),
            Happening::Results { at, kind, line } => out.push(Moment {
                line: line.clone(),
                ..moment(*at, kind, i)
            }),
            Happening::Select { at, which } => out.push(moment(*at, which, i)),
            Happening::ResultsOpen {
                says,
                stage,
                standing,
                place,
                facts,
                grade,
                ..
            } => {
                let derived;
                let says = match (facts, standing) {
                    // A battle stage's (decided 2026-12-16): the grade's
                    // line alone as it lands; its place and the standings
                    // follow as the reorder shows them.
                    (_, Some(_)) => {
                        let lamp = facts.as_ref().map_or("clear", |f| f.lamp.as_str());
                        derived = grade_line(grade.as_deref(), lamp)
                            .map(|l| Say {
                                kind: "stage_grade".into(),
                                line: Some(l),
                            })
                            .into_iter()
                            .collect::<Vec<_>>();
                        &derived
                    }
                    (Some(f), None) => {
                        derived = says_of(f, grade.as_deref());
                        &derived
                    }
                    (None, None) => says,
                };
                let Some(shown) = revealed(h) else { continue };
                // A stage's results stay in the stage's place (with a
                // standing, decided 2026-12-16), else the results'.
                let to = Some(place.unwrap_or(if standing.is_some() {
                    Place::Stage
                } else {
                    Place::Results
                }));
                // The voice goes on to the results as the grade lands,
                // with the first of the lines raised then.
                let mut first = true;
                let mut place_once =
                    || std::mem::replace(&mut first, false).then_some(to).flatten();
                // D3: the press that landed it; D4: Settings over it.
                if shown.skipped {
                    out.push(Moment {
                        place: place_once(),
                        ..moment(shown.landed, "skip", i)
                    });
                }
                let covered = shown.covered.filter(|&c| c <= shown.landed);
                if let Some(c) = covered {
                    out.push(Moment {
                        place: place_once(),
                        ..moment(c, "covered", i)
                    });
                }
                for say in says {
                    out.push(Moment {
                        line: say.line.clone(),
                        place: place_once(),
                        ..moment(shown.landed, &say.kind, i)
                    });
                }
                if let Some(st) = stage {
                    let at = shown.landed.max(shown.opened + st.confirmed);
                    out.push(Moment {
                        line: st.line.clone(),
                        place: place_once(),
                        ..moment(at, &st.event, i)
                    });
                }
                if let Some(st) = standing {
                    let (points, rows) = reorder(&shown, st);
                    out.push(Moment {
                        place: place_once(),
                        ..moment(points, stage_place_kind(st.place, st.shared), i)
                    });
                    let change = if st.final_stage {
                        Some(match_place_kind(st.after, st.after_shared))
                    } else {
                        standings_kind(st.before, st.after)
                    };
                    if let Some(k) = change {
                        out.push(Moment {
                            place: place_once(),
                            ..moment(rows, k, i)
                        });
                    }
                }
                if let Some(c) = shown.covered.filter(|&c| c > shown.landed) {
                    out.push(Moment {
                        place: place_once(),
                        ..moment(c, "covered", i)
                    });
                }
            }
        }
    }
    // O12: the comebacks the scenario's life gauge comes to, each from
    // the life happening that began its recovery's last count.
    if let Some(g) = gauge(s, rules) {
        for &at in &g.found.comebacks {
            let source = s
                .happenings
                .iter()
                .enumerate()
                .filter(|(_, h)| matches!(h, Happening::Life { .. }) && h.at() <= at)
                .map(|(i, _)| i)
                .next_back()
                .unwrap_or(0);
            out.push(moment(at, "comeback", source));
        }
    }
    out
}

/// What a scenario's life gauge comes to (O12), for the page to draw:
/// none where it has no life happening.
#[derive(Clone, Debug, Serialize)]
pub struct GaugeView {
    pub gauge: Gauge,
    /// The life from each time on.
    pub life: Vec<(f64, f64)>,
    /// What the rule found: the near fails, the comebacks, and the spans
    /// in which notes are coming.
    #[serde(flatten)]
    pub found: ddi_voice_director::Comebacks,
    /// The recovery's line (the rules' `comeback.above`).
    pub above: f64,
}

/// The notes of the scenario's `notes` happenings, in order.
fn notes_of(s: &Scenario) -> Vec<f64> {
    let mut notes = Vec::new();
    for h in &s.happenings {
        if let Happening::Notes { at, to, every } = h
            && *every > 0.0
        {
            let n = ((to - at) / every + 1e-9).floor().max(0.0) as usize;
            notes.extend((0..=n.min(100_000)).map(|k| at + k as f64 * every));
        }
    }
    notes
}

/// The spacing's markers (round S2d) as the game raises them, for a play
/// with remarks (comments, evaluations): at its first happening, when its
/// remarks may begin, those about failing too (from its `notes`
/// happenings; none without them), and the play's end expected (its
/// first `play_end`); the next milestone expected, the next hundred the
/// combo comes to with no miss before it, at the first happening, each
/// milestone and each miss (none: no longer one expected). The game
/// expects the next count its pack has a sound for; the study's model
/// raises the hundreds alone.
fn spacing_markers(s: &Scenario, rules: &Rules) -> Vec<Moment> {
    let remarks = s.happenings.iter().any(|h| {
        matches!(
            h,
            Happening::Comment { .. } | Happening::Evaluation { .. } | Happening::Trend { .. }
        )
    });
    if s.place != Place::Play || !remarks {
        return Vec::new();
    }
    let Some((first, t0)) = s
        .happenings
        .iter()
        .enumerate()
        .map(|(i, h)| (i, h.at()))
        .min_by(|a, b| a.1.total_cmp(&b.1))
    else {
        return Vec::new();
    };
    let marker = |at: f64, kind: &str, source: usize, until: Option<f64>| {
        let subject = (kind == "expected").then_some(ddi_voice_director::EXPECTED_MILESTONE);
        Moment {
            source: Some(source),
            ..Moment::marker(kind, at, until, None, subject)
        }
    };
    let mut out = Vec::new();
    let notes = notes_of(s);
    let space = &rules.spacing;
    let break_after = rules.comeback.break_after;
    for (kind, start) in [
        ("remarks_open", &space.start),
        ("danger_open", &space.danger.start),
    ] {
        if !notes.is_empty() {
            let open = ddi_voice_director::opens(start, break_after, &notes);
            // Never (too few notes): past the scenario's end.
            let never = s.happenings.iter().map(Happening::at).fold(t0, f64::max) + 86_400.0;
            out.push(marker(t0, kind, first, Some(open.unwrap_or(never))));
        }
    }
    if let Some((i, at)) = s.happenings.iter().enumerate().find_map(|(i, h)| match h {
        Happening::PlayEnd { at, .. } => Some((i, *at)),
        _ => None,
    }) {
        out.push(Moment {
            subject: Some(ddi_voice_director::EXPECTED_END),
            line: Some(Line::Cleared.folder()),
            ..marker(t0, "expected", i, Some(at))
        });
    }
    // The next milestone from happening `from` on: none past a miss.
    let next = |from: usize| -> Option<(f64, u32)> {
        s.happenings[from..].iter().find_map(|h| match h {
            Happening::Miss { .. } => Some(None),
            Happening::Hit { at, combo } if *combo > 0 && combo.is_multiple_of(100) => {
                Some(Some((*at, *combo)))
            }
            _ => None,
        })?
    };
    let mut last = None;
    let mut expect = |out: &mut Vec<Moment>, at: f64, source: usize, from: usize| {
        let n = next(from);
        if n != last {
            last = n;
            out.push(Moment {
                line: n.map(|(_, c)| format!("gameplay {c} combo")),
                ..marker(at, "expected", source, n.map(|(at, _)| at))
            });
        }
    };
    expect(&mut out, t0, first, 0);
    for (i, h) in s.happenings.iter().enumerate() {
        match h {
            Happening::Hit { at, combo } if *combo > 0 && combo.is_multiple_of(100) => {
                expect(&mut out, *at, i, i + 1)
            }
            Happening::Miss { at, .. } => expect(&mut out, *at, i, i + 1),
            _ => {}
        }
    }
    out
}

/// The scenario's gauge read by the comeback's rule, where it has life.
pub fn gauge(s: &Scenario, rules: &Rules) -> Option<GaugeView> {
    let mut life: Vec<(f64, f64)> = Vec::new();
    for h in &s.happenings {
        if let Happening::Life { at, life: l } = h {
            life.push((*at, *l));
        }
    }
    let notes = notes_of(s);
    if life.is_empty() {
        return None;
    }
    life.sort_by(|a, b| a.0.total_cmp(&b.0));
    let gauge = s.gauge.clone().unwrap_or_default();
    let found = ddi_voice_director::comebacks(&rules.comeback, &gauge, &life, &notes);
    Some(GaugeView {
        gauge,
        life,
        found,
        above: rules.comeback.above,
    })
}

/// `pack` with the lines `s` assumes added where it lacks them, and their
/// ids.
pub fn with_assumed(s: &Scenario, pack: &Pack) -> (Pack, Vec<String>) {
    let mut pack = pack.clone();
    pack.lines.retain(|l| !s.lacks.contains(&l.id));
    let mut added = Vec::new();
    for l in &s.assumes {
        if !pack.lines.iter().any(|p| p.id == l.id) {
            pack.lines.push(l.clone());
            added.push(l.id.clone());
        }
    }
    for m in &s.marks {
        if let Some(l) = pack.lines.iter_mut().find(|l| l.id == m.line) {
            if m.class.is_some() {
                l.class = m.class;
            }
            if let Some(takes) = &m.takes {
                l.takes = takes.clone();
            }
            if m.neutral {
                l.takes
                    .iter_mut()
                    .for_each(|t| t.sense = Some(Sense::Neutral));
            }
            if m.sense.is_some() {
                l.takes.iter_mut().for_each(|t| t.sense = m.sense);
            }
        }
    }
    (pack, added)
}

/// The play's phase from a time on, in one region (see
/// `ddi_voice_director::plays`).
#[derive(Clone, Debug, Serialize)]
pub struct PhaseAt {
    pub at: f64,
    pub region: &'static str,
    pub phase: String,
}

/// The phases a scenario's happenings take the play through.
pub fn phases(s: &Scenario) -> Vec<PhaseAt> {
    let play = |at: f64, phase: &str| PhaseAt {
        at,
        region: "play",
        phase: phase.to_string(),
    };
    let opens = s
        .happenings
        .iter()
        .any(|h| matches!(h, Happening::ResultsOpen { .. }));
    let first = match s.place {
        Place::Results if opens => PhaseAt {
            at: s.from,
            region: "results",
            phase: "opening".into(),
        },
        Place::Results => PhaseAt {
            at: s.from,
            region: "results",
            phase: "reveal".into(),
        },
        Place::Select => PhaseAt {
            at: s.from,
            region: "select",
            phase: "arrived".into(),
        },
        Place::Calibration => play(s.from, "testing"),
        _ => play(s.from, "before"),
    };
    let mut out = vec![first];
    // Life falling below the gauge's danger line is the danger phase.
    let danger = s
        .gauge
        .as_ref()
        .map_or(Some(0.2), |g| g.danger)
        .unwrap_or(f64::NEG_INFINITY);
    let mut order: Vec<&Happening> = s.happenings.iter().collect();
    order.sort_by(|a, b| a.at().total_cmp(&b.at()));
    for h in order {
        let at = h.at();
        let next = match h {
            Happening::FirstNote { .. } => Some(play(at, "playing")),
            Happening::Danger { .. } => Some(play(at, "danger")),
            Happening::Safe { .. } => Some(play(at, "playing")),
            Happening::Life { life, .. } => {
                Some(play(at, if *life < danger { "danger" } else { "playing" }))
            }
            Happening::LifeLost { left: 1, .. } => Some(play(at, "last_life")),
            Happening::Quit { .. } => Some(play(at, "quit")),
            Happening::Restart { .. } => Some(play(at, "before")),
            Happening::PlayEnd { outcome, .. } => Some(play(
                at,
                if outcome == "failed" {
                    "failed"
                } else {
                    "cleared"
                },
            )),
            Happening::Battle { event, .. } if event == "eliminated" => Some(play(at, "out")),
            Happening::Battle { event, .. }
                if event.starts_with("stage_") || event.starts_with("match_") =>
            {
                (event != "stage_begin" && event != "match_begin").then(|| play(at, "decided"))
            }
            Happening::Evaluation { state, .. } => Some(PhaseAt {
                at,
                region: "evaluation",
                phase: format!("eval_{state}"),
            }),
            Happening::Trend {
                at,
                every,
                shares,
                against,
            } => {
                for e in evaluated(*at, *every, shares, against.as_ref()) {
                    if let Evaluated::Form(t, f) = e {
                        push(
                            &mut out,
                            PhaseAt {
                                at: t,
                                region: "evaluation",
                                phase: format!("eval_{}", &f.kind()["remark_".len()..]),
                            },
                        );
                    }
                }
                None
            }
            Happening::Landed { .. } => Some(PhaseAt {
                at,
                region: "results",
                phase: "landed".into(),
            }),
            Happening::ResultsOpen { .. } => {
                // The results' own phases and the wheel's, in a lane of
                // its own.
                if let Some(shown) = revealed(h) {
                    let mut more = Vec::new();
                    if shown.none_because.is_none() {
                        more.push(PhaseAt {
                            at,
                            region: "results",
                            phase: "reveal".into(),
                        });
                    }
                    more.extend(shown.wheel.iter().map(|(t, name)| PhaseAt {
                        at: *t,
                        region: "wheel",
                        phase: name.clone(),
                    }));
                    more.push(PhaseAt {
                        at: shown.landed,
                        region: "results",
                        phase: "landed".into(),
                    });
                    if let Happening::ResultsOpen {
                        standing: Some(st), ..
                    } = h
                    {
                        let (points, rows) = reorder(&shown, st);
                        if points == rows {
                            more.push(PhaseAt {
                                at: points,
                                region: "standings",
                                phase: "at rest at once".into(),
                            });
                        } else {
                            let rest = rows + crate::reveal::STANDING.slide;
                            for (at, phase) in [
                                (points, "points come in"),
                                (rows, "rows slide"),
                                (rest, "at rest"),
                            ] {
                                more.push(PhaseAt {
                                    at,
                                    region: "standings",
                                    phase: phase.into(),
                                });
                            }
                        }
                    }
                    for p in more {
                        push(&mut out, p);
                    }
                }
                None
            }
            Happening::Select { which, .. } => Some(PhaseAt {
                at,
                region: "select",
                phase: if which == "intro" {
                    "arrived"
                } else {
                    "started"
                }
                .into(),
            }),
            _ => None,
        };
        if let Some(p) = next {
            push(&mut out, p);
        }
    }
    out
}

/// A phase from a time on, where it changes its region's.
fn push(out: &mut Vec<PhaseAt>, p: PhaseAt) {
    let same = out
        .iter()
        .rev()
        .find(|q| q.region == p.region)
        .is_some_and(|q| q.phase == p.phase);
    if !same {
        out.push(p);
    }
}
