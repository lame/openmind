//! Sales and refunds at the desk, and what the books say about them.

mod codes;
pub mod counted;
mod days;
mod members;
mod receipts;
mod referrals;
mod restored;
mod rules;

use std::collections::BTreeSet;
use std::num::NonZeroU16;

use openmind_contract::bookings::{ListClientPasses, PassInfo, Passes};
use openmind_contract::products::CreateProduct;
use openmind_contract::sales::{
    DeskPayment, DeskRules, DeskTender, DropSale, GetDeskRules, GetOrder, ListClientOrders,
    ListMyOrders, ListSales, OrderInfo, Orders, PaySale, RefundOrder, Refunded, SaleDiscount,
    SaleLine, SetDeskRules, StartSale,
};
use openmind_core::access::OwnWork;
use openmind_core::desk::DeskPolicy;
use openmind_core::id::{Order, Pass, Product};
use openmind_core::money::Cents;
use openmind_core::order::{AfterRefund, BackTo, OrderState};
use openmind_core::pass::PassState;
use openmind_core::product::{Audience, GiftCardTerms, Lasts, ProductTerms, StartsOn, Validity};
use openmind_ports::database::{Database, DbFault, Sql};

use super::office::{ANA, BO, CY, Office, wrong};
use super::products::{cents, on_sale, price, shop};
use super::schedule::pairs;
use super::second_factor::read;
use super::*;

/// A shop with a pack of ten for $100 and a mat for $30, both with 10% tax on top.
struct Till {
    office: Office,
    pack: Id<Product>,
    mat: Id<Product>,
}

fn mat(price: i64) -> CreateProduct {
    CreateProduct {
        terms: ProductTerms::Retail,
        coverage: Vec::new(),
        ..on_sale(price)
    }
}

fn line(product_id: &Id<Product>, quantity: u32) -> SaleLine {
    SaleLine {
        product_id: product_id.clone(),
        quantity,
        for_person_id: None,
        amount: None,
    }
}

fn cash(amount: i64) -> DeskPayment {
    DeskPayment {
        with: DeskTender::Cash,
        amount: cents(amount),
    }
}

fn cart(lines: Vec<SaleLine>) -> StartSale {
    StartSale {
        studio_id: id(1),
        buyer_id: Some(id(BO)),
        lines,
        discount: None,
        tip: Cents::ZERO,
    }
}

pub fn back(order: &OrderInfo, place: usize, amount: i64) -> RefundOrder {
    RefundOrder {
        order_id: order.order_id.clone(),
        order_line_id: Some(order.lines[place].order_line_id.clone()),
        payment_id: order.payments[0].payment_id.clone(),
        amount: cents(amount),
        back_to: BackTo::Original,
        after: AfterRefund::Keeps,
        reason: "Moved away".into(),
    }
}

impl Till {
    fn open() -> Self {
        let office = shop();
        office.studio.script(
            "INSERT INTO tax_rates (tax_rate_id, merchant_id, name, rate_millionths, from_on)
             VALUES ('tax_00000000010000000000000000', 'mer_00000000010000000000000000', 'Sales',
               100000, '2026-01-01');",
        );
        let taxed = |product| CreateProduct {
            tax_rate_id: Some(id(1)),
            ..product
        };
        let pack = office.sells(&taxed(on_sale(10_000)));
        let mat = office.sells(&taxed(mat(3_000)));
        Self { office, pack, mat }
    }

    fn starts(&self, sale: &StartSale) -> OrderInfo {
        read(self.office.act(ANA, sale))
    }

    fn pays(&self, order_id: &Id<Order>, payments: Vec<DeskPayment>) -> Outcome {
        let order_id = order_id.clone();
        self.office.act(ANA, &PaySale { order_id, payments })
    }

    /// Paid in cash.
    fn sells(&self, lines: Vec<SaleLine>) -> OrderInfo {
        let order = self.starts(&cart(lines));
        read(self.pays(&order.order_id, vec![cash(order.total.get())]))
    }

    fn passes(&self) -> Vec<PassInfo> {
        let person_id: Id<openmind_core::id::Person> = id(BO);
        let asked = format!("person_id={person_id}");
        let passes: Passes = read(self.office.ask::<ListClientPasses>(ANA, pairs(&asked)));
        passes.items
    }

    fn holds(&self, account: &str) -> i64 {
        self.office.studio.holds(account)
    }

    /// What clients still have to get, by the books and by the passes.
    fn owed(&self) -> (i64, i64) {
        let left = "SELECT coalesce(sum(value_cents), 0) - (SELECT coalesce(sum(value_cents), 0)
                    FROM entitlement_uses) AS n FROM entitlements WHERE state = 'active'";
        let books = self.holds("deferred_revenue").checked_neg().unwrap();
        (books, self.office.studio.count(left))
    }

    fn uses_visits(&self, pass: &Id<Pass>, visits: i64, value: i64) {
        let written: Result<_, DbFault> = self.office.studio.store.0.transact(|tx| {
            tx.run(
                "INSERT INTO entitlement_uses (use_id, entitlement_id, uses, reason, value_cents, at)
                 VALUES ('use_00000000010000000000000000', ?, ?, 'adjustment', ?, 0)",
                &[pass.as_str().into(), visits.into(), value.into()],
            )
        });
        assert_eq!(written, Ok(1));
    }

    fn refunds(&self, back: &RefundOrder) -> OrderInfo {
        read::<Refunded>(self.office.act(ANA, back)).order
    }
}

/// A pack and a mat that only have to be paid, in cash.
pub fn ready_to_pay() -> (Office, PaySale) {
    let till = Till::open();
    let order = till.starts(&cart(vec![line(&till.pack, 1), line(&till.mat, 1)]));
    let pays = PaySale {
        order_id: order.order_id,
        payments: vec![cash(order.total.get())],
    };
    (till.office, pays)
}

#[test]
fn a_sale_is_worked_out_first_and_paid_then() {
    let till = Till::open();
    let sale = StartSale {
        discount: Some(SaleDiscount::Percent { bps: 1_000.into() }),
        tip: cents(500),
        ..cart(vec![line(&till.pack, 1), line(&till.mat, 2)])
    };
    let order = till.starts(&sale);
    let sums = [order.subtotal, order.discount, order.tax, order.total];
    assert_eq!(sums.map(Cents::get), [16_000, 1_600, 1_440, 16_340]);
    assert_eq!((order.state, order.number), (OrderState::Open, 1));
    assert_eq!((till.passes().len(), till.holds("cash_on_hand")), (0, 0));

    let by_check = DeskPayment {
        with: DeskTender::Check,
        amount: cents(6_340),
    };
    let paid: OrderInfo = read(till.pays(&order.order_id, vec![cash(10_000), by_check]));
    assert_eq!((paid.state, paid.payments.len()), (OrderState::Paid, 2));
    let books = [
        ("cash_on_hand", 10_000),
        ("bank", 6_340),
        ("receivable", 0),
        ("tax_payable", -1_440),
        ("tips_payable", -500),
        ("deferred_revenue", -9_000),
        ("revenue_retail", -5_400),
    ];
    for (account, holds) in books {
        assert_eq!(till.holds(account), holds, "{account}");
    }
    assert_eq!(till.owed(), (9_000, 9_000));
    assert_eq!(till.passes()[0].left, Some(10));
    assert_eq!(
        paid.lines[0].pass_id.as_ref(),
        Some(&till.passes()[0].pass_id)
    );
}

#[test]
fn a_sale_is_paid_in_full_and_once() {
    let mut till = Till::open();
    let order = till.starts(&cart(vec![line(&till.mat, 1)]));
    assert_eq!(order.total, cents(3_300));
    for payments in [
        vec![],
        vec![cash(3_299)],
        vec![cash(3_301)],
        vec![cash(3_300), cash(0)],
        vec![cash(3_400), cash(-100)],
    ] {
        let refused = wrong(till.pays(&order.order_id, payments));
        assert_eq!(refused[0].0, "payments.amount");
    }
    assert!(till.pays(&order.order_id, vec![cash(3_300)]).is_ok());
    let twice = till.pays(&order.order_id, vec![cash(3_300)]);
    assert_eq!(code(twice), Some(ProblemCode::NotOpen));
    let dropped = DropSale {
        order_id: order.order_id,
    };
    let dropped = till.office.act(ANA, &dropped);
    assert_eq!(code(dropped), Some(ProblemCode::NotOpen));

    let late = till.starts(&cart(vec![line(&till.mat, 1)]));
    let half_an_hour = jiff::SignedDuration::from_mins(30);
    till.office.now = till.office.now.checked_add(half_an_hour).unwrap();
    let late = till.pays(&late.order_id, vec![cash(3_300)]);
    assert_eq!(code(late), Some(ProblemCode::NotOpen));
}

#[test]
fn a_sale_that_was_given_up_leaves_the_product_free_to_change() {
    let mut till = Till::open();
    let order = till.starts(&cart(vec![line(&till.pack, 1)]));
    let drop = DropSale {
        order_id: order.order_id.clone(),
    };
    assert!(till.office.act(ANA, &drop).is_ok());
    assert!(till.office.act(ANA, &drop).is_ok(), "pressed twice");
    let paid = till.pays(&order.order_id, vec![cash(11_000)]);
    assert_eq!(code(paid), Some(ProblemCode::NotOpen));
    // Nobody pays this one.
    till.starts(&cart(vec![line(&till.pack, 1)]));
    let void = "SELECT count(*) AS n FROM orders WHERE state = 'void'";
    let half_an_hour = jiff::SignedDuration::from_mins(30);
    till.office.now = till.office.now.checked_add(half_an_hour).unwrap();
    assert_eq!(till.office.studio.count(void), 1);
    let valid = Validity {
        starts: StartsOn::Purchase,
        lasts: Lasts::Days(NonZeroU16::new(30).unwrap()),
    };
    let uses = NonZeroU16::new(5).unwrap();
    let change = openmind_contract::products::ChangeProduct {
        terms: ProductTerms::Pack { uses, valid },
        ..super::products::change(&till.pack)
    };
    assert!(till.office.act(ANA, &change).is_ok());
    // The next sale gives it up.
    till.starts(&cart(vec![line(&till.mat, 1)]));
    assert_eq!(till.office.studio.count(void), 2);
}

#[test]
fn every_pack_is_a_line_and_a_pass_of_its_own() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.pack, 3)]);
    assert_eq!((order.lines.len(), till.passes().len()), (3, 3));
    assert_eq!(till.owed(), (30_000, 30_000));
}

#[test]
fn someone_new_has_their_price_for_one_thing() {
    let till = Till::open();
    let intro = price(&till.pack, 5_000, Audience::NewClients);
    assert!(till.office.act(ANA, &intro).is_ok());
    let sale = cart(vec![line(&till.pack, 1)]);
    let nameless = StartSale {
        buyer_id: None,
        lines: vec![SaleLine {
            for_person_id: Some(id(CY)),
            ..line(&till.pack, 1)
        }],
        ..sale.clone()
    };
    assert_eq!(till.starts(&nameless).subtotal, cents(5_000));
    assert_eq!(till.sells(sale.lines.clone()).subtotal, cents(5_000));
    assert_eq!(till.starts(&sale).subtotal, cents(10_000));
}

#[test]
fn what_cannot_be_sold_at_the_desk_is_refused() {
    let till = Till::open();
    let gift_card = CreateProduct {
        terms: ProductTerms::GiftCard(GiftCardTerms {
            choices: BTreeSet::from([cents(5_000)]),
            custom: None,
            lasts: Lasts::Forever,
        }),
        coverage: Vec::new(),
        price: None,
        ..on_sale(0)
    };
    let gift_card = till.office.sells(&gift_card);
    let nameless = StartSale {
        buyer_id: None,
        ..cart(vec![line(&till.pack, 1)])
    };
    // Person 4 was archived.
    let gone = SaleLine {
        for_person_id: Some(id(4)),
        ..line(&till.pack, 1)
    };
    let gone_buyer = StartSale {
        buyer_id: Some(id(4)),
        ..cart(vec![line(&till.mat, 1)])
    };
    let discount = StartSale {
        discount: Some(SaleDiscount::Amount {
            amount: cents(-100),
        }),
        ..cart(vec![line(&till.mat, 1)])
    };
    let tip = StartSale {
        tip: cents(-100),
        ..cart(vec![line(&till.mat, 1)])
    };
    let of = |product: &Id<Product>, amount| SaleLine {
        amount: Some(cents(amount)),
        ..line(product, 1)
    };
    for (sale, field) in [
        (cart(vec![]), "lines"),
        (cart(vec![line(&gift_card, 1)]), "lines.amount"),
        (cart(vec![of(&gift_card, 4_999)]), "lines.amount"),
        (cart(vec![of(&till.mat, 5_000)]), "lines.amount"),
        (cart(vec![line(&id(7), 1)]), "lines.product_id"),
        (cart(vec![line(&till.mat, 0)]), "lines.quantity"),
        (cart(vec![line(&till.mat, 51)]), "lines.quantity"),
        (
            cart(vec![line(&till.pack, 26), line(&till.pack, 26)]),
            "lines",
        ),
        (nameless, "lines.for_person_id"),
        (cart(vec![gone]), "lines.for_person_id"),
        (gone_buyer, "lines.for_person_id"),
        (discount, "discount"),
        (tip, "tip"),
    ] {
        let refused = wrong(till.office.act(ANA, &sale));
        assert_eq!(refused[0].0, field, "{sale:?}");
    }
}

#[test]
fn a_discount_never_makes_a_sale_cost_less_than_nothing() {
    let till = Till::open();
    let free = StartSale {
        discount: Some(SaleDiscount::Amount {
            amount: cents(99_999),
        }),
        ..cart(vec![line(&till.pack, 1)])
    };
    let order = till.starts(&free);
    assert_eq!((order.discount, order.total), (cents(10_000), Cents::ZERO));
    assert!(till.pays(&order.order_id, vec![]).is_ok());
    assert_eq!((till.passes().len(), till.owed()), (1, (0, 0)));
    let entries = "SELECT count(*) AS n FROM journal_entries";
    assert_eq!(till.office.studio.count(entries), 0);
}

#[test]
fn a_client_who_keeps_the_pass_has_a_cheaper_one() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.pack, 1)]);
    let order = till.refunds(&back(&order, 0, 5_500));
    assert_eq!(order.state, OrderState::PartRefunded);
    assert_eq!(till.owed(), (5_000, 5_000));
    assert_eq!(till.holds("tax_payable"), -500);
    assert_eq!(till.holds("cash_on_hand"), 5_500);
    assert_eq!(till.passes()[0].state, PassState::Active);
    // At most the rest.
    let refused = till.office.act(ANA, &back(&order, 0, 5_501));
    assert_eq!(wrong(refused)[0].0, "amount");
    let order = till.refunds(&back(&order, 0, 5_500));
    assert_eq!(order.state, OrderState::Refunded);
    assert_eq!((till.owed(), till.holds("tax_payable")), ((0, 0), 0));
}

#[test]
fn a_pass_that_ends_gives_back_the_unused_part_first() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.pack, 1)]);
    let pass = till.passes()[0].pass_id.clone();
    // Four of ten were used. By the books they are still to be earned.
    till.uses_visits(&pass, 4, 4_000);
    let back = RefundOrder {
        after: AfterRefund::Ends,
        ..back(&order, 0, 4_400)
    };
    till.refunds(&back);
    assert_eq!(till.passes(), []);
    // $60 were left: $40 went back, and the client gave up the rest.
    assert_eq!(till.holds("breakage_income"), -2_000);
    assert_eq!(till.holds("deferred_revenue"), -4_000);
    assert_eq!(till.holds("revenue_classes"), 0);
}

#[test]
fn a_refund_of_a_pass_that_ran_out_takes_from_what_was_kept_of_it() {
    let mut till = Till::open();
    let order = till.sells(vec![line(&till.pack, 1)]);
    till.office
        .studio
        .script("UPDATE entitlements SET starts_on = '2026-11-01', expires_on = '2026-12-01';");
    till.office.passes_a_day();
    let studio = &till.office.studio;
    let ask = Ask {
        now: till.office.now,
        ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
    };
    assert!(crate::jobs::run_at_once(&studio.store, &ask).is_ok());
    assert_eq!(till.holds("breakage_income"), -10_000);
    till.refunds(&back(&order, 0, 5_500));
    assert_eq!(till.holds("breakage_income"), -5_000);
    assert_eq!(till.holds("deferred_revenue"), 0);
    assert_eq!(till.holds("revenue_classes"), 0);
}

#[test]
fn things_and_tips_are_paid_back_too() {
    let till = Till::open();
    let sale = StartSale {
        tip: cents(500),
        ..cart(vec![line(&till.mat, 2)])
    };
    let order = till.starts(&sale);
    let external = DeskPayment {
        with: DeskTender::External,
        amount: order.total,
    };
    let order: OrderInfo = read(till.pays(&order.order_id, vec![external]));
    let one_mat = RefundOrder {
        after: AfterRefund::Ends,
        back_to: BackTo::Cash,
        ..back(&order, 0, 3_300)
    };
    let order = till.refunds(&one_mat);
    assert_eq!(order.lines[0].refunded, cents(3_300));
    assert_eq!(till.holds("revenue_retail"), -3_000);
    assert_eq!(till.holds("cash_on_hand"), -3_300);
    let tip = |amount| RefundOrder {
        order_line_id: None,
        ..back(&order, 0, amount)
    };
    let refused = till.office.act(ANA, &tip(501));
    assert_eq!(wrong(refused)[0].0, "amount");
    let order = till.refunds(&tip(500));
    assert_eq!(order.tip_refunded, cents(500));
    let refused = till.office.act(ANA, &tip(1));
    assert_eq!(wrong(refused)[0].0, "amount");
    assert_eq!(till.holds("tips_payable"), 0);
    assert_eq!(till.holds("bank"), 6_600);
}

#[test]
fn what_was_only_noted_becomes_cash_by_an_owner_alone() {
    let till = Till::open();
    assert!(till.office.give(ANA, CY, Role::Manager, Some(1)).is_ok());
    for with in [DeskTender::External, DeskTender::Check] {
        let order = till.starts(&cart(vec![line(&till.mat, 1)]));
        let noted = DeskPayment {
            with,
            amount: order.total,
        };
        let order: OrderInfo = read(till.pays(&order.order_id, vec![noted]));
        let goes = |back_to| RefundOrder {
            after: AfterRefund::Ends,
            back_to,
            ..back(&order, 0, 1_000)
        };
        let refused = till.office.act(CY, &goes(BackTo::Cash));
        assert_eq!(wrong(refused)[0].0, "back_to");
        assert!(till.office.act(CY, &goes(BackTo::Original)).is_ok());
        assert!(till.office.act(ANA, &goes(BackTo::Cash)).is_ok());
    }
}

#[test]
fn a_refund_is_never_more_than_came_with_that_payment() {
    let till = Till::open();
    let order = till.starts(&cart(vec![line(&till.pack, 1)]));
    let two = vec![cash(1_000), cash(10_000)];
    let order: OrderInfo = read(till.pays(&order.order_id, two));
    let refused = till.office.act(ANA, &back(&order, 0, 1_001));
    assert_eq!(wrong(refused)[0].0, "amount");
    let nothing = till.office.act(ANA, &back(&order, 0, 0));
    assert_eq!(wrong(nothing)[0].0, "amount");
    let other = RefundOrder {
        payment_id: order.payments[1].payment_id.clone(),
        ..back(&order, 0, 10_000)
    };
    till.refunds(&other);
    let order = till.refunds(&back(&order, 0, 1_000));
    assert_eq!(order.state, OrderState::Refunded);
    assert_eq!(till.owed(), (0, 0));
}

/// A pack for so many cents less.
fn less(till: &Till, amount: i64) -> StartSale {
    StartSale {
        discount: Some(SaleDiscount::Amount {
            amount: cents(amount),
        }),
        ..cart(vec![line(&till.pack, 1)])
    }
}

#[test]
fn the_desk_takes_off_only_what_the_studio_lets_it() {
    let till = Till::open();
    let office = &till.office;
    assert!(office.give(ANA, CY, Role::FrontDesk, Some(1)).is_ok());
    let less = |amount| less(&till, amount);
    assert!(office.act(CY, &less(2_000)).is_ok());
    for amount in [2_001, 9_999] {
        assert_eq!(wrong(office.act(CY, &less(amount)))[0].0, "discount");
    }
    let percent = StartSale {
        discount: Some(SaleDiscount::Percent { bps: 9_999.into() }),
        ..less(0)
    };
    assert_eq!(wrong(office.act(CY, &percent))[0].0, "discount");
    // Whoever may give passes away has no such limit.
    assert!(office.act(ANA, &less(9_999)).is_ok());
}

#[test]
fn a_manager_sets_how_much_the_desk_takes_off() {
    let till = Till::open();
    let office = &till.office;
    assert!(office.give(ANA, CY, Role::FrontDesk, Some(1)).is_ok());
    let studio: Id<openmind_core::id::Studio> = id(1);
    let rules = |who| office.ask::<GetDeskRules>(who, pairs(&format!("studio_id={studio}")));
    let seen: DeskRules = read(rules(CY));
    assert_eq!(seen.rules.discount_most, 2_000);
    let set = SetDeskRules {
        studio_id: studio.clone(),
        rules: DeskPolicy {
            discount_most: 5_000,
        },
        version: seen.version,
    };
    let refused = office.act(CY, &set);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    let wild = SetDeskRules {
        rules: DeskPolicy {
            discount_most: 10_001,
        },
        ..set.clone()
    };
    let refused = office.act(ANA, &wild);
    assert_eq!(wrong(refused)[0].0, "rules.discount_most");
    assert!(office.act(ANA, &set).is_ok());
    assert_eq!(
        code(office.act(ANA, &set)),
        Some(ProblemCode::ChangedMeanwhile)
    );
    assert!(office.act(CY, &less(&till, 5_000)).is_ok());
    assert_eq!(wrong(office.act(CY, &less(&till, 5_001)))[0].0, "discount");
}

#[test]
fn a_refund_needs_the_right_a_strong_sign_in_and_a_paid_order() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.mat, 1)]);
    let back = back(&order, 0, 100);
    assert!(back.needs().asks_for_a_sign_in());
    let desk = till.office.give(ANA, CY, Role::FrontDesk, Some(1));
    assert!(desk.is_ok());
    let refused = till.office.act(CY, &back);
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    let keeper = till.office.give(ANA, CY, Role::Bookkeeper, Some(1));
    assert!(keeper.is_ok());
    assert!(till.office.act(CY, &back).is_ok());
    let silent = RefundOrder {
        reason: " ".into(),
        ..back
    };
    assert_eq!(wrong(till.office.act(ANA, &silent))[0].0, "reason");
}

#[test]
fn the_front_desk_sells_in_its_own_studio() {
    let till = Till::open();
    let sale = cart(vec![line(&till.mat, 1)]);
    let nobody = till.office.act(CY, &sale);
    assert_eq!(code(nobody), Some(ProblemCode::NotAllowed));
    till.office.studio.script(
        "INSERT INTO studios VALUES
           ('stu_00000000020000000000000000', 'both', 'mer_00000000010000000000000000', 'y', 'Y',
            'America/New_York', 'en', '{}', 'open', 0, 1);",
    );
    assert!(till.office.give(ANA, CY, Role::FrontDesk, Some(2)).is_ok());
    assert_eq!(
        code(till.office.act(CY, &sale)),
        Some(ProblemCode::NotAllowed)
    );
    // Not even an order that someone else started there.
    let order = till.starts(&sale);
    let pay = PaySale {
        order_id: order.order_id.clone(),
        payments: vec![cash(3_300)],
    };
    assert_eq!(
        code(till.office.act(CY, &pay)),
        Some(ProblemCode::NotAllowed)
    );
    let drop = DropSale {
        order_id: order.order_id,
    };
    assert_eq!(
        code(till.office.act(CY, &drop)),
        Some(ProblemCode::NotAllowed)
    );
    assert!(till.office.give(ANA, CY, Role::FrontDesk, Some(1)).is_ok());
    assert!(till.office.act(CY, &pay).is_ok());
}

#[test]
fn only_a_live_owner_sells_and_only_their_own_things() {
    let till = Till::open();
    let sale = cart(vec![line(&till.mat, 1)]);
    let order = till.starts(&sale);
    let studio = &till.office.studio;
    studio.script("UPDATE merchants SET state = 'paused';");
    let not_live = Some(ProblemCode::NotLive);
    assert_eq!(code(till.office.act(ANA, &sale)), not_live);
    let paid = till.pays(&order.order_id, vec![cash(3_300)]);
    assert_eq!(code(paid), not_live);
    studio.script(
        "UPDATE merchants SET state = 'live';
         INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'USD',
           'America/New_York', 'none', 'live', 1, 1);
         UPDATE products SET merchant_id = 'mer_00000000020000000000000000';",
    );
    let refused = wrong(till.office.act(ANA, &sale));
    assert_eq!(refused[0].0, "lines.product_id");
}

#[test]
fn sales_are_listed_for_the_desk_and_for_the_client() {
    let till = Till::open();
    let nameless = StartSale {
        buyer_id: None,
        ..cart(vec![line(&till.mat, 1)])
    };
    let order = till.starts(&nameless);
    assert!(till.pays(&order.order_id, vec![cash(3_300)]).is_ok());
    let gift = SaleLine {
        for_person_id: Some(id(CY)),
        ..line(&till.pack, 1)
    };
    till.sells(vec![gift]);
    till.starts(&nameless);
    let numbers = |orders: Orders| -> Vec<i64> {
        orders.items.into_iter().map(|order| order.number).collect()
    };
    let studio_id: Id<openmind_core::id::Studio> = id(1);
    let page = |more: &str| {
        let asked = format!("studio_id={studio_id}{more}");
        numbers(read(till.office.ask::<ListSales>(ANA, pairs(&asked))))
    };
    assert_eq!(page(""), [2, 1], "without the one nobody paid");
    assert_eq!(page("&below=2"), [1]);
    assert_eq!(page("&below=9007199254740993"), [2, 1]);
    let person_id: Id<openmind_core::id::Person> = id(CY);
    let of_cy = format!("person_id={person_id}");
    let got = till.office.ask::<ListClientOrders>(ANA, pairs(&of_cy));
    assert_eq!(numbers(read(got)), [2]);
    let mine = |by| numbers(read(till.office.ask::<ListMyOrders>(by, pairs(""))));
    // What the giver paid is not told to who got the pass.
    assert_eq!((mine(BO), mine(CY)), (vec![2], vec![]));
    let refused = till.office.ask::<ListClientOrders>(BO, pairs(&of_cy));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    let one = format!("order_id={}", order.order_id);
    let one: OrderInfo = read(till.office.ask::<GetOrder>(ANA, pairs(&one)));
    assert_eq!((one.buyer_name, one.paid_at.is_some()), (None, true));
}
