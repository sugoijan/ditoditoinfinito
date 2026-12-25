//! Gameplay screen: loads the song (or generates the calibration one), waits
//! for a user gesture (the audio context must be created inside one), starts
//! the play session and shows the results when it ends.
//!
//! Until the play starts the canvas shows the start prompt, the UI core's
//! screen (`ddi_ui::screens::prompt`, step 6.4) on the page's canvas as the
//! results are: the song over its picture, the linked folder to allow, the
//! devices not calibrated yet, an interruption. Start is offered at once;
//! what the play needs loads behind it, and a Start that comes first
//! shows the loading screen until it is all there
//! ([`GameCanvas::try_begin`], plan `start-prompt`). Its
//! choices come back inside the key, click, tap or pad press that made them
//! ([`PromptShell::choose`]): the audio context is made and resumed there,
//! and a linked folder asked for there, with no `await` before.
//!
//! A controller's Start button starts the song too: Chrome and Firefox treat
//! a gamepad press as a user gesture, so the audio context is created in
//! the poll that saw the press, as a keydown does. Safari does not; when the
//! context does not start, the prompt asks for a tap, click or key press
//! instead, and one made while the screen still waits resumes the waiting
//! context.
//!
//! The play screen has no link out of it: the scene draws a quit button
//! (`web::touch`), throughout on touch screens (a coarse pointer, or once
//! a finger has touched the screen), since there is no Escape key, and
//! for a moment after the mouse moved elsewhere, as desktop does; the
//! button runs the same hold or double-tap gesture as Escape.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use crate::component::{Callback, Component, Context, NodeRef};
use ddi_chart::Song;
use ddi_engine::player::Results;
use ddi_engine::sprites::SpriteSource;
use ddi_platform::DeviceProfile;
use ddi_session::backgrounds::{MAX_BACKGROUND_SIDE, MAX_CHANGE_SIDE};
use ddi_session::stage::{MAX_LAYER_SIDE, TEXT_SCALE};
use gloo::events::{EventListener, EventListenerOptions};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::spawn_local;
use web_sys::{AudioBuffer, HtmlElement, KeyboardEvent, PointerEvent};

use crate::calibration::{self, CalMode, Outcome};
use crate::game_loop::GameLoop;
use crate::mods::mods_summary;
use crate::play::{PlaySession, SessionConfig, SessionEvent};
use crate::router::{PlayRoute, Route};
use crate::settings::{Settings, VideoMode};
use crate::songs::{LoadError, load_background, load_layer_image, load_song};
use crate::web::audio::WebAudio;
use crate::web::gamepad::{Gamepads, PadNews};
use crate::web::gfx::{BackendPreference, SurfaceMode};
use crate::web::video::ModuleStatus;
use ddi_library::backgrounds::{self, BgImage};
use ddi_session::announcer::kept::PlayVoice;
use ddi_session::announcer::scene::in_play;
use ddi_ui::screens::failures::LoadFailure;
use ddi_ui::screens::prompt::{
    Badge, PromptChart, PromptChoice, PromptFn, PromptInfo, PromptPicture, PromptState, PromptStep,
    SharedPrompt,
};
use ddi_ui::screens::prompt_options::{PlayOptions, PlayOverrides};
use ddi_ui::screens::sound_check as check_card;
use ddi_ui::state::history::Refusal;

/// How long after the results' Retry a start is not taken (ms).
const PROMPT_GUARD_MS: f64 = 500.0;

/// How long a context created from a pad press may take to start before the
/// screen asks for a real gesture, ms.
const PAD_START_WAIT_MS: u32 = 1500;

/// How long a play started early waits for the song's pictures and
/// scripts after the song was read, ms (desktop's `PICTURES_WAIT`): then
/// it plays with what came, the rest coming during the play as before.
const PICTURES_WAIT_MS: f64 = 5000.0;

/// What the screen plays.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SongSource {
    /// A bundled or imported song by id and chart index.
    Song { id: String, chart: usize },
    /// The generated calibration chart.
    Calibration(CalMode),
}

/// A song ready to play: parsed chart plus either encoded audio bytes (to be
/// decoded) or nothing (the calibration click track is synthesized).
pub(crate) struct Loaded {
    pub(crate) song: Song,
    pub(crate) cpu: Option<Rc<ddi_engine::cpu::Plan>>,
    pub(crate) title: String,
    pub(crate) subtitle: String,
    pub(crate) music_bytes: Option<Vec<u8>>,
    /// Images the background changes show (manifest `bg_images`).
    pub(crate) bg_images: Vec<String>,
    /// Movies they play (manifest `bg_videos` that play, and shared ones).
    pub(crate) bg_videos: Vec<String>,
    /// The random movies it plays where StepMania would
    /// (`backgrounds::random`), by name, in the order they come: none when
    /// Random movies or the videos are off.
    pub(crate) random: Vec<String>,
    /// The song has a background image.
    pub(crate) has_background: bool,
    /// The beat at the play's first frame, on the chart's timing as the
    /// play shifts it (the prompt's generated still is drawn at it).
    pub(crate) first_beat: f64,
    /// Its manifest entry (the results' song).
    pub(crate) entry: Option<ddi_library::manifest::ManifestEntry>,
    /// Its banner as a texture source (`crate::web::textures`).
    pub(crate) banner: Option<String>,
    /// The pictures the load decodes for it ([`Msg::BackgroundLoaded`]
    /// each, decoded or not), and whether its scripts' answer comes
    /// ([`Msg::ScriptsLoaded`]): a play started early waits for them.
    pub(crate) pictures: usize,
    pub(crate) scripts: bool,
}

/// What the start prompt shows behind it: the opening still's or the
/// background's kept file (`crate::web::textures`), under the play's
/// background name and a suffix, and the image's width over its height.
fn prompt_source(kind: &str) -> Option<String> {
    PLAY_BACKGROUND.with(|b| b.borrow().as_ref().map(|n| format!("{n}:{kind}")))
}

thread_local! {
    /// The texture source the current play's background is kept under for
    /// its results (`crate::web::textures::keep`): a name of its own for
    /// every song loaded, since the texture cache keeps what a name showed
    /// (and a name that failed to load).
    static PLAY_BACKGROUND: RefCell<Option<String>> = const { RefCell::new(None) };
    static PLAY_LOADS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// A new name for the background of song `id`, the last one let go.
fn new_play_background(id: &str) -> String {
    release_play_background();
    let n = PLAY_LOADS.with(|c| {
        c.set(c.get() + 1);
        c.get()
    });
    let name = format!("play:{id}:{n}");
    PLAY_BACKGROUND.with(|b| *b.borrow_mut() = Some(name.clone()));
    name
}

/// The current play's background name, while its file is kept.
fn play_background() -> Option<String> {
    PLAY_BACKGROUND
        .with(|b| b.borrow().clone())
        .filter(|n| crate::web::textures::is_kept(n))
}

thread_local! {
    /// The last watched stage's picture kept for the audience's page
    /// beyond its play (`keep_for_audience`): the play's own name, and the
    /// copy's.
    static AUDIENCE_BACKDROP: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// The play's picture `source` kept under a name of its own for the
/// audience's page (the play's files go with the play), the copy before
/// it let go; none where no file is kept for it (a generated still is
/// drawn, not kept).
fn keep_for_audience(source: &str) -> Option<String> {
    if let Some((from, copy)) = AUDIENCE_BACKDROP.with(|b| b.borrow().clone())
        && from == source
    {
        return Some(copy);
    }
    let blob = crate::web::textures::kept(source)?;
    let n = PLAY_LOADS.with(std::cell::Cell::get);
    let copy = format!("audience-backdrop:{n}");
    if let Some((_, old)) = AUDIENCE_BACKDROP.with(|b| b.borrow_mut().take()) {
        crate::web::screen::forget_textures(&old);
        crate::web::textures::keep(&old, None);
    }
    crate::web::textures::keep(&copy, Some(blob));
    AUDIENCE_BACKDROP.with(|b| *b.borrow_mut() = Some((source.to_string(), copy.clone())));
    Some(copy)
}

fn release_play_background() {
    if let Some(old) = PLAY_BACKGROUND.with(|b| b.borrow_mut().take()) {
        // The textures made of them go too (each load has names of its
        // own: kept, they would fill the cache visit after visit).
        crate::web::screen::forget_textures(&old);
        crate::web::textures::keep(&old, None);
        for kind in ["still", "song"] {
            crate::web::textures::keep(&format!("{old}:{kind}"), None);
        }
    }
}

pub(crate) enum Msg {
    GfxReady(Result<Box<GameLoop>, String>),
    /// The history kept the play begun as the given one
    /// (`GameCanvas::begun`): its id, or why it could not.
    PlaySaved(u32, Result<String, String>),
    /// The results waited long enough for the play to be kept.
    SaveWaited,
    /// The app's device was lost and made again.
    DeviceLost,
    /// Escape/Backspace outside of play: leave the screen.
    BackRequested,
    /// The browser's Back during a room's stage's play: the history entry
    /// the play pushed was popped ([`GameCanvas::guard_stage`]).
    BackDuringStage,
    SongLoaded(Result<Rc<Loaded>, LoadError>),
    /// The answer to asking for a linked song's folder.
    Access(bool),
    /// The start prompt's Start: the audio context made inside the gesture
    /// (or a pad's press), and whether it came from a pad the browser may
    /// not count as a gesture.
    Begin(Box<Result<WebAudio, String>>, bool),
    /// The start prompt's Start, with the music decoded already
    /// ([`Msg::Predecoded`]).
    BeginDecoded,
    /// A room's stage's Ready (M7b): the audio context made inside its
    /// press, on which the music decodes ahead, as on song select's
    /// handed-over one: the room's start (no gesture) then plays it.
    ReadyAudio(Box<WebAudio>),
    /// The music, decoded before Start on the context song select handed
    /// over (`crate::web::audio::keep_for_play`).
    Predecoded(Result<(WebAudio, AudioBuffer), String>),
    /// A controller button went down: `(Gamepad.id, control)`.
    PadPress(String, String),
    /// Started from a pad, but the browser kept the audio context
    /// suspended (no gamepad gestures): ask for a tap or key.
    NeedsGesture,
    /// A finger or pen touched the screen.
    TouchSeen,
    Decoded(Result<(WebAudio, AudioBuffer), String>),
    /// The music analyzed for the generated background.
    MusicAnalyzed(Rc<ddi_library::generative::Series>),
    /// A card's action (a song's score, should the results not start).
    CardAction(String),
    /// The prompt's quiet line: calibration's menu (Back comes back).
    Calibrate,
    Session(SessionEvent),
    Retry,
    /// A background image decoded: the song's background or a background
    /// change's (`None`: no such image, or it failed to load).
    BackgroundLoaded(BgImage, Option<web_sys::ImageBitmap>),
    /// An image or text of a work's back and mask layers, decoded, with
    /// its size in the stage's px.
    StageContentLoaded(SpriteSource, Option<(web_sys::ImageBitmap, (f32, f32))>),
    /// The song's scripted backgrounds and foregrounds, loaded (`None`:
    /// they failed; plan `scripted-backgrounds`).
    ScriptsLoaded(Option<Box<crate::scripts::Loaded>>),
    /// A background movie's file, for the game loop to play; whether it
    /// is the song's first movie (probed for the background frame).
    MovieLoaded(
        String,
        crate::web::movie_source::MovieSource,
        ddi_platform::video::VideoFormat,
        bool,
    ),
    /// Time to look at the video decoder's download again (start prompt).
    VideoTick,
    /// The chosen noteskin is being readied: the play waits for it (a skin
    /// readied mid-play would wait for the next play).
    NoteskinLoading,
    /// The chosen noteskin, readied for the chart's layout (`None`: the
    /// built-in arrows), by the load it was asked for in (one after the
    /// prompt's options changed it goes to a later one).
    NoteskinLoaded(u64, Option<Box<crate::noteskins::Prepared>>),
    /// The prompt's play options changed (`PromptShell::choose`).
    OptionsChanged,
    /// The skins one can choose, for the options' skin row.
    PromptSkins(Result<crate::noteskins::Choices, String>),
    /// The chart's best play, read for its ghost (`Settings::ghost`).
    GhostLoaded(Result<ddi_platform::history::PlayEntry, Refusal>),
    /// A replay's skin looked for once its song was read (its folder
    /// waited for access): why it cannot be drawn, if it cannot.
    ReplaySkin(Option<Refusal>),
}

#[derive(Clone, PartialEq)]
pub(crate) struct Props {
    pub(crate) source: SongSource,
    pub(crate) backend: BackendPreference,
    pub(crate) auto: bool,
    pub(crate) cpu: Option<ddi_engine::cpu::Selection>,
    /// Autoplay through the headless tests' fake gamepad.
    pub(crate) auto_pad: bool,
    /// Autoplay bias in seconds (testing aid).
    pub(crate) auto_bias: f64,
    /// Frames take longer while a movie is drawn (testing aid for the
    /// automatic video setting).
    pub(crate) slow: bool,
    /// Asks the app to mount the screen again (a lost device).
    pub(crate) restart: Callback<()>,
    /// A kept play replayed, or its results shown (`crate::replay`).
    pub(crate) replay: Option<Rc<crate::replay::ReplayProp>>,
    /// The chart editor's playtest (`crate::editor`): the song as
    /// edited, from its start second, never kept, back to the editor.
    pub(crate) edit: bool,
    /// The announcer studio's scene in play of this line (its folder,
    /// `crate::studio_scene`): staged, never kept, back to the studio.
    pub(crate) scene: Option<String>,
    /// A practice room's stage (`crate::room`; `#/play?…&stage=<id>`):
    /// played against its CPUs, no play options or countdown, never
    /// kept; its outcome reported to the room (by the game loop, as the
    /// play ends), its results going back to the room.
    pub(crate) room_stage: Option<Rc<ddi_ui::state::room::StageOrder>>,
    /// A stage watched with a room's audience (`#/mp/watch/<link>/stage`,
    /// `crate::online::watch_stage`): its link. The play is the spectator
    /// view fed by the audience's seat, `room_stage` its order: no prompt
    /// to press where the browser starts the sound without one, nothing
    /// reported, no results (back to the audience's page, which shows the
    /// stage's).
    pub(crate) watch: Option<String>,
}

/// The page's few DOM elements around the canvas.
struct PlayDom {
    overlay: HtmlElement,
    /// While a play is on: nothing of the page selectable
    /// (`web::touch::NoSelection`).
    no_selection: Option<crate::web::touch::NoSelection>,

    _pointer: EventListener,
    _moved: EventListener,
}

pub(crate) struct GameCanvas {
    /// The page's DOM, made at the first view.
    dom: RefCell<Option<PlayDom>>,
    /// A finger or a pen was seen (the pointer listener's own copy).
    touch_seen: Rc<std::cell::Cell<bool>>,
    /// Where the app's canvas is put (`web::screen`).
    slot: NodeRef,
    /// The app's canvas, while this screen holds it.
    attachment: Option<crate::web::screen::Attachment>,
    /// The device was lost while the results showed: they stay, and the
    /// screen starts over when the player goes on.
    device_lost: bool,
    _lost: crate::web::screen::Listener,
    debug: NodeRef,
    gfx: Status<&'static str>,
    song: Status<Rc<Loaded>, LoadFailure>,
    /// A linked song whose folder needs the permission asked again: the
    /// handle, the folder's name, and why the last ask failed.
    access: Option<(JsValue, String, Option<String>)>,
    stage: Stage,
    raf: Option<Rc<Frames>>,
    game: Rc<RefCell<Option<GameLoop>>>,
    names: Option<ddi_engine::rules::JudgeNames>,
    /// Layout of the chart played, for the results.
    layout: Option<ddi_chart::Layout>,
    settings: Settings,

    devices: Option<DeviceProfile>,
    /// Song offset (seconds) the current or last play ran with.
    played_offset: f64,
    play_seed: u64,
    hand_restart: bool,
    /// The play's settings changed since the dancing hand was readied
    /// for them ([`GameCanvas::preload_hand`]).
    hand_stale: bool,
    gamepads: Option<Gamepads>,
    /// A pad start left the audio suspended; the prompt asks for a gesture.
    needs_gesture: bool,
    /// Whether the page is still shown: a decode for it stops when not
    /// (an Opus worker ends with it).
    alive: Rc<std::cell::Cell<bool>>,
    /// The music analyzed for the generated background
    /// (`crate::generated`), and whether its analysis began.
    music: Option<Rc<ddi_library::generative::Series>>,
    analyzing: bool,
    /// The announcer's sounds for the play, decoded behind the prompt
    /// (`crate::announcers::load_voice`; none without an announcer, or in
    /// calibration).
    voice: Option<ddi_session::announcer::SharedVoice<AudioBuffer>>,
    /// Touch screen: show the quit button and touch hints.
    touch: bool,
    /// Decoded background images until they are copied to the GPU (which
    /// waits for the renderer, and never happens mid-play).
    backgrounds: Vec<(BgImage, web_sys::ImageBitmap)>,
    /// Back and mask contents decoded before the game was there.
    stage_contents: Vec<(SpriteSource, web_sys::ImageBitmap, (f32, f32))>,
    /// The song's scripts, loaded before the game was there.
    scripts: Option<Option<Box<crate::scripts::Loaded>>>,
    /// Pixels of the back and mask contents decoded so far.
    stage_pixels: u64,
    /// Movie files loaded before the game loop was there.
    movies: Vec<(
        String,
        crate::web::movie_source::MovieSource,
        ddi_platform::video::VideoFormat,
        bool,
    )>,
    /// The video decoder's download, for the start prompt.
    video_line: Option<String>,
    /// The prompt's line on a shared song's download (`crate::share`).
    download_line: Option<String>,
    /// The start prompt's play options (none for a replay or a test), the
    /// ones the settings and the skin were readied with, the skin's load
    /// (its [`Msg::NoteskinLoaded`] answers the latest only), and whether
    /// the skin is to be read again once the song is (they changed before
    /// it was read), or dropped for the built-in arrows.
    options: Option<Rc<RefCell<PlayOptions>>>,
    applied: PlayOverrides,
    skin_load: u64,
    skin_stale: bool,
    skin_none: bool,
    /// The start prompt on the canvas while the play has not started (or
    /// was interrupted), what it shows, and what its choices reach.
    prompt: Option<crate::ui_host::Embedded>,
    prompt_state: SharedPrompt,
    shell: Rc<PromptShell>,
    /// The theme's results could not start: a card says the score.
    results_failed: bool,
    /// The prompt's picture: the still's and the background's kept
    /// sources with their shapes, once loaded.
    still: Option<(String, f32)>,
    song_picture: Option<(String, f32)>,
    /// The noteskin readied before the game loop was there.
    noteskin: Option<Box<crate::noteskins::Prepared>>,
    /// The chosen noteskin is still being readied (the prompt says so).
    skin_loading: bool,
    /// The running context song select handed over, until the music
    /// decodes on it ([`GameCanvas::predecode`]).
    early_audio: Option<WebAudio>,
    /// The check of a sound output this page is for
    /// (`crate::sound_check`).
    check: Option<ddi_ui::state::sound_check::Check>,
    /// The music decodes before Start.
    predecoding: bool,
    /// Start came before the song or the GPU was there: the context made
    /// in its gesture (and whether from a pad), until they are.
    held_start: Option<(Result<WebAudio, String>, bool)>,
    /// Start came while the music decodes on song select's context: the
    /// play goes on once it has (`Msg::Predecoded`).
    start_on_predecode: bool,
    /// The song's pictures decoded or given up so far, its scripts'
    /// answer, and when the song was read (ms), for a play started early
    /// ([`GameCanvas::assets_ready`]).
    pictures_seen: usize,
    scripts_seen: bool,
    song_at: f64,
    /// The pictures of those that did not come, and the load in the log
    /// (`ddi_shell::play_log`, round LP).
    pictures_missing: usize,
    story: ddi_shell::play_log::Load,
    _video_tick: gloo::timers::callback::Interval,
    _keys: Option<EventListener>,
    /// A song's results, the theme's screen on the canvas (step 6.1).
    results: Option<crate::ui_host::Embedded>,
    /// While a screen of the page's shows on the canvas (the prompt, the
    /// results): its host, which takes the keys and the pads.
    results_host: Rc<RefCell<Option<Weak<RefCell<crate::ui_host::Host>>>>>,
    /// The ruleset played by and the music's length, for the results.
    rules: Option<ddi_engine::Ruleset>,
    song_length: f64,
    /// The display's refresh rate as the play started (for the history).
    start_refresh: f64,
    /// Keeping the play: not asked, under way (the results wait a moment
    /// for it), or done (why it failed, if it did).
    save: Save,
    _save_wait: Option<gloo::timers::callback::Timeout>,
    /// The play just kept (its replay).
    play_id: Option<String>,
    /// The plays begun on the page, the last one's number: a restart's
    /// play does not take the answer for the one before it.
    begun: u32,
    /// A replay (`crate::replay`): what it replays; why it cannot be.
    replay: Option<Rc<crate::replay::ReplayProp>>,
    refused: Option<Refusal>,
    /// A replay's results compared with the play's.
    replay_check: Option<ddi_ui::state::history::ReplayCheck>,
    /// The chart's best play's ghost, once read (`Settings::ghost`).
    ghost: Option<ddi_ui::state::history::Ghost>,
    /// The announcer studio's scene in play, if this is one.
    scene: Option<SceneState>,
    /// A room's stage's play guards the browser's Back with a history
    /// entry of its own ([`GameCanvas::guard_stage`]): its listener.
    stage_guard: Option<EventListener>,
    /// The browser's Back left the stage's play (a forfeit, watched on):
    /// its results ask the room's question ([`ResultsScreen::after_back`]).
    left_by_back: bool,
}

/// The history entry's key a stage's play pushes over its own
/// ([`GameCanvas::guard_stage`]).
const STAGE_GUARD: &str = "ddiStageGuard";

/// The announcer studio's scene in play (`Props::scene`,
/// `crate::studio_scene`): what it is said with and how it is staged.
struct SceneState {
    line: ddi_library::announcer::Line,
    said: ddi_session::announcer::scene::director::Said,
    name: String,
    voice_label: String,
    lengths: std::collections::HashMap<ddi_library::announcer::Line, f64>,
    words: std::collections::HashMap<ddi_library::announcer::Line, String>,
    /// Its play, staged once the song is read (`None` after: no play
    /// gives the line).
    staged: Option<Option<in_play::PlayScene>>,
    /// The restart's play again is on.
    restarted: bool,
    /// How long it lasts from its play's start, seconds (the frame's bar).
    seconds: f64,
    /// The lines said so far (the play's, then its results').
    spoken: Vec<String>,
    /// Back to the studio once the results' line is said.
    leave: Option<gloo::timers::callback::Timeout>,
}

/// Where keeping the play in the history is.
#[derive(Clone, Debug, PartialEq)]
enum Save {
    NotAsked,
    Pending,
    Done(Option<String>),
}

/// How long the results wait for the play to be kept, ms (it takes a few;
/// a library waiting for another tab would take longer).
const SAVE_WAIT_MS: u32 = 1000;

/// What the start prompt's choices reach, inside the input that made
/// them (`ddi_ui::screens::prompt::PromptFn`).
pub(crate) struct PromptShell {
    link: crate::component::Scope<GameCanvas>,
    state: SharedPrompt,
    /// The linked folder's handle while the prompt asks for it.
    access: RefCell<Option<JsValue>>,
    /// The context a pad press made, while the screen waits to see
    /// whether it starts; a tap or key press meanwhile resumes it.
    pad_ctx: RefCell<Option<web_sys::AudioContext>>,
    /// The music decoded before Start, and its context, while it waits
    /// for Start ([`Msg::Predecoded`]).
    predecoded: RefCell<Option<(WebAudio, AudioBuffer)>>,
    /// Song select's context while the music decodes on it (or waits for
    /// the song to): Start then goes on with it.
    early_ctx: RefCell<Option<web_sys::AudioContext>>,
    /// When the results' Retry brought the start prompt back (ms, the
    /// page's clock): a tap right after it is the Retry's, not a start.
    retried_at: std::cell::Cell<f64>,
    /// The prompt's play options, changed in the call.
    options: Option<Rc<RefCell<PlayOptions>>>,
}

impl PromptShell {
    fn choose(&self, choice: PromptChoice, cx: &mut ddi_ui::Cx) {
        let send = |m: Msg| self.link.send_message(m);
        match choice {
            PromptChoice::Start => {
                if js_sys::Date::now() - self.retried_at.get() < PROMPT_GUARD_MS {
                    return;
                }
                // A pad's start is waiting: this gesture lets it play.
                if let Some(ctx) = self.pad_ctx.borrow().as_ref() {
                    if cx.in_gesture() {
                        let _ = ctx.resume();
                    }
                    return;
                }
                // Pressed already (the loading screen), or not on offer.
                if self.state.borrow().step != PromptStep::Ready {
                    return;
                }
                // The music decoded already, or decoding, on the context
                // song select handed over: it starts, resumed inside this
                // gesture (or running, for a pad's press or the countdown),
                // once all is ready.
                let early = self
                    .predecoded
                    .borrow()
                    .as_ref()
                    .map(|(a, _)| a.context().clone())
                    .or_else(|| self.early_ctx.borrow().clone());
                if let Some(early) = early
                    && (cx.in_gesture() || early.state() == web_sys::AudioContextState::Running)
                {
                    if cx.in_gesture() {
                        let _ = early.resume();
                    }
                    self.state.borrow_mut().set_step(PromptStep::Loading);
                    send(Msg::BeginDecoded);
                    return;
                }
                // A pad's press: the context is watched until it starts
                // (it may stay suspended), not awaited.
                let from_pad = !cx.in_gesture() || cx.menu_from_pad();
                // A press the browser does not count as an activation, on a
                // page that has had none: a context made now could not
                // start (Firefox and Chrome would say so), so the prompt
                // asks for a gesture at once, as when one stays suspended.
                if from_pad && !crate::web::autoplay::may_start() {
                    send(Msg::NeedsGesture);
                    return;
                }
                // Made and asked to start here, inside the gesture (no
                // `await` before; `AGENTS.md`).
                let audio = WebAudio::new();
                if let Ok(a) = &audio {
                    a.resume_now();
                    if from_pad {
                        *self.pad_ctx.borrow_mut() = Some(a.context().clone());
                    }
                }
                self.state.borrow_mut().set_step(PromptStep::Loading);
                send(Msg::Begin(Box::new(audio), from_pad));
            }
            // A room's Ready, in its press: a context for the play the
            // room starts later, unless one runs already (handed over, or
            // made at an earlier Ready); the countdown's is no gesture.
            PromptChoice::Ready => {
                let early = self
                    .predecoded
                    .borrow()
                    .as_ref()
                    .map(|(a, _)| a.context().clone())
                    .or_else(|| self.early_ctx.borrow().clone());
                if let Some(early) = early {
                    if cx.in_gesture() {
                        let _ = early.resume();
                    }
                    return;
                }
                if !cx.in_gesture() || cx.menu_from_pad() {
                    return;
                }
                if let Ok(a) = WebAudio::new() {
                    a.resume_now();
                    *self.early_ctx.borrow_mut() = Some(a.context().clone());
                    send(Msg::ReadyAudio(Box::new(a)));
                }
            }
            PromptChoice::Back => send(Msg::BackRequested),
            PromptChoice::Allow => {
                // The ask happens here, in the gesture.
                if let Some(handle) = self.access.borrow().as_ref() {
                    let answer = crate::web::folders::access(handle);
                    self.link
                        .send_future(async move { Msg::Access(answer.await) });
                }
            }
            PromptChoice::Retry => send(Msg::Retry),
            PromptChoice::Calibrate => send(Msg::Calibrate),
            // The sound check's Try again: its run at once, as Start.
            PromptChoice::Action(id)
                if id == check_card::AGAIN && self.state.borrow().sound_check =>
            {
                send(Msg::Retry);
                self.state.borrow_mut().set_step(PromptStep::Ready);
                self.choose(PromptChoice::Start, cx);
            }
            PromptChoice::Action(id) => send(Msg::CardAction(id)),
            // This play's options, at once; the page readies what they
            // change.
            PromptChoice::Option { id, index } => {
                if let Some(o) = &self.options {
                    o.borrow_mut().change(&id, index);
                    o.borrow().show(&mut self.state.borrow_mut());
                    send(Msg::OptionsChanged);
                }
            }
            PromptChoice::SaveOptions => {
                if let Some(o) = &self.options {
                    o.borrow_mut().save();
                    o.borrow().show(&mut self.state.borrow_mut());
                }
            }
        }
    }
}

enum Status<T, E = String> {
    Pending,
    Ready(T),
    Failed(E),
}

enum Stage {
    /// Waiting for the user gesture.
    Idle,
    Decoding,
    /// Decoded, the devices settled, waiting for what the play still
    /// needs (the loading screen, plan `start-prompt`).
    Waiting {
        audio: WebAudio,
        buffer: AudioBuffer,
    },
    Playing,
    Finished {
        results: Box<Results>,
        device_changed: bool,
        /// Why the automatic setting turned the background videos off.
        video_stopped: Option<ddi_platform::video::StopReason>,
        /// What kept background videos from playing.
        video_trouble: Option<ddi_platform::video::VideoTrouble>,
    },
    Aborted,
    /// Tab hidden or audio context suspended mid-play.
    Interrupted,
    Error(LoadFailure),
}

impl Component for GameCanvas {
    type Message = Msg;
    type Properties = Props;

    fn create(ctx: &Context<Self>) -> Self {
        let replay = ctx.props().replay.clone();
        let refused = replay.as_ref().and_then(|r| r.refused.clone());
        // A replay is drawn with its own settings (`Replay::settings`).

        let mut play_settings = play_settings(replay.as_deref());
        // The announcer studio's scene in play: what the studio staged
        // (a reload staged nothing: back to the studio), played with the
        // settings its line wants.
        let mut voice = None;
        let scene = match ctx.props().scene.as_deref() {
            Some(folder) => match crate::studio_scene::take(folder) {
                Some(play) => {
                    if let Some(pick) = in_play::pick(play.line) {
                        play_settings = pick.settings(&play_settings);
                    }
                    voice = Some(Rc::new(RefCell::new(play.voice)));
                    Some(SceneState {
                        line: play.line,
                        said: play.said,
                        name: play.name,
                        voice_label: play.voice_label,
                        lengths: play.lengths,
                        words: play.words,
                        staged: None,
                        restarted: false,
                        seconds: 0.0,
                        spoken: Vec::new(),
                        leave: None,
                    })
                }
                None => {
                    spawn_local(async { Route::Studio.return_to() });
                    None
                }
            },
            None => None,
        };
        match ctx.props().source.clone() {
            // Refused: nothing to load, the prompt says why.
            SongSource::Song { .. } if refused.is_some() => {}
            SongSource::Song { id, chart } => {
                crate::history::set_current(Some(&id));
                // The shell waits for the prompt, as for a page's screen.
                crate::boot::expect_host();
                load(ctx, id, chart, play_settings.clone())
            }
            SongSource::Calibration(mode) => {
                let song = calibration::song(mode);
                // Drawn with the chosen arrows, as a song is, readied
                // before the start prompt shows (the test starts at once).
                // The audio test holds the skin's beat still
                // (`GameLoop::frame`).
                let skin = noteskin_ready(&Settings::load(), &song, 0, 0.0, None);
                let loaded = Loaded {
                    cpu: None,
                    song,
                    title: mode.title(),
                    subtitle: mode.hint(),
                    music_bytes: None,
                    bg_images: Vec::new(),
                    bg_videos: Vec::new(),
                    random: Vec::new(),
                    has_background: false,
                    first_beat: 0.0,
                    entry: None,
                    banner: None,
                    pictures: 0,
                    scripts: false,
                };
                let link = ctx.link().clone();
                ctx.link().send_future(async move {
                    if let Some(skin) = skin {
                        link.send_message(Msg::NoteskinLoaded(0, skin.await));
                    }
                    Msg::SongLoaded(Ok(Rc::new(loaded)))
                });
            }
        }
        let results_host: Rc<RefCell<Option<Weak<RefCell<crate::ui_host::Host>>>>> =
            Rc::default();
        let keys = web_sys::window().map(|w| {
            let link = ctx.link().clone();
            let results = results_host.clone();
            EventListener::new_with_options(
                &w,
                "keydown",
                EventListenerOptions::enable_prevent_default(),
                move |event| {
                    let Some(e) = event.dyn_ref::<KeyboardEvent>() else {
                        return;
                    };
                    // The hints after the play follow what it was played
                    // with.
                    if !e.repeat() {
                        crate::ui_host::keep_source(
                            ddi_ui::controller_hints::Source::Keyboard,
                        );
                    }
                    // The results take their own keys.
                    if e.repeat() || results.borrow().is_some() {
                        return;
                    }
                    // The prompt and the results take their own keys; in
                    // play the session has Escape; on calibration's card
                    // Escape and Backspace leave.
                    if matches!(e.code().as_str(), "Escape" | "Backspace") {
                        link.send_message(Msg::BackRequested);
                    }
                },
            )
        });
        let gamepads = Gamepads::new();
        if let Some(g) = &gamepads {
            let link = ctx.link().clone();
            let results = results_host.clone();
            g.set_listener(Some(Box::new(move |news| {
                // The prompt and the results take the pads while they show.
                if let Some(host) = results.borrow().as_ref() {
                    crate::ui_host::pad_news(host, news);
                    return;
                }
                if let PadNews::Edge(edge) = news
                    && let (ddi_platform::DeviceId::Gamepad(id), true) =
                        (&edge.device, edge.pressed)
                {
                    // The hints after the play follow what it was played
                    // with.
                    crate::ui_host::keep_source(ddi_ui::controller_hints::Source::Pad {
                        slot: edge.slot,
                        id: id.clone(),
                    });
                    link.send_message(Msg::PadPress(id.clone(), edge.control.clone()));
                }
            })));
        }
        let video_tick = {
            let link = ctx.link().clone();
            gloo::timers::callback::Interval::new(250, move || link.send_message(Msg::VideoTick))
        };
        let prompt_state = SharedPrompt::default();
        if let SongSource::Song { id, .. } = &ctx.props().source {
            prompt_state
                .borrow_mut()
                .set_base(crate::web::screen::song_backdrop(id));
        }
        // Start at once: the song loads behind it.
        prompt_state.borrow_mut().set_step(PromptStep::Ready);
        // The arrows-only calibration is muted by design: no volume on its
        // card (the sound tests have it: their click track plays at the
        // volume; round AD).
        if matches!(
            ctx.props().source,
            SongSource::Calibration(mode) if mode.muted()
        ) {
            prompt_state.borrow_mut().set_without_volume(true);
        }
        let check = match &ctx.props().source {
            SongSource::Calibration(mode) => crate::sound_check::pending(mode.id()),
            _ => None,
        };
        prompt_state.borrow_mut().sound_check = check.is_some();
        // Song select's context, for this play (not a replay's).
        let early_audio = match &ctx.props().source {
            SongSource::Song { id, chart } if ctx.props().replay.is_none() => {
                crate::web::audio::take_for_play(id, *chart)
            }
            _ => None,
        };
        // Song select's play, its context handed over and running: the
        // prompt counts down to Start, which then only starts the sound on
        // it. Not where Start must make the context (a direct address, a
        // replay, a playtest, calibration): an automatic Start is no
        // gesture (plan `start-prompt`).
        if ctx.props().watch.is_some() {
            // A stage watched with the audience starts at once, no card:
            // on the context handed over, else on one made now where the
            // browser lets it start, else (no press yet: a reload) the
            // prompt asks for one tap and the stage plays from where it
            // stands (`crate::online::stage_audio`).
            prompt_state.borrow_mut().set_no_card(true);
        } else if early_audio.is_some() && !ctx.props().edit {
            // A scene's play starts a moment after its prompt shows; at
            // once, no card, where it is of a line said long after one.
            let line = scene.as_ref().map(|sc: &SceneState| sc.line);
            let no_card = line.is_some_and(|l| !in_play::opens_on_prompt(l));
            let countdown = match line {
                Some(_) if no_card => None,
                Some(_) => Some(1.0),
                None => Some(play_settings.start_countdown),
            };
            let mut prompt = prompt_state.borrow_mut();
            prompt.set_countdown(countdown);
            prompt.set_no_card(no_card);
        }
        // A song's prompt offers this play's options (not a replay's, drawn
        // with its own, nor a test's); the skins for its skin row come
        // from storage.
        let options = match &ctx.props().source {
            SongSource::Song { id, chart }
                if replay.is_none()
                    && ctx.props().cpu.is_none()
                    && ctx.props().room_stage.is_none() =>
            {
                let mut o = PlayOptions::new(
                    play_settings.clone(),
                    "",
                    ddi_ui::screens::data::Platform::Web,
                );
                // On a touch screen, this play's touch controls too.
                o.set_touch(crate::ui_host::kept_source_is_touch() || coarse_pointer());
                // The chart's layout, where song select showed it: its
                // skin row from the first frame (else once the song is read).
                if let Some(layout) = crate::songs::shown_chart_layout(id, *chart) {
                    o.set_layout(&layout.id);
                }
                if let Some(c) = crate::noteskins::choices_cached() {
                    o.set_noteskins(c.skins.clone(), c.complete);
                }
                o.show(&mut prompt_state.borrow_mut());
                ctx.link()
                    .send_future(async { Msg::PromptSkins(crate::noteskins::choices().await) });
                Some(Rc::new(RefCell::new(o)))
            }
            _ => None,
        };
        let shell = Rc::new(PromptShell {
            options: options.clone(),
            link: ctx.link().clone(),
            state: prompt_state.clone(),
            access: RefCell::new(None),
            pad_ctx: RefCell::new(None),
            predecoded: RefCell::new(None),
            early_ctx: RefCell::new(early_audio.as_ref().map(|a| a.context().clone())),
            retried_at: std::cell::Cell::new(f64::NEG_INFINITY),
        });
        GameCanvas {
            dom: RefCell::new(None),
            touch_seen: Rc::new(std::cell::Cell::new(false)),
            slot: NodeRef::default(),
            attachment: None,
            device_lost: false,
            _lost: {
                let link = ctx.link().clone();
                crate::web::screen::on_lost(move || link.send_message(Msg::DeviceLost))
            },
            debug: NodeRef::default(),
            gfx: Status::Pending,
            song: Status::Pending,
            access: None,
            stage: Stage::Idle,
            raf: None,
            game: Rc::new(RefCell::new(None)),
            music: None,
            analyzing: false,
            names: None,
            layout: None,
            settings: play_settings,

            devices: None,
            played_offset: 0.0,
            play_seed: crate::play::random_seed(),
            hand_restart: false,
            hand_stale: false,
            gamepads,
            needs_gesture: false,
            alive: Rc::new(std::cell::Cell::new(true)),
            voice,
            touch: coarse_pointer(),
            backgrounds: Vec::new(),
            stage_contents: Vec::new(),
            scripts: None,
            stage_pixels: 0,
            movies: Vec::new(),
            noteskin: None,
            skin_loading: false,
            early_audio,
            check,
            predecoding: false,
            options,
            applied: PlayOverrides::default(),
            skin_load: 0,
            skin_stale: false,
            skin_none: false,
            held_start: None,
            start_on_predecode: false,
            pictures_seen: 0,
            scripts_seen: false,
            song_at: 0.0,
            pictures_missing: 0,
            story: ddi_shell::play_log::Load::new(
                ddi_ui::said::song(&story_song(&ctx.props().source)),
                match &ctx.props().source {
                    SongSource::Song { chart, .. } => *chart,
                    SongSource::Calibration(_) => 0,
                },
                story_now(),
            ),
            video_line: None,
            download_line: None,
            prompt: None,
            prompt_state,
            shell,
            results_failed: false,
            still: None,
            song_picture: None,
            _video_tick: video_tick,
            _keys: keys,
            results: None,
            results_host,
            rules: None,
            song_length: 0.0,
            start_refresh: 0.0,
            save: Save::NotAsked,
            _save_wait: None,
            play_id: None,
            begun: 0,
            replay,
            refused,
            replay_check: None,
            ghost: None,
            scene,
            stage_guard: None,
            left_by_back: false,
        }
    }

    fn rendered(&mut self, ctx: &Context<Self>, first_render: bool) {
        if !first_render {
            return;
        }
        let attached = self
            .slot
            .cast::<web_sys::Element>()
            .and_then(|slot| crate::web::screen::attach(&slot, "game-canvas"));
        let Some(canvas) = attached
            .is_some()
            .then(crate::web::screen::canvas)
            .flatten()
        else {
            ctx.link()
                .send_message(Msg::GfxReady(Err("canvas element missing".into())));
            return;
        };
        self.attachment = attached;
        let dpr = web_sys::window()
            .map(|w| w.device_pixel_ratio())
            .unwrap_or(1.0);
        let rect = canvas.get_bounding_client_rect();
        canvas.set_width((rect.width() * dpr).round().max(1.0) as u32);
        canvas.set_height((rect.height() * dpr).round().max(1.0) as u32);
        let link = ctx.link().clone();
        let on_event = ctx.link().callback(Msg::Session);
        // `gfx=gl`: the app's device on WebGL2 from now on.
        if ctx.props().backend == BackendPreference::WebGl2 {
            crate::web::screen::require_gl();
        }
        let video = self.settings.video;
        let frame = self.settings.background_frame;
        let slow = ctx.props().slow;
        let framed = self
            .scene
            .as_ref()
            .map(|sc| crate::studio_scene::FrameSpec {
                line: sc.line,
                name: sc.name.clone(),
                voice_label: sc.voice_label.clone(),
                caption: String::new(),
                words: sc.words.clone(),
                lengths: sc.lengths.clone(),
            });
        spawn_local(async move {
            let result = crate::web::screen::gfx().await.map(|gfx| {
                gfx.set_mode(SurfaceMode::Scene);
                // The canvas made with the device (another, if it was made
                // again since).
                let canvas = crate::web::screen::canvas().unwrap_or(canvas);
                gfx.resize(canvas.width(), canvas.height());
                let mut game = Box::new(GameLoop::new(gfx, canvas, on_event, framed));
                game.set_video(video, frame, slow);
                game
            });
            link.send_message(Msg::GfxReady(result));
        });
    }

    fn update(&mut self, ctx: &Context<Self>, msg: Self::Message) -> bool {
        let render = self.handle(ctx, msg);
        self.sync_prompt(ctx);
        // The quit button over the play (drawn in the scene).
        crate::web::touch::set_quit_shown(matches!(self.stage, Stage::Playing), self.touch);
        render
    }

    fn view(&self, ctx: &Context<Self>) {
        self.page(ctx)
    }

    fn destroy(&mut self, ctx: &Context<Self>) {
        self.alive.set(false);
        self.leave_stage(ctx);
        self.teardown();
    }
}

impl GameCanvas {
    fn handle(&mut self, ctx: &Context<Self>, msg: Msg) -> bool {
        match msg {
            Msg::GfxReady(Ok(mut game)) => {
                self.gfx = Status::Ready(game.backend_name());
                game.set_debug_element(self.debug.cast::<HtmlElement>());
                *self.game.borrow_mut() = Some(*game);
                self.apply_background();
                // A Start that came first goes on.
                self.resume_start(ctx);
                // The prompt draws (`sync_prompt`); the play's frames start
                // with the play.
                true
            }
            Msg::DeviceLost => {
                // The results stay (a phone loses contexts under memory
                // pressure); anything else starts over on the new device.
                if matches!(self.stage, Stage::Finished { .. }) {
                    self.device_lost = true;
                    self.raf = None;
                    self.game.borrow_mut().take();
                    // The results' screen draws on the new device, as it was.
                    if let Some(r) = &self.results {
                        r.device_lost();
                    }
                } else {
                    ctx.props().restart.emit(());
                }
                false
            }
            Msg::GfxReady(Err(e)) => {
                self.gfx = Status::Failed(e);
                true
            }
            Msg::SongLoaded(Ok(song)) => {
                if let SongSource::Song { chart, .. } = &ctx.props().source {
                    let layout = song
                        .song
                        .charts
                        .get(*chart)
                        .and_then(|c| song.song.layout_of(c))
                        .map(|l| l.id)
                        .unwrap_or_default();
                    self.story.chart_read(story_now(), &layout, None);
                }
                // The chart is at hand: its stale plays are judged again.
                if let SongSource::Song { id, .. } = &ctx.props().source {
                    crate::history::chart_loaded(id, &song.song);
                }
                // The chart's expectation by part, made in a worker behind
                // the prompt where the experimental remarks ask for it
                // (round E5b): a play that has an outlook, not autoplayed
                // (an autoplay never reads it, review 8), of a chart the
                // estimator may read, asked once a session.
                if let SongSource::Song { chart, .. } = &ctx.props().source
                    && let Some(digest) = ddi_ui::state::expected::to_make(
                        &self.settings,
                        self.purpose(ctx).has_outlook(),
                        ctx.props().auto,
                        &song.song,
                        *chart,
                    )
                {
                    crate::expected::make(&song.song, *chart, digest);
                }
                // A replay's chart is the one played (by its content).
                if let (Some(r), SongSource::Song { chart, .. }) =
                    (self.kept(), &ctx.props().source)
                    && r.chart(&song.song) != Ok(*chart)
                {
                    self.refused = Some(r.chart(&song.song).err().unwrap_or(Refusal::ChartChanged));
                }
                // The options' skin row is the chart's layout's.
                if let (Some(o), SongSource::Song { chart, .. }) =
                    (&self.options, &ctx.props().source)
                    && let Some(layout) = song
                        .song
                        .charts
                        .get(*chart)
                        .and_then(|c| song.song.layout_of(c))
                {
                    o.borrow_mut().set_layout(&layout.id);
                    o.borrow().show(&mut self.prompt_state.borrow_mut());
                }
                // The announcer's sounds, decoded behind the prompt.
                // None of the lines (plan `announcer-revamp`, 2.24): none,
                // as Off, and the sounds kept from earlier plays let go
                // (review 6, shells L1).
                if self.settings.voice().is_none() {
                    crate::announcers::let_go_of_sounds();
                }
                if let (Some(key), SongSource::Song { chart, .. }) = (
                    self.settings.voice().map(str::to_string),
                    &ctx.props().source,
                ) && self.voice.is_none()
                {
                    let voice = ddi_session::announcer::SharedVoice::default();
                    let ask = PlayVoice::of_play(
                        key,
                        &self.settings,
                        &song.song,
                        *chart,
                        ctx.props().room_stage.is_some(),
                        self.kept(),
                        || crate::settings::Settings::load().announcer,
                    );
                    crate::announcers::load_voice(
                        ask.key,
                        ask.of,
                        ask.takes,
                        ask.replay,
                        voice.clone(),
                        self.alive.clone(),
                    );
                    self.voice = Some(voice);
                }
                self.song = Status::Ready(song);
                self.song_at = js_sys::Date::now();
                // A scene's play staged now: its prompt's caption.
                self.stage_scene(ctx);
                // Options changed before the song was read: its skin again.
                if std::mem::take(&mut self.skin_stale) {
                    self.restart_skin(ctx);
                }
                self.predecode(ctx);
                self.resume_start(ctx);
                if self.refused.is_none() && self.replay.as_ref().is_some_and(|r| r.view_results) {
                    self.show_kept_results(ctx);
                }
                self.read_ghost(ctx);
                // How the player's presses were timed, for this play's
                // correction where they are corrected.
                if self.purpose(ctx).corrects_presses(ctx.props().auto) {
                    crate::history::plays().read_presses(&self.settings);
                }
                // Its skin, when the loader could not look (the folder
                // waited for access).
                if let (Some(r), Status::Ready(song), SongSource::Song { chart, .. }) = (
                    self.replay
                        .as_ref()
                        .filter(|r| !r.skin_checked && r.refused.is_none()),
                    &self.song,
                    &ctx.props().source,
                ) && self.refused.is_none()
                    && let (Some(replay), Some(c)) =
                        (r.replay.clone(), song.song.charts.get(*chart))
                {
                    let layout = c.layout.clone();
                    ctx.link().send_future(async move {
                        Msg::ReplaySkin(crate::replay::missing_skin(&replay, &layout).await)
                    });
                }
                true
            }
            Msg::ReplaySkin(why) => {
                // Refused before it plays (never mid-play).
                if why.is_some() && matches!(self.stage, Stage::Idle) {
                    self.refused = why;
                    return true;
                }
                false
            }
            Msg::GhostLoaded(entry) => {
                let Status::Ready(song) = &self.song else {
                    return false;
                };
                self.ghost = entry
                    .and_then(|e| ddi_ui::state::history::Replay::from_entry(&e))
                    .and_then(|r| ddi_ui::state::history::Ghost::of(&r, &song.song))
                    .map_err(|e| {
                        ddi_log::debug!(
                            target: "ddi::history",
                            why = %ddi_session::said::refusal(&e),
                            "no ghost for this play"
                        );
                    })
                    .ok();
                false
            }
            Msg::BackgroundLoaded(what, image) => {
                self.pictures_seen += 1;
                self.pictures_missing += usize::from(image.is_none());
                if let Status::Ready(song) = &self.song
                    && self.pictures_seen >= song.pictures
                {
                    self.story.pictures_ready(
                        story_now(),
                        self.pictures_seen - self.pictures_missing,
                        self.pictures_missing,
                    );
                }
                if let Some(image) = image {
                    // The prompt's picture: the still, else the background
                    // (as the play opens on them), kept under its own name.
                    let shape = image.width() as f32 / image.height().max(1) as f32;
                    match what {
                        BgImage::Still => self.still = prompt_source("still").map(|s| (s, shape)),
                        BgImage::Song => {
                            self.song_picture = prompt_source("song").map(|s| (s, shape))
                        }
                        _ => {}
                    }
                    self.backgrounds.push((what, image));
                    self.apply_background();
                }
                self.try_begin(ctx)
            }
            Msg::StageContentLoaded(source, content) => {
                if let Some((bitmap, size)) = content {
                    let pixels = u64::from(bitmap.width()) * u64::from(bitmap.height());
                    if self.stage_pixels + pixels > MAX_LAYER_PIXELS {
                        bitmap.close();
                        ddi_log::warn!(
                            target: "ddi::play",
                            "a work's back and mask images past the memory budget are not shown"
                        );
                        return false;
                    }
                    self.stage_pixels += pixels;
                    self.stage_contents.push((source, bitmap, size));
                    self.apply_background();
                }
                false
            }
            Msg::ScriptsLoaded(loaded) => {
                self.story
                    .scripts_ready(story_now(), loaded.is_some(), false);
                self.scripts = Some(loaded);
                self.scripts_seen = true;
                self.apply_background();
                self.try_begin(ctx)
            }
            Msg::MovieLoaded(name, blob, format, probe) => {
                self.movies.push((name, blob, format, probe));
                self.apply_background();
                false
            }
            Msg::NoteskinLoading => {
                self.skin_loading = true;
                false
            }
            Msg::NoteskinLoaded(load, prepared) => {
                // An earlier load's, the options having changed the skin
                // since: not this play's.
                if load != self.skin_load {
                    if let Some(p) = prepared {
                        p.close();
                    }
                    return false;
                }
                self.skin_loading = false;
                self.skin_none = prepared.is_none();
                match &prepared {
                    Some(p) => self.story.skin_ready(
                        story_now(),
                        &p.key,
                        if p.play.stand_in() {
                            ddi_shell::play_log::SkinFrom::StandIn
                        } else {
                            ddi_shell::play_log::SkinFrom::Load
                        },
                    ),
                    None => self.story.skin_ready(
                        story_now(),
                        "built-in",
                        ddi_shell::play_log::SkinFrom::BuiltIn,
                    ),
                }
                // A second load (after asking for a folder) replaces one
                // not handed over yet.
                if let Some(old) = std::mem::replace(&mut self.noteskin, prepared) {
                    old.close();
                }
                self.apply_background();
                self.try_begin(ctx)
            }
            Msg::OptionsChanged => self.options_changed(ctx),
            Msg::PromptSkins(Ok(c)) => {
                if let Some(o) = &self.options {
                    o.borrow_mut().set_noteskins(c.skins, c.complete);
                    o.borrow().show(&mut self.prompt_state.borrow_mut());
                }
                true
            }
            Msg::PromptSkins(Err(e)) => {
                ddi_log::warn!(
                    target: "ddi::skin",
                    error = %ddi_session::said::js_error(&e),
                    "the skins to choose from were not read"
                );
                false
            }
            Msg::VideoTick => {
                self.preload_hand(ctx);
                // A play started early: the pictures' wait may be over.
                if self.try_begin(ctx) {
                    return true;
                }
                if !matches!(self.stage, Stage::Idle) {
                    return false;
                }
                let status = self
                    .game
                    .try_borrow()
                    .ok()
                    .and_then(|g| g.as_ref()?.video_status());
                use ddi_l10n::msg::prompt;
                let line = status.and_then(|s| match s {
                    ModuleStatus::Idle => Some(prompt::video_loading().into()),
                    ModuleStatus::Loading { loaded, total } if total > 0.0 => Some(
                        prompt::video_progress((loaded / total * 100.0).min(100.0).round()).into(),
                    ),
                    ModuleStatus::Loading { .. } => Some(prompt::video_loading().into()),
                    ModuleStatus::Ready { .. } => None,
                    ModuleStatus::Failed(e) => {
                        Some(prompt::video_failed(ddi_ui::screens::failures::video_text(&e)).into())
                    }
                });
                // A shared song's files coming down: the line moves too.
                let download = crate::share::download_line();
                let changed = line != self.video_line || download != self.download_line;
                self.video_line = line;
                self.download_line = download;
                changed
            }
            Msg::SongLoaded(Err(LoadError::NeedsAccess { handle, name })) => {
                *self.shell.access.borrow_mut() = Some(handle.clone());
                self.access = Some((handle, name, None));
                true
            }
            Msg::SongLoaded(Err(LoadError::Failed(e))) => {
                self.song = Status::Failed(e);
                // No prompt comes: the shell shows the page as it is.
                crate::boot::fail();
                true
            }
            Msg::Access(granted) => {
                if !granted {
                    if let Some((_, _, refused)) = self.access.as_mut() {
                        *refused = Some(ddi_l10n::msg::prompt::access_refused().into());
                    }
                    return true;
                }
                self.access = None;
                self.shell.access.borrow_mut().take();
                if let SongSource::Song { id, chart } = ctx.props().source.clone() {
                    load(ctx, id, chart, self.settings.clone());
                }
                true
            }
            Msg::BackRequested if self.scene.is_some() => {
                // A scene leaves at once, whatever shows.
                self.leave_scene(ctx);
                false
            }
            Msg::BackDuringStage => {
                // The stage is left as the play's quit leaves it (a
                // forfeit, watched on where the others play on: online
                // they are streamed, in practice judged here); the room's
                // question follows on the results (online; practice is
                // never asked). The page stays on the play's address.
                if matches!(self.stage, Stage::Playing) && !self.left_by_back {
                    self.left_by_back = true;
                    if let Some(game) = self.game.borrow_mut().as_mut() {
                        game.leave_play();
                    }
                } else if let Some(history) = web_sys::window().and_then(|w| w.history().ok()) {
                    // Left already, or the play is over (its results, on
                    // the guard's entry): the guard is passed through, the
                    // Back goes where it would have (one `go`, one
                    // `popstate`, to another address).
                    let _ = history.back();
                }
                false
            }
            Msg::BackRequested => {
                // During play the session owns the cancel gesture; the
                // results their own keys. The loading screen leaves.
                if matches!(self.stage, Stage::Playing) || self.results.is_some() {
                    return false;
                }
                // A stage left from its prompt: before the room started it,
                // withdrawn (M7b); once on, a forfeit (the CPUs played to
                // their end), unless already reported.
                if let Some(order) = ctx.props().room_stage.as_deref()
                    && ctx.props().watch.is_none()
                    && crate::room::playing(order.stage.0).is_some()
                {
                    let song = match &self.song {
                        Status::Ready(s) => Some(&s.song),
                        _ => None,
                    };
                    crate::room::leave_prompt(order, song);
                }
                if let Some(game) = self.game.borrow_mut().as_mut() {
                    game.clear_session();
                }
                if !self.leave_check() {
                    back_route(ctx.props()).return_to();
                }
                false
            }
            Msg::Begin(audio, from_pad) => {
                // Started on a context of its own: the one decoded on goes.
                self.shell.predecoded.take();
                // Before the song or the GPU: kept until they come.
                if matches!(self.stage, Stage::Idle)
                    && self.held_start.is_none()
                    && !matches!(
                        (&self.song, &self.gfx),
                        (Status::Ready(_), Status::Ready(_))
                    )
                {
                    self.held_start = Some((*audio, from_pad));
                    return true;
                }
                self.start(ctx, *audio, from_pad)
            }
            Msg::BeginDecoded => {
                if !matches!(self.stage, Stage::Idle) {
                    return false;
                }
                let ready = matches!(
                    (&self.song, &self.gfx),
                    (Status::Ready(_), Status::Ready(_))
                ) && self.shell.predecoded.borrow().is_some();
                if !ready {
                    // Once the music has decoded (and the song and the GPU
                    // are there): `resume_start`.
                    self.start_on_predecode = true;
                    self.resume_start(ctx);
                    return true;
                }
                self.start_on_predecode = false;
                let Some((audio, buffer)) = self.shell.predecoded.take() else {
                    return false;
                };
                self.stage = Stage::Decoding;
                self.needs_gesture = false;
                ctx.link().send_future(async move {
                    // Asked to resume in the gesture already (running, for
                    // a pad's press).
                    audio.resume().await;
                    Msg::Decoded(Ok((audio, buffer)))
                });
                true
            }
            Msg::ReadyAudio(audio) => {
                self.early_audio = Some(*audio);
                self.predecode(ctx);
                false
            }
            Msg::Predecoded(r) => {
                self.predecoding = false;
                self.shell.early_ctx.take();
                match r {
                    Ok((audio, buffer)) if matches!(self.stage, Stage::Idle) => {
                        self.story.music_decoded(
                            story_now(),
                            buffer.duration(),
                            f64::from(buffer.sample_rate()),
                            None,
                        );
                        self.analyze_music(ctx, &buffer);
                        self.shell.predecoded.replace(Some((audio, buffer)));
                    }
                    Ok(_) => {}
                    // Decoded again at Start, which says what went wrong.
                    Err(e) => ddi_log::debug!(
                        target: "ddi::play",
                        error = %ddi_session::said::js_error(&e),
                        "the music was not decoded ahead: again at Start"
                    ),
                }
                self.resume_start(ctx);
                true
            }
            Msg::PadPress(id, control) => {
                // During play the session owns the pad (Back included).
                if matches!(self.stage, Stage::Playing | Stage::Decoding) {
                    return false;
                }
                let standard = self
                    .gamepads
                    .as_ref()
                    .and_then(|g| g.pads().into_iter().find(|p| p.id == id))
                    .is_some_and(|p| p.standard);
                let Some(pad) = self.settings.pad_bindings(&id, standard) else {
                    return false;
                };
                let is_start = pad.start.as_deref() == Some(control.as_str());
                let is_back = pad.back.as_deref() == Some(control.as_str());
                // The prompt takes the pads while it shows (its new-device
                // step plays on with a pad's Start); here what is left: a
                // calibration's card.
                match &self.stage {
                    Stage::Finished { .. } | Stage::Interrupted if is_start => {
                        self.handle(ctx, Msg::Retry)
                    }
                    _ if is_back => self.handle(ctx, Msg::BackRequested),
                    _ => false,
                }
            }
            Msg::TouchSeen => {
                let changed = !self.touch;
                self.touch = true;
                changed
            }
            Msg::NeedsGesture => {
                self.shell.pad_ctx.borrow_mut().take();
                self.stage = Stage::Idle;
                self.held_start = None;
                self.start_on_predecode = false;
                self.needs_gesture = true;
                // A note to read, on the card that shows it.
                self.prompt_state.borrow_mut().set_no_card(false);
                true
            }
            Msg::Decoded(Ok((audio, buffer))) => {
                self.story.music_decoded(
                    story_now(),
                    buffer.duration(),
                    f64::from(buffer.sample_rate()),
                    None,
                );
                self.shell.pad_ctx.borrow_mut().take();
                // The music's length, for tests (a chart's own music).
                if let Some(d) = crate::web::debug_object() {
                    let _ = js_sys::Reflect::set(
                        &d,
                        &"music_seconds".into(),
                        &buffer.duration().into(),
                    );
                }
                // Probe the devices now that the context is running.
                let refresh = self.refresh_hz();
                // Settings' Diagnostics: the output's settings, never its
                // name.
                crate::diagnostics::note_audio(audio.diagnostics());
                let profile = DeviceProfile {
                    audio: audio.fingerprint(),
                    display: crate::web::display::fingerprint(refresh),
                };
                self.settings = self.play_settings();
                self.hand_stale = true;
                // Calibration's page says the delays of these (round SF):
                // the sound output as this play probed it.
                ddi_ui::screens::calibration::set_in_use(ddi_ui::screens::calibration::InUse {
                    audio: Some(profile.audio.id.clone()),
                    display: Some(profile.display.id.clone()),
                });
                self.devices = Some(profile);
                // New devices play on the defaults, kept as their profile
                // from now (no banner, no step: `quiet-calibration.md`); a
                // replay changes no setting.
                if self.replay.is_none() && ctx.props().cpu.is_none() {
                    self.register_devices();
                }
                self.analyze_music(ctx, &buffer);
                self.stage = Stage::Waiting { audio, buffer };
                self.try_begin(ctx);
                true
            }
            Msg::MusicAnalyzed(series) => {
                if let Some(game) = self.game.borrow_mut().as_mut() {
                    game.set_generated_series(series.clone());
                }
                self.music = Some(series);
                false
            }
            Msg::Decoded(Err(e)) => {
                self.shell.pad_ctx.borrow_mut().take();
                self.stage = Stage::Error(LoadFailure::Music(e));
                true
            }
            Msg::Session(SessionEvent::Finished {
                results,
                facts,
                calibration,
                device_changed,
            }) => self.ended(ctx, results, *facts, calibration, device_changed),
            Msg::Session(SessionEvent::Failed { results, facts }) => {
                // Final now: kept even if a quit or an interruption cuts
                // the fail's hold short (never a replay's).
                if let SongSource::Song { id, chart } = &ctx.props().source
                    && self.save == Save::NotAsked
                    && self.replay.is_none()
                {
                    self.record_play(ctx, id, *chart, &results, *facts);
                }
                false
            }
            // Kept before a restart (at its fail): the play now is not.
            Msg::PlaySaved(play, _) if play != self.begun => false,
            Msg::PlaySaved(_, r) => {
                if let Ok(id) = &r {
                    ddi_shell::play_log::kept(id);
                }
                self.play_id = r.as_ref().ok().cloned();
                self.save = Save::Done(r.err());
                self.show_waiting_results(ctx)
            }
            Msg::SaveWaited => self.show_waiting_results(ctx),
            Msg::Session(SessionEvent::Aborted { results, facts }) => {
                // A replay the viewer quit goes back: nothing to show
                // (a kept quit's replay, which quits where the play did,
                // ends on its results as the play's).
                let viewer_quit = self.kept().is_some_and(|r| r.quit_by_viewer(&results));
                if matches!(ctx.props().source, SongSource::Song { .. }) && !viewer_quit {
                    // A quit is a play: kept as one, graded QUIT, its
                    // results shown.
                    self.ended(ctx, results, *facts, None, false)
                } else {
                    crate::history::set_playing(false);
                    self.stage = Stage::Aborted;
                    if let Some(game) = self.game.borrow_mut().as_mut() {
                        game.clear_session();
                    }
                    if !self.leave_check() {
                        back_route(ctx.props()).return_to();
                    }
                    true
                }
            }
            // The same play again at once on its sound and music, nothing
            // kept, the backdrop as it was (main plan decision 79).
            Msg::Session(SessionEvent::Restart) => {
                if let Some(sc) = self.scene.as_mut() {
                    sc.restarted = true;
                    if let Some(g) = self.game.borrow_mut().as_mut() {
                        sc.spoken.extend(g.spoken());
                        if let Some(f) = g.framed.as_mut() {
                            f.restarted();
                        }
                    }
                }
                let session = self
                    .game
                    .borrow_mut()
                    .as_mut()
                    .and_then(|g| g.take_session());
                let Some(session) = session else {
                    return false;
                };
                let (audio, buffer) = session.into_restart();
                if let Some(game) = self.game.borrow_mut().as_mut() {
                    game.clear_session();
                }
                self.play_seed = crate::play::random_seed();
                let supported = match (&self.song, &ctx.props().source) {
                    (Status::Ready(song), SongSource::Song { chart, .. }) => self
                        .settings
                        .dancing_hand_for(&song.song.charts[*chart].layout),
                    _ => false,
                };
                if supported {
                    self.hand_restart = true;
                    self.stage = Stage::Waiting { audio, buffer };
                    self.try_begin(ctx);
                } else {
                    self.begin_session(ctx, audio, buffer, Default::default(), true);
                }
                true
            }
            Msg::Session(SessionEvent::SceneOver) => {
                self.leave_scene(ctx);
                false
            }
            Msg::Session(SessionEvent::Interrupted) if self.scene.is_some() => {
                self.leave_scene(ctx);
                false
            }
            Msg::Session(SessionEvent::Interrupted) => {
                crate::history::set_playing(false);
                self.stage = Stage::Interrupted;
                if let Some(game) = self.game.borrow_mut().as_mut() {
                    game.clear_session();
                }
                // A stage is played once: its forfeit reported (the game
                // loop did), back to the room.
                if ctx.props().room_stage.is_some() {
                    back_route(ctx.props()).return_to();
                }
                true
            }
            Msg::Calibrate => {
                Route::Calibrate.navigate();
                false
            }
            Msg::CardAction(id) => match id.as_str() {
                check_card::ON => {
                    self.leave_check();
                    false
                }
                check_card::CALIBRATE => {
                    if let Some(check) = &self.check {
                        crate::sound_check::leave(check, Some(Route::Calibrate));
                    }
                    false
                }
                "again" => self.handle(ctx, Msg::Retry),
                "songs" => {
                    match &ctx.props().source {
                        SongSource::Song { .. } => back_route(ctx.props()).return_to(),
                        SongSource::Calibration(_) => Route::Songs.return_to(),
                    }
                    false
                }
                _ => false,
            },
            Msg::Retry => {
                self.story.again(story_now());
                self.hand_restart = false;
                self.results_failed = false;
                self.play_seed = crate::play::random_seed();
                if self.device_lost {
                    ctx.props().restart.emit(());
                    return false;
                }
                let had_results = self.close_results();
                if let Some(game) = self.game.borrow_mut().as_mut() {
                    game.clear_session();
                }
                if had_results {
                    self.shell.retried_at.set(js_sys::Date::now());
                }
                // The prompt again (`sync_prompt`).
                self.stage = Stage::Idle;
                self.held_start = None;
                self.start_on_predecode = false;
                // Retry from the results, in its press: the context it
                // kept for the play again, the music decoded on it ahead
                // and the prompt counting down to Start, as from song
                // select (plan `start-prompt`).
                if let SongSource::Song { id, chart } = &ctx.props().source
                    && !ctx.props().edit
                    && let Some(audio) = crate::web::audio::take_for_play(id, *chart)
                {
                    *self.shell.early_ctx.borrow_mut() = Some(audio.context().clone());
                    self.early_audio = Some(audio);
                    self.prompt_state
                        .borrow_mut()
                        .set_countdown(Some(self.settings.start_countdown));
                    self.predecode(ctx);
                }
                true
            }
        }
    }

    /// The page around the canvas: what is not on it yet (a GPU that
    /// failed, calibration's card, results that could not start), the
    /// debug text, the lyrics, the touch quit button.
    fn page(&self, ctx: &Context<Self>) {
        use crate::component::element;
        let root = ctx.root();
        let mut dom = self.dom.borrow_mut();
        let dom = dom.get_or_insert_with(|| {
            let slot = element(root, "div", "game-canvas-slot");
            self.slot.set(&slot);
            // A GPU that failed: plain DOM (nothing draws on the canvas).
            let overlay = element(root, "div", "canvas-overlay error");
            if self.settings.debug {
                let debug = element(root, "pre", "debug-hud");
                self.debug.set(&debug);
            }
            let link = ctx.link().clone();
            let touch = self.touch_seen.clone();
            let game = self.game.clone();
            let pointer = EventListener::new(root, "pointerdown", move |e| {
                let Some(e) = e.dyn_ref::<PointerEvent>() else {
                    return;
                };
                // A scene's frame over the play: its way back.
                let back = game
                    .try_borrow()
                    .ok()
                    .and_then(|g| g.as_ref()?.framed.as_ref()?.back_at());
                let (x, y) = (e.client_x() as f32, e.client_y() as f32);
                if let Some([l, t, r, b]) = back
                    && (l..=r).contains(&x)
                    && (t..=b).contains(&y)
                {
                    link.send_message(Msg::BackRequested);
                    return;
                }
                if !touch.get() && matches!(e.pointer_type().as_str(), "touch" | "pen") {
                    touch.set(true);
                    link.send_message(Msg::TouchSeen);
                }
            });
            // The mouse over the play: the quit button shows a moment.
            let moved = EventListener::new(root, "pointermove", move |e| {
                if let Some(e) = e.dyn_ref::<PointerEvent>()
                    && e.pointer_type() == "mouse"
                {
                    crate::web::touch::mouse_moved(crate::web::clock::PerformanceClock::now_ms());
                }
            });
            PlayDom {
                overlay,
                no_selection: None,
                _pointer: pointer,
                _moved: moved,
            }
        });
        let playing = matches!(self.stage, Stage::Playing);
        if playing != dom.no_selection.is_some() {
            dom.no_selection = playing.then(|| crate::web::touch::NoSelection::new(root));
        }

        root.set_class_name(if playing {
            "game-canvas-host playing"
        } else {
            "game-canvas-host"
        });
        match &self.gfx {
            Status::Failed(e) => {
                dom.overlay.set_hidden(false);
                if dom.overlay.child_element_count() == 0 {
                    let page = element(&dom.overlay, "div", "");
                    crate::component::no_gpu(&page, e);
                }
            }
            _ => dom.overlay.set_hidden(true),
        }
    }

    /// The page goes with a room's stage still handed to it (the
    /// browser's Back during its play or its watched-on forfeit, from its
    /// prompt, an address typed; review3 web-4): left as the game's own
    /// ways leave it, so that the room is never stuck in it: from the
    /// prompt withdrawn (or a forfeit once begun), from the play a
    /// forfeit whose outcome is reported now.
    fn leave_stage(&mut self, ctx: &Context<Self>) {
        let Some(order) = ctx.props().room_stage.as_deref() else {
            return;
        };
        if ctx.props().watch.is_some() || crate::room::playing(order.stage.0).is_none() {
            return;
        }
        if matches!(self.stage, Stage::Playing) {
            // (The route can change inside a frame, the game loop
            // borrowed: then once it returns.)
            let game = self.game.clone();
            let leave = move || {
                if let Ok(mut g) = game.try_borrow_mut()
                    && let Some(g) = g.as_mut()
                {
                    g.leave_stage_now();
                }
            };
            if self.game.try_borrow_mut().is_ok() {
                leave();
            } else {
                crate::web::next_task(leave);
            }
        } else {
            let song = match &self.song {
                Status::Ready(s) => Some(&s.song),
                _ => None,
            };
            crate::room::leave_prompt(order, song);
        }
    }

    fn teardown(&mut self) {
        crate::history::set_playing(false);
        crate::history::set_current(None);
        self.close_prompt();
        self.close_results();
        release_play_background();
        for (_, image) in self.backgrounds.drain(..) {
            image.close();
        }
        if let Some(p) = self.noteskin.take() {
            p.close();
        }
        self.early_audio = None;
        self.shell.predecoded.take();
        // The route can change inside a frame (the game loop borrowed):
        // it goes once that returns.
        self.raf = None;
        take_later(&self.game);
        self.attachment = None;
    }
}

/// [`GameCanvas::play_settings`] for `replay`.
fn play_settings(replay: Option<&crate::replay::ReplayProp>) -> Settings {
    match replay {
        Some(r) => r.settings(),
        None => Settings::load(),
    }
}

/// Empties `cell` now, or right after whoever borrows it returns.
fn take_later<T: 'static>(cell: &Rc<RefCell<Option<T>>>) {
    match cell.try_borrow_mut() {
        Ok(mut c) => drop(c.take()),
        Err(_) => {
            let cell = cell.clone();
            crate::web::next_task(move || {
                if let Ok(mut c) = cell.try_borrow_mut() {
                    drop(c.take());
                }
            });
        }
    }
}

impl GameCanvas {
    /// Decodes the song with the audio context the prompt's Start made
    /// inside its gesture (`PromptShell::choose`), waiting for a pad's to
    /// start.
    fn start(
        &mut self,
        ctx: &Context<Self>,
        audio: Result<WebAudio, String>,
        from_pad: bool,
    ) -> bool {
        let ready = matches!(
            (&self.stage, &self.song, &self.gfx),
            (Stage::Idle, Status::Ready(_), Status::Ready(_))
        );
        let audio = match audio {
            Ok(a) if ready => a,
            Ok(a) => {
                // Not waiting for a start (a second press): let it go.
                let _ = a.context().close();
                self.shell.pad_ctx.borrow_mut().take();
                return false;
            }
            Err(e) => {
                self.stage = Stage::Error(LoadFailure::Audio(e));
                return true;
            }
        };
        let Status::Ready(song) = &self.song else {
            return false;
        };
        self.stage = Stage::Decoding;
        let song = song.clone();
        let alive = Rc::clone(&self.alive);
        ctx.link().send_future(async move {
            if from_pad {
                // `resume()` may never settle without a gesture; poll the
                // state instead and give up after a while.
                let mut waited = 0;
                while !audio.running() && waited < PAD_START_WAIT_MS {
                    gloo::timers::future::TimeoutFuture::new(50).await;
                    waited += 50;
                }
                if !audio.running() {
                    return Msg::NeedsGesture;
                }
            } else {
                audio.resume().await;
            }
            audio.wait_for_latency().await;
            let r = match &song.music_bytes {
                Some(bytes) => {
                    audio
                        .decoder()
                        .decode_while(bytes, ddi_session::music_target(&song.song), || alive.get())
                        .await
                }
                None => calibration::click_track(&audio, &song.song)
                    .ok_or_else(|| "could not synthesize the click track".to_string()),
            };
            Msg::Decoded(r.map(|b| (audio, b)))
        });
        self.needs_gesture = false;
        true
    }

    /// Decodes the music on the running context song select handed over
    /// ([`Msg::Predecoded`]), while the prompt waits: Start then only
    /// starts the sound.
    fn predecode(&mut self, ctx: &Context<Self>) {
        let Status::Ready(song) = &self.song else {
            return;
        };
        if self.refused.is_some() || !matches!(self.stage, Stage::Idle) {
            return;
        }
        let Some(audio) = self.early_audio.take() else {
            return;
        };
        if song.music_bytes.is_none() {
            self.shell.early_ctx.take();
            return;
        }
        self.predecoding = true;
        let song = song.clone();
        let alive = Rc::clone(&self.alive);
        ctx.link().send_future(async move {
            audio.wait_for_latency().await;
            let bytes = song.music_bytes.as_deref().unwrap_or_default();
            let r = audio
                .decoder()
                .decode_while(bytes, ddi_session::music_target(&song.song), || alive.get())
                .await;
            Msg::Predecoded(r.map(|b| (audio, b)))
        });
    }

    /// A Start that came before what it needs goes on once it is there:
    /// the context made in its gesture decodes once the song and the GPU
    /// are; song select's once the music decoded on it (gone with a decode
    /// that failed: one of the page's own then, started if the page may).
    fn resume_start(&mut self, ctx: &Context<Self>) {
        if !matches!(self.stage, Stage::Idle) {
            return;
        }
        let there = matches!(
            (&self.song, &self.gfx),
            (Status::Ready(_), Status::Ready(_))
        );
        if !there {
            return;
        }
        if let Some((audio, from_pad)) = self.held_start.take() {
            self.start(ctx, audio, from_pad);
            return;
        }
        if !self.start_on_predecode || self.predecoding {
            return;
        }
        if self.shell.predecoded.borrow().is_some() {
            self.handle(ctx, Msg::BeginDecoded);
            return;
        }
        if self.shell.early_ctx.borrow().is_some() {
            // The decode has not begun (the song came just now).
            return;
        }
        self.start_on_predecode = false;
        if !crate::web::autoplay::may_start() {
            self.handle(ctx, Msg::NeedsGesture);
            return;
        }
        let audio = WebAudio::new();
        if let Ok(a) = &audio {
            a.resume_now();
            *self.shell.pad_ctx.borrow_mut() = Some(a.context().clone());
        }
        self.start(ctx, audio, true);
    }

    /// What the play still waits for (`__DDI_DEBUG.prompt.waiting`).
    fn waiting_for(&self) -> Vec<&'static str> {
        let mut w = Vec::new();
        let waited = js_sys::Date::now() - self.song_at >= PICTURES_WAIT_MS;
        match &self.song {
            Status::Pending => w.push("song"),
            Status::Ready(song) if !waited => {
                if self.pictures_seen < song.pictures {
                    w.push("pictures");
                }
                if song.scripts && !self.scripts_seen {
                    w.push("scripts");
                }
            }
            _ => {}
        }
        if matches!(self.gfx, Status::Pending) {
            w.push("graphics");
        }
        if self.skin_loading {
            w.push("noteskin");
        }

        // A hidden page draws no frame to ready the hand on: its play
        // never waits for it (`Preview::holds_start`).
        if self
            .game
            .borrow()
            .as_ref()
            .is_some_and(|g| g.dance.holds_start(!page_hidden()))
        {
            w.push("dancing hand");
        }
        let decoded =
            self.shell.predecoded.borrow().is_some() || matches!(self.stage, Stage::Waiting { .. });
        if !decoded {
            w.push("audio");
        }
        w
    }

    /// Everything the play waits for but the music is there (or waited
    /// for long enough: the pictures and the scripts).
    fn assets_ready(&self) -> bool {
        self.waiting_for().iter().all(|w| *w == "audio")
    }

    /// The music decoded and the devices settled: the play begins once
    /// all else is ready ([`GameCanvas::assets_ready`]); whether it did.
    fn try_begin(&mut self, ctx: &Context<Self>) -> bool {
        self.preload_hand(ctx);
        if !matches!(self.stage, Stage::Waiting { .. }) || !self.assets_ready() {
            return false;
        }
        let Stage::Waiting { audio, buffer } = std::mem::replace(&mut self.stage, Stage::Decoding)
        else {
            return false;
        };
        let restart = std::mem::take(&mut self.hand_restart);
        let entrance = if restart {
            Default::default()
        } else {
            self.prompt_state.borrow().entrance()
        };
        self.begin_session(ctx, audio, buffer, entrance, restart);
        true
    }

    fn refresh_hz(&self) -> f64 {
        self.game
            .borrow()
            .as_ref()
            .map(|g| g.refresh_hz())
            .unwrap_or(60.0)
    }

    /// Create/refresh the profiles for the probed devices, optionally copying
    /// another profile's offset for a new one.
    /// The devices probed, kept with the default offsets where they have
    /// no profile yet (`Settings::register_devices`).
    fn register_devices(&mut self) {
        let Some(devices) = self.devices.clone() else {
            return;
        };
        let mut settings = Settings::load();
        settings.register_devices(&devices);
        settings.save();
        self.settings = self.play_settings();
    }

    /// The settings the play runs with: the stored ones, or a replay's
    /// over them (`Replay::settings`).
    fn play_settings(&self) -> Settings {
        let mut s = play_settings(self.replay.as_deref());
        if let Some(o) = &self.options {
            o.borrow().over(&mut s);
        }
        // A scene's play: the gauge and the rules its line wants (never
        // stored).
        if let Some(pick) = self.scene.as_ref().and_then(|sc| in_play::pick(sc.line)) {
            s = pick.settings(&s);
        }
        s
    }

    /// The prompt's play options changed: the play's settings follow, and
    /// the skin is readied again when they change it (its key, or the
    /// direction its Lua is told); the prompt's summary and filter band
    /// follow (`sync_prompt`).
    fn options_changed(&mut self, ctx: &Context<Self>) -> bool {
        let Some(now) = self.options.as_ref().map(|o| o.borrow().overrides()) else {
            return false;
        };
        if now == self.applied || !matches!(self.stage, Stage::Idle) {
            return false;
        }
        let before = std::mem::replace(&mut self.applied, now.clone());
        self.settings = self.play_settings();
        self.hand_stale = true;
        let skin = before.noteskin != now.noteskin
            || before.pump_noteskin != now.pump_noteskin
            || before.reverse != now.reverse;
        if skin {
            if matches!(self.song, Status::Ready(_)) {
                self.restart_skin(ctx);
            } else {
                self.skin_stale = true;
            }
        }
        true
    }

    /// Seconds the notes are moved later for this play
    /// (`ddi_session::play::song_shift`): a replay's as it was played,
    /// else the song's offset; none for a calibration test.
    fn shift(&self, ctx: &Context<Self>) -> f64 {
        match &ctx.props().source {
            SongSource::Song { id, .. } => {
                ddi_session::play::song_shift(&self.settings, id, self.kept(), false)
            }
            SongSource::Calibration(_) => 0.0,
        }
    }

    /// Readies the chart's skin again with the play's settings (a load
    /// of its own: an earlier one's answer is not taken).
    fn restart_skin(&mut self, ctx: &Context<Self>) {
        let (Status::Ready(song), SongSource::Song { chart, .. }) =
            (&self.song, &ctx.props().source)
        else {
            return;
        };
        self.skin_load += 1;
        let load = self.skin_load;
        let shift = self.shift(ctx);
        let stage = stage_shocks(ctx.props());
        match noteskin_ready(&self.settings, &song.song, *chart, shift, stage) {
            Some(skin) => {
                self.skin_loading = true;
                ctx.link()
                    .send_future(async move { Msg::NoteskinLoaded(load, skin.await) });
            }
            // The built-in arrows: none to ready.
            None => {
                self.skin_loading = false;
                self.skin_none = true;
                if let Some(old) = self.noteskin.take() {
                    old.close();
                }
                self.apply_background();
            }
        }
    }

    /// The chart's best play under the rules it is played by, read for
    /// its ghost when the setting asks (not for a replay or a test).
    fn read_ghost(&mut self, ctx: &Context<Self>) {
        let (Status::Ready(song), SongSource::Song { chart, .. }) =
            (&self.song, &ctx.props().source)
        else {
            return;
        };
        if !self.settings.ghost || !self.purpose(ctx).has_ghost() {
            return;
        }
        let best =
            crate::history::plays()
                .history()
                .best_of_play(&song.song, *chart, &self.settings);
        if let Some(b) = best {
            let link = ctx.link().clone();
            crate::history::entry(&b.score_play, move |e| {
                link.send_message(Msg::GhostLoaded(e))
            });
        }
    }

    /// What the play is for: what it keeps, ghosts and tells.
    fn purpose(&self, ctx: &Context<Self>) -> ddi_session::play::Purpose {
        let props = ctx.props();
        ddi_session::play::Purpose {
            replay: self.replay.is_some(),
            calibration: matches!(props.source, SongSource::Calibration(_)),
            playtest: props.edit,
            scene: self.scene.is_some(),
            cpu: props.cpu.is_some(),
            stage: props.room_stage.is_some(),
        }
    }

    /// The kept play replayed, unless refused.
    fn kept(&self) -> Option<&ddi_ui::state::history::Replay> {
        self.replay.as_ref()?.replay.as_ref()
    }

    /// A replay ended: its results against the log judged at once and the
    /// play's kept ones (`Replay::check`); said on the results and in
    /// `__DDI_DEBUG.replay`.
    fn check_replay(&mut self, results: &Results) {
        let (Some(r), Status::Ready(song)) = (self.kept(), &self.song) else {
            return;
        };
        // The viewer quit the replay: nothing to compare.
        if r.quit_by_viewer(results) {
            crate::replay::publish(&r.id, "quit", None, None);
            return;
        }
        let check = r.check_on(&song.song, results);
        ddi_shell::play_log::replay_checked(&r.id, &check);
        crate::replay::publish(&r.id, "ended", None, Some(&check));
        self.replay_check = Some(check);
    }

    /// Hands decoded backgrounds to the game loop once it exists; it
    /// decides when to copy them to the GPU.
    fn apply_background(&mut self) {
        let mut game = self.game.borrow_mut();
        if let Some(game) = game.as_mut() {
            for (what, image) in self.backgrounds.drain(..) {
                game.add_background(what, image);
            }
            for (source, bitmap, size) in self.stage_contents.drain(..) {
                game.add_stage_content(source, bitmap, size);
            }
            if let Some(scripts) = self.scripts.take() {
                game.set_scripts(scripts.map(|s| *s));
            }
            for (name, blob, format, probe) in self.movies.drain(..) {
                game.add_movie(name, blob, format, probe);
            }
            if let Some(p) = self.noteskin.take() {
                game.set_noteskin(Some(p.play), p.images, p.key);
            } else if std::mem::take(&mut self.skin_none) {
                // The built-in arrows (a skin readied before goes).
                game.set_noteskin(None, Vec::new(), String::new());
            }
        }
    }

    fn session_config(&self, ctx: &Context<Self>) -> (SessionConfig, usize) {
        // Never autoplayed for a person in an online room's stage (review3
        // web-6): its run goes to the others as theirs. Practice's and a
        // watched stage's keep the testing parameter.
        let online = ctx
            .props()
            .room_stage
            .as_deref()
            .is_some_and(|o| ctx.props().watch.is_none() && (o.others > 0 || o.live.is_some()));
        let auto = ctx.props().auto && !online;
        let mut config =
            SessionConfig::from_settings(&self.settings, auto, self.devices.clone());
        // The music's volume as kept now: the prompt's control (or a play
        // before this restart) may have moved it since the settings were
        // read.
        let volume = Settings::cached().volume;
        config.session.volume = volume;
        config.session.voice_volume = volume * self.settings.announcer_volume;
        let chart = match &ctx.props().source {
            SongSource::Song { chart, .. } => *chart,
            SongSource::Calibration(mode) => {
                config.session.calibrate(*mode);
                config.render.for_calibration(mode.hide_notes());
                0
            }
        };
        config.session.seed = self.play_seed;
        config.session.song_id = Some(story_song(&ctx.props().source));
        if let Some(cpu) = &ctx.props().cpu {
            config.session.for_cpu(cpu.seed);
        }
        let watched = ctx.props().watch.is_some();
        config.session.opponents = ctx.props().room_stage.as_deref().map(|order| {
            let mut setup = order.setup.clone();
            // The policy the player has as the play starts (it may have
            // changed on the stage's prompt since the order was made); an
            // audience's has none.
            if !watched {
                setup.targeting = crate::room::stage_targeting(order);
                // Its last song marked on the Ready card (round AC).
                setup.of = crate::room::stage_of(order);
                // Its own chart under Adaptive (revision 23).
                setup.start = crate::room::stage_start(order);
            }
            setup
        });
        // An online room's stage played live: its room's client; watched
        // with the audience, its seat's.
        config.session.live = ctx
            .props()
            .room_stage
            .as_deref()
            .and_then(|order| crate::room::live_handle(order, watched));
        config.session.auto_bias = ctx.props().auto_bias;
        config.session.auto_pad = ctx.props().auto_pad;
        // The editor's playtest from its cursor.
        if ctx.props().edit
            && let SongSource::Song { id, .. } = &ctx.props().source
        {
            config.session.start = crate::editor::playtest(id).map(|(_, start)| start);
        }
        // A scene's play, staged (its play again after the restart).
        if let Some(Some(staged)) = self.scene.as_ref().and_then(|sc| {
            sc.staged
                .as_ref()
                .map(|p| p.as_ref().map(|p| (p, sc.restarted)))
        }) {
            let (p, restarted) = staged;
            config.session.staging = Some(match (&p.restarted, restarted) {
                (Some(again), true) => again.clone(),
                _ => p.staging.clone(),
            });
        }
        config.gamepads = self.gamepads.clone();
        config.touch_canvas = crate::web::screen::canvas();
        // A replay: its log on the lanes, its options and rules, the
        // offsets this device needs (`Replay::replaying`).
        if let Some(r) = self.kept() {
            config.session.set_replay(r);
        }
        (config, chart)
    }

    /// A scene's play staged, once the song is read, under the rules and
    /// options it is played with (`in_play::stage`); the frame's caption
    /// and how long the scene lasts, from it.
    fn stage_scene(&mut self, ctx: &Context<Self>) {
        let Some(sc) = self.scene.as_ref().filter(|sc| sc.staged.is_none()) else {
            return;
        };
        let (Status::Ready(song), SongSource::Song { id, .. }) = (&self.song, &ctx.props().source)
        else {
            return;
        };
        let line = sc.line;
        let lengths = sc.lengths.clone();
        let (config, chart) = self.session_config(ctx);
        let shift = ddi_session::play::song_shift(&self.settings, id, None, false);
        let play_song = song.song.shifted(shift);
        let spec = config
            .session
            .player_spec(&play_song, chart, &self.settings);
        // And how long it lasts, seconds.
        let (staged, seconds) = match &spec {
            Ok((rules, options)) => {
                in_play::staged(line, &play_song, chart, rules, *options, &lengths)
            }
            Err(_) => (None, 0.0),
        };
        if let Some(sc) = self.scene.as_mut() {
            sc.staged = Some(staged);
            sc.seconds = seconds;
        }
        self.tell_frames();
    }

    /// A scene's frames (the prompt's, the play's): what happens, and
    /// how long the scene lasts from the play's start.
    fn tell_frames(&self) {
        let Some(sc) = self.scene.as_ref() else {
            return;
        };
        let Some(Some(p)) = sc.staged.as_ref() else {
            return;
        };
        let caption = p.caption.text().to_string();
        if let Some(f) = self
            .game
            .borrow_mut()
            .as_mut()
            .and_then(|g| g.framed.as_mut())
        {
            f.caption(&caption);
            f.until(sc.seconds);
            f.mark(in_play::mark(sc.line));
        }
        if let Some(prompt) = &self.prompt
            && let Ok(mut h) = prompt.host.try_borrow_mut()
        {
            h.ui.broadcast(
                ddi_ui::Message::new(ddi_ui::screens::stage::CAPTION)
                    .with("Text", ddi_ui::Param::Str(caption)),
            );
            drop(h);
            crate::ui_host::wake(&prompt.host);
        }
    }

    /// The scene is over (its play, or its results): what it said goes to
    /// the studio, which shows again.
    fn leave_scene(&mut self, ctx: &Context<Self>) {
        let Some(mut sc) = self.scene.take() else {
            return;
        };
        sc.leave = None;
        if let Some(g) = self.game.borrow().as_ref() {
            sc.spoken.extend(g.spoken());
        }
        crate::history::set_playing(false);
        crate::studio_scene::heard(crate::studio_scene::Heard {
            line: sc.line,
            said: sc.said,
            spoken: sc.spoken,
        });
        if let Some(game) = self.game.borrow_mut().as_mut() {
            game.clear_session();
        }
        self.stage = Stage::Aborted;
        back_route(ctx.props()).return_to();
    }

    /// The dancing hand readied for the play to come: once the song is
    /// read, again when the play's settings change or after a reset (a
    /// retry, a restart: a new seed).
    fn preload_hand(&mut self, ctx: &Context<Self>) {
        if !matches!(
            self.stage,
            Stage::Idle | Stage::Decoding | Stage::Waiting { .. }
        ) {
            return;
        }
        let Status::Ready(song) = &self.song else {
            return;
        };
        let needed = self
            .game
            .borrow()
            .as_ref()
            .is_some_and(|g| self.hand_stale || g.dance.needs_preload());
        if !needed {
            return;
        }
        let (config, chart) = self.session_config(ctx);
        let shift = self.shift(ctx);
        if let Some(game) = self.game.borrow_mut().as_mut() {
            game.dance
                .preload(&song.song, shift, chart, &self.settings, &config.session);
            self.hand_stale = false;
        }
    }

    /// The generated background this song's plays get
    /// (`ddi_shell::generative::wanted`).
    fn generated_want(&self, ctx: &Context<Self>) -> Option<ddi_shell::generative::Want> {
        let Status::Ready(song) = &self.song else {
            return None;
        };
        let calibration = matches!(ctx.props().source, SongSource::Calibration(_));
        ddi_shell::generative::wanted(&self.settings, &song.song, calibration)
    }

    /// The music's analysis for the generated background, begun once
    /// where the look may show (no picture, or over it), from the prompt
    /// on ([`Msg::MusicAnalyzed`]).
    fn analyze_music(&mut self, ctx: &Context<Self>, buffer: &AudioBuffer) {
        let has_picture = matches!(&self.song, Status::Ready(s) if s.has_background);
        if self.analyzing
            || !ddi_shell::generative::needs_music(self.generated_want(ctx), has_picture)
        {
            return;
        }
        self.analyzing = true;
        let alive = self.alive.clone();
        let buffer = buffer.clone();
        let link = ctx.link().clone();
        wasm_bindgen_futures::spawn_local(async move {
            if let Some(series) = crate::generated::analyze(buffer, || !alive.get()).await {
                link.send_message(Msg::MusicAnalyzed(Rc::new(series)));
            }
        });
    }

    fn begin_session(
        &mut self,
        ctx: &Context<Self>,
        audio: WebAudio,
        buffer: AudioBuffer,
        entrance: ddi_actor::background::Reveal,
        restart: bool,
    ) {
        self.apply_background();
        // The prompt's next showing (a retry, an interruption) waits for
        // Start.
        self.prompt_state.borrow_mut().countdown = None;
        self.stage_scene(ctx);
        self.tell_frames();
        let Status::Ready(song) = &self.song else {
            return;
        };
        let (mut config, chart) = self.session_config(ctx);
        config.session.restart = restart;
        let shift = self.shift(ctx);
        // The best play's ghost beside it, lined up by the song offsets.
        let purpose = self.purpose(ctx);
        if purpose.corrects_presses(ctx.props().auto) {
            let plays = crate::history::plays();
            plays.read_presses(&self.settings);
            let visual_offset = config.session.options.clock.visual_offset;
            config.session.presses = plays.press_corrections(&self.settings, visual_offset);
        }
        if self.settings.ghost && purpose.has_ghost() {
            config.session.ghost = self.ghost.clone().map(|g| {
                g.for_play(shift)
                    .showing_percent(self.settings.ddi_percent())
            });
        }
        // What the history and the player model say of the chart before
        // this play, for the announcer's first clear and new record and
        // the evaluation's expectation (a play that is kept; round S5c).
        if let SongSource::Song { id, chart } = &ctx.props().source
            && purpose.has_outlook()
        {
            let plays = crate::history::plays();
            config.session.outlook = Some(ddi_session::announcer::Outlook::before(
                &plays.history(),
                plays.loaded(),
                &song.song,
                *chart,
                &self.settings,
                ddi_ui::state::favorites::is_favorite(id),
            ));
            // What the announcer's remarks are read against (round E5b).
            config.session.remarks = ddi_session::announcer::evaluation::Remarks::before(
                &plays.history(),
                plays.loaded(),
                &song.song,
                *chart,
                &self.settings,
            );
        }
        // The results' line waits for their grade where they reveal it
        // (round AN): a song's play finished, a room's stage's too (round
        // SR), never a watched stage's (no grade of the player's own).
        config.session.results_line_waits = purpose.reveals_grade()
            && ctx.props().watch.is_none()
            && !ctx.props().room_stage.as_ref().is_some_and(|o| o.watching)
            && matches!(ctx.props().source, SongSource::Song { .. });
        // "Song ending" where the play follows it (round SE); else as
        // ever.
        if !purpose.follows_song_ending() {
            config.session.song_ending = None;
        }
        if let Some(r) = self.kept() {
            crate::replay::publish(&r.id, "playing", None, None);
        }
        if let Some(cpu) = &ctx.props().cpu {
            let Some(profile) = &song.cpu else {
                self.stage = Stage::Error("CPU profile missing".into());
                return;
            };
            let mut script = match cpu.script(profile) {
                Ok(s) => s,
                Err(e) => {
                    self.stage = Stage::Error(e.into());
                    return;
                }
            };
            for press in &mut script {
                press.press += shift;
                press.release += shift;
            }
            // Its seed, transforms and rate as `session_config` set them;
            // no ghost (`Purpose::has_ghost`).
            config.session.cpu = Some(script);
        }
        self.played_offset = shift;
        let play_song = song.song.shifted(shift);

        // On the song's timing as played, so the song offset moves them too.
        let schedule = match &ctx.props().source {
            SongSource::Song { .. } => {
                // Folders with a `default.lua`: scripted backgrounds.
                let scripts = song.entry.as_ref().map_or(Vec::new(), |e| {
                    backgrounds::script_folders_of(&e.bg_scripts)
                });
                if let Some(game) = self.game.borrow_mut().as_mut() {
                    game.retime_scripts(&backgrounds::foregrounds(&play_song, &scripts));
                }
                song.entry.as_ref().map_or_else(Default::default, |e| {
                    backgrounds::layers_of(
                        &play_song,
                        e,
                        &song.bg_images,
                        &song.bg_videos,
                        &song.random,
                    )
                })
            }
            SongSource::Calibration(_) => Default::default(),
        };
        // The announcer's sounds decode behind the prompt and nothing
        // waits for them: those in by now (the rest come on behind it).
        if let Some(voice) = &self.voice {
            self.story.announcer_ready(story_now(), voice.borrow().decoded());
        }
        // Everything the play waits for is in.
        self.story.loaded(story_now());
        match PlaySession::start(&play_song, chart, &self.settings, config, audio, buffer) {
            Ok(mut session) => {
                if let Some(v) = &self.voice {
                    session.set_voice(v.clone());
                }
                if let Some(game) = self.game.borrow_mut().as_mut() {
                    game.dance.start_preloaded();
                }
                self.layout = Some(session.layout.clone());
                // The ruleset is chosen per chart when the session starts.
                self.names = Some(session.rules.names.clone());
                self.rules = Some(session.rules.fresh());
                self.song_length = session.length;
                // The lyrics drawn over the play by the 2D pass
                // (`GameLoop`), a work's back and mask layers with the
                // backgrounds.
                let (stage_track, lyrics) = ddi_session::stage::play_layers(
                    &play_song,
                    chart,
                    &session.layout,
                    &self.settings,
                );
                // When the play began, the song's second then and whether
                // the page was hidden (`__DDI_DEBUG.play_began`, for tests:
                // a stage the room started while the page was hidden
                // begins unseen).
                if let Some(d) = crate::web::debug_object() {
                    let ms = crate::web::clock::PerformanceClock::now_ms();
                    let song = session
                        .player
                        .clock()
                        .heard_now(ddi_platform::HostTime(ms / 1000.0));
                    let began = js_sys::Object::new();
                    let _ = js_sys::Reflect::set(&began, &"ms".into(), &ms.into());
                    let _ = js_sys::Reflect::set(&began, &"song".into(), &song.into());
                    let _ = js_sys::Reflect::set(&began, &"hidden".into(), &page_hidden().into());
                    let _ = js_sys::Reflect::set(&d, &"play_began".into(), &began);
                }
                self.start_refresh = self.refresh_hz();
                self.begun += 1;
                self.save = Save::NotAsked;
                self.replay_check = None;
                crate::history::set_playing(true);
                if let Some(game) = self.game.borrow_mut().as_mut() {
                    game.set_generated(self.generated_want(ctx));
                    if let Some(m) = &self.music {
                        game.set_generated_series(m.clone());
                    }
                    game.set_video(
                        self.settings.video,
                        self.settings.background_frame,
                        ctx.props().slow,
                    );
                    game.set_lyrics(lyrics);
                    game.set_stage_track(stage_track);
                    game.set_schedule(schedule);
                    game.set_session(session);
                    game.enter_background(
                        entrance,
                        self.settings
                            .reduced_motion
                            .reduced(crate::web::display::system_reduced()),
                    );
                }
                self.stage = Stage::Playing;
                self.guard_stage(ctx);
            }
            Err(e) => self.stage = Stage::Error(LoadFailure::Other(e)),
        }
    }
}

impl GameCanvas {
    /// A room's stage's play guards the browser's Back: an entry of its
    /// own pushed over the play's (the same address, so no page changes),
    /// whose pop is the Back ([`Msg::BackDuringStage`]: a forfeit, watched
    /// on; the room's question on the results). One entry, pushed once,
    /// never moved by a `go` of ours: a later Back leaves the play's
    /// address as any Back does, Forward from there comes back to the
    /// guard's entry (nothing more to do); once the stage was left (or
    /// the play is over), a Back to the play's entry goes on back at once.
    /// The guard's trail is one longer, so the results' own way back
    /// counts it.
    fn guard_stage(&mut self, ctx: &Context<Self>) {
        // (Watched with the audience, the browser's Back simply leaves
        // for its page: a seat loses nothing.)
        if ctx.props().room_stage.is_none() || ctx.props().watch.is_some() || self.stage_guard.is_some() {
            return;
        }
        let Some(window) = web_sys::window() else {
            return;
        };
        if !crate::router::push_guard(STAGE_GUARD) {
            return;
        }
        let route = window.location().hash().unwrap_or_default();
        let link = ctx.link().clone();
        self.stage_guard = Some(EventListener::new(&window, "popstate", move |_| {
            // A pop to the play's own entry (its address unchanged, the
            // guard's key gone): the Back.
            let here = web_sys::window()
                .and_then(|w| w.location().hash().ok())
                .unwrap_or_default();
            let guarded = js_sys::Reflect::get(&crate::router::history_state(), &STAGE_GUARD.into())
                .ok()
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if here == route && !guarded {
                link.send_message(Msg::BackDuringStage);
            }
        }));
    }
}

/// The start prompt on the canvas (`ddi_ui::screens::prompt`).
impl GameCanvas {
    /// The prompt as the page is now: shown while the play has not started
    /// (or was interrupted), with the step, lines and picture of the
    /// moment; gone, the play's frames, once it plays.
    fn sync_prompt(&mut self, ctx: &Context<Self>) {
        // A calibration's outcome, or a song's should its results not
        // start, show on the prompt's screen as a card.
        let card = match (&self.stage, &ctx.props().source) {
            (Stage::Finished { .. }, SongSource::Calibration(_)) => true,
            (Stage::Finished { .. }, SongSource::Song { .. }) => self.results_failed,
            _ => false,
        };
        let waiting = (card
            || matches!(
                self.stage,
                Stage::Idle
                    | Stage::Decoding
                    | Stage::Waiting { .. }
                    | Stage::Interrupted
                    | Stage::Error(_)
            ))
            && self.results.is_none()
            && matches!(self.gfx, Status::Ready(_));
        if !waiting {
            if self.prompt.is_some() {
                self.close_prompt();
                if matches!(self.stage, Stage::Playing) {
                    if let Some(game) = self.game.borrow_mut().as_mut() {
                        game.scene_mode();
                    }
                    self.raf = Some(schedule_play(self.game.clone()));
                }
            }
            return;
        }
        let step = self.prompt_step(ctx);
        let mut notes = Vec::new();
        if self.needs_gesture {
            notes.push(ddi_l10n::msg::prompt::needs_gesture().into());
        }
        if matches!(self.stage, Stage::Idle)
            && let Some(line) = &self.video_line
        {
            notes.push(line.clone());
        }
        if matches!(self.stage, Stage::Idle)
            && let Some(line) = &self.download_line
        {
            notes.push(line.clone());
        }
        // The play's generated background, made behind the prompt: its
        // first frame is the prompt's picture for a song without one.
        if let Some(game) = self.game.borrow_mut().as_mut() {
            game.set_generated(self.generated_want(ctx));
            if let Some(m) = &self.music {
                game.set_generated_series(m.clone());
            }
        }
        let picture = self.prompt_picture(ctx);
        // Watched with a room's audience: the song's picture is the
        // audience's page's backdrop once the stage is over
        // (`audience-page-v1`; a generated still is drawn for the play
        // alone, so the page keeps its last picture or the rain then).
        if let (Some(link), Some(p)) = (&ctx.props().watch, picture.as_ref())
            && let Some(name) = keep_for_audience(&p.source)
        {
            crate::online::audience(link)
                .borrow_mut()
                .set_backdrop(Some((name, p.aspect)));
        }
        let info = self.prompt_info(ctx);
        let layout = match (&self.song, &ctx.props().source) {
            (Status::Ready(song), SongSource::Song { chart, .. }) if self.replay.is_none() => song
                .song
                .charts
                .get(*chart)
                .and_then(|c| song.song.layout_of(c)),
            // Before the song is read: the layout song select showed the
            // chart with, so the prompt's first frame has the diagram's
            // space (the song's own takes over).
            (_, SongSource::Song { id, chart }) if self.replay.is_none() => {
                crate::songs::shown_chart_layout(id, *chart)
            }
            _ => None,
        };
        let waiting = self.waiting_for().into_iter().map(String::from).collect();
        let (changed, waited) = {
            let mut st = self.prompt_state.borrow_mut();
            // Not drawn, but read by tests (`__DDI_DEBUG.prompt`): a frame
            // publishes it.
            let waited = st.waiting != waiting;
            st.set_waiting(waiting);
            let before = st.version;
            st.set_info(info);
            st.set_bindings(layout.as_ref(), &self.settings);
            st.set_step(step);
            st.set_notes(notes);
            st.set_touch(self.touch);
            st.set_picture(picture);
            (st.version != before || waited, waited)
        };
        if self.prompt.is_none() {
            self.open_prompt(ctx.props().room_stage.clone(), ctx.props().watch.is_some());
        } else if changed && let Some(p) = &self.prompt {
            if waited {
                // A still prompt (reduced motion) draws no frame for what
                // it does not show: one is asked for, so that what the
                // play waits for is published as it changes.
                crate::ui_host::broadcast_soon(Rc::downgrade(&p.host), "Prompt.Waiting");
            }
            crate::ui_host::wake(&p.host);
        }
    }

    /// What the prompt is at, from the page's state.
    fn prompt_step(&self, ctx: &Context<Self>) -> PromptStep {
        if let Some((_, name, refused)) = &self.access {
            return PromptStep::Access {
                folder: name.clone(),
                refused: refused.clone(),
            };
        }
        use ddi_l10n::msg::prompt;
        if let Some(why) = &self.refused {
            return PromptStep::Error(prompt::replay_refused(why.text()).into());
        }
        match (&self.song, &self.stage) {
            (Status::Failed(e), _) => PromptStep::Error(e.sentence().into()),
            // A chart the address names that this game does not play (a
            // style it leaves out, a chart past the song's): said at once.
            (Status::Ready(song), _)
                if !matches!(self.stage, Stage::Finished { .. })
                    && let SongSource::Song { chart, .. } = &ctx.props().source
                    && song
                        .song
                        .charts
                        .get(*chart)
                        .and_then(|c| song.song.layout_of(c))
                        .is_none() =>
            {
                PromptStep::Error(
                    match song.song.charts.get(*chart) {
                        Some(c) => prompt::chart_style(&c.layout),
                        None => prompt::no_chart(*chart),
                    }
                    .into(),
                )
            }
            // Start pressed: the loading screen until the play begins.
            (_, Stage::Idle) if self.held_start.is_some() || self.start_on_predecode => {
                PromptStep::Loading
            }
            (_, Stage::Decoding | Stage::Waiting { .. }) => PromptStep::Loading,
            (_, Stage::Interrupted) => PromptStep::Interrupted,
            // Its result, as it was put there (`Self::show_check`).
            (_, Stage::Finished { .. }) if self.check.is_some() => {
                self.prompt_state.borrow().step.clone()
            }
            (_, Stage::Error(e)) => PromptStep::Error(e.sentence().into()),
            (
                _,
                Stage::Finished {
                    results,
                    device_changed,
                    ..
                },
            ) => results_card(
                results,
                self.names.as_ref(),
                self.layout.as_ref(),
                *device_changed,
            ),
            // Start, whatever still loads.
            _ => PromptStep::Ready,
        }
    }

    /// The prompt's quiet suggestion to calibrate (`PromptInfo::timing`,
    /// plan `quiet-calibration`): none where the play's purpose
    /// has none (`Purpose::shows_timing_hint`: a test, a replay, a scene,
    /// a stage, an autoplay); else what the kept plays on the devices say
    /// (`timing_verdict`) and whether both are calibrated, in a line.
    fn timing_hint(&self, ctx: &Context<Self>) -> Option<String> {
        if !self.purpose(ctx).shows_timing_hint(ctx.props().auto) {
            return None;
        }
        // The devices probed (after Start's context on a direct route).
        let ids = self
            .devices
            .as_ref()
            .map(|d| (d.audio.id.clone(), d.display.id.clone()));
        let plays = crate::history::plays();
        let history = plays.history();
        Some(ddi_ui::screens::prompt::timing_hint_for(
            &self.settings,
            ids,
            Some(&history),
        ))
    }

    /// The song the prompt names (once it is read), its chart and the
    /// mods it will play with.
    fn prompt_info(&self, ctx: &Context<Self>) -> PromptInfo {
        let props = ctx.props();
        if let Some(check) = &self.check {
            return check_card::info(check, Badge::new(false, props.auto));
        }
        let mut info = match (&self.song, &props.source) {
            (Status::Ready(song), SongSource::Song { chart, .. }) => PromptInfo {
                timing: self.timing_hint(ctx),
                ..PromptInfo::for_chart(
                    song.title.clone(),
                    song.subtitle.clone(),
                    PromptChart::of(&song.song, *chart),
                    &self.settings,
                    Badge::new(self.replay.is_some(), props.auto),
                )
            },
            (Status::Ready(song), SongSource::Calibration(_)) => PromptInfo::for_test(
                song.title.clone(),
                song.subtitle.clone(),
                Badge::new(false, props.auto),
            ),
            // Before the song is read, what song select showed of it (the
            // card laid out as it will be; `SongLoaded` takes over).
            (_, SongSource::Song { id, chart })
                if self.replay.is_none()
                    && let Some((entry, layout)) = crate::songs::shown_chart(id, *chart) =>
            {
                let chart = entry
                    .charts
                    .iter()
                    .find(|c| c.index == *chart)
                    .and_then(|c| {
                        Some(PromptChart {
                            layout: layout.id.clone(),
                            difficulty: ddi_chart::Difficulty::from_name(&c.difficulty)?,
                            meter: c.meter,
                            rating: ddi_ui::state::ratings::shown(
                                c.digest,
                                &c.layout,
                                c.derivation.is_none(),
                            )
                            .map(|r| r.fine()),
                            style: layout.name.clone(),
                        })
                    });
                PromptInfo {
                    timing: self.timing_hint(ctx),
                    ..PromptInfo::for_chart(
                        entry.title,
                        entry.artist,
                        chart,
                        &self.settings,
                        Badge::new(false, props.auto),
                    )
                }
            }
            // Its name comes once it is read (`SongLoaded`).
            _ => PromptInfo {
                title: match &props.source {
                    SongSource::Calibration(mode) => mode.title(),
                    SongSource::Song { .. } => String::new(),
                },
                ..PromptInfo::default()
            },
        };
        if let Some(cpu) = &props.cpu {
            info.set_cpu_at(cpu.level, cpu.absolute, cpu.seed, cpu.skills);
        }
        if let Some(order) = props.room_stage.as_ref().filter(|o| o.watching) {
            // Watched (a member's Watch, or with the room's audience).
            info.set_watched_stage(order.line());
        } else if let Some(order) = &props.room_stage {
            info.set_stage(order.line());
            if let (Status::Ready(song), SongSource::Song { chart, .. }) =
                (&self.song, &props.source)
                && order.battle.attacks()
                && order.others == 0
                && ddi_session::battle::stage_speed_raised(&song.song, *chart, &self.settings)
            {
                info.set_speed_raised();
            }
        }
        info
    }

    /// The song's picture as the play opens on it: its opening still,
    /// else its background, in the background frame, dimmed, with the
    /// field's filter where the chart's lanes will be.
    fn prompt_picture(&self, ctx: &Context<Self>) -> Option<PromptPicture> {
        // The canvas's size in CSS pixels (the field's geometry is its).
        let (cw, ch) = crate::web::screen::canvas()
            .map(|c| (c.client_width() as f32, c.client_height() as f32))
            .filter(|(w, h)| *w > 0.0 && *h > 0.0)
            .unwrap_or((1280.0, 720.0));
        let filter = match (&self.song, &ctx.props().source) {
            (Status::Ready(song), SongSource::Song { chart, .. }) => {
                ddi_shell::prompt_filter(&song.song, *chart, &self.settings, [cw, ch])
            }
            _ => None,
        };
        let frame = self
            .game
            .try_borrow_mut()
            .ok()
            .and_then(|mut g| g.as_mut().map(|g| g.prompt_frame()))
            .flatten();
        let picture = self.still.clone().or_else(|| self.song_picture.clone());
        // A song without one: its generated background's first frame held
        // still, self-lit as the play draws it (`crate::generated`).
        let still = match (&picture, &self.song) {
            (None, Status::Ready(song)) if !song.has_background => {
                let reduced = self
                    .settings
                    .reduced_motion
                    .reduced(crate::web::display::system_reduced());
                self.game.try_borrow().ok().and_then(|g| {
                    g.as_ref()?.generated_still(
                        (backgrounds::PLAY_START, song.first_beat),
                        self.settings.bg_brightness,
                        reduced,
                        frame.unwrap_or(cw / ch),
                    )
                })
            }
            _ => None,
        };
        let source = prompt_source("generated").filter(|_| still.is_some());
        let aspect = still.as_ref().map(|s| s.aspect);
        crate::generated::set_still(source.clone(), still);
        ddi_shell::generative::prompt_picture(
            picture,
            source.zip(aspect),
            self.settings.bg_brightness,
            frame,
            filter,
        )
    }

    /// Puts the prompt on the canvas: the play's frames give way to the
    /// screen's (the play's loop keeps measuring the display and readying
    /// the backgrounds, drawing nothing).
    fn open_prompt(
        &mut self,
        ctx_stage: Option<Rc<ddi_ui::state::room::StageOrder>>,
        watched: bool,
    ) {
        use ddi_ui::screens::prompt::PromptScreen;
        let Some(container) = self.slot.cast::<HtmlElement>() else {
            return;
        };
        let shell = self.shell.clone();
        let act: PromptFn = Rc::new(move |choice, cx| shell.choose(choice, cx));
        let theme = crate::ui_host::theme_host();
        let env = theme.env().clone();
        let mut ui = crate::ui_host::theme_ui();
        if let Some(frame) = self.scene_frame(&env, false) {
            ui.push_chrome(frame);
        }
        let mut prompt = PromptScreen::new(env, self.prompt_state.clone(), act);
        // Its play options' rows open their choosers (round CH5).
        if let Some(o) = &self.options {
            prompt = prompt.with_choosers(ddi_ui::screens::prompt_options::chooser_source(o.clone()));
        }
        // A room's stage (M7b): its prompt is the readiness check.
        let in_room = ctx_stage.is_some() && !watched;
        if let Some(order) = ctx_stage.as_deref().filter(|_| !watched) {
            let (room, shell) = crate::room::prompt_room();
            prompt = prompt.with_room(room, order.stage, shell);
        }
        ui.push(prompt);
        // What tests read: `__DDI_DEBUG.prompt` and `prompt_backdrop`.
        let state = self.prompt_state.clone();
        let extra = Box::new(move |obj: &js_sys::Object| prompt_debug(obj, &state.borrow()));
        // The play's frames stop; the screen draws, the loop idles.
        self.raf = None;
        match crate::ui_host::embed(&container, ui, theme, extra) {
            Ok(e) => {
                *self.results_host.borrow_mut() = Some(Rc::downgrade(&e.host));
                let pads = self.gamepads.as_ref().map(Gamepads::connected);
                crate::ui_host::hand_over(&e.host, pads.unwrap_or_default());
                let frames = schedule(self.game.clone(), GameLoop::idle);
                if in_room {
                    *frames.unseen.borrow_mut() = Some(prompt_unseen(&e.host));
                }
                self.prompt = Some(e);
                self.raf = Some(frames);
            }
            Err(e) => ddi_log::error!(
                target: "ddi::play",
                error = %ddi_session::said::js_error(&e),
                "the start prompt was not made"
            ),
        }
    }

    /// A scene's frame (`ddi_ui::screens::stage`) for a screen of the
    /// page's: its way back leaves the scene; `at_once`, no entrance (the
    /// play's frame was there before it).
    fn scene_frame(
        &self,
        env: &ddi_ui::screens::Env,
        at_once: bool,
    ) -> Option<ddi_ui::screens::stage::StageFrame> {
        use ddi_ui::screens::stage::StageFrame;
        let sc = self.scene.as_ref()?;
        let link = self.shell.link.clone();
        let back: ddi_ui::screens::stage::BackFn = Rc::new(move |_| {
            link.send_message(Msg::BackRequested);
        });
        let caption = match sc.staged.as_ref() {
            Some(Some(p)) => p.caption.text().to_string(),
            _ => String::new(),
        };
        let frame = StageFrame::new(env.clone(), &sc.name, &sc.voice_label, &caption, back);
        Some(if at_once { frame.at_once() } else { frame })
    }

    /// Takes the prompt down (and what it said in `__DDI_DEBUG`).
    fn close_prompt(&mut self) {
        if self.prompt.take().is_none() {
            return;
        }
        self.results_host.borrow_mut().take();
        self.raf = None;
        crate::room::set_unseen_prompt(None);
        crate::generated::set_still(None, None);
        crate::web::forget_debug(&["ui", "prompt", "prompt_backdrop"]);
    }
}

/// The prompt as tests read it: `__DDI_DEBUG.prompt` (`step`, `notes`,
/// `picture`), and `prompt_backdrop` (`still`, `background`, `generated`
/// or `none`).
fn prompt_debug(obj: &js_sys::Object, st: &PromptState) {
    let set = |o: &js_sys::Object, k: &str, v: JsValue| {
        let _ = js_sys::Reflect::set(o, &k.into(), &v);
    };
    let p = js_sys::Object::new();
    let step = match &st.step {
        PromptStep::Loading => "loading…",
        PromptStep::Ready => "ready",
        PromptStep::Access { .. } => "access",
        PromptStep::Interrupted => "interrupted",
        PromptStep::Error(_) => "error",
        PromptStep::Card { .. } => "card",
    };
    set(&p, "step", step.into());
    set(&p, "reveal", st.reveal.into());
    set(&p, "clarity", st.clarity.into());
    let waiting = js_sys::Array::new();
    for w in &st.waiting {
        waiting.push(&w.as_str().into());
    }
    set(&p, "waiting", waiting.into());
    // The quiet suggestion to calibrate: `null` (no row), "" (the row,
    // empty) or its line.
    set(
        &p,
        "timing",
        st.info
            .timing
            .as_deref()
            .map_or(JsValue::NULL, |t| t.into()),
    );
    if let PromptStep::Error(e) = &st.step {
        set(&p, "error", e.as_str().into());
    }
    // A card's heading, lines and actions' ids.
    if let PromptStep::Card {
        heading,
        lines,
        actions,
    } = &st.step
    {
        set(&p, "heading", heading.as_str().into());
        let l = js_sys::Array::new();
        for (t, _) in lines {
            l.push(&t.as_str().into());
        }
        set(&p, "lines", l.into());
        let a = js_sys::Array::new();
        for (id, _) in actions {
            a.push(&id.as_str().into());
        }
        set(&p, "actions", a.into());
    }
    let notes = js_sys::Array::new();
    for n in &st.notes {
        notes.push(&n.as_str().into());
    }
    set(&p, "notes", notes.into());
    set(
        &p,
        "picture",
        st.picture
            .as_ref()
            .map_or(JsValue::NULL, |p| p.source.as_str().into()),
    );
    if let Some(pic) = &st.picture {
        set(&p, "frame", pic.frame.map_or(JsValue::NULL, |f| f.into()));
    }
    set(obj, "prompt", p.into());
    let backdrop = match &st.picture {
        None => "none",
        Some(p) if p.source.ends_with(":still") => "still",
        Some(p) if p.source.ends_with(":generated") => "generated",
        Some(_) => "background",
    };
    set(obj, "prompt_backdrop", backdrop.into());
}

impl GameCanvas {
    /// The play ended, to its end or quit: kept (a song's, not a
    /// replay's; a failed one already when it failed), its results shown
    /// once it is.
    fn ended(
        &mut self,
        ctx: &Context<Self>,
        results: Box<Results>,
        facts: crate::play::PlayFacts,
        calibration: Option<Outcome>,
        device_changed: bool,
    ) -> bool {
        crate::history::set_playing(false);
        // A stage watched with the audience: back to its page, which shows
        // the stage's result (no results of its own: nothing was played
        // here); its context kept for the next stage.
        if ctx.props().watch.is_some() {
            let session = self.game.borrow_mut().as_mut().and_then(|g| g.take_session());
            if let Some(session) = session {
                let (audio, _) = session.into_restart();
                crate::online::keep_stage_audio(audio);
            }
            if let Some(game) = self.game.borrow_mut().as_mut() {
                game.clear_session();
            }
            crate::online::stage_over();
            self.stage = Stage::Aborted;
            back_route(ctx.props()).return_to();
            return true;
        }
        // A song's play is kept (a failed one already was, when it
        // failed); a calibration's is not, nor a replay.
        if let SongSource::Song { id, chart } = &ctx.props().source
            && self.save == Save::NotAsked
            && self.replay.is_none()
        {
            self.record_play(ctx, id, *chart, &results, facts);
        }
        self.check_replay(&results);
        self.show_check(device_changed);
        // A calibration run: its correction applied where it means
        // something, a line for the menu, then the guided flow's next
        // test or the menu (no card: `quiet-calibration.md`).
        if self.check.is_none()
            && let (SongSource::Calibration(mode), Some(o)) = (&ctx.props().source, &calibration)
        {
            let mut settings = Settings::load();
            let settled = ddi_session::calibration::settle(
                o,
                *mode,
                &mut settings,
                self.devices.as_ref(),
                device_changed,
            );
            if settled.changed {
                settings.save();
                self.settings = settings;
            }
            ddi_ui::screens::calibration::note_last_run(settled.line);
            self.stage = Stage::Idle;
            match mode.next() {
                Some(m) => Route::CalibrateRun {
                    mode: m.id().into(),
                    auto: false,
                    bias_ms: 0,
                }
                .navigate(),
                None => Route::Calibrate.return_to(),
            }
            return true;
        }
        let (video_stopped, video_trouble) = self
            .game
            .try_borrow()
            .ok()
            .and_then(|g| {
                let g = g.as_ref()?;
                Some((g.video_stopped(), g.video_trouble()))
            })
            .unwrap_or_default();
        self.stage = Stage::Finished {
            results,
            device_changed,
            video_stopped,
            video_trouble,
        };
        if matches!(ctx.props().source, SongSource::Song { .. }) {
            if self.save == Save::Pending {
                // A moment for the play to be kept, so the results
                // can say when it could not.
                let link = ctx.link().clone();
                self._save_wait = Some(gloo::timers::callback::Timeout::new(
                    SAVE_WAIT_MS,
                    move || link.send_message(Msg::SaveWaited),
                ));
            } else {
                self.show_results(ctx);
            }
        }
        true
    }

    /// The sound check's run is over: what it measured settled and kept,
    /// and its card.
    fn show_check(&mut self, device_changed: bool) {
        let measured = self.game.borrow().as_ref().and_then(|g| g.rough());
        let (Some(check), Some(measured)) = (self.check.as_mut(), measured) else {
            return;
        };
        // The run's own context, open still.
        let (counted, ended) = (self.game.borrow().as_ref())
            .map(|g| (g.counted_on(), g.output()))
            .unwrap_or_default();
        let ran = ddi_ui::state::sound_check::Ran {
            began: self.devices.as_ref().map(|d| &d.audio),
            counted: counted.as_ref(),
            ended: ended.as_ref(),
        };
        self.settings = calibration::settle_check(
            check,
            &measured,
            ran,
            device_changed,
            &mut self.prompt_state.borrow_mut(),
        );
    }

    /// This page's sound check left for where the player was going, from
    /// its card or its run: skipped, unless a run said something already.
    /// (One that could not start was not the player's to skip.) Whether
    /// there is one.
    fn leave_check(&self) -> bool {
        let Some(check) = &self.check else {
            return false;
        };
        if !matches!(self.stage, Stage::Error(_)) {
            let mut settings = Settings::load();
            check.skip(&mut settings);
            settings.save();
        }
        crate::sound_check::leave(check, None);
        true
    }

    /// Keeps the play just ended in the history (`crate::history`): what
    /// it was of, every parameter it ran with, its log and its timing.
    fn record_play(
        &mut self,
        ctx: &Context<Self>,
        id: &str,
        chart: usize,
        results: &Results,
        facts: crate::play::PlayFacts,
    ) {
        if let Some(cpu) = &ctx.props().cpu {
            // Read-only parity diagnostics, never persisted as a personal play.
            if let Some(window) = web_sys::window()
                && let Ok(text) = serde_json::to_string(&serde_json::json!({
                    "strength": ddi_engine::cpu::LABELS[cpu.level],
                    "level": cpu.absolute.map(|l| l + 1),
                    "model": if cpu.path.is_some() { "prepared" } else { "analytical-runtime-v1" },
                    "seed": cpu.seed.to_string(), "skills": cpu.skills.values(), "skills_version": 2, "log": facts.log,
                    "results": results,
                }))
                && let Ok(value) = js_sys::JSON::parse(&text)
            {
                let _ = js_sys::Reflect::set(&window, &"__DDI_CPU_PLAY".into(), &value);
            }
            return;
        }
        use ddi_ui::state::history::Autoplay;
        // The editor's playtests are tests, not plays; nor are the
        // announcer studio's scenes, nor a practice room's stages
        // (`Purpose::keeps`).
        if !self.purpose(ctx).keeps() {
            return;
        }
        let Status::Ready(song) = &self.song else {
            return;
        };
        let props = ctx.props();
        let played = ddi_session::record::Played {
            song_id: id,
            song: &song.song,
            chart,
            settings: &self.settings,
            // As stored, so fields this version does not know are kept.
            // With the prompt's play options over them, as played.
            stored_settings: ddi_platform::storage::get(
                ddi_platform::storage::Area::Local,
                ddi_ui::state::settings::KEY,
            )
            .and_then(|s| serde_json::from_str(&s).ok())
            .map(|mut v| {
                self.applied.apply_json(&mut v);
                v
            }),
            devices: self.devices.as_ref(),
            refresh_hz: self.start_refresh,
            graphics: crate::web::screen::current()
                .map(|g| g.backend_name().to_string())
                .unwrap_or_default(),
            song_offset: self.played_offset,
            autoplay: props.auto.then_some(Autoplay {
                pad: props.auto_pad,
                bias: props.auto_bias,
            }),
            time: js_sys::Date::now(),
            app_version: env!("CARGO_PKG_VERSION"),
        };
        let Some(record) = ddi_session::record::play_record(&played, results, &facts) else {
            return;
        };
        self.save = Save::Pending;
        self.play_id = None;
        let link = ctx.link().clone();
        let play = self.begun;
        crate::history::record(&record, &facts.log, results, move |r| {
            link.send_message(Msg::PlaySaved(play, r))
        });
    }

    /// The results that waited for the play to be kept, if they did.
    fn show_waiting_results(&mut self, ctx: &Context<Self>) -> bool {
        if self._save_wait.take().is_none() || self.results.is_some() {
            return false;
        }
        if !matches!(self.stage, Stage::Finished { .. }) {
            return false;
        }
        self.show_results(ctx);
        // The page drops what the play showed over the canvas.
        true
    }

    /// The theme's results for the song just played, on the canvas
    /// (`ddi_ui::screens::results`): the play's frames stop, the screen
    /// takes the canvas, the keys and the pads until Retry or Song list.
    fn show_results(&mut self, ctx: &Context<Self>) {
        use ddi_ui::screens::data::SongEntry;
        use ddi_ui::screens::results::{ActionFn, ResultsActions, ResultsScreen};
        use ddi_ui::screens::results_facts::{
            self, CpuShown, Finished, ReplayShown, StageShown,
        };

        let Stage::Finished {
            results,
            device_changed,
            video_stopped,
            video_trouble,
            ..
        } = &self.stage
        else {
            return;
        };
        let SongSource::Song { id, chart } = ctx.props().source.clone() else {
            return;
        };
        let (Some(rules), Some(layout), Status::Ready(song)) =
            (&self.rules, &self.layout, &self.song)
        else {
            return;
        };
        let Some(container) = self.slot.cast::<HtmlElement>() else {
            return;
        };
        let settings = Settings::load();
        let played = song.song.charts.get(chart);
        let style = ddi_ui::screens::data::style_name(&layout.id, &layout.name);
        // A stage whose charts step: the chart the player started on, and
        // where they finished (round LO), not the stage's.
        let charts_played = self.game.borrow().as_ref().and_then(|g| g.charts_played());
        let chart_line = match (charts_played, played) {
            (Some(charts), _) => {
                ddi_ui::screens::prompt::chart_line_played(&song.song, charts, &style)
            }
            (None, Some(c)) => ddi_ui::screens::prompt::chart_line_rated(
                c.difficulty,
                c.meter,
                ddi_ui::state::ratings::shown_number(&song.song, chart),
                &style,
            ),
            (None, None) => layout.name.clone(),
        };
        let song_entry = SongEntry {
            title: song.title.clone(),
            artist: song.subtitle.clone(),
            length: self.song_length as f32,
            banner: song.banner.clone(),
            // The background the play read, kept; else the banner.
            background: play_background(),
            charts: Vec::new(),
            ..Default::default()
        };
        let save_error = match &self.save {
            Save::Done(Some(e)) => Some(e.as_str()),
            _ => None,
        };
        // A replay's, or a kept play's: marked, when it was played.
        let view_results = self.replay.as_ref().is_some_and(|r| r.view_results);
        let kept = self.kept().cloned();
        let stage = ctx.props().room_stage.clone();
        let game_loop = self.game.borrow();
        let game = game_loop.as_ref();
        let plan = results_facts::plan(Finished {
            results,
            ruleset: rules,
            layout,
            song: song_entry,
            chart: chart_line,
            song_id: id.clone(),
            song_offset: (self.played_offset, settings.song_offset(&id)),
            device_changed: *device_changed,
            auto: ctx.props().auto,
            own_notes: Vec::new(),
            scripts_stopped: game
                .and_then(|g| g.scripts_stopped().map(ddi_session::scripted::stop_note)),
            video_off: *video_stopped,
            video_trouble: video_trouble.as_ref(),
            save_error,
            presses: game.map(|g| g.kept_presses()).unwrap_or_default(),
            hand_gone: game.is_some_and(|g| g.hand_gone()),
            replay: kept.as_ref().map(|r| ReplayShown {
                replay: r,
                kind: if view_results {
                    ddi_ui::screens::data::ResultsKind::Kept
                } else {
                    ddi_ui::screens::data::ResultsKind::Replay
                },
                when: r.when_line(&crate::history::tz_minutes),
                check: self.replay_check.as_ref(),
            }),
            cpu: ctx.props().cpu.as_ref().map(|cpu| CpuShown {
                level: cpu.level,
                absolute: cpu.absolute,
                seed: cpu.seed,
                skills: cpu.skills,
            }),
            // A stage's: how it went for the player, as the room
            // confirmed it.
            stage: stage.as_ref().map(|o| StageShown {
                mark: crate::room::last_room().borrow().mark_of(o.stage),
                drawn_by_final_attack: game.is_some_and(|g| g.drawn_by_final_attack()),
            }),
        });
        drop(game_loop);
        let data = plan.data;
        // Settings from the results (the shortcut, round ST1): the way
        // back is this play's results, the kept play's own address in
        // this entry's place (a play's route would play it again); a play
        // not kept (a scene, a stage, a run not kept) has none.
        let settings_back = match &kept {
            Some(r) if view_results => Some(r.id.clone()),
            Some(_) => None,
            None => self.play_id.clone(),
        }
        .filter(|_| self.scene.is_none() && stage.is_none())
        .map(|play| {
            Route::Play(PlayRoute {
                force_gl: ctx.props().backend == BackendPreference::WebGl2,
                slow: ctx.props().slow,
                ..PlayRoute::replay(play, true)
            })
        });
        // Its replay: the play just kept's, or the kept play's.
        let replay_id = match &kept {
            Some(r) if view_results => Some(r.id.clone()),
            Some(_) => None,
            None => self.play_id.clone(),
        };
        let replay: Option<ActionFn> = replay_id.map(|play| {
            let route = Route::Play(PlayRoute {
                force_gl: ctx.props().backend == BackendPreference::WebGl2,
                slow: ctx.props().slow,
                ..PlayRoute::replay(play, false)
            });
            Rc::new(move |_: &ddi_ui::screens::Env, _: &mut ddi_ui::Cx| {
                let route = route.clone();
                spawn_local(async move { route.navigate() });
            }) as ActionFn
        });
        // What the buttons do: after the screen's call returns (they
        // change this page).
        let retry: ActionFn = {
            let link = ctx.link().clone();
            let (song, chart) = (id.clone(), chart);
            Rc::new(move |_, cx| {
                // In the press: a context made and started here, kept for
                // the play again, so its prompt counts down to Start as
                // song select's does (`Msg::Retry` takes it).
                if cx.in_gesture()
                    && let Ok(audio) = WebAudio::new()
                {
                    audio.resume_now();
                    crate::web::audio::keep_for_play(&song, chart, audio);
                }
                link.send_message(Msg::Retry);
            })
        };
        // The song list, or the editor a playtest came from; a scene's
        // studio (Retry too).
        let back = back_route(ctx.props());
        let song_list: ActionFn = if self.scene.is_some() {
            let link = ctx.link().clone();
            Rc::new(move |_, _| {
                link.send_message(Msg::BackRequested);
            })
        } else {
            Rc::new(move |_, _| {
                let back = back.clone();
                spawn_local(async move { back.return_to() });
            })
        };
        let retry = if self.scene.is_some() {
            song_list.clone()
        } else {
            retry
        };
        let theme = crate::ui_host::theme_host();
        let env = theme.env().clone();
        let mut ui = crate::ui_host::theme_ui();
        if let Some(frame) = self.scene_frame(&env, true) {
            ui.push_chrome(frame);
            // Back to the studio once their line (and its cheer) is said.
            let link = ctx.link().clone();
            let ms = (in_play::RESULTS_SECONDS * 1000.0) as u32;
            let leave = gloo::timers::callback::Timeout::new(ms, move || {
                link.send_message(Msg::BackRequested)
            });
            if let Some(sc) = self.scene.as_mut() {
                sc.leave = Some(leave);
            }
        }
        // The grade landed: the results' line, on the play's sound kept
        // with the session (round AN).
        let landed: ActionFn = {
            let game = self.game.clone();
            Rc::new(move |env, _| {
                // How it landed (a press skipped the reveal, Settings over
                // the results), for the announcer.
                let how = env.state.borrow().landed;
                if let Ok(mut g) = game.try_borrow_mut()
                    && let Some(g) = g.as_mut()
                {
                    g.say_results_line(how);
                }
            })
        };
        // A battle stage's standings: the announcer's lines of them.
        let standing: ddi_ui::screens::results::StandingFn = {
            let game = self.game.clone();
            Rc::new(move |cue, st| {
                if let Ok(mut g) = game.try_borrow_mut()
                    && let Some(g) = g.as_mut()
                {
                    g.say_standing(cue, &st);
                }
            })
        };
        let mut data = data;
        // A scene's results show their grade at once (its line is said on
        // the scene's clock).
        if self.scene.is_some() {
            data.reveal = None;
        }
        let results = ResultsScreen::new(
            env.clone(),
            data.clone(),
            ResultsActions {
                retry: plan.retry.then_some(retry),
                song_list: Some(song_list),
                offset: plan.offset,
                replay,
                landed: Some(landed),
                standing: Some(standing),
            },
        );
        // A stage's: its room's standings where the graphs are; the web's
        // own, a stage left by Back has its results say so.
        let results = match settings_back {
            Some(back) => results.with_settings(Rc::new(move |_, _| {
                let back = back.clone();
                spawn_local(async move {
                    crate::router::replace_here(&back.to_hash());
                    Route::Options.navigate();
                })
            })),
            None => results,
        };
        let results = results_facts::in_room(
            results,
            stage.as_deref().map(|o| (o, crate::room::last_room())),
        );
        ui.push(match &stage {
            Some(order) if self.left_by_back && !order.watching => {
                results.after_back(crate::room::results_shell())
            }
            _ => results,
        });
        // What tests read: `__DDI_DEBUG.results`.
        let extra = Box::new(move |obj: &js_sys::Object| {
            let st = env.state.borrow();
            js_debug(obj, &data, &st);
        });
        // The play's frames stop; the screen draws.
        self.raf = None;
        match crate::ui_host::embed(&container, ui, theme, extra) {
            Ok(e) => {
                *self.results_host.borrow_mut() = Some(Rc::downgrade(&e.host));
                let pads = self.gamepads.as_ref().map(Gamepads::connected);
                crate::ui_host::hand_over(&e.host, pads.unwrap_or_default());
                self.results = Some(e);
            }
            Err(e) => {
                ddi_log::error!(
                    target: "ddi::play",
                    error = %ddi_session::said::js_error(&e),
                    "the results were not made"
                );
                // A card on the prompt's screen instead (`sync_prompt`),
                // nothing revealed on it: the line held for the grade's
                // landing is said now (review 2).
                self.results_failed = true;
                if let Some(g) = self.game.borrow_mut().as_mut() {
                    g.say_results_line(ddi_session::announcer::Landed::Revealed);
                }
            }
        }
    }

    /// A kept play's results (`view=results`): judged again from its log
    /// on the chart just read, shown as a play's are, with its replay.
    fn show_kept_results(&mut self, ctx: &Context<Self>) {
        let (Some(r), Status::Ready(song), SongSource::Song { chart, .. }) =
            (self.kept().cloned(), &self.song, &ctx.props().source)
        else {
            return;
        };
        let chart = *chart;
        let results = match r.results(&song.song) {
            Ok(results) => results,
            Err(e) => {
                self.refused = Some(e);
                return;
            }
        };
        let Some(c) = song.song.charts.get(chart) else {
            return;
        };
        let ruleset = r.ruleset().build(c);
        self.names = Some(ruleset.names.clone());
        self.layout = song.song.layout_of(c);
        self.rules = Some(ruleset);
        self.song_length = song.entry.as_ref().map_or(0.0, |e| e.length);
        self.played_offset = r.record.song_offset;
        crate::replay::publish(&r.id, "results", None, None);
        self.stage = Stage::Finished {
            results: Box::new(results),
            device_changed: false,
            video_stopped: None,
            video_trouble: None,
        };
        self.show_results(ctx);
    }

    /// Takes the results' screen down (and what it said in
    /// `__DDI_DEBUG`); whether it was up.
    fn close_results(&mut self) -> bool {
        self.results_host.borrow_mut().take();
        let was = self.results.take().is_some();
        if was {
            crate::web::forget_debug(&["results", "ui"]);
        }
        was
    }
}

/// The results as tests read them (`__DDI_DEBUG.results`).
fn js_debug(
    obj: &js_sys::Object,
    d: &ddi_ui::screens::data::ResultsData,
    st: &ddi_ui::screens::ThemeState,
) {
    let set = |o: &js_sys::Object, k: &str, v: JsValue| {
        let _ = js_sys::Reflect::set(o, &k.into(), &v);
    };
    let r = js_sys::Object::new();
    set(&r, "grade", d.grade.as_str().into());
    // What the next letter would have taken (DDI's), as the line under
    // the grade says it.
    set(
        &r,
        "next_grade",
        d.next_grade.as_deref().map_or(JsValue::NULL, |s| s.into()),
    );
    set(&r, "score", d.score.as_str().into());
    set(
        &r,
        "ex",
        d.ex.as_deref().map_or(JsValue::NULL, |s| s.into()),
    );
    set(
        &r,
        "lamp",
        d.lamp.as_deref().map_or(JsValue::NULL, |s| s.into()),
    );
    set(&r, "failed", d.failed.into());
    set(&r, "line", d.line.as_str().into());
    set(&r, "mods", d.mods.as_str().into());
    let tiers = js_sys::Array::new();
    for j in &d.judgements {
        let t = js_sys::Object::new();
        set(&t, "name", j.name.as_str().into());
        set(&t, "count", j.count.into());
        tiers.push(&t);
    }
    set(&r, "tiers", tiers.into());
    let stats = js_sys::Object::new();
    for (k, v) in &d.stats {
        set(&stats, k, v.as_str().into());
    }
    set(&r, "stats", stats.into());
    let notes = js_sys::Array::new();
    for n in &d.notes {
        notes.push(&n.as_str().into());
    }
    set(&r, "notes", notes.into());
    let lanes = js_sys::Array::new();
    for l in &d.lanes {
        lanes.push(&format!("{} {}", l.symbol, l.label).into());
    }
    set(&r, "lanes", lanes.into());
    set(&r, "hits", (d.hits.len() as f64).into());
    set(&r, "lifePoints", (d.life.len() as f64).into());
    // Every place in the beat, none merged: "16th 96 −11.2 σ 9.9".
    let beats = js_sys::Array::new();
    for g in d.beat_groups(usize::MAX, 1) {
        beats.push(&format!("{} {} {:.1} σ {:.1}", g.name, g.count, g.mean, g.sd).into());
    }
    set(&r, "beats", beats.into());
    set(
        &r,
        "largestDrop",
        d.steepest_drop(ddi_ui::screens::results::DROP_WINDOW)
            .map_or(JsValue::NULL, |(drop, _, _)| f64::from(drop).into()),
    );
    set(&r, "windows", (d.windows.len() as f64).into());
    set(&r, "danger", d.danger.map_or(JsValue::NULL, |v| v.into()));
    set(&r, "panels", st.panels.as_str().into());
    let sets = js_sys::Array::new();
    for s in &d.panel_sets {
        sets.push(&s.name.as_str().into());
    }
    set(&r, "panelSets", sets.into());
    set(&r, "offsetMs", st.song_offset.into());
    set(
        &r,
        "suggestedMs",
        d.offset
            .and_then(|o| o.suggested)
            .map_or(JsValue::NULL, |s| (s * 1000.0).round().into()),
    );
    set(&r, "status", st.status.as_str().into());
    set(
        &r,
        "backdrop",
        st.backdrop.as_deref().map_or(JsValue::NULL, |s| s.into()),
    );
    set(&r, "song", d.song.title.as_str().into());
    set(obj, "results", r.into());
}

fn back_route(props: &Props) -> Route {
    if props.scene.is_some() {
        return Route::Studio;
    }
    if let Some(link) = &props.watch {
        return Route::MpWatch { link: link.clone() };
    }
    if props.room_stage.is_some() {
        return crate::room::back_route();
    }
    // A kept play's replay or results opened from the play history: back
    // to it (round BT2).
    if props.replay.is_some()
        && let Some(history) = crate::route::replay_back(&crate::router::trail_before())
    {
        return history;
    }
    match &props.source {
        SongSource::Song { id, chart } if props.edit => Route::Edit {
            song: id.clone(),
            chart: *chart,
        },
        // A shared song's list is its share (`crate::share`).
        SongSource::Song { id, .. } => match crate::share::parse_song_id(id) {
            Some((share, _)) => Route::Shared {
                id: share.to_string(),
            },
            None => Route::Songs,
        },
        SongSource::Calibration(_) => Route::Calibrate,
    }
}

/// A calibration play's summary when it gave no outcome (or a song's,
/// should the theme's results not start), as the old results card had
/// it: a card on the start prompt's screen.
fn results_card(
    r: &Results,
    names: Option<&ddi_engine::rules::JudgeNames>,
    layout: Option<&ddi_chart::Layout>,
    device_changed: bool,
) -> PromptStep {
    let mut lines: Vec<(String, String)> = Vec::new();
    let mut push = |s: String, color: &str| lines.push((s, color.to_string()));
    if let Some(ex) = ddi_ui::screens::play::ex_text(&r.score) {
        push(ex, "Muted");
    }
    let mods = mods_summary(
        &r.transform,
        r.appearance,
        r.scroll_action,
        r.cover,
        layout.map(|l| (r.lane_map.as_slice(), l)),
    )
    .join(" · ");
    if !mods.is_empty() {
        push(mods, "Muted");
    }
    use ddi_l10n::UiText;
    use ddi_l10n::msg::results as rm;
    if r.failed {
        push(
            UiText::data(ddi_ui::screens::play::FAILED_MARK).into(),
            "Danger",
        );
    }
    if device_changed {
        push(rm::note_device_changed().into(), "Muted");
    }
    if let Some(lamp) = ddi_ui::screens::play::lamp(r) {
        push(lamp, "Accent");
    }
    let t = &r.tally;
    // The ruleset's own names for its tiers and holds: data.
    let tiers: Vec<String> = (0..6)
        .filter_map(|i| {
            let name = names.map_or_else(|| format!("{}", i + 1), |n| n.tiers[i].clone());
            (!name.is_empty()).then(|| format!("{} {}", UiText::data(name), t.taps[i]))
        })
        .collect();
    push(tiers.join(" · "), "Secondary");
    if let Some(n) = names {
        push(
            format!(
                "{} {} / {}",
                UiText::data(format!("{} / {}", n.held, n.let_go)),
                t.held,
                t.let_go
            ),
            "Secondary",
        );
    }
    if t.checkpoint_hit + t.checkpoint_miss > 0 {
        push(
            format!(
                "{} {} / {}",
                rm::ticks(),
                t.checkpoint_hit,
                t.checkpoint_miss
            ),
            "Secondary",
        );
    }
    let mut more = format!(
        "{} {} · {} {}",
        rm::mines_hit(),
        t.mine_hit,
        rm::max_combo(),
        r.max_combo
    );
    if t.boo > 0 {
        more.push_str(&format!(" · {} {}", rm::stray_presses(), t.boo));
    }
    push(more, "Secondary");
    push(
        format!(
            "{} {} / {} · {} {}",
            rm::fast_slow(),
            r.fast,
            r.slow,
            rm::mean_offset(),
            UiText::data(format!(
                "{:+.1} ms (σ {:.1})",
                r.mean_delta * 1000.0,
                r.stddev_delta * 1000.0
            ))
        ),
        "Secondary",
    );
    PromptStep::Card {
        heading: UiText::data(format!("{} {}", r.grade, score_text(r))).into(),
        lines,
        actions: vec![
            ("again".into(), rm::again().into()),
            ("songs".into(), rm::next().into()),
        ],
    }
}

fn score_text(r: &Results) -> String {
    ddi_ui::screens::play::score_text(r)
}

/// Whether the primary pointer is a finger (phones, tablets).
fn coarse_pointer() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(pointer: coarse)").ok().flatten())
        .is_some_and(|q| q.matches())
}

/// The play's loop while it runs: what each animation frame does (one
/// closure, so a frame makes no garbage) and the frame asked for, which
/// is called off when this goes.
struct Frames {
    tick: Closure<dyn FnMut(f64)>,
    id: std::cell::Cell<Option<i32>>,
    /// A play's timer while its page is hidden ([`schedule_play`]).
    unseen: RefCell<Option<gloo::timers::callback::Interval>>,
}

impl Frames {
    fn request(&self) {
        if let Some(window) = web_sys::window()
            && let Ok(id) = window.request_animation_frame(self.tick.as_ref().unchecked_ref())
        {
            self.id.set(Some(id));
        }
    }
}

impl Drop for Frames {
    fn drop(&mut self) {
        if let (Some(window), Some(id)) = (web_sys::window(), self.id.take()) {
            let _ = window.cancel_animation_frame(id);
        }
    }
}

/// The play's loop: `step` on each animation frame while the game lives
/// (`GameLoop::frame`; `GameLoop::idle` while the start prompt draws, which
/// measures and readies, drawing nothing) and what it returns is kept.
fn schedule(game: Rc<RefCell<Option<GameLoop>>>, step: fn(&mut GameLoop, f64)) -> Rc<Frames> {
    let frames = Rc::new_cyclic(|frames: &Weak<Frames>| {
        let frames = frames.clone();
        Frames {
            tick: Closure::new(move |time_ms| {
                if let Some(g) = game.borrow_mut().as_mut() {
                    step(g, time_ms);
                } else {
                    return;
                }
                if let Some(frames) = frames.upgrade() {
                    frames.request();
                }
            }),
            id: Default::default(),
            unseen: RefCell::new(None),
        }
    });
    frames.request();
    frames
}

/// How often a hidden page's play is judged on (ms; the browser's timers
/// for a hidden page come at its own pace, a second or more apart unless
/// the page plays sound).
const UNSEEN_MS: u32 = 100;

/// The play's loop ([`schedule`]'s, `GameLoop::frame` on each animation
/// frame) and, for a room's stage, a timer that judges it on while the
/// page is hidden and no frame comes (round P1b: a hidden tab no longer
/// forfeits the stage; `GameLoop::tick_unseen`).
fn schedule_play(game: Rc<RefCell<Option<GameLoop>>>) -> Rc<Frames> {
    let frames = schedule(game.clone(), GameLoop::frame);
    let tick = move || {
        if !page_hidden() {
            return;
        }
        let now = crate::web::clock::PerformanceClock::now_ms();
        if let Ok(mut g) = game.try_borrow_mut()
            && let Some(g) = g.as_mut()
        {
            g.tick_unseen(now);
        }
    };
    // A play that starts while the page is hidden (its prompt's unseen
    // step, [`prompt_unseen`]) is judged at once: its stream begins now,
    // not at the hidden page's next timer, which may be a minute away.
    tick();
    let timer = gloo::timers::callback::Interval::new(UNSEEN_MS, tick);
    *frames.unseen.borrow_mut() = Some(timer);
    frames
}

/// Whether the page is hidden (a tab in the background, a minimized
/// window): the browser gives it no animation frame.
fn page_hidden() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .is_some_and(|d| d.hidden())
}

/// A room's stage's prompt while the page is hidden and draws no frame
/// (the maintainer, 2026-11-17: the play starts and runs unseen once the
/// room starts the stage the player readied for): its screens stepped
/// unseen (`crate::ui_host::step_unseen`: the room run, Start pressed for
/// the player) on a timer at the hidden page's pace, a second apart or
/// more, and at once when the room's socket brings something
/// (`crate::room::wake_hidden`, which runs the room first: the start
/// committed wakes the page as it comes). The audio context is the one
/// the Ready press made or kept (`PromptChoice::Ready`), so nothing new
/// needs a gesture. The timer, kept with the prompt's frames.
fn prompt_unseen(host: &Rc<RefCell<crate::ui_host::Host>>) -> gloo::timers::callback::Interval {
    let weak = Rc::downgrade(host);
    let step: Rc<dyn Fn()> = Rc::new(move || {
        if page_hidden()
            && let Some(host) = weak.upgrade()
        {
            crate::ui_host::step_unseen(&host);
        }
    });
    crate::room::set_unseen_prompt(Some(step.clone()));
    gloo::timers::callback::Interval::new(UNSEEN_MS, move || step())
}

/// Pixels of a work's layers kept decoded, in all (each is kept twice: the
/// bitmap, for a skin's reinstall, and its texture).
const MAX_LAYER_PIXELS: u64 = 48 << 20;

/// Loads the song and its background images, and readies the chosen
/// noteskin for the chart's layout; the song arrives as [`Msg::SongLoaded`].
/// `settings`: those the play runs with (a replay's own).
fn load(ctx: &Context<GameCanvas>, id: String, chart: usize, settings: Settings) {
    let link = ctx.link().clone();
    // The song offset the play will shift the notes by (`begin_session`),
    // for the skin's Lua.
    let kept = ctx.props().replay.as_ref().and_then(|r| r.replay.as_ref());
    let shift = ddi_session::play::song_shift(&settings, &id, kept, false);
    let background_name = new_play_background(&id);
    let show_background = settings.bg_brightness > 0.0;
    let script_frame = settings.background_frame;
    // Off: no movie file is read and the decoder is never fetched.
    let play_videos = show_background && settings.video != VideoMode::Off;
    let random_movies = play_videos && settings.random_movies;
    let edit = ctx.props().edit;
    // The cover the generated background's kaleidoscope folds.
    let generated = settings.clone();
    let cpu = ctx.props().cpu.clone();
    let stage = stage_shocks(ctx.props());
    ctx.link().send_future(async move {
        let r = async {
            let mut loaded = load_song(&id, chart).await?;
            if edit && let Some((song, _)) = crate::editor::playtest(&id) {
                loaded.song = song;
            }
            let profile = if let Some(cpu) = cpu {
                if chart >= loaded.song.charts.len() {
                    return Err(LoadError::from("CPU chart missing"));
                }
                let profile = if let Some(path) = &cpu.path {
                    ddi_engine::cpu::Plan::Prepared(
                        crate::cpu::load(path).await.map_err(LoadError::from)?,
                    )
                } else {
                    ddi_engine::cpu::Plan::automatic(&loaded.song, chart)
                        .map_err(LoadError::from)?
                };
                // The chart itself at a level, its tap-only copy at a
                // named strength or from a prepared profile.
                loaded.song = profile
                    .check_song_for(&loaded.song, chart, cpu.play(&profile))
                    .map_err(LoadError::from)?;
                Some(Rc::new(profile))
            } else {
                None
            };
            Ok((loaded, profile))
        }
        .await
        .map(|(mut loaded, cpu)| {
            // The song's own images, then those found in shared folders,
            // under the names it uses; the movies that play.
            let (bg_images, bg_videos) = backgrounds::files_shown(
                &loaded.entry,
                loaded.shared_bg.iter().map(|(name, _)| name.as_str()),
                loaded.shared_videos.iter().map(|(name, _)| name.as_str()),
            );
            // Random movies apart: a song without changes would take one
            // among its own movies for its folder's one movie.
            if !random_movies {
                loaded.random.clear();
            }
            let random: Vec<String> = loaded.random.iter().map(|(n, _)| n.clone()).collect();
            let with_cover = ddi_shell::generative::needs_cover(
                ddi_shell::generative::wanted(&generated, &loaded.song, false),
                loaded.entry.background.is_some(),
            );
            // The opening movie's still (`crate::stills`): the one taken,
            // when it is still this schedule's opening, or taken now for a
            // song imported before stills were kept (never with videos
            // off: no decoder then).
            let opening = backgrounds::opening_movie(
                &loaded.song,
                &backgrounds::schedule(
                    &loaded.song,
                    &bg_images,
                    &bg_videos,
                    loaded.entry.background.is_some(),
                ),
            );
            // With videos off the movie never plays: the prompt and the
            // field show the `#BACKGROUND`, as the cut then goes to it.
            let still_taken = play_videos
                && matches!(
                    &loaded.still,
                    Some(crate::songs::Still::Taken { movie, .. })
                        if opening.as_ref().is_some_and(|o| o.movie == *movie)
                );
            // A blank still (a black or white opening frame) stays out of
            // the results' backdrop, which shows the song's background.
            let mut blank = match &loaded.still {
                Some(crate::songs::Still::Taken { blank, .. }) => *blank,
                _ => None,
            };
            // A song imported before its shared folder recorded no movie:
            // looked at again when its opening movie is found now.
            let still_now = matches!(loaded.still, None | Some(crate::songs::Still::NoMovie))
                && opening.is_some()
                && play_videos
                && crate::songs::is_imported_id(&loaded.entry.id);
            // The results' backdrop is kept by the still's load when there
            // is one (the still, or the song's background when blank), else
            // by the song background's: one keeper, so the order is fixed.
            let still_keeps = show_background && (still_taken || still_now);
            if still_keeps {
                let id = loaded.entry.id.clone();
                let entry = loaded.entry.clone();
                let record = loaded.record.clone();
                let background_name = background_name.clone();
                link.send_future(async move {
                    let keep_song = || async {
                        if let Ok(Some(blob)) =
                            load_background(&entry, &BgImage::Song, &[], record.as_deref()).await
                        {
                            crate::web::textures::keep(&background_name, Some(blob));
                        }
                    };
                    if still_now {
                        let filled =
                            crate::stills::fill(&id, &mut crate::stills::Taker::default()).await;
                        ddi_log::debug!(target: "ddi::play", filled = ?filled, "the song's picture from its movie");
                        let crate::stills::Filled::Taken { blank: b } = filled else {
                            keep_song().await;
                            return Msg::BackgroundLoaded(BgImage::Still, None);
                        };
                        blank = Some(b);
                    }
                    let bitmap = match crate::stills::load(&id).await {
                        Ok(blob) => {
                            // Taken before blankness was kept: checked now.
                            if blank.is_none() {
                                blank = crate::stills::check_blank(&id, &blob)
                                    .await
                                    .map_err(|e| {
                                        ddi_log::warn!(
                                            target: "ddi::play",
                                            error = %ddi_session::said::js_error(&e),
                                            "the song's picture was not checked for blankness"
                                        );
                                    })
                                    .ok();
                            }
                            // The prompt's picture, blank or not (the play
                            // opens on it); the results' backdrop, unless
                            // blank.
                            crate::web::textures::keep(
                                &format!("{background_name}:still"),
                                Some(blob.clone()),
                            );
                            if blank == Some(false) {
                                crate::web::textures::keep(&background_name, Some(blob.clone()));
                            } else {
                                keep_song().await;
                            }
                            crate::web::image::decode(&blob, MAX_BACKGROUND_SIDE)
                                .await
                                .map_err(|e| picture_failed("decoded", &e))
                                .ok()
                        }
                        Err(e) => {
                            picture_failed("read", &e);
                            keep_song().await;
                            None
                        }
                    };
                    Msg::BackgroundLoaded(BgImage::Still, bitmap)
                });
            }
            if !show_background || loaded.entry.bg_scripts.is_empty() {
                // None for this song (a song before kept the game loop's).
                link.send_future(async { Msg::ScriptsLoaded(None) });
            } else {
                // The song's scripts: read, decoded and loaded alongside
                // the start prompt; the play never waits for them.
                let entry = loaded.entry.clone();
                let record = loaded.record.clone();
                let song = loaded.song.clone();
                link.send_future(async move {
                    let r =
                        crate::scripts::load(&entry, &song, record.as_deref(), script_frame).await;
                    Msg::ScriptsLoaded(match r {
                        Ok(loaded) => loaded.map(Box::new),
                        Err(e) => {
                            ddi_shell::records::scripts_unloaded(&e.to_string());
                            None
                        }
                    })
                });
            }
            if show_background {
                // Loads alongside the start prompt; the play
                // never waits for it.
                let shared = Rc::new(loaded.shared_bg.clone());
                let cover = with_cover.then_some(BgImage::Cover);
                let images = std::iter::once(BgImage::Song)
                    .chain(bg_images.iter().cloned().map(BgImage::File))
                    .chain(cover);
                // A work's back and mask layers: their images (those the
                // import kept) and text, under both scroll directions'
                // data, within the budgets.
                let kept: std::collections::HashSet<&str> = loaded
                    .entry
                    .layer_images
                    .iter()
                    .map(|p| p.as_str())
                    .collect();
                let mut sources = ddi_session::stage::layer_sources(&loaded.song, chart);
                sources.retain(|s| match s {
                    SpriteSource::Image(name) => kept.contains(&**name),
                    SpriteSource::Text { .. } => true,
                });
                for source in sources {
                    let entry = loaded.entry.clone();
                    let record = loaded.record.clone();
                    link.send_future(async move {
                        let content = match &source {
                            SpriteSource::Image(name) => {
                                match load_layer_image(&entry, name, record.as_deref()).await {
                                    Ok(blob) => {
                                        crate::web::image::decode_sized(&blob, MAX_LAYER_SIDE)
                                            .await
                                            .map(|(b, (w, h))| (b, (w as f32, h as f32)))
                                    }
                                    Err(e) => Err(e),
                                }
                            }
                            SpriteSource::Text { text, size, color } => {
                                crate::web::image::text_bitmap(
                                    text,
                                    *size,
                                    color,
                                    f64::from(TEXT_SCALE),
                                )
                                .await
                            }
                        };
                        let content = content
                            .map_err(|e| {
                                ddi_log::warn!(
                                    target: "ddi::play",
                                    error = %ddi_session::said::js_error(&e),
                                    "a work's layer was not loaded"
                                );
                            })
                            .ok();
                        Msg::StageContentLoaded(source, content)
                    });
                }
                for what in images {
                    let entry = loaded.entry.clone();
                    let record = loaded.record.clone();
                    let shared = shared.clone();
                    let background_name = background_name.clone();
                    link.send_future(async move {
                        let bitmap = match load_background(
                            &entry,
                            &what,
                            &shared,
                            record.as_deref(),
                        )
                        .await
                        {
                            Ok(Some(blob)) => {
                                // Kept for the prompt's picture and the
                                // results' backdrop (read once).
                                if what == BgImage::Song {
                                    crate::web::textures::keep(
                                        &format!("{background_name}:song"),
                                        Some(blob.clone()),
                                    );
                                    if !still_keeps {
                                        crate::web::textures::keep(
                                            &background_name,
                                            Some(blob.clone()),
                                        );
                                    }
                                }
                                let side = match what {
                                    BgImage::Song => MAX_BACKGROUND_SIDE,
                                    // Movies are not loaded here (only images
                                    // are listed above).
                                    BgImage::File(_)
                                    | BgImage::Movie(_)
                                    | BgImage::Cover
                                    | BgImage::Still
                                    | BgImage::Clear
                                    | BgImage::Plain
                                    | BgImage::Scripted(_)
                                    | BgImage::Black => MAX_CHANGE_SIDE,
                                };
                                crate::web::image::decode(&blob, side)
                                    .await
                                    .map_err(|e| picture_failed("decoded", &e))
                                    .ok()
                            }
                            Ok(None) => None,
                            Err(e) => {
                                picture_failed("read", &e);
                                None
                            }
                        };
                        Msg::BackgroundLoaded(what, bitmap)
                    });
                }
                // Movies: their files (stored, linked or in a shared
                // folder), opened by the game loop as their changes come.
                // Shared ones were not sniffed; the decoder probes them.
                let shared_videos: Rc<Vec<(String, String)>> = Rc::new(
                    loaded
                        .shared_videos
                        .iter()
                        .chain(&loaded.random)
                        .cloned()
                        .collect(),
                );
                let unknown = ddi_platform::video::VideoFormat {
                    container: ddi_platform::video::VideoContainer::Unknown,
                    codec: ddi_platform::video::VideoCodec::Unknown,
                };
                let movies: Vec<_> = loaded
                    .entry
                    .bg_videos
                    .iter()
                    .filter(|v| v.plays())
                    .map(|v| (v.name.to_string(), v.format.clone()))
                    .chain(
                        loaded
                            .shared_videos
                            .iter()
                            .chain(&loaded.random)
                            .map(|(name, _)| (name.clone(), unknown.clone())),
                    )
                    .filter(|_| play_videos)
                    .collect();
                // The movie the song shows first sets the background frame.
                let first =
                    backgrounds::schedule(&loaded.song, &[] as &[String], &bg_videos, false)
                        .into_iter()
                        .find_map(|s| match s.image {
                            BgImage::Movie(name) => Some(name),
                            _ => None,
                        });
                for (name, format) in movies {
                    let probe = first.as_ref() == Some(&name);
                    let entry = loaded.entry.clone();
                    let record = loaded.record.clone();
                    let shared = shared_videos.clone();
                    link.send_future_batch(async move {
                        match crate::songs::load_movie(&entry, &name, &shared, record.as_deref())
                            .await
                        {
                            Ok(Some(blob)) => vec![Msg::MovieLoaded(name, blob, format, probe)],
                            Ok(None) => Vec::new(),
                            Err(e) => {
                                ddi_log::warn!(
                                    target: "ddi::video",
                                    error = %ddi_session::said::js_error(&e),
                                    "a movie was not read"
                                );
                                Vec::new()
                            }
                        }
                    });
                }
            }
            // What the load decodes: the still (when it keeps one), the
            // song background, the changes' images and the cover.
            let pictures = if show_background {
                usize::from(still_keeps) + 1 + bg_images.len() + usize::from(with_cover)
            } else {
                0
            };
            Rc::new(Loaded {
                pictures,
                scripts: true,
                cpu,
                title: loaded.entry.title.clone(),
                subtitle: loaded.entry.artist.clone(),
                bg_images,
                bg_videos,
                random,
                has_background: loaded.entry.background.is_some(),
                first_beat: {
                    let song = loaded.song.shifted(shift);
                    song.charts
                        .get(chart)
                        .map_or(0.0, |c| c.timing(&song).beat_at(backgrounds::PLAY_START))
                },
                banner: loaded
                    .entry
                    .banner
                    .as_ref()
                    .map(|b| crate::songs::picture_source(&loaded.entry.id, b.as_str())),
                entry: Some(loaded.entry.clone()),
                song: loaded.song,
                music_bytes: Some(loaded.music_bytes),
            })
        });
        if let Ok(loaded) = &r
            && let Some(skin) = noteskin_ready(&settings, &loaded.song, chart, shift, stage)
        {
            link.send_message(Msg::NoteskinLoading);
            link.send_future(async move { Msg::NoteskinLoaded(0, skin.await) });
        }
        Msg::SongLoaded(r)
    });
}

/// Readies the chosen noteskin for `song`'s chart `chart` (its layout,
/// colors and scroll direction), for [`Msg::NoteskinLoaded`]; its Lua
/// sees the timing as the play shifts it by `shift` (the song offset).
/// `None` for the built-in arrows. A chosen skin no longer there is
/// drawn as Options shows it ([`ddi_shell::play_skins`]).
fn noteskin_ready(
    settings: &Settings,
    song: &Song,
    chart: usize,
    shift: f64,
    stage: Option<bool>,
) -> Option<impl std::future::Future<Output = Option<Box<crate::noteskins::Prepared>>> + use<>> {
    let c = song.charts.get(chart)?;
    let layout = song.layout_of(c)?;
    let mut wants = ddi_shell::play_skins(settings, song, c, &layout, shift);
    // A stage: played under DDI whatever the settings say, and its skin
    // told whether it may be given a battle's shocks.
    if let Some(shocks) = stage {
        ddi_shell::stage_skin_env(&mut wants.env, shocks);
    }
    Some(async move {
        if let Some(ms) = test_skin_delay() {
            gloo::timers::future::TimeoutFuture::new(ms).await;
        }
        // After the prompt's entrance, and after the preview's load of
        // the same skin for the prompt's diagram where one runs (one load
        // of a skin at a time), whose drawings it then takes.
        crate::noteskins::prepare_first(wants, &layout)
            .await
            .map(Box::new)
    })
}

/// The play is a room's stage (`Some`), and whether it may be given a
/// battle's shocks (`StageOrder::may_have_shocks`).
fn stage_shocks(props: &Props) -> Option<bool> {
    props.room_stage.as_ref().map(|o| o.may_have_shocks())
}

/// `window.__DDI_SKIN_DELAY_MS`: a play's noteskin takes this much longer
/// to ready, a testing aid for the start prompt's loading in the
/// background (plan `start-prompt`; desktop's
/// `DDI_SKIN_DELAY_MS`).
fn test_skin_delay() -> Option<u32> {
    crate::web::testing_number("__DDI_SKIN_DELAY_MS")
        .filter(|ms| ms.is_finite() && *ms > 0.0)
        .map(|ms| ms.min(60_000.0) as u32)
}

/// The song's library id as the play's records in the log name it
/// (`calibration:<mode>` for a test).
fn story_song(source: &SongSource) -> String {
    match source {
        SongSource::Song { id, .. } => id.clone(),
        SongSource::Calibration(mode) => format!("calibration:{}", mode.id()),
    }
}

/// The page's clock for the play's records in the log, milliseconds.
fn story_now() -> f64 {
    crate::web::clock::PerformanceClock::now_ms()
}

/// A picture of the song's backgrounds (its own or a change's) that was
/// not `what` (read, decoded): said by its error's name, never the file
/// (`ddi_session::said`, round LG2).
fn picture_failed(what: &'static str, e: &str) {
    ddi_log::warn!(
        target: "ddi::play",
        what,
        error = %ddi_session::said::js_error(e),
        "a background picture was not used"
    );
}
