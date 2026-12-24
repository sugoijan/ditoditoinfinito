//! The achievements and the play history. First what the game awards as a
//! play made here reaches its results (`ddi_ui::state::achievements`,
//! through `Plays::record_played`, which both shells call), over made-up
//! plays ("The awards"). Then a study (round B1): a kept play made the
//! Freeplay play the goals read (`ddi_achievements::FreeplayPlay`),
//! test-side only ([`kept_play`]), every Freeplay goal asked of made-up
//! plays kept as the game keeps them and read back in both stored forms
//! (desktop's two files a play, and the export's line, which is the web's
//! record with its summary); and an opt-in tool over a plays folder.
//!
//! The achievements' crate depends on neither `ddi-ui` nor anything that
//! does.
//!
//! A kept play is made a goal's play two ways. Where its chart is found
//! again by its digest, its log is judged again (`replay`, today's judge,
//! the rules and options it was played with), which gives every fact the
//! goals read, the chart's holds as played included. Where it is not,
//! its record, its summary and its timing's life answer every fact but
//! the holds whose heads were missed: Hold On is then not asked of it.
//!
//! The tool: `DDI_ACHIEVE_PLAYS=<a desktop plays folder, or a plays
//! export> DDI_ACHIEVE_SONGS=<song folders, ':' between> cargo test -p
//! ddi-ui --test achievements_kept -- --ignored --nocapture
//! achieve_plays_study` reads the plays in place, read-only, finds charts
//! by digest among the bundled songs and the simfiles under
//! `DDI_ACHIEVE_SONGS`, and prints aggregates only: no song, no file, no
//! date, no single play's score. Without `DDI_ACHIEVE_PLAYS` it does
//! nothing. `DDI_ACHIEVE_MAKE=<a new or empty folder>`
//! (`achieve_plays_make`, also ignored) keeps made-up plays there to try
//! it on.

use std::cell::Cell;
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ddi_achievements::{FreeplayPlay, Group, Origin, Progress, Rules};
use ddi_achievements::{
    GoalId,
    play::{check, life_counts, life_ran_out},
};
use ddi_chart::{ChartDigest, NoteKind, Song};
use ddi_engine::autoplay;
use ddi_engine::rules::ddi::{self, DdiOptions};
use ddi_engine::rules::presets;
use ddi_engine::{
    Appearance, FailType, LifeType, PlayOptions, Player, Results, StepManiaOptions, Turn,
};
use ddi_platform::history::{MemoryPlayStore, PlayEntry, PlayStore, Reply, play_id};
use ddi_platform::storage::{self, Area, MemoryStore, Store};
use ddi_ui::state::achievements::KEY;
use ddi_ui::state::history::{
    Ending, JUDGE_VERSION, Lamp, PlayImport, PlayLog, PlayRecord, PlaySummary, PlayTiming, Plays,
    RECORD_VERSION, RulesetKey, Worked, replay,
};
use ddi_ui::state::settings::Settings;

mod kept;
use kept::{
    Charts, bundled, chart_key, empty_or_new, logged, made_up_record, read_folder, summary_of,
    write_folder,
};

// ---------------------------------------------------------------------
// The adapter: a kept play made a goal's play.

/// How a kept play was made a goal's play.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum Way {
    /// Its chart found by its digest: its log judged again.
    JudgedAgain,
    /// From its record, its summary and its timing's life alone.
    Summary,
}

/// A kept play made a goal's play.
#[derive(Clone, Debug)]
struct Asked {
    play: FreeplayPlay,
    way: Way,
    /// The holds whose heads were missed are known (the chart was found):
    /// Hold On can be asked. Where not, `play.holds_missed` is 1, so that
    /// it never earns Hold On.
    holds_known: bool,
    /// Its summary had been worked out by an older judge (the summary
    /// way only: judging again is today's).
    stale: bool,
    /// Judged again, it came to other than its summary (today's judge's)
    /// says: a difference the replay's check would show.
    disagrees: bool,
    ended: Ending,
    /// Its life ran out while the play went on (not failed, not quit).
    ran_out: bool,
    /// When it was played, to record plays in their order.
    time: f64,
}

/// Why a kept play could not be made a goal's play.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Left {
    /// Its record does not read.
    Unreadable,
    /// Kept by a newer version of the game (its record's format).
    NewerRecord,
    /// Judged by a newer judge than this build's.
    NewerJudge,
    /// Its chart not found and its summary never worked out, or its
    /// timing does not read.
    NotWorkedOut,
}

impl Left {
    const ALL: [Left; 4] = [
        Left::Unreadable,
        Left::NewerRecord,
        Left::NewerJudge,
        Left::NotWorkedOut,
    ];

    fn name(self) -> &'static str {
        match self {
            Left::Unreadable => "record unreadable",
            Left::NewerRecord => "record of a newer format",
            Left::NewerJudge => "judged by a newer judge",
            Left::NotWorkedOut => "chart not found and no summary or timing to read",
        }
    }
}

/// DDI's lamp back from the history's ([`Lamp::played`] maps each of
/// DDI's to one of its own); none for a quit, whose summary keeps no lamp
/// of what was played, and for a lamp no DDI play has. Only a clear's is
/// read.
fn ddi_lamp(lamp: Lamp) -> Option<ddi::Lamp> {
    Some(match lamp {
        Lamp::Failed => ddi::Lamp::Failed,
        Lamp::Clear => ddi::Lamp::Clear,
        Lamp::BreakFlag => ddi::Lamp::BreakFlag,
        Lamp::FullCombo => ddi::Lamp::FullCombo,
        Lamp::GreatFlag => ddi::Lamp::GreatFlag,
        Lamp::GloriousFullCombo => ddi::Lamp::GloriousFullCombo,
        Lamp::GloriousFlag => ddi::Lamp::GloriousFlag,
        Lamp::AmazingFullCombo => ddi::Lamp::AmazingFullCombo,
        Lamp::AbsoluteDito => ddi::Lamp::AbsoluteDito,
        _ => return None,
    })
}

/// Whether `fresh`, judged again now, is what the summary `kept` read
/// from its text says, as the replay's check compares them: all but the
/// late edges, which only a live play can have, and numbers as values
/// read from text (a number read from text and written again may differ
/// in its last digit: an export writes a summary it read).
fn same_worked(kept: &Worked, fresh: &Worked) -> bool {
    let value = |w: &Worked| {
        serde_json::to_value(Worked {
            late_edges: 0,
            ..w.clone()
        })
        .ok()
    };
    value(kept)
        .zip(value(fresh))
        .is_some_and(|(a, b)| close(&a, &b))
}

/// `a` and `b` the same, numbers within a part in 10^12.
fn close(a: &serde_json::Value, b: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => (x - y).abs() <= 1e-12 * x.abs().max(y.abs()).max(1.0),
            _ => x == y,
        },
        (Value::Array(x), Value::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(x, y)| close(x, y))
        }
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| close(v, w)))
        }
        _ => a == b,
    }
}

/// The goals' play of a kept play: judged again where its chart is in
/// `charts`, else from what it keeps. Only the play as played: a second
/// judgment under other rules (`PlaySummary::rejudged`) is never read.
/// A play the player quit is one by its record too, whatever its log's
/// judgment says. Who played is the record's autoplay mark alone: a play
/// imported from an export passes as one played here, so what it earns of
/// the skill goals, which an imported play may not, is counted with theirs
/// (the report says so).
fn kept_play(
    entry: &PlayEntry,
    summary: Option<&PlaySummary>,
    charts: &Charts,
) -> Result<Asked, Left> {
    let value: serde_json::Value =
        serde_json::from_str(&entry.record).map_err(|_| Left::Unreadable)?;
    if value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .is_some_and(|v| v > u64::from(RECORD_VERSION))
    {
        return Err(Left::NewerRecord);
    }
    let record: PlayRecord = serde_json::from_value(value).map_err(|_| Left::Unreadable)?;
    if record.judge_version > JUDGE_VERSION {
        return Err(Left::NewerJudge);
    }
    let autoplay = record.autoplay.is_some();
    let origin = if autoplay {
        Origin::Autoplay
    } else {
        Origin::Played
    };
    let worked = summary.and_then(|s| s.worked.as_ref());
    if let Some((song, index)) = charts.find(record.chart.digest)
        && let Ok(log) = PlayLog::decode(&entry.log)
    {
        let song = song.shifted(record.song_offset);
        let mut results = replay(&song, index, &record.ruleset, &record.options, &log);
        let disagrees = worked
            .filter(|w| !w.is_stale())
            .is_some_and(|w| !same_worked(w, &Worked::from_replay(&results, autoplay)));
        // The record says how the play ended; the log only of a quit it has
        // the second of.
        results.quit |= record.ended == Ending::Quit;
        let play = FreeplayPlay::of(
            origin,
            &record.chart.song,
            record.chart.digest,
            &record.ruleset,
            &results,
            &record.options,
        );
        return Ok(Asked {
            ran_out: life_ran_out(&record.ruleset, &results) && !results.failed && !results.quit,
            play,
            way: Way::JudgedAgain,
            holds_known: true,
            stale: false,
            disagrees,
            ended: record.ended,
            time: record.time,
        });
    }
    let w = worked.ok_or(Left::NotWorkedOut)?;
    let timing = PlayTiming::decode(&entry.timing).map_err(|_| Left::NotWorkedOut)?;
    let (play, life_out) = from_summary(origin, &record, w, &timing);
    Ok(Asked {
        ran_out: life_out && !w.failed && record.ended != Ending::Quit,
        play,
        way: Way::Summary,
        holds_known: false,
        stale: w.is_stale(),
        disagrees: false,
        ended: record.ended,
        time: record.time,
    })
}

/// The goals' play from a kept play's record, its summary as worked out
/// and its timing as played, and whether its life ran out: the life the
/// play showed reached 0, where that counts (`life_counts`: every gauge it
/// does under says failed at 0 and only there).
fn from_summary(
    origin: Origin,
    record: &PlayRecord,
    w: &Worked,
    timing: &PlayTiming,
) -> (FreeplayPlay, bool) {
    let rules = &record.ruleset;
    let is_ddi = rules.id == ddi::ID;
    let life_out = life_counts(rules) && timing.life.iter().any(|&[_, life]| life <= 0.0);
    let o = &record.options;
    let play = FreeplayPlay {
        origin,
        song: record.chart.song.clone(),
        chart: record.chart.digest,
        ruleset: rules.id.clone(),
        ddi: rules.ddi.filter(|_| is_ddi),
        ddi_lamp: if is_ddi { ddi_lamp(w.lamp) } else { None },
        cleared: !w.failed && record.ended != Ending::Quit && !life_out,
        assisted: w.assist,
        max_combo: w.max_combo,
        holds_kept: w.tally.held,
        holds_dropped: w.tally.let_go,
        // Unknown without the chart: never a Hold On.
        holds_missed: 1,
        turn: o.transform.turn,
        reverse: o.scroll.reverse,
        look: o.appearance,
        rate: o.clock.rate,
    };
    (play, life_out)
}

// ---------------------------------------------------------------------
// Kept plays read back.

/// The bundled songs and those under `dirs` with a chart in `wanted`.
fn charts_for(dirs: &[PathBuf], wanted: &HashSet<ChartDigest>) -> Charts {
    let mut charts = Charts::default();
    for (_, song) in bundled() {
        charts.add(song, Some(wanted));
    }
    charts.add_folders(dirs, wanted);
    charts
}

/// The plays kept at `path`: a desktop plays folder ([`read_folder`]) or a
/// plays export (one play a line, its summary in it). How many were found,
/// and those that read with their summaries.
fn read_plays(path: &Path) -> (usize, Vec<(PlayEntry, Option<PlaySummary>)>) {
    if !path.is_file() {
        return read_folder(path);
    }
    let mut found = 0;
    let mut out = Vec::new();
    let text = std::fs::read_to_string(path).unwrap_or_default();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        found += 1;
        if let Ok(entry) = PlayEntry::from_json(line) {
            let summary = summary_of(&entry, entry.summary.as_deref());
            out.push((entry, summary));
        }
    }
    (found, out)
}

// ---------------------------------------------------------------------
// The study: aggregates only.

/// The Freeplay goals, in the catalog's order.
fn freeplay_goals(rules: &Rules) -> Vec<GoalId> {
    rules
        .goals()
        .iter()
        .filter(|g| g.group != Group::Battle)
        .map(|g| g.id)
        .collect()
}

/// One goal's counts over the plays.
#[derive(Clone, Debug, Default, PartialEq)]
struct GoalCount {
    /// Plays the goal could be asked of.
    asked: usize,
    /// Of those, the plays that earn it or add to it.
    earn: usize,
}

/// What the study counts.
#[derive(Debug, Default)]
struct Study {
    found: usize,
    left_out: BTreeMap<Left, usize>,
    judged_again: usize,
    from_summary: usize,
    stale: usize,
    disagree: usize,
    autoplay: usize,
    cleared: usize,
    failed: usize,
    quit: usize,
    /// Played to the end, not failed, its life run out at some point.
    ran_out: usize,
    goals: BTreeMap<GoalId, GoalCount>,
    progress: Progress,
}

fn study(path: &Path, songs: &[PathBuf]) -> Study {
    let (found, kept) = read_plays(path);
    let wanted: HashSet<ChartDigest> = kept
        .iter()
        .filter_map(|(e, _)| serde_json::from_str::<PlayRecord>(&e.record).ok())
        .map(|r| r.chart.digest)
        .collect();
    let charts = charts_for(songs, &wanted);
    let mut s = Study {
        found,
        ..Study::default()
    };
    *s.left_out.entry(Left::Unreadable).or_default() += found - kept.len();
    let mut asked = Vec::new();
    for (entry, summary) in &kept {
        match kept_play(entry, summary.as_ref(), &charts) {
            Ok(a) => asked.push(a),
            Err(why) => *s.left_out.entry(why).or_default() += 1,
        }
    }
    tally(&mut s, asked);
    s
}

/// Counts the plays made goals' plays, and records them in their order.
fn tally(s: &mut Study, mut asked: Vec<Asked>) {
    let rules = Rules::launch();
    asked.sort_by(|a, b| a.time.total_cmp(&b.time));
    for a in &asked {
        match a.way {
            Way::JudgedAgain => s.judged_again += 1,
            Way::Summary => s.from_summary += 1,
        }
        s.stale += usize::from(a.stale);
        s.disagree += usize::from(a.disagrees);
        s.autoplay += usize::from(a.play.origin == Origin::Autoplay);
        s.cleared += usize::from(a.play.cleared);
        s.failed += usize::from(a.ended == Ending::Failed);
        s.quit += usize::from(a.ended == Ending::Quit);
        s.ran_out += usize::from(a.ran_out);
        for id in freeplay_goals(&rules) {
            let c = s.goals.entry(id).or_default();
            if id == GoalId::HoldStreak && !a.holds_known {
                continue;
            }
            c.asked += 1;
            c.earn += usize::from(check(&rules, rules.goal(id), &a.play).is_ok());
        }
        s.progress.record_play(&rules, &a.play);
    }
}

/// The study's report: counts alone.
fn report(s: &Study) -> String {
    let rules = Rules::launch();
    let mut out = String::new();
    let _ = writeln!(out, "plays found: {}", s.found);
    let read = s.judged_again + s.from_summary;
    let _ = writeln!(out, "plays made goals' plays: {read}");
    let _ = writeln!(
        out,
        "  judged again from the log (chart found): {}",
        s.judged_again
    );
    let _ = writeln!(
        out,
        "  from record, summary and timing (chart not found): {}",
        s.from_summary
    );
    let _ = writeln!(
        out,
        "    of which the summary an older judge's: {}",
        s.stale
    );
    let _ = writeln!(out, "  judged again unlike today's summary: {}", s.disagree);
    let _ = writeln!(out, "left out:");
    for why in Left::ALL {
        let _ = writeln!(
            out,
            "  {}: {}",
            why.name(),
            s.left_out.get(&why).copied().unwrap_or(0)
        );
    }
    let _ = writeln!(out, "autoplayed (never counts): {}", s.autoplay);
    let _ = writeln!(
        out,
        "imported plays: not told apart, counted as played here (one may earn the counting goals, not the skill goals, whose counts may be too high)"
    );
    let _ = writeln!(
        out,
        "cleared: {}; failed: {}; quit: {}; life ran out, played on: {}",
        s.cleared, s.failed, s.quit, s.ran_out
    );
    let _ = writeln!(out, "goal: asked, earn or add, progress at the end");
    for id in freeplay_goals(&rules) {
        let c = s.goals.get(&id).cloned().unwrap_or_default();
        let earned = if s.progress.earned.contains(&id) {
            "earned"
        } else {
            "not earned"
        };
        let count = match s.progress.count(&rules, id) {
            Some((have, need)) => format!(" ({have} of {need})"),
            None => String::new(),
        };
        let _ = writeln!(
            out,
            "  {}: {}, {}, {earned}{count}",
            id.id(),
            c.asked,
            c.earn
        );
    }
    out
}

// ---------------------------------------------------------------------
// Made-up plays, kept as the game keeps them.

/// How a made-up play is pressed.
#[derive(Copy, Clone, Debug, PartialEq)]
enum Press {
    /// Every note on time.
    Perfect,
    /// Nothing at all.
    Nothing,
    /// On time, but the first hold's head left alone.
    MissFirstHoldHead,
    /// On time, quit a third of the way in.
    Quit,
}

/// A made-up play: a bundled song's chart, its rules and options.
#[derive(Clone, Debug)]
struct Made {
    song: String,
    index: usize,
    rules: RulesetKey,
    options: PlayOptions,
    press: Press,
    autoplay: bool,
}

fn ddi_rules() -> RulesetKey {
    ddi::ruleset(&DdiOptions::default()).key()
}

fn made(song: &str, index: usize) -> Made {
    Made {
        song: song.to_string(),
        index,
        rules: ddi_rules(),
        options: PlayOptions::default(),
        press: Press::Perfect,
        autoplay: false,
    }
}

fn find_song<'a>(songs: &'a [(String, Song)], id: &str) -> &'a Song {
    &songs
        .iter()
        .find(|(s, _)| s == id)
        .expect("a bundled song")
        .1
}

/// The log `m` is pressed as, and the results it is judged to.
fn played(songs: &[(String, Song)], m: &Made) -> (PlayLog, Results) {
    let song = find_song(songs, &m.song);
    let player = Player::new(
        song,
        m.index,
        m.rules.build(&song.charts[m.index]),
        m.options,
    );
    let notes = player.judge().notes();
    let first_hold = notes
        .iter()
        .find(|n| n.judgeable && matches!(n.note.kind, NoteKind::HoldHead { .. }))
        .map(|n| (n.note.lane, n.seconds));
    let mut presses = match m.press {
        Press::Nothing => Vec::new(),
        _ => autoplay::script(notes, 0.0),
    };
    if m.press == Press::MissFirstHoldHead {
        presses.retain(|p| first_hold != Some((p.lane, p.press)));
    }
    let mut inputs = logged(&presses);
    let last = notes.iter().map(|n| n.end_seconds).fold(0.0, f64::max);
    let end = (m.press == Press::Quit).then_some(last / 3.0);
    if let Some(end) = end {
        inputs.retain(|i| i.time < end);
    }
    let log = PlayLog {
        start: 0.0,
        inputs,
        end,
        ..Default::default()
    };
    let results = replay(song, m.index, &m.rules, &m.options, &log);
    (log, results)
}

/// `m` played at `time`: its record, its log and its results.
fn ended(songs: &[(String, Song)], m: &Made, time: f64) -> (PlayRecord, PlayLog, Results) {
    let song = find_song(songs, &m.song);
    let (log, mut results) = played(songs, m);
    if m.autoplay {
        // As the play itself grades the game's own play.
        results.grade = ddi::bot_grade(&results.grade).to_string();
    }
    let ended = if results.quit {
        Ending::Quit
    } else if results.failed {
        Ending::Failed
    } else {
        Ending::Finished
    };
    let record = PlayRecord {
        settings: serde_json::json!({ "player": "Ada Example" }),
        ..made_up_record(
            chart_key(&m.song, song, m.index),
            &m.rules,
            m.options,
            ended,
            m.autoplay,
            time,
        )
    };
    (record, log, results)
}

/// Keeps `m` in `plays` (`Plays::record`), at `time`, asking no goal; its
/// id.
fn keep(plays: &Rc<Plays>, songs: &[(String, Song)], m: &Made, time: f64) -> String {
    let (record, log, results) = ended(songs, m, time);
    let id = play_id(time, time as u32);
    plays
        .record(id.clone(), &record, &log, &results, |r| r.unwrap())
        .unwrap();
    id
}

/// Plays `m` here as either shell does (`Plays::record_played`), at
/// `time`.
fn play_here(plays: &Rc<Plays>, songs: &[(String, Song)], m: &Made, time: f64) {
    let (record, log, results) = ended(songs, m, time);
    let id = play_id(time, time as u32);
    plays
        .record_played(id, &record, &log, &results, |_| ())
        .unwrap();
}

/// A history of its own over a store in memory, read.
fn history() -> (Rc<MemoryPlayStore>, Rc<Plays>) {
    let store = Rc::new(MemoryPlayStore::default());
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    (store, plays)
}

/// Everything `store` keeps, summaries included.
fn entries(store: &MemoryPlayStore) -> Vec<PlayEntry> {
    let out = Rc::new(std::cell::RefCell::new(Vec::new()));
    let into = out.clone();
    store.export(
        100,
        Box::new(move |batch| into.borrow_mut().extend(batch)),
        Box::new(|r| {
            r.unwrap();
        }),
    );
    out.take()
}

/// The bundled original Single charts of `song`: `(index, label)`.
fn originals(song: &str) -> Vec<(usize, ddi_chart::Difficulty)> {
    ddi_library::bundled_charts::charts()
        .iter()
        .filter(|c| c.song == song && c.layout == "dance-single" && c.derivation.is_none())
        .map(|c| (c.index, c.difficulty))
        .collect()
}

/// The bundled original Single chart with the most holds as played
/// plainly: `(song, index, holds)`.
fn most_holds(songs: &[(String, Song)]) -> (String, usize, u32) {
    let mut best = (String::new(), 0, 0);
    for (id, song) in songs {
        for (i, _) in originals(id) {
            let rules = ddi_rules().build(&song.charts[i]);
            let player = Player::new(song, i, rules, PlayOptions::default());
            let n = player.judge().hold_count();
            if n > best.2 {
                best = (id.clone(), i, n);
            }
        }
    }
    best
}

/// The made-up plays: each Freeplay goal earned by one of them, near
/// misses beside, and plays that never count.
fn made_up(songs: &[(String, Song)]) -> Vec<Made> {
    use ddi_chart::Difficulty as Label;
    let label = |song: &str, l: Label| {
        originals(song)
            .into_iter()
            .find(|c| c.1 == l)
            .map(|c| c.0)
            .expect("a chart of that label")
    };
    let a = "beatucada";
    let b = "into-my-dream";
    let c = "some-things-must";
    let d = "sweeteners";
    let easy_a = label(a, Label::Easy);
    let mut out = Vec::new();
    // Ten distinct charts, three songs, two charts of one: the counting
    // goals, a first clear, a combo of 100 and DDI's full combos (every
    // note on time at Normal timing).
    for song in [a, b, c] {
        for (i, _) in originals(song).into_iter().take(4) {
            out.push(made(song, i));
        }
    }
    // A chart under a second ruleset.
    out.push(Made {
        rules: presets::itg().key(),
        ..made(a, easy_a)
    });
    // The modifiers, each on an original chart.
    let with = |f: &dyn Fn(&mut PlayOptions)| {
        let mut m = made(d, label(d, Label::Beginner));
        f(&mut m.options);
        m
    };
    out.push(with(&|o| o.transform.turn = Turn::Mirror));
    out.push(with(&|o| o.scroll.reverse = true));
    out.push(with(&|o| o.appearance = Appearance::Hidden));
    out.push(with(&|o| o.appearance = Appearance::Sudden));
    out.push(with(&|o| o.appearance = Appearance::Stealth));
    // Up a level: an original Hard chart.
    out.push(made(d, label(d, Label::Hard)));
    // Hold On: every hold kept; and the same chart with one head missed.
    let (hs, hi, _) = most_holds(songs);
    out.push(made(&hs, hi));
    out.push(Made {
        press: Press::MissFirstHoldHead,
        ..made(&hs, hi)
    });
    // Never a clear: failed, quit, and the life run out under Fail: Off.
    out.push(Made {
        press: Press::Nothing,
        ..made(b, label(b, Label::Beginner))
    });
    out.push(Made {
        press: Press::Quit,
        ..made(b, label(b, Label::Easy))
    });
    let mut off = presets::itg().key();
    off.stepmania = StepManiaOptions {
        fail: FailType::Off,
        ..off.stepmania
    };
    out.push(Made {
        rules: off,
        press: Press::Nothing,
        ..made(d, label(d, Label::Medium))
    });
    // Autoplayed: kept, never counted.
    out.push(Made {
        autoplay: true,
        ..made(d, label(d, Label::Medium))
    });
    out
}

/// The made-up plays kept in a history of their own; the store.
fn keep_made_up(songs: &[(String, Song)]) -> Rc<MemoryPlayStore> {
    let (store, plays) = history();
    for (i, m) in made_up(songs).iter().enumerate() {
        keep(&plays, songs, m, 1_000_000.0 + 1_000.0 * i as f64);
    }
    store
}

fn all_bundled_charts() -> Charts {
    let mut charts = Charts::default();
    for (_, song) in bundled() {
        charts.add(song, None);
    }
    charts
}

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("achievements-kept-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// The goals' plays of the plays kept at `path`, both ways: judged again
/// (the bundled songs found) and from what they keep (no songs).
fn both_ways(path: &Path) -> (Vec<Asked>, Vec<Asked>) {
    let (found, kept) = read_plays(path);
    assert_eq!(found, kept.len(), "every play read back");
    let charts = all_bundled_charts();
    let none = Charts::default();
    let ask = |c: &Charts| {
        kept.iter()
            .map(|(e, s)| kept_play(e, s.as_ref(), c).unwrap())
            .collect::<Vec<_>>()
    };
    (ask(&charts), ask(&none))
}

fn progress_of(asked: &[Asked]) -> Progress {
    let rules = Rules::launch();
    let mut p = Progress::default();
    for a in asked {
        p.record_play(&rules, &a.play);
    }
    p
}

// ---------------------------------------------------------------------
// The awards.

/// A storage of its own (a new player's); what is stored outlives a run
/// ([`run`]).
fn new_player() -> Rc<MemoryStore> {
    let values = Rc::new(MemoryStore::default());
    storage::install(values.clone());
    values
}

/// A new run of the game over `values` and `store`.
fn run(values: &Rc<MemoryStore>, store: &Rc<MemoryPlayStore>) -> Rc<Plays> {
    storage::install(values.clone());
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    plays
}

/// The goals awarded as stored, with when, in their order.
fn awarded() -> Vec<(String, u64)> {
    let Some(text) = storage::get(Area::Local, KEY) else {
        return Vec::new();
    };
    let v: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["version"], 1);
    v["awarded"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            assert_eq!(a.as_object().unwrap().len(), 2);
            (
                a["id"].as_str().unwrap().to_string(),
                a["at"].as_u64().unwrap(),
            )
        })
        .collect()
}

fn awarded_ids() -> Vec<String> {
    awarded().into_iter().map(|(id, _)| id).collect()
}

/// What the records said was awarded, one string a record.
fn told(cap: &ddi_log::testing::Capture) -> Vec<String> {
    cap.records()
        .iter()
        .filter(|r| r.target == "ddi::achievements" && r.message == "goals awarded")
        .map(|r| r.field("goals").unwrap().to_string())
        .collect()
}

const EXPLORATION: [&str; 5] = [
    "FREEPLAY_CLEAR",
    "SONG_VARIETY",
    "SAME_SONG_VARIETY",
    "RULESET_VARIETY",
    "CHART_VARIETY",
];

/// A play under ITG's rules that goes on whatever its life does.
fn fail_off(m: Made) -> Made {
    let mut rules = presets::itg().key();
    rules.stepmania.fail = FailType::Off;
    Made { rules, ..m }
}

/// Every Freeplay goal is awarded once, at the play that earns it, and
/// told once; the same plays made again award nothing, in this run or the
/// next. Hidden and Sudden comes with the second of its two plays.
#[test]
fn every_goal_is_awarded_once_as_the_play_that_earns_it_ends() {
    let songs = bundled();
    let values = new_player();
    let store = Rc::new(MemoryPlayStore::default());
    let plays = run(&values, &store);
    let cap = ddi_log::testing::capture("debug");
    let all = made_up(&songs);
    for (i, m) in all.iter().enumerate() {
        let before = awarded();
        play_here(&plays, &songs, m, 1_000.0 * (i + 1) as f64);
        let after = awarded();
        // Added at the end, as of this play; nothing taken or moved.
        assert_eq!(after[..before.len()], before);
        let new = &after[before.len()..];
        assert!(new.iter().all(|a| a.1 == 1_000 * (i as u64 + 1)));
        let has = |id: &str| new.iter().any(|a| a.0 == id);
        let o = &m.options;
        for (id, earned) in [
            ("MIRROR_CLEAR", o.transform.turn == Turn::Mirror),
            ("REVERSE_CLEAR", o.scroll.reverse),
            ("STEALTH_CLEAR", o.appearance == Appearance::Stealth),
            ("HIDDEN_SUDDEN", o.appearance == Appearance::Sudden),
            ("FREEPLAY_CLEAR", i == 0),
            ("CHART_VARIETY", i == 9),
        ] {
            assert_eq!(has(id), earned, "{id} at play {i}");
        }
    }
    let mut ids = awarded_ids();
    let said: Vec<String> = told(&cap)
        .iter()
        .flat_map(|g| g.split(',').map(str::to_string).collect::<Vec<_>>())
        .collect();
    assert_eq!(said, ids);
    ids.sort();
    let mut every: Vec<_> = freeplay_goals(&Rules::launch())
        .iter()
        .map(|g| g.id().to_string())
        .collect();
    every.sort();
    assert_eq!(ids, every);
    // Again, and again in the next run.
    let kept = awarded();
    let records = told(&cap).len();
    for again in [plays, run(&values, &store)] {
        for (i, m) in all.iter().enumerate() {
            play_here(&again, &songs, m, 1_000_000.0 + 1_000.0 * i as f64);
        }
        assert_eq!(awarded(), kept);
        assert_eq!(told(&cap).len(), records);
    }
}

/// One play earning several goals awards them together: one record, the
/// catalog's order, one time.
#[test]
fn a_play_that_earns_several_goals_awards_them_together() {
    let songs = bundled();
    let values = new_player();
    let plays = run(&values, &Default::default());
    let cap = ddi_log::testing::capture("debug");
    let mut m = made("sweeteners", originals("sweeteners")[0].0);
    m.options.transform.turn = Turn::Mirror;
    m.options.scroll.reverse = true;
    play_here(&plays, &songs, &m, 5_000.0);
    let said = told(&cap);
    assert_eq!(said.len(), 1);
    assert!(
        said[0].starts_with("FREEPLAY_CLEAR,MIRROR_CLEAR,REVERSE_CLEAR,"),
        "{}",
        said[0]
    );
    assert!(awarded().iter().all(|a| a.1 == 5_000));
    // The record: the ids and nothing else.
    let records = cap.records();
    let r = records
        .iter()
        .find(|r| r.target == "ddi::achievements")
        .unwrap();
    assert_eq!(r.level, ddi_log::Level::Debug);
    assert_eq!(r.fields.len(), 1);
}

/// The game's own play, a quit and a failed play earn nothing, nor does
/// one whose life ran out under Fail: Off.
#[test]
fn a_play_that_is_no_clear_or_not_the_players_awards_nothing() {
    let songs = bundled();
    let values = new_player();
    let store = Rc::new(MemoryPlayStore::default());
    let plays = run(&values, &store);
    let a = made("beatucada", originals("beatucada")[0].0);
    for (i, m) in [
        Made {
            autoplay: true,
            ..a.clone()
        },
        Made {
            press: Press::Quit,
            ..a.clone()
        },
        Made {
            press: Press::Nothing,
            ..a.clone()
        },
        fail_off(Made {
            press: Press::Nothing,
            ..a.clone()
        }),
    ]
    .iter()
    .enumerate()
    {
        play_here(&plays, &songs, m, 1_000.0 * (i + 1) as f64);
        assert_eq!(storage::get(Area::Local, KEY), None, "play {i}");
    }
    assert_eq!(store.len(), 4, "all four kept");
}

/// Holds (or rolls) of a beat, one every second beat, and shocks between
/// them (a mine in every lane), in a song of a beat a second.
struct Holds {
    layout: &'static str,
    lanes: u8,
    rolls: bool,
    holds: i64,
    shocks: i64,
}

impl Holds {
    fn of(layout: &'static str, lanes: u8, holds: i64, shocks: i64) -> Holds {
        Holds {
            layout,
            lanes,
            rolls: false,
            holds,
            shocks,
        }
    }

    /// Hold `i`'s lane and the second of its head, a turn aside.
    fn head(&self, i: i64) -> (u8, f64) {
        ((i % i64::from(self.lanes)) as u8, (2 * i + 1) as f64)
    }

    /// The song: the holds, a second and a half after the last of them the
    /// shocks, two seconds apart, and a tap at the end.
    fn song(&self) -> Song {
        let at = ddi_chart::Tick::from_beats;
        let mut notes = Vec::new();
        for i in 0..self.holds {
            let (lane, beat) = self.head(i);
            let (from, end) = (at(beat as i64), at(beat as i64 + 1));
            let kind = if self.rolls {
                NoteKind::RollHead { end }
            } else {
                NoteKind::HoldHead { end }
            };
            notes.push(ddi_chart::Note::new(from, lane, kind));
        }
        for i in 0..self.shocks {
            let beat = at(2 * (self.holds + i) + 1);
            notes.extend((0..self.lanes).map(|l| ddi_chart::Note::new(beat, l, NoteKind::Mine)));
        }
        let end = at(2 * (self.holds + self.shocks) + 1);
        notes.push(ddi_chart::Note::new(end, 0, NoteKind::Tap));
        Song::generated(
            "Holds",
            ddi_chart::TimingMap::constant(60.0, 0.0),
            ddi_chart::Chart::plain(self.layout, ddi_chart::Difficulty::Medium, 5, notes),
            "test",
        )
    }
}

/// Plays `song`'s chart on a live player under the preset `rules` (its
/// holds as the chart's own game keeps them: Pump's ticked), a frame every
/// 10 ms, as the autoplayer would but for what `change` makes of its
/// presses, from second `from` to its end, and keeps it as either shell
/// does; its results.
fn play_live(
    song: &Song,
    rules: &str,
    options: PlayOptions,
    from: f64,
    change: impl FnOnce(&mut Vec<autoplay::Press>),
) -> Results {
    use ddi_platform::{ClockSample, HostTime};
    let mode = match rules {
        "danoni" => presets::RulesetMode::AllDanoni,
        _ => presets::RulesetMode::AllStepMania,
    };
    let ruleset = presets::for_chart(
        mode,
        rules,
        &Default::default(),
        presets::HoldStyle::ByGame,
        &song.charts[0],
    );
    let rules = &ruleset.key();
    let mut player = Player::new(song, 0, ruleset, options);
    let mut presses = autoplay::script(player.judge().notes(), 0.0);
    change(&mut presses);
    let edges = logged(&presses);
    let mut edges = edges.iter().peekable();
    player.clock_sample(ClockSample {
        context_time: 0.0,
        host_time: HostTime(0.0),
        output_latency: 0.0,
    });
    player.start(from, from);
    let mut frame = 0;
    while !player.finished() {
        let now = f64::from(frame) / 100.0;
        assert!(now < 600.0, "never ends");
        while let Some(e) = edges.next_if(|e| e.time <= now) {
            player.input(ddi_engine::InputEvent {
                lane: e.lane,
                pressed: e.pressed,
                host_time: HostTime(e.time),
            });
        }
        player.update(HostTime(now));
        frame += 1;
    }
    let results = player.results();
    let record = made_up_record(
        chart_key("made-up", song, 0),
        rules,
        options,
        Ending::Finished,
        false,
        1_000.0,
    );
    let plays = run(&new_player(), &Default::default());
    plays
        .record_played(play_id(1_000.0, 1), &record, player.log(), &results, |r| {
            r.unwrap()
        })
        .unwrap();
    assert!(!results.failed);
    assert_eq!(awarded_ids()[0], "FREEPLAY_CLEAR");
    results
}

/// Whether the play just made ([`play_live`]) was awarded Hold On.
fn held_on() -> bool {
    awarded_ids().iter().any(|i| i == "HOLD_STREAK")
}

/// A shock avoided scores as a hold kept and one stepped on as a hold let
/// go, and Hold On takes them for neither: ten shocks are no holds, one
/// does not stand in for a tenth hold, and stepping on one drops none.
#[test]
fn a_shock_is_no_hold_for_hold_on() {
    let play = |holds, shocks, change: &dyn Fn(&Holds, &mut Vec<autoplay::Press>)| {
        let h = Holds::of("dance-single", 4, holds, shocks);
        let r = play_live(&h.song(), "ddr-a", PlayOptions::default(), 0.0, |p| {
            change(&h, p)
        });
        (r.tally.held, r.tally.let_go, held_on())
    };
    let on_time = |_: &Holds, _: &mut Vec<autoplay::Press>| ();
    assert_eq!(play(0, 10, &on_time), (10, 0, false));
    assert_eq!(play(9, 1, &on_time), (10, 0, false));
    assert_eq!(play(10, 1, &on_time), (11, 0, true));
    let on_the_shock = |h: &Holds, p: &mut Vec<autoplay::Press>| {
        let at = h.head(h.holds).1;
        p.push(autoplay::Press {
            press: at,
            release: at + 0.05,
            lane: 2,
        });
    };
    assert_eq!(play(10, 1, &on_the_shock), (10, 1, true));
    // An avoided shock hides no missed head.
    let miss_one = |h: &Holds, p: &mut Vec<autoplay::Press>| {
        let first = h.head(0);
        p.retain(|p| (p.lane, p.press) != first);
    };
    assert_eq!(play(11, 1, &miss_one), (11, 0, false));
}

/// A ticked hold (Pump's) taken after its head was missed and before its
/// first checkpoint is kept by its rules, and is no hold for Hold On,
/// whose start must be hit.
#[test]
fn a_ticked_hold_whose_head_was_missed_is_no_hold_for_hold_on() {
    let late = |by: f64| {
        let h = Holds::of("pump-single", 5, 11, 0);
        let r = play_live(&h.song(), "itg", PlayOptions::default(), 0.0, |p| {
            let first = p.iter_mut().find(|p| (p.lane, p.press) == h.head(0));
            first.unwrap().press += by;
        });
        assert_eq!((r.tally.held, r.tally.let_go), (11, 0));
        assert!(r.tally.checkpoint_hit > 0);
        assert_eq!(r.tally.checkpoint_miss, 0);
        (r.tally.count(ddi_engine::Judgement::Miss), held_on())
    };
    assert_eq!(late(0.0), (0, true));
    // Late, and hit.
    assert_eq!(late(0.1), (0, true));
    assert_eq!(late(0.2), (1, false));
}

/// Hold On under each way holds are kept: every one kept, its head hit
/// late or not, under a turn too, earns it, rolls as holds; one head
/// missed or one let go does not, nor do nine.
#[test]
fn hold_on_is_ten_holds_whose_start_was_hit_under_every_ruleset() {
    let mut cases = Vec::new();
    for id in ["ddi", "itg", "sm5", "ddr-a", "danoni"] {
        cases.push((id, "dance-single", 4, false));
        cases.push((id, "dance-single", 4, true));
        cases.push((id, "pump-single", 5, false));
        cases.push((id, "pump-single", 5, true));
    }
    for (id, layout, lanes, rolls) in cases {
        let of = |holds| Holds {
            rolls,
            ..Holds::of(layout, lanes, holds, 0)
        };
        let play = |holds, turn, change: &dyn Fn(&mut Vec<autoplay::Press>)| {
            let mut options = PlayOptions::default();
            options.transform.turn = turn;
            play_live(&of(holds).song(), id, options, 0.0, change);
            held_on()
        };
        // The presses of the eleventh hold, the life full by then.
        let last = |p: &autoplay::Press| p.press > 20.5 && p.press < 22.5;
        let said = format!("{id} {layout} rolls {rolls}");
        assert!(play(10, Turn::Off, &|_| ()), "{said}");
        assert!(play(10, Turn::Mirror, &|_| ()), "{said} mirrored");
        assert!(!play(9, Turn::Off, &|_| ()), "{said} nine");
        let late = |p: &mut Vec<autoplay::Press>| p[0].press += 0.04;
        assert!(play(10, Turn::Off, &late), "{said} a late head");
        let missed = |p: &mut Vec<autoplay::Press>| p.retain(|p| !last(p));
        assert!(!play(11, Turn::Off, &missed), "{said} a missed head");
        let let_go = |p: &mut Vec<autoplay::Press>| {
            let i = p.iter().position(last).unwrap();
            let head = autoplay::Press {
                release: p[i].press + 0.05,
                ..p[i]
            };
            p.retain(|p| !last(p));
            p.insert(i, head);
        };
        assert!(!play(11, Turn::Off, &let_go), "{said} let go");
    }
}

/// The holds a play has nothing to do with are none of Hold On's, kept or
/// missed: one in a fake segment, and one before where the play started.
#[test]
fn a_hold_never_judged_is_none_of_hold_on_s() {
    let play = |holds, fake: bool, from| {
        let mut song = Holds::of("dance-single", 4, holds, 0).song();
        if fake {
            song.timing.fakes.push(ddi_chart::FakeSegment {
                tick: ddi_chart::Tick::from_beat_f64(0.5),
                length: ddi_chart::Tick::from_beats(1),
            });
        }
        let r = play_live(&song, "ddi", PlayOptions::default(), from, |p| {
            p.retain(|p| p.press >= from);
        });
        (r.tally.held, held_on())
    };
    assert_eq!(play(11, true, 0.0), (10, true));
    assert_eq!(play(10, true, 0.0), (9, false));
    assert_eq!(play(11, false, 2.5), (10, true));
    assert_eq!(play(10, false, 2.5), (9, false));
}

/// `song`'s first original chart, cleared as `look`.
fn looked(song: &str, look: Appearance) -> Made {
    let mut m = made(song, originals(song)[0].0);
    m.options.appearance = look;
    m
}

/// The value the awards are kept in; null where nothing is.
fn stored() -> serde_json::Value {
    storage::get(Area::Local, KEY).map_or(serde_json::Value::Null, |t| {
        serde_json::from_str(&t).unwrap()
    })
}

/// How many charts are kept as cleared with Hidden, and with Sudden.
fn halves() -> (usize, usize) {
    let v = stored();
    let half = |name: &str| v["hidden_sudden"][name].as_array().map_or(0, Vec::len);
    (half("hidden"), half("sudden"))
}

fn has_hidden_sudden() -> bool {
    awarded_ids().iter().any(|i| i == "HIDDEN_SUDDEN")
}

/// Hidden and Sudden is earned by two plays of a chart, in either order,
/// as the second ends. The first is kept as a half, whatever becomes of
/// the play: removed, the history forgotten, the game started again. It is
/// no award, and never told.
#[test]
fn hidden_and_sudden_is_earned_by_two_plays() {
    use Appearance::{Hidden, Sudden, Visible};
    let songs = bundled();
    let (a, b) = ("beatucada", "into-my-dream");
    let said = |cap: &ddi_log::testing::Capture| {
        let records = cap.records();
        let ours = records.iter().filter(|r| r.target == "ddi::achievements");
        ours.count()
    };
    for (first, second, half) in [(Hidden, Sudden, (1, 0)), (Sudden, Hidden, (0, 1))] {
        for forgotten in [false, true] {
            let values = new_player();
            let store = Rc::new(MemoryPlayStore::default());
            let plays = run(&values, &store);
            let cap = ddi_log::testing::capture("debug");
            // What the two charts earn plainly, first.
            play_here(&plays, &songs, &looked(a, Visible), 100.0);
            play_here(&plays, &songs, &looked(b, Visible), 200.0);
            assert!(stored()["hidden_sudden"].is_null());
            let ids = awarded_ids();
            let records = said(&cap);
            play_here(&plays, &songs, &looked(a, first), 1_000.0);
            assert_eq!(halves(), half);
            // The same half again changes nothing.
            let kept = stored();
            play_here(&plays, &songs, &looked(a, first), 2_000.0);
            assert_eq!(stored(), kept);
            // Another chart's other half does not go with it.
            play_here(&plays, &songs, &looked(b, second), 3_000.0);
            assert_eq!(halves(), (1, 1));
            assert_eq!(awarded_ids(), ids);
            assert_eq!(said(&cap), records, "a half is not told");
            if forgotten {
                plays.remove_all(|r| r.unwrap());
            }
            let plays = run(&values, &store);
            assert_eq!(plays.history().is_empty(), forgotten);
            assert_eq!(halves(), (1, 1));
            play_here(&plays, &songs, &looked(a, second), 4_000.0);
            let hs = ("HIDDEN_SUDDEN".to_string(), 4_000);
            assert_eq!(awarded().iter().filter(|a| **a == hs).count(), 1);
            assert_eq!(told(&cap).last().unwrap(), "HIDDEN_SUDDEN");
            // Awarded, there is nothing left to remember.
            let kept = stored();
            let more = looked("some-things-must", first);
            play_here(&plays, &songs, &more, 5_000.0);
            assert_eq!(stored()["hidden_sudden"], kept["hidden_sudden"]);
        }
    }
}

/// Both at once are both halves.
#[test]
fn hidden_and_sudden_at_once_earns_it_alone() {
    let songs = bundled();
    let plays = run(&new_player(), &Default::default());
    let both = looked("beatucada", Appearance::HiddenSudden);
    play_here(&plays, &songs, &both, 1_000.0);
    assert!(has_hidden_sudden());
}

/// A play that does not meet the goal's other conditions is no half: a
/// failed one, one whose life ran out, a quit, an assisted one, the
/// game's own, and one brought in, before or between the others.
#[test]
fn only_a_play_that_meets_the_goal_is_a_half() {
    let songs = bundled();
    let hidden = looked("beatucada", Appearance::Hidden);
    let sudden = looked("beatucada", Appearance::Sudden);
    let press = |press| Made {
        press,
        ..hidden.clone()
    };
    let mut assisted = hidden.clone();
    assisted.options.transform.no_holds = true;
    let mut plain = hidden.clone();
    plain.options.appearance = Appearance::Visible;
    let import = |plays: &Rc<Plays>, m: &Made| {
        let (store, other) = history();
        keep(&other, &songs, m, 500.0);
        let mut import = PlayImport::new(Vec::new());
        import.push(ddi_ui::state::history::export_lines(&entries(&store)).as_bytes());
        import.finish();
        plays.import(import.take(), |r| assert_eq!(r.unwrap(), (1, 0)));
    };
    for no_half in [
        press(Press::Nothing),
        fail_off(press(Press::Nothing)),
        press(Press::Quit),
        assisted,
        Made {
            autoplay: true,
            ..hidden.clone()
        },
        plain,
    ] {
        let plays = run(&new_player(), &Default::default());
        play_here(&plays, &songs, &no_half, 1_000.0);
        assert!(stored()["hidden_sudden"].is_null(), "{no_half:?}");
        play_here(&plays, &songs, &sudden, 2_000.0);
        assert_eq!(halves(), (0, 1));
        assert!(!has_hidden_sudden(), "{no_half:?}");
    }
    let plays = run(&new_player(), &Default::default());
    play_here(&plays, &songs, &sudden, 1_000.0);
    import(&plays, &hidden);
    play_here(&plays, &songs, &sudden, 2_000.0);
    assert_eq!(halves(), (0, 1));
    assert!(!has_hidden_sudden());
    // Its own second half, the import between them.
    play_here(&plays, &songs, &hidden, 3_000.0);
    assert!(has_hidden_sudden());
}

/// The halves beside what is stored already: a list written before there
/// were any reads and gains them; what is there and not known stays, in
/// the halves too; and where they do not read they are left as they are,
/// and the goals awarded all the same.
#[test]
fn the_halves_are_added_to_what_is_stored() {
    let songs = bundled();
    let hidden = looked("beatucada", Appearance::Hidden);
    let sudden = looked("beatucada", Appearance::Sudden);
    let song = find_song(&songs, "beatucada");
    let chart = chart_key("beatucada", song, hidden.index)
        .digest
        .to_string();
    let every: Vec<_> = Rules::launch()
        .goals()
        .iter()
        .filter(|g| g.id != GoalId::HiddenSudden)
        .map(|g| serde_json::json!({"id": g.id.id(), "at": 5}))
        .collect();
    let list = |halves: Option<serde_json::Value>| {
        let mut v = serde_json::json!({"version": 1, "awarded": every, "later": [7]});
        if let Some(h) = halves {
            v["hidden_sudden"] = h;
        }
        v
    };
    let after = |stored_before: &serde_json::Value, m: &Made| {
        let plays = run(&new_player(), &Default::default());
        storage::set(Area::Local, KEY, &stored_before.to_string()).unwrap();
        play_here(&plays, &songs, m, 9_000.0);
        stored()
    };
    let with_award = |mut v: serde_json::Value| {
        let award = serde_json::json!({"id": "HIDDEN_SUDDEN", "at": 9_000});
        v["awarded"].as_array_mut().unwrap().push(award);
        v
    };
    let hidden_kept = list(Some(serde_json::json!({"hidden": [&chart], "sudden": []})));
    assert_eq!(after(&list(None), &hidden), hidden_kept);
    let both = serde_json::json!({"hidden": [&chart], "sudden": [&chart]});
    assert_eq!(after(&hidden_kept, &sudden), with_award(list(Some(both))));
    // Unknown entries and another half.
    let odd = |sudden: serde_json::Value| {
        let h = serde_json::json!({"hidden": ["x", 7, &chart], "tilted": ["y"], "sudden": sudden});
        list(Some(h))
    };
    assert_eq!(
        after(&odd(serde_json::json!([null])), &sudden),
        with_award(odd(serde_json::json!([null, &chart])))
    );
    // Halves that do not read.
    for h in [
        serde_json::json!([1]),
        serde_json::json!({"hidden": 3, "sudden": 4}),
    ] {
        let broken = list(Some(h));
        assert_eq!(after(&broken, &hidden), broken);
        let both = looked("beatucada", Appearance::HiddenSudden);
        assert_eq!(after(&broken, &both), with_award(broken));
    }
}

/// Plays brought in award nothing as they come. The next play made here
/// that reaches its results, even a failed one, awards the exploration
/// goals they count toward, and none of the modifiers' or the skill's.
#[test]
fn imported_plays_count_for_the_exploration_goals_at_the_next_play() {
    let songs = bundled();
    let export = ddi_ui::state::history::export_lines(&entries(&keep_made_up(&songs)));
    for judged_again in [false, true] {
        let values = new_player();
        let store = Rc::new(MemoryPlayStore::default());
        let plays = run(&values, &store);
        let mut import = PlayImport::new(Vec::new());
        import.push(export.as_bytes());
        import.finish();
        plays.import(import.take(), |r| assert!(r.unwrap().0 > 20));
        if judged_again {
            // In the background, and a restart: still nothing.
            for (id, song) in &songs {
                let song = Rc::new(song.clone());
                while plays.history().has_stale(id) {
                    plays.rework_song(id, song.clone(), 8, |r| assert!(r.unwrap() > 0));
                }
            }
            run(&values, &store);
        }
        assert_eq!(storage::get(Area::Local, KEY), None);
        let m = made("beatucada", originals("beatucada")[0].0);
        // The game's own play and a quit are no occasion.
        for press in [Press::Perfect, Press::Quit] {
            let m = Made {
                autoplay: press == Press::Perfect,
                press,
                ..m.clone()
            };
            play_here(&plays, &songs, &m, 8_000_000.0);
            assert_eq!(storage::get(Area::Local, KEY), None);
        }
        let failed = Made {
            press: Press::Nothing,
            ..m.clone()
        };
        play_here(&plays, &songs, &failed, 9_000_000.0);
        assert_eq!(awarded_ids(), EXPLORATION);
        // A play made here earns what it earns.
        let mut mirror = m;
        mirror.options.transform.turn = Turn::Mirror;
        play_here(&plays, &songs, &mirror, 9_100_000.0);
        let ids = awarded_ids();
        assert_eq!(ids[5], "MIRROR_CLEAR");
        assert!(!ids.iter().any(|i| i == "REVERSE_CLEAR"));
        assert!(!ids.iter().any(|i| i == "HIDDEN_SUDDEN"));
    }
}

/// Nothing is taken back: the history forgotten and judged again leave the
/// list as it is, and what was awarded is not awarded again.
#[test]
fn what_was_awarded_outlives_its_plays() {
    let songs = bundled();
    let values = new_player();
    let store = Rc::new(MemoryPlayStore::default());
    let plays = run(&values, &store);
    let m = made("beatucada", originals("beatucada")[0].0);
    play_here(&plays, &songs, &m, 1_000.0);
    let stored = storage::get(Area::Local, KEY);
    assert!(stored.is_some());
    plays.rejudge(&Settings::default().rules(), None, |r| r.unwrap());
    let song = Rc::new(find_song(&songs, &m.song).clone());
    plays.rework_song(&m.song, song, 8, |r| assert_eq!(r.unwrap(), 1));
    assert_eq!(storage::get(Area::Local, KEY), stored);
    plays.remove_all(|r| r.unwrap());
    assert_eq!(storage::get(Area::Local, KEY), stored);
    let plays = run(&values, &store);
    assert!(plays.history().is_empty());
    play_here(&plays, &songs, &m, 2_000.0);
    assert_eq!(storage::get(Area::Local, KEY), stored);
    // A second song starts the count from the plays there are.
    play_here(
        &plays,
        &songs,
        &made("into-my-dream", originals("into-my-dream")[0].0),
        3_000.0,
    );
    assert!(!awarded_ids().iter().any(|i| i == "SONG_VARIETY"));
}

/// A play the store could not keep reaches its results, and is awarded
/// what it earned.
#[test]
fn a_play_that_was_not_kept_is_awarded_all_the_same() {
    let songs = bundled();
    let values = new_player();
    let store = Rc::new(MemoryPlayStore::default());
    let plays = run(&values, &store);
    store.failing.set(true);
    let mut m = made("beatucada", originals("beatucada")[0].0);
    m.options.scroll.reverse = true;
    play_here(&plays, &songs, &m, 1_000.0);
    assert!(plays.history().is_empty());
    assert_eq!(awarded_ids()[..2], ["FREEPLAY_CLEAR", "REVERSE_CLEAR"]);
}

/// A store of plays that counts those it reads whole.
#[derive(Default)]
struct Counted {
    plays: MemoryPlayStore,
    read: std::cell::Cell<usize>,
}

impl PlayStore for Counted {
    fn append(&self, entry: PlayEntry, done: Reply<()>) {
        self.plays.append(entry, done)
    }
    fn summaries(&self, done: Reply<Vec<(String, Option<String>)>>) {
        self.plays.summaries(done)
    }
    fn records(&self, ids: Vec<String>, done: Reply<Vec<PlayEntry>>) {
        self.read.set(self.read.get() + ids.len());
        self.plays.records(ids, done)
    }
    fn replace_summaries(&self, summaries: Vec<(String, String)>, done: Reply<()>) {
        self.plays.replace_summaries(summaries, done)
    }
    fn remove(&self, ids: Vec<String>, done: Reply<()>) {
        self.plays.remove(ids, done)
    }
    fn export(&self, batch: usize, each: Box<dyn FnMut(Vec<PlayEntry>)>, done: Reply<usize>) {
        self.plays.export(batch, each, done)
    }
}

/// A kept play whose summary calls it a clear counts only if its life did
/// not run out. Where its rules fail such a play its summary says so;
/// under Fail: Off its timing is read, a few plays as a play ends, and
/// only where they could earn a goal.
#[test]
fn a_kept_play_whose_life_ran_out_counts_for_nothing() {
    let songs = bundled();
    let store = Rc::new(Counted::default());
    let start = |values: &Rc<MemoryStore>| {
        storage::install(values.clone());
        let plays = Plays::new(store.clone());
        plays.load(|r| r.unwrap());
        plays
    };
    let values = new_player();
    let first = |song: &str| fail_off(made(song, originals(song)[0].0));
    let out = |song: &str| Made {
        press: Press::Nothing,
        ..first(song)
    };
    // In one run: what the plays made here came to is known, none read.
    let plays = start(&values);
    play_here(&plays, &songs, &out("into-my-dream"), 1_000.0);
    play_here(&plays, &songs, &first("beatucada"), 2_000.0);
    play_here(&plays, &songs, &out("some-things-must"), 3_000.0);
    assert!(!awarded_ids().iter().any(|i| i == "SONG_VARIETY"));
    assert_eq!(store.read.get(), 0);
    // The next run: three songs, if the two kept plays that ran out were
    // clears. They are read, once, and are not.
    let plays = start(&values);
    play_here(&plays, &songs, &first("sweeteners"), 4_000.0);
    assert_eq!(store.read.get(), 3);
    assert!(!awarded_ids().iter().any(|i| i == "SONG_VARIETY"));
    play_here(&plays, &songs, &first("sweeteners"), 5_000.0);
    assert_eq!(store.read.get(), 3);
    // Two of them cleared after all, by other plays: in the next run
    // read again and counted, as the play that ended.
    keep(&plays, &songs, &first("into-my-dream"), 6_000.0);
    let plays = start(&values);
    assert!(!awarded_ids().iter().any(|i| i == "SONG_VARIETY"));
    play_here(&plays, &songs, &out("sweeteners"), 7_000.0);
    let all = awarded();
    assert_eq!(all.last(), Some(&("SONG_VARIETY".to_string(), 7_000)));
}

/// What the kept life says of a play that went on under Fail: Off or Fail
/// at end is what the play itself says, under every gauge: its life
/// reached 0 exactly where the gauge failed.
#[test]
fn the_kept_life_reaches_zero_where_the_gauge_failed() {
    use ddi_engine::rules::ddr::DdrGauge;
    let songs = bundled();
    let index = originals("sweeteners")[0].0;
    let (mut failed, mut held) = (0, 0);
    for rules in presets::all().into_iter().filter(|r| r.is_stepmania()) {
        for fail in [FailType::Off, FailType::EndOfSong] {
            let gauge = |gauge| StepManiaOptions {
                fail,
                gauge,
                ..Default::default()
            };
            let battery = StepManiaOptions {
                life_type: LifeType::Battery,
                ..gauge(DdrGauge::Normal)
            };
            for options in DdrGauge::ALL.map(gauge).into_iter().chain([battery]) {
                let mut key = rules.key();
                key.stepmania = options;
                for press in [Press::Nothing, Press::MissFirstHoldHead, Press::Perfect] {
                    let m = Made {
                        rules: key.clone(),
                        press,
                        ..made("sweeteners", index)
                    };
                    let (_, results) = played(&songs, &m);
                    let kept = PlayTiming::decode(&PlayTiming::from_results(&results).encode());
                    let zero = kept.unwrap().life.iter().any(|l| l[1] <= 0.0);
                    assert_eq!(
                        zero,
                        results.gauge_failed_at.is_some(),
                        "{} {options:?} {press:?}",
                        key.id
                    );
                    *(if zero { &mut failed } else { &mut held }) += 1;
                }
            }
        }
    }
    assert!(failed > 50 && held > 50, "{failed} {held}");
}

/// However many plays are to be read, a play's end reads at most four.
#[test]
fn a_plays_end_reads_a_few_kept_plays_at_most() {
    let songs = bundled();
    let store = Rc::new(Counted::default());
    let values = new_player();
    let plays = Plays::new(store.clone());
    let mut n = 0;
    for song in ["beatucada", "into-my-dream", "some-things-must"] {
        for (i, _) in originals(song).into_iter().take(4) {
            n += 1;
            keep(&plays, &songs, &fail_off(made(song, i)), 1_000.0 * n as f64);
        }
    }
    storage::install(values);
    let plays = Plays::new(store.clone());
    plays.load(|r| r.unwrap());
    let failed = Made {
        press: Press::Nothing,
        ..made("sweeteners", originals("sweeteners")[0].0)
    };
    let mut ends = 0;
    while !awarded_ids().iter().any(|i| i == "CHART_VARIETY") {
        let before = store.read.get();
        ends += 1;
        play_here(&plays, &songs, &failed, 100_000.0 * ends as f64);
        assert!(store.read.get() - before <= 4);
        assert!(ends <= 3, "{:?}", awarded_ids());
    }
    // Twelve kept clears: ten charts counted once three ends read them.
    assert_eq!((ends, store.read.get()), (3, 12));
}

/// What another build wrote in the list is written back as it was: a goal
/// this one has not, fields it does not know.
#[test]
fn what_the_list_holds_that_this_build_does_not_know_is_kept() {
    let songs = bundled();
    let values = new_player();
    let plays = run(&values, &Default::default());
    let list = r#"{"version":1,"later":[7],"awarded":[{"id":"A_LATER_GOAL","at":5,"by":"x"},{"id":"FREEPLAY_CLEAR","at":6},3],"hidden_sudden":{"hidden":["x"]}}"#;
    storage::set(Area::Local, KEY, list).unwrap();
    let mut m = made("beatucada", originals("beatucada")[0].0);
    m.options.transform.turn = Turn::Mirror;
    play_here(&plays, &songs, &m, 9_000.0);
    let read = |t: &str| serde_json::from_str::<serde_json::Value>(t).unwrap();
    let mut now = read(&storage::get(Area::Local, KEY).unwrap());
    let was = read(list);
    let new = now["awarded"].as_array_mut().unwrap().split_off(3);
    assert_eq!(now, was);
    assert_eq!(
        new[0],
        serde_json::json!({"id": "MIRROR_CLEAR", "at": 9000})
    );
    assert!(new.iter().all(|a| a["id"] != "FREEPLAY_CLEAR"));
}

/// A list that does not read, or a later version's, is never written over,
/// and nothing is awarded beside it.
#[test]
fn a_list_that_does_not_read_is_left_as_it_is() {
    let songs = bundled();
    let m = looked("beatucada", Appearance::Hidden);
    for list in [
        "{nope",
        "[]",
        "{}",
        r#"{"version":0,"awarded":[]}"#,
        r#"{"version":1}"#,
        r#"{"version":1,"awarded":{}}"#,
        r#"{"version":2,"awarded":[]}"#,
    ] {
        let values = new_player();
        let plays = run(&values, &Default::default());
        let cap = ddi_log::testing::capture("debug");
        storage::set(Area::Local, KEY, list).unwrap();
        play_here(&plays, &songs, &m, 1_000.0);
        assert_eq!(storage::get(Area::Local, KEY).as_deref(), Some(list));
        assert!(told(&cap).is_empty());
        assert_eq!(plays.history().len(), 1, "the play is kept");
    }
}

/// Storage that is full for now: what is written is refused, and kept in
/// memory all the same where `keeps` (as desktop's store does), else what
/// was there stays (the browser's).
struct Full {
    values: MemoryStore,
    full: Cell<bool>,
    keeps: bool,
}

impl Full {
    fn install(keeps: bool) -> Rc<Full> {
        let store = Rc::new(Full {
            values: MemoryStore::default(),
            full: Cell::new(true),
            keeps,
        });
        storage::install(store.clone());
        store
    }
}

impl Store for Full {
    fn get(&self, area: Area, key: &str) -> Option<String> {
        self.values.get(area, key)
    }
    fn set(&self, area: Area, key: &str, value: &str) -> Result<(), String> {
        if !self.full.get() || self.keeps {
            self.values.set(area, key, value)?;
        }
        if self.full.get() {
            return Err("full".into());
        }
        Ok(())
    }
    fn remove(&self, area: Area, key: &str) {
        self.values.remove(area, key);
    }
}

/// An award the store refuses is not told, and not lost: it is held for
/// the run and awarded, as of the play that earned it, at the next play's
/// end that the store takes it, and told then, once. (A store that says
/// yes has only taken it: desktop's thread writes after that.)
#[test]
fn an_award_is_taken_by_the_store_before_it_is_told() {
    let songs = bundled();
    let store = Full::install(false);
    let plays = Plays::new(Rc::new(MemoryPlayStore::default()));
    plays.load(|r| r.unwrap());
    let cap = ddi_log::testing::capture("debug");
    let plain = made("beatucada", originals("beatucada")[0].0);
    let mut mirrored = plain.clone();
    mirrored.options.transform.turn = Turn::Mirror;
    // A goal of one play, which nothing but that play tells; then a play
    // that earns nothing new, the storage still full.
    play_here(&plays, &songs, &mirrored, 1_000.0);
    play_here(&plays, &songs, &plain, 2_000.0);
    assert!(told(&cap).is_empty() && awarded().is_empty());
    store.full.set(false);
    play_here(&plays, &songs, &plain, 3_000.0);
    let all = awarded();
    assert!(all.contains(&("MIRROR_CLEAR".into(), 1_000)), "{all:?}");
    assert!(all.contains(&("FREEPLAY_CLEAR".into(), 1_000)), "{all:?}");
    let ids = awarded_ids();
    assert_eq!(told(&cap), [ids.join(",")]);
    assert_eq!(ids.iter().collect::<HashSet<_>>().len(), ids.len());
    // Nothing is held any more: not awarded or told again.
    for time in [4_000.0, 5_000.0] {
        play_here(&plays, &songs, &mirrored, time);
    }
    assert_eq!((awarded(), told(&cap).len()), (all, 1));
}

/// A half of Hidden and Sudden the store refuses is held the same: the
/// other half earns the goal, whether the storage takes it by then or only
/// at a later play's end.
#[test]
fn a_half_the_store_refused_is_not_lost() {
    use Appearance::{Hidden, Sudden, Visible};
    let songs = bundled();
    for freed_after in [1, 2] {
        let store = Full::install(false);
        let plays = Plays::new(Rc::new(MemoryPlayStore::default()));
        plays.load(|r| r.unwrap());
        for (i, look) in [Hidden, Sudden, Visible].into_iter().enumerate() {
            store.full.set(i < freed_after);
            let time = 1_000.0 * (i + 1) as f64;
            play_here(&plays, &songs, &looked("beatucada", look), time);
        }
        let earned = ("HIDDEN_SUDDEN".to_string(), 2_000);
        assert!(awarded().contains(&earned), "{:?}", awarded());
        assert_eq!(halves(), (1, 1));
    }
}

/// A store that says no and keeps it in memory all the same: each goal is
/// in its list once.
#[test]
fn an_award_refused_and_kept_is_in_the_list_once() {
    let songs = bundled();
    let store = Full::install(true);
    let plays = Plays::new(Rc::new(MemoryPlayStore::default()));
    plays.load(|r| r.unwrap());
    let m = looked("beatucada", Appearance::Hidden);
    play_here(&plays, &songs, &m, 1_000.0);
    let kept = stored();
    assert!(!awarded().is_empty());
    for full in [true, false] {
        store.full.set(full);
        play_here(&plays, &songs, &m, 2_000.0);
        assert_eq!(stored(), kept);
    }
}

// ---------------------------------------------------------------------
// The verdicts, shown.

/// Every Freeplay goal asked of made-up plays kept and read back, in
/// desktop's files and in the export's lines: judged again, each is
/// earned; from the record, the summary and the timing alone, each but
/// Hold On, whose missed heads only the chart tells.
#[test]
fn every_freeplay_goal_is_asked_of_plays_kept_and_read_back() {
    let songs = bundled();
    let store = keep_made_up(&songs);
    let kept = entries(&store);
    let dir = scratch("goals");
    write_folder(&dir.join("plays"), &kept);
    let export = dir.join("plays.jsonl");
    std::fs::write(&export, ddi_ui::state::history::export_lines(&kept)).unwrap();
    let rules = Rules::launch();
    for path in [dir.join("plays"), export] {
        let (again, alone) = both_ways(&path);
        assert!(
            again
                .iter()
                .all(|a| a.way == Way::JudgedAgain && !a.disagrees)
        );
        assert!(alone.iter().all(|a| a.way == Way::Summary && !a.stale));
        // The two ways agree on every fact but the holds missed.
        for (x, y) in again.iter().zip(&alone) {
            // A quit's DDI lamp is the judged notes' (the summary's is
            // QUIT): not a clear either way.
            let known = FreeplayPlay {
                holds_missed: 1,
                ddi_lamp: if x.ended == Ending::Quit {
                    None
                } else {
                    x.play.ddi_lamp
                },
                ..x.play.clone()
            };
            assert_eq!(known, y.play, "{:?}", x.play);
            assert_eq!((x.ran_out, x.ended), (y.ran_out, y.ended));
        }
        let by_again = progress_of(&again);
        let by_alone = progress_of(&alone);
        for id in freeplay_goals(&rules) {
            assert!(by_again.earned.contains(&id), "{id:?} judged again");
            assert_eq!(
                by_alone.earned.contains(&id),
                id != GoalId::HoldStreak,
                "{id:?} from the summary"
            );
        }
        // Near misses, judged again: a plain play earns no modifier.
        let plain = &again[0].play;
        for id in [
            GoalId::MirrorClear,
            GoalId::ReverseClear,
            GoalId::StealthClear,
        ] {
            assert!(check(&rules, rules.goal(id), plain).is_err(), "{id:?}");
        }
        // The missed head: judged again it is missed and no Hold On; the
        // summary alone shows its holds all kept, none let go.
        let missed = again
            .iter()
            .position(|a| a.play.holds_missed == 1 && a.play.cleared)
            .expect("the play whose first hold's head was missed");
        assert_eq!(again[missed].play.holds_dropped, 0);
        assert!(check(&rules, rules.goal(GoalId::HoldStreak), &again[missed].play).is_err());
        assert_eq!(alone[missed].play.holds_dropped, 0);
        assert!(alone[missed].play.holds_kept >= 10);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A play under Fail: Off whose life ran out is finished and not failed:
/// its summary calls it a clear (its lamp Clear), yet it is none for a
/// goal. Its timing's life says so without the chart, and judging it
/// again says so with it.
#[test]
fn a_play_whose_life_ran_out_is_no_clear_by_its_timing_or_judged_again() {
    let songs = bundled();
    let (store, plays) = history();
    let mut rules = presets::itg().key();
    rules.stepmania.fail = FailType::Off;
    let m = Made {
        rules,
        press: Press::Nothing,
        ..made("sweeteners", originals("sweeteners")[0].0)
    };
    keep(&plays, &songs, &m, 2_000_000.0);
    let entry = entries(&store).remove(0);
    let summary: PlaySummary = serde_json::from_str(entry.summary.as_deref().unwrap()).unwrap();
    let w = summary.worked.as_ref().unwrap();
    assert_eq!(summary.ended, Ending::Finished);
    assert!(!w.failed);
    assert_eq!(w.lamp, Lamp::Clear);
    for charts in [all_bundled_charts(), Charts::default()] {
        let a = kept_play(&entry, Some(&summary), &charts).unwrap();
        assert!(a.ran_out);
        assert!(!a.play.cleared);
    }
}

/// A play whose record says the player quit is no clear, though its log
/// (one that does not say where the quit was) is judged to the end and
/// clears: judged again as from its summary, it earns nothing and is
/// counted once, as a quit.
#[test]
fn a_play_its_record_says_was_quit_is_no_clear() {
    let songs = bundled();
    let (store, plays) = history();
    let m = made("beatucada", originals("beatucada")[0].0);
    keep(&plays, &songs, &m, 2_500_000.0);
    let mut entry = entries(&store).remove(0);
    let mut record: PlayRecord = serde_json::from_str(&entry.record).unwrap();
    record.ended = Ending::Quit;
    entry.record = serde_json::to_string(&record).unwrap();
    let mut summary: PlaySummary = serde_json::from_str(entry.summary.as_deref().unwrap()).unwrap();
    summary.ended = Ending::Quit;
    assert!(!summary.worked.as_ref().unwrap().failed);
    for charts in [all_bundled_charts(), Charts::default()] {
        let a = kept_play(&entry, Some(&summary), &charts).unwrap();
        assert!(!a.play.cleared && !a.ran_out && !a.disagrees, "{:?}", a.way);
        let mut s = Study::default();
        tally(&mut s, vec![a]);
        assert_eq!((s.cleared, s.quit, s.failed), (0, 1, 0));
        assert!(s.goals.values().all(|c| c.earn == 0));
        assert!(s.progress.earned.is_empty());
    }
}

/// An imported play keeps its record as it was and gets its summary
/// made again (its score an unconfirmed older judge's until judged
/// again); once judged again it is kept exactly as the play kept where it
/// was played. Nothing tells the two apart.
#[test]
fn an_imported_play_cannot_be_told_from_one_played_here() {
    let songs = bundled();
    let (store, plays) = history();
    let m = made("beatucada", originals("beatucada")[0].0);
    keep(&plays, &songs, &m, 3_000_000.0);
    let here = entries(&store).remove(0);
    let mut import = PlayImport::new(Vec::new());
    import.push(ddi_ui::state::history::export_lines(std::slice::from_ref(&here)).as_bytes());
    import.finish();
    let (other, elsewhere) = history();
    elsewhere.import(import.take(), |r| assert_eq!(r.unwrap(), (1, 0)));
    let imported = entries(&other).remove(0);
    // The record the same values (its text written again by the export).
    let value = |t: &str| serde_json::from_str::<serde_json::Value>(t).unwrap();
    assert_eq!(imported.id, here.id);
    assert_eq!(value(&imported.record), value(&here.record));
    assert_eq!((&imported.log, &imported.timing), (&here.log, &here.timing));
    let summary: PlaySummary = serde_json::from_str(imported.summary.as_deref().unwrap()).unwrap();
    assert_eq!(summary.worked.as_ref().unwrap().judge_version, 0);
    // Judged again once its chart is at hand: the summary kept here.
    let song = Rc::new(find_song(&songs, &m.song).clone());
    elsewhere.rework_song(&m.song, song, 8, |r| assert_eq!(r.unwrap(), 1));
    let imported = entries(&other).remove(0);
    let as_json = |e: &PlayEntry| -> serde_json::Value {
        serde_json::from_str(e.summary.as_deref().unwrap()).unwrap()
    };
    assert_eq!(as_json(&imported), as_json(&here));
    let charts = all_bundled_charts();
    let read = |e: &PlayEntry| {
        let s: PlaySummary = serde_json::from_str(e.summary.as_deref().unwrap()).unwrap();
        kept_play(e, Some(&s), &charts).unwrap().play
    };
    assert_eq!(read(&imported), read(&here));
    assert_eq!(read(&imported).origin, Origin::Played);
}

/// A raised judge version marks summaries stale; judged again, their
/// summaries are rewritten (the record, the log and the timing never
/// are) and the facts the goals read come back the same, by either way.
#[test]
fn judging_again_keeps_what_the_goals_read() {
    let songs = bundled();
    let store = keep_made_up(&songs);
    let fresh = entries(&store);
    let charts = all_bundled_charts();
    let read = |es: &[PlayEntry], charts: &Charts| -> Vec<Asked> {
        es.iter()
            .map(|e| {
                let s: PlaySummary = serde_json::from_str(e.summary.as_deref().unwrap()).unwrap();
                kept_play(e, Some(&s), charts).unwrap()
            })
            .collect()
    };
    let before = read(&fresh, &charts);
    // As an older judge left them.
    let old = Rc::new(MemoryPlayStore::default());
    for e in &fresh {
        let mut s: PlaySummary = serde_json::from_str(e.summary.as_deref().unwrap()).unwrap();
        s.worked.as_mut().unwrap().judge_version = JUDGE_VERSION - 1;
        old.put(PlayEntry {
            summary: Some(serde_json::to_string(&s).unwrap()),
            ..e.clone()
        });
    }
    let plays = Plays::new(old.clone());
    plays.load(|r| r.unwrap());
    let stale = read(&entries(&old), &Charts::default());
    assert!(stale.iter().all(|a| a.stale));
    for (id, song) in &songs {
        let song = Rc::new(song.clone());
        while plays.history().has_stale(id) {
            plays.rework_song(id, song.clone(), 8, |r| assert!(r.unwrap() > 0));
        }
    }
    assert_eq!(plays.history().stale_count(), 0);
    let again = entries(&old);
    for (x, y) in again.iter().zip(&fresh) {
        assert_eq!(
            (&x.record, &x.log, &x.timing),
            (&y.record, &y.log, &y.timing)
        );
    }
    for (charts, way) in [
        (&charts, Way::JudgedAgain),
        (&Charts::default(), Way::Summary),
    ] {
        let after = read(&again, charts);
        let then = read(&fresh, charts);
        for (x, y) in after.iter().zip(&then) {
            assert_eq!(x.way, way);
            assert_eq!(x.play, y.play);
        }
    }
    assert_eq!(
        before.iter().map(|a| &a.play).collect::<Vec<_>>(),
        read(&again, &charts)
            .iter()
            .map(|a| &a.play)
            .collect::<Vec<_>>()
    );
}

/// The tool over made-up plays: what it counts, and that its report
/// names no song, no file, no date and no single play.
#[test]
fn the_study_counts_made_up_plays_and_names_none() {
    let songs = bundled();
    let store = keep_made_up(&songs);
    let kept = entries(&store);
    let dir = scratch("study").join("plays");
    write_folder(&dir, &kept);
    // A file that does not read, and a play of a newer format.
    std::fs::write(dir.join(format!("{}.json", play_id(1.0, 1))), "{").unwrap();
    let mut newer: serde_json::Value = serde_json::from_str(&kept[0].record).unwrap();
    newer["version"] = (RECORD_VERSION + 1).into();
    let newer = PlayEntry {
        id: play_id(2.0, 2),
        summary: None,
        record: newer.to_string(),
        ..kept[0].clone()
    };
    write_folder(&dir, &[newer]);
    let s = study(&dir, &[]);
    let n = kept.len();
    assert_eq!(s.found, n + 2);
    assert_eq!(s.left_out.get(&Left::Unreadable), Some(&1));
    assert_eq!(s.left_out.get(&Left::NewerRecord), Some(&1));
    assert_eq!((s.judged_again, s.from_summary, s.disagree), (n, 0, 0));
    assert_eq!((s.autoplay, s.failed, s.quit, s.ran_out), (1, 1, 1, 1));
    let rules = Rules::launch();
    for id in freeplay_goals(&rules) {
        assert_eq!(s.goals[&id].asked, n, "{id:?}");
        assert!(s.goals[&id].earn > 0, "{id:?}");
        assert!(s.progress.earned.contains(&id), "{id:?}");
    }
    let text = report(&s);
    for (id, song) in &songs {
        assert!(!text.contains(id.as_str()), "a song's id");
        assert!(!text.contains(&song.title), "a song's title");
    }
    for e in &kept {
        assert!(!text.contains(&e.id), "a play's id");
    }
    assert!(!text.contains(".json"), "a file's name");
    assert!(!text.contains("Ada Example"));
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

// ---------------------------------------------------------------------
// The opt-in tool.

#[test]
#[ignore = "a study: prints what a kept history answers of the achievements"]
fn achieve_plays_study() {
    let Some(plays) = std::env::var_os("DDI_ACHIEVE_PLAYS") else {
        println!("DDI_ACHIEVE_PLAYS names no plays folder: nothing to read");
        return;
    };
    let songs: Vec<PathBuf> = std::env::var_os("DDI_ACHIEVE_SONGS")
        .map(|d| std::env::split_paths(&d).collect())
        .unwrap_or_default();
    print!("{}", report(&study(Path::new(&plays), &songs)));
}

#[test]
#[ignore = "keeps made-up plays to try the study on"]
fn achieve_plays_make() {
    let Some(dir) = std::env::var_os("DDI_ACHIEVE_MAKE") else {
        println!("DDI_ACHIEVE_MAKE names no plays folder: nothing kept");
        return;
    };
    let dir = PathBuf::from(dir);
    assert!(
        empty_or_new(&dir),
        "DDI_ACHIEVE_MAKE names a folder that is not empty: made-up plays \
         go to a new or empty one, never beside kept plays"
    );
    let store = keep_made_up(&bundled());
    write_folder(&dir, &entries(&store));
}
