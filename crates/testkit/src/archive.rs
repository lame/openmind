//! A bucket for tests.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use async_trait::async_trait;
use openmind_ports::backups::Archive;
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};

/// Keeps what it is given. It can fail at a call of a certain number, and spoil what it keeps.
#[derive(Debug, Default)]
pub struct Shelf {
    pub kept: RefCell<BTreeMap<String, Vec<u8>>>,
    /// Fails once, after so many more calls.
    pub fails_after: Cell<Option<u32>>,
    /// Loses the last byte of all it is given.
    pub spoils: Cell<bool>,
}

impl Shelf {
    fn called(&self) -> Result<(), ServiceFault> {
        let left = self.fails_after.get();
        self.fails_after
            .set(left.and_then(|left| left.checked_sub(1)));
        if left != Some(0) {
            return Ok(());
        }
        Err(ServiceFault {
            service: Service::Archive,
            step: Step("archive.test"),
            kind: FaultKind::Down,
            status: None,
            code: None,
            retry_after: None,
        })
    }
}

#[async_trait(?Send)]
impl Archive for Shelf {
    async fn put(&self, name: &str, mut bytes: Vec<u8>) -> Result<(), ServiceFault> {
        self.called()?;
        if self.spoils.get() {
            bytes.pop();
        }
        self.kept.borrow_mut().insert(name.to_owned(), bytes);
        Ok(())
    }

    async fn get(&self, name: &str) -> Result<Option<Vec<u8>>, ServiceFault> {
        self.called()?;
        Ok(self.kept.borrow().get(name).cloned())
    }

    async fn names(&self, start: &str) -> Result<Vec<String>, ServiceFault> {
        self.called()?;
        let kept = self.kept.borrow();
        let names = kept.keys().filter(|name| name.starts_with(start));
        Ok(names.cloned().collect())
    }

    async fn remove(&self, name: &str) -> Result<(), ServiceFault> {
        self.called()?;
        self.kept.borrow_mut().remove(name);
        Ok(())
    }

    async fn remove_all(&self, start: &str) -> Result<(), ServiceFault> {
        self.called()?;
        let mut kept = self.kept.borrow_mut();
        kept.retain(|name, _| !name.starts_with(start));
        Ok(())
    }
}
