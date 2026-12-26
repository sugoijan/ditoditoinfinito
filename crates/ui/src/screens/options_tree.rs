//! Settings' tree in one table ([`TREE`]; plan `ui-levels`,
//! section 3.3, built in stage 3; seven sections, their groups and second
//! places since round ST1, section 21): the home, then a section, then a
//! group, then a row.
//!
//! The model makes its rows in parts by topic (`OptionsModel`'s `scroll`,
//! `notes`, `display` and the rest, each row with its id, value and
//! level); [`arrange`] takes every row out of them and puts it where the
//! tree says, in the tree's order, the group's name over the first row of
//! each group. A row keeps everything else: its id (which the settings,
//! the shells and the saved position know it by), its words, its values,
//! its level and what a change of it does. Change where a row shows here
//! and nowhere else.
//!
//! A row has one home, the group that places it. A few show in a second
//! place too ([`Branch::also`]): the same row (the same id, words, values,
//! chooser and effect), marked with its home ([`OptionDef::also`]), under
//! a last group of its own in that section. A section's count of changed
//! settings and its Reset count a row once, in its home.
//!
//! The same sections at both levels: a path in instructions ("Settings →
//! General → Show advanced settings") stays true at either. A section with
//! no Basic row shows at Basic only where something in it is changed
//! (`OptionsModel::data`). Sections a shell adds (`World::sections`:
//! desktop's Plugins page) are a group of a section where the tree places
//! them ([`Entry::Shell`]), else sections of their own after the tree's.

use ddi_l10n::UiText;
use ddi_l10n::msg::options as m;

use super::data::{OptionDef, OptionSection, Platform};
use super::options_diagnostics::DIAGNOSTICS;
use super::options_levels::{EXPERIMENTAL, SHOW_ADVANCED};

/// What a group holds, in its order.
#[derive(Clone, Copy, Debug)]
pub enum Entry {
    /// The row with this id, where the model makes it.
    Row(&'static str),
    /// The rows whose ids start with any of these prefixes, in the order
    /// the model makes them (a device's offset and its Forget, a
    /// controller's rows): a family of rows that may be any number.
    Family(&'static [&'static str]),
    /// The rows of the section a shell adds with this id
    /// (`World::sections`: desktop's Plugins), its lead over the first.
    Shell(&'static str),
}

/// A group of rows: its name, written over its first row, and its rows.
#[derive(Clone, Copy, Debug)]
pub struct Group {
    pub name: fn() -> UiText,
    pub entries: &'static [Entry],
}

/// A section: its id (its English name, which the saved position, the
/// count's row and the tests know it by), its name as it shows, what is
/// in it in a few words (its tile on the home), the row whose value its
/// tile shows, the rows whose choice its tile's picture shows, the ids of
/// the sections whose rows it took (`was`: a position saved before lands
/// here when its row is not shown), its groups, and the rows of other
/// sections it shows again at its end.
#[derive(Clone, Copy, Debug)]
pub struct Branch {
    pub id: &'static str,
    pub name: fn() -> UiText,
    pub about: fn(Platform) -> UiText,
    pub glance: Option<&'static str>,
    /// The rows whose current choice its tile's picture shows: the first
    /// of them the section shows in its home with a drawing of the 2D
    /// pass, or [`HOME_STILL`]'s still (round ST4; the home asks for no
    /// more stills than that one).
    pub picture: &'static [&'static str],
    pub was: &'static [&'static str],
    pub groups: &'static [Group],
    pub also: &'static [&'static str],
}

use Entry::{Family, Row, Shell};

/// The one row whose still a section's tile shows (Mock G): the arrows.
pub const HOME_STILL: &str = "noteskin";

/// Settings' sections, in their order (plan `ui-levels`, 21).
pub const TREE: &[Branch] = &[
    // Round ST3: while the player is in a room (Settings opened from it),
    // the room's rules and settings and their own part, first; gone (no
    // rows) out of a room (`super::options_room`).
    Branch {
        id: "Room",
        name: m::section_room,
        about: |_| m::about_room(),
        glance: None,
        picture: &["room.attacks", "room.stages"],
        was: &[],
        groups: &[
            Group {
                name: m::group_match_rules,
                entries: &[
                    Row("room.dest"),
                    Row("room.stages"),
                    Row("room.difficulty"),
                    Row("room.boos"),
                    Row("room.attacks"),
                    Row("room.shocks"),
                    Row("room.at_once"),
                    Row("room.charts"),
                    Row("room.easiest"),
                    Row("room.points"),
                    Row("room.choice"),
                    Row("room.repeats"),
                    Row("room.mid_match"),
                    Row("room.cpus"),
                    Row("room.apply"),
                ],
            },
            Group {
                name: m::group_room_settings,
                entries: &[
                    Row("room.host_leaves"),
                    Row("room.who_adds"),
                    Row("room.list_size"),
                    Row("room.when_full"),
                    Row("room.twitch_bans"),
                    Row("room.twitch_chat"),
                    Row("room.audience"),
                ],
            },
            Group {
                name: m::group_you,
                entries: &[Row("room.intent"), Row("room.policy")],
            },
            Group {
                name: m::group_host_keep,
                entries: &[Row("room.keep")],
            },
        ],
        also: &[],
    },
    // Per play: the start prompt's rows come from here.
    Branch {
        id: "Gameplay",
        name: m::section_gameplay,
        about: |_| m::about_gameplay(),
        glance: Some("speed"),
        picture: &["reverse"],
        was: &["Play", "Rules", "Scroll", "Notes"],
        groups: &[
            Group {
                name: m::group_speed,
                entries: &[
                    Row("speed"),
                    Row("reverse"),
                    Row("speed_source"),
                    Row("scroll_action"),
                ],
            },
            Group {
                name: m::group_easier,
                entries: &[
                    Row("cut"),
                    Row("at_once"),
                    Row("no_holds"),
                    Row("no_stretch"),
                ],
            },
            Group {
                name: m::group_twists,
                entries: &[
                    Row("turn"),
                    Row("appearance"),
                    Row("lane_cover"),
                    Row("cover_sudden"),
                    Row("cover_hidden"),
                ],
            },
            Group {
                name: m::group_strict,
                entries: &[Row("ddi.difficulty"), Row("ddi.practice"), Row("ddi.boos")],
            },
            // When a play ends and its results open (round SE): before
            // the other rulesets' rows (Fail among them), shown under
            // every ruleset.
            Group {
                name: m::group_song_end,
                entries: &[Row("song_ending"), Row("song_end_fade")],
            },
            Group {
                name: m::group_rulesets,
                entries: &[
                    Row("ruleset_mode"),
                    Row("ruleset"),
                    Row("holds"),
                    Row("fail"),
                    Row("life"),
                    Row("judge"),
                    Row("life_type"),
                    Row("lives"),
                    Row("ddr_gauge"),
                    Row("rejudge"),
                ],
            },
            // Their labels ("Gauge", "Judge range") say whose they are
            // only under this name.
            Group {
                name: m::group_danoni,
                entries: &[
                    Row("danoni.gauge"),
                    Row("danoni.range"),
                    Row("danoni.excessive"),
                ],
            },
        ],
        also: &["start_countdown"],
    },
    // How a play looks: the notes, what is drawn around them, the
    // backgrounds, the hand; the preview's home.
    Branch {
        id: "Look",
        name: m::section_look,
        about: |_| m::about_look(),
        glance: Some("noteskin"),
        picture: &[HOME_STILL],
        was: &["Arrows", "Screen", "Backgrounds", "Display"],
        groups: &[
            Group {
                name: m::group_arrows,
                entries: &[
                    Row("noteskin"),
                    Family(&["skin."]),
                    Row("noteskin.remove"),
                    Row("pump_noteskin"),
                    Row("pump_noteskin.remove"),
                    Family(&["pump_skin."]),
                ],
            },
            Group {
                name: m::group_field,
                entries: &[
                    Row("field_place"),
                    Row("ddi.words"),
                    Row("ddi.score"),
                    Row("ghost"),
                    Row("lyrics"),
                    Row("show_deltas"),
                    Row("receptor_snap"),
                ],
            },
            Group {
                name: m::group_background,
                entries: &[
                    Row("bg_brightness"),
                    Row("field_filter"),
                    Row("video"),
                    Row("random_movies"),
                    Row("generated_background"),
                    Row("generated_over_pictures"),
                    Row("generated_palette"),
                    Row("background_frame"),
                ],
            },
            Group {
                name: m::group_hand,
                entries: &[
                    Row("dancing_hand"),
                    Row("hand_layout"),
                    Row("hand_frame_width"),
                    Row("hand_frame_height"),
                ],
            },
        ],
        also: &[
            "reduced_motion",
            "opponent_fields",
            "dancing_hand_multiplayer",
        ],
    },
    Branch {
        id: "Sound",
        name: m::section_sound,
        about: |_| m::about_sound(),
        glance: Some("volume"),
        picture: &["volume"],
        was: &["Timing"],
        groups: &[
            Group {
                name: m::group_volume,
                entries: &[Row("volume"), Row("sample")],
            },
            Group {
                name: m::group_game_sounds,
                entries: &[Row("assist_clap"), Row("mine_sound")],
            },
            Group {
                name: m::group_announcer,
                entries: &[
                    Row("announcer"),
                    Row("announcer_lines"),
                    Row("announcer.language"),
                    Family(&["announcer.tag."]),
                    Family(&["announcer.param."]),
                    Row("announcer_volume"),
                    Row("announcer.remove"),
                    Row("announcer.studio"),
                ],
            },
            Group {
                name: m::group_in_time,
                entries: &[Row("calibrate"), Row("audio_offset"), Row("visual_offset")],
            },
            Group {
                name: m::group_known_devices,
                entries: &[Row("sound_output"), Family(&["profile."])],
            },
        ],
        also: &[],
    },
    // Each controller's rows under its own name.
    Branch {
        id: "Controls",
        name: m::section_controls,
        about: |_| m::about_controls(),
        glance: None,
        picture: &["touch_controls"],
        was: &[],
        groups: &[
            Group {
                name: m::group_keyboard,
                entries: &[
                    Row("bind_layout"),
                    Row("bind.any"),
                    Row("keys"),
                    Family(&["keys.lane."]),
                ],
            },
            Group {
                name: m::group_touch,
                entries: &[Row("touch_controls"), Row("touch_hand"), Row("touch_size")],
            },
            Group {
                name: m::group_controllers,
                entries: &[
                    Row("fast_pad_poll"),
                    Row("pads.none"),
                    Family(&["pad.", "pad_style."]),
                ],
            },
        ],
        also: &["calibrate"],
    },
    // What song select offers, how it starts a song, and where its songs
    // come from (desktop's folders and plugins).
    Branch {
        id: "Songs",
        name: m::section_songs,
        about: |p| m::about_songs(p.l10n()),
        glance: Some("start_countdown"),
        picture: &["start_countdown"],
        was: &["Song list", "Plugins"],
        groups: &[
            Group {
                name: m::group_before_song,
                entries: &[Row("start_countdown"), Row("chart_ratings")],
            },
            Group {
                name: m::group_more_charts,
                entries: &[
                    Row("simplify_onigiri"),
                    Row("simplify_center"),
                    Row("convert_pump_single"),
                    Row("convert_five_keys"),
                ],
            },
            Group {
                name: m::group_song_sources,
                entries: &[Family(&["folders."]), Shell("Plugins")],
            },
        ],
        also: &[],
    },
    Branch {
        id: "Multiplayer",
        name: m::section_multiplayer,
        about: |_| m::about_multiplayer(),
        glance: None,
        picture: &["dancing_hand_multiplayer", "chat_names"],
        was: &[],
        groups: &[
            Group {
                name: m::group_stage,
                entries: &[
                    Row("opponent_fields"),
                    Row("dancing_hand_multiplayer"),
                    Row("stage_results"),
                ],
            },
            Group {
                name: m::group_room_songs,
                entries: &[Row("room_ahead")],
            },
            Group {
                name: m::group_twitch_chat,
                entries: &[
                    Row("twitch_chat"),
                    Row("chat_style"),
                    Row("chat_names"),
                    Row("chat_emotes_from"),
                    Row("chat_opacity"),
                ],
            },
            // Round ST3: what a new room of the player's starts with.
            Group {
                name: m::group_host_rules,
                entries: &[
                    Row("host.stages"),
                    Row("host.difficulty"),
                    Row("host.boos"),
                    Row("host.attacks"),
                    Row("host.shocks"),
                    Row("host.at_once"),
                    Row("host.charts"),
                    Row("host.easiest"),
                    Row("host.points"),
                    Row("host.choice"),
                    Row("host.repeats"),
                    Row("host.mid_match"),
                    Row("host.cpus"),
                ],
            },
            Group {
                name: m::group_host_room,
                entries: &[
                    Row("host.host_leaves"),
                    Row("host.who_adds"),
                    Row("host.list_size"),
                    Row("host.when_full"),
                    Row("host.twitch_bans"),
                    Row("host.twitch_chat"),
                ],
            },
        ],
        also: &["twitch"],
    },
    // The switch between the two levels first; sharing (behind its switch
    // on the experimental settings screen, the plan's stage 4) at
    // Advanced.
    Branch {
        id: "General",
        name: m::section_general,
        about: |_| m::about_general(),
        glance: Some("language"),
        picture: &["cursor_style", "show_advanced"],
        was: &["Interface", "Data", "Sharing", "Level"],
        groups: &[
            Group {
                name: m::group_level_language,
                entries: &[Row(SHOW_ADVANCED), Row("language")],
            },
            Group {
                name: m::group_menus,
                entries: &[
                    Row("reduced_motion"),
                    Row("cursor_style"),
                    Row("cursor_size"),
                ],
            },
            Group {
                name: m::group_your_data,
                entries: &[
                    Row("history.export"),
                    Row("reset.settings"),
                    Row("reset.songs"),
                    Row("reset.everything"),
                ],
            },
            Group {
                name: m::group_online_privacy,
                entries: &[
                    Row("twitch"),
                    Row("usage_stats"),
                    Row("error_reports"),
                    Row("privacy"),
                    Row("terms"),
                    Family(&["share."]),
                ],
            },
            Group {
                name: m::group_troubleshooting,
                entries: &[
                    Row("graphics"),
                    Row("debug"),
                    Row("demo"),
                    // Where the diagnostics' row shows: one line to move.
                    Row(DIAGNOSTICS),
                    Row(EXPERIMENTAL),
                ],
            },
        ],
        also: &[],
    },
];

/// The section a position saved under section `id` lands in: `id`'s own,
/// or the one that took its rows.
pub fn section_for(id: &str) -> Option<&'static str> {
    TREE.iter()
        .find(|b| b.id == id || b.was.contains(&id))
        .map(|b| b.id)
}

/// The tree's branch with id `id`.
pub fn branch(id: &str) -> Option<&'static Branch> {
    TREE.iter().find(|b| b.id == id)
}

/// The section a shell's section `id` is a group of, where the tree
/// places it.
pub fn shell_home(id: &str) -> Option<&'static str> {
    TREE.iter()
        .find(|b| {
            b.groups
                .iter()
                .flat_map(|g| g.entries)
                .any(|e| matches!(e, Shell(s) if *s == id))
        })
        .map(|b| b.id)
}

/// Whether row `id` is what `entry` places.
fn takes(entry: &Entry, id: &str) -> bool {
    match entry {
        Row(r) => *r == id,
        Family(prefixes) => prefixes.iter().any(|p| id.starts_with(p)),
        Shell(_) => false,
    }
}

/// A group's name as a heading over rows: in capitals where the script
/// has them (the rows' headings always were).
pub fn heading_text(name: &str) -> String {
    name.to_uppercase()
}

/// The tree's sections from the model's parts and the shell's sections:
/// each row where [`TREE`] places it, the group's name over the first row
/// of each group (its heading; a row that is not first keeps its own, a
/// controller's name), the rows of other sections the branch shows again
/// at its end ([`Branch::also`]), a section the tree has that ends up
/// empty left out, then the shell's sections the tree does not place. A
/// row the tree does not place (none should: a test holds every row to
/// it) goes to the end of the section that took its part, so that nothing
/// is ever lost.
pub fn arrange(
    parts: Vec<OptionSection>,
    shell: &[OptionSection],
    platform: Platform,
) -> Vec<OptionSection> {
    let mut pool: Vec<(String, Option<OptionDef>)> = parts
        .into_iter()
        .flat_map(|s| {
            let id = s.id;
            s.options.into_iter().map(move |o| (id.clone(), Some(o)))
        })
        .collect();
    let mut placed_shell: Vec<&str> = Vec::new();
    let mut out: Vec<OptionSection> = TREE
        .iter()
        .map(|branch| {
            let mut rows = Vec::new();
            for group in branch.groups {
                let name: String = (group.name)().into();
                let first = rows.len();
                for entry in group.entries {
                    if let Shell(id) = entry {
                        let Some(s) = shell.iter().find(|s| s.id == *id) else {
                            continue;
                        };
                        placed_shell.push(id);
                        let at = rows.len();
                        rows.extend(s.options.iter().cloned());
                        // Its name over its first row, its lead under it.
                        if let Some(o) = rows.get_mut(at) {
                            if o.heading.is_none() && !s.name.is_empty() {
                                o.heading = Some(heading_text(&s.name));
                            }
                            if o.lead.is_empty() {
                                o.lead = s.lead.clone();
                            }
                        }
                        continue;
                    }
                    for (_, slot) in pool.iter_mut() {
                        if slot.as_ref().is_some_and(|o| takes(entry, &o.id)) {
                            rows.push(slot.take().expect("checked"));
                        }
                    }
                }
                for o in &mut rows[first..] {
                    o.group = name.clone();
                }
                if let Some(o) = rows.get_mut(first) {
                    o.heading = Some(heading_text(&name));
                }
            }
            OptionSection {
                id: branch.id.into(),
                name: (branch.name)().into(),
                options: rows,
                about: (branch.about)(platform).into(),
                ..OptionSection::default()
            }
        })
        .collect();
    for (part, slot) in pool {
        let Some(o) = slot else { continue };
        let to = section_for(&part).unwrap_or("General");
        if let Some(s) = out.iter_mut().find(|s| s.id == to) {
            s.options.push(o);
        }
    }
    // Second places: the row as its home shows it, marked with its home.
    let also_name: String = m::group_also().into();
    for (i, branch) in TREE.iter().enumerate() {
        let mut more: Vec<OptionDef> = Vec::new();
        for id in branch.also {
            let home = out
                .iter()
                .find(|s| s.options.iter().any(|o| o.is_home(id)));
            let Some(home) = home.filter(|s| s.id != branch.id) else {
                continue;
            };
            let Some(o) = home.options.iter().find(|o| o.id == *id) else {
                continue;
            };
            let mut o = o.clone();
            o.also = Some(home.id.clone());
            o.heading = None;
            o.lead = String::new();
            o.group = also_name.clone();
            more.push(o);
        }
        if let Some(first) = more.first_mut() {
            first.heading = Some(heading_text(&also_name));
        }
        out[i].options.extend(more);
    }
    // What each tile glances at: the value of its row, as its home shows it.
    for (i, branch) in TREE.iter().enumerate() {
        out[i].glance = branch
            .glance
            .and_then(|id| out[i].options.iter().find(|o| o.is_home(id)))
            .map(|o| o.value().to_string())
            .unwrap_or_default();
    }
    out.retain(|s| !s.options.is_empty());
    out.extend(
        shell
            .iter()
            .filter(|s| !placed_shell.contains(&s.id.as_str()))
            .cloned()
            .map(|mut s| {
                // Its lead over its first row, as a group's is.
                if let Some(o) = s.options.first_mut()
                    && o.lead.is_empty()
                {
                    o.lead = std::mem::take(&mut s.lead);
                }
                s
            }),
    );
    out
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;
    use std::rc::Rc;

    use ddi_platform::storage::{self, MemoryStore};

    use super::*;
    use crate::state::settings::Level;

    fn entries(b: &Branch) -> impl Iterator<Item = &Entry> {
        b.groups.iter().flat_map(|g| g.entries)
    }

    /// Every row the model makes is placed by an entry of the tree (none
    /// falls to the end of a section unseen), and no entry places a row
    /// of another's: an id has one home. A second place is the same row,
    /// marked with that home.
    #[test]
    fn the_tree_places_every_row_once() {
        storage::install(Rc::new(MemoryStore::default()));
        for m in super::super::options_levels::tests::fullest() {
            let d = m.data_at(Level::Advanced);
            for s in &d.sections {
                let branch = TREE.iter().find(|b| b.id == s.id);
                for o in &s.options {
                    let Some(branch) = branch else {
                        continue;
                    };
                    if let Some(home) = &o.also {
                        assert!(branch.also.contains(&o.id.as_str()), "{} in {}", o.id, s.id);
                        let home = d.sections.iter().find(|h| h.id == *home).expect("its home");
                        let first = home.options.iter().find(|h| h.id == o.id).expect("there");
                        assert_eq!(first.also, None);
                        assert_eq!((&first.label, &first.kind), (&o.label, &o.kind));
                        continue;
                    }
                    let placed: Vec<&Entry> = entries(branch).filter(|e| takes(e, &o.id)).collect();
                    assert_eq!(placed.len(), 1, "{} in {}: {placed:?}", o.id, s.id);
                    let elsewhere = TREE
                        .iter()
                        .filter(|b| b.id != s.id)
                        .any(|b| entries(b).any(|e| takes(e, &o.id)));
                    assert!(!elsewhere, "{} placed twice", o.id);
                    assert!(!o.group.is_empty(), "{} in no group", o.id);
                }
            }
        }
        // Ids and the sections' former ids are distinct.
        let mut seen = HashSet::new();
        for b in TREE {
            assert!(seen.insert(b.id), "{}", b.id);
            for w in b.was {
                assert!(seen.insert(*w), "{w}");
            }
        }
    }

    /// The decided tree at Advanced on the web, a fresh player's: seven
    /// sections in their order, the switch first in General, each group's
    /// name over its first row, the second places last.
    #[test]
    fn the_sections_are_the_decided_seven() {
        storage::install(Rc::new(MemoryStore::default()));
        let m = super::super::options_model::OptionsModel::new(
            crate::state::settings::Settings::default(),
            super::super::options_model::World::default(),
        );
        let d = m.data_at(Level::Advanced);
        let ids: Vec<&str> = d.sections.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "Gameplay",
                "Look",
                "Sound",
                "Controls",
                "Songs",
                "Multiplayer",
                "General"
            ]
        );
        let names: Vec<&str> = d.sections.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names[6], "General");
        let general = &d.sections[6].options;
        assert_eq!(general[0].id, SHOW_ADVANCED);
        assert_eq!(general[0].heading.as_deref(), Some("LEVEL AND LANGUAGE"));
        let graphics = general.iter().position(|o| o.id == "graphics").unwrap();
        assert_eq!(general[graphics].heading.as_deref(), Some("TROUBLESHOOTING"));
        assert_eq!(general[graphics].group, "Troubleshooting");
        // Gameplay ends with the start countdown, again.
        let gameplay = &d.sections[0].options;
        let last = gameplay.last().unwrap();
        assert_eq!(
            (last.id.as_str(), last.also.as_deref()),
            ("start_countdown", Some("Songs"))
        );
        assert_eq!(last.heading.as_deref(), Some("FROM OTHER SECTIONS"));
        // Positions saved before land in the section that took the rows.
        assert_eq!(section_for("Notes"), Some("Gameplay"));
        assert_eq!(section_for("Play"), Some("Gameplay"));
        assert_eq!(section_for("Rules"), Some("Gameplay"));
        assert_eq!(section_for("Display"), Some("Look"));
        assert_eq!(section_for("Screen"), Some("Look"));
        assert_eq!(section_for("Timing"), Some("Sound"));
        assert_eq!(section_for("Songs"), Some("Songs"));
        assert_eq!(section_for("Song list"), Some("Songs"));
        assert_eq!(section_for("Sharing"), Some("General"));
        assert_eq!(section_for("Data"), Some("General"));
        assert_eq!(section_for("Interface"), Some("General"));
        assert_eq!(section_for("Plugins"), Some("Songs"));
        assert_eq!(shell_home("Plugins"), Some("Songs"));
        assert_eq!(section_for("Nothing"), None);
    }

    /// The tree as it shows, for the maintainer's map (`cargo test -p
    /// ddi-ui --lib tree_map -- --ignored --nocapture`): each world's
    /// sections at each level, a line a heading and a row (id, label,
    /// level, group, second place), tab-separated.
    #[test]
    #[ignore]
    fn tree_map() {
        storage::install(Rc::new(MemoryStore::default()));
        use super::super::data::Platform;
        use super::super::options_model::{OptionsModel, Sample, World};
        use crate::state::settings::Settings;
        let mut worlds: Vec<(String, OptionsModel)> = Vec::new();
        for platform in [Platform::Web, Platform::Desktop] {
            let world = World {
                platform,
                pads_supported: true,
                sample: Sample::Ready,
                folders: (platform == Platform::Desktop).then(|| vec!["/Songs".into()]),
                ..World::default()
            };
            worlds.push((
                format!("new-{platform:?}"),
                OptionsModel::new(Settings::default(), world),
            ));
        }
        for m in super::super::options_levels::tests::fullest() {
            let name = format!("full-{:?}-{}", m.world.platform, m.settings.ruleset);
            worlds.push((name, m));
        }
        for (name, m) in &worlds {
            for level in [Level::Basic, Level::Advanced] {
                for s in &m.data_at(level).sections {
                    for o in &s.options {
                        if let Some(h) = &o.heading {
                            println!("{name}\t{level:?}\t{}\t{}\theading\t{h}", s.id, s.name);
                        }
                        println!(
                            "{name}\t{level:?}\t{}\t{}\trow\t{}\t{}\t{:?}\t{}\t{}",
                            s.id,
                            s.name,
                            o.id,
                            o.label,
                            o.level,
                            o.group,
                            o.also.as_deref().unwrap_or("")
                        );
                    }
                }
            }
        }
    }
}
