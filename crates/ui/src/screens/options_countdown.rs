//! Start countdown's picture (round PX-G, `docs/plans/ui-levels.md`,
//! section 32; cropped in round PX-I, section 34): the start prompt as a
//! play opened from song select shows it, built by the prompt's own code
//! ([`super::prompt::screen_card`]) from a sample play (Some Things
//! Must's Hard chart over its picture, a new player's options), cut to
//! the card's lower right corner, about a quarter of its area, so that
//! Start is the subject, Back whole beside it and a modifier's row above
//! them where the picture's shape allows, its edges through no word and
//! no control ([`Shape::region`]); Start's background filling as the
//! countdown fills it ([`super::prompt::fill_start`]): live it counts
//! down over the seconds shown, holds a moment full and starts over; the
//! still part-way; Off the button with no fill.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::Actor;
use ddi_actor::text::{RunMetrics, TextMeasure, TextStyle};

use super::Env;
use super::chooser::MovingFn;
use super::prompt::{Badge, PromptChart, PromptInfo, PromptState, PromptStep, timing_hint};
use crate::look::call;
use crate::screen::Cx;
use crate::state::settings::Settings;

/// The screen the prompt is built on.
const SCREEN: [f32; 2] = super::DESIGN;

/// The song's picture shown past the card's right and bottom edges
/// (screen pixels), the least and the most: the card reads as a card
/// over a screen, its corner in view (the most only where a card's
/// narrow picture needs it to keep Start whole and nothing cut).
const PAST: [f32; 2] = [12.0, 64.0];

/// The share of the card's area the picture aims at (round PX-I: the
/// maintainer's "about a quarter").
const AREA: f32 = 0.25;

/// The shares kept to where the layout allows: a third and a little more
/// where that keeps a modifier's row whole.
const AREA_RANGE: [f32; 2] = [0.18, 0.4];

/// The least distance between the picture's edge and a part of the card
/// (screen pixels), inside it or outside.
const CLEAR: f32 = 3.0;

/// Where the still stands: this much of the countdown past.
const STILL_AT: f32 = 0.6;

/// How long the live picture holds Start full before it counts again.
const HOLD: f64 = 0.8;

/// The picture for a countdown of `seconds` (0: Off).
pub fn picture(seconds: f32) -> MovingFn {
    Rc::new(move |env: &Env, size: [f32; 2], t: f64, cx: &mut Cx| {
        #[cfg(test)]
        DRAWN.with_borrow_mut(|d| {
            if !d.contains(&size) {
                d.push(size);
            }
        });
        let (state, mut card, shape) = built(env, cx);
        super::prompt::fill_start(&mut card, fill(seconds, t));
        let backdrop = super::prompt::screen_backdrop(env, &state, SCREEN, cx);
        cut(backdrop, card, &shape, size)
    })
}

/// The same corner with its Start full, the moment it starts (round LR:
/// a controller's Start card, what its press does on the prompt).
pub fn started(env: &Env, size: [f32; 2], cx: &mut Cx) -> Actor {
    let (state, mut card, shape) = built(env, cx);
    super::prompt::fill_start(&mut card, Some(1.0));
    let backdrop = super::prompt::screen_backdrop(env, &state, SCREEN, cx);
    cut(backdrop, card, &shape, size)
}

#[cfg(test)]
thread_local! {
    /// Every size the picture was drawn at, for the tests.
    static DRAWN: RefCell<Vec<[f32; 2]>> = const { RefCell::new(Vec::new()) };
}

/// The sizes the picture was drawn at since asked last (TESTS ONLY).
#[cfg(test)]
pub(super) fn drawn_sizes() -> Vec<[f32; 2]> {
    DRAWN.with_borrow_mut(std::mem::take)
}

/// The parts of the card a picture's edge cuts (a word or a control
/// partly inside it), in `picture`, the actor named `StartCountdown` in
/// what [`picture`] made, with its text measured (TESTS AND TOOLS ONLY:
/// by a test's measurer or the painter's): each part's name, where it is
/// and the picture's edges.
pub fn cut_parts(picture: &Actor) -> Vec<String> {
    let id = &crate::hit::IDENTITY;
    let Some(clip) = crate::hit::bounds(picture, id, &[]) else {
        return vec!["(no picture)".into()];
    };
    let Some(mut card) = crate::hit::find(picture, "PromptPicture") else {
        return vec!["(no card)".into()];
    };
    card.push(1);
    let parts = parts_of(picture, &card);
    // Its words measured, or nothing to judge them by.
    for word in ["SongTitle", "Chart0", "TimingHint", "Opt.cut"] {
        if !parts.iter().any(|(n, _)| n == word) {
            return vec![format!("({word} not measured)")];
        }
    }
    parts
        .into_iter()
        .filter(|(_, r)| !clear_of(*r, clip, 0.0))
        .map(|(name, r)| format!("{name} {r:?} in {clip:?}"))
        .collect()
}

/// The parts of the card the picture's edges cut at `size` (none, by
/// [`Shape::region`]'s rule), its text measured as [`Shape::of`]
/// measures it before the painter does (TESTS ONLY).
#[cfg(test)]
pub(super) fn cuts_at(env: &Env, size: [f32; 2], cx: &mut Cx) -> Vec<String> {
    let (_, card, shape) = built(env, cx);
    let mut a = cut(super::frame("Backdrop", vec![]), card, &shape, size);
    a.measure(&mut Estimate);
    let path = crate::hit::find(&a, "StartCountdown").expect("the picture");
    cut_parts(crate::hit::actor_at(&a, &path).expect("the picture"))
}

thread_local! {
    /// The prompt's card built for the picture, by the language and level
    /// it was built in: made once (a model of the play's options, the
    /// card), whatever card or dial asks; its backdrop drawn each time
    /// (its pictures are the painter's).
    static BUILT: RefCell<Option<Built>> = const { RefCell::new(None) };
}

/// A part of the card a picture's edge must not cut (a word or a
/// control: a modifier's row whole, a button, a line of text), where it
/// is on the screen.
#[derive(Clone, Debug)]
struct Part {
    rect: [f32; 4],
    /// A modifier's row ("Fewer notes ◂ Off ▸"): what says the picture is
    /// the play's card.
    row: bool,
}

/// The card's place on the screen, Start's and Back's in it, its parts,
/// and the regions found for the pictures' shapes asked.
#[derive(Debug)]
struct Shape {
    card: [f32; 4],
    start: [f32; 4],
    back: Option<[f32; 4]>,
    parts: Vec<Part>,
    regions: RefCell<Vec<([f32; 2], [f32; 4])>>,
}

/// Every part of the card at `path` under `root` (the root
/// [`super::prompt::screen_card`] builds) a picture's edge must not cut:
/// each child of the card's root, and of its `Card` frame, by name, where
/// it is shown and has a box (its text measured), `[left, top, right,
/// bottom]` in `root`'s space; but the card itself (its plate, the look's
/// outline and glass round it: what covers the card's own rectangle).
fn parts_of(root: &Actor, path: &[usize]) -> Vec<(String, [f32; 4])> {
    let id = &crate::hit::IDENTITY;
    let mut paths = Vec::new();
    let Some(card) = crate::hit::actor_at(root, path) else {
        return Vec::new();
    };
    let mut plate = None;
    for (i, child) in card.children().iter().enumerate() {
        let p = [path, &[i]].concat();
        if child.name == "Card" {
            plate = crate::hit::bounds_deep(root, id, &p);
            paths.extend((0..child.children().len()).map(|j| [&p[..], &[j]].concat()));
        } else {
            paths.push(p);
        }
    }
    let the_card = |r: [f32; 4]| plate.is_some_and(|c: [f32; 4]| (0..4).all(|k| (r[k] - c[k]).abs() <= 1.0));
    paths
        .into_iter()
        .filter_map(|p| {
            let a = crate::hit::actor_at(root, &p)?;
            if a.decoration || !crate::hit::shown(root, &p) {
                return None;
            }
            let r = crate::hit::bounds_deep(root, id, &p)?;
            (r[2] > r[0] && r[3] > r[1] && !the_card(r)).then(|| (a.name.clone(), r))
        })
        .collect()
}

/// Whether `rect` is `clear` or more of `region`'s edges: whole inside it
/// or whole outside it.
fn clear_of(rect: [f32; 4], region: [f32; 4], clear: f32) -> bool {
    let inside = rect[0] >= region[0] + clear
        && rect[1] >= region[1] + clear
        && rect[2] <= region[2] - clear
        && rect[3] <= region[3] - clear;
    let outside = rect[2] <= region[0] - clear
        || rect[0] >= region[2] + clear
        || rect[3] <= region[1] - clear
        || rect[1] >= region[3] + clear;
    inside || outside
}

/// Whether `rect` is whole inside `region`.
fn inside(rect: [f32; 4], region: [f32; 4]) -> bool {
    rect[0] >= region[0] && rect[1] >= region[1] && rect[2] <= region[2] && rect[3] <= region[3]
}

/// What the card's text measures before the painter has measured it: the
/// theme's face is Iosevka Term, half an em a character, a wide one
/// (Japanese) a whole em; a little more of each, so that a part is never
/// smaller than drawn.
struct Estimate;

impl TextMeasure for Estimate {
    fn measure(&mut self, text: &str, style: &TextStyle) -> RunMetrics {
        let size = style.size();
        let ems: f32 = text.chars().map(|c| if wide(c) { 1.05 } else { 0.56 }).sum();
        let advance = ems * size;
        RunMetrics {
            advance,
            ink: [0.0, -size, advance, 0.0],
            baseline: style.line_height() * 0.8,
        }
    }
}

/// Whether `c` is drawn a whole em wide (East Asian wide or fullwidth).
fn wide(c: char) -> bool {
    matches!(
        u32::from(c),
        0x1100..=0x115F
            | 0x2E80..=0x303E
            | 0x3041..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA000..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
    )
}

impl Shape {
    fn of(card: &Actor, start: Option<[f32; 4]>) -> Shape {
        let id = &crate::hit::IDENTITY;
        let mut measured = card.clone();
        measured.measure(&mut Estimate);
        let at = |name: &str| crate::hit::find(&measured, name).and_then(|p| crate::hit::bounds_deep(&measured, id, &p));
        let card = at("Card").unwrap_or([SCREEN[0] * 0.25, SCREEN[1] * 0.25, SCREEN[0] * 0.75, SCREEN[1] * 0.75]);
        let parts = parts_of(&measured, &[])
            .into_iter()
            .map(|(name, rect)| Part {
                rect,
                row: name.starts_with("Opt."),
            })
            .collect();
        Shape {
            card,
            start: at("Start").or(start).unwrap_or([card[2] - 240.0, card[3] - 100.0, card[2] - 40.0, card[3] - 40.0]),
            back: at("Back"),
            parts,
            regions: RefCell::default(),
        }
    }

    /// The part of the screen a picture `size` big shows (`[left, top,
    /// right, bottom]`, screen pixels, in the picture's shape), chosen
    /// from the card's layout, found once a shape: its right and bottom
    /// edges past the card's by [`PAST`], its left and top edges in the
    /// gaps between the card's parts, every part [`CLEAR`] of all four
    /// (whole inside or whole outside), Start whole inside; of those,
    /// one with Back whole inside before one without (a card's narrow
    /// picture, where Back beside Start would make it as tall as the
    /// whole card and cut its title), then one with a modifier's row
    /// whole inside and an area within [`AREA_RANGE`] of the card's,
    /// then within the range, then any, the nearest [`AREA`] of it, then
    /// the least screen past the card.
    fn region(&self, size: [f32; 2]) -> [f32; 4] {
        if let Some((_, r)) = self.regions.borrow().iter().find(|(s, _)| *s == size) {
            return *r;
        }
        let r = self.find(size);
        self.regions.borrow_mut().push((size, r));
        r
    }

    fn find(&self, [w, h]: [f32; 2]) -> [f32; 4] {
        let [l, t, r, b] = self.card;
        let card_area = (r - l) * (b - t);
        let aspect = (w / h.max(1e-3)).max(1e-3);
        let most_left = self.start[0] - CLEAR;
        let steps = |[lo, hi]: [f32; 2]| (0..=((hi - lo) / 2.0) as usize).map(move |i| lo + 2.0 * i as f32);
        // (tier, distance from AREA, screen past the card): least first.
        let mut best: Option<((u8, f32, f32), [f32; 4])> = None;
        let mut left = (l - PAST[1]).floor().max(0.0);
        while left <= most_left {
            for past_r in steps(PAST) {
                let right = r + past_r;
                let rh = (right - left) / aspect;
                for past_b in steps(PAST) {
                    let bottom = b + past_b;
                    let region = [left, bottom - rh, right, bottom];
                    if region[1] < 0.0
                        || right > SCREEN[0]
                        || bottom > SCREEN[1]
                        || !inside(self.start, region)
                        || !self.parts.iter().all(|p| clear_of(p.rect, region, CLEAR))
                    {
                        continue;
                    }
                    let share = (right - left) * rh / card_area;
                    let in_range = (AREA_RANGE[0]..=AREA_RANGE[1]).contains(&share);
                    let row = self.parts.iter().any(|p| p.row && inside(p.rect, region));
                    let back = self.back.is_none_or(|k| inside(k, region));
                    let tier = match (back, in_range, row) {
                        (true, true, true) => 0,
                        (true, true, false) => 1,
                        (true, false, _) => 2,
                        (false, true, _) => 3,
                        (false, false, _) => 4,
                    };
                    let key = (tier, (share - AREA).abs(), past_r + past_b);
                    if best.as_ref().is_none_or(|(k, _)| key < *k) {
                        best = Some((key, region));
                    }
                }
            }
            left += 1.0;
        }
        best.map(|(_, region)| region).unwrap_or_else(|| {
            // No region cuts nothing (a shape no layout allows): the
            // whole card with its margins, in the picture's shape.
            let (cw, ch) = (r - l + 2.0 * PAST[0], b - t + 2.0 * PAST[0]);
            let (rw, rh) = if cw / ch > aspect { (cw, cw / aspect) } else { (ch * aspect, ch) };
            let mid = [(l + r) / 2.0, (t + b) / 2.0];
            [mid[0] - rw / 2.0, mid[1] - rh / 2.0, mid[0] + rw / 2.0, mid[1] + rh / 2.0]
        })
    }
}

/// The sample's state, its card and its shape, and the language and
/// level they were built in.
type Built = ((&'static str, bool), PromptState, Actor, Rc<Shape>);

/// The sample's state, its card and its shape on the screen, built once
/// a language and level.
fn built(env: &Env, cx: &mut Cx) -> (PromptState, Actor, Rc<Shape>) {
    let key = (ddi_l10n::current().tag, ddi_l10n::advanced());
    let had = BUILT.with_borrow(|b| {
        b.as_ref()
            .filter(|(k, ..)| *k == key)
            .map(|(_, state, card, shape)| (state.clone(), card.clone(), shape.clone()))
    });
    if let Some(had) = had {
        return had;
    }
    let state = sample(env);
    let (card, start) = super::prompt::screen_card(env, state.clone(), SCREEN, cx);
    let shape = Rc::new(Shape::of(&card, start));
    BUILT.with_borrow_mut(|b| *b = Some((key, state.clone(), card.clone(), shape.clone())));
    (state, card, shape)
}

/// Start's fill `t` seconds into the live picture (0: the still).
fn fill(seconds: f32, t: f64) -> Option<f32> {
    if seconds <= 0.0 {
        return None;
    }
    if t <= 0.0 {
        return Some(STILL_AT);
    }
    let into = t % (f64::from(seconds) + HOLD);
    Some(((into / f64::from(seconds)) as f32).clamp(0.0, 1.0))
}

/// The card over `backdrop` in a picture `size` big, cut to its lower
/// right corner ([`Shape::region`]; round PX-I, the maintainer: "crop it
/// to about a quarter of the area, so the Start button is more in focus
/// but still the rest of the window is recognizable"): Start and its
/// fill the subject, Back whole beside it, a modifier's row above where
/// the shape allows, the card's right and bottom edges and the song's
/// picture past them, no word and no control cut by the picture's edges
/// (round PX-G's rule). The cut is the picture's edge, no fade (a fade
/// over the cut edges was compared and read as a vignette over the card;
/// round PX-I's sheet).
fn cut(backdrop: Actor, card: Actor, shape: &Shape, [w, h]: [f32; 2]) -> Actor {
    let [l, t, r, b] = shape.region([w, h]);
    let zoom = (w / (r - l)).min(h / (b - t));
    let mid = [(l + r) / 2.0, (t + b) / 2.0];
    let mut inner = super::frame("Prompt", vec![super::frame("PromptPicture", vec![backdrop, card])]);
    call(&mut inner, "xy", &[-mid[0] * zoom, -mid[1] * zoom]);
    call(&mut inner, "zoom", &[zoom]);
    let mut clipped = super::frame("StartCountdown", vec![inner]);
    clipped.clip = Some([-w / 2.0, -h / 2.0, w / 2.0, h / 2.0]);
    // (Its holder renames what it is given: the picture keeps its name
    // inside, for [`cut_parts`].)
    super::frame("StartCountdownPicture", vec![clipped])
}


/// The sample play's prompt, ready for Start: Some Things Must's Hard
/// chart, a new player's options as its rows, the quiet line beside the
/// buttons; no diagram (above the cut) and no volume.
fn sample(env: &Env) -> PromptState {
    let settings = &Settings::default();
    use crate::state::history::timing::Verdict;
    let info = PromptInfo {
        timing: Some(timing_hint(&Verdict::Inconclusive { plays: 0, hits: 0 }, false)),
        ..PromptInfo::for_chart(
            "Some Things Must (OutFox Edit)".into(),
            "Sevish".into(),
            Some(PromptChart {
                layout: "dance-single".into(),
                difficulty: ddi_chart::Difficulty::Hard,
                meter: 13,
                rating: None,
                style: "Single".into(),
            }),
            settings,
            Badge::None,
        )
    };
    let mut state = PromptState {
        info,
        step: PromptStep::Ready,
        picture: Some(super::prompt::PromptPicture {
            source: "songs/some-things-must/sevish-bg.png".into(),
            aspect: 16.0 / 9.0,
            frame: Some(4.0 / 3.0),
            brightness: 0.6,
            filter: Some(([0.5, 0.3], 0.4)),
        }),
        without_volume: true,
        ..PromptState::default()
    };
    let options = super::prompt_options::PlayOptions::new(settings.clone(), "dance-single", env.platform);
    options.show(&mut state);
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fill_counts_then_holds_and_the_still_is_part_way() {
        assert_eq!(fill(0.0, 1.0), None);
        assert_eq!(fill(3.0, 0.0), Some(STILL_AT));
        assert_eq!(fill(3.0, 1.5), Some(0.5));
        assert_eq!(fill(3.0, 3.4), Some(1.0));
        let again = fill(3.0, 3.0 + HOLD + 0.3).unwrap();
        assert!((again - 0.1).abs() < 1e-4);
    }

    /// The picture is the card's lower right corner (round PX-I, again):
    /// no word and no control cut by its edges, Start whole in it, the
    /// card's right and bottom edges with a little of the screen past
    /// them (tens of pixels), its left and top cut; a dial's (at 1280×720,
    /// 1688×780 and 780×1688) with Back whole beside Start and a
    /// modifier's row above them, about a quarter of the card's area (a
    /// third where the row needs it); a card's narrow one Start alone,
    /// Back whole outside it; in English and Japanese.
    #[test]
    fn the_picture_is_the_card_s_corner_and_cuts_no_word() {
        for lang in ["en", "ja"] {
            assert!(ddi_l10n::set_language(lang));
            let env = super::super::test_kit::env();
            let mut cx = Cx::new(
                false,
                ddi_actor::screen::Viewport::new(SCREEN, SCREEN, 1.0),
                0.0,
                0.0,
                None,
                Rc::default(),
            );
            let (_, _, shape) = built(&env, &mut cx);
            let [l, t, r, b] = shape.card;
            let card_area = (r - l) * (b - t);
            for size in [[705.6, 369.6], [756.0, 396.0], [1176.0, 616.0], [66.0, 84.0], [66.0, 76.0]] {
                let region = shape.region(size);
                let share = (region[2] - region[0]) * (region[3] - region[1]) / card_area;
                if std::env::var_os("DDI_COUNTDOWN_SHARES").is_some() {
                    eprintln!("{lang} {size:?}: region {region:?}, {share:.3} of the card {:?}", shape.card);
                }
                let cuts = cuts_at(&env, size, &mut cx);
                assert!(cuts.is_empty(), "{lang} {size:?}: {cuts:#?}");
                assert!(inside(shape.start, region), "{lang} {size:?}: Start");
                let (past_r, past_b) = (region[2] - r, region[3] - b);
                assert!((PAST[0]..=PAST[1]).contains(&past_r), "{lang} {size:?}: {past_r}");
                assert!((PAST[0]..=PAST[1]).contains(&past_b), "{lang} {size:?}: {past_b}");
                assert!(region[0] > l && region[1] > t, "{lang} {size:?}: the card's left or top in {region:?}");
                if size[0] > size[1] {
                    assert!(inside(shape.back.unwrap(), region), "{lang} {size:?}: Back");
                    assert!(shape.parts.iter().any(|p| p.row && inside(p.rect, region)), "{lang} {size:?}: no row");
                    assert!((AREA_RANGE[0]..=AREA_RANGE[1]).contains(&share), "{lang} {size:?}: {share}");
                    assert!(past_r <= 48.0 && past_b <= 48.0, "{lang} {size:?}: {region:?}");
                }
            }
        }
        assert!(ddi_l10n::set_language("en"));
    }
}
