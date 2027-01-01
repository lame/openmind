//! A year of memberships, with cards that fail and answers that are lost. Whatever happens, no month
//! is left out, none is paid twice, and the books agree with Stripe.

use jiff::SignedDuration;
use openmind_contract::checkout::{Checkout, StartCheckout};
use openmind_core::access::OwnWork;
use openmind_testkit::stripe::{CAREFUL_BANK, EMPTY_CARD, GOOD_CARD};

use super::super::products::shop;
use super::buying::{Shop, membership};
use super::*;

const MEMBERS: u8 = 12;
/// The first of those who are only here.
const FIRST: u8 = 10;

const GAPS: &str = "SELECT count(*) AS n FROM billing_periods AS p WHERE number > 1
    AND NOT EXISTS (SELECT 1 FROM billing_periods AS b WHERE b.membership_id = p.membership_id
      AND b.period_until_on = p.period_from_on)";
/// What each account holds, from what else we know.
const BOOKS: [(&str, &str); 3] = [
    (
        "receivable",
        "SELECT coalesce(sum(total_cents), 0) AS n FROM orders WHERE state = 'awaiting_payment'",
    ),
    (
        "provider_clearing",
        "SELECT sum(amount_cents - fee_cents - platform_fee_cents)
           - (SELECT sum(amount_cents) FROM payouts) AS n FROM payments WHERE state = 'succeeded'",
    ),
    (
        "deferred_revenue",
        "SELECT sum(earned_cents - amount_cents) AS n FROM billing_periods",
    ),
];

/// Numbers that look like chance, and are the same each time.
struct Dice(u64);

impl Dice {
    fn throws(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005);
        self.0 = self.0.wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33).checked_rem(sides).unwrap()
    }

    /// Two of three days are good ones.
    fn mood(&mut self) -> &'static str {
        match self.throws(6) {
            0 => EMPTY_CARD,
            1 => CAREFUL_BANK,
            _ => GOOD_CARD,
        }
    }

    fn mishap(&mut self) -> Mishap {
        match self.throws(4) {
            0 => Mishap::LoseAnswer,
            1 => Mishap::LoseRequest,
            2 => Mishap::Fail,
            _ => Mishap::None,
        }
    }
}

/// Everyone joins on the first day.
fn club() -> Shop {
    let office = shop();
    office.studio.script(
        "WITH RECURSIVE n (n) AS (SELECT 10 UNION ALL SELECT n + 1 FROM n WHERE n < 21)
         INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
         SELECT 'per_000000000' || substr('abcdefghjkmn', n - 9, 1) || '0000000000000000',
           'Member', 'Of', 'active', 0, 0 FROM n",
    );
    let month = office.sells(&membership());
    let shop = Shop::of(office, month);
    let wants: StartCheckout = shop.wants();
    for (count, person) in (FIRST..FIRST + MEMBERS).enumerate() {
        let _: Checkout = read(shop.till.act(person, &wants));
        shop.till.works();
        let payment = format!("pi_{count:03}");
        assert!(shop.till.stripe.fills_in(&payment, GOOD_CARD));
    }
    for _ in 0..3 {
        shop.till.clock.pass(SignedDuration::from_mins(3));
        shop.till.works();
    }
    shop
}

fn runs_jobs(shop: &Shop) {
    let studio = &shop.till.office.studio;
    let ask = Ask {
        now: shop.till.clock.now(),
        ..studio.ask(&Actor::Job(OwnWork::TimedJobs))
    };
    studio.script("DELETE FROM jobs;");
    assert!(crate::jobs::run_at_once(&studio.store, &ask).is_ok());
}

/// A day of 24 hours, in which we look at what is due a few times.
fn day_passes(shop: &Shop, dice: &mut Dice) {
    shop.till.stripe.turns(dice.mood());
    let mishaps: Vec<_> = (0..dice.throws(12)).map(|_| dice.mishap()).collect();
    shop.till.stripe.meets(&mishaps);
    runs_jobs(shop);
    for minutes in [0, 3, 3, 14, 40, 180, 1_200] {
        shop.till.clock.pass(SignedDuration::from_mins(minutes));
        shop.till.works();
    }
}

/// Stripe sends all it has to the bank once a week.
fn year_passes(shop: &Shop) {
    let stripe = &shop.till.stripe;
    let mut dice = Dice(7);
    for day in 0..365 {
        day_passes(shop, &mut dice);
        if day % 7 == 0 {
            stripe.pays_out(stripe.balance(), shop.till.clock.now().as_second());
        }
    }
}

#[test]
fn no_month_is_left_out_and_none_is_paid_twice() {
    let shop = club();
    let count = |sql| shop.till.office.studio.count(sql);
    year_passes(&shop);
    // A week without trouble, so that whatever was under way ends.
    shop.till.stripe.turns(GOOD_CARD);
    shop.till.stripe.meets(&[]);
    for _ in 0..7 {
        runs_jobs(&shop);
        shop.waits(SignedDuration::from_mins(10));
        shop.till.clock.pass(SignedDuration::from_hours(24));
    }
    let paid = count("SELECT count(*) AS n FROM billing_periods WHERE state = 'paid'");
    assert_eq!(shop.till.stripe.paid(), usize::try_from(paid).unwrap());
    let stripe = &shop.till.stripe;
    assert_eq!((stripe.open(), stripe.refunded()), (0, 0));
    assert_eq!(count(GAPS), 0);
    // It was no quiet year.
    let tries = count("SELECT count(*) AS n FROM payments");
    assert!(tries > paid + 50, "{tries} tries for {paid} months");
    assert_eq!(shop.holds("provider_clearing"), stripe.balance());
    assert!(shop.holds("bank") > 0);
    assert_eq!(
        BOOKS.map(|(account, _)| shop.holds(account)),
        BOOKS.map(|(_, sql)| count(sql))
    );
}
