//! The announcer's levels measured (round S8, plan `announcer-revamp`,
//! section 2.24: None, Sparse, Normal, Noisy; built in round S10): the
//! nine plays of the comparison ([`plans`]) with Clank's English takes
//! ([`clank`]), each once as it is and once with a trouble spot made
//! for it (one, eight beats from the chart's middle note, as an outlook
//! would hand it: the spot ahead and the spot's own lines), each level
//! played as the game plays it (`SessionConfig::announcer_lines`, the
//! game's rules of that level). What a level says: the lines a minute of
//! dancing (the first note to the last), by kind, the longest silence
//! while dancing (the results' lines apart), and every moment raised
//! and not said, by why. Written as JSON and a table to `DDI_S8_OUT` (a
//! folder). And Sparse's pin: every combo of 50 or more broken is heard
//! (round S10, [`at_sparse_every_long_combo_broken_is_heard`]).

use std::collections::BTreeMap;

use super::*;
use crate::announcer::Outlook;
use crate::announcer::trace::{Entry, Fate, Reason, Step};
use ddi_chart::Tick;
use ddi_ui::state::history::spots::{Span, Trouble};
use ddi_voice_director::{Level, Tag};

/// What a kind of moment counts as in the table.
fn family(kind: &str) -> &'static str {
    match kind {
        "ready" | "here_we_go" | "restart" => "opening",
        "milestone" => "milestones",
        "combo_broken" => "combo stopped",
        "life_lost" | "last_life" => "life",
        "danger" => "danger",
        "comment_hot" | "comment_good" | "oni" => "comments",
        k if k.starts_with("remark_") => "remarks",
        "retort" => "retort",
        "comeback" => "comeback",
        "spot_ahead" => "spot ahead",
        "spot_clean" | "spot_clean_first" => "spot clean",
        k => match ddi_voice_director::Rules::default().kind(k) {
            Some(k) if k.group.at_results() => "results",
            Some(k) if k.has(Tag::End) || k.has(Tag::Lamp) => "end",
            _ => "other",
        },
    }
}

/// The families of the table, in its order.
const FAMILIES: [&str; 15] = [
    "opening",
    "milestones",
    "combo stopped",
    "life",
    "danger",
    "comments",
    "remarks",
    "retort",
    "comeback",
    "spot ahead",
    "spot clean",
    "end",
    "other",
    "all",
    "results",
];

/// The levels measured (None: nothing said, not run), as the game has
/// them.
const LEVELS: [Level; 3] = [Level::Sparse, Level::Normal, Level::Noisy];

/// One play under a level.
struct Measured {
    /// Dancing: the first note's and the last's song seconds (a fail's:
    /// the play's end).
    first: f64,
    last: f64,
    /// Each line started: its start, voiced end (cut: the cut), its kind.
    lines: Vec<(f64, f64, String)>,
    /// Each moment raised and not said: its kind's family and why.
    unsaid: Vec<(String, String)>,
    /// Remarks the spacing held back that were said after all.
    held_said: u32,
    failed: bool,
    /// Each frame a combo of [`crate::announcer::moments::COMBO_BROKEN_AT`]
    /// or more broke: its song second, and the trace's entry raised in
    /// it for one of [`BREAK_HEARD`] (none: nothing was).
    breaks: Vec<(f64, Option<usize>)>,
    /// The play's announcer log.
    log: AnnouncerLog,
    /// Every entry of its trace.
    entries: Vec<Entry>,
}

/// A trouble spot of eight beats from the chart's middle step, as an
/// outlook hands it (the player's floor: any judgment but a miss).
fn middle_spot(song: &Song, chart: usize, settings: &Settings) -> Trouble {
    let config = SessionConfig::from_settings(settings, false, None);
    let (rules, options) = config.player_spec(song, chart, settings).unwrap();
    let p = Player::new(song, chart, rules.fresh(), options);
    let mut steps: Vec<(Tick, f64)> = p
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable && n.note.kind.is_tap_like())
        .map(|n| (n.note.tick, n.seconds))
        .collect();
    steps.sort_by(|a, b| a.1.total_cmp(&b.1));
    let from = steps[steps.len() / 2].0;
    Trouble {
        floor: ddi_engine::rules::Judgement::W5,
        spans: [
            Some(Span {
                from,
                first_note: from,
                to: Tick(from.0 + 8 * 48),
                first_time: false,
            }),
            None,
            None,
        ],
    }
}

/// The kind id of a trace entry's line (its folder).
fn kind_of(folder: &str) -> String {
    Line::parse(folder).map_or_else(
        || folder.to_string(),
        |l| crate::announcer::moments::kind(l).to_string(),
    )
}

/// Why, in a word.
fn why(r: &Reason) -> String {
    let text = serde_json::to_value(r).unwrap();
    text["why"].as_str().unwrap_or("?").to_string()
}

/// `plan` played as [`play_under`] does, with a spot where `spot`, at
/// `level` (none: as the settings have it), under `settings`; the
/// trace's entries kept as the play goes (its ring keeps the last ones
/// only).
fn play(plan: &Plan, spot: bool, level: Option<Level>, settings: &Settings) -> Measured {
    let song = bundled(plan.song);
    let chart = chart_of(&song, plan.difficulty);
    let settings = settings.clone();
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&settings, false, None);
    config.seed = 7;
    if let Some(level) = level {
        config.announcer_lines = level;
    }
    if spot {
        config.outlook = Some(Outlook {
            spots: Some(middle_spot(&song, chart, &settings)),
            ..Outlook::default()
        });
    }
    let mut s = PlaySession::start(
        &song,
        chart,
        &settings,
        config,
        FakeAudio::new(&clock, 0.0),
        1000.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    s.set_voice(clank());
    s.announcer.keep_log();
    let host = 200.0;
    let lead = host - s.player.clock().song_time_at_host(HostTime(host));
    for p in script(&s.player, plan.profile, plan.seed) {
        let key = KEYS[usize::from(p.lane) % 4];
        s.inputs.key(p.down + lead, key, true);
        s.inputs.key(p.up + lead, key, false);
    }
    let mut entries: BTreeMap<usize, Entry> = BTreeMap::new();
    let keep = |s: &PlaySession<FakeAudio, FakeInputs>, entries: &mut BTreeMap<usize, Entry>| {
        for e in s.announcer_trace().entries() {
            entries.insert(e.id, e.clone());
        }
    };
    let start = *clock.borrow();
    let mut frame = 0u64;
    let mut breaks = Vec::new();
    let end = loop {
        *clock.borrow_mut() += 1.0 / 60.0;
        let now = *clock.borrow();
        let before = s.player.combo();
        let next = s.announcer_trace().next_id();
        let (_, event) = s.tick(HostTime(now));
        let after = s.player.combo();
        if before >= crate::announcer::moments::COMBO_BROKEN_AT && after < before {
            let raised = s
                .announcer_trace()
                .entries()
                .find(|e| e.id >= next && BREAK_HEARD.contains(&kind_of(&e.kind).as_str()))
                .map(|e| e.id);
            breaks.push((s.player.judge_time(HostTime(now)), raised));
        }
        frame += 1;
        if frame.is_multiple_of(30) {
            keep(&s, &mut entries);
        }
        if let Some(e) = event {
            break e;
        }
        assert!(now - start < 600.0, "{}: no end", plan.name);
    };
    keep(&s, &mut entries);
    let ended = s.player.judge_time(HostTime(*clock.borrow()));
    let SessionEvent::Finished { results, .. } = &end else {
        panic!("{}: not finished", plan.name);
    };
    let notes: Vec<f64> = s
        .player
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable && n.note.kind.is_tap_like())
        .map(|n| n.seconds)
        .collect();
    let first = notes.iter().copied().fold(f64::INFINITY, f64::min);
    let last = notes
        .iter()
        .copied()
        .fold(f64::NEG_INFINITY, f64::max)
        .min(ended);
    let log = s.announcer_log().expect("a log");
    let lines: Vec<(f64, f64, String)> = log
        .lines
        .iter()
        .map(|l| {
            let end = l.cut.map_or(l.end.unwrap_or(l.start), |c| c.at);
            (l.start, end, log.moments[l.moment as usize].kind.clone())
        })
        .collect();
    let rules = s.announcer.rules();
    let unsaid = entries
        .values()
        .filter(|e| e.fate == Fate::Dropped)
        .filter_map(|e| {
            let k = kind_of(&e.kind);
            if rules.kind(&k).is_some_and(|k| k.is_marker()) {
                return None;
            }
            let r = e.dropped()?;
            (!matches!(r, Reason::NotHere)).then(|| (family(&k).to_string(), why(r)))
        })
        .collect();
    let held_said = entries
        .values()
        .filter(|e| e.fate.said() && e.steps.iter().any(|s| matches!(s, Step::Held { .. })))
        .count() as u32;
    Measured {
        first,
        last,
        lines,
        unsaid,
        held_said,
        failed: results.failed,
        breaks,
        log,
        entries: entries.into_values().collect(),
    }
}

/// The longest stretch of dancing with no voice: from the first note,
/// between one line's voiced end (or cut) and the next's start, to the
/// last note.
fn longest_silence(m: &Measured) -> f64 {
    let mut free = m.first;
    let mut longest: f64 = 0.0;
    let mut lines: Vec<&(f64, f64, String)> = m.lines.iter().collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (start, end, _) in lines {
        if *start > free {
            longest = longest.max(start.min(m.last) - free);
        }
        free = free.max(*end);
        if free >= m.last {
            break;
        }
    }
    longest.max(m.last - free)
}

#[test]
#[ignore]
fn the_announcer_levels_measured() {
    use serde_json::json;
    let out =
        std::path::PathBuf::from(std::env::var_os("DDI_S8_OUT").expect("DDI_S8_OUT: a folder"));
    std::fs::create_dir_all(&out).unwrap();
    // Normal named is the settings' own (absent: Normal).
    let plain = plans().into_iter().next().unwrap();
    let game = play(&plain, true, None, &settings());
    let normal = play(&plain, true, Some(Level::Normal), &settings());
    assert_eq!(game.lines, normal.lines, "Normal, named");
    let mut doc = Vec::new();
    let mut table = String::new();
    for level in LEVELS {
        let rules = crate::announcer::rules_at(level);
        let level = level.word();
        let mut minutes = 0.0;
        let mut by: BTreeMap<&str, u32> = BTreeMap::new();
        let mut unsaid: BTreeMap<(String, String), u32> = BTreeMap::new();
        let mut longest: Vec<f64> = Vec::new();
        let mut held_said = 0;
        let mut plays = Vec::new();
        for spot in [false, true] {
            for plan in plans() {
                let m = play(&plan, spot, Some(rules.level), &settings());
                let dancing = (m.last - m.first) / 60.0;
                minutes += dancing;
                let mut own: BTreeMap<&str, u32> = BTreeMap::new();
                for (_, _, k) in &m.lines {
                    let f = family(k);
                    *own.entry(f).or_default() += 1;
                    if f != "results" {
                        *own.entry("all").or_default() += 1;
                    }
                }
                for (f, n) in &own {
                    *by.entry(f).or_default() += n;
                }
                for u in &m.unsaid {
                    *unsaid.entry(u.clone()).or_default() += 1;
                }
                let silence = longest_silence(&m);
                longest.push(silence);
                held_said += m.held_said;
                plays.push(json!({
                    "play": plan.name,
                    "spot": spot,
                    "minutes": dancing,
                    "failed": m.failed,
                    "lines": own,
                    "per_minute": own.get("all").copied().unwrap_or(0) as f64 / dancing,
                    "longest_silence": silence,
                    "said": m.lines.iter().filter(|l| family(&l.2) != "results").map(|(s, e, k)| json!([s, e, k])).collect::<Vec<_>>(),
                    "unsaid": m.unsaid,
                }));
            }
        }
        longest.sort_by(f64::total_cmp);
        let median = longest[longest.len() / 2];
        let most = *longest.last().unwrap();
        let rate = |f: &str| f64::from(by.get(f).copied().unwrap_or(0)) / minutes;
        table.push_str(&format!(
            "{level}: {:.2} lines a minute in play over {:.1} min of dancing (18 plays); longest silence median {median:.1} s, most {most:.1} s; remarks held then said {held_said}\n",
            rate("all"),
            minutes
        ));
        for f in FAMILIES {
            if by.contains_key(f) {
                table.push_str(&format!("  {f}: {} ({:.2}/min)\n", by[f], rate(f)));
            }
        }
        table.push_str("  not said, by why:\n");
        for ((f, w), n) in &unsaid {
            table.push_str(&format!("    {f} {w}: {n}\n"));
        }
        doc.push(json!({
            "level": level,
            "minutes": minutes,
            "lines": by,
            "per_minute": rate("all"),
            "longest_silence": {"median": median, "most": most},
            "held_then_said": held_said,
            "unsaid": unsaid.iter().map(|((f, w), n)| json!([f, w, n])).collect::<Vec<_>>(),
            "spacing": rules.spacing,
            "plays": plays,
        }));
    }
    std::fs::write(
        out.join("levels.json"),
        serde_json::to_string_pretty(&doc).unwrap(),
    )
    .unwrap();
    std::fs::write(out.join("levels.txt"), table).unwrap();
}

/// The lines a combo broken is heard by at Sparse (combo stopped kept,
/// the maintainer's of 2026-12-19; a life lost and the last life with it).
const BREAK_HEARD: [&str; 3] = ["combo_broken", "life_lost", "last_life"];

/// Sparse's pin in `m` (`what`): each combo of 50 or more broken is heard
/// as combo stopped, a life lost or the last life, raised in the frame
/// it broke in and said (never the retort, never nothing); the retort and
/// the spot gone through clean never raised; nothing the session raised
/// was left out.
fn every_break_heard(m: &Measured, what: &str) {
    let log = &m.log;
    assert_eq!(log.rules, "voice-director-v0/sparse", "{what}");
    for &(at, raised) in &m.breaks {
        let entry = raised.and_then(|id| m.entries.iter().find(|e| e.id == id));
        assert!(
            entry.is_some_and(|e| e.fate.said()),
            "{what}: the combo broken at {at:.3} s is not heard: {entry:#?}; said {:?}",
            m.lines
        );
    }
    for k in ["retort", "spot_clean", "spot_clean_first"] {
        assert!(
            log.moments.iter().all(|mo| mo.kind != k),
            "{what}: {k} raised"
        );
    }
    assert!(
        m.entries
            .iter()
            .all(|e| !matches!(e.dropped(), Some(Reason::LeftOut { .. }))),
        "{what}: a moment the level leaves out was raised"
    );
}

/// Round S10's pin for Sparse (plan section 2.24): in every measured play
/// (nine, each with a spot and without) and in a scripted one on a lives
/// gauge, every combo of 50 or more broken is heard.
#[test]
fn at_sparse_every_long_combo_broken_is_heard() {
    let mut breaks = 0;
    for spot in [false, true] {
        for plan in plans() {
            let m = play(&plan, spot, Some(Level::Sparse), &settings());
            every_break_heard(&m, &format!("{} (spot {spot})", plan.name));
            breaks += m.breaks.len();
        }
    }
    assert!(breaks >= 10, "{breaks} breaks in the measured plays");
    // A lives gauge (ITG's battery of four): the breaks it heard as a
    // life lost or the last life among them.
    let lives = Settings {
        ruleset: "itg".into(),
        stepmania: ddi_engine::rules::StepManiaOptions {
            life_type: ddi_engine::rules::LifeType::Battery,
            lives: 4,
            ..ddi_engine::rules::StepManiaOptions::default()
        },
        ..settings()
    };
    let plan = plans()
        .into_iter()
        .find(|p| p.name == "good-start-falls-apart")
        .unwrap();
    let m = play(&plan, false, Some(Level::Sparse), &lives);
    every_break_heard(&m, "a lives gauge");
    let said: Vec<&str> = m.lines.iter().map(|l| l.2.as_str()).collect();
    assert!(
        said.contains(&"life_lost") || said.contains(&"last_life"),
        "a lives gauge: no life heard, said {said:?}"
    );
    assert!(!m.breaks.is_empty());
}
