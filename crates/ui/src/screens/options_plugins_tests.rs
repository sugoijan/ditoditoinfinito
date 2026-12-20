//! Settings → Songs' plugins (`super`): its rows from what the shell
//! read, a group of Songs since round ST1, the levels' rule (nothing of it
//! at Basic but Songs' count of switches on), its rows' changes and the
//! count's Reset handed to the shell, and the rail holding a shell's own
//! sections past what fits.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use ddi_platform::storage::{self, MemoryStore};

use super::*;
use crate::look::Plain;
use crate::screen::Cx;
use crate::screens::data::Platform;
use crate::screens::options::{OptionsCall, OptionsFeed, OptionsScreen};
use crate::screens::options_levels::CHANGED;
use crate::screens::options_model::{OptionsModel, Reset, World};
use crate::screens::options_shell::{self, Leave, OptionsPlatform};
use crate::screens::{DESIGN, Env};
use crate::state::settings::Level;
use crate::state::settings::Settings;
use crate::testing::Harness;
use crate::{PointerKind, TextMode};

fn plugin(id: &str, on: bool, state: State) -> PluginView {
    PluginView {
        id: id.into(),
        name: format!("Test {id}"),
        version: "1.0.0".into(),
        publisher: "Tests".into(),
        homepage: Some(format!("https://example.org/{id}")),
        can: vec![Can::Search, Can::Fetch, Can::Link],
        links: vec!["example.org/songs".into()],
        reach: Reach::Rooms,
        sha256: "ab".repeat(32),
        on,
        state,
    }
}

fn view() -> PluginsView {
    PluginsView {
        folder: "/home/plugins".into(),
        looking: false,
        this_computer: false,
        folders: Vec::new(),
        plugins: vec![
            plugin("good", false, State::Ready),
            plugin("tired", true, State::StoppedWorking),
            plugin("future", false, State::Incompatible { plugin_newer: true }),
        ],
        refused: vec![RefusedView {
            folder: "broken".into(),
            why: Refusal::Manifest("expected `=`".into()),
        }],
    }
}

fn ids(s: &OptionSection) -> Vec<&str> {
    s.options.iter().map(|o| o.id.as_str()).collect()
}

#[test]
fn every_installed_plugin_is_a_row_with_its_state_and_every_row_is_advanced() {
    let s = section(&view());
    assert_eq!(s.id, SECTION);
    assert!(!s.lead.is_empty(), "what a plugin is, said once");
    assert_eq!(
        ids(&s),
        [
            FOLDER,
            THIS_COMPUTER,
            "plugins.plugin.good",
            "plugins.plugin.tired",
            "plugins.plugin.future",
            "plugins.refused.0",
        ]
    );
    assert!(s.options.iter().all(|o| o.level == Level::Advanced));
    let by = |id: &str| s.options.iter().find(|o| o.id == id).unwrap();
    // This computer a switch; each plugin one card of two buttons; all off
    // by default.
    assert!(matches!(&by(THIS_COMPUTER).kind, OptionKind::Choices(c) if c.len() == 2));
    for (id, first, on) in [
        ("plugins.plugin.good", "Enable", 0),
        ("plugins.plugin.tired", "Disable", 1),
    ] {
        assert!(matches!(by(id).kind, OptionKind::Actions(_)), "{id}");
        assert_eq!(by(id).values(), [first, "Details"], "{id}");
        assert_eq!(by(id).changed_count(), on, "{id}");
    }
    for id in [THIS_COMPUTER, "plugins.plugin.good", "plugins.plugin.tired"] {
        assert_eq!(by(id).default, Some(0), "{id}");
    }
    // Off or on, its version and publisher on it, what it is now its
    // sentence; its digest, what it does, how far its songs go and its
    // page in its details.
    let good = by("plugins.plugin.good");
    assert_eq!(good.label, "Test good");
    assert_eq!(good.note, "Off · Version 1.0.0 · Tests");
    let mut on = view().plugins[0].clone();
    on.on = true;
    assert_eq!(plugin_row(&on).note, "On · Version 1.0.0 · Tests");
    assert_eq!(good.description, "Switched off: it does not run.");
    let details: Vec<String> = super::details(&view().plugins[0])
        .into_iter()
        .map(|(t, _)| t)
        .collect();
    let all = details.join(" ");
    for words in [
        "Switched off",
        "Version 1.0.0, from Tests, as the plugin says.",
        &["abababab"; 8].join(" "),
        "searching",
        "fetching songs",
        "example.org/songs",
        "added to online rooms, but not imported",
        "https://example.org/good",
    ] {
        assert!(all.contains(words), "{words}: {all}");
    }
    // On, and stopped for the run.
    let tired = by("plugins.plugin.tired");
    assert_eq!(
        tired.note,
        "Stopped working: off until the game starts again"
    );
    assert!(
        tired
            .description
            .starts_with("It stopped working three times")
    );
    // A protocol it does not speak: nothing to switch.
    let future = by("plugins.plugin.future");
    assert_eq!(future.values(), ["Details"]);
    assert_eq!(future.changed_count(), 0);
    assert_eq!(future.note, "Needs a newer version of the game");
    let broken = by("plugins.refused.0");
    assert_eq!(broken.label, "broken");
    assert_eq!(broken.note, "Not taken: its plugin.toml does not read");
    assert!(broken.description.contains("expected `=`"));
    // Headings over the built-in source and the plugins.
    assert_eq!(
        by(THIS_COMPUTER).heading.as_deref(),
        Some("BUILT INTO THE GAME")
    );
    assert_eq!(
        by("plugins.plugin.good").heading.as_deref(),
        Some("INSTALLED PLUGINS")
    );
    assert_eq!(plugin_of("plugins.plugin.tired"), Some("tired"));
    assert_eq!(plugin_of(FOLDER), None);
}

/// Each button of a plugin's card does what it says; one that cannot run
/// with this game has Details alone.
#[test]
fn a_cards_buttons_do_what_they_say() {
    let v = view();
    let [good, tired, future] = &v.plugins[..] else {
        panic!("three plugins");
    };
    for (id, button, does) in [
        ("plugins.plugin.good", 0, Some(Press::Switch(good, true))),
        ("plugins.plugin.good", 1, Some(Press::Details(good))),
        ("plugins.plugin.good", 2, None),
        ("plugins.plugin.tired", 0, Some(Press::Switch(tired, false))),
        ("plugins.plugin.tired", 1, Some(Press::Details(tired))),
        ("plugins.plugin.future", 0, Some(Press::Details(future))),
        ("plugins.plugin.future", 1, None),
        ("plugins.plugin.gone", 0, None),
        (FOLDER, 0, None),
    ] {
        assert_eq!(press(&v, id, button), does, "{id} {button}");
    }
}

#[test]
fn the_sample_has_a_row_of_each_state() {
    let s = section(&sample_view());
    assert_eq!(s.options.len(), 2 + 8 + 4);
}

/// A plugin whose program changed after the folder was read (round RS):
/// said on its row in a line of its own, with what to do.
#[test]
fn a_program_changed_is_said_on_its_row_with_what_to_do() {
    let s = section(&sample_view());
    let swapped = s
        .options
        .iter()
        .find(|o| o.id == "plugins.plugin.swapped")
        .unwrap();
    assert_eq!(swapped.note, "Program changed: choose Look again");
    assert!(
        swapped
            .description
            .contains("Choose Look again: the game reads the folder again"),
        "{}",
        swapped.description
    );
}

/// A plugin whose program Look again found replaced: a fresh start, said
/// on its row, then what its switch says.
#[test]
fn a_fresh_start_is_said_on_its_row() {
    let mut v = view();
    v.plugins[1].state = State::FreshStart;
    let s = section(&v);
    let tired = s
        .options
        .iter()
        .find(|o| o.id == "plugins.plugin.tired")
        .unwrap();
    assert_eq!(tired.values(), ["Disable", "Details"]);
    assert_eq!(tired.note, "Program replaced: a fresh start");
    assert!(
        tired
            .description
            .starts_with("Its program was replaced, so it has a fresh start. Switched on")
    );
}

#[test]
fn an_empty_folder_says_so_and_how_to_add_one() {
    let mut v = PluginsView {
        folder: "/home/plugins".into(),
        ..PluginsView::default()
    };
    let s = section(&v);
    assert_eq!(ids(&s), [FOLDER, THIS_COMPUTER, NONE]);
    assert_eq!(s.options[0].note, "None yet");
    assert_eq!(s.options[0].values(), ["Open folder", "Look again"]);
    assert!(s.options[0].description.contains("/home/plugins"));
    assert_eq!(s.options[2].note, "No plugin is installed.");
    assert_eq!(s.options[2].heading.as_deref(), Some("INSTALLED PLUGINS"));
    assert!(
        s.lead.contains("put its folder in the plugins folder"),
        "{}",
        s.lead
    );
    assert!(s.lead.contains("your files and the network"), "{}", s.lead);
    // While the folder is read: no "none" yet.
    v.looking = true;
    let s = section(&v);
    assert_eq!(ids(&s), [FOLDER, THIS_COMPUTER]);
    assert_eq!(s.options[0].note, "Looking…");
    // This computer's folders, where it has some: beside its switch,
    // counted in its sentence.
    v.this_computer = true;
    v.folders = vec!["/a".into(), "/b".into()];
    let s = section(&v);
    assert_eq!(s.options[1].index, 1);
    assert_eq!(s.options[1].note, "/a · /b");
    assert!(
        s.options[1].description.contains("the 2 folders you chose"),
        "{}",
        s.options[1].description
    );
}

/// The section the plugins' rows are a group of.
const SONGS: &str = "Songs";

fn world(view: &PluginsView) -> World {
    World {
        platform: Platform::Desktop,
        folders: Some(Vec::new()),
        sections: vec![section(view)],
        ..World::default()
    }
}

/// At Basic nothing of it shows while every switch is off; one on (a
/// plugin, or This computer) counts among Songs' changes alone; at
/// Advanced its rows are in Songs, after the song folders, under its name
/// with its lead, and no section of its own.
#[test]
fn basic_shows_only_the_count_of_switches_on() {
    storage::install(Rc::new(MemoryStore::default()));
    let mut v = view();
    v.plugins[1].on = false;
    let mut m = OptionsModel::new(Settings::default(), world(&v));
    let is_plugin = |id: &str| id.starts_with("plugins.");
    let basic = m.data_at(Level::Basic);
    assert!(basic.sections.iter().all(|s| s.id != SECTION));
    assert!(
        basic
            .sections
            .iter()
            .flat_map(|s| &s.options)
            .all(|o| !is_plugin(&o.id) && !o.id.starts_with(CHANGED))
    );
    let advanced = m.data_at(Level::Advanced);
    assert_eq!(advanced.sections.len(), 7);
    let songs = advanced.sections.iter().find(|s| s.id == SONGS).unwrap();
    let folder = songs.options.iter().find(|o| o.id == FOLDER).unwrap();
    assert_eq!(folder.heading.as_deref(), Some("PLUGINS"));
    assert!(folder.lead.starts_with("A plugin is a program"));
    assert_eq!(folder.group, "Where songs come from");
    v.this_computer = true;
    v.plugins[1].on = true;
    m.world = world(&v);
    let basic = m.data_at(Level::Basic);
    let songs = basic.sections.iter().find(|s| s.id == SONGS).unwrap();
    let count = songs.options.last().unwrap();
    assert_eq!(count.id, format!("{CHANGED}{SONGS}"));
    assert_eq!(count.label, "Advanced changes: 2");
    assert!(songs.options.iter().all(|o| !is_plugin(&o.id)));
    assert_eq!(
        m.shell_changes(SONGS),
        [
            (THIS_COMPUTER.to_string(), 0),
            ("plugins.plugin.tired".to_string(), 0)
        ]
    );
}

/// A platform that writes down its section's calls and switches as told
/// (no question: the desktop's own asks), and opens a plugin's details as
/// the desktop does.
struct Fake {
    env: Env,
    model: RefCell<Option<Rc<RefCell<OptionsModel>>>>,
    view: RefCell<PluginsView>,
    log: RefCell<Vec<String>>,
}

impl OptionsPlatform for Fake {
    fn sample(&self, _play: bool, _volume: f32, _cx: &mut Cx) -> bool {
        false
    }
    fn export(&self) {}
    fn remove(&self, _reset: &Reset) {}
    fn held(&self, _id: &str) -> HashSet<String> {
        HashSet::new()
    }
    fn leave(&self, _to: Leave, _cx: &mut Cx) {}
    fn section_row(&self, call: &OptionsCall, cx: &mut Cx) {
        self.log.borrow_mut().push(format!("{call:?}"));
        if let OptionsCall::Action { id, button } = call {
            let mut v = self.view.borrow_mut();
            let (id, on) = match press(&v, id, *button) {
                Some(Press::Switch(p, on)) => (p.id.clone(), on),
                Some(Press::Details(p)) => {
                    cx.overlay(dialog(self.env.clone(), p.clone()), true);
                    return;
                }
                None => Default::default(),
            };
            for p in &mut v.plugins {
                if p.id == id {
                    p.on = on;
                }
            }
        }
        if let OptionsCall::Change { id, index } = call {
            let mut v = self.view.borrow_mut();
            if id == THIS_COMPUTER {
                v.this_computer = *index == 1;
            }
            for p in &mut v.plugins {
                if *id == format!("{PLUGIN}{}", p.id) {
                    p.on = *index == 1;
                }
            }
        }
        if let Some(m) = self.model.borrow().as_ref() {
            m.borrow_mut().world.sections = vec![section(&self.view.borrow())];
        }
    }
}

struct Rig {
    h: Harness,
    env: Env,
    model: Rc<RefCell<OptionsModel>>,
    fake: Rc<Fake>,
}

fn rig(v: PluginsView, level: Level, size: [f32; 2]) -> Rig {
    storage::install(Rc::new(MemoryStore::default()));
    Settings {
        level,
        ..Settings::default()
    }
    .save();
    let fold: crate::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
    let env = Env::new(Rc::new(Plain), fold);
    let model = Rc::new(RefCell::new(OptionsModel::new(Settings::load(), world(&v))));
    let fake = Rc::new(Fake {
        env: env.clone(),
        model: RefCell::new(Some(model.clone())),
        view: RefCell::new(v),
        log: RefCell::default(),
    });
    let feed: OptionsFeed = Rc::new(RefCell::new(None));
    let shell = options_shell::shell(env.clone(), model.clone(), feed.clone(), fake.clone());
    let data = model.borrow().data();
    let mut h = Harness::new(DESIGN, size, 1.0, TextMode::Mirror);
    crate::screens::options::forget_last_section();
    h.push(OptionsScreen::new(env.clone(), data, None).with_shell(shell, feed));
    h.run(0.3);
    // From the home into its first section.
    h.key("Enter", "Enter");
    h.run(0.3);
    Rig {
        h,
        env,
        model,
        fake,
    }
}

impl Rig {
    fn section(&mut self, id: &str) {
        for _ in 0..30 {
            if self.env.state.borrow().section == id {
                return;
            }
            self.h.key("Tab", "Tab");
            self.h.run(0.05);
        }
        panic!("no section {id}");
    }

    /// Along the cards (Right, then Left: their order) to `id`.
    fn row(&mut self, id: &str) {
        if self.h.ui.focused() != Some("RowsClip") {
            self.h.key("ArrowDown", "ArrowDown");
        }
        for key in ["ArrowRight", "ArrowLeft"] {
            for _ in 0..60 {
                if self.env.state.borrow().option_id == id {
                    return;
                }
                self.h.key(key, key);
            }
        }
        panic!("no row {id}: {:?}", self.env.state.borrow().option_rows);
    }
}

#[test]
fn a_switch_and_a_button_go_to_the_shell_and_the_model_keeps_none_of_them() {
    let mut r = rig(view(), Level::Advanced, [1280.0, 720.0]);
    r.section(SONGS);
    r.row(FOLDER);
    // The plugins' first row, with their lead above it.
    let i = r
        .env
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|o| o == FOLDER)
        .unwrap();
    assert!(r.h.ui.bounds(&format!("Lead{i}.Line0")).is_some());
    // Plus lights its second button; Enter opens the card's actions
    // (round ST5), the lit one focused, and Enter presses it.
    r.h.key("NumpadAdd", "+");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    // The first plugin's own: Enable lit, pressed from its panel; its card
    // then says On and offers Disable.
    r.row("plugins.plugin.good");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    let log = r.fake.log.borrow().clone();
    assert_eq!(
        log,
        [
            format!(
                "{:?}",
                OptionsCall::Action {
                    id: FOLDER.into(),
                    button: 1
                }
            ),
            format!(
                "{:?}",
                OptionsCall::Action {
                    id: "plugins.plugin.good".into(),
                    button: 0
                }
            ),
        ]
    );
    assert_eq!(r.env.state.borrow().option_id, "plugins.plugin.good");
    assert_eq!(r.env.state.borrow().value, "Disable");
    assert!(
        r.h.texts()
            .iter()
            .any(|t| t == "On · Version 1.0.0 · Tests"),
        "{:?}",
        r.h.texts()
    );
    // Nothing of it in the settings.
    assert_eq!(Settings::load(), r.model.borrow().settings);
    assert_eq!(Settings::load().level, Level::Advanced);
}

/// The count's Reset at Basic switches every switch on back off, through
/// the shell; its Show opens the section at Advanced on the first.
#[test]
fn the_counts_reset_switches_them_off_through_the_shell() {
    let mut v = view();
    v.this_computer = true;
    let mut r = rig(v, Level::Basic, [1280.0, 720.0]);
    r.section(SONGS);
    let count = format!("{CHANGED}{SONGS}");
    assert_eq!(r.env.state.borrow().option_rows.last(), Some(&count));
    r.row(&count);
    // Reset (minus lights it), then the question's Confirm.
    r.h.key("NumpadSubtract", "-");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    r.h.tap(PointerKind::Mouse, "Confirm");
    r.h.run(0.3);
    let log = r.fake.log.borrow().clone();
    assert!(log.contains(&format!(
        "{:?}",
        OptionsCall::Change {
            id: THIS_COMPUTER.into(),
            index: 0
        }
    )));
    assert!(log.contains(&format!(
        "{:?}",
        OptionsCall::Change {
            id: "plugins.plugin.tired".into(),
            index: 0
        }
    )));
    assert!(!r.fake.view.borrow().this_computer);
    assert!(r.fake.view.borrow().plugins.iter().all(|p| !p.on));
    // Nothing on: Songs counts nothing at Basic.
    assert!(
        !r.env
            .state
            .borrow()
            .option_rows
            .iter()
            .any(|s| s.starts_with(CHANGED))
    );
}

/// The heading after the plugins' paragraph is under it, not over its last
/// line: a group with a heading does not share the line of cards a
/// paragraph is above.
#[test]
fn no_heading_is_drawn_over_the_plugins_paragraph() {
    for size in [[1280.0, 720.0], [1920.0, 1080.0], [1024.0, 640.0]] {
        let mut r = rig(view(), Level::Advanced, size);
        r.section(SONGS);
        r.row(THIS_COMPUTER);
        r.h.run(0.3);
        let rows = r.env.state.borrow().option_rows.clone();
        let folder = rows.iter().position(|o| o == FOLDER).unwrap();
        let lines: Vec<[f32; 4]> = (0..)
            .map_while(|l| r.h.ui.bounds(&format!("Lead{folder}.Line{l}")))
            .collect();
        assert!(!lines.is_empty(), "the paragraph");
        let headings: Vec<[f32; 4]> = (0..rows.len())
            .filter_map(|b| r.h.ui.bounds(&format!("Band{b}")))
            .collect();
        assert!(headings.len() > 2, "{headings:?}");
        for h in &headings {
            assert!(
                lines.iter().all(|l| h[1] >= l[3] || h[3] <= l[1]),
                "{size:?}: {h:?} over {lines:?}"
            );
        }
    }
}

/// The seven sections fit the rail above the footer at 1280×720 at its
/// pitch; a shell's own sections the tree does not place come after them,
/// and many more scroll it, the chosen one kept in view, and a wheel
/// moves it.
#[test]
fn the_rail_holds_a_shells_sections_and_scrolls_past_what_fits() {
    let mut r = rig(view(), Level::Advanced, [1280.0, 720.0]);
    let footer = r.h.ui.bounds("Footer").expect("the footer");
    let last = r.h.ui.bounds("Section6").expect("the seventh");
    assert!(last[3] <= footer[1], "{last:?} above {footer:?}");
    assert!(r.h.ui.bounds("Section7").is_none(), "seven");
    let first = r.h.ui.bounds("Section0").unwrap();
    let second = r.h.ui.bounds("Section1").unwrap();
    assert_eq!(second[1] - first[1], 48.0);
    // A tap on one opens it.
    r.h.tap(PointerKind::Mouse, "Section4");
    r.h.run(0.1);
    assert_eq!(r.env.state.borrow().section, SONGS);

    // Eighteen sections: more than fit, closer.
    let mut many = world(&view());
    for i in 0..11 {
        let mut s = section(&view());
        s.id = format!("Extra{i}");
        s.name = format!("Extra {i}");
        many.sections.push(s);
    }
    r.model.borrow_mut().world = many;
    r.fake.model.replace(None);
    let mut r2 = {
        let fold: crate::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
        let env = Env::new(Rc::new(Plain), fold);
        let feed: OptionsFeed = Rc::new(RefCell::new(None));
        let shell =
            options_shell::shell(env.clone(), r.model.clone(), feed.clone(), r.fake.clone());
        let data = r.model.borrow().data();
        let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        crate::screens::options::forget_last_section();
        h.push(OptionsScreen::new(env.clone(), data, None).with_shell(shell, feed));
        h.run(0.3);
        h.key("Enter", "Enter");
        h.run(0.3);
        Rig {
            h,
            env,
            model: r.model.clone(),
            fake: r.fake.clone(),
        }
    };
    let sections = r2.env.state.borrow().option_sections.len();
    assert_eq!(sections, 18);
    let clip = r2.h.ui.bounds("Sections").unwrap();
    let a = r2.h.ui.bounds("Section0").unwrap();
    let b = r2.h.ui.bounds("Section1").unwrap();
    assert_eq!(b[1] - a[1], 40.0, "as close as they go");
    // The last chosen by Tab: shown in the rail, the first out of it.
    r2.section("Extra10");
    let last = r2.h.ui.bounds("Section17").unwrap();
    assert!(
        last[3] <= clip[3] + 0.5 && last[1] >= clip[1] - 0.5,
        "{last:?} {clip:?}"
    );
    let rail = r2.h.ui.bounds("SectionRail").unwrap();
    assert!(rail[1] < clip[1] - 100.0, "scrolled: {rail:?} {clip:?}");
    assert!(r2.h.ui.visible_bounds("Section17").is_some());
    // A wheel brings the top back; the chosen stays chosen.
    let at = r2.h.centre("Sections");
    r2.h.wheel_lines(at, [0.0, -40.0]);
    r2.h.run(0.1);
    let rail = r2.h.ui.bounds("SectionRail").unwrap();
    assert!((rail[1] - clip[1] - 6.0).abs() < 0.5, "{rail:?} {clip:?}");
    assert_eq!(r2.env.state.borrow().section, "Extra10");
    // Tab past the end comes back to the first, shown.
    r2.section("Extra10");
    r2.h.key("Tab", "Tab");
    r2.h.run(0.05);
    assert_eq!(r2.env.state.borrow().section, "Gameplay");
    let rail = r2.h.ui.bounds("SectionRail").unwrap();
    assert!((rail[1] - clip[1] - 6.0).abs() < 0.5, "{rail:?} {clip:?}");
}

/// The description panel is as tall with plugins installed (every state,
/// every refusal) as without the section: a plugin's details are in its
/// own dialog, not the panel.
#[test]
fn the_description_panel_keeps_its_height_with_plugins_installed() {
    let height = |sections: Vec<OptionSection>, size: [f32; 2]| {
        storage::install(Rc::new(MemoryStore::default()));
        Settings {
            level: Level::Advanced,
            ..Settings::default()
        }
        .save();
        let fold: crate::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_string());
        let env = Env::new(Rc::new(Plain), fold);
        let world = World {
            platform: Platform::Desktop,
            folders: Some(Vec::new()),
            sections,
            ..World::default()
        };
        let model = OptionsModel::new(Settings::load(), world);
        let mut h = Harness::new(DESIGN, size, 1.0, TextMode::Mirror);
        h.push(OptionsScreen::new(env, model.data(), None).in_section());
        h.run(0.3);
        let b = h.ui.bounds("Description").expect("the panel");
        b[3] - b[1]
    };
    for language in ["en", "ja"] {
        assert!(ddi_l10n::set_language(language));
        for size in [[1280.0, 720.0], [1024.0, 640.0]] {
            let without = height(Vec::new(), size);
            let mut v = sample_view();
            v.folder =
                "/Users/somebody/Library/Application Support/DitoDitoInfinito/plugins".into();
            v.folders = vec![
                "/Users/somebody/Music/StepMania 5/Songs".into(),
                "/Volumes/External/Simfiles/Another very long folder name".into(),
                "/Users/somebody/Downloads/Packs".into(),
            ];
            v.refused.push(RefusedView {
                folder: "long".into(),
                why: Refusal::Manifest(format!("line 2: {}", "a reader's long words ".repeat(20))),
            });
            let with = height(vec![section(&v)], size);
            assert_eq!(with, without, "{language} {size:?}");
        }
    }
    assert!(ddi_l10n::set_language("en"));
}

/// A plugin's Details opens its dialog, by keys, by a pad and by a
/// tap: its name, what it is now, its version and publisher, what it
/// does, how far its songs may go, its page and its whole SHA-256 in
/// groups; Close chosen first, Open its page and Copy handed to the shell
/// as requests, Copy then saying Copied; Back or Close closing it.
#[test]
fn a_plugins_details_open_in_a_dialog_from_its_card() {
    let mut r = rig(view(), Level::Advanced, [1280.0, 720.0]);
    r.section(SONGS);
    r.row("plugins.plugin.good");
    // Plus lights Details; Enter opens the card's buttons on it.
    r.h.key("NumpadAdd", "+");
    assert_eq!(r.env.state.borrow().value, "Details");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    let top = |r: &Rig| {
        r.h.ui
            .layers()
            .last()
            .map(|l| l.name.clone())
            .unwrap_or_default()
    };
    assert_eq!(top(&r), DETAILS_DIALOG);
    let texts = r.h.texts().join(" | ");
    for words in [
        "Test good",
        "Switched off: it does not run.",
        "Version 1.0.0, from Tests, as the plugin says.",
        "What it does: searching · fetching songs · songs from links to example.org/",
        "added to online rooms, but not imported",
        "Its page: https://example.org/good.",
        &["abababab"; 8].join(" "),
    ] {
        assert!(texts.contains(words), "{words}: {texts}");
    }
    assert_eq!(
        r.h.ui.layers().last().unwrap().focused.as_deref(),
        Some("Close")
    );
    // Its page and its digest: requests to the shell.
    r.h.key("ArrowRight", "ArrowRight");
    let asked = r.h.key("Enter", "Enter");
    assert!(
        asked
            .iter()
            .any(|q| matches!(q, crate::UiRequest::OpenUrl(u) if u == "https://example.org/good")),
        "{asked:?}"
    );
    // (A touch: a mouse left over the cards would focus the card under it
    // once the dialog is gone, as a hover does.)
    let asked = r.h.tap(PointerKind::Touch, "Copy");
    assert!(
        asked
            .iter()
            .any(|q| matches!(q, crate::UiRequest::CopyText(t) if *t == "ab".repeat(32))),
        "{asked:?}"
    );
    r.h.run(0.1);
    // Copied once the shell says the text is on the clipboard.
    assert!(!r.h.texts().iter().any(|t| t == "Copied"));
    r.h.ui
        .broadcast(crate::Message::new(crate::request::TEXT_COPIED));
    r.h.run(0.1);
    assert!(
        r.h.texts().iter().any(|t| t == "Copied"),
        "{:?}",
        r.h.texts()
    );
    // Back closes it; the row is where it was.
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert_ne!(top(&r), DETAILS_DIALOG);
    assert_eq!(r.env.state.borrow().option_id, "plugins.plugin.good");
    // A pad: its confirm opens the buttons (the first lit again), right
    // to Details and its confirm opens it, its Back closes it.
    for action in [
        crate::nav::MenuAction::Start,
        crate::nav::MenuAction::Right,
        crate::nav::MenuAction::Start,
    ] {
        r.h.pad(action, true);
        r.h.pad(action, false);
        r.h.run(0.3);
    }
    assert_eq!(top(&r), DETAILS_DIALOG);
    r.h.pad(crate::nav::MenuAction::Back, true);
    r.h.pad(crate::nav::MenuAction::Back, false);
    r.h.run(0.3);
    assert_ne!(top(&r), DETAILS_DIALOG);
    // A tap on the card's button: a plugin with no page has no Open its
    // page; Close by a tap.
    let mut v = view();
    v.plugins[0].homepage = None;
    let mut r = rig(v, Level::Advanced, [1280.0, 720.0]);
    r.section(SONGS);
    r.row("plugins.plugin.good");
    let i = r
        .env
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|o| o == "plugins.plugin.good")
        .unwrap();
    r.h.tap(PointerKind::Mouse, &format!("Option{i}.Button1"));
    r.h.run(0.3);
    assert_eq!(top(&r), DETAILS_DIALOG);
    assert_eq!(r.env.state.borrow().page_items, ["Close", "Copy"]);
    assert!(
        r.h.texts()
            .iter()
            .any(|t| t == "It names no page of its own.")
    );
    r.h.tap(PointerKind::Mouse, "Close");
    r.h.run(0.3);
    assert_ne!(top(&r), DETAILS_DIALOG);
}
