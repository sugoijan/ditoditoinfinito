//! The field as play draws it, in a panel of the menus: Options' preview
//! (plan `ui-core`, step 6.3). Each frame it plays the demo chart
//! ([`ddi_engine::demo`], looping, autoplayed with a few misses and
//! drops) with the options being chosen and draws the frame as play
//! does, HUD and all, into a texture of its own that the 2D pass draws as
//! an image ([`crate::Painter::set_external_image`], under the source
//! [`SOURCE`]): no copy through the CPU, on every backend.
//!
//! What it follows, from [`FieldPreviewOptions`] (built by the shell from
//! the settings, as play builds its own): the layout (the style chosen:
//! a pump or Dancing☆Onigiri layout draws its own lanes); the scroll
//! (speed, Reverse, Boost, Brake, Wave), Turn and Cut and the
//! simplifications, Hidden, Sudden and Stealth, receptor snap (the
//! player's [`PlayOptions`], played by the demo as by a play); the
//! ruleset (how the demo's hits are judged, and named); the note colors,
//! the field filter and the timing error under the judgement; the
//! background's brightness and the frame it is fitted into, over the
//! generated background a song without a picture gets (the demo has no
//! song background; round SK: the dusk sky by default, or the look the
//! player chose, [`PreviewLook`]). The arrows
//! are the shell's to load, the way play loads them, and hand over
//! ([`FieldPreview::set_noteskin`]); without one the built-in arrows
//! draw. A change shows at the next frame; the demo is played again (at
//! the same point of its loop) only when the play options, the layout or
//! the ruleset change.
//!
//! The demo has no speed of its own, so "charts keep their own speed"
//! changes nothing here, as it changes nothing on such a chart in play;
//! the offsets (audio, visual) are not applied: the demo keeps its own
//! time.
//!
//! Frames are drawn as on an sRGB target (linear light), offscreen in a
//! float format, skins' quads blending as StepMania's, and encoded into
//! the plain texture at the end ([`crate::SkinBlending::Encoded`]): the
//! encoded values the 2D pass blends with, as play shows them. Without a
//! float format the device renders and blends (some WebGL2 devices), the
//! frame is drawn straight into the plain texture, blending in encoded
//! values.

use ddi_chart::Layout;
use ddi_engine::demo::{Demo, DemoFrame};
use ddi_engine::player::PlayOptions;
use ddi_engine::rules::colors::Palette;
use ddi_engine::rules::{JudgeNames, RulesetKey, presets};

use crate::background::Backdrop;

mod scene;
pub use scene::{MOCK_MOVIE, MOCK_MOVIE_LOOP, STRIP_STEP, SceneExtras, mock_movie};
use crate::noteskin::{NoteLayer, NoteskinPlay};
use crate::renderer::{Renderer, SkinBlending};
use crate::scene::{ColorScheme, RenderOptions};

/// A receptor-only diagram, with an independent presentation clock.
#[derive(Clone, Debug, PartialEq)]
pub struct ReceptorPreview {
    pub layout: std::rc::Rc<Layout>,
    pub time: f32,
    pub active: Option<usize>,
}

/// The texture source the 2D pass draws the preview under.
pub const SOURCE: &str = "field-preview";

/// The format of the texture the preview is drawn into: encoded values,
/// as the 2D pass's images.
pub const FORMAT: wgpu::TextureFormat = crate::gpu::PICTURE_FORMAT;

/// The demo's tempo: a common one, so the speed reads as it would on a
/// song.
pub const BPM: f64 = 150.0;

/// A gap between frames longer than this (seconds: a hidden page, a
/// panel not shown) is a pause: the demo goes on from where it was.
const PAUSE: f64 = 0.25;

/// A seek further on than the demo's own step (`demo::MAX_STEP`) plays
/// the last of these seconds before it again, a step a 30th of a second,
/// so judgments' effects under way show as they would have (a snapshot of
/// the preview, plan `noteskin-scene`).
const WARM_UP: f64 = 1.0;
const WARM_STEP: f64 = 1.0 / 30.0;

/// What the preview shows: the options of play that change how the field
/// looks.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldPreviewOptions {
    /// Show the demo's hit effects as autoplay (its timing examples stay).
    pub autoplay_flashes: bool,
    /// A built-in layout's id (the style chosen); another draws
    /// `dance-single`.
    pub layout: String,
    /// The player's play options (`Settings::play_options`): the scroll,
    /// Turn and Cut, the appearance, receptor snap. Offsets and the seed
    /// are not used.
    pub play: PlayOptions,
    /// The ruleset the demo is judged by.
    pub rules: RulesetKey,
    pub note_colors: ColorScheme,
    pub field_filter: f32,
    pub place: ddi_engine::FieldPlace,
    /// The timing error under the judgement.
    pub show_deltas: bool,
    /// The background's brightness, 0..=1 (0: off).
    pub background: f32,
    /// The shape the background is fitted into (`None`: the whole panel).
    pub frame_aspect: Option<f32>,
    /// A DDI score shown as its percent (`RenderOptions::ddi_percent`).
    pub ddi_percent: bool,
    /// A still for a chooser's tile (`ddi_shell::stills`): the field over
    /// its background without the HUD (`RenderOptions::no_hud`).
    pub still: bool,
    /// What stands behind the field (round SK): the generated background
    /// the player's song without a picture gets; `None`, the still dusk
    /// sky.
    pub backdrop: Option<PreviewLook>,
}

/// The generated background behind the preview's field, as a play of a
/// song without a picture shows it (`ddi_shell::field_preview_options`
/// from the settings).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewLook {
    pub look: ddi_library::generative::Look,
    pub palette: ddi_library::generative::Palette,
    /// How bright it is drawn into its texture (`ddi_shell::generative::
    /// drawn_light`: the sky at full light, darkened by the backdrop as
    /// a picture; a look drawn from the music by the brightness).
    pub light: f32,
    /// Whether it moves, on the demo's beat (no music to follow): not
    /// under reduced motion, nor for a still sky, nor in a still.
    pub moves: bool,
}

impl Default for FieldPreviewOptions {
    fn default() -> FieldPreviewOptions {
        FieldPreviewOptions {
            autoplay_flashes: false,
            layout: "dance-single".into(),
            play: PlayOptions::default(),
            rules: presets::itg().key(),
            note_colors: ColorScheme::default(),
            field_filter: 0.0,
            place: ddi_engine::FieldPlace::Center,
            show_deltas: false,
            background: 0.6,
            frame_aspect: None,
            ddi_percent: false,
            still: false,
            backdrop: None,
        }
    }
}

impl FieldPreviewOptions {
    /// The layout it draws.
    pub fn layout(&self) -> Layout {
        Layout::builtin(&self.layout).unwrap_or_else(Layout::dance_single)
    }

    /// What the demo is played again for.
    fn demo_key(&self) -> (&str, PlayOptions, &RulesetKey) {
        let mut play = self.play;
        play.clock = Default::default();
        play.seed = 0;
        (&self.layout, play, &self.rules)
    }
}

/// The noteskin a preview's layout is drawn with and what it is readied
/// for: its key (`None`: the built-in arrows), the layout, the direction
/// and the values of its parameters (as a play passes them). The demo has
/// no colors of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct SkinWant {
    pub key: Option<String>,
    pub layout: String,
    pub reverse: bool,
    pub params: ddi_noteskin::params::Values,
    /// The set of colors the play's ruleset shows its tiers in, which
    /// the skin's hit effects may take (`NOTESKIN:GetJudgmentColor`).
    pub palette: Palette,
    /// The play may be given a battle's shocks (a Settings scene of a
    /// Battle stage, round PX-H): the skin loads its `Tap Shock`
    /// (`ddi_noteskin::lua::Env::shocks`).
    pub shocks: bool,
}

impl SkinWant {
    /// Skin `key` for `options`' layout and direction.
    pub fn new(key: Option<String>, options: &FieldPreviewOptions) -> SkinWant {
        SkinWant {
            key,
            layout: options.layout.clone(),
            reverse: options.play.scroll.reverse,
            params: Default::default(),
            palette: options.rules.palette(),
            shocks: false,
        }
    }

    /// The layout the skin is readied for (dance single for one that is
    /// not built in).
    pub fn layout(&self) -> Layout {
        Layout::builtin(&self.layout).unwrap_or_else(Layout::dance_single)
    }

    /// What the skin's Lua is told: the demo's song and chart on
    /// `layout` ([`SkinWant::layout`]), in the direction wanted, with the
    /// parameters' values.
    pub fn env(&self, layout: &Layout) -> ddi_noteskin::lua::Env {
        let env = ddi_engine::demo::song(&self.layout, BPM)
            .and_then(|song| {
                let chart = song.charts.first()?;
                Some(ddi_noteskin::lua::chart_env(
                    &song,
                    chart,
                    layout,
                    self.reverse,
                ))
            })
            .unwrap_or_default();
        ddi_noteskin::lua::Env {
            columns: layout.lane_count() as u32,
            reversed: self.reverse,
            params: self.params.clone(),
            judgment_colors: crate::noteskin::judgment_colors(self.palette),
            shocks: self.shocks,
            ..env
        }
    }
}

/// A generated background as the preview's backdrop: its pass, the
/// texture it was drawn into, that texture's size, its id among the
/// renderer's backgrounds and what it was last drawn with (its look,
/// colors, light and second).
struct SkyBackdrop {
    pipeline: crate::generative::GenerativePipeline,
    texture: wgpu::Texture,
    size: [u32; 2],
    id: usize,
    drawn: Option<Drawn>,
}

/// What a [`SkyBackdrop`] holds: its look, colors, light and second.
type Drawn = (
    ddi_library::generative::Look,
    ddi_library::generative::Palette,
    u32,
    u64,
);

/// The preview's state.
pub struct FieldPreview {
    renderer: Renderer,
    options: FieldPreviewOptions,
    layout: Layout,
    demo: Option<Demo>,
    names: JudgeNames,
    noteskin: Option<NoteskinPlay>,
    target: crate::gpu::PictureTarget,
    /// The dusk sky behind a whole screen's scene, a phrase over a
    /// background and the field (round SK: the generated backgrounds'
    /// sky, as a play without a picture shows it), drawn at the frame's
    /// size when first asked at it ([`FieldPreview::sky`]); registered as
    /// a picture is darkened.
    sky: Option<SkyBackdrop>,
    /// A look drawn from the music behind the field where the player
    /// chose one ([`PreviewLook`]), self-lit as a play draws it.
    look: Option<SkyBackdrop>,
    /// What a whole screen's scene shows in the dusk sky's place where its
    /// shell gives one ([`FieldPreview::set_scene_backdrop`]), and the
    /// backgrounds it registered for it, by name, with the texture it
    /// draws into where it does ([`FieldPreview::scene_background`]).
    scene_backdrop: Option<Backdrop>,
    scene_backgrounds: Vec<(&'static str, usize, Option<wgpu::Texture>)>,
    /// Where a whole screen's scene's receptors' row stays above (round
    /// PX-G: the touch controls the shell draws over it, under Reverse on
    /// an upright screen; [`crate::RenderOptions::receptor_floor`]).
    scene_floor: Option<f32>,
    /// A Settings scene being drawn ([`FieldPreview::draw_scene`]).
    scene: Option<scene::SceneRun>,
    /// Counts the changes of the skin and the options a scene is drawn
    /// under: a strip's cells drawn under another count, or over another
    /// backdrop or floor, are drawn again (code review 3).
    looks: u64,
    /// The demo's time, and the host's at the last frame.
    demo_time: f64,
    last: Option<f64>,
    /// The demo's time at its last step (`None`: started again).
    stepped: Option<f64>,
    /// Frames drawn.
    frames: u64,
    receptors: Option<ReceptorPreview>,
    receptor_time: Option<f32>,
    receptor_active: Option<usize>,
    /// A moving phrase's skin settled since its skin was put on.
    phrase_settled: bool,
}

/// A [`FieldPreview`] being made a part at a time (round FU: Settings'
/// pictures drawn ahead make theirs so, a part a frame, where at once it
/// held a frame of Firefox's 80 to 90 ms).
pub struct FieldPreviewBuild(crate::renderer::RendererBuild);

impl FieldPreviewBuild {
    /// Whether every part is made.
    pub fn done(&self) -> bool {
        self.0.done()
    }

    /// Makes its next part: whether all are made.
    pub fn step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> bool {
        self.0.step(device, queue)
    }

    /// The preview, what is left of it made now.
    pub fn finish(self, device: &wgpu::Device, queue: &wgpu::Queue) -> FieldPreview {
        FieldPreview::with_renderer(self.0.finish(device, queue))
    }
}

impl FieldPreview {
    /// A preview on `device`, drawn through `float` (a float format the
    /// device renders and blends; `None`: straight into the plain
    /// texture), its HUD in `fonts`.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        float: Option<wgpu::TextureFormat>,
        fonts: &[&'static [u8]],
    ) -> FieldPreview {
        FieldPreview::building(float, fonts).finish(device, queue)
    }

    /// What [`FieldPreview::new`] makes, to be made a part at a time
    /// ([`FieldPreviewBuild::step`], round FU).
    pub fn building(float: Option<wgpu::TextureFormat>, fonts: &[&'static [u8]]) -> FieldPreviewBuild {
        let blending = SkinBlending::for_picture(float);
        FieldPreviewBuild(crate::renderer::RendererBuild::new(FORMAT, blending, fonts))
    }

    fn with_renderer(renderer: Renderer) -> FieldPreview {
        let options = FieldPreviewOptions::default();
        let mut preview = FieldPreview {
            renderer,
            layout: options.layout(),
            options,
            demo: None,
            names: presets::itg().names,
            noteskin: None,
            target: crate::gpu::PictureTarget::default(),
            sky: None,
            look: None,
            scene_backdrop: None,
            scene_backgrounds: Vec::new(),
            scene_floor: None,
            scene: None,
            looks: 0,
            demo_time: 0.0,
            last: None,
            stepped: None,
            frames: 0,
            receptors: None,
            receptor_time: None,
            receptor_active: None,
            phrase_settled: false,
        };
        preview.replay();
        preview
    }

    pub fn options(&self) -> &FieldPreviewOptions {
        &self.options
    }

    /// The layout drawn (what a noteskin is loaded for).
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// Shows `options` from the next frame; the demo is played again
    /// (from the same point of its loop) when what it plays changed.
    pub fn set_options(&mut self, options: FieldPreviewOptions) {
        if options == self.options {
            return;
        }
        let replay = options.demo_key() != self.options.demo_key();
        self.options = options;
        self.looks += 1;
        if replay {
            self.layout = self.options.layout();
            self.replay();
        }
    }

    /// The demo again for the options, at the time it had reached.
    fn replay(&mut self) {
        let (layout, play, rules) = self.options.demo_key();
        let layout = if Layout::is_builtin(layout) {
            layout
        } else {
            "dance-single"
        };
        self.demo = Demo::with_options(layout, BPM, play, rules);
        if let Some(d) = &self.demo {
            self.names = d.ruleset().names.clone();
        }
        if let Some(p) = &mut self.noteskin {
            p.restart();
        }
        self.stepped = None;
    }

    /// Switch between Options' demo and the pre-start receptor diagram.
    pub fn set_receptors(&mut self, pose: Option<ReceptorPreview>) {
        if self.receptors.is_some() != pose.is_some() {
            self.replay();
            self.receptor_time = None;
            self.receptor_active = None;
        }
        self.receptors = pose;
    }

    fn draw_receptors(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        pose: &ReceptorPreview,
    ) {
        use crate::scene::{FieldGeometry, Preview};
        use ddi_engine::frame::{ReceptorState, SkinEvent, SkinEventKind};
        let Some(demo) = &mut self.demo else {
            return;
        };
        let mut frame = demo.step(0.0).frame;
        frame.song_time = crate::editor_field::REST + f64::from(pose.time);
        frame.beat = 0.0;
        frame.lanes = pose.layout.lane_count() as u8;
        frame.notes.clear();
        frame.receptors = vec![
            ReceptorState {
                pressed: false,
                mine: None,
                flash: None,
                holding: None
            };
            pose.layout.lane_count()
        ];
        let reverse = self.options.play.scroll.reverse;
        if let Some(skin) = &mut self.noteskin
            && self.receptor_time.is_none_or(|last| pose.time < last)
        {
            crate::editor_field::settle(skin, &frame, reverse);
            self.receptor_active = None;
        }
        if let Some(i) = pose.active.and_then(|i| frame.receptors.get_mut(i)) {
            i.pressed = true;
        }
        let mut events = Vec::new();
        if self.receptor_active != pose.active {
            for (lane, kind) in [
                (self.receptor_active, SkinEventKind::Lift),
                (pose.active, SkinEventKind::Press),
                (pose.active, SkinEventKind::Step(None)),
            ] {
                if let Some(lane) = lane {
                    events.push(SkinEvent {
                        seq: self.frames * 3 + events.len() as u64,
                        lane: lane as u8,
                        kind,
                        song_time: frame.song_time,
                        autoplay: false,
                        danoni_judgments: false,
                        note: None,
                        dim: false,
                    });
                }
            }
        }
        if let Some(skin) = &mut self.noteskin {
            skin.update(&frame, events.iter(), reverse);
        }
        self.receptor_active = pose.active;
        self.receptor_time = Some(pose.time);
        let background = self.renderer.skin.background;
        self.renderer.skin.background = wgpu::Color::TRANSPARENT;
        let opts = RenderOptions {
            reverse,
            background: 0.0,
            preview: Some(Preview {
                geometry: FieldGeometry {
                    arrow: size[0] as f32 / pose.layout.lane_count().max(1) as f32,
                    left: 0.0,
                    receptor_y: size[1] as f32 / 2.0,
                    direction: 1.0,
                    width: size[0] as f32,
                    height: size[1] as f32,
                },
                receptors: true,
            }),
            ..RenderOptions::default()
        };
        self.renderer.render(
            device,
            queue,
            encoder,
            self.target.view().expect("made above"),
            None,
            size[0],
            size[1],
            &frame,
            &pose.layout,
            &self.names,
            opts,
            self.noteskin.as_mut().map(|p| p as &mut dyn NoteLayer),
        );
        self.renderer.skin.background = background;
        self.frames += 1;
    }

    /// Draws `phrase` into the texture, `size` pixels (a chooser's tile,
    /// `ddi_shell::stills`): its notes as the skin on the preview draws
    /// them, each at its own opacity, below the receptors at rest, over a
    /// clear ground, the lanes filling the width its places give; nothing
    /// judged and no HUD. `beats`: where a moving phrase is in its scroll
    /// (a live tile, drawn each frame: the skin's clocks run on with it),
    /// `None` a still (the skin settled each time, as a still is drawn
    /// once).
    pub fn draw_phrase(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        phrase: &ddi_engine::demo::Phrase,
        beats: Option<f64>,
    ) {
        use crate::scene::{FieldGeometry, Preview};
        use ddi_engine::frame::{NoteSprite, ReceptorState, SpriteKind};
        let limit = device.limits().max_texture_dimension_2d;
        let size = size.map(|v| v.clamp(1, limit));
        self.target
            .ensure(device, "ddi-field-preview", size, FORMAT);
        // No scene's chat, stage or hand under it (round ES).
        self.forget_scene(device, encoder);
        let Some(demo) = &mut self.demo else {
            return;
        };
        let lanes = self.layout.lane_count();
        let [w, h] = size.map(|v| v as f32);
        let [arrow, left, receptor_y] = phrase.place([w, h], lanes);
        let bottom = (h - receptor_y) / arrow.max(1.0) + 1.5;
        let at = beats.unwrap_or(0.0);
        let mut frame = demo.step(0.0).frame;
        // The skin at rest, as the editor's field holds it, its clocks on
        // the phrase's beats (150 a minute, the demo's tempo).
        frame.song_time = crate::editor_field::REST + at * 60.0 / BPM;
        frame.beat = at;
        frame.lanes = lanes as u8;
        frame.judgement = None;
        frame.combo = 0;
        frame.receptors = vec![
            ReceptorState {
                pressed: false,
                mine: None,
                flash: None,
                holding: None
            };
            lanes
        ];
        frame.visible_range = frame.visible_range.max(bottom + 2.0);
        frame.notes.clear();
        for (i, n) in phrase.notes.iter().enumerate() {
            let tick = ddi_chart::Tick(n.tick);
            // A long note left out drawn as the skin draws one let go
            // (greyed): its body takes no opacity of its own.
            let faint = n.alpha < 1.0;
            let length = n
                .end
                .map(|e| (e - n.tick) as f32 / ddi_chart::TICKS_PER_BEAT as f32);
            let reach = length.unwrap_or(0.0) * phrase.beat;
            for y in phrase.arrows_at(n.tick, at, -reach - 0.5, bottom) {
                let tail = length.map(|l| y + l * phrase.beat);
                // At the receptors a note is gone, as if hit; a long note
                // held there until its end.
                if tail.map_or(y < 0.0, |t| t <= 0.0) {
                    continue;
                }
                let held = tail.is_some() && y < 0.0;
                let y = y.max(0.0);
                // The player's appearance (Hidden, Sudden: the chooser's
                // Appearance tiles) as a play's frame has it: a long
                // note's body the renderer cuts by itself.
                let (shown, glow) = frame.appearance.visibility(y);
                frame.notes.push(NoteSprite {
                    note_index: i,
                    lane: n.lane,
                    y,
                    kind: match tail {
                        _ if n.mine => SpriteKind::Mine,
                        Some(tail_y) => SpriteKind::HoldHead {
                            tail_y,
                            active: held && !faint,
                            dropped: faint,
                        },
                        None => SpriteKind::Tap,
                    },
                    quantization: tick.quantization(),
                    beat_frac: tick.beat().fract() as f32,
                    color: None,
                    alpha: n.alpha * shown,
                    glow,
                    beat: tick.beat() as f32,
                    hold_life: if faint && tail.is_some() { 0.0 } else { 1.0 },
                });
            }
        }
        if let Some(skin) = &mut self.noteskin {
            // A still settles its skin every time; a moving one once, its
            // clocks running on from there.
            if beats.is_none() || !self.phrase_settled {
                crate::editor_field::settle(skin, &frame, false);
                self.phrase_settled = beats.is_some();
            }
            skin.update(&frame, [].iter(), false);
        }
        // Over the scenes' backdrop where the still's settings give it a
        // brightness, the play's band behind the lanes, as a field-framed
        // scene (round PX-I); else on the tile's own ground.
        let over = self.options.background > 0.0;
        let sky = if over {
            self.sky(device, queue, encoder, size.map(|v| v as f32))
        } else {
            0
        };
        let background = self.renderer.skin.background;
        if !over {
            self.renderer.skin.background = wgpu::Color::TRANSPARENT;
        }
        let opts = RenderOptions {
            note_colors: self.options.note_colors,
            background: self.options.background,
            // (The sky alone: a phrase is no scene of a song.)
            backdrop: if over {
                Backdrop::image(sky)
            } else {
                RenderOptions::default().backdrop
            },
            field_filter: if over { self.options.field_filter } else { 0.0 },
            no_hud: true,
            preview: Some(Preview {
                geometry: FieldGeometry {
                    arrow,
                    left,
                    receptor_y,
                    direction: 1.0,
                    width: w,
                    height: h,
                },
                receptors: true,
            }),
            ..RenderOptions::default()
        };
        self.renderer.render(
            device,
            queue,
            encoder,
            self.target.view().expect("made above"),
            None,
            size[0],
            size[1],
            &frame,
            &self.layout,
            &self.names,
            opts,
            self.noteskin.as_mut().map(|p| p as &mut dyn NoteLayer),
        );
        self.renderer.skin.background = background;
        self.frames += 1;
    }

    /// Makes a little more of what drawing its skin would stop for (its
    /// materials' pipelines, a few a frame, and its atlas), as a play's
    /// renderer does behind the start prompt ([`Renderer::warm`]): whether
    /// it is all made. A still drawn only once it is never stops a frame
    /// for a skin's dozens of programs (round ST2).
    pub fn warm(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) -> bool {
        let layer = self.noteskin.as_ref().map(|p| p as &dyn NoteLayer);
        self.renderer.warm(device, encoder, layer)
    }

    /// Packs the skin put on and shares it with the device's other
    /// renderers before any frame draws it, where it is readied ahead
    /// ([`Renderer::pack_noteskin`]).
    pub fn share_noteskin(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
        if let Some(skin) = &self.noteskin {
            self.renderer.pack_noteskin(device, encoder, skin);
        }
    }

    /// The dusk sky's id among the renderer's backgrounds, drawn for a
    /// picture of `size` pixels: at its background frame's size, made (or
    /// made and drawn again) when first asked at that size, the still
    /// sky ([`ddi_library::generative::Look::Sky`] at its second 0),
    /// darkened as a picture by the options' brightness.
    fn sky(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [f32; 2],
    ) -> usize {
        let sky = PreviewLook {
            look: ddi_library::generative::Look::Sky,
            palette: Default::default(),
            light: 1.0,
            moves: false,
        };
        self.generated(device, queue, encoder, size, sky, 0.0)
    }

    /// What stands behind the field for a picture of `size` pixels at the
    /// demo's second `t`: the options' [`PreviewLook`], else the still
    /// sky.
    fn backdrop(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [f32; 2],
        t: f64,
    ) -> usize {
        match self.options.backdrop {
            Some(look) => {
                let moves = look.moves && !self.options.still;
                let t = if moves { t } else { 0.0 };
                self.generated(device, queue, encoder, size, look, t)
            }
            None => self.sky(device, queue, encoder, size),
        }
    }

    /// Generated background `want`'s id among the renderer's backgrounds,
    /// drawn for a picture of `[w, h]` pixels at second `t` (the demo's
    /// beat, two a second): at its background frame's size, drawn again
    /// only when its size, look, colors, light or second changed; the sky
    /// registered as a picture is darkened, the looks self-lit, each in a
    /// slot of its own.
    fn generated(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        [w, h]: [f32; 2],
        want: PreviewLook,
        t: f64,
    ) -> usize {
        let frame = crate::background::frame_rect(w, h, self.options.frame_aspect)
            .map_or([w, h], |r| [r[2], r[3]]);
        let limit = device.limits().max_texture_dimension_2d;
        let size = frame.map(|v| (v.round() as u32).clamp(1, limit));
        let picture = want.look.as_picture();
        let drawn = (want.look, want.palette, want.light.to_bits(), t.to_bits());
        let slot = if picture {
            &mut self.sky
        } else {
            &mut self.look
        };
        if let Some(b) = slot.as_ref()
            && b.size == size
            && b.drawn == Some(drawn)
        {
            return b.id;
        }
        let renderer = &mut self.renderer;
        let mut b = match slot.take() {
            Some(b) if b.size == size => b,
            Some(mut b) => {
                let texture = renderer.create_generated_texture(device, size[0], size[1]);
                renderer.replace_generated(device, b.id, &texture);
                b.texture = texture;
                b.size = size;
                b
            }
            None => {
                let texture = renderer.create_generated_texture(device, size[0], size[1]);
                let id = if picture {
                    renderer.add_generated_picture(device, &texture)
                } else {
                    renderer.add_generated(device, &texture)
                };
                SkyBackdrop {
                    pipeline: crate::generative::GenerativePipeline::new(device, queue),
                    id,
                    texture,
                    size,
                    drawn: None,
                }
            }
        };
        let signals = ddi_library::generative::Signals::beat_only(t, t * 2.0);
        let view = b.texture.create_view(&Default::default());
        b.pipeline.draw(
            queue,
            encoder,
            &view,
            size,
            &crate::generative::Frame {
                look: want.look,
                palette: want.palette,
                signals: &signals,
                light: want.light,
                picture: false,
                picture_brightness: 1.0,
            },
        );
        renderer.background_texture_changed();
        b.drawn = Some(drawn);
        let id = b.id;
        *slot = Some(b);
        id
    }

    /// What whole screens' scenes show behind them from now on: `None`,
    /// the dusk sky (round PX-C: a song's picture, a movie, the
    /// generated background over a picture, registered by the shell).
    pub fn set_scene_backdrop(&mut self, backdrop: Option<Backdrop>) {
        self.scene_backdrop = backdrop;
    }

    /// What a whole screen's scene put on this preview for its own
    /// picture let go (round ES): the room's chat layer, a Battle stage's
    /// bar, lines and opponents' fields, the dancing hand drawn under the
    /// field and the receptors' row kept above touch controls. The one
    /// place this state is let go (a new piece of a scene's state joins
    /// it): every picture that is no scene starts so
    /// ([`FieldPreview::draw`], [`FieldPreview::draw_phrase`]); a scene's
    /// drawer calls it as the preview is taken for another picture (a
    /// still, a live tile's first frame or new job), and each of the
    /// scene's frames sets what it shows, so nothing a picture drew
    /// before shows in the next one.
    pub fn forget_scene(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder) {
        self.forget_scene_over(device);
        self.renderer.set_field_underlay(device, encoder, None);
    }

    /// [`FieldPreview::forget_scene`] but for what is drawn under the
    /// field, which [`FieldPreview::draw_with_underlay`]'s callback owns.
    fn forget_scene_over(&mut self, device: &wgpu::Device) {
        self.renderer.set_chat_layer(device, None);
        self.renderer.set_battle_bar(None);
        self.renderer.under_miniatures().clear();
        self.renderer.set_miniatures(Vec::new());
        self.scene_floor = None;
    }

    /// Where whole screens' scenes' receptors' row stays above from now
    /// on, in the picture's pixels (round PX-G: the touch controls drawn
    /// over it; `None`, where play places it).
    pub fn set_scene_floor(&mut self, floor: Option<f32>) {
        self.scene_floor = floor;
    }

    /// The background `name` the shell registered on this preview's
    /// renderer for its scenes' backdrops, made by `make` the first time
    /// (its id, and a texture it draws into where it does): its id and
    /// texture.
    pub fn scene_background(
        &mut self,
        name: &'static str,
        make: impl FnOnce(&mut Renderer) -> (usize, Option<wgpu::Texture>),
    ) -> (usize, Option<&wgpu::Texture>) {
        let at = match self.scene_backgrounds.iter().position(|(n, ..)| *n == name) {
            Some(at) => at,
            None => {
                let (id, texture) = make(&mut self.renderer);
                self.scene_backgrounds.push((name, id, texture));
                self.scene_backgrounds.len() - 1
            }
        };
        let (_, id, texture) = &self.scene_backgrounds[at];
        (*id, texture.as_ref())
    }

    /// The renderer, for the shell to put a noteskin's textures on (as
    /// play does) inside [`FieldPreview::set_noteskin`].
    pub fn renderer_mut(&mut self) -> &mut Renderer {
        &mut self.renderer
    }

    /// Draws the arrows with `play` (loaded for [`FieldPreview::layout`]
    /// and the options' direction; `None`: the built-in arrows) from the
    /// next frame. The last skin's textures go; `upload` puts the new
    /// one's on the renderer and tells `play` their ids.
    pub fn set_noteskin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        play: Option<NoteskinPlay>,
        upload: impl FnOnce(&mut Renderer, &mut NoteskinPlay),
    ) {
        self.noteskin = self
            .renderer
            .install_noteskin(device, queue, play, false, upload);
        self.looks += 1;
        self.receptor_time = None;
        self.receptor_active = None;
        self.phrase_settled = false;
        // At the same time, the effects under way played on the new skin.
        self.replay();
    }

    /// The renderer and the noteskin put on it, for the shell to put the
    /// skin's textures on over several frames after
    /// [`FieldPreview::set_noteskin`] (`ddi_shell::stage::StagedSkin`,
    /// round PX-C).
    pub fn noteskin_parts(&mut self) -> Option<(&mut Renderer, &mut NoteskinPlay)> {
        let play = self.noteskin.as_mut()?;
        Some((&mut self.renderer, play))
    }

    /// The noteskin drawn, if any.
    pub fn noteskin(&self) -> Option<&NoteskinPlay> {
        self.noteskin.as_ref()
    }

    /// The texture drawn into, once a frame was.
    pub fn texture(&self) -> Option<&wgpu::Texture> {
        self.target.texture()
    }

    /// Changes each time the texture is made again (a new size): the 2D
    /// pass's image is set again then.
    pub fn generation(&self) -> u64 {
        self.target.generation()
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    /// HUD runs shaped so far.
    pub fn text_shaped(&self) -> u64 {
        self.renderer.text_shaped()
    }

    /// The demo's time, seconds into its play.
    pub fn demo_time(&self) -> f64 {
        self.demo_time
    }

    /// Lets every texture kept at the panel's size go, its own and the
    /// renderer's, while nothing shows it (the shell takes the 2D pass's
    /// image away first: `Painter::set_external_image` with `None`). The
    /// next frame makes them again, under a new
    /// [`FieldPreview::generation`]; the demo goes on from where it was.
    pub fn release_targets(&mut self) {
        self.target.release();
        self.renderer.release_targets();
        self.last = None;
    }

    /// The texture last drawn into, taken (a still of the frame drawn,
    /// for a chooser's tile: `ddi_shell::stills`); the next frame draws
    /// into a new one, under a new [`FieldPreview::generation`].
    pub fn take_texture(&mut self) -> Option<wgpu::Texture> {
        self.target.take()
    }

    /// Whether it holds a texture to draw into.
    pub fn has_targets(&self) -> bool {
        self.target.is_some()
    }

    /// Holds the demo at `seconds` (tests): the next frame shows it there.
    pub fn seek(&mut self, seconds: f64) {
        if seconds < self.demo_time {
            self.replay();
        }
        self.demo_time = seconds.max(0.0);
    }

    /// Records a frame of `size` pixels at host time `now` (seconds) into
    /// `encoder`, drawn into the preview's texture (made again for a new
    /// size: [`FieldPreview::generation`]).
    pub fn draw(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        now: f64,
    ) {
        self.draw_with_underlay(device, queue, encoder, size, now, |r, d, _, e, _, _| {
            r.set_field_underlay(d, e, None);
        });
    }

    /// Shell-owned character rendering before the note field. The callback uses
    /// the preview's paused/seekable clock; receptor diagrams never call it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_with_underlay(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        now: f64,
        underlay: impl FnOnce(
            &mut Renderer,
            &wgpu::Device,
            &wgpu::Queue,
            &mut wgpu::CommandEncoder,
            [u32; 2],
            f64,
        ),
    ) {
        // A wide custom layout's strip can exceed the device's texture limit.
        // Keep its aspect ratio; the UI still crops every lane from the strip.
        let limit = device.limits().max_texture_dimension_2d;
        let scale = (limit as f32 / size[0].max(size[1]).max(1) as f32).min(1.0);
        let size = size.map(|v| ((v as f32 * scale).round() as u32).clamp(1, limit));
        self.target
            .ensure(device, "ddi-field-preview", size, FORMAT);
        // No scene's chat or stage over it (round ES; under the field,
        // what the callback draws).
        self.forget_scene_over(device);
        if let Some(pose) = self.receptors.clone() {
            self.renderer.set_field_underlay(device, encoder, None);
            self.draw_receptors(device, queue, encoder, size, &pose);
            return;
        }
        // The demo's time goes on with the host's, a long gap a pause.
        if let Some(last) = self.last {
            let dt = now - last;
            if (0.0..=PAUSE).contains(&dt) {
                self.demo_time += dt;
            }
        }
        self.last = Some(now);
        let reverse = self.options.play.scroll.reverse;
        let Some(demo) = &mut self.demo else {
            return;
        };
        demo.set_autoplay(self.options.autoplay_flashes);
        let step = step_to(
            demo,
            self.noteskin.as_mut(),
            self.stepped,
            self.demo_time,
            reverse,
        );
        self.stepped = Some(self.demo_time);
        let backdrop = self.backdrop(
            device,
            queue,
            encoder,
            size.map(|v| v as f32),
            self.demo_time,
        );
        let o = &self.options;
        let opts = RenderOptions {
            reverse,
            show_deltas: o.show_deltas,
            place: o.place,
            note_colors: o.note_colors,
            background: o.background,
            backdrop: Backdrop::image(backdrop),
            frame_aspect: o.frame_aspect,
            field_filter: o.field_filter,
            ddi_percent: o.ddi_percent,
            no_hud: o.still,
            ..RenderOptions::default()
        };
        let Some(view) = self.target.view() else {
            return;
        };
        underlay(
            &mut self.renderer,
            device,
            queue,
            encoder,
            size,
            self.demo_time,
        );
        self.renderer.render(
            device,
            queue,
            encoder,
            view,
            None,
            size[0],
            size[1],
            &step.frame,
            &self.layout,
            &self.names,
            opts,
            self.noteskin.as_mut().map(|p| p as &mut dyn NoteLayer),
        );
        self.frames += 1;
    }
}

/// `demo` stepped to `to` from its last step (`from`; `None`: started
/// again), `skin` updated on the way: past a jump, the last [`WARM_UP`]
/// seconds a step at a time (the skin preview page's demo steps so too).
pub fn step_to(
    demo: &mut Demo,
    mut skin: Option<&mut NoteskinPlay>,
    from: Option<f64>,
    to: f64,
    reverse: bool,
) -> DemoFrame {
    let from = from.unwrap_or(0.0);
    let mut step = |t: f64| {
        let step = demo.step(t);
        if let Some(p) = skin.as_deref_mut() {
            p.update(&step.frame, step.events.iter(), reverse);
        }
        step
    };
    if to - from > ddi_engine::demo::MAX_STEP {
        let mut t = from.max(to - WARM_UP);
        while t < to - WARM_STEP / 2.0 {
            step(t);
            t += WARM_STEP;
        }
    }
    step(to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_is_played_again_only_for_what_it_plays() {
        let a = FieldPreviewOptions::default();
        let mut b = a.clone();
        b.field_filter = 0.5;
        b.place = ddi_engine::FieldPlace::NearRight;
        b.note_colors = ColorScheme::default();
        b.play.clock.visual_offset = 0.03;
        b.play.seed = 9;
        assert_eq!(a.demo_key(), b.demo_key());
        b.play.scroll.reverse = true;
        assert_ne!(a.demo_key(), b.demo_key());
        let mut c = a.clone();
        c.layout = "pump-single".into();
        assert_ne!(a.demo_key(), c.demo_key());
        assert_eq!(c.layout().lane_count(), 5);
        c.layout = "nothing".into();
        assert_eq!(c.layout().lane_count(), 4);
    }
}
