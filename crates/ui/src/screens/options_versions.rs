//! The More charts rows' pictures (round PX-G, `docs/plans/ui-levels.md`,
//! section 32): Without onigiri, Without center, Pump on 5 keys and 5 keys
//! on Pump. Each a chart's phrase in its own layout beside the version the
//! game makes of it (`ddi_chart::simplify`, `Song::add_chart_versions`,
//! the library's own derivation), each drawn by the game in the skin the
//! player has for that layout ([`StillPicture::pair`]: two stills put side
//! by side by the shell). On shows the original and the version, Off the
//! original alone. The notes a version leaves out (the onigiri, the
//! center) are outlined in the original in the accent, as Limit jumps'
//! phrases mark what a choice simplifies.
//!
//! Without center's three choices: under the fields, two songs' charts
//! as song select lists them, the version marked as it marks it
//! (`super::select::version_name`): one song with no Single chart of the
//! difficulty, where Where missing and All add the version, and one with
//! its own, where only All does.

use std::rc::Rc;

use ddi_chart::simplify::Kind;
use ddi_chart::{Chart, Difficulty, Layout, Note, NoteKind, Song, Tick, TimingMap};

use super::Env;
use super::chooser::{DrawFn, Picture, StillPicture};
use crate::look::{self, call, quad};
use crate::screen::Cx;
use crate::state::settings::Settings;

/// A tile's picture: two fields side by side, tall enough for the
/// phrase's four beats.
pub const PICTURE: [f32; 2] = [400.0, 380.0];

/// Without center's tiles: the fields and the two songs' charts under
/// them.
pub const CENTER_PICTURE: [f32; 2] = [400.0, 440.0];

/// The share of a picture's height under the fields for their names.
const NAMES: f32 = 0.09;

/// The rows drawn so, their original layout and what the game makes.
const ROWS: [(&str, &str, Kind); 4] = [
    ("simplify_onigiri", "danoni-7", Kind::WithoutOnigiri),
    ("simplify_center", "pump-single", Kind::WithoutCenter),
    ("convert_pump_single", "pump-single", Kind::FromPumpSingle),
    ("convert_five_keys", "danoni-5", Kind::FromFiveKeys),
];

/// Whether row `id` is drawn here.
pub fn drawn(id: &str) -> bool {
    ROWS.iter().any(|(r, ..)| *r == id)
}

/// The phrase of `layout`'s notes over four beats: across the pad, the
/// lane a version moves or leaves out (the onigiri, the center) between
/// the others and in a jump.
fn notes(layout: &str) -> Vec<Note> {
    const B: i64 = ddi_chart::TICKS_PER_BEAT;
    let tap = |tick: i64, lane: u8| Note::new(Tick(tick), lane, NoteKind::Tap);
    let steps: &[(i64, u8)] = match layout {
        // L, DL, D, the onigiri, U, UR, R.
        "danoni-7" => &[(0, 0), (1, 2), (2, 3), (3, 4), (4, 6), (4, 3), (5, 1), (6, 3), (7, 5)],
        // DL, UL, the center, UR, DR.
        "pump-single" => &[(0, 0), (1, 2), (2, 3), (3, 2), (4, 1), (4, 4), (5, 2), (6, 0), (6, 3), (7, 2)],
        // L, D, U, R, the onigiri.
        _ => &[(0, 0), (1, 4), (2, 2), (3, 1), (4, 3), (4, 4), (5, 0), (6, 4), (7, 3)],
    };
    steps.iter().map(|&(half, lane)| tap(half * B / 2, lane)).collect()
}

/// The version of kind `kind` the game makes of a chart of `layout` with
/// `notes` (its layout and notes), by the library's own derivation.
fn version(layout: &str, notes: &[Note], kind: Kind) -> Option<(String, Vec<Note>)> {
    let chart = Chart::plain(layout, Difficulty::Hard, 9, notes.to_vec());
    let mut song = Song::generated("", TimingMap::constant(120.0, 0.0), chart, "settings");
    song.add_chart_versions();
    song.charts
        .into_iter()
        .find(|c| c.derivation.as_ref().is_some_and(|d| d.kind() == kind))
        .map(|c| (c.layout, c.notes))
}

/// The layout and lanes the game's derivation of kind `kind` gives a
/// chart of `layout` (`ddi_chart::simplify`'s own).
fn mapping(kind: Kind, layout: &str) -> Option<(&'static str, &'static [Option<u8>])> {
    use ddi_chart::simplify as s;
    match kind {
        Kind::WithoutOnigiri => s::without_onigiri(layout),
        Kind::WithoutCenter => s::without_center(layout),
        Kind::FromPumpSingle => s::from_pump_single(layout),
        Kind::FromFiveKeys => s::from_five_keys(layout),
    }
}

/// The settings a part of the picture is drawn in: the player's, on
/// `layout` (its skin the player's for that layout), the notes alone.
fn part_settings(settings: &Settings, layout: &str) -> Settings {
    let mut s = settings.clone();
    s.style = layout.to_string();
    s.reverse = false;
    super::options_choosers::plain_notes(&mut s);
    s
}

/// Row `id`'s tile for value `value` in `settings` (On/Off: 1 On; Without
/// center: Off, Where missing, All).
pub fn picture(id: &str, value: usize, settings: &Settings) -> Option<Picture> {
    let &(_, from, kind) = ROWS.iter().find(|(r, ..)| *r == id)?;
    let center = kind == Kind::WithoutCenter;
    let size = if center { CENTER_PICTURE } else { PICTURE };
    let fields_h = size[1] * if center { 0.74 } else { 1.0 - NAMES };
    let half = size[0] * (1.0 - super::chooser::PAIR_GAP) / 2.0;
    let original = notes(from);
    let (to, made) = version(from, &original, kind)?;
    let lanes = |l: &str| Layout::builtin(l).map_or(4, |l| l.lane_count());
    let left_lanes = lanes(from);
    // The phrase made for a part's shape, the names under it.
    let phrase = |n: &[Note], lanes: usize| super::options_choosers::phrase_still(n, n, lanes, [half, fields_h]);
    let left = phrase(&original, left_lanes);
    // What the version leaves out, outlined in the original.
    let dropped: Vec<Note> = match kind {
        Kind::WithoutOnigiri | Kind::WithoutCenter => {
            let (_, mapping) = mapping(kind, from)?;
            original.iter().filter(|n| mapping.get(usize::from(n.lane)).is_none_or(Option::is_none)).cloned().collect()
        }
        _ => Vec::new(),
    };
    let on = value > 0;
    let names = Names {
        from: super::data::style_name(from, "").into(),
        to: super::data::style_name(&to, "").into(),
        mark: super::select::version_name(kind).into(),
    };
    let marks = Marks {
        phrase: left.clone(),
        lanes: left_lanes,
        dropped,
        fields_h,
        half,
        names,
        on,
        center: center.then_some(value),
    };
    let over: DrawFn = Rc::new(move |env: &Env, size: [f32; 2], _: &mut Cx| marks.draw(env, size));
    let left_part = StillPicture::phrase_part(part_settings(settings, from), left);
    if !on {
        // The original alone, the same size, in the middle.
        let mut alone = left_part;
        if let Some(p) = &mut alone.phrase {
            p.lane *= half / size[0];
        }
        alone.over = Some(over);
        return Some(Picture::Still(Box::new(alone)));
    }
    let right = StillPicture::phrase_part(part_settings(settings, &to), phrase(&made, lanes(&to)));
    Some(StillPicture::pair(left_part, right, Some(over)))
}

/// The names under a tile's fields.
struct Names {
    from: String,
    to: String,
    mark: String,
}

/// What a tile draws over its fields: the outlines round what the
/// version leaves out, the arrow between, the names, and Without center's
/// two songs' charts.
struct Marks {
    phrase: ddi_engine::demo::Phrase,
    lanes: usize,
    dropped: Vec<Note>,
    fields_h: f32,
    half: f32,
    names: Names,
    on: bool,
    center: Option<usize>,
}

impl Marks {
    fn draw(&self, env: &Env, [w, h]: [f32; 2]) -> ddi_actor::Actor {
        // The picture's natural size to `[w, h]`.
        let k = w / if self.center.is_some() { CENTER_PICTURE[0] } else { PICTURE[0] };
        let half = self.half * k;
        let fields_h = self.fields_h * k;
        // The original's middle: the left part's, or the picture's alone.
        let left_mid = if self.on { -w / 2.0 + half / 2.0 } else { 0.0 };
        let mut parts = Vec::new();
        // A part's size as the shell draws it: its share of the width, the
        // picture's height.
        let size = [half, h];
        let [arrow, ..] = self.phrase.place(size, self.lanes);
        let top = -h / 2.0;
        let accent = env.color("Chooser.Simplified");
        // What goes, where the version is made.
        for n in self.dropped.iter().filter(|_| self.on) {
            let [x, y] = self.phrase.at(size, self.lanes, n.lane, n.tick.0);
            let side = arrow * 1.04;
            let mut ring = quad("Dropped", [side, side], accent);
            call(&mut ring, "cornerradius", &[arrow * 0.26]);
            call(&mut ring, "outline", &[(arrow * 0.07).max(1.5)]);
            call(&mut ring, "xy", &[left_mid - half / 2.0 + x, top + y]);
            parts.push(ring);
        }
        let name_y = top + fields_h + 14.0 * k;
        let font = 12.0 * k;
        let label = |name: &str, text: &str, x: f32, color: &str| {
            let mut t = env.text(name, text, font, 600, color);
            look::ellipsized(&mut t, half);
            call(&mut t, "xy", &[x, name_y]);
            t
        };
        parts.push(label("From", &self.names.from, left_mid, "Secondary"));
        if self.on {
            let right_mid = w / 2.0 - half / 2.0;
            let to = format!("{} · {}", self.names.to, self.names.mark);
            parts.push(label("To", &to, right_mid, "Text"));
            // The arrow between the fields, at the receptors' height and
            // down the middle of the gap.
            let mut a = env.text("Arrow", "→", 40.0 * k, 700, "Chooser.Simplified");
            call(&mut a, "xy", &[0.0, top + fields_h * 0.45]);
            parts.push(a);
        }
        if let Some(value) = self.center {
            parts.push(self.songs(env, [w, h], k, value));
        }
        super::frame("Versions", parts)
    }

    /// Without center's two songs as song select lists their charts:
    /// one with Pump single alone, one with its own Single chart too; the
    /// version listed where `value` adds it, marked.
    fn songs(&self, env: &Env, [w, h]: [f32; 2], k: f32, value: usize) -> ddi_actor::Actor {
        let row_h = 26.0 * k;
        let font = 11.0 * k;
        let first = -h / 2.0 + self.fields_h * k + 40.0 * k;
        let chip = |name: &str, text: &str, version: bool| {
            let tw = look::mono_width(text, font) + 14.0 * k;
            let color = if version { "Text" } else { "Secondary" };
            let mut plate = quad(&format!("{name}.Plate"), [tw, row_h - 6.0 * k], env.color("Plate2"));
            call(&mut plate, "cornerradius", &[5.0 * k]);
            if version {
                let mut edge = quad(&format!("{name}.Edge"), [tw, row_h - 6.0 * k], env.color("Chooser.Simplified"));
                call(&mut edge, "cornerradius", &[5.0 * k]);
                call(&mut edge, "outline", &[1.5 * k]);
                let t = env.text(name, text, font, 600, color);
                return (tw, vec![plate, edge, t]);
            }
            let t = env.text(name, text, font, 600, color);
            (tw, vec![plate, t])
        };
        let pump = self.names.from.clone();
        let single = self.names.to.clone();
        let made = format!("{single} · {}", self.names.mark);
        // Song one: Pump alone; song two: Pump and its own Single.
        let songs: [(Vec<(String, bool)>, bool); 2] = [
            (vec![(pump.clone(), false)], value >= 1),
            (vec![(pump, false), (single, false)], value >= 2),
        ];
        let mut parts = Vec::new();
        for (r, (charts, adds)) in songs.into_iter().enumerate() {
            let y = first + r as f32 * row_h;
            let mut chips: Vec<(String, bool)> = charts;
            if adds {
                chips.push((made.clone(), true));
            }
            let mut x = -w / 2.0 + 6.0 * k;
            let mut note = env.text(&format!("Song{r}"), "♪", font + 2.0 * k, 700, "Muted");
            call(&mut note, "xy", &[x + 6.0 * k, y]);
            parts.push(note);
            x += 18.0 * k;
            for (c, (text, version)) in chips.iter().enumerate() {
                let (tw, mut pieces) = chip(&format!("Song{r}.Chart{c}"), text, *version);
                for p in &mut pieces {
                    call(p, "xy", &[x + tw / 2.0, y]);
                }
                parts.extend(pieces);
                x += tw + 6.0 * k;
            }
        }
        super::frame("Songs", parts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_row_has_its_version_made_by_the_game() {
        for (row, from, kind) in ROWS {
            let original = notes(from);
            let (to, made) = version(from, &original, kind).unwrap_or_else(|| panic!("{row}"));
            let want = mapping(kind, from).unwrap().0;
            assert_eq!(to, want, "{row}");
            let lost = original.len() - made.len();
            match kind {
                Kind::WithoutOnigiri | Kind::WithoutCenter => assert!(lost > 0, "{row}"),
                _ => assert_eq!(lost, 0, "{row}"),
            }
            for value in 0..2 {
                assert!(picture(row, value, &Settings::default()).is_some());
            }
        }
    }
}
