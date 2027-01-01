//! A restore that forgets nothing that was erased, and a backup that says so too.

use futures_util::FutureExt;
use openmind_contract::erasing::{Erasures, ListErasures};
use openmind_contract::upkeep::RestoreAnswer;

use super::super::book_checks::books_agree;
use super::super::office::ANA;
use super::super::second_factor::read;
use super::back::{Back, trial_balance};
use super::*;
use crate::restore::RestoreFault;

const NOTE: &str = "erasures/per_00000000050000000000000000";

const MEMBERS: &str = "
INSERT INTO products VALUES ('prd_00000000950000000000000000',
  'mer_00000000010000000000000000', 'membership', '{\"en\":{\"name\":\"Monthly\"}}', '{}',
  'none', NULL, NULL, 1, 1, NULL);
INSERT INTO memberships (membership_id, person_id, payer_id, product_id, merchant_id, studio_id,
  state, terms_json, payment_method_id, anchor_day, started_on, next_bill_on, created_at,
  version) VALUES
  ('mbr_00000000950000000000000000', 'per_00000000050000000000000000',
   'per_00000000050000000000000000', 'prd_00000000950000000000000000',
   'mer_00000000010000000000000000', 'stu_00000000010000000000000000', 'active', '{}',
   'pmt_00000000950000000000000000', 1, '2027-01-01', '2027-02-01', 0, 1),
  ('mbr_00000000960000000000000000', 'per_00000000060000000000000000',
   'per_00000000050000000000000000', 'prd_00000000950000000000000000',
   'mer_00000000010000000000000000', 'stu_00000000010000000000000000', 'active', '{}',
   'pmt_00000000950000000000000000', 1, '2027-01-01', '2027-02-01', 0, 1);
INSERT INTO membership_freezes (membership_id, from_on, until_on, state) VALUES
  ('mbr_00000000950000000000000000', '2027-01-10', '2027-01-15', 'planned');
INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary)
VALUES ('cnt_00000000970000000000000000', 'per_00000000060000000000000000', 'email',
  'flo@example.com', 0, 1);
";

fn with_memberships() -> Back {
    let back = Back::open();
    let desk = &back.scene.desk;
    desk.give_pass(EVE, 10);
    let class = desk.class("2027-01-08", 3);
    assert!(desk.book(EVE, &class).is_ok());
    back.studio().script(MEMBERS);
    back
}

/// Settles what stands in the way before Eve is erased today.
fn settled_today() -> &'static str {
    "UPDATE memberships SET state = 'ended' WHERE membership_id =
       'mbr_00000000950000000000000000';
     UPDATE memberships SET payer_id = 'per_00000000060000000000000000'
       WHERE membership_id = 'mbr_00000000960000000000000000';
     UPDATE membership_freezes SET state = 'over' WHERE membership_id =
       'mbr_00000000950000000000000000';
     UPDATE bookings SET state = 'cancelled', hold_expires_at = NULL, cancelled_at = 0,
       version = version + 1 WHERE person_id = 'per_00000000050000000000000000';
     UPDATE entitlements SET state = 'expired' WHERE person_id =
       'per_00000000050000000000000000';"
}

fn keep_note(back: &Back) {
    back.scene.erased();
    back.run_due();
    assert!(back.shelf.kept.borrow().contains_key(NOTE));
}

#[test]
fn everything_of_eve_stays_erased_after_a_restore() {
    let back = with_memberships();
    let old = back.back_up();
    let balance = trial_balance(back.studio());
    assert_eq!(balance.iter().map(|(_, sum)| sum).sum::<i64>(), 0);
    back.studio().script(settled_today());
    back.scene.erased();
    back.scene.does_effects();
    assert!(matches!(
        back.try_to(&old, false).unwrap(),
        RestoreAnswer::Restored { .. }
    ));
    assert_eq!(trial_balance(back.studio()), balance);
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM memberships
             WHERE membership_id = 'mbr_00000000950000000000000000' AND state = 'ended'"
        ),
        1
    );
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM bookings WHERE person_id =
               'per_00000000050000000000000000' AND state = 'cancelled'
               AND hold_expires_at IS NULL AND cancelled_at IS NOT NULL"
        ),
        1
    );
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM memberships
             WHERE membership_id = 'mbr_00000000960000000000000000'
               AND payer_id = 'per_00000000060000000000000000'
               AND payment_method_id IS NULL AND billing_hold = 'no_payment_method'"
        ),
        1
    );
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM people JOIN contact_points USING (person_id)
             WHERE person_id = 'per_00000000060000000000000000' AND given_name = 'Flo'
               AND family_name = 'Ives' AND value = 'flo@example.com'"
        ),
        1
    );
    Back::let_go(back.studio(), back.office().now);
    back.scene.forgets();
    back.does_effects_on(back.studio());
    assert_eq!(
        back.studio()
            .count("SELECT count(*) AS n FROM erasure_errands"),
        0
    );
    assert_no_trace(back.studio());
}

#[test]
fn an_erased_client_stays_erased_when_today_cannot_be_read() {
    let back = Back::open();
    let old = back.back_up();
    keep_note(&back);
    back.studio()
        .script("ALTER TABLE report_emails RENAME COLUMN sent_until TO other;");
    assert!(matches!(
        back.try_to(&old, false).unwrap(),
        RestoreAnswer::Restored { .. }
    ));
    let now = back.office().now;
    back.run_errands_on(back.studio(), now);
    assert_no_trace(back.studio());
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000050000000000000000' AND state = 'erased'"
        ),
        1
    );
}

#[test]
fn an_erased_client_stays_erased_in_an_empty_new_database() {
    let back = Back::open();
    let old = back.back_up();
    keep_note(&back);
    let fresh = Studio::empty();
    assert!(matches!(
        back.restore_on(&fresh, &old, false).unwrap(),
        RestoreAnswer::Restored { .. }
    ));
    assert_eq!(
        fresh.count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000050000000000000000' AND state = 'erased'"
        ),
        1
    );
    let now = back.office().now;
    back.run_errands_on(&fresh, now);
    assert_no_trace(&fresh);
}

/// A bill for a month that Eve has not paid, of which some days are earned.
const BILL: &str = "
INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state, currency,
  subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at, version) VALUES
  ('ord_00000000970000000000000000', 97, 'mer_00000000010000000000000000',
   'stu_00000000010000000000000000', 'per_00000000050000000000000000', 'billing',
   'awaiting_payment', 'USD', 10000, 0, 0, 0, 10000, 0, 1);
INSERT INTO order_lines (order_line_id, order_id, product_id, quantity, unit_cents,
  discount_cents, tax_cents, total_cents, fulfil_json) VALUES
  ('orl_00000000970000000000000000', 'ord_00000000970000000000000000',
   'prd_00000000950000000000000000', 1, 10000, 0, 0, 10000, '{}');
INSERT INTO billing_periods (membership_id, period_from_on, period_until_on, number,
  amount_cents, earned_cents, earned_until_on, order_line_id, state) VALUES
  ('mbr_00000000950000000000000000', '2027-01-01', '2027-02-01', 1, 10000, 3000, '2027-01-10',
   'orl_00000000970000000000000000', 'due');
INSERT INTO journal_entries (entry_id, merchant_id, studio_id, on_day, kind, source_kind,
  source_id, created_at) VALUES ('jrn_00000000970000000000000000',
  'mer_00000000010000000000000000', 'stu_00000000010000000000000000', '2027-01-01', 'sale',
  'order', 'ord_00000000970000000000000000', 0);
INSERT INTO journal_lines (entry_id, line, account, amount_cents) VALUES
  ('jrn_00000000970000000000000000', 1, 'receivable', 10000),
  ('jrn_00000000970000000000000000', 2, 'deferred_revenue', -7000),
  ('jrn_00000000970000000000000000', 3, 'revenue_memberships', -3000);
";

/// It was let go of today, before she was erased.
const LET_GO: &str = "
UPDATE orders SET state = 'void' WHERE order_id = 'ord_00000000970000000000000000';
UPDATE billing_periods SET state = 'waived', amount_cents = 0, earned_cents = 0
  WHERE membership_id = 'mbr_00000000950000000000000000';
INSERT INTO journal_entries (entry_id, merchant_id, studio_id, on_day, kind, source_kind,
  source_id, reverses, created_at) VALUES ('jrn_00000000980000000000000000',
  'mer_00000000010000000000000000', 'stu_00000000010000000000000000', '2027-01-05', 'reversal',
  'order', 'ord_00000000970000000000000000', 'jrn_00000000970000000000000000', 0);
INSERT INTO journal_lines (entry_id, line, account, amount_cents) VALUES
  ('jrn_00000000980000000000000000', 1, 'receivable', -10000),
  ('jrn_00000000980000000000000000', 2, 'deferred_revenue', 7000),
  ('jrn_00000000980000000000000000', 3, 'revenue_memberships', 3000);
";

fn with_unpaid_bill() -> (Back, Id<openmind_core::id::Backup>) {
    let back = Back::open();
    back.studio().script(MEMBERS);
    back.studio().script(BILL);
    books_agree(back.studio());
    let old = back.back_up();
    back.studio().script(settled_today());
    back.studio().script(LET_GO);
    keep_note(&back);
    (back, old)
}

/// Nobody owes it any more, and it is no income.
fn bill_is_gone(studio: &Studio) {
    books_agree(studio);
    assert_eq!(
        studio.count(
            "SELECT coalesce(sum(amount_cents), 0) AS n FROM journal_lines
             WHERE account IN ('revenue_memberships', 'breakage_income')"
        ),
        0
    );
    assert_eq!(
        studio.count(
            "SELECT count(*) AS n FROM orders JOIN order_lines USING (order_id)
               JOIN billing_periods AS b USING (order_line_id)
             WHERE order_id = 'ord_00000000970000000000000000' AND orders.state = 'void'
               AND b.state = 'waived' AND b.amount_cents = 0"
        ),
        1
    );
}

#[test]
fn the_books_agree_after_a_restore_with_a_bill_she_owed() {
    let (back, old) = with_unpaid_bill();
    assert!(back.try_to(&old, false).is_ok());
    bill_is_gone(back.studio());
}

#[test]
fn the_books_agree_in_an_empty_new_database_with_a_bill_she_owed() {
    let (back, old) = with_unpaid_bill();
    let fresh = Studio::empty();
    assert!(back.restore_on(&fresh, &old, false).is_ok());
    bill_is_gone(&fresh);
}

#[test]
fn the_books_agree_after_the_night_erases_her_again_with_a_bill_she_owed() {
    let (back, old) = with_unpaid_bill();
    let fresh = Studio::empty();
    back.restore_direct(back.studio(), &fresh, &old);
    fresh.script(
        "DELETE FROM erased_marks; DELETE FROM erasure_errands; DELETE FROM erasures;
         INSERT INTO jobs (job, next_at) VALUES
           ('back_up', 0), ('try_backup', 4102444800000), ('bill_memberships', 4102444800000),
           ('earn_memberships', 4102444800000)
         ON CONFLICT (job) DO UPDATE SET next_at = excluded.next_at;",
    );
    let later = "2027-01-06T14:00:00Z".parse::<Timestamp>().unwrap();
    back.run_due_on(&fresh, later);
    bill_is_gone(&fresh);
}

#[test]
fn a_note_that_does_not_open_still_erases() {
    let back = Back::open();
    let old = back.back_up();
    back.shelf
        .kept
        .borrow_mut()
        .insert(NOTE.to_owned(), vec![1, 2, 3]);
    assert!(matches!(
        back.try_to(&old, false).unwrap(),
        RestoreAnswer::Restored { .. }
    ));
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000050000000000000000' AND state = 'erased'
               AND given_name = 'Erased client'"
        ),
        1
    );
    let now = back.office().now;
    back.run_errands_on(back.studio(), now);
    assert_no_trace(back.studio());
}

#[test]
fn a_restore_is_refused_when_the_bucket_does_not_answer() {
    let back = Back::open();
    let old = back.back_up();
    keep_note(&back);
    let manifest = Back::parts_in(back.studio(), &old);
    back.shelf
        .fails_after
        .set(Some(3_u32.saturating_add(2_u32.saturating_mul(manifest))));
    let refused = back.try_to(&old, false);
    assert!(
        matches!(refused, Err(RestoreFault::Service(_))),
        "{refused:?}"
    );
    back.shelf.fails_after.set(None);
    assert_eq!(back.studio().count("SELECT count(*) AS n FROM erasures"), 1);
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000050000000000000000' AND state = 'erased'"
        ),
        1
    );
}

#[test]
fn set_back_without_us_the_nightly_backup_erases_her_again() {
    let back = Back::open();
    let old = back.back_up();
    keep_note(&back);
    let fresh = Studio::empty();
    back.restore_direct(back.studio(), &fresh, &old);
    fresh.script("DELETE FROM erased_marks; DELETE FROM erasure_errands; DELETE FROM erasures;");
    assert_no_erasure(&fresh);
    fresh.script(
        "INSERT INTO jobs (job, next_at) VALUES
           ('back_up', 0), ('try_backup', 4102444800000)
         ON CONFLICT (job) DO UPDATE SET next_at = excluded.next_at;",
    );
    let before = back.backup_ids();
    let later = "2027-01-06T14:00:00Z".parse::<Timestamp>().unwrap();
    back.run_due_on(&fresh, later);
    assert_eq!(
        fresh.count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000050000000000000000' AND state = 'erased'"
        ),
        1
    );
    let after = back.backup_ids();
    let new_id = after.difference(&before).next().unwrap().clone();
    let new_id: openmind_core::id::Id<openmind_core::id::Backup> = new_id.parse().unwrap();
    let again = Studio::empty();
    back.restore_direct(&fresh, &again, &new_id);
    assert_eq!(
        again.count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000050000000000000000' AND state = 'erased'"
        ),
        1
    );
    back.run_errands_on(&again, later);
    assert_no_trace(&again);
}

fn assert_no_erasure(studio: &Studio) {
    assert_eq!(studio.count("SELECT count(*) AS n FROM erasures"), 0);
    assert_eq!(
        studio.count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000050000000000000000' AND given_name = 'Eve'"
        ),
        1
    );
}

#[test]
fn the_note_is_written_once_and_tried_again_after_a_fault() {
    let back = Back::open();
    back.studio().script(
        "INSERT INTO jobs (job, next_at) VALUES
           ('back_up', 4102444800000), ('try_backup', 4102444800000)
         ON CONFLICT (job) DO UPDATE SET next_at = excluded.next_at;",
    );
    back.scene.erased();
    let list = |back: &Back| -> Erasures { read(back.office().look::<ListErasures>(ANA)) };
    assert!(!list(&back).items[0].is_kept);
    back.shelf.fails_after.set(Some(0));
    back.run_due();
    assert!(!list(&back).items[0].is_kept);
    assert!(!back.shelf.kept.borrow().contains_key(NOTE));
    back.shelf.fails_after.set(None);
    // It waits a while after a fault.
    back.studio()
        .script("UPDATE jobs SET next_at = 0 WHERE job = 'note_erased'");
    back.run_due();
    assert!(list(&back).items[0].is_kept);
    let once = back.shelf.kept.borrow().get(NOTE).cloned().unwrap();
    back.run_due();
    let twice = back.shelf.kept.borrow().get(NOTE).cloned().unwrap();
    assert_eq!(once, twice);
    assert!(list(&back).items[0].is_kept);
}

#[test]
fn a_merged_pair_is_erased_after_a_restore_where_they_were_two() {
    let back = Back::open();
    let old = back.back_up();
    back.studio().script(
        "UPDATE people SET state = 'merged', merged_into = 'per_00000000050000000000000000'
         WHERE person_id = 'per_00000000060000000000000000';",
    );
    back.scene.erased();
    assert!(matches!(
        back.try_to(&old, false).unwrap(),
        RestoreAnswer::Restored { .. }
    ));
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM people WHERE person_id IN (
               'per_00000000050000000000000000', 'per_00000000060000000000000000')
               AND state = 'erased' AND given_name = 'Erased client'
               AND family_name = '' AND born_on IS NULL"
        ),
        2
    );
    let now = back.office().now;
    back.run_errands_on(back.studio(), now);
    assert_no_trace(back.studio());
}

#[test]
fn a_merged_pair_is_erased_after_a_restore_where_they_were_joined() {
    let back = Back::open();
    back.studio().script(
        "UPDATE people SET state = 'merged', merged_into = 'per_00000000050000000000000000'
         WHERE person_id = 'per_00000000060000000000000000';",
    );
    let old = back.back_up();
    back.scene.erased();
    assert!(matches!(
        back.try_to(&old, false).unwrap(),
        RestoreAnswer::Restored { .. }
    ));
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000060000000000000000' AND state = 'merged'
               AND merged_into = 'per_00000000050000000000000000'
               AND given_name = 'Erased client' AND family_name = '' AND born_on IS NULL"
        ),
        1
    );
    assert_eq!(
        back.studio().count(
            "SELECT count(*) AS n FROM people WHERE person_id =
               'per_00000000050000000000000000' AND state = 'erased'"
        ),
        1
    );
    let now = back.office().now;
    back.run_errands_on(back.studio(), now);
    assert_no_trace(back.studio());
}

#[test]
fn a_nightly_backup_forgets_what_an_import_staged_without_missing_notes() {
    let back = Back::open();
    back.scene.erased();
    back.studio().script(
        "INSERT INTO import_rows (import_id, part, outside_id, who, record_json,
           record_hash, troubles_json, verdict, sort, round, our_id, made)
         VALUES ('imp_00000000010000000000000000', 'people', 'OLD-9', 'OLD-9',
           '{\"person_id\":\"OLD-9\",\"email\":\"eve@example.com\",\"given_name\":\"Eve\",\"family_name\":\"Marsh\"}',
           'h9', '[]', 'create', '9', 1, NULL, 0);",
    );
    assert_eq!(
        back.studio().count("SELECT count(*) AS n FROM import_rows"),
        1
    );
    let done = back.with(|tools, ask| crate::erasing::notes::put_back(tools, ask).now_or_never());
    done.unwrap().unwrap();
    assert_eq!(
        back.studio().count("SELECT count(*) AS n FROM import_rows"),
        0
    );
}
