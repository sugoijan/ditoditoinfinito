//! What a play made on desktop is awarded (`ddi_ui::state::achievements`),
//! with no device (`Audio::headless` on a fake clock): a chart played on
//! the keyboard awards its goals into `storage.json`, once; a restart and
//! the same play again award none of them again; an autoplay and a replay
//! award nothing.

mod common;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use ddi_desktop::audio::Audio;
use ddi_desktop::play::{Ended, Feed, Play, Request, load, replays};
use ddi_desktop::plays::FilePlayStore;
use ddi_desktop::store::FileStore;
use ddi_platform::storage;
use ddi_platform::{DeviceId, HostTime, RawInput};
use ddi_ui::state::achievements::KEY;
use ddi_ui::state::history::Plays;
use ddi_ui::state::settings::Settings;

const SONG: &str = "beatucada";
const CHART: usize = 1;

/// Plays `request` to its end, `keys` (seconds from the start, key,
/// pressed, sorted) pressed as their time comes, as the window's loop does;
/// the play's id where it was kept.
fn play(
    plays: &Rc<Plays>,
    loaded: &Rc<load::Loaded>,
    request: Request,
    keys: &[(f64, String, bool)],
) -> Option<String> {
    let clock = Arc::new(AtomicU64::new(1_000_000_000));
    let c = clock.clone();
    let audio = Audio::headless(1.0, Some(Arc::new(move || c.load(Ordering::SeqCst))));
    let feed = Rc::new(RefCell::new(Feed::default()));
    let settings = request.settings();
    let mut p = Play::start(
        request,
        loaded.clone(),
        &settings,
        audio,
        feed.clone(),
        None,
        60.0,
    )
    .unwrap();
    let mut keys = keys.iter().peekable();
    loop {
        let step = 1_000_000_000 / 60;
        let now = (clock.fetch_add(step, Ordering::SeqCst) + step) as f64 / 1e9;
        while let Some((t, key, pressed)) = keys.next_if(|k| 1.0 + k.0 <= now) {
            feed.borrow_mut().edges.push(RawInput {
                device: DeviceId::Keyboard,
                control: key.clone(),
                pressed: *pressed,
                host_time: HostTime(1.0 + t),
                slot: 0,
            });
        }
        match p.tick(HostTime(now), Some(plays)) {
            Some(Ended::Finished { results, .. }) => {
                assert!(!results.failed);
                return p.play_id.clone();
            }
            Some(_) => panic!("the play did not finish"),
            None => assert!(now < 2000.0, "never ends"),
        }
    }
}

/// Every note of the chart on time, on the keyboard.
fn on_time(loaded: &load::Loaded) -> Vec<(f64, String, bool)> {
    let song = &loaded.song;
    let layout = song.layout_of(&song.charts[CHART]).unwrap();
    let rules = Settings::default().ruleset_for(&song.charts[CHART]);
    let player = ddi_engine::player::Player::new(song, CHART, rules, Default::default());
    // Song second 0 is heard this long after the start.
    let lead = ddi_session::play::START_LOOKAHEAD;
    let mut keys = Vec::new();
    for p in ddi_engine::autoplay::script(player.judge().notes(), 0.0) {
        let key = &layout.lanes[p.lane as usize].default_keys[0];
        keys.push((lead + p.press, key.clone(), true));
        keys.push((lead + p.release, key.clone(), false));
    }
    keys.sort_by(|a, b| a.0.total_cmp(&b.0));
    keys
}

/// The game started over `home`: its values and its history as stored.
fn start(home: &Path) -> Rc<Plays> {
    // The last run's store let go: what it had to write is written.
    storage::install(Rc::new(storage::MemoryStore::default()));
    storage::install(Rc::new(FileStore::open(home.join("storage.json"))));
    let plays = Plays::new(Rc::new(FilePlayStore::new(home.join("plays"))));
    plays.load(|r| r.unwrap());
    plays
}

/// The goals awarded, as `storage.json` has them.
fn awarded(home: &Path) -> Vec<String> {
    storage::flush().unwrap();
    let Ok(text) = std::fs::read_to_string(home.join("storage.json")) else {
        return Vec::new();
    };
    let values: std::collections::BTreeMap<String, String> = serde_json::from_str(&text).unwrap();
    let Some(list) = values.get(KEY) else {
        return Vec::new();
    };
    let list: serde_json::Value = serde_json::from_str(list).unwrap();
    let list = list["awarded"].as_array().unwrap().iter();
    list.map(|a| a["id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_play_on_the_keyboard_is_awarded_once_and_after_a_restart_not_again() {
    common::indexes();
    let home = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("achievements-flow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(&home).unwrap();
    let loaded = Rc::new(load::load(SONG, 48_000).unwrap());
    let keys = on_time(&loaded);
    let song = |auto| Request::song(SONG, CHART, auto);

    let plays = start(&home);
    play(&plays, &loaded, song(true), &[]).expect("an autoplay is kept");
    assert!(awarded(&home).is_empty(), "an autoplay");
    let id = play(&plays, &loaded, song(false), &keys).expect("kept");
    let first = awarded(&home);
    assert_eq!(first[0], "FREEPLAY_CLEAR", "{first:?}");
    assert!(first.iter().any(|g| g == "DDI_FULL_COMBO"), "{first:?}");
    assert!(!first.iter().any(|g| g == "SONG_VARIETY"), "{first:?}");

    // The next run: the play watched again, then made again.
    let plays = start(&home);
    assert_eq!(plays.history().len(), 2);
    assert_eq!(awarded(&home), first);
    let watched = replays::request_with(&plays, &id, false, &|_| None);
    assert!(watched.refused.is_none(), "{:?}", watched.refused);
    assert_eq!(play(&plays, &loaded, watched, &[]), None);
    assert_eq!(awarded(&home), first, "a replay");
    play(&plays, &loaded, song(false), &keys).expect("kept");
    assert_eq!(plays.history().len(), 3);
    assert_eq!(awarded(&home), first, "the same play again");
    storage::install(Rc::new(storage::MemoryStore::default()));
    let _ = std::fs::remove_dir_all(&home);
}
