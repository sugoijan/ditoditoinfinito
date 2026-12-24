//! A play kept as a file, and what is in a folder.

use std::path::{Path, PathBuf};

use ddi_desktop::plays::FilePlayStore;
use ddi_engine::player::{PlayOptions, Player};
use ddi_engine::rules::presets;
use ddi_platform::history::{PlayStore, play_id};
use ddi_ui::state::history::{
    ChartKey, Ending, JUDGE_VERSION, LoggedInput, PlayLog, PlayRecord, PlaySetup, RECORD_VERSION,
    new_entry, replay,
};

/// A play of the bundled song's first chart kept in `dir`, played at
/// `time` (its id, returned, and its files the same every run).
pub fn keep_a_play(dir: PathBuf, time: f64) -> String {
    let song = ddi_desktop::play::load::read_chart("beatucada").unwrap();
    let rules = presets::itg().key();
    let player = Player::new(
        &song,
        0,
        rules.build(&song.charts[0]),
        PlayOptions::default(),
    );
    let mut inputs = Vec::new();
    for p in ddi_engine::autoplay::script(player.judge().notes(), 0.0) {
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
    let record = PlayRecord {
        version: RECORD_VERSION,
        chart: ChartKey {
            song: "beatucada".into(),
            digest: song.chart_digest(0),
            index: 0,
        },
        ruleset: rules,
        options: PlayOptions::default(),
        song_offset: 0.0,
        setup: PlaySetup::default(),
        settings: serde_json::Value::Null,
        ended: Ending::Finished,
        autoplay: None,
        time,
        app_version: "0.1.0".into(),
        judge_version: JUDGE_VERSION,
        origin: None,
        announcer: None,
        remarks: None,
    };
    let id = play_id(record.time, 7);
    let (entry, _) = new_entry(id.clone(), &record, &log, &results).unwrap();
    let (done, wait) = std::sync::mpsc::channel();
    FilePlayStore::new(dir).append(entry, Box::new(move |r| done.send(r).unwrap()));
    wait.recv().unwrap().unwrap();
    id
}

/// Every file and folder under `root`, relative, `/`-separated, folders
/// with a trailing `/`.
pub fn listed(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for e in entries.flatten() {
            let path = e.path();
            let rel = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                out.push(format!("{rel}/"));
                stack.push(path);
            } else {
                out.push(rel);
            }
        }
    }
    out.sort();
    out
}
