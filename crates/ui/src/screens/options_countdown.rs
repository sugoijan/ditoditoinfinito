//! Start countdown's picture (round PX-G, `docs/plans/ui-levels.md`,
//! section 32): the start prompt as a play opened from song select shows
//! it, its card whole over the song's picture, built
//! by the prompt's own code
//! ([`super::prompt::screen_picture`]) from a sample play (Some Things
//! Must's Hard chart over its picture, a new player's options), Start's
//! background filling as the countdown fills it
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

/// The song's picture shown round the card (screen pixels), so that the
/// card reads as a card over a screen: both its sides in the picture.
const MARGIN: f32 = 16.0;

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

/// The card's place on the screen.
#[derive(Clone, Copy, Debug)]
struct Shape {
    card: [f32; 4],
}

impl Shape {
    fn of(card: &Actor) -> Shape {
        let id = &crate::hit::IDENTITY;
        let plate = crate::hit::find(card, "Card").and_then(|p| crate::hit::bounds_deep(card, id, &p));
        Shape {
            card: plate.unwrap_or([SCREEN[0] * 0.25, SCREEN[1] * 0.25, SCREEN[0] * 0.75, SCREEN[1] * 0.75]),
        }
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
    let (card, _) = super::prompt::screen_card(env, state.clone(), SCREEN, cx);
    let shape = Shape::of(&card);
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

/// The card over `backdrop` shown whole in a picture `size` big, as
/// large as fits with the song's picture round it: both its sides in the
/// picture, so that it reads as the start prompt's card and where Start
/// sits in it, and no word or control cut (round PX-G's follow-up; its
/// lower part across its width with the top cut between rows was
/// compared at the dial's size, its Start no larger and the card no
/// longer one).
fn cut(backdrop: Actor, card: Actor, shape: &Shape, [w, h]: [f32; 2]) -> Actor {
    let [l, t, r, b] = shape.card;
    let zoom = (w / (r - l + 2.0 * MARGIN)).min(h / (b - t + 2.0 * MARGIN));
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

    /// The card shows whole, both its sides in the picture, and nothing
    /// of it is cut by the picture's edges: every part inside the
    /// picture (round PX-G's follow-up), at the dial's size, a card's
    /// thumbnail, shorter and wider, in English and Japanese.
    #[test]
    fn the_card_shows_whole_across_and_no_row_is_cut() {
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
            for size in [[420.0, 220.0], [132.0, 162.0], [420.0, 160.0], [720.0, 200.0]] {
                {
                    let a = cut(super::super::frame("Backdrop", vec![]), card.clone(), &shape, size);
                    let id = &crate::hit::IDENTITY;
                    let clip = [-size[0] / 2.0, -size[1] / 2.0, size[0] / 2.0, size[1] / 2.0];
                    let inside = |b: [f32; 4]| {
                        b[0] >= clip[0] - 0.5 && b[2] <= clip[2] + 0.5 && b[1] >= clip[1] - 0.5 && b[3] <= clip[3] + 0.5
                    };
                    let at = |n: &str| crate::hit::find(&a, n).and_then(|p| crate::hit::bounds_deep(&a, id, &p));
                    let plate = at("Card").unwrap();
                    assert!(plate[0] > clip[0] && plate[2] < clip[2], "{lang} {size:?}: {plate:?}");
                    assert!(inside(plate), "{lang} {size:?}: {plate:?}");
                    let start = at("Start").unwrap();
                    assert!(inside(start), "{lang} {size:?}: Start {start:?}");
                    let path = crate::hit::find(&a, "Card").unwrap();
                    let parent = &path[..path.len() - 1];
                    let holder = crate::hit::actor_at(&a, parent).unwrap();
                    for (i, c) in holder.children().iter().enumerate() {
                        let mut p = parent.to_vec();
                        p.push(i);
                        if c.name == "Card" || !c.visible {
                            continue;
                        }
                        let m = crate::hit::transform_of(&a, id, &p).unwrap();
                        let y = crate::hit::apply(&m, [0.0, 0.0])[1];
                        assert!(y > clip[1] + 2.0 && y < clip[3] - 2.0, "{lang} {size:?}: {} at {y}", c.name);
                        if let Some(b) = crate::hit::bounds_deep(&a, id, &p) {
                            assert!(inside(b), "{lang} {size:?}: {} {b:?}", c.name);
                        }
                    }
                }
            }
        }
        assert!(ddi_l10n::set_language("en"));
    }
}
