//! Turns an engine [`Frame`] into sprite instances and HUD text.
//!
//! Geometry is derived from the target size every frame: the note field is
//! centered (or on a side, [`RenderOptions::place`]), one lane is one arrow wide, and one "arrow height" of engine
//! distance is one arrow of pixels (x-mod 1 = one arrow per beat).

use ddi_chart::{Color, Glyph, Layout};
use ddi_engine::FieldPlace;
use ddi_engine::frame::{Frame, JudgementFlash, NoteSprite, SpriteKind};
use ddi_engine::rules::colors::Palette;
use ddi_engine::rules::{JudgeNames, Judgement};

use crate::noteskin::{LayerPart, NoteLayer};
use crate::sprite::{GLYPH_QUAD, HOLD_TAIL, Instance, Paint, Shape};
use crate::text::{Align, TextItem};
use crate::textured::TexQuad;

pub use crate::note_colors::{ColorScheme, Gradient, quantization_color};

/// A built-in arrow's width, in lanes (Infinito's).
pub const ARROW_WIDTH: f32 = 0.83;

/// The built-in receptors' and long notes' opacity.
const RECEPTOR_ALPHA: f32 = 0.9;
const LONG_ALPHA: f32 = 0.95;

/// What the field is drawn on (its notes are Infinito's, decision 80).
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub background: wgpu::Color,
}

impl Default for Skin {
    fn default() -> Skin {
        Skin {
            background: wgpu::Color {
                r: ddi_actor::background::GROUND[0] as f64,
                g: ddi_actor::background::GROUND[1] as f64,
                b: ddi_actor::background::GROUND[2] as f64,
                a: 1.0,
            },
        }
    }
}

/// A Fantastic outside ITG FA+'s 15 ms window (Simply Love's white one;
/// the theme's `Judgement.W1White`).
pub const W1_OUTSIDE_W0: [f32; 4] = ddi_engine::rules::colors::STEPMANIA.tiers[0];

/// A stray press counted against the play (`JudgementFlash::boo`, DDI's
/// Boo): beside Miss's red, toward pink (the theme's `Judgement.Boo`).
pub const BOO_COLOR: [f32; 4] = ddi_engine::rules::colors::DDI.boo;

/// What a judgment being shown is called and its color: a Boo's word in
/// its own color where the ruleset names one; a tap's early or late word
/// of its tier where the ruleset has them (DDI), W0's own, else the
/// tier's name, in the tier's color from the ruleset's set
/// ([`JudgeNames::palette`]; a W1 outside an FA+ window white).
pub fn judgement_word<'a>(names: &'a JudgeNames, flash: &JudgementFlash) -> (&'a str, [f32; 4]) {
    if flash.boo {
        return (
            names.boo.as_deref().unwrap_or(""),
            names.boo_color.unwrap_or(names.palette.colors().boo),
        );
    }
    // ITG FA+: a Fantastic outside the 15 ms window is a white one; DDI's
    // W0 and W1 are its two whites.
    let color = names.color(flash.judgement, flash.w0);
    // DDI: the early or the late word of the tier, W0's own.
    let label = if names.early.is_some() {
        names.word(flash.judgement, flash.delta_seconds, flash.w0 == Some(true))
    } else {
        names.name(flash.judgement)
    };
    (label, color)
}

/// A tier's color in StepMania's set (every ruleset's but DDI's).
pub fn judgement_color(j: Judgement) -> [f32; 4] {
    tier_color(Palette::StepMania, j)
}

/// A tier's color in `palette`, where whether a W1 was inside a W0
/// window is not known (a receptor's flash: DDI's both white).
pub fn tier_color(palette: Palette, j: Judgement) -> [f32; 4] {
    palette.colors().color(j, None)
}

/// How bright a receptor's flash of tier `j` is drawn under `palette`:
/// DDI's are the plan's strengths ("Hit effects": W4 dimmer, W5 and Miss
/// none); StepMania's set flashes every tier alike, as it always has.
pub fn flash_strength(palette: Palette, j: Judgement) -> f32 {
    match (palette, j) {
        (Palette::StepMania, _) => 1.0,
        (Palette::Ddi, Judgement::W4) => 0.6,
        (Palette::Ddi, Judgement::W5 | Judgement::Miss) => 0.0,
        (Palette::Ddi, _) => 1.0,
    }
}

/// The highest a lifted receptors' row goes ([`FieldGeometry::lifted`]),
/// as a share of the screen's height from the top: two fifths of the
/// screen are left to read the notes in whatever the controls cover (a
/// pad under the field takes half the screen's height at most, so it is
/// never reached by today's controls).
pub const RECEPTOR_LIFT_MOST: f32 = 0.4;

/// Pixel geometry of the note field for a given target size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FieldGeometry {
    pub arrow: f32,
    pub left: f32,
    pub receptor_y: f32,
    /// Sign applied to engine distance (arrow heights above the receptor,
    /// positive = not yet reached) to get a pixel offset in y-down space:
    /// +1 in normal scroll (receptors at the top, notes below them travel
    /// up), -1 in reverse (receptors at the bottom, notes above travel down).
    pub direction: f32,
    pub width: f32,
    pub height: f32,
}

impl FieldGeometry {
    /// Geometry for a field `span` lane widths wide (see [`field_span`]),
    /// centered.
    pub fn new(width: f32, height: f32, span: f32, reverse: bool) -> FieldGeometry {
        FieldGeometry::placed(width, height, span, reverse, FieldPlace::Center)
    }

    /// [`FieldGeometry::new`] with the field at `place`: a side's field
    /// is centered on that half of the screen, as StepMania places a
    /// player's, but never nearer the edge than the arrow's width the
    /// size leaves (where the screen has room for so much).
    pub fn placed(
        width: f32,
        height: f32,
        span: f32,
        reverse: bool,
        place: FieldPlace,
    ) -> FieldGeometry {
        let by_height = height / 10.0;
        let by_width = width / (span + 2.0);
        let arrow = by_height.min(by_width).clamp(24.0, 160.0);
        let field_w = arrow * span;
        let centered = (width - field_w) / 2.0;
        let margin = arrow.min(centered.max(0.0));
        let wanted = width * place.center() - field_w / 2.0;
        let left = match place.center().total_cmp(&0.5) {
            std::cmp::Ordering::Less => wanted.max(margin).min(centered),
            std::cmp::Ordering::Equal => centered,
            std::cmp::Ordering::Greater => wanted.min(width - field_w - margin).max(centered),
        };
        let (receptor_y, direction) = if reverse {
            (height - arrow * 1.5, -1.0)
        } else {
            (arrow * 1.5, 1.0)
        };
        FieldGeometry {
            arrow,
            left,
            receptor_y,
            direction,
            width,
            height,
        }
    }

    /// This field under Reverse with its receptors' row lifted, where
    /// `floor` is given, so that the row (half an arrow below its middle)
    /// stays above it: round DE's receptors above a touch screen's
    /// controls on an upright screen ([`RenderOptions::receptor_floor`]).
    /// Never higher than [`RECEPTOR_LIFT_MOST`] of the height from the
    /// top; nothing changes in normal scroll or without a floor.
    pub fn lifted(self, floor: Option<f32>) -> FieldGeometry {
        match floor {
            Some(floor) if self.direction < 0.0 => {
                let highest = self.height * RECEPTOR_LIFT_MOST;
                let y = (floor - self.arrow * 0.5).max(highest);
                FieldGeometry {
                    receptor_y: self.receptor_y.min(y),
                    ..self
                }
            }
            _ => self,
        }
    }

    /// How far the receptors' row was lifted ([`FieldGeometry::lifted`]),
    /// in pixels; 0 where it is where it always was.
    pub fn lift(&self) -> f32 {
        if self.direction < 0.0 {
            (self.height - self.arrow * 1.5 - self.receptor_y).max(0.0)
        } else {
            0.0
        }
    }

    /// The field's middle down the screen: where the judgment and the
    /// combo are placed from (the screen's middle; with the receptors'
    /// row lifted, the middle of the field above where the row stands as
    /// it always stands from the screen's foot, so the two follow it).
    pub fn middle(&self) -> f32 {
        (self.height - self.lift()) / 2.0
    }

    pub fn lane_x(&self, column: f32) -> f32 {
        self.left + (column + 0.5) * self.arrow
    }

    /// The middle of the field, `span` lane widths wide (as made).
    pub fn center_x(&self, span: f32) -> f32 {
        self.left + self.arrow * span / 2.0
    }

    /// Screen y for an engine distance in arrow heights.
    pub fn y(&self, arrows: f32) -> f32 {
        self.receptor_y + arrows * self.arrow * self.direction
    }

    /// [`FieldGeometry::direction`] of a lane with this scroll sign (a
    /// Dancing☆Onigiri lower-row lane scrolls the other way).
    pub fn lane_direction(&self, scroll_sign: i8) -> f32 {
        if scroll_sign < 0 {
            -self.direction
        } else {
            self.direction
        }
    }

    /// Receptor y of a lane with this scroll sign: at the top when its
    /// notes travel up, at the bottom when they travel down.
    pub fn lane_receptor_y(&self, scroll_sign: i8) -> f32 {
        // A lane scrolling the other way has its receptors at the other end.
        if self.lane_direction(scroll_sign) == self.direction {
            self.receptor_y
        } else {
            self.height - self.receptor_y
        }
    }

    /// Screen y of a lane's note at an engine distance in arrow heights.
    pub fn lane_y(&self, scroll_sign: i8, arrows: f32) -> f32 {
        self.lane_receptor_y(scroll_sign) + arrows * self.arrow * self.lane_direction(scroll_sign)
    }
}

#[derive(Default)]
pub struct SceneOutput {
    pub instances: Vec<Instance>,
    pub text: Vec<TextItem>,
    /// A noteskin's quads.
    pub quads: Vec<TexQuad>,
    /// The order the two kinds are drawn in.
    pub order: Vec<Segment>,
    /// The miniatures' parts of their run of quads, one a miniature, in
    /// order ([`add_miniatures`]): what each drew, which the renderer may
    /// interleave where they touch no pixel in common (`crate::batching`).
    pub parts: Vec<std::ops::Range<u32>>,
}

/// A run of the scene's drawing.
#[derive(Clone, Debug, PartialEq)]
pub enum Segment {
    Sprites(std::ops::Range<u32>),
    Quads(std::ops::Range<u32>),
    /// The layer over the backdrop (the room host's chat,
    /// `BackgroundPipeline::draw_overlay`) drawn here instead: over a
    /// work's back layers (round TW4) and the dancing hand (2026-11-21),
    /// under the field filter and the field.
    Overlay,
}

/// Cuts the scene into runs as drawing switches between the procedural
/// sprites and a noteskin's quads.
#[derive(Default)]
struct Order {
    segments: Vec<Segment>,
    sprites: u32,
    quads: u32,
}

impl Order {
    fn sprites(&mut self, end: usize) {
        let end = end as u32;
        if end > self.sprites {
            self.segments.push(Segment::Sprites(self.sprites..end));
            self.sprites = end;
        }
    }

    fn quads(&mut self, end: usize) {
        let end = end as u32;
        if end > self.quads {
            self.segments.push(Segment::Quads(self.quads..end));
            self.quads = end;
        }
    }
}

/// The built-in mine's tint for a multiplayer battle's shock (the
/// attack's violet, as the power bar's).
pub const SHOCK_TINT: [f32; 4] = [0.72, 0.52, 1.0, 1.0];

/// Which part of the built-in skin a note is.
fn layer_part(kind: &SpriteKind) -> LayerPart {
    match kind {
        SpriteKind::Tap | SpriteKind::Dummy => LayerPart::Tap,
        SpriteKind::Lift => LayerPart::Lift,
        SpriteKind::Fake => LayerPart::Fake,
        SpriteKind::Mine | SpriteKind::Shock => LayerPart::Mine,
        SpriteKind::HoldHead { .. } => LayerPart::Hold,
        SpriteKind::RollHead { .. } => LayerPart::Roll,
    }
}

/// Which part of the built-in skin a note's head is (a hold's head is
/// drawn apart from its body).
fn head_part(kind: &SpriteKind) -> LayerPart {
    match kind {
        SpriteKind::HoldHead { .. } => LayerPart::HoldHead,
        SpriteKind::RollHead { .. } => LayerPart::RollHead,
        other => layer_part(other),
    }
}

/// Per-frame presentation switches that are not part of the skin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RenderOptions {
    /// Receptors at the bottom, notes travel down.
    pub reverse: bool,
    /// Where the field sits across the screen.
    pub place: FieldPlace,
    /// Freeze HUD texture and palette; suppress pop and spatial life tweens.
    pub reduced_motion: bool,
    /// Host seconds for HUD transitions, independent of music rate.
    /// Offline callers may omit this to use the frame clock.
    pub hud_time: Option<f64>,
    /// Draw receptors and HUD but no notes (audio-only calibration; the
    /// app also holds the frame's beat at 0 then).
    pub hide_notes: bool,
    /// Show the signed timing error of the last hit under the judgement.
    pub show_deltas: bool,
    /// Progress of a cancel gesture in 0..=1 (0 = none); draws the "hold to
    /// quit" hint.
    pub cancel_progress: f32,
    /// The quit hint shown with it; empty for the keyboard's.
    pub cancel_hint: &'static str,
    /// The gesture is the restart's (R or `\`), not the quit's.
    pub restarting: bool,
    /// Perceived brightness of the background images, `0..=1` (0 = off).
    pub background: f32,
    /// Which background images to show this frame.
    pub backdrop: crate::background::Backdrop,
    /// The shape (width over height) backgrounds are fitted into, centered,
    /// above the persistent blurred base; `None`: the whole screen.
    pub frame_aspect: Option<f32>,
    /// Visual entrance only; None is settled, fully sharp play.
    pub background_reveal: Option<ddi_actor::background::Reveal>,
    /// How notes are colored (an explicit chart color still wins).
    pub note_colors: ColorScheme,
    /// Draw notes in the colors a chart gives them (Dancing☆Onigiri
    /// works); otherwise every note follows `note_colors`.
    pub chart_colors: bool,
    /// Darkening behind the lanes, `0..=1` of perceived brightness removed
    /// (0 = none). [`crate::Renderer::render`] draws it only over a
    /// background (the backdrop's pictures at a brightness above 0, a
    /// work's back layers, a song's scripts): over the plain ground alone
    /// the lanes and the screen around them are one color.
    pub field_filter: f32,
    /// Draw only the field (receptors, holds, notes, explosions: a
    /// noteskin's, or the built-in arrows where it has none), as placed by
    /// this geometry, over the clear color (a skin's preview).
    pub preview: Option<Preview>,
    /// With [`RenderOptions::preview`], the play's HUD too (its gauge,
    /// judgment, combo and score), placed around the preview's geometry as
    /// a play places it around its field: a Settings scene's picture
    /// (`crate::field_preview::FieldPreview::draw_scene`).
    pub preview_hud: bool,
    /// The ghost: how far the score is ahead of (or behind) the chart's
    /// best play at the same point, drawn under the score.
    pub ghost: Option<ScoreDelta>,
    /// A DDI score (`ScoreView::ddi`) shown as its percent, not as its
    /// score (the player's Score display).
    pub ddi_percent: bool,
    /// How the HUD's score counts toward the play's (the theme's
    /// `Count.Score.*`, round AN); `None`, or under reduced motion: the
    /// play's own at once. Drawing only.
    pub score_count: Option<ddi_actor::count::CountTiming>,
    /// Draw no HUD (no gauge, judgment, combo or score): the field over
    /// its background alone, a chooser's still of the field preview
    /// (`ddi_shell::stills`).
    pub no_hud: bool,
    /// Draw no field and no HUD of the play's own: the background, then
    /// the miniatures alone (with their own gauges and combos), the quit
    /// button and the quit's hint. A watched stage's grid
    /// (`ddi_shell::opponents::arrange_grid`): everyone's fields over the
    /// whole screen, nobody's large.
    pub no_field: bool,
    /// A stage's opponents' fields beside the play: a room of nine's
    /// eight at most (`ddi_shell::opponents::arrange_up_to`), not every
    /// one that fits.
    pub opponents_up_to_eight: bool,
    /// Under Reverse, the height (target pixels) the receptors' row stays
    /// above ([`FieldGeometry::lifted`]): set by the play's view where a
    /// touch screen's controls show on an upright screen (round DE), so
    /// that thumbs never cover where notes are judged; none elsewhere.
    pub receptor_floor: Option<f32>,
}

impl RenderOptions {
    /// The play's field on a `width` by `height` target, `span` lanes
    /// wide: placed as these options say, its receptors lifted where
    /// they say ([`RenderOptions::receptor_floor`]).
    pub fn field(&self, width: f32, height: f32, span: f32) -> FieldGeometry {
        FieldGeometry::placed(width, height, span, self.reverse, self.place)
            .lifted(self.receptor_floor)
    }

    /// A calibration test's field: plain (no background, no filter),
    /// each hit's error shown, the notes hidden in the sound-only test.
    pub fn for_calibration(&mut self, hide_notes: bool) {
        self.background = 0.0;
        self.field_filter = 0.0;
        self.hide_notes = hide_notes;
        self.show_deltas = true;
    }
}

/// A score's lead over another ([`RenderOptions::ghost`]), as the
/// ruleset scores: percentage points (0.42 is "+0.42%"), or points
/// (money, EX).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ScoreDelta {
    Percent(f32),
    Points(i64),
}

impl ScoreDelta {
    /// "+0.42%", "-1230", "+0.00%" (ASCII signs: the HUD's font is a
    /// subset).
    pub fn text(self) -> String {
        let (v, s) = match self {
            ScoreDelta::Percent(p) => (p as f64, format!("{:.2}%", p.abs())),
            ScoreDelta::Points(n) => (n as f64, n.unsigned_abs().to_string()),
        };
        let zero = s
            .trim_end_matches('%')
            .chars()
            .all(|c| c == '0' || c == '.');
        if v < 0.0 && !zero {
            format!("-{s}")
        } else {
            format!("+{s}")
        }
    }

    fn behind(self) -> bool {
        match self {
            ScoreDelta::Percent(p) => p < -0.005,
            ScoreDelta::Points(n) => n < 0,
        }
    }
}

/// [`RenderOptions::preview`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preview {
    pub geometry: FieldGeometry,
    /// The receptors too, not only the notes.
    pub receptors: bool,
}

/// A note's color under Hidden/Sudden: hidden notes show only their white
/// glow, visible ones are tinted towards white by it (StepMania draws the
/// glow as a white overlay of that opacity).
fn glowing(color: [f32; 4], note: &NoteSprite) -> [f32; 4] {
    let g = note.glow.clamp(0.0, 1.0);
    if note.alpha <= 0.0 {
        return [1.0, 1.0, 1.0, color[3] * g];
    }
    let mut c = color;
    for k in c.iter_mut().take(3) {
        *k += (1.0 - *k) * g;
    }
    c[3] *= note.alpha;
    c
}

/// O.K. and N.G.: as StepMania 5.1's `_fallback` theme animates its
/// `HoldJudgment` (`HoldJudgmentHeldCommand`, `HoldJudgmentLetGoCommand`,
/// in its 480-line screen where an arrow is 64): kept, it pops from 1.25
/// to its size in 0.3 s; dropped, it sinks 20 units over 0.8 s; both stay
/// 0.5 s, then go in 0.1 s (StepMania squashes it to half its height and
/// twice its width meanwhile; text here fades). The time it shows is the
/// engine's ([`ddi_engine::frame::HELD_SECONDS`]).
pub struct HoldLook {
    pub size: f32,
    /// Down the screen, in arrow sizes.
    pub dy: f32,
    pub alpha: f32,
}

impl HoldLook {
    pub fn at(held: bool, age: f32) -> HoldLook {
        let (settle, end) = if held { (0.3, 0.9) } else { (0.8, 1.4) };
        let alpha = (1.0 - (age - (end - 0.1)).max(0.0) / 0.1).clamp(0.0, 1.0);
        let t = (age / settle).clamp(0.0, 1.0);
        if held {
            HoldLook {
                size: 1.25 - 0.25 * t,
                dy: 0.0,
                alpha,
            }
        } else {
            HoldLook {
                size: 1.0,
                dy: (-10.0 + 20.0 * t) / 64.0,
                alpha,
            }
        }
    }
}

/// O.K.'s color (a pale gold, `#ffd666`) and N.G.'s (a pale red,
/// `#ff6e6e`).
pub const HELD_COLOR: [f32; 4] = [1.0, 0.84, 0.4, 1.0];
pub const LET_GO_COLOR: [f32; 4] = [1.0, 0.43, 0.43, 1.0];

/// The holds' and shocks' outcomes, under the ruleset's names: over each
/// lane, 54 units (of an arrow's 64) past the receptor towards the
/// field's middle (`HoldJudgmentYStandard` −90 against the receptors'
/// −144, and the same mirrored under Reverse), centered there and no wider
/// than the lane; or Dancing☆Onigiri's freeze judgement, still, two
/// arrows right of the tap judgement and 1.4 below it (`mainWindow.js`
/// places it 100 px right and 70 px below in its 50 px arrows), as large.
fn hold_judgements(
    frame: &Frame,
    layout: &Layout,
    geo: &FieldGeometry,
    names: &JudgeNames,
    judgement: (f32, f32, f32),
    text: &mut Vec<TextItem>,
) {
    use ddi_engine::frame::HoldPlace;
    let a = geo.arrow;
    for f in &frame.holds.flashes {
        let label = if f.held { &names.held } else { &names.let_go };
        if label.is_empty() {
            continue;
        }
        let mut color = if f.held { HELD_COLOR } else { LET_GO_COLOR };
        let (x, y, size) = match frame.holds.place {
            HoldPlace::None => continue,
            HoldPlace::Lanes => {
                let Some(lane) = layout.lanes.get(usize::from(f.lane)) else {
                    continue;
                };
                let look = HoldLook::at(f.held, f.age);
                if look.alpha <= 0.0 {
                    continue;
                }
                color[3] *= look.alpha;
                let ry = geo.lane_receptor_y(lane.scroll_sign);
                let inward = if ry < geo.middle() { 1.0 } else { -1.0 };
                let y = ry + inward * a * 54.0 / 64.0 + look.dy * a;
                // About the width of a lane (StepMania's graphic is 64 by
                // 32), never wider, so neighbours never run together.
                let rest = (a * 0.4).max(11.0).min(fit_width(label, a * 0.9));
                (geo.lane_x(lane.column), y, popped(rest, rest * look.size))
            }
            HoldPlace::Centre => {
                let (jx, jy, jsize) = judgement;
                (jx + a * 2.0, jy + a * 1.4, jsize)
            }
        };
        // `y` is the line's middle; a run is placed by its top, its line
        // 1.2 times its size.
        text.push(TextItem {
            text: label.clone(),
            x,
            y: y - size * 0.6,
            size,
            color,
            align: Align::Center,
            weight: 800,
        });
    }
}

/// The largest size `label` fits `width` at: the HUD's face is monospaced,
/// half an em a character, wide ones (CJK) a whole em.
fn fit_width(label: &str, width: f32) -> f32 {
    let ems: f32 = label
        .chars()
        .map(|c| if (c as u32) < 0x1100 { 0.5 } else { 1.0 })
        .sum();
    if ems > 0.0 {
        width / ems
    } else {
        f32::INFINITY
    }
}

/// The touch screens' quit button (hold or double-tap it to quit, as
/// Escape): its middle and radius in the target's pixels, `ratio` of them
/// to a CSS pixel; 44 CSS pixels across, kept 8 in from the edges and the
/// safe area (`inset`: top, right, bottom, left, CSS pixels). In the left
/// margin beside the field when the field leaves room for it there, else
/// at the left edge; at the end away from the receptors (the bottom in
/// normal scroll, the top under Reverse; halfway down when the layout
/// has receptors at both ends), so a finger at the receptors never meets
/// it.
pub fn quit_button(geo: &FieldGeometry, layout: &Layout, ratio: f32, inset: [f32; 4]) -> [f32; 3] {
    let (r, m) = (22.0 * ratio, 8.0 * ratio);
    let [top, _, bottom, left] = inset.map(|v| v.max(0.0) * ratio);
    let mid = geo.height / 2.0;
    let rows = |above: bool| {
        layout
            .lanes
            .iter()
            .any(|l| (geo.lane_receptor_y(l.scroll_sign) < geo.middle()) == above)
    };
    let (at_top, at_bottom) = (rows(true), rows(false));
    let y = match (at_top, at_bottom) {
        (true, false) => geo.height - bottom.max(m) - r,
        (false, true) | (false, false) => top.max(m) + r,
        (true, true) => mid,
    };
    // Beside the field when it leaves room, else at the edge.
    let x = left.max(m) + r;
    let x = if geo.left - m >= x + r {
        (geo.left / 2.0).max(x)
    } else {
        x
    };
    [x, y, r]
}

/// The life gauge, score and watermark bounds, `[left, top, right, bottom]`
/// in target pixels: what lyrics keep clear of.
pub fn hud_areas(geo: &FieldGeometry, span: f32) -> Vec<[f32; 4]> {
    let [x, y, w, h] = crate::hud::life_rect(geo, span);
    let [mx, my, mw, mh] = crate::hud::mark_rect(geo);
    let size = (32.0 * crate::hud::scale(geo)).max(14.0);
    let right = geo.width - 24.0 * crate::hud::scale(geo);
    vec![
        [x, y, x + w, y + h],
        [
            right - 10.0 * 0.5 * size,
            55.0 * crate::hud::scale(geo),
            right,
            55.0 * crate::hud::scale(geo) + size * 1.8,
        ],
        [mx, my, mx + mw, my + mh],
    ]
}

/// The watermark's bounds alone ([`hud_areas`]' last), `[left, top, right,
/// bottom]` in target pixels.
pub fn watermark_area(geo: &FieldGeometry) -> [f32; 4] {
    let [x, y, w, h] = crate::hud::mark_rect(geo);
    [x, y, x + w, y + h]
}

/// The battle's power bar over the field `geo` (`span` lanes wide) and the
/// life gauge under it, `[left, top, width, height]` each, in target
/// pixels: where the HUD draws them (`crate::hud`).
pub fn power_and_life(geo: &FieldGeometry, span: f32) -> ([f32; 4], [f32; 4]) {
    let life = crate::hud::life_rect(geo, span);
    (crate::hud::power_rect(life), life)
}

/// A miniature's power bar and the life gauge under it, `[left, top,
/// width, height]` each, in target pixels: on its field `geo` (`span`
/// lanes wide) whose band is `panel` (`[left, top, right, bottom]`),
/// where the HUD draws them (`crate::hud`'s miniatures).
pub fn miniature_power_and_life(
    geo: &FieldGeometry,
    panel: [f32; 4],
    span: f32,
) -> ([f32; 4], [f32; 4]) {
    let life = crate::hud::mini_life_rect(geo, panel[1], span);
    (crate::hud::power_rect(life), life)
}

/// The tap judgment's place across the field `geo` (`span` lanes wide),
/// `[left, top, right, bottom]` in target pixels, shown or not: its
/// line at its largest (its pop), where `draw` puts it.
pub fn judgement_area(geo: &FieldGeometry, span: f32) -> [f32; 4] {
    let a = geo.arrow;
    let size = (38.0 * crate::hud::scale(geo)).max(16.0);
    let top = geo.middle() - a * 1.1;
    [geo.left, top, geo.left + a * span, top + size * 1.15 * 1.2]
}

/// The receptor rows and the lanes' approach near them, `[left, top,
/// right, bottom]` in the target's px, across the field: each row's
/// receptors (half an arrow either side of their middle, a little more)
/// and an arrow's height of the approach on the side the notes come from:
/// what lyrics never cover.
pub fn receptor_areas(geo: &FieldGeometry, layout: &Layout) -> Vec<[f32; 4]> {
    receptor_rows(geo, layout).collect()
}

/// [`receptor_areas`] one by one: a frame asks for them, and a lane's
/// receptors lie at one of two places ([`FieldGeometry::lane_receptor_y`]),
/// so there are two rows at most.
pub(crate) fn receptor_rows(
    geo: &FieldGeometry,
    layout: &Layout,
) -> impl Iterator<Item = [f32; 4]> {
    let a = geo.arrow;
    let span = field_span(layout);
    let (x0, x1) = (geo.left - a * 0.2, geo.left + a * span + a * 0.2);
    let middle = geo.middle();
    let mut rows = [None::<f32>; 2];
    for l in &layout.lanes {
        let y = geo.lane_receptor_y(l.scroll_sign);
        if !rows.iter().flatten().any(|r| (r - y).abs() < 0.5)
            && let Some(free) = rows.iter_mut().find(|r| r.is_none())
        {
            *free = Some(y);
        }
    }
    rows.into_iter().flatten().map(move |y| {
        if y < middle {
            [x0, y - a * 0.6, x1, y + a]
        } else {
            [x0, y - a, x1, y + a * 0.6]
        }
    })
}

/// Draws the quit button ([`quit_button`]) over everything else: a dark
/// disc with a light rim and a ✕.
pub fn add_quit_button(scene: &mut SceneOutput, [x, y, r]: [f32; 3]) {
    let start = scene.instances.len() as u32;
    scene.instances.push(Instance::new(
        [x, y],
        [r * 2.0, r * 2.0],
        Shape::Circle,
        [1.0, 1.0, 1.0, 0.3],
    ));
    let rim = (r / 22.0).max(1.0);
    scene.instances.push(Instance::new(
        [x, y],
        [(r - rim) * 2.0, (r - rim) * 2.0],
        Shape::Circle,
        [0.0, 0.0, 0.0, 0.6],
    ));
    for angle in [std::f32::consts::FRAC_PI_4, -std::f32::consts::FRAC_PI_4] {
        scene.instances.push(
            Instance::new(
                [x, y],
                [r * 0.85, r * 0.13],
                Shape::Rect,
                [1.0, 1.0, 1.0, 0.95],
            )
            .params([0.5, 0.0, 0.0, 0.0])
            .rotated(angle),
        );
    }
    let end = scene.instances.len() as u32;
    match scene.order.last_mut() {
        Some(Segment::Sprites(range)) if range.end == start => range.end = end,
        _ => scene.order.push(Segment::Sprites(start..end)),
    }
}

/// The field filter's band for a field `span` lanes wide: its middle and
/// its width, pixels across the target (a little wider than the lanes).
/// The start prompt draws the same band (`ddi_ui::screens::prompt`).
pub fn filter_band(geo: &FieldGeometry, span: f32) -> [f32; 2] {
    let a = geo.arrow;
    [geo.left + a * span / 2.0, a * (span + 0.3)]
}

/// The field filter's band ([`filter_band`]) as a box down the whole
/// target: `[left, top, right, bottom]`, pixels.
pub fn band_box(geo: &FieldGeometry, span: f32) -> [f32; 4] {
    let [mid, band] = filter_band(geo, span);
    [mid - band / 2.0, 0.0, mid + band / 2.0, geo.height]
}

/// The lane covers' panel, the line along its edge and its heights'
/// text (the theme's dark violet and lavender).
const COVER: [f32; 4] = [0.075, 0.055, 0.13, 1.0];
const COVER_EDGE: [f32; 4] = [0.62, 0.55, 0.95, 1.0];
const COVER_TEXT: [f32; 4] = [0.86, 0.83, 1.0, 1.0];

/// The lane covers ([`ddi_engine::cover`]): opaque panels across the
/// field's band ([`filter_band`]), Hidden+ from the receptors' far edge
/// (half an arrow past their middle, so they stay in sight) and Sudden+
/// from the end of the screen the notes come from, each its share of the
/// lane between the two, a line along its inner edge; a moment after a
/// change, its height on it. A layout with receptors at both ends (a
/// lower row scrolling the other way) has its lanes end at the middle of
/// the screen, and each lane its own panels.
fn push_covers(
    instances: &mut Vec<Instance>,
    text: &mut Vec<TextItem>,
    frame: &Frame,
    layout: &Layout,
    geo: &FieldGeometry,
    span: f32,
) {
    let view = frame.cover;
    let (hidden, sudden) = view.cover.drawn();
    if !view.cover.is_on() || layout.lanes.is_empty() {
        return;
    }
    let a = geo.arrow;
    let both_ways = layout.lanes.iter().any(|l| l.scroll_sign < 0)
        && layout.lanes.iter().any(|l| l.scroll_sign >= 0);
    let groups: Vec<(f32, f32, i8)> = if both_ways {
        layout
            .lanes
            .iter()
            .map(|l| (geo.lane_x(l.column), a, l.scroll_sign))
            .collect()
    } else {
        let [mid, w] = filter_band(geo, span);
        vec![(mid, w, layout.lanes[0].scroll_sign)]
    };
    let edge = (a * 0.04).max(2.0);
    // The heights' text fades over its last third of a second.
    let label_alpha = view
        .changed
        .map(|age| ((ddi_engine::cover::COVER_LABEL_SECONDS - age) / 0.3).clamp(0.0, 1.0));
    let size = (a * 0.3).max(12.0);
    for (x, w, sign) in groups {
        let dir = geo.lane_direction(sign);
        let near = geo.lane_receptor_y(sign) + 0.5 * a * dir;
        let far = if both_ways {
            geo.height / 2.0
        } else if dir > 0.0 {
            geo.height
        } else {
            0.0
        };
        let len = (far - near) * dir;
        if len <= 0.0 {
            continue;
        }
        // A panel from `from` covering `share` of the lane the way
        // `toward` points (and `past` pixels the other way: past the
        // screen's edge, so that no soft edge shows there), its edge line
        // and its label at the inner end.
        let mut panel = |from: f32, toward: f32, share: f32, past: f32| {
            let inner = from + toward * share * len;
            let outer = from - toward * past;
            let (y0, y1) = (outer.min(inner), outer.max(inner));
            if share * len >= 0.5 {
                instances.push(
                    Instance::new([x, (y0 + y1) / 2.0], [w, y1 - y0], Shape::Rect, COVER)
                        .params([0.0; 4]),
                );
            }
            instances.push(
                Instance::new([x, inner], [w, edge], Shape::Rect, COVER_EDGE).params([0.0; 4]),
            );
            if let Some(alpha) = label_alpha.filter(|&al| al > 0.0) {
                // Inside the panel, just behind its edge (outside it when
                // it is too small to hold the text).
                let back = if share * len >= size * 1.6 {
                    -toward
                } else {
                    toward
                };
                let mid = inner + back * size * 0.9;
                text.push(TextItem {
                    text: format!("{}%", (share * 100.0).round()),
                    x,
                    y: mid - size * 0.6,
                    size,
                    color: [COVER_TEXT[0], COVER_TEXT[1], COVER_TEXT[2], alpha],
                    align: Align::Center,
                    weight: 800,
                });
            }
        };
        if view.cover.mode.hidden() {
            panel(near, dir, hidden, 0.0);
        }
        if view.cover.mode.sudden() {
            panel(far, -dir, sudden, if both_ways { 0.0 } else { a });
        }
    }
}

/// [`filter_band`] of `layout`'s field on a `width` by `height` screen,
/// as fractions of its width: what the start prompt's picture darkens.
pub fn filter_fraction(
    layout: &Layout,
    width: f32,
    height: f32,
    reverse: bool,
    place: FieldPlace,
) -> [f32; 2] {
    let span = field_span(layout);
    let geo = FieldGeometry::placed(width, height, span, reverse, place);
    let [mid, w] = filter_band(&geo, span);
    [mid / width, w / width]
}

/// The size a popping run is drawn at: `size` with its overshoot past
/// `rest` in half pixels (a few sizes in all, each shaped and rasterised
/// once and cached, where every frame of a pop asked for a new one; the
/// resting size exactly). The text pipeline samples its glyphs pixel for
/// pixel, so a pop drawn by scaling one raster would show its pixels.
pub fn popped(rest: f32, size: f32) -> f32 {
    rest + ((size - rest) * 2.0).round() / 2.0
}

/// Alpha of a black overlay that removes `amount` of perceived brightness.
/// On an sRGB target blending happens in linear light, so the remaining
/// brightness is converted; on a plain target values are already
/// perceptual.
pub fn filter_alpha(amount: f32, srgb_target: bool) -> f32 {
    let keep = 1.0 - amount.clamp(0.0, 1.0);
    if srgb_target {
        1.0 - keep.powf(2.2)
    } else {
        1.0 - keep
    }
}

fn rgba(c: Color) -> [f32; 4] {
    [c.r, c.g, c.b, c.a]
}

fn glyph_rotation(glyph: &Glyph) -> f32 {
    match glyph {
        // Shader arrow points left at rotation 0. Layout rotation uses the
        // CSS convention (positive = clockwise on screen), and the vertex
        // shader's rotation matrix in y-down pixel space is also clockwise
        // for positive angles, so the value passes straight through.
        Glyph::Arrow { rotation_deg } => rotation_deg.to_radians(),
        _ => 0.0,
    }
}

/// Width of a layout's field in lane widths: from the leftmost lane's left
/// edge to the rightmost lane's right edge (rows may overlap).
pub fn field_span(layout: &Layout) -> f32 {
    if layout.lanes.is_empty() {
        return 0.0;
    }
    layout.lanes.iter().map(|l| l.column).fold(0.0f32, f32::max) + 1.0
}

/// The built-in glyph standing for a lane (decision 27, in Infinito's
/// shapes since decision 80): arrows, an onigiri, a square for a pump
/// pad's centre (and giko), a ring for iyo and anything else.
fn glyph_of(glyph: &Glyph) -> crate::sprite::Glyph {
    use crate::sprite::Glyph as Shaped;
    match glyph {
        Glyph::Arrow { .. } => Shaped::Arrow,
        Glyph::Onigiri => Shaped::Onigiri,
        Glyph::Center | Glyph::Giko => Shaped::Center,
        Glyph::Iyo | Glyph::Custom(_) => Shaped::Dot,
    }
}

/// An instance drawing a lane's glyph `size` pixels wide (an arrow's
/// width; the quad is larger, [`GLYPH_QUAD`]), its band painted with
/// `paint`, showing `charge`'s frame.
fn glyph_instance(
    center: [f32; 2],
    size: f32,
    glyph: &Glyph,
    paint: Paint,
    charge: Option<u32>,
    color: [f32; 4],
) -> Instance {
    let side = size * GLYPH_QUAD;
    let turn = glyph_rotation(glyph);
    // Up and Down a unit of Infinito's component toward their tails (its
    // `vertical` shapes), so the art's rows centre on the note's row.
    let (sin, cos) = turn.sin_cos();
    let center = if matches!(glyph, Glyph::Arrow { .. }) && sin.abs() > 0.9 {
        let unit = size / 53.09;
        [center[0] + cos * unit, center[1] + sin * unit]
    } else {
        center
    };
    Instance {
        shape: glyph_of(glyph).shape(paint, charge),
        ..Instance::new(center, [side, side], Shape::Rect, color)
    }
    .rotated(turn)
}

/// The charge frame of a note `note_beat` while the song is at
/// `song_beat`: Infinito's one-beat cycle of four steps, full on the hit
/// (`NoteTimedCharge`).
fn charge_frame(note_beat: f64, song_beat: f64) -> u32 {
    ((song_beat - note_beat).rem_euclid(1.0) * 4.0).floor() as u32 % 4
}

/// A long note's state for the shader: 0 waiting, 1 held, 2 dropped.
fn long_state(active: bool, dropped: bool) -> f32 {
    if dropped {
        2.0
    } else if active {
        1.0
    } else {
        0.0
    }
}

/// Which way a long note's ribs point along its body, from its head to
/// its tail (`tail_down`: the tail below the head): as its glyph's tip
/// points, flat for a glyph pointing across.
fn rib_way(glyph: &Glyph, tail_down: bool) -> f32 {
    let tip_down = -glyph_rotation(glyph).sin();
    if !matches!(glyph, Glyph::Arrow { .. }) || tip_down.abs() < 0.5 {
        return 0.0;
    }
    if (tip_down > 0.0) == tail_down {
        1.0
    } else {
        -1.0
    }
}

/// Build the sprite and text lists for one frame. `srgb_target`: the
/// target's format is sRGB (blending in linear light).
#[allow(clippy::too_many_arguments)]
pub fn build(
    frame: &Frame,
    layout: &Layout,
    names: &JudgeNames,
    geo: &FieldGeometry,
    opts: RenderOptions,
    srgb_target: bool,
    layer: Option<&mut dyn NoteLayer>,
    stage: (&[TexQuad], &[TexQuad]),
) -> SceneOutput {
    let mut out = SceneOutput::default();
    build_into(
        &mut out,
        frame,
        layout,
        names,
        geo,
        opts,
        srgb_target,
        layer,
        stage,
        None,
        None,
    );
    out
}

/// [`build`] into `out`, its lists cleared first and their room reused.
#[allow(clippy::too_many_arguments)]
pub fn build_into(
    out: &mut SceneOutput,
    frame: &Frame,
    layout: &Layout,
    names: &JudgeNames,
    geo: &FieldGeometry,
    opts: RenderOptions,
    srgb_target: bool,
    mut layer: Option<&mut (dyn NoteLayer + '_)>,
    stage: (&[TexQuad], &[TexQuad]),
    overlay_at: Option<usize>,
    shown_score: Option<String>,
) {
    // A preview without receptors; no field at all.
    let no_receptors = opts.preview.is_some_and(|p| !p.receptors) || opts.no_field;
    fn reuse<T>(v: &mut Vec<T>) -> Vec<T> {
        let mut v = std::mem::take(v);
        v.clear();
        v
    }
    let mut instances = reuse(&mut out.instances);
    instances.reserve(frame.notes.len() * 2 + 32);
    let mut text = reuse(&mut out.text);
    text.reserve(8);
    let mut quads = reuse(&mut out.quads);
    // (Filled by `add_miniatures` after this.)
    let parts = reuse(&mut out.parts);
    let mut order = Order {
        segments: reuse(&mut out.order),
        ..Order::default()
    };
    // A work's back layers, over the background and under the field
    // (`docs/plans/overlays.md`), the layer over the backdrop after the
    // first `overlay_at` of them where it is drawn there.
    match overlay_at {
        Some(at) => {
            let at = at.min(stage.0.len());
            quads.extend_from_slice(&stage.0[..at]);
            order.quads(quads.len());
            order.segments.push(Segment::Overlay);
            quads.extend_from_slice(&stage.0[at..]);
        }
        None => quads.extend_from_slice(stage.0),
    }
    order.quads(quads.len());
    let drawn = |layer: &Option<&mut (dyn NoteLayer + '_)>, lane: usize, part: LayerPart| {
        layer.as_ref().is_some_and(|l| l.draws(lane, part))
    };
    let a = geo.arrow;

    let span = field_span(layout);
    // Field filter: a dark band behind the lanes, over the background.
    if opts.field_filter > 0.0 && !layout.lanes.is_empty() && !opts.no_field {
        let [mid, w] = filter_band(geo, span);
        instances.push(
            Instance::new(
                [mid, geo.height / 2.0],
                [w, geo.height + 2.0],
                Shape::Rect,
                [0.0, 0.0, 0.0, filter_alpha(opts.field_filter, srgb_target)],
            )
            .params([0.0, 0.0, 0.0, 0.0]),
        );
    }

    // Receptors: the noteskin's, then the built-in ones.
    order.sprites(instances.len());
    if let Some(l) = layer.as_mut() {
        // The call starts the layer's frame, drawn or not.
        l.receptors(frame, layout, geo, &mut quads);
        if no_receptors {
            quads.clear();
        }
    }
    order.quads(quads.len());
    for (i, lane) in layout.lanes.iter().enumerate() {
        if drawn(&layer, i, LayerPart::Receptor) || no_receptors {
            continue;
        }
        let state = frame.receptors.get(i);
        let pressed = state.is_some_and(|s| s.pressed);
        let scale = if pressed { 0.9 } else { 1.0 };
        // Infinito's: light on the first fifth of each beat, a judgment's
        // flash glowing round it.
        let bright = if (frame.beat + 1e-3).rem_euclid(1.0) < 0.2 {
            1.0
        } else {
            0.0
        };
        let (color, flash) = match state.and_then(|s| s.flash) {
            Some((j, age)) => (
                tier_color(names.palette, j),
                flash_strength(names.palette, j) * (1.0 - age / 0.25).clamp(0.0, 1.0),
            ),
            None => ([1.0; 4], 0.0),
        };
        instances.push(
            glyph_instance(
                [
                    geo.lane_x(lane.column),
                    geo.lane_receptor_y(lane.scroll_sign),
                ],
                a * ARROW_WIDTH * scale,
                &lane.glyph,
                Paint::Receptor,
                None,
                [color[0], color[1], color[2], RECEPTOR_ALPHA],
            )
            .params([bright, flash, 0.0, 0.0]),
        );
    }

    // Hold bodies first so heads draw over them. No field: none of its
    // notes either (a watched stage's followed field is a miniature in
    // the field's place, `Miniature`: the frame's notes drawn here too
    // were a second copy of it, the feedback round K's "ghost notes").
    let no_notes = opts.hide_notes || opts.no_field;
    let notes: &[NoteSprite] = if no_notes { &[] } else { &frame.notes };
    for note in notes {
        if matches!(
            note.kind,
            SpriteKind::HoldHead { .. } | SpriteKind::RollHead { .. }
        ) && !drawn(&layer, usize::from(note.lane), layer_part(&note.kind))
        {
            push_hold_body(&mut instances, note, layout, geo, frame);
        }
    }

    // The noteskin's holds over the built-in bodies.
    order.sprites(instances.len());
    if !no_notes
        && let Some(l) = layer.as_mut()
    {
        l.holds(frame, layout, geo, &mut quads);
    }
    order.quads(quads.len());

    // Notes.
    for note in notes {
        if drawn(&layer, usize::from(note.lane), head_part(&note.kind)) {
            continue;
        }
        push_note(&mut instances, note, layout, geo, &opts, frame.beat);
    }
    order.sprites(instances.len());
    if !no_notes
        && let Some(l) = layer.as_mut()
    {
        l.notes(frame, layout, geo, &mut quads);
    }
    order.quads(quads.len());
    // The lane covers over the notes, under the explosions and the HUD.
    if !opts.no_field {
        push_covers(&mut instances, &mut text, frame, layout, geo, span);
    }
    order.sprites(instances.len());
    if let Some(l) = layer.as_mut() {
        // (The call goes on with the layer's frame, drawn or not.)
        let before = quads.len();
        l.explosions(frame, layout, geo, &mut quads);
        if opts.no_field {
            quads.truncate(before);
        }
    }
    // Its mask layers, over the field and under the HUD.
    quads.extend_from_slice(stage.1);
    order.quads(quads.len());
    if opts.preview.is_some() && !opts.preview_hud {
        order.sprites(instances.len());
        *out = SceneOutput {
            instances,
            text,
            quads,
            order: order.segments,
            parts,
        };
        return;
    }

    // HUD: score, combo, judgement.
    let field_center_x = geo.left + a * span / 2.0;
    // The score: the play's own, or the number counted to it now
    // (`crate::score_count`, drawing only).
    let score_text = shown_score
        .unwrap_or_else(|| crate::score_count::exact_text(&frame.score, opts.ddi_percent));
    if !score_text.is_empty() {
        text.push(TextItem {
            text: score_text,
            x: geo.width - 24.0 * crate::hud::scale(geo),
            y: 55.0 * crate::hud::scale(geo),
            size: (32.0 * crate::hud::scale(geo)).max(14.0),
            color: [242.0 / 255.0, 238.0 / 255.0, 233.0 / 255.0, 1.0],
            align: Align::Right,
            weight: 600,
        });
    }
    // The ghost: the lead over the best play, under the score.
    if let Some(d) = opts.ghost {
        text.push(TextItem {
            text: d.text(),
            x: geo.width - 24.0 * crate::hud::scale(geo),
            y: 55.0 * crate::hud::scale(geo) + (32.0 * crate::hud::scale(geo)).max(14.0) * 0.95,
            size: (a * 0.3).max(11.0),
            color: if d.behind() {
                [1.0, 0.45, 0.45, 0.9]
            } else {
                [0.55, 0.95, 0.6, 0.9]
            },
            align: Align::Right,
            weight: 600,
        });
    }
    let mid_y = geo.middle();
    // The tap judgement's middle and resting size.
    let judgement_size = (38.0 * crate::hud::scale(geo)).max(16.0);
    let judgement_at = (
        field_center_x,
        mid_y - a * 1.1 + judgement_size * 0.6,
        judgement_size,
    );
    if let Some(flash) = &frame.judgement {
        let fade = (1.0 - (flash.age - 0.5).max(0.0) / 0.3).clamp(0.0, 1.0);
        if fade > 0.0 {
            let (label, mut color) = judgement_word(names, flash);
            color[3] *= fade;
            let pop = if opts.reduced_motion {
                1.0
            } else {
                1.0 + 0.15 * (1.0 - (flash.age / 0.12).min(1.0))
            };
            if !label.is_empty() {
                text.push(TextItem {
                    text: label.to_string(),
                    x: field_center_x,
                    y: mid_y - a * 1.1,
                    size: popped(judgement_size, judgement_size * pop),
                    color,
                    align: Align::Center,
                    weight: 800,
                });
            }
            // A hit's error: a miss and a Boo have none.
            if opts.show_deltas && flash.judgement != Judgement::Miss && !flash.boo {
                let ms = flash.delta_seconds * 1000.0;
                let (label, mut c) = if ms.abs() < 0.5 {
                    ("0 ms".to_string(), [0.8, 0.9, 0.8, 1.0])
                } else if ms < 0.0 {
                    (format!("{ms:+.0} ms early"), [0.55, 0.75, 1.0, 1.0])
                } else {
                    (format!("{ms:+.0} ms late"), [1.0, 0.65, 0.45, 1.0])
                };
                c[3] *= fade;
                text.push(TextItem {
                    text: label,
                    x: field_center_x,
                    y: mid_y - a * 0.55,
                    size: (a * 0.32).max(12.0),
                    color: c,
                    align: Align::Center,
                    weight: 400,
                });
            }
        }
    }

    hold_judgements(frame, layout, geo, names, judgement_at, &mut text);

    if opts.cancel_progress > 0.0 {
        let p = opts.cancel_progress.clamp(0.0, 1.0);
        let w = (geo.width * 0.22).min(a * 5.0);
        let h = (a * 0.12).max(6.0);
        let x = geo.width / 2.0;
        // At the bottom, unless receptors are there (Reverse, the lower row
        // of a two-row layout): then under the combo.
        let bottom_receptors = layout
            .lanes
            .iter()
            .any(|l| geo.lane_receptor_y(l.scroll_sign) > geo.middle());
        let y = if bottom_receptors {
            mid_y + a * 2.4
        } else {
            geo.height - a * 0.9
        };
        text.push(TextItem {
            text: if opts.cancel_hint.is_empty() {
                // The keyboard's, by Esc as its cap prints it.
                ddi_l10n::msg::prompt::play_quit("Esc").into()
            } else {
                opts.cancel_hint.into()
            },
            x,
            y: y - a * 0.5,
            size: (a * 0.3).max(12.0),
            color: [1.0, 1.0, 1.0, 0.8],
            align: Align::Center,
            weight: 400,
        });
        instances.push(
            Instance::new([x, y], [w, h], Shape::Rect, [0.1, 0.1, 0.14, 0.8])
                .params([0.5, 0.0, 0.0, 0.0]),
        );
        if p > 0.01 {
            instances.push(
                Instance::new(
                    [x - w / 2.0 + w * p / 2.0, y],
                    [w * p, h * 0.7],
                    Shape::Rect,
                    if opts.restarting {
                        [0.45, 0.85, 1.0, 1.0]
                    } else {
                        [1.0, 0.45, 0.5, 1.0]
                    },
                )
                .params([0.5, 0.0, 0.0, 0.0]),
            );
        }
    }

    if frame.failed {
        text.push(TextItem {
            text: "FAILED".into(),
            x: field_center_x,
            y: mid_y + a * 0.8,
            size: (a * 0.8).max(24.0),
            color: [1.0, 0.3, 0.35, 1.0],
            align: Align::Center,
            weight: 800,
        });
    }

    order.sprites(instances.len());
    *out = SceneOutput {
        instances,
        text,
        quads,
        order: order.segments,
        parts,
    };
}

/// An opponent's field in miniature (`ddi_shell::opponents`,
/// `docs/plans/multiplayer-prototype-progress.md`, M6): its frame (built
/// from its stream of judged moments, `ddi_session::battle::feed`: its
/// notes, its receptors' judgments, its life and combo) drawn in the side
/// space at its own geometry, after the play's field, on a band as the
/// play's field's (its filter's darkness, where the play's is drawn), by
/// the play's noteskin ([`NoteLayer::miniature`]: its receptors and
/// notes, and its hit effects where its components draw them) or the
/// built-in arrows where the skin has no part; its life gauge and combo
/// by the play's HUD, placed on it as the play's are on the play's field
/// (`crate::hud`).
#[derive(Clone, Debug)]
pub struct Miniature {
    pub frame: Frame,
    /// In the target's pixels; its field's top is its band's.
    pub geometry: FieldGeometry,
    /// Its band, `[left, top, right, bottom]` in the target's pixels.
    /// (Out of the stage, `frame.failed`: no combo.)
    pub panel: [f32; 4],
    /// The seat it shows: its gauge's motion is its own
    /// (`crate::hud`), whichever slot it is in.
    pub seat: usize,
    /// Its combo drawn (a large field's smallest leave it out:
    /// `ddi_shell::opponents::Carry`).
    pub combo: bool,
    /// Its holds, rolls and mines drawn plainly, as the built-in skin
    /// draws them (one run of sprites), rather than by the skin (its
    /// long notes' material and stencil, its mines' electricity): a large
    /// field's small miniatures, where the difference does not show and
    /// the skin's drawing costs the GPU (`ddi_shell::opponents::Carry`).
    pub plain: bool,
    /// Its combo scaled with its field as the play's is with its own,
    /// never kept at [`crate::hud::MINI_COMBO_MIN_SCALE`] (a large
    /// field's miniatures: at that size it covered a small field).
    pub fit_combo: bool,
    /// Its attack power above its life, where the battle has attacks
    /// (none once out).
    pub battle: Option<crate::hud::BattleBar>,
}

/// Adds `minis` to a scene already built: `under` first (what goes
/// under them: the lines of who attacks whom), then their bands (at
/// `band`'s darkness, the play's field filter's as drawn; none where the
/// play's field has none) and their built-in parts in one run of sprites, then
/// the layer's parts in one run of quads (`opts` the play's: its note
/// colors), after the field's.
/// Two runs whatever their number (each run another pass where skins
/// blend in passes of their own): the miniatures never overlap, so the
/// order between them does not matter.
pub(crate) fn add_miniatures(
    out: &mut SceneOutput,
    (minis, under): (&[Miniature], &[Instance]),
    layout: &Layout,
    palette: Palette,
    opts: &RenderOptions,
    band: Option<f32>,
    mut layer: Option<&mut (dyn NoteLayer + '_)>,
) {
    if minis.is_empty() && under.is_empty() {
        return;
    }
    let mut order = Order {
        segments: std::mem::take(&mut out.order),
        sprites: out.instances.len() as u32,
        quads: out.quads.len() as u32,
    };
    let drawn = |layer: &Option<&mut (dyn NoteLayer + '_)>, lane: usize, part: LayerPart| {
        layer.as_ref().is_some_and(|l| l.draws(lane, part))
    };
    // What goes under every miniature, its band too: the lines of who
    // attacks whom.
    out.instances.extend_from_slice(under);
    for m in minis.iter().filter(|_| band.is_some_and(|a| a > 0.0)) {
        let [x0, y0, x1, y1] = m.panel;
        out.instances.push(
            Instance::new(
                [(x0 + x1) / 2.0, (y0 + y1) / 2.0],
                [x1 - x0, y1 - y0],
                Shape::Rect,
                [0.0, 0.0, 0.0, band.unwrap_or(0.0)],
            )
            .params([0.0; 4]),
        );
    }
    // The built-in receptors and arrows where the skin has none.
    for m in minis {
        let (geo, frame) = (&m.geometry, &m.frame);
        for (i, lane) in layout.lanes.iter().enumerate() {
            if drawn(&layer, i, LayerPart::Receptor) {
                continue;
            }
            let (color, flash) = match frame.receptors.get(i).and_then(|s| s.flash) {
                Some((j, age)) => (
                    tier_color(palette, j),
                    flash_strength(palette, j) * (1.0 - age / 0.25).clamp(0.0, 1.0),
                ),
                None => ([1.0; 4], 0.0),
            };
            out.instances.push(
                glyph_instance(
                    [
                        geo.lane_x(lane.column),
                        geo.lane_receptor_y(lane.scroll_sign),
                    ],
                    geo.arrow * ARROW_WIDTH,
                    &lane.glyph,
                    Paint::Receptor,
                    None,
                    [color[0], color[1], color[2], RECEPTOR_ALPHA],
                )
                .params([0.0, flash, 0.0, 0.0]),
            );
        }
        // Drawn plainly: the built-in bodies under the heads, and the
        // mines (a chart's white, a battle's shocks violet).
        let plain = |note: &NoteSprite| {
            m.plain
                && matches!(
                    note.kind,
                    SpriteKind::HoldHead { .. }
                        | SpriteKind::RollHead { .. }
                        | SpriteKind::Mine
                        | SpriteKind::Shock
                )
        };
        for note in frame.notes.iter().filter(|n| plain(n)) {
            push_hold_body(&mut out.instances, note, layout, geo, frame);
        }
        for note in &frame.notes {
            if plain(note) || !drawn(&layer, usize::from(note.lane), head_part(&note.kind)) {
                push_note(&mut out.instances, note, layout, geo, opts, frame.beat);
            }
        }
    }
    order.sprites(out.instances.len());
    out.parts.clear();
    if let Some(l) = layer.as_mut() {
        for m in minis {
            let from = out.quads.len() as u32;
            l.miniature(&m.frame, layout, &m.geometry, m.plain, &mut out.quads);
            out.parts.push(from..out.quads.len() as u32);
        }
    }
    order.quads(out.quads.len());
    out.order = order.segments;
}

/// A hold's or roll's built-in body (a roll ribbed), the parts Hidden and
/// Sudden leave visible, the one reaching the tail ending in a point.
fn push_hold_body(
    instances: &mut Vec<Instance>,
    note: &NoteSprite,
    layout: &Layout,
    geo: &FieldGeometry,
    frame: &Frame,
) {
    let (SpriteKind::HoldHead {
        tail_y,
        active,
        dropped,
    }
    | SpriteKind::RollHead {
        tail_y,
        active,
        dropped,
    }) = note.kind
    else {
        return;
    };
    let Some(lane) = layout.lanes.get(note.lane as usize) else {
        return;
    };
    let a = geo.arrow;
    let is_roll = matches!(note.kind, SpriteKind::RollHead { .. });
    let state = long_state(active, dropped);
    let head_y = geo.lane_y(lane.scroll_sign, note.y);
    let tail_screen = geo.lane_y(lane.scroll_sign, tail_y);
    let tail_down = tail_screen >= head_y;
    let ribs = rib_way(&lane.glyph, tail_down);
    for (lo, hi) in frame.appearance.visible_spans(note.y, tail_y) {
        let y0 = geo.lane_y(lane.scroll_sign, lo);
        let y1 = geo.lane_y(lane.scroll_sign, hi);
        let center_y = (y0 + y1) / 2.0;
        let h = (y1 - y0).abs().max(1.0);
        let mut body = Instance::new(
            [geo.lane_x(lane.column), center_y],
            [a * 1.1, h],
            Shape::HoldBody,
            [1.0, 1.0, 1.0, LONG_ALPHA],
        )
        .params([if is_roll { 1.0 } else { 0.0 }, state, ribs, a]);
        if hi >= tail_y {
            body.shape |= HOLD_TAIL;
        }
        // The quad's +y is the tail's way.
        instances.push(body.rotated(if tail_down { 0.0 } else { std::f32::consts::PI }));
    }
}

fn push_note(
    out: &mut Vec<Instance>,
    note: &NoteSprite,
    layout: &Layout,
    geo: &FieldGeometry,
    opts: &RenderOptions,
    song_beat: f64,
) {
    let scheme = opts.note_colors;
    let Some(lane) = layout.lanes.get(note.lane as usize) else {
        return;
    };
    let a = geo.arrow;
    let x = geo.lane_x(lane.column);
    let y = geo.lane_y(lane.scroll_sign, note.y);
    if note.alpha <= 0.0 && note.glow <= 0.0 {
        return;
    }
    let explicit = note.color.filter(|_| opts.chart_colors);
    // The band: the scheme's paint, unless the chart colors the note or it
    // is glowing (Hidden's and Sudden's switch: plain, toward white).
    let solid = |color: [f32; 4]| (Paint::Solid, glowing(color, note), [0.0; 4]);
    let (paint, color, params) = match explicit {
        Some(c) => solid(rgba(c)),
        None if note.glow > 0.0 => {
            solid(scheme.note_color(note.quantization, note.beat_frac, song_beat))
        }
        None => match (
            scheme.palette_phase(note.beat_frac, song_beat),
            scheme.note_gradient(note.beat_frac, song_beat),
        ) {
            (Some(phase), _) => (
                Paint::Palette,
                glowing([1.0; 4], note),
                [phase, 0.0, 0.0, 0.0],
            ),
            (
                None,
                Some(Gradient::Flow {
                    to: [r, g, b],
                    phase,
                }),
            ) => (
                Paint::Flow,
                glowing(
                    scheme.note_color(note.quantization, note.beat_frac, song_beat),
                    note,
                ),
                [r, g, b, phase],
            ),
            _ => solid(scheme.note_color(note.quantization, note.beat_frac, song_beat)),
        },
    };
    let charge = Some(charge_frame(f64::from(note.beat), song_beat));
    let glyph = |paint: Paint, charge: Option<u32>, color: [f32; 4], params: [f32; 4]| {
        glyph_instance([x, y], a * ARROW_WIDTH, &lane.glyph, paint, charge, color).params(params)
    };
    match note.kind {
        SpriteKind::Tap | SpriteKind::Dummy => out.push(glyph(paint, charge, color, params)),
        SpriteKind::Lift => out.push(glyph(Paint::Lift, None, glowing([1.0; 4], note), [0.0; 4])),
        SpriteKind::HoldHead {
            active, dropped, ..
        }
        | SpriteKind::RollHead {
            active, dropped, ..
        } => {
            let roll = matches!(note.kind, SpriteKind::RollHead { .. });
            out.push(glyph(
                Paint::Long,
                charge,
                glowing([1.0; 4], note),
                [
                    if roll { 1.0 } else { 0.0 },
                    long_state(active, dropped),
                    0.0,
                    a,
                ],
            ));
        }
        SpriteKind::Fake => {
            let mut color = color;
            color[3] *= 0.6;
            out.push(glyph(paint, None, color, params));
        }
        SpriteKind::Mine | SpriteKind::Shock => {
            // A battle's shock in the shock's violet, a chart's own mine
            // white: the two never look the same.
            let tint = if note.note_index >= ddi_engine::battle::HAZARD_INDEX_BASE {
                SHOCK_TINT
            } else {
                [1.0; 4]
            };
            let m = glowing(tint, note);
            out.push(Instance::new([x, y], [a, a], Shape::Mine, m));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn lower_row_lanes_have_their_receptors_at_the_bottom() {
        let geo = FieldGeometry::new(1000.0, 1000.0, 7.0, false);
        assert_eq!(geo.arrow, 100.0);
        assert_eq!(geo.lane_receptor_y(1), 150.0);
        assert_eq!(geo.lane_receptor_y(-1), 850.0);
        // Two arrows away: below the top receptor, above the bottom one.
        assert_eq!(geo.lane_y(1, 2.0), 350.0);
        assert_eq!(geo.lane_y(-1, 2.0), 650.0);
        // Reverse swaps both.
        let rev = FieldGeometry::new(1000.0, 1000.0, 7.0, true);
        assert_eq!(rev.lane_receptor_y(1), 850.0);
        assert_eq!(rev.lane_receptor_y(-1), 150.0);
        // An 11-key field (kept as data) spans its widest row.
        let eleven = ddi_chart::layout::danoni::builtin("11")
            .unwrap()
            .layout("danoni-11".into());
        assert_eq!(field_span(&eleven), 7.0);
    }
    use ddi_chart::Quantization;
    use ddi_engine::Appearance;
    use ddi_engine::frame::ReceptorState;
    use ddi_engine::rules::presets;

    fn note(y: f32, kind: SpriteKind, appearance: Appearance) -> NoteSprite {
        let (alpha, glow) = appearance.visibility(y);
        NoteSprite {
            note_index: 0,
            lane: 0,
            y,
            kind,
            quantization: Quantization::N4,
            beat_frac: 0.0,
            color: None,
            alpha,
            glow,
            beat: 0.0,
            hold_life: 1.0,
        }
    }

    pub(crate) fn frame(notes: Vec<NoteSprite>, appearance: Appearance) -> Frame {
        Frame {
            song_time: 0.0,
            note_motion: Default::default(),
            roll_window_seconds: 0.0,
            beat: 0.0,
            lanes: 4,
            receptors: vec![
                ReceptorState {
                    pressed: false,
                    mine: None,
                    flash: None,
                    holding: None,
                };
                4
            ],
            notes,
            judgement: None,
            holds: Default::default(),
            combo: 0,
            score: Default::default(),
            life: 0.5,
            danger: false,
            failed: false,
            finished: false,
            visible_range: 12.0,
            appearance,
            cover: Default::default(),
        }
    }

    #[test]
    fn miniatures_draw_after_the_field_on_their_panels() {
        let layout = Layout::dance_single();
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        let main = frame(
            vec![note(2.0, SpriteKind::Tap, Appearance::Visible)],
            Appearance::Visible,
        );
        let mut out = build(
            &main,
            &layout,
            &presets::itg().names,
            &geo,
            RenderOptions::default(),
            false,
            None,
            (&[], &[]),
        );
        let before = out.instances.len();
        let mini_geo = FieldGeometry {
            arrow: 20.0,
            left: 850.0,
            receptor_y: 214.0,
            direction: 1.0,
            width: 1820.0,
            height: 600.0,
        };
        let mut mini = frame(
            vec![note(1.0, SpriteKind::Tap, Appearance::Visible)],
            Appearance::Visible,
        );
        mini.receptors[1].flash = Some((Judgement::W1, 0.0));
        let minis = [Miniature {
            frame: mini,
            geometry: mini_geo,
            panel: [850.0, 200.0, 930.0, 320.0],
            combo: true,
            plain: false,
            fit_combo: false,
            battle: None,
            seat: 0,
        }];
        add_miniatures(
            &mut out,
            (
                &minis,
                &[Instance::new([700.0, 100.0], [40.0, 5.0], Shape::Link, [1.0; 4])],
            ),
            &layout,
            Palette::StepMania,
            &RenderOptions::default(),
            Some(0.4),
            None,
        );
        // What goes under it first (an attack's line), then its band,
        // four built-in receptors and its tap, after the field's.
        let added = &out.instances[before..];
        assert_eq!(added.len(), 1 + 1 + 4 + 1);
        assert_eq!(added[0].shape, Shape::Link as u32);
        let added = &added[1..];
        assert_eq!(added[0].shape & 0xff, Shape::Rect as u32);
        assert!(
            added[1..]
                .iter()
                .all(|i| i.center[0] > 850.0 && i.center[0] < 930.0)
        );
        // The flashed receptor's flash.
        assert!(added[1..5].iter().any(|i| i.params[1] > 0.9));
        assert!(
            matches!(out.order.last(), Some(Segment::Sprites(r)) if r.end as usize == out.instances.len())
        );
    }

    fn shapes(f: &Frame, opts: RenderOptions) -> Vec<Instance> {
        let layout = Layout::dance_single();
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        build(
            f,
            &layout,
            &presets::itg().names,
            &geo,
            opts,
            false,
            None,
            (&[], &[]),
        )
        .instances
    }

    #[test]
    fn notes_charge_in_four_steps_to_full_on_the_hit() {
        // A one-beat cycle: full on each beat, empty a quarter after,
        // then the slot's foot, the slot, full on the hit.
        let steps: Vec<u32> = [9.0, 9.25, 9.5, 9.75, 10.0, 10.1]
            .iter()
            .map(|&song| charge_frame(10.0, song))
            .collect();
        assert_eq!(steps, [0, 1, 2, 3, 0, 0]);
        let f = frame(
            vec![note(1.0, SpriteKind::Tap, Appearance::Visible)],
            Appearance::Visible,
        );
        let tap = notes(&shapes(&f, RenderOptions::default()))[0].shape;
        assert_eq!(
            crate::sprite::Glyph::charge(tap),
            Some(charge_frame(0.0, f.beat))
        );
    }

    #[test]
    fn a_long_notes_ribs_point_as_its_arrow() {
        let lanes = Layout::dance_single().lanes;
        let [left, down, up, _] = [0, 1, 2, 3].map(|i| &lanes[i].glyph);
        // Down's ribs point down: to a tail below, away from one above.
        assert_eq!(rib_way(down, true), 1.0);
        assert_eq!(rib_way(down, false), -1.0);
        assert_eq!(rib_way(up, true), -1.0);
        assert_eq!(rib_way(left, true), 0.0);
        assert_eq!(rib_way(&Glyph::Center, true), 0.0);
    }

    #[test]
    fn a_hold_body_points_its_tail_and_follows_its_state() {
        let hold = SpriteKind::HoldHead {
            tail_y: 3.0,
            active: true,
            dropped: false,
        };
        let f = frame(
            vec![note(1.0, hold, Appearance::Visible)],
            Appearance::Visible,
        );
        let out = shapes(&f, RenderOptions::default());
        let body = out
            .iter()
            .find(|i| i.shape & 0xff == Shape::HoldBody as u32)
            .unwrap();
        assert_ne!(body.shape & HOLD_TAIL, 0, "it reaches its tail");
        // Held, a hold, the tail below (no turn), the lane's pixels.
        assert_eq!(body.params[..2], [0.0, 1.0]);
        assert_eq!(body.rotation, 0.0);
        let head = notes(&out)[0];
        assert_eq!(crate::sprite::Glyph::of(head.shape).unwrap().1, Paint::Long);
        assert_eq!(head.params[..2], body.params[..2]);
    }

    #[test]
    fn vivid_notes_take_infinitos_palette() {
        let f = frame(
            vec![note(1.0, SpriteKind::Tap, Appearance::Visible)],
            Appearance::Visible,
        );
        let out = shapes(
            &f,
            RenderOptions {
                note_colors: ColorScheme::Vivid,
                ..Default::default()
            },
        );
        let arrow = notes(&out)[0];
        assert_eq!(
            crate::sprite::Glyph::of(arrow.shape).unwrap().1,
            Paint::Palette
        );
        let phase = ColorScheme::Vivid.palette_phase(0.0, f.beat).unwrap();
        assert_eq!(arrow.params[0], phase);
        // The window moves back by one over the four-beat cycle.
        let later = ColorScheme::Vivid.palette_phase(0.0, f.beat + 1.0).unwrap();
        assert!(((phase - later).rem_euclid(1.0) - 0.25).abs() < 1e-5);
        assert_eq!(ColorScheme::Quantized.palette_phase(0.0, 0.0), None);
    }

    #[test]
    fn a_pop_is_drawn_at_a_few_sizes_and_rests_exactly() {
        let rest = (50.0f32 * 0.55).max(16.0);
        let mut sizes = Vec::new();
        // A pop at 144 frames a second.
        for f in 0..=20 {
            let age = f as f32 / 144.0;
            let pop = 1.0 + 0.15 * (1.0 - (age / 0.12).min(1.0));
            let exact = rest * pop;
            let size = popped(rest, exact);
            assert!((size - exact).abs() <= 0.25, "{size} {exact}");
            if !sizes.contains(&size.to_bits()) {
                sizes.push(size.to_bits());
            }
        }
        assert!(sizes.len() <= 10, "{}", sizes.len());
        assert_eq!(popped(rest, rest), rest);
        assert_eq!(popped(16.0, 16.0), 16.0);
    }

    /// O.K. and N.G. over every lane, then the frame's text.
    fn hold_text(place: ddi_engine::frame::HoldPlace, names: &JudgeNames) -> Vec<TextItem> {
        use ddi_engine::frame::{HoldFlash, HoldJudgements};
        let mut f = frame(Vec::new(), Appearance::Visible);
        f.holds = HoldJudgements {
            place,
            flashes: (0..4)
                .map(|lane| HoldFlash {
                    lane,
                    held: lane % 2 == 0,
                    age: 0.85,
                })
                .collect(),
        };
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        build(
            &f,
            &Layout::dance_single(),
            names,
            &geo,
            RenderOptions::default(),
            false,
            None,
            (&[], &[]),
        )
        .text
    }

    #[test]
    fn hold_outcomes_are_centered_past_the_receptors_and_fit_their_lanes() {
        use ddi_engine::frame::HoldPlace;
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        let a = geo.arrow;
        let mut names = presets::itg().names;
        // A long name must shrink to its lane, not run into the next.
        names.let_go = "Dropped hold".into();
        let text = hold_text(HoldPlace::Lanes, &names);
        assert_eq!(text.len(), 4);
        let middle = geo.lane_receptor_y(1) + a * 54.0 / 64.0;
        for t in &text {
            // N.G. has sunk its 20 units of 64 by now (from 10 above).
            let sunk = if t.text == names.held {
                0.0
            } else {
                a * 10.0 / 64.0
            };
            assert!((t.y + t.size * 0.6 - middle - sunk).abs() < 0.01, "{t:?}");
            assert!(t.size / fit_width(&t.text, 1.0) <= a * 0.9 + 0.01, "{t:?}");
        }
    }

    #[test]
    fn the_freeze_judgement_sits_beside_the_tap_judgement() {
        use ddi_engine::frame::HoldPlace;
        let names = presets::danoni().names;
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        let a = geo.arrow;
        let text = hold_text(HoldPlace::Centre, &names);
        assert_eq!(text.len(), 4);
        let size = (38.0 * crate::hud::scale(&geo)).max(16.0);
        let tap_middle = geo.height / 2.0 - a * 1.1 + size * 0.6;
        for t in &text {
            assert_eq!(t.size, size);
            assert!((t.y + t.size * 0.6 - (tap_middle + a * 1.4)).abs() < 0.01);
            assert_eq!(t.color[3], 1.0);
        }
    }

    #[test]
    fn a_sides_field_is_centered_on_its_half() {
        let at = |w: f32, h: f32, span: f32, place| FieldGeometry::placed(w, h, span, false, place);
        // 16:9: each side's field is in the middle of its half, sized as
        // the centered one.
        let center = at(1280.0, 720.0, 4.0, FieldPlace::Center);
        let (left, right) = (
            at(1280.0, 720.0, 4.0, FieldPlace::Left),
            at(1280.0, 720.0, 4.0, FieldPlace::Right),
        );
        assert_eq!(center.center_x(4.0), 640.0);
        assert_eq!(left.center_x(4.0), 320.0);
        assert_eq!(right.center_x(4.0), 960.0);
        assert_eq!((left.arrow, right.arrow), (center.arrow, center.arrow));
        assert_eq!(left.receptor_y, center.receptor_y);
        // A field too wide for its half keeps an arrow's width from the
        // edge: Double on 4:3.
        let double = |place| at(1024.0, 768.0, 8.0, place);
        let (l, r) = (double(FieldPlace::Left), double(FieldPlace::Right));
        assert_eq!(l.left, l.arrow);
        assert_eq!(r.left + 8.0 * r.arrow, 1024.0 - r.arrow);
        // A phone upright, the field filling the width: no room to move.
        let phone = at(780.0, 1688.0, 4.0, FieldPlace::Center);
        for place in [FieldPlace::Left, FieldPlace::Right] {
            assert_eq!(at(780.0, 1688.0, 4.0, place), phone);
        }
        // The life gauge goes with the field, as wide wherever it is; in
        // the middle where it always was, four lanes wide.
        let gauge = |g: &FieldGeometry| crate::hud::life_rect(g, 4.0);
        assert_eq!(gauge(&center)[0], 640.0 - 2.0 * center.arrow);
        for g in [center, left, right] {
            let [x, y, w, _] = gauge(&g);
            assert!((x + w / 2.0 - g.center_x(4.0)).abs() < 1e-3);
            assert_eq!([y, w], [gauge(&center)[1], gauge(&center)[2]]);
        }
        assert!(gauge(&left)[0] + gauge(&left)[2] < gauge(&right)[0]);
    }

    #[test]
    fn the_life_gauge_is_four_lanes_wide_over_any_field() {
        // As the notes scale (by the height here, the width there), never
        // by the screen's width alone; centered over each layout's field.
        for (w, h) in [
            (1280.0, 720.0),
            (2560.0, 720.0),
            (1280.0, 1440.0),
            (780.0, 1688.0),
        ] {
            for span in [4.0, 5.0, 8.0, 9.0] {
                let geo = FieldGeometry::new(w, h, span, false);
                let [x, _, gw, gh] = crate::hud::life_rect(&geo, span);
                assert_eq!(gw, 4.0 * geo.arrow, "{w}×{h}, {span} lanes");
                assert!((x + gw / 2.0 - geo.center_x(span)).abs() < 1e-3);
                assert_eq!(gh, 8.0 * crate::hud::scale(&geo));
                assert!(x >= 0.0 && x + gw <= w);
            }
        }
        // A wider window draws the same field, and the same gauge.
        let (a, b) = (
            FieldGeometry::new(1280.0, 720.0, 4.0, false),
            FieldGeometry::new(2560.0, 720.0, 4.0, false),
        );
        assert_eq!(
            crate::hud::life_rect(&a, 4.0)[2],
            crate::hud::life_rect(&b, 4.0)[2]
        );
    }

    #[test]
    fn the_quit_button_sits_in_the_corner_over_everything() {
        let single = Layout::dance_single();
        // A phone upright at 2×: the field from 130 to 650 of 780 px, the
        // receptors at the top; the button at the bottom, 8 in, in the
        // middle of the margin left of the field.
        let geo = FieldGeometry::new(780.0, 1688.0, 4.0, false);
        let [x, y, r] = quit_button(&geo, &single, 2.0, [0.0; 4]);
        assert_eq!(r, 44.0);
        assert_eq!(y, 1688.0 - 16.0 - 44.0);
        assert_eq!(x, 65.0);
        assert!(x + r < geo.left);
        // Under Reverse at the top, past a notch's inset.
        let rev = FieldGeometry::new(780.0, 1688.0, 4.0, true);
        let [_, y, _] = quit_button(&rev, &single, 2.0, [47.0, 0.0, 0.0, 0.0]);
        assert_eq!(y, 94.0 + 44.0);
        // Sideways, the field leaves room: halfway into the margin.
        let wide = FieldGeometry::new(844.0, 390.0, 4.0, false);
        let [x, ..] = quit_button(&wide, &single, 1.0, [0.0; 4]);
        assert_eq!(x, wide.left / 2.0);
        // Clear of every receptor and lane: wholly left of the field, or
        // away from the receptors.
        for g in [geo, wide] {
            let [x, y, r] = quit_button(&g, &single, 1.0, [0.0; 4]);
            let receptor = g.lane_receptor_y(1);
            assert!(x + r <= g.left || (y - receptor).abs() > g.arrow * 3.0);
        }
        let f = frame(Vec::new(), Appearance::Visible);
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        let mut out = build(
            &f,
            &Layout::dance_single(),
            &presets::itg().names,
            &geo,
            RenderOptions::default(),
            false,
            None,
            (&[], &[]),
        );
        let before = out.instances.len() as u32;
        add_quit_button(&mut out, [30.0, 30.0, 22.0]);
        let end = out.instances.len() as u32;
        assert_eq!(end, before + 4);
        // Drawn last.
        let Some(Segment::Sprites(r)) = out.order.last() else {
            panic!("{:?}", out.order)
        };
        assert_eq!(r.end, end);
    }

    #[test]
    fn a_preview_draws_the_field_and_no_hud() {
        let a = Appearance::Visible;
        let f = frame(vec![note(1.0, SpriteKind::Tap, a)], a);
        let layout = Layout::dance_single();
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        let out = |preview: Option<Preview>| {
            let opts = RenderOptions {
                preview,
                ..RenderOptions::default()
            };
            build(
                &f,
                &layout,
                &presets::itg().names,
                &geo,
                opts,
                false,
                None,
                (&[], &[]),
            )
        };
        let play = out(None);
        let with = out(Some(Preview {
            geometry: geo,
            receptors: true,
        }));
        let without = out(Some(Preview {
            geometry: geo,
            receptors: false,
        }));
        // The procedural HUD has its own pass; previews keep only field sprites.
        assert!(with.text.is_empty() && without.text.is_empty());
        assert_eq!(play.instances.len(), with.instances.len());
        // Four receptors, then the note alone.
        assert_eq!(with.instances.len(), 5);
        assert_eq!(without.instances.len(), 1);
    }

    /// The notes among `instances`: glyphs but the receptors.
    fn notes(instances: &[Instance]) -> Vec<&Instance> {
        instances
            .iter()
            .filter(|i| {
                crate::sprite::Glyph::of(i.shape).is_some_and(|(_, p)| p != Paint::Receptor)
            })
            .collect()
    }

    #[test]
    fn hidden_notes_are_not_drawn_and_hold_bodies_are_clipped() {
        let a = Appearance::Hidden;
        let hold = SpriteKind::HoldHead {
            tail_y: 6.0,
            active: false,
            dropped: false,
        };
        let f = frame(vec![note(1.0, SpriteKind::Tap, a), note(0.5, hold, a)], a);
        let out = shapes(&f, RenderOptions::default());
        // Receptors only: the tap and the hold head are hidden.
        assert_eq!(notes(&out).len(), 0);
        // The body is drawn only above the hidden line (140 px / 48 = 2.92).
        let bodies: Vec<&Instance> = out
            .iter()
            .filter(|i| i.shape & 0xff == Shape::HoldBody as u32)
            .collect();
        assert_eq!(bodies.len(), 1);
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        let top = bodies[0].center[1] - bodies[0].size[1] / 2.0;
        assert!((top - geo.y(140.0 / 48.0)).abs() < 0.5, "{top}");

        let f = frame(
            vec![note(1.0, SpriteKind::Tap, Appearance::Visible)],
            Appearance::Visible,
        );
        assert_eq!(notes(&shapes(&f, RenderOptions::default())).len(), 1);
    }

    #[test]
    fn a_note_at_the_switch_glows_white() {
        let a = Appearance::Hidden;
        let mut n = note(140.0 / 48.0 - 0.01, SpriteKind::Tap, a);
        assert_eq!(n.alpha, 0.0);
        assert!(n.glow > 1.0);
        let out = shapes(&frame(vec![n], a), RenderOptions::default());
        let arrow = notes(&out)[0];
        assert_eq!(arrow.color, [1.0, 1.0, 1.0, 1.0]);
        n.alpha = 1.0;
        n.glow = 0.5;
        let out = shapes(&frame(vec![n], a), RenderOptions::default());
        let arrow = notes(&out)[0];
        assert_eq!(
            crate::sprite::Glyph::of(arrow.shape),
            Some((crate::sprite::Glyph::Arrow, Paint::Solid))
        );
        let red = quantization_color(Quantization::N4);
        assert!((arrow.color[1] - (red[1] + (1.0 - red[1]) * 0.5)).abs() < 1e-6);
    }

    #[test]
    fn the_color_scheme_reaches_the_arrows() {
        let f = frame(
            vec![note(1.0, SpriteKind::Tap, Appearance::Visible)],
            Appearance::Visible,
        );
        let single = [0.1, 0.2, 0.3, 1.0];
        let out = shapes(
            &f,
            RenderOptions {
                note_colors: ColorScheme::Single(single),
                ..Default::default()
            },
        );
        let arrow = notes(&out)[0];
        assert_eq!(arrow.color, single);
    }

    #[test]
    fn rainbow_arrows_carry_a_flowing_gradient() {
        let f = frame(
            vec![note(1.0, SpriteKind::Tap, Appearance::Visible)],
            Appearance::Visible,
        );
        let out = shapes(
            &f,
            RenderOptions {
                note_colors: ColorScheme::Rainbow,
                ..Default::default()
            },
        );
        let arrow = notes(&out)[0];
        assert_eq!(
            crate::sprite::Glyph::of(arrow.shape).map(|(_, p)| p),
            Some(Paint::Flow)
        );
        // A quarter note: orange running to yellow, at the song's beat phase.
        let Some(Gradient::Flow { to, phase }) = ColorScheme::Rainbow.note_gradient(0.0, f.beat)
        else {
            panic!("rainbow flows");
        };
        assert_eq!(arrow.params, [to[0], to[1], to[2], phase]);
    }

    /// No field: none of the frame's notes either. A watched stage's
    /// followed field is a miniature in the field's place; the frame's
    /// notes drawn too were a second copy of it (the feedback round K).
    #[test]
    fn no_field_draws_none_of_the_frames_notes() {
        let layout = Layout::dance_single();
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        let drawn = |notes: Vec<NoteSprite>, no_field| {
            build(
                &frame(notes, Appearance::Visible),
                &layout,
                &presets::itg().names,
                &geo,
                RenderOptions {
                    no_field,
                    ..RenderOptions::default()
                },
                false,
                None,
                (&[], &[]),
            )
            .instances
            .len()
        };
        let notes = || {
            vec![
                note(2.0, SpriteKind::Tap, Appearance::Visible),
                note(
                    3.0,
                    SpriteKind::HoldHead {
                        tail_y: 5.0,
                        active: false,
                        dropped: false,
                    },
                    Appearance::Visible,
                ),
            ]
        };
        assert!(drawn(notes(), false) > drawn(Vec::new(), false));
        assert_eq!(drawn(notes(), true), drawn(Vec::new(), true));
    }

    #[test]
    fn the_ghost_shows_under_the_score() {
        assert_eq!(ScoreDelta::Percent(0.4199).text(), "+0.42%");
        assert_eq!(ScoreDelta::Percent(-1.5).text(), "-1.50%");
        assert_eq!(ScoreDelta::Percent(-0.001).text(), "+0.00%");
        assert_eq!(ScoreDelta::Points(-1230).text(), "-1230");
        assert_eq!(ScoreDelta::Points(0).text(), "+0");
        let mut f = frame(Vec::new(), Appearance::Visible);
        f.score.percent = Some(0.5);
        let layout = Layout::dance_single();
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, false);
        let texts = |ghost| {
            build(
                &f,
                &layout,
                &presets::itg().names,
                &geo,
                RenderOptions {
                    ghost,
                    ..RenderOptions::default()
                },
                false,
                None,
                (&[], &[]),
            )
            .text
            .into_iter()
            .map(|t| t.text)
            .collect::<Vec<_>>()
        };
        assert!(
            !texts(None)
                .iter()
                .any(|t| t.ends_with('%') && t != "50.00%")
        );
        assert!(texts(Some(ScoreDelta::Percent(-2.0))).contains(&"-2.00%".to_string()));
    }

    /// Every ruleset but DDI keeps StepMania's colors exactly (its words,
    /// receptor flashes and skins' Lua told nothing); DDI's come from the
    /// engine's one table (round 4).
    #[test]
    fn only_ddi_takes_its_own_tier_colors() {
        use ddi_engine::frame::JudgementFlash;
        use ddi_engine::rules::colors::{DDI, Palette};
        // The colors every ruleset but DDI showed before round 4, as the
        // renderer had them written.
        let before = |j: Judgement, w0: Option<bool>| match (j, w0) {
            (Judgement::W1, Some(false)) => [0.96, 0.95, 0.97, 1.0],
            (Judgement::W1, _) => [0.55, 0.95, 1.0, 1.0],
            (Judgement::W2, _) => [1.0, 0.9, 0.35, 1.0],
            (Judgement::W3, _) => [0.45, 0.95, 0.45, 1.0],
            (Judgement::W4, _) => [0.75, 0.5, 1.0, 1.0],
            (Judgement::W5, _) => [1.0, 0.55, 0.3, 1.0],
            (Judgement::Miss, _) => [1.0, 0.3, 0.3, 1.0],
        };
        let flash = |judgement, w0| JudgementFlash {
            judgement,
            delta_seconds: 0.01,
            age: 0.1,
            combo_at: 0,
            w0,
            boo: false,
        };
        let mut others = presets::all();
        others.retain(|r| !r.is_ddi());
        others.push(presets::danoni());
        assert_eq!(others.len(), 8, "ITG, FA+, SM5, three DDRs, FFR, DanOni");
        for r in &others {
            assert_eq!(r.names.palette, Palette::StepMania, "{}", r.id);
            assert!(crate::noteskin::judgment_colors(r.key().palette()).is_empty());
            for j in Judgement::ALL {
                for w0 in [None, Some(true), Some(false)] {
                    let (_, c) = judgement_word(&r.names, &flash(j, w0));
                    assert_eq!(c, before(j, w0), "{} {j:?} {w0:?}", r.id);
                }
                assert_eq!(tier_color(r.names.palette, j), before(j, None));
                assert_eq!(flash_strength(r.names.palette, j), 1.0);
            }
        }
        // DDI's: from the one table, W0 and W1 its two whites.
        let ddi = presets::ddi().names;
        assert_eq!(judgement_word(&ddi, &flash(Judgement::W1, Some(true))).1, DDI.w0);
        assert_eq!(
            judgement_word(&ddi, &flash(Judgement::W1, Some(false))).1,
            DDI.tiers[0]
        );
        assert_eq!(judgement_word(&ddi, &flash(Judgement::W4, None)).1, DDI.tiers[3]);
        assert_eq!(flash_strength(Palette::Ddi, Judgement::W5), 0.0);
        assert_eq!(
            crate::noteskin::judgment_colors(presets::ddi().key().palette())[4],
            ("W4".to_string(), "#4f9dff".to_string())
        );
    }

    /// A Boo shows its word where the tap judgments show, in its own
    /// color, with no early or late word and no error; nothing where the
    /// ruleset names none.
    #[test]
    fn a_boo_shows_its_word_in_its_own_color() {
        use ddi_engine::frame::JudgementFlash;
        let ddi = ddi_engine::rules::ddi::names();
        let layout = Layout::dance_single();
        let geo = FieldGeometry::new(1280.0, 720.0, 4.0, false);
        let flash = |boo: bool, age: f32| JudgementFlash {
            judgement: Judgement::Miss,
            delta_seconds: if boo { 0.0 } else { -0.2 },
            age,
            combo_at: 7,
            w0: None,
            boo,
        };
        let text = |names: &JudgeNames, f: JudgementFlash, opts: RenderOptions| {
            let mut frame = frame(Vec::new(), Appearance::Visible);
            frame.judgement = Some(f);
            build(&frame, &layout, names, &geo, opts, false, None, (&[], &[])).text
        };
        let boo = text(&ddi, flash(true, 0.3), RenderOptions::default());
        let word = boo.iter().find(|t| t.text == "Boo").expect("the word");
        assert_eq!(word.color, BOO_COLOR);
        // Where and how a miss shows, another color.
        let miss = text(&ddi, flash(false, 0.3), RenderOptions::default());
        let m = miss.iter().find(|t| t.text == "Miss").expect("a miss");
        assert_eq!(
            (word.x, word.y, word.size, word.weight),
            (m.x, m.y, m.size, m.weight)
        );
        assert_ne!(word.color, m.color);
        assert!(!boo.iter().any(|t| t.text == "Miss"));
        // No error under it, as a miss has none (a hit has).
        let deltas = RenderOptions {
            show_deltas: true,
            ..RenderOptions::default()
        };
        let shown = text(&ddi, flash(true, 0.3), deltas);
        assert!(!shown.iter().any(|t| t.text.contains("ms")), "{shown:?}");
        // The same pop as the other words, and none under reduced motion.
        let size = |f: JudgementFlash, reduced: bool| {
            let opts = RenderOptions {
                reduced_motion: reduced,
                ..RenderOptions::default()
            };
            let t = text(&ddi, f, opts);
            t.iter()
                .find(|t| t.text == "Boo" || t.text == "Miss")
                .unwrap()
                .size
        };
        assert!(size(flash(true, 0.0), false) > size(flash(true, 0.3), false));
        assert_eq!(
            size(flash(true, 0.0), false),
            size(flash(false, 0.0), false)
        );
        assert_eq!(size(flash(true, 0.0), true), size(flash(true, 0.3), true));
        // Faded out with the others.
        assert!(
            !text(&ddi, flash(true, 0.9), RenderOptions::default())
                .iter()
                .any(|t| t.text == "Boo")
        );
        // A ruleset that names no Boo shows nothing for one.
        let itg = presets::itg().names;
        assert_eq!(itg.boo, None);
        assert_eq!(judgement_word(&itg, &flash(true, 0.3)).0, "");
        assert!(
            text(&itg, flash(true, 0.3), RenderOptions::default())
                .iter()
                .all(|t| t.text != "Boo" && t.text != "Miss")
        );
    }

    #[test]
    fn field_filter_darkens_behind_the_lanes() {
        let f = frame(Vec::new(), Appearance::Visible);
        let off = shapes(&f, RenderOptions::default());
        let on = shapes(
            &f,
            RenderOptions {
                field_filter: 0.4,
                ..Default::default()
            },
        );
        assert_eq!(on.len(), off.len() + 1);
        let band = on[0];
        assert_eq!(band.shape, Shape::Rect as u32);
        assert!((band.color[3] - 0.4).abs() < 1e-6);
        assert!((filter_alpha(0.4, true) - (1.0 - 0.6f32.powf(2.2))).abs() < 1e-6);
        for srgb in [false, true] {
            assert!(filter_alpha(0.0, srgb) == 0.0 && filter_alpha(1.0, srgb) == 1.0);
        }
    }

    #[test]
    fn lane_covers_cover_their_share_of_the_lanes_over_the_notes() {
        use ddi_engine::cover::{CoverMode, CoverView, LaneCover};
        let mut f = frame(
            vec![note(3.0, SpriteKind::Tap, Appearance::Visible)],
            Appearance::Visible,
        );
        let plain = shapes(&f, RenderOptions::default());
        let cover = LaneCover {
            mode: CoverMode::HiddenSudden,
            sudden: 25,
            hidden: 30,
        };
        f.cover = CoverView {
            cover,
            changed: None,
        };
        let drawn = shapes(&f, RenderOptions::default());
        // Two panels and their edges, after the receptors and the note
        // and before the HUD.
        assert_eq!(drawn.len(), plain.len() + 4);
        assert!(
            drawn[..5]
                .iter()
                .zip(&plain[..5])
                .all(|(a, b)| a.center == b.center && a.shape == b.shape)
        );
        let covers = &drawn[5..9];
        assert!(covers.iter().all(|i| i.shape == Shape::Rect as u32));
        // On a 1000-pixel screen with 100-pixel arrows: the receptors at
        // 150, their far edge at 200, the lane 800 pixels to the bottom.
        let [mid, w] = filter_band(&FieldGeometry::new(1000.0, 1000.0, 4.0, false), 4.0);
        let close =
            |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01;
        assert!(close(covers[0].center, [mid, 320.0]) && close(covers[0].size, [w, 240.0]));
        assert!(close(covers[1].center, [mid, 440.0]));
        assert!(close(covers[2].center, [mid, 950.0]) && close(covers[2].size, [w, 300.0]));
        assert!(close(covers[3].center, [mid, 800.0]));
        assert_eq!(covers[0].color[3], 1.0);
        // Under Reverse they swap ends.
        let layout = Layout::dance_single();
        let geo = FieldGeometry::new(1000.0, 1000.0, 4.0, true);
        let rev = build(
            &f,
            &layout,
            &presets::itg().names,
            &geo,
            RenderOptions::default(),
            false,
            None,
            (&[], &[]),
        );
        assert!(close(rev.instances[5].center, [mid, 680.0]));
        assert!(close(rev.instances[7].center, [mid, 50.0]));
        // Its heights show a moment after a change, then go.
        f.cover.changed = Some(0.2);
        let out = build(
            &f,
            &layout,
            &presets::itg().names,
            &FieldGeometry::new(1000.0, 1000.0, 4.0, false),
            RenderOptions::default(),
            false,
            None,
            (&[], &[]),
        );
        let labels: Vec<&str> = out.text.iter().map(|t| t.text.as_str()).collect();
        assert!(
            labels.contains(&"30%") && labels.contains(&"25%"),
            "{labels:?}"
        );
        // Off: nothing.
        f.cover.cover.mode = CoverMode::Off;
        assert_eq!(shapes(&f, RenderOptions::default()).len(), plain.len());
    }
}
