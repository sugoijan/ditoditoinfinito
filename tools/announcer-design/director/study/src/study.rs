//! Scripted scenarios for the study, and the thin piece that turns their
//! happenings into the director's moments. FOR THE STUDY ONLY: these are
//! not plays, and this is not how the game will make moments (the
//! evaluation, trouble spots and the player model come from real plays in
//! later steps of the build order).

use crate::reveal::{How, Shown, Skip};
use ddi_voice_director::{Class, Moment, Pack, PackLine, Place};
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
    /// Its takes marked as not praise (O3).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub neutral: bool,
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
        /// A room's stage's battle line: raised as the grade lands, or
        /// once the room confirms the stage where that is later.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        stage: Option<StageSay>,
        /// The place the voice goes on to: the results (a stage's results
        /// stay in the stage's place: the core has no place for them).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<Place>,
    },
    /// Today's comment, as today's announcer would raise it (hot, good,
    /// danger or oni).
    Comment { at: f64, which: String },
    /// The draft's hidden evaluation came to a state (rough, even,
    /// strong, on_fire): its remark.
    Evaluation { at: f64, state: String },
    /// A trouble spot ended clean (C3).
    SpotClean {
        at: f64,
        #[serde(default)]
        first: bool,
    },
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
            | Happening::SpotClean { at, .. }
            | Happening::Opening { at, .. }
            | Happening::PlayEnd { at, .. }
            | Happening::Battle { at, .. }
            | Happening::Results { at, .. }
            | Happening::Select { at, .. } => *at,
        }
    }
}

/// A combo whose break is told is longer than this (`COMBO_STOPPED_AT`,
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

/// The moments a scenario's happenings raise, in order.
pub fn moments(s: &Scenario) -> Vec<Moment> {
    let mut out = Vec::new();
    for (i, h) in s.happenings.iter().enumerate() {
        match h {
            Happening::Hit { at, combo } => {
                if *combo > 0 && combo.is_multiple_of(100) {
                    out.push(Moment {
                        line: Some(format!("gameplay {combo} combo")),
                        ..moment(*at, "milestone", i)
                    });
                }
            }
            Happening::Miss { at, combo } => {
                let subject = Some(i as u32);
                if *combo > COMBO_BROKEN_ABOVE {
                    out.push(Moment {
                        subject,
                        ..moment(*at, "combo_broken", i)
                    });
                }
                out.push(Moment {
                    subject,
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
            | Happening::Landed { .. } => {}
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
                out.push(moment(*at, &format!("remark_{state}"), i))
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
            Happening::PlayEnd { at, outcome, line } => out.push(Moment {
                line: line.clone(),
                ..moment(*at, outcome, i)
            }),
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
                says, stage, place, ..
            } => {
                let Some(shown) = revealed(h) else { continue };
                let to = Some(place.unwrap_or(Place::Results));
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
                if let Some(c) = shown.covered.filter(|&c| c > shown.landed) {
                    out.push(Moment {
                        place: place_once(),
                        ..moment(c, "covered", i)
                    });
                }
            }
        }
    }
    out
}

/// `pack` with the lines `s` assumes added where it lacks them, and their
/// ids.
pub fn with_assumed(s: &Scenario, pack: &Pack) -> (Pack, Vec<String>) {
    let mut pack = pack.clone();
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
                l.takes.iter_mut().for_each(|t| t.neutral = true);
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
    let mut order: Vec<&Happening> = s.happenings.iter().collect();
    order.sort_by(|a, b| a.at().total_cmp(&b.at()));
    for h in order {
        let at = h.at();
        let next = match h {
            Happening::FirstNote { .. } => Some(play(at, "playing")),
            Happening::Danger { .. } => Some(play(at, "danger")),
            Happening::Safe { .. } => Some(play(at, "playing")),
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
