//! Cards that are held to a reader on the counter.

use std::rc::Rc;

use openmind_contract::card_readers::{
    AtReader, CardReaders, CheckReader, DeskReaders, GetCardReaders, ListDeskReaders, NoReaders,
    PayAtReader, PlaceCardReader, ReaderPlace, RemoveCardReader, StopReader,
};
use openmind_contract::sales::{
    DeskPayment, DeskTender, DropSale, OrderInfo, PaySale, RefundOrder, Refunded, StartSale,
};
use openmind_core::id::{CardReader, Order};
use openmind_core::order::{BackTo, OrderState};
use openmind_core::payment::{PaymentFailure, PaymentState, RefundState};
use openmind_testkit::stripe::{EMPTY_CARD, GOOD_CARD, STOLEN_CARD};

use super::super::office::CY;
use super::super::products::cents;
use super::super::sales::back;
use super::buying::{Shop, minutes};
use super::*;

/// The reader on the counter, as Stripe calls it.
const HERE: &str = "tmr_000";

struct Counter {
    shop: Shop,
    reader: Id<CardReader>,
}

type Try = (OrderState, PaymentState, Option<PaymentFailure>);

const PAID: Try = (OrderState::Paid, PaymentState::Succeeded, None);

fn waits(state: PaymentState, failure: Option<PaymentFailure>) -> Try {
    (OrderState::AwaitingPayment, state, failure)
}

fn stands(at: &AtReader) -> Try {
    let payment = at.payment.as_ref().unwrap();
    (at.order.state, payment.state, payment.failure)
}

fn place(known_as: &str) -> PlaceCardReader {
    PlaceCardReader {
        merchant_id: id(1),
        known_as: known_as.to_owned(),
        studio_id: id(1),
    }
}

impl Counter {
    fn open() -> Self {
        let shop = Shop::open(&[]);
        shop.till.stripe.sets_up_reader("Front desk");
        let placed: ReaderPlace = read(shop.till.act(ANA, &place(HERE)));
        Self {
            shop,
            reader: placed.reader_id,
        }
    }

    fn till(&self) -> &Till {
        &self.shop.till
    }

    fn sale(&self) -> OrderInfo {
        let sale = StartSale {
            studio_id: id(1),
            buyer_id: Some(id(BO)),
            lines: self.shop.wants().lines,
            discount: None,
            tip: cents(0),
        };
        read(self.till().act(ANA, &sale))
    }

    fn sends(&self, order_id: &Id<Order>) -> Outcome {
        let wanted = PayAtReader {
            order_id: order_id.clone(),
            reader_id: self.reader.clone(),
        };
        self.till().act(ANA, &wanted)
    }

    /// A sale whose card the reader asks for.
    fn asks(&self) -> Id<Order> {
        let order = self.sale().order_id;
        self.sends(&order).unwrap();
        self.till().works();
        assert_eq!(
            stands(&self.checks(&order)),
            waits(PaymentState::NeedsClient, None)
        );
        assert!(self.till().stripe.on_reader(HERE).is_some());
        order
    }

    fn checks(&self, order_id: &Id<Order>) -> AtReader {
        let order_id = order_id.clone();
        read(self.till().act(ANA, &CheckReader { order_id }))
    }

    fn stops(&self, order_id: &Id<Order>) -> Outcome {
        let order_id = order_id.clone();
        self.till().act(ANA, &StopReader { order_id })
    }

    fn pays_cash(&self, order_id: &Id<Order>) -> Outcome {
        let cash = PaySale {
            order_id: order_id.clone(),
            payments: vec![DeskPayment {
                with: DeskTender::Cash,
                amount: cents(10_000),
            }],
        };
        self.till().act(ANA, &cash)
    }

    fn holds(&self, account: &str) -> i64 {
        self.till().office.studio.holds(account)
    }
}

#[test]
fn a_card_held_to_the_reader_pays_the_sale_once() {
    let counter = Counter::open();
    let order = counter.asks();
    assert_eq!(counter.shop.passes(), 0);
    assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
    let paid = counter.checks(&order);
    assert_eq!(stands(&paid), PAID);
    assert_eq!(paid.payment.unwrap().reader_name, "Front desk");
    counter.shop.waits(minutes(5));
    assert_eq!(stands(&counter.checks(&order)), PAID);
    assert_eq!(counter.shop.passes(), 1);
    assert_eq!(counter.till().stripe.paid(), 1);
    assert_eq!(counter.holds("receivable"), 0);
    counter.till().office.books_agree();
}

#[test]
fn it_is_paid_though_nobody_looks_any_more() {
    let counter = Counter::open();
    counter.asks();
    assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
    counter.shop.waits(minutes(5));
    assert_eq!(counter.shop.passes(), 1);
}

#[test]
fn a_lost_answer_asks_no_second_card() {
    for lost in 0..6 {
        for mishap in [Mishap::LoseRequest, Mishap::LoseAnswer] {
            let counter = Counter::open();
            let order = counter.sale().order_id;
            counter.sends(&order).unwrap();
            // The client of Stripe tries again by itself, so all of its tries are lost.
            let mut mishaps = vec![Mishap::None; lost];
            mishaps.extend([mishap; 3]);
            counter.till().stripe.meets(&mishaps);
            counter.shop.waits(minutes(1));
            assert!(
                counter.till().stripe.taps(HERE, GOOD_CARD),
                "{mishap:?} at {lost}"
            );
            counter.shop.waits(minutes(5));
            assert_eq!(stands(&counter.checks(&order)), PAID);
            assert_eq!(counter.till().stripe.paid(), 1);
            assert_eq!(counter.till().stripe.open(), 0);
            assert_eq!(counter.shop.passes(), 1);
        }
    }
}

#[test]
fn when_stripe_fails_the_next_try_works() {
    for failed in 0..6 {
        let counter = Counter::open();
        let order = counter.sale().order_id;
        counter.sends(&order).unwrap();
        let mut mishaps = vec![Mishap::None; failed];
        mishaps.extend([Mishap::Fail; 3]);
        counter.till().stripe.meets(&mishaps);
        counter.shop.waits(minutes(5));
        if counter.till().stripe.on_reader(HERE).is_none() {
            let over = stands(&counter.checks(&order));
            assert_eq!(over.2, Some(PaymentFailure::NotTaken), "at {failed}");
            counter.sends(&order).unwrap();
            counter.till().works();
        }
        assert!(counter.till().stripe.taps(HERE, GOOD_CARD), "at {failed}");
        assert_eq!(stands(&counter.checks(&order)), PAID);
        assert_eq!(counter.till().stripe.open(), 0);
    }
}

#[test]
fn after_a_refused_card_another_can_be_held_to_it() {
    let counter = Counter::open();
    let order = counter.asks();
    assert!(!counter.till().stripe.taps(HERE, EMPTY_CARD));
    let refused = counter.checks(&order);
    assert_eq!(
        stands(&refused),
        waits(PaymentState::Cancelling, Some(PaymentFailure::Declined))
    );
    counter.till().works();
    assert!(!counter.checks(&order).payment.unwrap().is_open);
    counter.sends(&order).unwrap();
    counter.till().works();
    assert!(!counter.till().stripe.taps(HERE, STOLEN_CARD));
    counter.shop.waits(minutes(3));
    let refused = stands(&counter.checks(&order));
    assert_eq!(refused.2, Some(PaymentFailure::DeclinedForGood));
    counter.sends(&order).unwrap();
    counter.till().works();
    assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
    assert_eq!(stands(&counter.checks(&order)), PAID);
    assert_eq!(counter.till().stripe.open(), 0);
}

#[test]
fn a_reader_that_is_off_or_at_work_says_so_and_cash_is_taken() {
    let counter = Counter::open();
    let order = counter.sale().order_id;
    let tries = || {
        counter.sends(&order).unwrap();
        counter.till().works();
        counter.till().works();
        stands(&counter.checks(&order))
    };
    counter.till().stripe.turns_reader(HERE, false);
    let off = waits(PaymentState::Cancelled, Some(PaymentFailure::ReaderOff));
    assert_eq!(tries(), off);
    counter.till().stripe.turns_reader(HERE, true);
    counter.till().stripe.uses_reader(HERE);
    let busy = waits(PaymentState::Cancelled, Some(PaymentFailure::ReaderBusy));
    assert_eq!(tries(), busy);
    let other = counter.till().stripe.on_reader(HERE);
    assert_eq!(other.as_deref(), Some("pi_elsewhere"));
    let paid: OrderInfo = read(counter.pays_cash(&order));
    assert_eq!(paid.state, OrderState::Paid);
    assert_eq!(counter.till().stripe.open(), 0);
    assert_eq!(counter.holds("cash_on_hand"), 10_000);
}

#[test]
fn staff_or_the_client_call_it_off() {
    let counter = Counter::open();
    let order = counter.asks();
    let early = counter.pays_cash(&order);
    assert_eq!(refused(early), ProblemCode::WrongMoment);
    counter.stops(&order).unwrap();
    counter.till().works();
    assert_eq!(counter.till().stripe.on_reader(HERE), None);
    let over = waits(PaymentState::Cancelled, Some(PaymentFailure::GivenUp));
    assert_eq!(stands(&counter.checks(&order)), over);
    counter.sends(&order).unwrap();
    counter.till().works();
    // The client presses the red key.
    counter.till().stripe.stops_reader(HERE);
    let stopped = counter.checks(&order).payment.unwrap();
    assert_eq!(stopped.failure, Some(PaymentFailure::GivenUp));
    counter.till().works();
    assert_eq!(stands(&counter.checks(&order)), over);
    assert!(counter.pays_cash(&order).is_ok());
}

#[test]
fn a_look_from_before_the_reader_asked_stops_nothing() {
    let counter = Counter::open();
    let order_id = counter.sale().order_id;
    counter.sends(&order_id).unwrap();
    // Stripe has the payment, and the reader did not hear of it yet.
    let mut mishaps = vec![Mishap::None];
    mishaps.extend([Mishap::Fail; 3]);
    counter.till().stripe.meets(&mishaps);
    counter.till().works();
    assert_eq!(counter.till().stripe.on_reader(HERE), None);
    let check = serde_json::to_string(&CheckReader {
        order_id: order_id.clone(),
    });
    let check = check.unwrap();
    let late = counter
        .till()
        .first(ANA, (CheckReader::FACTS.path, &check), |ask| {
            counter.shop.waits(minutes(1));
            let sent = Sent {
                input: Input::Json(&check),
                idempotency_key: Some("late-press-of-a-button"),
            };
            execute::<CheckReader>(&counter.till().office.studio.store, ask, sent)
        });
    let asked: AtReader = read(late);
    assert_eq!(stands(&asked), waits(PaymentState::NeedsClient, None));
    assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
    assert_eq!(stands(&counter.checks(&order_id)), PAID);
}

#[test]
fn an_answer_that_comes_after_the_card_takes_nothing_back() {
    let counter = Rc::new(Counter::open());
    let order = counter.sale().order_id;
    counter.sends(&order).unwrap();
    let meanwhile = (Rc::clone(&counter), order.clone());
    counter.till().stripe.answers_after(move || {
        let (counter, order) = meanwhile;
        assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
        assert_eq!(stands(&counter.checks(&order)), PAID);
    });
    counter.till().works();
    counter.shop.waits(minutes(5));
    assert_eq!(stands(&counter.checks(&order)), PAID);
    assert_eq!(counter.till().stripe.refunded(), 0);
    assert_eq!(counter.shop.passes(), 1);
    assert_eq!(counter.holds("receivable"), 0);
}

#[test]
fn a_reader_that_kept_an_old_payment_takes_the_next_card() {
    let counter = Counter::open();
    let old = counter.asks();
    let known_as = counter.till().stripe.on_reader(HERE).unwrap();
    counter.stops(&old).unwrap();
    counter.till().works();
    counter.till().stripe.sticks(HERE, &known_as);
    let next = counter.asks();
    assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
    assert_eq!(stands(&counter.checks(&next)), PAID);
    assert_eq!(counter.till().stripe.paid(), 1);
}

#[test]
fn a_tap_that_is_refused_can_be_followed_by_the_chip() {
    let counter = Counter::open();
    let order = counter.asks();
    counter.till().stripe.wants_chip(HERE);
    assert_eq!(
        stands(&counter.checks(&order)),
        waits(PaymentState::NeedsClient, None)
    );
    assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
    assert_eq!(stands(&counter.checks(&order)), PAID);
}

#[test]
fn a_reader_is_free_soon_though_nobody_looks_at_the_first_sale() {
    let counter = Counter::open();
    counter.asks();
    counter.till().stripe.stops_reader(HERE);
    counter.shop.waits(minutes(1));
    let next = counter.sale().order_id;
    assert!(counter.sends(&next).is_ok());
}

#[test]
fn a_card_that_was_quicker_than_the_stop_pays() {
    let counter = Counter::open();
    let order = counter.asks();
    assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
    counter.stops(&order).unwrap();
    counter.till().works();
    assert_eq!(stands(&counter.checks(&order)), PAID);
    assert_eq!(counter.till().stripe.refunded(), 0);
}

#[test]
fn a_sale_that_was_called_off_is_dropped() {
    let counter = Counter::open();
    let order = counter.asks();
    let drop = DropSale {
        order_id: order.clone(),
    };
    let early = counter.till().act(ANA, &drop);
    assert_eq!(refused(early), ProblemCode::WrongMoment);
    counter.stops(&order).unwrap();
    counter.till().works();
    counter.till().act(ANA, &drop).unwrap();
    assert_eq!(counter.checks(&order).order.state, OrderState::Void);
    assert_eq!(refused(counter.sends(&order)), ProblemCode::NotOpen);
}

#[test]
fn after_half_an_hour_nobody_waits_for_a_card() {
    let counter = Counter::open();
    let order = counter.asks();
    counter.shop.waits(minutes(32));
    assert_eq!(counter.till().stripe.on_reader(HERE), None);
    assert_eq!(counter.till().stripe.open(), 0);
    counter.sale();
    assert_eq!(counter.checks(&order).order.state, OrderState::Void);
}

#[test]
fn one_reader_asks_for_one_card_at_a_time() {
    let counter = Counter::open();
    let first = counter.asks();
    let second = counter.sale().order_id;
    assert_eq!(refused(counter.sends(&first)), ProblemCode::WrongMoment);
    assert_eq!(refused(counter.sends(&second)), ProblemCode::ReaderAtWork);
}

#[test]
fn the_money_goes_back_to_the_card() {
    let counter = Counter::open();
    let order = counter.asks();
    assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
    let paid = counter.checks(&order).order;
    let wanted = RefundOrder {
        back_to: BackTo::Original,
        ..back(&paid, 0, 4_000)
    };
    let refund: Refunded = read(counter.till().act(ANA, &wanted));
    assert_eq!(refund.order.refunds[0].state, RefundState::Starting);
    counter.till().works();
    assert_eq!(counter.till().stripe.refunded(), 4_000);
}

fn readers(counter: &Counter) -> CardReaders {
    let merchant: Id<openmind_core::id::Merchant> = id(1);
    let input = format!("merchant_id={merchant}");
    read(counter.till().asks::<GetCardReaders>(ANA, &input))
}

fn at_desk(counter: &Counter) -> usize {
    let studio: Id<openmind_core::id::Studio> = id(1);
    let input = format!("studio_id={studio}");
    let here: DeskReaders = read(counter.till().asks::<ListDeskReaders>(ANA, &input));
    here.items.len()
}

#[test]
fn a_reader_is_set_up_at_stripe_and_placed_here() {
    let counter = Counter::open();
    let second = counter.till().stripe.sets_up_reader("");
    let seen = readers(&counter);
    assert_eq!(seen.no_answer, None);
    let names: Vec<_> = seen
        .items
        .iter()
        .map(|one| (one.name.as_str(), one.is_online, one.place.is_some()))
        .collect();
    assert_eq!(
        names,
        [("Front desk", true, true), ("123-456-789", true, false)]
    );
    let again: ReaderPlace = read(counter.till().act(ANA, &place(HERE)));
    assert_eq!(again.reader_id, counter.reader);
    counter.till().act(ANA, &place(&second)).unwrap();
    assert_eq!(at_desk(&counter), 2);
    let unknown = counter.till().act(ANA, &place("tmr_999"));
    assert_eq!(refused(unknown), ProblemCode::NotFound);
    let by_other = counter.till().act(CY, &place(HERE));
    assert_eq!(refused(by_other), ProblemCode::NotAllowed);
}

#[test]
fn a_removed_reader_takes_no_more_cards() {
    let counter = Counter::open();
    let order = counter.asks();
    let remove = RemoveCardReader {
        reader_id: counter.reader.clone(),
    };
    counter.till().act(ANA, &remove).unwrap();
    assert_eq!(at_desk(&counter), 0);
    // What is on it goes on.
    assert!(counter.till().stripe.taps(HERE, GOOD_CARD));
    assert_eq!(stands(&counter.checks(&order)), PAID);
    let next = counter.sale().order_id;
    assert_eq!(refused(counter.sends(&next)), ProblemCode::NotFound);
    let again: ReaderPlace = read(counter.till().act(ANA, &place(HERE)));
    assert_ne!(again.reader_id, counter.reader);
}

#[test]
fn a_key_without_the_right_to_readers_goes_on_with_other_cards() {
    let counter = Counter::open();
    counter.till().stripe.closes("terminal");
    let seen = readers(&counter);
    assert_eq!(seen.no_answer, Some(NoReaders::NoRight));
    assert_eq!(seen.items.len(), 1);
    let order = counter.sale().order_id;
    counter.sends(&order).unwrap();
    counter.shop.waits(minutes(3));
    let not_taken = stands(&counter.checks(&order));
    assert_eq!(not_taken.2, Some(PaymentFailure::NotTaken));
    let state = counter.till().account().unwrap().state;
    assert_eq!(state, AccountState::Working);
    let without = Till::open(&[]);
    let merchant: Id<openmind_core::id::Merchant> = id(1);
    let input = format!("merchant_id={merchant}");
    let none: CardReaders = read(without.asks::<GetCardReaders>(ANA, &input));
    assert_eq!(none.no_answer, Some(NoReaders::NoAccount));
}
