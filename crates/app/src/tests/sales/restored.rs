//! A backup from before comes back, and no money goes out twice.

use super::*;

fn as_credit(order: &OrderInfo, amount: i64) -> RefundOrder {
    RefundOrder {
        back_to: BackTo::Credit,
        ..back(order, 0, amount)
    }
}

fn ends(order: &OrderInfo, amount: i64) -> RefundOrder {
    RefundOrder {
        after: AfterRefund::Ends,
        ..back(order, 0, amount)
    }
}

impl Till {
    fn put_back(&self, copy: &super::super::restore::Copy) {
        self.office.studio.put_back(copy, self.office.now);
        self.office.books_agree();
    }

    fn copy(&self) -> super::super::restore::Copy {
        self.office.studio.copy(self.office.now)
    }

    fn order(&self, order: &OrderInfo) -> OrderInfo {
        let asked = format!("order_id={}", order.order_id);
        read(self.office.ask::<GetOrder>(ANA, pairs(&asked)))
    }
}

#[test]
fn what_was_paid_back_is_not_paid_back_again() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.pack, 1)]);
    let copy = till.copy();
    till.refunds(&ends(&order, 11_000));
    let before = till.order(&order);
    till.put_back(&copy);
    till.office.restored_whole();
    assert_eq!(till.order(&order), before);
    assert_eq!(before.state, OrderState::Refunded);
    let again = till.office.act(ANA, &as_credit(&order, 11_000));
    assert_eq!(wrong(again)[0].0, "amount");
    assert_eq!(till.passes().len(), 0);
    assert_eq!(till.holds("cash_on_hand"), 0);
}

#[test]
fn what_was_paid_back_in_part_leaves_the_rest() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.pack, 1)]);
    till.refunds(&back(&order, 0, 1_100));
    let copy = till.copy();
    till.refunds(&back(&order, 0, 2_200));
    till.refunds(&as_credit(&order, 3_300));
    // Twice, as after a restore that brought back the wrong day.
    for _ in 0..2 {
        till.put_back(&copy);
        till.office.restored_whole();
        assert_eq!(till.office.credit_left(BO), 3_300);
        assert_eq!(till.owed().0, till.owed().1);
    }
    let more = till.office.act(ANA, &back(&order, 0, 4_401));
    assert_eq!(wrong(more)[0].0, "amount");
    till.refunds(&ends(&order, 4_400));
    assert_eq!(till.holds("deferred_revenue"), 0);
}

fn with_credit(till: &Till, amount: i64) -> OrderInfo {
    let order = till.starts(&cart(vec![line(&till.mat, 1)]));
    let payment = DeskPayment {
        with: DeskTender::Credit,
        amount: cents(amount),
    };
    read(till.pays(&order.order_id, vec![payment]))
}

/// The copy knows nothing of what they bought with it.
#[test]
fn credit_that_was_spent_stays_spent() {
    let till = Till::open();
    assert!(till.office.gives_credit(BO, 5_000).is_ok());
    let copy = till.copy();
    let order = with_credit(&till, 3_300);
    till.refunds(&as_credit(&order, 1_100));
    assert!(till.office.gives_credit(BO, 200).is_ok());
    for _ in 0..2 {
        till.put_back(&copy);
        assert_eq!(till.office.credit_left(BO), 3_000);
    }
}

/// Bo was joined into Cy, who spent what both had.
#[test]
fn credit_goes_with_whoever_has_it_today() {
    let till = Till::open();
    assert!(till.office.gives_credit(BO, 5_000).is_ok());
    let copy = till.copy();
    till.office.studio.script(
        "UPDATE credit_moves SET person_id = 'per_00000000030000000000000000';
         UPDATE people SET state = 'merged', merged_into = 'per_00000000030000000000000000'
         WHERE person_id = 'per_00000000020000000000000000';
         INSERT INTO credit_moves (move_id, merchant_id, person_id, amount_cents, reason, at)
         VALUES ('crd_00000000090000000000000000', 'mer_00000000010000000000000000',
           'per_00000000030000000000000000', -4000, 'given', 1799157600000);
         INSERT INTO journal_entries (entry_id, merchant_id, on_day, kind, source_kind, source_id,
           created_at)
         VALUES ('jrn_00000000090000000000000000', 'mer_00000000010000000000000000', '2027-01-05',
           'credit_change', 'credit_move', 'crd_00000000090000000000000000', 1799157600000);
         INSERT INTO journal_lines (entry_id, line, account, amount_cents)
         VALUES ('jrn_00000000090000000000000000', 1, 'client_credit', 4000),
           ('jrn_00000000090000000000000000', 2, 'other_expense', -4000);",
    );
    till.put_back(&copy);
    assert_eq!(till.office.credit(BO).len(), 0);
    assert_eq!(till.office.credit_left(CY), 1_000);
}

#[test]
fn a_reward_for_a_friend_comes_once() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.mat, 1)]);
    let friend = format!(
        "INSERT INTO referrals (order_id, merchant_id, referrer_id, friend_id, reward_cents, state,
           created_at)
         VALUES ('{}', 'mer_00000000010000000000000000', 'per_00000000030000000000000000',
           'per_00000000020000000000000000', 500, 'waiting', 0);",
        order.order_id
    );
    till.office.studio.script(friend.leak());
    let copy = till.copy();
    assert!(till.office.gives_credit(CY, 500).is_ok());
    till.office.studio.script(
        "UPDATE referrals SET state = 'rewarded', move_id = (SELECT move_id FROM credit_moves);",
    );
    till.put_back(&copy);
    let waiting = "SELECT count(*) AS n FROM referrals WHERE state = 'rewarded'";
    assert_eq!(till.office.studio.count(waiting), 1);
}

/// The first one was on its way for months in the copy, did not arrive, and was made again.
#[test]
fn a_refund_that_failed_makes_room_for_the_next() {
    let till = Till::open();
    let order = till.sells(vec![line(&till.mat, 1)]);
    till.refunds(&back(&order, 0, 3_300));
    let studio = &till.office.studio;
    // Written by hand, so the books know nothing of it.
    studio.is_spoiled.set(true);
    studio.script("UPDATE refunds SET state = 'processing', created_at = 0;");
    let copy = till.copy();
    studio.script(
        "UPDATE refunds SET state = 'failed'; UPDATE orders SET state = 'paid';
         DELETE FROM refund_parts;",
    );
    till.refunds(&back(&order, 0, 3_300));
    studio.put_back(&copy, till.office.now);
    let states = "SELECT sum(state = 'failed') * 10 + sum(state = 'succeeded') AS n FROM refunds";
    assert_eq!(studio.count(states), 11);
}
