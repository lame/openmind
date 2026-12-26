//! The books are counted a second time: by the job each night, and here after every test.

use openmind_contract::books::{BooksCheck, MoneyStatement};
use openmind_core::access::OwnWork;
use openmind_core::books::{CheckedPart, Mismatch, mismatches};
use openmind_core::merchant::KeepsBooks;
use openmind_core::money::Cents;
use openmind_ports::repos::{Repos, Store};

use super::office::{ANA, BO, Office};
use super::products::shop;
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::books::GetMoneyStatement;
use crate::jobs::run_due;

/// Tests put passes there that nobody bought, so no sale of them is in the books.
const NEVER_SOLD: &str = "SELECT coalesce(sum(value_cents), 0) AS n
    FROM entitlements JOIN merchants USING (merchant_id)
    WHERE source = 'order' AND source_id IS NULL AND merchants.state IN ('live', 'paused')";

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
    assert!(run_due(&office.studio.store, &ask).is_ok());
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
