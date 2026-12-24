//! The play history on desktop in the data folder (plan `desktop`,
//! D10): `plays/` (two files a play, `crate::plays`) in the platform's
//! data directory, `~/Library/Application Support/DitoDitoInfinito` on
//! macOS (beside the settings), `%APPDATA%\DitoDitoInfinito` on Windows,
//! `~/.local/share/ditoditoinfinito` on Linux, where plays kept in the
//! config folder before (`~/.config/ditoditoinfinito/plays`) are moved
//! the first time. Plays judged by an older judge are worked out again
//! ([`Rework`]) as on the web; an export is imported on a thread of its
//! own ([`Rework::import`], plan `phase-10`).

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use ddi_chart::{ChartDigest, Song};
use ddi_platform::history::{PlayStore, Reply};
use ddi_ui::state::history::{
    FOCUS_STEP_MS, History, ImportReport, PASS_STEP_MS, PlayImport, PlaySummary, Plays,
    REWORK_BATCH, ReworkStep, Reworked, Reworker, rework_entries, spots,
};

use crate::plays::FilePlayStore;
use crate::profile::{Personal, Profile};

/// The app's folder's name in the platform's folders.
pub const APP_FOLDER: &str = if cfg!(target_os = "linux") {
    "ditoditoinfinito"
} else {
    "DitoDitoInfinito"
};

/// `plays/` in the data folder: the profile's
/// ([`Personal::Plays`]).
pub fn plays_dir() -> Option<PathBuf> {
    crate::profile::personal(Personal::Plays)
}

/// What moving the plays did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moved {
    /// Files moved.
    pub moved: usize,
    /// Files left in the old folder: the new one has a file of that
    /// name, or the copy failed.
    pub left: usize,
    /// Both folders held plays.
    pub both: bool,
}

/// Plays kept before in `old` go to `new`: the folder renamed when `new`
/// is not there, else file by file (each removed from `old` once copied,
/// so an interruption strands nothing and records nothing twice), never
/// over a file `new` has. `old` goes once it is empty.
pub fn move_plays(old: &Path, new: &Path) -> std::io::Result<Moved> {
    let mut m = Moved::default();
    if !old.is_dir() {
        return Ok(m);
    }
    if !new.exists() {
        if let Some(parent) = new.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if std::fs::rename(old, new).is_ok() {
            m.moved = std::fs::read_dir(new)?.count();
            return Ok(m);
        }
    } else {
        m.both = true;
    }
    std::fs::create_dir_all(new)?;
    for e in std::fs::read_dir(old)?.flatten() {
        let to = new.join(e.file_name());
        if to.exists() || !e.path().is_file() {
            m.left += 1;
            continue;
        }
        // A rename where it can; across disks a copy, then the source
        // removed.
        let done = std::fs::rename(e.path(), &to).is_ok()
            || (std::fs::copy(e.path(), &to).is_ok() && std::fs::remove_file(e.path()).is_ok());
        if done {
            m.moved += 1;
        } else {
            m.left += 1;
        }
    }
    if m.left == 0 {
        let _ = std::fs::remove_dir(old);
    }
    Ok(m)
}

/// The history, read on a thread ([`poll`] takes it), and what works its
/// stale plays out again.
pub fn open() -> Option<(Rc<Plays>, Rework)> {
    open_in(crate::profile::current())
}

/// [`open`] of `profile`'s history.
pub fn open_in(profile: Profile) -> Option<(Rc<Plays>, Rework)> {
    let dir = crate::profile::personal_in(profile, Personal::Plays)?;
    // Linux's config and data folders differ: the standalone profile's
    // plays move before anything records.
    if let Some(old) = crate::profile::old_plays_in(profile)
        && old != dir
    {
        match move_plays(&old, &dir) {
            Ok(m) if m.left > 0 => ddi_log::warn!(
                target: "ddi::history",
                moved = m.moved,
                left = m.left,
                from = %crate::logging::relative(&old),
                to = %crate::logging::relative(&dir),
                "plays moved; some left there (the same names are in both, or they could not be moved)"
            ),
            Ok(_) => {}
            Err(e) => ddi_log::error!(
                target: "ddi::history",
                from = %crate::logging::relative(&old),
                to = %crate::logging::relative(&dir),
                error = %ddi_session::said::io(&e),
                "the plays were not moved"
            ),
        }
    }
    let store = FilePlayStore::new(dir);
    let rework = Rework::new(store.clone());
    let plays = Plays::new(Rc::new(store.clone()));
    // The summaries read and parsed on a thread of their own (round
    // DS-A: a large history on a busy disk must not hold the window
    // back), taken by the window's thread in `poll` (`Plays::loaded`
    // false meanwhile: whatever the history decides waits for it).
    // A run with no window (the tests, the tools) reads it here, as
    // before: nothing of theirs waits on a thread.
    let threaded = THREADED
        .with(|t| t.get())
        .unwrap_or_else(crate::boot::window_run);
    if !threaded || !read_on_thread(&plays, store, Duration::ZERO) {
        plays.load(report);
        plays.rejudge_asked();
    }
    Some((plays, rework))
}

/// The summaries read and parsed on a thread of their own after `wait`
/// (a read tried again), taken by [`poll`]; whether the thread started.
fn read_on_thread(plays: &Rc<Plays>, store: FilePlayStore, wait: Duration) -> bool {
    let (tx, rx) = mpsc::channel();
    let again = store.clone();
    let spawned = std::thread::Builder::new()
        .name("ddi-history".into())
        .spawn(move || {
            std::thread::sleep(wait);
            let read = crate::start_log::span("play history read (on its thread)", || {
                let (got, answer) = mpsc::channel();
                store.summaries(Box::new(move |r| {
                    let _ = got.send(r);
                }));
                answer
                    .recv()
                    .unwrap_or_else(|_| Err("no answer".into()))
                    .map(History::from_summaries)
            });
            // TESTS ONLY: the history held back (`crate::boot::hold`).
            crate::boot::hold::wait(crate::boot::hold::Step::History);
            let _ = tx.send(read);
            if let Some(wake) = WAKE.lock().ok().and_then(|w| w.clone()) {
                wake();
            }
        });
    if spawned.is_err() {
        return false;
    }
    LOADING.with_borrow_mut(|l| *l = Some((plays.clone(), rx, again, wait)));
    true
}

/// How long after a failed read the history is read again: twice the
/// wait before, from two seconds to a minute (as the web's).
fn next_wait(wait: Duration) -> Duration {
    (wait * 2).clamp(Duration::from_secs(2), Duration::from_secs(60))
}

fn report(r: Result<(), String>) {
    if let Err(e) = r {
        ddi_log::warn!(target: "ddi::history", error = %ddi_session::said::other(&e), "the history's store failed");
    }
}

thread_local! {
    /// TESTS ONLY: whether [`open`] reads on a thread on this thread
    /// (`None`: the window's run does).
    static THREADED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// TESTS ONLY: [`open`] on this thread reads on its own thread (`true`),
/// as the window's run does, or here (`false`).
pub fn set_threaded_for_tests(threaded: Option<bool>) {
    THREADED.with(|t| t.set(threaded));
}

/// The history being read on its thread, its answer, its store (to read
/// it again after a failure) and the wait before that read.
type Loading = (
    Rc<Plays>,
    Receiver<Result<History, String>>,
    FilePlayStore,
    Duration,
);

thread_local! {
    static LOADING: std::cell::RefCell<Option<Loading>> = const { std::cell::RefCell::new(None) };
}

/// What wakes the event loop once the history is read.
static WAKE: std::sync::Mutex<Option<Arc<dyn Fn() + Send + Sync>>> = std::sync::Mutex::new(None);

/// The event loop woken by `wake` once the history is read.
pub fn set_wake(wake: Arc<dyn Fn() + Send + Sync>) {
    if let Ok(mut w) = WAKE.lock() {
        *w = Some(wake);
    }
}

/// The history in once its thread has read it (each turn of the loop);
/// whether it came now.
pub fn poll() -> bool {
    let Some(read) = LOADING.with_borrow(|l| l.as_ref().map(|(_, rx, ..)| rx.try_recv())) else {
        return false;
    };
    let read = match read {
        Ok(read) => read,
        Err(mpsc::TryRecvError::Empty) => return false,
        Err(mpsc::TryRecvError::Disconnected) => Err("its thread ended".into()),
    };
    let Some((plays, _, store, wait)) = LOADING.with_borrow_mut(Option::take) else {
        return false;
    };
    match read {
        Ok(history) => {
            crate::start_log::part("play history taken", || plays.load_read(history, report));
            crate::start_log::mark(&format!("play history in: {} plays", plays.history().len()));
        }
        // Nothing in: the history says so (its screen stops waiting) and
        // is read again a while later, as the web's (round R4); what is
        // kept meanwhile joins it once read. A play's Start does not
        // wait for that read ([`reading`]).
        Err(e) => {
            ddi_shell::play_log::history_unread(&ddi_session::said::other(&e));
            plays.failed_to_read();
            read_on_thread(&plays, store, next_wait(wait));
        }
    }
    // The settings moved from ITG to DDI: the ITG plays kept are judged
    // again under DDI (the first steps work them out).
    plays.rejudge_asked();
    true
}

/// The history being read let go (every play is being removed): what
/// its thread reads is dropped, and the history counts as read, empty.
pub fn forget_reading() {
    if let Some((plays, ..)) = LOADING.with_borrow_mut(Option::take) {
        plays.load_read(History::default(), report);
    }
}

/// Whether the history is still being read (a play's Start waits for it:
/// its ghost, its Prior and its bests are the history's).
pub fn reading() -> bool {
    // A read tried again after a failure is waited for by nothing.
    LOADING.with_borrow(|l| l.as_ref().is_some_and(|(p, ..)| !p.read_failed()))
}

/// Song `id`'s chart alone (no music); where that song is gone, a song's
/// with a chart of one of `digests` (the bundled songs first, then the
/// library's, then one fetched in this run: a found song's play kept by
/// an id that is gone now, an earlier revision's, or none fetched yet).
/// Where none has it, a found song's play is passed over quietly for the
/// session, as a removed song's: what it came to as played stays.
pub fn read_chart(id: &str, digests: &[ChartDigest]) -> Result<Song, String> {
    crate::play::load::read_chart(id)
        .or_else(|e| {
            digests
                .iter()
                .find_map(|d| crate::sources::fetched::song_by_digest(*d))
                .ok_or(e)
                .and_then(|other| crate::play::load::read_chart(&other))
        })
        .map_err(|e| e.to_string())
}

/// Stale plays worked out again on desktop
/// (`ddi_ui::state::history::Reworker`, as the web's `history.rs` runs
/// it): charts read, plays judged and their summaries written on a
/// thread of the history's own, so song select never waits for a chart,
/// a replay or a synced file; the summaries in memory changed on the
/// event loop's (song select's bests follow, `crate::songs`). Driven by
/// [`Rework::poll`] from the event loop, which sleeps until
/// [`Rework::due`]. The trouble spots of the song song select shows are
/// worked out on the same thread (`spots::Finder`, round S6a), kept on
/// the event loop's for its plays' outlooks.
pub struct Rework {
    reworker: Reworker<Arc<Song>>,
    /// Which song's trouble spots to work out, and when.
    spots: spots::Finder,
    /// An import under way: its thread's answers, and the plays kept so
    /// far.
    importing: Option<(Receiver<Imported>, usize)>,
    /// The last import's report, until taken.
    imported: Option<ImportReport>,
    /// The plays' folder, for the thread (a clone: it removes nothing).
    store: FilePlayStore,
    /// When the next step is due (`None`: none is scheduled).
    next: Option<Instant>,
    worker: Option<Worker>,
    playing: bool,
}

struct Worker {
    jobs: Sender<Job>,
    answers: Receiver<Answer>,
}

/// What an import's thread answers.
enum Imported {
    /// Plays kept in the folder: into memory.
    Kept(Vec<(String, PlaySummary)>),
    Done(ImportReport),
}

/// The part of an imported file read at a time, bytes.
const IMPORT_PART: usize = 1 << 20;
/// Plays written at a time by an import (then handed to the event loop).
const IMPORT_BATCH: usize = 100;

/// Imports the export at `path` into `store` beside the plays `known`
/// (their ids): read a part at a time, its plays written a batch at a
/// time (each file synced) and handed over through `send` as they are.
/// The report at the end.
fn import_file(
    path: &Path,
    store: &FilePlayStore,
    known: Vec<String>,
    send: &dyn Fn(Imported),
) -> ImportReport {
    let mut reader = PlayImport::new(known);
    let mut failed = None;
    let keep = |reader: &mut PlayImport, failed: &mut Option<String>| {
        let batch = reader.take();
        if batch.is_empty() {
            return;
        }
        let kept: Vec<(String, PlaySummary)> = batch
            .iter()
            .map(|p| (p.entry.id.clone(), p.summary.clone()))
            .collect();
        let entries = batch.into_iter().map(|p| p.entry).collect();
        match at_once(|d| store.append_all(entries, d)) {
            Ok(()) => {
                reader.report_mut().imported += kept.len();
                send(Imported::Kept(kept));
            }
            Err(e) => {
                // None of the batch (some may have been written).
                let ids = kept.into_iter().map(|(id, _)| id).collect();
                let _ = at_once(|d| store.remove(ids, d));
                *failed = Some(e);
            }
        }
    };
    match std::fs::File::open(path) {
        Ok(mut file) => {
            let mut part = vec![0; IMPORT_PART];
            while !reader.is_full() && failed.is_none() {
                match file.read(&mut part) {
                    Ok(0) => break,
                    Ok(n) => reader.push(&part[..n]),
                    Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                    Err(e) => failed = Some(e.to_string()),
                }
                if reader.ready() >= IMPORT_BATCH {
                    keep(&mut reader, &mut failed);
                }
            }
            if failed.is_none() {
                reader.finish();
                keep(&mut reader, &mut failed);
            }
        }
        Err(e) => failed = Some(e.to_string()),
    }
    let mut report = reader.report().clone();
    report.error = failed;
    report
}

/// What the thread does.
enum Job {
    Read {
        song: String,
        digests: Vec<ChartDigest>,
    },
    Rework {
        ids: Vec<String>,
        /// The other rules each is judged again under (`Plays::asks`).
        asks: ddi_ui::state::history::Asks,
        chart: Arc<Song>,
        next_ms: u32,
    },
    Write {
        changes: Vec<(String, String)>,
        next_ms: u32,
    },
    /// A song's trouble spots: its chart and its plays' records read, the
    /// plays judged again (`spots::work`).
    Spots(spots::Job),
}

/// What the thread answers.
enum Answer {
    Read {
        song: String,
        chart: Result<Arc<Song>, String>,
    },
    Worked {
        worked: Result<Reworked, String>,
        next_ms: u32,
    },
    Written {
        result: Result<(), String>,
        next_ms: u32,
    },
    Spots {
        job: spots::Job,
        made: Result<Vec<spots::Made>, String>,
    },
}

/// The file store's answer (it answers at once).
fn at_once<T: 'static>(f: impl FnOnce(Reply<T>)) -> Result<T, String> {
    let out = Rc::new(std::cell::RefCell::new(None));
    let o = out.clone();
    f(Box::new(move |r| *o.borrow_mut() = Some(r)));
    out.borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the play history did not answer".into()))
}

/// Runs `job` (on the thread; on the event loop's where no thread could
/// be started). A panic is an error, never a step left hanging.
fn run(store: &FilePlayStore, job: Job) -> Answer {
    let failed = |_| "the play history's work stopped".to_string();
    match job {
        Job::Read { song, digests } => {
            let chart = std::panic::catch_unwind(|| read_chart(&song, &digests).map(Arc::new))
                .unwrap_or_else(|p| Err(failed(p)));
            Answer::Read { song, chart }
        }
        Job::Rework {
            ids,
            asks,
            chart,
            next_ms,
        } => {
            let worked = std::panic::catch_unwind(|| {
                let entries = at_once(|d| store.records(ids.clone(), d))?;
                Ok(rework_entries(&ids, &entries, &chart, &asks))
            })
            .unwrap_or_else(|p| Err(failed(p)));
            Answer::Worked { worked, next_ms }
        }
        Job::Write { changes, next_ms } => {
            let result =
                std::panic::catch_unwind(|| at_once(|d| store.replace_summaries(changes, d)))
                    .unwrap_or_else(|p| Err(failed(p)));
            Answer::Written { result, next_ms }
        }
        Job::Spots(job) => {
            let made = std::panic::catch_unwind(|| {
                let song = read_chart(&job.song, &job.digests)?;
                let entries = at_once(|d| store.records(job.ids(), d))?;
                Ok(spots::work(&job, &song, &entries))
            })
            .unwrap_or_else(|p| Err(failed(p)));
            Answer::Spots { job, made }
        }
    }
}

impl Rework {
    /// Over the plays in `store`'s folder; the first step once the
    /// background pass's wait has gone by (as the web's, once the
    /// summaries are in).
    pub fn new(store: FilePlayStore) -> Rework {
        Rework {
            reworker: Reworker::default(),
            spots: spots::Finder::default(),
            importing: None,
            imported: None,
            store,
            next: Some(Instant::now() + Duration::from_millis(PASS_STEP_MS.into())),
            worker: None,
            playing: false,
        }
    }

    fn schedule(&mut self, ms: u32) {
        self.next = Some(Instant::now() + Duration::from_millis(ms.into()));
    }

    /// Song `id`'s chart is at hand (read for its play): its stale plays
    /// are worked out first, a few at a time.
    pub fn chart_loaded(&mut self, plays: &Plays, id: &str, song: &Song) {
        if let Some(ms) = self
            .reworker
            .chart_loaded(plays, id, || Arc::new(song.clone()))
        {
            self.schedule(ms);
        }
    }

    /// When [`Rework::poll`] has a step to take (`None`: nothing to wake
    /// for; the thread wakes the loop when it answers).
    pub fn due(&self) -> Option<Instant> {
        if self.playing { None } else { self.next }
    }

    /// The thread's answers taken, and the next step taken when due.
    /// `playing`: a song's play is on (nothing is worked out); `shown`:
    /// its prompt, play or results are up (else the song's chart is no
    /// longer at hand); `ready`: the library knows its songs (its scan is
    /// done: a chart is not looked for before). `wake` wakes the loop
    /// when the thread answers.
    pub fn poll(
        &mut self,
        plays: &Plays,
        playing: bool,
        shown: bool,
        ready: bool,
        wake: Option<&Arc<dyn Fn() + Send + Sync>>,
    ) {
        if playing != self.playing {
            self.playing = playing;
            if let Some(ms) = self.reworker.set_playing(playing) {
                self.schedule(ms);
            }
        }
        if !shown {
            self.reworker.clear_focus();
        }
        while let Some(answer) = self.worker.as_ref().and_then(|w| w.answers.try_recv().ok()) {
            self.answered(plays, answer, wake);
        }
        self.import_answers(plays);
        // A play kept (the history changed): the shown song's trouble
        // spots made again where its plays changed; never in a play.
        if !playing {
            let job = self
                .spots
                .changed(&plays.history(), plays.loaded(), plays.generation());
            if let Some(job) = job {
                self.send(plays, Job::Spots(job), wake);
            }
        }
        if !ready || self.next.is_none_or(|t| t > Instant::now()) {
            return;
        }
        self.next = None;
        match self.reworker.step(plays) {
            ReworkStep::Wait | ReworkStep::Done => {}
            ReworkStep::Read { song, digests } => {
                self.send(plays, Job::Read { song, digests }, wake)
            }
            ReworkStep::Rework {
                song,
                chart,
                next_ms,
            } => {
                let ids = plays.stale_batch(&song, REWORK_BATCH);
                if ids.is_empty() {
                    self.reworker.worked();
                    self.schedule(next_ms);
                } else {
                    self.send(
                        plays,
                        Job::Rework {
                            asks: plays.asks(&ids),
                            ids,
                            chart,
                            next_ms,
                        },
                        wake,
                    );
                }
            }
        }
    }

    /// Song select shows song `song` (`None`: none): its trouble spots are
    /// worked out on the history's thread where they are not kept for its
    /// plays now (round S6a, `spots::Finder`).
    pub fn spots_for(
        &mut self,
        plays: &Plays,
        song: Option<&str>,
        wake: Option<&Arc<dyn Fn() + Send + Sync>>,
    ) {
        let job = self.spots.select(&plays.history(), plays.loaded(), song);
        if let Some(job) = job {
            self.send(plays, Job::Spots(job), wake);
        }
    }

    /// Imports the plays of the export at `path` on a thread of its own
    /// (none while one runs): its plays come into `plays` as they are
    /// kept ([`Rework::poll`]), and are worked out again after. Whether
    /// it started.
    pub fn import(
        &mut self,
        path: PathBuf,
        plays: &Plays,
        wake: Option<&Arc<dyn Fn() + Send + Sync>>,
    ) -> bool {
        if self.importing.is_some() || !plays.loaded() {
            return false;
        }
        let (tx, rx) = mpsc::channel();
        let store = self.store.clone();
        let known = plays.history().ids();
        let woken = wake.cloned();
        let started = std::thread::Builder::new()
            .name("ddi-history-import".into())
            .spawn(move || {
                let send = |answer| {
                    let _ = tx.send(answer);
                    if let Some(w) = &woken {
                        w();
                    }
                };
                let report = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    import_file(&path, &store, known, &send)
                }))
                .unwrap_or_else(|_| ImportReport {
                    error: Some("the import stopped".into()),
                    ..ImportReport::default()
                });
                send(Imported::Done(report));
            });
        if started.is_err() {
            return false;
        }
        self.imported = None;
        self.importing = Some((rx, 0));
        true
    }

    /// The plays kept so far by the import under way (`None`: none runs).
    pub fn importing(&self) -> Option<usize> {
        self.importing.as_ref().map(|(_, n)| *n)
    }

    /// The last import's report, once.
    pub fn take_imported(&mut self) -> Option<ImportReport> {
        self.imported.take()
    }

    /// The import's answers: its plays into memory; at its end the
    /// report, and the new plays worked out again.
    fn import_answers(&mut self, plays: &Plays) {
        let Some((rx, kept)) = self.importing.as_mut() else {
            return;
        };
        while let Ok(answer) = rx.try_recv() {
            match answer {
                Imported::Kept(batch) => *kept += plays.adopt(batch),
                Imported::Done(mut report) => {
                    // Plays kept here meanwhile under the same ids
                    // (none, in practice) count as kept already.
                    report.duplicates += report.imported - *kept;
                    report.imported = *kept;
                    self.imported = Some(report);
                    self.importing = None;
                    if self.next.is_none_or(|t| {
                        t > Instant::now() + Duration::from_millis(FOCUS_STEP_MS.into())
                    }) {
                        self.schedule(FOCUS_STEP_MS);
                    }
                    return;
                }
            }
        }
    }

    /// Songs whose chart could not be read are tried again (the library
    /// was read again).
    pub fn library_changed(&mut self) {
        self.reworker.retry_skipped();
        // A pass that was done looks again (a step under way schedules
        // its own next one).
        if self.next.is_none() {
            self.schedule(PASS_STEP_MS);
        }
    }

    fn answered(
        &mut self,
        plays: &Plays,
        answer: Answer,
        wake: Option<&Arc<dyn Fn() + Send + Sync>>,
    ) {
        match answer {
            Answer::Read { song, chart } => {
                let ms = self.reworker.read(song, chart);
                self.schedule(ms);
            }
            Answer::Worked {
                worked: Ok(worked),
                next_ms,
            } => {
                let changes = plays.set_worked(worked);
                if changes.is_empty() {
                    self.reworker.worked();
                    self.schedule(next_ms);
                } else {
                    self.send(plays, Job::Write { changes, next_ms }, wake);
                }
            }
            Answer::Worked {
                worked: Err(e),
                next_ms,
            }
            | Answer::Written {
                result: Err(e),
                next_ms,
            } => {
                ddi_log::warn!(target: "ddi::history", error = %ddi_session::said::other(&e), "a play judged again was not kept");
                self.reworker.worked();
                self.schedule(next_ms);
            }
            Answer::Written {
                result: Ok(()),
                next_ms,
            } => {
                self.reworker.worked();
                self.schedule(next_ms);
            }
            Answer::Spots { job, made } => {
                let next = match made {
                    Ok(made) => {
                        for m in &made {
                            ddi_log::debug!(target: "ddi::announcer", song = %ddi_session::said::song(&job.song), spots = %m.spots, "trouble spots made");
                        }
                        self.spots.done(&plays.history(), plays.loaded(), made)
                    }
                    // Nothing kept: asked again when the song shows again
                    // (the library still being read, code review 5, spots L5).
                    Err(e) => {
                        ddi_log::debug!(target: "ddi::announcer", song = %ddi_session::said::song(&job.song), error = %ddi_session::said::other(&e), "no trouble spots: the song or its plays did not read");
                        self.spots.failed(&job, &plays.history(), plays.loaded())
                    }
                };
                if let Some(job) = next {
                    self.send(plays, Job::Spots(job), wake);
                }
            }
        }
    }

    /// `job` to the thread (started when there is none, or again when it
    /// went); where none can be started, run here.
    fn send(&mut self, plays: &Plays, job: Job, wake: Option<&Arc<dyn Fn() + Send + Sync>>) {
        let mut job = job;
        if let Some(w) = &self.worker {
            match w.jobs.send(job) {
                Ok(()) => return,
                Err(mpsc::SendError(j)) => job = j,
            }
        }
        self.worker = None;
        let (jobs, rx) = mpsc::channel::<Job>();
        let (tx, answers) = mpsc::channel();
        let store = self.store.clone();
        let woken = wake.cloned();
        let started = std::thread::Builder::new()
            .name("ddi-history".into())
            .spawn(move || {
                for job in rx {
                    if tx.send(run(&store, job)).is_err() {
                        return;
                    }
                    if let Some(w) = &woken {
                        w();
                    }
                }
            });
        if started.is_ok() {
            match jobs.send(job) {
                Ok(()) => {
                    self.worker = Some(Worker { jobs, answers });
                    return;
                }
                Err(mpsc::SendError(j)) => job = j,
            }
        }
        // No thread: here, at once.
        let answer = run(&self.store, job);
        self.answered(plays, answer, wake);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Round R4 (H1): a read of the plays that fails says so (the history
    /// screen stops waiting, a play's Start waits for nothing) and is
    /// tried again by itself, the history in once it reads.
    #[test]
    fn a_history_whose_read_failed_says_so_and_is_read_again() {
        let base = std::env::temp_dir().join(format!("ddi-history-unread-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        // A file in the plays folder's place: it cannot be listed.
        let dir = base.join("plays");
        std::fs::write(&dir, b"not a folder").unwrap();
        let store = FilePlayStore::new(dir.clone());
        let plays = Plays::new(Rc::new(store.clone()));
        assert!(read_on_thread(&plays, store, Duration::ZERO));
        assert!(reading(), "its first read is waited for");
        let answered = |plays: &Rc<Plays>| {
            for _ in 0..3000 {
                if poll() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("no answer: loaded {}", plays.loaded());
        };
        answered(&plays);
        assert!(plays.read_failed() && !plays.loaded());
        assert!(!reading(), "nothing waits for the read tried again");
        assert!(
            LOADING.with_borrow(Option::is_some),
            "read again a while later"
        );
        // The folder readable now: the read tried again takes it.
        std::fs::remove_file(&dir).unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        answered(&plays);
        assert!(plays.loaded() && !plays.read_failed());
        assert!(!reading() && LOADING.with_borrow(Option::is_none));
        assert_eq!(next_wait(Duration::ZERO), Duration::from_secs(2));
        assert_eq!(next_wait(Duration::from_secs(40)), Duration::from_secs(60));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn plays_move_and_merge_never_over_newer_ones() {
        let base = std::env::temp_dir().join(format!("ddi-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let (old, new) = (base.join("config/plays"), base.join("data/plays"));
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("1.json"), b"{}").unwrap();
        assert_eq!(move_plays(&old, &new).unwrap().moved, 1);
        assert!(new.join("1.json").is_file() && !old.exists());
        // Both hold plays: merged file by file, never over a newer one.
        std::fs::create_dir_all(&old).unwrap();
        std::fs::write(old.join("1.json"), b"old").unwrap();
        std::fs::write(old.join("2.json"), b"{}").unwrap();
        let m = move_plays(&old, &new).unwrap();
        assert_eq!((m.moved, m.left, m.both), (1, 1, true));
        assert_eq!(std::fs::read(new.join("1.json")).unwrap(), b"{}");
        assert!(new.join("2.json").is_file() && !old.join("2.json").exists());
        assert!(old.join("1.json").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
