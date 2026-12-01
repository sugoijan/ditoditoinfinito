//! What Settings' cards draw for the switches shown at Basic (round ST2,
//! `docs/plans/ui-levels.md`, section 22): the thing the setting adds, a
//! drawing of the 2D pass, never a switch drawn as a switch. A card whose
//! switch is Off shows the same drawing faded and struck through
//! ([`super::options::OptionsScreen`]'s cards do that, not these).
//!
//! Each drawing fills a picture `size` virtual pixels around its middle
//! (`[0, 0]`), as a chooser's [`DrawFn`] does, in the look's colors and
//! with no words (the cards say the setting's name and value beside it).

use std::rc::Rc;

use ddi_actor::Actor;

use super::Env;
use super::chooser::DrawFn;
use super::frame;
use crate::look::{call, quad};

/// The drawing of switch `id`, where it has one: the Basic switches
/// without a chooser of their own.
pub fn toggle(id: &str) -> Option<DrawFn> {
    let draw: fn(&Env, [f32; 2]) -> Actor = match id {
        "dancing_hand" => hand,
        "lyrics" => lyrics,
        "ghost" => ghost,
        "reverse" => reverse,
        "ddi.practice" => practice,
        "assist_clap" => clap,
        "usage_stats" => statistics,
        "error_reports" => error_report,
        "show_advanced" => more_settings,
        _ => return None,
    };
    Some(Rc::new(move |env, size, _| draw(env, size)))
}

/// The switches [`toggle`] draws (for the report and the tests).
#[cfg(test)]
pub const DRAWN: [&str; 9] = [
    "dancing_hand",
    "lyrics",
    "ghost",
    "reverse",
    "ddi.practice",
    "assist_clap",
    "usage_stats",
    "error_reports",
    "show_advanced",
];

/// A rounded quad `size` at `at`.
fn piece(name: &str, size: [f32; 2], at: [f32; 2], color: [f32; 4], radius: f32) -> Actor {
    let mut q = quad(name, size, color);
    call(&mut q, "xy", &at);
    if radius > 0.0 {
        call(&mut q, "cornerradius", &[radius.min(size[0].min(size[1]) / 2.0)]);
    }
    q
}

/// A bar from `a` to `b`, `thick` wide.
fn bar(name: &str, a: [f32; 2], b: [f32; 2], thick: f32, color: [f32; 4]) -> Actor {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length = (d[0] * d[0] + d[1] * d[1]).sqrt().max(0.5);
    let mut q = quad(name, [length, thick], color);
    call(&mut q, "xy", &[(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0]);
    call(&mut q, "rotationz", &[d[1].atan2(d[0]).to_degrees()]);
    call(&mut q, "cornerradius", &[thick / 2.0]);
    q
}

/// An outline of a box `size` at `at`, `line` thick.
fn ring(name: &str, size: [f32; 2], at: [f32; 2], line: f32, color: [f32; 4]) -> Vec<Actor> {
    let [w, h] = size;
    let [x, y] = at;
    vec![
        piece(&format!("{name}.T"), [w, line], [x, y - h / 2.0 + line / 2.0], color, 0.0),
        piece(&format!("{name}.B"), [w, line], [x, y + h / 2.0 - line / 2.0], color, 0.0),
        piece(&format!("{name}.L"), [line, h], [x - w / 2.0 + line / 2.0, y], color, 0.0),
        piece(&format!("{name}.R"), [line, h], [x + w / 2.0 - line / 2.0, y], color, 0.0),
    ]
}

fn alpha(mut c: [f32; 4], a: f32) -> [f32; 4] {
    c[3] *= a;
    c
}

/// The dancing hand: its two fingers on the mat, each on a lit tile.
fn hand(env: &Env, [w, h]: [f32; 2]) -> Actor {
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
        c.push(piece(&format!("Tile{k}"), [t, t], at, color, t * 0.18));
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
fn lyrics(env: &Env, [w, h]: [f32; 2]) -> Actor {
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
fn ghost(env: &Env, [w, h]: [f32; 2]) -> Actor {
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

/// The arrows coming down to the targets at the bottom.
fn reverse(env: &Env, [w, h]: [f32; 2]) -> Actor {
    let lane = w * 0.92 / 4.0;
    let s = lane * 0.8;
    let mut c = Vec::new();
    let bottom = h / 2.0 - s * 0.8;
    for l in 0..4 {
        let x = (l as f32 - 1.5) * lane;
        c.extend(ring(
            &format!("Target{l}"),
            [s, s],
            [x, bottom],
            1.4,
            env.color("Secondary"),
        ));
    }
    // Two notes on their way down, a trail above each.
    for (k, (l, y)) in [(0usize, 0.05), (2, -0.22)].into_iter().enumerate() {
        let x = (l as f32 - 1.5) * lane;
        let y = h * y;
        for j in 1..4 {
            c.push(piece(
                &format!("Trail{k}.{j}"),
                [s * 0.5, s * 0.5],
                [x, y - j as f32 * s * 0.7],
                alpha(env.color("Accent"), 0.45 - 0.12 * j as f32),
                s * 0.12,
            ));
        }
        c.push(piece(
            &format!("Note{k}"),
            [s, s],
            [x, y],
            env.color(if l == 0 { "Accent" } else { "Text" }),
            s * 0.2,
        ));
    }
    frame("Reverse", c)
}

/// An empty life that does not end the play: the gauge at zero, the notes
/// still coming.
fn practice(env: &Env, [w, h]: [f32; 2]) -> Actor {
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
fn clap(env: &Env, [w, h]: [f32; 2]) -> Actor {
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
fn statistics(env: &Env, [w, h]: [f32; 2]) -> Actor {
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
fn error_report(env: &Env, [w, h]: [f32; 2]) -> Actor {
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
fn more_settings(env: &Env, [w, h]: [f32; 2]) -> Actor {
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
