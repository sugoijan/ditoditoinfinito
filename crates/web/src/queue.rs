//! A queue at something read once and kept: who comes while it is being read
//! waits, and finds it kept rather than reading it too. Pure, on the page's
//! one thread, so that its test runs natively.

use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::rc::Rc;
use std::task::{Poll, Waker};

/// Who may read: one at a time.
#[derive(Clone, Default)]
pub(crate) struct Queue(Rc<Inner>);

#[derive(Default)]
struct Inner {
    taken: Cell<bool>,
    waiting: RefCell<Vec<Waker>>,
}

/// The front of a [`Queue`], left once dropped (a read given up lets the
/// next one try).
pub(crate) struct Front(Rc<Inner>);

impl Queue {
    /// The front: at once where nobody has it.
    pub(crate) async fn front(&self) -> Front {
        poll_fn(|cx| {
            if self.0.taken.replace(true) {
                self.0.waiting.borrow_mut().push(cx.waker().clone());
                Poll::Pending
            } else {
                Poll::Ready(Front(self.0.clone()))
            }
        })
        .await
    }
}

impl Drop for Front {
    fn drop(&mut self) {
        self.0.taken.set(false);
        for w in self.0.waiting.take() {
            w.wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::task::Context;

    use super::*;

    /// Three who want one thing at once: the first's read fails, the
    /// second reads it, and the third finds it.
    #[test]
    fn what_is_being_read_is_not_read_again() {
        let queue = Queue::default();
        let (kept, reads) = (Cell::new(None), Cell::new(0));
        // The answer of the read under way, until taken.
        let answer: Cell<Option<Result<u32, ()>>> = Cell::new(None);
        let want = || async {
            let _front = queue.front().await;
            if let Some(v) = kept.get() {
                return Ok(v);
            }
            reads.set(reads.get() + 1);
            let read = poll_fn(|_| answer.take().map_or(Poll::Pending, Poll::Ready)).await;
            if let Ok(v) = read {
                kept.set(Some(v));
            }
            read
        };
        let mut three = [want(), want(), want()].map(Box::pin);
        let cx = &mut Context::from_waker(Waker::noop());
        let mut poll = |i: usize| three[i].as_mut().poll(cx);
        assert!((0..3).all(|i| poll(i).is_pending()));
        assert_eq!(reads.get(), 1);
        answer.set(Some(Err(())));
        assert_eq!(poll(0), Poll::Ready(Err(())));
        assert!(poll(1).is_pending() && poll(2).is_pending());
        answer.set(Some(Ok(7)));
        assert_eq!(poll(1), Poll::Ready(Ok(7)));
        assert_eq!(poll(2), Poll::Ready(Ok(7)));
        assert_eq!(reads.get(), 2);
    }
}
