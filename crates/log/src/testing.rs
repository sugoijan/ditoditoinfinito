//! A capture for tests: the records made on one thread, kept as values
//! for the test to assert on (never stderr's text, never times but a fake
//! clock's), behind the one global dispatcher, so that tests running in
//! parallel on their threads do not see each other's.
//!
//! ```
//! let cap = ddi_log::testing::capture("debug");
//! ddi_log::warn!(target: "ddi::skin", skin = "Infinito", "Lua stopped");
//! let r = &cap.records()[0];
//! assert_eq!((r.target.as_ref(), r.message.as_str()), ("ddi::skin", "Lua stopped"));
//! ```
//!
//! A process where no shell installed the logger gets one at the first
//! capture: no writers, a filter that keeps nothing, so a thread that does
//! not capture records nothing.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use crate::filter::{Filter, Level};
use crate::record::Record;

struct Active {
    filter: Filter,
    records: Rc<RefCell<Vec<Record>>>,
}

thread_local! {
    static ACTIVE: RefCell<Option<Active>> = const { RefCell::new(None) };
    /// This thread's fake clock while it captures.
    static CLOCK: Cell<Option<Duration>> = const { Cell::new(None) };
}

/// This thread's records from now until the capture is dropped, those
/// `filter` keeps (the same syntax as `DDI_LOG`).
pub fn capture(filter: &str) -> Capture {
    let mut nothing = Filter::default();
    nothing.apply("*=off");
    crate::install(nothing, || Duration::ZERO);
    crate::CAPTURING.store(true, Ordering::Relaxed);
    crate::refresh();
    let (filter, _) = Filter::parse(filter);
    let records = Rc::new(RefCell::new(Vec::new()));
    ACTIVE.set(Some(Active {
        filter,
        records: records.clone(),
    }));
    CLOCK.set(Some(Duration::ZERO));
    Capture { records }
}

/// A thread's capture; dropped, the thread records nothing more.
pub struct Capture {
    records: Rc<RefCell<Vec<Record>>>,
}

impl Capture {
    /// The records so far, in their order.
    pub fn records(&self) -> Vec<Record> {
        self.records.borrow().clone()
    }

    /// The records so far, taken.
    pub fn take(&self) -> Vec<Record> {
        std::mem::take(&mut *self.records.borrow_mut())
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = ACTIVE.try_with(|a| a.replace(None));
        CLOCK.set(None);
    }
}

/// Field `name` of `r` as text: a text field's own words, unquoted, any
/// other value as its line writes it (none: no such field). The tests'
/// one reading (round S6C).
pub fn text(r: &Record, name: &str) -> Option<String> {
    r.field(name).map(|v| match v {
        crate::record::Value::Str(s) => s.clone(),
        v => v.to_string(),
    })
}

/// `r`'s line as stderr writes it, uncolored, without its thread's name
/// (a test's own, which the test runner names).
pub fn plain_line(r: &Record) -> String {
    Record {
        thread: None,
        ..r.clone()
    }
    .line()
}

/// This thread's fake clock moved on by `d` (it starts at zero with the
/// capture).
pub fn advance(d: Duration) {
    CLOCK.set(Some(CLOCK.get().unwrap_or_default() + d));
}

pub(crate) fn fake_now() -> Option<Duration> {
    CLOCK.get()
}

/// This thread's capture, where it has one. A thread's capture is gone
/// once its thread-locals are being destroyed: a record made by another
/// thread-local's destructor (a GPU device's, as a test's thread ends)
/// then finds none, rather than reaching a destroyed one (round QL).
fn active<R>(f: impl FnOnce(Option<&Active>) -> R) -> R {
    let mut f = Some(f);
    ACTIVE
        .try_with(|a| (f.take().unwrap())(a.borrow().as_ref()))
        .unwrap_or_else(|_| (f.take().unwrap())(None))
}

/// This thread captures.
pub(crate) fn capturing() -> bool {
    active(|a| a.is_some())
}

/// Whether this thread's capture keeps a record of `level` at `target`
/// (`None`: it does not capture).
pub(crate) fn allows(target: &str, level: Level) -> Option<bool> {
    active(|a| a.map(|a| a.filter.allows(target, level)))
}

/// `record` taken by this thread's capture, where it captures.
pub(crate) fn take(record: &Record) -> bool {
    active(|a| match a {
        Some(a) => {
            if a.filter.allows(&record.target, record.level) {
                a.records.borrow_mut().push(record.clone());
            }
            true
        }
        None => false,
    })
}
