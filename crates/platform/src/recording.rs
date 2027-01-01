//! Writes down what one request or one alarm does, while others run in between.

use std::cell::RefCell;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use openmind_core::telemetry::Work;

type Shared = Rc<RefCell<Work>>;

thread_local! {
    /// That of whatever runs right now. Each future puts its own here for as long as it runs.
    static NOW: RefCell<Option<Shared>> = const { RefCell::new(None) };
}

/// Notes something about what runs now. Nothing happens if nobody wants to know.
pub fn note(write: impl FnOnce(&mut Work)) {
    NOW.with_borrow(|now| {
        if let Some(work) = now {
            write(&mut work.borrow_mut());
        }
    });
}

/// Whether anybody wants to know.
pub fn is_on() -> bool {
    NOW.with_borrow(Option::is_some)
}

/// How many rows were read and written until now.
pub fn rows() -> u64 {
    NOW.with_borrow(|now| now.as_ref().map_or(0, |work| work.borrow().rows()))
}

#[derive(Debug)]
pub struct Recorded<F> {
    work: Shared,
    inner: Pin<Box<F>>,
}

/// Runs something to its end, and answers what it did too.
pub fn recorded<F: Future>(inner: F) -> Recorded<F> {
    Recorded {
        work: Shared::default(),
        inner: Box::pin(inner),
    }
}

impl<F: Future> Future for Recorded<F> {
    type Output = (F::Output, Work);

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let before = NOW.replace(Some(Rc::clone(&self.work)));
        let polled = self.inner.as_mut().poll(context);
        NOW.set(before);
        polled.map(|output| (output, self.work.take()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn poll<F: Future + Unpin>(future: &mut F) -> Poll<F::Output> {
        let mut context = Context::from_waker(std::task::Waker::noop());
        Pin::new(future).poll(&mut context)
    }

    /// Reads once before it waits and once after.
    async fn two_reads(rows: u64) {
        note(|work| work.ran(rows, 0));
        let mut has_waited = false;
        std::future::poll_fn(|_| {
            if std::mem::replace(&mut has_waited, true) {
                Poll::Ready(())
            } else {
                Poll::Pending
            }
        })
        .await;
        note(|work| work.ran(rows, 0));
    }

    #[test]
    fn two_that_run_in_turns_are_told_apart() {
        let (mut one, mut other) = (recorded(two_reads(1)), recorded(two_reads(10)));
        assert!(poll(&mut one).is_pending());
        assert!(poll(&mut other).is_pending());
        assert!(!is_on());
        let Poll::Ready(((), one)) = poll(&mut one) else {
            panic!("it has waited");
        };
        let Poll::Ready(((), other)) = poll(&mut other) else {
            panic!("it has waited");
        };
        assert_eq!((one.statements, one.rows_read), (2, 2));
        assert_eq!((other.statements, other.rows_read), (2, 20));
    }
}
