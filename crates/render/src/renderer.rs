//! Owns the pipelines and draws one frame.

use ddi_chart::Layout;
use ddi_engine::frame::Frame;
use ddi_engine::rules::JudgeNames;

use crate::background::BackgroundPipeline;
use crate::color::to_target;
use crate::noteskin::NoteLayer;
use crate::offscreen::{self, Offscreen};
use crate::scene::{self, RenderOptions, Segment, Skin};
use crate::sprite::SpritePipeline;
use crate::text::TextPipeline;
use crate::textured::TexturedPipeline;

/// How a noteskin's quads blend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkinBlending {
    /// As everything else (in linear light on an sRGB target).
    Scene,
    /// As StepMania's, in encoded values, through this plain view of the
    /// sRGB target ([`Renderer::render`]'s `plain_view`; WebGPU).
    PlainView(wgpu::TextureFormat),
    /// As StepMania's, every frame drawn offscreen with the scene in this
    /// float format (the device must render and blend it) and copied to
    /// the sRGB target (WebGL2, whose surface has no other view).
    Offscreen(wgpu::TextureFormat),
    /// Frames for a plain texture of encoded values the 2D pass samples
    /// (Options' field preview, [`crate::field_preview`]), drawn as on an
    /// sRGB target: offscreen in this float format as
    /// [`SkinBlending::Offscreen`], and encoded into the target at the
    /// end. The target's format is plain (`Rgba8Unorm`), on every backend.
    Encoded(wgpu::TextureFormat),
}

impl SkinBlending {
    /// How a field drawn into a plain texture blends: through `float` (a
    /// float format the device renders and blends; `None`: straight into
    /// the plain texture).
    pub fn for_picture(float: Option<wgpu::TextureFormat>) -> SkinBlending {
        match float {
            Some(f) => SkinBlending::Encoded(f),
            None => SkinBlending::Scene,
        }
    }
}

/// What the last frame's scene took on the GPU's side, for a shell's
/// frame recorder: its render passes, and (drawn offscreen, WebGL2) the
/// conversions between the scene and the plain texture and the pixels
/// they covered.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    pub passes: u32,
    pub conversions: u32,
    pub converted_px: u64,
    pub sprites: u32,
    pub quads: u32,
    /// The runs the skins' quads are drawn in.
    pub quad_batches: u32,
}

pub struct Renderer {
    /// The last frame's [`FrameStats`].
    frame_stats: FrameStats,
    /// Skins' quads put in fewer batches ([`Renderer::set_batching`]).
    batching: bool,
    /// The ruleset's names as last shown in the player's language
    /// ([`shown_names`]).
    shown_names: Option<ShownNames>,
    /// The touch screens' quit button, drawn over a play
    /// ([`Renderer::set_quit_button`]).
    quit_button: Option<[f32; 3]>,
    /// Opponents' fields drawn after the play's ([`scene::Miniature`]).
    miniatures: Vec<scene::Miniature>,
    under_miniatures: Vec<crate::sprite::Instance>,
    background: BackgroundPipeline,
    sprites: SpritePipeline,
    textured: TexturedPipeline,
    text: TextPipeline,
    hud: crate::hud::Hud,
    /// Where the last frame showed the HUD's parts.
    hud_spots: crate::hud::HudSpots,
    /// The HUD's score as it counts (`crate::score_count`).
    score_count: Option<crate::score_count::ScoreCount>,
    /// [`SkinBlending::Offscreen`]: every frame is drawn offscreen, while
    /// skins are drawn ([`Renderer::set_skins_drawn`]).
    offscreen: Option<Offscreen>,
    /// [`Renderer::retargets`].
    retargets: u32,
    /// The target's format, and the float one of [`SkinBlending::Offscreen`].
    format: wgpu::TextureFormat,
    offscreen_format: Option<wgpu::TextureFormat>,
    pub skin: Skin,
    /// The target format is sRGB (blending and sampling in linear light).
    srgb: bool,
    /// A work's back and mask layers' quads ([`Renderer::set_stage_quads`]).
    stage_back: Vec<crate::textured::TexQuad>,
    stage_mask: Vec<crate::textured::TexQuad>,
    field_underlay: Vec<crate::textured::TexQuad>,
    /// The underlay fades in over this many target pixels from its top
    /// ([`Renderer::set_field_underlay_fade`]).
    underlay_fade: f32,
    underlay_image: Option<(u32, wgpu::Texture)>,
    underlay_back: Vec<crate::textured::TexQuad>,
    /// The last frame's scene, its lists' room reused by the next.
    scene: scene::SceneOutput,
    /// For skins' masks ([`crate::stencil`]).
    stencil: crate::stencil::Attachment,
    /// [`SkinBlending::Encoded`]: always offscreen, encoded at the end.
    encoded: bool,
    /// The skin's textures, shared with the other renderers on the device
    /// that draw it (`crate::skin_store`): held while installed.
    held_skin: Option<std::rc::Rc<crate::skin_store::SharedSkin>>,
    /// The shared skin before, while [`Renderer::install_noteskin`] puts
    /// on the next, until that one has looked for its own
    /// ([`Renderer::adopt_noteskin`]).
    leaving_skin: Option<std::rc::Rc<crate::skin_store::SharedSkin>>,
    /// A skin uploaded here, shared once its first frame packed it: its
    /// key and its textures' ids by the play's index.
    to_share: Option<(Option<crate::skin_store::ShareKey>, Vec<Option<u32>>)>,
}

/// A [`Renderer`] made a part at a time (round FU): its pipelines'
/// groups, each a step ([`RendererBuild::step`]), so that no frame makes
/// them all (on WebGL2 in Firefox, about 80 ms at once). What
/// [`Renderer::new`] makes at once, the same way and in the same order.
pub struct RendererBuild {
    format: wgpu::TextureFormat,
    skins: SkinBlending,
    encoded: bool,
    srgb: bool,
    fonts: Vec<&'static [u8]>,
    /// The scene's format and the offscreen target, with the skins'
    /// pipeline (made together: the second takes a millisecond).
    first: Option<(wgpu::TextureFormat, Option<Offscreen>, TexturedPipeline)>,
    background: Option<BackgroundPipeline>,
    sprites: Option<SpritePipeline>,
    /// The text's and the HUD's.
    last: Option<(TextPipeline, crate::hud::Hud)>,
}

impl RendererBuild {
    /// What [`Renderer::new`] would make with these, nothing made yet.
    pub fn new(format: wgpu::TextureFormat, skins: SkinBlending, fonts: &[&'static [u8]]) -> RendererBuild {
        let encoded = matches!(skins, SkinBlending::Encoded(_)) && format == offscreen::PLAIN;
        // Encoded, the scene is drawn as on an sRGB target.
        let srgb = format.is_srgb() || encoded;
        let skins = match skins {
            SkinBlending::PlainView(p) if srgb && !p.is_srgb() => skins,
            SkinBlending::Offscreen(_) if format.is_srgb() => skins,
            SkinBlending::Encoded(_) if encoded => skins,
            _ => SkinBlending::Scene,
        };
        RendererBuild {
            format,
            skins,
            encoded,
            srgb,
            fonts: fonts.to_vec(),
            first: None,
            background: None,
            sprites: None,
            last: None,
        }
    }

    /// Whether every part is made.
    pub fn done(&self) -> bool {
        self.last.is_some()
    }

    /// Makes its next part: whether all are made.
    pub fn step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        let (format, skins, srgb) = (self.format, self.skins, self.srgb);
        let Some((scene_format, _, _)) = &self.first else {
            // Offscreen, the scene's pipelines draw linear light into the
            // float texture.
            let (scene_format, offscreen) = match skins {
                SkinBlending::Offscreen(f) | SkinBlending::Encoded(f) => {
                    (f, Some(Offscreen::new(device, format, f)))
                }
                _ => (format, None),
            };
            let textured = match skins {
                SkinBlending::PlainView(p) => TexturedPipeline::new(device, format, Some(p), false),
                SkinBlending::Offscreen(f) | SkinBlending::Encoded(f) => {
                    TexturedPipeline::new(device, f, Some(offscreen::PLAIN), true)
                }
                SkinBlending::Scene => TexturedPipeline::new(device, format, None, false),
            };
            self.first = Some((scene_format, offscreen, textured));
            return false;
        };
        let scene_format = *scene_format;
        if self.background.is_none() {
            self.background = Some(BackgroundPipeline::new(device, scene_format, srgb));
            return false;
        }
        if self.sprites.is_none() {
            self.sprites = Some(SpritePipeline::new(device, scene_format, srgb));
            return false;
        }
        if self.last.is_none() {
            self.last = Some((
                TextPipeline::new(device, queue, scene_format, &self.fonts),
                crate::hud::Hud::new(device, queue, scene_format, srgb),
            ));
        }
        true
    }

    /// The renderer, what is left of it made now.
    pub fn finish(mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> Renderer {
        while !self.step(device, queue) {}
        let (Some((scene_format, offscreen, textured)), Some(background), Some(sprites), Some((text, hud))) =
            (self.first, self.background, self.sprites, self.last)
        else {
            unreachable!("every part made by the steps");
        };
        Renderer {
            frame_stats: FrameStats::default(),
            batching: true,
            shown_names: None,
            quit_button: None,
            miniatures: Vec::new(),
            under_miniatures: Vec::new(),
            background,
            sprites,
            textured,
            text,
            hud,
            hud_spots: Default::default(),
            score_count: None,
            offscreen_format: offscreen.as_ref().map(|_| scene_format),
            offscreen,
            retargets: 0,
            format: self.format,
            skin: Skin::default(),
            srgb: self.srgb,
            stage_back: Vec::new(),
            stage_mask: Vec::new(),
            field_underlay: Vec::new(),
            underlay_fade: 0.0,
            underlay_image: None,
            underlay_back: Vec::new(),
            held_skin: None,
            leaving_skin: None,
            to_share: None,
            scene: Default::default(),
            stencil: Default::default(),
            encoded: self.encoded,
        }
    }
}

impl Renderer {
    /// A renderer drawing to `format`, skins' quads blending as `skins`
    /// says (StepMania's ways only on an sRGB target).
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        skins: SkinBlending,
        fonts: &[&'static [u8]],
    ) -> Renderer {
        RendererBuild::new(format, skins, fonts).finish(device, queue)
    }

    /// Whether a skin's quads will be drawn, or others drawn as they are
    /// (a session with a skin, or with a field's underlay). With
    /// [`SkinBlending::Offscreen`], frames are drawn offscreen only then:
    /// without either the scene's pipelines draw to the target again.
    pub fn set_skins_drawn(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, drawn: bool) {
        // Encoded frames are offscreen whatever is drawn.
        let Some(float) = self.offscreen_format.filter(|_| !self.encoded) else {
            return;
        };
        if drawn == self.offscreen.is_some() {
            return;
        }
        let scene_format = if drawn { float } else { self.format };
        self.sprites.retarget(device, scene_format);
        self.background.retarget(device, scene_format);
        self.text.retarget(device, queue, scene_format);
        self.hud.retarget(device, scene_format);
        self.offscreen = drawn.then(|| Offscreen::new(device, self.format, float));
        self.retargets += 1;
    }

    /// How often [`Renderer::set_skins_drawn`] made the scene's pipelines
    /// and the text's atlas again so far (tests).
    #[doc(hidden)]
    pub fn retargets(&self) -> u32 {
        self.retargets
    }

    /// Makes a little more of what a play's first frames would stop for
    /// (the skin's materials and atlas, the quads' pipelines), called
    /// behind the start prompt; whether it is all made.
    pub fn warm(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        layer: Option<&dyn crate::noteskin::NoteLayer>,
    ) -> bool {
        /// A frame's share: a few milliseconds at most, compiled in place.
        const PIPELINES: usize = 3;
        if let Some(l) = layer {
            if !self.textured.warm_material(device, l.skin_materials()) {
                return false;
            }
            self.pack_noteskin(device, encoder, l);
        }
        self.textured.warm_pipelines(device, PIPELINES)
    }

    /// Packs the skin put on here (`layer`) into its atlas pages and
    /// shares it with the device's other renderers, each once: a frame
    /// does it too, this one for a skin readied before any is drawn.
    pub fn pack_noteskin(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        layer: &dyn crate::noteskin::NoteLayer,
    ) {
        self.textured.pack(device, encoder, layer.atlas_textures());
        self.share_packed(device);
    }

    /// [`Renderer::warm`] for a skin not put on yet, of `materials` (a
    /// skin another renderer has, `NoteLayer::skin_materials`): its
    /// materials registered and their pipelines made, a few a call;
    /// whether all are. Its quads find them by their source once the skin
    /// is put on (round DS-A, phase 4: a play's view made ahead).
    pub fn warm_materials(
        &mut self,
        device: &wgpu::Device,
        materials: &[crate::material::Compiled],
    ) -> bool {
        const PIPELINES: usize = 3;
        if !self.textured.warm_material(device, materials) {
            return false;
        }
        self.textured.warm_pipelines(device, PIPELINES)
    }

    /// Lets the textures kept at the frame's size go (offscreen, the
    /// stencil), for a renderer not drawing for a while: the next frame
    /// makes them again. Dropped, not destroyed: an encoder not yet
    /// submitted may still draw with them.
    pub fn release_targets(&mut self) {
        if let Some(o) = &mut self.offscreen {
            o.release_targets();
        }
        self.stencil.reset();
    }

    /// A texture for [`Renderer::set_background`], to be filled by the shell
    /// with sRGB-encoded pixels.
    pub fn create_background_texture(
        &self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> wgpu::Texture {
        self.background.create_texture(device, width, height)
    }

    /// Registers a filled background texture; returns the id a
    /// [`Backdrop`](crate::Backdrop) shows it by.
    pub fn add_background(&mut self, device: &wgpu::Device, texture: &wgpu::Texture) -> usize {
        self.background.add_texture(device, texture)
    }

    /// A background image of `size` pixels: its texture
    /// ([`Renderer::create_background_texture`]) filled by `fill` and
    /// registered ([`Renderer::add_background`]).
    pub fn add_background_image(
        &mut self,
        device: &wgpu::Device,
        [width, height]: [u32; 2],
        fill: impl FnOnce(&wgpu::Texture),
    ) -> usize {
        let texture = self.create_background_texture(device, width, height);
        fill(&texture);
        self.add_background(device, &texture)
    }

    /// A texture for a generated background, `width × height` pixels
    /// (`crate::generative`): drawn into by its pass, registered with
    /// [`Renderer::add_generated`].
    pub fn create_generated_texture(
        &self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> wgpu::Texture {
        self.background
            .create_generated_texture(device, width, height)
    }

    /// Registers a generated background's texture as a background image
    /// drawn at full brightness (its pass dims it); returns its id.
    pub fn add_generated(&mut self, device: &wgpu::Device, texture: &wgpu::Texture) -> usize {
        self.background.add_generated(device, texture)
    }

    /// Registers a generated background's texture darkened as a song's
    /// picture is, by the player's brightness (the dusk sky); returns its id.
    pub fn add_generated_picture(
        &mut self,
        device: &wgpu::Device,
        texture: &wgpu::Texture,
    ) -> usize {
        self.background.add_generated_picture(device, texture)
    }

    /// Generated background `id` draws from `texture` now.
    pub fn replace_generated(&mut self, device: &wgpu::Device, id: usize, texture: &wgpu::Texture) {
        self.background.replace_generated(device, id, texture);
    }

    /// Background image `id`'s view, size and whether it samples as
    /// linear light, for a generated background to draw it.
    pub fn background_picture(&self, id: usize) -> Option<(&wgpu::TextureView, [u32; 2], bool)> {
        self.background.picture(id)
    }

    /// The size of background image or movie `id` (its latest frame's),
    /// pixels.
    pub fn background_size(&self, id: usize) -> Option<[u32; 2]> {
        self.background.image_size(id)
    }

    /// Lets every background image and movie go: ids from
    /// [`Renderer::add_background`] and [`Renderer::add_video`] start
    /// again from the first.
    pub fn clear_backgrounds(&mut self) {
        self.background.clear_images();
    }

    /// Records `backdrop` alone, at full brightness and covering the whole
    /// `width × height` target (no field, no frame, no entrance) into
    /// `view`, over black.
    #[allow(clippy::too_many_arguments)]
    pub fn render_backdrop(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
        backdrop: crate::Backdrop,
    ) {
        self.background
            .render_backdrop(device, queue, encoder, view, width, height, backdrop);
    }

    /// A layer drawn over the backdrop and under the field from the next
    /// frame on (the room host's chat, plan `multiplayer-twitch`,
    /// C7): `texture`, premultiplied, the target's size, in the play's 2D
    /// painter's format, at `opacity`; `None` draws none.
    pub fn set_chat_layer(&mut self, device: &wgpu::Device, layer: Option<(&wgpu::Texture, f32)>) {
        self.background.set_overlay(device, layer);
    }

    /// Whether a chat layer is drawn.
    pub fn chat_layer_drawn(&self) -> bool {
        self.background.has_overlay()
    }

    /// The chat layer's size and the target's, pixels, as the last frame
    /// drew it (round ES).
    pub fn chat_layer_fit(&self) -> Option<([u32; 2], [u32; 2])> {
        self.background.overlay_fit()
    }

    /// The backgrounds' own pipeline: what a play's movie decks put their
    /// frames on.
    pub fn background_mut(&mut self) -> &mut BackgroundPipeline {
        &mut self.background
    }

    /// Refresh filtered copies after an external RGB movie frame upload.
    pub fn background_texture_changed(&mut self) {
        self.background.texture_changed();
    }

    /// Registers a movie for [`Renderer::set_video_frame`]; returns the id a
    /// [`Backdrop`](crate::Backdrop) shows it by.
    pub fn add_video(&mut self, device: &wgpu::Device, width: u32, height: u32) -> usize {
        self.background.add_video(device, width, height)
    }

    /// Shows a decoded movie frame (8-bit YUV 4:2:0 planes) in movie `id`;
    /// whether it was written.
    #[allow(clippy::too_many_arguments)]
    pub fn set_video_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: usize,
        width: u32,
        height: u32,
        planes: &[u8],
        bt709: bool,
        full_range: bool,
    ) -> bool {
        self.background
            .set_video_frame(device, queue, id, width, height, planes, bt709, full_range)
    }

    /// Shows device-owned NV12 planes. The shell owns their external lifetime.
    #[cfg(feature = "video-planes")]
    pub fn set_video_nv12(
        &mut self,
        device: &wgpu::Device,
        id: usize,
        y: &wgpu::Texture,
        uv: &wgpu::Texture,
        bt709: bool,
        full_range: bool,
    ) {
        self.background
            .set_video_nv12(device, id, y, uv, bt709, full_range);
    }

    /// A texture for a noteskin image ([`Renderer::add_noteskin_texture`]),
    /// filled by the shell with sRGB-encoded pixels.
    /// With `mipmaps` (a model's texture), every level, filled by
    /// [`Renderer::generate_noteskin_mipmaps`] once the first is.
    pub fn create_noteskin_texture(
        &self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        mipmaps: bool,
    ) -> wgpu::Texture {
        self.textured
            .create_texture(device, width, height, self.srgb, mipmaps)
    }

    /// Fills the mipmaps of a noteskin texture whose first level is filled.
    pub fn generate_noteskin_mipmaps(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        texture: &wgpu::Texture,
    ) {
        self.textured.generate_mipmaps(device, queue, texture);
    }

    /// Registers a filled noteskin texture; returns the id its quads use.
    pub fn add_noteskin_texture(&mut self, device: &wgpu::Device, texture: &wgpu::Texture) -> u32 {
        self.textured.add_texture(device, texture)
    }

    /// A noteskin image of `size` pixels: its texture
    /// ([`Renderer::create_noteskin_texture`]) filled by `fill`, its
    /// mipmaps made with `mipmaps`, and registered
    /// ([`Renderer::add_noteskin_texture`]).
    pub fn add_noteskin_image(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        [width, height]: [u32; 2],
        mipmaps: bool,
        fill: impl FnOnce(&wgpu::Texture),
    ) -> u32 {
        let texture = self.create_noteskin_texture(device, width, height, mipmaps);
        fill(&texture);
        if mipmaps {
            self.generate_noteskin_mipmaps(device, queue, &texture);
        }
        self.add_noteskin_texture(device, &texture)
    }

    /// A texture of `width × height` quads are drawn into each frame they
    /// are given ([`Renderer::set_target_quads`]; a song's scripts'
    /// `ActorFrameTexture`s), registered as a noteskin texture is: the id
    /// quads draw it by. Forgotten with the noteskin textures.
    pub fn add_render_target(&mut self, device: &wgpu::Device, width: u32, height: u32) -> u32 {
        self.textured.add_target(device, width, height, self.srgb)
    }

    /// A texture of `width × height` a song's scripts' movie is drawn into
    /// (`crate::script_movies::ScriptMovies`), registered as a noteskin
    /// texture is: the id quads draw it by, and the texture. Forgotten
    /// with the noteskin textures.
    pub fn add_movie_target(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
    ) -> (u32, wgpu::Texture) {
        self.textured
            .add_movie_target(device, width, height, self.srgb)
    }

    /// The quads render target `id` is drawn with in the next frame, in
    /// its pixels (colors as for skins' quads), before the frame's own
    /// passes: with `alpha` its alpha kept (else opaque, black where
    /// nothing is drawn), with `preserve` drawn over what it held.
    pub fn set_target_quads(
        &mut self,
        id: u32,
        quads: &[crate::textured::TexQuad],
        alpha: bool,
        preserve: bool,
    ) {
        self.textured.set_target_quads(id, quads, alpha, preserve);
    }

    /// Registers the built-in art standing in for one of StepMania's own
    /// skins' images (`ddi_noteskin::build::TextureKey::BuiltIn`).
    pub fn add_builtin_art(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        name: &str,
    ) -> u32 {
        let art = crate::art::builtin(name);
        let size = [art.width, art.height];
        self.add_noteskin_image(device, queue, size, false, |texture| {
            crate::gpu::write_rgba(queue, texture, size, &art.rgba);
        })
    }

    /// Puts `play` on (`None`: the built-in arrows): the last skin's
    /// textures gone, its colors as this renderer blends them and its
    /// textures put on by `upload`, which tells `play` their ids. The
    /// last skin's shared copy is held until `upload` has looked for this
    /// one's ([`Renderer::adopt_noteskin`]), which may be the same (a
    /// variant of the skin drawn from the same images). `others`: whether
    /// other quads are drawn as skins' are (a work's layers', a song's
    /// scripts', the field's underlay), which the caller alone knows: with
    /// none and no skin, the scene draws to the target again
    /// ([`Renderer::set_skins_drawn`]).
    pub fn install_noteskin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        play: Option<crate::noteskin::NoteskinPlay>,
        others: bool,
        upload: impl FnOnce(&mut Renderer, &mut crate::noteskin::NoteskinPlay),
    ) -> Option<crate::noteskin::NoteskinPlay> {
        self.leaving_skin = self.held_skin.take();
        self.clear_noteskin_textures();
        self.set_skins_drawn(device, queue, play.is_some() || others);
        let play = play.map(|mut p| {
            p.set_srgb(self.skin_colors_linear());
            upload(self, &mut p);
            p
        });
        self.leaving_skin = None;
        play
    }

    /// What a skin whose content is `content`
    /// (`crate::noteskin::NoteskinPlay::content_key`) is shared as from
    /// this renderer (`crate::skin_store`).
    pub fn share_key(&self, content: u64) -> crate::skin_store::ShareKey {
        let (plain_textures, plain_view) = self.textured.texture_class();
        crate::skin_store::ShareKey {
            content,
            srgb: self.srgb,
            plain_textures,
            plain_view,
        }
    }

    /// Puts on `play` the textures another renderer on `device` uploaded
    /// for the same skin (`key`), instead of uploading them again: whether
    /// there were any (never with no `key`, its images not all known).
    /// Called inside [`Renderer::install_noteskin`]'s `upload`, before
    /// anything is uploaded: the last skin's copy goes here.
    pub fn adopt_noteskin(
        &mut self,
        device: &wgpu::Device,
        key: Option<&crate::skin_store::ShareKey>,
        play: &mut crate::noteskin::NoteskinPlay,
    ) -> bool {
        let shared = key.and_then(|key| crate::skin_store::find(device, key));
        self.leaving_skin = None;
        let Some(shared) = shared else {
            return false;
        };
        let ids = self.textured.adopt(device, &shared);
        for (i, slot) in shared.by_index.iter().enumerate() {
            if let Some(&id) = slot.and_then(|s| ids.get(s)) {
                play.set_texture(i, id);
            }
        }
        self.held_skin = Some(shared);
        true
    }

    /// The skin just uploaded here (`key`, its textures' ids by the play's
    /// index) is shared with the device's other renderers once a frame
    /// has packed it ([`Renderer::pack_noteskin`]); with no key (its images not all known) only counted among what the device
    /// holds.
    pub fn share_noteskin(
        &mut self,
        key: Option<crate::skin_store::ShareKey>,
        ids: Vec<Option<u32>>,
    ) {
        self.to_share = Some((key, ids));
    }

    /// Shares the skin uploaded here, now packed, where it waits to be.
    fn share_packed(&mut self, device: &wgpu::Device) {
        let Some((key, by_id)) = self.to_share.take() else {
            return;
        };
        let mut ids: Vec<u32> = Vec::new();
        let by_index: Vec<Option<usize>> = by_id
            .iter()
            .map(|id| {
                id.map(|id| match ids.iter().position(|&i| i == id) {
                    Some(at) => at,
                    None => {
                        ids.push(id);
                        ids.len() - 1
                    }
                })
            })
            .collect();
        let Some((pages, textures)) = self.textured.export(&ids) else {
            return;
        };
        let bytes = crate::skin_store::SharedSkin::measure(&pages, &textures);
        let shared = std::rc::Rc::new(crate::skin_store::SharedSkin {
            pages,
            textures,
            by_index,
            bytes,
        });
        crate::skin_store::share(device, key, &shared);
        self.held_skin = Some(shared);
    }

    /// Forgets the noteskin textures (another skin, or none), and the
    /// stage layers' textures registered with them.
    fn clear_noteskin_textures(&mut self) {
        self.textured.clear_textures();
        self.held_skin = None;
        self.to_share = None;
        self.stage_back.clear();
        self.stage_mask.clear();
        self.field_underlay.clear();
        self.underlay_image = None;
        self.underlay_back.clear();
    }

    /// The back and mask layers' quads of the next frames (a Dancing☆Onigiri
    /// work's, [`crate::stage::quads`]); their textures are registered as
    /// noteskin textures are.
    pub fn set_stage_quads(
        &mut self,
        back: Vec<crate::textured::TexQuad>,
        mask: Vec<crate::textured::TexQuad>,
    ) {
        self.stage_back = back;
        self.stage_mask = mask;
    }

    /// A straight-alpha encoded image above the backdrop and behind the field
    /// filter/notes/HUD. GPU-copy into the renderer's correct sampling format.
    /// One texture slot is reused across updates and resizes.
    pub fn set_field_underlay(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        image: Option<(&wgpu::Texture, [f32; 4], f32)>,
    ) {
        let Some((source, rect, opacity)) = image else {
            self.field_underlay.clear();
            return;
        };
        let size = [source.width(), source.height()];
        if self
            .underlay_image
            .as_ref()
            .is_none_or(|(_, t)| [t.width(), t.height()] != size)
        {
            let texture = self.create_noteskin_texture(device, size[0], size[1], false);
            let id = if let Some((id, _)) = self.underlay_image.as_ref() {
                self.textured.replace_texture(device, *id, &texture);
                *id
            } else {
                self.add_noteskin_texture(device, &texture)
            };
            self.underlay_image = Some((id, texture));
        }
        let (_, texture) = self.underlay_image.as_ref().unwrap();
        encoder.copy_texture_to_texture(
            source.as_image_copy(),
            texture.as_image_copy(),
            source.size(),
        );
        self.place_field_underlay(rect, opacity);
    }

    /// Places the image [`Renderer::set_field_underlay`] copied last again,
    /// without copying it (its source has not changed); false when there is
    /// none to place.
    pub fn place_field_underlay(&mut self, rect: [f32; 4], opacity: f32) -> bool {
        let Some((id, _)) = self.underlay_image.as_ref() else {
            return false;
        };
        let [x, y, w, h] = rect;
        let quad = |top: f32, bottom: f32, v: [f32; 2]| {
            crate::textured::TexQuad::new(
                crate::textured::Shape::Quad {
                    transform: [w, 0., 0., bottom - top, x + w / 2., (top + bottom) / 2.],
                    uv: [0., v[0], 1., v[1]],
                },
                [1., 1., 1., opacity],
                *id,
            )
        };
        self.field_underlay.clear();
        let fade = self.underlay_fade.clamp(0.0, h);
        if fade > 0.0 && h > 0.0 {
            // Its top fading in: the image's edge never shows as a line.
            let split = fade / h;
            let mut top = quad(y, y + fade, [0., split]);
            let clear = [1., 1., 1., 0.];
            let full = [1., 1., 1., opacity];
            top.gradient = Some([clear, clear, full, full]);
            self.field_underlay.push(top);
            self.field_underlay.push(quad(y + fade, y + h, [split, 1.]));
        } else {
            self.field_underlay.push(quad(y, y + h, [0., 1.]));
        }
        true
    }

    /// The field's underlay fades in over `pixels` (target pixels) from
    /// its top, from the next placing on (0: a hard edge, as by default),
    /// for an image cut at its frame's top. Nothing asks for one now: the
    /// dancing hand behind the field in a stage is shown whole
    /// (`ddi_shell::dance::behind_field_distance`).
    pub fn set_field_underlay_fade(&mut self, pixels: f32) {
        self.underlay_fade = pixels.max(0.0);
    }

    /// HUD runs shaped since the start (a counter for the debug state).
    pub fn text_shaped(&self) -> u64 {
        self.text.shaped()
    }

    /// The target format is sRGB.
    pub fn srgb(&self) -> bool {
        self.srgb
    }

    /// Skins' quads blend as StepMania blends (in the target's plain view,
    /// or offscreen in a plain texture, so their colors are given encoded,
    /// as on a plain target).
    pub fn skins_blend_encoded(&self) -> bool {
        self.textured.gamma()
    }

    /// Whether skins' colors are made in linear light
    /// ([`crate::noteskin::NoteskinPlay::set_srgb`]): on an sRGB target,
    /// unless skins blend as StepMania's do, in encoded values.
    pub fn skin_colors_linear(&self) -> bool {
        self.srgb() && !self.skins_blend_encoded()
    }

    /// What the last frame's skin quads drew.
    pub fn quad_stats(&self) -> crate::textured::QuadStats {
        self.textured.stats()
    }

    /// Frames are drawn offscreen (WebGL2 with a skin drawn).
    pub fn offscreen(&self) -> bool {
        self.offscreen.is_some()
    }

    /// The skin's background color as the target expects it.
    pub fn clear_color(&self) -> wgpu::Color {
        let c = self.skin.background;
        let [r, g, b, a] = to_target([c.r as f32, c.g as f32, c.b as f32, c.a as f32], self.srgb);
        wgpu::Color {
            r: f64::from(r),
            g: f64::from(g),
            b: f64::from(b),
            a: f64::from(a),
        }
    }

    /// The touch screens' quit button over the plays drawn from now on
    /// ([`scene::quit_button`]: its middle and radius in pixels), or none.
    pub fn set_quit_button(&mut self, button: Option<[f32; 3]>) {
        self.quit_button = button;
    }

    /// The local player's attack power over the plays drawn from now on
    /// (a battle with attacks), or none.
    pub fn set_battle_bar(&mut self, bar: Option<crate::hud::BattleBar>) {
        self.hud.set_battle(bar);
    }

    /// The opponents' fields the play's frames draw beside its own, from
    /// the next frame (none: the play's alone).
    pub fn set_miniatures(&mut self, miniatures: Vec<scene::Miniature>) {
        self.miniatures = miniatures;
    }

    /// The opponents' fields set to draw, given back to be set again
    /// with their room reused.
    pub fn take_miniatures(&mut self) -> Vec<scene::Miniature> {
        std::mem::take(&mut self.miniatures)
    }

    /// What the next frames draw under the miniatures, their bands too,
    /// and over the background and the play's own field: the lines of
    /// who attacks whom (`ddi_shell::attack_links`), in the target's
    /// pixels, their colors as the scene's. The caller clears and fills
    /// it.
    pub fn under_miniatures(&mut self) -> &mut Vec<crate::sprite::Instance> {
        &mut self.under_miniatures
    }

    /// Whether skins' quads are put in an order drawing the same pixels
    /// in fewer batches (`crate::batching`; on by default, off for the
    /// tests that compare the two).
    pub fn set_batching(&mut self, on: bool) {
        self.batching = on;
    }

    /// Whether a skin's atlas pages are only as tall as their images
    /// need (on by default; off, square, for the tests that compare the
    /// two).
    pub fn set_page_trim(&mut self, on: bool) {
        self.textured.set_page_trim(on);
    }

    /// What the last frame's scene took ([`FrameStats`]).
    pub fn frame_stats(&self) -> FrameStats {
        self.frame_stats
    }

    /// Where the last frame's HUD put its parts ([`crate::hud::HudSpots`]).
    pub fn hud_spots(&self) -> crate::hud::HudSpots {
        self.hud_spots
    }

    /// Start a new play without life trails or a combo pulse from its predecessor.
    pub fn reset_hud(&mut self) {
        self.hud.reset();
        self.score_count = None;
    }

    /// The HUD's gauge stepped to `frame` (at its song second) without
    /// drawing it: a still played in over the frames before its own
    /// (a Settings scene's, round PX-I), so that its trails are a play's.
    pub fn follow_hud(&mut self, frame: &ddi_engine::frame::Frame, reduced: bool) {
        self.hud.follow(frame, frame.song_time, reduced);
    }

    /// Encode a full frame into `view` (`width × height` pixels); skins'
    /// quads into `plain_view`, the same texture's plain view, when the
    /// renderer was made for it, or, without one, the frame offscreen and
    /// copied to `view`.
    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        plain_view: Option<&wgpu::TextureView>,
        width: u32,
        height: u32,
        frame: &Frame,
        layout: &Layout,
        names: &JudgeNames,
        opts: RenderOptions,
        mut layer: Option<&mut dyn NoteLayer>,
    ) {
        // DDI's words in the player's language (round 4): worked out again
        // only when the names, the language or the option change.
        let shown = shown_names(&mut self.shown_names, names);
        let names: &JudgeNames = &shown;
        let geo = match opts.preview {
            Some(p) => p.geometry,
            None => opts.field(width as f32, height as f32, scene::field_span(layout)),
        };
        let layers = !self.stage_back.is_empty() || !self.field_underlay.is_empty();
        // A layer over the backdrop (the room host's chat) is behind the
        // field too: the filter darkens it in the lanes.
        let behind = layers
            || self.background.has_overlay()
            || (opts.background > 0.0 && self.background.shows(&opts.backdrop));
        let path = filter_path(
            opts.field_filter,
            !layout.lanes.is_empty() && !opts.no_field,
            behind,
            !layers && opts.backdrop.first.iter().any(Option::is_some),
        );
        let band = (path == FilterPath::Shaders).then(|| {
            let [mid, w] = scene::filter_band(&geo, scene::field_span(layout));
            (
                [mid - w / 2.0, mid + w / 2.0],
                1.0 - opts.field_filter.clamp(0.0, 1.0),
            )
        });
        let mut scene_opts = opts;
        if path != FilterPath::Quad {
            scene_opts.field_filter = 0.0;
        }
        // Render targets first: the frame samples them as drawn now.
        self.textured.draw_targets(device, queue, encoder);
        let mut scene = std::mem::take(&mut self.scene);
        self.underlay_back.clear();
        let back = if !self.field_underlay.is_empty() {
            self.underlay_back.extend_from_slice(&self.stage_back);
            self.underlay_back.extend_from_slice(&self.field_underlay);
            &self.underlay_back
        } else {
            &self.stage_back
        };
        // The layer over the backdrop (the room host's chat) goes over a
        // work's back layers (round TW4) and over the dancing hand (the
        // field's underlay, in a solo play and behind the field in a
        // stage: the maintainer's word, 2026-11-21), under the filter and
        // the field; without either, with the backdrop as before. The
        // filter's band is then a quad after it (`filter_path`: layers
        // put it there), so it dims the chat in the lanes as before.
        let overlay_at =
            (self.background.has_overlay() && !back.is_empty()).then_some(back.len());
        // The score shown: counting toward the play's (none in a preview).
        let shown_score = if opts.preview.is_none() || opts.preview_hud {
            crate::score_count::ScoreCount::shown(
                &mut self.score_count,
                frame,
                opts.ddi_percent,
                opts.score_count,
                opts.reduced_motion,
                opts.hud_time.unwrap_or(frame.song_time),
            )
        } else {
            self.score_count = None;
            None
        };
        scene::build_into(
            &mut scene,
            frame,
            layout,
            names,
            &geo,
            scene_opts,
            self.srgb,
            layer.as_deref_mut(),
            (back, &self.stage_mask),
            overlay_at,
            shown_score,
        );
        if opts.preview.is_none() {
            // Their bands as the play's field's: its filter's darkness,
            // where the play's is drawn (or would be: a watched stage's
            // grid has no field of the play's own).
            let band = (opts.field_filter > 0.0 && !layout.lanes.is_empty() && behind)
                .then(|| scene::filter_alpha(opts.field_filter, self.srgb));
            scene::add_miniatures(
                &mut scene,
                (&self.miniatures, &self.under_miniatures),
                layout,
                names.palette,
                &opts,
                band,
                layer.as_deref_mut(),
            );
        }
        if opts.preview.is_none()
            && let Some(b) = self.quit_button
        {
            scene::add_quit_button(&mut scene, b);
        }
        for i in &mut scene.instances {
            i.color = to_target(i.color, self.srgb);
            if crate::sprite::params_are_color(i.shape) {
                let [r, g, b, phase] = i.params;
                let [r, g, b, _] = to_target([r, g, b, 1.0], self.srgb);
                i.params = [r, g, b, phase];
            }
        }
        // Text colors go as written: glyphon turns them into linear light
        // where the target holds it (`text::color_mode`).
        // The plain backdrop (`background::PLAIN`) is the field's color.
        let c = self.skin.background;
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        self.background
            .set_plain_color([byte(c.r), byte(c.g), byte(c.b), 255]);
        let background = self.background.prepare(
            device,
            queue,
            width as f32,
            height as f32,
            opts.background,
            opts.backdrop,
            opts.frame_aspect,
            band,
            opts.background_reveal.unwrap_or_default(),
        );
        self.background.draw_extension(encoder, &background);
        self.sprites
            .set_viewport(queue, width as f32, height as f32, frame.song_time as f32);
        self.sprites.upload(device, queue, &scene.instances);
        // The skin's own materials registered (once each), its quads
        // naming them by their ids.
        if let Some(l) = layer.as_ref() {
            self.textured
                .name_skin_materials(device, l.skin_materials(), &mut scene.quads);
            // Its parts packed into atlas pages (once each).
            self.pack_noteskin(device, encoder, *l);
        }
        // Each run of quads in as few batches as draw the same pixels.
        if self.batching {
            for segment in &scene.order {
                if let Segment::Quads(r) = segment
                    && let Some(run) = scene.quads.get_mut(r.start as usize..r.end as usize)
                {
                    // The miniatures' run: their parts interleaved first.
                    let parts = &scene.parts;
                    if parts.first().is_some_and(|p| p.start == r.start)
                        && parts.last().is_some_and(|p| p.end == r.end)
                    {
                        // (Interleaved, they are in about as few
                        // batches as one miniature's; the general order's
                        // look-back over a run this long costs more than
                        // it merges.)
                        if self
                            .textured
                            .interleave_run(run, parts, r.start, width, height)
                        {
                            continue;
                        }
                    }
                    self.textured.order_run(run, width, height);
                }
            }
        }
        let linear = self.skin_colors_linear();
        self.textured.set_materials(crate::material::MaterialFrame {
            params: layer.as_ref().map_or(&[], |l| l.materials()),
            beat: frame.beat as f32,
            seconds: frame.song_time as f32,
            linear,
        });
        self.textured
            .prepare(device, queue, width as f32, height as f32, &scene.quads);
        self.hud
            .prepare(queue, frame, layout, &geo, opts, self.quit_button);
        self.hud.prepare_minis(
            device,
            queue,
            &self.miniatures,
            [width as f32, height as f32],
            scene::field_span(layout),
            &opts,
        );
        self.hud_spots = crate::hud::spots(frame.combo, layout, &geo);
        let _ = self.text.prepare(device, queue, width, height, &scene.text);
        // Skins' quads go to the plain view, in passes of their own between
        // the scene's (`skins_blend_encoded`); offscreen, to a plain texture
        // the scene so far is drawn into encoded, then back into the scene
        // decoded, and the frame is drawn to the target at the end.
        // The skin's colors were made encoded for it (`skins_blend_encoded`).
        debug_assert!(
            scene.quads.is_empty()
                || plain_view.is_some()
                || self.offscreen.is_some()
                || !self.textured.gamma(),
            "skins blend encoded: the plain view is needed"
        );
        let plain_view = plain_view.filter(|_| self.textured.gamma());
        let textured = &self.textured;
        let plans = passes(
            &scene.order,
            plain_view.is_some() || self.offscreen.is_some(),
            &|r| textured.masked() && textured.masked_in(r),
        );
        if plans.iter().any(|p| p.stencil) {
            self.stencil.view(device, [width, height]);
        }
        let stencil = self
            .stencil
            .current()
            .filter(|_| plans.iter().any(|p| p.stencil));
        let mut stencil_cleared = false;
        let mut stats = FrameStats {
            passes: plans.len() as u32 + u32::from(self.offscreen.is_some()),
            sprites: scene.instances.len() as u32,
            quads: scene.quads.len() as u32,
            quad_batches: self.textured.stats().runs,
            ..FrameStats::default()
        };
        let clear = self.clear_color();
        let offscreen = self.offscreen.as_mut().map(|o| {
            o.prepare(device, width, height);
            &*o
        });
        // Offscreen, the conversions cover the run's quads only: the plain
        // texture is read there alone.
        let mut run: Option<Rect> = None;
        for (n, pass_plan) in plans.iter().enumerate() {
            // A pass of the other kind than the one before converts what
            // is drawn so far (offscreen); one of the same kind (a run of
            // a skin's masked quads) goes on.
            let turned = n > 0 && plans[n - 1].plain != pass_plan.plain;
            if offscreen.is_some() && pass_plan.plain && (turned || n == 0) {
                // The run's quads, over its passes (a masked run's too);
                // what draws no color left out.
                let end = plans[n..]
                    .iter()
                    .take_while(|p| p.plain)
                    .last()
                    .map_or(pass_plan.segments.end, |p| p.segments.end);
                run = scene.order[pass_plan.segments.start..end]
                    .iter()
                    .filter_map(|s| match s {
                        Segment::Quads(r) => scene.quads.get(r.start as usize..r.end as usize),
                        Segment::Sprites(_) | Segment::Overlay => None,
                    })
                    .flat_map(|q| q.iter())
                    .filter(|q| q.blend != crate::textured::QuadBlend::NoEffect)
                    .filter_map(|q| quad_rect(q, width, height))
                    .reduce(Rect::union);
            }
            let target = match (pass_plan.plain, offscreen, plain_view) {
                (true, Some(o), _) => o.plain(),
                (true, None, Some(plain)) => plain,
                (false, Some(o), _) => o.scene(),
                _ => view,
            };
            let mut load = match (n, pass_plan.plain, offscreen) {
                (0, _, _) => wgpu::LoadOp::Clear(clear),
                // What the encoding leaves out is never read.
                (_, true, Some(_)) if turned => wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                _ => wgpu::LoadOp::Load,
            };
            let convert = |pass: &mut wgpu::RenderPass<'_>, o: &Offscreen, r: Rect| {
                pass.set_scissor_rect(r.x, r.y, r.width, r.height);
                if pass_plan.plain {
                    o.scene_to_plain(pass);
                } else {
                    o.plain_to_scene(pass);
                }
                pass.set_scissor_rect(0, 0, width.max(1), height.max(1));
            };
            let conversion = offscreen.zip(run).filter(|_| turned);
            if let Some((_, r)) = conversion {
                stats.conversions += 1;
                stats.converted_px += u64::from(r.width) * u64::from(r.height);
            }
            if let Some((o, r)) = conversion
                && pass_plan.stencil
            {
                // The conversion's pipelines have no stencil: a pass of
                // its own before a masked run.
                let mut pass = crate::gpu::color_pass(encoder, "ddi-scene", target, load, None);
                convert(&mut pass, o, r);
                drop(pass);
                load = wgpu::LoadOp::Load;
            }
            let depth = match (&stencil, pass_plan.stencil) {
                (Some(view), true) => Some(crate::stencil::Attachment::pass(
                    view,
                    !std::mem::replace(&mut stencil_cleared, true),
                )),
                _ => None,
            };
            let mut pass = crate::gpu::color_pass(encoder, "ddi-scene", target, load, depth);
            if let Some((o, r)) = conversion
                && !pass_plan.stencil
            {
                convert(&mut pass, o, r);
            }
            if n == 0 {
                self.background.draw(&mut pass, &background);
                if overlay_at.is_none() {
                    self.background.draw_overlay(&mut pass, &background);
                }
            }
            for segment in &scene.order[pass_plan.segments.clone()] {
                match segment {
                    Segment::Sprites(r) => self.sprites.draw_range(&mut pass, r.clone()),
                    Segment::Overlay => self.background.draw_overlay(&mut pass, &background),
                    Segment::Quads(r) => {
                        self.textured
                            .draw(&mut pass, r.clone(), pass_plan.plain, pass_plan.stencil)
                    }
                }
            }
            if pass_plan.last && !opts.no_hud {
                self.hud.draw(&mut pass);
                self.text.draw(&mut pass);
            }
        }
        if let Some(o) = offscreen {
            let black = wgpu::LoadOp::Clear(wgpu::Color::BLACK);
            let mut pass = crate::gpu::color_pass(encoder, "ddi-scene", view, black, None);
            if self.encoded {
                o.scene_to_plain(&mut pass);
            } else {
                o.scene_to_target(&mut pass);
            }
        }
        self.text.trim();
        self.scene = scene;
        self.frame_stats = stats;
    }
}

/// A rectangle of the target, in pixels.
type Rect = crate::atlas::PageRect;

/// The pixels a quad or triangle may touch on a `width × height` target
/// (its corners' box, two pixels wider for filtering); `None` off it.
pub(crate) fn quad_rect(q: &crate::textured::TexQuad, width: u32, height: u32) -> Option<Rect> {
    use crate::textured::Shape;
    let (corners, count) = match q.shape {
        Shape::Quad { transform: m, .. } => (
            [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)]
                .map(|(u, v)| [m[4] + m[0] * u + m[2] * v, m[5] + m[1] * u + m[3] * v]),
            4,
        ),
        Shape::Triangle {
            points: [a, b, c], ..
        } => ([a, b, c, c], 3),
        Shape::Projected { corners, .. } => (corners, 4),
    };
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for c in &corners[..count] {
        if !(c[0].is_finite() && c[1].is_finite()) {
            return None;
        }
        for k in 0..2 {
            lo[k] = lo[k].min(c[k]);
            hi[k] = hi[k].max(c[k]);
        }
    }
    let x0 = (lo[0] - 2.0).floor().clamp(0.0, width as f32) as u32;
    let y0 = (lo[1] - 2.0).floor().clamp(0.0, height as f32) as u32;
    let x1 = (hi[0] + 2.0).ceil().clamp(0.0, width as f32) as u32;
    let y1 = (hi[1] + 2.0).ceil().clamp(0.0, height as f32) as u32;
    (x1 > x0 && y1 > y0).then_some(Rect {
        x: x0,
        y: y0,
        width: x1 - x0,
        height: y1 - y0,
    })
}

/// One render pass of a frame.
#[derive(Clone, Debug, PartialEq)]
struct PassPlan {
    /// Through the plain view (a skin's quads, blending as StepMania's).
    plain: bool,
    /// The scene's segments it draws.
    segments: std::ops::Range<usize>,
    /// The frame's last pass (the text goes on top).
    last: bool,
    /// A run of a skin's quads that use the mask, alone in a pass with
    /// the stencil.
    stencil: bool,
}

/// The passes a frame's `order` is drawn in: one, or with `plain` the
/// skins' quads in passes of their own on the plain view between the
/// scene's; a run of quads using the mask (`masked`) alone in a pass with
/// the stencil. The first pass clears and draws the background; the last
/// draws the text, on the scene's view.
fn passes(
    order: &[Segment],
    plain: bool,
    masked: &dyn Fn(std::ops::Range<u32>) -> bool,
) -> Vec<PassPlan> {
    let mut out = vec![PassPlan {
        plain: false,
        segments: 0..0,
        last: false,
        stencil: false,
    }];
    for (i, segment) in order.iter().enumerate() {
        let wants_plain = plain && matches!(segment, Segment::Quads(_));
        let stencil = matches!(segment, Segment::Quads(r) if masked(r.clone()));
        let current = out.last_mut().expect("one pass at least");
        if current.plain == wants_plain && !current.stencil && !stencil {
            current.segments.end = i + 1;
        } else {
            out.push(PassPlan {
                plain: wants_plain,
                segments: i..i + 1,
                last: false,
                stencil,
            });
        }
    }
    if out.last().is_some_and(|p| p.plain || p.stencil) {
        out.push(PassPlan {
            plain: false,
            segments: order.len()..order.len(),
            last: false,
            stencil: false,
        });
    }
    if let Some(p) = out.last_mut() {
        p.last = true;
    }
    out
}

/// How a frame draws the field filter ([`RenderOptions::field_filter`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FilterPath {
    /// Not at all: no filter, no lanes, or nothing behind the field for
    /// it to darken (a song without a background, backgrounds off, a
    /// picture that never loaded, before a song's first change): the
    /// lanes lie on the same ground as the screen around them.
    None,
    /// In the backdrop's own shaders (encoded values multiplied, as the
    /// 2D pass dims the start prompt's picture): a background with
    /// nothing between it and the field.
    Shaders,
    /// A dark quad over everything under the field, blended in the
    /// target's light: a work's back layers or a song's scripts lie
    /// between, or the second layer draws alone.
    Quad,
}

/// [`FilterPath`] for a filter of `amount` under a field that has lanes
/// (`lanes`), where a background lies `behind` it (the backdrop's
/// pictures, [`Backdrop::shows`](crate::Backdrop::shows), at a brightness
/// above 0, or a work's back layers or a song's scripts) and the
/// backdrop's shaders can draw it (`in_shaders`: its first layer draws,
/// over black, and no back layers lie between). The filter darkens a
/// background behind the lanes: over the plain ground alone it would
/// draw a dark field on a dark screen, so it is left out
/// (plan `overlays`, "Field filter").
fn filter_path(amount: f32, lanes: bool, behind: bool, in_shaders: bool) -> FilterPath {
    if amount <= 0.0 || !lanes || !behind {
        FilterPath::None
    } else if in_shaders {
        FilterPath::Shaders
    } else {
        FilterPath::Quad
    }
}

/// A ruleset's names and how they were last shown: in which language's
/// words (`None`: the ruleset's own).
pub(crate) struct ShownNames {
    source: JudgeNames,
    language: Option<&'static str>,
    shown: std::sync::Arc<JudgeNames>,
}

/// `names` as the play shows them (`JudgeNames::shown` with the words of
/// the language the option chooses, `ddi_l10n::judgments`), kept in
/// `cache` while the names and that language stay: a frame compares,
/// never builds.
pub(crate) fn shown_names(cache: &mut Option<ShownNames>, names: &JudgeNames) -> std::sync::Arc<JudgeNames> {
    let language = ddi_l10n::judgments::language().map(|l| l.tag);
    if let Some(c) = cache
        && c.language == language
        && c.source == *names
    {
        return c.shown.clone();
    }
    let shown = std::sync::Arc::new(
        names
            .shown(ddi_l10n::judgments::ddi_word)
            .unwrap_or_else(|| names.clone()),
    );
    *cache = Some(ShownNames {
        source: names.clone(),
        language,
        shown: shown.clone(),
    });
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(plain: bool, segments: std::ops::Range<usize>, last: bool) -> PassPlan {
        PassPlan {
            plain,
            segments,
            last,
            stencil: false,
        }
    }

    const NONE: &dyn Fn(std::ops::Range<u32>) -> bool = &|_| false;

    #[test]
    fn the_field_filter_darkens_only_a_background() {
        use FilterPath::*;
        // A background on the first layer alone: in its shaders; under
        // back layers, or on the second layer alone: a quad over it.
        assert_eq!(filter_path(0.4, true, true, true), Shaders);
        assert_eq!(filter_path(0.4, true, true, false), Quad);
        // Nothing behind the field (no background, backgrounds off, the
        // plain backdrop alone), no filter or no lanes: none, the lanes
        // on the screen's ground.
        assert_eq!(filter_path(0.4, true, false, true), None);
        assert_eq!(filter_path(1.0, true, false, false), None);
        assert_eq!(filter_path(0.0, true, true, true), None);
        assert_eq!(filter_path(0.4, false, true, true), None);
    }

    #[test]
    fn a_runs_rectangle_covers_its_quads_on_the_target() {
        use crate::textured::{QuadBlend, Shape, TexQuad};
        let quad = |shape| TexQuad {
            shape,
            color: [1.0; 4],
            glow: false,
            texture: 0,
            blend: QuadBlend::Normal,
            wrap: false,
            gradient: None,
            mask: Default::default(),
            material: None,
        };
        // 20 × 10 at (100, 50), turned a quarter: 10 wide, 20 high.
        let turned = quad(Shape::Quad {
            transform: [0.0, 20.0, -10.0, 0.0, 100.0, 50.0],
            uv: [0.0; 4],
        });
        let r = quad_rect(&turned, 640, 480).unwrap();
        assert_eq!(
            r,
            Rect {
                x: 93,
                y: 38,
                width: 14,
                height: 24
            }
        );
        // Clipped to the target; off it, nothing.
        let tri = quad(Shape::Triangle {
            points: [[-50.0, -5.0], [10.0, 0.0], [0.0, 10.0]],
            w: [1.0; 3],
            uv: [[0.0; 2]; 3],
        });
        assert_eq!(
            quad_rect(&tri, 640, 480),
            Some(Rect {
                x: 0,
                y: 0,
                width: 12,
                height: 12
            })
        );
        let off = quad(Shape::Quad {
            transform: [10.0, 0.0, 0.0, 10.0, -100.0, 50.0],
            uv: [0.0; 4],
        });
        assert_eq!(quad_rect(&off, 640, 480), None);
        assert_eq!(
            r.union(Rect {
                x: 0,
                y: 0,
                width: 12,
                height: 12
            }),
            Rect {
                x: 0,
                y: 0,
                width: 107,
                height: 62
            }
        );
    }

    /// The layer over the backdrop drawn between a work's back layers and
    /// the rest (round TW4) is drawn in a scene pass: between the back
    /// layers' plain pass and the hand's, where there is a plain view.
    #[test]
    fn the_overlay_between_back_layers_is_a_scene_pass() {
        use Segment::{Overlay, Quads, Sprites};
        let order = [Quads(0..2), Overlay, Quads(2..3), Sprites(0..4)];
        assert_eq!(passes(&order, false, NONE), [plan(false, 0..4, true)]);
        assert_eq!(
            passes(&order, true, NONE),
            [
                plan(false, 0..0, false),
                plan(true, 0..1, false),
                plan(false, 1..2, false),
                plan(true, 2..3, false),
                plan(false, 3..4, true),
            ]
        );
    }

    /// The chat's layer over the dancing hand (2026-11-21): drawn after
    /// the hand's quads, it joins the scene pass the field's sprites are
    /// drawn in, so a frame with a plain view has as many passes (and
    /// conversions) as with the layer under the hand, in the first pass;
    /// with the chat off there is no segment at all.
    #[test]
    fn the_chat_over_the_hand_adds_no_pass() {
        use Segment::{Overlay, Quads, Sprites};
        let under = [Quads(0..1), Sprites(0..4), Quads(1..3)];
        let over = [Quads(0..1), Overlay, Sprites(0..4), Quads(1..3)];
        for plain in [false, true] {
            assert_eq!(passes(&over, plain, NONE).len(), passes(&under, plain, NONE).len());
        }
        assert_eq!(
            passes(&over, true, NONE),
            [
                plan(false, 0..0, false),
                plan(true, 0..1, false),
                plan(false, 1..3, false),
                plan(true, 3..4, false),
                plan(false, 4..4, true),
            ]
        );
    }

    #[test]
    fn skins_quads_get_passes_of_their_own() {
        use Segment::{Quads, Sprites};
        let order = [
            Sprites(0..2),
            Quads(0..3),
            Quads(3..4),
            Sprites(2..5),
            Quads(4..6),
        ];
        // One pass without a plain view.
        assert_eq!(passes(&order, false, NONE), [plan(false, 0..5, true)]);
        // With one: the quads in plain passes, the text in a last scene pass.
        assert_eq!(
            passes(&order, true, NONE),
            [
                plan(false, 0..1, false),
                plan(true, 1..3, false),
                plan(false, 3..4, false),
                plan(true, 4..5, false),
                plan(false, 5..5, true),
            ]
        );
        // A frame starting with quads still clears first, on the scene's view.
        assert_eq!(
            passes(&[Quads(0..1)], true, NONE),
            [
                plan(false, 0..0, false),
                plan(true, 0..1, false),
                plan(false, 1..1, true),
            ]
        );
        assert_eq!(passes(&[], true, NONE), [plan(false, 0..0, true)]);
        // A run of masked quads alone in a pass with the stencil, on
        // either view; the text after it in a pass of its own.
        let masked: &dyn Fn(std::ops::Range<u32>) -> bool = &|r| r.start == 3;
        let stencil = |plain, segments| PassPlan {
            stencil: true,
            ..plan(plain, segments, false)
        };
        assert_eq!(
            passes(&order, true, masked),
            [
                plan(false, 0..1, false),
                plan(true, 1..2, false),
                stencil(true, 2..3),
                plan(false, 3..4, false),
                plan(true, 4..5, false),
                plan(false, 5..5, true),
            ]
        );
        let last: &dyn Fn(std::ops::Range<u32>) -> bool = &|r| r.start == 4;
        assert_eq!(
            passes(&order, false, last),
            [
                plan(false, 0..4, false),
                stencil(false, 4..5),
                plan(false, 5..5, true),
            ]
        );
    }
}
