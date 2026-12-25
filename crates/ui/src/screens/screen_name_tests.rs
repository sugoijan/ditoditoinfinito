//! Every full screen says its name ([`super::ThemeState::screen`]) as it
//! comes on top, and again once a screen over it has gone: what opens
//! over a screen is laid out by it ([`super::dialog_fit`]).

use std::cell::RefCell;
use std::rc::Rc;

use super::audience::AudienceScreen;
use super::history::{HistoryScreen, HistorySource};
use super::online::{OnlinePage, OnlineScreen};
use super::prompt::PromptStep;
use super::test_kit::{env, fixed_find, top};
use super::tests::Cover;
use super::{COMPACT, DESIGN, Env, sample};
use crate::TextMode;
use crate::state::audience::tests::{AUDIENCE_LINK, arrive, room};
use crate::state::history::Plays;
use crate::state::online::Platform;
use crate::state::online::tests::{err, rig};
use crate::state::room::RoomClient;
use crate::testing::Harness;
use ddi_actor::Drawn;

type Open = fn(&mut Harness, &Env);

/// Every full screen: its layer's name, the name it says, and how it is
/// opened.
const SCREENS: &[(&str, &str, Open)] = &[
    ("start", "start", |h, e| {
        h.push(sample::start_screen(e, true))
    }),
    ("multiplayer", "multiplayer", |h, e| {
        h.push(sample::multiplayer_screen(e))
    }),
    ("select", "select", |h, e| {
        h.push(sample::select_screen(e, None))
    }),
    // A room's.
    ("select", "select", |h, e| {
        h.push(sample::room_screen(e, RoomClient::shared(0, 1)));
    }),
    ("editor", "editor", |h, e| {
        h.push(sample::editor_screen(e, false))
    }),
    // Settings: its first page, a section, a room's.
    ("options", "options", |h, e| {
        h.push(sample::options_screen(e, None))
    }),
    ("options", "options", |h, e| {
        h.push(sample::options_section_screen(e, None))
    }),
    ("options", "options", |h, e| {
        h.push(sample::room_settings_screen(e, RoomClient::shared(0, 1)));
    }),
    ("play-prompt", "prompt", |h, e| {
        h.push(sample::prompt_screen(e, PromptStep::Ready));
    }),
    ("results", "results", |h, e| {
        h.push(sample::results_screen(e))
    }),
    ("history", "history", |h, e| {
        let plays = Plays::new(Rc::new(ddi_platform::history::MemoryPlayStore::default()));
        let source = HistorySource::new(plays, Rc::new(Vec::new), Rc::new(|_, _| false));
        h.push(HistoryScreen::new(e.clone(), source));
    }),
    ("credits", "credits", |h, e| {
        h.push(sample::credits_screen(e, &super::credits::sample()));
    }),
    // The pages, each by its own name.
    ("calibration", "calibration", |h, e| {
        h.push(sample::calibration_screen(e))
    }),
    ("announcer-studio", "announcer-studio", |h, e| {
        h.push(sample::studio_screen(e))
    }),
    ("experimental", "experimental", |h, e| {
        let store = super::experimental::stored();
        h.push(super::experimental::screen(
            e,
            store,
            Rc::new(|_| {}),
            None,
            None,
        ));
    }),
    ("find-songs", "find-songs", |h, e| {
        h.push(super::find_songs::screen(
            e.clone(),
            fixed_find(Default::default()),
        ))
    }),
    ("join-link", "join-link", |h, e| {
        online(h, e, OnlinePage::JoinLink)
    }),
    ("invite", "invite", |h, e| {
        online(
            h,
            e,
            OnlinePage::Invite(crate::state::online::tests::INVITE.into()),
        );
    }),
    ("audience", "audience", |h, e| {
        let server = room(
            &ddi_room::ManualClock::new(5_000),
            ddi_room::RoomPolicy::default().with_live().with_audience(),
        );
        let seat = arrive(&server, "carol", AUDIENCE_LINK, 5_000).expect("a seat");
        let seat = Rc::new(RefCell::new(seat));
        h.push(AudienceScreen::new(e.clone(), seat, Rc::new(|_, _| {})));
    }),
];

/// The full screens that say no name: the developer's own, which have no
/// [`ThemeState`](super::ThemeState) and open nothing laid out by one
/// (the core's, the widgets', a studio scene's picture on the web).
const UNNAMED: &[&str] = &["dev", "widgets", "picture"];

fn online(h: &mut Harness, env: &Env, page: OnlinePage) {
    let r = rig(Platform::Web, Box::new(|_| err(401, "signed_out")));
    h.push(OnlineScreen::new(
        env.clone(),
        r.online,
        page,
        Rc::new(|_, _| {}),
    ));
}

/// Fails where `h` shows one full screen alone that is not one of
/// [`SCREENS`]: for a walk of the screens, so that a new one joins them.
/// (A dialog opened over nothing is no screen: a screen draws its ground
/// first, over the whole window.)
pub(super) fn assert_known(h: &Harness) {
    let layers = h.ui.layers();
    let mut screens = layers.iter().filter(|l| !l.overlay);
    let (Some(screen), None) = (screens.next(), screens.next()) else {
        return;
    };
    let window = h.ui.viewport().screen;
    let ground = h.drawn.iter().find_map(|d| match d {
        Drawn::Quad(q) => Some(q.diffuse[0][3] >= 1.0 && q.transform[0] >= window.width),
        _ => None,
    });
    let known = SCREENS.iter().any(|s| s.0 == screen.name) || UNNAMED.contains(&&*screen.name);
    assert!(
        known || ground != Some(true),
        "{:?} is not in `screen_name_tests::SCREENS`",
        screen.name
    );
}

#[test]
fn every_full_screen_says_its_name_as_it_comes_on_top() {
    let mut wrong = Vec::new();
    for (size, design) in [([1280.0, 720.0], DESIGN), ([390.0, 844.0], COMPACT)] {
        for (at, (layer, name, open)) in SCREENS.iter().enumerate() {
            let env = env();
            let mut h = Harness::with_gestures(design, size, 1.0, TextMode::Own, false);
            let mut check = |when: &str, name: &str| {
                let said = env.state.borrow().screen.clone();
                if said != name {
                    wrong.push(format!("{layer} (no. {at}) at {size:?}, {when}: {said:?}"));
                }
            };
            let covered = |env: &Env| env.state.borrow_mut().screen = "another".into();
            // Over a screen of another name.
            h.push(Cover);
            covered(&env);
            open(&mut h, &env);
            assert_eq!(top(&h), *layer);
            check("opened", name);
            h.run(1.0);
            check("open", name);
            // A screen over it that says its own, and goes.
            h.push(Cover);
            covered(&env);
            h.run(1.0);
            check("under another", "another");
            h.key_down("Enter", "Enter");
            h.frame(1.0 / 60.0);
            check("uncovered", name);
            h.run(1.0);
            assert_eq!(top(&h), *layer);
            check("on top again", name);
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
