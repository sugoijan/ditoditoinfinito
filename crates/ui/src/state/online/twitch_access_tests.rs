//! Round PC: Settings' Twitch access row never says signed out, or
//! nothing connected, to a person whose access is there: each way it did,
//! over the fake server's HTTP (`tests::rig`).

use std::cell::Cell;
use std::rc::Rc;

use super::api::Method;
use super::tests::{ME, err, ok, rig};
use super::*;
use crate::screens::options_model::TwitchRow;

/// `/me` with `features` connected for `carol`.
fn me_with(features: &[&str]) -> String {
    let mut me: serde_json::Value = serde_json::from_str(ME).unwrap();
    me["twitch"] = serde_json::json!({ "features": features, "login": "carol" });
    me.to_string()
}

/// How the fake server answers `/me`.
#[derive(Clone, Copy, PartialEq)]
enum MeSays {
    Connected,
    Down,
    Never,
}

/// An online state on `platform` whose `/me` says what `says` holds now,
/// and whose Disconnect is never answered.
fn kept_over(platform: Platform, says: Rc<Cell<MeSays>>) -> (Kept, SharedOnline) {
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let r = rig(
        platform,
        Box::new(move |req| match (req.method, req.path.as_str()) {
            (Method::Get, "/me") => match says.get() {
                MeSays::Connected => ok(&me_with(&["bans", "chat"])),
                MeSays::Down => err(503, "unavailable"),
                MeSays::Never => None,
            },
            (Method::Post, "/auth/twitch/disconnect") => None,
            _ => panic!("unexpected {req:?}"),
        }),
    );
    let kept = Kept::new();
    let online = r.online.clone();
    kept.online_or(|| online.clone());
    (kept, r.online)
}

/// Way d: a read of `/me` again (a room's, round RD2) that fails for a
/// moment (the server down, the network gone) took the person for
/// unreachable, and the row said nothing connected; the access is still
/// theirs, so it shows as before.
#[test]
fn a_failed_read_again_keeps_the_access_shown() {
    let says = Rc::new(Cell::new(MeSays::Connected));
    let (kept, online) = kept_over(Platform::Web, says.clone());
    online.borrow_mut().check();
    online.borrow_mut().poll(0);
    assert!(kept.twitch_row().connected());
    says.set(MeSays::Down);
    online.borrow_mut().read_me_again();
    online.borrow_mut().poll(1);
    let row = kept.twitch_row();
    assert!(row.connected(), "{row:?}");
    assert_eq!(row.features, ["bans", "chat"]);
}

/// Way e: Disconnect pressed, the account kept the access it had until
/// `/me` was read again, so a row following it said connected again;
/// it goes at the press.
#[test]
fn a_disconnect_takes_the_access_away_at_once() {
    let says = Rc::new(Cell::new(MeSays::Connected));
    let (kept, online) = kept_over(Platform::Desktop, says);
    online.borrow_mut().check();
    online.borrow_mut().poll(0);
    online.borrow_mut().disconnect_twitch();
    online.borrow_mut().poll(1);
    assert!(
        online
            .borrow()
            .twitch()
            .is_some_and(|t| t.features.is_empty())
    );
    assert!(!kept.twitch_row().connected());
    assert!(kept.twitch_row().signed_in);
}

/// Ways c and d's first read: while `/me` is asked, and where it could
/// not be read, the row said what it says to someone signed out.
#[test]
fn not_known_yet_is_never_shown_as_signed_out() {
    for says in [MeSays::Never, MeSays::Down] {
        let says = Rc::new(Cell::new(says));
        let (kept, online) = kept_over(Platform::Web, says);
        online.borrow_mut().check();
        online.borrow_mut().poll(0);
        let row = kept.twitch_row();
        assert_ne!(row, TwitchRow::default(), "{row:?}");
        assert!(!row.signed_in && !row.connected());
    }
}

/// Way a: Settings opened before anything this run made the online state
/// (Settings opened first, a page loaded on Settings): the row said
/// nothing connected. Now the shell asks where it knows this device
/// signed in (desktop's session file; the web's Twitch features used
/// here), the answer taken as Settings shows; elsewhere it asks nothing
/// (round TW7), the shell's to say (desktop: signed out; the web: not
/// asked, Check).
#[test]
fn settings_asks_where_this_device_signed_in_and_follows_the_answer() {
    let says = Rc::new(Cell::new(MeSays::Connected));
    let (_, online) = kept_over(Platform::Desktop, says);
    let kept = Kept::new();
    assert_eq!(kept.settings_twitch(|| false, 0, || unreachable!()), None);
    assert!(kept.online().is_none(), "nothing made, nothing asked");
    // Nor read again each frame: a session comes only with the online
    // state.
    assert_eq!(kept.settings_twitch(|| unreachable!(), 1, || unreachable!()), None);
    // Where this device signed in: asked.
    let kept = Kept::new();
    let made = online.clone();
    let row = kept.settings_twitch(|| true, 0, move || made).unwrap();
    // The fake answers at the next poll: being asked until then.
    assert_eq!(
        row.status,
        crate::screens::options_model::TwitchStatus::Checking
    );
    let row = kept
        .settings_twitch(|| unreachable!(), 1, || unreachable!())
        .unwrap();
    assert!(row.connected(), "{row:?}");
    assert_eq!(row.login, "carol");
    // Check, where it was not asked: asked.
    let says = Rc::new(Cell::new(MeSays::Connected));
    let (_, online) = kept_over(Platform::Web, says);
    let kept = Kept::new();
    let made = online.clone();
    kept.check_twitch(move || made);
    online.borrow_mut().poll(0);
    assert!(kept.twitch_row().connected());
}

/// Round R4 (F4, code review 4): Disconnect pressed, the access went from
/// the row at the press; where the server never took it (the network, a
/// 5xx) and `/me` could not be read after either, the row said nothing
/// connected while the server kept it. Now the row is being checked
/// until the server answers the disconnect, and a refused disconnect
/// puts the access back.
#[test]
fn a_disconnect_the_server_refused_gives_the_access_back() {
    use crate::screens::options_model::TwitchStatus;
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    // 0: `/me` connected; 1: the disconnect and `/me` both failing.
    let down = Rc::new(Cell::new(false));
    let d = down.clone();
    let r = rig(
        Platform::Desktop,
        Box::new(move |req| match (req.method, req.path.as_str()) {
            (Method::Get, "/me") if d.get() => err(503, "unavailable"),
            (Method::Get, "/me") => ok(&me_with(&["bans", "chat"])),
            (Method::Post, "/auth/twitch/disconnect") => Some(api::ApiResponse::unreachable()),
            _ => panic!("unexpected {req:?}"),
        }),
    );
    let kept = Kept::new();
    let online = r.online.clone();
    kept.online_or(|| online.clone());
    r.online.borrow_mut().check();
    r.online.borrow_mut().poll(0);
    assert!(kept.twitch_row().connected());
    down.set(true);
    r.online.borrow_mut().disconnect_twitch();
    let row = kept.twitch_row();
    assert!(!row.connected(), "{row:?}");
    assert_eq!(row.status, TwitchStatus::Checking, "{row:?}");
    // The disconnect's answer (none came), then `/me`'s (refused).
    for at in 1..4 {
        r.online.borrow_mut().poll(at);
    }
    let row = kept.twitch_row();
    assert!(row.connected(), "{row:?}");
    assert_eq!(row.features, ["bans", "chat"]);
    assert_eq!(row.status, TwitchStatus::Known);
}

/// The same disconnect the server took: the access stays gone, whatever
/// `/me` says after.
#[test]
fn a_disconnect_the_server_took_keeps_the_access_gone() {
    use crate::screens::options_model::TwitchStatus;
    ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
    let done = Rc::new(Cell::new(false));
    let d = done.clone();
    let r = rig(
        Platform::Desktop,
        Box::new(move |req| match (req.method, req.path.as_str()) {
            (Method::Get, "/me") if d.get() => err(503, "unavailable"),
            (Method::Get, "/me") => ok(&me_with(&["bans", "chat"])),
            (Method::Post, "/auth/twitch/disconnect") => {
                d.set(true);
                ok("{}")
            }
            _ => panic!("unexpected {req:?}"),
        }),
    );
    let kept = Kept::new();
    let online = r.online.clone();
    kept.online_or(|| online.clone());
    r.online.borrow_mut().check();
    r.online.borrow_mut().poll(0);
    r.online.borrow_mut().disconnect_twitch();
    for at in 1..4 {
        r.online.borrow_mut().poll(at);
    }
    let row = kept.twitch_row();
    assert!(row.signed_in && !row.connected(), "{row:?}");
    assert_eq!(row.status, TwitchStatus::Known);
}

/// Round DW: signed in with nothing allowed, `/me`'s access names no
/// Twitch login (or says none at all): the row names the person by the
/// login they signed in with, so it says "Signed in as …".
#[test]
fn signed_in_with_nothing_allowed_names_the_person() {
    for me in [
        ME.to_string(),
        {
            let mut me: serde_json::Value = serde_json::from_str(ME).unwrap();
            me["twitch"] = serde_json::json!({ "features": [], "login": null });
            me.to_string()
        },
    ] {
        ddi_platform::storage::install(Rc::new(ddi_platform::storage::MemoryStore::default()));
        let r = rig(
            Platform::Desktop,
            Box::new(move |req| match (req.method, req.path.as_str()) {
                (Method::Get, "/me") => ok(&me),
                _ => panic!("unexpected {req:?}"),
            }),
        );
        let kept = Kept::new();
        let online = r.online.clone();
        kept.online_or(|| online.clone());
        r.online.borrow_mut().check();
        r.online.borrow_mut().poll(0);
        let row = kept.twitch_row();
        assert!(row.signed_in && !row.connected(), "{row:?}");
        assert_eq!(row.login, "carol");
    }
}
