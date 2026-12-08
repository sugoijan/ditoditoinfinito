//! Code review 3 (settings-pictures, finding 3): a chat's still on a
//! shell whose text never comes (the web's canvas text refused) is drawn
//! without its chat rather than wait for ever, and the stills behind it
//! are drawn too. Offscreen on this machine's GPU, without a sound
//! device; skipped where there is none (CI).

mod common;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use ddi_desktop::field_preview::Load;
use ddi_desktop::gpu;
use ddi_shell::stills::Stills;
use ddi_ui::screens::chooser::{self, Still, StillsInbox};
use ddi_ui::state::settings::Settings;

fn chat_still(source: &str) -> Still {
    let (settings, scene) = ddi_ui::screens::options_battle::chat(Settings {
        twitch_chat: ddi_chat::Level::Messages,
        ..Settings::default()
    });
    Still {
        source: source.into(),
        settings,
        size: [320, 180],
        phrase: None,
        live: false,
        generated: false,
        scene: Some(scene),
        beside: None,
    }
}

fn plain(source: &str) -> Still {
    Still {
        source: source.into(),
        settings: Settings::default(),
        size: [200, 150],
        phrase: None,
        live: false,
        generated: false,
        scene: None,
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
        // A shell whose text never comes (the web's canvas refused).
        stills.set_text(Box::new(|| ddi_shell::stills::Text::Never));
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

#[test]
fn a_chat_still_without_text_is_drawn_and_lets_the_rest_through() {
    common::indexes();
    let Some(adapter) = common::gpu::adapter_or_skip() else {
        return;
    };
    let (device, queue) = gpu::device(&adapter).unwrap();
    ddi_shell::picture_emotes::install(Box::new(ddi_desktop::chat::PictureIo::default()));
    let got = Rig::new().draw(&device, &queue, vec![chat_still("text/chat"), plain("text/plain")]);
    assert_eq!(got.len(), 2);
}
