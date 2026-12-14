//! The rules said in plain sentences, made from the rules themselves, so
//! a changed rule changes the sentence (round AV3): what the study's
//! Rules tab opens on. And the draft's open choices that are the
//! director's, each a question with two answers and a scenario where
//! they differ.

use crate::sheets::cut_words;
use ddi_voice_director::{
    Action, AfterSkip, Class, EndFullCombo, EndLine, ResultsShape, Rules, Tag,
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
        "full_combo" => "the full combo line".into(),
        "attack_incoming" => "attack incoming".into(),
        "life_critical" => "life critical".into(),
        "step_up" | "step_down" => "a step up or down".into(),
        "survivors" => "players left".into(),
        "attack_launched" => "attack launched".into(),
        "match_begin" | "stage_begin" | "final_stage" => "a stage's opening line".into(),
        "song_finished" => "song finished".into(),
        "stage_won" | "stage_not_won" | "stage_drawn" => "a stage's outcome".into(),
        "match_won" | "match_not_won" | "match_drawn" => "a match's outcome".into(),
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
        "The evaluation's remarks are said in a battle stage too (O15).".into()
    } else {
        "The evaluation's remarks are not said in a battle stage (O15).".into()
    });
    s.push(if rules.choices.comment_cuts_intro {
        "On song select, starting a chart cuts the intro with its comment.".into()
    } else {
        "On song select, the comment waits behind the intro.".into()
    });
    s.push(format!(
        "A pack {} make a line less urgent (O16), and {} mark a praise take as not praise, so it draws no retort (O3).",
        if rules.choices.pack_may_lower_class { "may" } else { "may not" },
        if rules.choices.pack_may_mark_neutral { "may" } else { "may not" }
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
    out.push(end_and_results(rules));
    out
}

/// The play's end into its results (round AV5: D1 to D4, decided
/// 2026-12-14; O17 to O19 open).
fn end_and_results(rules: &Rules) -> Paragraph {
    let c = &rules.choices;
    let bound = seconds(c.end_line_bound);
    let mut s = vec![
        "The play's end line (cleared, failed, the full combo's) and the results' lines never speak over each other, in any kind of results: revealed, a replay's, after a fail or after a quit (D2).".to_string(),
        match c.end_line {
            EndLine::Queue => "A results line raised while the end line is still being said waits for it, however long it has left (O17: queue).".to_string(),
            EndLine::Cut => format!("A results line raised while the end line is still being said waits for it where it has at most {bound} left to say (with any end line queued behind it); past that, it cuts the end line and is said at once (O17: cut)."),
            EndLine::Drop => format!("A results line raised while the end line is still being said waits for it where it has at most {bound} left to say; past that, the results line is dropped (O17: drop)."),
        },
        format!(
            "A press that lands the grade early fades whatever is being said and drops everything waiting (D3); of the lines the landing then raises, {} (O18).",
            match c.after_skip {
                AfterSkip::All => "every one is said",
                AfterSkip::First => "only the first is said",
                AfterSkip::Nothing => "none is said",
            }
        ),
        "Settings opened over the results fades whatever is being said, drops everything waiting, and nothing more is said there, coming back included (D4).".to_string(),
        "Under reduced motion the grade lands after the same waits as with the wheel, so the lines come at the same moments (D1, built in round RM).".to_string(),
    ];
    s.push(match c.results_shape {
        ResultsShape::LampThenGrade => "Under DDI, as the grade lands: the lamp's line first where the play earned a lamp above Clear (Break Flag, Full Combo, Great Flag, Glorious Full Combo, Glorious Flag, Amazing Full Combo), then the grade's line (Absolute Dito, the top lamp and the top grade at once, one line), then at most one of first clear, new record or near the next letter, then the cheer from SS up (O21: lamp then grade, the maintainer's proposal of 2026-12-14, nothing adopted).".to_string(),
        ResultsShape::GradeFirst => "Under DDI, as the grade lands: the grade's line first, then at most one of first clear, new record or near the next letter, then the cheer from SS up; the full combo is left to the play's end line (O21: round AV5's order, nothing adopted).".to_string(),
    });
    if c.results_shape == ResultsShape::LampThenGrade {
        s.push(match c.end_full_combo {
            EndFullCombo::LampWaits => "The play's end then says only cleared: its full combo line waits for the lamp's, which says it as the grade lands, so the wheel keeps it (O20: the lamp waits).".to_string(),
            EndFullCombo::Both => "The play's end says its full combo line, then cleared, as today, and the lamp's line says the full combo again on the results (O20: both).".to_string(),
            EndFullCombo::ResultsLeave => "The play's end says its full combo line, then cleared, as today; the results then leave the lamp's line out, a Break Flag's kept, since no full combo was said for it (O20: the results leave it).".to_string(),
        });
    }
    s.push(match c.results_at_most {
        None => "Every results line of a landing is said, in a queue (O19, proposed: at most two).".to_string(),
        Some(n) => format!("At most {n} results lines of a landing are said, the cheer apart; the rest are dropped (O19, proposed)."),
    });
    Paragraph {
        title: "From the play's end to its results".into(),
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

/// One of the draft's open choices that is the director's.
#[derive(Clone, Debug, Serialize)]
pub struct Choice {
    /// O4, or 2.8 for section 2.8's.
    pub id: &'static str,
    pub question: &'static str,
    /// The draft's recommendation, the default.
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
            id: "O4",
            question: "When the player makes a mistake while the announcer is praising them, does the retort cut the praise, or wait for it to end?",
            a: "It cuts the praise at once, with the cut's short fade (recommended: its timing is the joke).",
            b: "It waits for the praise to finish, then follows.",
            path: &["retort", "cuts"],
            value: json!(false),
            show: "draft-retort",
            watch: "The 100 combo line: cut short under A, heard whole under B, the retort after it.",
        },
        Choice {
            id: "O5",
            question: "How long after a praise line has ended does a mistake still draw the retort?",
            a: "Up to 0.4 s after its voice ends (recommended).",
            b: "Only while its voice lasts (0 s after).",
            path: &["retort", "window"],
            value: json!(0.0),
            show: "show-o5",
            watch: "A miss just after the milestone's voice ends: the retort under A, combo stopped under B.",
        },
        Choice {
            id: "O13",
            question: "In a battle stage, may a battle line cut a combo milestone being said?",
            a: "No: it waits for the milestone to end, up to its window (recommended; as today).",
            b: "Yes: the battle line cuts the milestone.",
            path: &["choices", "battle_cuts_milestones"],
            value: json!(true),
            show: "show-o13",
            watch: "Attack launched during the 100 combo line: dropped after waiting under A, said at once under B.",
        },
        Choice {
            id: "O15",
            question: "Are the hidden evaluation's remarks said in a battle stage?",
            a: "No: a stage's own lines tell what matters there (recommended).",
            b: "Yes, as in a play of one's own.",
            path: &["choices", "evaluation_in_stage"],
            value: json!(true),
            show: "show-o15",
            watch: "The remarks: never raised under A, said under B.",
        },
        Choice {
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
            id: "O3",
            question: "May a pack mark one of its praise takes as not praise, so that a mistake during it draws no retort (a sarcastic take)?",
            a: "Yes, only that (recommended).",
            b: "No: every take of a praise line is praise.",
            path: &["choices", "pack_may_mark_neutral"],
            value: json!(false),
            show: "show-o3",
            watch: "The 100 combo line is marked not praise in this scenario's pack: combo stopped under A, the retort under B.",
        },
        Choice {
            id: "O17",
            question: "A results line comes while the play's end line still has more than 3 s to say (a pack's long end line, a replay's or a fail's results, which open at once): what gives? (Never both at once: D2, decided.) A third answer, drop the results line, is shown in its own scenario.",
            a: "The results line cuts the end line (recommended): never more than 3 s late; the bundled voice is never cut (its longest end leaves 2.51 s).",
            b: "It waits for the end line, however long.",
            path: &["choices", "end_line"],
            value: json!("queue"),
            show: "end-replay-long",
            watch: "The pack's own 4.4 s cleared: faded at the results under A, the grade's line at once; heard whole under B, the grade's line 3.4 s late.",
        },
        Choice {
            id: "O18",
            question: "After a press skips the reveal (D3, decided: what was being said fades, what waited is dropped), what do the lines the landing raises do?",
            a: "Only the first is said (recommended): one line, as StepMania's evaluation says one; under lamp then grade (O21) the lamp's where the play earned one above Clear, else the grade's.",
            b: "Every one is said, in a queue, as at a landing by itself. (A third answer: none.)",
            path: &["choices", "after_skip"],
            value: json!("all"),
            show: "reveal-skip-over-end",
            watch: "After the skip at 31.7: the new record alone under A; the new record, the grade and the cheer under B.",
        },
        Choice {
            id: "O19",
            question: "Part of the proposal for the results' lines (2.21, nothing adopted): how many results lines does a landing say, the cheer apart?",
            a: "Every one, in a queue, as today (the default while nothing is adopted).",
            b: "At most two, in the order they are raised (the proposal, recommended with it: the grade first, then one line of today).",
            path: &["choices", "results_at_most"],
            value: json!(2),
            show: "stress-results",
            watch: "Today's order (first clear, new record, full combo, the grade): under B the full combo and the grade are dropped, which is why the proposal raises the grade first.",
        },
        Choice {
            id: "O21",
            question: "The maintainer's proposal of 2026-12-14 (nothing adopted): under DDI, in what order does a landing raise the results' lines?",
            a: "The lamp's line (Break Flag, the full combos and their flags), then the grade's; Absolute Dito one line for both; then at most one of first clear, new record or near the next letter; then the cheer (his proposal, the default while it is studied).",
            b: "The grade's line first, then at most one of today's lines and the cheer; the full combo left to the play's end line (round AV5's order).",
            path: &["choices", "results_shape"],
            value: json!("grade_first"),
            show: "lamp-glorious-flag-ss",
            watch: "As the SS lands: the Glorious Flag's line, then the SS's under A; the SS's first under B, and the end at 30 said the full combo.",
        },
        Choice {
            id: "O20",
            question: "Under lamp then grade, the play's end line and the results' lamp line would both say the full combo: what gives?",
            a: "The end says only cleared; the full combo waits for the lamp's line as the grade lands (recommended: nothing on the field shows a full combo at the play's end, so the wheel keeps it, and a flag's line is more exact than the end's).",
            b: "Both, as today's lines would: the end says its full combo line, then cleared, and the lamp's line says it again. (A third answer: the end keeps its line and the results leave the lamp's out where the end said a full combo.)",
            path: &["choices", "end_full_combo"],
            value: json!("both"),
            show: "lamp-full-combo-a",
            watch: "At 30: cleared alone under A (the full combo a marker); the full combo's line then cleared under B. The lamp's line on the results either way.",
        },
        Choice {
            id: "O16",
            question: "May a pack make one of its lines less urgent than its moment (a quiet combo stopped)?",
            a: "Yes, only lower (recommended).",
            b: "No: every line keeps its moment's class.",
            path: &["choices", "pack_may_lower_class"],
            value: json!(false),
            show: "show-o16",
            watch: "Combo stopped is made an event line by this scenario's pack: it waits behind the comment and is dropped under A, cuts it under B.",
        },
    ]
}
