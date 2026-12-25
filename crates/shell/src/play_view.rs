//! A play drawn, for both shells (the web's `game_loop.rs`, desktop's
//! `play/view.rs`): the field's renderer, the noteskin and its Lua, the
//! song's pictures and background changes, its movies and its scripts'
//! (plan `phase-8-gaps`, step 3), a work's layers, the song's
//! scripted backgrounds and foregrounds, the generated background, the
//! dancing hand and the lyrics, all drawn in one frame body
//! ([`PlayView::draw`]).
//!
//! Each shell brings its platform's parts through [`PlayHost`]: the
//! decoded pictures ([`StageContent`]), the movie decks ([`Deck`]), the
//! log, the text it draws and the lyrics' rasterizer. It keeps its own
//! surface and what it reads of the frame.

use std::rc::Rc;

use ddi_actor::background::{Entrance, Reveal};
use ddi_engine::lyrics::LyricTrack;
use ddi_engine::sprites::{SpriteSource, SpriteTrack};
use ddi_library::backgrounds::{self, BgImage, BgSegment, Foreground, LAYERS};
use ddi_platform::video::{GuardAction, Second};
use ddi_platform::{AudioBackend, HostTime};
use ddi_render::noteskin::{NoteLayer, NoteskinPlay};
use ddi_render::{
    Backdrop, BackgroundPipeline, DrawList, Painter, RenderOptions, Renderer, RunRasterizer,
};
use ddi_session::backgrounds::{FpsMeter, FrameShape, MovieGuard};
use ddi_session::movies::{BackdropTextures, Clip};
use ddi_session::play::{Inputs, PlaySession};
use ddi_session::scripted::Failure;
use ddi_ui::state::settings::{BackgroundFrame, VideoMode};

use crate::generative::{Generated, Want};
use crate::scripted::{ScriptView, draw_layers};
use crate::stage::{StageContent, StageView, upload_noteskin};

/// A shell's movies (the song's, or its scripts'): its decoders under the
/// rules both shells share (`ddi_session::movies::MovieSlots`), the
/// textures it makes and the frames it shows.
pub trait Deck: Default {
    /// Opens, feeds and closes decoders for song second `t` on the
    /// background `layers`, and shows the frames due on `background`.
    fn update(
        &mut self,
        layers: &[Vec<BgSegment>],
        t: f64,
        background: &mut BackgroundPipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    );

    /// Opens, feeds and closes decoders for a song's scripts' movies drawn
    /// now (`clips`) and puts the frames due on `background`: the movies
    /// shown, `(file, its id there)`.
    fn update_clips(
        &mut self,
        clips: &[Clip],
        background: &mut BackgroundPipeline,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> Vec<(String, usize)>;

    /// The probed movie's picture shape: `Err(true)` while the probe runs.
    fn picture_aspect(&mut self) -> Result<f32, bool>;

    /// Closes every decoder (the song ended).
    fn stop(&mut self);

    /// Stops for good (the session is over).
    fn reset(&mut self);

    /// What a movie draws on `layers` now, for the automatic setting.
    fn drawing(&self, layers: &[Vec<BgSegment>]) -> Option<usize>;

    /// A frame of a movie has been shown this session.
    fn shown_any(&self) -> bool;

    /// Changes whenever [`Deck::shown_ids`] would.
    fn version(&self) -> u64;

    /// The movie textures that hold a frame of this run.
    fn shown_ids(&self) -> Vec<(BgImage, usize)>;

    /// Whether the song's opening movie is expected to play.
    fn opening_plays(&self, first: &[BgSegment]) -> bool;

    /// Frames that came late, so far.
    fn late(&self) -> u64;

    /// Does what the automatic setting's rule says.
    fn obey(&mut self, action: GuardAction);
}

/// No movies: a shell built without them.
#[derive(Default)]
pub struct NoMovies;

impl Deck for NoMovies {
    fn update(
        &mut self,
        _: &[Vec<BgSegment>],
        _: f64,
        _: &mut BackgroundPipeline,
        _: &wgpu::Device,
        _: &wgpu::Queue,
    ) {
    }

    fn update_clips(
        &mut self,
        _: &[Clip],
        _: &mut BackgroundPipeline,
        _: &wgpu::Device,
        _: &wgpu::Queue,
    ) -> Vec<(String, usize)> {
        Vec::new()
    }

    fn picture_aspect(&mut self) -> Result<f32, bool> {
        Err(false)
    }

    fn stop(&mut self) {}

    fn reset(&mut self) {}

    fn drawing(&self, _: &[Vec<BgSegment>]) -> Option<usize> {
        None
    }

    fn shown_any(&self) -> bool {
        false
    }

    fn version(&self) -> u64 {
        0
    }

    fn shown_ids(&self) -> Vec<(BgImage, usize)> {
        Vec::new()
    }

    fn opening_plays(&self, _: &[BgSegment]) -> bool {
        false
    }

    fn late(&self) -> u64 {
        0
    }

    fn obey(&mut self, _: GuardAction) {}
}

/// A stretch of the frame body, for a shell that times them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lap {
    /// Decoded pictures going up to the GPU.
    Upload,
    /// Background movies.
    Movies,
    /// What is built before the field: generated background, skin,
    /// layers and scripts.
    Scene,
    /// The dancing hand: its preparation and its picture.
    Hand,
    /// The field's passes recorded.
    Render,
    /// What is drawn over the play (a stage's miniatures' words, a paged
    /// grid's page, the lines, the warnings; the lyrics): worked out and
    /// recorded by the 2D pass.
    Overlay,
}

/// A link shown in the battle's place ([`PlayView::stage_links`], tests
/// and pictures only): from a seat to a seat (none: the local player),
/// `age` seconds after its commitment in every frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StagedLink {
    pub from: Option<usize>,
    pub to: Option<usize>,
    pub age: f32,
    pub chained: bool,
}

/// What a shell brings to its plays' drawing.
pub trait PlayHost {
    /// A picture it decoded: the song's backgrounds, a skin's images, a
    /// work's layers' contents, the scripts' images and texts. A
    /// picture's last owner may close it.
    type Image: StageContent;
    /// Its movie decoders.
    type Deck: Deck;

    /// The skin `key`'s Lua stopped, by its own fault (`why`): held
    /// against the skin.
    fn lua_stopped(&mut self, key: &str, why: &str);

    /// Draws the texts the scripts show and the shell has not drawn yet
    /// (white, as a work's layers' text is), for
    /// [`ScriptView::add_text`]: now, or in a later frame.
    fn draw_texts(&mut self, scripts: &mut ScriptView<Self::Image>);

    /// A picture copied to the GPU in this frame's commands, kept until
    /// they are submitted where the copy happens then.
    fn uploaded(&mut self, _image: Self::Image) {}

    /// The text the lyrics are drawn with, once there is one.
    fn text(&mut self) -> Option<Box<dyn RunRasterizer>>;

    /// Host seconds now (the hand's budget).
    fn seconds(&self) -> f64;

    /// A measured refresh rate as the shell has it.
    fn snap_refresh(&self, hz: f64) -> f64 {
        hz
    }

    /// The frame body finished `lap`.
    fn lap(&mut self, _lap: Lap) {}

    /// The field's passes are about to be recorded on `encoder`.
    fn before_render(&mut self, _device: &wgpu::Device, _encoder: &wgpu::CommandEncoder) {}

    /// Starts fetching a chat emote's image (`crate::chat`): its address,
    /// decoded off the frame to [`crate::chat::decode_size`] and handed
    /// back by [`PlayHost::take_emotes`]; false where this shell cannot
    /// (the fetch fails at once).
    fn fetch_emote(&mut self, _fetch: &ddi_chat::cache::Fetch) -> bool {
        false
    }

    /// The chat's emote images fetched since the last frame (`None`: the
    /// fetch failed).
    fn take_emotes(&mut self) -> Vec<(ddi_chat::cache::Fetch, Option<crate::chat::Decoded>)> {
        Vec::new()
    }

    /// The address of the game's own `emotes/` folder, ending in `/`, the
    /// chat's emoji drawn from (round EM2, `ddi_chat::emoji`): desktop's
    /// assets folder, the web's site; none where this shell has none (an
    /// emoji then draws nothing, as an emote whose image never comes).
    fn emoji_base(&self) -> Option<String> {
        None
    }
}

/// What a frame is drawn into.
pub struct Target<'a> {
    /// The view the scene draws through.
    pub view: &'a wgpu::TextureView,
    /// The plain view skins blend through, where there is one.
    pub plain: Option<&'a wgpu::TextureView>,
    /// Its pixels.
    pub size: [u32; 2],
    /// The format the hand and the lyrics draw in: the plain view's,
    /// else the view's.
    pub format: wgpu::TextureFormat,
}

/// When a frame is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Host time now.
    pub now: HostTime,
    /// The refresh the frame is for, when the shell knows it; else the
    /// session predicts it.
    pub present: Option<HostTime>,
    /// A second that ended with this frame ([`PlayView::tick`]).
    pub second: Option<Second>,
}

/// How a frame sits on the screen.
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    /// Target pixels to a logical pixel.
    pub ratio: f32,
    /// The quit button shows, clear of these insets (logical pixels:
    /// top, right, bottom, left).
    pub quit: Option<[f32; 4]>,
    /// The lyrics are drawn over the play.
    pub lyrics: bool,
    /// A touch screen: what a key does is said as what a tap does.
    pub touch: bool,
    /// The touch controls (plan `touch-controls`): placed while
    /// a play is played, drawn while touch is the input source.
    pub controls: Option<crate::touch_controls::TouchSpec>,
}

/// What a frame drew that the shell reads.
#[derive(Clone, Debug)]
pub struct Drawn {
    /// The song second drawn.
    pub song_time: f64,
    /// Where the quit button is (logical pixels: middle and radius),
    /// while it shows.
    pub quit_at: Option<[f32; 3]>,
    /// Where a tap or a click cycles a stage's attack policy (logical
    /// pixels: left, top, right, bottom), while its label shows: the
    /// shell sends `ddi_session::play::TOUCH_POLICY_CONTROL` for a press
    /// there.
    pub policy_at: Option<[f32; 4]>,
    /// Where the music's volume takes a press, while it shows (with the
    /// quit button): the shell hands its edges to
    /// [`PlayView::volume_edges`], never to the play.
    pub volume_at: Option<crate::play_volume::VolumeAt>,
    /// A watched stage's fields a tap or a click follows (logical
    /// pixels: left, top, right, bottom), each with the seat it follows
    /// (none: back to every field): the shell sends
    /// `ddi_session::play::TOUCH_WATCH_CONTROL` and the seat (or
    /// `TOUCH_WATCH_ALL`) for a press there, the first that holds it.
    pub watch_at: Vec<(Option<usize>, [f32; 4])>,
    /// Where a tap or a click skips a stage the player is out of to its
    /// results, while that shows: the shell sends
    /// `ddi_session::play::TOUCH_SKIP_CONTROL` for a press there.
    pub skip_at: Option<[f32; 4]>,
    /// The touch controls placed this frame (logical pixels), drawn or
    /// not: the shell's presses land on them
    /// (`ddi_ui::touch_controls::Controls::lane_at`).
    pub touch: Option<ddi_ui::touch_controls::Controls>,
    /// The receptors' row (logical pixels): its middle down the screen,
    /// and how far it was lifted above the touch controls (round DE).
    pub receptors: [f32; 2],
}

/// The status line's quiet words while a stage is watched (`w`): who is
/// followed (`name`), or, for a stage's first seconds, how to follow
/// someone (`paged`: the fields come in pages); and on a touch screen,
/// throughout (feedback round P2), how to follow one by a tap, in place of
/// the keys' hint ("Tap a field to follow it"). The first, then the tap's.
pub(crate) fn watch_label(
    w: &ddi_session::play::WatchView,
    name: Option<&str>,
    touch: bool,
    paged: bool,
) -> (Option<String>, Option<String>) {
    use ddi_l10n::msg::room as m;
    let tap = (touch && !w.over && !w.ended).then(|| m::watch_tap_hint().into());
    let said = match w.focus {
        Some(_) => name.map(|n| m::watch_following(n).into()),
        None if w.why.spectates()
            && !touch
            && w.age < ddi_session::play::WATCH_HINT_SECONDS
            && !w.over =>
        {
            Some(if paged { m::watch_hint_pages() } else { m::watch_hint() }.into())
        }
        None => None,
    };
    (said, tap)
}

/// A watched stage as the last frame drew it
/// ([`PlayView::watch_drawn`]): for the shells' debug state and tests,
/// so that they need no pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct WatchDrawn {
    /// `grid` (every field over the whole screen), `focus` (one
    /// competitor's field large, the others beside), or a player's own
    /// field after they are out of the stage: `out` (their life ran out)
    /// or `left` (they left its play: a forfeit).
    pub view: &'static str,
    /// The seat followed.
    pub focus: Option<usize>,
    /// The fields' lane, logical pixels, and their slots (the seat each
    /// shows and its field's band, logical pixels: left, top, right,
    /// bottom), the large one's last.
    pub lane: f32,
    pub fields: Vec<(usize, [f32; 4])>,
    /// The status line's label and moment as worded.
    pub label: Option<String>,
    /// The quiet words after the label (a touch screen's "Tap a field to
    /// follow it" while one is followed).
    pub note: Option<String>,
    /// The cap after the label while one is followed (what follows the
    /// next player: "tab", a pad's shoulder's name), where it was asked
    /// for (none on a touch screen).
    pub follow_key: Option<String>,
    pub cue: Option<String>,
    /// The attack warnings drawn on the grid's fields: their seats.
    pub warned: Vec<usize>,
    /// The mark over the player's own field (Out, Left the stage) and
    /// the skip's words, while they watch a stage they are out of.
    pub mark: Option<String>,
    /// A paged grid's page (from 1) and pages.
    pub page: Option<(usize, usize)>,
    pub skip: Option<String>,
    /// The stage is decided: its results follow.
    pub over: bool,
    /// Each field's rung as drawn (`fields`' order, the large one's
    /// last; 0 the stage's chart), the largest of the fields' view
    /// delays (seconds) and what changed from frame to frame
    /// ([`WatchTrace`]).
    pub rungs: Vec<u8>,
    pub delay: f64,
    pub trace: WatchTrace,
    /// The stage's song second the frame was drawn for, and the second
    /// of its own the followed competitor's field shows (its view delay
    /// behind the song's: `FieldFeed::view_time`); none where nobody is
    /// followed.
    pub song: f64,
    pub followed_at: Option<f64>,
    /// The song second the background, its movies, the song's scripts
    /// and the lyrics were drawn for: the stage's, whoever is followed.
    pub scene_at: f64,
    /// The followed competitor's name plate on their field
    /// (`crate::battle_cue::draw_followed`): who it says they are.
    pub plate: Option<crate::battle_cue::Followed>,
}

/// A watched stage's frames counted as they went, for catching a flicker
/// (the feedback round I): the frames drawn; the times a place showed
/// another seat while the view, its page and its arrangement stayed (a
/// paged grid's pages are in the room's order since `grid-pages-v1`, so
/// only the turns of too few slots and the rivals of a large field
/// change hands); the times a field's rung changed against its steps
/// taken; and the times the view itself changed (followed, the page, the
/// arrangement).
/// A watched frame's view: the seat followed, the page and the slots.
type TraceView = (Option<usize>, Option<(usize, usize)>, usize);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WatchTrace {
    pub frames: u64,
    pub seat_changes: u64,
    pub rung_changes: u64,
    pub steps: u64,
    pub view_changes: u64,
    /// The last frame's view, places' seats and each seat's rung.
    last: Option<(TraceView, Vec<usize>)>,
    rungs: std::collections::HashMap<usize, u8>,
}

impl WatchTrace {
    /// A frame drawn: the seat followed, the page, the slots' count, the
    /// places' seats and each field's `(seat, rung)`, and the steps the
    /// feeds hold.
    fn frame(
        &mut self,
        view: TraceView,
        seats: Vec<usize>,
        rungs: &[(usize, u8)],
        steps: u64,
    ) {
        self.frames += 1;
        match &self.last {
            Some((v, before)) if *v == view => {
                self.seat_changes +=
                    before.iter().zip(&seats).filter(|(a, b)| a != b).count() as u64;
            }
            Some(_) => self.view_changes += 1,
            None => {}
        }
        for &(seat, rung) in rungs {
            if self.rungs.insert(seat, rung).is_some_and(|r| r != rung) {
                self.rung_changes += 1;
            }
        }
        self.steps = steps;
        self.last = Some((view, seats));
    }
}

/// A skin readied for a play: the skin, its images by texture index
/// (`None` for built-in art) and the key its Lua's stops count against.
pub type Skin<I> = (NoteskinPlay, Vec<Option<I>>, String);

/// The play field's drawing (module doc).
pub struct PlayView<H: PlayHost> {
    /// The shell's own parts.
    pub host: H,
    pub renderer: Renderer,
    pub dance: crate::dance::Preview,
    /// The song's background movies.
    pub movies: H::Deck,
    /// Its scripts' movies, decoded while drawn, their frames on the
    /// scripts' converter.
    pub script_movies: H::Deck,
    pub fps: FpsMeter,
    /// The display's refresh rate as the system says it, until frames
    /// have measured it.
    pub refresh_hint: Option<f64>,
    noteskin: Option<NoteskinPlay>,
    /// What the skin's Lua stops count against.
    noteskin_key: String,
    /// What a play's first frames would stop to make is made (for the
    /// skin set last).
    warmed: bool,
    /// The song's pictures on the GPU by what they show (renderer ids),
    /// and those decoded waiting for it.
    pictures: Vec<(BgImage, usize)>,
    pending: Vec<(BgImage, H::Image)>,
    /// The background changes, a schedule per layer.
    schedule: [Vec<BgSegment>; LAYERS],
    /// Image and movie textures for the backdrop, rebuilt when either
    /// changes, and what the last frame drew.
    backdrop_textures: BackdropTextures,
    backdrop_drawn: Backdrop,
    frame_shape: FrameShape,
    video: VideoMode,
    /// The automatic setting's rule, and the refresh rate measured
    /// before the play started.
    guard: MovieGuard,
    /// The dancing hand giving way when the play runs late
    /// (`ddi_session::hand_load`), and the main-thread time each play
    /// frame burns on purpose (ms; a testing aid, [`PlayView::set_load_ms`]).
    hand_load: ddi_session::hand_load::HandLoad,
    load_ms: f64,
    /// The play's frames drawn, for its end in the log
    /// (`crate::play_log::over`).
    frames: crate::play_log::Frames,
    /// Time the movies took this second (sum, longest, frames they ran
    /// in), ms, and the last full second's (mean, longest).
    video_ms: (f64, f64, u32),
    video_ms_last: (f64, f64),
    /// A work's back and mask layers, and their own quads in the last
    /// frame.
    stage: StageView<H::Image>,
    stage_drawn: (usize, usize),
    /// What is drawn as skins' quads changed since the renderer was told.
    skins_changed: bool,
    /// The song's scripts, why they stopped, the quads they drew in the
    /// last frame they ran, and the sounds they played since the shell
    /// last took them.
    scripts: ScriptView<H::Image>,
    scripts_stopped: Option<Failure>,
    scripts_drawn: (usize, usize),
    sounds_due: Vec<String>,
    /// The chart's lyrics (none when it has none or they are not shown),
    /// the lines the last frame drew, and the 2D pass they are drawn by.
    lyrics: Option<LyricTrack>,
    lyrics_shown: Vec<String>,
    overlay: Option<(Painter, DrawList)>,
    /// A room host's chat behind the play (`crate::chat`), drawn by the
    /// overlay's painter into the layer the backdrop shows.
    chat: Option<crate::chat::ChatView>,
    /// A stage's opponents' words (`crate::opponents`: "Out", "Stage
    /// won"), once worded.
    shown_words: Option<[String; 6]>,
    /// Where the last frame put the opponents' miniatures, if it did,
    /// and whether a battle's moment was shown in their status line.
    fields_drawn: Option<crate::opponents::Fields>,
    /// The music's volume beside the quit button (`crate::play_volume`).
    volume: crate::play_volume::PlayVolume,
    /// The touch controls' lights, and what this frame draws of them.
    touch: crate::touch_controls::TouchView,
    touch_frame: Option<crate::touch_controls::TouchFrame>,
    /// The receptors' row this frame (logical pixels): its middle down
    /// the screen, and how far it was lifted above the touch controls
    /// (round DE; 0 where it stands where it always does).
    receptors: [f32; 2],
    fields_cue: bool,
    /// "Last standing" or "Stage won" as the last frame's status line
    /// said it.
    standing_drawn: Option<String>,
    /// How the last frame's miniatures said their scores.
    fields_score: crate::opponents::ScoreShown,
    /// The miniatures' places as last arranged, and what they were
    /// arranged for (the slots never move: arranged again only when the
    /// field, the screen or what they keep clear of changes).
    /// (What they keep clear of beside the key.) The lines of who attacks
    /// whom between them, routed once while they stay
    /// (`crate::attack_links::Routes`).
    fields_for: Option<(FieldsKey, Vec<[f32; 4]>, Option<crate::opponents::Fields>)>,
    routes: crate::attack_links::Routes,
    /// The miniatures' names and scores as last worded.
    memo: crate::opponents::Memo,
    /// The miniatures' judgments' flashes and lanes' locks of this frame,
    /// their room kept from frame to frame.
    mini_flashes: crate::opponents::Flashes,
    mini_locks: crate::opponents::Locks,
    /// A large field's slots: the opponents that matter to the player
    /// now (`crate::rivals`), kept from frame to frame.
    rivals: crate::rivals::Rivals,
    /// A paged grid's page and pages, from 0.
    page: Option<(usize, usize)>,
    /// The miniatures the last frame drew, each from its feed's frame.
    minis_drawn: usize,
    /// The last frame's attack warning and waiting line
    /// (`crate::battle_cue`), if it drew them.
    attack_drawn: Option<crate::battle_cue::Cue>,
    waiting_drawn: bool,
    /// The last frame's attack policy label: the policy and where a tap
    /// cycles it, target pixels (`crate::battle_cue::policy_area`).
    policy_drawn: Option<(ddi_session::battle::Targeting, [f32; 4])>,
    /// The last frame's chart line (`crate::battle_cue::draw_chart`): the
    /// chart's words and how bright its step still showed.
    chart_drawn: Option<(String, f32)>,
    /// The followed competitor's name plate as the last frame drew it.
    plate_drawn: Option<crate::battle_cue::PlateDrawn>,
    /// The last frame's lines and outlines of who attacks whom
    /// (`crate::attack_links`).
    links_drawn: Vec<crate::attack_links::Shown>,
    /// Links shown in the battle's place ([`PlayView::stage_links`]:
    /// tests and pictures).
    staged_links: Option<Vec<StagedLink>>,
    /// A watched stage as the last frame drew it.
    watch_drawn: Option<WatchDrawn>,
    /// The skip's plate a play held open to the music's end showed in
    /// the last frame (round SE), drawn by the overlay.
    outro_drawn: Option<crate::opponents::OwnOut>,
    /// A watched stage's frames as they went ([`WatchTrace`]).
    watch_trace: WatchTrace,
    /// The song's generated background (plan `phase-8-gaps`,
    /// step 5).
    generated: Option<Generated>,
    entrance: Option<Entrance>,
    /// The song second of the last frame drawn during play.
    playing_at: Option<f64>,
}

/// A play's skin put on its view over several frames, behind the
/// prompt (`crate::stage::StagedSkin`; round DS-A, phase 4): as
/// [`PlayView::set_noteskin`], its textures uploaded by the stages.
impl<H: PlayHost> crate::stage::SkinHolder for PlayView<H> {
    fn put_noteskin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        play: NoteskinPlay,
        upload: &mut dyn FnMut(&mut Renderer, &mut NoteskinPlay),
    ) {
        self.install(device, queue, Some(play), |r, p| upload(r, p));
    }

    fn noteskin_parts(&mut self) -> Option<(&mut Renderer, &mut NoteskinPlay)> {
        let play = self.noteskin.as_mut()?;
        Some((&mut self.renderer, play))
    }
}

impl<H: PlayHost> PlayView<H> {
    pub fn new(host: H, renderer: Renderer) -> PlayView<H> {
        PlayView {
            host,
            renderer,
            dance: Default::default(),
            movies: Default::default(),
            script_movies: Default::default(),
            fps: FpsMeter::new(),
            refresh_hint: None,
            noteskin: None,
            noteskin_key: String::new(),
            warmed: false,
            pictures: Vec::new(),
            pending: Vec::new(),
            schedule: Default::default(),
            backdrop_textures: Default::default(),
            backdrop_drawn: Backdrop::default(),
            frame_shape: FrameShape::default(),
            video: VideoMode::Auto,
            guard: MovieGuard::default(),
            hand_load: Default::default(),
            load_ms: 0.0,
            video_ms: (0.0, 0.0, 0),
            video_ms_last: (0.0, 0.0),
            stage: Default::default(),
            stage_drawn: (0, 0),
            skins_changed: false,
            scripts: Default::default(),
            scripts_stopped: None,
            scripts_drawn: (0, 0),
            sounds_due: Vec::new(),
            lyrics: None,
            lyrics_shown: Vec::new(),
            overlay: None,
            chat: None,
            shown_words: None,
            fields_for: None,
            routes: Default::default(),
            staged_links: None,
            memo: Default::default(),
            mini_flashes: Default::default(),
            mini_locks: Default::default(),
            rivals: crate::rivals::Rivals::default(),
            page: None,
            minis_drawn: 0,
            fields_drawn: None,
            volume: Default::default(),
            touch: Default::default(),
            touch_frame: None,
            receptors: [0.0; 2],
            fields_cue: false,
            standing_drawn: None,
            fields_score: Default::default(),
            attack_drawn: None,
            policy_drawn: None,
            chart_drawn: None,
            plate_drawn: None,
            links_drawn: Vec::new(),
            watch_drawn: None,
            outro_drawn: None,
            watch_trace: WatchTrace::default(),
            waiting_drawn: false,
            generated: None,
            entrance: None,
            playing_at: None,
            frames: Default::default(),
        }
    }

    /// The display's refresh rate: measured, else the system's, else
    /// 60 Hz.
    pub fn refresh_hz(&self) -> f64 {
        self.fps
            .refresh_estimate()
            .map(|hz| self.host.snap_refresh(hz))
            .or(self.refresh_hint)
            .unwrap_or(60.0)
    }

    /// Counts a frame at `now_ms` (host milliseconds): the second that
    /// ended with it, if one did.
    pub fn tick(&mut self, now_ms: f64) -> Option<Second> {
        let second = self.fps.tick(now_ms).map(|fps| self.fps.second(fps));
        if second.is_some() {
            let (sum, max, n) = std::mem::take(&mut self.video_ms);
            self.video_ms_last = if n > 0 {
                (sum / f64::from(n), max)
            } else {
                (0.0, 0.0)
            };
        }
        second
    }

    /// The video settings of the plays to come.
    pub fn set_video(&mut self, mode: VideoMode, frame: BackgroundFrame) {
        self.video = mode;
        self.frame_shape.setting = frame;
    }

    /// The background changes of the song about to play, a schedule per
    /// layer (empty: none).
    pub fn set_schedule(&mut self, layers: [Vec<BgSegment>; LAYERS]) {
        self.schedule = layers;
    }

    /// The background changes, a schedule per layer.
    pub fn schedule(&self) -> &[Vec<BgSegment>; LAYERS] {
        &self.schedule
    }

    /// A picture decoded for the song, showing `what`: on the GPU at the
    /// next frame outside play; during play only when no change is due
    /// within a second, one a frame, so an upload never costs a frame at
    /// a change.
    pub fn add_background(&mut self, what: BgImage, image: H::Image) {
        if self.pictures.iter().any(|(w, _)| *w == what) {
            return;
        }
        self.pending.push((what, image));
    }

    /// The song's pictures on the GPU.
    pub fn pictures(&self) -> &[(BgImage, usize)] {
        &self.pictures
    }

    /// The pictures decoded go up as [`PlayView::add_background`] says,
    /// `at` the song second in play.
    fn upload_backgrounds(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, at: Option<f64>) {
        let count = backgrounds::uploads_due(&self.schedule, at, self.pending.len());
        let limit = device.limits().max_texture_dimension_2d;
        for (what, image) in self.pending.drain(..count).collect::<Vec<_>>() {
            let [w, h] = image.size();
            if w.max(h) > limit {
                ddi_log::warn!(
                    target: "ddi::play",
                    width = w,
                    height = h,
                    limit,
                    "a background is larger than the GPU allows: not shown"
                );
                continue;
            }
            if w == 0 || h == 0 {
                continue;
            }
            let id = self
                .renderer
                .add_background_image(device, [w, h], |texture| {
                    image.write(queue, texture, [w, h])
                });
            let aspect = Some(w as f32 / h as f32);
            match what {
                BgImage::Song => self.frame_shape.song_bg_aspect = aspect,
                BgImage::Still => self.frame_shape.still_aspect = aspect,
                _ => {}
            }
            self.pictures.push((what, id));
            self.host.uploaded(image);
        }
    }

    /// Before a play: every picture decoded so far and the layers'
    /// contents on the GPU, and the renderer told what draws as skins'
    /// quads.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.upload_backgrounds(device, queue, None);
        self.stage.upload(&mut self.renderer, device, queue);
        self.skins_changed = false;
        self.renderer
            .set_skins_drawn(device, queue, self.skins_drawn());
    }

    /// Draws with `play` (readied for this play's layout and direction)
    /// from now on; `None`: the built-in arrows.
    pub fn set_noteskin(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        play: Option<Skin<H::Image>>,
    ) {
        let Some((play, images, key)) = play else {
            return self.install(device, queue, None, |_, _| {});
        };
        self.install(device, queue, Some(play), |renderer, play| {
            let images = images.iter().map(Option::as_ref);
            upload_noteskin(renderer, device, queue, play, images);
        });
        self.noteskin_key = key;
        for image in images.into_iter().flatten() {
            self.host.uploaded(image);
        }
    }

    /// Puts `play` on the renderer ([`Renderer::install_noteskin`]), its
    /// textures put on by `upload`; the layers' and the scripts' go with
    /// the last one's, to be uploaded again.
    fn install(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        play: Option<NoteskinPlay>,
        upload: impl FnOnce(&mut Renderer, &mut NoteskinPlay),
    ) {
        self.warmed = false;
        self.stage.forget_textures();
        self.scripts.forget_textures();
        self.noteskin_key.clear();
        let others = self.others_drawn();
        self.noteskin = self
            .renderer
            .install_noteskin(device, queue, play, others, upload);
    }

    /// The key of the noteskin put on through [`crate::stage::StagedSkin`]
    /// (its [`crate::stage::SkinHolder`] puts the play on without it).
    pub fn set_noteskin_key(&mut self, key: String) {
        self.noteskin_key = key;
    }

    /// Makes a little more of what drawing a skin with `materials` would
    /// stop for (its materials' pipelines), before the skin is put on: a
    /// view made ahead for a play of the skin a field preview has (round
    /// DS-A, phase 4); whether it is all made.
    pub fn warm_materials(
        &mut self,
        device: &wgpu::Device,
        materials: &[ddi_render::material::Compiled],
    ) -> bool {
        self.renderer.warm_materials(device, materials)
    }

    /// Whether what the play's first frames would stop for is made
    /// ([`PlayView::warm`]).
    pub fn warmed(&self) -> bool {
        self.warmed
    }

    /// The noteskin drawn, if any, and its key.
    pub fn noteskin(&self) -> Option<&NoteskinPlay> {
        self.noteskin.as_ref()
    }

    pub fn noteskin_key(&self) -> &str {
        &self.noteskin_key
    }

    /// Whether quads are drawn as skins' are: a noteskin's, a work's
    /// layers', the song's scripts', the dancing hand's picture.
    fn skins_drawn(&self) -> bool {
        self.noteskin.is_some() || self.others_drawn()
    }

    /// [`PlayView::skins_drawn`] without the noteskin.
    fn others_drawn(&self) -> bool {
        self.stage.shown() || self.scripts.running() || self.dance.under_field()
    }

    /// Continues the prompt's entrance from the first frame drawn.
    pub fn enter_background(&mut self, from: Reveal, reduced: bool) {
        self.entrance = Some(Entrance::resume(from, reduced));
    }

    /// A play starts (again): the skin's commands and the scripts from
    /// their start, the HUD anew, the movies' guard on the refresh rate
    /// now.
    pub fn start(&mut self) {
        self.playing_at = None;
        self.renderer.reset_hud();
        self.renderer.set_miniatures(Vec::new());
        self.renderer.under_miniatures().clear();
        if let Some(n) = self.noteskin.as_mut() {
            n.restart();
        }
        self.scripts.restart();
        self.script_movies.stop();
        self.guard.start(self.refresh_hz());
        self.hand_load.start(self.refresh_hz());
        self.frames = Default::default();
        // The chat anew with the play's own (the layer itself is let go
        // by the next frame drawn without one).
        self.chat = None;
        self.dance.set_load(ddi_session::hand_load::HandStep::Full);
    }

    /// The play is over for good: no lyrics or layers, the movies reset.
    pub fn clear(&mut self) {
        self.playing_at = None;
        self.outro_drawn = None;
        self.set_lyrics(None);
        self.set_stage_track(None);
        self.movies.reset();
    }

    /// The backgrounds' frame before the play starts, for the start
    /// prompt's picture (`None`: the whole screen).
    pub fn prompt_frame(&mut self) -> Option<f32> {
        self.frame_aspect(false)
    }

    /// The shape backgrounds are fitted into (`None`: the whole screen),
    /// by the setting: the automatic one follows the song's first movie,
    /// else its pictures, and settles once a movie frame shows, or when
    /// the song starts with nothing left to learn.
    fn frame_aspect(&mut self, started: bool) -> Option<f32> {
        let movies = &mut self.movies;
        let shown = movies.shown_any();
        self.frame_shape
            .aspect(|| movies.picture_aspect(), shown, started)
    }

    /// The generated background of the plays to come (`None`: none): the
    /// one there is kept while it is the same.
    pub fn set_generated(&mut self, want: Option<Want>) {
        if self.generated.as_ref().map(|g| g.want) != want {
            self.generated = want.map(Generated::new);
            self.backdrop_textures.set_generated(None);
        }
    }

    /// The music's signals for the generated background, analyzed.
    pub fn set_generated_series(&mut self, series: Rc<ddi_library::generative::Series>) {
        if let Some(g) = self.generated.as_mut() {
            g.set_series(series);
        }
    }

    /// What the generated background did, if the song has one.
    pub fn generated(&self) -> Option<crate::generative::Debug> {
        self.generated.as_ref().map(Generated::debug)
    }

    /// What the start prompt shows of the generated background, for a
    /// song without a picture: its frame at the play's first song second
    /// and beat (`first`), for a frame of shape `aspect`
    /// ([`Generated::still`]). `None` without one, or while the cover it
    /// folds is read but not up.
    pub fn generated_still(
        &self,
        first: (f64, f64),
        brightness: f32,
        reduced: bool,
        aspect: f32,
    ) -> Option<crate::generative::Still> {
        self.generated.as_ref()?.still(
            &self.renderer,
            &self.pictures,
            first,
            brightness,
            reduced,
            aspect,
        )
    }

    /// The song's scripts (plan `scripted-backgrounds`; a default
    /// view: none, or they did not load), their movies' deck anew for the
    /// shell to fill. Their text as Init left it is drawn now, while the
    /// prompt shows.
    pub fn set_scripts(&mut self, mut scripts: ScriptView<H::Image>) {
        scripts.forget_textures();
        self.scripts = scripts;
        self.scripts_stopped = None;
        self.scripts_drawn = (0, 0);
        self.sounds_due.clear();
        self.script_movies.reset();
        self.script_movies = Default::default();
        self.host.draw_texts(&mut self.scripts);
    }

    /// The song's scripts taken back (the view is let go: a lost device),
    /// for the next view to draw; `None` without.
    pub fn take_scripts(&mut self) -> Option<ScriptView<H::Image>> {
        if !self.scripts.loaded() {
            return None;
        }
        let mut scripts = std::mem::take(&mut self.scripts);
        scripts.forget_device();
        Some(scripts)
    }

    /// The foregrounds' times for the play about to start (the song
    /// offset moves them).
    pub fn retime_scripts(&mut self, foregrounds: &[Foreground]) {
        self.scripts.retime(foregrounds);
    }

    /// The song's scripts.
    pub fn scripts(&self) -> &ScriptView<H::Image> {
        &self.scripts
    }

    /// Why the song's scripts stopped during the play, if they did.
    pub fn scripts_stopped(&self) -> Option<&Failure> {
        self.scripts_stopped.as_ref()
    }

    /// The scripts' background and foreground quads in the last frame
    /// they ran.
    pub fn scripts_drawn(&self) -> (usize, usize) {
        self.scripts_drawn
    }

    /// The scripts' sounds played since last asked (files relative to
    /// the song's folder), for the shell to play now.
    pub fn take_script_sounds(&mut self) -> Vec<String> {
        std::mem::take(&mut self.sounds_due)
    }

    /// A content of the song's layers decoded, `size` in the stage's px.
    pub fn add_stage_content(&mut self, source: SpriteSource, content: H::Image, size: (f32, f32)) {
        self.stage.add(source, content, size);
    }

    /// The layers of the play about to start (`None`: none shown).
    pub fn set_stage_track(&mut self, track: Option<SpriteTrack>) {
        self.stage.set_track(track);
        self.renderer.set_stage_quads(Vec::new(), Vec::new());
        self.stage_drawn = (0, 0);
        self.skins_changed = true;
    }

    /// The layers' own back and mask quads in the last frame (none while
    /// they are not shown).
    pub fn stage_drawn(&self) -> (usize, usize) {
        self.stage_drawn
    }

    /// The lyrics of the play about to start (`None`, or none in it:
    /// none shown).
    pub fn set_lyrics(&mut self, lyrics: Option<LyricTrack>) {
        self.lyrics = lyrics.filter(|t| !t.is_empty());
        self.lyrics_shown.clear();
    }

    /// Whether the play has lyrics shown.
    pub fn has_lyrics(&self) -> bool {
        self.lyrics.is_some()
    }

    /// The lyrics drawn in the last frame.
    pub fn lyrics_shown(&self) -> &[String] {
        &self.lyrics_shown
    }

    /// What the 2D pass over the play holds and drew last (its text's
    /// runs drawn and uploaded so far, its draws), once it has drawn.
    pub fn chat_drawn(&self) -> Option<crate::chat::ChatDrawn> {
        self.chat.as_ref().map(crate::chat::ChatView::drawn)
    }

    /// The 2D pass's counters (the lyrics', the miniatures' words and the
    /// chat's), if it draws.
    pub fn overlay_stats(&self) -> Option<ddi_render::painter::PainterStats> {
        self.overlay.as_ref().map(|(p, _)| p.stats())
    }

    /// Where the last frame drew a stage's opponents' miniature fields,
    /// if it did.
    pub fn opponent_fields(&self) -> Option<&crate::opponents::Fields> {
        self.fields_drawn.as_ref()
    }

    /// How many miniatures the last frame drew (each from its feed's
    /// whole frame; a field not drawn asks its summary alone).
    pub fn miniatures_drawn(&self) -> usize {
        self.minis_drawn
    }

    /// How the last frame's miniatures said their opponents' scores,
    /// where it drew any.
    pub fn opponent_scores(&self) -> Option<crate::opponents::ScoreShown> {
        self.fields_drawn.as_ref().map(|_| self.fields_score)
    }

    /// The last frame showed a battle's moment beside the field (in the
    /// miniatures' status line).
    pub fn battle_cue_drawn(&self) -> bool {
        self.fields_drawn.is_some() && self.fields_cue
    }

    /// "Last standing" or "Stage won" as the last frame's status line said
    /// it, if it did (`settlement-v1`).
    pub fn standing_drawn(&self) -> Option<&str> {
        self.fields_drawn.as_ref().and(self.standing_drawn.as_deref())
    }

    /// The attack warning the last frame drew beside the field, if any,
    /// and whether it drew the waiting line (`crate::battle_cue`).
    pub fn attack_drawn(&self) -> (Option<crate::battle_cue::Cue>, bool) {
        (self.attack_drawn, self.waiting_drawn)
    }

    /// Who attacks whom as the last frame drew it, for the player's own
    /// attacks: each link's ends, phase, line and outline
    /// (`crate::attack_links`).
    pub fn links_drawn(&self) -> &[crate::attack_links::Shown] {
        &self.links_drawn
    }

    /// TESTS AND PICTURES ONLY: these links drawn in the place of the
    /// battle's own (none: the battle's again), each `age` seconds old
    /// in every frame, so a chosen arrangement of lines stands still to
    /// be looked at. Nothing of the battle changes: only what the frame
    /// draws of who attacks whom.
    pub fn stage_links(&mut self, links: Option<Vec<StagedLink>>) {
        self.staged_links = links;
    }

    /// A watched stage as the last frame drew it (none: the player
    /// plays, or no stage).
    pub fn watch_drawn(&self) -> Option<&WatchDrawn> {
        self.watch_drawn.as_ref()
    }

    /// The skip's words the last frame showed past the last note of a
    /// play held open to the music's end (round SE; tests and the web's
    /// debug state).
    pub fn outro_drawn(&self) -> Option<&str> {
        self.outro_drawn.as_ref().and_then(|o| o.skip.as_deref())
    }

    /// The attack policy's label as the last frame drew it: the policy,
    /// and where a tap or a click cycles it (target pixels).
    pub fn policy_drawn(&self) -> Option<(ddi_session::battle::Targeting, [f32; 4])> {
        self.policy_drawn
    }

    /// The chart line as the last frame drew it: the chart played now as
    /// song select names it, and how bright the step that brought it
    /// still is (0: at rest).
    /// The followed competitor's name plate as the last frame drew it
    /// (`crate::battle_cue::draw_followed`); none where nobody is
    /// followed.
    pub fn plate_drawn(&self) -> Option<&crate::battle_cue::PlateDrawn> {
        self.plate_drawn.as_ref()
    }

    pub fn chart_drawn(&self) -> Option<(&str, f32)> {
        self.chart_drawn.as_ref().map(|(t, k)| (t.as_str(), *k))
    }

    /// What the last frame drew behind the field.
    pub fn backdrop_drawn(&self) -> &Backdrop {
        &self.backdrop_drawn
    }

    /// The automatic video setting's rule.
    pub fn guard(&self) -> &MovieGuard {
        &self.guard
    }

    /// The dancing hand's rule under load (`hand-load-v0`).
    pub fn hand_load(&self) -> &ddi_session::hand_load::HandLoad {
        &self.hand_load
    }

    /// The play of `session` over: what this view saw of it, in the log
    /// (`crate::play_log::over`), `xruns` the sound's dropouts where the
    /// shell counts them. Once a play, as it ends.
    pub fn over<A: ddi_platform::AudioBackend, I: ddi_session::play::Inputs>(
        &self,
        session: &ddi_session::play::PlaySession<A, I>,
        xruns: Option<u64>,
    ) {
        let (song, chart) = session.song_for_log();
        let hand = self.dance.status();
        crate::play_log::over(&crate::play_log::Over {
            song: ddi_ui::said::song(song.unwrap_or("")),
            chart,
            frames: self.frames,
            hand: (hand != "off").then_some(hand),
            hand_steps: self.hand_load.taken(),
            xruns,
        });
    }

    /// A TESTING AID: each frame of a play burns `ms` of the main thread
    /// on the host's clock before the hand prepares, as a busy machine
    /// would take it (the web's `load=` parameter, desktop's
    /// `--load-ms`); 0, none.
    pub fn set_load_ms(&mut self, ms: f64) {
        self.load_ms = ms.max(0.0);
    }

    /// What the movies took in the last full second, ms: mean and longest.
    pub fn video_ms(&self) -> (f64, f64) {
        self.video_ms_last
    }

    /// The 2D pass the lyrics are drawn by, made for `format` once the
    /// shell has their text; whether there is one.
    fn ensure_overlay(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) -> bool {
        if self
            .overlay
            .as_ref()
            .is_some_and(|(p, _)| p.format() == format)
        {
            return true;
        }
        let Some(text) = self.host.text() else {
            return false;
        };
        let mut painter = Painter::new(device, queue, format);
        painter.set_rasterizer(text);
        self.overlay = Some((painter, DrawList::new()));
        true
    }

    /// Makes a little more of what the play's first frames would stop
    /// for, behind the prompt (on WebGL2 a pipeline compiles while the
    /// page waits, in the first frames of the song otherwise); the
    /// lyrics drawn in `format`.
    pub fn warm(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
    ) {
        if self.warmed {
            return;
        }
        self.renderer
            .set_skins_drawn(device, queue, self.skins_drawn());
        if let Some(g) = self.generated.as_mut() {
            g.warm(device, queue);
        }
        if self.lyrics.is_some() {
            self.ensure_overlay(device, queue, format);
        }
        if self.video != VideoMode::Off {
            self.scripts.warm_movies(device);
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("warm"),
        });
        let layer = self.noteskin.as_ref().map(|n| n as &dyn NoteLayer);
        self.warmed = self.renderer.warm(device, &mut encoder, layer);
        queue.submit(Some(encoder.finish()));
    }

    /// What shows behind the field at song second `t`: both layers.
    fn backdrop(&mut self, t: f64) -> Backdrop {
        // Black under the scripts while they run.
        let black = self.scripts.running().then_some(ddi_render::BLACK);
        let movies = &self.movies;
        let all = self.backdrop_textures.get(
            &self.pictures,
            movies.version(),
            || movies.shown_ids(),
            ddi_render::PLAIN,
            black,
        );
        let opening = movies.opening_plays(&self.schedule[0]);
        let [first, second] = backgrounds::draws_at(&self.schedule, t, all, opening);
        Backdrop { first, second }
    }

    /// One frame of `session` into `target`: the pictures due up, the
    /// movies, the backdrop with the generated background, the skin and
    /// its Lua, a work's layers and the song's scripts, the hand, the
    /// field and the lyrics over it. The shell submits `encoder`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<A: AudioBackend, I: Inputs>(
        &mut self,
        (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
        target: &Target<'_>,
        session: &PlaySession<A, I>,
        render: RenderOptions,
        moment: Moment,
        screen: Screen,
    ) -> Drawn {
        let present = moment
            .present
            .unwrap_or_else(|| session.predicted_present(moment.now));
        // The 2D pass may draw twice this frame (the chat under the field,
        // the overlay over it): one frame of its instances from here.
        if let Some((p, _)) = self.overlay.as_mut() {
            p.submitted();
        }
        // The room host's chat, where the play shows one: its view made,
        // the 2D pass it is drawn by readied, and its shedding told of a
        // second that ended late. Without one, no layer is drawn.
        match session.chat() {
            Some(chat) => {
                // (Made again for a layer made anew: another channel's,
                // round SD.)
                if self.chat.as_ref().is_none_or(|v| !v.shows(chat)) {
                    let mut view = crate::chat::ChatView::new(chat, render.reduced_motion);
                    view.set_emoji_base(self.host.emoji_base());
                    self.chat = Some(view);
                }
                if !self.ensure_overlay(device, queue, target.format) {
                    self.renderer.set_chat_layer(device, None);
                }
                let refresh = self.refresh_hz();
                if let (Some(c), Some(s)) = (self.chat.as_mut(), moment.second) {
                    c.second(s, refresh, moment.now.0);
                }
            }
            None => {
                self.chat = None;
                if self.renderer.chat_layer_drawn() {
                    self.renderer.set_chat_layer(device, None);
                }
            }
        }
        let frame = session.frame(present);
        // The stage's song second (a followed competitor's frame says
        // its field's own, its view delay behind).
        let song = session.player.clock().render_time(present);
        // (A stage watched on after the player's own play ended goes on.)
        let started = session.player.started();
        let finished = started && !session.song_going();
        let refresh = self.refresh_hz();
        // A watched stage (`watch-v0`): a spectator has no field of
        // their own (every field over the whole screen, or the one they
        // follow in the play's field's place); a player out of the stage
        // keeps theirs, dimmed.
        let watch = session.watch(moment.now.0);
        let spectator = watch.filter(|w| w.why.spectates());
        // A player out of the stage may follow a competitor large too,
        // their own field then a miniature among the others (its seat the
        // last: `own_seat`).
        let focus = watch.and_then(|w| w.focus);
        let following = focus.is_some() && spectator.is_none();
        let own_seat = following
            .then(|| session.battle().map(|b| b.feeds().count()))
            .flatten();
        let grid = spectator.is_some() && focus.is_none();
        // What is behind the fields (the background, its movies, the
        // song's scripts, a work's layers) and the lyrics run on the
        // stage's song time, never on a followed field's own, which is
        // its view delay behind and changes with whom is followed.
        let (scene_at, scene_beat) = if focus.is_some() {
            session.stage_clock(present)
        } else {
            (frame.song_time, frame.beat)
        };
        self.playing_at = (started && !finished).then_some(scene_at);
        self.frames.frame(moment.now.0 * 1000.0, refresh);
        self.upload_backgrounds(device, queue, self.playing_at);
        if std::mem::take(&mut self.skins_changed) {
            self.renderer
                .set_skins_drawn(device, queue, self.skins_drawn());
        }
        self.host.lap(Lap::Upload);
        let frame_aspect = self.frame_aspect(started);
        // Movies follow the song time the notes are drawn at, until the
        // song is over (the results show the last frame).
        if finished {
            self.movies.stop();
        } else {
            let drawing = self.movies.drawing(&self.schedule);
            let before = self.host.seconds();
            self.movies.update(
                &self.schedule,
                scene_at,
                self.renderer.background_mut(),
                device,
                queue,
            );
            if drawing.is_some() {
                let spent = (self.host.seconds() - before) * 1000.0;
                let (sum, max, n) = &mut self.video_ms;
                *sum += spent;
                *max = max.max(spent);
                *n += 1;
            }
            if self.video == VideoMode::Auto {
                let refresh = self.refresh_hz();
                let late = self.movies.late();
                if let Some(action) =
                    self.guard
                        .step(moment.now.0 * 1000.0, drawing, moment.second, refresh, late)
                {
                    self.movies.obey(action);
                }
            }
        }
        self.host.lap(Lap::Movies);
        let mut render = render;
        render.no_field = spectator.is_some() || following;
        render.hud_time = Some(moment.now.0);
        render.frame_aspect = frame_aspect;
        if let Some(entrance) = &mut self.entrance {
            let reveal = entrance.sample(moment.now.0);
            render.background_reveal = Some(reveal);
            if reveal == Reveal::default() {
                self.entrance = None;
            }
        }
        // A generated background: its texture at the frame's size, in
        // the backdrop's list, drawn when the backdrop shows it.
        if let Some(g) = self.generated.as_mut() {
            g.prepare(
                &mut self.renderer,
                device,
                &mut self.backdrop_textures,
                target.size,
                &render,
            );
        }
        render.backdrop = self.backdrop(scene_at);
        self.backdrop_drawn = render.backdrop;
        if let Some(g) = self.generated.as_mut() {
            g.draw_shown(
                &mut self.renderer,
                device,
                queue,
                encoder,
                &render,
                &self.pictures,
                (scene_at, scene_beat),
            );
        }
        // The field's place, for the quit button, a work's layers and
        // the lyrics.
        let [w, h] = target.size.map(|v| v as f32);
        let span = ddi_render::scene::field_span(&session.layout);
        let geo = ddi_render::FieldGeometry::placed(w, h, span, render.reverse, render.place);
        // The touch controls, placed over the field as it is (none for a
        // field watched rather than played).
        let touch = screen
            .controls
            .filter(|_| !render.no_field && watch.is_none())
            .and_then(|spec| {
                let r = screen.ratio.max(f32::MIN_POSITIVE);
                let field = [geo.left / r, (geo.left + geo.arrow * span) / r];
                let place = ddi_ui::touch_controls::Screen::new([w / r, h / r], spec.insets)
                    .with_field(field);
                ddi_ui::touch_controls::plan(&session.layout, place, spec.choice)
                    .map(|c| (c, spec))
            });
        // Round DE: under Reverse on an upright screen, while the touch
        // controls show, the receptors' row stands just above them, so
        // thumbs never cover where notes are judged; everything placed
        // from the row follows (the renderer's field is this one).
        render.receptor_floor = touch
            .as_ref()
            .filter(|(_, s)| s.shown)
            .and_then(|(c, _)| receptor_floor(c, &session.layout, render.reverse, [w, h], screen.ratio));
        let geo = geo.lifted(render.receptor_floor);
        self.receptors = [geo.receptor_y / screen.ratio, geo.lift() / screen.ratio];
        // In every play (round PC: a room's stage, then a solo play, a
        // replay, calibration and a watched stage) the quit button and the
        // volume are in the top-left corner, where the field leaves room
        // for them (`crate::play_corner`), placed whether they show or
        // not: the miniatures keep clear of them.
        let corner = {
            let insets = screen.quit.unwrap_or([0.0; 4]);
            crate::play_corner::place(&geo, &session.layout, screen.ratio, insets)
        };
        // Where it does not (a Double on a phone held upright) the quit
        // button, clear of the field's receptors and the insets (and
        // above the touch controls of the screen's left half while they
        // show: the quit button is at the left).
        let lifted = touch
            .as_ref()
            .filter(|(_, s)| s.shown && corner.is_none())
            .and_then(|(c, _)| {
                let r = screen.ratio.max(f32::MIN_POSITIVE);
                c.left_group(w / r).map(|g| h / r - g[1])
            });
        let quit = screen.quit.map(|mut insets| match corner {
            Some(c) => c.quit,
            None => {
                if let Some(by) = lifted {
                    insets[2] = insets[2].max(by);
                }
                ddi_render::scene::quit_button(&geo, &session.layout, screen.ratio, insets)
            }
        });
        self.touch_frame = touch
            .as_ref()
            .filter(|(_, spec)| spec.shown)
            .map(|(c, spec)| crate::touch_controls::TouchFrame {
                controls: c.clone(),
                glyphs: session.layout.lanes.iter().map(|l| l.glyph.clone()).collect(),
                held: session.held().to_vec(),
                now: moment.now.0,
                reduced: render.reduced_motion,
                look: spec.look,
            });
        self.renderer.set_quit_button(quit);
        // The volume beside it, while it shows (none in calibration,
        // whose click track is left as it is, nor in a room's stage on a
        // touch screen, where it would stay over the miniatures).
        let volume_place = quit
            .filter(|_| {
                crate::play_volume::offered(
                    session.volume_adjustable(),
                    screen.touch,
                    session.battle().is_some(),
                )
            })
            .map(|q| {
                // The corner's: beside the quit button.
                if let Some(c) = corner {
                    return c.volume;
                }
                // Above the quit button, away from the touch controls
                // under it, where there is room above it (under Reverse
                // the quit button is at the top, the volume as ever).
                let room = q[1] - 3.0 * q[2] - 8.0 * screen.ratio;
                if lifted.is_some() && room >= 0.0 {
                    crate::play_volume::place_way(q, [w, h], screen.ratio, false)
                } else {
                    crate::play_volume::place(q, [w, h], screen.ratio)
                }
            });
        self.volume
            .frame(volume_place, screen.ratio, session.volume(), moment.now.0);
        // The lyrics at this frame's time, over the field's middle, clear
        // of the HUD's gauge and score and of the quit button.
        let lyrics = self
            .lyrics
            .as_ref()
            .filter(|_| screen.lyrics)
            .zip(self.playing_at)
            .map(|(track, t)| {
                let mut place = ddi_render::lyrics::Place::for_play(
                    &geo,
                    &session.layout,
                    track.stage(),
                    quit,
                    screen.ratio,
                );
                // The corner's volume beside the quit button too.
                if let Some(c) = corner.filter(|_| volume_place.is_some()) {
                    place.keep_out.push(c.keep_out());
                }
                (track.at(t), place)
            })
            .filter(|(lines, _)| !lines.is_empty());
        let (host, key) = (&mut self.host, &self.noteskin_key);
        let layer = self.noteskin.as_mut().map(|n| {
            // The skin's Lua stopped: the play goes on with the built-in
            // skin; the next one tries again, and the second stop turns
            // its Lua off. A slow device's frames only rest it for the
            // play, never held against the skin (`ddi_noteskin::stops`).
            match crate::update_noteskin(n, &frame, &session.player, render.reverse) {
                Some(crate::LuaNews::Stopped(why)) => host.lua_stopped(key, why),
                Some(crate::LuaNews::Rests) => ddi_log::warn!(
                    target: "ddi::skin",
                    skin = %ddi_noteskin::said::skin(key),
                    cuts = n.lua_cuts(),
                    "its Lua rests for this play: the clock cut frames short"
                ),
                None => {}
            }
            n as &mut dyn NoteLayer
        });
        // A work's back and mask layers, placed as the field is; the
        // song's scripts in the background frame (they load while the
        // play may have begun).
        let layers = draw_layers(
            &mut self.stage,
            &mut self.scripts,
            (&mut self.renderer, device, queue),
            (scene_at, scene_beat),
            &self.schedule,
            ([w, h], frame_aspect),
            geo.center_x(span),
            (
                session.danger_shown(),
                layer.is_some() || self.dance.under_field(),
            ),
            |s| host.draw_texts(s),
        );
        self.stage_drawn = layers.as_ref().and_then(|l| l.stage).unwrap_or_default();
        if let Some(drawn) = layers.and_then(|l| l.scripts) {
            if let Some(why) = drawn.stopped {
                ddi_log::warn!(
                    target: "ddi::scripts",
                    why = %ddi_noteskin::said::song_text(&why.to_string()),
                    "the song's scripts stopped"
                );
                self.scripts_stopped = Some(why);
            }
            self.sounds_due.extend(drawn.sounds);
            self.scripts_drawn = drawn.drawn;
            // Their movies drawn, decoded on their clocks and their new
            // frames drawn into their textures (shown from the next frame
            // on, the first time).
            if finished {
                self.script_movies.stop();
            } else if self.video != VideoMode::Off {
                let deck = &mut self.script_movies;
                self.scripts
                    .play_movies(&mut self.renderer, device, queue, |clips, r| {
                        deck.update_clips(clips, r, device, queue)
                    });
            }
        }
        // A stage's opponents' miniature fields in the side space, clear
        // of the HUD and of the quit button's place (shown or not: the
        // slots never move), drawn by the play's skin after its field
        // (`crate::opponents`), with lyrics over the play too.
        // (A grid has no HUD of the play's own to keep clear of.)
        // The corner's controls (`crate::play_corner`).
        let corner_box = crate::opponents::corner_keep(corner.as_ref(), || {
            quit.unwrap_or_else(|| ddi_render::scene::quit_button(&geo, &session.layout, screen.ratio, [0.0; 4]))
        });
        // The touch controls while they show (and the volume lifted above
        // the quit button with them).
        let touch_keep = |keep_out: &mut Vec<[f32; 4]>| {
            if let Some((c, _)) = touch.as_ref().filter(|(_, s)| s.shown) {
                let r = screen.ratio;
                keep_out.extend(c.groups.iter().map(|g| g.map(|v| v * r)));
                if let Some(v) = volume_place.filter(|_| corner.is_none()) {
                    let [x, y, vr] = v.button;
                    keep_out.push([x - vr, y - vr, x + vr, y + vr]);
                }
            }
        };
        // The attack warning's place, shown or not (the slots never move);
        // what a line of who attacks whom keeps clear of besides the band
        // and the miniatures (`crate::attack_links`): the list before it.
        let battle = session.battle();
        let attacks = battle.is_some_and(|b| b.attacks().is_some());
        let (keep_out, line_keep) =
            crate::opponents::stage_keep_out(&geo, span, grid, Some(corner_box), touch_keep, attacks);
        // In a stage the dancing hand goes behind the field, out of the
        // miniatures' way (the play study's "Hand behind field"): the
        // whole of it as a solo play shows it, its arm's end included,
        // as large as fits the band past the receptors, with no fade
        // and no cut; its Off still turns it off. Elsewhere where the
        // settings put it.
        // On an upright screen (round TC2) the hand keeps clear of the
        // touch controls while they show: a stage's band ends above
        // them, and a solo play's hand takes the band clear of them, the
        // judgment and the combo.
        let upright = h > w;
        let floor = touch
            .as_ref()
            .filter(|(_, s)| upright && s.shown)
            .map(|(c, _)| c.top() * screen.ratio);
        let behind = battle.map(|_| behind_field(&geo, span, render.reverse, screen.ratio, floor));
        self.dance.set_behind_field(behind);
        let band = (upright && battle.is_none()).then(|| {
            let combo = self.renderer.hud_spots().combo;
            upright_band(&geo, span, screen.ratio, combo[3] * h, floor)
        });
        self.dance.set_upright(band.flatten());
        // The opponents as the play shows them, worked out once a frame
        // (the miniatures, the large field's standings, the status line
        // and the overlay read them).
        let views_now: Vec<ddi_session::battle::OpponentView> =
            battle.map(|b| b.views()).unwrap_or_default();
        // The player's own as the last seat, where they follow someone
        // else's.
        let own_view = battle
            .zip(own_seat)
            .map(|(b, _)| b.own_view(&session.player, ddi_l10n::msg::room::you().into()));
        // The seats shown as miniatures, in their order: everyone's but
        // the competitor followed (whose field is the large one), then
        // the player's own where they follow someone (`own_seat`). The
        // slots are placed and chosen by position in it.
        let shown_seats: Vec<usize> = battle.map_or_else(Vec::new, |b| {
            (0..b.feeds().count())
                .filter(|&s| Some(s) != focus)
                .chain(own_seat)
                .collect()
        });
        let fields = battle.and_then(|b| {
            let n = shown_seats.len();
            let key = FieldsKey {
                n,
                geo,
                span,
                reverse: render.reverse,
                ratio: screen.ratio,
                grid,
                most: render.opponents_up_to_eight,
            };
            if self
                .fields_for
                .as_ref()
                .is_none_or(|(k, kept, _)| *k != key || *kept != keep_out)
            {
                let most = if render.opponents_up_to_eight {
                    crate::opponents::ROOM_OPPONENTS
                } else {
                    usize::MAX
                };
                let arranged = if grid {
                    crate::opponents::arrange_grid(
                        n,
                        most,
                        &geo,
                        span,
                        render.reverse,
                        screen.ratio,
                        &keep_out,
                    )
                } else {
                    crate::opponents::arrange_up_to(
                        n,
                        most,
                        &geo,
                        span,
                        render.reverse,
                        screen.ratio,
                        &keep_out,
                    )
                };
                self.fields_for = Some((key, keep_out.clone(), arranged));
                self.routes.clear();
            }
            if self.fields_for.as_ref().is_none_or(|(.., f)| f.is_none()) {
                // No field fits (a window too small): no page of one
                // drawn before (review finding shell-render-6).
                self.page = None;
                if grid {
                    session.set_watch_pages(1);
                }
            }
            let mut f = self.fields_for.as_ref()?.2.clone()?;
            // The seats kept in view whatever the turn: whoever attacks
            // the player, then whom they attacked last, while those
            // attacks last and a turn after.
            let every = f64::from(crate::opponents::ROTATION_V0.every);
            let pinned = pinned_seats(own_seat, b.kept_seats(&session.player, every));
            let page = spectator.map_or(0, |w| w.page);
            let paged = crate::opponents::choose(
                &mut f,
                &crate::opponents::Choosing {
                    shown: &shown_seats,
                    grid,
                    page,
                    pinned: &pinned,
                    time: song,
                    reduced: render.reduced_motion,
                },
                &mut self.rivals,
                || large_standings(b, &views_now, &session.player, (focus, own_seat), song),
            );
            self.page = paged;
            if grid {
                session.set_watch_pages(paged.map_or(1, |(_, pages)| pages));
            }
            Some(f)
        });
        // The followed competitor's field, in the play's field's place.
        let large = battle
            .zip(focus)
            .map(|(_, seat)| crate::opponents::large_slot(seat, &geo, span));
        // The local player's attack power above its life (a battle with
        // attacks: M8a's development switch), each opponent's above theirs.
        let bar = |p: Option<(f32, bool)>| {
            p.map(|(power, charged)| ddi_render::BattleBar { power, charged })
        };
        self.renderer.set_battle_bar(
            battle
                .filter(|_| spectator.is_none() && !following)
                .and_then(|b| bar(b.my_power(&session.player))),
        );
        // The last frame's miniatures, each frame's room reused by the
        // one drawn in its place.
        let mut minis = self.renderer.take_miniatures();
        let mut drawn = 0;
        let flashes = &mut self.mini_flashes;
        flashes.clear();
        // Each slot's lanes a shock locked (DDI's lane lock), as its
        // stream says.
        let locks = &mut self.mini_locks;
        locks.clear();
        // The attack warnings on a grid's fields (each recipient's).
        let mut warnings: Vec<(usize, ddi_render::FieldGeometry, crate::battle_cue::Cue)> =
            Vec::new();
        // Each field's rung as drawn and the largest view delay, for the
        // watched stage's trace (`WatchTrace`).
        let mut rungs_drawn: Vec<(usize, u8)> = Vec::new();
        let mut delay_drawn = 0.0_f64;
        if let Some(b) = battle {
            let scroll = session.player.options().scroll;
            let hits = layer.as_ref().is_some_and(|l| l.miniature_hits()) || layer.is_none();
            let mut feeds: Vec<_> = b.feeds().collect();
            if own_seat.is_some() {
                feeds.push(b.own_feed());
            }
            let view_of = |seat: usize| views_now.get(seat).or(own_view.as_ref().filter(|_| seat == views_now.len()));
            // The stage's song second: each field takes its own view
            // delay from it (a followed competitor's frame's time is
            // their field's own, the delay behind already: read from
            // that, their field and the others' were drawn the delay
            // behind twice, the feedback round K's "ghost notes").
            let t = song;
            // Each slot's field, then the large one's (its notes as far
            // ahead as a play's own shows them).
            let slots = fields.iter().flat_map(|f| f.slots.iter().map(|s| (s, f.range)));
            for (slot, range) in slots.chain(large.iter().map(|s| (s, frame.visible_range))) {
                let Some(feed) = feeds.get(slot.seat) else {
                    // An empty slot keeps its rows, empty: they are read
                    // by slot (review finding shell-render-8).
                    locks.push(0, None);
                    if !hits {
                        flashes.push(0, None);
                    }
                    continue;
                };
                let track = b.track_of(slot.seat);
                feed.locks_into(t, locks.push(usize::from(track.lanes()), None));
                if watch.is_some() {
                    rungs_drawn.push((slot.seat, feed.rung_at(t)));
                    delay_drawn = delay_drawn.max(t - feed.view_time(t));
                }
                let followed = large.is_some_and(|l| l.seat == slot.seat);
                let combo = fields.as_ref().is_none_or(|f| f.carry.combo) || followed;
                let plain = !followed && fields.as_ref().is_some_and(|f| !f.carry.skin_notes);
                let fit_combo = !followed && fields.as_ref().is_some_and(|f| f.dense);
                let battle = bar(view_of(slot.seat).and_then(|v| v.power));
                if let Some(m) = minis.get_mut(drawn) {
                    feed.frame_into(&mut m.frame, track, scroll, t, range);
                    m.geometry = slot.field;
                    m.panel = slot.panel;
                    m.seat = slot.seat;
                    (m.combo, m.plain, m.fit_combo, m.battle) = (combo, plain, fit_combo, battle);
                } else {
                    minis.push(ddi_render::scene::Miniature {
                        combo,
                        plain,
                        fit_combo,
                        frame: feed.frame(track, scroll, t, range),
                        geometry: slot.field,
                        panel: slot.panel,
                        seat: slot.seat,
                        battle,
                    });
                }
                let mini = &minis[drawn].frame;
                drawn += 1;
                if !hits {
                    let row = flashes.push(mini.receptors.len(), None);
                    for (f, r) in row.iter_mut().zip(&mini.receptors) {
                        *f = r.flash;
                    }
                }
                if grid {
                    let in_sight = mini.notes.iter().any(|n| {
                        n.note_index >= ddi_engine::battle::HAZARD_INDEX_BASE && n.alpha > 0.0
                    });
                    if let Some(cue) = crate::battle_cue::cue(
                        b.incoming_for(slot.seat),
                        t,
                        in_sight,
                        render.reduced_motion,
                    ) {
                        warnings.push((slot.seat, slot.field, cue));
                    }
                }
            }
        }
        minis.truncate(drawn);
        // The followed field's own time: the large one's, the last.
        let followed_at = large.and_then(|_| minis.last()).map(|m| m.frame.song_time);
        self.minis_drawn = minis.len();
        self.renderer.set_miniatures(minis);
        // Who attacks whom: a line and the recipient's field outlined
        // (`crate::attack_links`). For the player's own attacks; for
        // someone watching, between the competitors' fields (a grid's,
        // or the miniatures beside a player's own dimmed field), or the
        // followed competitor's as a player's own.
        let band_box = ddi_render::scene::band_box(&geo, span);
        // (Tests' and pictures' own links in the battle's place.)
        let staged: Option<Vec<ddi_session::battle::SeenLink>> =
            self.staged_links.as_ref().map(|links| {
                links
                    .iter()
                    .enumerate()
                    .map(|(i, l)| ddi_session::battle::SeenLink {
                        attack: 9000 + i as u32,
                        from: l.from.unwrap_or(usize::MAX),
                        to: l.to.unwrap_or(usize::MAX),
                        shown_from: song - f64::from(l.age),
                        first: song + 4.0,
                        clear: song + 8.0,
                        chained: l.chained,
                    })
                    .collect()
            });
        let links = match (battle, &fields) {
            (Some(b), Some(f)) if watch.is_some() => {
                let seen = staged.unwrap_or_else(|| b.seen_links());
                match focus {
                    Some(seat) => crate::attack_links::shown(
                        &seen.iter().filter_map(|l| l.of(seat)).collect::<Vec<_>>(),
                        &crate::attack_links::Layout {
                            geo: &geo,
                            span,
                            fields: f,
                            ratio: screen.ratio,
                            keep_out: &keep_out[..line_keep],
                        },
                        &mut self.routes,
                        song,
                        render.reduced_motion,
                        crate::attack_links::ATTACK_LINKS_V1,
                    ),
                    None => {
                        // Around a player's own field, where there is one.
                        let mut keep = keep_out[..line_keep].to_vec();
                        if !grid {
                            keep.push(band_box);
                        }
                        crate::attack_links::shown_between(
                            &seen,
                            &crate::attack_links::GridLayout {
                                fields: f,
                                size: [w, h],
                                span,
                                ratio: screen.ratio,
                                keep_out: &keep,
                            },
                            &mut self.routes,
                            song,
                            render.reduced_motion,
                            crate::attack_links::ATTACK_LINKS_V1,
                        )
                    }
                }
            }
            (Some(b), Some(f)) => crate::attack_links::shown(
                &staged.map_or_else(
                    || b.links(&session.player),
                    |s| s.iter().filter_map(|l| l.of(usize::MAX)).collect(),
                ),
                &crate::attack_links::Layout {
                    geo: &geo,
                    span,
                    fields: f,
                    ratio: screen.ratio,
                    keep_out: &keep_out[..line_keep],
                },
                &mut self.routes,
                song,
                render.reduced_motion,
                crate::attack_links::ATTACK_LINKS_V1,
            ),
            _ => Vec::new(),
        };
        // Their lines go under the miniatures: the renderer draws them
        // with the scene, before the miniatures' bands.
        let under = self.renderer.under_miniatures();
        under.clear();
        crate::attack_links::draw_behind(under, &links, screen.ratio);
        // The room host's chat (`crate::chat`): over the whole screen in
        // the device's style, drawn into the layer the backdrop shows under
        // the field, the miniatures and the HUD, before the field's passes
        // (round TW5: behind them all, nothing routed around them).
        if let (Some(view), Some(chat), Some((painter, _))) =
            (self.chat.as_mut(), session.chat(), self.overlay.as_mut())
        {
            let area = crate::chat::area(target.size, screen.ratio);
            let fetched = host.take_emotes();
            let began = host.seconds();
            view.frame(
                (device, queue, encoder),
                painter,
                &mut self.renderer,
                chat,
                (target.size, target.format),
                &area,
                moment.now.0,
                &mut |f| host.fetch_emote(f),
                fetched,
            );
            view.set_ms((host.seconds() - began) * 1000.0);
        }
        // (Booked with the scene: the hand's lap stays its own.)
        if self.load_ms > 0.0 && started && !finished {
            let until = host.seconds() + self.load_ms / 1000.0;
            while host.seconds() < until {}
        }
        host.lap(Lap::Scene);
        host.before_render(device, encoder);
        // Out of the stage or left it: the hand rests where the play
        // ended rather than dancing on behind the dimmed field.
        let hand_time = session
            .hand_rests_at()
            .map_or(frame.song_time, |at| frame.song_time.min(at));
        // A step to another chart: the hand plays out what it was given
        // and rests to the end of the stage.
        self.dance.follow_steps(&session.player);
        self.dance.before_field(
            device,
            queue,
            encoder,
            &mut self.renderer,
            target.format,
            target.size,
            hand_time,
            &|| host.seconds(),
        );
        host.lap(Lap::Hand);
        // The hand gives way when frames miss their refresh while it
        // plays: lighter, resting, then gone (one way, a new play fresh).
        let watching = started && !finished && self.dance.playing();
        if let Some(step) =
            self.hand_load
                .frame(moment.now.0 * 1000.0, moment.second, refresh, watching)
        {
            self.dance.set_load(step);
        }
        self.renderer.render(
            device,
            queue,
            encoder,
            target.view,
            target.plain,
            target.size[0],
            target.size[1],
            &frame,
            &session.layout,
            &session.rules.names,
            render,
            layer,
        );
        host.lap(Lap::Render);
        self.dance.after_field(
            device,
            queue,
            encoder,
            target.plain.unwrap_or(target.view),
            target.format,
            target.size,
            hand_time,
        );
        self.host.lap(Lap::Hand);
        // A battle's moment no line said, in the miniatures' status line
        // (`ddi_session::announcer::battle`).
        let cue = session.stage_cue(moment.now.0).and_then(|(cue, age)| {
            let policy = session.battle_policy()?;
            let number = battle.map_or(1, |b| b.setup().number);
            let rung = |r: u8| battle?.chart_name(r).map(str::to_string);
            Some((
                cue_words(cue, number, rung)?,
                policy.cue_alpha(age, render.reduced_motion),
            ))
        });
        // Someone watching: the stage's moments, nobody's "you" (who
        // went out, who attacks whom, who won), before a battle's moment
        // no line said.
        let names: Vec<&str> = if watch.is_some() {
            views_now.iter().map(|v| &*v.name).collect()
        } else {
            Vec::new()
        };
        let cue = watch
            .and_then(|w| w.cue)
            .and_then(|(m, age)| {
                let policy = session.battle_policy()?;
                // The decision stays to the end.
                let alpha = match m {
                    ddi_session::battle::WatchMoment::Won { .. }
                    | ddi_session::battle::WatchMoment::Drawn
                    | ddi_session::battle::WatchMoment::LastStanding { .. } => 1.0,
                    _ => policy.cue_alpha(age, render.reduced_motion),
                };
                Some((watch_words(m, &names)?, alpha))
            })
            .or(cue);
        // The status line's quiet word: who is followed, or, for a
        // stage's first seconds, how to follow someone; on a touch screen
        // how to follow one by a tap, quietly after it or alone.
        let (said, tap) = watch.map_or((None, None), |w| {
            let name = w.focus.and_then(|seat| names.get(seat).copied());
            watch_label(&w, name, screen.touch, self.page.is_some())
        });
        let said = said
            // A live stage the room lost (it restarted): the play goes on,
            // reported at its end.
            .or_else(|| {
                battle
                    .filter(|b| b.live_lost())
                    .map(|_| ddi_l10n::msg::room::live_lost().into())
            });
        let (label, label_note) = match said {
            Some(said) => (Some(said), tap),
            None => (tap, None),
        };
        // While one is followed: how to follow another, after the label
        // (a key's cap or the pad's shoulder; a field is tapped on a
        // touch screen).
        let label_key = watch
            .filter(|w| w.focus.is_some() && !w.over && !screen.touch)
            .and_then(|_| session.follow_key())
            .map(|k| {
                let cap = match k {
                    ddi_session::play::PolicyKey::Key(code) => {
                        ddi_ui::controller_hints::policy_keycap(code).label().to_string()
                    }
                    ddi_session::play::PolicyKey::Pad(name) => name.to_string(),
                };
                (cap, String::from(ddi_l10n::msg::room::watch_next()))
            });
        // A stage's opponents beside the field: what their miniatures
        // show around them.
        // A stage watched after the player is out of it: the mark over
        // their own dimmed field and the skip's words.
        // The mark of the player's own field out of the stage: they left
        // it, or are out.
        let own_word = watch
            .filter(|w| !w.why.spectates())
            .map(|w| -> String {
                match w.why {
                    ddi_session::play::Watching::Left => ddi_l10n::msg::room::play_forfeit().into(),
                    _ => ddi_l10n::msg::room::play_out().into(),
                }
            });
        let own_out = watch
            .zip(own_word.clone())
            .map(|(w, mark)| {
                use ddi_l10n::msg::room as m;
                let skip: Option<String> = (!w.over).then(|| {
                    if screen.touch {
                        m::play_skip_tap().into()
                    } else {
                        m::play_skip("Enter").into()
                    }
                });
                crate::opponents::OwnOut {
                    panel: band_box,
                    mark,
                    skip,
                    dimmed: !following,
                    veil: crate::opponents::OUT_VEIL,
                }
                .clear_of(ddi_render::scene::watermark_area(&geo), screen.ratio)
            })
            // Watched through a seat that ended (an audience's): the view
            // stopped, why said over all of it, and the way back.
            .or_else(|| {
                let w = watch.filter(|w| w.ended)?;
                let why = battle?.seat_end()?;
                use ddi_l10n::msg::room as m;
                let skip: String = if screen.touch {
                    m::audience_ended_back_tap().into()
                } else {
                    m::audience_ended_back("Enter").into()
                };
                Some(crate::opponents::OwnOut {
                    panel: [0.0, 0.0, geo.width, geo.height],
                    mark: ddi_ui::screens::audience::seat_end_text(why).into(),
                    skip: (!w.over).then_some(skip),
                    dimmed: true,
                    veil: crate::opponents::ENDED_VEIL,
                })
            });
        // A play held open to the music's end (round SE, "Song
        // ending"), past its last note: how to skip to the results, on
        // the skip's plate at the band's foot, as a stage watched after
        // the player is out of it says it, nothing dimmed.
        let outro = (watch.is_none() && session.outro_skip()).then(|| {
            use ddi_l10n::msg::prompt as m;
            crate::opponents::OwnOut {
                panel: band_box,
                mark: String::new(),
                skip: Some(if screen.touch {
                    m::play_skip_outro_tap().into()
                } else {
                    m::play_skip_outro("Enter").into()
                }),
                dimmed: false,
                veil: 0.0,
            }
            .clear_of(ddi_render::scene::watermark_area(&geo), screen.ratio)
        });
        // What a tap follows, and where one skips.
        let css = |r: [f32; 4]| r.map(|v| v / screen.ratio);
        let mut watch_at: Vec<(Option<usize>, [f32; 4])> = Vec::new();
        if watch.is_some()
            && let Some(f) = &fields
        {
            // (An empty slot, a paged grid's last page's, follows nobody.)
            watch_at.extend(f.slots.iter().filter(|s| s.seat != usize::MAX).map(|s| {
                let [x, y, w, h] = s.rect;
                (
                    // (The player's own miniature: back to their field.)
                    Some(s.seat).filter(|&seat| Some(seat) != own_seat),
                    css([x.min(s.panel[0]), y, (x + w).max(s.panel[2]), y + h]),
                )
            }));
            // The large field: back to every field.
            watch_at.extend(large.iter().map(|s| (None, css(s.panel))));
            // A paged grid's page words: the next page.
            if self.page.is_some()
                && let Some(l) = f.page_at
            {
                let [x, y, w, h] = l;
                watch_at.push((
                    Some(ddi_session::play::TOUCH_PAGE_SEAT),
                    css([x, y, x + w, y + h]),
                ));
            }
        }
        let lane = fields.as_ref().map_or(0.0, |f| f.lane);
        // The followed competitor's name plate (the feedback round K):
        // who they are, their place of everyone as the stage ranks, Out
        // or Left as their field's mark says it.
        let followed = battle.zip(focus).and_then(|(b, seat)| {
            use ddi_l10n::msg::room as m;
            let o = views_now.get(seat)?;
            let feed = b.feeds().nth(seat)?;
            let (others, me) =
                large_standings(b, &views_now, &session.player, (focus, own_seat), song);
            Some(crate::battle_cue::Followed {
                name: o.name.clone(),
                level: o.level,
                place: me.map(|me| {
                    m::watch_place(crate::rivals::place(&others, me), others.len() + 1).into()
                }),
                out: feed.shown(song).out.then(|| {
                    if feed.left() {
                        m::table_left().into()
                    } else {
                        m::play_out().into()
                    }
                }),
            })
        });
        // The slots as drawn: the miniatures', then the large field's.
        let mut fields = fields;
        let large_at = fields.as_mut().zip(large).map(|(f, l)| {
            f.slots.push(l);
            f.slots.len() - 1
        });
        let shown = battle.zip(fields).map(|(b, fields)| {
            let words = self.shown_words.get_or_insert_with(|| {
                use ddi_l10n::msg::room as m;
                [
                    m::play_out().into(),
                    m::play_won().into(),
                    m::play_last_standing().into(),
                    m::play_forfeit().into(),
                    m::table_left().into(),
                    m::play_failed().into(),
                ]
            });
            let mut opponents = views_now;
            let mut all: Vec<_> = b.feeds().collect();
            if let Some(own) = own_view {
                opponents.push(own);
                all.push(b.own_feed());
            }
            // Life and out as their streams show them.
            for (o, feed) in opponents.iter_mut().zip(all) {
                let shown = feed.shown(song);
                o.life = shown.life;
                o.out = shown.out;
                o.left = shown.out && feed.left();
                o.failed = shown.failed && !shown.out;
            }
            Overlay {
                shown: crate::opponents::Shown {
                    opponents,
                    out: words[0].clone(),
                    left: (words[3].clone(), words[4].clone()),
                    failed: words[5].clone(),
                    // "Stage won", or before it "Last standing" while
                    // attacks against the player are still to come.
                    won: if b.won() {
                        Some(words[1].clone())
                    } else {
                        b.last_standing_me(&session.player).then(|| words[2].clone())
                    },
                    label,
                    label_key,
                    label_note,
                    large: large_at,
                    stale: b.stale_seats(),
                    own: own_seat.zip(own_word),
                    page: self
                        .page
                        .map(|(page, pages)| ddi_l10n::msg::room::play_page(page + 1, pages).into()),
                    cue,
                    // Who attacks the player or is attacked by them: a
                    // name beside a field too small to carry its own.
                    named: links
                        .iter()
                        .filter(|l| l.outline > 0.0 && l.from.is_none())
                        .map(|l| l.seat)
                        .collect(),
                    // DDI's score (the sum) or percent, as the player's
                    // Score display has their own; another ruleset's
                    // percent.
                    score: if session.rules.is_ddi() && !render.ddi_percent {
                        crate::opponents::ScoreShown::Sum
                    } else {
                        crate::opponents::ScoreShown::Percent
                    },
                },
                fields,
            }
        });
        self.links_drawn = links;
        if lyrics.is_none() {
            self.lyrics_shown.clear();
        }
        // An attack against the player (its warning by the receptors) and
        // a full bar waiting (its line under the bar).
        let attack = battle.map(|b| {
            let t = frame.song_time;
            let in_sight = frame.notes.iter().any(|n| {
                n.note_index >= ddi_engine::battle::HAZARD_INDEX_BASE
                    && n.alpha > 0.0
                    && (0.0..=geo.height).contains(&geo.y(n.y))
            });
            // The player's own, or the followed competitor's (the frame
            // is then theirs).
            let incoming = match focus {
                Some(seat) => b.incoming_for(seat),
                None => b.incoming(&session.player),
            };
            let cue = crate::battle_cue::cue(incoming, t, in_sight, render.reduced_motion);
            // The chart played now, where the stage has a ladder: the
            // player's own, or the followed competitor's (none over a
            // spectator's grid).
            let steps: Option<(u8, Vec<(f64, u8)>)> = match focus {
                Some(seat) => b.feeds().nth(seat).map(|f| {
                    (
                        f.start_rung(),
                        f.steps().map(|(_, boundary, rung)| (boundary, rung)).collect(),
                    )
                }),
                None if grid => None,
                // The player's own play keeps the stage's rung numbers
                // (`Player::start_on`).
                None => Some((
                    b.my_start(),
                    session
                        .player
                        .steps()
                        .iter()
                        .map(|st| (st.boundary, st.rung))
                        .collect(),
                )),
            };
            let chart = steps
                .and_then(|(start, steps)| b.chart_line(start, steps, t))
                .and_then(|line| {
                    let text = b.chart_shown(line.rung)?.to_string();
                    let step = line.step.map(|(up, age)| {
                        (up, crate::battle_cue::chart_emphasis(age, render.reduced_motion))
                    });
                    Some((text, step))
                });
            // Failed and playing on (revision 15): said under the gauge,
            // where the waiting line goes (no attacks wait any more).
            let waiting = if focus.is_none() && b.failed_playing_on(&session.player) {
                Some(String::from(ddi_l10n::msg::room::play_failed_on()))
            } else {
                b.waiting(&session.player)
                    .map(|_| String::from(ddi_l10n::msg::room::play_attack_waiting()))
            };
            // How the policy is changed, beside it: the key or the pad's
            // control (on a touch screen the label itself is tapped).
            let policy_key = session.policy_key().and_then(|k| match k {
                ddi_session::play::PolicyKey::Key(_) if screen.touch => None,
                ddi_session::play::PolicyKey::Key(code) => {
                    Some(ddi_ui::controller_hints::policy_keycap(code).label())
                }
                ddi_session::play::PolicyKey::Pad(name) => Some(name.to_string()),
            });
            Attack {
                cue,
                waiting,
                policy: b.policy(&session.player),
                policy_key,
                warnings: std::mem::take(&mut warnings),
                own_out: own_out.clone(),
                chart,
                followed: followed.clone(),
            }
        });
        let skip_at = own_out
            .as_ref()
            .or(outro.as_ref())
            .and_then(|o| o.skip.as_ref().map(|_| css(o.skip_area(screen.ratio))));
        let outro_shown = outro.is_some();
        self.outro_drawn = outro;
        if let Some(w) = watch {
            let seats = shown
                .as_ref()
                .map_or_else(Vec::new, |o| o.fields.slots.iter().map(|s| s.seat).collect());
            let steps = battle.map_or(0, |b| b.feeds().map(|f| f.steps().count() as u64).sum());
            let slots = seats.len();
            self.watch_trace
                .frame((w.focus, self.page, slots), seats, &rungs_drawn, steps);
        } else if self.watch_trace.frames > 0 {
            self.watch_trace = WatchTrace::default();
        }
        self.watch_drawn = watch.map(|w| WatchDrawn {
            view: match (w.why, w.focus) {
                (ddi_session::play::Watching::Spectator, None) => "grid",
                (ddi_session::play::Watching::Spectator, Some(_)) => "focus",
                (ddi_session::play::Watching::Out, _) => "out",
                (ddi_session::play::Watching::Left, _) => "left",
                (ddi_session::play::Watching::Late, None) => "late",
                (ddi_session::play::Watching::Late, Some(_)) => "late-focus",
            },
            focus,
            lane,
            fields: shown.as_ref().map_or_else(Vec::new, |o| {
                o.fields
                    .slots
                    .iter()
                    .filter(|s| s.seat != usize::MAX)
                    .map(|s| (s.seat, css(s.panel)))
                    .collect()
            }),
            label: shown.as_ref().and_then(|o| o.shown.label.clone()),
            note: shown.as_ref().and_then(|o| o.shown.label_note.clone()),
            follow_key: shown
                .as_ref()
                .and_then(|o| o.shown.label_key.as_ref().map(|k| k.0.clone())),
            cue: shown
                .as_ref()
                .and_then(|o| o.shown.cue.as_ref().map(|(c, _)| c.clone())),
            warned: attack
                .as_ref()
                .map_or_else(Vec::new, |a| a.warnings.iter().map(|(s, ..)| *s).collect()),
            mark: own_out.as_ref().map(|o| o.mark.clone()),
            skip: own_out.as_ref().and_then(|o| o.skip.clone()),
            over: w.over,
            page: self.page.map(|(page, pages)| (page + 1, pages)),
            rungs: rungs_drawn.iter().map(|&(_, r)| r).collect(),
            delay: delay_drawn,
            trace: self.watch_trace.clone(),
            song,
            followed_at,
            scene_at,
            plate: attack.as_ref().and_then(|a| a.followed.clone()),
        });
        self.attack_drawn = attack.as_ref().and_then(|a| a.cue);
        self.waiting_drawn = attack.as_ref().is_some_and(|a| a.waiting.is_some());
        self.chart_drawn = attack.as_ref().and_then(|a| {
            a.chart
                .as_ref()
                .map(|(t, step)| (t.clone(), step.map_or(0.0, |(_, k)| k)))
        });
        self.policy_drawn = attack.as_ref().and_then(|a| {
            Some((
                a.policy?,
                crate::battle_cue::policy_area(&geo, span, screen.ratio),
            ))
        });
        let policy_at = self.policy_drawn.map(|(_, r)| r.map(|v| v / screen.ratio));
        // (An attack's parts show even where no miniature fits.)
        let attack_shown = attack.as_ref().is_some_and(|a| {
            a.cue.is_some()
                || a.waiting.is_some()
                || a.policy.is_some()
                || a.own_out.is_some()
                || a.chart.is_some()
                || a.followed.is_some()
        });
        self.plate_drawn = None;
        if lyrics.is_some()
            || shown.is_some()
            || attack_shown
            || outro_shown
            || volume_place.is_some()
            || self.touch_frame.is_some()
        {
            let place = (&geo, span, screen.ratio);
            self.draw_overlay((device, queue, encoder), target, place, lyrics, shown, attack);
        } else {
            self.fields_drawn = None;
        }
        self.host.lap(Lap::Overlay);
        Drawn {
            song_time: frame.song_time,
            quit_at: quit.map(|b| b.map(|v| v / screen.ratio)),
            policy_at,
            volume_at: self.volume.at(),
            watch_at,
            skip_at,
            touch: touch.map(|(c, _)| c),
            receptors: self.receptors,
        }
    }

    /// The pointer's edges on the music's volume since the last frame
    /// (`Drawn::volume_at`), at host second `now`: the level's changes,
    /// for the shell to hand the play ([`crate::play_volume::apply`]).
    pub fn volume_edges(
        &mut self,
        edges: impl IntoIterator<Item = crate::play_volume::Edge>,
        now: f64,
    ) -> Vec<ddi_ui::widgets::volume::VolumeChange> {
        edges
            .into_iter()
            .filter_map(|e| self.volume.pointer(e, now).1)
            .collect()
    }

    /// The music's volume as shown, in percent, and whether its slider is
    /// open (for the shells' debug state).
    pub fn volume_shown(&self) -> (u32, bool) {
        (self.volume.percent(), self.volume.open())
    }

    /// Draws the lyrics' `lines` and what a stage's opponents' miniatures
    /// show around them through the 2D pass over the frame just encoded: through the target's plain
    /// view where it has one (blended encoded, as the menus), else through
    /// the view itself. The play's field is `geo`, `span` lanes wide,
    /// `ratio` target pixels a logical one.
    fn draw_overlay(
        &mut self,
        (device, queue, encoder): (&wgpu::Device, &wgpu::Queue, &mut wgpu::CommandEncoder),
        target: &Target<'_>,
        (geo, span, ratio): (&ddi_render::FieldGeometry, f32, f32),
        lyrics: Option<(
            Vec<ddi_engine::lyrics::LyricLine>,
            ddi_render::lyrics::Place,
        )>,
        shown: Option<Overlay>,
        attack: Option<Attack>,
    ) {
        let outro = self.outro_drawn.clone();
        if !self.ensure_overlay(device, queue, target.format) {
            return;
        }
        let Some((painter, list)) = self.overlay.as_mut() else {
            return;
        };
        // (The frame's draws began at the top of `draw`.)
        list.clear();
        // The touch controls first, under the rest.
        if let Some(f) = self.touch_frame.take() {
            let glyphs = crate::touch_controls::glyph_texture(painter, device, queue);
            self.touch.draw(
                list,
                &f.controls,
                &f.glyphs,
                glyphs,
                &f.held,
                f.now,
                ratio,
                f.reduced,
                f.look,
            );
        }
        {
            let mut measure = painter.measure(1.0);
            if let Some((lines, place)) = &lyrics {
                ddi_render::lyrics::draw(list, lines, place, &mut measure);
            }
            self.fields_drawn = None;
            self.standing_drawn = None;
            if let Some(Overlay { shown, fields }) = shown {
                self.fields_score = shown.score;
                self.fields_cue = crate::opponents::draw_fields(
                    list,
                    &shown,
                    &fields,
                    &self.mini_flashes,
                    &self.mini_locks,
                    ratio,
                    &mut measure,
                    &mut self.memo,
                );
                self.standing_drawn = shown.won;
                self.fields_drawn = Some(fields);
            }
            // A player out of the stage: their own field dimmed, saying
            // why, and how to skip to the results.
            if let Some(o) = attack.as_ref().and_then(|a| a.own_out.as_ref()) {
                crate::opponents::draw_own_out(list, o, ratio, &mut measure);
            }
            // A play held open to the music's end: its skip (round SE).
            if let Some(o) = &outro {
                crate::opponents::draw_own_out(list, o, ratio, &mut measure);
            }
            // Who attacks whom: the outlines and where the lines land,
            // over the miniatures (the lines went under them).
            if let (Some(_), Some(fields)) = (&attack, &self.fields_drawn) {
                crate::attack_links::draw(list, &self.links_drawn, fields, ratio);
            }
            if let Some(a) = &attack {
                // A grid's warnings, each beside its recipient's field.
                for (_, field, cue) in &a.warnings {
                    crate::battle_cue::draw(list, cue, field, span);
                }
                if let Some(cue) = &a.cue {
                    crate::battle_cue::draw(list, cue, geo, span);
                }
                // The cue's line under the life gauge: the policy at the
                // left, the chart at the right, the waiting line under the
                // chart where both are due; where no second line fits, the
                // waiting line in the chart's place but for a step's
                // bright moment.
                let clear = a.policy.map(|policy| {
                    crate::battle_cue::draw_policy(
                        list,
                        &crate::battle_cue::policy_word(policy),
                        a.policy_key.as_deref(),
                        geo,
                        span,
                        ratio,
                        &mut measure,
                    )
                });
                // A followed competitor's name plate, in the policy's
                // place (their field has no policy label).
                let reserve = a.chart.as_ref().map_or(0.0, |(text, _)| {
                    crate::battle_cue::chart_room(text, ratio, &mut measure)
                });
                self.plate_drawn = a.followed.as_ref().map(|who| {
                    crate::battle_cue::draw_followed(
                        list,
                        who,
                        reserve,
                        geo,
                        span,
                        ratio,
                        &mut measure,
                    )
                });
                let clear = match (clear, &self.plate_drawn) {
                    (c, Some(p)) => Some(c.unwrap_or(0.0).max(p.end)),
                    (c, None) => c,
                };
                let bright = crate::battle_cue::chart_bright(a.chart.as_ref());
                let chart = crate::battle_cue::draw_lines(
                    list,
                    a.chart.as_ref(),
                    a.waiting.as_deref(),
                    bright,
                    clear.unwrap_or(0.0),
                    geo,
                    span,
                    ratio,
                    &mut measure,
                );
                if !chart {
                    self.chart_drawn = None;
                }
            }
        }
        // The music's volume over everything else.
        {
            let mut measure = painter.measure(1.0);
            self.volume.draw(list, &mut measure);
        }
        painter.draw(
            device,
            queue,
            encoder,
            target.plain.unwrap_or(target.view),
            target.size,
            1.0,
            None,
            list,
            &mut |_, _| {},
        );
        let Some((lines, _)) = lyrics else {
            return;
        };
        let shown = lines.iter().filter(|l| l.opacity > 0.0).map(|l| &*l.text);
        if !shown
            .clone()
            .eq(self.lyrics_shown.iter().map(String::as_str))
        {
            self.lyrics_shown = shown.map(str::to_string).collect();
        }
    }
}

/// The large field's standings (`crate::rivals`): every competitor's but
/// the followed competitor's (`focus`), as their streams show them at
/// song second `t`, then the player's own where they follow someone
/// (`own_seat`: the seats shown end with it), and whom the slots gather
/// around: the player, the competitor followed, or nobody (a spectator's
/// grid). The player's own read from the battle and their play (`human`),
/// never from a watched frame, which says nobody failed (review finding
/// shell-render-2); all of them ranked by the stage's rule
/// (shell-render-3).
fn large_standings(
    b: &ddi_session::battle::Battle,
    views: &[ddi_session::battle::OpponentView],
    human: &ddi_engine::player::Player,
    (focus, own_seat): (Option<usize>, Option<usize>),
    t: f64,
) -> (Vec<crate::rivals::Standing>, Option<crate::rivals::Standing>) {
    let rank = b.setup().rules.rank_by();
    let all: Vec<crate::rivals::Standing> = views
        .iter()
        .zip(b.feeds())
        .map(|(o, feed)| {
            let shown = feed.shown(t);
            crate::rivals::Standing {
                life: shown.life,
                out: shown.out,
                score: o.sum.map_or(o.score, |s| s as f64),
                // One who left the stage last, as the stage ranks a
                // forfeit (their stream's end said so), whenever it was.
                out_at: match feed.out_at().filter(|_| shown.out) {
                    Some(_) if feed.left() => f64::NEG_INFINITY,
                    Some(at) => at,
                    None => f64::INFINITY,
                },
                rank,
            }
        })
        .collect();
    let own = b.competes().then(|| {
        let view = human.ruleset().score.view();
        let out = !b.me_in(human);
        crate::rivals::Standing {
            life: if out { 0.0 } else { human.ruleset().gauge.life() },
            out,
            score: view.ddi.map_or(view.percent.unwrap_or(0.0), |d| d.score as f64),
            // A forfeit last, as the stage ranks it.
            out_at: match (b.forfeited_at(), human.gauge_failed_at()) {
                (Some(_), _) => f64::NEG_INFINITY,
                (None, Some(at)) => at,
                (None, None) => f64::INFINITY,
            },
            rank,
        }
    });
    standings_shown(all, own, focus, own_seat)
}

/// The seats kept in view whatever the turn: the player's own where
/// they are out of the stage and follow someone (`own_seat`: their way
/// back to their field, review finding shell-render-5), then those the
/// stage keeps (`kept`).
fn pinned_seats(own_seat: Option<usize>, kept: Vec<usize>) -> Vec<usize> {
    own_seat.into_iter().chain(kept).collect()
}

/// [`large_standings`] from everyone's standings (`all`, in seat order)
/// and the player's own (`own`, none for a spectator): those shown as
/// miniatures in the order the seats shown are (all but the followed
/// `focus`, then the player's own where `own_seat` says it is shown), and
/// whom the slots gather around (the followed, else the player).
fn standings_shown(
    all: Vec<crate::rivals::Standing>,
    own: Option<crate::rivals::Standing>,
    focus: Option<usize>,
    own_seat: Option<usize>,
) -> (Vec<crate::rivals::Standing>, Option<crate::rivals::Standing>) {
    match focus {
        Some(f) => {
            let me = all.get(f).copied();
            let others = all
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != f)
                .map(|(_, s)| *s)
                .chain(own.filter(|_| own_seat.is_some()))
                .collect();
            (others, me)
        }
        None => (all, own),
    }
}

/// What a stage's miniatures were arranged for (`crate::opponents::arrange_up_to`).
#[derive(Clone, Copy, Debug, PartialEq)]
struct FieldsKey {
    n: usize,
    geo: ddi_render::FieldGeometry,
    span: f32,
    reverse: bool,
    ratio: f32,
    /// Over the whole screen (a watched stage's grid), not beside a
    /// field.
    grid: bool,
    /// A room of nine's eight at most (Options' "Up to eight").
    most: bool,
}

/// A battle's attacks as a frame shows them (`crate::battle_cue`).
struct Attack {
    cue: Option<crate::battle_cue::Cue>,
    waiting: Option<String>,
    /// The player's attack policy, while its label shows.
    policy: Option<ddi_session::battle::Targeting>,
    /// What changes it, beside it (a key's or a pad control's name).
    policy_key: Option<String>,
    /// A watched grid's warnings: the recipient's seat, its field, the
    /// warning.
    warnings: Vec<(usize, ddi_render::FieldGeometry, crate::battle_cue::Cue)>,
    /// The player's own field after they are out of the stage.
    own_out: Option<crate::opponents::OwnOut>,
    /// The chart played now, where the stage has a ladder, and the step
    /// that brought it: up, and how bright it still is.
    chart: Option<(String, Option<(bool, f32)>)>,
    /// The competitor followed, for the name plate on their field.
    followed: Option<crate::battle_cue::Followed>,
}

/// What a stage's miniatures show over the play in a frame
/// (`crate::opponents::draw_fields`): around them, their places, their
/// judgments' flashes and their lanes a shock locked.
struct Overlay {
    shown: crate::opponents::Shown,
    fields: crate::opponents::Fields,
}

/// Round DE: where a play's receptors' row stays above (target pixels:
/// [`ddi_render::RenderOptions::receptor_floor`]) under the touch
/// controls `c` on a `size` target (`ratio` of its pixels a logical
/// one): under Reverse on an upright screen, a gap above the controls'
/// top; none sideways, in normal scroll, or for a layout whose lanes
/// scroll both ways (its receptors at both ends).
pub fn receptor_floor(
    c: &ddi_ui::touch_controls::Controls,
    layout: &ddi_chart::layout::Layout,
    reverse: bool,
    [w, h]: [f32; 2],
    ratio: f32,
) -> Option<f32> {
    let one_way = layout.lanes.iter().all(|l| l.scroll_sign >= 0);
    (reverse && h > w && one_way && !c.groups.is_empty())
        .then(|| (c.top() - ddi_ui::touch_controls::GAP) * ratio)
}

/// Where the dancing hand goes behind the field `geo` (`span` lanes wide)
/// in a stage, `[x, y, width, height]` in the target's pixels (`ratio` a
/// logical pixel): the field's band, from past the receptors' row to the
/// end away from it (the bottom; the top under Reverse), so the receptors
/// never stand over it. The judgment, the combo and the notes do: it is
/// in the background. The hand is shown whole in it
/// (`crate::dance::behind_field_distance`), as a solo play shows it.
///
/// `floor`: where the touch controls begin on an upright screen while
/// they show (round TC2): the band ends above them.
pub fn behind_field(
    geo: &ddi_render::FieldGeometry,
    span: f32,
    reverse: bool,
    ratio: f32,
    floor: Option<f32>,
) -> [f32; 4] {
    let [mid, band] = ddi_render::scene::filter_band(geo, span);
    let (margin, gap) = (12.0 * ratio, 8.0 * ratio);
    // The receptors' row: half a lane either side of its middle, and a
    // little more.
    let row = geo.arrow * 0.6;
    let (y0, y1) = if reverse {
        (margin, geo.receptor_y - row - gap)
    } else {
        (geo.receptor_y + row + gap, geo.height - margin)
    };
    let y1 = floor.map_or(y1, |f| y1.min(f - gap));
    [mid - band / 2.0, y0, band, (y1 - y0).max(0.0)]
}

/// Where the dancing hand goes in a solo play on an upright screen
/// (round TC2, 2026-11-21: there its frame's foot is the screen's
/// bottom, under the touch controls), `[top, height]` in the target's
/// pixels (`ratio` a logical pixel), across where the settings put it
/// (`crate::dance::Preview::set_upright`): a band of the screen clear of
/// the receptors' row, of the judgment down to the combo's foot
/// (`combo_bottom`), and of the touch controls from `floor` down while
/// they show; the lowest such band nearly as tall as the tallest (the
/// one under the combo where it has the room, as the hand stands at the
/// foot of the screen elsewhere; the one between the receptors and the
/// judgment above a pad that leaves too little under the combo).
/// `None` where no band is left.
pub fn upright_band(
    geo: &ddi_render::FieldGeometry,
    span: f32,
    ratio: f32,
    combo_bottom: f32,
    floor: Option<f32>,
) -> Option<[f32; 2]> {
    let (margin, gap) = (12.0 * ratio, 8.0 * ratio);
    let row = geo.arrow * 0.6;
    let judgment = ddi_render::scene::judgement_area(geo, span);
    let middle_bottom = judgment[3].max(combo_bottom);
    let bottom = floor.map_or(geo.height - margin, |f| (f - gap).min(geo.height - margin));
    let mut blocked = [
        [geo.receptor_y - row - gap, geo.receptor_y + row + gap],
        [judgment[1] - gap, middle_bottom + gap],
    ];
    blocked.sort_by(|a, b| a[0].total_cmp(&b[0]));
    // The free bands between `margin` and `bottom`, top to bottom.
    let mut bands = Vec::new();
    let mut at = margin;
    for [from, to] in blocked {
        if from > at {
            bands.push([at, from.min(bottom)]);
        }
        at = at.max(to);
    }
    bands.push([at, bottom]);
    bands.retain(|[a, b]| b - a > 1.0);
    let tallest = bands.iter().map(|[a, b]| b - a).fold(0.0f32, f32::max);
    bands
        .iter()
        .rev()
        .find(|[a, b]| b - a >= UPRIGHT_NEARLY * tallest)
        .map(|&[a, b]| [a, b - a])
}

/// How tall a band lower on an upright screen must be against the
/// tallest for the hand to take it ([`upright_band`]).
const UPRIGHT_NEARLY: f32 = 0.75;

/// A watched stage's moment as the status line words it, `names` the
/// competitors' by seat (`None`: a seat nobody has).
fn watch_words(m: ddi_session::battle::WatchMoment, names: &[&str]) -> Option<String> {
    use ddi_l10n::msg::room as r;
    use ddi_session::battle::WatchMoment;
    let name = |seat: usize| names.get(seat).copied();
    Some(
        match m {
            WatchMoment::Out { seat } => r::watch_cue_out(name(seat)?),
            WatchMoment::Won { seat } => r::watch_cue_won(name(seat)?),
            WatchMoment::Drawn => r::play_cue_stage_drawn(),
            WatchMoment::Attack { from, to } => r::watch_cue_attack(name(from)?, name(to)?),
            WatchMoment::LastStanding { seat } => r::watch_cue_last_standing(name(seat)?),
        }
        .into(),
    )
}

/// A battle's moment as the opponents' status line words it (`None`: one the
/// play does not show), stage `number` being played: one of the battle's
/// events no line said, or an attack's (against the player, or theirs).
fn cue_words(
    cue: ddi_session::announcer::battle::StageCue,
    number: u16,
    rung: impl Fn(u8) -> Option<String>,
) -> Option<String> {
    use ddi_l10n::msg::room as m;
    use ddi_library::announcer::Battle;
    use ddi_session::announcer::battle::StageCue;
    use ddi_session::battle::AttackMoment;
    let event = match cue {
        StageCue::Attack(AttackMoment::Incoming) => {
            return Some(m::play_cue_attack_incoming().into());
        }
        StageCue::Attack(AttackMoment::Launched) => {
            return Some(m::play_cue_attack_launched().into());
        }
        StageCue::Step { rung: r, up: false } => {
            return Some(m::play_cue_step_down(rung(r)?).into());
        }
        StageCue::Step { rung: r, up: true } => {
            return Some(m::play_cue_step_up(rung(r)?).into());
        }
        StageCue::Stay { rung: r } => {
            return Some(m::play_cue_stay(rung(r)?).into());
        }
        StageCue::Event(event) => event,
    };
    Some(
        match event {
            Battle::MatchBegin => m::play_cue_match_begin(),
            Battle::StageBegin => m::play_cue_stage_begin(number),
            Battle::FinalStage => m::play_cue_final_stage(),
            Battle::LifeCritical => m::play_cue_life_critical(),
            Battle::Survivors(n) => m::play_cue_survivors(n),
            Battle::Eliminated => m::play_cue_eliminated(),
            Battle::StageDrawn => m::play_cue_stage_drawn(),
            _ => return None,
        }
        .into(),
    )
}

#[cfg(test)]
mod skins_drawn_tests {
    use super::*;
    use ddi_chart::formats::danoni::{Dos, DosFlags, import};
    use ddi_render::SkinBlending;
    use ddi_session::play::SessionConfig;
    use ddi_ui::state::settings::Settings;

    struct NoImage;

    impl StageContent for NoImage {
        fn size(&self) -> [u32; 2] {
            [1, 1]
        }
        fn write(&self, _: &wgpu::Queue, _: &wgpu::Texture, _: [u32; 2]) {}
    }

    struct Host;

    impl PlayHost for Host {
        type Image = NoImage;
        type Deck = NoMovies;
        fn lua_stopped(&mut self, _: &str, _: &str) {}
        fn draw_texts(&mut self, _: &mut ScriptView<NoImage>) {}
        fn text(&mut self) -> Option<Box<dyn RunRasterizer>> {
            None
        }
        fn seconds(&self) -> f64 {
            0.0
        }
    }

    /// A play's view as WebGL2 has it.
    fn view(device: &wgpu::Device, queue: &wgpu::Queue) -> PlayView<Host> {
        let blending = SkinBlending::Offscreen(wgpu::TextureFormat::Rgba16Float);
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let renderer = Renderer::new(device, queue, format, blending, &[]);
        PlayView::new(Host, renderer)
    }

    /// The dancing hand's picture goes under the field as a skin's quad
    /// does: a play of the built-in arrows with it is drawn offscreen (its
    /// frames refused otherwise, the screen black), one without it is not.
    #[test]
    fn the_hand_under_the_built_in_arrows_is_drawn_as_a_skin_is() {
        let (device, queue) = crate::test_device::device();
        let mut view = view(&device, &queue);
        let song = ddi_chart::formats::sm::parse_sm(
            "#BPMS:0=120;#NOTES:dance-single::Easy:2:0,0,0,0,0:\n1000\n0100\n0010\n0001;",
        )
        .unwrap();
        for hand in [true, false] {
            let settings = Settings {
                dancing_hand: hand,
                ..Settings::default()
            };
            let config = SessionConfig::from_settings(&settings, true, None);
            view.dance.preload(&song, 0.0, 0, &settings, &config);
            view.prepare(&device, &queue);
            assert_eq!(view.renderer.offscreen(), hand);
            view.set_noteskin(&device, &queue, None);
            // A restart, until the hand is readied for it.
            view.dance.reset_preload();
            view.prepare(&device, &queue);
            assert_eq!(view.renderer.offscreen(), hand);
        }
    }

    /// On WebGL2 frames are drawn offscreen while quads are drawn as
    /// skins' are, and changing over makes the scene's pipelines again:
    /// the built-in arrows put on a view a work's layers draw in change
    /// nothing, and those put on one with nothing left to draw so do once.
    #[test]
    fn the_built_in_arrows_leave_the_layers_frames_as_they_are() {
        let (device, queue) = crate::test_device::device();
        let mut view = view(&device, &queue);
        let work = "|difData=5,N|left_data=300|back_data=200,0,a.png|";
        let work = import(&Dos::parse(work, DosFlags::default())).unwrap();
        let track = SpriteTrack::new(&work.songs[0], 0, false);
        view.set_stage_track(Some(track));
        view.prepare(&device, &queue);
        let arrows_put_on = |view: &mut PlayView<Host>| {
            let before = view.renderer.retargets();
            view.set_noteskin(&device, &queue, None);
            view.renderer.retargets() - before
        };
        assert_eq!(arrows_put_on(&mut view), 0);
        view.set_stage_track(None);
        assert_eq!(arrows_put_on(&mut view), 1);
        assert_eq!(arrows_put_on(&mut view), 0);
    }
}

#[cfg(test)]
mod receptor_lift_tests {
    use super::*;
    use ddi_render::FieldGeometry;
    use ddi_ui::touch_controls::{Choice, Controls, GAP, Screen, Style, plan};

    const UPRIGHT: [[f32; 2]; 3] = [[390.0, 844.0], [360.0, 640.0], [820.0, 1180.0]];

    fn single() -> ddi_chart::Layout {
        ddi_chart::Layout::builtin("dance-single").unwrap()
    }

    fn controls(g: &FieldGeometry, size: [f32; 2], style: Style) -> Controls {
        let field = [g.left, g.left + 4.0 * g.arrow];
        let place = Screen::new(size, [0.0; 4]).with_field(field);
        plan(&single(), place, Choice { style, ..Choice::default() }).unwrap()
    }

    /// The combo's foot at its resting size (`ddi_render::hud`'s spots:
    /// from the field's middle, 80 of its units below).
    fn combo_bottom(g: &FieldGeometry) -> f32 {
        g.middle() + 80.0 * g.arrow / 72.0
    }

    /// Round DE: under Reverse on an upright screen with the touch
    /// controls showing, the receptors' row stands just above them (the
    /// Buttons and the Pad, phones and a tablet): its foot a gap above
    /// their top, the judgment and the combo above it (they follow the
    /// field's middle), the dancing hand's band clear of all of them;
    /// nothing moves in normal scroll, sideways, or for a layout whose
    /// lanes scroll both ways.
    #[test]
    fn reverse_upright_lifts_the_receptors_above_the_touch_controls() {
        let layout = single();
        for size @ [w, h] in UPRIGHT {
            let g = FieldGeometry::placed(w, h, 4.0, true, Default::default());
            for style in [Style::Buttons, Style::Pad] {
                let c = controls(&g, size, style);
                let floor = receptor_floor(&c, &layout, true, size, 1.0).unwrap();
                assert_eq!(floor, c.top() - GAP);
                let lifted = g.lifted(Some(floor));
                let row = lifted.arrow * 0.5;
                assert!(lifted.receptor_y + row <= c.top() - GAP + 1e-3, "{size:?} {style:?}");
                assert!(lifted.receptor_y < g.receptor_y, "{size:?} {style:?}: it moved up");
                assert!(lifted.receptor_y >= h * ddi_render::scene::RECEPTOR_LIFT_MOST);
                assert!((lifted.lift() - (g.receptor_y - lifted.receptor_y)).abs() < 1e-3);
                // The judgment and the combo above the row, the life
                // gauge where it was.
                let judged = ddi_render::scene::judgement_area(&lifted, 4.0);
                assert!(judged[1] > lifted.arrow, "{size:?} {style:?}: {judged:?}");
                let top_of_row = lifted.receptor_y - lifted.arrow * 0.6;
                assert!(judged[3] < top_of_row, "{size:?} {style:?}");
                assert!(combo_bottom(&lifted) < top_of_row, "{size:?} {style:?}");
                // The hand's band (round TC2) against the new rows.
                let [top, tall] =
                    upright_band(&lifted, 4.0, 1.0, combo_bottom(&lifted), Some(c.top())).unwrap();
                let (from, to) = (top, top + tall);
                assert!(to <= c.top() - 8.0 + 1e-3, "{size:?} {style:?}");
                let clear = |a: f32, b: f32| to <= a + 1e-3 || from >= b - 1e-3;
                assert!(clear(top_of_row - 8.0, lifted.receptor_y + lifted.arrow * 0.6 + 8.0));
                assert!(clear(judged[1] - 8.0, combo_bottom(&lifted) + 8.0));
                // A stage's band behind the field ends above the row.
                let [_, y, _, rh] = behind_field(&lifted, 4.0, true, 1.0, Some(c.top()));
                assert!(y + rh <= top_of_row - 8.0 + 1e-3);
                // Normal scroll: no floor, and a floor would change nothing.
                assert_eq!(receptor_floor(&c, &layout, false, size, 1.0), None);
                let normal = FieldGeometry::placed(w, h, 4.0, false, Default::default());
                assert_eq!(normal.lifted(Some(floor)), normal);
                assert_eq!(normal.middle(), h / 2.0);
            }
            // No floor: where it always was.
            assert_eq!(g.lifted(None), g);
            assert_eq!((g.lift(), g.middle()), (0.0, h / 2.0));
        }
        // Sideways: the controls sit beside the field, nothing moves.
        let side = [844.0, 390.0];
        let g = FieldGeometry::placed(side[0], side[1], 4.0, true, Default::default());
        for style in [Style::Buttons, Style::Pad] {
            assert_eq!(receptor_floor(&controls(&g, side, style), &layout, true, side, 1.0), None);
        }
        // A layout whose lanes scroll both ways keeps its rows.
        let mut both = single();
        both.lanes[0].scroll_sign = -1;
        let g = FieldGeometry::placed(390.0, 844.0, 4.0, true, Default::default());
        let c = controls(&g, [390.0, 844.0], Style::Pad);
        assert_eq!(receptor_floor(&c, &both, true, [390.0, 844.0], 1.0), None);
        // In target pixels at a device's ratio.
        let r = 3.0;
        assert_eq!(
            receptor_floor(&c, &layout, true, [390.0 * r, 844.0 * r], r),
            Some((c.top() - GAP) * r)
        );
    }

    /// The numbers for the plan (plan `touch-controls`, "Round
    /// DE"): on devices at their pixel ratios (a phone's arrow is capped
    /// at 160 of its pixels), the receptors' row before and after (logical
    /// pixels), the arrows of the field lost, and the reading time at ×2.5
    /// at 150 BPM (2.5 beats a second: 6.25 arrows a second), from the
    /// screen's top to the row; every size.
    #[test]
    #[ignore]
    fn receptor_lift_table() {
        use ddi_ui::touch_controls::Size;
        println!("| screen | controls | size | row before → after | arrows lost | arrows read | at ×2.5, 150 BPM |");
        println!("|---|---|---|---|---|---|---|");
        for ([w, h], r) in [([390.0, 844.0], 3.0), ([360.0, 640.0], 3.0), ([820.0, 1180.0], 2.0)] {
            let g = FieldGeometry::placed(w * r, h * r, 4.0, true, Default::default());
            for style in [Style::Buttons, Style::Pad] {
                for size in [Size::Smaller, Size::Standard, Size::Larger] {
                    let field = [g.left / r, (g.left + 4.0 * g.arrow) / r];
                    let place = Screen::new([w, h], [0.0; 4]).with_field(field);
                    let c = plan(&single(), place, Choice { style, size, ..Choice::default() }).unwrap();
                    let lifted = g.lifted(receptor_floor(&c, &single(), true, [w * r, h * r], r));
                    let per_second = 2.5 * 2.5;
                    let (before, after) = (g.receptor_y / g.arrow, lifted.receptor_y / g.arrow);
                    println!(
                        "| {w}×{h} at {r}× | {style:?} | {size:?} | {:.0} → {:.0} | {:.1} | {before:.1} → {after:.1} | {:.2} → {:.2} s |",
                        g.receptor_y / r,
                        lifted.receptor_y / r,
                        lifted.lift() / g.arrow,
                        before / per_second,
                        after / per_second,
                    );
                }
            }
        }
    }
}

#[cfg(test)]
mod standings_tests {
    use super::*;
    use crate::rivals::Standing;

    fn standing(life: f32) -> Standing {
        Standing {
            life,
            score: f64::from(life) * 1000.0,
            ..Standing::default()
        }
    }

    /// Feedback round P2: on a touch screen a watched stage says, quietly
    /// and throughout, how to follow someone by a tap ("Tap a field to
    /// follow it"): after "Watching [name]" while one is followed, alone
    /// otherwise, in place of the keys' hint ("Tab or tap…"); never once
    /// the stage is over. Elsewhere the keys' hint for the first seconds.
    #[test]
    fn a_touch_screen_says_a_tap_follows_a_field_while_a_stage_is_watched() {
        use ddi_session::play::{WATCH_HINT_SECONDS, WatchView, Watching};
        let view = |focus: Option<usize>, age: f64, over: bool| WatchView {
            why: Watching::Spectator,
            focus,
            age,
            cue: None,
            over,
            page: 0,
            ended: false,
        };
        let tap = Some("Tap a field to follow it".to_string());
        let words = |w: WatchView, touch: bool| watch_label(&w, w.focus.map(|_| "Rio"), touch, false);
        // Touch: the tap's words, after who is followed or alone.
        assert_eq!(words(view(None, 1.0, false), true), (None, tap.clone()));
        assert_eq!(words(view(None, WATCH_HINT_SECONDS + 30.0, false), true), (None, tap.clone()));
        assert_eq!(words(view(Some(2), 40.0, false), true), (Some("Watching Rio".into()), tap.clone()));
        assert_eq!(words(view(Some(2), 40.0, true), true), (Some("Watching Rio".into()), None), "over");
        // A player out of the stage watching on: the same.
        let out = WatchView {
            why: Watching::Out,
            ..view(None, 1.0, false)
        };
        assert_eq!(words(out, true), (None, tap.clone()));
        // Not a touch screen: the keys' hint for the first seconds, then
        // nothing; who is followed.
        assert_eq!(words(view(None, 1.0, false), false), (Some("Tab or tap a field to follow one player".into()), None));
        assert_eq!(words(view(None, WATCH_HINT_SECONDS + 1.0, false), false), (None, None));
        assert_eq!(words(view(Some(2), 40.0, false), false), (Some("Watching Rio".into()), None));
        assert_eq!(words(out, false), (None, None));
    }

    /// A player out of a large stage has the last place among everyone,
    /// whether they follow someone or not; while
    /// they follow someone their own standing is among those shown, last
    /// as their seat is, and their own miniature is kept in view (review
    /// findings shell-render-2 and shell-render-5).
    #[test]
    fn a_player_out_of_a_large_stage_is_placed_last_and_keeps_their_miniature() {
        let all: Vec<Standing> = (0..30).map(|i| standing(1.0 - i as f32 / 40.0)).collect();
        let own = Standing {
            life: 0.0,
            out: true,
            out_at: 20.0,
            ..Standing::default()
        };
        // Not following anyone: everyone and the player, who is out.
        let (others, me) = standings_shown(all.clone(), Some(own), None, None);
        assert_eq!(others.len(), 30);
        assert_eq!(crate::rivals::place(&others, me.expect("the player")), 31);
        // Following seat 3: the others and the player's own, last.
        let own_seat = Some(30);
        let (others, me) = standings_shown(all.clone(), Some(own), Some(3), own_seat);
        assert_eq!(others.len(), 30, "29 others and the player's own");
        assert_eq!(others.last(), Some(&own));
        // The one followed (seat 3, the fourth best) fourth of 31.
        assert_eq!(crate::rivals::place(&others, me.expect("the one followed")), 4);
        // The rivals' slots on a phone keep the player's own in view.
        let g = ddi_render::FieldGeometry::placed(390.0 * 3.0, 844.0 * 3.0, 4.0, false, Default::default());
        let mut f = crate::opponents::arrange_up_to(30, usize::MAX, &g, 4.0, false, 3.0, &[]).unwrap();
        assert!(f.rotating, "not all fit: the rivals' slots");
        let shown: Vec<usize> = (0..30).filter(|&s| s != 3).chain(own_seat).collect();
        let pinned = pinned_seats(own_seat, Vec::new());
        let mut rivals = crate::rivals::Rivals::default();
        crate::opponents::choose(
            &mut f,
            &crate::opponents::Choosing {
                shown: &shown,
                grid: false,
                page: 0,
                pinned: &pinned,
                time: 1.0,
                reduced: true,
            },
            &mut rivals,
            || (others, me),
        );
        assert!(f.slots.iter().any(|s| s.seat == 30), "{:?}", f.slots.iter().map(|s| s.seat).collect::<Vec<_>>());
    }
}
