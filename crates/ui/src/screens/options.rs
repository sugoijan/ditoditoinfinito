//! Settings (`docs/plans/theme.md`, drawn in layout A; called Options
//! before round ST1, whose name its code keeps): a home first
//! (`docs/plans/ui-levels.md`, section 21; [`home`]), a tile a section and
//! a find field, then a section's settings as cards (round ST2, section
//! 22; [`cards`]):
//!
//! - **Left**: the sections (`Options.Section`); on a compact screen a
//!   strip of tabs across the top (`StyleTab`).
//! - **Middle**: the section's groups as bands, each setting a card: its
//!   name, its current choice in words and a picture of it where it has
//!   one. The cards scroll (keys keep the focused one in view; a wheel or
//!   a drag move them). Held upright on a phone the bands fold, one open.
//! - **Below** (beside them on a phone held sideways): what the focused
//!   setting does (`Options.Description`).
//! - **Keys**: the arrows (W A S D) move between the cards by where they
//!   are, across bands; minus and plus (the number pad's, a controller's
//!   triggers) step the focused card's value without opening it; Enter (a
//!   confirm, a tap) opens it: its chooser, a chooser of its choices in
//!   words, a switch flipped in place, a button pressed; Tab and the
//!   shoulders change section; Back returns to the home, on that
//!   section's tile; the home's Back leaves. Changes are saved as they
//!   are made (the shell's [`OptionsShell`], or the sample's
//!   [`ChangeFn`]).
//! - **Preview**: P (or the Preview link, or a phone's Preview button)
//!   shows the field preview with every setting applied over the whole
//!   area between the header and the footer; Left and Right (P, Shift+P)
//!   change the layout it shows, Back closes it. The shell draws the demo
//!   into the texture [`FIELD_PREVIEW`], told where by
//!   [`UiRequest::FieldPreview`], only while it is open.

use ddi_engine::MenuInput as HintAction;
use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::{Actor, Kind, Sprite};
use ddi_l10n::msg::{common, options as m};

use super::data::{OptionDef, OptionKind, OptionSection, OptionsData};
use super::{Env, frame, ground, header, left, right};
use crate::gesture::Gesture;
use crate::hit;
use crate::look::{self, Spec, call, quad, quad_at};
use crate::message::Message;
use crate::nav::{Focusable, MenuAction};
use crate::request::UiRequest;
use crate::screen::{Cx, Handled, Input, Screen};
use crate::state::settings::Level;
use crate::widgets::{part, set_text};

#[path = "options_home.rs"]
mod home;
pub use home::{forget_last_section, last_section};

#[path = "options_cards.rs"]
pub(crate) mod cards;
/// Settings' pictures drawn ahead (round PL).
#[path = "options_ahead.rs"]
pub mod ahead;
/// Show advanced settings' picture: Gameplay's cards at each level.
#[path = "options_level_picture.rs"]
pub(crate) mod level_picture;
#[path = "options_pad_light.rs"]
mod pad_light;

/// The texture the shell draws the field's preview into.
pub const FIELD_PREVIEW: &str = "field-preview";

/// Broadcast by the shell when it put new rows in the [`OptionsFeed`].
pub const OPTIONS_CHANGED: &str = "Options.Changed";
/// Broadcast as a card's lists and actions' tile is picked (round ST5):
/// the row's `id` and its `button` to press.
pub const THINGS_PRESS: &str = "Options.ThingsPress";
/// Timing's Calibrate row, which the footer's link presses too.
pub const CALIBRATE: &str = "calibrate";
/// More's item showing the other level (`docs/plans/ui-levels.md`).
pub const LEVEL_ITEM: &str = "Level.Other";
/// The Preview link, button and More item: the field preview over the
/// whole area (round ST2).
pub const PREVIEW_ITEM: &str = "Link.Preview";

/// Told each change: the section's name and the option as it is now (the
/// developer routes' sample).
pub type ChangeFn = Rc<dyn Fn(&str, &OptionDef)>;

/// What a card shows of row `id`'s current choice, made from the rows of
/// `sections` (those shown); `None` where it has no chooser (the shell's,
/// `options_shell::pictures`).
pub type PicturesFn = Rc<dyn Fn(&str, &[OptionSection]) -> Option<CardPicture>>;

/// A card's picture of its current choice.
pub enum CardPicture {
    /// Its chooser's tile and the chooser's picture at its natural size.
    Tile(super::chooser::Tile, [f32; 2]),
    /// An On/Off row's drawing, its side `on` (round ST4).
    Switch {
        art: super::options_cards_art::SwitchArt,
        on: bool,
    },
    /// A lane's binding card (round PX-E): a still of the layout's
    /// receptors (`natural` big, shared by its lanes' cards as `source`),
    /// the lane's cut of it (`crop`, as a sprite's `[u0, v0, u1, v1]`),
    /// and the keys or controls that play it.
    Lane {
        picture: super::chooser::Picture,
        natural: [f32; 2],
        source: String,
        crop: [f32; 4],
        caps: Vec<crate::keycaps::Keycap>,
    },
    /// A controller's Start or Back card (round LR): a drawing of what the
    /// control does (`super::options_cards_art::menu_control`) and the
    /// control bound to it, as a lane's card shows its controls.
    Control {
        draw: super::chooser::DrawFn,
        caps: Vec<crate::keycaps::Keycap>,
    },
    /// A dial's picture of `value`, at its natural size (round ST4).
    Dial {
        picture: super::dial::DialPicture,
        value: usize,
        natural: [f32; 2],
    },
    /// A brand's mark (round TL, `super::options_cards_art::mark`), or a
    /// card of one action's own drawing (round DA, Experimental settings'
    /// flask): drawn whole at the picture's size, never faded, struck or
    /// tinted with the card's state.
    Mark(super::chooser::DrawFn),
}

/// What the screen asks of its shell.
#[derive(Clone, Debug, PartialEq)]
pub enum OptionsCall {
    /// A row's value changed.
    Change { id: String, index: usize },
    /// A row's button pressed (in the gesture).
    Action { id: String, button: usize },
    /// Back: leave the options.
    Leave,
    /// Open row `id`'s chooser (`super::chooser`) where Options shows it:
    /// its pictures, or its choices as tiles of words where it has none.
    Choose {
        id: String,
        area: super::chooser::ChooserArea,
    },
    /// The rows as the find field looks for them (`OptionsData::index`),
    /// with the rows as they are now.
    Index,
    /// Advanced row `id`, found at Basic, shown for the rest of the visit
    /// and focused in its home (`OptionsModel::reveal`).
    Reveal { id: String },
    /// Each frame while This room shows (round ST3): the rows again where
    /// the room changed, a refusal or a trip through Twitch it asks for.
    Tick,
}

/// Carries a call out, in the input's handler; the rows as they are now,
/// when they changed.
pub type OptionsShell = Rc<dyn Fn(OptionsCall, &mut Cx) -> Option<OptionsData>>;

/// New rows from the shell outside a call (an export finished, a
/// controller connected), with [`OPTIONS_CHANGED`] broadcast.
pub type OptionsFeed = Rc<RefCell<Option<OptionsData>>>;

#[cfg(test)]
thread_local! {
    /// How many times the screen took new rows ([`OptionsScreen::set_data`])
    /// on this thread, for the tests that count them.
    pub(crate) static DATA_SET: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Room over a section's first heading.
const FIRST_HEADING_ROOM: f32 = 10.0;
/// The rail's sections: their pitch where they fit at it (twelve did at
/// 1280×720), else closer, down to [`RAIL_PITCH_MIN`]; more than fit at
/// that scroll, the chosen one kept in view ([`OptionsScreen::rail`]).
const RAIL_PITCH: f32 = 48.0;
const RAIL_PITCH_MIN: f32 = 40.0;
const RAIL_GAP: f32 = 4.0;
/// How long Options is up before the choosers' renderers are made ahead
/// (seconds).
const WARM_AFTER: f64 = 1.0;
/// The preview's title row over its picture.
const PREVIEW_TITLE: f32 = 52.0;

/// Where Settings' rows begin from the screen's top: under the header,
/// and on a compact screen under the sections' strip, which begins at
/// [`COMPACT_STRIP_TOP`].
const ROWS_TOP: f32 = 88.0;
const COMPACT_ROWS_TOP: f32 = 92.0;
const COMPACT_STRIP_TOP: f32 = 50.0;
/// How long after a key a hover is not taken as the pointer's (seconds).
const HOVER_AFTER_KEY: f64 = 0.5;

/// What Settings shows: its home, or a section's cards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Home,
    Section,
}

/// Where things go, in the screen's own pixels ([`OptionsScreen::fit`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Places {
    /// The layout's size and the zoom from it to the virtual screen.
    screen: [f32; 2],
    zoom: f32,
    compact: bool,
    /// The sections' rail (full) or tab strip (compact), `[x, y, w, h]`.
    sections: [f32; 4],
    /// The cards' area.
    rows: [f32; 4],
    /// What the focused setting does.
    desc: [f32; 4],
    /// The area the preview takes when open (between the header and the
    /// footer).
    preview: [f32; 4],
}

/// What is over a section's cards, whose keys the footer shows (round
/// ST4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Over {
    Cards,
    Chooser,
    Dial,
}

pub struct OptionsScreen {
    /// The header's wordmark's clock.
    live: super::Live,
    env: Env,
    data: OptionsData,
    section: usize,
    focus: usize,
    places: Places,
    /// The description panel's height for a width ([`Self::desc_height`]),
    /// kept until the data changes: the screen is placed every frame.
    desc_cache: std::cell::Cell<Option<(f32, f32)>>,
    /// Whether the tree holds the experimental settings' flask, which the
    /// frame moves on the clock (`super::options_flask::tick`): set as a
    /// card's picture draws it, cleared with each new tree.
    flask: std::cell::Cell<bool>,
    /// How far the cards are scrolled, and the tab strip.
    scroll: f32,
    /// The slider a pointer drags (pressed on its track).
    sliding: Option<usize>,
    tabs_scroll: f32,
    /// The strip follows the chosen tab (not while moved by hand).
    tabs_follow: bool,
    /// How far the full layout's rail is scrolled, where its sections do
    /// not fit it, and whether it follows the chosen one (not while moved
    /// by hand).
    rail_scroll: f32,
    rail_follow: bool,
    changed: Option<ChangeFn>,
    shell: Option<OptionsShell>,
    feed: Option<OptionsFeed>,
    /// What the cards show of a choice (the shell's).
    pictures: Option<PicturesFn>,
    /// The cards' pictures and stills ([`cards`]).
    pics: cards::Pictures,
    /// The stills to be asked for again at the next update (new pictures,
    /// a chooser closed over the cards).
    pics_dirty: bool,
    /// A chooser covered the screen at the last update.
    covered: bool,
    /// What the footer's keys were last made for (round ST4).
    footer_for: Over,
    /// The field preview over the whole area (the Preview key).
    preview_open: bool,
    /// When a key or a controller last moved the focus: a hover that
    /// comes just after (the cards built again under a pointer at rest)
    /// does not take it.
    keyed_at: f64,
    /// The preview's place last told the shell.
    told: Option<Option<[f32; 4]>>,
    texture: u32,
    /// When Options was first up, and whether the choosers' renderers
    /// were asked for ahead.
    shown_at: Option<f64>,
    warmed: bool,
    /// Where a chooser goes, kept current for the one open.
    chooser_place: super::chooser::ChooserArea,
    /// The home or a section ([`home`]).
    view: View,
    /// The home's state: its focused tile, its find field and results.
    home: home::Home,
    /// Opened from a room on This room (round ST3): Back there returns to
    /// the room.
    from_room: bool,
    /// The controllers whose band is lit, by id (round PB, [`pad_light`]).
    lit: Vec<String>,
}

impl OptionsScreen {
    pub fn new(env: Env, data: OptionsData, changed: Option<ChangeFn>) -> OptionsScreen {
        let env_for_home = env.clone();
        OptionsScreen {
            live: Default::default(),
            env,
            data,
            section: 0,
            focus: 0,
            places: Places::default(),
            desc_cache: std::cell::Cell::new(None),
            flask: std::cell::Cell::new(false),
            scroll: 0.0,
            sliding: None,
            tabs_scroll: 0.0,
            tabs_follow: true,
            rail_scroll: 0.0,
            rail_follow: true,
            changed,
            shell: None,
            feed: None,
            pictures: None,
            pics: Default::default(),
            pics_dirty: true,
            covered: false,
            footer_for: Over::Cards,
            preview_open: false,
            keyed_at: f64::NEG_INFINITY,
            told: None,
            texture: ddi_actor::UNTEXTURED,
            shown_at: None,
            warmed: false,
            chooser_place: Default::default(),
            view: View::Home,
            home: home::Home::new(&env_for_home),
            from_room: false,
            lit: Vec::new(),
        }
        .on_last_section()
    }

    /// On the player's settings: calls go to `shell`, new rows come
    /// through `feed`.
    pub fn with_shell(mut self, shell: OptionsShell, feed: OptionsFeed) -> OptionsScreen {
        self.shell = Some(shell);
        self.feed = Some(feed);
        self
    }

    /// What the cards show of each choice (`options_shell::pictures`).
    pub fn with_pictures(mut self, pictures: PicturesFn) -> OptionsScreen {
        self.pictures = Some(pictures);
        self.make_pictures();
        self
    }

    /// Restore the caller's view after a route detour: the row where it
    /// shows now (a position saved before the sections were regrouped,
    /// `super::options_tree`, finds its row in its new section), else the
    /// first row of its section, or of the section that took its rows,
    /// else the first section's. The scroll is kept only in the same
    /// section; elsewhere the focused row is scrolled into view.
    pub fn with_position(mut self, position: Option<(String, String, f32)>) -> Self {
        // The home, its tile of that section focused (a place saved there).
        if let Some((section, option, _)) = &position
            && option.is_empty()
        {
            self.view = View::Home;
            if let Some(i) = self.section_index(section) {
                self.home.tile = i;
            }
            return self;
        }
        if let Some((section, option, scroll)) = position {
            self.view = View::Section;
            let sections = &self.data.sections;
            let by_id = |id: &str| sections.iter().position(|s| s.id == id);
            let row_in = |i: usize| sections[i].options.iter().position(|o| o.id == option);
            // Elsewhere, its home: a second showing only where named.
            let home_in = |i: usize| {
                sections[i]
                    .options
                    .iter()
                    .position(|o| o.is_home(&option))
            };
            let named = by_id(&section)
                .or_else(|| super::options_tree::section_for(&section).and_then(by_id));
            let found = named
                .and_then(|i| row_in(i).map(|r| (i, r)))
                .or_else(|| (0..sections.len()).find_map(|i| home_in(i).map(|r| (i, r))));
            let (at, focus) = found.unwrap_or((named.unwrap_or(0), 0));
            let same = sections.get(at).is_some_and(|s| s.id == section);
            self.section = at;
            self.focus = focus;
            self.scroll = if same { scroll.max(0.0) } else { 0.0 };
            self.home.tile = at;
            home::remember(sections.get(at).map(|s| s.id.as_str()));
            self.make_pictures();
        }
        self
    }

    /// Opens on the section's cards rather than the home (the sample's
    /// developer routes, tests that drive cards): the first section, or
    /// the one last visited.
    pub fn in_section(mut self) -> Self {
        self.view = View::Section;
        self.section = self.home.tile.min(self.data.sections.len().saturating_sub(1));
        self.make_pictures();
        self
    }

    /// Opened from a room (round ST3): on This room's cards, Back there
    /// returning to the room. Where there is no This room (no room
    /// given), as it was.
    pub fn on_room(mut self) -> Self {
        let Some(i) = self.section_index(super::options_room::SECTION) else {
            return self;
        };
        self.view = View::Section;
        self.section = i;
        self.focus = 0;
        self.scroll = 0.0;
        self.home.tile = i;
        self.from_room = true;
        self.make_pictures();
        self
    }

    /// Back from the section shown leaves Settings (This room opened from
    /// the room) rather than returning to the home.
    fn back_leaves(&self) -> bool {
        self.from_room && self.on_room_section()
    }

    /// The section shown is This room.
    fn on_room_section(&self) -> bool {
        self.view == View::Section
            && self
                .data
                .sections
                .get(self.section)
                .is_some_and(|s| s.id == super::options_room::SECTION)
    }

    /// The section with id `id` (or the one that took its rows).
    fn section_index(&self, id: &str) -> Option<usize> {
        let sections = &self.data.sections;
        sections.iter().position(|s| s.id == id).or_else(|| {
            let to = super::options_tree::section_for(id)?;
            sections.iter().position(|s| s.id == to)
        })
    }

    fn options(&self) -> &[OptionDef] {
        self.data
            .sections
            .get(self.section)
            .map_or(&[], |s| &s.options)
    }

    fn selected_option(&self) -> Option<&OptionDef> {
        self.options().get(self.focus)
    }

    /// The layout's size for the virtual screen ([`super::compact_fit`]).
    fn place(&mut self, vp: ddi_actor::screen::VirtualScreen) {
        let (screen, zoom, compact) = super::compact_fit(&self.env, vp);
        let env = &self.env;
        let [w, h] = screen;
        self.places = if !compact {
            let m = env.metric("Margin", 32.0);
            let rows_x = env.metric("Options.Rows.X", 272.0);
            // What the focused setting does: its name and room for the
            // longest sentence, under the cards.
            let desc_w = w - rows_x - m;
            let desc_h = self.desc_height(desc_w);
            let bottom = h - env.metric("Footer.Height", 40.0);
            let desc_y = bottom - 12.0 - desc_h;
            let top = ROWS_TOP;
            Places {
                screen,
                zoom,
                compact,
                // Down to the footer: the description is beside it.
                sections: [
                    m,
                    top,
                    env.metric("Options.Rail.Width", 208.0),
                    bottom - 8.0 - top,
                ],
                rows: [rows_x, top, w - rows_x - m, desc_y - 16.0 - top],
                desc: [rows_x, desc_y, desc_w, desc_h],
                preview: [m, top, w - 2.0 * m, bottom - 8.0 - top],
            }
        } else {
            let m = 12.0;
            let top = COMPACT_ROWS_TOP;
            let strip = COMPACT_STRIP_TOP;
            let preview = [m, strip, w - 2.0 * m, h - m - strip];
            if w >= h {
                // Sideways: the cards down the whole height; beside them
                // what the focused setting does.
                let pw = env.metric("Options.Compact.Preview", 320.0).min(w * 0.38);
                let right = h - top - m;
                Places {
                    screen,
                    zoom,
                    compact,
                    sections: [m, strip, w - 2.0 * m, 36.0],
                    rows: [m, top, w - 3.0 * m - pw, right],
                    desc: [w - m - pw, top, pw, right],
                    preview,
                }
            } else {
                // Upright: the bands, then what the focused setting does.
                let desc_h = self.desc_height(w - 2.0 * m);
                let rows_h = h - top - desc_h - 2.0 * m;
                Places {
                    screen,
                    zoom,
                    compact,
                    sections: [m, strip, w - 2.0 * m, 36.0],
                    rows: [m, top, w - 2.0 * m, rows_h],
                    desc: [m, top + rows_h + m, w - 2.0 * m, desc_h],
                    preview,
                }
            }
        };
        self.place_home(screen, compact);
    }

    /// Where the preview's picture is in the open preview: under its title
    /// row, in the play's proportion where it shows the whole play.
    fn preview_picture(&self) -> [f32; 4] {
        let [x, y, w, h] = self.places.preview;
        let mut r = [x + 12.0, y + PREVIEW_TITLE, w - 24.0, h - PREVIEW_TITLE - 12.0];
        if self.data.preview_whole_play {
            let [sw, sh] = self.places.screen;
            let aspect = sw / sh.max(1.0);
            let width = r[2].min(r[3].max(1.0) * aspect);
            r[0] += (r[2] - width) / 2.0;
            r[2] = width;
            r[3] = width / aspect;
        }
        r
    }

    /// Settings' bars as the home and a section show them: on a phone the
    /// Back button, the title and Saved (`saved`: how much narrower than
    /// the screen it is at the most, and how far from the screen's right
    /// it ends); else the header and Saved.
    pub(super) fn bars(&self, cx: &mut Cx, saved: [f32; 2]) -> Vec<Actor> {
        let env = &self.env;
        let screen = self.places.screen;
        let mut out = Vec::new();
        if self.places.compact {
            out.push(super::back_button(env, [40.0, 40.0], [12.0 + 20.0, 24.0]));
            out.push(left(
                env.text("Title", &m::title(), 16.0, 700, "Text"),
                64.0,
                24.0,
            ));
            let mut n = env.text("Saved", "", 12.0, 400, "Muted");
            call(&mut n, "maxwidth", &[screen[0] - saved[0]]);
            ellipsize(&mut n);
            out.push(right(n, screen[0] - saved[1], 24.0));
        } else {
            let margin = env.metric("Margin", 32.0);
            out.push(header(env, cx, screen[0], &m::header()));
            let mut n = env.text("Saved", "", 13.0, 400, "Muted");
            call(&mut n, "maxwidth", &[screen[0] - 600.0]);
            out.push(right(n, screen[0] - margin - 80.0, 32.0));
        }
        out
    }

    fn build_tree(&mut self, cx: &mut Cx) -> Actor {
        self.flask.set(false);
        if self.view == View::Home {
            return self.build_home(cx);
        }
        let env = self.env.clone();
        let p = self.places;
        let screen = p.screen;
        let mut children = vec![ground(&env, screen)];
        children.push(self.sections_actor());
        children.push(self.cards_actor(cx));
        let [dx, dy, dw, dh] = p.desc;
        children.push(env.component(
            "Options.Description",
            "Panel",
            &Spec::new([dw, dh], ""),
            "Description",
            [dx, dy],
        ));
        // A phone's Saved leaves room for Preview beside More.
        children.extend(self.bars(cx, [300.0, 180.0]));
        if p.compact {
            // Preview, beside More: a phone has no P key.
            if self.data.preview_layout.is_some() {
                let label = m::hint_preview();
                let w = (look::mono_width(&label, 14.0) + 24.0).max(64.0);
                children.push(env.component(
                    "Button",
                    "Button",
                    &Spec::new([w, 40.0], label.as_str()),
                    PREVIEW_ITEM,
                    [screen[0] - 92.0 - w / 2.0, 28.0],
                ));
            }
        } else {
            children.push(self.section_footer(cx));
        }
        children.push(super::more_button(&env, [screen[0] - 44.0, 28.0]));
        if self.preview_open {
            children.push(self.preview_pane());
        }
        let mut root = Actor::new(Kind::Frame(children));
        // The header's row from above, the footer and the description
        // from below, the sections from the left (the compact layout's
        // strip from above), the cards from the right.
        {
            use super::Edge::{Bottom, FooterBar, HeaderBar, Left, Right, Top};
            super::transitions(
                &mut root,
                &env,
                &[
                    ("Header", HeaderBar),
                    ("Back", HeaderBar),
                    ("Title", HeaderBar),
                    ("Saved", HeaderBar),
                    ("More", HeaderBar),
                    (PREVIEW_ITEM, HeaderBar),
                    ("Footer", FooterBar),
                    ("Description", Bottom),
                    ("Sections", if p.compact { Top } else { Left }),
                    ("RowsClip", Right),
                ],
            );
        }
        if p.zoom != 1.0 {
            call(&mut root, "zoom", &[p.zoom]);
        }
        root
    }

    /// What is over the cards for the footer's keys.
    fn footer_kind(&self) -> Over {
        let st = self.env.state.borrow();
        match (&st.dial, &st.chooser) {
            (Some(_), _) => Over::Dial,
            (None, Some(_)) => Over::Chooser,
            _ => Over::Cards,
        }
    }

    /// A section's footer: its keys (the preview's while it is open, a
    /// chooser's or a dial's while one is up: round ST4), and its links.
    fn section_footer(&self, cx: &mut Cx) -> Actor {
        let over = self.footer_kind();
        if over != Over::Cards {
            return self.chooser_footer(over == Over::Dial, cx);
        }
        let env = &self.env;
        let screen = self.places.screen;
        let (option, change, open, preview, section, layout) = (
            m::hint_option(),
            m::hint_change(),
            m::hint_open(),
            m::hint_preview(),
            m::hint_section(),
            m::hint_layout(),
        );
        let (back, more, calibrate) = (common::back(), common::more(), common::calibrate());
        let mut links = vec![("Link.Back", back.as_str())];
        if self.can_calibrate() && !self.preview_open {
            links.push(("Link.Calibrate", calibrate.as_str()));
        }
        if self.data.preview_layout.is_some() && !self.preview_open {
            links.push((PREVIEW_ITEM, preview.as_str()));
        }
        // The labels live as long as this frame: leaked nowhere, borrowed.
        let (option, change, open, preview, section, layout, back_s) = (
            option.as_str(),
            change.as_str(),
            open.as_str(),
            preview.as_str(),
            section.as_str(),
            layout.as_str(),
            back.as_str(),
        );
        let keys: Vec<super::FooterHint> = if self.preview_open {
            vec![
                super::FooterHint { keys: &["←", "→"], label: layout, prefix: "", drop: 0 },
                super::FooterHint { keys: &["ESC"], label: back_s, prefix: "", drop: 0 },
            ]
        } else {
            vec![
                super::FooterHint { keys: &["↑", "↓", "←", "→"], label: option, prefix: "", drop: 0 },
                super::FooterHint { keys: &["−", "+"], label: change, prefix: "", drop: 2 },
                super::FooterHint { keys: &["ENTER"], label: open, prefix: "", drop: 0 },
                super::FooterHint { keys: &["P"], label: preview, prefix: "", drop: 3 },
                super::FooterHint { keys: &["TAB"], label: section, prefix: "", drop: 1 },
                super::FooterHint { keys: &["ESC"], label: back_s, prefix: "", drop: 0 },
            ]
        };
        let pad: Vec<(Vec<crate::keycaps::Keycap>, &str)> = if self.preview_open {
            vec![
                (cx.hints().actions(&[HintAction::Left, HintAction::Right]), layout),
                (cx.hints().actions(&[HintAction::Back]), back_s),
            ]
        } else {
            vec![
                (
                    cx.hints().actions(&[
                        HintAction::Up,
                        HintAction::Down,
                        HintAction::Left,
                        HintAction::Right,
                    ]),
                    option,
                ),
                (cx.hints().triggers(), change),
                (cx.hints().activate(), open),
                (cx.hints().actions(&[HintAction::Previous, HintAction::Next]), section),
                (cx.hints().actions(&[HintAction::More]), more.as_str()),
                (cx.hints().actions(&[HintAction::Back]), back_s),
            ]
        };
        super::footer_caps(env, screen, &keys, &pad, "", &links, cx)
    }

    /// The footer while a chooser (or a dial: `dial`) is up over the cards:
    /// its keys alone (round ST4); its links stay the cards'.
    fn chooser_footer(&self, dial: bool, cx: &mut Cx) -> Actor {
        let env = &self.env;
        let screen = self.places.screen;
        let (change, finer, choice, choose, done, back) = (
            m::hint_change(),
            m::hint_finer(),
            m::hint_choice(),
            m::hint_choose(),
            common::done(),
            common::back(),
        );
        let links = vec![("Link.Back", back.as_str())];
        let keys: Vec<super::FooterHint> = if dial {
            vec![
                super::FooterHint { keys: &["←", "→"], label: change.as_str(), prefix: "", drop: 0 },
                super::FooterHint { keys: &["−", "+"], label: finer.as_str(), prefix: "", drop: 1 },
                super::FooterHint { keys: &["ENTER"], label: done.as_str(), prefix: "", drop: 0 },
                super::FooterHint { keys: &["ESC"], label: back.as_str(), prefix: "", drop: 0 },
            ]
        } else {
            vec![
                super::FooterHint { keys: &["↑", "↓", "←", "→"], label: choice.as_str(), prefix: "", drop: 0 },
                super::FooterHint { keys: &["ENTER"], label: choose.as_str(), prefix: "", drop: 0 },
                super::FooterHint { keys: &["ESC"], label: back.as_str(), prefix: "", drop: 0 },
            ]
        };
        let pad: Vec<(Vec<crate::keycaps::Keycap>, &str)> = if dial {
            vec![
                (cx.hints().actions(&[HintAction::Left, HintAction::Right]), change.as_str()),
                (cx.hints().triggers(), finer.as_str()),
                (cx.hints().activate(), done.as_str()),
                (cx.hints().actions(&[HintAction::Back]), back.as_str()),
            ]
        } else {
            vec![
                (
                    cx.hints().actions(&[HintAction::Up, HintAction::Down, HintAction::Left, HintAction::Right]),
                    choice.as_str(),
                ),
                (cx.hints().activate(), choose.as_str()),
                (cx.hints().actions(&[HintAction::Back]), back.as_str()),
            ]
        };
        super::footer_caps(env, screen, &keys, &pad, "", &links, cx)
    }

    /// The field preview over the whole area: its title and layout with
    /// ◀ ▶, Close, the field below them as the shell draws it with every
    /// setting applied, and its line of tags.
    fn preview_pane(&self) -> Actor {
        let env = &self.env;
        let [x, y, w, h] = self.places.preview;
        let [sw, sh] = self.places.screen;
        let mut c = vec![quad_at(
            "PreviewPane.Dim",
            [sw, sh],
            [0.0, 0.0, 0.0, 0.55],
            [sw / 2.0, sh / 2.0],
        )];
        let mut ground = quad_at(
            "PreviewPane.Ground",
            [w - 2.0, h - 2.0],
            env.color("Ground"),
            [x + w / 2.0, y + h / 2.0],
        );
        call(&mut ground, "cornerradius", &[10.0]);
        c.push(ground);
        c.push(env.component("Dialog", "Panel", &Spec::new([w, h], ""), "PreviewPane.Panel", [x, y]));
        // The layout shown, with its arrows.
        let layout = self
            .data
            .preview_layout
            .as_ref()
            .map(|o| String::from(m::preview_layout(o.value())))
            .unwrap_or_else(|| m::hint_preview().into());
        // ◀ the layout ▶, its line of tags after them, Close at the end.
        let close = common::close();
        let cw = look::mono_width(&close, 14.0) + 28.0;
        let ty = y + PREVIEW_TITLE / 2.0 + 2.0;
        let tw = (look::mono_width(&layout, 18.0) + 4.0).min(w * 0.4);
        let mut title = env.text("PreviewPane.Title", &layout, 18.0, 700, "Text");
        look::ellipsized(&mut title, tw);
        c.push(left(title, x + 20.0 + 40.0, ty));
        let up = x + 20.0 + 40.0 + tw + 22.0;
        for (name, text, bx) in [
            ("PreviewPane.Down", "◀", x + 20.0 + 18.0),
            ("PreviewPane.Up", "▶", up),
        ] {
            let hit = quad("", [40.0, 40.0], [0.0, 0.0, 0.0, 0.004]);
            let arrow = env.text("", text, 16.0, 400, "Accent");
            let mut b = frame(name, vec![hit, arrow]);
            call(&mut b, "xy", &[bx, ty]);
            c.push(b);
        }
        c.push(super::dialog::button(
            env,
            "PreviewPane.Close",
            &close,
            [x + w - 20.0 - cw / 2.0, ty],
            cw,
            "Button",
        ));
        let tags_x = up + 30.0;
        let tags_room = x + w - 20.0 - cw - 16.0 - tags_x;
        if !self.data.preview.is_empty() && tags_room > 40.0 {
            let mut tags = env.text("PreviewPane.Tags", &self.data.preview, 12.0, 400, "Muted");
            look::ellipsized(&mut tags, tags_room);
            c.push(left(tags, tags_x, ty));
        }
        let [px, py, pw, ph] = self.preview_picture();
        let mut plate = quad_at(
            "PreviewPane.Plate",
            [pw, ph],
            env.color("Preview"),
            [px + pw / 2.0, py + ph / 2.0],
        );
        call(&mut plate, "cornerradius", &[8.0]);
        c.push(plate);
        // The field, drawn by the shell; nothing while it is not.
        let mut field = Actor::new(Kind::Sprite(Sprite::quad([pw, ph])));
        field.name = "Preview.Field".into();
        call(&mut field, "xy", &[px + pw / 2.0, py + ph / 2.0]);
        c.push(field);
        frame("PreviewPane", c)
    }

    /// The preview opened or closed: the tree built again, the shell told.
    fn set_preview(&mut self, open: bool, root: &mut Actor, cx: &mut Cx) {
        if self.preview_open == open || self.data.preview_layout.is_none() && open {
            return;
        }
        self.preview_open = open;
        *root = self.build_tree(cx);
        self.attach_texture(root, cx);
        self.refresh(root, cx);
        super::finish_all(root);
        cx.focus(if open { "PreviewPane" } else { "RowsClip" });
        self.told = None;
        self.publish();
    }

    /// The sections: a rail, or a strip of tabs scrolled to the chosen.
    fn sections_actor(&mut self) -> Actor {
        let env = self.env.clone();
        let [sx, sy, sw, sh] = self.places.sections;
        let mut items = Vec::new();
        if !self.places.compact {
            let (pitch, scroll) = self.rail();
            let ih = pitch - RAIL_GAP;
            for (i, s) in self.data.sections.iter().enumerate() {
                let mut a = env.component(
                    "Options.Section",
                    "List.Header",
                    &Spec::new([sw, ih], &s.name),
                    &format!("Section{i}"),
                    [0.0, i as f32 * pitch],
                );
                set_text(&mut a, "Title", &s.name);
                // The whole of it takes a tap, drawn plate or not.
                let hit = quad_at("Hit", [sw, ih], [0.0, 0.0, 0.0, 0.004], [sw / 2.0, ih / 2.0]);
                if let Kind::Frame(c) = &mut a.kind {
                    c.insert(0, hit);
                }
                crate::widgets::play(
                    &mut a,
                    if i == self.section {
                        "Select"
                    } else {
                        "Deselect"
                    },
                );
                a.finish_tweening();
                items.push(a);
            }
            let mut list = frame("SectionRail", items);
            call(&mut list, "y", &[-scroll]);
            let mut r = frame("Sections", vec![list]);
            // Room for the chosen one's ring; cut only where it scrolls.
            if scroll > 0.0 || self.rail_overflows() {
                r.clip = Some([-6.0, -6.0, sw + 6.0, sh + 6.0]);
            }
            call(&mut r, "xy", &[sx, sy]);
            return r;
        }
        let mut x = 0.0;
        let mut spans = Vec::new();
        for (i, s) in self.data.sections.iter().enumerate() {
            let mut a = look::component_or(
                &*env.look,
                "StyleTab",
                "Button",
                &Spec::new([0.0, sh - 4.0], &s.name),
            );
            let w = super::extent(&mut a, [look::mono_width(&s.name, 13.0) + 20.0, sh])[0];
            a.name = format!("Section{i}");
            call(&mut a, "xy", &[x + w / 2.0, sh / 2.0]);
            crate::widgets::play(
                &mut a,
                if i == self.section {
                    "Selected"
                } else {
                    "Available"
                },
            );
            a.finish_tweening();
            spans.push((x, w));
            items.push(a);
            x += w + 6.0;
        }
        // The chosen tab in the middle, where it can be (its neighbours
        // show, to be tapped next); a drag or a wheel moves the strip
        // until the next choice.
        if self.tabs_follow
            && let Some(&(tx, tw)) = spans.get(self.section)
        {
            self.tabs_scroll = tx + tw / 2.0 - sw / 2.0;
        }
        let total = (x - 6.0).max(0.0);
        self.tabs_scroll = self.tabs_scroll.clamp(0.0, (total - sw).max(0.0));
        let mut strip = frame("SectionStrip", items);
        call(&mut strip, "x", &[-self.tabs_scroll]);
        let mut clip = frame("Sections", vec![strip]);
        clip.clip = Some([0.0, 0.0, sw, sh]);
        call(&mut clip, "xy", &[sx, sy]);
        clip
    }

    /// The full rail's pitch and scroll: today's pitch where every
    /// section fits at it, else as close as they all fit, never closer
    /// than [`RAIL_PITCH_MIN`]; past that the rail scrolls, following the
    /// chosen section (keys, shoulders) until moved by hand (a wheel, a
    /// drag), within its ends.
    fn rail(&mut self) -> (f32, f32) {
        let pitch = self.rail_pitch();
        let n = self.data.sections.len() as f32;
        let sh = self.places.sections[3];
        let max = (n * pitch - RAIL_GAP - sh).max(0.0);
        self.rail_scroll = if self.rail_follow {
            let top = self.section as f32 * pitch;
            super::scroll_showing(self.rail_scroll, top, top + pitch - RAIL_GAP, sh, max)
        } else {
            self.rail_scroll.clamp(0.0, max)
        };
        (pitch, self.rail_scroll)
    }

    fn rail_pitch(&self) -> f32 {
        let n = self.data.sections.len().max(1) as f32;
        let sh = self.places.sections[3];
        if n * RAIL_PITCH - RAIL_GAP <= sh {
            RAIL_PITCH
        } else {
            ((sh + RAIL_GAP) / n).floor().max(RAIL_PITCH_MIN)
        }
    }

    /// The full rail's sections do not all fit it: it scrolls.
    fn rail_overflows(&self) -> bool {
        let n = self.data.sections.len() as f32;
        !self.places.compact && n * self.rail_pitch() - RAIL_GAP > self.places.sections[3]
    }

    /// The rail moved by hand by `dy`, where it scrolls.
    fn scroll_rail(&mut self, dy: f32, root: &mut Actor) {
        if !self.rail_overflows() {
            return;
        }
        self.rail_scroll += dy;
        self.rail_follow = false;
        let fresh = self.sections_actor();
        if let Some(r) = hit::find_mut(root, "Sections") {
            super::refill(r, fresh);
        }
    }

    /// A section focused in a rail that scrolls (keys moving through
    /// it) scrolled into view; the chosen one stays as it is.
    fn show_rail_item(&mut self, name: &str, root: &mut Actor) {
        let Some(i) = name.strip_prefix("Section").and_then(|n| n.parse::<usize>().ok()) else {
            return;
        };
        if !self.rail_overflows() {
            return;
        }
        let pitch = self.rail_pitch();
        let sh = self.places.sections[3];
        let (top, bottom) = (i as f32 * pitch, i as f32 * pitch + pitch - RAIL_GAP);
        let dy = if top < self.rail_scroll {
            top - self.rail_scroll
        } else if bottom > self.rail_scroll + sh {
            bottom - self.rail_scroll - sh
        } else {
            0.0
        };
        if dy != 0.0 {
            self.scroll_rail(dy, root);
        }
    }


    /// Row `o` opens a chooser of pictures (`super::chooser`): where the
    /// screen has a shell to open it.
    fn has_chooser(&self, o: &OptionDef) -> bool {
        self.shell.is_some() && self.data.choosers.contains(&o.id)
    }

    /// Where a chooser goes: the whole area between the header and the
    /// footer (on a compact screen, which has none, from the sections'
    /// strip down).
    fn chooser_area(&self) -> super::chooser::Area {
        let p = self.places;
        Self::chooser_area_on(&self.env, p.screen, p.zoom, p.compact)
    }

    /// [`Self::chooser_area`] on a `screen` (of `zoom`, `compact` or not)
    /// Settings is laid out on, from the same metrics as [`Self::place`]
    /// and nothing it measures (`options::ahead`'s list, which lays out
    /// no screen).
    pub(super) fn chooser_area_on(env: &Env, screen: [f32; 2], zoom: f32, compact: bool) -> super::chooser::Area {
        let [w, h] = screen;
        let upright = compact && w < h;
        let panel = if compact {
            // Over the sections' strip too: a phone has little height.
            let m = 12.0;
            let top = COMPACT_STRIP_TOP.min(COMPACT_ROWS_TOP);
            [m, top, w - 2.0 * m, h - m - top]
        } else {
            let m = env.metric("Margin", 32.0);
            let bottom = h - env.metric("Footer.Height", 40.0) - 8.0;
            [m, ROWS_TOP, w - 2.0 * m, bottom - ROWS_TOP]
        };
        super::chooser::Area {
            screen,
            zoom,
            panel,
            upright,
        }
    }

    /// Opens row `i`'s chooser (of pictures, or its choices in words) with
    /// the shell: whether it did.
    fn open_chooser(&mut self, i: usize, cx: &mut Cx) -> bool {
        let Some(o) = self.options().get(i) else {
            return false;
        };
        if self.shell.is_none() {
            return false;
        }
        let id = o.id.clone();
        self.chooser_place.0.set(self.chooser_area());
        let area = self.chooser_place.clone();
        if let Some(s) = self.shell.clone() {
            s(OptionsCall::Choose { id, area }, cx);
        }
        true
    }

    /// Opens card `i`'s lists and actions (a card of buttons: round ST5,
    /// "Things") in the chooser's frame over Settings: the thing named, its
    /// state and what it does, a tile an action; a pick closes it and
    /// presses that button as the card's own would (in the same press:
    /// [`THINGS_PRESS`]), its question, dialog or page as before. Whether
    /// it opened.
    fn open_things(&mut self, i: usize, cx: &mut Cx) -> bool {
        let Some(o) = self.options().get(i) else {
            return false;
        };
        if self.shell.is_none() {
            return false;
        }
        let Some(spec) = super::options_things::spec(o) else {
            return false;
        };
        self.chooser_place.0.set(self.chooser_area());
        let area = self.chooser_place.clone();
        let pick: super::chooser::ChoosePick = Rc::new(|id: &str, button: usize, cx: &mut Cx| {
            // Closed first, so that what the button opens comes over
            // Settings, not over the chooser that goes.
            cx.close(false);
            cx.broadcast(
                Message::new(THINGS_PRESS)
                    .with("id", crate::message::Param::Str(id.to_string()))
                    .with("button", crate::message::Param::Int(button as i64)),
            );
        });
        let host = super::chooser::Host {
            pick,
            respec: Rc::new(|| None),
            sound: None,
            clock: None,
        };
        let lit = o.index;
        cx.overlay(
            super::chooser::ChooserDialog::new(self.env.clone(), spec, area.0.get(), host)
                .focusing(lit)
                .following(area),
            true,
        );
        true
    }

    /// Card `i` opened (Enter, a confirm, a tap): its button pressed (the
    /// one lit), its chooser of pictures, a switch without one flipped in
    /// place, any other row's choices as a chooser of words; with no shell
    /// to open one, its next value.
    fn open_card(&mut self, i: usize, root: &mut Actor, cx: &mut Cx) {
        let Some(o) = self.options().get(i) else {
            return;
        };
        // Unavailable, or read and not changed here (a room's rule the
        // player may not change).
        if cards::unavailable(o) || o.locked {
            return;
        }
        if let OptionKind::Actions(_) = o.kind {
            // Its lists and actions, opened from the card the one way
            // every card opens (round ST5); without a shell to open one,
            // the lit button pressed.
            let b = o.index;
            if !self.open_things(i, cx) {
                self.press(i, b, root, cx);
            }
            return;
        }
        let chooser = self.has_chooser(o);
        let switch = cards::is_switch(o);
        if !chooser && switch {
            self.change_by(1, true, root, cx);
            return;
        }
        if !self.open_chooser(i, cx) {
            self.change_by(1, true, root, cx);
        }
    }

    /// Scrolls the cards so the focused one shows (with its band's
    /// heading on its band's first line).
    fn reveal(&mut self) {
        let grid = self.grid();
        let h = self.places.rows[3];
        let max = (grid.height - h).max(0.0);
        if let Some(p) = grid.places.get(self.focus).copied().flatten() {
            let first_line = grid
                .bands
                .get(p.band)
                .and_then(|b| b.rows.iter().find_map(|&r| grid.places[r]))
                .is_some_and(|q| q.line == p.line);
            let above = if first_line {
                let head = grid
                    .heads
                    .iter()
                    .filter(|(b, _, _)| *b == p.band)
                    .map(|(_, at, _)| at[1])
                    .chain(grid.folds.iter().filter(|(b, _)| *b == p.band).map(|(_, y)| *y))
                    .chain(grid.leads.iter().filter(|(b, _, _)| *b == p.band).map(|(_, y, _)| *y))
                    .fold(p.at[1], f32::min);
                p.at[1] - head
            } else {
                0.0
            };
            let top = if self.focus == 0 { 0.0 } else { p.at[1] - above };
            self.scroll = super::scroll_showing(self.scroll, top, p.at[1] + p.size[1], h, max);
        } else {
            self.scroll = self.scroll.clamp(0.0, max);
        }
    }

    fn scroll_by(&mut self, dy: f32, root: &mut Actor) {
        let max = (self.grid().height - self.places.rows[3]).max(0.0);
        let to = (self.scroll + dy).clamp(0.0, max);
        if to != self.scroll {
            self.scroll = to;
            if let Some(r) = hit::find_mut(root, "Rows") {
                call(r, "y", &[-self.scroll]);
            }
            self.env.state.borrow_mut().scroll = self.scroll;
        }
    }

    fn refresh(&mut self, root: &mut Actor, cx: &mut Cx) {
        self.reveal();
        let fresh = self.cards_actor(cx);
        if let Some(r) = hit::find_mut(root, "RowsClip") {
            super::refill(r, fresh);
        }
        let fresh = self.sections_actor();
        if let Some(r) = hit::find_mut(root, "Sections") {
            super::refill(r, fresh);
        }
        if self.preview_open {
            let fresh = self.preview_pane();
            if let Some(p) = hit::find_mut(root, "PreviewPane") {
                super::refill(p, fresh);
            }
            self.attach_texture(root, cx);
        }
        self.describe_selected(root);
        self.show_saved(root);
        self.publish();
    }

    /// What the header says beside it: the last action's notice, else that
    /// changes are saved as they are made (not on a phone).
    fn show_saved(&self, root: &mut Actor) {
        if let Some(n) = hit::find_mut(root, "Saved") {
            // This room's rules are applied with its bar, not saved as they
            // change (round ST3): nothing said of saving there.
            let room = self.on_room_section();
            let text: String = if self.data.notice.is_empty() {
                if self.places.compact || room {
                    String::new()
                } else {
                    m::saved().into()
                }
            } else {
                self.data.notice.clone()
            };
            if let Kind::Text(t) = &mut n.kind {
                t.set_text(&text);
            }
        }
    }

    /// The focus moved to card `to`: the cards built again (a band may
    /// unfold, a lit button move), scrolled to show it, the description
    /// changed.
    fn move_focus(&mut self, to: usize, root: &mut Actor, cx: &mut Cx) {
        if to == self.focus {
            return;
        }
        let folds = self.upright() && {
            let before = self.focused_band();
            let bands = cards::bands(self.options());
            bands.iter().position(|b| b.rows.contains(&to)) != Some(before)
        };
        self.focus = to;
        self.reveal();
        if folds {
            let fresh = self.cards_actor(cx);
            if let Some(r) = hit::find_mut(root, "RowsClip") {
                super::refill(r, fresh);
            }
        } else {
            // The cards themselves as they were: only those with buttons
            // lit by the focus built again, the list scrolled.
            let grid = self.grid();
            for i in 0..self.options().len() {
                let lit = matches!(&self.options()[i].kind, OptionKind::Actions(b) if b.len() > 1);
                if !lit {
                    continue;
                }
                if let Some(place) = grid.places.get(i).copied().flatten() {
                    let fresh = self.card(i, place, cx);
                    if let Some(c) = hit::find_mut(root, &cards::card_name(i)) {
                        super::refill(c, fresh);
                    }
                }
            }
            if let Some(r) = hit::find_mut(root, "Rows") {
                call(r, "y", &[-self.scroll]);
            }
        }
        self.describe_selected(root);
        self.publish();
    }

    /// The focused option's name and sentence in the description.
    fn describe_selected(&self, root: &mut Actor) {
        let (label, description) = self
            .selected_option()
            .map(|o| {
                let label = o.name();
                (label, o.description.clone())
            })
            .unwrap_or_default();
        self.describe(root, &label, &description);
    }

    /// A description panel `w` wide holding the longest sentence (six
    /// lines at most).
    fn desc_height(&self, w: f32) -> f32 {
        if let Some((cw, h)) = self.desc_cache.get()
            && cw == w
        {
            return h;
        }
        let lines = descriptions(&self.data)
            .map(|d| super::dialog::wrap_lines(d, w - 40.0, 13.0).len())
            .max()
            .unwrap_or(1)
            .clamp(1, 6);
        let h = 36.0 + lines as f32 * 17.0 + 10.0;
        self.desc_cache.set(Some((w, h)));
        h
    }

    /// What the focused option does: its name on top, then its sentence
    /// wrapped over the lines the panel has room for (the last one cut
    /// with "…" when it has not).
    fn describe(&self, root: &mut Actor, label: &str, description: &str) {
        let [_, _, dw, dh] = self.places.desc;
        let size = 13.0;
        let line = 17.0;
        let top = 36.0;
        let room = (((dh - top - 6.0) / line).floor() as usize).max(1);
        let lines = super::dialog::wrap_lines_at_most(description, dw - 40.0, size, room);
        let env = self.env.clone();
        let Some(d) = hit::find_mut(root, "Description") else {
            return;
        };
        crate::widgets::set_text(d, "Title", label);
        crate::widgets::set_text(d, "Note", "");
        if let Some(t) = part(d, "Title") {
            call(t, "y", &[20.0]);
        }
        if let Kind::Frame(c) = &mut d.kind {
            c.retain(|a| !a.name.starts_with("Description.Line"));
            for (i, l) in lines.iter().enumerate() {
                let mut t = env.text(&format!("Description.Line{i}"), l, size, 400, "Muted");
                call(&mut t, "maxwidth", &[dw - 40.0]);
                c.push(left(t, 20.0, top + i as f32 * line + line / 2.0));
            }
        }
    }


    /// New rows: the same section and option where they still are; where
    /// the option went (a level hid it), the nearest shown before it, else
    /// after it; where the section went, the first row of the one in its
    /// place; a row the data names to focus (a section's Show) first.
    fn set_data(&mut self, mut data: OptionsData, root: &mut Actor, cx: &mut Cx) {
        #[cfg(test)]
        DATA_SET.set(DATA_SET.get() + 1);
        // A row to focus (a section's Show, a find's result): its section,
        // from the home too.
        let to_section = data.focus.is_some() && self.view == View::Home;
        if to_section {
            self.view = View::Section;
        }
        // New rows: the find's index is made again when it is used.
        if self.home.index.is_some() && data.index.is_none() {
            self.home.index = None;
            self.home.folded = None;
        }
        let mut section = self.data.sections.get(self.section).map(|s| s.id.clone());
        // The focused row, then those above it, nearest first, then those
        // below it.
        let rows = self.options();
        let at = (self.focus + 1).min(rows.len());
        let mut ids: Vec<String> = rows[..at]
            .iter()
            .rev()
            .chain(&rows[at..])
            .map(|o| o.id.clone())
            .collect();
        if let Some((s, row)) = data.focus.take() {
            section = Some(s);
            ids = vec![row];
        }
        if !descriptions(&self.data).eq(descriptions(&data)) {
            self.desc_cache.set(None);
        }
        self.data = data;
        let kept = section.and_then(|n| self.data.sections.iter().position(|s| s.id == n));
        if let Some(i) = kept {
            self.section = i;
        }
        self.section = self.section.min(self.data.sections.len().saturating_sub(1));
        let n = self.options().len();
        self.focus = ids
            .iter()
            .find_map(|id| self.options().iter().position(|o| o.id == *id))
            .unwrap_or(if kept.is_some() { self.focus } else { 0 })
            .min(n.saturating_sub(1));
        self.make_pictures();
        self.pics_dirty = true;
        if to_section {
            self.scroll = 0.0;
            self.swap_view(root, cx);
            cx.focus("RowsClip");
        } else if self.view == View::Home {
            self.home_refresh(root, cx);
        } else {
            self.refresh(root, cx);
        }
    }

    /// Options' More's Show (or Hide) advanced options: the Show advanced
    /// options row flipped, as the row would.
    fn flip_level(&mut self, root: &mut Actor, cx: &mut Cx) {
        let to = usize::from(self.data.level == Level::Basic);
        if let Some(d) = self.shell.clone().and_then(|s| {
            s(
                OptionsCall::Change {
                    id: super::options_levels::SHOW_ADVANCED.into(),
                    index: to,
                },
                cx,
            )
        }) {
            self.set_data(d, root, cx);
        }
    }

    fn open_more(&self, cx: &mut Cx) {
        let mut items: Vec<_> = self
            .data
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| (format!("Section{i}"), s.name.clone()))
            .collect();
        if self.data.preview_layout.is_some() && self.view == View::Section {
            items.push((PREVIEW_ITEM.into(), m::hint_preview().into()));
        }
        if self.can_calibrate() {
            items.push(("Link.Calibrate".into(), common::calibrate().into()));
        }
        // The other level, where the shell keeps the settings.
        if self.shell.is_some() {
            items.push((
                LEVEL_ITEM.into(),
                match self.data.level {
                    Level::Basic => m::more_show_advanced(),
                    Level::Advanced => m::more_hide_advanced(),
                }
                .into(),
            ));
        }
        items.push(("Back".into(), common::back().into()));
        super::action_menu(&self.env, &m::more_title(), items, "Options.More", cx);
    }

    /// Minus or plus on the focused card: its value a step down or up
    /// (stopping at the ends, or round them with `wrap`), its lit button
    /// moved where it has several; nothing where it has no order.
    fn change_by(&mut self, by: i32, wrap: bool, root: &mut Actor, cx: &mut Cx) {
        self.change_in(false, by, wrap, root, cx);
    }

    /// Cycles the preview's layout by `by`, on past the ends.
    fn cycle_preview(&mut self, by: i32, root: &mut Actor, cx: &mut Cx) {
        self.change_in(true, by, true, root, cx);
    }

    fn change_in(&mut self, preview: bool, by: i32, wrap: bool, root: &mut Actor, cx: &mut Cx) {
        let section = self.section;
        let option = if preview {
            self.data.preview_layout.as_mut()
        } else {
            self.data
                .sections
                .get_mut(section)
                .and_then(|s| s.options.get_mut(self.focus))
        };
        let Some(o) = option else {
            return;
        };
        if o.locked {
            return;
        }
        let to = o.stepped(by, wrap);
        if to == o.index {
            return;
        }
        o.index = to;
        let o = o.clone();
        if matches!(o.kind, OptionKind::Actions(_)) {
            // Moving between buttons changes nothing.
            self.refresh(root, cx);
            return;
        }
        let name = if preview {
            "Preview".to_string()
        } else {
            self.data.sections[section].id.clone()
        };
        self.env.state.borrow_mut().status = format!("{} {}", o.label, o.value());
        if let Some(f) = &self.changed {
            f(&name, &o);
        }
        let fresh = self.shell.clone().and_then(|s| {
            s(
                OptionsCall::Change {
                    id: o.id.clone(),
                    index: to,
                },
                cx,
            )
        });
        match fresh {
            Some(d) => self.set_data(d, root, cx),
            None => {
                // The sample: its picture follows its value.
                self.make_pictures();
                self.refresh(root, cx);
            }
        }
    }

    /// Presses button `button` of row `i`.
    fn press(&mut self, i: usize, button: usize, root: &mut Actor, cx: &mut Cx) {
        let Some(o) = self.options().get(i) else {
            return;
        };
        if !matches!(&o.kind, OptionKind::Actions(b) if button < b.len()) {
            return;
        }
        let id = o.id.clone();
        self.env.state.borrow_mut().status = format!("{} {}", o.label, o.values()[button]);
        if let Some(d) = self
            .shell
            .clone()
            .and_then(|s| s(OptionsCall::Action { id, button }, cx))
        {
            self.set_data(d, root, cx);
        }
    }

    /// Timing's Calibrate is there (not on calibration's own options).
    fn can_calibrate(&self) -> bool {
        self.data
            .sections
            .iter()
            .any(|s| s.options.iter().any(|o| o.id == CALIBRATE))
    }

    /// The footer's Calibrate: Timing's button, from any section.
    fn calibrate(&mut self, cx: &mut Cx) {
        if let Some(s) = self.shell.clone() {
            s(
                OptionsCall::Action {
                    id: CALIBRATE.into(),
                    button: 0,
                },
                cx,
            );
        }
    }

    fn set_section(&mut self, i: usize, root: &mut Actor, cx: &mut Cx) {
        if i >= self.data.sections.len() {
            return;
        }
        self.section = i;
        self.home.tile = i;
        home::remember(self.data.sections.get(i).map(|s| s.id.as_str()));
        self.focus = 0;
        self.scroll = 0.0;
        self.tabs_follow = true;
        self.rail_follow = true;
        self.make_pictures();
        self.pics_dirty = true;
        self.refresh(root, cx);
    }

    fn leave(&mut self, cx: &mut Cx) {
        self.tell(None, cx);
        match self.shell.clone() {
            Some(s) => {
                s(OptionsCall::Leave, cx);
            }
            None => super::leave(&self.env, cx, true),
        }
    }

    /// The open preview's picture in the surface's pixels.
    fn preview_rect(&self, cx: &Cx) -> Option<[f32; 4]> {
        if !self.preview_open || self.view != View::Section {
            return None;
        }
        let [x, y, w, h] = self.preview_picture();
        let vp = cx.viewport();
        let z = self.places.zoom;
        let a = vp.to_physical([x * z, y * z]);
        let k = vp.scale * z;
        Some([a[0].round(), a[1].round(), (w * k).round(), (h * k).round()])
    }

    fn tell(&mut self, rect: Option<[f32; 4]>, cx: &mut Cx) {
        if self.told != Some(rect) {
            self.told = Some(rect);
            self.env.state.borrow_mut().preview = rect;
            cx.request(UiRequest::FieldPreview(rect));
        }
    }

    fn attach_texture(&mut self, root: &mut Actor, cx: &mut Cx) {
        if !self.preview_open {
            return;
        }
        let [_, _, w, h] = self.preview_picture();
        // As long as it is drawn on the virtual screen.
        self.texture = cx.texture(FIELD_PREVIEW, w.max(h) * self.places.zoom);
        if let Some(f) = hit::find_mut(root, "Preview.Field")
            && let Kind::Sprite(s) = &mut f.kind
        {
            s.texture = self.texture;
        }
    }

    fn publish(&self) {
        if self.view == View::Home {
            self.home_publish();
            self.env.state.borrow_mut().cards = None;
            return;
        }
        let cards = self.cards_state();
        let mut st = self.env.state.borrow_mut();
        st.screen = "options".into();
        st.options_view = "section".into();
        st.option_also = self
            .selected_option()
            .and_then(|o| o.also.clone())
            .unwrap_or_default();
        st.compact = self.places.compact;
        st.section = self
            .data
            .sections
            .get(self.section)
            .map(|s| s.id.clone())
            .unwrap_or_default();
        let o = self.selected_option();
        st.option = o.map(|o| o.label.clone()).unwrap_or_default();
        st.option_id = o.map(|o| o.id.clone()).unwrap_or_default();
        st.value = o.map(|o| o.value().to_string()).unwrap_or_default();
        st.option_rows = self.options().iter().map(|o| o.id.clone()).collect();
        st.options_level = format!("{:?}", self.data.level);
        st.option_sections = self.data.sections.iter().map(|s| s.id.clone()).collect();
        st.notice = self.data.notice.clone();
        st.scroll = self.scroll;
        st.cards = Some(cards);
    }

    /// A pointer on a slider's track: pressed, it sets the value where it
    /// is and follows the drag (the cards do not scroll meanwhile); let
    /// go, it ends.
    fn slide(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Option<Handled> {
        let Input::Pointer {
            target,
            gesture,
            pos,
            ..
        } = input
        else {
            return None;
        };
        let on = target
            .as_ref()
            .and_then(Self::row_of)
            .filter(|(_, what)| matches!(*what, "Track" | "Knob" | "Fill"))
            .map(|(i, _)| i);
        let starts = matches!(gesture, Gesture::Press | Gesture::DragStart | Gesture::Tap);
        let row = match gesture {
            // A press on the track (a touch's may come only with its
            // drag or its tap).
            _ if starts && self.sliding.is_none() => {
                let i = on?;
                if !matches!(self.options().get(i)?.kind, OptionKind::Slider(_)) {
                    return None;
                }
                self.sliding = Some(i);
                if i != self.focus {
                    self.move_focus(i, root, cx);
                }
                cx.focus("RowsClip");
                i
            }
            Gesture::DragStart | Gesture::Drag { .. } | Gesture::Tap | Gesture::DragEnd { .. } => {
                self.sliding?
            }
            Gesture::Flick { .. } | Gesture::Cancel | Gesture::Release => {
                return self.sliding.take().map(|_| Handled::Yes);
            }
            _ => return None,
        };
        let name = format!("Option{row}.Track");
        let w = hit::find(root, &name)
            .and_then(|p| hit::actor_at(root, &p).map(|a| a.size()[0] - 16.0))
            .unwrap_or(1.0)
            .max(1.0);
        if let Some([x, _]) = hit::local_point(root, &hit::IDENTITY, &name, *pos) {
            let f = ((x + w / 2.0) / w).clamp(0.0, 1.0);
            let (count, at) = self
                .options()
                .get(row)
                .map_or((1, 0), |o| (o.values().len(), o.index));
            let to = (f * (count.saturating_sub(1)) as f32).round() as i32;
            self.change_by(to - at as i32, false, root, cx);
        }
        if matches!(gesture, Gesture::Tap | Gesture::DragEnd { .. }) {
            self.sliding = None;
        }
        Some(Handled::Yes)
    }

    /// The card and its part a target is on (`Option3.Button1`).
    fn row_of(t: &hit::Target) -> Option<(usize, &str)> {
        t.chain.iter().find_map(|name| {
            let rest = name.strip_prefix("Option")?;
            let (i, what) = rest.split_once('.').unwrap_or((rest, ""));
            Some((i.parse().ok()?, what))
        })
    }

    /// The band whose folded line a target is on (upright).
    fn fold_of(t: &hit::Target) -> Option<usize> {
        t.chain
            .iter()
            .find_map(|n| n.strip_prefix("Fold")?.split('.').next()?.parse().ok())
    }

    /// A key that steps the focused card or a dial: minus or plus (the
    /// number pad's too, and `=`, plus's key without Shift), by its
    /// character or its key.
    pub(super) fn step_key(k: &crate::event::KeyEvent) -> Option<i32> {
        if !k.down || k.composing || k.modifiers.any_but_shift() {
            return None;
        }
        match (k.code.as_str(), k.key.as_str()) {
            ("NumpadSubtract", _) | (_, "-" | "−") | ("Minus", _) => Some(-1),
            ("NumpadAdd", _) | (_, "+" | "=") | ("Equal", _) => Some(1),
            _ => None,
        }
    }

    /// The preview's own input while it is open: Left and Right, P and
    /// Shift+P change its layout, Back (Close, a tap outside) closes it.
    fn preview_input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        match input {
            Input::Menu { action, .. } => match action {
                MenuAction::Left | MenuAction::Previous => self.cycle_preview(-1, root, cx),
                MenuAction::Right | MenuAction::Next | MenuAction::Select => {
                    self.cycle_preview(1, root, cx)
                }
                MenuAction::Back => self.set_preview(false, root, cx),
                _ => {}
            },
            Input::Key(k)
                if k.down
                    && !k.repeat
                    && !k.composing
                    && !k.modifiers.any_but_shift()
                    && (k.key.eq_ignore_ascii_case("p") || k.code == "KeyP") =>
            {
                self.cycle_preview(if k.modifiers.shift { -1 } else { 1 }, root, cx);
            }
            Input::Step { by } => self.cycle_preview(*by, root, cx),
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } => {
                if t.within("PreviewPane.Down") {
                    self.cycle_preview(-1, root, cx);
                } else if t.within("PreviewPane.Up") {
                    self.cycle_preview(1, root, cx);
                } else if t.within("PreviewPane.Close") || t.within("PreviewPane.Dim") {
                    self.set_preview(false, root, cx);
                }
            }
            Input::Activate { name } if name == "PreviewPane.Close" => {
                self.set_preview(false, root, cx);
            }
            Input::Outside => self.set_preview(false, root, cx),
            _ => return Handled::No,
        }
        Handled::Yes
    }
}

impl Screen for OptionsScreen {
    fn shared_bars(&self) -> bool {
        true
    }

    fn active_element(&self, focused: Option<&str>) -> Option<String> {
        if self.view == View::Home {
            return self.home_active(focused);
        }
        if self.preview_open {
            return None;
        }
        if focused.is_some_and(|f| f == "RowsClip" || f.starts_with("Option")) {
            Some(cards::card_name(self.focus))
        } else {
            focused.map(str::to_owned)
        }
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    /// A pointer over a card (a tap opens it), a band's folded line, or
    /// the preview's controls.
    fn cursor(&self, target: &hit::Target) -> Option<crate::request::Cursor> {
        if self.view == View::Home {
            return self.home_cursor(target);
        }
        let acts = Self::row_of(target).is_some()
            || Self::fold_of(target).is_some()
            || target.within("PreviewPane.Down")
            || target.within("PreviewPane.Up")
            || target.within(PREVIEW_ITEM);
        acts.then_some(crate::request::Cursor::Pointer)
    }

    fn name(&self) -> &str {
        "options"
    }

    fn yields(&self) -> bool {
        true
    }

    /// A section is a step over the home: the browser's Back returns to
    /// the home first.
    fn back_steps(&self) -> usize {
        usize::from(self.view == View::Section && !self.back_leaves())
    }

    /// The room's rules changed in This room and not applied (round
    /// ST3): leaving asks first, the browser's Back too.
    fn guards_leaving(&self) -> bool {
        self.data.room_pending > 0
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.env.state.borrow_mut().over += 1;
        self.place(cx.viewport().screen);
        let mut root = self.build_tree(cx);
        self.attach_texture(&mut root, cx);
        if self.view == View::Section {
            self.refresh(&mut root, cx);
        } else {
            self.show_saved(&mut root);
            self.publish();
        }
        self.told = None;
        self.pics_dirty = true;
        root
    }

    fn animating(&self) -> bool {
        // Frames go on while the cards' stills are still to come.
        self.live.animating(&self.env) || (!self.covered && self.stills_waiting())
    }

    /// A frame when the choosers' renderers are to be made ahead.
    fn wake_at(&self) -> Option<f64> {
        // None while a chooser covers Options: it warms only once
        // uncovered (an idle chooser lets the shell rest).
        let covered = self.env.state.borrow().chooser.is_some();
        (!self.warmed && !covered && self.shell.is_some())
            .then(|| self.shown_at.map(|t| t + WARM_AFTER))
            .flatten()
    }

    fn focusables(&self) -> Vec<Focusable> {
        if self.view == View::Home {
            return self.home_focusables();
        }
        if self.preview_open {
            let mut pane = Focusable::new_list("PreviewPane");
            pane.up = Some("PreviewPane".into());
            return vec![pane, Focusable::new("PreviewPane.Close")];
        }
        let mut v = vec![Focusable::new_list("RowsClip")];
        let mut more = Focusable::new("More");
        more.down = Some("RowsClip".into());
        v.push(more);
        v.push(Focusable::new("Back"));
        if self.places.compact {
            if self.data.preview_layout.is_some() {
                v.push(Focusable::new(PREVIEW_ITEM));
            }
        } else {
            v.push(Focusable::new("Link.Back"));
            if self.can_calibrate() {
                v.push(Focusable::new("Link.Calibrate"));
            }
            if self.data.preview_layout.is_some() {
                v.push(Focusable::new(PREVIEW_ITEM));
            }
        }
        v.extend((0..self.data.sections.len()).map(|i| Focusable::new(format!("Section{i}"))));
        v
    }

    fn shown(&mut self, shown: bool, _root: &mut Actor, _cx: &mut Cx) {
        // The screen over it may have stopped or replaced the field
        // texture: the preview's place told again once it shows; the
        // cards' stills asked again.
        if shown {
            self.told = None;
            self.pics.again = true;
            self.pics_dirty = true;
        }
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        if !cx.is_current_screen() {
            return;
        }
        self.live.tick(root, "Wordmark", &self.env, cx);
        if self.flask.get() {
            super::options_flask::tick(root, &self.env, cx);
        }
        let vp = cx.viewport().screen;
        let before = (self.places, self.home.places);
        self.place(vp);
        if (self.places, self.home.places) != before {
            let left = root.tween_time_left();
            *root = self.build_tree(cx);
            self.attach_texture(root, cx);
            if self.view == View::Section {
                self.refresh(root, cx);
            }
            super::relaid(root, left, cx);
            self.pics_dirty = true;
        }
        if self.env.state.borrow().screen != "options" {
            self.publish();
        }
        // This room follows the room (round ST3): its rows again where it
        // changed, what it refused said; and the Twitch access row the
        // sign-in (round PC).
        if let Some(d) = self.shell.clone().and_then(|s| s(OptionsCall::Tick, cx)) {
            self.set_data(d, root, cx);
        }
        // A controller's band lit while it is pressed (round PB).
        let held = cx.held_pads().to_vec();
        self.follow_lights(&held, root);
        // A chooser covers Settings: the preview neither drawn nor
        // advanced (round CH3), the cards' stills its to ask for; once it
        // is gone, theirs asked again.
        let covered = self.env.state.borrow().chooser.is_some();
        // The footer's keys are the chooser's or the dial's while one is
        // up (round ST4).
        let footer_for = self.footer_kind();
        if footer_for != self.footer_for && self.view == View::Section {
            self.footer_for = footer_for;
            let fresh = self.section_footer(cx);
            if let Some(f) = hit::find_mut(root, "Footer") {
                super::refill(f, fresh);
            }
        }
        if covered {
            self.chooser_place.0.set(self.chooser_area());
        } else if self.covered {
            self.pics.again = true;
            self.pics_dirty = true;
        }
        self.covered = covered;
        let rect = if covered { None } else { self.preview_rect(cx) };
        self.tell(rect, cx);
        if !covered && std::mem::take(&mut self.pics_dirty) {
            self.ask_card_stills(cx);
        }
        if !covered {
            self.fill_cards(root, cx);
        }
        // Once Options has been up a second with no input, the choosers'
        // renderers made ahead, so that the first chooser makes none as
        // it opens.
        if !self.warmed && !covered && self.shell.is_some() {
            let since = *self.shown_at.get_or_insert(cx.time());
            if cx.time() - since >= WARM_AFTER {
                self.warmed = true;
                cx.request(UiRequest::Stills(super::chooser::Stills::warm()));
                // The home's picture may be asked for now.
                self.pics_dirty = true;
            }
        }
    }

    fn message(&mut self, m: &Message, root: &mut Actor, cx: &mut Cx) {
        if m.name == crate::controller_hints::CHANGED {
            let left = root.tween_time_left();
            *root = self.build_tree(cx);
            self.attach_texture(root, cx);
            if self.view == View::Section {
                self.refresh(root, cx);
            }
            super::relaid(root, left, cx);
        }
        // A new device: the pictures the painter had are gone.
        if matches!(
            m.name.as_str(),
            super::chooser::DEVICE_RECOVERED | super::chooser::DEVICE_CHANGED
        ) {
            self.pics.shown.clear();
            self.pics.asked.drawn.borrow_mut().clear();
            self.pics.again = true;
            self.pics_dirty = true;
            if self.view == View::Section {
                self.refresh(root, cx);
            }
        }
        // A tile of a card's lists and actions picked: its button pressed
        // as the card's own would be, in the same press (round ST5).
        if m.name == THINGS_PRESS
            && let (Some(id), Some(button)) = (m.str("id"), m.int("button"))
            && let Some(i) = self.options().iter().position(|o| o.id == id)
        {
            self.press(i, usize::try_from(button).unwrap_or(0), root, cx);
        }
        if let Some(id) = super::menu_pick(m, "Options.More") {
            self.input(&Input::Activate { name: id.into() }, root, cx);
        }
        if m.name == OPTIONS_CHANGED
            && let Some(d) = self.feed.as_ref().and_then(|f| f.borrow_mut().take())
        {
            self.set_data(d, root, cx);
        }
        // Left with the room's rules not applied, and told to (round ST3).
        if m.name == super::options_shell::LEAVE_CONFIRMED {
            self.leave(cx);
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        // Idle counts from the last input: the renderers made ahead never
        // land while the player moves through Options.
        if !self.warmed {
            self.shown_at = Some(cx.time());
        }
        if self.view == View::Home {
            return self.home_input(input, root, cx);
        }
        if self.preview_open {
            return self.preview_input(input, root, cx);
        }
        let n = self.options().len();
        let on_rows = cx.focused().is_none_or(|f| f == "RowsClip");
        if matches!(input, Input::Menu { .. } | Input::Key(_) | Input::Step { .. }) {
            self.keyed_at = cx.time();
        }
        if let Some(h) = self.slide(input, root, cx) {
            return h;
        }
        if let Input::Focus { to: Some(to), .. } = input {
            self.show_rail_item(to, root);
        }
        match input {
            Input::Menu { action, repeat } => match action {
                // A fresh Up on the first line goes on up: past the top,
                // to the header's buttons.
                MenuAction::Up if on_rows && !repeat && self.card_toward(0, -1).is_none() => {
                    cx.focus("More");
                    Handled::Yes
                }
                MenuAction::Up
                    if !repeat
                        && cx.focused().is_some_and(|f| {
                            matches!(f, "Back" | "Link.Back" | "More") || f.starts_with("Section")
                        }) =>
                {
                    cx.enter_chrome();
                    Handled::Yes
                }
                MenuAction::Up | MenuAction::Down | MenuAction::Left | MenuAction::Right
                    if on_rows =>
                {
                    let (dx, dy) = match action {
                        MenuAction::Up => (0, -1),
                        MenuAction::Down => (0, 1),
                        MenuAction::Left => (-1, 0),
                        _ => (1, 0),
                    };
                    if let Some(to) = self.card_toward(dx, dy) {
                        self.move_focus(to, root, cx);
                    }
                    Handled::Yes
                }
                MenuAction::More => {
                    self.open_more(cx);
                    Handled::Yes
                }
                MenuAction::Previous | MenuAction::Next | MenuAction::Select => {
                    let n = self.data.sections.len().max(1);
                    let next = (self.section
                        + if *action == MenuAction::Previous {
                            n - 1
                        } else {
                            1
                        })
                        % n;
                    self.set_section(next, root, cx);
                    cx.focus("RowsClip");
                    Handled::Yes
                }
                // Back to the home, on this section's tile; from This room
                // opened from the room, back to the room.
                MenuAction::Back => {
                    if self.back_leaves() {
                        self.leave(cx);
                    } else {
                        self.go_home(root, cx);
                    }
                    Handled::Yes
                }
                MenuAction::Start if on_rows && self.focus < n => {
                    self.open_card(self.focus, root, cx);
                    Handled::Yes
                }
                _ => Handled::No,
            },
            Input::Step { by } if on_rows => {
                self.change_by(*by, false, root, cx);
                Handled::Yes
            }
            Input::Key(k) if on_rows && Self::step_key(k).is_some() => {
                self.change_by(Self::step_key(k).unwrap_or(0), false, root, cx);
                Handled::Yes
            }
            // The mouse over a card focuses it (never scrolling), but
            // for the cards built again under it at rest after a key.
            Input::Hover { target: Some(t) } => {
                if let Some((i, _)) = Self::row_of(t)
                    && cx.time() - self.keyed_at > HOVER_AFTER_KEY
                    && i < n
                    && i != self.focus
                    && self.sliding.is_none()
                {
                    let scroll = self.scroll;
                    self.move_focus(i, root, cx);
                    if self.scroll != scroll {
                        self.scroll = scroll;
                        if let Some(r) = hit::find_mut(root, "Rows") {
                            call(r, "y", &[-self.scroll]);
                        }
                    }
                    cx.focus("RowsClip");
                }
                Handled::No
            }
            Input::Wheel {
                target: Some(t),
                delta,
                ..
            } if t.within("RowsClip") => {
                self.scroll_by(delta[1] / self.places.zoom, root);
                Handled::Yes
            }
            Input::Wheel {
                target: Some(t),
                delta,
                ..
            } if t.within("Sections") && !self.places.compact => {
                self.scroll_rail(delta[1] / self.places.zoom, root);
                Handled::Yes
            }
            Input::Wheel {
                target: Some(t),
                delta,
                ..
            } if t.within("Sections") && self.places.compact => {
                let d = if delta[0] != 0.0 { delta[0] } else { delta[1] };
                self.tabs_scroll += d / self.places.zoom;
                self.tabs_follow = false;
                let fresh = self.sections_actor();
                if let Some(r) = hit::find_mut(root, "Sections") {
                    super::refill(r, fresh);
                }
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Drag { delta },
                ..
            } if t.within("RowsClip") => {
                self.scroll_by(-delta[1] / self.places.zoom, root);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Drag { delta },
                ..
            } if t.within("Sections") && !self.places.compact => {
                self.scroll_rail(-delta[1] / self.places.zoom, root);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Drag { delta },
                ..
            } if t.within("Sections") && self.places.compact => {
                self.tabs_scroll -= delta[0] / self.places.zoom;
                self.tabs_follow = false;
                let fresh = self.sections_actor();
                if let Some(r) = hit::find_mut(root, "Sections") {
                    super::refill(r, fresh);
                }
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } if Self::fold_of(t).is_some() => {
                // A folded band's line: its band opened on its first card.
                let b = Self::fold_of(t).unwrap_or(0);
                if let Some(&first) = cards::bands(self.options()).get(b).and_then(|b| b.rows.first()) {
                    self.move_focus(first, root, cx);
                    cx.focus("RowsClip");
                }
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } => {
                // A card: a button on it pressed, minus or plus, else the
                // card opened.
                let Some((i, what)) = Self::row_of(t) else {
                    return Handled::No;
                };
                let what = what.to_string();
                if i >= n {
                    return Handled::No;
                }
                if i != self.focus {
                    self.move_focus(i, root, cx);
                }
                cx.focus("RowsClip");
                if let Some(j) = what
                    .strip_prefix("Button")
                    .and_then(|j| j.parse::<usize>().ok())
                {
                    let at = self.options().get(i).map_or(0, |o| o.index);
                    if j != at
                        && let Some(o) = self
                            .data
                            .sections
                            .get_mut(self.section)
                            .and_then(|s| s.options.get_mut(i))
                    {
                        o.index = j;
                    }
                    self.press(i, j, root, cx);
                } else if what == "Down" {
                    self.change_by(-1, false, root, cx);
                } else if what == "Up" {
                    self.change_by(1, false, root, cx);
                } else {
                    self.open_card(i, root, cx);
                }
                Handled::Yes
            }
            Input::Activate { name } => {
                if name == "More" {
                    self.open_more(cx);
                } else if let Some(i) = name.strip_prefix("Section").and_then(|n| n.parse().ok()) {
                    self.set_section(i, root, cx);
                    // On to its cards, as Tab does.
                    cx.focus("RowsClip");
                } else if (name == "Link.Back" || name == "Back") && self.back_leaves() {
                    self.leave(cx);
                } else if name == "Link.Back" || name == "Back" {
                    self.go_home(root, cx);
                } else if name == "Link.Calibrate" {
                    self.calibrate(cx);
                } else if name == LEVEL_ITEM {
                    self.flip_level(root, cx);
                } else if name == PREVIEW_ITEM {
                    self.set_preview(true, root, cx);
                } else if name == "RowsClip" {
                    return self.input(
                        &Input::Menu {
                            action: MenuAction::Start,
                            repeat: false,
                        },
                        root,
                        cx,
                    );
                }
                Handled::Yes
            }
            Input::Key(k)
                if k.down
                    && !k.repeat
                    && !k.composing
                    && !k.modifiers.any_but_shift()
                    && (k.key.eq_ignore_ascii_case("p") || k.code == "KeyP")
                    && self.data.preview_layout.is_some() =>
            {
                // P opens the field preview over the whole area.
                self.set_preview(true, root, cx);
                Handled::Yes
            }
            // The cards' frame took or lost focus: its commands reached
            // every button on them; only the lit one shows so.
            Input::Focus { from, to }
                if [from.as_deref(), to.as_deref()]
                    .iter()
                    .any(|f| matches!(f, Some("RowsClip"))) =>
            {
                self.refresh(root, cx);
                Handled::No
            }
            _ => Handled::No,
        }
    }
}

/// Every row's description, the preview selector's after them.
fn descriptions(data: &OptionsData) -> impl Iterator<Item = &String> {
    data.sections
        .iter()
        .flat_map(|s| &s.options)
        .chain(data.preview_layout.iter())
        .map(|o| &o.description)
}

fn ellipsize(a: &mut Actor) {
    if let Kind::Text(t) = &mut a.kind {
        t.ellipsis = true;
    }
}
