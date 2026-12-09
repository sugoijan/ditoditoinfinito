//! What Settings' switches draw (rounds ST2 and ST4,
//! `docs/plans/ui-levels.md`, sections 22 and 24): the thing the setting
//! adds, a drawing of the 2D pass, never a switch drawn as a switch. One
//! drawing is a switch's On/Off chooser's two tiles and its card alike
//! ([`switch`], [`side`]): a switch whose Off is the thing absent shows the
//! same picture faded and struck through for Off ([`struck`]); one whose
//! two states are each a thing of its own (Reverse: arrows rising to the
//! top or falling to the bottom; Play or watch) draws each side
//! ([`SwitchArt::sides`]). A switch about what a play looks like is a
//! scene the game draws instead (round PX-A, `super::options_scenes`): its
//! entry keeps its lines and has no drawing, but Reverse's, which
//! Gameplay's home tile shows.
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
use super::options_choosers::SWITCH_PICTURE as UPRIGHT;
use super::options_scenes::{SCREEN, STAGE};
use super::options_switch_art as more;
use super::options_versions::PICTURE as VERSIONS;
use crate::look::{call, quad};
use crate::screen::Cx;

/// A drawing: `size` around its middle, the side `on` (a drawing of one
/// side alone ignores it).
pub type Draw = fn(&Env, [f32; 2], bool, &mut Cx) -> Actor;

/// A line under a switch's tile.
type Line = fn() -> ddi_l10n::UiText;

/// What draws a switch's tiles and its card.
#[derive(Clone, Copy)]
pub enum Art {
    /// A drawing of the 2D pass.
    Drawing(Draw),
    /// A picture the game draws (round PX-A), this big: its scene or its
    /// phrase, as `super::options_scenes`' table says.
    Scene([f32; 2]),
}

/// A switch's drawing.
#[derive(Clone, Copy)]
pub struct SwitchArt {
    pub art: Art,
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
/// name): the drawing (or the picture the game draws, its size), whether
/// Off is drawn as a thing of its own, and the lines under Off's tile and
/// On's.
#[rustfmt::skip]
const SWITCHES: &[(&str, Art, bool, Line, Line)] = &[
    ("dancing_hand", Art::Scene(SCREEN), false, m::side_dancing_hand_off, m::side_dancing_hand_on),
    ("lyrics", Art::Scene([400.0, 225.0]), false, m::side_lyrics_off, m::side_lyrics_on),
    ("ghost", Art::Scene([420.0, 300.0]), false, m::side_ghost_off, m::side_ghost_on),
    ("reverse", Art::Scene(UPRIGHT), true, m::side_reverse_off, m::side_reverse_on),
    ("ddi.practice", Art::Scene(UPRIGHT), false, m::side_practice_off, m::side_practice_on),
    ("assist_clap", Art::Scene(UPRIGHT), false, m::side_clap_off, m::side_clap_on),
    ("usage_stats", Art::Drawing(statistics), true, m::side_usage_stats_off, m::side_usage_stats_on),
    ("error_reports", Art::Drawing(error_report), true, m::side_error_reports_off, m::side_error_reports_on),
    ("show_advanced", Art::Drawing(more::level), true, m::side_show_advanced_off, m::side_show_advanced_on),
    ("ddi.boos", Art::Scene(UPRIGHT), false, m::side_boos_off, m::side_boos_on),
    ("rule.boos", Art::Scene(UPRIGHT), false, m::side_boos_off, m::side_boos_on),
    ("rule.attacks", Art::Scene(STAGE), false, m::side_attacks_off, m::side_attacks_on),
    ("rule.mid_match", Art::Drawing(more::mid_match), true, m::side_mid_match_off, m::side_mid_match_on),
    ("rule.intent", Art::Scene(STAGE), true, m::side_intent_off, m::side_intent_on),
    ("show_deltas", Art::Scene(UPRIGHT), false, m::side_deltas_off, m::side_deltas_on),
    ("receptor_snap", Art::Scene([480.0, 220.0]), false, m::side_snap_off, m::side_snap_on),
    ("random_movies", Art::Scene(SCREEN), false, m::side_movies_off, m::side_movies_on),
    ("generated_over_pictures", Art::Scene(SCREEN), false, m::side_over_pictures_off, m::side_over_pictures_on),
    ("mine_sound", Art::Scene(UPRIGHT), false, m::side_mine_sound_off, m::side_mine_sound_on),
    ("fast_pad_poll", Art::Drawing(more::fast_poll), true, m::side_fast_poll_off, m::side_fast_poll_on),
    ("convert_pump_single", Art::Scene(VERSIONS), false, m::side_pump_on_five_off, m::side_pump_on_five_on),
    ("convert_five_keys", Art::Scene(VERSIONS), false, m::side_five_on_pump_off, m::side_five_on_pump_on),
    ("simplify_onigiri", Art::Scene(VERSIONS), false, m::side_without_onigiri_off, m::side_without_onigiri_on),
    ("no_stretch", Art::Scene([400.0, 360.0]), false, m::side_no_stretch_off, m::side_no_stretch_on),
    ("dancing_hand_multiplayer", Art::Scene(SCREEN), false, m::side_hand_in_battle_off, m::side_hand_in_battle_on),
    ("chat_names", Art::Scene(SCREEN), false, m::side_chat_names_off, m::side_chat_names_on),
    ("debug", Art::Scene(SCREEN), false, m::side_debug_off, m::side_debug_on),
    ("announcer.tag.profanity", Art::Drawing(more::profanity), false, m::side_profanity_off, m::side_profanity_on),
    ("skin.NoteTimedCharge", Art::Scene(UPRIGHT), false, m::side_charge_off, m::side_charge_on),
    ("skin.Onigiri", Art::Scene(UPRIGHT), false, m::side_onigiri_off, m::side_onigiri_on),
    ("skin.ShockArrows", Art::Scene(UPRIGHT), false, m::side_shock_arrows_off, m::side_shock_arrows_on),
    ("skin.Explosions", Art::Scene(UPRIGHT), false, m::side_explosions_off, m::side_explosions_on),
    ("skin.ReceptorFill", Art::Scene([360.0, 300.0]), false, m::side_receptor_fill_off, m::side_receptor_fill_on),
    ("skin.HitVariation", Art::Scene([360.0, 300.0]), false, m::side_hit_variation_off, m::side_hit_variation_on),
];

/// The drawing of switch row `id`, where it has one. `bundled_skin`: the
/// arrows chosen are one of the game's skins, whose parameters (`skin.*`)
/// are drawn; another skin's parameters are its own, nothing known to draw.
pub fn switch(id: &str, bundled_skin: bool) -> Option<SwitchArt> {
    if id.starts_with("skin.") && !bundled_skin {
        return None;
    }
    let &(_, art, sides, off, on) = entry(id)?;
    Some(SwitchArt {
        art,
        sides,
        lines: (off, on),
    })
}

/// Switch row `id`'s entry in [`SWITCHES`], by its key.
fn entry(id: &str) -> Option<&'static (&'static str, Art, bool, Line, Line)> {
    let key = super::options_room::rule_key(id);
    SWITCHES.iter().find(|(k, ..)| *k == key)
}

/// The size of switch row `id`'s tiles where the game draws them
/// ([`Art::Scene`]), whatever the skin chosen.
pub fn scene_size(id: &str) -> Option<[f32; 2]> {
    match entry(id)?.1 {
        Art::Scene(size) => Some(size),
        Art::Drawing(_) => None,
    }
}

/// The keys [`switch`] draws (for the report and the tests).
#[cfg(test)]
pub fn drawn() -> Vec<&'static str> {
    SWITCHES.iter().map(|(k, ..)| *k).collect()
}

/// Side `on` of `art` as a tile or a card draws it: Off of a switch whose
/// Off is the thing absent faded and struck through; `None` where a scene
/// draws it.
pub fn side(art: SwitchArt, on: bool) -> Option<DrawFn> {
    let Art::Drawing(draw) = art.art else {
        return None;
    };
    Some(Rc::new(move |env, size, cx| {
        let a = draw(env, size, on || !art.sides, cx);
        if on || art.sides {
            a
        } else {
            struck(env, size, a)
        }
    }))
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

/// An arrow from `a` to `b` (round PX-K), its shaft `thick` wide: one
/// shape of one fill, its outline a function of the distance along it
/// ([`arrow_profile`]) drawn as the 2D pass draws a smooth curve's fill
/// between it and its mirror, in pieces side by side that neither overlap
/// nor leave a gap. Its tail round, its shaft, a short bevel out to the
/// head's width and the head narrowing to its point at `b`: no stroke
/// laid over another, so it looks the same at any opacity, and every edge
/// anti-aliased, the tip's two sides meeting at one point.
pub(super) fn arrow(name: &str, a: [f32; 2], b: [f32; 2], thick: f32, color: [f32; 4]) -> Actor {
    let d = [b[0] - a[0], b[1] - a[1]];
    let length = (d[0] * d[0] + d[1] * d[1]).sqrt();
    let pieces = crate::look::graph_quads(arrow_profile(length, thick), color, |k| format!("{name}.{k}"));
    let mut f = frame(name, pieces);
    call(&mut f, "rotationz", &[d[1].atan2(d[0]).to_degrees()]);
    call(&mut f, "xy", &a);
    f
}

/// [`arrow`]'s outline for an arrow `length` long whose shaft is `thick`
/// wide, along the x axis from its tail at 0 to its point at `length`:
/// pieces whose curves are its half-width (`GraphFill::Mirrored` about
/// y 0), in order, each one's right edge the next one's left. The head
/// 3.4 shafts wide and about as long (never more than 0.6 of the
/// arrow), the bevel from the shaft out to it a little less than half a
/// shaft. Nothing for an arrow shorter than its shaft is wide.
pub(super) fn arrow_profile(length: f32, thick: f32) -> Vec<ddi_actor::curve::Piece> {
    use ddi_actor::curve::{Piece, Style, pieces};
    use ddi_actor::{Graph, GraphFill};
    let half = thick / 2.0;
    if length.is_nan() || thick.is_nan() || thick <= 0.0 || length <= thick {
        return Vec::new();
    }
    let wide = thick * 1.7;
    // What is past the round tail: the head, the bevel and the shaft,
    // each shorter on a short arrow, none of them nothing.
    let rest = length - half;
    let head = (thick * 3.4).min(rest * 0.6);
    let bevel = (thick * 0.45).min(rest * 0.2);
    // Room past the outline for its edge's anti-aliasing.
    let margin = 2.0;
    let fill = |l: f32, r: f32, y0: f32, y1: f32| Piece {
        rect: [l, -(y0.max(y1) + margin), r, y0.max(y1) + margin],
        graph: Graph {
            y: [y0, y1 - y0, 0.0, 0.0],
            stroke: 0.0,
            fill: GraphFill::Mirrored,
        },
    };
    // The round tail: a half circle's half-heights through a smooth
    // curve, flat where the shaft begins.
    let circle: Vec<f32> = (0..=3)
        .map(|k| {
            let x = half * k as f32 / 3.0;
            (half * half - (half - x) * (half - x)).max(0.0).sqrt()
        })
        .collect();
    let mut out = pieces(
        &circle,
        0.0,
        half,
        Style {
            stroke: 0.0,
            fill: GraphFill::Mirrored,
            base: 0.0,
        },
    );
    let neck = length - head;
    let shoulder = neck - bevel;
    if shoulder > half {
        out.push(fill(half, shoulder, half, half));
    }
    out.push(fill(shoulder, neck, half, wide));
    out.push(fill(neck, length, wide, 0.0));
    out
}

/// A color at `a` of its alpha.
pub(super) use crate::look::with_alpha as alpha;

/// The report's keys (`ddi_room::client_stats::ClientStats`' fields, its
/// schema `s` aside) each of the statistics slip's first lines stands
/// for, in the slip's order: what every report carries, as the web
/// (`web`) or the app sends it. Touch is the web's alone: the app's report
/// says nothing of a touch screen (round TF), as the privacy note says.
/// What a reconnect adds (`prev`) is the slip's lines after it.
pub fn statistics_slip(web: bool) -> Vec<&'static [&'static str]> {
    let mut keys: Vec<&'static [&'static str]> = vec![&["app"], &["system"], &["form"], &["gpu"]];
    if web {
        keys.push(&["touch"]);
    }
    keys.extend([&["build"][..], &["nth", "tries"]]);
    keys
}

/// Send usage statistics (rounds PX-J and PX-L): what is sent, as a
/// plain slip of its lines (the privacy note's heading over them, the
/// shell's own list: the web's or the app's, each thing sent with the
/// values it can take; those sent only on a reconnect under a line saying
/// so), and under them the note's "never a name…". On, the slip goes up
/// into a cloud (`assets/ui/cloud-upload.svg`: one shape, the upload's
/// arrow cut out of it); Off, the slip alone and faded, no cloud: none of
/// it leaves. Small (a card), its lines are bars as long as their words.
fn statistics(env: &Env, [w, h]: [f32; 2], on: bool, cx: &mut Cx) -> Actor {
    use ddi_l10n::msg::options as om;
    let platform = env.platform.l10n();
    let web = env.platform == super::data::Platform::Web;
    // What is sent with every report, then what only a reconnect adds.
    let items: Vec<String> = statistics_slip(web)
        .iter()
        .map(|keys| match keys[0] {
            "app" => om::stats_slip_client().into(),
            "system" => om::stats_slip_system(platform).into(),
            "form" => om::stats_slip_device(platform).into(),
            "gpu" => om::stats_slip_drawing(platform).into(),
            "touch" => om::stats_slip_touch().into(),
            "build" => om::stats_slip_version(env!("CARGO_PKG_VERSION")).into(),
            _ => om::stats_slip_connections().into(),
        })
        .collect();
    let again: Vec<String> = vec![
        om::stats_slip_ended().into(),
        om::stats_slip_lasted().into(),
        om::stats_slip_away(platform).into(),
        om::stats_slip_alive(platform).into(),
        om::stats_slip_round_trip().into(),
    ];
    let reconnect: String = om::stats_slip_reconnect().into();
    let heading: String = ddi_l10n::msg::pages::privacy_stats_game_heading(platform).into();
    let never: String = om::stats_slip_never().into();
    // The slip at its own size, then scaled into the picture.
    let sw = 300.0;
    let pad = 14.0;
    let (size, lh) = (12.0, 17.0);
    let text_w = sw - 2.0 * pad - 12.0;
    let wrap = |t: &String| super::dialog::wrap_lines(t, text_w, size);
    let lines: Vec<Vec<String>> = items.iter().map(wrap).collect();
    let again_lines: Vec<Vec<String>> = again.iter().map(wrap).collect();
    let reconnect_lines = super::dialog::wrap_lines(&reconnect, sw - 2.0 * pad, 11.0);
    let never_lines = super::dialog::wrap_lines(&never, sw - 2.0 * pad, 11.0);
    let heading_h = 24.0;
    let count = |l: &[Vec<String>]| -> f32 { l.iter().map(|l| l.len().max(1) as f32 * lh).sum() };
    let list_h = count(&lines) + 6.0 + reconnect_lines.len() as f32 * 15.0 + count(&again_lines);
    let slip_h = pad + heading_h + list_h + 10.0 + never_lines.len() as f32 * 15.0 + pad;
    // The cloud over the slip (its room kept Off too: the slip stays put
    // and only the cloud goes).
    let cloud = [94.0, 60.0];
    let cloud_room = cloud[1] + 14.0;
    let total = cloud_room + slip_h;
    let k = (w * 0.92 / sw).min(h * 0.94 / total);
    let small = sw * k < 150.0;
    let top = -total / 2.0;
    let mut c = Vec::new();
    if on {
        let mut s = ddi_actor::Sprite::new(cx.texture("ui/cloud-upload.svg", cloud[0] * k * 2.0), Vec::new(), cloud);
        s.shape.hide_unloaded = true;
        let mut a = crate::look::named(ddi_actor::Kind::Sprite(s), "Cloud");
        call(&mut a, "diffuse", &env.color("Accent"));
        call(&mut a, "xy", &[0.0, top + cloud[1] / 2.0]);
        c.push(a);
    }
    // The slip.
    let sy = top + cloud_room;
    let mut slip = Vec::new();
    slip.push(piece("Slip", [sw, slip_h], [0.0, sy + slip_h / 2.0], env.color("Plate2"), 8.0));
    let at = [0.0, sy + slip_h / 2.0];
    slip.push(crate::look::outlined("Slip.Edge", [sw, slip_h], env.color("Line2"), 8.0, 1.0, at));
    let x0 = -sw / 2.0 + pad;
    let text = |c: &mut Vec<Actor>, name: &str, t: &str, size: f32, weight: u16, color: &str, at: [f32; 2]| {
        if small {
            // As long as its words, as thick as their letters.
            let len = crate::look::mono_width(t, size).min(sw - 2.0 * pad - (at[0] - x0));
            c.push(piece(name, [len, size * 0.5], [at[0] + len / 2.0, at[1]], alpha(env.color(color), 0.8), size * 0.25));
        } else {
            c.push(super::left(env.text(name, &ddi_l10n::UiText::data(t), size, weight, color), at[0], at[1]));
        }
    };
    let mut y = sy + pad + heading_h / 2.0 - 2.0;
    text(&mut slip, "Heading", &heading, 13.0, 700, "Text", [x0, y]);
    y = sy + pad + heading_h + lh / 2.0;
    let list = |slip: &mut Vec<Actor>, y: &mut f32, lines: &[Vec<String>], from: usize| {
        for (i, item) in lines.iter().enumerate() {
            let i = from + i;
            slip.push(piece(&format!("Dot{i}"), [4.0, 4.0], [x0 + 3.0, *y], env.color("Accent"), 2.0));
            for (j, l) in item.iter().enumerate() {
                text(slip, &format!("Item{i}.{j}"), l, size, 400, "Secondary", [x0 + 12.0, *y]);
                *y += lh;
            }
        }
    };
    list(&mut slip, &mut y, &lines, 0);
    y += 6.0 - lh / 2.0 + 15.0 / 2.0;
    for (j, l) in reconnect_lines.iter().enumerate() {
        text(&mut slip, &format!("Reconnect{j}"), l, 11.0, 600, "Muted", [x0, y]);
        y += 15.0;
    }
    y += lh / 2.0 - 15.0 / 2.0;
    list(&mut slip, &mut y, &again_lines, lines.len());
    y += 10.0 - lh / 2.0 + 15.0 / 2.0;
    for (j, l) in never_lines.iter().enumerate() {
        text(&mut slip, &format!("Never{j}"), l, 11.0, 400, "Muted", [x0, y]);
        y += 15.0;
    }
    let mut slip = frame("Slip", slip);
    if !on {
        slip.base_alpha = 0.45;
    }
    c.push(slip);
    let mut f = frame("Statistics", c);
    call(&mut f, "zoom", &[k]);
    f
}

/// The error report's keys (`ddi_room::error_report::Report`'s fields,
/// its schema `s` aside) each of the error slip's lines stands for, in the
/// slip's order (round DA). The web alone sends a report.
pub fn error_slip() -> Vec<&'static [&'static str]> {
    vec![&["kind"], &["route"], &["build"], &["system"], &["form"], &["gpu"], &["msg"]]
}

/// A made-up message as the game's code could raise it, before the scrub:
/// the error slip shows it, then what [`ddi_room::error_report::scrub`]
/// itself makes of it (round DA).
pub const ERROR_SAMPLE: &str =
    "panicked at crates/ui/src/screens/select.rs:812:9: no music in /Users/mika/Songs/rain.ogg for \"Mika\" at https://example.com/s/7f3a9c21e4";

/// Send error reports (round DA): what a report carries, as Send usage
/// statistics' slip shows its report: the privacy note's heading over the
/// report's lines, each thing sent with the values it can take
/// ([`error_slip`]), the message's line with a made-up message ([`ERROR_SAMPLE`],
/// faint) and under it the message the scrub itself makes of it, what it
/// took out in the accent; under them what is never sent. On, the slip goes
/// up into the cloud; Off, the slip alone and faded. Small (a card), its
/// lines are bars as long as their words.
fn error_report(env: &Env, [w, h]: [f32; 2], on: bool, cx: &mut Cx) -> Actor {
    use ddi_l10n::msg::options as om;
    let platform = super::data::Platform::Web.l10n();
    let items: Vec<String> = error_slip()
        .iter()
        .map(|keys| match keys[0] {
            "kind" => om::error_slip_kind().into(),
            "route" => om::error_slip_screen().into(),
            "build" => om::stats_slip_version(env!("CARGO_PKG_VERSION")).into(),
            "system" => om::stats_slip_system(platform).into(),
            "form" => om::stats_slip_device(platform).into(),
            "gpu" => om::stats_slip_drawing(platform).into(),
            _ => om::error_slip_message().into(),
        })
        .collect();
    let heading: String = ddi_l10n::msg::pages::privacy_errors_heading().into();
    let never: String = om::error_slip_never().into();
    let cleaned = ddi_room::error_report::scrub(ERROR_SAMPLE);
    // The slip at its own size, then scaled into the picture.
    let sw = 300.0;
    let pad = 14.0;
    let (size, lh) = (12.0, 17.0);
    let text_w = sw - 2.0 * pad - 12.0;
    let lines: Vec<Vec<String>> = items.iter().map(|t| super::dialog::wrap_lines(t, text_w, size)).collect();
    let never_lines = super::dialog::wrap_lines(&never, sw - 2.0 * pad, 11.0);
    // The example: in a box under the message's line, the raw message
    // over what is sent of it.
    let (es, elh) = (10.0, 13.0);
    let box_w = text_w;
    let ew = box_w - 16.0;
    let raw_lines = super::dialog::wrap_lines(ERROR_SAMPLE, ew, es);
    let sent_lines = super::dialog::wrap_lines(&cleaned, ew, es);
    let turn = 16.0;
    let box_h = 8.0 + raw_lines.len() as f32 * elh + turn + sent_lines.len() as f32 * elh + 8.0;
    let heading_h = 24.0;
    let count = |l: &[Vec<String>]| -> f32 { l.iter().map(|l| l.len().max(1) as f32 * lh).sum() };
    let list_h = count(&lines) + 4.0 + box_h;
    let slip_h = pad + heading_h + list_h + 10.0 + never_lines.len() as f32 * 15.0 + pad;
    let cloud = [94.0, 60.0];
    let cloud_room = cloud[1] + 14.0;
    let total = cloud_room + slip_h;
    let k = (w * 0.92 / sw).min(h * 0.94 / total);
    let small = sw * k < 150.0;
    let top = -total / 2.0;
    let mut c = Vec::new();
    if on {
        let mut s = ddi_actor::Sprite::new(cx.texture("ui/cloud-upload.svg", cloud[0] * k * 2.0), Vec::new(), cloud);
        s.shape.hide_unloaded = true;
        let mut a = crate::look::named(ddi_actor::Kind::Sprite(s), "Cloud");
        call(&mut a, "diffuse", &env.color("Accent"));
        call(&mut a, "xy", &[0.0, top + cloud[1] / 2.0]);
        c.push(a);
    }
    let sy = top + cloud_room;
    let mut slip = Vec::new();
    let at = [0.0, sy + slip_h / 2.0];
    slip.push(piece("Slip", [sw, slip_h], at, env.color("Plate2"), 8.0));
    slip.push(crate::look::outlined("Slip.Edge", [sw, slip_h], env.color("Line2"), 8.0, 1.0, at));
    let x0 = -sw / 2.0 + pad;
    let text = |c: &mut Vec<Actor>, name: &str, t: &str, size: f32, weight: u16, color: [f32; 4], at: [f32; 2]| {
        if small {
            // As long as its words, as thick as their letters.
            let len = crate::look::mono_width(t, size).min(sw - 2.0 * pad - (at[0] - x0));
            c.push(piece(name, [len, size * 0.5], [at[0] + len / 2.0, at[1]], alpha(color, 0.8), size * 0.25));
        } else {
            let mut a = env.text(name, &ddi_l10n::UiText::data(t), size, weight, "Text");
            call(&mut a, "diffuse", &color);
            c.push(super::left(a, at[0], at[1]));
        }
    };
    let mut y = sy + pad + heading_h / 2.0 - 2.0;
    text(&mut slip, "Heading", &heading, 13.0, 700, env.color("Text"), [x0, y]);
    y = sy + pad + heading_h + lh / 2.0;
    for (i, item) in lines.iter().enumerate() {
        slip.push(piece(&format!("Dot{i}"), [4.0, 4.0], [x0 + 3.0, y], env.color("Accent"), 2.0));
        for (j, l) in item.iter().enumerate() {
            text(&mut slip, &format!("Item{i}.{j}"), l, size, 400, env.color("Secondary"), [x0 + 12.0, y]);
            y += lh;
        }
    }
    // The example's box.
    let bx = x0 + 12.0;
    let by = y - lh / 2.0 + 4.0;
    let at = [bx + box_w / 2.0, by + box_h / 2.0];
    slip.push(piece("Sample", [box_w, box_h], at, env.color("Plate"), 5.0));
    slip.push(crate::look::outlined("Sample.Edge", [box_w, box_h], alpha(env.color("Line2"), 0.8), 5.0, 1.0, at));
    let ex = bx + 8.0;
    let mut ey = by + 8.0 + elh / 2.0;
    for (j, l) in raw_lines.iter().enumerate() {
        text(&mut slip, &format!("Raw{j}"), l, es, 400, alpha(env.color("Muted"), 0.7), [ex, ey]);
        ey += elh;
    }
    // Down to what is sent.
    let ay = ey - elh / 2.0;
    slip.push(arrow("Scrub", [ex + 6.0, ay + 1.0], [ex + 6.0, ay + turn - 1.0], 2.0, env.color("Accent")));
    ey += turn;
    for (j, l) in sent_lines.iter().enumerate() {
        // Each run its own: what the scrub put in the accent.
        let mut x = ex;
        for (r, (run, taken)) in placeholder_runs(l).into_iter().enumerate() {
            let color = if taken { env.color("Accent") } else { env.color("Text") };
            text(&mut slip, &format!("Sent{j}.{r}"), run, es, if taken { 600 } else { 400 }, color, [x, ey]);
            x += crate::look::mono_width(run, es);
        }
        ey += elh;
    }
    y = by + box_h + 10.0 + 15.0 / 2.0;
    for (j, l) in never_lines.iter().enumerate() {
        text(&mut slip, &format!("Never{j}"), l, 11.0, 400, env.color("Muted"), [x0, y]);
        y += 15.0;
    }
    let mut slip = frame("Slip", slip);
    if !on {
        slip.base_alpha = 0.45;
    }
    c.push(slip);
    let mut f = frame("ErrorReport", c);
    call(&mut f, "zoom", &[k]);
    f
}

/// `line` in runs, each with whether it is a placeholder the scrub put in
/// (`<path>`, `<url>`…), the rest between them as it is.
fn placeholder_runs(line: &str) -> Vec<(&str, bool)> {
    let mut runs = Vec::new();
    let mut rest = line;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else { break };
        let inner = &rest[open + 1..open + close];
        if inner.is_empty() || !inner.bytes().all(|b| b.is_ascii_lowercase()) {
            // Not one: as it is, up to the next '<'.
            let next = open + 1;
            runs.push((&rest[..next], false));
            rest = &rest[next..];
            continue;
        }
        if open > 0 {
            runs.push((&rest[..open], false));
        }
        runs.push((&rest[open..=open + close], true));
        rest = &rest[open + close + 1..];
    }
    if !rest.is_empty() {
        runs.push((rest, false));
    }
    runs
}

/// A brand's mark on a row's card (round TL), where the row is about that
/// brand's service and its owner's guidelines allow it there: General's
/// Twitch access, Twitch's Glitch ([`twitch_glitch`]). Never a switch's
/// drawing: the card draws a mark whole, outside what it fades, and
/// nothing strikes, tints or outlines it (`options_cards::Art::Mark`).
/// The same way, a card of one action's own drawing (round DA):
/// Experimental settings' flask (`options_flask`).
pub fn mark(id: &str) -> Option<DrawFn> {
    match id {
        "twitch" => Some(Rc::new(twitch_glitch) as DrawFn),
        super::options_levels::EXPERIMENTAL => Some(Rc::new(super::options_flask::flask) as DrawFn),
        _ => None,
    }
}

/// Twitch's Glitch as Twitch's brand package ships it
/// (`assets/ui/twitch-glitch.svg`: "glitch_flat_purple.svg", its colors,
/// Twitch Purple and white, unchanged; only what our SVG reader refuses
/// written as plain attributes, `REUSE.toml` and `credits/THIRD_PARTY.toml`
/// say how).
pub const TWITCH_GLITCH: &str = "ui/twitch-glitch.svg";

/// The Glitch's height over its width (its view box, 2400 × 2800).
pub const GLITCH_TALL: f32 = 2800.0 / 2400.0;

/// The Glitch's clear space, in its widths, from Twitch's Logo Usage
/// Guidelines v3.0 (page 2, "Clearspace"): `x`, a third of its width,
/// above it and on each side, and one and a half `x` below the bubble's
/// body (the bubble 2300 of its 2800 units; its tail reaches into that
/// space, as the guidelines draw it).
pub const GLITCH_CLEAR: f32 = 1.0 / 3.0;
const GLITCH_BODY: f32 = 2300.0 / 2400.0;

/// Its whole room with its clear space, in its widths: wide, tall.
pub const GLITCH_ROOM: [f32; 2] = [
    1.0 + 2.0 * GLITCH_CLEAR,
    GLITCH_CLEAR + GLITCH_BODY + 1.5 * GLITCH_CLEAR,
];

/// The narrowest it is drawn, in virtual pixels (the guidelines name no
/// least size; ours keeps its eyes two pixels wide at a scale of 1); where
/// a picture is smaller, it is not drawn at all.
pub const GLITCH_LEAST: f32 = 24.0;

/// Twitch's Glitch in a picture `size` around its middle: as large as fits
/// with its clear space kept inside the picture (at most 92 % of it), its
/// proportions kept, in its own colors (the sprite's diffuse white, at full
/// opacity), never turned, outlined or given an effect; nothing where it
/// would be narrower than [`GLITCH_LEAST`].
pub fn twitch_glitch(_env: &Env, [w, h]: [f32; 2], cx: &mut Cx) -> Actor {
    let gw = (w / GLITCH_ROOM[0]).min(h / GLITCH_ROOM[1]) * 0.92;
    if gw < GLITCH_LEAST {
        return frame("TwitchGlitch", Vec::new());
    }
    let size = [gw, gw * GLITCH_TALL];
    // Its room centered: the Glitch a clear space below the room's top.
    let top = -gw * GLITCH_ROOM[1] / 2.0 + gw * GLITCH_CLEAR;
    let texture = cx.texture(TWITCH_GLITCH, size[1] * 2.0);
    let mut s = ddi_actor::Sprite::new(texture, Vec::new(), size);
    s.shape.hide_unloaded = true;
    let mut a = crate::look::named(ddi_actor::Kind::Sprite(s), "Glitch");
    call(&mut a, "xy", &[0.0, top + size[1] / 2.0]);
    frame("TwitchGlitch", vec![a])
}

/// A controller's Start or Back card's picture (round LR): what the
/// control does, drawn as the game draws it. Start: the start prompt's
/// corner with its Start button, built by the prompt's own code as Start
/// countdown's picture is (`super::options_countdown::started`, its
/// Start full as at the moment it starts): what Start presses before a
/// play, and the confirm it is in the menus. Back: the screens' Back button (the header's,
/// [`super::back_button`]) over the play's quit button as the renderer
/// draws it over a play (`ddi_render::scene::add_quit_button`: a light
/// rim, a dark disc, a cross), which holding Back presses.
pub fn menu_control(env: &Env, [w, h]: [f32; 2], start: bool, cx: &mut Cx) -> Actor {
    if start {
        let mut p = super::options_countdown::started(env, [w, h], cx);
        p.name = "StartPicture".into();
        return frame("MenuControl", vec![p]);
    }
    let side = (w * 0.66).min(h * 0.4);
    let back = super::back_button(env, [side, side], [0.0, -h * 0.22]);
    // The quit button: its proportions the renderer's (its rim a 22nd of
    // its radius, at least a pixel; its cross 0.85 of the radius long and
    // 0.13 of it thick).
    let r = (w * 0.3).min(h * 0.17);
    let at = [0.0, h * 0.25];
    let rim = (r / 22.0).max(1.0);
    let mut quit = vec![
        piece("Rim", [r * 2.0, r * 2.0], at, [1.0, 1.0, 1.0, 0.3], r),
        piece("Disc", [(r - rim) * 2.0, (r - rim) * 2.0], at, [0.0, 0.0, 0.0, 0.6], r - rim),
    ];
    for (k, angle) in [45.0f32, -45.0].into_iter().enumerate() {
        let mut bar = quad(&format!("Cross{k}"), [r * 0.85, r * 0.13], [1.0, 1.0, 1.0, 0.95]);
        call(&mut bar, "xy", &at);
        call(&mut bar, "rotationz", &[angle]);
        quit.push(bar);
    }
    frame("MenuControl", vec![back, frame("Quit", quit)])
}

#[cfg(test)]
mod arrow_tests {
    use super::*;
    use ddi_actor::GraphFill;
    use ddi_actor::curve::at;

    /// The arrow's outline (round PX-K): pieces side by side from its
    /// tail to its point, no overlap and no gap, its width continuous
    /// from one to the next (one shape), its fill one, no stroke laid
    /// over it, its two sides meeting at the point.
    #[test]
    fn an_arrow_is_one_shape_whose_sides_meet_at_its_point() {
        for (length, thick) in [(200.0, 3.0), (60.0, 2.0), (12.0, 3.0), (31.0, 1.5), (4.0, 3.5), (500.0, 8.0)] {
            let p = arrow_profile(length, thick);
            if length <= thick {
                assert!(p.is_empty());
                continue;
            }
            assert!(p.len() >= 3, "{length} {thick}");
            assert!(p[0].rect[0].abs() < 1e-4);
            assert!((p.last().unwrap().rect[2] - length).abs() < 1e-4);
            let half = |k: usize, u: f32| at(p[k].graph.y, u).abs();
            for k in 0..p.len() {
                let [l, t, r, b] = p[k].rect;
                assert!(r > l, "{length} {thick}: piece {k} has a width");
                // About the axis, one fill, no stroke.
                assert!((t + b).abs() < 1e-4);
                assert_eq!(p[k].graph.fill, GraphFill::Mirrored);
                assert_eq!(p[k].graph.stroke, 0.0);
                // Inside its box.
                for j in 0..=8 {
                    assert!(half(k, j as f32 / 8.0) < b, "{length} {thick}: {k}");
                }
                if k + 1 < p.len() {
                    // Side by side: no gap, no overlap, one width.
                    assert!((r - p[k + 1].rect[0]).abs() < 1e-4, "{length} {thick}: {k}");
                    assert!((half(k, 1.0) - half(k + 1, 0.0)).abs() < 1e-3, "{length} {thick}: joint {k}");
                }
            }
            // The tail round from nothing, the point nothing.
            assert!(half(0, 0.0) < 1e-3);
            assert!(half(p.len() - 1, 1.0) < 1e-4);
            // The head wider than the shaft.
            let widest = (0..p.len()).map(|k| half(k, 0.0).max(half(k, 1.0))).fold(0.0f32, f32::max);
            assert!((widest - thick * 1.7).abs() < 1e-3);
        }
    }

    /// The drawn arrow: its pieces alone, each one quad of the one color,
    /// none named twice.
    #[test]
    fn a_drawn_arrow_is_its_pieces_alone() {
        let a = arrow("A", [10.0, 20.0], [110.0, 60.0], 3.0, [1.0, 0.5, 0.25, 0.4]);
        let n = arrow_profile((100.0f32 * 100.0 + 40.0 * 40.0).sqrt(), 3.0).len();
        let ddi_actor::Kind::Frame(parts) = &a.kind else {
            panic!("a frame");
        };
        assert_eq!(parts.len(), n);
        let mut names: Vec<&str> = parts.iter().map(|q| q.name.as_str()).collect();
        names.dedup();
        assert_eq!(names.len(), n);
        for q in parts {
            let ddi_actor::Kind::Sprite(s) = &q.kind else {
                panic!("a quad");
            };
            assert!(s.shape.graph.is_some());
        }
    }
}

#[cfg(test)]
mod error_slip_tests {
    use super::*;

    fn cx() -> Cx {
        Cx::new(
            false,
            ddi_actor::screen::Viewport::new([1280.0, 720.0], [1280.0, 720.0], 1.0),
            0.0,
            0.0,
            None,
            std::rc::Rc::default(),
        )
    }

    /// Every named actor's text, by name, in drawing order.
    fn texts(a: &Actor, out: &mut Vec<(String, String)>) {
        match &a.kind {
            ddi_actor::Kind::Text(t) => out.push((a.name.clone(), t.text().to_string())),
            ddi_actor::Kind::Frame(c) => c.iter().for_each(|c| texts(c, out)),
            _ => {}
        }
    }

    /// Round DA: Send error reports' slip says exactly what a report
    /// carries, field by field, in the report's order (as the statistics
    /// slip does its report's, `the_statistics_slip_says_what_a_report_carries`).
    #[test]
    fn the_error_slip_says_what_a_report_carries() {
        let report = ddi_room::error_report::report("panic", "play", None, ERROR_SAMPLE).unwrap();
        let text = report.text();
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        let mut keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).filter(|k| *k != "s").collect();
        // In the report's order.
        keys.sort_by_key(|k| text.find(&format!("\"{k}\":")).unwrap());
        let slip: Vec<&str> = error_slip().into_iter().flatten().copied().collect();
        assert_eq!(slip, keys);
        // The slip's lines, one a key, each with its dot.
        let env = super::super::test_kit::env();
        let drawn = error_report(&env, [600.0, 900.0], true, &mut cx());
        let mut t = Vec::new();
        texts(&drawn, &mut t);
        let items: std::collections::BTreeSet<&str> =
            t.iter().filter_map(|(n, _)| n.strip_prefix("Item")?.split('.').next()).collect();
        assert_eq!(items.len(), slip.len());
    }

    /// Round DA: the example's message is the scrub's own of the made-up
    /// one: a report the server takes, with something of every kind the
    /// picture names taken out, and the picture draws exactly it.
    #[test]
    fn the_error_slip_shows_what_the_scrub_makes_of_its_example() {
        let cleaned = ddi_room::error_report::scrub(ERROR_SAMPLE);
        assert_eq!(
            cleaned,
            "panicked at ui/src/screens/select.rs:812:9: no music in <path> for <text> at <url>"
        );
        let report = ddi_room::error_report::report("panic", "play", None, ERROR_SAMPLE).unwrap();
        assert!(report.check());
        assert_eq!(report.msg, cleaned);
        let env = super::super::test_kit::env();
        let drawn = error_report(&env, [600.0, 900.0], false, &mut cx());
        let mut t = Vec::new();
        texts(&drawn, &mut t);
        let joined = |prefix: &str| -> String {
            t.iter().filter(|(n, _)| n.starts_with(prefix)).map(|(_, s)| s.as_str()).collect::<String>()
        };
        let squeeze = |s: &str| s.replace(' ', "");
        assert_eq!(squeeze(&joined("Sent")), squeeze(&cleaned));
        assert_eq!(squeeze(&joined("Raw")), squeeze(ERROR_SAMPLE));
        // The placeholders a run of their own each.
        let taken: Vec<&str> = t.iter().filter(|(n, s)| n.starts_with("Sent") && s.starts_with('<')).map(|(_, s)| s.as_str()).collect();
        assert_eq!(taken, ["<path>", "<text>", "<url>"]);
    }

    #[test]
    fn placeholders_are_runs_of_their_own() {
        assert_eq!(
            placeholder_runs("in <path> for <text>, a<b x <url>"),
            [("in ", false), ("<path>", true), (" for ", false), ("<text>", true), (", a<", false), ("b x ", false), ("<url>", true)]
        );
        assert_eq!(placeholder_runs("plain"), [("plain", false)]);
        assert_eq!(placeholder_runs(""), Vec::<(&str, bool)>::new());
    }
}
