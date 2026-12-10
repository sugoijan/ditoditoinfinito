//! Desktop's log file (`docs/plans/logging.md`): a line a record, written
//! by a thread of its own fed through a bounded queue, so that a frame
//! never waits on the disk; a full queue drops the record and counts it
//! (the count written once there is room), and a flush gives up rather
//! than wait for room. One file a run, in a folder of the logs' own (the
//! cache folder's `logs/`, named by the shell; a real folder, never a
//! link), each file made new (never through a link); past
//! [`Options::most_bytes`] the run goes on in its next file (one that
//! cannot be made is tried again every [`Options::retry`], the lines
//! meanwhile counted and said in it); only the [`Options::keep`] newest
//! files are kept (20 MiB at most by default). Only names this writer
//! makes are counted or removed (`ddi-<UTC time>-<process>.<part>.log`,
//! exactly, or `.jsonl` for its JSON lines, [`Options::json`]), never a
//! link.

use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::Writer;
use crate::record::Record;

/// A file's size before the run goes on in the next.
pub const MOST_BYTES: u64 = 4 * 1024 * 1024;
/// The files kept.
pub const KEEP: usize = 5;
/// Lines waiting for the file's thread.
pub const QUEUE: usize = 1024;
/// A part that could not be made tried again after this.
pub const RETRY: Duration = Duration::from_secs(5);
/// The most a flush waits (for room in the queue, then for the lines
/// written).
const FLUSH_WAIT: Duration = Duration::from_millis(500);
/// The most files one run makes (then it writes no more).
const MOST_PARTS: u32 = 999;

/// Where and how.
#[derive(Clone, Debug)]
pub struct Options {
    /// The logs' folder (made where it is not there; never a link).
    pub dir: PathBuf,
    /// The run's name, the files' stem ([`run_name`]).
    pub run: String,
    pub most_bytes: u64,
    pub keep: usize,
    pub queue: usize,
    /// A part that could not be made tried again after this.
    pub retry: Duration,
    /// A record a JSON object (`crate::json`), the files `.jsonl`, rather
    /// than the plain line (round LG3).
    pub json: bool,
}

impl Options {
    /// The defaults in `dir` for the run `run`.
    pub fn new(dir: PathBuf, run: String) -> Options {
        Options {
            dir,
            run,
            most_bytes: MOST_BYTES,
            keep: KEEP,
            queue: QUEUE,
            retry: RETRY,
            json: false,
        }
    }
}

/// A run's name: `ddi-<UTC time>-<process id>` (`ddi-20261207-204801-4242`),
/// so that the names sort by when the runs began.
pub fn run_name(started: SystemTime, process: u32) -> String {
    let (date, time) = utc(started);
    format!("ddi-{date}-{time}-{process}")
}

/// `t` in UTC as `YYYYMMDD` and `HHMMSS`.
pub fn utc(t: SystemTime) -> (String, String) {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (
        format!("{y:04}{m:02}{d:02}"),
        format!("{:02}{:02}{:02}", rest / 3600, rest / 60 % 60, rest % 60),
    )
}

/// Part `part` of run `run`'s file name (`json`: its JSON lines').
fn part_name(run: &str, part: u32, json: bool) -> String {
    format!("{run}.{part:03}.{}", if json { "jsonl" } else { "log" })
}

/// A name this writer makes, read: its date and time, its process, its
/// part (`ddi-YYYYMMDD-HHMMSS-<process>.<3 digits>.log`, or `.jsonl`,
/// nothing else).
fn read_name(name: &str) -> Option<(&str, u32, u32)> {
    let rest = name.strip_prefix("ddi-")?;
    let rest = rest.strip_suffix(".log").or_else(|| rest.strip_suffix(".jsonl"))?;
    let digits = |s: &str, n: Option<usize>| {
        !s.is_empty() && n.is_none_or(|n| s.len() == n) && s.bytes().all(|b| b.is_ascii_digit())
    };
    let (when, rest) = rest.split_at_checked(15)?;
    let (date, time) = when.split_once('-')?;
    if !digits(date, Some(8)) || !digits(time, Some(6)) {
        return None;
    }
    let (process, part) = rest.strip_prefix('-')?.split_once('.')?;
    if !digits(process, None) || !digits(part, Some(3)) {
        return None;
    }
    Some((when, process.parse().ok()?, part.parse().ok()?))
}

/// A name this writer makes.
#[cfg(test)]
fn ours(name: &str) -> bool {
    read_name(name).is_some()
}

/// The files of ours in `dir` beyond the `keep` newest removed (never
/// `current`, never a link or a folder), the oldest first: by the second
/// their run began, then (runs of the same second) by when each run's
/// first file kept was made, then by process and part.
fn prune(dir: &Path, keep: usize, current: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut files: Vec<(String, SystemTime)> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            read_name(&name)?;
            let m = e.metadata().ok()?;
            let made = m.created().or_else(|_| m.modified()).unwrap_or(UNIX_EPOCH);
            Some((name, made))
        })
        .collect();
    let over = files.len().saturating_sub(keep);
    if over == 0 {
        return;
    }
    // When each run was made: its earliest file's.
    let mut runs: std::collections::HashMap<(String, u32), SystemTime> = Default::default();
    for (name, made) in &files {
        if let Some((when, process, _)) = read_name(name) {
            let e = runs.entry((when.to_string(), process)).or_insert(*made);
            *e = (*e).min(*made);
        }
    }
    let key = |name: &str| {
        let (when, process, part) = read_name(name).unwrap_or(("", 0, 0));
        let made = runs.get(&(when.to_string(), process)).copied();
        (when.to_string(), made, process, part)
    };
    files.sort_by_cached_key(|(n, _)| key(n));
    for (n, _) in files.into_iter().take(over) {
        let p = dir.join(&n);
        if p != current {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// `dir` made where it is not there, and a real folder (never a link).
fn folder(dir: &Path) -> std::io::Result<()> {
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    match std::fs::create_dir(dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    let m = std::fs::symlink_metadata(dir)?;
    if m.file_type().is_symlink() || !m.is_dir() {
        return Err(std::io::Error::other("the logs' folder is not a folder"));
    }
    Ok(())
}

/// A file made new at `path` (never one there before, never a link's).
fn made_new(path: &Path) -> std::io::Result<File> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
}

enum Message {
    Line(String),
    /// Written out, then said.
    Flush(SyncSender<()>),
    /// TESTS ONLY: the thread says it holds, then waits to be let go.
    #[cfg(test)]
    Hold(SyncSender<()>, Receiver<()>),
}

/// The file's writer ([`open`]).
pub struct FileLog {
    queue: SyncSender<Message>,
    /// Its records as JSON lines ([`Options::json`]).
    json: bool,
    dropped: Arc<AtomicU64>,
    /// The file being written now.
    path: Arc<Mutex<PathBuf>>,
}

/// The run's first file opened in `options.dir` (the oldest beyond the
/// kept removed), `header` its first lines, and its thread started.
pub fn open(options: Options, header: &[String]) -> std::io::Result<FileLog> {
    folder(&options.dir)?;
    let json = options.json;
    let first = options.dir.join(part_name(&options.run, 1, json));
    let file = made_new(&first)?;
    prune(&options.dir, options.keep, &first);
    let mut out = BufWriter::new(file);
    let mut written = 0u64;
    for line in header {
        writeln!(out, "{line}")?;
        written += line.len() as u64 + 1;
    }
    out.flush()?;
    let (tx, rx) = std::sync::mpsc::sync_channel(options.queue.max(1));
    let dropped = Arc::new(AtomicU64::new(0));
    let path = Arc::new(Mutex::new(first));
    let state = Thread {
        options,
        out: Some(out),
        written,
        used: false,
        part: 1,
        dropped: dropped.clone(),
        told: 0,
        lost: 0,
        retry_at: None,
        path: path.clone(),
    };
    std::thread::Builder::new()
        .name("ddi-log-file".into())
        .spawn(move || state.run(rx))?;
    Ok(FileLog {
        queue: tx,
        json,
        dropped,
        path,
    })
}

impl FileLog {
    /// The file being written now.
    pub fn path(&self) -> PathBuf {
        self.path
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Records left out so far, the queue being full.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    /// `line` queued for the file (left out and counted where the queue
    /// is full).
    pub fn line(&self, line: String) {
        match self.queue.try_send(Message::Line(line)) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                self.dropped.fetch_add(1, Ordering::Relaxed);
            }
            Err(TrySendError::Disconnected(_)) => {}
        }
    }
}

impl Writer for FileLog {
    fn write(&self, record: &Record) {
        // Kept with the places named (`redact`): what a player may send.
        let record = crate::redact::record(record);
        self.line(if self.json {
            crate::json::line(&record)
        } else {
            record.line()
        });
    }

    /// Everything queued written out, waiting at most half a second in
    /// all: never for room in a full queue beyond it (the window's thread
    /// flushes, as the game quits and as the switch changes).
    fn flush(&self) {
        let until = Instant::now() + FLUSH_WAIT;
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        let mut m = Message::Flush(tx);
        loop {
            match self.queue.try_send(m) {
                Ok(()) => break,
                Err(TrySendError::Disconnected(_)) => return,
                Err(TrySendError::Full(back)) => {
                    if Instant::now() >= until {
                        return;
                    }
                    m = back;
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }
        let _ = rx.recv_timeout(until.saturating_duration_since(Instant::now()));
    }
}

struct Thread {
    options: Options,
    out: Option<BufWriter<File>>,
    written: u64,
    /// A line was written in this part (a part takes one at least).
    used: bool,
    part: u32,
    dropped: Arc<AtomicU64>,
    /// The dropped records already said in the file.
    told: u64,
    /// Lines left out while no part could be made, not said yet.
    lost: u64,
    /// A part that could not be made is tried again from then.
    retry_at: Option<Instant>,
    path: Arc<Mutex<PathBuf>>,
}

impl Thread {
    /// The writer's own line `text`: `(text)`, or `{"note":"text"}` in
    /// JSON lines.
    fn note(&self, text: &str) -> String {
        if self.options.json {
            crate::json::note(text)
        } else {
            format!("({text})")
        }
    }

    fn run(mut self, rx: Receiver<Message>) {
        while let Ok(first) = rx.recv() {
            let mut next = Some(first);
            while let Some(m) = next.take() {
                match m {
                    Message::Line(l) => {
                        if !self.write(&l) {
                            self.lost += 1;
                        }
                    }
                    Message::Flush(done) => {
                        self.say_dropped();
                        self.flush();
                        let _ = done.send(());
                    }
                    #[cfg(test)]
                    Message::Hold(held, go) => {
                        let _ = held.send(());
                        let _ = go.recv();
                    }
                }
                next = rx.try_recv().ok();
            }
            self.say_dropped();
            self.flush();
        }
        self.flush();
    }

    fn flush(&mut self) {
        if let Some(out) = &mut self.out {
            let _ = out.flush();
        }
    }

    /// The records left out since the last said, said in a line.
    fn say_dropped(&mut self) {
        let n = self.dropped.load(Ordering::Relaxed);
        if n > self.told {
            let line = self.note(&format!(
                "the log's queue was full: {} records left out",
                n - self.told
            ));
            if self.write(&line) {
                self.told = n;
            }
        }
    }

    /// `line` written: false where no part could take it.
    fn write(&mut self, line: &str) -> bool {
        let bytes = line.len() as u64 + 1;
        if self.out.is_some() && self.used && self.written + bytes > self.options.most_bytes {
            self.flush();
            self.out = None;
        }
        if self.out.is_none() {
            self.next_part();
        }
        let Some(out) = &mut self.out else {
            return false;
        };
        if writeln!(out, "{line}").is_err() {
            return false;
        }
        self.written += bytes;
        self.used = true;
        true
    }

    /// The run goes on in its next file, where it can be made (else tried
    /// again after [`Options::retry`], the part's number kept); the oldest
    /// beyond the kept go.
    fn next_part(&mut self) {
        if self.part >= MOST_PARTS || self.retry_at.is_some_and(|at| Instant::now() < at) {
            return;
        }
        let path = self
            .options
            .dir
            .join(part_name(&self.options.run, self.part + 1, self.options.json));
        let Ok(file) = made_new(&path) else {
            self.retry_at = Some(Instant::now() + self.options.retry);
            return;
        };
        self.retry_at = None;
        self.part += 1;
        prune(&self.options.dir, self.options.keep, &path);
        let mut out = BufWriter::new(file);
        let mut head = vec![self.note(&format!("the run's log goes on from part {}", self.part - 1))];
        if self.lost > 0 {
            head.push(self.note(&format!(
                "{} records left out: the next part could not be made",
                self.lost
            )));
            self.lost = 0;
        }
        self.written = 0;
        for line in head {
            let _ = writeln!(out, "{line}");
            self.written += line.len() as u64 + 1;
        }
        self.used = false;
        self.out = Some(out);
        *self.path.lock().unwrap_or_else(PoisonError::into_inner) = path;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("ddi-log-tests-{}", std::process::id()))
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn listed(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn utc_dates_and_run_names() {
        let t = UNIX_EPOCH + Duration::from_secs(1_796_676_481); // 2026-12-07 20:48:01
        assert_eq!(utc(t), ("20261207".into(), "204801".into()));
        assert_eq!(utc(UNIX_EPOCH), ("19700101".into(), "000000".into()));
        let leap = UNIX_EPOCH + Duration::from_secs(951_782_400); // 2000-02-29
        assert_eq!(utc(leap).0, "20000229");
        assert_eq!(run_name(t, 42), "ddi-20261207-204801-42");
    }

    #[test]
    fn a_run_writes_its_header_and_lines() {
        let dir = scratch("lines");
        let log = open(
            Options::new(dir.clone(), "ddi-20260101-000000-1".into()),
            &["header".into()],
        )
        .unwrap();
        log.line("one".into());
        log.line("two".into());
        log.flush();
        assert_eq!(
            std::fs::read_to_string(log.path()).unwrap(),
            "header\none\ntwo\n"
        );
        assert_eq!(listed(&dir), ["ddi-20260101-000000-1.001.log"]);
    }

    /// Round LG3: JSON lines' files are `.jsonl`, counted with the plain
    /// ones, the writer's own lines objects too.
    #[test]
    fn json_lines_go_on_in_jsonl_parts() {
        let dir = scratch("json");
        std::fs::write(dir.join("ddi-20250101-000000-9.001.log"), "old").unwrap();
        let mut o = Options::new(dir.clone(), "ddi-20260101-000000-1".into());
        o.most_bytes = 40;
        o.keep = 2;
        o.json = true;
        let log = open(o, &[crate::json::header("head")]).unwrap();
        for i in 0..3 {
            log.line(format!("{{\"n\":{i:020}}}"));
        }
        log.flush();
        assert_eq!(
            listed(&dir),
            ["ddi-20260101-000000-1.002.jsonl", "ddi-20260101-000000-1.003.jsonl"],
            "the plain run's file counted among the kept"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("ddi-20260101-000000-1.003.jsonl")).unwrap(),
            format!(
                "{}\n{{\"n\":{:020}}}\n",
                crate::json::note("the run's log goes on from part 2"),
                2
            )
        );
    }

    #[test]
    fn past_its_size_the_run_goes_on_and_five_files_are_kept() {
        let dir = scratch("rotation");
        // Older runs, and things not ours, beside them.
        for i in 0..6 {
            std::fs::write(dir.join(format!("ddi-2025010{i}-000000-9.001.log")), "old").unwrap();
        }
        std::fs::write(dir.join("notes.txt"), "keep").unwrap();
        std::fs::create_dir(dir.join("ddi-folder.log")).unwrap();
        let mut o = Options::new(dir.clone(), "ddi-20260101-000000-1".into());
        o.most_bytes = 100;
        let log = open(o, &[]).unwrap();
        let files = listed(&dir);
        assert_eq!(
            files,
            [
                "ddi-20250102-000000-9.001.log",
                "ddi-20250103-000000-9.001.log",
                "ddi-20250104-000000-9.001.log",
                "ddi-20250105-000000-9.001.log",
                "ddi-20260101-000000-1.001.log",
                "ddi-folder.log",
                "notes.txt",
            ],
            "the newest five of ours at the start"
        );
        // 30 lines of 10 bytes: about four files of 100 bytes.
        for i in 0..30 {
            log.line(format!("line {i:04}"));
            if i % 5 == 4 {
                log.flush();
            }
        }
        log.flush();
        let files = listed(&dir);
        let ours: Vec<&String> = files
            .iter()
            .filter(|n| n.ends_with(".log") && n.starts_with("ddi-2"))
            .collect();
        assert_eq!(ours.len(), 5, "{files:?}");
        assert!(
            ours.iter().all(|n| n.starts_with("ddi-20260101")),
            "the old runs went: {files:?}"
        );
        assert!(files.contains(&"notes.txt".to_string()));
        assert!(files.contains(&"ddi-folder.log".to_string()));
        for n in &ours {
            let len = std::fs::metadata(dir.join(n)).unwrap().len();
            assert!(len <= 100, "{n}: {len}");
        }
        let last = std::fs::read_to_string(log.path()).unwrap();
        assert!(last.ends_with("line 0029\n"), "{last}");
        assert!(last.starts_with("(the run's log goes on from part"));
    }

    #[test]
    fn a_full_queue_drops_and_counts_and_never_blocks() {
        let dir = scratch("full");
        let mut o = Options::new(dir.clone(), "ddi-20260101-000000-1".into());
        o.queue = 4;
        let log = open(o, &[]).unwrap();
        // The thread held: the queue takes four lines, the rest are left
        // out at once (none waits) and counted.
        let (held, is_held) = std::sync::mpsc::sync_channel(1);
        let (go, wait) = std::sync::mpsc::sync_channel(1);
        log.queue.send(Message::Hold(held, wait)).unwrap();
        is_held.recv().unwrap();
        for i in 0..100 {
            log.line(format!("{i}"));
        }
        assert_eq!(log.dropped(), 96);
        go.send(()).unwrap();
        log.flush();
        let text = std::fs::read_to_string(log.path()).unwrap();
        assert_eq!(
            text,
            "0\n1\n2\n3\n(the log's queue was full: 96 records left out)\n"
        );
    }
    /// The thread held and its queue full, `flush` gives up rather than
    /// wait for room (code review 3: its send blocked, and the window's
    /// thread flushes as the game quits and as the switch changes).
    #[test]
    fn a_flush_never_blocks_on_a_full_queue() {
        let dir = scratch("flush-full");
        let mut o = Options::new(dir.clone(), "ddi-20260101-000000-1".into());
        o.queue = 2;
        let log = Arc::new(open(o, &[]).unwrap());
        let (held, is_held) = std::sync::mpsc::sync_channel(1);
        let (go, wait) = std::sync::mpsc::sync_channel(1);
        log.queue.send(Message::Hold(held, wait)).unwrap();
        is_held.recv().unwrap();
        log.line("a".into());
        log.line("b".into());
        let (done, flushed) = std::sync::mpsc::channel();
        let flusher = log.clone();
        std::thread::spawn(move || {
            flusher.flush();
            let _ = done.send(());
        });
        // Only a bound on a hang (the flush gives up within its half
        // second), never a measurement.
        let returned = flushed.recv_timeout(Duration::from_secs(30)).is_ok();
        go.send(()).unwrap();
        assert!(returned, "the flush waited for room in the queue");
        log.flush();
        assert_eq!(std::fs::read_to_string(log.path()).unwrap(), "a\nb\n");
    }

    /// A part that cannot be made: the lines meanwhile counted as left
    /// out, its number not burned, and made once it can be (code review 3:
    /// the number went up a line, the lines went uncounted).
    #[test]
    fn a_part_that_cannot_be_made_is_tried_again() {
        let dir = scratch("part-fails");
        let mut o = Options::new(dir.clone(), "ddi-20260101-000000-1".into());
        o.most_bytes = 12;
        o.retry = Duration::ZERO;
        // The second part's name taken by a folder.
        let blocker = dir.join("ddi-20260101-000000-1.002.log");
        std::fs::create_dir(&blocker).unwrap();
        let log = open(o, &[]).unwrap();
        log.line("line 0001".into());
        log.line("line 0002".into());
        log.line("line 0003".into());
        log.flush();
        std::fs::remove_dir(&blocker).unwrap();
        log.line("line 0004".into());
        log.flush();
        assert_eq!(
            log.path(),
            dir.join("ddi-20260101-000000-1.002.log"),
            "{:?}",
            listed(&dir)
        );
        let text = std::fs::read_to_string(log.path()).unwrap();
        assert!(text.starts_with("(the run's log goes on from part 1)\n"), "{text}");
        assert!(text.contains("2 records left out"), "{text}");
        assert!(text.ends_with("line 0004\n"), "{text}");
    }

    /// Only the names the writer makes are ours (a player's `ddi-notes.log`
    /// is left), and runs of the same second go in the order they were
    /// made, whatever their process numbers.
    #[test]
    fn only_our_names_are_pruned_the_oldest_first() {
        let dir = scratch("names");
        let made = |name: &str, at: u64| {
            let p = dir.join(name);
            std::fs::write(&p, "old").unwrap();
            let f = std::fs::File::options().write(true).open(&p).unwrap();
            f.set_modified(UNIX_EPOCH + Duration::from_secs(at)).unwrap();
        };
        made("ddi-notes.log", 1);
        made("ddi-20250101-000000-9.001.log", 10);
        made("ddi-20250101-000000-10.001.log", 20);
        made("ddi-20250101-000000-10.002.log", 30);
        let mut o = Options::new(dir.clone(), "ddi-20260101-000000-1".into());
        o.keep = 3;
        let _log = open(o, &[]).unwrap();
        assert_eq!(
            listed(&dir),
            [
                "ddi-20250101-000000-10.001.log",
                "ddi-20250101-000000-10.002.log",
                "ddi-20260101-000000-1.001.log",
                "ddi-notes.log",
            ]
        );
        assert!(ours("ddi-20250101-000000-9.001.log"));
        for not in [
            "ddi-notes.log",
            "ddi-2025-000000-9.001.log",
            "ddi-20250101-000000-9.1.log",
            "ddi-20250101-000000-.001.log",
            "ddi-20250101-000000-9.001.log.txt",
        ] {
            assert!(!ours(not), "{not}");
        }
    }

    /// The logs' folder a link, or a link where the run's file goes: no
    /// file written through it (code review 3).
    #[cfg(unix)]
    #[test]
    fn never_through_a_link() {
        let dir = scratch("links");
        let elsewhere = dir.join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, dir.join("logs")).unwrap();
        let o = Options::new(dir.join("logs"), "ddi-20260101-000000-1".into());
        assert!(open(o, &[]).is_err(), "a linked folder");
        assert!(listed(&elsewhere).is_empty());
        let logs = dir.join("real");
        std::fs::create_dir(&logs).unwrap();
        std::os::unix::fs::symlink(elsewhere.join("x"), logs.join("ddi-20260101-000000-1.001.log"))
            .unwrap();
        let o = Options::new(logs.clone(), "ddi-20260101-000000-1".into());
        assert!(open(o, &[]).is_err(), "a link at the file's name");
        assert!(listed(&elsewhere).is_empty());
    }
}
