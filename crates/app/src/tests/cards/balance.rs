//! What the balance at Stripe tells the books: fees, disputes, refunds from there, and payouts.

use jiff::SignedDuration;
use openmind_contract::books::{OddMove, Payouts};
use openmind_core::access::OwnWork;
use openmind_core::balance::{LineKind, PayoutState};
use openmind_core::id::Connection;
use openmind_testkit::stripe::GOOD_CARD;

use super::super::sales::back;
use super::buying::{Shop, minutes};
use super::*;
use crate::payouts::ListPayouts;

/// The first second of 8 January 2027, three days ahead.
pub const FRIDAY: i64 = 1_799_366_400;

impl Shop {
    pub fn runs_jobs(&self) {
        let studio = &self.till.office.studio;
        let ask = Ask {
            now: self.till.clock.now(),
            ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
        };
        studio.script("DELETE FROM jobs;");
        crate::jobs::run_at_once(&studio.store, &ask).unwrap();
    }

    /// It is a quarter of an hour later, and the balance is read.
    pub fn reads(&self) -> Payouts {
        self.till.clock.pass(minutes(15));
        self.runs_jobs();
        self.waits(minutes(1));
        self.payouts()
    }

    pub fn payouts(&self) -> Payouts {
        read(self.till.asks::<ListPayouts>(ANA, ""))
    }

    /// What the books say about Stripe, its fees and the bank.
    pub fn stripe_books(&self) -> [i64; 3] {
        ["provider_clearing", "processing_fees", "bank"].map(|account| self.holds(account))
    }
}

pub fn kinds(payouts: &Payouts) -> Vec<(LineKind, i64)> {
    let odd = payouts.to_look_at.iter();
    odd.map(|one: &OddMove| (one.kind, one.amount.get()))
        .collect()
}

#[test]
fn the_books_know_what_stripe_kept_and_what_it_paid_out() {
    let shop = Shop::open(&[]);
    shop.buys(None);
    let seen = shop.reads();
    assert_eq!(shop.stripe_books(), [9_941, 50, 0]);
    assert_eq!(shop.holds("platform_fees"), 9);
    assert_eq!(
        (seen.waiting.get(), seen.waiting_elsewhere.get()),
        (9_941, 0)
    );
    let fee = "SELECT fee_cents AS n FROM payments";
    assert_eq!(shop.till.office.studio.count(fee), 50);
}

#[test]
fn a_payout_is_in_the_books_once_and_a_refund_of_ours_too() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    let _ = shop.till.act(ANA, &back(&order, 0, 1_000)).unwrap();
    shop.waits(minutes(1));
    shop.till.stripe.pays_out(8_000, FRIDAY);
    let seen = shop.reads();
    assert_eq!(shop.stripe_books(), [941, 50, 8_000]);
    assert_eq!(seen.waiting.get(), 941);
    assert_eq!(kinds(&seen), []);
    let payout = &seen.items[0];
    assert_eq!((payout.amount.get(), payout.elsewhere.get()), (8_000, 0));
    assert_eq!(payout.state, PayoutState::OnTheWay);
    // Read again, it stays as it is.
    let again = shop.reads();
    assert_eq!(
        (again.items.len(), shop.stripe_books()),
        (1, [941, 50, 8_000])
    );
    shop.till.clock.pass(SignedDuration::from_hours(72));
    assert_eq!(shop.payouts().items[0].state, PayoutState::Arrived);
}

#[test]
fn a_payout_that_the_bank_sends_back_is_undone() {
    let shop = Shop::open(&[]);
    shop.buys(None);
    shop.till.stripe.takes_elsewhere(2_000);
    shop.till.stripe.pays_out(5_000, FRIDAY);
    let seen = shop.reads();
    // The other 1,941 came from the old website.
    assert_eq!(seen.items[0].elsewhere.get(), 1_941);
    assert_eq!(shop.stripe_books(), [9_941 - 3_059, 50, 3_059]);
    assert_eq!(seen.waiting_elsewhere.get(), 0);
    shop.till.stripe.bank_sends_back(5_000, FRIDAY);
    let seen = shop.reads();
    assert_eq!(seen.items.len(), 1);
    assert_eq!(seen.items[0].state, PayoutState::Failed);
    assert_eq!(shop.stripe_books(), [9_941, 50, 0]);
    assert_eq!(seen.waiting_elsewhere.get(), 1_941);
}

#[test]
fn what_was_done_at_stripe_itself_is_shown_to_a_person() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.till.stripe.disputes("pi_000", -10_000);
    shop.till.stripe.disputes("pi_000", 10_000);
    shop.till.stripe.refunds_by_hand("pi_000");
    shop.till.stripe.invents("moon_tax");
    let seen = shop.reads();
    let expected = [
        (LineKind::Unknown, -1),
        (LineKind::PaidBackThere, -10_000),
        (LineKind::Dispute, 10_000),
        (LineKind::Dispute, -10_000),
    ];
    assert_eq!(kinds(&seen), expected);
    assert_eq!(seen.to_look_at[1].order_id, Some(order.order_id));
    assert_eq!(shop.holds("dispute_loss"), 0, "it was won");
    assert_eq!(shop.holds("other_expense"), 10_000);
    // The books and Stripe say the same, but for what nobody knows.
    let known = seen.waiting.minus(seen.waiting_elsewhere).unwrap();
    assert_eq!(known.get(), shop.holds("provider_clearing"));
}

#[test]
fn money_that_came_for_nothing_leaves_only_its_fee() {
    let shop = Shop::open(&[]);
    let order = shop.starts();
    shop.till.works();
    shop.till
        .office
        .studio
        .script("UPDATE people SET state = 'archived' WHERE person_id LIKE 'per_0000000002%';");
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    shop.waits(minutes(6));
    let sent_back = "SELECT count(*) AS n FROM payments WHERE failure = 'sent_back'";
    assert_eq!(shop.till.office.studio.count(sent_back), 1, "{order}");
    let seen = shop.reads();
    assert_eq!(shop.stripe_books(), [-59, 50, 0]);
    assert_eq!((seen.waiting.get(), seen.waiting_elsewhere.get()), (-59, 0));
    assert_eq!(kinds(&seen), []);
}

#[test]
fn a_line_waits_until_we_know_what_became_of_its_payment() {
    let shop = Shop::open(&[]);
    shop.starts();
    shop.till.works();
    // Paid, and nobody has told us yet.
    let news = "UPDATE effects SET run_after = run_after + 86400000 WHERE kind = 'FollowPayment';";
    shop.till.office.studio.script(news);
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    shop.till.stripe.pays_out(5_000, FRIDAY);
    let seen = shop.reads();
    assert_eq!((seen.waiting.get(), seen.items.len()), (0, 0));
    shop.till.office.studio.script(
        "UPDATE effects SET run_after = 0 WHERE kind = 'FollowPayment' AND state = 'waiting';",
    );
    shop.waits(minutes(1));
    let seen = shop.reads();
    assert_eq!((seen.waiting.get(), seen.items.len()), (4_941, 1));
    assert_eq!(shop.stripe_books(), [4_941, 50, 5_000]);
}

#[test]
fn an_account_that_was_away_for_weeks_is_read_in_parts() {
    let shop = Shop::open(&[]);
    shop.buys(None);
    let account = shop.till.account().unwrap().connection_id;
    let leave = DisconnectCardAccount {
        connection_id: account.clone(),
        even_if_open: false,
    };
    shop.waits(minutes(10));
    let _ = shop.till.act(ANA, &leave).unwrap();
    for _ in 0..4 {
        shop.till.clock.pass(SignedDuration::from_hours(24 * 6));
        shop.till.stripe.pays_out(1_000, FRIDAY);
    }
    shop.runs_jobs();
    shop.waits(minutes(1));
    assert_eq!(shop.holds("bank"), 0, "nobody can read it");
    shop.till.connects(ANA, KEYS).unwrap();
    let new: Id<Connection> = shop.till.account().unwrap().connection_id;
    assert_ne!(new, account);
    let seen = shop.reads();
    assert_eq!(seen.items.len(), 4);
    assert_eq!(shop.stripe_books(), [5_941, 50, 4_000]);
}

#[test]
fn a_key_that_no_longer_opens_the_account_is_noted() {
    let shop = Shop::open(&[]);
    shop.till.stripe.closes("balance_transactions");
    let seen = shop.reads();
    let state = shop.till.account().unwrap().state;
    assert_eq!((state, seen.items.len()), (AccountState::NeedsSignIn, 0));
}

#[test]
fn a_lost_answer_is_asked_for_again() {
    let shop = Shop::open(&[]);
    shop.buys(None);
    shop.till.clock.pass(minutes(15));
    shop.runs_jobs();
    shop.till
        .stripe
        .meets(&[Mishap::LoseAnswer, Mishap::Fail, Mishap::LoseRequest]);
    shop.waits(minutes(5));
    assert_eq!(shop.stripe_books(), [9_941, 50, 0]);
}

#[test]
fn only_who_sees_the_money_of_the_company_sees_the_payouts() {
    let shop = Shop::open(&[]);
    assert_eq!(
        refused(shop.till.asks::<ListPayouts>(BO, "")),
        ProblemCode::NotAllowed
    );
    let office = shop.till.office.give(ANA, BO, Role::Bookkeeper, None);
    assert!(office.is_ok());
    let seen: Payouts = read(shop.till.asks::<ListPayouts>(BO, ""));
    assert!(seen.read_until.is_some());
}
