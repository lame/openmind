//! A saved card in the payment box, which a code by email opens for one order.

use openmind_contract::checkout::{Checkout, LeaveCheckout};
use openmind_contract::memberships::{ListMyMemberships, Memberships};
use openmind_contract::payment_box::{
    BoxAnswer, BoxNow, CardCodeSent, OpenSavedCards, PayInBox, PayWith, SavedCardsOpened,
    StartSavedCard,
};
use openmind_contract::products::CreateProduct;
use openmind_contract::saved_cards::RemoveMyCard;
use openmind_contract::sign_in::Token;
use openmind_core::id::PaymentMethod;
use openmind_core::money::Cents;
use openmind_testkit::stripe::Mishap;

use super::super::gift_cards::gift_card;
use super::super::products::on_sale;
use super::boxed::{Frame, REFUSED, at_box, on_site};
use super::buying::{membership, minutes};
use super::saved::club;
use super::*;
use openmind_core::product::Lasts;

/// Bo keeps a card since they joined, and buys something on the website.
pub fn open(product: &CreateProduct) -> Frame {
    with(product, None)
}

fn with(product: &CreateProduct, amount: Option<Cents>) -> Frame {
    let mut shop = club();
    shop.till.office.lists_the_website();
    shop.pack = shop.till.office.sells(product);
    let mut wanted = shop.wants();
    wanted.lines[0].amount = amount;
    Frame::of(shop, &wanted)
}

impl Frame {
    pub fn asks_for_a_code(&self) -> Outcome {
        let sent = self.sends(&StartSavedCard {});
        self.shop.till.works();
        sent
    }

    /// The last email, without what stands between the digits.
    pub fn mail(&self) -> (String, String) {
        let sent = self.shop.till.mail.sent.borrow();
        let last = sent.last().unwrap();
        (last.subject.clone(), last.text.clone())
    }

    pub fn code(&self) -> String {
        self.mail().0.chars().take(9).collect()
    }

    pub fn types(&self, code: &str) -> Outcome {
        self.sends(&OpenSavedCards {
            code: Token(Secret::new(code.to_owned())),
        })
    }

    /// All the way to the cards.
    pub fn opens(&mut self) -> Id<PaymentMethod> {
        let sent: CardCodeSent = read(self.asks_for_a_code());
        assert_eq!(sent.minutes, 10);
        let opened: SavedCardsOpened = read(self.types(&self.code()));
        self.at_box.opened = Some(opened.secret.0);
        opened.cards.into_iter().next().unwrap().card_id
    }

    pub fn pays_saved(&self, card: &Id<PaymentMethod>) -> Outcome {
        let card_id = card.clone();
        self.sends(&PayInBox {
            with: PayWith::SavedCard { card_id },
            robot_answer: None,
        })
    }

    pub fn tries_saved(&self, card: &Id<PaymentMethod>) -> BoxNow {
        let answer: BoxAnswer = read(self.pays_saved(card));
        assert_eq!(answer.now, BoxNow::Working);
        self.shop.till.works();
        self.now()
    }

    pub fn paid(&self) -> usize {
        self.shop.till.stripe.paid()
    }
}

#[test]
fn a_code_lets_a_saved_card_pay_one_order() {
    let mut frame = open(&on_sale(10_000));
    let before = (frame.paid(), frame.shop.cards().len());
    assert!(frame.shows().has_saved_card);
    let card = frame.opens();
    let (subject, text) = frame.mail();
    assert!(subject.contains("$100.00"), "{subject}");
    assert!(text.contains("at www.example.com"), "{text}");
    assert!(!text.contains("After that"), "{text}");
    assert_eq!(frame.tries_saved(&card), BoxNow::Paid);
    assert_eq!(frame.paid(), before.0 + 1);
    frame.shop.waits(minutes(1));
    assert_eq!(frame.shop.cards().len(), before.1);
    // The code is used up.
    assert_eq!(
        code(frame.types(&frame.code())),
        Some(ProblemCode::WrongMoment)
    );
}

#[test]
fn without_the_code_nothing_opens() {
    let mut frame = open(&on_sale(10_000));
    let card = frame.shop.cards().remove(0).card_id;
    let paid = frame.paid();
    assert_eq!(code(frame.pays_saved(&card)), Some(ProblemCode::CodeOver));
    assert_eq!(code(frame.types("1234 5678")), Some(ProblemCode::CodeOver));
    assert!(frame.asks_for_a_code().is_ok());
    let right = frame.code();
    for _ in 0..5 {
        assert_eq!(code(frame.types("0000 0000")), Some(ProblemCode::WrongCode));
    }
    assert_eq!(code(frame.types(&right)), Some(ProblemCode::CodeOver));
    frame.at_box.opened = Some(Secret::new("a guess".to_owned()));
    assert_eq!(code(frame.pays_saved(&card)), Some(ProblemCode::CodeOver));
    assert_eq!(frame.paid(), paid);
}

#[test]
fn a_new_code_ends_the_one_before() {
    let mut frame = open(&on_sale(10_000));
    let card = frame.opens();
    assert!(frame.asks_for_a_code().is_ok());
    assert_eq!(code(frame.pays_saved(&card)), Some(ProblemCode::CodeOver));
    let second = frame.code();
    assert!(frame.asks_for_a_code().is_ok());
    assert_eq!(code(frame.types(&second)), Some(ProblemCode::WrongCode));
    // Three for an order are enough.
    let fourth = frame.asks_for_a_code();
    assert_eq!(code(fourth), Some(ProblemCode::TooManyRequests));
    // A code is good for ten minutes.
    frame.shop.till.clock.pass(minutes(10));
    assert_eq!(
        code(frame.types(&frame.code())),
        Some(ProblemCode::CodeOver)
    );
}

#[test]
fn what_opened_one_order_opens_no_other() {
    let mut frame = open(&on_sale(10_000));
    let card = frame.opens();
    let right = frame.code();
    let opened = frame.at_box.opened.clone();
    let begun: Checkout = read(on_site(&frame.shop, &frame.shop.wants()));
    frame.at_box = at_box(&begun);
    frame.at_box.opened = opened;
    assert_eq!(code(frame.pays_saved(&card)), Some(ProblemCode::CodeOver));
    assert_eq!(code(frame.types(&right)), Some(ProblemCode::CodeOver));
}

#[test]
fn nobody_pays_with_the_card_of_someone_else_or_of_another_merchant() {
    let mut frame = open(&on_sale(10_000));
    let card = frame.opens();
    let paid = frame.paid();
    let studio = &frame.shop.till.office.studio;
    studio.script(
        "INSERT INTO payment_customers (person_id, merchant_id, provider_customer)
           SELECT 'per_00000000010000000000000000', merchant_id, 'cus_ana' FROM payment_customers;
         UPDATE payment_methods SET person_id = 'per_00000000010000000000000000';",
    );
    assert_eq!(code(frame.pays_saved(&card)), Some(ProblemCode::NotFound));
    assert_eq!(frame.paid(), paid);
}

#[test]
fn a_card_that_is_removed_before_it_is_asked_pays_nothing() {
    let mut frame = open(&on_sale(10_000));
    let card_id = frame.opens();
    let paid = frame.paid();
    assert!(frame.pays_saved(&card_id).is_ok());
    let gone = RemoveMyCard { card_id };
    assert!(frame.shop.till.act(BO, &gone).is_ok());
    frame.shop.waits(minutes(5));
    assert_eq!(frame.paid(), paid);
    assert_eq!(frame.now(), REFUSED);
}

#[test]
fn who_left_or_came_too_late_opens_and_pays_nothing() {
    let mut frame = open(&on_sale(10_000));
    let card = frame.opens();
    assert!(frame.asks_for_a_code().is_ok());
    let right = frame.code();
    let paid = frame.paid();
    let order_id = frame.order.clone();
    assert!(on_site(&frame.shop, &LeaveCheckout { order_id }).is_ok());
    assert!(frame.types(&right).is_err());
    assert!(frame.pays_saved(&card).is_err());
    let mut late = open(&on_sale(10_000));
    let card = late.opens();
    late.shop.till.clock.pass(minutes(31));
    assert!(late.pays_saved(&card).is_err());
    late.shop.waits(minutes(5));
    assert_eq!((frame.paid(), late.paid()), (paid, paid));
}

#[test]
fn a_code_is_not_good_for_longer_than_the_order() {
    let frame = open(&on_sale(10_000));
    frame.shop.till.clock.pass(minutes(26));
    let sent: CardCodeSent = read(frame.asks_for_a_code());
    assert_eq!(sent.minutes, 4);
    assert!(frame.mail().1.contains("work for 4 minutes"));
}

#[test]
fn ten_codes_a_day_are_enough_for_a_person() {
    let mut frame = open(&on_sale(10_000));
    for _ in 0..3 {
        for _ in 0..3 {
            assert!(frame.asks_for_a_code().is_ok());
        }
        let begun: Checkout = read(on_site(&frame.shop, &frame.shop.wants()));
        frame.at_box = at_box(&begun);
        frame.shop.till.clock.pass(minutes(20));
    }
    let begun: Checkout = read(on_site(&frame.shop, &frame.shop.wants()));
    frame.at_box = at_box(&begun);
    assert!(frame.asks_for_a_code().is_ok());
    let more = code(frame.asks_for_a_code());
    assert_eq!(more, Some(ProblemCode::TooManyRequests));
}

#[test]
fn the_email_names_all_that_is_taken_now_and_later() {
    let mut frame = open(&membership());
    frame.shop.till.office.studio.script(
        "INSERT INTO tax_rates (tax_rate_id, merchant_id, name, rate_millionths, from_on)
           VALUES ('tax_00000000010000000000000000', 'mer_00000000010000000000000000', 'Tax', 100000,
             '2020-01-01');
         UPDATE products SET tax_rate_id = 'tax_00000000010000000000000000';",
    );
    let begun: Checkout = read(on_site(&frame.shop, &frame.shop.wants()));
    frame.at_box = at_box(&begun);
    let shown = frame.shows();
    // With the fee for signing up, once.
    assert_eq!(shown.by_card.get(), 13_200);
    assert_eq!(shown.repeats.unwrap().price.get(), 11_000);
    assert!(frame.asks_for_a_code().is_ok());
    let (subject, text) = frame.mail();
    assert!(subject.contains("$132.00"), "{subject}");
    assert!(text.contains("After that, $110.00 is taken"), "{text}");
    assert!(text.contains("also a bill that is still open"), "{text}");
}

#[test]
fn a_code_takes_no_more_than_the_email_named() {
    let owed = |frame: &Frame| {
        let all: Memberships = read(frame.shop.till.asks::<ListMyMemberships>(BO, ""));
        all.items
            .into_iter()
            .flat_map(|one| one.owed)
            .collect::<Vec<_>>()
    };
    let mut frame = open(&membership());
    frame.shop.till.stripe.turns("pm_empty");
    frame.shop.on("2027-02-05");
    // Another card is in use by now, and is as empty.
    frame.shop.saves_another();
    frame.shop.checks_cards();
    frame.shop.waits(minutes(1));
    let before = owed(&frame);
    assert_eq!(before.len(), 1);
    frame.shop.till.stripe.turns("pm_good");
    let begun: Checkout = read(on_site(&frame.shop, &frame.shop.wants()));
    frame.at_box = at_box(&begun);
    frame.opens();
    let paid = frame.paid();
    let mut cards = frame.shop.cards().into_iter();
    let card = cards.find(|one| !one.is_in_use).unwrap().card_id;
    assert_eq!(frame.tries_saved(&card), BoxNow::Paid);
    frame.shop.waits(minutes(1));
    assert_eq!(frame.paid(), paid + 1);
    assert_eq!(owed(&frame), before);
}

#[test]
fn a_gift_card_is_never_paid_with_a_saved_card() {
    let frame = with(&gift_card(Lasts::Forever), Some(Cents::new(5_000).unwrap()));
    assert!(!frame.shows().has_saved_card);
    assert_eq!(code(frame.asks_for_a_code()), Some(ProblemCode::NotFound));
}

#[test]
fn whoever_keeps_no_card_gets_no_email() {
    let frame = Frame::open();
    assert!(!frame.shows().has_saved_card);
    assert_eq!(code(frame.asks_for_a_code()), Some(ProblemCode::NotFound));
    assert!(frame.shop.till.mail.sent.borrow().is_empty());
}

#[test]
fn a_membership_says_what_is_taken_again_and_uses_this_card() {
    let mut frame = open(&membership());
    let shown = frame.shows();
    let repeats = shown.repeats.unwrap();
    assert_eq!(repeats.price.get(), 10_000);
    let card = frame.opens();
    let (_, text) = frame.mail();
    assert!(
        text.contains("After that, $100.00 is taken every month, from Friday, February 5"),
        "{text}"
    );
    // Another card is in use by now.
    frame.shop.saves_another();
    frame.shop.checks_cards();
    let in_use = |frame: &Frame| {
        let cards = frame.shop.cards().into_iter();
        cards
            .filter(|one| one.is_in_use)
            .map(|one| one.card_id)
            .collect::<Vec<_>>()
    };
    assert!(!in_use(&frame).contains(&card));
    assert_eq!(frame.tries_saved(&card), BoxNow::Paid);
    assert_eq!(in_use(&frame), [card]);
}

#[test]
fn the_banks_check_of_a_saved_card_opens_only_for_the_box_with_the_code() {
    let mut frame = open(&on_sale(10_000));
    let card = frame.opens();
    frame.shop.till.stripe.turns("pm_careful");
    let BoxNow::BankCheck { client_secret } = frame.tries_saved(&card) else {
        panic!("{:?}", frame.now());
    };
    assert!(client_secret.is_some());
    // A browser with the secret and the number of the card gets nothing done.
    assert_eq!(frame.shop.till.stripe.open(), 1);
    assert!(!frame.shop.till.stripe.fills_in("pi_001", "pm_000"));
    let opened = frame.at_box.opened.take();
    let hidden = BoxNow::BankCheck {
        client_secret: None,
    };
    assert_eq!((frame.now(), frame.goes_on()), (hidden.clone(), hidden));
    // A box that was loaded again asks for another code.
    assert!(frame.asks_for_a_code().is_ok());
    frame.at_box.opened = opened;
    assert_eq!(
        frame.now(),
        BoxNow::BankCheck {
            client_secret: None
        }
    );
    let again: SavedCardsOpened = read(frame.types(&frame.code()));
    frame.at_box.opened = Some(again.secret.0);
    assert!(matches!(
        frame.now(),
        BoxNow::BankCheck {
            client_secret: Some(_)
        }
    ));
}

#[test]
fn a_card_that_is_removed_during_the_banks_check_leaves_nothing_open() {
    let mut frame = open(&on_sale(10_000));
    let card_id = frame.opens();
    let paid = frame.paid();
    frame.shop.till.stripe.turns("pm_careful");
    let asked = frame.tries_saved(&card_id);
    assert!(matches!(asked, BoxNow::BankCheck { .. }), "{asked:?}");
    let gone = RemoveMyCard { card_id };
    assert!(frame.shop.till.act(BO, &gone).is_ok());
    frame.shop.till.stripe.bank_checks("pi_001", true);
    frame.shop.waits(minutes(5));
    assert_eq!((frame.paid(), frame.shop.till.stripe.open()), (paid, 0));
    assert_eq!(frame.now(), REFUSED);
}

#[test]
fn a_refused_saved_card_needs_no_new_code() {
    let mut frame = open(&on_sale(10_000));
    let card = frame.opens();
    frame.shop.till.stripe.turns("pm_empty");
    assert_eq!(frame.tries_saved(&card), REFUSED);
    frame.shop.till.stripe.turns("pm_good");
    assert_eq!(frame.tries_saved(&card), BoxNow::Paid);
}

#[test]
fn a_lost_answer_takes_a_saved_card_once() {
    for mishap in [Mishap::LoseRequest, Mishap::LoseAnswer] {
        for number in 0..4 {
            let mut frame = open(&on_sale(10_000));
            let paid = frame.paid();
            let card = frame.opens();
            let mut mishaps = vec![Mishap::None; number];
            mishaps.push(mishap);
            frame.shop.till.stripe.meets(&mishaps);
            frame.tries_saved(&card);
            frame.shop.waits(minutes(1));
            assert_eq!(frame.now(), BoxNow::Paid, "{mishap:?} {number}");
            assert_eq!(frame.paid(), paid + 1);
        }
    }
}
