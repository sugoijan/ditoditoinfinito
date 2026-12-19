//! Round FD, item 2 (`r5b-report.md`, question 4): the results' first
//! clear and new record read the history before the play, and a history
//! not read yet (the web before its summaries, a failed read, desktop
//! with no store) is not "never played": neither line is said, the
//! grade's own line and the rest are said as before.

use super::*;
use crate::announcer::Outlook;
use ddi_ui::state::history::History;

/// Beatucada's Hard chart played near perfect (the comparison's first
/// plan) under DDI with [`made_up_voice`], `outlook` handed to it: the
/// lines said, by folder, the results' among them.
fn said_with(outlook: impl FnOnce(&Song, usize, &Settings) -> Outlook) -> Vec<String> {
    let song = bundled("beatucada");
    let chart = chart_of(&song, ddi_chart::Difficulty::Hard);
    let settings = settings();
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&settings, false, None);
    config.seed = 7;
    config.outlook = Some(outlook(&song, chart, &settings));
    let mut s = PlaySession::start(
        &song,
        chart,
        &settings,
        config,
        FakeAudio::new(&clock, 0.0),
        1000.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    s.set_voice(made_up_voice());
    let host = 200.0;
    let lead = host - s.player.clock().song_time_at_host(HostTime(host));
    for p in script(&s.player, |_, _| Hit::new(6.0, 0.0), 0x5401) {
        let key = KEYS[usize::from(p.lane) % 4];
        s.inputs.key(p.down + lead, key, true);
        s.inputs.key(p.up + lead, key, false);
    }
    let Some(SessionEvent::Finished { .. }) = run(&mut s, &clock, 60.0, 600.0) else {
        panic!("no end");
    };
    s.announcer_trace()
        .spoken()
        .iter()
        .map(|(f, _)| f.clone())
        .collect()
}

/// The results' lines among `said`.
fn results(said: &[String]) -> Vec<&str> {
    said.iter()
        .map(String::as_str)
        .filter(|l| l.starts_with("evaluation"))
        .collect()
}

#[test]
fn a_history_not_read_yet_says_neither_first_clear_nor_new_record() {
    let history = History::default();
    // Read, and empty: never played, so a first clear.
    let read = said_with(|song, chart, settings| {
        Outlook::before(&history, true, song, chart, settings, false)
    });
    let read = results(&read);
    assert!(read.contains(&"evaluation first clear"), "{read:?}");
    // Not read yet: neither first clear nor a new record; the grade's own
    // line and the rest as before.
    let unread = said_with(|song, chart, settings| {
        Outlook::before(&history, false, song, chart, settings, false)
    });
    let unread = results(&unread);
    assert!(
        !unread
            .iter()
            .any(|l| *l == "evaluation first clear" || *l == "evaluation new record"),
        "{unread:?}"
    );
    let rest: Vec<&str> = read
        .iter()
        .copied()
        .filter(|l| *l != "evaluation first clear")
        .collect();
    assert_eq!(unread, rest);
    assert!(!unread.is_empty());
    // Desktop with no store hands an outlook of the favorite alone: the
    // same unknown.
    let none = said_with(|_, _, _| Outlook {
        favorite: true,
        ..Outlook::default()
    });
    assert_eq!(results(&none), rest);
}
