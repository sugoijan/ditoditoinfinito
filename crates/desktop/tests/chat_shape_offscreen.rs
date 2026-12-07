//! A room's chat's emotes drawn at their own images' shape (round ES,
//! `docs/plans/multiplayer-twitch.md`, "Round ES"), measured from the
//! pixels on this machine's GPU offscreen: a scripted chat (TESTING ONLY)
//! of emotes each one opaque color edge to edge, a square, 2:1, 1:2,
//! 3:1, 6:1 (past the widest an emote is drawn), about 1:5 (past the
//! narrowest) and an animated one, taken from the session's chat into the
//! chat's view, drawn into its layer, shown by the backdrop's shader on
//! the target and read back. Each emote's drawn box (the pixels of its
//! color around where the view says it drew it, those covered by
//! anything else left out) is held to its image's width over height
//! within a pixel or two.
//!
//! Two of the paths a person sees: a Settings picture's (the field
//! preview's renderer, as `ddi_shell::stills` draws a chat's tile, at
//! the sizes tiles, cards and dials are drawn at, a phone's upright too)
//! and a play's (the desktop's play host at several window shapes and
//! device scales), in both chat styles and with motion reduced. Skipped
//! where there is no GPU adapter (CI). `DDI_OFFSCREEN_PPM=<dir>` keeps
//! the pictures; `DDI_CHAT_SHAPE_TABLE=1` prints every measurement.

mod common;

use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use ddi_chat::{Level, Style};
use ddi_desktop::gpu;
use ddi_desktop::play::Request;
use ddi_desktop::play::host::{Device, Host};
use ddi_render::field_preview::{FieldPreview, FieldPreviewOptions};
use ddi_engine::demo::scene::{Framing, Scene};
use ddi_session::chat::{ChatConfig, ChatSource};
use ddi_shell::chat::ChatDrawn;
use ddi_shell::chat_scene::SceneChat;
use ddi_ui::state::settings::{ReducedMotion, Settings};

const FONT: &[u8] = include_bytes!("../../../assets/fonts/IosevkaCustom-ExtraBold-latin.ttf");

/// The emotes: each its color and its image's shape (the script's
/// `shape:fill`, 64 pixels tall).
const SCRIPT: &str = ddi_chat::script::SHAPES;

/// Each emote's color by its id.
/// A picture's pixels, what its chat drew, and its layer's size and its
/// target's.
type Shot = (Vec<u8>, ChatDrawn, Option<([u32; 2], [u32; 2])>);

fn colors() -> BTreeMap<&'static str, [u8; 3]> {
    BTreeMap::from([
        ("es-square", [255, 0, 255]),
        ("es-wide", [0, 255, 255]),
        ("es-tall", [255, 255, 0]),
        ("es-wider", [0, 255, 0]),
        ("es-widest", [255, 0, 0]),
        ("es-thin", [0, 0, 255]),
        ("es-moving", [255, 128, 0]),
    ])
}

/// Each emote's image's size as the script makes it.
fn source(id: &str) -> [u32; 2] {
    let url = SCRIPT
        .lines()
        .find(|l| l.split_whitespace().nth(3) == Some(id))
        .and_then(|l| l.split_whitespace().nth(4))
        .expect("an emote of the script");
    // `shape:fill:<rgb>[:<aspect>]`, `anim:fill:<rgb>:<n>:<ms>[:<aspect>]`:
    // 64 pixels tall, as wide as its aspect makes it.
    let parts: Vec<&str> = url.split(':').collect();
    let n = if url.starts_with("anim:") { 6 } else { 4 };
    let aspect: f64 = parts.get(n - 1).and_then(|a| a.parse().ok()).unwrap_or(1.0);
    [((64.0 * aspect).round() as u32).max(1), 64]
}

fn script() -> ddi_chat::script::Script {
    ddi_chat::script::Script::builtin("shapes").expect("the shapes' script reads")
}

/// One emote measured: its id, its image's size, the box drawn in the
/// target, and its drawn width over height against its image's.
#[derive(Clone, Debug)]
struct Shape {
    id: String,
    image: [u32; 2],
    cell: [u32; 2],
    drawn: [u32; 2],
    ratio: f64,
    /// How far its width is from its height times its image's shape,
    /// pixels, and its height from its width over that shape.
    off: f64,
    off_h: f64,
}

/// The emotes `chat` says were drawn, measured in `pixels` (a `size`
/// target, RGBA): each one's pixels of its color around where it was
/// drawn (the layer's place taken to the target's by their sizes), those
/// covered by something else, cut by the target's edge or touching
/// another copy of the same emote left out.
fn measure(pixels: &[u8], size: [u32; 2], chat: &ChatDrawn) -> Vec<Shape> {
    let colors = colors();
    let [w, h] = size;
    let layer = if chat.layer == [0, 0] { size } else { chat.layer };
    let sx = w as f32 / layer[0] as f32;
    let sy = h as f32 / layer[1] as f32;
    let at = |x: u32, y: u32| {
        let i = ((y * w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2]]
    };
    let mut out = Vec::new();
    for (k, e) in chat.emotes_drawn.iter().enumerate() {
        let Some(&color) = colors.get(e.id.as_str()) else {
            continue;
        };
        let near = |p: [u8; 3]| p.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 24);
        let [l, t, r, b] = e.rect;
        let rect = [l * sx, t * sy, r * sx, b * sy];
        let (rw, rh) = (rect[2] - rect[0], rect[3] - rect[1]);
        if rw < 6.0 || rh < 6.0 {
            continue;
        }
        // The window searched: the rect and as much again around it.
        let wx0 = (rect[0] - rw * 0.5 - 4.0).max(0.0) as u32;
        let wy0 = (rect[1] - rh * 0.5 - 4.0).max(0.0) as u32;
        let wx1 = ((rect[2] + rw * 0.5 + 4.0) as u32).min(w);
        let wy1 = ((rect[3] + rh * 0.5 + 4.0) as u32).min(h);
        if wx1 <= wx0 + 2 || wy1 <= wy0 + 2 {
            continue;
        }
        let cx = ((rect[0] + rect[2]) / 2.0) as u32;
        let cy = ((rect[1] + rect[3]) / 2.0) as u32;
        if cx >= w || cy >= h || !near(at(cx, cy)) {
            continue;
        }
        let ww = (wx1 - wx0) as usize;
        let mut seen = vec![false; ww * (wy1 - wy0) as usize];
        let mut stack = vec![(cx, cy)];
        seen[(cy - wy0) as usize * ww + (cx - wx0) as usize] = true;
        let (mut x0, mut y0, mut x1, mut y1, mut n) = (cx, cy, cx, cy, 0usize);
        let mut at_edge = false;
        while let Some((x, y)) = stack.pop() {
            n += 1;
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            at_edge |= x == wx0 || y == wy0 || x + 1 == wx1 || y + 1 == wy1;
            let next = [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ];
            for (nx, ny) in next {
                if nx < wx0 || ny < wy0 || nx >= wx1 || ny >= wy1 {
                    continue;
                }
                let i = (ny - wy0) as usize * ww + (nx - wx0) as usize;
                if !seen[i] && near(at(nx, ny)) {
                    seen[i] = true;
                    stack.push((nx, ny));
                }
            }
        }
        let (bw, bh) = (x1 - x0 + 1, y1 - y0 + 1);
        // Covered in part, cut by the screen's edge, or run into another
        // copy of it: not its shape to measure.
        let whole = n as f32 >= 0.92 * (bw * bh) as f32;
        let cut = x0 == 0 || y0 == 0 || x1 + 1 >= w || y1 + 1 >= h || at_edge;
        let other = chat.emotes_drawn.iter().enumerate().any(|(j, o)| {
            j != k && o.id == e.id && {
                let [ol, ot, or, ob] = o.rect;
                let o = [ol * sx, ot * sy, or * sx, ob * sy];
                o[0] < x1 as f32 + 3.0 && o[2] > x0 as f32 - 3.0 && o[1] < y1 as f32 + 3.0 && o[3] > y0 as f32 - 3.0
            }
        });
        // Hidden in part by what is drawn over it (the field, the HUD: a
        // straight edge leaves a whole rectangle): its pixels not the
        // rect the view drew.
        let hidden = (bw as f32 - rw).abs() > 2.0 + 0.02 * rw || (bh as f32 - rh).abs() > 2.0 + 0.02 * rh;
        if !whole || cut || other || hidden || bw < 6 || bh < 6 {
            continue;
        }
        // The image's own shape (as the script makes it), not the atlas's
        // cell's.
        let image = source(&e.id);
        let aspect = f64::from(image[0]) / f64::from(image[1].max(1));
        // A pixel at each side may be lost to the edge's filtering.
        let (dw, dh) = (f64::from(bw) + 1.0, f64::from(bh) + 1.0);
        out.push(Shape {
            id: e.id.clone(),
            image,
            cell: e.image,
            drawn: [bw, bh],
            ratio: (dw / dh) / aspect,
            off: dw - dh * aspect,
            off_h: dh - dw / aspect,
        });
    }
    out
}

/// What a set of measurements comes to: how many, the least, median and
/// greatest drawn shape over the image's, and the worst pixels off.
#[derive(Debug)]
struct Summary {
    n: usize,
    least: f64,
    median: f64,
    most: f64,
    worst_px: f64,
    ids: usize,
}

fn summary(shapes: &[Shape]) -> Summary {
    let mut r: Vec<f64> = shapes.iter().map(|s| s.ratio).collect();
    r.sort_by(f64::total_cmp);
    let ids: std::collections::BTreeSet<&str> = shapes.iter().map(|s| s.id.as_str()).collect();
    Summary {
        n: r.len(),
        least: r.first().copied().unwrap_or(f64::NAN),
        median: r.get(r.len() / 2).copied().unwrap_or(f64::NAN),
        most: r.last().copied().unwrap_or(f64::NAN),
        worst_px: shapes.iter().map(|s| s.off.abs()).fold(0.0, f64::max),
        ids: ids.len(),
    }
}

/// Those whose shape is not their image's within the edges' filtering:
/// within two pixels, and a hundredth of the side, of the width its
/// height gives or of the height its width gives (a pixel's rounding of
/// a short side is several of the long one's).
fn held(shapes: &[Shape]) -> Vec<&Shape> {
    shapes
        .iter()
        .filter(|s| {
            s.off.abs() > 2.0 + 0.01 * f64::from(s.drawn[0]) && s.off_h.abs() > 2.0 + 0.01 * f64::from(s.drawn[1])
        })
        .collect()
}

fn table() -> bool {
    std::env::var_os("DDI_CHAT_SHAPE_TABLE").is_some()
}

fn report(place: &str, shapes: &[Shape], fit: Option<([u32; 2], [u32; 2])>) {
    let s = summary(shapes);
    println!(
        "{place}: {} emotes measured ({} kinds), drawn/image {:.3} {:.3} {:.3} (least, median, most), worst {:.1} px off, layer/target {:?}",
        s.n, s.ids, s.least, s.median, s.most, s.worst_px, fit
    );
    if table() {
        let mut by: BTreeMap<&str, Vec<&Shape>> = BTreeMap::new();
        for sh in shapes {
            by.entry(sh.id.as_str()).or_default().push(sh);
        }
        for (id, v) in by {
            let r: Vec<String> = v.iter().map(|s| format!("{}x{}:{:.3}", s.drawn[0], s.drawn[1], s.ratio)).collect();
            println!("    {id} image {:?} cell {:?}: {}", v[0].image, v[0].cell, r.join(" "));
        }
    }
}

fn config(style: Style) -> ChatConfig {
    ChatConfig {
        level: Level::Messages,
        style,
        names: false,
        emotes_from: ddi_chat::EmotesFrom::TwitchAndOthers,
        opacity: 1.0,
        source: ChatSource::Script(script()),
    }
}

/// A Settings picture's chat as `ddi_shell::stills` draws a chat's tile:
/// a [`SceneChat`] of the shapes played on to its still's moment and
/// drawn into its layer, which the field preview's renderer shows as it
/// draws a scene at `size`; the picture's pixels, the chat drawn and the
/// layer's size against the target's.
fn picture(
    gpu: (&wgpu::Device, &wgpu::Queue),
    preview: &mut FieldPreview,
    painter: &mut ddi_render::Painter,
    size: [u32; 2],
    style: Style,
    reduced: bool,
) -> Shot {
    let (device, queue) = gpu;
    let mut chat = SceneChat::new(config(style), reduced);
    let mut encoder = device.create_command_encoder(&Default::default());
    chat.draw((device, queue, &mut encoder), painter, preview.renderer_mut(), size, None);
    // The field a narrow strip in the middle, the chat's place around it.
    let scene = Scene::new(
        120.0,
        Vec::new(),
        Vec::new(),
        48 * 8,
        48 * 4,
        Framing::Field {
            lane: 0.03,
            at: 0.5,
            receptors: 0.2,
            hud: false,
        },
    );
    preview.draw_scene(device, queue, &mut encoder, size, &scene, None);
    queue.submit(Some(encoder.finish()));
    let texture = preview.texture().expect("drawn").clone();
    let drawn_size = [texture.width(), texture.height()];
    let pixels = gpu::read_rgba(device, queue, &texture);
    assert_eq!(drawn_size, size, "the picture's size");
    let fit = preview.renderer_mut().chat_layer_fit();
    (pixels, chat.drawn(), fit)
}

/// The sizes Settings' pictures are drawn at: a tile, a card's, a dial's
/// at a device scale of 1 and 2, a phone's tile held upright, and a
/// whole screen.
const PICTURES: &[[u32; 2]] = &[
    [1280, 720],
    [708, 396],
    [1408, 792],
    [454, 254],
    [600, 800],
    [1170, 1800],
    [2560, 1440],
];

#[test]
fn a_pictures_emotes_keep_their_images_shape() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let mut preview = FieldPreview::new(&device, &queue, Some(wgpu::TextureFormat::Rgba16Float), &[FONT]);
    preview.set_options(FieldPreviewOptions::default());
    let mut painter = ddi_render::Painter::new(&device, &queue, ddi_render::field_preview::FORMAT);
    let mut wrong = Vec::new();
    let mut measured = 0;
    for &size in PICTURES {
        for (style, reduced) in [(Style::Across, false), (Style::Falling, false), (Style::Across, true)] {
            let (pixels, chat, fit) = picture((&device, &queue), &mut preview, &mut painter, size, style, reduced);
            let place = format!("picture {}x{} {style:?}{}", size[0], size[1], if reduced { " reduced" } else { "" });
            common::shot(&format!("chat-shape-{}.png", place.replace(' ', "-")), &pixels, size);
            let shapes = measure(&pixels, size, &chat);
            report(&place, &shapes, fit);
            measured += shapes.len();
            assert!(shapes.len() >= 3, "{place}: too few emotes measured ({})", shapes.len());
            assert_eq!(fit, Some((size, size)), "{place}: the layer is the picture's size");
            wrong.extend(held(&shapes).into_iter().map(|s| format!("{place}: {s:?}")));
        }
    }
    assert!(measured >= 100, "{measured} measured");
    assert!(wrong.is_empty(), "{} of {measured} off their image's shape:\n{}", wrong.len(), wrong.join("\n"));
}

/// The play's sizes: a window's shapes (16:9, 16:10, 4:3, ultrawide, a
/// phone's upright) at device scales of 1, 2 and 1.5.
const PLAYS: &[([u32; 2], f32)] = &[
    ([1280, 720], 1.0),
    ([2880, 1800], 2.0),
    ([1024, 768], 1.0),
    ([2560, 1080], 1.0),
    ([1170, 2532], 3.0),
    ([1920, 1200], 1.5),
];

/// A solo play of Beatucada autoplayed at `size` (a device scale of
/// `ratio`) with the shapes' chat behind it in `style`: at song seconds
/// 6, 9 and 12, its pixels, the chat drawn and the layer's size against
/// the target's.
fn play(
    size: [u32; 2],
    ratio: f32,
    style: Style,
    reduced: bool,
) -> Option<Vec<Shot>> {
    common::indexes();
    let adapter = common::gpu::adapter_or_skip()?;
    let (device, queue) = gpu::device(&adapter).unwrap();
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let mut settings = Settings {
        twitch_chat: Level::Messages,
        chat_style: style,
        chat_names: false,
        chat_opacity: 100,
        reduced_motion: if reduced { ReducedMotion::On } else { ReducedMotion::Off },
        ..Settings::default()
    };
    settings.dancing_hand = false;
    settings.save();
    ddi_session::chat::set_scripted(Some(script()));
    let (mut ui, env) = common::ui::theme("select", common::ui::lowercase(), size, reduced);
    ui.handle(ddi_ui::UiEvent::Resize {
        size: [size[0] as f32, size[1] as f32],
        ratio,
    });
    ui.update(0.5);
    let mut host = Host::new(Rc::default(), None);
    let clock = common::rig::fake_clock(&mut host);
    let formats = common::gpu::formats();
    let dev = || Device {
        device: &device,
        queue: &queue,
        formats,
    };
    let target = common::gpu::Target::new(&device, size);
    *host.requested.borrow_mut() = Some(Request::song("beatucada", 0, true));
    let mut waited = 0;
    loop {
        host.poll(&mut ui, &env, Some(dev()), 48_000);
        ui.update(0.05);
        if host.prompt_ready() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        waited += 1;
        assert!(waited < 1500, "the song was never read");
    }
    ui.update(0.5);
    common::ui::key(&mut ui, "Enter", "Enter");
    ui.update(0.05);
    host.poll(&mut ui, &env, Some(dev()), 48_000);
    assert!(host.playing(), "playing");
    let mut shots = vec![6.0, 9.0, 12.0].into_iter().peekable();
    let mut out = Vec::new();
    let mut frames = 0;
    while let Some(&next) = shots.peek() {
        let song_t = host.running().map_or(0.0, |p| {
            p.session
                .player
                .judge_time(ddi_platform::HostTime(clock.load(Ordering::SeqCst) as f64 / 1e9))
        });
        let step = (1e9 / 60.0) as u64;
        let now = clock.fetch_add(step, Ordering::SeqCst) + step;
        let mut encoder = device.create_command_encoder(&Default::default());
        host.draw_play(
            &dev(),
            &mut encoder,
            &target.srgb,
            Some(&target.plain),
            size,
            ddi_platform::HostTime(now as f64 / 1e9),
            &mut ui,
            &env,
        );
        queue.submit(Some(encoder.finish()));
        if frames % 30 == 0 {
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
        }
        frames += 1;
        assert!(frames < 60 * 60, "the play never reached {next} s");
        if song_t >= next {
            shots.next();
            let _ = device.poll(wgpu::PollType::wait_indefinitely());
            let pixels = gpu::read_rgba(&device, &queue, &target.texture);
            let chat = host.chat_drawn().expect("the chat drawn");
            out.push((pixels, chat, host.chat_layer_fit()));
        }
    }
    ddi_session::chat::set_scripted(None);
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    Some(out)
}

#[test]
fn a_plays_emotes_keep_their_images_shape() {
    let mut wrong = Vec::new();
    let mut measured = 0;
    let only: Option<usize> = std::env::var("DDI_CHAT_SHAPE_PLAY").ok().and_then(|v| v.parse().ok());
    for (i, &(size, ratio)) in PLAYS.iter().enumerate() {
        if only.is_some_and(|o| o != i) {
            continue;
        }
        let cases: &[(Style, bool)] = if i == 0 {
            &[(Style::Across, false), (Style::Falling, false), (Style::Across, true)]
        } else {
            &[(Style::Across, false)]
        };
        for &(style, reduced) in cases {
            let Some(shots) = play(size, ratio, style, reduced) else {
                return;
            };
            let place = format!(
                "play {}x{} @{ratio} {style:?}{}",
                size[0],
                size[1],
                if reduced { " reduced" } else { "" }
            );
            let mut all = Vec::new();
            for (k, (pixels, chat, fit)) in shots.iter().enumerate() {
                common::shot(&format!("chat-shape-{}-{k}.png", place.replace([' ', '@'], "-")), pixels, size);
                assert_eq!(*fit, Some((size, size)), "{place}: the layer is the target's size");
                all.extend(measure(pixels, size, chat));
            }
            report(&place, &all, shots.first().and_then(|s| s.2));
            measured += all.len();
            assert!(all.len() >= 3, "{place}: too few emotes measured ({})", all.len());
            wrong.extend(held(&all).into_iter().map(|s| format!("{place}: {s:?}")));
        }
    }
    assert!(wrong.is_empty(), "{} of {measured} off their image's shape:\n{}", wrong.len(), wrong.join("\n"));
}
