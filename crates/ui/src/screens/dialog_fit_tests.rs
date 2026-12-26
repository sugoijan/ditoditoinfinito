//! The dialogs on a phone: held upright each is zoomed as the screens
//! under it are ([`super::compact_fit`]), its panel and its buttons on
//! the screen; on its side, and in a tall window that is no phone's, it
//! is drawn as laid out, but a question and the folders' offer over a
//! screen that is zoomed there too ([`super::dialog_fit`]).

use std::cell::RefCell;
use std::rc::Rc;

use super::data::{
    ImportReportView, ImportView, Notice, PackEntry, PlayRow, ShareRow, SharesState, SharesView,
};
use super::dialog::ConfirmDialog;
use super::folders_offer::FoldersOfferDialog;
use super::online_home::SignInDialog;
use super::options_dialogs::{KeyDialog, SharesDialog, TokenDialog};
use super::room::{EndedDialog, NEVER_IN};
use super::select_dialogs::{
    ImportDialog, Manage, ManageDialog, NoticesDialog, PlaysDialog, ShareDialog, VolumeDialog,
};
use super::test_kit::env;
use super::{COMPACT, DESIGN, Env, compact_fit, narrow_fit, sample};
use crate::testing::Harness;
use crate::{PointerKind, PointerPhase, Screen, TextMode};
use ddi_actor::Drawn;

const UPRIGHT: [f32; 2] = [390.0, 844.0];
const SIDEWAYS: [f32; 2] = [844.0, 390.0];
/// A tablet held upright: tall, on the full design.
const TALL: [f32; 2] = [800.0, 1280.0];
/// How high every dialog's button is, before its zoom.
const BUTTON: f32 = 40.0;

fn shown(size: [f32; 2], dialog: impl Screen + 'static) -> Harness {
    let design = if size == TALL { DESIGN } else { COMPACT };
    let mut h = Harness::new(design, size, 1.0, TextMode::Own);
    h.push(dialog);
    h.run(0.5);
    h
}

fn within(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 0.01
        && inner[1] >= outer[1] - 0.01
        && inner[2] <= outer[2] + 0.01
        && inner[3] <= outer[3] + 0.01
}

/// The texts drawn: what each says and its box's left, baseline and right.
fn texts(h: &Harness) -> Vec<(&str, [f32; 3])> {
    h.drawn
        .iter()
        .filter_map(|d| match d {
            Drawn::Text(t) => {
                let [k, _, _, _, x, y] = t.transform;
                Some((&*t.text, [x, y, x + t.metrics.advance * k]))
            }
            _ => None,
        })
        .collect()
}

/// The dialog `make` makes, zoomed as the screens are with a phone upright
/// and not zoomed elsewhere: its panel on the screen, each of `buttons`
/// and every text in the panel; the upright one.
fn assert_fits<S: Screen + 'static>(make: impl Fn() -> S, buttons: &[&str]) -> Harness {
    assert_fits_in(make, buttons, &[SIDEWAYS, TALL])
}

/// [`assert_fits`], not zoomed in windows of the sizes `plain`.
fn assert_fits_in<S: Screen + 'static>(
    make: impl Fn() -> S,
    buttons: &[&str],
    plain: &[[f32; 2]],
) -> Harness {
    let check = |size: [f32; 2]| {
        let h = shown(size, make());
        let vp = h.ui.viewport().screen;
        let (_, zoom, _) = compact_fit(&env(), vp);
        let rect = |name: &str| {
            h.ui.bounds(name)
                .unwrap_or_else(|| panic!("{size:?}: no {name}"))
        };
        let [_, top, _, bottom] = rect(buttons[buttons.len() - 1]);
        let drawn = (bottom - top) / BUTTON;
        assert!(
            (drawn - zoom).abs() < 0.001,
            "{size:?}: zoomed {drawn}, not {zoom}"
        );
        let panel = rect("Panel");
        let screen = [0.0, 0.0, vp.width, vp.height];
        assert!(
            within(panel, screen),
            "{size:?}: the panel {panel:?} in {screen:?}"
        );
        let middle = (panel[0] + panel[2]) / 2.0;
        assert!(
            (middle - vp.width / 2.0).abs() < 0.01,
            "{size:?}: the panel's middle at {middle}"
        );
        for name in buttons {
            let b = rect(name);
            assert!(
                within(b, panel),
                "{size:?}: {name} {b:?} in the panel {panel:?}"
            );
        }
        for (text, [left, _, right]) in texts(&h) {
            let inside = left >= panel[0] && right <= panel[2];
            assert!(inside, "{size:?}: {text:?} {left}..{right} in {panel:?}");
        }
        (h, zoom)
    };
    for &size in plain {
        assert_eq!(check(size).1, 1.0, "{size:?}");
    }
    let (h, zoom) = check(UPRIGHT);
    assert!(zoom > 1.5, "{zoom}");
    h
}

/// Button `name`, alone on the buttons' last line, ends where the rows do.
fn assert_ends_at_the_right(h: &Harness, name: &str) {
    let rect = |name: &str| h.ui.bounds(name).expect("drawn");
    let (button, row) = (rect(name), rect("Row0"));
    assert!((button[2] - row[2]).abs() < 0.1, "{button:?}, {row:?}");
}

#[test]
fn a_question_fits_a_phone() {
    let answered = Rc::new(RefCell::new(0));
    let make = || {
        let answered = answered.clone();
        ConfirmDialog::new(
            env(),
            "Delete the play history?",
            "Deletes the 12 plays kept here, and the bests and lamps they give; it cannot be undone.",
            "Delete",
            Rc::new(move |_| *answered.borrow_mut() += 1),
        )
        .with_extra("Export first", Rc::new(|_| {}))
    };
    let mut h = assert_fits(make, &["Cancel", "Extra", "Confirm"]);
    // Its buttons are where they are drawn.
    h.tap(PointerKind::Touch, "Confirm");
    assert_eq!(*answered.borrow(), 1);
}

fn pack(name: &str) -> PackEntry {
    PackEntry {
        name: Some(name.into()),
        removable: true,
        rereadable: true,
        ..Default::default()
    }
}

#[test]
fn managing_songs_fits_a_phone() {
    let what = Manage::Song {
        id: "s".into(),
        title: "Some Things Must".into(),
        pack: pack("Community Selections"),
        songs: 38,
    };
    let make = || ManageDialog::new(env(), what.clone(), None, false);
    assert_fits(make, &["Cancel", "Reread", "RemoveSong", "RemovePack"]);
}

#[test]
fn sharing_songs_fits_a_phone_its_title_cut_to_the_panel() {
    let title = "A Name Too Long For Any Panel ".repeat(3);
    let make = || {
        ShareDialog::new(
            env(),
            "Community Selections".into(),
            vec!["a".into()],
            Some(title.clone()),
            Rc::default(),
            None,
        )
    };
    assert_fits(make, &["Expiry.1h", "Expiry.1m", "Cancel"]);
}

/// A title that tells what to do is no name to cut: whole on a phone on
/// its side.
#[test]
fn a_title_to_be_read_whole_is() {
    let title = "You're not in this room. Ask its host for the invite link.";
    let h = shown(
        SIDEWAYS,
        EndedDialog::new(env(), NEVER_IN, title, "A room's page lets nobody in."),
    );
    assert!(h.texts().iter().any(|t| t == title), "{:?}", h.texts());
}

#[test]
fn adding_songs_fits_a_phone_its_report_following_a_finger() {
    let view = ImportView {
        folders: true,
        report: Some(ImportReportView::Worded {
            summary: "Imported 38 songs.".into(),
            error: false,
            sections: vec![(
                "Imported with problems".into(),
                (0..60).map(|i| format!("Song {i}")).collect(),
            )],
        }),
        ..Default::default()
    };
    let make = || ImportDialog::new(env(), Rc::new(RefCell::new(view.clone())), None);
    let mut h = assert_fits(make, &["Report", "Close"]);
    // Its report goes with a finger on it, one for one.
    let at = h.centre("Report");
    h.pointer(1, PointerKind::Touch, PointerPhase::Down, at);
    let mut song = |up: f32| {
        h.pointer(
            1,
            PointerKind::Touch,
            PointerPhase::Move,
            [at[0], at[1] - up],
        );
        h.frame(0.1);
        let texts = texts(&h);
        texts.iter().find(|t| t.0 == "Song 7").expect("Song 7").1[1]
    };
    let moved = song(40.0) - song(100.0);
    assert!((moved - 60.0).abs() < 0.1, "{moved}");
}

#[test]
fn the_notices_fit_a_phone() {
    let notices = vec![Notice {
        text: "3 songs could not be read from this browser's storage.".into(),
        link: Some(("Remove them".into(), "x".into())),
        error: true,
    }];
    let make = || NoticesDialog::new(env(), notices.clone());
    assert_fits(make, &["Link0", "Close"]);
}

#[test]
fn a_charts_plays_fit_a_phone() {
    const MODS: &str = "C550 · mirror · hidden · no holds · little";
    let plays: Vec<PlayRow> = (0..12)
        .map(|i| PlayRow {
            id: format!("p{i}"),
            when: "2026-10-16 14:03".into(),
            grade: "AAA".into(),
            score: "987,650".into(),
            ruleset: "DDI".into(),
            mods: MODS.into(),
            ..Default::default()
        })
        .collect();
    let make = || PlaysDialog::new(env(), "Hard 9", None, plays.clone(), None);
    let h = assert_fits(make, &["Row0", "Close"]);
    assert!(h.texts().iter().any(|t| t == MODS), "{:?}", h.texts());
    assert_ends_at_the_right(&h, "Close");
}

#[test]
fn the_volume_fits_a_phone() {
    assert_fits(|| VolumeDialog::new(env(), None), &["Close"]);
}

#[test]
fn the_sharing_token_fits_a_phone() {
    let make = || TokenDialog::new(env(), "", Rc::new(|_, _| {}));
    assert_fits(make, &["TokenField", "Cancel", "Save"]);
}

/// What the key's dialog waits for is said whole, on lines, at every size.
#[test]
fn a_keys_prompt_fits_a_phone() {
    use ddi_l10n::msg::options as m;
    let key = || KeyDialog::new(env(), "Left", Rc::new(|_, _| {}));
    let on_pad = || {
        let nothing = Rc::new(|_, _: &mut _| {});
        KeyDialog::for_pad(env(), "Left", "x", Default::default(), vec![], nothing)
    };
    assert_fits(key, &["Cancel"]);
    assert_fits(on_pad, &["Cancel"]);
    let whole = |mut h: Harness, prompt: &str| {
        assert!(h.texts().join(" ").contains(prompt), "{:?}", h.texts());
        // What it says of a key it cannot take is under the prompt, over
        // its button.
        h.key("Backspace", "Backspace");
        let ys: Vec<f32> = texts(&h).iter().map(|t| t.1[1]).collect();
        assert!(ys.is_sorted_by(|a, b| a < b), "{:?}", texts(&h));
    };
    for size in [UPRIGHT, SIDEWAYS, TALL] {
        whole(shown(size, key()), &m::key_prompt());
        whole(shown(size, on_pad()), &m::key_prompt_pad());
    }
}

#[test]
fn the_shares_fit_a_phone() {
    let shares: Vec<ShareRow> = (0..12)
        .map(|i| ShareRow {
            link: format!("https://example.org/#/s/{i}"),
            summary: ddi_library::share::ShareSummary {
                id: format!("s{i}"),
                pack: "A pack with a long name that somebody typed one evening ".repeat(2),
                songs: 14,
                bytes: 1.2e8,
                created_at: 0,
                expires_at: None,
                finished: true,
                mine: true,
            },
        })
        .collect();
    let make = || {
        let feed = SharesView {
            state: SharesState::Ready,
            admin: false,
            shares: shares.clone(),
            error: None,
        };
        SharesDialog::new(
            env(),
            Rc::new(RefCell::new(feed)),
            Rc::new(|_| {}),
            Rc::new(|_, _| false),
        )
    };
    let h = assert_fits(make, &["Row0", "Close"]);
    assert_ends_at_the_right(&h, "Close");
}

#[test]
fn the_folders_offer_fits_a_narrow_window() {
    let folders = vec!["/Applications/ITGmania/Songs".into()];
    let make = || FoldersOfferDialog::new(env(), folders.clone(), Rc::new(|_, _| {}));
    assert_fits(make, &["Decline", "Add"]);
}

#[test]
fn signing_in_fits_a_phone() {
    use crate::state::online::tests::{err, rig};
    use crate::state::online::{Dest, Platform};
    let r = rig(
        Platform::Web,
        Box::new(|req| match req.path.as_str() {
            "/me" => err(401, "signed_out"),
            _ => None,
        }),
    );
    let make = || SignInDialog::new(env(), r.online.clone(), Dest::Home, Rc::default());
    // In a tall window it is zoomed as the multiplayer home under it is.
    assert_fits_in(make, &["Cancel", "Confirm"], &[SIDEWAYS]);
}

type Open = fn(&mut Harness, &Env);

/// How much larger than laid out the button `name` of the dialog `dialog`
/// opens is, over `screens` one on the other, the last at rest, in a
/// window of `size`; and the two fits' zooms there.
fn zoom_over(screens: &[Open], dialog: Open, name: &str, size: [f32; 2]) -> (f32, [f32; 2]) {
    let design = if size == TALL { DESIGN } else { COMPACT };
    let e = env();
    let mut h = Harness::new(design, size, 1.0, TextMode::Own);
    for screen in screens {
        screen(&mut h, &e);
        h.run(2.0);
    }
    dialog(&mut h, &e);
    h.run(0.5);
    let [_, top, _, bottom] = h.ui.bounds(name).expect(name);
    let vp = h.ui.viewport().screen;
    let fits = [compact_fit(&e, vp).1, narrow_fit(&e, vp).1];
    ((bottom - top) / BUTTON, fits)
}

fn question(h: &mut Harness, e: &Env) {
    let ask = ConfirmDialog::new(e.clone(), "Sure?", "It goes.", "Go", Rc::new(|_| {}));
    assert!(h.ui.push_dialog(ask));
}

fn offer(h: &mut Harness, e: &Env) {
    let folders = vec!["/Applications/ITGmania/Songs".into()];
    let offer = FoldersOfferDialog::new(e.clone(), folders, Rc::new(|_, _| {}));
    assert!(h.ui.push_dialog(offer));
}

fn sign_in(h: &mut Harness, e: &Env) {
    use crate::state::online::{Dest, Platform};
    let online = sample::online(Platform::Desktop);
    let sign_in = SignInDialog::connecting(e.clone(), online, Dest::Home, "chat", None);
    assert!(h.ui.push_dialog(sign_in));
}

fn start(h: &mut Harness, e: &Env) {
    h.push(sample::start_screen(e, true));
}

fn home(h: &mut Harness, e: &Env) {
    h.push(sample::multiplayer_screen(e));
}

fn editor(h: &mut Harness, e: &Env) {
    h.push(sample::editor_screen(e, false));
}

fn select(h: &mut Harness, e: &Env) {
    h.push(sample::select_screen(e, None));
}

fn settings(h: &mut Harness, e: &Env) {
    h.push(sample::options_screen(e, None));
}

/// A question and the folders' offer are as large as the screen they open
/// over: the start menu, the multiplayer home and the editor are zoomed
/// in a tall window that is no phone's too, the others are not; whether
/// the screen stands alone (the web) or over others (the desktop).
#[test]
fn a_question_is_as_large_as_the_screen_it_opens_over() {
    use crate::state::room::RoomClient;
    let screens: [(&str, Open, bool); 9] = [
        ("start", start, true),
        ("home", home, true),
        ("editor", editor, true),
        (
            "room",
            |h, e| h.push(sample::room_screen(e, RoomClient::shared(0, 1))),
            false,
        ),
        ("select", select, false),
        ("settings", settings, false),
        ("results", |h, e| h.push(sample::results_screen(e)), false),
        (
            "calibration",
            |h, e| h.push(sample::calibration_screen(e)),
            false,
        ),
        (
            "prompt",
            |h, e| {
                let step = crate::screens::prompt::PromptStep::Ready;
                h.push(sample::prompt_screen(e, step));
            },
            false,
        ),
    ];
    let mut wrong = Vec::new();
    for (under, screen, zoomed) in screens {
        for (over, dialog, button) in [
            ("question", question as Open, "Cancel"),
            ("offer", offer, "Decline"),
        ] {
            for size in [TALL, UPRIGHT] {
                for stack in [&[screen][..], &[start, screen], &[start, select, screen]] {
                    let (drawn, fits) = zoom_over(stack, dialog, button, size);
                    let zoom = fits[usize::from(zoomed)];
                    if (drawn - zoom).abs() > 0.001 {
                        let n = stack.len();
                        wrong.push(format!(
                            "{over} over {under} ({n}) at {size:?}: {drawn}, not {zoom}"
                        ));
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Also once a screen that was opened over it has closed again.
#[test]
fn a_question_is_as_large_as_the_screen_come_back_to() {
    let back: Open = |h, _| {
        h.key("Escape", "Escape");
        h.run(2.0);
    };
    for (under, screen) in [("start", start as Open), ("home", home), ("editor", editor)] {
        let stack = [screen, settings, back];
        let (drawn, [_, narrow]) = zoom_over(&stack, question, "Cancel", TALL);
        assert!((drawn - narrow).abs() < 0.001, "{under}: {drawn}");
    }
}

/// The sign-in dialog is zoomed in any narrow window, whatever it opens
/// over.
#[test]
fn signing_in_is_as_large_over_settings_as_over_the_multiplayer_home() {
    for under in [home as Open, settings] {
        for size in [TALL, UPRIGHT] {
            let (drawn, [_, narrow]) = zoom_over(&[under], sign_in, "Cancel", size);
            assert!((drawn - narrow).abs() < 0.001, "{size:?}: {drawn}");
        }
    }
}
