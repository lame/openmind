//! Who may do what with a sale, and what happens in the odd orders.

use openmind_contract::products::ForSale;
use openmind_core::id::Studio;

use super::*;
use crate::products::ListAtDesk;

/// A second studio of the same owner, where the front desk is Cy's.
pub const SECOND: &str = "INSERT INTO studios VALUES
   ('stu_00000000020000000000000000', 'both', 'mer_00000000010000000000000000', 'y', 'Y',
    'America/New_York', 'en', '{}', 'open', 0, 1);";

/// A class that is not over.
pub const CLASS: &str =
    "INSERT INTO sessions (session_id, studio_id, service_id, starts_at, ends_at,
     local_on, local_time, capacity, state, place, version)
   VALUES ('ses_00000000010000000000000000', 'stu_00000000010000000000000000',
     'svc_00000000010000000000000000', 1900000000000, 1900003600000, '2030-03-17', '13:46', 10,
     'open', 'studio', 1);";

/// Bo booked it.
pub const BOOKING: &str =
    "INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode,
     state, source, created_at, version)
   VALUES ('bkg_00000000010000000000000000', 'ses_00000000010000000000000000',
     'per_00000000020000000000000000', 'in_person', 'booked', 'staff', 0, 1);";

fn numbers(orders: Outcome) -> Vec<i64> {
    let orders: Orders = read(orders);
    orders.items.into_iter().map(|order| order.number).collect()
}

impl Till {
    fn bought(&self, by: u8, whose: u8) -> Vec<i64> {
        let person_id: Id<openmind_core::id::Person> = id(whose);
        let asked = format!("person_id={person_id}");
        numbers(self.office.ask::<ListClientOrders>(by, pairs(&asked)))
    }

    fn with_a_price_for_new_clients() -> Self {
        let till = Self::open();
        let intro = price(&till.pack, 5_000, Audience::NewClients);
        assert!(till.office.act(ANA, &intro).is_ok());
        till
    }

    fn count(&self, sql: &'static str) -> i64 {
        self.office.studio.count(sql)
    }
}

fn percent(bps: u16, lines: Vec<SaleLine>) -> StartSale {
    StartSale {
        discount: Some(SaleDiscount::Percent { bps: bps.into() }),
        ..cart(lines)
    }
}

#[test]
fn a_second_refund_after_the_pass_ended_takes_from_what_the_studio_kept() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.pack, 1)]);
    let ends = |amount| RefundOrder {
        after: AfterRefund::Ends,
        ..back(&order, 0, amount)
    };
    till.refunds(&ends(4_400));
    assert_eq!(till.holds("breakage_income"), -6_000);
    till.refunds(&ends(6_600));
    for account in [
        "breakage_income",
        "revenue_classes",
        "deferred_revenue",
        "tax_payable",
        "cash_on_hand",
    ] {
        assert_eq!(till.holds(account), 0, "{account}");
    }
}

#[test]
fn a_pass_that_a_booking_needs_does_not_end_with_a_refund() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.pack, 1)]);
    till.office.studio.script(CLASS);
    till.office.studio.script(BOOKING);
    till.office.studio.script(
        "INSERT INTO entitlement_uses (use_id, entitlement_id, booking_id, uses, reason,
           value_cents, at)
         SELECT 'use_00000000010000000000000000', entitlement_id,
           'bkg_00000000010000000000000000', 1, 'booking', 1000, 0 FROM entitlements;",
    );
    let ends = RefundOrder {
        after: AfterRefund::Ends,
        ..back(&order, 0, 1_100)
    };
    let refused = till.office.act(ANA, &ends);
    assert_eq!(code(refused), Some(ProblemCode::InUse));
    till.refunds(&back(&order, 0, 1_100));
}

#[test]
fn a_refund_is_noted_in_a_pause_and_stays_in_the_books_of_the_seller() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.pack, 1)]);
    // One visit took place at the studio of another owner, who is owed for it.
    till.uses_visits(&till.passes()[0].pass_id, 1, 1_000);
    till.office.studio.script(
        "UPDATE merchants SET state = 'paused';
         INSERT INTO merchants VALUES ('mer_00000000020000000000000000', 'Bay', 'USD',
           'America/New_York', 'none', 'live', 1, 1);",
    );
    let all = RefundOrder {
        after: AfterRefund::Ends,
        ..back(&order, 0, 11_000)
    };
    till.refunds(&all);
    assert_eq!(till.holds("cash_on_hand"), 0);
    assert_eq!(till.holds("revenue_classes"), 1_000);
    let elsewhere = "SELECT count(*) AS n FROM journal_entries
                     WHERE merchant_id <> 'mer_00000000010000000000000000'";
    assert_eq!(till.count(elsewhere), 0);
    // Before it is live, a merchant has no books.
    till.office
        .studio
        .script("UPDATE merchants SET state = 'setup', live_from_at = NULL;");
    let refused = till.office.act(ANA, &all);
    assert_eq!(code(refused), Some(ProblemCode::NotLive));
}

#[test]
fn who_may_not_give_passes_cannot_sell_one_for_nothing() {
    let till = Till::open();
    assert!(till.office.give(ANA, CY, Role::FrontDesk, Some(1)).is_ok());
    let pack = |bps| percent(bps, vec![line(&till.pack, 1)]);
    let refused = till.office.act(CY, &pack(10_000));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    assert!(till.office.act(CY, &pack(2_000)).is_ok());
    assert!(till.office.act(ANA, &pack(10_000)).is_ok());
    let mat = percent(10_000, vec![line(&till.mat, 1)]);
    let refused = till.office.act(CY, &mat);
    assert_eq!(code(refused), Some(ProblemCode::WrongFields));
    assert!(till.office.act(ANA, &mat).is_ok());
    // What the studio itself gives away, the desk hands out.
    let free = price(&till.pack, 0, Audience::NewClients);
    assert!(till.office.act(ANA, &free).is_ok());
    let free = till.office.act(CY, &cart(vec![line(&till.pack, 1)]));
    assert_eq!(read::<OrderInfo>(free).total, Cents::ZERO);
}

#[test]
fn a_price_for_new_clients_is_for_one_of_what_they_buy() {
    let till = Till::with_a_price_for_new_clients();
    let units = |lines| -> Vec<i64> {
        let order = till.starts(&cart(lines));
        order.lines.iter().map(|line| line.unit.get()).collect()
    };
    let pack = |quantity| line(&till.pack, quantity);
    assert_eq!(units(vec![pack(3)]), [5_000, 10_000, 10_000]);
    assert_eq!(units(vec![pack(1), pack(1)]), [5_000, 10_000]);
    let for_cy = SaleLine {
        for_person_id: Some(id(CY)),
        ..pack(1)
    };
    assert_eq!(units(vec![pack(1), for_cy]), [5_000, 5_000]);
    let intro = price(&till.mat, 1_000, Audience::NewClients);
    assert!(till.office.act(ANA, &intro).is_ok());
    let mats = till.starts(&cart(vec![line(&till.mat, 3)]));
    let mats: Vec<_> = mats.lines.iter().map(|it| (it.quantity, it.unit)).collect();
    assert_eq!(mats, [(1, cents(1_000)), (2, cents(3_000))]);
}

#[test]
fn a_sale_starts_again_when_the_client_is_no_longer_new_or_no_longer_here() {
    let till = Till::with_a_price_for_new_clients();
    let sale = cart(vec![line(&till.pack, 1)]);
    let (one, two) = (till.starts(&sale), till.starts(&sale));
    let mat = till.starts(&cart(vec![line(&till.mat, 1)]));
    assert!(till.pays(&one.order_id, vec![cash(5_500)]).is_ok());
    let again = till.pays(&two.order_id, vec![cash(5_500)]);
    assert_eq!(code(again), Some(ProblemCode::ChangedMeanwhile));
    till.office
        .studio
        .script("UPDATE people SET state = 'archived' WHERE given_name = 'Bo';");
    let gone = till.pays(&mat.order_id, vec![cash(3_300)]);
    assert_eq!(code(gone), Some(ProblemCode::ChangedMeanwhile));
}

#[test]
fn someone_is_known_once_they_paid_have_a_pass_or_came() {
    let starts_at = |scripts: [&'static str; 2]| {
        let till = Till::with_a_price_for_new_clients();
        till.office.studio.script(CLASS);
        for script in scripts {
            till.office.studio.script(script);
        }
        let sale = cart(vec![line(&till.pack, 1)]);
        till.starts(&sale).subtotal.get()
    };
    let gift = "INSERT INTO entitlements (entitlement_id, person_id, product_id, merchant_id,
           source, uses_granted, value_cents, state, created_at)
         SELECT 'ent_00000000010000000000000000', 'per_00000000020000000000000000', product_id,
           merchant_id, 'courtesy', 1, 0, 'active', 0 FROM products LIMIT 1;";
    let import = "UPDATE entitlements SET source = 'import';";
    let came = "UPDATE bookings SET state = 'attended';";
    assert_eq!(starts_at([gift, ""]), 5_000);
    assert_eq!(starts_at([gift, import]), 10_000);
    assert_eq!(starts_at([BOOKING, ""]), 5_000);
    assert_eq!(starts_at([BOOKING, came]), 10_000);
    // Only the mat was paid for, and it gave no pass.
    let till = Till::with_a_price_for_new_clients();
    till.sells(vec![line(&till.mat, 1)]);
    let sale = cart(vec![line(&till.pack, 1)]);
    assert_eq!(till.starts(&sale).subtotal, cents(10_000));
}

#[test]
fn a_price_by_tag_is_for_who_has_it_and_a_stranger_pays_what_everyone_pays() {
    let till = Till::open();
    let tagged = price(&till.mat, 2_000, Audience::Tagged(id(2)));
    let intro = price(&till.mat, 1_000, Audience::NewClients);
    assert!(till.office.act(ANA, &tagged).is_ok());
    assert!(till.office.act(ANA, &intro).is_ok());
    let stranger = StartSale {
        buyer_id: None,
        ..cart(vec![line(&till.mat, 1)])
    };
    assert_eq!(till.starts(&stranger).subtotal, cents(3_000));
    till.sells(vec![line(&till.pack, 1)]);
    let sale = cart(vec![line(&till.mat, 1)]);
    assert_eq!(till.starts(&sale).subtotal, cents(3_000));
    till.office.studio.script(
        "INSERT INTO person_tags VALUES ('per_00000000020000000000000000',
           'tag_00000000020000000000000000', 'staff', NULL, 0);",
    );
    assert_eq!(till.starts(&sale).subtotal, cents(2_000));
}

#[test]
fn the_tax_is_the_one_of_the_day_where_the_owner_is() {
    let mut till = Till::open();
    till.office.studio.script(
        "INSERT INTO tax_rates (tax_rate_id, merchant_id, name, rate_millionths, from_on)
         VALUES ('tax_00000000020000000000000000', 'mer_00000000010000000000000000', 'Sales',
           200000, '2027-01-06');",
    );
    let tax = |till: &Till| till.starts(&cart(vec![line(&till.mat, 1)])).tax;
    // Ten in the evening there, and the next day in London.
    till.office.now = "2027-01-06T03:00:00Z".parse().unwrap();
    assert_eq!(tax(&till), cents(300));
    till.office.now = "2027-01-06T05:00:00Z".parse().unwrap();
    assert_eq!(tax(&till), cents(600));
}

#[test]
fn a_sale_has_at_most_five_payments_and_a_real_discount() {
    let till = Till::open();
    let order = till.starts(&cart(vec![line(&till.mat, 1)]));
    let six = [500, 500, 500, 500, 500, 800].map(cash).to_vec();
    assert_eq!(wrong(till.pays(&order.order_id, six))[0].0, "payments");
    let five = [500, 500, 500, 500, 1_300].map(cash).to_vec();
    assert!(till.pays(&order.order_id, five).is_ok());
    for bps in [0, 10_001] {
        let refused = till
            .office
            .act(ANA, &percent(bps, vec![line(&till.mat, 1)]));
        assert_eq!(wrong(refused)[0].0, "discount.bps");
    }
}

#[test]
fn staff_of_one_studio_see_and_refund_only_its_sales() {
    let till = Till::open();
    till.office.studio.script(SECOND);
    let here = till.sells(vec![line(&till.mat, 1)]);
    let there = till.starts(&StartSale {
        studio_id: id(2),
        ..cart(vec![line(&till.mat, 1)])
    });
    assert!(till.pays(&there.order_id, vec![cash(3_300)]).is_ok());
    assert!(till.office.give(ANA, CY, Role::Bookkeeper, Some(2)).is_ok());

    let refused = till.office.act(CY, &back(&here, 0, 100));
    assert_eq!(code(refused), Some(ProblemCode::NotAllowed));
    let one = |order: &OrderInfo| {
        let asked = format!("order_id={}", order.order_id);
        code(till.office.ask::<GetOrder>(CY, pairs(&asked)))
    };
    assert_eq!(one(&here), Some(ProblemCode::NotAllowed));
    assert_eq!(one(&there), None);
    let studio_id: Id<openmind_core::id::Studio> = id(2);
    let asked = format!("studio_id={studio_id}");
    let sales = till.office.ask::<ListSales>(CY, pairs(&asked));
    assert_eq!(numbers(sales), [there.number]);
    assert_eq!(till.bought(CY, BO), [there.number]);
    assert_eq!(till.bought(ANA, BO), [there.number, here.number]);
}

#[test]
fn many_orders_that_someone_may_not_see_do_not_hide_the_others() {
    let till = Till::open();
    till.office.studio.script(SECOND);
    till.sells(vec![line(&till.mat, 1)]);
    // Fifty newer ones in the second studio. Cy paid for them, and Bo has what was bought.
    till.office.studio.script(
        "WITH RECURSIVE n(i) AS (SELECT 10 UNION ALL SELECT i + 1 FROM n WHERE i < 59)
         INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state,
           currency, subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at,
           paid_at, version)
         SELECT 'ord_000000' || i || '010000000000000000', i, merchant_id,
           'stu_00000000020000000000000000', 'per_00000000030000000000000000', 'desk', 'paid',
           'USD', 0, 0, 0, 0, 0, 0, 0, 1 FROM n, merchants;
         INSERT INTO order_lines (order_line_id, order_id, product_id, for_person_id, quantity,
           unit_cents, discount_cents, tax_cents, total_cents, fulfil_json)
         SELECT 'oln' || substr(order_id, 4), order_id, (SELECT product_id FROM products LIMIT 1),
           'per_00000000020000000000000000', 1, 0, 0, 0, 0, '{\"type\":\"nothing\"}'
         FROM orders WHERE number >= 10;",
    );
    assert!(till.office.give(ANA, CY, Role::FrontDesk, Some(1)).is_ok());
    assert_eq!(till.bought(CY, BO), [1]);
    assert_eq!(till.bought(ANA, BO).len(), 50);
    let mine = till.office.ask::<ListMyOrders>(BO, pairs(""));
    assert_eq!(numbers(mine), [1]);
}

#[test]
fn it_is_written_down_who_sold_who_paid_back_and_what_happened() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.pack, 1)]);
    till.refunds(&back(&order, 0, 1_100));
    let ana = "SELECT count(*) AS n FROM orders JOIN refunds
               WHERE sold_by = 'per_00000000010000000000000000'
                 AND by_person_id = 'per_00000000010000000000000000'";
    assert_eq!(till.count(ana), 1);
    let given = "SELECT count(*) AS n FROM order_lines WHERE fulfilled_at IS NOT NULL";
    assert_eq!(till.count(given), 1);
    let events = "SELECT count(DISTINCT kind) AS n FROM events
                  WHERE kind IN ('OrderPaid', 'OrderRefunded')";
    assert_eq!(till.count(events), 2);
}

#[test]
fn the_desk_sells_more_than_clients_can_buy_alone() {
    let till = Till::open();
    let fee = till.office.sells(&CreateProduct {
        terms: ProductTerms::Fee,
        on_sale: false,
        ..mat(500)
    });
    let gift_card = till.office.sells(&CreateProduct {
        terms: ProductTerms::GiftCard(GiftCardTerms {
            choices: BTreeSet::from([cents(5_000)]),
            custom: None,
            lasts: Lasts::Forever,
        }),
        price: None,
        ..mat(0)
    });
    let here = |person| {
        let asked = format!("studio_id={}", id::<Studio>(1));
        till.office.ask::<ListAtDesk>(person, pairs(&asked))
    };
    let shown: Vec<_> = read::<ForSale>(here(ANA)).items;
    let shown: Vec<_> = shown.iter().map(|one| &one.product_id).collect();
    assert_eq!(shown, [&till.pack, &till.mat, &fee, &gift_card]);
    let paid = till.sells(vec![line(&fee, 1)]);
    assert_eq!(paid.total, cents(500));
    let alone = till.office.for_sale().into_iter();
    assert!(alone.map(|one| one.product_id).all(|id| id != fee));
    assert_eq!(code(here(BO)), Some(ProblemCode::NotAllowed));
}

#[test]
fn the_desk_sees_what_only_a_tag_can_buy_and_what_can_be_given_before_the_start() {
    let till = Till::open();
    let teachers = till.office.sells(&CreateProduct {
        price: None,
        ..on_sale(0)
    });
    till.office.studio.script(
        "INSERT INTO prices
         SELECT 'prc_00000000090000000000000000', product_id, 2000, 0, NULL, 'tagged',
           'tag_00000000010000000000000000', NULL
         FROM products WHERE product_id NOT IN (SELECT product_id FROM prices);",
    );
    let here = || {
        let asked = format!("studio_id={}", id::<Studio>(1));
        till.office.ask::<ListAtDesk>(ANA, pairs(&asked))
    };
    let shown = read::<ForSale>(here()).items;
    let found = shown.iter().find(|one| one.product_id == teachers);
    assert_eq!(found.unwrap().price, None);
    let alone = till.office.for_sale().into_iter();
    assert!(alone.map(|one| one.product_id).all(|id| id != teachers));
    let merchant = |change| till.office.studio.script(change);
    merchant("UPDATE merchants SET state = 'paused';");
    assert_eq!(code(here()), Some(ProblemCode::NotLive));
    merchant("UPDATE merchants SET state = 'setup', live_from_at = NULL;");
    assert_eq!(read::<ForSale>(here()).items.len(), shown.len());
}
