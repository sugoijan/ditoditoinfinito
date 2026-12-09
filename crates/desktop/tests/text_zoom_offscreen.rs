//! Text drawn at a zoom other than its run's own (a part of a screen
//! drawn smaller or larger, as Settings' pictures of a room do) samples
//! its own cell of the atlas page alone: nothing another run left on
//! the page, nor the ink of the run beside it, shows as a faint dash
//! beside its lines. At a zoom of 1 a run's texels land on the pixels one
//! for one, exactly as the rasterizer drew them. Skipped where there is
//! no GPU adapter (CI).

mod common;

use ddi_actor::text::TextStyle;
use ddi_desktop::gpu;
use ddi_render::cosmic::CosmicRasterizer;
use ddi_render::draw2d::{Affine, Blend, Command, Mask, TextRun};
use ddi_render::text_atlas::PAD;
use ddi_render::{DrawList, Painter, RunRasterizer as _};

/// Rows of 4096 bytes, as copies want them.
const SIZE: [u32; 2] = [1024, 1024];
/// Physical pixels a unit, as on a Mac's screen.
const SCALE: f32 = 2.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

const TEXT: &str = "Mossy Accordion gjpq";

/// The zooms a picture draws a part of a screen at: from half to twice,
/// most between the quarter octaves runs are drawn at.
const ZOOMS: [f32; 10] = [0.5, 0.62, 0.73, 0.8, 0.915, 1.1, 1.31, 1.5, 1.77, 2.0];

fn style() -> TextStyle {
    TextStyle::new("Iosevka Term, Menlo, monospace", 14.0)
}

fn run(text: &str, style: &TextStyle, transform: Affine) -> Command {
    Command::Text(TextRun {
        curve: None,
        text: text.into(),
        style: style.clone(),
        transform,
        color: [1.0; 4],
        blend: Blend::Normal,
        mask: Mask::None,
        perspective: None,
        blur: [0.0; 2],
    })
}

/// `list` drawn on black by `painter`, as one frame: RGBA rows.
fn draw(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    painter: &mut Painter,
    list: &DrawList,
) -> Vec<u8> {
    let target = common::gpu::Target::new(device, SIZE);
    let mut encoder = device.create_command_encoder(&Default::default());
    painter.draw(
        device,
        queue,
        &mut encoder,
        &target.plain,
        SIZE,
        SCALE,
        Some(wgpu::Color::BLACK),
        list,
        &mut |_, _| {},
    );
    queue.submit(Some(encoder.finish()));
    painter.submitted();
    target.read(device, queue)
}

fn red(pixels: &[u8], x: u32, y: u32) -> u8 {
    pixels[((y * SIZE[0] + x) * 4) as usize]
}

/// The scale a run is set at for a zoom, as the painter rounds it (a
/// quarter of an octave).
fn run_scale(zoom: f32) -> f32 {
    SCALE * ((zoom.log2() * 4.0).round() / 4.0).exp2()
}

/// Where each zoom's run goes: its own row, at a place that is no whole
/// pixel.
fn placed(zoom_index: usize) -> Affine {
    let z = ZOOMS[zoom_index];
    Affine::scale(z, z).then(Affine::translate(10.37, 9.61 + 48.0 * zoom_index as f32))
}

/// Each zoom's run's ink on the target, in pixels: left, top, right,
/// bottom.
fn ink_boxes(raster: &mut CosmicRasterizer) -> Vec<[f32; 4]> {
    let style = style();
    (0..ZOOMS.len())
        .map(|i| {
            let r = run_scale(ZOOMS[i]);
            let m = raster.measure(TEXT, &style, r);
            let t = placed(i);
            let base = m.baseline / r;
            let a = t.apply([m.ink[0] / r, base + m.ink[1] / r]);
            let b = t.apply([m.ink[2] / r, base + m.ink[3] / r]);
            [a[0] * SCALE, a[1] * SCALE, b[0] * SCALE, b[1] * SCALE]
        })
        .collect()
}

fn zoomed_runs() -> DrawList {
    let mut list = DrawList::new();
    let style = style();
    for i in 0..ZOOMS.len() {
        list.push(run(TEXT, &style, placed(i)));
    }
    list
}

/// Pixels lit outside every run's ink (by more than `margin` pixels, the
/// filter's reach): (x, y, red), the brightest first.
fn stray(pixels: &[u8], boxes: &[[f32; 4]], margin: f32) -> Vec<(u32, u32, u8)> {
    let mut out = Vec::new();
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let v = red(pixels, x, y);
            if v <= 2 {
                continue;
            }
            let (cx, cy) = (x as f32 + 0.5, y as f32 + 0.5);
            let inside = boxes.iter().any(|b| {
                cx >= b[0] - margin
                    && cx <= b[2] + margin
                    && cy >= b[1] - margin
                    && cy <= b[3] + margin
            });
            if !inside {
                out.push((x, y, v));
            }
        }
    }
    out.sort_by_key(|p| std::cmp::Reverse(p.2));
    out
}

/// A page full of ink, then forgotten as a change of fonts or language
/// forgets it (its texture kept, its runs drawn again where they land):
/// runs drawn at fractional zooms over it show nothing of it, and draw
/// what they draw on a fresh page.
#[test]
fn a_zoomed_run_shows_nothing_beside_its_own_ink() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).expect("device");
    let faces = CosmicRasterizer::with_families(&gpu::faces(), true);
    let mut measure = faces.sibling();
    let boxes = ink_boxes(&mut measure);

    // On a fresh page, beside the other runs alone.
    let mut fresh = Painter::new(&device, &queue, FORMAT);
    fresh.set_rasterizer(Box::new(faces.sibling()));
    let clean = draw(&device, &queue, &mut fresh, &zoomed_runs());
    let lit: u32 = clean.chunks(4).map(|p| u32::from(p[0] > 128)).sum();
    assert!(lit > 2_000, "the runs are drawn: {lit} pixels lit");
    let fresh_stray = stray(&clean, &boxes, 2.0);
    assert!(
        fresh_stray.is_empty(),
        "on a fresh page: {} pixels lit outside the runs' ink, the brightest {:?}",
        fresh_stray.len(),
        &fresh_stray[..fresh_stray.len().min(8)]
    );

    // A page of solid blocks, then its runs forgotten.
    let mut painter = Painter::new(&device, &queue, FORMAT);
    painter.set_rasterizer(Box::new(faces.sibling()));
    let block = TextStyle::new("Iosevka Term, Menlo, monospace", 40.0);
    let mut blocks = DrawList::new();
    for n in 0..40 {
        let text = "\u{2588}".repeat(6 + n % 7) + &" ".repeat(n / 7);
        blocks.push(run(&text, &block, Affine::translate(0.0, 0.0)));
    }
    let _ = draw(&device, &queue, &mut painter, &blocks);
    painter.set_rasterizer(Box::new(faces.sibling()));
    let over = draw(&device, &queue, &mut painter, &zoomed_runs());
    let found = stray(&over, &boxes, 2.0);
    assert!(
        found.is_empty(),
        "over a page used before: {} pixels lit outside the runs' ink, the brightest {:?}",
        found.len(),
        &found[..found.len().min(8)]
    );
    let moved = clean
        .chunks(4)
        .zip(over.chunks(4))
        .filter(|(a, b)| a[0].abs_diff(b[0]) > 1)
        .count();
    assert_eq!(
        moved, 0,
        "the runs draw alike on a fresh page and on one used before"
    );
}

/// At a zoom of 1 each texel of a run lands on one pixel, as the
/// rasterizer drew it, at its pen rounded to a whole pixel.
#[test]
fn an_unzoomed_run_draws_its_texels_one_for_one() {
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).expect("device");
    let faces = CosmicRasterizer::with_families(&gpu::faces(), true);
    let style = style();
    let (x, y) = (20.3, 30.7);
    let mut list = DrawList::new();
    list.push(run(TEXT, &style, Affine::translate(x, y)));
    let mut painter = Painter::new(&device, &queue, FORMAT);
    painter.set_rasterizer(Box::new(faces.sibling()));
    let pixels = draw(&device, &queue, &mut painter, &list);

    // The run as the cache lays it out (`text_atlas::RunCache::place`),
    // drawn by a rasterizer of its own into a cell at the page's corner.
    let mut own = faces.sibling();
    let m = own.measure(TEXT, &style, SCALE);
    let left = (-m.ink[0]).max(0.0).ceil() as u32;
    let top = (-m.ink[1]).max(0.0).ceil() as u32;
    let right = m.ink[2].max(m.advance).max(0.0).ceil() as u32;
    let bottom = m.ink[3].max(0.0).ceil() as u32;
    let (w, h) = (left + right + 2 * PAD, top + bottom + 2 * PAD);
    let pen = [(PAD + left) as f32, (PAD + top) as f32];
    let cell = ddi_render::atlas::PageRect {
        x: 0,
        y: 0,
        width: w,
        height: h,
    };
    own.draw(TEXT, &style, SCALE, pen, cell);
    let texels = own.staging();
    let page = ddi_render::text_atlas::PAGE;
    // The cell's top left on the target.
    let ox = (x * SCALE).round() as i64 - i64::from(PAD + left);
    let oy = ((y + m.baseline / SCALE) * SCALE).round() as i64 - i64::from(PAD + top);
    let mut ink = 0u64;
    for py in 0..SIZE[1] {
        for px in 0..SIZE[0] {
            let (i, j) = (i64::from(px) - ox, i64::from(py) - oy);
            let want = if (0..i64::from(w)).contains(&i) && (0..i64::from(h)).contains(&j) {
                texels[(j as u32 * page + i as u32) as usize]
            } else {
                0
            };
            ink += u64::from(want);
            let got = red(&pixels, px, py);
            assert!(
                got.abs_diff(want) <= 1,
                "pixel {px},{py}: {got}, the rasterizer's texel {want}"
            );
        }
    }
    assert!(ink > 20_000, "the run has ink: {ink}");
}
