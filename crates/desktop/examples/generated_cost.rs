//! What a generated background's frame costs, and pictures of it (round
//! SK, `docs/plans/ui-levels.md` section 40): the generated backgrounds'
//! pass (`ddi_render::generative`) drawing a look into a texture of its
//! own, with no window, sound or song.
//!
//! - `cost`: each look at 1280×720 and 3840×2160, `DDI_COST_FRAMES`
//!   frames each (default 300), every frame submitted and waited for, so
//!   the time is the GPU's (a relative measure: the machine's load
//!   counts); the still sky's line is what holding it costs, nothing a
//!   frame once drawn.
//! - `pictures DIR`: the sky at a few sizes and shapes, PNG.
//! - `frames DIR SECONDS FPS W H [still]`: the living sky's frames (or
//!   the still one's), PNG, for a clip.
//!
//! `cargo run -p ddi-desktop --release --example generated_cost -- cost`
//! (scratch `DDI_HOME`, GPU required).
use std::time::Instant;

use ddi_library::generative::{Look, Palette, Signals};
use ddi_library::music::BANDS;
use ddi_render::generative::{FORMAT, Frame, GenerativePipeline};

fn env<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

/// A texture the pass draws into and the example reads back.
fn target(device: &wgpu::Device, [w, h]: [u32; 2]) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("generated-cost"),
        size: wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// Music of a middling loudness, every band at half.
fn signals(t: f64) -> Signals {
    let mut s = Signals::beat_only(t, t * 2.0);
    s.loudness = 0.5;
    s.lines = [0.5; BANDS];
    s.bars = [0.5; ddi_library::generative::BAR_COUNT];
    s.peaks = [0.6; ddi_library::generative::BAR_COUNT];
    s
}

fn frame(look: Look, s: &Signals) -> Frame<'_> {
    Frame {
        look,
        palette: Palette::Ink,
        signals: s,
        light: 1.0,
        picture: false,
        picture_brightness: 1.0,
    }
}

fn save(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    path: &std::path::Path,
) {
    let rgba = ddi_desktop::gpu::read_rgba(device, queue, texture);
    image::RgbaImage::from_raw(texture.width(), texture.height(), rgba)
        .expect("read")
        .save(path)
        .expect("saved");
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let instance = ddi_desktop::gpu::instance();
    let adapter = ddi_desktop::gpu::adapter(&instance, None).ok_or("GPU required")?;
    let (device, queue) = ddi_desktop::gpu::device(&adapter)?;
    let mut pipeline = GenerativePipeline::new(&device, &queue);
    let draw = |pipeline: &mut GenerativePipeline, texture: &wgpu::Texture, f: &Frame| {
        let view = texture.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        pipeline.draw(
            &queue,
            &mut encoder,
            &view,
            [texture.width(), texture.height()],
            f,
        );
        queue.submit(Some(encoder.finish()));
    };
    match args.first().map(String::as_str) {
        Some("pictures") => {
            let dir = std::path::PathBuf::from(args.get(1).ok_or("pictures DIR")?);
            std::fs::create_dir_all(&dir)?;
            for (name, size) in [
                ("1280x720", [1280, 720]),
                ("3840x2160", [3840, 2160]),
                ("320x180", [320, 180]),
                ("phone-upright-720x1560", [720, 1560]),
                ("ultrawide-2560x1080", [2560, 1080]),
            ] {
                let texture = target(&device, size);
                let s = Signals::beat_only(0.0, 0.0);
                draw(&mut pipeline, &texture, &frame(Look::Sky, &s));
                save(
                    &device,
                    &queue,
                    &texture,
                    &dir.join(format!("sky-{name}.png")),
                );
            }
        }
        Some("frames") => {
            let dir = std::path::PathBuf::from(args.get(1).ok_or("frames DIR")?);
            let seconds: f64 = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(6.0);
            let fps: f64 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(30.0);
            let w: u32 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(1280);
            let h: u32 = args.get(5).and_then(|s| s.parse().ok()).unwrap_or(720);
            let still = args.get(6).is_some_and(|s| s == "still");
            std::fs::create_dir_all(&dir)?;
            let texture = target(&device, [w, h]);
            let n = (seconds * fps).round() as usize;
            for i in 0..n {
                let t = if still { 0.0 } else { i as f64 / fps };
                let s = Signals::beat_only(t, t * 2.0);
                draw(&mut pipeline, &texture, &frame(Look::Sky, &s));
                save(&device, &queue, &texture, &dir.join(format!("{i:04}.png")));
            }
        }
        Some("cost") | None => {
            let frames: usize = env("DDI_COST_FRAMES", 300);
            println!("look\tsize\tms a frame (mean)\tms (median)");
            for size in [[1280u32, 720u32], [3840, 2160]] {
                let texture = target(&device, size);
                for look in Look::ALL {
                    let mut times = Vec::with_capacity(frames);
                    for i in 0..frames + 10 {
                        let s = signals(i as f64 / 60.0);
                        let start = Instant::now();
                        draw(&mut pipeline, &texture, &frame(look, &s));
                        let _ = device.poll(wgpu::PollType::wait_indefinitely());
                        if i >= 10 {
                            times.push(start.elapsed().as_secs_f64() * 1000.0);
                        }
                    }
                    let mean = times.iter().sum::<f64>() / times.len() as f64;
                    times.sort_by(f64::total_cmp);
                    let median = times[times.len() / 2];
                    println!("{look:?}\t{}x{}\t{mean:.3}\t{median:.3}", size[0], size[1]);
                }
                // The still sky, held: drawn once, then nothing.
                println!(
                    "Sky (still, held)\t{}x{}\t0 after its first frame\t0",
                    size[0], size[1]
                );
            }
            // An empty submission and wait, for the floor under every line.
            let mut times = Vec::new();
            for _ in 0..frames {
                let start = Instant::now();
                queue.submit(Some(
                    device.create_command_encoder(&Default::default()).finish(),
                ));
                let _ = device.poll(wgpu::PollType::wait_indefinitely());
                times.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(f64::total_cmp);
            println!(
                "(an empty submission)\t-\t{:.3}\t{:.3}",
                times.iter().sum::<f64>() / times.len() as f64,
                times[times.len() / 2]
            );
        }
        Some(other) => return Err(format!("unknown mode {other}").into()),
    }
    Ok(())
}
