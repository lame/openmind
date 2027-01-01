//! Codes that make a sale cheaper.

use openmind_contract::discounts::{
    ChangeDiscount, CodeOff, CreateDiscount, DiscountCreated, DiscountInfo, DiscountPlan, Discounts,
};
use openmind_contract::sales::{DropSale, OrderInfo, PaySale, SaleDiscount, SaleLine, StartSale};
use openmind_core::id::{Discount, Product};
use openmind_core::money::Cents;
use openmind_core::order::OrderState;

use super::office::{ANA, BO, CY, Office, wrong};
use super::products::{cents, on_sale, shop};
use super::second_factor::read;
use super::*;
use crate::discounts::ListDiscounts;

const DAY: i64 = 24;

pub fn ten_percent() -> DiscountPlan {
    DiscountPlan {
        code: "Summer-10".into(),
        off: CodeOff::Percent { bps: 1_000.into() },
        from: None,
        until: None,
        most_uses: None,
        most_each: None,
    }
}

impl Office {
    pub fn makes(&self, plan: DiscountPlan) -> Outcome {
        let wanted = CreateDiscount {
            merchant_id: None,
            plan,
        };
        self.act(ANA, &wanted)
    }

    fn codes(&self) -> Vec<DiscountInfo> {
        read::<Discounts>(self.look::<ListDiscounts>(ANA)).items
    }
}

struct Desk {
    office: Office,
    pack: Id<Product>,
}

impl Desk {
    fn open(plan: DiscountPlan) -> Self {
        let office = shop();
        let pack = office.sells(&on_sale(10_000));
        let _ = office.makes(plan).unwrap();
        Self { office, pack }
    }

    fn sells(&self, buyer: Option<u8>, code: &str) -> Outcome {
        self.sells_as(ANA, buyer, code)
    }

    fn sells_as(&self, seller: u8, buyer: Option<u8>, code: &str) -> Outcome {
        let line = SaleLine {
            product_id: self.pack.clone(),
            quantity: 1,
            for_person_id: Some(id(BO)),
            amount: None,
        };
        let sale = StartSale {
            studio_id: id(1),
            buyer_id: buyer.map(id),
            lines: vec![line],
            discount: Some(SaleDiscount::Code {
                code: code.to_owned(),
            }),
            tip: Cents::ZERO,
        };
        self.office.act(seller, &sale)
    }
}

#[test]
fn a_code_makes_a_sale_cheaper_however_it_is_written() {
    let desk = Desk::open(ten_percent());
    let order: OrderInfo = read(desk.sells(Some(BO), " summer-10"));
    assert_eq!((order.discount, order.total), (cents(1_000), cents(9_000)));
    let unknown = desk.sells(Some(BO), "SUMMER-11");
    assert_eq!(code(unknown), Some(ProblemCode::UnknownDiscount));
    let codes = desk.office.codes();
    let one = (codes[0].plan.code.as_typed(), codes[0].used);
    assert_eq!((codes.len(), one), (1, ("SUMMER-10", 1)));
}

#[test]
fn an_amount_is_never_more_than_the_sale() {
    let desk = Desk::open(DiscountPlan {
        off: CodeOff::Amount {
            amount: cents(20_000),
        },
        ..ten_percent()
    });
    let order: OrderInfo = read(desk.sells(Some(BO), "SUMMER-10"));
    assert_eq!((order.discount, order.total), (cents(10_000), Cents::ZERO));
}

#[test]
fn a_code_for_nothing_gives_a_pass_also_from_who_may_not_give_one() {
    let desk = Desk::open(DiscountPlan {
        off: CodeOff::Percent { bps: 10_000.into() },
        ..ten_percent()
    });
    assert!(desk.office.give(ANA, CY, Role::FrontDesk, Some(1)).is_ok());
    let order: OrderInfo = read(desk.sells_as(CY, Some(BO), "SUMMER-10"));
    let taken = PaySale {
        order_id: order.order_id,
        payments: Vec::new(),
    };
    let done: OrderInfo = read(desk.office.act(CY, &taken));
    assert_eq!((done.state, done.total), (OrderState::Paid, Cents::ZERO));
    let passes = "SELECT count(*) AS n FROM entitlements WHERE state = 'active'";
    assert_eq!(desk.office.studio.count(passes), 1);
}

#[test]
fn a_code_works_as_often_as_it_may() {
    let desk = Desk::open(DiscountPlan {
        most_uses: Some(2.into()),
        most_each: Some(1.into()),
        ..ten_percent()
    });
    let order: OrderInfo = read(desk.sells(Some(BO), "SUMMER-10"));
    let again = desk.sells(Some(BO), "SUMMER-10");
    assert_eq!(code(again), Some(ProblemCode::DiscountUsed));
    let nobody = wrong(desk.sells(None, "SUMMER-10"));
    assert_eq!(nobody[0].0, "buyer_id");
    // A sale that was given up does not count.
    let gone = DropSale {
        order_id: order.order_id,
    };
    assert!(desk.office.act(ANA, &gone).is_ok());
    assert!(desk.sells(Some(BO), "SUMMER-10").is_ok());
    assert!(desk.sells(Some(CY), "SUMMER-10").is_ok());
    let over = desk.sells(Some(ANA), "SUMMER-10");
    assert_eq!(code(over), Some(ProblemCode::DiscountOver));
}

#[test]
fn a_code_works_only_in_its_time() {
    let mut desk = Desk::open(ten_percent());
    let now = desk.office.now;
    let day = |days: i64| {
        let hours = jiff::SignedDuration::from_hours(days.saturating_mul(DAY));
        Some(now.checked_add(hours).unwrap())
    };
    let made = desk.office.makes(DiscountPlan {
        code: "LATER".into(),
        from: day(1),
        until: day(2),
        ..ten_percent()
    });
    assert!(made.is_ok());
    let early = desk.sells(Some(BO), "LATER");
    assert_eq!(code(early), Some(ProblemCode::UnknownDiscount));
    desk.office.passes_a_day();
    assert!(desk.sells(Some(BO), "LATER").is_ok());
    desk.office.passes_a_day();
    let late = desk.sells(Some(BO), "LATER");
    assert_eq!(code(late), Some(ProblemCode::DiscountOver));
}

#[test]
fn a_code_can_be_changed_and_ended() {
    let desk = Desk::open(ten_percent());
    let made: DiscountCreated = read(desk.office.makes(DiscountPlan {
        code: "OTHER".into(),
        ..ten_percent()
    }));
    let change = |discount_id: Id<Discount>, plan| ChangeDiscount {
        discount_id,
        plan,
        version: 1,
    };
    let taken = change(made.discount_id.clone(), ten_percent());
    assert_eq!(wrong(desk.office.act(ANA, &taken))[0].0, "plan.code");
    let ended = DiscountPlan {
        code: "OTHER".into(),
        from: Some(Timestamp::UNIX_EPOCH),
        until: Some(desk.office.now),
        ..ten_percent()
    };
    let ended = change(made.discount_id, ended);
    assert!(desk.office.act(ANA, &ended).is_ok());
    let twice = desk.office.act(ANA, &ended);
    assert_eq!(code(twice), Some(ProblemCode::ChangedMeanwhile));
    let over = desk.sells(Some(BO), "OTHER");
    assert_eq!(code(over), Some(ProblemCode::DiscountOver));
}

#[test]
fn a_planned_code_can_be_called_off() {
    let mut desk = Desk::open(ten_percent());
    let hour = jiff::SignedDuration::from_hours(1);
    let from = desk.office.now.checked_add(hour).unwrap();
    let planned = DiscountPlan {
        code: "OTHER".into(),
        from: Some(from),
        until: Some(from),
        ..ten_percent()
    };
    // Nobody makes one that never works.
    assert_eq!(wrong(desk.office.makes(planned.clone()))[0].0, "plan.until");
    let made: DiscountCreated = read(desk.office.makes(DiscountPlan {
        until: None,
        ..planned.clone()
    }));
    let off = ChangeDiscount {
        discount_id: made.discount_id,
        plan: planned,
        version: 1,
    };
    assert!(desk.office.act(ANA, &off).is_ok());
    desk.office.passes_a_day();
    let over = desk.sells(Some(BO), "OTHER");
    assert_eq!(code(over), Some(ProblemCode::DiscountOver));
}

#[test]
fn a_code_that_means_nothing_is_not_made() {
    let office = shop();
    let same = |change: fn(DiscountPlan) -> DiscountPlan| office.makes(change(ten_percent()));
    let wrongs = [
        (
            "plan.code",
            same(|plan| DiscountPlan {
                code: "50".into(),
                ..plan
            }),
        ),
        (
            "plan.off.bps",
            same(|plan| DiscountPlan {
                off: CodeOff::Percent { bps: 0.into() },
                ..plan
            }),
        ),
        (
            "plan.off",
            same(|plan| DiscountPlan {
                off: CodeOff::Amount {
                    amount: Cents::ZERO,
                },
                ..plan
            }),
        ),
        (
            "plan.until",
            same(|plan| DiscountPlan {
                until: Some(Timestamp::UNIX_EPOCH),
                ..plan
            }),
        ),
        (
            "plan.most_uses",
            same(|plan| DiscountPlan {
                most_uses: Some(0.into()),
                ..plan
            }),
        ),
        (
            "plan.most_each",
            same(|plan| DiscountPlan {
                most_each: Some(0.into()),
                ..plan
            }),
        ),
    ];
    for (field, outcome) in wrongs {
        assert_eq!(wrong(outcome)[0].0, field);
    }
    assert!(office.makes(ten_percent()).is_ok());
    assert_eq!(wrong(office.makes(ten_percent()))[0].0, "plan.code");
}
