//! Tests for the rules mended after review.

use std::cell::RefCell;

use async_trait::async_trait;
use jiff::civil::{Date, date};
use jiff::{SignedDuration, ToSpan};
use openmind_core::money::Cents;
use openmind_ports::database::SqlValue;

use super::more::*;
use super::*;
use crate::book::rows::text;
use crate::invoice::Meter;
use crate::month::Month;
use crate::overdue::Standing;
use crate::run::{HostFault, Hosted};
use crate::usage::{Meters, UsageFault, days_to_read, read_usage};

#[derive(Clone, Copy)]
pub(super) struct InvoiceInsert<'a> {
    pub(super) id: &'a str,
    pub(super) month: &'a str,
    pub(super) state: &'a str,
    pub(super) due_on: Option<jiff::civil::Date>,
    pub(super) lines_json: &'a str,
}

pub(super) fn insert_invoice(book: &Book<Sqlite>, inv: InvoiceInsert<'_>) {
    book.database()
        .transact(|tx| {
            tx.run(
                "INSERT INTO invoices
                 (invoice_id, account_id, month, state, cost_cents, total_cents,
                  lines_json, made_at, due_on)
                 VALUES (?, ?, ?, ?, 0, 100, ?, ?, ?)",
                &[
                    text(inv.id),
                    ACCOUNT.into(),
                    text(inv.month),
                    text(inv.state),
                    text(inv.lines_json),
                    NOW.as_millisecond().into(),
                    inv.due_on
                        .map_or(SqlValue::Null, |day| text(&format!("{day}"))),
                ],
            )
        })
        .unwrap();
}

#[test]
fn a_day_is_read_only_with_both_provider_meters_for_each_lived_instance() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    let day = date(2027, 1, 2);
    assert!(!book.is_day_read(day).unwrap());
    book.write_usage_day(day, &[(id.clone(), Meter::Requests, 0)])
        .unwrap();
    book.write_usage_day(day, &[(id.clone(), Meter::Sms, 5)])
        .unwrap();
    assert!(!book.is_day_read(day).unwrap());
    book.write_usage_day(day, &[(id.clone(), Meter::FileMb, 0)])
        .unwrap();
    assert!(book.is_day_read(day).unwrap());
    assert!(book.is_day_read(date(1969, 12, 31)).unwrap());
}

#[test]
fn one_other_meter_does_not_make_a_day_read_for_an_invoice() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    let month = Month::parse("2027-01").unwrap();
    book.write_usage_day(date(2027, 1, 2), &[(id, Meter::Sms, 1)])
        .unwrap();
    let month_now = day_midday(date(2027, 2, 2));
    assert_eq!(
        book.draft_invoices(month, &FreshIds, OPERATOR, month_now),
        Err(BookFault::Refused(Refusal::UseNotRead))
    );
}

#[test]
fn put_usage_refuses_a_future_day_and_writes_none_of_the_batch() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    let today = date(2027, 2, 1);
    let now = day_midday(today);
    let write = |day| UsageWrite {
        instance_id: id.clone(),
        on_day: day,
        meter: Meter::Requests,
        amount: 3,
    };
    let tomorrow = date(2027, 2, 2);
    assert_eq!(
        book.put_usage(&[write(today), write(tomorrow)], OPERATOR, now),
        Err(BookFault::Refused(Refusal::NotAllowed))
    );
    assert_eq!(book.usage_rows(None).unwrap(), Vec::new());
    assert_eq!(book.put_usage(&[write(today)], OPERATOR, now), Ok(()));
    assert_eq!(book.usage_rows(None).unwrap().len(), 1);
}

#[test]
fn rows_alone_do_not_bill_an_account_whose_instance_did_not_live_then() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    begin(&book, &id, Kind::Suspend, NOW).unwrap();
    drive(&book, &platform, &clock);
    begin(&book, &id, Kind::Delete, NOW).unwrap();
    drive(&book, &platform, &clock);
    let day_lived = date(1970, 1, 1);
    assert_eq!(book.usage_instances(day_lived).unwrap().len(), 1);
    assert_eq!(book.usage_instances(date(1970, 1, 2)).unwrap().len(), 0);
    let month = Month::parse("2027-01").unwrap();
    book.write_usage_day(
        date(2027, 1, 2),
        &[(id.clone(), Meter::Requests, 3), (id, Meter::FileMb, 0)],
    )
    .unwrap();
    let report = book
        .draft_invoices(month, &FreshIds, OPERATOR, day_midday(date(2027, 2, 2)))
        .unwrap();
    assert_eq!(report.invoices, Vec::new());
    assert_eq!(report.faults, Vec::new());
}

#[test]
fn rates_refuse_a_day_that_an_invoice_already_covers_or_a_later_month() {
    let (book, _, _, _) = running();
    let rate = |kind, day, meter| RateWrite {
        kind,
        meter,
        from_on: day,
        micros_per_thousand: 1_000,
    };
    let price = crate::book::RateKind::Price;
    book.set_rate(
        &rate(price, date(2026, 1, 1), Meter::Requests),
        OPERATOR,
        NOW,
    )
    .unwrap();
    book.set_monthly(date(2026, 1, 1), Cents::new(100).unwrap(), OPERATOR, NOW)
        .unwrap();
    insert_invoice(
        &book,
        InvoiceInsert {
            id: "inv_1",
            month: "2027-01",
            state: "draft",
            due_on: None,
            lines_json: "[]",
        },
    );
    let billed = Err(BookFault::Refused(Refusal::AlreadyBilled));
    for day in [date(2027, 1, 15), date(2026, 12, 15)] {
        assert_eq!(
            book.set_rate(&rate(price, day, Meter::Requests), OPERATOR, NOW),
            billed
        );
    }
    assert_eq!(
        book.set_rate(
            &rate(price, date(2027, 2, 1), Meter::Requests),
            OPERATOR,
            NOW
        ),
        Ok(())
    );
    let monthly = |day| book.set_monthly(day, Cents::new(100).unwrap(), OPERATOR, NOW);
    assert_eq!(monthly(date(2027, 1, 1)), billed);
    assert_eq!(monthly(date(2027, 2, 1)), Ok(()));
}

#[test]
fn a_monthly_amount_can_be_set_when_none_was_in_force_for_that_day() {
    let (book, _, _, _) = running_with_sent_invoice(date(2027, 1, 31));
    let amount = Cents::new(100).unwrap();
    assert_eq!(
        book.set_monthly(date(2027, 1, 15), amount, OPERATOR, NOW),
        Ok(())
    );
    assert_eq!(
        book.set_monthly(date(2027, 1, 20), amount, OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::AlreadyBilled))
    );
}

#[test]
fn an_invoice_gives_its_lines_as_json_and_refuses_broken_ones() {
    let (book, _, _, _) = running();
    let lines = r#"[{"meter":"requests","amount":3,"price":1}]"#;
    insert_invoice(
        &book,
        InvoiceInsert {
            id: "inv_ok",
            month: "2027-01",
            state: "draft",
            due_on: None,
            lines_json: lines,
        },
    );
    let rows = book.invoices(None).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].lines.len(), 1);
    assert_eq!(rows[0].lines[0].amount, 3);
    assert_eq!(rows[0].lines[0].price, Cents::new(1).unwrap());
    insert_invoice(
        &book,
        InvoiceInsert {
            id: "inv_bad",
            month: "2027-02",
            state: "draft",
            due_on: None,
            lines_json: "not json",
        },
    );
    assert_eq!(
        book.invoices(Some(Month::parse("2027-02").unwrap())),
        Err(BookFault::Database(DbFault::Corrupt {
            column: "lines_json"
        }))
    );
}

#[test]
fn a_reported_release_the_book_does_not_know_is_stored() {
    let (book, id, _, clock) = running();
    let unknown = release("9.9.9");
    let look = HealthLook {
        release: Some(&unknown),
        trouble: None,
        set_up_seen_at: None,
        has_heard: true,
        moving: None,
        is_door_published_open: false,
    };
    book.record_health(&id, clock.now(), look).unwrap();
    let rows = book.health().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].release, Some(unknown));
}

#[test]
fn twenty_faulting_probes_do_not_hide_the_rest() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let mut ids = Vec::new();
    for index in 1..=21_u32 {
        let name = format!("studio-{index:02}");
        ids.push(add_in_ring(&book, ACCOUNT, &name, "1.0.0", 1));
    }
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    for index in 1..=20_u32 {
        platform
            .probe_fails
            .borrow_mut()
            .insert(format!("studio-{index:02}"));
    }
    look(&book, &platform, &clock);
    assert_eq!(book.health().unwrap().len(), 20);
    assert!(
        book.health()
            .unwrap()
            .iter()
            .all(|row| row.trouble == Some(crate::health::Trouble::NoAnswer))
    );
    look(&book, &platform, &clock);
    let rows = book.health().unwrap();
    assert_eq!(rows.len(), 21);
    let last = ids[20].clone();
    let row = rows.iter().find(|row| row.instance_id == last).unwrap();
    assert_eq!(row.trouble, None);
}

#[test]
fn a_failed_upgrade_stops_rollout_and_carry_on_tries_again() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_from(&book, "1.0.0", "1.0.0", false);
    let id = add_in_ring(&book, ACCOUNT, "carry-yoga", "1.0.0", 0);
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    offer_from(&book, "2.0.0", "1.0.0", false);
    platform.ill.borrow_mut().insert("2.0.0".to_owned());
    book.begin_rollout(&release("2.0.0"), OPERATOR, clock.now())
        .unwrap();
    look(&book, &platform, &clock);
    book.roll(&FreshIds, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    book.roll(&FreshIds, clock.now()).unwrap();
    assert_eq!(
        book.rollout_view().unwrap().unwrap().rollout.state,
        crate::rollout::RolloutState::Stopped
    );
    let later = clock
        .now()
        .checked_add(SignedDuration::from_mins(1))
        .unwrap();
    book.carry_on(&release("2.0.0"), OPERATOR, later).unwrap();
    assert_eq!(
        book.rollout_view().unwrap().unwrap().rollout.state,
        crate::rollout::RolloutState::Running
    );
    let before = book.operations(&id).unwrap().len();
    book.roll(&FreshIds, later).unwrap();
    assert!(book.operations(&id).unwrap().len() > before);
    clock.pass(later.duration_since(clock.now()));
    drive(&book, &platform, &clock);
    book.roll(&FreshIds, clock.now()).unwrap();
    assert_eq!(
        book.rollout_view().unwrap().unwrap().rollout.state,
        crate::rollout::RolloutState::Stopped
    );
}

#[test]
fn left_behind_lists_9_0_0_against_10_0_0_as_too_old() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_from(&book, "9.0.0", "9.0.0", false);
    let id = add_in_ring(&book, ACCOUNT, "old-yoga", "9.0.0", 0);
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    offer_from(&book, "10.0.0", "10.0.0", false);
    book.begin_rollout(&release("10.0.0"), OPERATOR, clock.now())
        .unwrap();
    let view = book.rollout_view().unwrap().unwrap();
    assert_eq!(view.left_behind.len(), 1);
    assert_eq!(view.left_behind[0].instance_id, id);
    assert_eq!(
        view.left_behind[0].reason,
        crate::rollout::LeftBehindReason::TooOld
    );
    book.roll(&FreshIds, clock.now()).unwrap();
    assert_eq!(
        book.operations(&id)
            .unwrap()
            .iter()
            .filter(|row| matches!(row.operation.kind, Kind::Upgrade { .. }))
            .count(),
        0
    );
}

#[test]
fn a_roll_back_after_the_rollout_began_is_held_back() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_from(&book, "1.0.0", "1.0.0", false);
    offer_from(&book, "2.0.0", "1.0.0", false);
    offer_from(&book, "3.0.0", "1.0.0", false);
    let id = add_in_ring(&book, ACCOUNT, "back-yoga", "1.0.0", 0);
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    drive(&book, &platform, &clock);
    book.begin_rollout(&release("3.0.0"), OPERATOR, clock.now())
        .unwrap();
    clock.pass(SignedDuration::from_secs(1));
    begin(
        &book,
        &id,
        Kind::RollBack {
            to: release("1.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    drive(&book, &platform, &clock);
    assert_eq!(
        book.instance(&id).unwrap().unwrap().release,
        Some(release("1.0.0"))
    );
    let view = book.rollout_view().unwrap().unwrap();
    assert_eq!(view.left_behind.len(), 1);
    assert_eq!(
        view.left_behind[0].reason,
        crate::rollout::LeftBehindReason::RolledBack
    );
    let before = book.operations(&id).unwrap().len();
    book.roll(&FreshIds, clock.now()).unwrap();
    assert_eq!(book.operations(&id).unwrap().len(), before);
}

#[test]
fn a_busy_instance_leaves_read_only_for_the_next_sweep() {
    let due = date(2027, 1, 31);
    let (book, id, platform, _) = running_with_sent_invoice(due);
    let day21 = due.checked_add(21.days()).unwrap();
    let at = day_midday(day21);
    book.set_door(&id, Door::Open, OPERATOR, at).unwrap();
    offer_from(&book, "2.0.0", "1.0.0", false);
    begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        at,
    )
    .unwrap();
    let report = book.overdue(&FreshIds, at).unwrap();
    assert!(!report.changed);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
    assert_eq!(book.accounts().unwrap()[0].standing, Standing::Paid);
    let clock = SetClock::at(at);
    drive(&book, &platform, &clock);
    let report = book.overdue(&FreshIds, at).unwrap();
    assert!(report.changed);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::ReadOnly);
}

#[test]
fn a_busy_instance_leaves_suspend_for_the_next_sweep() {
    let due = date(2027, 1, 31);
    let (book, id, platform, _) = running_with_sent_invoice(due);
    let day60 = due.checked_add(60.days()).unwrap();
    let at = day_midday(day60);
    book.set_door(&id, Door::ReadOnly, OPERATOR, at).unwrap();
    offer_from(&book, "2.0.0", "1.0.0", false);
    begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        at,
    )
    .unwrap();
    let report = book.overdue(&FreshIds, at).unwrap();
    assert!(!report.changed);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::ReadOnly);
    assert_eq!(book.accounts().unwrap()[0].standing, Standing::Paid);
    let clock = SetClock::at(at);
    drive(&book, &platform, &clock);
    let report = book.overdue(&FreshIds, at).unwrap();
    assert_eq!(report.began, 1);
    drive(&book, &platform, &clock);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
}

#[test]
fn a_door_closed_by_payment_begins_resume_before_read_only() {
    let due = date(2027, 1, 31);
    let (book, id, platform, _) = running_with_sent_invoice(due);
    let ids = FreshIds;
    let day60 = due.checked_add(60.days()).unwrap();
    let at60 = day_midday(day60);
    book.overdue(&ids, at60).unwrap();
    let clock60 = SetClock::at(at60);
    drive(&book, &platform, &clock60);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
    let day61 = due.checked_add(61.days()).unwrap();
    let new_due = due.checked_add(31.days()).unwrap();
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE invoices SET due_on = ? WHERE invoice_id = 'inv_1'",
                &[text(&format!("{new_due}"))],
            )
        })
        .unwrap();
    let at61 = day_midday(day61);
    let report = book.overdue(&ids, at61).unwrap();
    assert_eq!(report.began, 1);
    let clock61 = SetClock::at(at61);
    drive(&book, &platform, &clock61);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
    let report = book.overdue(&ids, at61).unwrap();
    assert!(report.changed);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::ReadOnly);
}

#[test]
fn a_door_closed_by_an_operator_stays_closed() {
    let due = date(2027, 1, 31);
    let (book, id, platform, clock) = running_with_sent_invoice(due);
    begin(&book, &id, Kind::Suspend, NOW).unwrap();
    drive(&book, &platform, &clock);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
    let day21 = due.checked_add(21.days()).unwrap();
    let report = book.overdue(&FreshIds, day_midday(day21)).unwrap();
    assert_eq!(report.began, 0);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
    assert_eq!(book.accounts().unwrap()[0].standing, Standing::ReadOnly);
}

#[test]
fn notices_count_only_for_the_invoice_that_decides_and_only_when_sent() {
    let due = date(2026, 12, 1);
    let (book, _, _, _) = running_with_sent_invoice(due);
    for _ in 0..3 {
        book.add_notice(ACCOUNT, "inv_1", OPERATOR, NOW).unwrap();
    }
    book.mark_invoice_paid("inv_1", OPERATOR, NOW).unwrap();
    let today = date(2027, 2, 1);
    let due_new = today.checked_sub(150.days()).unwrap();
    insert_invoice(
        &book,
        InvoiceInsert {
            id: "inv_2",
            month: "2027-02",
            state: "sent",
            due_on: Some(due_new),
            lines_json: "[]",
        },
    );
    let accounts = book.accounts_on(today).unwrap();
    assert_eq!(accounts[0].standing, Standing::Suspended);
    for _ in 0..3 {
        book.add_notice(ACCOUNT, "inv_2", OPERATOR, NOW).unwrap();
    }
    let accounts = book.accounts_on(today).unwrap();
    assert_eq!(accounts[0].standing, Standing::MayBeDeleted);
    assert_eq!(
        book.add_notice(ACCOUNT, "inv_1", OPERATOR, NOW),
        Err(BookFault::Refused(Refusal::NotAllowed))
    );
}

#[test]
fn the_whole_way_from_use_to_draft_sent_suspended_paid_and_open() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    set_terms(&book);
    let month = Month::parse("2027-01").unwrap();
    mark_every_day(&book, month, &id);
    book.write_usage_day(date(2027, 1, 2), &[(id.clone(), Meter::Requests, 1_000)])
        .unwrap();
    let now = day_midday(date(2027, 2, 2));
    let report = book
        .draft_invoices(month, &FreshIds, OPERATOR, now)
        .unwrap();
    assert_eq!(report.faults, []);
    assert_eq!(report.invoices.len(), 1);
    let invoice_id = report.invoices[0].invoice_id.clone();
    assert_eq!(report.invoices[0].state, InvoiceState::Draft);
    let due = date(2027, 2, 2);
    let sent = book.send_invoice(&invoice_id, due, OPERATOR, now).unwrap();
    assert_eq!(sent.state, InvoiceState::Sent);
    book.add_notice(ACCOUNT, &invoice_id, OPERATOR, now)
        .unwrap();
    book.add_notice(ACCOUNT, &invoice_id, OPERATOR, now)
        .unwrap();
    let day60 = due.checked_add(60.days()).unwrap();
    let at60 = day_midday(day60);
    let report = book.overdue(&FreshIds, at60).unwrap();
    assert_eq!(report.began, 1);
    let clock60 = SetClock::at(at60);
    drive(&book, &platform, &clock60);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
    book.mark_invoice_paid(&invoice_id, OPERATOR, at60).unwrap();
    let day61 = due.checked_add(61.days()).unwrap();
    let at61 = day_midday(day61);
    let report = book.overdue(&FreshIds, at61).unwrap();
    assert_eq!(report.began, 1);
    let clock61 = SetClock::at(at61);
    drive(&book, &platform, &clock61);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
}

#[test]
fn an_operator_row_for_a_future_day_changes_nothing() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    let today = date(2027, 2, 1);
    let before = book.unread_days(today).unwrap();
    book.database()
        .transact(|tx| {
            tx.run(
                "INSERT INTO usage_days (instance_id, on_day, meter, amount)
                 VALUES (?, '2027-02-02', 'requests', 5)",
                &[text(&id)],
            )
        })
        .unwrap();
    let after = book.unread_days(today).unwrap();
    assert_eq!(before, after);
    assert_eq!(
        days_to_read(today, None, &before),
        days_to_read(today, None, &after)
    );
    assert!(!days_to_read(today, None, &after).contains(&date(2027, 2, 2)));
}

/// Meters of which one day does not answer.
struct OneBadDay {
    bad: Option<Date>,
    asked: RefCell<Vec<Date>>,
}

#[async_trait(?Send)]
impl Meters for OneBadDay {
    async fn day(
        &self,
        instances: &[(String, String)],
        on: Date,
    ) -> Hosted<Vec<(String, Meter, u64)>> {
        self.asked.borrow_mut().push(on);
        if self.bad == Some(on) {
            return Err(HostFault::Later);
        }
        Ok(instances
            .iter()
            .map(|(script, _)| (script.clone(), Meter::Requests, 7))
            .collect())
    }
}

#[test]
fn a_day_that_faults_stops_no_other_day_and_is_read_by_the_next_sweep() {
    let (book, _, _, _) = running();
    let clock = SetClock::at(day_midday(date(2027, 2, 1)));
    let bad = date(2027, 1, 2);
    let mut meters = OneBadDay {
        bad: Some(bad),
        asked: RefCell::default(),
    };
    let first = read_usage(&book, &meters, &clock).now_or_never().unwrap();
    assert_eq!(first, Err(UsageFault::Host(HostFault::Later)));
    assert_eq!(meters.asked.borrow().len(), 9);
    assert!(!book.is_day_read(bad).unwrap());
    assert!(book.is_day_read(date(2027, 1, 31)).unwrap());
    meters.bad = None;
    let second = read_usage(&book, &meters, &clock).now_or_never().unwrap();
    assert_eq!(second, Ok(()));
    assert!(book.is_day_read(bad).unwrap());
    let asked = meters.asked.borrow().len();
    let third = read_usage(&book, &meters, &clock).now_or_never().unwrap();
    assert_eq!(third, Ok(()));
    assert_eq!(meters.asked.borrow().len(), asked);
}
