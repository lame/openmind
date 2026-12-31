//! Tests for the last round of review findings.

use futures_util::FutureExt;
use jiff::civil::date;
use jiff::{SignedDuration, ToSpan};
use openmind_ports::database::{Database, Sql};

use super::mending::{InvoiceInsert, insert_invoice};
use super::more::*;
use super::*;
use crate::book::rows::text;
use crate::health::Trouble;
use crate::invoice::Meter;
use crate::month::Month;

fn operation_state(book: &Book<Sqlite>, instance_id: &str, operation_id: &str) -> State {
    book.operations(instance_id)
        .unwrap()
        .into_iter()
        .find(|row| row.operation_id == operation_id)
        .unwrap()
        .operation
        .state
}

#[test]
fn a_roll_back_to_the_current_release_is_allowed_even_when_withdrawn() {
    let (book, id, platform, clock) = running();
    book.withdraw(&release("1.0.0"), OPERATOR, clock.now())
        .unwrap();
    let operation_id = begin(
        &book,
        &id,
        Kind::RollBack {
            to: release("1.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    drive(&book, &platform, &clock);
    let row = book
        .operations(&id)
        .unwrap()
        .into_iter()
        .find(|row| row.operation_id == operation_id)
        .unwrap();
    assert_eq!(row.operation.state, State::Done);
    assert_eq!(
        book.instance(&id).unwrap().unwrap().release,
        Some(release("1.0.0"))
    );
}

#[test]
fn an_upgrade_let_go_at_put_back_can_be_fixed_by_rolling_back_to_the_book_release() {
    let (book, id, platform, clock) = running();
    offer_from(&book, "2.0.0", "1.0.0", false);
    let operation_id = begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    platform
        .scripts
        .borrow_mut()
        .insert("harbour-yoga".to_owned(), release("2.0.0"));
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE operations SET step = 'put_back', state = 'needs_person',
                   due_at = NULL, ended_at = NULL, revision = revision + 1
                 WHERE operation_id = ?",
                &[text(&operation_id)],
            )
        })
        .unwrap();
    book.let_go(&operation_id, OPERATOR, clock.now()).unwrap();
    assert_eq!(
        book.instance(&id).unwrap().unwrap().release,
        Some(release("1.0.0"))
    );
    let back = begin(
        &book,
        &id,
        Kind::RollBack {
            to: release("1.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    drive(&book, &platform, &clock);
    let row = book
        .operations(&id)
        .unwrap()
        .into_iter()
        .find(|row| row.operation_id == back)
        .unwrap();
    assert_eq!(row.operation.state, State::Done);
    assert_eq!(
        platform.scripts.borrow().get("harbour-yoga"),
        Some(&release("1.0.0"))
    );
}

#[test]
fn withdrawing_a_release_ends_only_operations_that_changed_nothing_yet() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_from(&book, "1.0.0", "1.0.0", false);
    offer_from(&book, "2.0.0", "1.0.0", false);
    let names = ["withdraw-a", "withdraw-b", "withdraw-c"];
    let mut ids = Vec::new();
    for name in names {
        ids.push(add_in_ring(&book, ACCOUNT, name, "1.0.0", 0));
    }
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    let at = clock.now();
    let kind = Kind::Upgrade {
        to: release("2.0.0"),
    };
    let mut operations = Vec::new();
    for id in &ids {
        operations.push(begin(&book, id, kind.clone(), at).unwrap());
    }
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE operations SET kind = 'roll_back', step = 'put_script'
                 WHERE operation_id = ?",
                &[text(&operations[1])],
            )?;
            tx.run(
                "UPDATE operations SET step = 'look' WHERE operation_id = ?",
                &[text(&operations[2])],
            )
        })
        .unwrap();
    platform
        .scripts
        .borrow_mut()
        .insert("withdraw-c".to_owned(), release("2.0.0"));
    book.withdraw(&release("2.0.0"), OPERATOR, at).unwrap();
    assert_eq!(
        operation_state(&book, &ids[0], &operations[0]),
        State::Failed
    );
    // Its script may be there already, so it is not left half done.
    assert_eq!(
        operation_state(&book, &ids[1], &operations[1]),
        State::Running
    );
    drive(&book, &platform, &clock);
    assert_eq!(operation_state(&book, &ids[2], &operations[2]), State::Done);
    assert_eq!(
        book.instance(&ids[2]).unwrap().unwrap().release,
        Some(release("2.0.0"))
    );
}

#[test]
fn a_runner_cannot_save_after_its_release_was_withdrawn() {
    let (book, id, _platform, clock) = running();
    offer_from(&book, "2.0.0", "1.0.0", false);
    let operation_id = begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    let job = book
        .due(clock.now(), 10)
        .unwrap()
        .into_iter()
        .find(|job| job.instance_id == id)
        .unwrap();
    book.withdraw(&release("2.0.0"), OPERATOR, clock.now())
        .unwrap();
    let kept = book.kept(&operation_id, job.revision, &clock);
    let lost = kept
        .keep(&job.instance, &job.operation)
        .now_or_never()
        .unwrap();
    assert_eq!(lost, Err(NotSaved));
    assert_eq!(operation_state(&book, &id, &operation_id), State::Failed);
}

#[test]
fn try_again_refuses_an_operation_to_a_withdrawn_release() {
    let (book, id, _platform, clock) = running();
    offer_from(&book, "2.0.0", "1.0.0", false);
    let operation_id = begin(
        &book,
        &id,
        Kind::Upgrade {
            to: release("2.0.0"),
        },
        clock.now(),
    )
    .unwrap();
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE operations SET step = 'look', state = 'needs_person',
                   due_at = NULL, ended_at = NULL
                 WHERE operation_id = ?",
                &[text(&operation_id)],
            )
        })
        .unwrap();
    book.withdraw(&release("2.0.0"), OPERATOR, clock.now())
        .unwrap();
    assert_eq!(
        book.try_again(&operation_id, OPERATOR, clock.now()),
        Err(BookFault::Refused(Refusal::Withdrawn))
    );
    assert_eq!(
        operation_state(&book, &id, &operation_id),
        State::NeedsPerson
    );
}

#[test]
fn putting_the_release_before_back_can_be_tried_again_after_a_withdrawal() {
    let (book, id, platform, clock) = running();
    offer_from(&book, "2.0.0", "1.0.0", false);
    let to = release("2.0.0");
    let operation_id = begin(&book, &id, Kind::Upgrade { to: to.clone() }, clock.now()).unwrap();
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE operations SET step = 'put_back', state = 'needs_person', due_at = NULL
                 WHERE operation_id = ?",
                &[text(&operation_id)],
            )
        })
        .unwrap();
    book.withdraw(&to, OPERATOR, clock.now()).unwrap();
    book.try_again(&operation_id, OPERATOR, clock.now())
        .unwrap();
    drive(&book, &platform, &clock);
    assert_eq!(operation_state(&book, &id, &operation_id), State::Failed);
    assert_eq!(
        platform.scripts.borrow().get("harbour-yoga"),
        Some(&release("1.0.0"))
    );
}

#[test]
fn withdrawing_does_not_end_putting_the_own_release_again() {
    let (book, id, platform, clock) = running();
    let own = release("1.0.0");
    let kind = Kind::RollBack { to: own.clone() };
    let operation_id = begin(&book, &id, kind, clock.now()).unwrap();
    book.withdraw(&own, OPERATOR, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    assert_eq!(operation_state(&book, &id, &operation_id), State::Done);
}

#[test]
fn a_delete_holds_the_address_until_it_is_gone() {
    let (book, id, platform, clock) = running();
    begin(&book, &id, Kind::Suspend, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    let delete = begin(&book, &id, Kind::Delete, clock.now()).unwrap();
    assert_eq!(
        book.entry("harbour-yoga.example.com").unwrap(),
        Address::Holding
    );
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE operations SET state = 'needs_person', due_at = NULL,
                   ended_at = NULL
                 WHERE operation_id = ?",
                &[text(&delete)],
            )
        })
        .unwrap();
    assert_eq!(
        book.entry("harbour-yoga.example.com").unwrap(),
        Address::Holding
    );
    book.database()
        .transact(|tx| {
            tx.run(
                "UPDATE operations SET state = 'running', due_at = ?
                 WHERE operation_id = ?",
                &[clock.now().as_millisecond().into(), text(&delete)],
            )
        })
        .unwrap();
    drive(&book, &platform, &clock);
    assert_eq!(
        book.instance(&id).unwrap().unwrap().state,
        InstanceState::Deleted
    );
    assert_eq!(
        book.entry("harbour-yoga.example.com").unwrap(),
        Address::Gone
    );
}

#[test]
fn carry_on_can_leave_a_failing_company_out() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_from(&book, "1.0.0", "1.0.0", false);
    let id = add_in_ring(&book, ACCOUNT, "leave-yoga", "1.0.0", 0);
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
    let bad = vec![id.clone(), "missing".to_owned()];
    assert_eq!(
        book.carry_on_leaving_out(&release("2.0.0"), &bad, OPERATOR, clock.now()),
        Err(BookFault::NotThere)
    );
    let unchanged = book.rollout_view().unwrap().unwrap();
    assert_eq!(
        (unchanged.rollout.state, unchanged.left_behind.len()),
        (crate::rollout::RolloutState::Stopped, 0)
    );
    let later = clock
        .now()
        .checked_add(SignedDuration::from_mins(1))
        .unwrap();
    book.carry_on_leaving_out(
        &release("2.0.0"),
        std::slice::from_ref(&id),
        OPERATOR,
        later,
    )
    .unwrap();
    let before = book.operations(&id).unwrap().len();
    book.roll(&FreshIds, later).unwrap();
    assert_eq!(book.operations(&id).unwrap().len(), before);
    let view = book.rollout_view().unwrap().unwrap();
    assert_eq!(
        (
            view.rollout.state,
            view.rollout.ring,
            view.left_behind.len()
        ),
        (crate::rollout::RolloutState::Running, 1, 1)
    );
    assert_eq!(view.left_behind[0].instance_id, id);
    assert_eq!(
        view.left_behind[0].reason,
        crate::rollout::LeftBehindReason::LeftOut
    );
}

#[test]
fn the_set_up_time_starts_the_backup_clock_and_is_kept() {
    let book = opened();
    add_company(&book, ACCOUNT, "owner@example.com");
    offer_release(&book, "1.0.0", "1.0.0");
    add_instance(&book, "harbour-yoga", "1.0.0");
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(&book, &platform, &clock);
    platform.is_set_up.set(true);
    let first = clock.now();
    look(&book, &platform, &clock);
    let row = book.health().unwrap().into_iter().next().unwrap();
    assert_eq!(row.set_up_seen_at, Some(first));
    assert_eq!(row.trouble, None);
    clock.pass(SignedDuration::from_hours(73));
    look(&book, &platform, &clock);
    let row = book.health().unwrap().into_iter().next().unwrap();
    assert_eq!(row.set_up_seen_at, Some(first));
    assert_eq!(row.trouble, Some(Trouble::BackupOld));
}

#[test]
fn send_refuses_a_due_on_before_today() {
    let (book, _, _, _) = running();
    insert_invoice(
        &book,
        InvoiceInsert {
            id: "inv_send",
            month: "2027-02",
            state: "draft",
            due_on: None,
            lines_json: "[]",
        },
    );
    let now = day_midday(date(2027, 2, 2));
    assert_eq!(
        book.send_invoice("inv_send", date(2027, 2, 1), OPERATOR, now),
        Err(BookFault::Refused(Refusal::NotAllowed))
    );
    let sent = book
        .send_invoice("inv_send", date(2027, 2, 2), OPERATOR, now)
        .unwrap();
    assert_eq!(sent.state, InvoiceState::Sent);
}

#[test]
fn an_operators_read_only_survives_late_payment() {
    let due = date(2027, 1, 31);
    let (book, id, platform, _) = running_with_sent_invoice(due);
    book.set_door(&id, Door::ReadOnly, OPERATOR, NOW).unwrap();
    let day60 = due.checked_add(60.days()).unwrap();
    let at60 = day_midday(day60);
    let report = book.overdue(&FreshIds, at60).unwrap();
    assert_eq!(report.began, 1);
    let clock60 = SetClock::at(at60);
    drive(&book, &platform, &clock60);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
    book.mark_invoice_paid("inv_1", OPERATOR, at60).unwrap();
    let day61 = due.checked_add(61.days()).unwrap();
    let at61 = day_midday(day61);
    let report = book.overdue(&FreshIds, at61).unwrap();
    assert_eq!(report.began, 1);
    let clock61 = SetClock::at(at61);
    drive(&book, &platform, &clock61);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Open);
    let report = book.overdue(&FreshIds, at61).unwrap();
    assert!(report.changed);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::ReadOnly);
}

#[test]
fn an_operators_suspend_keeps_the_door_closed_after_payment() {
    let due = date(2027, 1, 31);
    let (book, id, platform, clock) = running_with_sent_invoice(due);
    begin(&book, &id, Kind::Suspend, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
    book.mark_invoice_paid("inv_1", OPERATOR, NOW).unwrap();
    let day21 = due.checked_add(21.days()).unwrap();
    let report = book.overdue(&FreshIds, day_midday(day21)).unwrap();
    assert!(!report.changed);
    assert_eq!(report.began, 0);
    assert_eq!(book.instance(&id).unwrap().unwrap().door, Door::Closed);
}

fn two_studios_ready_to_bill(book: &Book<Sqlite>) -> (String, String, Month) {
    for (id, email) in [("acc_a", "a@example.com"), ("acc_b", "b@example.com")] {
        let account = NewAccount {
            account_id: id.to_owned(),
            company_name: "Harbour Yoga".to_owned(),
            owner_email: email.to_owned(),
            is_ours: false,
        };
        book.add_account(&account, OPERATOR, NOW).unwrap();
    }
    offer_release(book, "1.0.0", "1.0.0");
    let new = |account: &str, name: &str| NewInstance {
        account_id: account.to_owned(),
        name: name.to_owned(),
        ring: 1,
        release: release("1.0.0"),
    };
    let ida = book
        .make_instance(&FreshIds, &new("acc_a", "studio-a"), OPERATOR, NOW)
        .unwrap();
    let idb = book
        .make_instance(&FreshIds, &new("acc_b", "studio-b"), OPERATOR, NOW)
        .unwrap();
    let platform = Platform::default();
    let clock = SetClock::at(NOW);
    drive(book, &platform, &clock);
    set_terms(book);
    let month = Month::parse("2027-01").unwrap();
    mark_every_day(book, month, &ida);
    mark_every_day(book, month, &idb);
    book.write_usage_day(date(2027, 1, 2), &[(idb.clone(), Meter::Sms, 1)])
        .unwrap();
    (ida, idb, month)
}

fn add_sms_rates(book: &Book<Sqlite>) {
    for kind in [crate::book::RateKind::Price, crate::book::RateKind::Cost] {
        let rate = RateWrite {
            kind,
            meter: Meter::Sms,
            from_on: date(2027, 1, 1),
            micros_per_thousand: 1_000,
        };
        book.set_rate(&rate, OPERATOR, NOW).unwrap();
    }
}

#[test]
fn a_missing_rate_faults_only_the_studio_that_used_it() {
    let book = opened();
    let (_ida, _idb, month) = two_studios_ready_to_bill(&book);
    let now = day_midday(date(2027, 2, 2));
    let report = book
        .draft_invoices(month, &FreshIds, OPERATOR, now)
        .unwrap();
    assert_eq!(report.invoices.len(), 1);
    assert_eq!(report.invoices[0].account_id, "acc_a");
    assert_eq!(report.faults.len(), 1);
    assert_eq!(report.faults[0].account_id, "acc_b");
    assert_eq!(report.faults[0].fault, "no_rate");
}

#[test]
fn a_rate_can_be_added_when_none_was_in_force_for_that_day() {
    let book = opened();
    let (_ida, _idb, month) = two_studios_ready_to_bill(&book);
    let now = day_midday(date(2027, 2, 2));
    let report = book
        .draft_invoices(month, &FreshIds, OPERATOR, now)
        .unwrap();
    let a_id = report.invoices[0].invoice_id.clone();
    book.send_invoice(&a_id, date(2027, 2, 2), OPERATOR, now)
        .unwrap();
    book.mark_invoice_paid(&a_id, OPERATOR, now).unwrap();
    add_sms_rates(&book);
    let again = book
        .draft_invoices(month, &FreshIds, OPERATOR, now)
        .unwrap();
    assert_eq!(again.faults, []);
    assert_eq!(again.invoices.len(), 1);
    assert_eq!(again.invoices[0].account_id, "acc_b");
    assert_eq!(again.invoices[0].state, InvoiceState::Draft);
    let all = book.invoices(Some(month)).unwrap();
    let paid = all.iter().find(|row| row.invoice_id == a_id).unwrap();
    assert_eq!(paid.state, InvoiceState::Paid);
}

#[test]
fn why_an_operation_waits_is_stored_and_cleared() {
    let (book, id, platform, clock) = running();
    platform.calls.set(0);
    platform.fails_at.set(Some((0, false, HostFault::NO)));
    let operation_id = begin(&book, &id, Kind::Suspend, clock.now()).unwrap();
    drive(&book, &platform, &clock);
    let row = book
        .operations(&id)
        .unwrap()
        .into_iter()
        .find(|row| row.operation_id == operation_id)
        .unwrap();
    assert_eq!(row.operation.state, State::NeedsPerson);
    assert_eq!(row.operation.last_fault.as_deref(), Some("no"));
    let json = serde_json::to_value(&row).unwrap();
    assert_eq!(json["last_fault"], "no");
    platform.fails_at.set(None);
    platform.calls.set(0);
    book.try_again(&operation_id, OPERATOR, clock.now())
        .unwrap();
    drive(&book, &platform, &clock);
    let row = book
        .operations(&id)
        .unwrap()
        .into_iter()
        .find(|row| row.operation_id == operation_id)
        .unwrap();
    assert_eq!(row.operation.state, State::Done);
    assert_eq!(row.operation.last_fault, None);
}
