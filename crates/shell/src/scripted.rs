//! A song's scripted backgrounds and foregrounds in play
//! (plan `scripted-backgrounds`): the runtime
//! (`ddi_session::scripted`), the images its scripts load (decoded once
//! per song by the shell, as a work's layers' are, [`StageContent`]),
//! their textures registered as a noteskin's are (so again after a skin
//! replaces them), and the quads each frame (`ddi_render::scripted`).

use std::collections::{HashMap, HashSet};

use ddi_actor::text::{RunMetrics, TextMeasure, TextStyle};

use ddi_library::backgrounds::{BgSegment, LAYERS};
use ddi_noteskin::build::TextureKey;
use ddi_render::textured::TexQuad;
use ddi_render::{BackgroundPipeline, Renderer};
use ddi_session::scripted::Scripts;

use crate::stage::{StageContent, StageView};

/// The scripts of a play: what they load, their textures, their stop.
pub struct ScriptView<C> {
    scripts: Option<Scripts>,
    /// StepMania's screen the scripts were told.
    screen: [f32; 2],
    /// Images decoded, by path relative to the song's folder, lower case.
    images: HashMap<String, C>,
    /// The scripts' textures' registered ids, by the ids their sprites
    /// carry; empty since the textures were last cleared.
    textures: Vec<Option<u32>>,
    /// Their render targets' registered ids, by their index; empty since
    /// the textures were last cleared.
    targets: Vec<u32>,
    /// Their texts drawn (white, by the shell), by text: the drawing, its
    /// size in StepMania's pixels and its registered texture.
    texts: HashMap<String, (C, [f32; 2], Option<u32>)>,
    /// Texts asked of the shell, drawn or not yet.
    asked: HashSet<String>,
    /// Their movies' converter and textures, made once a movie is to be
    /// decoded (plan `phase-8-gaps`, step 3).
    movies: Option<ddi_render::script_movies::ScriptMovies>,
    /// The movies the last frame's quads drew (bit `index`).
    movies_drawn: std::cell::Cell<u32>,
}

impl<C> Default for ScriptView<C> {
    fn default() -> Self {
        ScriptView {
            scripts: None,
            screen: [854.0, 480.0],
            images: HashMap::new(),
            textures: Vec::new(),
            targets: Vec::new(),
            texts: HashMap::new(),
            asked: HashSet::new(),
            movies: None,
            movies_drawn: std::cell::Cell::new(0),
        }
    }
}

impl<C: StageContent> ScriptView<C> {
    /// The play's scripts (`None`: none), told StepMania's `screen`, with
    /// the images they load (by path relative to the song's folder).
    pub fn set(&mut self, scripts: Option<Scripts>, screen: [f64; 2], images: Vec<(String, C)>) {
        self.scripts = scripts;
        self.screen = screen.map(|v| v as f32);
        self.images = images
            .into_iter()
            .map(|(p, c)| (p.to_lowercase(), c))
            .collect();
        self.textures.clear();
        self.targets.clear();
        self.texts.clear();
        self.asked.clear();
        // The last song's movies' converter goes (made again for these
        // as one is drawn, on the device then in use).
        self.movies = None;
        self.movies_drawn.set(0);
    }

    /// The device went (lost, or the view let go): the movies' converter
    /// goes with it, made again on the next device as asked for.
    pub fn forget_device(&mut self) {
        self.forget_textures();
        self.movies = None;
    }

    /// The play's danger as the scripts are told it
    /// ([`Scripts::set_danger`]).
    pub fn set_danger(&mut self, on: bool) {
        if let Some(s) = self.scripts.as_mut() {
            s.set_danger(on);
        }
    }

    /// Makes the movies' converter now where the scripts have movies
    /// (behind the start prompt), so a first movie does not stall a frame.
    pub fn warm_movies(&mut self, device: &wgpu::Device) {
        if self.movies.is_none()
            && self
                .scripts
                .as_ref()
                .is_some_and(|s| s.with_movies(|m| !m.is_empty()))
        {
            self.movies = Some(ddi_render::script_movies::ScriptMovies::new(device));
        }
    }

    /// Their movies for a frame: those the last frame's quads drew, each
    /// by its file (relative to the song's folder) at its clock, handed
    /// to the shell's movie deck (`deck`: it opens, feeds and closes
    /// their decoders and puts the frames due on the pipeline it is
    /// given, the movies' converter, made at the first call), which says
    /// the movies it showed, `(file, its id there)`; each is then drawn
    /// into the movie's texture in `renderer` (the play's), made at the
    /// size its file's header gave the scripts.
    pub fn play_movies(
        &mut self,
        renderer: &mut Renderer,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        deck: impl FnOnce(&[ddi_session::movies::Clip], &mut BackgroundPipeline) -> Vec<(String, usize)>,
    ) {
        let drawn = self.movies_drawn.get();
        // No movie drawn yet: nothing to decode, and no decoder open.
        if drawn == 0 && self.movies.is_none() {
            return;
        }
        let movies = self
            .movies
            .get_or_insert_with(|| ddi_render::script_movies::ScriptMovies::new(device));
        // The scripts' movies as they are (no copy a frame).
        let play = |list: &[ddi_noteskin::lua::ScriptMovie]| {
            let clips: Vec<_> = list
                .iter()
                .enumerate()
                .filter(|(i, _)| drawn & 1u32.checked_shl(*i as u32).unwrap_or(0) != 0)
                .map(|(_, m)| ddi_session::movies::Clip {
                    name: m.path.clone(),
                    position: m.clock,
                    looping: m.looping,
                })
                .collect();
            let shown = deck(&clips, movies.renderer_mut());
            for (name, video) in shown {
                let Some(index) = list.iter().position(|m| m.path == name) else {
                    continue;
                };
                movies.target(renderer, device, index, list[index].size);
                movies.draw(device, queue, index, video);
            }
        };
        match self.scripts.as_ref() {
            Some(s) => s.with_movies(play),
            None => play(&[]),
        }
    }

    /// Measures the scripts' text (after [`ScriptView::frame`], before
    /// [`ScriptView::quads`]): the texts the shell has not been asked to
    /// draw yet, to draw white at `ddi_session::scripted::TEXT_SIZE`
    /// ([`ScriptView::add_text`]). Until drawn a text is measured as a
    /// guess and not shown.
    pub fn measure(&mut self) -> Vec<String> {
        let Some(scripts) = self.scripts.as_mut() else {
            return Vec::new();
        };
        let mut m = Measured {
            texts: &self.texts,
            missing: Vec::new(),
        };
        for tree in scripts.trees_mut() {
            tree.measure(&mut m);
        }
        let mut wanted = Vec::new();
        for text in m.missing {
            if self.asked.len() >= ddi_session::scripted::MAX_TEXTS {
                break;
            }
            if self.asked.insert(text.clone()) {
                wanted.push(text);
            }
        }
        wanted
    }

    /// A text the shell drew, `size` in StepMania's pixels: measured anew.
    pub fn add_text(&mut self, text: String, content: C, size: [f32; 2]) {
        self.texts.insert(text, (content, size, None));
        if let Some(scripts) = self.scripts.as_mut() {
            for tree in scripts.trees_mut() {
                tree.forget_metrics();
            }
        }
    }

    /// A new play of the same song ([`Scripts::restart`]).
    pub fn restart(&mut self) {
        if let Some(s) = self.scripts.as_mut() {
            s.restart();
        }
    }

    /// The foregrounds' times for the play ([`Scripts::retime`]).
    pub fn retime(&mut self, foregrounds: &[ddi_library::backgrounds::Foreground]) {
        if let Some(s) = self.scripts.as_mut() {
            s.retime(foregrounds);
        }
    }

    /// Whether the play has scripts (stopped or not).
    pub fn loaded(&self) -> bool {
        self.scripts.is_some()
    }

    /// Whether scripts draw in this play (they have not stopped).
    pub fn running(&self) -> bool {
        self.scripts.as_ref().is_some_and(|s| s.stopped().is_none())
    }

    /// The sounds the scripts played since last asked
    /// ([`Scripts::take_sounds`]).
    pub fn take_sounds(&mut self) -> Vec<String> {
        self.scripts
            .as_mut()
            .map_or(Vec::new(), Scripts::take_sounds)
    }

    /// Fuel the scripts spent in the last frame.
    pub fn frame_fuel(&self) -> u64 {
        self.scripts.as_ref().map_or(0, Scripts::frame_fuel)
    }

    /// Fuel the scripts' Lua spent loading them ([`Scripts::load_fuel`]).
    pub fn load_fuel(&self) -> u64 {
        self.scripts.as_ref().map_or(0, Scripts::load_fuel)
    }

    /// The renderer's skin textures were cleared, and these with them.
    pub fn forget_textures(&mut self) {
        self.textures.clear();
        self.targets.clear();
        if let Some(m) = self.movies.as_mut() {
            m.forget_targets();
        }
        for t in self.texts.values_mut() {
            t.2 = None;
        }
    }

    /// Copies the scripts' images to the GPU, once after each clearing,
    /// and makes the render targets they made since.
    pub fn upload(&mut self, renderer: &mut Renderer, device: &wgpu::Device, queue: &wgpu::Queue) {
        let Some(scripts) = &self.scripts else {
            return;
        };
        let targets = scripts.render_targets();
        for &[w, h] in targets.iter().skip(self.targets.len()) {
            self.targets.push(renderer.add_render_target(device, w, h));
        }
        let mut register = |content: &C| content.upload(renderer, device, queue, false);
        for (content, _, id) in self.texts.values_mut().filter(|t| t.2.is_none()) {
            *id = Some(register(content));
        }
        let keys = scripts.textures().keys();
        if !self.textures.is_empty() || keys.is_empty() {
            return;
        }
        self.textures = keys
            .iter()
            .map(|key| {
                let TextureKey::Skin { path, .. } = key else {
                    return None;
                };
                Some(register(self.images.get(&path.to_lowercase())?))
            })
            .collect();
    }

    /// One frame at song second `t` (beat `beat`): see
    /// [`Scripts::frame`]. Why they stopped, in the frame they did.
    pub fn frame(
        &mut self,
        t: f64,
        beat: f64,
        layers: &[Vec<BgSegment>; LAYERS],
    ) -> Option<ddi_session::scripted::Failure> {
        self.scripts.as_mut()?.frame(t, beat, layers)
    }

    /// One frame of the scripts at song second `t` (beat `beat`) on the
    /// play's `layers`: run ([`ScriptView::frame`]), the texts they show
    /// that were not drawn yet given to the shell (`texts`, through
    /// [`ScriptView::measure`]), their images up, and their quads after
    /// `back`'s and before `front`'s, in the background frame of a
    /// target of `size` (`aspect`: [`ddi_render::background::frame_rect`]'s).
    /// Drawn as skins' quads are (a no-op but on a target that draws
    /// them offscreen); once they stopped, only if `skins` (other quads
    /// are).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(
        &mut self,
        (renderer, device, queue): (&mut Renderer, &wgpu::Device, &wgpu::Queue),
        (t, beat): (f64, f64),
        layers: &[Vec<BgSegment>; LAYERS],
        (size, aspect): ([f32; 2], Option<f32>),
        skins: bool,
        texts: impl FnOnce(&mut Self),
        (back, front): (&mut Vec<TexQuad>, &mut Vec<TexQuad>),
    ) -> ScriptFrame {
        renderer.set_skins_drawn(device, queue, true);
        let stopped = self.frame(t, beat, layers);
        if stopped.is_some() {
            renderer.set_skins_drawn(device, queue, skins);
        }
        texts(self);
        let sounds = self.take_sounds();
        self.upload(renderer, device, queue);
        let [w, h] = size;
        let rect = ddi_render::background::frame_rect(w, h, aspect).unwrap_or([0.0, 0.0, w, h]);
        let srgb = renderer.skin_colors_linear();
        let mut targets = Vec::new();
        let (b, f) = self.quads(t, layers, rect, srgb, &mut targets);
        for target in targets {
            if let Some(&id) = self.targets.get(target.index as usize) {
                renderer.set_target_quads(id, &target.quads, target.alpha, target.preserve);
            }
        }
        let drawn = (b.len(), f.len());
        back.extend(b);
        front.splice(0..0, f);
        ScriptFrame {
            stopped,
            sounds,
            drawn,
        }
    }

    /// The background and foreground quads at song second `t`, in the
    /// background `frame` (`x, y, width, height` in target pixels); what
    /// their render targets are drawn with in `targets`.
    pub fn quads(
        &mut self,
        t: f64,
        layers: &[Vec<BgSegment>; LAYERS],
        frame: [f32; 4],
        srgb: bool,
        targets: &mut Vec<ddi_render::scripted::TargetQuads>,
    ) -> (Vec<TexQuad>, Vec<TexQuad>) {
        let Some(scripts) = self.scripts.as_mut() else {
            return (Vec::new(), Vec::new());
        };
        let draws = scripts.draws(t, layers);
        let texts = |text: &str| {
            let (_, size, id) = self.texts.get(text)?;
            Some(((*id)?, *size))
        };
        let registered: Vec<Option<u32>> = self.targets.iter().map(|&id| Some(id)).collect();
        let movies = self.movies.as_ref().map_or(Vec::new(), |m| m.ids());
        self.movies_drawn.set(0);
        let ids = ddi_render::scripted::Ids {
            textures: &self.textures,
            targets: &registered,
            movies: &movies,
            movies_drawn: Some(&self.movies_drawn),
        };
        ddi_render::scripted::quads(draws, frame, self.screen, ids, &texts, srgb, targets)
    }
}

/// What a work's layers and a song's scripts drew in a frame
/// ([`draw_layers`]).
#[derive(Debug)]
pub struct LayersFrame {
    /// The layers' own back and mask quads, while they are shown.
    pub stage: Option<(usize, usize)>,
    /// What the scripts did, while they run.
    pub scripts: Option<ScriptFrame>,
}

/// A work's back and mask layers and a song's scripts at song second `t`
/// (beat `beat`), their quads given to the renderer: the layers placed on
/// a target of `size` with the field centered at `center_x`, the scripts
/// in its background frame (`aspect`, as [`ScriptView::draw`]), told the
/// play's `danger`; `skins`: others (a noteskin, the dancing hand) draw
/// as skins do. `None` with neither.
#[allow(clippy::too_many_arguments)]
pub fn draw_layers<C: StageContent>(
    stage: &mut StageView<C>,
    scripts: &mut ScriptView<C>,
    (renderer, device, queue): (&mut Renderer, &wgpu::Device, &wgpu::Queue),
    (t, beat): (f64, f64),
    layers: &[Vec<BgSegment>; LAYERS],
    (size, aspect): ([f32; 2], Option<f32>),
    center_x: f32,
    (danger, skins): (bool, bool),
    texts: impl FnOnce(&mut ScriptView<C>),
) -> Option<LayersFrame> {
    let running = scripts.running();
    if !stage.shown() && !running {
        return None;
    }
    let srgb = renderer.skin_colors_linear();
    let (mut back, mut mask) = (Vec::new(), Vec::new());
    let mut drawn_stage = None;
    if stage.shown() {
        // Images decoded late go up as they come.
        stage.upload(renderer, device, queue);
        (back, mask) = stage.quads(t, center_x, size[1], srgb);
        drawn_stage = Some((back.len(), mask.len()));
    }
    let script_frame = running.then(|| {
        scripts.set_danger(danger);
        scripts.draw(
            (renderer, device, queue),
            (t, beat),
            layers,
            (size, aspect),
            skins || stage.shown(),
            texts,
            (&mut back, &mut mask),
        )
    });
    renderer.set_stage_quads(back, mask);
    Some(LayersFrame {
        stage: drawn_stage,
        scripts: script_frame,
    })
}

/// What the scripts did in a frame ([`ScriptView::draw`]).
#[derive(Debug, Default)]
pub struct ScriptFrame {
    /// Why they stopped, in the frame they did.
    pub stopped: Option<ddi_session::scripted::Failure>,
    /// The sounds they played, for the shell to play now.
    pub sounds: Vec<String>,
    /// Their background and foreground quads drawn.
    pub drawn: (usize, usize),
}

/// Measures runs by the shell's drawings of them; a run not drawn yet is
/// guessed ([`ddi_actor::text::FixedMeasure`]) and noted.
struct Measured<'a, C> {
    texts: &'a HashMap<String, (C, [f32; 2], Option<u32>)>,
    missing: Vec<String>,
}

impl<C> TextMeasure for Measured<'_, C> {
    fn measure(&mut self, text: &str, style: &TextStyle) -> RunMetrics {
        let Some((_, [w, h], _)) = self.texts.get(text) else {
            self.missing.push(text.to_string());
            return ddi_actor::text::FixedMeasure.measure(text, style);
        };
        // The drawing's top is the line box's (the shells draw from the
        // top, a line 1.2 sizes apart).
        let baseline = style.line_height() * 0.8;
        RunMetrics {
            advance: *w,
            ink: [0.0, -baseline, *w, h - baseline],
            baseline,
        }
    }
}
