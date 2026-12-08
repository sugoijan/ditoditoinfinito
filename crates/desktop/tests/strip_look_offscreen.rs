//! Code review 3 (settings-pictures, finding 1): a strip scene (Receptor
//! snap's still: three frames round a note's arrival beside a live pane)
//! keeps its cells while it is drawn again under the same scene; what it
//! kept is let go once the skin or any option it was drawn under
//! changes, so that its still under another skin, or another background
//! brightness, is the same, byte for byte, as the same still drawn by
//! stills that never drew it before. Offscreen on this machine's GPU,
//! without a sound device; skipped where there is none (CI).

mod common;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use ddi_desktop::field_preview::Load;
use ddi_desktop::gpu;
use ddi_render::cosmic::CosmicRasterizer;
use ddi_shell::stills::Stills;
use ddi_ui::screens::chooser::{self, Still, StillsInbox};
use ddi_ui::state::settings::Settings;

/// Receptor snap's still under `settings`.
fn snap(source: &str, settings: Settings) -> Still {
    let (settings, scene) = ddi_ui::screens::options_scenes::scene_of("receptor_snap", settings).expect("a scene");
    Still {
        source: source.into(),
        settings,
        size: [480, 270],
        phrase: None,
        live: false,
        generated: false,
        scene: Some(scene),
        beside: None,
    }
}

/// A texture's bytes, whatever its format.
fn bytes(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
    let texel = texture.format().block_copy_size(None).expect("a plain format");
    let row = texture.width() * texel;
    let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("es-readback"),
        size: u64::from(padded * texture.height()),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(texture.height()),
            },
        },
        texture.size(),
    );
    queue.submit(Some(encoder.finish()));
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    let data = slice.get_mapped_range().expect("read back");
    let mut out = Vec::with_capacity((row * texture.height()) as usize);
    for y in 0..texture.height() {
        let start = (y * padded) as usize;
        out.extend_from_slice(&data[start..start + row as usize]);
    }
    out
}

/// Stills as desktop's frame runs them.
struct Rig {
    stills: Stills<Load>,
    inbox: StillsInbox,
    owner: Rc<()>,
    clock: Rc<Cell<f64>>,
}

impl Rig {
    fn new() -> Rig {
        let mut stills = Stills::default();
        stills.set_text(Box::new(|| {
            ddi_shell::stills::Text::Ready(Box::new(CosmicRasterizer::with_families(&gpu::faces(), true)))
        }));
        Rig {
            stills,
            inbox: StillsInbox::default(),
            owner: Rc::new(()),
            clock: Rc::new(Cell::new(0.0)),
        }
    }

    /// `asked` drawn, each picture (a live tile's frame by its live source)
    /// read back once given.
    fn draw(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, asked: Vec<Still>) -> HashMap<String, Vec<u8>> {
        let want: Vec<String> = asked
            .iter()
            .map(|s| if s.live { chooser::live_source(&s.source) } else { s.source.clone() })
            .collect();
        self.inbox.push(chooser::Stills {
            stills: asked,
            drawn: Default::default(),
            clock: self.clock.clone(),
            warm: false,
            owner: Rc::downgrade(&self.owner),
        });
        let mut got = HashMap::new();
        for _ in 0..common::SKIN_FRAMES {
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
            let given = self.stills.frame(
                &mut self.inbox,
                device,
                queue,
                &mut encoder,
                Some(wgpu::TextureFormat::Rgba16Float),
                Load::start,
                |prepared| {
                    let mut staged = ddi_shell::stage::StagedSkin::new(
                        prepared.play,
                        prepared.images,
                        Box::new(|_: ddi_desktop::play::view::Rgba| {}),
                    );
                    Box::new(move |preview, device, queue, budget| staged.step(preview, device, queue, budget))
                },
            );
            queue.submit(Some(encoder.finish()));
            for (source, texture) in given {
                if want.contains(&source) {
                    got.insert(source, bytes(device, queue, &texture));
                }
            }
            ddi_shell::picture_emotes::pump();
            if want.iter().all(|w| got.contains_key(w)) {
                return got;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("never drawn: {:?}", want.iter().filter(|w| !got.contains_key(*w)).collect::<Vec<_>>());
    }
}

/// The snap's still under one skin, then under another (and under
/// another brightness), on the same stills: each the same as drawn fresh.
#[test]
fn a_strip_drawn_again_under_another_look_shows_that_look() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    let skin = |key: &str| Settings {
        noteskin: Some(key.into()),
        bg_brightness: 0.6,
        ..Settings::default()
    };
    let infinito = snap("snap/infinito", skin("bundled:dance/infinito"));
    let delta = snap("snap/delta", skin("bundled:dance/delta"));
    let dimmer = snap(
        "snap/dimmer",
        Settings {
            bg_brightness: 0.2,
            ..skin("bundled:dance/delta")
        },
    );
    let fresh = |still: &Still| Rig::new().draw(&device, &queue, vec![still.clone()]).remove(&still.source).unwrap();
    let (fresh_delta, fresh_dimmer, fresh_infinito) = (fresh(&delta), fresh(&dimmer), fresh(&infinito));
    assert_ne!(fresh_delta, fresh_infinito, "two skins' stills differ");
    assert_ne!(fresh_delta, fresh_dimmer, "two brightnesses' stills differ");
    let mut after = Rig::new();
    after.draw(&device, &queue, vec![infinito]);
    let drawn = after.draw(&device, &queue, vec![delta.clone()]);
    let changed = |a: &[u8], b: &[u8]| a.chunks(8).zip(b.chunks(8)).filter(|(a, b)| a != b).count();
    let n = changed(&fresh_delta, &drawn[&delta.source]);
    assert_eq!(n, 0, "{n} texels of the skin before");
    let drawn = after.draw(&device, &queue, vec![dimmer.clone()]);
    let n = changed(&fresh_dimmer, &drawn[&dimmer.source]);
    assert_eq!(n, 0, "{n} texels of the brightness before");
}
