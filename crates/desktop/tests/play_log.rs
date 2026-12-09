//! A play's story in the log (round LP, `docs/plans/logging.md`, "A
//! play's records"), through desktop's play host run headless
//! (`Host::headless`) on a fake clock with no sound device: a song read
//! from a folder of the test's own, its title a marker, autoplayed from
//! its prompt to its results. Its load, its start and its end come as
//! records with their fields, none naming a path, the home's folder or
//! the song's title.

mod common;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ddi_desktop::play::Request;
use ddi_desktop::shell::Shell;
use ddi_log::{Level, Record, Value};
use ddi_ui::event::UiEvent;
use ddi_ui::state::settings::Settings;

const STEP: u64 = 1_000_000_000 / 30;
/// What a person typed as a song's title, never in a record.
const MARKER: &str = "Marker-Title-c41d";

fn text(r: &Record, name: &str) -> Option<String> {
    r.field(name).map(|v| match v {
        Value::Str(s) => s.clone(),
        v => v.to_string(),
    })
}

/// The bundled song Beatucada copied into `dir`, its title and artist the
/// marker, its background a picture that is not there.
fn song(dir: &std::path::Path) {
    let from =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/songs/beatucada");
    let to = dir.join("Pack").join("Marked");
    std::fs::create_dir_all(&to).unwrap();
    for file in ["Beatucada.opus", "Banner.png"] {
        std::fs::copy(from.join(file), to.join(file)).unwrap();
    }
    let ssc = std::fs::read_to_string(from.join("Beatucada.ssc")).unwrap();
    let ssc: String = ssc
        .lines()
        .map(|l| {
            if l.starts_with("#TITLE:") || l.starts_with("#ARTIST:") {
                let key = &l[..l.find(':').unwrap()];
                format!("{key}:{MARKER};")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(to.join("Marked.ssc"), ssc).unwrap();
}

#[test]
fn a_play_tells_its_load_start_and_end_without_a_path_or_a_title() {
    common::indexes();
    ddi_desktop::audio::set_headless(true);
    let home = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../target/scratch")
        .join(format!("lp-play-log-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let home = home.canonicalize().unwrap();
    let home_name = home.file_name().unwrap().to_string_lossy().to_string();
    // SAFETY: set before any thread of this test reads the environment
    // (the host run headless: no GPU asked for).
    unsafe {
        std::env::set_var("DDI_HOME", &home);
        std::env::set_var("DDI_NO_GPU", "1");
    }
    let songs = home.join("songs");
    song(&songs);
    let (found, report) = ddi_desktop::library::scan_folders(std::slice::from_ref(&songs));
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    ddi_desktop::library::register_for_tests(&found);
    let id = found
        .iter()
        .find(|s| s.entry.title == MARKER)
        .map(|s| s.entry.id.clone())
        .expect("the marked song");

    let cap = ddi_log::testing::capture("info");
    let mut shell = Shell::named_at("select", Some(0.0));
    let env = shell.theme.clone().expect("the theme").0;
    shell.ui.handle(UiEvent::Resize {
        size: [1280.0, 720.0],
        ratio: 1.0,
    });
    shell.ui.update(0.5);
    Settings {
        dancing_hand: false,
        announcer: None,
        ..Settings::load()
    }
    .save();
    // A history of the test's own, in memory.
    let store = std::rc::Rc::new(ddi_platform::history::MemoryPlayStore::default());
    shell.play.plays = Some(ddi_ui::state::history::Plays::new(store));
    let clock = Arc::new(AtomicU64::new(1_000_000_000));
    let c = clock.clone();
    shell.play.test_clock = Some(Arc::new(move || c.load(Ordering::SeqCst)));
    let draws = common::rig::Draws::here(&mut shell.play, [1280, 720]);
    assert!(!draws.drawn(), "headless");
    *shell.play.requested.borrow_mut() = Some(Request::song(&id, 1, true));
    draws.wait_prompt(&mut shell.play, &mut shell.ui, &env);
    shell.ui.update(0.5);
    common::ui::key(&mut shell.ui, "Enter", "Enter");
    shell.ui.update(0.05);
    draws.poll(&mut shell.play, &mut shell.ui, &env);
    assert!(shell.play.playing());
    // To its end (its results), a frame at a time.
    let mut frames = 0;
    while shell.play.playing() {
        let now = clock.fetch_add(STEP, Ordering::SeqCst) + STEP;
        draws.frame(&mut shell.play, &mut shell.ui, &env, now);
        frames += 1;
        assert!(frames < 30 * 400, "the play never ended");
    }
    // The history keeps it on its thread: until it says so.
    let started = std::time::Instant::now();
    while !cap.records().iter().any(|r| r.message == "play kept") {
        draws.poll(&mut shell.play, &mut shell.ui, &env);
        std::thread::sleep(std::time::Duration::from_millis(10));
        assert!(
            started.elapsed().as_secs() < 120,
            "the play was never kept: {:#?}",
            cap.records()
        );
    }
    let records = cap.records();
    let find = |message: &str| {
        records
            .iter()
            .find(|r| r.message == message)
            .unwrap_or_else(|| panic!("no {message:?}: {records:#?}"))
    };
    // Its load, part by part.
    let chart = find("chart read");
    assert_eq!(text(chart, "song"), Some(id.clone()));
    assert_eq!(text(chart, "chart").as_deref(), Some("1"));
    assert_eq!(text(chart, "layout").as_deref(), Some("dance-single"));
    assert!(chart.field("took_ms").is_some());
    let music = find("music decoded");
    assert_eq!(text(music, "rate_hz").as_deref(), Some("48000"));
    assert!(music.field("length_s").is_some() && music.field("took_ms").is_some());
    let loaded = find("play loaded");
    assert_eq!(text(loaded, "song"), Some(id.clone()));
    // Its start.
    let start = find("play started");
    assert_eq!(start.level, Level::Info);
    assert_eq!(text(start, "song"), Some(id.clone()));
    assert_eq!(text(start, "purpose").as_deref(), Some("autoplay"));
    assert_eq!(text(start, "ruleset").as_deref(), Some("ddi"));
    assert!(start.field("sample_rate").is_some() && start.field("latency_ms").is_some());
    // Its end, as the session and as the shell saw it, and kept.
    let end = find("play ended");
    assert_eq!(text(end, "outcome").as_deref(), Some("finished"));
    assert_eq!(text(end, "clock_jumps").as_deref(), Some("0"));
    let over = find("play over");
    assert_eq!(text(over, "song"), Some(id.clone()));
    assert_eq!(text(over, "xruns").as_deref(), Some("0"));
    let kept = find("play kept");
    assert_eq!(kept.target, "ddi::history");
    assert!(text(kept, "play").is_some_and(|p| !p.is_empty()));
    // In that order: loaded, started, ended, over.
    let at = |m: &str| records.iter().position(|r| r.message == m).unwrap();
    assert!(at("chart read") < at("play loaded"));
    assert!(at("play loaded") < at("play started"));
    assert!(at("play started") < at("play ended"));
    assert!(at("play ended") < at("play over"));
    // A handful a play, never one a frame.
    let play_records = records.iter().filter(|r| r.target == "ddi::play").count();
    assert!(
        play_records < 20,
        "{play_records} records for {frames} frames"
    );
    // Nothing that names a place or a title: no path, the home's folder,
    // the song's title.
    for r in &records {
        let line = format!("{} {:?}", r.message, r.fields);
        assert!(!line.contains(MARKER), "a title: {line}");
        assert!(!line.contains(&home_name), "the home: {line}");
        assert!(
            !line.contains("/Users/") && !line.contains("/home/") && !line.contains(":\\"),
            "a path: {line}"
        );
    }
    if std::env::var_os("DDI_LP_SAMPLE").is_some() {
        for r in &records {
            eprintln!("{}", r.line());
        }
    }
    drop(shell);
    let _ = std::fs::remove_dir_all(&home);
}
