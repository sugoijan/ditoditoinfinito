//! A practice room's song select comes back where it was, as
//! singleplayer's does (plan `song-navigation`, "In a room";
//! feedback round E2): a new room (the last one left) starts at the last
//! room's place and at the song picked there, the first at singleplayer's;
//! the room never moves singleplayer's place; Options and Calibrate open
//! over it and come back to it. The real library host
//! (the bundled songs), no window, no sound, no GPU.

mod common;
use std::rc::Rc;

use ddi_desktop::{shell, songs::Songs};
use ddi_ui::screens::DESIGN;
use ddi_ui::state::place::MenuPlace;
use ddi_ui::{PointerKind, TextMode, testing::Harness};

fn song(env: &ddi_ui::screens::Env) -> String {
    env.state.borrow().song_id.clone()
}

#[test]
fn a_new_room_comes_back_where_the_last_one_was_and_singleplayer_stays() {
    common::indexes();
    let songs = Songs::new(Vec::new());
    songs.skip_offer();
    let (ui, env, _) = shell::theme_ui("start", Rc::new(str::to_string));
    let mut h = Harness::with_gestures(DESIGN, DESIGN, 1.0, TextMode::Own, false);
    h.ui = ui;
    h.run(0.3);
    let solo = MenuPlace::load();
    let room = |h: &mut Harness| {
        common::practice::room().borrow_mut().set_rules_seen(true);
        h.ui.push(ddi_desktop::room::room_screen_with(
            &env,
            Some(songs.clone()),
            None,
            None,
        ));
        h.run(0.8);
        assert_eq!(env.state.borrow().screen, "select");
    };
    // The first room: singleplayer's place (no song kept: the first).
    room(&mut h);
    let first = song(&env);
    assert!(!first.is_empty());
    h.key("ArrowDown", "ArrowDown");
    h.run(0.8);
    h.key("ArrowDown", "ArrowDown");
    h.run(0.8);
    let moved = song(&env);
    assert_ne!(moved, first);
    // Left between matches (no question in practice), then a new room.
    h.key("Escape", "Escape");
    h.run(0.8);
    assert_ne!(env.state.borrow().screen, "select");
    room(&mut h);
    assert_eq!(song(&env), moved, "where the last room was");
    // Options and Calibrate, the footer's links, open over the room and
    // come back to it where it was (they did nothing in a room before).
    for (link, screen) in [
        ("Link.Options", "options"),
        ("Link.Calibrate", "calibration"),
    ] {
        h.tap(PointerKind::Mouse, link);
        h.run(0.8);
        assert_eq!(env.state.borrow().screen, screen, "{link}");
        h.key("Escape", "Escape");
        h.run(0.8);
        assert_eq!(env.state.borrow().screen, "select", "back from {screen}");
        assert_eq!(song(&env), moved, "back from {screen}");
    }
    // Picked one further on (no library play here: the press alone), left
    // with the match running (forgotten), and a new room: the song picked.
    h.key("ArrowDown", "ArrowDown");
    h.run(0.8);
    let picked = song(&env);
    assert_ne!(picked, moved);
    h.key("Enter", "Enter");
    h.run(0.5);
    while env.state.borrow().screen == "select" {
        h.key("Escape", "Escape");
        h.run(0.8);
    }
    room(&mut h);
    assert_eq!(song(&env), picked, "the song picked");
    assert_eq!(MenuPlace::load(), solo, "singleplayer's place never moved");
}

/// A room's song select makes no player model (plan `announcer-revamp`,
/// "a room's have none"; code review 5, spots L2): with the history in,
/// a practice room's list leaves the model song select made last as it
/// was, so that a play's outlook never takes one made of a room's list.
#[test]
fn a_rooms_song_select_makes_no_player_model() {
    common::indexes();
    let songs = Songs::new(Vec::new());
    songs.skip_offer();
    let started = std::time::Instant::now();
    while !songs.plays.as_ref().is_some_and(|p| p.loaded()) {
        ddi_desktop::history::poll();
        assert!(
            started.elapsed() < std::time::Duration::from_secs(60),
            "the history never came in"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let (ui, env, _) = shell::theme_ui("start", Rc::new(str::to_string));
    let mut h = Harness::with_gestures(DESIGN, DESIGN, 1.0, TextMode::Own, false);
    h.ui = ui;
    h.run(0.3);
    let before = ddi_ui::state::history::model::kept();
    common::practice::room().borrow_mut().set_rules_seen(true);
    h.ui.push(ddi_desktop::room::room_screen_with(
        &env,
        Some(songs.clone()),
        None,
        None,
    ));
    h.run(0.8);
    assert_eq!(env.state.borrow().screen, "select");
    let after = ddi_ui::state::history::model::kept();
    assert!(
        match (&before, &after) {
            (None, None) => true,
            (Some(a), Some(b)) => Rc::ptr_eq(a, b),
            _ => false,
        },
        "a room's list made a model"
    );
}

/// Song select's player model is made again only where what it reads
/// changed (cleanup 7, efficiency 3): listed again with nothing changed,
/// none; Find songs' lookups, none (and the model kept stays); a play
/// kept, one; what it says of each chart the same.
#[test]
fn song_select_makes_its_player_model_again_only_where_what_it_reads_changed() {
    use ddi_ui::state::history::model::models_made_for_tests as made;
    use ddi_ui::state::history::{ChartKey, Ending, PlaySummary};
    common::indexes();
    let songs = Songs::new(Vec::new());
    songs.skip_offer();
    let started = std::time::Instant::now();
    while !songs.plays.as_ref().is_some_and(|p| p.loaded()) {
        ddi_desktop::history::poll();
        assert!(
            started.elapsed() < std::time::Duration::from_secs(60),
            "the history never came in"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let facts = |d: &ddi_ui::screens::data::SelectData| {
        d.songs
            .iter()
            .flat_map(|s| s.charts.iter().map(|c| c.facts))
            .collect::<Vec<_>>()
    };
    let start = made();
    let mut counts = Vec::new();
    let first = facts(&songs.data());
    counts.push(made() - start);
    assert!(first.iter().any(Option::is_some), "the model read");
    assert_eq!(facts(&songs.data()), first);
    counts.push(made() - start);
    // Find songs' lookups of one song: no model read or made.
    let model = ddi_ui::state::history::model::kept();
    assert!(
        facts(&songs.lookup_data()).iter().all(Option::is_none),
        "a lookup read the model"
    );
    assert!(
        ddi_ui::state::history::model::kept()
            .is_some_and(|m| model.is_some_and(|k| Rc::ptr_eq(&k, &m))),
        "a lookup replaced the model kept"
    );
    counts.push(made() - start);
    // A play kept (in memory alone: nothing is written).
    let play = PlaySummary {
        version: 1,
        chart: ChartKey {
            song: "cleanup-7".into(),
            digest: ddi_chart::ChartDigest(7),
            index: 0,
        },
        ruleset: ddi_engine::rules::presets::ddi().key(),
        time: 1.0,
        autoplay: false,
        ended: Ending::Finished,
        worked: None,
        options: None,
        clock: None,
        rejudged: None,
        rejudge: None,
        origin: None,
    };
    let plays = songs.plays.clone().unwrap();
    assert_eq!(plays.adopt(vec![("cleanup-7-play".into(), play)]), 1);
    assert_eq!(facts(&songs.data()), first, "a play of no listed chart");
    counts.push(made() - start);
    assert_eq!(counts, [1, 1, 1, 2], "models made");
}
