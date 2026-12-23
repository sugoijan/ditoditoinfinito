//! A page to read (plan `ui-core`, step 6.4): the credits and
//! calibration's menu. Headings, paragraphs, links, buttons and folded
//! sections ([`Block`]) in one column that scrolls, under the theme's
//! header (a back icon and the title on a compact screen).
//!
//! - **Keys**: Up and Down go from one link or button to the next,
//!   scrolling it into view (and scroll where there is none), Page Up and
//!   Page Down a page, Start opens the link (in the gesture), presses the
//!   button or unfolds the section, Back leaves.
//! - **Pointers**: a tap on a link, button or fold; a wheel or a drag
//!   scrolls.

use ddi_engine::MenuInput as HintAction;
use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use ddi_actor::{Actor, Kind};
use ddi_l10n::UiText;
use ddi_l10n::msg::{common, pages as pm};

use super::dialog::wrap_lines;
use super::{Env, footer, frame, ground, header, left};
use crate::gesture::Gesture;
use crate::hit;
use crate::look::{self, Spec, call, quad, quad_at};
use crate::message::Message;
use crate::nav::{Focusable, MenuAction};
use crate::request::UiRequest;
use crate::screen::{Cx, Handled, Input, Screen, TextChange};
use crate::widgets::field::{FieldEvent, SearchField};
use crate::widgets::scrollbar::Scrollbar;

/// Broadcast when the shell put a new page in the [`PageFeed`].
pub const PAGE_CHANGED: &str = "Page.Changed";

/// What a page holds.
#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    /// A section's title.
    Heading(String),
    /// An entry's title.
    Subheading(String),
    Text(String),
    Muted(String),
    /// Text kept as it is, line by line (flags, notices): data, not ours
    /// to translate, each line drawn as such.
    Mono(String),
    /// Opens `url` (in the gesture).
    Link {
        label: String,
        url: String,
    },
    /// Asks the shell ([`PageCall::Button`]).
    Button {
        id: String,
        label: String,
        primary: bool,
    },
    /// A folded section: its label, and what it shows unfolded.
    Fold {
        id: String,
        label: String,
        body: Vec<Block>,
    },
    Gap,
    /// Buttons side by side, each asking the shell
    /// ([`PageCall::Button`]), onto more lines where they do not fit.
    Actions(Vec<Action>),
    /// A line that asks the shell when pressed ([`PageCall::Button`]),
    /// drawn as a link is.
    Action {
        id: String,
        label: String,
    },
    /// A labeled field to type into: what is typed goes to the shell as
    /// it changes ([`PageCall::Field`]).
    Field {
        id: String,
        label: String,
        value: String,
        hint: String,
    },
    /// Something to heed, in the look's `Gold`.
    Note(String),
    /// Desktop's sign-in code, large on its plate ([`super::code_plate`]),
    /// `copied` saying Copied in place of Copy: pressed (a click, a tap,
    /// Enter, a pad's confirm), it asks the shell ([`PageCall::Button`]
    /// with `id`), which copies it.
    Code {
        id: String,
        code: String,
        copied: bool,
    },
    /// Blocks on an area of their own, the actor `Zone.<id>`: the shell
    /// finds it under what is dragged over the page, and lights it
    /// ([`PAGE_TARGET`]).
    Zone {
        id: String,
        body: Vec<Block>,
    },
    /// A line of text (and a muted one under it, `detail`; either may
    /// be left empty) with its buttons at the right, the text centered
    /// on them: an item of a list, each alike whatever buttons it has.
    Entry {
        text: String,
        detail: Option<String>,
        actions: Vec<Action>,
    },
    /// Two columns side by side, the second the wider, where the page is
    /// wide enough; else one after the other. Moving through the items
    /// goes down the first, then the second.
    Columns {
        left: Vec<Block>,
        right: Vec<Block>,
    },
}

impl Block {
    /// The blocks inside this one: a fold's (open or not), a zone's, the
    /// columns'.
    pub fn inner(&self) -> Vec<&Block> {
        match self {
            Block::Fold { body, .. } | Block::Zone { body, .. } => body.iter().collect(),
            Block::Columns { left, right } => left.iter().chain(right).collect(),
            _ => Vec::new(),
        }
    }

    fn inner_mut(&mut self) -> Vec<&mut Block> {
        match self {
            Block::Fold { body, .. } | Block::Zone { body, .. } => body.iter_mut().collect(),
            Block::Columns { left, right } => left.iter_mut().chain(right.iter_mut()).collect(),
            _ => Vec::new(),
        }
    }
}

/// A button of [`Block::Actions`].
#[derive(Clone, Debug, PartialEq)]
pub struct Action {
    pub id: String,
    pub label: String,
    pub primary: bool,
    /// Grayed out: it takes the focus and does nothing, as the start
    /// menu's Multiplayer does.
    pub off: bool,
    /// Drawn as this icon alone, square (its label where the look has
    /// no icons).
    pub icon: Option<Icon>,
}

/// An icon a button shows ([`Action::icon`]): a cell of the look's
/// `Page.Icons`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Play,
    Stop,
    /// See it: a scene, where something is shown being said.
    Eye,
}

impl Icon {
    /// Its cell in the look's atlas, of [`Icon::CELLS`] across.
    fn cell(self) -> usize {
        match self {
            Icon::Play => 0,
            Icon::Stop => 1,
            Icon::Eye => 2,
        }
    }

    /// The first of a stage's results' marks' cells, after these three:
    /// one a mark, in the marks' order (`ddi_library::announcer::BattleMark`).
    pub(crate) const MARKS: usize = 3;

    /// The atlas's cells across.
    pub(crate) const CELLS: usize = Self::MARKS + ddi_library::announcer::BattleMark::ALL.len();

    /// Cell `cell`'s part of the atlas, as a sprite's custom rectangle.
    pub(crate) fn cell_rect(cell: usize) -> [f32; 4] {
        let n = Self::CELLS as f32;
        [cell as f32 / n, 0.0, (cell + 1) as f32 / n, 1.0]
    }

    /// The atlas's texture, a cell drawn at most `side` long (none where
    /// the look has no icons).
    pub(crate) fn sheet(env: &Env, cx: &mut Cx, side: f32) -> Option<u32> {
        env.look
            .image("Page.Icons")
            .map(|source| cx.texture(source, side * Self::CELLS as f32))
    }

    /// A glyph for it, where the look has no icons.
    fn glyph(self) -> &'static str {
        match self {
            Icon::Play => "▶",
            Icon::Stop => "■",
            Icon::Eye => "◉",
        }
    }
}

impl Action {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Action {
        Action {
            id: id.into(),
            label: label.into(),
            primary: false,
            off: false,
            icon: None,
        }
    }

    /// A square button showing `icon` alone.
    pub fn icon(id: impl Into<String>, icon: Icon) -> Action {
        Action {
            icon: Some(icon),
            ..Action::new(id, icon.glyph())
        }
    }

    /// Its width in a row of buttons.
    fn width(&self) -> f32 {
        match self.icon {
            Some(_) => ACTION_H,
            None => action_width(&self.label, self.primary),
        }
    }

    pub fn primary(mut self) -> Action {
        self.primary = true;
        self
    }

    /// Grayed out when `off` ([`Action::off`]).
    pub fn off(mut self, off: bool) -> Action {
        self.off = off;
        self
    }
}

/// Broadcast with `Zone` (a [`Block::Zone`]'s id, empty for none): the
/// zone lit, as files are dragged over it.
pub const PAGE_TARGET: &str = "Page.Target";

/// A page: its title and its blocks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageDoc {
    pub title: PageTitle,
    pub blocks: Vec<Block>,
}

/// A page's title, as a compact screen shows it beside its back icon and
/// as the header shows it: in capitals where the language has them,
/// written so in its message (code never changes case,
/// `locales/README.md`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageTitle {
    pub text: String,
    /// The header's, written in capitals where the language has them.
    pub heading: String,
}

impl PageTitle {
    pub fn new(text: impl Into<String>, heading: impl Into<String>) -> PageTitle {
        PageTitle {
            text: text.into(),
            heading: heading.into(),
        }
    }
}

/// What a page asks of its shell.
#[derive(Clone, Debug, PartialEq)]
pub enum PageCall {
    Button(String),
    /// A field's text, as typed.
    Field {
        id: String,
        text: String,
    },
    Leave,
}

/// Carries a call out, in the input's handler; the page as it is now,
/// when it changed.
pub type PageShell = Rc<dyn Fn(PageCall, &mut Cx) -> Option<PageDoc>>;

/// A new page from the shell (loaded later), with [`PAGE_CHANGED`].
pub type PageFeed = Rc<RefCell<Option<PageDoc>>>;

/// Where a page is: its folds open, how far it is scrolled, the item
/// focused. A page given one ([`PageScreen::with_place`]) keeps it current
/// and opens there, so that one shown again after its screen went (the
/// announcer studio after a scene on the play route) is where it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PagePlace {
    pub open: HashSet<String>,
    pub scroll: f32,
    /// The item focused, as the page's debug state names it
    /// (`button:hear:gameplay ready`).
    pub focused: Option<String>,
}

pub type SharedPlace = Rc<RefCell<PagePlace>>;

/// One drawn line of the column.
#[derive(Clone, Debug)]
struct Row {
    y: f32,
    h: f32,
    /// Its right edge: the column's, or its side's of [`Block::Columns`].
    right: f32,
    kind: RowKind,
}

#[derive(Clone, Debug)]
enum RowKind {
    Text {
        text: String,
        size: f32,
        weight: u16,
        color: &'static str,
        indent: f32,
    },
    /// Part of interactive item `item`.
    Item {
        item: usize,
        text: String,
        indent: f32,
    },
    /// A button, `indent` from the column's left, as tall as its row.
    Button {
        item: usize,
        label: String,
        primary: bool,
        off: bool,
        icon: Option<Icon>,
        indent: f32,
    },
    /// A field: its label, then its box.
    Field {
        item: usize,
        id: String,
        label: String,
        indent: f32,
    },
    /// A zone's area, as tall as its row, under its blocks' rows.
    Zone { id: String, indent: f32 },
    /// A sign-in code's plate ([`Block::Code`]), `indent` from the
    /// column's left.
    Code {
        item: usize,
        code: String,
        copied: bool,
        indent: f32,
    },
}

/// A sign-in code's plate's widest ([`Block::Code`]): a dialog's body's.
const CODE_W: f32 = 472.0;

/// What a focusable item does.
#[derive(Clone, Debug, PartialEq)]
enum Item {
    Link(String),
    Button(String),
    /// A button grayed out: focused, never pressed.
    Off(String),
    Fold(String),
    Field(String),
}

/// A field's label's width, and its box's height.
const FIELD_LABEL: f32 = 120.0;
const FIELD_H: f32 = 36.0;
/// A button's height in a row of them, and the gaps around it.
const ACTION_H: f32 = 32.0;
const ACTION_GAP: f32 = 8.0;
/// A zone's padding.
const ZONE_PAD: f32 = 12.0;
/// [`Block::Columns`] side by side from this width, the first this share
/// of it, the gap between them.
const COLUMNS_FROM: f32 = 560.0;
const COLUMNS_SHARE: f32 = 0.45;
const COLUMNS_GAP: f32 = 20.0;

/// A button's width in a row of them (a primary one's label is larger).
fn action_width(label: &str, primary: bool) -> f32 {
    look::mono_width(label, if primary { 18.0 } else { 14.0 }) + 32.0
}

pub struct PageScreen {
    /// The header's wordmark's clock.
    live: super::Live,
    env: Env,
    name: String,
    doc: PageDoc,
    shell: Option<PageShell>,
    feed: Option<PageFeed>,
    open: HashSet<String>,
    /// The layout's size, its zoom, compact.
    screen: [f32; 2],
    zoom: f32,
    compact: bool,
    column: [f32; 4],
    rows: Vec<Row>,
    items: Vec<Item>,
    /// Each item's zone, by its row's index: a focused item lights its
    /// zone's card as a whole.
    item_zone: Vec<Option<usize>>,
    focus: Option<usize>,
    /// The link a controller pressed and the browser would not open (it
    /// opens one only from a key or a tap): its row says so.
    gesture_hint: Option<usize>,
    scroll: f32,
    /// Dragging the scrollbar's thumb: where it was grabbed (from its
    /// top).
    bar: Option<f64>,
    /// The fields, by id: what is typed in them, kept across new docs.
    fields: std::collections::HashMap<String, SearchField>,
    /// The zone lit ([`PAGE_TARGET`]).
    target: Option<String>,
    /// The field being typed into.
    typing: Option<String>,
    /// Kept current, and opened at ([`PagePlace`]).
    place: Option<SharedPlace>,
    /// The look's icons' texture ([`Icon`]), once asked for.
    icons: Option<u32>,
    /// The id of its button that opens Settings (calibration's menu),
    /// which the settings shortcut presses ([`Screen::settings_target`]).
    settings_button: Option<String>,
    /// Its column alone at this place, inside another frame
    /// ([`PageColumn`]): no ground, bars or debug state of its own.
    inset: Option<[f32; 4]>,
}

/// What the settings shortcut activates on a page with a Settings button.
const SETTINGS_TARGET: &str = "Page.Settings";

const LINE: f32 = 6.0;
/// The scrollbar's width, and its gap from the column.
const BAR: f32 = 6.0;
const BAR_GAP: f32 = 14.0;

impl PageScreen {
    pub fn new(env: Env, name: &str, doc: PageDoc) -> PageScreen {
        PageScreen {
            live: Default::default(),
            env,
            name: name.into(),
            doc,
            shell: None,
            feed: None,
            open: HashSet::new(),
            screen: super::DESIGN,
            zoom: 1.0,
            compact: false,
            column: [0.0; 4],
            rows: Vec::new(),
            items: Vec::new(),
            item_zone: Vec::new(),
            focus: None,
            gesture_hint: None,
            scroll: 0.0,
            bar: None,
            fields: Default::default(),
            target: None,
            typing: None,
            place: None,
            icons: None,
            settings_button: None,
            inset: None,
        }
    }

    /// Opens at `place`, and keeps it current.
    pub fn with_place(mut self, place: SharedPlace) -> PageScreen {
        self.place = Some(place);
        self
    }

    /// Focuses the button `id` (an action), where it is on the page:
    /// what a press of Enter or Start then means.
    pub fn focus_button(&mut self, id: &str, root: &mut Actor, cx: &mut Cx) -> bool {
        let Some(i) = self
            .items
            .iter()
            .position(|it| matches!(it, Item::Button(b) if b == id))
        else {
            return false;
        };
        self.focus = Some(i);
        cx.focus("Column");
        self.rebuild_column(root);
        true
    }

    pub fn with_shell(mut self, shell: PageShell, feed: PageFeed) -> PageScreen {
        self.shell = Some(shell);
        self.feed = Some(feed);
        self
    }

    /// Its button `id` opens Settings: the settings shortcut and the
    /// Mac's menu item press it (calibration's menu).
    pub fn with_settings_button(mut self, id: &str) -> PageScreen {
        self.settings_button = Some(id.to_string());
        self
    }

    /// The item of its Settings button, where the page has it now.
    fn settings_item(&self) -> Option<usize> {
        let id = self.settings_button.as_deref()?;
        self.items
            .iter()
            .position(|it| matches!(it, Item::Button(b) if b == id))
    }

    /// As options ([`super::compact_fit`]).
    fn place(&mut self, vp: ddi_actor::screen::VirtualScreen) -> bool {
        let before = (self.screen, self.zoom);
        let (screen, zoom, compact) = super::compact_fit(&self.env, vp);
        self.screen = screen;
        self.zoom = zoom;
        self.compact = compact;
        let [w, h] = screen;
        self.column = if compact {
            [12.0, 60.0, w - 24.0, h - 72.0]
        } else {
            let cw = 880.0_f32.min(w - 64.0);
            let top = 88.0;
            let bottom = self.env.metric("Footer.Height", 40.0) + 12.0;
            [(w - cw) / 2.0, top, cw, h - top - bottom]
        };
        before != (self.screen, self.zoom)
    }

    /// The blocks as rows at the column's width, and the items.
    fn lay_out(&mut self) {
        let mut rows = Vec::new();
        let mut items = Vec::new();
        // In a dialog's column (clipped at its top), room above the first
        // item for the active outline's line and gap (round CR1b: the
        // credits' pop-ups cut it).
        let mut y = if self.inset.is_some() {
            self.env.metric("Active.Width", 3.0) + self.env.metric("Active.Gap", 3.0) + 1.0
        } else {
            0.0
        };
        let w = self.column[2];
        self.lay_blocks(&self.doc.blocks, 0.0, w, &mut y, &mut rows, &mut items);
        self.item_zone = vec![None; items.len()];
        for (z, zone) in rows.iter().enumerate() {
            if !matches!(zone.kind, RowKind::Zone { .. }) {
                continue;
            }
            for r in &rows {
                if let RowKind::Item { item, .. }
                | RowKind::Button { item, .. }
                | RowKind::Code { item, .. }
                | RowKind::Field { item, .. } = r.kind
                    && r.y >= zone.y
                    && r.y + r.h <= zone.y + zone.h
                {
                    self.item_zone[item] = Some(z);
                }
            }
        }
        self.rows = rows;
        self.items = items;
        if self.focus.is_some_and(|f| f >= self.items.len()) {
            self.focus = None;
        }
        self.sync_fields();
    }

    fn lay_blocks(
        &self,
        blocks: &[Block],
        indent: f32,
        w: f32,
        y: &mut f32,
        rows: &mut Vec<Row>,
        items: &mut Vec<Item>,
    ) {
        let width = w - indent;
        let text = |rows: &mut Vec<Row>,
                    y: &mut f32,
                    s: &str,
                    size: f32,
                    weight: u16,
                    color: &'static str| {
            for l in wrap_lines(s, width, size) {
                let h = size + LINE;
                rows.push(Row {
                    y: *y,
                    h,
                    right: w,
                    kind: RowKind::Text {
                        text: l,
                        size,
                        weight,
                        color,
                        indent,
                    },
                });
                *y += h;
            }
        };
        for b in blocks {
            match b {
                Block::Heading(s) => {
                    *y += 18.0;
                    text(rows, y, s, 20.0, 700, "Text");
                    *y += 6.0;
                }
                Block::Subheading(s) => {
                    *y += 10.0;
                    text(rows, y, s, 16.0, 700, "Text");
                    *y += 2.0;
                }
                Block::Text(s) => {
                    text(rows, y, s, 14.0, 400, "Text");
                    *y += 6.0;
                }
                Block::Muted(s) => {
                    text(rows, y, s, 13.0, 400, "Muted");
                    *y += 4.0;
                }
                Block::Mono(s) => {
                    for l in s.lines() {
                        let l = if l.trim().is_empty() {
                            " ".into()
                        } else {
                            String::from(UiText::data(l))
                        };
                        text(rows, y, &l, 12.0, 400, "Muted");
                    }
                    *y += 6.0;
                }
                Block::Gap => *y += 12.0,
                Block::Link { label, url } => {
                    let item = items.len();
                    items.push(Item::Link(url.clone()));
                    for l in wrap_lines(label, width, 14.0) {
                        rows.push(Row {
                            y: *y,
                            h: 14.0 + LINE + 4.0,
                            right: w,
                            kind: RowKind::Item {
                                item,
                                text: l,
                                indent,
                            },
                        });
                        *y += 14.0 + LINE + 4.0;
                    }
                    *y += 2.0;
                }
                Block::Button { id, label, primary } => {
                    let item = items.len();
                    items.push(Item::Button(id.clone()));
                    *y += 4.0;
                    rows.push(Row {
                        y: *y,
                        h: 40.0,
                        right: w,
                        kind: RowKind::Button {
                            item,
                            label: label.clone(),
                            primary: *primary,
                            off: false,
                            icon: None,
                            indent,
                        },
                    });
                    *y += 48.0;
                }
                Block::Fold { id, label, body } => {
                    let item = items.len();
                    items.push(Item::Fold(id.clone()));
                    let open = self.open.contains(id);
                    rows.push(Row {
                        y: *y,
                        h: 24.0,
                        right: w,
                        kind: RowKind::Item {
                            item,
                            text: format!("{} {label}", if open { "▾" } else { "▸" }),
                            indent,
                        },
                    });
                    *y += 26.0;
                    if open {
                        self.lay_blocks(body, indent + 16.0, w, y, rows, items);
                    }
                }
                Block::Actions(actions) => {
                    *y += 4.0;
                    let mut x = indent;
                    for a in actions {
                        let bw = a.width().min(width);
                        if x > indent && x + bw > w {
                            x = indent;
                            *y += ACTION_H + ACTION_GAP;
                        }
                        let item = items.len();
                        items.push(if a.off {
                            Item::Off(a.id.clone())
                        } else {
                            Item::Button(a.id.clone())
                        });
                        rows.push(Row {
                            y: *y,
                            h: ACTION_H,
                            right: w,
                            kind: RowKind::Button {
                                item,
                                label: a.label.clone(),
                                primary: a.primary,
                                off: a.off,
                                icon: a.icon,
                                indent: x,
                            },
                        });
                        x += bw + ACTION_GAP;
                    }
                    *y += ACTION_H + ACTION_GAP;
                }
                Block::Entry {
                    text,
                    detail,
                    actions,
                } => {
                    *y += 2.0;
                    let aw = actions.iter().map(Action::width).sum::<f32>()
                        + ACTION_GAP * actions.len().saturating_sub(1) as f32;
                    let tw = if actions.is_empty() {
                        width
                    } else {
                        (width - aw - ACTION_GAP).max(80.0)
                    };
                    // (An empty text: the detail alone.)
                    let mut lines: Vec<(String, f32, &'static str)> = if text.is_empty() {
                        Vec::new()
                    } else {
                        wrap_lines(text, tw, 14.0)
                            .into_iter()
                            .map(|l| (l, 14.0, "Text"))
                            .collect()
                    };
                    if let Some(d) = detail {
                        lines.extend(
                            wrap_lines(d, tw, 13.0)
                                .into_iter()
                                .map(|l| (l, 13.0, "Muted")),
                        );
                    }
                    let th: f32 = lines.iter().map(|(_, size, _)| size + LINE).sum();
                    let h = if actions.is_empty() {
                        th
                    } else {
                        th.max(ACTION_H)
                    };
                    let mut ty = *y + (h - th) / 2.0;
                    for (l, size, color) in lines {
                        rows.push(Row {
                            y: ty,
                            h: size + LINE,
                            right: indent + tw,
                            kind: RowKind::Text {
                                text: l,
                                size,
                                weight: 400,
                                color,
                                indent,
                            },
                        });
                        ty += size + LINE;
                    }
                    let mut x = w - aw;
                    for a in actions {
                        let item = items.len();
                        items.push(if a.off {
                            Item::Off(a.id.clone())
                        } else {
                            Item::Button(a.id.clone())
                        });
                        rows.push(Row {
                            y: *y,
                            h: ACTION_H,
                            right: w,
                            kind: RowKind::Button {
                                item,
                                label: a.label.clone(),
                                primary: a.primary,
                                off: a.off,
                                icon: a.icon,
                                indent: x,
                            },
                        });
                        x += a.width() + ACTION_GAP;
                    }
                    *y += h + 6.0;
                }
                Block::Action { id, label } => {
                    let item = items.len();
                    items.push(Item::Button(id.clone()));
                    for l in wrap_lines(label, width, 14.0) {
                        rows.push(Row {
                            y: *y,
                            h: 14.0 + LINE + 4.0,
                            right: w,
                            kind: RowKind::Item {
                                item,
                                text: l,
                                indent,
                            },
                        });
                        *y += 14.0 + LINE + 4.0;
                    }
                }
                Block::Field { id, label, .. } => {
                    let item = items.len();
                    items.push(Item::Field(id.clone()));
                    *y += 4.0;
                    rows.push(Row {
                        y: *y,
                        h: FIELD_H,
                        right: w,
                        kind: RowKind::Field {
                            item,
                            id: id.clone(),
                            label: label.clone(),
                            indent,
                        },
                    });
                    *y += FIELD_H + 6.0;
                }
                Block::Note(s) => {
                    text(rows, y, s, 13.0, 500, "Gold");
                    *y += 4.0;
                }
                Block::Code { id, code, copied } => {
                    let item = items.len();
                    items.push(Item::Button(id.clone()));
                    *y += 6.0;
                    rows.push(Row {
                        y: *y,
                        h: super::code_plate::CODE_H,
                        right: w,
                        kind: RowKind::Code {
                            item,
                            code: code.clone(),
                            copied: *copied,
                            indent,
                        },
                    });
                    *y += super::code_plate::CODE_H + 10.0;
                }
                Block::Zone { id, body } => {
                    *y += 6.0;
                    let at = rows.len();
                    let top = *y;
                    *y += ZONE_PAD - 8.0;
                    self.lay_blocks(body, indent + ZONE_PAD, w - ZONE_PAD, y, rows, items);
                    *y += ZONE_PAD;
                    rows.insert(
                        at,
                        Row {
                            y: top,
                            h: *y - top,
                            right: w,
                            kind: RowKind::Zone {
                                id: id.clone(),
                                indent,
                            },
                        },
                    );
                    *y += 6.0;
                }
                Block::Columns { left, right } => {
                    if right.is_empty() || width < COLUMNS_FROM {
                        self.lay_blocks(left, indent, w, y, rows, items);
                        self.lay_blocks(right, indent, w, y, rows, items);
                        continue;
                    }
                    let split = indent + ((width - COLUMNS_GAP) * COLUMNS_SHARE).round();
                    let (mut ly, mut ry) = (*y, *y);
                    self.lay_blocks(left, indent, split, &mut ly, rows, items);
                    self.lay_blocks(right, split + COLUMNS_GAP, w, &mut ry, rows, items);
                    *y = ly.max(ry);
                }
            }
        }
    }

    /// The fields the doc has, made or kept, their text the doc's but
    /// for the one being typed into.
    fn sync_fields(&mut self) {
        fn walk<'a>(blocks: &'a [Block], out: &mut Vec<(&'a str, &'a str, &'a str)>) {
            for b in blocks {
                match b {
                    Block::Field {
                        id, value, hint, ..
                    } => out.push((id, value, hint)),
                    b => {
                        for inner in b.inner() {
                            walk(std::slice::from_ref(inner), out);
                        }
                    }
                }
            }
        }
        let mut found = Vec::new();
        walk(&self.doc.blocks, &mut found);
        let look = self.env.look.clone();
        let mut fields = std::mem::take(&mut self.fields);
        for (id, value, hint) in found {
            let f = fields.entry(id.to_string()).or_insert_with(|| {
                let mut f = SearchField::new(&format!("Field.{id}"), hint, [0.0; 2], [0.0; 2]);
                f.look = look.clone();
                f.max_items = 0;
                f
            });
            f.hint = hint.to_string();
            if self.typing.as_deref() != Some(id) {
                f.text = value.to_string();
            }
        }
        self.fields = fields;
    }

    fn total(&self) -> f32 {
        // (Columns' rows are not in order of their places.)
        self.rows.iter().map(|r| r.y + r.h).fold(0.0, f32::max) + 24.0
    }

    fn max_scroll(&self) -> f32 {
        (self.total() - self.column[3]).max(0.0)
    }

    fn tree(&mut self, cx: &mut Cx) -> Actor {
        let env = self.env.clone();
        // An icon's cell drawn at most so long, its plate's 0.6.
        self.icons = Icon::sheet(&env, cx, ACTION_H * 0.6);
        let [w, h] = self.screen;
        let mut children = vec![ground(&env, self.screen)];
        children.push(self.column_actor());
        children.push(self.bar_actor());
        if self.compact {
            children.push(super::back_button(&env, [40.0, 40.0], [32.0, 28.0]));
            children.push(left(
                env.text("Title", &self.doc.title.text, 16.0, 700, "Text"),
                64.0,
                28.0,
            ));
        } else {
            children.push(header(&env, cx, w, &self.doc.title.heading));
            let (to_move, open, back, activate) = (
                pm::move_hint(),
                common::open(),
                common::back(),
                pm::activate(),
            );
            let f = footer(
                &env,
                [w, h],
                &[
                    (&["↑", "↓"], &to_move),
                    (&["ENTER"], &open),
                    (&["ESC"], &back),
                ],
                &[
                    (&[HintAction::Up, HintAction::Down], &to_move),
                    (&[HintAction::Confirm, HintAction::Start], &activate),
                    (&[HintAction::Back], &back),
                ],
                "",
                &[("Link.Back", &back)],
                cx,
            );
            children.push(f);
        }
        let mut root = Actor::new(Kind::Frame(children));
        // The header's row from above, the footer from below, the column
        // and its bar from the right.
        {
            use super::Edge::{FooterBar, HeaderBar, Right};
            super::transitions(
                &mut root,
                &env,
                &[
                    ("Header", HeaderBar),
                    ("Back", HeaderBar),
                    ("Title", HeaderBar),
                    ("Footer", FooterBar),
                    ("Column", Right),
                    ("Column.Bar", Right),
                ],
            );
        }
        if self.zoom != 1.0 {
            call(&mut root, "zoom", &[self.zoom]);
        }
        root
    }

    fn column_actor(&self) -> Actor {
        let env = &self.env;
        let [x, y, w, h] = self.column;
        let mut c = Vec::new();
        // What is in view, and a little around.
        let from = self.scroll - 200.0;
        let to = self.scroll + h + 200.0;
        let mut item_rows: Vec<(usize, [f32; 4])> = Vec::new();
        for r in &self.rows {
            if r.y + r.h < from || r.y > to {
                continue;
            }
            match &r.kind {
                RowKind::Text {
                    text,
                    size,
                    weight,
                    color,
                    indent,
                } => {
                    let mut t = env.text("", text, *size, *weight, color);
                    call(&mut t, "maxwidth", &[r.right - indent]);
                    c.push(left(t, *indent, r.y + r.h / 2.0));
                }
                RowKind::Item { item, text, indent } => {
                    let focused = self.focus == Some(*item);
                    let text = if self.gesture_hint == Some(*item) {
                        pm::press_to_open(text).into()
                    } else {
                        text.clone()
                    };
                    let mut t =
                        env.text("", &text, 14.0, if focused { 700 } else { 500 }, "Accent");
                    call(&mut t, "maxwidth", &[r.right - indent]);
                    c.push(left(t, *indent + 6.0, r.y + r.h / 2.0));
                    item_rows.push((*item, [*indent, r.y, r.right - indent, r.h]));
                }
                RowKind::Button {
                    item,
                    label,
                    primary,
                    off,
                    icon,
                    indent,
                } => {
                    // The primary button's label is larger; a row of
                    // buttons' are as wide as their labels, an icon's
                    // square.
                    let size = if *primary { 18.0 } else { 15.0 };
                    let bw = if icon.is_some() {
                        r.h
                    } else if r.h < 40.0 {
                        action_width(label, *primary)
                    } else {
                        look::mono_width(label, size) + 40.0
                    }
                    .min(r.right - indent);
                    let drawn = icon.zip(self.icons);
                    let mut b = env.component(
                        match (*off, *primary) {
                            _ if drawn.is_some() => "Page.Icon",
                            (true, _) => "Button.Disabled",
                            (false, true) => "PlayButton",
                            (false, false) => "Button",
                        },
                        "Button",
                        &Spec::new([bw, r.h], if drawn.is_some() { "" } else { label }),
                        &format!("Item{item}"),
                        [indent + bw / 2.0, r.y + r.h / 2.0],
                    );
                    if let Some((icon, texture)) = drawn
                        && let Some(a) = hit::find_mut(&mut b, "Icon")
                        && let Kind::Sprite(s) = &mut a.kind
                    {
                        s.texture = texture;
                        s.custom = Some(Icon::cell_rect(icon.cell()));
                    }
                    crate::widgets::play(
                        &mut b,
                        if self.focus == Some(*item) {
                            "GainFocus"
                        } else {
                            "LoseFocus"
                        },
                    );
                    b.finish_tweening();
                    c.push(b);
                }
                RowKind::Field {
                    item,
                    id,
                    label,
                    indent,
                } => {
                    // A field without a label is as wide as its place.
                    let lw = if label.is_empty() { 0.0 } else { FIELD_LABEL };
                    if !label.is_empty() {
                        let mut t = env.text("", label, 14.0, 500, "Secondary");
                        call(&mut t, "maxwidth", &[FIELD_LABEL - 12.0]);
                        c.push(left(t, *indent, r.y + r.h / 2.0));
                    }
                    if let Some(f) = self.fields.get(id) {
                        let fw = (r.right - indent - lw).clamp(80.0, 480.0);
                        let mut built = f.build_at(
                            &*env.look,
                            [indent + lw + fw / 2.0, r.y + r.h / 2.0],
                            [fw, r.h],
                        );
                        if self.focus == Some(*item) {
                            crate::widgets::play(&mut built, "GainFocus");
                            built.finish_tweening();
                        }
                        let mut slot = frame(&format!("Item{item}"), vec![built]);
                        slot.name = format!("Item{item}");
                        c.push(slot);
                    }
                }
                RowKind::Code {
                    item,
                    code,
                    copied,
                    indent,
                } => {
                    let pw = (r.right - indent).min(CODE_W);
                    let mut parts = super::code_plate::plate(
                        env,
                        &format!("Item{item}"),
                        code,
                        *copied,
                        [indent + pw / 2.0, r.y + r.h / 2.0],
                        pw,
                    );
                    crate::widgets::play(
                        &mut parts[0],
                        if self.focus == Some(*item) {
                            "GainFocus"
                        } else {
                            "LoseFocus"
                        },
                    );
                    parts[0].finish_tweening();
                    c.extend(parts);
                }
                RowKind::Zone { id, indent } => {
                    let lit = self.target.as_deref() == Some(id.as_str());
                    let zw = r.right - indent;
                    let mut plate = quad(
                        &format!("Zone.{id}"),
                        [zw, r.h],
                        env.color(if lit { "Highlight" } else { "Plate" }),
                    );
                    call(&mut plate, "cornerradius", &[8.0]);
                    call(&mut plate, "xy", &[indent + zw / 2.0, r.y + r.h / 2.0]);
                    c.insert(0, plate);
                    if lit {
                        c.insert(
                            1,
                            quad_at(
                                "",
                                [zw, 2.0],
                                env.color("Accent"),
                                [indent + zw / 2.0, r.y + 1.0],
                            ),
                        );
                        c.insert(
                            1,
                            quad_at(
                                "",
                                [zw, 2.0],
                                env.color("Accent"),
                                [indent + zw / 2.0, r.y + r.h - 1.0],
                            ),
                        );
                    }
                }
            }
        }
        // A link's or a fold's lines: one hit area, lit when focused.
        let mut areas: Vec<(usize, [f32; 4])> = Vec::new();
        for (item, [ix, iy, iw, ih]) in item_rows {
            match areas.last_mut() {
                Some((i, a)) if *i == item => a[3] = iy + ih - a[1],
                _ => areas.push((item, [ix, iy, iw, ih])),
            }
        }
        for (item, [ix, iy, iw, ih]) in areas {
            // Lit under the text when focused; the hit area over it.
            if self.focus == Some(item) {
                let mut lit = quad("", [iw, ih], env.color("Selected"));
                call(&mut lit, "cornerradius", &[4.0]);
                call(&mut lit, "xy", &[ix + iw / 2.0, iy + ih / 2.0]);
                c.insert(0, lit);
            }
            let mut hit = quad(&format!("Item{item}"), [iw, ih], [0.0, 0.0, 0.0, 0.004]);
            call(&mut hit, "cornerradius", &[4.0]);
            call(&mut hit, "xy", &[ix + iw / 2.0, iy + ih / 2.0]);
            c.push(hit);
        }
        let mut content = frame("Content", c);
        call(&mut content, "y", &[-self.scroll]);
        let mut clip = frame("Column", vec![content]);
        // Wide enough for the active outline around a zone or a button
        // at the column's edge.
        clip.clip = Some([-8.0, 0.0, w + 8.0, h]);
        call(&mut clip, "xy", &[x, y]);
        clip
    }

    fn rebuild_column(&mut self, root: &mut Actor) {
        self.draw_column(root);
        if self.inset.is_none() {
            self.publish();
        }
    }

    /// The column and its scrollbar as they are now.
    fn draw_column(&mut self, root: &mut Actor) {
        let fresh = self.column_actor();
        if let Some(c) = hit::find_mut(root, "Column") {
            super::refill(c, fresh);
        }
        if let Some(bar) = hit::find_mut(root, "Column.Bar") {
            self.place_thumb(bar);
        }
    }

    /// The scrollbar beside the column (`Column.Bar`): a press on its
    /// track jumps there, its thumb drags.
    fn bar_actor(&self) -> Actor {
        let [x, y, w, h] = self.column;
        let mut bar = look::component_or(
            &*self.env.look,
            "Page.Bar",
            "List.Bar",
            &Spec::new([BAR, h], ""),
        );
        bar.name = "Column.Bar".into();
        call(&mut bar, "xy", &[x + w + BAR_GAP, y]);
        self.place_thumb(&mut bar);
        bar
    }

    fn scrollbar(&self, range: f32) -> Scrollbar {
        Scrollbar::new(
            f64::from(self.column[3]),
            f64::from(self.total()),
            f64::from(range),
        )
    }

    /// The bar shows while there is more than fits, its thumb where the
    /// scroll is.
    fn place_thumb(&self, bar: &mut Actor) {
        let range = self.max_scroll();
        bar.visible = range > 0.0;
        if bar.visible {
            self.scrollbar(range)
                .place_thumb(bar, BAR, f64::from(self.scroll));
        }
    }

    /// A gesture on the scrollbar at `y` from its top.
    fn bar(&mut self, gesture: Gesture, y: f32, root: &mut Actor) {
        let range = self.max_scroll();
        if range <= 0.0 {
            return;
        }
        let to = self.scrollbar(range).gesture(
            gesture,
            f64::from(y),
            f64::from(self.scroll),
            &mut self.bar,
        );
        if let Some(to) = to {
            self.scroll_to(to as f32, root);
        }
    }

    fn scroll_to(&mut self, to: f32, root: &mut Actor) {
        let to = to.clamp(0.0, self.max_scroll());
        if to != self.scroll {
            self.scroll = to;
            self.draw_column(root);
            // The debug state's item names stay as they are: only this.
            if self.inset.is_none() {
                self.env.state.borrow_mut().scroll = self.scroll;
            }
        }
    }

    /// Scrolls item `i` into view, and its zone where the whole fits.
    fn reveal(&mut self, i: usize) {
        if let Some(zone) = self
            .item_zone
            .get(i)
            .copied()
            .flatten()
            .map(|z| &self.rows[z])
            && zone.h + 48.0 <= self.column[3]
        {
            let (top, bottom) = (zone.y, zone.y + zone.h);
            self.reveal_span(top, bottom);
        }
        let (mut top, mut bottom) = (f32::MAX, 0.0_f32);
        for r in &self.rows {
            let item = match &r.kind {
                RowKind::Item { item, .. }
                | RowKind::Button { item, .. }
                | RowKind::Code { item, .. }
                | RowKind::Field { item, .. } => *item,
                RowKind::Text { .. } | RowKind::Zone { .. } => continue,
            };
            if item == i {
                top = top.min(r.y);
                bottom = bottom.max(r.y + r.h);
            }
        }
        if top == f32::MAX {
            return;
        }
        self.reveal_span(top, bottom);
    }

    /// Scrolls the column's span `top..bottom` into view.
    fn reveal_span(&mut self, top: f32, bottom: f32) {
        let h = self.column[3];
        if top - 24.0 < self.scroll {
            self.scroll = top - 24.0;
        }
        if bottom + 24.0 > self.scroll + h {
            self.scroll = bottom + 24.0 - h;
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
    }

    /// Where item `i` starts.
    fn item_y(&self, i: usize) -> Option<f32> {
        self.rows.iter().find_map(|r| match &r.kind {
            RowKind::Item { item, .. }
            | RowKind::Button { item, .. }
            | RowKind::Code { item, .. }
            | RowKind::Field { item, .. }
                if *item == i =>
            {
                Some(r.y)
            }
            _ => None,
        })
    }

    /// Up or Down: the next item, while it is no further than a page
    /// away; else a line of scrolling.
    fn step(&mut self, down: bool, root: &mut Actor) {
        self.gesture_hint = None;
        let h = self.column[3];
        let next = match (self.focus, down) {
            (None, true) => (!self.items.is_empty()).then_some(0),
            (None, false) => None,
            (Some(f), true) => (f + 1 < self.items.len()).then_some(f + 1),
            (Some(f), false) => f.checked_sub(1),
        };
        let reachable = next.and_then(|n| {
            let y = self.item_y(n)?;
            let near = if down {
                y <= self.scroll + h * 1.5
            } else {
                y >= self.scroll - h * 0.5
            };
            near.then_some(n)
        });
        match reachable {
            Some(n) => {
                self.focus = Some(n);
                self.reveal(n);
                self.rebuild_column(root);
            }
            None => {
                let by = if down { 80.0 } else { -80.0 };
                self.scroll_to(self.scroll + by, root);
            }
        }
    }

    fn activate(&mut self, i: usize, root: &mut Actor, cx: &mut Cx) {
        if self.typing.is_some()
            && self.items.get(i) != self.typing.clone().map(Item::Field).as_ref()
        {
            self.stop_typing(root, cx);
        }
        self.focus = Some(i);
        self.gesture_hint = None;
        match self.items.get(i).cloned() {
            Some(Item::Link(url)) => {
                cx.request(UiRequest::OpenUrl(url.clone()));
                self.env.state.borrow_mut().status = format!("open {url}");
            }
            Some(Item::Button(id)) => {
                self.env.state.borrow_mut().status = format!("button {id}");
                if let Some(doc) = self.shell.clone().and_then(|s| s(PageCall::Button(id), cx)) {
                    self.set_doc(doc, root, cx);
                    return;
                }
            }
            Some(Item::Fold(id)) => {
                if !self.open.remove(&id) {
                    self.open.insert(id);
                }
                self.lay_out();
            }
            Some(Item::Field(id)) => {
                if let Some(f) = self.fields.get_mut(&id) {
                    let name = f.name.clone();
                    f.input(&Input::Activate { name }, root, cx, &|_| Vec::new());
                    self.typing = Some(id);
                }
            }
            // Grayed out: focused, and that is all.
            Some(Item::Off(_)) | None => {}
        }
        self.rebuild_column(root);
    }

    /// The field being typed into, if any, stops: the focus or a press
    /// went elsewhere.
    fn stop_typing(&mut self, root: &mut Actor, cx: &mut Cx) {
        if let Some(id) = self.typing.take()
            && let Some(f) = self.fields.get_mut(&id)
        {
            f.stop(root, cx);
        }
    }

    /// What is typed into a field: kept, and told the shell.
    fn typed(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Option<Handled> {
        let Input::Text { name, change, .. } = input else {
            return None;
        };
        let (id, f) = self
            .fields
            .iter_mut()
            .find(|(_, f)| f.text_actor() == *name)?;
        let id = id.clone();
        if matches!(
            change,
            TextChange::Submit | TextChange::Cancel | TextChange::Blurred
        ) {
            self.typing = None;
        }
        let (_, event) = f.input(input, root, cx, &|_| Vec::new());
        // Enter ends the typing (the field is no search to go on with).
        if matches!(change, TextChange::Submit) {
            f.stop(root, cx);
        }
        if let Some(FieldEvent::Changed(text) | FieldEvent::Submitted(text)) = event {
            set_value(&mut self.doc.blocks, &id, &text);
            if let Some(doc) = self
                .shell
                .clone()
                .and_then(|s| s(PageCall::Field { id, text }, cx))
            {
                self.set_doc(doc, root, cx);
            }
        }
        Some(Handled::Yes)
    }

    fn set_doc(&mut self, doc: PageDoc, root: &mut Actor, _cx: &mut Cx) {
        let title_changed = doc.title != self.doc.title;
        // The item focused stays so where it is still there.
        let was = self.focus.and_then(|f| self.items.get(f).cloned());
        self.doc = doc;
        self.lay_out();
        if let Some(i) = was.and_then(|w| self.items.iter().position(|i| *i == w)) {
            self.focus = Some(i);
        }
        self.scroll = self.scroll.clamp(0.0, self.max_scroll());
        // The title in place and the column's contents: the parts keep
        // their motion (the credits arrive as the screen comes in).
        if title_changed {
            let title = if self.compact {
                self.doc.title.text.clone()
            } else {
                self.doc.title.heading.clone()
            };
            crate::widgets::set_text(root, "Title", &title);
        }
        self.rebuild_column(root);
        self.publish();
    }

    fn leave(&mut self, cx: &mut Cx) {
        match self.shell.clone() {
            Some(s) => {
                s(PageCall::Leave, cx);
            }
            None => super::leave(&self.env, cx, true),
        }
    }

    fn publish(&self) {
        let mut st = self.env.state.borrow_mut();
        st.screen = self.name.clone();
        st.compact = self.compact;
        st.scroll = self.scroll;
        st.page_items = self.items.iter().map(Self::item_key).collect();
        st.page_off = self
            .items
            .iter()
            .filter(|i| matches!(i, Item::Off(_)))
            .map(Self::item_key)
            .collect();
        st.page_focus = self.focus.map(|f| f as i32).unwrap_or(-1);
        st.page_height = self.total();
    }

    /// How the debug state and a [`PagePlace`] name item `item`.
    fn item_key(item: &Item) -> String {
        match item {
            Item::Link(u) => format!("link:{u}"),
            Item::Button(b) | Item::Off(b) => format!("button:{b}"),
            Item::Fold(f) => format!("fold:{f}"),
            Item::Field(f) => format!("field:{f}"),
        }
    }

    /// What is in its place now, for the next time it opens.
    fn keep_place(&self) {
        let Some(place) = &self.place else {
            return;
        };
        let focused = self
            .focus
            .and_then(|i| self.items.get(i))
            .map(Self::item_key);
        let mut p = place.borrow_mut();
        p.scroll = self.scroll;
        if p.focused != focused {
            p.focused = focused;
        }
        if p.open != self.open {
            p.open = self.open.clone();
        }
    }

    fn item_of(t: &hit::Target) -> Option<usize> {
        t.chain
            .iter()
            .find_map(|n| n.strip_prefix("Item")?.parse().ok())
    }
}

/// Field `id`'s value in `blocks` set to `text`.
fn set_value(blocks: &mut [Block], id: &str, text: &str) {
    for b in blocks {
        match b {
            Block::Field { id: i, value, .. } if i == id => *value = text.to_string(),
            b => {
                for inner in b.inner_mut() {
                    set_value(std::slice::from_mut(inner), id, text);
                }
            }
        }
    }
}

impl Screen for PageScreen {
    fn shared_bars(&self) -> bool {
        true
    }

    fn settings_target(&self) -> Option<String> {
        self.settings_item().map(|_| SETTINGS_TARGET.to_string())
    }

    fn active_element(&self, focused: Option<&str>) -> Option<String> {
        if focused == Some("Column") {
            // An item in a zone lights the zone's card.
            self.focus.map(|i| {
                match self
                    .item_zone
                    .get(i)
                    .copied()
                    .flatten()
                    .map(|z| &self.rows[z].kind)
                {
                    Some(RowKind::Zone { id, .. }) => format!("Zone.{id}"),
                    _ => format!("Item{i}"),
                }
            })
        } else if focused == Some("Back") && !self.compact {
            Some("Link.Back".into())
        } else {
            focused.map(str::to_owned)
        }
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    /// A pointer over the column's items, a text cursor over its fields.
    fn cursor(&self, target: &hit::Target) -> Option<crate::request::Cursor> {
        if self.fields.values().any(|f| target.within(&f.name)) {
            return Some(crate::request::Cursor::Text);
        }
        Self::item_of(target).map(|_| crate::request::Cursor::Pointer)
    }

    fn name(&self) -> &str {
        &self.name
    }

    fn yields(&self) -> bool {
        true
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.place(cx.viewport().screen);
        // Where it was left, if it was.
        let at = self.place.as_ref().map(|p| p.borrow().clone());
        if let Some(p) = &at {
            self.open = p.open.clone();
        }
        self.lay_out();
        if let Some(p) = at {
            self.scroll = p.scroll.clamp(0.0, self.max_scroll());
            self.focus = p
                .focused
                .and_then(|f| self.items.iter().position(|i| Self::item_key(i) == f));
        }
        let root = self.tree(cx);
        self.publish();
        root
    }

    fn animating(&self) -> bool {
        self.live.animating(&self.env)
    }
    fn focusables(&self) -> Vec<Focusable> {
        let mut v = vec![Focusable::new_list("Column"), Focusable::new("Back")];
        if !self.compact {
            v.push(Focusable::new("Link.Back"));
        }
        v
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        if !cx.is_current_screen() {
            return;
        }
        self.keep_place();
        self.live.tick(root, "Wordmark", &self.env, cx);
        if self.place(cx.viewport().screen) {
            self.lay_out();
            self.scroll = self.scroll.clamp(0.0, self.max_scroll());
            let left = root.tween_time_left();
            *root = self.tree(cx);
            super::relaid(root, left, cx);
            self.publish();
        }
        if self.env.state.borrow().screen != self.name {
            self.publish();
        }
    }

    fn message(&mut self, m: &Message, root: &mut Actor, cx: &mut Cx) {
        if m.name == crate::controller_hints::CHANGED {
            let left = root.tween_time_left();
            *root = self.tree(cx);
            super::relaid(root, left, cx);
            self.publish();
        }
        if m.name == PAGE_CHANGED
            && let Some(doc) = self.feed.as_ref().and_then(|f| f.borrow_mut().take())
        {
            self.set_doc(doc, root, cx);
        }
        if m.name == PAGE_TARGET {
            let zone = m.str("Zone").filter(|z| !z.is_empty()).map(String::from);
            if zone != self.target {
                self.target = zone;
                self.rebuild_column(root);
            }
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        if let Some(handled) = self.typed(input, root, cx) {
            return handled;
        }
        let on_column = cx.focused().is_none_or(|f| f == "Column");

        let page = self.column[3] * 0.85;
        // A link a controller pressed: the browser opens one only from a
        // key or a tap; its row says so.
        if let Input::NeedsGesture(UiRequest::OpenUrl(_)) = input {
            self.gesture_hint = self.focus;
            self.env.state.borrow_mut().status = "press Enter or tap to open".into();
            self.rebuild_column(root);
            return Handled::Yes;
        }
        match input {
            Input::Menu { action, repeat } => match action {
                // A fresh Up at the very top goes on up (the app's
                // notices).
                MenuAction::Up
                    if on_column
                        && !repeat
                        && self.scroll == 0.0
                        && self.focus.is_none_or(|f| f == 0) =>
                {
                    self.focus = None;
                    self.rebuild_column(root);
                    cx.enter_chrome();
                    Handled::Yes
                }
                MenuAction::Up if !repeat && !on_column => {
                    cx.enter_chrome();
                    Handled::Yes
                }
                MenuAction::Up | MenuAction::Left if on_column => {
                    self.stop_typing(root, cx);
                    self.step(false, root);
                    Handled::Yes
                }
                MenuAction::Down | MenuAction::Right if on_column => {
                    self.stop_typing(root, cx);
                    self.step(true, root);
                    Handled::Yes
                }
                MenuAction::Start if on_column => {
                    if let Some(f) = self.focus {
                        self.activate(f, root, cx);
                    }
                    Handled::Yes
                }
                MenuAction::Back => {
                    self.leave(cx);
                    Handled::Yes
                }
                _ => Handled::No,
            },
            Input::Key(k) if k.down => match k.code.as_str() {
                "PageDown" => {
                    self.scroll_to(self.scroll + page, root);
                    Handled::Yes
                }
                "PageUp" => {
                    self.scroll_to(self.scroll - page, root);
                    Handled::Yes
                }
                "Home" => {
                    self.scroll_to(0.0, root);
                    Handled::Yes
                }
                "End" => {
                    self.scroll_to(f32::MAX, root);
                    Handled::Yes
                }
                _ => Handled::No,
            },
            Input::Wheel {
                target: Some(t),
                delta,
                ..
            } if t.within("Column") => {
                self.scroll_to(self.scroll + delta[1] / self.zoom, root);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture,
                pos,
                ..
            } if t.within("Column.Bar") => {
                let y = hit::local_point(root, &hit::IDENTITY, "Column.Bar", *pos)
                    .map_or(pos[1] - self.column[1], |p| p[1]);
                self.bar(*gesture, y / self.zoom, root);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Drag { delta },
                ..
            } if t.within("Column") => {
                self.scroll_to(self.scroll - delta[1] / self.zoom, root);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } => match Self::item_of(t) {
                Some(i) => {
                    cx.focus("Column");
                    self.activate(i, root, cx);
                    Handled::Yes
                }
                // A tap beside the field typed into ends the typing.
                None if self.typing.is_some() => {
                    self.stop_typing(root, cx);
                    self.rebuild_column(root);
                    Handled::No
                }
                None => Handled::No,
            },
            Input::Activate { name } if name == "Link.Back" || name == "Back" => {
                self.leave(cx);
                Handled::Yes
            }
            Input::Activate { name } if name == SETTINGS_TARGET => {
                if let Some(i) = self.settings_item() {
                    self.activate(i, root, cx);
                }
                Handled::Yes
            }
            Input::Activate { name } if name == "Column" => {
                if let Some(f) = self.focus {
                    self.activate(f, root, cx);
                }
                Handled::Yes
            }
            // The column took or lost focus: its commands reached every
            // button in it; only the focused one shows so.
            Input::Focus { from, to }
                if from.as_deref() == Some("Column") || to.as_deref() == Some("Column") =>
            {
                self.rebuild_column(root);
                Handled::No
            }
            _ => Handled::No,
        }
    }
}

/// What a page fed by a model shows and does between its frames
/// ([`FedPage`]): the multiplayer's pages over their clients.
pub trait PageModel {
    /// Moves whenever what the page shows may have changed.
    fn version(&self) -> u64;
    /// The page as the model has it now.
    fn doc(&self) -> PageDoc;
    /// Each frame, before the page follows the model: its polls, and what
    /// it hands on to the shell.
    fn tick(&mut self, cx: &mut Cx);
    /// A message, before the page has it.
    fn message(&mut self, _message: &Message, _cx: &mut Cx) {}
    /// A request of the page's that never reached the shell for want of a
    /// gesture ([`Input::NeedsGesture`]), before the page has it.
    fn never_sent(&mut self, _request: &UiRequest) {}
    /// Each frame, after the page followed the model.
    fn after(&mut self, _page: &mut PageScreen, _root: &mut Actor, _cx: &mut Cx) {}
}

/// A page fed by a versioned model: its document again (through its
/// feed) whenever the version moved, the model looked at ten times a
/// second while nothing moves.
pub struct FedPage<M> {
    page: PageScreen,
    feed: PageFeed,
    model: M,
    seen: u64,
    time: f64,
    /// It yields as a page does ([`Screen::yields`]; [`FedPage::yielding`]).
    yields: bool,
}

impl<M: PageModel> FedPage<M> {
    /// It yields as an ordinary page does (one of Options' or a
    /// settings page, opened over a room).
    pub(crate) fn yielding(mut self) -> FedPage<M> {
        self.yields = true;
        self
    }

    /// `page` fed through `feed` by `model`, shown as it is now.
    pub(crate) fn fed(page: PageScreen, feed: PageFeed, model: M) -> FedPage<M> {
        let seen = model.version();
        FedPage {
            page,
            feed,
            model,
            seen,
            time: 0.0,
            yields: false,
        }
    }
}

impl<M: PageModel> Screen for FedPage<M> {
    fn shared_bars(&self) -> bool {
        true
    }

    fn settings_target(&self) -> Option<String> {
        self.page.settings_target()
    }

    fn name(&self) -> &str {
        self.page.name()
    }

    fn yields(&self) -> bool {
        self.yields
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.page.build(cx)
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        if let Input::NeedsGesture(request) = input {
            self.model.never_sent(request);
        }
        self.page.input(input, root, cx)
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        self.page.presentation()
    }

    fn active_element(&self, focused: Option<&str>) -> Option<String> {
        self.page.active_element(focused)
    }

    fn cursor(&self, target: &crate::hit::Target) -> Option<crate::request::Cursor> {
        self.page.cursor(target)
    }

    fn animating(&self) -> bool {
        self.page.animating()
    }

    fn wake_at(&self) -> Option<f64> {
        // Answers come while nothing moves: looked for ten times a second.
        Some(self.time + 0.1)
    }

    fn focusables(&self) -> Vec<Focusable> {
        self.page.focusables()
    }

    fn message(&mut self, msg: &Message, root: &mut Actor, cx: &mut Cx) {
        self.model.message(msg, cx);
        self.page.message(msg, root, cx);
    }

    fn update(&mut self, dt: f32, root: &mut Actor, cx: &mut Cx) {
        self.time = cx.time();
        self.page.update(dt, root, cx);
        self.model.tick(cx);
        let version = self.model.version();
        if version != self.seen {
            self.seen = version;
            *self.feed.borrow_mut() = Some(self.model.doc());
            self.page.message(&Message::new(PAGE_CHANGED), root, cx);
        }
        self.model.after(&mut self.page, root, cx);
    }
}

/// A page's column alone, inside another frame at a place of its own (the
/// credits' pop-up, plan `credits`, 5.5): the page's blocks laid
/// out, drawn only where in view, stepped, scrolled by keys, the wheel, a
/// drag and its scrollbar, exactly as a [`PageScreen`]'s, which it is in
/// its column-only form (`Column`, `Column.Bar` and `Item<n>` in the
/// frame's tree). Its buttons and actions are kept for the frame to read
/// ([`PageColumn::take_pressed`]); Back, and Up past its first item and
/// Down past its last, are left to the frame.
pub struct PageColumn {
    page: PageScreen,
    pressed: Rc<RefCell<Option<String>>>,
}

impl PageColumn {
    /// `doc`'s blocks in a column at `[x, y, w, h]` of the frame.
    pub fn new(env: Env, doc: PageDoc, place: [f32; 4]) -> PageColumn {
        let pressed: Rc<RefCell<Option<String>>> = Rc::default();
        let keep = pressed.clone();
        let shell: PageShell = Rc::new(move |call, _cx| {
            if let PageCall::Button(id) = call {
                *keep.borrow_mut() = Some(id);
            }
            None
        });
        let mut page = PageScreen::new(env, "column", doc).with_shell(shell, Rc::default());
        page.inset = Some(place);
        page.column = place;
        page.lay_out();
        PageColumn { page, pressed }
    }

    /// Moved to `[x, y, w, h]` (the frame laid out again), its scroll
    /// kept where it still can be.
    pub fn place(&mut self, place: [f32; 4]) {
        if self.page.column != place {
            self.page.inset = Some(place);
            self.page.column = place;
            self.page.lay_out();
            self.page.scroll = self.page.scroll.clamp(0.0, self.page.max_scroll());
        }
    }

    /// The column and its scrollbar, for the frame's tree.
    pub fn actors(&mut self, cx: &mut Cx) -> Vec<Actor> {
        self.page.icons = Icon::sheet(&self.page.env, cx, ACTION_H * 0.6);
        vec![self.page.column_actor(), self.page.bar_actor()]
    }

    /// The button or action pressed since last asked (its id).
    pub fn take_pressed(&self) -> Option<String> {
        self.pressed.borrow_mut().take()
    }

    pub fn scroll(&self) -> f32 {
        self.page.scroll
    }

    /// How far it scrolls.
    pub fn max_scroll(&self) -> f32 {
        self.page.max_scroll()
    }

    /// The focused item's index.
    pub fn focus(&self) -> Option<usize> {
        self.page.focus
    }

    /// How many items it has to focus.
    pub fn items(&self) -> usize {
        self.page.items.len()
    }

    /// The ids of its buttons and actions, in order (tests, the debug
    /// state).
    pub fn buttons(&self) -> Vec<String> {
        self.page
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Button(b) => Some(b.clone()),
                _ => None,
            })
            .collect()
    }

    /// Its items as a page's debug state names them (`link:<url>`,
    /// `button:<id>`), in order: `Item<n>` is the n-th.
    pub fn item_keys(&self) -> Vec<String> {
        self.page.items.iter().map(PageScreen::item_key).collect()
    }

    /// The links' addresses, in order.
    pub fn links(&self) -> Vec<String> {
        self.page
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Link(u) => Some(u.clone()),
                _ => None,
            })
            .collect()
    }

    /// Back where it was: `scroll`, and `focus` focused.
    pub fn restore(&mut self, scroll: f32, focus: Option<usize>) {
        self.page.scroll = scroll.clamp(0.0, self.page.max_scroll());
        self.page.focus = focus.filter(|&f| f < self.page.items.len());
    }

    /// Focuses its first item in view, where none is.
    pub fn focus_first(&mut self, root: &mut Actor) {
        if self.page.focus.is_none() && !self.page.items.is_empty() {
            self.page.step(true, root);
        }
    }

    /// Lets its focus go (the frame's buttons took it).
    pub fn unfocus(&mut self, root: &mut Actor) {
        if self.page.focus.take().is_some() {
            self.page.draw_column(root);
        }
    }

    /// Input for the column; what it leaves (Back; Up past its first
    /// item, Down past its last) is the frame's.
    pub fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        let on_column = cx.focused().is_none_or(|f| f == "Column");
        match input {
            Input::Menu {
                action: MenuAction::Back,
                ..
            } => return Handled::No,
            Input::Activate { name } if name == "Link.Back" || name == "Back" => {
                return Handled::No;
            }
            Input::Menu {
                action: MenuAction::Up | MenuAction::Left,
                ..
            } if on_column && self.page.focus.is_none_or(|f| f == 0) && self.page.scroll <= 0.0 => {
                self.unfocus(root);
                return Handled::No;
            }
            Input::Menu {
                action: MenuAction::Down | MenuAction::Right,
                ..
            } if on_column
                && self.page.focus.map_or(self.page.items.is_empty(), |f| {
                    f + 1 >= self.page.items.len()
                })
                && self.page.scroll >= self.page.max_scroll() =>
            {
                self.unfocus(root);
                return Handled::No;
            }
            Input::Menu {
                action: MenuAction::Up | MenuAction::Down,
                ..
            } if !on_column => return Handled::No,
            _ => {}
        }
        self.page.input(input, root, cx)
    }
}
