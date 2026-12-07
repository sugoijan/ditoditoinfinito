//! Desktop's log file (`docs/plans/logging.md`): a line a record, written
//! by a thread of its own fed through a bounded queue, so that a frame
//! never waits on the disk; a full queue drops the record and counts it
//! (the count written once there is room). One file a run, in a folder of
//! the logs' own (the cache folder's `logs/`, named by the shell); past
//! [`Options::most_bytes`] the run goes on in its next file; only the
//! [`Options::keep`] newest files are kept (20 MiB at most by default).
//! Only names this writer makes are counted or removed
//! (`ddi-<UTC time>-<process>.<part>.log`), never a link.

use std::fs::File;
use std::io::{BufWriter, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::Writer;
use crate::record::Record;

/// A file's size before the run goes on in the next.
pub const MOST_BYTES: u64 = 4 * 1024 * 1024;
/// The files kept.
pub const KEEP: usize = 5;
/// Lines waiting for the file's thread.
pub const QUEUE: usize = 1024;
/// The most files one run makes (then it writes no more).
const MOST_PARTS: u32 = 999;

/// Where and how.
#[derive(Clone, Debug)]
pub struct Options {
    /// The logs' folder (made where it is not there).
    pub dir: PathBuf,
    /// The run's name, the files' stem ([`run_name`]).
    pub run: String,
    pub most_bytes: u64,
    pub keep: usize,
    pub queue: usize,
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

/// Part `part` of run `run`'s file name.
fn part_name(run: &str, part: u32) -> String {
    format!("{run}.{part:03}.log")
}

/// A name this writer makes.
fn ours(name: &str) -> bool {
    name.starts_with("ddi-") && name.ends_with(".log") && !name.contains(['/', '\\'])
}

/// The files of ours in `dir` beyond the `keep` newest removed (never
/// `current`, never a link or a folder).
fn prune(dir: &Path, keep: usize, current: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| ours(n))
        .collect();
    names.sort();
    let over = names.len().saturating_sub(keep);
    for n in names.into_iter().take(over) {
        let p = dir.join(&n);
        if p != current {
            let _ = std::fs::remove_file(p);
        }
    }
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
    dropped: Arc<AtomicU64>,
    /// The file being written now.
    path: Arc<Mutex<PathBuf>>,
}

/// The run's first file opened in `options.dir` (the oldest beyond the
/// kept removed), `header` its first lines, and its thread started.
pub fn open(options: Options, header: &[String]) -> std::io::Result<FileLog> {
    std::fs::create_dir_all(&options.dir)?;
    let first = options.dir.join(part_name(&options.run, 1));
    let file = File::create(&first)?;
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
        part: 1,
        dropped: dropped.clone(),
        told: 0,
        path: path.clone(),
    };
    std::thread::Builder::new()
        .name("ddi-log-file".into())
        .spawn(move || state.run(rx))?;
    Ok(FileLog {
        queue: tx,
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
        self.line(record.line());
    }

    /// Everything queued written out, waiting at most half a second.
    fn flush(&self) {
        let (tx, rx) = std::sync::mpsc::sync_channel(1);
        if self.queue.send(Message::Flush(tx)).is_ok() {
            let _ = rx.recv_timeout(Duration::from_millis(500));
        }
    }
}

struct Thread {
    options: Options,
    out: Option<BufWriter<File>>,
    written: u64,
    part: u32,
    dropped: Arc<AtomicU64>,
    /// The dropped records already said in the file.
    told: u64,
    path: Arc<Mutex<PathBuf>>,
}

impl Thread {
    fn run(mut self, rx: Receiver<Message>) {
        while let Ok(first) = rx.recv() {
            let mut next = Some(first);
            while let Some(m) = next.take() {
                match m {
                    Message::Line(l) => self.write(&l),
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
            let line = format!(
                "(the log's queue was full: {} records left out)",
                n - self.told
            );
            self.told = n;
            self.write(&line);
        }
    }

    fn write(&mut self, line: &str) {
        let bytes = line.len() as u64 + 1;
        if self.written + bytes > self.options.most_bytes && self.written > 0 {
            self.next_part();
        }
        if let Some(out) = &mut self.out
            && writeln!(out, "{line}").is_ok()
        {
            self.written += bytes;
        }
    }

    /// The run goes on in its next file; the oldest beyond the kept go.
    fn next_part(&mut self) {
        self.flush();
        self.out = None;
        if self.part >= MOST_PARTS {
            return;
        }
        self.part += 1;
        let path = self
            .options
            .dir
            .join(part_name(&self.options.run, self.part));
        let Ok(file) = File::create(&path) else {
            return;
        };
        prune(&self.options.dir, self.options.keep, &path);
        let mut out = BufWriter::new(file);
        let head = format!("(the run's log goes on from part {})", self.part - 1);
        let _ = writeln!(out, "{head}");
        self.written = head.len() as u64 + 1;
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
}
