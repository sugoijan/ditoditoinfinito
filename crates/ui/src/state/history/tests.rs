use std::cell::RefCell;
use std::rc::Rc;

use ddi_chart::Song;
use ddi_chart::formats::sm::parse_simfile;
use ddi_engine::player::{PlayOptions, Player, Results};
use ddi_engine::rules::presets;
use ddi_platform::history::MemoryPlayStore;

use super::*;

const SM: &str = "#TITLE:History;#OFFSET:0;#BPMS:0=120;
#NOTES:
     dance-single:
     :
     Hard:
     5:
     0,0,0,0,0:
1000
0100
0010
0001
,
1000
0100
0010
0001
;
#NOTES:
     dance-single:
     :
     Easy:
     2:
     0,0,0,0,0:
1000
0000
0001
0000
,
0100
0000
0010
0000
;
";

pub(crate) fn song() -> Song {
    parse_simfile(SM, "sm").unwrap()
}

/// A play of chart `index` pressed `bias` seconds late (none: no presses):
/// its log and what it comes to.
pub(crate) fn play(
    song: &Song,
    index: usize,
    rules: &RulesetKey,
    bias: Option<f64>,
) -> (PlayLog, Results) {
    let ruleset = rules.build(&song.charts[index]);
    let player = Player::new(song, index, ruleset, PlayOptions::default());
    let mut inputs = Vec::new();
    if let Some(bias) = bias {
        for p in ddi_engine::autoplay::script(player.judge().notes(), bias) {
            inputs.push(LoggedInput {
                time: p.press,
                lane: p.lane,
                pressed: true,
            });
            inputs.push(LoggedInput {
                time: p.release,
                lane: p.lane,
                pressed: false,
            });
        }
    }
    inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
    let log = PlayLog {
        start: 0.0,
        inputs,
        ..Default::default()
    };
    let results = replay(song, index, rules, &PlayOptions::default(), &log);
    (log, results)
}

pub(crate) fn record(
    song: &Song,
    index: usize,
    rules: &RulesetKey,
    time: f64,
    auto: bool,
) -> PlayRecord {
    PlayRecord {
        version: RECORD_VERSION,
        chart: ChartKey {
            song: "s1".into(),
            digest: song.chart_digest(index),
            index: index as u32,
        },
        ruleset: rules.clone(),
        options: PlayOptions::default(),
        song_offset: 0.0,
        setup: PlaySetup {
            inputs: vec![InputDevice::Keyboard],
            ..PlaySetup::default()
        },
        settings: serde_json::json!({ "speed": 2.0, "a_field_added_later": [1, 2] }),
        ended: Ending::Finished,
        autoplay: auto.then_some(Autoplay {
            pad: false,
            bias: 0.0,
        }),
        time,
        app_version: "0.1.0".into(),
        judge_version: JUDGE_VERSION,
        origin: None,
        announcer: None,
        remarks: None,
        presses: Vec::new(),
    }
}

pub(crate) fn itg() -> RulesetKey {
    presets::itg().key()
}

pub(super) fn answered<T: 'static>() -> (Rc<RefCell<Option<T>>>, impl FnOnce(T) + 'static) {
    let cell = Rc::new(RefCell::new(None));
    let c = cell.clone();
    (cell, move |v| *c.borrow_mut() = Some(v))
}

#[test]
fn a_play_is_kept_whole_and_read_back() {
    let song = song();
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    assert_eq!(results.tally.taps[0], 8, "{:?}", results.tally);
    let rec = record(&song, 0, &itg(), 1_000.0, false);
    let (entry, summary) = new_entry(play_id(1_000.0, 7), &rec, &log, &results).unwrap();
    let worked = summary.worked.clone().unwrap();
    assert_eq!(worked.judge_version, JUDGE_VERSION);
    assert!(worked.lamp >= Lamp::FullCombo);
    assert_eq!(worked.late_edges, 0);
    assert!(!summary.autoplay);
    // Everything comes back: the record (with the settings' unknown
    // fields), the log, the timing as played.
    let back: PlayRecord = serde_json::from_str(&entry.record).unwrap();
    assert_eq!(back, rec);
    assert_eq!(PlayLog::decode(&entry.log).unwrap(), log);
    let timing = PlayTiming::decode(&entry.timing).unwrap();
    assert_eq!(timing, PlayTiming::from_results(&results));
    assert_eq!(timing.timeline.len(), results.timeline.len());
    // The export line carries it all.
    let line = export_lines(std::slice::from_ref(&entry));
    assert_eq!(line.lines().count(), 1);
    let parsed = PlayEntry::from_json(line.trim_end()).unwrap();
    assert_eq!(parsed.log, entry.log);
    assert_eq!(parsed.timing, entry.timing);
    let v: serde_json::Value = serde_json::from_str(line.trim_end()).unwrap();
    assert_eq!(v["record"]["settings"]["a_field_added_later"][1], 2);
    assert_eq!(v["summary"]["worked"]["tally"]["taps"][0], 8);
}

#[test]
fn a_play_judged_again_comes_to_the_same() {
    let song = song();
    for bias in [0.0, 0.03, -0.06] {
        let (log, results) = play(&song, 0, &itg(), Some(bias));
        let rec = record(&song, 0, &itg(), 1.0, false);
        let (entry, summary) = new_entry("p".into(), &rec, &log, &results).unwrap();
        assert_eq!(
            Some(rework(&entry, &song, &Ask::default()).unwrap().worked),
            summary.worked,
            "bias {bias}"
        );
    }
}

#[test]
fn converted_onigiri_plays_keep_their_own_identity_assist_flag_and_replay() {
    use ddi_chart::formats::danoni::{self, Dos, DosFlags};
    let mut song = danoni::import(&Dos::parse(
        "|musicTitle=Test,Artist|musicUrl=test.ogg|blankFrame=0|difData=5,Hard,3.5|left_data=60|space_data=90|right_data=120|",
        DosFlags::default(),
    )).unwrap().songs.remove(0);
    let original_digest = song.chart_digest(0);
    song.add_chart_versions();
    let mut history = History::default();
    for (index, assisted, taps) in [(0, false, 3), (1, true, 2)] {
        let (log, results) = play(&song, index, &itg(), Some(0.0));
        assert_eq!(results.assist, assisted);
        assert_eq!(results.tally.taps[0], taps);
        let rec = record(&song, index, &itg(), index as f64, false);
        let (entry, summary) = new_entry(format!("p{index}"), &rec, &log, &results).unwrap();
        history.add(entry.id.clone(), summary);
        let watched = Replay::from_entry(&entry).unwrap().results(&song).unwrap();
        assert_eq!(watched.assist, assisted);
        assert_eq!(watched.tally, results.tally);
        assert_eq!(
            rework(&entry, &song, &Ask::default())
                .unwrap()
                .worked
                .assist,
            assisted
        );
    }
    assert_eq!(song.chart_digest(0), original_digest);
    assert_ne!(song.chart_digest(1), original_digest);
    let bests = history.bests();
    assert!(
        bests
            .keys()
            .any(|k| k.digest == original_digest && !k.assist)
    );
    assert!(
        bests
            .keys()
            .any(|k| k.digest == song.chart_digest(1) && k.assist)
    );
}

#[test]
fn conversions_keep_their_sources_rules_and_are_not_assisted() {
    use ddi_chart::formats::danoni::{self, Dos, DosFlags};
    use ddi_chart::simplify::Derivation;
    let pump = ddi_library::scan::parse_simfile(
        "#TITLE:Pump;#OFFSET:0;#BPMS:0=120;#TICKCOUNTS:0=4;
#NOTES:
     pump-single:
     :
     Hard:
     9:
     0,0,0,0,0:
10100
02000
00010
00001
,
00000
03000
00100
10001
;
",
        "sm",
    )
    .unwrap();
    let mut keys = danoni::import(&Dos::parse(
        "|musicTitle=Test,Artist|musicUrl=test.ogg|blankFrame=0|difData=5,Hard,3.5|left_data=60|space_data=90|right_data=120|frzDown_data=150,240|",
        DosFlags::default(),
    )).unwrap().songs.remove(0);
    keys.add_chart_versions();
    // Each chart by its game's rules.
    let settings = crate::state::settings::Settings {
        ruleset: "itg".into(),
        dancing_hand: false,
        ruleset_mode: ddi_engine::rules::presets::RulesetMode::Original,
        ..Default::default()
    };
    for (song, index, derivation, ticked, danoni) in [
        (
            &pump,
            2,
            Derivation::FromPumpSingle { source: 0 },
            true,
            false,
        ),
        (
            &keys,
            2,
            Derivation::FromFiveKeys { source: 0 },
            false,
            true,
        ),
    ] {
        let chart = &song.charts[index];
        assert_eq!(chart.derivation, Some(derivation));
        let rules = settings.ruleset_for(chart).key();
        let built = rules.build(chart);
        assert_eq!(built.judge.hold.is_ticked(), ticked, "{}", chart.layout);
        assert_eq!(built.id == "danoni", danoni, "{}", chart.layout);
        let (log, results) = play(song, index, &rules, Some(0.0));
        assert!(!results.assist);
        assert_eq!(results.tally.taps[1..].iter().sum::<u32>(), 0);
        let rec = record(song, index, &rules, 1.0, false);
        let (entry, summary) = new_entry("p".into(), &rec, &log, &results).unwrap();
        let watched = Replay::from_entry(&entry).unwrap().results(song).unwrap();
        assert_eq!(watched.tally, results.tally);
        assert!(!rework(&entry, song, &Ask::default()).unwrap().worked.assist);
        let mut history = History::default();
        history.add(entry.id.clone(), summary);
        let digest = song.chart_digest(index);
        assert_ne!(digest, song.chart_digest(0));
        assert!(
            history
                .bests()
                .keys()
                .any(|k| k.digest == digest && !k.assist)
        );
        assert!(history.best_of_play(song, index, &settings).is_some());
        let accompanied = crate::state::settings::Settings {
            dancing_hand: true,
            ..settings.clone()
        };
        // The hand plays a copy of its own: the play's best is the same.
        assert!(history.best_of_play(song, index, &accompanied).is_some());
    }
}

#[test]
fn center_free_pump_plays_are_assisted_ticked_and_replayed() {
    // A tap on the center beside each step, and a long hold on up-left.
    let text = "#TITLE:Pump;#OFFSET:0;#BPMS:0=120;#TICKCOUNTS:0=4;
#NOTES:
     pump-single:
     :
     Hard:
     9:
     0,0,0,0,0:
10100
02000
00110
00001
,
00000
03000
00100
10001
;
";
    let song = ddi_library::scan::parse_simfile(text, "sm").unwrap();
    // Without center, and on 5 keys.
    assert_eq!(song.charts.len(), 3);
    // A StepMania preset: its holds follow the chart's game.
    let settings = crate::state::settings::Settings {
        ruleset: "itg".into(),
        ..Default::default()
    };
    let mut history = History::default();
    let mut keys = Vec::new();
    for (index, assisted) in [(0, false), (1, true)] {
        let rules = settings.ruleset_for(&song.charts[index]).key();
        assert!(rules.build(&song.charts[index]).judge.hold.is_ticked());
        let (log, results) = play(&song, index, &rules, Some(0.0));
        assert_eq!(results.assist, assisted);
        // Every step at the top tier and every checkpoint hit.
        let t = &results.tally;
        assert_eq!(t.taps[1..].iter().sum::<u32>(), 0, "{t:?}");
        assert!(t.checkpoint_hit > 0 && t.checkpoint_miss == 0, "{t:?}");
        let rec = record(&song, index, &rules, index as f64, false);
        let (entry, summary) = new_entry(format!("p{index}"), &rec, &log, &results).unwrap();
        history.add(entry.id.clone(), summary);
        let watched = Replay::from_entry(&entry).unwrap().results(&song).unwrap();
        assert_eq!(watched.assist, assisted);
        assert_eq!(watched.tally, results.tally);
        assert_eq!(
            rework(&entry, &song, &Ask::default())
                .unwrap()
                .worked
                .assist,
            assisted
        );
        keys.push((song.chart_digest(index), rules.best_key(), assisted));
    }
    assert_ne!(keys[0].0, keys[1].0);
    let bests = history.bests();
    for (digest, ruleset, assist) in keys {
        assert!(
            bests
                .keys()
                .any(|k| k.digest == digest && k.ruleset == ruleset && k.assist == assist)
        );
    }
    // The ghost's best: the version's own, assisted.
    assert!(history.best_of_play(&song, 1, &settings).is_some());
}

#[test]
fn a_chart_is_found_by_its_content() {
    let song = song();
    let key = |i: usize, index: u32| ChartKey {
        song: "s1".into(),
        digest: song.chart_digest(i),
        index,
    };
    assert_ne!(song.chart_digest(0), song.chart_digest(1));
    assert_eq!(find_chart(&song, &key(1, 1)), Some(1));
    // The chart moved in its song: found where it is now.
    assert_eq!(find_chart(&song, &key(1, 0)), Some(1));
    assert_eq!(find_chart(&song, &key(0, 9)), Some(0));
    // A chart whose notes changed is another chart.
    let mut changed = song.clone();
    changed.charts[1].notes.pop();
    assert_eq!(find_chart(&changed, &key(1, 1)), None);
    let (log, results) = play(&song, 1, &itg(), Some(0.0));
    let (entry, _) = new_entry(
        "p".into(),
        &record(&song, 1, &itg(), 1.0, false),
        &log,
        &results,
    )
    .unwrap();
    assert!(rework(&entry, &changed, &Ask::default()).is_err());
}

pub(crate) fn summary(rules: &RulesetKey, time: f64, score: f64, lamp: Lamp) -> PlaySummary {
    let song = song();
    let (_, results) = play(&song, 0, rules, Some(0.0));
    let mut worked = Worked::from_results(&results);
    worked.score.percent = Some(score);
    worked.score.money = None;
    worked.lamp = lamp;
    worked.failed = lamp == Lamp::Failed;
    PlaySummary {
        version: RECORD_VERSION,
        chart: ChartKey {
            song: "s1".into(),
            digest: song.chart_digest(0),
            index: 0,
        },
        ruleset: rules.clone(),
        time,
        autoplay: false,
        ended: if worked.failed {
            Ending::Failed
        } else {
            Ending::Finished
        },
        worked: Some(worked),
        options: None,
        clock: None,
        rejudged: None,
        rejudge: None,
        origin: None,
    }
}

/// `summary` on devices `audio` and `display`, under audio offset
/// `offset`, with `hits` hits whose deltas average `mean` with spread
/// `sd` (seconds), finished.
fn timed(
    mut s: PlaySummary,
    audio: &str,
    display: &str,
    offset: f64,
    hits: u32,
    mean: f64,
    sd: f64,
) -> PlaySummary {
    s.ended = Ending::Finished;
    s.clock = Some(SummaryClock {
        audio: audio.into(),
        display: display.into(),
        audio_offset: offset,
    });
    let w = s.worked.as_mut().unwrap();
    w.failed = false;
    w.assist = false;
    w.hits = hits;
    w.mean = mean;
    w.stddev = sd;
    s
}

#[test]
fn the_timing_verdict_reads_the_plays_on_the_devices() {
    use timing::{Verdict, timing_verdict};
    let play = |i: f64, mean: f64| {
        timed(
            summary(&itg(), i, 0.9, Lamp::Clear),
            "audio:a",
            "display:d",
            0.0,
            120,
            mean,
            0.012,
        )
    };
    // Nothing yet: inconclusive.
    let mut h = History::default();
    assert!(matches!(
        timing_verdict(&h, "audio:a", "display:d", 0.0),
        Verdict::Inconclusive { plays: 0, .. }
    ));
    // Three plays all 25 ms late, tight: a shift, that late.
    for i in 0..3 {
        h.add(format!("l{i}"), play(i as f64, 0.025));
    }
    match timing_verdict(&h, "audio:a", "display:d", 0.0) {
        Verdict::Shift {
            ms,
            plays: 3,
            hits: 360,
        } => assert!((ms - 25.0).abs() < 0.5, "{ms}"),
        v => panic!("{v:?}"),
    }
    // Other devices: not these plays.
    assert!(matches!(
        timing_verdict(&h, "audio:b", "display:d", 0.0),
        Verdict::Inconclusive { plays: 0, .. }
    ));
    // The same audio output a latency bucket away counts as the same.
    let mut h2 = History::default();
    for i in 0..3 {
        let mut p = play(i as f64, 0.025);
        p.clock.as_mut().unwrap().audio = "audio:CoreAudio:Out:48000:10".into();
        h2.add(format!("l{i}"), p);
    }
    assert!(matches!(
        timing_verdict(&h2, "audio:CoreAudio:Out:48000:15", "display:d", 0.0),
        Verdict::Shift { plays: 3, .. }
    ));
    // Played under another offset: shifted by the difference, so an
    // offset raised by those 25 ms since makes them read as on time.
    let v = timing_verdict(&h, "audio:a", "display:d", 0.025);
    assert!(
        matches!(
            v,
            Verdict::Fine {
                plays: 3,
                hits: 360
            }
        ),
        "{v:?}"
    );
    // Noise around zero over enough hits: fine; too few hits: not yet.
    let mut h = History::default();
    for (i, m) in [0.004, -0.006, 0.002].iter().enumerate() {
        h.add(format!("n{i}"), play(i as f64, *m));
    }
    assert!(matches!(
        timing_verdict(&h, "audio:a", "display:d", 0.0),
        Verdict::Fine {
            plays: 3,
            hits: 360
        }
    ));
    let mut h = History::default();
    h.add("one".into(), play(0.0, 0.002));
    let v = timing_verdict(&h, "audio:a", "display:d", 0.0);
    assert!(
        matches!(
            v,
            Verdict::Inconclusive {
                plays: 1,
                hits: 120
            }
        ),
        "{v:?}"
    );
    // Mixed signs: inconclusive, however far the mean.
    let mut h = History::default();
    for (i, m) in [0.030, -0.030, 0.040].iter().enumerate() {
        h.add(format!("m{i}"), play(i as f64, *m));
    }
    assert!(matches!(
        timing_verdict(&h, "audio:a", "display:d", 0.0),
        Verdict::Inconclusive { plays: 3, .. }
    ));
    // A wide spread: inconclusive even with the same sign.
    let mut h = History::default();
    for i in 0..3 {
        let mut p = play(i as f64, 0.016);
        p.worked.as_mut().unwrap().stddev = 0.2;
        h.add(format!("w{i}"), p);
    }
    assert!(matches!(
        timing_verdict(&h, "audio:a", "display:d", 0.0),
        Verdict::Inconclusive { plays: 3, .. }
    ));
    // Autoplays, quits, fails, assisted and short plays are left out;
    // only the last WINDOW plays count.
    let mut h = History::default();
    let mut auto = play(0.0, 0.025);
    auto.autoplay = true;
    h.add("auto".into(), auto);
    let mut quit = play(1.0, 0.025);
    quit.ended = Ending::Quit;
    h.add("quit".into(), quit);
    let mut failed = play(2.0, 0.025);
    failed.ended = Ending::Failed;
    h.add("failed".into(), failed);
    let mut assisted = play(3.0, 0.025);
    assisted.worked.as_mut().unwrap().assist = true;
    h.add("assisted".into(), assisted);
    let mut short = play(4.0, 0.025);
    short.worked.as_mut().unwrap().hits = 20;
    h.add("short".into(), short);
    assert!(matches!(
        timing_verdict(&h, "audio:a", "display:d", 0.0),
        Verdict::Inconclusive { plays: 0, .. }
    ));
    for i in 0..timing::WINDOW {
        h.add(format!("old{i}"), play(10.0 + i as f64, 0.030));
    }
    for i in 0..timing::WINDOW {
        h.add(format!("new{i}"), play(100.0 + i as f64, 0.003));
    }
    assert!(matches!(
        timing_verdict(&h, "audio:a", "display:d", 0.0),
        Verdict::Fine { plays: 10, .. }
    ));
}

/// A play under the player's fail type and levels is judged again under
/// them; its best is kept with the plays of any fail type and life level,
/// apart from those of another judge level.
#[test]
fn stepmania_options_are_kept_with_the_play() {
    use ddi_engine::rules::{FailType, StepManiaOptions};
    let song = song();
    let with = |fail, life, judge| {
        presets::itg()
            .with_stepmania(&StepManiaOptions {
                fail,
                life,
                judge,
                ..Default::default()
            })
            .key()
    };
    let strict = with(FailType::Off, 7, 8);
    // 15 ms late: a Fantastic at judge 4, an Excellent at judge 8.
    let (log, results) = play(&song, 0, &strict, Some(0.015));
    assert_eq!(results.tally.taps[0], 0, "{:?}", results.tally);
    let rec = record(&song, 0, &strict, 1.0, false);
    let (entry, summary) = new_entry("p".into(), &rec, &log, &results).unwrap();
    assert_eq!(summary.ruleset.stepmania.judge, 8);
    assert_eq!(
        Some(rework(&entry, &song, &Ask::default()).unwrap().worked),
        summary.worked
    );
    let (_, plain) = play(&song, 0, &itg(), Some(0.015));
    assert_eq!(plain.tally.taps[0], 8);

    let mut h = History::default();
    h.add("1".into(), summary.clone());
    h.add(
        "2".into(),
        PlaySummary {
            ruleset: with(FailType::Immediate, 2, 8),
            time: 2.0,
            ..summary
        },
    );
    let digest = song.chart_digest(0);
    assert_eq!(
        h.best(digest, &with(FailType::EndOfSong, 4, 8), false)
            .unwrap()
            .plays,
        2
    );
    assert!(h.best(digest, &itg(), false).is_none());
}

#[test]
fn bests_take_the_best_score_and_lamp_and_leave_autoplay_out() {
    let mut h = History::default();
    h.add("1".into(), summary(&itg(), 1.0, 0.90, Lamp::FullCombo));
    h.add("2".into(), summary(&itg(), 2.0, 0.95, Lamp::Clear));
    h.add("3".into(), summary(&itg(), 3.0, 0.40, Lamp::Failed));
    let mut auto = summary(&itg(), 4.0, 1.0, Lamp::MarvelousFullCombo);
    auto.autoplay = true;
    h.add("4".into(), auto);
    let mut assist = summary(&itg(), 5.0, 0.99, Lamp::PerfectFullCombo);
    assist.worked.as_mut().unwrap().assist = true;
    h.add("5".into(), assist);
    // Another ruleset is another best.
    let sm5 = presets::sm5().key();
    h.add("6".into(), summary(&sm5, 6.0, 0.5, Lamp::Clear));

    let digest = h.get("1").unwrap().chart.digest;
    let b = h.best(digest, &itg(), false).unwrap();
    assert_eq!(b.score.percent, Some(0.95));
    assert_eq!(b.score_play, "2");
    assert_eq!(b.lamp, Lamp::FullCombo);
    assert_eq!(b.lamp_play, "1");
    // The failed play counts (StepMania keeps it); autoplay never does.
    assert_eq!(b.plays, 3);
    assert_eq!(b.last_played, 3.0);
    assert!(!b.pending);
    let a = h.best(digest, &itg(), true).unwrap();
    assert_eq!((a.plays, a.lamp), (1, Lamp::PerfectFullCombo));
    assert_eq!(h.best(digest, &sm5, false).unwrap().plays, 1);
    assert_eq!(h.bests_of_charts(&[digest]).len(), 3);
    assert!(h.bests_of_charts(&[song().chart_digest(1)]).is_empty());
    assert_eq!(h.last().unwrap().0, "6");
    // The same chart played under another song id (a pack imported
    // again from another folder): the same best.
    let mut moved = summary(&itg(), 7.0, 0.97, Lamp::Clear);
    moved.chart.song = "u-elsewhere".into();
    h.add("7".into(), moved);
    let b = h.best(digest, &itg(), false).unwrap();
    assert_eq!((b.plays, b.score_play.as_str()), (4, "7"));
}

#[test]
fn stale_plays_are_marked_and_worked_out_again() {
    let song = Rc::new(song());
    let store = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store.clone());
    let (loaded, done) = answered();
    plays.load(done);
    assert!(matches!(loaded.borrow().as_ref(), Some(Ok(()))));
    for (i, bias) in [0.0, 0.05].into_iter().enumerate() {
        let (log, results) = play(&song, 0, &itg(), Some(bias));
        let rec = record(&song, 0, &itg(), i as f64, false);
        plays
            .record(play_id(i as f64, 0), &rec, &log, &results, |r| r.unwrap())
            .unwrap();
    }
    let fresh = plays
        .history()
        .get(&play_id(0.0, 0))
        .unwrap()
        .worked
        .clone();
    // An older judge's summaries, as a store would have them.
    let old = |id: &str| {
        let mut s = plays.history().get(id).unwrap().clone();
        let w = s.worked.as_mut().unwrap();
        w.judge_version = 0;
        w.score.percent = Some(0.01);
        s
    };
    let olds: Vec<(String, String)> = [play_id(0.0, 0), play_id(1.0, 0)]
        .iter()
        .map(|id| (id.clone(), serde_json::to_string(&old(id)).unwrap()))
        .collect();
    store.replace_summaries(olds, Box::new(|r| r.unwrap()));
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    assert_eq!(plays.history().len(), 2);
    assert_eq!(plays.stale_songs(), vec!["s1".to_string()]);
    let digest = plays.history().get(&play_id(0.0, 0)).unwrap().chart.digest;
    let b = plays.history().best(digest, &itg(), false).unwrap();
    assert!(b.pending);
    assert_eq!(b.score.percent, Some(0.01));
    // A few at a time.
    let (n, done) = answered();
    plays.rework_song("s1", song.clone(), 1, done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 1);
    let (n, done) = answered();
    plays.rework_song("s1", song.clone(), 5, done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 1);
    assert!(plays.stale_songs().is_empty());
    assert_eq!(plays.history().get(&play_id(0.0, 0)).unwrap().worked, fresh);
    assert!(!plays.history().best(digest, &itg(), false).unwrap().pending);
    // Written to the store: a new start reads the new summaries.
    let again = Plays::new(store.clone());
    again.load(|r| r.unwrap());
    assert_eq!(again.history().get(&play_id(0.0, 0)).unwrap().worked, fresh);
    // The raw record was not touched.
    let (entries, done) = answered();
    store.records(vec![play_id(0.0, 0)], Box::new(done));
    let e = entries.borrow_mut().take().unwrap().unwrap().remove(0);
    assert_eq!(
        serde_json::from_str::<PlayRecord>(&e.record).unwrap().time,
        0.0
    );
}

#[test]
fn plays_of_a_changed_chart_stay_unmatched() {
    let song = song();
    let store = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store.clone());
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    plays
        .record(
            "a".into(),
            &record(&song, 0, &itg(), 1.0, false),
            &log,
            &results,
            |_| {},
        )
        .unwrap();
    let mut s = plays.history().get("a").unwrap().clone();
    s.worked.as_mut().unwrap().judge_version = 0;
    store.replace_summaries(
        vec![("a".into(), serde_json::to_string(&s).unwrap())],
        Box::new(|_| {}),
    );
    let plays = Plays::new(store);
    plays.load(|r| r.unwrap());
    let mut changed = song.clone();
    changed.charts[0].notes.pop();
    let (n, done) = answered();
    plays.rework_song("s1", Rc::new(changed), 5, done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 0);
    // Kept, still stale, not tried again this session.
    assert!(plays.history().get("a").unwrap().is_stale());
    assert!(plays.stale_songs().is_empty());
}

#[test]
fn unreadable_summaries_are_kept_apart() {
    let good = serde_json::to_string(&summary(&itg(), 1.0, 0.5, Lamp::Clear)).unwrap();
    let h = History::from_summaries(vec![
        ("a".into(), Some(good)),
        ("b".into(), Some("{\"version\":99}".into())),
        ("c".into(), None),
    ]);
    assert_eq!(h.len(), 1);
    assert_eq!(h.unreadable(), ["b".to_string(), "c".to_string()]);
    assert_eq!(
        h.ids(),
        vec!["a".to_string(), "b".to_string(), "c".to_string()]
    );
}

#[test]
fn plays_are_removed_by_chart_by_songs_or_all() {
    let song = song();
    let store = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store.clone());
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    let (log1, results1) = play(&song, 1, &itg(), Some(0.0));
    for (id, songid, index) in [("a", "s1", 0), ("b", "s1", 1), ("c", "s2", 0)] {
        let mut rec = record(&song, index, &itg(), 1.0, false);
        rec.chart.song = songid.into();
        let (l, r) = if index == 0 {
            (&log, &results)
        } else {
            (&log1, &results1)
        };
        plays.record(id.into(), &rec, l, r, |r| r.unwrap()).unwrap();
    }
    plays.remove_chart(song.chart_digest(1), |r| r.unwrap());
    assert_eq!(plays.history().ids(), vec!["a".to_string(), "c".into()]);
    plays.remove_songs(&["s2".into()], |r| r.unwrap());
    assert_eq!(plays.history().ids(), vec!["a".to_string()]);
    assert_eq!(store.len(), 1);
    let text = Rc::new(RefCell::new(String::new()));
    let t = text.clone();
    let (n, done) = answered();
    plays.export(8, move |chunk| t.borrow_mut().push_str(&chunk), done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 1);
    assert_eq!(text.borrow().lines().count(), 1);
    plays.remove_all(|r| r.unwrap());
    assert!(plays.history().is_empty());
    assert!(store.is_empty());
}

#[test]
fn a_play_recorded_before_the_summaries_load_is_kept() {
    let song = song();
    let store = Rc::new(MemoryPlayStore::default());
    let first = Plays::new(store.clone());
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    first
        .record(
            "a".into(),
            &record(&song, 0, &itg(), 1.0, false),
            &log,
            &results,
            |_| {},
        )
        .unwrap();
    let plays = Plays::new(store);
    plays
        .record(
            "b".into(),
            &record(&song, 0, &itg(), 2.0, true),
            &log,
            &results,
            |_| {},
        )
        .unwrap();
    plays.load(|r| r.unwrap());
    assert_eq!(plays.history().ids(), vec!["a".to_string(), "b".into()]);
    // b was autoplay: kept, not counted.
    let digest = plays.history().get("a").unwrap().chart.digest;
    assert_eq!(
        plays.history().best(digest, &itg(), false).unwrap().plays,
        1
    );
}

/// Version 1 of the formats as first written (chart 1 of [`SM`], 10 ms
/// late): the reader keeps reading it.
#[test]
fn version_1_entries_keep_reading() {
    const SUMMARY: &str = r#"{"version":1,"chart":{"song":"s1","digest":"e48a15db1323fdff0ee79b944c3da2d3","index":1},"ruleset":{"id":"itg","holds":"Dance","danoni":null},"time":1.0,"autoplay":false,"ended":"finished","worked":{"judge_version":1,"score":{"money":null,"percent":1.0,"grade_percent":null,"ex":12,"max_ex":12},"grade":"★★★★","lamp":"marvelous-full-combo","full_combo":"MarvelousFC","assist":false,"failed":false,"tally":{"taps":[4,0,0,0,0,0],"held":0,"let_go":0,"mine_hit":0,"boo":0,"checkpoint_hit":0,"checkpoint_miss":0},"max_combo":4,"fast":0,"slow":4,"hits":4,"mean":0.009999999999999896,"stddev":0.0}}"#;
    const RECORD: &str = r#"{"version":1,"chart":{"song":"s1","digest":"e48a15db1323fdff0ee79b944c3da2d3","index":1},"ruleset":{"id":"itg","holds":"Dance","danoni":null},"options":{"scroll":{"speed":{"XMod":1.0},"reverse":false,"scroll_action":"Normal"},"transform":{"turn":"Off","cut":"Off","no_jumps":false,"no_holds":false},"appearance":"Visible","seed":0,"clock":{"audio_offset":0.0,"visual_offset":0.0,"rate":1.0},"visible_range":12.0,"receptor_snap":true},"song_offset":0.0,"setup":{"clock":{"audio_offset":0.0,"audio_source":"default","visual_offset":0.0,"visual_source":"default","audio":null,"display":null,"output_latency":0.0,"sample_rate":0.0,"refresh_hz":0.0,"latency_min":0.0,"latency_max":0.0},"drawn":{"noteskin":null,"note_colors":"","chart_colors":false,"field_filter":0.0,"bg_brightness":0.0,"background_frame":"","video":"","show_deltas":false,"graphics":""},"inputs":[{"kind":"keyboard"}]},"settings":{"a_field_added_later":[1,2],"speed":2.0},"ended":"finished","autoplay":null,"time":1.0,"app_version":"0.1.0"}"#;
    const LOG: &str = "AQAAAAAAAAAACJCIJ4Cw6gGT8Nccg7DqAZHw1xyBsOoBkvDXHIKw6gE=";
    const TIMING: &str = "AQSU3J7CBwAAoJwByMLrNQMAoJwB0vD6BwEAoJwBgICABAIAoJwBBQCAgIDwB5TcnsIHlLEQyMLrNZSxENLw+geUsRCAgIAElLEQ";
    use ddi_platform::history::base64_decode;
    let summary: PlaySummary = serde_json::from_str(SUMMARY).unwrap();
    assert_eq!(summary.worked.unwrap().lamp, Lamp::MarvelousFullCombo);
    let record: PlayRecord = serde_json::from_str(RECORD).unwrap();
    assert_eq!(record.setup.inputs, [InputDevice::Keyboard]);
    let entry = PlayEntry {
        id: "x".into(),
        summary: Some(SUMMARY.into()),
        record: RECORD.into(),
        log: base64_decode(LOG).unwrap(),
        timing: base64_decode(TIMING).unwrap(),
    };
    assert_eq!(PlayLog::decode(&entry.log).unwrap().inputs.len(), 8);
    assert_eq!(PlayTiming::decode(&entry.timing).unwrap().timeline.len(), 4);
    // The chart is found by its digest, and judged again.
    let song = song();
    assert_eq!(find_chart(&song, &record.chart), Some(1));
    let again = rework(&entry, &song, &Ask::default()).unwrap().worked;
    assert_eq!(again.tally.taps.iter().sum::<u32>(), 4);
}

/// Summaries that do not read are rebuilt: a `worked` of a later format
/// (or damaged) is worked out again; a summary lost or broken is rebuilt
/// from the record; a play whose record does not read either stays listed
/// and is removed with the rest.
#[test]
fn summaries_that_do_not_read_are_rebuilt() {
    let song = Rc::new(song());
    let store = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store.clone());
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    for (i, id) in ["a", "b", "c", "d"].into_iter().enumerate() {
        plays
            .record(
                id.into(),
                &record(&song, 0, &itg(), i as f64, false),
                &log,
                &results,
                |r| r.unwrap(),
            )
            .unwrap();
    }
    let fresh = plays.history().get("a").unwrap().worked.clone();
    let (entries, done) = answered();
    store.records(
        vec!["a".into(), "b".into(), "c".into(), "d".into()],
        Box::new(done),
    );
    let mut entries = entries.borrow_mut().take().unwrap().unwrap();
    // a: `worked` of a later format; b: no summary; c: a broken summary;
    // d: neither summary nor record read.
    let mut v: serde_json::Value =
        serde_json::from_str(entries[0].summary.as_ref().unwrap()).unwrap();
    v["worked"]["lamp"] = "a-lamp-from-the-future".into();
    entries[0].summary = Some(v.to_string());
    entries[1].summary = None;
    entries[2].summary = Some("{broken".into());
    entries[3].summary = Some("42".into());
    entries[3].record = "{broken".into();
    for e in entries {
        store.put(e);
    }
    let plays = Plays::new(store.clone());
    let (loaded, done) = answered();
    plays.load(done);
    assert!(matches!(loaded.borrow().as_ref(), Some(Ok(()))));
    {
        let h = plays.history();
        assert_eq!(h.len(), 3);
        assert_eq!(h.unreadable(), ["d".to_string()]);
        assert_eq!(h.stale_count(), 3);
        assert!(h.get("a").unwrap().worked.is_none());
        assert_eq!(h.get("b").unwrap().time, 1.0);
        // The bests wait for them.
        assert!(h.best(song.chart_digest(0), &itg(), false).is_none());
    }
    let (n, done) = answered();
    plays.rework_song("s1", song.clone(), 10, done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 3);
    for id in ["a", "b", "c"] {
        assert_eq!(plays.history().get(id).unwrap().worked, fresh, "{id}");
    }
    assert_eq!(
        plays
            .history()
            .best(song.chart_digest(0), &itg(), false)
            .unwrap()
            .plays,
        3
    );
    // Kept in the store: the next start reads them as they are now.
    let again = Plays::new(store.clone());
    again.load(|r| r.unwrap());
    assert_eq!(again.history().stale_count(), 0);
    // The export keeps what does not read, as text.
    let text = Rc::new(RefCell::new(String::new()));
    let t = text.clone();
    again.export(
        2,
        move |c| t.borrow_mut().push_str(&c),
        |r| assert_eq!(r.unwrap(), 4),
    );
    let d: serde_json::Value = serde_json::from_str(text.borrow().lines().nth(3).unwrap()).unwrap();
    assert_eq!(d["record"], "{broken");
    again.remove_all(|r| r.unwrap());
    assert!(again.history().is_empty());
    assert!(store.is_empty());
}

/// A play the store could not keep is not kept in memory either, and the
/// shell hears why.
#[test]
fn a_play_that_could_not_be_written_is_rolled_back() {
    let song = song();
    let store = Rc::new(MemoryPlayStore::default());
    store.failing.set(true);
    let plays = Plays::new(store.clone());
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    let (r, done) = answered();
    plays
        .record(
            "a".into(),
            &record(&song, 0, &itg(), 1.0, false),
            &log,
            &results,
            done,
        )
        .unwrap();
    assert_eq!(
        r.borrow_mut().take().unwrap(),
        Err("the store is full".into())
    );
    assert!(plays.history().is_empty());
}

/// Plays of `(song id, chart)` in `store`, kept with an older judge's
/// summaries (as a store has them after `JUDGE_VERSION` was raised).
fn stale_plays(store: &Rc<MemoryPlayStore>, song: &Song, of: &[(&str, usize)]) {
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    for (i, (id, chart)) in of.iter().enumerate() {
        let (log, results) = play(song, *chart, &itg(), Some(0.0));
        let mut rec = record(song, *chart, &itg(), i as f64, false);
        rec.chart.song = id.to_string();
        plays
            .record(play_id(i as f64, 0), &rec, &log, &results, |r| r.unwrap())
            .unwrap();
    }
    let olds = plays
        .history()
        .iter()
        .map(|(id, s)| {
            let mut s = s.clone();
            s.worked.as_mut().unwrap().judge_version = 0;
            (id.clone(), serde_json::to_string(&s).unwrap())
        })
        .collect();
    store.replace_summaries(olds, Box::new(|r| r.unwrap()));
}

/// What the shells run (`Reworker`): nothing before the summaries are in
/// or during a play; the song whose chart is at hand first, a batch a
/// step at the focus's pace; then the background pass, a song at a time
/// in order, its chart read once for its batches; a song whose chart
/// cannot be read left for the session (until the library changes); done
/// when nothing is left.
#[test]
fn the_reworker_takes_the_focused_song_first_then_the_rest_in_batches() {
    let song = Rc::new(song());
    let store = Rc::new(MemoryPlayStore::default());
    let mut of = vec![("s2", 0), ("gone", 1)];
    of.extend(std::iter::repeat_n(("s1", 0), REWORK_BATCH + 1));
    stale_plays(&store, &song, &of);
    let plays = Plays::new(store.clone());
    let mut r: Reworker<Rc<Song>> = Reworker::default();
    // The summaries not in yet.
    assert!(matches!(r.step(&plays), ReworkStep::Wait));
    plays.load(|r| r.unwrap());
    assert_eq!(plays.history().stale_count(), of.len());
    let rework = |id: &str, chart: Rc<Song>| {
        let (n, done) = answered();
        plays.rework_song(id, chart, REWORK_BATCH, done);
        n.take().unwrap().unwrap()
    };
    // Never during a play.
    assert_eq!(r.set_playing(true), None);
    assert!(matches!(r.step(&plays), ReworkStep::Wait));
    assert_eq!(r.set_playing(false), Some(FOCUS_STEP_MS));
    // A song's chart at hand: its plays first (a chart with none is not
    // taken).
    assert_eq!(r.chart_loaded(&plays, "other", || unreachable!()), None);
    assert_eq!(r.chart_loaded(&plays, "s2", || song.clone()), Some(0));
    let ReworkStep::Rework {
        song: id,
        chart,
        next_ms,
    } = r.step(&plays)
    else {
        panic!("the focused song first");
    };
    assert_eq!((id.as_str(), next_ms), ("s2", FOCUS_STEP_MS));
    // One step at a time.
    assert!(matches!(r.step(&plays), ReworkStep::Wait));
    assert_eq!(rework(&id, chart), 1);
    r.worked();
    // The background pass: songs in order, the chart read first, looked
    // for by content where the song is gone.
    let ReworkStep::Read { song: id, digests } = r.step(&plays) else {
        panic!("a chart to read");
    };
    assert_eq!((id.as_str(), digests), ("gone", vec![song.chart_digest(1)]));
    assert_eq!(r.read(id, Err::<Rc<Song>, _>("no such song")), PASS_STEP_MS);
    let ReworkStep::Read { song: id, .. } = r.step(&plays) else {
        panic!("the next song's chart");
    };
    assert_eq!(id, "s1");
    assert_eq!(r.read::<()>(id, Ok(song.clone())), 0);
    // Its chart read once for its batches.
    let ReworkStep::Rework {
        song: id,
        chart,
        next_ms,
    } = r.step(&plays)
    else {
        panic!("a batch");
    };
    assert_eq!((id.as_str(), next_ms), ("s1", PASS_STEP_MS));
    assert_eq!(rework(&id, chart), REWORK_BATCH);
    r.worked();
    let ReworkStep::Rework {
        song: id, chart, ..
    } = r.step(&plays)
    else {
        panic!("the rest of the song");
    };
    // As a shell judging elsewhere runs it: the batch, judged, set.
    let ids = plays.stale_batch(&id, REWORK_BATCH);
    assert_eq!(ids.len(), 1);
    let (entries, done) = answered();
    store.records(ids.clone(), Box::new(done));
    let entries = entries.borrow_mut().take().unwrap().unwrap();
    let changes = plays.set_worked(rework_entries(&ids, &entries, &chart, &plays.asks(&ids)));
    assert_eq!(changes.len(), 1);
    store.replace_summaries(changes, Box::new(|r| r.unwrap()));
    r.worked();
    // Done; the song that could not be read is left, pending.
    assert!(matches!(r.step(&plays), ReworkStep::Done));
    assert_eq!(plays.history().stale_count(), 1);
    let h = plays.history();
    assert!(!h.best(song.chart_digest(0), &itg(), false).unwrap().pending);
    assert!(h.best(song.chart_digest(1), &itg(), false).unwrap().pending);
    drop(h);
    // Written back: a new start finds only that one stale.
    let again = Plays::new(store.clone());
    again.load(|r| r.unwrap());
    assert_eq!(again.stale_songs(), vec!["gone".to_string()]);
    // The library changed: it is looked for again.
    r.retry_skipped();
    assert!(matches!(r.step(&plays), ReworkStep::Read { song, .. } if song == "gone"));
}

/// A kept play of chart 0, pressed `bias` late, as its entry.
fn kept_entry(bias: f64) -> (Song, PlayEntry, Results) {
    let song = song();
    let (log, results) = play(&song, 0, &itg(), Some(bias));
    let rec = record(&song, 0, &itg(), 5_000.0, false);
    let (entry, _) = new_entry(play_id(5_000.0, 3), &rec, &log, &results).unwrap();
    (song, entry, results)
}

#[test]
fn a_replay_reads_back_and_judges_to_the_play() {
    let (song, entry, results) = kept_entry(0.02);
    let r = Replay::from_entry(&entry).unwrap();
    assert_eq!(r.chart(&song), Ok(0));
    let again = r.results(&song).unwrap();
    assert_eq!(again, results);
    let check = r.check(&again, &again);
    assert!(check.matches && check.with_record, "{check:?}");
    assert!(check.notes().is_empty());
    // A watched replay that judged otherwise is said so.
    let mut other = again.clone();
    other.tally.taps[0] -= 1;
    other.tally.taps[1] += 1;
    let check = r.check(&other, &again);
    assert!(!check.matches);
    ddi_l10n::set_language("en");
    let notes = check.notes();
    assert!(
        notes
            .first()
            .is_some_and(|n| n.starts_with("This replay judged differently")),
        "{notes:?}"
    );
    // Its rows: the chart's plays, newest first.
    let mut h = History::default();
    let summary: PlaySummary = serde_json::from_str(entry.summary.as_deref().unwrap()).unwrap();
    h.add(entry.id.clone(), summary.clone());
    let mut older = summary;
    older.time = 1_000.0;
    h.add(play_id(1_000.0, 1), older);
    let rows = play_rows(&h, song.chart_digest(0), Some(&entry.id), false, &|_| 120);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, entry.id);
    assert!(rows[0].best && !rows[1].best);
    assert_eq!(rows[0].when, "1970-01-01 02:00");
    assert_eq!(rows[0].mods, "×1");
    assert_eq!(rows[0].ruleset, "ITG");
    assert!(play_rows(&h, song.chart_digest(1), None, false, &|_| 0).is_empty());
}

/// A chart's plays list says a quit's QUIT once, in its grade's place
/// (its lamp says the same and is left out), as the play history's list
/// does; a failed play's says F and FAILED, a full combo its lamp.
#[test]
fn a_chart_plays_list_says_quit_once() {
    let (song, entry, _) = kept_entry(0.0);
    let summary: PlaySummary = serde_json::from_str(entry.summary.as_deref().unwrap()).unwrap();
    let as_ended = |time: f64, ended: Ending, grade: &str, lamp: Lamp| {
        let mut s = summary.clone();
        s.time = time;
        s.ended = ended;
        let w = s.worked.as_mut().unwrap();
        w.grade = grade.into();
        w.lamp = lamp;
        s
    };
    let mut h = History::default();
    h.add(
        play_id(1_000.0, 1),
        as_ended(1_000.0, Ending::Quit, "QUIT", Lamp::Quit),
    );
    h.add(
        play_id(2_000.0, 1),
        as_ended(2_000.0, Ending::Failed, "F", Lamp::Failed),
    );
    h.add(
        play_id(3_000.0, 1),
        as_ended(3_000.0, Ending::Finished, "AA", Lamp::FullCombo),
    );
    let rows: Vec<(String, String, String)> =
        play_rows(&h, song.chart_digest(0), None, false, &|_| 0)
            .into_iter()
            .map(|r| (r.grade, r.lamp, r.lamp_text))
            .collect();
    let row = |g: &str, l: &str, t: &str| (g.to_string(), l.to_string(), t.to_string());
    assert_eq!(
        rows,
        [
            row("AA", "FullCombo", "FC"),
            row("F", "Failed", "FAILED"),
            row("QUIT", "Quit", ""),
        ]
    );
}

#[test]
fn replays_are_refused_when_they_would_be_wrong() {
    let (song, entry, _) = kept_entry(0.0);
    // A record of a later format.
    let mut later = entry.clone();
    let mut v: serde_json::Value = serde_json::from_str(&later.record).unwrap();
    v["version"] = (RECORD_VERSION + 1).into();
    later.record = v.to_string();
    assert!(
        Replay::from_entry(&later)
            .unwrap_err()
            .to_string()
            .contains("newer version")
    );
    // Judged by a later judge.
    let mut v: serde_json::Value = serde_json::from_str(&entry.record).unwrap();
    v["judge_version"] = (JUDGE_VERSION + 1).into();
    let mut newer = entry.clone();
    newer.record = v.to_string();
    assert!(
        Replay::from_entry(&newer)
            .unwrap_err()
            .to_string()
            .contains("judged by a newer")
    );
    // A log that does not read.
    let mut garbled = entry.clone();
    garbled.log.truncate(garbled.log.len() - 1);
    assert!(
        Replay::from_entry(&garbled)
            .unwrap_err()
            .to_string()
            .contains("presses")
    );
    let mut garbled = entry.clone();
    garbled.record = "{".into();
    assert!(Replay::from_entry(&garbled).is_err());
    // Records kept before the judge was written down were judged by the
    // first.
    let mut v: serde_json::Value = serde_json::from_str(&entry.record).unwrap();
    v.as_object_mut().unwrap().remove("judge_version");
    let mut old = entry.clone();
    old.record = v.to_string();
    assert_eq!(Replay::from_entry(&old).unwrap().record.judge_version, 1);
    // The chart changed: no chart with its content.
    let r = Replay::from_entry(&entry).unwrap();
    let changed = parse_simfile(
        &SM.replace("1000\n0100\n0010\n0001\n;", "1000\n0100\n0010\n0010\n;"),
        "sm",
    )
    .unwrap();
    assert!(
        r.chart(&changed)
            .unwrap_err()
            .to_string()
            .contains("changed since the play")
    );
    assert!(r.results(&changed).is_err());
    // Moved in its song: found by content.
    let mut moved = song.clone();
    moved.charts.swap(0, 1);
    assert_eq!(r.chart(&moved), Ok(1));
    // Timing that does not read: played, compared with the log only.
    let mut no_timing = entry.clone();
    no_timing.timing.clear();
    let r = Replay::from_entry(&no_timing).unwrap();
    assert!(r.timing.is_none());
    let again = r.results(&song).unwrap();
    assert!(r.check(&again, &again).matches);
}

#[test]
fn a_replay_is_drawn_as_played_on_this_devices_settings() {
    use crate::state::settings::{OffsetProfile, Settings};
    use ddi_platform::{DeviceFingerprint, DeviceProfile};
    let (_, entry, _) = kept_entry(0.0);
    let mut r = Replay::from_entry(&entry).unwrap();
    // As it was kept: a skin, reverse, mirror, a speed; offsets of the
    // devices it was played on.
    r.record.settings = serde_json::json!({
        "noteskin": "dance/metal",
        "bg_brightness": 0.7,
        "volume": 0.9,
        "speed": 3.0,
    });
    r.record.options.scroll.reverse = true;
    r.record.options.transform.turn = ddi_engine::Turn::Mirror;
    r.record.options.scroll.speed = ddi_engine::SpeedMod::XMod(2.5);
    r.record.setup.clock.audio = Some(Device {
        id: "audio:a".into(),
        label: String::new(),
    });
    r.record.setup.clock.display = Some(Device {
        id: "display:a".into(),
        label: String::new(),
    });
    r.record.setup.clock.audio_offset = 0.031;
    r.record.setup.clock.visual_offset = -0.012;
    let mut here = Settings {
        volume: 0.2,
        noteskin: None,
        ..Settings::default()
    };
    here.audio_profiles.push(OffsetProfile {
        id: "audio:b".into(),
        label: String::new(),
        facts: None,
        offset: 0.05,
        calibrated: true,
        asked: None,
        last_seen: 0.0,
    });
    here.sound_output = Some(crate::state::settings::SoundOutput {
        id: "test:one".into(),
        name: "Output One".into(),
    });
    let s = r.settings(&here);
    assert_eq!(s.noteskin.as_deref(), Some("dance/metal"));
    assert_eq!(s.bg_brightness, 0.7);
    assert!(s.reverse);
    assert_eq!(s.speed, 2.5);
    assert_eq!(s.transform.turn, ddi_engine::Turn::Mirror);
    // This device's volume and profiles.
    assert_eq!(s.volume, 0.2);
    assert_eq!(s.audio_profiles, here.audio_profiles);
    assert_eq!(s.sound_output, here.sound_output);
    assert_eq!(r.skin(&s, "dance-single").as_deref(), Some("dance/metal"));
    // The offsets: the record's on its devices, this device's elsewhere.
    let device = |a: &str, d: &str| DeviceProfile {
        audio: DeviceFingerprint::new(a, ""),
        display: DeviceFingerprint::new(d, ""),
    };
    let mine = ddi_engine::ClockOptions {
        audio_offset: 0.05,
        visual_offset: 0.0,
        rate: 1.0,
    };
    let same = r.replaying(Some(&device("audio:a", "display:a")), mine);
    assert_eq!(same.options.clock.audio_offset, 0.031);
    assert_eq!(same.options.clock.visual_offset, -0.012);
    assert!(same.options.scroll.reverse);
    let other = r.replaying(Some(&device("audio:b", "display:a")), mine);
    assert_eq!(other.options.clock, mine);
    assert_eq!(other.log, r.log);
}

/// Review 5, M3: a replay ends where its play did, by the play's own
/// "Song ending" as its settings' snapshot kept it, whatever the
/// viewer's: kept "When the music ends", replayed by a viewer whose
/// play ends after the last note, and the reverse (a fade too). A record
/// whose snapshot does not read (or one older than the setting) ends
/// as plays did before it: after the last note, no fade.
#[test]
fn a_replay_ends_where_its_play_did_whatever_the_viewers_song_ending() {
    use crate::state::settings::{Settings, SongEnding};
    let (_, entry, _) = kept_entry(0.0);
    let mut r = Replay::from_entry(&entry).unwrap();
    r.record.settings = serde_json::json!({ "song_ending": "MusicEnds" });
    let s = r.settings(&Settings::default());
    assert_eq!(s.song_ending, SongEnding::MusicEnds);
    r.record.settings = serde_json::json!({ "song_end_fade": 3.0 });
    let viewer = Settings {
        song_ending: SongEnding::MusicEnds,
        song_end_fade: 5.0,
        ..Settings::default()
    };
    let s = r.settings(&viewer);
    assert_eq!(
        (s.song_ending, s.song_end_fade),
        (SongEnding::AfterLastNote, 3.0)
    );
    // Kept before the setting: as plays ended then.
    r.record.settings = serde_json::json!({ "speed": 2.0 });
    let s = r.settings(&viewer);
    assert_eq!(
        (s.song_ending, s.song_end_fade),
        (SongEnding::AfterLastNote, 0.0)
    );
    r.record.settings = serde_json::json!({ "speed": "fast" });
    let s = r.settings(&viewer);
    assert_eq!(
        (s.song_ending, s.song_end_fade),
        (SongEnding::AfterLastNote, 0.0)
    );
}

#[test]
fn an_unreadable_snapshot_falls_back_to_how_the_play_was_drawn() {
    use crate::state::settings::Settings;
    let (_, entry, results) = kept_entry(0.0);
    let mut r = Replay::from_entry(&entry).unwrap();
    // A field of the wrong shape: the snapshot does not read.
    r.record.settings = serde_json::json!({ "speed": "fast", "noteskin": 7 });
    r.record.setup.drawn = DrawSetup {
        noteskin: Some("dance/metal".into()),
        note_colors: "Rainbow".into(),
        bg_brightness: 0.25,
        field_filter: 0.6,
        show_deltas: true,
        ..DrawSetup::default()
    };
    let here = Settings {
        noteskin: Some("dance/other".into()),
        bg_brightness: 0.9,
        ..Settings::default()
    };
    let s = r.settings(&here);
    assert_eq!(s.noteskin.as_deref(), Some("dance/metal"));
    assert_eq!(s.bg_brightness, 0.25);
    assert!(s.show_deltas);
    assert_eq!(
        serde_json::to_value(s.note_colors()).unwrap(),
        serde_json::json!("Vivid")
    );
    // The drawn skin's parameters, and Dito's (older records kept only
    // the colors, as settings of their own).
    use crate::state::settings::{INFINITO, ParamValue};
    r.record.setup.drawn.skin_params = [("Size".to_string(), ParamValue::Number(1.5))].into();
    let s = r.settings(&here);
    assert_eq!(
        s.skin_params("dance/metal"),
        [("Size".to_string(), ParamValue::Number(1.5))].into()
    );
    r.record.setup.drawn = DrawSetup {
        noteskin: None,
        note_colors: "Flat".into(),
        chart_colors: true,
        skin_params: [("Explosions".to_string(), ParamValue::Bool(false))].into(),
        ..DrawSetup::default()
    };
    let s = r.settings(&Settings {
        skin_params: [(
            INFINITO.to_string(),
            [("Lighter".to_string(), ParamValue::Bool(true))].into(),
        )]
        .into(),
        ..here.clone()
    });
    assert_eq!(s.noteskin, None);
    assert!(!s.skin_params(INFINITO).contains_key("Lighter"));
    assert_eq!(
        s.skin_params(INFINITO).get("Explosions"),
        Some(&ParamValue::Bool(false))
    );
    assert_eq!(
        serde_json::to_value(s.note_colors()).unwrap(),
        serde_json::json!("Vivid")
    );
    // An older judge's play is said so; today's is not.
    assert_eq!(r.older_judge_note(), None);
    r.record.judge_version = 0;
    assert!(r.older_judge_note().unwrap().contains("older version"));
    // A kept summary written by JavaScript (`0` for `0.0`) still matches.
    let mut e = entry.clone();
    let mut v: serde_json::Value = serde_json::from_str(e.summary.as_deref().unwrap()).unwrap();
    v["worked"]["stddev"] = serde_json::json!(0);
    v["worked"]["mean"] = serde_json::json!(0);
    e.summary = Some(v.to_string());
    let r = Replay::from_entry(&e).unwrap();
    assert_eq!(results.stddev_delta, 0.0);
    let check = r.check(&results, &results);
    assert!(check.matches, "{check:?}");
}

pub(crate) fn ddi_key() -> RulesetKey {
    presets::ddi().key()
}

/// The play history screen's made-up library (its list's and its
/// screen's tests): song "s1" in `pack`, its chart played by DDI now.
pub(crate) fn known_songs(pack: Option<&str>) -> Vec<list::KnownSong> {
    use crate::screens::data::{ChartEntry, Difficulty, SongEntry};
    vec![list::KnownSong {
        entry: SongEntry {
            id: "s1".into(),
            title: "Butterfly Wings".into(),
            artist: "Somebody".into(),
            pack: pack.map(str::to_string),
            charts: vec![ChartEntry {
                style: "dance-single".into(),
                difficulty: Difficulty::Hard,
                meter: 9,
                index: 0,
                digest: Some(song().chart_digest(0)),
                ..ChartEntry::default()
            }],
            ..SongEntry::default()
        },
        rulesets: vec![ddi_key().best_key()],
    }]
}

/// A made-up play's id at `time`, the `n`th of that time (the history
/// screen's tests; not [`play_id`]'s form).
pub(crate) fn listed_id(time: f64, n: u32) -> String {
    format!("{:015}-{n:04}", time as u64)
}

/// A DDI play at `time` scoring `score` of the most points.
pub(crate) fn ddi_play(time: f64, score: f64) -> PlaySummary {
    let mut s = summary(&ddi_key(), time, score, Lamp::Clear);
    let w = s.worked.as_mut().unwrap();
    let view = ddi_engine::rules::ddi::DdiScoreView::of((score * 400.0) as i64, 400, 0);
    w.score.percent = Some(view.fraction());
    w.score.ddi = Some(view);
    s
}

/// DDI's bests: by the score, ties by the absolute score; the best lamp
/// kept apart; one best a difficulty and Boos, Practice aside.
#[test]
fn ddi_bests_go_by_score_then_absolute_with_the_lamp_apart() {
    use ddi_engine::rules::ddi::{DdiOptions, DdiScoreView, Difficulty};
    let ddi = ddi_key();
    let play = |time: f64, points: i64, w0: u32, lamp: Lamp, rules: &RulesetKey| {
        let mut s = summary(rules, time, 0.0, lamp);
        let w = s.worked.as_mut().unwrap();
        let view = DdiScoreView::of(points, 400, w0);
        w.score.percent = Some(view.fraction());
        w.score.ddi = Some(view);
        w.grade = format!("g{time}");
        s
    };
    let mut h = History::default();
    // The same score: the more W0s is the best. A lower score with a
    // better lamp gives the lamp alone.
    h.add("a".into(), play(1.0, 380, 2, Lamp::Clear, &ddi));
    h.add("b".into(), play(2.0, 380, 5, Lamp::BreakFlag, &ddi));
    h.add("c".into(), play(3.0, 380, 3, Lamp::Clear, &ddi));
    h.add("d".into(), play(4.0, 300, 0, Lamp::GloriousFullCombo, &ddi));
    let digest = song().chart_digest(0);
    let b = h.best(digest, &ddi, false).unwrap();
    assert_eq!((b.score_play.as_str(), b.lamp_play.as_str()), ("b", "d"));
    assert_eq!(b.grade, "g2");
    assert_eq!(b.lamp, Lamp::GloriousFullCombo);
    assert_eq!(b.plays, 4);
    // The score: 950,000 of the ratio, 38,000 and five W0s.
    assert_eq!(score_text(&b.score), "988005");
    assert_eq!(score_text_as(&b.score, true), "95.00%");
    // DDI's ladder, in order.
    let ladder = [
        Lamp::Failed,
        Lamp::Clear,
        Lamp::BreakFlag,
        Lamp::FullCombo,
        Lamp::GreatFlag,
        Lamp::GloriousFullCombo,
        Lamp::GloriousFlag,
        Lamp::AmazingFullCombo,
        Lamp::AbsoluteDito,
    ];
    assert!(ladder.windows(2).all(|w| w[0] < w[1]));
    // Practice shares the best; a difficulty and Boos have their own.
    let with = |o: DdiOptions| RulesetKey {
        ddi: Some(o),
        ..ddi_key()
    };
    let practice = with(DdiOptions {
        practice: true,
        ..DdiOptions::default()
    });
    h.add("e".into(), play(5.0, 390, 0, Lamp::Clear, &practice));
    assert_eq!(h.best(digest, &ddi, false).unwrap().score_play, "e");
    let hard = with(DdiOptions {
        difficulty: Difficulty::Hard,
        ..DdiOptions::default()
    });
    let boos = with(DdiOptions {
        boos: true,
        ..DdiOptions::default()
    });
    assert_eq!(h.best(digest, &hard, false), None);
    assert_eq!(h.best(digest, &boos, false), None);
    h.add("f".into(), play(6.0, 100, 0, Lamp::Clear, &hard));
    assert_eq!(h.best(digest, &hard, false).unwrap().plays, 1);
    assert_eq!(h.best(digest, &ddi, false).unwrap().plays, 5);
    // ITG's are another best altogether.
    assert_eq!(h.best(digest, &itg(), false), None);
}

/// Kept ITG plays judged again under DDI (`Plays::rejudge`): marked as
/// waiting, judged by the reworker's step, counted for DDI's bests, what
/// they came to under ITG kept; the plays list shows them as judged
/// again; judged again under their own rules the mark goes.
#[test]
fn kept_plays_are_judged_again_under_the_rules_chosen_and_keep_both() {
    use crate::state::settings::Settings;
    let song = Rc::new(song());
    let store = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    let digest = song.chart_digest(0);
    // Two ITG plays (one 30 ms late), an SM5 one and an autoplayed one.
    let mut kept = Vec::new();
    for (i, (rules, bias, auto)) in [
        (itg(), 0.0, false),
        (itg(), 0.03, false),
        (presets::sm5().key(), 0.0, false),
        (itg(), 0.0, true),
    ]
    .into_iter()
    .enumerate()
    {
        let (log, results) = play(&song, 0, &rules, Some(bias));
        let id = play_id(i as f64, 0);
        plays
            .record(
                id.clone(),
                &record(&song, 0, &rules, i as f64, auto),
                &log,
                &results,
                |r| r.unwrap(),
            )
            .unwrap();
        kept.push(id);
    }
    let itg_best = plays.history().best(digest, &itg(), false).unwrap();
    assert_eq!(plays.history().best(digest, &ddi_key(), false), None);
    assert_eq!(plays.history().stale_count(), 0);
    // The move from ITG asks for the ITG plays alone.
    let rules = Settings::default().rules();
    let (asked, done) = answered();
    assert_eq!(plays.rejudge(&rules, Some("itg"), done), 3);
    asked.borrow_mut().take().unwrap().unwrap();
    assert_eq!(plays.history().stale_count(), 3);
    assert!(!plays.history().get(&kept[2]).unwrap().is_stale());
    // Asked again: nothing new to ask.
    assert_eq!(plays.rejudge(&rules, Some("itg"), |r| r.unwrap()), 0);
    // The wait is stored: a new session finds it.
    let again = Plays::new(store.clone());
    again.load(|r| r.unwrap());
    assert_eq!(again.history().stale_count(), 3);
    assert!(again.history().best(digest, &itg(), false).unwrap().pending);
    // The reworker's step judges them.
    let (n, done) = answered();
    again.rework_song("s1", song.clone(), 10, done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 3);
    assert_eq!(again.history().stale_count(), 0);
    let h = again.history();
    let s = h.get(&kept[0]).unwrap();
    assert_eq!(s.rejudge, None);
    let r = s.rejudged.as_ref().unwrap();
    assert_eq!(r.ruleset, ddi_key());
    let w = r.worked.as_ref().unwrap();
    assert_eq!(w.grade, "Absolute Dito");
    assert_eq!(w.lamp, Lamp::AbsoluteDito);
    assert!(w.score.ddi.is_some());
    // What it came to as played is as it was.
    assert_eq!(s.ruleset, itg());
    assert_eq!(s.worked.as_ref().unwrap().grade, "★★★★");
    assert_eq!(h.best(digest, &itg(), false).unwrap(), itg_best);
    // DDI's best is from them: the on-time play, not the late one, and
    // never the autoplayed one (whose Absolute Dito is the bot's).
    let b = h.best(digest, &ddi_key(), false).unwrap();
    assert_eq!((b.plays, b.score_play.as_str()), (2, kept[0].as_str()));
    assert_eq!(b.grade, "Absolute Dito");
    assert!(!b.pending);
    let late = h.get(&kept[1]).unwrap().rejudged.as_ref().unwrap();
    assert_ne!(late.worked.as_ref().unwrap().grade, "Absolute Dito");
    let auto = h.get(&kept[3]).unwrap().rejudged.as_ref().unwrap();
    assert_eq!(auto.worked.as_ref().unwrap().grade, "Absolute Bot");
    // The SM5 play was not asked for.
    assert_eq!(h.get(&kept[2]).unwrap().rejudged, None);
    // The list shows each as judged last, the re-judged ones marked.
    let rows = play_rows(&h, digest, None, false, &|_| 0);
    let row = |id: &str| rows.iter().find(|r| r.id == id).unwrap();
    assert_eq!(
        (row(&kept[0]).ruleset.as_str(), row(&kept[0]).rejudged),
        ("DDI", true)
    );
    // The lists write the long grades by their initials.
    assert_eq!(row(&kept[0]).grade, "AD");
    assert_eq!(row(&kept[3]).grade, "AB");
    // The whole ratio, 100 a point of its eight notes' 400, eight W0s
    // and its eight notes' combo part (6 × (1 + … + 8)).
    assert_eq!(row(&kept[0]).score, "1040224");
    // Its lamp, AD too, said once in the grade's place (as a quit's
    // QUIT, `list_lamp`); the lamp's kind is kept.
    assert_eq!(row(&kept[0]).lamp_text, "");
    assert_eq!(row(&kept[0]).lamp, "AbsoluteDito");
    assert_eq!(
        (row(&kept[2]).ruleset.as_str(), row(&kept[2]).rejudged),
        ("StepMania 5", false)
    );
    drop(h);
    // Its replay and results are under DDI, and say so.
    let (entry, done) = answered();
    again.entry(&kept[3], done);
    let entry = entry.borrow_mut().take().unwrap().unwrap();
    let replay = Replay::from_entry(&entry).unwrap();
    assert_eq!(replay.ruleset(), &ddi_key());
    assert_eq!(replay.record.ruleset, itg());
    let results = replay.results(&song).unwrap();
    assert_eq!(results.grade, "Absolute Bot");
    assert!(replay.check(&results, &results).matches);
    assert_eq!(
        replay.rejudged_note().as_deref(),
        Some(
            "Played by ITG rules and judged again here by DDI rules, which the play did not \
             react to."
        )
    );
    // The button, every play, under ITG chosen: the ITG plays are as
    // played again (no second judgment), the SM5 one is judged under ITG.
    let itg_rules = Settings {
        ruleset: "itg".into(),
        ..Settings::default()
    }
    .rules();
    assert_eq!(again.rejudge(&itg_rules, None, |r| r.unwrap()), 4);
    let (n, done) = answered();
    again.rework_song("s1", song.clone(), 10, done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 4);
    let h = again.history();
    assert_eq!(h.get(&kept[0]).unwrap().rejudged, None);
    assert_eq!(h.get(&kept[0]).unwrap().view(None).0, &itg());
    let sm5 = h.get(&kept[2]).unwrap();
    assert_eq!(sm5.rejudged.as_ref().unwrap().ruleset, itg());
    assert_eq!(sm5.ruleset.id, "sm5");
    assert_eq!(h.best(digest, &itg(), false).unwrap().plays, 3);
    assert_eq!(h.best(digest, &ddi_key(), false), None);
    assert_eq!(h.stale_count(), 0);
}

/// The settings' move from ITG asks once the history is read
/// (`Plays::rejudge_asked`), and asks no more.
#[test]
fn the_move_from_itg_asks_for_its_plays_once() {
    use crate::state::settings::{KEY, Settings};
    use ddi_platform::storage::{self, Area, MemoryStore};
    storage::install(Rc::new(MemoryStore::default()));
    let mut old = serde_json::to_value(Settings::default()).unwrap();
    old.as_object_mut().unwrap().remove("rules_moved");
    old["ruleset"] = "itg".into();
    storage::set(Area::Local, KEY, &old.to_string()).unwrap();
    let song = song();
    let plays = Plays::new(Rc::new(MemoryPlayStore::default()));
    // Not read yet: nothing is asked, and the settings still ask.
    assert_eq!(plays.rejudge_asked(), 0);
    plays.load(|r| r.unwrap());
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    plays
        .record(
            play_id(0.0, 0),
            &record(&song, 0, &itg(), 0.0, false),
            &log,
            &results,
            |r| r.unwrap(),
        )
        .unwrap();
    assert_eq!(Settings::load().rejudge_from.as_deref(), Some("itg"));
    assert_eq!(plays.rejudge_asked(), 1);
    assert_eq!(plays.history().stale_count(), 1);
    assert_eq!(Settings::load().rejudge_from, None);
    assert_eq!(Settings::load().ruleset, "ddi");
    assert_eq!(plays.rejudge_asked(), 0);
}

/// A DDI summary as a store kept it before the combo part
/// (`JUDGE_VERSION` 4): its view without `combo`, its score without it.
fn before_combo(s: &PlaySummary) -> String {
    let mut v = serde_json::to_value(s).unwrap();
    let w = &mut v["worked"];
    w["judge_version"] = 4.into();
    let ddi = w["score"]["ddi"].as_object_mut().unwrap();
    ddi.remove("combo");
    let score =
        ddi["score"].as_i64().unwrap() - s.worked.as_ref().unwrap().score.ddi.unwrap().combo;
    ddi.insert("score".into(), score.into());
    v.to_string()
}

/// Round P1a (`ddi-combo-v0`, `JUDGE_VERSION` 5): a DDI play kept before
/// the combo part reads with none, is stale, and judged again from its
/// log gains it (the score, the bests); what it came to as played is the
/// judge's of now, as for every raised version; an autoplayed record's
/// grade stays the bot's.
#[test]
fn a_ddi_play_kept_before_the_combo_part_is_judged_again_with_it() {
    let song = Rc::new(song());
    let store = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    for (i, (bias, auto)) in [(0.0, false), (0.03, false), (0.0, true)]
        .into_iter()
        .enumerate()
    {
        let (log, results) = play(&song, 0, &ddi_key(), Some(bias));
        let rec = record(&song, 0, &ddi_key(), i as f64, auto);
        plays
            .record(play_id(i as f64, 0), &rec, &log, &results, |r| r.unwrap())
            .unwrap();
    }
    let fresh: Vec<Worked> = (0..3)
        .map(|i| {
            plays
                .history()
                .get(&play_id(i as f64, 0))
                .unwrap()
                .worked
                .clone()
                .unwrap()
        })
        .collect();
    // Eight notes in one run: 6 × (1 + … + 8).
    let ddi = fresh[0].score.ddi.unwrap();
    assert_eq!(ddi.combo, ddi_engine::rules::ddi::full_combo_points(8));
    assert_eq!(ddi.combo, 216);
    assert_eq!(fresh[0].grade, "Absolute Dito");
    let olds: Vec<(String, String)> = (0..3)
        .map(|i| {
            let id = play_id(i as f64, 0);
            let old = before_combo(plays.history().get(&id).unwrap());
            (id, old)
        })
        .collect();
    store.replace_summaries(olds, Box::new(|r| r.unwrap()));
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    let digest = song.chart_digest(0);
    let old = plays
        .history()
        .get(&play_id(0.0, 0))
        .unwrap()
        .worked
        .clone()
        .unwrap();
    assert!(old.is_stale());
    assert_eq!(old.score.ddi.unwrap().combo, 0);
    assert_eq!(old.score.ddi.unwrap().score, ddi.score - 216);
    let b = plays.history().best(digest, &ddi_key(), false).unwrap();
    assert!(b.pending);
    assert_eq!(b.score.ddi.unwrap().score, ddi.score - 216);
    // The reworker judges them again: each comes to what it came to
    // when kept now, its combo part included.
    let (n, done) = answered();
    plays.rework_song("s1", song.clone(), 10, done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 3);
    let now = |i: usize| {
        plays
            .history()
            .get(&play_id(i as f64, 0))
            .unwrap()
            .worked
            .clone()
            .unwrap()
    };
    assert_eq!(now(0), fresh[0]);
    assert_eq!(now(1), fresh[1]);
    assert!(now(1).score.ddi.unwrap().combo > 0);
    // The autoplayed record: its combo part, and its grade the bot's.
    assert_eq!(now(2).score, fresh[2].score);
    assert_eq!(now(2).grade, "Absolute Bot");
    let b = plays.history().best(digest, &ddi_key(), false).unwrap();
    assert!(!b.pending);
    assert_eq!(
        (b.score.ddi.unwrap().score, b.grade.as_str()),
        (ddi.score, "Absolute Dito")
    );
}

/// The play history's export both ways across the combo part: a DDI play
/// exported before it (its summary judge 4's) imports, waits and is
/// judged again with it; one exported now comes back whole.
#[test]
fn a_ddi_export_from_before_or_after_the_combo_part_imports() {
    let song = Rc::new(song());
    let store = Rc::new(MemoryPlayStore::default());
    let a = Plays::new(store.clone());
    a.load(|r| r.unwrap());
    let (log, results) = play(&song, 0, &ddi_key(), Some(0.01));
    let rec = record(&song, 0, &ddi_key(), 9.0, false);
    let id = play_id(9.0, 0);
    a.record(id.clone(), &rec, &log, &results, |r| r.unwrap())
        .unwrap();
    let now = a.history().get(&id).unwrap().clone();
    assert!(now.worked.as_ref().unwrap().score.ddi.unwrap().combo > 0);
    let (entries, done) = answered();
    store.records(vec![id.clone()], Box::new(done));
    let mut entry = entries.borrow_mut().take().unwrap().unwrap().remove(0);
    entry.summary = Some(serde_json::to_string(&now).unwrap());
    let after = format!("{}\n", entry.to_json());
    entry.summary = Some(before_combo(&now));
    let before = format!("{}\n", entry.to_json());
    for (line, was_stale) in [(after, false), (before, true)] {
        let b = Plays::new(Rc::new(MemoryPlayStore::default()));
        b.load(|r| r.unwrap());
        let mut reader = PlayImport::new(b.history().ids());
        reader.push(line.as_bytes());
        reader.finish();
        let (r, done) = answered();
        b.import(reader.take(), done);
        assert_eq!(r.take().unwrap().unwrap().0, 1);
        // An import trusts nothing worked out: judged again either way.
        let imported = b.history().get(&id).unwrap().clone();
        assert!(imported.is_stale(), "{was_stale}");
        let (n, done) = answered();
        b.rework_song("s1", song.clone(), 10, done);
        assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 1);
        assert_eq!(b.history().get(&id), Some(&now), "{was_stale}");
    }
}

/// A DDI summary as a store kept it before `ddi-percent-v1`
/// (`JUDGE_VERSION` 5): its view without `max` or `accuracy`, its percent
/// the accuracy, the grade `grade`.
fn before_percent(s: &PlaySummary, grade: &str) -> String {
    let mut v = serde_json::to_value(s).unwrap();
    let w = &mut v["worked"];
    w["judge_version"] = 5.into();
    w["grade"] = grade.into();
    let accuracy = s.worked.as_ref().unwrap().score.ddi.unwrap().accuracy;
    w["score"]["percent"] = (accuracy as f64 / 10_000.0).into();
    let ddi = w["score"]["ddi"].as_object_mut().unwrap();
    ddi.remove("max");
    ddi.remove("accuracy");
    ddi.insert("percent".into(), accuracy.into());
    v.to_string()
}

/// Round U (`ddi-percent-v1`, `JUDGE_VERSION` 6): a DDI play kept before
/// the percent counted the combo reads with its percent its accuracy, is
/// stale, and judged again from its log comes to the new percent (nine
/// tenths accuracy, one tenth combo) and the letter it reads; its export
/// from before imports and is judged again the same way.
#[test]
fn a_ddi_play_kept_before_the_new_percent_is_judged_again_with_it() {
    let song = Rc::new(song());
    let store = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    let (log, results) = play(&song, 0, &ddi_key(), Some(0.03));
    let rec = record(&song, 0, &ddi_key(), 3.0, false);
    let id = play_id(3.0, 0);
    plays
        .record(id.clone(), &rec, &log, &results, |r| r.unwrap())
        .unwrap();
    let fresh = plays.history().get(&id).unwrap().clone();
    let w = fresh.worked.clone().unwrap();
    let d = w.score.ddi.unwrap();
    // A full combo off the beat: the percent a tenth over nine tenths of
    // the accuracy, and the letter it reads.
    assert_eq!(d.combo, d.max);
    assert_eq!(d.percent, 9 * d.accuracy / 10 + 1_000);
    assert!(d.percent > d.accuracy);
    assert_eq!(w.score.percent, Some(d.fraction()));
    let old = before_percent(&fresh, "D");
    store.replace_summaries(vec![(id.clone(), old.clone())], Box::new(|r| r.unwrap()));
    let again = Plays::new(store.clone());
    again.load(|r| r.unwrap());
    let kept = again.history().get(&id).unwrap().worked.clone().unwrap();
    assert!(kept.is_stale());
    assert_eq!(
        kept.score.ddi.unwrap().percent,
        d.accuracy,
        "kept before: the accuracy"
    );
    let (n, done) = answered();
    again.rework_song("s1", song.clone(), 10, done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 1);
    assert_eq!(again.history().get(&id), Some(&fresh));
    // Its export from before imports, waits and is judged again.
    let (entries, done) = answered();
    store.records(vec![id.clone()], Box::new(done));
    let mut entry = entries.borrow_mut().take().unwrap().unwrap().remove(0);
    entry.summary = Some(old);
    let line = format!("{}\n", entry.to_json());
    let b = Plays::new(Rc::new(MemoryPlayStore::default()));
    b.load(|r| r.unwrap());
    let mut reader = PlayImport::new(b.history().ids());
    reader.push(line.as_bytes());
    reader.finish();
    let (r, done) = answered();
    b.import(reader.take(), done);
    assert_eq!(r.take().unwrap().unwrap().0, 1);
    assert!(
        b.history()
            .get(&id)
            .unwrap()
            .worked
            .as_ref()
            .unwrap()
            .is_stale()
    );
    let (n, done) = answered();
    b.rework_song("s1", song.clone(), 10, done);
    assert_eq!(n.borrow_mut().take().unwrap().unwrap(), 1);
    assert_eq!(b.history().get(&id), Some(&fresh));
}

/// What song select's rows call played (round AE): a quit is a play of
/// its chart and its song, never a best; a play under other rules is
/// played too; an autoplay is neither.
#[test]
fn a_quit_is_played_but_no_best_and_an_autoplay_is_not_played() {
    let song = song();
    let mut h = History::default();
    let mut quit = PlaySummary::of(&record(&song, 0, &itg(), 1.0, false));
    quit.ended = Ending::Quit;
    h.add("quit".into(), quit);
    h.add(
        "auto".into(),
        PlaySummary::of(&record(&song, 1, &itg(), 2.0, true)),
    );
    let played = h.played();
    assert!(played.charts.contains(&song.chart_digest(0)));
    assert!(!played.charts.contains(&song.chart_digest(1)));
    assert!(played.song("s1", std::iter::empty()));
    assert!(!played.song("s2", [Some(song.chart_digest(1))].into_iter()));
    assert!(played.song("s2", [None, Some(song.chart_digest(0))].into_iter()));
    assert!(h.bests().is_empty(), "{:?}", h.bests());
    // The autoplay alone: nothing played.
    h.remove(&["quit".into()]);
    assert_eq!(h.played(), Played::default());
}

/// The results' first clear under an assist (plan `announcer-revamp`,
/// section 2.14, item 7): an assisted play's chart was cleared before by
/// any clear; a play without an assist's only by a clear without one.
#[test]
fn a_first_clear_reads_assisted_clears_only_for_an_assisted_play() {
    use crate::state::settings::Settings;
    use ddi_engine::transform::TimingCut;
    let song = song();
    let normal = Settings {
        ruleset: "itg".into(),
        ..Default::default()
    };
    let mut assisted = normal.clone();
    assisted.transform.cut = TimingCut::Quarters;
    assert!(assisted.transform.is_assist() && !normal.transform.is_assist());
    let rules = normal.ruleset_for(&song.charts[0]).key();
    let kept = |assist: bool, lamp: Lamp| {
        let mut s = summary(&rules, 1.0, 0.5, lamp);
        s.worked.as_mut().unwrap().assist = assist;
        s
    };
    let history = |plays: Vec<PlaySummary>| {
        let mut h = History::default();
        for (i, s) in plays.into_iter().enumerate() {
            h.add(format!("p{i}"), s);
        }
        h
    };
    // Never played: neither.
    let none = history(Vec::new());
    assert!(!none.cleared_for_play(&song, 0, &normal));
    assert!(!none.cleared_for_play(&song, 0, &assisted));
    // A clear without an assist: both.
    let plain = history(vec![kept(false, Lamp::Clear)]);
    assert!(plain.cleared_for_play(&song, 0, &normal));
    assert!(plain.cleared_for_play(&song, 0, &assisted));
    // Assisted clears alone: a play without an assist still clears it
    // first; an assisted one does not.
    let helped = history(vec![kept(true, Lamp::Clear)]);
    assert!(!helped.cleared_for_play(&song, 0, &normal));
    assert!(helped.cleared_for_play(&song, 0, &assisted));
    // A fail clears nothing.
    let failed = history(vec![kept(false, Lamp::Failed)]);
    assert!(!failed.cleared_for_play(&song, 0, &normal));
    assert!(!failed.cleared_for_play(&song, 0, &assisted));
}

thread_local! {
    /// The passes over the history's bests (`History::bests_where`) on
    /// this thread.
    pub(super) static BESTS_PASSES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// A play's start reads its chart's best and its first clear from one
/// pass over the chart's plays (cleanup 7, efficiency 4), as the best of
/// the play and the two clears asked one by one say.
#[test]
fn a_plays_start_reads_its_best_and_first_clear_in_one_pass() {
    use crate::state::settings::Settings;
    use ddi_engine::transform::TimingCut;
    let song = song();
    let normal = Settings {
        ruleset: "itg".into(),
        ..Default::default()
    };
    let mut assisted = normal.clone();
    assisted.transform.cut = TimingCut::Quarters;
    let rules = normal.ruleset_for(&song.charts[0]).key();
    let kept = |assist: bool, score: f64, lamp: Lamp| {
        let mut s = summary(&rules, score, score, lamp);
        s.worked.as_mut().unwrap().assist = assist;
        s
    };
    let histories = [
        vec![],
        vec![kept(false, 0.5, Lamp::Clear)],
        vec![kept(true, 0.6, Lamp::Clear)],
        vec![kept(false, 0.4, Lamp::Failed)],
        vec![
            kept(true, 0.9, Lamp::Clear),
            kept(false, 0.3, Lamp::Failed),
            kept(false, 0.7, Lamp::Clear),
            kept(true, 0.2, Lamp::Failed),
        ],
    ];
    let passes = || BESTS_PASSES.with(std::cell::Cell::get);
    for (n, plays) in histories.into_iter().enumerate() {
        let mut h = History::default();
        for (i, s) in plays.into_iter().enumerate() {
            h.add(format!("p{i}"), s);
        }
        for settings in [&normal, &assisted] {
            let before = passes();
            let (best, cleared) = h.before_play(&song, 0, settings);
            assert_eq!(passes() - before, 1, "one pass");
            assert_eq!(best, h.best_of_play(&song, 0, settings), "history {n}");
            let assist = settings.transform.is_assist();
            let digest = song.chart_digest(0);
            let one = |a: bool| {
                h.best(digest, &rules, a)
                    .is_some_and(|b| b.lamp >= Lamp::Clear)
            };
            assert_eq!(cleared, one(false) || (assist && one(true)), "history {n}");
        }
    }
}

/// An announcer log as a record keeps it (plan `announcer-revamp`,
/// section 2.22: `ddi_session::announcer::AnnouncerLog::to_text`, packed
/// in base64): opaque here.
const LOG_TEXT: &str = "Ae/Nq4lnRSMBDhF2b2ljZS1kaXJlY3Rvci12MA1idW5kbGVkOmNsYW5rC2VuK2phIC1ydWRlC3JlYWR5LzEub2dnDWNvbWJvLzEwMC5vZ2cFcmVhZHkHb3BlbmluZwduZXV0cmFsBWNvbWJvBnJlbWFyawZwcmFpc2UIQ29tYm8xMDAHbWlzdGFrZQVSZWFkeQABAgIDre/uklGHojhj+FyobsaDawSNw6FW5F4hkxI9QHiZH1CaA7+WsQIFBwYHoMuYAcKC6g0IEwkKCwAMCAMDAA0AwJoMAAELAd7UAwHgrzng1AMBCwH+oZURAA==";

/// The fixtures' play: chart 0 under ITG, kept at 1000 s, with the
/// announcer log `announcer`.
fn fixture_entry(announcer: Option<&str>) -> PlayEntry {
    let song = song();
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    let rec = PlayRecord {
        announcer: announcer.map(str::to_string),
        ..record(&song, 0, &itg(), 1_000.0, false)
    };
    new_entry(play_id(1_000.0, 7), &rec, &log, &results)
        .unwrap()
        .0
}

/// Records kept before the announcer log (`fixtures/*-before-log.*`,
/// written by the build before it, 752d2cf3b) and with one
/// (`fixtures/*-with-log.*`, this build's; read by the build before it
/// too, round S2c): this build writes a record without a log byte for
/// byte as before and reads both; the log rides in the record alone,
/// through the export's line; one that is not text reads as none and
/// the play still reads, replays and lists.
#[test]
fn records_with_and_without_an_announcer_log_are_as_kept() {
    let before = include_str!("fixtures/record-before-log.json").trim_end();
    let entry = fixture_entry(None);
    assert_eq!(entry.record, before);
    assert_eq!(
        entry.to_json(),
        include_str!("fixtures/entry-before-log.jsonl").trim_end()
    );
    let back: PlayRecord = serde_json::from_str(before).unwrap();
    assert_eq!(back.announcer, None);
    assert_eq!(serde_json::to_string(&back).unwrap(), before);

    let with = fixture_entry(Some(LOG_TEXT));
    if std::env::var_os("DDI_FIXTURE_WRITE").is_some() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src/state/history/fixtures");
        std::fs::write(
            format!("{dir}/record-with-log.json"),
            format!("{}\n", with.record),
        )
        .unwrap();
        std::fs::write(
            format!("{dir}/entry-with-log.jsonl"),
            format!("{}\n", with.to_json()),
        )
        .unwrap();
        return;
    }
    assert_eq!(
        with.record,
        include_str!("fixtures/record-with-log.json").trim_end()
    );
    assert_eq!(
        with.to_json(),
        include_str!("fixtures/entry-with-log.jsonl").trim_end()
    );
    // Only the record moved: the summary, the log and the timing as
    // before.
    assert_eq!(with.summary, entry.summary);
    assert_eq!((&with.log, &with.timing), (&entry.log, &entry.timing));
    let read = PlayEntry::from_json(&with.to_json()).unwrap();
    let replay = Replay::from_entry(&read).unwrap();
    assert_eq!(replay.record.announcer.as_deref(), Some(LOG_TEXT));
    let song = song();
    assert_eq!(replay.announcer_log(&song).as_deref(), Some(LOG_TEXT));
    assert!(replay.results(&song).is_ok());

    // Not text (a later version's, a damaged record): none, the play
    // whole.
    for value in [
        serde_json::json!(7),
        serde_json::json!({"version": 2}),
        serde_json::json!([1, 2]),
        serde_json::Value::Null,
        serde_json::json!(true),
    ] {
        let mut v: serde_json::Value = serde_json::from_str(&with.record).unwrap();
        v["announcer"] = value.clone();
        let e = PlayEntry {
            record: v.to_string(),
            ..with.clone()
        };
        let replay = Replay::from_entry(&e).unwrap_or_else(|r| panic!("{value}: {r:?}"));
        assert_eq!(replay.record.announcer, None, "{value}");
        assert!(replay.results(&song).is_ok());
        let store = Rc::new(MemoryPlayStore::default());
        store.put(e.clone());
        let plays = Plays::new(store);
        plays.load(|r| r.unwrap());
        assert_eq!(plays.history().len(), 1, "{value}");
    }
}

/// The player's announcer off: a replay is off, whatever the play had
/// (plan `announcer-revamp`, section 2.22); on, the play's own.
#[test]
fn a_replay_speaks_with_no_announcer_where_the_player_has_none() {
    let song = song();
    let (log, results) = play(&song, 0, &itg(), Some(0.0));
    let rec = PlayRecord {
        settings: serde_json::json!({ "announcer": "bundled:clank" }),
        ..record(&song, 0, &itg(), 1_000.0, false)
    };
    let (entry, _) = new_entry(play_id(1_000.0, 7), &rec, &log, &results).unwrap();
    let replay = Replay::from_entry(&entry).unwrap();
    let off = crate::state::settings::Settings {
        announcer: None,
        ..crate::state::settings::Settings::default()
    };
    assert_eq!(replay.settings(&off).announcer, None);
    let on = crate::state::settings::Settings {
        announcer: Some("another".into()),
        ..crate::state::settings::Settings::default()
    };
    assert_eq!(
        replay.settings(&on).announcer.as_deref(),
        Some("bundled:clank")
    );
}
