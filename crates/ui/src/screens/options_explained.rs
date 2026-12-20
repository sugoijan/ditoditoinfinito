//! Settings' Explained choosers (round ST5, plan `ui-levels`,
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
//! | Turn | a phrase played through each turn by the game itself, drawn in the player's skin (round PX-A, `super::options_scenes`) |
//! | Scroll action | notes stepping across the lanes, played and drawn by the game under each action, moving |
//! | Dancing☆Onigiri's Gauge, Excessive | the game's own play of hits, misses and early stray presses under each choice, its gauge and judgments drawn by the HUD (round PX-A) |
//! | Holds | a hold judged at its end, or at ticks while held |
//! | Life, Battery lives | a bar, or so many lives |
//! | Life difficulty, DDR gauge | one made-up run of judgments through each value's own gauge, the engine's: the life over it on one scale for every tile, or the lives left (round LR, `super::options_gauges`) |
//! | Fail | the song's line, where an empty life ends it |
//! | Song ending | the song's music as its loudness along it, the notes over its first part and where the play ends (round SE, `art::song_end`) |
//! | Score display | the number as the play shows it |
//! | Chart ratings | the radar it comes with |
//! | Without center | the charts a song has, and those added |
//! | Room songs ahead | the room's songs, those fetched ahead lit |
//! | Twitch chat in rooms, Show my Twitch chat | the chat behind the lanes |
//! | Emotes from | one set of emotes, or four |
//! | A room's Charts, When life runs out, Points, Song choice, Repeats | what happens, drawn simply (Points from the award table itself) |
//! | If the host leaves, Who can add songs, When the list is full, Twitch bans | the room's own screens under each value: its players panel, its song list's tabs, status line and rows, the notice someone kept out or left by a closed room gets (round PX-K, `super::options_room_art`) |
//! | Targeting | the player's attack going where the policy sends it, drawn by the game as a stage draws it (round PX-K, `super::options_battle::policy`) |
//! | Reduced motion | three frames of the start menu's title and rain: coming in and moving on, or held still |
//!
//! Words alone (a diagram would only repeat the sentence): Charts with
//! their own speed, Rules for each chart, Background videos, the
//! announcer, Language, Graphics, Stage results.

use std::rc::Rc;

use ddi_engine::rules::Ruleset;
use ddi_l10n::UiText;
use ddi_l10n::msg::options as m;

use super::chooser::{DrawFn, Liveness, Picture, Spec, Tile};
use super::data::OptionDef;
use super::options_choosers::Make;
use super::options_explained_art as art;
use super::options_room_art as room_art;
use super::options_model::{OptionsModel, SystemMotion};
use crate::state::settings::Settings;

/// What an Explained tile draws over its sentence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Diagram {
    /// A drawing of what the choice means.
    Drawn,
    /// None: the sentence says it all.
    None,
}

/// What an Explained row's tiles say under their names.
#[derive(Clone, Copy)]
enum Says {
    /// A message a value, in the values' order.
    Each(&'static [fn() -> UiText]),
    /// Made from the model and the row (`key` the row's,
    /// [`super::options_room::rule_key`]).
    Made(fn(&OptionsModel, &str, &OptionDef) -> Vec<String>),
    /// The words a room's rule says under its row for each value
    /// ([`super::options_room::explains`]).
    Room,
    /// Nothing: a number says itself.
    Nothing,
}

/// What an Explained row's tiles draw over their sentences.
#[derive(Clone, Copy)]
enum Draws {
    /// A drawing a value, made from its index.
    Each(fn(usize) -> DrawFn),
    /// Every value's, made from the model and the row (those `Make` says,
    /// the rest `None`).
    Made(fn(&OptionsModel, &str, &OptionDef, Make) -> Vec<Option<DrawFn>>),
    /// None ([`Diagram::None`]): the sentence says it all.
    Nothing,
    /// A picture the game draws a value (round PX-G: Without center's
    /// chart beside its version, `super::options_versions`), made from
    /// the model, the row's id and the value.
    Stills(fn(&OptionsModel, &str, usize) -> Option<Picture>),
    /// A scene the game plays and draws, a value (round PX-A,
    /// `super::options_scenes`), its tiles moving as the row's liveness
    /// says.
    Scene(Liveness),
    /// A picture a value made from the model (moving or not), its tiles
    /// moving as the liveness says (round PX-M: Reduced motion's, which
    /// follow what the system says now).
    Pictures(fn(&OptionsModel, usize) -> Option<Picture>, Liveness),
}

/// A row that opens an Explained chooser: its key (a room's rule and
/// When you host's by `rule.` and their key), its diagram's natural size
/// and the most tiles a line has, what its tiles say and what they draw.
struct Row {
    key: &'static str,
    size: ([f32; 2], usize),
    says: Says,
    draws: Draws,
}

/// A diagram's size where a row names none of its own.
const WIDE: ([f32; 2], usize) = ([370.0, 170.0], 3);
/// No picture: a tile is its name and its sentence.
const WORDS: ([f32; 2], usize) = ([240.0, 0.0], 4);

/// The rows that open an Explained chooser, those with a diagram first.
const ROWS: &[Row] = &[
    Row {
        key: "ddi.difficulty",
        size: WIDE,
        says: Says::Each(DIFFICULTY),
        draws: Draws::Made(windows),
    },
    Row {
        key: "judge",
        size: ([210.0, 90.0], 5),
        says: Says::Made(levels),
        draws: Draws::Made(windows),
    },
    Row {
        key: "ruleset",
        size: ([270.0, 100.0], 4),
        says: Says::Made(rulesets),
        draws: Draws::Made(windows),
    },
    Row {
        key: "danoni.range",
        size: WIDE,
        says: Says::Nothing,
        draws: Draws::Made(windows),
    },
    Row {
        key: "turn",
        size: ([200.0, 300.0], 5),
        says: Says::Each(&[
            m::explain_turn_off,
            m::explain_turn_mirror,
            m::explain_turn_left,
            m::explain_turn_right,
            m::explain_turn_shuffle,
        ]),
        draws: Draws::Scene(Liveness::Focused),
    },
    Row {
        key: "scroll_action",
        size: ([210.0, 330.0], 4),
        says: Says::Each(&[
            m::explain_scroll_normal,
            m::explain_scroll_boost,
            m::explain_scroll_brake,
            m::explain_scroll_wave,
        ]),
        draws: Draws::Scene(Liveness::All),
    },
    Row {
        key: "holds",
        size: (super::options_judged::PICTURE, 3),
        says: Says::Each(&[m::explain_holds_game, m::explain_holds_dance, m::explain_holds_ticked]),
        draws: Draws::Scene(Liveness::Stills),
    },
    Row {
        key: "life_type",
        size: ([270.0, 130.0], 4),
        says: Says::Each(&[m::explain_life_bar, m::explain_life_battery]),
        draws: Draws::Each(|i| Rc::new(move |env, size, _| art::life(env, size, i == 1))),
    },
    Row {
        key: "life",
        size: ([270.0, 130.0], 4),
        says: Says::Made(levels),
        draws: Draws::Made(life_courses),
    },
    Row {
        key: "ddr_gauge",
        size: ([270.0, 130.0], 4),
        says: Says::Made(ddr_gauges),
        draws: Draws::Made(ddr_courses),
    },
    Row {
        key: "lives",
        size: ([150.0, 80.0], 5),
        says: Says::Nothing,
        draws: Draws::Each(|i| Rc::new(move |env, size, _| art::lives(env, size, i + 1))),
    },
    Row {
        key: "fail",
        size: (super::options_judged::PICTURE, 2),
        says: Says::Each(&[
            m::explain_fail_immediate,
            m::explain_fail_delayed,
            m::explain_fail_end,
            m::explain_fail_off,
        ]),
        draws: Draws::Scene(Liveness::Stills),
    },
    Row {
        key: "song_ending",
        size: ([340.0, 150.0], 2),
        says: Says::Each(&[m::explain_song_ending_after, m::explain_song_ending_music]),
        draws: Draws::Each(|i| Rc::new(move |env, size, _| art::song_end(env, size, i == 1, 0.0))),
    },
    Row {
        key: "ddi.score",
        size: ([300.0, 150.0], 4),
        says: Says::Each(&[m::explain_score_score, m::explain_score_percent]),
        draws: Draws::Each(|i| Rc::new(move |env, size, _| art::score(env, size, i == 1))),
    },
    Row {
        key: "chart_ratings",
        size: ([300.0, 150.0], 4),
        says: Says::Each(&[
            m::explain_ratings_song,
            m::explain_ratings_msd,
            m::explain_ratings_ddi,
        ]),
        draws: Draws::Each(|i| Rc::new(move |env, size, _| art::radar(env, size, [5, 7, 8][i.min(2)]))),
    },
    Row {
        key: "simplify_center",
        size: (super::options_versions::CENTER_PICTURE, 3),
        says: Says::Each(&[
            m::explain_center_off,
            m::explain_center_missing,
            m::explain_center_all,
        ]),
        draws: Draws::Stills(|model, row, i| {
            super::options_versions::picture(row, i, &model.preview_settings_with(row, i))
        }),
    },
    Row {
        key: "room_ahead",
        size: WIDE,
        says: Says::Each(&[
            m::explain_ahead_everything,
            m::explain_ahead_likely,
            m::explain_ahead_off,
        ]),
        draws: Draws::Each(|i| Rc::new(move |env, size, _| art::room_songs(env, size, i))),
    },
    Row {
        key: "twitch_chat",
        size: ([352.0, 198.0], 3),
        says: Says::Each(&[
            m::explain_chat_off,
            m::explain_chat_emotes,
            m::explain_chat_messages,
        ]),
        draws: Draws::Scene(Liveness::Focused),
    },
    Row {
        key: "chat_emotes_from",
        // Twitch chat in rooms' stage and chat (round PX-M), as its tiles.
        size: ([400.0, 225.0], 2),
        says: Says::Each(&[m::explain_emotes_twitch, m::explain_emotes_others]),
        draws: Draws::Scene(Liveness::All),
    },
    Row {
        key: "reduced_motion",
        size: ([300.0, 290.0], 3),
        // As the system's sentence says where the system is not asked
        // (round PX-M).
        says: Says::Made(|model, _, _| {
            let system = if model.world.system_motion == SystemMotion::Unknown {
                m::explain_motion_unknown()
            } else {
                m::explain_motion_system()
            };
            [system, m::explain_motion_on(), m::explain_motion_off()]
                .into_iter()
                .map(String::from)
                .collect()
        }),
        // The start menu's title, rain and focused choice (round PX-K's
        // frames): Off moving, On held, As the system as the system says
        // now (round PX-M); never moving while the player's own reduced
        // motion is in effect (the frames, and a line that it would move).
        draws: Draws::Pictures(motion_picture, Liveness::All),
    },
    Row {
        key: "rule.difficulty",
        size: WIDE,
        says: Says::Each(DIFFICULTY),
        draws: Draws::Made(windows),
    },
    Row {
        key: "rule.charts",
        size: WIDE,
        says: Says::Room,
        draws: Draws::Each(|i| Rc::new(move |env, size, _| art::ladder(env, size, i == 1))),
    },
    Row {
        key: "rule.easiest",
        size: (super::options_scenes::STAGE, 2),
        says: Says::Room,
        draws: Draws::Scene(Liveness::Focused),
    },
    Row {
        key: "rule.points",
        size: WIDE,
        says: Says::Room,
        draws: Draws::Each(|i| {
            // A large field, where the choice shows.
            let awards = ddi_room::awards::TopBiased::awards(ddi_room::PointsBias::ALL[i.min(2)], 36)
                .unwrap_or_default();
            Rc::new(move |env, size, _| art::points(env, size, &awards))
        }),
    },
    Row {
        key: "rule.choice",
        size: WIDE,
        says: Says::Room,
        draws: Draws::Each(|i| Rc::new(move |env, size, _| art::choice(env, size, i == 1))),
    },
    Row {
        key: "rule.repeats",
        size: WIDE,
        says: Says::Room,
        draws: Draws::Each(|i| Rc::new(move |env, size, _| art::repeats(env, size, i))),
    },
    Row {
        key: "rule.host_leaves",
        size: ([320.0, 200.0], 2),
        says: Says::Room,
        draws: Draws::Each(|i| Rc::new(move |env, size, _| room_art::host_leaves(env, size, i == 1))),
    },
    Row {
        key: "rule.who_adds",
        size: ([360.0, 250.0], 2),
        says: Says::Room,
        // The count someone who isn't a host may add is the sentence's.
        draws: Draws::Made(who_adds),
    },
    Row {
        key: "rule.when_full",
        size: ([360.0, 250.0], 2),
        says: Says::Each(&[m::explain_full_remove, m::explain_full_refuse]),
        draws: Draws::Each(|i| Rc::new(move |env, size, cx| room_art::when_full(env, size, i == 1, cx))),
    },
    Row {
        key: "rule.twitch_bans",
        size: ([340.0, 160.0], 3),
        says: Says::Each(&[m::explain_bans_off, m::explain_bans_bans, m::explain_bans_blocks]),
        draws: Draws::Each(|i| Rc::new(move |env, size, _| room_art::bans(env, size, i))),
    },
    Row {
        key: "rule.twitch_chat",
        size: ([352.0, 198.0], 3),
        says: Says::Each(&[
            m::explain_host_chat_off,
            m::explain_host_chat_emotes,
            m::explain_host_chat_messages,
        ]),
        // A room's stage with its chat behind it (round PX-I), as Twitch
        // chat in rooms draws it.
        draws: Draws::Scene(Liveness::Focused),
    },
    Row {
        key: "rule.policy",
        size: ([352.0, 198.0], 3),
        says: Says::Room,
        // The player's attack going where the policy sends it, as a
        // stage draws it (round PX-K).
        draws: Draws::Scene(Liveness::Focused),
    },
    Row {
        key: "stage_results",
        size: WORDS,
        says: Says::Each(&[
            m::explain_stage_results_split,
            m::explain_stage_results_combined,
        ]),
        draws: Draws::Nothing,
    },
    Row {
        key: "speed_source",
        size: WORDS,
        says: Says::Each(&[m::explain_speed_source_mine, m::explain_speed_source_chart]),
        draws: Draws::Nothing,
    },
    Row {
        key: "ruleset_mode",
        size: WORDS,
        says: Says::Each(&[
            m::explain_ruleset_mode_preset,
            m::explain_ruleset_mode_game,
            m::explain_ruleset_mode_danoni,
        ]),
        draws: Draws::Nothing,
    },
    Row {
        key: "danoni.gauge",
        size: ([200.0, 250.0], 5),
        says: Says::Made(danoni_gauges),
        draws: Draws::Scene(Liveness::Focused),
    },
    Row {
        key: "danoni.excessive",
        size: ([260.0, 260.0], 3),
        says: Says::Each(&[
            m::explain_excessive_chart,
            m::explain_excessive_off,
            m::explain_excessive_on,
        ]),
        draws: Draws::Scene(Liveness::All),
    },
    Row {
        key: "video",
        size: ([320.0, 180.0], 3),
        says: Says::Each(&[m::explain_video_auto, m::explain_video_on, m::explain_video_off]),
        draws: Draws::Scene(Liveness::Focused),
    },
    Row {
        key: "announcer",
        size: WORDS,
        says: Says::Made(announcers),
        draws: Draws::Nothing,
    },
    Row {
        key: "announcer_lines",
        size: WORDS,
        says: Says::Each(&[
            m::explain_announcer_lines_none,
            m::explain_announcer_lines_sparse,
            m::explain_announcer_lines_normal,
            m::explain_announcer_lines_noisy,
        ]),
        draws: Draws::Nothing,
    },
    Row {
        key: "language",
        size: WORDS,
        says: Says::Made(languages),
        draws: Draws::Nothing,
    },
    Row {
        key: "graphics",
        size: WORDS,
        says: Says::Each(&[m::explain_graphics_auto, m::explain_graphics_webgl2]),
        draws: Draws::Nothing,
    },
];

/// Timing difficulty's sentences (the player's, a room's, When you
/// host's).
const DIFFICULTY: &[fn() -> UiText] = &[
    m::explain_difficulty_easy,
    m::explain_difficulty_normal,
    m::explain_difficulty_hard,
];

/// Row `id`'s entry in [`ROWS`].
fn row_of(id: &str) -> Option<&'static Row> {
    let key = super::options_room::rule_key(id);
    ROWS.iter().find(|r| r.key == key)
}

/// Whether row `id` opens an Explained chooser, and its diagram.
pub fn diagram(id: &str) -> Option<Diagram> {
    row_of(id).map(|r| match r.draws {
        Draws::Nothing => Diagram::None,
        _ => Diagram::Drawn,
    })
}

/// The keys of every row that opens one (the report and the tests).
#[cfg(test)]
pub fn keys() -> Vec<&'static str> {
    ROWS.iter().map(|r| r.key).collect()
}

/// Row `id`'s Explained chooser from `rows` (the rows shown), where it is
/// one and has two choices or more, with the tiles `make` says.
pub fn spec(model: &OptionsModel, id: &str, rows: &[OptionDef], make: Make) -> Option<Spec> {
    let entry = row_of(id)?;
    let row = rows
        .iter()
        .find(|r| r.is_home(id))
        .filter(|r| r.values().len() >= 2)?
        .clone();
    let key = entry.key;
    let n = row.values().len();
    let sentences: Vec<String> = match entry.says {
        Says::Each(each) => each.iter().map(|g| String::from(g())).collect(),
        Says::Made(made) => made(model, key, &row),
        Says::Room => super::options_room::explains(model, key).unwrap_or_default(),
        Says::Nothing => Vec::new(),
    };
    let (picture, columns) = entry.size;
    let mut live = Liveness::Stills;
    let pictures: Vec<Option<Picture>> = match entry.draws {
        Draws::Each(each) => (0..n)
            .map(|i| make.wants(&row, i).then(|| Picture::Drawn(each(i))))
            .collect(),
        Draws::Made(made) => made(model, key, &row, make)
            .into_iter()
            .map(|d| d.map(Picture::Drawn))
            .collect(),
        Draws::Nothing => vec![None; n],
        Draws::Stills(make_one) => (0..n)
            .map(|i| make.wants(&row, i).then(|| make_one(model, &row.id, i)).flatten())
            .collect(),
        Draws::Scene(liveness) => {
            live = liveness;
            super::options_scenes::explained(model, &row.id, n, |i| make.wants(&row, i))
        }
        Draws::Pictures(make_one, liveness) => {
            live = liveness;
            (0..n).map(|i| make.wants(&row, i).then(|| make_one(model, i)).flatten()).collect()
        }
    };
    let tiles = (0..n)
        .filter(|&i| make.wants(&row, i))
        .map(|i| {
            let note = sentences.get(i).cloned().unwrap_or_default();
            let picture = pictures.get(i).cloned().flatten().unwrap_or_else(Picture::words);
            Tile::of(&row, i, note, picture)
        })
        .collect();
    Some(Spec {
        live,
        lead: lead(key, &row),
        // A room's rules say theirs at length (the Rules pop-up's lines).
        notes: if key.starts_with("rule.") { 5 } else { 4 },
        ..Spec::of_row(&row, tiles, picture, columns)
    })
}

/// Reduced motion's value `i` (As the system, On, Off): the start menu's
/// art moving where that value moves it (As the system: where the system
/// asks for nothing, or cannot be asked), else held still (round PX-M).
fn motion_picture(model: &OptionsModel, i: usize) -> Option<Picture> {
    let system = i == 0;
    let moves = match i {
        0 => !model.world.system_motion.reduces(),
        1 => false,
        _ => true,
    };
    Some(if moves {
        Picture::Moving(Rc::new(move |env, size, seconds, cx| {
            art::motion(env, size, art::Motion { system, moves, seconds }, cx)
        }))
    } else {
        Picture::Drawn(Rc::new(move |env, size, cx| {
            art::motion(env, size, art::Motion { system, moves, seconds: 0.0 }, cx)
        }))
    })
}

/// The chooser's lead: the row's description, but where that is the
/// chosen value's own sentence (a room's rules say theirs under their
/// row), only what it says beyond it.
fn lead(key: &str, row: &OptionDef) -> String {
    if super::options_room::says_each(key) {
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

/// The ruleset's own level (4) and Justice say what they are (Judge
/// difficulty, Life difficulty).
fn levels(_: &OptionsModel, key: &str, row: &OptionDef) -> Vec<String> {
    (0..row.values().len())
        .map(|i| match (i, key) {
            (3, _) => String::from(m::explain_level_own()),
            (8, "judge") => String::from(m::explain_judge_justice()),
            _ => String::new(),
        })
        .collect()
}

/// Each ruleset's sentence, by the ruleset its value plays.
fn rulesets(model: &OptionsModel, _: &str, row: &OptionDef) -> Vec<String> {
    settings_each(model, &row.id, row.values().len())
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
        .collect()
}

fn ddr_gauges(_: &OptionsModel, _: &str, row: &OptionDef) -> Vec<String> {
    use ddi_engine::rules::ddr::DdrGauge;
    (0..row.values().len())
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

fn danoni_gauges(model: &OptionsModel, _: &str, row: &OptionDef) -> Vec<String> {
    settings_each(model, &row.id, row.values().len())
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
        .collect()
}

/// The system's language says it is; under each other language's own
/// name, its name in the UI's language where they differ (round PX-L).
fn languages(model: &OptionsModel, _: &str, row: &OptionDef) -> Vec<String> {
    let mut named = model.language_subtitles();
    (0..row.values().len())
        .map(|i| {
            if i == 0 {
                String::from(m::explain_language_system())
            } else {
                named.get_mut(i).map(std::mem::take).unwrap_or_default()
            }
        })
        .collect()
}

/// The announcer's tiles' lines: where each came from (Off is Announcer
/// lines' None since round S10, never a tile).
fn announcers(model: &OptionsModel, _: &str, row: &OptionDef) -> Vec<String> {
    let n = row.values().len();
    settings_each(model, &row.id, n)
        .iter()
        .map(|s| match s.announcer.as_deref() {
            None => String::new(),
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

/// The windows around the beat (Timing difficulty, a room's and When you
/// host's too, Judge difficulty, Ruleset, Dancing☆Onigiri's Judge range),
/// from each value's ruleset's own table.
fn windows(model: &OptionsModel, key: &str, row: &OptionDef, make: Make) -> Vec<Option<DrawFn>> {
    let n = row.values().len();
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
        settings_each(model, &row.id, n)
            .iter()
            .map(|s| {
                let r = ruleset_of(s, key == "danoni.range");
                let loss = (key == "ddi.difficulty").then(|| miss_share(s.ddi.difficulty));
                (art::Windows::of(&r), loss)
            })
            .collect()
    };
    // Every value's table, for the widest window they draw to.
    let widest = tables.iter().map(|(w, _)| w.widest()).fold(0.0f64, f64::max);
    tables
        .into_iter()
        .enumerate()
        .map(|(i, (w, loss))| {
            let d: DrawFn = Rc::new(move |env, size, _| art::windows(env, size, &w, widest, loss));
            make.wants(row, i).then_some(d)
        })
        .collect()
}

/// Life difficulty's diagrams (round LR, [`super::options_gauges`]):
/// each level's own gauge over the same run, the ruleset's own level (4)
/// faint behind the others.
fn life_courses(model: &OptionsModel, _key: &str, row: &OptionDef, make: Make) -> Vec<Option<DrawFn>> {
    use super::options_gauges::{Course, drawings};
    let courses = settings_each(model, &row.id, row.values().len())
        .iter()
        .map(|s| Course::of(&ruleset_of(s, false)))
        .collect();
    let own = usize::from(ddi_engine::rules::StepManiaOptions::DEFAULT_LEVEL - 1);
    drawings(courses, own, |i| make.wants(row, i))
}

/// DDR gauge's diagrams (round LR): each gauge as DDR A plays it over the
/// same run, the normal gauge faint behind the others.
fn ddr_courses(model: &OptionsModel, _key: &str, row: &OptionDef, make: Make) -> Vec<Option<DrawFn>> {
    use super::options_gauges::{Course, ddr_rules, drawings};
    let courses = settings_each(model, &row.id, row.values().len())
        .iter()
        .map(|s| Course::of(&ddr_rules(&s.stepmania, s.stepmania.gauge)))
        .collect();
    drawings(courses, 0, |i| make.wants(row, i))
}

/// Who can add songs' pictures: My songs' line counting the songs
/// someone who isn't a host may add as the sentence beside it does (the
/// room's list, else When you host's, [`super::options_room::list_rules`]).
fn who_adds(model: &OptionsModel, _key: &str, row: &OptionDef, make: Make) -> Vec<Option<DrawFn>> {
    let half = u32::try_from(super::options_room::list_rules(model).per_person()).unwrap_or(u32::MAX);
    (0..row.values().len())
        .map(|i| {
            let d: DrawFn = Rc::new(move |env, size, cx| room_art::who_adds(env, size, i == 1, half, cx));
            make.wants(row, i).then_some(d)
        })
        .collect()
}

/// The share of the life a miss takes at DDI's `difficulty`.
fn miss_share(difficulty: ddi_engine::rules::ddi::Difficulty) -> f32 {
    use ddi_engine::rules::ddi::{LIFE_MAX, LIFE_MISS};
    (LIFE_MISS * difficulty.loss_factor() / LIFE_MAX) as f32
}

#[cfg(test)]
mod motion_tests {
    use std::rc::Rc;

    use super::*;
    use crate::look::Plain;
    use crate::screen::Cx;
    use crate::screens::Env;
    use crate::screens::options_choosers::Make;
    use crate::screens::options_model::World;

    fn model(system_motion: SystemMotion) -> OptionsModel {
        OptionsModel::new(
            Settings::default(),
            World {
                system_motion,
                ..World::default()
            },
        )
    }

    fn row(m: &OptionsModel) -> OptionDef {
        m.data()
            .sections
            .iter()
            .flat_map(|s| s.options.iter())
            .find(|o| o.is_home("reduced_motion"))
            .expect("Reduced motion's row")
            .clone()
    }

    fn drawn(p: &Picture, reduced: bool, seconds: f64) -> String {
        assert!(ddi_l10n::set_language("en"));
        let env = Env::new(Rc::new(Plain), Rc::new(|s: &str| s.to_string()));
        env.reduced_motion.set(reduced);
        let mut cx = Cx::new(
            false,
            ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
            0.0,
            0.0,
            None,
            Rc::default(),
        );
        let a = match p {
            Picture::Moving(f) => f(&env, [300.0, 290.0], seconds, &mut cx),
            Picture::Drawn(f) => f(&env, [300.0, 290.0], &mut cx),
            _ => panic!("a drawing"),
        };
        crate::testing::rounded(&format!("{a:?}"))
    }

    /// Round PX-M: As the system says what the system says now, or that
    /// it cannot be asked; the record's worlds (nothing told) keep the
    /// plain words.
    #[test]
    fn as_the_system_says_the_system_s_setting() {
        assert!(ddi_l10n::set_language("en"));
        let first = |s| row(&model(s)).values()[0].clone();
        assert_eq!(first(SystemMotion::Untold), String::from(m::reduced_motion_system()));
        assert_eq!(first(SystemMotion::Known(true)), "As the system (now On)");
        assert_eq!(first(SystemMotion::Known(false)), "As the system (now Off)");
        assert_eq!(first(SystemMotion::Unknown), String::from(m::reduced_motion_system_unknown()));
        let spec = spec(&model(SystemMotion::Unknown), "reduced_motion", &[row(&model(SystemMotion::Unknown))], Make::All)
            .expect("a chooser");
        assert_eq!(spec.tiles[0].note, String::from(m::explain_motion_unknown()));
    }

    /// Round PX-M: As the system is the system's choice where the shell
    /// told it, and none (motion as it is) where it could not ask.
    #[test]
    fn as_the_system_resolves_to_what_the_system_says() {
        use crate::state::settings::{ReducedMotion, set_system_motion, system_motion};
        for (told, reduced) in [(Some(true), true), (Some(false), false), (None, false)] {
            set_system_motion(told);
            assert_eq!(system_motion(), told);
            assert_eq!(ReducedMotion::Auto.in_effect(), reduced, "{told:?}");
            assert!(ReducedMotion::On.in_effect());
            assert!(!ReducedMotion::Off.in_effect());
            let env = Env::new(Rc::new(Plain), Rc::new(|s: &str| s.to_string()));
            env.follow_motion(ReducedMotion::Auto, told.unwrap_or(false));
            assert_eq!(env.reduced(), reduced);
            env.follow_system_motion(!reduced);
            assert_eq!(env.reduced(), !reduced);
            env.follow_motion(ReducedMotion::Off, false);
            env.follow_system_motion(true);
            assert!(!env.reduced());
        }
        assert!(!set_system_motion(None));
        assert!(set_system_motion(Some(true)));
        set_system_motion(None);
    }

    /// Off moves, On is held, As the system as the system says; a moving
    /// tile changes with its second and is the frames at 0 (its card);
    /// under the player's own reduced motion a moving value's picture says
    /// in a line that it would move.
    #[test]
    fn off_moves_on_holds_and_reduced_motion_holds_off_with_a_line() {
        for (system, moves) in [
            (SystemMotion::Known(false), true),
            (SystemMotion::Known(true), false),
            (SystemMotion::Unknown, true),
        ] {
            let m = model(system);
            let spec = spec(&m, "reduced_motion", &[row(&m)], Make::All).expect("a chooser");
            assert_eq!(spec.live, Liveness::All);
            let p = |i: usize| spec.tiles[i].picture.clone();
            assert_eq!(matches!(p(0), Picture::Moving(_)), moves, "{system:?}");
            assert!(matches!(p(1), Picture::Drawn(_)));
            assert!(matches!(p(2), Picture::Moving(_)));
        }
        let m = model(SystemMotion::Known(false));
        let spec = spec(&m, "reduced_motion", &[row(&m)], Make::All).expect("a chooser");
        let (on, off) = (spec.tiles[1].picture.clone(), spec.tiles[2].picture.clone());
        assert_ne!(drawn(&off, false, 0.0), drawn(&off, false, 1.3));
        assert_eq!(drawn(&off, false, 0.0), drawn(&off, false, 0.0));
        let would = String::from(m::motion_would_move());
        assert!(!drawn(&off, false, 0.0).contains(&would));
        assert!(drawn(&off, true, 0.0).contains(&would));
        assert!(!drawn(&on, true, 0.0).contains(&would));
        // On's three frames are one frame: nothing moves between them.
        let held = drawn(&on, false, 0.0);
        assert!(held.contains("MotionChoice"));
    }
}
