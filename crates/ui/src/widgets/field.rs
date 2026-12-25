//! A text field and the popup list under it (autocomplete).
//!
//! The field is one named frame holding its box and its text actor
//! (`<name>.Text`), so a press on either is inside it (the Ui ends typing
//! on a press elsewhere). Start or a tap starts typing
//! ([`crate::Cx::begin_text`]).
//!
//! The popup lists suggestions for what is typed, from the screen's
//! function (a library's, `ddi_library::suggest`). It is an overlay layer
//! the field's screen owns ([`crate::Cx::overlay`]), so it lies over
//! everything of the screen and leaves with it, drawn as large as the
//! field is there (a phone held upright zooms its screens); its items are
//! `<name>.Item<i>`. It opens under the field, or over it when it would
//! pass the visible bottom (the shell's size is the visible area: a
//! phone's keyboard shrinks it), with the rows that fit there. It shows
//! only while something is typed and nothing is being composed (an IME's
//! candidates would cover it and its keys are the IME's): Up and Down move
//! through it, Enter takes the highlighted one (else submits what is
//! typed), Escape closes it (a second Escape stops typing), a tap takes
//! one. A screen with a field
//! hands it its messages ([`SearchField::message`]): that is how a tap on
//! the popup comes back.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::{Actor, Kind};

use crate::gesture::Gesture;
use crate::hit;
use crate::look::{self, Look, Plain, Spec, call};
use crate::message::{Message, Param};
use crate::request::{Cursor, InputHints};
use crate::screen::{Cx, Handled, Input, Screen, TextChange};
use crate::widgets::{part, play, set_text};

/// The message the popup sends its screen when an item is tapped
/// (`Field`: the field's name, `Item`: which).
pub const PICK_MESSAGE: &str = "FieldPick";

/// What happened to the field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldEvent {
    /// The text was typed into.
    Changed(String),
    /// Enter, or a suggestion taken (by Enter or a tap).
    Submitted(String),
}

/// What the popup shows, shared by the field and its layer.
#[derive(Default)]
struct PopupState {
    items: Vec<(String, String)>,
    highlight: Option<usize>,
    open: bool,
    /// Its layer is up.
    layer: bool,
    /// The field's size before its zoom, and the zoom it is drawn at.
    size: [f32; 2],
    zoom: f32,
    /// The middle of its top on the screen.
    at: [f32; 2],
    dirty: bool,
}

pub struct SearchField {
    pub name: String,
    pub hint: String,
    pub centre: [f32; 2],
    pub size: [f32; 2],
    pub hints: InputHints,
    pub text: String,
    /// Popup rows at most.
    pub max_items: usize,
    pub suggestions: Vec<(String, String)>,
    /// The popup's look (the field's own is the one `build` is given).
    pub look: Rc<dyn Look>,
    popup: Rc<RefCell<PopupState>>,
    typing: bool,
}

impl SearchField {
    pub fn new(name: &str, hint: &str, centre: [f32; 2], size: [f32; 2]) -> SearchField {
        SearchField {
            name: name.into(),
            hint: hint.into(),
            centre,
            size,
            hints: InputHints::default(),
            text: String::new(),
            max_items: 6,
            suggestions: Vec::new(),
            look: Rc::new(Plain),
            popup: Rc::default(),
            typing: false,
        }
    }

    /// A text cursor over the field ([`Screen::cursor`] of the screen it
    /// is in).
    pub fn cursor(&self, target: &hit::Target) -> Option<Cursor> {
        target.within(&self.name).then_some(Cursor::Text)
    }

    pub fn text_actor(&self) -> String {
        format!("{}.Text", self.name)
    }

    /// Whether it is being typed into: from its activation until its
    /// Escape, a blur, [`SearchField::stop`] or a refusal.
    pub fn typing(&self) -> bool {
        self.typing
    }

    pub fn popup_open(&self) -> bool {
        self.popup.borrow().open
    }

    /// The suggestions the popup shows, a row each: those that fit, none
    /// while it is closed.
    pub fn popup_rows(&self) -> Vec<String> {
        let s = self.popup.borrow();
        let rows = s.items.iter().filter(|_| s.open);
        rows.map(|(text, _)| text.clone()).collect()
    }

    pub fn highlight(&self) -> Option<usize> {
        self.popup.borrow().highlight
    }

    pub fn build(&self, look: &dyn Look) -> Actor {
        self.build_at(look, self.centre, self.size)
    }

    /// Its actor at `centre`, `size` rather than its own: a field in a
    /// column that scrolls, placed as the column lays it out.
    pub fn build_at(&self, look: &dyn Look, centre: [f32; 2], size: [f32; 2]) -> Actor {
        let [w, h] = size;
        let mut a = look::component(look, "TextField", &Spec::new(size, &self.hint));
        a.name = self.name.clone();
        call(&mut a, "xy", &[centre[0], centre[1]]);
        let mut text = look::text_in(
            &look::font(look),
            &self.text_actor(),
            &self.text,
            (h * 0.45).clamp(12.0, 22.0),
            look::color(look, "Text"),
        );
        call(&mut text, "x", &[-w / 2.0 + 10.0]);
        call(&mut text, "halign", &[0.0]);
        if let Kind::Frame(children) = &mut a.kind {
            children.push(text);
        }
        self.show_hint(&mut a);
        a
    }

    fn show_hint(&self, root: &mut Actor) {
        if let Some(a) = hit::find_mut(root, &self.name)
            && let Some(hint) = part(a, "Hint")
        {
            hint.visible = self.text.is_empty() && !self.typing;
        }
    }

    /// Opens (or updates) the popup with `self.suggestions`, as many as
    /// fit, under the field as it is on the screen, or over it when they
    /// would pass the visible bottom.
    fn open(&mut self, root: &Actor, cx: &mut Cx) {
        let [zoom, _, _, _, x, y] = hit::find(root, &self.name)
            .and_then(|p| hit::transform_of(root, &hit::IDENTITY, &p))
            .unwrap_or(hit::IDENTITY);
        let half = self.size[1] / 2.0 * zoom;
        let (above, below) = (y - half - POPUP_GAP, y + half + POPUP_GAP);
        let row = row_height(self.size) * zoom;
        let fit = |room: f32| (room / row).max(0.0) as usize;
        let (over, under) = (fit(above), fit(cx.viewport().screen.height - below));
        let mut s = self.popup.borrow_mut();
        s.items = self.suggestions.clone();
        let flips = under < s.items.len().min(over);
        s.items.truncate(if flips { over } else { under });
        s.highlight = None;
        s.open = !s.items.is_empty();
        s.size = self.size;
        s.zoom = zoom;
        let up = s.items.len() as f32 * row;
        s.at = [x, if flips { above - up } else { below }];
        s.dirty = true;
        if s.open && !s.layer {
            s.layer = true;
            drop(s);
            cx.overlay(
                Popup {
                    field: self.name.clone(),
                    state: self.popup.clone(),
                    look: self.look.clone(),
                },
                false,
            );
        }
    }

    /// Closes the popup (a controller's Back, as Escape's first press);
    /// whether it was open.
    pub fn close_popup(&mut self) -> bool {
        let open = self.popup_open();
        self.close();
        open
    }

    /// Typing stopped by the screen (a controller's button rather than
    /// a key): the text kept, the popup closed.
    pub fn stop(&mut self, root: &mut Actor, cx: &mut Cx) {
        self.close();
        if self.typing {
            self.typing = false;
            cx.end_text();
        }
        set_text(root, &self.text_actor(), &self.text.clone());
        self.show_hint(root);
    }

    /// Typing could not start (no gesture for the platform's field).
    pub fn refused(&mut self, root: &mut Actor) {
        self.typing = false;
        self.show_hint(root);
    }

    fn close(&mut self) {
        let mut s = self.popup.borrow_mut();
        s.open = false;
        s.highlight = None;
        s.dirty = true;
    }

    /// Takes suggestion `i`: it becomes the text, typed into the
    /// platform's field too.
    fn take(&mut self, i: usize, root: &mut Actor, cx: &mut Cx) -> Option<FieldEvent> {
        let (s, _) = self.popup.borrow().items.get(i)?.clone();
        self.text = s.clone();
        cx.set_text(&s);
        set_text(root, &self.text_actor(), &s);
        self.close();
        Some(FieldEvent::Submitted(s))
    }

    /// A message for the screen: a tap on the popup.
    pub fn message(&mut self, m: &Message, root: &mut Actor, cx: &mut Cx) -> Option<FieldEvent> {
        if m.name != PICK_MESSAGE || m.str("Field") != Some(self.name.as_str()) {
            return None;
        }
        self.take(m.int("Item")? as usize, root, cx)
    }

    /// An input. `suggest` gives the suggestions (text, a note such as
    /// "artist") for what is typed.
    pub fn input(
        &mut self,
        input: &Input,
        root: &mut Actor,
        cx: &mut Cx,
        suggest: &dyn Fn(&str) -> Vec<(String, String)>,
    ) -> (Handled, Option<FieldEvent>) {
        match input {
            Input::Activate { name } if *name == self.name => {
                self.typing = true;
                cx.begin_text(self.text_actor(), &self.text, self.hints);
                self.show_hint(root);
                (Handled::Yes, None)
            }
            Input::Text {
                name,
                change,
                field,
            } if *name == self.text_actor() => {
                self.text = field.text().to_string();
                match change {
                    TextChange::Edited => {
                        if field.is_composing() || self.text.trim().is_empty() {
                            self.close();
                        } else {
                            self.suggestions = suggest(&self.text);
                            self.suggestions.truncate(self.max_items);
                            if self.suggestions.is_empty() {
                                self.close();
                            } else {
                                self.open(root, cx);
                            }
                        }
                        (Handled::Yes, Some(FieldEvent::Changed(self.text.clone())))
                    }
                    TextChange::Moved => (Handled::Yes, None),
                    TextChange::Submit => {
                        let pick = {
                            let s = self.popup.borrow();
                            s.highlight.filter(|_| s.open)
                        };
                        if let Some(i) = pick {
                            let e = self.take(i, root, cx);
                            return (Handled::Yes, e);
                        }
                        self.close();
                        (Handled::Yes, Some(FieldEvent::Submitted(self.text.clone())))
                    }
                    TextChange::Cancel => {
                        if self.popup_open() {
                            self.close();
                        } else {
                            self.typing = false;
                            cx.end_text();
                            set_text(root, &self.text_actor(), &self.text.clone());
                            self.show_hint(root);
                        }
                        (Handled::Yes, None)
                    }
                    TextChange::Blurred => {
                        self.typing = false;
                        set_text(root, &self.text_actor(), &self.text.clone());
                        self.close();
                        self.show_hint(root);
                        (Handled::Yes, None)
                    }
                }
            }
            Input::Key(k) if self.popup_open() && k.down && !k.composing => {
                let mut s = self.popup.borrow_mut();
                let n = s.items.len();
                if n == 0 {
                    return (Handled::No, None);
                }
                let h = match (k.key.as_str(), s.highlight) {
                    ("ArrowDown", None) => 0,
                    ("ArrowDown", Some(i)) => (i + 1) % n,
                    ("ArrowUp", None | Some(0)) => n - 1,
                    ("ArrowUp", Some(i)) => i - 1,
                    _ => return (Handled::No, None),
                };
                s.highlight = Some(h);
                s.dirty = true;
                (Handled::Yes, None)
            }
            _ => (Handled::No, None),
        }
    }
}

/// Between the field and its popup, on the screen.
const POPUP_GAP: f32 = 2.0;

/// How high a row of the popup of a field of `size` is, before its zoom.
fn row_height(size: [f32; 2]) -> f32 {
    size[1] * 0.85
}

/// The popup's layer.
struct Popup {
    field: String,
    state: Rc<RefCell<PopupState>>,
    look: Rc<dyn Look>,
}

impl Popup {
    fn item(&self, i: usize) -> String {
        format!("{}.Item{i}", self.field)
    }
}

impl Screen for Popup {
    /// A pointer over the suggestions.
    fn cursor(&self, target: &hit::Target) -> Option<Cursor> {
        let item = format!("{}.Item", self.field);
        target
            .chain
            .iter()
            .any(|n| n.starts_with(&item))
            .then_some(Cursor::Pointer)
    }

    fn name(&self) -> &str {
        "popup"
    }

    /// Its rows are built with what they show ([`Popup::update`]).
    fn build(&mut self, _cx: &mut Cx) -> Actor {
        Actor::new(Kind::Frame(Vec::new()))
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        let mut s = self.state.borrow_mut();
        if !s.open {
            if s.layer {
                s.layer = false;
                cx.close(false);
            }
            return;
        }
        if !std::mem::take(&mut s.dirty) {
            return;
        }
        let row = row_height(s.size);
        let rows = s.items.iter().enumerate().map(|(i, (text, note))| {
            let spec = Spec::new([s.size[0], row - 2.0], "");
            let mut it = look::component(&*self.look, "Popup.Item", &spec);
            it.name = self.item(i);
            call(&mut it, "xy", &[0.0, row * (i as f32 + 0.5)]);
            set_text(&mut it, "Text", text);
            set_text(&mut it, "Note", note);
            let lit = s.highlight == Some(i);
            play(&mut it, if lit { "Select" } else { "Deselect" });
            it
        });
        let mut list = Actor::new(Kind::Frame(rows.collect()));
        call(&mut list, "xy", &s.at);
        call(&mut list, "zoom", &[s.zoom]);
        root.kind = Kind::Frame(vec![list]);
    }

    fn input(&mut self, input: &Input, _root: &mut Actor, cx: &mut Cx) -> Handled {
        if let Input::Pointer {
            target: Some(t),
            gesture: Gesture::Tap,
            ..
        } = input
        {
            let prefix = format!("{}.Item", self.field);
            if let Some(i) = t
                .chain
                .iter()
                .find_map(|n| n.strip_prefix(&prefix)?.parse::<i64>().ok())
            {
                cx.broadcast(
                    Message::new(PICK_MESSAGE)
                        .with("Field", Param::Str(self.field.clone()))
                        .with("Item", Param::Int(i)),
                );
            }
            return Handled::Yes;
        }
        Handled::No
    }
}
