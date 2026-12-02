//! A chooser's stills for both shells (`ddi_ui::screens::chooser`,
//! `docs/plans/ui-levels.md`, 4.2 and stage 5): each choice drawn once by
//! a field preview of their own (`ddi_render::field_preview`), as Options'
//! preview would draw the settings that choice gives, frozen at
//! [`STILL_SECONDS`] into the demo, then kept for the session by what
//! was drawn, and handed to the shell to give the painter as the image
//! of the tile's source. One still a frame at most, its skin readied as
//! the preview readies one (a shell's own [`SkinLoad`], through the
//! shared skin cache), the others waiting their turn: the dialog never
//! waits for them, and a chooser that closes gives up what it had not.
//!
//! A preview of its own, beside Options' (covered while a chooser is
//! open), made on the first still, or ahead while Options idles
//! ([`Wanted::warm`]), and kept with its renderer.
//!
//! **Live tiles** (round CH3): a tile a chooser asks to be live (Note
//! colors' every tile, Arrows' focused one) is drawn every frame by a
//! field preview of its own, its phrase scrolling on the chooser's clock
//! ([`Wanted::clock`], one for every tile, so that they move in step),
//! given to the painter as the image of its live source
//! ([`ddi_ui::screens::chooser::live_source`]) once, its texture drawn
//! into from then on. A tile that stops being live gives its preview back
//! to a spare kept for the next ([`SPARE`] at most), and its live source
//! is taken out of what is drawn, so its still shows again.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::rc::Rc;

use ddi_chart::Layout;
use ddi_library::generative::{Look, Palette, Series, Signals};
use ddi_noteskin::lua::Env;
use ddi_render::generative::GenerativePipeline;
use ddi_render::field_preview::{FieldPreview, FieldPreviewOptions, SkinWant};
use ddi_engine::demo::scene::Scene;
use ddi_render::{DrawList, Painter, RunRasterizer};
use ddi_ui::screens::chooser::{Stills as Wanted, StillsInbox};

use crate::field_preview::{SkinLoad, SkinSlot};

/// The demo's second every still shows (the one Options' preview holds
/// under reduced motion on the web): notes of each kind in view, a hold
/// under way.
pub const STILL_SECONDS: f64 = 2.5;

/// The most stills kept: the oldest go past it.
pub const KEPT: usize = 64;

/// The most live tiles drawn at once (Note colors' three; a chooser asking
/// more has the rest as stills).
pub const LIVE_MOST: usize = 4;

/// The spare previews kept for the next live tiles.
pub const SPARE: usize = 2;

/// A still to draw.
#[derive(Clone, Debug)]
struct Job {
    source: String,
    /// What it is drawn from, for the cache.
    key: String,
    options: FieldPreviewOptions,
    want: SkinWant,
    size: [u32; 2],
    phrase: Option<ddi_engine::demo::Phrase>,
    /// A generated background's look and palette rather than the field
    /// (`Still::generated`): drawn by the generative pass, no skin.
    generated: Option<(Look, Palette)>,
    /// A scene played and drawn (`Still::scene`, round PX-A).
    scene: Option<Scene>,
}

/// The stills asked for and those drawn, by what they show (`T`: a
/// texture; anything for the tests).
pub struct Queue<T> {
    kept: HashMap<String, T>,
    /// Their keys, oldest first.
    order: VecDeque<String>,
    jobs: VecDeque<Job>,
    drawn: Option<Rc<RefCell<HashSet<String>>>>,
}

impl<T> Default for Queue<T> {
    fn default() -> Queue<T> {
        Queue {
            kept: HashMap::new(),
            order: VecDeque::new(),
            jobs: VecDeque::new(),
            drawn: None,
        }
    }
}

impl<T: Clone> Queue<T> {
    /// A chooser's stills (none: given up): those drawn before come back
    /// at once, the rest wait in the order asked.
    pub fn want(&mut self, wanted: &Wanted) -> Vec<(String, T)> {
        self.jobs.clear();
        self.drawn = (!wanted.stills.is_empty()).then(|| wanted.drawn.clone());
        let mut ready = Vec::new();
        for still in &wanted.stills {
            let job = job_of(still);
            match self.kept.get(&job.key) {
                Some(t) => ready.push((still.source.clone(), t.clone())),
                None => self.jobs.push_back(job),
            }
        }
        self.tell(&ready);
        ready
    }

    /// Whether stills wait to be drawn.
    pub fn pending(&self) -> bool {
        !self.jobs.is_empty()
    }

    fn next(&self) -> Option<&Job> {
        self.jobs.front()
    }

    /// The next still is drawn, `t`: it and every one waiting that shows
    /// the same, for the shell to give the painter.
    fn done(&mut self, t: T) -> Vec<(String, T)> {
        let Some(job) = self.jobs.pop_front() else {
            return Vec::new();
        };
        let mut ready = vec![(job.source.clone(), t.clone())];
        self.jobs.retain(|j| {
            let same = j.key == job.key;
            if same {
                ready.push((j.source.clone(), t.clone()));
            }
            !same
        });
        self.kept.insert(job.key.clone(), t);
        self.order.push_back(job.key);
        while self.order.len() > KEPT {
            if let Some(old) = self.order.pop_front() {
                self.kept.remove(&old);
            }
        }
        self.tell(&ready);
        ready
    }

    /// Forgets the still drawn as `key` shows: asked for again, it is
    /// drawn again (a stand-in's, round LT).
    fn forget(&mut self, key: &str) {
        self.kept.remove(key);
        self.order.retain(|k| k != key);
    }

    fn tell(&self, ready: &[(String, T)]) {
        if let Some(d) = &self.drawn {
            d.borrow_mut().extend(ready.iter().map(|(s, _)| s.clone()));
        }
    }
}

/// What a still is drawn from: its options, its skin and the key the
/// cache knows it by.
fn job_of(still: &ddi_ui::screens::chooser::Still) -> Job {
    let mut options = FieldPreviewOptions {
        still: true,
        ..crate::field_preview_options(&still.settings)
    };
    // A scene on a layout of its own (an Onigiri lane): its rules and its
    // skin readied for that layout.
    if let Some(layout) = still.scene.as_ref().and_then(|s| s.layout.as_ref()) {
        let mut settings = still.settings.clone();
        settings.style = layout.clone();
        options = FieldPreviewOptions {
            still: true,
            ..crate::field_preview_options(&settings)
        };
    }
    let want = crate::field_preview_skin(&still.settings, &options);
    let generated = still.generated.then(|| {
        (
            still
                .settings
                .generated_background
                .look()
                .unwrap_or(Look::Field),
            still.settings.generated_palette,
        )
    });
    let key = match generated {
        Some(g) => format!("generated|{g:?}|{:?}", still.size),
        None => format!(
            "{options:?}|{want:?}|{:?}|{:?}|{:?}",
            still.size, still.phrase, still.scene
        ),
    };
    Job {
        source: still.source.clone(),
        key,
        options,
        want,
        size: still.size,
        phrase: still.phrase.clone(),
        generated,
        scene: still.scene.clone(),
    }
}

/// A bundled song's music, analyzed for the Generated background's
/// choosers (round CH5): an excerpt of its preview, made once a session by
/// each shell off the frame ([`MusicExcerpt`]; desktop on a thread, the web
/// in slices), the moment its tiles' stills show, and the beat.
#[derive(Clone, Debug)]
pub struct ChooserMusic {
    /// Shared, so that a shell may make it on a thread.
    pub series: std::sync::Arc<Series>,
    /// The excerpt's song seconds, and the moment the stills show (its
    /// loudest, in its middle half).
    pub from: f64,
    pub to: f64,
    pub moment: f64,
    /// Beats a minute, for the looks' beat (the song's display tempo).
    pub bpm: f64,
}

impl ChooserMusic {
    /// The looks' signals at song second `t`.
    pub fn signals(&self, t: f64) -> Signals {
        self.series.at(t, t * self.bpm / 60.0)
    }

    /// The song second `since` seconds after the moment, round the
    /// excerpt (a live tile runs on from its still).
    pub fn looped(&self, since: f64) -> f64 {
        let length = (self.to - self.from).max(1.0);
        self.from + (self.moment - self.from + since.max(0.0)).rem_euclid(length)
    }
}

/// The analysis of an excerpt being made ([`ChooserMusic`]): fed the
/// excerpt's samples, stepped in slices, then finished.
pub struct MusicExcerpt {
    analyzer: ddi_library::music::Analyzer,
    bpm: f64,
}

/// How long an excerpt is analyzed (seconds).
pub const EXCERPT_SECONDS: f64 = 12.0;

/// Where the excerpt of `entry`'s music is (song seconds) and its tempo:
/// its preview's start, [`EXCERPT_SECONDS`] long; the first number of its
/// display tempo (120 where it says none).
pub fn excerpt_of(entry: &ddi_library::manifest::ManifestEntry) -> (f64, f64, f64) {
    let from = entry.preview_start.max(0.0);
    let bpm = entry
        .bpm
        .split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .find_map(|n| n.parse::<f64>().ok())
        .filter(|b| b.is_finite() && *b > 0.0)
        .unwrap_or(120.0);
    (from, from + EXCERPT_SECONDS, bpm)
}

impl MusicExcerpt {
    /// For `frames` frames a channel at `rate` Hz, the first at song
    /// second `from`.
    pub fn new(rate: f64, frames: usize, from: f64, bpm: f64) -> MusicExcerpt {
        MusicExcerpt {
            analyzer: ddi_library::music::Analyzer::new(rate, frames, from),
            bpm,
        }
    }

    /// The next frames of each channel (planar).
    pub fn add_planar(&mut self, channels: &[&[f32]]) {
        self.analyzer.add_planar(channels);
    }

    /// Up to `units` frames of the analysis; whether all are made.
    pub fn step(&mut self, units: usize) -> bool {
        self.analyzer.step(units)
    }

    pub fn finish(self) -> ChooserMusic {
        let music = self.analyzer.finish();
        let n = music.frames();
        let (a, b) = (n / 4, (3 * n / 4).max(n / 4 + 1).min(n));
        let loudest = (a..b)
            .max_by(|&i, &j| music.loudness[i].total_cmp(&music.loudness[j]))
            .unwrap_or(0);
        let from = music.start - music.per / 2.0;
        ChooserMusic {
            series: std::sync::Arc::new(Series::new(&music)),
            from,
            to: from + n as f64 * music.per,
            moment: music.start + loudest as f64 * music.per,
            bpm: self.bpm,
        }
    }
}

/// Whether the Generated background's tiles have their music: asked of
/// the shell, in, or not to be had (the looks then run on the beat alone).
#[derive(Clone, Debug, Default)]
enum MusicState {
    #[default]
    Unasked,
    Asked,
    Ready(Rc<ChooserMusic>),
    Failed,
}

/// A generated tile's texture of `size` (the generative pass's format,
/// shown by the painter).
fn generated_texture(device: &wgpu::Device, size: [u32; 2]) -> wgpu::Texture {
    let limit = device.limits().max_texture_dimension_2d;
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ddi-chooser-generated"),
        size: wgpu::Extent3d {
            width: size[0].clamp(1, limit),
            height: size[1].clamp(1, limit),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: ddi_render::generative::FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

/// Draws `look` in `palette` at song second `t` of `music` (the beat
/// alone without it) into `target`, at full light, no picture.
fn draw_generated(
    pipeline: &mut GenerativePipeline,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    target: &wgpu::Texture,
    (look, palette): (Look, Palette),
    music: Option<&ChooserMusic>,
    t: f64,
) {
    let signals = match music {
        Some(m) => m.signals(t),
        None => Signals::beat_only(t, t * 2.0),
    };
    let frame = ddi_render::generative::Frame {
        look,
        palette,
        signals: &signals,
        light: 1.0,
        picture: false,
        picture_brightness: 1.0,
    };
    pipeline.draw_still(device, queue, target, &frame);
}

/// A live tile: what it draws, its preview and its skin, and the texture
/// generation given to the painter.
struct Live<L> {
    job: Job,
    preview: Option<FieldPreview>,
    skin: SkinSlot<L>,
    registered: Option<u64>,
    /// A generated tile's texture and the chooser's clock at its first
    /// frame (it runs on from its still's moment).
    generated: Option<wgpu::Texture>,
    since: Option<f64>,
}

/// The stills' preview, its skin and their queue; the live tiles.
pub struct Stills<L: SkinLoad> {
    preview: Option<FieldPreview>,
    skin: SkinSlot<L>,
    pub queue: Queue<wgpu::Texture>,
    live: Vec<Live<L>>,
    spare: Vec<FieldPreview>,
    /// Previews given back whose skins are still to be let go (their
    /// textures are large: Infinito's about 60 Mpx).
    to_empty: Vec<FieldPreview>,
    clock: Rc<std::cell::Cell<f64>>,
    /// Made ahead at the next step (Options idles).
    warm: bool,
    /// The chooser whose stills these are, alive while it is
    /// ([`Wanted::owner`]).
    owner: std::rc::Weak<()>,
    /// The stills' preview's skin to be let go at the next step: no
    /// chooser wants a still (its textures are large; nothing should
    /// hold them through a play: review 2, finding 3).
    release: bool,
    /// The generated tiles' pass and music (round CH5).
    generative: Option<GenerativePipeline>,
    music: MusicState,
    /// The 2D pass a scene's lyrics are drawn over it by, made with the
    /// first ([`Stills::set_text`]'s rasterizer), and what makes the
    /// rasterizer.
    lyrics: Option<(Painter, DrawList)>,
    text: Option<TextMaker>,
}

/// What makes the text a scene's lyrics are drawn with (a shell's own:
/// the browser's canvas, cosmic-text), once one is wanted.
pub type TextMaker = Box<dyn FnMut() -> Option<Box<dyn RunRasterizer>>>;

impl<L: SkinLoad> Default for Stills<L> {
    fn default() -> Stills<L> {
        Stills {
            preview: None,
            skin: SkinSlot::default(),
            queue: Queue::default(),
            live: Vec::new(),
            spare: Vec::new(),
            to_empty: Vec::new(),
            clock: Rc::default(),
            warm: false,
            owner: std::rc::Weak::new(),
            release: false,
            generative: None,
            music: MusicState::Unasked,
            lyrics: None,
            text: None,
        }
    }
}

impl<L: SkinLoad> Stills<L> {
    /// What makes the text scenes' lyrics are drawn with (each shell's,
    /// told once).
    pub fn set_text(&mut self, make: TextMaker) {
        self.text = Some(make);
    }

    /// A chooser's stills ([`Queue::want`]) and live tiles (a request to
    /// warm alone changes nothing else): the load running given up when
    /// nothing is wanted any more, the live tiles no longer asked for
    /// let go.
    pub fn want(&mut self, wanted: &Wanted) -> Vec<(String, wgpu::Texture)> {
        if wanted.warm {
            self.warm = true;
            return Vec::new();
        }
        self.owner = wanted.owner.clone();
        // Another chooser's set (or the same chooser's after a pick): the
        // live tiles kept are told to it again.
        let new_set = !self
            .queue
            .drawn
            .as_ref()
            .is_some_and(|d| Rc::ptr_eq(d, &wanted.drawn));
        let ready = self.queue.want(wanted);
        if !self.queue.pending() {
            self.skin.cancel();
            // Every still there already: the stills' preview keeps its
            // skin only where these stills are drawn in it (Settings'
            // cards, round ST2: their skin kept for the next change), else
            // lets it go (the last chooser's tile's skin, which nothing
            // shows any more).
            let shown = self.skin.shown().map(|(w, _)| w.clone());
            let keeps = shown.is_some_and(|w| {
                wanted
                    .stills
                    .iter()
                    .any(|s| !s.generated && job_of(s).want == w)
            });
            if !keeps {
                self.skin = SkinSlot::default();
                self.release = self
                    .preview
                    .as_ref()
                    .is_some_and(|p| p.noteskin().is_some());
            }
        }
        self.clock = wanted.clock.clone();
        let asked: Vec<Job> = wanted
            .stills
            .iter()
            .filter(|s| s.live)
            .take(LIVE_MOST)
            .map(|s| {
                let mut job = job_of(s);
                job.source = ddi_ui::screens::chooser::live_source(&s.source);
                job
            })
            .collect();
        // Those no longer asked for: their previews kept spare, their
        // pictures no longer shown.
        let mut kept = Vec::new();
        for mut live in std::mem::take(&mut self.live) {
            match asked.iter().find(|j| j.source == live.job.source) {
                Some(job) => {
                    live.job = job.clone();
                    if new_set {
                        live.registered = None;
                    }
                    kept.push(live);
                }
                None => {
                    if let Some(d) = &self.queue.drawn {
                        d.borrow_mut().remove(&live.job.source);
                    }
                    if let Some(p) = live.preview.take()
                        && self.spare.len() + self.to_empty.len() < SPARE
                    {
                        self.to_empty.push(p);
                    }
                }
            }
        }
        for job in asked {
            if !kept.iter().any(|l| l.job.source == job.source) {
                kept.push(Live {
                    job,
                    preview: None,
                    skin: SkinSlot::default(),
                    registered: None,
                    generated: None,
                    since: None,
                });
            }
        }
        self.live = kept;
        // Nothing wanted any more: the stills' preview lets its skin go
        // (its renderer kept for the next chooser).
        if wanted.stills.is_empty() {
            self.skin = SkinSlot::default();
            self.release = self
                .preview
                .as_ref()
                .is_some_and(|p| p.noteskin().is_some());
        }
        ready
    }

    /// Gives up what the chooser had asked for once it is gone, however
    /// it went (its Back says so itself; a `surface` closing it or its
    /// page going do not): its stills not drawn, its live tiles stopped
    /// and their skins let go at the next step. Whether it did.
    pub fn tidy(&mut self) -> bool {
        let owed = self.queue.pending() || !self.live.is_empty();
        if owed && self.owner.upgrade().is_none() {
            self.want(&Wanted::default());
            return true;
        }
        false
    }

    /// Whether stills wait to be drawn or tiles are live (frames go on
    /// meanwhile).
    pub fn pending(&self) -> bool {
        self.queue.pending()
            || !self.live.is_empty()
            || self.warm
            || !self.to_empty.is_empty()
            || self.release
    }

    /// Whether stills wait to be drawn (not the live tiles).
    pub fn stills_waiting(&self) -> bool {
        self.queue.pending()
    }

    /// How many tiles are live.
    pub fn live(&self) -> usize {
        self.live.len()
    }

    /// How many of its previews hold a skin (its stills', the live
    /// tiles', the spares'): each its own copy of the skin's textures.
    pub fn skins_held(&self) -> usize {
        let held = |p: &FieldPreview| p.noteskin().is_some();
        self.preview.iter().filter(|p| held(p)).count()
            + self
                .live
                .iter()
                .filter_map(|l| l.preview.as_ref())
                .filter(|p| held(p))
                .count()
            + self
                .spare
                .iter()
                .chain(&self.to_empty)
                .filter(|p| held(p))
                .count()
    }

    /// Whether the Generated background's tiles want their music and it
    /// was never asked for: `true` once, the shell then making it off the
    /// frame ([`MusicExcerpt`]) and handing it over ([`Stills::set_music`];
    /// one it made before at once).
    pub fn wants_music(&mut self) -> bool {
        if !matches!(self.music, MusicState::Unasked) {
            return false;
        }
        let wants = self.queue.jobs.iter().any(|j| j.generated.is_some())
            || self.live.iter().any(|l| l.job.generated.is_some());
        if wants {
            self.music = MusicState::Asked;
        }
        wants
    }

    /// The music the Generated background's tiles are drawn on (`None`:
    /// none to be had: they are drawn on the beat alone).
    pub fn set_music(&mut self, music: Option<Rc<ChooserMusic>>) {
        self.music = match music {
            Some(m) => MusicState::Ready(m),
            None => MusicState::Failed,
        };
    }

    /// The music in, or given up (the generated stills are drawn then).
    fn music(&self) -> Option<Option<Rc<ChooserMusic>>> {
        match &self.music {
            MusicState::Ready(m) => Some(Some(m.clone())),
            MusicState::Failed => Some(None),
            MusicState::Unasked | MusicState::Asked => None,
        }
    }

    /// A frame of the stills, as both shells run it: what a chooser asked
    /// for since the last frame (`inbox`: its want or give-up, then the
    /// request to warm) taken, a chooser gone however it went given up,
    /// and while anything is pending the next still and the live tiles
    /// drawn ([`Stills::step`]): what the painter is to be given now, in
    /// that order.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        inbox: &mut StillsInbox,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        float: Option<wgpu::TextureFormat>,
        start: impl FnMut(&str, &Layout, Env) -> L,
        install: impl FnMut(&mut FieldPreview, L::Skin),
    ) -> Vec<(String, wgpu::Texture)> {
        let (wanted, warm) = inbox.take();
        let mut out = Vec::new();
        if let Some(wanted) = wanted {
            out.extend(self.want(&wanted));
        }
        if warm {
            out.extend(self.want(&Wanted::warm()));
        }
        self.tidy();
        if self.pending() {
            out.extend(self.step(device, queue, encoder, float, start, install));
        }
        out
    }

    /// Readies the next still's skin (`start` starting its load the
    /// shell's way, `install` putting it on the preview as the shell puts
    /// a skin on Options' one) and, once it is in, draws the still into
    /// `encoder`; then each live tile's frame: what the painter is to be
    /// given now.
    #[allow(clippy::too_many_arguments)]
    pub fn step(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        float: Option<wgpu::TextureFormat>,
        mut start: impl FnMut(&str, &Layout, Env) -> L,
        mut install: impl FnMut(&mut FieldPreview, L::Skin),
    ) -> Vec<(String, wgpu::Texture)> {
        self.tidy();
        // The lyrics' 2D pass: one frame of its draws from here (the last
        // frame's were submitted with it).
        if let Some((p, _)) = &mut self.lyrics {
            p.submitted();
        }
        let new = || FieldPreview::new(device, queue, float, &[ddi_render::HUD_FONT]);
        if self.warm {
            // Made ahead, while Options idles, one a frame: the first
            // chooser then makes no renderer under its opening.
            if self.preview.is_none() {
                self.preview = Some(new());
                return Vec::new();
            }
            // Spares for the live tiles (a chooser's two or more, round
            // PX-A), one a frame.
            if self.spare.len() < SPARE && self.live.is_empty() {
                self.spare.push(new());
                return Vec::new();
            }
            self.warm = false;
        }
        if std::mem::take(&mut self.release)
            && let Some(p) = &mut self.preview
        {
            p.set_noteskin(device, queue, None, |_, _| {});
        }
        // Previews given back: their skins let go before they wait as
        // spares.
        for mut p in self.to_empty.drain(..) {
            p.set_noteskin(device, queue, None, |_, _| {});
            self.spare.push(p);
        }
        let mut out = self.step_still(device, queue, encoder, &new, &mut start, &mut install);
        // The live tiles, on the chooser's clock (150 beats a minute).
        let beats = self.clock.get() * ddi_render::field_preview::BPM / 60.0;
        let music = self.music();
        let clock = self.clock.get();
        // One live tile a frame is readied (its preview made, its skin
        // put on it): two at once made one long frame of both (round
        // PX-A's scenes, two or four live tiles a chooser).
        let mut readying = false;
        for live in &mut self.live {
            if let Some(g) = live.job.generated {
                // Drawn once its music is in (or given up), from its
                // still's moment on.
                let Some(music) = &music else {
                    continue;
                };
                let since = clock - *live.since.get_or_insert(clock);
                let t = music.as_ref().map_or(since, |m| m.looped(since));
                let size = live.job.size;
                if live
                    .generated
                    .as_ref()
                    .is_none_or(|t| [t.width(), t.height()] != size)
                {
                    live.generated = Some(generated_texture(device, size));
                    live.registered = None;
                }
                let Some(target) = &live.generated else {
                    continue;
                };
                let pipeline = self
                    .generative
                    .get_or_insert_with(|| GenerativePipeline::new(device, queue));
                draw_generated(pipeline, device, queue, target, g, music.as_deref(), t);
                if live.registered.is_none() {
                    live.registered = Some(0);
                    out.push((live.job.source.clone(), target.clone()));
                    if let Some(d) = &self.queue.drawn {
                        d.borrow_mut().insert(live.job.source.clone());
                    }
                }
                continue;
            }
            let settling = live.preview.is_none() || !live.skin.skin_in();
            if settling && std::mem::replace(&mut readying, true) {
                continue;
            }
            let preview = live
                .preview
                .get_or_insert_with(|| self.spare.pop().unwrap_or_else(new));
            if !ready_skin(
                &mut live.skin,
                preview,
                &live.job.want,
                device,
                queue,
                &mut start,
                &mut install,
            ) {
                continue;
            }
            if !preview.warm(device, encoder) {
                continue;
            }
            show_options(preview, &live.job.options);
            if let Some(scene) = &live.job.scene {
                preview.draw_scene(device, queue, encoder, live.job.size, scene, Some(clock));
                if let Some(t) = preview.texture() {
                    draw_lyrics(
                        &mut self.lyrics,
                        &mut self.text,
                        &*preview,
                        scene,
                        Some(clock),
                        (device, queue, encoder),
                        t,
                    );
                }
            } else {
                let Some(phrase) = &live.job.phrase else {
                    continue;
                };
                preview.draw_phrase(device, queue, encoder, live.job.size, phrase, Some(beats));
            }
            if live.registered != Some(preview.generation())
                && let Some(t) = preview.texture()
            {
                live.registered = Some(preview.generation());
                out.push((live.job.source.clone(), t.clone()));
                if let Some(d) = &self.queue.drawn {
                    d.borrow_mut().insert(live.job.source.clone());
                }
            }
        }
        out
    }

    fn step_still(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        new: &dyn Fn() -> FieldPreview,
        start: &mut impl FnMut(&str, &Layout, Env) -> L,
        install: &mut impl FnMut(&mut FieldPreview, L::Skin),
    ) -> Vec<(String, wgpu::Texture)> {
        let Some(job) = self.queue.next() else {
            return Vec::new();
        };
        if let Some(g) = job.generated {
            // Its music first (or none to be had).
            let Some(music) = self.music() else {
                return Vec::new();
            };
            let target = generated_texture(device, job.size);
            let pipeline = self
                .generative
                .get_or_insert_with(|| GenerativePipeline::new(device, queue));
            let t = music.as_ref().map_or(0.0, |m| m.moment);
            draw_generated(pipeline, device, queue, &target, g, music.as_deref(), t);
            return self.queue.done(target);
        }
        let preview = self.preview.get_or_insert_with(new);
        if !ready_skin(&mut self.skin, preview, &job.want, device, queue, start, install) {
            return Vec::new();
        }
        // Its skin's pipelines made a few a frame first (round ST2).
        if !preview.warm(device, encoder) {
            return Vec::new();
        }
        show_options(preview, &job.options);
        match (&job.scene, &job.phrase) {
            (Some(scene), _) => {
                // A strip takes a frame a cell: the still waits till whole.
                if !preview.draw_scene(device, queue, encoder, job.size, scene, None) {
                    return Vec::new();
                }
                let scene = scene.clone();
                if let Some(t) = preview.texture() {
                    let t = t.clone();
                    draw_lyrics(
                        &mut self.lyrics,
                        &mut self.text,
                        &*preview,
                        &scene,
                        None,
                        (device, queue, encoder),
                        &t,
                    );
                }
            }
            (None, Some(phrase)) => {
                preview.draw_phrase(device, queue, encoder, job.size, phrase, None)
            }
            (None, None) => {
                preview.seek(STILL_SECONDS);
                // The host's time held: the demo stays where it was sought.
                preview.draw(device, queue, encoder, job.size, 0.0);
            }
        }
        // A still of a stand-in (its skin built without the Lua its load
        // ran out of time for, round LT) is given, never kept: asked for
        // again, it is drawn again.
        let stand_in = preview
            .noteskin()
            .is_some_and(ddi_render::noteskin::NoteskinPlay::stand_in);
        match preview.take_texture() {
            Some(t) => {
                let key = job.key.clone();
                let ready = self.queue.done(t);
                if stand_in {
                    self.queue.forget(&key);
                }
                ready
            }
            None => Vec::new(),
        }
    }
}

/// `want`'s skin readied on `slot` for `preview` (wanted for its own
/// layout, its load stepped, what came put on the preview): whether it is
/// in.
fn ready_skin<L: SkinLoad>(
    slot: &mut SkinSlot<L>,
    preview: &mut FieldPreview,
    want: &SkinWant,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    start: &mut impl FnMut(&str, &Layout, Env) -> L,
    install: &mut impl FnMut(&mut FieldPreview, L::Skin),
) -> bool {
    slot.want_own_layout(want);
    match slot.step(start) {
        Some(Some(skin)) => install(preview, skin),
        Some(None) => preview.set_noteskin(device, queue, None, |_, _| {}),
        None => {}
    }
    slot.ready()
}

/// A scene's line of lyrics drawn over its picture `target` by the 2D
/// pass, as a play's lyrics are (`ddi_render::lyrics`, StepMania's
/// look: centered near the screen's foot, the bright copy wiping across it
/// as the loop goes on): its painter made with the first, the text from
/// the shell's maker.
fn draw_lyrics(
    lyrics: &mut Option<(Painter, DrawList)>,
    text: &mut Option<TextMaker>,
    preview: &FieldPreview,
    scene: &Scene,
    clock: Option<f64>,
    (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
    target: &wgpu::Texture,
) {
    let Some(line) = &scene.lyric else {
        return;
    };
    if lyrics.is_none() {
        let Some(raster) = text.as_mut().and_then(|make| make()) else {
            return;
        };
        let mut painter = Painter::new(device, queue, ddi_render::field_preview::FORMAT);
        painter.set_rasterizer(raster);
        *lyrics = Some((painter, DrawList::new()));
    }
    let Some((painter, list)) = lyrics.as_mut() else {
        return;
    };
    list.clear();
    let size = [target.width() as f32, target.height() as f32];
    let geo = preview.scene_geometry(scene, size);
    let place = ddi_render::lyrics::Place::for_play(
        &geo,
        preview.layout(),
        (ddi_engine::lyrics::FIELD_HEIGHT * 16.0 / 9.0, ddi_engine::lyrics::FIELD_HEIGHT),
        None,
        1.0,
    );
    let t = match clock {
        Some(c) => scene.looped(c),
        None => scene.moment_seconds(),
    };
    let lines = [ddi_engine::lyrics::LyricLine {
        depth: 0,
        top: false,
        text: line.as_str().into(),
        align: ddi_engine::lyrics::LyricAlign::Center,
        size: LYRIC_SIZE,
        opacity: 1.0,
        look: ddi_engine::lyrics::LyricLook::StepMania {
            color: [1.0, 1.0, 1.0],
            wipe: (t / scene.seconds()).clamp(0.0, 1.0) as f32,
        },
    }];
    {
        let mut measure = painter.measure(1.0);
        ddi_render::lyrics::draw(list, &lines, &place, &mut measure);
    }
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    painter.draw(
        device,
        queue,
        encoder,
        &view,
        [target.width(), target.height()],
        1.0,
        None,
        list,
        &mut |_, _| {},
    );
}

/// A scene's lyric's size, in px of a 500 px tall field (as a track's).
const LYRIC_SIZE: f32 = 30.0;

/// `options` shown on `preview`, copied only where it shows others.
fn show_options(preview: &mut FieldPreview, options: &FieldPreviewOptions) {
    if preview.options() != options {
        preview.set_options(options.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_ui::screens::chooser::Still;
    use ddi_ui::state::settings::Settings;

    fn wanted(skins: &[Option<&str>]) -> Wanted {
        Wanted {
            stills: skins
                .iter()
                .enumerate()
                .map(|(i, k)| Still {
                    source: format!("still/{i}"),
                    settings: Settings {
                        noteskin: k.map(String::from),
                        ..Settings::default()
                    },
                    size: [100, 120],
                    phrase: None,
                    live: false,
                    generated: false,
                    scene: None,
                })
                .collect(),
            ..Wanted::default()
        }
    }

    #[test]
    fn stills_are_drawn_in_turn_kept_and_given_at_once_after() {
        let mut q: Queue<u32> = Queue::default();
        let w = wanted(&[None, Some("bundled:Delta"), None]);
        assert!(q.want(&w).is_empty());
        assert!(q.pending());
        // The first and the third show the same: drawn once for both.
        assert_eq!(q.next().map(|j| j.source.as_str()), Some("still/0"));
        let ready = q.done(7);
        assert_eq!(
            ready,
            [("still/0".to_string(), 7), ("still/2".to_string(), 7)]
        );
        assert_eq!(q.next().map(|j| j.source.as_str()), Some("still/1"));
        q.done(8);
        assert!(!q.pending());
        assert_eq!(w.drawn.borrow().len(), 3);
        // Asked again (another opening): every one at once.
        let again = wanted(&[Some("bundled:Delta"), None]);
        let ready = q.want(&again);
        assert_eq!(
            ready,
            [("still/0".to_string(), 8), ("still/1".to_string(), 7)]
        );
        assert!(!q.pending());
        assert_eq!(again.drawn.borrow().len(), 2);
    }

    #[test]
    fn a_stand_ins_still_is_given_and_drawn_again_when_asked_again() {
        let mut q: Queue<u32> = Queue::default();
        let w = wanted(&[Some("bundled:Infinito")]);
        q.want(&w);
        let key = q.next().map(|j| j.key.clone()).unwrap();
        // Drawn from a stand-in (round LT): given now, then forgotten.
        assert_eq!(q.done(5), [("still/0".to_string(), 5)]);
        q.forget(&key);
        // The next opening draws it again rather than give the stand-in's.
        assert!(q.want(&wanted(&[Some("bundled:Infinito")])).is_empty());
        assert!(q.pending());
        q.done(6);
        assert_eq!(
            q.want(&wanted(&[Some("bundled:Infinito")])),
            [("still/0".to_string(), 6)]
        );
    }

    #[test]
    fn a_phrase_is_drawn_apart_from_the_field_and_from_another_phrase() {
        use ddi_engine::demo::{Phrase, PhraseNote};
        let phrase = |alpha| Phrase {
            notes: vec![PhraseNote {
                tick: 0,
                lane: 1,
                end: None,
                alpha,
                mine: false,
            }],
            lane: 0.2,
            receptors: 0.1,
            lead: 1.0,
            beat: 1.5,
            period: None,
        };
        let mut q: Queue<u32> = Queue::default();
        let mut w = wanted(&[None, None, None]);
        w.stills[1].phrase = Some(phrase(1.0));
        w.stills[2].phrase = Some(phrase(0.2));
        q.want(&w);
        // Three different pictures, though their settings are the same.
        assert_eq!(q.done(1).len(), 1);
        assert_eq!(q.done(2).len(), 1);
        assert_eq!(q.done(3).len(), 1);
        assert!(!q.pending());
        // The same phrase in another skin is drawn again.
        let mut other = wanted(&[Some("bundled:Delta")]);
        other.stills[0].phrase = Some(phrase(1.0));
        assert!(q.want(&other).is_empty());
        assert!(q.pending());
    }

    #[test]
    fn a_chooser_gone_gives_up_what_it_had_not() {
        let mut q: Queue<u32> = Queue::default();
        let w = wanted(&[None, Some("bundled:Delta")]);
        q.want(&w);
        q.done(1);
        q.want(&Wanted::default());
        assert!(!q.pending());
        // Nothing more is told to the chooser that went.
        assert_eq!(w.drawn.borrow().len(), 1);
    }

    /// What [`Stills::tidy`] needs: a load never in.
    struct Never;

    impl SkinLoad for Never {
        type Skin = ();
        fn poll(&mut self) -> Option<Option<()>> {
            None
        }
    }

    /// A chooser gone without its own give-up (closed by a `surface`, its
    /// page dropped): its stills and live tiles given up all the same
    /// (review 2, finding 2).
    #[test]
    fn a_chooser_gone_without_a_word_is_given_up() {
        let owner = Rc::new(());
        let mut w = wanted(&[None, None]);
        w.owner = Rc::downgrade(&owner);
        w.stills[0].phrase = Some(ddi_engine::demo::Phrase {
            notes: Vec::new(),
            lane: 0.25,
            receptors: 0.1,
            lead: 1.0,
            beat: 1.0,
            period: Some(192),
        });
        w.stills[0].live = true;
        let mut s: Stills<Never> = Stills::default();
        s.want(&w);
        assert_eq!(s.live(), 1);
        assert!(s.pending());
        // While it is there, nothing is given up.
        assert!(!s.tidy());
        assert_eq!(s.live(), 1);
        drop(owner);
        assert!(s.tidy());
        assert_eq!(s.live(), 0);
        assert!(!s.queue.pending());
    }

    /// A live tile kept across a new chooser's request (a new `drawn`
    /// set: a chooser opened again before its tiles were let go, a pick
    /// in a chooser that stays open) is told to the new set again
    /// (review 2, finding 10).
    #[test]
    fn a_live_tile_kept_for_a_new_request_is_told_again() {
        let owner = Rc::new(());
        let ask = || {
            let mut w = wanted(&[None]);
            w.owner = Rc::downgrade(&owner);
            w.stills[0].phrase = Some(ddi_engine::demo::Phrase {
                notes: Vec::new(),
                lane: 0.25,
                receptors: 0.1,
                lead: 1.0,
                beat: 1.0,
                period: Some(192),
            });
            w.stills[0].live = true;
            w
        };
        let mut s: Stills<Never> = Stills::default();
        let first = ask();
        s.want(&first);
        // As if its frames were drawn and told.
        s.live[0].registered = Some(1);
        let again = ask();
        assert!(!Rc::ptr_eq(&first.drawn, &again.drawn));
        s.want(&again);
        assert_eq!(s.live(), 1, "the same live tile kept");
        assert_eq!(s.live[0].registered, None, "told to the new set at its next frame");
        // The same request again: nothing to tell anew.
        s.live[0].registered = Some(1);
        s.want(&again);
        assert_eq!(s.live[0].registered, Some(1));
    }

    /// The Generated background's tiles (round CH5): drawn apart by look,
    /// palette and size, never by the field's settings; they wait for
    /// their music, asked of the shell once.
    #[test]
    fn generated_tiles_wait_for_their_music_asked_once() {
        use ddi_ui::state::settings::GeneratedBackground;
        let mut w = wanted(&[None, None, None]);
        for (i, s) in w.stills.iter_mut().enumerate() {
            s.generated = true;
            s.settings.generated_background = [
                GeneratedBackground::Bars,
                GeneratedBackground::Rain,
                GeneratedBackground::Bars,
            ][i];
            // The field's settings do not matter to them.
            s.settings.speed = 1.0 + i as f64;
        }
        let mut st: Stills<Never> = Stills::default();
        st.want(&w);
        assert!(st.stills_waiting());
        let keys: Vec<String> = st.queue.jobs.iter().map(|j| j.key.clone()).collect();
        assert_eq!(keys[0], keys[2], "the same look drawn once");
        assert_ne!(keys[0], keys[1]);
        assert!(st.music().is_none());
        assert!(st.wants_music());
        assert!(!st.wants_music(), "asked once");
        st.set_music(None);
        assert_eq!(st.music().map(|m| m.is_none()), Some(true), "drawn on the beat alone");
    }

    /// An excerpt's analysis: its stills' moment is its loudest in its
    /// middle half, and a live tile runs on from it round the excerpt.
    #[test]
    fn an_excerpts_moment_is_its_loudest_and_a_live_tile_runs_round_it() {
        let rate = 8000.0;
        let frames = (EXCERPT_SECONDS * rate) as usize;
        // Quiet, a loud second at 7 s, quiet again; and a burst at 0.5 s,
        // outside the middle half.
        let samples: Vec<f32> = (0..frames)
            .map(|i| {
                let t = i as f64 / rate;
                let loud = if (7.0..8.0).contains(&t) {
                    0.8
                } else if (0.4..0.6).contains(&t) {
                    1.0
                } else {
                    0.01
                };
                (loud * (t * 440.0 * std::f64::consts::TAU).sin()) as f32
            })
            .collect();
        let mut e = MusicExcerpt::new(rate, frames, 30.0, 150.0);
        e.add_planar(&[&samples]);
        e.step(usize::MAX);
        let m = e.finish();
        assert!((m.from - 30.0).abs() < 0.05, "{}", m.from);
        assert!((m.to - 42.0).abs() < 0.1, "{}", m.to);
        assert!(m.moment > 36.9 && m.moment < 38.1, "{}", m.moment);
        assert!((m.looped(0.0) - m.moment).abs() < 1e-9);
        let wrapped = m.looped(m.to - m.moment + 1.0);
        assert!((wrapped - (m.from + 1.0)).abs() < 1e-6, "{wrapped}");
        // Its beat: the display tempo's.
        let s = m.signals(m.moment);
        assert!((f64::from(s.beat) - m.moment * 2.5).abs() < 1e-3);
        assert!(s.loudness > 0.5);
    }

    #[test]
    fn an_excerpt_is_the_preview_at_the_display_tempo() {
        let mut entry = ddi_library::manifest::ManifestEntry {
            preview_start: 42.5,
            bpm: "90-180".into(),
            ..serde_json::from_str(r#"{"id":"x","title":"","artist":"","chart":"a.sm","music":"a.ogg"}"#)
                .unwrap()
        };
        assert_eq!(excerpt_of(&entry), (42.5, 42.5 + EXCERPT_SECONDS, 90.0));
        entry.bpm = String::new();
        assert_eq!(excerpt_of(&entry).2, 120.0);
    }

    #[test]
    fn the_oldest_stills_go_past_the_most_kept() {
        let mut q: Queue<usize> = Queue::default();
        for i in 0..KEPT + 3 {
            let mut w = wanted(&[None]);
            w.stills[0].size = [10 + i as u32, 10];
            q.want(&w);
            q.done(i);
        }
        assert_eq!(q.kept.len(), KEPT);
        let mut first = wanted(&[None]);
        first.stills[0].size = [10, 10];
        assert!(q.want(&first).is_empty());
    }
}
