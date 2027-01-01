//! Storage at another company for tests. Like the real one it takes each name only once.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_ports::ledger::{Added, Ledger};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};

/// How many names it lists at once, so that tests see more than one page.
const PAGE: usize = 3;

/// Its bytes, and until when nobody can remove it.
pub type LockedFile = (Vec<u8>, Timestamp);

#[derive(Debug, Default)]
pub struct Vault {
    pub kept: RefCell<BTreeMap<String, LockedFile>>,
    pub is_down: Cell<bool>,
    /// Keeps the next file, and its answer gets lost.
    pub loses_answer: Cell<bool>,
    /// Takes no more after so many.
    pub stops_after: Cell<Option<usize>>,
}

fn down() -> ServiceFault {
    ServiceFault {
        service: Service::AmazonS3,
        step: Step("ledger.test"),
        kind: FaultKind::Down,
        status: None,
        code: None,
        retry_after: None,
    }
}

impl Vault {
    fn called(&self) -> Result<(), ServiceFault> {
        if self.is_down.get() {
            Err(down())
        } else {
            Ok(())
        }
    }

    pub fn names(&self) -> Vec<String> {
        self.kept.borrow().keys().cloned().collect()
    }
}

#[async_trait(?Send)]
impl Ledger for Vault {
    async fn add(
        &self,
        name: &str,
        bytes: &[u8],
        locked_until: Timestamp,
    ) -> Result<Added, ServiceFault> {
        self.called()?;
        let mut kept = self.kept.borrow_mut();
        if let Some((there, _)) = kept.get(name) {
            let is_same = there == bytes;
            return Ok(if is_same { Added::Before } else { Added::Taken });
        }
        if self
            .stops_after
            .get()
            .is_some_and(|most| kept.len() >= most)
        {
            return Err(down());
        }
        kept.insert(name.to_owned(), (bytes.to_vec(), locked_until));
        if self.loses_answer.take() {
            return Err(down());
        }
        Ok(Added::Now)
    }

    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        self.called()?;
        let kept = self.kept.borrow();
        Ok(kept.get(name).map(|(bytes, _)| bytes.clone()))
    }

    async fn names_after(
        &self,
        start: &str,
        after: Option<&str>,
    ) -> Result<Vec<String>, ServiceFault> {
        self.called()?;
        let kept = self.kept.borrow();
        let names = kept.keys().filter(|name| name.starts_with(start));
        let names = names.filter(|name| after.is_none_or(|after| name.as_str() > after));
        Ok(names.take(PAGE).cloned().collect())
    }
}
