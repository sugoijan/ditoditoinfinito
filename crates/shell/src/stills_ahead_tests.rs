//! Round S6A: the list Settings' pictures are drawn ahead from, pinned
//! whole (each still's source and the key the stills keep it by, in
//! order) for one model, at Basic and at Advanced, on a desktop-shaped
//! and a phone-shaped screen: a change to how the list is made (its
//! owner, a cheaper plan) keeps every one of them.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::screen::Viewport;
use ddi_platform::storage::{self, MemoryStore};
use ddi_ui::screens::Env;
use ddi_ui::screens::options::ahead;
use ddi_ui::screens::options_model::{OptionsModel, World};
use ddi_ui::state::settings::{Level, Settings};

use super::job_of;

/// The skins the model lists (bundled ones, as desktop's).
fn skins() -> Vec<(String, String)> {
    ["Infinito", "Delta", "DanOni", "Peters-DDR"]
        .iter()
        .map(|n| (ddi_noteskin::bundled::key("dance", n, true), n.to_string()))
        .collect()
}

/// The theme's environment, as the desktop makes it.
pub(super) fn env() -> Env {
    let look = Rc::new(ddi_theme::Infinito::new());
    let fold: ddi_ui::dev_widgets::FoldFn = Rc::new(|s: &str| s.to_lowercase());
    let mut env = Env::new(look, fold);
    env.platform = ddi_ui::screens::data::Platform::Desktop;
    env
}

/// `settings` stored, the language English, no section visited yet.
pub(super) fn stored(settings: &Settings) {
    storage::install(Rc::new(MemoryStore::default()));
    ddi_ui::screens::options::forget_last_section();
    settings.save();
    assert!(ddi_l10n::set_language("en"));
}

/// The model the pins are made over: `settings` over the bundled skins
/// on a desktop with a controller connected.
pub(super) fn model(settings: Settings) -> Rc<RefCell<OptionsModel>> {
    let world = World {
        platform: ddi_ui::screens::data::Platform::Desktop,
        pads_supported: true,
        noteskins: skins(),
        ..World::default()
    };
    Rc::new(RefCell::new(OptionsModel::new(settings, world)))
}

/// A desktop's window (1280 by 720 at a scale of 1) and a phone held
/// upright (390 by 844 at 3), each at the design the theme gives it.
pub(super) fn viewports(env: &Env) -> [(&'static str, Viewport); 2] {
    let at = |css: [f32; 2], ratio: f32| {
        let design = ddi_ui::screens::design_for(&*env.look, css);
        Viewport::new(design, css, ratio)
    };
    [("desktop", at([1280.0, 720.0], 1.0)), ("phone", at([390.0, 844.0], 3.0))]
}

/// The list's text: each still's tier, source and key, a line each,
/// rounded to a thousandth (`ddi_ui::testing::rounded`).
pub(super) fn listed(plan: &[ahead::Planned]) -> String {
    let mut text = String::new();
    for p in plan {
        text.push_str(&format!("{:?}\t{}\t{}\n", p.tier, p.still.source, job_of(&p.still).key));
    }
    ddi_ui::testing::rounded(&text)
}

/// FNV-1a over the text's bytes: the same on every system and release.
fn hash(text: &str) -> u64 {
    text.bytes()
        .fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// The list at `level` on each screen: its length and hash.
fn pins(level: Level) -> Vec<(&'static str, usize, u64)> {
    let env = env();
    let settings = Settings {
        level,
        language: Some("en".into()),
        ..Settings::default()
    };
    viewports(&env)
        .into_iter()
        .map(|(name, vp)| {
            stored(&settings);
            let plan = ahead::plan(&env, &model(Settings::load()), &vp, false);
            let text = listed(&plan);
            if std::env::var_os("DDI_AHEAD_LIST").is_some() {
                println!("{level:?} {name}:\n{text}");
            }
            (name, plan.len(), hash(&text))
        })
        .collect()
}

#[test]
fn the_list_drawn_ahead_is_pinned_at_basic() {
    let got = pins(Level::Basic);
    println!("{got:?}");
    assert_eq!(got, [("desktop", 96, 9585281309244289692), ("phone", 96, 15731449065451265154)]);
}

#[test]
fn the_list_drawn_ahead_is_pinned_at_advanced() {
    let got = pins(Level::Advanced);
    println!("{got:?}");
    assert_eq!(got, [("desktop", 229, 16466004776392273385), ("phone", 229, 4187396249256652824)]);
}
