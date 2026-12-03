//! Start countdown's picture (round PX-G, `docs/plans/ui-levels.md`,
//! section 32): the start prompt as a play opened from song select shows
//! it, cut round its buttons, built by the prompt's own code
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

/// The screen the prompt is built on, and the part of it shown at a
/// picture's natural size (the dial's 420 wide): the card's lower right
/// corner with its buttons, its last rows and the song's picture past it.
const SCREEN: [f32; 2] = super::DESIGN;
const WIDTH: f32 = 420.0;

/// How far past the card's corner the cut goes: some of the song's
/// picture shows, so that the card reads as a card over a screen.
const PAST: [f32; 2] = [40.0, 28.0];

/// Where the still stands: this much of the countdown past.
const STILL_AT: f32 = 0.6;

/// How long the live picture holds Start full before it counts again.
const HOLD: f64 = 0.8;

/// How wide the cut's left edge fades into the dial's ground (natural
/// pixels): the card goes on past it.
const FADE: f32 = 72.0;

/// The picture for a countdown of `seconds` (0: Off).
pub fn picture(seconds: f32) -> MovingFn {
    Rc::new(move |env: &Env, size: [f32; 2], t: f64, cx: &mut Cx| {
        let (state, mut card, start) = built(env, cx);
        super::prompt::fill_start(&mut card, fill(seconds, t));
        let backdrop = super::prompt::screen_backdrop(env, &state, SCREEN, cx);
        cut(env, super::frame("PromptPicture", vec![backdrop, card]), start, size)
    })
}

thread_local! {
    /// The prompt's card built for the picture, by the language and level
    /// it was built in: made once (a model of the play's options, the
    /// card), whatever card or dial asks; its backdrop drawn each time
    /// (its pictures are the painter's).
    static BUILT: RefCell<Option<Built>> = const { RefCell::new(None) };
}

/// The sample's state, its card and Start's place, and the language and
/// level they were built in.
type Built = ((&'static str, bool), PromptState, Actor, Option<[f32; 4]>);

/// The sample's state, its card and Start's place on the screen, built
/// once a language and level.
fn built(env: &Env, cx: &mut Cx) -> (PromptState, Actor, Option<[f32; 4]>) {
    let key = (ddi_l10n::current().tag, ddi_l10n::advanced());
    let had = BUILT.with_borrow(|b| {
        b.as_ref()
            .filter(|(k, ..)| *k == key)
            .map(|(_, state, card, start)| (state.clone(), card.clone(), *start))
    });
    if let Some(had) = had {
        return had;
    }
    let state = sample(env);
    let (card, start) = super::prompt::screen_card(env, state.clone(), SCREEN, cx);
    BUILT.with_borrow_mut(|b| *b = Some((key, state.clone(), card.clone(), start)));
    (state, card, start)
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

/// `shown` cut to `size` round its card's lower right corner (where
/// Start is), its middle at the picture's middle.
fn cut(env: &Env, shown: Actor, start: Option<[f32; 4]>, [w, h]: [f32; 2]) -> Actor {
    let zoom = w / WIDTH;
    let cut = [WIDTH, h / zoom];
    // Start's right edge and bottom are the card's but for its margin
    // (24): the corner, then a little past it.
    let [_, _, r, b] = start.unwrap_or([0.0, 0.0, SCREEN[0] * 0.75, SCREEN[1] * 0.75]);
    let right = (r + 24.0 + PAST[0]).min(SCREEN[0]);
    let bottom = (b + 24.0 + PAST[1]).min(SCREEN[1]);
    let mid = [right - cut[0] / 2.0, bottom - cut[1] / 2.0];
    let mut inner = super::frame("Prompt", vec![shown]);
    call(&mut inner, "xy", &[-mid[0] * zoom, -mid[1] * zoom]);
    call(&mut inner, "zoom", &[zoom]);
    // The left edge fades into the ground: the card goes on past it.
    let ground = env.color("Preview");
    let mut fade = crate::look::quad("Fade", [FADE * zoom, h], ground);
    call(&mut fade, "diffuserightedge", &[ground[0], ground[1], ground[2], 0.0]);
    call(&mut fade, "xy", &[-w / 2.0 + FADE * zoom / 2.0, 0.0]);
    let mut outer = super::frame("StartCountdown", vec![inner, fade]);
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
}
