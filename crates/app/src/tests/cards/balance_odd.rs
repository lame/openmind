//! What the balance at Stripe tells the books when something went its own way.

use jiff::SignedDuration;
use openmind_contract::books::Payouts;
use openmind_core::balance::{LineKind, PayoutState};

use super::super::sales::back;
use super::balance::{FRIDAY, kinds};
use super::buying::{Shop, minutes};
use super::*;

const OTHER: (&str, &str) = ("rk_live_52Another", "pk_live_52Another");

impl Shop {
    fn disconnects(&self) {
        let gone = DisconnectCardAccount {
            connection_id: self.till.account().unwrap().connection_id,
            even_if_open: true,
        };
        let _ = self.till.act(ANA, &gone).unwrap();
    }

    fn passes_days(&self, days: i64) {
        self.till
            .clock
            .pass(SignedDuration::from_hours(days.saturating_mul(24)));
    }

    fn holds_what_stripe_does(&self, seen: &Payouts) {
        let ours = seen.waiting.minus(seen.waiting_elsewhere).unwrap();
        assert_eq!(ours.get(), self.holds("provider_clearing"));
        assert_eq!(seen.waiting.get(), self.till.stripe.balance());
    }
}

#[test]
fn money_from_before_us_may_leave_and_hides_nothing_later() {
    let shop = Shop::open(&[]);
    // The account had $50 already when it was connected.
    shop.till.stripe.pays_out(5_000, FRIDAY);
    let seen = shop.reads();
    let waiting = (seen.waiting.get(), seen.waiting_elsewhere.get());
    assert_eq!((waiting, seen.items[0].elsewhere.get()), ((0, 0), 5_000));
    shop.till.stripe.takes_elsewhere(5_059);
    shop.buys(None);
    shop.till.stripe.pays_out(5_000, FRIDAY);
    let seen = shop.reads();
    let from_elsewhere = seen.items.iter().map(|one| one.elsewhere.get());
    assert_eq!(from_elsewhere.collect::<Vec<_>>(), [5_000, 5_000]);
    assert_eq!(shop.stripe_books(), [9_941, 50, 0]);
}

#[test]
fn an_account_belongs_to_one_merchant() {
    let shop = Shop::open(&[]);
    shop.till.office.studio.script(
        "INSERT INTO merchants SELECT 'mer_00000000020000000000000000', 'Bay', currency,
           time_zone, tax_mode, state, live_from_at, created_at FROM merchants LIMIT 1;",
    );
    let connect = |(secret, public): (&str, &str)| {
        let wanted = ConnectCardAccount {
            merchant_id: id(2),
            secret_key: Token(Secret::new(secret.to_owned())),
            public_key: public.to_owned(),
        };
        shop.till.act(ANA, &wanted)
    };
    assert_eq!(refused(connect(KEYS)), ProblemCode::AlreadyThere);
    assert!(connect(OTHER).is_ok());
}

#[test]
fn a_refund_that_was_let_go_and_went_out_anyway_is_shown() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.till.stripe.meets(&[Mishap::LoseAnswer; 3]);
    let _ = shop.till.act(ANA, &back(&order, 0, 1_000)).unwrap();
    shop.till.works();
    shop.disconnects();
    assert_eq!(shop.till.stripe.refunded(), 1_000);
    let let_go = "SELECT count(*) AS n FROM refunds WHERE state = 'failed'";
    assert_eq!(shop.till.office.studio.count(let_go), 1);
    shop.till.stripe.meets(&[]);
    shop.till.connects(ANA, KEYS).unwrap();
    let seen = shop.reads();
    assert_eq!(kinds(&seen), [(LineKind::PaidBackThere, -1_000)]);
    shop.holds_what_stripe_does(&seen);
}

#[test]
fn a_refund_that_came_back_is_noticed_without_any_news() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    let _ = shop.till.act(ANA, &back(&order, 0, 1_000)).unwrap();
    shop.waits(minutes(1));
    shop.holds_what_stripe_does(&shop.reads());
    shop.till.stripe.settles("failed");
    let seen = shop.reads();
    assert_eq!(kinds(&seen), []);
    shop.holds_what_stripe_does(&seen);
    assert_eq!(shop.holds("provider_clearing"), 9_941);
}

#[test]
fn an_account_that_comes_back_after_another_goes_on_where_it_was() {
    let shop = Shop::open(&[]);
    shop.buys(None);
    shop.reads();
    shop.disconnects();
    shop.till.connects(ANA, OTHER).unwrap();
    shop.disconnects();
    shop.till.stripe.disputes("pi_000", -2_000);
    shop.passes_days(6);
    shop.till.stripe.pays_out(6_441, FRIDAY);
    shop.till.connects(ANA, KEYS).unwrap();
    let seen = shop.reads();
    assert_eq!(kinds(&seen), [(LineKind::Dispute, -2_000)]);
    assert_eq!(shop.stripe_books(), [0, 1_550, 6_441]);
    shop.holds_what_stripe_does(&seen);
}

#[test]
fn a_bill_from_before_the_studio_went_live_is_not_in_the_books() {
    let shop = Shop::open(&[]);
    shop.till.office.studio.script(
        "UPDATE merchants SET live_from_at = (SELECT created_at + 600000 FROM connections);",
    );
    shop.till.stripe.bills(700);
    shop.till.clock.pass(minutes(15));
    shop.till.stripe.bills(300);
    let seen = shop.reads();
    assert_eq!(shop.stripe_books(), [-300, 300, 0]);
    assert_eq!(seen.waiting_elsewhere.get(), -700);
}

#[test]
fn what_came_before_the_account_was_connected_is_not_read() {
    let shop = Shop::open(&[]);
    shop.disconnects();
    shop.till.stripe.bills(700);
    shop.till.clock.pass(minutes(15));
    shop.till.connects(ANA, OTHER).unwrap();
    shop.till.stripe.bills(300);
    let seen = shop.reads();
    assert_eq!(
        (shop.stripe_books(), seen.waiting.get()),
        ([-300, 300, 0], -300)
    );
}

#[test]
fn a_payout_that_came_back_and_that_we_never_saw_leave_has_failed() {
    let shop = Shop::open(&[]);
    shop.till.stripe.bank_sends_back(5_000, FRIDAY);
    let seen = shop.reads();
    let payout = &seen.items[0];
    let amounts = (payout.amount.get(), payout.elsewhere.get());
    assert_eq!(
        (amounts, payout.state),
        ((5_000, 5_000), PayoutState::Failed)
    );
    assert_eq!(seen.waiting_elsewhere.get(), 5_000);
    assert_eq!(shop.stripe_books(), [0, 0, 0]);
}

#[test]
fn an_account_that_nobody_reads_any_more_is_behind() {
    let shop = Shop::open(&[]);
    assert!(!shop.reads().is_behind);
    shop.passes_days(2);
    assert!(shop.payouts().is_behind);
    assert!(!shop.reads().is_behind);
}

#[test]
fn a_line_of_a_closed_month_counts_today() {
    let shop = Shop::open(&[]);
    shop.till.stripe.bills(700);
    shop.passes_days(35);
    let close = openmind_contract::books::CloseMonth {
        merchant_id: None,
        through: "2027-01-31".parse().unwrap(),
    };
    let _ = shop.till.act(ANA, &close).unwrap();
    shop.runs_jobs();
    shop.waits(minutes(10));
    assert_eq!(shop.holds("processing_fees"), 700);
    let late = "SELECT count(*) AS n FROM journal_entries WHERE on_day > '2027-01-31'";
    assert_eq!(shop.till.office.studio.count(late), 1);
}
