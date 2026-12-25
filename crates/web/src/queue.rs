//! A queue at something read once and kept: who comes while it is being read
//! waits, and finds it kept rather than reading it too; who has waited long
//! enough reads it after all. Pure, on the page's one thread, so that its
//! test runs natively.

use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::pin::pin;
use std::rc::Rc;
use std::task::{Poll, Waker};

/// Who may read: one at a time, and who tired of waiting for that one.
#[derive(Clone, Default)]
pub(crate) struct Queue(Rc<Inner>);

#[derive(Default)]
struct Inner {
    taken: Cell<bool>,
    waiting: RefCell<Vec<Waker>>,
}

/// What a wait at a [`Queue`] ends with.
pub(crate) enum Turn<T> {
    /// It is kept.
    Kept(T),
    /// It is the caller's to read, and to keep before it leaves this.
    Read(Reader),
}

/// One who reads, until dropped (a read given up lets the next one try).
pub(crate) struct Reader {
    queue: Rc<Inner>,
    /// At the front, not one who tired of waiting for it.
    front: bool,
}

impl Queue {
    /// What `kept` finds, or the caller's turn to read it: at once where
    /// nobody reads, else once the one at the front has left, or once
    /// `patience` ends, begun with the wait (a read may never end). The
    /// front's read goes on meanwhile.
    pub(crate) async fn turn<T>(
        &self,
        kept: impl Fn() -> Option<T>,
        patience: impl Future<Output = ()>,
    ) -> Turn<T> {
        let mut patience = pin!(patience);
        poll_fn(|cx| {
            if let Some(kept) = kept() {
                return Poll::Ready(Turn::Kept(kept));
            }
            let front = !self.0.taken.replace(true);
            if front || patience.as_mut().poll(cx).is_ready() {
                let queue = self.0.clone();
                return Poll::Ready(Turn::Read(Reader { queue, front }));
            }
            self.0.waiting.borrow_mut().push(cx.waker().clone());
            Poll::Pending
        })
        .await
    }
}

impl Reader {
    /// Nobody else is known to be reading it.
    pub(crate) fn alone(&self) -> bool {
        self.front
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        if self.front {
            self.queue.taken.set(false);
        }
        for w in self.queue.waiting.take() {
            w.wake();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::task::Context;

    use super::*;

    /// Something read once and kept, as its readers come to it.
    #[derive(Default)]
    struct Read {
        queue: Queue,
        kept: Cell<Option<u32>>,
        reads: Cell<usize>,
        /// Each read's answer, by its number, until taken.
        answers: [Cell<Option<Result<u32, ()>>>; 3],
    }

    impl Read {
        /// One who wants it and waits until `tired`.
        async fn want(&self, tired: &Cell<bool>) -> Result<u32, ()> {
            let patience = poll_fn(|_| match tired.get() {
                true => Poll::Ready(()),
                false => Poll::Pending,
            });
            let _reader = match self.queue.turn(|| self.kept.get(), patience).await {
                Turn::Kept(v) => return Ok(v),
                Turn::Read(reader) => reader,
            };
            let answer = &self.answers[self.reads.replace(self.reads.get() + 1)];
            let read = poll_fn(|_| answer.take().map_or(Poll::Pending, Poll::Ready)).await;
            if let Ok(v) = read {
                self.kept.set(Some(v));
            }
            read
        }
    }

    /// Three who want one thing at once: the first's read fails, the
    /// second reads it, and the third finds it.
    #[test]
    fn what_is_being_read_is_not_read_again() {
        let (read, tired) = (Read::default(), Cell::new(false));
        let mut three = [(); 3].map(|()| Box::pin(read.want(&tired)));
        let cx = &mut Context::from_waker(Waker::noop());
        let mut poll = |i: usize| three[i].as_mut().poll(cx);
        assert!((0..3).all(|i| poll(i).is_pending()));
        assert_eq!(read.reads.get(), 1);
        read.answers[0].set(Some(Err(())));
        assert_eq!(poll(0), Poll::Ready(Err(())));
        assert!(poll(1).is_pending() && poll(2).is_pending());
        read.answers[1].set(Some(Ok(7)));
        assert_eq!(poll(1), Poll::Ready(Ok(7)));
        assert_eq!(poll(2), Poll::Ready(Ok(7)));
        assert_eq!(read.reads.get(), 2);
    }

    /// A read that never ends holds nobody up for good: who has waited
    /// long enough reads by itself, and what it kept is found by one still
    /// waiting, woken for it, and at once by one who comes later.
    #[test]
    fn a_read_that_never_ends_is_not_waited_for_without_end() {
        struct Woken(std::sync::atomic::AtomicBool);
        impl std::task::Wake for Woken {
            fn wake(self: std::sync::Arc<Self>) {
                self.0.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let (read, tired, patient) = (Read::default(), Cell::new(false), Cell::new(false));
        let [mut stalled, mut second, mut third, mut late] =
            [&patient, &tired, &patient, &patient].map(|t| Box::pin(read.want(t)));
        let woken = std::sync::Arc::new(Woken(false.into()));
        let waker = Waker::from(woken.clone());
        let (cx, third_cx) = (
            &mut Context::from_waker(Waker::noop()),
            &mut Context::from_waker(&waker),
        );
        assert!(stalled.as_mut().poll(cx).is_pending());
        assert!(second.as_mut().poll(cx).is_pending());
        assert!(third.as_mut().poll(third_cx).is_pending());
        assert_eq!(read.reads.get(), 1);
        tired.set(true);
        assert!(second.as_mut().poll(cx).is_pending());
        assert!(third.as_mut().poll(third_cx).is_pending());
        assert_eq!(read.reads.get(), 2);
        read.answers[1].set(Some(Ok(7)));
        assert_eq!(second.as_mut().poll(cx), Poll::Ready(Ok(7)));
        assert!(woken.0.load(std::sync::atomic::Ordering::Relaxed));
        assert_eq!(third.as_mut().poll(third_cx), Poll::Ready(Ok(7)));
        assert_eq!(late.as_mut().poll(cx), Poll::Ready(Ok(7)));
        assert_eq!(read.reads.get(), 2);
        // The first's answer, if it ever comes, is its own.
        read.answers[0].set(Some(Ok(7)));
        assert_eq!(stalled.as_mut().poll(cx), Poll::Ready(Ok(7)));
    }
}
