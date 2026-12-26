//! The check of the sound output the game asks for by itself
//! (`ddi_ui::state::sound_check`, an experiment): the web's way in, from
//! the start menu's press to the output's report and the run's page, and
//! its way on.

use std::cell::RefCell;
use std::rc::Weak;

use ddi_ui::state::settings::Settings;
use ddi_ui::state::sound_check::{Check, Next};

use crate::router::Route;
use crate::ui_host::Host;

thread_local! {
    /// The check asked for, until it is over (the run's page needs one).
    static PENDING: RefCell<Option<Check>> = const { RefCell::new(None) };
    /// Where the player goes once the output is known, while it is not,
    /// and the start menu's host that leaves for it: the last press's, as
    /// the page may have gone and come back since the wait's first.
    static WAITING: RefCell<Option<(Next, Weak<RefCell<Host>>)>> =
        const { RefCell::new(None) };
}

/// The run's mode in its page's address (`mode=`): of a page this game
/// opened itself, never one to link to.
const MODE: &str = "rough";

fn route(next: Next) -> Route {
    match next {
        Next::Songs => Route::Songs,
        Next::Multiplayer => Route::Multiplayer,
    }
}

/// The start menu's press towards `next`, inside its gesture: whether the
/// sound output is looked at first, and the way goes on from here (a
/// moment later, once the browser says its delay; the check's page, if it
/// is asked for, or `next`), the menu (`host`'s screen) leaving as by its
/// other buttons. Not with the switch off, nor where the press
/// starts no sound: it is then asked another time.
pub(crate) fn before(next: Next, in_gesture: bool, host: Weak<RefCell<Host>>) -> bool {
    if !in_gesture || !Settings::cached().sound_check {
        return false;
    }
    crate::select_preview::gesture();
    if WAITING.replace(Some((next, host))).is_none() {
        wasm_bindgen_futures::spawn_local(async move {
            let output = crate::select_preview::output().await;
            let Some((next, host)) = WAITING.take() else {
                return;
            };
            let check = Check::wanted(&Settings::cached(), output, next);
            let to = match &check {
                Some(_) => crate::router::with_testing(
                    format!("#/calibrate/run?mode={MODE}"),
                    &["auto", "bias"],
                ),
                None => route(next).to_hash(),
            };
            let way = Route::parse(&to);
            crate::ui_host::navigate(&host, to, move |goes| {
                // The press's sound goes on only where the page that shows
                // plays on it: no second live output beside a run's, none
                // left running unheard.
                let shows = if goes {
                    way
                } else {
                    crate::router::current_page()
                };
                if !crate::router::plays_previews(&shows) {
                    crate::select_preview::close();
                }
                // Another way taken by then: nothing is asked.
                if goes {
                    PENDING.replace(check);
                }
            });
        });
    }
    true
}

/// The check the run's page of `mode` is for.
pub(crate) fn pending(mode: &str) -> Option<Check> {
    PENDING.with_borrow(|p| p.clone().filter(|_| mode == MODE))
}

/// Whether the address the page was opened at is a run's, which has no
/// check any more (a reload): the start menu is shown, and asks again.
pub(crate) fn is_left_over(route: &Route) -> bool {
    matches!(route, Route::CalibrateRun { mode, .. } if mode == MODE)
        && Settings::cached().sound_check
}

/// The check is over: on to where the player was going, or to `instead`,
/// in the run's place (Back never comes to it again).
pub(crate) fn leave(check: &Check, instead: Option<Route>) {
    PENDING.take();
    crate::router::replace(&instead.unwrap_or(route(check.next)).to_hash());
}
