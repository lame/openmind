//! A saved card in the payment box, which a code by email opens for one order.

use openmind_contract::checkout::Checkout;
use openmind_contract::payment_box::{
    BoxAnswer, BoxNow, CardCodeSent, OpenSavedCards, PayInBox, PayWith, SavedCardsOpened,
    StartSavedCard,
};
use openmind_contract::products::CreateProduct;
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
fn open(product: &CreateProduct) -> Frame {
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
    fn asks_for_a_code(&self) -> Outcome {
        let sent = self.sends(&StartSavedCard {});
        self.shop.till.works();
        sent
    }

    /// The last email, without what stands between the digits.
    fn mail(&self) -> (String, String) {
        let sent = self.shop.till.mail.sent.borrow();
        let last = sent.last().unwrap();
        (last.subject.clone(), last.text.clone())
    }

    fn code(&self) -> String {
        self.mail().0.chars().take(9).collect()
    }

    fn types(&self, code: &str) -> Outcome {
        self.sends(&OpenSavedCards {
            code: Token(Secret::new(code.to_owned())),
        })
    }

    /// All the way to the cards.
    fn opens(&mut self) -> Id<PaymentMethod> {
        let sent: CardCodeSent = read(self.asks_for_a_code());
        assert_eq!(sent.minutes, 10);
        let opened: SavedCardsOpened = read(self.types(&self.code()));
        self.at_box.opened = Some(opened.secret.0);
        opened.cards.into_iter().next().unwrap().card_id
    }

    fn pays_saved(&self, card: &Id<PaymentMethod>) -> Outcome {
        let card_id = card.clone();
        self.sends(&PayInBox {
            with: PayWith::SavedCard { card_id },
        })
    }

    fn tries_saved(&self, card: &Id<PaymentMethod>) -> BoxNow {
        let answer: BoxAnswer = read(self.pays_saved(card));
        assert_eq!(answer.now, BoxNow::Working);
        self.shop.till.works();
        self.now()
    }

    fn paid(&self) -> usize {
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
        Some(ProblemCode::CodeOver)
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
fn nobody_pays_with_the_card_of_someone_else() {
    let mut frame = open(&on_sale(10_000));
    frame.opens();
    let other = id(7);
    assert_eq!(code(frame.pays_saved(&other)), Some(ProblemCode::NotFound));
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
