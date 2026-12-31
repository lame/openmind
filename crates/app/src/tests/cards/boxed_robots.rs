//! The check for robots in the payment box, after many declined cards.

use std::cell::{Cell, RefCell};

use jiff::SignedDuration;
use openmind_core::robots::{MADE_UP_ANSWER, MADE_UP_WIDGET};
use openmind_core::variable::{Values, Variable};
use openmind_ports::repos::{Ending, Store as _};
use openmind_ports::robots::RobotChecks;
use openmind_ports::service::{FaultKind, Service, Step};
use openmind_testkit::robots::MadeUpRobots;

use super::super::products::on_sale;
use super::boxed::{Frame, REFUSED, at_box, on_site};
use super::*;
use crate::checkout::in_box::before;
use openmind_contract::checkout::Checkout;
use openmind_contract::payment_box::{BoxNow, PayInBox, PayWith};

/// Turnstile, which says what the test wants. At first it can't be reached.
#[derive(Default)]
pub struct Widget {
    says: Cell<Option<bool>>,
    asked: RefCell<Vec<(String, String)>>,
    is_made_up: Cell<bool>,
}

#[async_trait(?Send)]
impl RobotChecks for Widget {
    async fn is_person(&self, secret: &Secret, answer: &Secret) -> Result<bool, ServiceFault> {
        if self.is_made_up.get() {
            return MadeUpRobots.is_person(secret, answer).await;
        }
        let asked = (secret.reveal().to_owned(), answer.reveal().to_owned());
        self.asked.borrow_mut().push(asked);
        self.says.get().ok_or(ServiceFault {
            service: Service::Turnstile,
            step: Step("turnstile.verify"),
            kind: FaultKind::Down,
            status: None,
            code: None,
            retry_after: None,
        })
    }
}

fn keys() -> Values {
    let secret = |text: &str| Secret::new(text.to_owned());
    Values::from_iter([
        (Variable::TurnstileSiteKey, secret("site")),
        (Variable::TurnstileSecretKey, secret("secret")),
    ])
}

fn pay(token: &str, answer: Option<&str>) -> PayInBox {
    PayInBox {
        with: PayWith::NewCard {
            confirmation_token: token.to_owned(),
            email: None,
        },
        robot_answer: answer.map(str::to_owned),
    }
}

impl Frame {
    fn answers(&self, answer: Option<&str>) -> Option<ProblemCode> {
        code(self.sends(&pay("ctoken_good", answer)))
    }

    fn payments(&self) -> i64 {
        let all = "SELECT count(*) AS n FROM payments";
        self.shop.till.office.studio.count(all)
    }

    fn orders_again(&mut self) {
        let begun: Checkout = read(on_site(&self.shop, &self.shop.wants()));
        self.at_box = at_box(&begun);
        self.order = begun.order.order_id;
    }

    /// As many more of this person were declined just before, on the same network.
    fn others_decline(&self, person: &str, many: i64) {
        let person = person.parse().unwrap();
        let noted = self.shop.till.office.studio.store.change(&mut |repos| {
            let row = repos.card_payments().last_of(&self.order)?.unwrap();
            let network = row.here.and_then(|here| here.network).unwrap();
            for seconds in 1..=many {
                let at = before(
                    self.shop.till.clock.now(),
                    SignedDuration::from_secs(seconds),
                );
                repos
                    .payment_box()
                    .note_decline(&row.id, &person, &network, at)?;
            }
            Ok(Ending::Keep)
        });
        assert_eq!(noted, Ok(()));
    }
}

const ANA_ID: &str = "per_00000000010000000000000000";
const BO_ID: &str = "per_00000000020000000000000000";

/// One card of Bo was declined, and then as many more.
fn after_one_and(person: &str, many: i64, values: Values) -> Frame {
    let mut frame = Frame::open();
    frame.shop.till.office.studio.secrets.variables = values;
    let declined = frame.sends(&pay("ctoken_empty", None));
    assert!(declined.is_ok());
    frame.shop.till.works();
    assert_eq!(frame.now(), REFUSED);
    if many > 0 {
        frame.others_decline(person, many);
    }
    frame
}

#[test]
fn nobody_is_asked_after_a_few_declined_cards() {
    let frame = after_one_and(BO_ID, 3, keys());
    assert_eq!(frame.shows().robot_check, None);
    // What comes along anyway is not looked at.
    assert_eq!(frame.answers(Some("a guess")), None);
    assert!(frame.shop.till.robots.asked.borrow().is_empty());
}

#[test]
fn after_many_no_card_is_tried_without_a_person() {
    let frame = after_one_and(BO_ID, 4, keys());
    let widget = &frame.shop.till.robots;
    let payments = frame.payments();
    assert_eq!(frame.shows().robot_check.as_deref(), Some("site"));
    let needed = Some(ProblemCode::NeedsRobotCheck);
    assert_eq!(frame.answers(None), needed);
    assert!(widget.asked.borrow().is_empty());
    let down = Some(ProblemCode::ServiceUnavailable);
    assert_eq!(frame.answers(Some("an answer")), down);
    widget.says.set(Some(false));
    assert_eq!(frame.answers(Some("an answer")), needed);
    assert_eq!(frame.payments(), payments);
    assert_eq!(frame.shop.till.stripe.open(), 0);
}

#[test]
fn each_try_needs_its_own_yes() {
    let frame = after_one_and(BO_ID, 4, keys());
    let widget = &frame.shop.till.robots;
    let needed = Some(ProblemCode::NeedsRobotCheck);
    widget.says.set(Some(true));
    // What the service said about one try is no answer for the next.
    assert_eq!(frame.answers(None), needed);
    assert_eq!(frame.answers(Some("a person")), None);
    let asked = widget.asked.borrow().last().cloned();
    assert_eq!(asked, Some(("secret".to_owned(), "a person".to_owned())));
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Paid);
}

#[test]
fn many_declined_cards_on_one_network_are_enough() {
    let few = after_one_and(ANA_ID, 8, keys());
    assert_eq!(few.shows().robot_check, None);
    let mut many = after_one_and(ANA_ID, 9, keys());
    let needed = Some(ProblemCode::NeedsRobotCheck);
    assert_eq!(many.answers(None), needed);
    many.at_box.network = "198.51.100.1".to_owned();
    assert_eq!(many.shows().robot_check, None);
    assert_eq!(many.answers(None), None);
}

#[test]
fn a_new_order_is_no_way_around_it() {
    let mut frame = after_one_and(BO_ID, 4, keys());
    frame.orders_again();
    let needed = Some(ProblemCode::NeedsRobotCheck);
    assert_eq!(frame.answers(None), needed);
}

#[test]
fn a_saved_card_needs_it_too() {
    let mut frame = super::boxed_saved::open(&on_sale(10_000));
    let card_id = frame.opens();
    frame.shop.till.office.studio.secrets.variables = keys();
    frame.shop.till.office.studio.script(
        "WITH RECURSIVE n(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM n WHERE n < 5)
         INSERT INTO card_declines (payment_id, at, person_id, network_hash)
         SELECT (SELECT min(payment_id) FROM payments), created_at - n, buyer_id, 'x'
         FROM (SELECT created_at, buyer_id FROM orders ORDER BY created_at DESC LIMIT 1), n",
    );
    let needed = Some(ProblemCode::NeedsRobotCheck);
    assert_eq!(code(frame.pays_saved(&card_id)), needed);
    frame.shop.till.robots.says.set(Some(true));
    let paid = frame.sends(&PayInBox {
        with: PayWith::SavedCard { card_id },
        robot_answer: Some("a person".to_owned()),
    });
    assert_eq!(code(paid), None);
}

#[test]
fn a_person_is_stopped_too_after_far_too_many() {
    let frame = after_one_and(BO_ID, 9, keys());
    frame.shop.till.robots.says.set(Some(true));
    let stopped = Some(ProblemCode::TooManyRequests);
    assert_eq!(frame.answers(Some("a person")), stopped);
}

#[test]
fn without_the_keys_all_is_as_before() {
    let frame = after_one_and(BO_ID, 4, Values::default());
    assert_eq!(frame.shows().robot_check, None);
    assert_eq!(frame.answers(None), None);
}

#[test]
fn an_answer_that_is_too_long_goes_nowhere() {
    let frame = after_one_and(BO_ID, 4, keys());
    for answer in [String::new(), "a".repeat(2_049)] {
        let refused = frame.answers(Some(&answer));
        assert_eq!(refused, Some(ProblemCode::WrongFields));
    }
    assert!(frame.shop.till.robots.asked.borrow().is_empty());
}

#[test]
fn a_try_out_has_a_made_up_check() {
    let frame = after_one_and(BO_ID, 4, keys());
    let studio = &frame.shop.till.office.studio;
    studio.script("INSERT INTO try_outs (only_one, made_at) VALUES (1, 0)");
    frame.shop.till.robots.is_made_up.set(true);
    assert_eq!(frame.shows().robot_check.as_deref(), Some(MADE_UP_WIDGET));
    let needed = Some(ProblemCode::NeedsRobotCheck);
    assert_eq!(frame.answers(Some("a guess")), needed);
    assert_eq!(frame.answers(Some(MADE_UP_ANSWER)), None);
}

/// The next one is not declined yet, but it may be.
#[test]
fn cards_that_are_asked_at_the_same_moment_count_too() {
    let mut frame = after_one_and(BO_ID, 3, keys());
    frame.orders_again();
    assert_eq!(frame.shows().robot_check, None);
    assert_eq!(frame.answers(None), None);
    frame.orders_again();
    let needed = Some(ProblemCode::NeedsRobotCheck);
    assert_eq!(frame.answers(None), needed);
    // Once the first one is paid, there are four again.
    frame.shop.till.works();
    assert_eq!(frame.answers(None), None);
}

#[test]
fn cards_asked_from_one_network_at_the_same_moment_count_too() {
    let mut frame = after_one_and(ANA_ID, 8, keys());
    frame.orders_again();
    assert_eq!(frame.answers(None), None);
    frame.orders_again();
    let needed = Some(ProblemCode::NeedsRobotCheck);
    assert_eq!(frame.answers(None), needed);
}
