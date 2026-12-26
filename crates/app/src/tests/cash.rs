//! Counting the cash drawer.

use openmind_contract::books::{CashDrawer, CountCash};
use openmind_contract::sales::{DeskPayment, DeskTender, OrderInfo, PaySale, SaleLine, StartSale};
use openmind_core::money::Cents;

use super::office::{ANA, BO, Office, wrong};
use super::products::{cents, on_sale, shop};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::cash::GetCashDrawer;

/// A shop that sold a pack for $100 in cash.
fn sold() -> Office {
    let office = shop();
    let pack = office.sells(&on_sale(10_000));
    let sale = StartSale {
        studio_id: id(1),
        buyer_id: Some(id(BO)),
        lines: vec![SaleLine {
            product_id: pack,
            quantity: 1,
            for_person_id: None,
            amount: None,
        }],
        discount: None,
        tip: Cents::ZERO,
    };
    let order: OrderInfo = read(office.act(ANA, &sale));
    let paid = PaySale {
        order_id: order.order_id,
        payments: vec![DeskPayment {
            with: DeskTender::Cash,
            amount: cents(10_000),
        }],
    };
    assert!(office.act(ANA, &paid).is_ok());
    office
}

fn count(counted: i64, banked: i64) -> CountCash {
    CountCash {
        studio_id: id(1),
        expected: cents(10_000),
        counted: cents(counted),
        banked: cents(banked),
        note: Some(" A coin was lost ".to_owned()),
    }
}

fn drawer(office: &Office, person: u8) -> Outcome {
    let studio: Id<openmind_core::id::Studio> = id(1);
    office.ask::<GetCashDrawer>(person, pairs(&format!("studio_id={studio}")))
}

#[test]
fn the_books_follow_what_is_in_the_drawer() {
    let office = sold();
    assert_eq!(
        read::<CashDrawer>(drawer(&office, ANA)).expected.get(),
        10_000
    );
    let counted: CashDrawer = read(office.act(ANA, &count(9_950, 8_000)));
    assert_eq!(counted.expected.get(), 1_950);
    let one = &counted.items[0];
    let amounts = [one.expected, one.counted, one.banked].map(Cents::get);
    assert_eq!(amounts, [10_000, 9_950, 8_000]);
    assert_eq!(one.note.as_deref(), Some("A coin was lost"));
    assert_eq!(one.by_name, "Ana Diaz");
    let books = ["cash_on_hand", "bank", "other_expense"];
    let books = books.map(|account| office.studio.holds(account));
    assert_eq!(books, [1_950, 8_000, 50]);
    // Something was sold since the page was opened.
    let late = office.act(ANA, &count(1_950, 0));
    assert_eq!(code(late), Some(ProblemCode::ChangedMeanwhile));
    let again = CountCash {
        expected: cents(1_950),
        ..count(1_950, 0)
    };
    let again: CashDrawer = read(office.act(ANA, &again));
    assert_eq!((again.expected.get(), again.items.len()), (1_950, 2));
    assert_eq!(again.items[0].counted.get(), 1_950, "the newest first");
}

#[test]
fn no_more_goes_to_the_bank_than_was_there() {
    let office = sold();
    for (wish, field) in [
        (count(-1, 0), "counted"),
        (count(100, 101), "banked"),
        (count(100, -1), "banked"),
    ] {
        let fields = wrong(office.act(ANA, &wish));
        assert!(fields.iter().any(|(name, _)| name == field), "{fields:?}");
    }
}

#[test]
fn only_who_sells_there_counts() {
    let office = sold();
    let refused = office.act(BO, &count(100, 0));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert_eq!(code(drawer(&office, BO)), Some(ProblemCode::NotAllowed));
    assert!(office.give(ANA, BO, Role::FrontDesk, Some(1)).is_ok());
    assert!(office.act(BO, &count(100, 0)).is_ok());
}
