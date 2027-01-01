//! The books are counted a second time: by the job each night, and here after every test.

use std::cell::Cell;

use futures_util::FutureExt;
use openmind_contract::books::{BooksCheck, MoneyStatement};
use openmind_core::access::OwnWork;
use openmind_core::books::{CheckedPart, Mismatch, mismatches};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_ports::repos::jobs::JobName;
use openmind_ports::repos::{Ending, Repos, Store, Work};

use super::apart::Asking;
use super::office::{ANA, BO, Office};
use super::products::shop;
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::books::GetMoneyStatement;
use crate::jobs::{run_at_once, run_due};

/// Tests put passes there that nobody bought, so no sale of them is in the books.
const NEVER_SOLD: &str = "SELECT coalesce(sum(value_cents), 0) AS n
    FROM entitlements JOIN merchants USING (merchant_id)
    WHERE source = 'order' AND source_id IS NULL AND merchants.state IN ('live', 'paused')";

impl Office {
    /// Also in the middle of a test.
    pub fn books_agree(&self) {
        books_agree(&self.studio);
    }
}

pub fn books_agree(studio: &Studio) {
    let mut found = Vec::new();
    let read = studio.store.look(&mut |repos| {
        found = off(repos)?;
        Ok(())
    });
    assert_eq!((read, found), (Ok(()), vec![]));
}

fn off(repos: &dyn Repos) -> Result<Vec<Mismatch>, DbFault> {
    let mut found = Vec::new();
    for row in repos.books().merchants()? {
        if let Some(merchant) = KeepsBooks::check(row.id, row.zone, row.state) {
            let checks = repos.books().compare(merchant.id())?;
            found.extend(mismatches(&checks).map_err(|_| DbFault::TooLarge)?);
        }
    }
    Ok(found)
}

/// Whatever a test does with money, the books must agree with the rest in the end.
impl Drop for Studio {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            super::recorded::check(&self.store.0);
        }
        if std::thread::panicking() || self.is_spoiled.get() {
            return;
        }
        let mut found = Vec::new();
        let read = self.store.look(&mut |repos| {
            found = off(repos)?;
            Ok(())
        });
        assert_eq!(read, Ok(()));
        let over: i64 = found.iter().map(|one| one.over.get()).sum();
        let parts = found.iter().map(|one| one.part);
        let wrong: Vec<_> = parts
            .filter(|part| *part != CheckedPart::DeferredRevenue)
            .collect();
        assert_eq!((wrong, over), (vec![], self.count(NEVER_SOLD)));
    }
}

fn checked(office: &Office) -> Option<BooksCheck> {
    let january = pairs("from=2027-01-01&until=2027-01-31");
    read::<MoneyStatement>(office.ask::<GetMoneyStatement>(ANA, january)).check
}

fn night(office: &Office) {
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&Actor::Job(OwnWork::TimedJobs))
    };
    office.studio.script("DELETE FROM jobs;");
    assert!(run_at_once(&office.studio.store, &ask).is_ok());
}

#[test]
fn each_night_the_books_are_counted_a_second_time() {
    let office = shop();
    assert_eq!(checked(&office), None);
    assert!(office.gives_credit(BO, 500).is_ok());
    night(&office);
    let well = BooksCheck {
        at: office.now,
        off: Vec::new(),
    };
    assert_eq!(checked(&office), Some(well));
}

#[test]
fn what_differs_is_shown_and_left_as_it_is() {
    let office = shop();
    assert!(office.gives_credit(BO, 500).is_ok());
    // Behind our back.
    office.studio.script(
        "INSERT INTO credit_moves (move_id, merchant_id, person_id, amount_cents, reason, at)
         SELECT 'x', merchant_id, person_id, 300, 'given', at FROM credit_moves;",
    );
    office.studio.is_spoiled.set(true);
    for _ in 0..2 {
        night(&office);
        let part = CheckedPart::ClientCredit;
        // By the books, clients are owed less.
        let over = Cents::new(300).unwrap();
        assert_eq!(checked(&office).unwrap().off, [Mismatch { part, over }]);
    }
}

/// Cannot keep what the first job did, nor that it failed.
struct FullAtFirst<'a> {
    store: &'a dyn Store,
    left: Cell<u8>,
}

impl Store for FullAtFirst<'_> {
    fn change(&self, work: Work<'_, Ending>) -> Result<(), DbFault> {
        match self.left.replace(self.left.get().saturating_sub(1)) {
            0 => self.store.change(work),
            _ => Err(DbFault::Unavailable),
        }
    }

    fn look(&self, work: Work<'_, ()>) -> Result<(), DbFault> {
        self.store.look(work)
    }
}

#[test]
fn a_job_that_fails_altogether_does_not_stop_the_others_and_is_told() {
    let office = shop();
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&Actor::Job(OwnWork::TimedJobs))
    };
    office.studio.script("DELETE FROM jobs;");
    let store = FullAtFirst {
        store: &office.studio.store,
        left: Cell::new(2),
    };
    let breaths = Cell::new(0_usize);
    let done = run_due(&store, &ask, &JobName::INSIDE, None, async |now| {
        breaths.set(breaths.get().saturating_add(1));
        now
    });
    let went = done.now_or_never().unwrap();
    assert_eq!(went, Err(DbFault::Unavailable));
    let all = JobName::INSIDE.len();
    assert_eq!(breaths.get(), all, "others get in after each");
    let noted = office.studio.count("SELECT count(*) AS n FROM jobs");
    assert_eq!(usize::try_from(noted).unwrap().checked_add(1), Some(all));
}

#[test]
fn a_restore_between_two_jobs_makes_the_others_stand_still() {
    let office = shop();
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&Actor::Job(OwnWork::TimedJobs))
    };
    office.studio.script("DELETE FROM jobs;");
    let breaths = Cell::new(0_usize);
    let done = run_due(
        &office.studio.store,
        &ask,
        &JobName::INSIDE,
        None,
        async |now| {
            breaths.set(breaths.get().saturating_add(1));
            // As a restore leaves them: nothing runs until a person says so.
            for job in JobName::INSIDE {
                let sql = "INSERT INTO jobs (job, next_at) VALUES (?1, 9000000000000)
                       ON CONFLICT (job) DO UPDATE SET next_at = excluded.next_at";
                let job = serde_json::to_value(job).unwrap();
                let run = |tx: &_| Sql::run(tx, sql, &[job.as_str().into()]);
                office.studio.store.0.transact(run).unwrap();
            }
            now
        },
    );
    assert!(done.now_or_never().unwrap().is_ok());
    assert_eq!(breaths.get(), 1);
}

#[test]
fn each_owner_has_a_turn_and_then_the_next_night_comes() {
    let mut office = shop();
    office.studio.script(
        "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay',
           'USD', 'America/New_York', 'none', 'live', 1, 1);",
    );
    let counted = "SELECT count(*) AS n FROM book_checks";
    let turn = |office: &Office| {
        let ask = Ask {
            now: office.now,
            ..office.studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        assert!(run_at_once(&office.studio.store, &ask).is_ok());
        office.studio.count(counted)
    };
    let mut seen = Vec::new();
    for _ in 0..2 {
        seen.push(turn(&office));
        let later = jiff::SignedDuration::from_secs(5);
        office.now = office.now.checked_add(later).unwrap();
    }
    assert_eq!(seen, [1, 2]);
    // Three at night in New York.
    let night: jiff::Timestamp = "2027-01-06T08:00:00Z".parse().unwrap();
    let next = "SELECT next_at AS n FROM jobs WHERE job = 'check_books'";
    assert_eq!(office.studio.count(next), night.as_millisecond());
}

/// The next time that the job is due.
fn checked_beside(office: &Office) -> i64 {
    let ask = Ask {
        now: office.now,
        ..office.studio.ask(&Actor::Job(OwnWork::TimedJobs))
    };
    office.studio.script("UPDATE jobs SET next_at = 0;");
    let asking = Asking::at(&office.studio, office.now);
    let done = run_due(
        &office.studio.store,
        &ask,
        &JobName::INSIDE,
        Some(&asking),
        async |now| now,
    );
    assert!(done.now_or_never().unwrap().is_ok());
    let next = "SELECT next_at AS n FROM jobs WHERE job = 'check_books'";
    office.studio.count(next)
}

#[test]
fn the_copy_for_reports_counts_them_and_while_it_cannot_nobody_does() {
    let office = shop();
    assert!(office.gives_credit(BO, 500).is_ok());
    let ten_minutes = jiff::SignedDuration::from_mins(10);
    let later = office.now.checked_add(ten_minutes).unwrap();
    assert_eq!(checked_beside(&office), later.as_millisecond());
    assert_eq!(checked(&office), None);
    let faults = "SELECT faults_in_a_row AS n FROM jobs WHERE job = 'check_books'";
    assert_eq!(
        office.studio.count(faults),
        1,
        "if it goes on, someone hears of it"
    );

    Asking::at(&office.studio, office.now).fill();
    office
        .studio
        .script("UPDATE credit_moves SET amount_cents = amount_cents + 1;");
    office.studio.is_spoiled.set(true);
    assert!(checked_beside(&office) > later.as_millisecond());
    assert_eq!(office.studio.count(faults), 0);
    let found = checked(&office).unwrap();
    assert_eq!((found.at, found.off.len()), (office.now, 1));
}
