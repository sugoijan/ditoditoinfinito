//! The history screen's list over made-up summaries.

use super::super::tests::{ddi_key, ddi_play, itg, known_songs, listed_id, summary};
use super::*;
use crate::state::history::{Lamp, OriginChart, OriginReach, PlaySummary};

/// 2026-12-09 14:50 UTC, in ms since the epoch.
const AT: f64 = 1_796_827_800_000.0;
const MINUTE: f64 = 60_000.0;

fn list_of(plays: Vec<(f64, PlaySummary)>, tz: i32) -> PlayList {
    let mut h = History::default();
    for (n, (time, mut s)) in plays.into_iter().enumerate() {
        s.time = time;
        h.add(listed_id(time, n as u32), s);
    }
    PlayList::new(&h, known_songs(None), &ddi_key().best_key(), false, &|_| tz)
}

fn fold(s: &str) -> String {
    s.to_string()
}

fn plays_of(items: &[Item]) -> Vec<usize> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Play(p) => Some(*p),
            Item::Day(_) => None,
        })
        .collect()
}

fn days_of(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Day(d) => Some(day_text(*d)),
            Item::Play(_) => None,
        })
        .collect()
}


/// Newest first, a heading a local day: 14:50 and 15:10 UTC are one day
/// in London and two in Tokyo, where midnight falls between them.
#[test]
fn a_heading_a_local_day_at_a_fixed_offset() {
    let plays = || vec![(AT, ddi_play(0.0, 0.9)), (AT + 20.0 * MINUTE, ddi_play(0.0, 0.8))];
    let mut london = list_of(plays(), 0);
    let items = london.items(&Filters::default(), &fold);
    assert_eq!(days_of(&items), ["2026-12-09"]);
    assert_eq!(items.len(), 3);
    // Newest first.
    let first = london.row(plays_of(&items)[0], &|_| None).unwrap();
    assert_eq!(first.time, "15:10");
    assert_eq!(day_count(&items, 0), 2);
    let mut tokyo = list_of(plays(), 9 * 60);
    let items = tokyo.items(&Filters::default(), &fold);
    assert_eq!(days_of(&items), ["2026-12-10", "2026-12-09"]);
    let rows: Vec<String> = plays_of(&items)
        .into_iter()
        .map(|i| tokyo.row(i, &|_| None).unwrap().time)
        .collect();
    assert_eq!(rows, ["00:10", "23:50"]);
    assert_eq!(day_count(&items, 0), 1);
    assert_eq!(day_count(&items, 2), 1);
}

/// A row as song select names its song and chart, its score as the
/// Score display shows it, with every action.
#[test]
fn a_rows_facts_are_the_librarys() {
    let mut list = list_of(vec![(AT, ddi_play(0.0, 0.9))], 0);
    let items = list.items(&Filters::default(), &fold);
    let row = list.row(plays_of(&items)[0], &|_| None).unwrap();
    assert_eq!(row.title.as_deref(), Some("Butterfly Wings"));
    assert_eq!(row.artist.as_deref(), Some("Somebody"));
    let chart = row.chart.unwrap();
    assert_eq!((chart.difficulty, chart.meter), (Difficulty::Hard, 9));
    assert!(chart.entry.is_some());
    assert_eq!(row.song, Some(("s1".into(), 0)));
    assert!(row.best);
    assert_eq!(row.ruleset, None, "the rules played by now are not named");
    assert!(!row.autoplay && !row.quit && !row.rejudged);
    assert_eq!(
        row.actions,
        Actions {
            results: true,
            watch: true,
            summary: false,
            go_to_song: true,
            play: false,
            remove: true,
        }
    );
    assert!(!row.score.is_empty() && row.score != "…");
}

/// Each filter alone, and the search folded as the screens fold it.
#[test]
fn each_filter_leaves_what_it_says() {
    let mut quit = ddi_play(0.0, 0.5);
    quit.ended = Ending::Quit;
    let mut auto = ddi_play(0.0, 1.0);
    auto.autoplay = true;
    let mut gone = ddi_play(0.0, 0.7);
    gone.chart.song = "elsewhere".into();
    gone.chart.digest = ChartDigest(7);
    let mut found = gone.clone();
    found.origin = Some(PlayOrigin {
        source: "example".into(),
        item: "song-22".into(),
        revision: Some("r1".into()),
        song: 0,
        title: "Found Tune".into(),
        artist: "A Finder".into(),
        chart: OriginChart {
            name: String::new(),
            style: "dance-single".into(),
            difficulty: Difficulty::Easy,
            meter: 3,
        },
        reach: Some(OriginReach::Play),
    });
    let mut list = list_of(
        vec![
            (AT, ddi_play(0.0, 0.8)),
            (AT + MINUTE, ddi_play(0.0, 0.9)),
            (AT + 2.0 * MINUTE, summary(&itg(), 0.0, 0.95, Lamp::Clear)),
            (AT + 3.0 * MINUTE, quit),
            (AT + 4.0 * MINUTE, auto),
            (AT + 5.0 * MINUTE, gone),
            (AT + 6.0 * MINUTE, found),
        ],
        0,
    );
    let all = plays_of(&list.items(&Filters::default(), &fold));
    assert_eq!(all, [0, 1, 2, 3, 4, 5, 6]);
    let only = |list: &mut PlayList, f: Filters| plays_of(&list.items(&f, &fold));
    // Newest first: 0 the found song, 1 the gone one, 2 the autoplay, 3
    // the quit, 4 under ITG, 5 and 6 under DDI (5 the better).
    assert_eq!(
        only(
            &mut list,
            Filters {
                hide_quits: true,
                ..Filters::default()
            }
        ),
        [0, 1, 4, 5, 6]
    );
    // The chart's best under each rules: DDI's 0.9 and ITG's one; the gone
    // songs' chart (one content) its own, the older of two alike.
    assert_eq!(
        only(
            &mut list,
            Filters {
                bests: true,
                ..Filters::default()
            }
        ),
        [1, 4, 5],
        "{:?}",
        (0..7)
            .map(|i| list.row(i, &|_| None).unwrap().best)
            .collect::<Vec<_>>()
    );
    // DDI's alone (the gone songs' by the default rules, DDI too).
    assert_eq!(
        only(
            &mut list,
            Filters {
                this_ruleset: true,
                ..Filters::default()
            }
        ),
        [0, 1, 2, 3, 5, 6]
    );
    let searched = |list: &mut PlayList, text: &str| {
        only(
            list,
            Filters {
                search: text.into(),
                ..Filters::default()
            },
        )
    };
    assert_eq!(searched(&mut list, "butterfly"), [2, 3, 4, 5, 6]);
    assert_eq!(searched(&mut list, "FINDER"), [0]);
    assert_eq!(searched(&mut list, "nothing like it"), Vec::<usize>::new());
    assert_eq!(searched(&mut list, "  "), all);
}

/// One chart's plays under two rulesets: each rules' best marked, the
/// rules named only where they are not those it is played by now.
#[test]
fn a_best_under_each_of_two_rulesets() {
    let mut list = list_of(
        vec![
            (AT, summary(&itg(), 0.0, 0.95, Lamp::Clear)),
            (AT + MINUTE, summary(&itg(), 0.0, 0.90, Lamp::Clear)),
            (AT + 2.0 * MINUTE, ddi_play(0.0, 0.5)),
            (AT + 3.0 * MINUTE, ddi_play(0.0, 0.4)),
        ],
        0,
    );
    let items = list.items(&Filters::default(), &fold);
    let rows: Vec<Row> = plays_of(&items)
        .into_iter()
        .map(|i| list.row(i, &|_| None).unwrap())
        .collect();
    let best: Vec<bool> = rows.iter().map(|r| r.best).collect();
    assert_eq!(best, [false, true, false, true]);
    let named: Vec<Option<&str>> = rows.iter().map(|r| r.ruleset.as_deref()).collect();
    assert_eq!(named, [None, None, Some("ITG"), Some("ITG")]);
}

/// A play whose song is gone: nothing invented, Remove alone; one found
/// by a source: where it came from, and Play while that source is on.
#[test]
fn a_song_that_is_gone_keeps_only_what_is_known() {
    let mut gone = ddi_play(0.0, 0.7);
    gone.chart.song = "elsewhere".into();
    gone.chart.digest = ChartDigest(7);
    let mut found = gone.clone();
    found.origin = Some(PlayOrigin {
        source: "example".into(),
        item: "song-22".into(),
        revision: None,
        song: 1,
        title: "Found Tune".into(),
        artist: "A Finder".into(),
        chart: OriginChart {
            name: String::new(),
            style: "dance-single".into(),
            difficulty: Difficulty::Easy,
            meter: 3,
        },
        reach: None,
    });
    let list = list_of(vec![(AT, gone), (AT + MINUTE, found)], 0);
    let row = list.row(1, &|_| Some(Found::Ready)).unwrap();
    assert_eq!(row.title, None);
    assert_eq!(row.artist, None);
    assert_eq!(row.chart, None);
    assert_eq!(row.song, None);
    assert_eq!(row.origin, None);
    // Round DW: its results from its summary alone.
    assert_eq!(
        row.actions,
        Actions {
            remove: true,
            summary: true,
            ..Actions::default()
        }
    );
    let row = list.row(0, &|_| Some(Found::Ready)).unwrap();
    assert_eq!(row.title.as_deref(), Some("Found Tune"));
    assert_eq!(row.chart.as_ref().map(|c| c.meter), Some(3));
    assert!(row.chart.unwrap().entry.is_none());
    assert_eq!(
        row.origin
            .as_ref()
            .map(|(o, f)| (o.item.as_str(), f.clone())),
        Some(("song-22", Some(Found::Ready)))
    );
    assert!(row.actions.play && row.actions.remove);
    assert!(!row.actions.results && !row.actions.watch && !row.actions.go_to_song);
    // Its source off: said, and no Play.
    let row = list.row(0, &|_| Some(Found::SourceOff)).unwrap();
    assert!(!row.actions.play);
    assert_eq!(row.origin.unwrap().1, Some(Found::SourceOff));
    // A shell without sources (the web): no Play, and nothing said.
    let row = list.row(0, &|_| None).unwrap();
    assert!(!row.actions.play);
    assert_eq!(row.origin.unwrap().1, None);
}

/// A pack imported again under new ids: its plays found by their chart's
/// content.
#[test]
fn a_chart_found_by_its_content_under_another_song_id() {
    let mut moved = ddi_play(0.0, 0.7);
    moved.chart.song = "old-id".into();
    let list = list_of(vec![(AT, moved)], 0);
    let row = list.row(0, &|_| None).unwrap();
    assert_eq!(row.song, Some(("s1".into(), 0)));
    assert!(row.actions.results);
}

#[test]
fn an_empty_history_lists_nothing() {
    let mut list = list_of(Vec::new(), 0);
    assert!(list.is_empty());
    assert!(list.items(&Filters::default(), &fold).is_empty());
    assert!(
        list.items(
            &Filters {
                search: "x".into(),
                bests: true,
                ..Filters::default()
            },
            &fold
        )
        .is_empty()
    );
    assert_eq!(list.row(0, &|_| None), None);
}

/// The list over 50,000 made-up plays: made, filtered and a screen of
/// rows built, timed (printed, never asserted).
#[test]
fn fifty_thousand_plays_timed() {
    let base = ddi_play(0.0, 0.8);
    let mut h = History::default();
    for n in 0..50_000u32 {
        let mut s = base.clone();
        s.time = AT - f64::from(n) * 7.0 * MINUTE;
        // A thousand charts, a tenth of them in the library.
        if n % 10 != 0 {
            s.chart.song = format!("gone-{}", n % 1000);
            s.chart.digest = ChartDigest(u128::from(n % 1000) + 1);
        }
        s.autoplay = n % 17 == 0;
        h.add(listed_id(s.time, n), s);
    }
    let start = std::time::Instant::now();
    let mut list = PlayList::new(&h, known_songs(None), &ddi_key().best_key(), true, &|_| 60);
    let made = start.elapsed();
    let start = std::time::Instant::now();
    let items = list.items(&Filters::default(), &fold);
    let listed = start.elapsed();
    let start = std::time::Instant::now();
    let filtered = list.items(
        &Filters {
            search: "wings".into(),
            hide_quits: true,
            ..Filters::default()
        },
        &fold,
    );
    let searched = start.elapsed();
    let start = std::time::Instant::now();
    let rows: Vec<Row> = plays_of(&items)
        .into_iter()
        .take(20)
        .filter_map(|i| list.row(i, &|_| None))
        .collect();
    let built = start.elapsed();
    assert_eq!(rows.len(), 20);
    assert_eq!(plays_of(&items).len(), 50_000);
    assert!(!filtered.is_empty());
    println!(
        "50,000 plays: made in {made:?}, listed ({} lines) in {listed:?}, searched and filtered ({} lines) in {searched:?}, 20 rows built in {built:?}",
        items.len(),
        filtered.len()
    );
}

/// A day's heading by the screen's clock: today's "Today", the day
/// before's "Yesterday", any other day (a day ahead too: a play dated in
/// the future) its date; across midnight by the player's own time.
#[test]
fn days_read_today_yesterday_or_their_date() {
    let today = local_day(AT, 0);
    assert_eq!(day_text(today), "2026-12-09");
    assert_eq!(day_name(today, Some(today)), DayName::Today);
    assert_eq!(day_name(today - 1, Some(today)), DayName::Yesterday);
    assert_eq!(
        day_name(today - 2, Some(today)),
        DayName::Date {
            year: 2026,
            month: 12,
            day: 7
        }
    );
    // A play dated tomorrow (a clock set ahead when it was kept) is
    // never today's.
    assert_eq!(
        day_name(today + 1, Some(today)),
        DayName::Date {
            year: 2026,
            month: 12,
            day: 10
        }
    );
    // No clock: every day its date.
    assert_eq!(
        day_name(today, None),
        DayName::Date {
            year: 2026,
            month: 12,
            day: 9
        }
    );
    // 14:59 and 15:01 UTC: one day in London, two in Tokyo (23:59 and
    // 00:01), where the play at 23:59 is then yesterday's.
    let (before, after) = (AT + 9.0 * MINUTE, AT + 11.0 * MINUTE);
    assert_eq!(local_day(before, 0), local_day(after, 0));
    let tokyo = 9 * 60;
    let now = local_day(after, tokyo);
    assert_eq!(
        day_name(local_day(before, tokyo), Some(now)),
        DayName::Yesterday
    );
    assert_eq!(day_name(local_day(after, tokyo), Some(now)), DayName::Today);
    // New Year's Eve from New Year's Day.
    let jan1 = local_day(1_798_761_600_000.0, 0);
    assert_eq!(day_text(jan1), "2027-01-01");
    assert_eq!(day_name(jan1 - 1, Some(jan1)), DayName::Yesterday);
    assert_eq!(
        day_name(jan1 - 2, Some(jan1)),
        DayName::Date {
            year: 2026,
            month: 12,
            day: 30
        }
    );
}

/// A quit's row says QUIT once, in its grade's place (its lamp says the
/// same and is left out); a failed play's says F and FAILED.
#[test]
fn a_quit_says_quit_once() {
    let mut quit = ddi_play(0.0, 0.4);
    quit.ended = Ending::Quit;
    let w = quit.worked.as_mut().unwrap();
    w.grade = "QUIT".into();
    w.lamp = Lamp::Quit;
    let mut failed = ddi_play(0.0, 0.3);
    let w = failed.worked.as_mut().unwrap();
    w.grade = "F".into();
    w.lamp = Lamp::Failed;
    failed.ended = Ending::Failed;
    let mut list = list_of(vec![(AT, quit), (AT + MINUTE, failed)], 0);
    let items = list.items(&Filters::default(), &fold);
    let rows: Vec<(String, &str, &str)> = plays_of(&items)
        .into_iter()
        .map(|i| {
            let r = list.row(i, &|_| None).unwrap();
            (r.grade, r.lamp, r.lamp_text)
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("F".to_string(), "Failed", "FAILED"),
            ("QUIT".to_string(), "Quit", "")
        ]
    );
}

/// A play of a song still in the library whose chart changed since (its
/// content's digest no longer any chart's): the song is named and its
/// song can be gone to; only its results and replay are off.
#[test]
fn a_play_of_a_chart_changed_since_still_names_its_song() {
    let mut edited = ddi_play(0.0, 0.7);
    // The same song id as the library's "s1", a digest no chart has now.
    assert_eq!(edited.chart.song, "s1");
    edited.chart.digest = ChartDigest(0xdead_beef);
    let mut list = list_of(vec![(AT, edited)], 0);
    let items = list.items(&Filters::default(), &fold);
    let row = list.row(plays_of(&items)[0], &|_| None).unwrap();
    assert_eq!(
        row.title.as_deref(),
        Some("Butterfly Wings"),
        "the song is in the library: named, never 'no longer in your library'"
    );
    assert!(!row.actions.results && !row.actions.watch, "its chart is not there");
    // Its song can be gone to, its chart said unknown.
    assert!(row.actions.go_to_song && row.changed && row.chart.is_none());
    assert_eq!(row.song, Some(("s1".into(), 0)));
    assert_eq!(row.style.as_deref(), Some("dance-single"));
    assert_eq!(row.origin, None);
    // A search by the song's title finds it too.
    let found = list.items(
        &Filters {
            search: "butterfly".into(),
            ..Filters::default()
        },
        &fold,
    );
    assert_eq!(plays_of(&found).len(), 1);
}

/// [`list_of`] with a time zone whose offset changes over time.
fn list_in(plays: Vec<(f64, PlaySummary)>, tz: &dyn Fn(f64) -> i32) -> PlayList {
    let mut h = History::default();
    for (n, (time, mut s)) in plays.into_iter().enumerate() {
        s.time = time;
        h.add(listed_id(time, n as u32), s);
    }
    PlayList::new(&h, known_songs(None), &ddi_key().best_key(), false, tz)
}

/// Round R4 (H6): an offset that changes within an hour of UTC (on a
/// half hour, as in some places): each play's time by its own offset,
/// never by its hour's newest play's.
#[test]
fn an_offset_changing_within_an_hour_gives_each_play_its_own() {
    // 14:30 UTC: an hour back.
    let change = AT - 20.0 * MINUTE;
    let tz = move |t: f64| if t < change { 0 } else { -60 };
    let mut list = list_in(
        vec![
            (change - 15.0 * MINUTE, ddi_play(0.0, 0.8)),
            (change + 15.0 * MINUTE, ddi_play(0.0, 0.9)),
        ],
        &tz,
    );
    let items = list.items(&Filters::default(), &fold);
    let times: Vec<String> = plays_of(&items)
        .into_iter()
        .map(|i| list.row(i, &|_| None).unwrap().time)
        .collect();
    assert_eq!(times, ["13:45", "14:15"]);
}

/// Round R4 (H6): where the local day goes back as the time goes on (an
/// offset changed past midnight), a day has one heading, its plays all
/// under it, never two headings of one day (whose list keys would be one).
#[test]
fn a_day_that_comes_back_has_one_heading() {
    // 2026-12-10 01:00 UTC: two hours back.
    let midnight = 1_796_860_800_000.0;
    let change = midnight + 60.0 * MINUTE;
    let tz = move |t: f64| if t < change { 0 } else { -120 };
    let mut list = list_in(
        vec![
            // 12-09 23:50, 12-10 00:50, then 12-09 23:10 by the clock.
            (midnight - 10.0 * MINUTE, ddi_play(0.0, 0.7)),
            (midnight + 50.0 * MINUTE, ddi_play(0.0, 0.8)),
            (change + 10.0 * MINUTE, ddi_play(0.0, 0.9)),
        ],
        &tz,
    );
    let items = list.items(&Filters::default(), &fold);
    assert_eq!(days_of(&items), ["2026-12-10", "2026-12-09"], "{items:?}");
    assert_eq!(day_count(&items, 0), 1);
    assert_eq!(day_count(&items, 2), 2);
}

/// Round DW: a play whose song is gone, or whose chart changed since, has
/// its summary-only results where it was worked out (what it kept, its
/// rules, when, why); a play of a chart in the library, or one never
/// worked out, has none.
#[test]
fn a_play_without_its_chart_has_its_summary_alone() {
    let known = ddi_play(0.0, 0.9);
    let mut gone = ddi_play(0.0, 0.7);
    gone.chart.song = "elsewhere".into();
    gone.chart.digest = ChartDigest(7);
    let mut edited = ddi_play(0.0, 0.6);
    edited.chart.digest = ChartDigest(0xdead_beef);
    edited.autoplay = true;
    let mut never = gone.clone();
    never.worked = None;
    let list = list_of(
        vec![
            (AT, known),
            (AT + MINUTE, gone.clone()),
            (AT + 2.0 * MINUTE, edited.clone()),
            (AT + 3.0 * MINUTE, never),
        ],
        60,
    );
    // Newest first.
    assert_eq!(list.summary(0), None, "never worked out");
    let s = list.summary(1).unwrap();
    assert_eq!(s.why, SummaryWhy::ChartChanged);
    assert_eq!(s.worked, edited.worked.clone().unwrap());
    assert!(s.autoplay && !s.quit);
    assert_eq!(s.when, "2026-12-09 15:52");
    assert_eq!(s.ruleset, ddi_key());
    let s = list.summary(2).unwrap();
    assert_eq!(s.why, SummaryWhy::Gone);
    assert_eq!(s.worked, gone.worked.clone().unwrap());
    assert_eq!(list.summary(3), None, "its chart is in the library");
    let row = |i| list.row(i, &|_| None).unwrap().actions;
    assert_eq!(
        [0, 1, 2, 3].map(|i| (row(i).results, row(i).summary)),
        [(false, false), (false, true), (false, true), (true, false)]
    );
}

/// Round DW: the search finds a play by what song select finds its song
/// by: its pack's name, its credit, a chart's credit or name (any of the
/// song's charts, as song select matches a song by all of them), the
/// transliterations; not by what no field holds.
#[test]
fn a_search_finds_plays_by_song_select_s_fields() {
    let mut songs = known_songs(Some("Spring Pack"));
    let entry = &mut songs[0].entry;
    entry.credit = "Bundled by Kite".into();
    entry.title_translit = "Chou no Hane".into();
    entry.charts[0].credit = "Stepped by Marlowe".into();
    let mut other = entry.charts[0].clone();
    other.index = 1;
    other.digest = Some(ChartDigest(99));
    other.credit = String::new();
    other.name = "Lantern Edit".into();
    entry.charts.push(other);
    let mut h = History::default();
    h.add(listed_id(AT, 0), ddi_play(AT, 0.9));
    let mut gone = ddi_play(AT + MINUTE, 0.7);
    gone.chart.song = "elsewhere".into();
    gone.chart.digest = ChartDigest(7);
    h.add(listed_id(AT + MINUTE, 1), gone);
    let mut list = PlayList::new(&h, songs, &ddi_key().best_key(), false, &|_| 0);
    let mut found = |text: &str| {
        plays_of(&list.items(
            &Filters {
                search: text.into(),
                ..Filters::default()
            },
            &fold,
        ))
    };
    for text in ["spring pack", "Kite", "marlowe", "lantern edit", "chou no"] {
        assert_eq!(found(&text.to_lowercase()), [1], "{text}");
    }
    assert_eq!(found("butterfly"), [1]);
    assert_eq!(found("nothing like it"), Vec::<usize>::new());
}
