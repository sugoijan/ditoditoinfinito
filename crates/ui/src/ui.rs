//! The driver: events in, requests out, frames stepped and drawn.
//!
//! **Per event** the shell calls [`Ui::handle`] in its own handler and
//! carries out the [`Outcome`]'s requests before the handler returns, so
//! those that need a user gesture still have it (P2); `consumed` says
//! whether to `preventDefault`. What counts as a gesture is the HTML
//! standard's activation-triggering input: a key press other than Escape,
//! a mouse button's press, a touch's or a pen's release; a mouse's
//! release counts within [`ACTIVATION_WINDOW`] of its press (browsers keep
//! the press's activation for a while: Chrome and Firefox 5 s, Safari
//! about 1 s), so a click, which fires on release, may start sound. A long
//! press fires from a frame and is never one, nor is the lift after it.
//! Where gestures are required (the web), a request that needs one made
//! outside one is refused: the screen that made it gets
//! [`Input::NeedsGesture`] and asks again from the next activation (a copy
//! whose answer it waits for is answered instead, as the shell answers one
//! the clipboard refused). Nothing is queued for later, so nothing stale
//! fires on an unrelated tap.
//!
//! **Per frame** [`Ui::update`] steps key repeats, long presses, the
//! actors (tweens, effects), the screens and their transitions;
//! [`Ui::draw`] measures text and draws every layer, bottom first, into a
//! list of [`Drawn`] in virtual pixels; [`Ui::take_requests`] collects
//! what frames asked for. [`Ui::needs_redraw`] says whether a frame is
//! needed at all (P13).
//!
//! **Layers**, bottom first: screens, each over the last, every one
//! drawn; overlays belong to the layer that opened them, are drawn and
//! take input directly above it, and leave with it. Popups pass on input
//! they leave; dialogs are modal (input and focus stay inside, a press
//! outside is [`Input::Outside`]). Input goes down from the top through
//! popups to the first dialog or screen. A screen pushed from a dialog
//! goes above it. A layer takes input as soon as it starts coming in; one
//! leaving (or covering, or covered) takes none, so a press while the
//! last screen leaves is dropped rather than acting on a screen not seen
//! yet; a layer that drops out of the input's way (covered, leaving) has
//! its pointers cancelled.
//!
//! **Transitions** follow `ScreenWithMenuElements` (`TweenOnScreen`,
//! `StartTransitioningScreen`, `Cancel`) and `Transition`
//! (`src/Transition.cpp`): coming in, the root plays `On` and a child
//! named `In` plays `StartTransitioning`; leaving, `Off` and `Out`;
//! backing out, `Cancel` and the `Cancel` child (else `Out`). The
//! transition lasts as long as the tweens these queued anywhere in the
//! tree, measured once when it starts (StepMania measures the screen's
//! tween time left and hibernates its `Out` to end with it), so a looping
//! command cannot hold a screen forever. Screens follow each other, never
//! cross: a screen pushed over another ([`Cx::push`]) waits for the one
//! under it to play `Off` and `Out` (covered, it stays as those left it),
//! and that one plays `On` and `In` again once the screen over it has
//! left. A [`UiRequest::Navigate`] or [`UiRequest::Back`] from a screen
//! (the web's way between its pages) leaves the same way: the current
//! screen plays `Off` (or `Cancel`, backing out) and the request goes out
//! once it has, the layer kept as it ended, taking nothing, until the
//! shell acts on it. Both shells see the same sequence; the shell's own
//! [`Ui::push`] is immediate.

use ddi_actor::screen::Viewport;
use ddi_actor::text::TextMeasure;
use ddi_actor::{Actor, Blend, Clocks, Depth, Drawn, Kind, Problems, Quad, UNTEXTURED, View};

use crate::controller_hints::{self as hints, Hints};
use crate::event::{
    KeyEvent, MenuEvent, PointerEvent, PointerKind, PointerPhase, TextEvent, UiEvent, WheelEvent,
    buttons,
};
use crate::gesture::{Gesture, Tracker};
use crate::hit::{self, Affine, IDENTITY, Target};
use crate::message::Message;
use crate::nav::{self, MenuAction, Repeater, Source};
use crate::request::{CssRect, Cursor, InputHints, UiRequest, copy_answer};
use crate::screen::{Cx, Handled, Input, Mark, Op, Screen, Spot, Stage, TextChange, Waiting};
use crate::text_field::{KeyResult, TextField, TextMode};
use crate::textures::TextureTable;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// The message screens hear when the design size changed
/// ([`Ui::set_design`]).
pub const DESIGN_MESSAGE: &str = "DesignChanged";

/// The commands the shared bars' parts (the header and the footer, and
/// what sits in them) take in place of `On`, `Off` and `Cancel`
/// (`screens::transitions`): the UI plays them only where the bars come or
/// go, to or from a screen without them. From a screen with bars to
/// another, the leaving screen's stay as they are while it leaves and the
/// coming screen's show at once ([`BARS_STAY`]): the bars stay put, only
/// what is in them changing.
pub const BARS_ON: &str = "BarsOn";
pub const BARS_OFF: &str = "BarsOff";
pub const BARS_CANCEL: &str = "BarsCancel";
pub const BARS_STAY: &str = "BarsStay";

/// Whether `a`'s tree has the shared bars ([`BARS_OFF`] on a part).
pub fn has_bars(a: &Actor) -> bool {
    a.has_command(BARS_OFF) || a.children().iter().any(has_bars)
}

/// How long after a mouse press its release still counts as a gesture,
/// host milliseconds (Safari's transient activation, the shortest).
pub const ACTIVATION_WINDOW: f64 = 1000.0;

/// The focus ring drawn by default (a theme may draw its own and turn
/// this off, [`Ui::set_focus_ring`]): this far outside the actor, this
/// thick, this color (virtual pixels, encoded RGBA).
pub const RING_GAP: f32 = 3.0;
pub const RING_WIDTH: f32 = 2.0;
pub const RING_COLOR: [f32; 4] = [1.0, 0.78, 0.2, 1.0];
/// The caret and the composition's underline, as a fraction of the text's
/// size (at least a virtual pixel), and the selection's color.
pub const CARET_WIDTH: f32 = 1.0 / 14.0;
pub const SELECTION_COLOR: [f32; 4] = [0.35, 0.55, 1.0, 0.4];

/// What an event came to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    /// A screen, the field being typed into or menu navigation took it:
    /// the shell calls `preventDefault` (arrows, Space, Tab, Page Up and
    /// Down a screen used, ctrl+wheel it scrolled). Keys the textarea
    /// edits with are not consumed.
    pub consumed: bool,
    /// For the shell to carry out now.
    pub requests: Vec<UiRequest>,
}

#[derive(Debug)]
enum Phase {
    Entering(f32),
    Active,
    Leaving(f32),
    /// A screen playing its `Off` before the one pushed over it
    /// ([`Layer::then`]) comes in.
    Covering(f32),
    /// A screen under another, as its `Off` left it: it plays `On` again
    /// once the one over it has left.
    Covered,
    /// Left with a request ([`Layer::leave_with`]) the shell has yet to
    /// act on: drawn as it ended, taking nothing.
    Left,
}

impl Phase {
    /// Taking input: active, or coming in (a press during an entrance is
    /// the new screen's; one while the last screen leaves is dropped).
    fn takes_input(&self) -> bool {
        matches!(self, Phase::Active | Phase::Entering(_))
    }

    /// Moving: a frame is needed.
    fn in_transition(&self) -> bool {
        matches!(
            self,
            Phase::Entering(_) | Phase::Leaving(_) | Phase::Covering(_)
        )
    }

    /// On its way out, or out: not the current screen.
    fn going(&self) -> bool {
        matches!(self, Phase::Leaving(_) | Phase::Covering(_) | Phase::Left)
    }
}

/// No input for this long before Settings' pictures are drawn ahead, and
/// after any, or after the screens last changed (round PL, round PA2,
/// [`Ui::ahead`]).
pub const AHEAD_IDLE: f64 = 1.0;

/// Whether Settings' pictures may be drawn ahead now, as far as the
/// screens go ([`Ui::ahead`], round PA2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ahead {
    /// The screens wait on the player, at rest and idle: open.
    Open,
    /// Not now: before the reveal, a screen moving or not waiting yet,
    /// within [`AHEAD_IDLE`] of an input or of a screen's coming or going.
    Waiting,
    /// Gameplay shows ([`crate::Waiting::Gameplay`]): shut, and the skin
    /// drawing ahead readied let go.
    Play,
}

struct Layer {
    id: u64,
    screen: Box<dyn Screen>,
    root: Actor,
    phase: Phase,
    /// What comes in once this one has left ([`Cx::replace`]) or played
    /// its `Off` under it ([`Cx::push`]).
    then: Option<Box<dyn Screen>>,
    /// The request this screen leaves with ([`UiRequest::Navigate`],
    /// [`UiRequest::Back`]): sent once it has left.
    leave_with: Option<UiRequest>,
    focused: Option<String>,
    overlay: bool,
    modal: bool,
    /// An overlay's: the layer that opened it.
    owner: Option<u64>,
    /// The app's chrome ([`Ui::push_chrome`]): always on top, focused
    /// and given menu actions only while it has the menu's focus
    /// ([`Ui::chrome_focused`]), pointers on its actors.
    chrome: bool,
    /// The screen size (virtual pixels) its root was built for: an
    /// overlay is built again when it changes (a window resized, the
    /// chrome's banner come or gone), since dialogs lay out only there.
    built: [f32; 2],
    /// A screen's: what [`Screen::shown`] last told it (covered or
    /// leaving: not shown).
    shown: bool,
    /// Leaving or covered for a screen with the shared bars too: its bars
    /// stayed as they were ([`BARS_ON`]), and the next screen's show at
    /// once.
    bars_kept: bool,
}

/// A pointer held down: where its gesture goes.
struct Pointer {
    id: u64,
    layer: u64,
    target: Option<Target>,
    tracker: Tracker,
    kind: PointerKind,
    /// Host time of the press.
    down: f64,
    /// Where it is, virtual pixels.
    pos: [f32; 2],
}

struct ActiveText {
    layer: u64,
    name: String,
    field: TextField,
}

/// A layer's state, for tests and the debug view.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerInfo {
    pub name: String,
    pub overlay: bool,
    pub modal: bool,
    /// `"in"`, `"active"`, `"out"` (leaving, or left with a request the
    /// shell has yet to act on), `"covering"` (playing its `Off` before
    /// the screen pushed over it comes in) or `"covered"` (under another
    /// screen).
    pub phase: &'static str,
    pub focused: Option<String>,
}

/// What a controller's held control produced when pressed
/// ([`UiEvent::Pad`]), so its release (or its pad's going) releases that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    Menu(MenuAction),
    Raw,
    Unbound,
}

/// Broadcast by a shell whose window was asked to close (its close
/// button, the app's Quit) while the current screen asks before it is
/// left ([`Screen::guards_leaving`]): that screen asks, and requests
/// [`crate::UiRequest::Quit`] itself if the player says to leave. A shell
/// asked again while the question is open ([`LEAVE_QUESTION`] among the
/// layers) closes without it.
pub const CLOSE_REQUESTED: &str = "App.CloseRequested";

/// The name of the question's layer.
pub const LEAVE_QUESTION: &str = "room-leave";

/// The UI: screens, input routing, focus, typing, transitions.
/// The modifier that, with the comma, opens Settings
/// ([`Ui::set_settings_key`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsKey {
    /// No key: a Mac's desktop app, whose app menu has the item (⌘,).
    #[default]
    None,
    /// Ctrl and the comma (Shift allowed, for layouts whose comma needs
    /// it): the web, Windows and Linux.
    Ctrl,
}

impl SettingsKey {
    /// Whether `m` is this key's modifier.
    pub fn matches(self, m: &crate::event::Modifiers) -> bool {
        match self {
            SettingsKey::None => false,
            SettingsKey::Ctrl => m.ctrl && !m.alt && !m.meta,
        }
    }
}

pub struct Ui {
    /// What controller hints are drawn from ([`Ui::hints`]).
    hints: Rc<Hints>,
    /// Controls held, by `(slot, control)`, and what each produced.
    pad_held: HashMap<(u32, String), Held>,
    /// Whether a pad's press counts as a user gesture ([`Ui::set_pad_gesture`]).
    pad_gesture: bool,
    design: [f32; 2],
    viewport: Viewport,
    mode: TextMode,
    gestures: bool,
    /// Bottom first.
    layers: Vec<Layer>,
    next_id: u64,
    out: Vec<UiRequest>,
    consumed: bool,
    /// A pad's press is being handled ([`Ui::refused`]).
    pad_press: bool,
    textures: Rc<RefCell<TextureTable>>,
    pointers: Vec<Pointer>,
    hover: Option<(u64, Option<Target>)>,
    /// Something changed what may be under a still mouse (an event, a
    /// screen's change, a layer come or gone): the next frame picks the
    /// hover again ([`Ui::moving`] too).
    hover_stale: bool,
    /// The hover the cursor was worked out for ([`Ui::refresh_cursor`]).
    cursor_for: Option<(u64, Option<Target>)>,
    /// Hit tests made for the hover (tests: [`Ui::picks`]).
    picks: std::cell::Cell<u64>,
    /// Where the mouse is (virtual pixels), while it is over the surface.
    mouse: Option<[f32; 2]>,
    /// Semantic pointer role and the last native shape told to the shell.
    /// Custom art keeps the role while sending `Hidden`.
    cursor: Cursor,
    sent_cursor: Cursor,
    pointer_art: crate::cursor::State,
    /// The pointer the screen under the mouse previews in place of the
    /// player's own ([`Screen::pointer_preview`], round PX-J), worked out
    /// with the cursor for each hover.
    pointer_preview: Option<crate::cursor::Preview>,
    repeater: Repeater,
    ring_shown: bool,
    draw_ring: bool,
    /// The chrome's height across the top (virtual pixels): the other
    /// layers are laid out below it ([`Screen::reserve`]).
    inset: f32,
    /// The chrome layer that has the menu's focus (reached by Up past a
    /// screen's top, or F2), if one has.
    chrome_focus: Option<u64>,
    /// Where the focus was when the chrome took it: the layer and its
    /// focused actor, given back when the chrome lets go.
    chrome_return: Option<(u64, Option<String>)>,
    text: Option<ActiveText>,
    ime_rect: Option<CssRect>,
    last_mouse_down: Option<f64>,
    time: f64,
    /// The shell's clock, seconds on its origin ([`Ui::set_clock`]).
    clock: Option<f64>,
    /// The wall clock, ms since the epoch ([`Ui::set_wall_ms`]).
    wall_ms: Option<u64>,
    /// Screens pushed now keep their entrances for [`Ui::reveal`]
    /// ([`Ui::hold_entrances`]), and one has.
    hold_entrances: bool,
    held: bool,
    /// A shell's loader bar over the screens: its progress and opacity
    /// ([`Ui::set_loader_bar`]).
    loader_bar: Option<(f32, f32)>,
    input_time: Option<f64>,
    /// When the last input came, on [`Ui::time`]'s clock, and whether the
    /// shell has stills to draw ahead (round PL, [`Ui::ahead_ok`]).
    last_input: f64,
    /// When a person last did something ([`Cx::activity`]): a press of a
    /// key, a button or the mouse, a wheel, a touch, typing, or the mouse
    /// moved further than the top screen's look's `Pointer.Activity`
    /// virtual pixels within `Pointer.ActivityTime` seconds; never a
    /// release, nor a mouse's slightest move (round CR1b).
    activity: f64,
    /// Where the mouse's travel is measured from, and since when.
    travel_from: Option<([f32; 2], f64)>,
    /// Where the mouse last was, for [`Ui::is_activity`].
    mouse_seen: Option<[f32; 2]>,
    /// When a screen last came, went or moved in or out (round PA2): the
    /// idle second counts from it too.
    screens_changed: f64,
    ahead_wanted: bool,
    active_time: f64,
    active_animating: bool,
    dirty: bool,
    problems: Problems,
    /// A keyboard key's menu action is being handled ([`Cx::menu_from_keyboard`]).
    menu_key: bool,
    menu_source: Option<Source>,
    /// A controller's menu action is being handled ([`Cx::menu_from_pad`]).
    menu_pad: bool,
    /// Shift is held, as the last key event said ([`Cx::shift`]).
    shift: bool,
    /// Wheel notches told from trackpad streams.
    wheel_stream: crate::gesture::WheelStream,
    /// The chrome is being built (its viewport is the whole surface).
    building_chrome: bool,
    /// A screen asked for the ones over it to leave ([`Cx::surface`]):
    /// its layer, and how many Backs are left to try.
    surfacing: Option<(u64, u8)>,
    /// Where the chrome shows the other layers ([`Screen::stage`]).
    stage: Option<Stage>,
    /// What is marked ([`Ui::mark`]), and the layer it was first drawn
    /// on and when (its entrance plays from then).
    mark: Option<Mark>,
    mark_on: Option<(u64, f64)>,
    /// The mark's entrance is under way: frames are wanted.
    mark_animating: bool,
    /// The next screen to come in finds the shared bars shown
    /// ([`BARS_STAY`]): the one before it kept them, or the shell carried
    /// them over from another UI ([`Ui::carry_bars`]).
    bars_next: bool,
    /// Whether the screen a [`UiRequest::Navigate`] or [`UiRequest::Back`]
    /// leads to has the shared bars ([`Ui::set_bars_route`]).
    bars_route: Option<BarsRoute>,
    /// What opens Settings with the comma ([`Ui::set_settings_key`]).
    settings_key: SettingsKey,
}

/// Whether the screen a request leads to shows the shared bars
/// ([`Ui::set_bars_route`]).
pub type BarsRoute = Rc<dyn Fn(&UiRequest) -> bool>;

impl Ui {
    /// A UI for a theme designed at `design` (virtual pixels; the width
    /// follows the window's aspect), typing in `mode` (the web mirrors
    /// its textarea, desktop edits itself), and whether the platform
    /// requires user gestures for some requests (the web: yes; desktop:
    /// no, and every request goes out at once). Until the first
    /// [`UiEvent::Resize`] the surface is the design at a ratio of 1.
    pub fn new(design: [f32; 2], mode: TextMode, gestures: bool) -> Ui {
        Ui {
            hints: Rc::default(),
            pad_held: HashMap::new(),
            pad_gesture: true,
            design,
            viewport: Viewport::new(design, design, 1.0),
            mode,
            gestures,
            layers: Vec::new(),
            next_id: 1,
            out: Vec::new(),
            consumed: false,
            pad_press: false,
            textures: Rc::default(),
            pointers: Vec::new(),
            hover: None,
            hover_stale: true,
            cursor_for: None,
            picks: std::cell::Cell::new(0),
            mouse: None,
            cursor: Cursor::Default,
            sent_cursor: Cursor::Default,
            pointer_art: crate::cursor::State::default(),
            pointer_preview: None,
            repeater: Repeater::default(),
            ring_shown: false,
            draw_ring: true,
            inset: 0.0,
            chrome_focus: None,
            chrome_return: None,
            building_chrome: false,
            surfacing: None,
            text: None,
            ime_rect: None,
            last_mouse_down: None,
            time: 0.0,
            clock: None,
            wall_ms: None,
            hold_entrances: false,
            held: false,
            loader_bar: None,
            input_time: None,
            last_input: 0.0,
            activity: f64::NEG_INFINITY,
            travel_from: None,
            mouse_seen: None,
            screens_changed: 0.0,
            ahead_wanted: false,
            active_time: 0.0,
            active_animating: false,
            dirty: true,
            problems: Problems::default(),
            menu_key: false,
            menu_source: None,
            menu_pad: false,
            shift: false,
            wheel_stream: Default::default(),
            stage: None,
            mark: None,
            mark_on: None,
            mark_animating: false,
            bars_next: false,
            bars_route: None,
            settings_key: SettingsKey::None,
        }
    }

    /// Which modifier with the comma opens Settings
    /// ([`Ui::open_settings`]): Ctrl on the web and on Windows and Linux;
    /// none on a Mac's desktop app, where the app menu's item has ⌘, and
    /// the window never matches it too.
    pub fn set_settings_key(&mut self, key: SettingsKey) {
        self.settings_key = key;
    }

    /// Whether Settings may open now from the screen up
    /// ([`Screen::settings_target`]): a screen that offers it, live, with
    /// nothing over it (no dialog, popup or chooser), nothing being typed
    /// or bound, the chrome not focused. What the Mac's menu item is
    /// enabled by.
    pub fn settings_available(&self) -> bool {
        self.settings_layer().is_some()
    }

    /// The layer and part [`Ui::open_settings`] activates.
    fn settings_layer(&self) -> Option<(u64, String)> {
        if self.chrome_focus.is_some() || self.raw_layer().is_some() || self.notices_wait() {
            return None;
        }
        // Settings open already, under the screen up too (a page it
        // opened): nothing.
        if self.layers.iter().any(|l| {
            l.screen.name() == "options" && !matches!(l.phase, Phase::Leaving(_) | Phase::Left)
        }) {
            return None;
        }
        if self.text.as_ref().is_some_and(|t| self.takes_input(t.layer)) {
            return None;
        }
        // Nothing over the screen: the chain is the screen alone.
        let chain = self.input_chain();
        let [id] = chain.as_slice() else {
            return None;
        };
        let l = self.layer(*id)?;
        if l.overlay || !matches!(l.phase, Phase::Active) {
            return None;
        }
        Some((*id, l.screen.settings_target()?))
    }

    /// Opens Settings from the screen up, as its own Settings button would
    /// (the settings shortcut, the Mac's menu item); whether it did. Never
    /// where [`Ui::settings_available`] says no: Settings open already, a
    /// play, a dialog, a field being typed into, a control being bound.
    pub fn open_settings(&mut self, gesture: bool) -> bool {
        let Some((id, target)) = self.settings_layer() else {
            return false;
        };
        self.touch();
        self.dispatch(id, Input::Activate { name: target }, gesture);
        true
    }

    /// The steps of its own the current screen has over its route
    /// ([`Screen::back_steps`]): the web keeps a history entry for each.
    /// And the dialogs over it, each its own (the credits' pop-up's
    /// levels).
    pub fn back_steps(&self) -> usize {
        let Some(i) = self
            .layers
            .iter()
            .rposition(|l| !l.chrome && !l.overlay)
            .filter(|&i| !matches!(self.layers[i].phase, Phase::Leaving(_) | Phase::Left))
        else {
            return 0;
        };
        self.layers[i..]
            .iter()
            .filter(|l| !l.chrome && (l.overlay || l.id == self.layers[i].id))
            .filter(|l| !l.phase.going())
            .map(|l| l.screen.back_steps())
            .sum()
    }

    /// Tells the UI which requests lead to a screen with the shared bars
    /// (the web's routes): a screen leaving with one keeps its bars as
    /// they are ([`Ui::bars_kept`]) rather than taking them away.
    pub fn set_bars_route(&mut self, route: BarsRoute) {
        self.bars_route = Some(route);
    }

    /// The screen that left with a request kept its bars shown for the
    /// next ([`Ui::set_bars_route`]): the shell carries them over to the
    /// next UI ([`Ui::carry_bars`]).
    pub fn bars_kept(&self) -> bool {
        self.layers
            .iter()
            .any(|l| matches!(l.phase, Phase::Left) && l.bars_kept)
    }

    /// The bars of the screen before (another UI's, [`Ui::bars_kept`])
    /// are shown: the next screen pushed shows its own at once.
    pub fn carry_bars(&mut self, yes: bool) {
        self.bars_next = yes;
    }

    pub fn viewport(&self) -> &Viewport {
        &self.viewport
    }

    /// The design size (the virtual screen's, before the window's aspect).
    pub fn design(&self) -> [f32; 2] {
        self.design
    }

    /// A new design size (a compact layout's, for a small window): the
    /// virtual screen follows it, and every screen hears
    /// [`DESIGN_MESSAGE`] to lay itself out again.
    pub fn set_design(&mut self, design: [f32; 2]) {
        if design == self.design {
            return;
        }
        self.design = design;
        let v = self.viewport;
        let css = [v.physical[0] / v.ratio, v.physical[1] / v.ratio];
        self.viewport = Viewport::new(design, css, v.ratio);
        self.ime_rect = None;
        self.broadcast(Message::new(DESIGN_MESSAGE));
    }

    /// Pushes a screen (the first one, at boot), at once: a screen under
    /// it is covered as it is, and comes in again when uncovered (a
    /// screen's own [`Cx::push`] lets the one under it leave first).
    pub fn push(&mut self, screen: impl Screen + 'static) {
        if let Some(l) = self.current_screen_mut()
            && matches!(l.phase, Phase::Active | Phase::Entering(_))
        {
            // Covered as it is: its bars, if any, are the new screen's
            // until it shows its own.
            self.bars_next = has_bars(&l.root) && screen.shared_bars();
            let l = self.current_screen_mut().expect("the current screen");
            l.phase = Phase::Covered;
            let id = l.id;
            self.set_shown(id, false, false);
        }
        self.push_layer(Box::new(screen), false, false, None, false);
        self.touch();
    }

    /// Pushes a screen over the current one from outside its events, as
    /// the screen's own [`Cx::push`] would: the one under it leaves
    /// first (a shell's screen shown once what it needs has loaded).
    pub fn push_over(&mut self, screen: impl Screen + 'static) {
        self.push_screen(Box::new(screen), false);
    }

    /// The current screen leaves for `route` from outside its events, as
    /// with its own [`UiRequest::Navigate`] (a shell that looked at
    /// something first). Whether it does: not where there is none, or it
    /// is leaving already.
    pub fn navigate(&mut self, route: String) -> bool {
        if self.current_screen_mut().is_none_or(|l| l.phase.going()) {
            return false;
        }
        self.leave_with(UiRequest::Navigate(route));
        self.touch();
        true
    }

    /// Opens a dialog over the current screen from outside its events
    /// (a shell's notice: `screens::room::DueDialog` on the web's pages
    /// over a room), as that screen's own [`Cx::overlay`] would, modal.
    /// Whether there was a screen to open it over.
    pub fn push_dialog(&mut self, screen: impl Screen + 'static) -> bool {
        let Some(owner) = self.current_screen_mut().map(|l| l.id) else {
            return false;
        };
        self.push_layer(Box::new(screen), true, true, Some(owner), false);
        self.touch();
        true
    }

    /// A screen or a dialog up now is in a step a notice from outside
    /// must not open over ([`Screen::holds_notices`]: a control being
    /// bound): a shell's notice ([`Self::push_dialog`]) waits until it
    /// is gone.
    pub fn notices_wait(&self) -> bool {
        self.layers
            .iter()
            .any(|l| !l.chrome && l.screen.holds_notices())
    }

    /// The current screen's layer: the topmost that is neither an
    /// overlay nor the chrome.
    fn current_screen_mut(&mut self) -> Option<&mut Layer> {
        self.layers
            .iter_mut()
            .rev()
            .find(|l| !l.chrome && !l.overlay)
    }

    /// A screen pushed from a call: the current screen plays `Off` and
    /// `Out` first (its typing ended, its pointers cancelled), and
    /// `screen` comes in once it has.
    fn push_screen(&mut self, screen: Box<dyn Screen>, gesture: bool) {
        let mut problems = Problems::default();
        let mut screen = Some(screen);
        let mut covered = None;
        let mut kept = false;
        let covering = match self.current_screen_mut() {
            Some(top) if matches!(top.phase, Phase::Active | Phase::Entering(_)) => {
                covered = Some(top.id);
                // From bars to bars, they stay as they are (shown: bars a
                // screen hid come in for the next, [`Screen::bars_shown`]).
                let keep = has_bars(&top.root)
                    && top.screen.bars_shown()
                    && screen.as_ref().is_some_and(|s| s.shared_bars());
                let mut left = start_transition(&mut top.root, "Off", &["Out"], &mut problems);
                if !keep {
                    top.root.play(BARS_OFF, &mut problems);
                    left = top.root.tween_time_left();
                }
                top.bars_kept = keep;
                kept = keep;
                if left > 0.0 {
                    top.phase = Phase::Covering(left);
                    top.then = screen.take();
                    Some(top.id)
                } else {
                    top.phase = Phase::Covered;
                    None
                }
            }
            _ => None,
        };
        self.problems.messages.extend(problems.messages);
        if let Some(id) = covered {
            self.set_shown(id, false, gesture);
        }
        if let Some(id) = covering {
            self.release_layer(id);
            self.cancel_directions();
            self.prune_inputs();
            self.touch();
        } else if let Some(screen) = screen {
            self.bars_next = kept;
            self.push_layer(screen, false, false, None, gesture);
        }
    }

    /// Whether layer `id`, closing, keeps its bars as they are: it is the
    /// current screen, shows them, and what comes next (the screen it is
    /// replaced by, the one under it, or where its request leads) shows
    /// them too.
    fn keeps_bars(&self, id: u64) -> bool {
        let Some(i) = self.index(id) else {
            return false;
        };
        let layer = &self.layers[i];
        if layer.overlay || layer.chrome || !has_bars(&layer.root) || !layer.screen.bars_shown() {
            return false;
        }
        if let Some(next) = &layer.then {
            return next.shared_bars();
        }
        if let Some(request) = &layer.leave_with {
            return self.bars_route.as_ref().is_some_and(|f| f(request));
        }
        self.layers[..i]
            .iter()
            .rev()
            .find(|l| !l.chrome && !l.overlay)
            .is_some_and(|l| {
                matches!(l.phase, Phase::Covered) && l.screen.shared_bars() && has_bars(&l.root)
            })
    }

    /// The current screen comes in again once nothing covers it.
    fn uncover(&mut self) {
        let mut problems = Problems::default();
        let keep = std::mem::take(&mut self.bars_next);
        let Some(top) = self.current_screen_mut() else {
            return;
        };
        if !matches!(top.phase, Phase::Covered) {
            return;
        }
        top.bars_kept = false;
        start_transition(&mut top.root, "On", &["In"], &mut problems);
        top.root
            .play(if keep { BARS_STAY } else { BARS_ON }, &mut problems);
        let left = top.root.tween_time_left();
        top.phase = if left > 0.0 {
            Phase::Entering(left)
        } else {
            Phase::Active
        };
        let id = top.id;
        self.problems.messages.extend(problems.messages);
        self.touch();
        self.set_shown(id, true, false);
    }

    /// Tells screen `id` it is shown or not ([`Screen::shown`]), once a
    /// change; overlays and the chrome are never told.
    fn set_shown(&mut self, id: u64, shown: bool, gesture: bool) {
        match self.layer_mut(id) {
            Some(l) if !l.overlay && !l.chrome && l.shown != shown => l.shown = shown,
            _ => return,
        }
        let mut cx = self.cx(id, gesture);
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        layer.screen.shown(shown, &mut layer.root, &mut cx);
        self.apply(id, cx);
    }

    /// A request the current screen leaves with: it plays `Off` (or
    /// `Cancel` for [`UiRequest::Back`]) and the request goes out once it
    /// has left. Sent at once where no screen is shown.
    fn leave_with(&mut self, request: UiRequest) {
        let cancel = matches!(request, UiRequest::Back);
        let Some(top) = self.current_screen_mut() else {
            self.out.push(request);
            return;
        };
        if top.phase.going() {
            return;
        }
        top.leave_with = Some(request);
        let id = top.id;
        self.close(id, cancel);
    }

    /// Puts `screen` over every screen and dialog for as long as the UI
    /// runs: the app's notices. It takes the menu's focus only when sent
    /// there (F2, or [`Cx::enter_chrome`] and a fresh Up past a screen's
    /// top where nothing is above), and gives it back on Down, Back or F2
    /// to where it was; keys otherwise go to the screens. A pointer on
    /// one of its actors goes to it (unless [`Screen::lets_through`]),
    /// anywhere else to what is under it. The other layers are laid out
    /// below the room it reserves ([`Screen::reserve`]); screens pushed
    /// later still go under it.
    pub fn push_chrome(&mut self, screen: impl Screen + 'static) {
        self.building_chrome = true;
        self.push_layer(Box::new(screen), true, false, None, false);
        self.building_chrome = false;
        if let Some(l) = self.layers.last_mut() {
            l.chrome = true;
            l.focused = None;
        }
        self.follow_inset();
        self.touch();
    }

    /// The other layers' viewport: the part of the surface below the
    /// chrome, a design's screen fitted into it as into a window that
    /// size (everything a little smaller, nothing cut).
    /// On a stage ([`Screen::stage`]) they are drawn as there, smaller,
    /// laid out as without it.
    fn inner_viewport(&self) -> Viewport {
        let v = self.viewport;
        let mut inner = if self.inset <= 0.0 {
            v
        } else {
            let css = [v.physical[0] / v.ratio, v.physical[1] / v.ratio];
            let top = self.inset * v.scale / v.ratio;
            let mut inner = Viewport::new(self.design, [css[0], (css[1] - top).max(1.0)], v.ratio);
            inner.offset[1] += top * v.ratio;
            inner
        };
        if let Some(s) = self.stage {
            inner.offset = [
                inner.offset[0] + s.at[0] * inner.scale,
                inner.offset[1] + s.at[1] * inner.scale,
            ];
            inner.scale *= s.scale;
        }
        inner
    }

    /// Layer `id`'s place on the whole screen: its virtual pixels times
    /// `k`, plus `t` (identity for the chrome and without it).
    fn map_of(&self, id: u64) -> (f32, [f32; 2]) {
        self.map_for(self.layer(id).is_some_and(|l| l.chrome))
    }

    fn map_for(&self, chrome: bool) -> (f32, [f32; 2]) {
        if chrome || self.inset <= 0.0 && self.stage.is_none() {
            return (1.0, [0.0, 0.0]);
        }
        let (o, i) = (self.viewport, self.inner_viewport());
        (
            i.scale / o.scale,
            [
                (i.offset[0] - o.offset[0]) / o.scale,
                (i.offset[1] - o.offset[1]) / o.scale,
            ],
        )
    }

    /// A point of the whole screen in layer `id`'s pixels.
    fn local(&self, id: u64, p: [f32; 2]) -> [f32; 2] {
        let (k, t) = self.map_of(id);
        [(p[0] - t[0]) / k, (p[1] - t[1]) / k]
    }

    /// Layer `id`'s viewport: the whole surface for the chrome, the part
    /// below it for the rest.
    fn viewport_of(&self, id: u64) -> Viewport {
        if self.layer(id).is_some_and(|l| l.chrome) {
            self.viewport
        } else {
            self.inner_viewport()
        }
    }

    /// The chrome's height now; the screens lay themselves out again at
    /// their next frame when it changed. Its focus goes when it has
    /// nothing to focus.
    fn follow_inset(&mut self) {
        let inset: f32 = self
            .layers
            .iter()
            .filter(|l| l.chrome && !matches!(l.phase, Phase::Leaving(_)))
            .map(|l| l.screen.reserve())
            .sum();
        if inset != self.inset {
            self.inset = inset.max(0.0);
            self.touch();
        }
        let stage = self
            .layers
            .iter()
            .rev()
            .filter(|l| l.chrome)
            .find_map(|l| l.screen.stage())
            .filter(|s| s.scale.is_finite() && s.scale > 0.0 && s.at.iter().all(|v| v.is_finite()));
        if stage != self.stage {
            self.stage = stage;
            self.touch();
        }
        if let Some(c) = self.chrome_focus
            && self
                .layer(c)
                .is_none_or(|l| l.screen.focusables().is_empty())
        {
            self.leave_chrome(false);
        }
    }

    /// The chrome takes the menu's focus (its first action).
    fn enter_chrome(&mut self, gesture: bool) -> bool {
        self.cancel_directions();
        let Some((id, first)) = self.layers.iter().rev().find_map(|l| {
            let f = l.screen.focusables().into_iter().next()?;
            (l.chrome && l.phase.takes_input()).then_some((l.id, f.name))
        }) else {
            return false;
        };
        if self.chrome_focus.is_none() {
            self.chrome_return = self
                .focus_layer()
                .and_then(|l| Some((l, self.layer(l)?.focused.clone())));
        }
        self.chrome_focus = Some(id);
        self.ring_shown = true;
        self.set_focus(id, Some(first), gesture);
        true
    }

    /// The menu's focus goes back from the chrome to the screen, on what
    /// it had when the chrome took it (if that is still there).
    fn leave_chrome(&mut self, gesture: bool) {
        if let Some(id) = self.chrome_focus.take() {
            self.set_focus(id, None, gesture);
        }
        if let Some((l, name)) = self.chrome_return.take()
            && let Some(layer) = self.layer(l)
            && layer.focused != name
            && name
                .as_ref()
                .is_none_or(|n| layer.screen.focusables().iter().any(|f| &f.name == n))
        {
            self.set_focus(l, name, gesture);
        }
    }

    /// Whether the chrome has the menu's focus (tests, the shells' debug
    /// state).
    pub fn chrome_focused(&self) -> Option<&str> {
        let id = self.chrome_focus?;
        self.layer(id)?.focused.as_deref()
    }

    /// Whether screens pushed from now on keep their parts' entrances
    /// (each part's `On`, as `screens::transitions` sets it, with an
    /// `Off`) for [`Ui::reveal`], the parts unseen meanwhile: a screen
    /// built under a shell's loader comes in as the loader goes, not
    /// under it. [`Ui::reveal`] ends it: a screen pushed after it has its
    /// usual entrance.
    pub fn hold_entrances(&mut self, yes: bool) {
        self.hold_entrances = yes;
    }

    /// A shell's loader bar over the screens while it readies the first
    /// (desktop's window, round DS-A): `progress` done, 0 to 1, at
    /// `alpha`; `None` draws none. Placed where the top screen says
    /// ([`Screen::loader_place`]), drawn by the look
    /// ([`Look::loader_bar`](crate::look::Look::loader_bar)).
    pub fn set_loader_bar(&mut self, bar: Option<(f32, f32)>) {
        if self.loader_bar != bar {
            self.loader_bar = bar;
            self.touch();
        }
    }

    /// The loader's bar as set ([`Ui::set_loader_bar`]).
    pub fn loader_bar(&self) -> Option<(f32, f32)> {
        self.loader_bar
    }

    /// Whether entrances are held for [`Ui::reveal`].
    pub fn holding(&self) -> bool {
        self.held
    }

    /// Plays the entrances [`Ui::hold_entrances`] kept, every layer's,
    /// and gives each part its `On` back for its next; no screen pushed
    /// from now on is held (the loader is gone: one held then would wait
    /// for a reveal that never comes, unseen).
    pub fn reveal(&mut self) {
        // Nothing drawn ahead under the entrances: a second from here (a
        // shell may call this every frame once its loader went: only the
        // first counts).
        if std::mem::take(&mut self.hold_entrances) || self.held {
            self.last_input = self.time;
        }
        if !self.held {
            return;
        }
        self.held = false;
        let command = Message::new("Reveal").command();
        for i in 0..self.layers.len() {
            let left =
                start_transition(&mut self.layers[i].root, &command, &[], &mut self.problems);
            crate::screens::unhold_entrances(&mut self.layers[i].root, &command);
            if left > 0.0 && matches!(self.layers[i].phase, Phase::Active) {
                self.layers[i].phase = Phase::Entering(left);
            }
        }
        self.touch();
    }

    /// Broadcasts a message to every layer (the app's own:
    /// `CurrentSongChanged`, a device notice). Not a gesture.
    pub fn broadcast(&mut self, message: Message) {
        self.broadcast_inner(&message, false);
        self.touch();
    }

    /// The fonts changed (a face finished loading, as the web's do): every
    /// run is measured again before the next draw, with what it is drawn
    /// in now rather than what stood in for it.
    pub fn forget_metrics(&mut self) {
        for id in self.layer_ids() {
            if let Some(layer) = self.layer_mut(id) {
                layer.root.forget_metrics();
            }
        }
        self.touch();
    }

    /// Whether the plain focus ring is drawn (a theme draws its own).
    pub fn set_focus_ring(&mut self, draw: bool) {
        self.draw_ring = draw;
        self.touch();
    }

    /// Handles one event.
    pub fn handle(&mut self, event: UiEvent) -> Outcome {
        // Any event may change what is under the mouse.
        self.hover_stale = true;
        // Any input stops drawing ahead for a second (round PL).
        if !matches!(event, UiEvent::Focus(_) | UiEvent::Resize { .. }) {
            self.last_input = self.time;
        }
        if self.is_activity(&event) {
            self.activity = self.time;
        }
        if (matches!(&event, UiEvent::Key(k) if k.down)
            || matches!(&event, UiEvent::Menu(m) if m.down)
            || matches!(&event, UiEvent::Pad(e) if e.pressed))
            && !self.pointers.iter().any(|p| p.kind == PointerKind::Mouse)
        {
            self.pointer_art.visible = false;
            self.pointer_art.hit = None;
        }
        // A key's first press: the hints follow the keyboard.
        if let UiEvent::Key(k) = &event
            && k.down
            && !k.repeat
        {
            self.set_source(hints::Source::Keyboard);
        }
        self.touch();
        self.consumed = false;
        match event {
            UiEvent::Pointer(e) => self.pointer(e),
            UiEvent::Wheel(e) => self.wheel(e),
            UiEvent::Key(e) => self.key(e),
            UiEvent::Text(e) => self.text_event(e),
            UiEvent::Menu(e) => self.menu_event(e),
            UiEvent::Paste(s) => {
                if self.mode == TextMode::Own
                    && let Some(t) = &mut self.text
                {
                    self.consumed = true;
                    if t.field.insert(&s) {
                        self.text_changed(TextChange::Edited, false);
                    }
                }
            }
            UiEvent::Pad(e) => self.pad(e),
            UiEvent::Focus(true) => {}
            UiEvent::Focus(false) => {
                self.blur();
                self.pad_held.clear();
            }
            UiEvent::Resize { size, ratio } => {
                self.viewport = Viewport::new(self.design, size, ratio);
                self.ime_rect = None;
            }
        }
        self.follow_inset();
        self.refresh_cursor();
        Outcome {
            consumed: self.consumed,
            requests: std::mem::take(&mut self.out),
        }
    }

    /// Steps `dt` seconds: key repeats, long presses, actors, screens,
    /// transitions.
    /// What controller hints are drawn from.
    pub fn hints(&self) -> &Hints {
        &self.hints
    }

    /// The controllers a control of which is held now (round PB: Settings
    /// lights their bands), by id, each once, in their slots' order: a
    /// button, a trigger, a D-pad direction or a stick past its threshold,
    /// whatever it was pressed as (a menu action, a binding's capture, or
    /// nothing). Only those the shell lists ([`Ui::set_pads`]).
    pub fn held_pads(&self) -> Vec<String> {
        let mut slots: Vec<u32> = self.pad_held.keys().map(|(slot, _)| *slot).collect();
        slots.sort_unstable();
        slots.dedup();
        let mut ids: Vec<String> = Vec::new();
        for slot in slots {
            if let Some(p) = self.hints.pads().iter().find(|p| p.index == slot)
                && !ids.contains(&p.id)
            {
                ids.push(p.id.clone());
            }
        }
        ids
    }

    /// The controller bindings and the styles the player chose for their
    /// controllers: the menus resolve pads' edges with them from now on
    /// (a control held keeps what it was pressed as).
    pub fn set_controls(
        &mut self,
        controls: ddi_engine::ControlBindings,
        styles: std::collections::BTreeMap<String, hints::Style>,
    ) {
        if self.hints.controls() == &controls && self.hints.styles() == &styles {
            return;
        }
        let pad = self.hints.source().is_pad();
        self.hints = Rc::new(self.hints.with_controls(controls, styles));
        if pad {
            self.hints_changed();
        }
    }

    /// The controllers connected now: one gone releases what its held
    /// controls produced, and hands the hints back to the keyboard if it
    /// was their source.
    pub fn set_pads(&mut self, pads: Vec<ddi_engine::ConnectedPad>) {
        if self.hints.pads() == pads.as_slice() {
            return;
        }
        let there = |slot: u32, id: &str| pads.iter().any(|p| p.index == slot && p.id == id);
        let gone: Vec<u32> = self
            .hints
            .pads()
            .iter()
            .filter(|p| !there(p.index, &p.id))
            .map(|p| p.index)
            .collect();
        let mut released: Vec<((u32, String), Held)> = self
            .pad_held
            .iter()
            .filter(|((slot, _), _)| gone.contains(slot))
            .map(|(k, h)| (k.clone(), *h))
            .collect();
        released.sort_by(|a, b| a.0.cmp(&b.0));
        for ((slot, control), held) in released {
            self.pad_held.remove(&(slot, control.clone()));
            if let Held::Menu(action) = held {
                self.pad_menu(slot, action, false, 0.0);
            }
            // A screen binding controls hears it let go, as a release.
            let Some(id) = self.hints.pads().iter().find(|p| p.index == slot) else {
                continue;
            };
            let release = ddi_platform::RawInput {
                device: ddi_platform::DeviceId::Gamepad(id.id.clone()),
                control,
                pressed: false,
                host_time: ddi_platform::HostTime(self.time),
                slot,
            };
            self.raw(release);
        }
        let was_pad = self.hints.source().is_pad();
        let source = match self.hints.source() {
            hints::Source::Pad { slot, id } if there(*slot, id) => self.hints.source().clone(),
            hints::Source::Touch => hints::Source::Touch,
            _ => hints::Source::Keyboard,
        };
        self.hints = Rc::new(self.hints.with_pads(pads, source));
        if was_pad {
            self.hints_changed();
        }
    }

    /// The input the hints follow, carried in (a page's host handing it
    /// to the next, a play's input): a pad not connected is the keyboard.
    pub fn set_source(&mut self, source: hints::Source) {
        let source = match source {
            hints::Source::Pad { slot, id } if self.hints.pad_at(slot, &id).is_some() => {
                hints::Source::Pad { slot, id }
            }
            hints::Source::Touch => hints::Source::Touch,
            _ => hints::Source::Keyboard,
        };
        if self.hints.source() != &source {
            // The screens draw a controller's hints; between the keyboard
            // and a touch screen they draw the same (the prompt's diagram
            // reads the source as it draws), so nothing is rebuilt then.
            let pads = self.hints.source().is_pad() || source.is_pad();
            self.hints = Rc::new(self.hints.with_source(source));
            if pads {
                self.hints_changed();
            }
        }
    }

    /// Whether a pad's press may start audio as a user gesture: the poll
    /// loop's presses count as one in Chrome and Firefox, not in Safari
    /// (P2; the web says). Even then it starts only what
    /// [`UiRequest::pad_may_start`] allows.
    pub fn set_pad_gesture(&mut self, gesture: bool) {
        self.pad_gesture = gesture;
    }

    fn hints_changed(&mut self) {
        self.broadcast(Message::new(hints::CHANGED));
    }

    /// A controller's edge ([`UiEvent::Pad`]).
    fn pad(&mut self, e: ddi_platform::RawInput) {
        let ddi_platform::DeviceId::Gamepad(id) = &e.device else {
            return;
        };
        let key = (e.slot, e.control.clone());
        let time = e.host_time.0 * 1000.0;
        if !e.pressed {
            if let Some(Held::Menu(action)) = self.pad_held.remove(&key) {
                self.pad_menu(e.slot, action, false, time);
            }
            // A screen binding controls hears every release (of what was
            // held when it opened too).
            self.raw(e);
            return;
        }
        if self.pad_held.contains_key(&key) {
            return;
        }
        let standard = match self.hints.pad_at(e.slot, id) {
            Some(p) => {
                let standard = p.standard;
                self.set_source(hints::Source::Pad {
                    slot: e.slot,
                    id: id.clone(),
                });
                standard
            }
            // A pad the shell has not listed yet plays its saved table.
            None => false,
        };
        if self.wants_raw() {
            self.pad_held.insert(key, Held::Raw);
            self.raw(e);
            return;
        }
        match self.hints.controls().menu_control(id, standard, &e.control) {
            Some(action) => {
                let action = action.into();
                self.pad_held.insert(key, Held::Menu(action));
                self.pad_menu(e.slot, action, true, time);
            }
            None => {
                self.pad_held.insert(key, Held::Unbound);
                // A standard pad's triggers, which the menus leave: minus
                // and plus to what is focused.
                use ddi_platform::gamepad::standard::{LT, RT};
                let by = match &e.control {
                    c if standard && *c == format!("button:{LT}") => -1,
                    c if standard && *c == format!("button:{RT}") => 1,
                    _ => return,
                };
                let gesture = self.pad_gesture;
                self.offer(Input::Step { by }, gesture);
            }
        }
    }

    /// A pad's menu action pressed or released.
    fn pad_menu(&mut self, slot: u32, action: MenuAction, down: bool, time: f64) {
        self.menu_event(MenuEvent {
            action,
            down,
            source: slot,
            gesture: self.pad_gesture,
            time,
        });
    }

    /// The shell's clock, seconds on its own origin (the web's
    /// `performance.now()`, desktop's host clock), set before each
    /// `update`: what [`Cx::clock`] gives the screens' live art.
    pub fn set_clock(&mut self, seconds: f64) {
        if seconds.is_finite() {
            self.clock = Some(seconds);
        }
    }

    /// The wall clock, ms since the Unix epoch (the system's, the web's
    /// `Date.now()`), set before each `update`: what [`Cx::wall_ms`] gives
    /// the screens that tick a room, a seat or the sign-in. The rooms are
    /// made and a live play reads them on it, so the screens tick them on
    /// it too (never on [`Ui::set_clock`]'s, which runs on the host's
    /// monotonic clock and stands still while the computer sleeps).
    pub fn set_wall_ms(&mut self, ms: u64) {
        self.wall_ms = Some(ms);
    }

    /// Whether the top screen is Settings (or a chooser or a dial over
    /// it): where memory is tight, the only place stills are drawn ahead
    /// (round PL).
    pub fn settings_shown(&self) -> bool {
        let mut shown = self.layers.iter().rev().filter(|l| !l.chrome);
        match shown.next().map(|l| l.screen.name()) {
            Some("options") => true,
            Some(crate::screens::chooser::NAME) => shown.next().is_some_and(|l| l.screen.name() == "options"),
            _ => false,
        }
    }

    /// Whether every screen is at rest: none coming in, leaving or
    /// covering (the web's loader fades once the first one is).
    pub fn settled(&self) -> bool {
        !self.layers.is_empty() && !self.layers.iter().any(|l| l.phase.in_transition())
    }

    /// A step while the shell draws no frame and updates nothing (a
    /// hidden page, a covered or minimized window): each screen's
    /// [`Screen::unseen`] alone, on the clocks the shell set
    /// ([`Ui::set_wall_ms`]); no time passes for the screens' own
    /// animations and countdowns. What the screens asked for is taken as
    /// after an update ([`Ui::take_requests`]).
    pub fn step_unseen(&mut self) {
        for id in self.layer_ids() {
            let mut cx = self.cx(id, false);
            let Some(layer) = self.layer_mut(id) else {
                continue;
            };
            layer.screen.unseen(&mut cx);
            self.apply(id, cx);
        }
    }

    pub fn update(&mut self, dt: f32) {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        self.time += f64::from(dt);
        if !self.settled() {
            self.screens_changed = self.time;
        }
        self.pointer_art.update(dt);
        if self
            .decoration_presentation()
            .is_some_and(|p| !p.reduced_motion)
        {
            // The shell's clock where it gives one (the live art's), so
            // the focus outline's paint runs with the title's and the
            // page's loader's; its own count otherwise.
            self.active_time = self
                .clock
                .map_or(self.active_time + f64::from(dt), |c| c.rem_euclid(4096.0));
        }
        self.follow_inset();
        self.surface_step();
        if self.text.as_ref().is_some_and(|t| t.field.is_composing()) {
            self.repeater.clear();
        }
        for action in self.repeater.update(dt) {
            self.menu(action, true, false);
        }
        let mut fired = Vec::new();
        let mut g = Vec::new();
        for p in &mut self.pointers {
            p.tracker.tick(dt, &mut g);
            for g in g.drain(..) {
                fired.push((p.layer, p.target.clone(), g, p.pos, p.kind));
            }
        }
        for (layer, target, g, pos, kind) in fired {
            self.deliver_gesture(layer, target, g, pos, kind, false);
        }
        let clocks = Clocks {
            timer: self.time as f32,
            ..Clocks::default()
        };
        // A screen pushed during the pass (a screen's own push, a cover
        // played out) has its first update in it too, at no time passed:
        // nothing is ever drawn as built, before its screen filled it
        // (song select's footer, its search's Clear hidden).
        let mut ids = self.layer_ids();
        let mut seen = Vec::new();
        let mut dt = dt;
        for _pass in 0..4 {
            let pushed = self.next_id;
            self.update_layers(&ids, dt, clocks);
            // No layer made during the pass: none to update.
            if self.next_id == pushed {
                break;
            }
            seen.append(&mut ids);
            ids = self
                .layer_ids()
                .into_iter()
                .filter(|id| !seen.contains(id))
                .collect();
            if ids.is_empty() {
                break;
            }
            dt = 0.0;
        }
        self.problems.messages.truncate(64);
        self.follow_inset();
        self.update_hover();
    }

    /// One pass of [`Ui::update`] over the layers `ids`.
    fn update_layers(&mut self, ids: &[u64], dt: f32, clocks: Clocks) {
        for &id in ids {
            let mut cx = self.cx(id, false);
            let Some(layer) = self.layer_mut(id) else {
                continue;
            };
            // An overlay laid out for another size: built again, as it
            // is (no transition).
            let size = [cx.viewport().screen.width, cx.viewport().screen.height];
            if layer.overlay
                && !layer.chrome
                && size != layer.built
                && !matches!(layer.phase, Phase::Leaving(_))
            {
                layer.built = size;
                rebuild(layer, &mut cx);
            }
            let mut problems = Problems::default();
            // A covered screen at rest has nothing to step; its screen
            // still runs (a prompt closes itself under the play).
            if !matches!(layer.phase, Phase::Covered) || layer.root.in_motion() {
                layer.root.update(dt, &clocks, &mut problems);
            }
            layer.screen.update(dt, &mut layer.root, &mut cx);
            let mut entered = false;
            let mut covered = None;
            let done = match &mut layer.phase {
                Phase::Entering(left) => {
                    *left -= dt;
                    entered = *left <= 0.0;
                    false
                }
                Phase::Leaving(left) => {
                    *left -= dt;
                    *left <= 0.0
                }
                Phase::Covering(left) => {
                    *left -= dt;
                    if *left <= 0.0 {
                        covered = layer.then.take().map(|s| (s, layer.bars_kept));
                        layer.phase = Phase::Covered;
                    }
                    false
                }
                Phase::Active | Phase::Covered | Phase::Left => false,
            };
            if entered {
                layer.phase = Phase::Active;
            }
            self.problems.messages.extend(problems.messages);
            if entered || done || covered.is_some() {
                self.touch();
            }
            self.apply(id, cx);
            if done {
                self.left(id);
            }
            if let Some((next, keep)) = covered {
                self.bars_next = keep;
                self.push_layer(next, false, false, None, false);
            }
        }
    }

    /// The hover after an update: what is under a still mouse.
    fn update_hover(&mut self) {
        // What is under a still mouse changes too (a list scrolled under
        // it, a screen come in): the hover follows, with the cursor; picked
        // only when something changed or moves.
        if let Some(pos) = self.mouse
            && !self.pointers.iter().any(|p| p.kind == PointerKind::Mouse)
        {
            if self.hover_stale || self.moving() {
                let now = self.pick(pos).map(|(l, t, _)| (l, t));
                self.set_hover(now);
            } else if cfg!(debug_assertions) {
                // A screen moving its contents without saying so lags the
                // hover: said, so the tests catch it.
                let now = self.pick(pos).map(|(l, t, _)| (l, t));
                self.picks.set(self.picks.get() - 1);
                if now != self.hover {
                    let name = now
                        .as_ref()
                        .and_then(|(l, _)| self.layer(*l))
                        .map_or("", |l| l.screen.name())
                        .to_string();
                    self.problems.messages.push(format!(
                        "the hover moved with nothing said ({name}: Screen::moving)"
                    ));
                    self.set_hover(now);
                }
            }
        }
        self.refresh_cursor();
        self.hover_stale = false;
    }

    /// A change made here: a frame is drawn, and the hover picked again.
    fn touch(&mut self) {
        self.dirty = true;
        self.hover_stale = true;
    }

    /// Whether what is under a still mouse may be moving: a layer taking
    /// input (or the chrome) in transition, with a tween left in its tree,
    /// or whose screen moves its contents by hand ([`Screen::moving`]).
    fn moving(&self) -> bool {
        let chain = self.input_chain();
        self.layers
            .iter()
            .filter(|l| l.chrome || chain.contains(&l.id))
            .any(|l| l.phase.in_transition() || l.screen.moving() || l.root.tween_time_left() > 0.0)
    }

    /// Tells the shell the pointer's look when what the mouse is over
    /// calls for another: its screen's [`Screen::cursor`], else a pointer
    /// over a focusable actor or a list's item (not a list's empty space,
    /// which a tap does not act on), else the default.
    fn refresh_cursor(&mut self) {
        // Worked out again only for another hover, or a change.
        if self.cursor_for != self.hover || self.hover_stale {
            self.cursor = match &self.hover {
                Some((l, Some(t))) => self
                    .layer(*l)
                    .map_or(Cursor::Default, |layer| cursor_over(&*layer.screen, t)),
                _ => Cursor::Default,
            };
            self.pointer_preview = match &self.hover {
                Some((l, Some(t))) => self.layer(*l).and_then(|layer| layer.screen.pointer_preview(t)),
                _ => None,
            };
            self.cursor_for = self.hover.clone();
        }
        let cursor = self.cursor;
        let sent = if self.custom_pointer() || self.pointer_hidden() {
            Cursor::Hidden
        } else {
            cursor
        };
        if sent != self.sent_cursor {
            self.sent_cursor = sent;
            self.out.push(UiRequest::SetCursor(sent));
        }
    }

    /// Whether the screen the mouse acts on hides the pointer now
    /// ([`Screen::hides_pointer`]: the credits' roll while it rolls).
    fn pointer_hidden(&self) -> bool {
        self.decoration_layer()
            .and_then(|id| self.layer(id))
            .is_some_and(|l| l.screen.hides_pointer())
    }

    fn custom_pointer(&self) -> bool {
        !self.pointer_hidden()
            && self.pointer_art.visible
            && self.mouse.is_some()
            && matches!(self.cursor, Cursor::Default | Cursor::Pointer)
            && self.decoration_presentation().is_some_and(|p| {
                self.pointer_look(p.cursor).0 != crate::state::settings::CursorStyle::System
                    && p.look.image("PointerMask").is_some()
            })
    }

    /// The pointer's style and size as drawn over the player's `own`: a
    /// screen's preview where the mouse is over one ([`Screen::pointer_preview`]).
    fn pointer_look(
        &self,
        own: (crate::state::settings::CursorStyle, f32),
    ) -> (crate::state::settings::CursorStyle, f32) {
        self.pointer_preview.map_or(own, |p| p.over(own))
    }

    /// The pointer's style and size as it shows now: the player's (the
    /// screens' presentation), or what the screen under the mouse
    /// previews (round PX-J). `None` where no screen presents one.
    pub fn pointer_shown(&self) -> Option<(crate::state::settings::CursorStyle, f32)> {
        self.decoration_presentation().map(|p| self.pointer_look(p.cursor))
    }

    /// Whether the pointer is drawn as the theme's art now (else the
    /// system's own, or none).
    pub fn pointer_drawn(&self) -> bool {
        self.custom_pointer()
    }

    /// Whether the pointer shows the form it takes over what can be
    /// pressed (the theme's charging, the system's hand) rather than its
    /// plain one, by what the mouse is over now (round PX-L: the Cursor
    /// chooser's button).
    pub fn pointer_pressable(&self) -> bool {
        self.mouse.is_some() && self.cursor == Cursor::Pointer
    }

    /// The presentation of the layer the decorations are drawn from.
    fn decoration_presentation(&self) -> Option<crate::look::Presentation<'_>> {
        self.decoration_layer()
            .and_then(|id| self.layer(id))
            .and_then(|l| l.screen.presentation())
    }

    /// The loader's bar ([`Ui::set_loader_bar`]) over every layer.
    fn draw_loader_bar(&self, view: &View, transform: Affine, out: &mut Vec<Drawn>) {
        let Some((progress, alpha)) = self.loader_bar.filter(|b| b.1 > 0.0) else {
            return;
        };
        let Some(p) = self.decoration_presentation() else {
            return;
        };
        let place = self
            .layers
            .last()
            .and_then(|l| l.screen.loader_place())
            .unwrap_or_else(|| {
                let [w, h] = [self.viewport.screen.width, self.viewport.screen.height];
                [w / 2.0, h / 2.0, (w - 32.0).min(380.0)]
            });
        let bar = crate::look::LoaderBar {
            width: place[2],
            progress: progress.clamp(0.0, 1.0),
            seconds: if p.reduced_motion {
                0.0
            } else {
                self.active_time
            },
        };
        let Some(mut art) = p.look.loader_bar(&bar) else {
            return;
        };
        art.set_position([place[0], place[1], 0.0]);
        art.draw_in(
            view,
            transform,
            [1.0, 1.0, 1.0, alpha],
            [1.0, 1.0, 1.0, 0.0],
            out,
        );
    }

    fn draw_pointer(
        &mut self,
        view: &View,
        transform: Affine,
        measure: &mut dyn TextMeasure,
        out: &mut Vec<Drawn>,
    ) -> bool {
        if !self.custom_pointer() {
            return false;
        }
        let Some(pos) = self.mouse else { return false };
        let Some(p) = self.decoration_presentation() else {
            return false;
        };
        let seconds = if p.reduced_motion {
            0.0
        } else {
            self.active_time
        };
        let stage = if self.cursor != Cursor::Pointer {
            0
        } else if p.reduced_motion {
            3
        } else {
            crate::cursor::charge(seconds)
        };
        let (style, size) = self.pointer_look(p.cursor);
        let spec = crate::cursor::Spec {
            style,
            size: size * self.virtual_per_css(),
            pos,
            seconds,
            stage,
            reduced_motion: p.reduced_motion,
            hit: self.pointer_art.hit,
        };
        let Some(mut art) = p.look.pointer(&spec) else {
            return false;
        };
        fn bind(a: &mut Actor, look: &dyn crate::look::Look, textures: &mut TextureTable) {
            if let Kind::Sprite(s) = &mut a.kind
                && let Some(source) = look.image(&a.name)
            {
                let uv = s.custom.unwrap_or(s.states[s.state()].rect);
                let side = (s.size[0] / (uv[2] - uv[0]).abs().max(0.001))
                    .max(s.size[1] / (uv[3] - uv[1]).abs().max(0.001));
                s.texture = textures.id(source, side);
            }
            for child in a.children_mut() {
                bind(child, look, textures);
            }
        }
        bind(&mut art, p.look, &mut self.textures.borrow_mut());
        art.measure(measure);
        art.draw_in(view, transform, [1.0; 4], [1.0, 1.0, 1.0, 0.0], out);
        let animating = !p.reduced_motion || self.pointer_art.hit.is_some();
        self.pointer_art.displayed = stage;
        animating
    }

    /// Draws every layer, bottom first, in virtual pixels.
    pub fn draw(&mut self, measure: &mut dyn TextMeasure) -> Vec<Drawn> {
        self.draw_in(measure, IDENTITY)
    }

    /// [`Ui::draw`] under `transform` (virtual pixels to the target's
    /// units: a renderer drawing in virtual pixels scaled by
    /// `Viewport::scale` passes the viewport's offset over that scale).
    pub fn draw_in(&mut self, measure: &mut dyn TextMeasure, transform: Affine) -> Vec<Drawn> {
        let mut out = Vec::new();
        let view = View {
            transform,
            size: [self.viewport.screen.width, self.viewport.screen.height],
        };
        let focus_layer = self.focus_layer();
        let active_layer = self.decoration_layer();
        let mut active_animating = false;
        let mut ime = None;
        let ring = self.draw_ring && self.ring_shown;
        let (k, sh) = self.map_for(false);
        // The mark: its entrance from the first frame it shows on a layer.
        let mark = self.mark_target();
        if let Some((id, _)) = mark
            && self.mark_on.is_none_or(|(l, _)| l != id)
        {
            self.mark_on = Some((id, self.time));
        }
        let mark_age = self.mark_on.map_or(0.0, |(_, at)| (self.time - at) as f32);
        let mut mark_animating = false;
        let text = &mut self.text;
        let base = transform;
        for layer in self.layers.iter_mut() {
            // Below the chrome, the rest.
            let transform = if layer.chrome || k == 1.0 && sh == [0.0, 0.0] {
                base
            } else {
                hit::mul(&base, &[k, 0.0, 0.0, k, sh[0], sh[1]])
            };
            // The field being typed shows the field's text.
            let typing = text.as_ref().filter(|t| t.layer == layer.id).and_then(|t| {
                let path = hit::find(&layer.root, &t.name)?;
                Some((path, t.field.display().text))
            });
            if let Some((path, shown)) = &typing
                && let Some(a) = hit::actor_at_mut(&mut layer.root, path)
                && let Kind::Text(run) = &mut a.kind
            {
                run.set_text(shown);
            }
            let measured = layer.root.measure(measure);
            if let Some(presentation) = layer.screen.presentation() {
                if measured {
                    presentation.look.place_measured(&mut layer.root, measure);
                }
                let target = (Some(layer.id) == active_layer)
                    .then(|| layer.screen.active_element(layer.focused.as_deref()))
                    .flatten();
                let live = presentation.look.active_element(
                    &mut layer.root,
                    target.as_deref(),
                    self.active_time,
                );
                active_animating |= live && !presentation.reduced_motion;
            }
            layer
                .root
                .draw_in(&view, transform, [1.0; 4], [1.0, 1.0, 1.0, 0.0], &mut out);
            if let (Some((path, _)), Some(t)) = (&typing, text.as_ref()) {
                // The caret in the whole screen's pixels (a layer below
                // the chrome is shifted and scaled).
                let (k, sh) = if layer.chrome {
                    (1.0, [0.0, 0.0])
                } else {
                    (k, sh)
                };
                ime = field_marks(&layer.root, path, &t.field, measure, &transform, &mut out)
                    .map(|r| shift(r, k, sh));
            }
            if ring
                && Some(layer.id) == focus_layer
                && let Some(name) = &layer.focused
                && let Some(b) = visible_bounds(&layer.root, name)
            {
                ring_quads(&transform, b, &mut out);
            }
            if let Some((id, r)) = mark
                && id == layer.id
            {
                let (look, reduced): (&dyn crate::look::Look, bool) =
                    match layer.screen.presentation() {
                        Some(p) => (p.look, p.reduced_motion),
                        None => (&crate::look::Plain, false),
                    };
                mark_animating = draw_mark(look, r, mark_age, reduced, &view, transform, &mut out);
            }
        }
        self.mark_animating = mark_animating;
        if let Some(caret) = ime {
            let css = self.css_rect(caret);
            if self.ime_rect != Some(css) {
                self.ime_rect = Some(css);
                self.out.push(UiRequest::SetImeCursorArea(css));
            }
        }
        self.draw_loader_bar(&view, base, &mut out);
        let pointer_animating = self.draw_pointer(&view, base, measure, &mut out);
        self.active_animating = active_animating || pointer_animating;
        self.dirty = false;
        out
    }

    /// Requests made outside [`Ui::handle`] (frames, the IME's caret).
    /// None of them needs a gesture.
    pub fn take_requests(&mut self) -> Vec<UiRequest> {
        std::mem::take(&mut self.out)
    }

    /// Whether a frame is needed: input arrived or a screen asked for
    /// something since the last draw, a layer is coming in or leaving, an
    /// actor moves on the top screen or above it (covered screens wait),
    /// a held direction may repeat, a press may become a long press or a
    /// screen's deadline came. Otherwise the shell may stop its frames
    /// until the next event or [`Ui::wake_in`] (P13).
    pub fn needs_redraw(&self) -> bool {
        self.dirty
            || self.pointer_art.hit.is_some()
            || (self.active_animating
                && self
                    .decoration_presentation()
                    .is_some_and(|p| !p.reduced_motion))
            || self.mark_animating
            || self.repeater.holding()
            || self.pointers.iter().any(|p| p.tracker.waiting())
            || self.layers.iter().any(|l| l.phase.in_transition())
            || self
                .awake()
                .iter()
                .any(|l| l.screen.animating() || l.root.in_motion())
            || self.wake_in() == Some(0.0)
    }

    /// The top screen and the overlays above it: covered screens wait.
    fn awake(&self) -> &[Layer] {
        let top = self.layers.iter().rposition(|l| !l.overlay).unwrap_or(0);
        &self.layers[top.min(self.layers.len())..]
    }

    /// Seconds until a screen has something to do though nothing moves
    /// ([`Screen::wake_at`]), none past: an idle shell asks for a frame
    /// once that long has passed and it told [`Ui::idle_for`] so.
    pub fn wake_in(&self) -> Option<f64> {
        let ahead = self.ahead_wake().map(|left| left + self.time);
        self.awake()
            .iter()
            .filter_map(|l| l.screen.wake_at())
            .chain(ahead)
            .filter(|at| at.is_finite())
            .min_by(f64::total_cmp)
            .map(|at| (at - self.time).max(0.0))
    }

    /// The shell has stills to draw ahead (round PL), or none: while it
    /// has, an idle shell is woken once the idle second has passed
    /// ([`Ui::wake_in`]); without, it asks for no frame.
    pub fn set_ahead_wanted(&mut self, yes: bool) {
        self.ahead_wanted = yes;
    }

    /// Whether Settings' pictures may be drawn ahead now (round PL), as
    /// far as the screens go ([`Ui::ahead`] is [`Ahead::Open`]).
    pub fn ahead_ok(&self) -> bool {
        self.ahead() == Ahead::Open
    }

    /// Where drawing Settings' pictures ahead stands, as far as the screens
    /// go (round PL; round PA2: one rule, no list of screens, the
    /// maintainer's decision of 2026-12-10). The screens shown are the top
    /// one and the dialogs and popups over the screen under them, down to
    /// it ([`Screen::waiting`]): [`Ahead::Play`] where any of them is
    /// gameplay; else [`Ahead::Open`] where every one waits on the player,
    /// they were revealed, every screen is at rest, and neither an input
    /// nor a screen's coming or going is within [`AHEAD_IDLE`]. The shells
    /// add their own gates (the loader, a play of theirs, a room's stage
    /// due, the window or the page hidden, the switch).
    pub fn ahead(&self) -> Ahead {
        let (play, waits) = self.ahead_screens();
        if play {
            Ahead::Play
        } else if waits && self.time - self.last_input.max(self.screens_changed) >= AHEAD_IDLE {
            Ahead::Open
        } else {
            Ahead::Waiting
        }
    }

    /// Whether the screens shown are gameplay, and whether they alone
    /// would let drawing ahead go on, the idle second aside.
    fn ahead_screens(&self) -> (bool, bool) {
        let mut waits = true;
        let mut any = false;
        for layer in self.layers.iter().rev().filter(|l| !l.chrome) {
            any = true;
            match layer.screen.waiting() {
                Waiting::Gameplay => return (true, false),
                Waiting::NotYet => waits = false,
                Waiting::OnPlayer => {}
            }
            if !layer.overlay {
                break;
            }
        }
        let rests = !self.hold_entrances && !self.held && self.settled();
        (false, any && waits && rests)
    }

    /// Seconds until the idle second has passed where it is all that
    /// keeps drawing ahead waiting.
    fn ahead_wake(&self) -> Option<f64> {
        (self.ahead_wanted && self.ahead_screens().1)
            .then(|| (self.last_input.max(self.screens_changed) + AHEAD_IDLE - self.time).max(0.0))
            .filter(|left| *left > 0.0)
    }

    /// The shell drew no frames for `seconds` (idle, nothing moving): the
    /// clock moves on by as much, so the screens' deadlines are met
    /// ([`Ui::wake_in`]). Nothing else is stepped.
    pub fn idle_for(&mut self, seconds: f64) {
        if seconds.is_finite() && seconds > 0.0 {
            self.time += seconds;
        }
    }

    /// An idle shell's wait for [`Ui::wake_in`], in seconds on the shell's
    /// own clock: frames stopped at `since` (`now` if not yet set; a frame
    /// clears it). When to wake; at or past it, the clock moves on by the
    /// time idle ([`Ui::idle_for`]), `since` is cleared and the UI needs
    /// a frame.
    ///
    /// The wait over, the UI needs a frame whatever the two clocks'
    /// arithmetic says: the shell's clock is far from zero (seconds since
    /// the page loaded, in a browser's coarse steps), so `now - from` can
    /// come out a hair under the wait that `at` was reckoned from, which
    /// left this clock just short of the deadline, no frame asked for and
    /// nothing to wake the shell again (a room's stage prompt under
    /// reduced motion stood still until the next input: the DDI ruleset's
    /// round 3, plan `multiplayer-prototype-progress`). So the
    /// clock is moved on to the deadline at the least, and a frame is
    /// asked for outright.
    pub fn idle_wake(&mut self, since: &mut Option<f64>, now: f64) -> Option<f64> {
        let from = *since.get_or_insert(now);
        if self.needs_redraw() {
            return None;
        }
        let at = from + self.wake_in()?;
        if now < at {
            return Some(at);
        }
        self.idle_for(now - from);
        if let Some(short) = self.wake_in().filter(|left| *left > 0.0) {
            self.idle_for(short);
        }
        self.dirty = true;
        *since = None;
        None
    }

    /// Whether the current screen asks before it is left
    /// ([`Screen::guards_leaving`]): the topmost screen that is neither a
    /// dialog nor the chrome, while it is not leaving.
    pub fn guards_leaving(&self) -> bool {
        self.layers
            .iter()
            .rev()
            .find(|l| !l.chrome && !l.overlay)
            .is_some_and(|l| {
                !matches!(l.phase, Phase::Leaving(_) | Phase::Left) && l.screen.guards_leaving()
            })
    }

    /// The layers, bottom first (not the chrome).
    pub fn layers(&self) -> Vec<LayerInfo> {
        self.layers
            .iter()
            .filter(|l| !l.chrome)
            .map(|l| LayerInfo {
                name: l.screen.name().to_string(),
                overlay: l.overlay,
                modal: l.modal,
                phase: match l.phase {
                    Phase::Entering(_) => "in",
                    Phase::Active => "active",
                    Phase::Leaving(_) | Phase::Left => "out",
                    Phase::Covering(_) => "covering",
                    Phase::Covered => "covered",
                },
                focused: l.focused.clone(),
            })
            .collect()
    }

    /// The actor named `name` in the topmost layer that has one.
    pub fn actor(&self, name: &str) -> Option<&Actor> {
        self.layers.iter().rev().find_map(|l| {
            let path = hit::find(&l.root, name)?;
            hit::actor_at(&l.root, &path)
        })
    }

    /// Where the actor named `name` is (its box, or its children's),
    /// virtual pixels `[left, top, right, bottom]`.
    pub fn bounds(&self, name: &str) -> Option<[f32; 4]> {
        self.layers.iter().rev().find_map(|l| {
            let path = hit::find(&l.root, name)?;
            let b = hit::bounds_deep(&l.root, &IDENTITY, &path)?;
            Some(self.shifted(l, b))
        })
    }

    /// What of the actor named `name` is on view ([`hit::visible_rect`]:
    /// shown, cut by the clips around it), virtual pixels `[left, top,
    /// right, bottom]`; `None` when hidden or clipped away.
    pub fn visible_bounds(&self, name: &str) -> Option<[f32; 4]> {
        self.layers.iter().rev().find_map(|l| {
            let path = hit::find(&l.root, name)?;
            let b = hit::visible_rect(&l.root, &IDENTITY, &path)?;
            Some(self.shifted(l, b))
        })
    }

    /// A layer's box on the whole screen (below the chrome).
    fn shifted(&self, l: &Layer, b: [f32; 4]) -> [f32; 4] {
        let (k, t) = self.map_for(l.chrome);
        shift(b, k, t)
    }

    /// Where the part `part` of the actor named `owner` is (the first of
    /// that name inside it), virtual pixels `[left, top, right, bottom]`.
    pub fn bounds_of(&self, owner: &str, part: &str) -> Option<[f32; 4]> {
        self.layers.iter().rev().find_map(|l| {
            let mut path = hit::find(&l.root, owner)?;
            let inside = hit::find(hit::actor_at(&l.root, &path)?, part)?;
            path.extend(inside);
            let b = hit::bounds_deep(&l.root, &IDENTITY, &path)?;
            Some(self.shifted(l, b))
        })
    }

    /// Marks `what` ([`Screen::spot`]: song select's chart's level, the
    /// results' grade) on the screen shown: a ring around it in the
    /// look's `Mark`, coming in as it first shows there once the screen
    /// is in (the screens after it keep the mark, on whichever has
    /// `what`); `None` takes it away. The announcer studio's scenes point
    /// at what a line is said for so.
    pub fn mark(&mut self, what: Option<Mark>) {
        if what != self.mark {
            self.mark = what;
            self.mark_on = None;
            self.touch();
        }
    }

    /// What the mark is drawn around on the whole screen, virtual pixels
    /// `[left, top, right, bottom]`; `None` while nothing is marked.
    pub fn mark_bounds(&self) -> Option<[f32; 4]> {
        let (id, r) = self.mark_target()?;
        Some(self.shifted(self.layer(id)?, r))
    }

    /// The layer the mark is on (the current screen, once it is in) and
    /// what it marks there, in its own pixels.
    fn mark_target(&self) -> Option<(u64, [f32; 4])> {
        let what = self.mark?;
        let l = self.layers.iter().rev().find(|l| !l.chrome && !l.overlay)?;
        if !matches!(l.phase, Phase::Active) {
            return None;
        }
        let spot = l.screen.spot(what)?;
        Some((l.id, spot_rect(&l.root, &spot)?))
    }

    /// The focused actor of the layer that takes focus (the top dialog,
    /// else the top screen).
    pub fn focused(&self) -> Option<&str> {
        let id = self.focus_layer()?;
        self.layer(id)?.focused.as_deref()
    }

    /// The focused actor of the page's own screen, the first one, under
    /// whatever screen or dialog is over it: what a shell keeps to come
    /// back to the page by ([`Ui::focused`] is the top dialog's while one
    /// is open).
    pub fn page_focused(&self) -> Option<&str> {
        self.layers
            .iter()
            .find(|l| !l.chrome && !l.overlay)?
            .focused
            .as_deref()
    }

    /// Whether the focus ring shows (after a key or pad press, until the
    /// pointer is used).
    pub fn focus_ring_shown(&self) -> bool {
        self.ring_shown
    }

    /// The field being typed into, and the text actor showing it.
    pub fn text_field(&self) -> Option<(&str, &TextField)> {
        self.text.as_ref().map(|t| (t.name.as_str(), &t.field))
    }

    /// The source, longest side and filtering of an actor texture id handed
    /// out by [`Cx::texture`] or [`Cx::blurred_texture`], for the shell's cache.
    pub fn texture_source(&self, id: u32) -> Option<crate::textures::TextureSource> {
        self.textures.borrow().source(id)
    }

    /// How many image sources were asked for so far.
    pub fn texture_count(&self) -> usize {
        self.textures.borrow().len()
    }

    /// What the actors' commands reported (most recent last, at most 64).
    /// Hit tests made so far (the hover's among them; tests).
    #[doc(hidden)]
    pub fn picks(&self) -> u64 {
        self.picks.get()
    }

    /// The hovered target's chain of names, nearest first (tests).
    #[doc(hidden)]
    pub fn hovered(&self) -> Vec<String> {
        self.hover
            .as_ref()
            .and_then(|(_, t)| t.as_ref())
            .map(|t| t.chain.clone())
            .unwrap_or_default()
    }

    pub fn problems(&self) -> &[String] {
        &self.problems.messages
    }

    // Layers.

    fn layer_ids(&self) -> Vec<u64> {
        self.layers.iter().map(|l| l.id).collect()
    }

    fn index(&self, id: u64) -> Option<usize> {
        self.layers.iter().position(|l| l.id == id)
    }

    fn layer(&self, id: u64) -> Option<&Layer> {
        self.layers.iter().find(|l| l.id == id)
    }

    fn layer_mut(&mut self, id: u64) -> Option<&mut Layer> {
        self.layers.iter_mut().find(|l| l.id == id)
    }

    /// Whether layer `id` is an overlay of `owner`'s, or of one of its
    /// overlays'.
    fn owned_by(&self, id: u64, owner: u64) -> bool {
        let mut at = self.layer(id).and_then(|l| l.owner);
        for _ in 0..self.layers.len() {
            match at {
                Some(o) if o == owner => return true,
                Some(o) => at = self.layer(o).and_then(|l| l.owner),
                None => return false,
            }
        }
        false
    }

    fn screens(&self) -> usize {
        self.layers.iter().filter(|l| !l.overlay).count()
    }

    /// The layers input goes through, topmost first: popups down to the
    /// first dialog or screen, where focus is (the chrome is not).
    fn input_chain(&self) -> Vec<u64> {
        let mut chain = Vec::new();
        for l in self.layers.iter().rev() {
            if l.chrome {
                continue;
            }
            chain.push(l.id);
            if l.modal || !l.overlay {
                break;
            }
        }
        chain
    }

    fn decoration_layer(&self) -> Option<u64> {
        self.chrome_focus.or_else(|| self.focus_layer())
    }

    fn focus_layer(&self) -> Option<u64> {
        self.input_chain().last().copied()
    }

    /// Whether layer `id` takes input by its phase ([`Phase::takes_input`]).
    fn live(&self, id: u64) -> bool {
        self.layer(id).is_some_and(|l| l.phase.takes_input())
    }

    /// Whether layer `id` takes input now.
    fn takes_input(&self, id: u64) -> bool {
        self.live(id)
            && (self.input_chain().contains(&id) || self.layer(id).is_some_and(|l| l.chrome))
    }

    fn cx(&self, id: u64, gesture: bool) -> Cx {
        let mut cx = Cx::new(
            gesture,
            self.viewport_of(id),
            self.time,
            self.clock.unwrap_or(self.time),
            self.layer(id).and_then(|l| l.focused.clone()),
            self.textures.clone(),
        );
        cx.input_time = self.input_time;
        cx.last_input = self.last_input;
        cx.activity = self.activity;
        cx.wall_ms = self.wall_ms;
        cx.holding = self.held;
        cx.menu_key = self.menu_key;
        cx.menu_source = self.menu_source.clone();
        cx.menu_pad = self.menu_pad;
        cx.shift = self.shift;
        cx.by_keys = self.ring_shown;
        cx.hints = self.hints.clone();
        cx.held_pads = self.held_pads();
        cx.current_screen = self
            .layers
            .iter()
            .rev()
            .find(|l| !l.chrome && !l.overlay)
            .is_some_and(|l| l.id == id && !l.phase.going());
        cx.entering = self
            .layer(id)
            .is_some_and(|l| matches!(l.phase, Phase::Entering(_)));
        cx.yielding_over = self.index(id).is_some_and(|i| {
            let mut over = self.layers[i + 1..]
                .iter()
                .filter(|l| !l.chrome && !l.overlay)
                .peekable();
            over.peek().is_some() && over.all(|l| l.screen.yields())
        });
        cx.dialog_over = self.index(id).is_some_and(|i| {
            self.layers[i + 1..]
                .iter()
                .any(|l| !l.chrome && l.overlay && !l.phase.going())
        });
        cx.notices_wait = self.notices_wait();
        cx
    }

    /// One step of [`Cx::surface`]: the current screen, while it is not
    /// the one that asked, is sent Back (its dialogs and its typing
    /// closed first), once it takes input.
    fn surface_step(&mut self) {
        let Some((target, tries)) = self.surfacing else {
            return;
        };
        let top = self
            .layers
            .iter()
            .rev()
            .find(|l| !l.chrome && !l.overlay)
            .map(|l| (l.id, l.phase.takes_input(), l.screen.yields()));
        let Some((top, live, yields)) = top else {
            self.surfacing = None;
            return;
        };
        if top == target || self.layer(target).is_none() || !yields || tries == 0 {
            self.surfacing = None;
            return;
        }
        if !live {
            return;
        }
        self.surfacing = Some((target, tries - 1));
        let dialogs: Vec<u64> = self
            .layers
            .iter()
            .filter(|l| l.overlay && !l.chrome)
            .map(|l| l.id)
            .collect();
        for d in dialogs {
            self.close(d, true);
        }
        let back = Input::Menu {
            action: MenuAction::Back,
            repeat: false,
        };
        if self.dispatch(top, back, false) == Handled::No {
            self.close(top, true);
        }
        self.touch();
    }

    fn push_layer(
        &mut self,
        mut screen: Box<dyn Screen>,
        overlay: bool,
        modal: bool,
        owner: Option<u64>,
        gesture: bool,
    ) {
        let id = self.next_id;
        self.next_id += 1;
        // A screen or a dialog over the field being typed into ends the
        // typing (a popup, such as its autocomplete, does not), and its
        // screen hears it as a press elsewhere: told nothing, it would go
        // on believing it is typed into.
        if !overlay || modal {
            self.end_typing(true);
        }
        let viewport = if self.building_chrome {
            self.viewport
        } else {
            self.inner_viewport()
        };
        let built = [viewport.screen.width, viewport.screen.height];
        let mut cx = Cx::new(
            gesture,
            viewport,
            self.time,
            self.clock.unwrap_or(self.time),
            None,
            self.textures.clone(),
        );
        cx.holding = self.hold_entrances;
        cx.wall_ms = self.wall_ms;
        cx.hints = self.hints.clone();
        let mut root = screen.build(&mut cx);
        if self.hold_entrances {
            crate::screens::hold_entrances(&mut root);
            self.held = true;
        }
        let mut left = start_transition(&mut root, "On", &["In"], &mut self.problems);
        if !overlay && !self.building_chrome {
            let keep = std::mem::take(&mut self.bars_next);
            root.play(if keep { BARS_STAY } else { BARS_ON }, &mut self.problems);
            left = root.tween_time_left();
        }
        let owner = if overlay { owner } else { None };
        let layer = Layer {
            id,
            screen,
            root,
            phase: if left > 0.0 {
                Phase::Entering(left)
            } else {
                Phase::Active
            },
            then: None,
            leave_with: None,
            focused: None,
            overlay,
            modal,
            owner,
            chrome: false,
            built,
            shown: !overlay,
            bars_kept: false,
        };
        // An overlay goes directly above its owner and the owner's other
        // overlays; a screen on top of everything but the chrome; the
        // chrome on top (over one still going).
        let at = match owner.and_then(|o| Some((o, self.index(o)?))) {
            Some((o, i)) => {
                let mut j = i + 1;
                while j < self.layers.len() && self.owned_by(self.layers[j].id, o) {
                    j += 1;
                }
                j
            }
            None if self.building_chrome => self.layers.len(),
            None => self
                .layers
                .iter()
                .position(|l| l.chrome)
                .unwrap_or(self.layers.len()),
        };
        self.cancel_directions();
        self.layers.insert(at, layer);
        self.screens_changed = self.time;
        self.repeater.clear();
        self.apply(id, cx);
        // The first focusable takes focus, unless the screen chose.
        if self
            .layer(id)
            .is_some_and(|l| l.focused.is_none() && !l.screen.defer_initial_focus())
            && let Some(first) = self
                .layer(id)
                .and_then(|l| l.screen.focusables().into_iter().next())
        {
            self.set_focus(id, Some(first.name), gesture);
        }
        self.prune_inputs();
    }

    /// Starts layer `id`'s leaving, and its overlays'; it goes once its
    /// transition ends.
    fn close(&mut self, id: u64, cancel: bool) {
        let mut problems = Problems::default();
        let keep = self.keeps_bars(id);
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        if matches!(layer.phase, Phase::Leaving(_) | Phase::Left) {
            return;
        }
        let mut left = if cancel {
            let child = if hit::find(&layer.root, "Cancel").is_some() {
                "Cancel"
            } else {
                "Out"
            };
            start_transition(&mut layer.root, "Cancel", &[child], &mut problems)
        } else {
            start_transition(&mut layer.root, "Off", &["Out"], &mut problems)
        };
        if !keep {
            layer
                .root
                .play(if cancel { BARS_CANCEL } else { BARS_OFF }, &mut problems);
            left = layer.root.tween_time_left();
        }
        layer.bars_kept = keep;
        layer.phase = Phase::Leaving(left);
        self.problems.messages.extend(problems.messages);
        self.set_shown(id, false, false);
        let owned: Vec<u64> = self
            .layers
            .iter()
            .filter(|l| l.owner == Some(id))
            .map(|l| l.id)
            .collect();
        for o in owned {
            self.close(o, cancel);
        }
        // What it holds outside the UI let go, however it was closed.
        let mut cx = self.cx(id, false);
        if let Some(layer) = self.layer_mut(id) {
            layer.screen.closing(&mut cx);
        }
        self.apply(id, cx);
        self.release_layer(id);
        if left <= 0.0 {
            self.left(id);
        }
        self.prune_inputs();
    }

    /// Layer `id`'s leaving transition ended: it goes, unless it leaves
    /// with a request ([`Layer::leave_with`]), which goes out now while
    /// the layer stays as it ended for the shell to act on it.
    fn left(&mut self, id: u64) {
        let Some(request) = self.layer_mut(id).and_then(|l| l.leave_with.take()) else {
            self.remove(id);
            return;
        };
        if let Some(l) = self.layer_mut(id) {
            l.phase = Phase::Left;
        }
        self.out.push(request);
        self.touch();
    }

    /// What a leaving layer held: typing, pointers, hover, held keys.
    fn release_layer(&mut self, id: u64) {
        if self.text.as_ref().is_some_and(|t| t.layer == id) {
            self.stop_text();
        }
        let held: Vec<u64> = self
            .pointers
            .iter()
            .filter(|p| p.layer == id)
            .map(|p| p.id)
            .collect();
        for p in held {
            self.cancel_pointer(p);
        }
        if self.hover.as_ref().is_some_and(|(l, _)| *l == id) {
            self.hover = None;
        }
        self.repeater.clear();
    }

    /// Takes layer `id` and its overlays away; what replaces it comes in.
    fn remove(&mut self, id: u64) {
        let owned: Vec<u64> = self
            .layers
            .iter()
            .filter(|l| l.owner == Some(id))
            .map(|l| l.id)
            .collect();
        for o in owned {
            self.remove(o);
        }
        self.release_layer(id);
        let removed = self.index(id).map(|i| self.layers.remove(i));
        let Some(removed) = removed else {
            return;
        };
        self.screens_changed = self.time;
        if let Some(next) = removed.then {
            self.bars_next = removed.bars_kept;
            self.push_layer(next, false, false, None, false);
        } else if !removed.overlay {
            self.bars_next = removed.bars_kept;
            self.uncover();
        }
        self.prune_inputs();
        self.touch();
    }

    /// Cancels the pointers held on layers that no longer take input (a
    /// dialog came over them, they are leaving), and the hover there.
    fn prune_inputs(&mut self) {
        let chain = self.input_chain();
        let stale: Vec<u64> = self
            .pointers
            .iter()
            .filter(|p| !chain.contains(&p.layer) || !self.live(p.layer))
            .map(|p| p.id)
            .collect();
        for p in stale {
            self.cancel_pointer(p);
        }
        if self.hover.as_ref().is_some_and(|(l, _)| !chain.contains(l)) {
            self.hover = None;
        }
    }

    /// Carries out what layer `id`'s screen asked for in a call.
    fn apply(&mut self, id: u64, cx: Cx) {
        let gesture = cx.in_gesture();
        for op in cx.ops {
            self.touch();
            match op {
                Op::Request(r @ (UiRequest::Navigate(_) | UiRequest::Back)) => self.leave_with(r),
                Op::Request(r) => self.emit(id, r, gesture),
                Op::Push(s) => self.push_screen(s, gesture),
                Op::Overlay { screen, modal } => {
                    self.push_layer(screen, true, modal, Some(id), gesture)
                }
                Op::Replace(s) => {
                    if let Some(l) = self.layer_mut(id) {
                        l.then = Some(s);
                    }
                    self.close(id, false);
                }
                Op::Close { cancel } => self.close(id, cancel),
                Op::Broadcast(m) => self.broadcast_inner(&m, gesture),
                Op::Focus(name) => self.set_focus(id, Some(name), gesture),
                Op::EnterChrome => {
                    if self.focus_layer() == Some(id) {
                        self.enter_chrome(gesture);
                    }
                }
                Op::Surface => self.surfacing = Some((id, 8)),
                Op::OverlayCurrent(screen) => {
                    if let Some(owner) = self.current_screen_mut().map(|l| l.id) {
                        self.push_layer(screen, true, true, Some(owner), gesture);
                    }
                }
                Op::SetControls { controls, styles } => self.set_controls(controls, styles),
                Op::RebuildAll => self.rebuild_all(),
                Op::BeginText { name, text, hints } => {
                    self.begin_text(id, name, &text, hints, gesture)
                }
                Op::SetText(s) => {
                    if let Some(t) = self.text.as_mut().filter(|t| t.layer == id) {
                        t.field.set_text(&s);
                        if self.mode == TextMode::Mirror {
                            let text = t.field.text().to_string();
                            let selection = t.field.selection_utf16();
                            self.out.push(UiRequest::SetText { text, selection });
                        }
                    }
                }
                Op::EndText => {
                    if self.text.as_ref().is_some_and(|t| t.layer == id) {
                        self.stop_text();
                    }
                }
            }
        }
    }

    /// Every screen built again as it is, without a transition (what the
    /// screens say changed: the UI's language), its focus kept.
    pub fn rebuild_all(&mut self) {
        for id in self.layer_ids() {
            let mut cx = self.cx(id, false);
            let Some(layer) = self.layer_mut(id) else {
                continue;
            };
            if matches!(layer.phase, Phase::Leaving(_)) {
                continue;
            }
            rebuild(layer, &mut cx);
            self.apply(id, cx);
        }
    }

    /// A request from layer `id`: out now, or refused outside a gesture
    /// where one is needed. No answer of the shell's will come to a copy
    /// refused here, so one waited for is answered here in its words.
    fn emit(&mut self, id: u64, r: UiRequest, gesture: bool) {
        if !self.refused(&r, gesture) {
            self.out.push(r);
        } else if let UiRequest::CopyText(_, number @ Some(_)) = r {
            self.tell(id, &copy_answer(false, number), false);
        } else {
            self.dispatch(id, Input::NeedsGesture(r), false);
        }
    }

    /// Whether `r` needs a gesture this call does not give: none, or a
    /// pad's press for what pads cannot start.
    fn refused(&self, r: &UiRequest, gesture: bool) -> bool {
        self.gestures && r.needs_gesture() && (!gesture || (self.pad_press && !r.pad_may_start()))
    }

    /// Hands `input` to layer `id`'s screen.
    fn dispatch(&mut self, id: u64, input: Input, gesture: bool) -> Handled {
        let mut cx = self.cx(id, gesture);
        let Some(layer) = self.layer_mut(id) else {
            return Handled::No;
        };
        let handled = layer.screen.input(&input, &mut layer.root, &mut cx);
        if handled == Handled::Yes {
            self.consumed = true;
        }
        self.apply(id, cx);
        handled
    }

    fn broadcast_inner(&mut self, message: &Message, gesture: bool) {
        for id in self.layer_ids() {
            self.tell(id, message, gesture);
        }
    }

    /// `message` to layer `id`: its actors, then its screen.
    fn tell(&mut self, id: u64, message: &Message, gesture: bool) {
        let mut cx = self.cx(id, gesture);
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        let mut problems = Problems::default();
        message.deliver(&mut layer.root, &mut problems);
        layer.screen.message(message, &mut layer.root, &mut cx);
        self.problems.messages.extend(problems.messages);
        self.apply(id, cx);
    }

    // Focus.

    /// A deferred-focus screen uses the initial press only to reveal its
    /// first control, including non-navigation keys and controller buttons.
    fn wake_focus(&mut self, id: u64, gesture: bool) -> bool {
        let Some(layer) = self.layer(id) else {
            return false;
        };
        if !self.live(id) || layer.focused.is_some() || !layer.screen.defer_initial_focus() {
            return false;
        }
        let first = layer
            .screen
            .first_focus()
            .filter(|n| visible_bounds(&layer.root, n).is_some())
            .or_else(|| {
                layer
                    .screen
                    .focusables()
                    .into_iter()
                    .find(|f| visible_bounds(&layer.root, &f.name).is_some())
                    .map(|f| f.name)
            });
        let Some(first) = first else { return false };
        self.repeater.clear();
        self.set_focus(id, Some(first), gesture);
        true
    }

    fn set_focus(&mut self, id: u64, to: Option<String>, gesture: bool) {
        let mut problems = Problems::default();
        let Some(layer) = self.layer_mut(id) else {
            return;
        };
        if layer.focused == to {
            return;
        }
        let from = std::mem::replace(&mut layer.focused, to.clone());
        // StepMania's `LoseFocus` and `GainFocus` commands
        // (`ScreenSelectMaster`, option rows).
        if let Some(a) = from
            .as_deref()
            .and_then(|n| hit::find_mut(&mut layer.root, n))
        {
            a.play("LoseFocus", &mut problems);
        }
        if let Some(a) = to
            .as_deref()
            .and_then(|n| hit::find_mut(&mut layer.root, n))
        {
            a.play("GainFocus", &mut problems);
        }
        self.problems.messages.extend(problems.messages);
        self.touch();
        self.dispatch(id, Input::Focus { from, to }, gesture);
    }

    /// The default for a menu action a screen left.
    /// What a menu action does where the screen left it; whether the
    /// focus moved (or something happened).
    fn menu_default(&mut self, id: u64, action: MenuAction, gesture: bool) -> bool {
        let Some(layer) = self.layer(id) else {
            return false;
        };
        let focusables = layer.screen.focusables();
        let rect = |name: &str| visible_bounds(&layer.root, name);
        // Focus on nothing, or on something hidden or gone: a direction or
        // Start goes to the first focusable shown.
        if (action.is_direction() || action == MenuAction::Start)
            && layer.focused.as_deref().is_none_or(|f| rect(f).is_none())
        {
            if let Some(f) = focusables.iter().find(|f| rect(&f.name).is_some()) {
                self.set_focus(id, Some(f.name.clone()), gesture);
                return true;
            }
            return false;
        }
        let current = layer.focused.clone().unwrap_or_default();
        match action {
            a if a.is_direction() => {
                let next = match focusables.iter().find(|f| f.name == current) {
                    Some(f) if f.neighbour(a).is_some() => f.neighbour(a).map(str::to_string),
                    _ => {
                        let others: Vec<(String, [f32; 4])> = focusables
                            .iter()
                            .filter(|f| f.name != current)
                            .filter_map(|f| Some((f.name.clone(), rect(&f.name)?)))
                            .collect();
                        let rects: Vec<[f32; 4]> = others.iter().map(|(_, r)| *r).collect();
                        rect(&current)
                            .and_then(|from| nav::spatial(from, a, &rects))
                            .map(|i| others[i].0.clone())
                    }
                };
                match next {
                    Some(next) => {
                        self.set_focus(id, Some(next), gesture);
                        true
                    }
                    None => false,
                }
            }
            MenuAction::Start => {
                self.dispatch(id, Input::Activate { name: current }, gesture);
                true
            }
            MenuAction::Back if layer.overlay || self.screens() > 1 => {
                self.close(id, true);
                true
            }
            _ => false,
        }
    }

    // Input.

    fn menu(&mut self, action: MenuAction, repeat: bool, gesture: bool) {
        let action = if action == MenuAction::ControllerStart
            && (self.chrome_focus.is_some()
                || !self
                    .focus_layer()
                    .and_then(|id| self.layer(id))
                    .is_some_and(|l| l.screen.separate_controller_start()))
        {
            MenuAction::Start
        } else {
            action
        };
        self.ring_shown = true;
        self.touch();
        // The chrome's actions, while it has the focus: Left and Right
        // between them, Start presses one, Down or Back go back.
        if let Some(c) = self.chrome_focus {
            self.consumed = true;
            if self.dispatch(c, Input::Menu { action, repeat }, gesture) == Handled::Yes {
                return;
            }
            match action {
                MenuAction::Down | MenuAction::Back => self.leave_chrome(gesture),
                MenuAction::Left | MenuAction::Right | MenuAction::Start => {
                    self.menu_default(c, action, gesture);
                }
                _ => {}
            }
            return;
        }
        let chain = self.input_chain();
        // Menu buttons are ours wherever they go (no page scrolling).
        self.consumed |= !chain.is_empty();
        for id in chain {
            if !self.live(id) {
                if self.blocks(id) {
                    return;
                }
                continue;
            }
            if self.focus_layer() == Some(id) && self.wake_focus(id, gesture) {
                return;
            }
            if self.dispatch(id, Input::Menu { action, repeat }, gesture) == Handled::Yes {
                return;
            }
            if self.focus_layer() == Some(id) {
                let moved = self.menu_default(id, action, gesture);
                // Up past a screen's top (a fresh press, not a held one):
                // into the chrome, when it has something to do.
                if !moved
                    && action == MenuAction::Up
                    && !repeat
                    && self.layer(id).is_some_and(|l| !l.overlay)
                {
                    self.enter_chrome(gesture);
                }
                return;
            }
        }
    }

    /// Whether input stops at layer `id` (a dialog, a screen).
    fn blocks(&self, id: u64) -> bool {
        self.layer(id).is_some_and(|l| l.modal || !l.overlay)
    }

    fn release_owned_repeat(&mut self, source: &Source) {
        if self
            .focus_layer()
            .and_then(|id| self.layer(id))
            .is_some_and(|l| l.screen.owns_direction_repeat())
        {
            self.repeater.release(source);
        }
    }

    /// A menu button let go (`direction`: a direction's), to the screens
    /// that hear such releases.
    fn menu_release(&mut self, source: Source, direction: bool) {
        for id in self.input_chain() {
            if self.live(id)
                && self.layer(id).is_some_and(|l| {
                    (direction && l.screen.direction_edges()) || l.screen.menu_releases()
                })
            {
                self.dispatch(
                    id,
                    Input::MenuRelease {
                        source: source.clone(),
                    },
                    false,
                );
            }
            if self.blocks(id) {
                break;
            }
        }
    }

    fn cancel_directions(&mut self) {
        for id in self.layer_ids() {
            if self
                .layer(id)
                .is_some_and(|l| l.screen.direction_edges() || l.screen.menu_releases())
            {
                self.dispatch(id, Input::CancelDirections, false);
            }
        }
    }

    fn menu_event(&mut self, e: MenuEvent) {
        // The IME owns an unfinished composition. Controller navigation resumes
        // after it commits, without submitting its provisional text.
        if self.text.as_ref().is_some_and(|t| t.field.is_composing()) {
            self.repeater.clear();
            self.consumed = true;
            return;
        }
        self.input_time = Some(e.time / 1000.0);
        let source = Source::Pad(e.source, e.action);
        if e.down {
            self.repeater.press(source.clone(), e.action);
            self.menu_source = Some(source.clone());
            // A pad press starts audio where the platform says so, never
            // what needs transient activation ([`UiRequest::pad_may_start`]).
            self.pad_press = e.gesture;
            self.menu_pad = true;
            self.menu(e.action, false, e.gesture);
            self.release_owned_repeat(&source);
            self.menu_source = None;
            self.menu_pad = false;
            self.pad_press = false;
        } else {
            self.repeater.release(&source);
            self.menu_release(source, e.action.is_direction());
        }
        self.input_time = None;
    }

    /// Whether the screen on top takes keys and controls as they are
    /// ([`Screen::raw_input`]): a controller's edges ([`UiEvent::Pad`]) go
    /// to it as they are.
    pub fn wants_raw(&self) -> bool {
        self.raw_layer().is_some()
    }

    fn raw_layer(&self) -> Option<u64> {
        let id = self.focus_layer()?;
        let l = self.layer(id)?;
        (l.phase.takes_input() && l.screen.raw_input()).then_some(id)
    }

    fn raw(&mut self, e: ddi_platform::RawInput) {
        // Gone raw between the shell's look and now: dropped.
        if let Some(id) = self.raw_layer() {
            self.consumed = true;
            self.dispatch(id, Input::Raw(e), false);
        }
    }

    fn key(&mut self, k: KeyEvent) {
        self.shift = k.modifiers.shift;
        // An activation-triggering key press: any but Escape.
        let gesture = k.down && !k.repeat && k.code != "Escape";
        if !k.down {
            self.repeater.release(&Source::Key(k.code.clone()));
            if let Some(a) = nav::key_action(&k.code) {
                self.menu_release(Source::Key(k.code.clone()), a.is_direction());
            }
        }
        // Binding: keys as they are, but never the browser's or the
        // system's shortcuts.
        if let Some(id) = self.raw_layer()
            && !k.modifiers.any_but_shift()
            && !is_function_key(&k.code)
        {
            self.consumed = true;
            if !k.repeat {
                self.repeater.clear();
                self.dispatch(
                    id,
                    Input::Raw(ddi_platform::RawInput {
                        device: ddi_platform::DeviceId::Keyboard,
                        control: k.code.clone(),
                        pressed: k.down,
                        host_time: ddi_platform::HostTime(k.time / 1000.0),
                        slot: 0,
                    }),
                    gesture,
                );
            }
            return;
        }
        if self.typing_layer().is_some() {
            self.text_key(k, gesture);
            return;
        }
        // The settings shortcut: the comma's character (on any layout)
        // with the shell's modifier alone.
        if k.down
            && !k.repeat
            && !k.composing
            && k.key == ","
            && self.settings_key.matches(&k.modifiers)
            && self.open_settings(gesture)
        {
            self.consumed = true;
            return;
        }
        if k.down
            && !k.repeat
            && self.chrome_focus.is_none()
            && self
                .focus_layer()
                .is_some_and(|id| self.wake_focus(id, gesture))
        {
            // Focusing should not suppress browser/OS command shortcuts.
            self.consumed = !k.modifiers.any_but_shift();
            return;
        }
        // F2: the chrome's actions (the app's notices), and back; not
        // while a dialog binds keys (it would only take the focus away).
        if k.code == "F2" && k.down && !k.repeat && self.raw_layer().is_none() {
            self.consumed = true;
            if self.chrome_focus.is_some() {
                self.leave_chrome(gesture);
            } else {
                self.enter_chrome(gesture);
            }
            return;
        }
        let action = (!k.modifiers.any_but_shift())
            .then(|| nav::key_action(&k.code))
            .flatten();
        // A screen holding keys (the editor's lanes) hears them let go.
        if !k.down
            && let Some(id) = self.input_chain().into_iter().find(|&id| {
                self.live(id) && self.layer(id).is_some_and(|l| l.screen.key_releases())
            })
        {
            self.dispatch(id, Input::Key(k.clone()), false);
        }
        if !k.down || k.repeat {
            // The OS's repeats of a menu key are ours too (no scrolling).
            self.consumed |= k.repeat && action.is_some() && !self.input_chain().is_empty();
            return;
        }
        if let Some(action) = action {
            let source = Source::Key(k.code);
            self.repeater.press(source.clone(), action);
            self.menu_source = Some(source.clone());
            self.menu_key = true;
            self.menu(action, false, gesture);
            self.release_owned_repeat(&source);
            self.menu_source = None;
            self.menu_key = false;
            return;
        }
        self.offer(Input::Key(k), gesture);
    }

    /// `input` offered to the layers that take input, the top first, until
    /// one handles it or blocks those under it (a pad trigger's step, a
    /// key no menu action took).
    fn offer(&mut self, input: Input, gesture: bool) {
        for id in self.input_chain() {
            if !self.live(id) {
                if self.blocks(id) {
                    return;
                }
                continue;
            }
            if self.dispatch(id, input.clone(), gesture) == Handled::Yes || self.blocks(id) {
                return;
            }
        }
    }

    /// The layer being typed into, when it takes input.
    fn typing_layer(&self) -> Option<u64> {
        let t = self.text.as_ref()?;
        self.takes_input(t.layer).then_some(t.layer)
    }

    fn text_key(&mut self, k: KeyEvent, gesture: bool) {
        let Some(t) = self.text.as_mut() else { return };
        let layer = t.layer;
        // The keys a field leaves to its screen (an autocomplete list).
        let passes = matches!(
            k.key.as_str(),
            "ArrowUp" | "ArrowDown" | "Tab" | "PageUp" | "PageDown"
        );
        match self.mode {
            TextMode::Mirror => {
                // The IME's (Safari's committing Enter comes with key code
                // 229, which the shell reports as composing).
                if !k.down || k.composing || k.key == "Process" {
                    return;
                }
                match k.key.as_str() {
                    // Never the browser's: it would move focus out of the
                    // hidden textarea. The screen may use it (a completion).
                    "Tab" => {
                        self.consumed = true;
                        self.dispatch(layer, Input::Key(k), gesture);
                    }
                    "Enter" => {
                        self.consumed = true;
                        self.text_changed(TextChange::Submit, gesture);
                    }
                    "Escape" => {
                        self.consumed = true;
                        self.text_changed(TextChange::Cancel, gesture);
                    }
                    _ if passes => {
                        self.dispatch(layer, Input::Key(k), gesture);
                    }
                    // The textarea's.
                    _ => {}
                }
            }
            TextMode::Own => {
                let result = t.field.key(&k);
                self.consumed |= result != KeyResult::Ignored;
                match result {
                    KeyResult::Edited => self.text_changed(TextChange::Edited, gesture),
                    KeyResult::Moved => self.text_changed(TextChange::Moved, gesture),
                    KeyResult::Submit => self.text_changed(TextChange::Submit, gesture),
                    KeyResult::Cancel => self.text_changed(TextChange::Cancel, gesture),
                    KeyResult::Copy { text, cut } => {
                        self.emit(layer, UiRequest::CopyText(text, None), gesture);
                        if cut {
                            self.text_changed(TextChange::Edited, gesture);
                        }
                    }
                    KeyResult::Paste => self.emit(layer, UiRequest::Paste, gesture),
                    KeyResult::Consumed => {}
                    KeyResult::Ignored => {
                        // Tab stays with the field, as on the web.
                        self.consumed |= k.key == "Tab";
                        if k.down && passes {
                            self.dispatch(layer, Input::Key(k), gesture);
                        }
                    }
                }
            }
        }
    }

    fn text_event(&mut self, e: TextEvent) {
        let mode = self.mode;
        if e == TextEvent::Blurred {
            self.end_typing(false);
            return;
        }
        let Some(t) = self.text.as_mut() else { return };
        self.consumed = true;
        let change = match (e, mode) {
            (TextEvent::Sync(s), TextMode::Mirror) => {
                let before = t.field.text().to_string();
                let was_composing = t.field.is_composing();
                if !t.field.sync(&s) {
                    return;
                }
                // `maxlength` counts UTF-16 units: we count characters.
                // A paste may bring line breaks and tabs: one line, as
                // typing on desktop keeps it; then our length.
                if t.field.strip_controls() | t.field.enforce_max() {
                    let text = t.field.text().to_string();
                    let selection = t.field.selection_utf16();
                    self.out.push(UiRequest::SetText { text, selection });
                }
                // A composition begun or ended is an edit too.
                if t.field.text() == before && t.field.is_composing() == was_composing {
                    TextChange::Moved
                } else {
                    TextChange::Edited
                }
            }
            (TextEvent::Preedit { text, cursor }, TextMode::Own) => {
                if !t.field.set_preedit(&text, cursor) {
                    return;
                }
                TextChange::Edited
            }
            (TextEvent::Commit(text), TextMode::Own) => {
                if !t.field.commit(&text) {
                    return;
                }
                TextChange::Edited
            }
            _ => return,
        };
        self.text_changed(change, false);
    }

    fn text_changed(&mut self, change: TextChange, gesture: bool) {
        let Some(t) = &self.text else { return };
        let (layer, name, field) = (t.layer, t.name.clone(), t.field.clone());
        self.touch();
        self.dispatch(
            layer,
            Input::Text {
                name,
                change,
                field,
            },
            gesture,
        );
    }

    /// Typing ends with nothing told to its screen.
    fn stop_text(&mut self) {
        self.text = None;
        self.ime_rect = None;
        self.out.push(UiRequest::StopTextInput);
    }

    /// Typing ends from outside the screen (the platform's field lost
    /// focus; a press elsewhere, which also asks the shell to stop): the
    /// screen hears [`TextChange::Blurred`] with the text as it was.
    fn end_typing(&mut self, stop: bool) {
        let Some(t) = self.text.take() else { return };
        self.ime_rect = None;
        self.touch();
        if stop {
            self.out.push(UiRequest::StopTextInput);
        }
        self.dispatch(
            t.layer,
            Input::Text {
                name: t.name,
                change: TextChange::Blurred,
                field: t.field,
            },
            false,
        );
    }

    /// Whether a press on `target` of layer `layer` is inside the field
    /// being typed into: on its text actor or an actor named around it,
    /// or on an overlay of its screen (its autocomplete).
    fn inside_field(&self, layer: u64, target: Option<&Target>) -> bool {
        let Some(t) = &self.text else {
            return true;
        };
        if layer != t.layer {
            return self.owned_by(layer, t.layer);
        }
        let Some(target) = target else {
            return false;
        };
        let Some(l) = self.layer(layer) else {
            return false;
        };
        let Some(path) = hit::find(&l.root, &t.name) else {
            return false;
        };
        (1..=path.len())
            .filter_map(|d| hit::actor_at(&l.root, &path[..d]))
            .filter(|a| !a.name.is_empty())
            .any(|a| target.within(&a.name))
    }

    fn begin_text(&mut self, id: u64, name: String, text: &str, hints: InputHints, gesture: bool) {
        let mut field = TextField::new(self.mode, text);
        field.max_chars = hints.max_chars;
        // Where the field was last drawn; the caret's own place follows
        // with the next frame.
        let caret = self
            .layer(id)
            .and_then(|l| {
                // The right edge of the text actor's box (a line high,
                // even while empty).
                let path = hit::find(&l.root, &name)?;
                let a = hit::actor_at(&l.root, &path)?;
                let m = hit::transform_of(&l.root, &IDENTITY, &path)?;
                let [w, h] = a.size();
                let top = hit::apply(&m, [w / 2.0, -h / 2.0]);
                let bottom = hit::apply(&m, [w / 2.0, h / 2.0]);
                Some([
                    top[0].min(bottom[0]),
                    top[1].min(bottom[1]),
                    top[0].max(bottom[0]) + 1.0,
                    top[1].max(bottom[1]),
                ])
            })
            .map_or([0.0, 0.0, 1.0, 16.0], |r| {
                let (k, sh) = self.map_of(id);
                self.css_rect(shift(r, k, sh))
            });
        let request = UiRequest::StartTextInput {
            caret,
            text: field.text().to_string(),
            selection: field.selection_utf16(),
            hints,
        };
        // Only inside a gesture (a phone's keyboard opens only from one);
        // refused, the field does not start.
        if self.refused(&request, gesture) {
            self.dispatch(id, Input::NeedsGesture(request), false);
            return;
        }
        self.out.push(request);
        self.text = Some(ActiveText {
            layer: id,
            name,
            field,
        });
        self.ime_rect = None;
    }

    /// Virtual `[left, top, right, bottom]` as a CSS `[x, y, w, h]`.
    fn css_rect(&self, r: [f32; 4]) -> CssRect {
        let v = &self.viewport;
        let a = v.to_physical([r[0], r[1]]);
        let b = v.to_physical([r[2], r[3]]);
        [
            a[0] / v.ratio,
            a[1] / v.ratio,
            (b[0] - a[0]) / v.ratio,
            (b[1] - a[1]) / v.ratio,
        ]
    }

    fn virtual_per_css(&self) -> f32 {
        self.viewport.ratio / self.viewport.scale
    }

    /// The topmost target under `pos` along the input chain: the layer,
    /// and the target (`None`: a dialog's outside, or a screen's nothing).
    fn pick(&self, pos: [f32; 2]) -> Option<(u64, Option<Target>, bool)> {
        self.picks.set(self.picks.get() + 1);
        // The chrome's actors first; around them, what is under.
        for l in self.layers.iter().rev().filter(|l| l.chrome) {
            if l.phase.takes_input()
                && let Some(t) = hit::target_at(&l.root, &IDENTITY, pos)
                && !l.screen.lets_through(&t)
            {
                return Some((l.id, Some(t), false));
            }
        }
        // The rest lie below the chrome.
        let (k, t) = self.map_for(false);
        let pos = [(pos[0] - t[0]) / k, (pos[1] - t[1]) / k];
        for id in self.input_chain() {
            let layer = self.layer(id)?;
            if !layer.phase.takes_input() {
                if self.blocks(id) {
                    return None;
                }
                continue;
            }
            if let Some(t) = hit::target_at(&layer.root, &IDENTITY, pos) {
                return Some((id, Some(t), false));
            }
            if layer.modal {
                return Some((id, None, true));
            }
            if !layer.overlay {
                return Some((id, None, false));
            }
        }
        None
    }

    /// Whether `event` is a person doing something ([`Ui::activity`]).
    fn is_activity(&mut self, event: &UiEvent) -> bool {
        match event {
            UiEvent::Key(k) => k.down,
            UiEvent::Menu(m) => m.down,
            UiEvent::Pad(e) => e.pressed,
            UiEvent::Wheel(_) | UiEvent::Text(_) | UiEvent::Paste(_) => true,
            UiEvent::Pointer(p) => match p.phase {
                PointerPhase::Down => true,
                // A finger or a held button dragging.
                PointerPhase::Move if p.kind != PointerKind::Mouse || p.buttons != 0 => true,
                PointerPhase::Move => {
                    let (far, within) = self
                        .layers
                        .last()
                        .and_then(|l| l.screen.presentation())
                        .map_or((6.0, 0.3), |pr| {
                            (
                                crate::look::metric(pr.look, "Pointer.Activity", 6.0),
                                f64::from(crate::look::metric(
                                    pr.look,
                                    "Pointer.ActivityTime",
                                    0.3,
                                )),
                            )
                        });
                    let pos = self.viewport.to_virtual(p.pos);
                    let now = self.time;
                    let prev = self.mouse_seen.replace(pos);
                    // Measured from where it was a moment ago at most: a
                    // slow drift never adds up, a jump after a rest does.
                    let from = match self.travel_from {
                        Some((from, since)) if now - since <= within => from,
                        _ => {
                            let from = prev.unwrap_or(pos);
                            self.travel_from = Some((from, now));
                            from
                        }
                    };
                    let d = ((pos[0] - from[0]).powi(2) + (pos[1] - from[1]).powi(2)).sqrt();
                    if d >= far {
                        self.travel_from = Some((pos, now));
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            },
            _ => false,
        }
    }

    fn pointer(&mut self, e: PointerEvent) {
        let pos = self.viewport.to_virtual(e.pos);
        self.pointer_art.visible = e.kind == PointerKind::Mouse && e.phase != PointerPhase::Leave;
        match e.phase {
            PointerPhase::Down => {
                if e.kind == PointerKind::Mouse && e.buttons & buttons::PRIMARY == 0 {
                    return;
                }
                // A finger or a pen: the touch screen is the source (a
                // play shows its touch controls); a mouse changes nothing.
                if e.kind != PointerKind::Mouse {
                    self.set_source(hints::Source::Touch);
                }
                self.ring_shown = false;
                let gesture = e.kind == PointerKind::Mouse;
                if gesture {
                    self.last_mouse_down = Some(e.time);
                }
                // A pointer id pressed again (a lost release): the old
                // gesture is over.
                self.cancel_pointer(e.id);
                let Some((layer, target, outside)) = self.pick(pos) else {
                    return;
                };
                if e.kind == PointerKind::Mouse {
                    self.mouse = Some(pos);
                    self.pointer_art.visible = true;
                    self.set_hover(Some((layer, target.clone())));
                    self.refresh_cursor();
                    if self.custom_pointer() && self.cursor == Cursor::Pointer {
                        self.pointer_art.press(pos);
                    }
                }
                self.consumed = true;
                if self.chrome_focus.is_some_and(|c| c != layer) {
                    self.leave_chrome(gesture);
                }
                if !self.inside_field(layer, target.as_ref()) {
                    self.end_typing(true);
                }
                if outside {
                    self.dispatch(layer, Input::Outside, gesture);
                    return;
                }
                self.pointers.push(Pointer {
                    id: e.id,
                    layer,
                    target: target.clone(),
                    tracker: Tracker::press(e.kind, e.pos, e.time),
                    kind: e.kind,
                    down: e.time,
                    pos,
                });
                self.deliver_gesture(layer, target, Gesture::Press, pos, e.kind, gesture);
            }
            PointerPhase::Move => {
                if let Some(i) = self.pointers.iter().position(|p| p.id == e.id) {
                    self.consumed = true;
                    let mut g = Vec::new();
                    self.pointers[i].tracker.moved(e.pos, e.time, &mut g);
                    self.pointers[i].pos = pos;
                    let (layer, target) = (self.pointers[i].layer, self.pointers[i].target.clone());
                    for g in g {
                        self.deliver_gesture(layer, target.clone(), g, pos, e.kind, false);
                    }
                } else if e.kind == PointerKind::Mouse {
                    self.ring_shown = false;
                    self.mouse = Some(pos);
                    let now = self.pick(pos).map(|(l, t, _)| (l, t));
                    self.set_hover(now);
                }
            }
            PointerPhase::Up => {
                let Some(i) = self.pointers.iter().position(|p| p.id == e.id) else {
                    return;
                };
                self.consumed = true;
                let mut p = self.pointers.remove(i);
                // The lift after a long press is never a gesture (P2).
                let gesture = !p.tracker.long_pressed()
                    && match e.kind {
                        PointerKind::Mouse => self
                            .last_mouse_down
                            .is_some_and(|t| t == p.down && e.time - t <= ACTIVATION_WINDOW),
                        PointerKind::Touch | PointerKind::Pen => true,
                    };
                let mut g = Vec::new();
                p.tracker.released(e.pos, e.time, &mut g);
                for g in g {
                    self.deliver_gesture(p.layer, p.target.clone(), g, pos, e.kind, gesture);
                }
            }
            PointerPhase::Cancel => self.cancel_pointer(e.id),
            PointerPhase::Leave => {
                self.mouse = None;
                self.set_hover(None);
            }
        }
        if e.kind == PointerKind::Mouse && e.phase != PointerPhase::Leave {
            self.mouse = Some(pos);
        }
    }

    fn cancel_pointer(&mut self, id: u64) {
        if let Some(i) = self.pointers.iter().position(|p| p.id == id) {
            let mut p = self.pointers.remove(i);
            let mut g = Vec::new();
            p.tracker.cancel(&mut g);
            for g in g {
                self.deliver_gesture(p.layer, p.target.clone(), g, p.pos, p.kind, false);
            }
        }
    }

    fn set_hover(&mut self, now: Option<(u64, Option<Target>)>) {
        if self.hover == now {
            return;
        }
        let old = std::mem::replace(&mut self.hover, now.clone());
        if let Some((l, Some(_))) = &old
            && now.as_ref().is_none_or(|(n, _)| n != l)
        {
            self.dispatch(*l, Input::Hover { target: None }, false);
        }
        if let Some((l, target)) = now {
            self.dispatch(l, Input::Hover { target }, false);
        }
    }

    /// A gesture for layer `layer`: only while it takes input, but a
    /// cancel always (to undo a press's look).
    fn deliver_gesture(
        &mut self,
        layer: u64,
        target: Option<Target>,
        gesture: Gesture,
        pos: [f32; 2],
        kind: PointerKind,
        activation: bool,
    ) {
        if gesture != Gesture::Cancel && !self.takes_input(layer) {
            return;
        }
        let k = self.virtual_per_css() / self.map_of(layer).0;
        let pos = self.local(layer, pos);
        let input = Input::Pointer {
            target: target.clone(),
            gesture: gesture.scaled(k),
            pos,
            kind,
        };
        let handled = self.dispatch(layer, input, activation);
        // A tap on a focusable actor (or inside one) focuses and
        // activates it; one on a list's empty space only focuses it.
        if handled == Handled::No
            && gesture == Gesture::Tap
            && let Some(t) = target
            && let Some(f) = self.layer(layer).and_then(|l| {
                let focusables = l.screen.focusables();
                t.chain
                    .iter()
                    .find_map(|n| focusables.iter().find(|f| &f.name == n).cloned())
            })
        {
            self.set_focus(layer, Some(f.name.clone()), activation);
            if !f.list {
                self.dispatch(layer, Input::Activate { name: f.name }, activation);
            }
        }
    }

    fn wheel(&mut self, e: WheelEvent) {
        // With Ctrl or ⌘ a wheel zooms (a trackpad's pinch is one): the
        // page's zoom on the web, nothing of ours.
        if e.modifiers.command() {
            return;
        }
        let kind = self.wheel_stream.classify(&e);
        let pos = self.viewport.to_virtual(e.pos);
        let k = self.virtual_per_css();
        if let Some((layer, target, false)) = self.pick(pos) {
            let k = k / self.map_of(layer).0;
            let delta = [e.delta[0] * k, e.delta[1] * k];
            let pos = self.local(layer, pos);
            self.dispatch(
                layer,
                Input::Wheel {
                    target,
                    delta,
                    pos,
                    kind,
                },
                false,
            );
        }
    }

    /// Focus lost: held input released, captures cancelled.
    fn blur(&mut self) {
        self.mouse = None;
        self.pointer_art.visible = false;
        self.pointer_art.hit = None;
        self.cancel_directions();
        self.repeater.clear();
        let ids: Vec<u64> = self.pointers.iter().map(|p| p.id).collect();
        for id in ids {
            self.cancel_pointer(id);
        }
        self.set_hover(None);
    }
}

/// The rectangle of the actor named `name`, if it is shown.
fn visible_bounds(root: &Actor, name: &str) -> Option<[f32; 4]> {
    let path = hit::find(root, name)?;
    if !hit::shown(root, &path) {
        return None;
    }
    hit::bounds_deep(root, &IDENTITY, &path)
}

/// Plays `command` on the root and `StartTransitioning` on the first of
/// `layers` found; how long the tweens this queued last.
fn start_transition(
    root: &mut Actor,
    command: &str,
    layers: &[&str],
    problems: &mut Problems,
) -> f32 {
    root.play(command, problems);
    if let Some(path) = layers.iter().find_map(|n| hit::find(root, n))
        && let Some(layer) = hit::actor_at_mut(root, &path)
    {
        layer.play("StartTransitioning", problems);
    }
    root.tween_time_left()
}

/// A layer's screen built again as it is: its focused actor lit again,
/// nothing left moving.
fn rebuild(layer: &mut Layer, cx: &mut Cx) {
    layer.root = layer.screen.build(cx);
    if let Some(a) = layer
        .focused
        .as_deref()
        .and_then(|n| hit::find_mut(&mut layer.root, n))
    {
        a.play("GainFocus", &mut Problems::default());
    }
    layer.root.finish_tweening();
}

/// A solid quad over `[left, top, right, bottom]` under `m`.
fn quad(m: &Affine, r: [f32; 4], color: [f32; 4]) -> Drawn {
    let unit = [
        r[2] - r[0],
        0.0,
        0.0,
        r[3] - r[1],
        (r[0] + r[2]) / 2.0,
        (r[1] + r[3]) / 2.0,
    ];
    Drawn::Quad(Quad {
        transform: hit::mul(m, &unit),
        texture: UNTEXTURED,
        fit: ddi_actor::Fit::Stretch,
        uv: [0.0, 0.0, 1.0, 1.0],
        texcoord_offset: [0.0; 2],
        diffuse: [color; 4],
        glow: [1.0, 1.0, 1.0, 0.0],
        blend: Blend::Normal,
        depth: Depth::default(),
        projected: None,
        shape: ddi_actor::Shape::PLAIN,
        size: [1.0; 2],
        blur: [0.0; 2],
    })
}

fn ring_quads(m: &Affine, b: [f32; 4], out: &mut Vec<Drawn>) {
    let (g, w) = (RING_GAP, RING_WIDTH);
    let o = [b[0] - g - w, b[1] - g - w, b[2] + g + w, b[3] + g + w];
    let i = [b[0] - g, b[1] - g, b[2] + g, b[3] + g];
    for r in [
        [o[0], o[1], o[2], i[1]],
        [o[0], i[3], o[2], o[3]],
        [o[0], i[1], i[0], i[3]],
        [i[2], i[1], o[2], i[3]],
    ] {
        out.push(quad(m, r, RING_COLOR));
    }
}

/// How long the mark takes to come in, seconds.
pub const MARK_IN: f32 = 0.35;
/// Room between the mark and what it marks, virtual pixels.
pub const MARK_PAD: f32 = 8.0;

/// What of `spot` is on view in `root`: its parts' (those shown, not
/// empty), else the actor's.
fn spot_rect(root: &Actor, spot: &Spot) -> Option<[f32; 4]> {
    let path = hit::find(root, &spot.actor)?;
    let owner = hit::actor_at(root, &path)?;
    let mut union: Option<[f32; 4]> = None;
    for part in &spot.parts {
        let Some(inside) = hit::find(owner, part) else {
            continue;
        };
        let mut p = path.clone();
        p.extend(inside);
        if let Some(r) = hit::visible_rect(root, &IDENTITY, &p) {
            union = Some(union.map_or(r, |u| ddi_actor::rect::union(u, r)));
        }
    }
    union.or_else(|| hit::visible_rect(root, &IDENTITY, &path))
}

/// The mark around `r` (a layer's pixels) in `look`'s `Mark`, `age`
/// seconds after it first showed: it closes in on it and fades in over
/// [`MARK_IN`] (at once with reduced motion). Whether it is still
/// coming in.
fn draw_mark(
    look: &dyn crate::look::Look,
    r: [f32; 4],
    age: f32,
    reduced: bool,
    view: &View,
    transform: Affine,
    out: &mut Vec<Drawn>,
) -> bool {
    let size = [r[2] - r[0] + 2.0 * MARK_PAD, r[3] - r[1] + 2.0 * MARK_PAD];
    let mut a = crate::look::component(look, "Mark", &crate::look::Spec::new(size, ""));
    let p = if reduced {
        1.0
    } else {
        (age / MARK_IN).clamp(0.0, 1.0)
    };
    let eased = 1.0 - (1.0 - p).powi(3);
    crate::look::call(&mut a, "xy", &[(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]);
    crate::look::call(&mut a, "zoom", &[1.0 + 0.35 * (1.0 - eased)]);
    a.draw_in(
        view,
        transform,
        [1.0, 1.0, 1.0, eased],
        [1.0, 1.0, 1.0, 0.0],
        out,
    );
    p < 1.0
}

/// A layer's `[left, top, right, bottom]` on the whole screen: times `k`,
/// plus `t` ([`Ui::map_of`]).
fn shift(r: [f32; 4], k: f32, t: [f32; 2]) -> [f32; 4] {
    [
        r[0] * k + t[0],
        r[1] * k + t[1],
        r[2] * k + t[0],
        r[3] * k + t[1],
    ]
}

/// The field's selection, composition underline and caret over its text
/// actor (at `path`); the caret's rectangle, virtual pixels.
fn field_marks(
    root: &Actor,
    path: &[usize],
    field: &TextField,
    measure: &mut dyn TextMeasure,
    transform: &Affine,
    out: &mut Vec<Drawn>,
) -> Option<[f32; 4]> {
    let a = hit::actor_at(root, path)?;
    let Kind::Text(run) = &a.kind else {
        return None;
    };
    if !hit::shown(root, path) {
        return None;
    }
    let m = hit::transform_of(root, &IDENTITY, path)?;
    let style = run.style().clone();
    let metrics = run.metrics().unwrap_or_default();
    let [w, h] = a.size();
    // The run's space: the pen on the baseline at the box's left
    // (`Actor::draw`).
    let on_target = hit::mul(transform, &m);
    let pen = hit::mul(
        &on_target,
        &[1.0, 0.0, 0.0, 1.0, -w / 2.0, -h / 2.0 + metrics.baseline],
    );
    let l = field.layout(measure, &style);
    let (top, bottom) = (-metrics.baseline, style.line_height() - metrics.baseline);
    let thin = (style.size() * CARET_WIDTH).max(1.0);
    let color = a.current().diffuse[0];
    if let Some([x0, x1]) = l.selection {
        out.push(quad(&pen, [x0, top, x1, bottom], SELECTION_COLOR));
    }
    if let Some([x0, x1]) = l.preedit {
        out.push(quad(&pen, [x0, thin, x1, thin * 2.0], color));
    }
    let caret = [l.caret - thin / 2.0, top, l.caret + thin / 2.0, bottom];
    out.push(quad(&pen, caret, color));
    // The caret's rectangle in virtual pixels, for the IME.
    let in_virtual = hit::mul(
        &m,
        &[1.0, 0.0, 0.0, 1.0, -w / 2.0, -h / 2.0 + metrics.baseline],
    );
    Some(ddi_actor::rect::around(
        [[caret[0], caret[1]], [caret[2], caret[3]]].map(|p| hit::apply(&in_virtual, p)),
    ))
}

/// `F1`…`F24`: never bound (the browser's and the system's).
fn is_function_key(code: &str) -> bool {
    code.strip_prefix('F')
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// The pointer's look over `target` on `screen` ([`Ui::refresh_cursor`]).
fn cursor_over(screen: &dyn Screen, target: &Target) -> Cursor {
    if let Some(c) = screen.cursor(target) {
        return c;
    }
    let focusables = screen.focusables();
    let lists: Vec<&str> = focusables
        .iter()
        .filter(|f| f.list)
        .map(|f| f.name.as_str())
        .collect();
    for name in &target.chain {
        // A list's item (`Wheel#3`).
        if name
            .rsplit_once('#')
            .is_some_and(|(list, _)| lists.contains(&list))
        {
            return Cursor::Pointer;
        }
        if let Some(f) = focusables.iter().find(|f| &f.name == name) {
            return if f.list {
                Cursor::Default
            } else {
                Cursor::Pointer
            };
        }
    }
    Cursor::Default
}
