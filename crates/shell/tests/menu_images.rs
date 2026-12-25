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
/// The controllers' sheet, kept no larger than its file is wide.
const CONTROLLERS: (&str, [f32; 2]) = ("ui/controllers.png", [1856.0, 640.0]);
const TITLE: (&str, [f32; 2]) = ("title/dosis.png", [1996.0, 1600.0]);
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
            let longest = atlas[0].max(atlas[1]);
            let side = match image.source.ends_with(".svg") {
                true => key.max_side as f32,
                false => longest.min(key.max_side as f32),
            };
            let kept = atlas.map(|a| a / longest * side);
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
/// rain and the key caps at the very size, nothing larger than any of them
/// draws; the header's wordmark, the title's image too, on its own where
/// it is much the smaller.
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
        let mut largest: BTreeMap<&str, u32> = BTreeMap::new();
        for key in &ahead {
            let side = largest.entry(&key.source).or_default();
            *side = key.max_side.max(*side);
        }
        assert_eq!(largest.len(), 4, "{window:?}: {ahead:?}");
        for (source, ahead) in largest {
            // A compact screen has no footer of keys, and the harness no
            // controller.
            let Some(&(side, _)) = drawn.get(source) else {
                assert!(
                    ["ui/controllers.png", CAPS.0].contains(&source),
                    "{window:?}: {source} is not drawn"
                );
                continue;
            };
            assert_eq!(side, ahead, "{window:?}: {source}");
        }
    }
}

/// An image asked for at two sizes: the larger alone where it is the next
/// size up, as on a phone and a large window (the painter draws it for
/// both), both where the smaller would be drawn from one far larger, as in
/// a small window.
#[test]
fn an_image_of_two_sizes_is_loaded_ahead_once_or_twice() {
    use ddi_ui::textures::TextureSource;
    let title = [
        TextureSource::drawn("title", 520.0),
        TextureSource::drawn("title", 220.0),
    ];
    let sides = |scale: f32, images: &[TextureSource]| -> Vec<u32> {
        ddi_shell::load_ahead_keys(images, scale)
            .iter()
            .map(|k| k.max_side)
            .collect()
    };
    assert_eq!(sides(1.0, &title), [1024, 256]);
    assert_eq!(sides(3.0, &title), [2048], "1024 beside 2048");
    let phone = [
        TextureSource::drawn("title", 220.0),
        TextureSource::drawn("title", 448.0),
    ];
    assert_eq!(
        sides(1.386, &phone),
        [1024],
        "512 beside 1024, in either order"
    );
}

/// A blurred image is never drawn from its copy of another size, whose
/// blur is of another reach: every size asked for is loaded ahead, each
/// once, and no sharp copy stands for it nor it for one.
#[test]
fn a_blurred_image_is_loaded_ahead_at_each_of_its_sizes() {
    use ddi_ui::textures::TextureSource;
    let image = |side: f32, blurred: bool| TextureSource {
        blurred,
        ..TextureSource::drawn("title", side)
    };
    let asked = [
        image(512.0, true),
        image(1024.0, true),
        image(512.0, true),
        image(512.0, false),
        image(1024.0, false),
    ];
    let mut ahead: Vec<(u32, bool)> = ddi_shell::load_ahead_keys(&asked, 1.0)
        .iter()
        .map(|k| (k.max_side, k.blurred))
        .collect();
    ahead.sort_unstable();
    assert_eq!(ahead, [(512, true), (1024, false), (1024, true)]);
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
            // Enough, and no more than the sizes kept make of it: the next
            // one down would be too small.
            assert!(
                (1.0..2.0).contains(&texels),
                "{window:?} {source}: {side} a side, {texels} texels a pixel"
            );
        }
    }
}

/// The controllers' art on a pad's hints: a texel for each pixel, or the
/// whole file, and no larger than the sizes kept make of it.
#[test]
fn the_pads_art_has_a_texel_for_each_pixel() {
    use ddi_ui::controller_hints::{Cap, Family, Glyph};
    struct Hints(Env);
    impl ddi_ui::Screen for Hints {
        fn build(&mut self, cx: &mut ddi_ui::Cx) -> ddi_actor::Actor {
            let vp = cx.viewport().screen;
            let zoom = if vp.width < vp.height {
                (vp.width / 480.0).max(1.0)
            } else {
                1.0
            };
            let glyphs = (0..12).map(Glyph::Button).chain((0..16).map(Glyph::Dpad));
            let mut c = Vec::new();
            for glyph in glyphs {
                for family in [Family::Generic, Family::Nintendo] {
                    let cap = Keycap::Controller(Cap {
                        family,
                        glyph: glyph.clone(),
                        side: None,
                    });
                    let name = format!("Pad{}", c.len());
                    let (mut hint, _) = screens::key_hint(&self.0, &name, &[cap], "", cx);
                    ddi_ui::look::call(&mut hint, "zoom", &[zoom]);
                    c.push(hint);
                }
            }
            ddi_actor::Actor::new(ddi_actor::Kind::Frame(c))
        }
    }
    for window in WINDOWS {
        let env = env();
        let mut h = harness(&env, window);
        h.push(Hints(env.clone()));
        h.run(1.0);
        let mut drawn = BTreeMap::new();
        images(&h, &[CONTROLLERS], &mut drawn);
        let (side, texels) = drawn[CONTROLLERS.0];
        println!("{window:?}: {side} a side, {texels:.2} texels a pixel at least");
        assert!(
            (texels >= 1.0 || side == 2048) && texels < 2.0,
            "{window:?}: {side} a side, {texels} texels a pixel"
        );
    }
}

/// Reduced motion's pictures in Settings: the start menu's title among
/// what they draw.
struct MotionPictures(Env);

impl ddi_ui::Screen for MotionPictures {
    fn build(&mut self, cx: &mut ddi_ui::Cx) -> ddi_actor::Actor {
        use screens::{chooser::Picture, options_choosers, options_model};
        let model = options_model::OptionsModel::new(Default::default(), Default::default());
        let entry = options_choosers::entry(&model, "reduced_motion");
        let Some(options_choosers::Entry::Tiles(spec)) = entry else {
            panic!("its chooser");
        };
        let pictures = spec.tiles.iter().map(|tile| match &tile.picture {
            Picture::Drawn(draw) => draw(&self.0, spec.picture, cx),
            Picture::Moving(draw) => draw(&self.0, spec.picture, 0.0, cx),
            Picture::Still(_) => panic!("a still of the field"),
        });
        ddi_actor::Actor::new(ddi_actor::Kind::Frame(pictures.collect()))
    }
}

/// The credits and Settings' picture of the start menu draw the title from
/// the copy the start menu holds, at every size of window. In the credits
/// it has a texel for each pixel on a menu drawn at its own size; on an
/// upright one, drawn larger, less than one.
#[test]
fn every_screen_draws_the_start_menus_copy_of_the_title() {
    // A phone whose scale is about 1: a side of its own takes the next
    // copy up there.
    let upright = ([360.0, 800.0], 2.625);
    for window in WINDOWS.into_iter().chain([upright]) {
        let env = env();
        let [start, credits, settings] = [0, 1, 2].map(|k| {
            let mut h = harness(&env, window);
            match k {
                0 => h.push(sample::start_screen(&env, false)),
                1 => h.push(sample::credits_screen(&env, &screens::credits::sample())),
                _ => h.push(MotionPictures(env.clone())),
            }
            h.run(1.0);
            let mut drawn = BTreeMap::new();
            images(&h, &[TITLE], &mut drawn);
            drawn[TITLE.0]
        });
        println!(
            "{window:?}: {start:?} on the start menu, {credits:?} in the credits, {settings:?} in Settings"
        );
        assert_eq!(start.0, credits.0, "{window:?}");
        assert_eq!(start.0, settings.0, "{window:?}");
        let [w, h] = window.0;
        let least = if w < h { 0.55 } else { 1.0 };
        assert!((least..2.0).contains(&credits.1), "{window:?}: {credits:?}");
    }
}
