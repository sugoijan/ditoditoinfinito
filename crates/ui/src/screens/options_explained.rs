//! Settings' Explained choosers (round ST5, `docs/plans/ui-levels.md`,
//! section 25; the proposal's Mock E): a rule or a choice that needs a
//! sentence opens tiles, one a choice, each a small diagram of what it
//! means (a drawing of the 2D pass, `super::options_explained_art`) and
//! one plain sentence under its name. A row whose choices a diagram would
//! say nothing more of than its sentence shows the sentence alone
//! ([`Diagram::None`]); a sentence is the row's own words for that choice
//! where it has them (a room's rules: the Rules pop-up's lines), else a
//! message of its own (`options-explain-*`).
//!
//! Which rows, and what each draws:
//!
//! | Row | Diagram |
//! |---|---|
//! | Timing difficulty (yours, a room's, When you host's), Judge difficulty, Ruleset, Dancing☆Onigiri's Judge range | the windows around the beat in the judgments' colors, from the ruleset's own table; Timing difficulty also what a miss takes of the life |
//! | Turn | where each lane's arrows go, from the engine's own lane map |
//! | Scroll action | evenly timed notes where the engine's scroll action draws them |
//! | Holds | a hold judged at its end, or at ticks while held |
//! | Life, Battery lives | a bar, or so many lives |
//! | Fail | the song's line, where an empty life ends it |
//! | Score display | the number as the play shows it |
//! | Chart ratings | the radar it comes with |
//! | Without center | the charts a song has, and those added |
//! | Room songs ahead | the room's songs, those fetched ahead lit |
//! | Twitch chat in rooms, Show my Twitch chat | the chat behind the lanes |
//! | Emotes from | one set of emotes, or four |
//! | A room's Charts, When life runs out, Points, Song choice, Repeats, If the host leaves, Who can add songs, When the list is full, Twitch bans, Attack policy | what happens, drawn simply (Points from the award table itself) |
//! | Reduced motion | a menu sliding, or standing |
//!
//! Words alone (a diagram would only repeat the sentence): Charts with
//! their own speed, Rules for each chart, Life difficulty, DDR gauge,
//! Dancing☆Onigiri's Gauge and Excessive, Background videos, the
//! announcer, Language, Graphics.

use std::rc::Rc;

use ddi_engine::rules::Ruleset;
use ddi_l10n::UiText;
use ddi_l10n::msg::options as m;

use super::chooser::{DrawFn, Group, Liveness, Picture, Spec, Tile};
use super::data::OptionDef;
use super::options_explained_art as art;
use super::options_model::OptionsModel;
use crate::state::settings::Settings;

/// What an Explained tile draws over its sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diagram {
    /// A drawing of what the choice means.
    Drawn,
    /// None: the sentence says it all.
    None,
}

/// A room's rule and When you host's by `rule.` and their key
/// (`room.points`, `host.points`: `rule.points`); a row's id else.
fn key_of(id: &str) -> String {
    match id
        .strip_prefix(super::options_room::PREFIX)
        .or_else(|| id.strip_prefix(super::options_room::HOST_PREFIX))
    {
        Some(k) => format!("rule.{k}"),
        None => id.to_string(),
    }
}

/// The rows that open an Explained chooser, by key, and whether their
/// tiles draw a diagram.
const ROWS: &[(&str, Diagram)] = &[
    ("ddi.difficulty", Diagram::Drawn),
    ("judge", Diagram::Drawn),
    ("ruleset", Diagram::Drawn),
    ("danoni.range", Diagram::Drawn),
    ("turn", Diagram::Drawn),
    ("scroll_action", Diagram::Drawn),
    ("holds", Diagram::Drawn),
    ("life_type", Diagram::Drawn),
    ("lives", Diagram::Drawn),
    ("fail", Diagram::Drawn),
    ("ddi.score", Diagram::Drawn),
    ("chart_ratings", Diagram::Drawn),
    ("simplify_center", Diagram::Drawn),
    ("room_ahead", Diagram::Drawn),
    ("twitch_chat", Diagram::Drawn),
    ("chat_emotes_from", Diagram::Drawn),
    ("reduced_motion", Diagram::Drawn),
    ("rule.difficulty", Diagram::Drawn),
    ("rule.charts", Diagram::Drawn),
    ("rule.easiest", Diagram::Drawn),
    ("rule.points", Diagram::Drawn),
    ("rule.choice", Diagram::Drawn),
    ("rule.repeats", Diagram::Drawn),
    ("rule.host_leaves", Diagram::Drawn),
    ("rule.who_adds", Diagram::Drawn),
    ("rule.when_full", Diagram::Drawn),
    ("rule.twitch_bans", Diagram::Drawn),
    ("rule.twitch_chat", Diagram::Drawn),
    ("rule.policy", Diagram::Drawn),
    ("speed_source", Diagram::None),
    ("ruleset_mode", Diagram::None),
    ("life", Diagram::None),
    ("ddr_gauge", Diagram::None),
    ("danoni.gauge", Diagram::None),
    ("danoni.excessive", Diagram::None),
    ("video", Diagram::None),
    ("announcer", Diagram::None),
    ("language", Diagram::None),
    ("graphics", Diagram::None),
];

/// Whether row `id` opens an Explained chooser, and its diagram.
pub fn diagram(id: &str) -> Option<Diagram> {
    let key = key_of(id);
    ROWS.iter().find(|(k, _)| *k == key).map(|&(_, d)| d)
}

/// The keys of every row that opens one (the report and the tests).
#[cfg(test)]
pub fn keys() -> Vec<&'static str> {
    ROWS.iter().map(|(k, _)| *k).collect()
}

/// A diagram's natural size, and the most tiles a line has.
fn size_of(key: &str) -> ([f32; 2], usize) {
    match key {
        "turn" => ([220.0, 200.0], 5),
        "scroll_action" => ([220.0, 300.0], 4),
        "holds" | "life_type" | "fail" | "rule.easiest" => ([270.0, 130.0], 4),
        "lives" => ([150.0, 80.0], 5),
        "judge" => ([210.0, 90.0], 5),
        "ruleset" => ([270.0, 100.0], 4),
        "ddi.score" | "chart_ratings" | "reduced_motion" | "chat_emotes_from" => ([300.0, 150.0], 4),
        _ => ([370.0, 170.0], 3),
    }
}

/// Row `id`'s Explained chooser from `rows` (the rows shown), where it is
/// one and has two choices or more.
pub fn spec(model: &OptionsModel, id: &str, rows: &[OptionDef]) -> Option<Spec> {
    let kind = diagram(id)?;
    let row = rows
        .iter()
        .find(|r| r.id == id && r.also.is_none())
        .filter(|r| r.values().len() >= 2)?
        .clone();
    let key = key_of(id);
    let n = row.values().len();
    let sentences = sentences(model, &key, &row);
    let (picture, columns) = match kind {
        Diagram::Drawn => size_of(&key),
        // No picture: a tile is its name and its sentence.
        Diagram::None => ([240.0, 0.0], 4),
    };
    let drawings: Vec<Option<DrawFn>> = match kind {
        Diagram::Drawn => drawings(model, &key, &row),
        Diagram::None => vec![None; n],
    };
    let tiles = (0..n)
        .map(|i| Tile {
            group: 0,
            value: i,
            label: row.values()[i].clone(),
            note: sentences.get(i).cloned().unwrap_or_default(),
            picture: match drawings.get(i).cloned().flatten() {
                Some(d) => Picture::Drawn(d),
                None => Picture::Drawn(Rc::new(|_, _, _| crate::look::quad("Words", [0.0, 0.0], [0.0; 4]))),
            },
        })
        .collect();
    Some(Spec {
        title: row.label.clone(),
        lead: lead(&key, &row),
        legend: String::new(),
        groups: vec![Group {
            id: id.to_string(),
            heading: None,
            chosen: row.index,
        }],
        tiles,
        picture,
        columns,
        live: Liveness::Stills,
        // A room's rules say theirs at length (the Rules pop-up's lines).
        notes: if key.starts_with("rule.") { 5 } else { 4 },
    })
}

/// The chooser's lead: the row's description, but where that is the
/// chosen value's own sentence (a room's rules say theirs under their
/// row), only what it says beyond it.
fn lead(key: &str, row: &OptionDef) -> String {
    let per_value = matches!(
        key,
        "rule.charts" | "rule.easiest" | "rule.points" | "rule.choice" | "rule.repeats" | "rule.host_leaves" | "rule.who_adds" | "rule.policy"
    );
    if per_value {
        row.description.lines().skip(1).collect::<Vec<_>>().join(" ")
    } else {
        row.description.clone()
    }
}

/// The settings a value of row `id` gives, for every value.
fn settings_each(model: &OptionsModel, id: &str, n: usize) -> Vec<Settings> {
    let at = model.previewer();
    (0..n).map(|i| at(id, i)).collect()
}

/// Each value's sentence, by the row's values' order; empty where a value
/// needs none (a number that says itself).
fn sentences(model: &OptionsModel, key: &str, row: &OptionDef) -> Vec<String> {
    let n = row.values().len();
    let each = |f: &[fn() -> UiText]| -> Vec<String> { f.iter().map(|g| String::from(g())).collect() };
    match key {
        "ddi.difficulty" | "rule.difficulty" => each(&[
            m::explain_difficulty_easy,
            m::explain_difficulty_normal,
            m::explain_difficulty_hard,
        ]),
        "turn" => each(&[
            m::explain_turn_off,
            m::explain_turn_mirror,
            m::explain_turn_left,
            m::explain_turn_right,
            m::explain_turn_shuffle,
        ]),
        "scroll_action" => each(&[
            m::explain_scroll_normal,
            m::explain_scroll_boost,
            m::explain_scroll_brake,
            m::explain_scroll_wave,
        ]),
        "speed_source" => each(&[m::explain_speed_source_mine, m::explain_speed_source_chart]),
        "ruleset_mode" => each(&[
            m::explain_ruleset_mode_preset,
            m::explain_ruleset_mode_game,
            m::explain_ruleset_mode_danoni,
        ]),
        "ruleset" => settings_each(model, &row.id, n)
            .iter()
            .map(|s| {
                String::from(match s.ruleset.as_str() {
                    "ddi" => m::explain_ruleset_ddi(),
                    "itg" => m::explain_ruleset_itg(),
                    "itg-fa+" => m::explain_ruleset_itg_fa(),
                    "sm5" => m::explain_ruleset_sm5(),
                    "ddr-a" | "ddr-x" | "ddr-extreme" => m::explain_ruleset_ddr(),
                    "ffr" => m::explain_ruleset_ffr(),
                    _ => return String::new(),
                })
            })
            .collect(),
        "holds" => each(&[m::explain_holds_game, m::explain_holds_dance, m::explain_holds_ticked]),
        "fail" => each(&[
            m::explain_fail_immediate,
            m::explain_fail_delayed,
            m::explain_fail_end,
            m::explain_fail_off,
        ]),
        // The ruleset's own level (4) and Justice say what they are.
        "judge" | "life" => (0..n)
            .map(|i| match (i, key) {
                (3, _) => String::from(m::explain_level_own()),
                (8, "judge") => String::from(m::explain_judge_justice()),
                _ => String::new(),
            })
            .collect(),
        "life_type" => each(&[m::explain_life_bar, m::explain_life_battery]),
        "lives" => Vec::new(),
        "ddr_gauge" => {
            use ddi_engine::rules::ddr::DdrGauge;
            (0..n)
                .map(|i| {
                    String::from(match DdrGauge::ALL.get(i) {
                        Some(DdrGauge::Normal) => m::explain_ddr_normal(),
                        Some(DdrGauge::Life4) => m::explain_ddr_life4(),
                        Some(DdrGauge::Risky) => m::explain_ddr_risky(),
                        Some(DdrGauge::Flare(_)) => m::explain_ddr_flare(),
                        Some(DdrGauge::Floating) => m::explain_ddr_floating(),
                        None => return String::new(),
                    })
                })
                .collect()
        }
        "danoni.gauge" => settings_each(model, &row.id, n)
            .iter()
            .map(|s| {
                String::from(match s.danoni.gauge.as_deref() {
                    None => m::explain_danoni_first(),
                    Some("Original") => m::explain_danoni_original(),
                    Some("Light") => m::explain_danoni_light(),
                    Some("Heavy") => m::explain_danoni_heavy(),
                    Some("NoRecovery") => m::explain_danoni_no_recovery(),
                    Some("SuddenDeath") => m::explain_danoni_sudden_death(),
                    Some("Practice") => m::explain_danoni_practice(),
                    Some("Normal") => m::explain_danoni_border_normal(),
                    Some("Easy") => m::explain_danoni_border_easy(),
                    Some("Hard") => m::explain_danoni_border_hard(),
                    Some(_) => return String::new(),
                })
            })
            .collect(),
        "danoni.range" => Vec::new(),
        "danoni.excessive" => each(&[
            m::explain_excessive_chart,
            m::explain_excessive_off,
            m::explain_excessive_on,
        ]),
        "ddi.score" => each(&[m::explain_score_score, m::explain_score_percent]),
        "video" => each(&[m::explain_video_auto, m::explain_video_on, m::explain_video_off]),
        "announcer" => announcers(model, row),
        "language" => (0..n)
            .map(|i| if i == 0 { String::from(m::explain_language_system()) } else { String::new() })
            .collect(),
        "graphics" => each(&[m::explain_graphics_auto, m::explain_graphics_webgl2]),
        "reduced_motion" => each(&[
            m::explain_motion_system,
            m::explain_motion_on,
            m::explain_motion_off,
        ]),
        "chart_ratings" => each(&[
            m::explain_ratings_song,
            m::explain_ratings_msd,
            m::explain_ratings_ddi,
        ]),
        "simplify_center" => each(&[
            m::explain_center_off,
            m::explain_center_missing,
            m::explain_center_all,
        ]),
        "room_ahead" => each(&[
            m::explain_ahead_everything,
            m::explain_ahead_likely,
            m::explain_ahead_off,
        ]),
        "twitch_chat" => each(&[
            m::explain_chat_off,
            m::explain_chat_emotes,
            m::explain_chat_messages,
        ]),
        "rule.twitch_chat" => each(&[
            m::explain_host_chat_off,
            m::explain_host_chat_emotes,
            m::explain_host_chat_messages,
        ]),
        "chat_emotes_from" => each(&[m::explain_emotes_twitch, m::explain_emotes_others]),
        "rule.when_full" => each(&[m::explain_full_remove, m::explain_full_refuse]),
        "rule.twitch_bans" => each(&[m::explain_bans_off, m::explain_bans_bans, m::explain_bans_blocks]),
        key if key.starts_with("rule.") => super::options_room::explains(model, key).unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// The announcer's tiles' lines: none for Off, where each came from for
/// the rest.
fn announcers(model: &OptionsModel, row: &OptionDef) -> Vec<String> {
    let n = row.values().len();
    settings_each(model, &row.id, n)
        .iter()
        .map(|s| match s.announcer.as_deref() {
            None => String::from(m::explain_announcer_off()),
            Some(k) if k.starts_with("bundled:") => String::from(m::explain_announcer_bundled()),
            Some(_) => String::from(m::chooser_imported(model.world.platform.l10n())),
        })
        .collect()
}

/// The ruleset `s` plays a chart of no other game by (the preset, or
/// Dancing☆Onigiri's rules where `danoni`), with the player's options.
fn ruleset_of(s: &Settings, danoni: bool) -> Ruleset {
    use ddi_engine::rules::{danoni as dn, presets};
    if danoni {
        return dn::ruleset(None, &s.danoni);
    }
    presets::by_id(&s.ruleset)
        .unwrap_or_else(presets::ddi)
        .with_stepmania(&s.stepmania)
        .with_ddi(&s.ddi)
}

/// Each value's diagram, by the row's values' order.
fn drawings(model: &OptionsModel, key: &str, row: &OptionDef) -> Vec<Option<DrawFn>> {
    let n = row.values().len();
    let id = row.id.as_str();
    let all = |f: &dyn Fn(usize) -> DrawFn| -> Vec<Option<DrawFn>> { (0..n).map(|i| Some(f(i))).collect() };
    match key {
        "ddi.difficulty" | "judge" | "ruleset" | "danoni.range" | "rule.difficulty" => {
            let tables: Vec<(art::Windows, Option<f32>)> = if key == "rule.difficulty" {
                ddi_engine::rules::ddi::Difficulty::ALL
                    .iter()
                    .map(|&difficulty| {
                        let o = ddi_engine::rules::ddi::DdiOptions {
                            difficulty,
                            ..Default::default()
                        };
                        let r = ddi_engine::rules::ddi::ruleset(&o);
                        (art::Windows::of(&r), Some(miss_share(difficulty)))
                    })
                    .collect()
            } else {
                settings_each(model, id, n)
                    .iter()
                    .map(|s| {
                        let r = ruleset_of(s, key == "danoni.range");
                        let loss = (key == "ddi.difficulty").then(|| miss_share(s.ddi.difficulty));
                        (art::Windows::of(&r), loss)
                    })
                    .collect()
            };
            let widest = tables.iter().map(|(w, _)| w.widest()).fold(0.0f64, f64::max);
            tables
                .into_iter()
                .map(|(w, loss)| {
                    let d: DrawFn = Rc::new(move |env, size, _| art::windows(env, size, &w, widest, loss));
                    Some(d)
                })
                .collect()
        }
        "turn" => {
            let s = settings_each(model, id, n);
            (0..n)
                .map(|i| {
                    let layout = ddi_chart::Layout::builtin(&s[i].style)
                        .filter(|l| l.lane_count() <= 8)
                        .unwrap_or_else(ddi_chart::Layout::dance_single);
                    let turn = s[i].transform.turn;
                    let d: DrawFn = Rc::new(move |env, size, cx| art::turn(env, size, &layout, turn, cx));
                    Some(d)
                })
                .collect()
        }
        "scroll_action" => {
            let s = settings_each(model, id, n);
            (0..n)
                .map(|i| {
                    let action = s[i].scroll_action;
                    let d: DrawFn = Rc::new(move |env, size, cx| art::scroll(env, size, action, cx));
                    Some(d)
                })
                .collect()
        }
        "holds" => all(&|i| Rc::new(move |env, size, cx| art::holds(env, size, i, cx))),
        "life_type" => all(&|i| Rc::new(move |env, size, _| art::life(env, size, i == 1))),
        "lives" => all(&|i| Rc::new(move |env, size, _| art::lives(env, size, i + 1))),
        "fail" => all(&|i| Rc::new(move |env, size, _| art::fail(env, size, i))),
        "rule.easiest" => all(&|i| Rc::new(move |env, size, _| art::fail(env, size, if i == 0 { 1 } else { 0 }))),
        "ddi.score" => all(&|i| Rc::new(move |env, size, _| art::score(env, size, i == 1))),
        "chart_ratings" => all(&|i| Rc::new(move |env, size, _| art::radar(env, size, [5, 7, 8][i.min(2)]))),
        "simplify_center" => all(&|i| Rc::new(move |env, size, _| art::center(env, size, i))),
        "room_ahead" => all(&|i| Rc::new(move |env, size, _| art::ahead(env, size, i))),
        "twitch_chat" | "rule.twitch_chat" => all(&|i| Rc::new(move |env, size, _| art::chat(env, size, i))),
        "chat_emotes_from" => all(&|i| Rc::new(move |env, size, _| art::emotes(env, size, i == 1))),
        "reduced_motion" => all(&|i| Rc::new(move |env, size, _| art::motion(env, size, i))),
        "rule.charts" => all(&|i| Rc::new(move |env, size, _| art::ladder(env, size, i == 1))),
        "rule.points" => all(&|i| {
            // A large field, where the choice shows.
            let awards = ddi_room::awards::TopBiased::awards(ddi_room::PointsBias::ALL[i.min(2)], 36)
                .unwrap_or_default();
            Rc::new(move |env, size, _| art::points(env, size, &awards))
        }),
        "rule.choice" => all(&|i| Rc::new(move |env, size, _| art::choice(env, size, i == 1))),
        "rule.repeats" => all(&|i| Rc::new(move |env, size, _| art::repeats(env, size, i))),
        "rule.host_leaves" => all(&|i| Rc::new(move |env, size, _| art::host_leaves(env, size, i == 1))),
        "rule.who_adds" => all(&|i| Rc::new(move |env, size, _| art::who_adds(env, size, i == 1))),
        "rule.when_full" => all(&|i| Rc::new(move |env, size, _| art::when_full(env, size, i == 1))),
        "rule.twitch_bans" => all(&|i| Rc::new(move |env, size, _| art::bans(env, size, i))),
        "rule.policy" => all(&|i| Rc::new(move |env, size, _| art::policy(env, size, i))),
        _ => vec![None; n],
    }
}

/// The share of the life a miss takes at DDI's `difficulty`.
fn miss_share(difficulty: ddi_engine::rules::ddi::Difficulty) -> f32 {
    use ddi_engine::rules::ddi::{LIFE_MAX, LIFE_MISS};
    (LIFE_MISS * difficulty.loss_factor() / LIFE_MAX) as f32
}
