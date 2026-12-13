//! The trace's own words for each entry: what was decided and why. The
//! study page shows these as they are; it writes no reason of its own.

use crate::rules::{Class, Shape};
use crate::{CutRule, Entry, Place, Reason, Step};

fn name(trace: &[Entry], id: usize) -> String {
    match trace.get(id) {
        Some(e) => format!("#{id} {}", e.kind),
        None => format!("#{id}"),
    }
}

fn class(trace: &[Entry], id: usize) -> &'static str {
    trace
        .get(id)
        .and_then(|e| e.class)
        .map_or("unknown", Class::name)
}

fn place(p: Place) -> &'static str {
    match p {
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

pub(crate) fn words(e: &Entry, trace: &[Entry], at: Place) -> Vec<String> {
    let mine = e.class.map_or("unknown", Class::name);
    let mut out = Vec::new();
    for step in &e.steps {
        out.push(match step {
            Step::Raised { answering } => format!(
                "Raised by the director: a mistake landed while {} (praise) was being said or just after.",
                name(trace, *answering)
            ),
            Step::FellBack { wanted, said } => {
                format!("The pack has no {wanted:?}; its fallback {said:?} is said instead.")
            }
            Step::Lowered { from, to } => format!(
                "The pack makes this line {} instead of {} (O16).",
                to.name(),
                from.name()
            ),
            Step::Waited { at, behind, until } => {
                let window = match until {
                    Some(u) => format!("still worth saying until {u:.2}"),
                    None => "with no limit".to_string(),
                };
                format!(
                    "At {at:.2}, {} ({}) was speaking: a new {mine} waits for its voiced end, {window}.",
                    name(trace, *behind),
                    class(trace, *behind)
                )
            }
            Step::Said {
                at,
                take,
                voiced_end,
                sound_end,
                ..
            } => format!(
                "Said at {at:.2} (take {}): its voice to {voiced_end:.2}, its sound to {sound_end:.2}.",
                take + 1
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
                        class(trace, *by)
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
                };
                let shape = match shape {
                    Shape::Linear => "linear",
                    Shape::EqualPower => "equal-power",
                    Shape::Exponential => "exponential",
                };
                let gap = next - at - fade;
                let then = if *rule == CutRule::Stop {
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
                    name(trace, *by),
                    fade * 1000.0
                )
            }
            Step::Dropped { at: t, reason } => match reason {
                Reason::UnknownKind => format!("Dropped at {t:.2}: the rules have no such kind."),
                Reason::NotHere => format!(
                    "Dropped at {t:.2}: not told in {}{}.",
                    place(at),
                    if at == Place::Stage && e.kind.starts_with("remark_") {
                        " (O15: the evaluation is off in a stage)"
                    } else {
                        ""
                    }
                ),
                Reason::NoLine { tried } => format!(
                    "Dropped at {t:.2}: the pack has none of {}.",
                    tried
                        .iter()
                        .map(|l| format!("{l:?}"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                Reason::Cooldown { family, until } => format!(
                    "Dropped at {t:.2}: its family {family:?} cools down until {until:.2}."
                ),
                Reason::Outranked { by, class: c } => format!(
                    "Dropped at {t:.2}: the table drops a new {mine} while a {} line speaks ({}).",
                    c.name(),
                    name(trace, *by)
                ),
                Reason::WindowPassed {
                    until,
                    free_at,
                    behind,
                } => format!(
                    "Dropped at {t:.2}: the voice was held by {} until {free_at:.2}, past its window, which closed at {until:.2}.",
                    name(trace, *behind)
                ),
                Reason::ToldBy { by } => format!(
                    "Told by {}: one mistake is told once.",
                    name(trace, *by)
                ),
                Reason::Stopped { by } => format!(
                    "Dropped at {t:.2}: {} ended the play while it waited.",
                    name(trace, *by)
                ),
            },
            Step::Noted { at: t } => {
                if e.kind == "stop" {
                    format!(
                        "At {t:.2} the play was quit or restarted: the line speaking fades, everything waiting is dropped."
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
