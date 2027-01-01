//! What staff do with sales, passes and memberships, in the studio that sold them.

use openmind_contract::card_readers::{CheckReader, PayAtReader, StopReader};
use openmind_contract::checkout::NoteMoneyReturned;
use openmind_contract::credit::ChangeCredit;
use openmind_contract::memberships::{
    EndMembership, FreezeMembership, KeepMembership, ResumeBilling, UnfreezeMembership, WaivePeriod,
};
use openmind_contract::passes::{
    ChangeVisits, EndPass, FreezePass, GivePass, SetPassEnd, UnfreezePass,
};
use openmind_contract::sales::{
    DropSale, GetOrder, LetBillGo, PaySale, RefundOrder, SettleDispute,
};
use openmind_core::id::Pass;
use openmind_core::money::Cents;

use super::super::booking::{Desk, EVE, GUS};
use super::super::*;
use super::{Case, EVERYONE, Scene, clients, missing, staff_command, staff_query};

/// Open bills and money that has to go back.
const BILLS: &str = r#"
  UPDATE products
  SET terms_json = '{"type":"membership","every":{"type":"months","count":1},"uses":{"type":"unlimited"},"commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null}'
  WHERE product_id = 'prd_00000000030000000000000000';
  INSERT INTO sessions (session_id, service_id, studio_id, starts_at, ends_at, local_on,
    local_time, capacity, online_capacity, state, place, version)
  SELECT 'ses_00000000050000000000000000', service_id, 'stu_00000000010000000000000000',
    0, 3600000, '2027-01-04', '09:00', 1, 0, 'finished', 'studio', 1
  FROM services LIMIT 1;
  INSERT INTO bookings (booking_id, session_id, person_id, attendance_mode, state, source,
    created_at, version)
  VALUES ('bkg_00000000050000000000000000', 'ses_00000000050000000000000000',
    'per_00000000050000000000000000', 'in_person', 'attended', 'staff', 0, 1);
  INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state, currency,
    subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at, paid_at, version)
  VALUES
    ('ord_00000000050000000000000000', 5, 'mer_00000000010000000000000000',
      'stu_00000000010000000000000000', 'per_00000000050000000000000000', 'billing',
      'awaiting_payment', 'USD', 9000, 0, 0, 0, 9000, 0, NULL, 1),
    ('ord_00000000060000000000000000', 6, 'mer_00000000010000000000000000',
      'stu_00000000010000000000000000', 'per_00000000050000000000000000', 'billing',
      'awaiting_payment', 'USD', 100, 0, 0, 0, 100, 0, NULL, 1);
  INSERT INTO booking_orders (booking_id, order_id, part)
  VALUES ('bkg_00000000050000000000000000', 'ord_00000000050000000000000000', 'whole');
  INSERT INTO order_lines (order_line_id, order_id, product_id, for_person_id, quantity,
    unit_cents, discount_cents, tax_cents, total_cents, fulfil_json)
  VALUES
    ('oln_00000000050000000000000000', 'ord_00000000050000000000000000',
      'prd_00000000010000000000000000', 'per_00000000050000000000000000', 1, 9000, 0, 0, 9000,
      '{"type":"pass"}'),
    ('oln_00000000060000000000000000', 'ord_00000000060000000000000000',
      'prd_00000000030000000000000000', 'per_00000000050000000000000000', 1, 100, 0, 0, 100,
      '{"type":"membership"}');
  INSERT INTO entitlements (entitlement_id, person_id, product_id, merchant_id, source,
    source_id, uses_granted, value_cents, starts_on, expires_on, state, created_at)
  VALUES ('pas_00000000090000000000000000', 'per_00000000050000000000000000',
    'prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'order',
    'oln_00000000050000000000000000', 1, 9000, '2027-01-01', '2027-01-31', 'active', 0);
  INSERT INTO billing_periods (membership_id, period_from_on, period_until_on, number,
    amount_cents, earned_cents, earned_until_on, order_line_id, state, attempt, next_try_at)
  VALUES ('mbr_00000000010000000000000000', '2027-01-01', '2027-02-01', 1, 100, 0,
    '2027-01-01', 'oln_00000000060000000000000000', 'due', 0, NULL);
  INSERT INTO journal_entries (entry_id, merchant_id, studio_id, on_day, kind, source_kind,
    source_id, revision, created_at)
  VALUES
    ('jrn_00000000050000000000000000', 'mer_00000000010000000000000000',
      'stu_00000000010000000000000000', '2027-01-05', 'sale', 'order',
      'ord_00000000050000000000000000', 1, 0),
    ('jrn_00000000060000000000000000', 'mer_00000000010000000000000000',
      'stu_00000000010000000000000000', '2027-01-05', 'sale', 'order',
      'ord_00000000060000000000000000', 1, 0);
  INSERT INTO journal_lines (entry_id, line, account, amount_cents, other_merchant_id)
  VALUES
    ('jrn_00000000050000000000000000', 1, 'receivable', 9000, NULL),
    ('jrn_00000000050000000000000000', 2, 'deferred_revenue', -9000, NULL),
    ('jrn_00000000060000000000000000', 1, 'receivable', 100, NULL),
    ('jrn_00000000060000000000000000', 2, 'deferred_revenue', -100, NULL);
  INSERT INTO payments (payment_id, order_id, merchant_id, tender, amount_cents,
    platform_fee_base_cents, state, attempt, idempotency_key, failure, created_at, settled_at)
  VALUES ('pay_00000000010000000000000000', 'ord_00000000010000000000000000',
    'mer_00000000010000000000000000', 'card', 100, 0, 'succeeded', 1,
    'pay_00000000010000000000000000', 'sent_back', 0, 0);
  INSERT INTO refunds (refund_id, payment_id, amount_cents, destination, state, reason,
    idempotency_key, created_at)
  VALUES ('rfd_00000000010000000000000000', 'pay_00000000010000000000000000', 100,
    'original', 'failed', 'Refunded in the Stripe dashboard',
    'rfd_00000000010000000000000000', 0);"#;

/// What Eve and Gus bought in studio 1.
pub fn scene() -> Scene {
    let desk = Desk::open();
    desk.give_pass(EVE, 5);
    desk.give_pass(GUS, 5);
    clients::buys(&desk);
    desk.classes.office.studio.script(BILLS);
    let pass = desk.passes(EVE).remove(0).pass_id;
    let mut cases = sales();
    cases.extend(passes(&pass));
    cases.extend(memberships());
    Scene {
        office: desk.classes.office,
        cases,
        who: EVERYONE,
    }
}

fn sales() -> Vec<Case> {
    let mut cases = Vec::new();
    for number in [1, 99] {
        let of_order = |case: Case| if number == 1 { case } else { missing(case) };
        let order_id = id(number);
        cases.push(of_order(staff_query(&GetOrder { order_id })));
        cases.push(of_order(staff_command(&PaySale {
            order_id: id(number),
            ..PaySale::example()
        })));
        let order_id = id(number);
        cases.push(of_order(staff_command(&DropSale { order_id })));
        cases.push(of_order(staff_command(&PayAtReader {
            order_id: id(number),
            ..PayAtReader::example()
        })));
        let order_id = id(number);
        cases.push(of_order(staff_command(&CheckReader { order_id })));
        let order_id = id(number);
        cases.push(of_order(staff_command(&StopReader { order_id })));
        cases.push(of_order(staff_command(&RefundOrder {
            order_id: id(number),
            ..RefundOrder::example()
        })));
        cases.push(of_order(staff_command(&SettleDispute {
            order_id: id(number),
            ..SettleDispute::example()
        })));
    }
    for (who, amount) in [(EVE, 500), (GUS, 500), (EVE, -500)] {
        cases.push(staff_command(&ChangeCredit {
            person_id: id(who),
            amount: Cents::new(amount).unwrap(),
            ..ChangeCredit::example()
        }));
    }
    cases.push(staff_command(&LetBillGo { order_id: id(5) }));
    cases.push(staff_command(&NoteMoneyReturned {
        payment_id: id(1),
        ..NoteMoneyReturned::example()
    }));
    cases.push(staff_command(&WaivePeriod { order_id: id(6) }));
    cases
}

fn passes(pass: &Id<Pass>) -> Vec<Case> {
    let pass_id = || pass.clone();
    vec![
        staff_command(&GivePass {
            person_id: id(EVE),
            product_id: id(1),
        }),
        staff_command(&ChangeVisits {
            pass_id: pass_id(),
            ..ChangeVisits::example()
        }),
        staff_command(&SetPassEnd {
            pass_id: pass_id(),
            ..SetPassEnd::example()
        }),
        staff_command(&FreezePass { pass_id: pass_id() }),
        staff_command(&UnfreezePass { pass_id: pass_id() }),
        staff_command(&EndPass { pass_id: pass_id() }),
    ]
}

fn memberships() -> Vec<Case> {
    let membership_id = || id(1);
    vec![
        staff_command(&FreezeMembership {
            membership_id: membership_id(),
            ..FreezeMembership::example()
        }),
        staff_command(&UnfreezeMembership {
            membership_id: membership_id(),
        }),
        staff_command(&EndMembership {
            membership_id: membership_id(),
            ..EndMembership::example()
        }),
        staff_command(&KeepMembership {
            membership_id: membership_id(),
        }),
        staff_command(&ResumeBilling {
            membership_id: membership_id(),
        }),
    ]
}
