//! The options screen on the player's settings (plan `ui-core`,
//! step 6.3): every setting as a row of [`OptionsData`], each change
//! applied to [`Settings`] and saved, and the actions (bind, reset,
//! export, the volume sample) named for the shell. Pure: the shell says
//! what only it knows ([`World`]: the noteskins, the controllers
//! connected, the library's counts) and carries out what only it can
//! ([`Act`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use crate::state::settings::HandLayout;
use ddi_chart::Layout;
use ddi_engine::rules::danoni::JudgeRange;
use ddi_engine::rules::ddr::DdrGauge;
use ddi_engine::rules::presets::{HoldStyle, RulesetMode};
use ddi_engine::rules::{FailType, JUDGE_SCALES, LIFE_SCALES, LifeType, StepManiaOptions};
use ddi_engine::scroll::SpeedSource;
use ddi_engine::{
    Appearance, AtOnce, ConnectedPad, CoverMode, FieldPlace, LaneCover, PadUse, ScrollAction,
    TimingCut, Turn,
};
use ddi_platform::DeviceId;

use super::data::{
    OptionDef, OptionKind, OptionSection, OptionsData, Platform, lane_name, style_name, trim_number,
};
use super::options::CALIBRATE;
use super::options_levels::{CHANGED, EXPERIMENTAL, SHOW_ADVANCED};
use crate::state::bind::Bound;
use crate::state::settings::{
    AnnouncerLines, BUILT_IN_ANNOUNCER, BUNDLED, BackgroundFrame, CenterVersions, ChartRatings,
    CursorStyle, FIELD_FILTERS, GeneratedBackground, Graphics, INFINITO, JudgmentWords, Level,
    OpponentFields, PadBindings, Palette, ParamValue, ReducedMotion, RoomAhead, SONG_END_FADES,
    START_COUNTDOWNS, ScoreDisplay, Settings, SongEnding, SoundOutput, SoundOutputs, StageResults,
    VideoMode, slider_to_volume, volume_to_slider,
};
use crate::state::sound_check;
use ddi_l10n::UiText;
use ddi_l10n::msg::{common, options as m};
use ddi_library::announcer::pool::{self, LanguageChoice, Offered};
use ddi_noteskin::params::{Kind as ParamKind, Parameter};

/// The row whose button judges the kept plays again under the rules
/// chosen ([`Act::Rejudge`]).
pub const REJUDGE: &str = "rejudge";

/// The volume sample.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sample {
    /// No song to play it with.
    #[default]
    None,
    Ready,
    Playing,
}

/// What the system says of reduced motion, as the shell knows it (round
/// PX-M): Reduced motion's "As the system" says it in words and draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SystemMotion {
    /// Nothing told (the records' worlds): "As the system" alone.
    #[default]
    Untold,
    /// The shell cannot ask the system (desktop): "As the system" then
    /// moves as Off does, and says so.
    Unknown,
    /// The system's setting now: whether it asks for less motion (the
    /// web's `prefers-reduced-motion`, followed while Settings is open).
    Known(bool),
}

impl From<Option<bool>> for SystemMotion {
    /// What the shell read of the system: whether it asks for less motion,
    /// `None` where it cannot ask.
    fn from(read: Option<bool>) -> SystemMotion {
        match read {
            Some(reduce) => SystemMotion::Known(reduce),
            None => SystemMotion::Unknown,
        }
    }
}

impl SystemMotion {
    /// Whether "As the system" reduces motion now.
    pub fn reduces(self) -> bool {
        self == SystemMotion::Known(true)
    }
}

/// The sound output's row.
pub const SOUND_OUTPUT: &str = "sound_output";

/// One of the sound outputs' row's choices
/// ([`OptionsModel::output_choices`]).
#[derive(Clone, Debug, PartialEq)]
pub struct OutputChoice {
    /// `None`: the system's default.
    pub output: Option<SoundOutput>,
    pub label: String,
    /// Under its name on its tile, and on the row's card where chosen.
    pub note: String,
}

/// What the shell knows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct World {
    /// Whose wording (the shell's platform: desktop keeps nothing of
    /// its own to remove, and saves the export to a file).
    pub platform: super::data::Platform,
    /// The noteskins one can choose `(key, name)`: bundled, then imported.
    pub noteskins: Vec<(String, String)>,
    /// Whether [`World::noteskins`] lists them all (desktop's folders'
    /// are walked after the screen opens).
    pub noteskins_listed: bool,
    /// The announcers one can choose `(key, name)`: ours (their keys
    /// `bundled:`, `ddi_library::announcer::bundled_key`), then the
    /// imported (the web) or the song folders' (desktop), by name.
    pub announcers: Vec<(String, String)>,
    /// Those made in the announcer studio on desktop (their keys), which
    /// can be removed.
    pub made_announcers: Vec<String>,
    /// What each announcer offers the player (its languages, its names in
    /// each), by key (`ddi_library::announcer::Kept::offered`): the rows
    /// under the one chosen.
    pub announcer_offers: std::collections::BTreeMap<String, Offered>,
    /// The default skin's Lua is off for the session.
    pub default_lua_off: bool,
    /// The parameters skins declare (plan `skin-parameters`),
    /// by key; Infinito's are known without it.
    pub skin_parameters: std::collections::BTreeMap<String, Vec<Parameter>>,
    /// Layouts the library has charts for (offered for bindings).
    pub library_styles: Vec<Layout>,
    /// The controllers connected, one by one.
    pub connected: Vec<ConnectedPad>,
    /// What controller hints are drawn from (the UI's, `options_shell`
    /// keeps it fresh): the lane cover's help names the Start bound.
    pub hints: std::rc::Rc<crate::controller_hints::Hints>,
    /// Whether the platform reads controllers at all.
    pub pads_supported: bool,
    pub sample: Sample,
    /// Imported songs, shared background images, plays kept.
    pub imported: usize,
    pub shared: usize,
    pub plays: usize,
    /// An import runs (nothing is removed meanwhile).
    pub importing: bool,
    /// Plays are being imported (the history's row says so).
    pub importing_plays: bool,
    /// The play history is still being read (desktop reads it on a
    /// thread at the start, round DS-A): its rows say so and offer
    /// nothing until it is in.
    pub reading_plays: bool,
    /// The song folders the library reads in place (desktop), and what
    /// the last scan found; `None` where songs are imported instead (the
    /// web).
    pub folders: Option<Vec<String>>,
    pub library_note: String,
    /// The server the uploads go to, which the Sharing section shows
    /// while sharing by link is on (`Settings::sharing_on`).
    pub share_url: String,
    /// Whether [`World::share_url`] is one the player gave (desktop's
    /// `DDI_API_URL`, the web page's `__DDI_API_URL`) rather than the
    /// game's own: the Server card says Custom, else Default (round PN).
    pub share_url_custom: bool,
    /// The browser sends the Global Privacy Control signal
    /// (`navigator.globalPrivacyControl`): no error report is sent, and
    /// the row says so.
    pub privacy_signal: bool,
    /// The person's Twitch access as the online state last read it (round
    /// TW1b, plan `multiplayer-twitch` A4): Data's "Twitch access"
    /// row.
    pub twitch: TwitchRow,
    /// Sections the shell adds after the model's own, their rows' levels
    /// as given (plan `ui-levels`: an Advanced section, as
    /// desktop's Plugins page will be, shows at Advanced alone).
    pub sections: Vec<OptionSection>,
    /// The system's reduced motion (round PX-M).
    pub system_motion: SystemMotion,
    /// The computer's sound outputs (desktop), listed on a thread as
    /// Settings opens and as their row's choices do; none before they
    /// were listed once: an output chosen is not said to be missing then.
    pub outputs: Option<SoundOutputs>,
    /// Counts its copies ([`WORLD_COPIES`]), for the tests that count them.
    #[cfg(test)]
    pub(crate) copies: WorldCopies,
}

/// A [`World`]'s copies counted on this thread ([`WORLD_COPIES`]).
#[cfg(test)]
#[derive(Debug, Default, PartialEq)]
pub(crate) struct WorldCopies;

#[cfg(test)]
impl Clone for WorldCopies {
    fn clone(&self) -> Self {
        WORLD_COPIES.set(WORLD_COPIES.get() + 1);
        WorldCopies
    }
}

impl World {
    /// Equal but for the controller hints, which word the rows (the lane
    /// cover's help) and never choose their values: what the rows'
    /// defaults are kept by (`OptionsModel::default_values`). Every field
    /// is named, so a new one is compared too.
    fn same_but_hints(&self, o: &World) -> bool {
        let World {
            platform,
            noteskins,
            noteskins_listed,
            announcers,
            made_announcers,
            announcer_offers,
            default_lua_off,
            skin_parameters,
            library_styles,
            connected,
            hints: _,
            pads_supported,
            sample,
            imported,
            shared,
            plays,
            importing,
            importing_plays,
            reading_plays,
            folders,
            library_note,
            share_url,
            share_url_custom,
            privacy_signal,
            twitch,
            sections,
            system_motion,
            outputs,
            #[cfg(test)]
                copies: _,
        } = self;
        *platform == o.platform
            && *noteskins == o.noteskins
            && *noteskins_listed == o.noteskins_listed
            && *announcers == o.announcers
            && *made_announcers == o.made_announcers
            && *announcer_offers == o.announcer_offers
            && *default_lua_off == o.default_lua_off
            && *skin_parameters == o.skin_parameters
            && *library_styles == o.library_styles
            && *connected == o.connected
            && *pads_supported == o.pads_supported
            && *sample == o.sample
            && *imported == o.imported
            && *shared == o.shared
            && *plays == o.plays
            && *importing == o.importing
            && *importing_plays == o.importing_plays
            && *reading_plays == o.reading_plays
            && *folders == o.folders
            && *library_note == o.library_note
            && *share_url == o.share_url
            && *share_url_custom == o.share_url_custom
            && *privacy_signal == o.privacy_signal
            && *twitch == o.twitch
            && *system_motion == o.system_motion
            && *outputs == o.outputs
            && *sections == o.sections
    }

    /// Whether row `id` is one of a section the shell adds
    /// ([`World::sections`]): the shell's to carry out
    /// (`super::options_shell::OptionsPlatform::section_row`).
    pub fn has_row(&self, id: &str) -> bool {
        self.sections
            .iter()
            .flat_map(|s| &s.options)
            .any(|o| o.id == id)
    }
}

/// The person's Twitch access, for Data and privacy's row: signed in or not, the
/// features it grants (`bans`, `blocks`, `chat`), whose account, and
/// whether that is known (round PC).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TwitchRow {
    pub signed_in: bool,
    pub features: Vec<String>,
    pub login: String,
    pub status: TwitchStatus,
}

/// Whether the device knows who is signed in (round PC): what is not
/// known yet is never shown as signed out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TwitchStatus {
    /// Read from the server (or signed out, which the device knows).
    #[default]
    Known,
    /// Being asked.
    Checking,
    /// Asked, and the server did not answer.
    Unreachable,
    /// Not asked on this device yet (the web, where nothing here says it
    /// was signed in): asked at the row's press.
    Unasked,
}

impl TwitchRow {
    pub fn connected(&self) -> bool {
        self.signed_in && !self.features.is_empty()
    }

    /// Whether the access grants `feature` (`bans`, `blocks`, `chat`).
    pub fn grants(&self, feature: &str) -> bool {
        self.signed_in && self.features.iter().any(|f| f == feature)
    }

    /// The features in words, in the list's order.
    fn words(&self) -> String {
        use ddi_l10n::msg::twitch as t;
        let mut out: Vec<String> = Vec::new();
        for (f, w) in [
            ("bans", t::feature_bans as fn() -> UiText),
            ("blocks", t::feature_blocks),
            ("chat", t::feature_chat),
        ] {
            if self.features.iter().any(|g| g == f) {
                out.push(w().into());
            }
        }
        out.join(", ")
    }
}

/// What a confirmation is for.
#[derive(Clone, Debug, PartialEq)]
pub enum Reset {
    /// The person's Twitch access (round TW1b): deleted on the server and
    /// revoked at Twitch.
    Twitch,
    /// Every setting (device calibrations too) but the songs' offsets.
    Settings,
    /// Imported songs, their files and offsets, imported noteskins and
    /// announcers, and shared images.
    Songs,
    /// Both, and the bundled songs' offsets: like a first visit.
    Everything,
    /// An imported noteskin (its key).
    Noteskin(String),
    /// An imported announcer (its key).
    Announcer(String),
    /// Every play kept (the bests go with them).
    History,
    /// A section's Advanced rows changed from their defaults, back to
    /// them (its id), from its count at Basic.
    Advanced(String),
}

impl Reset {
    /// The confirmation's title, text and button.
    pub fn texts(&self, model: &OptionsModel) -> (String, String, String) {
        let plays = model.world.plays;
        let (title, body, yes) = match self {
            Reset::Twitch => (
                ddi_l10n::msg::twitch::confirm(),
                ddi_l10n::msg::twitch::confirm_body(),
                ddi_l10n::msg::twitch::disconnect(),
            ),
            Reset::Settings => (
                m::confirm_settings(),
                m::confirm_settings_body(),
                m::confirm_settings_button(),
            ),
            // Desktop reads song folders in place: they are forgotten,
            // never deleted.
            Reset::Songs if model.world.folders.is_some() => (
                m::confirm_folders(),
                m::confirm_folders_body(model.world.folders.as_ref().map_or(0, Vec::len)),
                m::confirm_folders_button(),
            ),
            Reset::Songs => (
                m::confirm_songs(),
                m::confirm_songs_body(model.world.imported, model.world.shared),
                m::confirm_songs_button(),
            ),
            Reset::Everything => (
                m::confirm_everything(),
                m::confirm_everything_body(model.songs_wording(), plays),
                m::confirm_everything_button(),
            ),
            Reset::History => (
                m::confirm_history(),
                m::confirm_history_body(plays),
                m::confirm_history_button(),
            ),
            Reset::Noteskin(key) => {
                let skin = model.skin_name(Some(key));
                (
                    m::confirm_noteskin(),
                    if crate::state::settings::is_pump_skin(key) {
                        m::confirm_pump_noteskin_body(&skin)
                    } else {
                        m::confirm_noteskin_body(&skin)
                    },
                    m::confirm_noteskin_button(),
                )
            }
            Reset::Advanced(section) => (
                m::confirm_advanced(),
                m::confirm_advanced_body(
                    model.changed_count_in(section),
                    model.section_name(section),
                ),
                m::confirm_advanced_button(),
            ),
            Reset::Announcer(key) => (
                m::confirm_announcer(),
                m::confirm_announcer_body(model.announcer_name(key), model.world.platform.l10n()),
                m::confirm_announcer_button(),
            ),
        };
        (title.into(), body.into(), yes.into())
    }
}

/// The play history's buttons: Export and Reset with plays kept, Import
/// unless one runs.
fn history_buttons(plays: usize, importing: bool) -> &'static [HistoryButton] {
    use HistoryButton::*;
    match (plays, importing) {
        (0, false) => &[Import],
        (0, true) => &[],
        (_, false) => &[Export, Import, Reset],
        (_, true) => &[Export],
    }
}

/// A button of the play history's row, as [`OptionsModel::action`] tells
/// them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HistoryButton {
    Export,
    Import,
    Reset,
}

impl HistoryButton {
    fn label(self) -> UiText {
        match self {
            HistoryButton::Export => m::history_export(),
            HistoryButton::Import => m::history_import(),
            HistoryButton::Reset => m::history_reset(),
        }
    }
}

/// A button of a controller's row, as [`OptionsModel::action`] tells them
/// apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PadButton {
    Bind,
    Clear,
    Defaults,
    Forget,
    /// What the system says of it (round PC), at Advanced alone.
    Details,
}

impl PadButton {
    fn label(self) -> UiText {
        match self {
            PadButton::Bind => m::pad_bind(),
            PadButton::Clear => m::pad_clear(),
            PadButton::Defaults => m::pad_defaults(),
            PadButton::Forget => m::pad_forget(),
            PadButton::Details => m::pad_details(),
        }
    }
}

/// A button of a controller's lane row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LaneButton {
    /// One more control for the lane (its next press).
    Add,
    Clear,
}

impl LaneButton {
    fn label(self) -> UiText {
        match self {
            LaneButton::Add => m::pad_lane_add(),
            LaneButton::Clear => m::pad_lane_clear(),
        }
    }
}

/// What a change asks of the shell, beyond showing the rows again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Nothing more.
    Plain,
    /// The volume changed: the sample follows it.
    Volume,
    /// The announcer or its volume changed: a line is spoken.
    Announce,
    /// The UI's language changed: the screens are built again in it.
    Language,
    /// Reduced motion changed: followed at once.
    Motion,
}

/// What an action asks of the shell.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Done here (the rows changed).
    Done,
    /// Nothing (a row that only says something).
    Nothing,
    /// The guided binding, for a device or the next one pressed.
    Bind(Option<DeviceId>),
    /// Who is signed in asked of the server now (round PC, Twitch
    /// access's Check).
    CheckTwitch,
    /// A controller's Details (round PC): what the system says of it.
    PadDetails(Box<super::options_pad_details::PadDetails>),
    /// One more key for a lane of the keyboard.
    AddKey(usize),
    /// One more control for a lane of controller `id` (its next press).
    AddButton {
        id: String,
        lane: usize,
    },
    /// Start or stop the volume sample (in the gesture).
    Sample,
    /// Download the play history.
    Export,
    /// Judge the kept plays again under the rules chosen now.
    Rejudge,
    /// Import plays from an export (the platform's picker, inside the
    /// press).
    ImportPlays,
    /// Ask first, then [`OptionsModel::reset`] (and the shell's part).
    Confirm(Reset),
    /// Calibration (its own screen).
    Calibrate,
    /// The announcer studio (its own page).
    Studio,
    /// The experimental settings (their own screen,
    /// `super::experimental`).
    Experimental,
    /// Autoplay a bundled song (on WebGL2).
    Demo {
        gl: bool,
    },
    /// Add a song folder (the platform's picker), forget one (by its
    /// place in the list), or read them all again (desktop).
    AddFolder,
    RemoveFolder(usize),
    Rescan,
    /// Ask for the upload token (a dialog with a text field).
    ShareToken,
    /// Open the shares dialog (the shell reads the listing into it).
    ListShares,
    /// Troubleshooting's Diagnostics: its dialog, from what the platform
    /// says ([`super::options_shell::OptionsPlatform::diagnostics`]).
    Diagnostics,
    /// Open the privacy note's page (`credits::privacy_url`; in the
    /// press, the browser opening a tab only from one).
    Privacy,
    /// Open the terms of use's page (`credits::terms_url`), the same way.
    Terms,
    /// A room's in Settings (round ST3): a question first, or its CPU
    /// opponents' roster (`super::options_room::RoomAct`).
    Room(super::options_room::RoomAct),
}

#[cfg(test)]
thread_local! {
    /// How many times every row was made ([`OptionsModel::sections`]) on
    /// this thread, for the tests that count them.
    pub(crate) static SECTIONS_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times the screen's rows were made ([`OptionsModel::data_at`]).
    pub(crate) static DATA_BUILT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times a [`World`] was copied.
    pub(crate) static WORLD_COPIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many copies of the model were made to preview a change
    /// ([`OptionsModel::bare`]).
    pub(crate) static MODELS_COPIED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub struct OptionsModel {
    pub settings: Settings,
    pub world: World,
    /// The layout whose bindings the controls show (not saved).
    pub bind_layout: Layout,
    /// What the last action did.
    pub notice: String,
    /// The layout the field's preview shows (not saved; `None`: the
    /// style chosen).
    pub preview_layout: Option<String>,
    /// Changes are not saved (the start prompt's play options,
    /// `super::prompt_options`).
    pub transient: bool,
    /// A row the screen focuses once (a section's Show), taken by the next
    /// [`OptionsModel::data`].
    focus: std::cell::Cell<Option<(String, String)>>,
    /// [`OptionsModel::default_values`] as last made, with what they were
    /// made from: made again only when that changed.
    defaults: RefCell<Option<(DefaultsFrom, Defaults)>>,
    /// Advanced rows shown at Basic for this visit to Settings, opened
    /// from the find field ([`OptionsModel::reveal`]): kept in their
    /// sections until Settings is left.
    revealed: RefCell<Vec<String>>,
    /// The room the player is in, where Settings was opened from it
    /// (round ST3): This room's section, its rules as changed and not
    /// applied (`super::options_room`).
    pub room: Option<super::options_room::RoomPart>,
}

/// Each row's value under the default settings, by id
/// ([`OptionsModel::default_values`]).
type Defaults = Rc<HashMap<String, usize>>;

/// What the rows' values under the default settings are made from
/// ([`OptionsModel::default_values`]): the world, the layouts and what of
/// the thread's they read (the language and level the rows are worded at,
/// this device's Room songs ahead, an address's hidden options).
struct DefaultsFrom {
    world: World,
    bind_layout: Layout,
    preview_layout: Option<String>,
    thread: DefaultsThread,
}

/// What of the thread's [`DefaultsFrom`] holds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DefaultsThread {
    language: &'static str,
    advanced: bool,
    room_ahead: RoomAhead,
    given: [Option<bool>; 3],
}

impl DefaultsThread {
    fn now() -> DefaultsThread {
        DefaultsThread {
            language: ddi_l10n::current().tag,
            advanced: ddi_l10n::advanced(),
            room_ahead: crate::state::settings::device_room_ahead(),
            given: crate::state::experimental::Switch::ALL.map(crate::state::settings::given),
        }
    }
}

impl OptionsModel {
    pub fn new(settings: Settings, world: World) -> OptionsModel {
        let mut m = OptionsModel::bare(settings, world, Layout::dance_single(), None);
        m.transient = false;
        m.follow_style();
        m
    }

    /// A model of `settings` in `world` that changes nothing stored (a
    /// picture's: Show advanced settings' cards, round PX-J).
    pub fn transient(settings: Settings, world: World) -> OptionsModel {
        OptionsModel::bare(settings, world, Layout::dance_single(), None)
    }

    /// A model of `settings` in `world`, its layouts given, out of any
    /// room and nothing focused, revealed or kept: transient (a copy that
    /// changes nothing stored), unless made otherwise.
    fn bare(
        settings: Settings,
        world: World,
        bind_layout: Layout,
        preview_layout: Option<String>,
    ) -> OptionsModel {
        #[cfg(test)]
        MODELS_COPIED.set(MODELS_COPIED.get() + 1);
        OptionsModel {
            settings,
            world,
            bind_layout,
            notice: String::new(),
            preview_layout,
            transient: true,
            focus: Default::default(),
            defaults: Default::default(),
            revealed: Default::default(),
            room: None,
        }
    }

    /// Settings opened from a room (round ST3): This room its first
    /// section, the room's own rules and settings.
    pub fn with_room(mut self, room: crate::state::room::SharedRoom) -> OptionsModel {
        self.room = Some(super::options_room::RoomPart::new(room));
        self
    }

    /// How many of the room's rules were changed and not applied (none
    /// out of a room).
    pub fn room_pending(&self) -> usize {
        self.room.as_ref().map_or(0, super::options_room::RoomPart::pending)
    }

    /// The bindings shown are the style's, once the layouts are known.
    pub fn follow_style(&mut self) {
        let style = self.settings.style.clone();
        if let Some(l) = self.bind_layouts().into_iter().find(|l| l.id == style) {
            self.bind_layout = l;
        }
    }

    /// Layouts the bindings offer: StepMania's, then the library's.
    pub fn bind_layouts(&self) -> Vec<Layout> {
        let mut layouts = Layout::builtins();
        for l in &self.world.library_styles {
            if !layouts.iter().any(|x| x.id == l.id) {
                layouts.push(l.clone());
            }
        }
        if !layouts.iter().any(|l| l.id == self.bind_layout.id) {
            layouts.push(self.bind_layout.clone());
        }
        layouts
    }

    /// The controllers the controls list: connected ones (identical ones
    /// once, with how many), then saved ones, most recently used first.
    /// `(id, standard, count)`.
    /// The family each of controller `j`'s Button hints' choices draws
    /// its buttons as, in their order (round ST5's picture chooser): Auto
    /// the one detected (Generic for one not connected).
    pub fn pad_style_families(&self, j: usize) -> Option<Vec<crate::controller_hints::Family>> {
        use crate::controller_hints::{Family, Style, detect};
        let (id, _, _) = self.pads().into_iter().nth(j)?;
        let auto = self
            .world
            .connected
            .iter()
            .find(|p| p.id == id)
            .map_or(Family::Generic, |p| detect(p).0);
        Some(
            Style::ALL
                .iter()
                .map(|s| match s {
                    Style::Auto => auto,
                    Style::Xbox => Family::Xbox,
                    Style::PlayStation => Family::PlayStation,
                    Style::Nintendo => Family::Nintendo,
                    Style::Generic => Family::Generic,
                })
                .collect(),
        )
    }

    pub fn pads(&self) -> Vec<(String, bool, usize)> {
        let mut pads: Vec<(String, bool, usize)> = Vec::new();
        for p in &self.world.connected {
            match pads.iter_mut().find(|(id, _, _)| *id == p.id) {
                Some(c) => c.2 += 1,
                None => pads.push((p.id.clone(), p.standard, 1)),
            }
        }
        let mut saved: Vec<&PadBindings> = self
            .settings
            .controls
            .pads
            .iter()
            .filter(|p| !pads.iter().any(|(id, _, _)| *id == p.id))
            .collect();
        saved.sort_by(|a, b| b.last_seen.total_cmp(&a.last_seen));
        pads.extend(saved.into_iter().map(|p| (p.id.clone(), false, 0)));
        for id in self.settings.controller_styles.keys() {
            if !pads.iter().any(|p| &p.0 == id) {
                pads.push((id.clone(), false, 0));
            }
        }
        pads
    }

    /// The names the controls give the controllers [`Self::pads`] lists,
    /// in its order (round PC: `controller_hints::pad_names`, short, two
    /// alike told apart by a number).
    pub fn pad_names(&self) -> Vec<UiText> {
        let pads: Vec<ConnectedPad> = self
            .pads()
            .into_iter()
            .map(|(id, standard, _)| {
                let connected = self.world.connected.iter().find(|p| p.id == id).cloned();
                connected.unwrap_or(ConnectedPad {
                    vendor_product: None,
                    id,
                    index: u32::MAX,
                    standard,
                })
            })
            .collect();
        crate::controller_hints::pad_names(&pads)
    }

    /// Controller `id`'s name as the controls give it ([`Self::pad_names`]).
    pub fn pad_name_of(&self, id: &str) -> UiText {
        let at = self.pads().iter().position(|(i, _, _)| i == id);
        at.and_then(|j| self.pad_names().into_iter().nth(j))
            .unwrap_or_else(|| {
                crate::controller_hints::pad_name(&ConnectedPad {
                    vendor_product: None,
                    id: id.into(),
                    index: u32::MAX,
                    standard: false,
                })
            })
    }

    /// The noteskin chosen, by name.
    pub fn skin_name(&self, key: Option<&str>) -> String {
        match key {
            None | Some(INFINITO) => "Infinito".into(),
            Some(k) => self
                .world
                .noteskins
                .iter()
                .find(|(key, _)| key == k)
                .map_or_else(|| k.to_string(), |(_, n)| n.clone()),
        }
    }

    /// An announcer's name (its key when it is not listed): its own in the
    /// UI's language where it declares one (the built-in's "Mr. Clank",
    /// "ガキンさん": data, not a translation).
    pub fn announcer_name(&self, key: &str) -> String {
        if let Some(name) = self
            .world
            .announcer_offers
            .get(key)
            .and_then(|o| o.name(ddi_l10n::current().tag))
        {
            return name.to_string();
        }
        if let Some((_, n)) = self.world.announcers.iter().find(|(k, _)| k == key) {
            return n.clone();
        }
        // The built-in's own name before the shell has listed it (round
        // PX-B: never its key).
        if key == ddi_library::announcer::BUILT_IN {
            return ddi_library::announcer::built_in_name(ddi_l10n::current().tag);
        }
        key.to_string()
    }

    /// The rows, at the level the settings say.
    pub fn data(&self) -> OptionsData {
        self.data_at(self.settings.level)
    }

    /// The rows at `level` (plan `ui-levels`): every one at
    /// Advanced; at Basic the Basic ones, each section ending with a row
    /// counting its Advanced rows changed from their defaults (Reset,
    /// Show), and a section with neither left out. Hidden rows keep their
    /// effect.
    pub fn data_at(&self, level: Level) -> OptionsData {
        #[cfg(test)]
        DATA_BUILT.set(DATA_BUILT.get() + 1);
        if let Some(room) = &self.room {
            room.made();
        }
        // Worded at the level shown: each message's plain wording at
        // Basic, its Advanced one at Advanced (stage 2).
        ddi_l10n::at_level(level == Level::Advanced, || self.data_worded(level))
    }

    fn data_worded(&self, level: Level) -> OptionsData {
        let s = &self.settings;
        let shown = self.preview_layout.as_deref().unwrap_or(&s.style);
        let layouts = self.bind_layouts();
        let style = layouts
            .iter()
            .find(|l| l.id == shown)
            .map_or_else(|| UiText::data(shown), |l| style_name(&l.id, &l.name));
        // A line of tags, " · " between them.
        let mut preview: Vec<String> = vec![
            UiText::data(self.skin_name(s.noteskin_for(shown))).into(),
            style.into(),
            speed_text(s.speed),
        ];
        if s.reverse {
            preview.push(m::preview_reverse().into());
        }
        if s.dancing_hand_for(shown) {
            preview.push(m::preview_standing_hand().into());
        }
        let mut sections = self.sections_with_defaults();
        // Each section's settings changed, in their homes, at either level;
        // those Basic hides, for the home's level tile.
        for s in &mut sections {
            s.changed = s
                .options
                .iter()
                .filter(|o| o.also.is_none())
                .map(OptionDef::changed_count)
                .sum();
        }
        let hidden_changed = sections
            .iter()
            .flat_map(|s| &s.options)
            .filter(|o| o.also.is_none() && o.level == Level::Advanced)
            .map(OptionDef::changed_count)
            .sum();
        if level == Level::Basic {
            let revealed = self.revealed.borrow();
            sections = sections
                .into_iter()
                .filter_map(|s| basic_view(s, &revealed))
                .collect();
        }
        let choosers = sections
            .iter()
            .flat_map(|s| &s.options)
            .filter(|o| super::options_choosers::kind(self, &o.id).is_some())
            .map(|o| o.id.clone())
            .collect();
        OptionsData {
            sections,
            choosers,
            preview_layout: Some(self.preview_layout_option(&layouts)),
            preview_whole_play: s.dancing_hand_for(shown),
            preview: preview.join(" · "),
            notice: self.notice.clone(),
            level,
            focus: self.focus.take(),
            hidden_changed,
            index: None,
            room_pending: self.room_pending(),
            // Each controller's first card (round PB: its band lit while
            // it is pressed), as `pad_rows` names it.
            pads: self
                .pads()
                .into_iter()
                .enumerate()
                .map(|(j, (id, _, _))| (format!("pad.{j}"), id))
                .collect(),
        }
    }

    /// Advanced row `id` shown at Basic for the rest of this visit (a
    /// find's result opened at Basic), focused once in its home section.
    pub fn reveal(&mut self, id: &str) {
        let home = self
            .sections()
            .into_iter()
            .find(|s| s.options.iter().any(|o| o.is_home(id)))
            .map(|s| s.id);
        if let Some(section) = home {
            let mut revealed = self.revealed.borrow_mut();
            if !revealed.iter().any(|r| r == id) {
                revealed.push(id.to_string());
            }
            self.focus.set(Some((section, id.to_string())));
        }
    }

    /// Settings left: the rows shown for the visit are hidden again.
    pub fn end_visit(&mut self) {
        self.revealed.borrow_mut().clear();
    }

    /// Every row as the find field knows it (`OptionsData::index`): each
    /// in its home alone, worded at both levels, the shown one first.
    pub fn index(&self) -> Rc<[super::data::Findable]> {
        let shown = self.settings.level == Level::Advanced;
        let worded = |advanced: bool| {
            ddi_l10n::at_level(advanced, || {
                let mut sections = self.sections_with_defaults();
                // The rows' values as their rows show them.
                for s in &mut sections {
                    s.options.retain(|o| o.also.is_none() && !o.id.starts_with(CHANGED));
                }
                sections
            })
        };
        let (now, other) = (worded(shown), worded(!shown));
        let mut index = Vec::new();
        for (s, o_s) in now.iter().zip(&other) {
            // The other wording's rows by id, the first of each.
            let mut twins = std::collections::HashMap::new();
            for t in &o_s.options {
                twins.entry(t.id.as_str()).or_insert(t);
            }
            for o in &s.options {
                // A row with no name of its own (a device's Forget) is
                // found by its neighbor's.
                if o.label.is_empty() && o.heading.is_none() {
                    continue;
                }
                let twin = twins.get(o.id.as_str());
                let label = o.name();
                index.push(super::data::Findable {
                    id: o.id.clone(),
                    section: s.id.clone(),
                    section_name: s.name.clone(),
                    group: o.group.clone(),
                    other_label: twin.map_or_else(|| label.clone(), |t| t.label.clone()),
                    label,
                    other_names: format!(
                        "{} {}",
                        o_s.name,
                        twin.map_or("", |t| t.group.as_str())
                    ),
                    value: o.value().to_string(),
                    level: o.level,
                });
            }
        }
        index.into()
    }

    /// Every section and row, as Advanced shows them: the model's rows,
    /// made in parts by topic, put where Options' tree places them
    /// (`super::options_tree`), then the shell's sections
    /// ([`World::sections`]).
    fn sections(&self) -> Vec<OptionSection> {
        #[cfg(test)]
        SECTIONS_BUILT.set(SECTIONS_BUILT.get() + 1);
        let layouts = self.bind_layouts();
        let mut parts: Vec<OptionSection> = vec![
            self.scroll(),
            self.notes(),
            self.rules(),
            self.timing(),
            self.sound(),
            self.display(),
            self.arrows(),
            self.controls(&layouts),
            self.data_section(),
        ];
        parts.extend(self.folders());
        parts.extend(self.sharing());
        // Round ST3: This room where Settings was opened from one, and
        // Battle → When you host.
        if let Some(room) = &self.room {
            parts.push(super::options_room::part(
                super::options_room::SECTION,
                room.rows(),
            ));
        }
        parts.push(super::options_room::part(
            "Hosting",
            super::options_room::host_rows(&self.settings.host_defaults()),
        ));
        // Show advanced options, Off (Basic) or On (Advanced): the tree
        // gives its place.
        parts.push(part(
            "Level",
            vec![choice(
                SHOW_ADVANCED,
                m::show_advanced(),
                on_off(),
                usize::from(self.settings.level == Level::Advanced),
                m::show_advanced_description(),
            )],
        ));
        super::options_tree::arrange(parts, &self.world.sections, self.world.platform)
    }

    /// [`Self::sections`], each row that has a value given its default
    /// where it has none of its own (a skin's and an announcer's are
    /// declared): its value under the default settings.
    fn sections_with_defaults(&self) -> Vec<OptionSection> {
        let mut sections = self.sections();
        let defaults = self.default_values();
        for o in sections.iter_mut().flat_map(|s| &mut s.options) {
            if o.default.is_none() && !matches!(o.kind, OptionKind::Actions(_)) {
                o.default = defaults.get(&o.id).copied();
            }
        }
        sections
    }

    /// Each row's value under the default settings, by id, in this world:
    /// the rows shown only under another value too (StepMania's rules,
    /// the covers' heights, the chat's rows), at their defaults. A row
    /// that is not there at the defaults (a known device) has none.
    fn default_values(&self) -> Defaults {
        let thread = DefaultsThread::now();
        if let Some((made, values)) = &*self.defaults.borrow()
            && made.thread == thread
            && made.world.same_but_hints(&self.world)
            && made.bind_layout == self.bind_layout
            && made.preview_layout == self.preview_layout
        {
            return values.clone();
        }
        let values = Rc::new(self.make_default_values());
        let from = DefaultsFrom {
            world: self.world.clone(),
            bind_layout: self.bind_layout.clone(),
            preview_layout: self.preview_layout.clone(),
            thread,
        };
        *self.defaults.borrow_mut() = Some((from, values.clone()));
        values
    }

    /// [`OptionsModel::default_values`], made.
    fn make_default_values(&self) -> HashMap<String, usize> {
        let revealing = Settings {
            ruleset: ddi_engine::rules::presets::all()
                .iter()
                .find(|r| r.id != ddi_engine::rules::ddi::ID)
                .map_or_else(String::new, |r| r.id.clone()),
            lane_cover: LaneCover {
                mode: CoverMode::HiddenSudden,
                ..LaneCover::default()
            },
            twitch_chat: ddi_chat::Level::Messages,
            dancing_hand: true,
            ..Settings::default()
        };
        let mut out = HashMap::new();
        for settings in [Settings::default(), revealing] {
            let model = OptionsModel::bare(
                settings,
                self.world.clone(),
                self.bind_layout.clone(),
                self.preview_layout.clone(),
            );
            for o in model.sections().into_iter().flat_map(|s| s.options) {
                if !matches!(o.kind, OptionKind::Actions(_)) {
                    out.entry(o.id).or_insert(o.index);
                }
            }
        }
        out
    }

    /// Section `id`'s Advanced rows changed from their defaults, as
    /// Advanced shows them.
    fn changed_in(&self, id: &str) -> Vec<OptionDef> {
        self.sections_with_defaults()
            .into_iter()
            .filter(|s| s.id == id)
            .flat_map(|s| s.options)
            .filter(|o| o.also.is_none() && o.level == Level::Advanced && o.changed_count() > 0)
            .collect()
    }

    /// How many settings section `id` counts as changed at Advanced: a
    /// row each, and the experimental settings' row each of its switches
    /// that differs ([`OptionDef::changed_count`], as [`basic_view`]).
    fn changed_count_in(&self, id: &str) -> usize {
        self.changed_in(id).iter().map(OptionDef::changed_count).sum()
    }

    /// The rows of section `id` a shell adds ([`World::sections`]) that
    /// differ from their defaults at Advanced, with their defaults: what
    /// its count's Reset asks the shell to put back (the model knows
    /// nothing of them).
    pub fn shell_changes(&self, id: &str) -> Vec<(String, usize)> {
        // A shell's section is a group of the tree's where it places it
        // (desktop's Plugins in Songs), else a section of its own.
        self.world
            .sections
            .iter()
            .filter(|s| s.id == id || super::options_tree::shell_home(&s.id) == Some(id))
            .flat_map(|s| &s.options)
            .filter(|o| o.level == Level::Advanced && o.changed_count() > 0)
            .filter_map(|o| Some((o.id.clone(), o.default?)))
            .collect()
    }

    /// The rows with these ids (a play's start prompt's), as Options shows
    /// them at Advanced (with their levels and defaults), in Options'
    /// order; their headings are Options' own.
    pub fn rows_by_id<'a>(&self, ids: &'a [&'a str]) -> impl Iterator<Item = OptionDef> + 'a {
        self.home_rows()
            .into_iter()
            .filter(move |o| ids.contains(&o.id.as_str()))
    }

    /// Every row in its home (no second showing), as Options shows them
    /// at Advanced, in Options' order: what [`Self::rows_by_id`] picks
    /// from, made once by a caller that asks for many rows' choosers
    /// (round S6B: the list drawn ahead,
    /// `super::options_choosers::entry_in`).
    pub fn home_rows(&self) -> Vec<OptionDef> {
        self.sections_with_defaults()
            .into_iter()
            .flat_map(|s| s.options)
            .filter(|o| o.also.is_none())
            .collect()
    }

    /// Section `id`'s name as it shows (its id where there is none).
    fn section_name(&self, id: &str) -> String {
        self.sections()
            .into_iter()
            .find(|s| s.id == id)
            .map_or_else(|| id.to_string(), |s| s.name)
    }

    /// Controls' rows for touch screens (plan `touch-controls`):
    /// the style, the extra button's side, then the size (round DE).
    fn touch_rows(&self) -> [OptionDef; 3] {
        let s = &self.settings;
        let style = choice(
            "touch_controls",
            m::touch_controls(),
            labels(&TOUCH_STYLES),
            pos(&TOUCH_STYLES, s.touch_controls),
            m::touch_controls_description(),
        );
        [
            style,
            choice(
                "touch_hand",
                m::touch_hand(),
                labels(&TOUCH_HANDS),
                pos(&TOUCH_HANDS, s.touch_hand),
                m::touch_hand_description(),
            ),
            choice(
                "touch_size",
                m::touch_size(),
                labels(&TOUCH_SIZES),
                pos(&TOUCH_SIZES, s.touch_size),
                m::touch_size_description(),
            ),
        ]
    }

    /// The speeds offered: ×0.25 to ×10 by 0.25, and the one stored when
    /// it is between (an older setting, a hand edit), until changed.
    fn speeds(&self) -> Vec<f64> {
        let mut v: Vec<f64> = (1..=40).map(|q| q as f64 * 0.25).collect();
        let s = self.settings.speed;
        if !v.iter().any(|x| (x - s).abs() < 1e-6) {
            let at = v.iter().position(|x| *x > s).unwrap_or(v.len());
            v.insert(at, s);
        }
        v
    }

    /// The settings the field's preview shows: these, on the layout
    /// chosen for it, without a chosen skin that is not there (as a play
    /// draws it, and the Arrows row shows it).
    pub fn preview_settings(&self) -> Settings {
        let s = self.settings.clone();
        for_preview(s, &self.world, self.preview_layout.as_ref())
    }

    /// The settings the field's preview would show with row `id` at
    /// `index` (a chooser's tile, its focused choice), the settings
    /// themselves unchanged: the row changed on a copy, as its row would
    /// change it, never saved.
    pub fn preview_settings_with(&self, id: &str, index: usize) -> Settings {
        OptionsModel::bare(
            self.settings.clone(),
            self.world.clone(),
            self.bind_layout.clone(),
            self.preview_layout.clone(),
        )
        .previewed(id, index)
    }

    /// [`Self::preview_settings_with`] apart from the model, on a copy of
    /// what it reads now (a dial's picture for each value it shows, made
    /// only once shown: round ST4).
    pub fn previewer(&self) -> Previewer {
        let (settings, world) = (self.settings.clone(), self.world.clone());
        let (bind_layout, preview_layout) = (self.bind_layout.clone(), self.preview_layout.clone());
        Rc::new(move |id, index| {
            OptionsModel::bare(
                settings.clone(),
                world.clone(),
                bind_layout.clone(),
                preview_layout.clone(),
            )
            .previewed(id, index)
        })
    }

    /// This copy's settings with row `id` changed to `index`, as the
    /// field's preview shows them ([`Self::preview_settings_with`]).
    fn previewed(mut self, id: &str, index: usize) -> Settings {
        let words = (id == "ddi.words").then(|| self.settings.judgment_words.words());
        self.change(id, index);
        // A change of the judgment words is shown from the thread's
        // choice (`ddi_l10n::judgments`): the settings' again.
        if let Some(words) = words {
            ddi_l10n::judgments::set_words(words);
        }
        let OptionsModel {
            settings,
            world,
            preview_layout,
            ..
        } = self;
        for_preview(settings, &world, preview_layout.as_ref())
    }

    fn scroll(&self) -> OptionSection {
        let s = &self.settings;
        let values = self.speeds();
        let speeds: Vec<String> = values.iter().map(|v| speed_text(*v)).collect();
        let at = values
            .iter()
            .position(|v| (v - s.speed).abs() < 1e-6)
            .unwrap_or(0);
        part(
            "Scroll",
            vec![
                row(
                    "speed",
                    m::speed(),
                    OptionKind::Stepper(speeds.into()),
                    at,
                    m::speed_description(),
                ),
                choice(
                    "speed_source",
                    m::speed_source(),
                    labels(&SPEED_SOURCES),
                    pos(&SPEED_SOURCES, s.speed_source),
                    m::speed_source_description(),
                ),
                choice(
                    "reverse",
                    m::reverse(),
                    on_off(),
                    s.reverse as usize,
                    m::reverse_description(),
                ),
                choice(
                    "scroll_action",
                    m::scroll_action(),
                    labels(&SCROLL_ACTIONS),
                    pos(&SCROLL_ACTIONS, s.scroll_action),
                    m::scroll_action_description(),
                ),
            ],
        )
    }

    /// The lane cover's description: how it moves in play, on the
    /// keyboard or the controller the hints follow.
    fn cover_description(&self) -> UiText {
        if !self.world.hints.active() {
            m::lane_cover_description_keys()
        } else {
            match self.world.hints.cover_start() {
                Some(start) => m::lane_cover_description_pad(start),
                None => m::lane_cover_description_unbound(),
            }
        }
    }

    fn notes(&self) -> OptionSection {
        let s = &self.settings;
        let t = &s.transform;
        let cut = choice(
            "cut",
            m::cut(),
            labels(&CUTS),
            pos(&CUTS, t.cut),
            m::cut_description(),
        );
        let cover = s.lane_cover;
        let mut rows = vec![
            choice(
                "turn",
                m::turn(),
                labels(&TURNS),
                pos(&TURNS, t.turn),
                m::turn_description(),
            ),
            choice(
                "appearance",
                m::appearance(),
                labels(&APPEARANCES),
                pos(&APPEARANCES, s.appearance),
                m::appearance_description(),
            ),
            choice(
                "lane_cover",
                m::lane_cover(),
                labels(&COVER_MODES),
                pos(&COVER_MODES, cover.mode),
                self.cover_description(),
            ),
        ];
        if cover.mode.sudden() {
            rows.push(cover_height(
                "cover_sudden",
                m::cover_sudden_height(),
                m::cover_sudden_description(),
                cover.sudden,
            ));
        }
        if cover.mode.hidden() {
            rows.push(cover_height(
                "cover_hidden",
                m::cover_hidden_height(),
                m::cover_hidden_description(),
                cover.hidden,
            ));
        }
        rows.extend([
            cut,
            choice(
                "simplify_onigiri",
                m::simplify_onigiri(),
                on_off(),
                s.simplify_onigiri as usize,
                m::simplify_onigiri_description(),
            ),
            choice(
                "simplify_center",
                m::simplify_center(),
                labels(&CENTER_VERSIONS),
                pos(&CENTER_VERSIONS, s.simplify_center),
                m::simplify_center_description(),
            ),
            choice(
                "at_once",
                m::at_once(),
                labels(&AT_ONCE),
                pos(&AT_ONCE, t.at_once),
                m::at_once_description(),
            ),
            choice(
                "no_stretch",
                m::no_stretch(),
                on_off(),
                t.no_stretch as usize,
                m::no_stretch_description(),
            ),
            choice(
                "no_holds",
                m::no_holds(),
                on_off(),
                t.no_holds as usize,
                m::no_holds_description(),
            ),
        ]);
        let pump_single = choice(
            "convert_pump_single",
            m::convert_pump_single(),
            on_off(),
            s.convert_pump_single as usize,
            m::convert_pump_single_description(),
        );
        rows.extend([
            pump_single,
            choice(
                "convert_five_keys",
                m::convert_five_keys(),
                on_off(),
                s.convert_five_keys as usize,
                m::convert_five_keys_description(),
            ),
        ]);
        part("Notes", rows)
    }

    fn rules(&self) -> OptionSection {
        let s = &self.settings;
        let presets = ddi_engine::rules::presets::all();
        // The rulesets keep the names their games give them.
        let names: Vec<String> = presets
            .iter()
            .map(|r| {
                if r.approximate {
                    m::ruleset_approximate(&r.name).into()
                } else {
                    UiText::data(&r.name).into()
                }
            })
            .collect();
        let at = presets.iter().position(|r| r.id == s.ruleset).unwrap_or(0);
        let gauge_at = DANONI_GAUGES
            .iter()
            .position(|(g, _)| *g == s.danoni.gauge.as_deref())
            .unwrap_or(0);
        // Dancing☆Onigiri's gauges and judge ranges, and DDR's gauges,
        // keep their games' names.
        let gauges = DANONI_GAUGES.map(|(gauge, border)| match (gauge, border) {
            (None, _) => m::danoni_gauge_first(),
            (Some(g), true) => m::danoni_gauge_border(g),
            (Some(g), false) => UiText::data(g),
        });
        let gauge = choice(
            "danoni.gauge",
            m::danoni_gauge(),
            gauges,
            gauge_at,
            m::danoni_gauge_description(),
        );
        // DDI's own rows under DDI; StepMania's under the presets that
        // take them (DDI has its own difficulty, life and holds).
        let ddi = s.ruleset == ddi_engine::rules::ddi::ID;
        let mut rows = vec![
            choice(
                "ruleset_mode",
                m::ruleset_mode(),
                labels(&RULESET_MODES),
                pos(&RULESET_MODES, s.ruleset_mode),
                m::ruleset_mode_description(),
            ),
            row(
                "ruleset",
                m::ruleset(),
                OptionKind::Choices(names),
                at,
                m::ruleset_description(),
            ),
        ];
        if ddi {
            rows.extend([
                choice(
                    "ddi.difficulty",
                    m::ddi_difficulty(),
                    labels(&DDI_DIFFICULTIES),
                    pos(&DDI_DIFFICULTIES, s.ddi.difficulty),
                    m::ddi_difficulty_description(),
                ),
                choice(
                    "ddi.boos",
                    m::ddi_boos(),
                    on_off(),
                    s.ddi.boos as usize,
                    m::ddi_boos_description(),
                ),
                choice(
                    "ddi.practice",
                    m::ddi_practice(),
                    on_off(),
                    s.ddi.practice as usize,
                    m::ddi_practice_description(),
                ),
                choice(
                    "ddi.score",
                    m::ddi_score(),
                    labels(&SCORE_DISPLAYS),
                    pos(&SCORE_DISPLAYS, s.ddi_score),
                    m::ddi_score_description(),
                ),
                {
                    let words = judgment_words();
                    choice(
                        "ddi.words",
                        m::ddi_words(),
                        words.iter().map(|w| judgment_words_label(*w)),
                        words
                            .iter()
                            .position(|w| *w == s.judgment_words)
                            .unwrap_or(0),
                        m::ddi_words_description(),
                    )
                },
            ]);
        } else {
            rows.extend([
                choice(
                    "holds",
                    m::holds(),
                    labels(&HOLD_STYLES),
                    pos(&HOLD_STYLES, s.holds),
                    m::holds_description(),
                ),
                choice(
                    "fail",
                    m::fail(),
                    labels(&FAIL_TYPES),
                    pos(&FAIL_TYPES, s.stepmania.fail),
                    m::fail_description(),
                ),
                row(
                    "life",
                    m::life_difficulty(),
                    OptionKind::Stepper(levels(LIFE_SCALES.len())),
                    level_index(s.stepmania.life),
                    m::life_difficulty_description(),
                ),
                row(
                    "judge",
                    m::judge_difficulty(),
                    // StepMania's levels, the last its Justice.
                    OptionKind::Stepper(
                        (1..=JUDGE_SCALES.len() as u8)
                            .map(|l| UiText::data(StepManiaOptions::judge_name(l)).into())
                            .collect(),
                    ),
                    level_index(s.stepmania.judge),
                    m::judge_difficulty_description(),
                ),
                choice(
                    "life_type",
                    m::life_type(),
                    labels(&LIFE_TYPES),
                    pos(&LIFE_TYPES, s.stepmania.life_type),
                    m::life_type_description(),
                ),
                row(
                    "lives",
                    m::lives(),
                    OptionKind::Stepper(levels(usize::from(StepManiaOptions::MAX_LIVES))),
                    level_index(s.stepmania.lives),
                    m::lives_description(),
                ),
                choice(
                    "ddr_gauge",
                    m::ddr_gauge(),
                    DdrGauge::ALL.iter().map(|g| match g {
                        DdrGauge::Normal => m::ddr_gauge_normal(),
                        g => UiText::data(g.name()),
                    }),
                    DdrGauge::ALL
                        .iter()
                        .position(|g| *g == s.stepmania.gauge.sanitized())
                        .unwrap_or(0),
                    m::ddr_gauge_description(),
                ),
            ]);
        }
        // The kept plays judged again under the rules chosen now.
        let plays = self.world.plays;
        let reading = self.world.reading_plays;
        rows.push(actions(
            REJUDGE,
            m::rejudge(),
            if plays == 0 || reading {
                vec![]
            } else {
                vec![m::rejudge_button()]
            },
            if reading {
                m::history_reading()
            } else if plays == 0 {
                m::history_none()
            } else {
                m::history_plays(plays)
            },
            m::rejudge_description(),
        ));
        rows.extend([
            gauge,
            choice(
                "danoni.range",
                m::danoni_range(),
                JudgeRange::ALL.map(|r| UiText::data(r.name())),
                JudgeRange::ALL
                    .iter()
                    .position(|r| *r == s.danoni.range)
                    .unwrap_or(0),
                m::danoni_range_description(),
            ),
            choice(
                "danoni.excessive",
                m::danoni_excessive(),
                [m::danoni_excessive_chart(), common::off(), common::on()],
                match s.danoni.excessive {
                    None => 0,
                    Some(false) => 1,
                    Some(true) => 2,
                },
                m::danoni_excessive_description(),
            ),
        ]);
        // When a play ends (round SE), under every ruleset; its fade
        // shown where it applies.
        rows.push(choice(
            "song_ending",
            m::song_ending(),
            labels(&SONG_ENDINGS),
            pos(&SONG_ENDINGS, s.song_ending),
            m::song_ending_description(),
        ));
        if s.song_ending == SongEnding::AfterLastNote {
            rows.push(choice(
                "song_end_fade",
                m::song_end_fade(),
                SONG_END_FADES.iter().map(|&f| {
                    if f == 0.0 {
                        common::off()
                    } else {
                        m::seconds(f)
                    }
                }),
                SONG_END_FADES
                    .iter()
                    .position(|f| (f - s.song_end_fade).abs() < 0.01)
                    .unwrap_or(0),
                m::song_end_fade_description(),
            ));
        }
        part("Rules", rows)
    }

    fn timing(&self) -> OptionSection {
        let s = &self.settings;
        // The sound output and the display in use, as the shell says: their
        // cards say so. One in use the game keeps no offset for yet plays
        // on the default, whose card says it instead; where the shell does
        // not know it (the web's sound output before a play), the card of
        // the one seen last says that.
        let in_use = super::calibration::in_use();
        let audio = DeviceMark::of(&s.audio_profiles, in_use.audio.as_deref());
        let display = DeviceMark::of(&s.display_profiles, in_use.display.as_deref());
        let default_note = |mark: DeviceMark, note: UiText| -> String {
            if mark == DeviceMark::New { note.into() } else { String::new() }
        };
        let mut rows = vec![
            actions(
                CALIBRATE,
                m::calibration(),
                [common::calibrate()],
                "",
                m::calibration_description(),
            ),
            offset(
                "audio_offset",
                m::audio_offset(),
                s.audio_offset,
                default_note(audio, m::audio_offset_in_use()),
                m::audio_offset_description(),
            ),
            offset(
                "visual_offset",
                m::visual_offset(),
                s.visual_offset,
                default_note(display, m::visual_offset_in_use()),
                m::visual_offset_description(),
            ),
        ];
        rows[1].current = audio == DeviceMark::New;
        rows[2].current = display == DeviceMark::New;
        for (kind, list, mark) in [
            ("audio", &s.audio_profiles, audio),
            ("display", &s.display_profiles, display),
        ] {
            let known: Vec<usize> = sound_check::devices(list).map(|(i, _)| i).collect();
            for (i, p) in list.iter().enumerate() {
                let marked = matches!(mark, DeviceMark::Now(n) | DeviceMark::Last(n) if n == i);
                if !marked && !known.contains(&i) {
                    continue;
                }
                let kept = if p.calibrated {
                    m::profile_calibrated()
                } else {
                    m::profile_default()
                };
                let mut row = offset(
                    &format!("profile.{kind}.{i}"),
                    if kind == "audio" {
                        m::profile_audio(device_name(p))
                    } else {
                        m::profile_display(device_name(p))
                    },
                    p.offset,
                    match mark {
                        DeviceMark::Now(n) if n == i => m::profile_in_use(kept),
                        DeviceMark::Last(n) if n == i => m::profile_used_last(kept),
                        _ => kept,
                    },
                    m::profile_description(),
                );
                row.current = mark == DeviceMark::Now(i);
                rows.push(row);
                // Its Forget is in its dial (round PX-D: `forget.<kind>.<n>`
                // pressed from there, `options_dials::forget_of`).
            }
        }
        part("Timing", rows)
    }

    fn sound(&self) -> OptionSection {
        let s = &self.settings;
        let percent = (volume_to_slider(s.volume) * 100.0).round() as usize;
        let mut volume = row(
            "volume",
            m::volume(),
            OptionKind::Slider(percents()),
            percent.min(100),
            m::volume_description(),
        );
        volume.note = decibels(s.volume);
        let mut v = vec![volume];
        let label = match self.world.sample {
            Sample::None => None,
            Sample::Ready => Some(m::sample_play()),
            Sample::Playing => Some(m::sample_stop()),
        };
        if let Some(l) = label {
            v.push(actions(
                "sample",
                m::sample(),
                [l],
                "",
                m::sample_description(),
            ));
        }
        v.push(choice(
            "assist_clap",
            m::assist_clap(),
            on_off(),
            s.assist_clap as usize,
            m::assist_clap_description(),
        ));
        v.push(choice(
            "mine_sound",
            m::mine_sound(),
            on_off(),
            s.mine_sound as usize,
            m::mine_sound_description(),
        ));
        v.extend(self.announcer_rows());
        // Desktop's alone: a browser plays where the system says.
        if self.world.platform == Platform::Desktop {
            let choices = self.output_choices();
            let at = choices
                .iter()
                .position(|c| c.output.as_ref().map(|o| &o.id) == s.sound_output.as_ref().map(|o| &o.id))
                .unwrap_or(0);
            let note = choices[at].note.clone();
            let mut output = row(
                SOUND_OUTPUT,
                m::sound_output(),
                OptionKind::Choices(choices.into_iter().map(|c| c.label).collect()),
                at,
                m::sound_output_description(),
            );
            output.note = note;
            v.push(output);
        }
        part("Sound", v)
    }

    /// The sound outputs [`SOUND_OUTPUT`]'s row offers, in its order: the
    /// system's default (with the name of the one it is now), those
    /// listed, and the one chosen where it is not among them (said to be
    /// missing once they were listed). Outputs of one name are told apart
    /// by a number, the second one 2, in their ids' order, so that the
    /// system listing them in another order changes no name. ALSA's own
    /// name for one is under it, but while it is missing.
    pub fn output_choices(&self) -> Vec<OutputChoice> {
        let listed = self.world.outputs.as_ref();
        let list = listed.map_or(&[][..], |l| &l.list);
        let default = listed.and_then(|l| l.default.as_deref());
        let chosen = self.settings.sound_output.as_ref();
        let missing = chosen.filter(|c| list.iter().all(|o| o.id != c.id));
        let all: Vec<&SoundOutput> = list.iter().chain(missing).collect();
        let label = |o: &SoundOutput| -> String {
            let before = all.iter().filter(|a| a.name == o.name && a.id < o.id).count();
            if before == 0 {
                UiText::data(&o.name).into()
            } else {
                m::sound_output_numbered(o.name.as_str(), before + 1).into()
            }
        };
        let system = OutputChoice {
            output: None,
            label: m::sound_output_default().into(),
            note: default.map_or_else(String::new, |d| UiText::data(d).into()),
        };
        let outputs = all.iter().map(|&o| OutputChoice {
            output: Some(o.clone()),
            label: label(o),
            note: if listed.is_some() && missing.is_some_and(|m| m.id == o.id) {
                m::sound_output_missing().into()
            } else {
                o.alsa_name()
                    .map_or_else(String::new, |n| UiText::data(n).into())
            },
        });
        std::iter::once(system).chain(outputs).collect()
    }

    /// The announcer, its volume, and removing it (the web's, imported).
    fn announcer_rows(&self) -> Vec<OptionDef> {
        let s = &self.settings;
        let desktop = self.world.platform == Platform::Desktop;
        // The voices alone: Off is Announcer lines' None (plan
        // `announcer-revamp`, section 2.24), and a stored Off shows the
        // built-in voice, the one raising the lines from None chooses.
        let mut names: Vec<String> = self
            .world
            .announcers
            .iter()
            .map(|(k, _)| UiText::data(self.announcer_name(k)).into())
            .collect();
        let listed = |k: &str| self.world.announcers.iter().position(|(key, _)| key == k);
        let shown = s.announcer.as_deref().unwrap_or(BUILT_IN_ANNOUNCER);
        let at = listed(shown).unwrap_or_else(
            // Not listed yet (desktop's folders are walked after the
            // screen opens): shown by its name as it can be known
            // meanwhile (the built-in's own; another's key).
            || {
                names.push(UiText::data(self.announcer_name(shown)).into());
                names.len() - 1
            },
        );
        let studio = Some(actions(
            "announcer.studio",
            m::announcer_studio(),
            [m::announcer_studio_button()],
            "",
            m::announcer_studio_description(),
        ));
        let silent = s.voice().is_none();
        let lines = choice(
            "announcer_lines",
            m::announcer_lines(),
            [
                m::announcer_lines_none(),
                m::announcer_lines_sparse(),
                m::announcer_lines_normal(),
                m::announcer_lines_noisy(),
            ],
            s.lines() as usize,
            m::announcer_lines_description(),
        );
        // At None the voice can still be chosen; it says so (proposed,
        // round S10).
        let description = if silent {
            String::from(m::announcer_description_silent())
        } else {
            String::from(m::announcer_description(self.world.platform.l10n()))
        };
        let mut rows = vec![
            row(
                "announcer",
                m::announcer(),
                OptionKind::Choices(names),
                at,
                description,
            ),
            lines,
        ];
        let Some(key) = s.voice() else {
            rows.extend(studio);
            return rows;
        };
        // Its script refused: said in a word beside it.
        if self
            .world
            .announcer_offers
            .get(key)
            .is_some_and(|o| o.refused.is_some())
        {
            rows[0].note = m::announcer_script_stopped().into();
        }
        rows.extend(self.announcer_language_row(key));
        rows.extend(self.announcer_choice_rows(key));
        let percent = (volume_to_slider(s.announcer_volume) * 100.0).round() as usize;
        let mut volume = row(
            "announcer_volume",
            m::announcer_volume(),
            OptionKind::Slider(percents()),
            percent.min(100),
            m::announcer_volume_description(),
        );
        volume.note = decibels(s.announcer_volume);
        rows.push(volume);
        // Ours come with the game; on desktop, what is in a song folder
        // stays there, and only those made in the studio can go.
        let removable = if desktop {
            self.world.made_announcers.iter().any(|k| k == key)
        } else {
            listed(key).is_some() && !ddi_library::announcer::is_bundled(key)
        };
        if removable {
            rows.push(actions(
                "announcer.remove",
                m::announcer_remove(),
                [m::announcer_remove_button()],
                "",
                m::announcer_remove_description(self.world.platform.l10n()),
            ));
        }
        rows.extend(studio);
        rows
    }

    /// The languages announcer `key` offers, as its Language row has
    /// them: Same as game language, each language, Mixed where offered;
    /// with what each choice keeps.
    fn announcer_languages(&self, key: &str) -> Option<Vec<(String, LanguageChoice)>> {
        let offered = self.world.announcer_offers.get(key)?;
        if !offered.has_languages() {
            return None;
        }
        let tags: Vec<String> = offered.languages.iter().map(|(t, _)| t.clone()).collect();
        let named = |tag: &str| -> String {
            ddi_l10n::find(tag)
                .map(|l| l.name.to_string())
                .or_else(|| {
                    offered
                        .languages
                        .iter()
                        .find(|(t, _)| t == tag)
                        .and_then(|(_, l)| l.clone())
                })
                .unwrap_or_else(|| tag.to_string())
        };
        let game = pool::pick_language(&tags, ddi_l10n::current().tag)
            .map_or_else(String::new, |t| named(t));
        let mut out = vec![(
            m::announcer_language_game(game).into(),
            LanguageChoice::Game,
        )];
        for tag in &tags {
            out.push((
                UiText::data(named(tag)).into(),
                LanguageChoice::One(tag.clone()),
            ));
        }
        if offered.mixed {
            out.push((m::announcer_language_mixed().into(), LanguageChoice::Mixed));
        }
        Some(out)
    }

    /// Announcer `key`'s other rows: a switch for each tag it lets the
    /// player switch off, then its parameters as a skin's show (their
    /// labels and choices the pack's own words: data).
    fn announcer_choice_rows(&self, key: &str) -> Vec<OptionDef> {
        let Some(offered) = self.world.announcer_offers.get(key) else {
            return Vec::new();
        };
        let stored = self.settings.announcer_params(key);
        let mut rows = Vec::new();
        for tag in &offered.tags {
            let on = match stored.get(&pool::tag_value_name(&tag.name)) {
                Some(ParamValue::Bool(on)) => *on,
                _ => tag.default,
            };
            let mut r = choice(
                &format!("{ANNOUNCER_TAG}{}", tag.name),
                UiText::data(&tag.label),
                on_off(),
                usize::from(on),
                m::announcer_tag_description(),
            );
            r.default = Some(usize::from(tag.default));
            rows.push(r);
        }
        for p in &offered.parameters {
            let (labels, _, at) = param_values(p, stored.get(&p.name), None);
            let mut r = row(
                &format!("{ANNOUNCER_PARAM}{}", p.name),
                UiText::data(&p.label),
                match p.kind {
                    ParamKind::Number { .. } => OptionKind::Stepper(labels.into()),
                    _ => OptionKind::Choices(labels),
                },
                at,
                UiText::data(&p.description),
            );
            r.default = Some(param_values(p, None, None).2);
            rows.push(r);
        }
        rows
    }

    /// Announcer `key`'s Language row, where it offers more than one.
    fn announcer_language_row(&self, key: &str) -> Option<OptionDef> {
        let choices = self.announcer_languages(key)?;
        let now = LanguageChoice::of(&self.settings.announcer_params(key));
        let at = choices.iter().position(|(_, c)| *c == now).unwrap_or(0);
        Some(row(
            ANNOUNCER_LANGUAGE,
            m::announcer_language(),
            OptionKind::Choices(choices.into_iter().map(|(l, _)| l).collect()),
            at,
            m::announcer_language_description(),
        ))
    }

    fn display(&self) -> OptionSection {
        let s = &self.settings;
        let bg = (s.bg_brightness * 20.0).round() as usize;
        let filter = FIELD_FILTERS
            .iter()
            .position(|f| (f - s.field_filter).abs() < 0.01)
            .unwrap_or(0);
        let demo = actions(
            "demo",
            m::demo(),
            [m::demo_play(), m::demo_webgl2()],
            "",
            m::demo_description(),
        );
        let brightness = row(
            "bg_brightness",
            m::bg_brightness(),
            OptionKind::Stepper(
                (0..=20)
                    .map(|v| {
                        if v == 0 {
                            common::off().into()
                        } else {
                            m::percent(v * 5).into()
                        }
                    })
                    .collect(),
            ),
            bg.min(20),
            m::bg_brightness_description(),
        );
        let menus = self.language_row();
        // As the system says what the system says now, where the shell
        // knows (round PX-M).
        let mut motion_labels: Vec<UiText> = labels(&REDUCED_MOTION).collect();
        motion_labels[0] = match self.world.system_motion {
            SystemMotion::Untold => m::reduced_motion_system(),
            SystemMotion::Unknown => m::reduced_motion_system_unknown(),
            SystemMotion::Known(true) => m::reduced_motion_system_now_on(),
            SystemMotion::Known(false) => m::reduced_motion_system_now_off(),
        };
        let motion = choice(
            "reduced_motion",
            m::reduced_motion(),
            motion_labels,
            pos(&REDUCED_MOTION, s.reduced_motion),
            m::reduced_motion_description(),
        );
        let mut rows = vec![
                choice(
                    "field_place",
                    m::field_place(),
                    labels(&FIELD_PLACES),
                    pos(&FIELD_PLACES, s.field_place),
                    m::field_place_description(),
                ),
                choice(
                    "show_deltas",
                    m::show_deltas(),
                    on_off(),
                    s.show_deltas as usize,
                    m::show_deltas_description(),
                ),
                choice(
                    "opponent_fields",
                    m::opponent_fields(),
                    labels(&OPPONENT_FIELDS),
                    pos(&OPPONENT_FIELDS, s.opponent_fields),
                    m::opponent_fields_description(),
                ),
                // Round RT: a Battle stage's results split or combined.
                choice(
                    "stage_results",
                    m::stage_results(),
                    labels(&STAGE_RESULTS),
                    pos(&STAGE_RESULTS, s.stage_results),
                    m::stage_results_description(),
                ),
                choice(
                    "twitch_chat",
                    m::twitch_chat(),
                    labels(&TWITCH_CHAT),
                    pos(&TWITCH_CHAT, s.twitch_chat),
                    // On where this device's Twitch access (as the online
                    // state last read it: never read for the asking) does
                    // not allow chat: what to do instead (round TW7).
                    if s.twitch_chat != ddi_chat::Level::Off
                        && self.world.twitch.signed_in
                        && !self.world.twitch.grants("chat")
                    {
                        m::twitch_chat_no_access()
                    } else {
                        m::twitch_chat_description()
                    },
                ),
                choice(
                    "dancing_hand",
                    m::dancing_hand(),
                    on_off(),
                    s.dancing_hand as usize,
                    m::dancing_hand_description(),
                ),
                choice(
                    "hand_layout",
                    m::hand_layout(),
                    labels(&HAND_LAYOUTS),
                    pos(&HAND_LAYOUTS, s.hand_layout),
                    m::hand_layout_description(),
                ),
                choice(
                    "hand_frame_width",
                    m::hand_frame_width(),
                    (3..=10).map(|t| m::percent(t * 10)),
                    usize::from(s.hand_frame_width.clamp(30, 100) - 30) / 10,
                    m::hand_frame_width_description(),
                ),
                choice(
                    "hand_frame_height",
                    m::hand_frame_height(),
                    (5..=10).map(|t| m::percent(t * 10)),
                    usize::from(s.hand_frame_height.clamp(50, 100) - 50) / 10,
                    m::hand_frame_height_description(),
                ),
                choice(
                    "ghost",
                    m::ghost(),
                    on_off(),
                    s.ghost as usize,
                    m::ghost_description(),
                ),
                choice(
                    "receptor_snap",
                    m::receptor_snap(),
                    on_off(),
                    s.receptor_snap as usize,
                    m::receptor_snap_description(),
                ),
                choice(
                    "lyrics",
                    m::lyrics(),
                    on_off(),
                    s.lyrics as usize,
                    m::lyrics_description(),
                ),
                brightness,
                choice(
                    "video",
                    m::video(),
                    labels(&VIDEOS),
                    pos(&VIDEOS, s.video),
                    m::video_description(),
                ),
                choice(
                    "random_movies",
                    m::random_movies(),
                    on_off(),
                    s.random_movies as usize,
                    m::random_movies_description(),
                ),
                choice(
                    "generated_background",
                    m::generated_background(),
                    labels(&GENERATED),
                    pos(&GENERATED, s.generated_background),
                    m::generated_background_description(),
                ),
                choice(
                    "generated_over_pictures",
                    m::generated_over_pictures(),
                    on_off(),
                    s.generated_over_pictures as usize,
                    m::generated_over_pictures_description(),
                ),
                choice(
                    "generated_palette",
                    m::generated_palette(),
                    labels(&PALETTES),
                    pos(&PALETTES, s.generated_palette),
                    m::generated_palette_description(),
                ),
                choice(
                    "background_frame",
                    m::background_frame(),
                    labels(&FRAMES),
                    pos(&FRAMES, s.background_frame),
                    m::background_frame_description(),
                ),
                choice(
                    "field_filter",
                    m::field_filter(),
                    std::iter::once(common::off()).chain(
                        FIELD_FILTERS[1..]
                            .iter()
                            .map(|f| m::percent((f * 100.0).round())),
                    ),
                    filter,
                    m::field_filter_description(),
                ),
                menus,
                motion,
                choice(
                    "cursor_style",
                    m::cursor(),
                    labels(&CURSORS),
                    pos(&CURSORS, s.cursor_style),
                    m::cursor_description(),
                ),
                row(
                    "cursor_size",
                    m::cursor_size(),
                    OptionKind::Slider((16..=64).map(|v| m::px(v).into()).collect()),
                    (s.cursor_size.clamp(16.0, 64.0).round() as usize).saturating_sub(16),
                    m::cursor_size_description(),
                ),
                choice(
                    "start_countdown",
                    m::start_countdown(),
                    START_COUNTDOWNS.iter().map(|&c| {
                        if c == 0.0 {
                            common::off()
                        } else {
                            m::seconds(c)
                        }
                    }),
                    START_COUNTDOWNS
                        .iter()
                        .position(|c| (c - s.start_countdown).abs() < 0.01)
                        .unwrap_or(0),
                    m::start_countdown_description(),
                ),
                choice(
                    "chart_ratings",
                    m::chart_ratings(),
                    labels(&CHART_RATINGS),
                    pos(&CHART_RATINGS, s.chart_ratings),
                    m::chart_ratings_description(),
                ),
                choice(
                    "graphics",
                    m::graphics(),
                    labels(&GRAPHICS),
                    pos(&GRAPHICS, s.graphics),
                    m::graphics_description(),
                ),
                choice(
                    "debug",
                    m::debug(),
                    on_off(),
                    s.debug as usize,
                    m::debug_description(),
                ),
                demo,
                actions(
                    super::options_diagnostics::DIAGNOSTICS,
                    m::diagnostics(),
                    [common::open()],
                    "",
                    m::diagnostics_description(),
                ),
        ];
        // The experimental settings' screen, once it was opened or while
        // anything on it is changed (plan `ui-levels`, stage 4).
        if crate::state::experimental::in_options(s, self.world.platform) {
            let changed = crate::state::experimental::changed_count(s, self.world.platform);
            let mut row = actions(
                EXPERIMENTAL,
                m::experimental(),
                [common::open()],
                if changed > 0 {
                    m::experimental_changed(changed).into()
                } else {
                    String::new()
                },
                m::experimental_description(),
            );
            // Counted at Basic as each of its switches that differs (stage
            // 4: nothing set there acts unseen).
            row.changes = Some(changed);
            rows.push(row);
        }
        // The chat's own rows under "Twitch chat in rooms" while it is on.
        if s.twitch_chat != ddi_chat::Level::Off {
            let at = rows
                .iter()
                .position(|r| r.id == "twitch_chat")
                .map_or(rows.len(), |i| i + 1);
            let chat = vec![
                choice(
                    "chat_style",
                    m::chat_style(),
                    labels(&CHAT_STYLES),
                    pos(&CHAT_STYLES, s.chat_style),
                    m::chat_style_description(),
                ),
                choice(
                    "chat_names",
                    m::chat_names(),
                    on_off(),
                    s.chat_names as usize,
                    m::chat_names_description(),
                ),
                choice(
                    "chat_emotes_from",
                    m::chat_emotes_from(),
                    labels(&EMOTES_FROM),
                    pos(&EMOTES_FROM, s.chat_emotes_from),
                    m::chat_emotes_from_description(),
                ),
                row(
                    "chat_opacity",
                    m::chat_opacity(),
                    OptionKind::Stepper(CHAT_OPACITIES.iter().map(|&p| m::percent(u32::from(p)).into()).collect()),
                    CHAT_OPACITIES
                        .iter()
                        .position(|&p| p >= s.chat_opacity)
                        .unwrap_or(CHAT_OPACITIES.len() - 1),
                    m::chat_opacity_description(),
                ),
            ];
            rows.splice(at..at, chat);
        }
        // The hand in a multiplayer stage, under the hand's own row while
        // the hand is on at all.
        if s.dancing_hand {
            let at = rows
                .iter()
                .position(|o| o.id == "dancing_hand")
                .map_or(rows.len(), |i| i + 1);
            rows.insert(
                at,
                choice(
                    "dancing_hand_multiplayer",
                    m::dancing_hand_multiplayer(),
                    on_off(),
                    s.dancing_hand_multiplayer as usize,
                    m::dancing_hand_multiplayer_description(),
                ),
            );
        }
        part("Display", rows)
    }

    fn arrows(&self) -> OptionSection {
        let s = &self.settings;
        // Skins keep the names their folders give them.
        let infinito = self.skin_name(None);
        let mut names: Vec<String> = vec![if self.world.default_lua_off {
            m::noteskin_lua_off(&infinito).into()
        } else {
            UiText::data(&infinito).into()
        }];
        let dance = self.dance_skins();
        names.extend(dance.iter().map(|(_, n)| UiText::data(n).into()));
        let at = match s.noteskin.as_deref() {
            None => 0,
            Some(k) => dance
                .iter()
                .position(|(key, _)| key == k)
                .map_or(0, |i| i + 1),
        };
        let mut rows = vec![row(
            "noteskin",
            m::noteskin(),
            OptionKind::Choices(names),
            at,
            m::noteskin_description(self.world.platform.l10n()),
        )];
        // The chosen skin's parameters.
        let key = s.noteskin.as_deref().unwrap_or(INFINITO);
        rows.extend(self.param_rows(SKIN_ROW, key));
        let desktop = self.world.platform == Platform::Desktop;
        // Desktop reads skins in place (bundled ones, the song folders'):
        // none is stored to remove.
        if let Some(k) = s.noteskin.as_deref()
            && !k.starts_with(BUNDLED)
            && !desktop
        {
            rows.push(actions(
                "noteskin.remove",
                m::noteskin_remove(),
                [m::noteskin_remove_button()],
                "",
                m::noteskin_remove_description(),
            ));
        }
        // Pump skins (StepMania's `NoteSkins/pump/*`) draw the pump
        // layouts when one is chosen.
        let pump = self.pump_skins();
        if !pump.is_empty() {
            let mut names: Vec<String> = vec![m::pump_noteskin_same().into()];
            names.extend(pump.iter().map(|(_, n)| UiText::data(n).into()));
            let at = s
                .pump_noteskin
                .as_deref()
                .and_then(|k| pump.iter().position(|(key, _)| key == k))
                .map_or(0, |i| i + 1);
            rows.push(row(
                "pump_noteskin",
                m::pump_noteskin(),
                OptionKind::Choices(names),
                at,
                m::pump_noteskin_description(),
            ));
            if s.pump_noteskin
                .as_deref()
                .is_some_and(|k| !k.starts_with(BUNDLED))
                && !desktop
            {
                rows.push(actions(
                    "pump_noteskin.remove",
                    m::pump_noteskin_remove(),
                    [m::pump_noteskin_remove_button()],
                    "",
                    m::pump_noteskin_remove_description(),
                ));
            }
            if let Some(k) = s.pump_noteskin.as_deref() {
                rows.extend(self.param_rows(PUMP_SKIN_ROW, k));
            }
        }
        part("Arrows", rows)
    }

    /// Row `id` is a parameter of the chosen skin that asks for its
    /// choices side by side (`Preview=Tiles`; `super::options_choosers`).
    pub(crate) fn param_has_tiles(&self, id: &str) -> bool {
        let key = self.settings.noteskin.as_deref().unwrap_or(INFINITO);
        id.strip_prefix(SKIN_ROW)
            .is_some_and(|name| self.declared(key).iter().any(|p| p.name == name && p.tiles))
    }

    /// Whether the arrows chosen are one of the game's own skins, whose
    /// parameters' switches have drawings (round ST4).
    pub(crate) fn skin_is_bundled(&self) -> bool {
        let key = self.settings.noteskin.as_deref().unwrap_or(INFINITO);
        key == INFINITO || key.starts_with(crate::state::settings::BUNDLED)
    }

    /// The skin the Arrows row's value `i` chooses (`None`: Infinito).
    pub(crate) fn arrows_skin(&self, i: usize) -> Option<String> {
        i.checked_sub(1)
            .and_then(|i| self.dance_skins().get(i).map(|(k, _)| k.clone()))
    }

    /// The skin the Pump single row's value `i` chooses (`None`: as the
    /// arrows above).
    pub(crate) fn pump_arrows_skin(&self, i: usize) -> Option<String> {
        i.checked_sub(1)
            .and_then(|i| self.pump_skins().get(i).map(|(k, _)| k.clone()))
    }

    /// What skin `key` declares (Infinito's built in).
    fn declared(&self, key: &str) -> &[Parameter] {
        if key == INFINITO {
            &ddi_noteskin::bundled::infinito_parameters().parameters
        } else {
            self.world
                .skin_parameters
                .get(key)
                .map_or(&[], Vec::as_slice)
        }
    }

    /// Skin `key`'s parameters as rows, their ids `prefix` and the name:
    /// their labels, descriptions and choices a bundled skin's messages,
    /// else as the skin's metrics write them (data; `crate::skin_text`).
    fn param_rows(&self, prefix: &str, key: &str) -> Vec<OptionDef> {
        let stored = self.settings.skin_params(key);
        self.declared(key)
            .iter()
            .map(|p| {
                let (labels, _, at) = param_values(p, stored.get(&p.name), Some(key));
                let mut r = row(
                    &format!("{prefix}{}", p.name),
                    crate::skin_text::label(key, p),
                    match p.kind {
                        ParamKind::Number { .. } => OptionKind::Stepper(labels.into()),
                        _ => OptionKind::Choices(labels),
                    },
                    at,
                    crate::skin_text::description(key, p),
                );
                // The skin's word for its level (a pump skin's are
                // Advanced, as its row is), and its own default.
                if prefix == SKIN_ROW && p.basic {
                    r.level = Level::Basic;
                }
                r.default = Some(param_values(p, None, Some(key)).2);
                r
            })
            .collect()
    }

    /// Sets parameter `name` of skin `key` to its row's value `i`.
    fn set_param(&mut self, key: &str, name: &str, i: usize) {
        let Some(p) = self.declared(key).iter().find(|p| p.name == name).cloned() else {
            return;
        };
        let stored = self.settings.skin_params(key);
        let (_, values, _) = param_values(&p, stored.get(name), Some(key));
        if let Some(v) = values.get(i) {
            self.settings
                .set_skin_param(key, name, Some(v.clone()), Some(&p.default));
        }
    }

    fn preview_layout_option(&self, layouts: &[Layout]) -> OptionDef {
        let shown = self
            .preview_layout
            .as_deref()
            .unwrap_or(&self.settings.style);
        row(
            "preview_layout",
            m::preview_on(),
            OptionKind::Choices(
                layouts
                    .iter()
                    .map(|l| style_name(&l.id, &l.name).into())
                    .collect(),
            ),
            layouts.iter().position(|l| l.id == shown).unwrap_or(0),
            m::preview_on_description(),
        )
    }

    fn controls(&self, layouts: &[Layout]) -> OptionSection {
        let s = &self.settings;
        let layout = &self.bind_layout;
        let at = layouts.iter().position(|l| l.id == layout.id).unwrap_or(0);
        let mut rows = vec![
            row(
                "bind_layout",
                m::bind_layout(),
                OptionKind::Choices(
                    layouts
                        .iter()
                        .map(|l| style_name(&l.id, &l.name).into())
                        .collect(),
                ),
                at,
                match layout.one_pad_layout() {
                    Some(one) => m::bind_layout_description_pads(style_name(&one.id, &one.name)),
                    None => m::bind_layout_description(),
                },
            ),
            actions(
                "bind.any",
                m::bind_any(),
                [m::bind_any_button()],
                "",
                m::bind_any_description(),
            ),
        ];
        let keyboard = actions(
            "keys",
            m::keyboard(),
            [m::keyboard_bind(), m::keyboard_reset()],
            if s.controls.keyboard_is_default(layout) {
                m::bindings_defaults()
            } else {
                m::bindings_saved()
            },
            m::keyboard_description(),
        );
        rows.push(keyboard);
        let keys = s.controls.keyboard(layout);
        for lane in 0..layout.lanes.len() {
            let k = keys.get(lane).cloned().unwrap_or_default();
            rows.push(actions(
                &format!("keys.lane.{lane}"),
                lane_name(layout, lane),
                [m::key_add(), m::key_clear()],
                // The keys' codes, as the shells name them.
                UiText::data(if k.is_empty() {
                    "—".to_string()
                } else {
                    k.join(", ")
                }),
                m::key_description(),
            ));
        }
        // Touch screens (plan `touch-controls`).
        rows.extend(self.touch_rows());
        let one_pad = self.layout_is_one_pad();
        let names = self.pad_names();
        for ((j, (id, standard, count)), name) in self.pads().into_iter().enumerate().zip(names) {
            rows.extend(self.pad_rows(j, &id, &name, standard, count, one_pad));
        }
        let poll = choice(
            "fast_pad_poll",
            m::fast_pad_poll(),
            on_off(),
            s.fast_pad_poll as usize,
            m::fast_pad_poll_description(),
        );
        rows.push(poll);
        if !self.world.pads_supported {
            rows.push(actions(
                "pads.none",
                m::pads_none(),
                [],
                m::pads_none_note(),
                m::pads_none_description(self.world.platform.l10n()),
            ));
        }
        part("Controls", rows)
    }

    /// The controllers connected and, with `count` of them connected
    /// none, a placeholder for saved controller `id`.
    fn pads_with(&self, id: &str, standard: bool, count: usize) -> Vec<ConnectedPad> {
        let mut pads = self.world.connected.clone();
        if count == 0 {
            pads.push(ConnectedPad {
                vendor_product: None,
                id: id.to_string(),
                index: u32::MAX,
                standard,
            });
        }
        pads
    }

    /// What controller `id` plays in the layout shown, of `pads`.
    fn pad_use(&self, id: &str, pads: &[ConnectedPad]) -> PadUse {
        self.settings
            .controls
            .plan(&self.bind_layout, pads)
            .into_iter()
            .find(|(c, _)| c.id == id)
            .map_or(PadUse::Unused, |(_, u)| u)
    }

    /// Controller `id`'s saved entry, and whether it has a table for the
    /// layout shown.
    fn saved_pad(&self, id: &str) -> (Option<&PadBindings>, bool) {
        let saved = self.settings.controls.pads.iter().find(|p| p.id == id);
        let has_table = saved.is_some_and(|p| p.table(&self.bind_layout.id).is_some());
        (saved, has_table)
    }

    /// Whether the layout shown is the one-pad layout of a built-in one.
    fn layout_is_one_pad(&self) -> bool {
        Layout::builtins().iter().any(|l| {
            l.one_pad_layout()
                .is_some_and(|one| one.id == self.bind_layout.id)
        })
    }

    /// Controller `id`'s buttons, in their order.
    fn pad_buttons(
        &self,
        id: &str,
        standard: bool,
        pad_use: &PadUse,
        is_one_pad: bool,
    ) -> Vec<PadButton> {
        let (saved, has_table) = self.saved_pad(id);
        let mut buttons = vec![PadButton::Bind];
        if pad_use.plays() || has_table {
            buttons.push(PadButton::Clear);
        }
        if has_table && (!is_one_pad || standard) {
            buttons.push(PadButton::Defaults);
        }
        if saved.is_some() || self.settings.controller_styles.contains_key(id) {
            buttons.push(PadButton::Forget);
        }
        // Its whole description and the rest, for those who read them
        // (round PC).
        if self.settings.level == Level::Advanced {
            buttons.push(PadButton::Details);
        }
        buttons
    }

    /// A lane's binding card's picture (round PX-E): for `keys.lane.<n>`
    /// and a controller's `pad.<j>.lane.<n>`, the layout the lane is
    /// drawn on (Bindings for's), the lane in it, and the keys or
    /// controls that play it, as the shortcut indicators draw them.
    pub(crate) fn lane_binding(&self, id: &str) -> Option<(Layout, usize, Vec<crate::keycaps::Keycap>)> {
        use crate::keycaps::Keycap;
        let layout = &self.bind_layout;
        if let Some(lane) = id.strip_prefix("keys.lane.") {
            let lane: usize = lane.parse().ok()?;
            let keys = self.settings.controls.keyboard(layout);
            let caps = keys.get(lane)?.iter().map(|c| super::prompt_controls::keycap(c)).collect();
            return Some((layout.clone(), lane, caps));
        }
        let (j, row) = id.strip_prefix("pad.")?.split_once(".lane.")?;
        let (j, row): (usize, usize) = (j.parse().ok()?, row.parse().ok()?);
        let (pid, standard, count) = self.pads().into_iter().nth(j)?;
        let pads = self.pads_with(&pid, standard, count);
        let device = pads.iter().find(|p| p.id == pid)?;
        let style = self.settings.controller_styles.get(&pid).copied().unwrap_or_default();
        let family = crate::controller_hints::presentation(device, style);
        // As `pad_rows` lists them: a one-pad controller's rows its pad's
        // lanes, in order.
        let (lane, table) = match self.pad_use(&pid, &pads) {
            PadUse::OnePad { pad, single } => (layout.lanes_of_pad(pad).nth(row)?, single),
            PadUse::Table { table, .. } => (row, table),
            PadUse::Unused => (row, Vec::new()),
        };
        if lane >= layout.lanes.len() {
            return None;
        }
        let caps = table
            .get(row)
            .map(|cs| {
                cs.iter()
                    .map(|c| Keycap::Controller(crate::controller_hints::Cap::control(device, family, c)))
                    .collect()
            })
            .unwrap_or_default();
        Some((layout.clone(), lane, caps))
    }

    /// Round LR: the chosen announcer's choices with its parameter row
    /// `id`'s value `i` in place of the stored one, the rest as stored:
    /// what that value's tile has its line said with. `None` for another
    /// row, an announcer that declares no such parameter, a value past
    /// its last, or a number (its steps no tiles of sound). Round BP: the
    /// Language row's too, its choice `i` (Same as game language, a
    /// language, Mixed) in place of the stored one, where the pack says
    /// song select's intro in each of its languages
    /// ([`pool::Offered::said_in_each`]; else its tiles are words).
    pub(crate) fn announcer_values_with(
        &self,
        id: &str,
        i: usize,
    ) -> Option<crate::state::settings::Values> {
        if id == ANNOUNCER_LANGUAGE {
            let key = self.settings.announcer.clone()?;
            if !self.world.announcer_offers.get(&key)?.said_in_each {
                return None;
            }
            let (_, choice) = self.announcer_languages(&key)?.into_iter().nth(i)?;
            let mut stored = self.settings.announcer_params(&key);
            match choice.value() {
                Some(v) => stored.insert(pool::LANGUAGE.into(), v),
                None => stored.remove(pool::LANGUAGE),
            };
            return Some(stored);
        }
        let name = id.strip_prefix(ANNOUNCER_PARAM)?;
        let key = self.settings.announcer.clone()?;
        let p = self
            .world
            .announcer_offers
            .get(&key)?
            .parameters
            .iter()
            .find(|p| p.name == name)?;
        if matches!(p.kind, ParamKind::Number { .. }) {
            return None;
        }
        let mut stored = self.settings.announcer_params(&key);
        let (_, values, _) = param_values(p, stored.get(&p.name), None);
        stored.insert(p.name.clone(), values.get(i)?.clone());
        Some(stored)
    }

    /// A controller's Start or Back card's picture (round LR): for
    /// `pad.<j>.start` and `pad.<j>.back`, whether it is Start, and the
    /// control bound to it as the shortcut indicators draw it (none where
    /// nothing is).
    pub(crate) fn menu_binding(&self, id: &str) -> Option<(bool, Vec<crate::keycaps::Keycap>)> {
        use crate::keycaps::Keycap;
        let (j, what) = id.strip_prefix("pad.")?.split_once('.')?;
        let start = match what {
            "start" => true,
            "back" => false,
            _ => return None,
        };
        let j: usize = j.parse().ok()?;
        let (pid, standard, count) = self.pads().into_iter().nth(j)?;
        let pads = self.pads_with(&pid, standard, count);
        let device = pads.iter().find(|p| p.id == pid)?;
        let style = self.settings.controller_styles.get(&pid).copied().unwrap_or_default();
        let family = crate::controller_hints::presentation(device, style);
        let b = self.settings.pad_bindings(&pid, standard).unwrap_or_default();
        let control = if start { b.start } else { b.back };
        let caps = control
            .iter()
            .map(|c| Keycap::Controller(crate::controller_hints::Cap::control(device, family, c)))
            .collect();
        Some((start, caps))
    }

    /// A controller's lane rows' buttons: one more control (while it is
    /// connected) and Clear, or none where it plays one pad of the
    /// layout with its bindings of the one-pad layout (changed there).
    fn pad_lane_buttons(pad_use: &PadUse, count: usize) -> &'static [LaneButton] {
        let own = !matches!(pad_use, PadUse::OnePad { .. });
        match (own, count > 0) {
            (false, _) => &[],
            (true, true) => &[LaneButton::Add, LaneButton::Clear],
            (true, false) => &[LaneButton::Clear],
        }
    }

    /// A controller: what it plays, its bindings, and what can be done
    /// with them.
    fn pad_rows(
        &self,
        j: usize,
        id: &str,
        name: &UiText,
        standard: bool,
        count: usize,
        is_one_pad: bool,
    ) -> Vec<OptionDef> {
        let layout = &self.bind_layout;
        let (_, has_table) = self.saved_pad(id);
        let bindings = self.settings.pad_bindings(id, standard);
        let pads = self.pads_with(id, standard, count);
        let pad_use = self.pad_use(id, &pads);
        let one_name = layout
            .one_pad_layout()
            .map(|l| style_name(&l.id, &l.name))
            .unwrap_or_else(|| UiText::data(""));
        let status = match &pad_use {
            PadUse::OnePad { .. } if count > 1 => m::pad_one_pad_each(&one_name),
            PadUse::OnePad { .. } => m::pad_one_pad(&one_name),
            u if !u.plays() && has_table => m::pad_nothing_bound(),
            PadUse::Table { defaults: true, .. } if pad_use.plays() => m::bindings_defaults(),
            PadUse::Table { .. } if pad_use.plays() => m::bindings_saved(),
            _ => m::pad_not_bound(),
        };
        let presence = match count {
            0 => m::pad_not_connected(),
            n => m::pad_connected(n),
        };
        let mut head = actions(
            &format!("pad.{j}"),
            name.clone(),
            self.pad_buttons(id, standard, &pad_use, is_one_pad)
                .into_iter()
                .map(PadButton::label),
            // Two tags.
            format!("{status} · {presence}"),
            m::pad_description(),
        );
        // Its short name (round PC), the band's heading as every group's;
        // the whole description is its Details'.
        head.heading = Some(super::options_tree::heading_text(name));
        let mut rows = vec![head];
        let style = self
            .settings
            .controller_styles
            .get(id)
            .copied()
            .unwrap_or_default();
        let detected = pads
            .iter()
            .find(|p| p.id == id)
            .map(crate::controller_hints::detect);
        let auto = detected.map_or_else(m::pad_style_auto, |(f, _)| {
            m::pad_style_auto_detected(family_name(f))
        });
        use crate::controller_hints::Style;
        rows.push(choice(
            &format!("pad_style.{j}"),
            m::pad_style(),
            Style::ALL.map(|s| match s {
                Style::Auto => auto.clone(),
                Style::Generic => m::pad_style_generic(),
                // Brands, by their names.
                s => UiText::data(s.label()),
            }),
            Style::ALL.iter().position(|s| *s == style).unwrap_or(0),
            m::pad_style_description(),
        ));
        let device = pads
            .iter()
            .find(|p| p.id == id)
            .expect("connected or saved placeholder");
        let family = crate::controller_hints::presentation(device, style);
        // Controls as their buttons are named: legends as printed (data),
        // else in words.
        let label = |c: &String| crate::controller_hints::Cap::control(device, family, c).name();
        let list = |controls: &[String]| {
            crate::controller_hints::control_list(controls.iter().map(label))
                .unwrap_or_else(|| UiText::data("—"))
        };
        let lanes: Vec<UiText> = match (&pad_use, layout.one_pad_layout()) {
            (PadUse::OnePad { pad, .. }, Some(one)) => layout
                .pad_lanes_in(*pad, &one)
                .into_iter()
                .zip(layout.lanes_of_pad(*pad))
                .map(|(l, own)| match l {
                    Some(l) => lane_name(&one, l),
                    None => lane_name(layout, own),
                })
                .collect(),
            _ => (0..layout.lanes.len())
                .map(|i| lane_name(layout, i))
                .collect(),
        };
        let own = !matches!(pad_use, PadUse::OnePad { .. });
        let lane_buttons = Self::pad_lane_buttons(&pad_use, count);
        let table = match pad_use {
            PadUse::Table { table, .. } | PadUse::OnePad { single: table, .. } => table,
            PadUse::Unused => Vec::new(),
        };
        let b = bindings.unwrap_or_default();
        for (lane, name) in lanes.into_iter().enumerate() {
            rows.push(actions(
                &format!("pad.{j}.lane.{lane}"),
                name,
                lane_buttons.iter().map(|b| b.label()),
                list(table.get(lane).map(Vec::as_slice).unwrap_or_default()),
                if own {
                    m::pad_lane_description()
                } else {
                    m::pad_lane_shared_description()
                },
            ));
        }
        for (what, name, c) in [
            ("start", m::pad_start(), &b.start),
            ("back", m::pad_back(), &b.back),
        ] {
            rows.push(actions(
                &format!("pad.{j}.{what}"),
                name,
                [],
                c.as_ref().map(label).unwrap_or_else(|| UiText::data("—")),
                m::pad_start_back_description(),
            ));
        }
        rows
    }

    /// The song folders (desktop), after the rest.
    fn folders(&self) -> Option<OptionSection> {
        let folders = self.world.folders.as_ref()?;
        let mut rows: Vec<OptionDef> = folders
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let name = f
                    .trim_end_matches(['/', '\\'])
                    .rsplit(['/', '\\'])
                    .next()
                    .unwrap_or(f);
                actions(
                    &format!("folders.{i}"),
                    UiText::data(name),
                    [m::folder_remove()],
                    UiText::data(f),
                    m::folder_description(),
                )
            })
            .collect();
        rows.push(actions(
            "folders.add",
            m::folders(),
            [m::folders_add(), m::folders_rescan()],
            // The shell's line of tags, made of messages.
            self.world.library_note.as_str(),
            m::folders_description(),
        ));
        Some(part("Songs", rows))
    }

    /// Sharing songs by link (plan `shared-songs`), while the
    /// hidden switch is on: the token the uploads carry (never shown),
    /// the server they go to, and what sharing publishes.
    fn sharing(&self) -> Option<OptionSection> {
        if !self.settings.sharing_on() {
            return None;
        }
        let set = !self.settings.share_token.is_empty();
        let rows = vec![
            actions(
                "share.token",
                m::share_token(),
                if set {
                    vec![m::share_token_change(), m::share_token_clear()]
                } else {
                    vec![m::share_token_set()]
                },
                if set {
                    m::share_token_is_set()
                } else {
                    m::share_token_not_set()
                },
                m::share_token_description(),
            ),
            actions(
                "share.shares",
                m::share_shares(),
                if set { vec![m::share_list()] } else { vec![] },
                if set {
                    m::share_shares_note()
                } else {
                    m::share_shares_no_token()
                },
                m::share_shares_description(),
            ),
            {
                // The address, and the quiet word its card shows at its
                // foot (round PN): the game's own, or one the player gave.
                let mut r = actions(
                    "share.server",
                    m::share_server(),
                    [],
                    UiText::data(&self.world.share_url),
                    m::share_server_description(),
                );
                r.foot = if self.world.share_url_custom {
                    m::share_server_custom()
                } else {
                    m::share_server_default()
                }
                .into();
                r
            },
            actions(
                "share.about",
                m::share_about(),
                [],
                m::share_about_note(),
                m::share_about_description(),
            ),
        ];
        Some(part("Sharing", rows))
    }

    /// Data's "Twitch access" (round TW1b, A4): what is connected, in
    /// words, and Disconnect (asked once more); to someone signed in with
    /// nothing allowed, who and that nothing is read (round DW); one quiet
    /// line of what it is for to someone signed out.
    fn twitch_row(&self) -> OptionDef {
        use ddi_l10n::msg::twitch as t;
        let row = &self.world.twitch;
        // Not known yet (round PC): said so, never as signed out.
        let ask = |note: UiText, button: Option<UiText>| {
            actions("twitch", t::access(), button, note, t::about())
        };
        match row.status {
            TwitchStatus::Known => {}
            TwitchStatus::Checking => return ask(t::checking(), None),
            TwitchStatus::Unreachable => return ask(t::unreachable(), Some(t::check_again())),
            TwitchStatus::Unasked => return ask(t::unasked(), Some(t::check())),
        }
        if row.connected() {
            actions(
                "twitch",
                t::access(),
                [t::disconnect()],
                t::connected(UiText::data(&row.login), UiText::data(row.words())),
                t::connected_description(),
            )
        } else if row.signed_in && !row.login.is_empty() {
            // Round DW: signed in, nothing allowed yet: who, and that the
            // sign-in alone reads nothing; a login too long for the card
            // cut with its "…", the words kept (round VF).
            let (note, cut) = with_name(t::signed_in, &row.login);
            let mut r = actions("twitch", t::access(), Vec::<UiText>::new(), note, t::signed_in_description());
            r.note_cut = cut;
            r
        } else {
            actions("twitch", t::access(), Vec::<UiText>::new(), t::none(), t::about())
        }
    }

    /// The play history and the resets ("Data").
    fn data_section(&self) -> OptionSection {
        let w = &self.world;
        let nothing = w.imported == 0 && w.shared == 0 && !self.has_imported_skins();
        let songs = match &w.folders {
            // Desktop: the song folders are forgotten, never deleted.
            Some(folders) => actions(
                "reset.songs",
                m::reset_folders(),
                if folders.is_empty() {
                    vec![]
                } else {
                    vec![m::reset_folders_button()]
                },
                if folders.is_empty() {
                    m::reset_folders_none()
                } else {
                    m::reset_folders_count(folders.len())
                },
                m::reset_folders_description(),
            ),
            None => actions(
                "reset.songs",
                m::reset_songs(),
                if nothing || w.importing {
                    vec![]
                } else {
                    vec![m::reset_songs_button()]
                },
                if w.importing {
                    m::reset_importing()
                } else if nothing {
                    m::reset_songs_none()
                } else {
                    m::reset_songs_count(w.imported)
                },
                m::reset_songs_description(),
            ),
        };
        let plays = self.world.plays;
        let wording = self.songs_wording();
        let mut data = part(
            "Data",
            vec![
                actions(
                    "history.export",
                    m::history(),
                    // Nothing offered while the history is read.
                    history_buttons(plays, w.importing_plays)
                        .iter()
                        .filter(|_| !w.reading_plays)
                        .map(|b| b.label()),
                    if w.reading_plays {
                        m::history_reading()
                    } else if w.importing_plays {
                        m::history_importing()
                    } else if plays == 0 {
                        m::history_none()
                    } else {
                        m::history_plays(plays)
                    },
                    m::history_description(self.world.platform.l10n()),
                ),
                actions(
                    "reset.settings",
                    m::reset_settings(),
                    [m::reset_settings_button()],
                    "",
                    m::reset_settings_description(wording),
                ),
                songs,
                // Stage 2 of a room's song list: per device.
                choice(
                    "room_ahead",
                    m::room_ahead(),
                    labels(&ROOM_AHEAD),
                    pos(&ROOM_AHEAD, self.settings.room_ahead()),
                    m::room_ahead_description(
                        ROOM_AHEAD
                            .iter()
                            .find(|(v, _)| *v == crate::state::settings::device_room_ahead())
                            .map_or_else(m::room_ahead_everything, |(_, l)| l()),
                    ),
                ),
                self.twitch_row(),
                actions(
                    "privacy",
                    ddi_l10n::msg::pages::privacy(),
                    [m::privacy_button()],
                    "",
                    m::privacy_description(self.world.platform.l10n()),
                ),
                actions(
                    "terms",
                    ddi_l10n::msg::pages::terms(),
                    [m::terms_button()],
                    "",
                    m::terms_description(self.world.platform.l10n()),
                ),
                choice(
                    "usage_stats",
                    m::usage_stats(),
                    on_off(),
                    self.settings.usage_stats as usize,
                    m::usage_stats_description(self.world.platform.l10n()),
                ),
                actions(
                    "reset.everything",
                    m::reset_everything(),
                    if w.importing {
                        vec![]
                    } else {
                        vec![m::reset_everything_button()]
                    },
                    if w.importing {
                        m::reset_importing().into()
                    } else {
                        String::new()
                    },
                    m::reset_everything_description(wording),
                ),
            ],
        );
        // The web's own error reports, after Usage statistics (desktop
        // sends none); the browser's Global Privacy Control turns them off
        // whatever the row says, and its description says so then.
        if self.world.platform == Platform::Web
            && let Some(at) = data.options.iter().position(|o| o.id == "usage_stats")
        {
            data.options.insert(
                at + 1,
                choice(
                    "error_reports",
                    m::error_reports(),
                    on_off(),
                    self.settings.error_reports as usize,
                    if self.world.privacy_signal {
                        m::error_reports_signal()
                    } else {
                        m::error_reports_description()
                    },
                ),
            );
        }
        data
    }

    /// Whose wording the songs' rows take (`$platform`): desktop's where
    /// song folders are read in place, the web's where songs are
    /// imported.
    fn songs_wording(&self) -> &'static str {
        if self.world.folders.is_some() {
            Platform::Desktop.l10n()
        } else {
            Platform::Web.l10n()
        }
    }

    fn has_imported_skins(&self) -> bool {
        self.world
            .noteskins
            .iter()
            .any(|(k, _)| !k.starts_with(BUNDLED))
    }

    /// Applies a row's new value and saves; what the shell does after,
    /// or `None` when nothing changed.
    pub fn change(&mut self, id: &str, i: usize) -> Option<Effect> {
        // This room's: the room's to take, never the settings'.
        if id.starts_with(super::options_room::PREFIX) {
            let room = self.room.as_mut()?;
            return room.change(id, i).then_some(Effect::Plain);
        }
        let before = self.settings.clone();
        let layout_before = self.bind_layout.id.clone();
        let style_pad = id
            .strip_prefix("pad_style.")
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| self.pads().into_iter().nth(n))
            .map(|p| p.0);
        let languages = self.languages();
        let s = &mut self.settings;
        let on = i == 1;
        match id {
            // Battle → When you host (round ST3).
            _ if id.starts_with(super::options_room::HOST_PREFIX) => {
                let mut d = s.host_defaults();
                if super::options_room::host_change(&mut d, id, i) {
                    s.set_host_defaults(d);
                }
            }
            _ if style_pad.is_some() => {
                let id = style_pad.unwrap();
                let style = crate::controller_hints::Style::ALL
                    .get(i)
                    .copied()
                    .unwrap_or_default();
                if style == crate::controller_hints::Style::Auto {
                    s.controller_styles.remove(&id);
                } else {
                    s.controller_styles.insert(id, style);
                }
            }
            "speed" => {
                if let Some(v) = self.speeds().get(i) {
                    self.settings.speed = *v;
                }
            }
            "speed_source" => s.speed_source = at(&SPEED_SOURCES, i),
            "reverse" => s.reverse = on,
            "field_place" => {
                s.field_place = at(&FIELD_PLACES, i);
                s.hand_layout = HandLayout::FollowField;
            }
            "hand_layout" => {
                s.hand_layout = at(&HAND_LAYOUTS, i);
                if let Some(place) = s.hand_layout.field() {
                    s.field_place = place;
                }
            }
            "hand_frame_width" => s.hand_frame_width = 30 + i.min(7) as u8 * 10,
            "hand_frame_height" => s.hand_frame_height = 50 + i.min(5) as u8 * 10,
            "scroll_action" => s.scroll_action = at(&SCROLL_ACTIONS, i),
            "turn" => s.transform.turn = at(&TURNS, i),
            "appearance" => s.appearance = at(&APPEARANCES, i),
            "lane_cover" => s.lane_cover.mode = at(&COVER_MODES, i),
            "cover_sudden" => s.lane_cover.sudden = i.min(usize::from(LaneCover::FULL)) as u8,
            "cover_hidden" => s.lane_cover.hidden = i.min(usize::from(LaneCover::FULL)) as u8,
            "cut" => s.transform.cut = at(&CUTS, i),
            "at_once" => s.transform.at_once = at(&AT_ONCE, i),
            "simplify_onigiri" => s.simplify_onigiri = on,
            "simplify_center" => s.simplify_center = at(&CENTER_VERSIONS, i),
            "convert_pump_single" => s.convert_pump_single = on,
            "convert_five_keys" => s.convert_five_keys = on,
            "usage_stats" => s.usage_stats = on,
            "error_reports" => s.error_reports = on,
            "no_holds" => s.transform.no_holds = on,
            "no_stretch" => s.transform.no_stretch = on,
            "ruleset_mode" => s.ruleset_mode = at(&RULESET_MODES, i),
            "ruleset" => {
                if let Some(r) = ddi_engine::rules::presets::all().get(i) {
                    s.ruleset = r.id.clone();
                }
            }
            "holds" => s.holds = at(&HOLD_STYLES, i),
            "fail" => s.stepmania.fail = at(&FAIL_TYPES, i),
            "life" => s.stepmania.life = level_at(i, LIFE_SCALES.len()),
            "judge" => s.stepmania.judge = level_at(i, JUDGE_SCALES.len()),
            "life_type" => s.stepmania.life_type = at(&LIFE_TYPES, i),
            "lives" => s.stepmania.lives = level_at(i, usize::from(StepManiaOptions::MAX_LIVES)),
            "ddr_gauge" => s.stepmania.gauge = DdrGauge::ALL.get(i).copied().unwrap_or_default(),
            "ddi.difficulty" => s.ddi.difficulty = at(&DDI_DIFFICULTIES, i),
            "ddi.boos" => s.ddi.boos = i == 1,
            "ddi.practice" => s.ddi.practice = i == 1,
            "ddi.score" => s.ddi_score = at(&SCORE_DISPLAYS, i),
            "ddi.words" => {
                s.judgment_words = judgment_words().get(i).copied().unwrap_or_default();
                // Shown so from the next frame (the preview's, a play's).
                ddi_l10n::judgments::set_words(s.judgment_words.words());
            }
            "danoni.gauge" => {
                s.danoni.gauge = DANONI_GAUGES
                    .get(i)
                    .and_then(|(g, _)| *g)
                    .map(str::to_string)
            }
            "danoni.range" => s.danoni.range = JudgeRange::ALL.get(i).copied().unwrap_or_default(),
            "danoni.excessive" => {
                s.danoni.excessive = match i {
                    1 => Some(false),
                    2 => Some(true),
                    _ => None,
                }
            }
            "audio_offset" => s.audio_offset = offset_at(i),
            "visual_offset" => s.visual_offset = offset_at(i),
            "volume" => s.volume = slider_to_volume(i as f32 / 100.0),
            "assist_clap" => s.assist_clap = on,
            "mine_sound" => s.mine_sound = on,
            SOUND_OUTPUT => {
                if let Some(c) = self.output_choices().into_iter().nth(i) {
                    self.settings.sound_output = c.output;
                }
            }
            "announcer" => {
                if let Some((k, _)) = self.world.announcers.get(i) {
                    // A voice chosen over a stored Off: its lines still
                    // None, as the row showed them.
                    if s.announcer.is_none() {
                        s.announcer_lines = AnnouncerLines::None;
                    }
                    s.announcer = Some(k.clone());
                }
            }
            "announcer_lines" => {
                if let Some(lines) = AnnouncerLines::ALL.get(i) {
                    s.set_lines(*lines);
                }
            }
            "announcer_volume" => s.announcer_volume = slider_to_volume(i as f32 / 100.0),
            id if id.starts_with(ANNOUNCER_TAG) => {
                if let Some(key) = s.announcer.clone()
                    && let Some(tag) = self.world.announcer_offers.get(&key).and_then(|o| {
                        o.tags
                            .iter()
                            .find(|t| t.name == id[ANNOUNCER_TAG.len()..])
                            .cloned()
                    })
                {
                    self.settings.set_announcer_param(
                        &key,
                        &pool::tag_value_name(&tag.name),
                        Some(ParamValue::Bool(i == 1)),
                        Some(&ParamValue::Bool(tag.default)),
                    );
                }
            }
            id if id.starts_with(ANNOUNCER_PARAM) => {
                if let Some(key) = s.announcer.clone()
                    && let Some(p) = self.world.announcer_offers.get(&key).and_then(|o| {
                        o.parameters
                            .iter()
                            .find(|p| p.name == id[ANNOUNCER_PARAM.len()..])
                            .cloned()
                    })
                {
                    let stored = self.settings.announcer_params(&key);
                    let (_, values, _) = param_values(&p, stored.get(&p.name), None);
                    if let Some(v) = values.get(i) {
                        self.settings.set_announcer_param(
                            &key,
                            &p.name,
                            Some(v.clone()),
                            Some(&p.default),
                        );
                    }
                }
            }
            ANNOUNCER_LANGUAGE => {
                if let Some(key) = s.announcer.clone()
                    && let Some((_, choice)) = self
                        .announcer_languages(&key)
                        .and_then(|c| c.into_iter().nth(i))
                {
                    self.settings
                        .set_announcer_param(&key, pool::LANGUAGE, choice.value(), None);
                }
            }
            "show_deltas" => s.show_deltas = on,
            "ghost" => s.ghost = on,
            "dancing_hand" => s.dancing_hand = on,
            "dancing_hand_multiplayer" => s.dancing_hand_multiplayer = on,
            "opponent_fields" => s.opponent_fields = at(&OPPONENT_FIELDS, i),
            "stage_results" => s.stage_results = at(&STAGE_RESULTS, i),
            "touch_controls" => s.touch_controls = at(&TOUCH_STYLES, i),
            "touch_hand" => s.touch_hand = at(&TOUCH_HANDS, i),
            "touch_size" => s.touch_size = at(&TOUCH_SIZES, i),
            "twitch_chat" => {
                let level = at(&TWITCH_CHAT, i);
                // Turned on where this device is signed in and its Twitch
                // access lacks the chat's scope: the trip through Twitch
                // first (round TW3, `state::twitch`), the setting made once
                // it is there. Not signed in here (singleplayer, or
                // multiplayer not opened this session): the setting alone,
                // nothing asked of our server or Twitch (round TW7); a
                // room says what to do if the access lacks it.
                if s.twitch_chat == ddi_chat::Level::Off
                    && level != ddi_chat::Level::Off
                    && self.world.twitch.signed_in
                    && !self.world.twitch.grants("chat")
                {
                    crate::state::twitch::want_chat_scope(level);
                } else {
                    s.twitch_chat = level;
                }
            }
            "chat_style" => s.chat_style = at(&CHAT_STYLES, i),
            "chat_names" => s.chat_names = on,
            "chat_emotes_from" => s.chat_emotes_from = at(&EMOTES_FROM, i),
            "chat_opacity" => {
                s.chat_opacity = CHAT_OPACITIES.get(i).copied().unwrap_or(crate::state::settings::CHAT_OPACITY)
            }
            "room_ahead" => s.room_ahead = Some(at(&ROOM_AHEAD, i)),
            "chart_ratings" => {
                s.chart_ratings = at(&CHART_RATINGS, i);
                s.show_ratings();
            }
            "receptor_snap" => s.receptor_snap = on,
            "lyrics" => s.lyrics = on,
            "random_movies" => s.random_movies = on,
            "generated_background" => s.generated_background = at(&GENERATED, i),
            "generated_over_pictures" => s.generated_over_pictures = on,
            "generated_palette" => s.generated_palette = at(&PALETTES, i),
            "bg_brightness" => s.bg_brightness = i as f32 / 20.0,
            "video" => s.video = at(&VIDEOS, i),
            "background_frame" => s.background_frame = at(&FRAMES, i),
            "field_filter" => s.field_filter = FIELD_FILTERS.get(i).copied().unwrap_or(0.0),
            "cursor_size" => s.cursor_size = (i.min(48) + 16) as f32,
            "cursor_style" => s.cursor_style = at(&CURSORS, i),
            "reduced_motion" => s.reduced_motion = at(&REDUCED_MOTION, i),
            "language" => {
                s.language = i
                    .checked_sub(1)
                    .and_then(|i| languages.get(i))
                    .map(|l| l.tag.to_string())
            }
            "start_countdown" => {
                s.start_countdown = START_COUNTDOWNS.get(i).copied().unwrap_or(0.0)
            }
            "song_ending" => s.song_ending = at(&SONG_ENDINGS, i),
            "song_end_fade" => s.song_end_fade = SONG_END_FADES.get(i).copied().unwrap_or(0.0),
            "graphics" => s.graphics = at(&GRAPHICS, i),
            "debug" => s.debug = on,
            SHOW_ADVANCED => s.level = if on { Level::Advanced } else { Level::Basic },
            "fast_pad_poll" => s.fast_pad_poll = on,
            "noteskin" => {
                s.noteskin = i.checked_sub(1).and_then(|n| {
                    skins_of(&self.world.noteskins, false)
                        .get(n)
                        .map(|(k, _)| k.clone())
                })
            }
            id if id.starts_with(SKIN_ROW) => {
                let key = s.noteskin.clone().unwrap_or_else(|| INFINITO.to_string());
                self.set_param(&key, &id[SKIN_ROW.len()..], i);
            }
            id if id.starts_with(PUMP_SKIN_ROW) => {
                if let Some(key) = s.pump_noteskin.clone() {
                    self.set_param(&key, &id[PUMP_SKIN_ROW.len()..], i);
                }
            }
            "pump_noteskin" => {
                s.pump_noteskin = i.checked_sub(1).and_then(|n| {
                    skins_of(&self.world.noteskins, true)
                        .get(n)
                        .map(|(k, _)| k.clone())
                });
            }
            "preview_layout" => {
                if let Some(l) = self.bind_layouts().into_iter().nth(i) {
                    self.preview_layout = Some(l.id);
                }
            }
            "bind_layout" => {
                if let Some(l) = self.bind_layouts().into_iter().nth(i) {
                    self.bind_layout = l;
                }
            }
            other => {
                // A device's offset.
                let mut parts = other.split('.');
                if let (Some("profile"), Some(kind), Some(n)) =
                    (parts.next(), parts.next(), parts.next())
                    && let Ok(n) = n.parse::<usize>()
                {
                    let list = if kind == "audio" {
                        &mut s.audio_profiles
                    } else {
                        &mut s.display_profiles
                    };
                    if let Some(p) = list.get_mut(n) {
                        p.offset = offset_at(i);
                        p.calibrated = true;
                    }
                }
            }
        }
        let changed = self.settings != before
            || self.bind_layout.id != layout_before
            || id == "preview_layout";
        if self.settings != before && !self.transient {
            self.settings.save();
        }
        let s = &self.settings;
        changed.then(|| {
            if s.volume != before.volume {
                Effect::Volume
            } else if s.announcer != before.announcer
                || s.announcer_lines != before.announcer_lines
                || s.announcer_volume != before.announcer_volume
                || s.announcer_params != before.announcer_params
            {
                Effect::Announce
            } else if s.language != before.language {
                Effect::Language
            } else if s.reduced_motion != before.reduced_motion {
                Effect::Motion
            } else {
                Effect::Plain
            }
        })
    }

    /// What pressing button `button` of row `id` does: done here, or
    /// what the shell must do.
    pub fn action(&mut self, id: &str, button: usize) -> Act {
        // This room's buttons, and When you host's CPU opponents.
        if id == super::options_room::KEEP {
            if let Some(room) = &self.room {
                let r = room.room.borrow();
                let kept = self.settings.host_defaults().from_room(&r);
                drop(r);
                self.settings.set_host_defaults(kept);
                if !self.transient {
                    self.settings.save();
                }
                self.notice = m::room_kept().into();
            }
            return Act::Done;
        }
        if id == super::options_room::HOST_CPUS {
            return Act::Room(super::options_room::RoomAct::Roster { host: true });
        }
        if id.starts_with(super::options_room::PREFIX) {
            return match self.room.as_mut().map(|r| r.action(id, button)) {
                Some(super::options_room::RoomAct::Done) => Act::Done,
                Some(super::options_room::RoomAct::Nothing) | None => Act::Nothing,
                Some(act) => Act::Room(act),
            };
        }
        let before = self.settings.clone();
        let layout = self.bind_layout.clone();
        let act = match (id, button) {
            (CALIBRATE, _) => Act::Calibrate,
            ("sample", _) => Act::Sample,
            ("demo", b) => Act::Demo { gl: b == 1 },
            (EXPERIMENTAL, _) => Act::Experimental,
            (super::options_diagnostics::DIAGNOSTICS, _) => Act::Diagnostics,
            ("noteskin.remove", _) => match self.settings.noteskin.clone() {
                Some(k) => Act::Confirm(Reset::Noteskin(k)),
                None => Act::Nothing,
            },
            ("pump_noteskin.remove", _) => match self.settings.pump_noteskin.clone() {
                Some(k) => Act::Confirm(Reset::Noteskin(k)),
                None => Act::Nothing,
            },
            ("announcer.studio", _) => Act::Studio,
            ("announcer.remove", _) => match self.settings.announcer.clone() {
                Some(k) => Act::Confirm(Reset::Announcer(k)),
                None => Act::Nothing,
            },
            ("bind.any", _) => Act::Bind(None),
            ("keys", 0) => Act::Bind(Some(DeviceId::Keyboard)),
            ("keys", _) => {
                self.settings.controls.reset_keyboard(&layout);
                self.notice = m::notice_keys_default(style_name(&layout.id, &layout.name)).into();
                Act::Done
            }
            ("privacy", _) => Act::Privacy,
            ("terms", _) => Act::Terms,
            ("twitch", _) if self.world.twitch.connected() => Act::Confirm(Reset::Twitch),
            // Asked now (round PC): who is signed in on this device.
            ("twitch", _)
                if matches!(
                    self.world.twitch.status,
                    TwitchStatus::Unasked | TwitchStatus::Unreachable
                ) =>
            {
                self.world.twitch.status = TwitchStatus::Checking;
                Act::CheckTwitch
            }
            ("history.export", _) if self.world.reading_plays => Act::Nothing,
            ("history.export", b) => {
                let buttons = history_buttons(self.world.plays, self.world.importing_plays);
                match buttons.get(b) {
                    Some(HistoryButton::Export) => Act::Export,
                    Some(HistoryButton::Import) => Act::ImportPlays,
                    Some(HistoryButton::Reset) => Act::Confirm(Reset::History),
                    None => Act::Nothing,
                }
            }
            (REJUDGE, _) if self.world.plays > 0 && !self.world.reading_plays => {
                self.notice = m::notice_rejudge(self.world.plays).into();
                Act::Rejudge
            }
            ("share.token", 1) => {
                self.settings.share_token.clear();
                // Sharing kept off with it (round HY: the web's address
                // turns it on for the page alone).
                self.settings.sharing = false;
                self.sharing_chosen();
                self.notice = m::notice_token_cleared().into();
                Act::Done
            }
            ("share.token", _) => Act::ShareToken,
            ("share.shares", _) if !self.settings.share_token.is_empty() => Act::ListShares,
            ("folders.add", 0) => Act::AddFolder,
            ("folders.add", _) => Act::Rescan,
            (id, b) if id.starts_with(CHANGED) => {
                let section = id[CHANGED.len()..].to_string();
                if b == 0 {
                    Act::Confirm(Reset::Advanced(section))
                } else {
                    // Show: Advanced, on the first of them.
                    let first = self.changed_in(&section).first().map(|o| o.id.clone());
                    self.settings.level = Level::Advanced;
                    if let Some(row) = first {
                        self.focus.set(Some((section, row)));
                    }
                    Act::Done
                }
            }
            ("reset.settings", _) => Act::Confirm(Reset::Settings),
            ("reset.songs", _) => Act::Confirm(Reset::Songs),
            ("reset.everything", _) => Act::Confirm(Reset::Everything),
            (other, b) => {
                let parts: Vec<&str> = other.split('.').collect();
                match parts.as_slice() {
                    ["folders", n] => n.parse().map_or(Act::Nothing, Act::RemoveFolder),
                    ["keys", "lane", n] => match (n.parse::<usize>(), b) {
                        (Ok(lane), 0) => Act::AddKey(lane),
                        (Ok(lane), _) => {
                            let mut table = self.settings.controls.keyboard(&layout);
                            if let Some(k) = table.get_mut(lane) {
                                k.clear();
                            }
                            self.settings.controls.set_keyboard(&layout, table);
                            Act::Done
                        }
                        _ => Act::Nothing,
                    },
                    // A default offset's Forget (round PX-J): every
                    // known device of its kind.
                    ["forget", kind] => {
                        if *kind == "audio" {
                            self.settings.audio_profiles.clear();
                        } else if *kind == "display" {
                            self.settings.display_profiles.clear();
                        }
                        Act::Done
                    }
                    ["forget", kind, n] => {
                        let list = if *kind == "audio" {
                            &mut self.settings.audio_profiles
                        } else {
                            &mut self.settings.display_profiles
                        };
                        if let Ok(n) = n.parse::<usize>()
                            && n < list.len()
                        {
                            sound_check::forget(list, n);
                        }
                        Act::Done
                    }
                    ["pad", n] => self.pad_action(n.parse().unwrap_or(usize::MAX), b),
                    ["pad", n, "lane", l] => match (n.parse::<usize>(), l.parse::<usize>()) {
                        (Ok(j), Ok(lane)) => self.pad_lane_action(j, lane, b),
                        _ => Act::Nothing,
                    },
                    _ => Act::Nothing,
                }
            }
        };
        if self.settings != before {
            self.settings.save();
        }
        act
    }

    fn pad_action(&mut self, j: usize, button: usize) -> Act {
        let Some((id, standard, count)) = self.pads().into_iter().nth(j) else {
            return Act::Nothing;
        };
        let layout = self.bind_layout.clone();
        let pad_use = self.pad_use(&id, &self.pads_with(&id, standard, count));
        let is_one_pad = self.layout_is_one_pad();
        match self
            .pad_buttons(&id, standard, &pad_use, is_one_pad)
            .get(button)
        {
            Some(PadButton::Bind) => Act::Bind(Some(DeviceId::Gamepad(id))),
            Some(PadButton::Clear) => {
                let mut pad = self.pad_entry(&id, standard);
                pad.set_table(&layout.id, vec![Vec::new(); layout.lane_count()]);
                self.settings.set_pad_bindings(pad);
                Act::Done
            }
            Some(PadButton::Defaults) => {
                self.settings
                    .controls
                    .reset_pad_table(&id, &layout.id, standard);
                Act::Done
            }
            Some(PadButton::Details) => {
                let pads = self.pads_with(&id, standard, count);
                let pad = pads.into_iter().find(|p| p.id == id);
                let name = self.pad_names().into_iter().nth(j);
                match (pad, name) {
                    (Some(pad), Some(name)) => {
                        Act::PadDetails(Box::new(super::options_pad_details::PadDetails {
                            name,
                            facts: crate::controller_hints::facts(&id),
                            connected: count,
                            pad,
                        }))
                    }
                    _ => Act::Nothing,
                }
            }
            Some(PadButton::Forget) => {
                let name = self.pad_name_of(&id);
                self.settings.controls.forget_pad(&id);
                self.settings.controller_styles.remove(&id);
                self.notice = m::notice_pad_forgotten(name).into();
                Act::Done
            }
            None => Act::Nothing,
        }
    }

    /// A lane row's button of the `j`th controller listed: Add button or
    /// Clear.
    fn pad_lane_action(&mut self, j: usize, lane: usize, button: usize) -> Act {
        let Some((id, standard, count)) = self.pads().into_iter().nth(j) else {
            return Act::Nothing;
        };
        let pad_use = self.pad_use(&id, &self.pads_with(&id, standard, count));
        match Self::pad_lane_buttons(&pad_use, count).get(button) {
            Some(LaneButton::Add) => Act::AddButton { id, lane },
            Some(LaneButton::Clear) => {
                let layout = self.bind_layout.clone();
                let mut table = self.pad_lanes(&id, standard);
                if let Some(c) = table.get_mut(lane) {
                    c.clear();
                }
                let mut pad = self.pad_entry(&id, standard);
                pad.set_table(&layout.id, table);
                self.settings.set_pad_bindings(pad);
                Act::Done
            }
            None => Act::Nothing,
        }
    }

    /// Controller `id`'s table for the layout shown: saved, else the
    /// standard defaults, else nothing on every lane.
    fn pad_lanes(&self, id: &str, standard: bool) -> Vec<Vec<String>> {
        let layout = &self.bind_layout;
        let mut table = self
            .settings
            .controls
            .pad_table(id, standard, layout)
            .unwrap_or_default();
        table.resize_with(layout.lane_count(), Vec::new);
        table
    }

    /// A control added to a lane of controller `id` for the layout shown
    /// (taken from any other lane: a control plays one lane only), as the
    /// keyboard's [`Self::add_key`]. The dialog never takes its Start or
    /// Back (they act before any lane).
    pub fn add_pad_control(&mut self, id: &str, lane: usize, control: &str) {
        let layout = self.bind_layout.clone();
        let standard = self.standard(id);
        let mut table = self.pad_lanes(id, standard);
        let mut from = None;
        for (i, controls) in table.iter_mut().enumerate() {
            if i != lane && controls.iter().any(|c| c == control) {
                from = Some(i);
            }
            controls.retain(|c| c != control);
        }
        if let Some(controls) = table.get_mut(lane) {
            controls.push(control.to_string());
        }
        let mut pad = self.pad_entry(id, standard);
        pad.set_table(&layout.id, table);
        self.settings.set_pad_bindings(pad);
        let shown = crate::controller_hints::binding_name(control);
        self.notice = moved_notice(&layout, &shown, from, lane);
        self.settings.save();
    }

    /// A controller's saved entry, else its standard defaults (so a table
    /// saved for one layout keeps the others' defaults), else a new one.
    fn pad_entry(&self, id: &str, standard: bool) -> PadBindings {
        self.settings
            .pad_bindings(id, standard)
            .unwrap_or_else(|| PadBindings {
                id: id.to_string(),
                ..PadBindings::default()
            })
    }

    /// Whether controller `id` has the standard mapping (as connected).
    pub fn standard(&self, id: &str) -> bool {
        self.world
            .connected
            .iter()
            .any(|p| p.id == id && p.standard)
    }

    /// A finished binding: the device's table for the layout shown (and a
    /// controller's Start and Back, kept when skipped).
    pub fn bound(&mut self, bound: Bound) {
        let layout = self.bind_layout.clone();
        let style = style_name(&layout.id, &layout.name);
        match bound {
            Bound::Keyboard(keys) => {
                self.settings.controls.set_keyboard(&layout, keys);
                self.notice = m::notice_keyboard_bound(&style).into();
            }
            Bound::Pad {
                id,
                table,
                start,
                back,
            } => {
                let mut pad = self.pad_entry(&id, self.standard(&id));
                pad.set_table(&layout.id, table);
                pad.start = start.or(pad.start);
                pad.back = back.or(pad.back);
                self.settings.set_pad_bindings(pad);
                self.notice = m::notice_pad_bound(self.pad_name_of(&id), &style).into();
            }
        }
        self.settings.save();
    }

    /// Sharing set by the person's own press (the token set or cleared):
    /// what an address gave for the page is let go, as the experimental
    /// settings' switch lets it go, and the page follows at once (the
    /// Sharing rows, song select's Share…).
    fn sharing_chosen(&mut self) {
        crate::state::settings::forget_given(crate::state::experimental::Switch::Sharing);
    }

    /// The upload token typed into its dialog, kept.
    pub fn set_share_token(&mut self, token: &str) {
        self.settings.share_token = token.trim().to_string();
        // Sharing is kept on where a token is set, off where it is
        // cleared (round HY, 2026-11-25: the web's `#/?share=1` turns it
        // on for the page alone, never stored, so that a link cannot
        // change a stranger's settings; setting the token keeps it).
        self.settings.sharing = !self.settings.share_token.is_empty();
        self.sharing_chosen();
        self.notice = if self.settings.share_token.is_empty() {
            m::notice_token_cleared()
        } else {
            m::notice_token_set()
        }
        .into();
        self.settings.save();
    }

    /// A key added to a lane of the keyboard (taken from any other lane:
    /// a key plays one lane only).
    pub fn add_key(&mut self, lane: usize, code: &str) {
        let layout = self.bind_layout.clone();
        let mut table = self.settings.controls.keyboard(&layout);
        let mut from = None;
        for (i, keys) in table.iter_mut().enumerate() {
            if i != lane && keys.iter().any(|k| k == code) {
                from = Some(i);
            }
            keys.retain(|k| k != code);
        }
        if let Some(keys) = table.get_mut(lane) {
            keys.push(code.to_string());
        }
        self.settings.controls.set_keyboard(&layout, table);
        self.notice = moved_notice(&layout, code, from, lane);
        self.settings.save();
    }

    /// The settings' part of a reset (the shell removes the songs).
    pub fn reset(&mut self, r: &Reset) {
        match r {
            Reset::Settings | Reset::Everything => {
                let offsets = std::mem::take(&mut self.settings.song_offsets);
                self.settings = Settings::default();
                if *r == Reset::Settings {
                    self.settings.song_offsets = offsets;
                }
                self.bind_layout = Layout::dance_single();
                // In effect at once, as at a launch; the notice below is
                // in the language gone back to.
                self.settings.choose_language();
            }
            Reset::Songs => {
                self.settings
                    .song_offsets
                    .retain(|id, _| !id.starts_with("u-"));
                if self
                    .settings
                    .noteskin
                    .as_deref()
                    .is_some_and(|k| !k.starts_with(BUNDLED))
                {
                    self.settings.noteskin = None;
                }
                if self
                    .settings
                    .pump_noteskin
                    .as_deref()
                    .is_some_and(|k| !k.starts_with(BUNDLED))
                {
                    self.settings.pump_noteskin = None;
                }
                self.settings
                    .skin_params
                    .retain(|k, _| k.starts_with(BUNDLED));
                // The web's are removed; desktop's folders forgotten.
                // Ours stay.
                if self
                    .settings
                    .announcer
                    .as_deref()
                    .is_some_and(|k| !ddi_library::announcer::is_bundled(k))
                {
                    self.settings.announcer = Some(BUILT_IN_ANNOUNCER.into());
                }
                self.settings
                    .announcer_params
                    .retain(|k, _| ddi_library::announcer::is_bundled(k));
            }
            Reset::History => {}
            // Each changed Advanced row of the section to its default, as
            // its row would set it.
            Reset::Advanced(section) => {
                let count = self.changed_count_in(section);
                let rows = self.changed_in(section);
                let transient = std::mem::replace(&mut self.transient, true);
                // Last first: a row's dependents follow it in the tree (a
                // pump skin's parameters after the pump skin's row), and
                // each is reset while the row it depends on still has the
                // value that shows it (the pump skin reset first, its
                // parameters' rows would set nothing).
                for o in rows.iter().rev() {
                    if o.id == EXPERIMENTAL {
                        // Its switches, each to its default (on every
                        // platform: they are settings).
                        crate::state::experimental::reset_all(&mut self.settings);
                    } else if let Some(d) = o.default {
                        self.change(&o.id, d);
                    }
                }
                self.transient = transient;
                self.notice = m::notice_advanced_reset(count).into();
            }
            // The access is gone from the row, and (round TB) nothing of
            // it is asked for again at the next sign-in.
            Reset::Twitch => {
                self.world.twitch.features.clear();
                self.settings.twitch_used.clear();
                self.notice = ddi_l10n::msg::twitch::notice_disconnected().into();
            }
            // What was chosen and is gone: the built-in speaks for it.
            Reset::Announcer(k) => {
                if self.settings.announcer.as_deref() == Some(k.as_str()) {
                    self.settings.announcer = Some(BUILT_IN_ANNOUNCER.into());
                }
                self.settings.announcer_params.remove(k);
            }
            Reset::Noteskin(k) => {
                if self.settings.noteskin.as_deref() == Some(k.as_str()) {
                    self.settings.noteskin = None;
                }
                if self.settings.pump_noteskin.as_deref() == Some(k.as_str()) {
                    self.settings.pump_noteskin = None;
                }
                self.settings.skin_params.remove(k);
            }
        }
        self.settings.save();
        if *r == Reset::Settings {
            self.notice = m::notice_settings_reset().into();
        }
    }

    /// The noteskins changed: a chosen one no longer there is let go
    /// (when every skin could be read: `complete`).
    pub fn set_noteskins(&mut self, skins: Vec<(String, String)>, lua_off: bool, complete: bool) {
        if complete
            && self
                .settings
                .let_go_missing_skins(|k| skins.iter().any(|(key, _)| key == k))
        {
            self.settings.save();
        }
        self.world.noteskins = skins;
        self.world.noteskins_listed = true;
        self.world.default_lua_off = lua_off;
    }

    /// The announcers one can choose `(key, name)`, listed ours first,
    /// then by name: a chosen one no longer there is let go (when every
    /// one could be read: `complete`).
    pub fn set_announcers(&mut self, mut announcers: Vec<(String, String)>, complete: bool) {
        announcers.sort_by_cached_key(|(key, name)| {
            (
                !ddi_library::announcer::is_bundled(key),
                name.to_lowercase(),
            )
        });
        if complete
            && self
                .settings
                .let_go_missing_announcer(|k| announcers.iter().any(|(key, _)| key == k))
        {
            self.settings.save();
        }
        self.world.announcers = announcers;
    }

    /// The announcers one can choose, as the shell keeps them: listed by
    /// their names in the UI's language ([`OptionsModel::set_announcers`])
    /// with what each offers.
    pub fn set_announcers_kept(&mut self, kept: &[ddi_library::announcer::Kept], complete: bool) {
        let ui = ddi_l10n::current().tag;
        let list = kept.iter().map(|k| (k.key(), k.display_name(ui))).collect();
        self.world.announcer_offers = kept
            .iter()
            .map(|k| {
                let key = k.key();
                let offered = k.offered(&self.settings.announcer_params(&key), ui);
                (key, offered)
            })
            .collect();
        self.set_announcers(list, complete);
    }

    /// The parameters the skins declare, by key (the shell reads them
    /// with the skins, [`ddi_noteskin::params::Declared::of_skin`]).
    pub fn set_skin_parameters(
        &mut self,
        parameters: std::collections::BTreeMap<String, Vec<Parameter>>,
    ) {
        self.world.skin_parameters = parameters;
    }
}

/// The announcer's Language row.
pub const ANNOUNCER_LANGUAGE: &str = "announcer.language";
/// The ids of the announcer's tags' rows (then the tag), and of its
/// parameters' (then the name).
pub const ANNOUNCER_TAG: &str = "announcer.tag.";
pub const ANNOUNCER_PARAM: &str = "announcer.param.";

/// The ids of the chosen skin's parameters' rows (then the name), and of
/// the chosen pump skin's.
const SKIN_ROW: &str = "skin.";
const PUMP_SKIN_ROW: &str = "pump_skin.";

/// A parameter's row: its values' labels, the values, and which is
/// `stored`'s (as its declaration takes it, else the default's). A color
/// off the palette is offered after it. The labels are the skin's own
/// (data), but for a switch's Off and On and a bundled `skin`'s choices
/// (`crate::skin_text`; an announcer's parameters have no `skin`).
fn param_values(
    p: &Parameter,
    stored: Option<&ParamValue>,
    skin: Option<&str>,
) -> (Vec<String>, Vec<ParamValue>, usize) {
    let current = stored
        .and_then(|v| p.accept(v))
        .unwrap_or_else(|| p.default.clone());
    let data = |s: &str| -> String { UiText::data(s).into() };
    let (labels, values): (Vec<String>, Vec<ParamValue>) = match &p.kind {
        ParamKind::Choice(choices) => choices
            .iter()
            .map(|c| {
                let label = match skin {
                    Some(key) => crate::skin_text::choice(key, p, c).into(),
                    None => data(&c.label),
                };
                (label, ParamValue::Text(c.id.clone()))
            })
            .unzip(),
        ParamKind::Toggle => (
            on_off().map(String::from).to_vec(),
            vec![ParamValue::Bool(false), ParamValue::Bool(true)],
        ),
        ParamKind::Number { unit, .. } => p
            .numbers()
            .into_iter()
            .map(|n| {
                (
                    data(&format!("{}{unit}", trim_number(n, 2))),
                    ParamValue::Number(n),
                )
            })
            .unzip(),
        ParamKind::Color(palette) => {
            let mut pairs: Vec<(String, ParamValue)> = palette
                .iter()
                .map(|c| (data(&c.label), ParamValue::Text(c.id.clone())))
                .collect();
            if let ParamValue::Text(t) = &current
                && !pairs.iter().any(|(_, v)| v == &current)
            {
                pairs.push((data(t), current.clone()));
            }
            pairs.into_iter().unzip()
        }
    };
    let at = match &current {
        ParamValue::Number(n) => values
            .iter()
            .position(|v| matches!(v, ParamValue::Number(x) if (x - n).abs() < 1e-9))
            .unwrap_or(0),
        _ => values.iter().position(|v| *v == current).unwrap_or(0),
    };
    (labels, values, at)
}

impl OptionsModel {
    /// The skins of [`World::noteskins`] for every layout (dance's).
    fn dance_skins(&self) -> Vec<(String, String)> {
        skins_of(&self.world.noteskins, false)
    }

    /// The pump skins of [`World::noteskins`].
    fn pump_skins(&self) -> Vec<(String, String)> {
        skins_of(&self.world.noteskins, true)
    }
}

impl OptionsModel {
    /// The languages the Language row offers after the system's: the
    /// shipped ones and the previews, the pseudo-languages too with the
    /// debug overlay on, and the one chosen whatever it is.
    fn languages(&self) -> Vec<&'static ddi_l10n::Language> {
        let mut offered = ddi_l10n::offered(self.settings.debug);
        if let Some(chosen) = self.settings.language.as_deref().and_then(ddi_l10n::find)
            && !offered.contains(&chosen)
        {
            offered.push(chosen);
        }
        offered
    }

    /// The UI's language (plan `localization`): each language
    /// named in itself, the system's first.
    fn language_row(&self) -> OptionDef {
        let languages = self.languages();
        let mut names: Vec<String> =
            vec![m::language_system(ddi_l10n::system_language().name).into()];
        names.extend(languages.iter().map(|l| UiText::data(l.name).into()));
        let index = self
            .settings
            .language
            .as_deref()
            .and_then(|t| languages.iter().position(|l| l.tag.eq_ignore_ascii_case(t)))
            .map_or(0, |i| i + 1);
        let mut def = row(
            "language",
            m::language(),
            OptionKind::Choices(names),
            index,
            m::language_description(),
        );
        // The language chosen named in the UI's language under its own
        // name, where they differ (round PX-L; the system's choice none).
        def.note = self.language_subtitles().swap_remove(index);
        def
    }

    /// Under each of the Language row's values, its language's name in
    /// the UI's language where that is not the language itself (round
    /// PX-L: "Japanese" under 日本語 in English); empty for the system's
    /// choice, the UI's own language and the pseudo-languages.
    pub(crate) fn language_subtitles(&self) -> Vec<String> {
        let mut out = vec![String::new()];
        out.extend(self.languages().into_iter().map(|l| language_named_here(l).unwrap_or_default()));
        out
    }
}

/// The message naming the language of `tag`
/// (`options-language-name-<tag>`, round PX-L).
pub(crate) fn language_name_id(tag: &str) -> String {
    format!("options-language-name-{}", tag.to_ascii_lowercase())
}

/// Language `l` named in the UI's language, where it is another language
/// than the UI's and not a pseudo-language.
fn language_named_here(l: &ddi_l10n::Language) -> Option<String> {
    if l.status == ddi_l10n::Status::Pseudo || l.tag.eq_ignore_ascii_case(ddi_l10n::current().tag) {
        return None;
    }
    ddi_l10n::message(&language_name_id(l.tag)).map(String::from)
}

/// The pump skins of `skins`, or the others.
fn skins_of(skins: &[(String, String)], pump: bool) -> Vec<(String, String)> {
    skins
        .iter()
        .filter(|(k, _)| crate::state::settings::is_pump_skin(k) == pump)
        .cloned()
        .collect()
}

/// Section `s` at Basic: its Basic rows (a hidden row's heading carried
/// to the next row shown under it), then, where any of its Advanced rows
/// differ from their defaults, a row counting them with Reset and Show;
/// `None` where it has neither (an Advanced section: nothing of it shows).
fn basic_view(s: OptionSection, revealed: &[String]) -> Option<OptionSection> {
    // A row each, in its home; the experimental settings' row its switches
    // changed (plan `ui-levels`, stage 4: nothing set there acts
    // unseen).
    let changed = s
        .options
        .iter()
        .filter(|o| o.also.is_none() && o.level == Level::Advanced)
        .map(OptionDef::changed_count)
        .sum::<usize>();
    let mut rows = Vec::new();
    let mut carried: Option<String> = None;
    for mut o in s.options {
        // An Advanced row a find opened shows for the visit, in its home.
        let shown = o.level == Level::Basic || (o.also.is_none() && revealed.contains(&o.id));
        if shown {
            match o.heading {
                Some(_) => carried = None,
                None => o.heading = carried.take(),
            }
            rows.push(o);
        } else if o.heading.is_some() {
            carried = o.heading.take();
        }
    }
    if changed > 0 {
        let mut count = actions(
            &format!("{CHANGED}{}", s.id),
            m::advanced_changed(changed),
            [m::advanced_changed_reset(), m::advanced_changed_show()],
            "",
            m::advanced_changed_description(changed),
        );
        // Show lit first: Start shows them, Reset asks before it acts.
        count.index = 1;
        rows.push(count);
    }
    // Its lead goes with its rows: only the count shows of it.
    (!rows.is_empty()).then_some(OptionSection {
        options: rows,
        lead: String::new(),
        ..s
    })
}

/// A part of the rows, by topic (`id`, the section it was before the
/// tree; `super::options_tree` puts its rows in their sections).
fn part(id: &str, options: Vec<OptionDef>) -> OptionSection {
    OptionSection {
        id: id.into(),
        options,
        ..OptionSection::default()
    }
}

/// A row of Settings (the model's, This room's, When you host's, the
/// plugins'): its level from the levels' table
/// (`super::options_levels::level_of`).
pub(super) fn row(
    id: &str,
    label: impl Into<String>,
    kind: OptionKind,
    index: usize,
    description: impl Into<String>,
) -> OptionDef {
    OptionDef {
        id: id.into(),
        label: label.into(),
        kind,
        index,
        note: String::new(),
        note_cut: None,
        current: false,
        foot: String::new(),
        description: description.into(),
        heading: None,
        // In doubt, Advanced (a test holds every row to the table).
        level: super::options_levels::level_of(id).unwrap_or(Level::Advanced),
        default: None,
        changes: None,
        group: String::new(),
        lead: String::new(),
        also: None,
        locked: false,
    }
}

pub(super) fn choice(
    id: &str,
    label: impl Into<String>,
    names: impl IntoIterator<Item = UiText>,
    index: usize,
    description: impl Into<String>,
) -> OptionDef {
    row(
        id,
        label,
        OptionKind::Choices(names.into_iter().map(String::from).collect()),
        index,
        description,
    )
}

/// Message `make` of `name` (data: a person's name), and where `name` is
/// in it (round VF, [`OptionDef::note_cut`]): found as a character no
/// message has, put in its place first.
fn with_name(make: impl Fn(UiText) -> UiText, name: &str) -> (String, Option<std::ops::Range<usize>>) {
    const MARK: &str = "\u{e000}";
    let marked = String::from(make(UiText::data(MARK)));
    let note = String::from(make(UiText::data(name)));
    let at = marked.find(MARK).filter(|_| !name.is_empty());
    let cut = at.map(|at| at..at + name.len()).filter(|r| note.get(r.clone()) == Some(name));
    (note, cut)
}

/// A switch's values.
pub(super) fn on_off() -> [UiText; 2] {
    [common::off(), common::on()]
}

pub(super) fn actions(
    id: &str,
    label: impl Into<String>,
    buttons: impl IntoIterator<Item = UiText>,
    note: impl Into<String>,
    description: impl Into<String>,
) -> OptionDef {
    let mut r = row(
        id,
        label,
        OptionKind::Actions(buttons.into_iter().map(String::from).collect()),
        0,
        description,
    );
    r.note = note.into();
    r
}

/// An offset stepper, −500 to +500 ms by 1.
fn offset(
    id: &str,
    label: impl Into<String>,
    seconds: f64,
    note: impl Into<String>,
    description: impl Into<String>,
) -> OptionDef {
    let ms = (seconds * 1000.0).round().clamp(-500.0, 500.0) as i32;
    let mut r = row(
        id,
        label,
        OptionKind::Stepper(formatted("offsets", || {
            (-500..=500)
                .map(|v| m::ms(format!("{v:+}")).into())
                .collect()
        })),
        (ms + 500) as usize,
        description,
    );
    r.note = note.into();
    r
}

fn offset_at(i: usize) -> f64 {
    (i as f64 - 500.0).clamp(-500.0, 500.0) / 1000.0
}

/// The settings row `id` at a value gives ([`OptionsModel::previewer`]).
pub type Previewer = Rc<dyn Fn(&str, usize) -> Settings>;

/// `s` as the field's preview shows it: on `preview_layout` where it
/// names one, without a chosen skin that is not there (as a play draws
/// it, and the Arrows row shows it).
fn for_preview(mut s: Settings, world: &World, preview_layout: Option<&String>) -> Settings {
    if let Some(l) = preview_layout {
        s.style = l.clone();
    }
    if world.noteskins_listed {
        s.let_go_missing_skins(|k| world.noteskins.iter().any(|(key, _)| key == k));
    }
    s
}

/// A row's value and the words for it: one table, in the order shown.
type Labeled<T> = (T, fn() -> UiText);

/// The words for each of a table's values, in its order.
fn labels<T>(table: &[Labeled<T>]) -> impl Iterator<Item = UiText> + '_ {
    table.iter().map(|(_, label)| label())
}

fn pos<T: PartialEq>(table: &[Labeled<T>], v: T) -> usize {
    table.iter().position(|(x, _)| *x == v).unwrap_or(0)
}

fn at<T: Copy + Default>(table: &[Labeled<T>], i: usize) -> T {
    table.get(i).map_or_else(T::default, |(v, _)| *v)
}

/// Levels `1..=n` as a stepper shows them.
fn levels(n: usize) -> Rc<[String]> {
    (1..=n).map(|l| l.to_string()).collect()
}

/// A level `1..=n`'s place in its stepper.
fn level_index(level: u8) -> usize {
    usize::from(level.max(1) - 1)
}

/// The level `1..=n` at a stepper's place.
fn level_at(i: usize, n: usize) -> u8 {
    (i.min(n - 1) + 1) as u8
}

/// A scroll speed as the rows show it ("×2.5"), to two places.
fn speed_text(speed: f64) -> String {
    m::speed_value((speed * 100.0).round() / 100.0).into()
}

/// Percentages 0 to 100 as a slider's or a stepper's values.
fn percents() -> Rc<[String]> {
    formatted("percents", || {
        (0..=100).map(|p| m::percent(p).into()).collect()
    })
}

/// A long list of values (offsets, percentages) formatted once per
/// language and level (a message may have an `.advanced` wording): the
/// rows are made again at every change, and a stepper or a slider shows
/// only the chosen one.
fn formatted(list: &'static str, make: impl FnOnce() -> Rc<[String]>) -> Rc<[String]> {
    /// By language, level and list.
    type Lists = HashMap<(&'static str, bool, &'static str), Rc<[String]>>;
    thread_local! {
        static LISTS: RefCell<Lists> = RefCell::default();
    }
    let key = (ddi_l10n::current().tag, ddi_l10n::advanced(), list);
    if let Some(values) = LISTS.with_borrow(|l| l.get(&key).cloned()) {
        return values;
    }
    let values = make();
    LISTS.with_borrow_mut(|l| l.insert(key, values.clone()));
    values
}

/// A volume's loudness, beside its slider ("-10 dB", "muted").
fn decibels(volume: f32) -> String {
    if volume > 0.0 {
        m::db((20.0 * volume.log10()).round()).into()
    } else {
        m::muted().into()
    }
}

/// What a key or control added to lane `to` of `layout` did: moved from
/// lane `from`, or added.
fn moved_notice(layout: &Layout, control: &str, from: Option<usize>, to: usize) -> String {
    match from {
        Some(f) => m::notice_moved(control, lane_name(layout, f), lane_name(layout, to)),
        None => m::notice_added(control, lane_name(layout, to)),
    }
    .into()
}

/// A controller's kind, as the Button hints row names it: by its brand,
/// or the word for one of none.
fn family_name(f: crate::controller_hints::Family) -> UiText {
    match f {
        crate::controller_hints::Family::Generic => m::pad_style_generic(),
        f => UiText::data(f.label()),
    }
}

/// Which of the known sound outputs, or displays, is in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeviceMark {
    /// The one at this place in the list.
    Now(usize),
    /// One with no offset of its own yet: it plays on the default.
    New,
    /// The shell does not know: the one seen last.
    Last(usize),
    /// Nothing is known of any.
    Unknown,
}

impl DeviceMark {
    /// As a play picks its offset (`Settings::audio_profile`): device `id`
    /// in use, as the shell says, among `profiles`.
    fn of(profiles: &[crate::state::settings::OffsetProfile], id: Option<&str>) -> DeviceMark {
        match id {
            Some(id) => crate::state::settings::find_profile(profiles, id)
                .map_or(DeviceMark::New, DeviceMark::Now),
            None => profiles
                .iter()
                .enumerate()
                .filter(|(_, p)| p.last_seen > 0.0)
                .max_by(|a, b| a.1.last_seen.total_cmp(&b.1.last_seen))
                .map_or(DeviceMark::Unknown, |(i, _)| DeviceMark::Last(i)),
        }
    }
}

/// A device the offsets are kept by, as the device rows (and
/// calibration's page) name it: worded from what its fingerprint said,
/// else from what its id says (a profile kept before), else its
/// description as stored (data).
pub(crate) fn device_name(p: &crate::state::settings::OffsetProfile) -> UiText {
    use ddi_platform::DeviceFacts;
    (p.facts.clone().and_then(facts_name))
        .or_else(|| DeviceFacts::from_id(&p.id).and_then(facts_name))
        .unwrap_or_else(|| UiText::data(&p.label))
}

/// A device by what its fingerprint says of it (`None`: a description
/// alone).
pub(crate) fn facts_name(facts: ddi_platform::DeviceFacts) -> Option<UiText> {
    use ddi_l10n::msg::devices as d;
    use ddi_platform::{AudioLink, DeviceFacts};
    Some(match facts {
        DeviceFacts::Audio {
            name,
            rate,
            latency_ms,
            link,
        } => {
            let khz = f64::from(rate) / 1000.0;
            match name {
                // The device's own name, as the system gives it.
                Some(name) => d::audio_named(UiText::data(name), khz, latency_ms),
                None => d::audio(
                    khz,
                    latency_ms,
                    match link {
                        Some(AudioLink::Wired) => "wired",
                        Some(AudioLink::Wireless) => "wireless",
                        Some(AudioLink::Unknown) => "unknown",
                        None => "none",
                    },
                ),
            }
        }
        DeviceFacts::Display {
            name,
            width,
            height,
            scale_percent,
            refresh_hz,
        } => {
            // Sizes as strings: a pixel count is never grouped (1,920).
            let (w, h) = (width.to_string(), height.to_string());
            let scale = f64::from(scale_percent) / 100.0;
            match (name, refresh_hz) {
                (Some(name), _) => d::display_named(UiText::data(name), w, h, scale),
                (None, Some(hz)) => d::display_refresh(w, h, scale, hz),
                (None, None) => d::display(w, h, scale),
            }
        }
        DeviceFacts::Described(_) => return None,
    })
}

const SPEED_SOURCES: [Labeled<SpeedSource>; 2] = [
    (SpeedSource::Player, m::speed_source_mine),
    (SpeedSource::Chart, m::speed_source_chart),
];
const SCROLL_ACTIONS: [Labeled<ScrollAction>; 4] = [
    (ScrollAction::Normal, m::scroll_action_normal),
    (ScrollAction::Boost, m::scroll_action_boost),
    (ScrollAction::Brake, m::scroll_action_brake),
    (ScrollAction::Wave, m::scroll_action_wave),
];
const TURNS: [Labeled<Turn>; 5] = [
    (Turn::Off, common::off),
    (Turn::Mirror, m::turn_mirror),
    (Turn::Left, m::turn_left),
    (Turn::Right, m::turn_right),
    (Turn::Shuffle, m::turn_shuffle),
];
const APPEARANCES: [Labeled<Appearance>; 5] = [
    (Appearance::Visible, m::appearance_normal),
    (Appearance::Hidden, m::appearance_hidden),
    (Appearance::Sudden, m::appearance_sudden),
    (Appearance::HiddenSudden, m::appearance_both),
    (Appearance::Stealth, m::appearance_stealth),
];
const CENTER_VERSIONS: [Labeled<CenterVersions>; 3] = [
    (CenterVersions::Off, common::off),
    (CenterVersions::Missing, m::simplify_center_missing),
    (CenterVersions::All, m::simplify_center_all),
];

const COVER_MODES: [Labeled<CoverMode>; 4] = [
    (CoverMode::Off, common::off),
    (CoverMode::Sudden, m::lane_cover_sudden),
    (CoverMode::Hidden, m::lane_cover_hidden),
    (CoverMode::HiddenSudden, m::lane_cover_both),
];

/// A cover's height row: its heights 0 to 100% by 1.
fn cover_height(id: &str, label: UiText, description: UiText, height: u8) -> OptionDef {
    row(
        id,
        label,
        OptionKind::Stepper(percents()),
        usize::from(height.min(LaneCover::FULL)),
        description,
    )
}

// A lane cover's stepper is its percentages.
const _: () = assert!(LaneCover::FULL == 100);

const CUTS: [Labeled<TimingCut>; 3] = [
    (TimingCut::Off, m::cut_all),
    (TimingCut::Quarters, m::cut_quarters),
    (TimingCut::Eighths, m::cut_eighths),
];
const AT_ONCE: [Labeled<AtOnce>; 3] = [
    (AtOnce::Any, m::at_once_any),
    (AtOnce::Two, m::at_once_two),
    (AtOnce::One, m::at_once_one),
];
const RULESET_MODES: [Labeled<RulesetMode>; 3] = [
    (RulesetMode::AllStepMania, m::ruleset_mode_ruleset),
    (RulesetMode::Original, m::ruleset_mode_game),
    (RulesetMode::AllDanoni, m::ruleset_mode_danoni),
];
const DDI_DIFFICULTIES: [Labeled<ddi_engine::rules::ddi::Difficulty>; 3] = [
    (ddi_engine::rules::ddi::Difficulty::Easy, m::ddi_easy),
    (ddi_engine::rules::ddi::Difficulty::Normal, m::ddi_normal),
    (ddi_engine::rules::ddi::Difficulty::Hard, m::ddi_hard),
];
const SCORE_DISPLAYS: [Labeled<ScoreDisplay>; 2] = [
    (ScoreDisplay::Score, m::ddi_score_score),
    (ScoreDisplay::Percent, m::ddi_score_percent),
];
/// The judgment words' choices (plan `ddi-ruleset`, round 4;
/// English first, the default since 2026-11-17): English, each other
/// language's (a language added later among them by itself), then the
/// menus' language.
fn judgment_words() -> Vec<JudgmentWords> {
    std::iter::once(JudgmentWords::English)
        .chain(
            ddi_l10n::LANGUAGES
                .iter()
                .filter(|l| l.tag != "en")
                .map(|l| JudgmentWords::Language(l.tag)),
        )
        .chain([JudgmentWords::Game])
        .collect()
}

/// A judgment words' choice as its row shows it: a language named in
/// itself, as the Language row names it ("English", "日本語").
fn judgment_words_label(words: JudgmentWords) -> UiText {
    let tag = match words {
        JudgmentWords::Game => return m::ddi_words_game(),
        JudgmentWords::English => "en",
        JudgmentWords::Language(tag) => tag,
    };
    UiText::data(ddi_l10n::find(tag).map_or(tag, |l| l.name))
}
const HOLD_STYLES: [Labeled<HoldStyle>; 3] = [
    (HoldStyle::ByGame, m::holds_by_game),
    (HoldStyle::Dance, m::holds_dance),
    (HoldStyle::Ticked, m::holds_ticked),
];
/// Dancing☆Onigiri's gauges by their names (`None`: the chart's first),
/// and whether each fails below a border.
const DANONI_GAUGES: [(Option<&str>, bool); 10] = [
    (None, false),
    (Some("Original"), false),
    (Some("Light"), false),
    (Some("Heavy"), false),
    (Some("NoRecovery"), false),
    (Some("SuddenDeath"), false),
    (Some("Practice"), false),
    (Some("Normal"), true),
    (Some("Easy"), true),
    (Some("Hard"), true),
];
const VIDEOS: [Labeled<VideoMode>; 3] = [
    (VideoMode::Auto, m::video_auto),
    (VideoMode::On, common::on),
    (VideoMode::Off, common::off),
];
const FIELD_PLACES: [Labeled<FieldPlace>; 5] = [
    (FieldPlace::Center, m::field_place_center),
    (FieldPlace::Left, m::field_place_left),
    (FieldPlace::Right, m::field_place_right),
    (FieldPlace::NearLeft, m::field_place_near_left),
    (FieldPlace::NearRight, m::field_place_near_right),
];

const GENERATED: [Labeled<GeneratedBackground>; 5] = [
    (GeneratedBackground::Sky, m::generated_background_sky),
    (GeneratedBackground::Bars, m::generated_background_bars),
    (
        GeneratedBackground::Kaleidoscope,
        m::generated_background_kaleidoscope,
    ),
    (GeneratedBackground::Field, m::generated_background_field),
    (GeneratedBackground::Rain, m::generated_background_rain),
];
const FRAMES: [Labeled<BackgroundFrame>; 4] = [
    (BackgroundFrame::Auto, m::background_frame_auto),
    (BackgroundFrame::FourThree, || UiText::data("4:3")),
    (BackgroundFrame::SixteenNine, || UiText::data("16:9")),
    (BackgroundFrame::Screen, m::background_frame_screen),
];
const REDUCED_MOTION: [Labeled<ReducedMotion>; 3] = [
    (ReducedMotion::Auto, m::reduced_motion_system),
    (ReducedMotion::On, common::on),
    (ReducedMotion::Off, common::off),
];
/// The default first (the Infinito cursor, since 2026-11-17).
/// The cursor style of Cursor's value `i` (Settings' General tile draws
/// the cursor chosen, `options_home_art`).
pub(crate) fn cursor_at(i: usize) -> CursorStyle {
    at(&CURSORS, i)
}

const CURSORS: [Labeled<CursorStyle>; 3] = [
    (CursorStyle::PointerTip, m::cursor_pointer),
    (CursorStyle::InfinitoArrow, m::cursor_infinito),
    (CursorStyle::System, m::cursor_system),
];
const CHART_RATINGS: [Labeled<ChartRatings>; 3] = [
    (ChartRatings::FromSong, m::chart_ratings_from_song),
    (ChartRatings::Msd, m::chart_ratings_msd),
    (ChartRatings::Estimate, m::chart_ratings_estimate),
];

const TWITCH_CHAT: [Labeled<ddi_chat::Level>; 3] = [
    (ddi_chat::Level::Off, common::off),
    (ddi_chat::Level::Emotes, m::twitch_chat_emotes),
    (ddi_chat::Level::Messages, m::twitch_chat_messages),
];

/// Each motion beside its mirror (round BP), as the chooser's rows show
/// them.
const CHAT_STYLES: [Labeled<ddi_chat::Style>; 4] = [
    (ddi_chat::Style::Across, m::chat_style_across),
    (ddi_chat::Style::AcrossFromLeft, m::chat_style_across_from_left),
    (ddi_chat::Style::Falling, m::chat_style_falling),
    (ddi_chat::Style::Rising, m::chat_style_rising),
];

const EMOTES_FROM: [Labeled<ddi_chat::EmotesFrom>; 2] = [
    (ddi_chat::EmotesFrom::TwitchOnly, m::chat_emotes_from_twitch),
    (ddi_chat::EmotesFrom::TwitchAndOthers, m::chat_emotes_from_others),
];

/// The chat layer's opacities offered, percent.
const CHAT_OPACITIES: [u8; 9] = [20, 30, 40, 50, 60, 70, 80, 90, 100];

const TOUCH_STYLES: [Labeled<crate::touch_controls::Style>; 3] = [
    (crate::touch_controls::Style::Buttons, m::touch_controls_buttons),
    (crate::touch_controls::Style::Pad, m::touch_controls_pad),
    (crate::touch_controls::Style::Columns, m::touch_controls_columns),
];
const TOUCH_HANDS: [Labeled<crate::touch_controls::Hand>; 2] = [
    (crate::touch_controls::Hand::Right, m::touch_hand_right),
    (crate::touch_controls::Hand::Left, m::touch_hand_left),
];
const TOUCH_SIZES: [Labeled<crate::touch_controls::Size>; 3] = [
    (crate::touch_controls::Size::Smaller, m::touch_size_smaller),
    (crate::touch_controls::Size::Standard, m::touch_size_standard),
    (crate::touch_controls::Size::Larger, m::touch_size_larger),
];
const OPPONENT_FIELDS: [Labeled<OpponentFields>; 2] = [
    (OpponentFields::AsManyAsFit, m::opponent_fields_all),
    (OpponentFields::UpToEight, m::opponent_fields_eight),
];
const STAGE_RESULTS: [Labeled<StageResults>; 2] = [
    (StageResults::Split, m::stage_results_split),
    (StageResults::Combined, m::stage_results_combined),
];
const ROOM_AHEAD: [Labeled<RoomAhead>; 3] = [
    (RoomAhead::Everything, m::room_ahead_everything),
    (RoomAhead::LikelyNext, m::room_ahead_likely),
    (RoomAhead::Off, m::room_ahead_off),
];
const GRAPHICS: [Labeled<Graphics>; 2] = [
    (Graphics::Auto, m::graphics_auto),
    (Graphics::WebGl2, m::graphics_webgl2),
];
const SONG_ENDINGS: [Labeled<SongEnding>; 2] = [
    (SongEnding::AfterLastNote, m::song_ending_after_last_note),
    (SongEnding::MusicEnds, m::song_ending_music_ends),
];
const FAIL_TYPES: [Labeled<FailType>; 4] = [
    (FailType::Immediate, m::fail_immediate),
    (FailType::ImmediateContinue, m::fail_delayed),
    (FailType::EndOfSong, m::fail_at_end),
    (FailType::Off, common::off),
];
const LIFE_TYPES: [Labeled<LifeType>; 2] = [
    (LifeType::Bar, m::life_type_bar),
    (LifeType::Battery, m::life_type_battery),
];
const HAND_LAYOUTS: [Labeled<HandLayout>; 7] = [
    (HandLayout::FollowField, m::hand_layout_follow),
    (HandLayout::FieldRight, m::hand_layout_right_left),
    (HandLayout::FieldLeft, m::hand_layout_left_right),
    (HandLayout::CenterHandRight, m::hand_layout_center_right),
    (HandLayout::CenterHandLeft, m::hand_layout_center_left),
    (HandLayout::NearRight, m::hand_layout_near_right_left),
    (HandLayout::NearLeft, m::hand_layout_near_left_right),
];
const PALETTES: [Labeled<Palette>; 5] = [
    (Palette::Ink, m::generated_palette_ink),
    (Palette::Dusk, m::generated_palette_dusk),
    (Palette::Moss, m::generated_palette_moss),
    (Palette::Ember, m::generated_palette_ember),
    (Palette::Mono, m::generated_palette_mono),
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    use ddi_platform::storage::{self, Area, MemoryStore};

    /// A long list is formatted once per language and level: a message
    /// given an `.advanced` wording later shows each level its own, never
    /// the one that formatted first (review 2).
    #[test]
    fn a_formatted_list_is_kept_per_level() {
        let make = || -> Rc<[String]> {
            vec![if ddi_l10n::advanced() { "advanced" } else { "plain" }.to_string()].into()
        };
        let plain = ddi_l10n::at_level(false, || formatted("level-test", make));
        let advanced = ddi_l10n::at_level(true, || formatted("level-test", make));
        assert_eq!(&*plain, ["plain".to_string()]);
        assert_eq!(&*advanced, ["advanced".to_string()]);
    }

    #[test]
    fn devices_are_named_from_their_facts_their_ids_or_as_kept() {
        use crate::state::settings::OffsetProfile;
        use ddi_platform::{AudioLink, DeviceFacts, DeviceFingerprint};
        let kept = |fp: DeviceFingerprint| {
            let mut list = Vec::new();
            Settings::touch_profile(&mut list, &fp, 0.0);
            list.remove(0)
        };
        let audio = |name: Option<&str>, link| DeviceFacts::Audio {
            name: name.map(str::to_string),
            rate: 44100,
            latency_ms: 20,
            link,
        };
        let web = kept(DeviceFingerprint::new(
            "audio:44100:5:15",
            audio(None, Some(AudioLink::Wired)),
        ));
        // The English kept for older builds and the history says the same.
        assert_eq!(
            web.label,
            "44.1 kHz · ~20 ms output latency (wired/built-in?)"
        );
        let names = |tag: &str, profiles: &[OffsetProfile]| {
            ddi_l10n::set_language(tag);
            let names: Vec<String> = profiles.iter().map(|p| device_name(p).into()).collect();
            ddi_l10n::set_language("en");
            names
        };
        let desktop = kept(DeviceFingerprint::new(
            "audio:CoreAudio:Speakers:44100:20",
            audio(Some("Speakers"), None),
        ));
        let unknown = kept(DeviceFingerprint::new(
            "audio:44100:0:0",
            audio(None, Some(AudioLink::Unknown)),
        ));
        let screen = kept(DeviceFingerprint::new(
            "display:1512x982@2",
            DeviceFacts::Display {
                name: None,
                width: 1512,
                height: 982,
                scale_percent: 200,
                refresh_hz: Some(120),
            },
        ));
        // Kept before the facts were: worded from the id where it says,
        // else as described.
        let old = |id: &str, label: &str| OffsetProfile {
            id: id.into(),
            label: label.into(),
            facts: None,
            offset: 0.0,
            calibrated: false,
            asked: None,
            last_seen: 0.0,
        };
        let profiles = [
            web,
            desktop,
            unknown,
            screen,
            old(
                "audio:48000:5:170",
                "48 kHz · ~175 ms output latency (wireless?)",
            ),
            old(
                "display:DELL U2720Q:3840x2160@1.5",
                "DELL U2720Q · 3840×2160 · ×1.5",
            ),
            old("display:9", "Headphones"),
            kept(DeviceFingerprint::new("audio:1", "Described")),
        ];
        assert_eq!(
            names("en", &profiles),
            [
                "44.1 kHz · ~20 ms output latency (wired/built-in?)",
                "Speakers · 44.1 kHz · ~20 ms output latency",
                "44.1 kHz · output latency unknown",
                "1512×982 (2×), ~120 Hz",
                "48 kHz · ~175 ms output latency (wireless?)",
                "DELL U2720Q · 3840×2160 · ×1.5",
                "Headphones",
                "Described",
            ]
        );
        assert_eq!(
            names("ja", &profiles)[..4],
            [
                "44.1 kHz · 出力遅延 約20 ms（有線・内蔵？）",
                "Speakers · 44.1 kHz · 出力遅延 約20 ms",
                "44.1 kHz · 出力遅延 不明",
                "1512×982（2×）、約120 Hz",
            ]
        );
        // Sizes are never grouped as counts are.
        let wide = kept(DeviceFingerprint::new(
            "display:x",
            DeviceFacts::Display {
                name: None,
                width: 5120,
                height: 2880,
                scale_percent: 125,
                refresh_hz: None,
            },
        ));
        assert_eq!(names("en", &[wide]), ["5120×2880 (1.25×)"]);
        // The rows say the device so.
        let mut m = model();
        m.settings.display_profiles = vec![profiles[3].clone()];
        assert_eq!(
            find(&m.data(), "profile.display.0").label,
            "Display: 1512×982 (2×), ~120 Hz"
        );
    }

    /// "Twitch chat in rooms" shows to everyone (round TW7), Off by
    /// default with its rows hidden; turned on, its rows show under it
    /// and the choices are kept. Where the device's Twitch access lacks
    /// the chat's scope, turning it on asks for the trip through Twitch
    /// and changes nothing yet (round TW3).
    #[test]
    fn the_chat_rows_show_under_twitch_chat_while_it_is_on() {
        let ids = |m: &OptionsModel| -> Vec<String> {
            m.data()
                .sections
                .iter()
                .flat_map(|s| s.options.iter().map(|o| o.id.clone()))
                .collect()
        };
        crate::state::twitch::set_scripted_ceiling(None);
        crate::state::twitch::set_dev_live(None);
        let mut m = model();
        assert_eq!(find(&m.data(), "twitch_chat").value(), "Off");
        assert!(!ids(&m).iter().any(|i| i == "chat_style"));
        // Not signed in on this device (singleplayer): the setting alone,
        // nothing asked of anyone (round TW7).
        let _ = crate::state::twitch::take_chat_trip();
        m.change("twitch_chat", 1);
        assert_eq!(m.settings.twitch_chat, ddi_chat::Level::Emotes);
        assert_eq!(crate::state::twitch::take_chat_trip(), None);
        m.change("twitch_chat", 0);
        // Signed in without the chat's scope: the trip asked for, nothing
        // changed.
        m.world.twitch = TwitchRow {
            signed_in: true,
            features: vec!["bans".into()],
            login: "me".into(),
            ..Default::default()
        };
        assert_eq!(m.change("twitch_chat", 2), None);
        assert_eq!(m.settings.twitch_chat, ddi_chat::Level::Off);
        assert_eq!(
            crate::state::twitch::take_chat_trip(),
            Some(ddi_chat::Level::Messages)
        );
        // On without the access (it ended since): the row says what to
        // do (round TW7).
        m.settings.twitch_chat = ddi_chat::Level::Emotes;
        assert!(
            find(&m.data(), "twitch_chat").description.starts_with("Your Twitch access does not allow"),
            "{}",
            find(&m.data(), "twitch_chat").description
        );
        m.settings.twitch_chat = ddi_chat::Level::Off;
        // With it: made at once, no trip.
        m.world.twitch = TwitchRow {
            signed_in: true,
            features: vec!["chat".into()],
            login: "me".into(),
            ..Default::default()
        };
        m.change("twitch_chat", 2);
        assert_eq!(m.settings.twitch_chat, ddi_chat::Level::Messages);
        assert_eq!(crate::state::twitch::take_chat_trip(), None);
        let shown = ids(&m);
        let at = shown.iter().position(|i| i == "twitch_chat").unwrap();
        assert_eq!(
            shown[at + 1..at + 5],
            ["chat_style", "chat_names", "chat_emotes_from", "chat_opacity"]
        );
        assert_eq!(find(&m.data(), "chat_opacity").value(), "60%");
        m.change("chat_style", 2);
        m.change("chat_names", 1);
        m.change("chat_opacity", 2);
        let stored = Settings::load();
        assert_eq!(stored.chat_style, ddi_chat::Style::Falling);
        assert!(stored.chat_names);
        assert_eq!(stored.chat_opacity, 40);
        m.change("twitch_chat", 0);
        assert!(!ids(&m).iter().any(|i| i == "chat_style"));
        assert!(ids(&m).iter().any(|i| i == "twitch_chat"));
    }

    /// The hand in multiplayer is a row of Multiplayer's (after the
    /// opponents' fields), while the hand is on.
    #[test]
    fn the_hand_in_multiplayer_shows_under_the_hand_while_it_is_on() {
        let mut m = model();
        let ids = |m: &OptionsModel| -> Vec<String> {
            m.data()
                .sections
                .iter()
                .flat_map(|s| s.options.iter().map(|o| o.id.clone()))
                .collect()
        };
        let shown = ids(&m);
        let at = shown.iter().position(|i| i == "opponent_fields").unwrap();
        assert_eq!(shown[at + 1], "dancing_hand_multiplayer");
        assert_eq!(find(&m.data(), "dancing_hand_multiplayer").value(), "Off");
        m.change("dancing_hand_multiplayer", 1);
        assert!(m.settings.dancing_hand_multiplayer);
        assert!(Settings::load().dancing_hand_multiplayer);
        m.change("dancing_hand", 0);
        assert!(!ids(&m).iter().any(|i| i == "dancing_hand_multiplayer"));
        // Kept for when the hand is on again.
        assert!(m.settings.dancing_hand_multiplayer);
        m.change("dancing_hand", 1);
        assert_eq!(find(&m.data(), "dancing_hand_multiplayer").value(), "On");
    }

    #[test]
    fn dancing_hand_option_defaults_on_and_saved_off_persists() {
        let mut m = model();
        assert_eq!(find(&m.data(), "dancing_hand").value(), "On");
        m.change("dancing_hand", 0);
        assert!(!m.settings.dancing_hand);
        assert_eq!(find(&m.data(), "dancing_hand").value(), "Off");
        assert!(!Settings::load().dancing_hand);
    }

    #[test]

    fn hand_layout_presets_change_both_views_and_manual_field_resets_recipe() {
        let mut m = model();
        m.change("hand_layout", 5);
        assert_eq!(m.settings.field_place, FieldPlace::NearRight);
        assert_eq!(m.settings.hand_frame().center, 0.375);
        assert!(m.data().preview_whole_play);
        m.change("hand_frame_width", 4);
        m.change("hand_frame_height", 1);
        let saved = Settings::load();
        assert_eq!((saved.hand_frame_width, saved.hand_frame_height), (70, 60));
        m.change("field_place", 1);
        assert_eq!(m.settings.hand_layout, HandLayout::FollowField);
        assert_eq!(m.settings.hand_frame().center, 0.75);
        m.change("dancing_hand", 0);
        assert!(!m.data().preview_whole_play);
    }

    /// A model at Advanced: every row, as these tests read them (Basic's
    /// have tests of their own, `options_levels`'s).
    fn model() -> OptionsModel {
        storage::install(Rc::new(MemoryStore::default()));
        let mut m = OptionsModel::new(
            Settings {
                level: Level::Advanced,
                ..Settings::default()
            },
            World {
                noteskins: vec![
                    ("bundled:dance/delta".into(), "Delta (with the game)".into()),
                    ("dance/mine".into(), "Mine".into()),
                ],
                pads_supported: true,
                sample: Sample::Ready,
                connected: vec![ConnectedPad {
                    vendor_product: None,
                    id: "Pad".into(),
                    index: 0,
                    standard: true,
                }],
                ..Default::default()
            },
        );
        m.set_announcers_kept(&[built_in()], false);
        m
    }

    /// A lane's binding card (round PX-E): every row binding one lane, the
    /// keyboard's and a controller's, names its lane on Bindings for's
    /// layout and what plays it, as the rows list them; nothing else does.
    #[test]
    fn a_lanes_card_has_its_lane_and_what_plays_it() {
        use crate::keycaps::Keycap;
        let m = model();
        let data = m.data();
        let lanes: Vec<&str> = data
            .sections
            .iter()
            .flat_map(|s| &s.options)
            .map(|o| o.id.as_str())
            .filter(|id| m.lane_binding(id).is_some())
            .collect();
        assert_eq!(
            lanes,
            [
                "keys.lane.0", "keys.lane.1", "keys.lane.2", "keys.lane.3",
                "pad.0.lane.0", "pad.0.lane.1", "pad.0.lane.2", "pad.0.lane.3"
            ]
        );
        let (layout, lane, caps) = m.lane_binding("keys.lane.0").unwrap();
        assert_eq!((layout.id.as_str(), lane), ("dance-single", 0));
        let keys = m.settings.controls.keyboard(&layout);
        assert_eq!(caps.len(), keys[0].len());
        assert!(caps.iter().all(|c| !matches!(c, Keycap::Controller(_))));
        let (_, lane, caps) = m.lane_binding("pad.0.lane.3").unwrap();
        assert_eq!(lane, 3);
        assert!(!caps.is_empty() && caps.iter().all(|c| matches!(c, Keycap::Controller(_))));
        // Its card: the layout's receptors cut to the lane.
        let Some(super::super::options::CardPicture::Lane { source, crop, natural, .. }) =
            super::super::options_choosers::card(&m, "keys.lane.2", &data.sections)
        else {
            panic!("a lane's card");
        };
        assert_eq!(source, "lanes.dance-single");
        assert_eq!(crop, [0.5, 0.0, 0.75, 1.0]);
        assert_eq!(natural, [256.0, 64.0]);
        assert!(m.lane_binding("keys.lane.4").is_none() && m.lane_binding("pad.9.lane.0").is_none());
    }

    /// The built-in announcer as the shells keep it: its two voices, its
    /// declaration the game's own.
    fn built_in() -> ddi_library::announcer::Kept {
        let mut kept = ddi_library::announcer::Kept {
            name: "Clank".into(),
            bundled: true,
            ini: Some(include_str!("../../../../assets/announcers/Clank/announcer.ini").into()),
            ..Default::default()
        };
        for lang in ["en", "ja"] {
            kept.voices.entry(lang.into()).or_default().insert(
                "select music intro".into(),
                vec![format!("{lang}/select music intro/a.mp3").into()],
            );
        }
        kept
    }

    /// Round R5D: settings stored with a value for the built-in
    /// announcer's old Extra lines switch (round S6c) read as before and
    /// keep it (no migration); Settings shows no row for it, and the
    /// announcer's rows are those of settings without it.
    #[test]
    fn a_stored_value_of_the_old_extra_lines_switch_reads_and_shows_nothing() {
        use ddi_noteskin::params::Value;
        storage::install(Rc::new(MemoryStore::default()));
        let key = ddi_library::announcer::BUILT_IN;
        let json = format!(
            r#"{{"level":"Advanced","announcer":"{key}","announcer_params":{{"{key}":{{"ExtraLines":true}}}}}}"#
        );
        let stored: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(
            stored.announcer_params(key).get("ExtraLines"),
            Some(&Value::Bool(true))
        );
        let rows = |settings: Settings| {
            let mut m = OptionsModel::new(settings, World::default());
            m.set_announcers_kept(&[built_in()], false);
            let ids: Vec<String> = m
                .data()
                .sections
                .iter()
                .flat_map(|s| &s.options)
                .map(|o| o.id.clone())
                .filter(|id| id.starts_with("announcer"))
                .collect();
            (ids, m.settings.announcer_params(key))
        };
        let (with, kept) = rows(stored.clone());
        assert!(
            !with.iter().any(|id| id.starts_with(ANNOUNCER_PARAM)),
            "{with:?}"
        );
        assert_eq!(kept, stored.announcer_params(key));
        let without = Settings {
            announcer_params: Default::default(),
            ..stored
        };
        assert_eq!(rows(without).0, with);
    }

    /// The judgment words' row: English (the default), each other
    /// language named in itself, then the menus' language; a choice is
    /// shown so at once.
    #[test]
    fn the_judgment_words_row_offers_english_each_language_and_the_menus() {
        use ddi_l10n::judgments::{Words, words};
        let mut m = model();
        m.settings.ruleset = "ddi".into();
        let data = m.data();
        let row = find(&data, "ddi.words");
        assert_eq!(row.value(), "English");
        assert_eq!(row.values(), ["English", "日本語", "Same as game language"]);
        m.change("ddi.words", 1);
        assert_eq!(m.settings.judgment_words, JudgmentWords::Language("ja"));
        assert_eq!(words(), Words::In(ddi_l10n::find("ja").unwrap()));
        m.change("ddi.words", 2);
        assert_eq!(m.settings.judgment_words, JudgmentWords::Game);
        assert_eq!(words(), Words::Game);
        m.change("ddi.words", 0);
        assert_eq!(m.settings.judgment_words, JudgmentWords::English);
        assert_eq!(words(), Words::English);
        ddi_l10n::judgments::set_words(Words::Game);
    }

    #[test]
    fn cursor_choices_and_size_round_trip_and_new_settings_get_the_cursor() {
        let mut m = model();
        assert_eq!(find(&m.data(), "cursor_style").value(), "Infinito cursor");
        assert_eq!(
            find(&m.data(), "cursor_style").values(),
            ["Infinito cursor", "Infinito arrow", "System"]
        );
        for (i, (style, _)) in CURSORS.into_iter().enumerate() {
            m.change("cursor_style", i);
            assert_eq!(m.settings.cursor_style, style);
            let text = serde_json::to_string(&m.settings).unwrap();
            assert_eq!(
                serde_json::from_str::<Settings>(&text)
                    .unwrap()
                    .cursor_style,
                style
            );
        }
        m.change("cursor_size", 20);
        assert_eq!(m.settings.cursor_size, 36.0);
        let mut s: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(s.cursor_style, CursorStyle::PointerTip);
        assert_eq!(s.cursor_size, 28.0);
        s.cursor_size = f32::NAN;
        s.sanitize();
        assert_eq!(s.cursor_size, 28.0);
        s.cursor_size = 1000.0;
        s.sanitize();
        assert_eq!(s.cursor_size, 64.0);
        let s: Settings = serde_json::from_str(r#"{"cursor_style":"unknown"}"#).unwrap();
        assert_eq!(s.cursor_style, CursorStyle::PointerTip);
        // The stored names are as they were.
        let s: Settings = serde_json::from_str(r#"{"cursor_style":"InfinitoArrow"}"#).unwrap();
        assert_eq!(s.cursor_style, CursorStyle::InfinitoArrow);
    }

    /// Pump skins get a row of their own, which draws the pump layouts
    /// only; dance's row never lists them.
    #[test]
    fn the_start_countdown_defaults_to_three_seconds_and_takes_the_offered_ones() {
        let mut m = model();
        assert_eq!(find(&m.data(), "start_countdown").value(), "3 s");
        m.change("start_countdown", 0);
        assert_eq!(m.settings.start_countdown, 0.0);
        assert_eq!(find(&m.data(), "start_countdown").value(), "Off");
        // Stored before it: on, at 3 s; a hand edit: the nearest offered.
        let s: Settings = serde_json::from_str(r#"{"speed": 2.0}"#).unwrap();
        assert_eq!(s.start_countdown, 3.0);
        let mut s: Settings = serde_json::from_str(r#"{"start_countdown": 4.2}"#).unwrap();
        s.sanitize();
        assert_eq!(s.start_countdown, 5.0);
    }

    #[test]
    fn pump_skins_are_chosen_for_the_pump_layouts() {
        let mut m = model();
        assert!(
            !m.data()
                .sections
                .iter()
                .any(|s| s.options.iter().any(|o| o.id == "pump_noteskin"))
        );
        let mut skins = m.world.noteskins.clone();
        skins.push(("pump/cmd".into(), "cmd".into()));
        m.set_noteskins(skins.clone(), false, true);
        let d = m.data();
        let dance = find(&d, "noteskin");
        let OptionKind::Choices(names) = &dance.kind else {
            panic!("{dance:?}")
        };
        assert!(!names.iter().any(|n| n == "cmd"), "{names:?}");
        let pump = find(&d, "pump_noteskin");
        let OptionKind::Choices(names) = &pump.kind else {
            panic!("{pump:?}")
        };
        assert_eq!(names, &["As above", "cmd"]);
        m.change("pump_noteskin", 1);
        assert_eq!(m.settings.pump_noteskin.as_deref(), Some("pump/cmd"));
        m.change("noteskin", 1);
        assert_eq!(m.settings.noteskin_for("pump-single"), Some("pump/cmd"));
        assert_eq!(
            m.settings.noteskin_for("dance-single"),
            Some("bundled:dance/delta")
        );
        // An imported pump skin can be removed from its row.
        let _ = find(&m.data(), "pump_noteskin.remove");
        let remove = m.action("pump_noteskin.remove", 0);
        assert_eq!(remove, Act::Confirm(Reset::Noteskin("pump/cmd".into())));
        // A dance skin's key there is never used for the pump layouts.
        m.settings.pump_noteskin = Some("dance/mine".into());
        assert_eq!(
            m.settings.noteskin_for("pump-single"),
            Some("bundled:dance/delta")
        );
        m.settings.pump_noteskin = Some("pump/cmd".into());
        // Gone from the library: let go.
        skins.pop();
        m.set_noteskins(skins, false, true);
        assert_eq!(m.settings.pump_noteskin, None);
    }

    /// A chosen skin not among those listed (desktop's, chosen on another
    /// machine, stays chosen) is previewed as the Arrows row shows it.
    #[test]
    fn a_skin_not_listed_previews_as_not_chosen() {
        let mut m = model();
        m.settings.noteskin = Some("dance/elsewhere".into());
        // Not listed yet: as chosen.
        m.world.noteskins_listed = false;
        assert_eq!(
            m.preview_settings().noteskin.as_deref(),
            Some("dance/elsewhere")
        );
        let skins = m.world.noteskins.clone();
        m.set_noteskins(skins, false, false);
        assert_eq!(m.settings.noteskin.as_deref(), Some("dance/elsewhere"));
        assert_eq!(m.preview_settings().noteskin, None);
        assert_eq!(find(&m.data(), "noteskin").index, 0);
    }

    /// "Announcer lines" (plan `announcer-revamp`, section 2.24, round
    /// S10): a row beside the voice, None, Sparse, Normal and Noisy, at
    /// Basic and Advanced alike; the voice picker lists voices alone. A
    /// stored Off reads None, its picker on the built-in voice; choosing a
    /// voice there keeps None; raising the lines from None with no voice
    /// chooses the built-in one; None keeps the voice, its rows hidden as
    /// Off's were, the picker still there saying it is silent.
    #[test]
    fn announcer_lines_are_a_row_beside_the_voice_none_the_only_off() {
        let ids = |m: &OptionsModel| -> Vec<String> {
            m.data()
                .sections
                .iter()
                .flat_map(|s| &s.options)
                .map(|o| o.id.clone())
                .filter(|id| id.starts_with("announcer"))
                .collect()
        };
        let mut m = model();
        m.set_announcers(
            vec![
                (BUILT_IN_ANNOUNCER.into(), "Mr. Clank".into()),
                ("techno".into(), "Techno".into()),
            ],
            true,
        );
        let lines = find(&m.data(), "announcer_lines").clone();
        assert_eq!(lines.values(), ["None", "Sparse", "Normal", "Noisy"]);
        assert_eq!((lines.index, lines.default), (2, Some(2)));
        assert_eq!(lines.label, "Announcer lines");
        assert!(
            lines
                .description
                .starts_with("How much the announcer says while you play")
        );
        assert_eq!(
            find(&m.data(), "announcer").values(),
            ["Mr. Clank", "Techno"]
        );
        assert_eq!(
            ids(&m)[..3],
            ["announcer", "announcer_lines", "announcer.language"]
        );
        for level in [Level::Basic, Level::Advanced] {
            m.settings.level = level;
            assert!(
                ids(&m).contains(&"announcer_lines".to_string()),
                "{level:?}"
            );
        }
        // Sparse, then Noisy: stored; a sample said as the voice's rows do.
        assert_eq!(m.change("announcer_lines", 1), Some(Effect::Announce));
        assert_eq!(m.settings.announcer_lines, AnnouncerLines::Sparse);
        m.change("announcer_lines", 3);
        assert_eq!(m.settings.announcer_lines, AnnouncerLines::Noisy);
        // None: the voice kept, its rows gone as Off's were, the picker
        // still there and changing it, silent.
        m.change("announcer", 1);
        m.change("announcer_lines", 0);
        assert_eq!(
            (m.settings.announcer.as_deref(), m.settings.lines()),
            (Some("techno"), AnnouncerLines::None)
        );
        assert_eq!(
            ids(&m),
            ["announcer", "announcer_lines", "announcer.studio"]
        );
        let picker = find(&m.data(), "announcer").clone();
        assert_eq!(picker.index, 1);
        assert!(
            picker.description.contains("silent"),
            "{}",
            picker.description
        );
        m.change("announcer", 0);
        assert_eq!(
            (m.settings.announcer.as_deref(), m.settings.lines()),
            (Some(BUILT_IN_ANNOUNCER), AnnouncerLines::None)
        );
        // Normal again: the same voice speaks, its rows back.
        m.change("announcer_lines", 2);
        assert_eq!(m.settings.voice(), Some(BUILT_IN_ANNOUNCER));
        assert!(ids(&m).contains(&"announcer_volume".to_string()));
        // A stored Off: None on the row, the built-in voice in the picker.
        m.settings.announcer = None;
        m.settings.announcer_lines = AnnouncerLines::Normal;
        assert_eq!(find(&m.data(), "announcer_lines").index, 0);
        assert_eq!(find(&m.data(), "announcer").index, 0);
        // A voice chosen there: still None, nothing said.
        m.change("announcer", 1);
        assert_eq!(
            (m.settings.announcer.as_deref(), m.settings.lines()),
            (Some("techno"), AnnouncerLines::None)
        );
        // From a stored Off, raised: the built-in voice.
        m.settings.announcer = None;
        m.settings.announcer_lines = AnnouncerLines::Normal;
        m.change("announcer_lines", 1);
        assert_eq!(
            (m.settings.announcer.as_deref(), m.settings.lines()),
            (Some(BUILT_IN_ANNOUNCER), AnnouncerLines::Sparse)
        );
    }

    #[test]
    fn an_announcer_is_chosen_its_volume_set_and_removed() {
        let has = |m: &OptionsModel, id: &str| {
            m.data()
                .sections
                .iter()
                .flat_map(|s| &s.options)
                .any(|o| o.id == id)
        };
        let mut m = model();
        m.settings.announcer = None;
        // Off (Announcer lines' None since round S10): the voice and the
        // lines alone.
        assert_eq!(find(&m.data(), "announcer").values(), ["Mr. Clank"]);
        assert!(!has(&m, "announcer_volume"));
        m.set_announcers(
            vec![
                (BUILT_IN_ANNOUNCER.into(), "Mr. Clank".into()),
                ("ddr 1st mix".into(), "DDR 1st Mix".into()),
                ("techno".into(), "Techno".into()),
            ],
            true,
        );
        m.change("announcer_lines", 2);
        assert_eq!(m.change("announcer", 2), Some(Effect::Announce));
        assert_eq!(m.settings.announcer.as_deref(), Some("techno"));
        assert_eq!(find(&m.data(), "announcer").index, 2);
        // One language: no Language row.
        assert!(!has(&m, ANNOUNCER_LANGUAGE));
        // Its volume, a share of the music's, on the music's scale.
        assert_eq!(find(&m.data(), "announcer_volume").value(), "100%");
        m.change("announcer_volume", 50);
        assert!((m.settings.announcer_volume - 0.125).abs() < 1e-6);
        assert_eq!(find(&m.data(), "announcer_volume").note, "-18 dB");
        // Removed from its row on the web; desktop reads them in place.
        assert_eq!(
            m.action("announcer.remove", 0),
            Act::Confirm(Reset::Announcer("techno".into()))
        );
        m.world.platform = super::super::data::Platform::Desktop;
        assert!(!has(&m, "announcer.remove"));
        m.world.platform = super::super::data::Platform::Web;
        let (_, body, _) = Reset::Announcer("techno".into()).texts(&m);
        assert!(body.starts_with("Techno is removed"), "{body}");
        // Removed: the built-in speaks for it.
        m.reset(&Reset::Announcer("techno".into()));
        assert_eq!(m.settings.announcer.as_deref(), Some(BUILT_IN_ANNOUNCER));
        // One chosen and not listed yet shows by its key; gone once all
        // are listed, for the built-in.
        m.settings.announcer = Some("elsewhere".into());
        let row = find(&m.data(), "announcer").clone();
        assert_eq!(row.values()[row.index], "elsewhere");
        let listed = m.world.announcers.clone();
        m.set_announcers(listed.clone(), false);
        assert_eq!(m.settings.announcer.as_deref(), Some("elsewhere"));
        m.set_announcers(listed, true);
        assert_eq!(m.settings.announcer.as_deref(), Some(BUILT_IN_ANNOUNCER));
        // Removing the imported songs lets it go too, for the built-in.
        m.change("announcer", 1);
        assert_eq!(m.settings.announcer.as_deref(), Some("ddr 1st mix"));
        m.reset(&Reset::Songs);
        assert_eq!(m.settings.announcer.as_deref(), Some(BUILT_IN_ANNOUNCER));
    }

    /// The outputs listed in `m`'s world, to change.
    fn listed(m: &mut OptionsModel) -> &mut Vec<SoundOutput> {
        &mut m.world.outputs.as_mut().expect("listed").list
    }

    /// Desktop's sound output row: the system's default (with the name of
    /// the one it is), each output listed, the one chosen kept by its id
    /// and said to be missing where it is.
    #[test]
    fn the_sound_output_is_chosen_from_those_listed() {
        let row = |m: &OptionsModel| {
            let rows = m.data_at(Level::Advanced);
            let row = rows.sections.iter().flat_map(|s| &s.options).find(|o| o.id == SOUND_OUTPUT);
            row.cloned()
        };
        let mut m = model();
        m.world.outputs = Some(super::super::options_levels::tests::outputs());
        // The web keeps the value and shows no row.
        assert_eq!(row(&m), None);
        m.world.platform = Platform::Desktop;
        let first = row(&m).unwrap();
        assert_eq!(first.level, Level::Advanced);
        // Two of one name told apart, in their ids' order.
        assert_eq!(first.values(), ["System default", "Speakers", "USB Audio (2)", "USB Audio"]);
        assert_eq!((first.index, first.note.as_str(), first.changed()), (0, "Speakers", false));
        // Never at Basic.
        let basic = m.data_at(Level::Basic);
        assert!(!basic.sections.iter().flat_map(|s| &s.options).any(|o| o.id == SOUND_OUTPUT));

        assert_eq!(m.change(SOUND_OUTPUT, 3), Some(Effect::Plain));
        let chosen = SoundOutput {
            id: "test:usb-a".into(),
            name: "USB Audio".into(),
        };
        assert_eq!(m.settings.sound_output.as_ref(), Some(&chosen));
        assert_eq!(Settings::load().sound_output.as_ref(), Some(&chosen));
        let at = row(&m).unwrap();
        assert_eq!((at.index, at.note.as_str(), at.changed()), (3, "", true));
        // Listed in another order: the same one, by the same names.
        listed(&mut m).reverse();
        let at = row(&m).unwrap();
        assert_eq!(at.values(), ["System default", "USB Audio", "USB Audio (2)", "Speakers"]);
        assert_eq!(at.index, 1);
        // Gone: kept, last, and said to be missing; its twin is not taken
        // for it.
        listed(&mut m).retain(|o| o.id != chosen.id);
        let gone = row(&m).unwrap();
        assert_eq!(gone.values(), ["System default", "USB Audio (2)", "Speakers", "USB Audio"]);
        assert_eq!((gone.index, gone.note.as_str()), (3, "Not connected"));
        assert_eq!(m.change(SOUND_OUTPUT, 3), None);
        assert_eq!(m.change(SOUND_OUTPUT, 9), None);
        assert_eq!(m.settings.sound_output.as_ref(), Some(&chosen));
        // Not listed yet (or listing fails): not said to be missing.
        m.world.outputs = None;
        let before = row(&m).unwrap();
        assert_eq!(before.values(), ["System default", "USB Audio"]);
        assert_eq!((before.index, before.note.as_str()), (1, ""));

        assert_eq!(m.change(SOUND_OUTPUT, 0), Some(Effect::Plain));
        assert_eq!(m.settings.sound_output, None);
        assert_eq!(row(&m).unwrap().note, "");
        // The section's Reset, the settings' reset.
        m.world.outputs = Some(super::super::options_levels::tests::outputs());
        for reset in [Reset::Advanced("Sound".into()), Reset::Settings] {
            m.settings.level = Level::Advanced;
            m.change(SOUND_OUTPUT, 1);
            assert!(m.settings.sound_output.is_some());
            m.reset(&reset);
            assert_eq!(m.settings.sound_output, None, "{reset:?}");
        }
    }

    /// Linux's ALSA lists one card once for each way of opening it: each
    /// by the card's name, ALSA's own name for it under it, on the row and
    /// on its tile; "Not connected" there instead while it is missing.
    #[test]
    fn alsa_s_ways_of_opening_a_card_are_told_apart_under_its_name() {
        use super::super::options_choosers::words;
        const CARD: &str = "HDA Intel PCH, ALC1220 Analog";
        let alsa = |id: &str| SoundOutput {
            id: format!("alsa:{id}"),
            name: CARD.into(),
        };
        let mut m = model();
        m.settings.level = Level::Advanced;
        m.world.platform = Platform::Desktop;
        m.world.outputs = Some(SoundOutputs {
            default: Some("Default Audio Device".into()),
            list: vec![
                alsa("sysdefault:CARD=PCH"),
                alsa("dmix:CARD=PCH,DEV=0"),
                alsa("usbstream:CARD=PCH"),
            ],
        });
        let tiles = |m: &OptionsModel| -> Vec<(String, String)> {
            let spec = words(m, SOUND_OUTPUT).unwrap();
            spec.tiles
                .iter()
                .map(|t| (t.label.clone(), t.note.clone()))
                .collect()
        };
        let said = |label: &str, note: &str| (label.to_string(), note.to_string());
        let second = format!("{CARD} (2)");
        let third = format!("{CARD} (3)");
        let mut all = vec![
            said("System default", "Default Audio Device"),
            said(&second, "sysdefault:CARD=PCH"),
            said(CARD, "dmix:CARD=PCH,DEV=0"),
            said(&third, "usbstream:CARD=PCH"),
        ];
        assert_eq!(tiles(&m), all);
        assert_eq!(m.change(SOUND_OUTPUT, 3), Some(Effect::Plain));
        let note = |m: &OptionsModel| find(&m.data(), SOUND_OUTPUT).note.clone();
        assert_eq!(note(&m), "usbstream:CARD=PCH");
        // Stored as ever: its id and its name.
        let stored = serde_json::to_value(&m.settings).unwrap()["sound_output"].clone();
        assert_eq!(
            stored,
            serde_json::json!({ "id": "alsa:usbstream:CARD=PCH", "name": CARD })
        );
        listed(&mut m).pop();
        all[3].1 = "Not connected".into();
        assert_eq!(tiles(&m), all);
        assert_eq!(note(&m), "Not connected");
    }

    /// Its choices open as tiles, every one however many, with what each
    /// says under its name.
    #[test]
    fn every_sound_output_has_a_tile() {
        use super::super::options_choosers::{WORDS_MOST, words};
        let mut m = model();
        m.world.platform = Platform::Desktop;
        let output = |i: usize| SoundOutput {
            id: format!("test:{i}"),
            name: format!("Output {i}"),
        };
        m.world.outputs = Some(SoundOutputs {
            default: Some("Output 7".into()),
            list: (0..WORDS_MOST + 20).map(output).collect(),
        });
        m.settings.sound_output = Some(SoundOutput {
            id: "test:gone".into(),
            name: "Gone".into(),
        });
        let spec = words(&m, SOUND_OUTPUT).unwrap();
        assert_eq!(spec.tiles.len(), WORDS_MOST + 22);
        let said = |i: usize| (spec.tiles[i].label.as_str(), spec.tiles[i].note.as_str());
        assert_eq!(said(0), ("System default", "Output 7"));
        assert_eq!(said(1), ("Output 0", ""));
        assert_eq!(said(WORDS_MOST + 21), ("Gone", "Not connected"));
        assert_eq!(spec.groups[0].chosen, WORDS_MOST + 21);
    }

    #[test]
    fn our_announcer_comes_first_and_stays() {
        let has = |m: &OptionsModel, id: &str| {
            m.data()
                .sections
                .iter()
                .flat_map(|s| &s.options)
                .any(|o| o.id == id)
        };
        let mut m = model();
        // On by default: the built-in one.
        assert_eq!(m.settings.announcer.as_deref(), Some(BUILT_IN_ANNOUNCER));
        m.set_announcers(
            vec![
                ("techno".into(), "Techno".into()),
                (BUILT_IN_ANNOUNCER.into(), "Mr. Clank".into()),
                ("ddr".into(), "ddr".into()),
            ],
            true,
        );
        assert_eq!(
            find(&m.data(), "announcer").values(),
            ["Mr. Clank", "ddr", "Techno"]
        );
        assert_eq!(find(&m.data(), "announcer").index, 0);
        m.change("announcer", 2);
        assert_eq!(m.settings.announcer.as_deref(), Some("techno"));
        m.change("announcer", 0);
        assert_eq!(m.settings.announcer.as_deref(), Some(BUILT_IN_ANNOUNCER));
        // Never removed, nor let go with the imported songs.
        assert!(has(&m, "announcer_volume"));
        assert!(!has(&m, "announcer.remove"));
        m.reset(&Reset::Songs);
        assert_eq!(m.settings.announcer.as_deref(), Some(BUILT_IN_ANNOUNCER));
        // The studio opens from here, at None or not, on both shells.
        assert!(has(&m, "announcer.studio"));
        assert_eq!(m.action("announcer.studio", 0), Act::Studio);
        m.change("announcer_lines", 0);
        assert!(has(&m, "announcer.studio"));
        m.change("announcer_lines", 2);
        m.world.platform = super::super::data::Platform::Desktop;
        assert!(has(&m, "announcer.studio"));
        // Desktop removes only those made in the studio.
        m.world.announcers = vec![
            ("made".into(), "Made".into()),
            ("found".into(), "Found".into()),
        ];
        m.world.made_announcers = vec!["made".into()];
        m.settings.announcer = Some("found".into());
        assert!(!has(&m, "announcer.remove"));
        m.settings.announcer = Some("made".into());
        assert!(has(&m, "announcer.remove"));
    }

    /// A scripted pack's switchable tag and its parameter as rows under
    /// it, each kept per announcer; a script that stops is said beside it.
    #[test]
    fn an_announcer_s_tags_and_parameters_are_rows() {
        use ddi_library::announcer::{Kept, pool};
        let mut kept = Kept {
            name: "Mine".into(),
            ini: Some(
                "[Parameters]\nList=Mood\n[Parameter Mood]\nType=Choice\nLabel=Mood\nChoices=Normal,Calm\n"
                    .into(),
            ),
            script: Some(
                "local p = Announcer.pack() \
                 p:take('gameplay ready/a.ogg', { tags = { 'profanity' } }) \
                 p:tag('profanity', { label = 'Profanity', default = false }) return p"
                    .into(),
            ),
            ..Kept::default()
        };
        kept.lines
            .insert("gameplay ready".into(), vec!["gameplay ready/a.ogg".into()]);
        let mut m = model();
        m.set_announcers_kept(&[built_in(), kept.clone()], false);
        m.settings.announcer = Some("mine".into());
        let d = m.data();
        assert_eq!(find(&d, "announcer.tag.profanity").values(), ["Off", "On"]);
        assert_eq!(find(&d, "announcer.tag.profanity").index, 0);
        assert_eq!(find(&d, "announcer.tag.profanity").label, "Profanity");
        assert_eq!(find(&d, "announcer.param.Mood").values(), ["Normal", "Calm"]);
        assert_eq!(find(&d, "announcer").note, "");
        assert_eq!(m.change("announcer.tag.profanity", 1), Some(Effect::Announce));
        assert_eq!(
            m.settings.announcer_params("mine").get(&pool::tag_value_name("profanity")),
            Some(&ParamValue::Bool(true))
        );
        m.change("announcer.param.Mood", 1);
        assert_eq!(
            m.settings.announcer_params("mine").get("Mood"),
            Some(&ParamValue::Text("Calm".into()))
        );
        // Back to their defaults: nothing kept.
        m.change("announcer.tag.profanity", 0);
        m.change("announcer.param.Mood", 0);
        assert!(!m.settings.announcer_params.contains_key("mine"));
        // A script that stops: a word beside it, its folders speaking.
        kept.script = Some("while true do end".into());
        m.set_announcers_kept(&[built_in(), kept], false);
        assert_eq!(find(&m.data(), "announcer").note, "Its script stopped");
    }

    /// The built-in announcer's Language row: Same as game language,
    /// naming what it speaks for the UI's language, each language in
    /// itself, then Mixed; its name the UI language's; a choice kept per
    /// announcer and spoken at once.
    #[test]
    fn the_announcer_s_language_follows_the_game_unless_chosen() {
        use ddi_library::announcer::pool::{LANGUAGE, MIXED};
        let mut m = model();
        let row = find(&m.data(), ANNOUNCER_LANGUAGE).clone();
        assert_eq!(
            row.values(),
            ["Same as game language (English)", "English", "日本語", "Mixed"]
        );
        assert_eq!(row.index, 0);
        assert_eq!(find(&m.data(), "announcer").values(), ["Mr. Clank"]);
        assert_eq!(m.change(ANNOUNCER_LANGUAGE, 2), Some(Effect::Announce));
        assert_eq!(
            m.settings.announcer_params(BUILT_IN_ANNOUNCER).get(LANGUAGE),
            Some(&ParamValue::Text("ja".into()))
        );
        assert_eq!(find(&m.data(), ANNOUNCER_LANGUAGE).index, 2);
        assert_eq!(Settings::load().announcer_params, m.settings.announcer_params);
        m.change(ANNOUNCER_LANGUAGE, 3);
        assert_eq!(
            m.settings.announcer_params(BUILT_IN_ANNOUNCER).get(LANGUAGE),
            Some(&ParamValue::Text(MIXED.into()))
        );
        // Back to the default: nothing kept.
        m.change(ANNOUNCER_LANGUAGE, 0);
        assert!(m.settings.announcer_params.is_empty());
        // In Japanese: its Japanese name, and the game's language named.
        ddi_l10n::in_language(ddi_l10n::find("ja").unwrap(), || {
            assert_eq!(find(&m.data(), "announcer").values()[0], "ガキンさん");
            assert!(
                find(&m.data(), ANNOUNCER_LANGUAGE).values()[0].contains("日本語"),
                "{:?}",
                find(&m.data(), ANNOUNCER_LANGUAGE).values()
            );
        });
        // None of the lines: no Language row.
        m.change("announcer_lines", 0);
        assert!(
            !m.data()
                .sections
                .iter()
                .flat_map(|s| &s.options)
                .any(|o| o.id == ANNOUNCER_LANGUAGE)
        );
    }

    fn find<'a>(d: &'a OptionsData, id: &str) -> &'a OptionDef {
        d.sections
            .iter()
            .flat_map(|s| &s.options)
            .find(|o| o.is_home(id))
            .unwrap_or_else(|| panic!("no {id}"))
    }

    /// A bundled skin's rows speak the game's messages: in English at
    /// Advanced what its metrics say, at Basic the plain wording of a row
    /// shown there, in Japanese Japanese; the values stay the skin's ids.
    #[test]
    fn a_bundled_skin_s_rows_speak_the_game_s_messages() {
        let colors = ddi_noteskin::bundled::infinito_parameters()
            .get("Colors")
            .unwrap()
            .clone();
        let m = model();
        ddi_l10n::set_language("en");
        let advanced = m.data_at(Level::Advanced);
        let row = find(&advanced, "skin.Colors");
        assert_eq!(row.label, colors.label);
        assert_eq!(row.description, colors.description);
        assert_eq!(row.values(), ["Vivid", "Rainbow", "Flat"]);
        let basic = m.data_at(Level::Basic);
        let row = find(&basic, "skin.Colors");
        assert_eq!(row.label, colors.label);
        assert_ne!(row.description, colors.description);
        assert!(row.description.starts_with("Vivid: "), "{}", row.description);
        ddi_l10n::set_language("ja");
        let row = find(&m.data_at(Level::Basic), "skin.Colors").clone();
        assert_eq!(row.label, "ノーツの色");
        assert_eq!(row.values(), ["ビビッド", "レインボー", "フラット"]);
        assert_eq!(
            find(&m.data_at(Level::Advanced), "skin.Explosions").label,
            "爆発エフェクト"
        );
        ddi_l10n::set_language("en");
        let mut m = m;
        m.change("skin.Colors", 2);
        assert_eq!(
            m.settings.skin_params(INFINITO).get("Colors"),
            Some(&ParamValue::Text("Flat".into()))
        );
    }

    /// DDI, first in the list and the default, shows its own rows and
    /// none of StepMania's; another preset shows StepMania's and none of
    /// DDI's. The kept plays' row judges them again when there are any.
    #[test]
    fn ddi_shows_its_own_rows_and_hides_stepmanias() {
        use ddi_engine::rules::ddi::Difficulty;
        let has = |m: &OptionsModel, id: &str| {
            m.data()
                .sections
                .iter()
                .flat_map(|s| &s.options)
                .any(|o| o.id == id)
        };
        const DDI: [&str; 4] = ["ddi.difficulty", "ddi.boos", "ddi.practice", "ddi.score"];
        const STEPMANIA: [&str; 7] = [
            "holds",
            "fail",
            "life",
            "judge",
            "life_type",
            "lives",
            "ddr_gauge",
        ];
        let mut m = model();
        let d = m.data();
        assert_eq!(find(&d, "ruleset").index, 0);
        assert_eq!(find(&d, "ruleset").value(), "DDI");
        assert_eq!(find(&d, "ruleset").values()[1], "ITG (Simply Love)");
        for id in DDI {
            assert!(has(&m, id), "{id}");
        }
        for id in STEPMANIA {
            assert!(!has(&m, id), "{id}");
        }
        // The defaults: Normal, Boos off, Practice off, the score.
        assert_eq!(find(&d, "ddi.difficulty").value(), "Normal");
        assert_eq!(find(&d, "ddi.boos").value(), "Off");
        assert_eq!(find(&d, "ddi.practice").value(), "Off");
        assert_eq!(find(&d, "ddi.score").value(), "Score");
        m.change("ddi.difficulty", 2);
        m.change("ddi.boos", 1);
        m.change("ddi.practice", 1);
        m.change("ddi.score", 1);
        let s = Settings::load();
        assert_eq!(s.ddi.difficulty, Difficulty::Hard);
        assert!(s.ddi.boos && s.ddi.practice);
        assert_eq!(s.ddi_score, ScoreDisplay::Percent);
        assert_eq!(find(&m.data(), "ddi.difficulty").value(), "Hard");
        // Dancing☆Onigiri's rows stay under either.
        assert!(has(&m, "danoni.gauge") && has(&m, "ruleset_mode"));
        // ITG: StepMania's rows, none of DDI's (its options are kept).
        m.change("ruleset", 1);
        assert_eq!(m.settings.ruleset, "itg");
        for id in DDI {
            assert!(!has(&m, id), "{id}");
        }
        for id in STEPMANIA {
            assert!(has(&m, id), "{id}");
        }
        m.change("ruleset", 0);
        assert_eq!(m.settings.ruleset, "ddi");
        assert_eq!(m.settings.ddi.difficulty, Difficulty::Hard);
        // No play kept: nothing to judge again.
        assert!(find(&m.data(), REJUDGE).values().is_empty());
        assert_eq!(m.action(REJUDGE, 0), Act::Nothing);
        m.world.plays = 3;
        assert_eq!(find(&m.data(), REJUDGE).values(), ["Judge again"]);
        assert_eq!(m.action(REJUDGE, 0), Act::Rejudge);
        assert_eq!(m.notice, "3 kept plays are being judged again.");
    }

    #[test]
    fn every_row_shows_its_setting_and_changes_it() {
        let mut m = model();
        let d = m.data();
        // Ids are unique, but for a row's second showing.
        let mut ids: Vec<&str> = d
            .sections
            .iter()
            .flat_map(|s| &s.options)
            .filter(|o| o.also.is_none())
            .map(|o| o.id.as_str())
            .collect();
        let n = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), n);
        assert_eq!(find(&d, "speed").value(), "×2.5");
        // A fresh profile's volume: 69% exactly, a step from 68% and 70%.
        assert_eq!(find(&d, "volume").value(), "69%");
        assert_eq!(find(&d, "volume").note, "-10 dB");
        for (i, shown) in [(68, "68%"), (70, "70%"), (69, "69%")] {
            m.change("volume", i);
            assert_eq!(find(&m.data(), "volume").value(), shown);
        }
        assert!((m.settings.volume - Settings::default().volume).abs() < 1e-6);
        // Every choice row, every value: applied and shown again.
        for o in d.sections.iter().flat_map(|s| &s.options) {
            if matches!(o.kind, OptionKind::Actions(_)) || o.id == "bind_layout" {
                continue;
            }
            for i in [o.values().len() - 1, 0] {
                m.change(&o.id, i);
                let again = m.data();
                assert_eq!(find(&again, &o.id).index, i, "{}", o.id);
            }
            // (The hand's rows under it show while it is on, and the
            // announcer's while its lines are not None.)
            if o.id == "dancing_hand" {
                m.change("dancing_hand", 1);
            }
            if o.id == "announcer_lines" {
                m.change("announcer_lines", 2);
            }
            // (When you host's Attacks' rows while they are On, Repeats
            // under Song choice: Group.)
            if o.id == "host.attacks" || o.id == "host.choice" {
                m.change(&o.id, 1);
            }
            // (And Advanced's rows while it is Advanced.)
            if o.id == SHOW_ADVANCED {
                m.change(SHOW_ADVANCED, 1);
            }
        }
        m.change("dancing_hand", 0);
        // Saved as changed.
        m.change("reverse", 1);
        m.change("speed", 11);
        m.change("field_place", 2);
        let stored: Settings = storage::load(Area::Local, crate::state::settings::KEY).unwrap();
        assert!(stored.reverse);
        assert_eq!(stored.speed, 3.0);
        assert_eq!(stored.field_place, FieldPlace::Right);
        assert_eq!(m.data().preview, "Infinito · Single · ×3 · Reverse");
        m.change("noteskin", 2);
        assert_eq!(m.settings.noteskin.as_deref(), Some("dance/mine"));
        assert!(
            m.data()
                .sections
                .iter()
                .any(|s| s.options.iter().any(|o| o.id == "noteskin.remove"))
        );
        assert_eq!(
            m.action("noteskin.remove", 0),
            Act::Confirm(Reset::Noteskin("dance/mine".into()))
        );
    }

    /// The chosen skin's parameters are rows under Arrows: Infinito's (built
    /// in), or those the shell read for another skin; set values are
    /// kept per skin, a default forgotten, and a removed skin's let go.
    #[test]
    fn a_skins_parameters_are_rows_under_arrows() {
        let mut m = model();
        let d = m.data();
        // Infinito's, with the arrows' row first; no Built-in choice.
        let arrows: Vec<&OptionDef> = d
            .sections
            .iter()
            .find(|s| s.name == "Look")
            .unwrap()
            .options
            .iter()
            .filter(|o| o.group == "Arrows")
            .collect();
        let ids: Vec<&str> = arrows.iter().map(|o| o.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "noteskin",
                "skin.Colors",
                "skin.NoteTimedCharge",
                "skin.Onigiri",
                "skin.ShockArrows",
                "skin.Explosions",
                "skin.ReceptorFill",
                "skin.HitVariation"
            ]
        );
        assert!(
            !arrows[0]
                .values()
                .iter()
                .any(|v| v.contains("Built") || v.contains("Spiral"))
        );
        assert_eq!(find(&d, "skin.Colors").value(), "Vivid");
        assert_eq!(
            find(&d, "skin.Colors").values(),
            ["Vivid", "Rainbow", "Flat"]
        );
        for (i, name) in [(1, "Rainbow"), (2, "Flat")] {
            m.change("skin.Colors", i);
            assert_eq!(
                m.settings.skin_params(INFINITO).get("Colors"),
                Some(&ParamValue::Text(name.into()))
            );
            assert_eq!(
                Some(m.settings.play_skin("dance-single").as_str()),
                Some(INFINITO)
            );
        }
        m.change("skin.Colors", 0);
        assert!(
            m.settings.skin_params.is_empty(),
            "Vivid is the unstored default"
        );
        assert_eq!(find(&d, "skin.ShockArrows").value(), "Off");
        assert_eq!(find(&d, "skin.Explosions").value(), "On");
        m.change("skin.ShockArrows", 1);
        let stored: Settings = storage::load(Area::Local, crate::state::settings::KEY).unwrap();
        assert_eq!(
            stored.skin_params(INFINITO).get("ShockArrows"),
            Some(&ParamValue::Bool(true))
        );
        m.change("skin.ShockArrows", 0);
        assert!(m.settings.skin_params.is_empty());
        m.change("skin.ShockArrows", 1);
        assert_eq!(
            Some(m.settings.play_skin("dance-single").as_str()),
            Some(INFINITO)
        );
        // Another skin's, as the shell read them.
        let declared = ddi_noteskin::params::Declared::from_ini(&ddi_noteskin::ini::Ini::parse(
            "[Parameters]\nList=Size,Tint\n\
             [Parameter Size]\nType=Number\nMin=0.5\nMax=1.5\nStep=0.25\nDefault=1\nUnit=×\n\
             [Parameter Tint]\nType=Color\nDefault=#FF8800\nChoices=#FF8800,#0088FF\n\
             ChoiceLabels=Orange,Blue\n",
        ));
        m.set_skin_parameters([("dance/mine".to_string(), declared.parameters)].into());
        m.change("noteskin", 2);
        let d = m.data();
        assert!(
            d.sections
                .iter()
                .all(|s| s.options.iter().all(|o| o.id != "skin.ShockArrows"))
        );
        let size = find(&d, "skin.Size");
        assert!(matches!(size.kind, OptionKind::Stepper(_)));
        assert_eq!(size.values(), ["0.5×", "0.75×", "1×", "1.25×", "1.5×"]);
        assert_eq!(size.value(), "1×");
        m.change("skin.Size", 4);
        m.change("skin.Tint", 1);
        assert_eq!(
            m.settings.skin_params("dance/mine"),
            [
                ("Size".to_string(), ParamValue::Number(1.5)),
                ("Tint".to_string(), ParamValue::Text("#0088FF".into())),
            ]
            .into()
        );
        // Infinito's stay its own.
        assert_eq!(
            m.settings.skin_params(INFINITO).get("ShockArrows"),
            Some(&ParamValue::Bool(true))
        );
        // A color off the palette (a hand edit) shows as itself.
        m.settings.set_skin_param(
            "dance/mine",
            "Tint",
            Some(ParamValue::Text("#123456".into())),
            None,
        );
        assert_eq!(find(&m.data(), "skin.Tint").value(), "#123456");
        // Removed: its values go with it.
        m.reset(&Reset::Noteskin("dance/mine".into()));
        assert_eq!(m.settings.noteskin, None);
        assert!(m.settings.skin_params("dance/mine").is_empty());
        assert_eq!(
            m.settings.skin_params(INFINITO).get("ShockArrows"),
            Some(&ParamValue::Bool(true))
        );
    }

    #[test]
    fn no_stretch_is_a_saved_play_simplification() {
        let mut m = model();
        assert_eq!(find(&m.data(), "no_stretch").value(), "Off");
        assert!(m.change("no_stretch", 1).is_some());
        assert_eq!(find(&m.data(), "no_stretch").value(), "On");
        let stored: Settings = storage::load(Area::Local, crate::state::settings::KEY).unwrap();
        assert!(stored.transform.no_stretch);
        let options = stored.play_options(None);
        assert!(options.transform.is_assist());
        assert!(super::super::play::options_line(&options).contains("no stretch"));
        assert!(m.change("no_stretch", 0).is_some());
        assert!(!Settings::load().transform.no_stretch);
        assert!(
            !super::super::play::options_line(&m.settings.play_options(None))
                .contains("no stretch")
        );
    }

    #[test]
    fn lane_cover_rows_follow_the_covers_chosen() {
        let mut m = model();
        let has = |m: &OptionsModel, id: &str| {
            m.data()
                .sections
                .iter()
                .any(|s| s.options.iter().any(|o| o.id == id))
        };
        assert!(has(&m, "lane_cover"));
        assert!(!has(&m, "cover_sudden") && !has(&m, "cover_hidden"));
        m.change("lane_cover", 1);
        assert_eq!(m.settings.lane_cover.mode, CoverMode::Sudden);
        assert!(has(&m, "cover_sudden") && !has(&m, "cover_hidden"));
        assert_eq!(find(&m.data(), "cover_sudden").value(), "25%");
        m.change("cover_sudden", 40);
        assert_eq!(m.settings.lane_cover.sudden, 40);
        m.change("lane_cover", 3);
        assert!(has(&m, "cover_sudden") && has(&m, "cover_hidden"));
        m.change("cover_hidden", 100);
        assert_eq!(find(&m.data(), "cover_hidden").value(), "100%");
        let stored: Settings = storage::load(Area::Local, crate::state::settings::KEY).unwrap();
        assert_eq!(
            stored.lane_cover,
            LaneCover {
                mode: CoverMode::HiddenSudden,
                sudden: 40,
                hidden: 100,
            }
        );
        // Played with: the start prompt and song select say it.
        assert!(
            super::super::play::options_line(&m.settings.play_options(None))
                .ends_with("hidden+ 100% sudden+ 0%"),
        );
        m.change("lane_cover", 0);
        assert!(!has(&m, "cover_sudden") && !has(&m, "cover_hidden"));
    }

    #[test]
    fn controller_artwork_preferences_never_materialize_or_replace_bindings() {
        use crate::controller_hints::Style;
        let mut m = model();
        let before = m.settings.controls.clone();
        assert!(m.change("pad_style.0", 2).is_some());
        assert_eq!(m.settings.controls, before);
        assert_eq!(
            Settings::load().controller_styles["Pad"],
            Style::PlayStation
        );
        let mut saved = PadBindings::standard("Pad");
        saved.single[0] = vec!["button:14".into()];
        saved.single[1].clear();
        m.settings.set_pad_bindings(saved);
        let before = m.settings.controls.clone();
        m.change("pad_style.0", 3);
        assert_eq!(m.settings.controls, before);
        let reset = find(&m.data(), "pad.0")
            .values()
            .iter()
            .position(|s| s == "Use defaults")
            .unwrap();
        m.action("pad.0", reset);
        assert_eq!(m.settings.controller_styles["Pad"], Style::Nintendo);
        m.world.connected.clear();
        assert_eq!(find(&m.data(), "pad_style.0").index, 3);
        let forget = find(&m.data(), "pad.0")
            .values()
            .iter()
            .position(|s| s == "Forget")
            .unwrap();
        m.action("pad.0", forget);
        assert!(m.settings.controller_styles.is_empty());
        assert!(m.settings.controls.pads.is_empty());
        // A future/invalid artwork value cannot discard unrelated custom input.
        let mut json = serde_json::to_value(Settings {
            controls: before.clone(),
            ..Settings::default()
        })
        .unwrap();
        json["controller_styles"] = serde_json::json!({"Pad":"future_style"});
        let loaded: Settings = serde_json::from_value(json).unwrap();
        assert_eq!(loaded.controls, before);
    }

    /// Round PC: the controllers' cards say their short names, two alike
    /// numbered, their Details (Advanced) the whole description; a stored
    /// settings sample's bindings stay under the ids they were saved by,
    /// whatever the cards show and through a Details, a bind's notice and
    /// a save.
    #[test]
    fn controllers_are_named_short_and_keep_their_stored_bindings() {
        use super::super::options_pad_details::lines;
        ddi_l10n::set_language("en");
        let xbox = "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)";
        let xbox_usb = "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b12)";
        let sony = "054c-0ce6-DualSense Wireless Controller";
        let stored = serde_json::json!({
            "pads": [
                {"id": xbox, "single": [["button:14"], ["button:13"], ["button:12"], ["button:15"]],
                 "start": "button:9", "back": "button:8", "last_seen": 2.0},
                {"id": xbox_usb, "single": [["button:2"], [], [], []], "last_seen": 3.0},
                {"id": sony, "single": [["axis:0-"], ["axis:1+"], ["axis:1-"], ["axis:0+"]],
                 "layouts": {"dance-double": [["button:0"], [], [], [], [], [], [], []]},
                 "last_seen": 1.0}
            ],
            "controller_styles": {sony: "play_station"}
        });
        let mut settings: Settings = serde_json::from_value(stored).unwrap();
        settings.level = Level::Advanced;
        let before = settings.controls.clone();
        storage::install(Rc::new(MemoryStore::default()));
        let mut m = OptionsModel::new(
            settings,
            World {
                pads_supported: true,
                connected: vec![ConnectedPad {
                    vendor_product: None,
                    id: xbox.into(),
                    index: 0,
                    standard: true,
                }],
                ..Default::default()
            },
        );
        assert_eq!(m.settings.level, Level::Advanced);
        let d = m.data();
        let card = |j: usize| find(&d, &format!("pad.{j}")).clone();
        // Connected first, then saved ones by when they were last seen;
        // two alike numbered by their ids (round R4), wherever listed.
        assert_eq!(card(0).name(), "Xbox Wireless Controller 2");
        assert_eq!(card(1).name(), "Xbox Wireless Controller");
        assert_eq!(card(2).name(), "DualSense Wireless Controller");
        // Its band's heading the same name, in the headings' style.
        let heading = card(0).heading.clone().unwrap_or_default();
        assert_eq!(heading, "XBOX WIRELESS CONTROLLER 2");
        let shown: Vec<String> = d
            .sections
            .iter()
            .flat_map(|s| &s.options)
            .flat_map(|o| [o.name().to_string(), o.heading.clone().unwrap_or_default()])
            .collect();
        assert!(
            !shown
                .iter()
                .any(|t| t.contains("Vendor") || t.contains("STANDARD") || t.contains("054c")),
            "{shown:?}"
        );
        // Details, the card's last button at Advanced: the whole description.
        let details = card(0)
            .values()
            .iter()
            .position(|v| v == "Details")
            .unwrap();
        let Act::PadDetails(details) = m.action("pad.0", details) else {
            panic!("Details opens the controller's details");
        };
        assert_eq!(details.name.as_str(), "Xbox Wireless Controller 2");
        let text = lines(&details).join("\n");
        assert!(
            text.contains(xbox) && text.contains("Vendor 045E, product 0B13"),
            "{text}"
        );
        assert!(text.contains("Connected now"), "{text}");
        let sony_details = card(2)
            .values()
            .iter()
            .position(|v| v == "Details")
            .unwrap();
        let Act::PadDetails(sony_details) = m.action("pad.2", sony_details) else {
            panic!("a saved controller's Details");
        };
        let text = lines(&sony_details).join("\n");
        assert!(
            text.contains("Vendor 054C, product 0CE6") && text.contains("Not connected now"),
            "{text}"
        );
        // A bind's notice names it short; the binding lands under its id.
        let mut table = before
            .pad(xbox, true)
            .unwrap()
            .table("dance-single")
            .unwrap()
            .clone();
        table[0] = vec!["button:4".into()];
        m.bound(crate::state::bind::Bound::Pad {
            id: xbox.into(),
            table: table.clone(),
            start: None,
            back: None,
        });
        assert_eq!(m.notice, "Xbox Wireless Controller 2 is bound for Single.");
        let saved = Settings::load();
        assert_eq!(saved.controls.pads.len(), 3);
        assert_eq!(
            saved
                .controls
                .pad(xbox, true)
                .unwrap()
                .table("dance-single"),
            Some(&table)
        );
        assert_eq!(
            saved.controls.pad(xbox, true).unwrap().start.as_deref(),
            Some("button:9")
        );
        for id in [xbox_usb, sony] {
            assert_eq!(
                saved.controls.pads.iter().find(|p| p.id == id),
                before.pads.iter().find(|p| p.id == id),
                "{id}"
            );
        }
        assert_eq!(saved.controller_styles.keys().collect::<Vec<_>>(), [sony]);
        // At Basic, no Details.
        m.settings.level = Level::Basic;
        assert!(
            !find(&m.data(), "pad.0")
                .values()
                .iter()
                .any(|v| v == "Details")
        );
    }

    #[test]
    fn keys_bindings_and_resets() {
        let mut m = model();
        assert_eq!(m.action("keys.lane.0", 0), Act::AddKey(0));
        let down = m.settings.controls.keyboard(&Layout::dance_single())[1][0].clone();
        m.add_key(0, &down);
        assert!(m.notice.contains("moved from Down to Left"), "{}", m.notice);
        let keys = m.settings.controls.keyboard(&Layout::dance_single());
        assert!(keys[0].contains(&down) && !keys[1].contains(&down));
        assert_eq!(m.action("keys.lane.0", 1), Act::Done);
        assert!(m.settings.controls.keyboard(&Layout::dance_single())[0].is_empty());
        assert_eq!(m.action("keys", 1), Act::Done);
        assert!(
            m.settings
                .controls
                .keyboard_is_default(&Layout::dance_single())
        );
        // The connected standard pad: bind, use defaults after a binding.
        assert_eq!(
            m.action("pad.0", 0),
            Act::Bind(Some(DeviceId::Gamepad("Pad".into())))
        );
        m.bound(Bound::Pad {
            id: "Pad".into(),
            table: vec![vec!["button:1".into()]; 4],
            start: None,
            back: None,
        });
        let d = m.data();
        assert_eq!(find(&d, "pad.0.lane.0").note, "East");
        assert_eq!(find(&d, "pad.0").note, "saved · connected");
        assert!(
            find(&d, "pad.0")
                .values()
                .contains(&"Use defaults".to_string())
        );
        // Resets: asked first; the settings' part keeps the songs' offsets.
        assert_eq!(m.action("reset.settings", 0), Act::Confirm(Reset::Settings));
        m.settings.set_song_offset("u-1", 0.01);
        m.change("reverse", 1);
        m.reset(&Reset::Settings);
        assert!(!m.settings.reverse);
        assert_eq!(m.settings.song_offset("u-1"), 0.01);
        m.reset(&Reset::Songs);
        assert_eq!(m.settings.song_offset("u-1"), 0.0);
        // The bindings follow another layout.
        let doubles = m
            .bind_layouts()
            .iter()
            .position(|l| l.id == "dance-double")
            .unwrap();
        m.change("bind_layout", doubles);
        assert_eq!(find(&m.data(), "keys.lane.7").label, "Right (pad 2)");
    }

    #[test]
    fn a_speed_off_the_steps_shows_as_it_is_and_the_preview_takes_a_layout() {
        let mut m = model();
        m.settings.speed = 2.3;
        let d = m.data();
        let speed = find(&d, "speed");
        assert_eq!(speed.value(), "×2.3");
        m.change("speed", speed.index + 1);
        assert_eq!(m.settings.speed, 2.5);
        assert_eq!(find(&m.data(), "speed").value(), "×2.5");
        assert!(
            !find(&m.data(), "speed")
                .values()
                .contains(&"×2.3".to_string())
        );
        // The preview's layout: the style's until another is picked.
        let d = m.data();
        let p = d.preview_layout.as_ref().unwrap();
        assert_eq!(p.value(), "Single");
        let solo = p.values().iter().position(|v| v == "Solo").unwrap();
        assert!(m.change("preview_layout", solo).is_some());
        assert_eq!(m.preview_settings().style, "dance-solo");
        assert!(m.data().preview.contains(" · Solo · "));
        assert_eq!(m.settings.style, "dance-single");
    }

    /// Round TW1b (A4): Data's "Twitch access" says what is connected in
    /// words and offers Disconnect, asked once more; signed out or with
    /// nothing connected, no button.
    #[test]
    fn data_says_the_twitch_access_and_disconnects_it() {
        let none = OptionsModel::new(Settings::default(), World::default());
        let row = find(&none.data(), "twitch").clone();
        assert_eq!(row.note, "Nothing connected");
        assert!(matches!(&row.kind, OptionKind::Actions(b) if b.is_empty()));
        let world = World {
            twitch: TwitchRow {
                signed_in: true,
                features: vec!["bans".into(), "chat".into()],
                login: "host".into(),
                ..Default::default()
            },
            ..World::default()
        };
        let mut m = OptionsModel::new(Settings::default(), world);
        let row = find(&m.data(), "twitch").clone();
        assert_eq!(row.note, "host: bans and timeouts, chat");
        assert!(matches!(&row.kind, OptionKind::Actions(b) if b == &vec!["Disconnect".to_string()]));
        assert_eq!(m.action("twitch", 0), Act::Confirm(Reset::Twitch));
        let (title, body, yes) = Reset::Twitch.texts(&m);
        assert_eq!((title.as_str(), yes.as_str()), ("Disconnect Twitch access?", "Disconnect"));
        assert!(body.contains("nobody is removed"));
        m.reset(&Reset::Twitch);
        // Still signed in, nothing allowed now (round DW).
        assert_eq!(find(&m.data(), "twitch").note, "Signed in as host");
        assert_eq!(m.action("twitch", 0), Act::Nothing);
    }

    /// Round DW: each state's note and description, in order of
    /// precedence: not known yet (checking, unreachable, unasked) before
    /// anything else, then connected, then signed in with nothing allowed
    /// ("Signed in as …", the sign-in alone reads nothing), then signed
    /// out ("Nothing connected", what it is for).
    #[test]
    fn the_twitch_access_note_says_each_state() {
        let row_of = |twitch: TwitchRow| {
            let world = World {
                twitch,
                ..World::default()
            };
            let m = OptionsModel::new(Settings::default(), world);
            let r = find(&m.data(), "twitch").clone();
            let buttons = match &r.kind {
                OptionKind::Actions(b) => b.clone(),
                k => panic!("{k:?}"),
            };
            (r.note.clone(), r.description.clone(), buttons)
        };
        let about = ddi_l10n::msg::twitch::about().to_string();
        let nothing_read = ddi_l10n::msg::twitch::signed_in_description().to_string();
        let signed_in = |features: &[&str], login: &str, status| TwitchRow {
            signed_in: true,
            features: features.iter().map(|f| f.to_string()).collect(),
            login: login.into(),
            status,
        };
        // Signed out.
        assert_eq!(
            row_of(TwitchRow::default()),
            ("Nothing connected".into(), about.clone(), vec![])
        );
        // Signed in, nothing allowed.
        assert_eq!(
            row_of(signed_in(&[], "carol", TwitchStatus::Known)),
            ("Signed in as carol".into(), nothing_read.clone(), vec![])
        );
        assert_eq!(
            nothing_read,
            "You’re signed in with Twitch. The game reads nothing from your account until you allow bans or chat."
        );
        // Signed in with no login known: as signed out.
        assert_eq!(
            row_of(signed_in(&[], "", TwitchStatus::Known)).0,
            "Nothing connected"
        );
        // Connected.
        assert_eq!(
            row_of(signed_in(&["chat"], "carol", TwitchStatus::Known)),
            (
                "carol: chat".into(),
                ddi_l10n::msg::twitch::connected_description().to_string(),
                vec!["Disconnect".to_string()]
            )
        );
        // Not known yet comes first, signed in or not.
        for features in [&[][..], &["bans"][..]] {
            assert_eq!(
                row_of(signed_in(features, "carol", TwitchStatus::Checking)),
                ("Checking…".into(), about.clone(), vec![])
            );
            assert_eq!(
                row_of(signed_in(features, "carol", TwitchStatus::Unreachable)).0,
                ddi_l10n::msg::twitch::unreachable().to_string()
            );
            assert_eq!(
                row_of(signed_in(features, "carol", TwitchStatus::Unasked)).0,
                ddi_l10n::msg::twitch::unasked().to_string()
            );
        }
    }

}
