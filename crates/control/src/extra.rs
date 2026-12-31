//! The operators' calls for rollout, health, use and bills.

use openmind_cloud::book::{RateWrite, UsageWrite};
use openmind_cloud::operation::Release;
use openmind_platform::ambient::IDS;
use serde::Serialize;
use worker::Result;

use crate::asked::{MonthlyRowInput, More, RateRowInput, UsageRowInput};
use crate::calls::{Call, Outcome, book_trouble, now, trouble};
use crate::reply;

#[derive(Serialize)]
struct Nothing {}

pub(crate) fn answer_more(call: &Call<'_>, more: More) -> Result<Outcome> {
    match more {
        More::Rollout => list_rollout(call),
        More::BeginRollout(release) => begin_rollout(call, &release),
        More::CarryOn(release, leave_out) => carry_on(call, &release, &leave_out),
        More::EndRollout(release) => end_rollout(call, &release),
        More::Health => list_health(call),
        More::PutUsage(rows) => put_usage(call, &rows),
        More::Usage(month) => list_usage(call, month),
        More::PutRate(row) => put_rate(call, &row),
        More::PutMonthly(row) => put_monthly(call, &row),
        More::DraftInvoices(month) => draft_invoices(call, month),
        More::Invoices(month) => list_invoices(call, month),
        More::ReleaseInvoice(id) => release_invoice(call, &id),
        More::SendInvoice(id, due_on) => send_invoice(call, &id, due_on),
        More::PayInvoice(id) => pay_invoice(call, &id),
        More::VoidInvoice(id) => void_invoice(call, &id),
        More::Notice(id, invoice_id) => add_notice(call, &id, &invoice_id),
        More::SealedKeys => list_sealed_keys(call),
    }
}

fn list_rollout(call: &Call<'_>) -> Result<Outcome> {
    match call.book.rollout_view() {
        Ok(Some(view)) => reply::json(200, &view).map(Outcome::quiet),
        Ok(None) => reply::not_found().map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn begin_rollout(call: &Call<'_>, release: &Release) -> Result<Outcome> {
    if let Err(fault) = call.book.begin_rollout(release, call.operator, now()) {
        return book_trouble(fault);
    }
    list_rollout(call)
}

fn carry_on(call: &Call<'_>, release: &Release, leave_out: &[String]) -> Result<Outcome> {
    if let Err(fault) = call
        .book
        .carry_on_leaving_out(release, leave_out, call.operator, now())
    {
        return book_trouble(fault);
    }
    list_rollout(call)
}

fn end_rollout(call: &Call<'_>, release: &Release) -> Result<Outcome> {
    if let Err(fault) = call.book.end_rollout(release, call.operator, now()) {
        return book_trouble(fault);
    }
    list_rollout(call)
}

fn list_health(call: &Call<'_>) -> Result<Outcome> {
    match call.book.health() {
        Ok(rows) => reply::json(200, &rows).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn list_sealed_keys(call: &Call<'_>) -> Result<Outcome> {
    match call.book.sealed_keys(call.operator, now()) {
        Ok(rows) => reply::json(200, &rows).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn put_usage(call: &Call<'_>, rows: &[UsageRowInput]) -> Result<Outcome> {
    let writes: Vec<UsageWrite> = rows
        .iter()
        .map(|row| UsageWrite {
            instance_id: row.instance_id.clone(),
            on_day: row.on_day,
            meter: row.meter,
            amount: row.amount,
        })
        .collect();
    match call.book.put_usage(&writes, call.operator, now()) {
        Ok(()) => reply::json(200, &Nothing {}).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn list_usage(call: &Call<'_>, month: Option<openmind_cloud::month::Month>) -> Result<Outcome> {
    match call.book.usage_rows(month) {
        Ok(rows) => reply::json(200, &rows).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn put_rate(call: &Call<'_>, row: &RateRowInput) -> Result<Outcome> {
    let rate = RateWrite {
        kind: row.kind,
        meter: row.meter,
        from_on: row.from_on,
        micros_per_thousand: row.micros_per_thousand,
    };
    let result = call.book.set_rate(&rate, call.operator, now());
    match result {
        Ok(()) => reply::json(200, &Nothing {}).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn put_monthly(call: &Call<'_>, row: &MonthlyRowInput) -> Result<Outcome> {
    match call
        .book
        .set_monthly(row.from_on, row.amount_cents, call.operator, now())
    {
        Ok(()) => reply::json(200, &Nothing {}).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn draft_invoices(call: &Call<'_>, month: openmind_cloud::month::Month) -> Result<Outcome> {
    match call.book.draft_invoices(month, &IDS, call.operator, now()) {
        Ok(report) => reply::json(200, &report).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn list_invoices(call: &Call<'_>, month: Option<openmind_cloud::month::Month>) -> Result<Outcome> {
    match call.book.invoices(month) {
        Ok(rows) => reply::json(200, &rows).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn release_invoice(call: &Call<'_>, id: &str) -> Result<Outcome> {
    match call.book.release_invoice(id, call.operator, now()) {
        Ok(row) => reply::json(200, &row).map(Outcome::quiet),
        Err(fault) => trouble_or(fault),
    }
}

fn send_invoice(call: &Call<'_>, id: &str, due_on: jiff::civil::Date) -> Result<Outcome> {
    match call.book.send_invoice(id, due_on, call.operator, now()) {
        Ok(row) => reply::json(200, &row).map(Outcome::quiet),
        Err(fault) => trouble_or(fault),
    }
}

fn pay_invoice(call: &Call<'_>, id: &str) -> Result<Outcome> {
    match call.book.mark_invoice_paid(id, call.operator, now()) {
        Ok(row) => reply::json(200, &row).map(Outcome::quiet),
        Err(fault) => trouble_or(fault),
    }
}

fn void_invoice(call: &Call<'_>, id: &str) -> Result<Outcome> {
    match call.book.void_invoice(id, call.operator, now()) {
        Ok(row) => reply::json(200, &row).map(Outcome::quiet),
        Err(fault) => trouble_or(fault),
    }
}

fn add_notice(call: &Call<'_>, id: &str, invoice_id: &str) -> Result<Outcome> {
    match call.book.add_notice(id, invoice_id, call.operator, now()) {
        Ok(()) => reply::json(200, &Nothing {}).map(Outcome::quiet),
        Err(fault) => book_trouble(fault),
    }
}

fn trouble_or(fault: openmind_cloud::book::BookFault) -> Result<Outcome> {
    trouble(fault).map(Outcome::quiet)
}
