//! Screens: what the player sees and drives, one at a time on a stack,
//! with popups and dialogs over them.
//!
//! A screen builds its actor tree once ([`Screen::build`]); the [`crate::Ui`]
//! owns the tree, updates and draws it, and hands it back with every
//! input, frame and message, so the screen's code and its actors' commands
//! work on the same retained scene (as a StepMania screen is an
//! `ActorFrame` its code holds). Screens own their navigation (P3): input
//! goes to the screen first; what it leaves ([`Handled::No`]) gets the
//! default behaviour (focus moves, Start activates, Back leaves).
//!
//! Everything a screen wants done goes through its [`Cx`]: requests to
//! the shell, screens pushed or left, messages, focus, typing. It is
//! applied when the call returns, still inside the platform's event
//! handler when the call came from one.
//!
//! Widgets (step 4) are named actors plus code that reads [`Input`]s for
//! their names ([`crate::hit::Target::within`]); a theme (step 5) builds
//! the actors.

use ddi_actor::Actor;
use ddi_actor::screen::Viewport;

use crate::event::{KeyEvent, PointerKind};
use crate::gesture::{Gesture, WheelKind};
use crate::hit::Target;
use crate::message::Message;
use crate::nav::{Focusable, MenuAction};
use crate::request::{InputHints, UiRequest};
use crate::text_field::TextField;

/// What a screen is to Settings' pictures drawn ahead (round PA2,
/// [`Screen::waiting`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waiting {
    /// It waits on the player: drawing ahead may go on once it rests.
    OnPlayer,
    /// It will wait on the player, not yet (the results' grade revealed).
    NotYet,
    /// Gameplay: a play's prompt (its loading and countdown), a play, a
    /// watched stage, a recording. Drawing ahead stops, and lets go of
    /// the skin it readied.
    Gameplay,
}

/// Where the screens are drawn while the chrome shows them as a picture
/// ([`Screen::stage`]): at `scale`, their top left corner at `at`
/// (virtual pixels of the screen below the chrome's reserve). The
/// screens are laid out as on the whole screen: only drawn smaller.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stage {
    pub scale: f32,
    pub at: [f32; 2],
}

/// Something a screen shows that can be pointed at ([`Screen::spot`],
/// [`crate::Ui::mark`]): the actor named `actor`, or what is on view of
/// its parts named `parts` (the actor where none of them is).
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub actor: String,
    pub parts: Vec<String>,
}

impl Spot {
    pub fn new(actor: impl Into<String>, parts: &[&str]) -> Spot {
        Spot {
            actor: actor.into(),
            parts: parts.iter().map(|p| p.to_string()).collect(),
        }
    }
}

/// What a screen is asked to point at ([`Screen::spot`],
/// [`crate::Ui::mark`]): the announcer studio's scenes point so at what a
/// line is said for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The header's name of the screen.
    Screen,
    /// Song select's chart chosen, on the ladder (a button of the compact
    /// layout's strip).
    Chart,
    /// The chart's level.
    ChartLevel,
    /// The chart's best (grade, score, lamp), or where it would be.
    ChartBest,
    /// The results' grade (QUIT for a quit).
    Grade,
    /// The results' score.
    Score,
    /// The results' full combo's lamp.
    Lamp,
    /// The results' FAILED.
    Failed,
    /// A play's life gauge.
    Life,
    /// A play's combo.
    Combo,
    /// A play's receptors.
    Receptors,
}

impl Mark {
    /// As the web's debug state says it: `chart.level`.
    pub fn as_str(self) -> &'static str {
        match self {
            Mark::Screen => "screen",
            Mark::Chart => "chart",
            Mark::ChartLevel => "chart.level",
            Mark::ChartBest => "chart.best",
            Mark::Grade => "grade",
            Mark::Score => "score",
            Mark::Lamp => "lamp",
            Mark::Failed => "failed",
            Mark::Life => "life",
            Mark::Combo => "combo",
            Mark::Receptors => "receptors",
        }
    }
}

/// Whether a screen took an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handled {
    Yes,
    No,
}

/// What changed in the field being typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextChange {
    /// The text (or the composition) changed.
    Edited,
    /// Only the caret or the selection.
    Moved,
    /// Enter, while not composing.
    Submit,
    /// Escape, while not composing.
    Cancel,
    /// The platform's field lost focus, or a press landed outside the
    /// field: typing has ended, the text is kept.
    Blurred,
}

/// An input for a screen. Positions, deltas and velocities are virtual
/// pixels (the screen's).
#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    /// A menu button, from a key, a controller or a pad; `repeat` when it
    /// is our repeat of a held direction.
    Menu { action: MenuAction, repeat: bool },
    /// Physical release for screens with their own directional gestures
    /// ([`Screen::direction_edges`]: a direction's), or that act on a menu
    /// button held ([`Screen::menu_releases`]: any).
    MenuRelease { source: crate::nav::Source },
    /// Focus loss or an overlay cancels held and provisional navigation.
    CancelDirections,
    /// Minus or plus: a standard controller's triggers (LT, RT) where no
    /// binding of the menus takes them, stepping what is focused by one
    /// without opening it (Settings' cards, round ST2). The keyboard's
    /// minus and plus come as [`Input::Key`].
    Step { by: i32 },
    /// A key no menu action claimed (shortcuts: read
    /// [`KeyEvent::key`]); while typing, the keys the field leaves (Up,
    /// Down, Tab, Page Up and Down). Tab while typing is always consumed
    /// (it would take focus out of the platform's field) and comes here
    /// for the screen to use or ignore.
    Key(KeyEvent),
    /// A pointer's gesture on `target` (captured at the press: the rest of
    /// the gesture goes to it wherever the pointer goes); `None` where
    /// nothing named is.
    Pointer {
        target: Option<Target>,
        gesture: Gesture,
        pos: [f32; 2],
        kind: PointerKind,
    },
    /// A mouse moved onto another target (or off every one).
    Hover { target: Option<Target> },
    /// A wheel over `target`; positive y scrolls down. `kind` says whether
    /// it is a wheel's notch (a step) or part of a trackpad's stream (one
    /// for one), as [`crate::gesture::WheelStream`] tells them apart.
    Wheel {
        target: Option<Target>,
        delta: [f32; 2],
        pos: [f32; 2],
        kind: WheelKind,
    },
    /// Start on the focused actor, or a tap on a focusable one.
    Activate { name: String },
    /// Focus moved (it plays `LoseFocus` and `GainFocus` on the actors).
    Focus {
        from: Option<String>,
        to: Option<String>,
    },
    /// The field being typed into ([`Cx::begin_text`]).
    Text {
        name: String,
        change: TextChange,
        field: TextField,
    },
    /// A press outside a modal overlay (it may close itself).
    Outside,
    /// A key or a controller's control pressed or released, as it is, to
    /// a screen that asked for them ([`Screen::raw_input`]): keys by their
    /// code (no repeats, none with Ctrl, Alt or Meta, no function keys),
    /// controllers' as the shell reads them.
    Raw(ddi_platform::RawInput),
    /// A request that needs a user gesture was made outside one (from a
    /// frame, a message, a long press, a pad press the browser does not
    /// count) and was refused: show a prompt, and ask again from the next
    /// activation (a tap, a key). Never sent where gestures are not
    /// required (desktop), nor for a copy whose answer is waited for: it
    /// is answered ([`crate::request::COPY_REFUSED`]).
    NeedsGesture(UiRequest),
}

/// A screen.
pub trait Screen {
    /// For debugging and tests.
    fn name(&self) -> &str {
        ""
    }

    /// The actor tree, built once when the screen is pushed: its root and
    /// what is inside. Children named `In`, `Out` and `Cancel` are its
    /// transition layers: `StartTransitioning` is played on them as the
    /// screen comes in, leaves, or is backed out of (StepMania's
    /// `ScreenWithMenuElements`); the root plays `On`, `Off` or `Cancel`.
    fn build(&mut self, cx: &mut Cx) -> Actor;

    fn input(&mut self, _input: &Input, _root: &mut Actor, _cx: &mut Cx) -> Handled {
        Handled::No
    }

    /// The look that dresses this screen, including its motion preference.
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        None
    }

    /// The one element emphasized by the look. Most screens use focus;
    /// screens with independent selections can choose their primary item.
    fn active_element(&self, focused: Option<&str>) -> Option<String> {
        focused.map(str::to_owned)
    }

    /// A frame of `dt` seconds, after the actors' own update.
    fn update(&mut self, _dt: f32, _root: &mut Actor, _cx: &mut Cx) {}

    /// A step while the shell draws no frame (a hidden page, a covered or
    /// minimized window: [`crate::Ui::step_unseen`]): what must not wait
    /// for the screen to be seen again, and nothing else (no animation, no
    /// countdown of the screen's own). A room's stage's prompt starts the
    /// play its player readied for once the room starts the stage (the
    /// maintainer, 2026-11-17).
    fn unseen(&mut self, _cx: &mut Cx) {}

    /// Whether the screen moves its contents under a still pointer by
    /// its own hand this frame (a list gliding, a field following the
    /// music), without tweens: the hover is picked again while it does.
    fn moving(&self) -> bool {
        false
    }

    /// A message broadcast, after the actors played its command.
    fn message(&mut self, _message: &Message, _root: &mut Actor, _cx: &mut Cx) {}

    /// Another screen covered this one (`false`), or it starts leaving;
    /// then (`true`) it is the current screen again. Once a change, never
    /// at its push (its `build` is its first showing), and never for
    /// dialogs and popups: they cover nothing.
    fn shown(&mut self, _shown: bool, _root: &mut Actor, _cx: &mut Cx) {}

    /// It starts leaving, whoever closes it (itself, its owner's leaving,
    /// the UI: a [`Cx::surface`], a screen leaving with its dialogs): the
    /// one place every close passes, dialogs and popups too, where what
    /// it holds outside the UI (a sound playing, the game's volume moved)
    /// is let go. Called once, as its leaving starts.
    fn closing(&mut self, _cx: &mut Cx) {}

    /// Whether the screen moves things itself (a list's inertia, not
    /// tweens): frames keep coming while it does (P13).
    fn animating(&self) -> bool {
        false
    }

    /// When the screen next has something to do though nothing moves (a
    /// deadline on [`Cx::time`]'s clock): the shell, idle, wakes for a
    /// frame then ([`crate::Ui::wake_in`]) instead of drawing until it.
    fn wake_at(&self) -> Option<f64> {
        None
    }

    /// What the screen is to Settings' pictures drawn ahead (round PA2,
    /// [`crate::Ui::ahead`]): a screen that waits on the player by
    /// default (they are drawn there once it rests), gameplay where its
    /// frames are a play's (a play's prompt, a play, a recording), or a
    /// screen not waiting yet (the results' grade on its way).
    fn waiting(&self) -> Waiting {
        Waiting::OnPlayer
    }

    /// Receives physical direction releases and cancellation on focus loss.
    fn direction_edges(&self) -> bool {
        false
    }

    /// Receives every menu button's physical release ([`Input::MenuRelease`]
    /// for a key's, a controller's: Start's and Back's as well as the
    /// directions') and the cancellation on focus loss: a screen that acts
    /// on a menu button held (a room's Ready taken back by a hold).
    fn menu_releases(&self) -> bool {
        false
    }

    /// Owns held-direction repeat while a gesture is active.
    fn owns_direction_repeat(&self) -> bool {
        false
    }

    /// Whether it is also sent keys' releases ([`Input::Key`] with
    /// `down` false; menu keys' too): a screen that acts on keys held
    /// down (the chart editor's lanes).
    fn key_releases(&self) -> bool {
        false
    }

    /// Begin without automatically focusing a control. The first keyboard or
    /// menu-button press then focuses the first shown control without acting
    /// on it. Explicit focus requests and pointer interaction still work.
    fn defer_initial_focus(&self) -> bool {
        false
    }

    /// Where a shell's loader bar goes over this screen, in the screen's
    /// virtual pixels: its center and width (`None`: the middle of the
    /// screen; the start menu's is where its first choice lands).
    fn loader_place(&self) -> Option<[f32; 3]> {
        None
    }

    /// What the first press focuses on a screen that defers its focus
    /// ([`Screen::defer_initial_focus`]), where it is not the first shown
    /// control (the multiplayer home's first entry that opens something,
    /// past those Coming soon).
    fn first_focus(&self) -> Option<String> {
        None
    }

    /// The screen may show the shared header and footer, the bars
    /// (`screens::header`, `screens::footer`, their parts given
    /// [`crate::ui::BARS_ON`] and its kin by `screens::transitions`): from
    /// one such screen to another they stay put, only what is in them
    /// changing, rather than leaving and coming in again. Whether a build
    /// has them is read from its tree ([`crate::ui::has_bars`]); this
    /// says ahead, before the screen is built, whether it may.
    fn shared_bars(&self) -> bool {
        false
    }

    /// Whether its bars show now (true by default): a screen that hides
    /// its own (the credits' roll while it rolls) says no, so that the
    /// next screen's bars slide in rather than stand there at once
    /// ([`Self::shared_bars`]).
    fn bars_shown(&self) -> bool {
        true
    }

    /// Whether the pointer is hidden over it now (the credits' roll while
    /// it rolls): the theme's pointer not drawn, and the shell told to
    /// hide the system's.
    fn hides_pointer(&self) -> bool {
        false
    }

    /// Leaving this screen asks first (a multiplayer room whose leaving
    /// costs something, `screens::room::ask_leave`): its Back opens the
    /// question and stays. A shell lets nothing take the player off it
    /// unasked ([`crate::Ui::guards_leaving`]): the web keeps a history
    /// entry over its route so the browser's Back reaches the screen
    /// instead of navigating away, and warns before the tab closes;
    /// desktop tells the screens when its window is asked to close
    /// ([`crate::ui::CLOSE_REQUESTED`]) and closes only once they say.
    fn guards_leaving(&self) -> bool {
        false
    }

    /// Steps of its own the browser's Back goes back through before it
    /// leaves the screen (Settings' section over its home: one): the web
    /// keeps a history entry over its route for each, and the browser's
    /// Back reaches the screen as the menu's Back
    /// ([`crate::Ui::back_steps`]).
    fn back_steps(&self) -> usize {
        0
    }

    /// The part whose activation opens Settings from this screen, as its
    /// own button or link does (song select's footer link, the start
    /// menu's choice): what the settings shortcut and the Mac's menu item
    /// activate ([`crate::Ui::open_settings`]). `None`: Settings does not
    /// open from here (a play, the editor, Settings itself).
    fn settings_target(&self) -> Option<String> {
        None
    }

    /// A screen opened over another that the one under it may ask to
    /// leave ([`Cx::surface`]: Options, the pages, opened over a room's
    /// song select when the room's stage is due): its own Back leaves it
    /// as the player's would. Not a play, its prompt or its results.
    fn yields(&self) -> bool {
        false
    }

    /// A step in progress here that a notice from outside the screens
    /// must not open over (a control being bound: the notice would take
    /// the press meant for the binding, and going where it leads would
    /// cancel it): such a notice waits until this screen is gone
    /// ([`Cx::notices_wait`], [`crate::Ui::notices_wait`]; a room's
    /// stage due, `screens::room::DueDialog`).
    fn holds_notices(&self) -> bool {
        false
    }

    /// The named actors focus moves between, in order (the first is
    /// focused when the screen comes in), with any explicit neighbours.
    fn focusables(&self) -> Vec<Focusable> {
        Vec::new()
    }

    /// Keep dedicated controller Start distinct from Confirm on this screen.
    fn separate_controller_start(&self) -> bool {
        false
    }

    /// Whether, on top, it takes keys and controllers' controls as they
    /// are ([`Input::Raw`]) instead of as menu actions: binding them.
    /// Pointers still come as gestures.
    fn raw_input(&self) -> bool {
        false
    }

    /// The chrome's ([`crate::Ui::push_chrome`]): how much of the top of
    /// the screen it takes (virtual pixels), which every other layer is
    /// laid out below.
    fn reserve(&self) -> f32 {
        0.0
    }

    /// The chrome's: where the other layers are shown, smaller, as a
    /// picture of them in a frame it draws around them (the announcer
    /// studio's scenes); `None`: as usual. Asked each frame, so it may
    /// move (a frame coming in or going).
    fn stage(&self) -> Option<Stage> {
        None
    }

    /// Where `what` (song select's chart's level, the results' grade) is
    /// on this screen, for the mark drawn around it ([`crate::Ui::mark`]);
    /// `None`: not here.
    fn spot(&self, what: Mark) -> Option<Spot> {
        let _ = what;
        None
    }

    /// The pointer's look over `target`, where the screen takes taps on
    /// what is not focusable (a row's choices, a slider) or types (a text
    /// field); `None` leaves it to the core: a pointer over a focusable
    /// actor or a list's item, the default elsewhere.
    fn cursor(&self, target: &crate::hit::Target) -> Option<crate::request::Cursor> {
        let _ = target;
        None
    }

    /// The pointer previewed over `target` in place of the player's own
    /// (round PX-J: the Cursor chooser's tiles): asked with every hover,
    /// so it lasts only while the pointer is there and this screen takes
    /// the hover.
    fn pointer_preview(&self, target: &crate::hit::Target) -> Option<crate::cursor::Preview> {
        let _ = target;
        None
    }

    /// The chrome's: whether a pointer on `target` goes on to what is
    /// under it (a line that only informs, such as the devices' toast,
    /// must not swallow taps on the screen's footer).
    fn lets_through(&self, target: &crate::hit::Target) -> bool {
        let _ = target;
        false
    }
}

/// What a screen asks for while handling a call.
pub(crate) enum Op {
    Request(UiRequest),
    Push(Box<dyn Screen>),
    Replace(Box<dyn Screen>),
    Overlay {
        screen: Box<dyn Screen>,
        modal: bool,
    },
    Close {
        cancel: bool,
    },
    Broadcast(Message),
    Focus(String),
    BeginText {
        name: String,
        text: String,
        hints: InputHints,
    },
    SetText(String),
    EndText,
    EnterChrome,
    /// The screens over this one leave ([`Cx::surface`]).
    Surface,
    /// A dialog over the current screen, whichever it is
    /// ([`Cx::overlay_current`]).
    OverlayCurrent(Box<dyn Screen>),
    /// Every screen built again ([`Cx::rebuild_screens`]).
    RebuildAll,
    SetControls {
        controls: ddi_engine::ControlBindings,
        styles: std::collections::BTreeMap<String, crate::controller_hints::Style>,
    },
}

/// A screen's way to the [`crate::Ui`] during a call.
pub struct Cx {
    pub(crate) ops: Vec<Op>,
    textures: std::rc::Rc<std::cell::RefCell<crate::textures::TextureTable>>,
    gesture: bool,
    viewport: Viewport,
    time: f64,
    clock: f64,
    /// The wall clock ([`crate::Ui::set_wall_ms`]).
    pub(crate) wall_ms: Option<u64>,
    pub(crate) input_time: Option<f64>,
    focused: Option<String>,
    /// The menu action being handled came from a keyboard key.
    pub(crate) menu_key: bool,
    /// Entrances are held for the web's loader ([`crate::Ui::hold_entrances`]).
    pub(crate) holding: bool,
    pub(crate) menu_source: Option<crate::nav::Source>,
    /// ... or from a controller.
    pub(crate) menu_pad: bool,
    /// Shift is held ([`Cx::shift`]).
    pub(crate) shift: bool,
    /// The last input was a key or a pad's (not a pointer).
    pub(crate) by_keys: bool,
    pub(crate) current_screen: bool,
    /// Every screen over this one yields ([`Cx::covered_by_yielding`]).
    pub(crate) yielding_over: bool,
    /// A dialog is up over this screen ([`Cx::dialog_over`]).
    pub(crate) dialog_over: bool,
    /// When the UI last handled an input ([`Cx::last_input`]).
    pub(crate) last_input: f64,
    /// When a person last did something ([`Cx::activity`]).
    pub(crate) activity: f64,
    pub(crate) notices_wait: bool,
    /// The screen is coming in still ([`Cx::entering`]).
    pub(crate) entering: bool,
    pub(crate) hints: std::rc::Rc<crate::controller_hints::Hints>,
    /// The controllers a control of which is held ([`Cx::held_pads`]).
    pub(crate) held_pads: Vec<String>,
}

impl Cx {
    pub(crate) fn new(
        gesture: bool,
        viewport: Viewport,
        time: f64,
        clock: f64,
        focused: Option<String>,
        textures: std::rc::Rc<std::cell::RefCell<crate::textures::TextureTable>>,
    ) -> Cx {
        Cx {
            ops: Vec::new(),
            textures,
            gesture,
            viewport,
            time,
            clock,
            wall_ms: None,
            input_time: None,
            focused,
            menu_key: false,
            holding: false,
            menu_source: None,
            menu_pad: false,
            shift: false,
            by_keys: false,
            current_screen: true,
            yielding_over: false,
            dialog_over: false,
            last_input: 0.0,
            activity: f64::NEG_INFINITY,
            notices_wait: false,
            entering: false,
            hints: std::rc::Rc::default(),
            held_pads: Vec::new(),
        }
    }

    /// What controller hints are drawn from: the bindings, the pads and
    /// the input the player last used ([`crate::Ui::hints`]).
    pub fn hints(&self) -> &crate::controller_hints::Hints {
        &self.hints
    }

    /// The controllers (their ids) a control of which is held now
    /// ([`crate::Ui::held_pads`]; round PB).
    pub fn held_pads(&self) -> &[String] {
        &self.held_pads
    }

    /// The hints, to keep (a screen whose state is published outside a
    /// call, refreshed on [`crate::controller_hints::CHANGED`]).
    pub fn hints_rc(&self) -> std::rc::Rc<crate::controller_hints::Hints> {
        self.hints.clone()
    }

    /// The controller bindings changed (Options, a bind): the UI's menus
    /// follow them after this call.
    pub fn set_controls(
        &mut self,
        controls: ddi_engine::ControlBindings,
        styles: std::collections::BTreeMap<String, crate::controller_hints::Style>,
    ) {
        self.ops.push(Op::SetControls { controls, styles });
    }

    /// This is the foremost screen, not covered by another screen or leaving.
    /// Dialogs and app chrome do not change the owning screen.
    pub fn is_current_screen(&self) -> bool {
        self.current_screen
    }

    /// This screen is under other screens, each of which may be asked to
    /// leave ([`Screen::yields`]): [`Cx::surface`] would bring it back.
    pub fn covered_by_yielding(&self) -> bool {
        self.yielding_over
    }

    /// A dialog (an overlay, a chooser, a dial) is up over this screen,
    /// not leaving: what the screen would say or open by itself waits
    /// for it.
    pub fn dialog_over(&self) -> bool {
        self.dialog_over
    }

    /// A screen or a dialog up now is in a step a notice must not open
    /// over ([`Screen::holds_notices`]): a notice waits.
    pub fn notices_wait(&self) -> bool {
        self.notices_wait
    }

    /// Opens a dialog over the current screen, whichever it is (this
    /// one may be under it): it is that screen's, and goes with it.
    pub fn overlay_current(&mut self, screen: impl Screen + 'static) {
        self.ops.push(Op::OverlayCurrent(Box::new(screen)));
    }

    /// The screens over this one leave, one after the other, each by its
    /// own Back (its dialogs closed first), until this one is the current
    /// screen again; given up where one of them does not go.
    pub fn surface(&mut self) {
        self.ops.push(Op::Surface);
    }

    /// This screen is coming in still (its entrance playing): a tree
    /// built again meanwhile goes on coming in (`screens::relaid`); one
    /// built at rest stands as it is, whatever else moves in it (a
    /// button's press).
    pub fn entering(&self) -> bool {
        self.entering
    }

    /// Whether the screens' entrances are held for the web's loader to
    /// fade ([`crate::Ui::hold_entrances`]): a tree laid out again keeps
    /// its parts unseen (`screens::relaid`), and a part standing in
    /// place stays so.
    pub fn holding(&self) -> bool {
        self.holding
    }

    /// Whether the player last used keys or a pad (the focus ring shows),
    /// not a pointer: key hints are worth showing then.
    pub fn by_keys(&self) -> bool {
        self.by_keys
    }

    /// Physical source of the menu press, for directional gesture ownership.
    pub fn menu_source(&self) -> Option<&crate::nav::Source> {
        self.menu_source.as_ref()
    }

    /// Whether this menu action came from the keyboard.
    pub fn menu_from_keyboard(&self) -> bool {
        self.menu_key
    }

    /// Whether the menu action being handled (and the activation it
    /// made) came from a controller: on the web its press may count as a
    /// gesture yet start no audio (WebKit; a context a poll made may stay
    /// suspended).
    pub fn menu_from_pad(&self) -> bool {
        self.menu_pad
    }

    /// Whether Shift is held, as the last key event said (a finer step
    /// for a menu's Left and Right: a dial's, round ST4).
    pub fn shift(&self) -> bool {
        self.shift
    }

    /// Whether this call comes from a user gesture: requests that need one
    /// ([`UiRequest::needs_gesture`]) are carried out now; outside one they
    /// are refused ([`Input::NeedsGesture`]).
    pub fn in_gesture(&self) -> bool {
        self.gesture
    }

    pub fn viewport(&self) -> &Viewport {
        &self.viewport
    }

    /// Seconds since the UI started: its updates, and the shell's idle
    /// waits it was told of ([`crate::Ui::idle_for`]).
    /// Timestamp of the current controller edge, in seconds on the host clock.
    pub fn input_time(&self) -> Option<f64> {
        self.input_time
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    /// When the UI last handled an input, on [`Cx::time`]'s clock: any
    /// key, press, move, wheel or touch, not the window's focus or size
    /// (the credits' roll pauses for it).
    pub fn last_input(&self) -> f64 {
        self.last_input
    }

    /// When a person last did something, on [`Cx::time`]'s clock: a
    /// press (a key, a button, the mouse, a finger), a wheel, typing, or
    /// the mouse moved further than the look's `Pointer.Activity`
    /// virtual pixels within `Pointer.ActivityTime` seconds; never a
    /// release, nor a mouse's slightest move (the credits' roll stops
    /// for it, round CR1b). Never before the first.
    pub fn activity(&self) -> f64 {
        self.activity
    }

    /// The shell's clock in seconds ([`crate::Ui::set_clock`]): one the
    /// screens share, so the live art's paint (the title's, the header's
    /// wordmark's) keeps its phase from screen to screen, and from the
    /// web page's loader (its title runs on the same clock) to the first
    /// screen. The UI's own time where the shell gave none.
    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// The wall clock, ms since the Unix epoch ([`crate::Ui::set_wall_ms`]),
    /// which rooms, audience seats and the sign-in are ticked on; where
    /// the shell gives none (a test), [`Cx::clock`]'s in ms.
    pub fn wall_ms(&self) -> u64 {
        self.wall_ms
            .unwrap_or_else(|| (self.clock * 1000.0).max(0.0) as u64)
    }

    /// The name of this screen's focused actor.
    pub fn focused(&self) -> Option<&str> {
        self.focused.as_deref()
    }

    /// The actor texture id of the image at `source` drawn at most `side`
    /// virtual pixels long ([`crate::textures`]).
    pub fn texture(&mut self, source: &str, side: f32) -> u32 {
        self.textures.borrow_mut().id(source, side)
    }

    /// The actor texture id of the atlas at `source`, its parts drawn as if
    /// the whole were `side` virtual pixels long
    /// ([`crate::textures::TextureSource::atlas`]).
    pub fn atlas_texture(&mut self, source: &str, side: f32) -> u32 {
        self.textures.borrow_mut().atlas(source, side)
    }

    /// A cached Gaussian-blurred copy, decoded at most `side` physical
    /// pixels long, independent of the display scale. Sharp uses stay sharp.
    pub fn blurred_texture(&mut self, source: &str, side: f32) -> u32 {
        self.textures.borrow_mut().blurred(source, side)
    }

    pub fn request(&mut self, r: UiRequest) {
        self.ops.push(Op::Request(r));
    }

    /// Pushes a screen over this one (this one stays, under it).
    pub fn push(&mut self, screen: impl Screen + 'static) {
        self.ops.push(Op::Push(Box::new(screen)));
    }

    /// This screen leaves (its `Off` and `Out`), then `screen` comes in.
    pub fn replace(&mut self, screen: impl Screen + 'static) {
        self.ops.push(Op::Replace(Box::new(screen)));
    }

    /// Opens a popup (not modal: input it leaves goes on to the screen
    /// under it) or a dialog (modal: input stays inside, focus too).
    pub fn overlay(&mut self, screen: impl Screen + 'static, modal: bool) {
        self.ops.push(Op::Overlay {
            screen: Box::new(screen),
            modal,
        });
    }

    /// This screen or overlay leaves, with its `Off` and `Out` (going on)
    /// or, with `cancel`, its `Cancel` (backing out).
    pub fn close(&mut self, cancel: bool) {
        self.ops.push(Op::Close { cancel });
    }

    /// Broadcasts a message to every screen shown, once this call returns.
    /// Builds every screen again as it is, without a transition, once
    /// this call is over: what they say changed (the UI's language,
    /// `ddi_l10n::choose`).
    pub fn rebuild_screens(&mut self) {
        self.ops.push(Op::RebuildAll);
    }

    pub fn broadcast(&mut self, message: Message) {
        self.ops.push(Op::Broadcast(message));
    }

    /// Focuses this screen's actor `name`.
    pub fn focus(&mut self, name: impl Into<String>) {
        self.ops.push(Op::Focus(name.into()));
    }

    /// The menu's focus goes up past this screen's top: to the app's
    /// chrome (its notices), when it has something to focus. The
    /// screen's own focus stays where it is and is given back on Down,
    /// Back or F2. A screen calls it on a fresh Up at its top, instead of
    /// letting the menu's default move the focus to whatever lies above.
    pub fn enter_chrome(&mut self) {
        self.ops.push(Op::EnterChrome);
    }

    /// Starts typing into the text actor `name` of this screen, holding
    /// `text`: the shell is asked to start its text input (inside the
    /// gesture: a phone's keyboard opens only then), and the UI shows the
    /// field's text, caret, selection and composition on that actor.
    pub fn begin_text(&mut self, name: impl Into<String>, text: &str, hints: InputHints) {
        self.ops.push(Op::BeginText {
            name: name.into(),
            text: text.into(),
            hints,
        });
    }

    /// Replaces the text being typed (an autocomplete picked, cleared).
    pub fn set_text(&mut self, text: &str) {
        self.ops.push(Op::SetText(text.into()));
    }

    /// Stops typing.
    pub fn end_text(&mut self) {
        self.ops.push(Op::EndText);
    }
}
