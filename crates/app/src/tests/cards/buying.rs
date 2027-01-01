//! Buying on the web, and what becomes of a payment when answers are lost.

use std::collections::BTreeMap;
use std::num::NonZeroU8;

use jiff::SignedDuration;
use openmind_contract::bookings::{ListMyPasses, Passes};
use openmind_contract::checkout::{
    CardForm, CheckCheckout, Checkout, GetCardForm, LeaveCheckout, StartCheckout,
};
use openmind_contract::products::CreateProduct;
use openmind_contract::sales::{
    DeskPayment, DeskTender, ListMyOrders, OrderInfo, Orders, PaySale, SaleLine,
};
use openmind_core::id::{Order, Product};
use openmind_core::order::OrderState;
use openmind_core::payment::{PaymentFailure, PaymentState};
use openmind_core::product::{
    BillingInterval, FreezePolicy, MembershipTerms, ProductTerms, UsesPerPeriod,
};
use openmind_testkit::stripe::{EMPTY_CARD, GOOD_CARD};

use super::super::products::{cents, on_sale, shop};
use super::super::schedule::pairs;
use super::*;
use crate::checkout::news::{News, hear_news};

/// Bo, at a shop with a pack for $100.
pub struct Shop {
    pub till: Till,
    pub pack: Id<Product>,
}

pub fn minutes(count: i64) -> SignedDuration {
    SignedDuration::from_mins(count)
}

impl Shop {
    pub fn open(mishaps: &[Mishap]) -> Self {
        let office = shop();
        let pack = office.sells(&on_sale(10_000));
        let shop = Self::of(office, pack);
        shop.till.stripe.meets(mishaps);
        shop
    }

    /// One that sells this, with an account that works.
    pub fn of(office: Office, pack: Id<Product>) -> Self {
        let mut till = Till::open(&[]);
        let ahead = office.now.duration_since(till.clock.now());
        till.clock.pass(ahead);
        till.office = office;
        till.connects(ANA, KEYS).unwrap();
        till.works();
        Self { till, pack }
    }

    pub fn wants(&self) -> StartCheckout {
        StartCheckout {
            studio_id: id(1),
            lines: vec![SaleLine {
                product_id: self.pack.clone(),
                quantity: 1,
                for_person_id: None,
                amount: None,
            }],
            code: None,
            use_credit: false,
            booking_id: None,
            site_data: BTreeMap::new(),
        }
    }

    pub fn starts(&self) -> Id<Order> {
        let checkout: Checkout = read(self.till.act(BO, &self.wants()));
        assert_eq!(checkout.order.state, OrderState::AwaitingPayment);
        checkout.order.order_id
    }

    pub fn checks(&self, order_id: &Id<Order>) -> Checkout {
        let order_id = order_id.clone();
        read(self.till.act(BO, &CheckCheckout { order_id }))
    }

    fn leaves(&self, order_id: &Id<Order>) -> Checkout {
        let order_id = order_id.clone();
        read(self.till.act(BO, &LeaveCheckout { order_id }))
    }

    pub(super) fn form(&self, order_id: &Id<Order>) -> CardForm {
        let input = format!("order_id={order_id}");
        read(self.till.asks::<GetCardForm>(BO, &input))
    }

    /// Time passes, and what is due is done as it comes.
    pub fn waits(&self, time: SignedDuration) {
        let end = self.till.clock.now().saturating_add(time).unwrap();
        while self.till.clock.now() < end {
            self.till.clock.pass(SignedDuration::from_secs(10));
            self.till.works();
        }
    }

    /// News come in at this name, signed or not.
    pub fn hears(&self, name: &str, (signature, body): (&str, &str)) -> News {
        let ask = Ask {
            now: self.till.clock.now(),
            ..self.till.office.studio.ask(&Actor::Visitor)
        };
        let store = &self.till.office.studio.store;
        let signed = (signature, body.as_bytes());
        hear_news(store, &self.till.accounts, &ask, name, signed).unwrap()
    }

    /// Bo buys this, and pays with a good card.
    pub fn buys(&self, product: Option<Id<Product>>) -> OrderInfo {
        let mut wants = self.wants();
        if let Some(product) = product {
            wants.lines[0].product_id = product;
        }
        let checkout: Checkout = read(self.till.act(BO, &wants));
        self.till.works();
        assert!(self.till.stripe.fills_in("pi_000", GOOD_CARD));
        let paid = self.checks(&checkout.order.order_id);
        assert_eq!(stands(&paid), PAID);
        paid.order
    }

    pub fn passes(&self) -> usize {
        let mine = self.till.office.ask::<ListMyPasses>(BO, pairs(""));
        read::<Passes>(mine).items.len()
    }

    pub fn holds(&self, account: &str) -> i64 {
        self.till.office.studio.holds(account)
    }

    /// What came in by card, before the fees.
    pub fn taken(&self) -> i64 {
        let parts = ["provider_clearing", "processing_fees", "platform_fees"];
        parts.map(|account| self.holds(account)).iter().sum()
    }
}

/// How an order and its payment stand.
pub fn stands(checkout: &Checkout) -> (OrderState, PaymentState, Option<PaymentFailure>) {
    let payment = checkout.payment.as_ref().unwrap();
    (checkout.order.state, payment.state, payment.failure)
}

pub const PAID: (OrderState, PaymentState, Option<PaymentFailure>) =
    (OrderState::Paid, PaymentState::Succeeded, None);

pub fn over(failure: PaymentFailure) -> (OrderState, PaymentState, Option<PaymentFailure>) {
    let state = match failure {
        PaymentFailure::GivenUp | PaymentFailure::ReaderOff | PaymentFailure::ReaderBusy => {
            PaymentState::Cancelled
        }
        PaymentFailure::DeclinedForGood
        | PaymentFailure::NeedsPerson
        | PaymentFailure::Declined
        | PaymentFailure::NotTaken
        | PaymentFailure::NotKnown
        | PaymentFailure::SentBack => PaymentState::Failed,
    };
    (OrderState::Void, state, Some(failure))
}

#[test]
fn the_form_opens_once_stripe_knows_the_payment() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    let form = shop.form(&order);
    assert_eq!(form.state, PaymentState::Starting);
    assert_eq!(form.client_secret, None);
    shop.till.works();
    let form = shop.form(&order);
    assert_eq!(form.public_key.as_deref(), Some(KEYS.1));
    assert_eq!((form.client_secret.is_some(), form.declined), (true, false));
    // The same form takes another card.
    assert!(!shop.till.stripe.fills_in("pi_000", EMPTY_CARD));
    let form = shop.form(&order);
    assert_eq!((form.client_secret.is_some(), form.declined), (true, true));
}

#[test]
fn a_client_pays_and_has_the_pass() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    assert_eq!(stands(&shop.checks(&order)).0, OrderState::AwaitingPayment);
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let paid = shop.checks(&order);
    assert_eq!(stands(&paid), PAID);
    assert_eq!(paid.order.payments[0].amount, cents(10_000));
    let books = ["provider_clearing", "receivable", "deferred_revenue"];
    assert_eq!(
        books.map(|account| shop.holds(account)),
        [10_000, 0, -10_000]
    );
    let mine = shop.till.office.ask::<ListMyOrders>(BO, pairs(""));
    assert_eq!(read::<Orders>(mine).items.len(), 1);
}

#[test]
fn hearing_twice_that_it_was_paid_gives_nothing_more() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    shop.till.stripe.fills_in("pi_000", GOOD_CARD);
    let paid = shop.checks(&order);
    assert_eq!(shop.checks(&order), paid);
    shop.waits(minutes(40));
    assert_eq!((shop.passes(), shop.till.stripe.paid()), (1, 1));
    assert_eq!(shop.form(&order).client_secret, None);
}

#[test]
fn a_payment_nobody_tells_us_about_is_found_all_the_same() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    shop.till.stripe.fills_in("pi_000", GOOD_CARD);
    shop.waits(minutes(3));
    assert_eq!(shop.passes(), 1);
    assert_eq!(stands(&shop.checks(&order)), PAID);
}

#[test]
fn lost_requests_and_answers_make_one_payment() {
    use Mishap::{Fail, LoseAnswer, LoseRequest};
    for mishaps in [
        vec![LoseRequest; 3],
        vec![LoseAnswer; 3],
        vec![LoseAnswer; 5],
        vec![LoseRequest, LoseAnswer, LoseRequest, LoseAnswer],
        vec![LoseAnswer, Fail, LoseRequest],
    ] {
        let shop = Shop::open(&mishaps);
        let order = shop.starts();
        shop.waits(minutes(2));
        assert_eq!(shop.till.stripe.open(), 1, "{mishaps:?}");
        assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
        shop.waits(minutes(4));
        assert_eq!(stands(&shop.checks(&order)), PAID, "{mishaps:?}");
        assert_eq!((shop.passes(), shop.till.stripe.paid()), (1, 1));
    }
}

#[test]
fn who_leaves_pays_nothing_and_a_form_left_open_takes_no_money() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    let left = shop.leaves(&order);
    let state = left.payment.unwrap().state;
    assert_eq!(state, PaymentState::Cancelling);
    assert_eq!(shop.form(&order).client_secret, None);
    shop.till.works();
    assert_eq!(stands(&shop.leaves(&order)), over(PaymentFailure::GivenUp));
    assert!(!shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    assert_eq!(shop.till.stripe.open(), 0);
}

#[test]
fn who_pays_a_moment_before_leaving_has_paid() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    shop.leaves(&order);
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    shop.till.works();
    assert_eq!(stands(&shop.checks(&order)), PAID);
    assert_eq!(shop.passes(), 1);
}

#[test]
fn after_half_an_hour_the_order_is_over() {
    // The looks begin late, so the next one would come long after the half hour.
    let shop = Shop::open(&[Mishap::LoseRequest; 4]);
    let order = shop.starts();
    shop.waits(minutes(29));
    assert_eq!(shop.till.stripe.open(), 1);
    shop.waits(minutes(2));
    assert_eq!(shop.till.stripe.open(), 0);
    assert_eq!(stands(&shop.checks(&order)), over(PaymentFailure::GivenUp));
}

#[test]
fn a_form_that_could_not_be_closed_in_time_is_closed_soon_after() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.waits(minutes(29));
    shop.till.stripe.meets(&[Mishap::LoseRequest; 6]);
    shop.waits(minutes(4));
    assert_eq!(shop.till.stripe.open(), 0);
    assert_eq!(stands(&shop.checks(&order)), over(PaymentFailure::GivenUp));
}

#[test]
fn leaving_before_stripe_knows_of_it_leaves_nothing_open() {
    let shop = Shop::open(&[Mishap::LoseAnswer; 3]);
    let order = shop.starts();
    shop.leaves(&order);
    shop.waits(minutes(5));
    assert_eq!(stands(&shop.checks(&order)), over(PaymentFailure::GivenUp));
    assert_eq!(shop.till.stripe.open(), 0);
}

#[test]
fn a_request_that_never_arrived_is_given_up_after_a_while() {
    let shop = Shop::open(&[Mishap::LoseRequest; 2_000]);
    let order = shop.starts();
    shop.waits(minutes(100));
    shop.till.stripe.meets(&[]);
    // From two hours on it is only looked for.
    shop.till.clock.pass(minutes(60));
    shop.waits(minutes(65));
    assert_eq!(stands(&shop.checks(&order)), over(PaymentFailure::NotTaken));
    assert_eq!((shop.till.stripe.open(), shop.till.stripe.paid()), (0, 0));
}

#[test]
fn what_was_paid_and_cannot_be_given_goes_back() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    shop.till.stripe.fills_in("pi_000", GOOD_CARD);
    let gone = "UPDATE people SET state = 'archived'
                WHERE person_id = 'per_00000000020000000000000000'";
    shop.till.office.studio.script(gone);
    shop.waits(minutes(3));
    assert_eq!(stands(&shop.checks(&order)), over(PaymentFailure::SentBack));
    assert_eq!(shop.till.stripe.refunded(), 10_000);
    assert_eq!(
        (
            shop.holds("provider_clearing"),
            shop.holds("deferred_revenue")
        ),
        (0, 0)
    );
    // The news of it change nothing any more.
    shop.waits(minutes(60));
    assert_eq!(shop.till.stripe.refunded(), 10_000);
}

pub fn membership() -> CreateProduct {
    CreateProduct {
        terms: ProductTerms::Membership(MembershipTerms {
            every: BillingInterval::Months(NonZeroU8::MIN),
            uses: UsesPerPeriod::Unlimited,
            commitment: None,
            freeze: FreezePolicy::Never,
            sign_up_fee: cents(2_000),
            rollover: None,
        }),
        client_level_id: None,
        ..on_sale(10_000)
    }
}

#[test]
fn a_membership_bought_twice_at_once_is_paid_once() {
    let shop = Shop::open(&[]);
    let member = shop.till.office.sells(&membership());
    let wants = StartCheckout {
        lines: vec![SaleLine {
            product_id: member,
            quantity: 1,
            for_person_id: None,
            amount: None,
        }],
        ..shop.wants()
    };
    for _ in 0..2 {
        assert!(shop.till.act(BO, &wants).is_ok());
    }
    shop.till.works();
    for payment in ["pi_000", "pi_001"] {
        assert!(shop.till.stripe.fills_in(payment, GOOD_CARD));
    }
    shop.waits(minutes(3));
    let members = "SELECT count(*) AS n FROM memberships";
    assert_eq!(shop.till.office.studio.count(members), 1);
    let price = shop.holds("provider_clearing");
    assert_eq!(shop.till.stripe.refunded(), price);
}

#[test]
fn the_news_of_stripe_make_us_ask_and_nobody_else_can() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    shop.till.stripe.fills_in("pi_000", GOOD_CARD);
    let name = shop.till.account().unwrap().connection_id;
    let hears = |name: &str, news| shop.hears(name, news);
    let (signature, body) = shop.till.stripe.tells("pi_000");
    assert_eq!(hears(name.as_str(), ("t=1,v1=00", &body)), News::NotGenuine);
    let (_, other) = shop.till.stripe.tells("pi_001");
    assert_eq!(hears(name.as_str(), (&signature, &other)), News::NotGenuine);
    for nobody in ["", "con_00000000090000000000000000"] {
        assert_eq!(hears(nobody, (&signature, &body)), News::NobodyHere);
    }
    shop.till.works();
    assert_eq!(shop.passes(), 0);
    assert_eq!(hears(name.as_str(), (&signature, &body)), News::Taken);
    shop.till.works();
    assert_eq!(shop.passes(), 1);
    assert_eq!(stands(&shop.checks(&order)), PAID);
}

#[test]
fn a_refused_key_stops_the_cards_and_a_new_one_starts_them() {
    let shop = Shop::open(&[]);
    shop.till.stripe.closes("payment_intents");
    let order = shop.starts();
    shop.till.works();
    assert_eq!(stands(&shop.checks(&order)), over(PaymentFailure::NotTaken));
    let account = shop.till.account().unwrap();
    assert_eq!(account.state, AccountState::NeedsSignIn);
    assert_eq!(
        refused(shop.till.act(BO, &shop.wants())),
        ProblemCode::NoCards
    );
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    shop.starts();
}

#[test]
fn renewed_keys_reach_the_page() {
    let shop = Shop::open(&[]);
    let key = |what: &str, rest: &str| format!("{what}_51AbCdEfGhIjKlMn{}", rest.repeat(40));
    let gone = DisconnectCardAccount {
        connection_id: shop.till.account().unwrap().connection_id,
        even_if_open: false,
    };
    assert!(shop.till.act(ANA, &gone).is_ok());
    let connects = |world: &str, rest: &str| {
        let what = |kind: &str| format!("{kind}_{world}");
        let keys = (key(&what("rk"), rest), key(&what("pk"), rest));
        shop.till.connects(ANA, (&keys.0, &keys.1))
    };
    assert!(connects("live", "x").is_ok());
    assert!(connects("live", "y").is_ok());
    let form = shop.form(&shop.starts());
    assert_eq!(form.public_key, Some(key("pk_live", "y")));
    let test = connects("test", "y");
    assert_eq!(refused(test), ProblemCode::AlreadyThere);
}

#[test]
fn an_account_stays_while_a_payment_is_open() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    let connection_id = shop.till.account().unwrap().connection_id;
    let gone = DisconnectCardAccount {
        connection_id,
        even_if_open: false,
    };
    assert_eq!(refused(shop.till.act(ANA, &gone)), ProblemCode::InUse);
    // Nor can the desk take cash for what a card may still pay.
    let by_cash = PaySale {
        order_id: order.clone(),
        payments: vec![DeskPayment {
            with: DeskTender::Cash,
            amount: cents(10_000),
        }],
    };
    assert_eq!(
        refused(shop.till.act(ANA, &by_cash)),
        ProblemCode::WrongMoment
    );
    shop.leaves(&order);
    shop.till.works();
    assert!(shop.till.act(ANA, &gone).is_ok());
}

#[test]
fn an_order_is_only_for_who_started_it_and_for_what_is_on_sale() {
    let shop = Shop::open(&[]);
    let order_id = shop.starts();
    let check = CheckCheckout {
        order_id: order_id.clone(),
    };
    assert_eq!(refused(shop.till.act(ANA, &check)), ProblemCode::NotFound);
    let hidden = shop.till.office.sells(&CreateProduct {
        on_sale: false,
        ..on_sale(100)
    });
    let mut wants = shop.wants();
    wants.lines[0].product_id = hidden;
    assert_eq!(wrong(shop.till.act(BO, &wants))[0].0, "lines.product_id");
    let mut for_ana = shop.wants();
    for_ana.lines[0].for_person_id = Some(id(ANA));
    assert_eq!(refused(shop.till.act(BO, &for_ana)), ProblemCode::NotFound);
    for _ in 0..4 {
        shop.starts();
    }
    let sixth = shop.till.act(BO, &shop.wants());
    assert_eq!(refused(sixth), ProblemCode::TooManyRequests);
}

#[test]
fn what_costs_nothing_is_given_at_once() {
    let shop = Shop::open(&[]);
    let free = shop.till.office.sells(&on_sale(0));
    let mut wants = shop.wants();
    wants.lines[0].product_id = free;
    let checkout: Checkout = read(shop.till.act(BO, &wants));
    assert_eq!(
        (checkout.order.state, checkout.payment),
        (OrderState::Paid, None)
    );
    assert_eq!(shop.passes(), 1);
    // The page to pay in is asked for all the same, and says that there is nothing left to do.
    let form = shop.form(&checkout.order.order_id);
    assert_eq!(
        (form.state, form.client_secret),
        (PaymentState::Succeeded, None)
    );
}
