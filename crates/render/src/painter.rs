//! The 2D pass (plan `ui-core`, P11 and step 2): draws a
//! [`DrawList`] through a plain (non-sRGB) view of the target, blending in
//! encoded values as StepMania and the browser do, with no offscreen pass.
//!
//! It owns the two caches a screen draws from: textures by source (P9,
//! [`crate::texture_cache`]) and text runs on atlas pages (P4,
//! [`crate::text_atlas`], drawn by the platform's [`RunRasterizer`]). Both
//! keep their bookkeeping across a lost device ([`Painter::device_changed`]):
//! texture ids stay, and textures and runs are loaded and drawn again as
//! they are shown.
//!
//! Every quad and run is one instance of one shader; consecutive
//! instances with the same texture, blend mode and clip are one draw, and
//! a frame of any size is drawn ([`crate::instances`]).

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use ddi_actor::Fit;
use ddi_actor::text::{FixedMeasure, RunMetrics, TextMeasure, TextStyle};

use crate::atlas::PageRect;
use crate::draw2d::{Blend, ClipStack, Command, DrawList, Mask, scissor};
use crate::instances::InstanceBuffers;
use crate::stencil::{self, Kind};
use crate::text_atlas::{Measurer, PAGE, PageSink, RunCache, RunRasterizer, TextStats};
use crate::texture_cache::{TextureCache, TextureId, TextureKey, TextureStats};
use crate::textured::Pipelines;

fn shader_source() -> String {
    format!(
        "{}\n{}\n{}\n{}",
        include_str!("painter.wgsl"),
        include_str!("material_prelude.wgsl"),
        include_str!("vivid.wgsl"),
        include_str!("../../../assets/noteskins/dance/Infinito/_spiral material.wgsl"),
    )
}

/// Bytes of textures kept by default (P9: the platform may set its own).
pub const TEXTURE_BUDGET: u64 = 96 << 20;

/// Bytes of text pages kept by default: eight pages of 2048², enough for
/// a screen of song titles at a device pixel ratio of 2 (step 0 drew
/// 2,000 of them on 13–14 pages; a screen shows a few dozen).
pub const TEXT_BUDGET: u64 = 8 * (PAGE as u64) * (PAGE as u64);

/// Instances kept over a frame's draws at most ([`Painter::draw`]).
const FRAME_INSTANCES: usize = 1 << 18;

/// Frames a text page past the budget stays unused before it goes.
const PAGE_TRIM_FRAMES: u64 = 120;

/// What a quad whose texture is still loading is drawn in.
const PLACEHOLDER: [f32; 3] = [0.16, 0.16, 0.2];

/// The scale a run is drawn at for `transform`, over the device's: its
/// size on the screen, rounded to a quarter of an octave (a zoom tween
/// draws a run again a few times, not every frame), from 1/4 to 8.
fn run_zoom(transform: &crate::draw2d::Affine) -> f32 {
    let scale = ddi_actor::scale_of(&transform.0);
    if !(scale.is_finite() && scale > 0.0) {
        return 1.0;
    }
    let steps = (scale.log2() * 4.0).round().clamp(-8.0, 12.0);
    (steps / 4.0).exp2()
}

/// A curve's fill as the shader reads it (`painter.wgsl`'s `graph`).
fn graph_fill(fill: ddi_actor::GraphFill) -> f32 {
    match fill {
        ddi_actor::GraphFill::None => 0.0,
        ddi_actor::GraphFill::Below => 1.0,
        ddi_actor::GraphFill::Mirrored => 2.0,
    }
}

/// Instance mode bits (`painter.wgsl`).
///
/// A text page's coverage: `shape` holds the run's cell, in fractions of
/// the page, which the shader samples within alone (`painter.wgsl`'s
/// `kept`).
const COVERAGE: u32 = 1;
const UNTEXTURED: u32 = 2;
const GLOW: u32 = 4;
const PROJECTED: u32 = 8;
/// Cut by `shape` (rounded corners, a soft edge, an outline).
const CUT: u32 = 16;
/// Its color's saturation changed (`shape2`'s z).
const SATURATION: u32 = 32;
/// Smeared along `blur` (a motion blur).
const BLUR: u32 = 64;
const VIVID: u32 = 128;
/// Vivid paint anchored to the viewport, independent of the quad transform.
const VIVID_SCREEN: u32 = 256;
/// A piece of a smooth curve (`ddi_actor::Graph`): its cubic in `shape`,
/// its stroke and fill in `shape2`'s x and y.
const GRAPH: u32 = 512;

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Instance {
    /// The linear part; a projected quad's top corners, in pixels.
    axes: [f32; 4],
    origin: [f32; 2],
    mode: u32,
    _pad: u32,
    /// The rectangle in its own space; a projected quad's bottom right
    /// and bottom left corners, in pixels.
    rect: [f32; 4],
    uv: [f32; 4],
    /// Top left, top right, bottom right, bottom left, as 8-bit RGBA.
    colors: [u32; 4],
    /// The corners' `w`, in the same order (1 but in perspective). With
    /// [`VIVID`] (never in perspective): the vivid field's rectangle at
    /// the quad's top left and bottom right.
    w: [f32; 4],
    /// With [`CUT`]: the corners' radius and the soft edge, in the
    /// rectangle's units per axis.
    shape: [f32; 4],
    /// The outline's thickness per axis; the saturation.
    shape2: [f32; 4],
    /// With [`BLUR`]: the blur's vector in the rectangle's units. With
    /// [`VIVID`]: the material's seconds and phase in `zw`.
    blur: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<Instance>() == 144);

impl Instance {
    /// By the fields' offsets (`_pad` keeps `rect` 16-byte aligned).
    const ATTRIBUTES: [wgpu::VertexAttribute; 13] = {
        const fn a(
            shader_location: u32,
            format: wgpu::VertexFormat,
            offset: u64,
        ) -> wgpu::VertexAttribute {
            wgpu::VertexAttribute {
                format,
                offset,
                shader_location,
            }
        }
        use wgpu::VertexFormat::{Float32x2, Float32x4, Uint32, Unorm8x4};
        [
            a(0, Float32x4, 0),
            a(1, Float32x2, 16),
            a(2, Uint32, 24),
            a(3, Float32x4, 32),
            a(4, Float32x4, 48),
            a(5, Unorm8x4, 64),
            a(6, Unorm8x4, 68),
            a(7, Unorm8x4, 72),
            a(8, Unorm8x4, 76),
            a(9, Float32x4, 80),
            a(10, Float32x4, 96),
            a(11, Float32x4, 112),
            a(12, Float32x4, 128),
        ]
    };

    /// What the instances share unless they set it: the whole texture,
    /// opaque white, `w` 1, no cut, saturation change or blur.
    const BASE: Instance = Instance {
        axes: [0.0; 4],
        origin: [0.0; 2],
        mode: 0,
        _pad: 0,
        rect: [0.0; 4],
        uv: [0.0, 0.0, 1.0, 1.0],
        colors: [u32::MAX; 4],
        w: [1.0; 4],
        shape: [0.0; 4],
        shape2: NO_SHAPE2,
        blur: [0.0; 4],
    };
}

/// No outline, full saturation.
const NO_SHAPE2: [f32; 4] = [0.0, 0.0, 1.0, 0.0];

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Globals {
    scale: [f32; 2],
    translate: [f32; 2],
    /// 1 when the target holds linear light (an sRGB view): colors are
    /// decoded before blending, and the target encodes them again.
    linear: f32,
    _pad: [f32; 3],
}

/// `rect` (drawn `shown` wide over high) narrowed to an image `image`
/// wide over high, centered: the whole image in it.
fn contain_rect(rect: [f32; 4], shown: f32, image: f32) -> [f32; 4] {
    let [x0, y0, x1, y1] = rect;
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    if !(shown > 0.0 && image > 0.0) {
        return rect;
    }
    let (sx, sy) = if image > shown {
        (1.0, shown / image)
    } else {
        (image / shown, 1.0)
    };
    [
        cx + (x0 - cx) * sx,
        cy + (y0 - cy) * sy,
        cx + (x1 - cx) * sx,
        cy + (y1 - cy) * sy,
    ]
}

/// A color as 8-bit RGBA (memory order r, g, b, a).
fn pack(c: [f32; 4]) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u32;
    b(c[0]) | b(c[1]) << 8 | b(c[2]) << 16 | b(c[3]) << 24
}

/// A texture of the cache on the device, with its mipmaps (filled at the
/// next draw).
pub struct Image {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

struct Page {
    texture: wgpu::Texture,
    group: wgpu::BindGroup,
}

/// What a draw samples.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Bind {
    Blank,
    Image(TextureId),
    Page(usize),
    /// An image the shell draws itself ([`Painter::set_external_image`]).
    External(usize),
}

/// One draw: instances `start..end` with the same texture, blend,
/// scissor rectangle and stencil state and reference (`None`: a frame
/// without the stencil).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Batch {
    start: u32,
    end: u32,
    bind: Bind,
    blend: Blend,
    scissor: [u32; 4],
    stencil: Option<(Kind, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Draw(Batch),
    External(u32),
}

/// Adds instance `index` to the last draw when it can join it.
fn add(
    steps: &mut Vec<Step>,
    index: u32,
    bind: Bind,
    blend: Blend,
    scissor: [u32; 4],
    stencil: Option<(Kind, u32)>,
) {
    if let Some(Step::Draw(b)) = steps.last_mut()
        && b.end == index
        && b.bind == bind
        && b.blend == blend
        && b.scissor == scissor
        && b.stencil == stencil
    {
        b.end += 1;
        return;
    }
    steps.push(Step::Draw(Batch {
        start: index,
        end: index + 1,
        bind,
        blend,
        scissor,
        stencil,
    }));
}

/// A clip counted in the stencil: its quad (units) and the scissor it
/// was counted within.
type CountedClip = ([[f32; 2]; 4], [u32; 4]);

/// A draw's stencil state and reference.
type Stencil = (Kind, u32);

/// A clip quad's draw when it is popped: its quad, scissor and stencil.
type ClipOut = ([[f32; 2]; 4], [u32; 4], Stencil);

/// The clips in force while a list is drawn: the scissor of their
/// rectangles, and with the stencil (`stencil`) the level of those that
/// are quads ([`crate::stencil`]).
struct Clips {
    rects: ClipStack,
    /// `None`: nothing is left to draw in.
    scissor: Option<[u32; 4]>,
    /// Each clip pushed: its quad and scissor when it counted a level.
    counted: Vec<Option<CountedClip>>,
    level: u32,
    stencil: bool,
    scale: f32,
    size: [u32; 2],
}

impl Clips {
    fn new(stencil: bool, scale: f32, size: [u32; 2]) -> Clips {
        Clips {
            rects: ClipStack::default(),
            scissor: scissor(None, scale, size),
            counted: Vec::new(),
            level: 0,
            stencil,
            scale,
            size,
        }
    }

    fn push(&mut self, r: crate::draw2d::Rect) {
        self.rects.push(r);
        self.scissor = scissor(self.rects.current(), self.scale, self.size);
        self.counted.push(None);
    }

    /// A clip's quad within `bound`: the scissor and stencil state its
    /// quad is drawn with to count a level where it is (within the clips
    /// around), `None` when it counts none (no stencil, nothing left, or
    /// too many).
    fn push_quad(
        &mut self,
        corners: &[[f32; 2]; 4],
        bound: crate::draw2d::Rect,
    ) -> Option<([u32; 4], Stencil)> {
        let count = self
            .scissor
            .filter(|_| self.stencil && self.level < stencil::MAX_LEVEL);
        let drawn = count.map(|sc| (sc, (Kind::ClipIn, self.level)));
        if count.is_some() {
            self.level += 1;
        }
        self.rects.push(bound);
        self.scissor = scissor(self.rects.current(), self.scale, self.size);
        self.counted.push(count.map(|sc| (*corners, sc)));
        drawn
    }

    /// Pops a clip: a counted one's quad again, its scissor and stencil
    /// state, to take its level back.
    fn pop(&mut self) -> Option<ClipOut> {
        let taken = match self.counted.pop() {
            Some(Some((corners, sc))) => {
                let out = (corners, sc, (Kind::ClipOut, self.level));
                self.level -= 1;
                Some(out)
            }
            _ => None,
        };
        self.rects.pop();
        self.scissor = scissor(self.rects.current(), self.scale, self.size);
        taken
    }

    /// A draw's scissor and stencil state (`None`: not drawn); a mask's
    /// clear covers the whole target, clips or not.
    fn draw(&self, mask: Mask) -> Option<([u32; 4], Option<Stencil>)> {
        let sc = if mask == Mask::Clear {
            [0, 0, self.size[0], self.size[1]]
        } else {
            self.scissor?
        };
        Some((sc, self.stencil.then(|| mask.stencil(self.level))))
    }
}

/// Whether drawing `list` needs the stencil: a mask, or a clip that is
/// no rectangle.
fn uses_stencil(list: &DrawList) -> bool {
    list.commands.iter().any(|c| match c {
        Command::Quad(q) => q.mask != Mask::None,
        Command::Text(t) => t.mask != Mask::None,
        Command::PushClipQuad { .. } => true,
        _ => false,
    })
}

/// A run's cell, `rect` in its line box's space, seen through
/// `perspective`, in pixels (`scale` a unit), with each corner's `w`
/// (top left, top right, bottom right, bottom left); `None` when a corner
/// is outside the camera's depth.
fn project_rect(
    (m, camera): &([f32; 16], ddi_actor::Perspective),
    rect: [f32; 4],
    scale: f32,
) -> Option<([f32; 4], [f32; 4], [f32; 4])> {
    let (seen, w) = camera.project_quad(
        m,
        [
            [rect[0], rect[1]],
            [rect[2], rect[1]],
            [rect[2], rect[3]],
            [rect[0], rect[3]],
        ],
    )?;
    let points = seen.map(|at| [at[0] * scale, at[1] * scale]);
    Some((
        [points[0][0], points[0][1], points[1][0], points[1][1]],
        [points[2][0], points[2][1], points[3][0], points[3][1]],
        w,
    ))
}

/// The device's objects; made again on a new device.
struct Gpu {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    format: wgpu::TextureFormat,
    /// By blend and stencil state, made as first needed.
    pipelines: Pipelines,
    stencil: stencil::Attachment,
    globals: wgpu::Buffer,
    globals_group: wgpu::BindGroup,
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    blank: wgpu::BindGroup,
    instances: InstanceBuffers,
    pages: Vec<Option<Page>>,
    max_side: u32,
    mipmaps: crate::mipmaps::Mipmaps,
    gaussian: Option<crate::gaussian::Gaussian>,
}

impl Gpu {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Gpu {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ddi-painter"),
            source: wgpu::ShaderSource::Wgsl(shader_source().into()),
        });
        let (globals, globals_layout, globals_group) = crate::gpu::uniform_group(
            device,
            "ddi-painter-globals",
            std::mem::size_of::<Globals>(),
            wgpu::ShaderStages::VERTEX_FRAGMENT,
        );
        let texture_layout = crate::gpu::texture_sampler_layout(device, "ddi-painter-texture-bgl");
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("ddi-painter-layout"),
            bind_group_layouts: &[Some(&globals_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        // Images have mipmaps (drawn smaller than decoded, as a banner
        // kept large is in a row); text pages do not.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ddi-painter-sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let white = texture(
            device,
            [1, 1],
            wgpu::TextureFormat::Rgba8Unorm,
            "ddi-painter-blank",
            1,
        );
        crate::gpu::write_rgba(queue, &white, [1, 1], &[255; 4]);
        let blank = bind(device, &texture_layout, &sampler, &white);
        Gpu {
            shader,
            layout,
            format,
            pipelines: Pipelines::new(),
            stencil: Default::default(),
            globals,
            globals_group,
            texture_layout,
            sampler,
            blank,
            instances: InstanceBuffers::new(
                device,
                "ddi-painter-instances",
                std::mem::size_of::<Instance>(),
            ),
            pages: Vec::new(),
            max_side: device.limits().max_texture_dimension_2d,
            mipmaps: crate::mipmaps::Mipmaps::new(device),
            gaussian: None,
        }
    }
}

impl Gpu {
    /// Makes the pipeline of `key` unless it is there.
    fn ensure(&mut self, device: &wgpu::Device, key: (Blend, Option<Kind>)) {
        if self.pipelines.get(key).is_some() {
            return;
        }
        let p = crate::gpu::QuadPipeline {
            label: "ddi-painter-pipeline",
            layout: &self.layout,
            shader: &self.shader,
            fragment: "fs_main",
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Instance>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &Instance::ATTRIBUTES,
            })],
            format: self.format,
            blend: Some(crate::textured::blend_state(key.0)),
            write_mask: wgpu::ColorWrites::ALL,
            depth_stencil: key.1.map(|kind| stencil::state(device, kind)),
        }
        .make(device);
        self.pipelines.insert(key, p);
    }
}

fn texture(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    label: &str,
    levels: u32,
) -> wgpu::Texture {
    crate::gpu::texture_2d(
        device,
        label,
        [width.max(1), height.max(1)],
        format,
        levels,
        // Copies from the browser's images and canvases need it to be a
        // render target too.
        wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::RENDER_ATTACHMENT,
        &[],
    )
}

fn bind(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    texture: &wgpu::Texture,
) -> wgpu::BindGroup {
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    crate::gpu::texture_sampler_group(device, "ddi-painter-texture-bg", layout, &view, sampler)
}

/// The run cache's pages on the device, drawn by the platform's
/// rasterizer.
struct Sink<'a> {
    raster: &'a mut dyn RunRasterizer,
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    gpu: &'a mut Gpu,
}

impl PageSink for Sink<'_> {
    fn measure(&mut self, text: &str, style: &TextStyle, scale: f32) -> RunMetrics {
        self.raster.measure(text, style, scale)
    }

    fn draw(&mut self, text: &str, style: &TextStyle, scale: f32, pen: [f32; 2], cell: PageRect) {
        self.raster.draw(text, style, scale, pen, cell);
    }

    fn flush(&mut self, page: usize, rect: PageRect) {
        if let Some(Some(p)) = self.gpu.pages.get(page) {
            self.raster.upload(self.queue, &p.texture, rect);
        }
    }

    fn add_page(&mut self, page: usize) {
        let t = texture(
            self.device,
            [PAGE, PAGE],
            wgpu::TextureFormat::R8Unorm,
            "ddi-text-page",
            1,
        );
        let group = bind(self.device, &self.gpu.texture_layout, &self.gpu.sampler, &t);
        if self.gpu.pages.len() <= page {
            self.gpu.pages.resize_with(page + 1, || None);
        }
        self.gpu.pages[page] = Some(Page { texture: t, group });
    }

    fn drop_page(&mut self, page: usize) {
        if let Some(p) = self.gpu.pages.get_mut(page).and_then(Option::take) {
            p.texture.destroy();
        }
    }
}

/// Counters for the debug state.
#[derive(Clone, Copy, Debug, Default)]
pub struct PainterStats {
    pub textures: TextureStats,
    pub text: TextStats,
    /// The last frame's instances, draws and passes.
    pub instances: usize,
    pub draws: usize,
    pub passes: usize,
    /// Images the shell draws itself, set now
    /// ([`Painter::set_external_image`]).
    pub externals: usize,
    /// Cached Gaussian jobs recorded since this painter was created.
    pub blurred: u64,
}

pub struct Painter {
    format: wgpu::TextureFormat,
    gpu: Gpu,
    textures: TextureCache<Image>,
    text: RunCache,
    raster: Option<Box<dyn RunRasterizer>>,
    fonts_version: u64,
    /// The UI's language the runs are drawn for (`Painter::sync_fonts`).
    language: String,
    /// The language DDI's judgment words were last shown in, the
    /// rasterizer told (`RunRasterizer::words_language`).
    words_language: Option<&'static str>,
    /// Images whose Gaussian filter and mipmaps the next draw prepares.
    unprepared: Vec<TextureId>,
    /// Images the shell draws itself, by source, their bindings (`None`:
    /// none yet, the placeholder shows) and their textures' sizes (for
    /// [`Fit::Cover`] and [`Fit::Contain`]).
    externals: Vec<(Arc<str>, Option<wgpu::BindGroup>, [f32; 2])>,
    /// The last frame's, kept for their allocations.
    instances: Vec<Instance>,
    steps: Vec<Step>,
    last: (usize, usize, usize),
    /// Drawn since the last [`Painter::submitted`]: another draw before
    /// the submit belongs to the same frame (a page the first one samples
    /// must not be cleared for it).
    drawing: bool,
    blurred: u64,
}

impl Painter {
    /// A painter drawing to `format`: a plain (non-sRGB) view of the
    /// target, where colors are blended as given, encoded (the menus');
    /// or an sRGB one (a play's surface on WebGL2, which has no plain
    /// view), where they are decoded first and blended in linear light, as
    /// the scene's are: the same colors, the edges of text and of soft
    /// shapes a little different.
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Painter {
        Painter {
            format,
            gpu: Gpu::new(device, queue, format),
            textures: TextureCache::new(TEXTURE_BUDGET),
            text: RunCache::new(PAGE, TEXT_BUDGET),
            raster: None,
            fonts_version: 0,
            language: String::new(),
            words_language: None,
            unprepared: Vec::new(),
            externals: Vec::new(),
            instances: Vec::new(),
            steps: Vec::new(),
            last: (0, 0, 0),
            drawing: false,
            blurred: 0,
        }
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.format
    }

    /// The pipelines this painter has made so far (its quads' by blend
    /// and stencil, the cached Gaussian's, the mipmaps' by format): each
    /// is made on its first use, a shader compiled on the frame that
    /// first draws with it.
    pub fn pipelines_made(&self) -> usize {
        let quads = (0..crate::textured::PIPELINE_SLOTS)
            .filter(|i| self.gpu.pipelines.slot(*i))
            .count();
        quads + usize::from(self.gpu.gaussian.is_some()) + self.gpu.mipmaps.made()
    }

    /// The device was lost and this is the new one (to draw to `format`):
    /// every texture and run is gone, ids stay, and they are loaded and
    /// drawn again as they are shown.
    pub fn device_changed(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) {
        self.textures.unload_all();
        self.unprepared.clear();
        for e in &mut self.externals {
            e.1 = None;
        }
        self.text.reset();
        self.drawing = false;
        self.format = format;
        self.gpu = Gpu::new(device, queue, format);
    }

    /// What draws the text runs (none: text is not drawn).
    pub fn set_rasterizer(&mut self, mut raster: Box<dyn RunRasterizer>) {
        if !self.language.is_empty() {
            raster.set_language(&self.language);
        }
        self.raster = Some(raster);
        self.text.clear();
    }

    /// Bytes of textures and of text pages to keep (more while a frame
    /// needs them).
    pub fn set_budgets(&mut self, textures: u64, text: u64) {
        self.textures.set_budget(textures);
        self.text.set_budget(text);
    }

    /// Lets go of the textures of the sources `which` picks
    /// ([`TextureCache::forget`]).
    pub fn forget_textures(&mut self, which: impl Fn(&str) -> bool) {
        // Dropped, not destroyed: a draw not submitted yet may sample them.
        drop(self.textures.forget(which));
    }

    /// The id of a texture of `key`, the same every time.
    pub fn texture(&mut self, key: TextureKey) -> TextureId {
        self.textures.id(key)
    }

    /// Whether texture `id` is loaded (one a shell makes itself, as the
    /// touch controls' glyphs, is put in again when it is not).
    pub fn texture_ready(&self, id: TextureId) -> bool {
        self.textures.state(id) == Some(crate::texture_cache::TextureState::Ready)
    }

    /// [`Painter::texture`], and the texture asked of the platform now
    /// if it is not loaded, as a draw would: what a shell loads ahead of
    /// the screens that draw it.
    pub fn load_texture(&mut self, key: TextureKey) -> TextureId {
        let id = self.textures.id(key);
        self.textures.get(id);
        id
    }

    /// Textures drawn and not loaded: the platform loads each and answers
    /// with [`Painter::insert_texture`] or [`Painter::fail_texture`].
    pub fn take_texture_requests(&mut self) -> Vec<(TextureId, TextureKey)> {
        self.textures.take_requests()
    }

    /// The longest texture side the device takes.
    pub fn max_texture_side(&self) -> u32 {
        self.gpu.max_side
    }

    /// Makes texture `id`, `size` pixels of encoded RGBA, and has `fill`
    /// write its first level through the queue (the platform's copy of a
    /// decoded image); the next draw applies any requested Gaussian filter,
    /// then fills its mipmaps.
    pub fn insert_texture(
        &mut self,
        device: &wgpu::Device,
        id: TextureId,
        size: [u32; 2],
        fill: impl FnOnce(&wgpu::Texture),
    ) {
        let levels = crate::mipmaps::levels(size[0], size[1]);
        let t = texture(
            device,
            size,
            wgpu::TextureFormat::Rgba8Unorm,
            "ddi-painter-image",
            levels,
        );
        fill(&t);
        let group = bind(device, &self.gpu.texture_layout, &self.gpu.sampler, &t);
        // The mipmaps add a third.
        let bytes = u64::from(size[0].max(1)) * u64::from(size[1].max(1)) * 4;
        let bytes = if levels > 1 { bytes * 4 / 3 } else { bytes };
        if (levels > 1 || self.textures.key(id).is_some_and(|key| key.blurred))
            && !self.unprepared.contains(&id)
        {
            self.unprepared.push(id);
        }
        // What it replaces or the budget evicts is dropped, not destroyed
        // (a draw recorded and not submitted may sample it).
        drop(self.textures.insert(id, Image { texture: t, group }, bytes));
    }

    /// [`Painter::insert_texture`] from encoded RGBA rows.
    pub fn insert_rgba(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: TextureId,
        size: [u32; 2],
        rgba: &[u8],
    ) {
        self.insert_texture(device, id, size, |t| {
            crate::gpu::write_rgba(queue, t, size, rgba);
        });
    }

    /// Draws the images of `source` from `texture` (a plain, filterable
    /// texture of encoded values the shell draws into each frame: the
    /// options' field preview, `crate::field_preview`), whatever size they
    /// are asked at, never loaded by the platform; `None` shows their
    /// placeholder. Set again when the texture is made again (a new size);
    /// what it draws shows in the draws after it is drawn into. Gone with
    /// the device ([`Painter::device_changed`]).
    pub fn set_external_image(
        &mut self,
        device: &wgpu::Device,
        source: &str,
        texture: Option<&wgpu::Texture>,
    ) {
        // Loads asked of the platform before are not waited for.
        self.textures.cancel(source);
        let group = texture.map(|t| bind(device, &self.gpu.texture_layout, &self.gpu.sampler, t));
        let size = texture.map_or([0.0; 2], |t| [t.width() as f32, t.height() as f32]);
        match self.externals.iter_mut().find(|e| &*e.0 == source) {
            Some(e) => (e.1, e.2) = (group, size),
            None => self.externals.push((source.into(), group, size)),
        }
    }

    /// The platform could not load texture `id`: its placeholder stays.
    pub fn fail_texture(&mut self, id: TextureId) {
        self.textures.fail(id);
    }

    /// Measures text in units drawn at `scale` physical pixels each.
    pub fn measure(&mut self, scale: f32) -> PainterMeasure<'_> {
        self.sync_fonts();
        PainterMeasure {
            text: &mut self.text,
            raster: self.raster.as_deref_mut(),
            scale,
        }
    }

    pub fn stats(&self) -> PainterStats {
        PainterStats {
            textures: self.textures.stats(),
            text: self.text.stats(),
            instances: self.last.0,
            draws: self.last.1,
            passes: self.last.2,
            externals: self.externals.iter().filter(|e| e.1.is_some()).count(),
            blurred: self.blurred,
        }
    }

    /// The frame's draws were submitted: the next draw starts a frame.
    pub fn submitted(&mut self) {
        self.drawing = false;
    }

    /// Runs drawn with fonts that changed since, or for another language
    /// than the UI's now (`ddi_l10n::current`), are drawn again; the
    /// rasterizer is told the language ([`RunRasterizer::set_language`])
    /// and that of DDI's judgment words
    /// ([`RunRasterizer::words_language`]).
    fn sync_fonts(&mut self) {
        if let Some(v) = self.raster.as_ref().map(|r| r.fonts_version())
            && v != self.fonts_version
        {
            self.fonts_version = v;
            self.text.clear();
        }
        let tag = ddi_l10n::current().tag;
        if self.language != tag {
            self.language = tag.to_string();
            if let Some(r) = self.raster.as_mut() {
                r.set_language(tag);
            }
            self.text.clear();
        }
        let words = ddi_l10n::judgments::language().map(|l| l.tag);
        if self.words_language != words {
            self.words_language = words;
            if let (Some(tag), Some(r)) = (words, self.raster.as_mut()) {
                r.words_language(tag);
            }
        }
    }

    /// Draws `list` into `target` (`size` pixels, `scale` pixels a unit),
    /// cleared to `clear` first, else drawn over. Draws until
    /// [`Painter::submitted`] make one frame (pages and textures they use
    /// stay). At each
    /// [`Command::External`] the pass ends and `external` records the
    /// shell's own drawing into `encoder`; the list goes on over it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        target: &wgpu::TextureView,
        size: [u32; 2],
        scale: f32,
        clear: Option<wgpu::Color>,
        list: &DrawList,
        external: &mut dyn FnMut(u32, &mut wgpu::CommandEncoder),
    ) {
        // A new frame, unless the last draw was not submitted yet.
        let new_frame = !std::mem::replace(&mut self.drawing, true);
        if new_frame {
            self.sync_fonts();
            self.textures.begin_frame();
            self.text.begin_frame();
        }
        let Painter {
            gpu,
            textures,
            text,
            raster,
            instances,
            steps,
            unprepared,
            externals,
            blurred,
            ..
        } = self;
        // A second draw before the frame is submitted (the play's chat
        // layer, then its overlay) keeps the first one's instances: the
        // buffer is written once a frame, at the submit, and every draw's
        // passes read their own range of it. (A painter never told it was
        // submitted is not let grow without end.)
        if new_frame || instances.len() > FRAME_INSTANCES {
            instances.clear();
        }
        steps.clear();
        if let Some(raster) = raster.as_deref_mut().filter(|_| new_frame) {
            text.compact(&mut Sink {
                raster,
                device,
                queue,
                gpu,
            });
        }
        let s = scale.max(1e-3);
        let with_stencil = uses_stencil(list);
        let mut clips = Clips::new(with_stencil, s, size);
        let linear = |m: [f32; 6]| {
            (
                [m[0] * s, m[1] * s, m[2] * s, m[3] * s],
                [m[4] * s, m[5] * s],
            )
        };
        // A clip's quad, untextured, drawing nothing but the stencil.
        let clip_quad = |corners: &[[f32; 2]; 4]| {
            let p = corners.map(|c| [c[0] * s, c[1] * s]);
            Instance {
                axes: [p[0][0], p[0][1], p[1][0], p[1][1]],
                mode: UNTEXTURED | PROJECTED,
                rect: [p[2][0], p[2][1], p[3][0], p[3][1]],
                // Opaque (the base's colors), so the alpha test keeps it;
                // it draws no color.
                ..Instance::BASE
            }
        };
        for command in &list.commands {
            match command {
                Command::PushClip(r) => clips.push(*r),
                Command::PushClipQuad { corners, bound } => {
                    if let Some((sc, stencil)) = clips.push_quad(corners, *bound) {
                        add(
                            steps,
                            instances.len() as u32,
                            Bind::Blank,
                            Blend::NoEffect,
                            sc,
                            Some(stencil),
                        );
                        instances.push(clip_quad(corners));
                    }
                }
                Command::PopClip => {
                    if let Some((corners, sc, stencil)) = clips.pop() {
                        add(
                            steps,
                            instances.len() as u32,
                            Bind::Blank,
                            Blend::NoEffect,
                            sc,
                            Some(stencil),
                        );
                        instances.push(clip_quad(&corners));
                    }
                }
                Command::External(slot) => steps.push(Step::External(*slot)),
                Command::Quad(q) => {
                    let Some((sc, stencil)) = clips.draw(q.mask) else {
                        continue;
                    };
                    let (bind, mode, colors) = match q.texture {
                        None => (Bind::Blank, UNTEXTURED, q.colors),
                        // An image the shell draws (never loaded), else its
                        // own size, or another of the same source.
                        Some(id) => {
                            let drawn = match external_image(externals, textures, id) {
                                Some(Some(i)) => Some(Bind::External(i)),
                                Some(None) => None,
                                None => textures.resolve(id).map(Bind::Image),
                            };
                            match drawn {
                                Some(bind) => (bind, 0, q.colors),
                                None if q.shape.hide_unloaded => continue,
                                None => {
                                    let [r, g, b] = PLACEHOLDER;
                                    (Bind::Blank, UNTEXTURED, q.colors.map(|c| [r, g, b, c[3]]))
                                }
                            }
                        }
                    };
                    // Covered: the image's middle that fills the rectangle;
                    // contained: the rectangle narrowed to the image's
                    // shape, centered (nothing drawn until its size is
                    // known).
                    let image = match bind {
                        _ if q.fit == Fit::Stretch => None,
                        Bind::Image(id) => textures
                            .get(id)
                            .map(|i| [i.texture.width() as f32, i.texture.height() as f32]),
                        Bind::External(i) => externals.get(i).map(|e| e.2),
                        _ => None,
                    };
                    let (uv, rect) = match (q.fit, image) {
                        (Fit::Stretch, _) | (Fit::Cover, None) => (q.uv, q.rect),
                        (Fit::Contain, None) => continue,
                        (fit, Some([iw, ih])) => {
                            let m = q.transform.0;
                            let w = (q.rect[2] - q.rect[0]).abs() * m[0].hypot(m[1]);
                            let h = (q.rect[3] - q.rect[1]).abs() * m[2].hypot(m[3]);
                            if fit == Fit::Cover {
                                (ddi_actor::background::cover_uv(w, h, iw, ih), q.rect)
                            } else {
                                let shown = w / h.max(f32::MIN_POSITIVE);
                                (q.uv, contain_rect(q.rect, shown, iw / ih.max(1.0)))
                            }
                        }
                    };
                    let colors = if q.fit == Fit::Cover
                        && matches!(bind, Bind::Blank)
                        && q.texture.is_some()
                    {
                        // Keep the previous base visible while a new picture loads.
                        [[0.0; 4]; 4]
                    } else {
                        colors
                    };
                    let mode = mode | if q.glow { GLOW } else { 0 };
                    let instance = match &q.projected {
                        Some(p) => {
                            let c = p.corners.map(|c| [c[0] * s, c[1] * s]);
                            Instance {
                                axes: [c[0][0], c[0][1], c[1][0], c[1][1]],
                                mode: mode | PROJECTED,
                                rect: [c[2][0], c[2][1], c[3][0], c[3][1]],
                                uv,
                                colors: colors.map(pack),
                                w: p.w,
                                ..Instance::BASE
                            }
                        }
                        None => {
                            let (axes, origin) = linear(q.transform.0);
                            let sh = &q.shape;
                            let mode = mode
                                | if sh.is_cut() { CUT } else { 0 }
                                | if sh.saturation != 1.0 { SATURATION } else { 0 }
                                | if q.blur != [0.0; 2] { BLUR } else { 0 }
                                | if sh.vivid.is_some() { VIVID } else { 0 }
                                | if sh.vivid.is_some_and(|v| v.screen_space) {
                                    VIVID_SCREEN
                                } else {
                                    0
                                };
                            // Only the palette repeats (every 4 s); the
                            // evolving noise's time never wraps.
                            let clock = sh.vivid.map_or([0.0; 2], ddi_actor::Vivid::clock);
                            // A curve's piece: its cubic in place of the
                            // cut (never both: a curve is not cut).
                            let (mode, shape, shape2) = match sh.graph {
                                Some(g) => (
                                    (mode & !CUT) | GRAPH,
                                    g.y,
                                    [g.stroke, graph_fill(g.fill), sh.saturation, 0.0],
                                ),
                                None => (
                                    mode,
                                    [sh.radius[0], sh.radius[1], sh.soft[0], sh.soft[1]],
                                    [sh.outline[0], sh.outline[1], sh.saturation, 0.0],
                                ),
                            };
                            Instance {
                                axes,
                                origin,
                                mode,
                                rect,
                                uv,
                                colors: colors.map(pack),
                                w: sh.vivid.map_or(Instance::BASE.w, |v| v.rect),
                                shape,
                                shape2,
                                blur: [q.blur[0], q.blur[1], clock[0], clock[1]],
                                ..Instance::BASE
                            }
                        }
                    };
                    add(steps, instances.len() as u32, bind, q.blend, sc, stencil);
                    instances.push(instance);
                }
                Command::Text(t) => {
                    let (Some((sc, stencil)), Some(raster)) =
                        (clips.draw(t.mask), raster.as_deref_mut())
                    else {
                        continue;
                    };
                    let mut sink = Sink {
                        raster,
                        device,
                        queue,
                        gpu,
                    };
                    // Drawn at the size it is shown (the transform's
                    // scale, in quarter steps of an octave), so a zoomed
                    // run stays sharp; turned ones are sampled.
                    let zoom = run_zoom(&t.transform);
                    let r = s * zoom;
                    let Some(placed) = text.place(&t.text, &t.style, r, &mut sink) else {
                        continue;
                    };
                    let cell = placed.cell;
                    let (w, h) = (cell.width as f32, cell.height as f32);
                    // The texels its quads may sample: its cell's alone
                    // ([`COVERAGE`]), however the quads cover them.
                    let p = PAGE as f32;
                    let kept = [
                        cell.x as f32 / p,
                        cell.y as f32 / p,
                        cell.right() as f32 / p,
                        cell.bottom() as f32 / p,
                    ];
                    // In the run's own units.
                    let baseline = placed.metrics.baseline / r;
                    let m = t.transform.0;
                    let one_for_one = m[1] == 0.0 && m[2] == 0.0 && m[0] == zoom && m[3] == zoom;
                    let x0 = -placed.pen[0] / r;
                    let y0 = baseline - placed.pen[1] / r;
                    let cell_rect = [x0, y0, x0 + w / r, y0 + h / r];
                    if let Some(curve) = t.curve {
                        // Narrow adjacent strips bend the glyphs themselves, not
                        // just their baselines. Shared endpoints/UVs avoid seams;
                        // the same cached run works at every bend and cap width.
                        let snap = if one_for_one {
                            let pen = t.transform.apply([0.0, baseline]);
                            pen.map(|p| (p * s).round() - p * s)
                        } else {
                            [0.0; 2]
                        };
                        let strips = (w / 2.0).ceil().clamp(1.0, 256.0) as u32;
                        for i in 0..strips {
                            let a = i as f32 / strips as f32;
                            let b = (i + 1) as f32 / strips as f32;
                            let points =
                                curve.corners([x0 + a * w / r, y0, x0 + b * w / r, y0 + h / r]);
                            let (points, ws) = if let Some((m, camera)) = &t.perspective {
                                let Some((seen, ws)) = camera.project_quad(m, points) else {
                                    continue;
                                };
                                (seen.map(|p| [p[0] * s, p[1] * s]), ws)
                            } else {
                                (
                                    points.map(|p| {
                                        let p = t.transform.apply(p);
                                        [p[0] * s + snap[0], p[1] * s + snap[1]]
                                    }),
                                    [1.0; 4],
                                )
                            };
                            add(
                                steps,
                                instances.len() as u32,
                                Bind::Page(placed.page),
                                t.blend,
                                sc,
                                stencil,
                            );
                            instances.push(Instance {
                                axes: [points[0][0], points[0][1], points[1][0], points[1][1]],
                                rect: [points[2][0], points[2][1], points[3][0], points[3][1]],
                                mode: COVERAGE | PROJECTED,
                                uv: [
                                    (cell.x as f32 + a * w) / p,
                                    cell.y as f32 / p,
                                    (cell.x as f32 + b * w) / p,
                                    cell.bottom() as f32 / p,
                                ],
                                colors: [pack(t.color); 4],
                                w: ws,
                                shape: kept,
                                ..Instance::BASE
                            });
                        }
                        continue;
                    }
                    let blurred = t.blur != [0.0; 2];
                    let (axes, origin, rect, extra, ws, blur) = if let Some(view) = &t.perspective {
                        let Some((top, bottom, ws)) = project_rect(view, cell_rect, s) else {
                            continue;
                        };
                        (top, [0.0; 2], bottom, PROJECTED, ws, [0.0; 2])
                    } else if one_for_one {
                        // The page's texels one for one: the pen on a
                        // whole pixel; the blur in pixels.
                        let pen = t.transform.apply([0.0, baseline]);
                        let x = (pen[0] * s).round() - placed.pen[0];
                        let y = (pen[1] * s).round() - placed.pen[1];
                        let k = zoom * s;
                        (
                            [1.0, 0.0, 0.0, 1.0],
                            [x, y],
                            [0.0, 0.0, w, h],
                            if blurred { BLUR } else { 0 },
                            [1.0; 4],
                            [t.blur[0] * k, t.blur[1] * k],
                        )
                    } else {
                        let (axes, origin) = linear(m);
                        (
                            axes,
                            origin,
                            cell_rect,
                            if blurred { BLUR } else { 0 },
                            [1.0; 4],
                            t.blur,
                        )
                    };
                    add(
                        steps,
                        instances.len() as u32,
                        Bind::Page(placed.page),
                        t.blend,
                        sc,
                        stencil,
                    );
                    instances.push(Instance {
                        axes,
                        origin,
                        mode: COVERAGE | extra,
                        rect,
                        uv: kept,
                        colors: [pack(t.color); 4],
                        w: ws,
                        shape: kept,
                        blur: [blur[0], blur[1], 0.0, 0.0],
                        ..Instance::BASE
                    });
                }
            }
        }
        if let Some(raster) = raster.as_deref_mut() {
            let mut sink = Sink {
                raster,
                device,
                queue,
                gpu,
            };
            text.flush(&mut sink);
            text.trim(PAGE_TRIM_FRAMES, &mut sink);
        }
        // Dropped, not destroyed: what this frame's encoder (or one not
        // submitted yet) uses stays alive until done with.
        drop(textures.evict());
        // Images loaded since, and still kept: filter once, then generate
        // mipmaps, before the passes that sample them.
        for id in unprepared.drain(..) {
            if let Some(image) = textures.peek(id) {
                if textures.key(id).is_some_and(|key| key.blurred) {
                    gpu.gaussian
                        .get_or_insert_with(|| crate::gaussian::Gaussian::new(device))
                        .record(device, encoder, &image.texture);
                    *blurred += 1;
                }
                gpu.mipmaps.record(
                    device,
                    encoder,
                    &image.texture,
                    wgpu::TextureFormat::Rgba8Unorm,
                );
            }
        }
        gpu.instances
            .upload(device, queue, bytemuck::cast_slice(instances));
        let g = Globals {
            scale: [2.0 / size[0].max(1) as f32, -2.0 / size[1].max(1) as f32],
            translate: [-1.0, 1.0],
            linear: if self.format.is_srgb() { 1.0 } else { 0.0 },
            _pad: [0.0; 3],
        };
        queue.write_buffer(&gpu.globals, 0, bytemuck::bytes_of(&g));

        for step in steps.iter() {
            if let Step::Draw(b) = step {
                gpu.ensure(device, (b.blend, b.stencil.map(|s| s.0)));
            }
        }
        let stencil_view = with_stencil.then(|| gpu.stencil.view(device, size));
        let (mut draws, mut passes) = (0, 0);
        let mut first = true;
        let mut at = 0;
        loop {
            let end = steps[at..]
                .iter()
                .position(|s| matches!(s, Step::External(_)))
                .map_or(steps.len(), |p| at + p);
            let load = match (first, clear) {
                (true, Some(c)) => Some(wgpu::LoadOp::Clear(c)),
                _ if end > at => Some(wgpu::LoadOp::Load),
                _ => None,
            };
            if let Some(load) = load {
                passes += 1;
                // The stencil is cleared in the frame's first pass, kept after.
                let stencil = stencil_view.map(|v| stencil::Attachment::pass(v, passes == 1));
                let mut pass =
                    crate::gpu::color_pass(encoder, "ddi-painter", target, load, stencil);
                pass.set_bind_group(0, &gpu.globals_group, &[]);
                let mut blend = None;
                let mut reference = None;
                let mut scissor_now = None;
                let mut bound = crate::textured::Bound::default();
                for step in &steps[at..end] {
                    let Step::Draw(b) = step else { continue };
                    let group = match b.bind {
                        Bind::Blank => Some(&gpu.blank),
                        Bind::Image(id) => textures.peek(id).map(|i| &i.group),
                        Bind::External(i) => externals.get(i).and_then(|e| e.1.as_ref()),
                        Bind::Page(p) => {
                            gpu.pages.get(p).and_then(Option::as_ref).map(|p| &p.group)
                        }
                    };
                    let Some(group) = group else { continue };
                    let key = (b.blend, b.stencil.map(|s| s.0));
                    if blend != Some(key) {
                        let Some(p) = gpu.pipelines.get(key) else {
                            continue;
                        };
                        pass.set_pipeline(p);
                        blend = Some(key);
                    }
                    if let Some((_, r)) = b.stencil
                        && reference != Some(r)
                    {
                        pass.set_stencil_reference(r);
                        reference = Some(r);
                    }
                    if scissor_now != Some(b.scissor) {
                        let [x, y, w, h] = b.scissor;
                        pass.set_scissor_rect(x, y, w, h);
                        scissor_now = Some(b.scissor);
                    }
                    bound.texture(&mut pass, group);
                    for (buffer, range) in gpu.instances.pieces(b.start..b.end) {
                        bound.instances(&mut pass, buffer);
                        pass.draw(0..6, range);
                        draws += 1;
                    }
                }
            }
            first = false;
            match steps.get(end) {
                Some(Step::External(slot)) => {
                    external(*slot, encoder);
                    at = end + 1;
                }
                _ => break,
            }
        }
        self.last = (self.instances.len(), draws, passes);
    }
}

/// The external image texture `id` is drawn from: `Some(Some(i))` with
/// one, `Some(None)` a source the shell draws that has none now, `None` an
/// ordinary texture.
fn external_image(
    externals: &[(Arc<str>, Option<wgpu::BindGroup>, [f32; 2])],
    textures: &TextureCache<Image>,
    id: TextureId,
) -> Option<Option<usize>> {
    if externals.is_empty() {
        return None;
    }
    let key = textures.key(id)?;
    if key.blurred {
        return None;
    }
    let i = externals.iter().position(|e| e.0 == key.source)?;
    Some(externals[i].1.is_some().then_some(i))
}

/// [`Painter::measure`]: measures runs as the painter draws them, through
/// its cache; without a rasterizer, [`FixedMeasure`].
pub struct PainterMeasure<'a> {
    text: &'a mut RunCache,
    raster: Option<&'a mut (dyn RunRasterizer + 'static)>,
    scale: f32,
}

impl TextMeasure for PainterMeasure<'_> {
    fn measure(&mut self, text: &str, style: &TextStyle) -> RunMetrics {
        let Some(raster) = self.raster.as_deref_mut() else {
            return FixedMeasure.measure(text, style);
        };
        let mut f = |t: &str, st: &TextStyle, k: f32| raster.measure(t, st, k);
        Measurer {
            cache: self.text,
            measure: &mut f,
            scale: self.scale,
        }
        .measure(text, style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The 2D pass's shader is WebGL2's too (text pages' samples kept to
    /// a run's cell among it).
    #[test]
    fn shader_compiles_for_webgl2() {
        let module = naga::front::wgsl::parse_str(&shader_source()).expect("painter WGSL");
        let info = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("painter validation");
        for (shader_stage, entry) in [
            (naga::ShaderStage::Vertex, "vs_main"),
            (naga::ShaderStage::Fragment, "fs_main"),
        ] {
            let options = naga::back::glsl::Options {
                version: naga::back::glsl::Version::Embedded {
                    version: 300,
                    is_webgl: true,
                },
                ..Default::default()
            };
            let pipeline = naga::back::glsl::PipelineOptions {
                shader_stage,
                entry_point: entry.into(),
                multiview: None,
            };
            let mut glsl = String::new();
            naga::back::glsl::Writer::new(
                &mut glsl,
                &module,
                &info,
                &options,
                &pipeline,
                naga::proc::BoundsCheckPolicies::default(),
            )
            .expect("GLSL writer")
            .write()
            .expect("GLSL ES 3.0 painter");
        }
    }

    #[test]
    fn contained_images_keep_their_shape() {
        // A 2:1 image in a 1:1 box: full width, half height, centered.
        assert_eq!(
            contain_rect([-0.5, -0.5, 0.5, 0.5], 1.0, 2.0),
            [-0.5, -0.25, 0.5, 0.25]
        );
        // A 4:3 image in a 64×48 box fills it; a 1:2 one is narrowed.
        assert_eq!(
            contain_rect([0.0, 0.0, 64.0, 48.0], 64.0 / 48.0, 4.0 / 3.0),
            [0.0, 0.0, 64.0, 48.0]
        );
        assert_eq!(
            contain_rect([0.0, 0.0, 64.0, 48.0], 64.0 / 48.0, 0.5),
            [20.0, 0.0, 44.0, 48.0]
        );
    }

    #[test]
    fn shader_validates() {
        let source = shader_source();
        let module = wgpu::naga::front::wgsl::parse_str(&source).expect("WGSL parses");
        wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::empty(),
        )
        .validate(&module)
        .expect("WGSL validates");
    }

    /// WebGL2 binds uniforms in multiples of 16 bytes, and the shader's
    /// globals are the struct written to them.
    #[test]
    fn the_globals_are_whole_sixteens_on_both_sides() {
        let module = wgpu::naga::front::wgsl::parse_str(&shader_source()).expect("parses");
        let (_, ty) = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("Globals"))
            .expect("Globals");
        let wgpu::naga::TypeInner::Struct { span, .. } = ty.inner else {
            panic!("{ty:?}")
        };
        assert_eq!(span as usize, std::mem::size_of::<Globals>());
        assert_eq!(span % 16, 0);
    }

    #[test]
    fn runs_are_drawn_at_their_zoom_in_quarter_octaves() {
        use crate::draw2d::Affine;
        assert_eq!(run_zoom(&Affine::translate(3.0, 4.0)), 1.0);
        assert_eq!(run_zoom(&Affine::scale(2.0, 2.0)), 2.0);
        // Turning keeps the size.
        assert!((run_zoom(&Affine::rotate(0.7).then(Affine::scale(2.0, 2.0))) - 2.0).abs() < 1e-6);
        // 1.1 is nearer 2^(1/4) than 1.
        assert_eq!(run_zoom(&Affine::scale(1.1, 1.1)), 0.25f32.exp2());
        assert_eq!(run_zoom(&Affine::scale(100.0, 100.0)), 8.0);
        assert_eq!(run_zoom(&Affine::scale(0.0, 1.0)), 1.0);
    }

    #[test]
    fn colors_pack_as_bytes_in_order() {
        assert_eq!(pack([1.0, 0.0, 0.5, 1.0]).to_le_bytes(), [255, 0, 128, 255]);
        assert_eq!(pack([2.0, -1.0, 0.0, 0.0]), 255);
    }

    #[test]
    fn draws_join_while_nothing_changes() {
        let full = [0, 0, 100, 100];
        let half = [0, 0, 50, 100];
        let mut steps = Vec::new();
        add(&mut steps, 0, Bind::Blank, Blend::Normal, full, None);
        add(&mut steps, 1, Bind::Blank, Blend::Normal, full, None);
        add(&mut steps, 2, Bind::Page(0), Blend::Normal, full, None);
        add(&mut steps, 3, Bind::Page(0), Blend::Add, full, None);
        add(&mut steps, 4, Bind::Page(0), Blend::Add, half, None);
        steps.push(Step::External(7));
        // Not after the slot, though everything else matches.
        add(&mut steps, 5, Bind::Page(0), Blend::Add, half, None);
        let ranges: Vec<_> = steps
            .iter()
            .map(|s| match s {
                Step::Draw(b) => (b.start, b.end),
                Step::External(n) => (100 + n, 0),
            })
            .collect();
        assert_eq!(
            ranges,
            vec![(0, 2), (2, 3), (3, 4), (4, 5), (107, 0), (5, 6)]
        );
    }

    #[test]
    fn masks_and_turned_clips_need_the_stencil() {
        let mut l = DrawList::new();
        l.rect([0.0, 0.0, 1.0, 1.0], [1.0; 4]);
        l.push_clip([0.0, 0.0, 1.0, 1.0]);
        assert!(!uses_stencil(&l));
        l.push(Command::PushClipQuad {
            corners: [[0.0; 2]; 4],
            bound: [0.0; 4],
        });
        assert!(uses_stencil(&l));
        let mut m = DrawList::new();
        m.quad(crate::draw2d::Quad {
            mask: Mask::Outside,
            ..crate::draw2d::Quad::plain([0.0; 4], [1.0; 4])
        });
        assert!(uses_stencil(&m));
    }

    #[test]
    fn runs_in_perspective_are_projected_by_their_corners() {
        let camera = ddi_actor::Perspective {
            vanish: [100.0, 100.0],
            distance: 400.0,
            near: 1.0,
            far: 1400.0,
        };
        // The run's space 100 units nearer the eye, at the vanishing point.
        let mut m = [0.0; 16];
        m[0] = 1.0;
        m[5] = 1.0;
        m[10] = 1.0;
        m[12] = 100.0;
        m[13] = 100.0;
        m[14] = 100.0;
        m[15] = 1.0;
        let (top, bottom, w) = project_rect(&(m, camera), [0.0, 0.0, 30.0, 10.0], 2.0).unwrap();
        // 4/3 as big, two pixels a unit.
        let k = 400.0 / 300.0;
        assert!((top[0] - 200.0).abs() < 1e-3 && (top[2] - (100.0 + 30.0 * k) * 2.0).abs() < 1e-3);
        assert!((bottom[1] - (100.0 + 10.0 * k) * 2.0).abs() < 1e-3);
        assert!(w.iter().all(|&w| (w - 0.75).abs() < 1e-6));
        // Behind the eye: not drawn.
        m[14] = 500.0;
        assert!(project_rect(&(m, camera), [0.0, 0.0, 1.0, 1.0], 1.0).is_none());
    }

    #[test]
    fn clips_count_levels_in_the_stencil_and_take_them_back() {
        let quad = [[10.0, 0.0], [20.0, 10.0], [10.0, 20.0], [0.0, 10.0]];
        let mut c = Clips::new(true, 2.0, [100, 100]);
        assert_eq!(
            c.draw(Mask::None),
            Some(([0, 0, 100, 100], Some((Kind::Level, 0))))
        );
        // A turned clip counts where it is, at level 0, within the target.
        assert_eq!(
            c.push_quad(&quad, [0.0, 0.0, 20.0, 20.0]),
            Some(([0, 0, 100, 100], (Kind::ClipIn, 0)))
        );
        // Inside: level 1 and its bound's scissor; a mask tested there.
        assert_eq!(
            c.draw(Mask::None),
            Some(([0, 0, 40, 40], Some((Kind::Level, 1))))
        );
        assert_eq!(
            c.draw(Mask::Inside),
            Some(([0, 0, 40, 40], Some((Kind::Masked, 0x81))))
        );
        // A rectangle inside it counts nothing; a second quad counts
        // within the first's scissor.
        c.push([5.0, 5.0, 50.0, 50.0]);
        assert_eq!(
            c.push_quad(&quad, [0.0, 0.0, 15.0, 15.0]),
            Some(([10, 10, 30, 30], (Kind::ClipIn, 1)))
        );
        // A clear of the mask covers the whole target.
        assert_eq!(
            c.draw(Mask::Clear),
            Some(([0, 0, 100, 100], Some((Kind::MaskClear, 0))))
        );
        // Popped: each counted quad again, at its own level, with the
        // scissor it counted within.
        assert_eq!(c.pop(), Some((quad, [10, 10, 30, 30], (Kind::ClipOut, 2))));
        assert_eq!(c.pop(), None);
        assert_eq!(c.pop(), Some((quad, [0, 0, 100, 100], (Kind::ClipOut, 1))));
        assert_eq!(
            c.draw(Mask::None),
            Some(([0, 0, 100, 100], Some((Kind::Level, 0))))
        );
        // Without the stencil, a quad clips by its bound alone.
        let mut plain = Clips::new(false, 1.0, [100, 100]);
        assert_eq!(plain.push_quad(&quad, [0.0, 0.0, 20.0, 20.0]), None);
        assert_eq!(plain.draw(Mask::None), Some(([0, 0, 20, 20], None)));
        assert_eq!(plain.pop(), None);
    }
}

/// `vivid.wgsl` retypes Infinito's palette and its arrow's parameters:
/// they stay the skin's.
#[cfg(test)]
mod vivid_source {
    const SKIN: &str = "../../../assets/noteskins/dance/Infinito/";
    const COMPONENTS: &str = include_str!(concat!(
        "../../../assets/noteskins/dance/Infinito/",
        "_spiral components.svg"
    ));
    const COMPONENT: &str = include_str!(concat!(
        "../../../assets/noteskins/dance/Infinito/",
        "_spiral component.lua"
    ));
    const VIVID: &str = include_str!("vivid.wgsl");

    /// The numbers in `text`, in order.
    fn numbers(text: &str) -> Vec<f32> {
        text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
            .filter_map(|t| t.parse().ok())
            .collect()
    }

    /// `text` between `from` and the next `to`.
    fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
        let start = text
            .find(from)
            .unwrap_or_else(|| panic!("{SKIN}: no {from:?}"))
            + from.len();
        let end = text[start..]
            .find(to)
            .unwrap_or_else(|| panic!("{SKIN}: no {to:?}"));
        &text[start..start + end]
    }

    #[test]
    fn the_palette_stops_are_the_skins() {
        let stops: Vec<[f32; 3]> = between(
            COMPONENTS,
            "<linearGradient id=\"palette\">",
            "</linearGradient>",
        )
        .split("stop-color=\"#")
        .skip(1)
        .map(|s| {
            let hex = |i: usize| f32::from(u8::from_str_radix(&s[i..i + 2], 16).unwrap());
            [hex(0), hex(2), hex(4)]
        })
        .collect();
        let ramp = between(VIVID, "let palette = array<vec3<f32>, 8>(", ");");
        let shader: Vec<[f32; 3]> = ramp
            .split("vec3<f32>(")
            .skip(1)
            .map(|v| {
                let n = numbers(v.split(')').next().unwrap());
                [n[0], n[1], n[2]]
            })
            .collect();
        assert_eq!(stops.len(), 8);
        assert_eq!(shader, stops);
    }

    #[test]
    fn the_parameters_are_the_arrows() {
        // The arrow shape, Vivid, not rainbow: every number the shader
        // sets is one the skin's Lua writes (the onigiri's is the one it
        // does not set).
        let lua = numbers(between(COMPONENT, "Params=", "Images="));
        let shader: Vec<f32> = VIVID
            .lines()
            .filter(|l| l.contains("m.params["))
            .flat_map(|l| numbers(l.split('(').nth(1).unwrap().split(')').next().unwrap()))
            .collect();
        assert_eq!(shader.len(), 4 + 4 + 1 + 4);
        for n in &shader {
            assert!(lua.contains(n), "{n} is not in the skin's Params");
        }
    }
}
