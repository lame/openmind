//! Gift cards, from the sale to the credit, and what the books say about them.

mod restored;

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use openmind_contract::gift_cards::{
    GetGiftCardCode, GiftCardCode, GiftCardInfo, GiftCardUsed, UseGiftCard, UseGiftCardForClient,
};
use openmind_contract::products::CreateProduct;
use openmind_contract::sales::{
    DeskPayment, DeskTender, GetOrder, OrderInfo, PaySale, RefundOrder, SaleDiscount, SaleLine,
    StartSale,
};
use openmind_core::access::OwnWork;
use openmind_core::gift_card::GiftCardState;
use openmind_core::id::Product;
use openmind_core::money::Cents;
use openmind_core::product::{CustomAmount, GiftCardTerms, Lasts, ProductTerms};

use super::office::{ANA, BO, CY, Office, wrong};
use super::products::{cents, on_sale, shop};
use super::sales::back;
use super::schedule::pairs;
use super::second_factor::read;
use super::*;
use crate::jobs::run_at_once;

pub fn gift_card(lasts: Lasts) -> CreateProduct {
    CreateProduct {
        terms: ProductTerms::GiftCard(GiftCardTerms {
            choices: BTreeSet::from([cents(5_000)]),
            custom: Some(CustomAmount {
                least: cents(1_000),
                most: cents(20_000),
            }),
            lasts,
        }),
        coverage: Vec::new(),
        price: None,
        ..on_sale(0)
    }
}

impl Office {
    pub fn code_of(&self, person: u8, card: &GiftCardInfo) -> Outcome {
        let asked = format!("gift_card_id={}", card.gift_card_id);
        self.ask::<GetGiftCardCode>(person, pairs(&asked))
    }

    pub fn shows_code(&self, person: u8, card: &GiftCardInfo) -> UseGiftCard {
        let shown: GiftCardCode = read(self.code_of(person, card));
        UseGiftCard { code: shown.code }
    }
}

struct Desk {
    office: Office,
    card: Id<Product>,
}

impl Desk {
    fn open(lasts: Lasts) -> Self {
        let office = shop();
        let card = office.sells(&gift_card(lasts));
        Self { office, card }
    }

    /// The discount changes nothing, because a gift card is worth what it costs.
    fn begins(&self, buyer: Option<u8>, (quantity, amount): (u32, i64)) -> OrderInfo {
        let line = SaleLine {
            product_id: self.card.clone(),
            quantity,
            for_person_id: None,
            amount: Some(cents(amount)),
        };
        let sale = StartSale {
            studio_id: id(1),
            buyer_id: buyer.map(id),
            lines: vec![line],
            discount: Some(SaleDiscount::Amount { amount: cents(100) }),
            tip: Cents::ZERO,
        };
        read(self.office.act(ANA, &sale))
    }

    fn pays(&self, order: OrderInfo, parts: &[(DeskTender, i64)]) -> OrderInfo {
        let payments = parts.iter().map(|&(with, amount)| DeskPayment {
            with,
            amount: cents(amount),
        });
        let paid = PaySale {
            order_id: order.order_id,
            payments: payments.collect(),
        };
        read(self.office.act(ANA, &paid))
    }

    /// Paid in cash.
    fn sells(&self, buyer: Option<u8>, wanted: (u32, i64)) -> OrderInfo {
        let order = self.begins(buyer, wanted);
        let total = order.total.get();
        self.pays(order, &[(DeskTender::Cash, total)])
    }

    fn brings(&self, person: u8, code: UseGiftCard) -> Outcome {
        let used = UseGiftCardForClient {
            studio_id: id(1),
            person_id: id(person),
            code: code.code,
        };
        self.office.act(ANA, &used)
    }

    fn holds(&self, account: &str) -> i64 {
        self.office.studio.holds(account)
    }

    fn state(&self, order: &OrderInfo) -> GiftCardState {
        let asked = format!("order_id={}", order.order_id);
        let order = read(self.office.ask::<GetOrder>(ANA, pairs(&asked)));
        card(&order, 0).state
    }

    fn comes_to(&mut self, now: &str) {
        self.office.now = now.parse().unwrap();
        let ask = Ask {
            now: self.office.now,
            ..self.office.studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        run_at_once(&self.office.studio.store, &ask).unwrap();
    }
}

fn card(order: &OrderInfo, place: usize) -> GiftCardInfo {
    order.lines[place].gift_card.clone().unwrap()
}

#[test]
fn each_card_has_a_code_that_the_buyer_and_the_desk_can_see() {
    let desk = Desk::open(Lasts::Forever);
    let order = desk.sells(Some(BO), (2, 5_000));
    assert_eq!((order.total, order.lines.len()), (cents(10_000), 2));
    assert_eq!(desk.holds("gift_card_liability"), -10_000);
    let [first, second] = [card(&order, 0), card(&order, 1)];
    let own = desk.office.shows_code(BO, &first).code;
    assert_eq!(own, desk.office.shows_code(ANA, &first).code);
    assert_ne!(own, desk.office.shows_code(BO, &second).code);
    let other = code(desk.office.code_of(CY, &first));
    assert_eq!(other, Some(ProblemCode::NotFound));
}

#[test]
fn a_card_becomes_credit_once_for_whoever_has_the_code() {
    let desk = Desk::open(Lasts::Forever);
    let order = desk.sells(Some(BO), (1, 7_550));
    let gift = desk.office.shows_code(BO, &card(&order, 0));
    let used: GiftCardUsed = read(desk.office.act(CY, &gift));
    assert_eq!((used.amount, used.currency.as_str()), (cents(7_550), "USD"));
    assert_eq!(desk.office.credit_left(CY), 7_550);
    assert_eq!(desk.holds("gift_card_liability"), 0);
    for again in [desk.office.act(BO, &gift), desk.brings(BO, gift.clone())] {
        assert_eq!(code(again), Some(ProblemCode::GiftCardOver));
    }
    // It cannot be paid back any more.
    let refused = desk.office.act(ANA, &back(&order, 0, 7_550));
    assert_eq!(code(refused), Some(ProblemCode::GiftCardOver));
}

#[test]
fn someone_without_an_account_can_buy_one_and_the_desk_can_take_one() {
    let desk = Desk::open(Lasts::Forever);
    let order = desk.sells(None, (1, 5_000));
    let gift = desk.office.shows_code(ANA, &card(&order, 0));
    // Person 4 was archived.
    assert_eq!(wrong(desk.brings(4, gift.clone()))[0].0, "person_id");
    assert!(desk.brings(CY, gift).is_ok());
    assert_eq!(desk.office.credit_left(CY), 5_000);
}

#[test]
fn a_card_is_paid_back_whole_and_is_worth_nothing_then() {
    let desk = Desk::open(Lasts::Forever);
    let order = desk.sells(Some(BO), (1, 5_000));
    let gift = desk.office.shows_code(BO, &card(&order, 0));
    let half = desk.office.act(ANA, &back(&order, 0, 2_500));
    assert_eq!(wrong(half)[0].0, "amount");
    assert!(desk.office.act(ANA, &back(&order, 0, 5_000)).is_ok());
    assert_eq!(desk.state(&order), GiftCardState::Void);
    let holds = (
        desk.holds("gift_card_liability"),
        desk.holds("cash_on_hand"),
    );
    assert_eq!(holds, (0, 0));
    let refused = desk.office.act(CY, &gift);
    assert_eq!(code(refused), Some(ProblemCode::GiftCardOver));
}

#[test]
fn a_card_that_two_payments_paid_goes_back_in_two_parts() {
    let desk = Desk::open(Lasts::Forever);
    assert!(desk.office.gives_credit(BO, 2_000).is_ok());
    let order = desk.begins(Some(BO), (1, 5_000));
    let parts = [(DeskTender::Credit, 2_000), (DeskTender::Cash, 3_000)];
    let order = desk.pays(order, &parts);
    assert!(desk.office.act(ANA, &back(&order, 0, 2_000)).is_ok());
    assert_eq!(desk.state(&order), GiftCardState::Void);
    assert_eq!(desk.holds("gift_card_liability"), -3_000);
    desk.office.books_agree();
    let rest = RefundOrder {
        payment_id: order.payments[1].payment_id.clone(),
        ..back(&order, 0, 3_000)
    };
    assert!(desk.office.act(ANA, &rest).is_ok());
    assert_eq!(desk.holds("gift_card_liability"), 0);
    assert_eq!(desk.office.credit_left(BO), 2_000);
}

#[test]
fn a_card_that_nobody_used_in_time_is_income() {
    let mut desk = Desk::open(Lasts::Days(NonZeroU16::new(30).unwrap()));
    let order = desk.sells(Some(BO), (1, 5_000));
    let gift = desk.office.shows_code(BO, &card(&order, 0));
    let last = card(&order, 0).last_day.unwrap();
    desk.comes_to(&format!("{last}T20:00:00Z"));
    assert_eq!(desk.state(&order), GiftCardState::Active);
    // It is over before the books say so.
    let late = format!("{}T20:00:00Z", last.tomorrow().unwrap());
    desk.office.now = late.parse().unwrap();
    assert_eq!(desk.state(&order), GiftCardState::Expired);
    let refused = [
        desk.office.act(CY, &gift),
        desk.office.act(ANA, &back(&order, 0, 5_000)),
    ];
    assert_eq!(refused.map(code), [Some(ProblemCode::GiftCardOver); 2]);
    assert_eq!(desk.holds("breakage_income"), 0);
    desk.comes_to(&late);
    let books = ["gift_card_liability", "breakage_income"];
    assert_eq!(books.map(|account| desk.holds(account)), [0, -5_000]);
}

#[test]
fn the_last_day_ends_by_the_clock_of_the_merchant() {
    let mut desk = Desk::open(Lasts::Days(NonZeroU16::new(30).unwrap()));
    let west = "UPDATE merchants SET time_zone = 'America/Los_Angeles';";
    desk.office.studio.script(west);
    let order = desk.sells(Some(BO), (1, 5_000));
    let last = card(&order, 0).last_day.unwrap();
    // It is half past nine in the evening there, and the next day in New York.
    desk.comes_to(&format!("{}T05:30:00Z", last.tomorrow().unwrap()));
    assert_eq!(desk.state(&order), GiftCardState::Active);
    let gift = desk.office.shows_code(BO, &card(&order, 0));
    assert!(desk.office.act(CY, &gift).is_ok());
}

/// Another owner in the same franchise, with a studio of their own.
const OTHER_OWNER: &str = "INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay',
       'USD', 'America/New_York', 'none', 'live', 1, 1);
     INSERT INTO studios VALUES ('stu_00000000020000000000000000', 'both',
       'mer_00000000020000000000000000', 'y', 'Y', 'America/New_York', 'en', '{}', 'open', 0, 1);";

#[test]
fn another_owner_takes_neither_the_card_nor_the_credit() {
    let desk = Desk::open(Lasts::Forever);
    desk.office.studio.script(OTHER_OWNER);
    let order = desk.sells(Some(BO), (1, 5_000));
    let gift = desk.office.shows_code(BO, &card(&order, 0));
    let there = UseGiftCardForClient {
        studio_id: id(2),
        person_id: id(CY),
        code: gift.code.clone(),
    };
    let refused = desk.office.act(ANA, &there);
    assert_eq!(code(refused), Some(ProblemCode::UnknownGiftCard));
    assert!(desk.brings(CY, gift).is_ok());
    let mat = desk.office.sells(&CreateProduct {
        merchant_id: Some(id(2)),
        terms: ProductTerms::Retail,
        coverage: Vec::new(),
        ..on_sale(3_000)
    });
    let sale = StartSale {
        studio_id: id(2),
        buyer_id: Some(id(CY)),
        lines: vec![SaleLine {
            product_id: mat,
            quantity: 1,
            for_person_id: None,
            amount: None,
        }],
        discount: None,
        tip: Cents::ZERO,
    };
    let order: OrderInfo = read(desk.office.act(ANA, &sale));
    let paid = PaySale {
        order_id: order.order_id,
        payments: vec![DeskPayment {
            with: DeskTender::Credit,
            amount: cents(3_000),
        }],
    };
    let refused = desk.office.act(ANA, &paid);
    assert_eq!(wrong(refused)[0].0, "payments.amount");
    let credit = desk.office.credit(CY);
    assert_eq!(credit.len(), 1);
    assert!(!credit[0].studio_ids.contains(&id(2)));
}
