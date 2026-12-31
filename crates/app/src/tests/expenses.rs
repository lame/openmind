//! What was spent, the month next to others, and the journal, over the real SQL.

use jiff::civil::{Date, date};
use openmind_contract::books::{
    BeforeClosing, CloseMonth, Compared, CountCash, Journal, MonthReport, MonthReportLine,
    MonthState,
};
use openmind_contract::expenses::{AddExpense, ExpenseAdded, Expenses, RemoveExpense};
use openmind_core::expense::{ExpenseKind, PaidFrom};
use openmind_core::id::Expense;
use openmind_core::money::Cents;

use super::books::cents;
use super::office::{ANA, BO, Office};
use super::pay::{agreed, flat};
use super::products::shop;
use super::second_factor::read;
use super::*;
use crate::expenses::ListExpenses;
use crate::journal::ListJournal;
use crate::month::GetMonthReport;

const NOVEMBER: Date = date(2026, 11, 5);
const DECEMBER: Date = date(2026, 12, 5);

fn paid(kind: ExpenseKind, day: Date, amount: i64) -> AddExpense {
    AddExpense {
        kind,
        day,
        amount: cents(amount),
        ..AddExpense::example()
    }
}

fn code(outcome: Outcome) -> ProblemCode {
    outcome.unwrap_err().problem.code
}

impl Office {
    fn spends(&self, what: &AddExpense) -> Id<Expense> {
        let added: ExpenseAdded = read(self.act(ANA, what));
        added.expense_id
    }

    fn about<Q: Query>(&self, address: &str) -> Outcome {
        let sent = Sent {
            input: Input::Pairs(address),
            idempotency_key: None,
        };
        self.ask::<Q>(ANA, sent)
    }

    fn month(&self, day: Date) -> MonthReport {
        read(self.about::<GetMonthReport>(&format!("month={day}")))
    }

    fn spent(&self, from: Date, until: Date) -> Vec<(ExpenseKind, i64, bool)> {
        let all: Expenses = read(self.about::<ListExpenses>(&format!("from={from}&until={until}")));
        let items = all.items.into_iter();
        items
            .map(|one| (one.kind, one.amount.get(), one.is_removed))
            .collect()
    }

    fn closes(&self, through: Date) {
        let close = CloseMonth {
            merchant_id: None,
            through,
        };
        assert!(self.act(ANA, &close).is_ok());
    }
}

fn line(report: &MonthReport, expense: ExpenseKind) -> Option<&MonthReportLine> {
    let mut lines = report.lines.iter();
    lines.find(|line| line.expense == Some(expense))
}

fn compared([amount, before, year_before]: [i64; 3]) -> Compared {
    Compared {
        amount: cents(amount),
        before: cents(before),
        year_before: cents(year_before),
    }
}

#[test]
fn a_month_stands_next_to_the_one_before() {
    let office = shop();
    office.spends(&paid(ExpenseKind::Rent, NOVEMBER, 180_000));
    office.spends(&paid(ExpenseKind::Rent, DECEMBER, 185_000));
    office.spends(&paid(ExpenseKind::Supplies, DECEMBER, 2_500));
    let report = office.month(DECEMBER);
    assert_eq!(
        (report.from, report.until),
        (date(2026, 12, 1), date(2026, 12, 31))
    );
    assert_eq!(report.costs, compared([187_500, 180_000, 0]));
    assert_eq!(report.result, compared([-187_500, -180_000, 0]));
    assert!(report.has_before && !report.has_year_before);
    let rent = line(&report, ExpenseKind::Rent).unwrap();
    assert_eq!(rent.amounts, compared([185_000, 180_000, 0]));
    assert_eq!(report.lines.len(), 2, "nothing is left without a kind");
}

#[test]
fn tax_and_tips_that_are_passed_on_are_no_cost() {
    let office = shop();
    office.spends(&paid(ExpenseKind::SalesTax, DECEMBER, 700));
    office.spends(&paid(ExpenseKind::Tips, DECEMBER, 300));
    let report = office.month(DECEMBER);
    assert_eq!(report.costs, compared([0, 0, 0]));
    assert_eq!(report.tax, compared([0, 0, 0]), "none came in");
    assert_eq!(report.lines, []);
    let owed = office.studio.count(
        "SELECT sum(amount_cents) AS n FROM journal_lines
         WHERE account IN ('tax_payable', 'tips_payable')",
    );
    assert_eq!(owed, 1_000);
}

#[test]
fn what_was_wrong_is_gone_and_can_go_only_once() {
    let office = shop();
    let rent = office.spends(&paid(ExpenseKind::Rent, DECEMBER, 180_000));
    let remove = RemoveExpense { expense_id: rent };
    assert!(office.act(ANA, &remove).is_ok());
    assert_eq!(office.spent(date(2026, 12, 1), date(2026, 12, 31)), []);
    assert_eq!(office.month(DECEMBER).costs, compared([0, 0, 0]));
    assert_eq!(code(office.act(ANA, &remove)), ProblemCode::NotFound);
}

#[test]
fn a_closed_month_keeps_what_it_said() {
    let office = shop();
    let rent = office.spends(&paid(ExpenseKind::Rent, NOVEMBER, 180_000));
    office.closes(date(2026, 11, 30));
    // It was forgotten, and counts today.
    office.spends(&paid(ExpenseKind::Supplies, NOVEMBER, 2_500));
    assert!(office.act(ANA, &RemoveExpense { expense_id: rent }).is_ok());
    let november = (date(2026, 11, 1), date(2026, 11, 30));
    assert_eq!(
        office.spent(november.0, november.1),
        [(ExpenseKind::Rent, 180_000, true)]
    );
    assert_eq!(office.month(NOVEMBER).costs.amount, cents(180_000));
    let after = office.spent(date(2026, 12, 1), date(2027, 1, 31));
    assert_eq!(
        after,
        [
            (ExpenseKind::Rent, -180_000, true),
            (ExpenseKind::Supplies, 2_500, false),
        ]
    );
}

#[test]
fn the_drawer_has_less_after_something_was_paid_from_it() {
    let office = shop();
    let mats = AddExpense {
        from: PaidFrom::Drawer,
        ..paid(ExpenseKind::Supplies, DECEMBER, 2_500)
    };
    assert_eq!(code(office.act(ANA, &mats)), ProblemCode::WrongFields);
    office.spends(&AddExpense {
        studio_id: Some(id(1)),
        ..mats
    });
    let count = CountCash {
        expected: cents(-2_500),
        ..CountCash::example()
    };
    assert!(office.act(ANA, &count).is_ok());
}

#[test]
fn refuses_what_cannot_be() {
    let office = shop();
    let good = paid(ExpenseKind::Rent, DECEMBER, 100);
    let bad = [
        AddExpense {
            amount: cents(0),
            ..good.clone()
        },
        AddExpense {
            day: date(2027, 12, 1),
            ..good.clone()
        },
        AddExpense {
            day: date(2024, 1, 1),
            ..good.clone()
        },
        AddExpense {
            payee: " ".to_owned(),
            ..good.clone()
        },
        AddExpense {
            studio_id: Some(id(9)),
            ..good.clone()
        },
    ];
    for one in bad {
        assert_eq!(code(office.act(ANA, &one)), ProblemCode::WrongFields);
    }
    assert_eq!(code(office.act(BO, &good)), ProblemCode::NotAllowed);
    let early = Office::open();
    assert_eq!(code(early.act(ANA, &good)), ProblemCode::NotLive);
}

#[test]
fn says_what_to_look_at_before_closing() {
    let office = shop();
    let month = |month: i8| date(2026, month, 5);
    for paid_in in [10, 11] {
        office.spends(&paid(ExpenseKind::Rent, month(paid_in), 180_000));
    }
    office.spends(&AddExpense {
        studio_id: Some(id(1)),
        from: PaidFrom::Drawer,
        ..paid(ExpenseKind::Other, month(12), 500)
    });
    let (studio_id, studio) = (id(1), "X".to_owned());
    let missing = BeforeClosing::ExpenseMissing {
        expense: ExpenseKind::Rent,
    };
    assert_eq!(
        office.month(DECEMBER).to_do,
        [BeforeClosing::CashNotCounted { studio_id, studio }, missing]
    );
    // This month is not over yet.
    assert_eq!(office.month(date(2027, 1, 1)).to_do, []);
    office.closes(date(2026, 12, 31));
    let closed = office.month(DECEMBER);
    assert!(closed.state == MonthState::Closed && closed.to_do.is_empty());
}

#[test]
fn the_journal_comes_in_parts_and_every_entry_adds_up() {
    let office = shop();
    let rent = office.spends(&paid(ExpenseKind::Rent, DECEMBER, 180_000));
    assert!(office.act(ANA, &RemoveExpense { expense_id: rent }).is_ok());
    for _ in 0..500 {
        office.spends(&paid(ExpenseKind::Supplies, DECEMBER, 100));
    }
    let days = "from=2026-12-01&until=2026-12-31";
    let first: Journal = read(office.about::<ListJournal>(days));
    assert_eq!(first.items.len(), 500);
    let next = first.next.unwrap();
    let later: Journal = read(office.about::<ListJournal>(&format!("{days}&after={next}")));
    assert_eq!((later.items.len(), later.next), (2, None));
    let all: Vec<_> = first.items.into_iter().chain(later.items).collect();
    for entry in &all {
        assert_eq!(entry.payee.as_deref(), Some("Harbour Properties"));
        assert_eq!(
            Cents::sum(entry.lines.iter().map(|line| line.amount)),
            Ok(Cents::ZERO)
        );
    }
    let mut ids: Vec<_> = all.iter().map(|entry| &entry.entry_id).collect();
    ids.dedup();
    assert_eq!(ids.len(), 502);
}

#[test]
fn says_when_pay_of_the_month_or_before_was_not_released() {
    let mut office = Office::pays();
    assert!(office.act(ANA, &agreed(flat(5_000))).is_ok());
    office.gave(1, "2026-12-29", &["attended"]);
    let not_released = BeforeClosing::PayNotReleased {
        studio_id: id(1),
        studio: "X".to_owned(),
        people: 1,
        day: date(2026, 12, 28),
    };
    // That pay period ended in January.
    office.now = "2027-02-02T14:00:00Z".parse().unwrap();
    assert_eq!(office.month(DECEMBER).to_do, []);
    assert_eq!(office.month(date(2027, 1, 31)).to_do, [not_released]);
}

#[test]
fn says_when_stripe_is_behind_or_the_books_are_off() {
    let office = shop();
    assert_eq!(office.month(DECEMBER).to_do, []);
    office.studio.script(
        r#"INSERT INTO connections (connection_id, service, merchant_id, outside_account,
             credentials_sealed, via, state, switches_json, created_at)
           VALUES ('con_00000000010000000000000000', 'stripe', 'mer_00000000010000000000000000',
             'pk_test_51Example', 'sealed', 'key', 'working', '{}', 0);
           INSERT INTO balance_reads VALUES ('con_00000000010000000000000000', 0,
             unixepoch('2026-12-31 20:00') * 1000, 0, 0);
           INSERT INTO book_checks VALUES ('mer_00000000010000000000000000', 0,
             '[{"part":"receivable","over":100}]');"#,
    );
    let off = [BeforeClosing::StripeNotRead, BeforeClosing::BooksOff];
    assert_eq!(office.month(DECEMBER).to_do, off);
    // Nobody reads an account that is gone.
    office
        .studio
        .script("UPDATE connections SET state = 'removed', credentials_sealed = NULL");
    assert_eq!(office.month(DECEMBER).to_do, [BeforeClosing::BooksOff]);
}

#[test]
fn a_bill_from_before_the_books_began_here_is_refused() {
    let office = shop();
    office
        .studio
        .script("UPDATE merchants SET live_from_at = unixepoch('2026-12-05 15:00') * 1000");
    let early = paid(ExpenseKind::Rent, date(2026, 12, 4), 100);
    assert_eq!(code(office.act(ANA, &early)), ProblemCode::WrongFields);
    office.spends(&paid(ExpenseKind::Rent, DECEMBER, 100));
}

#[test]
fn another_merchant_has_its_own_bills_and_studios() {
    let office = shop();
    office.studio.script(
        "INSERT INTO merchants (merchant_id, name, currency, time_zone, tax_mode, state,
           live_from_at, created_at)
         VALUES ('mer_00000000020000000000000000', 'Bay', 'USD', 'America/New_York', 'none', 'live',
           1, 1);",
    );
    let theirs = AddExpense {
        merchant_id: Some(id(2)),
        ..paid(ExpenseKind::Rent, DECEMBER, 100)
    };
    office.spends(&theirs);
    let with_our_studio = AddExpense {
        studio_id: Some(id(1)),
        ..theirs
    };
    let refused = office.act(ANA, &with_our_studio);
    assert_eq!(code(refused), ProblemCode::WrongFields);
    assert_eq!(office.month(DECEMBER).costs.amount, Cents::ZERO);
    assert_eq!(office.spent(date(2026, 12, 1), date(2026, 12, 31)), []);
    let days = format!(
        "merchant_id={}&month={DECEMBER}",
        id::<openmind_core::id::Merchant>(2)
    );
    let report: MonthReport = read(office.about::<GetMonthReport>(&days));
    assert_eq!(
        (report.costs.amount, report.studios),
        (cents(100), Vec::new())
    );
}
