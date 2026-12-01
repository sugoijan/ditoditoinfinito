//! A dial (round ST4, `docs/plans/ui-levels.md`, section 24; the
//! proposal's Mock C): the chooser of a setting whose value is a number.
//! One large picture of the number's effect that follows it live, the
//! number set large with a sentence of what it means, and a track with
//! marked stops.
//!
//! - **Keys, pads and touch**: Left and Right (a pad's directions) step
//!   the value by the entry's coarse step, with Shift by one; minus and
//!   plus (the number pad's, a pad's triggers, LT and RT) and the
//!   shoulders (Tab) step it by one too; a tap or a drag on the track sets
//!   it where it is pressed, a tap on a stop's label at that stop. Enter
//!   (a confirm, Done) keeps the value shown; Back (Escape, a pad's Back,
//!   a tap outside) closes with nothing changed, as every chooser's Back
//!   does ([`super::chooser`]).
//! - **The picture** is the entry's ([`DialPicture`]): a still the shell
//!   draws (the field, Speed's notes moving at the speed shown), a drawing
//!   of the 2D pass (a meter, a cover, a frame, a cursor at its size), or
//!   none, the number and the sentence alone. Whether it moves is the
//!   entry's too ([`DialSpec::live`]); never under reduced motion.
//! - **Sound** ([`DialHost::hear`]): an entry whose picture is heard (the
//!   volumes) tells its shell each value shown and, as it closes, that it
//!   is gone; the shell started the sound inside the press that opened it.
//! - **However it goes**, its stills are given up ([`Stills::owner`]) and
//!   Settings uncovered.

use std::rc::Rc;

use ddi_actor::{Actor, Kind, Sprite};
use ddi_l10n::msg::common;

use super::chooser::{
    Area, ChoosePick, DEVICE_CHANGED, DEVICE_RECOVERED, MovingFn, Still, StillPicture, Stills,
    live_source,
};
use super::{Env, frame, left};
use crate::gesture::Gesture;
use crate::hit;
use crate::look::{self, call, quad, quad_at};
use crate::message::Message;
use crate::nav::{Focusable, MenuAction};
use crate::request::UiRequest;
use crate::screen::{Cx, Handled, Input, Screen};

/// What a dial's picture is for value `i`.
#[derive(Clone)]
pub enum DialPicture {
    /// None: the number, its sentence and the track alone.
    None,
    /// A still the shell draws for value `i` (live where the entry is).
    Still(Rc<dyn Fn(usize) -> StillPicture>),
    /// A drawing of the 2D pass for value `i`, `seconds` into its motion.
    Drawn(Rc<dyn Fn(usize) -> MovingFn>),
}

/// A sentence for value `i`: what the number means on screen.
pub type SentenceFn = Rc<dyn Fn(usize) -> String>;

/// A dial's content: its row's values, the stops marked on its track, its
/// picture and its sentence.
#[derive(Clone)]
pub struct DialSpec {
    /// The row it sets.
    pub id: String,
    pub title: String,
    /// The row's description, in two lines at most under the title.
    pub lead: String,
    /// Every value, as the row names it, and the one chosen now.
    pub values: Vec<String>,
    pub chosen: usize,
    /// The values marked on the track, their names under them.
    pub stops: Vec<usize>,
    /// Left and Right's step (Shift's, minus's and plus's is one).
    pub coarse: usize,
    pub picture: DialPicture,
    /// The picture's natural size (virtual pixels; kept in proportion).
    pub size: [f32; 2],
    /// Whether the picture moves (Speed's notes, a meter, a countdown).
    pub live: bool,
    pub sentence: Option<SentenceFn>,
}

/// Value `i` shown: the shell hears it (`Some`), or the dial has gone
/// (`None`): a volume's sample follows it, then stops.
pub type HearFn = Rc<dyn Fn(Option<usize>, &mut Cx)>;

/// What a dial asks of its shell.
#[derive(Clone)]
pub struct DialHost {
    pub pick: ChoosePick,
    pub hear: Option<HearFn>,
}

/// A dial as the shells' debug views and the tests read it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DialState {
    /// The row it sets, its value shown (index and name) and the one it
    /// opened with.
    pub row: String,
    pub value: usize,
    pub label: String,
    pub opened: usize,
    /// The sentence shown.
    pub sentence: String,
    /// What its picture is: `still`, `drawn` or `none`; whether it is in
    /// (a still drawn for the value shown) and moving.
    pub picture: String,
    pub drawn: bool,
    pub live: bool,
}

/// The layer's name among the screens (a chooser's: Settings treats both
/// alike).
pub const NAME: &str = super::chooser::NAME;

const PAD: f32 = 20.0;
const TITLE: f32 = 64.0;
const LEAD: f32 = 20.0;
/// The track's room: its line, its stops' names, the knob's reach.
const TRACK_H: f32 = 74.0;

pub struct DialDialog {
    env: Env,
    spec: DialSpec,
    area: Area,
    host: DialHost,
    value: usize,
    stills: Stills,
    /// The value whose still shows now (another's until the new one is
    /// in), and whether its live frames show.
    shown: Option<usize>,
    live_shown: bool,
    /// Where the picture and the track are (virtual pixels).
    picture_box: [f32; 4],
    track: [f32; 3],
    /// The number's column (its top left and width), centred under the
    /// picture or beside it.
    number_box: [f32; 3],
    centred: bool,
    /// The room above the track is short (a phone held sideways): the
    /// number smaller, at the room's top.
    short: bool,
    done: bool,
    alive: Rc<()>,
    follow: Option<super::chooser::ChooserArea>,
    reduced: bool,
    opened: Option<f64>,
    sliding: bool,
}

impl Drop for DialDialog {
    fn drop(&mut self) {
        if !self.done
            && let Ok(mut st) = self.env.state.try_borrow_mut()
        {
            st.chooser = None;
            st.dial = None;
        }
    }
}

impl DialDialog {
    pub fn new(env: Env, spec: DialSpec, area: Area, host: DialHost) -> DialDialog {
        let alive = Rc::new(());
        let reduced = env.reduced();
        let value = spec.chosen.min(spec.values.len().saturating_sub(1));
        DialDialog {
            env,
            spec,
            area,
            host,
            value,
            stills: Stills {
                owner: Rc::downgrade(&alive),
                ..Stills::default()
            },
            shown: None,
            live_shown: false,
            picture_box: [0.0; 4],
            track: [0.0; 3],
            number_box: [0.0; 3],
            centred: false,
            short: false,
            done: false,
            alive,
            follow: None,
            reduced,
            opened: None,
            sliding: false,
        }
    }

    /// Laid out again where `area` says, as it changes.
    pub fn following(mut self, area: super::chooser::ChooserArea) -> DialDialog {
        self.area = area.0.get();
        self.follow = Some(area);
        self
    }

    /// Whether its picture moves now.
    fn is_live(&self) -> bool {
        self.spec.live && !self.env.reduced() && !matches!(self.spec.picture, DialPicture::None)
    }

    fn source(&self, value: usize) -> String {
        format!("dial/{}/{value}", self.spec.id)
    }

    /// The still of the value shown asked for (the one before kept as it
    /// is drawn until the new one is in).
    fn ask_still(&mut self, cx: &mut Cx) {
        let DialPicture::Still(make) = &self.spec.picture else {
            return;
        };
        let k = self.area.zoom * cx.viewport().scale;
        let [_, _, pw, ph] = self.picture_box;
        if pw < 1.0 || ph < 1.0 {
            return;
        }
        let p = make(self.value);
        let still = Still {
            source: self.source(self.value),
            settings: p.settings,
            phrase: p.phrase,
            size: [(pw * k).round().max(1.0) as u32, (ph * k).round().max(1.0) as u32],
            live: self.is_live(),
            generated: p.generated,
        };
        if self.stills.stills.len() == 1 && self.stills.stills[0] == still {
            return;
        }
        self.stills.stills = vec![still];
        self.stills.clock.set(cx.time());
        cx.request(UiRequest::Stills(self.stills.clone()));
    }

    /// The picture as it is now, in its box.
    fn picture(&self, cx: &mut Cx) -> Actor {
        let env = &self.env;
        let [x, y, w, h] = self.picture_box;
        let mut parts = Vec::new();
        let mut ground = quad("Ground", [w, h], env.color("Preview"));
        call(&mut ground, "cornerradius", &[10.0]);
        parts.push(ground);
        match &self.spec.picture {
            DialPicture::None => {}
            DialPicture::Drawn(make) => {
                let seconds = match (self.is_live(), self.opened) {
                    (true, Some(at)) => (cx.time() - at).max(0.0),
                    _ => 0.0,
                };
                let mut p = make(self.value)(env, [w, h], seconds, cx);
                p.name = "Picture".into();
                parts.push(p);
            }
            DialPicture::Still(make) => match self.shown {
                Some(v) => {
                    let source = if self.live_shown && v == self.value {
                        live_source(&self.source(v))
                    } else {
                        self.source(v)
                    };
                    let texture = cx.texture(&source, w.max(h) * self.area.zoom);
                    let mut p = Actor::new(Kind::Sprite(Sprite::quad([w, h])));
                    p.name = "Picture".into();
                    if let Kind::Sprite(s) = &mut p.kind {
                        s.texture = texture;
                    }
                    call(&mut p, "cornerradius", &[10.0]);
                    parts.push(p);
                    if let Some(over) = &make(v).over {
                        let mut o = over(env, [w, h], cx);
                        o.name = "Over".into();
                        parts.push(o);
                    }
                }
                None => {
                    let mut wait = env.text(
                        "Drawing",
                        &ddi_l10n::msg::options::chooser_drawing(),
                        13.0,
                        400,
                        "Faint",
                    );
                    call(&mut wait, "maxwidth", &[w - 16.0]);
                    parts.push(wait);
                }
            },
        }
        let mut f = frame("DialPicture", parts);
        f.clip = Some([-w / 2.0, -h / 2.0, w / 2.0, h / 2.0]);
        call(&mut f, "xy", &[x + w / 2.0, y + h / 2.0]);
        f
    }

    /// The number set large and its sentence, `[x, y, w]` their column's
    /// top left and width, centred where `centred`.
    fn number(&self, [x, y, w]: [f32; 3], centred: bool) -> Vec<Actor> {
        let env = &self.env;
        let mut out = Vec::new();
        let label = self.spec.values.get(self.value).cloned().unwrap_or_default();
        let size = if w < 260.0 || self.short { 40.0 } else { 60.0 };
        let mut n = env.text("Number", &label, size, 700, "Text");
        look::ellipsized(&mut n, w);
        let place = |a: Actor, yy: f32| {
            if centred {
                let mut a = a;
                call(&mut a, "xy", &[x + w / 2.0, yy]);
                a
            } else {
                left(a, x, yy)
            }
        };
        out.push(place(n, y + size * 0.6));
        let mut top = y + size * 1.2 + 10.0;
        if let Some(s) = &self.spec.sentence {
            let text = s(self.value);
            for (i, l) in super::dialog::wrap_lines(&text, w, 16.0).iter().take(4).enumerate() {
                let mut t = env.text(&format!("Sentence{i}"), l, 16.0, 500, "Secondary");
                look::ellipsized(&mut t, w);
                out.push(place(t, top + 11.0));
                top += 24.0;
            }
        }
        out
    }

    /// The track, one frame at its middle: its line, the stops marked and
    /// named, the fill to the value and the knob on it, over a plate that
    /// takes a press anywhere along it.
    fn track_parts(&self) -> Vec<Actor> {
        let env = &self.env;
        let [tx, ty, tw] = self.track;
        let n = self.spec.values.len().max(1);
        // Along the track from its middle.
        let at = |i: usize| {
            if n > 1 {
                -tw / 2.0 + tw * i as f32 / (n - 1) as f32
            } else {
                -tw / 2.0
            }
        };
        let mut out = vec![quad_at(
            "TrackPlate",
            [tw + 40.0, 72.0],
            [0.0, 0.0, 0.0, 0.004],
            [0.0, 12.0],
        )];
        let mut line = quad("TrackLine", [tw, 6.0], env.color("Line2"));
        call(&mut line, "cornerradius", &[3.0]);
        out.push(line);
        let x = at(self.value);
        if x > -tw / 2.0 {
            let mut fill = quad("TrackFill", [x + tw / 2.0, 6.0], env.color("Accent"));
            call(&mut fill, "cornerradius", &[3.0]);
            call(&mut fill, "x", &[(x - tw / 2.0) / 2.0]);
            out.push(fill);
        }
        // The stops' names, where they do not crowd each other.
        let mut last = f32::NEG_INFINITY;
        for (k, &s) in self.spec.stops.iter().enumerate() {
            if s >= n {
                continue;
            }
            let sx = at(s);
            let mut tick = quad(&format!("StopTick{k}"), [2.0, 14.0], env.color("Muted"));
            call(&mut tick, "x", &[sx]);
            out.push(tick);
            let name = self.spec.values[s].clone();
            let half = look::mono_width(&name, 13.0) / 2.0 + 6.0;
            if sx - half < last {
                continue;
            }
            last = sx + half;
            // Its name, and under it a plate a tap takes.
            out.push(quad_at(
                &format!("Stop{k}"),
                [half * 2.0, 22.0],
                [0.0, 0.0, 0.0, 0.004],
                [sx, 26.0],
            ));
            let mut t = env.text(&format!("StopName{k}"), &name, 13.0, 600, "Muted");
            call(&mut t, "xy", &[sx, 26.0]);
            out.push(t);
        }
        let mut knob = quad("Knob", [16.0, 30.0], env.color("Text"));
        call(&mut knob, "cornerradius", &[6.0]);
        call(&mut knob, "x", &[x]);
        out.push(knob);
        let mut track = frame("Track", out);
        call(&mut track, "xy", &[tx + tw / 2.0, ty]);
        vec![track]
    }

    /// The value at the track's local `x` (its middle at 0).
    fn value_at(&self, x: f32) -> usize {
        let tw = self.track[2].max(1.0);
        let f = ((x + tw / 2.0) / tw).clamp(0.0, 1.0);
        let n = self.spec.values.len().saturating_sub(1);
        (f * n as f32).round() as usize
    }

    /// The value shown moved to `to`: the picture, the number and the
    /// track follow; the shell hears it.
    fn set(&mut self, to: usize, root: &mut Actor, cx: &mut Cx) {
        let to = to.min(self.spec.values.len().saturating_sub(1));
        if to == self.value {
            return;
        }
        self.value = to;
        self.live_shown = false;
        if let Some(hear) = &self.host.hear {
            hear(Some(to), cx);
        }
        self.ask_still(cx);
        self.refresh(root, cx);
    }

    fn step(&mut self, by: i64, root: &mut Actor, cx: &mut Cx) {
        let n = self.spec.values.len() as i64;
        let to = (self.value as i64 + by).clamp(0, (n - 1).max(0)) as usize;
        self.set(to, root, cx);
    }

    /// The parts that show the value built again in place.
    fn refresh(&mut self, root: &mut Actor, cx: &mut Cx) {
        let fresh = self.content(cx);
        if let Some(c) = hit::find_mut(root, "DialContent") {
            super::refill(c, fresh);
        }
        self.publish();
    }

    /// The picture, the number, the sentence and the track.
    fn content(&self, cx: &mut Cx) -> Actor {
        let mut parts = Vec::new();
        if !matches!(self.spec.picture, DialPicture::None) {
            parts.push(self.picture(cx));
        }
        parts.extend(self.number(self.number_box, self.centred));
        parts.extend(self.track_parts());
        frame("DialContent", parts)
    }

    fn publish(&self) {
        if self.done {
            return;
        }
        let mut st = self.env.state.borrow_mut();
        let drawn = match self.spec.picture {
            DialPicture::Still(_) => self.shown == Some(self.value),
            _ => true,
        };
        st.chooser = Some(super::ChooserState {
            rows: vec![self.spec.id.clone()],
            tiles: Vec::new(),
            focus: self.value,
            drawn: usize::from(drawn),
            stills: usize::from(matches!(self.spec.picture, DialPicture::Still(_))),
            live: usize::from(self.is_live() && (self.live_shown || !matches!(self.spec.picture, DialPicture::Still(_)))),
        });
        st.dial = Some(DialState {
            row: self.spec.id.clone(),
            value: self.value,
            label: self.spec.values.get(self.value).cloned().unwrap_or_default(),
            opened: self.spec.chosen,
            sentence: self.spec.sentence.as_ref().map(|s| s(self.value)).unwrap_or_default(),
            picture: match self.spec.picture {
                DialPicture::None => "none",
                DialPicture::Still(_) => "still",
                DialPicture::Drawn(_) => "drawn",
            }
            .into(),
            drawn,
            live: self.is_live() && (self.live_shown || matches!(self.spec.picture, DialPicture::Drawn(_))),
        });
    }

    /// Leaves: the stills given up, the shell told.
    fn end(&mut self, cx: &mut Cx) {
        if !self.done {
            if !self.stills.stills.is_empty() {
                cx.request(UiRequest::Stills(Stills::default()));
            }
            if let Some(hear) = &self.host.hear {
                hear(None, cx);
            }
        }
        self.done = true;
        let mut st = self.env.state.borrow_mut();
        st.chooser = None;
        st.dial = None;
    }

    /// Back: nothing changed.
    fn cancel(&mut self, cx: &mut Cx) {
        self.end(cx);
        cx.close(true);
    }

    /// Done: the value shown kept (as a pick: the row set as its card's
    /// minus and plus would set it).
    fn keep(&mut self, cx: &mut Cx) {
        let (id, value) = (self.spec.id.clone(), self.value);
        let changed = value != self.spec.chosen;
        if changed {
            (self.host.pick)(&id, value, cx);
        }
        self.end(cx);
        cx.close(!changed);
    }
}

impl Screen for DialDialog {
    fn presentation(&self) -> Option<crate::look::Presentation<'_>> {
        Some(self.env.presentation())
    }

    fn name(&self) -> &str {
        NAME
    }

    fn build(&mut self, cx: &mut Cx) -> Actor {
        self.opened.get_or_insert(cx.time());
        let env = self.env.clone();
        let Area {
            screen,
            zoom,
            panel: [x, y, w, h],
            upright,
        } = self.area;
        let mut children = Vec::new();
        let [sw, sh] = screen;
        children.push(quad_at("Dim", [sw, sh], [0.0, 0.0, 0.0, 0.55], [sw / 2.0, sh / 2.0]));
        let mut ground = quad_at(
            "Panel.Ground",
            [w - 2.0, h - 2.0],
            env.color("Ground"),
            [x + w / 2.0, y + h / 2.0],
        );
        call(&mut ground, "cornerradius", &[10.0]);
        children.push(ground);
        children.push(env.component("Dialog", "Panel", &look::Spec::new([w, h], ""), "Panel", [x, y]));
        let mut title = env.text("Title", &self.spec.title, 18.0, 700, "Text");
        look::ellipsized(&mut title, w - 2.0 * PAD - 120.0);
        children.push(left(title, x + PAD, y + 30.0));
        let done = common::done();
        let cw = look::mono_width(&done, 14.0) + 28.0;
        children.push(super::dialog::button(
            &env,
            "Close",
            &done,
            [x + w - PAD - cw / 2.0, y + 30.0],
            cw,
            "Button",
        ));
        let mut top = y + TITLE - 8.0;
        let most = if h < 360.0 { 1 } else { 2 };
        let mut lines = super::dialog::wrap_lines(&self.spec.lead, w - 2.0 * PAD, 13.0);
        if lines.len() > most {
            lines.truncate(most);
            if let Some(l) = lines.last_mut() {
                l.push('…');
            }
        }
        for (i, l) in lines.iter().enumerate() {
            let mut lead = env.text(&format!("Lead{i}"), l, 13.0, 400, "Muted");
            look::ellipsized(&mut lead, w - 2.0 * PAD);
            children.push(left(lead, x + PAD, top + LEAD / 2.0));
            top += LEAD;
        }
        top += 12.0;
        // The track along the foot, the picture and the number above it.
        let bottom = y + h - PAD;
        let ty = bottom - TRACK_H + 18.0;
        // Room at each end for a stop's name ("100 songs").
        let inner = [x + PAD + 44.0, w - 2.0 * PAD - 88.0];
        self.track = [inner[0], ty, inner[1]];
        let room = [x + PAD, top, w - 2.0 * PAD, (ty - 24.0 - top).max(40.0)];
        let has_picture = !matches!(self.spec.picture, DialPicture::None);
        let [rx, ry, rw, rh] = room;
        let [nw, nh] = self.spec.size;
        let tall = upright || rw < rh * 1.1;
        self.short = rh < 300.0;
        if !has_picture {
            self.picture_box = [0.0; 4];
            self.number_box = [rx, ry + rh * 0.2, rw];
            self.centred = true;
        } else if tall {
            // The picture over the number (an upright phone).
            let words = 150.0;
            let k = (rw / nw).min((rh - words).max(rh * 0.4) / nh);
            let (pw, ph) = (nw * k, nh * k);
            self.picture_box = [rx + (rw - pw) / 2.0, ry, pw, ph];
            self.number_box = [rx, ry + ph + 10.0, rw];
            self.centred = true;
        } else {
            // The picture at the left, the number beside it.
            let k = (rh / nh).min(rw * 0.6 / nw);
            let (pw, ph) = (nw * k, nh * k);
            self.picture_box = [rx, ry + (rh - ph) / 2.0, pw, ph];
            let col = rx + pw + 32.0;
            let top = if self.short { ry } else { ry + rh * 0.18 };
            self.number_box = [col, top, (rx + rw - col).max(80.0)];
            self.centred = false;
        }
        children.push(self.content(cx));
        let mut root = super::dialog::dialog_root(children);
        if zoom != 1.0 {
            call(&mut root, "zoom", &[zoom]);
        }
        self.ask_still(cx);
        self.publish();
        root
    }

    fn animating(&self) -> bool {
        !self.done
            && match self.spec.picture {
                DialPicture::None => false,
                DialPicture::Drawn(_) => self.is_live(),
                DialPicture::Still(_) => self.shown != Some(self.value) || (self.is_live() && !self.live_shown),
            }
    }

    fn update(&mut self, _dt: f32, root: &mut Actor, cx: &mut Cx) {
        self.opened.get_or_insert(cx.time());
        if self.done {
            return;
        }
        if let Some(area) = self.follow.as_ref().map(|a| a.0.get())
            && area != self.area
        {
            self.area = area;
            *root = self.build(cx);
            super::finish_all(root);
            cx.focus("Track");
        }
        if self.env.reduced() != self.reduced {
            self.reduced = self.env.reduced();
            self.live_shown = false;
            self.ask_still(cx);
            self.refresh(root, cx);
        }
        self.stills.clock.set(cx.time());
        // The value's still (or its first live frame) in.
        if matches!(self.spec.picture, DialPicture::Still(_)) {
            let (still, live) = {
                let d = self.stills.drawn.borrow();
                let source = self.source(self.value);
                (
                    self.shown != Some(self.value) && d.contains(&source),
                    self.is_live() && !self.live_shown && d.contains(&live_source(&source)),
                )
            };
            if still || live {
                self.shown = Some(self.value);
                self.live_shown |= live;
                self.refresh(root, cx);
            }
        } else if self.is_live() {
            // A moving drawing, drawn again as it is now.
            let fresh = self.picture(cx);
            if let Some(p) = hit::find_mut(root, "DialPicture") {
                *p = fresh;
            }
        }
    }

    fn focusables(&self) -> Vec<Focusable> {
        let mut track = Focusable::new("Track");
        track.up = Some("Close".into());
        let mut close = Focusable::new("Close");
        close.down = Some("Track".into());
        vec![track, close]
    }

    fn message(&mut self, m: &Message, root: &mut Actor, cx: &mut Cx) {
        if matches!(m.name.as_str(), DEVICE_RECOVERED | DEVICE_CHANGED) && !self.done {
            self.shown = None;
            self.live_shown = false;
            self.stills = Stills {
                owner: Rc::downgrade(&self.alive),
                ..Stills::default()
            };
            self.ask_still(cx);
            self.refresh(root, cx);
        }
    }

    fn input(&mut self, input: &Input, root: &mut Actor, cx: &mut Cx) -> Handled {
        let on_track = cx.focused() != Some("Close");
        match input {
            Input::Activate { name } if name == "Close" || name == "Track" => {
                self.keep(cx);
                Handled::Yes
            }
            Input::Menu {
                action: MenuAction::Back,
                ..
            }
            | Input::Outside => {
                self.cancel(cx);
                Handled::Yes
            }
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } if t.name.starts_with("Dim") => {
                self.cancel(cx);
                Handled::Yes
            }
            Input::Menu {
                action: action @ (MenuAction::Left | MenuAction::Right),
                ..
            } if on_track => {
                let by = if cx.shift() { 1 } else { self.spec.coarse.max(1) } as i64;
                let by = if *action == MenuAction::Left { -by } else { by };
                self.step(by, root, cx);
                Handled::Yes
            }
            Input::Menu {
                action: action @ (MenuAction::Previous | MenuAction::Next),
                ..
            } => {
                cx.focus("Track");
                self.step(if *action == MenuAction::Previous { -1 } else { 1 }, root, cx);
                Handled::Yes
            }
            Input::Step { by } => {
                cx.focus("Track");
                self.step(i64::from(*by), root, cx);
                Handled::Yes
            }
            Input::Key(k)
                if k.down && !k.composing && !k.modifiers.any_but_shift() && {
                    matches!(k.code.as_str(), "Minus" | "NumpadSubtract" | "Equal" | "NumpadAdd")
                } =>
            {
                let by = if matches!(k.code.as_str(), "Minus" | "NumpadSubtract") { -1 } else { 1 };
                cx.focus("Track");
                self.step(by, root, cx);
                Handled::Yes
            }
            // A stop's name tapped: that stop.
            Input::Pointer {
                target: Some(t),
                gesture: Gesture::Tap,
                ..
            } if t.name.strip_prefix("Stop").is_some_and(|k| k.parse::<usize>().is_ok()) => {
                if let Some(&s) = t
                    .name
                    .strip_prefix("Stop")
                    .and_then(|k| k.parse::<usize>().ok())
                    .and_then(|k| self.spec.stops.get(k))
                {
                    cx.focus("Track");
                    self.set(s, root, cx);
                }
                Handled::Yes
            }
            // The track pressed, dragged or tapped: the value there.
            Input::Pointer {
                target,
                gesture,
                pos,
                ..
            } if self.sliding || target.as_ref().is_some_and(|t| t.within("Track")) => {
                // A press on a stop's name: that stop (a touch's tap may
                // come as a press and a release alone).
                let stop = target
                    .as_ref()
                    .and_then(|t| {
                        t.chain
                            .iter()
                            .find_map(|n| n.strip_prefix("Stop")?.parse::<usize>().ok())
                    })
                    .and_then(|k| self.spec.stops.get(k).copied());
                match gesture {
                    Gesture::Press | Gesture::Tap if stop.is_some() && !self.sliding => {
                        cx.focus("Track");
                        if let Some(s) = stop {
                            self.set(s, root, cx);
                        }
                    }
                    Gesture::Press | Gesture::DragStart | Gesture::Tap | Gesture::Drag { .. } => {
                        self.sliding = !matches!(gesture, Gesture::Tap);
                        cx.focus("Track");
                        if let Some([x, _]) = hit::local_point(root, &hit::IDENTITY, "Track", *pos) {
                            let to = self.value_at(x);
                            self.set(to, root, cx);
                        }
                    }
                    Gesture::DragEnd { .. } => {
                        if let Some([x, _]) = hit::local_point(root, &hit::IDENTITY, "Track", *pos) {
                            let to = self.value_at(x);
                            self.set(to, root, cx);
                        }
                        self.sliding = false;
                    }
                    _ => self.sliding = false,
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}
