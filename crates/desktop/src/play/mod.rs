//! A play on desktop (plan `desktop`, step 7.5): the shared
//! session (`ddi_session::play`) on the desktop's audio and inputs, the
//! song read from the library ([`load`]), drawn by the play field's
//! renderer ([`view`]), its noteskin readied natively ([`skins`]), its
//! results on the theme's screen and kept in the play history with the
//! web's facts (`ddi_session::record`).
//!
//! [`Play`] holds no window: the shell feeds it the keyboard's and the
//! pads' edges ([`Feed`]) and the host time each frame, and draws it;
//! tests run it the same way on a fake clock, with no device
//! ([`crate::audio::Audio::headless`]).

pub mod cpu;
pub mod host;
pub mod load;
#[cfg(feature = "video")]
pub mod movies;
pub mod replays;
pub mod scripts;
pub mod skins;
pub mod stage;
pub mod view;
pub mod voice;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ddi_chart::Layout;
use ddi_engine::ConnectedPad;
use ddi_engine::player::Results;
use ddi_library::announcer::Line;
use ddi_platform::{DeviceId, DeviceProfile, HostTime, RawInput};
use ddi_session::announcer::scene::director::{Heard, Said};
use ddi_session::calibration::CalMode;
use ddi_session::play::{PlayFacts, SessionConfig, SessionEvent};
use ddi_ui::state::history::{Autoplay, Plays};
use ddi_ui::state::settings::Settings;

use crate::audio::Audio;

/// A play's results' line waiting for their grade (round AN).
pub type ResultsLine =
    ddi_session::play::ResultsLine<<Audio as ddi_platform::AudioBackend>::Buffer>;
use load::Loaded;

/// What to play.
#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub song: String,
    pub chart: usize,
    /// The cached song-list image to keep during loading.
    pub backdrop: Option<String>,
    /// Autoplay (`--auto`, song select's switch): never counted.
    pub auto: bool,
    /// Frozen local CPU profile; its sampled inputs are never personal scores.
    pub cpu: Option<cpu::CpuRequest>,
    /// Autoplay through a test pad (`--auto=pad`): the presses go
    /// through the bindings as a controller's.
    pub auto_pad: bool,
    /// A calibration test instead of a song (`song` is then not read).
    pub calibration: Option<CalMode>,
    /// The check of a sound output asked for from the start menu, which
    /// `calibration` then runs ([`CalMode::Rough`]).
    pub check: Option<ddi_ui::state::sound_check::Check>,
    /// Autoplay presses this many seconds late (negative: early); a
    /// testing aid (`--bias MS`).
    pub bias: f64,
    /// A kept play replayed (`replays`), or its results shown.
    pub replay: Option<Rc<ddi_ui::state::history::Replay>>,
    pub view_results: bool,
    /// Why the play asked for cannot be: the prompt says so.
    pub refused: Option<ddi_ui::state::history::Refusal>,
    /// The chart's best play's ghost beside the play (`Settings::ghost`;
    /// lined up by the song offsets when the play starts).
    pub ghost: Option<Rc<ddi_ui::state::history::Ghost>>,
    /// The chart editor's song as edited (`crate::editor`): played
    /// instead of its file's, never kept in the history.
    pub edited: Option<std::sync::Arc<ddi_chart::Song>>,
    /// Song second to start at (a playtest from the editor's cursor).
    pub start: Option<f64>,
    /// Chosen in song select: the prompt counts down to Start
    /// (`Settings::start_countdown`, plan `start-prompt`); not
    /// for `--play`, replays, playtests or calibration.
    pub countdown: bool,
    /// The play's outlook: what the history and the player model say of
    /// the chart before it, for the announcer's first clear and new record
    /// and the evaluation's expectation (set as the play begins).
    pub outlook: Option<ddi_session::announcer::Outlook>,
    /// What the announcer's remarks are read against (round E5b; set as
    /// the play begins, beside the outlook).
    pub remarks: Option<ddi_session::announcer::evaluation::Remarks>,
    /// How much later or earlier the player's presses count (an
    /// experiment, `Settings::press_correction`; set as the play begins).
    pub presses: Option<ddi_ui::state::presses::Corrections>,
    /// A quick restart's play (the announcer opens it with `gameplay
    /// restart`; set as it begins again).
    pub restart: bool,
    /// The announcer studio's scene in play, if this is one.
    pub scene: Option<Rc<SceneOrder>>,
    /// How the scene's play is staged (once its chart is read).
    pub staging: Option<ddi_session::play::Staging>,
    /// A multiplayer stage of the practice room (`crate::room`;
    /// plan `multiplayer-prototype-progress`, M3): played against
    /// its CPUs, never kept, its outcome reported to the room before its
    /// results, which go back to the room.
    pub stage: Option<Rc<ddi_ui::state::room::StageOrder>>,
    /// The room the stage is of, with it: a member's, whose outcome it is
    /// given, or a seat's in the room's audience, which feeds its play.
    pub stage_room: Option<crate::room::StageRoom>,
    /// TESTS AND TOOLS ONLY: the player's presses from a log, judged as
    /// the play's own (`ddi_session::play::SessionConfig::seat`; set by
    /// the host from [`host::Host::seat`]).
    pub seat: Option<Rc<ddi_engine::history::PlayLog>>,
    /// A song fetched from a source and not imported: its item kept in
    /// the store from the prompt until the results close
    /// (`crate::sources::fetched`).
    pub held: Option<crate::sources::fetched::Held>,
}

/// A line's scene in play, from the announcer studio
/// (plan `announcer-studio`, step 5): what it is said with and
/// how it is shown, and who is told what it said.
pub struct SceneOrder {
    pub line: Line,
    pub said: Said,
    /// Who says it, as the frame shows it ("Your recording").
    pub voice_label: String,
    /// The line as the frame names it.
    pub name: String,
    /// The play's and its results' lines.
    pub voice: ddi_session::announcer::SharedVoice<crate::audio::Sound>,
    pub lengths: HashMap<Line, f64>,
    pub words: HashMap<Line, String>,
    pub heard: Rc<dyn Fn(Heard)>,
}

impl std::fmt::Debug for SceneOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SceneOrder({:?}, {:?})", self.line, self.said)
    }
}

impl PartialEq for SceneOrder {
    fn eq(&self, other: &SceneOrder) -> bool {
        self.line == other.line && self.said == other.said && self.name == other.name
    }
}

impl Request {
    /// Chart `chart` of song `song`.
    pub fn song(song: &str, chart: usize, auto: bool) -> Request {
        Request {
            song: song.to_string(),
            chart,
            auto,
            cpu: None,
            backdrop: None,
            auto_pad: false,
            calibration: None,
            check: None,
            bias: 0.0,
            replay: None,
            view_results: false,
            refused: None,
            ghost: None,
            edited: None,
            start: None,
            countdown: false,
            outlook: None,
            remarks: None,
            presses: None,
            restart: false,
            scene: None,
            staging: None,
            stage: None,
            stage_room: None,
            seat: None,
            held: None,
        }
    }

    /// Stage `order` of `room`: its prompt without play options, the play
    /// against its CPUs (and an online room's people).
    pub fn stage(order: ddi_ui::state::room::StageOrder, room: crate::room::StageRoom) -> Request {
        Request {
            backdrop: order.song.background.clone(),
            stage: Some(Rc::new(order.clone())),
            stage_room: Some(room),
            // Its prompt counts down to Ready, as song select's to Start.
            countdown: true,
            ..Request::song(&order.song.id, order.chart.index, false)
        }
    }

    /// Chart `chart` of song `song`, the scene of the announcer studio
    /// `order` asks for: staged (so autoplayed), never kept.
    pub fn scene(song: &str, chart: usize, order: SceneOrder) -> Request {
        Request {
            scene: Some(Rc::new(order)),
            ..Request::song(song, chart, false)
        }
    }

    /// Calibration test `mode`.
    pub fn calibration(mode: CalMode, auto: bool) -> Request {
        Request {
            song: format!("calibration:{}", mode.id()),
            calibration: Some(mode),
            ..Request::song("", 0, auto)
        }
    }

    /// The sound check `check` the start menu asks for.
    pub fn sound_check(check: ddi_ui::state::sound_check::Check, auto: bool) -> Request {
        Request {
            check: Some(check),
            ..Request::calibration(CalMode::Rough, auto)
        }
    }

    /// What the play is for: what it keeps, ghosts and tells.
    pub fn purpose(&self) -> ddi_session::play::Purpose {
        ddi_session::play::Purpose {
            replay: self.replay.is_some(),
            calibration: self.calibration.is_some(),
            playtest: self.edited.is_some(),
            scene: self.scene.is_some(),
            cpu: self.cpu.is_some(),
            stage: self.stage.is_some(),
        }
    }

    /// The settings the play runs with: the stored ones, or a replay's
    /// over them (`Replay::settings`).
    pub fn settings(&self) -> Settings {
        let here = Settings::cached();
        match &self.replay {
            Some(r) => r.settings(&here),
            None => here,
        }
    }

    fn session_config(
        &self,
        settings: &Settings,
        devices: Option<DeviceProfile>,
        seed: u64,
    ) -> SessionConfig {
        let mut config = SessionConfig::from_settings(settings, self.auto, devices);
        config.auto_pad = self.auto_pad;
        config.auto_bias = self.bias;
        config.seed = seed;
        config.start = self.start;
        config.outlook = self.outlook;
        if let Some(r) = &self.remarks {
            config.remarks = r.clone();
        }
        config.presses = self.presses;
        config.restart = self.restart;
        config.staging = self.staging.clone();
        config.song_id = Some(self.song.clone());
        if let Some(cpu) = &self.cpu {
            config.for_cpu(cpu.seed);
        }
        if let Some(mode) = self.calibration {
            config.calibrate(mode);
        }
        if let Some(order) = &self.stage {
            let mut setup = order.setup.clone();
            // The policy the player has as the play starts (it may have
            // changed on the stage's prompt since the order was made).
            if let Some(room) = &self.stage_room {
                setup.targeting = room.targeting(order);
                // Its last song marked on the Ready card (round AC).
                setup.of = room.stage_of(order);
                // Its own chart under Adaptive (revision 23), told or
                // chosen on the Ready card since the order was made.
                setup.start = room.start(order);
                // An online room's stage played live: its room's client.
                config.live = room.live_handle(order);
            }
            config.opponents = Some(setup);
        }
        // A replay: its log on the lanes, its options and rules, the
        // offsets this device needs.
        if let Some(r) = &self.replay {
            config.set_replay(r);
        }
        config.seat = self.seat.as_deref().cloned();
        // The results' line waits for their grade where they reveal it (a
        // room's stage's too, round SR; never a watched stage's, which has
        // no grade of the player's own).
        config.results_line_waits = self.purpose().reveals_grade()
            && !self.stage.as_ref().is_some_and(|s| s.watching);
        // "Song ending" where the play follows it (round SE); else as
        // ever.
        if !self.purpose().follows_song_ending() {
            config.song_ending = None;
        }
        config
    }

    /// The song offset the notes are shifted by in a play run with
    /// `settings` ([`ddi_session::play::song_shift`]).
    pub fn song_shift(&self, settings: &Settings) -> f64 {
        ddi_session::play::song_shift(
            settings,
            &self.song,
            self.replay.as_deref(),
            self.calibration.is_some(),
        )
    }
}

/// The test pad's name (`--auto=pad`).
pub const TEST_PAD: &str = "Test Pad";

/// What the shell hands a play between frames.
#[derive(Default)]
pub struct Feed {
    /// Edges since the last frame (keyboard, pads, the quit button), in
    /// any order.
    pub edges: Vec<RawInput>,
    /// When the pointer last moved over the play (the quit button shows
    /// a moment: `ddi_session::play::quit_shown`).
    pub pointer_at: Option<std::time::Instant>,
    /// Where the quit button was drawn last (logical pixels: middle and
    /// radius), for the presses on it.
    pub quit_at: Option<[f32; 3]>,
    /// Where a stage's attack policy label takes a press (logical
    /// pixels: left, top, right, bottom).
    pub policy_at: Option<[f32; 4]>,
    /// A watched stage's fields a press follows (each with its seat;
    /// none: back to every field), and where one skips a stage the
    /// player is out of to its results (logical pixels: left, top,
    /// right, bottom).
    pub watch_at: Vec<(Option<usize>, [f32; 4])>,
    pub skip_at: Option<[f32; 4]>,
    /// Where the music's volume takes a press (logical pixels;
    /// `ddi_shell::play_volume`), and its edges since the last frame: the
    /// play's view's, never the play's inputs or log.
    pub volume_at: Option<ddi_shell::play_volume::VolumeAt>,
    pub volume_edges: Vec<ddi_shell::play_volume::Edge>,
    /// The touch controls the play was started with
    /// (plan `touch-controls`), whether they show (touch is the
    /// input source), and where the last frame placed them (logical
    /// pixels).
    pub touch_choice: ddi_ui::touch_controls::Choice,
    pub touch_shown: bool,
    pub touch_at: Option<ddi_ui::touch_controls::Controls>,
    /// The pointers holding something on the play (a lane, the quit
    /// button, the policy label, the volume; the shell's pointer ids: the
    /// mouse's, or a finger's), `ddi_shell::play_pointers` as the web's.
    pub pointers: ddi_shell::play_pointers::PlayPointers,
    /// The window was hidden or the sound stopped.
    pub interrupted: bool,
    /// The display or the audio device changed.
    pub device_changed: bool,
    /// `--auto=pad`: edges scheduled on the test pad, `(host time,
    /// control, pressed)`, released into `edges` when due.
    test_pad: Vec<(HostTime, String, bool)>,
    /// The keyboard and the pads are read (between `begin` and
    /// `release`).
    pub reading: bool,
    /// The host time of the frame being judged.
    pub now: HostTime,
}

/// A play's inputs: what the shell put in the [`Feed`].
pub struct DesktopInputs {
    pub feed: Rc<RefCell<Feed>>,
    auto_pad: bool,
}

impl DesktopInputs {
    pub fn new(feed: Rc<RefCell<Feed>>, auto_pad: bool) -> DesktopInputs {
        DesktopInputs { feed, auto_pad }
    }

    fn test_pad() -> ConnectedPad {
        ConnectedPad {
            vendor_product: None,
            id: crate::pads::pad_id(TEST_PAD, None, None),
            index: 99,
            standard: true,
        }
    }
}

impl ddi_session::play::Inputs for DesktopInputs {
    fn begin(
        &mut self,
        _capture: Vec<String>,
        _layout: &Layout,
        _reverse: bool,
        _place: ddi_engine::FieldPlace,
    ) {
        let mut f = self.feed.borrow_mut();
        f.reading = true;
        // Edges from before the start are not the play's.
        f.edges.clear();
    }

    fn poll(&mut self, out: &mut Vec<RawInput>) {
        let mut f = self.feed.borrow_mut();
        let now = f.now;
        // The test pad's edges that are due, at their own times.
        let due: Vec<(HostTime, String, bool)> = {
            let (due, later): (Vec<_>, Vec<_>) =
                f.test_pad.drain(..).partition(|(t, _, _)| t.0 <= now.0);
            f.test_pad = later;
            due
        };
        let pad = DesktopInputs::test_pad();
        for (t, control, pressed) in due {
            f.edges.push(RawInput {
                device: DeviceId::Gamepad(pad.id.clone()),
                control,
                pressed,
                host_time: t,
                slot: pad.index,
            });
        }
        if f.reading {
            out.append(&mut f.edges);
        } else {
            f.edges.clear();
        }
    }

    fn connected_pads(&self) -> Vec<ConnectedPad> {
        let mut pads = crate::input::connected_pads();
        if self.auto_pad {
            pads.push(DesktopInputs::test_pad());
        }
        pads
    }

    /// Nothing to do: the pads' thread reads their events as they come
    /// (`crate::pads`, no polling to speed up), and their edges from
    /// before the play are dropped in [`Self::begin`].
    fn pads_running(&mut self, _fast_poll: Option<bool>) {}

    fn release(&mut self) {
        let mut f = self.feed.borrow_mut();
        f.reading = false;
        f.edges.clear();
    }

    fn interrupted(&self) -> bool {
        self.feed.borrow().interrupted
    }

    fn device_changed(&self) -> bool {
        self.feed.borrow().device_changed
    }

    fn press_test_pad(&mut self, host: HostTime, control: &str, pressed: bool) {
        self.feed
            .borrow_mut()
            .test_pad
            .push((host, control.to_string(), pressed));
    }
}

pub type Session = ddi_session::play::PlaySession<Audio, DesktopInputs>;

/// How a play ended.
pub enum Ended {
    /// Played to its end, or failed and held: its results.
    Finished {
        results: Box<Results>,
        device_changed: bool,
        /// A calibration test's outcome.
        calibration: Option<ddi_session::calibration::Outcome>,
    },
    /// The player quit: the play's results to there, graded QUIT (kept
    /// in `plays` as a quit).
    Aborted { results: Box<Results> },
    /// The window was hidden or the sound stopped.
    Interrupted,
    /// The player restarted (R or `\` held or pressed twice): nothing
    /// kept, the same play to start again at once on its sound
    /// ([`Play::into_restart`]).
    Restart,
    /// A scene of the announcer studio is over.
    SceneOver,
}

/// A play of one chart.
pub struct Play {
    pub request: Request,
    pub loaded: Rc<Loaded>,
    pub session: Session,
    pub feed: Rc<RefCell<Feed>>,
    /// The song offset the notes were shifted by.
    pub played_offset: f64,
    /// The song shifted by it (`None`: by nothing, `loaded`'s).
    shifted: Option<ddi_chart::Song>,
    /// The display's refresh rate as the play started.
    pub refresh_hz: f64,
    /// Sound dropouts before the play, to tell its own.
    xruns_at_start: u64,
    /// The play was kept in the history (at its fail, or its end).
    recorded: bool,
    /// What keeping it said (`None`: not answered yet).
    pub saved: Rc<RefCell<Option<Result<(), String>>>>,
    /// The graphics backend, for the record.
    pub graphics: String,
    /// The play's id once kept (its replay).
    pub play_id: Option<String>,
    /// The start prompt's play options it ran with, over the stored
    /// settings (`ddi_ui::screens::prompt_options`): kept with it.
    pub overrides: ddi_ui::screens::prompt_options::PlayOverrides,
    /// Why the first of the scripts' sounds that did not play did not
    /// (said once, at the play's end: a script may ask for one each beat;
    /// round LG3, code review 4; its count no longer said, as the web's
    /// record never did, round S6C).
    pub sounds_failed: Option<String>,
}

/// A seed for the Shuffle turn.
fn random_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.finish()
}

impl Play {
    /// Starts `loaded`'s chart on `audio` (the music scheduled on its
    /// clock); `devices`: the audio path and display it plays on, whose
    /// offsets it takes (`None`: the defaults).
    pub fn start(
        request: Request,
        loaded: Rc<Loaded>,
        settings: &Settings,
        audio: Audio,
        feed: Rc<RefCell<Feed>>,
        devices: Option<DeviceProfile>,
        refresh_hz: f64,
    ) -> Result<Play, String> {
        Self::start_seeded(
            request,
            loaded,
            settings,
            audio,
            feed,
            devices,
            refresh_hz,
            random_seed(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn start_seeded(
        request: Request,
        loaded: Rc<Loaded>,
        settings: &Settings,
        audio: Audio,
        feed: Rc<RefCell<Feed>>,
        devices: Option<DeviceProfile>,
        refresh_hz: f64,
        seed: u64,
    ) -> Result<Play, String> {
        let mut config = request.session_config(settings, devices, seed);
        let shift = request.song_shift(settings);
        config.ghost = request
            .ghost
            .as_deref()
            .filter(|_| request.purpose().has_ghost())
            .map(|g| {
                g.clone()
                    .for_play(shift)
                    .showing_percent(settings.ddi_percent())
            });
        let song = if let Some(cpu) = &request.cpu {
            if request.replay.is_some()
                || request.calibration.is_some()
                || request.auto_pad
                || request.edited.is_some()
                || request.scene.is_some()
            {
                return Err("CPU cannot run as a replay, calibration or test pad".into());
            }
            let automatic;
            let profile = if let Some(profile) = &cpu.profile {
                profile.as_ref()
            } else {
                automatic = ddi_engine::cpu::Plan::automatic(&loaded.song, request.chart)?;
                &automatic
            };
            // The chart itself at a level, its tap-only copy at a named
            // strength or from a prepared profile.
            let mut projected = profile.check_song_for(
                &loaded.song,
                request.chart,
                ddi_engine::cpu::solo_play(profile, cpu.absolute),
            )?;
            let mut script =
                ddi_engine::cpu::solo_script(profile, cpu.level, cpu.absolute, cpu.seed, cpu.skills)?;
            for p in &mut script {
                p.press += shift;
                p.release += shift;
            }
            // Its seed, transforms and rate as `session_config` set them;
            // no ghost (`Purpose::has_ghost`).
            config.cpu = Some(script);
            projected.shift_notes(shift);
            std::borrow::Cow::Owned(projected)
        } else {
            loaded.song.shifted(shift)
        };
        let xruns_at_start = audio.xruns();
        {
            let mut f = feed.borrow_mut();
            f.touch_choice = settings.touch_choice();
            f.touch_at = None;
            // Nothing held from another play (the web's are made anew
            // with each play's).
            f.pointers = Default::default();
        }
        let inputs = DesktopInputs::new(feed.clone(), request.auto_pad);
        let session = Session::start(
            &song,
            request.chart,
            settings,
            config,
            audio,
            loaded.music.clone(),
            inputs,
        )?;
        let shifted = match song {
            std::borrow::Cow::Owned(s) => Some(s),
            std::borrow::Cow::Borrowed(_) => None,
        };
        Ok(Play {
            request,
            loaded,
            session,
            feed,
            played_offset: shift,
            shifted,
            refresh_hz,
            xruns_at_start,
            recorded: false,
            saved: Rc::default(),
            graphics: String::new(),
            play_id: None,
            overrides: Default::default(),
            sounds_failed: None,
        })
    }

    /// The song as played: shifted by the song offset.
    pub fn song(&self) -> &ddi_chart::Song {
        self.shifted.as_ref().unwrap_or(&self.loaded.song)
    }

    /// Sound dropouts during the play.
    pub fn xruns(&self) -> u64 {
        self.session
            .audio()
            .xruns()
            .saturating_sub(self.xruns_at_start)
    }

    /// Advances to host time `now` (the edges in the feed judged); how
    /// it ended, once it did. A fail or the end is kept in `plays`.
    pub fn tick(&mut self, now: HostTime, plays: Option<&Rc<Plays>>) -> Option<Ended> {
        self.feed.borrow_mut().now = now;
        // The output kept (voices done given back, its latencies read
        // again); opened again (it failed, or the default output
        // changed), its music is gone: the play stops as interrupted.
        if self.session.audio_mut().tick() {
            self.feed.borrow_mut().interrupted = true;
        }
        let (_events, event) = self.session.tick(now);
        if let Some(SessionEvent::Failed { results, facts }) = self.session.take_fail_report() {
            self.record(&results, &facts, plays);
        }
        match event? {
            SessionEvent::Finished {
                results,
                facts,
                device_changed,
                calibration,
            } => {
                self.record(&results, &facts, plays);
                Some(Ended::Finished {
                    results,
                    device_changed,
                    calibration,
                })
            }
            SessionEvent::Failed { results, facts } => {
                self.record(&results, &facts, plays);
                None
            }
            SessionEvent::Aborted { results, facts } => {
                self.record(&results, &facts, plays);
                Some(Ended::Aborted { results })
            }
            SessionEvent::Interrupted => Some(Ended::Interrupted),
            SessionEvent::Restart => Some(Ended::Restart),
            SessionEvent::SceneOver => Some(Ended::SceneOver),
        }
    }

    /// After [`Ended::Restart`]: the play's sound, silent, for the next.
    pub fn into_restart(self) -> Audio {
        self.session.into_restart().0
    }

    /// The play's sound, still saying the results' line, to keep while
    /// they show.
    pub fn into_sound(self) -> Audio {
        self.session.into_sound()
    }

    /// [`Play::into_sound`], with the results' line where it waits for
    /// their grade to land (round AN).
    pub fn into_sound_and_line(self) -> (Audio, Option<ResultsLine>) {
        self.session.into_sound_and_line()
    }

    /// Keeps the play in the history, once.
    fn record(&mut self, results: &Results, facts: &PlayFacts, plays: Option<&Rc<Plays>>) {
        // A calibration test is not a play, nor a replay, nor the
        // editor's playtest (`Purpose::keeps`).
        if std::mem::replace(&mut self.recorded, true) || !self.request.purpose().keeps() {
            return;
        }
        let Some(plays) = plays else {
            return;
        };
        // A fetched song's play is kept as the library's song of the same
        // chart where there is one, else by its own `src:` id; with where
        // its song came from either way (`crate::sources::fetched`).
        let kept = crate::sources::fetched::keeps_as(
            &self.request.song,
            &self.loaded.song,
            self.request.chart,
        );
        let song_id = kept.song;
        // The settings as stored, the prompt's play options over them.
        let mut settings = Settings::load();
        self.overrides.apply(&mut settings);
        // Whole milliseconds, as the web's `Date.now()`.
        let time = crate::clock::epoch_ms().round();
        let played = ddi_session::record::Played {
            song_id: &song_id,
            song: &self.loaded.song,
            chart: self.request.chart,
            settings: &settings,
            stored_settings: ddi_platform::storage::get(
                ddi_platform::storage::Area::Local,
                ddi_ui::state::settings::KEY,
            )
            .and_then(|s| serde_json::from_str(&s).ok())
            .map(|mut v| {
                self.overrides.apply_json(&mut v);
                v
            }),
            devices: self.session.devices.as_ref(),
            refresh_hz: self.refresh_hz,
            graphics: self.graphics.clone(),
            song_offset: self.played_offset,
            autoplay: self.request.auto.then_some(Autoplay {
                pad: self.request.auto_pad,
                bias: self.request.bias,
            }),
            time,
            app_version: env!("CARGO_PKG_VERSION"),
        };
        let Some(mut record) = ddi_session::record::play_record(&played, results, facts) else {
            return;
        };
        record.origin = kept.origin;
        let id = ddi_platform::history::play_id(time, random_seed() as u32);
        self.play_id = Some(id.clone());
        let saved = self.saved.clone();
        let kept = id.clone();
        let r = plays.record_played(id, &record, &facts.log, results, move |r| {
            match &r {
                Ok(()) => ddi_shell::play_log::kept(&kept),
                Err(e) => {
                    ddi_shell::play_log::not_kept(&ddi_session::said::other(e))
                }
            }
            *saved.borrow_mut() = Some(r);
        });
        if let Err(e) = r {
            ddi_shell::play_log::not_kept(&ddi_session::said::other(&e));
            *self.saved.borrow_mut() = Some(Err(e));
        }
    }
}
