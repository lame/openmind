//! A bill that is paid in the payment box of a website. It stays owed until it is paid, whatever
//! happens in the box.

use openmind_contract::checkout::Checkout;
use openmind_contract::payment_box::BoxNow;
use openmind_contract::sales::{DeskPayment, DeskTender, PaySale};
use openmind_contract::saved_cards::PayMyBill;
use openmind_core::id::Order;
use openmind_core::order::OrderState;
use openmind_core::payment::PaymentFailure;
use openmind_testkit::stripe::{EMPTY_CARD, GOOD_CARD, Mishap};

use super::super::office::on_website;
use super::boxed::{Frame, REFUSED, at_box, lost_from, on_page, on_site};
use super::buying::{Shop, minutes};
use super::saved::club;
use super::*;

const EMAIL: Option<&str> = Some("bo@example.com");
const NO_MORE: BoxNow = BoxNow::Declined { try_again: false };

/// The saved card of Bo was refused in February.
fn owing() -> Shop {
    let shop = club();
    shop.till.office.lists_the_website();
    shop.till.stripe.turns(EMPTY_CARD);
    shop.on("2027-02-05");
    shop.till.stripe.turns(GOOD_CARD);
    shop
}

fn opens(shop: &Shop, order_id: &Id<Order>) -> Outcome {
    let order_id = order_id.clone();
    on_site(shop, &PayMyBill { order_id })
}

/// Bo opens the box for that bill on the studio's website.
fn on_the_website() -> Frame {
    let shop = owing();
    let order = shop.owes().order_id;
    let begun: Checkout = read(opens(&shop, &order));
    Frame {
        at_box: at_box(&begun),
        order,
        shop,
    }
}

/// The same, ten minutes before the daily work charges the saved card once more.
fn shortly_before_ten() -> Frame {
    let shop = owing();
    let clock = &shop.till.clock;
    let before_ten: Timestamp = "2027-02-06T14:50:00Z".parse().unwrap();
    clock.pass(before_ten.duration_since(clock.now()));
    let order = shop.owes().order_id;
    let begun: Checkout = read(opens(&shop, &order));
    Frame {
        at_box: at_box(&begun),
        order,
        shop,
    }
}

impl Frame {
    fn opens_again(&mut self) {
        let begun: Checkout = read(opens(&self.shop, &self.order));
        self.at_box = at_box(&begun);
    }

    fn tries_new(&self, token: &str) -> BoxNow {
        assert!(self.pays_with(token, EMAIL).is_ok());
        self.shop.till.works();
        self.now()
    }

    fn cannot_pay(&self) -> Option<ProblemCode> {
        code(self.pays_with("ctoken_keep", EMAIL))
    }

    /// February was paid once, and nothing is open at Stripe.
    fn is_paid_once(&self) {
        assert_eq!(self.checks().order.state, OrderState::Paid);
        assert_eq!(self.checks().payment_box, None);
        let stripe = &self.shop.till.stripe;
        assert_eq!((stripe.paid(), stripe.open(), stripe.refunded()), (2, 0, 0));
        assert_eq!(
            (self.shop.member().owed, self.shop.taken()),
            (vec![], 22_000)
        );
    }

    fn is_still_owed(&self) {
        assert_eq!(self.shop.owes().order_id, self.order);
        assert_eq!(self.checks().payment_box, None);
        assert_eq!(self.shop.till.stripe.paid(), 1);
    }
}

#[test]
fn a_bill_is_paid_in_the_box_of_a_website() {
    let frame = on_the_website();
    let shown = frame.shows();
    assert_eq!(
        shown.now,
        BoxNow::Ready,
        "not what the saved card met before"
    );
    assert_eq!(shown.page, "https://www.example.com");
    assert!(shown.is_bill && shown.keeps_card);
    let later = shown.repeats.unwrap();
    assert_eq!(
        (later.price, later.next_on),
        (shown.by_card, "2027-03-05".parse().unwrap())
    );
    assert_eq!(
        wrong(frame.pays_with("ctoken_keep", None))[0].0,
        "with.email"
    );
    assert_eq!(frame.tries_new("ctoken_keep"), BoxNow::Paid);
    frame.is_paid_once();
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
    // The next month goes to the card that was typed.
    frame.shop.waits(minutes(1));
    assert_eq!(frame.shop.cards().len(), 2);
    assert_eq!(
        code(opens(&frame.shop, &frame.order)),
        Some(ProblemCode::NotOpen)
    );
}

#[test]
fn an_open_box_stays_as_it_is_and_one_that_was_left_opens_anew() {
    let mut frame = on_the_website();
    let first = frame.at_box.clone();
    frame.shop.waits(minutes(5));
    frame.opens_again();
    assert_eq!(first.ticket.reveal(), frame.at_box.ticket.reveal());
    frame.leaves();
    assert_eq!(frame.now(), BoxNow::Over);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
    frame.is_still_owed();
    frame.opens_again();
    let second = std::mem::replace(&mut frame.at_box, first);
    // An old ticket opens nothing, not even to look.
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::NeedsSignIn));
    assert_eq!(code(frame.looks()), Some(ProblemCode::NeedsSignIn));
    frame.at_box = second;
    assert_eq!(frame.tries_new("ctoken_keep"), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn after_five_cards_the_box_is_over_and_the_bill_is_not() {
    let mut frame = on_the_website();
    for _ in 0..4 {
        assert_eq!(frame.tries_new("ctoken_empty"), REFUSED);
    }
    assert_eq!(frame.tries_new("ctoken_empty"), NO_MORE);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
    frame.is_still_owed();
    frame.opens_again();
    assert_eq!(frame.now(), BoxNow::Ready);
    assert_eq!(frame.tries_new("ctoken_empty"), REFUSED);
    assert_eq!(frame.tries_new("ctoken_keep"), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn opening_a_bill_again_gives_nobody_more_cards_to_try() {
    let mut frame = on_the_website();
    for _ in 0..2 {
        for _ in 0..5 {
            frame.tries_new("ctoken_stolen");
        }
        frame.opens_again();
    }
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::TooManyRequests));
}

#[test]
fn a_bill_is_still_owed_when_the_time_of_the_box_is_over() {
    let mut frame = on_the_website();
    frame.shop.waits(minutes(31));
    assert_eq!(frame.now(), BoxNow::Over);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::NeedsSignIn));
    frame.is_still_owed();
    frame.opens_again();
    assert_eq!(frame.tries_new("ctoken_keep"), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn the_form_on_our_own_page_makes_way_for_the_box() {
    let shop = owing();
    let order = shop.owes().order_id;
    assert!(shop.pays(&order).is_ok());
    shop.till.works();
    let begun: Checkout = read(opens(&shop, &order));
    let frame = Frame {
        at_box: at_box(&begun),
        order,
        shop,
    };
    // Until the form can take nothing any more, nor can the box.
    assert_eq!(frame.now(), BoxNow::Working);
    assert_eq!(frame.goes_on(), BoxNow::Working);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
    assert_eq!(frame.shop.form(&frame.order).client_secret, None);
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Ready);
    assert!(!frame.shop.till.stripe.fills_in("pi_002", GOOD_CARD));
    assert_eq!(frame.tries_new("ctoken_keep"), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn a_form_that_was_just_filled_in_pays_and_the_box_says_so() {
    let shop = owing();
    let order = shop.owes().order_id;
    assert!(shop.pays(&order).is_ok());
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_002", GOOD_CARD));
    let begun: Checkout = read(opens(&shop, &order));
    let frame = Frame {
        at_box: at_box(&begun),
        order,
        shop,
    };
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn our_own_page_takes_the_bill_back_from_the_box() {
    let frame = on_the_website();
    assert!(frame.shop.pays(&frame.order).is_ok());
    frame.shop.till.works();
    // The secret of the form is for our own page, and no script of the website gets it.
    assert_eq!(
        (frame.now(), frame.goes_on()),
        (BoxNow::Working, BoxNow::Working)
    );
    assert!(frame.shop.form(&frame.order).client_secret.is_some());
    assert!(frame.cannot_pay().is_some());
    assert!(frame.shop.till.stripe.fills_in("pi_002", GOOD_CARD));
    frame.checks();
    frame.is_paid_once();
}

#[test]
fn our_own_page_waits_until_a_card_in_the_box_can_take_nothing() {
    let frame = on_the_website();
    let refused = || code(frame.shop.pays(&frame.order));
    assert!(frame.pays_with("ctoken_careful", EMAIL).is_ok());
    assert_eq!(refused(), Some(ProblemCode::WrongMoment));
    frame.shop.till.works();
    assert!(matches!(frame.now(), BoxNow::BankCheck { .. }));
    // Our page has no form for this payment.
    assert_eq!(frame.shop.form(&frame.order).client_secret, None);
    assert_eq!(refused(), Some(ProblemCode::WrongMoment));
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Over);
    assert!(frame.shop.pays(&frame.order).is_ok());
    frame.shop.till.works();
    assert!(frame.shop.till.stripe.fills_in("pi_003", GOOD_CARD));
    frame.checks();
    frame.is_paid_once();
}

#[test]
fn a_second_box_waits_for_the_card_in_the_first() {
    let mut frame = on_the_website();
    assert!(frame.pays_with("ctoken_careful", EMAIL).is_ok());
    frame.shop.till.works();
    let first = frame.at_box.clone();
    frame.opens_again();
    assert_eq!(first.ticket.reveal(), frame.at_box.ticket.reveal());
    frame.leaves();
    let too_soon = opens(&frame.shop, &frame.order);
    assert_eq!(code(too_soon), Some(ProblemCode::WrongMoment));
    frame.shop.till.works();
    frame.opens_again();
    assert_eq!(frame.tries_new("ctoken_keep"), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn a_box_that_was_left_does_not_stop_the_next_try_of_the_saved_card() {
    let frame = on_the_website();
    frame.leaves();
    frame.shop.on("2027-02-06");
    frame.is_paid_once();
}

#[test]
fn the_saved_card_and_the_box_never_pay_both() {
    let frame = shortly_before_ten();
    assert_eq!(frame.tries_new("ctoken_empty"), REFUSED);
    // The daily work begins to charge the card that is kept.
    let clock = &frame.shop.till.clock;
    clock.pass(minutes(10));
    frame.shop.jobs();
    assert_eq!(frame.now(), BoxNow::Working);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
    let again = opens(&frame.shop, &frame.order);
    assert_eq!(code(again), Some(ProblemCode::WrongMoment));
    frame.shop.till.works();
    assert_eq!(frame.now(), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn a_code_lets_the_saved_card_pay_the_bill() {
    let mut frame = on_the_website();
    assert!(frame.shows().has_saved_card);
    let card = frame.opens();
    let (subject, text) = frame.mail();
    assert!(subject.contains("$100.00"), "{subject}");
    assert!(text.contains("After that"), "{text}");
    assert_eq!(frame.tries_saved(&card), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn what_a_code_opened_is_over_when_the_box_opens_anew() {
    let mut frame = on_the_website();
    let card = frame.opens();
    assert!(frame.asks_for_a_code().is_ok());
    let typed = frame.code();
    let secret = frame.at_box.opened.clone();
    frame.leaves();
    frame.opens_again();
    assert_eq!(code(frame.types(&typed)), Some(ProblemCode::CodeOver));
    frame.at_box.opened = secret;
    assert_eq!(code(frame.pays_saved(&card)), Some(ProblemCode::CodeOver));
    assert_eq!(frame.paid(), 1);
}

#[test]
fn a_lost_answer_pays_a_bill_once() {
    for mishap in [Mishap::LoseRequest, Mishap::LoseAnswer] {
        for number in 0..6 {
            let frame = on_the_website();
            let mut mishaps = vec![Mishap::None; number];
            mishaps.push(mishap);
            frame.shop.till.stripe.meets(&mishaps);
            assert!(frame.pays_with("ctoken_keep", EMAIL).is_ok());
            frame.shop.till.works();
            frame.shop.waits(minutes(5));
            assert_eq!(frame.now(), BoxNow::Paid, "{mishap:?} {number}");
            frame.is_paid_once();
        }
    }
}

#[test]
fn a_bill_that_a_person_has_to_look_at_is_not_paid_in_the_box() {
    let frame = on_the_website();
    let studio = &frame.shop.till.office.studio;
    studio.script(
        "UPDATE memberships SET billing_hold = 'staff';
         UPDATE billing_periods SET next_try_at = NULL, state = 'due' WHERE number = 2;",
    );
    assert_eq!(frame.now(), BoxNow::Over);
    assert_eq!(frame.checks().payment_box, None);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
    frame.leaves();
    let again = opens(&frame.shop, &frame.order);
    assert_eq!(code(again), Some(ProblemCode::WrongMoment));
}

/// So a restore leaves a bill that was paid after the copy was made, if its payment was under way.
#[test]
fn a_bill_of_a_period_that_is_paid_is_not_paid_once_more() {
    let frame = on_the_website();
    let studio = &frame.shop.till.office.studio;
    studio
        .script("UPDATE billing_periods SET next_try_at = NULL, state = 'paid' WHERE number = 2;");
    assert_eq!(frame.now(), BoxNow::Over);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
    let again = opens(&frame.shop, &frame.order);
    assert_eq!(code(again), Some(ProblemCode::NotOpen));
}

#[test]
fn whoever_is_kept_out_pays_nothing_in_a_box_that_is_open() {
    let frame = on_the_website();
    frame.shop.till.office.studio.script(
        "INSERT INTO sign_in_blocks (person_id, reason, blocked_by, blocked_at)
         VALUES ('per_00000000020000000000000000', 'No longer', 'per_00000000010000000000000000', 0)",
    );
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
}

#[test]
fn a_bill_that_was_let_go_is_not_paid_in_a_box_that_is_open() {
    let frame = on_the_website();
    let waive = openmind_contract::memberships::WaivePeriod {
        order_id: frame.order.clone(),
    };
    assert!(frame.shop.till.act(ANA, &waive).is_ok());
    assert_eq!(frame.now(), BoxNow::Over);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
}

#[test]
fn stripe_can_be_away_and_the_bill_stays_owed() {
    let frame = on_the_website();
    assert!(frame.pays_with("ctoken_keep", EMAIL).is_ok());
    frame.shop.till.stripe.meets(&lost_from(0));
    frame.shop.waits(minutes(40));
    frame.shop.till.stripe.meets(&[]);
    frame.shop.waits(minutes(60));
    let last = frame.checks().payment.unwrap();
    assert_eq!(last.failure, Some(PaymentFailure::NotTaken));
    frame.is_still_owed();
}

#[test]
fn a_bill_is_open_on_one_page_at_a_time() {
    let mut frame = on_the_website();
    let other = "https://book.example.com";
    frame.shop.till.office.studio.script(
        r#"UPDATE sites SET origins_json = '["https://www.example.com","https://book.example.com"]'"#,
    );
    let (actor, mut page) = on_website(BO);
    let site = page.site.as_mut().unwrap();
    site.origins.push(other.parse().unwrap());
    page.origin = other.to_owned();
    let order_id = frame.order.clone();
    let pay = PayMyBill { order_id };
    assert!(frame.pays_with("ctoken_careful", EMAIL).is_ok());
    frame.shop.till.works();
    let too_soon = on_page(&frame.shop, (&actor, &page), &pay);
    assert_eq!(code(too_soon), Some(ProblemCode::WrongMoment));
    frame.shop.till.stripe.bank_checks("pi_002", false);
    frame.goes_on();
    frame.shop.till.works();
    assert_eq!(frame.now(), REFUSED);
    let begun: Checkout = read(on_page(&frame.shop, (&actor, &page), &pay));
    assert_eq!(code(frame.looks()), Some(ProblemCode::NeedsSignIn));
    frame.at_box = at_box(&begun);
    assert_eq!(frame.shows().page, other);
    assert_eq!(frame.tries_new("ctoken_keep"), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn a_program_without_a_page_is_sent_to_our_own() {
    let shop = owing();
    let order_id = shop.owes().order_id;
    let (actor, _) = on_website(BO);
    let studio = &shop.till.office.studio;
    let input = serde_json::to_string(&PayMyBill { order_id }).unwrap();
    let sent = Sent {
        input: Input::Json(&input),
        idempotency_key: Some("press-of-a-button-1"),
    };
    let refused = execute::<PayMyBill>(&studio.store, &studio.ask(&actor), sent);
    assert_eq!(code(refused), Some(ProblemCode::OnOurPagesOnly));
}

#[test]
fn what_the_saved_card_meets_opens_no_box_again() {
    let frame = shortly_before_ten();
    for _ in 0..4 {
        assert_eq!(frame.tries_new("ctoken_empty"), REFUSED);
    }
    assert_eq!(frame.tries_new("ctoken_empty"), NO_MORE);
    let studio = &frame.shop.till.office.studio;
    let tries = || studio.count("SELECT count(*) AS n FROM payments");
    let before = tries();
    frame.shop.till.stripe.turns(EMPTY_CARD);
    frame.shop.till.clock.pass(minutes(10));
    frame.shop.jobs();
    frame.shop.waits(minutes(15));
    assert_eq!(tries(), before + 1, "the saved card was asked");
    assert_eq!(frame.now(), BoxNow::Over);
    assert_eq!(frame.checks().payment_box, None);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
}

#[test]
fn a_bank_that_waits_in_a_box_that_is_over_does_not_block_the_bill() {
    let mut frame = on_the_website();
    frame.shop.waits(minutes(28));
    let asked = frame.tries_new("ctoken_careful");
    assert!(matches!(asked, BoxNow::BankCheck { .. }), "{asked:?}");
    frame.shop.waits(minutes(5));
    assert_eq!(frame.checks().payment_box, None);
    let first = opens(&frame.shop, &frame.order);
    assert_eq!(code(first), Some(ProblemCode::WrongMoment));
    frame.shop.till.works();
    assert_eq!(frame.shop.till.stripe.open(), 0);
    frame.opens_again();
    assert_eq!(frame.tries_new("ctoken_keep"), BoxNow::Paid);
    frame.is_paid_once();
}

#[test]
fn cash_at_the_desk_closes_the_box() {
    let frame = on_the_website();
    assert_eq!(frame.tries_new("ctoken_empty"), REFUSED);
    let cash = PaySale {
        order_id: frame.order.clone(),
        payments: vec![DeskPayment {
            with: DeskTender::Cash,
            amount: frame.shows().by_card,
        }],
    };
    assert!(frame.shop.till.act(ANA, &cash).is_ok());
    assert_eq!(frame.now(), BoxNow::Paid);
    assert_eq!(frame.checks().payment_box, None);
    assert_eq!(frame.cannot_pay(), Some(ProblemCode::WrongMoment));
}
