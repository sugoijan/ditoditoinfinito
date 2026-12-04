//! Start countdown's picture (round PX-G, `docs/plans/ui-levels.md`,
//! section 32; cropped in round PX-I, section 34): the start prompt as a
//! play opened from song select shows it, built by the prompt's own code
//! ([`super::prompt::screen_card`]) from a sample play (Some Things
//! Must's Hard chart over its picture, a new player's options), cut to
//! the card's lower right corner, about a quarter of its area, so that
//! Start is the subject and Back and the options above it are cut by the
//! picture's edge; Start's background filling as the countdown fills it
//! ([`super::prompt::fill_start`]): live it counts down over the seconds
//! shown, holds a moment full and starts over; the still part-way; Off
//! the button with no fill.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_actor::Actor;

use super::Env;
use super::chooser::MovingFn;
use super::prompt::{Badge, PromptChart, PromptInfo, PromptState, PromptStep, timing_hint};
use crate::look::call;
use crate::screen::Cx;
use crate::state::settings::Settings;

/// The screen the prompt is built on.
const SCREEN: [f32; 2] = super::DESIGN;

/// The song's picture shown past the card's right and bottom edges
/// (screen pixels), so that the card reads as a card over a screen.
const MARGIN: f32 = 16.0;

/// The most of the song's picture shown past the card's right edge
/// (screen pixels), where the picture moves right to cut Back.
const PAST: f32 = 120.0;

/// The share of the card's area the picture shows (round PX-I: the
/// maintainer's "about a quarter"), in the picture's own shape.
const AREA: f32 = 0.25;

/// The least of the card shown left of Start and above it (screen
/// pixels): Start never at the picture's edge.
const ROOM: f32 = 40.0;

/// Where the still stands: this much of the countdown past.
const STILL_AT: f32 = 0.6;

/// How long the live picture holds Start full before it counts again.
const HOLD: f64 = 0.8;

/// The picture for a countdown of `seconds` (0: Off).
pub fn picture(seconds: f32) -> MovingFn {
    Rc::new(move |env: &Env, size: [f32; 2], t: f64, cx: &mut Cx| {
        let (state, mut card, shape) = built(env, cx);
        super::prompt::fill_start(&mut card, fill(seconds, t));
        let backdrop = super::prompt::screen_backdrop(env, &state, SCREEN, cx);
        cut(backdrop, card, &shape, size)
    })
}

thread_local! {
    /// The prompt's card built for the picture, by the language and level
    /// it was built in: made once (a model of the play's options, the
    /// card), whatever card or dial asks; its backdrop drawn each time
    /// (its pictures are the painter's).
    static BUILT: RefCell<Option<Built>> = const { RefCell::new(None) };
}

/// The card's place on the screen, and Start's and Back's in it.
#[derive(Clone, Copy, Debug)]
struct Shape {
    card: [f32; 4],
    start: [f32; 4],
    back: Option<[f32; 4]>,
}

impl Shape {
    fn of(card: &Actor, start: Option<[f32; 4]>) -> Shape {
        let id = &crate::hit::IDENTITY;
        let at = |name: &str| crate::hit::find(card, name).and_then(|p| crate::hit::bounds_deep(card, id, &p));
        let plate = at("Card");
        let card = plate.unwrap_or([SCREEN[0] * 0.25, SCREEN[1] * 0.25, SCREEN[0] * 0.75, SCREEN[1] * 0.75]);
        Shape {
            card,
            start: start.unwrap_or([card[2] - 240.0, card[3] - 100.0, card[2] - 40.0, card[3] - 40.0]),
            back: at("Back"),
        }
    }

    /// The part of the screen a picture `size` big shows (`[left, top,
    /// right, bottom]`, screen pixels): the card's lower right corner
    /// with [`MARGIN`] of the song's picture past it, [`AREA`] of the
    /// card's area in the picture's shape; where that would show Back
    /// whole (a wide picture), moved right, more of the screen past the
    /// card shown (up to [`PAST`]), so that its left edge is through
    /// Back's middle, and smaller only past that; larger only where Start would not have [`ROOM`] left of it
    /// and above it, never wider or taller than the card with its margins.
    fn region(&self, [w, h]: [f32; 2]) -> [f32; 4] {
        let [l, t, r, b] = self.card;
        let (cw, ch) = (r - l, b - t);
        let aspect = (w / h.max(1e-3)).max(1e-3);
        let (mut right, bottom) = (r + MARGIN, b + MARGIN);
        let mut rw = (AREA * cw * ch * aspect).sqrt();
        let mut rh = rw / aspect;
        if let Some(back) = self.back {
            // Back cut through its middle: more of the screen past the
            // card's right edge (up to [`PAST`]), then a smaller picture.
            let middle = (back[0] + back[2]) / 2.0;
            right += (middle - (right - rw)).clamp(0.0, PAST - MARGIN);
            right = right.min(SCREEN[0]);
            let widest = right - middle;
            if rw > widest {
                rh *= widest / rw;
                rw = widest;
            }
        }
        let need = ((right - self.start[0] + ROOM) / rw).max((bottom - self.start[1] + ROOM) / rh);
        if need > 1.0 {
            rw *= need;
            rh *= need;
        }
        let most = ((cw + 2.0 * MARGIN) / rw).min((ch + 2.0 * MARGIN) / rh);
        if most < 1.0 {
            rw *= most;
            rh *= most;
        }
        [right - rw, bottom - rh, right, bottom]
    }
}

/// The sample's state, its card and its shape, and the language and
/// level they were built in.
type Built = ((&'static str, bool), PromptState, Actor, Shape);

/// The sample's state, its card and its shape on the screen, built once
/// a language and level.
fn built(env: &Env, cx: &mut Cx) -> (PromptState, Actor, Shape) {
    let key = (ddi_l10n::current().tag, ddi_l10n::advanced());
    let had = BUILT.with_borrow(|b| {
        b.as_ref()
            .filter(|(k, ..)| *k == key)
            .map(|(_, state, card, shape)| (state.clone(), card.clone(), *shape))
    });
    if let Some(had) = had {
        return had;
    }
    let state = sample(env);
    let (card, start) = super::prompt::screen_card(env, state.clone(), SCREEN, cx);
    let shape = Shape::of(&card, start);
    BUILT.with_borrow_mut(|b| *b = Some((key, state.clone(), card.clone(), shape)));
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
/// fill the subject, the card's right and bottom edges and the song's
/// picture past them in the picture, Back and the rows above cut by its
/// edges (a wide picture through Back's middle). The cut is the
/// picture's edge, no fade (a fade over the cut
/// edges was compared and read as a vignette over the card; round PX-I's
/// sheet).
fn cut(backdrop: Actor, card: Actor, shape: &Shape, [w, h]: [f32; 2]) -> Actor {
    let [l, t, r, b] = shape.region([w, h]);
    let zoom = (w / (r - l)).min(h / (b - t));
    let mid = [(l + r) / 2.0, (t + b) / 2.0];
    let mut inner = super::frame("Prompt", vec![super::frame("PromptPicture", vec![backdrop, card])]);
    call(&mut inner, "xy", &[-mid[0] * zoom, -mid[1] * zoom]);
    call(&mut inner, "zoom", &[zoom]);
    let mut outer = super::frame("StartCountdown", vec![inner]);
    outer.clip = Some([-w / 2.0, -h / 2.0, w / 2.0, h / 2.0]);
    outer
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

    /// The picture is the card's lower right corner (round PX-I): Start
    /// whole inside with room round it, the card's right and bottom edges
    /// in the picture with the song's picture past them, its left and top
    /// cut by the picture's edges and Back by its left (but where the
    /// picture is wider than 2:1), about a quarter of
    /// its area shown (a little more where Start needs the room, less where
    /// the picture is wide), at the dial's size, a
    /// card's thumbnail, shorter and wider, in English and Japanese.
    #[test]
    fn the_picture_is_the_card_s_corner_round_start() {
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
            let (_, card, shape) = built(&env, &mut cx);
            let [l, t, r, b] = shape.card;
            let card_area = (r - l) * (b - t);
            for size in [[420.0, 220.0], [132.0, 162.0], [420.0, 160.0], [720.0, 200.0], [722.0, 386.0]] {
                let region = shape.region(size);
                let share = (region[2] - region[0]) * (region[3] - region[1]) / card_area;
                assert!((0.1..=0.5).contains(&share), "{lang} {size:?}: {share}");
                if std::env::var_os("DDI_COUNTDOWN_SHARES").is_some() {
                    eprintln!("{lang} {size:?}: region {region:?}, {share:.3} of the card {:?}", shape.card);
                }
                let a = cut(super::super::frame("Backdrop", vec![]), card.clone(), &shape, size);
                let id = &crate::hit::IDENTITY;
                let clip = [-size[0] / 2.0, -size[1] / 2.0, size[0] / 2.0, size[1] / 2.0];
                let at = |n: &str| crate::hit::find(&a, n).and_then(|p| crate::hit::bounds_deep(&a, id, &p));
                let plate = at("Card").unwrap();
                assert!(plate[2] < clip[2] - 1.0 && plate[3] < clip[3] - 1.0, "{lang} {size:?}: {plate:?}");
                assert!(plate[0] < clip[0] && plate[1] < clip[1], "{lang} {size:?}: not cut {plate:?}");
                let start = at("Start").unwrap();
                let back = at("Back").unwrap();
                // (Wider than 2:1, Start's room above it widens the
                // picture past Back.)
                if size[0] <= 2.0 * size[1] {
                    assert!(back[0] < clip[0], "{lang} {size:?}: Back {back:?} whole in {clip:?}");
                }
                assert!(
                    start[0] > clip[0] + 4.0 && start[1] > clip[1] + 4.0 && start[2] < clip[2] && start[3] < clip[3],
                    "{lang} {size:?}: Start {start:?} in {clip:?}"
                );
            }
        }
        assert!(ddi_l10n::set_language("en"));
    }
}
