//! A chooser's stills for both shells (`ddi_ui::screens::chooser`,
//! plan `ui-levels`, 4.2 and stage 5): each choice drawn once by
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
use ddi_render::field_preview::{FieldPreview, FieldPreviewBuild, FieldPreviewOptions, SkinWant};
use ddi_character::appearance::HandFrame;
use ddi_engine::demo::scene::{Scene, SceneBackdrop, SceneHand};
use ddi_render::{DrawList, Painter, RunRasterizer};
use ddi_ui::screens::chooser::{Stills as Wanted, StillsInbox, Subject};

use crate::field_preview::{SkinLoad, SkinSlot};
use crate::hand_scene::{HandDraw, HandLoops, Prepared};

/// The demo's second every still shows (the one Options' preview holds
/// under reduced motion on the web): notes of each kind in view, a hold
/// under way.
pub const STILL_SECONDS: f64 = 2.5;

/// The most stills kept, whatever their size (a backstop beside
/// [`KEPT_BYTES`]): the walk of every Settings row at Advanced asks for
/// about 210.
pub const KEPT: usize = 256;

/// The bytes of stills kept at a device scale of 1 (round PL): the walk
/// of every row of Settings at Advanced is about 89 MB there (354 MB at a
/// scale of 2), Basic's about 43 MB; this keeps all of either with room
/// for a chooser's tiles at other sizes. A scale `s` keeps `s²` times as
/// much (each picture has `s²` times the pixels), up to
/// [`KEPT_BYTES_MOST`].
pub const KEPT_BYTES: u64 = 128 << 20;

/// The most bytes of stills kept at any scale (a scale of 2 keeps all of
/// Basic, 173 MB, and about two thirds of Advanced).
pub const KEPT_BYTES_MOST: u64 = 256 << 20;

/// The bytes of stills kept where memory is tight (a phone's browser,
/// round PL): about a section's cards and a chooser at a scale of 3.
pub const KEPT_BYTES_SMALL: u64 = 48 << 20;

/// The bytes of stills kept at device scale `scale` (`small`: where memory
/// is tight).
pub fn kept_bytes(scale: f32, small: bool) -> u64 {
    if small {
        return KEPT_BYTES_SMALL;
    }
    let s = f64::from(scale.clamp(1.0, 4.0));
    ((KEPT_BYTES as f64 * s * s) as u64).min(KEPT_BYTES_MOST)
}

/// What a kept still weighs in memory.
pub trait Weighs {
    fn bytes(&self) -> u64;
}

impl Weighs for wgpu::Texture {
    fn bytes(&self) -> u64 {
        let block = u64::from(self.format().block_copy_size(None).unwrap_or(4));
        u64::from(self.width()) * u64::from(self.height()) * block
    }
}

/// The share of a frame drawing ahead may take on average (round PL): a
/// quarter of a 60 Hz frame. A still is drawn whole in one frame (its
/// skin readied over several, [`STAGE_PIXELS`] a frame), so the share is
/// kept as a credit: each frame adds it by its length (a quarter of the
/// time; code review 4), at most this a frame and never more than one
/// frame's worth in all, each step drawing ahead takes what it cost, and
/// none is begun while the credit is spent.
pub const AHEAD_SHARE: f64 = 0.004;

/// A clock whose smallest step is over this (Firefox's millisecond) is
/// too coarse to measure a still by: each is then counted at least at
/// its kind's cost ([`counted`]).
const COARSE_CLOCK: f64 = 0.000_25;

/// What a still of `job`'s kind costs to draw, in seconds (round PL's
/// measures: the medians of every row's stills drawn at Advanced).
fn counted(job: &Job) -> f64 {
    kind(job).1
}

/// On a coarse clock, the share of a skin's textures a step of drawing
/// ahead puts on, of [`STAGE_PIXELS`] (round PL follow-up: in Firefox,
/// where WebGL uploads them at the frame's submit, a frame putting on
/// the whole budget took 25 to 200 ms).
const AHEAD_STAGE_COARSE: u64 = 4;

/// What a frame that took no step of drawing ahead weighs in the running
/// mean of those frames' work ([`Stills::frame_took`]).
const BASE_WEIGHT: f64 = 0.05;

/// The share of frames drawing ahead may take ([`AHEAD_SHARE`]), kept as
/// a credit (round PL; code review 4): each frame earns it by its length,
/// each step drawing ahead is charged what it took (at least its kind's
/// cost on a coarse clock), and on the web each whole frame with a step
/// charged too what it took past the frames without one.
#[derive(Clone, Debug)]
struct AheadShare {
    /// The credit left.
    credit: f64,
    /// When it was last earned, on the host's clock.
    at: Option<f64>,
    /// The clock's smallest step seen.
    resolution: f64,
    /// What this frame's step was charged, and the running mean of the
    /// work of the frames that took none, as the shell measured them.
    charged: Option<f64>,
    base: Option<f64>,
}

impl Default for AheadShare {
    fn default() -> Self {
        AheadShare {
            credit: 0.0,
            at: None,
            resolution: f64::INFINITY,
            charged: None,
            base: None,
        }
    }
}

impl AheadShare {
    /// The share by the frame's length, at `now` on the host's clock
    /// (code review 4): a frame at 120 Hz adds half what one at 60 Hz
    /// does, a longer one no more than a 60 Hz frame's (no clock: a whole
    /// frame's).
    fn earn(&mut self, now: Option<f64>) {
        let part = match (now, self.at) {
            (Some(now), Some(then)) => ((now - then) * 60.0).clamp(0.0, 1.0),
            _ => 1.0,
        };
        self.at = now;
        self.credit = (self.credit + AHEAD_SHARE * part).min(AHEAD_SHARE);
    }

    /// Whether there is credit for a step.
    fn may_spend(&self) -> bool {
        self.credit > 0.0
    }

    /// A step of `cost` (its kind's, [`counted`]) that took `took` on the
    /// host's clock: charged what it took, at least its cost where the
    /// clock is too coarse to measure it.
    fn charge(&mut self, cost: f64, took: f64) {
        if took > 0.0 {
            self.resolution = self.resolution.min(took);
        }
        let charge = if self.coarse() { took.max(cost) } else { took };
        self.credit -= charge;
        self.charged = Some(charge);
    }

    /// Whether the clock is too coarse to measure a step by.
    fn coarse(&self) -> bool {
        self.resolution > COARSE_CLOCK
    }

    /// The shell's measure of a whole frame's `work` ([`Stills::frame_took`]).
    fn frame_took(&mut self, work: f64) {
        match self.charged.take() {
            Some(charged) => {
                let extra = self.base.map_or(0.0, |b| work - b) - charged;
                if extra > 0.0 {
                    self.credit -= extra;
                }
            }
            None => self.base = Some(self.base.map_or(work, |b| b + (work - b) * BASE_WEIGHT)),
        }
    }

    /// Work outside the frames' steps (a skin's load in turns of its
    /// own): taken from the credit as it is.
    fn charge_outside(&mut self, seconds: f64) {
        self.credit -= seconds;
    }

    /// Drawing ahead shut: no credit kept for later (a debt stays).
    fn close(&mut self) {
        self.credit = self.credit.min(0.0);
    }
}

/// The most live tiles drawn at once (Note colors' three; a chooser asking
/// more has the rest as stills).
pub const LIVE_MOST: usize = 4;

/// The spare previews kept for the next live tiles.
pub const SPARE: usize = 2;

/// A skin being put on a preview over several frames (round PX-C: the
/// shell's [`crate::stage::StagedSkin`]): a step puts on about the
/// budget's pixels of its textures; whether it is all in.
pub type Staging = Box<dyn FnMut(&mut FieldPreview, &wgpu::Device, &wgpu::Queue, u64) -> bool>;

/// The pixels of a skin's textures put on a preview a frame (round PX-C:
/// Infinito's 60 Mpx whole took a frame 30 to 45 ms; a few milliseconds
/// a frame so).
pub const STAGE_PIXELS: u64 = 8_000_000;

/// A still to draw.
#[derive(Clone, Debug)]
struct Job {
    source: String,
    /// What it is drawn from, for the cache.
    key: String,
    options: FieldPreviewOptions,
    want: SkinWant,
    size: [u32; 2],
    /// What it draws.
    draws: Draws,
    /// Its dancing hand's place and the settings' frame for it (round
    /// PX-C, `crate::hand_scene`), where its scene has one.
    hand: Option<(SceneHand, HandFrame)>,
    /// The generated background's look and palette a scene's backdrop
    /// draws over the song's picture (round PX-C,
    /// [`SceneBackdrop::Generated`]).
    over: Option<(Look, Palette)>,
    /// The touch controls the settings choose, drawn over the scene as a
    /// play draws them (round PX-G, [`Scene::touch`]).
    touch: Option<ddi_ui::touch_controls::Choice>,
    /// A still made from others ([`Compose`]).
    compose: Option<Compose>,
    /// A part of another still (a pair's, a screen's whole): kept, never
    /// given to the painter.
    part: bool,
    /// Drawn ahead (round PL, [`Queue::set_ahead`]): kept, given to
    /// nobody, until a screen asks for it.
    ahead: bool,
    /// The room's chat behind its scene's play, as its settings show it,
    /// and whether motion is reduced (round PX-H, [`crate::chat_scene`]).
    chat: Option<(ddi_session::chat::ChatConfig, bool)>,
    /// Whether its settings reduce motion: a Battle stage's motion (an
    /// attack's line's pulse, the warning growing, the chart line's
    /// brightness) drawn at its moment in a still where they do not, as
    /// reduced motion has it where they do (round PX-H).
    reduced: bool,
}

impl Job {
    /// Whether it is drawn over the music's analysis (a generated
    /// background, or one over a scene's song picture).
    fn wants_music(&self) -> bool {
        matches!(self.draws, Draws::Generated(..)) || self.over.is_some()
    }

    /// Whether its scene's backdrop shows the song's picture.
    fn wants_picture(&self) -> bool {
        self.draws
            .scene()
            .is_some_and(|s| matches!(s.backdrop, SceneBackdrop::Song | SceneBackdrop::Generated))
    }
}

/// What a still draws (`Still::subject`).
#[derive(Clone, Debug)]
enum Draws {
    /// The field as Options' preview draws its options.
    Field,
    /// A phrase of notes in the field's place.
    Phrase(ddi_engine::demo::Phrase),
    /// A generated background's look and palette rather than the field:
    /// drawn by the generative pass, no skin.
    Generated(Look, Palette),
    /// A scene played and drawn (round PX-A).
    Scene(Box<Scene>),
}

impl Draws {
    fn scene(&self) -> Option<&Scene> {
        match self {
            Draws::Scene(s) => Some(&**s),
            _ => None,
        }
    }
}

/// The scenes with a dancing hand `jobs` draw, each with the layout its
/// hand is prepared on (as `draw_scene_job` asks for it).
fn hand_scenes<'a>(jobs: impl Iterator<Item = &'a Job>) -> Vec<(&'a Scene, String)> {
    jobs.filter(|j| j.hand.is_some())
        .filter_map(|j| {
            let scene = j.draws.scene()?;
            Some((scene, scene.layout.clone().unwrap_or_else(|| j.options.layout.clone())))
        })
        .collect()
}

/// A still made from other stills: each drawn first as a still of its
/// own, kept by its key, then its texels copied into this one.
#[derive(Clone, Debug)]
enum Compose {
    /// A pair's two parts (round PX-G, `Still::beside`), put side by
    /// side.
    Pair(Box<[Job; 2]>),
    /// A part of a screen's scene (round PX-I, `Scene::part`): the part
    /// shown, as shares of the whole, cut from the whole drawn at the
    /// size that makes the part this one's.
    Crop([f32; 4], Box<Job>),
}

impl Compose {
    /// The stills it is made from.
    fn inputs(&self) -> &[Job] {
        match self {
            Compose::Pair(parts) => &parts[..],
            Compose::Crop(_, whole) => std::slice::from_ref(whole),
        }
    }

    /// The picture `size` big made from `inputs`' textures (in
    /// [`Compose::inputs`]' order).
    fn draw(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        size: [u32; 2],
        inputs: &[wgpu::Texture],
    ) -> wgpu::Texture {
        match (self, inputs) {
            (Compose::Pair(_), [a, b]) => pair_texture(device, encoder, size, a, b),
            (Compose::Crop(crop, _), [whole]) => crop_texture(device, encoder, size, *crop, whole),
            _ => unreachable!("a still's inputs as it names them"),
        }
    }
}

thread_local! {
    /// Stills drawn ahead this session (round PL), for the tests and the
    /// debug views: what a play, its prompt or its loading may never move.
    static AHEAD_DRAWN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    /// What this frame's step of drawing ahead did, if it took one (round
    /// PL follow-up, for the web's debug view of whole frames).
    static AHEAD_STEP: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
    /// What of the stills' own a step of drawing ahead made, given a step
    /// of its own (round FU): `preview`, `hand` or `touch`.
    static AHEAD_MADE: std::cell::Cell<Option<&'static str>> = const { std::cell::Cell::new(None) };
}

/// What the last frame's step of drawing ahead did, taken (none where it
/// took none): a still drawn, by its kind ([`kind`]); `skin`, a skin
/// read or put on; `ready`, its pipelines made or its text, emotes or
/// hand waited for; and in steps of their own (round FU: at once, each
/// held a frame of Firefox's 40 to 90 ms) `preview`, a part of the
/// stills' field preview made, `hand`, the hand's model or its scene's
/// pipeline, `touch`, the touch controls' 2D pass.
pub fn take_ahead_step() -> Option<&'static str> {
    AHEAD_STEP.take()
}

/// A still's kind, by name (the debug state's, [`take_ahead_step`]) and
/// what it costs to draw ([`counted`]).
fn kind(job: &Job) -> (&'static str, f64) {
    if job.compose.is_some() {
        return ("made from others", 0.003);
    }
    match &job.draws {
        Draws::Field => ("field", 0.005),
        Draws::Phrase(_) => ("phrase", 0.010),
        Draws::Generated(..) => ("generated", 0.003),
        Draws::Scene(scene) => {
            if job.hand.is_some() {
                ("scene with a hand", 0.017)
            } else if job.touch.is_some() {
                ("scene with touch controls", 0.019)
            } else if scene_words(scene) {
                ("scene with words", 0.031)
            } else {
                ("scene", 0.005)
            }
        }
    }
}

/// The stills drawn ahead this session (round PL): none while a play,
/// its prompt or its loading shows.
pub fn drawn_ahead() -> u64 {
    AHEAD_DRAWN.with(std::cell::Cell::get)
}

/// Where a still stands ([`Stills::ahead_state`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AheadState {
    Kept,
    Passed,
    Waiting,
}

/// The set a screen is told what is drawn in ([`Wanted::drawn`]).
type DrawnSet = Option<std::rc::Weak<RefCell<HashSet<String>>>>;

/// The stills asked for and those drawn, by what they show (`T`: a
/// texture; anything for the tests).
pub struct Queue<T> {
    kept: HashMap<String, T>,
    /// Their keys, the one shown longest ago first.
    order: VecDeque<String>,
    jobs: VecDeque<Job>,
    drawn: Option<Rc<RefCell<HashSet<String>>>>,
    /// The bytes kept, and the most to keep ([`kept_bytes`]).
    bytes: u64,
    budget: u64,
    /// What each source was last given, and the set of the screen that
    /// asked for it, told it is drawn: the painter holds that texture for
    /// it until it is let go ([`Queue::take_released`]), the set then told
    /// it is not drawn any more.
    given: HashMap<String, (String, DrawnSet)>,
    /// The keys and sources asked for now (what is on screen): never let
    /// go.
    shown_keys: HashSet<String>,
    shown_sources: HashSet<String>,
    /// Sources whose picture went: the painter is to let them go.
    released: Vec<String>,
    /// The stills to draw ahead, in their order (round PL,
    /// [`Queue::set_ahead`]); those drawn ahead and shown on no screen
    /// since, in the order drawn (the first to go past the budget, the
    /// last drawn first); whether the budget is full of them (drawing
    /// ahead stops until the list is made again).
    ahead: VecDeque<Job>,
    ahead_drawn: Vec<String>,
    ahead_full: bool,
    /// Those passed over (what they show not here yet).
    ahead_passed: HashSet<String>,
}

impl<T> Default for Queue<T> {
    fn default() -> Queue<T> {
        Queue {
            kept: HashMap::new(),
            order: VecDeque::new(),
            jobs: VecDeque::new(),
            drawn: None,
            bytes: 0,
            budget: KEPT_BYTES,
            given: HashMap::new(),
            shown_keys: HashSet::new(),
            shown_sources: HashSet::new(),
            released: Vec::new(),
            ahead: VecDeque::new(),
            ahead_drawn: Vec::new(),
            ahead_full: false,
            ahead_passed: HashSet::new(),
        }
    }
}

impl<T: Clone + Weighs> Queue<T> {
    /// A chooser's stills (none: given up): those drawn before come back
    /// at once, the rest wait in the order asked.
    pub fn want(&mut self, wanted: &Wanted) -> Vec<(String, T)> {
        let jobs: Vec<Job> = wanted.stills.iter().map(job_of).collect();
        self.want_jobs(wanted, &jobs)
    }

    /// [`Queue::want`] with `wanted`'s stills' jobs made already, in its
    /// order.
    fn want_jobs(&mut self, wanted: &Wanted, jobs: &[Job]) -> Vec<(String, T)> {
        self.park_ahead();
        self.jobs.clear();
        self.drawn = (!wanted.stills.is_empty()).then(|| wanted.drawn.clone());
        // What is on screen now: never let go while it is.
        self.shown_keys = jobs
            .iter()
            .flat_map(|j| std::iter::once(j).chain(j.compose.iter().flat_map(Compose::inputs)))
            .map(|j| j.key.clone())
            .collect();
        self.shown_sources = wanted.stills.iter().map(|s| s.source.clone()).collect();
        let mut ready = Vec::new();
        for (still, job) in wanted.stills.iter().zip(jobs) {
            let set = self.drawn.as_ref().map(Rc::downgrade);
            match self.give(&still.source, &job.key, set) {
                Some(given) => ready.push(given),
                // Only those kept wanted (round PL): none drawn.
                None if wanted.kept_only() => {}
                None => {
                    // What it is made from first, each once (a pair's
                    // parts, a part of a screen's whole).
                    self.queue_parts(job, false);
                    self.jobs.push_back(job.clone());
                }
            }
        }
        self.tell(&ready);
        ready
    }

    /// `key`'s still, where it is kept, given `source`: shown now, the
    /// painter holding it for `source` until it is let go, `set` the
    /// screen's told it is drawn.
    fn give(&mut self, source: &str, key: &str, set: DrawnSet) -> Option<(String, T)> {
        let t = self.kept.get(key)?.clone();
        self.touch(key);
        self.given.insert(source.to_string(), (key.to_string(), set));
        Some((source.to_string(), t))
    }

    /// What `job` is made from (a pair's parts, a part of a screen's
    /// whole) queued, each not kept nor queued already, drawn ahead
    /// where `ahead` says.
    fn queue_parts(&mut self, job: &Job, ahead: bool) {
        for part in job.compose.iter().flat_map(Compose::inputs) {
            if !self.kept.contains_key(&part.key) && !self.jobs.iter().any(|j| j.key == part.key) {
                let mut part = part.clone();
                if ahead {
                    part.ahead = true;
                }
                self.jobs.push_back(part);
            }
        }
    }

    /// Those of `wanted`'s stills kept already and not in its drawn set
    /// yet, given now (round PL follow-up, [`Stills::give_kept`]): each
    /// source told and shown in `wanted.drawn`, nothing else of the queue
    /// changed (the want itself taken at the next frame).
    fn give_kept(&mut self, wanted: &Wanted, jobs: &[Job]) -> Vec<(String, T)> {
        let mut ready = Vec::new();
        for (still, job) in wanted.stills.iter().zip(jobs) {
            if wanted.drawn.borrow().contains(&still.source) {
                continue;
            }
            ready.extend(self.give(&still.source, &job.key, Some(Rc::downgrade(&wanted.drawn))));
        }
        let mut drawn = wanted.drawn.borrow_mut();
        drawn.extend(ready.iter().map(|(s, _)| s.clone()));
        ready
    }

    /// Whether stills wait to be drawn.
    pub fn pending(&self) -> bool {
        !self.jobs.is_empty()
    }

    /// Whether stills a screen asked for wait to be drawn (not those
    /// drawn ahead).
    pub fn shown_pending(&self) -> bool {
        self.jobs.iter().any(|j| !j.ahead)
    }

    /// The stills to draw ahead, in order (round PL): those kept already
    /// passed over as they come; the list before replaced, a still being
    /// drawn ahead put back first.
    fn set_ahead(&mut self, jobs: Vec<Job>) {
        self.park_ahead();
        self.ahead = jobs
            .into_iter()
            .map(|mut j| {
                j.ahead = true;
                j
            })
            .collect();
        self.ahead_full = false;
        self.ahead_passed.clear();
    }

    /// `jobs` put after the stills to draw ahead.
    fn extend_ahead(&mut self, jobs: Vec<Job>) {
        self.ahead.extend(jobs.into_iter().map(|mut j| {
            j.ahead = true;
            j
        }));
    }

    /// Stills left to draw ahead.
    pub fn ahead_left(&self) -> usize {
        if self.ahead_full {
            return 0;
        }
        self.ahead.iter().filter(|j| !self.ahead_kept(&j.key)).count()
            + self.jobs.iter().filter(|j| j.ahead && !j.part).count()
    }

    /// Whether any still is left to draw ahead ([`Queue::ahead_left`] over
    /// 0), the list looked at up to the first still not kept (efficiency
    /// 3: a frame's question, never the whole list's count).
    fn ahead_any(&self) -> bool {
        !self.ahead_full
            && (self.ahead.iter().any(|j| !self.ahead_kept(&j.key))
                || self.jobs.iter().any(|j| j.ahead && !j.part))
    }

    /// Whether a still drawn ahead's `key` is kept (counted in tests).
    fn ahead_kept(&self, key: &str) -> bool {
        #[cfg(test)]
        tests::AHEAD_LOOKUPS.set(tests::AHEAD_LOOKUPS.get() + 1);
        self.kept.contains_key(key)
    }

    /// The next still to draw ahead (and its parts), where no screen's
    /// waits, that `may` allows: whether one is to be drawn now.
    fn pull_ahead(&mut self, may: impl Fn(&Job) -> bool) -> bool {
        if !self.jobs.is_empty() {
            return self.jobs.iter().any(|j| j.ahead);
        }
        if self.ahead_full {
            return false;
        }
        while let Some(job) = self.ahead.pop_front() {
            if self.kept.contains_key(&job.key) {
                continue;
            }
            // A pair's or a crop's parts each as the still itself (code
            // review 4: a pair's right part was never asked).
            if !may(&job) || job.compose.iter().flat_map(Compose::inputs).any(|p| !may(p)) {
                self.ahead_passed.insert(job.key);
                continue;
            }
            self.queue_parts(&job, true);
            self.jobs.push_back(job);
            return true;
        }
        false
    }

    /// What was being drawn ahead put back at the front of the list
    /// (drawing ahead stopped, or a screen asks for its own).
    fn park_ahead(&mut self) {
        let parked: Vec<Job> = self.jobs.iter().filter(|j| j.ahead && !j.part).cloned().collect();
        self.jobs.retain(|j| !j.ahead);
        for job in parked.into_iter().rev() {
            self.ahead.push_front(job);
        }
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
        if job.part {
            self.keep(job.key, t);
            return Vec::new();
        }
        if job.ahead {
            // Drawn ahead: kept for the screen that asks for it, the
            // first to go while none has.
            AHEAD_DRAWN.with(|n| n.set(n.get() + 1));
            self.ahead_drawn.push(job.key.clone());
            self.keep(job.key, t);
            return Vec::new();
        }
        let mut ready = vec![(job.source.clone(), t.clone())];
        self.jobs.retain(|j| {
            let same = j.key == job.key;
            if same {
                ready.push((j.source.clone(), t.clone()));
            }
            !same
        });
        let set = self.drawn.as_ref().map(Rc::downgrade);
        for (source, _) in &ready {
            self.given.insert(source.clone(), (job.key.clone(), set.clone()));
        }
        self.keep(job.key, t);
        self.tell(&ready);
        ready
    }

    /// The most bytes of stills to keep ([`kept_bytes`]): past it, those
    /// shown longest ago go, never one on screen.
    pub fn set_budget(&mut self, bytes: u64) {
        if bytes != self.budget {
            self.budget = bytes;
            self.trim();
        }
    }

    /// The stills kept, their bytes, and the sources the painter holds
    /// one of them for.
    pub fn held(&self) -> (usize, u64, usize) {
        (self.kept.len(), self.bytes, self.given.len())
    }

    /// The sources whose pictures went since this was last asked: the
    /// shell's painter lets them go (`Painter::set_external_image` with
    /// none).
    pub fn take_released(&mut self) -> Vec<String> {
        std::mem::take(&mut self.released)
    }

    /// `key` shown now: the last to go.
    fn touch(&mut self, key: &str) {
        self.ahead_drawn.retain(|k| k != key);
        if let Some(i) = self.order.iter().position(|k| k == key) {
            let k = self.order.remove(i).expect("found");
            self.order.push_back(k);
        }
    }

    fn keep(&mut self, key: String, t: T) {
        self.bytes += t.bytes();
        if let Some(old) = self.kept.insert(key.clone(), t) {
            self.bytes -= old.bytes();
        }
        self.order.retain(|k| *k != key);
        self.order.push_back(key);
        self.trim();
    }

    /// Lets go of the stills past the budget, those shown longest ago
    /// first, never one on screen; the sources showing them released.
    fn trim(&mut self) {
        while self.bytes > self.budget || self.order.len() > KEPT {
            // Those drawn ahead and never shown first, the last drawn
            // first (the furthest down the list); the budget then full of
            // them, drawing ahead stops.
            let key = match self.ahead_drawn.iter().rposition(|k| !self.shown_keys.contains(k)) {
                Some(i) => {
                    self.ahead_full = true;
                    self.ahead_drawn.remove(i)
                }
                None => {
                    let Some(i) = self.order.iter().position(|k| !self.shown_keys.contains(k)) else {
                        break;
                    };
                    self.order[i].clone()
                }
            };
            self.order.retain(|k| *k != key);
            self.let_go(&key);
        }
    }

    /// `key`'s still gone: its bytes, and the painter's hold of it for
    /// every source showing it that is not asked for now (one asked for
    /// now shows it until its new picture comes).
    fn let_go(&mut self, key: &str) {
        self.drop_kept(key);
        let gone: Vec<String> = self
            .given
            .iter()
            .filter(|(source, (k, _))| k == key && !self.shown_sources.contains(*source))
            .map(|(source, _)| source.clone())
            .collect();
        for source in gone {
            if let Some((_, Some(set))) = self.given.remove(&source)
                && let Some(set) = set.upgrade()
            {
                set.borrow_mut().remove(&source);
            }
            self.released.push(source);
        }
    }

    /// The stills the next job is made from, where it is made from
    /// others and they are drawn; one gone meanwhile is asked for again
    /// first.
    fn inputs_of_next(&mut self) -> Option<Option<Vec<T>>> {
        let compose = self.jobs.front()?.compose.clone()?;
        let inputs = compose.inputs();
        let kept: Option<Vec<T>> = inputs.iter().map(|j| self.kept.get(&j.key).cloned()).collect();
        if kept.is_none() {
            for j in inputs.iter().rev() {
                if !self.kept.contains_key(&j.key) {
                    self.jobs.push_front(j.clone());
                }
            }
        }
        Some(kept)
    }

    /// Forgets the still drawn as `key` shows: asked for again, it is
    /// drawn again (a stand-in's, round LT).
    fn forget(&mut self, key: &str) {
        self.drop_kept(key);
        self.order.retain(|k| k != key);
    }

    /// `key`'s still dropped: its bytes, and its place among those drawn
    /// ahead.
    fn drop_kept(&mut self, key: &str) {
        self.ahead_drawn.retain(|k| k != key);
        if let Some(t) = self.kept.remove(key) {
            self.bytes -= t.bytes();
        }
    }

    fn tell(&self, ready: &[(String, T)]) {
        if let Some(d) = &self.drawn {
            d.borrow_mut().extend(ready.iter().map(|(s, _)| s.clone()));
        }
    }
}

/// A chooser's tiles' sources (`ddi_ui::screens::chooser`): only their
/// opening asks the providers for the pictures' emotes, never a card's
/// (`card-still/`).
const CHOOSER_STILL: &str = "chooser-still/";

/// Whether `still` shows a room's chat (its scene's, where its settings
/// show one).
fn shows_chat(still: &ddi_ui::screens::chooser::Still) -> bool {
    still.subject.scene().is_some_and(|s| s.chat)
        && still.settings.twitch_chat != ddi_chat::Level::Off
}

/// What a still is drawn from: its options, its skin and the key the
/// cache knows it by.
/// A still another is made from ([`Compose`]): never live, its source
/// its key, kept and never given to the painter.
fn part_job(mut still: ddi_ui::screens::chooser::Still) -> Job {
    still.live = false;
    let mut job = job_of(&still);
    job.source = job.key.clone();
    job.part = true;
    job
}

/// `still`'s job made by `compose` from its parts, `first` the one it
/// takes the rest of what it is from, `key` what it is kept by.
fn made_from(still: &ddi_ui::screens::chooser::Still, first: Job, key: String, compose: Compose) -> Job {
    let mut job = first;
    job.source = still.source.clone();
    job.part = false;
    job.size = still.size;
    job.key = key;
    job.compose = Some(compose);
    job
}

fn job_of(still: &ddi_ui::screens::chooser::Still) -> Job {
    #[cfg(test)]
    tests::JOBS_MADE.set(tests::JOBS_MADE.get() + 1);
    if let Some(beside) = &still.beside {
        // A pair: each part a still of its own at its share of the width
        // (halves, or unequal: round PN, `StillPicture::pair_sharing`), as
        // tall as the picture less a row left clear under them (round
        // PN's follow-up, `StillPicture::pair_above`).
        let [[left, tall], [right, _]] = still.parts();
        let part = |s: &ddi_ui::screens::chooser::Still, width: u32| {
            let mut s = s.clone();
            s.beside = None;
            s.size = [width, tall];
            part_job(s)
        };
        let (a, b) = (part(still, left), part(beside, right));
        let key = format!("pair|{}|{}|{:?}", a.key, b.key, still.size);
        return made_from(still, a.clone(), key, Compose::Pair(Box::new([a, b])));
    }
    if let Some(crop) = still.subject.scene().and_then(|s| s.part) {
        // A part of a screen (round PX-I): the whole screen a still of
        // its own as large as makes the part this picture's size.
        let [l, t, r, b] = crop;
        let [w, h] = still.size;
        let mut s = still.clone();
        if let Some(scene) = s.subject.scene_mut() {
            scene.part = None;
        }
        s.size = [
            (w as f32 / (r - l).max(0.05)).round().max(1.0) as u32,
            (h as f32 / (b - t).max(0.05)).round().max(1.0) as u32,
        ];
        let whole = part_job(s);
        let key = format!("crop|{}|{crop:?}|{:?}", whole.key, still.size);
        return made_from(still, whole.clone(), key, Compose::Crop(crop, Box::new(whole)));
    }
    let mut options = FieldPreviewOptions {
        still: true,
        ..crate::field_preview_options(&still.settings)
    };
    // A scene on a layout of its own (an Onigiri lane): its rules and its
    // skin readied for that layout.
    let scene = still.subject.scene();
    if let Some(layout) = scene.and_then(|s| s.layout.as_ref()) {
        let mut settings = still.settings.clone();
        settings.style = layout.clone();
        options = FieldPreviewOptions {
            still: true,
            ..crate::field_preview_options(&settings)
        };
    }
    let mut want = crate::field_preview_skin(&still.settings, &options);
    // A Battle stage's scene with shocks: its skin readied for them (round
    // PX-H; a stage without, the skin every other picture has, no second
    // load of it).
    want.shocks = scene
        .and_then(|s| s.battle.as_ref())
        .is_some_and(|b| !b.attacks.is_empty());
    let look = || {
        (
            still.settings.generated_background.look(),
            still.settings.generated_palette,
        )
    };
    let hand = scene
        .and_then(|s| s.hand)
        .map(|place| (place, still.settings.hand_frame()));
    let over = scene
        .filter(|s| s.backdrop == SceneBackdrop::Generated)
        .map(|_| look());
    let touch = scene
        .filter(|s| s.touch)
        .map(|_| ddi_ui::touch_controls::Choice {
            style: still.settings.touch_controls,
            hand: still.settings.touch_hand,
            size: still.settings.touch_size,
        });
    let chat = scene
        .filter(|s| s.chat)
        .and_then(|_| crate::chat_scene::config(&still.settings))
        .map(|c| (c, still.settings.reduced_motion.in_effect()));
    let chat_key = chat.as_ref().map(|(c, r)| crate::chat_scene::key(c, *r));
    let reduced = still.settings.reduced_motion.in_effect();
    let draws = match &still.subject {
        Subject::Field => Draws::Field,
        Subject::Phrase(p) => Draws::Phrase(p.clone()),
        Subject::Generated => {
            let (look, palette) = look();
            Draws::Generated(look, palette)
        }
        Subject::Scene(s) => Draws::Scene(s.clone()),
    };
    let key = match &draws {
        Draws::Generated(look, palette) => {
            format!("generated|{:?}|{:?}", (look, palette), still.size)
        }
        _ => format!(
            "{options:?}|{want:?}|{:?}|{:?}|{:?}|{hand:?}|{over:?}|{touch:?}|{chat_key:?}|{}|{}|skin {}",
            still.size,
            still.subject.phrase(),
            scene,
            reduced && scene.is_some_and(|s| s.battle.is_some()),
            words_key(scene.is_some_and(scene_words) || chat.is_some()),
            skin_change(want.key.as_deref()),
        ),
    };
    Job {
        source: still.source.clone(),
        key,
        options,
        want,
        size: still.size,
        draws,
        hand,
        over,
        touch,
        compose: None,
        part: false,
        ahead: false,
        chat,
        reduced,
    }
}

/// What the painter is given, each a source's texture.
fn given(drawn: Vec<(String, wgpu::Texture)>) -> Vec<(String, Option<wgpu::Texture>)> {
    drawn.into_iter().map(|(s, t)| (s, Some(t))).collect()
}

/// What a still's words are drawn in, for its key (round PL): every
/// field's judgments in the words the player chose for them (the
/// renderer's `shown_names` reads `ddi_l10n::judgments` as a play's HUD
/// does), and where it draws words of the game's own (`words`: a Battle
/// stage's names, Out, its lines and policy, a lyric, a room's chat) the
/// language and level they are worded in, and the faces their text takes.
fn words_key(words: bool) -> String {
    let judgments = ddi_l10n::judgments::language().map_or("", |l| l.tag);
    if words {
        format!(
            "judgments {judgments}|words {} {}",
            ddi_l10n::current().tag,
            if ddi_l10n::advanced() { "advanced" } else { "basic" }
        )
    } else {
        format!("judgments {judgments}")
    }
}

thread_local! {
    /// How many times each skin was replaced this session
    /// ([`skin_changed`]), and how many times any was.
    static SKIN_CHANGES: RefCell<(HashMap<String, u32>, u32)> = RefCell::new((HashMap::new(), 0));
}

/// Tells the stills that the skin `key` was replaced under the same key
/// (an imported skin imported again, or deleted): the stills drawn with
/// it are never shown again (their keys name the skin's changes), and a
/// preview showing it reads it again ([`Stills::step`]).
pub fn skin_changed(key: &str) {
    SKIN_CHANGES.with_borrow_mut(|(each, all)| {
        *each.entry(key.to_string()).or_default() += 1;
        *all += 1;
    });
}

/// How many times the skin `key` was replaced this session.
fn skin_change(key: Option<&str>) -> u32 {
    key.map_or(0, |k| SKIN_CHANGES.with_borrow(|(each, _)| each.get(k).copied().unwrap_or(0)))
}

/// How many times any skin was replaced this session.
fn skin_changes() -> u32 {
    SKIN_CHANGES.with_borrow(|(_, all)| *all)
}

/// What the list drawn ahead is made from beyond
/// `ddi_ui::screens::options::ahead::key` (code review 4): the skins
/// replaced and the emotes there, which its stills' keys say, and what
/// the system says of reduced motion, which Reduced motion's tiles draw.
/// A shell mixes it into the list's key, so the list is made again rather
/// than drawn under keys nothing asks for.
pub fn ahead_inputs(system: &ddi_ui::screens::options_model::SystemMotion) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    skin_changes().hash(&mut h);
    crate::picture_emotes::version().hash(&mut h);
    format!("{system:?}").hash(&mut h);
    h.finish()
}

/// A still's texture `size` big (within the device's largest) of
/// `format`.
fn still_texture(
    device: &wgpu::Device,
    label: &str,
    size: [u32; 2],
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    let limit = device.limits().max_texture_dimension_2d;
    ddi_render::gpu::texture_2d(device, label, size.map(|v| v.clamp(1, limit)), format, 1, usage, &[])
}

/// What a pair's and a part's pictures are drawn and copied as.
const COPIED: wgpu::TextureUsages = wgpu::TextureUsages::RENDER_ATTACHMENT
    .union(wgpu::TextureUsages::TEXTURE_BINDING)
    .union(wgpu::TextureUsages::COPY_SRC)
    .union(wgpu::TextureUsages::COPY_DST);

/// A pair's picture `size` big (round PX-G): `a` at its left, `b` at
/// its right, clear between.
fn pair_texture(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    size: [u32; 2],
    a: &wgpu::Texture,
    b: &wgpu::Texture,
) -> wgpu::Texture {
    let t = still_texture(device, "ddi-chooser-pair", size, a.format(), COPIED);
    let view = t.create_view(&wgpu::TextureViewDescriptor::default());
    drop(encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("ddi-chooser-pair-clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    }));
    for (part, x) in [(a, 0), (b, t.width().saturating_sub(b.width()))] {
        if part.format() == t.format() {
            ddi_render::gpu::copy_texels(encoder, (part, [0, 0]), (&t, [x, 0]), [part.width(), part.height()]);
        }
    }
    t
}

/// A picture `size` big cut from `whole` (round PX-I, `Scene::part`):
/// the part `crop` names (shares of it: left, top, right, bottom), texel
/// for texel.
fn crop_texture(
    device: &wgpu::Device,
    encoder: &mut wgpu::CommandEncoder,
    size: [u32; 2],
    [l, t, ..]: [f32; 4],
    whole: &wgpu::Texture,
) -> wgpu::Texture {
    let out = still_texture(device, "ddi-chooser-part", size, whole.format(), COPIED);
    let x = ((l * whole.width() as f32).round() as u32).min(whole.width().saturating_sub(1));
    let y = ((t * whole.height() as f32).round() as u32).min(whole.height().saturating_sub(1));
    ddi_render::gpu::copy_texels(encoder, (whole, [x, y]), (&out, [0, 0]), [out.width(), out.height()]);
    out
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

/// What the stills draw on that the shell makes or reads off the frame
/// (the Generated background's tiles' music, the scenes' song picture):
/// asked of the shell once, in, or not to be had (the looks then run on
/// the beat alone; the scenes show the dusk sky).
enum FromShell<T> {
    Unasked,
    Asked,
    Ready(Rc<T>),
    Failed,
}

impl<T> FromShell<T> {
    /// Asked for now where `wants` and never asked before: whether it is.
    fn ask(&mut self, wants: impl FnOnce() -> bool) -> bool {
        if !matches!(self, FromShell::Unasked) || !wants() {
            return false;
        }
        *self = FromShell::Asked;
        true
    }

    /// In (`None`: not to be had).
    fn set(&mut self, got: Option<Rc<T>>) {
        *self = match got {
            Some(t) => FromShell::Ready(t),
            None => FromShell::Failed,
        };
    }

    /// In, or given up.
    fn got(&self) -> Option<Option<Rc<T>>> {
        match self {
            FromShell::Ready(t) => Some(Some(t.clone())),
            FromShell::Failed => Some(None),
            FromShell::Unasked | FromShell::Asked => None,
        }
    }
}

/// A bundled song's own background picture, for the scenes' backdrops
/// (round PX-C, [`SceneBackdrop::Song`] and [`SceneBackdrop::Generated`]):
/// read by each shell off the frame (the song [`ChooserMusic`] is made
/// from), its size and how it is copied to a texture.
pub struct ScenePicture {
    pub size: [u32; 2],
    pub write: PictureWrite,
}

/// How a [`ScenePicture`] is copied to its texture.
pub type PictureWrite = Box<dyn Fn(&wgpu::Queue, &wgpu::Texture)>;


/// Frames a second of the scenes' movie ([`SceneBackdrop::Movie`]).
const MOVIE_FPS: f64 = 24.0;

/// The scenes' movie's frames made so far (each made once, when first
/// shown: `ddi_render::field_preview::mock_movie`), kept for the session.
#[derive(Default)]
struct MovieFrames {
    frames: HashMap<u32, Rc<Vec<u8>>>,
}

impl MovieFrames {
    /// The frame `t` seconds in, round the loop.
    fn at(&mut self, t: f64) -> Rc<Vec<u8>> {
        let lap = ddi_render::field_preview::MOCK_MOVIE_LOOP;
        let n = (lap * MOVIE_FPS).round() as u32;
        let i = ((t.rem_euclid(lap) * MOVIE_FPS) as u32).min(n - 1);
        self.frames
            .entry(i)
            .or_insert_with(|| Rc::new(ddi_render::field_preview::mock_movie(f64::from(i) / MOVIE_FPS)))
            .clone()
    }
}

/// What the scenes' backdrops are drawn from (round PX-C): the song's
/// picture, its music, the generative pass and the movie's frames.
struct Backdrops<'a> {
    picture: Option<Option<Rc<ScenePicture>>>,
    music: Option<Option<Rc<ChooserMusic>>>,
    generative: &'a mut Option<GenerativePipeline>,
    movie: &'a mut MovieFrames,
}

/// The texture a scene's generated backdrop is drawn into.
const GENERATED_BACKDROP: [u32; 2] = [640, 360];

/// `job`'s scene's backdrop put on `preview` (`clock` as for
/// [`draw_scene_job`]): `None` while what it is drawn from is not in.
fn set_backdrop(
    preview: &mut FieldPreview,
    from: &mut Backdrops,
    (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
    job: &Job,
    scene: &Scene,
    clock: Option<f64>,
) -> Option<()> {
    use ddi_render::Backdrop;
    // The song's picture, on this preview's renderer once it is in (the
    // dusk sky kept where there is none to be had).
    let song = |preview: &mut FieldPreview, picture: &Option<Rc<ScenePicture>>| {
        picture.as_ref().map(|p| {
            preview
                .scene_background("song", |r| {
                    let id = r.add_background_image(device, p.size, |t| (p.write)(queue, t));
                    (id, None)
                })
                .0
        })
    };
    let backdrop = match scene.backdrop {
        SceneBackdrop::Sky => None,
        SceneBackdrop::Song => {
            let picture = from.picture.clone()?;
            song(preview, &picture).map(Backdrop::image)
        }
        SceneBackdrop::Generated => {
            let picture = from.picture.clone()?;
            let music = from.music.clone()?;
            let picture = song(preview, &picture);
            let (look, palette) = job.over.unwrap_or((Look::Field, Palette::default()));
            let (id, texture) = preview.scene_background("generated", |r| {
                let [w, h] = GENERATED_BACKDROP;
                let texture = r.create_generated_texture(device, w, h);
                (r.add_generated(device, &texture), Some(texture))
            });
            let view = texture?.create_view(&wgpu::TextureViewDescriptor::default());
            // As a play draws it: over the song's picture, at the play's
            // light, a moment of the music (its loudest for a still).
            let t = match (&music, clock) {
                (Some(m), Some(c)) => m.looped(c),
                (Some(m), None) => m.moment,
                (None, c) => c.unwrap_or(0.0),
            };
            let signals = match &music {
                Some(m) => m.signals(t),
                None => Signals::beat_only(t, t * 2.0),
            };
            let pipeline = from
                .generative
                .get_or_insert_with(|| GenerativePipeline::new(device, queue));
            let renderer = preview.renderer_mut();
            pipeline.set_picture(device, picture.and_then(|p| renderer.background_picture(p)));
            let brightness = job.options.background;
            let frame = ddi_render::generative::Frame {
                look,
                palette,
                signals: &signals,
                light: crate::generative::light(brightness),
                picture: pipeline.has_picture(),
                picture_brightness: brightness,
            };
            pipeline.draw(queue, encoder, &view, GENERATED_BACKDROP, &frame);
            renderer.background_texture_changed();
            Some(Backdrop::image(id))
        }
        SceneBackdrop::Movie => {
            let [w, h] = ddi_render::field_preview::MOCK_MOVIE;
            let (id, _) = preview.scene_background("movie", |r| (r.add_video(device, w, h), None));
            // A still shows the movie a second in.
            let planes = from.movie.at(clock.unwrap_or(1.0));
            preview
                .renderer_mut()
                .set_video_frame(device, queue, id, w, h, &planes, true, true);
            Some(Backdrop::image(id))
        }
    };
    preview.set_scene_backdrop(backdrop);
    Some(())
}

/// A generated tile's texture of `size` (the generative pass's format,
/// shown by the painter).
fn generated_texture(device: &wgpu::Device, size: [u32; 2]) -> wgpu::Texture {
    still_texture(
        device,
        "ddi-chooser-generated",
        size,
        ddi_render::generative::FORMAT,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
    )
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

/// A preview for the stills or a live tile, made on the heap in a frame of
/// its own: its 34 KB never on [`Stills::step`]'s, which a scene's hand
/// is prepared under on the window's thread, whose stack is 1 MiB on
/// Windows (round FU).
#[inline(never)]
fn boxed_preview(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    float: Option<wgpu::TextureFormat>,
) -> Box<FieldPreview> {
    Box::new(FieldPreview::new(device, queue, float, &[ddi_render::HUD_FONT]))
}

/// A preview to be made a part a frame ([`boxed_preview`]'s, on a frame
/// of its own the same way).
#[inline(never)]
fn preview_building(float: Option<wgpu::TextureFormat>) -> Box<FieldPreviewBuild> {
    Box::new(FieldPreview::building(float, &[ddi_render::HUD_FONT]))
}

/// What [`preview_building`] began, finished on a frame of its own.
#[inline(never)]
fn preview_built(building: Box<FieldPreviewBuild>, device: &wgpu::Device, queue: &wgpu::Queue) -> Box<FieldPreview> {
    Box::new(building.finish(device, queue))
}

/// A live tile: what it draws, its preview and its skin, and the texture
/// generation given to the painter.
struct Live<L> {
    job: Job,
    preview: Option<Box<FieldPreview>>,
    skin: SkinSlot<L>,
    registered: Option<u64>,
    /// A generated tile's texture and the chooser's clock at its first
    /// frame (it runs on from its still's moment).
    generated: Option<wgpu::Texture>,
    since: Option<f64>,
    /// Its scene's dancing hand drawn (round PX-C).
    hand: HandDraw,
    /// Its skin being put on its preview (round PX-C).
    staging: Option<Staging>,
    /// Its scene's touch controls' lights (round PX-G): each lit a moment
    /// after its press, as a play's.
    touch: crate::touch_controls::TouchView,
    /// Its scene's chat played on (round PX-H), and the chooser's clock
    /// its chat counts from (round PX-M).
    chat: Option<crate::chat_scene::SceneChat>,
    chat_since: Option<f64>,
    /// The job whose picture its preview holds the scene's state of
    /// (`None`: another's, or a preview just taken): forgotten once,
    /// as it starts drawing this one ([`FieldPreview::forget_scene`]).
    shows: Option<String>,
    /// Its Battle stage's opponents' play, kept for its job.
    others: crate::battle_scene::Others,
}

/// How soon after a chooser's first live chat another tile's chat begins
/// on the same clock (seconds; round PX-M).
const CHAT_TOGETHER: f64 = 1.0;

/// The stills' preview, its skin and their queue; the live tiles.
pub struct Stills<L: SkinLoad> {
    /// Each preview on the heap (34 KB): they are made, taken and given
    /// back on the window's thread, whose stack is 1 MiB on Windows
    /// (round FU).
    preview: Option<Box<FieldPreview>>,
    /// The preview being made a part a frame for drawing ahead (round FU:
    /// at once, Firefox's WebGL2 took 80 to 90 ms over it).
    building: Option<Box<FieldPreviewBuild>>,
    skin: SkinSlot<L>,
    pub queue: Queue<wgpu::Texture>,
    live: Vec<Live<L>>,
    spare: Vec<Box<FieldPreview>>,
    /// Previews given back whose skins are still to be let go (their
    /// textures are large: Infinito's about 60 Mpx).
    to_empty: Vec<Box<FieldPreview>>,
    clock: Rc<std::cell::Cell<f64>>,
    /// The chooser's clock at its live tiles' first chat (round PX-M):
    /// the chats of tiles begun with it count from it.
    chat_since: Option<f64>,
    /// Made ahead at the next step (Options idles).
    warm: bool,
    /// The chooser whose stills these are, alive while it is
    /// ([`Wanted::owner`]).
    owner: std::rc::Weak<()>,
    /// The stills' preview's skin to be let go at the next step: no
    /// chooser wants a still (its textures are large; nothing should
    /// hold them through a play: review 2, finding 3).
    release: bool,
    /// The generated tiles' music (round CH5).
    music: FromShell<ChooserMusic>,
    /// What the stills and the live tiles draw their scenes with.
    passes: Passes,
    /// The stills' drawing of the scenes' dancing hand, and the host's
    /// clock its preparation keeps its share of a frame by
    /// ([`Stills::set_host_clock`]).
    hand: HandDraw,
    host_clock: Option<HostClock>,
    /// The scenes' backdrops' song picture (round PX-C).
    picture: FromShell<ScenePicture>,
    /// The stills' preview's skin being put on it (round PX-C).
    staging: Option<Staging>,
    /// The last stills asked for and the pictures' emotes' version they
    /// were asked under (round EM): asked again once it moves, so that a
    /// chat's still is drawn again once, by its key.
    last: Option<Wanted>,
    emotes_version: u64,
    /// Skins replaced this session as the stills last knew it
    /// ([`skin_changed`]).
    skin_changes: u32,
    /// Memory is tight here (a phone's browser): the smaller budget
    /// ([`KEPT_BYTES_SMALL`]).
    small: bool,
    /// Drawing ahead (round PL): whether the shell's gates are open this
    /// frame ([`Stills::set_ahead_open`]) and the frames' share of it.
    ahead_open: bool,
    share: AheadShare,
    /// Gameplay shows (round PA2, [`Stills::set_play`]).
    play: bool,
    /// Whether this frame's step draws the next still (code review 4:
    /// never a still drawn ahead the share has no credit for, the live
    /// tiles' frames going on), and what drawing it took on the host's
    /// clock (the live tiles' frames never charged to drawing ahead).
    still_step: bool,
    still_took: Option<f64>,
    /// The skin the stills' preview holds was readied for a still drawn
    /// ahead, no screen's still since (round PA3,
    /// [`Stills::let_go_once_listed`]).
    ahead_skin: bool,
    /// The list drawn ahead is all there (round S6A: a shell's frame
    /// makes a part of it, [`Stills::extend_ahead`]).
    ahead_complete: bool,
    /// Where the shell's music and picture come from
    /// ([`Stills::set_sources`]), and whether each is waited for.
    sources: Option<Sources>,
    music_wanted: bool,
    picture_wanted: bool,
}

/// Where a shell makes the Generated background's tiles' music
/// ([`ChooserMusic`]) and the scenes' song picture ([`ScenePicture`]),
/// each off the frame once a session: asked at each frame while
/// [`Stills::wants_music`] (or `wants_picture`) has said it is wanted,
/// `None` until it is made (`Some(None)`: none could be).
pub struct Sources {
    pub music: Box<dyn FnMut() -> Option<Option<Rc<ChooserMusic>>>>,
    pub picture: Box<dyn FnMut() -> Option<Option<ScenePicture>>>,
}

/// What the stills and the live tiles draw a scene's picture with, each
/// made with the first picture that wants it and kept for the session.
#[derive(Default)]
struct Passes {
    /// The generated backdrops' pass (round CH5) and the scenes' movie
    /// (round PX-C).
    generative: Option<GenerativePipeline>,
    movie: MovieFrames,
    /// The 2D pass a scene's lyrics are drawn over it by, made with the
    /// first ([`Stills::set_text`]'s rasterizer), and what makes the
    /// rasterizer.
    lyrics: Option<(Painter, DrawList)>,
    text: Option<TextMaker>,
    /// The shell said its text never comes ([`Text::Never`]): scenes are
    /// drawn without their words and chats.
    no_text: bool,
    /// The 2D pass scenes' touch controls are drawn over them by (round
    /// PX-G), made with the first, and the glyphs' atlas in it.
    touch: Option<TouchPass>,
    /// The scenes' dancing hand's loops prepared this session (round
    /// PX-C).
    hands: HandLoops,
    /// The 2D pass the scenes' chats draw with (round PX-H), made with
    /// the first.
    chat_painter: Option<Painter>,
}

impl Passes {
    /// `job`'s `scene` drawn on `preview` with what shows over it (its
    /// touch controls lit in `touch`, its lyrics and a stage's words):
    /// a still (`clock` `None`) or a live tile's frame on the chooser's
    /// clock, the same way. `chat` gives the chat it shows and that
    /// chat's clock once the picture waits for nothing more. Whether the
    /// picture is whole; `None` while it waits (its pictures' emotes, its
    /// text, its hand), a frame later.
    #[allow(clippy::too_many_arguments)]
    fn draw_scene<'c>(
        &mut self,
        preview: &mut FieldPreview,
        (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
        job: &Job,
        scene: &Scene,
        picture: Option<Option<Rc<ScenePicture>>>,
        music: Option<Option<Rc<ChooserMusic>>>,
        (hand, host): (&mut HandDraw, Option<&dyn Fn() -> f64>),
        touch: &mut crate::touch_controls::TouchView,
        others: &mut crate::battle_scene::Others,
        clock: Option<f64>,
        chat: impl FnOnce() -> Option<(&'c mut crate::chat_scene::SceneChat, Option<f64>)>,
    ) -> Option<bool> {
        // A chat's picture waits a few frames for the pictures' bundled
        // emotes (round EM: never the placeholders; a still is then
        // asked for again under their version).
        if job.chat.is_some() && crate::picture_emotes::settling() {
            return None;
        }
        // Its text first: a picture with words or a chat waits for the
        // shell's (none drawn without it is kept as that still), or is
        // drawn without them where it never comes (code review 3: it
        // waited for ever, every still behind it with it).
        if !ready_text(
            (&mut self.text, &mut self.no_text),
            (&mut self.chat_painter, &mut self.lyrics),
            (device, queue),
            job.chat.is_some(),
            scene_words(scene),
        ) {
            return None;
        }
        // Drawing ahead makes the touch controls' pass in a frame of its
        // own (round FU).
        if job.ahead && job.touch.is_some() && self.touch.is_none() {
            self.touch = Some(touch_pass(device, queue));
            AHEAD_MADE.set(Some("touch"));
            return None;
        }
        let chat = chat()
            .zip(self.chat_painter.as_mut())
            .map(|((c, at), p)| (c, p, at));
        let mut backdrops = Backdrops {
            picture,
            music,
            generative: &mut self.generative,
            movie: &mut self.movie,
        };
        let mut staged = None;
        let (whole, shown) = draw_scene_job(
            preview,
            (&mut self.hands, hand, host),
            &mut backdrops,
            (device, queue, encoder),
            job,
            scene,
            clock,
            (&mut staged, others),
            chat,
        )?;
        // A still is taken whole alone (a strip takes a frame a cell):
        // nothing more drawn over a part of it.
        if !whole && clock.is_none() {
            return Some(false);
        }
        if let Some(t) = preview.texture() {
            let t = t.clone();
            if let Some(shown) = shown {
                // A still's lights as they are at its moment: lit where
                // the lane is held.
                draw_touch(&mut self.touch, touch, shown, clock.unwrap_or(0.0), (device, queue, encoder), &t);
            }
            draw_lyrics(
                &mut self.lyrics,
                &*preview,
                scene,
                clock,
                (device, queue, encoder),
                &t,
                staged.as_ref(),
            );
        }
        Some(whole)
    }
}

/// A shell's clock, host seconds, that the hand's preparation is bounded
/// by ([`Stills::set_host_clock`]).
pub type HostClock = Rc<dyn Fn() -> f64>;

/// What makes the text a scene's lyrics, a stage's words and a chat are
/// drawn with (a shell's own: the browser's canvas, cosmic-text), asked
/// once for each painter that wants one.
pub type TextMaker = Box<dyn FnMut() -> Text>;

/// What a [`TextMaker`] gives.
pub enum Text {
    /// A rasterizer for the painter that asked.
    Ready(Box<dyn RunRasterizer>),
    /// Not yet (desktop's fonts still read on their thread): the picture
    /// waits a frame for it, as for its skin, and asks again; never read
    /// on the frame, never waited for.
    Later,
    /// Never (the web's canvas text refused): the pictures are drawn
    /// without their words and chats rather than wait for ever.
    Never,
}

impl<L: SkinLoad> Default for Stills<L> {
    fn default() -> Stills<L> {
        Stills {
            preview: None,
            building: None,
            skin: SkinSlot::default(),
            queue: Queue::default(),
            live: Vec::new(),
            spare: Vec::new(),
            to_empty: Vec::new(),
            clock: Rc::default(),
            chat_since: None,
            warm: false,
            owner: std::rc::Weak::new(),
            release: false,
            music: FromShell::Unasked,
            passes: Passes::default(),
            hand: HandDraw::default(),
            host_clock: None,
            picture: FromShell::Unasked,
            staging: None,
            last: None,
            emotes_version: 0,
            skin_changes: 0,
            small: false,
            ahead_open: false,
            play: false,
            share: AheadShare::default(),
            still_step: true,
            still_took: None,
            ahead_skin: false,
            ahead_complete: true,
            sources: None,
            music_wanted: false,
            picture_wanted: false,
        }
    }
}

impl<L: SkinLoad> Stills<L> {
    /// What makes the text scenes' lyrics are drawn with (each shell's,
    /// told once).
    pub fn set_text(&mut self, make: TextMaker) {
        self.passes.text = Some(make);
    }

    /// Where the music and the picture the tiles want come from (each
    /// shell's, told once): each frame ([`Stills::frame`]) hands them
    /// over once they are in.
    pub fn set_sources(&mut self, sources: Sources) {
        self.sources = Some(sources);
    }

    /// The music and the picture wanted since, handed over once their
    /// [`Sources`] have them.
    fn follow_sources(&mut self) {
        let Some(mut sources) = self.sources.take() else {
            return;
        };
        self.music_wanted |= self.wants_music();
        if self.music_wanted
            && let Some(music) = (sources.music)()
        {
            self.set_music(music);
            self.music_wanted = false;
        }
        self.picture_wanted |= self.wants_picture();
        if self.picture_wanted
            && let Some(picture) = (sources.picture)()
        {
            self.set_picture(picture);
            self.picture_wanted = false;
        }
        self.sources = Some(sources);
    }

    /// The host's clock (seconds) the scenes' hand prepares by, a slice
    /// of each frame (each shell's, told once; natively, without one, the
    /// process's own; on the web nothing of the hand is prepared until
    /// told).
    pub fn set_host_clock(&mut self, clock: HostClock) {
        self.host_clock = Some(clock);
    }

    /// The host's clock, where there is one.
    fn host_clock(&mut self) -> Option<HostClock> {
        #[cfg(not(target_arch = "wasm32"))]
        if self.host_clock.is_none() {
            let start = std::time::Instant::now();
            self.host_clock = Some(Rc::new(move || start.elapsed().as_secs_f64()));
        }
        self.host_clock.clone()
    }

    /// The scenes' hands' preparation so far (each loop's readiness,
    /// seconds spent and the most one frame took, why it failed), for
    /// the costs' measures and the debug state.
    pub fn hands_report(&self) -> Vec<(bool, f64, f64, Option<String>)> {
        self.passes.hands.report()
    }

    /// A chooser's stills ([`Queue::want`]) and live tiles (a request to
    /// warm alone changes nothing else): the load running given up when
    /// nothing is wanted any more, the live tiles no longer asked for
    /// let go.
    pub fn want(&mut self, wanted: &Wanted) -> Vec<(String, wgpu::Texture)> {
        if wanted.warms() {
            self.warm = true;
            return Vec::new();
        }
        self.owner = wanted.owner.clone();
        self.last = (!wanted.stills.is_empty()).then(|| wanted.clone());
        self.emotes_version = crate::picture_emotes::version();
        // The pictures' emotes (round EM): their fallback read for any
        // chat's picture, the providers asked only for a chooser's.
        let chats = wanted.stills.iter().filter(|s| shows_chat(s) && !wanted.kept_only());
        let mut any = false;
        let mut chooser = false;
        for s in chats {
            any = true;
            chooser |= s.source.starts_with(CHOOSER_STILL);
        }
        if any {
            crate::picture_emotes::want_fallback();
        }
        if chooser {
            crate::picture_emotes::open();
        }
        // Another chooser's set (or the same chooser's after a pick): the
        // live tiles kept are told to it again.
        let new_set = !self
            .queue
            .drawn
            .as_ref()
            .is_some_and(|d| Rc::ptr_eq(d, &wanted.drawn));
        if new_set {
            self.chat_since = None;
        }
        // Each still's job made once for all of what follows.
        let jobs: Vec<Job> = wanted.stills.iter().map(job_of).collect();
        let ready = self.queue.want_jobs(wanted, &jobs);
        // Only what is kept asked for (round PL): the skin left as it is.
        if !self.queue.pending() && !wanted.kept_only() {
            self.skin.cancel();
            // Every still there already: the stills' preview keeps its
            // skin only where these stills are drawn in it (Settings'
            // cards, round ST2: their skin kept for the next change), else
            // lets it go (the last chooser's tile's skin, which nothing
            // shows any more).
            if !self.skin_used_by(&wanted.stills, Some(&jobs)) {
                self.let_go_skin();
            }
        }
        self.clock = wanted.clock.clone();
        let asked: Vec<Job> = wanted
            .stills
            .iter()
            .zip(jobs)
            .filter(|(s, _)| s.live)
            .take(LIVE_MOST)
            .map(|(s, mut job)| {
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
                    hand: HandDraw::default(),
                    staging: None,
                    touch: Default::default(),
                    chat: None,
                    chat_since: None,
                    shows: None,
                    others: Default::default(),
                });
            }
        }
        self.live = kept;
        // Nothing wanted any more: the stills' preview lets its skin go
        // (its renderer kept for the next chooser).
        if wanted.stills.is_empty() {
            self.let_go_skin();
        }
        self.keep_asked_hands();
        ready
    }

    /// Gives up what the chooser had asked for once it is gone, however
    /// it went (its Back says so itself; a `surface` closing it or its
    /// page going do not): its stills not drawn, its live tiles stopped
    /// and their skins let go at the next step. Whether it did.
    pub fn tidy(&mut self) -> bool {
        let owed = self.queue.shown_pending() || !self.live.is_empty();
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
            || crate::picture_emotes::busy()
            || self.hands_preparing()
            || self.warm
            || !self.to_empty.is_empty()
            || self.release
    }

    /// Whether a scene's hand that a still being drawn or a live tile
    /// asks for is being prepared (code review 4: never one nothing asks
    /// for, nor one a still parked on the list drawn ahead would).
    fn hands_preparing(&self) -> bool {
        self.passes.hands.preparing()
            && self
                .passes
                .hands
                .preparing_any(&hand_scenes(self.queue.jobs.iter().chain(self.live.iter().map(|l| &l.job))))
    }

    /// The hands being prepared that nothing asks for let go (code review
    /// 4), whenever what is asked changes: the stills being drawn, the
    /// list drawn ahead, the live tiles.
    fn keep_asked_hands(&mut self) {
        let jobs = self.queue.jobs.iter().chain(self.queue.ahead.iter()).chain(self.live.iter().map(|l| &l.job));
        let named = hand_scenes(jobs);
        self.passes.hands.keep_named(&named);
    }

    /// Memory is tight here (a phone's browser, round PL): the stills
    /// kept to [`KEPT_BYTES_SMALL`].
    pub fn set_small(&mut self, small: bool) {
        self.small = small;
    }

    /// The stills kept, their bytes, and the sources the painter holds
    /// one of them for (round PL; the web's `__DDI_DEBUG.ui.stills`).
    pub fn held(&self) -> (usize, u64, usize) {
        self.queue.held()
    }

    /// The stills to draw ahead, in order (round PL,
    /// `ddi_ui::screens::options::ahead`): kept for the screens that ask
    /// for them, drawn one at a time while the shell says they may be
    /// ([`Stills::set_ahead_open`]). The list before replaced.
    pub fn set_ahead(&mut self, stills: &[ddi_ui::screens::chooser::Still]) {
        self.begin_ahead(stills, true);
    }

    /// [`Stills::set_ahead`] with the list's first part, the rest to come
    /// ([`Stills::extend_ahead`]) unless `complete`.
    pub fn begin_ahead(&mut self, stills: &[ddi_ui::screens::chooser::Still], complete: bool) {
        self.queue.set_ahead(stills.iter().map(job_of).collect());
        self.ahead_complete = complete;
        self.keep_asked_hands();
    }

    /// The list drawn ahead's next part put after what it has (its place
    /// on it, what was drawn and passed over kept), the list all there
    /// where `complete`. Until it is, drawing ahead wants frames (for the
    /// next part) and keeps the skin it readied.
    pub fn extend_ahead(&mut self, stills: &[ddi_ui::screens::chooser::Still], complete: bool) {
        self.queue.extend_ahead(stills.iter().map(job_of).collect());
        self.ahead_complete = complete;
        self.keep_asked_hands();
    }

    /// Whether stills may be drawn ahead this frame (the shell's gates:
    /// the screens at rest and idle, no play, its prompt or its loading,
    /// no room's stage due, the window or the page seen, the switch on).
    /// Shut, what was being drawn ahead is put back, its skin's load and
    /// its hand's preparation let go: nothing goes on behind a play.
    pub fn set_ahead_open(&mut self, open: bool) {
        if self.ahead_open && !open {
            let busy = self.queue.jobs.iter().any(|j| j.ahead);
            self.queue.park_ahead();
            if busy {
                if !self.skin.ready() {
                    self.skin.cancel();
                    self.staging = None;
                }
                self.passes.hands.drop_unready();
            }
        }
        if !open {
            self.share.close();
        }
        self.ahead_open = open;
    }

    /// Whether gameplay shows (round PA2: a play, its prompt, its loading
    /// and countdown, a watched stage, a replay, a calibration's test, a
    /// playtest, a recording). As it begins, drawing ahead is shut and the
    /// stills' preview lets go of the skin it holds or reads, ready or
    /// not, unless a screen's own stills or live tiles are drawn with it
    /// (the prompt's choosers): a play holds no skin drawing ahead
    /// readied. The stills drawn are kept; after the play drawing ahead
    /// goes on where it stopped, reading that skin again.
    pub fn set_play(&mut self, play: bool) {
        if play && !self.play {
            self.set_ahead_open(false);
            if !self.queue.shown_pending() && self.live.is_empty() {
                self.let_go_skin();
                self.passes.hands.drop_unready();
            }
        }
        self.play = play;
    }

    /// Once drawing ahead has nothing left on its list (round PA3, the
    /// maintainer's decision of 2026-12-10): the stills' preview lets go
    /// of the skin it readied for it, so that a screen at rest holds one
    /// copy (the field preview's, or a play's), the stills drawn kept.
    /// Never a skin a screen uses: a still a screen asked for waiting to
    /// be drawn (the prompt's choosers too), a chooser's live tiles, or
    /// the stills the screens ask for now drawn with it (Settings' cards,
    /// whose skin is kept for their next change). A list made again later
    /// (a setting, the language, the level, a skin replaced) reads the
    /// skin it needs again.
    fn let_go_once_listed(&mut self) {
        if !self.ahead_skin || !self.ahead_complete {
            return;
        }
        let listed = !self.queue.ahead_any() && !self.queue.jobs.iter().any(|j| j.ahead);
        if !listed || self.queue.shown_pending() || !self.live.is_empty() || !self.skin_kept() {
            return;
        }
        self.ahead_skin = false;
        let used = self.last.as_ref().is_some_and(|last| self.skin_used_by(&last.stills, None));
        if !used {
            self.let_go_skin();
        }
    }

    /// The stills' preview lets go of its skin, however it goes: the
    /// slot emptied (its load given up), what was being put on the
    /// preview given up, and the skin it shows taken off at the next
    /// step.
    fn let_go_skin(&mut self) {
        self.skin = SkinSlot::default();
        self.staging = None;
        self.release = self.preview.as_ref().is_some_and(|p| p.noteskin().is_some());
    }

    /// Whether the skin the stills' preview shows is the one any of
    /// `stills` is drawn with (a generated background's draws none;
    /// `jobs` their jobs, where made already).
    fn skin_used_by(&self, stills: &[ddi_ui::screens::chooser::Still], jobs: Option<&[Job]>) -> bool {
        let Some((shown, _)) = self.skin.shown() else {
            return false;
        };
        stills.iter().enumerate().any(|(i, s)| {
            !s.subject.is_generated()
                && match jobs {
                    Some(jobs) => jobs[i].want == *shown,
                    None => job_of(s).want == *shown,
                }
        })
    }

    /// Whether the stills' preview holds a skin or reads one (shown,
    /// loading or being put on it): what a play must not keep beside its
    /// own (round PA2).
    pub fn skin_kept(&self) -> bool {
        self.skin.shown().is_some() || self.skin.loading() || self.staging.is_some()
    }

    /// Stills left to draw ahead.
    pub fn ahead_left(&self) -> usize {
        self.queue.ahead_left()
    }

    /// TESTS AND DEBUG VIEWS: where `still` stands (round PL): kept, or
    /// passed over while drawing ahead (what it shows not here), or not
    /// (yet).
    pub fn ahead_state(&self, still: &ddi_ui::screens::chooser::Still) -> AheadState {
        let key = job_of(still).key;
        if self.queue.kept.contains_key(&key) {
            AheadState::Kept
        } else if self.queue.ahead_passed.contains(&key) {
            AheadState::Passed
        } else {
            AheadState::Waiting
        }
    }

    /// Whether drawing ahead wants frames now: open, with stills left or
    /// its list not all there (shut, or done, it asks for none).
    pub fn ahead_wants_frames(&self) -> bool {
        self.ahead_open && (!self.ahead_complete || self.queue.ahead_any())
    }

    /// The next still to draw ahead taken where the frame's share has
    /// credit and no screen's still waits: whether one is being drawn.
    /// One that would ask for what is not here yet (the music a generated
    /// background is drawn on, the song's picture a scene shows: read or
    /// fetched for a chooser that shows them, never for one not opened) is
    /// passed over. The skin the stills' preview holds stays on it until
    /// the still's own is put on, which finds its textures there where
    /// they are the same (`Renderer::install_noteskin`).
    fn take_ahead(&mut self) -> bool {
        if !self.ahead_open {
            return false;
        }
        let now = self.host_clock().map(|c| c());
        self.share.earn(now);
        if self.queue.shown_pending() {
            return false;
        }
        if self.queue.jobs.iter().any(|j| j.ahead) {
            return self.share.may_spend();
        }
        if !self.share.may_spend() {
            return false;
        }
        let (music, picture) = (self.music().is_some(), self.picture().is_some());
        let may = |j: &Job| (music || !j.wants_music()) && (picture || !j.wants_picture());
        self.queue.pull_ahead(may)
    }

    /// This frame's turn of drawing ahead (round PL; code review 4): a
    /// still to draw ahead taken where the share has credit, the skin let
    /// go once the list is drawn; whether the still step runs. It never
    /// does for a still drawn ahead the share has no credit for, a
    /// chooser's live tiles showing or not (their frames go on).
    fn ahead_turn(&mut self) -> bool {
        let ahead = self.take_ahead();
        self.let_go_once_listed();
        let waits = !ahead && !self.queue.shown_pending() && self.queue.jobs.iter().any(|j| j.ahead);
        !waits
    }

    /// Whether stills a screen asked for wait to be drawn (not the live
    /// tiles, nor those drawn ahead, round PL).
    pub fn stills_waiting(&self) -> bool {
        self.queue.shown_pending()
    }

    /// How many tiles are live.
    pub fn live(&self) -> usize {
        self.live.len()
    }

    /// How many live tiles keep a chat (what a test counts).
    pub fn live_chats(&self) -> usize {
        self.live.iter().filter(|l| l.chat.is_some()).count()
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
    /// was never asked for: `true` once, the shell's [`Sources`] then
    /// making it off the frame ([`MusicExcerpt`]), handed over
    /// ([`Stills::set_music`]) once in (one it made before at once).
    fn wants_music(&mut self) -> bool {
        let (jobs, live) = (&self.queue.jobs, &self.live);
        self.music
            .ask(|| jobs.iter().any(Job::wants_music) || live.iter().any(|l| l.job.wants_music()))
    }

    /// Whether a scene's backdrop wants the song's picture and it was
    /// never asked for: `true` once, the shell's [`Sources`] then reading
    /// it off the frame, handed over ([`Stills::set_picture`]) once in.
    fn wants_picture(&mut self) -> bool {
        let (jobs, live) = (&self.queue.jobs, &self.live);
        self.picture
            .ask(|| jobs.iter().any(Job::wants_picture) || live.iter().any(|l| l.job.wants_picture()))
    }

    /// The song's picture the scenes' backdrops show (`None`: none to be
    /// had: the dusk sky then).
    fn set_picture(&mut self, picture: Option<ScenePicture>) {
        self.picture.set(picture.map(Rc::new));
    }

    /// The song's picture in, or given up.
    fn picture(&self) -> Option<Option<Rc<ScenePicture>>> {
        self.picture.got()
    }

    /// The music the Generated background's tiles are drawn on (`None`:
    /// none to be had: they are drawn on the beat alone).
    fn set_music(&mut self, music: Option<Rc<ChooserMusic>>) {
        self.music.set(music);
    }

    /// The music in, or given up (the generated stills are drawn then).
    fn music(&self) -> Option<Option<Rc<ChooserMusic>>> {
        self.music.got()
    }

    /// A frame of the stills, as both shells run it: what a chooser asked
    /// for since the last frame (`inbox`: its want or give-up, then the
    /// request to warm) taken, a chooser gone however it went given up,
    /// and while anything is pending the next still and the live tiles
    /// drawn ([`Stills::step`]), then the music and picture wanted taken
    /// from the shell's [`Sources`]: what the painter is to be given now,
    /// in that order. The stills kept to the budget at a scale of 1,
    /// what went past it not told ([`Stills::frame_held`] tells it).
    #[allow(clippy::too_many_arguments)]
    pub fn frame(
        &mut self,
        inbox: &mut StillsInbox,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        float: Option<wgpu::TextureFormat>,
        start: impl FnMut(&str, &Layout, Env) -> L,
        install: impl FnMut(L::Skin) -> Staging,
    ) -> Vec<(String, wgpu::Texture)> {
        self.frame_held(inbox, 1.0, device, queue, encoder, float, start, install)
            .into_iter()
            .filter_map(|(s, t)| Some((s, t?)))
            .collect()
    }

    /// [`Stills::frame`] as the shells run it (round PL): what the painter
    /// is to be given, then the sources it is to let go (`None`: their
    /// stills went past the budget). `scale` is the device's, the
    /// budget's measure ([`kept_bytes`]).
    #[allow(clippy::too_many_arguments)]
    pub fn frame_held(
        &mut self,
        inbox: &mut StillsInbox,
        scale: f32,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        float: Option<wgpu::TextureFormat>,
        start: impl FnMut(&str, &Layout, Env) -> L,
        install: impl FnMut(L::Skin) -> Staging,
    ) -> Vec<(String, Option<wgpu::Texture>)> {
        let (wanted, warm) = inbox.take();
        let mut out = Vec::new();
        if let Some(wanted) = wanted {
            out.extend(given(self.want(&wanted)));
        }
        out.extend(given(self.follow_emotes()));
        if warm {
            out.extend(given(self.want(&Wanted::warm())));
        }
        // The budget after this frame's asking (code review 4): a scale
        // changed with a new screen trims past what that screen shows.
        self.queue.set_budget(kept_bytes(scale, self.small));
        self.tidy();
        // Drawing ahead (round PL): a step of it where the share allows,
        // what it took counted against the share.
        let still = self.ahead_turn();
        let skip = !still && self.live.is_empty() && !self.warm;
        if self.pending() && !skip {
            self.still_step = still;
            let front = self.queue.jobs.front().filter(|j| j.ahead && still);
            let counted_now = front.map(counted);
            let skin = self.staging.is_some() || !self.skin.skin_in();
            let what = front.map(|j| (kind(j).0, j.key.clone()));
            AHEAD_MADE.take();
            out.extend(given(self.step(device, queue, encoder, float, start, install)));
            self.still_step = true;
            let made = AHEAD_MADE.take();
            if let Some((kind, key)) = what {
                let drawn = self.queue.kept.contains_key(&key);
                AHEAD_STEP.set(Some(match (drawn, made, skin) {
                    (true, _, _) => kind,
                    (false, Some(made), _) => made,
                    (false, None, true) => "skin",
                    (false, None, false) => "ready",
                }));
            }
            if let (Some(cost), Some(took)) = (counted_now, self.still_took.take()) {
                self.share.charge(cost, took);
            }
        }
        self.follow_sources();
        out.extend(self.queue.take_released().into_iter().map(|source| (source, None)));
        out
    }

    /// The shell's measure of a frame's work once it is done, in seconds
    /// (round PL follow-up; the web's): a frame that took a step of
    /// drawing ahead is charged what it took past the frames that took
    /// none (their running mean), less what the step was charged already.
    /// On WebGL what a step records runs at the frame's submit, past the
    /// step's own measure: in Firefox a step measured at 5 ms made a frame
    /// of 30.
    pub fn frame_took(&mut self, work: f64) {
        self.share.frame_took(work);
    }

    /// Work its skins' loads did outside the frames, in seconds (round
    /// VF; the web's, which reads and builds a skin in turns of its own
    /// between the frames): charged to drawing ahead's share where the
    /// stills being drawn are drawn ahead (none a screen asked for
    /// waits), as a step's would be, so that a skin readied for drawing
    /// ahead takes no more than the share, its turns seen.
    pub fn charge_outside(&mut self, seconds: f64) {
        let ahead = !self.queue.shown_pending() && self.queue.jobs.iter().any(|j| j.ahead);
        if seconds > 0.0 && ahead {
            self.share.charge_outside(seconds);
        }
    }

    /// The pictures' emotes' frame (round EM): what came back taken in;
    /// where what they show changed, the last stills asked for again
    /// (those with a chat drawn again by their new key, once, the old
    /// picture shown meanwhile; the rest given at once as they were).
    pub fn follow_emotes(&mut self) -> Vec<(String, wgpu::Texture)> {
        crate::picture_emotes::pump();
        // A skin replaced (round PL, [`skin_changed`]): every preview
        // reads its skin again, and the stills asked for again below
        // under their new keys.
        let skins = skin_changes();
        let skins_moved = skins != self.skin_changes;
        if skins_moved {
            self.skin_changes = skins;
            self.skin = self.skin.for_new_device();
            self.staging = None;
            self.release = true;
            for live in &mut self.live {
                live.skin = live.skin.for_new_device();
                live.staging = None;
                live.preview = None;
            }
        }
        // Only for a chooser or a card still there (code review 3: a
        // closed one's stills were asked again, drawn for nobody).
        if self.owner.upgrade().is_none() {
            self.last = None;
            return Vec::new();
        }
        if (skins_moved || crate::picture_emotes::version() != self.emotes_version)
            && let Some(last) = self.last.clone()
        {
            return self.want(&last);
        }
        Vec::new()
    }

    /// Those of `wanted`'s stills kept already (drawn before, or drawn
    /// ahead), given at once (round PL follow-up): a shell calls it with
    /// the want its inbox holds once the screens have asked for this
    /// frame, before the frame is laid out, and updates the screens again
    /// where it gave any, so that a screen shows what is kept on the first
    /// frame it is drawn (its home, a section's cards, a chooser's tiles)
    /// rather than two frames later. The want is taken at the frame's
    /// stills step as ever; what is given now it gives again, unchanged.
    pub fn give_kept(&mut self, wanted: &Wanted) -> Vec<(String, wgpu::Texture)> {
        if wanted.warms() || wanted.stills.is_empty() || self.queue.kept.is_empty() {
            return Vec::new();
        }
        let jobs: Vec<Job> = wanted.stills.iter().map(job_of).collect();
        self.queue.give_kept(wanted, &jobs)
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
        mut install: impl FnMut(L::Skin) -> Staging,
    ) -> Vec<(String, wgpu::Texture)> {
        self.tidy();
        // The lyrics' 2D pass: one frame of its draws from here (the last
        // frame's were submitted with it).
        if let Some((p, _)) = &mut self.passes.lyrics {
            p.submitted();
        }
        if let Some(t) = &mut self.passes.touch {
            t.painter.submitted();
        }
        let new = || boxed_preview(device, queue, float);
        if self.warm {
            // Made ahead, while Options idles, one a frame: the first
            // chooser then makes no renderer under its opening.
            if self.preview.is_none() {
                // What drawing ahead began, finished (round FU).
                self.preview = Some(match self.building.take() {
                    Some(b) => preview_built(b, device, queue),
                    None => new(),
                });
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
            self.staging = None;
            p.set_noteskin(device, queue, None, |_, _| {});
        }
        // Previews given back: their skins let go before they wait as
        // spares.
        for mut p in self.to_empty.drain(..) {
            p.set_noteskin(device, queue, None, |_, _| {});
            self.spare.push(p);
        }
        // The next still, unless it is one drawn ahead the share has no
        // credit for (the live tiles below go on), timed alone.
        let mut out = Vec::new();
        if self.still_step {
            let clock = self.host_clock();
            let at = clock.as_ref().map(|c| c());
            out = self.step_still(device, queue, encoder, (&new, float), &mut start, &mut install);
            self.still_took = at.zip(clock).map(|(at, c)| (c() - at).max(0.0));
        }
        // The live tiles, on the chooser's clock (150 beats a minute).
        let beats = self.clock.get() * ddi_render::field_preview::BPM / 60.0;
        let music = self.music();
        let picture = self.picture();
        let clock = self.clock.get();
        let host = self.host_clock();
        // One live tile a frame is readied (its preview made, its skin
        // put on it): two at once made one long frame of both (round
        // PX-A's scenes, two or four live tiles a chooser).
        let mut readying = false;
        // The live tiles whose still waits to be drawn: readied, but no
        // frame drawn for them till it is in (a chooser shows a tile's
        // still first, its frames after: before, they were drawn for
        // nobody meanwhile, a chat's tile making its chat's layer each
        // time, round PL follow-up).
        let waiting: HashSet<String> = self
            .queue
            .jobs
            .iter()
            .filter(|j| !j.ahead)
            .map(|j| ddi_ui::screens::chooser::live_source(&j.source))
            .collect();
        for live in &mut self.live {
            let still_waits = waiting.contains(&live.job.source);
            // A tile that shows no chat keeps none, whatever it shows now
            // (a scene without one, a phrase, a generated background, the
            // field): its chat let go at once, a later one begun afresh.
            if live.job.chat.is_none() {
                live.chat = None;
            }
            if let Draws::Generated(look, palette) = live.job.draws {
                // Drawn once its music is in (or given up), from its
                // still's moment on.
                let Some(music) = &music else {
                    continue;
                };
                if still_waits {
                    continue;
                }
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
                    .passes
                    .generative
                    .get_or_insert_with(|| GenerativePipeline::new(device, queue));
                let g = (look, palette);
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
            if live.preview.is_none() {
                live.shows = None;
            }
            let preview = live
                .preview
                .get_or_insert_with(|| self.spare.pop().unwrap_or_else(new));
            if !ready_skin(
                &mut live.skin,
                preview,
                (&mut live.staging, STAGE_PIXELS),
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
            if still_waits {
                continue;
            }
            show_options(preview, &live.job.options);
            // The tile's own picture alone: what the preview's last one
            // set for its scene let go (round ES), once as it starts on
            // this job (its frames after are its own).
            if live.shows.as_ref() != Some(&live.job.key) {
                preview.forget_scene(device, encoder);
                live.shows = Some(live.job.key.clone());
                live.others = Default::default();
            }
            match &live.job.draws {
                Draws::Scene(scene) => {
                    // Its chat made again where what it shows changed (its
                    // settings, or the pictures' emotes, round EM), its
                    // opacity alone put on it (round PX-M: a dial's steps).
                    // Tiles begun within a second of the chooser's first chat
                    // play on its clock, one clock for them all (the two sides
                    // of Chatter names differ by the names alone); one begun
                    // later (a focus moved) on its own, so that it never plays
                    // a long way on in one frame.
                    let chat_since = &mut self.chat_since;
                    let (config, chat, since) = (&live.job.chat, &mut live.chat, &mut live.chat_since);
                    let chat = move || {
                        match (config, &mut *chat) {
                            (Some((config, reduced)), Some(c)) if c.shows(config, *reduced) => {
                                c.set_opacity(config.opacity)
                            }
                            (Some((config, reduced)), _) => {
                                let first = *chat_since.get_or_insert(clock);
                                *since = Some(if clock - first < CHAT_TOGETHER { first } else { clock });
                                *chat = Some(crate::chat_scene::SceneChat::new(config.clone(), *reduced));
                            }
                            // Its job shows no chat: none kept (let go
                            // above, whatever the tile shows).
                            (None, _) => {}
                        }
                        let at = clock - since.unwrap_or(clock);
                        { chat }.as_mut().map(|c| (c, Some(at)))
                    };
                    if self
                        .passes
                        .draw_scene(
                            preview,
                            (device, queue, encoder),
                            &live.job,
                            scene,
                            picture.clone(),
                            music.clone(),
                            (&mut live.hand, host.as_deref()),
                            &mut live.touch,
                            &mut live.others,
                            Some(clock),
                            chat,
                        )
                        .is_none()
                    {
                        continue;
                    }
                }
                Draws::Phrase(phrase) => {
                    preview.draw_phrase(device, queue, encoder, live.job.size, phrase, Some(beats));
                }
                Draws::Field | Draws::Generated(..) => continue,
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
        (new, float): (&dyn Fn() -> Box<FieldPreview>, Option<wgpu::TextureFormat>),
        start: &mut impl FnMut(&str, &Layout, Env) -> L,
        install: &mut impl FnMut(L::Skin) -> Staging,
    ) -> Vec<(String, wgpu::Texture)> {
        if self.queue.next().is_none() {
            return Vec::new();
        }
        let host = self.host_clock();
        let (picture, music) = (self.picture(), self.music());
        // Made from others (a pair's parts side by side, a part cut from
        // its screen's whole) once they are drawn.
        if let Some(inputs) = self.queue.inputs_of_next() {
            let (Some(inputs), Some(job)) = (inputs, self.queue.next()) else {
                return Vec::new();
            };
            let t = job.compose.as_ref().expect("made from others").draw(device, encoder, job.size, &inputs);
            return self.queue.done(t);
        }
        let Some(job) = self.queue.next() else {
            return Vec::new();
        };
        if let Draws::Generated(look, palette) = job.draws {
            // Its music first (or none to be had).
            let Some(music) = self.music() else {
                return Vec::new();
            };
            let target = generated_texture(device, job.size);
            let pipeline = self
                .passes
                .generative
                .get_or_insert_with(|| GenerativePipeline::new(device, queue));
            let t = music.as_ref().map_or(0.0, |m| m.moment);
            let g = (look, palette);
            draw_generated(pipeline, device, queue, &target, g, music.as_deref(), t);
            return self.queue.done(target);
        }
        // Drawing ahead makes its preview a part a frame (round FU); a
        // still asked for now, at once (what was made kept).
        if self.preview.is_none() {
            let building = self.building.get_or_insert_with(|| preview_building(float));
            if job.ahead && !building.done() {
                building.step(device, queue);
                AHEAD_MADE.set(Some("preview"));
                return Vec::new();
            }
            if let Some(b) = self.building.take() {
                self.preview = Some(preview_built(b, device, queue));
            }
        }
        let preview = self.preview.get_or_insert_with(new);
        // Drawing ahead on a coarse clock: a smaller share of the skin's
        // textures a frame.
        let coarse = job.ahead && self.share.coarse();
        let budget = if coarse { STAGE_PIXELS / AHEAD_STAGE_COARSE } else { STAGE_PIXELS };
        let staging = (&mut self.staging, budget);
        if !ready_skin(&mut self.skin, preview, staging, &job.want, device, queue, start, install) {
            return Vec::new();
        }
        // Whose skin it is now: drawing ahead's, or a screen's (round PA3).
        self.ahead_skin = job.ahead;
        // Its skin's pipelines made a few a frame first (round ST2).
        if !preview.warm(device, encoder) {
            return Vec::new();
        }
        show_options(preview, &job.options);
        match &job.draws {
            Draws::Scene(scene) => {
                // This still's own picture alone: what the preview's last
                // one set for its scene (a room's chat, a stage, a hand)
                // let go (round ES; a phrase and the field let it go
                // themselves).
                preview.forget_scene(device, encoder);
                // A live tile's lost hand is not this still's.
                self.passes.hands.take_lost();
                // A strip takes a frame a cell, a hand its preparation:
                // the still waits till whole.
                let mut made = None;
                let made = &mut made;
                let chat = move || {
                    let (config, reduced) = job.chat.as_ref()?;
                    Some(({ made }.insert(crate::chat_scene::SceneChat::new(config.clone(), *reduced)), None))
                };
                let drawn = self.passes.draw_scene(
                    preview,
                    (device, queue, encoder),
                    job,
                    scene,
                    picture,
                    music,
                    (&mut self.hand, host.as_deref()),
                    &mut Default::default(),
                    &mut Default::default(),
                    None,
                    chat,
                );
                if drawn != Some(true) {
                    return Vec::new();
                }
            }
            Draws::Phrase(phrase) => {
                preview.draw_phrase(device, queue, encoder, job.size, phrase, None)
            }
            Draws::Generated(..) => unreachable!("drawn by the generative pass above"),
            Draws::Field => {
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
        // Nor one drawn without its hand because its preparation failed
        // this time (round PL): asked for again, the hand is prepared
        // again and the still drawn with it.
        let stand_in = self.passes.hands.take_lost() || stand_in;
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

/// `job`'s `scene` drawn on `preview` (`clock` `None` its still, else
/// live on the chooser's clock), with its dancing hand where it has one
/// (round PX-C, `crate::hand_scene`): whether
/// the picture is whole, and its touch controls to draw over it where it
/// has them (round PX-G, [`draw_touch`]); `None` while its hand is
/// prepared (`host` the clock it prepares by; none yet, it waits). A
/// Battle stage put in `staged`, its opponents played on `others`.
#[allow(clippy::too_many_arguments)]
fn draw_scene_job(
    preview: &mut FieldPreview,
    (hands, draw, host): (&mut HandLoops, &mut HandDraw, Option<&dyn Fn() -> f64>),
    backdrops: &mut Backdrops,
    (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
    job: &Job,
    scene: &Scene,
    clock: Option<f64>,
    (staged, others): (&mut Option<crate::battle_scene::Staged>, &mut crate::battle_scene::Others),
    chat: Option<(&mut crate::chat_scene::SceneChat, &mut Painter, Option<f64>)>,
) -> Option<(bool, Option<TouchShown>)> {
    set_backdrop(preview, backdrops, (device, queue, encoder), job, scene, clock)?;
    *staged = None;
    // The room's chat behind the play (round PX-H; a scene without one
    // has none since its preview forgot the last picture's,
    // [`FieldPreview::forget_scene`]).
    if let Some((c, painter, at)) = chat {
        c.draw(
            (device, queue, encoder),
            painter,
            preview.renderer_mut(),
            job.size,
            at,
        );
    }
    let layout = scene.layout.clone().unwrap_or_else(|| job.options.layout.clone());
    // The scene's layout, made at most once a frame, where it is needed.
    let built = std::cell::OnceCell::new();
    let built = || built.get_or_init(|| Layout::builtin(&layout)).as_ref();
    // The touch controls placed as a play places them, the receptors'
    // row above them where the play's would be (round PX-G): found from
    // the field as play places it, this frame's floor (none without
    // them).
    let mut floor = None;
    let touch = job.touch.and_then(|choice| {
        let layout = built()?;
        let size = job.size.map(|v| v as f32);
        let geo = preview.scene_geometry_over(scene, size, None);
        let (controls, ratio) = crate::touch_controls::scene_controls(layout, choice, size, &geo)?;
        floor = crate::play_view::receptor_floor(&controls, layout, job.options.play.scroll.reverse, size, ratio);
        let glyphs: Vec<_> = layout.lanes.iter().map(|l| l.glyph.clone()).collect();
        Some((controls, ratio, glyphs))
    });
    preview.set_scene_floor(floor);
    let hand = match job.hand {
        Some(place) => match hands.get(scene, &layout, host?) {
            // Drawing ahead gives what the hand's first drawing makes a
            // frame each (round FU: its model, its scene's pipeline).
            Prepared::Ready(_) if job.ahead && !draw.ready(device) => {
                AHEAD_MADE.set(Some("hand"));
                return None;
            }
            Prepared::Ready(l) => Some((l, place)),
            Prepared::Waiting => return None,
            Prepared::Absent | Prepared::Lost => None,
        },
        None => None,
    };
    if hand.is_none() && touch.is_none() && scene.battle.is_none() {
        return Some((preview.draw_scene(device, queue, encoder, job.size, scene, clock), None));
    }
    let play_key = (job.options.layout.clone(), job.options.play, job.options.rules.clone());
    let span = built().map_or(4.0, ddi_render::scene::field_span);
    let reverse = job.options.play.scroll.reverse;
    let at = clock.map_or_else(|| scene.moment_seconds(), |c| scene.looped(c));
    let size = job.size;
    let mut held: Vec<bool> = Vec::new();
    let whole = preview.draw_scene_with(
        device,
        queue,
        encoder,
        size,
        scene,
        clock,
        &mut |renderer, device, encoder, geo, frame| {
            // The hand under the field this frame, or none.
            let under = hand.and_then(|(l, place)| {
                draw.draw(
                    device,
                    queue,
                    encoder,
                    l,
                    at,
                    clock.unwrap_or(at),
                    place,
                    size,
                    geo,
                    span,
                    reverse,
                )
            });
            renderer.set_field_underlay(device, encoder, under.map(|(t, rect)| (t, rect, 1.0)));
            match &scene.battle {
                Some(battle) => {
                    let (l, o, r) = &play_key;
                    let st = crate::battle_scene::stage(
                        scene,
                        battle,
                        frame,
                        (&scene.layout.clone().unwrap_or_else(|| l.clone()), *o, r),
                        size,
                        geo,
                        span,
                        job.reduced,
                        others,
                    );
                    renderer.set_battle_bar(st.bar);
                    let under = renderer.under_miniatures();
                    under.clear();
                    crate::attack_links::draw_behind(under, &st.links, (size[1] as f32 / 720.0).max(0.01));
                    let mut st = st;
                    renderer.set_miniatures(std::mem::take(&mut st.minis));
                    *staged = Some(st);
                }
                // Opponents are a stage's alone (round DP).
                None => renderer.set_miniatures(Vec::new()),
            }
            held = frame.receptors.iter().map(|r| r.pressed).collect();
        },
    );
    let touch = touch.map(|(controls, ratio, glyphs)| TouchShown {
        controls,
        ratio,
        glyphs,
        held,
    });
    Some((whole, touch))
}

/// A scene's touch controls to draw over its picture (round PX-G): where
/// they are (logical pixels, `ratio` the picture's a logical one), each
/// lane's glyph and whether its lane is held at the frame drawn.
pub struct TouchShown {
    controls: ddi_ui::touch_controls::Controls,
    ratio: f32,
    glyphs: Vec<ddi_chart::layout::Glyph>,
    held: Vec<bool>,
}

/// The 2D pass scenes' touch controls are drawn by, and the glyphs'
/// atlas in it.
struct TouchPass {
    painter: Painter,
    list: DrawList,
    glyphs: ddi_render::texture_cache::TextureId,
}

/// The 2D pass a scene's touch controls are drawn by, with their glyphs.
fn touch_pass(device: &wgpu::Device, queue: &wgpu::Queue) -> TouchPass {
    let mut painter = Painter::new(device, queue, ddi_render::field_preview::FORMAT);
    let glyphs = crate::touch_controls::glyph_texture(&mut painter, device, queue);
    TouchPass {
        painter,
        list: DrawList::new(),
        glyphs,
    }
}

/// A scene's touch controls `shown` drawn over its picture `target` by
/// the 2D pass, as a play's view draws them (`crate::touch_controls`,
/// the play's look), `view` their lights at `now` (the chooser's clock).
fn draw_touch(
    pass: &mut Option<TouchPass>,
    view: &mut crate::touch_controls::TouchView,
    shown: TouchShown,
    now: f64,
    (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
    target: &wgpu::Texture,
) {
    let pass = pass.get_or_insert_with(|| touch_pass(device, queue));
    pass.list.clear();
    view.draw(
        &mut pass.list,
        &shown.controls,
        &shown.glyphs,
        pass.glyphs,
        &shown.held,
        now,
        shown.ratio,
        // A live tile is never drawn under reduced motion.
        false,
        crate::touch_controls::Look::default(),
    );
    let tv = target.create_view(&wgpu::TextureViewDescriptor::default());
    pass.painter.draw(
        device,
        queue,
        encoder,
        &tv,
        [target.width(), target.height()],
        1.0,
        None,
        &pass.list,
        &mut |_, _| {},
    );
}

/// `want`'s skin readied on `slot` for `preview` (wanted for its own
/// layout, its load stepped, what came put on the preview): whether it is
/// in.
#[allow(clippy::too_many_arguments)]
fn ready_skin<L: SkinLoad>(
    slot: &mut SkinSlot<L>,
    preview: &mut FieldPreview,
    (staging, budget): (&mut Option<Staging>, u64),
    want: &SkinWant,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    start: &mut impl FnMut(&str, &Layout, Env) -> L,
    install: &mut impl FnMut(L::Skin) -> Staging,
) -> bool {
    slot.want_own_layout(want);
    match slot.step(start) {
        Some(Some(skin)) => *staging = Some(install(skin)),
        Some(None) => {
            *staging = None;
            preview.set_noteskin(device, queue, None, |_, _| {});
        }
        None => {}
    }
    // Its textures put on a budget a frame (round PX-C).
    if let Some(stage) = staging {
        if !stage(preview, device, queue, budget) {
            return false;
        }
        *staging = None;
    }
    slot.ready()
}

/// Whether `scene` draws words over its picture by the 2D pass (its
/// lyrics, a stage's names and lines).
fn scene_words(scene: &Scene) -> bool {
    scene.lyric.is_some() || scene.battle.is_some()
}

/// The painters a picture's text is drawn with made where it wants them
/// (`chat`: a chat's; `words`: its lyrics' and a stage's), each with the
/// shell's text: whether it may be drawn now (`false`: the text comes
/// later, the picture waits a frame). Where it never comes, drawn without.
fn ready_text(
    (text, never): (&mut Option<TextMaker>, &mut bool),
    (chat_painter, lyrics): (&mut Option<Painter>, &mut Option<(Painter, DrawList)>),
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    chat: bool,
    words: bool,
) -> bool {
    for for_chat in [true, false] {
        let (wanted, has) = if for_chat {
            (chat, chat_painter.is_some())
        } else {
            (words, lyrics.is_some())
        };
        if !wanted || has || *never {
            continue;
        }
        match text.as_mut().map_or(Text::Never, |make| make()) {
            Text::Ready(raster) if for_chat => {
                *chat_painter = Some(crate::chat_scene::painter(device, queue, raster));
            }
            Text::Ready(raster) => {
                let mut painter = Painter::new(device, queue, ddi_render::field_preview::FORMAT);
                painter.set_rasterizer(raster);
                *lyrics = Some((painter, DrawList::new()));
            }
            Text::Later => return false,
            Text::Never => *never = true,
        }
    }
    true
}

/// A scene's line of lyrics drawn over its picture `target` by the 2D
/// pass, as a play's lyrics are (`ddi_render::lyrics`, StepMania's
/// look: centered near the screen's foot, the bright copy wiping across it
/// as the loop goes on), with the painter [`ready_text`] made (none: the
/// shell has no text, nothing drawn).
fn draw_lyrics(
    lyrics: &mut Option<(Painter, DrawList)>,
    preview: &FieldPreview,
    scene: &Scene,
    clock: Option<f64>,
    (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
    target: &wgpu::Texture,
    staged: Option<&crate::battle_scene::Staged>,
) {
    if scene.lyric.is_none() && staged.is_none() {
        return;
    }
    let Some((painter, list)) = lyrics.as_mut() else {
        return;
    };
    list.clear();
    if let Some(st) = staged {
        let mut measure = painter.measure(1.0);
        crate::battle_scene::draw(list, st, &mut measure);
    }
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
    let lines: Vec<ddi_engine::lyrics::LyricLine> = scene.lyric.iter().map(|line| ddi_engine::lyrics::LyricLine {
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
    }).collect();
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

#[path = "stills_follow.rs"]
mod follow;
pub use follow::{AheadFollow, Said as AheadSaid};

#[cfg(test)]
#[path = "stills_ahead_tests.rs"]
mod ahead_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use ddi_ui::screens::chooser::Still;
    use ddi_ui::state::settings::Settings;

    impl Weighs for u32 {
        fn bytes(&self) -> u64 {
            0
        }
    }

    impl Weighs for &str {
        fn bytes(&self) -> u64 {
            0
        }
    }

    impl Weighs for usize {
        fn bytes(&self) -> u64 {
            0
        }
    }

    /// A picture of so many bytes, for the budget's tests.
    #[derive(Clone, Copy, Debug, PartialEq)]
    struct Pic(u32, u64);

    impl Weighs for Pic {
        fn bytes(&self) -> u64 {
            self.1
        }
    }

    /// `n` stills under `prefix`, each its own picture (sizes apart).
    fn pictures(prefix: &str, n: usize, from: u32) -> Wanted {
        Wanted {
            stills: (0..n)
                .map(|i| Still {
                    source: format!("{prefix}/{i}"),
                    settings: Settings::default(),
                    size: [100 + from + i as u32, 120],
                    subject: Subject::Field,
                    live: false,
                    beside: None,
                    share: ddi_ui::screens::chooser::PAIR_HALF,
                    foot: 0.0,
                })
                .collect(),
            ..Wanted::default()
        }
    }

    /// A painter as the shells keep one: each source's picture given, or
    /// let go.
    fn paint(painter: &mut HashMap<String, Pic>, q: &mut Queue<Pic>, given: Vec<(String, Pic)>) {
        painter.extend(given);
        for source in q.take_released() {
            painter.remove(&source);
        }
    }

    /// Round PL: past the budget the stills shown longest ago go, never
    /// those on screen (a chooser's tiles), and the painter lets go of
    /// every source whose still went (its texture freed with it).
    #[test]
    fn past_the_budget_what_is_off_screen_goes_and_the_painter_lets_it_go() {
        let mut q: Queue<Pic> = Queue::default();
        q.set_budget(100);
        let mut painter = HashMap::new();
        let drawn = |q: &mut Queue<Pic>, painter: &mut HashMap<String, Pic>, n: u32| {
            for i in 0..n {
                let ready = q.done(Pic(i, 30));
                paint(painter, q, ready);
            }
        };
        // A section's five cards: 150 bytes, all on screen, all kept.
        let cards = pictures("card-still", 5, 0);
        let ready = q.want(&cards);
        paint(&mut painter, &mut q, ready);
        drawn(&mut q, &mut painter, 5);
        assert_eq!(q.held(), (5, 150, 5), "what is on screen stays past the budget");
        // A chooser over them, three tiles: the cards go as it fills.
        let tiles = pictures("chooser-still/row", 3, 50);
        let ready = q.want(&tiles);
        paint(&mut painter, &mut q, ready);
        drawn(&mut q, &mut painter, 3);
        let (kept, bytes, held) = q.held();
        assert!(bytes <= 100, "within the budget: {bytes}");
        let keys: Vec<String> = tiles.stills.iter().map(|s| job_of(s).key).collect();
        assert!(keys.iter().all(|k| q.kept.contains_key(k)), "the chooser's tiles stay");
        assert_eq!(kept, 3);
        assert_eq!(held, 3);
        // The painter holds the tiles alone: no card's source the queue
        // let go.
        let mut sources: Vec<&String> = painter.keys().collect();
        sources.sort();
        assert_eq!(sources, ["chooser-still/row/0", "chooser-still/row/1", "chooser-still/row/2"]);
        // Asked for again, a card is drawn again (its picture went).
        assert!(q.want(&cards).is_empty());
        assert!(q.pending());
    }

    /// A source let go is told to the screen that asked for it: its card
    /// waits for its picture again rather than show none.
    #[test]
    fn a_source_let_go_is_no_longer_drawn() {
        let mut q: Queue<Pic> = Queue::default();
        q.set_budget(30);
        let cards = pictures("card-still", 1, 0);
        q.want(&cards);
        q.done(Pic(0, 30));
        assert!(cards.drawn.borrow().contains("card-still/0"));
        q.want(&pictures("chooser-still/row", 1, 50));
        q.done(Pic(1, 30));
        assert_eq!(q.take_released(), ["card-still/0"]);
        assert!(!cards.drawn.borrow().contains("card-still/0"));
    }

    fn jobs_of(w: &Wanted) -> Vec<Job> {
        w.stills.iter().map(job_of).collect()
    }

    /// Round PL: a still drawn ahead is kept for nobody, then given at
    /// once to the screen that asks for it; a screen's own stills go
    /// first, what was being drawn ahead put back and drawn after.
    #[test]
    fn stills_drawn_ahead_are_given_at_once_when_asked_for() {
        let mut q: Queue<Pic> = Queue::default();
        let ahead = pictures("chooser-still/row", 3, 0);
        q.set_ahead(jobs_of(&ahead));
        assert_eq!(q.ahead_left(), 3);
        let before = drawn_ahead();
        assert!(q.pull_ahead(|_| true));
        assert!(!q.shown_pending());
        assert!(q.done(Pic(0, 10)).is_empty(), "given to nobody");
        assert_eq!(drawn_ahead(), before + 1);
        // The second begun, then a card asked for: the card first.
        assert!(q.pull_ahead(|_| true));
        let card = pictures("card-still", 1, 50);
        assert!(q.want(&card).is_empty());
        assert!(q.shown_pending());
        assert_eq!(q.next().map(|j| j.source.as_str()), Some("card-still/0"));
        assert_eq!(q.done(Pic(9, 10)).len(), 1);
        // Then the second again, and the third.
        assert!(q.pull_ahead(|_| true));
        assert_eq!(q.next().map(|j| j.source.as_str()), Some("chooser-still/row/1"));
        q.done(Pic(1, 10));
        assert!(q.pull_ahead(|_| true));
        q.done(Pic(2, 10));
        assert_eq!(q.ahead_left(), 0);
        assert!(!q.pull_ahead(|_| true));
        // The chooser opened: every tile at once, none drawn.
        let given = q.want(&ahead);
        assert_eq!(given.len(), 3);
        assert!(!q.pending());
    }

    /// Those drawn ahead and never shown go first past the budget, the
    /// last drawn first, and drawing ahead then stops: never one on
    /// screen, never a loop of drawing and letting go.
    #[test]
    fn past_the_budget_stills_drawn_ahead_go_first_and_drawing_ahead_stops() {
        let mut q: Queue<Pic> = Queue::default();
        q.set_budget(100);
        let card = pictures("card-still", 1, 90);
        q.want(&card);
        q.done(Pic(9, 40));
        q.set_ahead(jobs_of(&pictures("chooser-still/row", 5, 0)));
        for i in 0..3 {
            assert!(q.pull_ahead(|_| true));
            q.done(Pic(i, 30));
        }
        // 40 + 90 > 100: the last drawn ahead went, the card stayed.
        let (kept, bytes, _) = q.held();
        assert_eq!((kept, bytes), (3, 100));
        let keys = jobs_of(&pictures("chooser-still/row", 5, 0));
        assert!(q.kept.contains_key(&keys[0].key) && q.kept.contains_key(&keys[1].key));
        assert!(!q.kept.contains_key(&keys[2].key));
        assert!(q.kept.contains_key(&job_of(&card.stills[0]).key));
        assert_eq!(q.ahead_left(), 0);
        assert!(!q.pull_ahead(|_| true), "full: drawing ahead stops");
        // A list made again starts again.
        q.set_ahead(jobs_of(&pictures("chooser-still/row", 5, 0)));
        assert!(q.ahead_left() > 0);
    }

    /// What `may` refuses is passed over (a still that would ask for the
    /// music or the song's picture not read yet).
    #[test]
    fn a_still_drawing_ahead_may_not_draw_is_passed_over() {
        let mut q: Queue<Pic> = Queue::default();
        q.set_ahead(jobs_of(&pictures("chooser-still/row", 2, 0)));
        assert!(q.pull_ahead(|j| j.source.ends_with("/1")));
        assert_eq!(q.next().map(|j| j.source.as_str()), Some("chooser-still/row/1"));
    }

    #[test]
    fn the_budget_grows_with_the_device_scale_to_its_most() {
        assert_eq!(kept_bytes(1.0, false), KEPT_BYTES);
        assert_eq!(kept_bytes(0.5, false), KEPT_BYTES);
        assert_eq!(kept_bytes(1.25, false), (KEPT_BYTES as f64 * 1.5625) as u64);
        assert_eq!(kept_bytes(2.0, false), KEPT_BYTES_MOST);
        assert_eq!(kept_bytes(3.0, true), KEPT_BYTES_SMALL);
    }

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
                    subject: Subject::Field,
                    live: false,
                    beside: None,
                    share: ddi_ui::screens::chooser::PAIR_HALF,
                    foot: 0.0,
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

    /// Round PN: a pair whose left part has a share of its own
    /// (`StillPicture::pair_sharing`) draws it at that share and the
    /// other at the rest less the gap, a pair of halves as before; with a
    /// foot (round PN's follow-up, `StillPicture::pair_above`) both parts
    /// that much shorter, the picture its size. Taken from the size the
    /// pair is finally asked at, whatever its beside one was asked at (a
    /// card asks at no size, then sets it).
    #[test]
    fn a_pairs_parts_take_the_widths_asked() {
        let mut w = wanted(&[Some("bundled:Infinito"), Some("bundled:Delta")]);
        w.stills[0].size = [200, 300];
        let mut delta = w.stills[1].clone();
        delta.size = [0, 0];
        w.stills[0].beside = Some(Box::new(delta));
        let widths = |still: &Still| match job_of(still).compose {
            Some(Compose::Pair(parts)) => [parts[0].size, parts[1].size],
            _ => panic!("a pair"),
        };
        assert_eq!(widths(&w.stills[0]), [[88, 300], [88, 300]]);
        w.stills[0].share = 0.32;
        assert_eq!(widths(&w.stills[0]), [[64, 300], [112, 300]]);
        w.stills[0].share = ddi_ui::screens::chooser::PAIR_HALF;
        w.stills[0].foot = 0.11;
        assert_eq!(widths(&w.stills[0]), [[88, 267], [88, 267]]);
        assert_eq!(job_of(&w.stills[0]).size, [200, 300]);
    }

    #[test]
    fn a_pairs_parts_are_drawn_first_kept_and_never_given() {
        let mut q: Queue<u32> = Queue::default();
        let mut w = wanted(&[Some("bundled:Infinito"), Some("bundled:Delta")]);
        // The first a pair of Infinito's still and Delta's; the second
        // Delta's alone, at the pair's size.
        let delta = w.stills[1].clone();
        w.stills[0].beside = Some(Box::new(delta));
        q.want(&w);
        let keys: Vec<(bool, bool)> = q.jobs.iter().map(|j| (j.part, matches!(j.compose, Some(Compose::Pair(_))))).collect();
        assert_eq!(keys, [(true, false), (true, false), (false, true), (false, false)]);
        assert!(q.done(1).is_empty());
        assert!(q.done(2).is_empty());
        assert_eq!(q.inputs_of_next(), Some(Some(vec![1, 2])));
        assert_eq!(q.done(3), [("still/0".to_string(), 3)]);
        // A part forgotten: asked for again before the pair.
        let mut q2: Queue<u32> = Queue::default();
        q2.want(&w);
        q2.done(1);
        q2.done(2);
        let part = q2.kept.keys().next().cloned().unwrap();
        q2.forget(&part);
        assert_eq!(q2.inputs_of_next(), Some(None));
        assert!(q2.next().is_some_and(|j| j.part));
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
        w.stills[1].subject = Subject::Phrase(phrase(1.0));
        w.stills[2].subject = Subject::Phrase(phrase(0.2));
        q.want(&w);
        // Three different pictures, though their settings are the same.
        assert_eq!(q.done(1).len(), 1);
        assert_eq!(q.done(2).len(), 1);
        assert_eq!(q.done(3).len(), 1);
        assert!(!q.pending());
        // The same phrase in another skin is drawn again.
        let mut other = wanted(&[Some("bundled:Delta")]);
        other.stills[0].subject = Subject::Phrase(phrase(1.0));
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

    thread_local! {
        /// The jobs made ([`job_of`], a pair's parts each one) on this
        /// thread.
        pub(super) static JOBS_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        /// The keys of stills drawn ahead looked up among those kept
        /// ([`Queue::ahead_kept`]) on this thread.
        pub(super) static AHEAD_LOOKUPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    /// Round S6A (efficiency 3): what a frame asks of the list drawn
    /// ahead (whether it is done, whether it wants frames) looks up the
    /// first still not kept, never the whole list.
    #[test]
    fn a_frame_looks_up_the_list_drawn_ahead_once() {
        let mut s: Stills<Never> = Stills::default();
        s.queue.set_ahead(jobs_of(&pictures("chooser-still/row", 200, 0)));
        s.set_ahead_open(true);
        let before = AHEAD_LOOKUPS.get();
        s.let_go_once_listed();
        assert!(s.ahead_wants_frames());
        let looked = AHEAD_LOOKUPS.get() - before;
        println!("keys looked up in a frame with 200 stills left: {looked}");
        // Before round S6A: 400 (the whole list counted twice).
        assert_eq!(looked, 1);
        // The debug state's count still counts them all.
        assert_eq!(s.ahead_left(), 200);
    }

    /// A request's stills each made into its job once (efficiency round
    /// S5B, finding 7): a pair's three (itself and its two parts), a
    /// live tile's and a plain still's one each.
    #[test]
    fn a_requests_jobs_are_made_once_each() {
        let owner = Rc::new(());
        let mut w = wanted(&[None, Some("bundled:Delta"), None, None]);
        w.owner = Rc::downgrade(&owner);
        let delta = w.stills[1].clone();
        w.stills[0].beside = Some(Box::new(delta));
        w.stills.remove(1);
        w.stills[1].subject = Subject::Phrase(ddi_engine::demo::Phrase {
            notes: Vec::new(),
            lane: 0.25,
            receptors: 0.1,
            lead: 1.0,
            beat: 1.0,
            period: Some(192),
        });
        w.stills[1].live = true;
        let mut s: Stills<Never> = Stills::default();
        let before = JOBS_MADE.get();
        s.want(&w);
        let made = JOBS_MADE.get() - before;
        println!("jobs made for a request of a pair, a live tile and a still: {made}");
        assert_eq!(made, 5);
    }

    /// Round S6A: the share's credit on its own, without a GPU: earned by
    /// the frame's length up to one frame's share, a step charged what it
    /// took (at least its cost on a coarse clock), none kept once shut
    /// but a debt.
    #[test]
    fn the_shares_credit_is_earned_by_time_and_spent_by_steps() {
        let mut a = AheadShare::default();
        assert!(!a.may_spend());
        // No clock: a whole frame's share.
        a.earn(None);
        assert_eq!(a.credit, AHEAD_SHARE);
        // Never more than one frame's worth.
        a.earn(None);
        assert_eq!(a.credit, AHEAD_SHARE);
        // At 120 Hz half a 60 Hz frame's; a long frame no more than one.
        let mut a = AheadShare::default();
        a.earn(Some(10.0));
        a.credit = 0.0;
        a.earn(Some(10.0 + 1.0 / 120.0));
        assert!((a.credit - AHEAD_SHARE / 2.0).abs() < 1e-12, "{}", a.credit);
        a.credit = 0.0;
        a.earn(Some(20.0));
        assert_eq!(a.credit, AHEAD_SHARE);
        // A fine clock (a step measured at 0.1 ms): charged what it took,
        // less than its kind's cost.
        a.charge(0.017, 0.0001);
        assert!(!a.coarse());
        assert!((a.credit - (AHEAD_SHARE - 0.0001)).abs() < 1e-12);
        assert!(a.may_spend());
        a.charge(0.003, 0.005);
        assert!(!a.coarse());
        assert!(!a.may_spend());
        // Shut: a debt stays, no credit is kept.
        a.close();
        assert!(a.credit < 0.0);
        let mut b = AheadShare { credit: AHEAD_SHARE, ..AheadShare::default() };
        b.close();
        assert_eq!(b.credit, 0.0);
        // A coarse clock (a millisecond's steps): at least the kind's cost.
        let mut c = AheadShare::default();
        c.earn(None);
        c.charge(0.017, 0.001);
        assert!(c.coarse());
        assert!((c.credit - (AHEAD_SHARE - 0.017)).abs() < 1e-12);
        assert_eq!(c.charged, Some(0.017));
        // A step that measured nothing: its cost, the clock unmeasured.
        let mut d = AheadShare::default();
        d.charge(0.005, 0.0);
        assert_eq!((d.credit, d.resolution), (-0.005, f64::INFINITY));
    }

    /// The web's whole frames charge drawing ahead what a frame with a
    /// step took past the frames without one, less what the step was
    /// charged already; frames without one charge nothing.
    #[test]
    fn a_step_is_charged_what_its_frame_took_past_the_others() {
        let mut s: Stills<Never> = Stills::default();
        for _ in 0..40 {
            s.frame_took(0.004);
        }
        // A step charged 5 ms whose frame took 30 ms: 21 ms more.
        let credit = s.share.credit;
        s.share.charged = Some(0.005);
        s.frame_took(0.030);
        assert!((credit - s.share.credit - 0.021).abs() < 1e-6, "{}", credit - s.share.credit);
        // One whose frame took no more than it was charged: nothing more.
        let credit = s.share.credit;
        s.share.charged = Some(0.005);
        s.frame_took(0.008);
        assert_eq!(credit, s.share.credit);
        // Frames without a step charge nothing.
        s.frame_took(0.030);
        s.frame_took(0.030);
        assert_eq!(credit, s.share.credit);
    }

    /// Round VF: the web reads and builds a skin for drawing ahead in
    /// turns of its own between the frames; their time is charged to the
    /// share where the stills being drawn are drawn ahead, and not where
    /// a screen asked for one.
    #[test]
    fn a_skins_turns_outside_the_frames_are_charged_to_drawing_ahead() {
        let mut s: Stills<Never> = Stills::default();
        s.share.earn(None);
        // Nothing to draw: nothing charged.
        s.charge_outside(0.180);
        assert_eq!(s.share.credit, AHEAD_SHARE);
        // A still drawn ahead taken to draw (`Stills::take_ahead`).
        let mut ahead = jobs_of(&pictures("chooser-still/row", 1, 0)).remove(0);
        ahead.ahead = true;
        s.queue.jobs.push_back(ahead.clone());
        s.charge_outside(0.180);
        assert!((s.share.credit - (AHEAD_SHARE - 0.180)).abs() < 1e-12, "{}", s.share.credit);
        assert!(!s.share.may_spend());
        // A still a screen asked for, waiting: its skin's turns are its own.
        let credit = s.share.credit;
        s.queue.jobs.push_front(Job { ahead: false, ..ahead });
        s.charge_outside(0.180);
        assert_eq!(s.share.credit, credit);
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
        w.stills[0].subject = Subject::Phrase(ddi_engine::demo::Phrase {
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
            w.stills[0].subject = Subject::Phrase(ddi_engine::demo::Phrase {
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

    /// Round EM: a card's chat picture reads the bundled emotes alone, a
    /// chooser's asks the providers too; once what the pictures show
    /// changes, the stills are asked again once, by their new key.
    #[test]
    fn a_chat_still_follows_the_pictures_emotes() {
        use ddi_ui::screens::options_battle;
        let log = crate::picture_emotes::tests::fake_signed_in();
        let still = |source: &str| {
            let (settings, scene) = options_battle::chat(Settings {
                twitch_chat: ddi_chat::Level::Emotes,
                ..Settings::default()
            });
            Still {
                source: source.into(),
                settings,
                size: [160, 90],
                subject: Subject::Scene(Box::new(scene)),
                live: false,
                beside: None,
                share: ddi_ui::screens::chooser::PAIR_HALF,
                foot: 0.0,
            }
        };
        let words = |st: &Stills<Never>| -> Vec<Vec<String>> {
            st.queue
                .jobs
                .iter()
                .filter_map(|j| j.chat.as_ref())
                .map(|(c, _)| match &c.source {
                    ddi_session::chat::ChatSource::Script(s) => s.emotes().into_iter().map(|(w, ..)| w).collect(),
                    _ => Vec::new(),
                })
                .collect()
        };
        let mut st: Stills<Never> = Stills::default();
        // Their owner, as the cards' and the chooser's are.
        let alive = Rc::new(());
        let cards = Wanted {
            stills: vec![still("card-still/twitch_chat")],
            owner: Rc::downgrade(&alive),
            ..Wanted::default()
        };
        st.want(&cards);
        let first = st.queue.jobs[0].key.clone();
        assert!(words(&st)[0][0].starts_with("ddi"), "the shapes before the emoji are in");
        for _ in 0..5 {
            st.follow_emotes();
        }
        assert_eq!(log.borrow().index_asked, 1);
        assert!(log.borrow().reads.is_empty(), "a card asks no provider");
        assert_eq!(st.queue.jobs.len(), 1, "asked again once");
        assert_ne!(st.queue.jobs[0].key, first);
        assert_eq!(words(&st)[0][..3], ["😂", "🔥", "❤"]);
        // Nothing moves: nothing asked again.
        let key = st.queue.jobs[0].key.clone();
        st.follow_emotes();
        assert_eq!(st.queue.jobs[0].key, key);
        // A chooser's tiles: the providers asked, the real ones first once
        // in.
        let tiles = Wanted {
            stills: vec![still("chooser-still/twitch_chat/Emotes")],
            owner: Rc::downgrade(&alive),
            ..Wanted::default()
        };
        st.want(&tiles);
        assert!(st.pending());
        for _ in 0..20 {
            st.follow_emotes();
        }
        assert_eq!(log.borrow().reads.len(), 4);
        assert!(!crate::picture_emotes::busy());
        let w = &words(&st)[0];
        assert_eq!(w.len(), 16 + 3, "{w:?}");
        assert!(!w[0].starts_with("ddi") && w[0] != "😂");
    }

    /// Code review 3 (settings-pictures, finding 5): a chooser gone with
    /// nothing owed (a `surface` closed it once its stills were in) is not
    /// asked again when what the pictures' emotes show moves: never drawn,
    /// nor the providers asked, for a closed chooser.
    #[test]
    fn a_gone_choosers_stills_are_not_asked_again_as_the_emotes_move() {
        let owner = Rc::new(());
        let mut w = wanted(&[None]);
        w.owner = Rc::downgrade(&owner);
        // As if asked and every still drawn.
        let mut s: Stills<Never> = Stills {
            owner: w.owner.clone(),
            last: Some(w),
            emotes_version: crate::picture_emotes::version(),
            ..Stills::default()
        };
        drop(owner);
        assert!(!s.tidy(), "nothing owed");
        // What the pictures show moved.
        s.emotes_version = s.emotes_version.wrapping_add(1);
        assert!(s.follow_emotes().is_empty());
        assert!(!s.stills_waiting(), "asked again for a chooser that went");
        assert!(s.last.is_none());
    }

    /// The Generated background's tiles (round CH5): drawn apart by look,
    /// palette and size, never by the field's settings; they wait for
    /// their music, asked of the shell once.
    #[test]
    fn generated_tiles_wait_for_their_music_asked_once() {
        use ddi_ui::state::settings::GeneratedBackground;
        let mut w = wanted(&[None, None, None]);
        for (i, s) in w.stills.iter_mut().enumerate() {
            s.subject = Subject::Generated;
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

    /// Round PL, phase 1 (a key that misses an input): a Battle stage's
    /// picture says its words (Out, the attack policy, a watcher's hint)
    /// in the language of the moment, which its key does
    /// not name: the language changed, the picture asked for again must
    /// be drawn again, never the one in the other language.
    #[test]
    fn a_stage_s_still_is_drawn_again_in_another_language() {
        use ddi_ui::screens::options_battle;
        use ddi_ui::screens::options_model::{OptionsModel, World};
        let model = OptionsModel::new(Settings::default(), World::default());
        let (settings, scene) = options_battle::policy(&model, 0);
        let w = Wanted {
            stills: vec![Still {
                source: "card-still/attack_policy".into(),
                settings,
                size: [400, 300],
                subject: Subject::Scene(Box::new(scene)),
                live: false,
                beside: None,
                share: ddi_ui::screens::chooser::PAIR_HALF,
                foot: 0.0,
            }],
            ..Wanted::default()
        };
        assert!(ddi_l10n::set_language("en"));
        let english = String::from(ddi_l10n::msg::room::attack_policy_spread());
        let mut q: Queue<&str> = Queue::default();
        assert!(q.want(&w).is_empty());
        assert_eq!(q.done("drawn in English").len(), 1);
        assert!(ddi_l10n::set_language("ja"));
        let japanese = String::from(ddi_l10n::msg::room::attack_policy_spread());
        let again = q.want(&w);
        assert!(ddi_l10n::set_language("en"));
        // The picture's words do differ between the two.
        assert_ne!(english, japanese);
        assert!(again.is_empty(), "the English picture came back in Japanese: {again:?}");
    }

    /// A stage's still and its words' level (round PL): Advanced's
    /// wording is not Basic's picture.
    #[test]
    fn a_stage_s_still_is_drawn_again_at_another_level() {
        use ddi_ui::screens::options_battle;
        use ddi_ui::screens::options_model::{OptionsModel, World};
        let model = OptionsModel::new(Settings::default(), World::default());
        let (settings, scene) = options_battle::policy(&model, 0);
        let w = one_still(settings, Subject::Scene(Box::new(scene)));
        let before = ddi_l10n::advanced();
        let mut q: Queue<&str> = Queue::default();
        assert!(q.want(&w).is_empty());
        assert_eq!(q.done("drawn at one level").len(), 1);
        ddi_l10n::set_advanced(!before);
        let again = q.want(&w);
        ddi_l10n::set_advanced(before);
        assert!(again.is_empty(), "the picture of the other level came back: {again:?}");
        // Back at the first, the first picture.
        assert_eq!(q.want(&w).len(), 1);
    }

    /// Round PL: a field's judgments are drawn in the words the player
    /// chose for them (the renderer reads `ddi_l10n::judgments`, as a
    /// play's HUD does): another choice, another picture.
    #[test]
    fn a_still_is_drawn_again_in_other_judgment_words() {
        use ddi_l10n::judgments::{Words, set_words, words};
        let w = one_still(Settings::default(), Subject::Field);
        let before = words();
        set_words(Words::English);
        let mut q: Queue<&str> = Queue::default();
        assert!(q.want(&w).is_empty());
        assert_eq!(q.done("drawn with English words").len(), 1);
        set_words(Words::In(ddi_l10n::find("ja").expect("Japanese")));
        let again = q.want(&w);
        set_words(before);
        assert!(again.is_empty(), "the English words came back: {again:?}");
    }

    /// Round PL: a skin replaced under the same key ([`skin_changed`]: an
    /// imported skin imported again) is never shown in its old stills.
    #[test]
    fn a_still_is_drawn_again_once_its_skin_is_replaced() {
        let settings = Settings {
            noteskin: Some("imported:mine".into()),
            ..Settings::default()
        };
        let w = one_still(settings, Subject::Field);
        let mut q: Queue<&str> = Queue::default();
        assert!(q.want(&w).is_empty());
        assert_eq!(q.done("drawn with the old skin").len(), 1);
        skin_changed("bundled:dance/another");
        assert_eq!(q.want(&w).len(), 1, "another skin's change leaves it");
        skin_changed("imported:mine");
        let again = q.want(&w);
        assert!(again.is_empty(), "the old skin's picture came back: {again:?}");
    }

    /// One still of `subject` with `settings` (a card's, 400 by 300).
    fn one_still(settings: Settings, subject: Subject) -> Wanted {
        Wanted {
            stills: vec![Still {
                source: "card-still/a-row".into(),
                settings,
                size: [400, 300],
                subject,
                live: false,
                beside: None,
                share: ddi_ui::screens::chooser::PAIR_HALF,
                foot: 0.0,
            }],
            ..Wanted::default()
        }
    }

    /// A skin load that is in at once.
    struct Instant;

    impl SkinLoad for Instant {
        type Skin = ();
        fn poll(&mut self) -> Option<Option<()>> {
            Some(Some(()))
        }
    }

    /// The stills' preview's skin readied for `settings`, as a step of
    /// drawing ahead readies it.
    fn readied(settings: &Settings) -> Stills<Instant> {
        let mut s: Stills<Instant> = Stills::default();
        let options = crate::field_preview_options(settings);
        let want = crate::field_preview_skin(settings, &options);
        let layout = want.layout();
        s.skin.want(want, layout);
        assert!(matches!(s.skin.step(|_, _, _| Instant), Some(Some(()))));
        assert!(s.skin_kept());
        s
    }

    /// Round PA2: gameplay lets go of the skin drawing ahead readied, ready
    /// or not (a play holds no second copy of a skin through its prompt,
    /// its play and its results), while a shut for an input keeps it (the
    /// next second goes on with it), and a screen's own stills (the
    /// prompt's choosers) keep theirs; what was being drawn ahead is put
    /// back where it stopped.
    #[test]
    fn gameplay_lets_go_of_the_skin_drawn_ahead_with() {
        let settings = Settings::default();
        let mut s = readied(&settings);
        s.queue.set_ahead(jobs_of(&pictures("chooser-still/row", 3, 0)));
        s.set_ahead_open(true);
        assert!(s.ahead_wants_frames());
        // An input: shut, the skin kept.
        s.set_ahead_open(false);
        assert!(s.skin_kept(), "a shut for an input keeps the skin");
        s.set_ahead_open(true);
        // A play while a still is being drawn ahead: shut, the skin let
        // go, the still put back first.
        assert!(s.queue.pull_ahead(|_| true));
        s.set_play(true);
        assert!(!s.ahead_wants_frames());
        assert!(!s.skin_kept(), "the skin drawing ahead readied, let go");
        assert_eq!(s.ahead_left(), 3, "drawing ahead goes on after, where it stopped");
        assert_eq!(
            s.queue.ahead.front().map(|j| j.source.as_str()),
            Some("chooser-still/row/0")
        );
        // After the play it opens again, the skin read again for it.
        s.set_play(false);
        s.set_ahead_open(true);
        assert!(s.ahead_wants_frames());
        // A skin being read when the play begins is given up too.
        let mut s = readied(&settings);
        s.skin = SkinSlot::default();
        let options = crate::field_preview_options(&settings);
        let want = crate::field_preview_skin(&settings, &options);
        let layout = want.layout();
        s.skin.want(want.clone(), layout.clone());
        s.skin.begin(|_, _, _| Instant);
        assert!(s.skin.loading() || want.key.is_none());
        s.set_play(true);
        assert!(!s.skin_kept(), "a skin being read, given up");
        // A screen's own still waiting (a chooser over the prompt): its
        // skin stays for it.
        let mut s = readied(&settings);
        s.queue.want(&pictures("chooser-still/row", 1, 90));
        assert!(s.queue.shown_pending());
        s.set_play(true);
        assert!(s.skin_kept(), "a screen's own still keeps its skin");
    }

    /// A still drawn ahead in another skin than the one before: that one
    /// stays on the stills' preview until its own is put on, which finds
    /// its textures there where they are the same.
    #[test]
    fn the_skin_before_stays_until_the_next_is_put_on() {
        let mut s = readied(&Settings::default());
        let mut job = jobs_of(&pictures("chooser-still/row", 1, 0)).remove(0);
        job.want.key = Some("bundled:Delta".into());
        assert!(s.skin.shown().is_some_and(|(w, _)| *w != job.want));
        s.queue.set_ahead(vec![job]);
        s.set_ahead_open(true);
        assert!(s.take_ahead());
        assert!(s.queue.next().is_some_and(|j| j.ahead));
        assert!(
            s.skin_kept() && !s.release,
            "there until the next is put on"
        );
    }

    /// Round S6A (simplification 3): a skin still being put on the
    /// stills' preview is let go with the slot when nothing is wanted
    /// any more, as at every other place the slot is let go: nothing
    /// holds it after, nor says it is held.
    #[test]
    fn a_skin_being_put_on_is_let_go_with_its_slot() {
        let settings = Settings::default();
        let mut s = readied(&settings);
        s.staging = Some(Box::new(|_, _, _, _| false));
        s.want(&Wanted::default());
        assert!(s.staging.is_none(), "its staging let go");
        assert!(!s.skin_kept(), "no skin said held");
    }

    /// The stills' preview's skin readied for drawing ahead with `want`,
    /// its list drawn (round PA3).
    fn listed_with(want: SkinWant) -> Stills<Instant> {
        let mut s: Stills<Instant> = Stills::default();
        let layout = want.layout();
        s.skin.want(want, layout);
        assert!(matches!(s.skin.step(|_, _, _| Instant), Some(Some(()))));
        s.ahead_skin = true;
        s.queue.set_ahead(Vec::new());
        assert_eq!(s.ahead_left(), 0);
        s
    }

    fn still_want() -> (Wanted, SkinWant) {
        let w = pictures("card-still", 1, 0);
        let want = job_of(&w.stills[0]).want;
        (w, want)
    }

    /// Round S6A: a list made a part a frame is not done before its last
    /// part, however far drawing ahead got: its skin kept, frames wanted
    /// for the next part; a part put after the others keeps the place on
    /// the list.
    #[test]
    fn a_list_made_in_parts_is_done_with_its_last() {
        let (_, want) = still_want();
        let mut s = listed_with(want);
        s.begin_ahead(&[], false);
        s.set_ahead_open(true);
        assert_eq!(s.ahead_left(), 0);
        assert!(s.ahead_wants_frames(), "frames for the next part");
        s.let_go_once_listed();
        assert!(s.skin_kept(), "kept until the list is all there");
        s.extend_ahead(&pictures("chooser-still/row", 2, 0).stills, false);
        assert_eq!(s.ahead_left(), 2);
        s.extend_ahead(&pictures("chooser-still/more", 1, 0).stills, true);
        assert_eq!(s.ahead_left(), 3);
        let order: Vec<&str> = s.queue.ahead.iter().map(|j| j.source.as_str()).collect();
        assert!(order[2].starts_with("chooser-still/more"), "{order:?}");
        s.queue.ahead.clear();
        assert!(!s.ahead_wants_frames());
        s.let_go_once_listed();
        assert!(!s.skin_kept(), "let go once the last part is drawn");
    }

    /// Round PA3: once the list drawn ahead is done, the stills' preview
    /// lets go of the skin it readied for it, the stills kept; a list made
    /// again reads it again.
    #[test]
    fn the_skin_drawn_ahead_with_is_let_go_once_the_list_is_done() {
        let (_, want) = still_want();
        let mut s = listed_with(want.clone());
        // Something left on the list: kept.
        s.queue.set_ahead(jobs_of(&pictures("chooser-still/row", 2, 0)));
        s.let_go_once_listed();
        assert!(s.skin_kept(), "the list not done");
        // Done: let go.
        s.queue.set_ahead(Vec::new());
        s.let_go_once_listed();
        assert!(!s.skin_kept(), "let go once the list is done");
        // A skin a screen's still readied (not drawing ahead's): kept.
        let mut s = listed_with(want);
        s.ahead_skin = false;
        s.let_go_once_listed();
        assert!(s.skin_kept(), "a screen's skin");
    }

    /// Round PA3: never a skin a screen uses: a still a screen asked for
    /// waiting (a chooser's tiles, the prompt's choosers), a chooser's
    /// live tile, or the stills the screens ask for drawn with it
    /// (Settings' cards).
    #[test]
    fn a_skin_a_screen_uses_is_never_let_go_once_listed() {
        let (w, want) = still_want();
        // A still asked for, waiting to be drawn.
        let mut s = listed_with(want.clone());
        s.queue.want(&pictures("chooser-still/row", 1, 90));
        assert!(s.queue.shown_pending());
        s.let_go_once_listed();
        assert!(s.skin_kept(), "a still waiting");
        // A chooser's live tile.
        let mut s = listed_with(want.clone());
        s.live.push(Live {
            job: job_of(&w.stills[0]),
            preview: None,
            skin: SkinSlot::default(),
            registered: None,
            generated: None,
            since: None,
            hand: HandDraw::default(),
            staging: None,
            touch: Default::default(),
            chat: None,
            chat_since: None,
            shows: None,
            others: Default::default(),
        });
        s.let_go_once_listed();
        assert!(s.skin_kept(), "a live tile");
        // The stills shown drawn with it (Settings' cards): kept, and
        // asked no more of once decided.
        let mut s = listed_with(want);
        s.last = Some(w);
        s.let_go_once_listed();
        assert!(s.skin_kept(), "the stills shown drawn with it");
        assert!(!s.ahead_skin);
        // Another skin shown: the one drawn ahead with goes.
        let mut s = listed_with(SkinWant {
            key: Some("bundled:Delta".into()),
            ..still_want().1
        });
        s.last = Some(pictures("card-still", 1, 0));
        s.let_go_once_listed();
        assert!(!s.skin_kept(), "the stills shown drawn with another skin");
    }

    /// A chooser's live tile, as `want` makes one.
    fn live_tile(job: Job) -> Live<Instant> {
        Live {
            job,
            preview: None,
            skin: SkinSlot::default(),
            registered: None,
            generated: None,
            since: None,
            hand: HandDraw::default(),
            staging: None,
            touch: Default::default(),
            chat: None,
            chat_since: None,
            shows: None,
            others: Default::default(),
        }
    }

    /// Code review 4, finding 1: while a chooser's live tiles show, a
    /// still drawn ahead is drawn only where the frame's share has credit
    /// for it, as without them. Counted over 120 frames of a fake clock at
    /// 60 Hz, each still drawn ahead charged 20 ms.
    #[test]
    fn live_tiles_never_let_drawing_ahead_past_its_share() {
        let steps = |live: bool| {
            let settings = Settings::default();
            let mut s = readied(&settings);
            let now = Rc::new(std::cell::Cell::new(0.0));
            let t = now.clone();
            s.set_host_clock(Rc::new(move || t.get()));
            let w = pictures("chooser-still/row", 40, 0);
            s.queue.set_ahead(jobs_of(&w));
            if live {
                s.live.push(live_tile(job_of(&pictures("chooser-still/tile", 1, 7).stills[0])));
            }
            s.set_ahead_open(true);
            let mut n = 0;
            for _ in 0..120 {
                now.set(now.get() + 1.0 / 60.0);
                let still = s.ahead_turn();
                let front = s.queue.jobs.front().is_some_and(|j| j.ahead);
                if still && front {
                    n += 1;
                    s.share.credit -= 0.020;
                }
            }
            n
        };
        let alone = steps(false);
        let with_live = steps(true);
        assert!(alone > 0 && alone <= 120 * 4 / 20 + 1, "{alone}");
        assert_eq!(with_live, alone, "live tiles showing");
    }

    /// A scene with a dancing hand (as `hand_scene`'s tests make one).
    fn hand_scene() -> Scene {
        use ddi_engine::demo::scene::{Framing, SceneKind, SceneNote};
        const B: i64 = 48;
        let pat: &[(i64, u8)] = &[(0, 0), (B / 2, 1), (B, 2), (3 * B / 2, 3), (3 * B, 0), (3 * B, 3)];
        let notes = (0..2)
            .flat_map(|k| {
                pat.iter().map(move |&(t, lane)| SceneNote {
                    tick: B + k * 4 * B + t,
                    lane,
                    kind: SceneKind::Tap,
                })
            })
            .collect();
        let mut s = Scene::new(150.0, notes, Vec::new(), 4 * B, B + 4 * B + 3 * B, Framing::Screen);
        s.from = B + 4 * B;
        s.hand = Some(SceneHand::Frame);
        s
    }

    /// Code review 4, finding 2: a scene's hand half prepared that nothing
    /// asks for any more (its chooser given up, the list drawn ahead made
    /// again without it) never keeps frames coming.
    #[test]
    fn a_hand_loop_nobody_asks_for_any_more_never_keeps_frames_coming() {
        use crate::hand_scene::Prepared;
        let scene = hand_scene();
        let clock = {
            let start = std::time::Instant::now();
            move || start.elapsed().as_secs_f64()
        };
        for how in ["the chooser given up", "the list made again"] {
            let settings = Settings::default();
            let mut s = readied(&settings);
            assert!(matches!(s.passes.hands.get(&scene, "dance-single", &clock), Prepared::Waiting));
            assert!(s.passes.hands.preparing());
            // Asked for by what is drawn: it counts.
            let named = [(&scene, "dance-single".to_string())];
            assert!(s.passes.hands.preparing_any(&named));
            match how {
                "the chooser given up" => {
                    s.want(&Wanted::default());
                }
                _ => s.set_ahead(&[]),
            }
            assert!(!s.queue.pending());
            assert_eq!(s.live(), 0);
            assert!(!s.passes.hands.preparing(), "{how}: let go");
            assert!(!s.pending(), "{how}: an idle shell asks for no frames");
        }
    }

    /// Code review 4, finding 5: the share is a quarter of the time, not
    /// of a frame: over two seconds, as many stills of 20 ms drawn ahead
    /// at 120 Hz as at 60 Hz, and no more at 30 Hz.
    #[test]
    fn the_share_is_a_part_of_the_time_whatever_the_frame_rate() {
        let steps = |hz: f64| {
            let settings = Settings::default();
            let mut s = readied(&settings);
            let now = Rc::new(std::cell::Cell::new(0.0));
            let t = now.clone();
            s.set_host_clock(Rc::new(move || t.get()));
            s.queue.set_ahead(jobs_of(&pictures("chooser-still/row", 400, 0)));
            s.set_ahead_open(true);
            let mut n = 0usize;
            for _ in 0..(2.0 * hz) as usize {
                now.set(now.get() + 1.0 / hz);
                if s.ahead_turn() && s.queue.jobs.front().is_some_and(|j| j.ahead) {
                    n += 1;
                    s.share.credit -= 0.020;
                }
            }
            n
        };
        let (at30, at60, at120, at240) = (steps(30.0), steps(60.0), steps(120.0), steps(240.0));
        assert!((23..=25).contains(&at60), "{at60}");
        assert!(at120.abs_diff(at60) <= 1, "{at120} at 120 Hz, {at60} at 60 Hz");
        assert!(at240.abs_diff(at60) <= 1, "{at240} at 240 Hz, {at60} at 60 Hz");
        assert!(at30 <= at60, "{at30} at 30 Hz");
    }

    /// Code review 4: a pair drawn ahead is passed over where either of
    /// its parts would ask for what is not here (the right one too).
    #[test]
    fn a_pair_drawn_ahead_is_passed_over_for_either_part() {
        let mut w = wanted(&[Some("bundled:Infinito"), Some("bundled:Delta")]);
        let delta = w.stills[1].clone();
        w.stills[0].beside = Some(Box::new(delta));
        let pair = job_of(&w.stills[0]);
        let Some(Compose::Pair(parts)) = &pair.compose else {
            panic!("a pair");
        };
        for refused in [parts[0].key.clone(), parts[1].key.clone()] {
            let mut q: Queue<u32> = Queue::default();
            q.set_ahead(vec![pair.clone()]);
            assert!(!q.pull_ahead(|j| j.key != refused), "{refused}");
            assert!(q.jobs.is_empty());
        }
        let mut q: Queue<u32> = Queue::default();
        q.set_ahead(vec![pair.clone()]);
        assert!(q.pull_ahead(|_| true));
        assert_eq!(q.jobs.len(), 3);
    }
}
