//! A made-up play's log and record ([`made_up`], the kept plays' tools'),
//! a play kept as a file, and what is in a folder.

use std::path::{Path, PathBuf};

use ddi_desktop::plays::FilePlayStore;
use ddi_engine::autoplay::Press;
use ddi_engine::player::{PlayOptions, Player};
use ddi_engine::rules::presets;
use ddi_platform::history::{PlayStore, play_id};
use ddi_ui::state::history::{Ending, LoggedInput, PlayLog, new_entry, replay};

use made_up::{chart_key, made_up_record};

#[path = "../../../ui/tests/kept/mod.rs"]
pub mod made_up;

/// `presses` as a play's log, in time's order; at one time, in the order
/// they come ([`made_up::logged`] puts the presses first).
pub fn log_of(presses: impl IntoIterator<Item = Press>) -> PlayLog {
    let mut inputs = Vec::new();
    for p in presses {
        for (time, pressed) in [(p.press, true), (p.release, false)] {
            inputs.push(LoggedInput {
                time,
                lane: p.lane,
                pressed,
            });
        }
    }
    inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
    PlayLog {
        start: 0.0,
        inputs,
        ..Default::default()
    }
}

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
    let log = log_of(ddi_engine::autoplay::script(player.judge().notes(), 0.0));
    let options = PlayOptions::default();
    let results = replay(&song, 0, &rules, &options, &log);
    let chart = chart_key("beatucada", &song, 0);
    let record = made_up_record(chart, &rules, options, Ending::Finished, false, time);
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
