//! Calibration's picture (round PX-D, `docs/plans/ui-levels.md`, section
//! 29): three things that should happen at one instant and do not, on one
//! time axis, a line at the instant the game's clock says (the critical
//! line) and each of the three a little off it:
//!
//! - the **picture**: a note reaching its receptor, played by the engine
//!   and drawn by the field preview in the player's skin (a scene, round
//!   PX-A), at the top;
//! - the **sound**: calibration's own click (`ddi_session::calibration::
//!   click`, [`click`] here, held equal by the session's tests) as the
//!   chart editor's audio view draws a waveform, each moment its loudest
//!   span in `Editor.Audio.Wave` and its mean in `Editor.Audio.Rms`, in
//!   the middle;
//! - the **press**: the lane's key as the shortcut indicators draw it,
//!   going down as the start prompt's diagram presses it, at the bottom.
//!
//! Two forms of it: the still (the card's: each of the three at its own
//! moment, a mark from the line to it), and the animation (a beat looping
//! at a quarter of its speed, a cursor sweeping the axis, each of the
//! three marked as it comes, the line lit as the cursor crosses it),
//! which no card shows today ([`animated`]: for the review's sheets and
//! clips; a moving card is the maintainer's to decide).

use std::rc::Rc;

use ddi_actor::Actor;
use ddi_engine::demo::scene::{Framing, Scene, SceneKind, SceneNote, ScenePress};

use super::Env;
use super::chooser::{DrawFn, Picture, StillPicture};
use super::frame;
use super::options_cards_art::{alpha, piece};
use crate::look::call;
use crate::state::settings::Settings;

/// The picture's natural size (upright, as a card's picture is).
pub const NATURAL: [f32; 2] = [240.0, 300.0];

/// Seconds the picture's width spans.
const SPAN: f64 = 0.25;
/// Where each of the three falls from the critical line, in seconds: the
/// picture early, the press a little late, the sound later.
pub const PICTURE_AT: f64 = -0.035;
pub const PRESS_AT: f64 = 0.02;
pub const SOUND_AT: f64 = 0.055;

/// The scene's tempo and a beat's ticks.
const BPM: f64 = 120.0;
const B: i64 = ddi_chart::TICKS_PER_BEAT as i64;
/// The lane the note comes down and the key presses (Down).
const LANE: u8 = 1;
/// A lane's share of the picture's width.
const LANE_W: f32 = 0.3;
/// The receptors' share of the height from the top.
const RECEPTORS: f32 = 0.2;
/// The bands: the picture's bottom, the sound's and the press's, as
/// shares of the height.
const PICTURE_END: f32 = 0.44;
const SOUND_END: f32 = 0.7;
/// The animation's speed: a quarter of the scene's.
const SLOW: f64 = 0.25;

/// Where a second `t` from the critical line falls across the picture, as
/// a share of its width.
fn x_of(t: f64) -> f32 {
    (0.5 + t / SPAN) as f32
}

/// The critical instant in the scene's seconds (its note arrives
/// [`PICTURE_AT`] from it).
fn critical(scene: &Scene) -> f64 {
    arrival(scene) - PICTURE_AT
}

/// The note's arrival in the scene's seconds.
fn arrival(scene: &Scene) -> f64 {
    scene.moment_seconds()
}

/// One click at `rate`, `(amp, hz)`: calibration's, as
/// `ddi_session::calibration::click` makes it (30 ms of a sine dying away
/// fast, loud from its first sample).
pub fn click(rate: f32, (amp, hz): (f32, f32)) -> Vec<f32> {
    let n = (rate * 0.03) as usize;
    (0..n)
        .map(|i| {
            let t = i as f32 / rate;
            let env = (-t * 300.0).exp();
            (t * hz * std::f32::consts::TAU).sin() * env * amp
        })
        .collect()
}

/// Calibration's note click (`ddi_session::calibration::NOTE_CLICK`).
pub const NOTE_CLICK: (f32, f32) = (0.9, 1000.0);

/// The scene: a note every two beats down the lane, pressed
/// [`PRESS_AT`] − [`PICTURE_AT`] after it arrives, the still at the
/// arrival of the second.
pub fn scene(settings: &Settings) -> (Settings, Scene) {
    let mut s = settings.clone();
    super::options_choosers::plain_notes(&mut s);
    s.transform = Default::default();
    s.style = "dance-single".into();
    s.speed = 2.0;
    s.reverse = false;
    let notes: Vec<SceneNote> = (0..3)
        .map(|k| SceneNote {
            tick: B + k * 2 * B,
            lane: LANE,
            kind: SceneKind::Tap,
        })
        .collect();
    let presses = notes
        .iter()
        .map(|n| ScenePress::at(n.tick, n.lane).late(PRESS_AT - PICTURE_AT))
        .collect();
    let x_v = x_of(PICTURE_AT);
    let mut sc = Scene::new(
        BPM,
        notes,
        presses,
        6 * B,
        3 * B,
        Framing::Field {
            lane: LANE_W,
            // Lane 1's middle at the picture's moment.
            at: x_v + 0.5 * LANE_W,
            receptors: RECEPTORS,
            hud: false,
        },
    );
    sc.from = 0;
    (s, sc)
}

/// The card's still.
pub fn still(settings: &Settings) -> Picture {
    let (s, sc) = scene(settings);
    let over = over(sc.clone(), false);
    StillPicture::scene(s, sc, Some(over))
}

/// The animation: the scene live at a quarter of its speed, the over on
/// the same clock (the chooser's live tiles' clock, `cx.time()`).
pub fn animated(settings: &Settings) -> Picture {
    let (s, mut sc) = scene(settings);
    sc.rate = SLOW;
    let over = over(sc.clone(), true);
    let mut p = StillPicture::scene(s, sc, Some(over));
    if let Picture::Still(sp) = &mut p {
        sp.moves = true;
    }
    p
}

/// What is drawn over the field: the bands' grounds hiding the other
/// lanes, the sound's waveform, the key, the critical line and each one's
/// mark; `live`, at the scene's second now (else the still's).
fn over(scene: Scene, live: bool) -> DrawFn {
    Rc::new(move |env, [w, h], cx| {
        // Seconds from the critical line now; `None` for the still (each
        // of the three shown at its own moment).
        let now = live.then(|| scene.looped(cx.time()) - critical(&scene));
        draw(env, [w, h], now, cx)
    })
}

/// The picture over the field, `now` seconds from the critical line where
/// it moves.
pub fn draw(env: &Env, [w, h]: [f32; 2], now: Option<f64>, cx: &mut crate::Cx) -> Actor {
    let mut c = Vec::new();
    let ground = env.color("Preview");
    let left = -w / 2.0;
    let top = -h / 2.0;
    let x = |t: f64| left + x_of(t) * w;
    let reached = |t: f64| now.is_none_or(|n| n >= t);
    // The picture's band: only the lane's receptor, the others hidden.
    let pb = h * PICTURE_END;
    let xv = x(PICTURE_AT);
    // Half a lane each side: the neighbors' receptors hidden.
    let keep = w * LANE_W * 0.5;
    let lw = (xv - keep) - left;
    if lw > 0.0 {
        c.push(piece("HideLeft", [lw, pb], [left + lw / 2.0, top + pb / 2.0], ground, 0.0));
    }
    let rw = (w / 2.0) - (xv + keep);
    if rw > 0.0 {
        c.push(piece("HideRight", [rw, pb], [w / 2.0 - rw / 2.0, top + pb / 2.0], ground, 0.0));
    }
    // The sound's and the press's bands, on the ground.
    let rest = h - pb;
    c.push(piece("Below", [w, rest], [0.0, top + pb + rest / 2.0], ground, 0.0));
    for (name, y) in [("Edge0", top + pb), ("Edge1", top + h * SOUND_END)] {
        c.push(piece(name, [w * 0.92, 1.0], [0.0, y], alpha(env.color("Line2"), 0.8), 0.0));
    }
    // The sound: calibration's click, a column a moment, its loudest and
    // its mean as the editor's audio view draws them.
    let sy = top + h * (PICTURE_END + SOUND_END) / 2.0;
    let half = h * (SOUND_END - PICTURE_END) * 0.38;
    let columns = 72usize;
    let rate = 48_000.0f32;
    let samples = click(rate, NOTE_CLICK);
    let col_w = w / columns as f32;
    let wave = env.color("Editor.Audio.Wave");
    let rms = env.color("Editor.Audio.Rms");
    c.push(piece("SoundLine", [w * 0.92, 1.0], [0.0, sy], alpha(wave, 0.35), 0.0));
    for k in 0..columns {
        let t0 = (k as f64 / columns as f64 - 0.5) * SPAN;
        let t1 = t0 + SPAN / columns as f64;
        if !reached(t0) {
            continue;
        }
        let from = (((t0 - SOUND_AT) * f64::from(rate)).max(0.0)) as usize;
        let to = (((t1 - SOUND_AT) * f64::from(rate)).max(0.0)) as usize;
        let part = samples.get(from.min(samples.len())..to.min(samples.len())).unwrap_or(&[]);
        if part.is_empty() {
            continue;
        }
        let (lo, hi) = part.iter().fold((0.0f32, 0.0f32), |(l, m), &v| (l.min(v), m.max(v)));
        let mean = (part.iter().map(|v| v * v).sum::<f32>() / part.len() as f32).sqrt();
        let cx_ = left + (k as f32 + 0.5) * col_w;
        let tall = ((hi - lo) * half).max(1.0);
        c.push(piece(&format!("Wave{k}"), [col_w * 0.8, tall], [cx_, sy - (hi + lo) / 2.0 * half], wave, 0.0));
        c.push(piece(&format!("Rms{k}"), [col_w * 0.8, (2.0 * mean * half).max(1.0)], [cx_, sy], rms, 0.0));
    }
    // The press: the lane's key as the footer draws it, down from its
    // moment on (as the start prompt's diagram presses it).
    use crate::keycaps::{Arrow, KeyboardKey, Keycap};
    let ky = top + h * (SOUND_END + 1.0) / 2.0;
    let (mut key, kw) = super::key_hint(env, "Key", &[Keycap::Key(KeyboardKey::Arrow(Arrow::Down))], "", cx);
    let zoom = (h * (1.0 - SOUND_END) * 0.55 / 26.0).min(w * 0.3 / kw.max(1.0));
    let down = reached(PRESS_AT);
    let dy = if down { 2.271 * 26.0 / 32.0 * zoom } else { 0.0 };
    call(&mut key, "zoom", &[zoom]);
    call(&mut key, "xy", &[x(PRESS_AT), ky + dy]);
    c.push(key);
    // Each one's mark: from the critical line to its moment, along its
    // band's top, a dot where it happens (lit as it comes, live).
    let mark = env.color("Gold");
    let line = (h * 0.008).max(1.0);
    for (name, t, y) in [
        ("Picture", PICTURE_AT, top + pb * 0.06 + line),
        ("Sound", SOUND_AT, top + pb + line * 3.0),
        ("Press", PRESS_AT, top + h * SOUND_END + line * 3.0),
    ] {
        let lit = reached(t);
        let a = if lit { 1.0 } else { 0.35 };
        let (x0, x1) = (x(0.0).min(x(t)), x(0.0).max(x(t)));
        c.push(piece(&format!("{name}Span"), [x1 - x0, line], [(x0 + x1) / 2.0, y], alpha(mark, 0.8 * a), line / 2.0));
        let d = line * 4.0;
        let mut dot = piece(&format!("{name}Mark"), [d, d], [x(t), y], alpha(mark, a), d / 2.0);
        if just(now, t) {
            call(&mut dot, "zoom", &[1.6]);
        }
        c.push(dot);
    }
    // The critical line, lit as the cursor crosses it.
    let lit = just(now, 0.0);
    let lw = (w * 0.012).max(1.5) * if lit { 1.8 } else { 1.0 };
    c.push(piece("Critical", [lw, h], [x(0.0), 0.0], alpha(env.color("Text"), if lit { 1.0 } else { 0.85 }), lw / 2.0));
    // Live: the cursor, now, while it is on the axis.
    if let Some(n) = now
        && n.abs() < SPAN / 2.0
    {
        c.push(piece("Now", [1.0, h], [x(n), 0.0], alpha(env.color("Accent"), 0.7), 0.0));
    }
    frame("Calibration", c)
}

/// Whether `now` is within a moment after `t` (its mark lit).
fn just(now: Option<f64>, t: f64) -> bool {
    now.is_some_and(|n| n >= t && n < t + 0.03)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three fall where the picture puts them: the scene's note
    /// arrives at its moment, pressed after it by the press's offset less
    /// the picture's, on the axis left to right picture, line, press,
    /// sound.
    #[test]
    fn the_three_fall_off_the_line_in_order() {
        let (_, sc) = scene(&Settings::default());
        let note = sc.notes.iter().find(|n| n.tick == sc.moment).expect("a note at the moment");
        let press = sc.presses.iter().find(|p| p.tick == note.tick).expect("pressed");
        assert!((press.late - (PRESS_AT - PICTURE_AT)).abs() < 1e-12);
        assert!(x_of(PICTURE_AT) < 0.5 && 0.5 < x_of(PRESS_AT) && x_of(PRESS_AT) < x_of(SOUND_AT));
        assert!(x_of(SOUND_AT) + 0.03 / SPAN as f32 <= 1.0, "the click's 30 ms on the axis");
        assert!((critical(&sc) - arrival(&sc) + PICTURE_AT).abs() < 1e-12);
    }
}
