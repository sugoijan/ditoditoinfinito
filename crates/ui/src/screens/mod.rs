//! The theme's screens (plan `ui-core`, step 5;
//! plan `theme`): song select, results and options, laid out as
//! the maintainer's mockups lay them out but knowing nothing of how they
//! look. Places, sizes and timings are the look's metrics
//! ([`crate::look::metric`], with the mockups' numbers as defaults);
//! everything drawn is a component by name, falling back to the plain
//! look's ([`crate::look::component_or`]). Step 6 feeds them the
//! library, the engine's records and the settings through the plain data
//! of [`data`]; the developer routes feed them [`sample`].
//!
//! Components and their parts (origin top left unless said; a part a
//! look leaves out is skipped):
//!
//! - `Screen.Header` (`Panel`): `Plate`, `Title` (the screen's name),
//!   `Subtitle`. `Screen.Footer` (`Panel`): `Plate`.
//! - `KeyHint` (centered; `Button`): its typed key caps in `Spec::keycaps`, its
//!   label as the text, optional plain prefix in `Spec::key_prefix`;
//!   `Extent` (a hidden quad as large as it is).
//!   `Pill` (centered; `Button`): `Label`, `Extent`.
//!   `Link` (centered; `Button`): `Label`, `Extent`.
//! - `SongList.Row` (`List.Row`): `Plate`, `Banner`, `Title`, `Subtitle`
//!   (the artist), `Right` (kept at the row's right edge as the wheel
//!   moves rows right) holding `Level` (the level of the chart Play would
//!   play), `Grade` (its best's), `Flag` (its best's lamp: `Lamp.<name>`),
//!   `New` with `NewLabel` (a song never played), and `NoCharts`.
//!   Commands `Select`, `Deselect`, `Available`, `Unavailable`,
//!   `Level.<difficulty>`, `Flagged`, `Unflagged`, `New`, `NotNew`.
//!   `SongList.Header` (`List.Header`): `Plate`,
//!   `Chevron`, `Title`, `Count`; `Select`, `Deselect`.
//! - `SongInfo` (`Panel`): `Banner`, `Title`, `Artist`,
//!   `Bpm`, `Length`, `Pack`, `Line` (artist, BPM and length on one
//!   line, for a narrow one).
//! - `StyleTab` (centered; `Button`): `Label`, `Count`, `Extent`;
//!   commands `Selected`, `Available`, `Unavailable`.
//! - `ChartLadder.Row` (`List.Row`): `Plate`, `Bar`, `Label`, `Notes`,
//!   `Meter`; `Select`, `Deselect` and the difficulty's name
//!   (`Hard`). `ChartLadder.Empty` (`Panel`): `Title`, `Hint`.
//!   `ChartButton` (centered; `Button`): `Meter`, `Assist`; the same
//!   commands, and `Assisted`, `Converted` or `Original` (a generated
//!   version's mark).
//!   `PlayButton`, `IconButton`, `StyleButton` (centered; `Button`).
//!   `Tab` (centered; `Button`): `Label`, `Underline`; `Selected`,
//!   `Available` (the results' panel sets).
//! - `Results.Judgement` (`List.Row`): `Name`, `Bar` (as long as the
//!   row's `Spec` is wide, zoomed by the share), `Count`; its color's
//!   name as a command (`Judgement.W1`). `Results.Score` (`Panel`):
//!   `Grade`, `Score`, `Ex`. `Panel`: `Plate`, `Title`, `Note`.
//! - `Options.Section` (`List.Header`): `Plate`, `Title`, `Mark`;
//!   `Select`, `Deselect`. `Options.Row` (`List.Row`): `Plate`, `Label`;
//!   `Select`, `Deselect` (the focused option).
//!   `Options.Description` (`Panel`): `Title`, `Note`. `Options.Preview`
//!   (`Panel`): `Plate`, `Title`.
//!
//! Colors a screen asks for itself: `Ground`, `Text`, `Muted`,
//! `Accent`, `Difficulty.<name>`, `Judgement.<W1…Miss>`, `Graph.*`.
//!
//! Motion: selections glide, screens fade and slide in; with reduced
//! motion ([`Env::reduced_motion`]) the slides stop, the art holds still
//! and the wheel jumps.

pub mod audience;
pub mod calibration;
pub mod chooser;
pub mod dial;
pub mod code_plate;
pub mod credits;
pub mod credits_detail;
pub mod credits_roll;
pub mod data;
pub mod dialog;
#[cfg(test)]
mod details_dialog_tests;
#[cfg(test)]
mod dialog_fit_tests;
pub mod editor;
pub mod editor_dialogs;
pub mod editor_field;
pub mod errors;
pub mod experimental;
pub mod failures;
#[cfg(not(target_arch = "wasm32"))]
pub mod find_songs;
pub mod folders_offer;
pub mod history;
pub mod import_report;
#[cfg(test)]
mod l10n_tests;
#[cfg(test)]
mod ahead_tests;
#[cfg(test)]
mod favorites_tests;
#[cfg(test)]
mod volume_tests;
#[cfg(test)]
mod ratings_tests;
pub mod numbers;
pub mod online;
pub mod online_home;
pub mod options;
pub mod options_diagnostics;
pub mod options_dialogs;
pub mod options_levels;
pub mod options_battle;
pub mod options_choosers;
pub mod options_explained;
pub mod options_pictures;
pub mod options_scenes;
pub mod options_things;
mod options_explained_art;
pub mod options_gauges;
mod options_room_art;
pub mod options_cards_art;
mod options_home_art;
mod options_switch_art;
pub mod options_dials;
mod options_flask;
pub mod options_countdown;
pub mod options_model;
pub mod options_pad_details;
#[cfg(not(target_arch = "wasm32"))]
pub mod options_plugins;
pub mod options_room;
pub mod options_shell;
pub mod options_sounds;
pub mod options_spectrum;
pub mod options_calibration;
pub mod options_tree;
pub mod options_touch;
pub mod options_versions;
pub mod options_judged;
pub mod options_takes;
#[cfg(test)]
mod options_entries_tests;
#[cfg(test)]
mod options_rows_tests;
#[cfg(test)]
mod options_tests;
pub mod page;
#[cfg(test)]
mod page_tests;
pub mod play;
pub mod prompt;
pub mod prompt_controls;
pub mod prompt_options;
pub mod results;
pub mod results_facts;
pub mod results_reorder;
pub mod results_reveal;
pub mod results_summary;
pub mod room;
pub mod room_dialogs;
pub mod room_reveal;
#[cfg(test)]
mod room_tests;
#[cfg(test)]
mod room_place_tests;
#[cfg(test)]
mod room_settings_tests;
#[cfg(test)]
mod results_stage_tests;
pub mod sample;
#[cfg(test)]
mod screen_name_tests;
pub mod select;
pub mod select_dialogs;
mod select_navigation;
pub mod sound_check;
pub mod stage;
pub mod start;
pub mod studio;
pub mod studio_shell;
#[cfg(test)]
mod test_kit;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod wording_tests;

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use ddi_actor::commands::{Call, parse};
use ddi_actor::{Actor, Kind, Rgba, Sprite};

use crate::controller_hints;
use crate::dev_widgets::FoldFn;
use crate::hit;
use crate::look::{self, Look, Spec, call, named, quad_at, text_weighted};
use crate::screen::Input;
use crate::textures::TextureSource;

/// The theme's design size (plan `theme`).
pub const DESIGN: [f32; 2] = [1280.0, 720.0];
/// The compact layout's, for small windows (a phone held sideways).
pub const COMPACT: [f32; 2] = [844.0, 390.0];
/// Below this many CSS pixels of height a window gets the compact
/// layout: phones held sideways are 360–430 high; tablets and laptop
/// windows 600 and more.
pub const COMPACT_BELOW: f32 = 480.0;
/// Windows narrower than this many CSS pixels get the compact design too
/// (a phone held upright).
pub const COMPACT_NARROWER: f32 = 600.0;

/// The design for a window `css` CSS pixels large.
pub fn design_for(look: &dyn Look, css: [f32; 2]) -> [f32; 2] {
    // Short (a phone held sideways) or narrow (held upright): the compact
    // design.
    if css[1] < look::metric(look, "Compact.Below", COMPACT_BELOW)
        || css[0] < look::metric(look, "Compact.Narrower", COMPACT_NARROWER)
    {
        [
            look::metric(look, "Compact.Width", COMPACT[0]),
            look::metric(look, "Compact.Height", COMPACT[1]),
        ]
    } else {
        [
            look::metric(look, "Design.Width", DESIGN[0]),
            look::metric(look, "Design.Height", DESIGN[1]),
        ]
    }
}

/// What the screens did, shared with the shell (its debug view, tests).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThemeState {
    /// The top screen's name (`select`, `results`, `options`).
    pub screen: String,
    pub compact: bool,
    pub reduced_motion: bool,
    /// The selected song's title and id; a pack's name when a header is
    /// selected.
    pub song: String,
    pub song_id: String,
    pub header: Option<String>,
    /// Song select on songs shared by link: the share's pack.
    pub shared_pack: Option<String>,
    /// The songs (ids) added to the next share, in order.
    pub to_share: Vec<String>,
    /// Song select's heart for the song shown: a favorite or not; `None`
    /// where it shows none (a share, a room's follower, no song).
    pub favorite: Option<bool>,
    /// The favorites' pack's songs (ids) in its order; empty where the
    /// list has none.
    pub favorites: Vec<String>,
    /// The selected song has no chart in the style.
    pub greyed: bool,
    pub style: String,
    /// Each style's chart count for the selected song.
    pub style_counts: Vec<(String, usize)>,
    /// The chart shown ("Hard 13"), and the difficulty the player chose.
    pub chart: Option<String>,
    pub preferred: String,
    pub ladder: Vec<String>,
    /// Song select's skill radar (round Z1): `shown`, or why not:
    /// `rating` (on its way), `unrated`, `no-layout` (not four lanes),
    /// `no-chart`; `off` (the option), `phone` (a compact layout), `room`
    /// (a room's short side).
    pub radar: String,
    /// Wheel items, and packs closed.
    pub items: usize,
    pub closed: Vec<String>,
    /// Songs greyed in the wheel's built rows (for tests).
    pub greyed_rows: usize,
    pub search: String,
    pub popup: bool,
    pub suggestions: Vec<String>,
    pub matches: usize,
    /// The footer's hints ("ENTER Play").
    pub hints: Vec<String>,
    /// The backdrop's image.
    pub backdrop: Option<String>,
    /// Results: the panel set; the song offset.
    pub panels: String,
    pub song_offset: i32,
    /// Options: the section, the focused option (its label and id) and
    /// its value; the section's rows' ids, how far they are scrolled,
    /// what the last action did, and where the field's preview is (the
    /// surface's pixels).
    pub section: String,
    pub option: String,
    pub option_id: String,
    pub value: String,
    pub option_rows: Vec<String>,
    /// Options: the level shown (`Basic`, `Advanced`) and the sections'
    /// ids at it (plan `ui-levels`).
    pub options_level: String,
    pub option_sections: Vec<String>,
    /// Settings: `home` or `section` (plan `ui-levels`, 21); on
    /// a second showing, the focused row's home section's id (empty in
    /// its home).
    pub options_view: String,
    pub option_also: String,
    /// Settings' home: what is typed in its find field, and what it found
    /// (each `section/id`, in order), the focused result's place in them.
    pub find: String,
    pub found: Vec<String>,
    pub found_focus: Option<usize>,
    pub scroll: f32,
    pub notice: String,
    pub preview: Option<[f32; 4]>,
    /// What happened last.
    pub status: String,
    /// The reduced motion setting as options show it (`Auto`, `On`,
    /// `Off`: 0, 1, 2), kept by the shell.
    pub reduced_motion_setting: usize,
    /// Screens open over song select (results, options): it says what it
    /// does again only once none is.
    pub over: usize,
    /// Song select: the selected row's actor, and where the wheel is
    /// (virtual pixels `[x, y, w, h]`), for tests.
    pub selected_row: Option<String>,
    pub wheel: [f32; 4],
    /// Song select: the selected chart's best, its notices, the import
    /// dialog's status.
    pub best: Option<String>,
    pub notices: Vec<String>,
    /// The import dialog is open (it says so while it is).
    pub import_open: bool,
    /// A page (credits, calibration): its links', buttons' and folds' ids
    /// (`link:<url>`, `button:<id>`, `fold:<id>`), the focused one's
    /// index (-1: none), its height. The start prompt: its buttons'
    /// names (`Start`, `Device.defaults`).
    pub page_items: Vec<String>,
    /// A page: those of its `page_items` shown off (a result's Play or
    /// Add to room while a search runs), which a press does nothing to.
    pub page_off: Vec<String>,
    /// A Details dialog over Settings (`dialog::DetailsDialog`): its
    /// paragraphs as drawn, then what its Copy copies, for tests.
    pub details: Vec<String>,
    pub details_copy: String,
    /// Song select: plays start autoplayed.
    pub autoplay: bool,
    pub page_focus: i32,
    pub page_height: f32,
    /// Song select's plays list, while it is open: its rows (`id`,
    /// `when`, `grade score lamp`, `mods`, a row a line, `|` between),
    /// and the chosen row's id.
    pub plays: Vec<String>,
    pub plays_selected: Option<String>,
    /// The play history screen, while it is shown
    /// ([`history::HistoryView`]).
    pub history: Option<history::HistoryView>,
    /// The credits' roll (`credits_roll`): its state, scroll and pop-up.
    pub credits: Option<credits_roll::CreditsView>,
    /// The chart editor, while it is up.
    pub editor: Option<editor::EditorView>,
    /// The start prompt, while it is up.
    pub prompt: Option<prompt::PromptView>,
    /// The multiplayer room, once shown (`room.rs`).
    pub room: Option<room::RoomView>,
    /// A room watched with its audience, once shown (`audience.rs`).
    pub audience: Option<audience::AudienceView>,
    /// A multiplayer stage's standings, while its results show
    /// (`results_stage.rs`).
    pub stage: Option<results::StageView>,
    /// The results' grade is being revealed (round AN, `results_reveal.rs`).
    pub revealing: bool,
    /// How the results' grade last landed (round S2a), as their landing's
    /// action reads it ([`results::ResultsActions::landed`]).
    pub landed: results::Landed,
    /// A chooser, while it is up (`chooser.rs`).
    pub chooser: Option<ChooserState>,
    /// A dial, while it is up (`dial.rs`, round ST4).
    pub dial: Option<dial::DialState>,
    /// Settings' section as cards (round ST2), while one shows.
    pub cards: Option<CardsState>,
    /// Settings' home's stills (round PX-E: Look's skins, Gameplay's
    /// field): how many are asked of the shell, and how many are in.
    pub home_stills: [usize; 2],
    /// Of those, how many its tiles show (round PL follow-up): in the
    /// tree the frame draws, not only given to the painter.
    pub home_shown: usize,
}

/// A section of Settings as cards (`options_cards.rs`), as the shells'
/// debug views and the tests read it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardsState {
    /// Each card's picture, in the section's order: `still`, `drawn`,
    /// `drawn-off` (a switch Off: faded, struck through) or `words`.
    pub pictures: Vec<String>,
    /// The stills asked of the shell for the section, and those in.
    pub stills: usize,
    pub drawn: usize,
    /// Of those, how many its cards show (in the tree the frame draws).
    pub shown: usize,
    /// Held upright: the band open (its heading).
    pub open_band: Option<String>,
    /// The field preview over the whole area (the Preview key), and the
    /// layout it shows.
    pub preview: bool,
    pub layout: String,
    /// Cards a line.
    pub columns: usize,
    /// Each card's buttons, in the section's order: 0 for a card of a
    /// value; a card of two or more opens its lists and actions' panel
    /// (round ST5).
    pub actions: Vec<usize>,
    /// The controllers' first cards lit now, by row id (`pad.1`), in the
    /// section's order: a control of theirs is held (round PB).
    pub lit: Vec<String>,
}

/// A chooser as the shells' debug views and the tests read it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChooserState {
    /// The rows it sets.
    pub rows: Vec<String>,
    /// Its tiles' names, in order, the focused one's index.
    pub tiles: Vec<String>,
    pub focus: usize,
    /// How many tiles show their pictures, and how many are stills.
    pub drawn: usize,
    pub stills: usize,
    /// How many tiles show their live frames (round CH3).
    pub live: usize,
}

pub type SharedTheme = Rc<RefCell<ThemeState>>;

/// What the screens are given: the look, the shell's folding (search),
/// motion, the beat, and where to say what they did.
#[derive(Clone)]
pub struct Env {
    pub look: Rc<dyn Look>,
    pub fold: FoldFn,
    /// Motion is reduced (the settings' choice with the system's
    /// preference; the shell keeps it current).
    pub reduced_motion: Rc<Cell<bool>>,
    pub cursor: Rc<Cell<(crate::state::settings::CursorStyle, f32)>>,
    pub state: SharedTheme,
    /// Whose wording the screens use: the shell's platform. The web's
    /// until a shell says otherwise, once, as it starts.
    pub platform: data::Platform,
}

impl Env {
    pub fn new(look: Rc<dyn Look>, fold: FoldFn) -> Env {
        Env {
            look,
            fold,
            reduced_motion: Rc::new(Cell::new(false)),
            cursor: Rc::new(Cell::new((
                crate::state::settings::CursorStyle::default(),
                28.0,
            ))),
            state: SharedTheme::default(),
            platform: data::Platform::default(),
        }
    }

    pub fn presentation(&self) -> crate::look::Presentation<'_> {
        crate::look::Presentation {
            look: &*self.look,
            reduced_motion: self.reduced(),
            cursor: self.cursor.get(),
        }
    }

    /// Follows live options in every screen sharing this environment.
    pub fn follow_cursor(&self, settings: &crate::state::settings::Settings) {
        self.cursor
            .set((settings.cursor_style, settings.cursor_size));
    }

    pub fn reduced(&self) -> bool {
        self.reduced_motion.get()
    }

    /// Follows reduced motion `setting` at once, `system` the system's
    /// preference: motion as the screens see it, and the setting as
    /// options show it ([`ThemeState::reduced_motion_setting`]).
    pub fn follow_motion(&self, setting: crate::state::settings::ReducedMotion, system: bool) {
        self.reduced_motion.set(setting.reduced(system));
        self.state.borrow_mut().reduced_motion_setting = setting as usize;
    }

    /// The system's reduced motion changed (round PX-M): motion follows
    /// it with the setting last followed.
    pub fn follow_system_motion(&self, system: bool) {
        let setting = self.state.borrow().reduced_motion_setting;
        let setting = crate::state::settings::ReducedMotion::from_index(setting);
        self.reduced_motion.set(setting.reduced(system));
    }

    pub fn metric(&self, name: &str, default: f32) -> f32 {
        look::metric(&*self.look, name, default)
    }

    pub fn color(&self, name: &str) -> Rgba {
        look::color(&*self.look, name)
    }

    /// A run of text in the look's text face.
    pub fn text(&self, name: &str, s: &str, size: f32, weight: u16, color: &str) -> Actor {
        text_weighted(
            &look::font_for(&*self.look, "Text"),
            weight,
            name,
            s,
            size,
            self.color(color),
        )
    }

    /// A run of numbers in the look's numbers face.
    pub fn numbers(&self, name: &str, s: &str, size: f32, color: &str) -> Actor {
        let weight = self.metric("Numbers.Weight", 800.0) as u16;
        text_weighted(
            &look::font_for(&*self.look, "Numbers"),
            weight,
            name,
            s,
            size,
            self.color(color),
        )
    }

    /// Component `name`, else `fallback`, named `as_name` and placed at
    /// `at`.
    pub fn component(
        &self,
        name: &str,
        fallback: &str,
        spec: &Spec,
        as_name: &str,
        at: [f32; 2],
    ) -> Actor {
        let mut a = look::component_or(&*self.look, name, fallback, spec);
        a.name = as_name.into();
        call(&mut a, "xy", &at);
        a
    }
}

/// A frame of `children` named `name`.
pub fn frame(name: &str, children: Vec<Actor>) -> Actor {
    named(Kind::Frame(children), name)
}

/// Text placed with its left edge at `x`, its middle at `y`.
pub fn left(mut a: Actor, x: f32, y: f32) -> Actor {
    call(&mut a, "xy", &[x, y]);
    call(&mut a, "halign", &[0.0]);
    a
}

/// Text placed with its right edge at `x`.
pub fn right(mut a: Actor, x: f32, y: f32) -> Actor {
    call(&mut a, "xy", &[x, y]);
    call(&mut a, "halign", &[1.0]);
    a
}

/// How large a component says it is (its `Extent` part), else `spec`.
pub fn extent(a: &mut Actor, spec: [f32; 2]) -> [f32; 2] {
    match crate::widgets::part(a, "Extent") {
        Some(e) => {
            let s = e.size();
            let z = e.current().scale;
            [s[0] * z[0], s[1] * z[1]]
        }
        None => spec,
    }
}

/// Sets text part `part` of the actor named `owner`.
pub fn set(root: &mut Actor, owner: &str, part: &str, s: &str) {
    if let Some(a) = hit::find_mut(root, owner) {
        crate::widgets::set_text(a, part, s);
    }
}

/// Plays `command` on the actor named `owner`.
pub fn play(root: &mut Actor, owner: &str, command: &str) {
    if let Some(a) = hit::find_mut(root, owner) {
        crate::widgets::play(a, command);
    }
}

/// The screen's header across the top: its name, the game's, and what
/// is put at its right by the screen.
/// The header along the top: the Back button (`Back`), the wordmark
/// (the look's image for `Screen.Header`, bound to its `Wordmark` part's
/// sprites) over the screen's `title`.
pub fn header(env: &Env, cx: &mut crate::Cx, width: f32, title: &str) -> Actor {
    let h = env.metric("Header.Height", 64.0);
    let spec = Spec::new([width, h], title).with_items([ddi_l10n::msg::common::game_name()]);
    let mut a = env.component("Screen.Header", "Panel", &spec, "Header", [0.0, 0.0]);
    if let Some(source) = env.look.image("Screen.Header")
        && let Some(mark) = crate::widgets::part(&mut a, "Wordmark")
    {
        // At the side its image is drawn at (each sprite shows a band of
        // it), never the header's height: a copy that small is blurred
        // across the header wherever no larger one is loaded (the start
        // menu's title is the same image).
        let texture = cx.texture(source, drawn_side(mark));
        sprites_mut(mark, &mut |s| s.texture = texture);
    }
    // A look without a Back button of its own gets the plain one.
    if crate::widgets::part(&mut a, "Back").is_none()
        && let Kind::Frame(c) = &mut a.kind
    {
        let m = env.metric("Margin", 32.0);
        c.push(back_button(env, [44.0, 44.0], [m + 22.0, h / 2.0]));
    }
    a
}

/// The longest side, in virtual pixels, of the image the sprites under
/// `actor` show bands of, as they draw it: each sprite's frame size over
/// the share of the image its first frame shows.
fn drawn_side(actor: &mut Actor) -> f32 {
    let mut side = 0.0f32;
    sprites_mut(actor, &mut |s| {
        if let Some(&[x0, y0, x1, y1]) = s.frames.first() {
            let w = s.frame_size[0] / (x1 - x0).abs().max(1e-3);
            let h = s.frame_size[1] / (y1 - y0).abs().max(1e-3);
            side = side.max(w).max(h);
        }
    });
    side
}

/// The side the header's wordmark is drawn at on a screen `width` wide
/// ([`header`]'s), for a shell's preload.
fn wordmark_side(env: &Env, width: f32) -> f32 {
    let h = env.metric("Header.Height", 64.0);
    let spec = Spec::new([width, h], "").with_items([ddi_l10n::msg::common::game_name()]);
    let mut a = env.component("Screen.Header", "Panel", &spec, "Header", [0.0, 0.0]);
    crate::widgets::part(&mut a, "Wordmark").map_or(h, drawn_side)
}

/// The vivid paint's clock for a screen's live art (the start menu's
/// title, the header's wordmark): the shell's clock ([`crate::Cx::clock`]), so
/// the paint keeps its phase from screen to screen and from the web
/// loader's title; set in `update` on the frame that holds it, reported
/// in `animating`. Reduced motion holds it still (at zero from the
/// start, as the loader holds its title).
#[derive(Default)]
pub(crate) struct Live {
    time: f64,
    /// A vivid sprite was found at the last tick.
    lit: bool,
}

impl Live {
    /// Takes the clock (unless motion is reduced) and sets it on every
    /// vivid sprite under the actor named `name` (the first of that
    /// name: the header's `Wordmark`, the start menu's `Title`, not a
    /// notice's or a dialog's part).
    pub fn tick(&mut self, root: &mut Actor, name: &str, env: &Env, cx: &crate::Cx) {
        if !env.reduced() {
            // Wrapped at a multiple of the four-second palette loop: the
            // paint's f32 keeps its precision after days of uptime.
            self.time = cx.clock().rem_euclid(4096.0);
        }
        let time = self.time as f32;
        let mut lit = false;
        if let Some(art) = hit::find_mut(root, name) {
            sprites_mut(art, &mut |s| {
                if let Some(vivid) = &mut s.shape.vivid {
                    vivid.time = time;
                    lit = true;
                }
            });
        }
        self.lit = lit;
    }

    /// Whether frames are wanted for it.
    pub fn animating(&self, env: &Env) -> bool {
        self.lit && !env.reduced()
    }
}

/// A screen's Back button, named `Back`, its middle at `at`.
pub fn back_button(env: &Env, size: [f32; 2], at: [f32; 2]) -> Actor {
    env.component("BackButton", "Button", &Spec::new(size, "‹"), "Back", at)
}

/// `f` on every sprite under `actor` (a component's art stays in the
/// look; the screen supplies its image and clock).
pub(crate) fn sprites_mut(actor: &mut Actor, f: &mut impl FnMut(&mut Sprite)) {
    if let Kind::Sprite(sprite) = &mut actor.kind {
        f(sprite);
    }
    for child in actor.children_mut() {
        sprites_mut(child, f);
    }
}

/// One key hint: key caps and what they do. A look may supply a `KeyHint`
/// image atlas; its `Cap0`, `Cap1`, … sprites receive that texture.
pub fn key_hint(
    env: &Env,
    name: &str,
    keys: &[crate::keycaps::Keycap],
    label: &str,
    cx: &mut crate::Cx,
) -> (Actor, f32) {
    key_hint_prefixed(env, name, keys, "", label, 1.0, cx)
}

/// [`key_hint`] with a text before its caps. `zoom` is how large the caller
/// draws it, where that is over its own size.
pub(super) fn key_hint_prefixed(
    env: &Env,
    name: &str,
    keys: &[crate::keycaps::Keycap],
    prefix: &str,
    label: &str,
    zoom: f32,
    cx: &mut crate::Cx,
) -> (Actor, f32) {
    let h = 22.0;
    let labels: Vec<_> = keys.iter().map(crate::keycaps::Keycap::label).collect();
    // The caps' names, where a look has no caps to draw them on: what is
    // printed on a key is data, in no language (the walk in
    // `l10n_tests.rs` reads them so beside the label's message).
    let caps = if labels.is_empty() {
        String::new()
    } else {
        ddi_l10n::UiText::data(labels.join(" ")).into()
    };
    let text = format!("{prefix} {caps} {label}").trim_start().to_string();
    let w = look::mono_width(&text, 13.0) + 24.0;
    let mut spec = Spec::new([0.0, h], label).with_keycaps(keys.iter().cloned());
    spec.key_prefix = prefix.into();
    let mut a = look::component_or(&*env.look, "KeyHint", "Button", &spec);
    let mut fallback = false;
    if crate::widgets::part(&mut a, "Extent").is_none() {
        // The plain button: sized here, its label all of it.
        a = look::component(&*env.look, "Button", &Spec::new([w, h], &text));
        fallback = true;
    }
    a.name = name.into();
    if !fallback && let Some(source) = env.look.image("KeyHint") {
        let vp = cx.viewport().screen;
        let texture = cx.atlas_texture(source, keycaps_side(env, vp));
        for (i, key) in keys.iter().enumerate() {
            if let Some(cap) = crate::widgets::part(&mut a, &format!("Cap{i}"))
                && let Kind::Sprite(sprite) = &mut cap.kind
            {
                sprite.texture = if matches!(key, crate::keycaps::Keycap::Controller(_)) {
                    cx.atlas_texture(controller_hints::SHEET, controllers_side(env, vp) * zoom)
                } else {
                    texture
                };
            }
        }
    }
    let w = if fallback {
        w
    } else {
        extent(&mut a, [w, h])[0]
    };
    (a, w)
}

/// The footer along the bottom with key hints from the left and links
/// from the right, its hints' texts kept for the debug state.
pub fn footer(
    env: &Env,
    screen: [f32; 2],
    hints: &[(&[&str], &str)],
    controller: &[(&[ddi_engine::MenuInput], &str)],
    note: &str,
    links: &[(&str, &str)],
    cx: &mut crate::Cx,
) -> Actor {
    let hints: Vec<_> = hints
        .iter()
        .map(|&(keys, label)| FooterHint {
            keys,
            label,
            prefix: "",
            drop: 0,
        })
        .collect();
    footer_hints(env, screen, &hints, controller, note, links, cx)
}

/// A footer shortcut, with optional plain text outside its keycaps.
pub struct FooterHint<'a> {
    pub keys: &'a [&'a str],
    pub label: &'a str,
    pub prefix: &'a str,
    /// Where the footer's hints do not fit beside its links, the order
    /// they leave in ([`footer_hints`]): the highest first; 0, only once
    /// every ranked one has left and the note is cut.
    pub drop: u8,
}

pub fn footer_hints(
    env: &Env,
    screen: [f32; 2],
    hints: &[FooterHint<'_>],
    controller: &[(&[ddi_engine::MenuInput], &str)],
    note: &str,
    links: &[(&str, &str)],
    cx: &mut crate::Cx,
) -> Actor {
    let pad: Vec<(Vec<crate::keycaps::Keycap>, &str)> = controller
        .iter()
        .map(|(actions, label)| {
            let caps =
                if *actions == [ddi_engine::MenuInput::Confirm, ddi_engine::MenuInput::Start] {
                    cx.hints().activate()
                } else {
                    cx.hints().actions(actions)
                };
            (caps, *label)
        })
        .collect();
    footer_caps(env, screen, hints, &pad, note, links, cx)
}

/// [`footer_hints`] with the controller's hints as their caps already
/// (Settings' triggers, which no menu action names).
pub fn footer_caps(
    env: &Env,
    screen: [f32; 2],
    hints: &[FooterHint<'_>],
    pad: &[(Vec<crate::keycaps::Keycap>, &str)],
    note: &str,
    links: &[(&str, &str)],
    cx: &mut crate::Cx,
) -> Actor {
    let h = env.metric("Footer.Height", 40.0);
    let hint_gap = env.metric("Footer.HintGap", 20.0);
    let margin = env.metric("Margin", 32.0);
    let y = screen[1] - h;
    let mut plate = look::component_or(
        &*env.look,
        "Screen.Footer",
        "Panel",
        &Spec::new([screen[0], h], ""),
    );
    plate.name = "Footer.Plate".into();
    let mut children = vec![plate];
    let mut x = margin;
    let mut texts = Vec::new();
    let active = cx.hints().active();
    // The links from the right: where the hints and the note must end.
    let links_w: f32 = links
        .iter()
        .map(|(_, label)| look::mono_width(label, 13.0) + 16.0 + 12.0)
        .sum();
    let room = screen[0] - margin - links_w - hint_gap + 12.0;
    let resolved: Vec<(Vec<crate::keycaps::Keycap>, &str, &str, u8)> = if active {
        pad.iter()
            .filter(|(caps, _)| !caps.is_empty())
            .map(|(caps, label)| (caps.clone(), "", *label, 0))
            .collect()
    } else {
        hints
            .iter()
            .map(|h| {
                (
                    h.keys
                        .iter()
                        .map(|k| crate::keycaps::Keycap::from_hint(k))
                        .collect(),
                    h.prefix,
                    h.label,
                    h.drop,
                )
            })
            .collect()
    };
    // Each hint made, then those that fit (round Y3: since favorites'
    // F, "Favorite" ran under "Manage…" on an imported song): where the
    // hints and the note do not fit before the links, the ranked hints
    // leave, the highest rank first (the later of equals); then the note
    // is cut; then the unranked leave from the end, the first kept.
    let mut made: Vec<(usize, Actor, f32, u8)> = resolved
        .iter()
        .enumerate()
        .map(|(i, (caps, prefix, label, drop))| {
            let (a, w) = key_hint_prefixed(env, &format!("Hint{i}"), caps, prefix, label, 1.0, cx);
            (i, a, w, *drop)
        })
        .collect();
    let note_w = if note.is_empty() {
        0.0
    } else {
        look::mono_width(note, 13.0)
    };
    let width = |made: &[(usize, Actor, f32, u8)]| -> f32 {
        made.iter().map(|m| m.2 + hint_gap).sum::<f32>()
    };
    while margin + width(&made) + note_w > room {
        let Some(k) = made
            .iter()
            .enumerate()
            .filter(|(_, m)| m.3 > 0)
            .max_by_key(|(k, m)| (m.3, *k))
            .map(|(k, _)| k)
        else {
            break;
        };
        made.remove(k);
    }
    let mut note_room = room - margin - width(&made);
    while note_room < note_w.min(look::mono_width("…….", 13.0)) && made.len() > 1 {
        made.pop();
        note_room = room - margin - width(&made);
    }
    for (i, mut a, w, _) in made {
        let (caps, prefix, label, _) = &resolved[i];
        call(&mut a, "xy", &[x + w / 2.0, h / 2.0]);
        x += w + hint_gap;
        children.push(a);
        let printed = if active {
            caps.iter()
                .map(crate::keycaps::Keycap::label)
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            hints[i].keys.join(" ")
        };
        texts.push(
            format!("{prefix} {printed} {label}")
                .trim_start()
                .to_string(),
        );
    }
    if !note.is_empty() && note_room > 0.0 {
        let mut text = env.text("Footer.Note", note, 13.0, 400, "Muted");
        if note_w > note_room {
            look::ellipsized(&mut text, note_room);
        }
        children.push(left(text, x, h / 2.0));
        texts.push(note.to_string());
    }
    let mut rx = screen[0] - margin;
    for (name, label) in links.iter().rev() {
        let w = look::mono_width(label, 13.0) + 16.0;
        children.push(env.component(
            "Link",
            "Button",
            &Spec::new([w, 32.0], *label),
            name,
            [rx - w / 2.0, h / 2.0],
        ));
        rx -= w + 12.0;
    }
    let mut f = frame("Footer", children);
    call(&mut f, "xy", &[0.0, y]);
    env.state.borrow_mut().hints = texts;
    f
}

/// The ground: the look's darkest color over everything.
pub fn ground(env: &Env, screen: [f32; 2]) -> Actor {
    quad_at(
        "Ground",
        [screen[0] + 8.0, screen[1] + 8.0],
        env.color("Ground"),
        [screen[0] / 2.0, screen[1] / 2.0],
    )
}

/// The selected song's background behind a screen, blurred and dim
/// (plan `theme`): a small, cached Gaussian-filtered texture
/// (`Backdrop.Side` physical pixels), drawn once at `Backdrop.Alpha`.
/// A new image cross-fades in over `Backdrop.Fade` seconds. Filtering
/// happens once on upload, never on an ordinary frame.
pub struct Backdrop {
    /// The image each of the two layers shows; which is in front.
    shown: [Option<String>; 2],
    front: usize,
    /// The metric its strength is read from.
    alpha: &'static str,
}

impl Backdrop {
    pub fn new() -> Backdrop {
        Backdrop::with_alpha("Backdrop.Alpha")
    }

    /// A backdrop as strong as metric `alpha` says (results' is fainter).
    pub fn with_alpha(alpha: &'static str) -> Backdrop {
        Backdrop {
            shown: [None, None],
            front: 0,
            alpha,
        }
    }

    /// The backdrop's actors, over `screen`.
    pub fn build(&mut self, env: &Env, screen: [f32; 2]) -> Actor {
        let front = self.front;
        let size = screen;
        let alpha = env.metric(self.alpha, 0.2).clamp(0.0, 1.0);
        let layers: Vec<Actor> = (0..2)
            .map(|l| {
                let mut image = named(Kind::Sprite(Sprite::quad(size)), "Image");
                if let Kind::Sprite(s) = &mut image.kind {
                    s.fit = ddi_actor::Fit::Cover;
                }
                call(&mut image, "xy", &[screen[0] / 2.0, screen[1] / 2.0]);
                call(&mut image, "diffuse", &[1.0, 1.0, 1.0, alpha]);
                image.visible = false;
                let mut f = frame(&format!("Backdrop.{l}"), vec![image]);
                call(
                    &mut f,
                    "diffusealpha",
                    &[if l == front { 1.0 } else { 0.0 }],
                );
                f
            })
            .collect();
        // Rebuilt (a new layout): the front layer's image comes back with
        // `restore`, the other one is let go.
        self.shown[1 - self.front] = None;
        let ground = quad_at(
            "BaseGround",
            screen,
            [
                ddi_actor::background::GROUND[0],
                ddi_actor::background::GROUND[1],
                ddi_actor::background::GROUND[2],
                1.0,
            ],
            [screen[0] / 2.0, screen[1] / 2.0],
        );
        let mut children = vec![ground];
        children.extend(layers);
        frame("Backdrop", children)
    }

    /// Puts the textures back on a rebuilt backdrop.
    pub fn restore(&self, root: &mut Actor, cx: &mut crate::Cx, env: &Env) {
        let side = env.metric("Backdrop.Side", 256.0);
        for (l, s) in self.shown.iter().enumerate() {
            if let Some(source) = s {
                let id = cx.blurred_texture(source, side);
                Self::show(root, l, Some(id));
            }
        }
    }

    fn show(root: &mut Actor, layer: usize, texture: Option<u32>) {
        if let Some(f) = hit::find_mut(root, &format!("Backdrop.{layer}")) {
            for c in f.children_mut() {
                if let Kind::Sprite(s) = &mut c.kind {
                    s.texture = texture.unwrap_or(ddi_actor::UNTEXTURED);
                }
                c.visible = texture.is_some();
            }
        }
    }

    /// The image now: `source`, cross-fading from the last.
    pub fn set(&mut self, source: Option<&str>, root: &mut Actor, cx: &mut crate::Cx, env: &Env) {
        if self.shown[self.front].as_deref() == source {
            return;
        }
        let side = env.metric("Backdrop.Side", 256.0);
        let fade = env.metric("Backdrop.Fade", 0.35);
        let back = 1 - self.front;
        let id = source.map(|s| cx.blurred_texture(s, side));
        Self::show(root, back, id);
        self.shown[back] = source.map(str::to_string);
        for (l, to) in [(back, 1.0), (self.front, 0.0)] {
            if let Some(f) = hit::find_mut(root, &format!("Backdrop.{l}")) {
                look::run(f, &format!("stoptweening;linear,{fade};diffusealpha,{to}"));
            }
        }
        self.front = back;
    }

    pub fn source(&self) -> Option<&str> {
        self.shown[self.front].as_deref()
    }
}

impl Default for Backdrop {
    fn default() -> Backdrop {
        Backdrop::new()
    }
}

/// Whether the screen is on the compact design ([`design_for`]'s, from
/// the look's `Compact.*`).
pub fn is_compact(look: &dyn Look, vp: ddi_actor::screen::VirtualScreen) -> bool {
    let compact = [
        look::metric(look, "Compact.Width", COMPACT[0]),
        look::metric(look, "Compact.Height", COMPACT[1]),
    ];
    vp.design == compact
}

/// A screen's layout size, zoom and whether it is compact (results,
/// options, the pages): the full design as it is; a compact one sideways
/// (or no wider than `Options.Narrow.Width`) as it is (a phone's own
/// size); upright, that wide, zoomed to the screen's width.
pub(crate) fn compact_fit(
    env: &Env,
    vp: ddi_actor::screen::VirtualScreen,
) -> ([f32; 2], f32, bool) {
    if !is_compact(&*env.look, vp) {
        return ([vp.width, vp.height], 1.0, false);
    }
    let (size, zoom) = narrow_fit(env, vp);
    (size, zoom, true)
}

/// A screen's layout size and zoom on any design: sideways (or no wider
/// than `Options.Narrow.Width`) as it is; upright, that wide, zoomed to
/// the screen's width.
pub(crate) fn narrow_fit(env: &Env, vp: ddi_actor::screen::VirtualScreen) -> ([f32; 2], f32) {
    let narrow = env.metric("Options.Narrow.Width", 480.0);
    if vp.width >= vp.height || vp.width <= narrow {
        ([vp.width, vp.height], 1.0)
    } else {
        let z = vp.width / narrow;
        ([narrow, vp.height / z], z)
    }
}

/// The layout size and zoom of a dialog drawn as large as the screen it
/// opens over ([`ThemeState::screen`]; a question's, the folders'
/// offer's): the start menu, the multiplayer home and the editor are laid
/// out by [`narrow_fit`], every other screen by [`compact_fit`], as is a
/// dialog over a screen that does not say its name.
pub(crate) fn dialog_fit(env: &Env, vp: ddi_actor::screen::VirtualScreen) -> ([f32; 2], f32) {
    match env.state.borrow().screen.as_str() {
        "start" | "multiplayer" | "editor" => narrow_fit(env, vp),
        _ => {
            let (size, zoom, _) = compact_fit(env, vp);
            (size, zoom)
        }
    }
}

/// `input` to a layout drawn at `zoom` (a phone upright): pointers' moves
/// and the wheel in the layout's pixels, so a list follows the finger one
/// for one (places stay the screen's: the list finds its own through the
/// actors).
pub(crate) fn in_layout(input: &Input, zoom: f32) -> Cow<'_, Input> {
    let k = 1.0 / zoom;
    match input {
        Input::Pointer {
            target,
            gesture,
            pos,
            kind,
        } if zoom != 1.0 => Cow::Owned(Input::Pointer {
            target: target.clone(),
            gesture: gesture.scaled(k),
            pos: *pos,
            kind: *kind,
        }),
        Input::Wheel {
            target,
            delta,
            pos,
            kind,
        } if zoom != 1.0 => Cow::Owned(Input::Wheel {
            target: target.clone(),
            delta: delta.map(|d| d * k),
            pos: *pos,
            kind: *kind,
        }),
        _ => Cow::Borrowed(input),
    }
}

/// The images every player's first screens draw, as they ask for them
/// ([`crate::Cx::texture`], [`crate::Cx::atlas_texture`]), for a shell to
/// load under its loader so the screens come whole (the web's `preload`):
/// the start menu's title and rain, the header's wordmark, the keycap and
/// controller hint atlases. Kept beside the screens that draw them: the
/// same looks, the same sides.
pub fn essential_images(env: &Env, vp: ddi_actor::screen::VirtualScreen) -> Vec<TextureSource> {
    let (size, zoom) = narrow_fit(env, vp);
    let mut v = Vec::new();
    if let Some(s) = env.look.image("TitleMenu.Title") {
        let width = env
            .metric("TitleMenu.TitleWidth", 520.0)
            .min(size[0] - 32.0);
        v.push(TextureSource::atlas(s, width));
    }
    if let Some(s) = env.look.image("TitleMenu.Background") {
        v.push(TextureSource::atlas(s, rain_side(env, size, zoom)));
    }
    if let Some(s) = env.look.image("Screen.Header") {
        v.push(TextureSource::drawn(s, wordmark_side(env, size[0])));
    }
    if let Some(s) = env.look.image("KeyHint") {
        v.push(TextureSource::atlas(s, keycaps_side(env, vp)));
    }
    v.push(TextureSource::atlas(
        controller_hints::SHEET,
        controllers_side(env, vp),
    ));
    v
}

/// The side the key caps' atlas is asked for at on a screen of `vp`: one
/// for every hint, whatever its own zoom, so that no screen waits for a
/// copy of its own. The look's covers a cap drawn twice as large as the
/// footer's (Calibration's card); the screens' layouts are drawn at most
/// at [`narrow_fit`]'s zoom.
fn keycaps_side(env: &Env, vp: ddi_actor::screen::VirtualScreen) -> f32 {
    let side = env.look.image_side("KeyHint", [0.0; 2]);
    side.map_or(1280.0, |s| s * narrow_fit(env, vp).1)
}

/// The side the controllers' art is asked for at by the hints on a screen
/// of `vp`: one for every hint, as [`keycaps_side`].
fn controllers_side(env: &Env, vp: ddi_actor::screen::VirtualScreen) -> f32 {
    controller_hints::sheet_side(controller_hints::LONGEST_CAP) * narrow_fit(env, vp).1
}

/// The side the rain's atlas is asked for at, the rain `size` big in a
/// layout drawn at `zoom`.
fn rain_side(env: &Env, size: [f32; 2], zoom: f32) -> f32 {
    let side = env.look.image_side("TitleMenu.Background", size);
    side.map_or(1024.0, |s| s * zoom)
}

/// Gives `rain` (the look's `TitleMenu.Background`, `size` big in a layout
/// drawn at `zoom`) its image.
fn rain_image(env: &Env, cx: &mut crate::Cx, rain: &mut Actor, size: [f32; 2], zoom: f32) {
    if let Some(source) = env.look.image("TitleMenu.Background") {
        let texture = cx.atlas_texture(source, rain_side(env, size, zoom));
        sprites_mut(rain, &mut |s| s.texture = texture);
    }
}

/// The start menu's outline rain (the look's `TitleMenu.Background`), for
/// every screen that shows it: the start menu and the credits' roll
/// (plan `credits`, 5.7). Its time is the shell's clock
/// ([`crate::Cx::clock`]), one for every screen, so the rain goes on from
/// one screen to the next where it was; under reduced motion it stands
/// at its start on both.
#[derive(Default)]
pub(crate) struct MenuRain {
    time: f64,
    animating: bool,
}

impl MenuRain {
    /// The rain over `size` in a layout drawn at `zoom`, named
    /// `MenuBackground`, where the look has it.
    pub(crate) fn actor(
        &mut self,
        env: &Env,
        cx: &mut crate::Cx,
        size: [f32; 2],
        zoom: f32,
    ) -> Option<Actor> {
        let mut background = env
            .look
            .component("TitleMenu.Background", &Spec::new(size, ""))?;
        background.name = "MenuBackground".into();
        rain_image(env, cx, &mut background, size, zoom);
        self.animating =
            env.look
                .animate_component("TitleMenu.Background", &mut background, size, self.time);
        Some(background)
    }

    /// Moves the rain in `root` to the clock's time.
    pub(crate) fn tick(&mut self, env: &Env, cx: &crate::Cx, root: &mut Actor, size: [f32; 2]) {
        if !env.reduced() {
            self.time = cx.clock();
        }
        if let Some(background) = crate::hit::find_mut(root, "MenuBackground") {
            self.animating =
                env.look
                    .animate_component("TitleMenu.Background", background, size, self.time);
        }
    }

    pub(crate) fn animating(&self, env: &Env) -> bool {
        self.animating && !env.reduced()
    }
}

/// A screen over song select leaves (`cancel`: backing out).
pub fn leave(env: &Env, cx: &mut crate::Cx, cancel: bool) {
    let mut st = env.state.borrow_mut();
    st.over = st.over.saturating_sub(1);
    drop(st);
    cx.close(cancel);
}

/// The edge of the screen a part comes in from and leaves to
/// ([`transitions`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Top,
    Bottom,
    Left,
    Right,
    /// Fades where it is.
    None,
    /// The shared bars (`header`, `footer` and what sits in them): from
    /// the top, or from the bottom, as `Top` and `Bottom`, but only where
    /// the bars come or go; from a screen with bars to another they stay
    /// put ([`crate::ui::BARS_ON`]).
    HeaderBar,
    FooterBar,
}

/// The screen's transitions, part by part (plan `theme`,
/// "Transitions"): each of `parts` (the name of a child of `root`, or of
/// `root` itself, and its edge) gets `On`, `Off` and `Cancel` commands that slide
/// it in from its edge over `Motion.Screen` seconds and out to it over
/// `Motion.Screen.Out`, fading with it, by `Motion.Slide.X` or
/// `Motion.Slide.Y` virtual pixels; the parts at the top and bottom edges
/// come first, the rest `Motion.Stagger` later. Reduced motion keeps the
/// fades alone. The root itself gets no command: what is not listed
/// (the ground) stays as it is. The bars' parts ([`Edge::HeaderBar`],
/// [`Edge::FooterBar`]) get theirs as [`crate::ui::BARS_ON`],
/// [`crate::ui::BARS_OFF`] and [`crate::ui::BARS_CANCEL`], played by the
/// UI where the bars come or go, and [`crate::ui::BARS_STAY`] (shown at
/// once) where they stay.
pub fn transitions(root: &mut Actor, env: &Env, parts: &[(&str, Edge)]) {
    let t_in = env.metric("Motion.Screen", 0.2);
    let t_out = env.metric("Motion.Screen.Out", 0.15);
    let dx = env.metric("Motion.Slide.X", 120.0);
    let dy = env.metric("Motion.Slide.Y", 56.0);
    let stagger = env.metric("Motion.Stagger", 0.05);
    let reduced = env.reduced();
    for (name, edge) in parts {
        // The root or one of its children (not a part of a part: a
        // header's Back moves with the header).
        let part = if root.name == *name {
            Some(&mut *root)
        } else {
            root.children_mut().iter_mut().find(|c| c.name == *name)
        };
        let Some(part) = part else {
            continue;
        };
        let (axis, d) = match edge {
            Edge::Top | Edge::HeaderBar => ("addy", -dy),
            Edge::Bottom | Edge::FooterBar => ("addy", dy),
            Edge::Left => ("addx", -dx),
            Edge::Right => ("addx", dx),
            Edge::None => ("addx", 0.0),
        };
        let delay = match edge {
            Edge::Top | Edge::Bottom | Edge::HeaderBar | Edge::FooterBar => 0.0,
            _ => stagger,
        };
        let wait = if delay > 0.0 {
            format!("sleep,{delay};")
        } else {
            String::new()
        };
        // Out, a part goes back to its place unseen (`sleep,0`), so that
        // the next `On` (uncovered) slides it in from the same edge.
        let (on, off) = if reduced || d == 0.0 {
            (
                format!("diffusealpha,0;{wait}linear,{t_in};diffusealpha,1"),
                format!("finishtweening;linear,{t_out};diffusealpha,0"),
            )
        } else {
            (
                format!(
                    "diffusealpha,0;{axis},{d};{wait}decelerate,{t_in};diffusealpha,1;{axis},{}",
                    -d
                ),
                format!(
                    "finishtweening;accelerate,{t_out};diffusealpha,0;{axis},{d};sleep,0;{axis},{}",
                    -d
                ),
            )
        };
        if matches!(edge, Edge::HeaderBar | Edge::FooterBar) {
            use crate::ui::{BARS_CANCEL, BARS_OFF, BARS_ON, BARS_STAY};
            look::command_of(part, BARS_ON, &on);
            look::command_of(part, BARS_OFF, &off);
            look::command_of(part, BARS_CANCEL, &off);
            look::command_of(part, BARS_STAY, "finishtweening;diffusealpha,1");
            for name in ["On", "Off", "Cancel"] {
                part.remove_command(name);
            }
        } else {
            look::command_of(part, "On", &on);
            look::command_of(part, "Off", &off);
            look::command_of(part, "Cancel", &off);
        }
    }
}

/// The screen's transitions as one: the root fades, and slides a little
/// unless motion is reduced (the chart editor's; the menus move part by
/// part, [`transitions`]).
pub fn transitions_whole(root: &mut Actor, env: &Env) {
    let t_in = env.metric("Motion.Screen", 0.2);
    let t_out = env.metric("Motion.Screen.Out", 0.15);
    let (on, off) = if env.reduced() {
        (
            format!("diffusealpha,0;linear,{t_in};diffusealpha,1"),
            format!("linear,{t_out};diffusealpha,0"),
        )
    } else {
        (
            format!("diffusealpha,0;addx,24;decelerate,{t_in};diffusealpha,1;addx,-24"),
            format!("accelerate,{t_out};diffusealpha,0;addx,24;sleep,0;addx,-24"),
        )
    };
    look::command_of(root, "On", &on);
    look::command_of(root, "Off", &off);
    look::command_of(root, "Cancel", &off);
}

/// `fresh` takes the place of `old`, a part built again (its rows, its
/// hints changed): only what is inside changes, so a part in motion (the
/// screen coming in or leaving) keeps its place and its tweens.
pub(crate) fn refill(old: &mut Actor, fresh: Actor) {
    old.kind = fresh.kind;
}

/// A screen laid out again (a new size, the chrome's room taken at the
/// top): `fresh` took the old root's place, which had `left` seconds of
/// tweens to go. A screen still coming in goes on coming in, from as far
/// as it had come; otherwise its first frame shows the new tree as it is.
pub(crate) fn relaid(fresh: &mut Actor, left: f32, cx: &crate::Cx) {
    let mut problems = ddi_actor::Problems::default();
    if cx.holding() {
        hold_entrances(fresh);
        // The bars' held entrance keeps them unseen until the reveal
        // (otherwise they stand as they are, as the bars do).
        fresh.play(crate::ui::BARS_ON, &mut problems);
    }
    fresh.play("On", &mut problems);
    let total = fresh.tween_time_left();
    // Longer tweens than an entrance (a backdrop fading, rows gliding)
    // are not one: a screen at rest stands as it is. A screen whose
    // entrance is still playing goes on coming in even beside such a
    // tween (song select's backdrop outlasts its parts' entrance): from
    // as far as it had come where that can be told, else from its start.
    if left <= 0.0 || (left > total && !cx.entering()) {
        finish_all(fresh);
    } else {
        fresh.update(
            (total - left).max(0.0),
            &ddi_actor::Clocks::default(),
            &mut problems,
        );
    }
}

/// A list's or a grid's scroll moved just enough that the span from `top`
/// to `bottom` shows in `room`, then held between 0 and `max`.
pub(crate) fn scroll_showing(scroll: f32, top: f32, bottom: f32, room: f32, max: f32) -> f32 {
    let mut s = scroll;
    if top < s {
        s = top;
    }
    if bottom > s + room {
        s = bottom - room;
    }
    s.clamp(0.0, max)
}

/// Every tween under `a` played to its end, its own and its children's
/// (a frame's `finish_tweening` is its own alone).
pub(crate) fn finish_all(a: &mut Actor) {
    a.finish_tweening();
    for c in a.children_mut().iter_mut() {
        finish_all(c);
    }
}

/// Keeps the entrances under `a` for the web's loader to fade
/// (`Ui::hold_entrances`, `Ui::reveal`): a part with an `On` and an
/// `Off` ([`transitions`]) gets its `On` as its `RevealMessage` and an
/// `On` that keeps it unseen; its children move with it. An empty `On`
/// (a title standing in place) and a part already held are left alone.
pub(crate) fn hold_entrances(a: &mut Actor) {
    let reveal = crate::message::Message::new("Reveal").command();
    if a.has_command(&reveal) {
        return;
    }
    // A bar's entrance is its `BarsOn` (`transitions`).
    let on_name = if a.has_command(crate::ui::BARS_OFF) {
        crate::ui::BARS_ON
    } else {
        "On"
    };
    let part = (a.has_command("Off") || a.has_command(crate::ui::BARS_OFF))
        && a.command(on_name).is_some_and(|c| !c.is_empty());
    if part {
        let on = a.command(on_name).map(<[Call]>::to_vec).unwrap_or_default();
        a.set_command(&reveal, on);
        a.set_command(on_name, parse("diffusealpha,0").unwrap_or_default());
        return;
    }
    for child in a.children_mut() {
        hold_entrances(child);
    }
}

/// Gives the parts under `a` their `On` back after the reveal
/// (`reveal`: the reveal's command).
pub(crate) fn unhold_entrances(a: &mut Actor, reveal: &str) {
    if let Some(on) = a.command(reveal).map(<[Call]>::to_vec) {
        let on_name = if a.has_command(crate::ui::BARS_OFF) {
            crate::ui::BARS_ON
        } else {
            "On"
        };
        a.set_command(on_name, on);
        a.remove_command(reveal);
        return;
    }
    for child in a.children_mut() {
        unhold_entrances(child, reveal);
    }
}

/// A visible route to the same contextual actions as a controller's West button.
pub(crate) fn more_button(env: &Env, centre: [f32; 2]) -> Actor {
    let label = ddi_l10n::msg::common::more();
    // As wide as its label needs, 64 at least (its place is its center).
    let w = (look::mono_width(&label, 15.0) + 24.0).max(64.0);
    env.component(
        "Button",
        "Button",
        &Spec::new([w, 40.0], label.as_str()),
        "More",
        centre,
    )
}

pub(crate) fn action_menu(
    env: &Env,
    title: &str,
    items: Vec<(String, String)>,
    message: &'static str,
    cx: &mut crate::Cx,
) {
    cx.overlay(
        dialog::ActionsDialog::new(env.clone(), title, items, pick(message)),
        true,
    );
}

/// A menu's pick broadcast as `message`, its `Action` the item's.
pub(crate) fn pick(message: &'static str) -> dialog::PickFn {
    std::rc::Rc::new(move |id, cx| {
        cx.broadcast(
            crate::Message::new(message).with("Action", crate::message::Param::Str(id.into())),
        )
    })
}

pub(crate) fn menu_pick<'a>(m: &'a crate::Message, name: &str) -> Option<&'a str> {
    if m.name != name {
        return None;
    }
    m.str("Action")
}

/// A wheel's step through a list: one row on where it turns down, one
/// back otherwise.
pub(crate) fn wheel_step(delta: [f32; 2]) -> i32 {
    if delta[1] > 0.0 { 1 } else { -1 }
}

/// A step through a list: Up and Down, or a wheel turned up or down.
pub(crate) fn scroll_step(input: &crate::Input) -> Option<i32> {
    use crate::nav::MenuAction;
    match input {
        crate::Input::Menu {
            action: MenuAction::Up,
            ..
        } => Some(-1),
        crate::Input::Menu {
            action: MenuAction::Down,
            ..
        } => Some(1),
        crate::Input::Wheel { delta, .. } if delta[1] != 0.0 => Some(wheel_step(*delta)),
        _ => None,
    }
}

/// Scrolls a window of `len` rows showing `fit` from `first` by `by`.
pub(crate) fn scrolled(first: usize, by: i32, len: usize, fit: usize) -> usize {
    let max = len.saturating_sub(fit);
    (first as i64 + i64::from(by)).clamp(0, max as i64) as usize
}

/// Builds `screen` again in `root`, the focus kept where it still is one
/// of its controls, else moved to `fallback` (a role gone, a row gone).
pub(crate) fn rebuild_keeping_focus(
    screen: &mut impl crate::Screen,
    root: &mut Actor,
    cx: &mut crate::Cx,
    fallback: &str,
) {
    let focused = cx.focused().map(str::to_string);
    *root = screen.build(cx);
    let kept = focused
        .filter(|f| screen.focusables().iter().any(|n| n.name == *f))
        .unwrap_or_else(|| {
            cx.focus(fallback);
            fallback.into()
        });
    restore_focus(root, Some(&kept));
}

/// Rebuilding a dialog keeps its focus name but replaces the actor carrying
/// the focus appearance. Restore that appearance without moving focus.
pub(crate) fn restore_focus(root: &mut Actor, name: Option<&str>) {
    if let Some(actor) = name.and_then(|name| crate::hit::find_mut(root, name)) {
        actor.play("GainFocus", &mut ddi_actor::Problems::default());
        actor.finish_tweening();
    }
}
