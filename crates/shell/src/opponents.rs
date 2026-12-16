//! A multiplayer stage's CPU opponents beside the field
//! (plan `multiplayer-prototype-progress`, M3, M6, M6b and the
//! feedback round of 2026-11-12; plan `multiplayer-ui`, "Play and
//! spectator layout" and "Faithful miniature fields"), in the side space,
//! never over the field.
//!
//! Each opponent has a miniature field in a stable slot ([`arrange_up_to`]): the
//! tap-only copy of the chart it plays scrolling to its receptors on this
//! play's song clock, drawn by the play's own noteskin on a band as the
//! play's field's (`ddi_render::scene::Miniature`, fed by its stream of
//! judged moments, `ddi_session::battle::feed`), its life gauge and combo
//! by the play's HUD placed on it as the play's are on the play's field
//! (with the power bar above the gauge), its judgments' hit effects (the
//! skin's where its components draw them, else a glow of the judgment's
//! color, [`draw_fields`]), and its name and its level's stars above it
//! (`ddi_ui::stars`; never a number). A miniature's field has the play's
//! own field's proportion ([`rows_for`]: as many lanes tall, ten on a
//! screen wider than tall, its receptors as far from their end), so it
//! reads as a small copy of the player's field and shows as far ahead.
//! The slots are
//! split between the two sides of the field, the first half on the left,
//! in the order the room seated them, in grids of the same size, as large
//! as each side's room clear of what is on it allows (the HUD's score, its
//! watermark, the quit button's place, the attack warning's) up to half
//! the play's own lane ([`MINI_LANE_SHARE`]: one to four opponents are
//! no larger than that), down to
//! lanes of [`MINI_LANE_MIN`] in the margins a phone held upright leaves,
//! and they never move: one that is out stays in place, dimmed, saying so.
//! A status line under the right side's slots (beside the watermark where
//! the sides are too narrow for words) says "Stage won", and a battle's
//! moment that no announcer line said for a few seconds (fading, at once
//! under reduced motion). With lyrics over the play too.
//!
//! Every opponent of a room's stage (eight at most) has its own miniature
//! at every size a play is drawn at. Only where there are more opponents
//! than slots at the smallest miniature (a development-only practice far
//! beyond the cap, or a window too small for a room's eight) do the
//! opponents take turns in the slots ([`rotate`], [`ROTATION_V0`]), but
//! for those a stage keeps in view (`ddi_session::battle::Battle::kept_seats`:
//! none until attacks exist).

use ddi_actor::text::{RunMetrics, TextMeasure, TextStyle};
use ddi_render::FieldGeometry;
use ddi_render::draw2d::{Affine, Blend, DrawList, Quad, Shape};
use ddi_session::battle::OpponentView;

/// The theme's text face (`crates/theme/src/infinito.toml`), with the
/// language's faces after it ([`ddi_l10n::font_stack`]).
/// The play overlay's face (the theme's numbers' face), its fallbacks after it
/// by `ddi_l10n::font_stack`.
pub(crate) const FACE: &str = "Iosevka Custom, Iosevka Term, monospace";

const TEXT: [f32; 4] = [0.92, 0.92, 0.95, 1.0];
const MUTED: [f32; 4] = [0.80, 0.80, 0.86, 1.0];
const WON: [f32; 4] = [0.98, 0.84, 0.45, 1.0];

/// What a stage shows of its opponents around their miniatures.
#[derive(Clone, Debug, Default)]
pub struct Shown {
    pub opponents: Vec<OpponentView>,
    /// "Out" and "Stage won", worded.
    pub out: String,
    /// "Left the stage" and its short form ("Left", where a field is too
    /// narrow for it), worded: a competitor who left the stage rather
    /// than going out by their life (`OpponentView::left`).
    pub left: (String, String),
    /// "Failed", worded: a competitor failed and playing on
    /// (`OpponentView::failed`, room model revision 15).
    pub failed: String,
    pub won: Option<String>,
    /// A battle's moment no announcer line said, worded, and how opaque,
    /// `0..=1`.
    pub cue: Option<(String, f32)>,
    /// How each opponent's score shows on its miniature.
    pub score: ScoreShown,
    /// A quiet word at the status line's start (a watched stage's: who
    /// is followed, how to follow someone).
    pub label: Option<String>,
    /// After the label, how to follow another competitor while one is
    /// followed: the key's cap (Tab, a pad's shoulder by its name) and
    /// what it does, worded ("next player"); drawn quietly where both
    /// fit on the status line.
    pub label_key: Option<(String, String)>,
    /// After the label, quieter: a touch screen's way to follow someone
    /// in a watched stage ("Tap a field to follow it", feedback round P2),
    /// drawn where it fits on the status line.
    pub label_note: Option<String>,
    /// The slot of `fields` that is the field shown large (a watched
    /// stage's focus: the play's own field's place): no name line, no
    /// stars and no small score there (the HUD's places say them).
    pub large: Option<usize>,
    /// The seats whose stream is behind (a live stage's: their numbers
    /// held, their field marked quietly, dimmed, until it catches up).
    pub stale: Vec<usize>,
    /// A large field's ladder ([`crate::rivals::Ladder`]) and its words
    /// ("17 of 73 · 41 still in"), drawn in [`Fields::ladder`]'s place.
    pub ladder: Option<(String, crate::rivals::Ladder)>,
    /// The local player's own field among the miniatures (they are out of
    /// the stage and follow a competitor large): its seat and the word it
    /// is marked with in place of [`Shown::out`] ("Left" where they left
    /// the stage).
    pub own: Option<(usize, String)>,
    /// The seats whose name shows beside their field where their field
    /// is too small to carry it ([`Carry::name`]): those attacking the
    /// player or attacked by them, while their outline lasts.
    pub named: Vec<usize>,
}

/// What a miniature says of its opponent's score, as the local player's
/// Score display has their own: under DDI the score (the sum of the
/// proportional part and the absolute score, `OpponentView::sum`: a CPU's
/// its own, on the whole chart as the player's, so it compares with the
/// player's HUD beside it) or the percent; under another ruleset the percent. Never the
/// proportional part alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScoreShown {
    /// The score, the sum ("5987654").
    #[default]
    Sum,
    /// The percent to two decimals, floored ("98.76%"), never below
    /// 0 %.
    Percent,
}

impl ScoreShown {
    /// `o`'s score as shown (the percent where it has no sum).
    pub fn text(self, o: &OpponentView) -> String {
        match (self, o.sum) {
            (ScoreShown::Sum, Some(sum)) => sum.to_string(),
            // A live stage's person: the stream tells the sum alone.
            (ScoreShown::Percent, Some(sum)) if o.score.is_nan() => sum.to_string(),
            _ => {
                // Never below 0 % (round AC): the score says the rest.
                let hundredths = ((o.score * 1_000_000.0).round() as i64).div_euclid(100);
                let p = ddi_engine::rules::ddi::shown_hundredths(hundredths);
                format!("{}%", ddi_engine::rules::ddi::hundredths_text(p))
            }
        }
    }
}

/// A miniature's score: its size by the name line's (logical pixels),
/// and how far under the life gauge it is set (in the gauge's units, a
/// 72nd of a lane: the gauge is at 22 and 8 thick).
const SCORE_SIZE: (f32, f32, f32) = (0.8, 8.0, 11.0);
/// The least a score wider than its field is shrunk to.
const SCORE_FLOOR: f32 = 6.0;
const SCORE_TOP: f32 = 33.0;

/// A lane locked by a shock on a miniature (DDI's lane lock): the lane
/// darkened and its receptor's place tinted in the shock's violet, for
/// the lock's time. No skin's Lua runs for a miniature, so this is ours,
/// whatever the skin.
const LOCK_LANE: [f32; 4] = [0.0, 0.0, 0.0, 0.42];
const LOCK_TINT: [f32; 4] = [0.62, 0.42, 1.0, 0.50];

/// PROVISIONAL sizes (plan `multiplayer-prototype-progress`, the
/// feedback round of 2026-11-12), all in logical pixels or lanes.
///
/// A miniature's lane: at least this for a room's opponents (eight at
/// most: every one keeps its own miniature down to it; below it fewer
/// slots, the opponents taking turns), at least this beyond them (a
/// development-only practice: as many slots as fit at it, the rest taking
/// turns), and at most this share of the play's own lane (a value to
/// tune): a miniature is a copy of the play's field at half its size at
/// the most, so one to four opponents are no larger than that however
/// much room the sides have (the feedback round of 2026-11-12, part C:
/// "when there are too few players the miniatures get bigger than they
/// should"). No other cap: the play's own lane is bounded.
pub const MINI_LANE_MIN: f32 = 8.0;
pub const MINI_LANE_CROWD: f32 = 16.0;
/// The opponents a room of nine has, each with a slot of its own; past
/// them a field is large (`crate::rivals`).
pub const ROOM_OPPONENTS: usize = 8;
pub const MINI_LANE_SHARE: f32 = 0.5;
/// PROVISIONAL (`fields-all-v0`, the feedback round E1 of 2026-11-14):
/// past a room of nine's eight, every opponent has a field of its own
/// beside the play wherever all of them fit at this lane or more
/// (logical pixels: 72 at 1280×720 are nine columns by four rows a side
/// at about this size); where they do not, as many as fit at it, those
/// that matter to the player in them (`crate::rivals`), never fewer
/// than a room of nine's eight. A room of eight or fewer keeps its sizes
/// ([`MINI_LANE_MIN`] the floor, a phone's).
pub const MINI_LANE_ALL: f32 = 10.0;
/// A large field's fields (more than a room of nine's eight) may be cut
/// shorter than the play's proportion, down to this many lanes (six and
/// a half of look-ahead past their receptors), only where that lets every
/// opponent have one at [`MINI_LANE_ALL`].
const DENSE_ROWS_MIN: f32 = 8.0;
/// Between a large field's slots: the gap a room's slots have
/// ([`SLOT_GAP`]) for two columns a side, shrinking with more columns,
/// down to this (logical pixels).
const DENSE_GAP: f32 = 3.0;

/// What a large field's miniatures carry at their lane (the feedback
/// round E1): as they shrink, what no longer reads goes, in this order:
/// the score, then the level's stars, then the name, then the combo. The
/// life gauge, the power bar and Out stay at every size. A room of eight
/// or fewer carries everything at every size, as before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carry {
    pub score: bool,
    pub stars: bool,
    pub name: bool,
    pub combo: bool,
    /// Its holds, rolls and mines as the skin draws them; else plainly,
    /// as the built-in skin does (`ddi_render::scene::Miniature::plain`).
    pub skin_notes: bool,
}

/// PROVISIONAL (`carry-v0`): the lanes (logical pixels) from which a
/// large field's miniature carries its score, its stars, its name and
/// its combo.
pub const CARRY_SCORE: f32 = 16.0;
pub const CARRY_STARS: f32 = 13.0;
pub const CARRY_NAME: f32 = 11.0;
pub const CARRY_COMBO: f32 = 9.0;
/// PROVISIONAL (`plain-notes-v0`, follow-up round F): the lane (logical
/// pixels) from which a large field's miniature draws its holds, rolls
/// and mines as the skin does (its long notes' material and stencil, its
/// mines' electricity); below it they are drawn plainly, which the GPU
/// does in one run for every field. Chosen by looking: below it the
/// skin's drawing and the plain one cannot be told apart.
pub const CARRY_SKIN_NOTES: f32 = 24.0;

impl Carry {
    /// Everything: a room of eight or fewer's miniatures.
    pub const ALL: Carry = Carry {
        score: true,
        stars: true,
        name: true,
        combo: true,
        skin_notes: true,
    };

    /// What a miniature at `lane` carries, in a large field (`dense`) or
    /// not.
    pub fn at(lane: f32, dense: bool) -> Carry {
        if !dense {
            return Carry::ALL;
        }
        Carry {
            score: lane >= CARRY_SCORE,
            stars: lane >= CARRY_STARS,
            name: lane >= CARRY_NAME,
            combo: lane >= CARRY_COMBO,
            skin_notes: lane >= CARRY_SKIN_NOTES,
        }
    }
}
/// A miniature's field, in its lanes' heights: the play's own field's
/// proportion (the screen's height over the play's lane: ten on a screen
/// wider than it is tall, [`rows_for`]), so that an opponent's field
/// reads as a small copy of the player's and shows as far ahead. Within
/// these where a window's shape gives the play's field another (a phone
/// held upright has thirteen lanes of height: twelve; a window too short
/// for the play's least lane: eight).
const MINI_ROWS_MIN: f32 = 8.0;
const MINI_ROWS_MAX: f32 = 12.0;
/// Its receptors' place from the end they are at: as the play's own
/// field's (`FieldGeometry`: a lane and a half, the same share of its
/// height wherever its rows are the play's), so that its life gauge, its
/// combo and its power bar sit on it as the play's do on the play's
/// field (`ddi_render::hud`).
const MINI_RECEPTOR: f32 = 1.5;

/// How tall a miniature's field is for the play's field `geo`, in lanes:
/// as the play's own, within [`MINI_ROWS_MIN`] and [`MINI_ROWS_MAX`].
pub fn rows_for(geo: &FieldGeometry) -> f32 {
    (geo.height / geo.arrow.max(1.0)).clamp(MINI_ROWS_MIN, MINI_ROWS_MAX)
}
/// Above each field: its name line, as large as a tenth of the slot's
/// width between these sizes, and the room under it (and under its
/// stars' line where they have their own).
const NAME_MIN: f32 = 9.0;
const NAME_MAX: f32 = 14.0;
const NAME_GAP: f32 = 8.0;
/// The status line under one side's slots (the right's, else the left's):
/// a battle's moment no line said, and "Stage won"; and the least width
/// a side must have for it (else it goes beside the watermark).
const STATUS: f32 = 22.0;
const STATUS_MIN_WIDTH: f32 = 110.0;
/// Between slots, from the play's field's band and from the screen's
/// edges: these shares of a side's width, within these bounds.
const SLOT_GAP: (f32, f32, f32) = (0.04, 4.0, 10.0);
const FIELD_GAP: (f32, f32, f32) = (0.08, 4.0, 20.0);
const EDGE: (f32, f32, f32) = (0.04, 3.0, 10.0);
/// From what the slots keep clear of.
const CLEAR: f32 = 6.0;
/// A field's band is wider than its lanes by this many lanes, as the
/// play's (`ddi_render::scene::filter_band`).
const BAND_MORE: f32 = 0.3;
/// A slot's width in its lanes: its field's `span` lanes and its band's
/// margin (a stage's layout's: four, eight for a Double; the miniatures
/// were laid out four lanes wide whatever the stage until review finding
/// shell-render-1).
pub fn slot_lanes(span: f32) -> f32 {
    span.max(1.0) + BAND_MORE
}

/// A slot's level's stars (`ddi_ui::stars`): beside its name from this
/// width on, under it (a short line of their own) down to this one, and
/// below it the name alone; as tall as this share of the name's size; the
/// room over a line of their own.
const STARS_BESIDE: f32 = 170.0;
const STARS_LEAST: f32 = 44.0;
const STARS_SHARE: f32 = 0.8;
const STARS_UNDER_GAP: f32 = 3.0;

/// A slot's name line's size at `lane`, `wide` lanes wide
/// ([`slot_lanes`]).
fn name_size(lane: f32, wide: f32) -> f32 {
    (wide * lane / 10.0).clamp(NAME_MIN, NAME_MAX)
}

/// Where a slot's level's stars go, and how tall they are (logical
/// pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stars {
    /// At the name line's right end.
    Beside(f32),
    /// On a line of their own under the name.
    Under(f32),
    /// The slot is too narrow for them: the name alone.
    None,
}

fn stars_at(lane: f32, dense: bool, wide: f32) -> Stars {
    if !Carry::at(lane, dense).stars {
        return Stars::None;
    }
    let w = wide * lane;
    let tall = name_size(lane, wide) * STARS_SHARE;
    if w >= STARS_BESIDE {
        Stars::Beside(tall)
    } else if w >= STARS_LEAST {
        Stars::Under(tall.min((w - 2.0) / ddi_ui::stars::width(1.0)))
    } else {
        Stars::None
    }
}

/// What a slot has above its field at `lane`: its name line, and its
/// stars' where they have their own; nothing where a large field's
/// (`dense`) carries no name ([`Carry`]).
fn label(lane: f32, dense: bool, wide: f32) -> f32 {
    if !Carry::at(lane, dense).name {
        return 0.0;
    }
    name_size(lane, wide)
        + NAME_GAP
        + match stars_at(lane, dense, wide) {
            Stars::Under(tall) => tall + STARS_UNDER_GAP,
            _ => 0.0,
        }
}

/// Whether a slot at `lane`, `wide` lanes wide, its field `rows` lanes
/// tall, fits a cell.
fn fits(lane: f32, rows: f32, [w, h]: [f32; 2], dense: bool, wide: f32) -> bool {
    wide * lane <= w + 0.001 && label(lane, dense, wide) + rows * lane <= h + 0.001
}

/// Where an opponent's miniature goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slot {
    /// The seat it shows (an index into the room's order): its place's
    /// own until [`rotate`] says otherwise.
    pub seat: usize,
    /// The whole slot, its name line to its field's end, `[x, y, width,
    /// height]` in the target's pixels.
    pub rect: [f32; 4],
    /// Its field's geometry in the target's pixels.
    pub field: FieldGeometry,
    /// Its field's band, `[left, top, right, bottom]`.
    pub panel: [f32; 4],
    /// On the field's left.
    pub left: bool,
    /// How dark it is drawn over, `0..=1`: a slot whose seat is changing
    /// ([`rotate`]).
    pub dim: f32,
}

impl Slot {
    /// The whole slot with its field's band, `[left, top, right,
    /// bottom]`: its name line and its field.
    pub fn bounds(&self) -> [f32; 4] {
        let (r, p) = (self.rect, self.panel);
        [
            r[0].min(p[0]),
            r[1].min(p[1]),
            (r[0] + r[2]).max(p[2]),
            (r[1] + r[3]).max(p[3]),
        ]
    }
}

/// The opponents' miniatures' places ([`arrange_up_to`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Fields {
    /// The slots, the left side's first, each side's row by row from its
    /// left.
    pub slots: Vec<Slot>,
    /// The status line under the right side's slots (the left's where
    /// there is no right side; beside the watermark where that side is
    /// too narrow for words), `[x, y, width, height]`: a battle's moment
    /// no announcer line said, and "Stage won".
    pub status: [f32; 4],
    /// Fewer slots than opponents: whose miniature shows turns
    /// ([`rotate`]).
    pub rotating: bool,
    /// The miniatures' lane, logical pixels.
    pub lane: f32,
    /// Their fields' height, in lanes.
    pub rows: f32,
    /// Arrow heights shown past the receptors.
    pub range: f32,
    /// Their name lines' size, logical pixels, and where their levels'
    /// stars go.
    pub name: f32,
    pub stars: Stars,
    /// A large field's ladder ([`crate::rivals::Ladder`]): `[x, y, width,
    /// height]` in the target's pixels, under the left side's slots; none
    /// in a room of nine or fewer. Its strip of everyone's life only
    /// where not everyone has a field ([`Fields::rotating`]).
    pub ladder: Option<[f32; 4]>,
    /// What each miniature carries at the lane ([`Carry`]).
    pub carry: Carry,
    /// A large field's grid: more than a room of nine's eight shown.
    pub dense: bool,
    /// A watched grid in pages ([`arrange_grid`]): the fields a page
    /// shows, in the room's order; none where every field shows.
    pub page: Option<usize>,
}

/// A side's room for slots: `[left, top, right, bottom]`, logical pixels.
type Region = [f32; 4];

/// The largest lane, `limit` at most, whose slot is no taller than
/// `height` with a field `rows` lanes tall. Its label grows with it, but
/// for the step down where the stars move beside the name: looked at on
/// either side of it.
fn lane_for_height(limit: f32, height: f32, rows: f32, dense: bool, wide: f32) -> f32 {
    let full = lane_for_height_full(limit, height, rows, wide);
    if !dense || full >= CARRY_STARS {
        return full;
    }
    // A large field's label is lighter under each of [`Carry`]'s steps:
    // the largest lane within each step's span, the label constant (or
    // growing with it) there.
    let tall = |lane: f32| label(lane, true, wide) + rows * lane;
    let mut best = 0.0_f32;
    for (lo, hi) in [(CARRY_NAME, CARRY_STARS), (0.0, CARRY_NAME)] {
        let hi = limit.min(hi - 0.001);
        if hi < lo || tall(lo) > height {
            continue;
        }
        best = best.max(largest(lo, hi, |lane| tall(lane) <= height));
    }
    best
}

/// The largest of `lo..=hi` that `fits` (`hi`, else found by 24 halvings
/// from `lo`, which is taken to fit).
fn largest(mut lo: f32, mut hi: f32, fits: impl Fn(f32) -> bool) -> f32 {
    if fits(hi) {
        return hi;
    }
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if fits(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// [`lane_for_height`] where a slot carries everything.
fn lane_for_height_full(limit: f32, height: f32, rows: f32, wide: f32) -> f32 {
    let tall = |lane: f32| label(lane, false, wide) + rows * lane;
    let beside = STARS_BESIDE / wide;
    if limit >= beside {
        let lane = limit.min((height - NAME_MAX - NAME_GAP) / rows);
        if lane >= beside {
            return lane;
        }
    }
    let hi = limit.min(beside - 0.001).max(0.0);
    largest(0.0, hi, |lane| tall(lane) <= height)
}

/// `k` slots between the sides that hold `holds` of them: as even as
/// those allow, the left's the larger half.
fn split_by_holds(k: usize, holds: [usize; 2]) -> [usize; 2] {
    let left = k.div_ceil(2).max(k - holds[1].min(k)).min(holds[0]);
    [left, k - left]
}

/// `keep_out`'s boxes in logical pixels (`ratio` target pixels to one).
fn logical(keep_out: &[[f32; 4]], ratio: f32) -> Vec<[f32; 4]> {
    keep_out.iter().map(|k| k.map(|v| v / ratio)).collect()
}

/// A slot for `seat` at `[x, y]` (its name line's top left, logical
/// pixels), `size` in all, its field's `span` lanes `lane` wide under a
/// label `top` tall, receptors at its end under `reverse`; its places in
/// the target's pixels (`ratio` to one); on the field's `left`.
#[allow(clippy::too_many_arguments)]
fn slot_at(
    seat: usize,
    [x, y]: [f32; 2],
    size: [f32; 2],
    (lane, span): (f32, f32),
    top: f32,
    reverse: bool,
    ratio: f32,
    left: bool,
) -> Slot {
    let px = |v: f32| v * ratio;
    let [sw, sh] = size;
    let (ft, fb) = (y + top, y + sh);
    // Its lanes inside its band.
    let lanes = x + BAND_MORE / 2.0 * lane;
    let receptor = if reverse {
        fb - MINI_RECEPTOR * lane
    } else {
        ft + MINI_RECEPTOR * lane
    };
    Slot {
        seat,
        rect: [px(x), px(y), px(sw), px(sh)],
        // Its camera on its own middle.
        field: FieldGeometry {
            arrow: px(lane),
            left: px(lanes),
            receptor_y: px(receptor),
            direction: if reverse { -1.0 } else { 1.0 },
            width: px(2.0 * (lanes + span / 2.0 * lane)),
            height: px(ft + fb),
        },
        panel: [px(x), px(ft), px(x + sw), px(fb)],
        left,
        dim: 0.0,
    }
}

/// One way to put a side's slots in a region: so many columns and rows,
/// each cell this wide and tall.
#[derive(Clone, Copy, Debug)]
struct Grid {
    region: Region,
    cols: usize,
    rows: usize,
    cell: [f32; 2],
    /// Between its slots.
    gap: f32,
    dense: bool,
    /// A slot's width in its lanes ([`slot_lanes`]).
    wide: f32,
}

impl Grid {
    /// The largest lane its slots can have, their fields `rows` lanes
    /// tall.
    fn lane(&self, rows: f32) -> f32 {
        lane_for_height(self.cell[0] / self.wide, self.cell[1], rows, self.dense, self.wide)
    }
}

/// One side of the play's field.
#[derive(Clone)]
struct Side {
    /// Its rooms: what its keep-outs leave, each one avoided either by
    /// height (the room ends above or below it) or by width (beside it).
    regions: Vec<Region>,
    gap: f32,
    /// The field is to its right (the left side).
    left: bool,
    /// A large field's ([`Carry`], [`DENSE_GAP`]).
    dense: bool,
    /// A slot's width in its lanes ([`slot_lanes`]).
    wide: f32,
}

impl Side {
    /// The grids `k` slots can take in its rooms.
    fn grids(&self, k: usize) -> impl Iterator<Item = Grid> + '_ {
        let (dense, wide) = (self.dense, self.wide);
        self.regions.iter().flat_map(move |&region| {
            let (w, h) = (region[2] - region[0], region[3] - region[1]);
            (1..=k).map(move |cols| {
                let rows = k.div_ceil(cols);
                let gap = self.gap_for(cols);
                Grid {
                    region,
                    cols,
                    rows,
                    cell: [
                        (w - (cols as f32 - 1.0) * gap) / cols as f32,
                        (h - (rows as f32 - 1.0) * gap) / rows as f32,
                    ],
                    gap,
                    dense,
                    wide,
                }
            })
        })
    }

    /// Between `cols` columns of its slots: a room's gap, a large
    /// field's shrinking past two columns ([`DENSE_GAP`]).
    fn gap_for(&self, cols: usize) -> f32 {
        if self.dense {
            (self.gap * 2.0 / cols.max(1) as f32).clamp(DENSE_GAP.min(self.gap), self.gap)
        } else {
            self.gap
        }
    }

    /// The largest lane `k` slots can have on it, their fields `rows`
    /// lanes tall (any, with none): the best of its grids, two rows of
    /// two or four in a row, whichever gives more.
    fn lane(&self, k: usize, rows: f32) -> f32 {
        if k == 0 {
            return f32::MAX;
        }
        self.grids(k).map(|g| g.lane(rows)).fold(0.0, f32::max)
    }

    /// How `k` slots go on it at `lane`, their fields `rows` lanes tall:
    /// of the grids they fit (one, at a side's largest lane; several
    /// under the cap), the fewest columns, then the room nearest the
    /// field.
    fn grid(&self, k: usize, lane: f32, rows: f32) -> Option<Grid> {
        let near = |g: &Grid| {
            if self.left { -g.region[2] } else { g.region[0] }
        };
        let mut best: Option<Grid> = None;
        for g in self.grids(k).filter(|g| fits(lane, rows, g.cell, self.dense, self.wide)) {
            let better =
                best.is_none_or(|b| g.cols < b.cols || (g.cols == b.cols && near(&g) < near(&b)));
            if better {
                best = Some(g);
            }
        }
        best
    }

    /// How many slots it holds at lane `least`, their fields `rows`
    /// lanes tall.
    fn holds(&self, least: f32, rows: f32) -> usize {
        let (sw, sh) = (self.wide * least, label(least, self.dense, self.wide) + rows * least);
        // (A large field's gap at its least.)
        let gap = if self.dense {
            DENSE_GAP.min(self.gap)
        } else {
            self.gap
        };
        self.regions
            .iter()
            .map(|r| {
                let cols = ((r[2] - r[0] + gap) / (sw + gap)).floor().max(0.0);
                let lines = ((r[3] - r[1] + gap) / (sh + gap)).floor().max(0.0);
                (cols * lines) as usize
            })
            .max()
            .unwrap_or(0)
    }
}

/// The ways both sides' slots may go together (round PC, `lined-up-v1`:
/// the maintainer, 2026-12-05, "we should make them so they do line
/// up"), each with how its rows are lined up ([`Level`]): each room of
/// the left's with each of the right's, both from the lower of their two
/// tops (each to its own bottom), or both to the higher of their two
/// bottoms (each from its own top), so that the two sides' rows stand
/// level row for row whatever each side keeps clear of (the score and
/// the attack warning at the right, the quit button and the volume at
/// the left; the status line under the right side, the ladder under the
/// left); a side's own rooms where the other has no slot (`counts`).
fn paired(sides: &[Side; 2], counts: [usize; 2]) -> Vec<([Side; 2], Level)> {
    if counts[0] == 0 || counts[1] == 0 {
        return vec![(sides.clone(), Level::Top)];
    }
    let mut pairs: Vec<([Side; 2], Level)> = Vec::new();
    let mut seen: Vec<[Region; 2]> = Vec::new();
    for level in [Level::Top, Level::Bottom] {
        for &l in &sides[0].regions {
            for &r in &sides[1].regions {
                let both = match level {
                    Level::Top => {
                        let top = l[1].max(r[1]);
                        [[l[0], top, l[2], l[3]], [r[0], top, r[2], r[3]]]
                    }
                    Level::Bottom => {
                        let bottom = l[3].min(r[3]);
                        [[l[0], l[1], l[2], bottom], [r[0], r[1], r[2], bottom]]
                    }
                };
                if both.iter().any(|b| b[3] <= b[1]) || seen.contains(&both) {
                    continue;
                }
                seen.push(both);
                let with = |s: &Side, region: Region| Side {
                    regions: vec![region],
                    ..s.clone()
                };
                pairs.push(([with(&sides[0], both[0]), with(&sides[1], both[1])], level));
            }
        }
    }
    pairs
}

/// How the two sides' rows are lined up ([`paired`]): from one top (a
/// side with fewer rows level with the other's first ones), or to one
/// bottom (level with its last ones).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Top,
    Bottom,
}

/// `share` of `of`, within the bounds.
fn part((share, least, most): (f32, f32, f32), of: f32) -> f32 {
    (share * of).clamp(least, most)
}

/// Places `n` miniatures in the side space of the play's field `geo`
/// (`span` lanes wide, its notes scrolling the other way under
/// `reverse`) at `ratio` target pixels a logical one, clear of
/// `keep_out` (`[left, top, right, bottom]`, the target's pixels: the
/// HUD's score and watermark, the quit button's place and the attack
/// warning's, which the slots keep clear of whether they show or not so
/// that they never move). The first half (rounded up) on the left, the
/// rest on the right (another split only where that one has no room: a
/// field placed at a side), each side a grid of slots of one size
/// against the field, in the room its keep-outs leave: under or
/// over one, or beside it, whichever gives the larger miniatures. Their
/// fields have the play's own field's proportion ([`rows_for`]: as many
/// lanes tall, their receptors as far from their end), their lane is the
/// largest both sides allow up to [`MINI_LANE_SHARE`] of the play's own,
/// and under one side goes the status line.
///
/// Where all of them do not fit at the least lane ([`MINI_LANE_MIN`] for
/// a room's eight, a window too narrow for them), as many slots as fit
/// at it, and the opponents take turns in them ([`rotate`]); `None` where
/// not even one fits.
///
/// Past a room of nine's eight (a large field, the feedback round E1):
/// every opponent where all fit at [`MINI_LANE_ALL`] (on fields cut
/// shorter, down to [`DENSE_ROWS_MIN`] lanes, where only that lets them),
/// in the same grids with narrower gaps, carrying what reads at their
/// lane ([`Carry`]), in seat order, never moving; else as many as fit at
/// it (more than eight), or the eight slots a room of nine has, those
/// that matter to the player shown in them (`crate::rivals`). The
/// ladder's line under the left side's slots either way.
///
/// At most `most` opponents shown (Options' "Up to eight":
/// [`ROOM_OPPONENTS`], the slots of a room of nine past it as before
/// the feedback round E1; `usize::MAX`: every one that fits).
pub fn arrange_up_to(
    n: usize,
    most: usize,
    geo: &FieldGeometry,
    span: f32,
    reverse: bool,
    ratio: f32,
    keep_out: &[[f32; 4]],
) -> Option<Fields> {
    if n == 0 || ratio <= 0.0 {
        return None;
    }
    // A large field (more opponents than a room of nine has): every one
    // where they fit at [`MINI_LANE_ALL`], else as many as do (never
    // fewer than a room of nine's slots), those that matter to the player
    // in them (`crate::rivals`); the ladder under the left side's.
    let total = n;
    let large = total > ROOM_OPPONENTS;
    let (w, h) = (geo.width / ratio, geo.height / ratio);
    // The field's band (its filter's, a little wider than the lanes).
    let [mid, band] = ddi_render::scene::filter_band(geo, span);
    let field = [
        geo.left.min(mid - band / 2.0) / ratio,
        (geo.left + geo.arrow * span).max(mid + band / 2.0) / ratio,
    ];
    let keep = logical(keep_out, ratio);
    // Which side the status line goes under, given the sides' counts, and
    // whether that side has the width for its words.
    let raw = [field[0], w - field[1]];
    let wide = |side: usize| {
        raw[side] - part(EDGE, raw[side]) - part(FIELD_GAP, raw[side]) >= STATUS_MIN_WIDTH
    };
    let side = |side: usize, status: bool, dense: bool| -> Side {
        let (edge, gap) = (part(EDGE, raw[side]), part(FIELD_GAP, raw[side]));
        let wing = if side == 0 {
            [edge, field[0] - gap]
        } else {
            [field[1] + gap, w - edge]
        };
        let bottom = h - edge - if status { STATUS } else { 0.0 };
        let whole = [wing[0], edge, wing[1], bottom];
        let mut regions = rooms(whole, &keep, h);
        if large && side == 0 {
            // The ladder's line under the slots, inside each room (clear
            // of what the room is clear of).
            let below = STATUS + part(SLOT_GAP, raw[side]);
            regions.retain_mut(|r| {
                r[3] -= below;
                r[3] > r[1]
            });
        }
        Side {
            regions,
            gap: part(SLOT_GAP, raw[side]),
            left: side == 0,
            dense,
            wide: slot_lanes(span),
        }
    };
    // The sides for a split: the status line under the right side where
    // it has slots, else the left.
    let sides = |counts: [usize; 2], dense: bool| -> ([Side; 2], usize, bool) {
        let under = usize::from(counts[1] > 0);
        let reserved = wide(under);
        (
            [
                side(0, under == 0 && reserved, dense),
                side(1, under == 1 && reserved, dense),
            ],
            under,
            reserved,
        )
    };
    // The play's field's proportion, at no more than this share of it.
    let rows_play = rows_for(geo);
    let cap = geo.arrow / ratio * MINI_LANE_SHARE;
    // Whole target pixels.
    let whole = |lane: f32| (lane * ratio).floor() / ratio;
    let lane_for = |counts: [usize; 2], rows: f32, dense: bool| {
        let (s, ..) = sides(counts, dense);
        let pairs = paired(&s, counts);
        let best = pairs
            .iter()
            .map(|(p, _)| p[0].lane(counts[0], rows).min(p[1].lane(counts[1], rows)))
            .fold(0.0, f32::max);
        let mut lane = whole(best.min(cap));
        // A whole pixel under a side's largest may be a taller label's
        // (the stars under the name): down to one both sides fit.
        let fit = |lane: f32| {
            pairs.iter().any(|(p, _)| {
                (0..2).all(|i| counts[i] == 0 || p[i].grid(counts[i], lane, rows).is_some())
            })
        };
        while lane > 0.0 && !fit(lane) {
            lane -= 1.0 / ratio;
        }
        lane.max(0.0)
    };
    // How many slots each side holds at the lane `least` with the other
    // (their rooms paired, [`paired`]).
    let holds = |least: f32, rows: f32, dense: bool| -> [usize; 2] {
        let s = [side(0, wide(0), dense), side(1, wide(1), dense)];
        paired(&s, [1, 1])
            .iter()
            .map(|(p, _)| [p[0].holds(least, rows), p[1].holds(least, rows)])
            .max_by_key(|h| h[0] + h[1])
            .unwrap_or([0, 0])
    };
    let split = |k: usize| [k.div_ceil(2), k / 2];
    // A large field shown whole, or as many of it as fit at the least:
    // the split, the lane and the fields' height.
    let dense_plan = || -> Option<([usize; 2], f32, f32)> {
        if !large || most <= ROOM_OPPONENTS {
            return None;
        }
        let want = total.min(most);
        // Every one, in the play's proportion, else on fields cut
        // shorter, a lane at a time, down to [`DENSE_ROWS_MIN`].
        let mut rows = rows_play;
        loop {
            let lane = lane_for(split(want), rows, true);
            if lane >= MINI_LANE_ALL {
                return Some((split(want), lane, rows));
            }
            if rows - 1.0 < DENSE_ROWS_MIN - 0.001 {
                break;
            }
            rows -= 1.0;
        }
        // As many as fit at the least, in the play's proportion.
        let holds = holds(MINI_LANE_ALL, rows_play, true);
        let mut k = want.min(holds[0] + holds[1]);
        while k > ROOM_OPPONENTS {
            let c = split_by_holds(k, holds);
            let lane = lane_for(c, rows_play, true);
            if lane >= MINI_LANE_ALL {
                return Some((c, lane, rows_play));
            }
            k -= 1;
        }
        None
    };
    let (counts, lane, rows, dense) = match dense_plan() {
        Some((counts, lane, rows)) => (counts, lane, rows, true),
        None => {
            // A room's eight or fewer, or the slots of a room of nine.
            let n = n.min(ROOM_OPPONENTS);
            let least = MINI_LANE_MIN;
            let even = split(n);
            let mut counts = even;
            let mut lane = lane_for(counts, rows_play, false);
            if lane < least {
                // Another split, where one side has the room the other
                // lacks: the nearest to even that fits best.
                let mut lefts: Vec<usize> = (0..=n).collect();
                lefts.sort_by_key(|l| l.abs_diff(even[0]));
                for left in lefts {
                    let c = [left, n - left];
                    let l = lane_for(c, rows_play, false);
                    if l > lane {
                        (counts, lane) = (c, l);
                    }
                }
            }
            if lane < least {
                // As many as fit at the least lane; the rest take turns.
                let holds = holds(least, rows_play, false);
                let shown = n.min(holds[0] + holds[1]);
                if shown == 0 {
                    return None;
                }
                counts = split_by_holds(shown, holds);
                lane = lane_for(counts, rows_play, false).max(least);
            }
            (counts, lane, rows_play, false)
        }
    };
    let shown = counts[0] + counts[1];
    let (sides, under, reserved) = sides(counts, dense);
    // Of the paired rooms both sides fit in, the fewest columns, then
    // the rooms nearest the field, lined up from the top first.
    let mut chosen: Option<([Option<Grid>; 2], Level)> = None;
    let mut rank = (usize::MAX, f32::MAX, Level::Bottom);
    for (p, level) in paired(&sides, counts) {
        let g: [Option<Grid>; 2] = [0, 1].map(|s| {
            (counts[s] > 0)
                .then(|| p[s].grid(counts[s], lane, rows))
                .flatten()
        });
        if g.iter().zip(&counts).any(|(g, &k)| k > 0 && g.is_none()) {
            continue;
        }
        let cols = g.iter().flatten().map(|g| g.cols).max().unwrap_or(0);
        let near: f32 = g
            .iter()
            .enumerate()
            .filter_map(|(s, g)| g.map(|g| if s == 0 { -g.region[2] } else { g.region[0] }))
            .sum();
        let this = (cols, near, level);
        if chosen.is_none() || this.partial_cmp(&rank) == Some(std::cmp::Ordering::Less) {
            rank = this;
            chosen = Some((g, level));
        }
    }
    let (grids, level) = chosen?;
    // One size for all.
    let wide = slot_lanes(span);
    let top = label(lane, dense, wide);
    let (sw, sh) = (wide * lane, top + rows * lane);
    let px = |v: f32| v * ratio;
    // Both sides' rows level: one gap between rows (the smaller of the
    // two sides'), the blocks from one top (or to one bottom) in the
    // middle of where every side's block fits in its room.
    let row_gap = grids.iter().flatten().map(|g| g.gap).fold(f32::MAX, f32::min);
    let block_of = |g: &Grid| g.rows as f32 * sh + (g.rows as f32 - 1.0) * row_gap;
    let tops: Vec<f32> = {
        let placed = grids.iter().flatten();
        match level {
            Level::Top => {
                let lo = placed.clone().map(|g| g.region[1]).fold(f32::MIN, f32::max);
                let hi = placed.map(|g| g.region[3] - block_of(g)).fold(f32::MAX, f32::min);
                let y0 = (lo + hi.max(lo)) / 2.0;
                grids.iter().map(|_| y0).collect()
            }
            Level::Bottom => {
                let lo = placed.clone().map(|g| g.region[1] + block_of(g)).fold(f32::MIN, f32::max);
                let hi = placed.map(|g| g.region[3]).fold(f32::MAX, f32::min);
                let end = (lo.min(hi) + hi) / 2.0;
                grids
                    .iter()
                    .map(|g| g.map_or(0.0, |g| end - block_of(&g)))
                    .collect()
            }
        }
    };
    let mut slots = Vec::with_capacity(shown);
    let mut status = None;
    let mut ladder = None;
    let mut seat = 0;
    for (s, grid) in grids.iter().enumerate() {
        let Some(g) = *grid else {
            continue;
        };
        let k = counts[s];
        let gap = g.gap;
        let used = g.cols as f32 * sw + (g.cols as f32 - 1.0) * gap;
        let block = block_of(&g);
        let y0 = tops[s];
        let [left, _, right, _] = g.region;
        // Against the field's side of its room.
        let x0 = if s == 0 { right - used } else { left };
        // (Under the slots, a room's gap below them.)
        let below = y0 + block + sides[s].gap / 2.0;
        if s == 0 && large {
            // Under the left side's slots, from its far edge to them.
            ladder = Some([px(left), px(below), px(x0 + used - left), px(STATUS)]);
        }
        if s == under && reserved {
            // From the slots' left to the side's far edge.
            let to = if s == 0 { x0 + used } else { right };
            status = Some([px(x0), px(below), px(to - x0), px(STATUS)]);
        }
        for i in 0..k {
            let (row, col) = ((i / g.cols) as f32, (i % g.cols) as f32);
            let at = [x0 + col * (sw + gap), y0 + row * (sh + row_gap)];
            slots.push(slot_at(seat, at, [sw, sh], (lane, span), top, reverse, ratio, s == 0));
            seat += 1;
        }
    }
    // No side wide enough for words: beside the watermark, on its row
    // (over the field's far end, where it already is), else above it.
    let status = status.unwrap_or_else(|| {
        let [_, my0, mx1, my1] = ddi_render::scene::watermark_area(geo).map(|v| v / ratio);
        let (from, to) = (mx1 + 8.0, field[1] - 4.0);
        if to - from >= 80.0 {
            [
                px(from),
                px((my0 + my1 - STATUS) / 2.0),
                px(to - from),
                px(STATUS),
            ]
        } else {
            let from = field[0] + 4.0;
            [
                px(from),
                px(my0 - STATUS - 2.0),
                px((to - from).max(0.0)),
                px(STATUS),
            ]
        }
    });
    Some(Fields {
        slots,
        status,
        rotating: shown < total,
        lane,
        rows,
        range: rows - MINI_RECEPTOR,
        name: name_size(lane, wide),
        stars: stars_at(lane, dense, wide),
        ladder,
        carry: Carry::at(lane, dense),
        dense,
        page: None,
    })
}

/// What a stage's opponents' fields keep clear of, the same for a play
/// and Settings' Battle pictures: the HUD (none in a spectator's grid,
/// which has no HUD of the play's own), the top-left corner's controls
/// (`corner`, [`corner_keep`]) and what `extra` adds (a play's touch
/// controls while they show); then, where the stage has attacks, the attack warning's
/// place, shown or not (the slots never move; none in a grid). The list,
/// and how many of it come before the warning's: what a line of who
/// attacks whom keeps clear of besides the band and the miniatures
/// (`crate::attack_links`).
pub fn stage_keep_out(
    geo: &FieldGeometry,
    span: f32,
    grid: bool,
    corner: Option<[f32; 4]>,
    extra: impl FnOnce(&mut Vec<[f32; 4]>),
    attacks: bool,
) -> (Vec<[f32; 4]>, usize) {
    let mut keep_out = if grid { Vec::new() } else { hud_keep_out(geo, span) };
    if let Some(c) = corner {
        keep_out.push(c);
    }
    extra(&mut keep_out);
    let line_keep = keep_out.len();
    if attacks && !grid {
        keep_out.push(crate::battle_cue::place(geo, span));
    }
    (keep_out, line_keep)
}

/// The top-left corner's controls' place to keep clear of (round PC):
/// `corner`'s, else the quit button's (`quit`: its middle and radius),
/// shown or not.
pub fn corner_keep(corner: Option<&crate::play_corner::Corner>, quit: impl FnOnce() -> [f32; 3]) -> [f32; 4] {
    match corner {
        Some(c) => c.keep_out(),
        None => {
            let [x, y, r] = quit();
            [x - r, y - r, x + r, y + r]
        }
    }
}

/// What a stage's miniatures keep clear of of the play's HUD
/// (`ddi_render::scene::hud_areas`, target pixels): its life gauge and
/// its score, not its watermark (round PC: quiet as it is, it shows over
/// a miniature that ends up behind it, `ddi_render`'s HUD drawn after
/// them), so that the left side's bottom is no higher than the right
/// side's, where the status line is ([`paired`]).
pub fn hud_keep_out(geo: &FieldGeometry, span: f32) -> Vec<[f32; 4]> {
    let mark = ddi_render::scene::watermark_area(geo);
    let mut areas = ddi_render::scene::hud_areas(geo, span);
    areas.retain(|a| *a != mark);
    areas
}

/// The rooms `whole` (`[left, top, right, bottom]`, logical pixels, on a
/// screen `h` tall) has for slots clear of `keep`: what is on it, each
/// avoided either by height (the room ends above or below it) or by
/// width (beside it).
fn rooms(whole: Region, keep: &[[f32; 4]], h: f32) -> Vec<Region> {
    let on: Vec<[f32; 4]> = keep
        .iter()
        .copied()
        .filter(|k| k[0] < whole[2] && k[2] > whole[0] && k[1] < h && k[3] > 0.0)
        .take(4)
        .collect();
    let mut regions: Vec<Region> = Vec::new();
    for mut choice in 0..3_u32.pow(on.len() as u32) {
        let mut r = whole;
        for k in &on {
            match choice % 3 {
                // By height: above what is at the bottom, below what
                // is at the top.
                0 if (k[1] + k[3]) / 2.0 < h / 2.0 => r[1] = r[1].max(k[3] + CLEAR),
                0 => r[3] = r[3].min(k[1] - CLEAR),
                // By width: to its left, or to its right.
                1 => r[2] = r[2].min(k[0] - CLEAR),
                _ => r[0] = r[0].max(k[2] + CLEAR),
            }
            choice /= 3;
        }
        if r[2] > r[0] && r[3] > r[1] && !regions.contains(&r) {
            regions.push(r);
        }
    }
    regions
}

/// PROVISIONAL (`watch-v0`, plan `multiplayer-prototype-progress`,
/// "Watching a stage"): a watched stage's grid, where nobody's field is
/// the large one ([`arrange_grid`]).
///
/// A field of the grid is at most this share of the lane the play's own
/// field would have on the screen: all of it, a field as a player's own.
/// The cap that keeps a player's miniatures at half their own lane
/// ([`MINI_LANE_SHARE`]) is for miniatures beside a field of one's own;
/// where there is none it does not apply.
pub const GRID_LANE_SHARE: f32 = 1.0;
/// Of the ways to lay the fields out, the one with the largest lane; one
/// with more rows whose lane is at least this share of it is preferred
/// (it fills the screen: eight are four by two, not eight in a row).
pub const GRID_FILL: f32 = 0.9;
/// Between the grid's fields, a share of the screen's width within these
/// bounds; and beside each field, on its right, the room its attack
/// warning takes (`crate::battle_cue::place`: a lane, less a little), in
/// lanes, kept whether a warning shows or not (the fields never move).
const GRID_GAP: (f32, f32, f32) = (0.012, 6.0, 20.0);
const GRID_CUE: f32 = 1.0;
/// The least lane a grid's field has: under it the grid shows nothing
/// (a window far too small).
const GRID_LANE_MIN: f32 = 4.0;

/// Places `n` competitors' fields over the whole screen (a watched
/// stage's grid: no field of the watcher's own, so no side space), on
/// the screen of the play's field `geo` (its size, its proportion and
/// its lane are what the fields follow) at `ratio` target pixels a
/// logical one, clear of `keep_out` (the quit button's place). Rows of
/// fields of one size, each a field in the play's proportion
/// ([`rows_for`]) with its name line above it and the room of its attack
/// warning on its right, as large as the screen allows up to
/// [`GRID_LANE_SHARE`] of the play's own lane, in the layout that gives
/// the largest lane ([`GRID_FILL`]: two side by side nearly the screen's
/// height, eight four by two), the block in the screen's middle, a short
/// last row in its own middle, and the status line under the block.
///
/// Past a room of nine's eight (`grid-all-v1`, the feedback round I),
/// as a player's view shows its opponents ([`arrange_up_to`]): every
/// field where all of them fit at [`MINI_LANE_ALL`] (on fields cut
/// shorter, down to [`DENSE_ROWS_MIN`] lanes, where only that lets them),
/// with the gaps shrinking past two columns and carrying what reads at
/// their lane ([`Carry`]); where they do not (a phone), pages of as many
/// as fit at it ([`Fields::page`], in the room's order, never fewer than
/// a room's eight), the ladder's strip beside the status line. `most`
/// at [`ROOM_OPPONENTS`] (Options' "Up to eight") keeps a watcher to
/// pages of a room's eight at a room's sizes. `None` where not even one
/// fits.
pub fn arrange_grid(
    n: usize,
    most: usize,
    geo: &FieldGeometry,
    span: f32,
    reverse: bool,
    ratio: f32,
    keep_out: &[[f32; 4]],
) -> Option<Fields> {
    if n == 0 || ratio <= 0.0 {
        return None;
    }
    let total = n;
    let (w, h) = (geo.width / ratio, geo.height / ratio);
    let keep = logical(keep_out, ratio);
    let edge = part(EDGE, w);
    let base_gap = part(GRID_GAP, w);
    let whole_room = [edge, edge, w - edge, h - edge - STATUS - 4.0];
    let rows_play = rows_for(geo);
    let cap = geo.arrow / ratio * GRID_LANE_SHARE;
    let whole = |lane: f32| (lane * ratio).floor() / ratio;
    // A slot with its warning's room, in lanes.
    let slot = slot_lanes(span);
    let wide = slot + GRID_CUE;
    // Between `cols` columns: a large field's gap shrinking past two.
    let gap_for = |cols: usize, dense: bool| {
        if dense {
            (base_gap * 2.0 / cols.max(1) as f32).clamp(DENSE_GAP.min(base_gap), base_gap)
        } else {
            base_gap
        }
    };
    // The best layout of `k` fields `rows` lanes tall: its lane, its room
    // and its columns.
    let rooms_all = rooms(whole_room, &keep, h);
    let best = |k: usize, rows: f32, dense: bool| -> Option<(f32, Region, usize)> {
        let mut ways: Vec<(f32, Region, usize)> = Vec::new();
        for &room in &rooms_all {
            let (rw, rh) = (room[2] - room[0], room[3] - room[1]);
            for cols in 1..=k {
                let lines = k.div_ceil(cols);
                let gap = gap_for(cols, dense);
                let by_width = (rw - (cols as f32 - 1.0) * gap) / (cols as f32 * wide);
                let cell = (rh - (lines as f32 - 1.0) * gap) / lines as f32;
                let lane = whole(lane_for_height(by_width.min(cap), cell, rows, dense, slot));
                if lane > 0.0 {
                    ways.push((lane, room, cols));
                }
            }
        }
        let most = ways.iter().map(|w| w.0).fold(0.0, f32::max);
        // The fewest columns (the most rows) among those nearly as large.
        ways.into_iter()
            .filter(|w| w.0 >= most * GRID_FILL)
            .min_by(|a, b| a.2.cmp(&b.2).then(b.0.total_cmp(&a.0)))
    };
    // How many a page shows (all of them: no pages), whether they are a
    // large field's, their fields' height and their layout.
    let large = total > ROOM_OPPONENTS && most > ROOM_OPPONENTS;
    // A room's eight or fewer, or pages of a room's eight (Options' "Up to
    // eight"); as many as fit at the least, the rest taking turns (a
    // window far too small; a large field's too, review finding
    // shell-render-7).
    let small = || {
        let page = total.min(ROOM_OPPONENTS);
        let mut shown = page;
        let mut way = best(shown, rows_play, false);
        while shown > 1 && way.is_none_or(|w| w.0 < GRID_LANE_MIN) {
            shown -= 1;
            way = best(shown, rows_play, false);
        }
        way.map(|way| (shown, false, rows_play, way))
    };
    let plan = if large {
        // Every one, in the play's proportion, else on fields cut
        // shorter, a lane at a time, down to [`DENSE_ROWS_MIN`].
        let mut rows = rows_play;
        let mut all = None;
        loop {
            if let Some(way) = best(total, rows, true).filter(|w| w.0 >= MINI_LANE_ALL) {
                all = Some((total, true, rows, way));
                break;
            }
            if rows - 1.0 < DENSE_ROWS_MIN - 0.001 {
                break;
            }
            rows -= 1.0;
        }
        all.or_else(|| {
            // Pages of as many as fit at the least (never fewer than a
            // room's eight), in the play's proportion: the most `k`
            // whose layout is at it, found by halving (more fields are
            // never larger).
            let fits = |k: usize| best(k, rows_play, true).is_some_and(|w| w.0 >= MINI_LANE_ALL);
            let (mut lo, mut hi) = (ROOM_OPPONENTS, total - 1);
            if !fits(lo) {
                hi = lo;
            }
            while lo < hi {
                let mid = (lo + hi).div_ceil(2);
                if fits(mid) {
                    lo = mid;
                } else {
                    hi = mid - 1;
                }
            }
            best(lo, rows_play, true).map(|way| (lo, true, rows_play, way))
        })
        .filter(|p| p.3.0 >= GRID_LANE_MIN)
        .or_else(small)
    } else {
        small()
    };
    let (shown, dense, rows, (lane, room, cols)) = plan?;
    if lane < GRID_LANE_MIN {
        return None;
    }
    let paged = shown < total && (large || total > ROOM_OPPONENTS);
    let gap = gap_for(cols, dense);
    let lines = shown.div_ceil(cols);
    let top = label(lane, dense, slot);
    let (sw, sh) = (slot * lane, top + rows * lane);
    let cue = GRID_CUE * lane;
    let px = |v: f32| v * ratio;
    let block = lines as f32 * sh + (lines as f32 - 1.0) * gap;
    let line_width = |m: usize| m as f32 * (sw + cue) + (m as f32 - 1.0) * gap;
    let y0 = room[1] + ((room[3] - room[1] - block) / 2.0).max(0.0);
    // Each row on the screen's own middle where its room has it there (a
    // room narrowed by the quit button's place only moves a row that
    // would reach it).
    let row_left = |m: usize| {
        let lw = line_width(m);
        (w / 2.0 - lw / 2.0).clamp(room[0], (room[2] - lw).max(room[0]))
    };
    let mut slots = Vec::with_capacity(shown);
    for i in 0..shown {
        let (line, col) = (i / cols, i % cols);
        // A short last row in its own middle.
        let in_line = if line + 1 == lines {
            shown - line * cols
        } else {
            cols
        };
        let x = row_left(in_line) + col as f32 * (sw + cue + gap);
        let y = y0 + line as f32 * (sh + gap);
        slots.push(slot_at(i, [x, y], [sw, sh], (lane, span), top, reverse, ratio, false));
    }
    let used = line_width(cols.min(shown)).max(320.0_f32.min(room[2] - room[0]));
    let sx = (w / 2.0 - used / 2.0).clamp(room[0], (room[2] - used).max(room[0]));
    let sy = px(y0 + block + 4.0);
    let (status, ladder) = if paged {
        let half = used / 2.0;
        (
            [px(sx), sy, px(half - 8.0), px(STATUS)],
            Some([px(sx + half), sy, px(half), px(STATUS)]),
        )
    } else {
        ([px(sx), sy, px(used), px(STATUS)], None)
    };
    Some(Fields {
        slots,
        status,
        rotating: shown < total && !paged,
        lane,
        rows,
        range: rows - MINI_RECEPTOR,
        name: name_size(lane, slot),
        stars: stars_at(lane, dense, slot),
        ladder,
        carry: Carry::at(lane, dense),
        dense,
        page: paged.then_some(shown),
    })
}

/// The place of the field a watcher follows, shown large as a player's
/// own is: the play's field `geo` (`span` lanes wide) as a slot for
/// `seat`, its band the field's from the screen's top to its bottom, so
/// that what a miniature has over its field (its lanes a shock locked,
/// its judgments' glow, Out) is drawn on it the same way.
pub fn large_slot(seat: usize, geo: &FieldGeometry, span: f32) -> Slot {
    let [_, band] = ddi_render::scene::filter_band(geo, span);
    let panel = ddi_render::scene::band_box(geo, span);
    Slot {
        seat,
        rect: [panel[0], 0.0, band, geo.height],
        field: *geo,
        panel,
        left: false,
        dim: 0.0,
    }
}

/// How the opponents take turns in too few slots ([`rotate`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rotation {
    /// Seconds each turn lasts.
    pub every: f32,
    /// Seconds a change takes, the slots darkening to it and back (none
    /// under reduced motion).
    pub fade: f32,
}

/// PROVISIONAL (plan `multiplayer-prototype-progress`, M7c):
/// a calm turn of eight seconds, the change darkening for 0.4 s.
pub const ROTATION_V0: Rotation = Rotation {
    every: 8.0,
    fade: 0.4,
};

/// Which seats the slots of `fields` show at song second `time`, of `n`
/// opponents, by `policy`: every seat in its own slot where all fit (they
/// never move); else the seats in `pinned` (the opponents the play must
/// keep in view: later, who attacks the player and whom the player
/// attacks) in the first slots for as long as they are pinned, and the
/// others taking turns in the rest, a turn every `policy.every` seconds:
/// each of those slots goes round its own seats (the `k`-th free slot
/// showing the `k`-th, then the `k + free`-th, and so on), so an opponent
/// always shows in the same place and a slot with one seat never changes.
/// A slot whose seat changes darkens through the change (`Slot::dim`),
/// at once under `reduced` motion.
pub fn rotate(
    fields: &mut Fields,
    n: usize,
    pinned: &[usize],
    time: f64,
    policy: Rotation,
    reduced: bool,
) {
    let slots = fields.slots.len();
    if !fields.rotating || slots == 0 {
        for (i, s) in fields.slots.iter_mut().enumerate() {
            s.seat = i;
            s.dim = 0.0;
        }
        return;
    }
    let kept = pins(pinned, n, slots);
    let others: Vec<usize> = (0..n).filter(|s| !kept.contains(s)).collect();
    let free = slots - kept.len();
    let every = f64::from(policy.every.max(0.1));
    let time = time.max(0.0);
    let turn = (time / every).floor() as usize;
    // Darkening around each change (none before the first).
    let since = time - turn as f64 * every;
    let near = if turn == 0 {
        every - since
    } else {
        since.min(every - since)
    };
    let half = f64::from(policy.fade) / 2.0;
    let dim = if reduced || half <= 0.0 {
        0.0
    } else {
        (1.0 - near / half).clamp(0.0, 1.0) as f32
    };
    for (i, s) in fields.slots.iter_mut().enumerate() {
        if i < kept.len() {
            s.seat = kept[i];
            s.dim = 0.0;
            continue;
        }
        // Its own seats: every `free`-th from its place.
        let k = i - kept.len();
        let own = others.len().saturating_sub(k).div_ceil(free.max(1)).max(1);
        s.seat = others
            .get(k + free * (turn % own))
            .or(others.get(k))
            .copied()
            .unwrap_or(0);
        s.dim = if own > 1 { dim } else { 0.0 };
    }
}

/// What chooses the seats a frame's miniatures show ([`choose`]).
#[derive(Clone, Copy, Debug)]
pub struct Choosing<'a> {
    /// The seats shown as miniatures, in their order: every competitor's
    /// but the one followed (whose field is the large one), then the
    /// player's own where they follow someone. The slots were arranged
    /// for as many.
    pub shown: &'a [usize],
    /// A spectator's grid over the whole screen, and its page (from 0).
    pub grid: bool,
    pub page: usize,
    /// The seats the stage keeps in view
    /// (`ddi_session::battle::Battle::kept_seats`).
    pub pinned: &'a [usize],
    /// The song second, and whether motion is reduced.
    pub time: f64,
    pub reduced: bool,
}

/// The seats `fields`' slots show this frame, among `choosing.shown`: a
/// spectator's grid past a page, the page's in the room's order; a large field
/// shown whole, each in its own place; a large field that does not fit,
/// those that matter to the player now (`rivals`, kept from frame to
/// frame); else in turns ([`rotate`]), those the stage keeps in view
/// staying. `standings` are those shown but the player's own, and whom
/// the slots gather around ([`crate::rivals::Standing`]), asked only where
/// a choice reads them. The ladder for the whole field, where one shows,
/// and a paged grid's page and pages.
pub fn choose(
    fields: &mut Fields,
    choosing: &Choosing<'_>,
    rivals: &mut crate::rivals::Rivals,
    standings: impl FnOnce() -> (
        Vec<crate::rivals::Standing>,
        Option<crate::rivals::Standing>,
    ),
) -> (Option<crate::rivals::Ladder>, Option<(usize, usize)>) {
    use crate::rivals::{Ladder, RIVALS_V0};
    let c = choosing;
    let n = c.shown.len();
    // The pinned seats as positions among those shown.
    let pinned: Vec<usize> = c
        .pinned
        .iter()
        .filter_map(|p| c.shown.iter().position(|s| s == p))
        .collect();
    let chosen = if let Some(page_size) = fields.page.filter(|_| c.grid) {
        // A spectator's grid past a page: the page's fields in the room's
        // order, the ladder for the whole field. Never by standing: life
        // and scores move with every judgment, and a page ranked by them
        // swapped its fields between places from frame to frame (the
        // flicker of the feedback round I, `grid-pages-v1`).
        let (standings, _) = standings();
        let pages = n.div_ceil(page_size.max(1)).max(1);
        let page = c.page % pages;
        let from = page * page_size;
        for (i, slot) in fields.slots.iter_mut().enumerate() {
            slot.seat = if from + i < n { from + i } else { usize::MAX };
            slot.dim = 0.0;
        }
        (
            Some(Ladder::of(&standings, None)),
            Some((page, pages)),
        )
    } else if n > ROOM_OPPONENTS && !c.grid && !fields.rotating {
        // A large field shown whole (the feedback round E1): each in its
        // own place for the stage, the ladder's words for the whole
        // field (the fields are its strip).
        let (standings, me) = standings();
        (fields.ladder.is_some().then(|| Ladder::of(&standings, me)), None)
    } else if n > ROOM_OPPONENTS && !c.grid {
        // A large field: those that matter to the player now in the
        // slots (around the competitor followed, for a spectator), the
        // ladder for the whole field.
        let (standings, me) = standings();
        rivals.follow(c.shown);
        rivals.update(fields.slots.len(), &standings, me, &pinned, c.time, RIVALS_V0);
        rivals.apply(fields, c.time, RIVALS_V0, c.reduced);
        (fields.ladder.is_some().then(|| Ladder::of(&standings, me)), None)
    } else {
        // Too few slots: the opponents take turns in them, those the
        // stage keeps in view staying.
        rotate(fields, n, &pinned, c.time, ROTATION_V0, c.reduced);
        (None, None)
    };
    // Positions to seats, in one place.
    for slot in &mut fields.slots {
        slot.seat = c.shown.get(slot.seat).copied().unwrap_or(usize::MAX);
    }
    chosen
}

/// The seats of `pinned` that are among `n` opponents, each once, as
/// many as `slots` hold, in their order.
pub(crate) fn pins(pinned: &[usize], n: usize, slots: usize) -> Vec<usize> {
    let mut kept: Vec<usize> = Vec::new();
    for &p in pinned {
        if p < n && !kept.contains(&p) && kept.len() < slots {
            kept.push(p);
        }
    }
    kept
}

/// The ladder's colors: everyone's life as a mark, the player's own in
/// the color "Stage won" has, those out a faint stub.
const LADDER_MARK: [f32; 4] = [0.62, 0.86, 0.78, 0.85];
const LADDER_OUT: [f32; 4] = [0.80, 0.80, 0.86, 0.30];
const LADDER_ME: [f32; 4] = WON;
/// Its strip's height and its marks' widths, logical pixels.
const LADDER_STRIP: f32 = 7.0;
const LADDER_MARK_MOST: f32 = 4.0;

/// A large field's ladder in `place` (`[x, y, width, height]`, the
/// target's pixels): its words ("17 of 73 · 41 still in") at the left,
/// then a thin strip of everyone's life as marks, best first, the
/// player's own highlighted, so the whole field is felt without a field
/// for everyone.
pub fn draw_ladder(
    list: &mut DrawList,
    words: &str,
    ladder: &crate::rivals::Ladder,
    place: [f32; 4],
    strip: bool,
    ratio: f32,
    measure: &mut dyn TextMeasure,
) {
    let [x, y, w, h] = place;
    let mut st = TextStyle::new(ddi_l10n::font_stack(FACE), 12.0 * ratio);
    st.weight = 600;
    let (t, m) = fitted(measure, words, &st, if strip { w * 0.6 } else { w });
    let advance = m.advance;
    list.text(t, &st, x, y + (h - 12.0 * 1.2 * ratio) / 2.0, MUTED);
    if !strip {
        return;
    }
    let from = x + advance + 8.0 * ratio;
    let room = (x + w - from).max(0.0);
    let n = ladder.marks.len().max(1) as f32;
    let step = (room / n).min(LADDER_MARK_MOST * ratio);
    if step < 0.5 * ratio {
        return;
    }
    let strip = LADDER_STRIP * ratio;
    let bottom = y + (h + strip) / 2.0;
    for (k, &(life, out, me)) in ladder.marks.iter().enumerate() {
        let tall = if out {
            1.5 * ratio
        } else {
            (life.clamp(0.0, 1.0) * strip).max(1.5 * ratio)
        };
        let color = if me {
            LADDER_ME
        } else if out {
            LADDER_OUT
        } else {
            LADDER_MARK
        };
        let mx = from + k as f32 * step;
        let mw = (step - 1.0 * ratio).max(0.75 * ratio);
        // The player's own reaches over the strip, so it is found at once.
        let (top, tall) = if me {
            (bottom - strip - 2.0 * ratio, strip + 4.0 * ratio)
        } else {
            (bottom - tall, tall)
        };
        list.rect([mx, top, mx + mw, top + tall], color);
    }
}

/// `s` cut to `room` pixels, an ellipsis at its end, and its metrics: as
/// the actor's text with an ellipsis is cut (`ddi_actor::Text::measure`),
/// the longest start that fits with "…", by halves, cut between
/// graphemes (an accent stays on its letter, an emoji whole), the spaces
/// before the ellipsis left out; "…" alone where no start fits.
fn fitted(
    measure: &mut dyn TextMeasure,
    s: &str,
    style: &TextStyle,
    room: f32,
) -> (String, RunMetrics) {
    let m = measure.measure(s, style);
    if m.advance <= room {
        return (s.to_string(), m);
    }
    let ends: Vec<usize> = unicode_segmentation::UnicodeSegmentation::grapheme_indices(s, true)
        .map(|(i, _)| i)
        .skip(1)
        .collect();
    let (mut lo, mut hi) = (0usize, ends.len());
    let mut best: Option<(String, RunMetrics)> = None;
    while lo < hi {
        let mid = (lo + hi) / 2;
        let cut = format!("{}…", s[..ends[mid]].trim_end());
        let mm = measure.measure(&cut, style);
        if mm.advance <= room {
            best = Some((cut, mm));
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    best.unwrap_or_else(|| {
        let cut = "…".to_string();
        let mm = measure.measure(&cut, style);
        (cut, mm)
    })
}

/// What [`draw_fields`] adds to [`Shown`]: each miniature's judgments
/// to flash on its receptors, where the play's noteskin does not draw
/// their hit effects (empty where it does), a slot's lanes'
/// `(judgment, seconds since)`.
pub type Flashes = LaneValues<Option<(ddi_engine::rules::Judgement, f32)>>;

/// Each lane's locks of a frame's miniatures: how far into its lock, as
/// [`ddi_session::battle::feed::FieldFeed::locks`].
pub type Locks = LaneValues<Option<f32>>;

/// A value a lane for each of a frame's miniatures in their order (a
/// row a field), flat, so that its room is kept from frame to frame.
#[derive(Clone, Debug, PartialEq)]
pub struct LaneValues<T> {
    /// Where each row starts in `values`.
    starts: Vec<usize>,
    values: Vec<T>,
}

impl<T> Default for LaneValues<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> LaneValues<T> {
    /// No rows.
    pub const fn new() -> Self {
        LaneValues {
            starts: Vec::new(),
            values: Vec::new(),
        }
    }

    /// No rows, the room kept.
    pub fn clear(&mut self) {
        self.starts.clear();
        self.values.clear();
    }

    /// Row `i` (none past the last).
    pub fn row(&self, i: usize) -> &[T] {
        let Some(&start) = self.starts.get(i) else {
            return &[];
        };
        let end = self.starts.get(i + 1).copied().unwrap_or(self.values.len());
        &self.values[start..end]
    }
}

impl<T: Clone> LaneValues<T> {
    /// A row of `lanes` values `fill` after the others, to set.
    pub fn push(&mut self, lanes: usize, fill: T) -> &mut [T] {
        let start = self.values.len();
        self.starts.push(start);
        self.values.resize(start + lanes, fill);
        &mut self.values[start..]
    }
}

impl<T> FromIterator<Vec<T>> for LaneValues<T> {
    fn from_iter<I: IntoIterator<Item = Vec<T>>>(rows: I) -> Self {
        let mut out = LaneValues::new();
        for row in rows {
            out.starts.push(out.values.len());
            out.values.extend(row);
        }
        out
    }
}

/// What [`draw_fields`] keeps from frame to frame, by seat: each name
/// as cut to its room and each score as worded, made again only when
/// what they come from changes (a name never does during a stage; a
/// score a few times a second).
#[derive(Clone, Debug, Default)]
pub struct Memo {
    names: Vec<Option<NameCut>>,
    scores: Vec<Option<ScoreWords>>,
}

#[derive(Clone, Debug)]
struct NameCut {
    name: std::rc::Rc<str>,
    room: f32,
    size: f32,
    cut: std::sync::Arc<str>,
}

#[derive(Clone, Debug)]
struct ScoreWords {
    shown: ScoreShown,
    sum: Option<i64>,
    score: f64,
    text: std::sync::Arc<str>,
}

/// `memo`'s place for `seat`, made where it has none yet.
fn memo_at<T>(memo: &mut Vec<Option<T>>, seat: usize) -> &mut Option<T> {
    if memo.len() <= seat {
        memo.resize_with(seat + 1, || None);
    }
    &mut memo[seat]
}

impl Memo {
    /// `o`'s name cut to `room` pixels in `style`.
    fn name(
        &mut self,
        seat: usize,
        o: &OpponentView,
        style: &TextStyle,
        room: f32,
        measure: &mut dyn TextMeasure,
    ) -> std::sync::Arc<str> {
        let at = memo_at(&mut self.names, seat);
        match at {
            Some(c) if c.name == o.name && c.room == room && c.size == style.size() => {}
            _ => {
                *at = Some(NameCut {
                    name: o.name.clone(),
                    room,
                    size: style.size(),
                    cut: fitted(measure, &o.name, style, room).0.into(),
                });
            }
        }
        at.as_ref().map_or_else(|| "".into(), |c| c.cut.clone())
    }

    /// `o`'s score as `shown` says it ([`ScoreShown::text`]).
    fn score(&mut self, seat: usize, o: &OpponentView, shown: ScoreShown) -> std::sync::Arc<str> {
        let at = memo_at(&mut self.scores, seat);
        match at {
            Some(w)
                if w.shown == shown && w.sum == o.sum && w.score.to_bits() == o.score.to_bits() => {}
            _ => {
                *at = Some(ScoreWords {
                    shown,
                    sum: o.sum,
                    score: o.score,
                    text: shown.text(o).into(),
                });
            }
        }
        at.as_ref().map_or_else(|| "".into(), |w| w.text.clone())
    }
}

/// Draws what the miniatures in `fields` show around and over their
/// fields (drawn by the renderer before this, their life gauges and
/// combos by the play's HUD): each one's name and level above its field,
/// the flashes of its judgments where the skin does not draw them
/// (`flashes`, in `0..`[`FLASH`] seconds), its Out, a slot darkening as
/// its seat changes; in the status line, "Stage won" and a battle's moment
/// no line said. Whether a moment's cue was drawn. Names and scores are
/// kept in `memo` from frame to frame.
#[allow(clippy::too_many_arguments)]
pub fn draw_fields(
    list: &mut DrawList,
    shown: &Shown,
    fields: &Fields,
    flashes: &Flashes,
    locks: &Locks,
    ratio: f32,
    measure: &mut dyn TextMeasure,
    memo: &mut Memo,
) -> bool {
    let face: std::sync::Arc<str> = ddi_l10n::font_stack(FACE).into();
    let style = |size: f32, weight: u16| {
        let mut s = TextStyle::new(face.clone(), size * ratio);
        s.weight = weight;
        s
    };
    // The status line: "Stage won", then the moment, at its left.
    let [sx, sy, sw, _] = fields.status;
    let mut x = sx;
    if let Some(label) = &shown.label {
        let st = style(14.0, 600);
        let (t, m) = fitted(measure, label, &st, sw);
        x += m.advance;
        list.text(t, &st, sx, sy, MUTED);
        // How to follow another: the key's cap, as the attack policy's
        // after its label, and what it does.
        if let Some((key, word)) = &shown.label_key {
            let st = style(12.0, 500);
            let word_w = measure.measure(word, &st).advance;
            let limit = sx + sw - 5.0 * ratio - word_w;
            if let Some(end) =
                crate::battle_cue::policy_cap(list, key, x, sy + ratio, ratio, limit, measure)
            {
                let quiet = [MUTED[0], MUTED[1], MUTED[2], MUTED[3] * 0.6];
                list.text(word.as_str(), &st, end + 5.0 * ratio, sy + ratio, quiet);
                x = end + 5.0 * ratio + word_w;
            }
        }
        // A touch screen's way to follow someone, as quiet, where it fits.
        if let Some(note) = &shown.label_note {
            let st = style(12.0, 500);
            let at = x + 10.0 * ratio;
            if at + measure.measure(note, &st).advance <= sx + sw {
                let quiet = [MUTED[0], MUTED[1], MUTED[2], MUTED[3] * 0.6];
                list.text(note.as_str(), &st, at, sy + ratio, quiet);
                x = at + measure.measure(note, &st).advance;
            }
        }
        x += 12.0 * ratio;
    }
    if let Some(won) = &shown.won {
        let st = style(14.0, 700);
        let (t, m) = fitted(measure, won, &st, (sx + sw - x).max(0.0));
        let at = x;
        x += m.advance + 12.0 * ratio;
        list.text(t, &st, at, sy, WON);
    }
    let cue = shown.cue.as_ref().filter(|(_, a)| *a > 0.0);
    if let Some((cue, alpha)) = cue {
        let st = style(14.0, 600);
        let (t, _) = fitted(measure, cue, &st, (sx + sw - x).max(0.0));
        let mut c = TEXT;
        c[3] *= alpha.clamp(0.0, 1.0);
        list.text(t, &st, x, sy, c);
    }
    if let (Some((words, ladder)), Some(place)) = (&shown.ladder, fields.ladder) {
        // Everyone shown: the fields are the strip; the words alone.
        draw_ladder(list, words, ladder, place, fields.rotating, ratio, measure);
    }
    // Every name line's size and style, and the score's (a long score
    // on a narrow field shrinks its own).
    let size = fields.name;
    let name_style = style(size, 600);
    let score_size = (size * SCORE_SIZE.0).clamp(SCORE_SIZE.1, SCORE_SIZE.2);
    let score_style = style(score_size, 600);
    for (i, slot) in fields.slots.iter().enumerate() {
        let Some(o) = shown.opponents.get(slot.seat) else {
            continue;
        };
        let [x, y, w, h] = slot.rect;
        let dim = if o.out {
            0.55
        } else if o.failed {
            // Failed and playing on: dimmed less than out, still read.
            0.75
        } else if shown.stale.contains(&slot.seat) {
            0.7
        } else {
            1.0
        };
        let fade = |c: [f32; 4]| [c[0], c[1], c[2], c[3] * dim];
        // Its name, cut to its room, and its level's stars: at the name
        // line's end where the slot is wide, on a short line of their own
        // under it where it is not, left out at the very smallest (a CPU's
        // level; a person has none). Out shows on the field.
        let large = shown.large == Some(i);
        let stars = o
            .level
            .filter(|_| !large)
            .map(|level| (level, fields.stars));
        let room = match stars {
            Some((level, Stars::Beside(tall))) => {
                let sw = ddi_ui::stars::width(tall * ratio);
                // On the name line's middle (a line is 1.2 of its size).
                draw_stars(
                    list,
                    level,
                    [x + w - sw, y + size * 0.6 * ratio],
                    tall * ratio,
                    dim,
                );
                w - sw - 6.0 * ratio
            }
            Some((level, Stars::Under(tall))) => {
                let top = y + (size * 1.2 + STARS_UNDER_GAP) * ratio;
                draw_stars(
                    list,
                    level,
                    [x, top + tall * ratio / 2.0],
                    tall * ratio,
                    dim,
                );
                w
            }
            _ => w,
        };
        if !large && fields.carry.name {
            let name = memo.name(slot.seat, o, &name_style, room.max(0.0), measure);
            list.text(name, &name_style, x, y, fade(TEXT));
        } else if !large && shown.named.contains(&slot.seat) {
            named(list, &o.name, slot, &name_style, ratio, measure);
        }
        let geo = &slot.field;
        // Its lanes a shock locked (DDI): the lane darkened to its end,
        // its receptor's place tinted, for the lock's time.
        for (lane, lock) in locks.row(i).iter().enumerate() {
            if lock.is_none() || o.out {
                continue;
            }
            let (cx, half) = (geo.lane_x(lane as f32), geo.arrow / 2.0);
            let [_, t, _, b] = slot.panel;
            list.rect([cx - half, t, cx + half, b], LOCK_LANE);
            let cy = geo.receptor_y;
            list.rect([cx - half, cy - half, cx + half, cy + half], LOCK_TINT);
        }
        // Its score, small, under its life gauge's right end.
        if !large && fields.carry.score {
            let s = geo.arrow / 72.0;
            let text = memo.score(slot.seat, o, shown.score);
            let mut tw = measure.measure(&text, &score_style).advance;
            // A long score on a narrow field (a phone's): smaller, so that
            // it stays within its field's four lanes.
            let room = 4.0 * geo.arrow;
            let shrunk = (tw > room && tw > 0.0).then(|| {
                let st = style((score_size * room / tw).max(SCORE_FLOOR), 600);
                tw = measure.measure(&text, &st).advance;
                st
            });
            let st = shrunk.as_ref().unwrap_or(&score_style);
            let [l, t, r, _] = slot.panel;
            let right = (l + r) / 2.0 + 2.0 * geo.arrow;
            list.text(text, st, right - tw, t + SCORE_TOP * s, fade(MUTED));
        }
        // The judgments' flashes where the skin draws no hit effect.
        for (lane, flash) in flashes.row(i).iter().enumerate() {
            let Some((j, age)) = *flash else {
                continue;
            };
            // A stage plays DDI alone (`ddi_room::MatchRules::RULESETS`):
            // its tiers' colors and strengths, as the play's own field.
            let palette = ddi_engine::rules::colors::Palette::Ddi;
            let k = ddi_render::scene::flash_strength(palette, j)
                * (1.0 - age / FLASH).clamp(0.0, 1.0);
            if k <= 0.0 {
                continue;
            }
            // A soft glow round the receptor, in the judgment's color.
            let mut c = ddi_render::scene::tier_color(palette, j);
            c[3] = 0.55 * k;
            let (cx, cy) = (geo.lane_x(lane as f32), geo.receptor_y);
            let r = geo.arrow * 0.55;
            let mut q = Quad::plain([cx - r, cy - r, cx + r, cy + r], c);
            // In the rectangle's units: the target's pixels.
            q.shape = Shape {
                radius: [r; 2],
                soft: [r * 0.5; 2],
                ..Shape::NONE
            };
            q.blend = Blend::Add;
            list.quad(q);
        }
        // Failed and playing on (revision 15): the field dimmed a little,
        // its notes still drawn, "Failed" quietly at its foot.
        if o.failed && !o.out && !shown.failed.is_empty() {
            let [l, t, r, b] = slot.panel;
            list.rect([l, t, r, b], [0.0, 0.0, 0.0, 0.22]);
            let st = style(size.min(12.0), 600);
            let (word, m) = fitted(measure, &shown.failed, &st, r - l);
            let wy = b - size.min(12.0) * 1.6 * ratio;
            list.text(word, &st, (l + r - m.advance) / 2.0, wy.max(t), MUTED);
        }
        // Out: the field dimmed, in place, saying so.
        if o.out {
            let [l, t, r, b] = slot.panel;
            list.rect([l, t, r, b], [0.0, 0.0, 0.0, 0.45]);
            let st = style(size.min(13.0), 600);
            let said = shown
                .own
                .as_ref()
                .filter(|(seat, _)| *seat == slot.seat)
                .map_or(if o.left { &shown.left.0 } else { &shown.out }, |(_, w)| w);
            let (mut word, mut m) = fitted(measure, said, &st, r - l);
            // "Left the stage" cut short: its short form where there is one.
            if o.left && word != *said && !shown.left.1.is_empty() {
                (word, m) = fitted(measure, &shown.left.1, &st, r - l);
            }
            let ww = m.advance;
            let wy = (t + b) / 2.0 - size.min(13.0) * 0.6 * ratio;
            list.text(word, &st, (l + r - ww) / 2.0, wy, MUTED);
        }
        // Its seat changing: the whole slot darkens through the change.
        if slot.dim > 0.0 {
            list.rect([x, y, x + w, y + h], [0.0, 0.0, 0.0, 0.9 * slot.dim]);
        }
    }
    cue.is_some()
}

/// A field too small to carry its name ([`Carry::name`]) that attacks
/// the player or is attacked by them: its name on a dark plate just above
/// its field (below it where the screen has no room above), over the gap
/// and the far end of the field above, centered on its own.
fn named(
    list: &mut DrawList,
    name: &str,
    slot: &Slot,
    style: &TextStyle,
    ratio: f32,
    measure: &mut dyn TextMeasure,
) {
    let [l, t, r, b] = slot.panel;
    let size = style.size();
    let room = (r - l) * NAMED_WIDTH;
    let (text, m) = fitted(measure, name, style, room);
    let tw = m.advance;
    let pad = 2.0 * ratio;
    let tall = size * 1.2;
    let x = ((l + r) / 2.0 - tw / 2.0).max(pad);
    let y = if t - tall - 2.0 * pad >= 0.0 {
        t - tall - pad
    } else {
        b + pad
    };
    let mut plate = Quad::plain(
        [x - pad, y - pad / 2.0, x + tw + pad, y + tall + pad / 2.0],
        NAMED_PLATE,
    );
    plate.shape = Shape {
        radius: [2.0 * ratio; 2],
        ..Shape::NONE
    };
    list.quad(plate);
    list.text(text, style, x, y, TEXT);
}

/// A named field's plate ([`named`]) and how much wider than its field it
/// may be.
const NAMED_PLATE: [f32; 4] = [0.04, 0.03, 0.08, 0.85];
const NAMED_WIDTH: f32 = 2.5;

/// A player's own field after they are out of a stage they go on
/// watching (`watch-v0`): its band, the mark over it (Out, or that they
/// left the stage) and the skip's words, while it can be skipped.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnOut {
    /// The field's band, `[left, top, right, bottom]`, target pixels.
    pub panel: [f32; 4],
    pub mark: String,
    pub skip: Option<String>,
    /// Their own field is in the band, dimmed with the mark; not while
    /// they follow a competitor large there (the skip's plate alone, at
    /// the band's foot: their own field is then a miniature).
    pub dimmed: bool,
    /// How dark the panel is drawn under the mark where `dimmed` (a
    /// player's own field out: [`OUT_VEIL`]; a watched stage whose seat
    /// ended, over everything: [`ENDED_VEIL`]).
    pub veil: f32,
}

/// The darkness over a player's own field out of the stage (a
/// miniature's).
pub const OUT_VEIL: f32 = 0.45;
/// Over a watched stage whose seat ended: its fields stale behind it.
pub const ENDED_VEIL: f32 = 0.82;

impl OwnOut {
    /// Where a tap or a click skips to the results (target pixels): a
    /// plate under the mark, in the band's middle.
    pub fn skip_area(&self, ratio: f32) -> [f32; 4] {
        let [l, t, r, b] = self.panel;
        let cx = (l + r) / 2.0;
        let cy = if self.dimmed {
            (t + b) / 2.0
        } else {
            b - 96.0 * ratio
        };
        let half = ((r - l) / 2.0 - 8.0 * ratio).clamp(40.0 * ratio, 130.0 * ratio);
        [cx - half, cy + 22.0 * ratio, cx + half, cy + 52.0 * ratio]
    }

    /// Its skip's plate at the band's foot (where not `dimmed`) kept
    /// [`CLEAR_GAP`] above `area` (target pixels: the watermark) where
    /// the two would meet side by side, as on a phone, the band's foot
    /// raised so far (round S2b, item 7); elsewhere as it was.
    pub fn clear_of(mut self, area: [f32; 4], ratio: f32) -> OwnOut {
        if self.dimmed {
            return self;
        }
        let [l, _, r, b] = self.skip_area(ratio);
        let [al, at, ar, _] = area;
        let over = b - (at - CLEAR_GAP * ratio);
        if l < ar && al < r && over > 0.0 {
            self.panel[3] -= over;
        }
        self
    }
}

/// The least gap between a skip's plate at the band's foot and the
/// watermark under it, logical pixels ([`OwnOut::clear_of`]).
pub const CLEAR_GAP: f32 = 8.0;

/// Draws a player's own field as out of the stage: dimmed in place, as
/// a miniature's (the same darkness), its mark in its middle and, under
/// it, the skip's words on a quiet plate.
pub fn draw_own_out(list: &mut DrawList, own: &OwnOut, ratio: f32, measure: &mut dyn TextMeasure) {
    let face: std::sync::Arc<str> = ddi_l10n::font_stack(FACE).into();
    let style = |size: f32, weight: u16| {
        let mut s = TextStyle::new(face.clone(), size * ratio);
        s.weight = weight;
        s
    };
    let [l, t, r, b] = own.panel;
    let cx = (l + r) / 2.0;
    if own.dimmed {
        list.rect([l, t, r, b], [0.0, 0.0, 0.0, own.veil]);
        let cy = (t + b) / 2.0;
        let st = style(24.0, 700);
        let (mark, m) = fitted(measure, &own.mark, &st, r - l - 8.0 * ratio);
        let w = m.advance;
        list.text(mark, &st, cx - w / 2.0, cy - 24.0 * ratio, TEXT);
    }
    if let Some(skip) = &own.skip {
        let [pl, pt, pr, pb] = own.skip_area(ratio);
        let mut plate = Quad::plain([pl, pt, pr, pb], [1.0, 1.0, 1.0, 0.08]);
        plate.shape = Shape {
            radius: [6.0 * ratio; 2],
            ..Shape::NONE
        };
        list.quad(plate);
        let st = style(13.0, 600);
        let (text, m) = fitted(measure, skip, &st, pr - pl - 12.0 * ratio);
        let w = m.advance;
        let ty = (pt + pb) / 2.0 - 13.0 * 0.6 * ratio;
        list.text(text, &st, cx - w / 2.0, ty, MUTED);
    }
}

/// Draws `level`'s five stars (`ddi_ui::stars`: gold, silver, empty
/// outlines) `tall` target pixels high, their left edge at `at[0]`, their
/// middle on `at[1]`, in the theme's colors (`ddi_theme::star_colors`) at
/// `alpha`.
pub fn draw_stars(list: &mut DrawList, level: u8, at: [f32; 2], tall: f32, alpha: f32) {
    use ddi_ui::stars::Star;
    let colors = ddi_theme::star_colors();
    let centers = ddi_ui::stars::centers(at[0], at[1], tall);
    for (star, center) in ddi_ui::stars::fills(level).into_iter().zip(centers) {
        let mut color = match star {
            Star::Gold => colors[0],
            Star::Silver => colors[1],
            Star::Empty => colors[2],
        };
        color[3] *= alpha;
        if star == Star::Empty {
            // Its outline's ten strokes, their ends round, inside its box.
            let thick = ddi_ui::stars::stroke(tall);
            let shape = ddi_ui::stars::shape(center, tall - thick);
            for i in 0..10 {
                let (p, q) = (shape.outline[i], shape.outline[(i + 1) % 10]);
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                let len = dx.hypot(dy) + thick;
                let mut quad =
                    Quad::plain([-len / 2.0, -thick / 2.0, len / 2.0, thick / 2.0], color);
                quad.transform = Affine::rotate(dy.atan2(dx))
                    .then(Affine::translate((p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0));
                quad.shape = Shape {
                    radius: [thick / 2.0; 2],
                    ..Shape::NONE
                };
                list.quad(quad);
            }
            continue;
        }
        // Filled: five rhombi, each a unit square sent to its two sides
        // (cut by a hair, so its edges are drawn smooth), and the disc at
        // the middle.
        let shape = ddi_ui::stars::shape(center, tall);
        for r in shape.rhombi {
            let mut quad = Quad::plain([-0.5, -0.5, 0.5, 0.5], color);
            let [a, b] = r.sides;
            quad.transform = Affine([a[0], a[1], b[0], b[1], r.center[0], r.center[1]]);
            quad.shape = Shape {
                radius: [0.02; 2],
                ..Shape::NONE
            };
            list.quad(quad);
        }
        let ([cx, cy], radius) = shape.disc;
        let mut disc = Quad::plain([cx - radius, cy - radius, cx + radius, cy + radius], color);
        disc.shape = Shape {
            radius: [radius; 2],
            ..Shape::NONE
        };
        list.quad(disc);
    }
}

/// How long [`draw_fields`] flashes a judgment, seconds.
pub const FLASH: f32 = ddi_session::battle::feed::FLASH_SECONDS;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ddi_actor::text::FixedMeasure;
    use ddi_render::draw2d::Command;

    /// [`arrange_up_to`] showing every one that fits.
    pub(crate) fn arrange(
        n: usize,
        geo: &FieldGeometry,
        span: f32,
        reverse: bool,
        ratio: f32,
        keep_out: &[[f32; 4]],
    ) -> Option<Fields> {
        arrange_up_to(n, usize::MAX, geo, span, reverse, ratio, keep_out)
    }
    use ddi_room::ParticipantId;

    fn shown(n: usize) -> Shown {
        Shown {
            opponents: (0..n)
                .map(|i| OpponentView {
                    participant: ParticipantId(i as u64 + 2),
                    name: format!("CPU {}", i + 1).into(),
                    level: Some(3),
                    life: 0.5,
                    out: i == 1,
                    left: false,
                    failed: false,
                    score: 0.9,
                    sum: Some(5_900_000),
                    combo: 10,
                    power: None,
                })
                .collect(),
            out: "Out".into(),
            left: ("Left the stage".into(), "Left".into()),
            failed: "Failed".into(),
            won: None,
            cue: None,
            score: ScoreShown::Sum,
            label: None,
            label_key: None,
            label_note: None,
            large: None,
            stale: Vec::new(),
            ladder: None,
            own: None,
            named: Vec::new(),
        }
    }

    fn texts(list: &DrawList) -> Vec<(String, f32)> {
        list.commands
            .iter()
            .filter_map(|c| match c {
                Command::Text(t) => Some((t.text.to_string(), t.color[3])),
                _ => None,
            })
            .collect()
    }

    fn geo(w: f32, h: f32) -> FieldGeometry {
        FieldGeometry::placed(w, h, 4.0, false, Default::default())
    }

    pub(crate) fn overlaps(a: [f32; 4], b: [f32; 4]) -> bool {
        a[0] < b[2] && a[2] > b[0] && a[1] < b[3] && a[3] > b[1]
    }

    fn ltrb([x, y, w, h]: [f32; 4]) -> [f32; 4] {
        [x, y, x + w, y + h]
    }

    /// The top-left corner's controls' keep-out in a stage
    /// (`crate::play_corner`), else the quit button's old place.
    pub(crate) fn controls(g: &FieldGeometry, ratio: f32) -> [f32; 4] {
        let single = ddi_chart::Layout::dance_single();
        crate::play_corner::place(g, &single, ratio, [0.0; 4]).map_or_else(
            || {
                let [x, y, r] = ddi_render::scene::quit_button(g, &single, ratio, [0.0; 4]);
                [x - r, y - r, x + r, y + r]
            },
            |c| c.keep_out(),
        )
    }

    /// The play's own keep-outs: its HUD, the corner's controls and,
    /// with `attacks`, the attack warning's.
    pub(crate) fn keep(g: &FieldGeometry, ratio: f32, attacks: bool) -> Vec<[f32; 4]> {
        let mut k = hud_keep_out(g, 4.0);
        k.push(controls(g, ratio));
        if attacks {
            k.push(crate::battle_cue::place(g, 4.0));
        }
        k
    }

    /// The sizes a stage is looked at (the feedback round's table),
    /// logical pixels and target pixels to one.
    pub(crate) const SIZES: [(f32, f32, f32); 10] = [
        (1280.0, 720.0, 1.0),
        (1920.0, 1080.0, 1.0),
        (1024.0, 768.0, 1.0),
        (800.0, 600.0, 1.0),
        (720.0, 900.0, 1.0),
        (844.0, 390.0, 3.0),
        (390.0, 844.0, 3.0),
        (2560.0, 1080.0, 1.0),
        (1280.0, 720.0, 2.0),
        (360.0, 640.0, 2.0),
    ];

    /// Every slot on the screen, clear of the field's band, of what the
    /// play keeps clear and of each other, all of one size, each field
    /// inside its band, as many lanes tall as the play's own
    /// ([`rows_for`]) with its receptors a lane and a half from its end,
    /// its lane no more than [`MINI_LANE_SHARE`] of the play's; the
    /// status line on the screen and clear of the slots.
    fn sound(f: &Fields, g: &FieldGeometry, k: &[[f32; 4]], reverse: bool, what: &str) {
        let (w, h) = (g.width, g.height);
        let [mid, band] = ddi_render::scene::filter_band(g, 4.0);
        let field = [mid - band / 2.0, 0.0, mid + band / 2.0, h];
        for (i, s) in f.slots.iter().enumerate() {
            let r = ltrb(s.rect);
            assert!(
                r[0] >= 0.0 && r[2] <= w + 0.01 && r[1] >= 0.0 && r[3] <= h + 0.01,
                "{what} slot {i} {r:?} off the screen"
            );
            assert!(!overlaps(r, field), "{what} slot {i} over the field");
            for k in k {
                assert!(!overlaps(r, *k), "{what} slot {i} {r:?} over {k:?}");
            }
            for t in &f.slots[i + 1..] {
                assert!(!overlaps(r, ltrb(t.rect)), "{what} slot {i} over another");
                assert_eq!([s.rect[2], s.rect[3]], [t.rect[2], t.rect[3]], "{what}");
            }
            assert_eq!(s.left, r[2] <= field[0], "{what} slot {i}");
            let a = s.field.arrow;
            assert!(s.field.lane_x(0.0) - a / 2.0 > s.panel[0]);
            assert!(s.field.lane_x(3.0) + a / 2.0 < s.panel[2]);
            let from = if reverse {
                s.panel[3] - s.field.receptor_y
            } else {
                s.field.receptor_y - s.panel[1]
            };
            assert!((from - 1.5 * a).abs() < 0.01, "{what} slot {i}");
            assert!(s.panel[1] >= r[1] && s.panel[3] <= r[3] + 0.01);
            // The play's field's proportion (a large field's may be cut
            // shorter), at half its size at most.
            let tall = (s.panel[3] - s.panel[1]) / a;
            assert!((tall - f.rows).abs() < 0.01, "{what} slot {i} {tall}");
            assert!(a <= g.arrow * MINI_LANE_SHARE + 0.01, "{what} slot {i}");
            assert!(
                !overlaps(r, ltrb(f.status)),
                "{what} slot {i} over the status"
            );
        }
        let st = ltrb(f.status);
        assert!(
            st[0] >= 0.0 && st[2] <= w + 0.01 && st[1] >= 0.0 && st[3] <= h + 0.01,
            "{what} status {st:?}"
        );
        assert!(f.status[2] > 0.0, "{what} status {st:?}");
        if f.dense {
            assert!(f.rows >= DENSE_ROWS_MIN && f.rows <= rows_for(g), "{what}");
        } else {
            assert!((MINI_ROWS_MIN..=MINI_ROWS_MAX).contains(&f.rows), "{what}");
            assert_eq!(f.rows, rows_for(g), "{what}");
        }
        assert!((f.range - (f.rows - 1.5)).abs() < 1e-4);
    }

    /// A large watched grid on a window too small for a room's eight
    /// shows what fits in turns, as a room's grid does there, never
    /// nothing (review finding shell-render-7).
    #[test]
    fn a_large_watched_grid_on_a_tiny_window_shows_what_fits() {
        for (w, h) in [(160.0, 120.0), (200.0, 150.0), (120.0, 90.0)] {
            let g = geo(w, h);
            let small = arrange_grid(8, usize::MAX, &g, 4.0, false, 1.0, &[]);
            let large = arrange_grid(20, usize::MAX, &g, 4.0, false, 1.0, &[]);
            if let Some(s) = &small {
                let l = large.as_ref().unwrap_or_else(|| panic!("{w}x{h}: eight show {}, twenty nothing", s.slots.len()));
                assert!(!l.slots.is_empty());
            }
        }
    }

    /// A stage of another layout than four lanes (an online room without
    /// CPUs may pick a Double, a Solo, a Pump or a DanOni chart): every
    /// miniature and every field of a watched grid laid out its layout's
    /// lanes wide, each field's lanes inside its own band, no two slots
    /// over each other, a player's miniatures clear of their own field's
    /// band (review finding shell-render-1).
    #[test]
    fn miniatures_of_a_stage_of_more_lanes_are_laid_out_that_wide() {
        let mut laid = 0;
        for span in [5.0_f32, 6.0, 8.0, 9.0] {
            for (w, h, ratio) in SIZES {
                let g = FieldGeometry::placed(w * ratio, h * ratio, span, false, Default::default());
                let mut k = ddi_render::scene::hud_areas(&g, span);
                k.extend(keep_grid(&g, ratio));
                let [mid, band] = ddi_render::scene::filter_band(&g, span);
                let own = [mid - band / 2.0, 0.0, mid + band / 2.0, g.height];
                let arranged = [
                    ("miniatures", arrange_up_to(8, usize::MAX, &g, span, false, ratio, &k)),
                    ("grid", arrange_grid(8, usize::MAX, &g, span, false, ratio, &keep_grid(&g, ratio))),
                ];
                for (what, f) in arranged {
                    let Some(f) = f else { continue };
                    laid += 1;
                    let what = format!("{what} of {span} lanes at {w}x{h}@{ratio}");
                    for (i, s) in f.slots.iter().enumerate() {
                        let (l, r) = (s.field.left, s.field.left + s.field.arrow * span);
                        assert!(
                            l >= s.panel[0] - 0.5 && r <= s.panel[2] + 0.5,
                            "{what}: slot {i}'s lanes {l}..{r} outside its band {:?}",
                            s.panel
                        );
                        // Its camera on its own lanes' middle.
                        assert!((s.field.width / 2.0 - (l + r) / 2.0).abs() < 0.5, "{what}: {i}");
                        if what.starts_with("miniatures") {
                            assert!(!overlaps(s.panel, own), "{what}: slot {i} over the field");
                        }
                        for (j, t) in f.slots.iter().enumerate().skip(i + 1) {
                            assert!(!overlaps(s.bounds(), t.bounds()), "{what}: slots {i} and {j}");
                        }
                    }
                }
            }
        }
        assert!(laid > 60, "{laid}");
    }

    /// The quit button's place alone: what a watched stage's grid keeps
    /// clear of (it has no HUD of its own).
    pub(crate) fn keep_grid(g: &FieldGeometry, ratio: f32) -> Vec<[f32; 4]> {
        vec![controls(g, ratio)]
    }

    /// A watched stage's grid (`watch-v0`): one to eight fields over the
    /// whole screen at every size of the miniatures' table, each on the
    /// screen with its attack warning's room, clear of the quit button's
    /// place, of the status line and of each other, all of one size, in
    /// the play's field's proportion, never larger than a play's own
    /// field; the block in the screen's middle.
    #[test]
    fn a_watched_grid_fills_the_screen_for_one_to_eight() {
        for (w, h, ratio) in SIZES {
            for reverse in [false, true] {
                let g =
                    FieldGeometry::placed(w * ratio, h * ratio, 4.0, reverse, Default::default());
                let k = keep_grid(&g, ratio);
                for n in 1..=8 {
                    let what = format!("{n} at {w}x{h}@{ratio} reverse {reverse}");
                    let f = arrange_grid(n, usize::MAX, &g, 4.0, reverse, ratio, &k)
                        .unwrap_or_else(|| panic!("{what}"));
                    assert_eq!(f.slots.len(), n, "{what}");
                    assert!(!f.rotating, "{what}");
                    assert!(f.slots.iter().enumerate().all(|(i, s)| s.seat == i));
                    let (sw, sh) = (g.width, g.height);
                    for (i, s) in f.slots.iter().enumerate() {
                        let r = ltrb(s.rect);
                        // With its warning's room on its right.
                        let cue = crate::battle_cue::place(&s.field, 4.0);
                        let all = [r[0], r[1], r[2].max(cue[2]), r[3]];
                        assert!(
                            all[0] >= 0.0
                                && all[2] <= sw + 0.01
                                && all[1] >= 0.0
                                && all[3] <= sh + 0.01,
                            "{what} slot {i} {all:?} off the screen"
                        );
                        assert!(cue[1] >= s.panel[1] && cue[3] <= s.panel[3], "{what}");
                        for keep in &k {
                            assert!(!overlaps(all, *keep), "{what} slot {i} over {keep:?}");
                        }
                        for t in &f.slots[i + 1..] {
                            let o = ltrb(t.rect);
                            let oc = crate::battle_cue::place(&t.field, 4.0);
                            let other = [o[0], o[1], o[2].max(oc[2]), o[3]];
                            assert!(!overlaps(all, other), "{what} slot {i} over another");
                            assert_eq!([s.rect[2], s.rect[3]], [t.rect[2], t.rect[3]], "{what}");
                        }
                        assert!(!overlaps(all, ltrb(f.status)), "{what} over the status");
                        let a = s.field.arrow;
                        assert!(s.field.lane_x(0.0) - a / 2.0 > s.panel[0]);
                        assert!(s.field.lane_x(3.0) + a / 2.0 < s.panel[2]);
                        let from = if reverse {
                            s.panel[3] - s.field.receptor_y
                        } else {
                            s.field.receptor_y - s.panel[1]
                        };
                        assert!((from - 1.5 * a).abs() < 0.01, "{what} slot {i}");
                        let tall = (s.panel[3] - s.panel[1]) / a;
                        assert!((tall - rows_for(&g)).abs() < 0.01, "{what} {tall}");
                        // A field as a player's own, at the most.
                        assert!(a <= g.arrow * GRID_LANE_SHARE + 0.01, "{what}");
                        assert!(!s.left);
                    }
                    let st = ltrb(f.status);
                    assert!(
                        st[0] >= 0.0 && st[2] <= sw + 0.01 && st[3] <= sh + 0.01,
                        "{what} status {st:?}"
                    );
                    // In the screen's middle: as much room left as right.
                    let left = f.slots.iter().map(|s| s.rect[0]).fold(f32::MAX, f32::min);
                    let right = f
                        .slots
                        .iter()
                        .map(|s| crate::battle_cue::place(&s.field, 4.0)[2])
                        .fold(0.0, f32::max);
                    if k.iter().all(|keep| keep[3] < f.slots[0].rect[1]) {
                        assert!(
                            (left - (sw - right)).abs() <= 1.5 * ratio + (sw * 0.2),
                            "{what}: {left} and {}",
                            sw - right
                        );
                    }
                }
            }
        }
    }

    /// The grid's sizes at the two sizes the miniatures' table gives:
    /// one and two nearly the screen's height, eight four by two; larger
    /// than the miniatures beside a player's own field at every count.
    #[test]
    fn the_grid_s_fields_are_as_large_as_the_screen_allows() {
        let lanes = |w: f32, h: f32| -> Vec<(f32, usize)> {
            let g = geo(w, h);
            let k = keep_grid(&g, 1.0);
            (1..=8)
                .map(|n| {
                    let f = arrange_grid(n, usize::MAX, &g, 4.0, false, 1.0, &k).unwrap();
                    let top = f.slots[0].rect[1];
                    let cols = f.slots.iter().filter(|s| s.rect[1] == top).count();
                    (f.lane, cols)
                })
                .collect()
        };
        let small = lanes(1280.0, 720.0);
        let large = lanes(1920.0, 1080.0);
        // (lane, fields in the first row) for one to eight (three of 65
        // and 101 since round PC, the quit button in the top-left corner;
        // 63 and 99 before).
        assert_eq!(
            small,
            [
                (65.0, 1),
                (65.0, 2),
                (65.0, 3),
                (57.0, 4),
                (45.0, 5),
                (37.0, 6),
                (29.0, 4),
                (29.0, 4)
            ]
        );
        assert_eq!(
            large,
            [
                (101.0, 1),
                (101.0, 2),
                (101.0, 3),
                (86.0, 4),
                (68.0, 5),
                (56.0, 6),
                (48.0, 4),
                (48.0, 4)
            ]
        );
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
            let g = geo(w, h);
            // Two: nearly the screen's height.
            let two = arrange_grid(2, usize::MAX, &g, 4.0, false, 1.0, &keep_grid(&g, 1.0)).unwrap();
            let tall = two.slots[0].rect[3];
            assert!(tall > 0.9 * h, "{tall} of {h}");
            // Eight: two rows of four.
            let eight = arrange_grid(8, usize::MAX, &g, 4.0, false, 1.0, &keep_grid(&g, 1.0)).unwrap();
            let rows: std::collections::BTreeSet<i32> =
                eight.slots.iter().map(|s| s.rect[1] as i32).collect();
            assert_eq!(rows.len(), 2);
            // Larger than a player's miniatures at every count.
            for n in 1..=8 {
                let grid = arrange_grid(n, usize::MAX, &g, 4.0, false, 1.0, &keep_grid(&g, 1.0)).unwrap();
                let side = arrange(n, &g, 4.0, false, 1.0, &keep(&g, 1.0, true)).unwrap();
                // (Within a pixel since round PC, where seven are as
                // large or a pixel larger beside the field: the corner's
                // controls and the watermark leave a player's miniatures
                // the bottom-left corner.)
                assert!(grid.lane + 1.0 >= side.lane, "{n}: {} and {}", grid.lane, side.lane);
            }
        }
    }

    /// The field a watcher follows is the play's field's place: its band
    /// from the screen's top to its bottom, its geometry the play's; the
    /// others go beside it as a player's opponents do, never over it;
    /// what it has over it is drawn as a miniature's, without the name
    /// line and the small score (the HUD's places say them).
    #[test]
    fn the_followed_field_is_the_play_s_place_and_the_others_go_beside_it() {
        let g = geo(1280.0, 720.0);
        let big = large_slot(3, &g, 4.0);
        assert_eq!(big.field, g);
        let [mid, band] = ddi_render::scene::filter_band(&g, 4.0);
        assert_eq!(big.panel, [mid - band / 2.0, 0.0, mid + band / 2.0, 720.0]);
        assert_eq!(big.seat, 3);
        let k = keep(&g, 1.0, true);
        let mut f = arrange(3, &g, 4.0, false, 1.0, &k).unwrap();
        sound(&f, &g, &k, false, "beside the followed");
        for s in &f.slots {
            assert!(!overlaps(ltrb(s.rect), big.panel));
        }
        // Drawn with the others: Out over it, no name and no score.
        f.slots.push(big);
        let mut shown = shown(4);
        shown.large = Some(3);
        shown.opponents[3].out = true;
        shown.opponents[3].name = "Followed".into();
        shown.label = Some("Watching Followed".into());
        let mut list = DrawList::new();
        let mut measure = FixedMeasure;
        draw_fields(&mut list, &shown, &f, &Flashes::new(), &Locks::new(), 1.0, &mut measure, &mut Memo::default());
        let texts = texts(&list);
        let words: Vec<&str> = texts.iter().map(|(t, _)| t.as_str()).collect();
        assert!(words.contains(&"Watching Followed"), "{words:?}");
        // Round M: how to follow another, after the label: the key's
        // cap and what it does, both after the label and on the line.
        assert!(!words.contains(&"tab") && !words.contains(&"next player"));
        shown.label_key = Some(("tab".into(), "next player".into()));
        let mut hinted = DrawList::new();
        draw_fields(&mut hinted, &shown, &f, &Flashes::new(), &Locks::new(), 1.0, &mut measure, &mut Memo::default());
        let hinted: Vec<(String, f32)> = hinted
            .commands
            .iter()
            .filter_map(|c| match c {
                Command::Text(t) => Some((t.text.to_string(), t.transform.apply([0.0, 0.0])[0])),
                _ => None,
            })
            .collect();
        let at = |w: &str| hinted.iter().find(|(t, _)| t == w).map(|(_, x)| *x).unwrap_or_else(|| panic!("{w}: {hinted:?}"));
        assert!(at("Watching Followed") < at("tab") && at("tab") < at("next player"), "{hinted:?}");
        assert!(!words.contains(&"Followed"), "{words:?}");
        assert_eq!(words.iter().filter(|t| **t == "Out").count(), 2, "{words:?}");
        // Three small scores (the others'), none for the large field.
        assert_eq!(words.iter().filter(|t| **t == "5900000").count(), 3);
    }

    /// Feedback round P2: a touch screen's way to follow someone, after
    /// the status line's label, quieter than it; alone in the label's
    /// place where nothing else is said (the play's view puts it there).
    #[test]
    fn the_status_line_says_quietly_that_a_tap_follows_a_field() {
        let g = geo(1280.0, 720.0);
        let f = arrange(3, &g, 4.0, false, 1.0, &keep(&g, 1.0, true)).unwrap();
        let mut shown = shown(3);
        shown.label = Some("Watching CPU 1".into());
        let draw = |shown: &Shown| {
            let mut list = DrawList::new();
            draw_fields(&mut list, shown, &f, &Flashes::new(), &Locks::new(), 1.0, &mut FixedMeasure, &mut Memo::default());
            list.commands
                .iter()
                .filter_map(|c| match c {
                    Command::Text(t) => Some((t.text.to_string(), t.transform.apply([0.0, 0.0])[0], t.color[3])),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let tap = "Tap a field to follow it";
        assert!(!draw(&shown).iter().any(|(t, ..)| t == tap));
        shown.label_note = Some(tap.into());
        let drawn = draw(&shown);
        let find = |w: &str| drawn.iter().find(|(t, ..)| t == w).cloned().unwrap_or_else(|| panic!("{w}: {drawn:?}"));
        let (label, note) = (find("Watching CPU 1"), find(tap));
        assert!(label.1 < note.1, "after the label: {drawn:?}");
        assert!(note.2 < label.2, "quieter than the label");
        // A status line too narrow for it: left out, never cut.
        let mut narrow = f.clone();
        narrow.status[2] = 150.0;
        let mut list = DrawList::new();
        draw_fields(&mut list, &shown, &narrow, &Flashes::new(), &Locks::new(), 1.0, &mut FixedMeasure, &mut Memo::default());
        assert!(!texts(&list).iter().any(|(t, _)| t == tap));
    }

    /// Round D1: a competitor who left the stage (their stream's
    /// forfeit) is marked "Left the stage" on their field where it has
    /// room for it, "Left" where it does not, never "Out"; one out by
    /// their life says "Out" as before.
    #[test]
    fn a_field_whose_competitor_left_says_so() {
        let said = |w: f32, h: f32, n: usize| {
            let g = geo(w, h);
            let k = keep(&g, 1.0, true);
            let f = arrange(n, &g, 4.0, false, 1.0, &k).unwrap();
            let mut shown = shown(n);
            shown.opponents[0].out = true;
            shown.opponents[0].left = true;
            let mut list = DrawList::new();
            draw_fields(
                &mut list,
                &shown,
                &f,
                &Flashes::new(),
                &Locks::new(),
                1.0,
                &mut FixedMeasure,
                &mut Memo::default(),
            );
            let width = f.slots[0].panel[2] - f.slots[0].panel[0];
            let words: Vec<String> = texts(&list).into_iter().map(|(t, _)| t).collect();
            (width, words)
        };
        // A few opponents at 1280×720: room for the words.
        let (_, words) = said(1280.0, 720.0, 2);
        assert!(words.iter().any(|t| t == "Left the stage"), "{words:?}");
        // The second one (`shown`'s) is out by their life.
        assert_eq!(words.iter().filter(|t| *t == "Out").count(), 1, "{words:?}");
        // Eight on a phone held upright: the short form.
        let (width, words) = said(390.0, 844.0, 8);
        assert!(
            words.iter().any(|t| t == "Left") && !words.iter().any(|t| t == "Left the stage"),
            "{width}: {words:?}"
        );
    }

    /// A player's own field after they are out of the stage: dimmed as a
    /// miniature's, its mark in its middle, the skip's plate under it
    /// inside the band.
    #[test]
    fn a_player_s_own_field_out_of_the_stage_says_so_and_how_to_skip() {
        for (w, h, ratio) in SIZES {
            let g = FieldGeometry::placed(w * ratio, h * ratio, 4.0, false, Default::default());
            let [mid, band] = ddi_render::scene::filter_band(&g, 4.0);
            let own = OwnOut {
                panel: [mid - band / 2.0, 0.0, mid + band / 2.0, g.height],
                mark: "Left the stage".into(),
                skip: Some("Enter: skip to results".into()),
                dimmed: true,
                veil: OUT_VEIL,
            };
            // Following a competitor large: the plate alone, at the
            // band's foot, below its middle.
            let low = OwnOut {
                dimmed: false,
                ..own.clone()
            };
            let [_, lt, _, lb] = low.skip_area(ratio);
            assert!(lt > g.height * 0.75 && lb < g.height, "{w}x{h}");
            let mut list = DrawList::new();
            draw_own_out(&mut list, &low, ratio, &mut FixedMeasure);
            let said = texts_of(&list);
            assert!(!said.iter().any(|t| t.starts_with("Left")) && said.iter().any(|t| t.contains("skip")));
            let [l, t, r, b] = own.skip_area(ratio);
            assert!(l >= own.panel[0] && r <= own.panel[2], "{w}x{h}");
            assert!(t > g.height / 2.0 && b < g.height, "{w}x{h}");
            let mut list = DrawList::new();
            let mut measure = FixedMeasure;
            draw_own_out(&mut list, &own, ratio, &mut measure);
            let texts = texts(&list);
            assert!(texts.iter().any(|(t, _)| t.starts_with("Left")), "{texts:?}");
            assert!(texts.iter().any(|(t, _)| t.contains("skip")), "{texts:?}");
            // Once it cannot be skipped (the results are coming): no plate.
            let over = OwnOut { skip: None, ..own };
            let mut list = DrawList::new();
            draw_own_out(&mut list, &over, ratio, &mut measure);
            assert!(!texts_of(&list).iter().any(|t| t.contains("skip")));
        }
    }

    /// Round S2b, item 7: the skip's plate at the band's foot (a play
    /// held open to the music's end, a player out following a
    /// competitor large) stays [`CLEAR_GAP`] above the watermark where
    /// they meet side by side (a phone upright: it touched it by some
    /// 3 px), and where it was elsewhere; a dimmed field's plate, in its
    /// middle, never moves.
    #[test]
    fn the_skip_s_plate_at_the_foot_keeps_clear_of_the_watermark() {
        let mut moved = 0;
        for (w, h, ratio) in SIZES.into_iter().chain([(390.0, 844.0, 2.0)]) {
            let g = FieldGeometry::placed(w * ratio, h * ratio, 4.0, false, Default::default());
            let mark = ddi_render::scene::watermark_area(&g);
            let foot = OwnOut {
                panel: ddi_render::scene::band_box(&g, 4.0),
                mark: String::new(),
                skip: Some("Enter: skip to results".into()),
                dimmed: false,
                veil: 0.0,
            };
            let clear = foot.clone().clear_of(mark, ratio);
            let [l, t, r, b] = clear.skip_area(ratio);
            let beside = l < mark[2] && mark[0] < r;
            assert!(!beside || b <= mark[1] - CLEAR_GAP * ratio + 0.01, "{w}x{h}");
            assert!(t > g.height / 2.0, "{w}x{h}: still at the foot");
            if clear != foot {
                moved += 1;
                assert!(beside, "{w}x{h}");
            }
            let dimmed = OwnOut { dimmed: true, ..foot };
            assert_eq!(dimmed.clone().clear_of(mark, ratio), dimmed);
        }
        assert!(moved > 0, "a phone's moved");
    }

    fn texts_of(list: &DrawList) -> Vec<String> {
        texts(list).into_iter().map(|(t, _)| t).collect()
    }

    #[test]
    fn eight_miniatures_of_their_own_at_every_size() {
        for (w, h, ratio) in SIZES {
            for (reverse, attacks) in [(false, false), (true, false), (false, true), (true, true)] {
                let g =
                    FieldGeometry::placed(w * ratio, h * ratio, 4.0, reverse, Default::default());
                let k = keep(&g, ratio, attacks);
                let what = format!("{w}x{h}@{ratio} reverse {reverse} attacks {attacks}");
                let f = arrange(8, &g, 4.0, reverse, ratio, &k).unwrap_or_else(|| panic!("{what}"));
                // Every opponent its own slot, never taking turns.
                assert_eq!(f.slots.len(), 8, "{what}");
                assert!(!f.rotating, "{what}");
                assert!(f.slots.iter().enumerate().all(|(i, s)| s.seat == i));
                // The first four on the left, the rest on the right; in
                // the narrowest margins (360 logical pixels wide, where
                // the lanes are at their least) a side short of height
                // for four gives one to the other.
                let left = f.slots.iter().filter(|s| s.left).count();
                if f.lane > MINI_LANE_MIN {
                    assert_eq!(left, 4, "{what}");
                } else {
                    assert!((3..=5).contains(&left), "{what} {left}");
                }
                assert!(f.slots[..left].iter().all(|s| s.left), "{what}");
                assert!(f.slots[left..].iter().all(|s| !s.left), "{what}");
                sound(&f, &g, &k, reverse, &what);
                // Smaller than the play's own lanes, never under the least.
                assert!(f.slots[0].field.arrow < g.arrow, "{what}");
                assert!(f.lane >= MINI_LANE_MIN, "{what} lane {}", f.lane);
                // Whole target pixels.
                assert_eq!((f.lane * ratio).fract(), 0.0, "{what}");
            }
        }
    }

    #[test]
    fn one_to_eight_each_have_their_own_at_1280x720() {
        let g = geo(1280.0, 720.0);
        let k = keep(&g, 1.0, true);
        let mut last = f32::MAX;
        for n in 1..=8 {
            let f = arrange(n, &g, 4.0, false, 1.0, &k).unwrap();
            assert_eq!(f.slots.len(), n);
            assert!(!f.rotating);
            sound(&f, &g, &k, false, &format!("{n}"));
            assert_eq!(f.slots.iter().filter(|s| s.left).count(), n.div_ceil(2));
            // Never larger with more of them.
            assert!(f.lane <= last, "{n}: {} after {last}", f.lane);
            last = f.lane;
        }
    }

    /// The feedback round of 2026-11-12, part C: a miniature's field has
    /// the play's own field's proportion, at half its size at the most,
    /// so one to eight opponents come out at similar sizes.
    #[test]
    fn the_miniatures_have_the_plays_proportion_under_a_size_cap() {
        // The lanes (logical pixels) for 1, 2, 4, 6 and 8 opponents: at
        // the cap, half the play's lane, up to four; six three in a row
        // a side, eight two rows of two (four in a row would be 24 and
        // 37).
        for (w, h, lanes) in [
            // (Eight 29 and 48 since round PC: the watermark yields to
            // them and the quit button left the bottom-left corner; 28
            // and 46 before.)
            (1280.0, 720.0, [36.0, 36.0, 36.0, 33.0, 29.0]),
            (1920.0, 1080.0, [54.0, 54.0, 54.0, 52.0, 48.0]),
        ] {
            let g = geo(w, h);
            let k = keep(&g, 1.0, false);
            assert_eq!(rows_for(&g), 10.0);
            for (n, lane) in [1, 2, 4, 6, 8].into_iter().zip(lanes) {
                let f = arrange(n, &g, 4.0, false, 1.0, &k).unwrap();
                assert_eq!(f.lane, lane, "{w}x{h} {n}");
                assert!(f.lane <= g.arrow * MINI_LANE_SHARE);
                // Ten lanes tall as the play's field, the receptors at
                // the same share of its height.
                let s = &f.slots[0];
                assert_eq!(f.rows, 10.0);
                assert!((s.panel[3] - s.panel[1] - 10.0 * lane).abs() < 0.01);
                let share = (s.field.receptor_y - s.panel[1]) / (s.panel[3] - s.panel[1]);
                assert!((share - g.receptor_y / g.height).abs() < 1e-4, "{share}");
                sound(&f, &g, &k, false, &format!("{w}x{h} {n}"));
            }
            // Similar sizes: eight are no less than three quarters of one.
            assert!(lanes[4] >= 0.75 * lanes[0]);
            // Eight: two rows of two a side.
            let eight = arrange(8, &g, 4.0, false, 1.0, &k).unwrap();
            let tops: std::collections::BTreeSet<i32> = eight
                .slots
                .iter()
                .filter(|s| s.left)
                .map(|s| s.rect[1] as i32)
                .collect();
            assert_eq!(tops.len(), 2, "{w}x{h}");
        }
        // The attack warning's place takes a little from the right side.
        let g = geo(1280.0, 720.0);
        let with = arrange(8, &g, 4.0, false, 1.0, &keep(&g, 1.0, true)).unwrap();
        assert_eq!(with.lane, 25.0);
        // Where four in a row give more, four in a row: a very wide
        // screen, all eight at the cap.
        let g = geo(2560.0, 1080.0);
        let k = keep(&g, 1.0, false);
        let wide = arrange(8, &g, 4.0, false, 1.0, &k).unwrap();
        assert_eq!(wide.lane, 54.0);
        assert!(
            wide.slots[..4]
                .iter()
                .all(|s| s.left && s.rect[1] == wide.slots[0].rect[1])
        );
        // One alone: on the left, its status line under it; two or more,
        // under the right side.
        let g = geo(1280.0, 720.0);
        let k = keep(&g, 1.0, false);
        let one = arrange(1, &g, 4.0, false, 1.0, &k).unwrap();
        assert!(one.slots[0].left);
        assert!(one.status[0] < g.left);
        let four = arrange(4, &g, 4.0, false, 1.0, &k).unwrap();
        assert!(four.status[0] > g.left);
        // The proportion where a window's shape gives the play's field
        // another: a phone held upright (its lanes as wide as its width
        // allows, sixteen lanes of height) twelve; a window twice as
        // tall as the play's least lanes fill, eight.
        let upright =
            FieldGeometry::placed(390.0 * 3.0, 844.0 * 3.0, 4.0, false, Default::default());
        assert_eq!(rows_for(&upright), MINI_ROWS_MAX);
        let short = geo(640.0, 180.0);
        assert_eq!(short.arrow, 24.0);
        assert_eq!(rows_for(&short), MINI_ROWS_MIN);
    }

    #[test]
    fn reverse_puts_the_miniatures_receptors_at_the_bottom() {
        let g = FieldGeometry::placed(1280.0, 720.0, 4.0, true, Default::default());
        let k = keep(&g, 1.0, false);
        let f = arrange(3, &g, 4.0, true, 1.0, &k).unwrap();
        for s in &f.slots {
            assert!(s.field.direction < 0.0);
            assert!(s.field.receptor_y > (s.panel[1] + s.panel[3]) / 2.0);
        }
    }

    #[test]
    fn a_phone_held_upright_keeps_everyone_in_its_margins() {
        // In CSS pixels at 3 target pixels each: the list this used to
        // fall back to is gone.
        let ratio = 3.0;
        let g = geo(390.0 * ratio, 844.0 * ratio);
        let k = keep(&g, ratio, false);
        for n in 1..=8 {
            let f = arrange(n, &g, 4.0, false, ratio, &k).unwrap();
            assert_eq!(f.slots.len(), n);
            assert!(!f.rotating);
            sound(&f, &g, &k, false, &format!("upright {n}"));
        }
        let f = arrange(8, &g, 4.0, false, ratio, &k).unwrap();
        assert!(f.lane >= 10.0, "{}", f.lane);
        // No side has the width for words: the status line beside the
        // watermark, on the field's far end.
        let [_, top, right, _] = ddi_render::scene::watermark_area(&g);
        assert!(
            f.status[0] >= right && f.status[1] >= top - 1.0,
            "{:?}",
            f.status
        );
        assert!(arrange(0, &g, 4.0, false, ratio, &[]).is_none());
        // Nothing at all only where a side cannot hold one (a window a
        // play is hardly drawn in).
        let g = geo(200.0, 600.0);
        assert!(arrange(8, &g, 4.0, false, 1.0, &keep(&g, 1.0, false)).is_none());
    }

    #[test]
    fn a_window_too_narrow_for_eight_shows_what_fits_in_turns() {
        // Under about 290 logical pixels wide, the margins are narrower
        // than the least miniature: none, or what fits in turns.
        let g = geo(290.0, 700.0);
        let k = keep(&g, 1.0, false);
        if let Some(f) = arrange(8, &g, 4.0, false, 1.0, &k) {
            assert!(f.slots.len() <= 8);
            assert_eq!(f.rotating, f.slots.len() < 8);
            sound(&f, &g, &k, false, "290x700");
        }
        // A field at a side: everyone on the other side.
        let g = FieldGeometry::placed(500.0, 800.0, 4.0, false, ddi_engine::FieldPlace::Left);
        let k = keep(&g, 1.0, false);
        if let Some(f) = arrange(4, &g, 4.0, false, 1.0, &k) {
            sound(&f, &g, &k, false, "at the left");
        }
    }

    #[test]
    fn out_stays_in_place_saying_so() {
        let g = geo(1280.0, 720.0);
        let f = arrange(3, &g, 4.0, false, 1.0, &keep(&g, 1.0, false)).unwrap();
        let c = shown(3);
        let mut list = DrawList::new();
        let flashes: Flashes = [
            vec![None; 4],
            vec![
                Some((ddi_engine::rules::Judgement::W1, 0.1)),
                None,
                None,
                None,
            ],
            vec![None; 4],
        ]
        .into_iter()
        .collect();
        assert!(!draw_fields(
            &mut list,
            &c,
            &f,
            &flashes,
            &Locks::new(),
            1.0,
            &mut FixedMeasure,
            &mut Memo::default()
        ));
        let t = texts(&list);
        // The second is out: its field says so; no level is ever text.
        assert_eq!(t.iter().filter(|(s, _)| s == "Out").count(), 1);
        assert!(t.iter().all(|(s, _)| !s.contains("Lv")));
        // Each one's level as stars: three silver (five rhombi and a
        // disc each) and two empty outlines (ten strokes each), dimmer
        // for the one that is out.
        let colors = ddi_theme::star_colors();
        let quads = |c: [f32; 4]| {
            list.commands
                .iter()
                .filter(|q| matches!(q, Command::Quad(q) if q.colors[0][..3] == c[..3]))
                .count()
        };
        assert_eq!(quads(colors[1]), 3 * 3 * 6);
        assert_eq!(quads(colors[2]), 3 * 2 * 10);
        assert_eq!(quads(colors[0]), 0);
        let dimmed = list
            .commands
            .iter()
            .filter(|q| matches!(q, Command::Quad(q) if q.colors[0][..3] == colors[1][..3] && q.colors[0][3] < 0.9))
            .count();
        assert_eq!(dimmed, 3 * 6);
        // A moment and the stage won in the status line.
        let mut c = shown(3);
        c.cue = Some(("Final stage".into(), 1.0));
        c.won = Some("Stage won".into());
        let mut list = DrawList::new();
        assert!(draw_fields(&mut list, &c, &f, &Flashes::new(), &Locks::new(), 1.0, &mut FixedMeasure, &mut Memo::default()));
        let t = texts(&list);
        assert!(t.iter().any(|(s, _)| s == "Final stage"));
        assert!(t.iter().any(|(s, _)| s == "Stage won"));
    }

    /// The DDI ruleset's round 3: each miniature says its opponent's
    /// score, small under its life gauge, as the player's Score display
    /// has it (the score, the sum, or the percent),
    /// and shows a lane a shock locked: darkened to its end, its
    /// receptor's place tinted, never for one who is out.
    #[test]
    fn each_miniature_shows_its_score_and_its_locked_lanes() {
        let of = |score: f64, sum: Option<i64>| OpponentView {
            score,
            sum,
            ..shown(1).opponents[0].clone()
        };
        // The sum, never the proportional part; the percent floored.
        assert_eq!(ScoreShown::Sum.text(&of(0.987_659, Some(5_912_345))), "5912345");
        assert_eq!(ScoreShown::Percent.text(&of(0.987_659, Some(5_912_345))), "98.76%");
        assert_eq!(ScoreShown::Percent.text(&of(1.0, None)), "100.00%");
        assert_eq!(ScoreShown::Sum.text(&of(0.0, Some(0))), "0");
        // DDI's score may be negative.
        assert_eq!(ScoreShown::Sum.text(&of(-0.0123, Some(-13_530))), "-13530");
        // Its percent is never shown below 0 % (round AC).
        assert_eq!(ScoreShown::Percent.text(&of(-0.0123, Some(-13_530))), "0.00%");
        // A ruleset without a sum shows its percent.
        assert_eq!(ScoreShown::Sum.text(&of(0.5, None)), "50.00%");
        for (w, h, n) in [(1280.0, 720.0, 3), (1280.0, 720.0, 8), (390.0, 844.0, 8)] {
            let g = geo(w, h);
            let f = arrange(n, &g, 4.0, false, 1.0, &keep(&g, 1.0, false)).unwrap();
            let mut c = shown(n);
            let mut list = DrawList::new();
            draw_fields(&mut list, &c, &f, &Flashes::new(), &Locks::new(), 1.0, &mut FixedMeasure, &mut Memo::default());
            let scores: Vec<_> = texts(&list)
                .into_iter()
                .filter(|(s, _)| s == "5900000")
                .collect();
            assert_eq!(scores.len(), f.slots.len(), "{w}x{h}: one a miniature");
            // Small, and inside its field's band under the gauge.
            for cmd in &list.commands {
                let Command::Text(t) = cmd else { continue };
                if &*t.text != "5900000" {
                    continue;
                }
                assert!((6.0..=11.0).contains(&t.style.size()), "{}", t.style.size());
                let (x, y) = (t.transform.0[4], t.transform.0[5]);
                let slot = f
                    .slots
                    .iter()
                    .find(|s| {
                        x >= s.panel[0] - 1.0 && x <= s.panel[2] && y >= s.panel[1] && y <= s.panel[3]
                    })
                    .unwrap_or_else(|| panic!("{w}x{h}: a score outside its field at {x},{y}"));
                let gauge_end = slot.panel[1] + 30.0 * slot.field.arrow / 72.0;
                assert!(y >= gauge_end && y <= slot.field.receptor_y, "{w}x{h}: {y}");
            }
            c.score = ScoreShown::Percent;
            let mut list = DrawList::new();
            draw_fields(&mut list, &c, &f, &Flashes::new(), &Locks::new(), 1.0, &mut FixedMeasure, &mut Memo::default());
            assert_eq!(
                texts(&list).iter().filter(|(s, _)| s == "90.00%").count(),
                f.slots.len()
            );
            // The first's third lane locked, and the second's first (who
            // is out: nothing shown of it).
            let mut locks = vec![vec![None; 4]; f.slots.len()];
            locks[0][2] = Some(0.3);
            locks[1][0] = Some(0.5);
            let locks: Locks = locks.into_iter().collect();
            let mut list = DrawList::new();
            draw_fields(&mut list, &c, &f, &Flashes::new(), &locks, 1.0, &mut FixedMeasure, &mut Memo::default());
            let of = |color: [f32; 4]| -> Vec<[f32; 4]> {
                list.commands
                    .iter()
                    .filter_map(|q| match q {
                        Command::Quad(q) if q.colors[0] == color => Some(q.rect),
                        _ => None,
                    })
                    .collect()
            };
            let (lane, tint) = (of(LOCK_LANE), of(LOCK_TINT));
            assert_eq!((lane.len(), tint.len()), (1, 1), "{w}x{h}");
            let slot = &f.slots[0];
            let cx = slot.field.lane_x(2.0);
            let half = slot.field.arrow / 2.0;
            assert_eq!(lane[0], [cx - half, slot.panel[1], cx + half, slot.panel[3]]);
            let cy = slot.field.receptor_y;
            assert_eq!(tint[0], [cx - half, cy - half, cx + half, cy + half]);
        }
    }

    #[test]
    fn far_more_opponents_than_room_take_turns_in_the_slots() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0)] {
            let g = geo(w, h);
            let k = keep(&g, 1.0, false);
            let mut last = 0;
            for n in [16, 32, 64, 128, 200] {
                let mut f = arrange(n, &g, 4.0, false, 1.0, &k).unwrap();
                assert!(f.slots.len() <= n, "{w}x{h} {n}");
                assert_eq!(f.rotating, f.slots.len() < n);
                // Past eight, never under the readable least.
                assert!(f.lane >= MINI_LANE_ALL, "{w}x{h} {n}: {}", f.lane);
                assert!(f.slots.len() > ROOM_OPPONENTS);
                sound(&f, &g, &k, false, &format!("{w}x{h} {n}"));
                assert!(f.status[1] + f.status[3] <= h);
                if f.rotating {
                    assert!(f.slots.len() >= last, "{n}: as many as fit");
                    // Everyone has a turn, every slot always filled, no
                    // seat twice at once.
                    let mut seen = std::collections::BTreeSet::new();
                    let turns = n.div_ceil(f.slots.len());
                    let mut place = std::collections::BTreeMap::new();
                    for turn in 0..turns {
                        let t = f64::from(ROTATION_V0.every) * (turn as f64 + 0.5);
                        rotate(&mut f, n, &[], t, ROTATION_V0, false);
                        let seats: std::collections::BTreeSet<_> =
                            f.slots.iter().map(|s| s.seat).collect();
                        assert_eq!(seats.len(), f.slots.len());
                        seen.extend(seats);
                        // An opponent always in the same slot.
                        for (i, s) in f.slots.iter().enumerate() {
                            assert_eq!(*place.entry(s.seat).or_insert(i), i, "{n}");
                        }
                    }
                    assert_eq!(seen.len(), n, "{w}x{h} {n}");
                }
                last = f.slots.len();
            }
            // Far beyond the cap (a development-only practice): as many
            // as fit, the rest taking turns, at both.
            assert!(arrange(400, &g, 4.0, false, 1.0, &k).unwrap().rotating);
        }
    }

    /// The layout's table (the feedback round E1): `DDI_FIELDS_TABLE=1`
    /// prints it.
    #[test]
    fn print_the_large_fields_table() {
        if std::env::var_os("DDI_FIELDS_TABLE").is_none() {
            return;
        }
        for (w, h, ratio) in [
            (1280.0, 720.0, 1.0),
            (1920.0, 1080.0, 1.0),
            (2560.0, 1440.0, 1.0),
            (1280.0, 720.0, 2.0),
            (844.0, 390.0, 3.0),
            (390.0, 844.0, 3.0),
        ] {
            for attacks in [true, false] {
                let g = FieldGeometry::placed(w * ratio, h * ratio, 4.0, false, Default::default());
                let k = keep(&g, ratio, attacks);
                for n in [8, 9, 12, 16, 24, 36, 48, 72] {
                    let Some(f) = arrange(n, &g, 4.0, false, ratio, &k) else {
                        eprintln!("{w}x{h}@{ratio} attacks {attacks} {n}: none");
                        continue;
                    };
                    let left: Vec<_> = f.slots.iter().filter(|s| s.left).collect();
                    let cols = |v: &[&Slot]| {
                        let xs: std::collections::BTreeSet<i32> =
                            v.iter().map(|s| s.rect[0] as i32).collect();
                        let ys: std::collections::BTreeSet<i32> =
                            v.iter().map(|s| s.rect[1] as i32).collect();
                        (xs.len(), ys.len())
                    };
                    let right: Vec<_> = f.slots.iter().filter(|s| !s.left).collect();
                    eprintln!(
                        "{w}x{h}@{ratio} attacks {attacks} {n}: shown {} lane {} rows {} left {:?} right {:?} carry {:?}",
                        f.slots.len(),
                        f.lane,
                        f.rows,
                        cols(&left),
                        cols(&right),
                        f.carry
                    );
                }
            }
        }
    }

    /// The feedback round E1: past a room of nine's eight, every opponent
    /// has a field of its own where they fit at a readable lane, in seat
    /// order and never moving, the ladder's line under the left side's.
    #[test]
    fn a_large_field_shows_everyone_where_they_fit_and_the_ladder_under_them() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            for attacks in [false, true] {
                let g = geo(w, h);
                let k = keep(&g, 1.0, attacks);
                let nine = arrange(8, &g, 4.0, false, 1.0, &k).unwrap();
                assert!(nine.ladder.is_none(), "a room of nine has none");
                assert!(!nine.dense);
                let mut last = f32::MAX;
                for n in [9, 12, 16, 24, 36, 48, 72] {
                    let what = format!("{w}x{h} attacks {attacks} {n}");
                    let f = arrange(n, &g, 4.0, false, 1.0, &k).unwrap();
                    assert_eq!(f.slots.len(), n, "{what}");
                    assert!(!f.rotating && f.dense, "{what}");
                    assert!(f.slots.iter().enumerate().all(|(i, s)| s.seat == i));
                    assert!(f.lane >= MINI_LANE_ALL, "{what}: {}", f.lane);
                    assert!(f.lane <= last + 1.0, "{what}: {} after {last}", f.lane);
                    last = f.lane;
                    sound(&f, &g, &k, false, &what);
                    // The first half on the left.
                    assert_eq!(f.slots.iter().filter(|s| s.left).count(), n.div_ceil(2));
                    let [lx, ly, lw, lh] = f.ladder.expect("the ladder");
                    let left: Vec<_> = f.slots.iter().filter(|s| s.left).collect();
                    let bottom = left.iter().map(|s| s.rect[1] + s.rect[3]).fold(0.0, f32::max);
                    assert!(ly >= bottom && ly + lh <= h, "{what}: {ly} {bottom}");
                    let right_edge =
                        left.iter().map(|s| s.rect[0] + s.rect[2]).fold(0.0, f32::max);
                    assert!(lx >= 0.0 && lx + lw <= right_edge + 0.5 && lw > 100.0);
                    for k in &k {
                        let apart = lx + lw <= k[0] || lx >= k[2] || ly + lh <= k[1] || ly >= k[3];
                        assert!(apart, "{what}: the ladder over {k:?}");
                    }
                }
            }
        }
        // Up to eight (Options): the slots of a room of nine, as before.
        let g = geo(1280.0, 720.0);
        let k = keep(&g, 1.0, false);
        let nine = arrange(8, &g, 4.0, false, 1.0, &k).unwrap();
        for n in [9, 32, 72, 128] {
            let f = arrange_up_to(n, ROOM_OPPONENTS, &g, 4.0, false, 1.0, &k).unwrap();
            assert_eq!(f.slots.len(), 8, "{n}");
            assert!(f.rotating && !f.dense && f.carry == Carry::ALL);
            assert!(f.lane >= nine.lane - 4.0, "{} {}", f.lane, nine.lane);
            assert!(f.ladder.is_some());
        }
        // A room of eight or fewer is the same either way.
        for n in 1..=8 {
            assert_eq!(
                arrange(n, &g, 4.0, false, 1.0, &k),
                arrange_up_to(n, ROOM_OPPONENTS, &g, 4.0, false, 1.0, &k)
            );
        }
    }

    /// The layout's table (logical pixels: opponents, the lane, the columns
    /// and rows of each side), attacks on as practice plays.
    #[test]
    fn the_large_fields_table() {
        // (Opponents, the lane, the left side's columns and rows.)
        type Row = (usize, f32, (usize, usize));
        let table: [(f32, f32, f32, &[Row]); 4] = [
            (
                1280.0,
                720.0,
                1.0,
                &[(9, 25.0, (3, 2)), (16, 23.0, (4, 2)), (24, 16.0, (6, 2)), (36, 15.0, (6, 3)), (48, 12.0, (6, 4)), (72, 11.0, (9, 4))],
            ),
            (
                1920.0,
                1080.0,
                1.0,
                &[(9, 40.0, (3, 2)), (16, 36.0, (4, 2)), (24, 26.0, (6, 2)), (36, 23.0, (6, 3)), (48, 19.0, (8, 3)), (72, 17.0, (9, 4))],
            ),
            (
                2560.0,
                1440.0,
                1.0,
                &[(9, 55.0, (3, 2)), (16, 52.0, (4, 2)), (24, 35.0, (5, 3)), (36, 32.0, (6, 3)), (48, 26.0, (8, 3)), (72, 23.0, (9, 4))],
            ),
            (
                844.0,
                390.0,
                3.0,
                &[(9, 41.0 / 3.0, (3, 2)), (16, 12.0, (4, 2)), (24, 11.0, (6, 2)), (36, 10.0, (6, 3))],
            ),
        ];
        for (w, h, ratio, rows) in table {
            let g = FieldGeometry::placed(w * ratio, h * ratio, 4.0, false, Default::default());
            let k = keep(&g, ratio, true);
            for &(n, lane, left) in rows {
                let f = arrange(n, &g, 4.0, false, ratio, &k).unwrap();
                let what = format!("{w}x{h} {n}");
                assert_eq!(f.slots.len(), n, "{what}");
                assert!((f.lane - lane).abs() < 1e-3, "{what}: {}", f.lane);
                let side: Vec<_> = f.slots.iter().filter(|s| s.left).collect();
                let cols: std::collections::BTreeSet<i32> =
                    side.iter().map(|s| s.rect[0] as i32).collect();
                let lines: std::collections::BTreeSet<i32> =
                    side.iter().map(|s| s.rect[1] as i32).collect();
                assert_eq!((cols.len(), lines.len()), left, "{what}");
            }
        }
        // A phone held sideways shows a third of 72, the rest taking
        // turns; held upright, eleven.
        let g = FieldGeometry::placed(844.0 * 3.0, 390.0 * 3.0, 4.0, false, Default::default());
        let f = arrange(72, &g, 4.0, false, 3.0, &keep(&g, 3.0, true)).unwrap();
        assert_eq!((f.slots.len(), f.rotating, f.lane), (24, true, 11.0));
        let g = FieldGeometry::placed(390.0 * 3.0, 844.0 * 3.0, 4.0, false, Default::default());
        let f = arrange(72, &g, 4.0, false, 3.0, &keep(&g, 3.0, true)).unwrap();
        assert_eq!((f.slots.len(), f.rotating), (11, true));
        assert!(f.lane >= MINI_LANE_ALL);
        // Fields cut shorter only where that lets everyone have one: 36
        // on a phone held sideways, nine lanes tall.
        let g = FieldGeometry::placed(844.0 * 3.0, 390.0 * 3.0, 4.0, false, Default::default());
        let f = arrange(36, &g, 4.0, false, 3.0, &keep(&g, 3.0, true)).unwrap();
        assert_eq!((f.slots.len(), f.rows), (36, 9.0));
    }

    /// What a large field's miniature carries shrinks in a named order
    /// (the score, the stars, the name, the combo); the life gauge and Out
    /// stay. A room of eight carries everything at every size.
    #[test]
    fn a_small_field_carries_what_reads() {
        let order = [CARRY_SCORE, CARRY_STARS, CARRY_NAME, CARRY_COMBO];
        assert!(order.windows(2).all(|w| w[0] > w[1]));
        for lane in [8.0, 10.0, 12.0, 14.0, 20.0] {
            assert_eq!(Carry::at(lane, false), Carry::ALL);
        }
        let c = Carry::at(12.0, true);
        assert!(!c.score && !c.stars && c.name && c.combo);
        let c = Carry::at(10.0, true);
        assert!(!c.name && c.combo);
        assert_eq!(
            Carry::at(CARRY_SCORE.max(CARRY_SKIN_NOTES), true),
            Carry::ALL
        );
        // Holds and mines plainly below their size, a room of eight never.
        assert!(!Carry::at(CARRY_SKIN_NOTES - 1.0, true).skin_notes);
        assert!(Carry::at(CARRY_SKIN_NOTES - 1.0, false).skin_notes);
        // Drawn: 72 at 1280×720 (lanes of 11) carry their names, no score
        // and no stars; Out still said; no strip under the ladder's words.
        let g = geo(1280.0, 720.0);
        let f = arrange(72, &g, 4.0, false, 1.0, &keep(&g, 1.0, true)).unwrap();
        let mut c = shown(72);
        c.ladder = Some((
            "5 of 73 · 72 still in".into(),
            crate::rivals::Ladder::of(
                &vec![
                    crate::rivals::Standing {
                        life: 0.5,
                        ..Default::default()
                    };
                    72
                ],
                None,
            ),
        ));
        let mut list = DrawList::new();
        draw_fields(&mut list, &c, &f, &Flashes::new(), &Locks::new(), 1.0, &mut FixedMeasure, &mut Memo::default());
        let t = texts(&list);
        assert!(t.iter().all(|(s, _)| s != "5900000"), "no score");
        assert_eq!(t.iter().filter(|(s, _)| s.starts_with("CPU")).count(), 72);
        assert_eq!(t.iter().filter(|(s, _)| s == "Out").count(), 1);
        assert!(stars_bounds(&list).is_none(), "no stars");
        assert!(t.iter().any(|(s, _)| s.starts_with("5 of 73")));
        // The ladder's strip: none (only text and the Out veil's rects).
        let marks = list
            .commands
            .iter()
            .filter(|q| matches!(q, Command::Quad(q) if q.colors[0] == LADDER_MARK))
            .count();
        assert_eq!(marks, 0);
        // Smaller (a large field cut to lanes under the name's): no names
        // but those attacking or attacked, beside their fields.
        let g = FieldGeometry::placed(390.0 * 3.0, 844.0 * 3.0, 4.0, false, Default::default());
        let f = arrange(12, &g, 4.0, false, 3.0, &keep(&g, 3.0, false)).unwrap();
        assert!(!f.carry.name, "{}", f.lane);
        let mut c = shown(12);
        c.named = vec![3];
        let mut list = DrawList::new();
        draw_fields(&mut list, &c, &f, &Flashes::new(), &Locks::new(), 3.0, &mut FixedMeasure, &mut Memo::default());
        let t = texts(&list);
        let names: Vec<_> = t.iter().filter(|(s, _)| s.starts_with("CPU")).collect();
        assert_eq!(names.len(), 1, "{names:?}");
        assert!(names[0].0.starts_with("CPU 4"));
    }

    /// The slots are chosen by position among the seats shown and say
    /// seats: around a followed competitor (not shown) and the player's
    /// own last, a field shown whole in seat order, the kept seats first
    /// where those that matter take the slots.
    #[test]
    fn the_slots_choose_among_the_seats_shown_and_say_seats() {
        let g = geo(1280.0, 720.0);
        let k = keep(&g, 1.0, false);
        let standing = |i: usize| crate::rivals::Standing {
            life: 1.0 - i as f32 / 200.0,
            ..Default::default()
        };
        // Twelve shown whole: everyone but the followed seat 5, then the
        // player's own (seat 12).
        let shown: Vec<usize> = (0..12).filter(|&s| s != 5).chain([12]).collect();
        let mut f = arrange(shown.len(), &g, 4.0, false, 1.0, &k).unwrap();
        assert!(!f.rotating);
        let mut rivals = crate::rivals::Rivals::default();
        let choosing = Choosing {
            shown: &shown,
            grid: false,
            page: 0,
            pinned: &[],
            time: 3.0,
            reduced: false,
        };
        choose(&mut f, &choosing, &mut rivals, || {
            ((0..11).map(standing).collect(), Some(standing(5)))
        });
        let seats: Vec<usize> = f.slots.iter().map(|s| s.seat).collect();
        assert_eq!(seats, shown);
        // 128 that do not fit, seat 40 followed: the kept seats 41 and 7
        // in the first slots, as seats.
        let shown: Vec<usize> = (0..129).filter(|&s| s != 40).collect();
        let mut f = arrange(shown.len(), &g, 4.0, false, 1.0, &k).unwrap();
        assert!(f.rotating);
        let choosing = Choosing {
            shown: &shown,
            pinned: &[41, 7],
            ..choosing
        };
        choose(&mut f, &choosing, &mut rivals, || {
            ((0..128).map(standing).collect(), Some(standing(40)))
        });
        assert_eq!((f.slots[0].seat, f.slots[1].seat), (41, 7));
        assert!(f.slots.iter().all(|s| s.seat != 40 && s.seat <= 128));
    }

    /// A watched grid past a room's eight (`grid-all-v1`): everyone at
    /// once at a desktop's sizes, at no less than a player's view's
    /// least ([`MINI_LANE_ALL`]), on the screen and apart; pages of as
    /// many as fit (never fewer than eight) only where they cannot (a
    /// phone); Options' "Up to eight" pages of eight. The lanes are
    /// printed (`--nocapture`) for the progress note.
    #[test]
    fn a_watched_grid_shows_everyone_where_they_fit() {
        for (w, h, ratio) in [
            (1280.0, 720.0, 1.0),
            (1920.0, 1080.0, 1.0),
            (2704.0, 1528.0, 1.0),
            (844.0, 390.0, 3.0),
            (390.0, 844.0, 3.0),
        ] {
            let g = geo(w * ratio, h * ratio);
            let k = keep_grid(&g, ratio);
            for n in [8, 24, 48, 73] {
                let f = arrange_grid(n, usize::MAX, &g, 4.0, false, ratio, &k).unwrap();
                let shown = f.slots.len();
                println!(
                    "{w}x{h}: {n} -> lane {:.1}, rows {}, {} a page{}",
                    f.lane,
                    f.rows,
                    shown,
                    f.page.map_or(String::new(), |p| format!(", {} pages", n.div_ceil(p)))
                );
                assert!(!f.rotating);
                if w >= 1280.0 {
                    assert_eq!(f.page, None, "{w}x{h} {n}");
                    assert_eq!(shown, n);
                }
                if n > ROOM_OPPONENTS && f.page.is_none() {
                    assert!(f.lane >= MINI_LANE_ALL - 0.001, "{w}x{h} {n} {}", f.lane);
                }
                if let Some(p) = f.page {
                    assert!(p >= ROOM_OPPONENTS.min(n) && p < n);
                    assert_eq!(p, shown);
                }
                for (i, a) in f.slots.iter().enumerate() {
                    let b = a.bounds();
                    assert!(b[0] >= -0.5 && b[2] <= w * ratio + 0.5, "{w}x{h} {n}");
                    assert!(b[1] >= -0.5 && b[3] <= h * ratio + 0.5, "{w}x{h} {n}");
                    for c in &f.slots[i + 1..] {
                        assert!(!overlaps(a.panel, c.panel), "{w}x{h} {n}");
                    }
                }
                // "Up to eight": pages of a room's eight.
                let eight = arrange_grid(n, ROOM_OPPONENTS, &g, 4.0, false, ratio, &k).unwrap();
                assert!(eight.slots.len() <= ROOM_OPPONENTS);
                assert_eq!(eight.page.is_some(), n > ROOM_OPPONENTS);
            }
        }
    }

    /// The feedback round I's flicker: a watched grid past a page, its
    /// standings moving with every judgment (a step down's life, scores
    /// arriving in batches), keeps each field in its place from frame to
    /// frame; only the watcher's page turns change them.
    #[test]
    fn a_paged_grid_keeps_its_fields_in_place_as_the_standings_move() {
        let g = geo(390.0, 844.0);
        let n = 73;
        let shown: Vec<usize> = (0..n).collect();
        let base = arrange_grid(n, usize::MAX, &g, 4.0, false, 1.0, &keep_grid(&g, 1.0)).unwrap();
        assert!(base.page.is_some(), "a phone's grid of 73 is paged");
        let mut rivals = crate::rivals::Rivals::default();
        let mut last: Option<Vec<usize>> = None;
        for frame in 0..240_usize {
            let mut f = base.clone();
            let choosing = Choosing {
                shown: &shown,
                grid: true,
                page: 0,
                pinned: &[],
                time: frame as f64 / 60.0,
                reduced: false,
            };
            // Everyone's life and score moving, the order turning over.
            let standings: Vec<crate::rivals::Standing> = (0..n)
                .map(|i| crate::rivals::Standing {
                    life: ((i * 7 + frame * 13) % 97) as f32 / 97.0,
                    score: ((i * 31 + frame * 17) % 101) as f64,
                    ..Default::default()
                })
                .collect();
            choose(&mut f, &choosing, &mut rivals, || (standings, None));
            let seats: Vec<usize> = f.slots.iter().map(|s| s.seat).collect();
            if let Some(l) = &last {
                assert_eq!(l, &seats, "frame {frame}");
            }
            last = Some(seats);
        }
    }

    #[test]
    fn pinned_seats_stay_while_the_rest_turn() {
        let g = geo(1280.0, 720.0);
        let k = keep(&g, 1.0, false);
        let mut f = arrange(128, &g, 4.0, false, 1.0, &k).unwrap();
        assert!(f.rotating);
        let every = f64::from(ROTATION_V0.every);
        // A stub's priority: seats 40 and 7 (later: the attacker and the
        // attacked), always in the first slots.
        let pinned = [40, 7];
        let mut windows = Vec::new();
        for turn in 0..4 {
            rotate(
                &mut f,
                128,
                &pinned,
                every * (turn as f64 + 0.5),
                ROTATION_V0,
                false,
            );
            assert_eq!(f.slots[0].seat, 40);
            assert_eq!(f.slots[1].seat, 7);
            assert!(f.slots[2..].iter().all(|s| s.seat != 40 && s.seat != 7));
            windows.push(f.slots[2].seat);
        }
        assert!(windows.windows(2).all(|w| w[0] != w[1]), "{windows:?}");
        // A change darkens the turning slots, never the pinned ones, and
        // not at all under reduced motion; between changes, nothing.
        rotate(&mut f, 128, &pinned, every, ROTATION_V0, false);
        assert_eq!(f.slots[0].dim, 0.0);
        assert!(f.slots[2].dim > 0.9);
        rotate(&mut f, 128, &pinned, every, ROTATION_V0, true);
        assert!(f.slots.iter().all(|s| s.dim == 0.0));
        rotate(&mut f, 128, &pinned, every * 1.5, ROTATION_V0, false);
        assert!(f.slots.iter().all(|s| s.dim == 0.0));
        // The first turn starts without a change.
        rotate(&mut f, 128, &pinned, 0.0, ROTATION_V0, false);
        assert!(f.slots.iter().all(|s| s.dim == 0.0));
        // All fitting: seat order, pins ignored, never moving.
        let mut eight = arrange(8, &g, 4.0, false, 1.0, &k).unwrap();
        rotate(&mut eight, 8, &pinned, every * 3.0, ROTATION_V0, false);
        assert!(eight.slots.iter().enumerate().all(|(i, s)| s.seat == i));
    }

    /// The stars' quads of a draw list: their bounds, `[left, top, right,
    /// bottom]`, over every quad in a star color.
    fn stars_bounds(list: &DrawList) -> Option<[f32; 4]> {
        let colors = ddi_theme::star_colors();
        let mut b: Option<[f32; 4]> = None;
        for c in &list.commands {
            let Command::Quad(q) = c else { continue };
            if !colors.iter().any(|c| c[..3] == q.colors[0][..3]) {
                continue;
            }
            for corner in [
                [q.rect[0], q.rect[1]],
                [q.rect[2], q.rect[1]],
                [q.rect[2], q.rect[3]],
                [q.rect[0], q.rect[3]],
            ] {
                let [x, y] = q.transform.apply(corner);
                let e = b.get_or_insert([x, y, x, y]);
                *e = [e[0].min(x), e[1].min(y), e[2].max(x), e[3].max(y)];
            }
        }
        b
    }

    #[test]
    fn the_level_is_stars_beside_the_name_under_it_or_left_out() {
        // Wide slots: at the name line's end. Narrower: a line of their
        // own. The very smallest: the name alone. Always inside the slot,
        // above its field.
        for (w, h, ratio, n, want) in [
            (1920.0, 1080.0, 1.0, 8, "beside"),
            (2560.0, 1080.0, 1.0, 8, "beside"),
            (1280.0, 720.0, 1.0, 8, "under"),
            (844.0, 390.0, 3.0, 8, "under"),
            (390.0, 844.0, 3.0, 8, "under"),
            (320.0, 568.0, 2.0, 8, "none"),
        ] {
            let g = geo(w * ratio, h * ratio);
            let f = arrange(n, &g, 4.0, false, ratio, &keep(&g, ratio, false)).unwrap();
            let got = match f.stars {
                Stars::Beside(_) => "beside",
                Stars::Under(_) => "under",
                Stars::None => "none",
            };
            assert_eq!(got, want, "{w}x{h} lane {}", f.lane);
            let mut one = shown(n);
            one.opponents.truncate(1);
            let mut list = DrawList::new();
            draw_fields(&mut list, &one, &f, &Flashes::new(), &Locks::new(), ratio, &mut FixedMeasure, &mut Memo::default());
            let slot = f.slots[0];
            match stars_bounds(&list) {
                Some(b) => {
                    assert_ne!(want, "none");
                    assert!(b[0] >= slot.rect[0] - 0.5, "{w}x{h} {b:?} {slot:?}");
                    assert!(
                        b[2] <= slot.rect[0] + slot.rect[2] + 0.5,
                        "{w}x{h} {b:?} {slot:?}"
                    );
                    assert!(b[1] >= slot.rect[1] - 0.5, "{w}x{h} {b:?}");
                    assert!(b[3] <= slot.panel[1] + 0.5, "{w}x{h} {b:?} over its field");
                }
                None => assert_eq!(want, "none"),
            }
        }
        // A person has no level: no stars.
        let g = geo(1280.0, 720.0);
        let f = arrange(2, &g, 4.0, false, 1.0, &keep(&g, 1.0, false)).unwrap();
        let mut people = shown(2);
        for o in &mut people.opponents {
            o.level = None;
        }
        let mut list = DrawList::new();
        draw_fields(&mut list, &people, &f, &Flashes::new(), &Locks::new(), 1.0, &mut FixedMeasure, &mut Memo::default());
        assert!(stars_bounds(&list).is_none());
    }

    #[test]
    fn names_are_cut_to_their_slots_at_the_smallest() {
        let ratio = 3.0;
        let g = geo(390.0 * ratio, 844.0 * ratio);
        let f = arrange(8, &g, 4.0, false, ratio, &keep(&g, ratio, false)).unwrap();
        let mut c = shown(8);
        c.opponents[0].name = "Velvet Metronome".into();
        let mut list = DrawList::new();
        draw_fields(&mut list, &c, &f, &Flashes::new(), &Locks::new(), ratio, &mut FixedMeasure, &mut Memo::default());
        // Every text inside its slot's width.
        for cmd in &list.commands {
            if let Command::Text(t) = cmd {
                let w = FixedMeasure.measure(&t.text, &t.style).advance;
                let x = t.transform.apply([0.0, 0.0])[0];
                assert!(
                    f.slots
                        .iter()
                        .any(|s| x >= s.rect[0] - 0.5 && x + w <= s.rect[0] + s.rect[2] + 0.5),
                    "{:?} at {x} wide {w}",
                    t.text
                );
            }
        }
        assert!(texts(&list).iter().any(|(s, _)| s.ends_with('…')));
    }

    /// A name too long for its room is cut between graphemes, never
    /// inside one: an accent stays on its letter, an emoji whole; the
    /// longest start that fits, "…" alone where none does.
    #[test]
    fn names_are_cut_between_graphemes() {
        let st = TextStyle::new("x", 10.0);
        // FixedMeasure: five pixels a char.
        let cut = |s: &str, room: f32| fitted(&mut FixedMeasure, s, &st, room).0;
        assert_eq!(cut("Short", 25.0), "Short");
        assert_eq!(cut("e\u{301}clair e\u{301}clair", 45.0), "e\u{301}clair…");
        assert_eq!(cut("e\u{301}clair", 15.0), "e\u{301}…");
        assert_eq!(cut("e\u{301}clair", 10.0), "…");
        let astronaut = "\u{1f9d1}\u{200d}\u{1f680}";
        let crew = format!("{astronaut}{astronaut} crew");
        assert_eq!(cut(&crew, 25.0), format!("{astronaut}…"));
        // The spaces before the ellipsis left out.
        assert_eq!(cut("Ab  cdefgh", 25.0), "Ab…");
        let (text, m) = fitted(&mut FixedMeasure, "A long name", &st, 30.0);
        assert_eq!(m.advance, FixedMeasure.measure(&text, &st).advance);
    }

    /// The play's overlay drawn from fixed inputs (the miniatures' words,
    /// marks and flashes, a ladder, a player's own field out, who attacks
    /// whom, with the lines that go under the miniatures, and the attack's
    /// parts), each draw list's commands as text,
    /// hashed with its fractions rounded (`ddi_ui::testing::rounded`: a
    /// link's and a cue's quads are turned by an angle): a change meant to
    /// draw the same keeps every one. (The desktop's offscreen pictures
    /// differ from run to run.)
    #[test]
    fn the_overlay_s_draw_lists_are_pinned() {
        use crate::attack_links::{GridLayout, Layout, Phase};
        use crate::rivals::{Ladder, Standing};
        let names = [
            "CPU 1",
            "Ri\u{301}os N\u{303}andu\u{301} del Mar Bastante Largo",
            "e\u{301}clair e\u{301}clair e\u{301}clair",
            "\u{1f9d1}\u{200d}\u{1f680}\u{1f9d1}\u{200d}\u{1f680} astronauts all the way",
            "Short",
            "A very very long name indeed for a slot",
            "\u{30ac}\u{30ad}\u{30f3}\u{3055}\u{3093}\u{30ac}\u{30ad}\u{30f3}\u{3055}\u{3093}",
            "Zo",
        ];
        let view = |i: usize| OpponentView {
            participant: ParticipantId(i as u64 + 2),
            name: names[i % names.len()].into(),
            level: (i % 3 != 2).then_some((i % 10) as u8 + 1),
            life: (i as f32 * 0.137).fract(),
            out: i % 7 == 3,
            left: false,
            failed: false,
            score: 0.5 + (i as f64 * 0.0123).fract() / 2.0,
            sum: (i % 4 != 1).then_some(5_000_000 + i as i64 * 12_345),
            combo: i as u32 * 7,
            power: None,
        };
        let fnv = |text: &str| {
            text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
            })
        };
        let mut got: Vec<(String, u64)> = Vec::new();
        let link = |attack: u32, seat: usize, outgoing: bool, path: Vec<[f32; 2]>, from| {
            crate::attack_links::Shown {
                attack,
                seat,
                slot: 0,
                outgoing,
                chained: attack.is_multiple_of(2),
                phase: Phase::Pulse,
                line: 0.8,
                pulse: Some(0.4),
                outline: 0.9,
                path,
                from,
            }
        };
        let cue = crate::battle_cue::Cue {
            shocks: 8,
            behind: 3,
            dim: false,
            scale: 0.75,
        };
        for &(n, w, h, ratio, grid) in &[
            (8usize, 1280.0f32, 720.0f32, 1.0f32, false),
            (3, 844.0, 390.0, 3.0, false),
            (8, 390.0, 844.0, 3.0, false),
            (24, 1280.0, 720.0, 1.0, false),
            (72, 1920.0, 1080.0, 1.0, false),
            (12, 1280.0, 720.0, 1.0, true),
        ] {
            let g = geo(w * ratio, h * ratio);
            let keep_out = if grid {
                keep_grid(&g, ratio)
            } else {
                keep(&g, ratio, true)
            };
            let mut fields = if grid {
                arrange_grid(n, usize::MAX, &g, 4.0, false, ratio, &keep_out).unwrap()
            } else {
                arrange_up_to(n, usize::MAX, &g, 4.0, false, ratio, &keep_out).unwrap()
            };
            rotate(&mut fields, n, &[2], 9.9, ROTATION_V0, false);
            let opponents: Vec<OpponentView> = (0..n).map(view).collect();
            let standings: Vec<Standing> = opponents
                .iter()
                .map(|o| Standing {
                    life: o.life,
                    out: o.out,
                    score: o.score,
                    ..Default::default()
                })
                .collect();
            let shown = Shown {
                opponents,
                out: "Out".into(),
                left: ("Left the stage".into(), "Left".into()),
                failed: "Failed".into(),
                won: Some("Last standing".into()),
                cue: Some(("Attack incoming from a rather long way off".into(), 0.6)),
                score: if n.is_multiple_of(2) {
                    ScoreShown::Sum
                } else {
                    ScoreShown::Percent
                },
                label: grid.then(|| "Watching Ri\u{301}os".into()),
                label_key: None,
                label_note: None,
                large: None,
                stale: vec![4],
                ladder: Some((
                    "17 of 73 \u{b7} 41 still in".into(),
                    Ladder::of(&standings, Some(standings[0])),
                )),
                own: Some((5, "Left".into())),
                named: vec![0, 6],
            };
            let flashes: Flashes = (0..fields.slots.len())
                .map(|i| {
                    (0..4)
                        .map(|l| {
                            ((i + l) % 3 == 0).then_some((
                                ddi_engine::rules::Judgement::ALL[(i + l) % 5],
                                0.05 * l as f32,
                            ))
                        })
                        .collect()
                })
                .collect();
            let locks: Locks = (0..fields.slots.len())
                .map(|i| (0..4).map(|l| (i % 5 == l).then_some(1.5)).collect())
                .collect();
            let mut list = DrawList::new();
            let mut memo = Memo::default();
            let drew = draw_fields(
                &mut list,
                &shown,
                &fields,
                &flashes,
                &locks,
                ratio,
                &mut FixedMeasure,
                &mut memo,
            );
            assert!(drew);
            // Drawn again from what it kept: the same.
            let mut again = DrawList::new();
            let m = &mut FixedMeasure;
            draw_fields(&mut again, &shown, &fields, &flashes, &locks, ratio, m, &mut memo);
            assert_eq!(again, list);
            let own = OwnOut {
                panel: [w * ratio * 0.4, 0.0, w * ratio * 0.6, h * ratio],
                mark: "Left the stage and a few more words".into(),
                skip: Some("Press Enter to skip to the results".into()),
                dimmed: n.is_multiple_of(2),
                veil: OUT_VEIL,
            };
            draw_own_out(&mut list, &own, ratio, &mut FixedMeasure);
            let mut links = Vec::new();
            if grid {
                let layout = GridLayout {
                    fields: &fields,
                    size: [w * ratio, h * ratio],
                    span: 4.0,
                    ratio,
                    keep_out: &keep_out,
                };
                for (k, (a, b)) in [(0, 5), (7, 2), (11, 3)].into_iter().enumerate() {
                    let path = layout.path(&fields.slots[a], &fields.slots[b]);
                    let mut l = link(k as u32 + 1, b, true, path, Some(a));
                    l.slot = b;
                    links.push(l);
                }
            } else {
                let layout = Layout {
                    geo: &g,
                    span: 4.0,
                    fields: &fields,
                    ratio,
                    keep_out: &keep_out[..keep_out.len() - 1],
                };
                for (k, slot) in [0, n / 2, n - 1].into_iter().enumerate() {
                    for outgoing in [true, false] {
                        let path = layout.path(&fields.slots[slot], outgoing);
                        let mut l = link(
                            k as u32 * 2 + u32::from(outgoing),
                            slot,
                            outgoing,
                            path,
                            None,
                        );
                        l.slot = slot;
                        links.push(l);
                    }
                }
            }
            crate::attack_links::draw(&mut list, &links, &fields, ratio);
            // The links' lines, which go under the miniatures (the
            // renderer's instances): hashed with the list.
            let mut under = Vec::new();
            crate::attack_links::draw_behind(&mut under, &links, ratio);
            crate::battle_cue::draw(&mut list, &cue, &g, 4.0);
            crate::battle_cue::draw(
                &mut list,
                &crate::battle_cue::Cue { behind: 9, ..cue },
                &fields.slots[0].field,
                4.0,
            );
            crate::battle_cue::draw_policy(
                &mut list,
                "Spread",
                Some("Tab"),
                &g,
                4.0,
                ratio,
                &mut FixedMeasure,
            );
            crate::battle_cue::draw_policy(
                &mut list,
                "Retaliate",
                Some("Back button long"),
                &g,
                4.0,
                ratio,
                &mut FixedMeasure,
            );
            crate::battle_cue::draw_waiting(
                &mut list,
                "Attack waiting",
                &g,
                4.0,
                ratio,
                &mut FixedMeasure,
            );
            let name = format!("{n}-{w}x{h}@{ratio}{}", if grid { "-grid" } else { "" });
            let drawn = format!("{:?}{under:?}", list.commands);
            got.push((name, fnv(&ddi_ui::testing::rounded(&drawn))));
        }
        let want: [(&str, u64); 6] = [
            ("8-1280x720@1", 0xe9ccce3b1d27f936),
            ("3-844x390@3", 0xfddb71b5635ab54e),
            ("8-390x844@3", 0x88f6be15e861cbea),
            ("24-1280x720@1", 0x912732e9b04fe9e5),
            ("72-1920x1080@1", 0x34a1bda23b84f7d),
            ("12-1280x720@1-grid", 0x26f39dcb9711965b),
        ];
        let got_: Vec<(&str, u64)> = got.iter().map(|(n, h)| (n.as_str(), *h)).collect();
        assert_eq!(got_, want, "{got_:#x?}");
    }

    /// The slots' places pinned: every arrangement at every size of the
    /// table (beside a field, with and without the attack warning's
    /// place, up to eight or all; a watched grid; a rotation's seats),
    /// hashed.
    #[test]
    fn arrangements_are_pinned() {
        let fnv = |h: u64, text: &str| {
            text.bytes()
                .fold(h, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
        };
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for (w, hh, ratio) in SIZES {
            for reverse in [false, true] {
                let size = [w * ratio, hh * ratio];
                let g = FieldGeometry::placed(size[0], size[1], 4.0, reverse, Default::default());
                for n in [1, 2, 3, 5, 8, 9, 12, 24, 36, 48, 72, 73, 128] {
                    for attacks in [false, true] {
                        let k = keep(&g, ratio, attacks);
                        for most in [ROOM_OPPONENTS, usize::MAX] {
                            let f = arrange_up_to(n, most, &g, 4.0, reverse, ratio, &k);
                            h = fnv(h, &ddi_ui::testing::rounded(&format!("{f:?}")));
                            if let Some(mut f) = f {
                                rotate(&mut f, n, &[n / 2, 1], 17.9, ROTATION_V0, false);
                                h = fnv(h, &ddi_ui::testing::rounded(&format!("{:?}", f.slots)));
                            }
                        }
                    }
                    for most in [ROOM_OPPONENTS, usize::MAX] {
                        let kg = keep_grid(&g, ratio);
                        let f = arrange_grid(n, most, &g, 4.0, reverse, ratio, &kg);
                        h = fnv(h, &ddi_ui::testing::rounded(&format!("{f:?}")));
                    }
                }
                h = fnv(h, &ddi_ui::testing::rounded(&format!("{:?}", large_slot(3, &g, 4.0))));
            }
        }
        assert_eq!(h, 0x453c_2f4e_600f_c258, "{h:#x}");
    }

    /// Each side's rows' tops (target pixels), from the top.
    fn row_tops(f: &Fields, left: bool) -> Vec<f32> {
        let mut tops: Vec<f32> = Vec::new();
        for s in f.slots.iter().filter(|s| s.left == left) {
            if !tops.iter().any(|t| (t - s.rect[1]).abs() < 0.01) {
                tops.push(s.rect[1]);
            }
        }
        tops.sort_by(f32::total_cmp);
        tops
    }

    /// Round PC (`lined-up-v1`): the miniatures beside the field stand
    /// level, row for row, on the left and on the right, at every size
    /// and count (an odd one's lone slot level with its row, a large
    /// field's and "Up to eight"'s too), whether the touch controls show
    /// or not, clear of the score, the corner's controls, the gauge, the
    /// warning and the status line.
    #[test]
    fn the_two_sides_rows_stand_level() {
        let mut checked = 0;
        for (w, h, ratio) in SIZES {
            for reverse in [false, true] {
                for attacks in [false, true] {
                    let g =
                        FieldGeometry::placed(w * ratio, h * ratio, 4.0, reverse, Default::default());
                    let touch = w < 900.0 && ratio > 1.0;
                    let ks = if touch {
                        vec![keep(&g, ratio, attacks), keep_touch(&g, ratio, attacks)]
                    } else {
                        vec![keep(&g, ratio, attacks)]
                    };
                    for k in &ks {
                        for n in [1, 2, 3, 4, 5, 6, 7, 8, 9, 16, 33, 72] {
                            for most in [ROOM_OPPONENTS, usize::MAX] {
                                let what = format!(
                                    "{w}x{h}@{ratio} reverse {reverse} attacks {attacks} n {n} most {most}"
                                );
                                let Some(f) = arrange_up_to(n, most, &g, 4.0, reverse, ratio, k) else {
                                    continue;
                                };
                                // Every row of the side with fewer rows
                                // level with one of the other's, in a run:
                                // the first ones or the last ones.
                                let (l, r) = (row_tops(&f, true), row_tops(&f, false));
                                let (fewer, more) = if l.len() <= r.len() { (&l, &r) } else { (&r, &l) };
                                if !fewer.is_empty() {
                                    let from = more
                                        .iter()
                                        .position(|t| (t - fewer[0]).abs() < 0.01)
                                        .unwrap_or_else(|| panic!("{what}: {l:?} {r:?}"));
                                    assert!(from == 0 || from + fewer.len() == more.len(), "{what}: {l:?} {r:?}");
                                    for (a, b) in fewer.iter().zip(&more[from..]) {
                                        assert!((a - b).abs() < 0.01, "{what}: {l:?} {r:?}");
                                    }
                                }
                                for s in &f.slots {
                                    let b = ltrb(s.rect);
                                    for k in k.iter() {
                                        assert!(!overlaps(b, *k), "{what}: {b:?} over {k:?}");
                                    }
                                }
                                if n <= ROOM_OPPONENTS {
                                    sound(&f, &g, k, reverse, &what);
                                }
                                // The status line and the ladder clear of
                                // every slot.
                                for s in &f.slots {
                                    let b = ltrb(s.rect);
                                    assert!(!overlaps(b, ltrb(f.status)), "{what}: the status");
                                    if let Some(l) = f.ladder {
                                        assert!(!overlaps(b, ltrb(l)), "{what}: the ladder");
                                    }
                                }
                                checked += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(checked > 400, "{checked}");
        // Three at 1280×720: two on the left, one on the right, level
        // with the left's first row (once between the left's two).
        let g = geo(1280.0, 720.0);
        let k = keep(&g, 1.0, true);
        let f = arrange(3, &g, 4.0, false, 1.0, &k).unwrap();
        let (l, r) = (row_tops(&f, true), row_tops(&f, false));
        assert_eq!(r.len(), 1);
        assert!(l.iter().any(|t| (t - r[0]).abs() < 0.01), "{l:?} {r:?}");
        // A phone held upright, where the score pushed the right side's
        // three hundred pixels down before.
        let g = geo(390.0 * 3.0, 844.0 * 3.0);
        let f = arrange(3, &g, 4.0, false, 3.0, &keep(&g, 3.0, false)).unwrap();
        assert_eq!(row_tops(&f, true)[0], row_tops(&f, false)[0]);
    }

    /// The play's keep-outs on a phone whose touch controls show (the
    /// Buttons, under the thumbs), as a stage's frame makes them.
    fn keep_touch(g: &FieldGeometry, ratio: f32, attacks: bool) -> Vec<[f32; 4]> {
        let (w, h) = (g.width / ratio, g.height / ratio);
        let field = [g.left / ratio, (g.left + g.arrow * 4.0) / ratio];
        let place = ddi_ui::touch_controls::Screen::new([w, h], [0.0; 4]).with_field(field);
        let c = ddi_ui::touch_controls::plan(
            &ddi_chart::Layout::dance_single(),
            place,
            Default::default(),
        )
        .unwrap();
        let mut k = hud_keep_out(g, 4.0);
        k.push(controls(g, ratio));
        k.extend(c.groups.iter().map(|grp| grp.map(|v| v * ratio)));
        if attacks {
            k.push(crate::battle_cue::place(g, 4.0));
        }
        k
    }

    /// The lanes a stage's miniatures have, and how far its two sides'
    /// rows are from level (the largest difference between the tops of
    /// a row on the left and the same row on the right, logical pixels),
    /// for round PC's table: `cargo test -p ddi-shell --lib
    /// print_the_lane_table -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn print_the_lane_table() {
        let tops = |f: &Fields, left: bool, ratio: f32| -> Vec<f32> {
            let ys: std::collections::BTreeSet<i64> = f
                .slots
                .iter()
                .filter(|s| s.left == left)
                .map(|s| (s.rect[1] / ratio * 10.0).round() as i64)
                .collect();
            ys.into_iter().map(|y| y as f32 / 10.0).collect()
        };
        for (w, h, ratio, touch) in [
            (1280.0, 720.0, 1.0, false),
            (1920.0, 1080.0, 1.0, false),
            (2560.0, 1080.0, 1.0, false),
            (3440.0, 1440.0, 1.0, false),
            (1024.0, 768.0, 1.0, false),
            (844.0, 390.0, 3.0, false),
            (844.0, 390.0, 3.0, true),
            (390.0, 844.0, 3.0, false),
            (390.0, 844.0, 3.0, true),
        ] {
            for reverse in [false, true] {
                for attacks in [false, true] {
                    let g = FieldGeometry::placed(w * ratio, h * ratio, 4.0, reverse, Default::default());
                    let k = if touch {
                        keep_touch(&g, ratio, attacks)
                    } else {
                        keep(&g, ratio, attacks)
                    };
                    let mut line = format!(
                        "{w}x{h}@{ratio}{} {} {}:",
                        if touch { " touch" } else { "" },
                        if reverse { "reverse" } else { "normal" },
                        if attacks { "attacks" } else { "no-attacks" }
                    );
                    for n in [1, 2, 3, 4, 6, 8, 16, 72] {
                        let Some(f) = arrange(n, &g, 4.0, reverse, ratio, &k) else {
                            line += &format!(" {n}=none");
                            continue;
                        };
                        let (l, r) = (tops(&f, true, ratio), tops(&f, false, ratio));
                        // Each row of the side with fewer rows from the
                        // nearest of the other's.
                        let (fewer, more) = if l.len() <= r.len() { (&l, &r) } else { (&r, &l) };
                        let off = fewer
                            .iter()
                            .map(|a| more.iter().map(|b| (a - b).abs()).fold(f32::MAX, f32::min))
                            .fold(0.0_f32, f32::max);
                        line += &format!(
                            " {n}={}{}{}",
                            f.lane,
                            if f.slots.len() < n { format!("({})", f.slots.len()) } else { String::new() },
                            if off > 0.05 { format!("~{off:.0}") } else { String::new() }
                        );
                    }
                    println!("{line}");
                }
            }
        }
    }
}
