//! Review 6, item 8 (investigated, not fixed): a line the play's own
//! `flush` started after its last frame (one that waited as the play
//! ended) is kept in its log with its start after that frame. What its
//! stored replay does with such a line, on the kept full combo's log with
//! its last line moved past the last frame as a flush would have kept it
//! (none of the plays tried here had their flush start a line: the end's
//! line comes about a second before the last frame and cuts what speaks).
//! Pinned as found, for the maintainer to decide: a fix turns it round.

use super::*;

/// The kept full combo, and the song second of its last frame.
fn kept() -> (Played, f64) {
    let settings = voiced();
    let song = bundled("beatucada");
    let clock: Clock = Rc::new(RefCell::new(100.0));
    let mut config = SessionConfig::from_settings(&settings, true, None);
    config.seed = 7;
    config.outlook = Some(crate::announcer::Outlook::default());
    let mut s = PlaySession::start(
        &song,
        3,
        &settings,
        config,
        FakeAudio::new(&clock, 0.0),
        110.0,
        FakeInputs::new(&clock),
    )
    .unwrap();
    s.set_voice(play_voice());
    s.announcer.keep_log();
    let event = run(&mut s, &clock, 60.0, 300.0).expect("the play ends");
    let last = s.timing.song_at(s.audio().now().context_time);
    let SessionEvent::Finished { results, facts, .. } = event else {
        panic!("not finished");
    };
    let record = record_of(&song, 3, &settings, &results, &facts);
    let (entry, _) = new_entry(play_id(record.time, 1), &record, &facts.log, &results).unwrap();
    let said = s
        .announcer_trace()
        .spoken()
        .into_iter()
        .map(|(f, _)| f)
        .filter(|f| !f.starts_with("evaluation"))
        .collect();
    let p = Played {
        heard: heard(s.audio(), &s.timing),
        song,
        record,
        entry,
        said,
    };
    (p, last)
}

/// The kept log's last line moved to start `after` seconds past the
/// play's last frame: its stored replay asks the platform for every line
/// before it as the play did, and for it not at all, or (within the
/// window a line is put on the clock ahead, 0.1 s) takes it back before
/// it starts; no entry of its trace names it more times than the lines
/// before it do (past the window, 1 s, too).
#[test]
fn a_line_started_after_the_last_frame_is_left_out_of_its_stored_replay() {
    let (p, last) = kept();
    let log = log_of(&p);
    let n = log.lines.len();
    let folder = log.lines[n - 1].line.clone();
    let before = log.lines[..n - 1]
        .iter()
        .filter(|l| l.line == folder)
        .count();
    for after in [0.1, 1.0] {
        let mut moved = log.clone();
        let l = &mut moved.lines[n - 1];
        assert!(l.start < last, "its last line said before its last frame");
        let length = l.end.map(|e| e - l.start);
        l.start = last + after;
        l.end = length.map(|d| l.start + d);
        l.cut = None;
        let text = moved.to_text();
        let (mut s, clock) = replay_session(
            &p,
            |r| r["announcer"] = serde_json::Value::String(text),
            Some(voice(Made::Stored, None, 0.0)),
            &voiced(),
            0.04,
        );
        run(&mut s, &clock, 60.0, 300.0).expect("the replay ends");
        let end = s
            .timing
            .song_at(s.audio().now().context_time - s.audio().latency);
        assert!(
            (end - last).abs() < 0.1,
            "the replay's last frame at {end:.3}, the play's at {last:.3}"
        );
        let heard = heard(s.audio(), &s.timing);
        let said: Vec<String> = s
            .announcer_trace()
            .spoken()
            .into_iter()
            .map(|(f, _)| f)
            .filter(|f| !f.starts_with("evaluation"))
            .collect();
        assert_eq!(said, p.said[..n - 1], "{after}");
        // Every line before it asked for as the play asked; it, put on
        // the clock ahead or not, stopped before it starts or never asked
        // for (what follows is the results').
        for (a, b) in p.heard[..n - 1].iter().zip(&heard) {
            assert!(a.0 == b.0 && (a.1 - b.1).abs() < 2e-6, "{a:?} {b:?}");
        }
        let at = last + after;
        let sounded = heard
            .iter()
            .filter(|h| (h.1 - at).abs() < 1e-6)
            .filter(|h| h.2.is_none_or(|(cut, _)| cut > h.1))
            .count();
        assert_eq!(sounded, 0, "{after}: {heard:?}");
        let traced = s
            .announcer_trace()
            .entries()
            .filter(|e| e.line.as_ref() == Some(&folder) || e.kind == folder)
            .count();
        assert_eq!(traced, before, "{after}: {folder}");
    }
}
