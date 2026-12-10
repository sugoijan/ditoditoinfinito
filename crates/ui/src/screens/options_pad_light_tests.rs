//! Round PB: in Settings → Controls a controller's band lights while one
//! of its controls is held (`options_pad_light.rs`): two controllers of one
//! name, each pressed in turn, together, gone while held, a binding's
//! capture, and the light's going under reduced motion. The press still
//! does what it did.

use super::*;

/// Two Xbox controllers the system tells apart (a wired one and a
/// wireless one): one short name, "Xbox Wireless Controller" and
/// "Xbox Wireless Controller 2".
const FIRST: &str = "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)";
const SECOND: &str = "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b12)";

fn pad(id: &str, index: u32) -> ConnectedPad {
    ConnectedPad {
        vendor_product: None,
        id: id.into(),
        index,
        standard: true,
    }
}

/// Settings on Controls with both controllers connected, the UI's and
/// the model's alike, reduced motion as `reduced`.
fn rig_two(reduced: bool) -> Rig {
    rig_of(reduced, [FIRST, SECOND])
}

/// [`rig_two`] with these two controllers' ids.
fn rig_of(reduced: bool, ids: [&str; 2]) -> Rig {
    storage::install(Rc::new(MemoryStore::default()));
    super::super::options::forget_last_section();
    Settings {
        level: Level::Advanced,
        ..Settings::default()
    }
    .save();
    let fold: FoldFn =
        Rc::new(|s: &str| ddi_library::search::Fold::nfkd(&ddi_library::search::Nfkd, s));
    let env = Env::new(Rc::new(Plain), fold);
    env.reduced_motion.set(reduced);
    let state = env.state.clone();
    let world = World {
        pads_supported: true,
        sample: Sample::Ready,
        connected: vec![pad(ids[0], 0), pad(ids[1], 1)],
        ..World::default()
    };
    let model = Rc::new(RefCell::new(OptionsModel::new(Settings::load(), world)));
    let feed: OptionsFeed = Rc::new(RefCell::new(None));
    let fake = Rc::new(Fake::default());
    let shell = options_shell::shell(env.clone(), model.clone(), feed.clone(), fake.clone());
    let data = model.borrow().data();
    let mut h = Harness::new(DESIGN, [1280.0, 720.0], 1.0, TextMode::Mirror);
    h.ui.set_pads(model.borrow().world.connected.clone());
    h.push(
        OptionsScreen::new(env.clone(), data, None)
            .with_shell(shell, feed.clone())
            .with_pictures(options_shell::pictures(model.clone())),
    );
    h.run(0.3);
    h.key("Enter", "Enter");
    h.run(0.3);
    let mut r = Rig {
        h,
        state,
        model,
        fake,
        feed,
        env,
    };
    r.section("Controls");
    r
}

/// A control of the controller in `slot` (`id`) pressed or let go.
fn edge(r: &mut Rig, id: &str, slot: u32, control: &str, pressed: bool) {
    r.h.edge(RawInput {
        device: DeviceId::Gamepad(id.into()),
        control: control.into(),
        pressed,
        host_time: HostTime(0.0),
        slot,
    });
    r.h.run(0.02);
}

/// The first cards lit, as the shells' debug views read them.
fn lit(r: &Rig) -> Vec<String> {
    r.state
        .borrow()
        .cards
        .as_ref()
        .map(|c| c.lit.clone())
        .unwrap_or_default()
}

/// Row `id`'s place in the section.
fn row_of(r: &Rig, id: &str) -> usize {
    let st = r.state.borrow();
    st.option_rows.iter().position(|x| x == id).expect(id)
}

/// The light's alpha on row `i`'s card as drawn now.
fn card_alpha(r: &Rig, i: usize) -> f32 {
    r.h.ui
        .actor(&format!("Option{i}.Lit"))
        .map_or(0.0, |a| a.current().diffuse()[3])
}

#[test]
fn the_controller_held_lights_its_band_alone() {
    let mut r = rig_two(true);
    // Both are listed, one numbered (by their ids, round R4: here the
    // first listed).
    let names: Vec<String> = r
        .model
        .borrow()
        .pad_names()
        .into_iter()
        .map(String::from)
        .collect();
    assert_eq!(
        names,
        ["Xbox Wireless Controller 2", "Xbox Wireless Controller"]
    );
    assert!(lit(&r).is_empty());
    let (first, second) = (row_of(&r, "pad.0"), row_of(&r, "pad.1"));
    assert_eq!(card_alpha(&r, second), 0.0);
    // The second's Down held: its band lit, and the focus moved as Down
    // moves it (the light is in addition, never a mode).
    r.row("pad.0");
    let before = r.state.borrow().option_id.clone();
    edge(&mut r, SECOND, 1, "button:13", true);
    assert_eq!(lit(&r), ["pad.1"]);
    assert_eq!(card_alpha(&r, second), 1.0);
    assert_eq!(card_alpha(&r, first), 0.0);
    assert_ne!(
        r.state.borrow().option_id,
        before,
        "Down still moves the focus"
    );
    // Let go: none.
    edge(&mut r, SECOND, 1, "button:13", false);
    assert!(lit(&r).is_empty());
    // Both held (a stick's press, which the menus leave, and a stick
    // pushed left): both.
    edge(&mut r, FIRST, 0, "button:10", true);
    edge(&mut r, SECOND, 1, "axis:0-", true);
    assert_eq!(lit(&r), ["pad.0", "pad.1"]);
    // One let go, the other still held: the other alone.
    edge(&mut r, FIRST, 0, "button:10", false);
    assert_eq!(lit(&r), ["pad.1"]);
    // The second gone while held: its light gone (its card stays, saved
    // or not, as the model lists it).
    r.h.pads(vec![pad(FIRST, 0)]);
    r.h.run(0.02);
    assert!(lit(&r).is_empty(), "{:?}", lit(&r));
}

#[test]
fn a_light_fades_unless_motion_is_reduced() {
    for reduced in [true, false] {
        let mut r = rig_two(reduced);
        let second = row_of(&r, "pad.1");
        edge(&mut r, SECOND, 1, "button:10", true);
        assert_eq!(card_alpha(&r, second), 1.0);
        edge(&mut r, SECOND, 1, "button:10", false);
        assert!(lit(&r).is_empty());
        // A frame on, as the light's going was told during the last.
        r.h.run(1.0 / 60.0);
        let after = card_alpha(&r, second);
        if reduced {
            assert_eq!(after, 0.0, "at once under reduced motion");
        } else {
            assert!(after > 0.0 && after < 1.0, "fading: {after}");
            // Gone once its fade is over: a state, waited for.
            for _ in 0..120 {
                if card_alpha(&r, second) == 0.0 {
                    break;
                }
                r.h.run(1.0 / 60.0);
            }
            assert_eq!(card_alpha(&r, second), 0.0);
        }
    }
}

#[test]
fn a_controller_being_bound_still_lights() {
    let mut r = rig_two(true);
    r.row("pad.1");
    r.press_lit();
    r.h.run(0.2);
    assert_eq!(r.top(), "bind");
    assert!(r.h.ui.wants_raw());
    // Capture's arming press, its own: still lit while held.
    edge(&mut r, SECOND, 1, "button:0", true);
    assert_eq!(lit(&r), ["pad.1"]);
    edge(&mut r, SECOND, 1, "button:0", false);
    assert!(lit(&r).is_empty());
    // The other one pressed meanwhile lights its own.
    edge(&mut r, FIRST, 0, "button:2", true);
    assert_eq!(lit(&r), ["pad.0"]);
    edge(&mut r, FIRST, 0, "button:2", false);
}

/// Two controllers whose ids are the very same (two of one model the
/// system tells apart by nothing, as the browser's Gamepad API gives
/// them): one band for both, lit by either.
#[test]
fn two_controllers_of_one_id_light_their_one_band() {
    let mut r = rig_of(false, [FIRST, FIRST]);
    assert_eq!(r.model.borrow().pad_names().len(), 1);
    edge(&mut r, FIRST, 1, "button:10", true);
    assert_eq!(lit(&r), ["pad.0"]);
    edge(&mut r, FIRST, 0, "button:10", true);
    edge(&mut r, FIRST, 1, "button:10", false);
    assert_eq!(lit(&r), ["pad.0"], "the other still held");
    edge(&mut r, FIRST, 0, "button:10", false);
    assert!(lit(&r).is_empty());
}
