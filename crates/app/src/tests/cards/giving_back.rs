//! Money that goes back to a card, and what happens when it does not arrive.

use openmind_contract::card_accounts::DisconnectCardAccount;
use openmind_contract::checkout::{Checkout, StartCheckout};
use openmind_contract::referrals::{ReferralCode, SetReferralOffer, StartReferring};
use openmind_contract::sales::{GetOrder, OrderInfo, RefundInfo, RefundOrder, Refunded};
use openmind_core::order::{AfterRefund, BackTo, OrderState};
use openmind_core::payment::RefundState;
use openmind_core::referral::ReferralState;
use openmind_testkit::stripe::GOOD_CARD;

use super::super::office::CY;
use super::super::sales::back;
use super::super::telling::give_bo_an_address;
use super::buying::{Shop, membership, minutes};
use super::*;
use crate::checkout::news::News;

const BOOKS: [&str; 4] = [
    "provider_clearing",
    "deferred_revenue",
    "breakage_income",
    "revenue_memberships",
];

impl Shop {
    fn refunds(&self, wanted: &RefundOrder) -> OrderInfo {
        read::<Refunded>(self.till.act(ANA, wanted)).order
    }

    fn order(&self, order: &OrderInfo) -> OrderInfo {
        let input = format!("order_id={}", order.order_id);
        read(self.till.asks::<GetOrder>(ANA, &input))
    }

    fn books(&self) -> [i64; 4] {
        BOOKS.map(|account| self.holds(account))
    }

    fn sent(&self) -> i64 {
        self.till.stripe.refunded()
    }
}

fn states(order: &OrderInfo) -> Vec<RefundState> {
    let state = |refund: &RefundInfo| refund.state;
    order.refunds.iter().map(state).collect()
}

fn ends(order: &OrderInfo, amount: i64) -> RefundOrder {
    RefundOrder {
        after: AfterRefund::Ends,
        ..back(order, 0, amount)
    }
}

#[test]
fn money_goes_back_to_the_card_it_came_from() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    let part = shop.refunds(&back(&order, 0, 4_000));
    assert_eq!(part.state, OrderState::PartRefunded);
    assert_eq!(states(&part), [RefundState::Starting]);
    assert_eq!(shop.sent(), 0);
    shop.till.works();
    assert_eq!(states(&shop.order(&order)), [RefundState::Succeeded]);
    assert_eq!((shop.sent(), shop.books()), (4_000, [6_000, -6_000, 0, 0]));
    let all = shop.refunds(&ends(&order, 6_000));
    assert_eq!(all.state, OrderState::Refunded);
    shop.waits(minutes(5));
    assert_eq!((shop.sent(), shop.books()), (10_000, [0; 4]));
}

#[test]
fn what_is_handed_back_in_cash_is_only_noted() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    let by_hand = RefundOrder {
        back_to: BackTo::Cash,
        ..back(&order, 0, 4_000)
    };
    let noted = shop.refunds(&by_hand);
    assert_eq!(states(&noted), [RefundState::Succeeded]);
    shop.waits(minutes(5));
    assert_eq!((shop.sent(), shop.holds("cash_on_hand")), (0, -4_000));
}

#[test]
fn a_refund_whose_answers_are_lost_is_paid_once() {
    use Mishap::{Fail, LoseAnswer, LoseRequest};
    for mishaps in [
        vec![LoseRequest; 4],
        vec![LoseAnswer; 4],
        vec![LoseAnswer, Fail, LoseRequest, LoseAnswer, LoseAnswer],
    ] {
        let shop = Shop::open(&[]);
        let order = shop.buys(None);
        shop.till.stripe.meets(&mishaps);
        shop.refunds(&back(&order, 0, 4_000));
        shop.waits(minutes(5));
        let order = shop.order(&order);
        assert_eq!(states(&order), [RefundState::Succeeded], "{mishaps:?}");
        assert_eq!(shop.sent(), 4_000, "{mishaps:?}");
    }
}

/// Longer than Stripe remembers what it was asked.
fn waits_a_day(shop: &Shop) {
    shop.till.stripe.meets(&[]);
    shop.till.stripe.forgets();
    shop.till.clock.pass(minutes(25 * 60));
    shop.waits(minutes(5));
}

#[test]
fn a_refund_that_stripe_forgot_is_looked_for_before_it_is_sent_again() {
    // Stripe repeats its own failures as well, for as long as it remembers.
    for (lost, already) in [
        (Mishap::LoseAnswer, 4_000),
        (Mishap::LoseRequest, 0),
        (Mishap::Fail, 0),
    ] {
        let shop = Shop::open(&[]);
        let order = shop.buys(None);
        shop.till.stripe.meets(&[lost; 9]);
        shop.refunds(&back(&order, 0, 4_000));
        shop.till.works();
        assert_eq!(states(&shop.order(&order)), [RefundState::Uncertain]);
        assert_eq!(shop.sent(), already);
        waits_a_day(&shop);
        assert_eq!(states(&shop.order(&order)), [RefundState::Succeeded]);
        assert_eq!(shop.sent(), 4_000);
    }
}

#[test]
fn money_that_does_not_arrive_is_with_the_studio_again() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.till.stripe.takes_time();
    shop.refunds(&back(&order, 0, 4_000));
    shop.waits(minutes(5));
    assert_eq!(states(&shop.order(&order)), [RefundState::Processing]);
    shop.till.stripe.settles("failed");
    shop.waits(minutes(20));
    let failed = shop.order(&order);
    assert_eq!(states(&failed), [RefundState::Failed]);
    assert_eq!(failed.state, OrderState::Paid);
    assert_eq!(failed.lines[0].refunded.get(), 0);
    assert_eq!(shop.books(), [10_000, -10_000, 0, 0]);
    // The next way back is open.
    let by_hand = RefundOrder {
        back_to: BackTo::Cash,
        ..back(&order, 0, 10_000)
    };
    assert_eq!(shop.refunds(&by_hand).state, OrderState::Refunded);
}

/// Bo buys on the web with the code of Cy.
#[test]
fn a_client_waits_for_credit_again_when_the_money_of_a_friend_did_not_go_back() {
    let shop = Shop::open(&[]);
    assert!(shop.till.act(ANA, &SetReferralOffer::example()).is_ok());
    let code: ReferralCode = read(shop.till.act(CY, &StartReferring {}));
    let wanted = StartCheckout {
        code: Some(code.code.into()),
        ..shop.wants()
    };
    let begun: Checkout = read(shop.till.act(BO, &wanted));
    assert_eq!(begun.order.total.get(), 9_000);
    shop.till.works();
    assert!(shop.till.stripe.fills_in("pi_000", GOOD_CARD));
    shop.waits(minutes(6));
    let order = shop.order(&begun.order);
    let state = || shop.order(&order).brought_by.unwrap().state;
    assert_eq!(
        (order.state, state()),
        (OrderState::Paid, ReferralState::Waiting)
    );
    shop.till.stripe.takes_time();
    shop.refunds(&back(&order, 0, 9_000));
    shop.waits(minutes(5));
    shop.till.office.run_jobs();
    assert_eq!(state(), ReferralState::Refused);
    shop.till.stripe.settles("failed");
    shop.waits(minutes(20));
    assert_eq!(state(), ReferralState::Waiting);
}

#[test]
fn a_pass_that_ended_stays_so_when_its_money_comes_back() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.till.stripe.takes_time();
    shop.refunds(&back(&order, 0, 1_000));
    shop.till.works();
    shop.till.stripe.settles("succeeded");
    shop.refunds(&ends(&order, 9_000));
    shop.waits(minutes(5));
    assert_eq!(shop.books(), [0; 4]);
    shop.till.stripe.settles("failed");
    shop.waits(minutes(20));
    let failed = shop.order(&order);
    assert_eq!(failed.state, OrderState::PartRefunded);
    assert_eq!(
        states(&failed),
        [RefundState::Succeeded, RefundState::Failed]
    );
    assert_eq!(shop.books(), [9_000, 0, -9_000, 0]);
    shop.refunds(&ends(&order, 9_000));
    assert_eq!(shop.books(), [0; 4]);
}

#[test]
fn a_bank_that_sends_money_back_much_later_is_heard() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.refunds(&back(&order, 0, 4_000));
    shop.waits(minutes(60));
    shop.till.stripe.settles("failed");
    shop.waits(minutes(120));
    assert_eq!(states(&shop.order(&order)), [RefundState::Succeeded]);
    let name = shop.till.account().unwrap().connection_id;
    let (signature, body) = shop.till.stripe.tells_of_refund("pi_000");
    for _ in 0..2 {
        let heard = shop.hears(name.as_str(), (&signature, &body));
        assert_eq!(heard, News::Taken);
        shop.till.works();
        assert_eq!(states(&shop.order(&order)), [RefundState::Failed]);
        assert_eq!(shop.books(), [10_000, -10_000, 0, 0]);
    }
    let events = "SELECT count(*) AS n FROM events WHERE kind = 'RefundFailed'";
    assert_eq!(shop.till.office.studio.count(events), 1);
}

#[test]
fn a_membership_is_worth_again_what_did_not_go_back() {
    for after in [AfterRefund::Keeps, AfterRefund::Ends] {
        let shop = Shop::open(&[]);
        let member = shop.till.office.sells(&membership());
        let order = shop.buys(Some(member));
        let price = order.lines[0].total.get();
        let before = shop.books();
        shop.till.stripe.takes_time();
        shop.refunds(&RefundOrder {
            after,
            ..back(&order, 0, 3_000)
        });
        shop.waits(minutes(5));
        shop.till.stripe.settles("failed");
        shop.waits(minutes(20));
        let [clearing, deferred, breakage, income] = shop.books();
        assert_eq!((clearing, breakage), (before[0], 0));
        // Who left has no days to earn it by.
        let expected = match after {
            AfterRefund::Keeps => (before[1], before[3]),
            AfterRefund::Ends => (0, price.checked_neg().unwrap()),
        };
        assert_eq!((deferred, income), expected, "{after:?}");
        let left = "SELECT sum(amount_cents - earned_cents) AS n FROM billing_periods";
        assert_eq!(shop.till.office.studio.count(left), -deferred);
    }
}

#[test]
fn a_clear_no_ends_a_refund_and_a_refused_key_only_holds_it_up() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.till.stripe.refuses_refunds(true);
    shop.refunds(&back(&order, 0, 4_000));
    shop.till.works();
    assert_eq!(states(&shop.order(&order)), [RefundState::Failed]);
    shop.till.stripe.refuses_refunds(false);
    shop.till.stripe.closes("refunds");
    let wanted = back(&order, 0, 4_000);
    shop.refunds(&wanted);
    shop.till.works();
    let waiting = [RefundState::Failed, RefundState::Starting];
    assert_eq!(states(&shop.order(&order)), waiting);
    assert_eq!(
        shop.till.account().unwrap().state,
        AccountState::NeedsSignIn
    );
    assert_eq!(refused(shop.till.act(ANA, &wanted)), ProblemCode::NoCards);
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    shop.waits(minutes(5));
    let done = [RefundState::Failed, RefundState::Succeeded];
    assert_eq!(states(&shop.order(&order)), done);
    assert_eq!(shop.sent(), 4_000);
}

#[test]
fn an_account_stays_while_money_is_on_its_way_back() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.till.stripe.takes_time();
    shop.refunds(&back(&order, 0, 4_000));
    let connection_id = shop.till.account().unwrap().connection_id;
    let gone = DisconnectCardAccount {
        connection_id,
        even_if_open: false,
    };
    for _ in 0..2 {
        assert_eq!(refused(shop.till.act(ANA, &gone)), ProblemCode::InUse);
        shop.till.works();
    }
    shop.till.stripe.settles("succeeded");
    shop.waits(minutes(5));
    assert!(shop.till.act(ANA, &gone).is_ok());
    // Without the account, only another way back is left.
    let again = back(&order, 0, 1_000);
    assert_eq!(refused(shop.till.act(ANA, &again)), ProblemCode::NoCards);
}

#[test]
fn two_equal_refunds_are_told_apart() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.refunds(&back(&order, 0, 4_000));
    shop.waits(minutes(5));
    shop.till.stripe.meets(&[Mishap::LoseRequest; 9]);
    shop.refunds(&back(&order, 0, 4_000));
    shop.till.works();
    waits_a_day(&shop);
    assert_eq!(shop.sent(), 8_000);
}

#[test]
fn a_no_after_a_lost_answer_says_nothing_about_the_first_request() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.till.stripe.meets(&[Mishap::LoseAnswer; 3]);
    shop.refunds(&back(&order, 0, 4_000));
    shop.till.works();
    shop.till.stripe.forgets();
    shop.till.stripe.refuses_refunds(true);
    shop.waits(minutes(10));
    assert_eq!(states(&shop.order(&order)), [RefundState::Uncertain]);
    shop.waits(minutes(180));
    assert_eq!(states(&shop.order(&order)), [RefundState::Succeeded]);
    assert_eq!(shop.sent(), 4_000);
}

#[test]
fn news_that_come_while_the_key_is_refused_are_not_lost() {
    let shop = Shop::open(&[]);
    let order = shop.buys(None);
    shop.refunds(&back(&order, 0, 4_000));
    shop.waits(minutes(5));
    shop.till.stripe.settles("failed");
    shop.till.stripe.closes("refunds");
    let name = shop.till.account().unwrap().connection_id;
    let (signature, body) = shop.till.stripe.tells_of_refund("pi_000");
    shop.hears(name.as_str(), (&signature, &body));
    shop.waits(minutes(60));
    assert_eq!(states(&shop.order(&order)), [RefundState::Succeeded]);
    shop.till.stripe.opens();
    shop.till.connects(ANA, KEYS).unwrap();
    shop.waits(minutes(70));
    assert_eq!(states(&shop.order(&order)), [RefundState::Failed]);
    assert_eq!(shop.books(), [10_000, -10_000, 0, 0]);
}

#[test]
fn an_account_whose_key_is_gone_for_good_can_be_let_go() {
    let shop = Shop::open(&[]);
    give_bo_an_address(&shop.till.office);
    let paid = shop.buys(None);
    shop.till.stripe.takes_time();
    shop.refunds(&back(&paid, 0, 1_000));
    shop.waits(minutes(1));
    for name in ["payment_intents", "refunds"] {
        shop.till.stripe.closes(name);
    }
    shop.refunds(&back(&paid, 0, 2_000));
    let open = shop.starts();
    shop.waits(minutes(5));
    let connection_id = shop.till.account().unwrap().connection_id;
    let gone = |even_if_open| DisconnectCardAccount {
        connection_id: connection_id.clone(),
        even_if_open,
    };
    assert_eq!(
        refused(shop.till.act(ANA, &gone(false))),
        ProblemCode::InUse
    );
    assert!(shop.till.act(ANA, &gone(true)).is_ok());
    let settled = shop.order(&paid);
    // Stripe works on the first one. The second never arrived.
    assert_eq!(
        states(&settled),
        [RefundState::Succeeded, RefundState::Failed]
    );
    assert_eq!(settled.state, OrderState::PartRefunded);
    assert_eq!(shop.books(), [9_000, -9_000, 0, 0]);
    assert_eq!(shop.checks(&open).order.state, OrderState::Void);
    shop.till.stripe.opens();
    let other = ("rk_live_53Another", "pk_live_53Another");
    assert!(shop.till.connects(ANA, other).is_ok());
    shop.waits(minutes(60));
    // They hear only of the money that is on its way.
    let told = ["$10.00", "$20.00"].map(|about| shop.letters(about));
    assert_eq!((shop.order(&paid), told), (settled, [1, 0]));
}

#[test]
fn the_client_hears_of_a_refund_once_stripe_has_sent_it() {
    for (outcome, told) in [("succeeded", 1), ("failed", 0)] {
        let shop = Shop::open(&[]);
        give_bo_an_address(&shop.till.office);
        let order = shop.buys(None);
        shop.till.stripe.takes_time();
        shop.refunds(&back(&order, 0, 4_000));
        shop.waits(minutes(5));
        assert_eq!(shop.letters("$40.00"), 0);
        shop.till.stripe.settles(outcome);
        shop.waits(minutes(20));
        assert_eq!(shop.letters("$40.00"), told, "{outcome}");
    }
}
