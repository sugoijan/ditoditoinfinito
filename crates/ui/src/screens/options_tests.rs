//! The options screen on the player's settings, through the shell every
//! platform shares (`options_shell`), with the plain look and a platform
//! that writes down what it is asked.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use ddi_engine::ConnectedPad;
use ddi_platform::storage::{self, Area, MemoryStore};
use ddi_platform::{DeviceId, HostTime, RawInput};

use super::options::{OptionsFeed, OptionsScreen};
use super::options_model::{OptionsModel, Reset, Sample, World};
use super::options_shell::{self, Leave, OptionsPlatform};
use super::{DESIGN, Env, SharedTheme};
use crate::dev_widgets::FoldFn;
use crate::look::Plain;
use crate::screen::Cx;
use crate::state::settings::{KEY, Level, Settings};
use crate::testing::Harness;
use crate::{MenuAction, PointerKind, PointerPhase, TextMode, UiEvent, UiRequest};

#[derive(Default)]
struct Fake {
    log: RefCell<Vec<String>>,
    /// The shares the fake server lists.
    shares: RefCell<Vec<ddi_library::share::ShareSummary>>,
    /// The Twitch access as the platform knows it (round PC; `None`: it
    /// says nothing).
    twitch: RefCell<Option<super::options_model::TwitchRow>>,
}

impl Fake {
    fn fill(&self, into: &options_shell::SharesFeed) {
        use super::data::{ShareRow, SharesState, SharesView};
        *into.borrow_mut() = SharesView {
            state: SharesState::Ready,
            admin: true,
            shares: self
                .shares
                .borrow()
                .iter()
                .cloned()
                .map(|summary| ShareRow {
                    link: format!("https://w/#/s/{}", summary.id),
                    summary,
                })
                .collect(),
            error: None,
        };
    }
}

impl OptionsPlatform for Fake {
    fn sample(&self, play: bool, volume: f32, cx: &mut Cx) -> bool {
        self.log
            .borrow_mut()
            .push(format!("sample {play} {volume:.2} {}", cx.in_gesture()));
        play
    }
    fn volume(&self, v: f32) {
        self.log.borrow_mut().push(format!("volume {v:.3}"));
    }
    fn announce(&self, key: &str, volume: f32, share: f32, cx: &mut Cx) {
        self.log
            .borrow_mut()
            .push(format!("announce {key} {volume:.2} {share:.3} {}", cx.in_gesture()));
    }
    fn preview(
        &self,
        scene: Option<&crate::state::sound_preview::Scene>,
        levels: crate::state::sound_preview::Levels,
        cx: &mut Cx,
    ) -> bool {
        self.log.borrow_mut().push(format!(
            "preview {} {:.3} {:.3} {}",
            scene.map_or("stop", |s| s.name),
            levels.volume,
            levels.voice,
            cx.in_gesture()
        ));
        if let Some(voice) = scene.and_then(|s| s.voice.as_ref()) {
            self.log.borrow_mut().push(format!("voice {voice:?}"));
        }
        scene.is_some()
    }
    fn preview_levels(&self, levels: crate::state::sound_preview::Levels) {
        self.log
            .borrow_mut()
            .push(format!("levels {:.3} {:.3}", levels.volume, levels.voice));
    }
    fn export(&self) {
        self.log.borrow_mut().push("export".into());
    }
    fn import_plays(&self, cx: &mut Cx) {
        self.log
            .borrow_mut()
            .push(format!("import {}", cx.in_gesture()));
    }
    fn remove(&self, reset: &Reset) {
        self.log.borrow_mut().push(format!("remove {reset:?}"));
    }
    fn held(&self, _id: &str) -> HashSet<String> {
        HashSet::new()
    }
    fn leave(&self, to: Leave, _cx: &mut Cx) {
        self.log.borrow_mut().push(format!("leave {to:?}"));
    }
    fn list_shares(&self, into: options_shell::SharesFeed) {
        self.log.borrow_mut().push("list shares".into());
        self.fill(&into);
    }
    fn delete_share(&self, id: &str, into: options_shell::SharesFeed) {
        self.log.borrow_mut().push(format!("delete share {id}"));
        self.shares.borrow_mut().retain(|s| s.id != id);
        self.fill(&into);
    }
    fn open_share(&self, id: &str, _cx: &mut Cx) -> bool {
        self.log.borrow_mut().push(format!("open share {id}"));
        true
    }
    fn twitch(&self) -> Option<super::options_model::TwitchRow> {
        self.twitch.borrow().clone()
    }
    fn check_twitch(&self) {
        self.log.borrow_mut().push("check twitch".into());
    }
    fn diagnostics(&self) -> ddi_platform::diagnostics::Facts {
        self.log.borrow_mut().push("diagnostics".into());
        ddi_platform::diagnostics::Facts {
            shell: ddi_platform::diagnostics::Shell::Desktop,
            version: "0.1.0".into(),
            system: Some("macOS 26.1".into()),
            graphics: Some(ddi_platform::diagnostics::Graphics::Metal),
            ..Default::default()
        }
    }
}

thread_local! {
    /// How many texts the rigs' screens folded, for the tests that count
    /// them.
    static FOLDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Round PB: a controller's band lit while it is pressed.
#[path = "options_pad_light_tests.rs"]
mod pad_light_tests;

struct Rig {
    h: Harness,
    state: SharedTheme,
    model: Rc<RefCell<OptionsModel>>,
    fake: Rc<Fake>,
    /// The screen's feed (rows from outside a call).
    feed: OptionsFeed,
    env: Env,
}

/// Options on stored settings at Advanced: every row, as these tests
/// drive them (Basic's are `rig_at`'s).
fn rig(size: [f32; 2], design: [f32; 2]) -> Rig {
    rig_at(size, design, Level::Advanced)
}

/// Options on default settings stored at `level`.
fn rig_at(size: [f32; 2], design: [f32; 2], level: Level) -> Rig {
    rig_full(size, design, level, None)
}

/// [`rig_at`], over `base` where given: on Settings' first section's
/// rows, opened from the home (as these tests drive them).
fn rig_full(size: [f32; 2], design: [f32; 2], level: Level, base: Option<Surfacer>) -> Rig {
    let mut r = rig_home(size, design, level, base);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.state.borrow().options_view, "section");
    r
}

/// Settings on default settings stored at `level`, on its home, over
/// `base` where given.
fn rig_home(size: [f32; 2], design: [f32; 2], level: Level, base: Option<Surfacer>) -> Rig {
    let settings = Settings {
        level,
        ..Settings::default()
    };
    rig_stored(size, design, settings, base)
}

/// [`rig_home`] on `settings` stored.
fn rig_stored(size: [f32; 2], design: [f32; 2], settings: Settings, base: Option<Surfacer>) -> Rig {
    storage::install(Rc::new(MemoryStore::default()));
    super::options::forget_last_section();
    settings.save();
    let fold: FoldFn = Rc::new(|s: &str| {
        FOLDS.set(FOLDS.get() + 1);
        ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s)
    });
    let env = Env::new(Rc::new(Plain), fold);
    let state = env.state.clone();
    let kept_env = env.clone();
    let world = World {
        pads_supported: true,
        sample: Sample::Ready,
        connected: vec![ConnectedPad {
            vendor_product: None,
            id: "Pad".into(),
            index: 0,
            standard: true,
        }],
        imported: 2,
        plays: 5,
        ..World::default()
    };
    let model = Rc::new(RefCell::new(OptionsModel::new(Settings::load(), world)));
    let feed: OptionsFeed = Rc::new(RefCell::new(None));
    let fake = Rc::new(Fake::default());
    let shell = options_shell::shell(env.clone(), model.clone(), feed.clone(), fake.clone());
    let data = model.borrow().data();
    let mut h = Harness::new(DESIGN, size, 1.0, TextMode::Mirror);
    h.ui.set_design(design);
    h.ui.set_pads(model.borrow().world.connected.clone());
    if let Some(base) = base {
        h.push(base);
        h.run(0.3);
    }
    h.push(
        OptionsScreen::new(env, data, None)
            .with_shell(shell, feed.clone())
            .with_pictures(options_shell::pictures(model.clone())),
    );
    h.run(0.3);
    Rig {
        h,
        state,
        model,
        fake,
        feed,
        env: kept_env,
    }
}

impl Rig {
    fn section(&mut self, name: &str) {
        for _ in 0..16 {
            if self.state.borrow().section == name {
                return;
            }
            self.h.key("Tab", "Tab");
            self.h.run(0.05);
        }
        panic!("no section {name}");
    }

    /// Along the cards (Right, then Left: their order) to `id`, from the
    /// cards (Down to them from the header's buttons).
    fn row(&mut self, id: &str) {
        if self.h.ui.focused() != Some("RowsClip") {
            self.h.key("ArrowDown", "ArrowDown");
        }
        for key in ["ArrowRight", "ArrowLeft"] {
            for _ in 0..80 {
                if self.state.borrow().option_id == id {
                    return;
                }
                self.h.key(key, key);
            }
        }
        panic!("no row {id}: {:?}", self.state.borrow().option_rows);
    }

    /// Enter on a card of several actions: its panel opens (round ST5),
    /// the lit one focused; Enter again presses it.
    fn press_lit(&mut self) {
        self.h.key("Enter", "Enter");
        self.h.run(0.3);
        assert!(self.state.borrow().chooser.is_some(), "the card's actions' panel");
        self.h.key("Enter", "Enter");
        self.h.run(0.3);
    }

    /// Plus (`by` 1) or minus on the focused card.
    fn step(&mut self, by: i32) {
        if by > 0 {
            self.h.key("NumpadAdd", "+");
        } else {
            self.h.key("NumpadSubtract", "-");
        }
    }

    fn raw(&mut self, code: &str) {
        self.h.key_down(code, code);
        self.h.key_up(code, code);
        self.h.run(0.02);
    }

    fn top(&self) -> String {
        self.h
            .ui
            .layers()
            .into_iter()
            .rfind(|l| l.phase != "out")
            .map(|l| l.name.clone())
            .unwrap_or_default()
    }

    fn logged(&self, what: &str) -> bool {
        self.fake.log.borrow().iter().any(|l| l.starts_with(what))
    }
}

fn stored() -> Settings {
    storage::load(Area::Local, KEY).unwrap_or_default()
}

#[test]
fn rows_change_the_settings_and_save_them() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    assert_eq!(r.state.borrow().option_id, "speed");
    r.step(1);
    assert_eq!(r.state.borrow().value, "×2.75");
    assert_eq!(stored().speed, 2.75);
    // A tap on a switch's card opens its On/Off chooser (round ST4): a
    // tap on On sets it.
    r.row("reverse");
    r.h.run(0.05);
    let i = r
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|o| o == "reverse")
        .unwrap();
    r.h.tap(PointerKind::Mouse, &format!("Option{i}"));
    r.h.run(0.2);
    assert_eq!(chooser(&r).expect("Reverse's On/Off chooser").tiles, ["Off", "On"]);
    r.h.tap(PointerKind::Mouse, "Tile1");
    r.h.run(0.3);
    assert!(stored().reverse);
    assert!(r.model.borrow().data().preview.contains("Reverse"));
    // The volume: changed by a key, the sample plays (in the key's
    // gesture) at the volume chosen; its row stops it.
    r.section("Sound");
    r.step(-1);
    assert!(r.logged("volume"), "{} {:?}", r.state.borrow().option_id, r.fake.log.borrow());
    assert!(r.logged("sample true"), "{:?}", r.fake.log.borrow());
    assert!(
        r.fake
            .log
            .borrow()
            .iter()
            .any(|l| l.ends_with(" true") && l.starts_with("sample"))
    );
    r.row("sample");
    assert_eq!(r.state.borrow().value, "Stop");
    r.h.key("Enter", "Enter");
    assert!(r.logged("sample false"));
    assert_eq!(r.state.borrow().value, "Play a sample");
    r.h.key("Enter", "Enter");
    assert_eq!(r.state.borrow().value, "Stop");
    r.h.key("Enter", "Enter");
    // The play history's export, in Data.
    r.section("General");
    r.row("history.export");
    r.press_lit();
    assert!(r.logged("export"));
    // A switch by pad: its confirm opens its On/Off chooser, Right and
    // the confirm pick On.
    r.section("General");
    r.row("debug");
    r.h.pad(MenuAction::Start, true);
    r.h.pad(MenuAction::Start, false);
    r.h.run(0.2);
    assert_eq!(chooser(&r).expect("Debug overlay's On/Off").rows, ["debug"]);
    r.h.pad(MenuAction::Right, true);
    r.h.pad(MenuAction::Right, false);
    r.h.pad(MenuAction::Start, true);
    r.h.pad(MenuAction::Start, false);
    r.h.run(0.3);
    assert!(stored().debug);
    // No field preview drawn while the cards show (round ST2: it is the
    // Preview key's); Back to the home, Back again leaves.
    assert_eq!(
        r.h.requested(|q| matches!(q, UiRequest::FieldPreview(Some(_)))),
        0
    );
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert_eq!(r.state.borrow().options_view, "home");
    assert!(!r.logged("leave Back"));
    r.h.key("Escape", "Escape");
    assert!(r.logged("leave Back"));
}

/// The Preview key (round ST2): the field preview over the whole area,
/// told once as it opens, again when it moves or comes back from under
/// another screen, and nowhere once closed.
#[test]
fn the_preview_is_told_once_and_again_when_it_moves() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.h.run(0.5);
    let told = |h: &Harness| h.requested(|q| matches!(q, UiRequest::FieldPreview(Some(_))));
    assert_eq!(told(&r.h), 0);
    r.h.key("KeyP", "p");
    r.h.run(0.2);
    assert_eq!(told(&r.h), 1);
    assert!(r.state.borrow().cards.as_ref().unwrap().preview);
    let rect = r.state.borrow().preview.unwrap();
    // Most of the screen between the header and the footer.
    assert!(rect[2] > 800.0 && rect[3] > 450.0, "{rect:?}");
    // A layout changed does not move it.
    r.h.key("ArrowRight", "ArrowRight");
    r.h.run(0.2);
    assert_eq!(told(&r.h), 1);
    // A new size does.
    r.h.send(UiEvent::Resize {
        size: [1600.0, 900.0],
        ratio: 2.0,
    });
    r.h.run(0.2);
    assert_eq!(told(&r.h), 2);
    let big = r.state.borrow().preview.unwrap();
    assert!(big[2] > rect[2] * 2.0, "{big:?} {rect:?}");
    // Covered by another screen (which may take the texture), then shown
    // again: told once more.
    r.h.push(super::tests::Cover);
    r.h.run(0.3);
    assert_eq!(told(&r.h), 2);
    r.h.key("Enter", "Enter");
    r.h.run(0.6);
    assert_eq!(told(&r.h), 3);
    // Back closes it: told nowhere, the cards again.
    r.h.key("Escape", "Escape");
    r.h.run(0.2);
    assert_eq!(r.state.borrow().preview, None);
    assert!(!r.state.borrow().cards.as_ref().unwrap().preview);
    assert_eq!(r.state.borrow().options_view, "section");
}

#[test]
fn the_preview_layout_is_available_in_every_section_without_changing_play() {
    for (size, design) in [
        ([1280.0, 720.0], DESIGN),
        ([844.0, 390.0], super::COMPACT),
        ([390.0, 844.0], super::COMPACT),
    ] {
        let mut r = rig(size, design);
        let settings = r.model.borrow().settings.clone();
        let sections = r.model.borrow().data().sections.len();
        for _ in 0..sections {
            let section = r.state.borrow().section.clone();
            assert!(
                !r.state
                    .borrow()
                    .option_rows
                    .iter()
                    .any(|id| id == "preview_layout")
            );
            let row = r.state.borrow().option_id.clone();
            // Opened by its link or button (a phone's), its layout
            // stepped by its arrows and by a pad.
            r.h.tap(PointerKind::Touch, super::options::PREVIEW_ITEM);
            r.h.run(0.2);
            assert!(r.state.borrow().cards.as_ref().unwrap().preview, "{size:?}");
            let pane = r.h.ui.bounds("PreviewPane.Panel").unwrap();
            let field = r.h.ui.bounds("Preview.Field").unwrap();
            assert!(field[1] > pane[1] && field[3] <= pane[3] + 1.0, "{size:?}");
            r.h.tap(PointerKind::Touch, "PreviewPane.Up");
            assert_eq!(
                r.model.borrow().preview_settings().style,
                "dance-solo",
                "{size:?} {section}"
            );
            assert_eq!(r.state.borrow().section, section);
            r.h.pad(MenuAction::Left, true);
            r.h.pad(MenuAction::Left, false);
            assert_eq!(r.model.borrow().preview_settings().style, "dance-single");
            // P and Shift+P step it too, round the ends.
            r.h.key("KeyP", "p");
            assert_eq!(r.model.borrow().preview_settings().style, "dance-solo");
            let shift = crate::event::Modifiers {
                shift: true,
                ..Default::default()
            };
            r.h.key_with("KeyP", "P", shift);
            assert_eq!(r.model.borrow().preview_settings().style, "dance-single");
            r.h.key_with("KeyP", "P", shift);
            let last = r.model.borrow().bind_layouts().last().unwrap().id.clone();
            assert_eq!(r.model.borrow().preview_settings().style, last);
            r.h.key("KeyP", "p");
            assert_eq!(r.model.borrow().preview_settings().style, "dance-single");
            // Back closes it on the card it was opened from.
            r.h.pad(MenuAction::Back, true);
            r.h.pad(MenuAction::Back, false);
            r.h.run(0.2);
            assert!(!r.state.borrow().cards.as_ref().unwrap().preview);
            assert_eq!(r.state.borrow().option_id, row);
            assert_eq!(r.model.borrow().settings, settings);
            assert_eq!(stored(), settings);
            r.h.key("Tab", "Tab");
            r.h.run(0.05);
        }
    }
}

#[test]
fn the_keyboard_is_bound_by_keys_through_the_dialog() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Controls");
    r.row("keys");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "bind");
    assert!(r.h.ui.wants_raw());
    // Arrows bind, they do not move the options' focus.
    for k in ["KeyD", "KeyF", "KeyJ", "KeyK"] {
        r.raw(k);
    }
    assert_eq!(r.state.borrow().option_id, "keys");
    assert!(r.state.borrow().status.starts_with("bind review"));
    // A lane lights while held; Enter saves.
    r.h.key_down("KeyJ", "j");
    r.h.run(0.02);
    r.h.key_up("KeyJ", "j");
    r.raw("Enter");
    r.h.run(0.3);
    assert_ne!(r.top(), "bind");
    let keys = stored()
        .controls
        .keyboard(&ddi_chart::Layout::dance_single());
    assert_eq!(keys[0], ["KeyD"]);
    assert_eq!(keys[3], ["KeyK"]);
    assert_eq!(r.state.borrow().notice, "The keyboard is bound for Single.");
    // Escape cancels, nothing saved.
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    r.raw("KeyQ");
    r.raw("Escape");
    r.h.run(0.3);
    assert_ne!(r.top(), "bind");
    assert_eq!(
        stored()
            .controls
            .keyboard(&ddi_chart::Layout::dance_single())[0],
        ["KeyD"]
    );
    // One more key for a lane, taken from the lane it played.
    r.row("keys.lane.0");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "key");
    r.raw("KeyF");
    r.h.run(0.3);
    let keys = stored()
        .controls
        .keyboard(&ddi_chart::Layout::dance_single());
    assert_eq!(keys[0], ["KeyD", "KeyF"]);
    assert!(keys[1].is_empty());
    assert_eq!(r.state.borrow().notice, "KeyF moved from Down to Left.");
}

#[test]
fn a_controller_is_bound_with_its_own_presses() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Controls");
    r.row("pad.0");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "bind");
    let edge = |control: &str, pressed: bool| {
        UiEvent::Pad(RawInput {
            device: DeviceId::Gamepad("Pad".into()),
            control: control.into(),
            pressed,
            host_time: HostTime(0.0),
            slot: 0,
        })
    };
    for b in [
        "button:14",
        "button:13",
        "button:12",
        "button:15",
        "button:9",
        "button:8",
    ] {
        // Arm capture and release its trigger before the candidate.
        r.h.send(edge("button:0", true));
        r.h.send(edge("button:0", false));
        r.h.send(edge(b, true));
        r.h.send(edge(b, false));
    }
    r.h.run(0.1);
    assert!(r.state.borrow().status.starts_with("bind review"));
    // The pad's new Start saves.
    r.h.send(edge("button:9", true));
    r.h.run(0.3);
    assert_ne!(r.top(), "bind");
    let pad = stored().controls.pad("Pad", true).unwrap();
    assert_eq!(pad.start.as_deref(), Some("button:9"));
    assert_eq!(
        pad.table("dance-single").unwrap()[0],
        vec!["button:14".to_string()]
    );
}

/// Round R4 (code review 4's third suspicion): a controller that goes
/// while it is being bound, a control of it held, leaves the binding
/// waiting (nothing saved, nothing stuck): Escape cancels it, and once
/// it is back it binds again from its first lane.
#[test]
fn a_controller_going_during_its_capture_leaves_nothing_half_bound() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    let before = stored().controls.clone();
    let pad = ConnectedPad {
        vendor_product: None,
        id: "Pad".into(),
        index: 0,
        standard: true,
    };
    r.h.pads(vec![pad.clone()]);
    r.section("Controls");
    r.row("pad.0");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "bind");
    let edge = |control: &str, pressed: bool| RawInput {
        device: DeviceId::Gamepad("Pad".into()),
        control: control.into(),
        pressed,
        host_time: HostTime(0.0),
        slot: 0,
    };
    // Its first lane taken, the second's press held as it goes.
    r.h.edge(edge("button:0", true));
    r.h.edge(edge("button:0", false));
    r.h.edge(edge("button:14", true));
    r.h.edge(edge("button:14", false));
    r.h.edge(edge("button:0", true));
    r.h.edge(edge("button:0", false));
    r.h.edge(edge("button:13", true));
    r.h.pads(Vec::new());
    r.h.run(0.3);
    assert_eq!(r.top(), "bind", "waiting");
    assert_eq!(stored().controls, before, "nothing saved");
    assert!(r.h.ui.held_pads().is_empty(), "nothing held");
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert_ne!(r.top(), "bind");
    assert_eq!(stored().controls, before, "nothing saved");
    // Back: bound again from its first lane.
    r.h.pads(vec![pad]);
    r.row("pad.0");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "bind");
    for b in [
        "button:14",
        "button:13",
        "button:12",
        "button:15",
        "button:9",
        "button:8",
    ] {
        r.h.edge(edge("button:0", true));
        r.h.edge(edge("button:0", false));
        r.h.edge(edge(b, true));
        r.h.edge(edge(b, false));
    }
    r.h.run(0.1);
    assert!(r.state.borrow().status.starts_with("bind review"), "{}", r.state.borrow().status);
    r.h.edge(edge("button:9", true));
    r.h.edge(edge("button:9", false));
    r.h.run(0.3);
    assert_ne!(r.top(), "bind");
    let saved = stored().controls.pad("Pad", true).unwrap().table("dance-single").unwrap().clone();
    assert_eq!(saved[0], vec!["button:14".to_string()]);
    assert_eq!(saved[1], vec!["button:13".to_string()]);
}

#[test]
fn a_back_bound_works_in_the_menus_at_once() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.h.pads(vec![ConnectedPad {
        vendor_product: None,
        id: "Pad".into(),
        index: 0,
        standard: true,
    }]);
    r.section("Controls");
    r.row("pad.0");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "bind");
    let edge = |control: &str, pressed: bool| RawInput {
        device: DeviceId::Gamepad("Pad".into()),
        control: control.into(),
        pressed,
        host_time: HostTime(0.0),
        slot: 0,
    };
    // The lanes, Start, then X (More by default) as Back.
    for b in [
        "button:14",
        "button:13",
        "button:12",
        "button:15",
        "button:9",
        "button:2",
    ] {
        r.h.edge(edge("button:0", true));
        r.h.edge(edge("button:0", false));
        r.h.edge(edge(b, true));
        r.h.edge(edge(b, false));
    }
    r.h.run(0.1);
    assert!(r.state.borrow().status.starts_with("bind review"));
    r.h.edge(edge("button:9", true));
    r.h.edge(edge("button:9", false));
    r.h.run(0.3);
    assert_ne!(r.top(), "bind");
    assert_eq!(
        stored().controls.pad("Pad", true).unwrap().back.as_deref(),
        Some("button:2")
    );
    assert_eq!(r.h.ui.hints().controls(), &stored().controls);
    // X in Settings now: Back, to the home, then out.
    assert!(!r.logged("leave"));
    r.h.edge(edge("button:2", true));
    r.h.edge(edge("button:2", false));
    r.h.run(0.3);
    assert_eq!(r.state.borrow().options_view, "home");
    r.h.edge(edge("button:2", true));
    r.h.edge(edge("button:2", false));
    r.h.run(0.3);
    assert!(r.logged("leave Back"), "{:?}", r.fake.log.borrow());
}

#[test]
fn resets_ask_first() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.step(1);
    assert_eq!(stored().speed, 2.75);
    r.section("General");
    r.row("reset.settings");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    assert_eq!(r.top(), "confirm");
    // Start on the dialog's first button keeps everything.
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_ne!(r.top(), "confirm");
    assert_eq!(stored().speed, 2.75);
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    r.h.tap(PointerKind::Mouse, "Confirm");
    r.h.run(0.3);
    assert_eq!(stored().speed, 2.5);
    assert_eq!(r.state.borrow().notice, "Settings reset.");
    assert!(r.logged("remove Settings"));
    // Removing the imported songs: the platform's part too.
    r.row("reset.songs");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    r.h.tap(PointerKind::Mouse, "Confirm");
    r.h.run(0.3);
    assert!(r.logged("remove Songs"));
}

/// A reset of the settings is in effect at once, as a launch would have
/// it: the language (the notice and the screen in it), Basic's words, the
/// judgment words, the chart ratings and whether the player's level is
/// asked for.
#[test]
fn a_reset_of_the_settings_is_in_effect_at_once() {
    use crate::state::expected::level;
    use crate::state::ratings::{Source, source};
    use crate::state::settings::{AnnouncerRemarks, ChartRatings, JudgmentWords};
    use ddi_l10n::judgments::words;
    for row in ["reset.settings", "reset.everything"] {
        let settings = Settings {
            level: Level::Advanced,
            language: Some("ja".into()),
            judgment_words: JudgmentWords::Game,
            chart_ratings: ChartRatings::Msd,
            announcer_remarks: AnnouncerRemarks::Hybrid,
            ..Settings::default()
        };
        settings.choose_language();
        let mut r = rig_stored([1280.0, 720.0], DESIGN, settings, None);
        r.h.key("Enter", "Enter");
        r.h.run(0.3);
        r.section("General");
        r.row(row);
        assert_eq!(ddi_l10n::current().tag, "ja");
        assert_eq!((source(), level::wanted()), (Source::Msd, true));
        assert_eq!(words(), JudgmentWords::Game.words());
        r.h.key("Enter", "Enter");
        r.h.run(0.2);
        r.h.tap(PointerKind::Mouse, "Confirm");
        r.h.run(0.3);
        assert_eq!(stored(), Settings::default(), "{row}");
        assert_eq!(ddi_l10n::current().tag, "en", "{row}");
        assert_eq!((source(), level::wanted()), (Source::Estimate, false), "{row}");
        assert_eq!(words(), JudgmentWords::English.words(), "{row}");
        assert!(!ddi_l10n::advanced(), "{row}");
        if row == "reset.settings" {
            assert_eq!(r.state.borrow().notice, "Settings reset.");
        }
        // The screen under the dialog too.
        let texts = r.h.texts().join(" ");
        assert!(texts.contains("Reset") && !texts.contains("リセット"), "{row}: {texts}");
    }
}

#[test]
fn rows_scroll_to_the_focused_one_and_by_wheel_and_drag() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Controls");
    let last = r.state.borrow().option_rows.last().cloned().unwrap();
    r.row(&last);
    r.h.run(0.1);
    let scroll = r.state.borrow().scroll;
    assert!(scroll > 0.0);
    let n = r.state.borrow().option_rows.len() - 1;
    let row = r.h.ui.bounds(&format!("Option{n}")).unwrap();
    let clip = r.h.ui.bounds("RowsClip").unwrap();
    assert!(row[3] <= clip[3] + 0.5, "{row:?} {clip:?}");
    // The wheel and a drag move them back.
    let at = r.h.centre("RowsClip");
    r.h.wheel_lines(at, [0.0, -3.0]);
    r.h.run(0.1);
    assert!(r.state.borrow().scroll < scroll);
    for _ in 0..2 {
        r.h.drag(PointerKind::Touch, at, [at[0], at[1] + 400.0], 0.3, 10);
        r.h.run(0.1);
    }
    assert_eq!(r.state.borrow().scroll, 0.0);
}

#[test]
fn a_tap_on_a_section_opens_it() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.h.tap(PointerKind::Mouse, "Section2");
    r.h.run(0.1);
    assert_eq!(r.state.borrow().section, "Sound");
    // Keys still move through its cards.
    r.h.key("ArrowRight", "ArrowRight");
    assert_eq!(r.state.borrow().option_id, "sample");
}

#[test]
fn a_controller_alone_gets_out_of_every_dialog() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    let edge = |control: &str, pressed: bool| {
        UiEvent::Pad(RawInput {
            device: DeviceId::Gamepad("Pad".into()),
            control: control.into(),
            pressed,
            host_time: HostTime(0.0),
            slot: 0,
        })
    };
    r.section("Controls");
    // The key dialog: the pad's B (it is standard) cancels.
    r.row("keys.lane.0");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "key");
    r.h.send(edge("button:1", true));
    r.h.send(edge("button:1", false));
    r.h.run(0.3);
    assert_ne!(r.top(), "key");
    // Binding the keyboard: the pad's B cancels.
    r.row("keys");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "bind");
    r.h.send(edge("button:1", true));
    r.h.run(0.3);
    assert_ne!(r.top(), "bind");
    r.h.send(edge("button:1", false));
    // Binding the pad itself: holding any button a second gets out.
    r.row("pad.0");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "bind");
    r.h.send(edge("button:5", true));
    r.h.run(0.5);
    assert_eq!(r.top(), "bind");
    r.h.run(0.7);
    assert_ne!(r.top(), "bind");
}

#[test]
fn the_volume_is_a_slider() {
    for (size, design) in [([1280.0, 720.0], DESIGN), ([390.0, 844.0], super::COMPACT)] {
        let mut r = rig(size, design);
        r.section("Sound");
        r.row("volume");
        let start = r.state.borrow().value.clone();
        // Keys step it, and the sample starts in the key's gesture.
        r.step(1);
        assert_ne!(r.state.borrow().value, start);
        assert!(r.logged("sample true"), "{:?}", r.fake.log.borrow());
        let track = (0..12)
            .find_map(|i| r.h.ui.bounds(&format!("Option{i}.Track")))
            .expect("the slider's track");
        let y = (track[1] + track[3]) / 2.0;
        // A tap at its left end: muted; at its right end: full.
        r.h.tap_at(PointerKind::Mouse, [track[0] + 2.0, y]);
        r.h.run(0.1);
        assert_eq!(r.state.borrow().value, "0%");
        assert_eq!(stored().volume, 0.0);
        r.h.tap_at(PointerKind::Mouse, [track[2] - 2.0, y]);
        r.h.run(0.1);
        assert_eq!(r.state.borrow().value, "100%");
        // A drag follows the pointer; the rows do not scroll.
        let scroll = r.state.borrow().scroll;
        let mid = (track[0] + track[2]) / 2.0;
        r.h.drag(
            PointerKind::Touch,
            [track[2] - 8.0, y],
            [mid, y + 40.0],
            0.3,
            6,
        );
        r.h.run(0.1);
        let v: f32 = r
            .state
            .borrow()
            .value
            .trim_end_matches('%')
            .parse()
            .unwrap();
        assert!((40.0..=60.0).contains(&v), "{v} at {size:?}");
        assert_eq!(r.state.borrow().scroll, scroll);
    }
}

#[test]
fn the_play_history_is_reset_after_asking() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    r.row("history.export");
    assert_eq!(r.state.borrow().value, "Export");
    r.step(1);
    assert_eq!(r.state.borrow().value, "Import…");
    r.step(1);
    assert_eq!(r.state.borrow().value, "Reset");
    r.press_lit();
    r.h.run(0.3);
    assert_eq!(r.top(), "confirm");
    // How many, and Export offered first; Cancel has the focus.
    let texts = r.h.texts().join(" ");
    assert!(texts.contains("the 5 plays"), "{texts}");
    assert_eq!(r.h.ui.focused(), Some("Cancel"));
    r.h.tap(PointerKind::Mouse, "Extra");
    r.h.run(0.1);
    assert!(r.logged("export"));
    assert_eq!(r.top(), "confirm");
    assert!(!r.logged("remove"));
    r.h.tap(PointerKind::Mouse, "Confirm");
    r.h.run(0.3);
    assert_ne!(r.top(), "confirm");
    assert!(r.logged("remove History"));
}

/// Round R4 (F5, code review 4): a card's note was cut at its first
/// newline, the rest drawn as a quiet word at its foot (meant for
/// Sharing's Server alone, its address then Default or Custom); a note
/// whose data has a newline lost its tail to the foot. Now a note is
/// drawn whole, and the foot is a row's own (`OptionDef::foot`).
#[test]
fn a_cards_note_is_drawn_whole_and_its_foot_is_its_own() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.model.borrow_mut().settings.sharing = true;
    r.model.borrow_mut().world.share_url = "https://w/a\nb".into();
    *r.feed.borrow_mut() = Some(r.model.borrow().data());
    r.h.ui
        .broadcast(crate::Message::new(super::options::OPTIONS_CHANGED));
    r.h.run(0.1);
    r.section("General");
    r.row("share.server");
    r.h.run(0.1);
    let i = super::options_room::card_index(&r.env, "share.server");
    let text = |r: &Rig, part: &str| match &r.h.actor(&format!("Option{i}.{part}")).kind {
        ddi_actor::Kind::Text(t) => t.text().to_string(),
        _ => panic!("{part} is text"),
    };
    assert!(text(&r, "Note").ends_with('b'), "{:?}", text(&r, "Note"));
    assert_eq!(text(&r, "Foot"), "Default");
}

#[test]
fn a_tap_on_the_rows_empty_space_presses_nothing() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    // Multiplayer, short, and its Twitch access with a button (connected).
    r.model.borrow_mut().world.twitch = super::options_model::TwitchRow {
        signed_in: true,
        features: vec!["chat".into()],
        login: "someone".into(),
        ..Default::default()
    };
    *r.feed.borrow_mut() = Some(r.model.borrow().data());
    r.h.ui
        .broadcast(crate::Message::new(super::options::OPTIONS_CHANGED));
    r.h.run(0.1);
    r.section("Multiplayer");
    r.row("twitch");
    assert_eq!(r.state.borrow().value, "Disconnect");
    assert_eq!(r.state.borrow().option_also, "General");
    let clip = r.h.ui.bounds("RowsClip").expect("the rows");
    let at = r
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|id| id == "twitch")
        .unwrap();
    // The last card alone on its line (Battle runs on past the screen
    // since round ST3's When you host): the line's empty space beside it.
    let card = r.h.ui.bounds(&format!("Option{at}")).expect("its card");
    assert!(
        clip[2] - card[2] > 200.0,
        "room beside the last card: {clip:?} {card:?}"
    );
    // Beside the last card, far to the right of its buttons: the rows
    // keep the focus, and nothing is pressed.
    r.h.tap_at(
        PointerKind::Mouse,
        [(card[2] + clip[2]) / 2.0, (card[1] + card[3]) / 2.0],
    );
    r.h.run(0.1);
    assert_ne!(r.top(), "confirm", "nothing pressed");
    assert_eq!(r.h.ui.focused(), Some("RowsClip"));
    assert_eq!(r.state.borrow().option_id, "twitch");
    // The button itself still asks.
    let i = r
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|id| id == "twitch")
        .unwrap();
    r.h.tap(PointerKind::Mouse, &format!("Option{i}.Button0"));
    r.h.run(0.2);
    assert_eq!(r.top(), "confirm");
}

/// Round PC: Twitch access follows the platform's while Settings shows
/// (a sign-in, a trip through Twitch or the server's answer coming in
/// meanwhile), says what is not known yet as such, never as signed out,
/// and asks at its Check; what the model's world was given otherwise is
/// left alone until the platform's own changes.
#[test]
fn twitch_access_follows_the_sign_in_while_settings_shows() {
    use super::options_model::{TwitchRow, TwitchStatus};
    ddi_l10n::set_language("en");
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    r.row("twitch");
    let note = |r: &Rig| {
        let d = r.model.borrow().data();
        let o = d
            .sections
            .iter()
            .flat_map(|s| &s.options)
            .find(|o| o.id == "twitch")
            .unwrap()
            .clone();
        o.note.clone()
    };
    assert_eq!(note(&r), "Nothing connected");
    // Not asked on this device: said so, and Check asks.
    *r.fake.twitch.borrow_mut() = Some(TwitchRow {
        status: TwitchStatus::Unasked,
        ..Default::default()
    });
    r.h.run(0.1);
    assert_eq!(note(&r), "Not checked on this device");
    assert_eq!(r.state.borrow().value, "Check");
    // A card of one action: Enter presses it.
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(r.logged("check twitch"));
    assert_eq!(note(&r), "Checking…");
    // The platform says it is being asked, then the answer.
    *r.fake.twitch.borrow_mut() = Some(TwitchRow {
        status: TwitchStatus::Checking,
        ..Default::default()
    });
    r.h.run(0.1);
    assert_eq!(note(&r), "Checking…");
    let connected = TwitchRow {
        signed_in: true,
        features: vec!["bans".into(), "chat".into()],
        login: "carol".into(),
        ..Default::default()
    };
    *r.fake.twitch.borrow_mut() = Some(connected.clone());
    r.h.run(0.1);
    assert_eq!(note(&r), "carol: bans and timeouts, chat");
    assert_eq!(r.state.borrow().value, "Disconnect");
    // A test's own world is left alone while the platform's is the same.
    r.model.borrow_mut().world.twitch = TwitchRow::default();
    r.h.run(0.1);
    assert_eq!(r.model.borrow().world.twitch, TwitchRow::default());
    // The server not answering a first read: said so, Try again asks.
    *r.fake.twitch.borrow_mut() = Some(TwitchRow {
        status: TwitchStatus::Unreachable,
        ..Default::default()
    });
    r.h.run(0.1);
    assert_eq!(note(&r), "Couldn’t check: the server didn’t answer");
    assert_eq!(r.state.borrow().value, "Try again");
}

/// Twitch access's card (round TL): Twitch's Glitch in its picture in each
/// of its states (signed out, signed in with nothing connected, connected),
/// in General and in Battle's second place alike: never inside what the
/// card fades (with nothing connected it has nothing to press and
/// fades), never tinted, faded or struck, its proportions kept, its clear space inside
/// the picture, no narrower than its least.
#[test]
fn twitch_access_shows_the_glitch_whole_in_every_state() {
    use super::options_cards_art::{GLITCH_CLEAR, GLITCH_LEAST, GLITCH_TALL, TWITCH_GLITCH};
    use super::options_model::TwitchRow;
    fn names(a: &ddi_actor::Actor, out: &mut Vec<String>) {
        out.push(a.name.clone());
        if let ddi_actor::Kind::Frame(children) = &a.kind {
            for c in children {
                names(c, out);
            }
        }
    }
    let mut r = rig([1280.0, 720.0], DESIGN);
    let states = [
        TwitchRow::default(),
        TwitchRow {
            signed_in: true,
            features: Vec::new(),
            login: "someone".into(),
            ..Default::default()
        },
        TwitchRow {
            signed_in: true,
            features: vec!["bans".into(), "chat".into()],
            login: "someone".into(),
            ..Default::default()
        },
    ];
    for (k, row) in states.into_iter().enumerate() {
        r.model.borrow_mut().world.twitch = row;
        *r.feed.borrow_mut() = Some(r.model.borrow().data());
        r.h.ui
            .broadcast(crate::Message::new(super::options::OPTIONS_CHANGED));
        r.h.run(0.1);
        for section in ["General", "Multiplayer"] {
            r.section(section);
            r.row("twitch");
            r.h.run(0.1);
            let i = r
                .state
                .borrow()
                .option_rows
                .iter()
                .position(|id| id == "twitch")
                .unwrap();
            let card = format!("Option{i}");
            let content = r.h.ui.actor(&format!("{card}.Content")).unwrap();
            // With nothing to press (nothing connected) the card fades:
            // the mark is outside what fades.
            assert_eq!(content.base_alpha < 1.0, k < 2, "{section} {k}");
            let mut inside = Vec::new();
            names(content, &mut inside);
            let mark = |n: &String| n.ends_with(".Picture") || n == "Glitch";
            assert!(!inside.iter().any(mark), "{section} {k}");
            let picture = r.h.ui.actor(&format!("{card}.Picture")).unwrap();
            assert_eq!(picture.base_alpha, 1.0);
            let mut drawn = Vec::new();
            names(picture, &mut drawn);
            assert!(!drawn.iter().any(|n| n == "Strike"), "{section} {k}: {drawn:?}");
            let glitch = r.h.ui.actor("Glitch").expect("the Glitch");
            assert_eq!(glitch.base_alpha, 1.0);
            assert_eq!(glitch.current().diffuse(), [1.0; 4], "its own colors");
            let ddi_actor::Kind::Sprite(s) = &glitch.kind else {
                panic!("a sprite");
            };
            let source = r.h.ui.texture_source(s.texture).expect("its image");
            assert_eq!(&*source.source, TWITCH_GLITCH);
            // Nothing done to it: no outline, cut, soft edge, paint or
            // change of saturation.
            let shape = (s.shape.radius, s.shape.soft, s.shape.outline);
            assert_eq!((shape, s.shape.saturation), ((0.0, 0.0, 0.0), 1.0));
            assert!(s.shape.vivid.is_none() && s.shape.graph.is_none());
            assert_eq!(glitch.base_rotation, [0.0; 3]);
            // Its proportions, its least, its clear space in the picture.
            let g = r.h.ui.bounds("Glitch").unwrap();
            let p = r.h.ui.bounds(&format!("{card}.Picture")).unwrap();
            let (gw, gh) = (g[2] - g[0], g[3] - g[1]);
            assert!((gh / gw - GLITCH_TALL).abs() < 1e-3, "{gw}×{gh}");
            assert!(gw >= GLITCH_LEAST, "{gw}");
            let x = gw * GLITCH_CLEAR;
            let body = gw * 2300.0 / 2400.0;
            assert!(g[0] - p[0] >= x && p[2] - g[2] >= x, "{g:?} in {p:?}");
            assert!(g[1] - p[1] >= x, "{g:?} in {p:?}");
            assert!(p[3] - (g[1] + body) >= 1.5 * x, "{g:?} in {p:?}");
        }
    }
}

/// Round DW: Twitch access's card signed in with nothing allowed ("Signed
/// in as …" and that the sign-in alone reads nothing) laid out whole, its
/// note on one line uncut (squeezed at most as a run may be, never cut
/// with "…", for a login of up to 13 letters; a longer one is cut at its
/// end) and its description in the panel uncut, in English and Japanese,
/// in General and in Battle's "From other sections" copy.
#[test]
fn twitch_access_signed_in_with_nothing_allowed_is_laid_out_whole() {
    use super::options_model::TwitchRow;
    for lang in ["en", "ja"] {
        ddi_l10n::set_language(lang);
        let mut r = rig([1280.0, 720.0], DESIGN);
        r.model.borrow_mut().world.twitch = TwitchRow {
            signed_in: true,
            features: Vec::new(),
            login: "abcdefghijklm".into(),
            ..Default::default()
        };
        *r.feed.borrow_mut() = Some(r.model.borrow().data());
        r.h.ui
            .broadcast(crate::Message::new(super::options::OPTIONS_CHANGED));
        r.h.run(0.1);
        let note = ddi_l10n::msg::twitch::signed_in(ddi_l10n::UiText::data("abcdefghijklm"))
            .to_string();
        let description = ddi_l10n::msg::twitch::signed_in_description().to_string();
        for section in ["General", "Multiplayer"] {
            r.section(section);
            r.row("twitch");
            r.h.run(0.1);
            let i = r
                .state
                .borrow()
                .option_rows
                .iter()
                .position(|id| id == "twitch")
                .unwrap();
            let shown = r.h.ui.actor(&format!("Option{i}.Note")).expect("the note");
            let ddi_actor::Kind::Text(t) = &shown.kind else {
                panic!("a text");
            };
            assert_eq!(t.text(), note, "{lang} {section}");
            assert!(
                crate::look::mono_width(t.text(), 12.0)
                    <= t.max_width / ddi_actor::ELLIPSIS_SQUEEZE,
                "{lang} {section}: {} in {}",
                crate::look::mono_width(t.text(), 12.0),
                t.max_width
            );
            // The description's lines, whole.
            let lines: Vec<String> = (0..8)
                .filter_map(|k| {
                    let a = r.h.ui.actor(&format!("Description.Line{k}"))?;
                    match &a.kind {
                        ddi_actor::Kind::Text(t) => Some(t.text().to_string()),
                        _ => None,
                    }
                })
                .collect();
            let squeeze = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
            assert_eq!(
                squeeze(&lines.concat()),
                squeeze(&description),
                "{lang} {section}: {lines:?}"
            );
        }
    }
    ddi_l10n::set_language("en");
}

/// Round VF: the images files give Settings' home's drawings (Sound's
/// speaker, Controls' controller, General's 語) are those drawing ahead
/// plans for a shell to load with the home's stills, at the sides the
/// home asks for them, so they are in on its first frame; none where the
/// tiles have no room for a picture.
#[test]
fn the_homes_images_are_planned_at_the_sides_it_draws_them() {
    for (size, design) in [([1280.0, 720.0], DESIGN), ([1920.0, 1080.0], DESIGN), ([390.0, 844.0], super::COMPACT)] {
        let mut r = rig_home(size, design, Level::Advanced, None);
        r.h.run(0.5);
        let planner = super::options::ahead::Planner::new(&r.env, &r.model, r.h.ui.viewport(), false);
        let mut planned: Vec<(String, u32)> =
            planner.images().iter().map(|(s, side)| (s.clone(), crate::textures::drawn_side(*side) as u32)).collect();
        planned.sort();
        // The speaker where the look gives one (the tests' plain look
        // does not; the theme's does).
        let speaker = r.env.look.image("Volume.Icon").map(str::to_string);
        let sources: Vec<&str> = speaker.iter().map(String::as_str).chain(["ui/controller.svg", "ui/language.svg"]).collect();
        let mut asked: Vec<(String, u32)> = (1..=r.h.ui.texture_count() as u32)
            .filter_map(|id| r.h.ui.texture_source(id))
            .filter(|t| !t.blurred && sources.contains(&&*t.source))
            .map(|t| (t.source.to_string(), t.side as u32))
            .collect();
        asked.sort();
        asked.dedup();
        if size[0] < size[1] {
            assert!(planned.is_empty(), "{size:?}: {planned:?}");
        } else {
            assert_eq!(planned.len(), sources.len(), "{size:?}: {planned:?}");
        }
        assert_eq!(planned, asked, "{size:?}");
    }
}

/// Round VF: a Twitch login of Twitch's longest, 25 letters, in Twitch
/// access's note ("Signed in as …" and the connected note), in English
/// and Japanese, in General and in Battle's copy, wide and upright: the
/// note's words kept whole and the login cut where there is no room, its
/// "…" right where it is cut; a short login whole.
#[test]
fn a_long_twitch_login_is_cut_with_its_ellipsis_in_the_note() {
    use super::options_model::TwitchRow;
    for lang in ["en", "ja"] {
        ddi_l10n::set_language(lang);
        for (size, design) in [([1280.0, 720.0], DESIGN), ([390.0, 844.0], super::COMPACT)] {
            for (login, features) in [
                ("abcdefghijklmnopqrstuvwxy", vec![]),
                ("abcdefghijklmnopqrstuvwxy", vec!["chat".to_string()]),
                ("abc", vec![]),
            ] {
                let mut r = rig(size, design);
                r.model.borrow_mut().world.twitch = TwitchRow {
                    signed_in: true,
                    features: features.clone(),
                    login: login.into(),
                    ..Default::default()
                };
                *r.feed.borrow_mut() = Some(r.model.borrow().data());
                r.h.ui
                    .broadcast(crate::Message::new(super::options::OPTIONS_CHANGED));
                r.h.run(0.1);
                for section in ["General", "Multiplayer"] {
                    r.section(section);
                    r.row("twitch");
                    r.h.run(0.1);
                    let i = r.state.borrow().option_rows.iter().position(|id| id == "twitch").unwrap();
                    let shown = r.h.ui.actor(&format!("Option{i}.Note")).expect("the note");
                    let ddi_actor::Kind::Text(t) = &shown.kind else {
                        panic!("a text");
                    };
                    let what = format!("{lang} {size:?} {login} {features:?} {section}");
                    let (before, after) = t.text().split_once(login).expect("the login in its note");
                    let drawn = t.shown().to_string();
                    if login == "abc" {
                        assert_eq!(drawn, t.text(), "{what}");
                        continue;
                    }
                    // The words before the login whole, and after it (but
                    // a list of what is connected, which may be cut).
                    assert!(drawn.starts_with(before), "{what}: {drawn:?}");
                    let name = &drawn[before.len()..];
                    let whole = name.starts_with(login);
                    let cut = name.find('…').is_some_and(|e| e > 0 && login.starts_with(&name[..e]));
                    assert!(whole || cut, "{what}: {drawn:?}");
                    if features.is_empty() {
                        assert!(drawn.ends_with(after), "{what}: {drawn:?}");
                    }
                }
            }
        }
    }
    ddi_l10n::set_language("en");
}

/// The last cursor `requests` set, if any.
fn cursor_in(requests: &[UiRequest]) -> Option<crate::request::Cursor> {
    requests.iter().rev().find_map(|r| match r {
        UiRequest::SetCursor(c) => Some(*c),
        _ => None,
    })
}

#[test]
fn the_mouse_shows_a_pointer_over_what_a_tap_acts_on() {
    use crate::request::Cursor;
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    let i = r
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|id| id == "history.export")
        .unwrap();
    let button = r.h.centre(&format!("Option{i}.Button0"));
    assert_eq!(cursor_in(&r.h.hover(button)), Some(Cursor::Pointer));
    // Still: nothing more to tell.
    assert_eq!(cursor_in(&r.h.hover([button[0] + 1.0, button[1]])), None);
    // The rows' empty space: the default again.
    let clip = r.h.ui.bounds("RowsClip").unwrap();
    assert_eq!(
        cursor_in(&r.h.hover(clip_mid(&clip))),
        Some(Cursor::Default)
    );
    // A section's tab (focusable): a pointer.
    assert_eq!(
        cursor_in(&r.h.hover(r.h.centre("Section0"))),
        Some(Cursor::Pointer)
    );
    // Back over the empty space, then a link.
    r.h.hover(clip_mid(&clip));
    assert_eq!(
        cursor_in(&r.h.hover(r.h.centre("Link.Calibrate"))),
        Some(Cursor::Pointer)
    );
    // Gone from the surface: the default.
    let left = r.h.send(crate::UiEvent::Pointer(crate::PointerEvent {
        id: 1,
        kind: PointerKind::Mouse,
        phase: crate::PointerPhase::Leave,
        pos: [0.0, 0.0],
        buttons: 0,
        modifiers: Default::default(),
        time: 0.0,
    }));
    assert_eq!(cursor_in(&left), Some(Cursor::Default));
}

fn clip_mid(clip: &[f32; 4]) -> [f32; 2] {
    [(clip[0] + clip[2]) / 2.0, clip[3] - 10.0]
}

#[test]
fn plays_are_imported_from_the_history_row_inside_the_press() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    r.row("history.export");
    r.step(1);
    assert_eq!(r.state.borrow().value, "Import…");
    r.press_lit();
    assert!(r.logged("import true"));
    // With no plays kept, Import alone; while one runs, it is not offered.
    let mut m = OptionsModel::new(Settings::default(), World::default());
    let row = |m: &OptionsModel| {
        m.data()
            .sections
            .iter()
            .flat_map(|s| s.options.iter())
            .find(|o| o.id == "history.export")
            .cloned()
            .unwrap()
    };
    assert_eq!(row(&m).note, "no plays kept yet");
    assert_eq!(
        m.action("history.export", 0),
        super::options_model::Act::ImportPlays
    );
    m.world.importing_plays = true;
    assert_eq!(row(&m).note, "importing plays…");
    assert_eq!(
        m.action("history.export", 0),
        super::options_model::Act::Nothing
    );
    m.world.plays = 3;
    assert_eq!(
        m.action("history.export", 0),
        super::options_model::Act::Export
    );
    m.world.importing_plays = false;
    assert_eq!(
        m.action("history.export", 2),
        super::options_model::Act::Confirm(Reset::History)
    );
    // While the history is still being read (desktop's start): said, and
    // nothing offered, Re-judge neither.
    m.world.reading_plays = true;
    assert_eq!(row(&m).note, "reading the play history…");
    assert_eq!(row(&m).kind, super::data::OptionKind::Actions(vec![]));
    assert_eq!(
        m.action("history.export", 0),
        super::options_model::Act::Nothing
    );
    assert_eq!(m.action("rejudge", 0), super::options_model::Act::Nothing);
}

#[test]
fn the_footer_calibrates_from_any_section() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    assert!(r.h.ui.bounds("Link.Calibrate").is_some());
    r.h.tap(PointerKind::Mouse, "Link.Calibrate");
    assert!(r.logged("leave Calibrate"), "{:?}", r.fake.log.borrow());
}

#[test]
fn a_controller_lane_takes_one_more_control_as_the_keyboard_does() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    let edge = |control: &str, pressed: bool| {
        UiEvent::Pad(RawInput {
            device: DeviceId::Gamepad("Pad".into()),
            control: control.into(),
            pressed,
            host_time: HostTime(0.0),
            slot: 0,
        })
    };
    let press = |r: &mut Rig, control: &str| {
        r.h.send(edge(control, true));
        r.h.send(edge(control, false));
        r.h.run(0.3);
    };
    let single = ddi_chart::Layout::dance_single();
    let table = || {
        stored()
            .controls
            .pad_table("Pad", true, &ddi_chart::Layout::dance_single())
            .unwrap()
    };
    r.section("Controls");
    // The standard pad's Left: the d-pad's and X.
    r.row("pad.0.lane.0");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "key");
    // Its Start is refused, a key asks for the controller.
    press(&mut r, "button:9");
    assert_eq!(r.top(), "key");
    r.raw("KeyQ");
    assert_eq!(r.top(), "key");
    // A shoulder button: added to Left, kept with the others.
    press(&mut r, "button:5");
    assert_ne!(r.top(), "key");
    assert_eq!(
        table()[0],
        ["button:4", "button:14", "button:2", "button:5"]
    );
    assert!(
        r.state
            .borrow()
            .notice
            .ends_with("moved from Right to Left."),
        "{}",
        r.state.borrow().notice
    );
    // A play reads both: the first and the added one play Left.
    let b = stored().controls.resolve(
        &single,
        &[ConnectedPad {
            vendor_product: None,
            id: "Pad".into(),
            index: 0,
            standard: true,
        }],
    );
    let pad = DeviceId::Gamepad("Pad".into());
    assert_eq!(b.lane_of(&pad, "button:14"), Some(0));
    assert_eq!(b.lane_of(&pad, "button:5"), Some(0));
    // B is a lane's, not Back, on the controller bound: it moves.
    r.row("pad.0.lane.0");
    r.press_lit();
    r.h.run(0.2);
    press(&mut r, "button:1");
    assert_eq!(
        table()[0],
        ["button:4", "button:14", "button:2", "button:5", "button:1"]
    );
    assert!(table()[3].iter().all(|c| c != "button:1"));
    assert!(
        r.state
            .borrow()
            .notice
            .ends_with("moved from Right to Left."),
        "{}",
        r.state.borrow().notice
    );
    // Its Back cancels, nothing changed.
    r.row("pad.0.lane.1");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "key");
    press(&mut r, "button:8");
    assert_ne!(r.top(), "key");
    assert_eq!(table()[1], ["button:6", "button:13", "button:0"]);
    // Clear empties the lane.
    r.step(1);
    r.press_lit();
    r.h.run(0.2);
    assert!(table()[1].is_empty());
    assert_eq!(table()[0].len(), 5);
}

#[test]
fn controller_capture_can_bind_face_buttons_skip_and_redo() {
    fn press(h: &mut Harness, n: u16) {
        let control = format!("button:{n}");
        for down in [true, false] {
            h.controller(&Default::default(), "Pad", true, &control, down);
        }
        h.run(0.02);
    }
    for (size, design) in [
        ([1280.0, 720.0], DESIGN),
        ([844.0, 390.0], super::COMPACT),
        ([390.0, 844.0], super::COMPACT),
    ] {
        let mut r = rig(size, design);
        r.section("Controls");
        r.row("pad.0");
        r.press_lit();
        r.h.run(0.3);
        for n in [2, 0, 3, 1] {
            press(&mut r.h, 0); // arm; the release must never become a binding
            press(&mut r.h, n);
            assert_eq!(r.top(), "bind", "East is capturable");
        }
        assert!(r.state.borrow().status.starts_with("bind step 4"));
        for _ in 0..2 {
            press(&mut r.h, 13);
            assert_eq!(r.h.ui.focused(), Some("Skip"));
            press(&mut r.h, 0);
        }
        assert!(r.state.borrow().status.starts_with("bind review"));
        press(&mut r.h, 13);
        assert_eq!(r.h.ui.focused(), Some("Redo"));
        press(&mut r.h, 0);
        assert!(r.state.borrow().status.starts_with("bind step 0"));
        press(&mut r.h, 1);
        r.h.run(0.3);
        assert_ne!(r.top(), "bind");
        assert!(
            stored().controls.pads.is_empty(),
            "cancelled capture saves nothing"
        );
    }
}

#[test]
fn the_sharing_section_shows_only_with_the_switch_and_keeps_the_token() {
    use super::options_model::Act;
    let mut m = OptionsModel::new(Settings::default(), World::default());
    let shared = |d: &super::data::OptionsData| -> Vec<super::data::OptionDef> {
        d.sections
            .iter()
            .flat_map(|s| s.options.iter().map(move |o| (s, o)))
            .filter(|(_, o)| o.id.starts_with("share."))
            .map(|(s, o)| {
                // In Data and privacy, at its end (`options_tree`).
                assert_eq!(s.id, "General");
                o.clone()
            })
            .collect()
    };
    assert!(shared(&m.data()).is_empty());
    m.settings.sharing = true;
    m.world.share_url = "https://w/share".into();
    // At Advanced alone since the experimental settings took its switch
    // (plan `ui-levels`, stage 4).
    assert!(shared(&m.data_at(Level::Basic)).is_empty());
    m.settings.level = Level::Advanced;
    let data = m.data();
    let sharing = shared(&data);
    // At the end of Online and privacy, before Troubleshooting.
    assert_eq!(sharing[0].heading, None);
    assert_eq!(sharing[0].group, "Online and privacy");
    let data_rows = &data
        .sections
        .iter()
        .find(|s| s.id == "General")
        .unwrap()
        .options;
    let about = data_rows.iter().position(|o| o.id == "share.about").unwrap();
    assert_eq!(data_rows[about + 1].id, "graphics");
    let token = &sharing[0];
    assert_eq!(token.id, "share.token");
    assert_eq!(token.note, "not set");
    assert_eq!(token.values(), ["Set…"]);
    assert_eq!(sharing[1].note, "a token first");
    // The server's address, and under it whether it is the game's own
    // (round PN).
    assert_eq!(sharing[2].note, "https://w/share");
    assert_eq!(sharing[2].foot, "Default");
    m.world.share_url_custom = true;
    assert_eq!(shared(&m.data())[2].note, "https://w/share");
    assert_eq!(shared(&m.data())[2].foot, "Custom");
    m.world.share_url_custom = false;
    assert!(matches!(m.action("share.token", 0), Act::ShareToken));
    m.set_share_token("  secret  ");
    assert_eq!(m.settings.share_token, "secret");
    // Round HY: a token set keeps sharing on (the web's address gives it
    // for the page alone), a token cleared keeps it off.
    assert!(m.settings.sharing, "kept on with its token");
    let token = shared(&m.data())[0].clone();
    assert_eq!(token.note, "set");
    assert_eq!(token.values(), ["Change…", "Clear"]);
    assert!(matches!(m.action("share.token", 1), Act::Done));
    assert!(m.settings.share_token.is_empty());
    assert!(!m.settings.sharing, "kept off with its token cleared");
}

/// Desktop opens the experimental settings over Options: a switch set
/// there through [`options_shell::experimental_store`] is the model's, so
/// Options' next change keeps it (the screen's own store, writing the
/// settings beside the model, would have it undone), and Options' rows
/// are fed for the way back.
#[test]
fn a_switch_set_over_options_survives_its_next_change() {
    storage::install(Rc::new(MemoryStore::default()));
    crate::state::settings::forget_all_given();
    let model = Rc::new(RefCell::new(OptionsModel::new(
        Settings::load(),
        World::default(),
    )));
    let feed: super::options::OptionsFeed = Rc::default();
    let store = options_shell::experimental_store(model.clone(), feed.clone());
    let kept = store(&mut |s| {
        crate::state::experimental::switch("rooms.watch_link")
            .unwrap()
            .set(s, true)
    });
    assert!(kept.multiplayer_watch_link);
    assert!(Settings::load().multiplayer_watch_link, "kept");
    assert!(feed.borrow().is_some(), "Options' rows fed for the way back");
    model.borrow_mut().change("reverse", 1);
    let after = Settings::load();
    assert!(after.reverse, "the next change kept");
    assert!(after.multiplayer_watch_link, "and the switch with it");
}

/// Sharing given for the page by the web's `#/?share=1`: the token
/// cleared (its Clear, or the dialog left empty) ends it for the page
/// too, so the Sharing rows and song select's Share… go at once (review
/// 2); a token set is the person's own choice, which the page follows.
#[test]
fn clearing_the_token_ends_sharing_given_for_the_page() {
    use super::options_model::Act;
    use crate::state::experimental::Switch;
    use crate::state::settings::{give_sharing, given};
    storage::install(Rc::new(MemoryStore::default()));
    let shared = |m: &OptionsModel| {
        m.data()
            .sections
            .iter()
            .flat_map(|s| &s.options)
            .any(|o| o.id.starts_with("share."))
    };
    for clear in [
        |m: &mut OptionsModel| assert!(matches!(m.action("share.token", 1), Act::Done)),
        |m: &mut OptionsModel| m.set_share_token("  "),
    ] {
        give_sharing(Some(true));
        let settings = Settings {
            level: Level::Advanced,
            ..Settings::default()
        };
        let sharing = settings.sharing_on();
        assert!(sharing, "given for the page");
        let mut m = OptionsModel::new(settings, World::default());
        m.set_share_token("secret");
        assert!(shared(&m) && m.settings.sharing_on());
        clear(&mut m);
        assert!(m.settings.share_token.is_empty());
        assert!(!shared(&m), "the Sharing rows gone at once");
        assert!(!m.settings.sharing_on(), "nor on for the page");
        assert_eq!(given(Switch::Sharing), None);
        assert!(!Settings::load().sharing_on(), "song select's Share… gone");
    }
    crate::state::settings::forget_given(Switch::Sharing);
}

#[test]
fn the_shares_dialog_lists_copies_and_deletes() {
    use ddi_library::share::ShareSummary;
    let mut rig = rig([1280.0, 720.0], DESIGN);
    rig.fake.shares.borrow_mut().extend([
        ShareSummary {
            id: "abc12345".into(),
            pack: "A pack".into(),
            songs: 2,
            bytes: 8.2e6,
            created_at: 0,
            // The harness's clock starts at zero.
            expires_at: Some(7 * 86_400),
            finished: true,
            mine: true,
        },
        ShareSummary {
            id: "xyz12345".into(),
            pack: "Theirs".into(),
            songs: 1,
            bytes: 500.0,
            created_at: 50,
            expires_at: None,
            finished: true,
            mine: false,
        },
    ]);
    {
        let mut m = rig.model.borrow_mut();
        m.settings.sharing = true;
        m.settings.share_token = "secret".into();
    }
    let data = rig.model.borrow().data();
    *rig.feed.borrow_mut() = Some(data);
    rig.h
        .ui
        .broadcast(crate::Message::new(super::options::OPTIONS_CHANGED));
    rig.h.run(0.2);
    // Sharing's rows at the end of Data and privacy.
    rig.section("General");
    rig.row("share.shares");
    // The row's List… opens the dialog, filled by the platform.
    rig.h.key("Enter", "Enter");
    rig.h.run(0.3);
    assert!(rig.fake.log.borrow().iter().any(|l| l == "list shares"));
    rig.h
        .ui
        .broadcast(crate::Message::new(options_shell::SHARES_CHANGED));
    rig.h.run(0.2);
    let texts = rig.h.texts();
    assert!(texts.iter().any(|t| t == "SHARES · ALL"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "A pack"), "{texts:?}");
    assert!(
        texts
            .iter()
            .any(|t| t == "2 songs · 8.2 MB · expires in 7 days"),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|t| t == "1 song · 500 B · never expires · another's"),
        "{texts:?}"
    );
    rig.h.tap(PointerKind::Mouse, "Copy");
    assert!(
        rig.h
            .requested(|r| matches!(r, UiRequest::CopyText(t, _) if t == "https://w/#/s/abc12345"))
            > 0
    );
    rig.h.assert_only_a_refused_copy_is_said();
    // Delete asks twice; the platform deletes and lists again.
    rig.h.tap(PointerKind::Mouse, "Delete");
    rig.h.run(0.1);
    assert!(rig.h.texts().iter().any(|t| t == "Sure? Delete"));
    rig.h.tap(PointerKind::Mouse, "Delete");
    rig.h.run(0.1);
    assert!(
        rig.fake
            .log
            .borrow()
            .iter()
            .any(|l| l == "delete share abc12345")
    );
    rig.h
        .ui
        .broadcast(crate::Message::new(options_shell::SHARES_CHANGED));
    rig.h.run(0.2);
    let texts = rig.h.texts();
    assert!(!texts.iter().any(|t| t == "A pack"), "{texts:?}");
    assert!(texts.iter().any(|t| t == "Theirs"), "{texts:?}");
    // Open: in the game (the platform's), the dialog gone; no link opened.
    rig.h.tap(PointerKind::Mouse, "Open");
    rig.h.run(0.3);
    assert!(
        rig.fake
            .log
            .borrow()
            .iter()
            .any(|l| l == "open share xyz12345")
    );
    assert!(rig.h.requested(|r| matches!(r, UiRequest::OpenUrl(_))) == 0);
    assert!(rig.h.ui.layers().iter().all(|l| l.name != "shares"));
}

/// The web's own error reports (stats step 4): a row of their own right
/// after Usage statistics, On by default and kept as set; with the
/// browser's Global Privacy Control signal its description says that none
/// is sent; desktop, which sends none, has no such row.
#[test]
fn error_reports_are_a_web_row_that_says_when_the_privacy_signal_turns_them_off() {
    let data_ids = |m: &OptionsModel| -> Vec<String> {
        m.data()
            .sections
            .iter()
            .find(|s| s.id == "General")
            .expect("the Data section")
            .options
            .iter()
            .map(|o| o.id.clone())
            .collect()
    };
    let row = |m: &OptionsModel| {
        m.data()
            .sections
            .iter()
            .flat_map(|s| s.options.clone())
            .find(|o| o.id == "error_reports")
    };
    let mut m = OptionsModel::new(Settings::default(), World::default());
    assert!(m.settings.error_reports, "On by default");
    let ids = data_ids(&m);
    let usage = ids.iter().position(|i| i == "usage_stats").unwrap();
    assert_eq!(ids[usage + 1], "error_reports");
    let r = row(&m).unwrap();
    assert_eq!(r.index, 1);
    assert!(!r.description.contains("Global Privacy Control"), "{}", r.description);
    m.change("error_reports", 0);
    assert!(!m.settings.error_reports);
    assert_eq!(row(&m).unwrap().index, 0);
    m.world.privacy_signal = true;
    let r = row(&m).unwrap();
    assert!(r.description.contains("Global Privacy Control"), "{}", r.description);
    m.world.platform = super::data::Platform::Desktop;
    assert!(row(&m).is_none(), "the desktop app sends none");
    assert!(data_ids(&m).contains(&"usage_stats".to_string()));
}

/// Basic and Advanced (plan `ui-levels`): a new player's Options
/// at Basic (Show advanced options Off); the row and More's item flip the
/// level in place, the focus kept on its row or the nearest shown above
/// it, else below it; a changed Advanced row
/// is counted at its section's end, and Show (Start, as a controller
/// presses it) opens Advanced on it.
#[test]
fn show_advanced_flips_the_level_in_place() {
    use super::options_levels::CHANGED;
    let mut r = rig_at([1280.0, 720.0], DESIGN, Level::Basic);
    assert_eq!(r.state.borrow().options_level, "Basic");
    assert!(!r.state.borrow().option_rows.contains(&"speed_source".to_string()));
    r.section("General");
    r.row("show_advanced");
    let basic = r.state.borrow().option_rows.len();
    r.step(1);
    r.h.run(0.05);
    assert_eq!(r.state.borrow().options_level, "Advanced");
    assert_eq!(r.state.borrow().option_id, "show_advanced");
    assert!(r.state.borrow().option_rows.len() > basic);
    assert_eq!(Settings::load().level, Level::Advanced);
    // The messages follow (stage 2): the genre's words at Advanced.
    assert!(ddi_l10n::advanced());
    // An Advanced row changed, then More's "Hide advanced options".
    r.section("Look");
    r.row("show_deltas");
    r.step(1);
    assert!(Settings::load().show_deltas);
    r.h.tap(PointerKind::Mouse, "More");
    r.h.run(0.3);
    r.h.tap(PointerKind::Mouse, "Item.Level.Other");
    r.h.run(0.3);
    assert_eq!(r.state.borrow().options_level, "Basic");
    assert!(!ddi_l10n::advanced(), "the plain words at Basic");
    // The nearest row above it shown at Basic.
    assert_eq!(r.state.borrow().option_id, "lyrics", "the nearest shown");
    assert!(Settings::load().show_deltas, "hidden, still set");
    // Counted at the section's end; Show opens Advanced on it.
    let count = format!("{CHANGED}Look");
    assert_eq!(r.state.borrow().option_rows.last(), Some(&count));
    r.row(&count);
    r.h.key("Enter", "Enter");
    r.h.run(0.05);
    assert_eq!(r.state.borrow().options_level, "Advanced");
    assert_eq!(r.state.borrow().section, "Look");
    assert_eq!(r.state.borrow().option_id, "show_deltas");
    assert!(ddi_l10n::advanced(), "Show: the genre's words again");
}

/// A place in Options saved before its sections were regrouped (the web's
/// history entry, plan `ui-levels`, stage 3) lands on its row in
/// the section that has it now; a row the level hides, on the first row of
/// the section that took its old section's rows; the scroll kept only in
/// the same section.
#[test]
fn a_place_saved_before_the_regrouping_finds_its_row() {
    for (level, saved, section, option, scroll) in [
        (Level::Advanced, ("Display", "language", 300.0), "General", "language", 0.0),
        // Elsewhere in Look now: scrolled into view.
        (Level::Advanced, ("Display", "show_deltas", 300.0), "Look", "show_deltas", 218.0),
        (Level::Advanced, ("Notes", "cut", 0.0), "Gameplay", "cut", 0.0),
        (Level::Advanced, ("Data", "room_ahead", 0.0), "Multiplayer", "room_ahead", 0.0),
        (Level::Advanced, ("Scroll", "gone", 0.0), "Gameplay", "speed", 0.0),
        (Level::Basic, ("Notes", "turn", 0.0), "Gameplay", "speed", 0.0),
        (Level::Basic, ("Display", "receptor_snap", 0.0), "Look", "noteskin", 0.0),
        (Level::Advanced, ("Sound", "volume", 0.0), "Sound", "volume", 0.0),
        (Level::Advanced, ("Nowhere", "nothing", 0.0), "Gameplay", "speed", 0.0),
        // Round ST1: a section of the twelve before, and Timing's rows in
        // Sound; a row saved in its second place stays there, one saved
        // in its old section lands in its home.
        (Level::Advanced, ("Timing", "audio_offset", 0.0), "Sound", "audio_offset", 40.0),
        (Level::Advanced, ("Rules", "ddi.boos", 0.0), "Gameplay", "ddi.boos", 270.0),
        (Level::Advanced, ("Look", "reduced_motion", 0.0), "Look", "reduced_motion", 940.0),
        (Level::Advanced, ("Interface", "reduced_motion", 0.0), "General", "reduced_motion", 0.0),
        (Level::Advanced, ("Song list", "start_countdown", 0.0), "Songs", "start_countdown", 0.0),
    ] {
        let r = rig_at([1280.0, 720.0], DESIGN, level);
        let (old, row, kept) = saved;
        let data = r.model.borrow().data();
        let env = Env::new(Rc::new(Plain), Rc::new(|s: &str| s.to_string()));
        let state = env.state.clone();
        let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        h.push(OptionsScreen::new(env, data, None).with_position(Some((
            old.into(),
            row.into(),
            kept,
        ))));
        h.run(0.3);
        let st = state.borrow();
        assert_eq!(
            (st.section.as_str(), st.option_id.as_str()),
            (section, option),
            "{saved:?}"
        );
        // Scrolled to show it (the top where it is in the first line).
        let i = st.option_rows.iter().position(|o| o == option).unwrap();
        let card = h.ui.bounds(&format!("Option{i}")).unwrap();
        let clip = h.ui.bounds("RowsClip").unwrap();
        assert!(card[1] >= clip[1] - 7.0 && card[3] <= clip[3] + 7.0, "{saved:?} {card:?} {clip:?}");
        // (The rows' scroll before the cards; a first line needs none.)
        if scroll == 0.0 && i == 0 {
            assert_eq!(st.scroll, 0.0, "{saved:?}");
        }
    }
    // The same section keeps its scroll.
    let r = rig_at([1280.0, 720.0], DESIGN, Level::Advanced);
    let env = Env::new(Rc::new(Plain), Rc::new(|s: &str| s.to_string()));
    let state = env.state.clone();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    let data = r.model.borrow().data();
    h.push(OptionsScreen::new(env, data, None).with_position(Some((
        "Controls".into(),
        "fast_pad_poll".into(),
        200.0,
    ))));
    h.run(0.3);
    assert_eq!(state.borrow().option_id, "fast_pad_poll");
    assert!(state.borrow().scroll > 0.0);
}

/// A chooser's state (`super::chooser`), while one is up.
fn chooser(r: &Rig) -> Option<super::ChooserState> {
    r.state.borrow().chooser.clone()
}

/// The stills the last chooser asked for, as a shell keeps a frame's
/// requests ([`super::chooser::StillsInbox`]): every request of the run
/// in order, as if one frame held them all (the worst case).
fn stills_asked(r: &Rig) -> Option<super::chooser::Stills> {
    inbox_of(&r.h.requests).0
}

/// Every Stills request of `requests` in order through a shell's inbox:
/// the want it keeps, and whether it makes the renderers ahead.
fn inbox_of(requests: &[UiRequest]) -> (Option<super::chooser::Stills>, bool) {
    let mut inbox = super::chooser::StillsInbox::default();
    for q in requests {
        if let UiRequest::Stills(s) = q
            && !is_cards(s)
        {
            inbox.push(s.clone());
        }
    }
    inbox.take()
}

/// The shells' inbox keeps each of the three asks for what it is, never
/// by what else the request holds (round PL follow-up): a warm never
/// erases a want, and a request of the kept stills alone is a want even
/// with no stills (before, kept-only was a warm with stills, and one with
/// none was a warm).
#[test]
fn the_inbox_keeps_each_ask_for_what_it_is() {
    use super::chooser::{Ask, Stills, StillsInbox};
    let kept_only = |stills: Vec<super::chooser::Still>| Stills {
        stills,
        ask: Ask::KeptOnly,
        ..Stills::default()
    };
    let mut inbox = StillsInbox::default();
    inbox.push(kept_only(Vec::new()));
    let (want, warm) = inbox.take();
    assert_eq!((want.map(|w| w.ask), warm), (Some(Ask::KeptOnly), false));
    inbox.push(Stills::default());
    inbox.push(Stills::warm());
    let (want, warm) = inbox.take();
    assert_eq!((want.map(|w| w.ask), warm), (Some(Ask::Draw), true));
    assert!(Stills::warm().warms() && !Stills::warm().kept_only());
    assert!(kept_only(Vec::new()).kept_only() && !kept_only(Vec::new()).warms());
    assert!(inbox.is_empty());
}

/// A request of the section's cards' own stills (round ST2), not a
/// chooser's.
fn is_cards(s: &super::chooser::Stills) -> bool {
    s.stills.iter().any(|x| x.source.starts_with("card-still/"))
}

#[test]
fn a_chooser_opens_from_its_row_moves_its_focus_and_picks() {
    use ddi_engine::transform::AtOnce;
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Gameplay");
    r.row("at_once");
    // Minus and plus step the card in place, no chooser.
    r.step(1);
    assert_eq!(stored().transform.at_once, AtOnce::Two);
    assert!(chooser(&r).is_none());
    r.step(-1);
    assert_eq!(stored().transform.at_once, AtOnce::Any);
    // Enter opens it over Options, the chosen tile focused.
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    assert_eq!(r.top(), super::chooser::NAME);
    let c = chooser(&r).expect("the chooser");
    assert_eq!(c.rows, ["at_once"]);
    assert_eq!(c.tiles, ["Any", "Up to two", "One"]);
    assert_eq!((c.focus, c.drawn, c.stills), (0, 0, 3));
    // Its pictures are stills of one phrase in the player's skin, drawn
    // by the shell: the notes a choice leaves out faint.
    let asked = stills_asked(&r).expect("stills");
    assert_eq!(asked.stills.len(), 3);
    let faint = |i: usize| {
        let s = asked.stills.iter().find(|s| s.source.ends_with(&format!("/{i}")));
        let p = s.and_then(|s| s.subject.phrase()).expect("a phrase");
        p.notes.iter().filter(|n| n.alpha < 1.0).count()
    };
    assert_eq!(faint(0), 0);
    assert!(faint(1) > 0 && faint(2) > faint(1), "{} {}", faint(1), faint(2));
    assert!(asked.stills.iter().all(|s| s.settings.style == "dance-single"));
    // Its tiles are stills, none live.
    assert!(asked.stills.iter().all(|s| !s.live));
    // The focus moved: nothing follows it (the field preview is covered),
    // nothing stored.
    r.h.key("ArrowRight", "ArrowRight");
    assert_eq!(chooser(&r).unwrap().focus, 1);
    assert_eq!(
        r.model.borrow().preview_settings().transform.at_once,
        AtOnce::Any
    );
    assert_eq!(stored().transform.at_once, AtOnce::Any);
    r.h.key("ArrowRight", "ArrowRight");
    // Enter picks: stored, the row shows it, the chooser gone.
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
    assert_ne!(r.top(), super::chooser::NAME);
    assert_eq!(stored().transform.at_once, AtOnce::One);
    assert_eq!(r.state.borrow().option_id, "at_once");
    assert_eq!(r.state.borrow().value, "One");
}

#[test]
fn back_leaves_a_chooser_with_nothing_changed_and_its_stills_given_up() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.model.borrow_mut().world.noteskins = vec![
        ("bundled:Delta".into(), "Delta".into()),
        ("bundled:Dake".into(), "Dake".into()),
    ];
    r.section("Look");
    r.row("noteskin");
    let before = stored();
    // A controller's confirm opens it.
    r.h.pad(MenuAction::Start, true);
    r.h.pad(MenuAction::Start, false);
    r.h.run(0.2);
    let c = chooser(&r).expect("the chooser");
    assert_eq!(c.tiles, ["Infinito", "Delta", "Dake"]);
    assert_eq!((c.drawn, c.stills), (0, 3));
    // Its stills asked for, the focused one first, each the settings its
    // choice gives.
    let asked = stills_asked(&r).expect("stills");
    assert_eq!(asked.stills.len(), 3);
    assert_eq!(asked.stills[0].settings.noteskin, None);
    assert_eq!(
        asked.stills[1].settings.noteskin.as_deref(),
        Some("bundled:Delta")
    );
    assert!(asked.stills.iter().all(|s| s.size[0] > 0 && s.size[1] > 0));
    // The field alone in each skin, a showcase of its notes; the focused
    // tile live, the others stills.
    assert!(asked.stills.iter().all(|s| s.subject.phrase().is_some()));
    let live: Vec<bool> = asked.stills.iter().map(|s| s.live).collect();
    assert_eq!(live, [true, false, false]);
    // The shell draws one: its tile fills in, the others still wait.
    asked
        .drawn
        .borrow_mut()
        .insert(asked.stills[1].source.clone());
    r.h.run(0.1);
    assert_eq!(chooser(&r).unwrap().drawn, 1);
    assert!(r.h.ui.bounds("Tile1").is_some());
    // The pad's Right: the live tile moves with the focus, the stills
    // asked again with it; nothing followed by the preview.
    r.h.pad(MenuAction::Right, true);
    r.h.pad(MenuAction::Right, false);
    let asked = stills_asked(&r).expect("stills");
    assert_eq!(asked.stills[0].settings.noteskin.as_deref(), Some("bundled:Delta"));
    let live: Vec<bool> = asked.stills.iter().map(|s| s.live).collect();
    assert_eq!(live, [true, false, false]);
    assert_eq!(r.model.borrow().preview_settings().noteskin, None);
    // Back: nothing stored, and what was still to draw given up.
    r.h.pad(MenuAction::Back, true);
    r.h.pad(MenuAction::Back, false);
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
    assert_eq!(r.model.borrow().preview_settings().noteskin, None);
    assert_eq!(stored(), before);
    assert!(stills_asked(&r).is_some_and(|s| s.stills.is_empty()));
    assert_eq!(r.state.borrow().option_id, "noteskin");
}

#[test]
fn a_tap_on_a_card_opens_its_chooser_and_a_tap_outside_closes_it() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    r.row("ddi.words");
    r.h.run(0.05);
    let rows = r.state.borrow().option_rows.clone();
    let i = rows.iter().position(|o| o == "ddi.words").unwrap();
    r.h.tap(PointerKind::Touch, &format!("Option{i}"));
    r.h.run(0.2);
    let c = chooser(&r).expect("the chooser");
    assert_eq!(c.rows, ["ddi.words"]);
    // A tap on a tile picks it.
    r.h.tap(PointerKind::Touch, "Tile1");
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
    assert_ne!(stored().judgment_words, Settings::default().judgment_words);
    // Opened again, a tap outside the panel closes it, nothing changed.
    let picked = stored();
    r.h.tap(PointerKind::Touch, &format!("Option{i}"));
    r.h.run(0.2);
    assert!(chooser(&r).is_some());
    r.h.tap_at(PointerKind::Touch, [1270.0, 710.0]);
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
    assert_eq!(stored(), picked);
    // The judgment words shown are the setting's again.
    assert_eq!(
        ddi_l10n::judgments::words(),
        stored().judgment_words.words()
    );
    // Field position's chooser: the whole screen the game draws for each
    // place (round PX-A), a still each for the shell.
    let place = rows.iter().position(|o| o == "field_place").unwrap();
    r.h.tap(PointerKind::Touch, &format!("Option{place}"));
    r.h.run(0.2);
    let c = chooser(&r).expect("the chooser");
    assert_eq!(c.rows, ["field_place"]);
    assert_eq!(c.tiles, ["Center", "Left", "Right", "Near left", "Near right"]);
    assert_eq!((c.stills, c.drawn), (5, 0));
    r.h.tap(PointerKind::Touch, "Tile2");
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
    assert_eq!(r.state.borrow().option_id, "field_place");
    assert_eq!(r.state.borrow().value, "Right");
    // A switch's card opens its On/Off chooser (round ST4): two tiles,
    // the game's own scene each (round PX-A), the other one tapped.
    let receptor = rows.iter().position(|o| o == "receptor_snap").unwrap();
    let before = stored().receptor_snap;
    r.h.tap(PointerKind::Touch, &format!("Option{receptor}"));
    r.h.run(0.2);
    let c = chooser(&r).expect("the On/Off chooser");
    assert_eq!((c.tiles.len(), c.stills, c.drawn), (2, 2, 0));
    r.h.tap(PointerKind::Touch, if before { "Tile0" } else { "Tile1" });
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
    assert_ne!(stored().receptor_snap, before);
}

/// A chooser takes the whole area between the header and the footer, over
/// the cards; the field preview is told nowhere while it is up (so neither
/// drawn nor advanced), as it is while the cards show.
#[test]
fn a_chooser_covers_the_field_preview_until_it_closes() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.h.run(0.5);
    r.section("Look");
    r.row("noteskin");
    let told = |r: &Rig| r.h.requested(|q| matches!(q, UiRequest::FieldPreview(Some(_))));
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(chooser(&r).is_some());
    assert_eq!(told(&r), 0);
    // The panel from the screen's margin to its other one, over the
    // cards.
    let panel = r.h.ui.bounds("Panel").expect("the panel");
    let cards = r.h.ui.bounds("RowsClip").expect("the cards");
    assert!(panel[0] < 60.0 && panel[2] > 1220.0, "{panel:?}");
    assert!(panel[2] >= cards[2] - 7.0 && panel[1] <= cards[1] + 7.0, "{panel:?} {cards:?}");
    r.h.key("Escape", "Escape");
    r.h.run(0.4);
    assert!(chooser(&r).is_none());
    assert_eq!(told(&r), 0);
}

#[test]
fn a_chooser_on_an_upright_phone_has_two_columns_and_scrolls() {
    let mut r = rig([390.0, 844.0], super::COMPACT);
    r.model.borrow_mut().world.noteskins = (0..8)
        .map(|i| (format!("bundled:S{i}"), format!("Skin {i}")))
        .collect();
    r.section("Look");
    r.row("noteskin");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    assert_eq!(chooser(&r).unwrap().tiles.len(), 9);
    // Bounds: left, top, right, bottom.
    let at = |r: &Rig, n: &str| r.h.ui.bounds(n).expect(n);
    let (a, b, c) = (at(&r, "Tile0"), at(&r, "Tile1"), at(&r, "Tile2"));
    let panel = at(&r, "Panel");
    // Two columns side by side within the panel, the third tile below.
    assert!((a[1] - b[1]).abs() < 4.0, "{a:?} {b:?}");
    assert!(b[0] > a[0] && b[2] <= panel[2] + 1.0, "{b:?} {panel:?}");
    assert!(c[1] > a[3] - 4.0, "{a:?} {c:?}");
    // The panel covers the cards, down to near the screen's end.
    let cards = at(&r, "RowsClip");
    assert!(panel[3] >= cards[3] - 1.0, "{panel:?} {cards:?}");
    // Down to the last tile: scrolled into view.
    for _ in 0..5 {
        r.h.key("ArrowDown", "ArrowDown");
    }
    let last = at(&r, &format!("Tile{}", chooser(&r).unwrap().focus));
    assert!(last[3] <= panel[3] + 1.0, "{last:?} {panel:?}");
    assert_eq!(chooser(&r).unwrap().focus, 8);
}

#[test]
fn a_chooser_of_two_strips_stays_open_after_each_pick_until_done_or_back() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    r.row("bg_brightness");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let c = chooser(&r).expect("the chooser");
    assert_eq!(c.rows, ["bg_brightness", "field_filter"]);
    assert!(super::chooser::stays_open(
        &super::options_choosers::spec(&r.model.borrow(), "bg_brightness").unwrap()
    ));
    // A pick in the first strip: stored at once, the chooser open, the
    // focus where it was.
    let off = c.tiles.iter().position(|t| t == "Off").unwrap();
    r.h.tap(PointerKind::Mouse, &format!("Tile{off}"));
    r.h.run(0.2);
    assert_eq!(stored().bg_brightness, 0.0);
    let c = chooser(&r).expect("still open");
    assert_eq!(c.focus, off);
    assert_eq!(r.top(), super::chooser::NAME);
    // A pick in the second strip by keys: both set.
    let last = c.tiles.len() - 1;
    for _ in 0..8 {
        if chooser(&r).unwrap().focus == last {
            break;
        }
        r.h.key("ArrowDown", "ArrowDown");
        r.h.key("ArrowRight", "ArrowRight");
    }
    assert_eq!(chooser(&r).unwrap().focus, last);
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    assert_eq!(stored().bg_brightness, 0.0);
    assert_eq!(stored().field_filter, 0.8);
    assert!(chooser(&r).is_some());
    // Up from the first row reaches Done; it closes, keeping both.
    for _ in 0..6 {
        r.h.key("ArrowUp", "ArrowUp");
    }
    assert_eq!(r.h.ui.focused(), Some("Close"));
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
    assert_eq!((stored().bg_brightness, stored().field_filter), (0.0, 0.8));
    // Opened again, a pick then Back: closed, the pick kept.
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    r.h.tap(PointerKind::Touch, "Tile1");
    r.h.run(0.2);
    let picked = stored().bg_brightness;
    assert!(picked > 0.0);
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
    assert_eq!(stored().bg_brightness, picked);
}

/// A chooser opened by itself on default settings at 1280×720, motion
/// reduced or not: the last stills it asked for.
fn stills_of(id: &str, reduced: bool) -> super::chooser::Stills {
    use super::chooser::{Area, ChooserDialog, Host};
    use crate::state::settings::ReducedMotion;
    storage::install(Rc::new(MemoryStore::default()));
    let model = OptionsModel::new(Settings::default(), World::default());
    let fold: FoldFn = Rc::new(|s: &str| s.to_string());
    let env = Env::new(Rc::new(Plain), fold);
    let motion = if reduced { ReducedMotion::On } else { ReducedMotion::Off };
    env.follow_motion(motion, false);
    let spec = super::options_choosers::spec(&model, id).expect("its chooser");
    let host = Host {
        pick: Rc::new(|_, _, _| {}),
        respec: Rc::new(|| None),
        sound: None,
        clock: None,
    };
    let area = Area {
        screen: [1280.0, 720.0],
        zoom: 1.0,
        panel: [32.0, 80.0, 1216.0, 592.0],
        upright: false,
    };
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ChooserDialog::new(env, spec, area, host));
    h.run(0.2);
    h.requests
        .iter()
        .rev()
        .find_map(|q| match q {
            UiRequest::Stills(s) => Some(s.clone()),
            _ => None,
        })
        .expect("stills asked for")
}

/// Round SM3: on a phone held sideways every chooser's tile fits the
/// chooser's room with the outline around it (a note of two lines and more
/// took the outline's bottom off), and says all its words that the spec's
/// lines have room for; each reached by keys, in both languages.
#[test]
fn a_choosers_tiles_fit_a_phone_held_sideways() {
    use super::chooser::{ChooserDialog, Host};
    use super::options_choosers::Entry;
    storage::install(Rc::new(MemoryStore::default()));
    let size = [844.0, 390.0];
    let model = OptionsModel::new(Settings::default(), World::default());
    let mut choosers = 0;
    for language in ["en", "ja"] {
        assert!(ddi_l10n::set_language(language));
        let ids: Vec<String> = (model.data_at(Level::Advanced).sections.iter())
            .flat_map(|s| s.options.iter().map(|o| o.id.clone()))
            .collect();
        for id in ids {
            let Some(Entry::Tiles(spec)) = super::options_choosers::entry(&model, &id) else {
                continue;
            };
            let env = Env::new(Rc::new(Plain), Rc::new(|s: &str| s.to_string()));
            let area = OptionsScreen::chooser_area_on(&env, size, 1.0, true);
            let host = Host {
                pick: Rc::new(|_, _, _| {}),
                respec: Rc::new(|| None),
                sound: None,
                clock: None,
            };
            let mut h = Harness::new(super::COMPACT, size, 1.0, TextMode::Mirror);
            let tiles = spec.tiles.len();
            h.push(ChooserDialog::new(env, spec, area, host));
            // It opens on the chosen tile: from the first one, every tile.
            for _ in 1..tiles {
                h.key("ArrowLeft", "ArrowLeft");
            }
            for i in 0..tiles {
                h.run(0.2);
                let tile = format!("Tile{i}");
                assert_eq!(h.ui.focused(), Some(tile.as_str()), "{id}, {language}");
                let [_, top, _, bottom] = h.ui.bounds_of(&tile, "Plate").unwrap();
                let clip = h.actor("GridClip");
                let (y, room) = (clip.current().pos[1], clip.clip.unwrap());
                assert!(
                    top >= y + room[1] + 6.0 && bottom <= y + room[3] - 6.0,
                    "{id}, {tile}, {language}: {top} to {bottom} in {:?}",
                    [y + room[1], y + room[3]]
                );
                h.key("ArrowRight", "ArrowRight");
            }
            choosers += 1;
        }
    }
    assert!(ddi_l10n::set_language("en"));
    assert!(choosers > 40, "{choosers}");
}

/// Round PX-M: an open Reduced motion chooser says what the system says
/// as the shell tells it a change (the rows sent again): its first tile's
/// words and its sentence follow, with nothing reopened.
#[test]
fn an_open_reduced_motion_chooser_follows_the_system() {
    use super::chooser::{Area, ChooserDialog, Host};
    use super::options_choosers::Entry;
    use super::options_model::SystemMotion;
    storage::install(Rc::new(MemoryStore::default()));
    assert!(ddi_l10n::set_language("en"));
    let world = World {
        system_motion: SystemMotion::Known(false),
        ..World::default()
    };
    let settings = Settings {
        level: Level::Advanced,
        ..Settings::default()
    };
    let model = Rc::new(RefCell::new(OptionsModel::new(settings, world)));
    let fold: FoldFn = Rc::new(|s: &str| s.to_string());
    let env = Env::new(Rc::new(Plain), fold);
    let Some(Entry::Tiles(spec)) = super::options_choosers::entry(&model.borrow(), "reduced_motion") else {
        panic!("its chooser");
    };
    let m = model.clone();
    let host = Host {
        pick: Rc::new(|_, _, _| {}),
        respec: Rc::new(move || match super::options_choosers::entry(&m.borrow(), "reduced_motion") {
            Some(Entry::Tiles(spec)) => Some(spec),
            _ => None,
        }),
        sound: None,
        clock: None,
    };
    let area = Area {
        screen: [1280.0, 720.0],
        zoom: 1.0,
        panel: [32.0, 80.0, 1216.0, 592.0],
        upright: false,
    };
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ChooserDialog::new(env.clone(), spec, area, host));
    h.run(0.2);
    let first = || env.state.borrow().chooser.as_ref().map(|c| c.tiles[0].clone());
    let said = |h: &Harness, text: &str| h.texts().join(" ").contains(text);
    assert_eq!(first().as_deref(), Some("As the system (now Off)"));
    let tell = |h: &mut Harness, now: SystemMotion| {
        model.borrow_mut().world.system_motion = now;
        h.ui.broadcast(crate::message::Message::new(super::options::OPTIONS_CHANGED));
        h.run(0.2);
    };
    tell(&mut h, SystemMotion::Known(true));
    assert_eq!(first().as_deref(), Some("As the system (now On)"));
    tell(&mut h, SystemMotion::Unknown);
    assert_eq!(
        first(),
        Some(String::from(ddi_l10n::msg::options::reduced_motion_system_unknown()))
    );
    assert!(said(&h, &String::from(ddi_l10n::msg::options::explain_motion_unknown())));
    // The same words again: nothing made again.
    tell(&mut h, SystemMotion::Unknown);
    assert_eq!(
        first(),
        Some(String::from(ddi_l10n::msg::options::reduced_motion_system_unknown()))
    );
}

/// The outputs a system lists, by their ids: `b` the speakers, `c` a
/// display, any other a pair of headphones.
fn outputs_of(ids: &[&str]) -> Option<crate::state::settings::SoundOutputs> {
    let output = |&id: &&str| crate::state::settings::SoundOutput {
        id: id.into(),
        name: match id {
            "b" => "Speakers",
            "c" => "Display",
            _ => "Headphones",
        }
        .into(),
    };
    Some(crate::state::settings::SoundOutputs {
        default: Some("Speakers".into()),
        list: ids.iter().map(output).collect(),
    })
}

/// The open Sound output chooser as its list changes under it: the focus
/// stays on the output it is on, told by its id (one of its name may take
/// its name's number), and at its place where that one went; what is
/// picked there is what it says.
#[test]
fn the_outputs_chooser_keeps_its_focus_on_its_output_as_the_list_changes() {
    use super::chooser::{Area, ChooserDialog, Host};
    use super::options::OPTIONS_CHANGED;
    use super::options_choosers::Entry;
    use super::options_model::SOUND_OUTPUT;
    use crate::message::Message;
    storage::install(Rc::new(MemoryStore::default()));
    assert!(ddi_l10n::set_language("en"));
    let world = World {
        platform: super::data::Platform::Desktop,
        outputs: outputs_of(&["b", "m", "n"]),
        ..World::default()
    };
    let settings = Settings {
        level: Level::Advanced,
        ..Settings::default()
    };
    let model = Rc::new(RefCell::new(OptionsModel::new(settings, world)));
    let fold: FoldFn = Rc::new(|s: &str| s.to_string());
    let env = Env::new(Rc::new(Plain), fold);
    let entry = |m: &Rc<RefCell<OptionsModel>>| {
        let entry = super::options_choosers::entry(&m.borrow(), SOUND_OUTPUT);
        match entry {
            Some(Entry::Tiles(spec)) => Some(spec),
            _ => None,
        }
    };
    let (m, p) = (model.clone(), model.clone());
    let host = Host {
        pick: Rc::new(move |id, value, _| {
            p.borrow_mut().change(id, value);
        }),
        respec: Rc::new(move || entry(&m)),
        sound: None,
        clock: None,
    };
    let area = Area {
        screen: [1280.0, 720.0],
        zoom: 1.0,
        panel: [32.0, 80.0, 1216.0, 592.0],
        upright: false,
    };
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    let spec = entry(&model).expect("its chooser");
    h.push(ChooserDialog::new(env.clone(), spec, area, host));
    h.run(0.2);
    let on = |h: &Harness| {
        let state = env.state.borrow();
        let c = state.chooser.as_ref().expect("open");
        assert_eq!(h.ui.focused(), Some(&*format!("Tile{}", c.focus)));
        (c.focus, c.tiles[c.focus].clone())
    };
    let tell = |h: &mut Harness, ids: &[&str]| {
        model.borrow_mut().world.outputs = outputs_of(ids);
        h.ui.broadcast(Message::new(OPTIONS_CHANGED));
        h.run(0.2);
    };
    let at = |i: usize, name: &str| (i, name.to_string());
    assert_eq!(on(&h), at(0, "System default"));
    h.key("ArrowRight", "ArrowRight");
    h.key("ArrowRight", "ArrowRight");
    assert_eq!(on(&h), at(2, "Headphones"));
    // One comes before it, and one of its name takes its name.
    tell(&mut h, &["c", "b", "m", "n"]);
    assert_eq!(on(&h), at(3, "Headphones"));
    tell(&mut h, &["a", "b", "m", "n"]);
    assert_eq!(on(&h), at(3, "Headphones (2)"));
    // Listed in another order, one before it gone.
    tell(&mut h, &["m", "b", "n"]);
    assert_eq!(on(&h), at(1, "Headphones"));
    // The same names, another output under one of them.
    tell(&mut h, &["k", "b", "m"]);
    assert_eq!(on(&h), at(3, "Headphones (2)"));
    // It goes: its place, the last there is.
    tell(&mut h, &["k", "b"]);
    assert_eq!(on(&h), at(2, "Speakers"));
    // The one it is on is the one Enter chooses.
    tell(&mut h, &["k", "c", "b"]);
    assert_eq!(on(&h), at(3, "Speakers"));
    h.key("Enter", "Enter");
    let chosen = model.borrow().settings.sound_output.clone();
    assert_eq!(chosen.map(|o| o.id).as_deref(), Some("b"));
}

/// Where the choices stay in place and one only says something else, or
/// two have one name, the focus stays where it is.
#[test]
fn a_choosers_focus_stays_at_its_place_where_its_choices_do() {
    use super::chooser::{Area, ChooserDialog, Host, Picture, Spec, Tile};
    use super::options::OPTIONS_CHANGED;
    use crate::message::Message;
    let fold: FoldFn = Rc::new(|s: &str| s.to_string());
    let env = Env::new(Rc::new(Plain), fold);
    let spec_of = |names: &[&str]| {
        let names = names.iter().map(|&n| ddi_l10n::UiText::data(n));
        let row = super::options_model::choice("row", "Row", names, 0, "");
        let tiles = (0..row.values().len())
            .map(|i| Tile::of(&row, i, String::new(), Picture::words()))
            .collect();
        Spec::of_row(&row, tiles, [120.0, 0.0], 0)
    };
    let next = Rc::new(RefCell::new(None));
    let n = next.clone();
    let host = Host {
        pick: Rc::new(|_, _, _| {}),
        respec: Rc::new(move || n.borrow().clone()),
        sound: None,
        clock: None,
    };
    let area = Area {
        screen: [1280.0, 720.0],
        zoom: 1.0,
        panel: [32.0, 80.0, 1216.0, 592.0],
        upright: false,
    };
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    let spec = spec_of(&["A", "B", "B"]);
    h.push(ChooserDialog::new(env.clone(), spec, area, host));
    h.run(0.2);
    h.key("ArrowRight", "ArrowRight");
    h.key("ArrowRight", "ArrowRight");
    assert_eq!(h.ui.focused(), Some("Tile2"));
    let mut tell = |names: &[&str]| {
        *next.borrow_mut() = Some(spec_of(names));
        h.ui.broadcast(Message::new(OPTIONS_CHANGED));
        h.run(0.2);
        h.ui.focused().map(str::to_string)
    };
    // Two of one name; every name another (a language).
    assert_eq!(tell(&["A2", "B", "B"]).as_deref(), Some("Tile2"));
    assert_eq!(tell(&["X", "Y", "Z"]).as_deref(), Some("Tile2"));
    assert_eq!(tell(&["X", "Y", "Z2"]).as_deref(), Some("Tile2"));
    assert_eq!(tell(&["X", "Y", "Z"]).as_deref(), Some("Tile2"));
    // One listed late, before it.
    assert_eq!(tell(&["W", "X", "Y", "Z"]).as_deref(), Some("Tile3"));
}

/// Each chooser's entry says which of its tiles move (round CH3): every
/// Note colors tile, on one clock, each a showcase of the notes, the
/// lanes the tile's width; Arrows' focused tile alone; the phrases and
/// Behind the arrows stills; none under reduced motion.
#[test]
fn a_choosers_entry_says_which_tiles_are_live() {
    let live = |s: &super::chooser::Stills| s.stills.iter().filter(|s| s.live).count();
    let colors = stills_of("skin.Colors", false);
    assert_eq!(live(&colors), colors.stills.len());
    assert!(colors.stills.len() >= 3);
    for s in &colors.stills {
        let p = s.subject.phrase().expect("a showcase");
        // The lanes fill the width; it scrolls round.
        assert!((p.lane * 4.0 - 1.0).abs() < 1e-4, "{}", p.lane);
        assert!(p.period.is_some());
        assert!(p.notes.iter().any(|n| n.end.is_some()));
        assert!(p.notes.iter().any(|n| n.mine));
    }
    let arrows = stills_of("noteskin", false);
    assert_eq!(live(&arrows), 1);
    assert!(arrows.stills[0].live, "the focused one, asked first");
    for id in ["at_once", "bg_brightness"] {
        assert_eq!(live(&stills_of(id, false)), 0, "{id}");
    }
    for id in ["skin.Colors", "noteskin"] {
        assert_eq!(live(&stills_of(id, true)), 0, "{id} under reduced motion");
    }
}

/// A chooser closed while Options makes the choosers' renderers ahead in
/// the same frame (Options idle a second since the Enter that opened it):
/// the shell's inbox keeps the chooser's give-up beside the warm, so its
/// tiles never outlive it (review 2, finding 1).
#[test]
fn a_chooser_closed_as_options_warms_still_gives_its_tiles_up() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    r.row("noteskin");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    assert!(chooser(&r).is_some());
    // Looked at for more than a second, then Back.
    r.h.run(1.5);
    let from = r.h.requests.len();
    r.h.key("Escape", "Escape");
    r.h.run(0.5);
    let after = &r.h.requests[from..];
    // Options did warm in the frames after the close.
    assert!(
        after
            .iter()
            .any(|q| matches!(q, UiRequest::Stills(s) if s.warms())),
        "Options warms once uncovered"
    );
    let (want, warm) = inbox_of(after);
    assert!(warm);
    let want = want.expect("the chooser's give-up kept");
    assert!(want.stills.is_empty(), "given up: {} stills", want.stills.len());
    // The cards asked for their own again (none of the chooser's).
    let cards = after.iter().rev().find_map(|q| match q {
        UiRequest::Stills(s) if is_cards(s) => Some(s.clone()),
        _ => None,
    });
    assert!(cards.is_some_and(|c| c.stills.iter().all(|s| !s.source.starts_with("chooser-still/"))));
}

/// A screen under Options that brings itself back on demand, as a room's
/// song select does for its due stage's Go (`Cx::surface`).
struct Surfacer {
    go: Rc<std::cell::Cell<bool>>,
}

impl crate::screen::Screen for Surfacer {
    fn build(&mut self, _cx: &mut Cx) -> ddi_actor::Actor {
        super::frame("Surfacer", Vec::new())
    }

    fn update(&mut self, _dt: f32, _root: &mut ddi_actor::Actor, cx: &mut Cx) {
        if self.go.take() {
            cx.surface();
        }
    }
}

/// A chooser closed by anything but its own Back gives its tiles up and
/// uncovers Options all the same: through `Cx::surface` (a room's due
/// stage's Go) and with the page gone (review 2, finding 2).
#[test]
fn a_chooser_closed_from_outside_gives_its_tiles_up_and_uncovers_options() {
    let go = Rc::new(std::cell::Cell::new(false));
    let mut r = rig_full([1280.0, 720.0], DESIGN, Level::Advanced, Some(Surfacer { go: go.clone() }));
    r.section("Look");
    r.row("skin.Colors");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(chooser(&r).is_some());
    let asked = stills_asked(&r).expect("stills");
    assert!(!asked.stills.is_empty());
    assert!(asked.owner.upgrade().is_some(), "owned while it is open");
    // The screen under Options surfaces: Options and its chooser leave.
    go.set(true);
    r.h.run(1.0);
    assert!(
        !r.h.ui.layers().iter().any(|l| l.name == super::chooser::NAME),
        "the chooser's layer gone"
    );
    assert!(asked.owner.upgrade().is_none(), "its tiles given up");
    assert!(chooser(&r).is_none(), "Options uncovered");
}

/// A volume's dial or a sounding chooser closed from outside (a room's due
/// stage's Go surfacing the room, review 3, settings-sound-motion F1 and
/// F2): its sound stopped and the game's volume put back to the one
/// stored, as its own Back does.
#[test]
fn a_sounding_dial_or_chooser_closed_from_outside_stops_and_puts_the_volume_back() {
    for (row, dial_open) in [("volume", true), ("announcer_volume", true), ("assist_clap", false)] {
        let go = Rc::new(std::cell::Cell::new(false));
        let mut r = rig_full([1280.0, 720.0], DESIGN, Level::Advanced, Some(Surfacer { go: go.clone() }));
        r.section("Sound");
        r.row(row);
        let stored_volume = stored().volume;
        r.h.key("Enter", "Enter");
        r.h.run(0.2);
        if dial_open {
            assert!(dial(&r).is_some(), "{row}'s dial");
            r.h.key("ArrowLeft", "ArrowLeft");
            r.h.key("ArrowLeft", "ArrowLeft");
        } else {
            assert!(chooser(&r).is_some(), "{row}'s chooser");
            r.h.key("ArrowRight", "ArrowRight");
        }
        assert!(
            r.fake.log.borrow().iter().any(|l| l.starts_with("preview ") && !l.starts_with("preview stop")),
            "{row}: {:?}",
            r.fake.log.borrow()
        );
        r.fake.log.borrow_mut().clear();
        go.set(true);
        r.h.run(1.0);
        assert!(dial(&r).is_none() && chooser(&r).is_none(), "{row}: closed");
        let log = r.fake.log.borrow().clone();
        assert!(log.iter().any(|l| l.starts_with("preview stop")), "{row}: {log:?}");
        if dial_open {
            assert_eq!(
                log.iter().rev().find(|l| l.starts_with("volume")),
                Some(&format!("volume {stored_volume:.3}")),
                "{row}: {log:?}"
            );
        }
        assert_eq!(stored().volume, stored_volume, "{row}: nothing stored");
    }
}

/// The page that held a chooser going (the web's navigation away): its
/// tiles given up with it.
#[test]
fn a_chooser_gone_with_its_page_gives_its_tiles_up() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    r.row("skin.Colors");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    let asked = stills_asked(&r).expect("stills");
    assert!(asked.owner.upgrade().is_some());
    drop(r);
    assert!(asked.owner.upgrade().is_none());
}

/// Under a pump layout (the style, or the preview's layout by P) with a
/// pump skin chosen, Arrows' and Note colors' tiles still draw the skin
/// each tile is about, on a layout of the row's own (review 2, finding 4).
#[test]
fn arrows_tiles_draw_their_own_skin_under_a_pump_layout() {
    use super::chooser::Picture;
    storage::install(Rc::new(MemoryStore::default()));
    for (style, preview) in [("pump-single", None), ("dance-single", Some("pump-double"))] {
        let settings = Settings {
            style: style.into(),
            pump_noteskin: Some("bundled:pump/Delta".into()),
            ..Settings::default()
        };
        let world = World {
            noteskins: vec![
                ("bundled:dance/Delta".into(), "Delta".into()),
                ("bundled:dance/Dake".into(), "Dake".into()),
            ],
            ..World::default()
        };
        let mut model = OptionsModel::new(settings, world);
        model.preview_layout = preview.map(String::from);
        for id in ["noteskin", "skin.Colors"] {
            let spec = super::options_choosers::spec(&model, id).expect("its chooser");
            for t in &spec.tiles {
                let Picture::Still(still) = &t.picture else {
                    panic!("{id}: a still");
                };
                let s = &still.settings;
                assert_eq!(
                    s.noteskin_for(&s.style),
                    s.noteskin.as_deref(),
                    "{style} {preview:?} {id} {}: drawn in {}",
                    t.label,
                    s.style
                );
            }
        }
    }
}

/// After a pick in a chooser that stays open, the focus is on the choice
/// picked, by its value: Behind the arrows' brightness strip loses the
/// value it showed only because it was chosen (30 %), every tile after it
/// moving one place (review 2, finding 5).
#[test]
fn the_focus_stays_on_the_choice_picked_when_a_strip_changes() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.model.borrow_mut().settings.bg_brightness = 0.3;
    r.section("Look");
    r.row("bg_brightness");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    let c = chooser(&r).expect("the chooser");
    let thirty = c.tiles.iter().position(|t| t.contains("30")).expect("30 % shown");
    let forty = c.tiles.iter().position(|t| t.contains("40")).expect("40 %");
    assert_eq!(forty, thirty + 1);
    let picked = c.tiles[forty].clone();
    r.h.tap(PointerKind::Mouse, &format!("Tile{forty}"));
    r.h.run(0.3);
    let c = chooser(&r).expect("still open");
    assert!(!c.tiles.iter().take(5).any(|t| t.contains("30")), "{:?}", c.tiles);
    assert_eq!(c.tiles[c.focus], picked, "{:?}", c.tiles);
    // A pick in the darkening's strip, whose tiles come after: on it too.
    let last = c.tiles.len() - 1;
    let picked = c.tiles[last].clone();
    r.h.tap(PointerKind::Mouse, &format!("Tile{last}"));
    r.h.run(0.3);
    let c = chooser(&r).expect("still open");
    assert_eq!((c.focus, &c.tiles[c.focus]), (last, &picked), "{:?}", c.tiles);
}

/// Every source a chooser's request names drawn by a pretend shell: its
/// stills, and with `live` its live frames, in its `drawn` set.
fn draw_all(asked: &super::chooser::Stills, live: bool) {
    let mut d = asked.drawn.borrow_mut();
    for s in &asked.stills {
        d.insert(s.source.clone());
        if live && s.live {
            d.insert(super::chooser::live_source(&s.source));
        }
    }
}

/// A lost device: the open chooser asks for its stills again and fills
/// again, on desktop's `DeviceRecovered` and the web's `DeviceChanged`
/// (review 2, finding 6).
#[test]
fn a_chooser_asks_again_after_a_lost_device() {
    for message in ["DeviceRecovered", "DeviceChanged"] {
        let mut r = rig([1280.0, 720.0], DESIGN);
        r.section("Look");
        r.row("skin.Colors");
        r.h.key("Enter", "Enter");
        r.h.run(0.3);
        let first = stills_asked(&r).expect("stills");
        draw_all(&first, true);
        r.h.run(0.2);
        let c = chooser(&r).unwrap();
        assert_eq!((c.drawn, c.live), (c.tiles.len(), c.tiles.len()));
        r.h.ui.broadcast(crate::Message::new(message));
        r.h.run(0.2);
        let c = chooser(&r).unwrap();
        assert_eq!((c.drawn, c.live), (0, 0), "{message}: the old pictures gone");
        let again = stills_asked(&r).expect("asked again");
        assert!(!Rc::ptr_eq(&again.drawn, &first.drawn), "{message}: a new request");
        assert_eq!(again.stills.len(), first.stills.len());
        draw_all(&again, false);
        r.h.run(0.2);
        assert_eq!(chooser(&r).unwrap().drawn, again.stills.len(), "{message}");
    }
}

/// A phone turned while a chooser is open: laid out again for the new
/// shape (review 2, finding 7).
#[test]
fn a_chooser_follows_a_phone_turned_upright() {
    let mut r = rig([844.0, 390.0], super::COMPACT);
    r.model.borrow_mut().world.noteskins = (0..8)
        .map(|i| (format!("bundled:S{i}"), format!("Skin {i}")))
        .collect();
    r.section("Look");
    r.row("noteskin");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    let at = |r: &Rig, n: &str| r.h.ui.bounds(n).expect(n);
    let (a, c) = (at(&r, "Tile0"), at(&r, "Tile2"));
    assert!((a[1] - c[1]).abs() < 4.0, "sideways: one row {a:?} {c:?}");
    let sideways = at(&r, "Panel");
    let first = stills_asked(&r).expect("stills");
    r.h.send(UiEvent::Resize {
        size: [390.0, 844.0],
        ratio: 3.0,
    });
    r.h.run(0.3);
    let panel = at(&r, "Panel");
    let (a, c) = (at(&r, "Tile0"), at(&r, "Tile2"));
    assert!(c[1] > a[3] - 4.0, "upright: two columns {a:?} {c:?}");
    assert!(panel[3] - panel[1] > sideways[3] - sideways[1], "{panel:?} {sideways:?}");
    let again = stills_asked(&r).expect("stills");
    assert_ne!(again.stills[0].size, first.stills[0].size, "the stills at the new size");
}

/// A chooser with nothing moving (Judgment words) lets an idle shell
/// rest: opened before Options made its renderers ahead, no frame keeps
/// coming (review 2, finding 8).
#[test]
fn an_idle_chooser_lets_the_shell_rest() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    r.row("ddi.words");
    r.h.key("Enter", "Enter");
    r.h.run(0.5);
    assert!(chooser(&r).is_some());
    let frames = r.h.run_on_demand(3.0);
    assert!(frames < 20, "{frames} frames in three idle seconds");
}

/// Reduced motion turned on while a chooser is open: its live tiles go
/// still at once, asked again without them (review 2, finding 9).
#[test]
fn reduced_motion_turned_on_stills_an_open_chooser() {
    use crate::state::settings::ReducedMotion;
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    r.row("skin.Colors");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    let first = stills_asked(&r).expect("stills");
    draw_all(&first, true);
    r.h.run(0.2);
    assert!(chooser(&r).unwrap().live > 0);
    r.env.follow_motion(ReducedMotion::On, false);
    r.h.run(0.2);
    assert_eq!(chooser(&r).unwrap().live, 0);
    let again = stills_asked(&r).expect("stills");
    assert!(again.stills.iter().all(|s| !s.live));
}

/// How many times Options makes every row (`OptionsModel::sections`) for
/// one change of a row, one step of a slider's drag, and one pick in each
/// of the Behind the arrows and Touch controls choosers, the rows shown
/// and the choosers open the same.
#[test]
fn options_makes_its_rows_once_a_change() {
    use super::options_model::SECTIONS_BUILT;

    fn counted(r: &mut Rig, act: impl FnOnce(&mut Rig)) -> usize {
        SECTIONS_BUILT.set(0);
        act(r);
        SECTIONS_BUILT.get()
    }
    let mut r = rig([1280.0, 720.0], DESIGN);
    // One change of a row (Speed, the first), after the first, which
    // brings the UI's controller hints into the world.
    r.step(1);
    assert_eq!(stored().speed, 2.75);
    let change = counted(&mut r, |r| {
        r.step(-1);
    });
    assert_eq!(stored().speed, 2.5);
    // One step of the volume's drag.
    r.section("Sound");
    r.row("volume");
    r.h.run(0.3);
    let track = (0..12)
        .find_map(|i| r.h.ui.bounds(&format!("Option{i}.Track")))
        .expect("the slider's track");
    let y = (track[1] + track[3]) / 2.0;
    let mid = (track[0] + track[2]) / 2.0;
    // As `r.h.drag` moves (from the track's left end: its right end is
    // under the value), its fourth step of six counted.
    let (from, to) = ([track[0] + 2.0, y], [mid, y + 40.0]);
    let step = |r: &mut Rig, i: usize| {
        let t = i as f32 / 6.0;
        r.h.frame(0.05);
        let at = [from[0] + (to[0] - from[0]) * t, from[1] + (to[1] - from[1]) * t];
        r.h.pointer(1, PointerKind::Touch, PointerPhase::Move, at);
    };
    r.h.pointer(1, PointerKind::Touch, PointerPhase::Down, from);
    for i in 1..=3 {
        step(&mut r, i);
    }
    let before = stored().volume;
    let drag = counted(&mut r, |r| step(r, 4));
    assert_ne!(stored().volume, before);
    for i in 5..=6 {
        step(&mut r, i);
    }
    r.h.pointer(1, PointerKind::Touch, PointerPhase::Up, to);
    r.h.run(0.1);
    // A pick in Behind the arrows: Off.
    r.section("Look");
    r.row("bg_brightness");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let off = chooser(&r).unwrap().tiles.iter().position(|t| t == "Off").unwrap();
    let behind = counted(&mut r, |r| {
        r.h.tap(PointerKind::Mouse, &format!("Tile{off}"));
        r.h.run(0.2);
    });
    assert_eq!(stored().bg_brightness, 0.0);
    assert!(chooser(&r).is_some());
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    // A pick in Touch controls: its second style.
    r.section("Controls");
    r.row("touch_controls");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    assert_eq!(chooser(&r).unwrap().rows[0], "touch_controls");
    let style = stored().touch_controls;
    let touch = counted(&mut r, |r| {
        r.h.tap(PointerKind::Mouse, "Tile1");
        r.h.run(0.3);
    });
    assert_ne!(stored().touch_controls, style);
    // Before 2026-11-30's cleanup: 3, 3, 15 and 21 (the defaults made
    // twice each time, the rows a pick showed made and thrown away, a
    // chooser's rows made one by one).
    assert_eq!([change, drag, behind, touch], [1, 1, 2, 2]);
}

/// A chooser tells the debug state what it is when that changes (a still
/// drawn, a live tile in, the focus), not at every frame between: the
/// state read the same.
#[test]
fn a_chooser_tells_its_state_when_it_changes() {
    use super::chooser::PUBLISHED;
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.model.borrow_mut().world.noteskins = (0..3)
        .map(|i| (format!("bundled:S{i}"), format!("Skin {i}")))
        .collect();
    r.section("Look");
    r.row("noteskin");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let asked = stills_asked(&r).expect("stills");
    // Its pictures in, live tile and all.
    PUBLISHED.set(0);
    draw_all(&asked, true);
    // The stills in at a frame, the live tile at the next.
    r.h.frame(1.0 / 60.0);
    r.h.frame(1.0 / 60.0);
    let drawn = PUBLISHED.get();
    let state = chooser(&r).expect("the chooser");
    assert_eq!(state.drawn, state.tiles.len());
    assert_eq!(state.live, 1);
    // A second of frames with nothing new.
    PUBLISHED.set(0);
    for _ in 0..60 {
        r.h.frame(1.0 / 60.0);
    }
    let idle = PUBLISHED.get();
    assert_eq!(chooser(&r).as_ref(), Some(&state));
    // The focus moved: told.
    PUBLISHED.set(0);
    r.h.key("ArrowRight", "ArrowRight");
    let moved = PUBLISHED.get();
    assert_eq!(chooser(&r).unwrap().focus, state.focus + 1);
    // Before 2026-11-30's cleanup: 2, 60 and 1 (told at every frame).
    assert_eq!([drawn, idle, moved], [2, 0, 1]);
}

/// Pump arrows (round CH5): the Pump single row opens a chooser of the
/// pump skins as Arrows' of the dance ones, each tile on a pump layout
/// drawing the skin it names ("As above" the dance skin), an imported one
/// marked so, the focused one live.
#[test]
fn pump_arrows_open_a_chooser_of_the_pump_skins_on_a_pump_layout() {
    use super::chooser::{Liveness, Picture};
    storage::install(Rc::new(MemoryStore::default()));
    let world = World {
        noteskins: vec![
            ("bundled:dance/Delta".into(), "Delta".into()),
            ("pump/cmd".into(), "cmd".into()),
        ],
        ..World::default()
    };
    let model = OptionsModel::new(
        Settings {
            noteskin: Some("bundled:dance/Delta".into()),
            level: Level::Advanced,
            ..Settings::default()
        },
        world,
    );
    assert!(model.data().choosers.iter().any(|c| c == "pump_noteskin"));
    let spec = super::options_choosers::spec(&model, "pump_noteskin").expect("its chooser");
    assert_eq!(spec.live, Liveness::Focused);
    let labels: Vec<&str> = spec.tiles.iter().map(|t| t.label.as_str()).collect();
    assert_eq!(labels, ["As above", "cmd"]);
    // Round PN: "As above" names the Arrows skin and that it is turned;
    // a pump skin says it has its own art, and where it came from.
    assert_eq!(spec.tiles[0].note, "Pump charts use Delta, turned for each panel");
    assert_eq!(spec.tiles[1].note, "Its own art for each panel, imported");
    let drawn: Vec<String> = spec
        .tiles
        .iter()
        .map(|t| {
            let Picture::Still(still) = &t.picture else {
                panic!("a still");
            };
            // "As above" (round PN, its follow-up): the Arrows skin's own
            // four-panel field playing the phrase the five-panel field
            // beside plays, a lane as wide as one of that field's and
            // every note at the same height.
            let still = match &still.beside {
                Some(pump) => {
                    let s = &still.settings;
                    assert_eq!((s.style.as_str(), s.play_skin(&s.style)), ("dance-single", "bundled:dance/Delta".to_string()));
                    let four = still.subject.phrase().expect("a phrase");
                    let five = pump.subject.phrase().expect("a phrase");
                    let notes = |p: &ddi_engine::demo::Phrase| -> Vec<(i64, u8, bool)> {
                        p.notes.iter().map(|n| (n.tick, n.lane, n.mine)).collect()
                    };
                    assert!(!four.notes.is_empty(), "a whole field, not its receptors alone");
                    assert_eq!(notes(four), notes(five));
                    assert!(four.notes.iter().all(|n| n.lane < 4));
                    let w = super::options_choosers::ARROWS_PICTURE[0];
                    let gap = w * super::chooser::PAIR_GAP;
                    let arrow_four = still.share * w * four.lane;
                    let arrow_five = (w - gap - still.share * w) * five.lane;
                    assert!((arrow_four - arrow_five).abs() < 0.5, "{arrow_four} {arrow_five}");
                    assert_eq!(four.receptors, five.receptors);
                    for n in &five.notes {
                        let y = |p: &ddi_engine::demo::Phrase, arrow: f32| p.arrows(n.tick) * arrow;
                        assert!((y(four, arrow_four) - y(five, arrow_five)).abs() < 0.5, "{n:?}");
                    }
                    // Asked at no size and sized after, as its card asks
                    // (round PN's follow-up): the parts at its share still.
                    let mut asked = (**still).clone().request("t".into(), [0, 0], false);
                    asked.size = [220, 330];
                    let [left, right] = asked.parts();
                    assert_eq!([left[0], right[0]], [86, 108], "{:?}", asked.parts());
                    pump
                }
                None => still,
            };
            let s = &still.settings;
            assert!(s.style.starts_with("pump"), "{}", s.style);
            let lane = still.subject.phrase().map(|p| (p.lane * 5.0).round());
            assert_eq!(lane, Some(1.0));
            s.play_skin(&s.style)
        })
        .collect();
    assert_eq!(drawn, ["bundled:dance/Delta", "pump/cmd"]);
    assert!(matches!(&spec.tiles[0].picture, Picture::Still(s) if s.beside.is_some()));
}

/// Cursor (round CH5): a tile a style, drawn by the 2D pass (no still),
/// the focused one moving (charging), none under reduced motion.
#[test]
fn the_cursor_chooser_is_drawn_and_its_focused_tile_charges() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    r.row("cursor_style");
    let from = r.h.requests.len();
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    let c = chooser(&r).expect("its chooser");
    assert_eq!(c.rows, ["cursor_style"]);
    assert_eq!(c.tiles.len(), 3);
    assert_eq!((c.stills, c.drawn, c.live), (0, 3, 1));
    assert!(
        inbox_of(&r.h.requests[from..]).0.is_none(),
        "nothing for the shell to draw"
    );
    // The system's tile says what it is.
    assert!(r.h.texts().join(" ").contains("system's pointer"), "{:?}", r.h.texts());
    // The focus moved: the live tile with it.
    r.h.key("ArrowRight", "ArrowRight");
    r.h.run(0.1);
    let c = chooser(&r).unwrap();
    assert_eq!((c.focus, c.live), (1, 1));
    // Reduced motion: still.
    r.env.follow_motion(crate::state::settings::ReducedMotion::On, false);
    r.h.run(0.1);
    assert_eq!(chooser(&r).unwrap().live, 0);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
}

/// Cursor (round PX-J): with the mouse in a tile the pointer is that
/// tile's cursor at the player's size; off the tiles, the player's own;
/// nothing stored until a pick; and once the chooser goes, however it
/// goes (its Back, a pick, the screen under Settings surfacing), the
/// pointer is the player's again, the mouse left where it was.
#[test]
fn the_cursor_chooser_previews_each_tile_under_the_pointer_until_it_goes() {
    use crate::state::settings::CursorStyle;
    for way in ["back", "pick", "surface"] {
        let go = Rc::new(std::cell::Cell::new(false));
        let mut r = rig_full([1280.0, 720.0], DESIGN, Level::Advanced, Some(Surfacer { go: go.clone() }));
        let own = (CursorStyle::PointerTip, 40.0);
        r.env.cursor.set(own);
        r.section("General");
        r.row("cursor_style");
        r.h.key("Enter", "Enter");
        r.h.run(0.3);
        assert!(chooser(&r).is_some(), "{way}");
        assert_eq!(r.h.ui.pointer_shown(), Some(own), "{way}: nothing hovered yet");
        // Each tile its own cursor, at the player's size.
        for (tile, style) in [
            (2, CursorStyle::System),
            (1, CursorStyle::InfinitoArrow),
            (0, CursorStyle::PointerTip),
            (2, CursorStyle::System),
        ] {
            r.h.hover(r.h.centre(&format!("Tile{tile}")));
            r.h.run(0.05);
            assert_eq!(r.h.ui.pointer_shown(), Some((style, 40.0)), "{way}: tile {tile}");
        }
        // Off the tiles (the chooser's title): the player's.
        let title = r.h.ui.bounds("Title").expect("the chooser's title");
        r.h.hover([title[0] + 2.0, (title[1] + title[3]) / 2.0]);
        r.h.run(0.05);
        assert_eq!(r.h.ui.pointer_shown(), Some(own), "{way}: off the tiles");
        // Nothing stored by looking.
        r.h.hover(r.h.centre("Tile1"));
        r.h.run(0.05);
        assert_eq!(Settings::load().cursor_style, CursorStyle::PointerTip, "{way}");
        let at = r.h.centre("Tile1");
        match way {
            "back" => {
                r.h.key("Escape", "Escape");
            }
            // A click on the tile picks it.
            "pick" => {
                r.h.tap(PointerKind::Mouse, "Tile1");
            }
            _ => go.set(true),
        }
        r.h.run(1.0);
        assert!(
            !r.h.ui.layers().iter().any(|l| l.name == super::chooser::NAME),
            "{way}: the chooser's layer gone"
        );
        // The mouse still where the tile was: the screen under it now.
        r.h.hover(at);
        r.h.run(0.05);
        let stored = Settings::load().cursor_style;
        if way == "pick" {
            assert_eq!(stored, CursorStyle::InfinitoArrow, "picked");
            // The shells follow the setting (`Env::follow_cursor`).
            r.env.follow_cursor(&Settings::load());
        } else {
            assert_eq!(stored, CursorStyle::PointerTip, "{way}: nothing kept");
        }
        let player = r.env.cursor.get();
        assert!(
            r.h.ui.pointer_shown().is_none_or(|p| p == player),
            "{way}: the player's again, {:?}",
            r.h.ui.pointer_shown()
        );
        // And on the next frames, wherever the mouse goes.
        for at in [[640.0, 360.0], [100.0, 100.0], [1200.0, 650.0]] {
            r.h.hover(at);
            r.h.run(0.05);
            assert!(r.h.ui.pointer_shown().is_none_or(|p| p == player), "{way}: at {at:?}");
        }
    }
}

/// Cursor (round PX-L): each tile's picture a button of the theme with
/// the pointer drawn twice, its plain form on the ground and its
/// pressable one on the button. With the mouse in a tile the drawn
/// pointers hide and the pointer itself is the tile's: on the button its
/// pressable form, beside it its plain one; nothing stored by looking; a
/// press on the button picks the tile as a press beside it does; and once
/// the chooser goes, however it goes, the next screen has the player's
/// pointer, its forms its own again.
#[test]
fn the_cursor_choosers_button_shows_the_pressable_form_under_the_pointer() {
    use crate::state::settings::CursorStyle;
    use super::chooser::{DRAWN_POINTER, POINTER_BUTTON};
    use super::options_choosers::SYSTEM_WORDS;
    let shown = |r: &Rig, tile: usize, part: &str| -> bool {
        let t = r.h.actor(&format!("Tile{tile}"));
        let path = crate::hit::find(t, part).unwrap_or_else(|| panic!("{part} in Tile{tile}"));
        crate::hit::actor_at(t, &path).unwrap().visible
    };
    for way in ["back", "pick", "surface"] {
        let go = Rc::new(std::cell::Cell::new(false));
        let mut r = rig_full([1280.0, 720.0], DESIGN, Level::Advanced, Some(Surfacer { go: go.clone() }));
        let own = (CursorStyle::PointerTip, 40.0);
        r.env.cursor.set(own);
        r.section("General");
        r.row("cursor_style");
        r.h.key("Enter", "Enter");
        r.h.run(0.3);
        assert!(chooser(&r).is_some(), "{way}");
        // Every tile a button; the theme's two drawn, plain and pressable,
        // while the mouse is elsewhere (the system's tile its words).
        let plain = |tile: usize| if tile == 2 { SYSTEM_WORDS.to_string() } else { format!("{DRAWN_POINTER}0") };
        for tile in 0..3 {
            assert!(r.h.ui.bounds_of(&format!("Tile{tile}"), POINTER_BUTTON).is_some(), "{way}: {tile}");
            assert!(shown(&r, tile, &plain(tile)), "{way}: {tile}");
        }
        assert!(shown(&r, 0, &format!("{DRAWN_POINTER}1")), "{way}");
        for (tile, style) in [(0, CursorStyle::PointerTip), (1, CursorStyle::InfinitoArrow), (2, CursorStyle::System)] {
            let name = format!("Tile{tile}");
            let b = r.h.ui.bounds_of(&name, POINTER_BUTTON).unwrap();
            let t = r.h.ui.bounds(&name).unwrap();
            // In the tile, off the button (its top left corner's ground):
            // the tile's pointer in its plain form, its drawn ones hidden
            // (the system's words kept).
            r.h.hover([t[0] + 12.0, t[1] + 12.0]);
            r.h.run(0.05);
            assert_eq!(r.h.ui.pointer_shown(), Some((style, 40.0)), "{way}: {tile}");
            assert!(!r.h.ui.pointer_pressable(), "{way}: {tile} beside its button");
            assert_eq!(shown(&r, tile, &plain(tile)), tile == 2, "{way}: {tile} drawn hidden, words kept");
            // On the button: its pressable form.
            r.h.hover([(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]);
            r.h.run(0.05);
            assert_eq!(r.h.ui.pointer_shown(), Some((style, 40.0)), "{way}: {tile} button");
            assert!(r.h.ui.pointer_pressable(), "{way}: {tile} on its button");
            // Back beside it: plain again.
            r.h.hover([t[0] + 12.0, t[1] + 12.0]);
            r.h.run(0.05);
            assert!(!r.h.ui.pointer_pressable(), "{way}: {tile} beside it again");
        }
        // Off the tiles: the player's; the drawn pointers back.
        let title = r.h.ui.bounds("Title").expect("the chooser's title");
        r.h.hover([title[0] + 2.0, (title[1] + title[3]) / 2.0]);
        r.h.run(0.05);
        assert_eq!(r.h.ui.pointer_shown(), Some(own), "{way}: off the tiles");
        assert!(shown(&r, 1, &format!("{DRAWN_POINTER}0")), "{way}: drawn again");
        assert_eq!(Settings::load().cursor_style, CursorStyle::PointerTip, "{way}: nothing kept");
        let b = r.h.ui.bounds_of("Tile1", POINTER_BUTTON).unwrap();
        let at = [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0];
        r.h.hover(at);
        r.h.run(0.05);
        match way {
            "back" => {
                r.h.key("Escape", "Escape");
            }
            // A click on the button picks its tile.
            "pick" => {
                r.h.tap_at(PointerKind::Mouse, at);
            }
            _ => go.set(true),
        }
        r.h.run(1.0);
        assert!(
            !r.h.ui.layers().iter().any(|l| l.name == super::chooser::NAME),
            "{way}: the chooser's layer gone"
        );
        let stored = Settings::load().cursor_style;
        if way == "pick" {
            assert_eq!(stored, CursorStyle::InfinitoArrow, "picked by its button");
            r.env.follow_cursor(&Settings::load());
        } else {
            assert_eq!(stored, CursorStyle::PointerTip, "{way}: nothing kept");
        }
        // The mouse where the button was, and elsewhere: the screen under
        // it, the player's pointer, its form the screen's own.
        let player = r.env.cursor.get();
        for at in [at, [640.0, 360.0], [100.0, 100.0], [1200.0, 650.0]] {
            r.h.hover(at);
            r.h.run(0.05);
            assert!(r.h.ui.pointer_shown().is_none_or(|p| p == player), "{way}: at {at:?}");
        }
        r.h.hover([2.0, 400.0]);
        r.h.run(0.05);
        assert!(!r.h.ui.pointer_pressable(), "{way}: plain on the ground");
    }
}

/// Cursor size's dial (round PX-J): with the mouse over its picture the
/// pointer is at the size shown; off it, and once the dial goes, the
/// player's.
#[test]
fn cursor_sizes_dial_shows_the_pointer_at_its_size_over_its_picture() {
    use crate::state::settings::CursorStyle;
    let mut r = rig([1280.0, 720.0], DESIGN);
    let own = (CursorStyle::PointerTip, 28.0);
    r.env.cursor.set(own);
    r.section("General");
    r.row("cursor_size");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    let d = dial(&r).expect("its dial");
    assert_eq!(d.row, "cursor_size");
    let picture = r.h.centre("DialPicture");
    r.h.hover(picture);
    r.h.run(0.05);
    assert_eq!(r.h.ui.pointer_shown(), Some(own), "at the size it opened with");
    // Larger by a step: the pointer follows the size shown.
    r.h.key("ArrowRight", "ArrowRight");
    r.h.run(0.1);
    r.h.hover([picture[0] + 1.0, picture[1]]);
    r.h.run(0.05);
    assert_eq!(r.h.ui.pointer_shown(), Some((own.0, 32.0)));
    // Off the picture: the player's.
    r.h.hover([20.0, 20.0]);
    r.h.run(0.05);
    assert_eq!(r.h.ui.pointer_shown(), Some(own));
    r.h.hover(picture);
    r.h.run(0.05);
    assert_eq!(r.h.ui.pointer_shown(), Some((own.0, 32.0)));
    // Back: nothing kept, the player's size.
    r.h.key("Escape", "Escape");
    r.h.run(0.5);
    assert!(dial(&r).is_none());
    r.h.hover([picture[0] - 1.0, picture[1]]);
    r.h.run(0.05);
    assert_eq!(r.h.ui.pointer_shown(), Some(own));
    assert_eq!(Settings::load().cursor_size, 28.0);
}

/// Appearance and Lane cover (round CH5): the lanes alone, notes
/// travelling down them the whole height of the field, each tile the
/// row's choice; Appearance's focused tile live, Lane cover's four all
/// live; none under reduced motion.
#[test]
fn appearance_and_lane_cover_show_notes_travelling_down_the_lanes() {
    let live = |s: &super::chooser::Stills| s.stills.iter().filter(|s| s.live).count();
    let appearance = stills_of("appearance", false);
    assert_eq!(appearance.stills.len(), 5);
    assert_eq!(live(&appearance), 1);
    let mut seen: Vec<ddi_engine::Appearance> =
        appearance.stills.iter().map(|s| s.settings.appearance).collect();
    seen.sort_by_key(|a| format!("{a:?}"));
    seen.dedup();
    assert_eq!(seen.len(), 5, "each tile its choice");
    let cover = stills_of("lane_cover", false);
    assert_eq!(cover.stills.len(), 4);
    assert_eq!(live(&cover), 4);
    for s in appearance.stills.iter().chain(&cover.stills) {
        let p = s.subject.phrase().expect("a phrase");
        assert_eq!(s.settings.style, "dance-single");
        assert!(!s.settings.reverse);
        assert!(p.period.is_some(), "it moves round");
        // Notes from near the receptors to the bottom of the picture.
        let far = p.notes.iter().map(|n| p.arrows(n.tick)).fold(0.0f32, f32::max);
        let size = [200.0f32, 400.0];
        let bottom = (size[1] - size[1] * p.receptors) / (size[0] * p.lane);
        assert!(far >= bottom * 0.75, "{far} of {bottom}");
    }
    for id in ["appearance", "lane_cover"] {
        assert_eq!(live(&stills_of(id, true)), 0, "{id} under reduced motion");
    }
}

/// The note choosers' tiles are about the notes (round CH5): the player's
/// Appearance and Lane cover, which would hide them, are left out of
/// Arrows', Note colors' and the phrases' stills.
#[test]
fn the_note_choosers_draw_their_notes_without_hidden_or_a_cover() {
    use super::chooser::Picture;
    storage::install(Rc::new(MemoryStore::default()));
    let mut settings = Settings {
        appearance: ddi_engine::Appearance::Stealth,
        ..Settings::default()
    };
    settings.lane_cover.mode = ddi_engine::cover::CoverMode::HiddenSudden;
    let model = OptionsModel::new(settings, World::default());
    for id in ["noteskin", "skin.Colors", "at_once", "cut"] {
        let spec = super::options_choosers::spec(&model, id).expect("its chooser");
        for t in &spec.tiles {
            let Picture::Still(still) = &t.picture else {
                panic!("{id}: a still");
            };
            assert_eq!(still.settings.appearance, ddi_engine::Appearance::Visible, "{id}");
            assert!(!still.settings.lane_cover.is_on(), "{id}");
        }
    }
}

/// Generated background and its colors (round CH5; round SK): the dusk
/// sky first and the four looks, or the look chosen in each palette (the
/// field and lines where the sky, which keeps its own colors, is chosen),
/// each the generated background alone filling the tile (no field), the
/// focused one live; none under reduced motion.
#[test]
fn the_generated_backgrounds_choosers_show_each_look_and_palette() {
    use crate::state::settings::GeneratedBackground;
    let looks = stills_of("generated_background", false);
    assert_eq!(looks.stills.len(), 5, "the sky and the four looks");
    assert!(looks.stills.iter().all(|s| s.subject.is_generated()));
    let mut seen: Vec<GeneratedBackground> =
        looks.stills.iter().map(|s| s.settings.generated_background).collect();
    seen.sort_by_key(|g| format!("{g:?}"));
    seen.dedup();
    assert_eq!(seen.len(), 5);
    // The focused one (the chosen look, the sky by default) live, first.
    assert!(looks.stills[0].live);
    assert_eq!(looks.stills[0].settings.generated_background, GeneratedBackground::Sky);
    assert_eq!(looks.stills.iter().filter(|s| s.live).count(), 1);
    let palettes = stills_of("generated_palette", false);
    assert_eq!(palettes.stills.len(), 5);
    let mut seen: Vec<String> = palettes
        .stills
        .iter()
        .map(|s| format!("{:?}", s.settings.generated_palette))
        .collect();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), 5);
    assert!(palettes.stills.iter().all(|s| s.subject.is_generated()
        && s.settings.generated_background == GeneratedBackground::Field));
    for id in ["generated_background", "generated_palette"] {
        assert!(stills_of(id, true).stills.iter().all(|s| !s.live), "{id}");
    }
}

/// Round ST1 (plan `ui-levels`, 21): Settings opens on its home,
/// the seven sections' tiles and the level's, the first focused; the
/// arrows move in the grid, Enter opens a section, whose Back comes back
/// on its tile, and the home's Back leaves. The next opening focuses the
/// section last visited; a section is one step the web's history knows.
#[test]
fn the_home_opens_sections_and_back_returns_to_their_tiles() {
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    assert_eq!(r.state.borrow().options_view, "home");
    assert_eq!(r.h.ui.focused(), Some("Tile0"));
    assert_eq!(r.state.borrow().section, "Gameplay");
    assert_eq!(r.h.ui.back_steps(), 0);
    for i in 0..8 {
        assert!(r.h.ui.bounds(&format!("Tile{i}")).is_some(), "tile {i}");
    }
    assert!(r.h.ui.bounds("Tile8").is_none());
    // No field preview on the home.
    assert!(r.h.ui.bounds("Preview").is_none());
    // Four a row: Right, then Down, then Left.
    r.h.key("ArrowRight", "ArrowRight");
    assert_eq!(r.h.ui.focused(), Some("Tile1"));
    r.h.key("ArrowDown", "ArrowDown");
    assert_eq!(r.h.ui.focused(), Some("Tile5"));
    assert_eq!(r.state.borrow().section, "Multiplayer");
    r.h.key("KeyA", "a");
    assert_eq!(r.h.ui.focused(), Some("Tile4"));
    // Up from the top row: the find field; Down from it the tile it
    // came from.
    r.h.key("ArrowUp", "ArrowUp");
    assert_eq!(r.h.ui.focused(), Some("Tile0"));
    r.h.key("ArrowUp", "ArrowUp");
    assert_eq!(r.h.ui.focused(), Some("Find"));
    r.h.key("ArrowDown", "ArrowDown");
    assert_eq!(r.h.ui.focused(), Some("Tile0"));
    r.h.key("ArrowDown", "ArrowDown");
    assert_eq!(r.h.ui.focused(), Some("Tile4"));
    // Enter opens Songs; the rail and the rows.
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.state.borrow().options_view, "section");
    assert_eq!(r.state.borrow().section, "Songs");
    assert_eq!(r.h.ui.focused(), Some("RowsClip"));
    assert_eq!(r.h.ui.back_steps(), 1);
    assert!(r.h.ui.bounds("Section4").is_some());
    // The shoulders move sideways; Back comes home on that tile.
    r.h.key("Tab", "Tab");
    assert_eq!(r.state.borrow().section, "Multiplayer");
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert_eq!(r.state.borrow().options_view, "home");
    assert_eq!(r.h.ui.focused(), Some("Tile5"));
    assert_eq!(r.h.ui.back_steps(), 0);
    assert!(!r.logged("leave"));
    r.h.key("Escape", "Escape");
    assert!(r.logged("leave Back"));
    // Opened again: on the section last visited.
    assert_eq!(super::options::last_section().as_deref(), Some("Multiplayer"));
    let data = r.model.borrow().data();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    let state = r.env.state.clone();
    h.push(OptionsScreen::new(r.env.clone(), data, None));
    h.run(0.3);
    assert_eq!(h.ui.focused(), Some("Tile5"));
    assert_eq!(state.borrow().section, "Multiplayer");
}

/// A tap on a tile opens its section; the level's tile flips the level
/// (the same setting as General's row) and stays on the home; a tile says
/// how many of its settings are changed, and the level's at Basic how
/// many of those hidden.
#[test]
fn the_tiles_say_what_is_changed_and_the_level_tile_flips_it() {
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Basic, None);
    let text = |r: &Rig, name: &str| {
        r.h.ui
            .actor(name)
            .and_then(|a| match &a.kind {
                ddi_actor::Kind::Text(t) => Some(t.text().to_string()),
                _ => None,
            })
            .unwrap_or_default()
    };
    assert!(r.h.ui.bounds("Tile0.Changed").is_none(), "nothing changed");
    assert_eq!(text(&r, "Tile7.Name"), "Show advanced settings");
    assert_eq!(text(&r, "Tile7.Value"), "Off");
    // Speed (Basic) and Turn (Advanced, hidden) changed.
    {
        let mut m = r.model.borrow_mut();
        m.change("speed", 12);
        m.change("turn", 1);
    }
    *r.feed.borrow_mut() = Some(r.model.borrow().data());
    r.h.ui
        .broadcast(crate::Message::new(super::options::OPTIONS_CHANGED));
    r.h.run(0.1);
    assert_eq!(text(&r, "Tile0.Changed"), "2 settings changed");
    assert_eq!(text(&r, "Tile7.Changed"), "1 hidden setting changed");
    // The level's tile: Advanced, still on the home.
    r.h.tap(PointerKind::Mouse, "Tile7");
    r.h.run(0.3);
    assert_eq!(Settings::load().level, Level::Advanced);
    assert_eq!(r.state.borrow().options_view, "home");
    assert_eq!(text(&r, "Tile7.Value"), "On");
    assert!(r.h.ui.bounds("Tile7.Changed").is_none());
    // A tap on Sound's tile opens it.
    r.h.tap(PointerKind::Mouse, "Tile2");
    r.h.run(0.3);
    assert_eq!(
        (r.state.borrow().options_view.as_str(), r.state.borrow().section.as_str()),
        ("section", "Sound")
    );
}

/// The find field (plan `ui-levels`, 21): a setting by its label
/// in either wording, or by its section's or group's name, folded as song
/// select folds; a second showing listed once, in its home; nothing found
/// one plain line; a result opens its home section on its row.
#[test]
fn the_find_field_finds_settings_by_their_names() {
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    let found = |r: &Rig| r.state.borrow().found.clone();
    // `/` starts typing.
    r.h.key("Slash", "/");
    assert_eq!(r.h.ui.focused(), Some("Find"));
    r.h.sync("revers", [6, 6], None);
    r.h.run(0.05);
    assert_eq!(r.state.borrow().find, "revers");
    assert_eq!(found(&r), ["Gameplay/reverse"]);
    assert!(r.h.ui.bounds("Tile0").is_none(), "the results in the tiles' place");
    assert!(r.h.texts().iter().any(|t| t == "Gameplay · Speed and direction"));
    // The plain wording at Advanced ("Limit jumps" is At once's).
    r.h.sync("limit jumps", [11, 11], None);
    r.h.run(0.05);
    assert_eq!(found(&r), ["Gameplay/at_once"]);
    // Case and accents folded.
    r.h.sync("RÉVERSE", [7, 7], None);
    r.h.run(0.05);
    assert_eq!(found(&r), ["Gameplay/reverse"]);
    // A second showing once, in its home.
    r.h.sync("countdown", [9, 9], None);
    r.h.run(0.05);
    assert_eq!(found(&r), ["Songs/start_countdown"]);
    // A group's name finds its rows, after those named so.
    r.h.sync("background", [10, 10], None);
    r.h.run(0.05);
    let f = found(&r);
    let at = |id: &str| f.iter().position(|x| x == id);
    let named = at("Look/bg_brightness").expect("named");
    let grouped = at("Look/field_filter").expect("in the Background group");
    assert!(named < grouped, "{f:?}");
    // Nothing: one line.
    r.h.sync("zzqx", [4, 4], None);
    r.h.run(0.05);
    assert!(found(&r).is_empty());
    assert!(r.h.texts().iter().any(|t| t == "No setting has that name."));
    // Down to the results, Enter opens one on its row.
    r.h.sync("volume", [6, 6], None);
    r.h.run(0.05);
    assert_eq!(found(&r)[0], "Sound/volume");
    r.h.key("ArrowDown", "ArrowDown");
    assert_eq!(r.h.ui.focused(), Some("FoundList"));
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.state.borrow().options_view, "section");
    assert_eq!(r.state.borrow().section, "Sound");
    assert_eq!(r.state.borrow().option_id, "volume");
    // Back: the home, its results as they were.
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert_eq!(r.h.ui.focused(), Some("FoundList"));
    assert_eq!(found(&r)[0], "Sound/volume");
    // Clear: the tiles again.
    r.h.tap(PointerKind::Mouse, "FindClear");
    r.h.run(0.05);
    assert!(found(&r).is_empty());
    assert!(r.h.ui.bounds("Tile0").is_some());
}

/// The find field left is left to see: once its typing ends (Escape, a
/// press on nothing, something opened over the home) the focus is off it,
/// so it never looks typed into while Backspace and Escape are Back; its
/// × clears it and goes on typing; and whatever ended the typing, `/`
/// starts it again.
#[test]
fn the_find_field_left_never_looks_typed_into() {
    let leaves = |r: &Rig| {
        let log = r.fake.log.borrow();
        log.iter().filter(|l| l.starts_with("leave")).count()
    };
    let typing = |r: &Rig| r.h.ui.text_field().is_some();
    // Escape with something found: the focus on what it found.
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    r.h.key("Slash", "/");
    assert!(typing(&r));
    r.h.sync("volume", [6, 6], None);
    r.h.run(0.05);
    r.h.key("Escape", "Escape");
    r.h.run(0.05);
    assert!(!typing(&r));
    assert_eq!(r.h.ui.focused(), Some("FoundList"));
    assert_eq!(leaves(&r), 0, "the first Escape only ends the typing");
    assert_eq!(r.state.borrow().find, "volume");
    // Escape with nothing typed: the tile it came from.
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    r.h.key("Slash", "/");
    r.h.key("Escape", "Escape");
    r.h.run(0.05);
    assert!(!typing(&r));
    assert_eq!(r.h.ui.focused(), Some("Tile0"));
    assert_eq!(leaves(&r), 0);
    // A press on nothing.
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    r.h.tap(PointerKind::Mouse, "Find");
    r.h.run(0.05);
    assert!(typing(&r));
    assert_eq!(r.h.ui.focused(), Some("Find"));
    let [l, _, _, b] = r.h.ui.bounds("Find").expect("the field");
    r.h.tap_at(PointerKind::Mouse, [l / 2.0, b]);
    r.h.run(0.05);
    assert!(!typing(&r));
    assert_eq!(r.h.ui.focused(), Some("Tile0"));
    // The platform's own blur (the window left).
    r.h.key("Slash", "/");
    assert!(typing(&r));
    r.h.send(UiEvent::Text(crate::event::TextEvent::Blurred));
    r.h.run(0.05);
    assert!(!typing(&r));
    assert_eq!(r.h.ui.focused(), Some("Tile0"));
    // Its ×: cleared, and typed into still.
    r.h.key("Slash", "/");
    r.h.sync("volume", [6, 6], None);
    r.h.run(0.05);
    r.h.tap(PointerKind::Mouse, "FindClear");
    r.h.run(0.05);
    assert_eq!(r.state.borrow().find, "");
    assert!(typing(&r), "the × leaves the field typed into");
    assert_eq!(r.h.ui.focused(), Some("Find"));
    r.h.sync("revers", [6, 6], None);
    r.h.run(0.05);
    assert_eq!(r.state.borrow().find, "revers");
    assert_eq!(leaves(&r), 0);
    // More opened over it by a controller: the typing ends, and the
    // screen knows, so `/` types again once More is closed.
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    r.h.key("Slash", "/");
    r.h.pad(MenuAction::More, true);
    r.h.pad(MenuAction::More, false);
    r.h.run(0.3);
    assert!(!typing(&r));
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert_eq!(leaves(&r), 0, "Escape closed More");
    r.h.key("Slash", "/");
    r.h.run(0.05);
    assert!(typing(&r), "`/` starts typing again");
    assert_eq!(r.h.ui.focused(), Some("Find"));
    // A controller's direction while typing: the field is left with its
    // text, the focus where the direction leads.
    r.h.sync("volume", [6, 6], None);
    r.h.run(0.05);
    r.h.pad(MenuAction::Down, true);
    r.h.pad(MenuAction::Down, false);
    r.h.run(0.05);
    assert!(!typing(&r));
    assert_eq!(r.h.ui.focused(), Some("FoundList"));
    assert_eq!(r.state.borrow().find, "volume");
}

/// At Basic a result shown only at Advanced is listed with a quiet mark,
/// and opening it shows that row in its section for the rest of the
/// visit, focused, the level as it was; the visit's end hides it again.
#[test]
fn a_find_at_basic_opens_an_advanced_row_for_the_visit() {
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Basic, None);
    r.h.key("Slash", "/");
    r.h.sync("turn", [4, 4], None);
    r.h.run(0.05);
    assert_eq!(r.state.borrow().found, ["Gameplay/turn"]);
    assert!(r.h.texts().iter().any(|t| t == "Advanced"));
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    let st = r.state.borrow().clone();
    assert_eq!((st.section.as_str(), st.option_id.as_str()), ("Gameplay", "turn"));
    assert_eq!(st.options_level, "Basic");
    assert!(!st.option_rows.contains(&"appearance".to_string()));
    assert_eq!(Settings::load().level, Level::Basic);
    // It changes as its row does.
    r.step(1);
    assert_eq!(Settings::load().transform.turn, ddi_engine::Turn::Mirror);
    // Settings left: the next visit hides it again.
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    r.h.key("Escape", "Escape");
    assert!(r.logged("leave Back"));
    let rows: Vec<String> = r
        .model
        .borrow()
        .data()
        .sections
        .iter()
        .flat_map(|s| s.options.iter().map(|o| o.id.clone()))
        .collect();
    assert!(!rows.contains(&"turn".to_string()));
}

/// A second showing (round ST1): the same row under its section's last
/// group, its changes its home's at once, told apart in the theme's state;
/// a section counts it in its home alone.
#[test]
fn a_second_showing_is_the_same_setting() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    r.row("reduced_motion");
    assert_eq!(r.state.borrow().option_also, "General");
    let rows = r.state.borrow().option_rows.clone();
    assert_eq!(rows.iter().filter(|o| *o == "reduced_motion").count(), 1);
    let before = r.state.borrow().value.clone();
    r.step(1);
    let after = r.state.borrow().value.clone();
    assert_ne!(before, after);
    // In General, its home, the same value.
    r.section("General");
    r.row("reduced_motion");
    assert_eq!(r.state.borrow().option_also, "");
    assert_eq!(r.state.borrow().value, after);
    // Counted once at Basic: in General.
    let basic = r.model.borrow().data_at(Level::Basic);
    let look = basic.sections.iter().find(|s| s.id == "Look").unwrap();
    let general = basic.sections.iter().find(|s| s.id == "General").unwrap();
    let stored_before = Settings {
        reduced_motion: Settings::default().reduced_motion,
        ..Settings::load()
    };
    let before = OptionsModel::new(stored_before, r.model.borrow().world.clone()).data_at(Level::Basic);
    let was = |id: &str| before.sections.iter().find(|s| s.id == id).unwrap().changed;
    assert_eq!(look.changed, was("Look"), "not counted in its second place");
    assert_eq!(general.changed, was("General") + 1);
}

/// The settings shortcut and the Mac's menu item (`Ui::open_settings`):
/// Ctrl and the comma's character open Settings from a screen that offers
/// it, as its own button does; not with Settings open, a dialog over the
/// screen, a field typed into, or where the shell sets no key.
#[test]
fn the_shortcut_opens_settings_where_it_may() {
    use crate::event::Modifiers;
    let ctrl = Modifiers {
        ctrl: true,
        ..Modifiers::default()
    };
    storage::install(Rc::new(MemoryStore::default()));
    super::options::forget_last_section();
    let fold: FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    let env = Env::new(Rc::new(Plain), fold);
    let state = env.state.clone();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(super::sample::select_screen(&env, None));
    h.run(0.5);
    // No key set (a Mac's app): nothing.
    h.key_with("Comma", ",", ctrl);
    h.run(0.3);
    assert_eq!(state.borrow().screen, "select");
    h.ui.set_settings_key(crate::SettingsKey::Ctrl);
    // ⌘ (meta) is the browser's and the system's, never ours.
    let meta = Modifiers {
        meta: true,
        ..Modifiers::default()
    };
    h.key_with("Comma", ",", meta);
    h.run(0.3);
    assert_eq!(state.borrow().screen, "select");
    // Typing into the search: the field's.
    h.key("Slash", "/");
    assert!(!h.ui.settings_available());
    h.key_with("Comma", ",", ctrl);
    h.run(0.3);
    assert_eq!(state.borrow().screen, "select");
    h.key("Escape", "Escape");
    h.run(0.2);
    // The comma's character, whatever key gives it.
    assert!(h.ui.settings_available());
    h.key_with("KeyM", ",", ctrl);
    h.run(0.5);
    assert_eq!(state.borrow().screen, "options");
    assert_eq!(state.borrow().options_view, "home");
    // Open already: nothing.
    assert!(!h.ui.settings_available());
    assert!(!h.ui.open_settings(true));
    // Back returns to song select.
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(state.borrow().screen, "select");
    // A dialog over it (More): nothing.
    h.tap(PointerKind::Mouse, "More");
    h.run(0.3);
    assert!(!h.ui.settings_available());
}

// Round ST2: a section's settings as cards (`options_cards.rs`).

/// The cards' state, while a section shows.
fn cards(r: &Rig) -> super::CardsState {
    r.state.borrow().cards.clone().expect("the cards")
}

/// The index of row `id` among the section's cards.
fn card_of(r: &Rig, id: &str) -> usize {
    r.state
        .borrow()
        .option_rows
        .iter()
        .position(|o| o == id)
        .unwrap_or_else(|| panic!("no card {id}"))
}

/// Each card shows its current choice: a chooser's still or drawing, a
/// switch's drawing (faded where Off), else its value in words.
#[test]
fn a_cards_picture_is_its_choosers_still_a_drawing_or_its_words() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    let c = cards(&r);
    let kind = |r: &Rig, id: &str| c.pictures[card_of(r, id)].clone();
    assert_eq!(kind(&r, "noteskin"), "still");
    assert_eq!(kind(&r, "skin.Colors"), "still");
    assert_eq!(kind(&r, "bg_brightness"), "still");
    assert_eq!(kind(&r, "ddi.words"), "drawn");
    // Round PX-A: the field's rows a scene the game draws, a still each
    // (a switch's whichever its side); Background videos too since round
    // PX-C (its words alone before).
    assert_eq!(kind(&r, "lyrics"), "still");
    assert_eq!(kind(&r, "ghost"), "still");
    assert_eq!(kind(&r, "field_place"), "still");
    assert_eq!(kind(&r, "video"), "still");
    // The stills asked of the shell as a chooser's are, one a row, at the
    // chooser's natural size; the cards fill in as they come.
    let asked = r
        .h
        .requests
        .iter()
        .rev()
        .find_map(|q| match q {
            UiRequest::Stills(s) if is_cards(s) => Some(s.clone()),
            _ => None,
        })
        .expect("the cards' stills");
    assert_eq!(asked.stills.len(), c.stills);
    assert!(asked.stills.iter().all(|s| s.size[0] > 100 && !s.live));
    assert_eq!(c.drawn, 0);
    for s in &asked.stills {
        asked.drawn.borrow_mut().insert(s.source.clone());
    }
    r.h.run(0.1);
    assert_eq!(cards(&r).drawn, c.stills);
    let i = card_of(&r, "noteskin");
    assert!(r.h.ui.actor(&format!("Option{i}.Picture")).is_some());
    // A switch turned On (its On/Off chooser, On picked): its On side's
    // still.
    r.row("ghost");
    assert_eq!(cards(&r).pictures[card_of(&r, "ghost")], "still");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    r.h.key("ArrowRight", "ArrowRight");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(stored().ghost);
    assert_eq!(cards(&r).pictures[card_of(&r, "ghost")], "still");
}

/// Every switch shown at Basic that has no chooser draws the thing it
/// adds (`options_cards_art::DRAWN`), on both shells.
/// The On/Off rows that still flip in place on their card, each with why
/// nothing is drawn for it (round ST4): every other On/Off row opens its
/// On/Off chooser.
pub(super) const FLIPS: &[(&str, &str)] = &[
    (
        "announcer.tag.",
        "a tag of an announcer pack that no take of the language spoken carries: no take to show (a tag a take carries shows the pack's own takes, round PN)",
    ),
    (
        "skin.",
        "a parameter of a skin the player brought: its own choice, nothing known to draw (the game's own skins' parameters are drawn)",
    ),
    (
        "pump_skin.",
        "a pump skin's own parameter: as an imported skin's",
    ),
];

/// Every On/Off row at either level, in every world the record knows
/// (When you host's rules among them), opens an On/Off chooser of two
/// drawn tiles, or is named in [`FLIPS`] with its reason (round ST4).
#[test]
fn every_switch_has_its_drawing_or_flips_for_a_reason() {
    let mut drawn = std::collections::BTreeSet::new();
    for m in super::options_levels::tests::fullest() {
        for level in [Level::Basic, Level::Advanced] {
            let d = m.data_at(level);
            for o in d.sections.iter().flat_map(|s| &s.options) {
                if !super::options::cards::is_switch(o) {
                    continue;
                }
                if FLIPS.iter().any(|(p, _)| o.id.starts_with(p))
                    && super::options_choosers::switch_art(&m, &o.id).is_none()
                {
                    continue;
                }
                assert!(
                    d.choosers.contains(&o.id) || o.id == "no_holds",
                    "{}: an On/Off row without its chooser",
                    o.id
                );
                if o.id == "no_holds" {
                    // Its phrase chooser, from stage 5.
                    continue;
                }
                let Some(super::options_choosers::Entry::Tiles(spec)) =
                    super::options_choosers::entry(&m, &o.id)
                else {
                    panic!("{}: no On/Off chooser", o.id);
                };
                assert_eq!(spec.tiles.len(), 2, "{}", o.id);
                assert!(
                    spec.tiles.iter().all(|t| !t.note.is_empty()),
                    "{}: a tile without its line",
                    o.id
                );
                drawn.insert(o.id.clone());
            }
        }
    }
    // The nine of round ST2 and the rest.
    for id in ["reverse", "lyrics", "ghost", "dancing_hand", "show_deltas", "host.attacks"] {
        assert!(drawn.contains(id), "{id} not drawn: {drawn:?}");
    }
    // The game's own skin's parameters are drawn; an imported skin's flip.
    let m = OptionsModel::new(Settings::default(), World::default());
    for id in ["skin.Explosions", "skin.Onigiri", "skin.ReceptorFill"] {
        assert!(super::options_choosers::switch_art(&m, id).is_some(), "{id}");
        assert!(matches!(
            super::options_choosers::entry(&m, id),
            Some(super::options_choosers::Entry::Tiles(_))
        ));
    }
    let imported = OptionsModel::new(
        Settings {
            noteskin: Some("folder:x".into()),
            ..Settings::default()
        },
        World::default(),
    );
    assert!(super::options_choosers::switch_art(&imported, "skin.Explosions").is_none());
}

/// The arrows move between cards by where they are: Right and Left in
/// their order, round the lines and across bands; Down and Up to the
/// nearest card of the line below or above; Up from the first line to
/// the header's buttons.
#[test]
fn the_arrows_move_between_cards_by_where_they_are() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    assert_eq!(r.state.borrow().option_id, "speed");
    let columns = cards(&r).columns;
    assert_eq!(columns, 4);
    r.h.key("ArrowRight", "ArrowRight");
    assert_eq!(r.state.borrow().option_id, "reverse");
    // Down from the second card: the second card of the next band.
    r.h.key("ArrowDown", "ArrowDown");
    assert_eq!(r.state.borrow().option_id, "at_once");
    r.h.key("KeyS", "s");
    assert_eq!(r.state.borrow().option_id, "appearance");
    r.h.key("ArrowUp", "ArrowUp");
    r.h.key("ArrowUp", "ArrowUp");
    assert_eq!(r.state.borrow().option_id, "reverse");
    // Left round to the first, and Up from it to the header.
    r.h.key("KeyA", "a");
    assert_eq!(r.state.borrow().option_id, "speed");
    r.h.key("ArrowUp", "ArrowUp");
    assert_eq!(r.h.ui.focused(), Some("More"));
    r.h.key("ArrowDown", "ArrowDown");
    assert_eq!(r.h.ui.focused(), Some("RowsClip"));
    // The last card of a line: Right goes on to the next line.
    for _ in 0..3 {
        r.h.key("ArrowRight", "ArrowRight");
    }
    assert_eq!(r.state.borrow().option_id, "scroll_action");
    r.h.key("ArrowRight", "ArrowRight");
    assert_eq!(r.state.borrow().option_id, "cut");
}

/// Minus and plus step the focused card without opening it, a pad's
/// triggers too; a card's buttons are lit by them, Enter presses the lit.
#[test]
fn minus_and_plus_step_a_card_and_a_pads_triggers_do_too() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.h.key("Minus", "-");
    assert_eq!(stored().speed, 2.25);
    r.h.key("Equal", "=");
    r.h.key("NumpadAdd", "+");
    assert_eq!(stored().speed, 2.75);
    assert!(chooser(&r).is_none());
    // A standard pad's right trigger: plus; its left: minus.
    let edge = |control: &str, pressed: bool| RawInput {
        device: DeviceId::Gamepad("Pad".into()),
        control: control.into(),
        pressed,
        host_time: HostTime(0.0),
        slot: 0,
    };
    for pressed in [true, false] {
        r.h.edge(edge("button:7", pressed));
    }
    assert_eq!(stored().speed, 3.0);
    for pressed in [true, false] {
        r.h.edge(edge("button:6", pressed));
    }
    assert_eq!(stored().speed, 2.75);
    // A card of buttons: plus lights the next, Enter presses it.
    r.section("General");
    r.row("history.export");
    assert_eq!(r.state.borrow().value, "Export");
    r.step(1);
    assert_eq!(r.state.borrow().value, "Import…");
    // The footer says the keys: minus and plus.
    let hints = r.state.borrow().hints.join(" | ");
    assert!(hints.contains("− + Change"), "{hints}");
}

/// A second place is the same card, its edge dashed and its home said; a
/// changed one is marked.
#[test]
fn a_second_place_is_dashed_with_its_home_and_a_changed_card_marked() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    let i = card_of(&r, "reduced_motion");
    assert!(r.h.ui.actor(&format!("Option{i}.Dash0")).is_some());
    assert!(r.h.texts().iter().any(|t| t == "In General"), "{:?}", r.h.texts());
    // Its home's card is solid.
    r.section("General");
    let i = card_of(&r, "reduced_motion");
    assert!(r.h.ui.actor(&format!("Option{i}.Dash0")).is_none());
    // Changed from its default: marked.
    r.section("Gameplay");
    let i = card_of(&r, "speed");
    assert!(r.h.ui.actor(&format!("Option{i}.Changed")).is_none());
    r.step(1);
    assert!(r.h.ui.actor(&format!("Option{i}.Changed")).is_some());
}

/// The cards' stills are the cards' own: a chooser opened over them asks
/// for its own (the cards none meanwhile); once it is gone, the cards'
/// asked again.
#[test]
fn a_chooser_over_the_cards_asks_for_its_stills_and_the_cards_theirs_after() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    r.row("noteskin");
    let from = r.h.requests.len();
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(chooser(&r).is_some());
    let while_open = &r.h.requests[from..];
    assert!(!while_open.iter().any(|q| matches!(q, UiRequest::Stills(s) if is_cards(s))));
    let from = r.h.requests.len();
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert!(chooser(&r).is_none());
    assert!(
        r.h.requests[from..]
            .iter()
            .any(|q| matches!(q, UiRequest::Stills(s) if is_cards(s)))
    );
}

/// Held upright on a phone the bands fold: the focused card's open, each
/// other one a line saying its settings' choices; moving past a band opens
/// the next; a tap on a folded band's line opens it.
#[test]
fn upright_the_bands_fold_one_open() {
    let mut r = rig([390.0, 844.0], super::COMPACT);
    r.section("Look");
    let c = cards(&r);
    assert!(c.columns <= 2);
    assert_eq!(c.open_band.as_deref(), Some("ARROWS"));
    let first = card_of(&r, "field_place");
    assert!(r.h.ui.actor(&format!("Option{first}")).is_none(), "folded away");
    assert!(r.h.ui.actor("Fold1.Values").is_some());
    // Down past the open band: the next one opens.
    for _ in 0..4 {
        if r.state.borrow().option_id == "field_place" {
            break;
        }
        r.h.key("ArrowDown", "ArrowDown");
    }
    assert_eq!(r.state.borrow().option_id, "field_place");
    assert_eq!(cards(&r).open_band.as_deref(), Some("ON THE FIELD"));
    assert!(r.h.ui.actor(&format!("Option{first}")).is_some());
    // A tap on a folded band's line: its first card.
    r.h.tap(PointerKind::Touch, "Fold0");
    r.h.run(0.1);
    assert_eq!(r.state.borrow().option_id, "noteskin");
}

/// The home's Look tile shows its arrows' still (Mock G), the Arrows
/// card's own, asked only once the home has idled (nothing loads under
/// its entrance).
#[test]
fn the_homes_look_tile_shows_its_arrows_once_idle() {
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Basic, None);
    let cards_asked = |r: &Rig| {
        r.h.requests.iter().rev().find_map(|q| match q {
            UiRequest::Stills(s) if is_cards(s) => Some(s.clone()),
            _ => None,
        })
    };
    // Under the entrance only what is kept already (round PL: drawn
    // ahead), nothing drawn for it.
    assert!(
        cards_asked(&r).is_none_or(|s| s.kept_only()),
        "nothing drawn under the entrance"
    );
    r.h.run(1.5);
    let asked = cards_asked(&r).expect("the home's picture asked");
    assert!(!asked.kept_only(), "every one asked once idle");
    let sources: Vec<&str> = asked.stills.iter().map(|s| s.source.as_str()).collect();
    // Round PX-E: Look's skins (the player's the Arrows card's own still;
    // the others, where the world has them, after Battle's opponents'),
    // Gameplay's and Battle's fields, then Battle's opponents' (one still
    // for four, the player's skin).
    assert_eq!(
        sources,
        [
            "card-still/noteskin",
            "card-still/home.Gameplay",
            "card-still/home.Multiplayer",
            "card-still/home.Multiplayer.others"
        ]
    );
    let look = r
        .state
        .borrow()
        .option_sections
        .iter()
        .position(|s| s == "Look")
        .unwrap();
    assert!(r.h.ui.actor(&format!("Tile{look}.Picture")).is_none());
    asked.drawn.borrow_mut().insert(asked.stills[0].source.clone());
    r.h.run(0.1);
    assert!(r.h.ui.actor(&format!("Tile{look}.Picture")).is_some());
    // Look's Arrows card shows the same still, at once.
    for _ in 0..look {
        r.h.key("Tab", "Tab");
    }
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.state.borrow().section, "Look");
    let c = cards(&r);
    assert_eq!(c.pictures[card_of(&r, "noteskin")], "still");
    assert!(c.drawn >= 1);
}


/// A dial as the tests read it (round ST4).
fn dial(r: &Rig) -> Option<super::dial::DialState> {
    r.state.borrow().dial.clone()
}

/// Speed's dial (round ST4): Enter on its card opens it on the speed
/// stored, its picture the field moving at the speed shown (a still the
/// shell draws, live), its sentence how long an arrow is on screen; Left
/// and Right step by half, with Shift by a quarter, minus and plus and a
/// pad's triggers by a quarter; each value asks its own still; Back puts
/// nothing back because nothing was stored, Enter keeps the value shown.
#[test]
fn the_speed_dial_moves_its_notes_at_the_speed_shown_and_keeps_it_on_enter() {
    use crate::event::Modifiers;
    let mut r = rig([1280.0, 720.0], DESIGN);
    assert_eq!(r.state.borrow().option_id, "speed");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let d = dial(&r).expect("Speed's dial");
    assert_eq!((d.row.as_str(), d.label.as_str(), d.picture.as_str()), ("speed", "×2.5", "still"));
    assert!(!d.drawn, "its still to come");
    assert!(d.sentence.contains("2 s"), "{}", d.sentence);
    let asked = stills_asked(&r).expect("its still");
    assert_eq!(asked.stills.len(), 1);
    assert!(asked.stills[0].live && asked.stills[0].subject.phrase().is_some());
    // The still in, then its live frames: drawn, moving.
    draw_all(&asked, true);
    r.h.run(0.2);
    let d = dial(&r).unwrap();
    assert!(d.drawn && d.live, "{d:?}");
    // Left and Right: half a speed; Shift: a quarter; minus: a quarter.
    r.h.key("ArrowRight", "ArrowRight");
    assert_eq!(dial(&r).unwrap().label, "×3");
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    r.h.key_down("ShiftLeft", "Shift");
    r.h.key_with("ArrowRight", "ArrowRight", shift);
    r.h.key_up("ShiftLeft", "Shift");
    assert_eq!(dial(&r).unwrap().label, "×3.25");
    r.h.key("Minus", "-");
    assert_eq!(dial(&r).unwrap().label, "×3");
    // A pad's right trigger: plus a quarter.
    let edge = |control: &str, pressed: bool| RawInput {
        device: DeviceId::Gamepad("Pad".into()),
        control: control.into(),
        pressed,
        host_time: HostTime(0.0),
        slot: 0,
    };
    for pressed in [true, false] {
        r.h.edge(edge("button:7", pressed));
    }
    assert_eq!(dial(&r).unwrap().label, "×3.25");
    // Each value its own still; the sentence follows: faster, shorter.
    let later = stills_asked(&r).unwrap();
    assert_ne!(later.stills[0].source, asked.stills[0].source);
    let about = |s: &str| -> f32 {
        let rest = &s[s.find("about").expect(s) + 5..];
        rest.split_whitespace().find_map(|w| w.parse().ok()).unwrap()
    };
    let before = about(&d.sentence);
    let after = about(&dial(&r).unwrap().sentence);
    assert!(after < before, "{before} → {after}");
    // Nothing stored while it is open; Back leaves it so.
    assert_eq!(stored().speed, 2.5);
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert!(dial(&r).is_none() && chooser(&r).is_none());
    assert_eq!(stored().speed, 2.5);
    let gone = stills_asked(&r).unwrap();
    assert!(gone.stills.is_empty(), "its still given up");
    // Opened again, Right, Enter: kept.
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    r.h.key("ArrowRight", "ArrowRight");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(dial(&r).is_none());
    assert_eq!(stored().speed, 3.0);
    assert_eq!(r.state.borrow().value, "×3");
}

/// The volume's dial plays the volumes' preview (rounds ST4 and PX-B):
/// the music with the announcer over it, started inside the press that
/// opened it at the levels stored, following each value shown, stopped as
/// it closes; Back puts the volume back and stores nothing, Enter stores
/// the value shown. Its picture is the waveform of what is heard (a
/// drawing that moves), its decibels under the number.
#[test]
fn the_volume_dial_plays_its_preview_at_the_level_shown_and_stops_it() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Sound");
    r.row("volume");
    let stored_volume = stored().volume;
    let voice = stored().announcer_volume;
    r.fake.log.borrow_mut().clear();
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let d = dial(&r).expect("Volume's dial");
    assert_eq!(d.picture, "drawn");
    assert!(d.live, "its waveform moves while the preview plays");
    // Started inside the press, at the levels stored.
    let started = format!("preview mix {stored_volume:.3} {voice:.3} true");
    assert!(r.logged(&started), "{:?}", r.fake.log.borrow());
    r.h.key("ArrowLeft", "ArrowLeft");
    let shown = crate::state::settings::slider_to_volume(d.value.saturating_sub(5) as f32 / 100.0);
    assert!(r.logged(&format!("levels {shown:.3} {voice:.3}")), "{:?}", r.fake.log.borrow());
    assert!(r.logged(&format!("volume {shown:.3}")), "{:?}", r.fake.log.borrow());
    assert_eq!(stored().volume, stored_volume);
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    let log = r.fake.log.borrow().clone();
    assert!(log.iter().any(|l| l.starts_with("preview stop")), "{log:?}");
    assert_eq!(log.iter().rev().find(|l| l.starts_with("volume")), Some(&format!("volume {stored_volume:.3}")));
    assert_eq!(stored().volume, stored_volume);
    // Enter keeps the value shown; the preview stops.
    r.fake.log.borrow_mut().clear();
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    r.h.key("ArrowLeft", "ArrowLeft");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(stored().volume < stored_volume);
    assert!(r.logged("preview stop"), "{:?}", r.fake.log.borrow());
    assert!(dial(&r).is_none());
    // Settings left: nothing plays.
    r.fake.log.borrow_mut().clear();
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert!(r.logged("preview stop"), "{:?}", r.fake.log.borrow());
}

/// The announcer's volume dial plays the same preview (round PX-B): the
/// voice over the music, the voice's share following the value shown, the
/// game's Volume as stored; stopped as it closes.
#[test]
fn the_announcer_volume_dial_plays_the_voice_over_the_music() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Sound");
    r.row("announcer");
    // An announcer chosen: the bundled one.
    if stored().announcer.is_none() {
        r.step(1);
    }
    assert!(stored().announcer.is_some());
    r.row("announcer_volume");
    let (volume, voice) = (stored().volume, stored().announcer_volume);
    r.fake.log.borrow_mut().clear();
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let d = dial(&r).expect("its dial");
    assert_eq!(d.row, "announcer_volume");
    assert!(r.logged(&format!("preview mix {volume:.3} {voice:.3} true")), "{:?}", r.fake.log.borrow());
    assert!(!r.fake.log.borrow().iter().any(|l| l.starts_with("announce")), "no line of its own");
    r.h.key("ArrowLeft", "ArrowLeft");
    let shown = crate::state::settings::slider_to_volume(d.value.saturating_sub(5) as f32 / 100.0);
    assert!(r.logged(&format!("levels {volume:.3} {shown:.3}")), "{:?}", r.fake.log.borrow());
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert!(r.logged("preview stop"), "{:?}", r.fake.log.borrow());
    assert!(dial(&r).is_none());
    assert_eq!(stored().announcer_volume, voice);
}

/// A chooser whose host has a sound plays the focused tile's (round
/// PX-B): as the focus moves (inside its press; as it opens, Settings asks
/// it inside the opening press, `ChooserDialog::sound_now`), and stops as
/// it closes, however it closes.
#[test]
fn a_chooser_plays_the_focused_tiles_sound_and_stops_it() {
    use super::chooser::{Area, ChooserDialog, Host};
    storage::install(Rc::new(MemoryStore::default()));
    let model = OptionsModel::new(Settings::default(), World::default());
    let fold: FoldFn = Rc::new(|s: &str| s.to_string());
    let env = Env::new(Rc::new(Plain), fold);
    let Some(super::options_choosers::Entry::Tiles(spec)) = super::options_choosers::entry(&model, "assist_clap") else {
        panic!("its chooser");
    };
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let l = log.clone();
    let host = Host {
        pick: Rc::new(|_, _, _| {}),
        respec: Rc::new(|| None),
        clock: Some(Rc::new(super::options_sounds::clock)),
        sound: Some(Rc::new(move |tile: Option<(&str, usize)>, cx: &mut Cx| {
            l.borrow_mut().push(match tile {
                Some((row, value)) => format!("{row} {value} {}", cx.in_gesture()),
                None => "stop".into(),
            });
        })),
    };
    let area = Area {
        screen: [1280.0, 720.0],
        zoom: 1.0,
        panel: [32.0, 80.0, 1216.0, 592.0],
        upright: false,
    };
    for close in ["Escape", "Enter"] {
        log.borrow_mut().clear();
        let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
        let dialog = ChooserDialog::new(env.clone(), spec.clone(), area, host.clone());
        h.push(dialog);
        h.run(0.2);
        h.key("ArrowRight", "ArrowRight");
        h.key("ArrowLeft", "ArrowLeft");
        h.key(close, close);
        h.run(0.3);
        assert_eq!(
            *log.borrow(),
            ["assist_clap 1 true", "assist_clap 0 true", "stop"],
            "closed by {close}"
        );
    }
}

/// A chooser that stays open after a pick (two strips) and has a sound:
/// a tile picked by a finger's tap is heard, the tap moving the focus
/// (and its sound) there before it picks (review 3, settings-sound-motion
/// F8, which holds); Enter on the tile already heard starts nothing again.
#[test]
fn a_stays_open_choosers_pick_by_tap_sounds_the_tile_picked() {
    use super::chooser::{Area, ChooserDialog, Host};
    storage::install(Rc::new(MemoryStore::default()));
    let model = OptionsModel::new(Settings::default(), World::default());
    let fold: FoldFn = Rc::new(|s: &str| s.to_string());
    let env = Env::new(Rc::new(Plain), fold);
    let Some(super::options_choosers::Entry::Tiles(spec)) = super::options_choosers::entry(&model, "bg_brightness")
    else {
        panic!("its chooser");
    };
    assert!(super::chooser::stays_open(&spec));
    let log: Rc<RefCell<Vec<String>>> = Rc::default();
    let l = log.clone();
    let host = Host {
        pick: Rc::new(|_, _, _| {}),
        respec: Rc::new(|| None),
        clock: Some(Rc::new(super::options_sounds::clock)),
        sound: Some(Rc::new(move |tile: Option<(&str, usize)>, _: &mut Cx| {
            l.borrow_mut().push(match tile {
                Some((row, value)) => format!("{row} {value}"),
                None => "stop".into(),
            });
        })),
    };
    let area = Area {
        screen: [1280.0, 720.0],
        zoom: 1.0,
        panel: [32.0, 80.0, 1216.0, 592.0],
        upright: false,
    };
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.push(ChooserDialog::new(env.clone(), spec.clone(), area, host));
    h.run(0.2);
    let focus = env.state.borrow().chooser.as_ref().expect("its state").focus;
    // A tile of the other strip, never the focused one.
    let other = spec.tiles.iter().rposition(|t| t.group != spec.tiles[focus].group).unwrap();
    let (row, value) = (spec.groups[spec.tiles[other].group].id.clone(), spec.tiles[other].value);
    log.borrow_mut().clear();
    h.tap(PointerKind::Touch, &format!("Tile{other}"));
    h.run(0.2);
    assert_eq!(env.state.borrow().chooser.as_ref().expect("still open").focus, other);
    assert_eq!(*log.borrow(), [format!("{row} {value}")], "the tile picked heard");
    h.key("Enter", "Enter");
    h.run(0.2);
    assert_eq!(*log.borrow(), [format!("{row} {value}")], "nothing new: it is heard");
}

/// An offset's dial has no picture: the number, its sentence (which way,
/// by how much) and its track (round ST4); a tap on the track sets the
/// value under it, a tap on a stop's name that stop.
#[test]
fn an_offsets_dial_says_what_its_number_means_and_its_track_takes_taps() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Sound");
    r.row("audio_offset");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let d = dial(&r).expect("its dial");
    assert_eq!((d.picture.as_str(), d.label.as_str()), ("none", "+0 ms"));
    assert!(d.sentence.contains("right on"), "{}", d.sentence);
    r.h.key("ArrowRight", "ArrowRight");
    let d = dial(&r).unwrap();
    assert!(d.sentence.contains("10 ms later"), "{}", d.sentence);
    // The first stop's name (-250 ms).
    r.h.tap(PointerKind::Mouse, "Stop0");
    let d = dial(&r).unwrap();
    assert_eq!(d.value, 250);
    assert!(d.sentence.contains("250 ms earlier"), "{}", d.sentence);
    // The track's middle: 0.
    let [x0, y0, x1, y1] = r.h.ui.bounds("TrackLine").expect("its track");
    r.h.tap_at(PointerKind::Mouse, [(x0 + x1) / 2.0, (y0 + y1) / 2.0]);
    r.h.run(0.1);
    assert_eq!(dial(&r).unwrap().value, 500);
    // A finger's press on the last stop's name (+250 ms), held a moment,
    // a little left of its middle: the stop, not the track under it.
    let [x, y] = r.h.centre("Stop4");
    let at = [x - 8.0, y];
    r.h.pointer(2, PointerKind::Touch, PointerPhase::Down, at);
    r.h.run(0.3);
    r.h.pointer(2, PointerKind::Touch, PointerPhase::Up, at);
    r.h.run(0.1);
    assert_eq!(dial(&r).unwrap().value, 750);
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
}

/// Reduced motion stills a dial's moving picture.
#[test]
fn a_dials_picture_stands_still_under_reduced_motion() {
    use crate::state::settings::ReducedMotion;
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.env.follow_motion(ReducedMotion::On, false);
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let asked = stills_asked(&r).expect("its still");
    assert!(!asked.stills[0].live);
    draw_all(&asked, false);
    r.h.run(0.2);
    let d = dial(&r).unwrap();
    assert!(d.drawn && !d.live);
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
}

/// Every number of Settings opens its dial at both levels (round ST4),
/// with its value's name and the stops on the value list; the start
/// prompt's Speed still steps.
#[test]
fn every_number_opens_a_dial() {
    for m in super::options_levels::tests::fullest() {
        let d = m.data_at(Level::Advanced);
        for o in d.sections.iter().flat_map(|s| &s.options) {
            if !super::options_dials::is_dial(&o.id) || o.also.is_some() {
                continue;
            }
            let Some(super::options_choosers::Entry::Dial(spec)) =
                super::options_choosers::entry(&m, &o.id)
            else {
                panic!("{}: no dial", o.id);
            };
            assert_eq!(spec.values, o.values(), "{}", o.id);
            assert_eq!(spec.chosen, o.index, "{}", o.id);
            assert!(spec.stops.iter().all(|&s| s < spec.values.len()), "{}", o.id);
            assert!(d.choosers.contains(&o.id), "{}", o.id);
            assert!(super::options_choosers::spec(&m, &o.id).is_none(), "{}: the prompt's steps", o.id);
        }
    }
}

/// The picture backlog (round ST4, and its end in round ST5): every row at
/// Advanced, in every world the record knows, by section, with the kind
/// of chooser it opens; printed.
/// `cargo test -p ddi-ui --lib picture_backlog -- --ignored --nocapture`
/// (round ST5: each row's kind of chooser, the interim words' last).
#[test]
#[ignore]
fn picture_backlog() {
    use super::options_choosers::{Kind, kind};
    use super::options_explained::{Diagram, diagram};
    let mut seen = std::collections::BTreeMap::new();
    for m in super::options_levels::tests::fullest() {
        let d = m.data_at(Level::Advanced);
        for s in &d.sections {
            for o in &s.options {
                if o.also.is_some() {
                    continue;
                }
                let what = match (&o.kind, kind(&m, &o.id)) {
                    (super::data::OptionKind::Actions(b), _) if b.len() > 1 => "things: a panel",
                    (super::data::OptionKind::Actions(b), _) if b.len() == 1 => "things: one action",
                    // A controller's Start and Back: what they do drawn,
                    // the control bound beside it (round LR).
                    (super::data::OptionKind::Actions(_), _) if m.menu_binding(&o.id).is_some() => {
                        "things: says only, drawn"
                    }
                    (super::data::OptionKind::Actions(_), _) => "things: says only",
                    (_, Some(Kind::Explained)) if diagram(&o.id) == Some(Diagram::None) => "explained: words alone",
                    (_, Some(Kind::Explained)) => "explained: diagram",
                    (_, Some(Kind::Pictures)) => "pictures (round ST5)",
                    (_, Some(Kind::Dial)) => "dial",
                    // An announcer's own parameter (round LR): words with
                    // the line each value says.
                    _ if super::options_sounds::param_has_sound(&m, &o.id) => "words with sound (round LR)",
                    (_, Some(Kind::Switch(_))) => "on/off",
                    (_, Some(_)) => "pictures",
                    _ if super::options::cards::is_switch(o) => "flips",
                    _ if o.values().len() < 2 => "one value",
                    _ => "words (interim chooser)",
                };
                seen.entry((s.id.clone(), o.id.clone()))
                    .or_insert((o.label.clone(), what));
            }
        }
    }
    for ((section, id), (label, kind)) in seen {
        println!("{section}\t{id}\t{label}\t{kind}");
    }
}


/// Every Explained row (round ST5) in every world the record knows opens
/// its tiles, one a choice, each with its sentence (but the numbers that
/// say themselves), its card showing its diagram where it has one.
#[test]
fn every_explained_row_opens_a_tile_a_choice_with_its_sentence() {
    use super::options_explained::{Diagram, diagram};
    let mut opened = std::collections::BTreeSet::new();
    for m in super::options_levels::tests::fullest() {
        let d = m.data_at(Level::Advanced);
        for o in d.sections.iter().flat_map(|s| &s.options) {
            let Some(kind) = diagram(&o.id) else {
                continue;
            };
            if o.also.is_some() || o.values().len() < 2 {
                continue;
            }
            assert!(d.choosers.contains(&o.id), "{}: no chooser", o.id);
            let Some(super::options_choosers::Entry::Tiles(spec)) = super::options_choosers::entry(&m, &o.id) else {
                panic!("{}: no Explained chooser", o.id);
            };
            assert_eq!(spec.tiles.len(), o.values().len(), "{}", o.id);
            // A number says itself; Judge and Life difficulty say their
            // ruleset's own level; Language its first choice.
            let quiet = ["lives", "danoni.range", "judge", "life", "language"];
            if !quiet.contains(&o.id.as_str()) {
                assert!(
                    spec.tiles.iter().all(|t| !t.note.is_empty()),
                    "{}: a tile without its sentence",
                    o.id
                );
            }
            let rows: Vec<_> = d.sections.iter().flat_map(|s| s.options.iter().cloned()).collect();
            let card = super::options_choosers::current_in(&m, &o.id, &rows);
            assert_eq!(card.is_some(), kind == Diagram::Drawn, "{}: its card's picture", o.id);
            opened.insert(o.id.clone());
        }
    }
    for id in [
        "ddi.difficulty",
        "turn",
        "scroll_action",
        "ruleset",
        "judge",
        "ddi.score",
        "chart_ratings",
        "room_ahead",
        "language",
        "host.charts",
        "host.points",
        "host.who_adds",
        "host.twitch_bans",
        "life",
        "ddr_gauge",
    ] {
        assert!(opened.contains(id), "{id} not opened: {opened:?}");
    }
    // The start prompt's rows step as before.
    let m = OptionsModel::new(Settings::default(), World::default());
    assert!(super::options_choosers::spec(&m, "turn").is_none());
}

/// Round LR: Life difficulty's and DDR gauge's tiles each draw their own
/// gauge over the run, the engine's (a tile is the drawing of the course
/// the value's ruleset gives, worked out again here), so the tiles
/// differ where the gauges do; each card its value's drawing.
#[test]
fn life_difficulty_and_ddr_gauge_draw_their_gauges() {
    use super::chooser::Picture;
    use super::options_gauges::{Course, ddr_rules, draw};
    let env = super::test_kit::env();
    let mut cx = crate::screen::Cx::new(
        false,
        ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
        0.0,
        0.0,
        None,
        Rc::default(),
    );
    let size = [270.0, 130.0];
    let m = super::options_levels::tests::fullest()
        .into_iter()
        .find(|m| m.settings.ruleset == "itg")
        .expect("ITG's world");
    let d = m.data_at(Level::Advanced);
    let rows: Vec<_> = d.sections.iter().flat_map(|s| s.options.iter().cloned()).collect();
    let preset = || ddi_engine::rules::presets::by_id("itg").expect("ITG");
    for id in ["life", "ddr_gauge"] {
        let Some(super::options_choosers::Entry::Tiles(spec)) = super::options_choosers::entry(&m, id) else {
            panic!("{id}: no chooser");
        };
        let mut drawn = Vec::new();
        for t in &spec.tiles {
            let Picture::Drawn(f) = &t.picture else {
                panic!("{id}: tile {} draws nothing", t.value);
            };
            let a = crate::testing::rounded(&format!("{:?}", f(&env, size, &mut cx)));
            // The value's own gauge, from the engine.
            let mut stepmania = m.settings.stepmania;
            let course = if id == "life" {
                stepmania.life = t.value as u8 + 1;
                Course::of(&preset().with_stepmania(&stepmania))
            } else {
                Course::of(&ddr_rules(&stepmania, ddi_engine::rules::ddr::DdrGauge::ALL[t.value]))
            };
            let reference = if id == "life" { 3 } else { 0 };
            let behind = (t.value != reference).then(|| {
                if id == "life" {
                    stepmania.life = 4;
                    Course::of(&preset().with_stepmania(&stepmania))
                } else {
                    Course::of(&ddr_rules(&stepmania, ddi_engine::rules::ddr::DdrGauge::Normal))
                }
            });
            let want = crate::testing::rounded(&format!("{:?}", draw(&env, size, &course, behind.as_ref())));
            assert_eq!(a, want, "{id}: tile {}", t.value);
            drawn.push(a);
        }
        let distinct: std::collections::BTreeSet<_> = drawn.iter().collect();
        assert_eq!(distinct.len(), drawn.len(), "{id}: two values drawn alike");
        let Some(super::options::CardPicture::Tile(tile, _)) =
            super::options_choosers::card(&m, id, &d.sections)
        else {
            panic!("{id}: its card has no picture");
        };
        assert!(matches!(tile.picture, Picture::Drawn(_)), "{id}: its card");
        let chosen = rows.iter().find(|r| r.id == id).expect("the row").index;
        assert_eq!(tile.value, chosen, "{id}: its card shows its value");
    }
}

/// Round LR: a controller's Start and Back cards draw what the control
/// does and show the control bound to it as a lane's card shows its
/// controls; nothing bound, no control shown.
#[test]
fn a_controllers_start_and_back_cards_draw_what_they_do() {
    let env = super::test_kit::env();
    let mut cx = crate::screen::Cx::new(
        false,
        ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
        0.0,
        0.0,
        None,
        Rc::default(),
    );
    let mut m = super::options_levels::tests::fullest().remove(0);
    let d = m.data_at(Level::Advanced);
    for (id, part) in [("pad.0.start", "StartPicture"), ("pad.0.back", "Quit")] {
        let Some(super::options::CardPicture::Control { draw, caps }) =
            super::options_choosers::card(&m, id, &d.sections)
        else {
            panic!("{id}: no picture");
        };
        assert_eq!(caps.len(), 1, "{id}: its control");
        let row = d.sections.iter().flat_map(|s| &s.options).find(|o| o.id == id).expect("the row");
        assert_eq!(caps[0].label(), row.note, "{id}: the control its row names");
        let a = draw(&env, [66.0, 84.0], &mut cx);
        assert!(crate::hit::find(&a, part).is_some(), "{id}: {part}");
    }
    // Back unbound: the card says so in the controls' place.
    let mut pad = m.settings.pad_bindings("Pad", true).unwrap_or_default();
    pad.id = "Pad".into();
    pad.back = None;
    m.settings.set_pad_bindings(pad);
    let d = m.data_at(Level::Advanced);
    let Some(super::options::CardPicture::Control { caps, .. }) =
        super::options_choosers::card(&m, "pad.0.back", &d.sections)
    else {
        panic!("Back: no picture");
    };
    assert!(caps.is_empty());
    assert!(super::options_choosers::card(&m, "pad.0.lane.0", &d.sections).is_some());
    assert!(m.menu_binding("pad.0.lane.0").is_none() && m.menu_binding("pad.9.start").is_none());
}

/// Round LR: an announcer's own parameter (the record's pack's Mood):
/// each value's tile the spectrum of a line said under that value, the
/// focused one live; its tile plays the volumes' mix with the line
/// resolved with that value set and the player's other choices as
/// stored, nothing stored; the card its value's still. A number's steps
/// play nothing; another row is no announcer's parameter.
#[test]
fn an_announcers_parameter_plays_a_line_under_each_value() {
    use super::chooser::{Liveness, Picture};
    use crate::state::settings::ParamValue;
    storage::install(Rc::new(MemoryStore::default()));
    let m = super::options_levels::tests::fullest().remove(0);
    let id = "announcer.param.Mood";
    let Some(super::options_choosers::Entry::Tiles(spec)) = super::options_choosers::entry(&m, id) else {
        panic!("Mood's chooser");
    };
    assert_eq!(spec.tiles.len(), 2);
    assert_eq!(spec.live, Liveness::Focused);
    assert!(spec.tiles.iter().all(|t| matches!(t.picture, Picture::Moving(_))));
    assert_eq!(
        spec.tiles.iter().map(|t| t.label.as_str()).collect::<Vec<_>>(),
        ["Normal", "Calm"]
    );
    let d = m.data_at(Level::Advanced);
    let Some(super::options::CardPicture::Tile(tile, _)) = super::options_choosers::card(&m, id, &d.sections) else {
        panic!("Mood's card");
    };
    assert_eq!(tile.value, 0);
    // Each tile's sound: the mix, its line said with its value.
    let fake = Rc::new(Fake::default());
    let platform: Rc<dyn OptionsPlatform> = fake.clone();
    let model = Rc::new(RefCell::new(m));
    let sound = options_shell::tile_sound(&model, &platform, id).expect("Mood's tiles sound");
    let mut cx = Cx::new(
        false,
        ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
        0.0,
        0.0,
        None,
        Rc::default(),
    );
    for (value, mood) in [(1, "Calm"), (0, "Normal")] {
        fake.log.borrow_mut().clear();
        sound(Some((id, value)), &mut cx);
        let log = fake.log.borrow().clone();
        let name = super::options_sounds::param_scene_name(value);
        assert!(log[0].starts_with(&format!("preview {name} ")), "{log:?}");
        let want: crate::state::settings::Values =
            [("Mood".to_string(), ParamValue::Text(mood.into()))].into_iter().collect();
        assert_eq!(log[1], format!("voice {want:?}"), "{log:?}");
        let scene = super::options_sounds::param_scene(&model.borrow(), id, value).expect("its scene");
        assert_eq!(
            (scene.length, scene.cues.clone(), scene.music),
            {
                let mix = crate::state::sound_preview::mix();
                (mix.length, mix.cues, mix.music)
            }
        );
    }
    sound(None, &mut cx);
    assert!(fake.log.borrow().iter().any(|l| l.starts_with("preview stop")));
    assert!(model.borrow().settings.announcer_params("mine").is_empty(), "nothing stored");
    // No such parameter, or not an announcer's: no sound.
    assert!(!super::options_sounds::param_has_sound(&model.borrow(), "announcer.param.Nope"));
    assert!(!super::options_sounds::param_has_sound(&model.borrow(), "volume"));
    assert!(super::options_sounds::param_scene(&model.borrow(), id, 2).is_none());
}

/// Round BP: an announcer's Language row where the pack says song
/// select's intro in each of its languages (the built-in one's two
/// voices): each choice's tile the spectrum of the line said in that
/// tile's language, Same as game language and Mixed as the pool resolves
/// them, the focused one live and heard; nothing stored; the card its
/// choice's still. A pack whose intro one language lacks keeps tiles of
/// words, silent.
#[test]
fn an_announcers_language_says_its_line_in_each_language() {
    use super::chooser::{Liveness, Picture};
    use super::options_model::ANNOUNCER_LANGUAGE;
    use crate::state::settings::{ParamValue, Values};
    use ddi_library::announcer::Kept;
    use ddi_library::announcer::pool::{LANGUAGE, MIXED};
    storage::install(Rc::new(MemoryStore::default()));
    assert!(ddi_l10n::set_language("en"));
    // The built-in pack as the shells keep it, its intro in both voices;
    // a second whose Japanese voice has no intro.
    let pack = |name: &str, intro: &[&str]| {
        let mut kept = Kept {
            name: name.into(),
            bundled: true,
            ini: Some(include_str!("../../../../assets/announcers/Clank/announcer.ini").into()),
            ..Default::default()
        };
        for lang in ["en", "ja"] {
            let lines = kept.voices.entry(lang.into()).or_default();
            lines.insert("gameplay ready".into(), vec![format!("{lang}/gameplay ready/r.mp3").into()]);
            if intro.contains(&lang) {
                lines.insert("select music intro".into(), vec![format!("{lang}/select music intro/a.mp3").into()]);
            }
        }
        kept
    };
    let (clank, half) = (pack("Clank", &["en", "ja"]), pack("Half", &["en"]));
    let mut m = OptionsModel::new(
        Settings {
            level: Level::Advanced,
            ..Settings::default()
        },
        World::default(),
    );
    m.set_announcers_kept(&[clank.clone(), half.clone()], false);
    let key = clank.key();
    m.settings.announcer = Some(key.clone());
    let d = m.data_at(Level::Advanced);
    let row = d.sections.iter().flat_map(|s| &s.options).find(|o| o.id == ANNOUNCER_LANGUAGE).expect("the row").clone();
    let n = row.values().len();
    assert_eq!(n, 4, "{:?}", row.values());
    let Some(super::options_choosers::Entry::Tiles(spec)) = super::options_choosers::entry(&m, ANNOUNCER_LANGUAGE) else {
        panic!("Language's chooser");
    };
    assert_eq!(spec.live, Liveness::Focused);
    assert_eq!(spec.tiles.len(), n);
    assert!(spec.tiles.iter().all(|t| matches!(t.picture, Picture::Moving(_))));
    assert_eq!(spec.tiles.iter().map(|t| t.label.clone()).collect::<Vec<_>>(), row.values());
    let Some(super::options::CardPicture::Tile(tile, _)) =
        super::options_choosers::card(&m, ANNOUNCER_LANGUAGE, &d.sections)
    else {
        panic!("Language's card");
    };
    assert_eq!(tile.value, row.index);
    // Each tile's sound: the mix, the line said with that choice.
    let fake = Rc::new(Fake::default());
    let platform: Rc<dyn OptionsPlatform> = fake.clone();
    let model = Rc::new(RefCell::new(m));
    let sound = options_shell::tile_sound(&model, &platform, ANNOUNCER_LANGUAGE).expect("Language's tiles sound");
    let mut cx = Cx::new(
        false,
        ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
        0.0,
        0.0,
        None,
        Rc::default(),
    );
    let labels = row.values();
    let mut said = Vec::new();
    for (value, label) in labels.iter().enumerate() {
        fake.log.borrow_mut().clear();
        sound(Some((ANNOUNCER_LANGUAGE, value)), &mut cx);
        let log = fake.log.borrow().clone();
        let name = super::options_sounds::param_scene_name(value);
        assert!(log[0].starts_with(&format!("preview {name} ")), "{log:?}");
        let values = model.borrow().announcer_values_with(ANNOUNCER_LANGUAGE, value).expect("its values");
        assert_eq!(log[1], format!("voice {values:?}"), "{log:?}");
        // The take the pool gives that choice, the game in English.
        let take = clank.resolve(&values, "en").sample(0).map(|f| f.as_str().to_string()).expect("a take");
        said.push((label.clone(), values.get(LANGUAGE).cloned(), take));
    }
    let text = |v: &str| Some(ParamValue::Text(v.into()));
    let intro = |lang: &str| format!("{lang}/select music intro/a.mp3");
    // Same as game language: nothing kept, English's take; each language
    // its own; Mixed either.
    assert_eq!(said[0].1, None);
    assert_eq!(said[0].2, intro("en"));
    for (label, value, take) in &said[1..n - 1] {
        let lang = if label == "English" { "en" } else { "ja" };
        assert_eq!(*value, text(lang), "{label}");
        assert_eq!(*take, intro(lang), "{label}");
    }
    assert_eq!(said[n - 1].1, text(MIXED));
    assert!([intro("en"), intro("ja")].contains(&said[n - 1].2), "{:?}", said[n - 1]);
    // Same as game language in Japanese: the Japanese voice.
    assert_eq!(clank.resolve(&Values::new(), "ja").sample(0).map(|f| f.as_str()), Some(intro("ja").as_str()));
    sound(None, &mut cx);
    assert!(fake.log.borrow().iter().any(|l| l.starts_with("preview stop")));
    assert!(model.borrow().settings.announcer_params(&key).is_empty(), "nothing stored");
    assert!(model.borrow().announcer_values_with(ANNOUNCER_LANGUAGE, n).is_none());
    // A pack whose Japanese voice lacks the intro: words, no sound.
    model.borrow_mut().settings.announcer = Some(half.key());
    let m = model.borrow();
    assert!(!super::options_sounds::param_has_sound(&m, ANNOUNCER_LANGUAGE));
    let Some(super::options_choosers::Entry::Tiles(spec)) = super::options_choosers::entry(&m, ANNOUNCER_LANGUAGE) else {
        panic!("Language's chooser");
    };
    assert!(spec.tiles.iter().all(|t| !matches!(t.picture, Picture::Moving(_))));
}

/// Settings opened in a room makes its rows again only where This room's
/// rows changed: the room's version moving with the rows the same (as a
/// download's percents move it) builds nothing and sets nothing.
#[test]
fn settings_in_a_room_makes_its_rows_again_only_when_they_change() {
    use super::options::DATA_SET;
    use super::options_model::DATA_BUILT;
    use super::test_kit::{Orders, env, harness, shell, top};

    storage::install(Rc::new(MemoryStore::default()));
    let env = env();
    let room = crate::state::room::RoomClient::shared(0, 1);
    room.borrow_mut().set_rules_seen(true);
    let mut h = harness();
    let songs = super::room_tests::songs_of(&["Alpha One"]);
    h.push(
        super::sample::room_select(&env, room.clone(), songs)
            .with_room(room.clone(), shell(&room, &Orders::default())),
    );
    h.run(0.5);
    h.tap(PointerKind::Mouse, super::select::ROOM_SETTINGS);
    h.run(0.6);
    assert_eq!(top(&h), "options");
    assert_eq!(env.state.borrow().section, super::options_room::SECTION);
    let rows = env.state.borrow().option_rows.clone();
    DATA_BUILT.set(0);
    DATA_SET.set(0);
    let version = room.borrow().version();
    for i in 0..100 {
        room.borrow_mut().set_own_name(Some(format!("Player {i}")));
        h.run(0.02);
    }
    assert_eq!(room.borrow().version(), version + 100);
    assert_eq!(env.state.borrow().option_rows, rows);
    // Once, the first time (nothing made for the screen by This room
    // yet); 100 each before round S4C.
    assert_eq!((DATA_BUILT.get(), DATA_SET.get()), (1, 1));
}

/// A chooser's tile previews its value on one copy of the settings and
/// the world; a phrase's tiles each value once.
#[test]
fn a_chooser_tile_copies_the_settings_once() {
    use super::options_model::{MODELS_COPIED, WORLD_COPIES};
    fn counted(act: impl FnOnce()) -> (usize, usize) {
        WORLD_COPIES.set(0);
        MODELS_COPIED.set(0);
        act();
        (WORLD_COPIES.get(), MODELS_COPIED.get())
    }
    let m = OptionsModel::new(Settings::default(), World::default());
    let one = counted(|| {
        let _ = m.preview_settings_with("reverse", 1);
    });
    let previewer = counted(|| {
        let at = m.previewer();
        let _ = (at("reverse", 0), at("reverse", 1));
    });
    let spec = super::options_choosers::spec(&m, "at_once");
    let n = spec.expect("a phrase").tiles.len();
    let phrase = counted(|| {
        let _ = super::options_choosers::spec(&m, "at_once");
    });
    // (World copies, model copies): before round S4C a tile copied the
    // world twice (and the settings four times), a previewer's call as
    // now, and a phrase's three tiles each value twice: (12, 6).
    assert_eq!(n, 3);
    assert_eq!((one, previewer, phrase), ((1, 1), (3, 2), (3, 3)));
}

/// A card's picture is its row's current choice alone: one minus or
/// plus, and one step of a slider's drag, make each card's one tile, and
/// hand the pictures no copy of every row.
#[test]
fn a_card_picture_makes_one_tile() {
    use super::options_choosers::{ROWS_CLONED, TILES_MADE};
    use super::options_model::MODELS_COPIED;
    fn counted(r: &mut Rig, act: impl FnOnce(&mut Rig)) -> (usize, usize, usize) {
        TILES_MADE.set(0);
        MODELS_COPIED.set(0);
        ROWS_CLONED.set(0);
        act(r);
        (TILES_MADE.get(), MODELS_COPIED.get(), ROWS_CLONED.get())
    }
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.step(1);
    let gameplay = counted(&mut r, |r| r.step(-1));
    r.section("Look");
    r.row("bg_brightness");
    r.step(1);
    let look = counted(&mut r, |r| r.step(-1));
    r.section("Sound");
    r.row("volume");
    r.h.run(0.3);
    let track = (0..12)
        .find_map(|i| r.h.ui.bounds(&format!("Option{i}.Track")))
        .expect("the slider's track");
    let y = (track[1] + track[3]) / 2.0;
    let (from, to) = ([track[0] + 2.0, y], [(track[0] + track[2]) / 2.0, y + 40.0]);
    let step = |r: &mut Rig, i: usize| {
        let t = i as f32 / 6.0;
        r.h.frame(0.05);
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let at = [from[0] + dx * t, from[1] + dy * t];
        r.h.pointer(1, PointerKind::Touch, PointerPhase::Move, at);
    };
    r.h.pointer(1, PointerKind::Touch, PointerPhase::Down, from);
    for i in 1..=3 {
        step(&mut r, i);
    }
    let drag = counted(&mut r, |r| step(r, 4));
    r.h.pointer(1, PointerKind::Touch, PointerPhase::Up, to);
    // (Tiles made, model copies, rows copied). Before round S4C: every
    // card's chooser made whole for one tile, and a copy of every row,
    // ((52, 63, 127), (69, 67, 127), (11, 12, 127)). A phrase still
    // previews each value (its outline needs every cut), an Explained
    // row its sentences and its windows' widest.
    // Round PX-B: the home's tiles draw their own pictures, fewer rows'
    // cards made for them. Round PX-A: a switch a scene draws makes its
    // side's tile (one, and a copy of the model for its settings) where
    // it drew a drawing. ((14, 42, 33), (17, 17, 47), (4, 5, 19)) before
    // the two. Round PX-C: Look's hand and background rows scenes too,
    // (27, 26, 39) in Look before it. Round PX-E: the home's Gameplay
    // and Battle tiles are the game's stills, no Reverse card made for
    // them (two fewer everywhere). Round PX-H: Opponents' fields (shown
    // in Look too) a stage the game plays, its tiles each value's
    // settings (one more model copy in Look, 29 before). Round PX-L: the
    // home's General tile draws the cursor chosen by itself, no Cursor
    // card's tile made for it (one fewer everywhere,
    // ((18, 55, 23), (30, 30, 37), (4, 6, 9)) before). Round SE:
    // Gameplay's Song ending (its card's diagram a tile) and its fade's
    // dial, ((17, 54, 22), …) before. Round S10: Sound's Announcer
    // lines, one more row copied in the drag there, (3, 5, 8) before.
    let made = (gameplay, look, drag);
    assert_eq!(made, ((18, 55, 24), (29, 29, 36), (3, 5, 9)));
}

/// Start countdown's picture cuts no word and no control at any size it
/// is drawn at (round PX-I, again): its card in Songs and in Gameplay's
/// "From other sections", and its dial, on a 1280×720, a 1688×780 and a
/// 780×1688 screen, in English and Japanese; judged from the parts'
/// rects, its text measured as the picture measures it before the
/// painter (`options_countdown::cuts_at`).
#[test]
fn start_countdown_s_picture_cuts_no_word_at_any_size() {
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        let mut seen = Vec::new();
        for size in [[1280.0, 720.0], [1688.0, 780.0], [780.0, 1688.0]] {
            let mut r = rig(size, DESIGN);
            super::options_countdown::drawn_sizes();
            for section in ["Gameplay", "Songs"] {
                r.section(section);
                r.row("start_countdown");
                r.h.run(0.3);
            }
            r.h.key("Enter", "Enter");
            r.h.run(0.3);
            assert_eq!(dial(&r).expect("its dial").row, "start_countdown");
            let sizes = super::options_countdown::drawn_sizes();
            assert!(sizes.iter().any(|s| s[0] > s[1]), "{lang} {size:?}: no dial in {sizes:?}");
            assert!(sizes.iter().any(|s| s[0] < s[1]), "{lang} {size:?}: no card in {sizes:?}");
            let mut cx = Cx::new(
                false,
                ddi_actor::screen::Viewport::new(DESIGN, DESIGN, 1.0),
                0.0,
                0.0,
                None,
                Rc::default(),
            );
            for s in sizes {
                let cuts = super::options_countdown::cuts_at(&r.env, s, &mut cx);
                assert!(cuts.is_empty(), "{lang} {size:?}, a picture {s:?}: {cuts:#?}");
                seen.push(s);
            }
        }
        if std::env::var_os("DDI_COUNTDOWN_SHARES").is_some() {
            eprintln!("{lang}: drawn at {seen:?}");
        }
    }
    assert!(ddi_l10n::set_language("en"));
}

/// A live dial's drawing is made once a value: Start countdown's, moving,
/// is not made again each frame.
#[test]
fn a_live_dial_makes_its_drawing_once_a_value() {
    use super::options_model::MODELS_COPIED;
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Songs");
    r.row("start_countdown");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let d = dial(&r).expect("Start countdown's dial");
    assert_eq!(d.row, "start_countdown");
    assert_eq!(d.picture, "drawn");
    assert!(d.live, "{d:?}");
    MODELS_COPIED.set(0);
    for _ in 0..30 {
        r.h.frame(1.0 / 60.0);
    }
    let frames = MODELS_COPIED.get();
    r.h.key("ArrowRight", "ArrowRight");
    MODELS_COPIED.set(0);
    for _ in 0..30 {
        r.h.frame(1.0 / 60.0);
    }
    let after_a_step = MODELS_COPIED.get();
    // Model copies over 30 frames, then 30 more after a step (the step's
    // own drawing made as it is pressed): (30, 30) before round S4C.
    assert_eq!((frames, after_a_step), (0, 0));
}

/// The find field folds each setting's names once, as its index is made,
/// not again at each key; the index is made without the rows shown.
#[test]
fn the_find_field_folds_its_names_once() {
    use super::options_model::SECTIONS_BUILT;
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    r.h.key("Slash", "/");
    FOLDS.set(0);
    SECTIONS_BUILT.set(0);
    r.h.sync("r", [1, 1], None);
    r.h.run(0.05);
    let first = (FOLDS.get(), SECTIONS_BUILT.get());
    let mut keys = Vec::new();
    for (k, text) in ["re", "rev", "reve"].into_iter().enumerate() {
        FOLDS.set(0);
        r.h.sync(text, [k + 2, k + 2], None);
        r.h.run(0.05);
        keys.push(FOLDS.get());
    }
    assert_eq!(r.state.borrow().found, ["Gameplay/reverse"]);
    // (Texts folded, every row made) for the first key, which makes the
    // index, then texts folded a key: before round S4C ((392, 5), [578,
    // 602, 602]), every name folded again at each key and the rows shown
    // made once more for the index. Round PC: a controller's card is
    // named (its short name), one text more. Round SE: Song ending and
    // its fade, their group's name and words (606 before). Round S10:
    // Announcer lines, its name and its four values (616 before). Round
    // RT: Stage results, its name, description and two values (621
    // before). Troubleshooting's Diagnostics row: five texts more (626
    // before).
    assert_eq!((first, keys), ((631, 4), vec![1, 1, 1]));
}

/// Settings' cards lay their bands out once an arrow less (the state's
/// columns read without laying them out), and copy no still's name a
/// frame when none came.
#[test]
fn the_cards_lay_out_and_copy_only_what_they_use() {
    use super::options::cards::{GRIDS_LAID, SOURCES_COPIED};
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Look");
    r.h.run(0.3);
    GRIDS_LAID.set(0);
    r.h.key("ArrowRight", "ArrowRight");
    let arrow = GRIDS_LAID.get();
    SOURCES_COPIED.set(0);
    for _ in 0..10 {
        r.h.frame(1.0 / 60.0);
    }
    let frames = SOURCES_COPIED.get();
    // Before round S4C (4, 70): the state's columns laid every band out,
    // and each frame copied the name of each of Look's 7 stills asked.
    assert_eq!((arrow, frames), (3, 0));
}

/// A known device's Forget is in its offset's dial (round PX-D): no card
/// of its own; the dial's button, reached from the track by Up, forgets
/// the device (its row gone, the other kept), the dial closed; Back
/// forgets nothing.
#[test]
fn a_known_devices_dial_forgets_it() {
    use crate::state::settings::OffsetProfile;
    let known = |id: &str| OffsetProfile {
        id: id.into(),
        label: id.into(),
        facts: Some(ddi_platform::DeviceFacts::Described(id.into())),
        offset: 0.012,
        calibrated: true,
        asked: None,
        last_seen: 0.0,
    };
    let settings = Settings {
        level: Level::Advanced,
        audio_profiles: vec![known("audio:a")],
        display_profiles: vec![known("display:a")],
        ..Settings::default()
    };
    let mut r = rig_stored([1280.0, 720.0], DESIGN, settings, None);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    r.section("Sound");
    let rows = r.state.borrow().option_rows.clone();
    assert!(rows.iter().any(|id| id == "profile.audio.0"), "{rows:?}");
    assert!(!rows.iter().any(|id| id.starts_with("forget.")), "{rows:?}");
    // Back: nothing forgotten.
    r.row("profile.audio.0");
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    assert!(dial(&r).is_some());
    assert!(r.h.ui.visible_bounds("Action").is_some(), "its Forget shows");
    r.h.key("Escape", "Escape");
    r.h.run(0.3);
    assert!(dial(&r).is_none());
    assert_eq!(r.model.borrow().settings.audio_profiles.len(), 1);
    // Up from the track to Forget, then Enter.
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    r.h.key("ArrowUp", "ArrowUp");
    assert_eq!(r.h.ui.focused(), Some("Action"));
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert!(dial(&r).is_none(), "closed");
    let m = r.model.borrow();
    assert!(m.settings.audio_profiles.is_empty());
    assert_eq!(m.settings.display_profiles.len(), 1);
    drop(m);
    assert!(!r.state.borrow().option_rows.iter().any(|id| id == "profile.audio.0"));
    assert!(r.state.borrow().option_rows.iter().any(|id| id == "profile.display.0"));
}

/// The sound output and the display in use say so on their cards, the
/// output found as a play finds its offset (its latency a step away is
/// still it, the same device at another latency is not); one with no
/// offset of its own yet is said on the default's card, which it plays
/// on; where the shell does not know, the one seen last says that.
#[test]
fn the_devices_in_use_are_marked_among_the_known() {
    use crate::screens::calibration::{InUse, set_in_use};
    use crate::state::settings::OffsetProfile;
    let known = |id: &str, calibrated: bool, last_seen: f64| OffsetProfile {
        id: id.into(),
        label: id.into(),
        facts: None,
        offset: 0.012,
        calibrated,
        asked: None,
        last_seen,
    };
    let settings = Settings {
        level: Level::Advanced,
        audio_profiles: vec![
            known("audio:CoreAudio:Speakers:48000:15", true, 3.0),
            known("audio:CoreAudio:Speakers:48000:60", false, 2.0),
            known("audio:CoreAudio:Headphones:48000:15", true, 1.0),
        ],
        display_profiles: vec![known("display:a", true, 1.0), known("display:b", false, 2.0)],
        ..Settings::default()
    };
    let model = OptionsModel::new(settings, World::default());
    let notes = |audio: Option<&str>, display: Option<&str>| {
        set_in_use(InUse {
            audio: audio.map(String::from),
            display: display.map(String::from),
        });
        let data = model.data_at(Level::Advanced);
        let row = |id: &str| {
            let o = data
                .sections
                .iter()
                .flat_map(|s| &s.options)
                .find(|o| o.is_home(id))
                .unwrap_or_else(|| panic!("no {id}"));
            format!("{}{}", if o.current { "*" } else { "" }, o.note)
        };
        [
            "audio_offset",
            "profile.audio.0",
            "profile.audio.1",
            "profile.audio.2",
            "visual_offset",
            "profile.display.0",
            "profile.display.1",
        ]
        .map(row)
    };
    // The same speakers at another latency: the second, not the first.
    assert_eq!(
        notes(Some("audio:CoreAudio:Speakers:48000:55"), Some("display:a")),
        [
            "",
            "calibrated",
            "*In use now · default",
            "calibrated",
            "",
            "*In use now · calibrated",
            "default"
        ]
    );
    // Both new: the defaults' cards.
    assert_eq!(
        notes(Some("audio:CoreAudio:TV:48000:15"), Some("display:c")),
        [
            "*In use now (new output)",
            "calibrated",
            "default",
            "calibrated",
            "*In use now (new display)",
            "calibrated",
            "default"
        ]
    );
    // Not known: the last used, not said to be in use.
    assert_eq!(
        notes(None, None),
        [
            "",
            "Used last · calibrated",
            "default",
            "calibrated",
            "",
            "calibrated",
            "Used last · default"
        ]
    );
}

/// An output's unreported twin, which holds the sound check's mark alone
/// (`crate::state::sound_check`), is no device of the list, nor of
/// calibration's page and the default's Forget; it is one while it is the
/// one in use, and an output that never says a delay is one like any other.
#[test]
fn an_outputs_unreported_twin_is_not_listed() {
    use crate::screens::calibration::{InUse, doc, set_in_use};
    use crate::state::settings::OffsetProfile;
    use crate::state::sound_check::Asked;
    let known = |id: &str, asked: Option<Asked>, calibrated: bool| OffsetProfile {
        id: id.into(),
        label: id.into(),
        facts: None,
        offset: 0.0,
        calibrated,
        asked,
        last_seen: 0.0,
    };
    let twin = known("audio:CoreAudio:Headset:44100:0", Some(Asked::Set), false);
    let settings = Settings {
        level: Level::Advanced,
        audio_profiles: vec![
            twin.clone(),
            known("audio:CoreAudio:Headset:44100:205", Some(Asked::Set), true),
            // Asked about as it says nothing, ever.
            known("audio:CoreAudio:Odd:44100:0", Some(Asked::Fine), false),
            // Only seen, with no check.
            known("audio:CoreAudio:Speakers:44100:0", None, false),
            known("audio:CoreAudio:Speakers:44100:60", Some(Asked::Fine), false),
            // Calibrated as it said nothing.
            known("audio:CoreAudio:TV:44100:0", Some(Asked::Set), true),
            known("audio:CoreAudio:TV:44100:60", Some(Asked::Set), true),
        ],
        ..Settings::default()
    };
    let listed = |settings: &Settings| {
        let data = OptionsModel::new(settings.clone(), World::default()).data_at(Level::Advanced);
        (data.sections.iter().flat_map(|s| &s.options))
            .filter(|o| o.id.starts_with("profile.audio."))
            .map(|o| (o.id["profile.audio.".len()..].parse().expect("a place"), o.current))
            .collect::<std::collections::BTreeMap<usize, bool>>()
    };
    let places = |on: Option<usize>, all: std::ops::Range<usize>| {
        all.map(|i| (i, on == Some(i))).collect::<std::collections::BTreeMap<usize, bool>>()
    };
    set_in_use(InUse::default());
    assert_eq!(listed(&settings), places(None, 1..7));
    set_in_use(InUse {
        audio: Some(twin.id.clone()),
        display: None,
    });
    assert_eq!(listed(&settings), places(Some(0), 0..7));
    set_in_use(InUse::default());
    // Calibration's page, at Advanced.
    let lines = |s: &Settings| {
        let doc = ddi_l10n::at_level(true, || doc(s, 250.0, &[], &InUse::default()));
        let text = format!("{:?}", doc.blocks);
        text.matches("Audio: Headset").count()
    };
    assert_eq!(lines(&settings), 1);
    // The output it is of forgotten: a device like any other, to forget too.
    let mut alone = settings;
    alone.audio_profiles.truncate(1);
    assert_eq!((listed(&alone), lines(&alone)), (places(None, 0..1), 1));
}

/// A device's Forget forgets it whole: the profiles that are no device of
/// their own beside it go with it, or its card would only change to one of
/// theirs, with its offset; another device's stay.
#[test]
fn a_device_s_forget_takes_its_twins() {
    use crate::screens::calibration::{InUse, set_in_use};
    use crate::state::settings::OffsetProfile;
    use crate::state::sound_check::Asked;
    let known = |id: &str, offset: f64, calibrated: bool| OffsetProfile {
        id: id.into(),
        label: id.into(),
        facts: None,
        offset,
        calibrated,
        asked: Some(Asked::Set),
        last_seen: 0.0,
    };
    let settings = Settings {
        level: Level::Advanced,
        audio_profiles: vec![
            known("audio:CoreAudio:Headset:44100:0", 0.15, false),
            known("audio:CoreAudio:Headset:44100:215", 0.15, false),
            known("audio:CoreAudio:Headset:44100:185", 0.15, true),
            known("audio:CoreAudio:Headset:44100:200", 0.15, false),
            known("audio:CoreAudio:Odd:44100:0", 0.1, false),
            known("audio:CoreAudio:Odd:44100:90", 0.1, true),
        ],
        ..Settings::default()
    };
    set_in_use(InUse::default());
    let mut model = OptionsModel::new(settings, World::default());
    let listed = |model: &OptionsModel| {
        let data = model.data_at(Level::Advanced);
        (data.sections.iter().flat_map(|s| &s.options))
            .filter(|o| o.id.starts_with("profile.audio."))
            .map(|o| o.id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(listed(&model), ["profile.audio.2", "profile.audio.5"]);
    model.action("forget.audio.2", 0);
    let left: Vec<_> = (model.settings.audio_profiles.iter())
        .map(|p| p.id.as_str())
        .collect();
    let odd = ["audio:CoreAudio:Odd:44100:0", "audio:CoreAudio:Odd:44100:90"];
    assert_eq!(left, odd);
    assert_eq!(listed(&model).len(), 1);
}

/// Calibration's Reset takes every mark: the twin goes, or it would be a
/// second device by it, and the others stay as not calibrated.
#[test]
fn after_calibrations_reset_an_output_is_one_device() {
    use crate::screens::calibration::{InUse, doc, reset, set_in_use};
    use crate::state::settings::OffsetProfile;
    use crate::state::sound_check::Asked;
    let known = |id: &str, calibrated: bool| OffsetProfile {
        id: id.into(),
        label: id.into(),
        facts: None,
        offset: 0.15,
        calibrated,
        asked: Some(Asked::Set),
        last_seen: 0.0,
    };
    let mut settings = Settings {
        level: Level::Advanced,
        audio_profiles: vec![
            known("audio:CoreAudio:Headset:44100:0", false),
            known("audio:CoreAudio:Headset:44100:205", true),
            // One that never says a delay.
            known("audio:CoreAudio:Odd:44100:0", true),
        ],
        ..Settings::default()
    };
    set_in_use(InUse::default());
    reset(&mut settings);
    let left: Vec<_> = (settings.audio_profiles.iter())
        .map(|p| (p.id.as_str(), p.offset, p.calibrated, p.asked))
        .collect();
    let reset_one = |id| (id, 0.0, false, None);
    assert_eq!(
        left,
        [
            reset_one("audio:CoreAudio:Headset:44100:205"),
            reset_one("audio:CoreAudio:Odd:44100:0"),
        ]
    );
    let doc = ddi_l10n::at_level(true, || doc(&settings, 250.0, &[], &InUse::default()));
    let text = format!("{:?}", doc.blocks);
    assert_eq!(text.matches("Audio: Headset").count(), 1, "{text}");
    let model = OptionsModel::new(settings, World::default());
    let rows = model.data_at(Level::Advanced);
    let listed = (rows.sections.iter().flat_map(|s| &s.options))
        .filter(|o| o.id.starts_with("profile.audio."))
        .count();
    assert_eq!(listed, 2);
    let forget = super::options_dials::spec(&model, "audio_offset").and_then(|d| d.action);
    let two = ddi_l10n::msg::options::offset_forget_audio_description(2.0);
    assert_eq!(forget.expect("devices to forget").line, String::from(two));
}

/// A default offset's dial has Forget (round PX-J) where the game knows
/// devices of its kind: every one of them forgotten, so that each plays
/// on the default, the devices of the other kind and the defaults kept,
/// the default's value unchanged; Back forgets nothing; with none known,
/// no Forget.
#[test]
fn a_default_offsets_dial_forgets_the_devices_of_its_kind() {
    use crate::state::settings::OffsetProfile;
    let known = |id: &str| OffsetProfile {
        id: id.into(),
        label: id.into(),
        facts: Some(ddi_platform::DeviceFacts::Described(id.into())),
        offset: 0.012,
        calibrated: true,
        asked: None,
        last_seen: 0.0,
    };
    for (row, kind) in [("audio_offset", "audio"), ("visual_offset", "display")] {
        let settings = Settings {
            level: Level::Advanced,
            audio_profiles: vec![known("audio:a"), known("audio:b")],
            display_profiles: vec![known("display:a"), known("display:b")],
            audio_offset: 0.02,
            visual_offset: -0.01,
            ..Settings::default()
        };
        let mut r = rig_stored([1280.0, 720.0], DESIGN, settings, None);
        r.h.key("Enter", "Enter");
        r.h.run(0.3);
        r.section("Sound");
        r.row(row);
        r.h.key("Enter", "Enter");
        r.h.run(0.2);
        assert!(dial(&r).is_some(), "{row}");
        assert!(r.h.ui.visible_bounds("Action").is_some(), "{row}: its Forget shows");
        let line = r.h.texts().join(" ");
        let devices = if kind == "audio" { "2 sound outputs" } else { "2 displays" };
        assert!(line.contains(devices), "{row}: {line}");
        // Back: nothing forgotten.
        r.h.key("Escape", "Escape");
        r.h.run(0.3);
        assert!(dial(&r).is_none());
        assert_eq!(r.model.borrow().settings.audio_profiles.len(), 2);
        assert_eq!(r.model.borrow().settings.display_profiles.len(), 2);
        // Up from the track to Forget, then Enter.
        r.h.key("Enter", "Enter");
        r.h.run(0.2);
        r.h.key("ArrowUp", "ArrowUp");
        assert_eq!(r.h.ui.focused(), Some("Action"));
        r.h.key("Enter", "Enter");
        r.h.run(0.3);
        assert!(dial(&r).is_none(), "{row}: closed");
        let m = r.model.borrow();
        let (gone, kept) = if kind == "audio" {
            (&m.settings.audio_profiles, &m.settings.display_profiles)
        } else {
            (&m.settings.display_profiles, &m.settings.audio_profiles)
        };
        assert!(gone.is_empty(), "{row}");
        assert_eq!(kept.len(), 2, "{row}: the other kind kept");
        assert_eq!((m.settings.audio_offset, m.settings.visual_offset), (0.02, -0.01));
        drop(m);
        assert_eq!(Settings::load().audio_profiles.is_empty(), kind == "audio", "{row}: saved");
        let rows = r.state.borrow().option_rows.clone();
        assert!(!rows.iter().any(|id| id.starts_with(&format!("profile.{kind}."))), "{rows:?}");
        // Opened again: nothing left to forget.
        r.row(row);
        r.h.key("Enter", "Enter");
        r.h.run(0.2);
        assert!(dial(&r).is_some());
        assert!(r.h.ui.visible_bounds("Action").is_none(), "{row}: none known, no Forget");
    }
}

/// A chooser's strips start under its lead, however many lines it takes
/// (round PX-G): each strip's heading whole below the lead's last line,
/// at 1280×720, narrower, and in `qps-ploc` (longer words, more lines),
/// for choosers of several strips and of one.
#[test]
fn a_choosers_strips_start_under_its_lead() {
    for lang in ["en", "qps-ploc"] {
        assert!(ddi_l10n::set_language(lang));
        for size in [[1280.0, 720.0], [960.0, 600.0], [800.0, 720.0]] {
            for (section, row) in [
                ("Controls", "touch_controls"),
                ("Controls", "touch_size"),
                ("Look", "bg_brightness"),
                ("Look", "noteskin"),
            ] {
                let mut r = rig(size, DESIGN);
                r.section(section);
                r.row(row);
                r.h.key("Enter", "Enter");
                r.h.run(0.2);
                assert!(chooser(&r).is_some(), "{lang} {size:?} {row}");
                let at = |n: &str| r.h.ui.bounds(n);
                let lead = (0..6).filter_map(|i| at(&format!("Lead{i}"))).map(|b| b[3]).fold(0.0, f32::max);
                let clip = at("GridClip").expect("the grid");
                // The grid's band (its focus ring's room too) under the lead.
                assert!(clip[1] >= lead, "{lang} {size:?} {row}: grid {clip:?} under the lead's {lead}");
                for g in 0..4 {
                    let Some(h) = at(&format!("Heading{g}")) else {
                        continue;
                    };
                    // Shown whole, or scrolled out of the clip whole (none of it in
                    // the focus ring's band over the grid).
                    let shown = h[1] >= clip[1] + 8.0 && h[1] >= lead;
                    let gone = h[3] <= clip[1] || h[1] >= clip[3];
                    assert!(shown || gone, "{lang} {size:?} {row}: heading {g} {h:?}, grid {clip:?}, lead {lead}");
                }
                // The focused tile's row shows with its heading: the first
                // heading whole where the first strip is focused.
                if chooser(&r).unwrap().focus == 0 && at("Heading0").is_some() {
                    let h = at("Heading0").unwrap();
                    assert!(h[1] >= clip[1] + 8.0, "{lang} {size:?} {row}: {h:?} {clip:?}");
                }
            }
        }
    }
    assert!(ddi_l10n::set_language("en"));
}

/// Round PX-J's drawings: side `on` of row `id`'s On/Off picture, `size`
/// large, on the web's or the desktop's wording, as its text (the actor's
/// whole tree, written out).
fn side_drawn(id: &str, on: bool, size: [f32; 2], platform: super::data::Platform) -> String {
    let mut env = Env::new(Rc::new(Plain), Rc::new(|s: &str| s.to_string()));
    env.platform = platform;
    let art = super::options_cards_art::switch(id, true).expect("its drawing");
    let draw = super::options_cards_art::side(art, on).expect("drawn");
    let mut cx = Cx::new(
        false,
        ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
        0.0,
        0.0,
        None,
        Rc::default(),
    );
    format!("{:?}", draw(&env, size, &mut cx))
}

/// The words a drawing written out by [`side_drawn`] says, one run after
/// another.
fn words_of(drawn: &str) -> String {
    drawn
        .split("text: \"")
        .skip(1)
        .filter_map(|t| t.split('"').next())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Joining during a match (round PX-J): the room's players panel, the
/// newcomer's row outlined and their pop-over saying "Next song" On,
/// "Next match" Off; the others playing; a drawing of two sides (Off not
/// struck through).
#[test]
fn joining_during_a_match_shows_the_newcomer_in_the_players_panel() {
    assert!(ddi_l10n::set_language("en"));
    let on = side_drawn("rule.mid_match", true, [340.0, 400.0], super::data::Platform::Web);
    let off = side_drawn("rule.mid_match", false, [340.0, 400.0], super::data::Platform::Web);
    for (side, text, other) in [(&on, "Next song", "Next match"), (&off, "Next match", "Next song")] {
        assert!(side.contains(text), "{text}");
        assert!(!side.contains(other), "{other}");
        assert!(side.contains("Newcomer") && side.contains("Players.Popover"));
        assert!(side.contains("Players3.Icon") && side.contains("Players0.Place"));
        assert!(!side.contains("Strike"), "two sides: Off drawn as itself");
    }
    // This room's row and When you host's alike.
    assert!(super::options_cards_art::switch("room.mid_match", true).is_some_and(|a| a.sides));
    assert!(super::options_cards_art::switch("host.mid_match", true).is_some_and(|a| a.sides));
}

/// Send usage statistics (rounds PX-J and PX-L): the slip of what is
/// sent, under the privacy note's heading, the shell's own list, each
/// thing with the values it can take (the web's touch screen, the app's
/// graphics), those a reconnect adds under a line of their own, ending in
/// the note's "never a name"; On the slip going up into the cloud, Off
/// the slip alone and faded, no cloud and nothing struck. Small (a card),
/// bars in the words' place.
#[test]
fn usage_statistics_shows_the_slip_of_what_is_sent() {
    use super::data::Platform;
    assert!(ddi_l10n::set_language("en"));
    let web = side_drawn("usage_stats", true, [340.0, 400.0], Platform::Web);
    let desktop = side_drawn("usage_stats", true, [340.0, 400.0], Platform::Desktop);
    assert!(web.contains("What the game sends for the totals"));
    assert!(desktop.contains("What the app sends for the totals"));
    // (A line too long for the slip wraps: its words read as one.)
    let (web_words, desktop_words) = (words_of(&web), words_of(&desktop));
    assert!(web_words.contains("Touch screen (yes, no)") && !desktop_words.contains("Touch screen"));
    assert!(desktop_words.contains("Graphics (Metal, Vulkan, DirectX 12, OpenGL)"), "{desktop_words}");
    assert!(web_words.contains("Graphics (WebGPU, WebGL2)"), "{web_words}");
    assert!(desktop_words.contains("Your OS name (Windows, macOS, Linux)"), "{desktop_words}");
    for side in [&web, &desktop] {
        let words = words_of(side);
        assert!(words.contains("App type (desktop, web)"), "{words}");
        assert!(words.contains(&format!("Game version ({})", env!("CARGO_PKG_VERSION"))), "{words}");
        // What only a reconnect sends, after the line saying so.
        let reconnect = words.find("On a reconnect, about the last one:").expect("the reconnect's line");
        let lasted = words.find("How long it lasted (ranges)").expect("lasted");
        let connections = words.find("Connections and tries").expect("connections");
        assert!(connections < reconnect && reconnect < lasted, "{words}");
        assert!(words.contains("never a name, an account, an address, a room or a song"), "{words}");
        assert!(side.contains("\"Cloud\""), "On: the cloud");
        assert!(!side.contains("Strike"));
    }
    let off = side_drawn("usage_stats", false, [340.0, 400.0], Platform::Web);
    assert!(!off.contains("\"Cloud\""), "Off: no cloud");
    assert!(!off.contains("Strike"), "Off: drawn as itself, nothing struck");
    assert!(words_of(&off).contains("Touch screen (yes, no)"), "Off: the slip alone");
    assert!(super::options_cards_art::switch("usage_stats", true).is_some_and(|a| a.sides));
    let card = side_drawn("usage_stats", true, [66.0, 140.0], Platform::Web);
    assert!(!card.contains("Touch screen (yes"), "a card's lines are bars");
    assert!(card.contains("Item0.0"));
}

/// Show advanced settings (round PX-J): Gameplay's cards as Settings
/// draws them, fewer at Basic (Off) than at Advanced (On), the renamed
/// card outlined in both: Fewer notes, which Advanced calls Notes; its
/// actors named apart and never hit, so the General card drawing it opens
/// its own chooser.
#[test]
fn show_advanced_settings_shows_gameplays_cards_at_each_level() {
    use super::data::Platform;
    assert!(ddi_l10n::set_language("en"));
    let off = side_drawn("show_advanced", false, [340.0, 400.0], Platform::Web);
    let on = side_drawn("show_advanced", true, [340.0, 400.0], Platform::Web);
    let cards = |s: &str| (0..80).filter(|i| s.contains(&format!("\"Level.Option{i}.Plate\""))).count();
    assert!(cards(&off) >= 3 && cards(&on) > cards(&off), "{} {}", cards(&off), cards(&on));
    assert!(off.contains("Renamed") && on.contains("Renamed"));
    assert!(words_of(&off).contains("Fewer notes"), "{}", words_of(&off));
    assert!(words_of(&on).split(' ').any(|w| w == "Notes"), "Advanced's word: {}", words_of(&on));
    assert!(!words_of(&on).contains("Fewer notes"));
    assert!(!off.contains("Strike") && !on.contains("Strike"));
    // In Settings: its card opens its own chooser.
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    r.row("show_advanced");
    r.h.run(0.3);
    let i = r.state.borrow().option_rows.iter().position(|id| id == "show_advanced").unwrap();
    r.h.tap(PointerKind::Mouse, &format!("Option{i}.Hit"));
    r.h.run(0.3);
    let c = chooser(&r).expect("its chooser");
    assert_eq!(c.rows, ["show_advanced"]);
    assert!(r.h.ui.bounds("Level.Option0").is_none(), "nothing of the picture hit or measured");
}

/// Every still Settings asks for in a request: the run's requests from
/// `from` on.
fn stills_from(r: &Rig, from: usize) -> Vec<super::chooser::Still> {
    r.h.requests[from..]
        .iter()
        .filter_map(|q| match q {
            UiRequest::Stills(s) => Some(s.stills.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Round PL: every still Settings asks for (the home's, a section's
/// cards', a chooser's tiles, a dial's picture) is in the list drawn
/// ahead, the very same still (its source, its picture, its size), made
/// before Settings was opened: what was drawn ahead is found kept.
#[test]
fn every_still_settings_asks_for_is_in_the_list_drawn_ahead() {
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    let plan = super::options::ahead::plan(&r.env, &r.model, r.h.ui.viewport(), false);
    let missing = |asked: &[super::chooser::Still]| -> Vec<String> {
        asked
            .iter()
            .filter(|s| {
                let s = super::chooser::Still { live: false, ..(*s).clone() };
                !plan.iter().any(|p| p.still == s)
            })
            .map(|s| s.source.clone())
            .collect()
    };
    r.h.run(1.5);
    let home = stills_from(&r, 0);
    assert!(home.len() >= 3, "the home's stills asked: {}", home.len());
    assert!(missing(&home).is_empty(), "{:?}", missing(&home));
    let tiers = |t: super::options::ahead::Tier| plan.iter().filter(|p| p.tier == t).count();
    let sources: HashSet<&str> = home.iter().map(|s| s.source.as_str()).collect();
    assert_eq!(tiers(super::options::ahead::Tier::Home), sources.len());
    // Into the first section from the home, then along the sections.
    r.h.key("Enter", "Enter");
    r.h.run(0.5);
    for (section, rows) in [("Gameplay", &["speed"][..]), ("Look", &["noteskin", "field_place", "bg_brightness", "opponent_fields"][..])] {
        let from = r.h.requests.len().saturating_sub(4);
        r.section(section);
        r.h.run(0.5);
        let cards = stills_from(&r, from);
        assert!(!cards.is_empty(), "{section}'s cards asked");
        assert!(missing(&cards).is_empty(), "{section}: {:?}", missing(&cards));
        for row in rows {
            r.row(row);
            let from = r.h.requests.len();
            r.h.key("Enter", "Enter");
            r.h.run(0.5);
            let opened = stills_from(&r, from);
            assert!(!opened.is_empty(), "{row}'s chooser or dial asked");
            assert!(missing(&opened).is_empty(), "{row}: {:?}", missing(&opened));
            r.h.key("Escape", "Escape");
            r.h.run(0.5);
        }
    }
}

/// Round TXB2: on a phone, whose home's tiles show no picture, the home
/// asks for the player's skin's still alone, as does the list drawn
/// ahead: the very one Arrows' card shows, so Look's comes no later.
#[test]
fn a_phones_home_asks_for_the_arrows_cards_still_alone() {
    for size in [[390.0, 844.0], [844.0, 390.0]] {
        let mut r = rig_home(size, super::COMPACT, Level::Basic, None);
        let plan = super::options::ahead::plan(&r.env, &r.model, r.h.ui.viewport(), true);
        r.h.run(1.5);
        let mut home = stills_from(&r, 0);
        home.dedup();
        assert_eq!(
            home.len(),
            1,
            "{size:?}: {:?}",
            home.iter().map(|s| &s.source).collect::<Vec<_>>()
        );
        let ahead: Vec<_> = plan
            .iter()
            .filter(|p| p.tier == super::options::ahead::Tier::Home)
            .map(|p| &p.still)
            .collect();
        assert_eq!(ahead, [&home[0]], "{size:?}");
        // Into the first section, then to Look.
        let from = r.h.requests.len();
        r.h.key("Enter", "Enter");
        r.h.run(0.5);
        r.section("Look");
        r.h.run(0.5);
        let look = stills_from(&r, from);
        assert!(
            look.contains(&home[0]),
            "{size:?}: Arrows' card's own: {:?} in {look:?}",
            home[0]
        );
    }
}

/// Round S6B: Settings' frame looks for the flask only where a card
/// shows it (it looked through the whole screen every frame), and moves
/// it there as before.
#[test]
fn the_flask_is_looked_for_only_where_a_card_shows_it() {
    use super::options_flask::{LOOKED, MOVED};
    // Its card shows once the experimental settings were opened.
    let settings = Settings {
        level: Level::Advanced,
        experimental_seen: true,
        ..Settings::default()
    };
    let mut r = rig_stored([1280.0, 720.0], DESIGN, settings, None);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    LOOKED.set(0);
    MOVED.set(0);
    r.h.run(1.0);
    let (looked, moved) = (LOOKED.get(), MOVED.get());
    r.section("General");
    r.row(super::options_levels::EXPERIMENTAL);
    r.h.run(0.5);
    MOVED.set(0);
    r.h.run(1.0);
    let there = MOVED.get();
    println!("in Gameplay: looked {looked}, moved {moved}; in General: moved {there}");
    assert_eq!((looked, moved), (0, 0));
    assert!(there >= 30, "{there}");
}

/// Round S6B: the list drawn ahead makes Settings' rows once for every
/// row's chooser and dial (each made them all again before: 0.6 to 1.4
/// ms a row optimized), its list the same.
#[test]
fn the_list_drawn_ahead_makes_the_rows_a_few_times() {
    use super::options_model::SECTIONS_BUILT;
    let r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    SECTIONS_BUILT.set(0);
    let plan = super::options::ahead::plan(&r.env, &r.model, r.h.ui.viewport(), false);
    let made = SECTIONS_BUILT.get();
    println!("{} stills; every row made {made} times", plan.len());
    assert!(plan.len() > 100, "{}", plan.len());
    assert!(made <= 4, "every row made {made} times");
}

/// Round PL: the screens let drawing ahead go on only once revealed, at
/// rest and a second after the last input, on Settings (or a chooser
/// over it), never under a dialog of another kind; an idle shell with
/// stills to draw ahead is woken when the second has passed.
#[test]
fn drawing_ahead_waits_a_second_after_any_input() {
    let mut r = rig_home([1280.0, 720.0], DESIGN, Level::Advanced, None);
    r.h.run(1.2);
    assert!(r.h.ui.ahead_ok(), "idle on Settings' home");
    // The web calls `reveal` every frame once its loader went: only the
    // first reveal counts as the start of the idle second.
    for _ in 0..3 {
        r.h.ui.reveal();
        r.h.run(0.1);
    }
    assert!(r.h.ui.ahead_ok(), "a reveal of nothing held stops nothing");
    r.h.key("ArrowRight", "ArrowRight");
    assert!(!r.h.ui.ahead_ok(), "stopped by the press");
    r.h.ui.set_ahead_wanted(true);
    let wake = r.h.ui.wake_in().expect("woken for it");
    assert!(wake > 0.9 && wake <= 1.0, "{wake}");
    r.h.ui.set_ahead_wanted(false);
    r.h.run(0.5);
    assert!(!r.h.ui.ahead_ok());
    r.h.run(0.6);
    assert!(r.h.ui.ahead_ok(), "a second after");
    // A chooser over Settings: on (its own stills go first).
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    r.row("noteskin");
    r.h.key("Enter", "Enter");
    r.h.run(1.5);
    assert!(chooser(&r).is_some());
    assert!(r.h.ui.ahead_ok(), "a chooser over Settings");
    assert!(r.h.ui.settings_shown());
}

/// Code review 4, finding 3: the web's list drawn ahead is made over the
/// bundled skins and the player's chosen one alone ([`super::options::
/// ahead::skins`]): an imported skin they did not choose is never read
/// for it (its files, its Lua), the one they chose is.
#[test]
fn drawing_ahead_never_reads_an_imported_skin_not_chosen() {
    let all: Vec<(String, String)> = [
        ("bundled:Infinito", "Infinito"),
        ("bundled:Delta", "Delta"),
        ("idb:mine", "Mine"),
        ("idb:other", "Other"),
    ]
    .iter()
    .map(|(k, n)| (k.to_string(), n.to_string()))
    .collect();
    let settings = Settings {
        level: Level::Advanced,
        noteskin: Some("idb:mine".into()),
        ..Settings::default()
    };
    let skins = super::options::ahead::skins(&all, &settings);
    let keys: Vec<&str> = skins.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, ["bundled:Infinito", "bundled:Delta", "idb:mine"]);
    let mut r = rig_stored([1280.0, 720.0], DESIGN, settings, None);
    r.model.borrow_mut().set_noteskins(skins, false, true);
    let plan = super::options::ahead::plan(&r.env, &r.model, r.h.ui.viewport(), false);
    let drawn_with = |key: &str| {
        plan.iter()
            .filter(|p| p.still.settings.noteskin.as_deref() == Some(key))
            .count()
    };
    assert!(drawn_with("bundled:Delta") > 0, "the bundled skins drawn ahead");
    assert!(drawn_with("idb:mine") > 0, "the chosen one too");
    assert_eq!(drawn_with("idb:other"), 0, "never another imported one");
    r.h.run(0.1);
}

/// Announcer lines (round S10, plan `announcer-revamp`, section 2.24) as
/// its neighbors in Sound: a key opens its chooser of four, a pad's
/// arrows and confirm pick, a tap on its card and on a tile picks; each
/// stored at once; a level that speaks says a sample in the gesture, None
/// says none, its voice kept.
#[test]
fn announcer_lines_take_keys_a_pad_and_a_pointer() {
    use crate::state::settings::{AnnouncerLines, BUILT_IN_ANNOUNCER};
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("Sound");
    r.row("announcer_lines");
    assert_eq!(r.state.borrow().value, "Normal");
    // A key: Enter opens the chooser, Left and Enter pick Sparse.
    r.h.key("Enter", "Enter");
    r.h.run(0.2);
    let c = chooser(&r).expect("Announcer lines' chooser");
    assert_eq!(c.tiles, ["None", "Sparse", "Normal", "Noisy"]);
    r.h.key("ArrowLeft", "ArrowLeft");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(stored().announcer_lines, AnnouncerLines::Sparse);
    assert!(
        r.logged(&format!("announce {BUILT_IN_ANNOUNCER}")),
        "{:?}",
        r.fake.log.borrow()
    );
    // A pad: its confirm opens it, Right twice and the confirm: Noisy.
    r.h.run(0.3);
    r.h.pad(MenuAction::Start, true);
    r.h.pad(MenuAction::Start, false);
    r.h.run(0.2);
    assert!(chooser(&r).is_some(), "the chooser, by pad");
    for _ in 0..2 {
        r.h.pad(MenuAction::Right, true);
        r.h.pad(MenuAction::Right, false);
    }
    r.h.pad(MenuAction::Start, true);
    r.h.pad(MenuAction::Start, false);
    r.h.run(0.3);
    assert_eq!(stored().announcer_lines, AnnouncerLines::Noisy);
    // A pointer: a tap on its card, a tap on None.
    r.h.run(0.3);
    let i = r
        .state
        .borrow()
        .option_rows
        .iter()
        .position(|o| o == "announcer_lines")
        .unwrap();
    r.fake.log.borrow_mut().clear();
    r.h.tap(PointerKind::Mouse, &format!("Option{i}"));
    r.h.run(0.2);
    assert!(chooser(&r).is_some(), "the chooser, by a tap");
    r.h.tap(PointerKind::Mouse, "Tile0");
    r.h.run(0.3);
    let s = stored();
    assert_eq!(
        (s.announcer_lines, s.announcer.as_deref()),
        (AnnouncerLines::None, Some(BUILT_IN_ANNOUNCER))
    );
    assert!(!r.logged("announce"), "{:?}", r.fake.log.borrow());
    // At None the voice's rows are gone, the voice's own row stays.
    let rows = r.state.borrow().option_rows.clone();
    assert!(rows.iter().any(|o| o == "announcer"), "{rows:?}");
    assert!(!rows.iter().any(|o| o == "announcer_volume"), "{rows:?}");
}

/// A band's heading never lies under a card (round S10): Sound with the
/// built-in announcer listed with its languages has the announcer's band
/// wrap to a second line (the voice, Announcer lines, Language, the
/// volume, then Your own announcer), and the band after it starts beside
/// that card, its heading in the gap over a line that had no heading
/// row; it starts a line of its own instead, every heading clear of
/// every card, in every section.
#[test]
fn no_heading_lies_under_a_card() {
    let mut r = rig([1280.0, 720.0], DESIGN);
    let kept = ddi_library::announcer::Kept {
        name: "Clank".into(),
        bundled: true,
        ini: Some(include_str!("../../../../assets/announcers/Clank/announcer.ini").into()),
        voices: ["en", "ja"]
            .into_iter()
            .map(|l| {
                (
                    l.to_string(),
                    [(
                        "select music intro".to_string(),
                        vec![format!("{l}/select music intro/a.mp3").into()],
                    )]
                    .into_iter()
                    .collect(),
                )
            })
            .collect(),
        ..Default::default()
    };
    r.model.borrow_mut().set_announcers_kept(&[kept], true);
    *r.feed.borrow_mut() = Some(r.model.borrow().data());
    r.h.ui
        .broadcast(crate::Message::new(super::options::OPTIONS_CHANGED));
    r.h.run(0.3);
    // Bounds are [left, top, right, bottom].
    let overlap =
        |a: [f32; 4], b: [f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    let mut sections = Vec::new();
    for _ in 0..12 {
        let name = r.state.borrow().section.clone();
        if sections.contains(&name) {
            break;
        }
        r.h.run(0.3);
        let rows = r.state.borrow().option_rows.clone();
        if name == "Sound" {
            assert!(rows.iter().any(|o| o == "announcer.language"), "{rows:?}");
        }
        let cards: Vec<[f32; 4]> = (0..rows.len())
            .filter_map(|i| r.h.ui.bounds(&format!("Option{i}")))
            .collect();
        for b in 0..24 {
            let Some(head) = r.h.ui.bounds(&format!("Band{b}")) else {
                continue;
            };
            for (i, c) in cards.iter().enumerate() {
                assert!(
                    !overlap(head, *c),
                    "{name}: band {b}'s heading {head:?} under card {i} {c:?}"
                );
            }
        }
        sections.push(name);
        r.h.key("Tab", "Tab");
        r.h.run(0.05);
    }
    assert!(sections.iter().any(|s| s == "Sound"), "{sections:?}");
}

/// Troubleshooting's Diagnostics: its row opens the preview of what the
/// platform says; Close copies nothing; Copy asks the shell to copy the
/// lines as shown (English here), once, and the preview stays.
#[test]
fn diagnostics_are_shown_and_copied_only_on_copy() {
    use super::options_diagnostics::{DIAGNOSTICS, DIAGNOSTICS_DIALOG};
    ddi_l10n::set_language("en");
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    r.row(DIAGNOSTICS);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.top(), DIAGNOSTICS_DIALOG);
    assert!(r.logged("diagnostics"));
    let texts = r.h.texts();
    for line in [
        "System: macOS 26.1",
        "Graphics: Metal",
        "Standard controllers: 1",
    ] {
        assert!(texts.iter().any(|t| t == line), "{line} in {texts:?}");
    }
    let copies = |r: &Rig| r.h.requested(|q| matches!(q, UiRequest::CopyText(..)));
    assert_eq!(copies(&r), 0, "nothing copied by opening it");
    r.h.tap(PointerKind::Mouse, "Close");
    r.h.run(0.3);
    assert_ne!(r.top(), DIAGNOSTICS_DIALOG);
    assert_eq!(copies(&r), 0, "nothing copied by closing it");
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.top(), DIAGNOSTICS_DIALOG);
    r.h.tap(PointerKind::Mouse, "Copy");
    r.h.run(0.3);
    let (shown, copy) = {
        let st = r.state.borrow();
        (st.details[1..].join("\n"), st.details_copy.clone())
    };
    assert_eq!(shown, copy, "the preview is what is copied");
    assert!(
        copy.starts_with("Version: 0.1.0\nBuild: desktop\nSystem: macOS 26.1\n"),
        "{copy}"
    );
    assert_eq!(
        r.h.requested(|q| matches!(q, UiRequest::CopyText(t, _) if *t == copy)),
        1
    );
    assert_eq!(copies(&r), 1);
    assert_eq!(r.top(), DIAGNOSTICS_DIALOG, "the preview stays after Copy");
}

/// What the dialog says of a Copy is the shell's word on it: nothing
/// until the shell answers, then Copied, or a sentence that the
/// clipboard refused the text, the button saying Copy again. An answer
/// to no Copy of its own changes nothing.
#[test]
fn diagnostics_say_what_the_clipboard_did() {
    use super::options_diagnostics::{DIAGNOSTICS, DIAGNOSTICS_DIALOG};
    ddi_l10n::set_language("en");
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    r.row(DIAGNOSTICS);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.top(), DIAGNOSTICS_DIALOG);
    let refused = String::from(ddi_l10n::msg::common::copy_refused());
    let says = |r: &Rig, text: &str| r.h.texts().iter().any(|t| t == text);
    let answer = |r: &mut Rig, copied: bool| {
        r.h.answer_copy(copied);
        r.h.run(0.1);
    };
    r.h.ui.broadcast(crate::request::copy_answer(true, None));
    r.h.run(0.1);
    assert!(!says(&r, "Copied"), "no Copy pressed yet");
    r.h.tap(PointerKind::Mouse, "Copy");
    r.h.run(0.1);
    assert!(says(&r, "Copy") && !says(&r, "Copied"), "not yet said");
    answer(&mut r, false);
    assert!(says(&r, &refused), "{:?}", r.h.texts());
    assert!(says(&r, "Copy") && !says(&r, "Copied"));
    assert_eq!(r.top(), DIAGNOSTICS_DIALOG);
    assert_eq!(r.h.ui.focused(), Some("Copy"));
    // Pressed again, and this time the text is on the clipboard.
    r.h.tap(PointerKind::Mouse, "Copy");
    r.h.run(0.1);
    answer(&mut r, true);
    assert!(says(&r, "Copied"), "{:?}", r.h.texts());
    assert!(!says(&r, &refused));
    // A later answer to no Copy changes nothing.
    answer(&mut r, false);
    assert!(says(&r, "Copied") && !says(&r, &refused));
}

/// The Diagnostics dialog, open.
fn diagnostics_open() -> Rig {
    use super::options_diagnostics::{DIAGNOSTICS, DIAGNOSTICS_DIALOG};
    ddi_l10n::set_language("en");
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    r.row(DIAGNOSTICS);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.top(), DIAGNOSTICS_DIALOG);
    r
}

/// Copy pressed in a dialog: the number its request carries. (A touch: a
/// mouse left over the cards would focus the card under it once the
/// dialog is gone.)
fn copy_pressed(r: &mut Rig) -> Option<u32> {
    let before = r.h.requests.len();
    r.h.tap(PointerKind::Touch, "Copy");
    r.h.run(0.1);
    let number = r.h.requests[before..].iter().find_map(|q| match q {
        UiRequest::CopyText(_, number) => *number,
        _ => None,
    });
    assert!(number.is_some(), "a copy asked, its answer waited for");
    number
}

/// What a dialog says of its Copy: `(Copied, refused)`.
fn copy_said(r: &Rig) -> (bool, bool) {
    let refused = String::from(ddi_l10n::msg::common::copy_refused());
    let says = |text: &str| r.h.texts().iter().any(|t| t == text);
    (says("Copied"), says(&refused))
}

/// Copy pressed again before the shell answered the first press (a
/// browser answers later): the first press's answer is passed over, the
/// second's said.
#[test]
fn a_second_copy_is_not_answered_by_the_firsts_answer() {
    use crate::request::copy_answer;
    let mut r = diagnostics_open();
    let first = copy_pressed(&mut r);
    let second = copy_pressed(&mut r);
    assert_ne!(first, second);
    r.h.ui.broadcast(copy_answer(false, first));
    r.h.run(0.1);
    assert_eq!(copy_said(&r), (false, false), "still waited for");
    r.h.ui.broadcast(copy_answer(true, second));
    r.h.run(0.1);
    assert_eq!(copy_said(&r), (true, false));
}

/// A dialog closed before the shell answered its Copy: the answer, landing
/// on a second dialog whose own Copy waits, is passed over.
#[test]
fn a_dialogs_copy_is_not_answered_by_a_closed_dialogs_answer() {
    use crate::request::copy_answer;
    let mut r = diagnostics_open();
    let closed = copy_pressed(&mut r);
    r.h.tap(PointerKind::Touch, "Close");
    r.h.run(0.3);
    let dialog = super::options_diagnostics::DIAGNOSTICS_DIALOG;
    assert_ne!(r.top(), dialog);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.top(), dialog);
    let own = copy_pressed(&mut r);
    r.h.ui.broadcast(copy_answer(true, closed));
    r.h.run(0.1);
    assert_eq!(copy_said(&r), (false, false), "the closed dialog's");
    r.h.ui.broadcast(copy_answer(false, own));
    r.h.run(0.1);
    assert_eq!(copy_said(&r), (false, true));
}

/// A controller's press on Copy where the clipboard needs a gesture (the
/// web; review 9): the copy never reaches the shell, so no answer will
/// come, and the dialog says at once that the clipboard refused it. A
/// key's press after it copies, and the shell's word is said as ever.
#[test]
fn diagnostics_say_a_controllers_copy_was_refused() {
    use super::options_diagnostics::{DIAGNOSTICS, DIAGNOSTICS_DIALOG};
    ddi_l10n::set_language("en");
    let mut r = rig([1280.0, 720.0], DESIGN);
    r.section("General");
    r.row(DIAGNOSTICS);
    r.h.key("Enter", "Enter");
    r.h.run(0.3);
    assert_eq!(r.top(), DIAGNOSTICS_DIALOG);
    let refused = String::from(ddi_l10n::msg::common::copy_refused());
    let says = |r: &Rig, text: &str| r.h.texts().iter().any(|t| t == text);
    let copies = |r: &Rig| r.h.requested(|q| matches!(q, UiRequest::CopyText(..)));
    // To Copy by the controller (Close is chosen first), then its press.
    for _ in 0..3 {
        if r.h.ui.focused() == Some("Copy") {
            break;
        }
        r.h.pad(MenuAction::Right, true);
        r.h.pad(MenuAction::Right, false);
        r.h.run(0.1);
    }
    assert_eq!(r.h.ui.focused(), Some("Copy"));
    r.h.pad(MenuAction::Start, true);
    r.h.pad(MenuAction::Start, false);
    r.h.run(0.1);
    assert_eq!(copies(&r), 0, "the shell is asked for nothing");
    assert!(says(&r, &refused), "{:?}", r.h.texts());
    assert!(says(&r, "Copy") && !says(&r, "Copied"));
    assert_eq!(r.top(), DIAGNOSTICS_DIALOG);
    assert_eq!(r.h.ui.focused(), Some("Copy"));
    // A key gives the gesture: asked, and the sentence goes once the
    // shell says the text is on the clipboard.
    r.h.key("Enter", "Enter");
    r.h.run(0.1);
    assert_eq!(copies(&r), 1);
    r.h.answer_copy(true);
    r.h.run(0.1);
    assert!(
        says(&r, "Copied") && !says(&r, &refused),
        "{:?}",
        r.h.texts()
    );
}

/// The Shares dialog's sentence that the clipboard refused a link stays
/// while it is about the share chosen: through Open (the link opened
/// outside the game) and that share's row pressed again. It goes with
/// another row, another page, Delete and the next Copy, at once.
#[test]
fn a_refused_share_link_is_said_until_what_it_was_about_changes() {
    use super::data::{ShareRow, SharesState, SharesView};
    ddi_l10n::set_language("en");
    let shares = (0..12)
        .map(|i| ShareRow {
            link: format!("https://w/#/s/s{i}"),
            summary: ddi_library::share::ShareSummary {
                id: format!("s{i}"),
                pack: format!("Pack {i}"),
                songs: 1,
                bytes: 1e6,
                created_at: 0,
                expires_at: None,
                finished: true,
                mine: true,
            },
        })
        .collect();
    let feed = Rc::new(RefCell::new(SharesView {
        state: SharesState::Ready,
        admin: false,
        shares,
        error: None,
    }));
    let mut h = super::test_kit::harness();
    h.push(super::options_dialogs::SharesDialog::new(
        super::test_kit::env(),
        feed,
        Rc::new(|_| {}),
        Rc::new(|_, _| false),
    ));
    h.run(0.3);
    let refused = String::from(ddi_l10n::msg::common::copy_refused());
    let says = |h: &Harness| h.texts().contains(&refused);
    let press = |h: &mut Harness, name: &str| {
        h.tap(PointerKind::Mouse, name);
        h.run(0.1);
    };
    for (then, stays) in [
        ("Open", true),
        ("Row0", true),
        ("Row1", false),
        ("Older", false),
        ("Newer", false),
        ("Delete", false),
        ("Copy", false),
    ] {
        press(&mut h, "Copy");
        h.answer_copy(false);
        h.run(0.1);
        assert!(says(&h), "refused, before {then}");
        press(&mut h, then);
        assert_eq!(says(&h), stays, "after {then}");
        // What is drawn is what a dialog built anew would draw.
        h.ui.broadcast(crate::Message::new(options_shell::SHARES_CHANGED));
        h.run(0.1);
        assert_eq!(says(&h), stays, "built again after {then}");
    }
    // An answer still waited for goes the same way.
    press(&mut h, "Row0");
    for (then, said) in [("Open", true), ("Row1", false)] {
        press(&mut h, "Copy");
        press(&mut h, then);
        h.answer_copy(false);
        h.run(0.1);
        assert_eq!(says(&h), said, "answered after {then}");
    }
    assert_eq!(
        h.requested(|r| matches!(r, UiRequest::OpenUrl(l) if l == "https://w/#/s/s0")),
        2
    );
}
