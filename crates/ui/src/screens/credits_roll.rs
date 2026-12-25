//! The credits as a roll (plan `credits`, section 5, stages 2
//! and 3, round CR1, 2026-12-12; the maintainer's choices of 2026-12-11
//! and 2026-12-12; round CR1b, 2026-12-13): the generator's lines (a
//! [`Roll`](ddi_library::credits::Roll) compiled into the game, each
//! build its own, [`super::credits::compiled`]) over the start menu's
//! rain (on no band since round CR1d, `Credits.Band` 0), rolling up by
//! themselves from the screen's first
//! frame, the header, the footer, the scrollbar and the pointer hidden
//! while nobody does anything; input stops it and brings them back, and
//! `Credits.Idle` seconds without any it rolls on and they go again.
//! It begins with the game's title exactly where the start menu draws
//! it ([`super::start::title_place`]), the rest coming up from the
//! screen's bottom. Each entry opens a pop-up of its details over the
//! paused roll ([`CreditDialog`]), read at run time and taken only with
//! the roll's own key ([`Credits::over`]).
//!
//! **States** (5.3): Rolling (moving, the bars hidden), Paused (stopped by
//! input, the bars shown, rolling again after `Credits.Idle` seconds with
//! no input), Held (a pop-up open: nothing moves), Ended (eased to its
//! stop with the thank-you line at the screen's middle, over
//! `Credits.EndEase` seconds; the bars come only with input and go again
//! after the idle time) and Still (reduced motion: it never moves by
//! itself and the bars never hide). Where it is is a function of the
//! clock and the input: while rolling it moves by `Credits.Speed` times
//! the time since it began rolling, eased in over `Credits.Ramp`;
//! otherwise only by hand. What counts as input is a person's doing
//! ([`Cx::activity`]): a press, a wheel, a key, or the mouse moved past
//! `Pointer.Activity`; never the press that opened the screen.
//!
//! **Input** (5.4): Up and Down step from entry to entry (the first press
//! focuses the entry nearest the middle and does nothing else), Page Up,
//! Page Down, Home and End, the wheel, a drag and the scrollbar scroll;
//! Enter, a click or a tap (once stopped) opens an entry; Back closes
//! the pop-up's level, then the pop-up, then leaves.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::{Actor, Kind};
use ddi_engine::MenuInput as HintAction;
use ddi_l10n::UiText;
use ddi_l10n::msg::{common, pages as pm};
use ddi_library::credits::{Roll, ThanksGroup, ThanksName};
use serde::Serialize;

use super::credits::{Credits, Details};
use super::credits_detail::{self, CreditDialog};
use super::dialog::wrap_lines;
use super::{Edge, Env, footer, frame, ground, header, left, right};
use crate::event::PointerKind;
use crate::gesture::Gesture;
use crate::hit;
use crate::look::{self, Spec, call, quad};
use crate::message::Message;
use crate::nav::{Focusable, MenuAction};
use crate::screen::{Cx, Handled, Input, Screen};
use crate::widgets::scrollbar::Scrollbar;

/// Where the shell puts the credits' details once read (or why they
/// could not be); the screen takes them on its next frame, or on
/// [`super::page::PAGE_CHANGED`], where their key is its roll's.
pub type CreditsFeed = Rc<RefCell<Option<Result<Credits, String>>>>;

/// The credits the roll and its pop-up show now: the roll, and its
/// details where they came ([`Details`]).
pub type CreditsSource = Rc<RefCell<Rc<Credits>>>;

/// What the screen asks of its shell.
#[derive(Clone, Debug, PartialEq)]
pub enum CreditsCall {
    /// Back from the roll.
    Leave,
    /// A song's pop-up's Go to the song: song select on it, its pack
    /// open, its first chart chosen in its style.
    GoToSong {
        song: String,
        chart: usize,
        style: String,
    },
    /// The details are absent and a pop-up opened: read them again into
    /// the feed (the web fetches `credits.json` once more; desktop reads
    /// its file).
    FetchDetails,
}

pub type CreditsShell = Rc<dyn Fn(CreditsCall, &mut Cx)>;

/// What an entry of the roll opens.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Person(usize),
    Song(usize),
    Noteskin(usize),
    Reading(usize),
    /// A line of "Built with" (`roll.groups`).
    Group(usize),
    Mark(usize),
    /// A name of "Special thanks" with something to show (its page),
    /// counted over every group's names ([`thanks_names`]).
    Thanks(usize),
    /// The game's own licence.
    Game,
    Privacy,
    Terms,
}

impl Entry {
    /// Its key, as the pop-up's first level and the debug state name it.
    pub fn key(&self) -> String {
        match self {
            Entry::Person(i) => format!("person:{i}"),
            Entry::Song(i) => format!("song:{i}"),
            Entry::Noteskin(i) => format!("skin:{i}"),
            Entry::Reading(i) => format!("reading:{i}"),
            Entry::Group(i) => format!("group:{i}"),
            Entry::Mark(i) => format!("mark:{i}"),
            Entry::Thanks(i) => format!("thanks:{i}"),
            Entry::Game => "game".into(),
            Entry::Privacy => "privacy".into(),
            Entry::Terms => "terms".into(),
        }
    }
}

/// How a line of the roll is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Style {
    /// The game's title, as the start menu draws it.
    Title,
    Heading,
    Subheading,
    SongTitle,
    Name,
    Quiet,
    /// A label beside (or, upright, above) its names.
    Labeled,
    Thanks,
}

#[derive(Clone, Debug)]
struct Line {
    y: f32,
    h: f32,
    style: Style,
    text: String,
    /// A labeled line's label (on its first line only).
    label: String,
    entry: Option<usize>,
}

/// What the roll's lines were last built of: the lines and the entries in
/// view, the focus, the title's place ([`CreditsRoll::draw`]; the title's
/// place can move with the viewport where the screen's size stays).
#[derive(Debug, PartialEq)]
struct InView {
    lines: Vec<usize>,
    entries: Vec<usize>,
    focus: Option<usize>,
    title: (f32, [f32; 2]),
}

/// The roll's state as the debug state shows it (`ThemeState::credits`,
/// the web's `__DDI_DEBUG.ui.theme.credits`).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CreditsView {
    /// `rolling`, `paused`, `held`, `ended` or `still`.
    pub state: String,
    /// The details: `here`, `loading` or `absent` ([`Details`]).
    pub details: String,
    pub scroll: f32,
    /// Where it stops: the thank-you line at the screen's middle.
    pub end: f32,
    pub bars: bool,
    /// The entries' keys, in order.
    pub entries: Vec<String>,
    /// The focused entry's index (-1: none).
    pub focus: i32,
    /// How tall the roll is, in screens of the layout.
    pub screens: f32,
    /// The pop-up's levels' titles, while it is open.
    pub levels: Vec<String>,
    /// The pop-up's level's buttons' ids and links' addresses.
    pub rows: Vec<String>,
    pub links: Vec<String>,
    /// The pop-up's level's items, in order (its `Item<n>`).
    pub items: Vec<String>,
}

/// The parts that are the bars, and the edge each hides to.
const BARS: [(&str, f32); 5] = [
    ("Header", -1.0),
    ("Back", -1.0),
    ("Title", -1.0),
    ("Footer", 1.0),
    ("Roll.Bar", 0.0),
];
const BAR: f32 = 6.0;

pub struct CreditsRoll {
    env: Env,
    live: super::Live,
    rain: super::MenuRain,
    feed: CreditsFeed,
    shell: CreditsShell,
    /// The compiled-in roll's key.
    key: String,
    credits: Rc<Credits>,
    /// Shared with the pop-up, which follows details coming in.
    source: CreditsSource,
    screen: [f32; 2],
    zoom: f32,
    compact: bool,
    /// The start menu's layout size and zoom, which the rain is drawn
    /// at, so it goes on exactly as it was there.
    rain_fit: ([f32; 2], f32),
    /// Where the title is at the roll's top: its middle's height and its
    /// size, in the screen's units (the start menu's place).
    title: (f32, [f32; 2]),
    /// Each entry's mark: its words' left and right.
    marks: Vec<[f32; 2]>,
    lines: Vec<Line>,
    entries: Vec<Entry>,
    /// Each entry's key ([`Entry::key`]), for the debug state.
    entry_keys: Vec<String>,
    /// Each entry's span in the roll: its top and bottom.
    spans: Vec<[f32; 2]>,
    /// The column: its left and width.
    column: [f32; 2],
    scroll: f32,
    end: f32,
    focus: Option<usize>,
    /// Rolling since (the clock's time), and from where.
    rolling: Option<(f64, f32)>,
    bars_hidden: bool,
    /// Input counted as the last until this time (a pop-up's closing).
    quiet_from: f64,
    /// When the screen opened: a person's doing before it (the press
    /// that opened it) is not counted.
    opened: Option<f64>,
    /// When it should look again by itself (to roll on, or to hide the
    /// bars at the end).
    wake: Option<f64>,
    /// A touch went down while it rolled: its tap only stops it.
    swallow_tap: bool,
    /// Dragging the scrollbar's thumb: where it was grabbed.
    grabbed: Option<f64>,
    /// The pop-up open over it, shared with it for the debug state.
    open: Option<Rc<RefCell<credits_detail::Levels>>>,
    held: bool,
    published: Option<CreditsView>,
    /// What the roll's lines in the tree were built of (none: built
    /// anew at the next draw).
    built: Option<InView>,
    /// TESTS ONLY: the roll's lines built anew at every draw, and how
    /// many times they were built ([`CreditsRoll::counted`]).
    #[cfg(test)]
    test: (bool, Rc<std::cell::Cell<usize>>),
}

impl CreditsRoll {
    /// The build's compiled-in roll, its details still to come through
    /// `feed` (the web's fetch).
    pub fn new(
        env: Env,
        compiled: ddi_library::credits::CompiledRoll,
        feed: CreditsFeed,
        shell: CreditsShell,
    ) -> CreditsRoll {
        let credits = Rc::new(Credits::without_details(compiled.roll, Details::Loading));
        CreditsRoll {
            env,
            live: Default::default(),
            rain: Default::default(),
            feed,
            shell,
            key: compiled.key,
            source: Rc::new(RefCell::new(credits.clone())),
            credits,
            screen: super::DESIGN,
            zoom: 1.0,
            compact: false,
            rain_fit: (super::DESIGN, 1.0),
            title: (0.0, [0.0; 2]),
            marks: Vec::new(),
            lines: Vec::new(),
            entries: Vec::new(),
            entry_keys: Vec::new(),
            spans: Vec::new(),
            column: [0.0; 2],
            scroll: 0.0,
            end: 0.0,
            focus: None,
            rolling: None,
            bars_hidden: false,
            quiet_from: f64::NEG_INFINITY,
            opened: None,
            wake: None,
            swallow_tap: false,
            grabbed: None,
            open: None,
            held: false,
            published: None,
            built: None,
            #[cfg(test)]
            test: Default::default(),
        }
    }

    /// TESTS ONLY: its roll's lines built anew at every draw where
    /// `always`, the times they are built counted in `builds`.
    #[cfg(test)]
    fn counted(mut self, always: bool, builds: Rc<std::cell::Cell<usize>>) -> CreditsRoll {
        self.test = (always, builds);
        self
    }

    /// With the details already read, or why not (desktop, tests).
    pub fn with(
        env: Env,
        compiled: ddi_library::credits::CompiledRoll,
        details: Result<Credits, String>,
        shell: CreditsShell,
    ) -> CreditsRoll {
        let feed: CreditsFeed = Rc::new(RefCell::new(Some(details)));
        let mut roll = CreditsRoll::new(env, compiled, feed, shell);
        roll.take_feed();
        roll
    }

    /// The details from the feed, where it has them: taken where their
    /// key is the roll's, else absent.
    fn take_feed(&mut self) -> bool {
        let Some(r) = self.feed.borrow_mut().take() else {
            return false;
        };
        let roll = self.credits.roll.clone();
        self.credits = Rc::new(Credits::over(roll, &self.key, r));
        *self.source.borrow_mut() = self.credits.clone();
        true
    }

    fn place(&mut self, viewport: &ddi_actor::screen::Viewport) -> bool {
        let before = (self.screen, self.zoom);
        let vp = viewport.screen;
        self.rain_fit = super::narrow_fit(&self.env, vp);
        let ([_, ty], size) = super::start::title_place(&self.env, viewport);
        let (screen, zoom, compact) = super::compact_fit(&self.env, vp);
        self.title = (ty / zoom, [size[0] / zoom, size[1] / zoom]);
        self.screen = screen;
        self.zoom = zoom;
        self.compact = compact;
        let w = screen[0];
        let cw = if compact {
            w - 24.0
        } else {
            720.0_f32.min(w - 64.0)
        };
        self.column = [(w - cw) / 2.0, cw];
        before != (self.screen, self.zoom)
    }

    /// The roll's top: under the header.
    fn top(&self) -> f32 {
        if self.compact { 60.0 } else { 88.0 }
    }

    /// The lines from the credits, laid out at the column's width.
    fn lay_out(&mut self) {
        let (title_y, [_, title_h]) = self.title;
        let mut b = Builder {
            lines: Vec::new(),
            entries: Vec::new(),
            // The title's line: its middle where the start menu has it.
            y: title_y - title_h / 2.0 - 12.0,
            width: self.column[1],
            compact: self.compact,
            title_h,
            first_at: self.screen[1],
            thanks: self.thanks_style().0,
        };
        lines(&mut b, &self.credits.roll);
        // The thank-you line half a screen below the last, which the roll
        // stops on at the screen's middle (all of it, where it wraps).
        b.gap(self.screen[1] / 2.0);
        let thanks_from = b.lines.len();
        b.wrapped(Style::Thanks, &String::from(pm::credits_roll_thanks()), None);
        self.lines = b.lines;
        self.entries = b.entries;
        self.entry_keys = self.entries.iter().map(Entry::key).collect();
        self.spans = (0..self.entries.len())
            .map(|e| {
                let mut span = [f32::MAX, 0.0_f32];
                for l in self.lines.iter().filter(|l| l.entry == Some(e)) {
                    span[0] = span[0].min(l.y);
                    span[1] = span[1].max(l.y + l.h);
                }
                span
            })
            .collect();
        self.marks = (0..self.entries.len())
            .map(|e| {
                let mut m = [f32::MAX, f32::MIN];
                for l in self.lines.iter().filter(|l| l.entry == Some(e)) {
                    let [a, b] = self.words(l);
                    m = [m[0].min(a), m[1].max(b)];
                }
                m
            })
            .collect();
        let thanks = &self.lines[thanks_from.min(self.lines.len())..];
        let last = match (thanks.first(), thanks.last()) {
            (Some(a), Some(z)) => (a.y + z.y + z.h) / 2.0,
            _ => self.lines.last().map_or(0.0, |l| l.y + l.h / 2.0),
        };
        self.end = (last - self.screen[1] / 2.0).max(0.0);
        self.scroll = self.scroll.clamp(0.0, self.end);
        if self.focus.is_some_and(|f| f >= self.entries.len()) {
            self.focus = None;
        }
    }

    /// The thank-you line's size and weight: larger than a heading, well
    /// under the title, the logo's weight (round CR1d).
    fn thanks_style(&self) -> (f32, u16) {
        (
            self.env.metric("Credits.ThanksSize", 30.0),
            self.env.metric("Credits.ThanksWeight", 800.0) as u16,
        )
    }

    /// The text size, weight and color a line's style draws in (the
    /// thank-you line's are [`Self::thanks_style`]).
    fn font(style: Style) -> (f32, u16, &'static str) {
        match style {
            Style::Heading => (22.0, 700, "Text"),
            Style::Subheading => (15.0, 700, "Muted"),
            Style::SongTitle => (17.0, 700, "Text"),
            Style::Quiet => (12.0, 400, "Muted"),
            _ => (15.0, 400, "Text"),
        }
    }

    /// Where a line's words are across the screen: their left and right.
    fn words(&self, l: &Line) -> [f32; 2] {
        let [cx0, cw] = self.column;
        let mid = self.screen[0] / 2.0;
        match l.style {
            Style::Labeled if !self.compact => {
                let label_w = 180.0_f32.min(cw * 0.3);
                let left = if l.label.is_empty() {
                    cx0 + label_w
                } else {
                    cx0 + label_w - 16.0 - look::mono_width(&l.label, 13.0)
                };
                [left, cx0 + label_w + look::mono_width(&l.text, 15.0)]
            }
            style => {
                let half = look::mono_width(&l.text, Self::font(style).0) / 2.0;
                [mid - half, mid + half]
            }
        }
    }

    fn tree(&mut self, cx: &mut Cx) -> Actor {
        let env = self.env.clone();
        let [w, h] = self.screen;
        let mut children = vec![ground(&env, self.screen)];
        // The rain as the start menu draws it, at its size and zoom.
        let (rain_size, rain_zoom) = self.rain_fit;
        if let Some(rain) = self.rain.actor(&env, cx, rain_size, rain_zoom) {
            let mut f = frame("Rain", vec![rain]);
            let z = rain_zoom / self.zoom;
            if z != 1.0 {
                call(&mut f, "zoom", &[z]);
            }
            children.push(f);
        }
        // The band under the column, the rain beside it: none at all
        // where `Credits.Band` is 0, the roll's lines straight over the
        // rain (round CR1d, the default).
        let band_alpha = env.metric("Credits.Band", 0.0);
        if band_alpha > 0.0 {
            let band_w = self.column[1] + if self.compact { 24.0 } else { 96.0 };
            let mut ground_color = env.color("Ground");
            ground_color[3] = band_alpha;
            let mut band = quad("Band", [band_w, h + 16.0], ground_color);
            call(
                &mut band,
                "softedge",
                &[if self.compact { 8.0 } else { 32.0 }],
            );
            call(&mut band, "xy", &[w / 2.0, h / 2.0]);
            children.push(band);
        }
        children.push(self.roll_actor(cx));
        self.built = Some(self.in_view());
        children.push(self.bar_actor());
        if self.compact {
            // A shade behind the Back button and the title, so that the
            // roll's lines passing under them never show through them;
            // it comes and goes with them (the header's place in
            // `BARS`).
            let mut shade = quad("Header", [w + 64.0, 176.0], env.color("Ground"));
            call(&mut shade, "softedge", &[32.0]);
            call(&mut shade, "xy", &[w / 2.0, 16.0]);
            children.push(shade);
            children.push(super::back_button(&env, [40.0, 40.0], [32.0, 28.0]));
            children.push(left(
                env.text(
                    "Title",
                    &String::from(pm::credits_title()),
                    16.0,
                    700,
                    "Text",
                ),
                64.0,
                28.0,
            ));
        } else {
            children.push(header(&env, cx, w, &String::from(pm::credits_heading())));
            let (to_move, open, back) = (pm::move_hint(), common::open(), common::back());
            children.push(footer(
                &env,
                [w, h],
                &[
                    (&["↑", "↓"], &to_move),
                    (&["ENTER"], &open),
                    (&["ESC"], &back),
                ],
                &[
                    (&[HintAction::Up, HintAction::Down], &to_move),
                    (&[HintAction::Confirm], &open),
                    (&[HintAction::Back], &back),
                ],
                "",
                &[("Link.Back", &back)],
                cx,
            ));
        }
        let mut root = Actor::new(Kind::Frame(children));
        super::transitions(
            &mut root,
            &env,
            &[
                ("Header", Edge::HeaderBar),
                ("Back", Edge::HeaderBar),
                ("Title", Edge::HeaderBar),
                ("Footer", Edge::FooterBar),
                // The band fades in under the roll; the rain and the
                // ground stay as the start menu left them.
                ("Band", Edge::None),
                ("Roll", Edge::Right),
            ],
        );
        // The roll is there from the first frame (its title where the
        // start menu's was): only its leaving slides.
        if let Some(roll) = root.children_mut().iter_mut().find(|c| c.name == "Roll") {
            roll.remove_command("On");
        }
        self.bar_commands(&mut root);
        if self.bars_hidden {
            self.bars_gone(&mut root);
        }
        if self.zoom != 1.0 {
            call(&mut root, "zoom", &[self.zoom]);
        }
        root
    }

    /// The bars hidden at once, as built (the screen's first frame, a
    /// layout made again while they are away): they come in only with
    /// [`Self::show_bars`], never with the screen's entrance.
    fn bars_gone(&self, root: &mut Actor) {
        use crate::ui::{BARS_ON, BARS_STAY};
        for (name, _) in BARS {
            let Some(part) = root.children_mut().iter_mut().find(|c| c.name == name) else {
                continue;
            };
            if part.has_command(BARS_ON) {
                look::command_of(part, BARS_ON, "finishtweening");
                look::command_of(part, BARS_STAY, "finishtweening");
            }
            crate::widgets::play(part, "Bars.Gone");
            part.finish_tweening();
        }
    }

    /// The bars' own commands to hide and come back while the screen
    /// stays (`Bars.Hide`, `Bars.Show`), with the screens' distances and
    /// times.
    fn bar_commands(&self, root: &mut Actor) {
        let t_in = self.env.metric("Motion.Screen", 0.2);
        let t_out = self.env.metric("Motion.Screen.Out", 0.15);
        let dy = self.env.metric("Motion.Slide.Y", 56.0);
        for (name, edge) in BARS {
            let Some(part) = root.children_mut().iter_mut().find(|c| c.name == name) else {
                continue;
            };
            let d = dy * edge;
            look::command_of(
                part,
                "Bars.Hide",
                &format!("finishtweening;accelerate,{t_out};diffusealpha,0;addy,{d}"),
            );
            look::command_of(
                part,
                "Bars.Gone",
                &format!("finishtweening;diffusealpha,0;addy,{d}"),
            );
            look::command_of(
                part,
                "Bars.Show",
                &format!(
                    "finishtweening;decelerate,{t_in};diffusealpha,1;addy,{}",
                    -d
                ),
            );
        }
    }

    fn show_bars(&mut self, root: &mut Actor, show: bool) {
        if self.bars_hidden != show {
            return;
        }
        self.bars_hidden = !show;
        let command = if show { "Bars.Show" } else { "Bars.Hide" };
        for (name, _) in BARS {
            if let Some(part) = root.children_mut().iter_mut().find(|c| c.name == name) {
                crate::widgets::play(part, command);
            }
        }
    }

    /// What of the roll is built: from 120 above the screen to 120 below
    /// it.
    fn window(&self) -> [f32; 2] {
        [self.scroll - 120.0, self.scroll + self.screen[1] + 120.0]
    }

    /// Whether a line is in [`Self::window`].
    fn line_in(l: &Line, [from, to]: [f32; 2]) -> bool {
        !(l.y + l.h < from || l.y > to)
    }

    /// Whether an entry's span is in [`Self::window`].
    fn span_in([top, bottom]: [f32; 2], [from, to]: [f32; 2]) -> bool {
        !(bottom < from || top > to)
    }

    /// The lines and the entries in [`Self::window`] now, and the focus.
    fn in_view(&self) -> InView {
        let window = self.window();
        InView {
            lines: (0..self.lines.len())
                .filter(|&i| Self::line_in(&self.lines[i], window))
                .collect(),
            entries: (0..self.spans.len())
                .filter(|&e| Self::span_in(self.spans[e], window))
                .collect(),
            focus: self.focus,
            title: self.title,
        }
    }

    fn roll_actor(&self, cx: &mut Cx) -> Actor {
        #[cfg(test)]
        self.test.1.set(self.test.1.get() + 1);
        let env = &self.env;
        let [w, h] = self.screen;
        let [cx0, cw] = self.column;
        let mid = w / 2.0;
        let label_w = 180.0_f32.min(cw * 0.3);
        let mut c = Vec::new();
        let window = self.window();
        for (i, l) in self.lines.iter().enumerate() {
            if !Self::line_in(l, window) {
                continue;
            }
            let y = l.y + l.h / 2.0;
            let name = format!("Line{i}");
            match l.style {
                Style::Title => {
                    // The start menu's title, at its size.
                    let [tw, th] = self.title.1;
                    let spec = Spec::new([tw, th], ddi_l10n::msg::common::game_name());
                    let mut title = env
                        .look
                        .component("TitleMenu.Title", &spec)
                        .unwrap_or_else(|| env.text(&name, &spec.text, 30.0, 700, "Text"));
                    title.name = "RollTitle".into();
                    if let Some(source) = env.look.image("TitleMenu.Title") {
                        let side = super::start::title_width(env, self.rain_fit.0[0]);
                        let texture = cx.atlas_texture(source, side);
                        super::sprites_mut(&mut title, &mut |s| s.texture = texture);
                    }
                    call(&mut title, "xy", &[mid, y]);
                    c.push(title);
                }
                Style::Labeled if !self.compact => {
                    if !l.label.is_empty() {
                        c.push(right(
                            env.text(&format!("{name}.Label"), &l.label, 13.0, 400, "Muted"),
                            cx0 + label_w - 16.0,
                            y,
                        ));
                    }
                    c.push(left(
                        env.text(&name, &l.text, 15.0, 400, "Text"),
                        cx0 + label_w,
                        y,
                    ));
                }
                Style::Thanks => {
                    // The logo's face (Dosis at its weight, plain ink),
                    // the language's own faces after it (round CR1d).
                    let (size, weight) = self.thanks_style();
                    let mut t = look::text_weighted(
                        &look::font_for(&*env.look, "Display"),
                        weight,
                        &name,
                        &l.text,
                        size,
                        env.color("Text"),
                    );
                    call(&mut t, "xy", &[mid, y]);
                    c.push(t);
                }
                style => {
                    let (size, weight, color) = Self::font(style);
                    let mut t = env.text(&name, &l.text, size, weight, color);
                    call(&mut t, "xy", &[mid, y]);
                    c.push(t);
                }
            }
        }
        // Each entry's area, round its own words: the quiet mark under
        // them when focused or under the mouse (the same), a hit area
        // over them. Never the column's width, never an outline: the
        // roll's lines are not buttons (round CR1b).
        let pad = [
            env.metric("Credits.MarkPadX", 10.0),
            env.metric("Credits.MarkPadY", 3.0),
        ];
        let radius = env.metric("Credits.MarkRadius", 6.0);
        for (e, &[top, bottom]) in self.spans.iter().enumerate() {
            if !Self::span_in([top, bottom], window) {
                continue;
            }
            let [left, right] = self.marks[e];
            let size = [right - left + 2.0 * pad[0], bottom - top + 2.0 * pad[1]];
            let at = [(left + right) / 2.0, (top + bottom) / 2.0];
            if self.focus == Some(e) {
                let mut lit = quad("Credits.Mark", size, env.color("Credits.Mark"));
                call(&mut lit, "cornerradius", &[radius]);
                call(&mut lit, "xy", &at);
                c.insert(0, lit);
            }
            let mut hit = quad(&format!("Entry{e}"), size, [0.0, 0.0, 0.0, 0.004]);
            call(&mut hit, "cornerradius", &[radius]);
            call(&mut hit, "xy", &at);
            c.push(hit);
        }
        let mut content = frame("Content", c);
        call(&mut content, "y", &[-self.scroll]);
        let mut clip = frame("Roll", vec![content]);
        clip.clip = Some([0.0, 0.0, w, h]);
        clip
    }

    /// The scrollbar's track: at the screen's right edge, between the
    /// bars (round CR1b: never beside the column).
    fn bar_track(&self) -> [f32; 3] {
        let top = self.top();
        let bottom = if self.compact {
            12.0
        } else {
            self.env.metric("Footer.Height", 40.0) + 12.0
        };
        let x = self.screen[0] - BAR - if self.compact { 2.0 } else { 8.0 };
        [x, top, self.screen[1] - top - bottom]
    }

    fn bar_actor(&self) -> Actor {
        let [x, top, h] = self.bar_track();
        let mut bar = look::component_or(
            &*self.env.look,
            "Page.Bar",
            "List.Bar",
            &Spec::new([BAR, h], ""),
        );
        bar.name = "Roll.Bar".into();
        call(&mut bar, "xy", &[x, top]);
        self.place_thumb(&mut bar);
        bar
    }

    fn scrollbar(&self) -> Scrollbar {
        let h = self.bar_track()[2];
        Scrollbar::new(
            f64::from(h),
            f64::from(h * (self.end + self.screen[1]) / self.screen[1]),
            f64::from(self.end.max(1.0)),
        )
    }

    fn place_thumb(&self, bar: &mut Actor) {
        bar.visible = self.end > 0.0;
        if bar.visible {
            self.scrollbar()
                .place_thumb(bar, BAR, f64::from(self.scroll));
        }
    }

    /// The roll as it is now: its lines in view, its scrollbar. Where
    /// the lines and the entries in view, the focus and the title are those
    /// it was built of, only moved (cleanup 7, efficiency 2a); else built
    /// anew.
    fn draw(&mut self, root: &mut Actor, cx: &mut Cx) {
        let now = self.in_view();
        #[cfg(test)]
        let always = self.test.0;
        #[cfg(not(test))]
        let always = false;
        let content = (!always && self.built.as_ref() == Some(&now))
            .then(|| hit::find_mut(root, "Roll"))
            .flatten()
            .and_then(|r| r.children_mut().iter_mut().find(|c| c.name == "Content"));
        match content {
            Some(content) => call(content, "y", &[-self.scroll]),
            None => {
                let fresh = self.roll_actor(cx);
                if let Some(r) = hit::find_mut(root, "Roll") {
                    super::refill(r, fresh);
                }
                self.built = Some(now);
            }
        }
        if let Some(bar) = hit::find_mut(root, "Roll.Bar") {
            self.place_thumb(bar);
        }
    }

    fn scroll_to(&mut self, to: f32, root: &mut Actor, cx: &mut Cx) {
        let to = to.clamp(0.0, self.end);
        if to != self.scroll {
            self.scroll = to;
            self.draw(root, cx);
        }
    }

    /// The entry nearest the screen's middle.
    fn nearest_middle(&self) -> Option<usize> {
        let mid = self.scroll + self.screen[1] / 2.0;
        (0..self.spans.len()).min_by(|&a, &b| {
            let d = |e: usize| ((self.spans[e][0] + self.spans[e][1]) / 2.0 - mid).abs();
            d(a).total_cmp(&d(b))
        })
    }

    /// Entry `e` focused and scrolled into view.
    fn focus_entry(&mut self, e: usize, root: &mut Actor, cx: &mut Cx) {
        self.focus = Some(e);
        let [top, bottom] = self.spans[e];
        let h = self.screen[1];
        let margin = self.top() + 24.0;
        let mut s = self.scroll;
        if top - margin < s {
            s = top - margin;
        }
        if bottom + 80.0 > s + h {
            s = bottom + 80.0 - h;
        }
        self.scroll = s.clamp(0.0, self.end);
        self.draw(root, cx);
    }

    /// Up or Down: the next entry, the nearest the middle first.
    fn step(&mut self, down: bool, root: &mut Actor, cx: &mut Cx) -> bool {
        let next = match self.focus {
            None => self.nearest_middle(),
            Some(f) if down => (f + 1 < self.entries.len()).then_some(f + 1),
            Some(f) => f.checked_sub(1),
        };
        match next {
            Some(n) => {
                self.focus_entry(n, root, cx);
                true
            }
            None => false,
        }
    }

    fn open(&mut self, e: usize, root: &mut Actor, cx: &mut Cx) {
        let Some(entry) = self.entries.get(e).cloned() else {
            return;
        };
        self.focus = Some(e);
        self.draw(root, cx);
        if self.credits.details == Details::Absent {
            // Asked again (the web's fetch once more): the pop-up says
            // they are loading, then shows them or says they are absent.
            let roll = self.credits.roll.clone();
            self.credits = Rc::new(Credits::without_details(roll, Details::Loading));
            *self.source.borrow_mut() = self.credits.clone();
            (self.shell)(CreditsCall::FetchDetails, cx);
        }
        let dialog = CreditDialog::new(
            self.env.clone(),
            self.source.clone(),
            &entry,
            self.shell.clone(),
        );
        self.open = Some(dialog.levels());
        self.held = true;
        cx.overlay(dialog, true);
    }

    /// Input stopped the roll: it shows the bars and stops where it is.
    fn stop(&mut self, root: &mut Actor) {
        self.rolling = None;
        self.show_bars(root, true);
    }

    /// When a person last did something on this screen
    /// ([`Cx::activity`]), never before it opened.
    fn last_doing(&self, cx: &Cx) -> f64 {
        let a = cx.activity();
        match self.opened {
            Some(o) if a > o => a,
            _ => f64::NEG_INFINITY,
        }
    }

    fn leave(&self, cx: &mut Cx) {
        (self.shell)(CreditsCall::Leave, cx);
    }

    fn state_name(&self, cx: &Cx) -> &'static str {
        if self.env.reduced() {
            "still"
        } else if cx.dialog_over() || self.held {
            "held"
        } else if self.rolling.is_some() {
            "rolling"
        } else if self.scroll >= self.end {
            "ended"
        } else {
            "paused"
        }
    }

    fn publish(&mut self, cx: &Cx) {
        let (levels, rows, links, items) = match &self.open {
            Some(l) => {
                let l = l.borrow();
                (
                    l.titles.clone(),
                    l.rows.clone(),
                    l.links.clone(),
                    l.items.clone(),
                )
            }
            None => Default::default(),
        };
        let view = CreditsView {
            state: self.state_name(cx).into(),
            details: self.credits.details.name().into(),
            scroll: self.scroll,
            end: self.end,
            bars: !self.bars_hidden,
            entries: self.entry_keys.clone(),
            focus: self.focus.map_or(-1, |f| f as i32),
            screens: (self.end + self.screen[1]) / self.screen[1],
            levels,
            rows,
            links,
            items,
        };
        if self.published.as_ref() == Some(&view) && self.env.state.borrow().screen == "credits" {
            return;
        }
        let mut st = self.env.state.borrow_mut();
        st.screen = "credits".into();
        st.compact = self.compact;
        st.scroll = self.scroll;
        st.page_focus = view.focus;
        st.page_items = view.entries.clone();
        st.credits = Some(view.clone());
        drop(st);
        self.published = Some(view);
    }

    fn entry_of(t: &hit::Target) -> Option<usize> {
        t.chain
            .iter()
            .find_map(|n| n.strip_prefix("Entry")?.parse().ok())
    }

    /// Distance rolled `t` seconds after it began, eased in over the ramp.
    fn rolled(&self, t: f64) -> f32 {
        let speed = f64::from(self.env.metric("Credits.Speed", 40.0));
        let ramp = f64::from(self.env.metric("Credits.Ramp", 0.5)).max(0.0);
        let t = t.max(0.0);
        let d = if ramp <= 0.0 {
            speed * t
        } else if t < ramp {
            speed * t * t / (2.0 * ramp)
        } else {
            speed * (t - ramp / 2.0)
        };
        d as f32
    }

    /// Where the roll is `t` seconds after it began rolling from `from`:
    /// as [`Self::rolled`], then braking evenly to a stop at the end over
    /// `Credits.EndEase` seconds from full speed (round CR1b), its speed
    /// never jumping. Reaches the end exactly and stays.
    fn rolled_to(&self, from: f32, t: f64) -> f32 {
        let end = f64::from(self.end);
        let from = f64::from(from);
        if from >= end {
            return self.end;
        }
        let speed = f64::from(self.env.metric("Credits.Speed", 40.0)).max(1e-3);
        let ramp = f64::from(self.env.metric("Credits.Ramp", 0.5)).max(0.0);
        let ease = f64::from(self.env.metric("Credits.EndEase", 1.5)).max(0.0);
        // Braking from full speed takes this far.
        let brake = speed * ease / 2.0;
        let t = t.max(0.0);
        let at = from + f64::from(self.rolled(t));
        let start = (end - brake).max(from);
        if ease <= 0.0 || at <= start {
            return at.min(end) as f32;
        }
        // When it reached the brake's start, and how fast it went then.
        let d = start - from;
        let (t1, v) = if ramp > 0.0 && d < speed * ramp / 2.0 {
            let t1 = (2.0 * ramp * d / speed).sqrt();
            (t1, speed * t1 / ramp)
        } else {
            (d / speed + ramp / 2.0, speed)
        };
        let left = end - start;
        if v <= 1e-6 || left <= 0.0 {
            return self.end;
        }
        // Even braking over what is left: from `v` to 0 in `2·left/v`.
        let stop = 2.0 * left / v;
        let tau = (t - t1).clamp(0.0, stop);
        let a = v / stop;
        (start + v * tau - a * tau * tau / 2.0).min(end) as f32
    }
}

impl Screen for CreditsRoll {
    fn name(&self) -> &str {
        "credits"
    }

    fn shared_bars(&self) -> bool {
        true
    }

    fn bars_shown(&self) -> bool {
        !self.bars_hidden
    }

    fn hides_pointer(&self) -> bool {
        self.bars_hidden
    }

    fn defer_initial_focus(&self) -> bool {
        true
    }

    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn active_element(&self, focused: Option<&str>) -> Option<String> {
        match focused {
            // No outline on the roll's entries (round CR1b): its mark
            // (`Credits.Mark`) is drawn by the roll itself, the same for
            // the mouse and the keys.
            Some("Roll") => None,
            Some("Back") if !self.compact => Some("Link.Back".into()),
            f => f.map(str::to_owned),
        }
    }

    fn cursor(&self, target: &hit::Target) -> Option<crate::request::Cursor> {
        Self::entry_of(target).map(|_| crate::request::Cursor::Pointer)
    }

    fn moving(&self) -> bool {
        self.rolling.is_some()
    }

    fn animating(&self) -> bool {
        self.live.animating(&self.env) || self.rain.animating(&self.env) || self.rolling.is_some()
    }

    fn wake_at(&self) -> Option<f64> {
        self.wake
    }

    fn focusables(&self) -> Vec<Focusable> {
        let mut v = vec![Focusable::new_list("Roll"), Focusable::new("Back")];
        if !self.compact {
            v.push(Focusable::new("Link.Back"));
        }
        v
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.take_feed();
        self.place(cx.viewport());
        self.lay_out();
        // The press that opened the screen is not counted: it rolls from
        // its first frame, its bars away (but under reduced motion).
        if self.opened.is_none() {
            self.opened = Some(cx.time());
            self.bars_hidden = !self.env.reduced();
        }
        let root = self.tree(cx);
        self.publish(cx);
        root
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        if !cx.is_current_screen() {
            return;
        }
        let now = cx.time();
        self.take_feed();
        if self.place(cx.viewport()) {
            self.lay_out();
            let left = root.tween_time_left();
            *root = self.tree(cx);
            super::relaid(root, left, cx);
        }
        self.rain.tick(&self.env, cx, root, self.rain_fit.0);
        self.live.tick(root, "Wordmark", &self.env, cx);
        self.live.tick(root, "RollTitle", &self.env, cx);
        // A pop-up open holds it; its closing counts as input.
        if cx.dialog_over() {
            self.held = true;
        } else if self.held {
            self.held = false;
            self.open = None;
            self.quiet_from = now;
        }
        if self.held {
            self.quiet_from = now;
        }
        let idle = f64::from(self.env.metric("Credits.Idle", 3.0));
        let last = self.last_doing(cx).max(self.quiet_from);
        let quiet = now - last;
        // Under the web's loader it waits: it rolls from where the
        // loader reveals it.
        let free = !self.env.reduced() && !self.held && self.grabbed.is_none() && !cx.holding();
        if free && self.rolling.is_none() && quiet >= idle {
            if self.scroll < self.end {
                // It rolls (again) from where it is: the focus let go,
                // the bars and the pointer hidden.
                self.rolling = Some((now, self.scroll));
                self.focus = None;
                if matches!(cx.focused(), Some("Back" | "Link.Back")) {
                    cx.focus("Roll");
                }
                self.show_bars(root, false);
            } else if !self.bars_hidden {
                // At the end, left alone again: the bars go, the roll
                // stays.
                self.focus = None;
                if matches!(cx.focused(), Some("Back" | "Link.Back")) {
                    cx.focus("Roll");
                }
                self.show_bars(root, false);
                self.draw(root, cx);
            }
        }
        if quiet < idle && self.rolling.is_none() {
            // Someone did something (the mouse moved, a pop-up closed):
            // the bars come, wherever it stands.
            self.show_bars(root, true);
        }
        if let Some((since, from)) = self.rolling {
            if !free || quiet < idle {
                self.stop(root);
            } else {
                let to = self.rolled_to(from, now - since);
                self.scroll = to;
                if to >= self.end {
                    // The end, eased into: it stays, and so do the bars
                    // away (they come with input alone).
                    self.rolling = None;
                }
                self.draw(root, cx);
            }
        } else if self.env.reduced() || self.held {
            self.show_bars(root, true);
        }
        self.wake =
            (self.rolling.is_none() && free && (self.scroll < self.end || !self.bars_hidden))
                .then_some(last + idle);
        self.publish(cx);
    }

    fn message(&mut self, m: &Message, root: &mut Actor, cx: &mut Cx) {
        if m.name == crate::controller_hints::CHANGED {
            let left = root.tween_time_left();
            *root = self.tree(cx);
            super::relaid(root, left, cx);
        }
        // The details came: nothing of the roll changes (its pop-up
        // follows them, [`CreditDialog`]).
        if m.name == super::page::PAGE_CHANGED {
            self.take_feed();
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        let handled = self.handle(input, root, cx);
        self.publish(cx);
        handled
    }
}

impl CreditsRoll {
    fn handle(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        // Input from the person (not a hover picked again under a still
        // mouse as the roll moves): it stops the roll at once.
        // (A focus a key or a press moved counts; one the roll moved
        // itself does not.)
        let real = self.last_doing(cx) >= cx.time();
        let was_rolling = self.rolling.is_some();
        if real {
            self.stop(root);
            self.quiet_from = cx.time();
        }
        let on_roll = cx.focused().is_none_or(|f| f == "Roll");
        let page = self.screen[1] * 0.85;
        match input {
            Input::Menu { action, repeat } => match action {
                MenuAction::Up | MenuAction::Left if on_roll => {
                    if self.focus == Some(0) && !repeat {
                        self.focus = None;
                        self.draw(root, cx);
                        return Handled::No;
                    }
                    if !self.step(false, root, cx) {
                        self.scroll_to(self.scroll - 80.0, root, cx);
                    }
                    Handled::Yes
                }
                MenuAction::Down | MenuAction::Right if on_roll => {
                    if !self.step(true, root, cx) {
                        self.scroll_to(self.scroll + 80.0, root, cx);
                    }
                    Handled::Yes
                }
                MenuAction::Start if on_roll => {
                    match self.focus {
                        Some(f) => self.open(f, root, cx),
                        None => {
                            self.step(true, root, cx);
                        }
                    }
                    Handled::Yes
                }
                MenuAction::Back => {
                    self.leave(cx);
                    Handled::Yes
                }
                _ => Handled::No,
            },
            Input::Step { by } => {
                self.scroll_to(self.scroll + page * (*by as f32).signum(), root, cx);
                Handled::Yes
            }
            Input::Key(k) if k.down => match k.code.as_str() {
                "PageDown" => {
                    self.scroll_to(self.scroll + page, root, cx);
                    Handled::Yes
                }
                "PageUp" => {
                    self.scroll_to(self.scroll - page, root, cx);
                    Handled::Yes
                }
                "Home" => {
                    self.scroll_to(0.0, root, cx);
                    Handled::Yes
                }
                "End" => {
                    self.scroll_to(self.end, root, cx);
                    Handled::Yes
                }
                _ => Handled::No,
            },
            Input::Wheel { delta, .. } => {
                self.scroll_to(self.scroll + delta[1] / self.zoom, root, cx);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture,
                pos,
                ..
            } if t.within("Roll.Bar") => {
                let y = hit::local_point(root, &hit::IDENTITY, "Roll.Bar", *pos)
                    .map_or(pos[1] - self.bar_track()[1], |p| p[1]);
                if let Some(to) = self.scrollbar().gesture(
                    *gesture,
                    f64::from(y / self.zoom),
                    f64::from(self.scroll),
                    &mut self.grabbed,
                ) {
                    self.scroll_to(to as f32, root, cx);
                }
                Handled::Yes
            }
            Input::Pointer {
                gesture: Gesture::Press,
                kind,
                ..
            } => {
                // A finger on a moving roll only stops it (a moving line
                // is easily missed); a mouse's move stopped it already.
                self.swallow_tap = was_rolling && !matches!(kind, PointerKind::Mouse);
                Handled::No
            }
            Input::Pointer {
                gesture: Gesture::Drag { delta },
                ..
            } => {
                self.swallow_tap = false;
                self.scroll_to(self.scroll - delta[1] / self.zoom, root, cx);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } => {
                if std::mem::take(&mut self.swallow_tap) {
                    return Handled::Yes;
                }
                match Self::entry_of(t) {
                    Some(e) => {
                        cx.focus("Roll");
                        self.open(e, root, cx);
                        Handled::Yes
                    }
                    None => Handled::No,
                }
            }
            Input::Hover { target: Some(t) } if real => {
                if let Some(e) = Self::entry_of(t)
                    && self.focus != Some(e)
                {
                    self.focus = Some(e);
                    self.draw(root, cx);
                }
                Handled::No
            }
            Input::Activate { name } if name == "Link.Back" || name == "Back" => {
                self.leave(cx);
                Handled::Yes
            }
            Input::Activate { name } if name == "Roll" => {
                if let Some(f) = self.focus {
                    self.open(f, root, cx);
                }
                Handled::Yes
            }
            // The first key: the entry nearest the middle, nothing else.
            Input::Focus { to, .. } if to.as_deref() == Some("Roll") => {
                if self.focus.is_none()
                    && let Some(e) = self.nearest_middle()
                {
                    self.focus_entry(e, root, cx);
                } else {
                    self.draw(root, cx);
                }
                Handled::No
            }
            Input::Focus { from, .. } if from.as_deref() == Some("Roll") => {
                self.draw(root, cx);
                Handled::No
            }
            _ => Handled::No,
        }
    }
}

/// Lines as the roll lays them out.
struct Builder {
    lines: Vec<Line>,
    entries: Vec<Entry>,
    y: f32,
    width: f32,
    compact: bool,
    title_h: f32,
    /// Where the first line after the title begins at the latest: the
    /// screen's bottom, so the roll's lines come up from below while the
    /// title stands where the start menu had it.
    first_at: f32,
    /// The thank-you line's size (`Credits.ThanksSize`).
    thanks: f32,
}

impl Builder {
    fn height(&self, style: Style) -> f32 {
        match style {
            Style::Title => self.title_h + 24.0,
            Style::Heading => 40.0,
            Style::Subheading => 30.0,
            Style::SongTitle => 26.0,
            Style::Thanks => (self.thanks * 1.4).round(),
            Style::Quiet => 18.0,
            Style::Name | Style::Labeled => 22.0,
        }
    }

    fn push(&mut self, style: Style, text: String, entry: Option<usize>) {
        let h = self.height(style);
        self.lines.push(Line {
            y: self.y,
            h,
            style,
            text,
            label: String::new(),
            entry,
        });
        self.y += h;
    }

    fn gap(&mut self, h: f32) {
        self.y += h;
    }

    fn entry(&mut self, e: Entry) -> usize {
        self.entries.push(e);
        self.entries.len() - 1
    }

    fn size(&self, style: Style) -> f32 {
        match style {
            Style::Heading => 22.0,
            Style::SongTitle => 17.0,
            Style::Thanks => self.thanks,
            Style::Quiet => 12.0,
            Style::Subheading => 15.0,
            _ => 15.0,
        }
    }

    /// `text` centered, wrapped to the column.
    fn wrapped(&mut self, style: Style, text: &str, entry: Option<usize>) {
        for l in wrap_lines(text, self.width, self.size(style)) {
            self.push(style, l, entry);
        }
    }

    /// `names` beside `label` (upright: under it), wrapped.
    fn labeled(&mut self, label: &str, names: &str, entry: Option<usize>) {
        if self.compact {
            self.push(Style::Quiet, label.to_string(), entry);
            self.wrapped(Style::Name, names, entry);
            return;
        }
        let label_w = 180.0_f32.min(self.width * 0.3);
        for (i, l) in wrap_lines(names, self.width - label_w, 15.0)
            .into_iter()
            .enumerate()
        {
            let h = self.height(Style::Labeled);
            self.lines.push(Line {
                y: self.y,
                h,
                style: Style::Labeled,
                text: l,
                label: if i == 0 {
                    label.to_string()
                } else {
                    String::new()
                },
                entry,
            });
            self.y += h;
        }
    }
}

/// Names joined as the roll shows them.
fn joined(names: &[String]) -> String {
    UiText::data(names.join(" · ")).into()
}

/// A record's part's name ("music") as the roll labels it.
pub(crate) fn part_label(part: &str) -> String {
    match part {
        "music" => pm::credits_roll_music().into(),
        "charts" => pm::credits_roll_charts().into(),
        "graphics" => pm::credits_roll_graphics().into(),
        other => UiText::data(other).into(),
    }
}

/// A group's line's label.
pub(crate) fn group_label(group: &str) -> String {
    match group {
        "fonts" => pm::credits_roll_fonts().into(),
        "video" => pm::credits_roll_video().into(),
        "code" => pm::credits_roll_code().into(),
        "emoji" => pm::credits_roll_emoji().into(),
        "hand" => pm::credits_roll_hand().into(),
        "libraries" => pm::credits_roll_libraries().into(),
        "tools" => pm::credits_roll_tools().into(),
        "speech" => pm::credits_roll_speech().into(),
        "assistants" => pm::credits_roll_assistants().into(),
        other => UiText::data(other).into(),
    }
}

/// A person's name as the language shows it with its Latin letters.
pub(crate) fn person_name(name: &str, latin: &str) -> String {
    if latin.is_empty() {
        UiText::data(name).into()
    } else {
        pm::credits_name_latin(name, latin).into()
    }
}

/// Every name of "Special thanks" with its group, in the roll's order:
/// what [`Entry::Thanks`] counts.
pub(crate) fn thanks_names(r: &Roll) -> impl Iterator<Item = (&ThanksGroup, &ThanksName)> {
    r.thanks
        .iter()
        .flat_map(|g| g.names.iter().map(move |n| (g, n)))
}

/// A name of "Special thanks" as shown: the name, as the language writes
/// it where the name has a key and this build its message (Japanese: ゾイ
/// for Zoe), else as written; with their chat where the line is both.
pub(crate) fn thanks_name(n: &ThanksName) -> String {
    let name: String = (!n.key.is_empty())
        .then(|| ddi_l10n::message(&format!("pages-credits-thanks-name-{}", n.key)))
        .flatten()
        .unwrap_or_else(|| UiText::data(&n.name))
        .into();
    if n.chat {
        pm::credits_thanks_chat(&name).into()
    } else {
        name
    }
}

/// A reason of "Special thanks" (`credits/thanks.toml`'s key) in words;
/// `None` for none, or for a key this build does not know.
pub(crate) fn thanks_reason(reason: &str) -> Option<String> {
    match reason {
        "livestreams" => Some(pm::credits_thanks_livestreams().into()),
        _ => None,
    }
}

/// The roll's entries, in its order.
pub fn entries(r: &Roll) -> Vec<Entry> {
    let mut b = Builder {
        lines: Vec::new(),
        entries: Vec::new(),
        y: 0.0,
        width: 720.0,
        compact: false,
        title_h: 48.0,
        first_at: 0.0,
        thanks: 30.0,
    };
    lines(&mut b, r);
    b.entries
}

/// The roll's lines' texts in its order, each with its heading's rank
/// (1 a heading, 2 a subheading, 0 a line): a test's view, no heading
/// without lines under it.
pub fn texts(r: &Roll) -> Vec<(u8, String)> {
    let mut b = Builder {
        lines: Vec::new(),
        entries: Vec::new(),
        y: 0.0,
        width: 720.0,
        compact: false,
        title_h: 48.0,
        first_at: 0.0,
        thanks: 30.0,
    };
    lines(&mut b, r);
    b.lines
        .into_iter()
        .filter(|l| l.style != Style::Title)
        .map(|l| {
            let rank = match l.style {
                Style::Heading => 1,
                Style::Subheading => 2,
                _ => 0,
            };
            (rank, l.text)
        })
        .collect()
}

/// The roll's lines, in its order (5.2). A heading only over lines.
fn lines(b: &mut Builder, r: &Roll) {
    b.push(Style::Title, String::new(), None);
    b.gap(24.0_f32.max(b.first_at - b.y));
    // Made by.
    if !r.people.is_empty() {
        b.push(Style::Heading, pm::credits_roll_made_by().into(), None);
        for (i, p) in r.people.iter().enumerate() {
            let e = b.entry(Entry::Person(i));
            b.wrapped(Style::Name, &person_name(&p.name, &p.latin), Some(e));
        }
        b.gap(40.0);
    }
    // With the work of.
    if !(r.songs.is_empty() && r.noteskins.is_empty() && r.readings.is_empty()) {
        b.push(Style::Heading, pm::credits_roll_with_work().into(), None);
        b.gap(12.0);
    }
    for line in &r.songs {
        let e = b.entry(Entry::Song(line.song));
        b.wrapped(
            Style::SongTitle,
            UiText::data(&line.title).as_ref(),
            Some(e),
        );
        for p in &line.parts {
            if !p.people.is_empty() {
                b.labeled(&part_label(&p.part), &joined(&p.people), Some(e));
            }
        }
        b.gap(20.0);
    }
    for collection in &r.collections {
        b.wrapped(
            Style::Quiet,
            pm::credits_roll_from(collection).as_ref(),
            None,
        );
    }
    if !r.noteskins.is_empty() {
        b.gap(28.0);
        b.push(Style::Subheading, pm::credits_noteskins().into(), None);
        for (i, k) in r.noteskins.iter().enumerate() {
            let e = b.entry(Entry::Noteskin(i));
            b.labeled(UiText::data(&k.name).as_ref(), &joined(&k.people), Some(e));
        }
    }
    if !r.readings.is_empty() {
        b.gap(28.0);
        b.push(
            Style::Subheading,
            pm::credits_roll_announcer_voice().into(),
            None,
        );
        for (i, k) in r.readings.iter().enumerate() {
            let e = b.entry(Entry::Reading(i));
            b.labeled(
                &String::from(pm::credits_roll_readings()),
                &joined(&k.people),
                Some(e),
            );
        }
    }
    // Built with.
    if !(r.groups.is_empty() && r.marks.is_empty()) {
        b.gap(48.0);
        b.push(Style::Heading, pm::credits_roll_built_with().into(), None);
        b.gap(12.0);
    }
    for (i, g) in r.groups.iter().enumerate() {
        let e = b.entry(Entry::Group(i));
        let names: String = match g.group.as_str() {
            "libraries" => pm::credits_roll_libraries_count(g.count).into(),
            "tools" if g.names.len() > 3 => {
                pm::credits_roll_more(joined(&g.names[..3]), g.names.len() - 3).into()
            }
            _ => joined(&g.names),
        };
        b.labeled(&group_label(&g.group), &names, Some(e));
    }
    if !r.marks.is_empty() {
        b.gap(28.0);
        for (i, m) in r.marks.iter().enumerate() {
            let e = b.entry(Entry::Mark(i));
            b.wrapped(Style::Quiet, UiText::data(&m.line).as_ref(), Some(e));
        }
    }
    // Special thanks (round CR1d): each group's names, then its reason
    // under them; a name opens a pop-up only where it has more to show.
    if !r.thanks.is_empty() {
        b.gap(48.0);
        b.push(Style::Heading, pm::credits_roll_special_thanks().into(), None);
        b.gap(12.0);
        let mut flat = 0;
        for g in &r.thanks {
            for n in &g.names {
                let e = (!n.link.is_empty()).then(|| b.entry(Entry::Thanks(flat)));
                b.wrapped(Style::Name, &thanks_name(n), e);
                flat += 1;
            }
            if let Some(reason) = thanks_reason(&g.reason) {
                b.gap(4.0);
                b.wrapped(Style::Quiet, &reason, None);
            }
            b.gap(20.0);
        }
    }
    // The game's source code and its licence, then Privacy and Terms
    // of use.
    b.gap(40.0);
    let e = b.entry(Entry::Game);
    b.push(Style::Name, pm::credits_roll_source_code().into(), Some(e));
    let e = b.entry(Entry::Privacy);
    b.push(Style::Name, pm::privacy().into(), Some(e));
    let e = b.entry(Entry::Terms);
    b.push(Style::Name, pm::terms().into(), Some(e));
}

#[cfg(test)]
#[path = "credits_roll_tests.rs"]
mod tests;
