//! Settings (`docs/plans/theme.md`, drawn in layout A; called Options
//! before round ST1, whose name its code keeps): a home first
//! (`docs/plans/ui-levels.md`, section 21; [`home`]), a tile a section and
//! a find field, then a section's rows:
//!
//! - **Left**: the sections (`Options.Section`); on a compact screen a
//!   strip of tabs across the top (`StyleTab`).
//! - **Middle**: option rows as StepMania lays them out (`Options.Row`):
//!   the label on the left, the choices on the right with the chosen one
//!   underlined (`OptionRow.Cursor`); numbers, and
//!   choices too many for the row, step with ◀ value ▶; a row of buttons
//!   does something (bind, reset, export). The rows scroll (keys keep the
//!   focused one in view; a wheel or a drag move them).
//! - **Right**: the field's preview (`Options.Preview`): the shell draws
//!   the demo chart with the options chosen into the texture
//!   [`FIELD_PREVIEW`], told where by [`UiRequest::FieldPreview`]; until
//!   it does, the panel's placeholder shows. Its layout selector sits
//!   directly above it, available in every section.
//! - **Below**: what the focused option does (`Options.Description`).
//! - **Keys**: Up and Down move through the options, Left and Right
//!   change the focused one (or move between its buttons), Start presses
//!   a button, Tab (the menu's Select) moves to the next section, Back
//!   leaves. Changes are saved as they are made (the shell's
//!   [`OptionsShell`], or the sample's [`ChangeFn`]).
//!   P focuses the preview layout; Down past a section's last row does
//!   too. Left/Right change it, Up/Down return to the options. Back
//!   returns to the home, on that section's tile; the home's Back leaves.

use ddi_engine::MenuInput as HintAction;
use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::{Actor, Kind, Sprite};
use ddi_l10n::msg::{common, options as m};

use super::data::{OptionDef, OptionKind, OptionsData};
use super::{Env, footer, frame, ground, header, left, right};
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

/// The texture the shell draws the field's preview into.
pub const FIELD_PREVIEW: &str = "field-preview";

/// Broadcast by the shell when it put new rows in the [`OptionsFeed`].
pub const OPTIONS_CHANGED: &str = "Options.Changed";
/// Timing's Calibrate row, which the footer's link presses too.
pub const CALIBRATE: &str = "calibrate";
/// More's item showing the other level (`docs/plans/ui-levels.md`).
pub const LEVEL_ITEM: &str = "Level.Other";

/// Told each change: the section's name and the option as it is now (the
/// developer routes' sample).
pub type ChangeFn = Rc<dyn Fn(&str, &OptionDef)>;

/// What the screen asks of its shell.
#[derive(Clone, Debug, PartialEq)]
pub enum OptionsCall {
    /// A row's value changed.
    Change { id: String, index: usize },
    /// A row's button pressed (in the gesture).
    Action { id: String, button: usize },
    /// Back: leave the options.
    Leave,
    /// Open row `id`'s chooser (`super::chooser`) where Options shows it.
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
}

/// Carries a call out, in the input's handler; the rows as they are now,
/// when they changed.
pub type OptionsShell = Rc<dyn Fn(OptionsCall, &mut Cx) -> Option<OptionsData>>;

/// New rows from the shell outside a call (an export finished, a
/// controller connected), with [`OPTIONS_CHANGED`] broadcast.
pub type OptionsFeed = Rc<RefCell<Option<OptionsData>>>;

const ROW: f32 = 42.0;
const ROW_GAP: f32 = 4.0;
const HEADING: f32 = 26.0;
/// Room over a section's first heading ([`OptionsScreen::row_tops`]).
const FIRST_HEADING_ROOM: f32 = 10.0;
/// A section's lead: its lines' size and height, and the room under it.
const LEAD_SIZE: f32 = 13.0;
const LEAD_LINE: f32 = 17.0;
const LEAD_GAP: f32 = 14.0;
/// The rail's sections: their pitch where they fit at it (twelve did at
/// 1280×720), else closer, down to [`RAIL_PITCH_MIN`]; more than fit at
/// that scroll, the chosen one kept in view ([`OptionsScreen::rail`]).
const RAIL_PITCH: f32 = 48.0;
const RAIL_PITCH_MIN: f32 = 40.0;
const RAIL_GAP: f32 = 4.0;
/// The room a row with a chooser keeps at its end for its mark.
const MARK: f32 = 34.0;
/// How long Options is up before the choosers' renderers are made ahead
/// (seconds).
const WARM_AFTER: f64 = 1.0;

/// What Settings shows: its home, or a section's rows.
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
    rows: [f32; 4],
    label_w: f32,
    preview: Option<[f32; 4]>,
    desc: [f32; 4],
}

pub struct OptionsScreen {
    /// The header's wordmark's clock.
    live: super::Live,
    env: Env,
    data: OptionsData,
    section: usize,
    focus: usize,
    preview_focused: bool,
    places: Places,
    /// The description panel's height for a width ([`Self::desc_height`]),
    /// kept until the data changes: the screen is placed every frame.
    desc_cache: std::cell::Cell<Option<(f32, f32)>>,
    /// How far the rows are scrolled, and the tab strip.
    scroll: f32,
    /// The slider row a pointer drags (pressed on its track).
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
    /// The preview's place last told the shell.
    told: Option<Option<[f32; 4]>>,
    texture: u32,
    /// The P keycap on the preview's selector (built with the tree: it
    /// needs the keycaps' texture), and its width.
    preview_hint: Option<(Actor, f32)>,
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
            preview_focused: false,
            places: Places::default(),
            desc_cache: std::cell::Cell::new(None),
            scroll: 0.0,
            sliding: None,
            tabs_scroll: 0.0,
            tabs_follow: true,
            rail_scroll: 0.0,
            rail_follow: true,
            changed,
            shell: None,
            feed: None,
            told: None,
            texture: ddi_actor::UNTEXTURED,
            preview_hint: None,
            shown_at: None,
            warmed: false,
            chooser_place: Default::default(),
            view: View::Home,
            home: home::Home::new(&env_for_home),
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
                    .position(|o| o.id == option && o.also.is_none())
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
        }
        self
    }

    /// Opens on the section's rows rather than the home (the sample's
    /// developer routes, tests that drive rows): the first section, or
    /// the one last visited.
    pub fn in_section(mut self) -> Self {
        self.view = View::Section;
        self.section = self.home.tile.min(self.data.sections.len().saturating_sub(1));
        self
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
        if self.preview_focused {
            self.data.preview_layout.as_ref()
        } else {
            self.options().get(self.focus)
        }
    }

    /// The layout's size for the virtual screen ([`super::compact_fit`]).
    fn place(&mut self, vp: ddi_actor::screen::VirtualScreen) {
        let (screen, zoom, compact) = super::compact_fit(&self.env, vp);
        let env = &self.env;
        let [w, h] = screen;
        let selector = if self.data.preview_layout.is_some() {
            ROW + 8.0
        } else {
            0.0
        };
        self.places = if !compact {
            let design_w = env.metric("Design.Width", 1280.0);
            let m = env.metric("Margin", 32.0);
            let rows_x = env.metric("Options.Rows.X", 272.0);
            let preview_x = w - (design_w - env.metric("Options.Preview.X", 904.0));
            // What the focused option does: its name and room for the
            // longest sentence.
            let desc_w = w - env.metric("Options.Rows.X", 272.0) - env.metric("Margin", 32.0);
            let desc_h = self.desc_height(desc_w);
            let desc_y = h - env.metric("Footer.Height", 40.0) - 12.0 - desc_h;
            let top = 88.0;
            Places {
                screen,
                zoom,
                compact,
                // Down to the footer: the description is beside it.
                sections: [
                    m,
                    top,
                    env.metric("Options.Rail.Width", 208.0),
                    h - env.metric("Footer.Height", 40.0) - 8.0 - top,
                ],
                rows: [
                    rows_x,
                    top,
                    env.metric("Options.Rows.Width", 600.0),
                    desc_y - 16.0 - top,
                ],
                label_w: 220.0,
                preview: Some([
                    preview_x,
                    top + selector,
                    344.0,
                    (desc_y - 16.0 - top).min(500.0) - selector,
                ]),
                desc: [rows_x, desc_y, w - rows_x - m, desc_h],
            }
        } else {
            let m = 12.0;
            let top = 92.0;
            if w >= h {
                // Sideways: the rows down the whole height; beside them
                // the preview, and what the focused option does under it.
                let pw = env.metric("Options.Compact.Preview", 320.0).min(w * 0.38);
                let right = h - top - m;
                let ph = ((right - selector) * 0.45)
                    .min(right - selector - 8.0 - self.desc_height(pw))
                    .max(64.0)
                    .round();
                Places {
                    screen,
                    zoom,
                    compact,
                    sections: [m, 50.0, w - 2.0 * m, 36.0],
                    rows: [m, top, w - 3.0 * m - pw, right],
                    label_w: 170.0,
                    preview: Some([w - m - pw, top + selector, pw, ph]),
                    desc: [
                        w - m - pw,
                        top + selector + ph + 8.0,
                        pw,
                        right - selector - ph - 8.0,
                    ],
                }
            } else {
                // Upright: rows, what the focused one does, the preview.
                let ph = (h * 0.3).clamp(200.0, 320.0);
                let desc_h = self.desc_height(w - 2.0 * m);
                let rows_h = h - top - desc_h - selector - ph - 4.0 * m;
                Places {
                    screen,
                    zoom,
                    compact,
                    sections: [m, 50.0, w - 2.0 * m, 36.0],
                    rows: [m, top, w - 2.0 * m, rows_h],
                    label_w: 160.0,
                    preview: Some([m, h - m - ph, w - 2.0 * m, ph]),
                    desc: [m, top + rows_h + m, w - 2.0 * m, desc_h],
                }
            }
        };
        self.place_home(screen, zoom, compact);
        if self.data.preview_whole_play
            && let Some(rect) = &mut self.places.preview
        {
            let aspect = w / h.max(1.);
            let width = rect[2].min((rect[3] - 24.).max(1.) * aspect);
            rect[0] += (rect[2] - width) / 2.;
            rect[2] = width;
            rect[3] = width / aspect;
        }
    }

    fn build_tree(&mut self, cx: &mut Cx) -> Actor {
        if self.view == View::Home {
            return self.build_home(cx);
        }
        let env = self.env.clone();
        let p = self.places;
        let screen = p.screen;
        let mut children = vec![ground(&env, screen)];
        children.push(self.sections_actor());
        children.push(self.rows_actor());
        self.preview_hint =
            (!cx.hints().active() && !p.compact && self.data.preview_layout.is_some()).then(|| {
                super::key_hint(
                    &env,
                    "PreviewKey",
                    &[super::prompt_controls::keycap("KeyP")],
                    "",
                    cx,
                )
            });
        if let Some(selector) = self.preview_selector() {
            children.push(selector);
        }
        if let Some([px, py, pw, ph]) = p.preview {
            let mut panel = env.component(
                "Options.Preview",
                "Panel",
                &Spec::new([pw, ph], &self.data.preview),
                "Preview",
                [px, py],
            );
            set_text(&mut panel, "Title", &self.data.preview);
            // The field, drawn by the shell; nothing while it is not.
            let mut field = Actor::new(Kind::Sprite(Sprite::quad([pw, ph])));
            field.name = "Preview.Field".into();
            call(&mut field, "xy", &[pw / 2.0, ph / 2.0]);
            if let Kind::Frame(c) = &mut panel.kind {
                c.push(field);
            }
            children.push(panel);
            if self.data.preview_whole_play {
                let mut caption =
                    env.text("Preview.Caption", &m::preview_caption(), 11., 400, "Muted");
                call(&mut caption, "xy", &[px + pw / 2., py + ph + 12.]);
                call(&mut caption, "maxwidth", &[pw]);
                children.push(caption);
            }
        }
        let [dx, dy, dw, dh] = p.desc;
        children.push(env.component(
            "Options.Description",
            "Panel",
            &Spec::new([dw, dh], ""),
            "Description",
            [dx, dy],
        ));
        let margin = env.metric("Margin", 32.0);
        if p.compact {
            children.push(super::back_button(&env, [40.0, 40.0], [12.0 + 20.0, 24.0]));
            children.push(left(
                env.text("Title", &m::title(), 16.0, 700, "Text"),
                64.0,
                24.0,
            ));
            let mut n = env.text("Saved", "", 12.0, 400, "Muted");
            call(&mut n, "maxwidth", &[screen[0] - 200.0]);
            ellipsize(&mut n);
            children.push(right(n, screen[0] - 92.0, 24.0));
        } else {
            children.push(header(&env, cx, screen[0], &m::header()));
            let mut n = env.text("Saved", "", 13.0, 400, "Muted");
            call(&mut n, "maxwidth", &[screen[0] - 600.0]);
            children.push(right(n, screen[0] - margin - 80.0, 32.0));
            let (option, change, preview, section) = (
                m::hint_option(),
                m::hint_change(),
                m::hint_preview(),
                m::hint_section(),
            );
            let (back, more, calibrate) = (common::back(), common::more(), common::calibrate());
            let links = [
                ("Link.Back", back.as_str()),
                ("Link.Calibrate", calibrate.as_str()),
            ];
            let f = footer(
                &env,
                screen,
                &[
                    (&["↑", "↓"], option.as_str()),
                    (&["←", "→"], change.as_str()),
                    (&["P"], preview.as_str()),
                    (&["TAB"], section.as_str()),
                    (&["ESC"], back.as_str()),
                ],
                &[
                    (&[HintAction::Up, HintAction::Down], option.as_str()),
                    (&[HintAction::Left, HintAction::Right], change.as_str()),
                    (&[HintAction::Previous, HintAction::Next], section.as_str()),
                    (&[HintAction::More], more.as_str()),
                    (&[HintAction::Back], back.as_str()),
                ],
                "",
                if self.can_calibrate() {
                    &links
                } else {
                    &links[..1]
                },
                cx,
            );
            children.push(f);
        }
        children.push(super::more_button(&env, [screen[0] - 44.0, 28.0]));
        let mut root = Actor::new(Kind::Frame(children));
        // The header's row from above, the footer and the description
        // from below, the sections from the left (the compact layout's
        // strip from above), the rows and the preview from the right.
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
                    ("Footer", FooterBar),
                    ("Description", Bottom),
                    ("Sections", if p.compact { Top } else { Left }),
                    ("RowsClip", Right),
                    ("PreviewLayout", Right),
                    ("Preview", Right),
                ],
            );
        }
        if p.zoom != 1.0 {
            call(&mut root, "zoom", &[p.zoom]);
        }
        root
    }

    fn preview_selector(&self) -> Option<Actor> {
        let [x, y, w, _] = self.places.preview?;
        let option = self.data.preview_layout.as_ref()?;
        let env = &self.env;
        let mut selector = env.component(
            "Button",
            "Button",
            &Spec::new([w, ROW], m::preview_layout(option.value())),
            "PreviewLayout",
            [x + w / 2.0, y - 8.0 - ROW / 2.0],
        );
        let hint_w = self.preview_hint.as_ref().map_or(0.0, |(_, hw)| hw + 8.0);
        if let Some(label) = part(&mut selector, "Label") {
            call(label, "maxwidth", &[w - 96.0 - 2.0 * hint_w]);
            ellipsize(label);
        }
        if let Kind::Frame(children) = &mut selector.kind {
            for (name, text, x) in [("Down", "◀", -w / 2.0 + 22.0), ("Up", "▶", w / 2.0 - 22.0)]
            {
                let hit = quad("", [44.0, ROW], [0.0, 0.0, 0.0, 0.004]);
                let arrow = env.text("", text, 14.0, 400, "Accent");
                let mut button = frame(&format!("PreviewLayout.{name}"), vec![hit, arrow]);
                call(&mut button, "x", &[x]);
                children.push(button);
            }
            // The key that cycles it, inside the right arrow.
            if let Some((hint, hw)) = &self.preview_hint {
                let mut hint = hint.clone();
                call(&mut hint, "x", &[w / 2.0 - 44.0 - hw / 2.0 - 4.0]);
                children.push(hint);
            }
        }
        crate::widgets::play(
            &mut selector,
            if self.preview_focused {
                "GainFocus"
            } else {
                "LoseFocus"
            },
        );
        selector.finish_tweening();
        Some(selector)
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
        if self.rail_follow {
            let top = self.section as f32 * pitch;
            if top < self.rail_scroll {
                self.rail_scroll = top;
            }
            if top + pitch - RAIL_GAP > self.rail_scroll + sh {
                self.rail_scroll = top + pitch - RAIL_GAP - sh;
            }
        }
        self.rail_scroll = self.rail_scroll.clamp(0.0, max);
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

    /// A row's lead (its group's paragraph over it) as lines, wrapped to
    /// the rows' width.
    fn lead_lines(&self, o: &OptionDef) -> Vec<String> {
        if o.lead.is_empty() {
            return Vec::new();
        }
        super::dialog::wrap_lines(&o.lead, self.places.rows[2] - 32.0, LEAD_SIZE)
    }

    /// How tall a row's lead is, with the room under it.
    fn lead_height(&self, o: &OptionDef) -> f32 {
        match self.lead_lines(o).len() {
            0 => 0.0,
            n => n as f32 * LEAD_LINE + LEAD_GAP,
        }
    }

    /// What is over row `o`: its heading and its lead.
    fn above(&self, o: &OptionDef) -> f32 {
        let heading = if o.heading.is_some() { HEADING } else { 0.0 };
        heading + self.lead_height(o)
    }

    /// Where row `i` is in the rows' frame, and how tall all are.
    fn row_tops(&self) -> (Vec<f32>, f32) {
        // A first heading kept off the area's top edge, as far as a
        // later one is from the row before it (round ST1b: a Japanese
        // heading's top was cut there, under the focused row's ring).
        let mut at = match self.options().first() {
            Some(o) if o.heading.is_some() => FIRST_HEADING_ROOM,
            _ => 0.0,
        };
        let mut tops = Vec::new();
        for o in self.options() {
            at += self.above(o);
            tops.push(at);
            at += ROW + ROW_GAP;
        }
        (tops, at)
    }

    /// The rows of the section, with their headings, scrolled.
    fn rows_actor(&self) -> Actor {
        let env = &self.env;
        let [x, y, w, h] = self.places.rows;
        let mut children = Vec::new();
        let (tops, _) = self.row_tops();
        for (i, o) in self.options().iter().enumerate() {
            let at = tops[i];
            // Its heading, then its lead, over it, scrolled with it.
            let lead = self.lead_lines(o);
            let lead_h = self.lead_height(o);
            if let Some(hd) = &o.heading {
                let t = look::tracked(
                    env.text(&format!("Heading{i}"), hd, 11.0, 600, "Faint"),
                    120,
                );
                children.push(left(t, 16.0, at - lead_h - HEADING / 2.0 + 2.0));
            }
            for (j, l) in lead.iter().enumerate() {
                let mut t = env.text(&format!("Lead{i}.Line{j}"), l, LEAD_SIZE, 400, "Muted");
                call(&mut t, "maxwidth", &[w - 32.0]);
                children.push(left(
                    t,
                    16.0,
                    at - lead_h + j as f32 * LEAD_LINE + LEAD_LINE / 2.0,
                ));
            }
            let mut row = env.component(
                "Options.Row",
                "List.Row",
                &Spec::new([w, ROW], &o.label),
                &format!("Option{i}"),
                [0.0, at],
            );
            set_text(&mut row, "Label", &o.label);
            set_text(&mut row, "Title", &o.label);
            if let Some(l) = part(&mut row, "Label") {
                call(l, "maxwidth", &[self.places.label_w - 8.0]);
            }
            if let Kind::Frame(c) = &mut row.kind {
                c.push(self.values(i, o));
            }
            // `Select`, not focus: the rows' frame is what takes focus.
            crate::widgets::play(
                &mut row,
                if i == self.focus && !self.preview_focused {
                    "Select"
                } else {
                    "Deselect"
                },
            );
            row.finish_tweening();
            children.push(row);
        }
        let mut f = frame("Rows", children);
        call(&mut f, "y", &[-self.scroll]);
        let mut clip = frame("RowsClip", vec![f]);
        // Room for the focused row's ring.
        clip.clip = Some([-6.0, -6.0, w + 6.0, h + 6.0]);
        call(&mut clip, "xy", &[x, y]);
        clip
    }

    /// A row's values: choices with the chosen one underlined, a stepper,
    /// or buttons.
    fn values(&self, i: usize, o: &OptionDef) -> Actor {
        let env = &self.env;
        let w = self.places.rows[2];
        let x0 = 16.0 + self.places.label_w;
        // A row with a chooser keeps the room for its mark at its end.
        let chooser = self.has_chooser(o);
        let w = if chooser { w - MARK } else { w };
        let room = w - x0 - 12.0;
        let mid = ROW / 2.0;
        let mut c = Vec::new();
        if chooser {
            c.push(self.chooser_mark(i, [w + MARK / 2.0 - 4.0, mid]));
        }
        let stepper = |c: &mut Vec<Actor>, value: &str, numbers: bool| {
            c.push(left(
                env.text(&format!("Option{i}.Down"), "◀", 14.0, 400, "Accent"),
                x0,
                mid,
            ));
            let vw = if numbers {
                80.0
            } else {
                (room - 60.0).clamp(80.0, 260.0)
            };
            let mut val = if numbers {
                env.numbers(&format!("Option{i}.Value"), value, 22.0, "Text")
            } else {
                let mut t = env.text(&format!("Option{i}.Value"), value, 15.0, 600, "Text");
                call(&mut t, "maxwidth", &[vw]);
                t
            };
            call(&mut val, "xy", &[x0 + 22.0 + vw / 2.0, mid]);
            c.push(val);
            c.push(left(
                env.text(&format!("Option{i}.Up"), "▶", 14.0, 400, "Accent"),
                x0 + 22.0 + vw + 8.0,
                mid,
            ));
            x0 + 22.0 + vw + 30.0
        };
        match &o.kind {
            OptionKind::Choices(choices) => {
                let total: f32 = choices
                    .iter()
                    .map(|ch| look::mono_width(ch, 15.0) + 16.0)
                    .sum::<f32>()
                    - 16.0;
                if total <= room {
                    let mut x = x0;
                    for (j, ch) in choices.iter().enumerate() {
                        let chosen = j == o.index;
                        let cw = look::mono_width(ch, 15.0);
                        let t = env.text(
                            &format!("Option{i}.Choice{j}"),
                            ch,
                            15.0,
                            if chosen { 600 } else { 400 },
                            if chosen { "Text" } else { "Faint" },
                        );
                        c.push(left(t, x, mid));
                        if chosen {
                            let mut cur = look::component(
                                &*env.look,
                                "OptionRow.Cursor",
                                &Spec::new([cw, 2.0], ""),
                            );
                            cur.name = format!("Option{i}.Cursor");
                            call(&mut cur, "xy", &[x + cw / 2.0, mid + 12.0]);
                            c.push(cur);
                        }
                        x += cw + 16.0;
                    }
                    // What it says beside them (a plugin's state), where
                    // there is room.
                    let room = w - x - 12.0;
                    if !o.note.is_empty() && room >= 40.0 {
                        let mut n =
                            env.text(&format!("Option{i}.Note"), &o.note, 13.0, 400, "Muted");
                        call(&mut n, "maxwidth", &[room]);
                        ellipsize(&mut n);
                        c.push(left(n, x, mid));
                    }
                } else {
                    // Too many for the row: one at a time.
                    let end = stepper(&mut c, o.value(), false);
                    if !o.note.is_empty() {
                        let mut n =
                            env.text(&format!("Option{i}.Note"), &o.note, 13.0, 400, "Muted");
                        call(&mut n, "maxwidth", &[(w - end - 12.0).max(40.0)]);
                        ellipsize(&mut n);
                        c.push(left(n, end, mid));
                    }
                }
            }
            OptionKind::Stepper(values) => {
                let v = values.get(o.index).map_or("", String::as_str);
                let end = stepper(&mut c, v, true);
                if !o.note.is_empty() {
                    let mut n = env.text(&format!("Option{i}.Note"), &o.note, 13.0, 400, "Muted");
                    call(&mut n, "maxwidth", &[(w - end - 12.0).max(40.0)]);
                    c.push(left(n, end, mid));
                }
            }
            OptionKind::Slider(values) => {
                // The track, its fill and knob, the value and the note.
                let tw = (room - 190.0).clamp(80.0, 320.0);
                let f = if values.len() > 1 {
                    o.index as f32 / (values.len() - 1) as f32
                } else {
                    0.0
                };
                c.push(quad_at(
                    &format!("Option{i}.Track"),
                    [tw + 16.0, ROW - 8.0],
                    [0.0, 0.0, 0.0, 0.004],
                    [x0 + tw / 2.0, mid],
                ));
                let line = env.color("Line2");
                let mut track = quad("", [tw, 4.0], line);
                call(&mut track, "cornerradius", &[2.0]);
                call(&mut track, "xy", &[x0 + tw / 2.0, mid]);
                c.push(track);
                if f > 0.0 {
                    let mut fill = quad(
                        &format!("Option{i}.Fill"),
                        [tw * f, 4.0],
                        env.color("Accent"),
                    );
                    call(&mut fill, "cornerradius", &[2.0]);
                    call(&mut fill, "xy", &[x0 + tw * f / 2.0, mid]);
                    c.push(fill);
                }
                let mut knob = quad(&format!("Option{i}.Knob"), [8.0, 18.0], env.color("Text"));
                call(&mut knob, "cornerradius", &[4.0]);
                call(&mut knob, "xy", &[x0 + tw * f, mid]);
                c.push(knob);
                let v = values.get(o.index).map_or("", String::as_str);
                let mut val = env.numbers(&format!("Option{i}.Value"), v, 22.0, "Text");
                call(&mut val, "xy", &[x0 + tw + 20.0 + 40.0, mid]);
                c.push(val);
                let end = x0 + tw + 20.0 + 90.0;
                if !o.note.is_empty() {
                    let mut n = env.text(&format!("Option{i}.Note"), &o.note, 13.0, 400, "Muted");
                    call(&mut n, "maxwidth", &[(w - end - 12.0).max(40.0)]);
                    c.push(left(n, end, mid));
                }
            }
            OptionKind::Actions(buttons) => {
                // Buttons from the row's right end, what it says left of
                // them.
                let mut bx = w - 10.0;
                let mut placed = Vec::new();
                for (j, b) in buttons.iter().enumerate().rev() {
                    let bw = look::mono_width(b, 14.0) + 24.0;
                    let mut a = look::component(&*env.look, "Button", &Spec::new([bw, 30.0], b));
                    a.name = format!("Option{i}.Button{j}");
                    call(&mut a, "xy", &[bx - bw / 2.0, mid]);
                    let lit = i == self.focus && j == o.index && !self.preview_focused;
                    crate::widgets::play(&mut a, if lit { "GainFocus" } else { "LoseFocus" });
                    a.finish_tweening();
                    placed.push(a);
                    bx -= bw + 8.0;
                }
                if !o.note.is_empty() {
                    let from = if o.label.is_empty() { 16.0 } else { x0 };
                    let mut n = env.text(&format!("Option{i}.Note"), &o.note, 13.0, 400, "Muted");
                    call(&mut n, "maxwidth", &[(bx - from - 4.0).max(40.0)]);
                    ellipsize(&mut n);
                    c.push(left(n, from, mid));
                }
                c.extend(placed);
            }
        }
        frame(&format!("Option{i}.Values"), c)
    }

    /// Row `o` opens a chooser (`super::chooser`): where the screen has a
    /// shell to open it.
    fn has_chooser(&self, o: &OptionDef) -> bool {
        self.shell.is_some() && self.data.choosers.contains(&o.id)
    }

    /// The mark of a row that opens a chooser, at `at` in the row: four
    /// small tiles, the choices side by side; a tap on it opens it.
    fn chooser_mark(&self, i: usize, at: [f32; 2]) -> Actor {
        let env = &self.env;
        let color = env.color("Muted");
        let mut parts = vec![quad("", [MARK - 4.0, ROW - 8.0], [0.0, 0.0, 0.0, 0.004])];
        for (dx, dy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let mut q = quad("", [6.0, 6.0], color);
            call(&mut q, "cornerradius", &[1.5]);
            call(&mut q, "xy", &[dx * 4.5, dy * 4.5]);
            parts.push(q);
        }
        let mut mark = frame(&format!("Option{i}.Chooser"), parts);
        call(&mut mark, "xy", &at);
        mark
    }

    /// Where a chooser goes: the whole area between the header and the
    /// footer (on a compact screen, which has none, from the sections'
    /// strip down), the field preview's panel covered (round CH3: the
    /// room goes to the tiles).
    fn chooser_area(&self) -> super::chooser::Area {
        let p = self.places;
        let [w, h] = p.screen;
        let upright = p.compact && w < h;
        let top = p.rows[1];
        let panel = if p.compact {
            // Over the sections' strip too: a phone has little height.
            let m = 12.0;
            let top = p.sections[1].min(top);
            [m, top, w - 2.0 * m, h - m - top]
        } else {
            let m = self.env.metric("Margin", 32.0);
            let bottom = h - self.env.metric("Footer.Height", 40.0) - 8.0;
            [m, top, w - 2.0 * m, bottom - top]
        };
        super::chooser::Area {
            screen: p.screen,
            zoom: p.zoom,
            panel,
            upright,
        }
    }

    /// Opens row `i`'s chooser where it has one: whether it did.
    fn open_chooser(&mut self, i: usize, cx: &mut Cx) -> bool {
        let Some(o) = self.options().get(i) else {
            return false;
        };
        if !self.has_chooser(o) {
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

    /// Scrolls the rows so the focused one shows (with its heading).
    fn reveal(&mut self) {
        let (tops, total) = self.row_tops();
        let h = self.places.rows[3];
        let max = (total - ROW_GAP - h).max(0.0);
        if let Some(&top) = tops.get(self.focus) {
            let above = if self.focus == 0 {
                // The first row with all above it.
                top
            } else {
                self.above(&self.options()[self.focus])
            };
            if top - above < self.scroll {
                self.scroll = top - above;
            }
            if top + ROW > self.scroll + h {
                self.scroll = top + ROW - h;
            }
        }
        self.scroll = self.scroll.clamp(0.0, max);
    }

    fn scroll_by(&mut self, dy: f32, root: &mut Actor) {
        let (_, total) = self.row_tops();
        let max = (total - ROW_GAP - self.places.rows[3]).max(0.0);
        let to = (self.scroll + dy).clamp(0.0, max);
        if to != self.scroll {
            self.scroll = to;
            if let Some(r) = hit::find_mut(root, "Rows") {
                call(r, "y", &[-self.scroll]);
            }
            self.env.state.borrow_mut().scroll = self.scroll;
        }
    }

    fn refresh(&mut self, root: &mut Actor) {
        self.reveal();
        let fresh = self.rows_actor();
        if let Some(r) = hit::find_mut(root, "RowsClip") {
            super::refill(r, fresh);
        }
        let fresh = self.sections_actor();
        if let Some(r) = hit::find_mut(root, "Sections") {
            super::refill(r, fresh);
        }
        if let Some(fresh) = self.preview_selector()
            && let Some(selector) = hit::find_mut(root, "PreviewLayout")
        {
            super::refill(selector, fresh);
        }
        self.describe_selected(root);
        self.show_saved(root);
        if let Some(p) = hit::find_mut(root, "Preview") {
            crate::widgets::set_text(p, "Title", &self.data.preview);
        }
        self.publish();
    }

    /// What the header says beside it: the last action's notice, else that
    /// changes are saved as they are made (not on a phone).
    fn show_saved(&self, root: &mut Actor) {
        if let Some(n) = hit::find_mut(root, "Saved") {
            let text: String = if self.data.notice.is_empty() {
                if self.places.compact {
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

    /// The focused row moved from row `from`: those two rows relit, the
    /// list scrolled to show it and the description changed, the rest
    /// (rows, sections, the preview) as they were.
    fn move_focus(&mut self, from: usize, root: &mut Actor) {
        self.reveal();
        for i in [from, self.focus] {
            let selected = i == self.focus && !self.preview_focused;
            let Some(row) = hit::find_mut(root, &format!("Option{i}")) else {
                continue;
            };
            crate::widgets::play(row, if selected { "Select" } else { "Deselect" });
            if let Some(OptionDef {
                kind: OptionKind::Actions(buttons),
                index,
                ..
            }) = self.options().get(i)
            {
                for j in 0..buttons.len() {
                    if let Some(b) = hit::find_mut(row, &format!("Option{i}.Button{j}")) {
                        crate::widgets::play(
                            b,
                            if selected && j == *index {
                                "GainFocus"
                            } else {
                                "LoseFocus"
                            },
                        );
                    }
                }
            }
            row.finish_tweening();
        }
        if let Some(r) = hit::find_mut(root, "Rows") {
            call(r, "y", &[-self.scroll]);
        }
        self.describe_selected(root);
        self.publish();
    }

    /// The focused option's name and sentence in the description.
    fn describe_selected(&self, root: &mut Actor) {
        let (label, description) = self
            .selected_option()
            .map(|o| {
                let label = if o.label.is_empty() {
                    o.heading.clone().unwrap_or_default()
                } else {
                    o.label.clone()
                };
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
        let mut lines = super::dialog::wrap_lines(description, dw - 40.0, size);
        if lines.len() > room {
            lines.truncate(room);
            if let Some(l) = lines.last_mut() {
                l.push('…');
            }
        }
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
        // A row to focus (a section's Show, a find's result): its section,
        // from the home too.
        let to_section = data.focus.is_some() && self.view == View::Home;
        if to_section {
            self.view = View::Section;
        }
        // New rows: the find's index is made again when it is used.
        if self.home.index.is_some() && data.index.is_none() {
            self.home.index = None;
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
            self.preview_focused = false;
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
        if to_section {
            self.scroll = 0.0;
            self.swap_view(root, cx);
            cx.focus("RowsClip");
        } else if self.view == View::Home {
            self.home_refresh(root, cx);
        } else {
            self.refresh(root);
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

    /// Moves the focused row's (or the preview selector's) value by
    /// `by`, stopping at the ends.
    fn open_more(&self, cx: &mut Cx) {
        let mut items: Vec<_> = self
            .data
            .sections
            .iter()
            .enumerate()
            .map(|(i, s)| (format!("Section{i}"), s.name.clone()))
            .collect();
        if self.data.preview_layout.is_some() && self.view == View::Section {
            items.push(("PreviewLayout".into(), m::more_preview_layout().into()));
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

    fn change(&mut self, by: i32, root: &mut Actor, cx: &mut Cx) {
        self.change_in(self.preview_focused, by, false, root, cx);
    }

    /// Cycles the preview's layout by `by`, on past the ends (the P key,
    /// from anywhere on the screen).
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
        let to = o.stepped(by, wrap);
        if to == o.index {
            return;
        }
        o.index = to;
        let o = o.clone();
        if matches!(o.kind, OptionKind::Actions(_)) {
            // Moving between buttons changes nothing.
            self.refresh(root);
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
            None => self.refresh(root),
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

    fn set_section(&mut self, i: usize, root: &mut Actor) {
        if i >= self.data.sections.len() {
            return;
        }
        self.section = i;
        self.home.tile = i;
        home::remember(self.data.sections.get(i).map(|s| s.id.as_str()));
        self.preview_focused = false;
        self.focus = 0;
        self.scroll = 0.0;
        self.tabs_follow = true;
        self.rail_follow = true;
        self.refresh(root);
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

    /// The preview's place in the surface's pixels, when shown.
    fn preview_rect(&self, cx: &Cx) -> Option<[f32; 4]> {
        let [x, y, w, h] = self.places.preview?;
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
        let Some([_, _, w, h]) = self.places.preview else {
            return;
        };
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
            return;
        }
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
    }

    /// The row and button a target is on (`Option3.Button1`).
    /// A pointer on a slider's track: pressed, it sets the value where it
    /// is and follows the drag (the rows do not scroll meanwhile); let go,
    /// it ends.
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
                self.preview_focused = false;
                if i != self.focus {
                    self.focus = i;
                    self.refresh(root);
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
            self.change(to - at as i32, root, cx);
        }
        if matches!(gesture, Gesture::Tap | Gesture::DragEnd { .. }) {
            self.sliding = None;
        }
        Some(Handled::Yes)
    }

    fn row_of(t: &hit::Target) -> Option<(usize, &str)> {
        t.chain.iter().find_map(|name| {
            let rest = name.strip_prefix("Option")?;
            let (i, what) = rest.split_once('.').unwrap_or((rest, ""));
            Some((i.parse().ok()?, what))
        })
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
        if focused.is_some_and(|f| f == "RowsClip" || f.starts_with("Option")) {
            Some(format!("Option{}", self.focus))
        } else {
            focused.map(str::to_owned)
        }
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    /// A pointer over what a tap acts on in a row: a choice, a button, a
    /// stepper's arrow, the slider (not the rest of the row, which a tap
    /// only focuses).
    fn cursor(&self, target: &hit::Target) -> Option<crate::request::Cursor> {
        if self.view == View::Home {
            return self.home_cursor(target);
        }
        let (_, what) = Self::row_of(target)?;
        let acts = what.starts_with("Choice")
            || what.starts_with("Button")
            || matches!(what, "Down" | "Up" | "Track" | "Knob" | "Fill" | "Chooser");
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
        usize::from(self.view == View::Section)
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.env.state.borrow_mut().over += 1;
        self.place(cx.viewport().screen);
        let mut root = self.build_tree(cx);
        self.attach_texture(&mut root, cx);
        self.refresh(&mut root);
        self.told = None;
        root
    }

    fn animating(&self) -> bool {
        self.live.animating(&self.env)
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
        let mut v = vec![Focusable::new_list("RowsClip")];
        if self.data.preview_layout.is_some() {
            v.push(Focusable::new("PreviewLayout"));
        }
        let mut more = Focusable::new("More");
        more.down = Some("RowsClip".into());
        v.push(more);
        v.push(Focusable::new("Back"));
        if !self.places.compact {
            v.push(Focusable::new("Link.Back"));
            if self.can_calibrate() {
                v.push(Focusable::new("Link.Calibrate"));
            }
        }
        v.extend((0..self.data.sections.len()).map(|i| Focusable::new(format!("Section{i}"))));
        v
    }

    fn shown(&mut self, shown: bool, _root: &mut Actor, _cx: &mut Cx) {
        // The screen over it may have stopped or replaced the field
        // texture: the preview's place told again once it shows.
        if shown {
            self.told = None;
        }
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        if !cx.is_current_screen() {
            return;
        }
        self.live.tick(root, "Wordmark", &self.env, cx);
        let vp = cx.viewport().screen;
        let before = (self.places, self.home.places);
        self.place(vp);
        if (self.places, self.home.places) != before {
            let left = root.tween_time_left();
            *root = self.build_tree(cx);
            self.attach_texture(root, cx);
            self.refresh(root);
            super::relaid(root, left, cx);
        }
        if self.env.state.borrow().screen != "options" {
            self.publish();
        }
        // The field preview is covered while a chooser is open: neither
        // drawn nor advanced (round CH3).
        let covered = self.env.state.borrow().chooser.is_some();
        if covered {
            self.chooser_place.0.set(self.chooser_area());
        }
        // The home shows no field preview.
        let rect = if covered || self.view == View::Home {
            None
        } else {
            self.preview_rect(cx)
        };
        self.tell(rect, cx);
        // Once Options has been up a second with no input, the choosers'
        // renderers made ahead, so that the first chooser makes none as
        // it opens.
        if !self.warmed && !covered && self.shell.is_some() {
            let since = *self.shown_at.get_or_insert(cx.time());
            if cx.time() - since >= WARM_AFTER {
                self.warmed = true;
                cx.request(UiRequest::Stills(super::chooser::Stills::warm()));
            }
        }
    }

    fn message(&mut self, m: &Message, root: &mut Actor, cx: &mut Cx) {
        if m.name == crate::controller_hints::CHANGED {
            let left = root.tween_time_left();
            *root = self.build_tree(cx);
            self.attach_texture(root, cx);
            self.refresh(root);
            super::relaid(root, left, cx);
        }
        if let Some(id) = super::menu_pick(m, "Options.More") {
            self.input(&Input::Activate { name: id.into() }, root, cx);
        }
        if m.name == OPTIONS_CHANGED
            && let Some(d) = self.feed.as_ref().and_then(|f| f.borrow_mut().take())
        {
            self.set_data(d, root, cx);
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
        let n = self.options().len();
        let on_rows = cx.focused().is_none_or(|f| f == "RowsClip");
        let on_preview = cx.focused() == Some("PreviewLayout");
        if let Some(h) = self.slide(input, root, cx) {
            return h;
        }
        if let Input::Focus { to: Some(to), .. } = input {
            self.show_rail_item(to, root);
        }
        match input {
            Input::Menu { action, repeat } => match action {
                MenuAction::Up | MenuAction::Down if on_preview => {
                    self.preview_focused = false;
                    cx.focus("RowsClip");
                    self.refresh(root);
                    Handled::Yes
                }
                // A fresh Up on the first row goes on up: on a phone to
                // the sections' tabs above, otherwise (and from the top
                // bar) past the top, to the app's notices.
                MenuAction::Up if on_rows && self.focus == 0 && !repeat => {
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
                MenuAction::Up if on_rows => {
                    let from = self.focus;
                    self.focus = from.saturating_sub(1);
                    self.move_focus(from, root);
                    Handled::Yes
                }
                MenuAction::Down
                    if on_rows
                        && self.focus + 1 >= n
                        && !repeat
                        && self.data.preview_layout.is_some() =>
                {
                    self.preview_focused = true;
                    cx.focus("PreviewLayout");
                    self.refresh(root);
                    Handled::Yes
                }
                MenuAction::Down if on_rows => {
                    let from = self.focus;
                    self.focus = (from + 1).min(n.saturating_sub(1));
                    self.move_focus(from, root);
                    Handled::Yes
                }
                MenuAction::Left if on_rows || on_preview => {
                    self.change(-1, root, cx);
                    Handled::Yes
                }
                MenuAction::Right if on_rows || on_preview => {
                    self.change(1, root, cx);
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
                    self.set_section(next, root);
                    cx.focus("RowsClip");
                    Handled::Yes
                }
                // Back to the home, on this section's tile.
                MenuAction::Back => {
                    self.go_home(root, cx);
                    Handled::Yes
                }
                MenuAction::Start if on_preview => {
                    self.change(1, root, cx);
                    Handled::Yes
                }
                MenuAction::Start if on_rows => {
                    let actions = self
                        .options()
                        .get(self.focus)
                        .and_then(|o| matches!(o.kind, OptionKind::Actions(_)).then_some(o.index));
                    match actions {
                        Some(b) => self.press(self.focus, b, root, cx),
                        // A row with a chooser opens it.
                        None if self.open_chooser(self.focus, cx) => {}
                        None => self.change(1, root, cx),
                    }
                    Handled::Yes
                }
                _ => Handled::No,
            },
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
            } if t.within("PreviewLayout") => {
                self.preview_focused = true;
                cx.focus("PreviewLayout");
                self.change(
                    if t.within("PreviewLayout.Down") {
                        -1
                    } else {
                        1
                    },
                    root,
                    cx,
                );
                self.refresh(root);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } => {
                // A choice, a stepper's arrow, a button, or a row.
                let Some((i, what)) = Self::row_of(t) else {
                    return Handled::No;
                };
                let what = what.to_string();
                if i >= n {
                    return Handled::No;
                }
                self.preview_focused = false;
                if i != self.focus {
                    self.focus = i;
                    self.refresh(root);
                }
                cx.focus("RowsClip");
                if let Some(j) = what
                    .strip_prefix("Choice")
                    .and_then(|j| j.parse::<i32>().ok())
                {
                    let at = self.options().get(i).map_or(0, |o| o.index as i32);
                    self.change(j - at, root, cx);
                } else if let Some(j) = what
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
                        self.refresh(root);
                    }
                    self.press(i, j, root, cx);
                } else if what == "Down" {
                    self.change(-1, root, cx);
                } else if what == "Up" {
                    self.change(1, root, cx);
                } else if matches!(what.as_str(), "Chooser" | "Label" | "Title" | "Value" | "") {
                    // The mark, the label or the value of a row with a
                    // chooser opens it (elsewhere a tap focuses the row).
                    self.open_chooser(i, cx);
                }
                Handled::Yes
            }
            Input::Activate { name } => {
                if name == "More" {
                    self.open_more(cx);
                } else if let Some(i) = name.strip_prefix("Section").and_then(|n| n.parse().ok()) {
                    self.set_section(i, root);
                    // On to its rows, as Tab does.
                    cx.focus("RowsClip");
                } else if name == "Link.Back" || name == "Back" {
                    self.go_home(root, cx);
                } else if name == "Link.Calibrate" {
                    self.calibrate(cx);
                } else if name == LEVEL_ITEM {
                    self.flip_level(root, cx);
                } else if name == "PreviewLayout" {
                    self.preview_focused = true;
                    self.change(1, root, cx);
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
                    && k.key.eq_ignore_ascii_case("p")
                    && self.data.preview_layout.is_some() =>
            {
                // P cycles the preview's layout from anywhere on the
                // screen (Shift+P backwards); the focus stays put.
                self.cycle_preview(if k.modifiers.shift { -1 } else { 1 }, root, cx);
                Handled::Yes
            }
            // The rows' frame took or lost focus: its commands reached
            // every button in it; only the lit one shows so.
            Input::Focus { from, to }
                if [from.as_deref(), to.as_deref()]
                    .iter()
                    .any(|f| matches!(f, Some("RowsClip" | "PreviewLayout"))) =>
            {
                self.preview_focused = to.as_deref() == Some("PreviewLayout");
                self.refresh(root);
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
