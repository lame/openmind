//! The copy for reports says the same as the live database, and comes back after every trouble.

use std::cell::{Cell, RefCell};

use async_trait::async_trait;
use futures_util::FutureExt;
use openmind_core::backup::Stock;
use openmind_core::ledger::Place;
use openmind_ports::apart::{AsksCopy, Batch, Question, Range, ReportsCopy, Said, Stands, Told};
use openmind_ports::service::{FaultKind, Service, ServiceFault, Step};
use openmind_store::apart::{CopyStore, Source, Wanted};
use openmind_testkit::ambient::SetClock;

use super::backups::NoBreath;
use super::*;
use crate::apart::{Heard, Tender};
use crate::pieces::Pieces;
use crate::reports::questions::answer as count;

/// A second database beside the one of a studio, as if it were far away.
pub struct Beside {
    copy: RefCell<CopyStore<Sqlite>>,
    wanted: Wanted,
    heard: Heard,
    /// How many calls get through before it cannot be reached.
    pub reachable: Cell<u32>,
    /// It counts for someone else.
    pub is_busy: Cell<bool>,
    /// How often it was filled from the beginning.
    pub begun: Cell<u32>,
    pub asked: Cell<u32>,
}

impl Default for Beside {
    fn default() -> Self {
        Self {
            copy: RefCell::new(CopyStore(Sqlite::new().unwrap())),
            wanted: Wanted::default(),
            heard: Heard::default(),
            reachable: Cell::new(u32::MAX),
            is_busy: Cell::default(),
            begun: Cell::default(),
            asked: Cell::default(),
        }
    }
}

impl Beside {
    fn reach(&self) -> Result<(), ServiceFault> {
        let left = self.reachable.get().checked_sub(1);
        self.reachable.set(left.unwrap_or_default());
        left.map(drop).ok_or(ServiceFault {
            service: Service::ReportsCopy,
            step: Step("reports_copy.test"),
            kind: FaultKind::Down,
            status: None,
            code: None,
            retry_after: None,
        })
    }

    /// As if the object was put back to an earlier day, or damaged.
    pub fn damage(&self, sql: &'static str) {
        self.copy.borrow().0.damage(sql).unwrap();
    }

    /// How it is now, to go back to.
    pub fn keep(&self) -> Sqlite {
        self.copy.borrow().0.copy().unwrap()
    }

    pub fn go_back(&self, to: Sqlite) {
        *self.copy.borrow_mut() = CopyStore(to);
    }

    /// Whether someone with this name is in it.
    pub fn knows(&self, name: &str) -> bool {
        let sql = "SELECT 1 AS n FROM people WHERE given_name = ?";
        let copy = self.copy.borrow();
        let found = copy
            .0
            .look(|tx| tx.rows(sql, &[name.into()], |row| row.int("n")));
        let found: Result<Vec<i64>, DbFault> = found;
        !found.unwrap().is_empty()
    }

    fn is_at(&self, place: &Place) -> bool {
        let stands = self.copy.borrow().stands().unwrap();
        stands.is_some_and(|stands| stands.filling.is_none() && stands.place == *place)
    }
}

#[async_trait(?Send)]
impl ReportsCopy for Beside {
    async fn stands(&self) -> Result<Option<Stands>, ServiceFault> {
        self.reach()?;
        Ok(self.copy.borrow().stands().unwrap())
    }

    async fn begin(&self, place: &Place, at: Timestamp) -> Result<Stands, ServiceFault> {
        self.reach()?;
        self.begun.set(self.begun.get() + 1);
        *self.copy.borrow_mut() = CopyStore(Sqlite::new().unwrap());
        Ok(self.copy.borrow().begin(place, at).unwrap())
    }

    async fn take(&self, batch: &Batch) -> Result<Option<Stands>, ServiceFault> {
        self.reach()?;
        // It has to go through the network.
        let sent = serde_json::to_string(batch).unwrap();
        let batch = serde_json::from_str(&sent).unwrap();
        let copy = self.copy.borrow();
        let now = if self.is_busy.get() {
            copy.stands()
        } else {
            copy.take(&batch)
        };
        Ok(now.unwrap())
    }

    async fn ask(&self, place: &Place, question: &Question) -> Result<Told, ServiceFault> {
        self.reach()?;
        if !self.is_at(place) {
            return Ok(Told::NotNow);
        }
        self.asked.set(self.asked.get() + 1);
        let pieces = Pieces::of(40);
        loop {
            let mut told = Err(DbFault::Unavailable);
            let looked = self.copy.borrow().look(&mut |numbers| {
                told = count(question, numbers, &pieces);
                Ok(())
            });
            looked.unwrap();
            if !pieces.go_on() {
                return Ok(Told::Answer(told.unwrap()));
            }
        }
    }

    async fn count(&self, place: &Place, range: &Range) -> Result<Option<Stock>, ServiceFault> {
        self.reach()?;
        let is_there = self.is_at(place);
        Ok(is_there.then(|| self.copy.borrow().count(range).unwrap()))
    }
}

/// The way to the copy of a studio at a time.
pub struct Asking<'a> {
    pub studio: &'a Studio,
    pub clock: SetClock,
}

impl<'a> Asking<'a> {
    pub fn at(studio: &'a Studio, now: Timestamp) -> Self {
        let clock = SetClock::at(now);
        Self { studio, clock }
    }

    fn with<T>(&self, work: impl AsyncFnOnce(Tender<'_>) -> T) -> T {
        let beside = &self.studio.beside;
        let original = Source {
            database: &self.studio.store.0,
            wanted: &beside.wanted,
        };
        let tender = Tender {
            original: &original,
            copy: beside,
            heard: &beside.heard,
            clock: &self.clock,
            breath: &NoBreath,
        };
        work(tender).now_or_never().unwrap()
    }

    /// Brings the copy up to date, however long that takes.
    pub fn fill(&self) {
        self.with(async |tender| tender.fill().await).unwrap();
    }

    /// Our own timed work on the copy, as it is due now. Answers when it comes back.
    pub fn tend(&self) -> Result<Timestamp, DbFault> {
        self.with(async |tender| crate::apart::run_due(tender, &self.studio.store).await)
    }
}

#[async_trait(?Send)]
impl AsksCopy for Asking<'_> {
    async fn ask(&self, question: &Question) -> Option<Said> {
        let said = self.with(async |tender| tender.ask(question).await);
        said.unwrap_or_default()
    }
}
