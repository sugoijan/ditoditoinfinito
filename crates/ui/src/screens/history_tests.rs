//! The play history screen in the harness: its list, the switches, each
//! action's call, Remove's two presses, the empty states and Back.

use std::cell::RefCell;
use std::rc::Rc;

use ddi_platform::history::MemoryPlayStore;

use super::*;
use crate::screens::test_kit::{env, harness};

use crate::PointerKind;
use crate::state::history::tests::{ddi_play, known_songs, listed_id};
use crate::state::history::{OriginChart, PlaySummary};
use crate::testing::Harness;

/// 2026-12-09 14:50 UTC, in ms since the epoch.
const AT: f64 = 1_796_827_800_000.0;
const HOUR: f64 = 3_600_000.0;

type Calls = Rc<RefCell<Vec<HistoryCall>>>;

/// The made-up library: song "s1" in pack "Mine", its chart played by
/// DDI now.
fn library() -> Vec<KnownSong> {
    known_songs(Some("Mine"))
}

fn id(time: f64) -> String {
    listed_id(time, 0)
}

/// The history kept: `plays` read into a store of its own.
fn plays_of(plays: Vec<PlaySummary>) -> Rc<Plays> {
    let p = Plays::new(Rc::new(MemoryPlayStore::default()));
    p.load(|r| r.unwrap());
    p.adopt(plays.into_iter().map(|s| (id(s.time), s)).collect());
    p
}

/// The screen over `plays` in the harness, its calls recorded (Leave
/// closes it, as a shell's would).
fn open(plays: Rc<Plays>, size: [f32; 2]) -> (Harness, Env, Calls) {
    open_in(plays, size, crate::TextMode::Own)
}

/// [`open`], text kept by the platform's field (`mode`).
fn open_in(plays: Rc<Plays>, size: [f32; 2], mode: crate::TextMode) -> (Harness, Env, Calls) {
    open_with(plays, size, mode, Rc::new(library))
}

/// [`open_in`], the library's songs named by `songs`.
fn open_with(
    plays: Rc<Plays>,
    size: [f32; 2],
    mode: crate::TextMode,
    songs: Rc<dyn Fn() -> Vec<KnownSong>>,
) -> (Harness, Env, Calls) {
    let e = env();
    let calls: Calls = Rc::default();
    let c = calls.clone();
    let shell: HistoryShell = Rc::new(move |call, cx| {
        let leave = call == HistoryCall::Leave;
        c.borrow_mut().push(call);
        if leave {
            cx.close(true);
        }
        true
    });
    let design = if size == super::super::DESIGN {
        super::super::DESIGN
    } else {
        super::super::COMPACT
    };
    let mut h = Harness::new(design, size, 1.0, mode);
    h.push(HistoryScreen::new(
        e.clone(),
        HistorySource::new(plays, songs, shell),
    ));
    h.run(0.5);
    (h, e, calls)
}

fn view(e: &Env) -> HistoryView {
    e.state
        .borrow()
        .history
        .clone()
        .expect("the history's view")
}

/// Three plays: two today (14:50, 12:50 UTC), one yesterday.
fn three() -> Rc<Plays> {
    plays_of(vec![
        ddi_play(AT - 26.0 * HOUR, 0.80),
        ddi_play(AT - 2.0 * HOUR, 0.95),
        ddi_play(AT, 0.90),
    ])
}

#[test]
fn the_history_lists_plays_newest_first_a_heading_a_day() {
    let (_h, e, _) = open(three(), super::super::DESIGN);
    let v = view(&e);
    assert_eq!(v.kept, 3);
    assert_eq!(v.listed, 3);
    let lines: Vec<String> = v.lines.iter().map(|l| crate::testing::rounded(l)).collect();
    assert_eq!(lines.len(), 5, "{lines:#?}");
    assert_eq!(lines[0], "# 2026-12-09 · December 9, 2026 · 2");
    assert!(
        lines[1].starts_with(&format!("{}|14:50|Butterfly Wings|", id(AT))),
        "{}",
        lines[1]
    );
    assert!(lines[1].contains("HARD 9"), "{}", lines[1]);
    assert!(lines[2].starts_with(&format!("{}|12:50|", id(AT - 2.0 * HOUR))));
    assert!(
        lines[2].ends_with("★ best"),
        "the higher score is the best: {}",
        lines[2]
    );
    assert_eq!(lines[3], "# 2026-12-08 · December 8, 2026 · 1");
    // The newest chosen, its actions under the list.
    assert_eq!(v.selected, Some(id(AT)));
    assert_eq!(v.actions, ["Results", "Watch", "GoTo", "Remove"]);
    assert_eq!(v.sentence, None);
}

#[test]
fn each_action_asks_the_shell_for_the_chosen_play() {
    let (mut h, e, calls) = open(three(), super::super::DESIGN);
    // Down skips the day's heading; Enter on a row goes to its actions.
    h.key("ArrowDown", "ArrowDown");
    h.run(0.2);
    assert_eq!(view(&e).selected, Some(id(AT - 2.0 * HOUR)));
    h.key("ArrowDown", "ArrowDown");
    h.run(0.2);
    assert_eq!(view(&e).selected, Some(id(AT - 26.0 * HOUR)));
    h.key("ArrowUp", "ArrowUp");
    h.run(0.2);
    h.key("Enter", "Enter");
    h.run(0.2);
    assert_eq!(h.ui.focused(), Some("Results"));
    h.key("Enter", "Enter");
    h.tap(PointerKind::Mouse, "Watch");
    h.tap(PointerKind::Mouse, "GoTo");
    h.run(0.2);
    let chosen = id(AT - 2.0 * HOUR);
    assert_eq!(
        *calls.borrow(),
        vec![
            HistoryCall::Results(chosen.clone()),
            HistoryCall::Watch(chosen.clone()),
            HistoryCall::GoToSong {
                song: "s1".into(),
                chart: 0,
                pack: Some("Mine".into()),
                style: "dance-single".into(),
            },
        ]
    );
    // Back leaves.
    h.key("Escape", "Escape");
    h.run(0.5);
    assert_eq!(calls.borrow().last(), Some(&HistoryCall::Leave));
}

#[test]
fn remove_takes_two_presses_and_the_next_play_takes_its_place() {
    let (mut h, e, calls) = open(three(), super::super::DESIGN);
    h.tap(PointerKind::Mouse, "Remove");
    h.run(0.2);
    assert!(view(&e).armed);
    assert!(calls.borrow().is_empty(), "the first press only arms it");
    // A move away disarms it.
    h.key("ArrowLeft", "ArrowLeft");
    h.run(0.2);
    assert!(!view(&e).armed);
    h.tap(PointerKind::Mouse, "Remove");
    h.run(0.2);
    h.tap(PointerKind::Mouse, "Remove");
    h.run(0.2);
    assert_eq!(*calls.borrow(), vec![HistoryCall::Remove(id(AT))]);
    let v = view(&e);
    assert_eq!(v.listed, 2);
    assert!(!v.armed);
    // The play after it chosen, the focus still on Remove.
    assert_eq!(v.selected, Some(id(AT - 2.0 * HOUR)));
    assert_eq!(h.ui.focused(), Some("Remove"));
}

#[test]
fn the_switches_filter_and_are_kept_for_the_session() {
    let mut plays = vec![
        ddi_play(AT - 26.0 * HOUR, 0.80),
        ddi_play(AT - 2.0 * HOUR, 0.95),
        ddi_play(AT, 0.90),
    ];
    let mut auto = ddi_play(AT - HOUR, 1.0);
    auto.autoplay = true;
    plays.push(auto);
    let (mut h, e, _) = open(plays_of(plays), super::super::DESIGN);
    assert_eq!(view(&e).listed, 4);
    h.tap(PointerKind::Mouse, "Filter.Quits");
    h.run(0.2);
    assert_eq!(view(&e).listed, 3, "autoplay hidden");
    assert_eq!(view(&e).switches, [false, false, true]);
    h.tap(PointerKind::Mouse, "Filter.Bests");
    h.run(0.2);
    assert_eq!(view(&e).listed, 1);
    assert_eq!(view(&e).selected, Some(id(AT - 2.0 * HOUR)));
    assert!(kept_filters().bests);
    // A new screen in the session starts with them.
    let again = HistoryScreen::new(
        e.clone(),
        HistorySource::new(three(), Rc::new(library), Rc::new(|_, _| true)),
    );
    assert!(again.filters.bests && again.filters.hide_quits);
}

/// Round VF: the web builds each page's screens on a theme of their own
/// (`ui_host::theme_host`, a new `Env`); the search, the switches and the
/// play chosen are kept for the tab's session all the same, so the
/// history opened again after a play's Results or its replay is on that
/// play, with the switches as they were.
#[test]
fn a_new_pages_history_keeps_the_switches_and_the_play_chosen() {
    let (mut h, e, calls) = open(three(), super::super::DESIGN);
    h.key("ArrowDown", "ArrowDown");
    h.run(0.2);
    h.tap(PointerKind::Mouse, "Filter.Quits");
    h.run(0.2);
    let chosen = view(&e).selected.clone();
    assert_eq!(chosen, Some(id(AT - 2.0 * HOUR)));
    h.tap(PointerKind::Mouse, "Results");
    h.run(0.2);
    assert_eq!(calls.borrow().last(), Some(&HistoryCall::Results(id(AT - 2.0 * HOUR))));
    // The web's next page: the screen on an `Env` of its own.
    let (_h, again, _) = open(three(), super::super::DESIGN);
    assert_eq!(view(&again).switches, [false, false, true]);
    assert_eq!(view(&again).selected, chosen);
    // Left by its Back, the next one opens on the newest play.
    let (mut h, _, _) = open(three(), super::super::DESIGN);
    h.key("Escape", "Escape");
    h.run(0.3);
    let (_h, last, _) = open(three(), super::super::DESIGN);
    assert_eq!(view(&last).selected, Some(id(AT)));
    assert_eq!(view(&last).switches, [false, false, true]);
}

#[test]
fn a_search_lists_the_songs_it_names() {
    let (mut h, e, _) = open_in(three(), super::super::DESIGN, crate::TextMode::Mirror);
    h.key("Slash", "/");
    h.sync("wings", [5, 5], None);
    h.run(0.2);
    assert_eq!(view(&e).listed, 3);
    assert_eq!(view(&e).search, "wings");
    h.sync("nothing like it", [15, 15], None);
    h.run(0.2);
    let v = view(&e);
    assert_eq!(v.listed, 0);
    assert!(v.actions.is_empty());
    assert_eq!(
        v.sentence.as_deref(),
        Some(&*String::from(msg::none_match()))
    );
}

#[test]
fn plays_read_after_the_screen_opened_take_the_focus_once() {
    // The web reads the history after the page is up: the screen opens
    // with nothing listed (the search focused), then the plays come.
    let plays = Plays::new(Rc::new(MemoryPlayStore::default()));
    let (mut h, e, _) = open(plays.clone(), [1280.0, 720.0]);
    assert_eq!(h.ui.focused(), Some("Search"));
    plays.load(|r| r.unwrap());
    plays.adopt(vec![(id(AT), ddi_play(AT, 0.9))]);
    h.run(0.3);
    assert_eq!(view(&e).listed, 1);
    assert_eq!(h.ui.focused(), Some("List"));
    // Once the player moved, the focus stays where they put it.
    h.key("ArrowDown", "ArrowDown");
    let there = h.ui.focused().map(str::to_string);
    plays.adopt(vec![(id(AT - HOUR), ddi_play(AT - HOUR, 0.8))]);
    h.run(0.3);
    assert_eq!(view(&e).listed, 2);
    assert_eq!(h.ui.focused().map(str::to_string), there);
}

#[test]
fn an_empty_history_says_so_in_a_sentence() {
    let (h, e, _) = open(plays_of(Vec::new()), super::super::DESIGN);
    let v = view(&e);
    assert_eq!(v.kept, 0);
    assert!(v.lines.is_empty() && v.actions.is_empty());
    assert_eq!(v.sentence.as_deref(), Some(&*String::from(msg::empty())));
    assert!(h.texts().iter().any(|t| t.contains("No play is kept yet")));
}

/// A play whose song is gone: no title invented; its results open from
/// its summary (round DW) and nothing else but Remove; one never worked
/// out keeps Remove alone.
#[test]
fn a_play_whose_song_is_gone_opens_its_summary_and_remove() {
    let mut gone = ddi_play(AT, 0.9);
    gone.chart.song = "elsewhere".into();
    gone.chart.digest = ddi_chart::ChartDigest(7);
    let (_h, e, _) = open(plays_of(vec![gone.clone()]), super::super::DESIGN);
    let v = view(&e);
    assert!(
        v.lines[1].contains("||"),
        "no title invented: {}",
        v.lines[1]
    );
    assert_eq!(v.actions, ["Results", "Remove"]);
    assert_eq!(v.sentence.as_deref(), Some(&*String::from(msg::gone_kept())));
    gone.worked = None;
    let (_h, e, _) = open(plays_of(vec![gone]), super::super::DESIGN);
    let v = view(&e);
    assert_eq!(v.actions, ["Remove"]);
    assert_eq!(v.sentence.as_deref(), Some(&*String::from(msg::gone())));
}

/// Round DW: the results of a play whose song is gone (or whose chart
/// changed since) open over the history from its summary alone, the shell
/// asked nothing: what the summary kept (the grade and score the row
/// shows, the judgments' counts, the date) and why, no graphs, no tabs,
/// no Watch replay, no Retry; Back lands on the same play.
#[test]
fn a_summary_s_results_open_over_the_history_and_back_lands_on_the_play() {
    use crate::state::history::list::SummaryWhy;
    for (why, size) in [
        (SummaryWhy::Gone, super::super::DESIGN),
        (SummaryWhy::ChartChanged, super::super::DESIGN),
        (SummaryWhy::Gone, [360.0, 720.0]),
    ] {
        let mut kept = ddi_play(AT - 2.0 * HOUR, 0.85);
        kept.chart.digest = ddi_chart::ChartDigest(0xdead_beef);
        if why == SummaryWhy::Gone {
            kept.chart.song = "elsewhere".into();
        }
        let worked = kept.worked.clone().unwrap();
        let plays = plays_of(vec![ddi_play(AT, 0.9), kept.clone(), ddi_play(AT - 26.0 * HOUR, 0.8)]);
        let (mut h, e, calls) = open(plays, size);
        h.key("ArrowDown", "ArrowDown");
        h.run(0.2);
        let chosen = id(kept.time);
        let v = view(&e);
        assert_eq!(v.selected, Some(chosen.clone()));
        assert_eq!(v.actions[0], "Results");
        let line = v.lines.iter().find(|l| l.starts_with(&chosen)).unwrap().clone();
        // Enter on the row goes to its actions, the first Results.
        h.key("Enter", "Enter");
        h.run(0.2);
        assert_eq!(h.ui.focused(), Some("Results"));
        h.key("Enter", "Enter");
        h.run(0.5);
        assert!(calls.borrow().is_empty(), "the shell asked nothing: {:?}", calls.borrow());
        assert_eq!(e.state.borrow().screen, "results");
        let texts = h.texts();
        let has = |t: &str| texts.iter().any(|x| x.contains(t));
        let score = worked.score.text(Settings::cached().ddi_percent()).unwrap();
        assert!(line.contains(&score), "{line} {score}");
        assert!(has(&score), "{texts:?}");
        let why_line = String::from(match why {
            SummaryWhy::Gone => msg::summary_gone(),
            SummaryWhy::ChartChanged => msg::summary_chart_changed(),
        });
        // The why, wrapped: its first words.
        assert!(has(&why_line[..20]), "{texts:?}");
        assert!(has("2026-12-09 12:50"), "{texts:?}");
        for count in [worked.tally.w0, worked.max_combo] {
            assert!(has(&count.to_string()), "{count} {texts:?}");
        }
        for none in ["Retry", "WatchReplay", "Panel.Timing", "Panel.Life", "Tab0"] {
            assert!(h.ui.actor(none).is_none(), "{none}");
        }
        assert!(h.ui.actor("SongList").is_some());
        // Back: the history, on the same play, its actions there.
        h.key("Escape", "Escape");
        h.run(0.5);
        assert_eq!(view(&e).selected, Some(chosen));
        assert!(h.ui.actor("Results").is_some());
        assert!(calls.borrow().is_empty());
    }
}

#[test]
fn a_found_song_shows_its_source_and_plays_only_where_it_is_on() {
    let mut found = ddi_play(AT, 0.9);
    found.chart.song = "src:00:0".into();
    found.chart.digest = ddi_chart::ChartDigest(7);
    found.origin = Some(PlayOrigin {
        source: "this-computer".into(),
        item: "item".into(),
        revision: None,
        song: 0,
        title: "Far Away".into(),
        artist: "Them".into(),
        chart: OriginChart {
            name: String::new(),
            style: "dance-single".into(),
            difficulty: Default::default(),
            meter: 5,
        },
        reach: None,
    });
    for (state, actions) in [
        // Round DW: its results from its summary, its song not in the
        // library.
        (Some(Found::Ready), vec!["Results", "Play", "Remove"]),
        (Some(Found::SourceOff), vec!["Results", "Remove"]),
    ] {
        let e = env();
        let calls: Calls = Rc::default();
        let c = calls.clone();
        let mut source = HistorySource::new(
            plays_of(vec![found.clone()]),
            Rc::new(library),
            Rc::new(move |call, _| {
                c.borrow_mut().push(call);
                true
            }),
        );
        let s = state.clone();
        source.found = Rc::new(move |_| s.clone());
        source.source_name = Rc::new(|_| "This computer".into());
        let mut h = harness();
        h.push(HistoryScreen::new(e.clone(), source));
        h.run(0.5);
        let v = view(&e);
        assert!(v.lines[1].contains("|Far Away|"), "{}", v.lines[1]);
        assert!(
            v.lines[1].ends_with("Found by This computer"),
            "{}",
            v.lines[1]
        );
        assert_eq!(v.actions, actions);
        if state == Some(Found::Ready) {
            assert_eq!(v.sentence, None);
            h.tap(PointerKind::Mouse, "Play");
            assert!(
                matches!(&calls.borrow()[0], HistoryCall::Play { origin, .. } if origin.title == "Far Away")
            );
        } else {
            assert!(v.sentence.unwrap().contains("switched off"));
        }
    }
}

#[test]
fn a_controllers_shoulders_go_a_day_at_a_time() {
    let (mut h, e, _) = open(three(), super::super::DESIGN);
    h.pad(MenuAction::Next, true);
    h.pad(MenuAction::Next, false);
    h.run(0.2);
    assert_eq!(view(&e).selected, Some(id(AT - 26.0 * HOUR)));
    h.pad(MenuAction::Previous, true);
    h.pad(MenuAction::Previous, false);
    h.run(0.2);
    assert_eq!(view(&e).selected, Some(id(AT)));
}

#[test]
fn an_upright_phone_shows_the_rows_and_the_actions() {
    let (h, e, _) = open(three(), [360.0, 720.0]);
    let v = view(&e);
    assert!(e.state.borrow().compact);
    assert_eq!(v.listed, 3);
    for name in [
        "Search",
        "Filter.Rules",
        "Filter.Quits",
        "Results",
        "Remove",
    ] {
        assert!(h.ui.actor(name).is_some(), "{name}");
    }
}

/// The texts the screen shows in each of its states, for the
/// pseudo-language's walk (`l10n_tests.rs`): a full list with a song
/// gone and a found one, the More menu, Remove armed, a search matching
/// nothing, an empty history.
pub(crate) fn walk(env: &Env, harness: &dyn Fn() -> Harness) -> Vec<Vec<String>> {
    let mut gone = ddi_play(AT - 3.0 * HOUR, 0.7);
    gone.chart.song = "elsewhere".into();
    gone.chart.digest = ddi_chart::ChartDigest(7);
    let mut found = gone.clone();
    found.time = AT - 4.0 * HOUR;
    found.origin = Some(PlayOrigin {
        source: "this-computer".into(),
        item: "item".into(),
        revision: None,
        song: 0,
        title: "Far Away".into(),
        artist: "Them".into(),
        chart: OriginChart {
            name: String::new(),
            style: "dance-single".into(),
            difficulty: Default::default(),
            meter: 5,
        },
        reach: None,
    });
    let mut auto = ddi_play(AT - HOUR, 1.0);
    auto.autoplay = true;
    // Round DW: a play of a chart changed since.
    let mut changed = ddi_play(AT - 5.0 * HOUR, 0.6);
    changed.chart.digest = ddi_chart::ChartDigest(0xdead_beef);
    // The plays whose results open from their summary alone.
    let summaries = [id(gone.time), id(changed.time)];
    let full = || {
        plays_of(vec![
            ddi_play(AT - 26.0 * HOUR, 0.80),
            ddi_play(AT - 2.0 * HOUR, 0.95),
            ddi_play(AT, 0.90),
            auto.clone(),
            gone.clone(),
            found.clone(),
            changed.clone(),
        ])
    };
    let mut out = Vec::new();
    for (plays, found_as) in [
        (full(), Some(Found::Ready)),
        (full(), Some(Found::SourceOff)),
        (full(), Some(Found::NotInstalled)),
        (plays_of(Vec::new()), None),
    ] {
        keep_filters(Filters::default());
        let mut source = HistorySource::new(plays, Rc::new(library), Rc::new(|_, _| true));
        source.found = Rc::new(move |_| found_as.clone());
        source.source_name = Rc::new(|_| "This computer".into());
        let mut h = harness();
        h.push(HistoryScreen::new(env.clone(), source));
        h.run(0.5);
        out.push(h.texts());
        // Each row chosen in turn: its actions and its sentence; a
        // summary's results opened and left (round DW).
        for _ in 0..7 {
            h.key("ArrowDown", "ArrowDown");
            h.run(0.2);
            out.push(h.texts());
            let chosen = env.state.borrow().history.as_ref().and_then(|v| v.selected.clone());
            if chosen.is_some_and(|c| summaries.contains(&c)) && h.ui.actor("Results").is_some() {
                h.tap(crate::PointerKind::Mouse, "Results");
                h.run(0.5);
                assert_eq!(env.state.borrow().screen, "results");
                out.push(h.texts());
                h.key("Escape", "Escape");
                h.run(0.5);
            }
        }
        if h.ui.actor("Remove").is_some() {
            h.tap(crate::PointerKind::Mouse, "Remove");
            h.run(0.2);
            out.push(h.texts());
        }
        h.pad(MenuAction::More, true);
        h.pad(MenuAction::More, false);
        h.run(0.3);
        out.push(h.texts());
        h.key("Escape", "Escape");
        h.run(0.3);
        h.tap(crate::PointerKind::Mouse, "Filter.Bests");
        h.tap(crate::PointerKind::Mouse, "Filter.Rules");
        h.tap(crate::PointerKind::Mouse, "Filter.Quits");
        h.run(0.3);
        out.push(h.texts());
    }
    // Nothing matching the switches (the search's text is the
    // player's, shown as typed).
    keep_filters(Filters {
        hide_quits: true,
        ..Filters::default()
    });
    let mut h = harness();
    h.push(HistoryScreen::new(
        env.clone(),
        HistorySource::new(plays_of(vec![auto]), Rc::new(library), Rc::new(|_, _| true)),
    ));
    h.run(0.5);
    out.push(h.texts());
    keep_filters(Filters::default());
    out
}

/// The newest days' headings by the shell's clock, "Today" and
/// "Yesterday", the others their dates in the language's form; the
/// headings follow the clock past midnight while the screen stays open.
#[test]
fn headings_say_today_and_yesterday_by_the_clock() {
    let now = Rc::new(std::cell::Cell::new(AT + 0.5 * HOUR));
    let open_now = |plays: Rc<Plays>| {
        let e = env();
        let shell: HistoryShell = Rc::new(|_, _| true);
        let mut source = HistorySource::new(plays, Rc::new(library), shell);
        let n = now.clone();
        source.now = Rc::new(move || n.get());
        let mut h = Harness::new(
            super::super::DESIGN,
            super::super::DESIGN,
            1.0,
            crate::TextMode::Own,
        );
        h.push(HistoryScreen::new(e.clone(), source));
        h.run(0.5);
        (h, e)
    };
    let plays = plays_of(vec![
        ddi_play(AT - 50.0 * HOUR, 0.70),
        ddi_play(AT - 26.0 * HOUR, 0.80),
        ddi_play(AT, 0.90),
    ]);
    let (mut h, e) = open_now(plays.clone());
    let days = |e: &Env| -> Vec<String> {
        view(e)
            .lines
            .into_iter()
            .filter(|l| l.starts_with("# "))
            .collect()
    };
    assert_eq!(
        days(&e),
        [
            "# 2026-12-09 · Today · 1",
            "# 2026-12-08 · Yesterday · 1",
            "# 2026-12-07 · December 7, 2026 · 1",
        ]
    );
    // Past midnight (UTC: the source's own time zone), the screen open.
    now.set(AT + 9.5 * HOUR);
    h.run(1.5);
    assert_eq!(
        days(&e),
        [
            "# 2026-12-09 · Yesterday · 1",
            "# 2026-12-08 · December 8, 2026 · 1",
            "# 2026-12-07 · December 7, 2026 · 1",
        ]
    );
    // The heading drawn says it too.
    assert!(
        h.texts().iter().any(|t| t == "Yesterday"),
        "{:?}",
        h.texts()
    );
    drop(h);
    // In Japanese.
    now.set(AT + 0.5 * HOUR);
    ddi_l10n::set_language("ja");
    let (_h, e) = open_now(plays);
    let shown = days(&e);
    ddi_l10n::set_language("en");
    assert_eq!(
        shown,
        [
            "# 2026-12-09 · 今日 · 1",
            "# 2026-12-08 · 昨日 · 1",
            "# 2026-12-07 · 2026年12月7日 · 1",
        ]
    );
}

/// A long history opens at its top: the newest play chosen under its
/// day's heading, which shows; moving back up from further down brings
/// the heading back too.
#[test]
fn a_long_history_opens_with_its_first_heading_shown() {
    let plays = plays_of(
        (0..14)
            .map(|i| ddi_play(AT - f64::from(i) * 7.0 * HOUR, 0.9))
            .collect(),
    );
    let (mut h, e, _) = open(plays, super::super::DESIGN);
    let v = view(&e);
    assert_eq!(v.selected, Some(id(AT)));
    assert_eq!(v.scroll, 0.0, "the first heading hidden");
    // Each move lands at once (the view is published as a key is taken).
    e.reduced_motion.set(true);
    for _ in 0..8 {
        h.key("ArrowDown", "ArrowDown");
        h.run(0.1);
    }
    h.run(1.0);
    assert!(view(&e).scroll > 0.0, "the list follows the choice down");
    for _ in 0..8 {
        h.key("ArrowUp", "ArrowUp");
        h.run(0.1);
    }
    h.run(1.0);
    let v = view(&e);
    assert_eq!(v.selected, Some(id(AT)));
    assert_eq!(v.scroll, 0.0, "the first heading back in view");
}

/// Round BT2: the published view follows the list as it scrolls, by a
/// key's move as it eases, the wheel and a drag (the web's
/// `__DDI_DEBUG.ui.theme.history.scroll`), not only as a key is taken.
#[test]
fn the_view_follows_the_list_s_scroll_by_keys_the_wheel_and_a_drag() {
    use crate::event::WheelSource;
    let plays = plays_of(
        (0..40)
            .map(|i| ddi_play(AT - f64::from(i) * 7.0 * HOUR, 0.9))
            .collect(),
    );
    let (mut h, e, _) = open(plays, super::super::DESIGN);
    assert_eq!(view(&e).scroll, 0.0);
    // End: the list eases down to the last play.
    h.key("End", "End");
    h.run(2.0);
    let end = view(&e).scroll;
    assert!(end > 0.0, "End: {end}");
    h.key("Home", "Home");
    h.run(2.0);
    assert_eq!(view(&e).scroll, 0.0, "Home");
    // The wheel over the list.
    let at = h.centre("List");
    h.wheel_stream(at, &[120.0; 5], WheelSource::Pixels, 0.05);
    h.run(2.0);
    let wheeled = view(&e).scroll;
    assert!(wheeled > 0.0, "wheel: {wheeled}");
    // A drag up the list scrolls it further.
    h.drag(
        PointerKind::Mouse,
        [at[0], at[1] + 150.0],
        [at[0], at[1] - 150.0],
        0.3,
        12,
    );
    h.run(2.0);
    let dragged = view(&e).scroll;
    assert!(dragged > wheeled, "drag: {wheeled} then {dragged}");
}

/// Round BT2 follow-up: the empty search field shows its placeholder,
/// unfocused, at both sizes, with plays listed, after a search typed and
/// cleared, and with a switch that leaves none.
#[test]
fn the_empty_search_shows_its_placeholder_whatever_the_list_holds() {
    let hint = String::from(msg::search());
    for size in [super::super::DESIGN, [390.0, 844.0]] {
        let plays = (0..3)
            .map(|i| {
                let mut p = ddi_play(AT - f64::from(i) * HOUR, 0.9);
                p.autoplay = true;
                p
            })
            .collect();
        let (mut h, e, _) = open_in(plays_of(plays), size, crate::TextMode::Mirror);
        let shown = |h: &Harness| h.texts().contains(&hint);
        assert!(shown(&h), "{size:?}: at open");
        // A search typed, then cleared, then Enter.
        h.key("Slash", "/");
        h.sync("wings", [5, 5], None);
        h.run(0.2);
        assert!(!shown(&h), "{size:?}: typed");
        h.sync("", [0, 0], None);
        h.run(0.2);
        h.key("Enter", "Enter");
        h.run(0.5);
        assert_eq!(view(&e).search, "");
        assert!(shown(&h), "{size:?}: cleared: {:?}", h.texts());
        // A switch that leaves none.
        h.tap(PointerKind::Mouse, "Filter.Quits");
        h.run(0.5);
        assert_eq!(view(&e).listed, 0);
        assert!(shown(&h), "{size:?}: none listed: {:?}", h.texts());
        h.tap(PointerKind::Mouse, "Filter.Quits");
        h.run(0.5);
        assert_eq!(view(&e).listed, 3);
        assert!(shown(&h), "{size:?}: listed again");
    }
}

/// Round BT2 follow-up: a flick of the list keeps the frames coming (a
/// shell draws only while the UI asks, and touch shows no focus ring to
/// animate) until it rests, so the tap after it chooses a row rather
/// than only stopping a list left frozen mid-glide.
#[test]
fn a_flicked_list_asks_for_frames_until_it_rests_and_a_tap_then_chooses() {
    let plays = (0..40)
        .map(|i| ddi_play(AT - f64::from(i) * HOUR, 0.9))
        .collect();
    let (mut h, e, _) = open(plays_of(plays), [390.0, 844.0]);
    let [x, y] = h.centre("List");
    h.drag(PointerKind::Touch, [x, y + 250.0], [x, y - 250.0], 0.1, 6);
    // The shell's loop: a frame while the UI asks for one.
    let mut frames = 0;
    while h.ui.needs_redraw() && frames < 1200 {
        h.frame(1.0 / 60.0);
        frames += 1;
    }
    assert!(frames < 1200, "never rests");
    let v = view(&e);
    assert!(v.scroll > 0.0, "{}", v.scroll);
    let before = v.selected.clone();
    h.tap_at(PointerKind::Touch, [x, y]);
    h.frame(1.0 / 60.0);
    let after = view(&e).selected;
    assert!(after.is_some() && after != before, "{before:?} {after:?}");
}

/// Round R4 (H1): a history whose read failed (desktop's thread answered
/// with an error, the web's store failing) stops asking for frames and
/// says so; read again later, the plays come in.
#[test]
fn a_history_never_read_stops_asking_for_frames_and_says_so() {
    // Never loaded: the store's read failed, as the shells say it.
    let plays = Plays::new(Rc::new(MemoryPlayStore::default()));
    plays.failed_to_read();
    let (mut h, e, _) = open(plays.clone(), super::super::DESIGN);
    // Half a minute of the shell's loop.
    let mut frames = 0;
    for _ in 0..1800 {
        if !h.ui.needs_redraw() {
            break;
        }
        h.frame(1.0 / 60.0);
        frames += 1;
    }
    assert!(frames < 1800, "still asking for frames after 30 s");
    assert!(
        view(&e).sentence.is_some(),
        "a blank list with nothing said"
    );
    assert_eq!(
        view(&e).sentence.as_deref(),
        Some(&*String::from(msg::unread()))
    );
    // Read again (the shell's next try): the plays come in.
    plays.load(|r| r.unwrap());
    plays.adopt(vec![(id(AT), ddi_play(AT, 0.9))]);
    h.run(0.3);
    let v = view(&e);
    assert_eq!((v.listed, v.sentence), (1, None));
}

/// Round R4 (H3): until the library's songs are in (the web reads them
/// after the page is up), no play is listed (each would read as a song
/// gone); where they could not be read, a play they would name says so.
#[test]
fn plays_wait_for_the_songs_and_a_failed_read_is_not_a_song_gone() {
    let read = Rc::new(std::cell::Cell::new(SongsRead::Reading));
    let e = env();
    let mut h = Harness::new(super::super::DESIGN, super::super::DESIGN, 1.0, crate::TextMode::Own);
    let mut source = HistorySource::new(three(), Rc::new(Vec::new), Rc::new(|_, _| true));
    source.songs_read = Rc::new({
        let read = read.clone();
        move || read.get()
    });
    h.push(HistoryScreen::new(e.clone(), source));
    h.run(0.5);
    let v = view(&e);
    assert_eq!((v.listed, v.sentence.clone()), (0, None), "{v:?}");
    assert!(h.ui.needs_redraw(), "waits for the songs");
    read.set(SongsRead::Failed);
    h.run(0.3);
    let v = view(&e);
    assert_eq!(v.listed, 3);
    assert_eq!(v.actions, ["Remove"]);
    assert_eq!(
        v.sentence.as_deref(),
        Some(&*String::from(msg::songs_unread()))
    );
    assert!(
        !h.texts().iter().any(|t| t.contains("no longer in your library")),
        "{:?}",
        h.texts()
    );
}

/// Round R4 (H4): a play of a chart changed since keeps its song (Go to
/// the song) and says why its results and replay are off.
#[test]
fn a_play_of_a_chart_changed_since_says_so_and_goes_to_its_song() {
    let mut edited = ddi_play(AT, 0.9);
    edited.chart.digest = ddi_chart::ChartDigest(0xdead_beef);
    let (mut h, e, calls) = open(plays_of(vec![edited]), super::super::DESIGN);
    let v = view(&e);
    // Round DW: its results open from its summary.
    assert_eq!(v.actions, ["Results", "GoTo", "Remove"]);
    assert_eq!(
        v.sentence.as_deref(),
        Some(&*String::from(msg::chart_changed_kept()))
    );
    h.tap(PointerKind::Mouse, "GoTo");
    h.run(0.2);
    assert_eq!(
        *calls.borrow(),
        vec![HistoryCall::GoToSong {
            song: "s1".into(),
            chart: 0,
            pack: Some("Mine".into()),
            style: "dance-single".into(),
        }]
    );
}

/// Round R4 (H7): the list scrolled (a glide, the wheel) publishes its
/// scroll without building the rows again, counted.
#[test]
fn a_scroll_alone_publishes_without_building_the_rows() {
    use crate::event::WheelSource;
    let plays = plays_of(
        (0..40)
            .map(|i| ddi_play(AT - f64::from(i) * 7.0 * HOUR, 0.9))
            .collect(),
    );
    let e = env();
    let mut h = Harness::new(super::super::DESIGN, super::super::DESIGN, 1.0, crate::TextMode::Own);
    let screen = HistoryScreen::new(
        e.clone(),
        HistorySource::new(plays, Rc::new(library), Rc::new(|_, _| true)),
    );
    let published = screen.published.clone();
    h.push(screen);
    h.run(0.5);
    let before = published.get();
    let at = h.centre("List");
    h.wheel_stream(at, &[120.0; 5], WheelSource::Pixels, 0.05);
    h.run(2.0);
    assert!(view(&e).scroll > 0.0, "scrolled");
    assert_eq!(published.get(), before, "the rows built again for a scroll");
}

/// Round R4: Remove armed, then another action (a play's results, which
/// cover the screen on desktop): it is not left armed under them.
#[test]
fn another_action_leaves_remove_unarmed() {
    let (mut h, e, calls) = open(three(), super::super::DESIGN);
    h.tap(PointerKind::Mouse, "Remove");
    h.run(0.2);
    assert!(view(&e).armed);
    h.tap(PointerKind::Mouse, "Results");
    h.run(0.2);
    assert_eq!(*calls.borrow(), vec![HistoryCall::Results(id(AT))]);
    assert!(!view(&e).armed, "armed under the results");
}

/// Round R4: Remove armed with the focus on the list (Remove pressed on
/// the newest play, then Home, which chooses it again and focuses the
/// list): Down steps the list, never leaving it.
#[test]
fn a_move_on_the_list_with_remove_armed_steps_the_list() {
    let (mut h, e, _) = open(three(), super::super::DESIGN);
    h.tap(PointerKind::Mouse, "Remove");
    h.run(0.2);
    assert!(view(&e).armed);
    h.key("Home", "Home");
    h.run(0.2);
    assert!(view(&e).armed);
    assert_eq!(view(&e).selected, Some(id(AT)));
    assert_eq!(h.ui.focused(), Some("List"));
    h.key("ArrowDown", "ArrowDown");
    h.run(0.2);
    assert!(!view(&e).armed);
    assert_eq!(h.ui.focused(), Some("List"), "the move stays on the list");
    assert_eq!(view(&e).selected, Some(id(AT - 2.0 * HOUR)));
}

/// Round R4 (H5): the web opens the screen anew after a play's results
/// or its replay: on the play that opened them, where it is listed.
#[test]
fn back_from_a_plays_results_the_screen_is_on_that_play() {
    let (mut h, e, _) = open(three(), super::super::DESIGN);
    h.key("ArrowDown", "ArrowDown");
    h.key("ArrowDown", "ArrowDown");
    h.run(0.2);
    let chosen = id(AT - 26.0 * HOUR);
    assert_eq!(view(&e).selected, Some(chosen.clone()));
    h.key("Enter", "Enter");
    h.run(0.2);
    h.key("Enter", "Enter");
    h.run(0.2);
    // A new screen in the session, as the web's page mounted again.
    let mut again = Harness::new(super::super::DESIGN, super::super::DESIGN, 1.0, crate::TextMode::Own);
    again.push(HistoryScreen::new(
        e.clone(),
        HistorySource::new(three(), Rc::new(library), Rc::new(|_, _| true)),
    ));
    again.run(0.5);
    assert_eq!(view(&e).selected, Some(chosen));
}

/// Round S6B: the library's songs named once while only the plays change
/// (the plays' every change named them all again), the rows reading as
/// before.
#[test]
fn the_songs_are_named_once_while_only_the_plays_change() {
    let named = Rc::new(std::cell::Cell::new(0usize));
    let n = named.clone();
    let songs: Rc<dyn Fn() -> Vec<KnownSong>> = Rc::new(move || {
        n.set(n.get() + 1);
        library()
    });
    let plays = three();
    let made = &crate::state::history::list::INDEXES_MADE;
    made.set(0);
    let (mut h, e, _) = open_with(plays.clone(), super::super::DESIGN, crate::TextMode::Mirror, songs);
    let lines = |e: &Env| -> String {
        view(e)
            .lines
            .iter()
            .map(|l| crate::testing::rounded(l))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let mut seen = vec![lines(&e)];
    for k in 1..=3 {
        let at = AT - f64::from(k) * HOUR / 4.0;
        plays.adopt(vec![(id(at), ddi_play(at, 0.5 + f64::from(k) / 10.0))]);
        h.run(0.3);
        seen.push(lines(&e));
    }
    h.key("Slash", "/");
    h.sync("wings", [5, 5], None);
    h.run(0.2);
    seen.push(lines(&e));
    assert_eq!(seen.join("\n--\n"), ROWS_BEFORE);
    assert_eq!(named.get(), 1, "the songs named again");
    assert_eq!(made.get(), 1, "the songs indexed again");
}

/// The rows [`the_songs_are_named_once_while_only_the_plays_change`]
/// reads, as they read before round S6B.
const ROWS_BEFORE: &str = "# 2026-12-09 · December 9, 2026 · 2\n001796827800000-0000|14:50|Butterfly Wings|Single · HARD 9|AD 936000 CLEAR|\n001796820600000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 988000 CLEAR|★ best\n# 2026-12-08 · December 8, 2026 · 1\n001796734200000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 832000 CLEAR|\n--\n# 2026-12-09 · December 9, 2026 · 3\n001796827800000-0000|14:50|Butterfly Wings|Single · HARD 9|AD 936000 CLEAR|\n001796826900000-0000|14:35|Butterfly Wings|Single · HARD 9|AD 624000 CLEAR|\n001796820600000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 988000 CLEAR|★ best\n# 2026-12-08 · December 8, 2026 · 1\n001796734200000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 832000 CLEAR|\n--\n# 2026-12-09 · December 9, 2026 · 4\n001796827800000-0000|14:50|Butterfly Wings|Single · HARD 9|AD 936000 CLEAR|\n001796826900000-0000|14:35|Butterfly Wings|Single · HARD 9|AD 624000 CLEAR|\n001796826000000-0000|14:20|Butterfly Wings|Single · HARD 9|AD 728000 CLEAR|\n001796820600000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 988000 CLEAR|★ best\n# 2026-12-08 · December 8, 2026 · 1\n001796734200000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 832000 CLEAR|\n--\n# 2026-12-09 · December 9, 2026 · 5\n001796827800000-0000|14:50|Butterfly Wings|Single · HARD 9|AD 936000 CLEAR|\n001796826900000-0000|14:35|Butterfly Wings|Single · HARD 9|AD 624000 CLEAR|\n001796826000000-0000|14:20|Butterfly Wings|Single · HARD 9|AD 728000 CLEAR|\n001796825100000-0000|14:05|Butterfly Wings|Single · HARD 9|AD 832000 CLEAR|\n001796820600000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 988000 CLEAR|★ best\n# 2026-12-08 · December 8, 2026 · 1\n001796734200000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 832000 CLEAR|\n--\n# 2026-12-09 · December 9, 2026 · 5\n001796827800000-0000|14:50|Butterfly Wings|Single · HARD 9|AD 936000 CLEAR|\n001796826900000-0000|14:35|Butterfly Wings|Single · HARD 9|AD 624000 CLEAR|\n001796826000000-0000|14:20|Butterfly Wings|Single · HARD 9|AD 728000 CLEAR|\n001796825100000-0000|14:05|Butterfly Wings|Single · HARD 9|AD 832000 CLEAR|\n001796820600000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 988000 CLEAR|★ best\n# 2026-12-08 · December 8, 2026 · 1\n001796734200000-0000|12:50|Butterfly Wings|Single · HARD 9|AD 832000 CLEAR|";
