//! Monthly invoices: drafted from use, then moved by hand from draft to sent and paid.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::money::Cents;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::{Database, DbFault, Sql};
use serde::Serialize;

use super::audit::note;
use super::life::read_lives;
use super::rates::{MonthlyRow, RateKind, read_monthly, read_rates};
use super::rows::{at, first, number, text, time};
use super::{Book, BookFault, Refusal};
use crate::invoice::{self, Invoice, Line, Meter, Rate, Terms};
use crate::life::lived_in;
use crate::month::{Month, today_utc};
use crate::words::words;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InvoiceState {
    Draft,
    Held,
    Sent,
    Paid,
    Void,
}

words! {
    InvoiceState {
        Draft = "draft",
        Held = "held",
        Sent = "sent",
        Paid = "paid",
        Void = "void",
    }; read
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InvoiceRow {
    pub invoice_id: String,
    pub account_id: String,
    pub month: String,
    pub state: InvoiceState,
    pub cost_cents: Cents,
    pub total_cents: Cents,
    pub lines: Vec<Line>,
    pub made_at: Timestamp,
    pub due_on: Option<Date>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DraftFault {
    pub account_id: String,
    pub fault: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct DraftReport {
    pub invoices: Vec<InvoiceRow>,
    pub faults: Vec<DraftFault>,
}

enum DraftOne {
    Made(InvoiceRow),
    Fault(String),
    Untouched,
}

struct Drafting<'a, S: Sql> {
    tx: &'a S,
    ids: &'a dyn IdSource,
    month: Month,
    terms: &'a Terms,
    costs: &'a [Rate],
    asked_by: &'a str,
    now: Timestamp,
}

fn read_day(
    row: &dyn openmind_ports::database::Row,
    column: &'static str,
) -> Result<Option<Date>, DbFault> {
    let Some(word) = row.maybe_text(column)? else {
        return Ok(None);
    };
    word.parse::<Date>()
        .map(Some)
        .map_err(|_| DbFault::Corrupt { column })
}

fn read_lines(row: &dyn openmind_ports::database::Row) -> Result<Vec<Line>, DbFault> {
    let text = row.text("lines_json")?;
    serde_json::from_str(&text).map_err(|_| DbFault::Corrupt {
        column: "lines_json",
    })
}

fn read_invoice(row: &dyn openmind_ports::database::Row) -> Result<InvoiceRow, DbFault> {
    let state_word = row.text("state")?;
    let state = InvoiceState::read(&state_word).ok_or(DbFault::Corrupt { column: "state" })?;
    Ok(InvoiceRow {
        invoice_id: row.text("invoice_id")?,
        account_id: row.text("account_id")?,
        month: row.text("month")?,
        state,
        cost_cents: Cents::new(row.int("cost_cents")?).map_err(|_| DbFault::Corrupt {
            column: "cost_cents",
        })?,
        total_cents: Cents::new(row.int("total_cents")?).map_err(|_| DbFault::Corrupt {
            column: "total_cents",
        })?,
        lines: read_lines(row)?,
        made_at: time(row, "made_at")?,
        due_on: read_day(row, "due_on")?,
    })
}

fn read_invoice_by_id(tx: &impl Sql, invoice_id: &str) -> Result<Option<InvoiceRow>, DbFault> {
    let found = tx.rows(
        "SELECT invoice_id, account_id, month, state, cost_cents, total_cents,
                lines_json, made_at, due_on
         FROM invoices WHERE invoice_id = ?",
        &[text(invoice_id)],
        read_invoice,
    )?;
    Ok(first(found))
}

fn read_state(tx: &impl Sql, invoice_id: &str) -> Result<Option<InvoiceState>, DbFault> {
    let found = tx.rows(
        "SELECT state FROM invoices WHERE invoice_id = ?",
        &[text(invoice_id)],
        |row| {
            let word = row.text("state")?;
            InvoiceState::read(&word).ok_or(DbFault::Corrupt { column: "state" })
        },
    )?;
    Ok(first(found))
}

fn read_account(tx: &impl Sql, invoice_id: &str) -> Result<Option<String>, DbFault> {
    let found = tx.rows(
        "SELECT account_id FROM invoices WHERE invoice_id = ?",
        &[text(invoice_id)],
        |row| row.text("account_id"),
    )?;
    Ok(first(found))
}

fn clear_overdue_mark(tx: &impl Sql, account_id: &str) -> Result<(), DbFault> {
    tx.run(
        "DELETE FROM sweep_days WHERE name = ?",
        &[text(&format!("overdue:{account_id}"))],
    )?;
    Ok(())
}

fn all_days_read(tx: &impl Sql, month: Month) -> Result<bool, DbFault> {
    for day in month.days() {
        if !super::usage::day_read(tx, day)? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn read_prices(tx: &impl Sql) -> Result<(Vec<Rate>, Vec<Rate>), DbFault> {
    let rows = read_rates(tx)?;
    let mut prices = Vec::new();
    let mut costs = Vec::new();
    for row in rows {
        let rate = Rate {
            meter: row.meter,
            from_on: row.from_on,
            micros_per_thousand: row.micros_per_thousand,
        };
        match row.kind {
            RateKind::Price => prices.push(rate),
            RateKind::Cost => costs.push(rate),
        }
    }
    Ok((prices, costs))
}

fn monthly_for(rows: &[MonthlyRow], month: Month) -> Option<Cents> {
    let first_day = month.first();
    rows.iter()
        .filter(|row| row.from_on <= first_day)
        .max_by_key(|row| row.from_on)
        .map(|row| row.amount_cents)
}

fn read_uses(tx: &impl Sql, account_id: &str, month: Month) -> Result<Vec<invoice::Use>, DbFault> {
    let found = tx.rows(
        "SELECT u.on_day AS on_day, u.meter AS meter, u.amount AS amount
         FROM usage_days u JOIN instances i ON i.instance_id = u.instance_id
         WHERE i.account_id = ? AND u.on_day >= ? AND u.on_day <= ?
         ORDER BY u.on_day, u.meter",
        &[
            text(account_id),
            text(&format!("{}", month.first())),
            text(&format!("{}", month.last())),
        ],
        |row| {
            let day_word = row.text("on_day")?;
            let on = day_word
                .parse::<Date>()
                .map_err(|_| DbFault::Corrupt { column: "on_day" })?;
            let meter_word = row.text("meter")?;
            let meter = Meter::read(&meter_word).ok_or(DbFault::Corrupt { column: "meter" })?;
            Ok(invoice::Use {
                on,
                meter,
                amount: number(row, "amount")?,
            })
        },
    )?;
    Ok(found)
}

fn read_existing(
    tx: &impl Sql,
    account_id: &str,
    month: Month,
) -> Result<Option<(String, InvoiceState)>, DbFault> {
    let found = tx.rows(
        "SELECT invoice_id, state FROM invoices
         WHERE account_id = ? AND month = ? AND state <> 'void' LIMIT 1",
        &[text(account_id), text(&month.text())],
        |row| {
            let word = row.text("state")?;
            let state = InvoiceState::read(&word).ok_or(DbFault::Corrupt { column: "state" })?;
            Ok((row.text("invoice_id")?, state))
        },
    )?;
    Ok(first(found))
}

fn state_for(made: &Invoice) -> InvoiceState {
    if made.is_held {
        InvoiceState::Held
    } else {
        InvoiceState::Draft
    }
}

fn lines_of(made: &Invoice) -> Result<String, DbFault> {
    serde_json::to_string(&made.lines).map_err(|_| DbFault::Unavailable)
}

struct NewInvoice<'a> {
    account_id: &'a str,
    month_text: &'a str,
    state: InvoiceState,
    made: &'a Invoice,
    lines_json: &'a str,
}

impl<S: Sql> Drafting<'_, S> {
    fn store_invoice(
        &self,
        new: &NewInvoice<'_>,
        existing: Option<(String, InvoiceState)>,
    ) -> Result<Option<String>, DbFault> {
        match existing {
            Some((_, InvoiceState::Sent | InvoiceState::Paid)) => Ok(None),
            Some((id, _)) => {
                self.tx.run(
                    "UPDATE invoices SET state = ?, cost_cents = ?, total_cents = ?,
                       lines_json = ?, made_at = ?, due_on = NULL
                     WHERE invoice_id = ? AND state IN ('draft','held')",
                    &[
                        text(new.state.as_str()),
                        new.made.cost.get().into(),
                        new.made.total.get().into(),
                        text(new.lines_json),
                        at(self.now),
                        text(&id),
                    ],
                )?;
                Ok(Some(id))
            }
            None => {
                let id = self.ids.next("inv");
                self.tx.run(
                    "INSERT INTO invoices
                     (invoice_id, account_id, month, state, cost_cents, total_cents,
                      lines_json, made_at, due_on)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, NULL)",
                    &[
                        text(&id),
                        text(new.account_id),
                        text(new.month_text),
                        text(new.state.as_str()),
                        new.made.cost.get().into(),
                        new.made.total.get().into(),
                        text(new.lines_json),
                        at(self.now),
                    ],
                )?;
                Ok(Some(id))
            }
        }
    }

    fn draft_account(&self, account_id: &str) -> Result<DraftOne, DbFault> {
        let uses = read_uses(self.tx, account_id, self.month)?;
        let made = match invoice::invoice(&uses, self.terms, self.costs, Cents::ZERO) {
            Ok(made) => made,
            Err(fault) => return Ok(DraftOne::Fault(fault.word().to_owned())),
        };
        let state = state_for(&made);
        let lines_json = lines_of(&made)?;
        let month_text = self.month.text();
        let existing = read_existing(self.tx, account_id, self.month)?;
        let new = NewInvoice {
            account_id,
            month_text: &month_text,
            state,
            made: &made,
            lines_json: &lines_json,
        };
        let Some(invoice_id) = self.store_invoice(&new, existing)? else {
            return Ok(DraftOne::Untouched);
        };
        note(
            self.tx,
            self.asked_by,
            "invoice.draft",
            Some(&invoice_id),
            self.now,
        )?;
        Ok(DraftOne::Made(InvoiceRow {
            invoice_id,
            account_id: account_id.to_owned(),
            month: month_text,
            state,
            cost_cents: made.cost,
            total_cents: made.total,
            lines: made.lines.clone(),
            made_at: self.now,
            due_on: None,
        }))
    }

    fn draft_accounts(&self, accounts: Vec<String>) -> Result<DraftReport, DbFault> {
        let mut report = DraftReport::default();
        for account_id in accounts {
            match self.draft_account(&account_id)? {
                DraftOne::Made(row) => report.invoices.push(row),
                DraftOne::Fault(word) => report.faults.push(DraftFault {
                    account_id,
                    fault: word,
                }),
                DraftOne::Untouched => {}
            }
        }
        Ok(report)
    }
}

fn read_accounts_to_bill(tx: &impl Sql, month: Month) -> Result<Vec<String>, DbFault> {
    let lives = read_lives(tx)?;
    let accounts = tx.rows(
        "SELECT account_id FROM accounts WHERE is_ours = 0
         ORDER BY created_at, account_id",
        &[],
        |row| row.text("account_id"),
    )?;
    Ok(accounts
        .into_iter()
        .filter(|account_id| {
            lives.iter().any(|life| {
                life.account_id == *account_id
                    && lived_in(
                        life.made_at,
                        life.deleted_at,
                        month.starts_at(),
                        month.ends_at(),
                    )
            })
        })
        .collect())
}

fn make_terms(monthly: Option<Cents>, prices: Vec<Rate>) -> Option<Terms> {
    Some(Terms {
        monthly: monthly?,
        prices,
    })
}

impl<D: Database> Book<D> {
    pub fn draft_invoices(
        &self,
        month: Month,
        ids: &dyn IdSource,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<DraftReport, BookFault> {
        let today = today_utc(now);
        if month.last() >= today {
            return Err(Refusal::MonthNotOver.into());
        }
        self.database().transact(|tx| {
            if !all_days_read(tx, month)? {
                return Err(Refusal::UseNotRead.into());
            }
            let accounts = read_accounts_to_bill(tx, month)?;
            if accounts.is_empty() {
                return Ok(DraftReport::default());
            }
            let (prices, costs) = read_prices(tx)?;
            let monthly = monthly_for(&read_monthly(tx)?, month);
            let Some(terms) = make_terms(monthly, prices) else {
                let faults = accounts
                    .into_iter()
                    .map(|account_id| DraftFault {
                        account_id,
                        fault: "no_monthly".to_owned(),
                    })
                    .collect();
                return Ok(DraftReport {
                    invoices: Vec::new(),
                    faults,
                });
            };
            let drafting = Drafting {
                tx,
                ids,
                month,
                terms: &terms,
                costs: &costs,
                asked_by,
                now,
            };
            Ok(drafting.draft_accounts(accounts)?)
        })
    }

    pub fn release_invoice(
        &self,
        invoice_id: &str,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<InvoiceRow, BookFault> {
        self.database().transact(|tx| {
            let Some(state) = read_state(tx, invoice_id)? else {
                return Err(BookFault::NotThere);
            };
            if state != InvoiceState::Held {
                return Err(Refusal::NotAllowed.into());
            }
            tx.run(
                "UPDATE invoices SET state = 'draft' WHERE invoice_id = ?",
                &[text(invoice_id)],
            )?;
            note(tx, asked_by, "invoice.release", Some(invoice_id), now)?;
            read_invoice_by_id(tx, invoice_id)?.ok_or(BookFault::NotThere)
        })
    }

    pub fn send_invoice(
        &self,
        invoice_id: &str,
        due_on: Date,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<InvoiceRow, BookFault> {
        if due_on < today_utc(now) {
            return Err(Refusal::NotAllowed.into());
        }
        self.database().transact(|tx| {
            let Some(state) = read_state(tx, invoice_id)? else {
                return Err(BookFault::NotThere);
            };
            if state != InvoiceState::Draft {
                return Err(Refusal::NotAllowed.into());
            }
            tx.run(
                "UPDATE invoices SET state = 'sent', due_on = ? WHERE invoice_id = ?",
                &[text(&format!("{due_on}")), text(invoice_id)],
            )?;
            note(tx, asked_by, "invoice.sent", Some(invoice_id), now)?;
            read_invoice_by_id(tx, invoice_id)?.ok_or(BookFault::NotThere)
        })
    }

    pub fn mark_invoice_paid(
        &self,
        invoice_id: &str,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<InvoiceRow, BookFault> {
        self.database().transact(|tx| {
            let Some(state) = read_state(tx, invoice_id)? else {
                return Err(BookFault::NotThere);
            };
            if state != InvoiceState::Sent {
                return Err(Refusal::NotAllowed.into());
            }
            tx.run(
                "UPDATE invoices SET state = 'paid' WHERE invoice_id = ?",
                &[text(invoice_id)],
            )?;
            if let Some(account_id) = read_account(tx, invoice_id)? {
                clear_overdue_mark(tx, &account_id)?;
            }
            note(tx, asked_by, "invoice.paid", Some(invoice_id), now)?;
            read_invoice_by_id(tx, invoice_id)?.ok_or(BookFault::NotThere)
        })
    }

    pub fn void_invoice(
        &self,
        invoice_id: &str,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<InvoiceRow, BookFault> {
        self.database().transact(|tx| {
            let Some(state) = read_state(tx, invoice_id)? else {
                return Err(BookFault::NotThere);
            };
            if state == InvoiceState::Paid || state == InvoiceState::Void {
                return Err(Refusal::NotAllowed.into());
            }
            tx.run(
                "UPDATE invoices SET state = 'void' WHERE invoice_id = ?",
                &[text(invoice_id)],
            )?;
            if let Some(account_id) = read_account(tx, invoice_id)? {
                clear_overdue_mark(tx, &account_id)?;
            }
            note(tx, asked_by, "invoice.void", Some(invoice_id), now)?;
            read_invoice_by_id(tx, invoice_id)?.ok_or(BookFault::NotThere)
        })
    }

    pub fn invoices(&self, month: Option<Month>) -> Result<Vec<InvoiceRow>, BookFault> {
        self.database().look(|tx| {
            let found = match month {
                Some(month) => tx.rows(
                    "SELECT invoice_id, account_id, month, state, cost_cents, total_cents,
                            lines_json, made_at, due_on
                     FROM invoices WHERE month = ? ORDER BY account_id, made_at, invoice_id",
                    &[text(&month.text())],
                    read_invoice,
                )?,
                None => tx.rows(
                    "SELECT invoice_id, account_id, month, state, cost_cents, total_cents,
                            lines_json, made_at, due_on
                     FROM invoices ORDER BY month, account_id, made_at, invoice_id",
                    &[],
                    read_invoice,
                )?,
            };
            Ok(found)
        })
    }
}
