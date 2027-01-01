//! The books, over the real SQL.

use jiff::civil::{Date, date};
use openmind_contract::books::{CloseMonth, MoneyStatement};
use openmind_core::books::{self as rules, EntryKind, Posting, Sale, SoldAs, SourceKind, Tender};
use openmind_core::merchant::{KeepsBooks, MerchantState};
use openmind_core::money::Cents;
use openmind_ports::repos::books::Source;
use openmind_ports::repos::{Ending, Repos, Store};

use super::office::{ANA, BO, Office, wrong};
use super::second_factor::read;
use super::*;
use crate::books::{GetMoneyStatement, Happened, correct, write};

pub(super) fn cents(amount: i64) -> Cents {
    Cents::new(amount).unwrap()
}

pub(super) fn about(kind: SourceKind, id: &str) -> Source {
    Source {
        kind,
        id: id.to_owned(),
    }
}

fn pack(amount: i64) -> Posting {
    rules::sale(&Sale {
        goods: vec![(SoldAs::Classes, cents(amount))],
        ..Sale::default()
    })
}

impl Office {
    fn within(
        &self,
        at: &str,
        work: impl Fn(&dyn Repos, &Ask<'_>, &Happened<'_>) -> Result<(), DbFault>,
        source: Source,
    ) -> Result<(), DbFault> {
        let zone = "America/New_York".parse().unwrap();
        let live = KeepsBooks::check(id(1), zone, MerchantState::Live).unwrap();
        let actor = owner(ANA);
        let ask = Ask {
            now: self.now,
            ..self.studio.ask(&actor)
        };
        let what = Happened {
            merchant: &live,
            studio: None,
            at: at.parse().unwrap(),
            source,
        };
        self.studio.store.change(&mut |repos| {
            work(repos, &ask, &what)?;
            Ok(Ending::Keep)
        })
    }

    pub(super) fn writes(&self, at: &str, source: Source, posting: Posting) -> Result<(), DbFault> {
        let entry = posting.unwrap();
        let work = |repos: &dyn Repos, ask: &Ask<'_>, what: &Happened<'_>| {
            write(repos, ask, what, entry.clone())
        };
        self.within(at, work, source)
    }

    fn statement(&self, from: Date, until: Date) -> MoneyStatement {
        let pairs = format!("from={from}&until={until}");
        let sent = Sent {
            input: Input::Pairs(&pairs),
            idempotency_key: None,
        };
        let whole = self.ask::<GetMoneyStatement>(ANA, sent).unwrap();
        let (in_pieces, _) = self.ask_in_pieces::<GetMoneyStatement>(ANA, sent, 1);
        assert_eq!(in_pieces.unwrap().body, whole.body, "{pairs}");
        read(Ok(whole))
    }

    fn entries(&self) -> i64 {
        self.studio
            .count("SELECT count(*) AS n FROM journal_entries")
    }
}

const DECEMBER_30: &str = "2026-12-30T15:00:00Z";

/// A ten-pack sold on December 30, and used once on that day and once on January 4.
fn with_a_pack() -> Office {
    let office = Office::open();
    let order = about(SourceKind::Order, "a");
    let payment = about(SourceKind::Payment, "a");
    let paid = rules::payment(Tender::Card, cents(12_000));
    let visit = || rules::earned(SoldAs::Classes, cents(1_200));
    for (at, source, posting) in [
        (DECEMBER_30, order, pack(12_000)),
        (DECEMBER_30, payment, paid),
        (DECEMBER_30, about(SourceKind::PassUse, "a"), visit()),
        (
            "2027-01-04T15:00:00Z",
            about(SourceKind::PassUse, "b"),
            visit(),
        ),
    ] {
        assert_eq!(office.writes(at, source, posting), Ok(()));
    }
    office
}

fn amounts(statement: &MoneyStatement) -> Vec<(&str, i64)> {
    let lines = statement.earned.iter().chain(&statement.standing);
    lines
        .map(|line| (line.account.as_str(), line.amount.get()))
        .collect()
}

#[test]
fn a_statement_shows_what_was_used_and_what_is_still_owed() {
    let office = with_a_pack();
    let december = office.statement(date(2026, 12, 1), date(2026, 12, 31));
    assert_eq!(december.currency, "USD");
    assert_eq!(december.result, cents(1_200));
    assert_eq!(
        amounts(&december),
        [
            ("revenue_classes", 1_200),
            ("deferred_revenue", 10_800),
            ("provider_clearing", 12_000),
        ]
    );
    let january = office.statement(date(2027, 1, 1), date(2027, 1, 31));
    assert_eq!(january.income, cents(1_200));
    assert_eq!(amounts(&january)[1], ("deferred_revenue", 9_600));
}

#[test]
fn the_same_thing_is_written_once_and_never_with_another_amount() {
    let office = with_a_pack();
    let order = || about(SourceKind::Order, "a");
    let before = office.entries();
    assert_eq!(office.writes(DECEMBER_30, order(), pack(12_000)), Ok(()));
    assert!(office.writes(DECEMBER_30, order(), pack(11_000)).is_err());
    assert_eq!(office.writes(DECEMBER_30, order(), Ok(None)), Ok(()));
    assert_eq!(office.entries(), before);
}

/// Changes the price of the pack to $110, as often as it is called.
fn corrects(office: &Office, amount: i64) -> Result<(), DbFault> {
    let source = about(SourceKind::Order, "a");
    let work = |repos: &dyn Repos, ask: &Ask<'_>, what: &Happened<'_>| {
        let last = repos.books().last(EntryKind::Sale, &what.source)?.unwrap();
        correct(repos, ask, what, &last.row, pack(amount).unwrap())
    };
    office.within(DECEMBER_30, work, source)
}

#[test]
fn a_correction_keeps_the_wrong_entry_and_stands_in_for_it() {
    let office = with_a_pack();
    assert_eq!(corrects(&office, 11_000), Ok(()));
    assert_eq!(corrects(&office, 10_000), Ok(()));
    assert_eq!(office.entries(), 8);
    let december = office.statement(date(2026, 12, 1), date(2026, 12, 31));
    let shown = amounts(&december);
    assert!(shown.contains(&("deferred_revenue", 8_800)), "{shown:?}");
}

fn close(through: Date) -> CloseMonth {
    CloseMonth {
        merchant_id: None,
        through,
    }
}

#[test]
fn a_closed_month_stays_as_it_is() {
    let office = with_a_pack();
    let december = || office.statement(date(2026, 12, 1), date(2026, 12, 31));
    let before = amounts(&december()).len();
    assert!(office.act(ANA, &close(date(2026, 12, 31))).is_ok());
    assert_eq!(corrects(&office, 11_000), Ok(()));
    let late = about(SourceKind::PassUse, "late");
    let visit = rules::earned(SoldAs::Classes, cents(1_200));
    assert_eq!(office.writes(DECEMBER_30, late, visit), Ok(()));
    let after = december();
    assert_eq!(after.income, cents(1_200));
    assert_eq!(amounts(&after).len(), before);
    assert_eq!(after.closed_through, Some(date(2026, 12, 31)));
    let january = office.statement(date(2027, 1, 1), date(2027, 1, 5));
    assert_eq!(january.income, cents(2_400));
    assert_eq!(amounts(&january)[1], ("deferred_revenue", 7_400));
}

#[test]
fn only_a_whole_month_that_is_over_is_closed_and_only_once() {
    let office = Office::open();
    for through in [date(2026, 12, 30), date(2027, 1, 31)] {
        let refused = office.act(ANA, &close(through));
        assert_eq!(wrong(refused)[0].0, "through", "{through}");
    }
    assert!(office.act(ANA, &close(date(2026, 12, 31))).is_ok());
    for through in [date(2026, 12, 31), date(2026, 11, 30)] {
        let refused = office.act(ANA, &close(through));
        assert_eq!(wrong(refused)[0].0, "through", "{through}");
    }
    let events = "SELECT count(*) AS n FROM events WHERE kind = 'BooksClosed'";
    assert_eq!(office.studio.count(events), 1);
}

#[test]
fn a_bookkeeper_closes_the_books_and_the_manager_of_one_studio_does_not() {
    let office = Office::open();
    let month = close(date(2026, 12, 31));
    assert!(office.give(ANA, BO, Role::Manager, Some(1)).is_ok());
    let refused = office.act(BO, &month);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(office.give(ANA, BO, Role::Bookkeeper, None).is_ok());
    assert!(office.act(BO, &month).is_ok());
}

#[test]
fn with_two_merchants_one_must_be_named() {
    let office = Office::open();
    office.studio.script(
        "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'EUR',
           'Europe/Madrid', 'inclusive', 'setup', NULL, 1);",
    );
    let month = close(date(2026, 12, 31));
    let refused = office.act(ANA, &month);
    assert_eq!(
        wrong(refused),
        [("merchant_id".to_owned(), FieldCode::Missing)]
    );
    let named = |number| CloseMonth {
        merchant_id: Some(id(number)),
        ..month.clone()
    };
    let first = office.statement(date(2026, 12, 1), date(2026, 12, 31));
    let owners = first.merchants.iter().map(|one| one.name.as_str());
    assert_eq!(
        owners.collect::<Vec<_>>(),
        [first.merchant_name.as_str(), "Bay"]
    );
    assert!(office.act(ANA, &named(2)).is_ok());
    let unknown = office.act(ANA, &named(3));
    assert_eq!(code(unknown), Some(ProblemCode::NotFound));
}
