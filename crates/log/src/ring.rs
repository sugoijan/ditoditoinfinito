//! The last records in memory, bounded by their count and their bytes
//! (the research's 512 records or 256 KiB, whichever first): what the
//! experimental settings copy and `__DDI_DEBUG.log` shows on the web, and
//! what desktop's file starts with when it opens after the run began.
//! Nothing here outlives the process.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use crate::Writer;
use crate::record::Record;

/// The ring's bounds by default.
pub const RECORDS: usize = 512;
pub const BYTES: usize = 256 * 1024;

pub struct Ring {
    most_records: usize,
    most_bytes: usize,
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    records: VecDeque<Record>,
    bytes: usize,
    /// Records pushed out by newer ones, since the start.
    dropped: u64,
}

impl Default for Ring {
    fn default() -> Ring {
        Ring::new(RECORDS, BYTES)
    }
}

impl Ring {
    pub fn new(most_records: usize, most_bytes: usize) -> Ring {
        Ring {
            most_records: most_records.max(1),
            most_bytes,
            held: Mutex::default(),
        }
    }

    fn held(&self) -> std::sync::MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The records held, the oldest first.
    pub fn records(&self) -> Vec<Record> {
        self.held().records.iter().cloned().collect()
    }

    /// Their lines ([`Record::line`]), one a line.
    pub fn text(&self) -> String {
        let mut s = String::new();
        for r in &self.held().records {
            s.push_str(&r.line());
            s.push('\n');
        }
        s
    }

    /// How many records it holds, and how many went to make room.
    pub fn counts(&self) -> (usize, u64) {
        let h = self.held();
        (h.records.len(), h.dropped)
    }
}

impl Writer for Ring {
    fn write(&self, record: &Record) {
        // Kept with the places named (`redact`): what a player copies.
        let record = crate::redact::record(record).into_owned();
        let weight = record.weight();
        let mut h = self.held();
        h.records.push_back(record);
        h.bytes += weight;
        while h.records.len() > self.most_records
            || (h.bytes > self.most_bytes && h.records.len() > 1)
        {
            if let Some(old) = h.records.pop_front() {
                h.bytes -= old.weight();
                h.dropped += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filter::Level;
    use crate::record::{Kind, Value};
    use std::time::Duration;

    fn record(i: usize, text: usize) -> Record {
        Record {
            time: Duration::from_millis(i as u64),
            level: Level::Info,
            target: "ddi::test".into(),
            spans: vec![],
            message: format!("{i}"),
            fields: vec![("pad", Value::Str("x".repeat(text)))],
            kind: Kind::Event,
            thread: None,
        }
    }

    #[test]
    fn the_ring_keeps_the_newest_by_count() {
        let ring = Ring::new(3, usize::MAX);
        for i in 0..10 {
            ring.write(&record(i, 0));
        }
        let kept: Vec<String> = ring.records().into_iter().map(|r| r.message).collect();
        assert_eq!(kept, ["7", "8", "9"]);
        assert_eq!(ring.counts(), (3, 7));
        assert_eq!(ring.text().lines().count(), 3);
    }

    #[test]
    fn the_ring_keeps_the_newest_by_bytes_and_always_the_last() {
        let one = record(0, 1000).weight();
        let ring = Ring::new(100, one * 2 + one / 2);
        for i in 0..5 {
            ring.write(&record(i, 1000));
        }
        let kept: Vec<String> = ring.records().into_iter().map(|r| r.message).collect();
        assert_eq!(kept, ["3", "4"]);
        // One larger than the bound is still kept, alone.
        let ring = Ring::new(100, 10);
        ring.write(&record(0, 100));
        ring.write(&record(1, 100));
        assert_eq!(ring.counts(), (1, 1));
    }

    #[test]
    fn the_default_bounds_hold_under_many_records() {
        let ring = Ring::default();
        for i in 0..5000 {
            ring.write(&record(i, i % 700));
        }
        let (n, dropped) = ring.counts();
        assert!(n <= RECORDS);
        assert_eq!(n as u64 + dropped, 5000);
        let bytes: usize = ring.records().iter().map(Record::weight).sum();
        assert!(bytes <= BYTES, "{bytes}");
    }
}
