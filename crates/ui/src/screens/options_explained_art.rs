//! The Explained choosers' diagrams (round ST5, `super::options_explained`):
//! each fills a picture `size` virtual pixels around its middle (`[0, 0]`),
//! in the look's colors, with no words but the number a play shows (Score
//! display) and a song's place in a sequence (Repeats). Numbers drawn are
//! the rules' own: the windows from a ruleset's judge table, a miss's share
//! of the life, the awards from the room's table. (Turn's and Scroll
//! action's are the game's own scenes since round PX-A,
//! `super::options_scenes`.)

use ddi_actor::Actor;
use ddi_engine::rules::Ruleset;

use super::Env;
use super::frame;
use super::options_cards_art::{alpha, bar, cross, piece, ring};
use crate::look::call;
use crate::screen::Cx;

/// A ruleset's windows around the beat, best first: each `[early, late]`
/// in seconds and its tier's color.
#[derive(Clone, Debug)]
pub struct Windows {
    pub bands: Vec<([f64; 2], [f32; 4])>,
}

impl Windows {
    /// `rules`' tiers as its judge table bounds them (scaled), the W0
    /// window first where it has one, in its palette's colors.
    pub fn of(rules: &Ruleset) -> Windows {
        use ddi_engine::rules::Judgement;
        let colors = rules.names.palette.colors();
        let mut bands = Vec::new();
        if let Some(w0) = rules.judge.w0 {
            let s = rules.judge.scaled(w0);
            bands.push(([s, s], colors.w0));
        }
        for (k, tier) in Judgement::ALL[..5].iter().enumerate() {
            if let Some(w) = rules.judge.window(*tier) {
                bands.push(([w.early, w.late], colors.tiers[k]));
            }
        }
        Windows { bands }
    }

    /// The widest bound, seconds.
    pub fn widest(&self) -> f64 {
        self.bands
            .iter()
            .map(|(b, _)| b[0].max(b[1]))
            .fold(0.0, f64::max)
    }
}

/// The windows around the beat: a band a tier, widest under, each as wide
/// as its window on a scale where `widest` seconds is the picture's half
/// less a margin, the beat a line through them; where `loss` is given, a
/// life bar under them with the share a miss takes in red.
pub fn windows(env: &Env, [w, h]: [f32; 2], win: &Windows, widest: f64, loss: Option<f32>) -> Actor {
    let half = w * 0.44;
    let k = half / widest.max(1e-6) as f32;
    let tall = if loss.is_some() { h * 0.42 } else { h * 0.6 };
    let y = if loss.is_some() { -h * 0.14 } else { 0.0 };
    let mut c = Vec::new();
    // Widest first, so each narrower one sits on it; the narrower a tier,
    // the taller its band (a target's bull's-eye from the side).
    let n = win.bands.len().max(1);
    for (i, ([early, late], color)) in win.bands.iter().enumerate().rev() {
        let (a, b) = (-(*early as f32) * k, *late as f32 * k);
        let bh = tall * (0.5 + 0.5 * (n - i) as f32 / n as f32);
        c.push(piece(
            &format!("Tier{i}"),
            [(b - a).max(1.5), bh],
            [(a + b) / 2.0, y],
            *color,
            2.0,
        ));
    }
    // The beat.
    c.push(piece("Beat", [2.0, tall * 1.25], [0.0, y], env.color("Ground"), 0.0));
    if let Some(share) = loss {
        let gw = w * 0.8;
        let gh = (h * 0.11).max(5.0);
        let gy = h * 0.32;
        c.extend(ring("Gauge", [gw + 4.0, gh + 4.0], [0.0, gy], 1.2, env.color("Line2")));
        c.push(piece("Life", [gw, gh], [0.0, gy], alpha(env.color("Graph.Line"), 0.85), 0.0));
        let lw = gw * share.clamp(0.0, 1.0);
        c.push(piece("Lost", [lw, gh], [gw / 2.0 - lw / 2.0, gy], env.color("Danger"), 0.0));
    }
    frame("Windows", c)
}

/// A lane's glyph of `layout` (its receptor's shape), `s` across at `at`.
fn glyph(layout: &ddi_chart::Layout, lane: usize, s: f32, at: [f32; 2], color: [f32; 4], cx: &mut Cx) -> Actor {
    let texture = cx.texture(crate::touch_controls::glyphs::SOURCE, 256.0);
    let mut a = match crate::touch_controls::glyph(layout, lane) {
        Some(g) => super::prompt_controls::glyph_sprite(g, texture, s, color),
        None => piece("", [s * 0.7, s * 0.7], [0.0, 0.0], color, s * 0.35),
    };
    call(&mut a, "xy", &at);
    a
}

/// A hold of `s` across from `top` to `bottom` at `x`: its head an arrow,
/// its body down to its end.
fn hold_at(env: &Env, name: &str, s: f32, x: f32, top: f32, bottom: f32, cx: &mut Cx) -> Vec<Actor> {
    let layout = ddi_chart::Layout::dance_single();
    vec![
        piece(&format!("{name}.Body"), [s * 0.55, bottom - top], [x, (top + bottom) / 2.0], alpha(env.color("Accent"), 0.45), s * 0.2),
        glyph(&layout, 1, s, [x, top], env.color("Accent"), cx),
    ]
}

/// Holds: by game (Pump's ticked beside dance's), dance (one judgment at
/// its end), ticked (a judgment at each tick while held).
pub fn holds(env: &Env, [w, h]: [f32; 2], kind: usize, cx: &mut Cx) -> Actor {
    let s = (h * 0.22).min(w * 0.14);
    let (top, bottom) = (-h * 0.34, h * 0.36);
    let mut c = Vec::new();
    let good = env.color("Graph.Line");
    let ticked = |c: &mut Vec<Actor>, x: f32| {
        for t in 0..4 {
            let y = top + s * 0.7 + t as f32 * (bottom - top - s * 0.7) / 3.5;
            c.push(piece(&format!("Tick{x}.{t}"), [s * 0.36, s * 0.36], [x + s * 0.75, y], good, s * 0.18));
        }
    };
    let ended = |c: &mut Vec<Actor>, x: f32| {
        c.push(piece(&format!("End{x}"), [s * 0.5, s * 0.5], [x + s * 0.8, bottom], good, s * 0.25));
    };
    match kind {
        0 => {
            c.extend(hold_at(env, "Pump", s, -w * 0.22, top, bottom, cx));
            ticked(&mut c, -w * 0.22);
            c.extend(hold_at(env, "Dance", s, w * 0.18, top, bottom, cx));
            ended(&mut c, w * 0.18);
        }
        1 => {
            c.extend(hold_at(env, "Dance", s, 0.0, top, bottom, cx));
            ended(&mut c, 0.0);
        }
        _ => {
            c.extend(hold_at(env, "Ticked", s, 0.0, top, bottom, cx));
            ticked(&mut c, 0.0);
        }
    }
    frame("Holds", c)
}

/// Life: a bar, or a battery of lives (one gone).
pub fn life(env: &Env, [w, h]: [f32; 2], battery: bool) -> Actor {
    if battery {
        return lives_lost(env, [w, h], 4, 1);
    }
    let gw = w * 0.8;
    let gh = (h * 0.2).max(6.0);
    let mut c = ring("Gauge", [gw + 4.0, gh + 4.0], [0.0, 0.0], 1.4, env.color("Line2"));
    let lw = gw * 0.64;
    c.push(piece("Life", [lw, gh], [-gw / 2.0 + lw / 2.0, 0.0], alpha(env.color("Graph.Line"), 0.85), 0.0));
    frame("Life", c)
}

/// A battery of `n` lives.
pub fn lives(env: &Env, size: [f32; 2], n: usize) -> Actor {
    lives_lost(env, size, n, 0)
}

/// `n` lives, the last `lost` of them gone.
fn lives_lost(env: &Env, [w, h]: [f32; 2], n: usize, lost: usize) -> Actor {
    let per = n.clamp(1, 5);
    let rows = n.div_ceil(per);
    let gap = w * 0.03;
    let cw = ((w * 0.86 - gap * (per - 1) as f32) / per as f32).min(h * 0.8 / rows as f32 * 0.6);
    let ch = cw * 1.5;
    let mut c = Vec::new();
    for k in 0..n {
        let (r, col) = (k / per, k % per);
        let in_row = (n - r * per).min(per);
        let x = -(in_row as f32 * (cw + gap) - gap) / 2.0 + cw / 2.0 + col as f32 * (cw + gap);
        let y = -(rows as f32 * (ch + gap) - gap) / 2.0 + ch / 2.0 + r as f32 * (ch + gap);
        if k + lost >= n {
            c.extend(ring(&format!("Gone{k}"), [cw, ch], [x, y], 1.4, env.color("Danger")));
        } else {
            c.push(piece(&format!("Life{k}"), [cw, ch], [x, y], alpha(env.color("Graph.Line"), 0.85), cw * 0.16));
        }
    }
    frame("Lives", c)
}

/// The song's line and where an empty life leaves it, by Fail's value:
/// at once the song ends there; delayed, it plays on, failed; at the end,
/// the life filled again and the play passes; off, never failed. A room's
/// When life runs out draws Play on as delayed and Out as at once.
pub fn fail(env: &Env, [w, h]: [f32; 2], kind: usize) -> Actor {
    let (x0, x1) = (-w * 0.42, w * 0.42);
    let at = x0 + (x1 - x0) * 0.42;
    let y = h * 0.12;
    let thick = (h * 0.06).max(3.0);
    let accent = env.color("Accent");
    let danger = env.color("Danger");
    let mut c = Vec::new();
    // The life above the line: emptying to its point.
    let lh = h * 0.3;
    let ly = -h * 0.22;
    let life = alpha(env.color("Graph.Line"), 0.8);
    c.push(bar("LifeDown", [x0, ly - lh / 2.0], [at, ly + lh / 2.0], thick * 0.6, life));
    c.push(piece("Empty", [thick * 1.4, thick * 1.4], [at, ly + lh / 2.0], danger, thick * 0.7));
    match kind {
        // At once: the song stops there.
        0 => {
            c.push(bar("Played", [x0, y], [at, y], thick, accent));
            c.push(bar("Rest", [at, y], [x1, y], thick * 0.4, alpha(env.color("Line2"), 0.6)));
            let (a, b) = ([at - thick * 1.6, y - thick * 1.6], [at + thick * 1.6, y + thick * 1.6]);
            c.extend(cross("Stop", a, b, thick * 0.7, danger));
        }
        // Delayed: failed there, played on to the end.
        1 => {
            c.push(bar("Played", [x0, y], [at, y], thick, accent));
            c.push(bar("Failed", [at, y], [x1, y], thick, alpha(danger, 0.8)));
            c.push(piece("Mark", [thick * 0.8, thick * 3.0], [at, y], danger, 0.0));
            c.push(piece("End", [thick * 0.8, thick * 3.0], [x1, y], env.color("Text"), 0.0));
        }
        // At the end: filled again, so passed at the end.
        2 => {
            c.push(bar("LifeUp", [at, ly + lh / 2.0], [x1, ly - lh * 0.2], thick * 0.6, life));
            c.push(bar("Played", [x0, y], [x1, y], thick, accent));
            c.push(piece("Check", [thick * 2.4, thick * 2.4], [x1, y], env.color("Graph.Line"), thick * 1.2));
        }
        // Off: never failed.
        _ => {
            c.push(bar("Played", [x0, y], [x1, y], thick, accent));
            c.push(piece("End", [thick * 0.8, thick * 3.0], [x1, y], env.color("Text"), 0.0));
        }
    }
    frame("Fail", c)
}

/// Score display: the number as the play shows it, the score's points or
/// the percent.
pub fn score(env: &Env, [w, h]: [f32; 2], percent: bool) -> Actor {
    let text = if percent { "98.76%" } else { "7,012,840" };
    let size = (h * 0.34).min(w * 0.13);
    let mut t = env.text("Number", &ddi_l10n::UiText::data(text), size, 700, "Text");
    call(&mut t, "maxwidth", &[w * 0.9]);
    frame("Score", vec![t])
}

/// A radar of `spokes` spokes, its shape outlined over them.
pub fn radar(env: &Env, [w, h]: [f32; 2], spokes: usize) -> Actor {
    let r = h.min(w) * 0.42;
    let values = [0.8f32, 0.55, 0.9, 0.4, 0.7, 0.6, 0.85, 0.5];
    let point = |k: usize, v: f32| {
        let a = std::f32::consts::TAU * k as f32 / spokes as f32 - std::f32::consts::FRAC_PI_2;
        [a.cos() * r * v, a.sin() * r * v]
    };
    let mut c = Vec::new();
    for k in 0..spokes {
        c.push(bar(&format!("Spoke{k}"), [0.0, 0.0], point(k, 1.0), 1.2, env.color("Line2")));
    }
    let color = env.color("Radar.Line");
    for k in 0..spokes {
        let (a, b) = (point(k, values[k]), point((k + 1) % spokes, values[(k + 1) % spokes]));
        c.push(bar(&format!("Edge{k}"), a, b, 2.4, color));
        c.push(piece(&format!("Dot{k}"), [5.0, 5.0], a, color, 2.5));
    }
    frame("Radar", c)
}

/// Room songs ahead (round PX-H): the room's Room songs list as its song
/// select draws it, placed by the list's own wheel (`look::wheel`, as
/// the home's Songs tile), each row's title and its line as the room
/// writes it (`select_room`: the artist, who added it, and its state on
/// this device, "On this device" or "Not loaded yet"; the picker's
/// resting song "… is on it"). `kind` is Room songs ahead's value:
/// Everything, every song on this device; Likely next, the one the
/// picker is on and the newest added; Off, none (each read once it is
/// picked). A row not on this device is dimmed whole (its banner, title
/// and line), and each row ends in the players panel's state icon
/// (`select::state_icon`): Ready's filled disc with its check where the
/// song is on this device, Not ready's open ring where it is not.
pub fn room_songs(env: &Env, [w, h]: [f32; 2], kind: usize) -> Actor {
    use ddi_l10n::msg::room as rm;
    let look = &*env.look;
    let pitch = crate::look::metric(look, "Select.Wheel.Row", 56.0);
    let big = crate::look::metric(look, "Select.Wheel.Selected", 76.0);
    let row = pitch - crate::look::metric(look, "Select.Wheel.Gap", 6.0);
    // The songs shown, by title as the list sorts them: title, artist,
    // who added it (a roster name; `None` the player), and whether it is
    // among the newest added.
    let names: Vec<&str> = crate::state::cpu_roster::catalog().iter().map(|c| &*c.name).collect();
    let name = |k: usize| names.get(k).copied().unwrap_or("Mika").to_string();
    #[rustfmt::skip]
    let songs: [(&str, &str, Option<usize>, bool); 5] = [
        ("Afterglow Relay", "Noon Lantern", Some(0), false),
        ("Blue Static", "Kasa", None, true),
        ("Clockwork Garden", "Ivy Meridian", Some(1), false),
        ("Daybreak Circuit", "Ribbon", Some(2), true),
        ("Echo Parade", "Tamsin Vale", Some(0), false),
    ];
    // The one the picker rests on: the middle row, outlined as chosen.
    let spot = 2usize;
    let reach = 2i32;
    let rows: Vec<(i32, crate::look::WheelPlace, f32, f32)> = (-reach..=reach)
        .map(|d| {
            let place = crate::look::wheel(look, "Wheel", d as f32);
            let height = if d == 0 { big } else { row };
            (d, place, d as f32 * pitch + place.y - row / 2.0, height)
        })
        .collect();
    let top = rows.iter().map(|r| r.2).fold(f32::INFINITY, f32::min);
    let bottom = rows.iter().map(|r| r.2 + r.3).fold(f32::NEG_INFINITY, f32::max);
    let k = h * 0.96 / (bottom - top);
    let list_w = w * 0.98 / k;
    let mid = (top + bottom) / 2.0;
    let hues = ["Gold", "Accent", "Secondary", "Attack.Line", "Accent"];
    let mut c = Vec::new();
    for (n, (d, place, y, height)) in rows.into_iter().enumerate() {
        let chosen = d == 0;
        let (title, artist, by, newest) = songs[n];
        let here = match kind {
            0 => true,
            1 => n == spot || newest,
            _ => false,
        };
        let state = if here { rm::song_ready() } else { rm::song_not_loaded() };
        let by = match by {
            None => rm::song_added_by_you(),
            Some(i) => rm::song_added_by(name(i + 3)),
        };
        let line = if n == spot {
            rm::song_line_spotlight(artist, state, by, name(0))
        } else {
            rm::song_line(artist, state, by)
        };
        let rw = (list_w - place.x) * k;
        let rh = height * k;
        let at = [(-list_w / 2.0 + place.x) * k + rw / 2.0, (y - mid) * k + rh / 2.0];
        let mut parts = Vec::new();
        let plate = env.color(if chosen { "Raised" } else { "Row" });
        parts.push(piece(&format!("Row{n}"), [rw, rh], at, plate, (rh * 0.2).min(4.0)));
        if chosen {
            let mut o = crate::look::quad(&format!("Chosen{n}"), [rw + 3.0, rh + 3.0], env.color("Accent"));
            call(&mut o, "cornerradius", &[(rh * 0.2).min(4.0) + 1.5]);
            call(&mut o, "outline", &[1.4]);
            call(&mut o, "xy", &at);
            parts.push(o);
        }
        // A row not on this device dimmed whole.
        let dim = if here { 1.0 } else { 0.4 };
        // Its banner at the left, its title and its line beside it.
        let bh = rh * 0.7;
        let bw = (bh * 2.4).min(rw * 0.3);
        let bx = at[0] - rw / 2.0 + rh * 0.15 + bw / 2.0;
        parts.push(piece(&format!("Banner{n}"), [bw, bh], [bx, at[1]], alpha(env.color("BannerEmpty"), dim), 1.5));
        parts.push(piece(&format!("Art{n}"), [bw * 0.7, bh * 0.5], [bx, at[1]], alpha(env.color(hues[n]), 0.45 * dim), 1.0));
        // Its state at its end, the players panel's icon (14 px) at the
        // row's scale.
        let icon = (rh * 0.34).min(18.0);
        let ix = at[0] + rw / 2.0 - rh * 0.15 - icon / 2.0;
        let mut ic = super::select::state_icon(
            env,
            if here {
                super::room::StateIcon::Ready
            } else {
                super::room::StateIcon::NotReady
            },
        );
        call(&mut ic, "zoom", &[icon / 14.0]);
        call(&mut ic, "xy", &[ix, at[1]]);
        ic.base_alpha = dim;
        parts.push(ic);
        let tx = bx + bw / 2.0 + rh * 0.2;
        let room = ix - icon / 2.0 - rh * 0.2 - tx;
        let size = (rh * 0.3).min(16.0);
        let mut t = env.text(&format!("Title{n}"), &ddi_l10n::UiText::data(title), size, 600, "Text");
        call(&mut t, "maxwidth", &[room]);
        t.base_alpha = dim;
        parts.push(super::left(t, tx, at[1] - rh * 0.17));
        let mut l = env.text(&format!("Line{n}"), &line, size * 0.72, 400, "Text");
        call(&mut l, "maxwidth", &[room]);
        l.base_alpha = dim;
        parts.push(super::left(l, tx, at[1] + rh * 0.2));
        let mut r = frame(&format!("Song{n}"), parts);
        r.base_alpha = place.alpha;
        c.push(r);
    }
    frame("RoomSongs", c)
}

/// An emote: a small rounded shape in `color`, `s` across at `at`, two
/// eyes on it.
fn emote(name: &str, s: f32, at: [f32; 2], color: [f32; 4], round: bool) -> Vec<Actor> {
    let eye = [0.0, 0.0, 0.0, 0.7];
    vec![
        piece(name, [s, s], at, color, if round { s / 2.0 } else { s * 0.22 }),
        piece(&format!("{name}.Eye0"), [s * 0.14, s * 0.2], [at[0] - s * 0.17, at[1] - s * 0.08], eye, s * 0.07),
        piece(&format!("{name}.Eye1"), [s * 0.14, s * 0.2], [at[0] + s * 0.17, at[1] - s * 0.08], eye, s * 0.07),
    ]
}

/// The chat behind the lanes during play: nothing, its emotes, or its
/// emotes and messages.
pub fn chat(env: &Env, [w, h]: [f32; 2], kind: usize) -> Actor {
    let mut c = vec![piece("Ground", [w, h], [0.0, 0.0], env.color("Play.Field"), 6.0)];
    let fw = w * 0.36;
    let s = (h * 0.13).min(w * 0.07);
    if kind >= 1 {
        let colors = ["Gold", "Accent", "Graph.Line", "Attack.Line", "Gold"];
        for (k, (x, y)) in [(-0.38f32, -0.3f32), (0.3, -0.12), (-0.2, 0.28), (0.4, 0.3), (0.02, 0.08)].into_iter().enumerate() {
            c.extend(emote(&format!("Emote{k}"), s, [w * x, h * y], env.color(colors[k]), k % 2 == 0));
        }
    }
    if kind >= 2 {
        let line = (h * 0.055).max(3.0);
        for (k, (x, y, len)) in [(-0.22f32, -0.08f32, 0.36f32), (0.18, 0.1, 0.42), (-0.1, 0.42, 0.3)].into_iter().enumerate() {
            let x0 = w * x - w * len / 2.0;
            c.push(piece(&format!("Name{k}"), [w * 0.08, line], [x0 + w * 0.04, h * y], alpha(env.color("Accent"), 0.8), line / 2.0));
            c.push(piece(&format!("Text{k}"), [w * (len - 0.1), line], [x0 + w * 0.1 + w * (len - 0.1) / 2.0, h * y], alpha(env.color("Text"), 0.6), line / 2.0));
        }
    }
    // The lanes over it, the chat behind them.
    c.push(piece("Lanes", [fw, h], [0.0, 0.0], alpha(env.color("Ground"), 0.78), 0.0));
    for l in 0..4 {
        let x = -fw / 2.0 + (l as f32 + 0.5) * fw / 4.0;
        c.extend(ring(&format!("Target{l}"), [fw * 0.18, fw * 0.18], [x, -h * 0.36], 1.0, env.color("Secondary")));
    }
    frame("Chat", c)
}

/// Emotes from: one provider's emotes, or four providers'.
pub fn emotes(env: &Env, [w, h]: [f32; 2], others: bool) -> Actor {
    let s = (h * 0.3).min(w * 0.16);
    let mut c = Vec::new();
    let sets: &[(&str, bool)] = if others {
        &[("Attack.Line", false), ("Accent", true), ("Graph.Line", false), ("Gold", true)]
    } else {
        &[("Attack.Line", false)]
    };
    let n = sets.len();
    for (k, (color, round)) in sets.iter().enumerate() {
        let x = (k as f32 - (n as f32 - 1.0) / 2.0) * s * 1.4;
        c.extend(emote(&format!("Set{k}"), s, [x, 0.0], env.color(color), *round));
    }
    frame("Emotes", c)
}

/// Reduced motion: as the device says (a screen with the setting's
/// mark), on (a menu standing still), off (a menu sliding in).
pub fn motion(env: &Env, [w, h]: [f32; 2], kind: usize) -> Actor {
    let mut c = Vec::new();
    let card = [w * 0.42, h * 0.5];
    match kind {
        0 => {
            c.extend(ring("Screen", [w * 0.62, h * 0.7], [0.0, -h * 0.04], 2.0, env.color("Line2")));
            c.push(piece("Stand", [w * 0.18, h * 0.06], [0.0, h * 0.38], env.color("Line2"), 2.0));
            c.push(piece("Card", [card[0] * 0.8, card[1] * 0.6], [0.0, -h * 0.04], alpha(env.color("Secondary"), 0.7), 6.0));
        }
        1 => {
            c.push(piece("Card", card, [0.0, 0.0], alpha(env.color("Secondary"), 0.8), 8.0));
        }
        _ => {
            for k in 0..3 {
                let y = (k as f32 - 1.0) * card[1] * 0.3;
                c.push(bar(&format!("Trail{k}"), [-w * 0.44, y], [-w * 0.12, y], 2.5, alpha(env.color("Accent"), 0.3 + 0.2 * k as f32)));
            }
            c.push(piece("Card", card, [w * 0.12, 0.0], alpha(env.color("Secondary"), 0.8), 8.0));
        }
    }
    frame("Motion", c)
}

/// The charts [`ladder`] draws, easiest at the bottom: each one's
/// difficulty (its color in song select, `Difficulty.*`) and number.
const RUNGS: [(&str, u8); 4] = [("Easy", 4), ("Medium", 7), ("Hard", 10), ("Challenge", 13)];
/// The rung played along [`ladder`]'s Adaptive way, a share of the stage
/// at a time: steps up after a while, one down, then up again.
const ADAPTIVE_WAY: [(f32, usize); 4] = [(0.0, 1), (0.3, 2), (0.55, 3), (0.72, 2)];

/// Charts: a song's charts as rungs, each one's difficulty and number at
/// its start as song select shows a chart (round PX-F), and the chart a
/// player is on through the stage: the one picked all along, or up and
/// down with their play, one smooth way (`ddi_actor::curve`) with no
/// joins.
pub fn ladder(env: &Env, [w, h]: [f32; 2], adaptive: bool) -> Actor {
    let n = RUNGS.len();
    // Under the rungs' spacing (a third of 0.72 of the height) at every
    // size, a card's small picture too.
    let size = (h * 0.16).min(22.0);
    let x0 = -w * 0.44 + size * 1.7;
    let x1 = w * 0.44;
    let y = |r: usize| h * 0.36 - r as f32 * h * 0.72 / (n - 1) as f32;
    let mut c = Vec::new();
    for (r, (difficulty, meter)) in RUNGS.into_iter().enumerate() {
        let color = format!("Difficulty.{difficulty}");
        c.push(piece(&format!("Rung{r}"), [x1 - x0, 1.4], [(x0 + x1) / 2.0, y(r)], alpha(env.color(&color), 0.5), 0.0));
        let t = env.numbers(&format!("Meter{r}"), &meter.to_string(), size, &color);
        c.push(super::right(t, x0 - size * 0.4, y(r)));
    }
    // The way: the rung at each moment, eased from one to the next over a
    // short step, sampled closely enough for the curve to keep the steps'
    // shape.
    let samples = 97;
    let ease = 0.14;
    let rung_at = |t: f32| -> f32 {
        if !adaptive {
            return y(1);
        }
        let mut v = y(ADAPTIVE_WAY[0].1);
        for w in ADAPTIVE_WAY.windows(2) {
            let (at, to) = w[1];
            let from = y(w[0].1);
            let u = ((t - at) / ease + 0.5).clamp(0.0, 1.0);
            let s = u * u * (3.0 - 2.0 * u);
            if t >= at - ease / 2.0 {
                v = from + (y(to) - from) * s;
            }
        }
        v
    };
    let values: Vec<f32> = (0..samples).map(|k| rung_at(k as f32 / (samples - 1) as f32)).collect();
    let thick = (h * 0.018).max(1.2);
    let style = ddi_actor::curve::Style {
        stroke: thick,
        fill: ddi_actor::GraphFill::None,
        base: 0.0,
    };
    c.push(crate::look::curve("Way", &values, [x0, x1], style, env.color("Accent")));
    frame("Ladder", c)
}

/// How long a bar of [`points`] is for its share of the most points: the
/// share to the power 1.6, so the middle places, where the three tables
/// differ, differ more to the eye (round PX-F; the order and the table's
/// numbers are the table's own).
pub fn points_length(share: f32) -> f32 {
    share.clamp(0.0, 1.0).powf(1.6)
}

/// Points: what each place of a stage of many earns, best first, from
/// the room's own table, the first place's bar in gold and named.
pub fn points(env: &Env, [w, h]: [f32; 2], awards: &[u64]) -> Actor {
    let n = awards.len().max(1);
    let most = awards.iter().copied().max().unwrap_or(1).max(1) as f32;
    let gap = w * 0.006;
    let bw = (w * 0.9 - gap * (n - 1) as f32) / n as f32;
    let base = h * 0.4;
    let tall = h * 0.78;
    let mut c = Vec::new();
    for (k, &a) in awards.iter().enumerate() {
        let bh = (tall * points_length(a as f32 / most)).max(2.0);
        let x = -w * 0.45 + bw / 2.0 + k as f32 * (bw + gap);
        let color = if k == 0 { env.color("Gold") } else { env.color("Accent") };
        c.push(piece(&format!("Place{k}"), [bw, bh], [x, base - bh / 2.0], color, bw * 0.2));
    }
    // The first place's name, beside its bar's top.
    let size = (h * 0.12).clamp(9.0, 18.0);
    let first: String = ddi_l10n::msg::options::scene_first_place().into();
    let mut t = env.text("FirstPlace", &first, size, 700, "Gold");
    call(&mut t, "maxwidth", &[w * 0.5]);
    c.push(super::left(t, -w * 0.45 + bw + gap * 2.0 + size * 0.3, base - tall + size * 0.55));
    c.push(piece("Base", [w * 0.92, 1.5], [0.0, base + 1.0], env.color("Muted"), 0.0));
    frame("Points", c)
}

/// A person: a head and shoulders, `s` tall at `at`.
fn person(name: &str, s: f32, at: [f32; 2], color: [f32; 4]) -> Vec<Actor> {
    vec![
        piece(&format!("{name}.Head"), [s * 0.42, s * 0.42], [at[0], at[1] - s * 0.24], color, s * 0.21),
        piece(&format!("{name}.Body"), [s * 0.7, s * 0.36], [at[0], at[1] + s * 0.24], color, s * 0.16),
    ]
}

/// A song: a small card.
fn song(name: &str, s: f32, at: [f32; 2], color: [f32; 4]) -> Actor {
    piece(name, [s * 0.9, s * 0.62], at, color, s * 0.1)
}

/// The players [`choice`] draws under Group: their colors, and the row of
/// the room's list each chose (by its distance from the one drawn).
const CHOOSERS: [(&str, i32); 3] = [("Secondary", -2), ("Attack.Line", 0), ("Radar.Line", 1)];

/// Song choice (round PX-F): the room's song list as song select draws it
/// (the home's Songs tile's, `options_home_art::song_list`), the people at
/// its left: Host, one person with the host's golden house (the players
/// panel's mark) and an arrow to the row they pick, outlined; Group,
/// three players, an arrow each to the row they chose, and the row drawn
/// under the draw's band (the reveal's reel) outlined in gold. Every
/// shape opaque: nothing shows through another.
pub fn choice(env: &Env, [w, h]: [f32; 2], group: bool) -> Actor {
    let list = [w * 0.6, h * 0.96];
    let lx = w / 2.0 - list[0] / 2.0;
    let (rows, places) = super::options_home_art::song_list(env, list, if group { "Gold" } else { "Accent" }, 3);
    let row_of = |d: i32| places.iter().find(|(k, _)| *k == d).map(|(_, r)| *r).unwrap_or_default();
    let mut c = Vec::new();
    if group {
        // The draw's band across the list, behind its rows.
        let r = row_of(0);
        c.push(piece("Band", [list[0], r[3] * 1.35], [lx, r[1]], env.color("Plate2"), 3.0));
    }
    let mut list_actor = frame("List", rows);
    call(&mut list_actor, "x", &[lx]);
    c.push(list_actor);
    let s = (h * 0.24).min(w * 0.12);
    let x = -w * 0.4;
    let thick = (s * 0.07).max(1.5);
    // Where an arrow ends: just left of row `r`.
    let end = |r: [f32; 4]| [lx + r[0] - r[2] / 2.0 - s * 0.1, r[1]];
    if group {
        for (k, (color, d)) in CHOOSERS.into_iter().enumerate() {
            let y = (k as f32 - 1.0) * h * 0.3;
            c.extend(person(&format!("Player{k}"), s * 0.8, [x, y], env.color(color)));
            c.extend(arrow_to(&format!("To{k}"), [x + s * 0.5, y], end(row_of(d)), thick, env.color(color)));
        }
    } else {
        let r = row_of(0);
        c.extend(person("Host", s, [x, r[1]], env.color("Secondary")));
        let mut house = super::select::panel_mark(env, super::select::PanelMark::House(super::room::HostMark::Host));
        call(&mut house, "zoom", &[s / 28.0]);
        call(&mut house, "xy", &[x + s * 0.34, r[1] - s * 0.44]);
        c.push(house);
        c.extend(arrow_to("Picks", [x + s * 0.55, r[1]], end(r), thick, env.color("Muted")));
    }
    frame("Choice", c)
}

/// An arrow from `a` to `b`: its shaft and head one opaque color.
fn arrow_to(name: &str, a: [f32; 2], b: [f32; 2], thick: f32, color: [f32; 4]) -> Vec<Actor> {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.1);
    let u = [d[0] / len, d[1] / len];
    let side = [-u[1], u[0]];
    let head = thick * 3.0;
    let back = [b[0] - u[0] * head, b[1] - u[1] * head];
    vec![
        bar(name, a, b, thick, color),
        bar(&format!("{name}.H0"), [back[0] + side[0] * head * 0.6, back[1] + side[1] * head * 0.6], b, thick, color),
        bar(&format!("{name}.H1"), [back[0] - side[0] * head * 0.6, back[1] - side[1] * head * 0.6], b, thick, color),
    ]
}

/// Repeats: five stages' songs as letters, by the rule: repeats anywhere,
/// never twice in a row, or each once in a match.
pub fn repeats(env: &Env, [w, h]: [f32; 2], kind: usize) -> Actor {
    let order: [&str; 5] = match kind {
        0 => ["A", "B", "B", "A", "C"],
        1 => ["A", "B", "A", "C", "B"],
        _ => ["A", "B", "C", "D", "E"],
    };
    let n = order.len();
    let gap = w * 0.03;
    let cell = ((w * 0.86 - gap * (n - 1) as f32) / n as f32).min(h * 0.6);
    let mut c = Vec::new();
    for (k, letter) in order.iter().enumerate() {
        let x = (k as f32 - (n as f32 - 1.0) / 2.0) * (cell + gap);
        let again = order[..k].contains(letter);
        let color = if again { env.color("Gold") } else { env.color("Secondary") };
        c.push(piece(&format!("Stage{k}"), [cell, cell], [x, 0.0], alpha(color, 0.3), cell * 0.16));
        c.extend(ring(&format!("Edge{k}"), [cell, cell], [x, 0.0], 1.4, color));
        let mut t = env.text(&format!("Song{k}"), &ddi_l10n::UiText::data(letter), cell * 0.5, 700, "Text");
        call(&mut t, "xy", &[x, 0.0]);
        c.push(t);
    }
    frame("Repeats", c)
}

/// If the host leaves: the hosting passed on to another person; or the
/// room closed for everyone.
pub fn host_leaves(env: &Env, [w, h]: [f32; 2], close: bool) -> Actor {
    let s = (h * 0.42).min(w * 0.16);
    let mut c = Vec::new();
    let thick = (s * 0.06).max(1.5);
    // The host going, faded, on the left.
    c.extend(person("Host", s, [-w * 0.34, 0.0], alpha(env.color("Gold"), 0.35)));
    if close {
        for k in 0..3 {
            let at = [w * (0.02 + 0.16 * k as f32), 0.0];
            c.extend(person(&format!("Player{k}"), s * 0.8, at, alpha(env.color("Secondary"), 0.3)));
        }
        let (a, b) = ([-w * 0.06, -h * 0.36], [w * 0.42, h * 0.36]);
        c.extend(cross("Closed", a, b, thick * 1.6, env.color("Danger")));
    } else {
        c.extend(arrow_to("Passed", [-w * 0.22, -h * 0.1], [w * 0.02, -h * 0.1], thick, env.color("Gold")));
        c.extend(person("NewHost", s, [w * 0.16, 0.0], env.color("Gold")));
        c.extend(person("Player", s * 0.8, [w * 0.36, h * 0.04], env.color("Secondary")));
    }
    frame("HostLeaves", c)
}

/// Who can add songs: the hosts alone, or everyone, a plus over each who
/// may.
pub fn who_adds(env: &Env, [w, h]: [f32; 2], everyone: bool) -> Actor {
    let s = (h * 0.4).min(w * 0.17);
    let mut c = Vec::new();
    let who = [("Gold", true), ("Silver", true), ("Secondary", false), ("Secondary", false)];
    for (k, (color, host)) in who.iter().enumerate() {
        let x = (k as f32 - 1.5) * w * 0.22;
        let color = if *color == "Silver" { env.color("Text") } else { env.color(color) };
        c.extend(person(&format!("Person{k}"), s, [x, h * 0.1], color));
        if *host || everyone {
            let y = -h * 0.3;
            let p = s * 0.32;
            c.push(piece(&format!("Plus{k}.H"), [p, p * 0.28], [x, y], env.color("Accent"), 1.0));
            c.push(piece(&format!("Plus{k}.V"), [p * 0.28, p], [x, y], env.color("Accent"), 1.0));
        }
    }
    frame("WhoAdds", c)
}

/// When the list is full: a full row of songs and a new one: the oldest
/// leaves to make room, or the new one is refused.
pub fn when_full(env: &Env, [w, h]: [f32; 2], refuse: bool) -> Actor {
    let n = 6usize;
    let s = (w * 0.6 / n as f32).min(h * 0.3);
    let lx = -w * 0.14;
    let ly = h * 0.16;
    let x = |k: usize| lx + (k as f32 - (n as f32 - 1.0) / 2.0) * s * 1.1;
    let mut c = ring("List", [s * 1.1 * n as f32 + s * 0.3, s * 0.95], [lx, ly], 1.4, env.color("Line2"));
    let thick = (s * 0.1).max(1.5);
    let new = [w * 0.38, ly];
    if refuse {
        for k in 0..n {
            c.push(song(&format!("Song{k}"), s, [x(k), ly], env.color("Secondary")));
        }
        c.push(song("New", s, new, alpha(env.color("Accent"), 0.5)));
        let d = s * 0.42;
        let (a, b) = ([new[0] - d, ly - d], [new[0] + d, ly + d]);
        c.extend(cross("No", a, b, thick * 1.4, env.color("Danger")));
    } else {
        // The oldest lifted out of the list, the rest moved along, the
        // new one coming in at the end.
        let out = [x(0) - s * 0.2, -h * 0.3];
        c.push(song("Oldest", s, out, alpha(env.color("Secondary"), 0.35)));
        c.extend(arrow_to("Out", [x(0), ly - s * 0.45], [out[0] + s * 0.1, out[1] + s * 0.4], thick, env.color("Muted")));
        for k in 1..n {
            c.push(song(&format!("Song{k}"), s, [x(k - 1), ly], env.color("Secondary")));
        }
        c.push(song("New", s, [x(n - 1), ly], env.color("Accent")));
        c.extend(arrow_to("In", [new[0] + s * 0.3, ly], [x(n - 1) + s * 0.6, ly], thick, env.color("Accent")));
    }
    frame("WhenFull", c)
}

/// Twitch bans: people coming to the room's door; none kept out, those
/// banned kept out, those banned or blocked kept out.
pub fn bans(env: &Env, [w, h]: [f32; 2], kind: usize) -> Actor {
    let s = (h * 0.38).min(w * 0.14);
    let mut c = vec![piece("Door", [3.0, h * 0.8], [-w * 0.06, 0.0], env.color("Line2"), 0.0)];
    let thick = (s * 0.06).max(1.5);
    // Inside, the room's people; outside, those it keeps out.
    for k in 0..3 {
        let x = -w * 0.38 + k as f32 * w * 0.1;
        c.extend(person(&format!("In{k}"), s * 0.8, [x, 0.0], env.color("Secondary")));
    }
    let out = match kind {
        0 => 0,
        1 => 1,
        _ => 2,
    };
    for k in 0..out {
        let x = w * 0.12 + k as f32 * w * 0.2;
        c.extend(person(&format!("Out{k}"), s, [x, 0.0], alpha(env.color("Danger"), 0.8)));
        let mut sign = piece(&format!("No{k}"), [s * 0.5, s * 0.5], [x, -s * 0.66], env.color("Danger"), s * 0.25);
        call(&mut sign, "outline", &[thick]);
        c.push(sign);
        c.push(bar(&format!("Slash{k}"), [x - s * 0.17, -s * 0.83], [x + s * 0.17, -s * 0.49], thick, env.color("Danger")));
    }
    frame("Bans", c)
}

/// Attack policy: you on the left, three opponents on the right, your
/// attack to whom the policy picks: the one attacked least (the others
/// marked), the one who attacked you last, or the top score.
pub fn policy(env: &Env, [w, h]: [f32; 2], kind: usize) -> Actor {
    let s = (h * 0.24).min(w * 0.12);
    let mut c = Vec::new();
    let me = [-w * 0.36, 0.0];
    c.extend(person("You", s * 1.2, me, env.color("Accent")));
    let violet = env.color("Attack.Line");
    let thick = (s * 0.08).max(1.5);
    let ys = [-h * 0.32, 0.0, h * 0.32];
    let target = match kind {
        0 => 1,
        1 => 2,
        _ => 0,
    };
    for (k, &y) in ys.iter().enumerate() {
        let at = [w * 0.3, y];
        let color = if kind == 2 && k == 0 { env.color("Gold") } else { env.color("Secondary") };
        c.extend(person(&format!("Rival{k}"), s, at, color));
        match kind {
            // Spread: the others already attacked (their marks).
            0 if k != target => {
                c.push(piece(&format!("Taken{k}"), [s * 0.3, s * 0.3], [at[0] + s * 0.6, y - s * 0.3], violet, s * 0.06));
            }
            // Top score: a bar a score, the top one longest.
            2 => {
                let len = s * [1.4, 0.9, 0.6][k];
                c.push(piece(&format!("Score{k}"), [len, s * 0.16], [at[0] + s * 0.5 + len / 2.0, y], alpha(color, 0.7), 1.0));
            }
            _ => {}
        }
    }
    if kind == 1 {
        // Their attack on you, then yours back.
        c.extend(arrow_to("Theirs", [w * 0.22, ys[2] + s * 0.3], [me[0] + s * 0.7, s * 0.4], thick, alpha(violet, 0.4)));
    }
    c.extend(arrow_to("Yours", [me[0] + s * 0.7, -s * 0.1], [w * 0.3 - s * 0.6, ys[target]], thick * 1.3, violet));
    frame("Policy", c)
}
