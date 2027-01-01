//! What people can still do while Stripe, emails or texts are down, and what happens once they are back.

use std::cell::RefCell;
use std::task::Poll;

use jiff::SignedDuration;
use openmind_contract::outages::{Outages, Stopped};
use openmind_contract::sales::{DeskPayment, DeskTender, OrderInfo, PaySale, StartSale};
use openmind_contract::sign_in::StartEmailSignIn;
use openmind_core::membership::MembershipState;
use openmind_core::money::Cents;
use openmind_core::order::OrderState;
use openmind_ports::effects::{Effect, Lanes, NewEffect};
use openmind_ports::http::{Answer, Limits, NoAnswer, Request};
use openmind_ports::messages::{MarketingMessage, OutgoingMessage};
use openmind_ports::repos::{Ending, Store};
use openmind_ports::service::{FaultKind, NOT_DELIVERED, OLD_FAULT, Written};
use openmind_testkit::stripe::GOOD_CARD;
use openmind_testkit::texts::text_fault;

use super::super::products::{cents, shop};
use super::super::sales::back;
use super::super::schedule::pairs;
use super::buying::{PAID, Shop, membership, minutes, stands};
use super::saved::{DECLINED, club};
use super::*;
use crate::outages::{GetOutages, Says, fails, note};

fn seconds(count: i64) -> SignedDuration {
    SignedDuration::from_secs(count)
}

/// What a visitor is told.
pub fn stopped(office: &Office, now: Timestamp) -> Vec<Stopped> {
    let ask = Ask {
        now,
        ..office.studio.ask(&Actor::Visitor)
    };
    let found: Outages = read(answer::<GetOutages>(&office.studio.store, &ask, pairs("")));
    found.items.into_iter().map(|one| one.what).collect()
}

impl Till {
    fn is_down(&self) -> Vec<Stopped> {
        stopped(&self.office, self.clock.now())
    }

    /// Someone who is not signed in wants a code.
    fn wants_a_code(&self, email: &str) {
        let start = StartEmailSignIn {
            email: email.into(),
            language: None,
        };
        let key = self.office.studio.ids.next("press-of-a-button");
        let sent = Sent {
            input: Input::Json(&serde_json::to_string(&start).unwrap()),
            idempotency_key: Some(&key),
        };
        let ask = Ask {
            now: self.clock.now(),
            ..self.office.studio.ask(&Actor::Visitor)
        };
        assert!(execute::<StartEmailSignIn>(&self.office.studio.store, &ask, sent).is_ok());
    }

    fn told(&self) -> i64 {
        let told = "SELECT count(*) AS n FROM events WHERE kind = 'OutageChanged'";
        self.office.studio.count(told)
    }
}

impl Shop {
    fn sells_for_cash(&self) -> OrderInfo {
        let sale = StartSale {
            studio_id: id(1),
            buyer_id: Some(id(BO)),
            lines: self.wants().lines,
            discount: None,
            tip: Cents::ZERO,
        };
        let sale: OrderInfo = read(self.till.act(ANA, &sale));
        let pay = PaySale {
            order_id: sale.order_id,
            payments: vec![DeskPayment {
                with: DeskTender::Cash,
                amount: cents(10_000),
            }],
        };
        read(self.till.act(ANA, &pay))
    }
}

/// A service that takes the connection and then says nothing.
struct Silent(Rc<SetClock>);

#[async_trait(?Send)]
impl Http for Silent {
    async fn send(&self, _: &Request, limits: Limits) -> Result<Answer, NoAnswer> {
        let until = self.0.now().saturating_add(limits.deadline).unwrap();
        std::future::poll_fn(|context| {
            if self.0.now() >= until {
                return Poll::Ready(Err(NoAnswer::TimedOut));
            }
            context.waker().wake_by_ref();
            Poll::Pending
        })
        .await
    }
}

type Happens<'a> = Box<dyn FnOnce() + 'a>;

/// Waits by moving the clock. Something happens at the first time.
struct Meanwhile<'a> {
    clock: &'a SetClock,
    first: RefCell<Option<Happens<'a>>>,
}

#[async_trait(?Send)]
impl Pause for Meanwhile<'_> {
    async fn pause(&self, time: SignedDuration) {
        self.clock.pass(time);
        if let Some(first) = self.first.take() {
            first();
        }
    }
}

/// When each email went out.
struct Stamped<'a>(&'a SetClock, RefCell<Vec<Timestamp>>);

#[async_trait(?Send)]
impl MessageSender for Stamped<'_> {
    async fn send(&self, _: &OutgoingMessage) -> Written<()> {
        self.1.borrow_mut().push(self.0.now());
        Written::Done(())
    }

    fn takes_marketing(&self) -> bool {
        false
    }

    fn knows_marketing_again(&self) -> bool {
        false
    }

    async fn send_marketing(&self, _: &MarketingMessage) -> Written<()> {
        unreachable!("nobody sends news here")
    }
}

#[test]
fn a_code_asked_for_while_stripe_is_silent_goes_out_at_once() {
    let mut shop = Shop::open(&[]);
    shop.till.accounts = through(
        Rc::new(Silent(Rc::clone(&shop.till.clock))),
        &shop.till.clock,
    );
    shop.starts();
    let till = &shop.till;
    let begun = till.clock.now();
    let pause = Meanwhile {
        clock: &till.clock,
        first: RefCell::new(Some(Box::new(|| till.wants_a_code("new@example.com")))),
    };
    let mail = Stamped(&till.clock, RefCell::default());
    till.works_with(&pause, &mail);
    let sent: Vec<_> = mail.1.take();
    assert_eq!(sent.len(), 1);
    assert!(sent[0].duration_since(begun) <= seconds(3), "{sent:?}");
    // Stripe was waited for all the same.
    assert!(till.clock.now().duration_since(begun) >= seconds(10));
}

#[test]
fn while_stripe_is_down_a_client_is_told_and_pays_once_when_it_is_back() {
    let shop = Shop::open(&[]);
    assert_eq!(shop.till.is_down(), []);
    shop.till.stripe.meets(&[Mishap::Fail; 500]);
    let order = shop.starts();
    shop.waits(minutes(3));
    assert_eq!(
        (shop.till.is_down(), shop.till.told()),
        (vec![Stopped::Cards], 1)
    );
    assert_eq!(shop.form(&order).client_secret, None);
    shop.till.stripe.meets(&[]);
    shop.waits(minutes(2));
    assert_eq!((shop.till.is_down(), shop.till.told()), (vec![], 2));
    assert!(shop.form(&order).client_secret.is_some());
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    assert_eq!(stands(&shop.checks(&order)), PAID);
    assert_eq!(shop.till.stripe.paid(), 1);
}

#[test]
fn what_needs_no_card_goes_on_while_stripe_is_down() {
    let shop = Shop::open(&[Mishap::Fail; 500]);
    shop.starts();
    shop.waits(minutes(3));
    assert_eq!(shop.till.is_down(), [Stopped::Cards]);
    assert_eq!(shop.sells_for_cash().state, OrderState::Paid);
    let before = shop.till.mail.sent.borrow().len();
    shop.till.wants_a_code("new@example.com");
    shop.till.works();
    assert!(shop.till.mail.sent.borrow().len() > before);
}

#[test]
fn a_refund_asked_for_while_stripe_is_down_is_sent_once_soon_after() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.till.stripe.meets(&[Mishap::LoseRequest; 2_000]);
    let back = back(&order, 0, 4_000);
    assert!(shop.till.act(ANA, &back).is_ok());
    // Long enough for the usual waits to have grown.
    shop.waits(minutes(60));
    assert_eq!(shop.till.is_down(), [Stopped::Cards]);
    shop.till.stripe.meets(&[]);
    shop.waits(minutes(2));
    assert_eq!(shop.till.is_down(), []);
    assert_eq!(shop.till.stripe.refunded(), 4_000);
}

#[test]
fn codes_go_first_and_all_goes_at_once_when_emails_are_back() {
    let till = Till::open(&[]);
    let people = ["one", "two", "three", "four", "five", "six", "seven"];
    let address = |name: &str| format!("{name}@example.com");
    till.mail.faults.borrow_mut().extend([FaultKind::Down; 500]);
    till.wants_a_code(&address(people[0]));
    till.works();
    // One fault can be chance.
    assert_eq!(till.is_down(), []);
    for _ in 0..12 {
        till.clock.pass(seconds(10));
        till.works();
    }
    assert_eq!(till.is_down(), [Stopped::Emails]);
    for name in &people[1..] {
        till.wants_a_code(&address(name));
    }
    // It is left alone for a while, whoever else wants something.
    let left = till.mail.faults.borrow().len();
    till.works();
    till.works();
    assert!(left - till.mail.faults.borrow().len() <= 4);

    till.mail.faults.borrow_mut().clear();
    till.clock.pass(seconds(60));
    till.works();
    assert_eq!(till.mail.sent.borrow().len(), people.len());
    assert_eq!(till.is_down(), []);
    assert_eq!(till.told(), 2);
}

#[test]
fn a_code_still_comes_as_long_as_it_is_valid() {
    let till = Till::open(&[]);
    till.mail.faults.borrow_mut().extend([FaultKind::Down; 500]);
    till.wants_a_code("one@example.com");
    for _ in 0..48 {
        till.works();
        till.clock.pass(seconds(10));
    }
    assert_eq!(till.mail.sent.borrow().len(), 0);
    till.mail.faults.borrow_mut().clear();
    till.clock.pass(seconds(50));
    till.works();
    assert_eq!(till.mail.sent.borrow().len(), 1);
}

#[test]
fn what_nobody_tried_for_a_while_is_no_longer_told() {
    let till = Till::open(&[]);
    till.office.studio.script(
        "INSERT INTO service_troubles (lanes, since, last_at, faults_in_a_row, rests_until)
         VALUES ('texts', 1, 1, 1, 1), ('marketing', 1, 1, 9, 1);",
    );
    let at = |ms| Timestamp::from_millisecond(ms).unwrap();
    // One fault can be chance, and news and offers concern nobody who reads this.
    assert_eq!(stopped(&till.office, at(2)), []);
    till.office
        .studio
        .script("UPDATE service_troubles SET faults_in_a_row = 2;");
    assert_eq!(stopped(&till.office, at(2)), [Stopped::Texts]);
    assert_eq!(stopped(&till.office, at(15 * 60_000)), [Stopped::Texts]);
    assert_eq!(stopped(&till.office, at(15 * 60_000 + 1)), []);
}

#[test]
fn a_membership_due_while_stripe_is_down_is_charged_once_it_is_back() {
    for mishap in [Mishap::LoseRequest, Mishap::LoseAnswer, Mishap::Fail] {
        let shop = club();
        let before = shop.till.stripe.paid();
        shop.till.stripe.meets(&vec![mishap; 20_000]);
        shop.on("2027-02-05");
        for _ in 0..5 {
            shop.jobs();
            shop.waits(minutes(60));
        }
        assert_eq!(shop.member().state, MembershipState::Active, "{mishap:?}");
        shop.till.stripe.meets(&[]);
        for day in 6..10 {
            shop.on(&format!("2027-02-{day:02}"));
        }
        assert_eq!(shop.till.stripe.paid(), before + 1, "{mishap:?}");
        assert_eq!(shop.letters(DECLINED), 0, "{mishap:?}");
        assert_eq!(shop.member().state, MembershipState::Active, "{mishap:?}");
    }
}

fn says(till: &Till, lanes: Lanes, says: Says) {
    let now = till.clock.now();
    let noted = till.office.studio.store.change(&mut |repos| {
        note((lanes, says), repos, now)?;
        Ok(Ending::Keep)
    });
    assert_eq!(noted, Ok(()));
}

#[test]
fn a_fault_long_after_the_last_outage_begins_another() {
    let till = Till::open(&[]);
    says(&till, Lanes::Cards, Says::Fails);
    says(&till, Lanes::Cards, Says::Fails);
    assert_eq!(till.is_down(), [Stopped::Cards]);
    till.clock.pass(minutes(16));
    says(&till, Lanes::Cards, Says::Fails);
    assert_eq!(till.is_down(), []);
    says(&till, Lanes::Cards, Says::Fails);
    assert_eq!((till.is_down(), till.told()), (vec![Stopped::Cards], 2));
}

#[test]
fn news_and_offers_keep_their_own_waits() {
    for (kind, lanes, hurried) in [
        ("SendCampaign", Lanes::Marketing, 0),
        ("SendText", Lanes::Texts, 1),
    ] {
        let till = Till::open(&[]);
        let later = till.clock.now().saturating_add(minutes(30)).unwrap();
        let effect = NewEffect {
            id: id(77),
            effect: Effect::ForgetVisitors(id(1)),
            once_key: "one".into(),
            lane: "one".into(),
            merchant: None,
            run_after: later,
            give_up_at: later,
        };
        let added = till.office.studio.store.change(&mut |repos| {
            repos.effects().add(&effect, till.clock.now())?;
            Ok(Ending::Keep)
        });
        assert_eq!(added, Ok(()));
        till.office.studio.script(match kind {
            "SendText" => "UPDATE effects SET kind = 'SendText', attempt = 1;",
            _ => "UPDATE effects SET kind = 'SendCampaign', attempt = 1;",
        });
        for one in [Says::Fails, Says::Fails, Says::Works] {
            says(&till, lanes, one);
        }
        let moved = "SELECT count(*) AS n FROM effects WHERE run_after < give_up_at";
        assert_eq!(till.office.studio.count(moved), hurried, "{kind}");
    }
}

#[test]
fn what_is_about_one_request_is_no_outage() {
    let fault = |status, code: &str| ServiceFault {
        status,
        ..text_fault(FaultKind::Down, Some(code))
    };
    assert!(fails(&fault(Some(500), "api_error")));
    for about_one in [
        fault(Some(500), OLD_FAULT),
        fault(None, NOT_DELIVERED),
        fault(Some(409), "in_use"),
    ] {
        assert!(!fails(&about_one), "{about_one:?}");
    }
}

/// It needs a customer at Stripe before its form, and that request met the fault.
#[test]
fn a_membership_begun_while_stripe_is_down_gets_its_form_too() {
    let office = shop();
    let month = office.sells(&membership());
    let shop = Shop::of(office, month);
    shop.till.stripe.meets(&[Mishap::Fail; 500]);
    let order = shop.starts();
    shop.waits(minutes(3));
    assert_eq!(shop.form(&order).client_secret, None);
    shop.till.stripe.meets(&[]);
    shop.waits(minutes(2));
    assert!(shop.form(&order).client_secret.is_some());
    assert_eq!(shop.till.is_down(), []);
}
