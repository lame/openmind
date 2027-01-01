//! What an object needs before it can answer, when getting it may have to wait for the outside.

use std::cell::{Cell, OnceCell, RefCell};
use std::fmt;
use std::future::Future;
use std::time::Duration;

use futures_util::future::{Either, select};
use futures_util::lock::Mutex;
use worker::Delay;

/// Everybody waits meanwhile, so an outside that does not answer is given up.
const LONGEST: Duration = Duration::from_secs(20);

/// Settled once, for good: with what was wanted, or with the reason why this copy of the object never
/// gets it. Until then it says what it waits for.
pub struct Waking<T> {
    settled: OnceCell<Result<T, String>>,
    waits_for: RefCell<String>,
    turn: Mutex<()>,
    tries: Cell<u32>,
}

impl<T> Default for Waking<T> {
    fn default() -> Self {
        Self {
            settled: OnceCell::new(),
            waits_for: RefCell::default(),
            turn: Mutex::new(()),
            tries: Cell::new(0),
        }
    }
}

impl<T> fmt::Debug for Waking<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Waking(..)")
    }
}

impl<T> Waking<T> {
    pub fn get(&self) -> Result<&T, String> {
        match self.settled.get() {
            Some(Ok(there)) => Ok(there),
            Some(Err(fault)) => Err(fault.clone()),
            None => Err(self.waits_for.borrow().clone()),
        }
    }

    pub fn is_settled(&self) -> bool {
        self.settled.get().is_some()
    }

    /// The first answer stays.
    pub fn settle(&self, answer: Result<T, String>) {
        self.settled.set(answer).ok();
    }

    pub fn wait_for(&self, what: String) {
        self.waits_for.replace(what);
    }

    /// Does `first`, and then `open` without a pause. One does it for all who come meanwhile. If
    /// `first` fails they all hear so, and whoever comes after that tries again. Only the one who did
    /// it is told here why it failed, so that it is noted once.
    pub async fn once(
        &self,
        first: impl Future<Output = Result<(), String>>,
        open: impl FnOnce(),
    ) -> Result<(), String> {
        if self.settled.get().is_some() {
            return Ok(());
        }
        let before = self.tries.get();
        let _turn = self.turn.lock().await;
        if self.settled.get().is_some() || self.tries.get() != before {
            return Ok(());
        }
        let went = match select(Box::pin(first), Delay::from(LONGEST)).await {
            Either::Left((went, _)) => went,
            Either::Right(_) => Err("the bucket did not answer in time".to_owned()),
        };
        self.tries.set(before.wrapping_add(1));
        match went {
            Ok(()) => {
                open();
                Ok(())
            }
            Err(fault) => {
                self.wait_for(fault.clone());
                Err(fault)
            }
        }
    }
}
