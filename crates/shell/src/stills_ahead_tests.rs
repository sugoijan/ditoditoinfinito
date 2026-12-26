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
    assert_eq!(
        got,
        [
            ("desktop", 96, 9585281309244289692),
            ("phone", 90, 3585696198011826747)
        ]
    );
}

#[test]
fn the_list_drawn_ahead_is_pinned_at_advanced() {
    let got = pins(Level::Advanced);
    println!("{got:?}");
    assert_eq!(
        got,
        [
            ("desktop", 229, 16466004776392273385),
            ("phone", 223, 8552114336880008795)
        ]
    );
}

/// Round S6A's measure (`--release`, `--ignored`): what making the list
/// takes, its key and its stills' keys, the median of several runs at
/// each level and screen.
#[test]
#[ignore]
fn what_the_list_takes() {
    use std::time::Instant;
    let env = env();
    let median = |mut v: Vec<f64>| {
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    for level in [Level::Basic, Level::Advanced] {
        let settings = Settings {
            level,
            language: Some("en".into()),
            ..Settings::default()
        };
        for (name, vp) in viewports(&env) {
            stored(&settings);
            let (mut plans, mut keys, mut jobs, mut loads, mut parts) = (vec![], vec![], vec![], vec![], vec![]);
            let mut n = 0;
            for _ in 0..15 {
                let t = Instant::now();
                let loaded = Settings::load();
                loads.push(t.elapsed().as_secs_f64() * 1e3);
                let t = Instant::now();
                let _ = ahead::key(&loaded, &vp, Some(&skins()));
                keys.push(t.elapsed().as_secs_f64() * 1e3);
                let m = model(loaded);
                let t = Instant::now();
                let plan = ahead::plan(&env, &m, &vp, false);
                plans.push(t.elapsed().as_secs_f64() * 1e3);
                let t = Instant::now();
                for p in &plan {
                    let _ = job_of(&p.still);
                }
                jobs.push(t.elapsed().as_secs_f64() * 1e3);
                n = plan.len();
                // A part a frame: what each part takes.
                let t = Instant::now();
                let mut planner = ahead::Planner::new(&env, &m, &vp, false);
                let mut at = t.elapsed().as_secs_f64() * 1e3;
                let mut each = Vec::new();
                while let Some(part) = planner.step() {
                    let now = t.elapsed().as_secs_f64() * 1e3;
                    each.push((now - at, part.len()));
                    at = now;
                }
                parts.push((t.elapsed().as_secs_f64() * 1e3, each));
            }
            let (_, first) = &parts[parts.len() / 2];
            let made = parts.iter().map(|(_, e)| e[0].0).fold(0.0, f64::max);
            println!("  parts (ms, stills): {first:.2?}; the planner's own start at most {made:.2} ms");
            println!(
                "{level:?} {name}: {n} stills; plan {:.2} ms, key {:.3} ms, settings read {:.3} ms, jobs {:.2} ms",
                median(plans),
                median(keys),
                median(loads),
                median(jobs)
            );
        }
    }
}

/// Round S6A (efficiency's possible bug): the list's key is made from
/// the skins the list draws with, as its model has them: a skin the
/// player imported and did not choose changes neither, the one they
/// chose both.
#[test]
fn the_lists_key_follows_the_skins_it_draws_with_alone() {
    let env = env();
    let (_, vp) = viewports(&env)[0];
    let settings = Settings::default();
    let mut all = skins();
    let key_of = |all: &[(String, String)], settings: &Settings| {
        let drawn = ahead::skins(all, settings);
        super::AheadFollow::key_for(settings, &vp, Some(&drawn), &ddi_ui::screens::options_model::SystemMotion::Unknown)
    };
    let before = key_of(&all, &settings);
    all.push(("dance/mine".into(), "Mine".into()));
    assert_eq!(key_of(&all, &settings), before, "an imported skin not chosen");
    let chosen = Settings {
        noteskin: Some("dance/mine".into()),
        ..Settings::default()
    };
    assert_ne!(key_of(&all, &chosen), key_of(&skins(), &chosen), "the skin chosen, read or not");
}

/// Round S6A (efficiency 1(d)): what changes outside Settings and no
/// still or row reads (the volumes, the Twitch features used, the songs'
/// offsets, what plays are judged again from, the sound outputs' and
/// displays' last seen) changes neither the list's key nor the list.
#[test]
fn what_no_still_reads_leaves_the_list_and_its_key_alone() {
    use ddi_ui::state::settings::OffsetProfile;
    let env = env();
    let profile = |id: &str, seen: f64| OffsetProfile {
        id: id.into(),
        label: id.into(),
        facts: None,
        offset: 0.0,
        calibrated: false,
        asked: None,
        last_seen: seen,
    };
    let base = Settings {
        level: Level::Advanced,
        language: Some("en".into()),
        audio_profiles: vec![profile("audio:a", 1.0)],
        display_profiles: vec![profile("display:a", 1.0)],
        ..Settings::default()
    };
    type Change = Box<dyn Fn(&mut Settings)>;
    let variants: Vec<(&str, Change)> = vec![
        ("volume", Box::new(|s| s.volume = 0.25)),
        ("announcer_volume", Box::new(|s| s.announcer_volume = 0.5)),
        ("twitch_used", Box::new(|s| {
            s.twitch_used.insert("chat".into(), 7);
        })),
        ("song_offsets", Box::new(|s| {
            s.song_offsets.insert("u-song".into(), 0.012);
        })),
        ("rejudge_from", Box::new(|s| s.rejudge_from = Some("itg".into()))),
        ("audio last seen", Box::new(|s| s.audio_profiles[0].last_seen = 9.0)),
        ("display last seen", Box::new(|s| s.display_profiles[0].last_seen = 9.0)),
    ];
    for (name, vp) in viewports(&env) {
        let made = |settings: &Settings| {
            stored(settings);
            let loaded = Settings::load();
            let list = listed(&ahead::plan(&env, &model(loaded.clone()), &vp, false));
            // After the model (which sets the language's level on this
            // thread, as the shells' settings have before any list).
            (ahead::key(&loaded, &vp, Some(&skins())), list)
        };
        let (key, list) = made(&base);
        for (field, change) in &variants {
            let mut s = base.clone();
            change(&mut s);
            assert_ne!(s, base, "{field} changed");
            let (k, l) = made(&s);
            assert!(l == list, "{name}: {field} changed the list");
            assert_eq!(k, key, "{name}: {field} changed the key");
        }
        // A setting a still reads does change it.
        let faster = Settings { speed: base.speed + 1.0, ..base.clone() };
        assert_ne!(made(&faster).0, key, "{name}: the speed");
    }
}
