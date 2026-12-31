//! Rollout by rings, a month's invoice, and doors that follow unpaid bills.

use futures_util::FutureExt;
use jiff::ToSpan;
use jiff::civil::date;
use openmind_core::money::Cents;

use super::*;
use crate::health::watch;
use crate::month::{Month, midnight};

pub(super) fn offer_from<D: Database>(
    book: &Book<D>,
    version: &str,
    upgrades_from: &str,
    is_security: bool,
) {
    let mut made = info(version, upgrades_from, &format!("sum-{version}"));
    made.is_security = is_security;
    book.add_release(&made, OPERATOR, NOW).unwrap();
    book.offer(&release(version), OPERATOR, NOW).unwrap();
}

pub(super) fn add_in_ring<D: Database>(
    book: &Book<D>,
    account: &str,
    name: &str,
    version: &str,
    ring: u8,
) -> String {
    let new = NewInstance {
        account_id: account.to_owned(),
        name: name.to_owned(),
        ring,
        release: release(version),
    };
    book.make_instance(&FreshIds, &new, OPERATOR, NOW).unwrap()
}

pub(super) fn look(book: &Book<Sqlite>, platform: &Platform, clock: &SetClock) {
    watch(book, platform, clock)
        .now_or_never()
        .unwrap()
        .unwrap();
}

pub(super) fn a_day_later(book: &Book<Sqlite>, platform: &Platform, clock: &SetClock) {
    let ids = FreshIds;
    clock.pass(SignedDuration::from_mins(16));
    look(book, platform, clock);
    clock.pass(
        SignedDuration::from_hours(24)
            .checked_sub(SignedDuration::from_mins(16))
            .unwrap(),
    );
    look(book, platform, clock);
    book.roll(&ids, clock.now()).unwrap();
    drive(book, platform, clock);
}

#[test]
fn a_rollout_watches_its_rings_one_day_at_a_time() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_from(&book, "1.0.0", "1.0.0", false);
    let names = ["ring-zero", "ring-one", "ring-two", "ring-three"];
    let mut ids = Vec::new();
    for (ring, name) in names.iter().enumerate() {
        let ring = u8::try_from(ring).unwrap();
        ids.push(add_in_ring(&book, ACCOUNT, name, "1.0.0", ring));
    }
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    offer_from(&book, "2.0.0", "1.0.0", false);
    book.begin_rollout(&release("2.0.0"), OPERATOR, clock.now())
        .unwrap();
    look(&book, &platform, &clock);
    book.roll(&FreshIds, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    assert_eq!(book.rollout_view().unwrap().unwrap().rollout.ring, 0);
    for expected in 1..=3_u8 {
        a_day_later(&book, &platform, &clock);
        assert_eq!(book.rollout_view().unwrap().unwrap().rollout.ring, expected);
    }
    a_day_later(&book, &platform, &clock);
    let final_view = book.rollout_view().unwrap().unwrap();
    assert_eq!(final_view.rollout.state, crate::rollout::RolloutState::Done);
    for id in ids {
        assert_eq!(
            book.instance(&id).unwrap().unwrap().release,
            Some(release("2.0.0"))
        );
    }
}

#[test]
fn a_release_that_does_not_come_up_is_put_back_and_stops_the_ring_after() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_from(&book, "1.0.0", "1.0.0", false);
    let good = add_in_ring(&book, ACCOUNT, "ring-zero", "1.0.0", 0);
    let bad = add_in_ring(&book, ACCOUNT, "ring-one", "1.0.0", 1);
    let after = add_in_ring(&book, ACCOUNT, "ring-two", "1.0.0", 2);
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    offer_from(&book, "2.0.0", "1.0.0", false);
    platform
        .ill_scripts
        .borrow_mut()
        .insert("ring-one".to_owned());
    book.begin_rollout(&release("2.0.0"), OPERATOR, clock.now())
        .unwrap();
    look(&book, &platform, &clock);
    book.roll(&FreshIds, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    a_day_later(&book, &platform, &clock);
    assert_eq!(
        book.instance(&good).unwrap().unwrap().release,
        Some(release("2.0.0"))
    );
    assert_eq!(
        book.instance(&bad).unwrap().unwrap().release,
        Some(release("1.0.0"))
    );
    a_day_later(&book, &platform, &clock);
    let view = book.rollout_view().unwrap().unwrap();
    assert_eq!(view.rollout.state, crate::rollout::RolloutState::Stopped);
    assert_eq!(
        book.instance(&after).unwrap().unwrap().release,
        Some(release("1.0.0"))
    );
    assert_eq!(
        book.operations(&after)
            .unwrap()
            .iter()
            .filter(|row| matches!(row.operation.kind, Kind::Upgrade { .. }))
            .count(),
        0
    );
}

pub(super) fn day_midday(day: jiff::civil::Date) -> Timestamp {
    midnight(day)
        .checked_add(SignedDuration::from_hours(12))
        .unwrap()
}

pub(super) fn set_terms(book: &Book<Sqlite>) {
    let add = |meter, micros, day| {
        let rate = RateWrite {
            kind: crate::book::RateKind::Price,
            meter,
            from_on: day,
            micros_per_thousand: micros,
        };
        book.set_rate(&rate, OPERATOR, NOW).unwrap();
    };
    add(crate::invoice::Meter::Emails, 500_000, date(2027, 1, 1));
    add(crate::invoice::Meter::Emails, 800_000, date(2027, 1, 16));
    add(crate::invoice::Meter::Requests, 1_000, date(2027, 1, 1));
    let cost = |meter, micros| {
        let rate = RateWrite {
            kind: crate::book::RateKind::Cost,
            meter,
            from_on: date(2027, 1, 1),
            micros_per_thousand: micros,
        };
        book.set_rate(&rate, OPERATOR, NOW).unwrap();
    };
    cost(crate::invoice::Meter::Emails, 400_000);
    cost(crate::invoice::Meter::Requests, 900);
    add(crate::invoice::Meter::FileMb, 1_000, date(2027, 1, 1));
    cost(crate::invoice::Meter::FileMb, 900);
    book.set_monthly(date(2026, 12, 1), Cents::new(1000).unwrap(), OPERATOR, NOW)
        .unwrap();
}

pub(super) fn mark_every_day(book: &Book<Sqlite>, month: Month, id: &str) {
    for day in month.days() {
        book.write_usage_day(
            day,
            &[
                (id.to_owned(), crate::invoice::Meter::Requests, 0),
                (id.to_owned(), crate::invoice::Meter::FileMb, 0),
            ],
        )
        .unwrap();
    }
}

#[test]
fn a_month_of_use_comes_to_what_hand_calculation_says() {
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
    // Made-up numbers: $0.50 and $0.80 for each 1,000 emails, $0.001 per 1,000 requests.
    book.write_usage_day(
        date(2027, 1, 15),
        &[(id.clone(), crate::invoice::Meter::Emails, 2_000)],
    )
    .unwrap();
    book.write_usage_day(
        date(2027, 1, 16),
        &[(id.clone(), crate::invoice::Meter::Emails, 1_001)],
    )
    .unwrap();
    book.write_usage_day(
        date(2027, 1, 2),
        &[(id.clone(), crate::invoice::Meter::Requests, 3)],
    )
    .unwrap();
    let ids = FreshIds;
    let now = day_midday(date(2027, 2, 2));
    let report = book.draft_invoices(month, &ids, OPERATOR, now).unwrap();
    assert_eq!(report.faults, []);
    assert_eq!(report.invoices.len(), 1);
    let invoice = &report.invoices[0];
    assert_eq!(invoice.state, crate::book::InvoiceState::Draft);
    assert_eq!(invoice.cost_cents, Cents::new(122).unwrap());
    assert_eq!(invoice.total_cents, Cents::new(1182).unwrap());
    assert_eq!(invoice.lines.len(), 3);
    let again = book.draft_invoices(month, &ids, OPERATOR, now).unwrap();
    assert_eq!(again.invoices.len(), 1);
    assert_eq!(book.invoices(Some(month)).unwrap().len(), 1);
}

#[test]
fn a_missing_rate_names_the_account_and_the_word() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    let id = add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    let month = Month::parse("2027-01").unwrap();
    mark_every_day(&book, month, &id);
    book.write_usage_day(date(2027, 1, 2), &[(id, crate::invoice::Meter::Sms, 1)])
        .unwrap();
    book.set_monthly(date(2026, 12, 1), Cents::new(1000).unwrap(), OPERATOR, NOW)
        .unwrap();
    let ids = FreshIds;
    let report = book
        .draft_invoices(month, &ids, OPERATOR, day_midday(date(2027, 2, 2)))
        .unwrap();
    assert_eq!(report.invoices, Vec::new());
    assert_eq!(report.faults.len(), 1);
    assert_eq!(report.faults[0].account_id, ACCOUNT);
    assert_eq!(report.faults[0].fault, "no_rate");
}

pub(super) fn running_with_sent_invoice(
    due_on: jiff::civil::Date,
) -> (Book<Sqlite>, String, Platform, SetClock) {
    let (book, id, platform, clock) = running();
    book.database()
        .transact(|tx| {
            tx.run(
                "INSERT INTO invoices
                 (invoice_id, account_id, month, state, cost_cents, total_cents,
                  lines_json, made_at, due_on)
                 VALUES ('inv_1', ?, '2027-01', 'sent', 0, 100, '[]', ?, ?)",
                &[
                    ACCOUNT.into(),
                    NOW.as_millisecond().into(),
                    crate::book::rows::text(&format!("{due_on}")),
                ],
            )
        })
        .unwrap();
    (book, id, platform, clock)
}

#[test]
fn an_account_that_does_not_pay_is_read_only_then_closed_then_opened_when_paid() {
    let due = date(2027, 1, 31);
    let (book, id, platform, _clock) = running_with_sent_invoice(due);
    let ids = FreshIds;
    let day21 = due.checked_add(21.days()).unwrap();
    let report = book.overdue(&ids, day_midday(day21)).unwrap();
    assert!(report.changed);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::ReadOnly);

    let day60 = due.checked_add(60.days()).unwrap();
    let report = book.overdue(&ids, day_midday(day60)).unwrap();
    assert_eq!(report.began, 1);
    let clock60 = SetClock::at(day_midday(day60));
    drive(&book, &platform, &clock60);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);

    book.mark_invoice_paid("inv_1", OPERATOR, day_midday(day60))
        .unwrap();
    let day61 = due.checked_add(61.days()).unwrap();
    let report = book.overdue(&ids, day_midday(day61)).unwrap();
    assert_eq!(report.began, 1);
    let clock61 = SetClock::at(day_midday(day61));
    drive(&book, &platform, &clock61);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
}

#[test]
fn paying_clears_the_mark_so_the_same_day_sweep_opens_the_door() {
    let due = date(2027, 1, 31);
    let (book, id, _platform, _clock) = running_with_sent_invoice(due);
    let ids = FreshIds;
    let day21 = due.checked_add(21.days()).unwrap();
    book.overdue(&ids, day_midday(day21)).unwrap();
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::ReadOnly);
    book.mark_invoice_paid("inv_1", OPERATOR, day_midday(day21))
        .unwrap();
    book.overdue(&ids, day_midday(day21)).unwrap();
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
}

#[test]
fn voiding_clears_the_mark_so_the_same_day_sweep_opens_the_door() {
    let due = date(2027, 1, 31);
    let (book, id, _platform, _clock) = running_with_sent_invoice(due);
    let ids = FreshIds;
    let day21 = due.checked_add(21.days()).unwrap();
    book.overdue(&ids, day_midday(day21)).unwrap();
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::ReadOnly);
    book.void_invoice("inv_1", OPERATOR, day_midday(day21))
        .unwrap();
    book.overdue(&ids, day_midday(day21)).unwrap();
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
}
