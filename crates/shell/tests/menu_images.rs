//! The menus' images as the painter is asked for them: what a shell loads
//! ahead of the first screens (the web's preload) is what they draw, and
//! the rain's and the key caps' atlases have a pixel for each one their
//! parts are drawn on, at every size of window.

use std::collections::BTreeMap;
use std::rc::Rc;

use ddi_actor::Drawn;
use ddi_theme::Infinito;
use ddi_ui::TextMode;
use ddi_ui::keycaps::{KeyShape, Keycap};
use ddi_ui::screens::{self, Env, sample};
use ddi_ui::testing::Harness;

const RAIN: (&str, [f32; 2]) = ("ui/menu-rain.svg", [320.0, 512.0]);
const CAPS: (&str, [f32; 2]) = ("ui/keycaps-deep-gray.svg", [768.0, 1280.0]);

/// Windows in CSS pixels at a device pixel ratio: phones upright and
/// sideways, small to large ones, a tablet upright, an ultrawide.
const WINDOWS: [([f32; 2], f32); 11] = [
    ([390.0, 844.0], 3.0),
    ([360.0, 800.0], 2.0),
    ([412.0, 915.0], 3.5),
    ([844.0, 390.0], 3.0),
    ([1280.0, 720.0], 1.0),
    ([800.0, 600.0], 1.0),
    ([1440.0, 900.0], 2.0),
    ([1920.0, 1080.0], 1.0),
    ([1920.0, 1080.0], 2.0),
    ([820.0, 1180.0], 2.0),
    ([3440.0, 1440.0], 1.0),
];

fn env() -> Env {
    Env::new(
        Rc::new(Infinito::new()),
        Rc::new(|s: &str| s.to_lowercase()),
    )
}

fn harness(env: &Env, (size, ratio): ([f32; 2], f32)) -> Harness {
    Harness::new(
        screens::design_for(&*env.look, size),
        size,
        ratio,
        TextMode::Own,
    )
}

/// The images the last frame drew: each source's largest texture asked
/// for, and the fewest of its texels under a pixel, by its atlas's size.
fn images(h: &Harness, atlases: &[(&str, [f32; 2])], out: &mut BTreeMap<String, (u32, f32)>) {
    let scale = h.ui.viewport().scale;
    for d in &h.drawn {
        let Drawn::Quad(q) = d else { continue };
        let Some(image) = h.ui.texture_source(q.texture) else {
            continue;
        };
        let key = ddi_shell::image_key(&image, scale);
        let mut texels = f32::INFINITY;
        if let Some((_, atlas)) = atlases.iter().find(|(s, _)| *s == &*image.source) {
            let kept = atlas.map(|a| a / atlas[0].max(atlas[1]) * key.max_side as f32);
            let [a, b, c, d, ..] = q.transform;
            let drawn = [a.hypot(b) * scale, c.hypot(d) * scale];
            texels = (kept[0] * (q.uv[2] - q.uv[0]) / drawn[0])
                .min(kept[1] * (q.uv[3] - q.uv[1]) / drawn[1]);
        }
        let e = out
            .entry(image.source.to_string())
            .or_insert((0, f32::INFINITY));
        *e = (e.0.max(key.max_side), e.1.min(texels));
    }
}

/// What is loaded ahead is what the first screens ask for: the title, the
/// rain and the key caps at the very size, the wordmark from the title's
/// copy, nothing larger than any of them draws.
#[test]
fn what_is_loaded_ahead_is_what_the_first_screens_draw() {
    for window in WINDOWS {
        let env = env();
        let mut drawn = BTreeMap::new();
        for k in 0..3 {
            let mut h = harness(&env, window);
            match k {
                0 => h.push(sample::start_screen(&env, false)),
                1 => h.push(sample::select_screen(&env, None)),
                _ => h.push(sample::multiplayer_screen(&env)),
            }
            h.run(1.0);
            images(&h, &[], &mut drawn);
        }
        let h = harness(&env, window);
        let vp = h.ui.viewport();
        let ahead =
            ddi_shell::load_ahead_keys(&screens::essential_images(&env, vp.screen), vp.scale);
        assert_eq!(ahead.len(), 4, "{window:?}: {ahead:?}");
        for key in &ahead {
            // A compact screen has no footer of keys, and the harness no
            // controller.
            let Some(&(side, _)) = drawn.get(&*key.source) else {
                assert!(
                    ["ui/controllers.png", CAPS.0].contains(&&*key.source),
                    "{window:?}: {key:?} is not drawn"
                );
                continue;
            };
            assert_eq!(side, key.max_side, "{window:?}: {}", key.source);
        }
    }
}

/// The rain's outlines over two minutes of it, on each screen that shows
/// it, and every key cap a hint may show, at the size of a footer's and,
/// a plain one, at twice that (Calibration's card draws one so).
#[test]
fn the_atlases_have_a_texel_for_each_pixel() {
    struct Caps(Env);
    impl ddi_ui::Screen for Caps {
        fn build(&mut self, cx: &mut ddi_ui::Cx) -> ddi_actor::Actor {
            // An upright phone's layout, 480 wide, drawn at the screen's width.
            let vp = cx.viewport().screen;
            let zoom = if vp.width < vp.height {
                (vp.width / 480.0).max(1.0)
            } else {
                1.0
            };
            let mut c = Vec::new();
            for n in 0..=24usize {
                // No name, then ones of up to 23 letters, the longest
                // code's; last a plain cap twice as large.
                let caps = match n {
                    0 => Keycap::custom("", KeyShape::Space),
                    24 => Keycap::from_hint("a"),
                    n => Keycap::custom("a".repeat(n), KeyShape::Normal),
                };
                let (mut hint, _) = screens::key_hint(&self.0, &format!("Key{n}"), &[caps], "", cx);
                let k = if n == 24 { 2.0 } else { 1.0 };
                ddi_ui::look::call(&mut hint, "zoom", &[k * zoom]);
                c.push(hint);
            }
            ddi_actor::Actor::new(ddi_actor::Kind::Frame(c))
        }
    }
    for window in WINDOWS {
        let env = env();
        let mut drawn = BTreeMap::new();
        for multiplayer in [false, true] {
            let mut h = harness(&env, window);
            if multiplayer {
                h.push(sample::multiplayer_screen(&env));
            } else {
                h.push(sample::start_screen(&env, false));
            }
            for second in 0..120 {
                h.ui.set_clock(f64::from(second));
                h.frame(1.0 / 60.0);
                images(&h, &[RAIN], &mut drawn);
            }
        }
        let mut h = harness(&env, window);
        h.push(Caps(env.clone()));
        h.run(0.1);
        images(&h, &[CAPS], &mut drawn);
        for (source, _) in [RAIN, CAPS] {
            let (side, texels) = drawn[source];
            println!("{window:?} {source}: {side} a side, {texels:.2} texels a pixel at least");
            // 2048 is the largest kept.
            assert!(
                texels >= 1.0,
                "{window:?} {source}: {side} a side, {texels} texels a pixel"
            );
            assert!(
                side == 64 || texels < 4.3,
                "{window:?} {source}: {side} a side, {texels} texels a pixel"
            );
        }
    }
}
