//! A play's results are the same shown as it ends and opened from the
//! history afterwards: a play cleared, one failed and one quit, by DDI's
//! rules and by StepMania's ITG preset, each run by the window's own host
//! (`play::host`) undrawn, on a fake clock with no sound device. The
//! score column's texts, the panels whole and the notes under them are
//! compared, but the REPLAY marks and when a kept play was played. The
//! buttons are each screen's own (a kept play's cannot be played again).

mod common;
use std::rc::Rc;
use std::sync::atomic::Ordering;

use common::ui::{key, top};
use ddi_actor::{Actor, Kind};
use ddi_desktop::play::host::Host;
use ddi_desktop::play::{Request, replays};
use ddi_platform::history::MemoryPlayStore;
use ddi_platform::{DeviceId, HostTime, RawInput};
use ddi_ui::Ui;
use ddi_ui::screens::Env;
use ddi_ui::state::history::Plays;
use ddi_ui::state::settings::Settings;

const SIZE: [u32; 2] = [1280, 720];
/// A bundled song and its Easy chart.
const SONG: &str = "beatucada";
const CHART: usize = 3;
const FRAME_NS: u64 = 1_000_000_000 / 60;

/// How a play goes.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Autoplayed 12 ms late, to its end.
    Cleared,
    /// A key pressed now and then until the life runs out.
    Failed,
    /// Autoplayed as the first, left after 20 seconds.
    Quit,
}

/// What `ui`'s results show: every text by its actor's name, and each
/// panel's parts as they are drawn, in order.
fn shown(ui: &Ui) -> Vec<(String, String)> {
    fn walk(a: &Actor, out: &mut Vec<(String, String)>) {
        // The reveal's own, of a play just ended alone.
        if a.name == "GradeWheel" {
            return;
        }
        if let Kind::Text(t) = &a.kind
            && t.text() != "REPLAY"
        {
            out.push((a.name.clone(), t.text().replace(" · REPLAY", "")));
        }
        if a.name.starts_with("Panel.") {
            out.push((a.name.clone(), format!("{a:?}")));
        }
        a.children().iter().for_each(|c| walk(c, out));
    }
    let mut out = Vec::new();
    for part in ["ScoreColumn", "Panels"] {
        walk(ui.actor(part).expect(part), &mut out);
    }
    let notes = common::ui::results_shown(ui).notes;
    let notes = notes.split(" · ").filter(|n| !n.starts_with("Played "));
    out.push(("Notes".into(), notes.collect::<Vec<_>>().join(" · ")));
    out
}

/// Lets `ui`'s results come to rest, their grade landed: as long each
/// time, their actors' clocks being compared with the rest.
fn settle(ui: &mut Ui, env: &Env) {
    assert_eq!(top(ui), "results");
    common::ui::frames(ui, 12.0);
    assert!(!env.state.borrow().revealing, "the grade has not landed");
}

/// One play of [`SONG`]'s [`CHART`] by `ruleset` that goes `way`: its
/// results as it ended, and as the history opens them.
fn both(ruleset: &str, way: Way) -> [Vec<(String, String)>; 2] {
    both_from("select", ruleset, way)
}

/// [`both`], the window opened on screen `first`.
fn both_from(first: &str, ruleset: &str, way: Way) -> [Vec<(String, String)>; 2] {
    common::indexes();
    let (mut ui, env) = common::ui::theme(first, common::ui::lowercase(), SIZE, false);
    ddi_l10n::set_advanced(true);
    Settings {
        ruleset: ruleset.into(),
        song_offsets: [(SONG.to_string(), 0.015)].into(),
        ..Settings::default()
    }
    .save();
    ui.update(0.5);
    let store = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store);
    let mut host = Host::new(Rc::default(), Some(plays.clone()));
    host.headless = true;
    let clock = common::rig::fake_clock(&mut host);
    let poll = |host: &mut Host, ui: &mut Ui| host.poll(ui, &env, None, 48_000);

    *host.requested.borrow_mut() = Some(Request {
        bias: 0.012,
        ..Request::song(SONG, CHART, way != Way::Failed)
    });
    let started = std::time::Instant::now();
    while !host.prompt_ready() {
        poll(&mut host, &mut ui);
        ui.update(0.001);
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(
            started.elapsed() < common::rig::HUNG,
            "the song was never read"
        );
    }
    ui.update(0.5);
    key(&mut ui, "Enter", "Enter");
    ui.update(0.05);
    poll(&mut host, &mut ui);
    assert!(host.playing());
    let press = |host: &Host, control: &str, pressed: bool, at: u64| {
        host.feed.borrow_mut().edges.push(RawInput {
            device: DeviceId::Keyboard,
            control: control.into(),
            pressed,
            host_time: HostTime(at as f64 / 1e9),
            slot: 0,
        });
    };
    let mut n = 0u64;
    while host.playing() {
        let now = clock.fetch_add(FRAME_NS, Ordering::SeqCst) + FRAME_NS;
        match (way, n % 24) {
            (Way::Failed, 0) => press(
                &host,
                ["ArrowLeft", "ArrowRight"][(n / 24 % 2) as usize],
                true,
                now,
            ),
            (Way::Failed, 6) => press(
                &host,
                ["ArrowLeft", "ArrowRight"][(n / 24 % 2) as usize],
                false,
                now,
            ),
            _ => {}
        }
        if way == Way::Quit && n >= 20 * 60 && n.is_multiple_of(6) {
            press(&host, "Escape", n.is_multiple_of(12), now);
        }
        host.step_play(HostTime(now as f64 / 1e9), &mut ui, &env);
        n += 1;
        assert!(n < 60 * 300, "the play never ended");
    }
    settle(&mut ui, &env);
    let ended = shown(&ui);

    let id = plays.history().last().expect("the play was kept").0.clone();
    key(&mut ui, "Escape", "Escape");
    ui.update(0.5);
    poll(&mut host, &mut ui);
    ui.update(1.0);
    assert!(host.idle());
    *host.requested.borrow_mut() = Some(replays::request(&plays, &id, true));
    poll(&mut host, &mut ui);
    settle(&mut ui, &env);
    [ended, shown(&ui)]
}

/// The text of actor `name` among what was [`shown`].
fn text<'a>(shown: &'a [(String, String)], name: &str) -> &'a str {
    let found = shown.iter().find(|(n, _)| n == name);
    found.map_or("", |(_, t)| t.as_str())
}

/// [`both`] show the same.
fn agree(ruleset: &str, way: Way) {
    let [ended, kept] = both(ruleset, way);
    let names = |s: &[(String, String)]| s.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>();
    let differ: Vec<_> = ended
        .iter()
        .zip(&kept)
        .filter(|(a, b)| a != b)
        .map(|((name, a), (_, b))| match name.starts_with("Panel.") {
            // Its drawing is long: named alone, its texts follow.
            true => (name, "", ""),
            false => (name, a.as_str(), b.as_str()),
        })
        .collect();
    assert!(differ.is_empty(), "{ruleset} {way:?}: {differ:#?}");
    assert_eq!(names(&ended), names(&kept), "{ruleset} {way:?}");
    // The play went as it was meant to, and its panels were there.
    assert!(
        names(&ended).iter().any(|n| n == "Panel.Life"),
        "{:?}",
        names(&ended)
    );
    let line = text(&ended, "SongLine");
    assert!(line.contains(&ruleset.to_uppercase()), "{line}");
    let (failed, grade) = (text(&ended, "Failed"), text(&ended, "Grade"));
    assert_eq!(failed == "FAILED", way == Way::Failed, "{failed} {grade}");
    assert_eq!(grade == "QUIT", way == Way::Quit, "{failed} {grade}");
}

#[test]
fn a_cleared_plays_results_are_the_same_from_the_history() {
    agree("ddi", Way::Cleared);
    agree("itg", Way::Cleared);
}

#[test]
fn a_failed_plays_results_are_the_same_from_the_history() {
    agree("ddi", Way::Failed);
    agree("itg", Way::Failed);
}

#[test]
fn a_quit_plays_results_are_the_same_from_the_history() {
    agree("ddi", Way::Quit);
    agree("itg", Way::Quit);
}

/// A play opened straight at its address, no song list shown before it:
/// its results name the chart by the number song select shows, at its end
/// as from the history.
#[test]
fn a_play_opened_at_its_address_names_its_chart_as_song_select_does() {
    common::indexes();
    let entry = ddi_desktop::library::bundled()
        .into_iter()
        .find(|e| e.id == SONG)
        .unwrap();
    let chart = entry.charts.iter().find(|c| c.index == CHART).unwrap();
    let estimate = chart.estimate.as_ref().expect("a bundled chart's estimate");
    let number = format!(" {} {:.1} · ", chart.difficulty, estimate.decimal);
    for shown in both_from("start", "ddi", Way::Quit) {
        let line = text(&shown, "SongLine");
        assert!(line.contains(&number), "{line}, not {number}");
    }
}
