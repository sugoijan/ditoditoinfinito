//! One play of one chart (moved from `crates/web/src/play.rs` in
//! plan `desktop` step 7.1): owns the engine `Player`, the audio
//! backend and the bindings, takes the shell's input edges and advances
//! once per frame. What only a shell has (its keyboard, touch lanes and
//! pads, whether the page or the audio was interrupted, a test pad) comes
//! through [`Inputs`]; the audio through `ddi_platform::AudioBackend`.

use ddi_chart::{Layout, Song};
use ddi_engine::autoplay::Press;
use ddi_engine::calibration::rough::{Measured, Rough};
use ddi_engine::frame::Frame;
use ddi_engine::input::{BindingDevice, Bindings, InputEvent, LaneInput};
use ddi_engine::judge::{JudgeEvent, JudgeEventKind};
use ddi_engine::player::{PlayOptions, Player, Results};
use ddi_engine::rules::Ruleset;
use ddi_engine::{ConnectedPad, ControlBindings, FieldPlace, PadBindings};
use ddi_platform::{AudioBackend, DeviceFingerprint, DeviceId, DeviceProfile, HostTime, RawInput};
use ddi_ui::state::achievements::{Origin, OwnStage};
use ddi_ui::state::history::{
    Ghost, GhostDelta, GhostRun, InputDevice, PlayLog, Replay, Replaying, RulesetKey,
};
use ddi_ui::state::settings::Settings;
use ddi_voice_director::Level;

use crate::announcer::battle::{BATTLE_VOICE_V3, Told, VoicePolicy};
use crate::announcer::{Announcer, AnnouncerLog, Ending, Moment, Outlook, SharedVoice, Timing};
use crate::battle::{Battle, BattleMoment, OpponentView, StageOutcome, StageSetup};
use crate::calibration::{self, CalMode, Calibrator, Outcome};
use crate::sounds::EventSounds;
pub use cover::{COVER_DOWN_KEY, COVER_UP_KEY, CoverControl, START_KEYS};
use presses::Presses;

/// Lead time between scheduling the start and the first audio sample, so the
/// buffer source starts exactly on the audio clock. The play's first frame
/// is drawn at song second `−START_LOOKAHEAD`, where the opening still is
/// taken (`ddi_library::backgrounds::PLAY_START`, the one constant).
pub const START_LOOKAHEAD: f64 = -ddi_library::backgrounds::PLAY_START;
/// Music fade after an immediate fail, and the pause before the results.
pub const FAIL_FADE: f64 = 1.2;
/// A change of the audio clock's drift this large in one sample is its
/// jump (`ddi_engine::clock`'s re-anchor, past its 50 ms glitch bound;
/// a filtered step moves it a tenth of that at most).
const CLOCK_JUMP: f64 = 0.04;
/// How long past its boundary a step's line waits at most for the
/// attacks' checkpoint at it to run ([`PlaySession::tell_steps`]):
/// [`ddi_engine::player::JUDGE_LAG`] and a few frames.
const STEP_HOLD: f64 = 0.1;
pub const FAIL_HOLD: f64 = 1.8;
/// Cancel: a second press within [`CANCEL_DOUBLE_TAP`] seconds, or one
/// press held [`CANCEL_HOLD`]; a single tap only shows the hint, for
/// [`CANCEL_HINT`]. The game's one deliberate gesture, whose timings a
/// room's Ready screen shares (`ddi_ui::gesture`).
pub use ddi_ui::gesture::{CANCEL_DOUBLE_TAP, CANCEL_HINT, CANCEL_HOLD};
/// The control the touch lanes' quit button sends.
pub const TOUCH_CANCEL_CONTROL: &str = "cancel";
/// The control a tap or a click on a stage's attack policy label sends
/// (`ddi_shell`'s label by the power bar): it cycles the policy.
pub const TOUCH_POLICY_CONTROL: &str = "policy";
/// The keys that cycle a stage's attack policy (D8; Shift since the
/// maintainer's decision of 2026-11-13, Tab kept), each unless a lane is
/// bound to it: either Shift by physical code, and Tab.
pub use ddi_ui::controller_hints::POLICY_KEYS;

/// How the attack policy is changed during play, as the label beside it
/// says (`ddi_shell::battle_cue::draw_policy`): a key (its code, one of
/// [`POLICY_KEYS`]), or a pad's control (its Back) by its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyKey {
    Key(&'static str),
    Pad(&'static str),
}
/// How long a pad's Back is held in a stage with attacks before its
/// quit's hint and bar show: a shorter press is the policy's (D8), which
/// shows nothing of the quit.
const POLICY_TAP: f64 = 0.25;
/// How long a play's quit button stays after the pointer moved over the
/// play, seconds ([`quit_shown`]).
pub const QUIT_LINGER: f64 = 2.0;

/// Whether a play's quit button shows, on both shells: throughout on a
/// touch screen (`touch`), else for [`QUIT_LINGER`] after the pointer
/// moved over the play (`since_pointer` seconds ago; `None`: it has
/// not). Keys and pads leave it as it is.
pub fn quit_shown(touch: bool, since_pointer: Option<f64>) -> bool {
    touch || since_pointer.is_some_and(|s| s < QUIT_LINGER)
}

/// Seconds over which the music moves to a volume changed during a play
/// ([`PlaySession::set_volume`]): no click, and at once to the ear.
pub const VOLUME_RAMP: f64 = 0.02;

/// Seconds over which the music stops at a work's `endFrame` (a ramp, not
/// a click).
const MUSIC_STOP_FADE: f64 = 0.1;

/// Seconds a work's music fades in over after a `startFrame` start
/// (danoniplus raises the volume by 3/1000 a frame).
const MUSIC_FADE_IN: f64 = 1000.0 / 3.0 / 60.0;

/// Keys that act as the cancel gesture.
pub fn is_cancel_key(code: &str) -> bool {
    code == "Escape" || code == "Backspace"
}

/// What a shell gives a play besides its audio.
pub trait Inputs {
    /// Readies the keyboard (capturing `capture`, the bound keys and the
    /// keys the page would otherwise scroll with) and the touch lanes of
    /// `layout` (drawn reversed or not, at `place` across the screen), as
    /// the play starts.
    fn begin(&mut self, capture: Vec<String>, layout: &Layout, reverse: bool, place: FieldPlace);
    /// The edges since the last call, the keyboard's, then the touch
    /// lanes', then the pads'.
    fn poll(&mut self, out: &mut Vec<RawInput>);
    /// The controllers connected now.
    fn connected_pads(&self) -> Vec<ConnectedPad>;
    /// The play runs (pads polled fast if `fast_poll`, their edges so far
    /// forgotten) or ended (`None`).
    fn pads_running(&mut self, fast_poll: Option<bool>);
    /// The keyboard and the touch lanes are let go (a fail, the end).
    fn release(&mut self);
    /// The audio was interrupted (and, for a shell that does not say
    /// [`Inputs::hidden`], the page hidden).
    fn interrupted(&self) -> bool;
    /// The page or window was hidden during the play. Singleplayer stops
    /// as interrupted for it, as ever; a room's stage plays on unseen
    /// (round P1b, the maintainer's of 2026-11-16: nothing is forfeited
    /// by hiding: the song runs, notes pass and are missed, life falls;
    /// back, the player plays on from where the song is), its shell
    /// ticking it without frames.
    fn hidden(&self) -> bool {
        false
    }
    /// An audio device or the display changed during the play.
    fn device_changed(&self) -> bool;
    /// `auto=pad`: an edge scheduled on the test pad at host time `host`.
    fn press_test_pad(&mut self, host: HostTime, control: &str, pressed: bool);
}

/// Everything about a session that is not the song.
pub struct SessionConfig {
    pub ruleset: Ruleset,
    pub options: PlayOptions,
    pub volume: f32,
    pub auto: bool,
    /// Prepared CPU presses, already bound to the projected chart. Automated,
    /// with human lane input disabled; the usual cancel gesture still works.
    pub cpu: Option<Vec<Press>>,
    /// Converging calibration test, if this session is one.
    pub calibration: Option<CalMode>,
    /// Autoplay presses this many seconds late (negative = early); testing aid.
    pub auto_bias: f64,
    /// Devices the session runs on (selects the offsets).
    pub devices: Option<DeviceProfile>,
    /// Autoplay through a test gamepad (`auto=pad`): presses are scheduled
    /// on it instead of fed to the engine directly.
    pub auto_pad: bool,
    /// The Shuffle turn's seed for this play.
    pub seed: u64,
    /// The field is drawn reversed (the touch lanes follow).
    pub reverse: bool,
    /// Where the field is drawn across the screen (the touch lanes
    /// follow).
    pub place: FieldPlace,
    /// The notes are hidden from the start (the sound-only test).
    pub hide_notes: bool,
    /// A kept play replayed (plan `play-history`, Replays): its
    /// options and rules instead of the settings', its log instead of
    /// live presses; never autoplayed, never reported to the history.
    pub replay: Option<Replaying>,
    /// The chart's best play's score over the song, to show how far
    /// ahead of it the play is (`Settings::ghost`).
    pub ghost: Option<Ghost>,
    /// Song second to start at (the chart editor's playtest from its
    /// cursor): earlier notes are skipped and the music fades in, as
    /// after a work's `startFrame`.
    pub start: Option<f64>,
    /// The announcer's gain (`Settings::voice_volume`;
    /// plan `announcers`).
    pub voice_volume: f32,
    /// How much the announcer says ("Announcer lines", plan
    /// `announcer-revamp`, section 2.24): the player's own, from the
    /// settings (a replay's: its play's, as its record's settings kept
    /// it), never a match rule; a studio's scene is Normal's whatever
    /// this says ([`SessionConfig::announcer_level`]).
    pub announcer_lines: Level,
    /// What the play is handed before it starts (round S5c): what the
    /// history says of the chart, for the results' first clear and new
    /// record, and what the player model says of it (`None`: nothing to
    /// tell them from; never for autoplay or a replay).
    pub outlook: Option<Outlook>,
    /// What the announcer's remarks may be read against (round E5b, the
    /// experimental settings' `announcer.remarks`): the player's choice,
    /// and for a play with an outlook the chart's expectation at their
    /// usual or why there is none, found by the shell as the play begins
    /// ([`crate::announcer::evaluation::Remarks::before`]). Today's bands
    /// wherever the session finds the play is not one it applies to.
    pub remarks: crate::announcer::evaluation::Remarks,
    /// The player's presses corrected from their earlier plays (an
    /// experiment, the experimental settings' `presses.correct`;
    /// `ddi_ui::state::presses`), given by the shell as the play begins
    /// (`Plays::press_corrections`). `None`: the switch is off, the play
    /// as ever. Only a song someone plays for themselves takes it, whatever
    /// a shell gives.
    pub presses: Option<ddi_ui::state::presses::Corrections>,
    /// A quick restart's play (decision 79): the announcer opens it with
    /// `gameplay restart`.
    pub restart: bool,
    /// A play staged for the announcer studio's scenes ([`Staging`]):
    /// autoplayed from part-way with what came before given; never kept.
    pub staging: Option<Staging>,
    /// A multiplayer stage against CPU opponents (`crate::battle`;
    /// plan `multiplayer-prototype-progress`, M3): they are judged
    /// beside the play; its gauge's fail is immediate (out of the stage),
    /// turned off once the player has won it; no turns, removals or rate;
    /// no quick restart; a quit is a forfeit. The solo CPU demonstration
    /// ([`Self::cpu`]) is another thing and is not combined with it.
    pub opponents: Option<StageSetup>,
    /// TESTS ONLY: a stage's ruleset as built here, in place of the match's
    /// (`crate::battle::stage_ruleset`): a gauge of one life, say, so that
    /// CPUs go out. Never set by a shell.
    pub stage_rules: Option<Ruleset>,
    /// A stage an online room plays live ([`Self::opponents`]' `live`;
    /// `crate::battle::live`): its room's client, through which the play
    /// starts at the room's instant, its moments are streamed and the
    /// others' come.
    pub live: Option<crate::battle::live::LiveHandle>,
    /// A room host's chat shown behind the play (`crate::chat`): its
    /// source and the device's choices; nothing of it judged or logged.
    pub chat: Option<crate::chat::ChatConfig>,
    /// TESTS AND TOOLS ONLY (the README's animation,
    /// `crates/desktop/examples/screenshot.rs`): the player's presses and
    /// releases taken from a log instead of the keys, each fed at its
    /// judged second as a replay's are, and judged as the play's own under
    /// its own rules and options (a stage's too: its shocks may be stepped
    /// on): never an autoplay, never a replay. Never set by a shell.
    pub seat: Option<PlayLog>,
    /// The results' line waits for their grade to land (round AN: the
    /// shell's results screen reveals it, `ResultsActions::landed`, then
    /// [`PlaySession::say_results_line`] or [`ResultsLine::say`]); else
    /// it is said as the play ends. Set by a shell for the plays whose
    /// results it shows itself.
    pub results_line_waits: bool,
    /// The song's library id, for the play's records in the log alone
    /// (`records`; plan `logging`, "A play's records"): never
    /// a file's path or a title. Set by a shell.
    pub song_id: Option<String>,
    /// When the play ends (Settings → Gameplay, "Song ending"; round SE,
    /// [`SongEnd`]): the player's choice, from the settings (a replay's:
    /// its play's, as its record's settings kept it; review 5, M3).
    /// `None`: exactly as before the setting, end line included: the
    /// chart editor's playtest, which its shell marks so; a room's stage,
    /// a watched one, calibration and a scene are given none by the
    /// session whatever this says.
    pub song_ending: Option<SongEndChoice>,
}

impl SessionConfig {
    pub fn from_settings(
        settings: &Settings,
        auto: bool,
        devices: Option<DeviceProfile>,
    ) -> SessionConfig {
        SessionConfig {
            ruleset: settings.ruleset(),
            options: settings.play_options(devices.as_ref()),
            volume: settings.volume,
            auto,
            cpu: None,
            calibration: None,
            auto_bias: 0.0,
            devices,
            auto_pad: false,
            seed: 0,
            reverse: settings.reverse,
            place: settings.field_place,
            hide_notes: false,
            replay: None,
            ghost: None,
            start: None,
            voice_volume: settings.voice_volume(),
            announcer_lines: settings.lines(),
            outlook: None,
            remarks: crate::announcer::evaluation::Remarks {
                chosen: settings.announcer_remarks,
                ..Default::default()
            },
            presses: None,
            restart: false,
            staging: None,
            opponents: None,
            stage_rules: None,
            live: None,
            chat: crate::chat::ChatConfig::for_play(settings),
            seat: None,
            results_line_waits: false,
            song_id: None,
            song_ending: Some(SongEndChoice::from_settings(settings)),
        }
    }

    /// The level the announcer speaks at: the player's
    /// ([`SessionConfig::announcer_lines`]), Normal's in a studio's scene
    /// (its lines are the scene's, plan `announcer-revamp`, section 2.24).
    pub fn announcer_level(&self) -> Level {
        match &self.staging {
            Some(s) if s.example.is_some() => Level::Normal,
            _ => self.announcer_lines,
        }
    }

    /// Resolve the exact effective chart before starting audio or reading inputs.
    /// Hosts use this same specification to preload chart accompaniment.
    pub fn player_spec(
        &self,
        song: &Song,
        chart_index: usize,
        settings: &Settings,
    ) -> Result<(Ruleset, PlayOptions), String> {
        let chart = song.charts.get(chart_index).ok_or("chart missing")?;
        song.layout_of(chart).ok_or("layout not playable")?;
        let rules = match (&self.replay, self.calibration, &self.opponents) {
            (Some(r), ..) => r.ruleset.build(chart),
            (None, Some(_), _) => self.ruleset.fresh(),
            // A stage: the match's ruleset, everyone's (D0), never the
            // player's own.
            (None, None, Some(stage)) => self.stage_rules.as_ref().map_or_else(
                || crate::battle::stage_ruleset(&stage.rules),
                Ruleset::fresh,
            ),
            (None, None, None) => settings.ruleset_for(chart),
        };
        let mut options = self.replay.as_ref().map_or(self.options, |r| r.options);
        let mut rules = rules;
        if let Some(stage) = &self.opponents {
            // A stage: out when the gauge empties, unless it plays on
            // failed on the easiest chart (Charts: Adaptive's Play on,
            // room model revision 15); the chart as the CPUs have it, at
            // its own rate.
            rules.fail = if stage.rules.plays_on_failed() {
                ddi_engine::FailPolicy::ImmediateContinue
            } else {
                ddi_engine::FailPolicy::Immediate
            };
            options.transform = Default::default();
            options.clock.rate = 1.0;
        }
        if self.replay.is_none() {
            options.seed = self.seed;
            options.scroll.speed = ddi_engine::scroll::speed_for_chart(
                song,
                chart_index,
                options.scroll.speed,
                settings.speed_source,
            );
        }
        // A stage with attacks: an extreme slow speed raised so that the
        // attacks' warning comes in time (D5; its prompt says so).
        if let Some(stage) = &self.opponents
            && stage.battle.attacks()
            && (!stage.remote() || stage.live.is_some())
            && self.replay.is_none()
            && let Some(speed) = ddi_ui::state::battle_plan::raised_speed(song, chart_index, &options)
        {
            options.scroll.speed = speed;
        }
        Ok((rules, options))
    }

    /// Refused before anything starts: a stage played other than from its
    /// start, live; a solo CPU's play other than on an untransformed 4K
    /// chart at 1× (`layout` the chart's), or with presses it cannot play.
    fn refuse(&self, layout: &Layout) -> Result<(), String> {
        let cpu = self.cpu.is_some();
        if self.opponents.is_some()
            && (cpu
                || self.replay.is_some()
                || self.calibration.is_some()
                || self.staging.is_some()
                || self.start.is_some())
        {
            return Err("a stage is played from its start, live".into());
        }
        if let Some(seat) = &self.seat
            && (self.auto
                || cpu
                || self.replay.is_some()
                || self.calibration.is_some()
                || self.staging.is_some()
                || self.start.is_some()
                || seat.start != 0.0)
        {
            return Err("a seat's log is played alone, from the song's start".into());
        }
        if let Some(script) = &self.cpu {
            if self.replay.is_some()
                || self.calibration.is_some()
                || self.staging.is_some()
                || self.start.is_some()
                || self.auto_pad
                || layout.lanes.len() != 4
                || self.options.transform != Default::default()
                || self.options.clock.rate != 1.0
            {
                return Err("CPU requires an untransformed 4K chart at 1×".into());
            }
            // A tap-only copy's presses (`cpu-play-v0`), or the chart's
            // own (`cpu-play-v1`: holds kept, rolls re-tapped, lifts).
            ddi_engine::cpu::validate_any_script(script)?;
        }
        Ok(())
    }

    /// Calibration test `mode` instead of a song: the plain chart is
    /// measured (its ruleset, no turn, no removed notes, a steady speed);
    /// the sound-only test hides the notes, the arrows-only one is muted.
    pub fn calibrate(&mut self, mode: CalMode) {
        self.ruleset = match mode {
            CalMode::Rough => ddi_engine::rules::presets::rough_calibration(),
            _ => ddi_engine::rules::presets::calibration(),
        };
        self.options.transform = Default::default();
        self.options.appearance = Default::default();
        self.options.cover = Default::default();
        self.options.scroll.scroll_action = Default::default();
        self.hide_notes = mode.hide_notes();
        self.calibration = Some(mode);
        if mode.muted() {
            self.volume = 0.0;
        }
    }

    /// The solo CPU's play (plan `cpu-player`): its own seed,
    /// the chart as it is (no turn or removed notes) at its own rate.
    pub fn for_cpu(&mut self, seed: u64) {
        self.seed = seed;
        self.options.transform = Default::default();
        self.options.clock.rate = 1.;
    }

    /// Replays the kept play `r`: its log on the lanes, its options and
    /// rules, the offsets this device needs ([`Replay::replaying`]).
    /// Never autoplayed.
    pub fn set_replay(&mut self, r: &Replay) {
        self.replay = Some(r.replaying(self.devices.as_ref(), self.options.clock));
    }
}

/// Seconds the notes of song `song_id` are moved later for a play
/// ([`ddi_chart::Song::shift_notes`]): a replay's as it was played, else
/// the song's offset in `settings`; none for a calibration test.
pub fn song_shift(
    settings: &Settings,
    song_id: &str,
    replay: Option<&Replay>,
    calibration: bool,
) -> f64 {
    match replay {
        _ if calibration => 0.0,
        Some(r) => r.record.song_offset,
        None => settings.song_offset(song_id),
    }
}

/// What the field shows of the session beside the chart: the notes hidden
/// (the sound-only test, the end of a calibration), the quit or restart
/// gesture's progress and hint (the one pressed last).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SessionView {
    pub hide_notes: bool,
    pub cancel_progress: f32,
    pub cancel_hint: &'static str,
    /// The gesture shown is the restart's.
    pub restarting: bool,
}

// A gesture made by holding a control or pressing it twice (the quit's,
// the restart's), on the host clock.
use ddi_ui::gesture::HoldOrTwice as Gesture;

/// The play's sound, stopped when the session goes, unless a restart
/// took it back ([`PlaySession::into_restart`]).
struct Sound<A: AudioBackend>(Option<A>);

impl<A: AudioBackend> std::ops::Deref for Sound<A> {
    type Target = A;
    fn deref(&self) -> &A {
        self.0.as_ref().expect("the session's sound")
    }
}

impl<A: AudioBackend> std::ops::DerefMut for Sound<A> {
    fn deref_mut(&mut self) -> &mut A {
        self.0.as_mut().expect("the session's sound")
    }
}

impl<A: AudioBackend> Drop for Sound<A> {
    fn drop(&mut self) {
        if let Some(a) = self.0.as_mut() {
            a.stop_all();
        }
    }
}

/// The shell's inputs, whose fast pad loop stops when the session goes.
struct Running<I: Inputs>(I);

impl<I: Inputs> std::ops::Deref for Running<I> {
    type Target = I;
    fn deref(&self) -> &I {
        &self.0
    }
}

impl<I: Inputs> std::ops::DerefMut for Running<I> {
    fn deref_mut(&mut self) -> &mut I {
        &mut self.0
    }
}

impl<I: Inputs> Drop for Running<I> {
    fn drop(&mut self) {
        self.0.pads_running(None);
    }
}

/// The results' line of a play whose sound outlives it
/// ([`PlaySession::into_sound_and_line`]), waiting for their grade to
/// land: said once on the play's sound; a battle stage's standing's
/// lines after it, as its standings show them.
pub struct ResultsLine<B> {
    announcer: Announcer<B>,
    grades: ddi_engine::rules::GradeTable,
    held: Option<Ending>,
}

impl<B> ResultsLine<B> {
    /// Says it now on `audio` (the play's sound), the grade having
    /// landed at the reveal's end: the lines said (their folders).
    pub fn say<A: AudioBackend<Buffer = B>>(&mut self, audio: &mut A) -> Vec<String> {
        self.say_landed(audio, crate::announcer::Landed::Revealed)
    }

    /// [`ResultsLine::say`], the grade having `landed` so (D3, D4): the
    /// lines said (their folders); nothing a second time. Covered once
    /// it was said (Settings over the results after the landing): what
    /// is said stops.
    pub fn say_landed<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        landed: crate::announcer::Landed,
    ) -> Vec<String> {
        let now = audio.now().context_time;
        let Some(held) = self.held.take() else {
            if landed == crate::announcer::Landed::Covered {
                self.announcer.covered(audio, now);
            }
            return Vec::new();
        };
        let before = self.announcer.trace.next_id();
        self.announcer
            .results_landed(audio, now, &held, &self.grades, landed);
        self.said_since(before)
    }

    /// A battle stage's standing came to a line
    /// ([`Announcer::stage_standing`]): the lines said (their folders).
    pub fn standing<A: AudioBackend<Buffer = B>>(
        &mut self,
        audio: &mut A,
        cue: ddi_ui::screens::results::StandingCue,
        standing: &ddi_ui::screens::results::Standing,
    ) -> Vec<String> {
        let now = audio.now().context_time;
        let before = self.announcer.trace.next_id();
        self.announcer.stage_standing(audio, now, cue, standing);
        self.said_since(before)
    }

    fn said_since(&self, before: usize) -> Vec<String> {
        self.announcer
            .trace
            .since(before)
            .filter_map(|e| e.speaking().map(|s| s.line))
            .collect()
    }
}

pub struct PlaySession<A: AudioBackend, I: Inputs> {
    /// A room host's chat beside the play, advanced on the host's clock
    /// in [`PlaySession::tick`] (`crate::chat`); never judged or logged.
    chat: Option<crate::chat::ChatLayer>,
    /// Round SD: an online room's stage follows the room's chat while it
    /// plays (`crate::chat::Following`), read from the room's client.
    chat_follow: Option<(
        crate::chat::Following,
        std::rc::Rc<std::cell::RefCell<dyn ddi_ui::state::room::LiveRoom>>,
    )>,
    pub player: Player,
    pub layout: Layout,
    /// The ruleset played by, fresh (its windows and gauge for the
    /// results).
    pub rules: Ruleset,
    /// The music's length, seconds.
    pub length: f64,
    pub view: SessionView,
    audio: Sound<A>,
    /// The music, for a restart ([`PlaySession::into_restart`]).
    buffer: A::Buffer,
    /// Music volume the session plays at (0 in the muted calibration).
    volume: f32,
    /// The music's sound, whose gain follows [`PlaySession::set_volume`].
    music: Option<ddi_platform::SoundId>,
    inputs: Running<I>,
    input: LaneInput,
    /// The presses corrected from the player's earlier plays, where they
    /// are (`None`: every edge is judged at its own time).
    presses: Option<Presses>,
    /// Pad controls that act like Escape: `(Gamepad.id, control)`.
    pad_cancel: Vec<(String, String)>,
    /// The device of the last press (what the policy's label names).
    last_device: Option<DeviceId>,
    /// Pads' Start controls, which hide and move the lane covers.
    pad_start: Vec<(String, String)>,
    /// What the edges do to the lane covers.
    cover: CoverControl,
    /// The lane covers' heights to keep in the settings once the play
    /// ends ([`Settings::keep_cover_heights`]): none for a replay or a
    /// calibration.
    keep_cover: bool,
    /// The pads the bindings were resolved with. A pad first seen during
    /// play (browsers reveal a pad only once a button is pressed) makes
    /// the session resolve them again.
    known_pads: Vec<ConnectedPad>,
    /// The controller styles the player chose, for the quit hint.
    styles: std::collections::BTreeMap<String, ddi_ui::controller_hints::Style>,
    /// The saved bindings the play started with.
    controls: ControlBindings,
    held: Vec<bool>,
    raw: Vec<RawInput>,
    /// Autoplay: scripted presses at each note's judged time.
    auto: Option<AutoPlay>,
    cpu: bool,
    aborted: bool,
    last_frame_host: Option<f64>,
    frame_interval: f64,
    /// Host time at which an immediate fail was noticed.
    failed_at: Option<f64>,
    /// Signed error of the last judged tap, seconds.
    pub last_delta: Option<f64>,
    calibration: Option<(CalMode, Calibrator)>,
    /// The rough check's presses ([`CalMode::Rough`]), if this is one.
    rough: Option<Rough>,
    /// The output as the rough check's presses began to count, read once
    /// (within: what the backend said, if anything); never otherwise.
    counted_on: Option<Option<DeviceFingerprint>>,
    /// The quit gesture (Escape, Backspace, a pad's Back, the touch quit
    /// button).
    cancel: Gesture,
    /// The restart gesture (R or `\`; none in a replay or a
    /// calibration), and whether it was made.
    restart: Option<Gesture>,
    restarted: bool,
    pub devices: Option<DeviceProfile>,
    /// The devices whose presses reached a lane.
    played_with: Vec<InputDevice>,
    /// The output latency at the start, and its range over the play,
    /// from samples of a running output only (a stream with no
    /// callbacks yet knows none).
    latency: Option<(f64, f64, f64)>,
    /// The fail's report, until the shell takes it.
    fail_report: Option<SessionEvent>,
    /// A replay: the log's edges, and how many were fed, and its
    /// covers' changes likewise.
    replay: Option<(PlayLog, usize, usize)>,
    /// A seat's log ([`SessionConfig::seat`]): its edges, and how many
    /// were fed.
    seat: Option<(PlayLog, usize)>,
    /// The best play's ghost played beside it, and how far ahead of it
    /// the play was at its last update.
    ghost: Option<GhostRun>,
    ghost_delta: Option<GhostDelta>,
    /// The mine sound and the assist clap (none in calibration).
    sounds: EventSounds<A::Buffer>,
    /// Where the music's song seconds play on the audio clock.
    timing: Timing,
    /// The announcer: its lines over the play and on its results (off in
    /// calibration; silent until the shell hands it a voice).
    announcer: Announcer<A::Buffer>,
    /// The results' line waits for their grade (`SessionConfig::results_line_waits`),
    /// and what it is told from once the play has ended.
    results_line_waits: bool,
    held_line: Option<Ending>,
    /// A staged play's end and restart, song seconds ([`Staging`]).
    scene_until: Option<f64>,
    scene_restart: Option<f64>,
    /// A multiplayer stage's CPU opponents, and its outcome once the play
    /// is over ([`SessionConfig::opponents`]).
    battle: Option<Battle>,
    stage_outcome: Option<StageOutcome>,
    /// The battle's moments as told (`crate::announcer::battle`): said by
    /// the announcer, or shown beside the field where not; whether the
    /// stage's opening has been told yet.
    told: Vec<Told>,
    opening_told: bool,
    /// The local player's attack moments as told (an attack against
    /// them, one of their own): shown in the status line.
    attack_told: Vec<crate::announcer::battle::AttackTold>,
    /// The last frame's host seconds.
    last_host: f64,
    /// A pad's Back down in a stage with attacks, since when (host
    /// seconds): released soon, it cycles the attack policy (D8); held,
    /// it quits.
    policy_pad: Option<f64>,
    /// The stage is watched ([`watch`]): by a spectator from its start, by
    /// a player from when they are out of it (their life gone, or left).
    watch: Option<watch::Watch>,
    /// The session's event was given: the song goes on for nothing more.
    over: bool,
    /// The player's steps whose decision was followed (the autoplayer's
    /// presses, the claps, the announcer told its line is due).
    steps_seen: usize,
    /// The player's steps told so far, each at its boundary (when the new
    /// chart's notes begin): its line said or not, the status line's cue
    /// where it was not.
    steps_told: Vec<StepTold>,
    /// Battle moments told whose line waits to be said: where each was
    /// told, and its entry in the announcer's trace (round S2a: a line
    /// may wait, then be said or dropped).
    told_waiting: Vec<(ToldAt, usize)>,
    /// What the play's records in the log say of it (`records`): the
    /// song's library id, the chart, the host second it started at, and
    /// how often the audio clock jumped since.
    song_id: Option<String>,
    chart_index: usize,
    started_host: f64,
    clock_jumps: u32,
    /// The play held open past the player's finish to its end moment
    /// ("Song ending": a fade, or When the music ends; round SE): `None`
    /// where it ends as ever.
    song_end: Option<SongEnd>,
}

/// A step of the local player's as the play told it (`battle-voice-v1`):
/// at its boundary, its line (`battle step up` or `battle step down`)
/// said or not, shown in the status line where it was not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StepTold {
    /// The rung stepped to (0 the stage's chart).
    pub rung: u8,
    pub up: bool,
    /// A step down that closed the rung it left (told as staying).
    pub closes: bool,
    /// The line said for it, if one was.
    pub said: Option<ddi_library::announcer::Line>,
    /// The host second it was told at.
    pub at: f64,
}

/// Where a battle moment whose line waits was told
/// ([`PlaySession::settle_told`]): in the battle's moments, the attack
/// moments, or the steps (in the battle's moments too).
#[derive(Clone, Copy, Debug)]
enum ToldAt {
    Battle(usize),
    Attack(usize),
    Step(usize, usize),
}

/// How a play ended ([`PlaySession::ended`]): left (a quit, a watcher
/// leaving), finished before its chart's end (out of life, a watch
/// over), or played to its end (a calibration's with its outcome).
#[derive(Clone, Copy)]
enum Ended {
    Aborted,
    Finished,
    Played,
}

/// Which cue a simulated player follows. In calibration it plays as a
/// human would: a human reacts to what they hear or see, not to the judged
/// timeline, so corrections to the offsets must change when the autoplayer
/// presses the way they change a human's timing. In play it watches the
/// chart for the player, so it presses on the judged timeline: following
/// the heard audio, a calibrated offset moved every press by its whole
/// amount (at 100 ms, a hard chart fails on Greats and misses).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cue {
    /// The judged timeline.
    Judged,
    /// The physical audio: judged time plus the audio offset.
    Audio,
    /// The drawn arrows: judged time plus the visual offset.
    Visual,
}

struct AutoPlay {
    /// Sorted by press time.
    events: Vec<Press>,
    /// The bias its script was made with (a step down's new chart is
    /// scripted with it too).
    bias: f64,
    next: usize,
    pending_release: Vec<(f64, u8)>,
    cue: Cue,
    /// `auto=pad`: the pad control per lane that the test pad presses.
    via_pad: Option<Vec<Option<String>>>,
}

/// How far ahead `auto=pad` schedules presses on the test pad, seconds: a
/// few frames, and no more, because the song-to-host conversion uses the
/// clock as it is now and later clock corrections would shift the edge.
const AUTO_PAD_LOOKAHEAD: f64 = 0.05;

/// What the play history keeps of a play beyond its results.
#[derive(Clone, Debug)]
pub struct PlayFacts {
    /// Every press and release as judged.
    pub log: PlayLog,
    /// The options as played (the seed and the speed included).
    pub options: PlayOptions,
    pub ruleset: RulesetKey,
    /// The devices whose presses reached a lane.
    pub inputs: Vec<InputDevice>,
    /// The output latency as the play started, and its range over the
    /// play, seconds.
    pub output_latency: f64,
    pub latency_min: f64,
    pub latency_max: f64,
    pub sample_rate: f64,
    /// What its announcer saw and said, its announcer log (plan
    /// `announcer-revamp`, section 2.22): none where it spoke with no
    /// voice a play's own made (the announcer off).
    pub announcer: Option<crate::announcer::AnnouncerLog>,
    /// What its announcer's remarks were read against, where another
    /// rule than today's was chosen (round E5b): none under today's.
    pub remarks: Option<ddi_ui::state::history::KeptRemarks>,
    /// How its presses were timed, where they were corrected from the
    /// earlier plays (none where the experiment is off).
    pub presses: Vec<ddi_ui::state::history::KeptPress>,
}

pub enum SessionEvent {
    Finished {
        results: Box<Results>,
        facts: Box<PlayFacts>,
        calibration: Option<Outcome>,
        /// An audio device or the display changed during the play.
        device_changed: bool,
    },
    /// The play failed (immediate fail): its results are final, the
    /// session goes on to show it (`Finished` follows after the hold,
    /// unless a quit or an interruption comes first). The history keeps
    /// the play now.
    Failed {
        results: Box<Results>,
        facts: Box<PlayFacts>,
    },
    /// The player quit: the play judged to the quit, the notes left
    /// unjudged, its results graded QUIT (`Results::quit`; a quit in a
    /// fail's hold keeps the fail's) and its facts, which the history
    /// keeps as a quit (a calibration's or a replay's are not kept).
    Aborted {
        results: Box<Results>,
        facts: Box<PlayFacts>,
    },
    /// The page was hidden or the audio suspended mid-play.
    Interrupted,
    /// The player restarted: nothing kept, the same play to start again
    /// at once on the same sound and music ([`PlaySession::into_restart`]).
    Restart,
    /// A staged play's scene is over ([`Staging::until`]): nothing kept,
    /// the shell goes back to where it came from.
    SceneOver,
}

impl<A: AudioBackend, I: Inputs> PlaySession<A, I> {
    /// The audio backend.
    pub fn audio(&self) -> &A {
        &self.audio
    }

    /// The audio, to keep (a shell's housekeeping between frames).
    pub fn audio_mut(&mut self) -> &mut A {
        &mut self.audio
    }

    /// The shell's inputs.
    pub fn inputs(&self) -> &I {
        &self.inputs
    }

    /// After [`SessionEvent::Restart`]: the sound, silent and at full
    /// volume again (after a fail's fade, a work's fade out), and the
    /// music, for the next play's [`PlaySession::start`].
    pub fn into_restart(mut self) -> (A, A::Buffer) {
        let mut audio = self.audio.0.take().expect("the session's sound");
        audio.stop_all();
        audio.master_ramp(None, 1.0, None, 0.0);
        (audio, self.buffer)
    }

    /// The music's volume.
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// The music's sound (its gain is what [`PlaySession::set_volume`]
    /// moves; the shells' debug state reads it).
    pub fn music_sound(&self) -> Option<ddi_platform::SoundId> {
        self.music
    }

    /// Whether the music's volume may change during this play (the play's
    /// own control, `ddi_shell::play_volume`): not in calibration, whose
    /// click track is left as it is.
    pub fn volume_adjustable(&self) -> bool {
        self.calibration.is_none()
    }

    /// The music's volume changed during the play (the setting the
    /// player moved with the play's control): the music moves to it over
    /// [`VOLUME_RAMP`] without a click, the claps, mine sounds, scripts'
    /// sounds and the announcer's next lines (its share of the music's,
    /// `Settings::voice_volume`) play at it. Presentation only: the audio
    /// clock, the judging and the play's log never hear of it.
    pub fn set_volume(&mut self, volume: f32, voice_share: f32) {
        let volume = volume.clamp(0.0, 1.0);
        if !self.volume_adjustable() || volume == self.volume {
            return;
        }
        self.volume = volume;
        if let Some(id) = self.music {
            self.audio.set_volume(id, volume, VOLUME_RAMP);
        }
        self.sounds.set_volume(volume);
        self.announcer.set_volume(volume * voice_share);
    }

    /// Plays `buffer` now on the play's sound, at the music's volume (a
    /// song's scripts' sounds).
    pub fn play_now(&mut self, buffer: &A::Buffer) -> Result<ddi_platform::SoundId, A::Error> {
        let at = self.audio.now().context_time;
        self.audio.play(buffer, at, 0.0, self.volume)
    }

    /// The claps scheduled and the mine sounds played so far.
    pub fn event_sounds(&self) -> (u32, u32) {
        (self.sounds.claps, self.sounds.mines)
    }

    /// The announcer's sounds, decoded as the shell goes
    /// (`crate::announcer::wanted`): it speaks those there when each line
    /// is due.
    pub fn set_voice(&mut self, voice: SharedVoice<A::Buffer>) {
        self.announcer.set_voice(voice);
    }

    /// What the announcer's remarks are read against, decided as the
    /// play began (round E5b).
    pub fn announcer_remarks(&self) -> &crate::announcer::evaluation::Decided {
        self.announcer.remarks()
    }

    /// What the announcer's lines come of, in a word
    /// ([`Announcer::how_told`]): a play's log kept, a replay's stored
    /// lines said again, its stored moments told again, or worked out (a
    /// replay without a log that tells it too).
    pub fn announcer_told(&self) -> &'static str {
        match self.announcer.how_told() {
            "live" if self.replaying() => "worked out",
            told => told,
        }
    }

    /// The song second heard at second `t` of the audio clock (the
    /// announcer's lines' starts, in song time).
    pub fn song_second_at(&self, t: f64) -> f64 {
        self.timing.song_at(t)
    }

    /// What the announcer did: its trace, and what it says now
    /// ([`crate::announcer::trace`]).
    pub fn announcer_trace(&self) -> &crate::announcer::Trace {
        &self.announcer.trace
    }

    /// The sound, still playing what it plays (the results' line), for
    /// the shell to keep while the results show; dropped, it stops.
    pub fn into_sound(mut self) -> A {
        self.audio.0.take().expect("the session's sound")
    }

    /// Builds the session and schedules the start on the audio clock.
    pub fn start(
        song: &Song,
        chart_index: usize,
        settings: &Settings,
        mut config: SessionConfig,
        mut audio: A,
        buffer: A::Buffer,
        mut inputs: I,
    ) -> Result<PlaySession<A, I>, String>
    where
        A::Error: std::fmt::Display,
    {
        let chart = song
            .charts
            .get(chart_index)
            .ok_or_else(|| format!("chart {chart_index} missing"))?;
        let layout = song
            .layout_of(chart)
            .ok_or_else(|| format!("layout {} not playable", chart.layout))?;
        // Calibration keeps its own ruleset; songs follow the ruleset mode;
        // a replay plays by the rules it was played by.
        let (mut ruleset, options) = config.player_spec(song, chart_index, settings)?;
        let cpu = config.cpu.is_some();
        config.refuse(&layout)?;
        if cpu {
            // A CPU demonstration completes the song even if its gauge empties.
            // Timing windows, note matching, scoring and the gauge stay unchanged.
            ruleset.fail = ddi_engine::FailPolicy::Off;
        }
        let staging = config.staging.clone().filter(|_| config.replay.is_none());
        // A watched stage: nothing of the session's own player is played
        // or judged (its clock alone runs), nor autoplayed.
        let spectating = config.opponents.as_ref().is_some_and(|s| s.watching);
        let auto_play =
            (config.auto || cpu || staging.is_some()) && config.replay.is_none() && !spectating;
        let rules = ruleset.fresh();
        let duration = audio.duration(&buffer);
        // Any key for the one lane (calibration by ear): judged there, shown
        // where pressed.
        let any_key = config.calibration.is_some_and(|m| m.any_key());
        let any_lane = any_key.then_some(calibration::AUDIO_LANE);
        let rough = (config.calibration == Some(CalMode::Rough)).then(|| {
            let notes = &song.charts[chart_index].notes;
            Rough::new(
                notes
                    .iter()
                    .map(|n| song.timing.seconds_at(n.tick))
                    .collect(),
            )
        });
        let connected = inputs.connected_pads();
        let controls = settings.controls.clone();
        let bindings = play_bindings(&controls, &layout, &connected);
        // The rough check hears every key and button.
        let mut input = LaneInput::new(bindings.clone());
        input.unbound = any_lane.filter(|_| rough.is_some());
        let known_pads = connected.clone();
        let (pad_cancel, pad_start) = pad_controls(&controls, &connected);
        let via_pad = (auto_play && config.auto_pad).then(|| {
            (0..layout.lanes.len() as u8)
                .map(|lane| {
                    bindings
                        .controls_of(lane)
                        .find(|(d, _)| matches!(d, BindingDevice::Gamepad(_)))
                        .map(|(_, c)| c.to_string())
                })
                .collect()
        });
        let mut capture: Vec<String> = bindings
            .bindings
            .iter()
            .map(|b| b.control.clone())
            .collect();
        capture.extend(
            [
                "ArrowLeft",
                "ArrowRight",
                "ArrowUp",
                "ArrowDown",
                "Space",
                "Backspace",
                COVER_UP_KEY,
                COVER_DOWN_KEY,
            ]
            .iter()
            .map(|s| s.to_string()),
        );
        // A stage with attacks: Shift and Tab cycle the policy, never
        // the page's focus.
        if config
            .opponents
            .as_ref()
            .is_some_and(|s| {
                (s.battle.attacks() || s.watching) && (!s.remote() || s.live.is_some())
            })
        {
            capture.extend(POLICY_KEYS.iter().map(|k| k.to_string()));
        }
        inputs.begin(capture, &layout, config.reverse, config.place);

        // Corrected presses are for a song someone plays for themselves.
        let corrections = config
            .presses
            .filter(|_| records::purpose(&config, staging.is_some(), spectating, cpu) == "play");

        // The chart ahead, for the announcer's spacing (round S2d): a play
        // of one's own with an announcer (not a stage, calibration, a
        // studio's scene or a watched stage; a play staged for a test,
        // with no example, is one's own).
        let ahead = (settings.voice().is_some()
            && config.opponents.is_none()
            && config.calibration.is_none()
            && staging.as_ref().is_none_or(|s| s.example.is_none()))
        .then(|| {
            crate::announcer::ahead::Ahead::of(
                song,
                chart_index,
                &ruleset,
                &options,
                crate::announcer::rules_at(config.announcer_level()),
            )
        });
        let mut player = Player::new(song, chart_index, ruleset, options);
        // A stage whose zero life steps down: its ladder, the player's
        // rungs (a watcher has none of its own to play).
        let ladder = config
            .opponents
            .as_ref()
            .map_or_else(Vec::new, |s| crate::battle::stage_ladder(song, chart_index, s));
        if !spectating {
            for r in &ladder {
                if r.up {
                    player.add_rung_up(song, r.chart)?;
                } else {
                    player.add_rung(song, r.chart)?;
                }
            }
            // Their own chart under Adaptive (room model revision 23):
            // the one the room has for them now that the start is locked
            // (an online stage's), else the order's.
            if let Some(stage) = config.opponents.as_mut() {
                if let Some(h) = config.live.as_ref().filter(|_| stage.live.is_some()) {
                    stage.start = h.room.borrow().start_of(stage.stage, stage.me);
                }
                let rung = crate::battle::start_rung(song, chart_index, &ladder, stage.start.as_ref());
                player.start_on(rung)?;
            }
        }
        player.set_autoplay(auto_play);
        // A replay of an autoplayed record is graded as the play was.
        if config.replay.as_ref().is_some_and(|r| r.autoplayed) {
            player.set_bot(true);
        }
        // A locked lane keeps its mine's effect up, unless motion is
        // reduced (the hit's one effect then).
        player.set_lock_effect(!settings.reduced_motion.in_effect());
        player.judge_all_in(any_lane);
        // The autoplayer presses the transformed chart's lanes (a staged
        // play's as its touches say).
        let mut presses = config.cpu.take().unwrap_or_else(|| {
            ddi_engine::autoplay::script(player.judge().notes(), config.auto_bias)
        });
        if let Some(s) = &staging {
            presses = staging::touched(presses, &s.touches);
        }
        let auto = auto_play.then(|| AutoPlay {
            bias: config.auto_bias,
            events: presses.clone(),
            next: 0,
            pending_release: Vec::new(),
            cue: match config.calibration {
                None => Cue::Judged,
                Some(m) if m.muted() => Cue::Visual,
                Some(_) => Cue::Audio,
            },
            via_pad,
        });
        let sample = audio.now();
        let latency = audio.running().then_some((
            sample.output_latency,
            sample.output_latency,
            sample.output_latency,
        ));
        player.clock_sample(sample);
        // Reserve enough lead-in for the CPU's earliest press, including early
        // errors at the first note. The audio still begins at song time zero.
        if cpu
            && auto
                .as_ref()
                .is_some_and(|a| a.events.iter().any(|p| p.release > player.song_end_time()))
        {
            return Err("CPU motor queue extends past the chart's end; this chart is outside the prototype limits".into());
        }
        let cpu_lead = if cpu {
            auto.as_ref()
                .and_then(|a| a.events.first())
                .map_or(0., |p| {
                    (-p.press - config.options.clock.audio_offset).max(0.)
                })
        } else {
            0.
        };
        // A stage an online room plays live: song time zero heard at the
        // room's instant (`crate::battle::live::live_start`), joined late
        // where this device could not make it, not at all past the late
        // join (a forfeit, watched).
        let live_start = match (&config.live, &config.opponents) {
            (Some(h), Some(stage)) if stage.live.is_some() => {
                // On the room's client's clock as of now (nothing may have
                // ticked it since its screen went: an audience's seat
                // between its page and this play).
                h.room.borrow_mut().tick((h.wall_ms)());
                let zero_in = h.room.borrow().song_zero_in(stage.stage);
                let rules = h.room.borrow().live_rules();
                zero_in.map(|zero_in| {
                    crate::battle::live::live_start(zero_in, sample.output_latency, &rules)
                })
            }
            _ => None,
        };
        let start_ctx = match live_start {
            // The context time its first second is heard at.
            Some(l) => sample.context_time + l.start + l.from,
            None => sample.context_time + START_LOOKAHEAD + cpu_lead,
        };
        // A work may start part-way into its music (`startFrame`) and end
        // or fade out before the music does.
        let danoni = chart
            .danoni
            .as_ref()
            .filter(|_| config.calibration.is_none());
        let song_offset = match (&config.replay, &staging) {
            _ if live_start.is_some() => live_start.map_or(0.0, |l| l.from),
            // Where the play started.
            (Some(r), _) => r.log.start,
            (None, Some(s)) => Some(s.from)
                .filter(|s| s.is_finite() && *s > 0.0 && *s < duration)
                .unwrap_or(0.0),
            (None, None) => config
                .start
                .or_else(|| danoni.and_then(|d| d.start))
                .filter(|s| s.is_finite() && *s > 0.0 && *s < duration)
                .unwrap_or(0.0),
        };
        let music_end = danoni.and_then(|d| {
            let stop = d.end.map(|at| (at, MUSIC_STOP_FADE));
            [stop, d.fade]
                .into_iter()
                .flatten()
                .filter(|(at, len)| at.is_finite() && len.is_finite())
                .min_by(|a, b| a.0.total_cmp(&b.0))
        });
        // After a `startFrame` the music joins in a little later and fades
        // in (danoniplus). Fades run on the audio clock, so what is heard
        // follows the music exactly.
        let music_offset = danoni
            .and_then(|d| d.music_start)
            .filter(|m| m.is_finite() && *m >= song_offset && *m < duration)
            .unwrap_or(song_offset);
        let music_ctx = start_ctx + (music_offset - song_offset);
        let music = audio
            .play(&buffer, music_ctx, music_offset, config.volume)
            .map_err(|e| e.to_string())?;
        if song_offset > 0.0 {
            audio.master_ramp(Some(0.0), 1.0, Some(music_ctx), MUSIC_FADE_IN);
        }
        if let Some((at, fade)) = music_end.filter(|(at, _)| *at > music_offset) {
            audio.master_ramp(Some(1.0), 0.0, Some(music_ctx + (at - music_offset)), fade);
        }
        // A staged play: the notes before its start judged at once as
        // the autoplayer presses them, the presses from it on its own (a
        // hold pressed before it let go on time).
        let mut auto = auto;
        match (&staging, auto.as_mut()) {
            (Some(s), Some(a)) => {
                let mut past = ddi_engine::autoplay::edges(presses.iter().copied());
                ddi_engine::autoplay::sort_edges(&mut past);
                player.start_staged(start_ctx, song_offset, &past, s.combo);
                a.next = a.events.partition_point(|p| p.press < song_offset);
                a.pending_release = a.events[..a.next]
                    .iter()
                    .filter(|p| p.release >= song_offset)
                    .map(|p| (p.release, p.lane))
                    .collect();
            }
            // A late join: the notes it missed judged as misses.
            _ if live_start.is_some_and(|l| l.from > 0.0) => {
                player.start_staged(start_ctx, song_offset, &[], 0)
            }
            _ => player.start(start_ctx, song_offset),
        }
        // The chat under the room's ceiling in a room's stage (C1): none
        // where the room shows none. Before the stage's setup is taken.
        let device_chat = config.chat.take();
        // Round SD: an online room's stage follows its room's chat as it
        // plays (the device's option on; never outside a room).
        let chat_follow = match (&device_chat, &config.live, &config.opponents) {
            (Some(device), Some(live), Some(stage)) => Some((
                crate::chat::Following::new(device.clone(), stage.chat.as_ref()),
                live.room.clone(),
            )),
            _ => None,
        };
        let chat = device_chat.and_then(|c| c.under_room(config.opponents.as_ref()));
        let (battle, late_watch) = stage_battle(
            &mut config,
            &mut player,
            song,
            chart_index,
            song_offset,
            &ladder,
            live_start,
        )?;
        let timing = Timing {
            start: start_ctx,
            offset: song_offset,
            rate: player.clock().options().rate,
        };
        // How the play ends, where the player's choice holds (round SE):
        // never a stage's, a watched one's, a calibration's or a staged
        // scene's (nor a playtest's, which its shell gives none).
        let song_end = config
            .song_ending
            .filter(|_| {
                battle.is_none()
                    && !spectating
                    && staging.is_none()
                    && config.calibration.is_none()
            })
            .and_then(|choice| {
                let chart_end = player.judge().last_end_seconds().unwrap_or(song_offset);
                // A work's own end or fade's end, where the music has it
                // first.
                let work_end = music_end
                    .filter(|(at, _)| *at > music_offset)
                    .map(|(at, fade)| at + fade);
                let music_ends = work_end.map_or(duration, |w| w.min(duration));
                SongEnd::new(choice, chart_end, music_ends)
            });
        // The end line is expected at the end moment, where the play is
        // held open to it.
        let ahead = match (ahead, &song_end) {
            (Some(a), Some(s)) => Some(a.ending(s.end_song())),
            (a, _) => a,
        };
        // A kept play's announcer log, where it tells this replay (plan
        // `announcer-revamp`, section 2.22).
        let told = config
            .replay
            .as_ref()
            .and_then(|r| r.told(song, chart_index))
            .and_then(AnnouncerLog::read);
        let announcer = announcer_for(
            &config,
            timing,
            &player,
            battle.as_ref(),
            staging.as_ref(),
            auto_play,
            told,
            ahead,
        );
        // Nothing may cue the player in calibration; a watcher has no notes
        // of their own to clap or step on.
        let sounds = if config.calibration.is_some() || spectating {
            EventSounds::none()
        } else {
            EventSounds::new(
                &audio,
                settings.assist_clap,
                settings.mine_sound,
                config.volume,
                player.judge().notes(),
                song_offset,
            )
        };
        // The play's start in the log (round LP): what the timing model
        // reads of the devices, never their names.
        let clock = *player.clock().options();
        let calibrated =
            |p: Option<&ddi_ui::state::settings::OffsetProfile>| p.is_some_and(|p| p.calibrated);
        records::started(&records::Start {
            song: config.song_id.as_deref().map(ddi_ui::said::song),
            chart: chart_index,
            layout: &layout.id,
            ruleset: &rules.key().id,
            purpose: records::purpose(&config, staging.is_some(), spectating, cpu),
            restart: config.restart,
            rate: clock.rate,
            sample_rate: audio.sample_rate(),
            running: latency.is_some(),
            latency: sample.output_latency,
            audio_offset: clock.audio_offset,
            visual_offset: clock.visual_offset,
            audio_calibrated: config
                .devices
                .as_ref()
                .map(|d| calibrated(settings.audio_profile(&d.audio.id))),
            display_calibrated: config
                .devices
                .as_ref()
                .map(|d| calibrated(settings.display_profile(&d.display.id))),
            pads: connected.len(),
            from: song_offset,
            length: duration,
        });
        // After the last fallible step: only a session (whose drop turns it
        // off again) may run the fast loop.
        inputs.pads_running(Some(settings.fast_pad_poll));
        let lanes = layout.lanes.len();
        Ok(PlaySession {
            chat: chat.map(crate::chat::ChatLayer::new),
            chat_follow,
            volume: config.volume,
            music: Some(music),
            player,
            layout,
            rules,
            length: duration,
            view: SessionView {
                hide_notes: config.hide_notes,
                cancel_progress: 0.0,
                cancel_hint: "",
                restarting: false,
            },
            audio: Sound(Some(audio)),
            buffer,
            inputs: Running(inputs),
            input,
            presses: corrections.map(|by| Presses::new(by, lanes)),
            pad_cancel,
            last_device: None,
            pad_start,
            cover: CoverControl::new(config.reverse),
            keep_cover: config.replay.is_none() && config.calibration.is_none(),
            known_pads,
            styles: settings.controller_styles.clone(),
            controls,
            held: vec![false; lanes],
            raw: Vec::new(),
            auto,
            cpu,
            aborted: false,
            last_frame_host: None,
            frame_interval: 1.0 / 60.0,
            failed_at: None,
            last_delta: None,
            calibration: config.calibration.map(|m| (m, Calibrator::default())),
            rough,
            counted_on: None,
            cancel: Gesture::default(),
            restart: (config.replay.is_none() && config.calibration.is_none() && battle.is_none())
                .then(Gesture::default),
            restarted: false,
            devices: config.devices,
            played_with: Vec::new(),
            latency,
            fail_report: None,
            replay: config.replay.map(|r| (r.log, 0, 0)),
            seat: config.seat.map(|log| (log, 0)),
            ghost: config.ghost.as_ref().filter(|_| !spectating).map(Ghost::run),
            ghost_delta: None,
            sounds,
            timing,
            announcer,
            results_line_waits: config.results_line_waits,
            held_line: None,
            scene_until: staging.as_ref().and_then(|s| s.until),
            scene_restart: staging.as_ref().and_then(|s| s.restart),
            battle,
            stage_outcome: None,
            told: Vec::new(),
            opening_told: false,
            last_host: 0.0,
            attack_told: Vec::new(),
            policy_pad: None,
            // The watching begins with the first frame's host time.
            watch: if spectating {
                Some(watch::Watch::new(Watching::Spectator, f64::NAN))
            } else {
                // Past a live stage's late join (round AC): as a
                // spectator, its forfeit the room's to rank as before.
                late_watch.then(|| watch::Watch::new(Watching::Late, f64::NAN))
            },
            over: false,
            steps_seen: 0,
            steps_told: Vec::new(),
            told_waiting: Vec::new(),
            song_id: config.song_id,
            chart_index,
            started_host: sample.host_time.0,
            clock_jumps: 0,
            song_end,
        })
    }

    /// Feeds a hit to the calibrator and applies any correction it asks for.
    fn calibrate_hit(&mut self, delta: f64) {
        let Some((mode, cal)) = self.calibration.as_mut().filter(|_| self.rough.is_none()) else {
            return;
        };
        if let Some(step) = cal.record(delta) {
            let mut opts = *self.player.clock().options();
            match mode {
                CalMode::Combined | CalMode::Audio | CalMode::Rough => opts.audio_offset += step,
                CalMode::Visual => opts.visual_offset += step,
            }
            self.player.set_clock_options(opts);
        }
    }

    /// What the rough check measured so far, where this is one.
    pub fn rough(&self) -> Option<Measured> {
        self.rough.as_ref().map(Rough::measure)
    }

    /// The output the rough check was on as its presses began to count
    /// ([`Rough::counts`]); `None` before that, in any other play, and
    /// where the backend could not say.
    pub fn counted_on(&self) -> Option<&DeviceFingerprint> {
        self.counted_on.as_ref()?.as_ref()
    }

    pub fn calibration_outcome(&self) -> Option<Outcome> {
        let (_, cal) = self.calibration.as_ref().filter(|_| self.rough.is_none())?;
        let t = self.player.tally();
        Some(cal.outcome(t.taps[0], t.taps[5]))
    }

    /// [`ddi_engine::calibration::stop_early`] on what
    /// [`Self::calibration_outcome`] counts, without working out the
    /// residuals every frame; the rough check stops only where nobody
    /// presses at all.
    fn calibration_stops_early(&self) -> bool {
        if let Some(rough) = &self.rough {
            let now = self.last_frame_host.unwrap_or_default();
            return rough.silent(self.player.judge_time(HostTime(now)));
        }
        self.calibration.is_some() && {
            let t = self.player.tally();
            ddi_engine::calibration::stop_early(t.taps[0], t.taps[5])
        }
    }

    /// Advance to the current host time. Returns judge events for effects,
    /// and the play's end once, as it ends. Past it (round FD) a tick does
    /// nothing and gives nothing: the end's event was given, its results
    /// announced and its facts kept once; neither shell ticks a session
    /// past its event (the web's view stops stepping it, desktop leaves
    /// the play), so nothing is lost by it.
    pub fn tick(&mut self, host_now: HostTime) -> (Vec<JudgeEvent>, Option<SessionEvent>) {
        if self.over {
            return (Vec::new(), None);
        }
        // Round SD: the room's chat as it is now (the host may change it
        // while the stage plays), then the chat on the host's clock,
        // beside the play and apart from it.
        if let Some((follow, room)) = self.chat_follow.as_mut() {
            let now = room.try_borrow().ok().and_then(|r| r.room_chat());
            if let Some(now) = now {
                follow.follow(&mut self.chat, now.as_ref());
            }
        }
        if let Some(c) = self.chat.as_mut() {
            c.advance(host_now.0);
        }
        let mut events = Vec::new();
        let mut frame_dt = 0.0;
        if let Some(last) = self.last_frame_host {
            let dt = host_now.0 - last;
            if dt > 0.0 && dt < 0.25 {
                self.frame_interval = self.frame_interval * 0.9 + dt * 0.1;
                frame_dt = dt;
            }
        }
        self.last_frame_host = Some(host_now.0);
        self.player.set_frame_interval(self.frame_interval);

        let sample = self.audio.now();
        // (Held open past the player's finish, round SE: the play's facts
        // as it finished, whatever the setting.)
        if self.audio.running() && !self.outro() {
            let l = sample.output_latency;
            let (_, lo, hi) = self.latency.get_or_insert((l, l, l));
            *lo = lo.min(l);
            *hi = hi.max(l);
        }
        // A jump of the audio clock (re-anchored: the sound stalled or
        // skipped), counted for the play's end in the log.
        let drift = self.player.clock().drift();
        self.player.clock_sample(sample);
        if let (Some(before), Some(after)) = (drift, self.player.clock().drift())
            && (after - before).abs() > CLOCK_JUMP
        {
            self.clock_jumps += 1;
        }
        // Right after the clock took the output's latency as it is now, so
        // that both are of the same report.
        if let Some(rough) = self.rough.as_ref().filter(|_| self.counted_on.is_none())
            && rough.counts(self.player.judge_time(host_now))
        {
            self.counted_on = Some(self.audio.fingerprint());
        }

        self.raw.clear();
        self.inputs.poll(&mut self.raw);
        // Sources are drained one after the other; the engine wants each
        // lane's edges in time order.
        self.raw
            .sort_by(|a, b| a.host_time.0.total_cmp(&b.host_time.0));
        // Pad edges are stamped when polled, which can be after this frame's
        // timestamp; judge up to the latest edge so a press is never ahead
        // of the judged time (a mine in between would count as stepped on).
        let judge_now = self
            .raw
            .iter()
            .fold(host_now.0, |t, r| t.max(r.host_time.0));
        let mut raw_inputs = std::mem::take(&mut self.raw);
        for raw in raw_inputs.drain(..) {
            if raw.pressed {
                self.last_device = Some(raw.device.clone());
            }
            // Only a press reveals a pad: releases of a pad that went away
            // (`release_all`) must not re-resolve the sides mid-song.
            if let DeviceId::Gamepad(id) = &raw.device
                && raw.pressed
                && !self
                    .known_pads
                    .iter()
                    .any(|p| p.id == *id && p.index == raw.slot)
            {
                self.adopt_pads();
            }
            // A stage with attacks: a pad's Back pressed briefly cycles
            // the attack policy (D8); held, it quits as ever. Pressing it
            // twice does not quit there: two quick presses are two steps
            // of the cycle, never a forfeit.
            if self.is_cancel(&raw)
                && matches!(raw.device, DeviceId::Gamepad(_))
                && (self.policy_pad.is_some() || self.policy_cycles())
            {
                if raw.pressed {
                    self.cancel.edge(true, raw.host_time.0);
                    self.policy_pad = Some(raw.host_time.0);
                    self.view.restarting = false;
                    self.view.cancel_hint = ddi_ui::controller_hints::quit_hold_hint(
                        &raw,
                        &self.known_pads,
                        &self.styles,
                    );
                } else {
                    self.cancel.edge(false, raw.host_time.0);
                    // Nothing of the quit lingers after a short press.
                    self.cancel.pressed_at = None;
                    if self
                        .policy_pad
                        .take()
                        .is_some_and(|at| raw.host_time.0 - at < CANCEL_HOLD)
                    {
                        self.cycle_policy(raw.host_time);
                    }
                }
                continue;
            }
            if self.is_cancel(&raw) {
                // A spectator's Escape goes back to every field; held or
                // pressed twice it still leaves, as ever.
                if raw.pressed
                    && raw.device == DeviceId::Keyboard
                    && let Some(w) = self.watch.as_mut()
                {
                    w.focus = None;
                }
                self.aborted |= self.cancel.edge(raw.pressed, raw.host_time.0);
                // The rough check is skipped by one press.
                self.aborted |= raw.pressed && self.rough.is_some();
                if raw.pressed {
                    self.view.restarting = false;
                    self.view.cancel_hint = match raw.device {
                        // No Esc key on a phone.
                        DeviceId::Touch => ddi_ui::controller_hints::quit_button_hint(),
                        DeviceId::Gamepad(_) => ddi_ui::controller_hints::quit_hint(
                            &raw,
                            &self.known_pads,
                            &self.styles,
                        ),
                        _ => "",
                    };
                }
                continue;
            }
            // (Held open past the player's finish, round SE, the play is
            // over: nothing restarts it but the results' Retry.)
            if let Some(hint) = self.restart_hint(&raw)
                && !self.outro()
                && let Some(restart) = self.restart.as_mut()
            {
                self.restarted |= restart.edge(raw.pressed, raw.host_time.0);
                if raw.pressed {
                    self.view.restarting = true;
                    self.view.cancel_hint = hint;
                }
                continue;
            }
            // Past the last note, When the music ends (round SE): Enter,
            // a pad's Start or a tap on the skip's plate goes to the end
            // moment at once (a replay's and the CPU's too).
            if raw.pressed
                && self.song_end.as_ref().is_some_and(SongEnd::offered)
                && self.is_skip(&raw)
            {
                if let Some(e) = self.song_end.as_mut() {
                    e.skip();
                }
                continue;
            }
            // A replay's lanes and covers are its log's.
            if self.replay.is_some() || self.cpu || self.seat.is_some() {
                continue;
            }
            // Watching: no lane is played; the edges choose who is
            // followed, or skip to the results.
            if let Some(w) = self.watch.as_mut() {
                let menu = match &raw.device {
                    DeviceId::Gamepad(id) => {
                        let standard = self
                            .known_pads
                            .iter()
                            .any(|p| p.id == *id && p.index == raw.slot && p.standard);
                        self.controls.menu_input(id, standard, &raw.control)
                    }
                    _ => None,
                };
                if let Some(ask) = w.read(&raw, menu) {
                    let seats = self.battle.as_ref().map_or(0, |b| b.feeds().count());
                    w.apply(ask, seats);
                }
                continue;
            }
            // A stage's attack policy: Tab (unless a lane has it) or a
            // tap on its label.
            if self.is_policy_control(&raw) {
                if raw.pressed {
                    self.cycle_policy(raw.host_time);
                }
                continue;
            }
            // (Not in the rough check: every key answers a click there.)
            if self.rough.is_none()
                && self.cover.feed(
                    &raw,
                    &self.input.bindings,
                    &self.layout,
                    &self.pad_start,
                    &mut self.player,
                )
            {
                continue;
            }
            if let Some(ev) = self.input.feed(&raw) {
                // (Past the player's finish no press is judged or kept,
                // nor its device: round SE.)
                if !self.outro() {
                    self.note_device(&raw.device);
                }
                match self.presses.as_mut() {
                    Some(p) => p.take(ev, &raw.device),
                    None => self.apply(ev, &mut events),
                }
            }
        }
        self.raw = raw_inputs;
        while let Some((kind, ev)) = self.presses.as_mut().and_then(|p| p.due(judge_now)) {
            let from = events.len();
            self.apply(ev, &mut events);
            if let Some(p) = self.presses.as_mut() {
                p.judged(kind, &events[from..]);
            }
        }
        let judged_host = self.judged_to(judge_now);
        self.cover.tick(host_now, &mut self.player);

        // Hold-to-quit (or restart) progress and the hint after a single
        // tap.
        let quit = self.cancel.progress(host_now.0);
        let restart = self.restart.map_or(0.0, |r| r.progress(host_now.0));
        self.aborted |= quit >= 1.0;
        self.restarted |= restart >= 1.0;
        // A pad's Back in a stage with attacks: nothing of the quit shows
        // until it is held past a press of the policy's.
        let quit_shown = match self.policy_pad {
            Some(at) if host_now.0 - at < POLICY_TAP => 0.0,
            _ => quit,
        };
        self.view.cancel_progress = if self.view.restarting {
            restart
        } else {
            quit_shown
        } as f32;

        if let Some(auto) = self.auto.as_mut() {
            let opts = *self.player.clock().options();
            // Song time of the cue the simulated player follows, right now.
            let heard = self.player.clock().heard_now(host_now)
                + match auto.cue {
                    Cue::Judged => 0.0,
                    Cue::Audio => opts.audio_offset,
                    Cue::Visual => opts.visual_offset,
                };
            if let Some(controls) = &auto.via_pad {
                // Schedule ahead on the test pad; the edges come back through
                // the poller like a real pad's.
                while auto.next < auto.events.len()
                    && auto.events[auto.next].press <= heard + AUTO_PAD_LOOKAHEAD
                {
                    let Press {
                        press: t,
                        release: rel,
                        lane,
                    } = auto.events[auto.next];
                    auto.next += 1;
                    if let Some(Some(control)) = controls.get(lane as usize) {
                        self.inputs.press_test_pad(
                            HostTime(host_now.0 + (t - heard)),
                            control,
                            true,
                        );
                        self.inputs.press_test_pad(
                            HostTime(host_now.0 + (rel - heard)),
                            control,
                            false,
                        );
                    }
                }
            }
            let mut pending = Vec::new();
            while auto.via_pad.is_none()
                && auto.next < auto.events.len()
                && auto.events[auto.next].press <= heard
            {
                let Press {
                    press: t,
                    release: rel,
                    lane,
                } = auto.events[auto.next];
                auto.next += 1;
                pending.push((t, lane, true));
                auto.pending_release.push((rel, lane));
            }
            auto.pending_release.retain(|&(rel, lane)| {
                if rel <= heard {
                    pending.push((rel, lane, false));
                    false
                } else {
                    true
                }
            });
            // In time order: after a long frame a release can precede a
            // later press on the same lane.
            pending.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (song_t, lane, pressed) in pending {
                if self.cpu {
                    // CPU times are already in the song's timeline. A host-time
                    // round trip would apply different slewed clock drift at
                    // now and at the earlier input (especially after a stall).
                    self.held[usize::from(lane)] = pressed;
                    events.extend(self.player.input_at(
                        lane,
                        pressed,
                        song_t - self.rules.judge.judge_offset,
                    ));
                    continue;
                }
                // Convert the song time back to a host time by offsetting from now.
                let host = HostTime(host_now.0 - (heard - song_t));
                self.apply(
                    InputEvent {
                        lane,
                        pressed,
                        host_time: host,
                    },
                    &mut events,
                );
            }
        }

        // Up to the time the update judges to (a watcher's own player
        // is never judged: its clock alone runs).
        let spectating = self
            .watch
            .as_ref()
            .is_some_and(|w| w.why.spectates());
        if !spectating {
            self.feed_replay(HostTime(judge_now), &mut events);
            events.extend(self.player.update(judged_host));
            self.follow_steps(host_now.0);
        }
        if let Some(w) = self.watch.as_mut()
            && w.since.is_nan()
        {
            w.since = host_now.0;
        }
        // The ghost judged to the same point (a failed play's stops).
        if let Some(g) = self.ghost.as_mut()
            && !self.player.finished()
        {
            let t = self.player.judge_time(judged_host);
            self.ghost_delta = Some(g.delta(&self.player.ruleset().score.view(), t));
        }
        // A stage's opponents judged to the same point; won, the player
        // finishes the song whatever the gauge does.
        let mut moments = Vec::new();
        let mut attack_moments = Vec::new();
        if let Some(b) = self.battle.as_mut() {
            let t = self.player.judge_time(HostTime(judge_now));
            b.set_frame_host(judge_now);
            let player = &mut self.player;
            let won = crate::perf::timed(crate::perf::Part::Battle, || {
                b.advance(t, player, &events)
            });
            if won == Some(true) {
                self.player.set_fail(ddi_engine::FailPolicy::Off);
            }
            moments = b.take_events();
            attack_moments = b.take_attack_moments();
            // What someone watching is told of it (dropped while the
            // player plays: they are told their own).
            let seen = b.take_watch_moments();
            if let Some(w) = self.watch.as_mut() {
                for m in seen {
                    w.tell(m, host_now.0);
                }
            }
        }
        // The event sounds: a mine stepped on now (the step that failed
        // the play too), the claps due soon while it goes on.
        let now = sample.context_time;
        self.sounds.judged(&mut *self.audio, now, &events);
        if !self.player.finished() {
            let timing = self.timing;
            self.sounds
                .schedule(&mut *self.audio, now, |t| timing.at(t));
        }
        for ev in &events {
            if let JudgeEventKind::Tap(j, delta) = ev.kind
                && j != ddi_engine::rules::Judgement::Miss
            {
                self.last_delta = Some(delta);
                self.calibrate_hit(delta);
            }
        }
        // The play's end moment, where it is held open to it (round SE):
        // the fade begun as the last note's end passes, the skip offered,
        // the moment marked as it comes.
        if let Some(e) = self.song_end.as_mut() {
            e.advance(
                song_end::Now {
                    ctx: now,
                    song: self.player.judge_time(HostTime(judge_now)),
                    over: self.player.judge().all_resolved(),
                    finished: self.player.finished(),
                    stopped: self.player.failed() || self.aborted,
                },
                &self.timing,
                &mut *self.audio,
            );
        }
        // The hidden evaluation (round S4b) fed every frame's judgments,
        // whether its voice is decoded yet or not.
        let judged_to = self.player.judge_time(judged_host);
        self.announcer.judged(&self.player, &events, judged_to);
        // The announcer's lines due now (the moment read only for one
        // that speaks: it is off by default).
        if self.announcer.speaking() {
            let mut moment = self.moment(now, frame_dt, judged_host);
            // A mistake among this frame's judgments may draw the retort
            // (round S3b).
            let rules = self.player.ruleset();
            moment.mistake = events
                .iter()
                .any(|ev| crate::announcer::moments::mistake(rules, ev));
            self.announcer.tick(&mut *self.audio, &moment);
        }
        if self.battle.is_some() {
            self.last_host = host_now.0;
            // The play's highest mark is said in cleared's place (plan
            // `announcer-revamp`, section 2.23): the marks read by this
            // device's battle once, at the play's end moment (no shock
            // still to come), which keeps them for the stage's results
            // too (round A1), shown whatever was said. Read before the
            // battle's moments are told: a win's line still waiting for
            // its knockout goes with them.
            let ended = self.end_reached(judged_to).1;
            if let Some(b) = self.battle.as_mut()
                && ended
                && b.marks_read().is_none()
            {
                b.read_marks(&self.player);
                moments.append(&mut b.take_events());
            }
            self.tell(moments, attack_moments, now, host_now.0);
            if !spectating {
                self.tell_steps(judged_to, now, host_now.0);
            }
            // The lines of the player's own play's end, after what the
            // battle just told (`battle-voice-v2`; cleared and failed
            // giving way to the outcome's line the results will say,
            // `battle-voice-v3`).
            let marks = self.battle.as_ref().and_then(Battle::marks_read);
            self.announcer
                .stage_play_end_marked(&mut *self.audio, now, marks.unwrap_or_default());
            self.settle_told();
        }

        // An immediate fail: the engine has stopped judging and the field is
        // blank; fade the music and hold the FAILED banner before the results.
        // (A delayed fail plays on: it comes here once the play ends.)
        if self.player.failed()
            && self.player.finished()
            && self.failed_at.is_none()
            && self.watch.is_none()
        {
            // Final now: kept even if the hold is cut short (a replay's is
            // not kept).
            if self.calibration.is_none() && self.replay.is_none() {
                self.fail_report = Some(SessionEvent::Failed {
                    results: Box::new(self.player.results()),
                    facts: Box::new(self.facts()),
                });
            }
            if self.battle.as_ref().is_some_and(Battle::goes_on) {
                // Out of a stage that goes on between the others: it is
                // watched to its end from the player's own dimmed field
                // (`watch-v0`), the music playing on; their play ended
                // here, and so did its results.
                self.watch = Some(watch::Watch::new(Watching::Out, host_now.0));
                self.held.iter_mut().for_each(|h| *h = false);
                self.cover.release();
            } else {
                self.failed_at = Some(host_now.0);
                self.audio.master_ramp(None, 0.0, None, FAIL_FADE);
                self.inputs.release();
            }
        }

        // A quit play's replay quits where the play did.
        if !self.aborted
            && let Some((log, ..)) = &self.replay
            && let Some(end) = log.end
            && self.player.judge_time(host_now) >= end
        {
            self.player.quit_at(end);
            self.aborted = true;
        }
        // A staged play's restart (R twice) and its end.
        let song_now = self.player.judge_time(host_now);
        if self
            .scene_restart
            .is_some_and(|at| song_now >= at && !self.player.finished())
        {
            self.restarted = true;
            self.view.restarting = true;
        }
        let over = self.scene_until.is_some_and(|at| song_now >= at);
        // The player's own link to the room ended for good during their
        // play (round BM: removed by a host, kept out by the host's Twitch
        // lists, the room closed): the room has them out of the stage
        // already, so the play is left as a quit is (graded QUIT, judged
        // to now), on to what is left to watch of it, which then stops
        // and says why (`seat_end`), or to its results; the room's song
        // select then says the room is gone, its OK going to the
        // multiplayer home.
        if !self.aborted
            && self.watch.is_none()
            && !self.player.finished()
            && self.battle.as_ref().is_some_and(|b| b.seat_end().is_some())
        {
            self.aborted = true;
        }
        // Leaving a stage's play while still in it forfeits the stage and
        // goes on to watch the rest of it (the maintainer, 2026-11-12):
        // out by quitting is out by life's path. Where nothing is left to
        // watch (the stage decided, an online room's: nobody else's play
        // is here) the play ends as ever.
        if self.aborted
            && self.watch.is_none()
            && let Some(b) = self.battle.as_mut()
            && b.goes_on()
            && b.forfeit_now(song_now, &self.player)
        {
            self.player.quit_at(song_now);
            self.aborted = false;
            self.cancel = Gesture::default();
            self.policy_pad = None;
            self.view.cancel_progress = 0.0;
            self.watch = Some(watch::Watch::new(Watching::Left, host_now.0));
            self.held.iter_mut().for_each(|h| *h = false);
            self.cover.release();
        }
        // A watched stage's end: the player's skip or quit, the song's
        // end, or a while after the last one still playing it ended (the
        // winner finishing, `watch-v1`; the music fading).
        let mut watch_ended = None;
        if let (Some(w), Some(b)) = (self.watch.as_mut(), self.battle.as_ref()) {
            // The seat it is watched through ended (an audience's): the
            // view stops (the music fading), says why and waits for the
            // way back (or the song's end).
            if !w.ended && b.seat_end().is_some() {
                w.ended = true;
                self.audio
                    .master_ramp(None, 0.0, None, watch::WATCH_END_FADE);
            }
            if w.over_at.is_none() && !w.ended && !b.goes_on() && !b.still_playing() {
                w.over_at = Some(host_now.0);
                self.audio
                    .master_ramp(None, 0.0, None, watch::WATCH_END_FADE);
            }
            let held = w
                .over_at
                .is_some_and(|at| host_now.0 - at >= WATCH_END_HOLD);
            let song_over = song_now >= self.player.end_time();
            if w.skip || self.aborted || held || song_over {
                watch_ended = Some((w.why, self.aborted));
            }
        }
        let outcome = if let Some((why, quit)) = watch_ended {
            let left = matches!(why, Watching::Left | Watching::Late)
                || (why == Watching::Spectator && quit);
            if left {
                self.stop_voice();
                self.audio.stop_all();
            } else {
                self.audio.stop_music();
            }
            // A play left (its results graded QUIT), or a watcher leaving
            // the stage.
            Some(self.ended(if left { Ended::Aborted } else { Ended::Finished }))
        } else if self.outro()
            && (self.aborted
                || self.inputs.interrupted()
                || (self.inputs.hidden() && !self.plays_on_unseen())
                || !self.audio.running())
        {
            // Held open past the player's finish (round SE): the play
            // was over, so a quit or an interruption now ends it as its
            // finish did, kept and shown as finished; the sound stops as
            // a quit's does.
            self.stop_voice();
            self.audio.stop_all();
            Some(self.ended(Ended::Played))
        } else if self.aborted {
            self.stop_voice();
            self.audio.stop_all();
            // The play ends here, judged to now (`Player::quit_at`).
            let judged_host = self.judged_to(host_now.0);
            let end = self.player.judge_time(judged_host);
            self.player.quit_at(end);
            Some(self.ended(Ended::Aborted))
        } else if self.restarted {
            self.audio.stop_all();
            Some(SessionEvent::Restart)
        } else if over {
            // The voice says its last line out (those waiting too); the
            // music stops.
            self.announcer.flush(&mut *self.audio);
            self.audio.stop_music();
            Some(SessionEvent::SceneOver)
        } else if self.inputs.interrupted()
            || (self.inputs.hidden() && !self.plays_on_unseen())
            || !self.audio.running()
        {
            self.audio.stop_all();
            Some(SessionEvent::Interrupted)
        } else if let Some(at) = self.failed_at {
            (host_now.0 - at >= FAIL_HOLD).then(|| {
                // The music (faded) and the event sounds; the voice's
                // `gameplay failed` goes on into the results.
                self.audio.stop_music();
                self.ended(Ended::Finished)
            })
        } else if self.calibration.as_ref().is_some_and(|(_, c)| c.done())
            || self.calibration_stops_early()
        {
            self.audio.master_ramp(None, 0.0, None, 0.3);
            // The test is over: clear the field instead of letting the rest of
            // the chart scroll on behind the result card.
            self.view.hide_notes = true;
            Some(self.ended(Ended::Played))
        } else if self.player.finished()
            && self.watch.is_none()
            && self
                .song_end
                .as_ref()
                .is_none_or(|e| e.results_due(sample.context_time))
        {
            // As the player finishes; held open to the end moment
            // (round SE), a second after it.
            Some(self.ended(Ended::Played))
        } else {
            None
        };
        // A stage's outcome as the play ends: a quit or an interruption
        // is a forfeit, unless the stage was decided already.
        if let (Some(b), Some(event)) = (self.battle.as_mut(), outcome.as_ref()) {
            let quit = matches!(
                event,
                SessionEvent::Aborted { .. } | SessionEvent::Interrupted
            );
            // An interrupted stage play (its sound stopped by the system,
            // its view lost) is a quit as Escape's is: judged to now and
            // graded QUIT, never by the notes judged before it (round AC:
            // a perfect start read SSS in the Standings).
            if matches!(event, SessionEvent::Interrupted) {
                self.player.quit_at(self.player.judge_time(host_now));
            }
            self.stage_outcome = Some(b.outcome(&self.player, quit));
        }
        if let Some(event) = outcome.as_ref() {
            records::ended(&records::End {
                song: self.song_id.as_deref().map(ddi_ui::said::song),
                chart: self.chart_index,
                outcome: records::outcome(event, self.player.failed()),
                watched: self.watch.is_some(),
                ran: host_now.0 - self.started_host,
                song_at: song_now,
                clock_jumps: self.clock_jumps,
                latency: self.latency.map(|l| (l.1, l.2)),
                inputs: &self.played_with,
            });
        }
        if outcome.is_some() {
            self.over = true;
            self.inputs.release();
            self.inputs.pads_running(None);
            self.cover.release();
            self.keep_cover_heights();
        }
        (events, outcome)
    }

    /// Keeps the heights the play left the lane covers at in the
    /// settings, once, for the next song (not a replay's or a
    /// calibration's).
    fn keep_cover_heights(&mut self) {
        if !std::mem::take(&mut self.keep_cover) || !self.player.options().cover.is_on() {
            return;
        }
        let mut settings = Settings::load();
        if settings.keep_cover_heights(self.player.cover()) {
            settings.save();
        }
    }

    /// A replay (or a seat's log, `SessionConfig::seat`): the log's
    /// edges whose judged time has come, each at its own time, before
    /// the frame's update. Every edge not fed yet is
    /// later than any judged time so far (updates judge behind the
    /// clock), so none is judged late, at any frame rate.
    fn feed_replay(&mut self, host_now: HostTime, events: &mut Vec<JudgeEvent>) {
        let now = self.player.judge_time(host_now);
        let mut due = Vec::new();
        // A seat's log: its edges alone (`SessionConfig::seat`).
        if let Some((log, next)) = self.seat.as_mut() {
            while let Some(i) = log.inputs.get(*next).filter(|i| i.time <= now) {
                due.push(*i);
                *next += 1;
            }
        }
        let Some((log, next, next_cover)) = self.replay.as_mut() else {
            self.feed_edges(due, events);
            return;
        };
        while let Some(i) = log.inputs.get(*next).filter(|i| i.time <= now) {
            due.push(*i);
            *next += 1;
        }
        // The covers as the play changed them, up to now.
        let mut covers = Vec::new();
        while let Some(c) = log.covers.get(*next_cover).filter(|c| c.time <= now) {
            covers.push(*c);
            *next_cover += 1;
        }
        for c in covers {
            self.player.set_cover_at(c.cover, c.time);
        }
        self.feed_edges(due, events);
    }

    /// Logged edges judged at their own times, the lanes shown held.
    fn feed_edges(
        &mut self,
        due: Vec<ddi_engine::history::LoggedInput>,
        events: &mut Vec<JudgeEvent>,
    ) {
        for i in due {
            if let Some(h) = self.held.get_mut(usize::from(i.lane)) {
                *h = i.pressed;
            }
            events.extend(self.player.input_at(i.lane, i.pressed, i.time));
        }
    }

    /// How far ahead of the best play's ghost the play is now (behind:
    /// negative); `None` without a ghost or before the play started.
    pub fn ghost_delta(&self) -> Option<GhostDelta> {
        self.ghost_delta
    }

    /// A stage's CPU opponents as the play shows them, in their slots
    /// (none: not a stage).
    pub fn opponents(&self) -> Vec<OpponentView> {
        self.battle.as_ref().map_or_else(Vec::new, Battle::views)
    }

    /// A stage's opponents, while one is played.
    pub fn battle(&self) -> Option<&Battle> {
        self.battle.as_ref()
    }

    /// The charts the local player played a stage on where its charts
    /// step (a match's "Charts: Adaptive"), each its place in the song:
    /// the one they started on (their own, room model revision 23, else
    /// the stage's) and the one they finished on. `None` outside such a
    /// stage, and for one who only watched it. What the results' title
    /// line names (round LO).
    pub fn charts_played(&self) -> Option<(usize, usize)> {
        let b = self.battle.as_ref()?;
        if b.rungs().is_empty() || !b.competes() {
            return None;
        }
        let start = match usize::from(b.my_start()).checked_sub(1) {
            Some(i) => b.rungs().get(i)?.chart,
            None => self.player.stage_chart(),
        };
        Some((start, self.player.chart_now()))
    }

    /// TESTING ONLY ([`Battle::delay_fields_for_tests`]).
    pub fn delay_fields_for_tests(&mut self, seconds: f64) {
        if let Some(b) = self.battle.as_mut() {
            b.delay_fields_for_tests(seconds);
        }
    }

    /// A stage's attack commitments since the last call, worded for a
    /// log (English; `Battle::take_log`).
    pub fn take_battle_log(&mut self) -> Vec<String> {
        self.battle
            .as_mut()
            .map_or_else(Vec::new, crate::battle::Battle::take_log)
    }

    /// The battle's moments this frame (`crate::announcer::battle`), at
    /// audio time `now` and host time `host`: the stage's opening once
    /// the announcer has said it or could not, then each moment, the
    /// local player's attack moments among them, the one that matters
    /// most first, said where the policy lets it; each told, shown where
    /// its own line was not said. An attack against the player (`attacks`:
    /// each with its first shock's song second) is said before that shock
    /// can be seen or not at all, and one within
    /// [`VoicePolicy::incoming_again`] seconds of the one told before it
    /// (a chained attack right behind it) is not told again: the warning
    /// by the receptors says it.
    fn tell(
        &mut self,
        moments: Vec<BattleMoment>,
        attacks: Vec<(crate::battle::AttackMoment, f64)>,
        now: f64,
        host: f64,
    ) {
        use crate::announcer::battle::AttackTold;
        use crate::battle::AttackMoment;
        if !self.opening_told
            && let Some(said) = self.announcer.opened_with()
            && let Some(b) = self.battle.as_ref()
        {
            self.opening_told = true;
            self.told.push(Told {
                event: b.setup().opening(),
                said,
                at: host,
            });
        }
        let policy = BATTLE_VOICE_V3;
        let mut due: Vec<_> = moments.into_iter().map(|e| (e, None)).collect();
        due.extend(
            attacks
                .into_iter()
                .map(|(m, first)| (BattleMoment::Event(m.event()), Some((m, first)))),
        );
        // An incoming attack within `incoming_again` of the one told
        // before it is not told again.
        due.retain(|(_, attack)| {
            let Some((moment, _)) = attack else {
                return true;
            };
            let incoming = *moment == AttackMoment::Incoming;
            !(incoming
                && self
                    .attack_told
                    .iter()
                    .rev()
                    .find(|t| t.moment == AttackMoment::Incoming)
                    .is_some_and(|t| host - t.at < policy.incoming_again))
        });
        // An attack against the player: its line's deadline is its first
        // shock coming into view.
        let events: Vec<(BattleMoment, Option<f64>)> = due
            .iter()
            .map(|(moment, attack)| {
                let by = attack.and_then(|(attack, first)| {
                    (attack == AttackMoment::Incoming)
                        .then(|| self.timing.at(first - self.player.reading_horizon()))
                });
                (*moment, by)
            })
            .collect();
        let entries = self.announcer.tell(&mut *self.audio, now, &events);
        for ((moment, attack), id) in due.into_iter().zip(entries) {
            let said = self.announcer.said_or_waiting(id);
            let at = match attack {
                None => {
                    self.told.push(Told {
                        event: moment.event(),
                        said,
                        at: host,
                    });
                    ToldAt::Battle(self.told.len() - 1)
                }
                Some((moment, _)) => {
                    self.attack_told.push(AttackTold {
                        moment,
                        said,
                        at: host,
                    });
                    ToldAt::Attack(self.attack_told.len() - 1)
                }
            };
            if let Some(id) = id {
                self.told_waiting.push((at, id));
            }
        }
    }

    /// The battle moments told whose line was waiting: what came of each
    /// once the director decided it (said, or not after all).
    fn settle_told(&mut self) {
        let announcer = &self.announcer;
        let (told, attacks, steps) = (&mut self.told, &mut self.attack_told, &mut self.steps_told);
        self.told_waiting.retain(|&(at, id)| {
            let Some(said) = announcer.told(id) else {
                return true;
            };
            match at {
                ToldAt::Battle(i) => {
                    if let Some(t) = told.get_mut(i) {
                        t.said = said;
                    }
                }
                ToldAt::Attack(i) => {
                    if let Some(t) = attacks.get_mut(i) {
                        t.said = said;
                    }
                }
                ToldAt::Step(i, j) => {
                    if let Some(t) = told.get_mut(i) {
                        t.said = said;
                    }
                    if let Some(t) = steps.get_mut(j) {
                        t.said = said;
                    }
                }
            }
            false
        });
    }

    /// The local player's attack moments told so far (tests, the debug
    /// state).
    pub fn attacks_told(&self) -> &[crate::announcer::battle::AttackTold] {
        &self.attack_told
    }

    /// The player stepped to another chart (a match's "Charts:
    /// Adaptive"), as decided: its line due at its boundary (no combo line
    /// over it), and the autoplayer's presses from the boundary on made
    /// for the new chart (after a step up, the old chart's before it
    /// kept). It is told at its boundary ([`PlaySession::tell_steps`]).
    fn follow_steps(&mut self, _host: f64) {
        let steps = self.player.steps();
        if steps.len() <= self.steps_seen {
            return;
        }
        for st in &steps[self.steps_seen..] {
            self.announcer.battle_due(self.timing.at(st.boundary));
        }
        self.steps_seen = steps.len();
        let Some(step) = steps.last().copied() else {
            return;
        };
        self.sounds.step(self.player.judge().notes(), step.at);
        if let Some(a) = self.auto.as_mut() {
            let early = self.player.ruleset().judge.max_early();
            let from = step.boundary - early;
            let keep = if step.up {
                a.next + a.events[a.next..].partition_point(|p| p.press < from)
            } else {
                a.next
            };
            let fed_until = a.events[..keep].last().map_or(f64::NEG_INFINITY, |p| p.release);
            let fresh: Vec<Press> = ddi_engine::autoplay::script(self.player.judge().notes(), a.bias)
                .into_iter()
                .filter(|p| p.press >= from && p.press > fed_until)
                .collect();
            a.events.truncate(keep);
            a.events.extend(fresh);
        }
    }

    /// The player's steps told at their boundaries, judged to song second
    /// `t` (audio time `now`, host time `host`): each one's line said by
    /// a stage's voice where it may be (`battle-voice-v1`: never over a
    /// line being said, at most a second late; no fallback), told among
    /// the battle's moments, and shown in the status line where it was
    /// not said ([`PlaySession::stage_cue`]).
    fn tell_steps(&mut self, t: f64, now: f64, host: f64) {
        use ddi_library::announcer::Battle as Event;
        while let Some(st) = self.player.steps().get(self.steps_told.len()).copied() {
            if st.boundary > t {
                break;
            }
            // A boundary is a bar line, as the attacks' checkpoints are:
            // one at it is run [`JUDGE_LAG`] later, so the step is told
            // in the frame it runs, after what it commits, and the order
            // decides between their lines (an attack against the player
            // over the step, never the step begun and cut a frame or two
            // on: round S2b, item 9). Never more than [`STEP_HOLD`].
            //
            // [`JUDGE_LAG`]: ddi_engine::player::JUDGE_LAG
            if t < st.boundary + STEP_HOLD
                && self
                    .battle
                    .as_ref()
                    .is_some_and(|b| b.checkpoint_due_by(st.boundary))
            {
                break;
            }
            let event = if st.up {
                Event::StepUp
            } else {
                Event::StepDown
            };
            let id =
                self.announcer
                    .tell(&mut *self.audio, now, &[(BattleMoment::Event(event), None)])[0];
            let said = self.announcer.said_or_waiting(id);
            self.told.push(Told {
                event,
                said,
                at: host,
            });
            self.steps_told.push(StepTold {
                rung: st.rung,
                up: st.up,
                closes: st.closes,
                said,
                at: host,
            });
            if let Some(id) = id {
                self.told_waiting.push((
                    ToldAt::Step(self.told.len() - 1, self.steps_told.len() - 1),
                    id,
                ));
            }
        }
    }

    /// The player's steps as told, each at its boundary.
    pub fn steps_told(&self) -> &[StepTold] {
        &self.steps_told
    }

    /// What the status line shows at host time `host`, and how old it
    /// is: of the battle's moment no line said ([`PlaySession::battle_cue`])
    /// and the attack moments no line said, each while it lasts, the one
    /// that matters most (the policy's priorities), the newest of
    /// equals.
    pub fn stage_cue(&self, host: f64) -> Option<(crate::announcer::battle::StageCue, f64)> {
        use crate::announcer::battle::StageCue;
        let policy = self.battle_policy()?;
        let event = self
            .battle_cue(host)
            .map(|(e, age)| (policy.priority(e), StageCue::Event(e), age));
        // The player's own attack is shown by its line, pulse and outline,
        // never in words on the status line (follow-up round F, item 8);
        // a voice still says it.
        let attacks = self
            .attack_told
            .iter()
            .filter(|t| !t.spoken() && t.moment != crate::battle::AttackMoment::Launched)
            .map(|t| (t, host - t.at))
            .filter(|(_, age)| *age < policy.cue_seconds)
            .map(|(t, age)| (policy.attack_priority(t.moment), StageCue::Attack(t.moment), age));
        // A step of the player's own at its boundary, as their going out
        // would be, where its line did not say it; a step down that closed
        // the chart it left says they stay (no line says that).
        let stepped = self
            .steps_told
            .last()
            .filter(|st| st.closes || st.said.is_none())
            .map(|st| (st, host - st.at))
            .filter(|(_, age)| *age < policy.cue_seconds)
            .map(|(st, age)| {
                (
                    policy.priority(ddi_library::announcer::Battle::Eliminated),
                    if st.closes {
                        StageCue::Stay { rung: st.rung }
                    } else {
                        StageCue::Step {
                            rung: st.rung,
                            up: st.up,
                        }
                    },
                    age,
                )
            });
        event
            .into_iter()
            .chain(attacks)
            .chain(stepped)
            .max_by(|a, b| a.0.cmp(&b.0).then(b.2.total_cmp(&a.2)))
            .map(|(_, cue, age)| (cue, age))
    }

    /// A battle stage's standing came to a line on its results, as its
    /// standings show them ([`crate::announcer::Announcer::stage_standing`]).
    pub fn stage_standing(
        &mut self,
        cue: ddi_ui::screens::results::StandingCue,
        standing: &ddi_ui::screens::results::Standing,
    ) {
        if self.battle.is_none() {
            return;
        }
        let Some(audio) = self.audio.0.as_mut() else {
            return;
        };
        let now = audio.now().context_time;
        self.announcer.stage_standing(audio, now, cue, standing);
    }

    /// The battle's moments told so far (`__DDI_DEBUG.battle`, tests).
    pub fn battle_told(&self) -> &[Told] {
        &self.told
    }

    /// The battle voice's policy, for the cues' look.
    pub fn battle_policy(&self) -> Option<VoicePolicy> {
        self.battle.as_ref().map(|_| BATTLE_VOICE_V3)
    }

    /// The moment shown beside the field at host time `host`, and how old
    /// it is: the latest the policy shows, while it lasts.
    pub fn battle_cue(&self, host: f64) -> Option<(ddi_library::announcer::Battle, f64)> {
        let policy = self.battle_policy()?;
        let t = self.told.iter().rev().find(|t| t.shown(&policy))?;
        let age = host - t.at;
        (age < policy.cue_seconds).then_some((t.event, age))
    }

    /// Whether this play runs on while its page or window is hidden: a
    /// room's stage (practice's or an online room's, played or watched;
    /// round P1b), which its shell ticks without frames
    /// ([`Inputs::hidden`]). Singleplayer stops as interrupted.
    pub fn plays_on_unseen(&self) -> bool {
        self.battle.is_some()
    }

    /// A stage's outcome, once, after the play's end
    /// ([`SessionEvent::Finished`], `Aborted` or `Interrupted`), for the
    /// shell to report to the room.
    pub fn take_stage_outcome(&mut self) -> Option<StageOutcome> {
        let mut o = self.stage_outcome.take()?;
        o.chat = self.chat.as_ref().and_then(crate::chat::ChatLayer::trouble);
        if let Some(b) = self.battle.as_ref().filter(|_| !o.watched) {
            let results = self.player.results_brief();
            o.own = Some(OwnStage::of(self.origin(), b.has_attacks(), &results));
        }
        Some(o)
    }

    /// Who made this play, as the goals ask it.
    fn origin(&self) -> Origin {
        if self.replay.is_some() {
            Origin::Replay
        } else if self.auto.is_some() {
            Origin::Autoplay
        } else {
            Origin::Played
        }
    }

    /// This session replays a kept play.
    pub fn replaying(&self) -> bool {
        self.replay.is_some()
    }

    /// A replay's edges fed so far, and in all.
    pub fn replay_progress(&self) -> Option<(usize, usize)> {
        self.replay
            .as_ref()
            .map(|(log, n, _)| (*n, log.inputs.len()))
    }

    /// The play's fail, once, when it happened ([`SessionEvent::Failed`]).
    pub fn take_fail_report(&mut self) -> Option<SessionEvent> {
        self.fail_report.take()
    }

    /// The song's library id and the chart, as the play's records in the
    /// log name them (`SessionConfig::song_id`).
    pub fn song_for_log(&self) -> (Option<&str>, usize) {
        (self.song_id.as_deref(), self.chart_index)
    }

    /// The play's announcer log as the history keeps it: with the takes
    /// drawn for the results' lines its results may say
    /// ([`Announcer::log_ending`]).
    pub(crate) fn announcer_log(&self) -> Option<crate::announcer::AnnouncerLog> {
        let results = self.player.results();
        let rules = self.player.ruleset();
        self.announcer
            .log_ending(&Ending::of(&results, rules), &rules.grades)
    }

    /// What the history keeps of the play.
    fn facts(&self) -> PlayFacts {
        PlayFacts {
            log: self.player.log().clone(),
            options: *self.player.options(),
            ruleset: self.rules.key(),
            inputs: self.played_with.clone(),
            output_latency: self.latency.map_or(0.0, |l| l.0),
            latency_min: self.latency.map_or(0.0, |l| l.1),
            latency_max: self.latency.map_or(0.0, |l| l.2),
            sample_rate: self.audio.sample_rate(),
            announcer: self.announcer_log(),
            remarks: self.announcer.remarks().kept(),
            presses: self.kept_presses(),
        }
    }

    /// How the presses were timed so far, by kind of device, where they
    /// are corrected from the earlier plays.
    pub fn kept_presses(&self) -> Vec<ddi_ui::state::history::KeptPress> {
        self.presses.as_ref().map(Presses::kept).unwrap_or_default()
    }

    /// The host time the play is judged to at host second `host`: the same,
    /// or as its corrected presses have it ([`Presses::judged_to`]).
    fn judged_to(&mut self, host: f64) -> HostTime {
        HostTime(self.presses.as_mut().map_or(host, |p| p.judged_to(host)))
    }

    fn note_device(&mut self, device: &DeviceId) {
        let d = match device {
            DeviceId::Keyboard => InputDevice::Keyboard,
            DeviceId::Touch => InputDevice::Touch,
            DeviceId::Gamepad(model) => InputDevice::Pad {
                model: model.clone(),
            },
            DeviceId::Other(name) => InputDevice::Other { name: name.clone() },
        };
        if !self.played_with.contains(&d) {
            self.played_with.push(d);
        }
    }

    /// The play quit or left: the announcer's director told before the
    /// sound stops (review 5, M1), so that the play's end starts none of
    /// the lines that waited and the quit's line follows at once.
    fn stop_voice(&mut self) {
        let now = self.audio.now().context_time;
        self.announcer.stop(&mut *self.audio, now);
    }

    /// The play's end as its event: its results (their line announced)
    /// and the facts it is kept with.
    fn ended(&mut self, end: Ended) -> SessionEvent {
        // No frame runs the announcer on from here: the lines waiting
        // start as the voice comes free (round S2a).
        self.announcer.flush(&mut *self.audio);
        let results = self.player.results();
        // Kept before the results' lines are said: they are not in its
        // announcer log (plan `announcer-revamp`, section 2.22).
        let facts = Box::new(self.facts());
        self.announce_results(&results);
        let results = Box::new(results);
        match end {
            Ended::Aborted => SessionEvent::Aborted { results, facts },
            Ended::Finished | Ended::Played => SessionEvent::Finished {
                results,
                facts,
                calibration: match end {
                    Ended::Played => self.calibration_outcome(),
                    _ => None,
                },
                device_changed: self.inputs.device_changed(),
            },
        }
    }

    /// Whether the play shows StepMania's danger to a song's scripts
    /// (`BackgroundImpl::IsDangerAllVisible`): the gauge in danger, failing
    /// not off, not failed (it is too late then).
    pub fn danger_shown(&self) -> bool {
        use ddi_engine::rules::FailPolicy;
        let rules = self.player.ruleset();
        rules.gauge.danger() && !matches!(rules.fail, FailPolicy::Off) && !self.player.failed()
    }

    /// The play as the announcer reads it now: at context time `now`,
    /// `dt` after the last frame, judged to `judged`.
    fn moment(&self, now: f64, dt: f64, judged: HostTime) -> Moment {
        use ddi_engine::rules::FailPolicy;
        let rules = self.player.ruleset();
        let fail = &rules.fail;
        let song_time = self.player.judge_time(judged);
        let (past_last, ended) = self.end_reached(song_time);
        Moment {
            now,
            dt,
            song_time,
            combo: self.player.combo(),
            life: rules.gauge.life(),
            danger: rules.gauge.danger() && !matches!(fail, FailPolicy::Off),
            lives: rules.gauge.lives(),
            failed: self.player.failed(),
            ended,
            // Past the last note, held open to the end moment (a stage's
            // waits for a shock still to come): nothing more of the dance
            // is said.
            outro: past_last && !ended && (self.song_end.is_some() || self.shocks_due()),
            // Worked out once, as the end comes: the full combo and
            // DDI's lamp, as the results have them.
            ..if ended && !self.announcer.ended() {
                let r = self.player.results_brief();
                Moment {
                    full_combo: r.full_combo,
                    lamp: r.ddi.map(|d| d.lamp),
                    ..Moment::default()
                }
            } else {
                Moment::default()
            }
        }
    }

    /// At judged song second `song_time`: whether every note is judged and
    /// the last note's end passed, and whether the play's end moment has
    /// come (what the announcer's end lines and a stage's marks are told
    /// at, [`PlaySession::moment`]). A chart's own mines are among its
    /// notes, so both wait for them; a battle's shocks are not, so in a
    /// stage the end moment waits until none may still be stepped on
    /// ([`marks::may_land`]), at the latest until the play finishes: the
    /// lamp and the marks told are those the play ends with.
    ///
    /// [`marks::may_land`]: crate::battle::marks::may_land
    fn end_reached(&self, song_time: f64) -> (bool, bool) {
        use ddi_engine::rules::FailPolicy;
        // Every note judged and the last note's end passed: the later of
        // its own time and its judgment (round SE; before it, a tap hit
        // early brought the line before the note's time).
        let past_last = self.player.judge().all_resolved()
            && self
                .player
                .judge()
                .last_end_seconds()
                .is_none_or(|end| song_end::past(song_time, end));
        let ended = match &self.song_end {
            // Held open to its end moment (round SE): failed as ever,
            // else the end moment.
            Some(e) => {
                (self.player.finished() && self.player.failed()) || e.reached().is_some()
            }
            // Failed at once; else past the last note; a play failing at
            // its end once that end is known.
            None => {
                self.player.finished()
                    || (past_last
                        && !matches!(self.player.ruleset().fail, FailPolicy::EndOfSong { .. })
                        && !self.shocks_due())
            }
        };
        (past_last, ended)
    }

    /// Whether a battle's shock may still be stepped on before the play
    /// finishes (none outside a stage).
    fn shocks_due(&self) -> bool {
        crate::battle::marks::may_land(&self.player) > 0
    }

    /// The results' line, on the play's sound as they open; or kept until
    /// their grade lands (`SessionConfig::results_line_waits`).
    fn announce_results(&mut self, results: &Results) {
        let rules = self.player.ruleset();
        let held = Ending::of(results, rules);
        if self.results_line_waits {
            self.held_line = Some(held);
            return;
        }
        let now = self.audio.now().context_time;
        self.announcer.results_landed(
            &mut *self.audio,
            now,
            &held,
            &rules.grades,
            crate::announcer::Landed::Revealed,
        );
    }

    /// The results' grade has landed: their line said now, where it waits
    /// for it (once; nothing where it was said as the play ended).
    pub fn say_results_line(&mut self) {
        self.say_results_line_landed(crate::announcer::Landed::Revealed);
    }

    /// [`PlaySession::say_results_line`], the grade having `landed` so
    /// (D3: a press skipped the reveal; D4: Settings over the results).
    /// Covered once it was said (Settings over the results after the
    /// landing): what is said stops.
    pub fn say_results_line_landed(&mut self, landed: crate::announcer::Landed) {
        let Some(audio) = self.audio.0.as_mut() else {
            return;
        };
        let now = audio.now().context_time;
        let Some(held) = self.held_line.take() else {
            if landed == crate::announcer::Landed::Covered {
                self.announcer.covered(audio, now);
            }
            return;
        };
        self.announcer
            .results_landed(audio, now, &held, &self.player.ruleset().grades, landed);
    }

    /// [`PlaySession::into_sound`], with the results' line where it still
    /// waits for their grade ([`ResultsLine::say`] says it on the sound).
    pub fn into_sound_and_line(mut self) -> (A, Option<ResultsLine<A::Buffer>>) {
        let line = self.held_line.take().map(|held| ResultsLine {
            grades: self.player.ruleset().grades.clone(),
            announcer: std::mem::replace(
                &mut self.announcer,
                Announcer::new(false, 0.0, None, self.timing, None),
            ),
            held: Some(held),
        });
        (self.into_sound(), line)
    }

    /// Resolves the bindings again with the pads connected now, after a
    /// pad was first seen during play (saved tables were bound from the
    /// start; this adds standard defaults and two-pad sides).
    fn adopt_pads(&mut self) {
        let connected = self.inputs.connected_pads();
        self.input.bindings = play_bindings(&self.controls, &self.layout, &connected);
        let (cancel, start) = pad_controls(&self.controls, &connected);
        for (kept, new) in [(&mut self.pad_cancel, cancel), (&mut self.pad_start, start)] {
            for (id, control) in new {
                if !kept.iter().any(|(k, _)| *k == id) {
                    kept.push((id, control));
                }
            }
        }
        self.known_pads = connected;
    }

    /// The restart's hint when `raw` is a restart key's edge: R or `\`,
    /// held or pressed twice as the quit's (main plan decision 79),
    /// unless a lane is bound to it (Dancing☆Onigiri 9A's R, a player's
    /// binding), which it then plays.
    fn restart_hint(&self, raw: &RawInput) -> Option<&'static str> {
        if raw.device != DeviceId::Keyboard
            || self
                .input
                .bindings
                .lane_of_slot(&raw.device, raw.slot, &raw.control)
                .is_some()
        {
            return None;
        }
        let key = match raw.control.as_str() {
            "KeyR" => "R",
            "Backslash" => "\\",
            _ => return None,
        };
        Some(ddi_ui::controller_hints::restart_hint(key))
    }

    /// Whether the attack policy can be cycled now: a stage with attacks
    /// played live, the player still in and the stage not won.
    fn policy_cycles(&self) -> bool {
        self.replay.is_none()
            && !self.cpu
            && self
                .battle
                .as_ref()
                .is_some_and(|b| b.policy(&self.player).is_some())
    }

    /// The attack policy's own controls (D8): either Shift and Tab
    /// ([`POLICY_KEYS`]), each unless the layout or the player's bindings
    /// give it to a lane (it then plays the lane), and a tap or a click on
    /// its label. (A pad's Back is told apart in
    /// the quit's place: pressed briefly it cycles, held it quits.)
    fn is_policy_control(&self, raw: &RawInput) -> bool {
        if !self.policy_cycles() {
            return false;
        }
        match &raw.device {
            DeviceId::Keyboard => {
                POLICY_KEYS.contains(&raw.control.as_str())
                    && self
                        .input
                        .bindings
                        .lane_of_slot(&raw.device, raw.slot, &raw.control)
                        .is_none()
            }
            DeviceId::Touch => raw.control == TOUCH_POLICY_CONTROL,
            _ => false,
        }
    }

    /// How the attack policy is changed now, for the label beside it:
    /// the pad's Back where a pad was pressed last (named as its cap
    /// is), nothing after a tap (the label is tapped), else the first
    /// policy key no lane has; none where the policy does not cycle.
    pub fn policy_key(&self) -> Option<PolicyKey> {
        if !self.policy_cycles() {
            return None;
        }
        match &self.last_device {
            Some(DeviceId::Touch) => None,
            Some(DeviceId::Gamepad(id)) => {
                let control = self.pad_cancel.iter().find(|(p, _)| p == id)?;
                ddi_ui::controller_hints::pad_control_name(
                    &self.known_pads,
                    &self.styles,
                    id,
                    &control.1,
                )
                .map(PolicyKey::Pad)
            }
            _ => ddi_ui::controller_hints::policy_key(|k| {
                self.input
                    .bindings
                    .lane_of_slot(&DeviceId::Keyboard, 0, k)
                    .is_some()
            })
            .map(PolicyKey::Key),
        }
    }

    /// How the competitor followed is changed now, for the hint beside
    /// who is followed (`ddi_shell::opponents`' status line): Tab, or
    /// the pad's shoulder where a pad was pressed last (named as its cap
    /// is); nothing after a tap (a field is tapped), outside a watched
    /// stage and where there is nobody to follow.
    pub fn follow_key(&self) -> Option<PolicyKey> {
        self.watch.as_ref()?;
        self.battle.as_ref().filter(|b| b.feeds().count() > 0)?;
        match &self.last_device {
            Some(DeviceId::Touch) => None,
            Some(DeviceId::Gamepad(id)) => {
                let standard = self.known_pads.iter().any(|p| p.id == *id && p.standard);
                let control = self
                    .controls
                    .menu_controls(id, standard, ddi_engine::MenuInput::Next)
                    .into_iter()
                    .next()?;
                ddi_ui::controller_hints::pad_control_name(
                    &self.known_pads,
                    &self.styles,
                    id,
                    &control,
                )
                .map(PolicyKey::Pad)
            }
            _ => Some(PolicyKey::Key("Tab")),
        }
    }

    /// The next attack policy, from the judged song second of host time
    /// `host`: kept in the play's log and given to the ledger, which
    /// launches by it from its next checkpoint.
    fn cycle_policy(&mut self, host: HostTime) {
        let Some(b) = self.battle.as_mut() else {
            return;
        };
        let Some(now) = b.policy(&self.player) else {
            return;
        };
        let next = crate::battle::next_policy(now);
        let t = self.player.judge_time(host);
        if let Some(at) = self
            .player
            .set_policy_at(crate::battle::policy_code(next), t)
        {
            b.retarget(next, at);
        }
    }

    /// Escape/Backspace, a pad's Back control, or the touch quit button.
    /// Whether edge `raw` is the skip to the end moment's (round SE):
    /// Enter where it is no lane's, a pad's Start, or a tap on the skip's
    /// plate.
    fn is_skip(&self, raw: &RawInput) -> bool {
        match &raw.device {
            DeviceId::Keyboard => {
                START_KEYS.contains(&raw.control.as_str())
                    && self
                        .input
                        .bindings
                        .lane_of_slot(&raw.device, raw.slot, &raw.control)
                        .is_none()
            }
            DeviceId::Touch => raw.control == TOUCH_SKIP_CONTROL,
            DeviceId::Gamepad(id) => self
                .pad_start
                .iter()
                .any(|(p, c)| p == id && *c == raw.control),
            _ => false,
        }
    }

    fn is_cancel(&self, raw: &RawInput) -> bool {
        match &raw.device {
            DeviceId::Keyboard => is_cancel_key(&raw.control),
            DeviceId::Touch => raw.control == TOUCH_CANCEL_CONTROL,
            DeviceId::Gamepad(id) => self
                .pad_cancel
                .iter()
                .any(|(p, c)| p == id && *c == raw.control),
            _ => false,
        }
    }

    /// Which lanes are down, for the debug state.
    pub fn held(&self) -> &[bool] {
        &self.held
    }

    fn apply(&mut self, ev: InputEvent, out: &mut Vec<JudgeEvent>) {
        if let Some(rough) = self.rough.as_mut().filter(|_| ev.pressed) {
            rough.press(self.player.judge_time(ev.host_time));
        }
        if let Some(h) = self.held.get_mut(ev.lane as usize) {
            *h = ev.pressed;
        }
        out.extend(self.player.input(ev));
    }

    /// The room host's chat beside the play, if it shows one.
    pub fn chat(&self) -> Option<&crate::chat::ChatLayer> {
        self.chat.as_ref()
    }

    pub fn frame_interval(&self) -> f64 {
        self.frame_interval
    }

    pub fn predicted_present(&self, host_now: HostTime) -> HostTime {
        HostTime(host_now.0 + self.frame_interval)
    }

    /// The player's frame presented at `present`. With the notes hidden
    /// (the audio test) its beat is held too, so that a skin pulsing on
    /// the beat gives no cue to follow.
    ///
    /// A watched stage's ([`PlaySession::watch`]): a spectator's is the
    /// field of the competitor they follow as its stream of judged
    /// moments says it (`crate::battle::feed::FieldFeed::frame_large`:
    /// its notes, its judgment's word, its life, combo and score), or an
    /// empty field while every field shows; a player's out of the stage
    /// is their own field, blank (the shell dims it and says why), or the
    /// competitor they follow, as a spectator's.
    pub fn frame(&self, present: HostTime) -> Frame {
        let mut frame = self.player.frame(present);
        if self.view.hide_notes {
            frame.beat = 0.0;
        }
        // The rough check says nothing of a press but that it came.
        if self.rough.is_some() {
            frame.judgement = None;
            frame.combo = 0;
            frame.score = Default::default();
        }
        let Some(w) = &self.watch else {
            return frame;
        };
        // (A player out of the stage who follows one: theirs too.)
        let feed = self
            .battle
            .as_ref()
            .and_then(|b| Some((b, b.feeds().nth(w.focus?)?)));
        if let Some((b, feed)) = feed {
            let options = self.player.options();
            let mut large = feed.frame_large(
                b.track_of(w.focus.unwrap_or(usize::MAX)),
                options.scroll,
                frame.song_time,
                options.visible_range,
            );
            // Out is said over the field, as a miniature's.
            large.failed = false;
            return large;
        }
        frame.watched(w.why.spectates());
        frame
    }

    /// The stage's own song second and beat at `present`, whoever is
    /// followed: what the background, its movies, the song's scripts and
    /// the lyrics are drawn for. [`PlaySession::frame`]'s time is the
    /// followed competitor's field's own while one is followed (its view
    /// delay behind the song), and what is behind the fields must not
    /// shift by that delay when the watcher changes whom they follow
    /// (round M). Outside that, the frame's own (the audio test's held
    /// beat too).
    pub fn stage_clock(&self, present: HostTime) -> (f64, f64) {
        let frame = self.player.frame(present);
        let beat = if self.view.hide_notes { 0.0 } else { frame.beat };
        (frame.song_time, beat)
    }

    /// The player leaves the play from outside it (the window asked to
    /// close, the browser's Back): as their quit gesture made whole. A
    /// stage's is a forfeit: where its others play on here (CPU
    /// practice) the rest of it is watched on, else (an online room's:
    /// nobody else's play is here yet) the play ends at the next frame
    /// and its results follow, where the room's question can be asked.
    pub fn leave(&mut self) {
        self.aborted = true;
    }

    /// The player leaves and the play goes at once (the web's page torn
    /// down by the browser's Back or an address, review3 web-4): the
    /// stage's outcome now, as their leave and the end of what they
    /// would have watched on make it (a forfeit, the CPUs played to their
    /// end), so that the room hears how it went. `None` outside a stage,
    /// and where the play is over and its outcome taken already.
    pub fn leave_now(&mut self, host_now: HostTime) -> Option<StageOutcome> {
        // A leave forfeits and watches on, a second ends the watch.
        for _ in 0..3 {
            if self.over {
                break;
            }
            self.leave();
            let _ = self.tick(host_now);
        }
        self.take_stage_outcome()
    }

    /// The stage as it is watched, at host second `host`: by a spectator
    /// from its start, by a player from when they are out of it; none
    /// while the player plays (and outside a stage).
    pub fn watch(&self, host: f64) -> Option<WatchView> {
        self.watch.as_ref().map(|w| w.view(host))
    }

    /// The pages a watched grid has as drawn (`ddi_shell::opponents::
    /// arrange_grid`: as many fields a page as fit; 1 where every field
    /// shows), so that Page Up and Page Down turn round them.
    pub fn set_watch_pages(&self, pages: usize) {
        if let Some(w) = &self.watch {
            w.pages.set(pages);
        }
    }

    /// Where the dancing hand rests (judged song second): a player out of
    /// the stage (their gauge emptied) or who left its play stops there
    /// rather than dancing on behind their dimmed field; none while they
    /// play (and for a spectator, who has no hand).
    pub fn hand_rests_at(&self) -> Option<f64> {
        let w = self.watch.as_ref()?;
        if w.why.spectates() {
            return None;
        }
        self.player
            .gauge_failed_at()
            .or_else(|| self.battle.as_ref().and_then(Battle::forfeited_at))
            .or_else(|| self.player.judge().last_time())
    }

    /// The song goes on for what is drawn: the play's own, or a stage
    /// watched on after the player's play ended; not once the session
    /// has given its event.
    pub fn song_going(&self) -> bool {
        self.player.started()
            && !self.over
            && (self.watch.is_some() || !self.player.finished() || self.outro())
    }

    /// The player finished and the play is held open to its end moment
    /// (round SE: a fade, or When the music ends): its song goes on, its
    /// presses reach nothing.
    fn outro(&self) -> bool {
        self.song_end.is_some() && self.player.finished() && !self.player.failed()
    }

    /// Where the play is held open to its end moment, the skip to it
    /// is offered now (When the music ends, past the last note; round
    /// SE): the shells show how (`ddi_shell::play_view`), on its plate a
    /// tap sends [`TOUCH_SKIP_CONTROL`].
    pub fn outro_skip(&self) -> bool {
        !self.over && self.song_end.as_ref().is_some_and(SongEnd::offered)
    }

    /// The play's end moment's context time, once it has come, where the
    /// play is held open to it (round SE).
    pub fn end_moment(&self) -> Option<f64> {
        self.song_end.as_ref().and_then(SongEnd::reached)
    }
}

/// Pads' controls of one kind: `(Gamepad.id, control)`.
type PadControls = Vec<(String, String)>;

/// The Back and Start controls of every pad `controls` keeps and every
/// one `connected` (a standard one without saved bindings: its defaults).
/// A stage's CPU opponents, on the same song and rules as `player`, from
/// the same second (`song_offset`), its ladder `ladder`; a live stage's
/// handle given to it, a late join past its bound forfeited at once (and
/// so watched: the second value), the development switch's shocks put
/// in. None where `config` plays no stage.
fn stage_battle(
    config: &mut SessionConfig,
    player: &mut Player,
    song: &Song,
    chart_index: usize,
    song_offset: f64,
    ladder: &[ddi_engine::cpu::PlannedRung],
    live_start: Option<crate::battle::live::LiveStart>,
) -> Result<(Option<Battle>, bool), String> {
    let mut battle = match config.opponents.take() {
        Some(setup) => {
            // How far ahead the player reads: the attacks' leads
            // (only a battle with attacks needs it).
            let horizon = if setup.battle.attacks() {
                player.reading_horizon()
            } else {
                0.0
            };
            let b = Battle::new(
                setup,
                song,
                chart_index,
                player.ruleset(),
                song_offset,
                horizon,
                ladder,
            )?;
            Some(match config.live.take() {
                Some(handle) => b.with_live(
                    handle,
                    player.ruleset().judge.lock,
                    player.ruleset().gauge.life(),
                ),
                None => b,
            })
        }
        None => None,
    };
    // Later than a live stage's late join: forfeited at once, the
    // stage watched from where the room has it.
    let late_watch = live_start.is_some_and(|l| l.late)
        && battle
            .as_mut()
            .is_some_and(|b| b.forfeit_now(song_offset, player));
    if late_watch {
        player.quit_at(song_offset);
    }
    // DEVELOPMENT ONLY: a section of battle shocks in the stage's
    // play and each CPU's (`--mp-dev-mines`, `mpdevmines=`).
    if let Some(b) = battle.as_mut()
        && let Some(beat) = b.setup().dev_mines_at_beat
    {
        let seed = b.setup().stage.0;
        // None fit from there: none (the debug state says so).
        if let Some(section) =
            crate::battle::dev_shocks(player, song, chart_index, beat, seed)
        {
            b.dev_shocks(&section, song_offset);
        }
    }
    Ok((battle, late_watch))
}

/// The play's announcer on the music's `timing` (its first note the first
/// judged one `player` reaches): a stage's voice where `battle` plays one,
/// a staged play's where `staging` stages one, no player's past (`Outlook`)
/// for a replay or an autoplayed play. What a play that may be kept sees
/// and says is kept for its announcer log; a replay says its kept play's
/// `told` log.
#[allow(clippy::too_many_arguments)]
fn announcer_for<B>(
    config: &SessionConfig,
    timing: Timing,
    player: &Player,
    battle: Option<&Battle>,
    staging: Option<&Staging>,
    auto_play: bool,
    told: Option<AnnouncerLog>,
    ahead: Option<crate::announcer::ahead::Ahead>,
) -> Announcer<B> {
    let song_offset = timing.offset;
    // The announcer, on the music's timeline: its first note is the
    // first judged one the play reaches.
    let first_note = player
        .judge()
        .notes()
        .iter()
        .filter(|n| n.judgeable && n.seconds >= song_offset)
        .map(|n| n.seconds)
        .reduce(f64::min);
    // A play of one's own (a replay, a playtest, a studio's scene too),
    // never a stage or calibration.
    let own = battle.is_none() && config.opponents.is_none() && config.calibration.is_none();
    // What the player's past says before it: never for a replay or an
    // autoplayed play.
    let outlook = config
        .outlook
        .as_ref()
        .filter(|_| config.replay.is_none() && !auto_play);
    // Its director's place by what the play is for (round EA, B5,
    // proposed): a replay's, a calibration test's (which says nothing),
    // else a play's (a stage's, below).
    let place = if config.calibration.is_some() {
        ddi_voice_director::Place::Calibration
    } else if config.replay.is_some() {
        ddi_voice_director::Place::Replay
    } else {
        ddi_voice_director::Place::Play
    };
    let announcer = Announcer::new(
        config.calibration.is_none(),
        config.voice_volume,
        outlook.and_then(|o| o.prior),
        timing,
        first_note,
    )
    .deciding_in(place)
    .at_level(config.announcer_level());
    let announcer = if config.restart {
        announcer.restarted()
    } else {
        announcer
    };
    // What the outlook says, for a pack's `when` (round S7a): as its
    // prior.
    let announcer = announcer.knowing(outlook);
    // The comeback (round S3a, O12): a play of one's own.
    let announcer = if own {
        announcer.with_comeback(crate::announcer::comeback_watch(player, song_offset))
    } else {
        announcer
    };
    // What the remarks are read against (round E5b, the experimental
    // settings' choice), decided once here: by part only in a Freeplay
    // play of a person's own (it has an outlook: never a replay or
    // autoplay; no scene, playtest or solo CPU) under DDI, its remarks
    // said, at 1x as written; else today's bands to its end.
    let options = player.options();
    let decided = config.remarks.decide(
        own && outlook.is_some()
            && staging.is_none()
            && config.start.is_none()
            && config.cpu.is_none(),
        player.ruleset().is_ddi(),
        config.announcer_level() != ddi_voice_director::Level::None,
        options.clock.rate == 1.0 && options.transform == Default::default(),
    );
    crate::announcer::evaluation::log_decided(&decided, config.remarks.parts_found());
    // The hidden evaluation's remarks in place of the life's hot and good
    // comments (round S4b, O14, O15): a play of one's own under DDI.
    let announcer = if own && player.ruleset().is_ddi() {
        announcer.with_evaluation(decided)
    } else {
        announcer.with_remarks_decided(decided)
    };
    let announcer = announcer.with_ahead(ahead);
    // The chart's trouble spots (round S6b, C3): a play of one's own its
    // outlook hands them (never autoplay or a replay, which have none of
    // the player's), or a studio's scene staged with some.
    let spots = match staging {
        Some(s) => s.spots,
        None => outlook.and_then(|o| o.spots),
    }
    .filter(|_| own);
    let announcer = announcer.with_spots(spots.as_ref(), player);
    // A play that may be kept (`Purpose::keeps`, and autoplayed ones,
    // kept as such), or a kept play's replay.
    let announcer = match told {
        Some(log) => announcer.replaying(log),
        None if config.replay.is_none()
            && config.calibration.is_none()
            && config.cpu.is_none()
            && config.start.is_none()
            && battle.is_none()
            && staging.is_none() =>
        {
            announcer.logged()
        }
        None => announcer,
    };
    // A stage's voice: opened by the battle, its routine left out.
    let announcer = match battle {
        Some(b) => announcer.in_stage(b.setup().opening()),
        None => announcer,
    };
    // A staged play has danced already where a note came before its
    // start (no ready, no here we go), its combo given.
    match staging {
        Some(s) => {
            let danced = player
                .judge()
                .notes()
                .iter()
                .any(|n| n.judgeable && n.seconds < song_offset);
            let announcer = announcer.staged(danced, player.combo());
            // A studio's scene: its remarks when it says.
            let announcer = match s.example {
                Some(_) => announcer.with_ahead(crate::announcer::ahead::Ahead::opening(s.remarks)),
                None => announcer,
            };
            announcer.for_example(s.example)
        }
        None => announcer,
    }
}

fn pad_controls(
    controls: &ControlBindings,
    connected: &[ConnectedPad],
) -> (PadControls, PadControls) {
    let ids = controls
        .pads
        .iter()
        .map(|p| &p.id)
        .chain(connected.iter().map(|c| &c.id));
    let pick = |pick: fn(PadBindings) -> Option<String>| {
        let mut out: PadControls = ids
            .clone()
            .filter_map(|id| {
                let standard = connected.iter().any(|c| c.id == *id && c.standard);
                Some((id.clone(), pick(controls.pad(id, standard)?)?))
            })
            .collect();
        out.sort();
        out.dedup();
        out
    };
    (pick(|p| p.back), pick(|p| p.start))
}

/// A play's bindings: the saved ones for the layout and the touch columns,
/// which follow the layout whatever its lane count.
pub fn play_bindings(
    controls: &ControlBindings,
    layout: &Layout,
    connected: &[ConnectedPad],
) -> Bindings {
    let mut b = controls.resolve(layout, connected);
    for lane in 0..layout.lanes.len() as u8 {
        b.bind(BindingDevice::Touch, &format!("lane:{lane}"), lane);
    }
    b
}

mod cover;
mod presses;
pub mod purpose;
mod records;
pub use records::rounded;
pub mod song_end;
pub use song_end::{SongEnd, SongEndChoice};
pub mod staging;
pub use purpose::Purpose;
pub mod watch;
pub use staging::{How, Staging, Touch};
pub use watch::{
    GRID_PAGE, TOUCH_PAGE_SEAT, TOUCH_SKIP_CONTROL, TOUCH_WATCH_ALL, TOUCH_WATCH_CONTROL,
    WATCH_END_HOLD, WATCH_HINT_SECONDS, WatchView, Watching,
};
#[cfg(test)]
mod tests;
