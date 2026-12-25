//! What widgets look like, behind a small seam (plan `ui-core`,
//! P6): a widget asks the [`Look`] for its component by name (`Button`,
//! `List.Row`, `Toggle`, …) and gets actors back; a look that has no such
//! component falls back to [`Plain`], the built-in dark look, as noteskins
//! fall back to `default`. Widgets never draw themselves: they move,
//! show and fill the component's named parts and play commands on it
//! (`GainFocus`, `LoseFocus`, `Press`, `Release`, `Select`, `Deselect`,
//! `On`, `Off`), as StepMania's screens drive a theme's actors. A theme
//! (step 5) is a `Look` whose components carry its art and commands.
//!
//! Parts by component (the names widgets look for inside it; a look may
//! add others):
//!
//! - `Button`: `Plate`, `Label`.
//! - `Toggle`: `Plate`, `Label`, `Box`, `Mark`.
//! - `OptionRow.Cursor`: under an option row's chosen choice.
//! - `List.Row`: `Plate`, `Banner` (a sprite the row's image is put on, a
//!   placeholder until it loads), `Title`, `Subtitle`; `List.Header`:
//!   `Plate`, `Title`; `List.Bar`: `Track`, `Thumb`.
//! - `TextField`: `Box`, `Hint` (the text actor is the widget's);
//!   `Popup.Item`: `Plate`, `Text`, `Note`.
//! - `Panel`: `Plate`, `Title`.
//!
//! - The theme's screens ask for more (`SongList.Row`, `StyleTab`,
//!   `ChartLadder.Row`, …), listed in [`crate::screens`], each falling
//!   back to one of these.
//!
//! A look also gives named colors, font stacks by role (`Text`,
//! `Numbers`), the wheel's curve and named metrics (a region's place, a
//! timing, an amount: [`Look::metric`]), which screens read with their
//! own defaults.
//!
//! Sizes are virtual pixels; components are centered on their origin,
//! except list rows and headers, whose origin is their top left.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use ddi_actor::commands::{Arg, Call, parse};
use ddi_actor::text::TextStyle;
use ddi_actor::{Actor, Kind, Problems, Rgba, Sprite, Text};

/// What a component is built for.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub size: [f32; 2],
    /// Its label or first text.
    pub text: String,
    /// More texts some components take.
    pub items: Vec<String>,
    /// Explicit key identities or custom printing for `KeyHint`.
    pub keycaps: Vec<crate::keycaps::Keycap>,
    /// Plain text before `KeyHint`'s caps, such as a repeat count.
    pub key_prefix: String,
}

impl Spec {
    pub fn new(size: [f32; 2], text: impl Into<String>) -> Spec {
        Spec {
            size,
            text: text.into(),
            items: Vec::new(),
            keycaps: Vec::new(),
            key_prefix: String::new(),
        }
    }

    /// Typed keycaps; also supplies plain labels to older looks via `items`.
    pub fn with_keycaps(
        mut self,
        keycaps: impl IntoIterator<Item = crate::keycaps::Keycap>,
    ) -> Spec {
        self.keycaps = keycaps.into_iter().collect();
        self.items = self
            .keycaps
            .iter()
            .map(crate::keycaps::Keycap::label)
            .collect();
        self
    }

    /// With `items`.
    pub fn with_items(mut self, items: impl IntoIterator<Item = impl Into<String>>) -> Spec {
        self.items = items.into_iter().map(Into::into).collect();
        self
    }
}

/// Where a wheel puts a row `distance` rows from the selected one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelPlace {
    /// Moved right, virtual pixels.
    pub x: f32,
    /// Moved down (up when negative), virtual pixels: room around a
    /// selected row drawn larger.
    pub y: f32,
    pub zoom: f32,
    pub alpha: f32,
}

/// A screen's look and its current motion preference, shared with overlays.
pub struct Presentation<'a> {
    pub look: &'a dyn Look,
    pub reduced_motion: bool,
    pub cursor: (crate::state::settings::CursorStyle, f32),
}

/// A shell's loader bar, drawn over the first screen while the app
/// readies it ([`Ui::set_loader_bar`](crate::Ui::set_loader_bar)): how
/// wide it is, how much is done (0 to 1) and the paint's clock (seconds;
/// 0 under reduced motion).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoaderBar {
    pub width: f32,
    pub progress: f32,
    pub seconds: f64,
}

/// A look: components by name.
pub trait Look {
    /// The loader's bar, centered on its place: `None` draws none.
    fn loader_bar(&self, _bar: &LoaderBar) -> Option<Actor> {
        None
    }

    /// Component `name` built for `spec`; `None` to use the plain one.
    fn component(&self, _name: &str, _spec: &Spec) -> Option<Actor> {
        None
    }

    /// An image for a component: the screen binds it to the component's sprites.
    fn image(&self, _name: &str) -> Option<&str> {
        None
    }

    /// The longest side component `name`'s image would have, drawn whole at
    /// the scale of the largest of its parts on a component `size` big: an
    /// atlas kept that long has a pixel for each it is drawn on, whatever
    /// part of it shows. `None` where the look does not say.
    fn image_side(&self, _name: &str, _size: [f32; 2]) -> Option<f32> {
        None
    }

    /// Update a look-owned component at a screen's elapsed animation time.
    /// The host holds this clock still for reduced motion and preserves it on
    /// resize. Return true when the component wants continuous frames.
    fn animate_component(
        &self,
        _name: &str,
        _actor: &mut Actor,
        _size: [f32; 2],
        _seconds: f64,
    ) -> bool {
        false
    }

    /// Moves parts whose place depends on text measured just now (a
    /// value wider than the room its design gives it): after a frame
    /// measured a screen's changed text, before it is drawn. A run whose
    /// room it changes it measures again with `measure`.
    fn place_measured(&self, _root: &mut Actor, _measure: &mut dyn ddi_actor::text::TextMeasure) {}

    /// Update a single active-element decoration. `None` clears it on a
    /// covered layer. Return true when the current decoration wants frames.
    fn active_element(&self, _root: &mut Actor, _target: Option<&str>, _seconds: f64) -> bool {
        false
    }

    /// Cursor-only overlay, drawn last by the UI, outside all hit trees.
    /// Sprite names resolve through `image`; a look without pointer art keeps
    /// the system cursor. The UI owns its input, charge and feedback clock.
    fn pointer(&self, _spec: &crate::cursor::Spec) -> Option<Actor> {
        None
    }

    /// A named color (`Graph.Line`, `Graph.Bar`, `Text`, `Accent`, …).
    fn color(&self, _name: &str) -> Option<Rgba> {
        None
    }

    /// The font stack.
    fn font(&self) -> Option<Arc<str>> {
        None
    }

    /// Where wheel-style list `list` puts a row `distance` rows from the
    /// selected one.
    fn wheel(&self, _list: &str, _distance: f32) -> Option<WheelPlace> {
        None
    }

    /// Applies continuous emphasis around the wheel's visual focus. Returns
    /// true when it replaces the row's Select/Deselect commands.
    fn wheel_focus(&self, _list: &str, _row: &mut Actor, _width: f32, _weight: f32) -> bool {
        false
    }

    /// How far open wheel-style list `list`'s room for its selected row is
    /// now, `0..=1`: a screen closes it while the list flicks past rows
    /// (the selected row is not on the line then) and opens it at rest.
    fn set_wheel_open(&self, _list: &str, _open: f32) {}

    /// What [`Look::set_wheel_open`] last set.
    fn wheel_open(&self, _list: &str) -> f32 {
        1.0
    }

    /// A named number: a region's place or size (`Select.Wheel.X`), a
    /// timing (`Motion.Select`), an amount (`Backdrop.Alpha`). Screens
    /// give their own default for what a look leaves out.
    fn metric(&self, _name: &str) -> Option<f32> {
        None
    }

    /// The font stack for a role: `Text` (what [`Look::font`] gives) or
    /// `Numbers` (meters, scores, key caps).
    fn font_for(&self, role: &str) -> Option<Arc<str>> {
        (role == "Text").then(|| self.font()).flatten()
    }
}

/// A look's metric `name`, else `default`.
pub fn metric(look: &dyn Look, name: &str, default: f32) -> f32 {
    look.metric(name).unwrap_or(default)
}

/// A look's font for `role`, else its text font, else the plain one.
pub fn font_for(look: &dyn Look, role: &str) -> Arc<str> {
    look.font_for(role).unwrap_or_else(|| font(look))
}

/// How wide a run of `s` is in a monospaced face of `size` (a half em
/// a character, a whole one for the wide characters of Japanese and
/// the like): what screens lay out with before anything is measured.
/// The theme's faces are monospaced (Iosevka); a proportional fallback
/// makes this an estimate.
pub fn mono_width(s: &str, size: f32) -> f32 {
    s.chars()
        .map(|c| if ddi_l10n::wide(c) { 1.0 } else { 0.5 })
        .sum::<f32>()
        * size
}

/// Component `name` from `look`, else [`Plain`]'s (in the look's font),
/// else an empty frame.
pub fn component(look: &dyn Look, name: &str, spec: &Spec) -> Actor {
    look.component(name, spec)
        .or_else(|| plain(name, spec, &font(look)))
        .unwrap_or_else(|| Actor::new(Kind::Frame(Vec::new())))
}

/// Component `name` (`SongList.Row`) from `look`, else its `fallback`
/// (`List.Row`) from it, else [`Plain`]'s fallback.
pub fn component_or(look: &dyn Look, name: &str, fallback: &str, spec: &Spec) -> Actor {
    look.component(name, spec)
        .unwrap_or_else(|| component(look, fallback, spec))
}

pub fn color(look: &dyn Look, name: &str) -> Rgba {
    look.color(name)
        .or_else(|| Plain.color(name))
        .unwrap_or([1.0; 4])
}

/// A note's color by its place in the beat, the game's one palette for it
/// (StepMania's editor's: 4th red, 8th blue, 12th purple, 16th yellow,
/// …, the hues the built-in arrows' Quantized colors have): the chart
/// editor's plates and the results' offsets and By beat panels. A look
/// may name its own as `Editor.Quant.<n>` (the editor's, where the
/// palette was first).
pub fn quant_color(look: &dyn Look, q: ddi_chart::Quantization) -> Rgba {
    use ddi_chart::Quantization;
    let (name, default) = match q {
        Quantization::N4 => ("Editor.Quant.4", [0.92, 0.25, 0.3, 1.0]),
        Quantization::N8 => ("Editor.Quant.8", [0.25, 0.45, 0.95, 1.0]),
        Quantization::N12 => ("Editor.Quant.12", [0.68, 0.3, 0.9, 1.0]),
        Quantization::N16 => ("Editor.Quant.16", [0.95, 0.82, 0.2, 1.0]),
        Quantization::N24 => ("Editor.Quant.24", [0.95, 0.45, 0.75, 1.0]),
        Quantization::N32 => ("Editor.Quant.32", [0.95, 0.6, 0.2, 1.0]),
        Quantization::N48 => ("Editor.Quant.48", [0.3, 0.85, 0.9, 1.0]),
        Quantization::N64 => ("Editor.Quant.64", [0.35, 0.8, 0.4, 1.0]),
        Quantization::N192 => ("Editor.Quant.192", [0.6, 0.6, 0.65, 1.0]),
    };
    look.color(name).unwrap_or(default)
}

/// The results' By beat row "Other" (several rarer places together) and
/// its points in the offsets panel: a color of its own, no place's
/// (review 7: a chart's own 192nd row has the palette's gray).
pub fn beat_other_color(look: &dyn Look) -> Rgba {
    look.color("Graph.Beat.Other")
        .unwrap_or([0.925, 0.902, 0.847, 1.0])
}

pub fn font(look: &dyn Look) -> Arc<str> {
    look.font().unwrap_or_else(|| PLAIN_FONT.into())
}

pub fn wheel(look: &dyn Look, list: &str, distance: f32) -> WheelPlace {
    look.wheel(list, distance)
        .or_else(|| Plain.wheel(list, distance))
        .unwrap_or(WheelPlace {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
            alpha: 1.0,
        })
}

/// How far the ring around what has the focus reaches past it (our
/// theme's outline: 3 thick, 3 out).
pub const RING_ROOM: f32 = 6.0;

/// The clip of what scrolls in a box of `size`, from its top left, with
/// room for the ring around what has the focus at its edge.
pub fn ring_clip([w, h]: [f32; 2]) -> [f32; 4] {
    [-RING_ROOM, -RING_ROOM, w + RING_ROOM, h + RING_ROOM]
}

/// The built-in look: plates on black, white text, one blue accent;
/// close to today's pages.
#[derive(Clone, Copy, Debug, Default)]
pub struct Plain;

const PLAIN_FONT: &str = "system-ui, sans-serif";

const PLATE: Rgba = [0.11, 0.12, 0.15, 1.0];
const LIT: Rgba = [0.22, 0.33, 0.72, 1.0];
const TEXT: Rgba = [0.95, 0.95, 0.95, 1.0];
const MUTED: Rgba = [0.6, 0.62, 0.68, 1.0];

/// Runs a command string on an actor (the plain look's own; ignores what
/// fails).
pub use ddi_actor::commands::run;

/// One method call with numbers, no parsing and nothing allocated (per
/// frame). No method reads past its first few arguments.
pub fn call(a: &mut Actor, method: &str, args: &[f32]) {
    let mut buf = [const { Arg::Num(0.0) }; 8];
    let n = args.len().min(buf.len());
    for (slot, &v) in buf.iter_mut().zip(args) {
        *slot = Arg::Num(v);
    }
    let _ = a.invoke(method, &buf[..n], &mut Problems::default(), 0);
}

pub fn named(kind: Kind, name: &str) -> Actor {
    let mut a = Actor::new(kind);
    a.name = name.into();
    a
}

pub fn quad(name: &str, size: [f32; 2], color: Rgba) -> Actor {
    let mut a = named(Kind::Sprite(Sprite::quad(size)), name);
    call(&mut a, "diffuse", &color);
    a
}

/// `a` (a run of text) no wider than `w`: squeezed a little, then cut
/// with "…".
pub fn ellipsized(a: &mut Actor, w: f32) {
    if let Kind::Text(t) = &mut a.kind {
        t.max_width = w;
        t.ellipsis = true;
    }
}

/// `c` at `a` of its opacity.
pub fn with_alpha(c: Rgba, a: f32) -> Rgba {
    [c[0], c[1], c[2], c[3] * a]
}

/// A smooth curve through `values` from `x0` to `x1` (round PX-B,
/// [`ddi_actor::curve`]): a frame `name` of its pieces, each a quad the 2D
/// pass cuts to the curve, in `color`. No straight segment anywhere.
pub fn curve(
    name: &str,
    values: &[f32],
    [x0, x1]: [f32; 2],
    style: ddi_actor::curve::Style,
    color: Rgba,
) -> Actor {
    let pieces = graph_quads(ddi_actor::curve::pieces(values, x0, x1, style), color, |k| format!("{name}{k}"));
    let mut f = named(Kind::Frame(pieces), name);
    f.decoration = true;
    f
}

/// Curve `pieces` as quads in `color`, piece `k` named `name_of(k)` (a
/// [`curve`]'s, an arrow's).
pub fn graph_quads(pieces: Vec<ddi_actor::curve::Piece>, color: Rgba, name_of: impl Fn(usize) -> String) -> Vec<Actor> {
    pieces
        .into_iter()
        .enumerate()
        .map(|(k, p)| {
            let [l, t, r, b] = p.rect;
            let mut q = quad_at(&name_of(k), [r - l, b - t], color, [(l + r) / 2.0, (t + b) / 2.0]);
            if let Kind::Sprite(s) = &mut q.kind {
                s.shape.graph = Some(p.graph);
            }
            q
        })
        .collect()
}

/// A quad `size` big centered on `at`, drawn as its outline `width`
/// thick, its corners `radius` round.
pub fn outlined(name: &str, size: [f32; 2], color: Rgba, radius: f32, width: f32, at: [f32; 2]) -> Actor {
    let mut a = quad(name, size, color);
    call(&mut a, "cornerradius", &[radius]);
    call(&mut a, "outline", &[width]);
    call(&mut a, "xy", &at);
    a
}

/// A quad centered on `at`.
pub fn quad_at(name: &str, size: [f32; 2], color: Rgba, at: [f32; 2]) -> Actor {
    let mut a = quad(name, size, color);
    call(&mut a, "xy", &at);
    a
}

pub(crate) fn text(name: &str, s: &str, size: f32, color: Rgba) -> Actor {
    text_in(PLAIN_FONT, name, s, size, color)
}

/// A run of text in `font`.
pub fn text_in(font: &str, name: &str, s: &str, size: f32, color: Rgba) -> Actor {
    text_weighted(font, 400, name, s, size, color)
}

/// A run of text in `font` at CSS weight `weight`.
pub fn text_weighted(
    font: &str,
    weight: u16,
    name: &str,
    s: &str,
    size: f32,
    color: Rgba,
) -> Actor {
    let mut style = TextStyle::new(font, size);
    style.weight = weight;
    let mut a = named(Kind::Text(Text::new(s, style)), name);
    call(&mut a, "diffuse", &color);
    a
}

/// `a` (a run of text) with letters `thousandths` of an em apart (our
/// extension; small capitals).
pub fn tracked(mut a: Actor, thousandths: i16) -> Actor {
    if let Kind::Text(t) = &mut a.kind {
        let mut style = t.style().clone();
        style.tracking = thousandths;
        t.set_style(style);
    }
    a
}

/// Add a clipped, full-size background wash below the button's label.
/// The host controls `CountdownFill`'s clip rectangle; rounding belongs to
/// the full button shape, so the moving interior edge stays straight.
pub fn countdown_button(mut button: Actor, size: [f32; 2], color: Rgba, radius: f32) -> Actor {
    let mut ink = quad("CountdownInk", size, color);
    call(&mut ink, "cornerradius", &[radius]);
    let mut fill = named(Kind::Frame(vec![ink]), "CountdownFill");
    fill.decoration = true;
    fill.visible = false;
    fill.clip = Some([0.0; 4]);
    if let Kind::Frame(children) = &mut button.kind {
        let at = children
            .iter()
            .position(|a| a.name == "Label")
            .unwrap_or(children.len());
        children.insert(at, fill);
    }
    button
}

/// Parsed command strings a thread has kept. The strings embed layout
/// sizes, so a window dragged through many sizes makes new ones: past this
/// many the memo starts over.
const COMMANDS_KEPT: usize = 4096;

/// Sets command `name` from a command string (what fails to parse is
/// left out). The look's components are built again and again from the
/// same strings: each is parsed once.
pub fn command_of(a: &mut Actor, name: &str, s: &str) {
    thread_local! {
        static PARSED: RefCell<HashMap<String, Arc<[Call]>>> = RefCell::default();
    }
    let calls = PARSED.with_borrow_mut(|memo| {
        if let Some(calls) = memo.get(s) {
            return calls.clone();
        }
        if memo.len() >= COMMANDS_KEPT {
            memo.clear();
        }
        let calls: Arc<[Call]> = parse(s).unwrap_or_default().into();
        memo.insert(s.to_owned(), calls.clone());
        calls
    });
    a.set_command_shared(name, calls);
}

fn frame(children: Vec<Actor>) -> Actor {
    Actor::new(Kind::Frame(children))
}

fn lit_plate(size: [f32; 2]) -> Actor {
    let mut plate = quad("Plate", size, PLATE);
    command_of(
        &mut plate,
        "GainFocus",
        "stoptweening;linear,0.08;diffuse,0.22,0.33,0.72,1",
    );
    command_of(
        &mut plate,
        "LoseFocus",
        "stoptweening;linear,0.08;diffuse,0.11,0.12,0.15,1",
    );
    plate
}

/// The plain components, their texts in `font`.
fn plain(name: &str, spec: &Spec, font: &str) -> Option<Actor> {
    {
        let text = |n: &str, t: &str, size: f32, c: Rgba| text_in(font, n, t, size, c);
        let [w, h] = spec.size;
        let size = (h * 0.45).clamp(12.0, 22.0);
        let a = match name {
            "Prompt.Start" | "Prompt.Back" => countdown_button(
                plain("Button", spec, font)?,
                spec.size,
                [0.22, 0.33, 0.72, 0.5],
                0.0,
            ),
            "Button" => {
                let mut f = frame(vec![
                    lit_plate(spec.size),
                    text("Label", &spec.text, size, TEXT),
                ]);
                command_of(&mut f, "Press", "stoptweening;linear,0.05;zoom,0.95");
                command_of(&mut f, "Release", "stoptweening;linear,0.08;zoom,1");
                f
            }
            "Toggle" => {
                let mut label = text("Label", &spec.text, size, TEXT);
                call(&mut label, "x", &[-w / 2.0 + 12.0]);
                call(&mut label, "halign", &[0.0]);
                // The box an outline (a filled one read as checked while
                // off), the mark inside it when on.
                let (s, t) = (h * 0.55, 2.0);
                let edge = |x: f32, y: f32, size: [f32; 2]| {
                    quad_at("", size, [0.45, 0.47, 0.53, 1.0], [x, y])
                };
                let mut bx = named(
                    Kind::Frame(vec![
                        edge(0.0, -s / 2.0 + t / 2.0, [s, t]),
                        edge(0.0, s / 2.0 - t / 2.0, [s, t]),
                        edge(-s / 2.0 + t / 2.0, 0.0, [t, s]),
                        edge(s / 2.0 - t / 2.0, 0.0, [t, s]),
                    ]),
                    "Box",
                );
                call(&mut bx, "x", &[w / 2.0 - h * 0.5]);
                let mut mark = quad("Mark", [h * 0.35, h * 0.35], LIT);
                call(&mut mark, "x", &[w / 2.0 - h * 0.5]);
                command_of(
                    &mut mark,
                    "On",
                    "stoptweening;linear,0.08;zoom,1;diffusealpha,1",
                );
                command_of(
                    &mut mark,
                    "Off",
                    "stoptweening;linear,0.08;zoom,0.3;diffusealpha,0",
                );
                frame(vec![lit_plate(spec.size), label, bx, mark])
            }
            // The ring [`crate::Ui::mark`] draws around what it marks
            // (the spec's size, the mark's room in it), its middle at the
            // origin: a red pill's outline.
            "Mark" => {
                let mut ring = quad("Ring", spec.size, [1.0, 0.23, 0.19, 1.0]);
                call(&mut ring, "outline", &[3.0]);
                call(&mut ring, "cornerradius", &[w.min(h) / 2.0]);
                frame(vec![ring])
            }
            // The quick volume's slider ([`crate::widgets::volume`]): the
            // track upright, filled from the bottom, the level over it.
            "Volume.Popup" => {
                let track_h = h - 56.0;
                let bottom = h / 2.0 - 14.0;
                let mut value = text("Value", "", 12.0, TEXT);
                call(&mut value, "y", &[-h / 2.0 + 18.0]);
                let mut track = quad("Track", [4.0, track_h], [0.3, 0.31, 0.36, 1.0]);
                call(&mut track, "y", &[bottom - track_h / 2.0]);
                let mut fill = quad("Fill", [4.0, track_h], LIT);
                call(&mut fill, "y", &[bottom]);
                call(&mut fill, "valign", &[1.0]);
                let mut knob = quad("Knob", [w * 0.4, 6.0], TEXT);
                call(&mut knob, "y", &[bottom]);
                frame(vec![
                    quad("Plate", spec.size, PLATE),
                    value,
                    track,
                    fill,
                    knob,
                ])
            }
            "OptionRow.Cursor" => quad("", [w, 2.0], LIT),
            "List.Row" => {
                let mut plate = quad("Plate", spec.size, PLATE);
                call(&mut plate, "halign", &[0.0]);
                call(&mut plate, "valign", &[0.0]);
                let ban = [h * 2.4, h - 8.0];
                let mut placeholder = quad("", ban, [0.18, 0.19, 0.23, 1.0]);
                let mut banner = named(Kind::Sprite(Sprite::quad(ban)), "Banner");
                for b in [&mut placeholder, &mut banner] {
                    call(b, "xy", &[4.0 + ban[0] / 2.0, h / 2.0]);
                }
                banner.visible = false;
                let mut title = text("Title", "", 16.0, TEXT);
                call(&mut title, "xy", &[ban[0] + 14.0, h * 0.36]);
                call(&mut title, "halign", &[0.0]);
                call(&mut title, "maxwidth", &[w - ban[0] - 24.0]);
                let mut sub = text("Subtitle", "", 12.0, MUTED);
                call(&mut sub, "xy", &[ban[0] + 14.0, h * 0.72]);
                call(&mut sub, "halign", &[0.0]);
                call(&mut sub, "maxwidth", &[w - ban[0] - 24.0]);
                command_of(
                    &mut plate,
                    "Select",
                    "stoptweening;linear,0.06;diffuse,0.22,0.33,0.72,1",
                );
                command_of(
                    &mut plate,
                    "Deselect",
                    "stoptweening;linear,0.06;diffuse,0.11,0.12,0.15,1",
                );
                frame(vec![plate, placeholder, banner, title, sub])
            }
            "List.Header" => {
                let mut plate = quad("Plate", spec.size, [0.05, 0.05, 0.07, 1.0]);
                call(&mut plate, "halign", &[0.0]);
                call(&mut plate, "valign", &[0.0]);
                command_of(
                    &mut plate,
                    "Select",
                    "stoptweening;linear,0.06;diffuse,0.16,0.22,0.45,1",
                );
                command_of(
                    &mut plate,
                    "Deselect",
                    "stoptweening;linear,0.06;diffuse,0.05,0.05,0.07,1",
                );
                let mut title = text("Title", "", 15.0, [0.75, 0.8, 1.0, 1.0]);
                call(&mut title, "xy", &[10.0, h / 2.0]);
                call(&mut title, "halign", &[0.0]);
                call(&mut title, "maxwidth", &[w - 20.0]);
                frame(vec![plate, title])
            }
            "List.Bar" => {
                let mut track = quad("Track", spec.size, [0.08, 0.08, 0.1, 1.0]);
                call(&mut track, "valign", &[0.0]);
                let mut thumb = quad("Thumb", [spec.size[0], 40.0], [0.35, 0.37, 0.45, 1.0]);
                call(&mut thumb, "valign", &[0.0]);
                frame(vec![track, thumb])
            }
            "TextField" => {
                let mut bx = lit_plate(spec.size);
                bx.name = "Box".into();
                let mut hint = text("Hint", &spec.text, size, MUTED);
                call(&mut hint, "x", &[-w / 2.0 + 10.0]);
                call(&mut hint, "halign", &[0.0]);
                frame(vec![bx, hint])
            }
            "Popup.Item" => {
                let mut plate = quad("Plate", spec.size, [0.15, 0.16, 0.2, 1.0]);
                command_of(
                    &mut plate,
                    "Select",
                    "stoptweening;diffuse,0.22,0.33,0.72,1",
                );
                command_of(
                    &mut plate,
                    "Deselect",
                    "stoptweening;diffuse,0.15,0.16,0.2,1",
                );
                let mut t = text("Text", &spec.text, size, TEXT);
                call(&mut t, "x", &[-w / 2.0 + 10.0]);
                call(&mut t, "halign", &[0.0]);
                call(&mut t, "maxwidth", &[w - 90.0]);
                let mut note = text("Note", "", size * 0.75, MUTED);
                call(&mut note, "x", &[w / 2.0 - 10.0]);
                call(&mut note, "halign", &[1.0]);
                frame(vec![plate, t, note])
            }
            "Panel" => {
                let mut plate = quad("Plate", spec.size, [0.07, 0.075, 0.09, 1.0]);
                call(&mut plate, "halign", &[0.0]);
                call(&mut plate, "valign", &[0.0]);
                let mut title = text("Title", &spec.text, 13.0, MUTED);
                call(&mut title, "xy", &[10.0, 14.0]);
                call(&mut title, "halign", &[0.0]);
                frame(vec![plate, title])
            }
            _ => return None,
        };
        Some(a)
    }
}

impl Look for Plain {
    fn component(&self, name: &str, spec: &Spec) -> Option<Actor> {
        plain(name, spec, PLAIN_FONT)
    }

    fn color(&self, name: &str) -> Option<Rgba> {
        Some(match name {
            "Text" => TEXT,
            "Muted" => MUTED,
            "Accent" | "Graph.Line" => [0.45, 0.62, 1.0, 1.0],
            "Graph.Bar" => [0.35, 0.5, 0.9, 1.0],
            "Graph.Point" => [1.0, 0.8, 0.35, 1.0],
            "Graph.Axis" => [0.3, 0.31, 0.36, 1.0],
            "Plate" => PLATE,
            "Chooser.Kept" => [0.8, 0.8, 0.8, 0.5],
            "Chooser.Simplified" => [1.0, 0.43, 0.63, 1.0],
            // A screen's own ground (screens under it stay drawn).
            "Background" => [12.0 / 255.0, 12.0 / 255.0, 18.0 / 255.0, 1.0],
            _ => return None,
        })
    }

    fn wheel(&self, _list: &str, distance: f32) -> Option<WheelPlace> {
        // A gentle arc: rows away from the selection move right, shrink
        // and fade.
        let d = distance.abs();
        Some(WheelPlace {
            x: d * d * 6.0,
            y: 0.0,
            zoom: (1.0 - d * 0.04).max(0.7),
            alpha: (1.0 - d * 0.12).max(0.25),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Red;

    impl Look for Red {
        fn component(&self, name: &str, spec: &Spec) -> Option<Actor> {
            (name == "Button").then(|| quad("Plate", spec.size, [1.0, 0.0, 0.0, 1.0]))
        }

        fn color(&self, name: &str) -> Option<Rgba> {
            (name == "Accent").then_some([1.0, 0.0, 0.0, 1.0])
        }
    }

    #[test]
    fn looks_fall_back_to_the_plain_one() {
        let b = component(&Red, "Button", &Spec::new([10.0, 10.0], "x"));
        assert_eq!(b.name, "Plate");
        let t = component(&Red, "Toggle", &Spec::new([100.0, 30.0], "On"));
        assert!(t.children().iter().any(|c| c.name == "Mark"));
        assert_eq!(color(&Red, "Accent"), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(color(&Red, "Text"), TEXT);
        let empty = component(&Red, "Nothing", &Spec::new([1.0, 1.0], ""));
        assert!(empty.children().is_empty());
    }

    struct Mono;

    impl Look for Mono {
        fn font(&self) -> Option<Arc<str>> {
            Some("monospace".into())
        }

        fn component(&self, name: &str, spec: &Spec) -> Option<Actor> {
            (name == "SongList.Row").then(|| quad("Special", spec.size, [1.0; 4]))
        }
    }

    #[test]
    fn the_looks_font_and_prefixed_components() {
        // The plain components take the look's font.
        let b = component(&Mono, "Button", &Spec::new([100.0, 40.0], "Go"));
        let label = b.children().iter().find(|c| c.name == "Label").unwrap();
        let Kind::Text(t) = &label.kind else { panic!() };
        assert_eq!(&*t.style().family, "monospace");
        // A list's own component, else the generic one.
        assert_eq!(
            component_or(
                &Mono,
                "SongList.Row",
                "List.Row",
                &Spec::new([10.0, 10.0], "")
            )
            .name,
            "Special"
        );
        let other = component_or(
            &Mono,
            "Other.Row",
            "List.Row",
            &Spec::new([100.0, 48.0], ""),
        );
        assert!(other.children().iter().any(|c| c.name == "Banner"));
    }
}

#[cfg(test)]
mod quant_color_tests {
    use super::*;
    use ddi_chart::Quantization;
    use std::cell::RefCell;

    /// A look answering none of the colors it is asked for, which it notes.
    #[derive(Default)]
    struct Asked(RefCell<Vec<String>>);

    impl Look for Asked {
        fn color(&self, name: &str) -> Option<Rgba> {
            self.0.borrow_mut().push(name.to_string());
            None
        }
    }

    /// Each place in the beat asks the look for `Editor.Quant.<n>`, else
    /// has the palette's own color.
    #[test]
    fn a_place_s_color_is_asked_by_its_name() {
        let all = [
            Quantization::N4,
            Quantization::N8,
            Quantization::N12,
            Quantization::N16,
            Quantization::N24,
            Quantization::N32,
            Quantization::N48,
            Quantization::N64,
            Quantization::N192,
        ];
        let look = Asked::default();
        let colors: Vec<Rgba> = all.iter().map(|q| quant_color(&look, *q)).collect();
        assert_eq!(
            *look.0.borrow(),
            [4, 8, 12, 16, 24, 32, 48, 64, 192].map(|n| format!("Editor.Quant.{n}"))
        );
        assert_eq!(
            colors,
            [
                [0.92, 0.25, 0.3, 1.0],
                [0.25, 0.45, 0.95, 1.0],
                [0.68, 0.3, 0.9, 1.0],
                [0.95, 0.82, 0.2, 1.0],
                [0.95, 0.45, 0.75, 1.0],
                [0.95, 0.6, 0.2, 1.0],
                [0.3, 0.85, 0.9, 1.0],
                [0.35, 0.8, 0.4, 1.0],
                [0.6, 0.6, 0.65, 1.0],
            ]
        );
    }
}

#[cfg(test)]
mod keycap_spec_tests {
    use super::*;
    use crate::keycaps::{KeyShape, KeyboardKey, Keycap};

    #[test]
    fn typed_caps_keep_plain_look_labels_and_custom_spelling() {
        let custom = Keycap::custom("Enter", KeyShape::Space);
        let spec = Spec::new([0.0, 32.0], "Action")
            .with_keycaps([KeyboardKey::Character('e').into(), custom.clone()]);
        assert_eq!(spec.items, ["E", "Enter"]);
        assert_eq!(spec.keycaps[1], custom);
        assert_eq!(
            Keycap::from_hint("↑↓"),
            Keycap::custom("↑↓", KeyShape::Normal)
        );
    }
}
