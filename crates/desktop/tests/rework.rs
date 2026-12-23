//! Plays judged by an older judge worked out again on desktop
//! (`ddi_desktop::history::Rework`; plan `play-history`,
//! Versions and re-working), headless: kept plays of a bundled song in a
//! plays folder with stale summaries, one under a song id that is gone
//! (its chart found by content); nothing during a play; then each judged
//! again on the history's thread to today's summary, written back to its
//! file, its best no longer pending. And the player's level for the
//! experimental remarks (`ddi_desktop::expected`, round MC): made of
//! bundled charts' first plays on its own thread, only where the choice
//! asks for it.

mod common;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ddi_desktop::history::Rework;
use ddi_desktop::plays::FilePlayStore;
use ddi_engine::player::{PlayOptions, Player};
use ddi_engine::rules::presets;
use ddi_platform::history::{PlayStore, play_id};
use ddi_ui::state::history::{
    ChartKey, Ending, JUDGE_VERSION, LoggedInput, PlayLog, PlayRecord, PlaySetup, PlaySummary,
    Plays, RECORD_VERSION, new_entry, replay,
};

#[test]
fn stale_plays_are_judged_again_off_the_event_loop() {
    common::indexes();
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("rework-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let song = ddi_desktop::play::load::read_chart("beatucada").unwrap();
    let rules = presets::itg().key();
    let digest = song.chart_digest(0);

    // Two plays of its first chart, 20 ms late, as kept by an older
    // judge: one of the bundled song, one under an id no longer listed.
    let player = Player::new(
        &song,
        0,
        rules.build(&song.charts[0]),
        PlayOptions::default(),
    );
    let mut inputs = Vec::new();
    for p in ddi_engine::autoplay::script(player.judge().notes(), 0.02) {
        for (time, pressed) in [(p.press, true), (p.release, false)] {
            inputs.push(LoggedInput {
                time,
                lane: p.lane,
                pressed,
            });
        }
    }
    inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
    let log = PlayLog {
        start: 0.0,
        inputs,
        ..Default::default()
    };
    let results = replay(&song, 0, &rules, &PlayOptions::default(), &log);
    let store = FilePlayStore::new(dir.clone());
    let mut fresh = None;
    for (i, id) in ["beatucada", "a-pack-read-from-elsewhere"]
        .iter()
        .enumerate()
    {
        let record = PlayRecord {
            version: RECORD_VERSION,
            chart: ChartKey {
                song: id.to_string(),
                digest,
                index: 0,
            },
            ruleset: rules.clone(),
            options: PlayOptions::default(),
            song_offset: 0.0,
            setup: PlaySetup::default(),
            settings: serde_json::Value::Null,
            ended: Ending::Finished,
            autoplay: None,
            time: 1_000.0 + i as f64,
            app_version: "0.1.0".into(),
            judge_version: JUDGE_VERSION,
            origin: None,
            announcer: None,
            remarks: None,
        };
        let (mut entry, mut summary) =
            new_entry(play_id(record.time, 7), &record, &log, &results).unwrap();
        fresh = summary.worked.clone();
        let w = summary.worked.as_mut().unwrap();
        w.judge_version = JUDGE_VERSION - 1;
        w.score.percent = Some(0.01);
        entry.summary = Some(serde_json::to_string(&summary).unwrap());
        store.append(entry, Box::new(|r| r.unwrap()));
    }

    let plays = Plays::new(Rc::new(store.clone()));
    plays.load(|r| r.unwrap());
    assert_eq!(plays.history().stale_count(), 2);
    let best = plays.history().best(digest, &rules, false).unwrap();
    assert!(best.pending);
    assert_eq!(best.score.percent, Some(0.01));
    let woken = Arc::new(AtomicUsize::new(0));
    let w = woken.clone();
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        w.fetch_add(1, Ordering::SeqCst);
    });
    let mut rework = Rework::new(store);

    // During a play: nothing, and nothing to wake for.
    rework.poll(&plays, true, true, true, Some(&wake));
    assert_eq!(rework.due(), None);
    std::thread::sleep(Duration::from_millis(50));
    rework.poll(&plays, true, true, true, Some(&wake));
    assert_eq!(plays.history().stale_count(), 2);

    // The play over: worked out, the loop woken for each answer.
    let started = Instant::now();
    while plays.history().stale_count() > 0 {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "never worked out"
        );
        rework.poll(&plays, false, false, true, Some(&wake));
        let wait = rework
            .due()
            .map_or(Duration::from_millis(5), |t| {
                t.saturating_duration_since(Instant::now())
            })
            .min(Duration::from_millis(5));
        std::thread::sleep(wait);
    }
    assert!(woken.load(Ordering::SeqCst) >= 2);
    let best = plays.history().best(digest, &rules, false).unwrap();
    assert!(!best.pending);
    assert_eq!(best.plays, 2);
    // The summaries written (the step after is scheduled once they
    // are): a new start reads today's judge's.
    let deadline = Instant::now() + Duration::from_secs(10);
    while rework.due().is_none() {
        assert!(Instant::now() < deadline, "never written");
        rework.poll(&plays, false, false, true, Some(&wake));
        std::thread::sleep(Duration::from_millis(5));
    }
    let again = Plays::new(Rc::new(FilePlayStore::new(dir.clone())));
    again.load(|r| r.unwrap());
    assert_eq!(again.history().stale_count(), 0);
    for (_, s) in again.history().iter() {
        assert_eq!(s.worked, fresh);
    }
    let file = dir.join(format!("{}.summary.json", play_id(1_000.0, 7)));
    let s: PlaySummary = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    assert_eq!(s.worked.unwrap().judge_version, JUDGE_VERSION);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The player's level (`ddi_desktop::expected::LevelCurves`): nothing is
/// made with the choice at its default or during a play; chosen, the
/// bundled charts first played are read and placed on its thread, one of
/// them under a song id that is gone (found by content), and a chart
/// nobody has is left out.
#[test]
fn the_level_is_made_of_first_plays_on_its_own_thread() {
    use ddi_desktop::expected::LevelCurves;
    use ddi_engine::rules::ddi::DdiScoreView;
    use ddi_ui::state::expected::level::{self, FROM, NoLevel};
    use ddi_ui::state::expected::may_read;
    use ddi_ui::state::settings::{AnnouncerRemarks, Settings};

    common::indexes();
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("level-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let rules = presets::ddi().key();
    // A play's summary: every one made up from it, at 80%.
    let song = ddi_desktop::play::load::read_chart("beatucada").unwrap();
    let log = PlayLog::default();
    let results = replay(&song, 1, &rules, &PlayOptions::default(), &log);
    let record = PlayRecord {
        version: RECORD_VERSION,
        chart: ChartKey {
            song: "beatucada".into(),
            digest: song.chart_digest(1),
            index: 1,
        },
        ruleset: rules.clone(),
        options: PlayOptions::default(),
        song_offset: 0.0,
        setup: PlaySetup::default(),
        settings: serde_json::Value::Null,
        ended: Ending::Finished,
        autoplay: None,
        time: 1_000.0,
        app_version: "0.1.0".into(),
        judge_version: JUDGE_VERSION,
        origin: None,
        announcer: None,
        remarks: None,
    };
    let (_, mut summary) = new_entry(play_id(1_000.0, 7), &record, &log, &results).unwrap();
    summary.worked.as_mut().unwrap().score.ddi = Some(DdiScoreView::of(8_000, 10_000, 0));

    let mut kept: Vec<(String, PlaySummary)> = Vec::new();
    let mut charts = 0;
    let mut keep = |song: &str, digest| {
        let mut s = summary.clone();
        s.time += kept.len() as f64;
        s.chart.song = song.to_string();
        s.chart.digest = digest;
        kept.push((play_id(s.time, 7), s));
    };
    keep("a-song-nobody-has", ddi_chart::ChartDigest(1));
    'charts: for id in ["beatucada", "into-my-dream", "some-things-must"] {
        let song = ddi_desktop::play::load::read_chart(id).unwrap();
        for i in (0..song.charts.len()).filter(|&i| may_read(&song, i)) {
            let digest = song.chart_digest(i);
            let id = if charts == 0 { "a-song-gone" } else { id };
            keep(id, digest);
            assert!(level::make(&song, &[digest])[0].1.is_some(), "placed");
            charts += 1;
            if charts == FROM {
                break 'charts;
            }
        }
    }
    let plays = Plays::new(Rc::new(FilePlayStore::new(dir)));
    plays.load(|r| r.unwrap());
    plays.adopt(kept);

    let (woken, wakes) = std::sync::mpsc::channel();
    let woken = std::sync::Mutex::new(woken);
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
        let _ = woken.lock().unwrap().send(());
    });
    let mut curves = LevelCurves::default();
    let nothing = |curves: &mut LevelCurves, playing: bool| {
        curves.poll(Some(&plays), playing, true, Some(&wake));
        assert_eq!(level::status(), (0, 0, 0, false));
    };
    level::want(&Settings::default());
    nothing(&mut curves, false);
    level::want(&Settings {
        announcer_remarks: AnnouncerRemarks::Hybrid,
        ..Settings::default()
    });
    nothing(&mut curves, true);
    let read = || level::read(&plays.history(), true, &rules);
    assert_eq!(read(), Err(NoLevel::NotReady));
    // A song at a time, the loop woken for each.
    loop {
        curves.poll(Some(&plays), false, true, Some(&wake));
        if level::status().3 {
            break;
        }
        assert!(level::status().2 > 0, "nothing is being made");
        wakes.recv_timeout(Duration::from_secs(60)).unwrap();
    }
    let (known, out, busy, _) = level::status();
    assert_eq!((known, out, busy), (FROM + 1, 1, 0));
    let level = read().unwrap();
    assert_eq!(level.charts, FROM);
    assert!(level.at > 1.0 && level.at < 10.0, "{level:?}");
}
