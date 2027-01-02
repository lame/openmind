//! Storage at another company for tests. Like the real one it takes each name only once.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_ports::ledger::{Added, Ledger, Writing};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};

/// How many names it lists at once, so that tests see more than one page.
const PAGE: usize = 3;

/// A name that was marked, with the bytes that it had.
pub type Marked = (String, LockedFile);

/// Its bytes, and until when nobody can remove it.
pub type LockedFile = (Vec<u8>, Timestamp);

#[derive(Debug, Default)]
pub struct Vault {
    /// Another one is another bucket.
    pub place: String,
    pub kept: RefCell<BTreeMap<String, LockedFile>>,
    pub is_down: Cell<bool>,
    /// Keeps the next file, and its answer gets lost.
    pub loses_answer: Cell<bool>,
    /// What was marked as replaced. Until it goes for good, each can still be read.
    pub marked: RefCell<Vec<Marked>>,
    /// The time over there.
    pub now: Cell<Timestamp>,
    /// When each writing arrived, by its name and its number.
    pub came: RefCell<BTreeMap<(String, usize), Timestamp>>,
    /// Our key may not mark anything.
    pub refuses_marks: Cell<bool>,
    /// Takes nothing whose name starts so.
    pub refuses_names: RefCell<Option<String>>,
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

    /// How many writings of this name were marked.
    fn earlier(&self, name: &str) -> usize {
        let marked = self.marked.borrow();
        marked.iter().filter(|(one, _)| one == name).count()
    }

    fn came_at(&self, name: &str, number: usize) -> Timestamp {
        let came = self.came.borrow();
        came.get(&(name.to_owned(), number))
            .copied()
            .unwrap_or_default()
    }

    pub fn names(&self) -> Vec<String> {
        self.kept.borrow().keys().cloned().collect()
    }
}

#[async_trait(?Send)]
impl Ledger for Vault {
    fn place(&self) -> &str {
        &self.place
    }

    async fn add(
        &self,
        name: &str,
        bytes: &[u8],
        locked_until: Timestamp,
    ) -> Result<Added, ServiceFault> {
        self.called()?;
        let refuses = self.refuses_names.borrow();
        if refuses
            .as_ref()
            .is_some_and(|start| name.starts_with(start))
        {
            return Err(down());
        }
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
        let number = (name.to_owned(), self.earlier(name));
        self.came.borrow_mut().insert(number, self.now.get());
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

    async fn writings_after(
        &self,
        start: &str,
        after: Option<&str>,
    ) -> Result<Vec<Writing>, ServiceFault> {
        self.called()?;
        let (kept, marked) = (self.kept.borrow(), self.marked.borrow());
        let mut names: Vec<_> = kept
            .keys()
            .chain(marked.iter().map(|(name, _)| name))
            .collect();
        names.sort_unstable();
        names.dedup();
        let names = names.into_iter().filter(|name| name.starts_with(start));
        let names = names.filter(|name| after.is_none_or(|after| name.as_str() > after));
        let writings = names.take(PAGE).flat_map(|name| {
            let many = self.earlier(name) + usize::from(kept.contains_key(name));
            (0..many).map(|number| Writing {
                name: name.clone(),
                version: number.to_string(),
                at: self.came_at(name, number),
            })
        });
        Ok(writings.collect())
    }

    async fn read_writing(&self, writing: &Writing) -> Result<Option<Vec<u8>>, ServiceFault> {
        self.called()?;
        let (kept, marked) = (self.kept.borrow(), self.marked.borrow());
        let of_name = marked.iter().filter(|(name, _)| *name == writing.name);
        let all = of_name.map(|(_, file)| file).chain(kept.get(&writing.name));
        let number = writing.version.parse().unwrap_or(usize::MAX);
        Ok(all.into_iter().nth(number).map(|(bytes, _)| bytes.clone()))
    }

    async fn replaced(&self, names: &[String]) -> Result<(), ServiceFault> {
        self.called()?;
        if self.refuses_marks.get() {
            return Err(down());
        }
        for name in names {
            if let Some(file) = self.kept.borrow_mut().remove(name) {
                self.marked.borrow_mut().push((name.clone(), file));
            }
        }
        Ok(())
    }

    async fn lock(&self, name: &str, until: Timestamp) -> Result<(), ServiceFault> {
        self.called()?;
        if let Some((_, locked)) = self.kept.borrow_mut().get_mut(name) {
            // Nobody can make one shorter.
            if until < *locked {
                return Err(down());
            }
            *locked = until;
        }
        Ok(())
    }
}
