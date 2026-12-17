//! The rules said in plain sentences, made from the rules themselves, so
//! a changed rule changes the sentence (round AV3): what the study's
//! Rules tab opens on. And the draft's open choices that are the
//! director's, each a question with two answers and a scenario where
//! they differ.

use crate::sheets::cut_words;
use ddi_voice_director::{
    AbsoluteEnd, Action, AfterSkip, Class, EndFullCombo, EndLine, PackClass, PackSense,
    ResultsShape, Rules, Tag,
};
use serde::Serialize;

/// A short paragraph: a heading and its sentences.
#[derive(Clone, Debug, Serialize)]
pub struct Paragraph {
    pub title: String,
    pub sentences: Vec<String>,
}

/// A kind's name in a sentence.
pub fn kind_name(id: &str) -> String {
    match id {
        "milestone" => "a combo milestone".into(),
        "combo_broken" => "combo stopped".into(),
        "life_lost" => "life lost".into(),
        "last_life" => "last life".into(),
        "danger" => "the danger comment".into(),
        "oni" => "the lives comment".into(),
        "comment_hot" => "the full-life comment".into(),
        "comment_good" => "the plain comment".into(),
        "remark_rough" | "remark_even" | "remark_strong" | "remark_on_fire" => {
            "the evaluation's remarks".into()
        }
        "spot_clean" | "spot_clean_first" => "spot clean".into(),
        "spot_ahead" => "the warning before a trouble spot".into(),
        "comeback" => "the comeback".into(),
        "full_combo" => "the full combo line".into(),
        "end_lamp" => "the lamp's line at the play's end".into(),
        "end_silent" => "Absolute Dito's silent end".into(),
        "attack_incoming" => "attack incoming".into(),
        "life_critical" => "life critical".into(),
        "step_up" | "step_down" => "a step up or down".into(),
        "survivors" => "players left".into(),
        "attack_launched" => "attack launched".into(),
        "match_begin" | "stage_begin" | "final_stage" => "a stage's opening line".into(),
        "song_finished" => "song finished".into(),
        "stage_won" | "stage_not_won" | "stage_drawn" => "a stage's outcome".into(),
        "match_won" | "match_not_won" | "match_drawn" => "a match's outcome".into(),
        "last_one_standing" => "last one standing".into(),
        "end_mark" => "a stage's mark at the play's end".into(),
        "stage_grade" => "a stage's grade line".into(),
        k if k.starts_with("stage_") => "the place in the stage".into(),
        k if k.starts_with("standings_") => "the change in the standings".into(),
        k if k.starts_with("match_") => "the place in the match".into(),
        "first_clear" | "new_record" | "full_combo_result" | "grade" | "cheer" | "quit" => {
            "the results' lines".into()
        }
        "intro" => "song select's intro".into(),
        k if k.starts_with("comment_") => "song select's comment".into(),
        "here_we_go" => "here we go".into(),
        k => k.replace('_', " "),
    }
}

fn class_one(c: Class) -> &'static str {
    match c {
        Class::Opening => "an opening line",
        Class::Urgent => "an urgent line",
        Class::Outcome => "an outcome line",
        Class::Event => "an event line",
        Class::Remark => "a remark",
    }
}

fn class_many(c: Class) -> &'static str {
    match c {
        Class::Opening => "opening lines",
        Class::Urgent => "urgent lines",
        Class::Outcome => "outcome lines",
        Class::Event => "event lines",
        Class::Remark => "remarks",
    }
}

fn list(items: &[String], and: &str) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [a, b] => format!("{a} {and} {b}"),
        [rest @ .., last] => format!("{}, {and} {last}", rest.join(", ")),
    }
}

fn seconds(s: f64) -> String {
    let t = format!("{s:.2}");
    let t = t.trim_end_matches('0').trim_end_matches('.');
    format!("{t} s")
}

fn upper(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().chain(c).collect())
        .unwrap_or_default()
}

/// The kinds of a class said by a line, by name, in order, once each.
fn names(rules: &Rules, class: Class) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for k in &rules.kinds {
        if k.class == class && k.line.is_some() {
            let n = kind_name(&k.id);
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// How long a class's lines wait, in words: one clause, or one a group
/// of kinds with the same window.
fn worth(rules: &Rules, class: Class) -> String {
    let mut by: Vec<(Option<f64>, Vec<String>)> = Vec::new();
    for k in rules
        .kinds
        .iter()
        .filter(|k| k.class == class && k.line.is_some())
    {
        let n = kind_name(&k.id);
        match by.iter_mut().find(|(w, _)| *w == k.worth) {
            Some((_, ns)) => {
                if !ns.contains(&n) {
                    ns.push(n)
                }
            }
            None => by.push((k.worth, vec![n])),
        }
    }
    let part = |w: Option<f64>| match w {
        Some(w) => format!("up to {} after it is raised", seconds(w)),
        None => "as long as it takes".into(),
    };
    let any_limit = by.iter().any(|(w, _)| w.is_some());
    let body = match by.as_slice() {
        [(w, _)] => part(*w),
        _ => by
            .iter()
            .map(|(w, ns)| format!("{} {}", list(ns, "and"), part(*w)))
            .collect::<Vec<_>>()
            .join("; "),
    };
    if any_limit {
        format!("{body}. Past that, it is dropped")
    } else {
        body
    }
}

/// The rules as a handful of sentences a class, then the rules that
/// stand outside the table.
pub fn sentences(rules: &Rules) -> Vec<Paragraph> {
    let cut = cut_words(rules);
    let mut out = vec![example(rules, &cut)];
    for class in Class::ALL {
        let ns = names(rules, class);
        let mut s = Vec::new();
        let row = rules.table.get(class);
        let with = |a: Action| -> Vec<Class> {
            Class::ALL
                .into_iter()
                .filter(|c| row.get(*c) == a)
                .collect()
        };
        let many = |cs: &[Class]| -> String {
            if cs.len() == Class::ALL.len() {
                return "any line".into();
            }
            list(
                &cs.iter()
                    .map(|c| class_one(*c).to_string())
                    .collect::<Vec<_>>(),
                "or",
            )
        };
        let cuts = with(Action::Cut);
        let waits = with(Action::Wait);
        let drops = with(Action::Drop);
        let one = class_one(class);
        if !cuts.is_empty() {
            s.push(format!(
                "{} cuts {} being said: {cut}.",
                upper(one),
                many(&cuts)
            ));
        }
        if !waits.is_empty() {
            s.push(format!(
                "Behind {} it waits for that line's voice to end: {}.",
                many(&waits),
                worth(rules, class)
            ));
        }
        if !drops.is_empty() {
            s.push(format!("Behind {} it is not said at all.", many(&drops)));
        }
        if rules.higher_order_cuts.contains(&class) {
            let mut ordered: Vec<_> = rules
                .kinds
                .iter()
                .filter(|k| k.class == class && k.order > 0 && k.line.is_some())
                .collect();
            ordered.sort_by_key(|k| std::cmp::Reverse(k.order));
            let example = match ordered.as_slice() {
                [a, .., b] => format!(" ({} cuts {})", kind_name(&a.id), kind_name(&b.id)),
                _ => String::new(),
            };
            s.push(format!(
                "Between two {}, the one of higher order cuts the other{example}.",
                class_many(class)
            ));
        }
        // Cooldowns of the class's families.
        let mut fams: Vec<String> = Vec::new();
        for k in rules.kinds.iter().filter(|k| k.class == class) {
            if let Some(f) = &k.family
                && let Some(c) = rules.cooldowns.get(f)
            {
                let n = kind_name(&k.id);
                let sentence = if f == "remarks" {
                    format!(
                        "After one of the comments or remarks starts, no other for {}.",
                        seconds(*c)
                    )
                } else {
                    format!("After {n} starts, not again for {}.", seconds(*c))
                };
                if !fams.contains(&sentence) {
                    fams.push(sentence);
                }
            }
        }
        s.extend(fams);
        if s.is_empty() {
            continue;
        }
        out.push(Paragraph {
            title: format!("{} ({})", upper(class_many(class)), list(&ns, "and")),
            sentences: s,
        });
    }
    // Outside the table.
    let mut s = Vec::new();
    let r = &rules.retort;
    if r.enabled {
        s.push(format!(
            "A mistake while praise is being said, or up to {} after its voice ends, draws the retort, which {} (O4, O5).",
            seconds(r.window),
            if r.cuts {
                format!("cuts the praise: {cut}")
            } else {
                "follows the praise's voiced end".into()
            }
        ));
        s.push(format!(
            "The retort comes at most {} times a play, {} apart, never in a play's first {}{}; where it is said, combo stopped is not.",
            r.per_play,
            seconds(r.cooldown),
            seconds(r.not_before),
            if r.in_stage { "" } else { ", and never in a battle stage" }
        ));
    } else {
        s.push("There is no retort.".into());
    }
    s.push(format!(
        "A quit or a restart ends whatever is speaking ({} ms fade) and everything waiting.",
        (rules.stop.fade.max(ddi_voice_director::MIN_FADE) * 1000.0).round()
    ));
    s.push(if rules.speak_over_tail {
        "The next line may start as soon as the last one's voice ends, over its tail (its echo)."
            .into()
    } else {
        "The next line starts only once the last one's sound has ended, tail and all.".into()
    });
    s.push(if rules.choices.battle_cuts_milestones {
        "In a stage, a battle line cuts a combo milestone (O13).".into()
    } else {
        "In a stage, a battle line waits behind a combo milestone, as any event line behind a remark (O13).".into()
    });
    s.push(if rules.choices.evaluation_in_stage {
        "The evaluation's remarks, and the hot and good comments they take over, are said in a battle stage too (O15).".into()
    } else {
        "The evaluation's remarks are not said in a battle stage, nor the hot and good comments they take over under DDI (O15).".into()
    });
    s.push(if rules.choices.comment_cuts_intro {
        "On song select, starting a chart cuts the intro with its comment.".into()
    } else {
        "On song select, the comment waits behind the intro.".into()
    });
    s.push(format!(
        "A pack {} (O16), and {} (O3).",
        match rules.choices.pack_class {
            PackClass::LowerOrRaise => "may make one of its lines less urgent or more urgent than its moment, which then cuts and waits as its new class, its window and cooldown its moment's",
            PackClass::Lower => "may make one of its lines less urgent than its moment, never more",
            PackClass::None => "may not change a line's class",
        },
        match rules.choices.pack_sense {
            PackSense::Any => "may give a take or a whole line any sense, praise, bad news or neutral: a mistake under a take of praise draws the retort, under any other none",
            PackSense::NeutralOnPraise => "may only mark a praise line's take as not praise, so it draws no retort",
            PackSense::None => "may not change a take's sense",
        }
    ));
    let prior: Vec<String> = rules
        .places
        .iter()
        .filter(|p| p.without.contains(&Tag::Prior))
        .map(|p| p.place.name().to_string())
        .collect();
    if !prior.is_empty() {
        s.push(format!(
            "First clear and new record are never said in {}: nothing there reads earlier plays.",
            list(&prior, "or")
        ));
    }
    out.push(Paragraph {
        title: "Beyond the classes".into(),
        sentences: s,
    });
    out.push(spacing(rules));
    out.push(new_moments(rules));
    out.push(decisions(rules));
    out.push(end_and_results(rules));
    out.push(stage_end(rules));
    out
}

/// How far apart the remarks come (round S2d), from the rules' spacing:
/// its numbers proposed, to be tuned by ear.
fn spacing(rules: &Rules) -> Paragraph {
    let p = &rules.spacing;
    let d = &p.danger;
    let s = vec![
        format!(
            "The remarks (the periodic comments, the evaluation's remarks; never a milestone) begin only once {} of notes have come since the first, and either {} notes have been judged or {} of notes have come, a break of more than {} between two notes not counting in either time.",
            seconds(p.start.seconds),
            p.start.notes,
            seconds(p.start.or_seconds),
            seconds(rules.comeback.break_after)
        ),
        format!(
            "No remark starts until {} after the voice of the last line said, of any kind, has ended; {} after the last remark started, or {} where its state (hot, good, danger) is another.",
            seconds(p.after_line),
            seconds(p.between),
            seconds(p.between_changed)
        ),
        format!(
            "Nor where its voice and {} more would reach a line expected: the next combo milestone the pack has a sound for, when its note comes if the combo holds, or the play's end line. Held back, not dropped: looked at again {} after that line is due, or at once where the combo breaks, and then it says the state of then (a newer remark of another state takes its place).",
            seconds(p.ahead),
            seconds(p.late)
        ),
        format!(
            "The danger comment, about failing, keeps numbers of its own: it begins once {} of notes and either {} notes or {} of notes have come, comes {} after the last line's voice, and neither a remark of another state nor a line expected holds it back.",
            seconds(d.start.seconds),
            d.start.notes,
            seconds(d.start.or_seconds),
            seconds(d.after_line)
        ),
        "Milestones, events, urgent lines and battle lines keep their rules. These numbers are proposed, to be tuned by ear (round S2d).".to_string(),
    ];
    Paragraph {
        title: "How far apart the remarks come".into(),
        sentences: s,
    }
}

/// The two moments the decisions of 2026-12-15 added: the warning before
/// a trouble spot (O7) and the comeback (O12), from the rules.
fn new_moments(rules: &Rules) -> Paragraph {
    let c = &rules.comeback;
    let mut s = Vec::new();
    s.push("The warning before a trouble spot (O7, decided by the maintainer on 2026-12-15: supported, silent, later) is said only where its voice ends before the spot's first note: it may wait behind another line no later than the spot less its own voice, and is dropped past that. It has its own line and no fallback, so a pack without it is silent; none of the bundled packs has one. It needs the player's trouble spots, so it is built with them, or after.".to_string());
    if c.enabled {
        s.push(format!(
            "The comeback (O12, decided by the maintainer on 2026-12-15, his own rule): once life has been below the gauge's danger line (20% on a life bar) for {} in all within the last {}, or has fallen below {:.0}% at any point, a near fail, it is raised when life is then held above {:.0}% for {}; falling to {:.0}% or under starts that count again, and the climb may take as long as it takes. An event line of praise; no danger line need have been said before it. One a near fail, at most {} a play.",
            seconds(c.near_fail),
            seconds(c.within),
            c.brink * 100.0,
            c.above * 100.0,
            seconds(c.hold),
            c.above * 100.0,
            c.per_play
        ));
        s.push(format!(
            "Both counts run only while notes are coming: a gap of more than {} between two notes stops them for the whole gap, as before the first note and after the last (this round's definition, to tune). Never where the play cannot fail, on a gauge with no danger line or a gauge of lives, nor in a battle stage for now; no fallback, silent in a pack without its line. Its numbers are to be tuned by ear.",
            seconds(c.break_after)
        ));
    } else {
        s.push("There is no comeback.".to_string());
    }
    s.push("Spot clean, the evaluation's remarks and spot ahead stand beside it: the comeback reads the life gauge, they read accuracy and the player's trouble spots, and one chart may give both on the same stretch.".to_string());
    Paragraph {
        title: "The warning before a trouble spot, and the comeback".into(),
        sentences: s,
    }
}

/// The maintainer's decisions of 2026-12-15 on the draft's open choices
/// O1 to O16, in sentences; those that are switches here said from the
/// rules, a changed one marked.
fn decisions(rules: &Rules) -> Paragraph {
    let c = &rules.choices;
    let d = Rules::default();
    let mark = |same: bool| {
        if same {
            ""
        } else {
            " (changed here from his decision)"
        }
    };
    let s = vec![
        "O1: four classes, urgent, outcome, event and remark, the battle's numbers an order inside a class (\"A seems pretty good\"). O2: a pack of the StepMania family keeps working through the fallback chains in the game's code, no script shipped.".to_string(),
        format!(
            "O3: a pack may set any take's sense, the event's own the default; the studio is to warn wherever it is anything but a praise line's take made neutral, so that an author does not do it by accident{}.",
            mark(c.pack_sense == d.choices.pack_sense)
        ),
        format!(
            "O4: the retort cuts the praise{}. O5: a mistake up to 0.4 s after the praise's voiced end still draws it{}.",
            mark(rules.retort.cuts == d.retort.cuts),
            mark(rules.retort.window == d.retort.window)
        ),
        "O6: song select comments on a chart started only, never on resting on a song.".to_string(),
        "O7: the warning before a trouble spot is supported, silent where a pack has no line, in no bundled pack, built with or after the trouble spots (above).".to_string(),
        "O8: every kept play counts toward the trouble spots up to where it ended, a clear, a fail or a quit, its last passage included; a play is left out only as a poor outlier (its timing shifted, its errors far above the player's own on the chart, or far below the skill estimate), each by a named threshold, and the trace says which and why. O9: an error is any judgment worse than the player's own usual floor on that chart; a hold let go or a mine always counts.".to_string(),
        "O10: the plain gap to the next letter now, the best play's next_hint later. O11: each play keeps an announcer log of its own, so a replay says what the play said (plan `announcer-revamp`, section 2.22). O12: the comeback (above).".to_string(),
        format!(
            "O13: in a stage an event line waits for a milestone; only an urgent line cuts{}. O14: under DDI the hot and good comments move to the evaluation at once, in its step, with no player setting. O15: the evaluation and those comments stay out of a battle stage, to be replaced later by comments on the fight{}.",
            mark(c.battle_cuts_milestones == d.choices.battle_cuts_milestones),
            mark(c.evaluation_in_stage == d.choices.evaluation_in_stage)
        ),
        format!(
            "O16: a pack may lower or raise a line's class in its script, the studio warning wherever it differs from the event's own{}.",
            mark(c.pack_class == d.choices.pack_class)
        ),
    ];
    Paragraph {
        title: "The open choices O1 to O16, decided by the maintainer on 2026-12-15".into(),
        sentences: s,
    }
}

/// The play's end into its results (round AV5: D1 to D4, decided
/// 2026-12-14; O17, O18, O19 and O21 decided 2026-12-15, O20 fallen away
/// with them; the follow-ups of 2026-12-16: the lamp's line alone,
/// Absolute Dito's end cleared, the landing's order, a battle stage's
/// end, the marks, Song ending).
fn end_and_results(rules: &Rules) -> Paragraph {
    let c = &rules.choices;
    let bound = seconds(c.end_line_bound);
    let decided = |default: bool| {
        if default {
            "decided by the maintainer on 2026-12-15"
        } else {
            "changed from his decision of 2026-12-15"
        }
    };
    let d = Rules::default().choices;
    let mut s = Vec::new();
    // Where the lamp is said, and the results' order (O21).
    let o21 = decided(c.results_shape == d.results_shape);
    match c.results_shape {
        ResultsShape::LampAtEnd => {
            s.push(format!("Under DDI, the play's end says the lamp's line in place of today's full combo line, and nothing after it: Break Flag, Full Combo, Great Flag, Glorious Full Combo, Glorious Flag or Amazing Full Combo, read from the play's own lamp, so a stray press that makes the lamp a Break Flag makes the end's line the Break Flag's too. A plain Clear says cleared and a fail failed, as today (O21: the lamp at the play's end, {o21}; the lamp's line alone, decided 2026-12-16)."));
            s.push("A lamp line the pack lacks falls back, for a flag, to the lamp's line of the full combo below it; then to StepMania's play lines for that full combo's kind (gameplay full combo w1, w2 or w3, then gameplay full combo), then to its results folder (evaluation full combo w1, w2 or w3), and at last to cleared; a Break Flag, no full combo, straight to cleared (decided 2026-12-16). So a StepMania-family pack says at the end what it says today, without the cleared after it.".to_string());
            let ab = if c.absolute_end == d.absolute_end {
                "decided by the maintainer on 2026-12-16"
            } else {
                "changed from his decision of 2026-12-16"
            };
            s.push(match c.absolute_end {
                AbsoluteEnd::Silent => format!("Absolute Dito has no lamp line at the play's end, and the end says nothing at all, cleared neither: the grade's own line as it lands, 5 s after the results open, is the first word of it (the earlier assumption, {ab})."),
                AbsoluteEnd::Cleared => format!("Absolute Dito has no lamp line at the play's end: the end says cleared, as for a plain Clear, and the grade's own line says the rest as it lands ({ab}: \"B makes sense now\")."),
            });
            s.push(format!("As the grade lands: the grade's line (Absolute Dito's own), then first clear or new record, then near the next letter where it applies, then the cheer from SS up: every line that applies, no longer at most one of the three (decided 2026-12-16). No lamp line on the results, so a full combo is never said twice ({o21})."));
        }
        ResultsShape::LampThenGrade => {
            s.push("Under DDI, as the grade lands: the lamp's line first where the play earned a lamp above Clear (Break Flag, Full Combo, Great Flag, Glorious Full Combo, Glorious Flag, Amazing Full Combo), then the grade's line (Absolute Dito, the top lamp and the top grade at once, one line), then at most one of first clear, new record or near the next letter, then the cheer from SS up (O21 set to round AV6's earlier proposal, lamp then grade).".to_string());
            s.push(match c.end_full_combo {
                EndFullCombo::LampWaits => "The play's end then says only cleared: its full combo line waits for the lamp's, which says it as the grade lands, so the wheel keeps it (O20, which fell away with the decision of 2026-12-15: the lamp waits).".to_string(),
                EndFullCombo::Both => "The play's end says its full combo line, then cleared, as today, and the lamp's line says the full combo again on the results (O20, fallen away: both).".to_string(),
                EndFullCombo::ResultsLeave => "The play's end says its full combo line, then cleared, as today; the results then leave the lamp's line out, a Break Flag's kept, since no full combo was said for it (O20, fallen away: the results leave it).".to_string(),
            });
        }
        ResultsShape::GradeFirst => s.push("Under DDI, as the grade lands: the grade's line first, then at most one of first clear, new record or near the next letter, then the cheer from SS up; the full combo is left to the play's end line, as today (O21 set to round AV5's earlier proposal, grade first).".to_string()),
    }
    s.push(
        "The play's end lines and the results' lines never speak over each other, in any kind of results: revealed, a replay's, after a fail or after a quit (D2, decided 2026-12-14).".to_string(),
    );
    let o17 = decided(c.end_line == d.end_line && c.end_line_bound == d.end_line_bound);
    let reach_s = crate::reveal::earliest_landing_after_last_note();
    let reach = seconds(reach_s);
    let cut_at = seconds(reach_s + c.end_line_bound);
    s.push(match c.end_line {
        EndLine::Queue => format!("A results line raised while the end line is still being said waits for it, however long it has left (O17: queue, {o17})."),
        EndLine::Cut => format!("A results line raised while the end line is still being said waits for it where it has {bound} or less left to say (with any end line queued behind it); past that, it cuts the end line with the cut's short fade and is said at once (O17: cut, {o17}). With no press the grade lands no earlier than {reach} after the end moment (a D), so only an end line of more than {cut_at} is ever cut there; the studio is to warn of an end line whose voice reaches {reach} at all, which makes the grade's line wait (not built yet). The end moment is the last note's judgment today; with Song ending (decided 2026-12-16, not built yet) it is when the play ends, after the last note, a fade, or the music, and the results open 1 s after it, so the bound holds from there."),
        EndLine::Drop => format!("A results line raised while the end line is still being said waits for it where it has {bound} or less left to say; past that, the results line is dropped (O17: drop, {o17})."),
    });
    let o18 = decided(c.after_skip == d.after_skip);
    s.push(format!(
        "A press that lands the grade early fades whatever is being said (the end's lines included) and drops everything waiting (D3, decided 2026-12-14); of the lines the landing then raises, {} (O18, {o18}).",
        match (c.after_skip, c.results_shape) {
            (AfterSkip::All, _) => "every one is said",
            (AfterSkip::First, ResultsShape::LampThenGrade) => "only the first is said: the lamp's where the play earned one above Clear, else the grade's",
            (AfterSkip::First, _) => "only the first is said: the grade's",
            (AfterSkip::Nothing, _) => "none is said",
        }
    ));
    let o19 = decided(c.results_at_most == d.results_at_most);
    s.push(match c.results_at_most {
        None => format!("A landing that was not skipped says every line that applies, in a queue: no cap (O19, {o19})."),
        Some(n) => format!("At most {n} results lines of a landing are said, the cheer apart; the rest are dropped (O19, {o19})."),
    });
    s.push("Settings opened over the results fades whatever is being said, drops everything waiting, and nothing more is said there, coming back included (D4, decided 2026-12-14).".to_string());
    s.push("Under reduced motion the grade lands after the same waits as with the wheel, so the lines come at the same moments (D1, decided 2026-12-14, built in round RM).".to_string());
    s.push("When the play ends (Song ending, decided 2026-12-16, not built yet): after the last note by default, the music cut there or faded over 1, 2, 3, 5 or 10 s, the end moment the fade's end; or when the music ends, Enter or Start skipping to it. Battles always end after the last note. The end line is said at the end moment, never before the last note's own time, so a stray press after it cannot contradict the line, and the results open 1 s after it. The study's scenarios put the play's end at that moment.".to_string());
    Paragraph {
        title: "From the play's end to its results".into(),
        sentences: s,
    }
}

/// A battle stage's end and results (decided 2026-12-16): told from the
/// rules where they say it.
fn stage_end(rules: &Rules) -> Paragraph {
    use crate::reveal::STANDING;
    let line = |k: &str| {
        rules
            .kind(k)
            .and_then(|k| k.line.clone())
            .unwrap_or_default()
    };
    let s = vec![
        "At the play's end, the lamp's line as in a play of one's own (cleared at a plain Clear or an Absolute Dito); where there is no lamp to tell, the play's highest mark (a battle feat shown beside the lamp: every shock received dodged...) in place of cleared, falling back to cleared. Outlasting everyone before the song ends says last one standing in place of stage won.".to_string(),
        format!(
            "On the stage's results, in a queue, a line at most for each: the grade's line as it lands (new in battles); the player's place in the stage as the stage's points come in, {} after the grade has landed and the room has confirmed the stage, the later ({}, {}, {}, {} for the rest; a shared place said as that place, a shared first by {} where the pack has it); as the rows slide, {} after that same moment, the change in the standings ({} where they take first place, {} otherwise up, {} down; nothing where unchanged or on the match's first stage), or on its final stage the place in the match instead ({}, {}, {}, {}).",
            seconds(STANDING.points()),
            line("stage_first"),
            line("stage_second"),
            line("stage_third"),
            line("stage_placed"),
            line("stage_first_shared"),
            seconds(STANDING.rows()),
            line("standings_lead"),
            line("standings_up"),
            line("standings_down"),
            line("match_first"),
            line("match_second"),
            line("match_third"),
            line("match_placed"),
        ),
        "Until a pack has these lines: first falls back to today's stage won (match won), a shared first to drawn, every other place to not won; the change in the standings is not said.".to_string(),
        "An online stage whose places are known only once the room confirms it: its place and standings lines wait for the confirmation, as the reorder does, and the grade's line is said as it lands. A press, or reduced motion, puts the reorder at its end at once: the lines due then are raised at that instant, and after a press only the first of them is said (O18). About three lines in five seconds.".to_string(),
    ];
    Paragraph {
        title: "A battle stage's end and results (decided 2026-12-16)".into(),
        sentences: s,
    }
}

/// The question a reader should be able to answer, answered from the
/// rules: the combo breaks while a milestone (praise) is being said.
fn example(rules: &Rules, cut: &str) -> Paragraph {
    let mut s = Vec::new();
    let broken = rules.kind("combo_broken");
    let milestone = rules.kind("milestone");
    if let (Some(b), Some(m)) = (broken, milestone) {
        let action = rules.table.get(b.class).get(m.class);
        let plain = match action {
            Action::Cut => format!("combo stopped cuts the milestone ({cut})"),
            Action::Wait => format!(
                "combo stopped waits for the milestone's voice to end, {}, then is dropped",
                b.worth
                    .map_or("as long as it takes".to_string(), |w| format!(
                        "up to {} after the break",
                        seconds(w)
                    ))
            ),
            Action::Drop => "combo stopped is not said".into(),
        };
        let r = &rules.retort;
        if r.enabled && m.sense == ddi_voice_director::Sense::Praise {
            s.push(format!(
                "Where the pack has the retort (and none was said in the last {}, and fewer than {} this play, and the play is past its first {}), the retort is said instead of combo stopped, and it {}.",
                seconds(r.cooldown),
                r.per_play,
                seconds(r.not_before),
                if r.cuts {
                    format!("cuts the milestone ({cut})")
                } else {
                    "follows the milestone's voiced end".into()
                }
            ));
            s.push(format!("Otherwise {plain}."));
        } else {
            s.push(format!("{}.", upper(&plain)));
        }
        if let Some(w) = rules.cooldowns.get("combo_broken") {
            s.push(format!(
                "A second break within {} of combo stopped's start says nothing more.",
                seconds(*w)
            ));
        }
    }
    Paragraph {
        title: "For example: the combo breaks while a combo milestone is being said".into(),
        sentences: s,
    }
}

/// One of the draft's choices that is the director's.
#[derive(Clone, Debug, Serialize)]
pub struct Choice {
    /// O4, or 2.8 for section 2.8's.
    pub id: &'static str,
    /// Where the maintainer decided it (A, the default) or it is assumed:
    /// when, in words; none while it is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decided: Option<&'static str>,
    pub question: &'static str,
    /// The draft's recommendation or the maintainer's decision, the
    /// default.
    pub a: &'static str,
    /// The other answer.
    pub b: &'static str,
    /// What to change in the rules for B: a path of fields and a value.
    pub path: &'static [&'static str],
    pub value: serde_json::Value,
    /// A scenario where A and B differ, and what to watch.
    pub show: &'static str,
    pub watch: &'static str,
}

/// The open choices, the most consequential first.
pub fn choices() -> Vec<Choice> {
    use serde_json::json;
    vec![
        Choice {
            decided: Some("Decided by the maintainer on 2026-12-15: A."),
            id: "O4",
            question: "When the player makes a mistake while the announcer is praising them, does the retort cut the praise, or wait for it to end?",
            a: "It cuts the praise at once, with the cut's short fade (its timing is the joke).",
            b: "It waits for the praise to finish, then follows.",
            path: &["retort", "cuts"],
            value: json!(false),
            show: "draft-retort",
            watch: "The 100 combo line: cut short under A, heard whole under B, the retort after it.",
        },
        Choice {
            decided: Some("Decided by the maintainer on 2026-12-15: A."),
            id: "O5",
            question: "How long after a praise line has ended does a mistake still draw the retort?",
            a: "Up to 0.4 s after its voice ends.",
            b: "Only while its voice lasts (0 s after).",
            path: &["retort", "window"],
            value: json!(0.0),
            show: "show-o5",
            watch: "A miss just after the milestone's voice ends: the retort under A, combo stopped under B.",
        },
        Choice {
            decided: Some("Decided by the maintainer on 2026-12-15: A."),
            id: "O13",
            question: "In a battle stage, may a battle line cut a combo milestone being said?",
            a: "No: it waits for the milestone to end, up to its window (as today): an event waits for a milestone, only an urgent line cuts.",
            b: "Yes: the battle line cuts the milestone.",
            path: &["choices", "battle_cuts_milestones"],
            value: json!(true),
            show: "show-o13",
            watch: "Attack launched during the 100 combo line: dropped after waiting under A, said at once under B.",
        },
        Choice {
            decided: Some(
                "Decided by the maintainer on 2026-12-15: A, and later something better: comments on the fight.",
            ),
            id: "O15",
            question: "Are the hidden evaluation's remarks (and the hot and good comments they take over under DDI) said in a battle stage?",
            a: "No: \"let's keep the hot/good comments out for now and later replace them with battle-ranking related comments\" (taking the lead, a close fight: to be designed).",
            b: "Yes, as in a play of one's own.",
            path: &["choices", "evaluation_in_stage"],
            value: json!(true),
            show: "show-o15",
            watch: "The remarks: never raised under A, said under B.",
        },
        Choice {
            decided: None,
            id: "2.8",
            question: "On song select, when a chart is started while the intro is speaking, does its comment cut the intro?",
            a: "Yes, with the cut's fade (recommended).",
            b: "No: the comment waits for the intro to end.",
            path: &["choices", "comment_cuts_intro"],
            value: json!(false),
            show: "draft-select",
            watch: "The intro: cut under A, heard whole under B, the comment later.",
        },
        Choice {
            decided: Some(
                "Decided by the maintainer on 2026-12-15: the plan's B, any sense, shown here first.",
            ),
            id: "O3",
            question: "May a pack set the sense of its takes and lines (praise, bad news, neutral), which decides whether a mistake under one draws the retort?",
            a: "Any sense, the event's own the default; the studio is to warn wherever it is not a praise line's take made neutral, \"so that authors are less likely to do it accidentally\".",
            b: "The draft's: only neutral, on a take of a praise line. (A third answer: no sense of the pack's at all.)",
            path: &["choices", "pack_sense"],
            value: json!("neutral_on_praise"),
            show: "sense-against-event",
            watch: "This scenario's pack makes its 100 combo take bad news: a miss during it draws no retort under the decision (combo stopped cuts it); under the draft's answer the mark is not taken and the retort cuts the praise. The neutral mark of show-o3 is taken under both.",
        },
        Choice {
            decided: Some("Decided by the maintainer on 2026-12-15: A."),
            id: "O17",
            question: "A results line comes while the play's end line still has more than 3 s to say (a pack's long end line, a replay's or a fail's results, which open at once): what gives? (Never both at once: D2.) A third answer, drop the results line, is shown in its own scenario.",
            a: "The results line waits where the end line has 3 s or less left, else cuts it with the short fade: never more than 3 s late. The studio is to warn of an end line long enough to reach the earliest landing.",
            b: "It waits for the end line, however long.",
            path: &["choices", "end_line"],
            value: json!("queue"),
            show: "end-replay-long",
            watch: "The pack's own 4.4 s cleared: faded at the results under A, the grade's line at once; heard whole under B, the grade's line 3.4 s late.",
        },
        Choice {
            decided: Some("Decided by the maintainer on 2026-12-15: A."),
            id: "O18",
            question: "After a press skips the reveal (D3: what was being said fades, the end's lines included, and what waited is dropped), what do the lines the landing raises do?",
            a: "Only the first is said: the grade's, since no lamp line is said on the results.",
            b: "Every one is said, in a queue, as at a landing by itself. (A third answer: none.)",
            path: &["choices", "after_skip"],
            value: json!("all"),
            show: "lamp-skip",
            watch: "After the skip at 31.7, the Amazing Full Combo's line and cleared faded: the SSS's line alone under A; the SSS's, the new record and the cheer under B.",
        },
        Choice {
            decided: Some("Decided by the maintainer on 2026-12-15: A."),
            id: "O19",
            question: "How many results lines does a landing that was not skipped say, the cheer apart?",
            a: "Every one that applies, in a queue: no cap. Under the lamp at the play's end that is the grade's, first clear or new record, and near the next letter where it applies (2026-12-16).",
            b: "At most two, in the order they are raised (round AV5's proposal).",
            path: &["choices", "results_at_most"],
            value: json!(2),
            show: "stress-results",
            watch: "Today's order (first clear, new record, full combo, the grade): under B the full combo and the grade are dropped. Under the decided order a landing raises up to three besides the cheer (the grade's, a record, near next: record-near-next), where the cap would drop near next.",
        },
        Choice {
            decided: Some("Decided by the maintainer on 2026-12-15: A."),
            id: "O21",
            question: "Under DDI, where is the lamp (Break Flag, the full combos and their flags) said, and in what order do the results' lines come?",
            a: "At the play's end, in place of today's full combo line, alone (2026-12-16: cleared only its last fallback; Absolute Dito: cleared there); as the grade lands, the grade's line, then first clear or new record, then near the next letter where it applies, then the cheer. No lamp line on the results.",
            b: "On the results, as the grade lands: the lamp's line, then the grade's (round AV6's proposal, with O20). (A third answer, round AV5's: the grade's line first, the full combo left to the end line as today.)",
            path: &["choices", "results_shape"],
            value: json!("lamp_then_grade"),
            show: "lamp-glorious-flag-ss",
            watch: "At 30: the Glorious Flag's line alone under A; cleared alone under B (the full combo waiting, O20). As the SS lands: the SS's line under A; the Glorious Flag's, then the SS's under B.",
        },
        Choice {
            decided: Some(
                "Decided by the maintainer on 2026-12-16 (plan section 2.14): A, cleared (\"B makes sense now\": B was cleared then).",
            ),
            id: "2.14",
            question: "Under the lamp at the play's end, Absolute Dito has no lamp line there (the maintainer: \"maybe it's good to build that suspense\"): does the end say cleared, or is it silent?",
            a: "Cleared, as for a plain Clear (in a battle stage the play's highest mark where it has one); the grade's own line says the rest as it lands.",
            b: "Silent: nothing at the play's end; the grade's own line as it lands, 5 s after the results open, is the first word of it (assumed from 2026-12-15 until his decision).",
            path: &["choices", "absolute_end"],
            value: json!("silent"),
            show: "lamp-absolute",
            watch: "At 30: cleared under A; nothing said under B (a marker). Absolute Dito's line as it lands, either way.",
        },
        Choice {
            decided: Some(
                "Decided by the maintainer on 2026-12-15: the plan's C, lower or raise, shown here first.",
            ),
            id: "O16",
            question: "May a pack give one of its lines another class than its moment's, less urgent (a quiet combo stopped) or more?",
            a: "Lower or raise, \"with the studio's warning\" wherever it differs from the event's own. A raised line cuts and waits as its new class; its window, cooldown, sense and order stay its moment's; never the opening class.",
            b: "The draft's: only lower. (A third answer: no class of the pack's at all; show-o16 shows lowering, which both allow.)",
            path: &["choices", "pack_class"],
            value: json!("lower"),
            show: "class-raised",
            watch: "This scenario's pack makes life lost urgent: it cuts the plain comment under the decision; under the draft's answer it waits behind the comment, as an event line, and is said when the comment's voice ends.",
        },
    ]
}
