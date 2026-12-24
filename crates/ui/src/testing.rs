//! A headless harness: drives a [`Ui`] with scripted events and frames,
//! natively, and reads back its actors, its requests and what it drew
//! (text measured by [`FixedMeasure`]: every character half the size
//! wide). Positions given to it are virtual pixels, turned into the CSS
//! pixels a shell would send; host time advances with the frames.

use ddi_actor::text::FixedMeasure;
use ddi_actor::{Actor, Drawn};

use crate::event::{
    DeltaMode, KeyEvent, MenuEvent, Modifiers, PointerEvent, PointerKind, PointerPhase, TextEvent,
    TextSync, UiEvent, WheelEvent, WheelSource, buttons, wheel_pixels,
};
use crate::nav::MenuAction;
use crate::request::UiRequest;
use crate::screen::Screen;
use crate::text_field::TextMode;
use crate::ui::Ui;

/// Frames a second [`Harness::run`] steps at.
pub const FPS: f32 = 60.0;

pub struct Harness {
    pub ui: Ui,
    pub measure: FixedMeasure,
    /// Every request so far, in order.
    pub requests: Vec<UiRequest>,
    /// What the last frame drew.
    pub drawn: Vec<Drawn>,
    /// Host time, milliseconds.
    pub now: f64,
    /// Frames drawn.
    pub frames: usize,
    /// Whether the last event sent was consumed ([`crate::Outcome`]).
    pub consumed: bool,
    /// When frames stopped, seconds ([`Harness::run_on_demand`]).
    idle_since: Option<f64>,
}

impl Harness {
    /// A UI designed at `design` on a surface `size` CSS pixels big at
    /// device pixel ratio `ratio`, requiring gestures as the web does.
    pub fn new(design: [f32; 2], size: [f32; 2], ratio: f32, mode: TextMode) -> Harness {
        Harness::with_gestures(design, size, ratio, mode, true)
    }

    /// [`Harness::new`], saying whether gestures are required (desktop:
    /// no).
    pub fn with_gestures(
        design: [f32; 2],
        size: [f32; 2],
        ratio: f32,
        mode: TextMode,
        gestures: bool,
    ) -> Harness {
        let mut h = Harness {
            ui: Ui::new(design, mode, gestures),
            measure: FixedMeasure,
            requests: Vec::new(),
            drawn: Vec::new(),
            now: 1000.0,
            frames: 0,
            consumed: false,
            idle_since: None,
        };
        h.send(UiEvent::Resize { size, ratio });
        h
    }

    pub fn push(&mut self, screen: impl Screen + 'static) {
        self.ui.push(screen);
        self.frame(0.0);
    }

    /// Sends an event; the requests [`Ui::handle`] returned (also kept in
    /// [`Harness::requests`]; whether it was consumed in
    /// [`Harness::consumed`]).
    pub fn send(&mut self, event: UiEvent) -> Vec<UiRequest> {
        let o = self.ui.handle(event);
        self.consumed = o.consumed;
        self.requests.extend(o.requests.iter().cloned());
        o.requests
    }

    /// One frame of `dt` seconds: update, draw, the frame's requests.
    pub fn frame(&mut self, dt: f32) -> Vec<UiRequest> {
        self.now += f64::from(dt) * 1000.0;
        self.idle_since = None;
        self.ui.update(dt);
        self.drawn = self.ui.draw(&mut self.measure);
        self.frames += 1;
        let r = self.ui.take_requests();
        self.requests.extend(r.iter().cloned());
        r
    }

    /// Frames at [`FPS`] for `seconds`.
    pub fn run(&mut self, seconds: f32) {
        let n = (seconds * FPS).round() as usize;
        for _ in 0..n {
            self.frame(1.0 / FPS);
        }
    }

    /// Frames at [`FPS`] only while the UI says it needs them, at most
    /// `seconds`, waking at [`crate::Ui::wake_in`] as the shells do; how
    /// many were drawn.
    pub fn run_on_demand(&mut self, seconds: f32) -> usize {
        let n = (seconds * FPS).round() as usize;
        let mut drawn = 0;
        for _ in 0..n {
            if self.ui.needs_redraw() {
                self.frame(1.0 / FPS);
                drawn += 1;
            } else {
                self.idle_since.get_or_insert(self.now / 1000.0);
                self.now += 1000.0 / f64::from(FPS);
                self.ui.idle_wake(&mut self.idle_since, self.now / 1000.0);
            }
        }
        drawn
    }

    /// A virtual point in CSS pixels.
    pub fn css(&self, p: [f32; 2]) -> [f32; 2] {
        let v = self.ui.viewport();
        let ph = v.to_physical(p);
        [ph[0] / v.ratio, ph[1] / v.ratio]
    }

    /// The centre of the actor named `name` (virtual pixels).
    pub fn centre(&self, name: &str) -> [f32; 2] {
        let b = self
            .ui
            .bounds(name)
            .unwrap_or_else(|| panic!("no actor {name:?} with a box"));
        [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
    }

    pub fn actor(&self, name: &str) -> &Actor {
        self.ui
            .actor(name)
            .unwrap_or_else(|| panic!("no actor {name:?}"))
    }

    // Keys and pads.

    pub fn key_down(&mut self, code: &str, key: &str) -> Vec<UiRequest> {
        let mut e = KeyEvent::down(code, key);
        e.time = self.now;
        self.send(UiEvent::Key(e))
    }

    pub fn key_up(&mut self, code: &str, key: &str) -> Vec<UiRequest> {
        let mut e = KeyEvent::up(code, key);
        e.time = self.now;
        self.send(UiEvent::Key(e))
    }

    /// A key pressed with `modifiers` and released.
    pub fn key_with(&mut self, code: &str, key: &str, modifiers: Modifiers) -> Vec<UiRequest> {
        let mut e = KeyEvent::down(code, key);
        e.modifiers = modifiers;
        e.time = self.now;
        let mut r = self.send(UiEvent::Key(e.clone()));
        e.down = false;
        r.extend(self.send(UiEvent::Key(e)));
        r
    }

    /// A key pressed and released.
    pub fn key(&mut self, code: &str, key: &str) -> Vec<UiRequest> {
        self.key_with(code, key, Modifiers::default())
    }

    /// A controller's menu button, pressed (`down`) or released, counted
    /// as a gesture.
    pub fn pad(&mut self, action: MenuAction, down: bool) -> Vec<UiRequest> {
        let e = MenuEvent {
            action,
            down,
            source: 0,
            gesture: true,
            time: self.now,
        };
        self.send(UiEvent::Menu(e))
    }

    // Pointers.

    /// A pointer event at a virtual point.
    pub fn pointer(
        &mut self,
        id: u64,
        kind: PointerKind,
        phase: PointerPhase,
        at: [f32; 2],
    ) -> Vec<UiRequest> {
        let held = matches!(phase, PointerPhase::Down | PointerPhase::Move);
        let e = PointerEvent {
            id,
            kind,
            phase,
            pos: self.css(at),
            buttons: if held { buttons::PRIMARY } else { 0 },
            modifiers: Modifiers::default(),
            time: self.now,
        };
        self.send(UiEvent::Pointer(e))
    }

    /// A mouse moved over a virtual point, no button held.
    pub fn hover(&mut self, at: [f32; 2]) -> Vec<UiRequest> {
        let e = PointerEvent {
            id: 1,
            kind: PointerKind::Mouse,
            phase: PointerPhase::Move,
            pos: self.css(at),
            buttons: 0,
            modifiers: Modifiers::default(),
            time: self.now,
        };
        self.send(UiEvent::Pointer(e))
    }

    /// Pressed and released at the centre of `name` 80 ms apart; what the
    /// release returned.
    pub fn tap(&mut self, kind: PointerKind, name: &str) -> Vec<UiRequest> {
        let at = self.centre(name);
        self.tap_at(kind, at)
    }

    pub fn tap_at(&mut self, kind: PointerKind, at: [f32; 2]) -> Vec<UiRequest> {
        self.pointer(1, kind, PointerPhase::Down, at);
        self.now += 80.0;
        self.pointer(1, kind, PointerPhase::Up, at)
    }

    /// A drag from `from` to `to` (virtual) in `steps` moves over
    /// `seconds`, a frame between moves, released at the end.
    pub fn drag(
        &mut self,
        kind: PointerKind,
        from: [f32; 2],
        to: [f32; 2],
        seconds: f32,
        steps: usize,
    ) {
        self.pointer(1, kind, PointerPhase::Down, from);
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            self.frame(seconds / steps as f32);
            let at = [
                from[0] + (to[0] - from[0]) * t,
                from[1] + (to[1] - from[1]) * t,
            ];
            self.pointer(1, kind, PointerPhase::Move, at);
        }
        self.pointer(1, kind, PointerPhase::Up, to);
    }

    /// A wheel at a virtual point, `lines` of it (Firefox's unit).
    pub fn wheel_lines(&mut self, at: [f32; 2], lines: [f32; 2]) -> Vec<UiRequest> {
        self.wheel(
            at,
            wheel_pixels(lines, DeltaMode::Line, [0.0; 2]),
            WheelSource::Lines,
        )
    }

    /// A wheel at a virtual point: `delta` CSS pixels, from `source`.
    pub fn wheel(&mut self, at: [f32; 2], delta: [f32; 2], source: WheelSource) -> Vec<UiRequest> {
        let e = WheelEvent {
            pos: self.css(at),
            delta,
            source,
            modifiers: Modifiers::default(),
            time: self.now,
        };
        self.send(UiEvent::Wheel(e))
    }

    /// Wheel events at a virtual point, `deltas` CSS pixels down from
    /// `source`, `every` seconds apart, frames of that length drawn
    /// between them (a trackpad's stream, a wheel turned).
    pub fn wheel_stream(&mut self, at: [f32; 2], deltas: &[f32], source: WheelSource, every: f32) {
        for &d in deltas {
            self.wheel(at, [0.0, d], source);
            self.frame(every);
        }
    }

    /// A physical controller edge in slot 0 under `controls`, as both
    /// shells send it ([`UiEvent::Pad`]): the UI resolves it to a menu
    /// action, or hands it on raw to a screen binding controls.
    pub fn controller(
        &mut self,
        controls: &ddi_engine::ControlBindings,
        id: &str,
        standard: bool,
        control: &str,
        pressed: bool,
    ) {
        let pad = ddi_engine::ConnectedPad {
            id: id.into(),
            index: 0,
            standard,
            vendor_product: None,
        };
        if self.ui.hints().controls() != controls {
            let styles = self.ui.hints().styles().clone();
            self.ui.set_controls(controls.clone(), styles);
        }
        if self.ui.hints().pads() != std::slice::from_ref(&pad) {
            self.pads(vec![pad]);
        }
        self.edge(ddi_platform::RawInput {
            device: ddi_platform::DeviceId::Gamepad(id.into()),
            control: control.into(),
            pressed,
            host_time: ddi_platform::HostTime(self.now / 1000.0),
            slot: 0,
        });
    }

    /// The controllers connected now ([`Ui::set_pads`]).
    pub fn pads(&mut self, pads: Vec<ddi_engine::ConnectedPad>) {
        self.ui.set_pads(pads);
        self.frame(0.0);
    }

    /// A controller's edge as read ([`UiEvent::Pad`]).
    pub fn edge(&mut self, edge: ddi_platform::RawInput) {
        self.send(UiEvent::Pad(edge));
    }

    // Text.

    /// The web's textarea state: `text`, the selection and composition in
    /// UTF-16 units.
    pub fn sync(&mut self, text: &str, selection: [usize; 2], composition: Option<[usize; 2]>) {
        self.send(UiEvent::Text(TextEvent::Sync(TextSync {
            text: text.into(),
            selection,
            composition,
        })));
    }

    // Reading back.

    /// The text runs the last frame drew, in order.
    pub fn texts(&self) -> Vec<String> {
        self.drawn
            .iter()
            .filter_map(|d| match d {
                Drawn::Text(t) => Some(t.text.to_string()),
                _ => None,
            })
            .collect()
    }

    /// The quads the last frame drew in `color` (the focus ring's, the
    /// caret's).
    pub fn quads_of(&self, color: [f32; 4]) -> Vec<[f32; 6]> {
        self.drawn
            .iter()
            .filter_map(|d| match d {
                Drawn::Quad(q) if q.diffuse[0] == color => Some(q.transform),
                _ => None,
            })
            .collect()
    }

    /// The shell's answer to the last `UiRequest::CopyText`: the text is
    /// on the clipboard (`copied`), or the clipboard refused it.
    pub fn answer_copy(&mut self, copied: bool) {
        let number = self.requests.iter().rev().find_map(|r| match r {
            UiRequest::CopyText(_, number) => Some(*number),
            _ => None,
        });
        let number = number.expect("a copy asked");
        self.ui
            .broadcast(crate::request::copy_answer(copied, number));
    }

    /// Copy tapped, on a screen that says a refusal of the clipboard's
    /// alone: nothing before the shell's answer nor once the text is
    /// copied, the sentence where it is refused, gone with the next press.
    pub fn assert_only_a_refused_copy_is_said(&mut self) {
        let refused = String::from(ddi_l10n::msg::common::copy_refused());
        let mut texts = Vec::new();
        for copied in [false, true] {
            self.tap(PointerKind::Mouse, "Copy");
            self.run(0.2);
            let before = self.texts();
            assert!(!before.contains(&refused), "{before:?}");
            self.answer_copy(copied);
            self.run(0.2);
            let after = self.texts();
            assert_eq!(after.contains(&refused), !copied, "{after:?}");
            texts.push((before, after));
        }
        assert_eq!(texts[1].0, texts[1].1, "copied: nothing said");
    }

    /// The requests so far that match.
    pub fn requested(&self, f: impl Fn(&UiRequest) -> bool) -> usize {
        self.requests.iter().filter(|r| f(r)).count()
    }
}

/// A draw list's debug text with every fraction rounded to a thousandth,
/// for a test that pins what is drawn by a hash of that text. Whatever
/// is turned by an angle or drawn round (an attack's line, a CPU's
/// stars) takes its sines and cosines from the system's maths library,
/// whose last bits differ between systems; the pin is of what is drawn,
/// not of those.
pub fn rounded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let (mut i, mut plain) = (0, 0);
    while i < bytes.len() {
        let digit = bytes[i].is_ascii_digit()
            || (bytes[i] == b'-' && bytes.get(i + 1).is_some_and(u8::is_ascii_digit));
        let inside = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        if !digit || inside {
            i += 1;
            continue;
        }
        let mut end = i + 1;
        while end < bytes.len()
            && (bytes[end].is_ascii_digit()
                || matches!(bytes[end], b'.' | b'e')
                || (matches!(bytes[end], b'-' | b'+') && bytes[end - 1] == b'e'))
        {
            end += 1;
        }
        let token = &text[i..end];
        if let (true, Ok(value)) = (token.contains(['.', 'e']), token.parse::<f64>()) {
            let value = (value * 1000.0).round() / 1000.0;
            out.push_str(&text[plain..i]);
            // No negative zero.
            out.push_str(&format!("{:.3}", if value == 0.0 { 0.0 } else { value }));
            plain = end;
        }
        i = end;
    }
    out.push_str(&text[plain..]);
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_draw_lists_text_is_rounded_to_thousandths() {
        assert_eq!(
            super::rounded("Quad { at: [1.23456, -0.00004], turn: 6.123234e-17, n: 12, id: a1.5 }"),
            "Quad { at: [1.235, 0.000], turn: 0.000, n: 12, id: a1.5 }"
        );
        assert_eq!(
            super::rounded("\"17 of 73 \u{b7} 41\" 0.70710677"),
            "\"17 of 73 \u{b7} 41\" 0.707"
        );
    }
}
