//! Money that came too late to give anything for it goes back, whatever stands in the way.

use openmind_contract::card_accounts::DisconnectCardAccount;
use openmind_contract::checkout::{ListUnusedMoney, NoteMoneyReturned, UnusedMoney};
use openmind_core::id::Order;
use openmind_core::payment::{PaymentFailure, RefundState};
use openmind_testkit::stripe::GOOD_CARD;

use super::buying::{Shop, minutes, over, stands};
use super::*;

const DAY: i64 = 24 * 60;

/// Bo paid, and was archived a moment before we heard of it.
fn too_late() -> (Shop, Id<Order>) {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    let gone = "UPDATE people SET state = 'archived'
                WHERE person_id = 'per_00000000020000000000000000'";
    shop.till.office.studio.script(gone);
    (shop, order)
}

impl Shop {
    fn unused(&self) -> Vec<(i64, RefundState)> {
        let input = format!("studio_id={}", id::<openmind_core::id::Studio>(1));
        let found: UnusedMoney = read(self.till.asks::<ListUnusedMoney>(ANA, &input));
        let item = |item: openmind_contract::checkout::UnusedPayment| {
            assert_eq!(item.order.payments, []);
            (item.amount.get(), item.state)
        };
        found.items.into_iter().map(item).collect()
    }

    fn money_back(&self, order: &Id<Order>) -> Option<RefundState> {
        let checkout = self.checks(order);
        assert_eq!(stands(&checkout), over(PaymentFailure::SentBack));
        checkout.payment.unwrap().money_back
    }

    fn is_all_back(&self, order: &Id<Order>) {
        assert_eq!(self.money_back(order), Some(RefundState::Succeeded));
        assert_eq!(self.unused(), []);
        assert_eq!(self.till.stripe.refunded(), 10_000);
        let books = ["provider_clearing", "deferred_revenue", "receivable"];
        assert_eq!(books.map(|account| self.holds(account)), [0; 3]);
    }
}

#[test]
fn a_clear_no_is_tried_again_until_it_is_back() {
    let (shop, order) = too_late();
    shop.till.stripe.refuses_refunds(true);
    shop.waits(minutes(3));
    assert_eq!(shop.money_back(&order), Some(RefundState::Starting));
    assert_eq!(shop.unused(), [(10_000, RefundState::Starting)]);
    shop.waits(minutes(4 * 60));
    assert_eq!(shop.unused().len(), 1);
    shop.till.stripe.refuses_refunds(false);
    shop.waits(minutes(DAY));
    shop.is_all_back(&order);
}

#[test]
fn a_refused_key_holds_it_up_until_there_is_a_new_one() {
    let (shop, order) = too_late();
    shop.till.stripe.closes("refunds");
    shop.waits(minutes(3));
    let account = shop.till.account().unwrap();
    assert_eq!(account.state, AccountState::NeedsSignIn);
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    shop.waits(minutes(5));
    shop.is_all_back(&order);
}

#[test]
fn what_a_bank_sends_back_goes_out_again() {
    let (shop, order) = too_late();
    shop.till.stripe.takes_time();
    shop.waits(minutes(5));
    assert_eq!(shop.unused(), [(10_000, RefundState::Processing)]);
    shop.till.stripe.settles("failed");
    shop.waits(minutes(DAY));
    assert_eq!(shop.money_back(&order), Some(RefundState::Processing));
    shop.till.stripe.settles("succeeded");
    shop.waits(minutes(60));
    shop.is_all_back(&order);
}

#[test]
fn an_account_stays_until_it_is_back() {
    let (shop, order) = too_late();
    shop.checks(&order);
    let connection_id = shop.till.account().unwrap().connection_id;
    let gone = DisconnectCardAccount {
        connection_id,
        even_if_open: false,
    };
    assert_eq!(refused(shop.till.act(ANA, &gone)), ProblemCode::InUse);
    shop.till.works();
    shop.is_all_back(&order);
    assert!(shop.till.act(ANA, &gone).is_ok());
}

#[test]
fn a_lost_answer_that_stripe_forgot_does_not_pay_twice() {
    let (shop, order) = too_late();
    shop.checks(&order);
    shop.till.stripe.meets(&[Mishap::LoseAnswer; 9]);
    shop.till.works();
    assert_eq!(shop.money_back(&order), Some(RefundState::Uncertain));
    shop.till.stripe.meets(&[]);
    // The same request is now a new one, and Stripe says that all of it is back.
    shop.till.stripe.forgets();
    shop.waits(minutes(5));
    shop.is_all_back(&order);
}

/// Stripe refuses it for now, so it waits for its next try.
fn waits_for_a_try() -> (Shop, Id<Order>, NoteMoneyReturned) {
    let (shop, order) = too_late();
    let payment_id = shop.checks(&order).payment.unwrap().payment_id;
    let reason = "By bank".to_owned();
    let note = NoteMoneyReturned {
        payment_id,
        reason: reason.into(),
    };
    // It is about to go out.
    assert_eq!(refused(shop.till.act(ANA, &note)), ProblemCode::WrongMoment);
    shop.till.stripe.refuses_refunds(true);
    shop.waits(minutes(3));
    (shop, order, note)
}

#[test]
fn staff_can_do_it_at_stripe() {
    let (shop, order, _) = waits_for_a_try();
    shop.till.stripe.refunds_by_hand("pi_000");
    shop.till.stripe.refuses_refunds(false);
    shop.waits(minutes(DAY));
    shop.is_all_back(&order);
    // The bank sends that one back, and the client is still owed it.
    shop.till.stripe.settles("failed");
    let name = shop.till.account().unwrap().connection_id;
    let (signature, body) = shop.till.stripe.tells_of_refund("pi_000");
    shop.hears(name.as_str(), (&signature, &body));
    shop.till.works();
    assert_eq!(shop.unused(), [(10_000, RefundState::Starting)]);
    shop.waits(minutes(DAY));
    shop.is_all_back(&order);
}

#[test]
fn what_staff_did_by_hand_is_not_sent_again() {
    let (shop, order, note) = waits_for_a_try();
    assert_eq!(refused(shop.till.act(BO, &note)), ProblemCode::NotAllowed);
    assert!(shop.till.act(ANA, &note).is_ok());
    assert_eq!(refused(shop.till.act(ANA, &note)), ProblemCode::WrongMoment);
    shop.till.stripe.refuses_refunds(false);
    shop.waits(minutes(DAY));
    assert_eq!(shop.unused(), []);
    assert_eq!(shop.money_back(&order), Some(RefundState::Succeeded));
    assert_eq!(shop.till.stripe.refunded(), 0);
}

#[test]
fn what_was_let_go_with_an_account_goes_on_with_the_next_key() {
    let (shop, order) = too_late();
    shop.till.stripe.closes("refunds");
    shop.waits(minutes(3));
    let connection_id = shop.till.account().unwrap().connection_id;
    let gone = DisconnectCardAccount {
        connection_id,
        even_if_open: true,
    };
    assert!(shop.till.act(ANA, &gone).is_ok());
    shop.waits(minutes(60));
    assert_eq!(shop.unused(), [(10_000, RefundState::Failed)]);
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    shop.waits(minutes(5));
    shop.is_all_back(&order);
}

#[test]
fn a_form_that_was_let_go_and_is_paid_later_gives_the_money_back() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    let connection_id = shop.till.account().unwrap().connection_id;
    let gone = DisconnectCardAccount {
        connection_id,
        even_if_open: true,
    };
    assert!(shop.till.act(ANA, &gone).is_ok());
    assert_eq!(stands(&shop.checks(&order)), over(PaymentFailure::NotTaken));
    shop.till.connects(ANA, KEYS).unwrap();
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    shop.till.stripe.closes("payment_intents");
    let name = shop.till.account().unwrap().connection_id;
    let (signature, body) = shop.till.stripe.tells("pi_000");
    shop.hears(name.as_str(), (&signature, &body));
    shop.waits(minutes(5));
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    shop.waits(minutes(20));
    shop.is_all_back(&order);
}
