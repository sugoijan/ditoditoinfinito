//! Options' field preview on desktop (`ddi_render::field_preview`): the
//! demo chart drawn as play draws it with the settings, into a texture
//! the painter shows as the image `field-preview` where the options
//! screen asks for it ([`ddi_ui::UiRequest::FieldPreview`]), with the
//! noteskin play would draw its layout with (`Settings::noteskin_for`:
//! the pump skin for pump layouts), readied natively as play readies it
//! (`crate::play::skins`) and shown from the next frame after a pick, as
//! the web's preview does. Nothing is drawn until the first skin is in,
//! and a frame holds while the skin for another layout is read: never
//! the built-in arrows, nor a skin on a layout it was not readied for.
//!
//! The same preview draws the start prompt's receptor diagram
//! ([`Field::set_receptors`]), and readies its skin ahead while song
//! select shows a chart ([`Field::warm`], from the select screen's place
//! report), so the prompt shows its receptors at once.

use std::time::Instant;

use ddi_chart::Layout;
use ddi_render::Painter;
pub use ddi_render::field_preview::SkinWant;
use ddi_render::field_preview::{FieldPreview, FieldPreviewOptions, SOURCE};
use ddi_shell::field_preview::{SkinLoad, SkinSlot};
use ddi_ui::screens::prompt_controls::Controls;
use ddi_ui::state::settings::Settings;

use crate::play::skins::{Prepared, Reading, Readying};

/// A skin read on its thread, made for its layout on the UI thread once
/// in, in turns (the Lua's second pass, `crate::play::skins::Building`).
pub struct Load {
    readying: Readying,
}

impl Load {
    /// Reads skin `key` for `layout`.
    pub fn start(key: &str, layout: &Layout, env: ddi_noteskin::lua::Env) -> Load {
        Load {
            readying: Readying::new(Reading::start(key, layout, env, None), layout),
        }
    }
}

impl SkinLoad for Load {
    type Skin = Prepared;
    fn poll(&mut self) -> Option<Option<Prepared>> {
        self.readying.poll()
    }
}

/// The preview's renderer. Half floats render and blend on every native
/// backend (WebGPU's core features). On the heap, in a frame of its own
/// (34 KB; round FU: the window's thread's stack is 1 MiB on Windows).
#[inline(never)]
fn new_preview(device: &wgpu::Device, queue: &wgpu::Queue) -> Box<FieldPreview> {
    Box::new(FieldPreview::new(
        device,
        queue,
        Some(wgpu::TextureFormat::Rgba16Float),
        &[ddi_render::HUD_FONT],
    ))
}

/// The preview, while a screen shows it.
pub struct Field {
    /// On the heap (34 KB), as the window's thread's large values are
    /// (round FU).
    preview: Option<Box<FieldPreview>>,

    hand: ddi_shell::hand_field_preview::HandPreview,
    /// The skin wanted (a demo's layout, or the diagram's strip), shown
    /// and read.
    skin: SkinSlot<Load>,
    /// Where it shows, physical pixels `[x, y, w, h]`.
    rect: Option<[f32; 4]>,
    options: FieldPreviewOptions,
    receptors: Option<ddi_render::field_preview::ReceptorPreview>,
    receptor_ready: Option<std::rc::Rc<std::cell::Cell<bool>>>,
    /// The texture generation the painter was given.
    registered: Option<u64>,
    start: Instant,
    /// When its renderer may be made ([`Making`]).
    making: Making,
    /// A skin read, put on the preview a budget of its textures a frame
    /// (`ddi_shell::stage::StagedSkin`, as the choosers' stills are; round
    /// DS-A: put on at once it took 18 to 41 ms of a frame, under the
    /// loader too).
    staging: Option<ddi_shell::stage::StagedSkin<crate::play::view::Rgba>>,
    /// How much of it a frame puts on, following what its steps take
    /// (round DS-A, phase 3).
    budget: ddi_shell::stage::StageBudget,
    /// Its steps so far: their time, their count, when the first began
    /// (for the start's timeline).
    staged: (f64, u32, Option<Instant>),
    /// Under the loader (round DS-A, phase 4): what drawing the skin in
    /// would stop for made ahead ([`Field::draw_ahead`]), and whether it
    /// was, with a frame drawn once out of sight.
    ahead: bool,
    drawn_ahead: bool,
}

/// When the preview's renderer is made (round DS-A). Its pipelines took
/// a second to compile on a new build's first start, on the start menu's
/// first frame, which never shows the preview.
#[derive(Default)]
pub enum Making {
    /// On the first frame (a run with no window: the tests and tools, as
    /// before).
    #[default]
    AtOnce,
    /// Not before the loader's first frame is shown ([`Field::release`]),
    /// unless a screen shows it before.
    Held,
    /// Its pipelines compiled on a thread by a renderer made there and
    /// let go (the system's shader cache then has them), under the
    /// loader; the preview's own made once that one is done.
    Warming(std::sync::mpsc::Receiver<()>),
    /// Made now, or as soon as a frame asks.
    Now,
}

/// What a frame under the loader gives readying the skin to draw
/// ([`Field::draw_ahead`]).
const AHEAD_SHARE: std::time::Duration = std::time::Duration::from_millis(4);

impl Default for Field {
    fn default() -> Field {
        Field {
            preview: None,

            hand: Default::default(),
            skin: SkinSlot::default(),
            rect: None,
            options: FieldPreviewOptions::default(),
            receptors: None,
            receptor_ready: None,
            registered: None,
            start: Instant::now(),
            making: Making::AtOnce,
            staging: None,
            budget: Default::default(),
            staged: (0.0, 0, None),
            ahead: false,
            drawn_ahead: false,
        }
    }
}

impl Field {
    /// The same preview for a new device: where it shows and what it
    /// shows kept, everything on the old device let go.
    pub fn for_new_device(&self) -> Field {
        Field {
            rect: self.rect,

            hand: self.hand.for_new_device(),
            options: self.options.clone(),
            receptors: self.receptors.clone(),
            receptor_ready: self.receptor_ready.clone(),
            skin: self.skin.for_new_device(),
            // Made again as soon as a frame asks: the window is long up.
            making: Making::Now,
            ..Field::default()
        }
    }

    /// Its renderer not made before [`Field::release`] unless a screen
    /// shows it (the window's run, under its loader).
    pub fn hold(&mut self) {
        self.making = Making::Held;
    }

    /// Whether the renderer's pipelines are compiled (or no longer held
    /// back): what the loader waits for.
    pub fn pipelines_ready(&self) -> bool {
        self.preview.is_some() || matches!(self.making, Making::AtOnce | Making::Now)
    }

    /// The loader's first frame shown: the renderer's pipelines compiled
    /// on a thread, then the renderer made on a frame after.
    pub fn release(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if !matches!(self.making, Making::Held) {
            return;
        }
        let (device, queue) = (device.clone(), queue.clone());
        let spawned = crate::os::thread("ddi-preview-warm", move || {
            crate::start_log::span("field preview: its pipelines compiled", || {
                drop(new_preview(&device, &queue));
            });
        });
        self.making = match spawned {
            Ok(rx) => Making::Warming(rx),
            Err(_) => Making::Now,
        };
    }

    /// Whether the renderer may be made on this frame.
    fn may_make(&mut self) -> bool {
        // A screen showing it, or a skin wanted for one: now.
        if self.rect.is_some() {
            return true;
        }
        match &self.making {
            Making::AtOnce | Making::Now => true,
            Making::Held => false,
            Making::Warming(rx) => match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => false,
                _ => {
                    self.making = Making::Now;
                    true
                }
            },
        }
    }

    /// Where the screen shows it (`None`: nowhere; no frames are drawn).
    pub fn set_rect(&mut self, rect: Option<[f32; 4]>) {
        self.rect = rect;
    }

    pub fn shown(&self) -> bool {
        self.rect.is_some()
    }

    /// A pick's skin is being read.
    pub fn reading(&self) -> bool {
        // Its textures being put on count as reading it (round DS-A).
        self.skin.loading() || self.staging.is_some()
    }

    pub fn set_options(&mut self, options: FieldPreviewOptions) {
        self.options = options;
    }

    /// The options and the noteskin under `settings` (the skin readied
    /// on the next frame when it changed), for Options' demo.
    pub fn set_settings(&mut self, settings: &Settings) {
        self.receptors = None;
        self.receptor_ready = None;
        self.options = self.skin.set_settings(settings);
        self.hand.set_settings(settings);
    }

    /// The prompt's receptor diagram (`None`: gone), its skin readied
    /// when it is not the one in.
    pub fn set_receptors(&mut self, picture: Option<&ddi_ui::screens::prompt_controls::Picture>) {
        self.receptor_ready = picture.map(|p| p.ready.clone());
        self.rect = picture.map(|p| [0.0, 0.0, p.size[0], p.size[1]]);
        self.receptors = picture.map(|p| {
            let (options, pose) = self.skin.set_receptors(p);
            self.options = options;
            pose
        });
    }

    /// Readies the diagram's skin for `controls` (a chart song select
    /// shows) without showing anything, so the prompt's diagram is in
    /// from its first frame.
    pub fn warm(&mut self, controls: &Controls) {
        self.options = self.skin.warm(controls);
    }

    /// Begins reading the skin wanted on its thread now, before the
    /// frame that makes the preview takes it (the loader's: a fullscreen
    /// start's next frame waited 0.85 s for the system's transition).
    pub fn begin_reading(&mut self) {
        self.skin.begin(Load::start);
    }

    /// Once the skin is in, what its first frames would stop for (its
    /// materials' pipelines, its atlas) made a few a frame, then a frame
    /// drawn out of sight (the loader's, round DS-A, phase 4: the start
    /// prompt's diagram's first frame took 45 ms more for them).
    pub fn draw_ahead(&mut self) {
        self.ahead = true;
    }

    /// Whether what [`Field::draw_ahead`] asked for is done (or was never
    /// asked for).
    pub fn drawn_ahead(&self) -> bool {
        !self.ahead || self.drawn_ahead
    }

    /// The materials of the skin it has (none for the built-in arrows),
    /// once the skin wanted is in: for a play's view made ahead.
    pub fn skin_materials(&self) -> Option<Vec<ddi_render::material::Compiled>> {
        use ddi_render::noteskin::NoteLayer;
        if !self.ready() {
            return None;
        }
        let preview = self.preview.as_ref()?;
        Some(
            preview
                .noteskin()
                .map(|n| n.skin_materials().to_vec())
                .unwrap_or_default(),
        )
    }

    /// No skin wanted or shown yet (the loader readies the settings' one
    /// only then: a screen's own comes first).
    pub fn wants_nothing(&self) -> bool {
        self.skin.ready() && self.skin.shown().is_none()
    }

    /// Whether frames must go on: the demo plays, or the skin wanted is
    /// not in yet (its read started and polled by the frames).
    pub fn animating(&self) -> bool {
        !self.ready() || (self.rect.is_some() && self.receptors.is_none())
    }

    /// The noteskin drawn (`None`: the built-in arrows), its name.
    pub fn skin_name(&self) -> Option<String> {
        self.preview
            .as_deref()
            .and_then(FieldPreview::noteskin)
            .map(|n| n.name.clone())
    }

    /// The noteskin drawn (`None`: the built-in arrows; tests).
    pub fn noteskin(&self) -> Option<&ddi_render::noteskin::NoteskinPlay> {
        self.preview.as_deref().and_then(FieldPreview::noteskin)
    }

    /// The values the drawn noteskin's Lua reads for its parameters.
    pub fn skin_parameters(&self) -> ddi_noteskin::params::Values {
        self.preview
            .as_deref()
            .and_then(FieldPreview::noteskin)
            .map(|n| n.parameters())
            .unwrap_or_default()
    }

    /// Whether the skin in is the one wanted, readied for the layout
    /// wanted.
    pub fn ready(&self) -> bool {
        self.skin.ready() && self.staging.is_none()
    }

    /// The layout the skin in was readied for (tests).
    pub fn shown_layout(&self) -> Option<&Layout> {
        self.skin.shown_layout()
    }

    /// Whether the preview holds its textures (tests).
    pub fn holds_targets(&self) -> bool {
        self.preview.as_deref().is_some_and(FieldPreview::has_targets)
    }

    /// Frames drawn so far.
    pub fn frames(&self) -> u64 {
        self.preview.as_deref().map_or(0, FieldPreview::frames)
    }

    /// Readies the skin wanted: read on a thread (the older pick's read
    /// let go), made and put on the preview once it comes; the one shown
    /// until then.
    fn ready_skin(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        use crate::start_log::part;
        if self.preview.is_none() && !self.may_make() {
            // Its skin read once it is made (nothing is lost meanwhile).
            return;
        }
        let preview = self.preview.get_or_insert_with(|| {
            part("field preview: its renderer made", || {
                new_preview(device, queue)
            })
        });
        preview.set_options(self.options.clone());
        preview.set_receptors(self.receptors.clone());
        if let Some(staged) = &mut self.staging {
            // The skin being put on: its next textures.
            let budget = self.budget.pixels();
            let began = Instant::now();
            let done = part("field preview: its skin put on (a step)", || {
                staged.step(&mut **preview, device, queue, budget)
            });
            let ms = began.elapsed().as_secs_f64() * 1000.0;
            self.budget.step(ms);
            self.staged.0 += ms;
            self.staged.1 += 1;
            let first = *self.staged.2.get_or_insert(began);
            if done {
                if crate::start_log::early() {
                    crate::start_log::mark(&format!(
                        "the preview's skin put on: {:.1} ms in {} steps, over {:.0} ms",
                        self.staged.0,
                        self.staged.1,
                        first.elapsed().as_secs_f64() * 1000.0
                    ));
                }
                self.staged = (0.0, 0, None);
                self.staging = None;
            }
            return;
        }
        let skin = part("field preview: its skin's step", || {
            self.skin.step(Load::start)
        });
        match skin {
            Some(Some(p)) => {
                // Its first textures on the next frame: the step that
                // made it and their upload never on one frame.
                self.staging = Some(ddi_shell::stage::StagedSkin::new(
                    p.play,
                    p.images,
                    Box::new(|_: crate::play::view::Rgba| {}),
                ));
            }
            Some(None) => {
                preview.set_noteskin(device, queue, None, |_, _| {});
            }
            None => {}
        }
    }

    /// Readies the skin wanted ([`Field::ready_skin`]) and, while shown,
    /// records its frame into `encoder` (before the painter draws) and
    /// gives the painter its texture when it is a new one; once no screen
    /// shows it, takes the texture from the painter and lets the
    /// preview's textures go (its renderer and skin stay, for the next
    /// time).
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        painter: &mut Painter,
    ) {
        self.ready_skin(device, queue);
        // Shared once it is all in, though no frame has drawn it: the next
        // preview, still or play of the skin finds it.
        if self.ready()
            && let Some(preview) = &mut self.preview
        {
            preview.share_noteskin(device, encoder);
        }
        if self.ahead
            && !self.drawn_ahead
            && self.ready()
            && !crate::boot::hold::held(crate::boot::hold::Step::Ahead)
            && let Some(preview) = &mut self.preview
        {
            use crate::start_log::part;
            // Steps while a share of the frame is left (each a few
            // pipelines, from what the warm thread compiled).
            let began = Instant::now();
            let done = part("field preview: readied to draw (a step)", || {
                loop {
                    if preview.warm(device, encoder) {
                        break true;
                    }
                    if began.elapsed() >= AHEAD_SHARE {
                        break false;
                    }
                }
            });
            if done {
                if self.rect.is_none() {
                    part("field preview: drawn once out of sight", || {
                        preview.draw_with_underlay(
                            device,
                            queue,
                            encoder,
                            [256, 256],
                            self.start.elapsed().as_secs_f64(),
                            |_, _, _, _, _, _| {},
                        )
                    });
                }
                crate::start_log::mark("the preview's skin readied to draw");
                self.drawn_ahead = true;
            }
        }
        let Some([_, _, w, h]) = self.rect else {
            if self.registered.take().is_some() {
                painter.set_external_image(device, SOURCE, None);
            }
            if let Some(p) = &mut self.preview {
                p.release_targets();
            }

            self.hand.release_targets();
            return;
        };
        let ready = self.skin.drawable() && self.staging.is_none();
        let Some(preview) = &mut self.preview else {
            return;
        };
        // Nothing until the skin wanted is in, readied for the layout
        // wanted: the panel's placeholder, or the last frame, never the
        // built-in arrows on the way.
        if ready {
            let size = [w.round().max(1.0) as u32, h.round().max(1.0) as u32];

            crate::start_log::part("field preview: drawn", || {
                preview.draw_with_underlay(
                    device,
                    queue,
                    encoder,
                    size,
                    self.start.elapsed().as_secs_f64(),
                    |r, d, q, e, s, t| self.hand.draw(r, d, q, e, s, t),
                )
            });
        }
        if let Some(r) = &self.receptor_ready {
            r.set(ready && preview.texture().is_some());
        }
        if self.registered != Some(preview.generation()) {
            painter.set_external_image(device, SOURCE, preview.texture());
            self.registered = Some(preview.generation());
        }
    }
}
