//! Paying in our payment box, on a website of the studio.

use openmind_contract::checkout::{CheckCheckout, Checkout, LeaveCheckout, StartCheckout};
use openmind_contract::payment_box::{BoxAnswer, BoxNow, BoxShown, GoOnInBox, PayInBox, PayWith};
use openmind_contract::products::CreateProduct;
use openmind_core::id::Order;
use openmind_core::money::Money;
use openmind_core::order::OrderState;
use openmind_core::payment::Shown;
use openmind_ports::payments::{Decline, DeclineReason, PaymentSeen, WaitsFor};
use openmind_ports::repos::{Ending, Store as _};
use openmind_testkit::stripe::{GOOD_CARD, Mishap};

use super::super::office::on_website;
use super::super::products::{on_sale, shop};
use super::buying::{Shop, membership, minutes};
use super::*;
use crate::action::{AtBox, Page};
use crate::checkout::in_box::ShowBox;
use crate::checkout::settle::hear;

/// Bo on the studio's website, with an order for the pack.
pub struct Frame {
    pub shop: Shop,
    pub order: Id<Order>,
    pub at_box: AtBox,
}

pub fn at_box(begun: &Checkout) -> AtBox {
    let ticket = begun.payment_box.as_ref().unwrap();
    let url = ticket.url.0.reveal();
    let ticket = url.strip_prefix("https://studio.example/pay/box#");
    AtBox {
        ticket: Secret::new(ticket.unwrap().to_owned()),
        opened: None,
        network: "192.0.2.1".to_owned(),
    }
}

fn starts(shop: &Shop, wanted: &StartCheckout) -> Checkout {
    read(on_site(shop, wanted))
}

/// Bo does this on the website, now.
pub fn on_site<C: Command>(shop: &Shop, command: &C) -> Outcome {
    let (actor, page) = on_website(BO);
    on_page(shop, (&actor, &page), command)
}

/// Someone does this on a page of a website, now.
pub fn on_page<C: Command>(shop: &Shop, (actor, page): (&Actor, &Page), command: &C) -> Outcome {
    let input = serde_json::to_string(command).unwrap();
    let ask = Ask {
        now: shop.till.clock.now(),
        page: Some(page),
        ..shop.till.office.studio.ask(actor)
    };
    let key = shop.till.office.studio.ids.next("press-of-a-button");
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: Some(&key),
    };
    shop.till.first_as(&ask, (C::FACTS.path, &input), |ask| {
        execute::<C>(&shop.till.office.studio.store, ask, sent)
    })
}

/// Does this in the box, now.
pub fn in_box<C: Command>(shop: &Shop, at_box: &AtBox, command: &C) -> Outcome {
    let studio = &shop.till.office.studio;
    let input = serde_json::to_string(command).unwrap();
    let key = studio.ids.next("press-of-a-button");
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: Some(&key),
    };
    let ask = Ask {
        now: shop.till.clock.now(),
        at_box: Some(at_box),
        ..studio.ask(&Actor::Visitor)
    };
    shop.till.first_as(&ask, (C::FACTS.path, &input), |ask| {
        execute::<C>(&studio.store, ask, sent)
    })
}

impl Frame {
    pub fn open() -> Self {
        Self::with(&on_sale(10_000))
    }

    fn with(product: &CreateProduct) -> Self {
        let office = shop();
        office.lists_the_website();
        office.studio.script(
            "INSERT INTO contact_points (contact_point_id, person_id, kind, value, is_primary)
             VALUES ('cpt_00000000090000000000000000', 'per_00000000020000000000000000', 'email',
               'bo@example.com', 1)",
        );
        let product = office.sells(product);
        let shop = Shop::of(office, product);
        let wanted = shop.wants();
        Self::of(shop, &wanted)
    }

    pub fn of(shop: Shop, wanted: &StartCheckout) -> Self {
        let begun = starts(&shop, wanted);
        assert_eq!(begun.order.state, OrderState::AwaitingPayment);
        assert_eq!(begun.payment, None);
        Self {
            at_box: at_box(&begun),
            order: begun.order.order_id,
            shop,
        }
    }

    fn ask<'a>(&'a self, actor: &'a Actor) -> Ask<'a> {
        Ask {
            now: self.shop.till.clock.now(),
            at_box: Some(&self.at_box),
            ..self.shop.till.office.studio.ask(actor)
        }
    }

    pub fn sends<C: Command>(&self, command: &C) -> Outcome {
        in_box(&self.shop, &self.at_box, command)
    }

    fn pays(&self, token: &str) -> Outcome {
        self.pays_with(token, None)
    }

    pub fn pays_with(&self, token: &str, email: Option<&str>) -> Outcome {
        self.sends(&PayInBox {
            with: PayWith::NewCard {
                confirmation_token: token.to_owned(),
                email: email.map(Into::into),
            },
            robot_answer: None,
        })
    }

    fn tries(&self, token: &str) -> BoxNow {
        let answer: BoxAnswer = read(self.pays(token));
        assert_eq!(answer.now, BoxNow::Working);
        self.shop.till.works();
        self.now()
    }

    pub fn looks(&self) -> Outcome {
        let store = &self.shop.till.office.studio.store;
        let sent = Sent {
            input: Input::Pairs(""),
            idempotency_key: None,
        };
        let ask = self.ask(&Actor::Visitor);
        self.shop
            .till
            .first_as(&ask, (ShowBox::FACTS.path, ""), |ask| {
                answer::<ShowBox>(store, ask, sent)
            })
    }

    pub fn shows(&self) -> BoxShown {
        read(self.looks())
    }

    pub fn now(&self) -> BoxNow {
        self.shows().now
    }

    pub fn goes_on(&self) -> BoxNow {
        let answer: BoxAnswer = read(self.sends(&GoOnInBox {}));
        answer.now
    }

    pub fn checks(&self) -> Checkout {
        let order_id = self.order.clone();
        read(on_site(&self.shop, &CheckCheckout { order_id }))
    }
}

pub const REFUSED: BoxNow = BoxNow::Declined { try_again: true };

#[test]
fn the_box_shows_what_is_paid_and_for_whom() {
    let shown = Frame::open().shows();
    assert_eq!(shown.now, BoxNow::Ready);
    assert_eq!(shown.page, "https://www.example.com");
    assert_eq!(shown.by_card, shown.order.total);
    assert_eq!((shown.keeps_card, shown.order.buyer_name), (false, None));
    assert_eq!(shown.buyer.email, "b…@example.com");
}

#[test]
fn a_good_card_pays_and_the_website_hears_it() {
    let frame = Frame::open();
    assert_eq!(frame.tries("ctoken_good"), BoxNow::Paid);
    let paid = frame.checks();
    assert_eq!(paid.order.state, OrderState::Paid);
    assert_eq!(paid.payment_box, None);
    assert_eq!(frame.shop.passes(), 1);
    assert_eq!(frame.shop.taken(), 10_000);
    // Nothing more can be paid with the same ticket.
    let again = frame.pays("ctoken_good");
    assert_eq!(code(again), Some(ProblemCode::WrongMoment));
}

#[test]
fn a_refused_card_leaves_room_for_another() {
    let frame = Frame::open();
    assert_eq!(frame.tries("ctoken_empty"), REFUSED);
    assert_eq!(frame.shop.till.stripe.open(), 0);
    assert_eq!(frame.tries("ctoken_good"), BoxNow::Paid);
    assert_eq!(frame.shop.till.stripe.paid(), 1);
    assert_eq!(frame.shop.passes(), 1);
}

#[test]
fn after_five_cards_the_order_is_over() {
    let frame = Frame::open();
    for _ in 0..4 {
        assert_eq!(frame.tries("ctoken_empty"), REFUSED);
    }
    let last = BoxNow::Declined { try_again: false };
    assert_eq!(frame.tries("ctoken_empty"), last);
    assert_eq!(frame.checks().order.state, OrderState::Void);
}

#[test]
fn whoever_tries_out_cards_is_stopped() {
    let mut frame = Frame::open();
    for order in 0..2 {
        for _ in 0..5 {
            frame.tries("ctoken_stolen");
        }
        if order == 0 {
            let begun = starts(&frame.shop, &frame.shop.wants());
            frame.at_box = at_box(&begun);
        }
    }
    frame.at_box = at_box(&starts(&frame.shop, &frame.shop.wants()));
    let stopped = frame.pays("ctoken_good");
    assert_eq!(code(stopped), Some(ProblemCode::TooManyRequests));
    let open = "SELECT count(*) AS n FROM card_declines WHERE network_hash LIKE '%192%'";
    assert_eq!(frame.shop.till.office.studio.count(open), 0);
}

#[test]
fn the_bank_asks_in_the_box_and_our_server_takes_the_money() {
    for (is_good, end) in [(true, BoxNow::Paid), (false, REFUSED)] {
        let frame = Frame::open();
        let asked = frame.tries("ctoken_careful");
        assert!(matches!(asked, BoxNow::BankCheck { .. }), "{asked:?}");
        frame.shop.till.stripe.bank_checks("pi_000", is_good);
        // What the bank said is no payment yet.
        assert_eq!(frame.shop.till.stripe.paid(), 0);
        let now = frame.goes_on();
        assert!(!matches!(now, BoxNow::BankCheck { .. }), "{now:?}");
        frame.shop.till.works();
        assert_eq!(frame.now(), end);
        assert_eq!(frame.shop.taken(), if is_good { 10_000 } else { 0 });
    }
}

#[test]
fn a_page_that_is_closed_after_the_banks_check_still_pays() {
    let frame = Frame::open();
    frame.tries("ctoken_careful");
    frame.shop.till.stripe.bank_checks("pi_000", true);
    frame.shop.waits(minutes(20));
    assert_eq!(frame.now(), BoxNow::Paid);
}

#[test]
fn a_script_of_the_website_can_take_no_money_with_what_it_sees() {
    let frame = Frame::open();
    frame.tries("ctoken_careful");
    // A browser with the secret of the payment gets nothing done.
    assert!(!frame.shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    // Nor does a card that is kept at Stripe, or one that would be kept without a word.
    for token in ["ctoken_saved", "ctoken_keep"] {
        let frame = Frame::open();
        assert_eq!(frame.tries(token), REFUSED, "{token}");
        assert_eq!(frame.shop.till.stripe.paid(), 0);
    }
    let odd = frame.pays("pm_good");
    assert!(odd.is_err());
}

#[test]
fn a_card_is_kept_only_when_the_person_types_their_own_email() {
    let frame = Frame::with(&membership());
    assert!(frame.shows().keeps_card);
    let with = |email: Option<&str>| frame.pays_with("ctoken_keep", email);
    for other in [None, Some("someone@example.com")] {
        assert_eq!(wrong(with(other))[0].0, "with.email");
    }
    assert!(with(Some(" Bo@Example.com ")).is_ok());
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Paid);
    frame.shop.waits(minutes(1));
    assert_eq!(frame.shop.cards().len(), 1);
    assert_eq!(frame.shop.passes(), 2);
}

#[test]
fn a_ticket_opens_one_order_until_its_time_is_over() {
    let mut frame = Frame::open();
    let after_a_reload = at_box(&frame.checks());
    assert_eq!(after_a_reload.ticket.reveal(), frame.at_box.ticket.reveal());
    frame.shop.waits(minutes(31));
    let refused = frame.pays("ctoken_good");
    assert_eq!(code(refused), Some(ProblemCode::NeedsSignIn));
    assert_eq!(frame.now(), BoxNow::Over, "it still says what became of it");
    assert_eq!(frame.checks().payment_box, None);
    let begun = starts(&frame.shop, &frame.shop.wants());
    frame.at_box = at_box(&begun);
    assert_eq!(frame.checks().order.state, OrderState::Void);
    frame.at_box.ticket = Secret::new(format!("{}0", frame.at_box.ticket.reveal()));
    assert_eq!(code(frame.looks()), Some(ProblemCode::NeedsSignIn));
}

#[test]
fn what_was_left_can_not_be_paid() {
    let frame = Frame::open();
    let order_id = frame.order.clone();
    let left: Checkout = read(on_site(&frame.shop, &LeaveCheckout { order_id }));
    assert_eq!(left.order.state, OrderState::Void);
    assert_eq!(frame.now(), BoxNow::Over);
    let refused = frame.pays("ctoken_good");
    assert_eq!(code(refused), Some(ProblemCode::WrongMoment));
}

#[test]
fn leaving_while_the_bank_asks_takes_no_money() {
    let frame = Frame::open();
    frame.tries("ctoken_careful");
    let order_id = frame.order.clone();
    assert!(on_site(&frame.shop, &LeaveCheckout { order_id }).is_ok());
    frame.shop.till.stripe.bank_checks("pi_000", true);
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Over);
    assert_eq!(frame.shop.till.stripe.paid(), 0);
}

#[test]
fn the_box_closes_when_the_owner_turns_payment_off() {
    let frame = Frame::open();
    let studio = &frame.shop.till.office.studio;
    studio.script(r#"UPDATE sites SET allows_json = '{"sign_in":true,"payment":false}'"#);
    assert_eq!(code(frame.looks()), Some(ProblemCode::TurnedOffHere));
    let refused = frame.pays("ctoken_good");
    assert_eq!(code(refused), Some(ProblemCode::TurnedOffHere));
}

impl Frame {
    pub fn leaves(&self) {
        let order_id = self.order.clone();
        assert!(on_site(&self.shop, &LeaveCheckout { order_id }).is_ok());
    }

    /// They press the button, and nothing was sent yet.
    pub fn presses(&self, token: &str) {
        let answer: BoxAnswer = read(self.pays(token));
        assert_eq!(answer.now, BoxNow::Working);
    }

    /// Nothing was taken, nothing can be, and the order is over.
    fn is_over(&self) {
        assert_eq!(self.now(), BoxNow::Over);
        assert_eq!(self.checks().order.state, OrderState::Void);
        let stripe = &self.shop.till.stripe;
        assert_eq!((stripe.paid(), stripe.open()), (0, 0));
        assert_eq!(self.shop.passes(), 0);
    }
}

#[test]
fn who_leaves_right_after_pressing_pays_nothing() {
    let frame = Frame::open();
    frame.presses("ctoken_good");
    frame.leaves();
    frame.shop.till.works();
    frame.is_over();
}

#[test]
fn a_card_is_not_asked_for_money_after_the_time_is_over() {
    let frame = Frame::open();
    frame.presses("ctoken_good");
    // Nothing worked for a while.
    frame.shop.till.clock.pass(minutes(40));
    frame.shop.till.works();
    frame.shop.till.works();
    frame.is_over();
}

#[test]
fn an_order_that_was_left_takes_no_other_card() {
    // Five requests tell that the card is refused, and the next one would cancel the payment.
    let frame = Frame::open();
    frame.presses("ctoken_empty");
    frame.shop.till.stripe.meets(&lost_from(5));
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Working);
    frame.leaves();
    frame.shop.till.stripe.meets(&[]);
    frame.shop.waits(minutes(5));
    frame.is_over();
    let late = frame.pays("ctoken_good");
    assert_eq!(code(late), Some(ProblemCode::WrongMoment));
}

/// All goes well before the request with this number. Then nothing arrives any more.
pub fn lost_from(number: usize) -> Vec<Mishap> {
    let mut mishaps = vec![Mishap::None; number];
    mishaps.extend([Mishap::LoseRequest; 30]);
    mishaps
}

#[test]
fn a_lost_answer_never_loses_the_money_or_takes_it_twice() {
    for mishap in [Mishap::LoseRequest, Mishap::LoseAnswer, Mishap::Fail] {
        for number in 0..5 {
            let frame = Frame::open();
            let mut mishaps = vec![Mishap::None; number];
            mishaps.push(mishap);
            frame.shop.till.stripe.meets(&mishaps);
            frame.presses("ctoken_good");
            frame.shop.till.works();
            frame.shop.waits(minutes(5));
            let now = frame.now();
            let is_paid = now == BoxNow::Paid;
            // Stripe repeats its own failure. Where money could move, it then takes another try.
            let is_stuck = mishap == Mishap::Fail && number == 3;
            assert_eq!(is_paid, !is_stuck, "{mishap:?} {number}: {now:?}");
            assert!(is_paid || now == REFUSED, "{now:?}");
            let stripe = &frame.shop.till.stripe;
            assert_eq!((stripe.paid(), stripe.open()), (usize::from(is_paid), 0));
            assert_eq!(frame.shop.passes(), usize::from(is_paid));
            if !is_paid {
                assert_eq!(frame.tries("ctoken_good"), BoxNow::Paid);
            }
        }
    }
}

#[test]
fn who_waits_for_their_money_is_never_told_that_none_was_taken() {
    let frame = Frame::open();
    frame.presses("ctoken_good");
    // Nothing can be given to them any more.
    frame.shop.till.office.studio.script(
        "UPDATE people SET state = 'archived' WHERE person_id = 'per_00000000020000000000000000'",
    );
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::SentBack);
    assert_eq!(frame.shop.till.stripe.paid(), 1);
    frame.leaves();
    assert_eq!(frame.now(), BoxNow::SentBack);
}

#[test]
fn nobody_waits_longer_than_a_few_minutes_for_stripe() {
    let frame = Frame::with(&membership());
    let answer: BoxAnswer = read(frame.pays_with("ctoken_good", Some("bo@example.com")));
    assert_eq!(answer.now, BoxNow::Working);
    frame.shop.till.stripe.meets(&lost_from(0));
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Working);
    frame.shop.waits(minutes(5));
    assert_eq!(frame.now(), REFUSED);
}

#[test]
fn a_fault_of_stripe_after_the_banks_check_passes() {
    let frame = Frame::open();
    frame.tries("ctoken_careful");
    let stripe = &frame.shop.till.stripe;
    stripe.bank_checks("pi_000", true);
    // One request looks, and the next one takes the money.
    stripe.meets(&[Mishap::None, Mishap::Fail]);
    frame.shop.waits(minutes(10));
    assert_eq!(frame.now(), BoxNow::Paid);
    assert_eq!(frame.shop.till.stripe.paid(), 1);
}

#[test]
fn a_card_that_is_refused_after_someone_left_still_counts() {
    // The payment is there, and then nothing more arrives.
    let frame = Frame::open();
    frame.presses("ctoken_empty");
    frame.shop.till.stripe.meets(&lost_from(1));
    frame.shop.till.works();
    frame.leaves();
    let studio = &frame.shop.till.office.studio;
    let declines = || studio.count("SELECT count(*) AS n FROM card_declines");
    assert_eq!(declines(), 0);
    let actor = Actor::Visitor;
    let ask = frame.ask(&actor);
    for _ in 0..2 {
        let heard = studio.store.change(&mut |repos| {
            let row = repos.card_payments().last_of(&frame.order)?.unwrap();
            let seen = PaymentSeen {
                payment: row.provider.clone().unwrap(),
                ours: Some(row.id.clone()),
                money: Money {
                    amount: row.amount,
                    currency: "USD".parse().unwrap(),
                },
                shown: Shown::NeedsClient,
                waits_for: Some(WaitsFor::Card),
                decline: Some(Decline {
                    code: None,
                    reason: DeclineReason::MayPass,
                }),
                client_secret: None,
            };
            assert!(hear(row, &seen, repos, &ask).is_ok());
            Ok(Ending::Keep)
        });
        assert_eq!(heard, Ok(()));
        assert_eq!(declines(), 1);
    }
}
