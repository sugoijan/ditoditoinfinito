//! The painter (`ddi_render`'s 2D pass) on desktop: over a window's
//! surface, or into a texture for the offscreen test. Text is
//! cosmic-text's with the bundled faces (the HUD's numbers, the theme's
//! Iosevka Term) and the system's fonts behind them (P4). Menus are drawn
//! in encoded values (P11), so the surface's format is a plain one, not
//! sRGB. Images are decoded on other threads when a frame asks for them
//! ([`crate::images::Loader`]); a frame after they are in shows them.

use ddi_render::cosmic::{Bundled, CosmicRasterizer};
use ddi_render::{DrawList, Painter};
use ddi_ui::Ui;

/// The developer screen's background (the web's, `components::ui_dev`).
pub const CLEAR: wgpu::Color = wgpu::Color {
    r: 12.0 / 255.0,
    g: 12.0 / 255.0,
    b: 18.0 / 255.0,
    a: 1.0,
};

/// The bundled faces under the families styles name them by: the HUD's
/// numbers and the theme's text face (the web registers the same files
/// under the same names, `crates/web/src/web/text.rs`).
const THEME_FACES: &[(&str, &[u8])] = &[
    ("Iosevka Custom", ddi_render::HUD_FONT),
    (
        "Iosevka Term",
        include_bytes!("../../../assets/fonts/IosevkaTerm-Regular-latin.ttf"),
    ),
    (
        "Iosevka Term",
        include_bytes!("../../../assets/fonts/IosevkaTerm-Italic-latin.ttf"),
    ),
    (
        "Iosevka Term",
        include_bytes!("../../../assets/fonts/IosevkaTerm-SemiBold-latin.ttf"),
    ),
    (
        "Iosevka Term",
        include_bytes!("../../../assets/fonts/IosevkaTerm-Bold-latin.ttf"),
    ),
];

/// Every bundled face: the theme's, then each language's
/// (`ddi_l10n::FACES`, Noto Sans CJK JP's cuts), at the weights the
/// theme asks for them by, always there (a language's font stack names
/// them; in another language they back the system's fonts up).
pub fn faces() -> Vec<Bundled<'static>> {
    let theme = THEME_FACES.iter().map(|&(family, bytes)| Bundled {
        family,
        bytes,
        weight: None,
    });
    let languages = ddi_l10n::FACES.iter().map(|f| Bundled {
        family: f.family,
        bytes: f.bytes,
        weight: Some(f.weight),
    });
    theme.chain(languages).collect()
}

/// The native backends.
pub fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::PRIMARY,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    })
}

pub fn adapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'_>>,
) -> Option<wgpu::Adapter> {
    // CI: none, as on a machine without a GPU (a runner's software or
    // virtual adapter would run the GPU tests on pictures they were not
    // checked against).
    if std::env::var_os("DDI_NO_GPU").is_some() {
        return None;
    }
    crate::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: surface,
        force_fallback_adapter: false,
        apply_limit_buckets: false,
    }))
    .ok()
}

pub fn device(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), String> {
    crate::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("ddi-desktop"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .map_err(|e| format!("request_device failed: {e:?}"))
}

/// The plain (not sRGB) variant of what the surface offers.
pub fn plain_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    formats
        .iter()
        .copied()
        .find(|f| !f.is_srgb())
        .or_else(|| formats.first().map(|f| f.remove_srgb_suffix()))
}

/// What is drawn before the UI in a frame ([`Gpu::draw_over`]).
pub type Scene<'a> = dyn FnMut(&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder) + 'a;

/// The UI's draw list on the device.
/// Drawing Settings' pictures ahead, as desktop follows it (round PL).
#[derive(Default)]
struct Ahead {
    /// Open last frame; the screens let it then; the switch off (read as
    /// the screens' answer changes); what the list was made from.
    open: bool,
    screens: bool,
    off: Option<bool>,
    key: Option<u64>,
    /// The screen's size and scale the list was last looked at for
    /// while open (code review 4: a resize or a change of scale makes
    /// it again, no input coming with it).
    viewport: Option<[f32; 4]>,
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub painter: Painter,
    list: DrawList,
    images: crate::images::Loader,
    /// Options' field preview, where the screen shows it.
    pub field: crate::field_preview::Field,
    /// Song select's preview movie (`#PREVIEWVID`).
    pub movie: crate::preview_movie::PreviewMovieHost,
    /// The chart editor's field in the player's skin.
    pub editor: crate::editor_field::EditorFieldHost,
    /// The chart editor's audio view.
    pub editor_audio: crate::editor_audio::EditorAudioHost,
    /// The start prompt's generated still, drawn when asked for.
    pub stills: ddi_shell::generative::Stills,
    /// A chooser's stills (`ddi_shell::stills`), kept for the run, and
    /// the requests for them until the next frame (merged as the web's).
    pub chooser: ddi_shell::stills::Stills<crate::field_preview::Load>,
    stills_asked: ddi_ui::screens::chooser::StillsInbox,
    /// Drawing Settings' pictures ahead (round PL, [`Gpu::follow_ahead`]).
    ahead: Ahead,
    /// The menus' fonts, while their thread reads them (`crate::fonts`).
    fonts_coming: Option<std::sync::mpsc::Receiver<CosmicRasterizer>>,
    /// A frame was drawn with the menus' fonts.
    fonts_drawn: bool,
    /// Images asked for, and put on the device (or failed), so far.
    asked: usize,
    got: usize,
}

/// What makes Settings' pictures' text (their lyrics, a stage's words, a
/// chat): the fonts read on a thread (`rx`), each painter that asks given
/// a sibling of them (code review 3: the first alone was given them, a
/// second read the system's fonts on the frame; the first could wait on
/// the thread). Until they are in, the picture waits a frame
/// ([`ddi_shell::stills::Text::Later`]); a thread that ended without
/// them is started again by `again`, never on the frame.
pub fn text_maker(
    rx: std::sync::mpsc::Receiver<CosmicRasterizer>,
    again: fn() -> std::sync::mpsc::Receiver<CosmicRasterizer>,
) -> ddi_shell::stills::TextMaker {
    use ddi_shell::stills::Text;
    use std::sync::mpsc::TryRecvError;
    let mut rx = rx;
    let mut fonts: Option<CosmicRasterizer> = None;
    Box::new(move || {
        if fonts.is_none() {
            match rx.try_recv() {
                Ok(f) => fonts = Some(f),
                Err(TryRecvError::Empty) => return Text::Later,
                Err(TryRecvError::Disconnected) => {
                    rx = again();
                    return Text::Later;
                }
            }
        }
        match &fonts {
            Some(f) => Text::Ready(Box::new(f.sibling())),
            None => Text::Later,
        }
    })
}

/// The fonts read for Settings' pictures' text on a thread of their own
/// (round PX-C: the system's fonts read on the frame held it near 100 ms).
fn read_text() -> std::sync::mpsc::Receiver<CosmicRasterizer> {
    crate::os::background("ddi-lyric-text", None, || {
        crate::start_log::span("fonts read again for scenes' lyrics", || {
            let mut raster = CosmicRasterizer::with_families(&faces(), true);
            // Its faces found and read for the lyric's words in both
            // scripts, as its first measure would on the frame.
            let style = ddi_actor::text::TextStyle::new(ddi_render::lyrics::FONT, 40.0);
            for words in ["Under the neon rain", "ネオンの雨の下で"] {
                ddi_render::RunRasterizer::measure(&mut raster, words, &style, 1.0);
            }
            raster
        })
    })
}

impl Gpu {
    pub fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Gpu {
        use crate::start_log::span;
        let mut painter = span("painter made (its pipelines)", || {
            Painter::new(&device, &queue, format)
        });
        // The fonts: in from the thread that reads them before the window
        // (`crate::fonts`), or coming (the painter draws no text until
        // they are: the loader's first frame needs none), or read here
        // where no thread was started (a run with no window).
        let fonts_coming = match crate::fonts::menus() {
            crate::fonts::Menus::In(fonts) => {
                painter.set_rasterizer(fonts);
                None
            }
            crate::fonts::Menus::Coming(rx) => Some(rx),
            crate::fonts::Menus::NotStarted => {
                let fonts = span("fonts read (the system's and the bundled)", || {
                    CosmicRasterizer::with_families(&faces(), true)
                });
                painter.set_rasterizer(Box::new(fonts));
                None
            }
        };
        let mut chooser = ddi_shell::stills::Stills::default();
        // Settings' pictures' emotes (round EM): the bundled ones read in
        // place, real ones fetched only where this run may ask.
        ddi_shell::picture_emotes::install(Box::new(crate::chat::PictureIo::default()));
        // A scene's lyrics (round PX-A), drawn as a play's are: the fonts
        // thread's sibling, else read on a thread of their own from here,
        // taken when a lyric first asks, long after.
        let rx = crate::fonts::lyrics().unwrap_or_else(read_text);
        chooser.set_text(text_maker(rx, read_text));
        // The Generated background's tiles' music and the scenes' song
        // picture, made once a run on threads (`crate::chooser_music`).
        chooser.set_sources(ddi_shell::stills::Sources {
            music: Box::new(crate::chooser_music::music),
            picture: Box::new(crate::chooser_music::picture),
        });
        Gpu {
            device,
            queue,
            painter,
            list: DrawList::new(),
            images: crate::images::Loader::new(),
            field: Default::default(),
            movie: Default::default(),
            editor: Default::default(),
            editor_audio: Default::default(),
            stills: Default::default(),
            chooser,
            ahead: Ahead::default(),
            stills_asked: Default::default(),
            fonts_coming,
            fonts_drawn: false,
            asked: 0,
            got: 0,
        }
    }

    /// Whether a frame was drawn with the menus' fonts.
    pub fn fonts_drawn(&self) -> bool {
        self.fonts_drawn
    }

    /// Images asked for so far.
    pub fn images_asked(&self) -> usize {
        self.asked
    }

    /// Images put on the device (or failed) so far.
    pub fn images_in(&self) -> usize {
        self.got
    }

    /// Whether the menus' fonts are in (the painter draws text).
    pub fn fonts_in(&self) -> bool {
        self.fonts_coming.is_none()
    }

    /// The menus' fonts put on the painter once the thread has them
    /// (`crate::fonts`); whether they came now.
    fn take_fonts(&mut self) -> bool {
        let Some(rx) = &self.fonts_coming else {
            return false;
        };
        let fonts = match crate::fonts::try_take(rx) {
            crate::fonts::Taken::Fonts(fonts) => fonts,
            crate::fonts::Taken::NotYet => return false,
            // The thread is gone without them: read here.
            crate::fonts::Taken::Never => Box::new(crate::start_log::span(
                "fonts read (their thread failed)",
                || CosmicRasterizer::with_families(&faces(), true),
            )),
        };
        crate::start_log::mark("fonts in: the menus' text drawn");
        self.painter.set_rasterizer(fonts);
        self.fonts_coming = None;
        true
    }

    /// A chooser's stills (none: given up), taken at the next frame:
    /// those drawn before given the painter then at once.
    pub fn want_stills(&mut self, wanted: &ddi_ui::screens::chooser::Stills) {
        self.stills_asked.push(wanted.clone());
    }

    /// Those of the stills asked since the last frame kept already, given
    /// the painter at once ([`ddi_shell::stills::Stills::give_kept`]):
    /// whether any was.
    pub fn give_kept_stills(&mut self) -> bool {
        let Some(wanted) = self.stills_asked.wanted() else {
            return false;
        };
        let given = self.chooser.give_kept(wanted);
        for (source, texture) in &given {
            self.painter
                .set_external_image(&self.device, source, Some(texture));
        }
        !given.is_empty()
    }

    /// Whether a chooser's stills want frames (asked for, waiting to be
    /// drawn, or live).
    pub fn stills_pending(&self) -> bool {
        self.chooser.pending() || !self.stills_asked.is_empty() || self.chooser.ahead_wants_frames()
    }

    /// Drawing Settings' pictures ahead this frame (round PL, round PA2,
    /// `docs/plans/ui-levels.md` section 45): open where the shell's
    /// `gates` hold (the loader gone, no room's stage due, the window
    /// seen), no gameplay shows (`play`: the play host's prompt or play;
    /// or a screen's, [`ddi_ui::Ahead::Play`]) and the screens let it
    /// ([`Ui::ahead`]: revealed, at rest, waiting on the player, a second
    /// after any input or a screen's coming or going), the experimental
    /// switch on. Gameplay lets go of the skin drawing ahead readied
    /// ([`ddi_shell::stills::Stills::set_play`]). Its list made from the
    /// options' model as it opens where what it is made from changed
    /// (`ddi_ui::screens::options::ahead::key`). The UI told whether to
    /// wake an idle shell when its second has passed.
    pub fn follow_ahead(
        &mut self,
        gates: bool,
        play: bool,
        ui: &mut Ui,
        env: Option<&ddi_ui::screens::Env>,
    ) {
        use ddi_ui::screens::options::ahead;
        let now = ui.ahead();
        let play = play || now == ddi_ui::Ahead::Play;
        self.chooser.set_play(play);
        let screens = now == ddi_ui::Ahead::Open;
        if self.ahead.off.is_none() || screens != self.ahead.screens {
            self.ahead.off = Some(ddi_ui::state::settings::Settings::load().stills_ahead_off);
            self.ahead.screens = screens;
        }
        let off = self.ahead.off.unwrap_or(false);
        let open = gates && !play && screens && !off;
        let vp = ui.viewport();
        let viewport = Some([vp.screen.width, vp.screen.height, vp.scale, vp.ratio]);
        if open && (!self.ahead.open || self.ahead.viewport != viewport) {
            self.ahead.viewport = viewport;
            let settings = ddi_ui::state::settings::Settings::load();
            let key = ahead::key(&settings, ui.viewport(), 0)
                ^ ddi_shell::stills::ahead_inputs(&crate::shell::system_motion());
            if let Some(env) = env
                && self.ahead.key != Some(key)
            {
                let model = crate::options::ahead_model(settings);
                let plan = ahead::plan(env, &model, ui.viewport(), false);
                let stills: Vec<_> = plan.into_iter().map(|p| p.still).collect();
                self.chooser.set_ahead(&stills);
                self.ahead.key = Some(key);
            }
        }
        if off && self.ahead.key.take().is_some() {
            self.chooser.set_ahead(&[]);
        }
        self.ahead.open = open;
        self.chooser.set_ahead_open(open);
        ui.set_ahead_wanted(gates && !play && !off);
    }

    /// The next still's skin read and, once in, the still drawn into
    /// `encoder` and given the painter.
    fn draw_stills(&mut self, encoder: &mut wgpu::CommandEncoder, scale: f32) {
        let (device, queue) = (&self.device, &self.queue);
        // What was asked since the last frame, a chooser gone however it
        // went given up, then the next still and the live tiles.
        let drawn = self.chooser.frame_held(
            &mut self.stills_asked,
            scale,
            device,
            queue,
            encoder,
            // As Options' preview: half floats render and blend on every
            // native backend.
            Some(wgpu::TextureFormat::Rgba16Float),
            crate::field_preview::Load::start,
            // Its textures put on a few a frame (round PX-C).
            |prepared| {
                let mut staged = ddi_shell::stage::StagedSkin::new(
                    prepared.play,
                    prepared.images,
                    Box::new(|_: crate::play::view::Rgba| {}),
                );
                Box::new(move |preview, device, queue, budget| {
                    staged.step(preview, device, queue, budget)
                })
            },
        );
        // Each drawn given the painter as its source's image, and those
        // past the budget let go (round PL).
        for (source, texture) in drawn {
            self.painter
                .set_external_image(&self.device, &source, texture.as_ref());
        }
    }

    /// Whether images are being decoded.
    pub fn loading(&self) -> bool {
        self.images.pending() > 0
    }

    /// Waits for every image asked for and puts it on the device.
    pub fn wait_images(&mut self) {
        self.receive(true);
    }

    /// Whether decoded images wait for a frame to show them.
    pub fn images_ready(&mut self) -> bool {
        self.images.has_ready()
    }

    /// Puts the images decoded so far on the device (`wait`: every one
    /// asked for); how many. What failed keeps its placeholder.
    fn receive(&mut self, wait: bool) -> usize {
        let decoded = if wait {
            self.images.wait()
        } else {
            self.images.take()
        };
        let n = decoded.len();
        self.got += n;
        for (id, image) in decoded {
            match image {
                Some((size, rgba)) => {
                    self.painter
                        .insert_rgba(&self.device, &self.queue, id, size, &rgba)
                }
                None => self.painter.fail_texture(id),
            }
        }
        n
    }

    /// Draws `ui` into `target` (`size` physical pixels), with the images
    /// decoded by now, and submits; images it lacks are asked for.
    pub fn draw(&mut self, ui: &mut Ui, target: &wgpu::TextureView, size: [u32; 2]) {
        self.draw_over(ui, target, size, None);
    }

    /// [`Gpu::draw`] over what `scene` records first into the frame's
    /// encoder (the start prompt's picture: the UI is drawn over it, not
    /// over a clear screen).
    pub fn draw_over(
        &mut self,
        ui: &mut Ui,
        target: &wgpu::TextureView,
        size: [u32; 2],
        scene: Option<&mut Scene<'_>>,
    ) {
        use crate::start_log::part;
        self.take_fonts();
        part("images put on the device", || self.receive(false));
        let scale = ui.viewport().scale;
        part("layout and text", || {
            ddi_shell::ui_list(ui, &mut self.painter, &mut self.list)
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ui") });
        // The field preview's frame, before the painter shows it.
        // (Its parts timed within: `field preview: …`.)
        self.field
            .draw(&self.device, &self.queue, &mut encoder, &mut self.painter);
        // A chooser's stills, one a frame, before the painter shows them.
        part("stills", || self.draw_stills(&mut encoder, scale));
        // The editor's field, when its picture changed.
        self.editor
            .draw(&self.device, &self.queue, &mut encoder, &mut self.painter);
        self.editor_audio
            .draw(&self.device, &self.queue, &mut self.painter);
        // Song select's preview movie's frame, the same way.
        part("preview movie", || {
            self.movie.draw(
                &self.device,
                &self.queue,
                &mut encoder,
                &mut self.painter,
                ui,
            )
        });
        let clear = match scene {
            Some(scene) => {
                scene(&self.device, &self.queue, &mut encoder);
                None
            }
            None => Some(CLEAR),
        };
        let made = self.painter.pipelines_made();
        part("painter", || {
            self.painter.draw(
                &self.device,
                &self.queue,
                &mut encoder,
                target,
                size,
                scale,
                clear,
                &self.list,
                &mut |_slot, _encoder| {},
            )
        });
        if crate::start_log::early() && self.painter.pipelines_made() > made {
            crate::start_log::mark(&format!(
                "the painter made {} pipelines on this frame ({} in all)",
                self.painter.pipelines_made() - made,
                self.painter.pipelines_made()
            ));
        }
        part("submit", || self.queue.submit(Some(encoder.finish())));
        self.painter.submitted();
        // Images the draw asked for, decoded off this thread.
        let limit = self.painter.max_texture_side();
        let requests = self.painter.take_texture_requests();
        let requests = self
            .stills
            .serve(&mut self.painter, &self.device, &self.queue, requests);
        // The touch controls' glyphs (the prompt's diagram) are made, not read.
        let requests = ddi_shell::touch_controls::serve(
            &mut self.painter,
            &self.device,
            &self.queue,
            requests,
        );
        for (id, key) in requests {
            let side = match key.max_side {
                0 => limit,
                s => s.min(limit),
            };
            self.images.request(id, &key.source, side);
            self.asked += 1;
        }
        self.fonts_drawn |= self.fonts_coming.is_none();
    }

    /// Draws `ui` into a texture of `size` and reads it back: RGBA rows.
    pub fn draw_offscreen(
        &mut self,
        ui: &mut Ui,
        size: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> Vec<u8> {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        // Again once the images asked for are in.
        for _ in 0..3 {
            self.draw(ui, &view, size);
            if !self.loading() {
                break;
            }
            self.receive(true);
            ui.update(0.0);
        }
        let mut out = read_rgba(&self.device, &self.queue, &texture);
        if format == wgpu::TextureFormat::Bgra8Unorm {
            for px in out.as_chunks_mut::<4>().0 {
                px.swap(0, 2);
            }
        }
        out
    }
}

/// A texture's pixels read back: its rows, unpadded (empty if the read
/// fails), at its format's size of a texel (four bytes where it has none).
pub fn read_rgba(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
    let size = [texture.width(), texture.height()];
    let row = size[0] * texture.format().block_copy_size(None).unwrap_or(4);
    let padded =
        row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback"),
        size: u64::from(padded * size[1]),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(size[1]),
            },
        },
        texture.size(),
    );
    queue.submit(Some(encoder.finish()));
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    let _ = device.poll(wgpu::PollType::wait_indefinitely());
    let Ok(data) = slice.get_mapped_range() else {
        return Vec::new();
    };
    let mut out = Vec::with_capacity((row * size[1]) as usize);
    for y in 0..size[1] {
        let start = (y * padded) as usize;
        out.extend_from_slice(&data[start..start + row as usize]);
    }
    out
}

#[cfg(test)]
mod text_tests {
    use super::*;
    use ddi_shell::stills::Text;

    thread_local! {
        static READ_AGAIN: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    /// A thread's fonts, made cheaply (no system fonts read).
    fn sent() -> std::sync::mpsc::Receiver<CosmicRasterizer> {
        READ_AGAIN.set(READ_AGAIN.get() + 1);
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(CosmicRasterizer::new(&[], false)).unwrap();
        rx
    }

    /// Code review 3 (settings-pictures, finding 2): the scenes' text
    /// maker gives every painter that asks (a chat's, the lyrics') the
    /// fonts read on their thread, never reading them on the frame nor
    /// waiting for them: until they are in, later.
    #[test]
    fn every_painter_gets_the_fonts_read_on_their_thread() {
        let (tx, rx) = std::sync::mpsc::channel();
        let mut make = text_maker(rx, sent);
        assert!(matches!(make(), Text::Later), "never waited for");
        tx.send(CosmicRasterizer::new(&[], false)).unwrap();
        assert!(matches!(make(), Text::Ready(_)));
        assert!(matches!(make(), Text::Ready(_)), "the second painter's too");
        assert_eq!(READ_AGAIN.get(), 0, "fonts read again");
        // A thread that ended without them: started again, off the frame.
        let (tx, rx) = std::sync::mpsc::channel::<CosmicRasterizer>();
        drop(tx);
        let mut make = text_maker(rx, sent);
        assert!(matches!(make(), Text::Later));
        assert_eq!(READ_AGAIN.get(), 1);
        assert!(matches!(make(), Text::Ready(_)));
    }
}
