//! The trace's own words for each entry: what was decided and why. The
//! study page shows these as they are; it writes no reason of its own.
//! Since round EA (B4) the game's trace says these too
//! ([`sentences`], each entry and line named as its caller names them):
//! one set of words for both.

use crate::rules::{Class, Sense, Shape, Tag};
use crate::{CutRule, Entry, Hold, Place, Reason, Step};

/// How the words name what an entry's steps point at: another entry of
/// the trace, its class, and a line by its folder.
pub trait Names {
    /// Entry `id`: its number and kind (`#3 attack_incoming`).
    fn entry(&self, id: usize) -> String;
    /// Entry `id`'s class's name (`unknown` where it has none).
    fn class(&self, id: usize) -> &'static str;
    /// A line by its folder, quoted.
    fn line(&self, folder: &str) -> String {
        format!("{folder:?}")
    }
    /// The sound a line was said with, where its words name it (the
    /// game's: the shell's sound; the study's: none).
    fn sound(&self, _sound: usize) -> Option<String> {
        None
    }
}

/// What the words read of an entry: its kind's tags (what the words tell
/// it by, never its id, round EA, B5: none for a kind the rules do not
/// know), its class, its window's end, its line after fallbacks and its
/// steps.
pub struct About<'a> {
    pub tags: &'a [Tag],
    pub class: Option<Class>,
    pub until: Option<f64>,
    pub line: Option<&'a str>,
    pub steps: &'a [Step],
}

/// The core's own trace, numbered from 0, each entry at its index.
struct Trace<'a>(&'a [Entry]);

impl Names for Trace<'_> {
    fn entry(&self, id: usize) -> String {
        match self.0.get(id) {
            Some(e) => format!("#{id} {}", e.kind),
            None => format!("#{id}"),
        }
    }

    fn class(&self, id: usize) -> &'static str {
        self.0
            .get(id)
            .and_then(|e| e.class)
            .map_or("unknown", Class::name)
    }
}

fn place(p: Place) -> &'static str {
    p.name()
}

fn sense(s: Sense) -> &'static str {
    s.name()
}

pub(crate) fn words(e: &Entry, trace: &[Entry], at: Place, rules: &crate::Rules) -> Vec<String> {
    let about = About {
        tags: rules.kind(&e.kind).map_or(&[], |k| &k.tags),
        class: e.class,
        until: e.until,
        line: e.line.as_deref(),
        steps: &e.steps,
    };
    sentences(&about, &Trace(trace), at)
}

/// The words of `e`'s steps, one sentence each, decided at place `at`,
/// what they point at named by `names`.
pub fn sentences(e: &About, names: &dyn Names, at: Place) -> Vec<String> {
    let name = |id: usize| names.entry(id);
    let class = |id: usize| names.class(id);
    let mine = e.class.map_or("unknown", Class::name);
    let has = |t: Tag| e.tags.contains(&t);
    let mut out = Vec::new();
    for step in e.steps {
        out.push(match step {
            Step::Raised { answering } => format!(
                "Raised by the director: a mistake landed while {} (praise) was being said or just after.",
                name(*answering)
            ),
            Step::FellBack { wanted, said } => {
                format!(
                    "The pack has no {}; its fallback {} is said instead.",
                    names.line(wanted),
                    names.line(said)
                )
            }
            Step::Lowered { from, to } => format!(
                "The pack makes this line {} instead of {} (O16).",
                to.name(),
                from.name()
            ),
            Step::ClassRaised { from, to } => format!(
                "The pack makes this line {} instead of {} (O16, decided 2026-12-15: a pack may raise a line's class too; the studio warns of it).",
                to.name(),
                from.name()
            ),
            Step::SenseSet { from, to, take } => format!(
                "The pack gives {} the sense {} instead of {} (O3, decided 2026-12-15: any sense{}).",
                if *take { "this take" } else { "this line's takes" },
                sense(*to),
                sense(*from),
                if *to == Sense::Neutral && *from == Sense::Praise {
                    ""
                } else {
                    "; the studio warns of a sense other than a praise line's take made neutral"
                }
            ),
            Step::Waited { at, behind, until } => {
                let window = match until {
                    Some(u) => format!("still worth saying until {u:.2}"),
                    None => "with no limit".to_string(),
                };
                format!(
                    "At {at:.2}, {} ({}) was speaking: a new {mine} waits for its voiced end, {window}.",
                    name(*behind),
                    class(*behind)
                )
            }
            Step::Held { at, why, until } => {
                let because = match why {
                    Hold::Start { from } => format!(
                        "the play's remarks begin at {from:.2}, once enough notes have come (the spacing's start)"
                    ),
                    Hold::AfterLine { by, end } => format!(
                        "the last line said, {}, ended its voice at {end:.2} (the spacing's space after any line)",
                        name(*by)
                    ),
                    Hold::Between { by, at, changed } => format!(
                        "the last remark, {}, started at {at:.2}{} (the spacing between remarks)",
                        name(*by),
                        if *changed {
                            " in another state"
                        } else {
                            " in the same state"
                        }
                    ),
                    Hold::Ahead { line, at } => format!(
                        "{} is expected at {at:.2}, and its voice would end too close to it (the spacing ahead of a line expected)",
                        names.line(line)
                    ),
                    Hold::Unsettled { since } => format!(
                        "since {since:.2} the evaluation's last bar has not agreed with how it rates the play, so it waits until they agree"
                    ),
                    Hold::Quiet { until } => format!(
                        "the remarks keep quiet until {until:.2} (a trouble spot from its warning to its end)"
                    ),
                };
                if *until >= crate::UNSETTLED {
                    format!("At {at:.2} held back: {because}.")
                } else {
                    format!("At {at:.2} held back: {because}; looked at again at {until:.2}.")
                }
            }
            Step::Said {
                at,
                take,
                voiced_end,
                sound_end,
                sound,
            } => format!(
                "Said at {at:.2} (take {}{}): its voice to {voiced_end:.2}, its sound to {sound_end:.2}.",
                take + 1,
                names.sound(*sound).map_or(String::new(), |s| format!(", {s}"))
            ),
            Step::Cut {
                at,
                by,
                fade,
                shape,
                rule,
                next,
            } => {
                let why = match rule {
                    CutRule::Table => format!(
                        "the table cuts a {} line for a new {}",
                        mine,
                        class(*by)
                    ),
                    CutRule::HigherOrder => {
                        "a higher order in the same class cuts it".to_string()
                    }
                    CutRule::BattleOverMilestone => {
                        "a battle line cuts a milestone (O13 on)".to_string()
                    }
                    CutRule::CommentOverIntro => {
                        "song select's comment cuts the intro".to_string()
                    }
                    CutRule::Retort => {
                        "the retort cuts the praise it answers (O4: cuts)".to_string()
                    }
                    CutRule::Stop => "the play was quit or restarted".to_string(),
                    CutRule::Skip => "a press skipped the results' reveal (D3)".to_string(),
                    CutRule::Covered => "Settings opened over the results (D4)".to_string(),
                    CutRule::EndLine => "a results line came while the play's end line had more than O17's bound left to say (O17: cut)".to_string(),
                    CutRule::Replayed => {
                        "the kept play cut it there (its announcer log, said again)".to_string()
                    }
                };
                let shape = match shape {
                    Shape::Linear => "linear",
                    Shape::EqualPower => "equal-power",
                    Shape::Exponential => "exponential",
                };
                let gap = next - at - fade;
                let then = if matches!(rule, CutRule::Stop | CutRule::Skip | CutRule::Covered) {
                    String::new()
                } else if gap.abs() < 0.0005 {
                    "; the next line starts as the fade ends".to_string()
                } else if gap < 0.0 {
                    format!(
                        "; the next line starts at {next:.3}, over the fade's last {:.0} ms",
                        -gap * 1000.0
                    )
                } else {
                    format!(
                        "; the next line starts at {next:.3}, {:.0} ms after the fade",
                        gap * 1000.0
                    )
                };
                format!(
                    "Cut at {at:.2} by {}: {why}; faded over {:.0} ms ({shape}){then}.",
                    name(*by),
                    fade * 1000.0
                )
            }
            Step::Dropped { at: t, reason } => match reason {
                Reason::UnknownKind => format!("Dropped at {t:.2}: the rules have no such kind."),
                Reason::NotHere => format!(
                    "Dropped at {t:.2}: not told in {}{}.",
                    place(at),
                    if at == Place::Stage && has(Tag::Form) {
                        " (O15: the evaluation is off in a stage)"
                    } else if at == Place::Stage
                        && has(Tag::Evaluation)
                    {
                        " (O15: the hot and good comments are left out of a stage with the evaluation that takes them over)"
                    } else if at == Place::Stage && has(Tag::Comeback) {
                        " (O12: not in a battle stage for now)"
                    } else {
                        ""
                    }
                ),
                Reason::NoLine { tried } => format!(
                    "Dropped at {t:.2}: the pack has none of {}.",
                    tried
                        .iter()
                        .map(|l| names.line(l))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                Reason::Cooldown { family, until } => format!(
                    "Dropped at {t:.2}: its family {family:?} cools down until {until:.2}."
                ),
                Reason::Outranked { by, class: c } => format!(
                    "Dropped at {t:.2}: the table drops a new {mine} while a {} line speaks ({}).",
                    c.name(),
                    name(*by)
                ),
                Reason::WindowPassed {
                    until,
                    free_at,
                    behind,
                } => format!(
                    "Dropped at {t:.2}: the voice was held by {} until {free_at:.2}, past its window, which closed at {until:.2}.",
                    name(*behind)
                ),
                Reason::ToldBy { by } => format!(
                    "Told by {}: one mistake is told once.",
                    name(*by)
                ),
                Reason::Stopped { by } => format!(
                    "Dropped at {t:.2}: {} ended the play while it waited.",
                    name(*by)
                ),
                Reason::Skipped { by } => format!(
                    "Dropped at {t:.2}: {} skipped the reveal (D3); it was waiting, or the landing raised it and O18 leaves it out after a skip.",
                    name(*by)
                ),
                Reason::Silenced { by } => format!(
                    "Dropped at {t:.2}: Settings opened over the results ({}): nothing more is said there (D4).",
                    name(*by)
                ),
                Reason::BehindEndLine { by, left } => format!(
                    "Dropped at {t:.2}: the play's end line ({}) had {left:.2} s left to say, past O17's bound (O17: drop).",
                    name(*by)
                ),
                Reason::ResultsFull { most } => format!(
                    "Dropped at {t:.2}: {most} results lines of this landing were already said or waiting (O19 set to a cap; decided on 2026-12-15: none)."
                ),
                Reason::NoTime { by, voiced } => format!(
                    "Dropped at {t:.2}: its voice ({voiced:.2} s) could no longer end by {by:.2}, where it must have ended (O7: the warning before a trouble spot ends before the spot)."
                ),
                Reason::EndLineCut { by } => format!(
                    "Dropped at {t:.2}: {} cut the play's end line, and this end line waiting behind it went with it (O17: cut).",
                    name(*by)
                ),
                Reason::NotDecoded { tried } => format!(
                    "Dropped at {t:.2}: the pack has {}, its sounds not decoded yet.",
                    tried
                        .iter()
                        .map(|l| names.line(l))
                        .collect::<Vec<_>>()
                        .join(" or ")
                ),
                Reason::Late { until } => format!(
                    "Dropped at {t:.2}: its latest start, {until:.2}, had already passed (never said late)."
                ),
                Reason::NoRoom { start, by } => format!(
                    "Dropped at {t:.2}: no room before the first note: from {start:.2} it could not end by {by:.2}."
                ),
                Reason::DueOver { due } => format!(
                    "Dropped at {t:.2}: a battle line is due at {due:.2}, while it would still speak (a stage's play lines never speak over a step's line)."
                ),
                Reason::OutcomeTold { by: Some(by) } => format!(
                    "Dropped at {t:.2}: {} already said how the stage ended for the player.",
                    name(*by)
                ),
                Reason::OutcomeTold { by: None } => format!(
                    "Dropped at {t:.2}: the stage's results will say how it ended for the player."
                ),
                Reason::Replaced { by } => format!(
                    "Dropped at {t:.2}: held back by the spacing, it gave its place to {}, the state then.",
                    name(*by)
                ),
                Reason::HeldAtEnd { by } => format!(
                    "Dropped at {t:.2}: still held back by the spacing as the play ended ({}).",
                    name(*by)
                ),
                Reason::SaidThisStretch { by } => format!(
                    "Dropped at {t:.2}: already said this stretch, by {}: said once in each stretch of its form (2.14 item 28, decided 2026-12-18).",
                    name(*by)
                ),
                Reason::PraiseTaken { by } => format!(
                    "Dropped at {t:.2}: {} took the praise it waited to cut first; never said after it.",
                    name(*by)
                ),
                Reason::LeftOut { level } => {
                    format!("Dropped at {t:.2}: left out at {}.", level.name())
                }
            },
            Step::Aimed { end, before, beats } => {
                let kept = if (before - beats).abs() < 0.0005 {
                    String::new()
                } else if before > beats {
                    format!(", kept to the least, {before:.2} s")
                } else {
                    format!(", kept to the most, {before:.2} s")
                };
                format!(
                    "Raised for its voice, said at once, to end at {end:.2}: {before:.2} s before where it must have ended (the beats counted there take {beats:.2} s{kept})."
                )
            }
            Step::Heard { at, until } => format!(
                "Decided at {at:.2}, it lets the praise be heard first: it cuts in at {until:.2}, once the rules' part of the praise's voice is heard (round S3c)."
            ),
            Step::Noted { at: t } => {
                if has(Tag::Stop) {
                    format!(
                        "At {t:.2} the play was quit or restarted: the line speaking fades, everything waiting is dropped."
                    )
                } else if has(Tag::Skip) {
                    format!(
                        "At {t:.2} a press skipped the results' reveal (D3): the line speaking fades, everything waiting is dropped; the grade lands now."
                    )
                } else if has(Tag::Due) {
                    format!(
                        "At {t:.2} a step's line became due at {}: the stage's play lines are kept from speaking over it.",
                        e.until.map_or("a time ahead".to_string(), |u| format!("{u:.2}"))
                    )
                } else if has(Tag::Expected) {
                    match (e.line, e.until) {
                        (Some(line), Some(u)) => format!(
                            "At {t:.2} {} became expected at {u:.2}: no remark is started whose voice would end too close to it.",
                            names.line(line)
                        ),
                        _ => format!("At {t:.2} a line expected ahead is no longer expected."),
                    }
                } else if has(Tag::Opens) {
                    let which = if has(Tag::Failing) {
                        "the remarks about failing"
                    } else {
                        "the play's remarks"
                    };
                    match e.until {
                        Some(u) => format!(
                            "At {t:.2}: {which} begin at {u:.2}, once enough notes have come."
                        ),
                        None => format!("At {t:.2}: {which} begin at once."),
                    }
                } else if has(Tag::Unsettled) {
                    match e.until {
                        Some(u) => format!(
                            "At {t:.2}: since {u:.2} the evaluation's last bar does not agree with how it rates the play; its remarks wait until they agree."
                        ),
                        None => format!(
                            "At {t:.2}: the evaluation's last bar agrees with how it rates the play again; its remarks may be said."
                        ),
                    }
                } else if has(Tag::Quiet) {
                    // Round FD's quiet stretch (review 6: its own words).
                    match e.until {
                        Some(u) => format!(
                            "At {t:.2}: no remark starts until {u:.2} (a trouble spot from its warning to its end); those about failing may."
                        ),
                        None => format!(
                            "At {t:.2}: the quiet stretch ended early; the remarks may be said."
                        ),
                    }
                } else if has(Tag::Silence) {
                    format!(
                        "At {t:.2} Settings opened over the results (D4): the line speaking fades, everything waiting is dropped, nothing more is said there."
                    )
                } else {
                    format!(
                        "Noted at {t:.2}, never said itself: a mistake's marker, which may draw the retort."
                    )
                }
            }
        });
    }
    out
}
