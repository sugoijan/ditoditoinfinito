//! What Settings' switches draw (rounds ST2 and ST4,
//! `docs/plans/ui-levels.md`, sections 22 and 24): the thing the setting
//! adds, a drawing of the 2D pass, never a switch drawn as a switch. One
//! drawing is a switch's On/Off chooser's two tiles and its card alike
//! ([`switch`], [`side`]): a switch whose Off is the thing absent shows the
//! same picture faded and struck through for Off ([`struck`]); one whose
//! two states are each a thing of its own (Reverse: arrows rising to the
//! top or falling to the bottom; Play or watch) draws each side
//! ([`SwitchArt::sides`]).
//!
//! Each drawing fills a picture `size` virtual pixels around its middle
//! (`[0, 0]`), as a chooser's [`DrawFn`] does, in the look's colors and
//! with no words (the cards and tiles say the setting's name and value).

use std::rc::Rc;

use ddi_actor::Actor;
use ddi_l10n::msg::options as m;

use super::Env;
use super::chooser::DrawFn;
use super::frame;
use super::options_switch_art as more;
use crate::look::{call, quad};
use crate::screen::Cx;

/// A drawing: `size` around its middle, the side `on` (a drawing of one
/// side alone ignores it).
pub type Draw = fn(&Env, [f32; 2], bool, &mut Cx) -> Actor;

/// A line under a switch's tile.
type Line = fn() -> ddi_l10n::UiText;

/// A switch's drawing.
#[derive(Clone, Copy)]
pub struct SwitchArt {
    pub draw: Draw,
    /// Off is a thing of its own, drawn as itself; else Off is the On
    /// picture faded and struck through.
    pub sides: bool,
    /// What Off and On mean, under their tiles.
    lines: (Line, Line),
}

impl SwitchArt {
    /// What side `on` means, under its tile.
    pub fn line(&self, on: bool) -> String {
        let line = if on { self.lines.1 } else { self.lines.0 };
        String::from(line())
    }
}

/// The switches drawn, by their key ([`super::options_room::rule_key`]:
/// a row's id, a room's rule and When you host's by `rule.` and their key,
/// `room.boos` and `host.boos` Boos; a skin's parameter by `skin.` and its
/// name): the drawing, whether Off is drawn as a thing of its own, and the
/// lines under Off's tile and On's.
#[rustfmt::skip]
const SWITCHES: &[(&str, Draw, bool, Line, Line)] = &[
    ("dancing_hand", hand, false, m::side_dancing_hand_off, m::side_dancing_hand_on),
    ("lyrics", lyrics, false, m::side_lyrics_off, m::side_lyrics_on),
    ("ghost", ghost, false, m::side_ghost_off, m::side_ghost_on),
    ("reverse", reverse, true, m::side_reverse_off, m::side_reverse_on),
    ("ddi.practice", practice, false, m::side_practice_off, m::side_practice_on),
    ("assist_clap", clap, false, m::side_clap_off, m::side_clap_on),
    ("usage_stats", statistics, false, m::side_usage_stats_off, m::side_usage_stats_on),
    ("error_reports", error_report, false, m::side_error_reports_off, m::side_error_reports_on),
    ("show_advanced", more_settings, false, m::side_show_advanced_off, m::side_show_advanced_on),
    ("ddi.boos", more::boos, false, m::side_boos_off, m::side_boos_on),
    ("rule.boos", more::boos, false, m::side_boos_off, m::side_boos_on),
    ("rule.attacks", more::attacks, false, m::side_attacks_off, m::side_attacks_on),
    ("rule.mid_match", more::mid_match, false, m::side_mid_match_off, m::side_mid_match_on),
    ("rule.intent", more::intent, true, m::side_intent_off, m::side_intent_on),
    ("show_deltas", more::deltas, false, m::side_deltas_off, m::side_deltas_on),
    ("receptor_snap", more::snap, false, m::side_snap_off, m::side_snap_on),
    ("random_movies", more::movies, false, m::side_movies_off, m::side_movies_on),
    ("generated_over_pictures", more::over_pictures, false, m::side_over_pictures_off, m::side_over_pictures_on),
    ("mine_sound", more::mine_sound, false, m::side_mine_sound_off, m::side_mine_sound_on),
    ("fast_pad_poll", more::fast_poll, false, m::side_fast_poll_off, m::side_fast_poll_on),
    ("convert_pump_single", more::pump_on_five, false, m::side_pump_on_five_off, m::side_pump_on_five_on),
    ("convert_five_keys", more::five_on_pump, false, m::side_five_on_pump_off, m::side_five_on_pump_on),
    ("simplify_onigiri", more::without_onigiri, false, m::side_without_onigiri_off, m::side_without_onigiri_on),
    ("no_stretch", more::no_stretch, false, m::side_no_stretch_off, m::side_no_stretch_on),
    ("dancing_hand_multiplayer", more::hand_in_battle, false, m::side_hand_in_battle_off, m::side_hand_in_battle_on),
    ("chat_names", more::chat_names, false, m::side_chat_names_off, m::side_chat_names_on),
    ("debug", more::debug, false, m::side_debug_off, m::side_debug_on),
    ("announcer.tag.profanity", more::profanity, false, m::side_profanity_off, m::side_profanity_on),
    ("skin.NoteTimedCharge", more::charge, false, m::side_charge_off, m::side_charge_on),
    ("skin.Onigiri", more::onigiri, false, m::side_onigiri_off, m::side_onigiri_on),
    ("skin.ShockArrows", more::shock_arrows, false, m::side_shock_arrows_off, m::side_shock_arrows_on),
    ("skin.Explosions", more::explosions, false, m::side_explosions_off, m::side_explosions_on),
    ("skin.ReceptorFill", more::receptor_fill, false, m::side_receptor_fill_off, m::side_receptor_fill_on),
    ("skin.HitVariation", more::hit_variation, false, m::side_hit_variation_off, m::side_hit_variation_on),
];

/// The drawing of switch row `id`, where it has one. `bundled_skin`: the
/// arrows chosen are one of the game's skins, whose parameters (`skin.*`)
/// are drawn; another skin's parameters are its own, nothing known to draw.
pub fn switch(id: &str, bundled_skin: bool) -> Option<SwitchArt> {
    if id.starts_with("skin.") && !bundled_skin {
        return None;
    }
    let key = super::options_room::rule_key(id);
    SWITCHES
        .iter()
        .find(|(k, ..)| *k == key)
        .map(|&(_, draw, sides, off, on)| SwitchArt {
            draw,
            sides,
            lines: (off, on),
        })
}

/// The keys [`switch`] draws (for the report and the tests).
#[cfg(test)]
pub fn drawn() -> Vec<&'static str> {
    SWITCHES.iter().map(|(k, ..)| *k).collect()
}

/// Side `on` of `art` as a tile or a card draws it: Off of a switch whose
/// Off is the thing absent faded and struck through.
pub fn side(art: SwitchArt, on: bool) -> DrawFn {
    Rc::new(move |env, size, cx| {
        let a = (art.draw)(env, size, on || !art.sides, cx);
        if on || art.sides {
            a
        } else {
            struck(env, size, a)
        }
    })
}

/// `picture`, `size` around its middle, faded and struck through, corner
/// to corner: a switch Off.
pub fn struck(env: &Env, [w, h]: [f32; 2], mut picture: Actor) -> Actor {
    picture.base_alpha = 0.3;
    let len = (w * w + h * h).sqrt() * 0.86;
    let mut strike = quad("Strike", [len, 2.0], env.color("Muted"));
    call(&mut strike, "rotationz", &[-(h.atan2(w).to_degrees())]);
    let name = picture.name.clone();
    picture.name = "Faded".into();
    frame(&name, vec![picture, strike])
}

/// A rounded quad `size` at `at`.
pub(super) fn piece(name: &str, size: [f32; 2], at: [f32; 2], color: [f32; 4], radius: f32) -> Actor {
    let mut q = quad(name, size, color);
    call(&mut q, "xy", &at);
    if radius > 0.0 {
        call(&mut q, "cornerradius", &[radius.min(size[0].min(size[1]) / 2.0)]);
    }
    q
}

/// A bar from `a` to `b`, `thick` wide.
pub(super) fn bar(name: &str, a: [f32; 2], b: [f32; 2], thick: f32, color: [f32; 4]) -> Actor {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.5);
    let mut q = quad(name, [length, thick], color);
    call(&mut q, "xy", &[(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
    call(&mut q, "rotationz", &[d[1].atan2(d[0]).to_degrees()]);
    call(&mut q, "cornerradius", &[thick / 2.0]);
    q
}

/// A cross from corner `a` to corner `b`, `thick` (its bars `{name}0`
/// and `{name}1`): a thing refused or stopped.
pub(super) fn cross(
    name: &str,
    a: [f32; 2],
    b: [f32; 2],
    thick: f32,
    color: [f32; 4],
) -> [Actor; 2] {
    let (c, d) = ([a[0], b[1]], [b[0], a[1]]);
    [
        bar(&format!("{name}0"), a, b, thick, color),
        bar(&format!("{name}1"), c, d, thick, color),
    ]
}

/// An outline of a box `size` at `at`, `line` thick.
pub(super) fn ring(name: &str, size: [f32; 2], at: [f32; 2], line: f32, color: [f32; 4]) -> Vec<Actor> {
    let [w, h] = size;
    let [x, y] = at;
    vec![
        piece(&format!("{name}.T"), [w, line], [x, y - h / 2.0 + line / 2.0], color, 0.0),
        piece(&format!("{name}.B"), [w, line], [x, y + h / 2.0 - line / 2.0], color, 0.0),
        piece(&format!("{name}.L"), [line, h], [x - w / 2.0 + line / 2.0, y], color, 0.0),
        piece(&format!("{name}.R"), [line, h], [x + w / 2.0 - line / 2.0, y], color, 0.0),
    ]
}

/// A color at `a` of its alpha.
pub(super) use crate::look::with_alpha as alpha;

/// The dancing hand: its two fingers on the mat, each on a lit tile.
pub(super) fn hand(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let t = (w * 0.24).min(h * 0.15);
    let gap = t * 0.16;
    // The mat's middle row, low in the picture.
    let mid = h / 2.0 - 1.5 * t - gap - h * 0.06;
    let mut c = Vec::new();
    let lit = [1usize, 5];
    let mut centres = [[0.0; 2]; 9];
    for (k, centre) in centres.iter_mut().enumerate() {
        let (r, col) = (k / 3, k % 3);
        let at = [
            (col as f32 - 1.0) * (t + gap),
            mid + (r as f32 - 1.0) * (t + gap),
        ];
        *centre = at;
        let color = if lit.contains(&k) {
            alpha(env.color("Accent"), 0.85)
        } else {
            env.color("Line2")
        };
        c.push(piece(&format!("Mat{k}"), [t, t], at, color, t * 0.18));
    }
    // The palm above the mat, two fingers down to the lit tiles.
    let skin = alpha(env.color("Text"), 0.9);
    let palm = [-w * 0.04, -h * 0.33];
    c.push(piece("Palm", [w * 0.42, h * 0.16], palm, skin, w * 0.2));
    for (j, k) in lit.into_iter().enumerate() {
        let tip = centres[k];
        let from = [palm[0] + (j as f32 - 0.5) * w * 0.16, palm[1] + h * 0.03];
        c.push(bar(&format!("Finger{j}"), from, tip, t * 0.4, skin));
    }
    frame("Hand", c)
}

/// A line of a song's words over the field, the part sung lit.
fn lyrics(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let line = (h * 0.07).max(3.0);
    let text = env.color("Text");
    let mut c = Vec::new();
    // A note: its head and its stem.
    let head = [w * 0.22, w * 0.16];
    let at = [-w * 0.08, -h * 0.18];
    c.push(piece("NoteHead", head, at, env.color("Accent"), head[1] / 2.0));
    let stem_x = at[0] + head[0] / 2.0 - line * 0.35;
    c.push(piece(
        "NoteStem",
        [line * 0.7, h * 0.24],
        [stem_x, at[1] - h * 0.12],
        env.color("Accent"),
        0.0,
    ));
    c.push(bar(
        "NoteFlag",
        [stem_x, at[1] - h * 0.23],
        [stem_x + w * 0.14, at[1] - h * 0.14],
        line * 0.7,
        env.color("Accent"),
    ));
    // The words: the first line, sung to its middle, the next one quiet.
    let first = w * 0.78;
    let y = h * 0.14;
    c.push(piece("Line0", [first, line], [0.0, y], alpha(text, 0.85), line / 2.0));
    let sung = first * 0.48;
    c.push(piece(
        "Sung",
        [sung, line],
        [-first / 2.0 + sung / 2.0, y],
        env.color("Accent"),
        line / 2.0,
    ));
    c.push(piece(
        "Line1",
        [w * 0.58, line],
        [0.0, y + line * 2.4],
        env.color("Muted"),
        line / 2.0,
    ));
    frame("Lyrics", c)
}

/// The score beside the best's: two bars, the best one gold.
fn ghost(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let thick = (h * 0.11).max(4.0);
    let left = -w * 0.38;
    let full = w * 0.76;
    let mut c = Vec::new();
    for (k, (share, color, y)) in [
        (1.0, env.color("Text"), -h * 0.12),
        (0.74, env.color("Gold"), h * 0.12),
    ]
    .into_iter()
    .enumerate()
    {
        c.push(piece(
            &format!("Track{k}"),
            [full, thick],
            [0.0, y],
            env.color("Line2"),
            thick / 2.0,
        ));
        let len = full * share;
        c.push(piece(
            &format!("Bar{k}"),
            [len, thick],
            [left + len / 2.0, y],
            color,
            thick / 2.0,
        ));
    }
    // How far ahead: a mark from the best's end to the score's.
    let x = left + full * 0.74;
    c.push(piece(
        "Ahead",
        [2.0, h * 0.42],
        [x, 0.0],
        alpha(env.color("Gold"), 0.8),
        0.0,
    ));
    frame("Ghost", c)
}

/// The arrows on their way to the targets: falling to them at the bottom
/// (On, Reverse), or rising to them at the top (Off), a fading trail
/// behind each; drawn as the game's own arrow outlines.
fn reverse(env: &Env, [w, h]: [f32; 2], on: bool, cx: &mut Cx) -> Actor {
    let lane = w * 0.94 / 4.0;
    let s = (lane * 0.9).min(h * 0.24);
    let mut c = Vec::new();
    // Down the picture where they fall, up where they rise.
    let dir = if on { 1.0 } else { -1.0 };
    let targets = dir * (h / 2.0 - s * 0.62);
    for l in 0..4 {
        let x = (l as f32 - 1.5) * lane;
        c.push(more::arrow(l, s, [x, targets], alpha(env.color("Secondary"), 0.6), cx));
    }
    // Two notes on their way, a trail behind each.
    for (l, y) in [(0usize, 0.04), (2, -0.24)] {
        let x = (l as f32 - 1.5) * lane;
        let y = dir * h * y;
        let color = env.color(if l == 0 { "Accent" } else { "Text" });
        for j in 1..3 {
            c.push(more::arrow(
                l,
                s * (1.0 - 0.12 * j as f32),
                [x, y - dir * j as f32 * s * 0.5],
                alpha(color, 0.32 - 0.12 * j as f32),
                cx,
            ));
        }
        c.push(more::arrow(l, s, [x, y], color, cx));
    }
    frame("Reverse", c)
}

/// An empty life that does not end the play: the gauge at zero, the notes
/// still coming.
fn practice(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    let gauge = [w * 0.8, (h * 0.1).max(5.0)];
    let gy = -h * 0.34;
    c.extend(ring("Gauge", gauge, [0.0, gy], 1.4, env.color("Danger")));
    c.push(piece(
        "Empty",
        [2.0, gauge[1] - 2.0],
        [-gauge[0] / 2.0 + 2.0, gy],
        env.color("Danger"),
        0.0,
    ));
    // The lane goes on: three notes down to the target.
    let s = w * 0.22;
    let target = h * 0.32;
    c.extend(ring("Target", [s, s], [0.0, target], 1.6, env.color("Secondary")));
    for k in 0..3 {
        let y = target - s * 1.25 * (k + 1) as f32;
        c.push(piece(
            &format!("Note{k}"),
            [s * 0.86, s * 0.6],
            [0.0, y],
            alpha(env.color("Accent"), 1.0 - 0.22 * k as f32),
            s * 0.18,
        ));
    }
    frame("Practice", c)
}

/// A clap on time with a note: the note on its target, the sound going
/// out from it.
fn clap(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let s = w * 0.28;
    let at = [-w * 0.2, 0.0];
    let mut c = ring("Target", [s, s], at, 1.6, env.color("Secondary"));
    c.push(piece("Note", [s * 0.8, s * 0.8], at, env.color("Accent"), s * 0.18));
    // Three waves, larger as they go.
    let thick = (w * 0.045).max(2.0);
    for k in 0..3 {
        let x = at[0] + s * 0.75 + k as f32 * w * 0.12;
        let r = h * (0.08 + 0.06 * k as f32);
        let color = alpha(env.color("Text"), 0.9 - 0.22 * k as f32);
        c.push(bar(&format!("Wave{k}.Up"), [x, -r], [x + r * 0.45, 0.0], thick, color));
        c.push(bar(&format!("Wave{k}.Down"), [x + r * 0.45, 0.0], [x, r], thick, color));
    }
    frame("Clap", c)
}

/// Totals going out: a small chart of bars and an arrow up from it.
fn statistics(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let mut c = Vec::new();
    let base = h * 0.32;
    let bw = w * 0.16;
    for (k, share) in [0.35, 0.6, 0.45].into_iter().enumerate() {
        let bh = h * 0.42 * share / 0.6;
        let x = (k as f32 - 1.0) * bw * 1.4;
        c.push(piece(
            &format!("Bar{k}"),
            [bw, bh],
            [x, base - bh / 2.0],
            env.color("Secondary"),
            2.0,
        ));
    }
    c.push(piece("Base", [w * 0.7, 1.6], [0.0, base + 1.0], env.color("Muted"), 0.0));
    let thick = (w * 0.05).max(2.0);
    let top = -h * 0.36;
    let accent = env.color("Accent");
    c.push(bar("Shaft", [0.0, top], [0.0, -h * 0.08], thick, accent));
    c.push(bar("HeadL", [-w * 0.1, top + w * 0.1], [0.0, top], thick, accent));
    c.push(bar("HeadR", [w * 0.1, top + w * 0.1], [0.0, top], thick, accent));
    frame("Statistics", c)
}

/// A report of something gone wrong: a page with a warning mark.
fn error_report(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let page = [w * 0.62, h * 0.66];
    let mut c = ring("Page", page, [0.0, 0.0], 1.6, env.color("Secondary"));
    for k in 0..3 {
        c.push(piece(
            &format!("Line{k}"),
            [page[0] * (0.7 - 0.15 * k as f32), 2.0],
            [-page[0] * 0.05, -page[1] * 0.3 + k as f32 * page[1] * 0.12],
            env.color("Muted"),
            1.0,
        ));
    }
    let danger = env.color("Danger");
    let y = page[1] * 0.18;
    c.push(piece("Mark", [w * 0.06, h * 0.14], [0.0, y - h * 0.03], danger, 1.5));
    c.push(piece("Dot", [w * 0.07, w * 0.07], [0.0, y + h * 0.09], danger, w * 0.035));
    frame("ErrorReport", c)
}

/// Settings behind settings: cards stacked, the hidden ones lit.
fn more_settings(env: &Env, [w, h]: [f32; 2], _on: bool, _cx: &mut Cx) -> Actor {
    let card = [w * 0.6, h * 0.22];
    let mut c = Vec::new();
    for k in (0..3).rev() {
        let at = [w * 0.06 * k as f32 - w * 0.06, -h * 0.22 + k as f32 * h * 0.2];
        let color = if k == 0 {
            env.color("Plate2")
        } else {
            alpha(env.color("Accent"), 0.35 + 0.2 * k as f32)
        };
        c.push(piece(&format!("Card{k}"), card, at, color, 3.0));
        c.extend(ring(&format!("Edge{k}"), card, at, 1.2, env.color("Line2")));
    }
    frame("MoreSettings", c)
}
