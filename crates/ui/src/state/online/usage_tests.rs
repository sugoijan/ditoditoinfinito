//! The usage report (the stats proposal's step 2, room model revision 13,
//! `ddi_room::client_stats`): sent once a socket where Settings' Send usage
//! statistics is on and the shell said what kind of client it is; with the
//! row Off, nothing leaves.

use std::rc::Rc;

use ddi_platform::storage::{self, MemoryStore};
use ddi_room::ManualClock;
use ddi_room::client_stats::ClientKind;

use super::tests::room::{client, person, room_of, tick};
use crate::state::settings::Settings;

fn kind() -> ClientKind {
    ClientKind {
        app: "web",
        system: "ios",
        form: "tablet",
        gpu: "webgpu",
        touch: Some("yes"),
        build: "0.1.0",
    }
}

/// Bob's reports as the fake server read them, after his socket was cut
/// once and came back.
fn reports_with(usage_stats: bool, said: bool) -> usize {
    storage::install(Rc::new(MemoryStore::default()));
    let mut s = Settings::default();
    assert!(s.usage_stats, "on by default");
    s.usage_stats = usage_stats;
    s.save();
    let clock = ManualClock::new(1_000);
    let server = room_of(&clock, &["bob"]);
    let bob_online = person(&server, "bob");
    if said {
        bob_online.borrow_mut().set_client_kind(Rc::new(kind));
    }
    bob_online.borrow_mut().set_hidden(false, 1_000);
    let mut alice = client(&server, person(&server, "alice"), "alice", 1_000);
    let mut bob = client(&server, bob_online, "bob", 1_000);
    tick(&clock, &mut [&mut alice, &mut bob], 2_000);
    server.borrow_mut().drop_socket(ddi_room::ParticipantId(2));
    tick(&clock, &mut [&mut alice, &mut bob], 4_000);
    tick(&clock, &mut [&mut alice, &mut bob], 2_000);
    assert_eq!(bob.link_state(), ddi_room::LinkState::Connected);
    let s = server.borrow();
    let reports = s.usage_reports();
    assert!(
        reports
            .iter()
            .all(|(p, _)| *p == ddi_room::ParticipantId(2)),
        "only Bob's shell said what it is"
    );
    if let Some((_, Some(last))) = reports.last() {
        assert_eq!(last.nth, "2");
        let prev = last.prev.as_ref().expect("the socket before");
        assert_eq!(
            (prev.fate.as_str(), prev.code.as_str(), prev.at_end.as_str()),
            ("dropped", "1006", "visible")
        );
    }
    assert!(reports.iter().all(|(_, r)| r.is_some()), "every one taken");
    reports.len()
}

#[test]
fn a_report_goes_once_a_socket_where_the_row_is_on() {
    assert_eq!(reports_with(true, true), 2);
}

#[test]
fn with_the_row_off_nothing_is_sent() {
    assert_eq!(reports_with(false, true), 0);
}

#[test]
fn a_shell_that_says_nothing_of_itself_sends_nothing() {
    assert_eq!(reports_with(true, false), 0);
}

/// The keys a report of `kind` carries (its schema `s` aside), as sent.
pub(crate) fn report_keys(kind: &ClientKind) -> Vec<String> {
    let mut t = ddi_room::client_stats::Tracker::default();
    t.opening(0, 0);
    t.synced();
    let text = ddi_room::client_stats::ClientStatsEnvelope::text(t.take(Some(kind)).unwrap());
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v["stats"]
        .as_object()
        .unwrap()
        .keys()
        .filter(|k| *k != "s")
        .cloned()
        .collect()
}

/// The keys Settings' statistics slip shows for a shell, as a sorted list.
pub(crate) fn slip_keys(web: bool) -> Vec<String> {
    let mut keys: Vec<String> = crate::screens::options_cards_art::statistics_slip(web)
        .into_iter()
        .flatten()
        .map(|k| (*k).to_string())
        .collect();
    keys.sort();
    keys
}

/// Round TF: Settings' picture of the list says exactly what a report
/// carries, field by field: the web's with its touch, the app's without
/// (`ddi_desktop`'s own test holds its real kind to the same list).
#[test]
fn the_statistics_slip_says_what_a_report_carries() {
    let mut web = report_keys(&kind());
    web.sort();
    assert!(web.contains(&"touch".to_string()));
    assert_eq!(web, slip_keys(true));
    let app = ClientKind {
        app: "desktop",
        system: "macos",
        form: "computer",
        gpu: "metal",
        touch: None,
        build: "0.1.0",
    };
    let mut app = report_keys(&app);
    app.sort();
    assert!(!app.contains(&"touch".to_string()));
    assert_eq!(app, slip_keys(false));
}
