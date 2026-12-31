//! What each kind of use costs and what a month costs, from a day on.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::money::Cents;
use openmind_ports::database::{Database, DbFault, Sql};
use serde::{Deserialize, Serialize};

use super::audit::note;
use super::rows::{number, text};
use super::{Book, BookFault, Refusal};
use crate::invoice::Meter;
use crate::month::Month;
use crate::words::words;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RateKind {
    Price,
    Cost,
}

words! {
    RateKind {
        Price = "price",
        Cost = "cost",
    }; read
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RateRow {
    pub kind: RateKind,
    pub meter: Meter,
    pub from_on: Date,
    pub micros_per_thousand: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MonthlyRow {
    pub from_on: Date,
    pub amount_cents: Cents,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateWrite {
    pub kind: RateKind,
    pub meter: Meter,
    pub from_on: Date,
    pub micros_per_thousand: u64,
}

fn read_day(row: &dyn openmind_ports::database::Row) -> Result<Date, DbFault> {
    let word = row.text("from_on")?;
    word.parse::<Date>()
        .map_err(|_| DbFault::Corrupt { column: "from_on" })
}

fn read_rate(row: &dyn openmind_ports::database::Row) -> Result<RateRow, DbFault> {
    let kind_word = row.text("kind")?;
    let kind = RateKind::read(&kind_word).ok_or(DbFault::Corrupt { column: "kind" })?;
    let meter_word = row.text("meter")?;
    let meter = Meter::read(&meter_word).ok_or(DbFault::Corrupt { column: "meter" })?;
    Ok(RateRow {
        kind,
        meter,
        from_on: read_day(row)?,
        micros_per_thousand: number(row, "micros_per_thousand")?,
    })
}

fn covered_by_invoice(tx: &impl Sql, day: Date) -> Result<bool, DbFault> {
    let month = Month::of(day).text();
    let found = tx.rows(
        "SELECT 1 AS n FROM invoices WHERE month >= ? AND state <> 'void' LIMIT 1",
        &[text(&month)],
        |row| row.int("n"),
    )?;
    Ok(!found.is_empty())
}

fn has_rate_in_force(
    tx: &impl Sql,
    kind: RateKind,
    meter: Meter,
    day: Date,
) -> Result<bool, DbFault> {
    let found = tx.rows(
        "SELECT 1 AS n FROM rates
         WHERE kind = ? AND meter = ? AND from_on <= ? LIMIT 1",
        &[
            text(kind.as_str()),
            text(meter.as_str()),
            text(&format!("{day}")),
        ],
        |row| row.int("n"),
    )?;
    Ok(!found.is_empty())
}

fn has_monthly_in_force(tx: &impl Sql, day: Date) -> Result<bool, DbFault> {
    let found = tx.rows(
        "SELECT 1 AS n FROM monthly WHERE from_on <= ? LIMIT 1",
        &[text(&format!("{day}"))],
        |row| row.int("n"),
    )?;
    Ok(!found.is_empty())
}

fn is_rate_billed(tx: &impl Sql, kind: RateKind, meter: Meter, day: Date) -> Result<bool, DbFault> {
    if !has_rate_in_force(tx, kind, meter, day)? {
        return Ok(false);
    }
    covered_by_invoice(tx, day)
}

fn is_monthly_billed(tx: &impl Sql, day: Date) -> Result<bool, DbFault> {
    if !has_monthly_in_force(tx, day)? {
        return Ok(false);
    }
    covered_by_invoice(tx, day)
}

pub(crate) fn read_rates(tx: &impl Sql) -> Result<Vec<RateRow>, DbFault> {
    tx.rows(
        "SELECT kind, meter, from_on, micros_per_thousand FROM rates
         ORDER BY kind, meter, from_on",
        &[],
        read_rate,
    )
}

pub(crate) fn read_monthly(tx: &impl Sql) -> Result<Vec<MonthlyRow>, DbFault> {
    tx.rows(
        "SELECT from_on, amount_cents FROM monthly ORDER BY from_on",
        &[],
        |row| {
            Ok(MonthlyRow {
                from_on: read_day(row)?,
                amount_cents: Cents::new(row.int("amount_cents")?).map_err(|_| {
                    DbFault::Corrupt {
                        column: "amount_cents",
                    }
                })?,
            })
        },
    )
}

impl<D: Database> Book<D> {
    pub fn set_rate(
        &self,
        rate: &RateWrite,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            if is_rate_billed(tx, rate.kind, rate.meter, rate.from_on)? {
                return Err(Refusal::AlreadyBilled.into());
            }
            let micros = i64::try_from(rate.micros_per_thousand).map_err(|_| DbFault::TooLarge)?;
            let day = format!("{}", rate.from_on);
            tx.run(
                "INSERT INTO rates (kind, meter, from_on, micros_per_thousand)
                 VALUES (?, ?, ?, ?)
                 ON CONFLICT(kind, meter, from_on)
                 DO UPDATE SET micros_per_thousand = excluded.micros_per_thousand",
                &[
                    text(rate.kind.as_str()),
                    text(rate.meter.as_str()),
                    text(&day),
                    micros.into(),
                ],
            )?;
            let subject = format!(
                "{}:{}:{}",
                rate.kind.as_str(),
                rate.meter.as_str(),
                rate.from_on
            );
            note(tx, asked_by, "rate.set", Some(&subject), now)?;
            Ok(())
        })
    }

    pub fn set_monthly(
        &self,
        from_on: Date,
        amount_cents: Cents,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        if amount_cents < Cents::ZERO {
            return Err(Refusal::NotAllowed.into());
        }
        self.database().transact(|tx| {
            if is_monthly_billed(tx, from_on)? {
                return Err(Refusal::AlreadyBilled.into());
            }
            let day = format!("{from_on}");
            tx.run(
                "INSERT INTO monthly (from_on, amount_cents) VALUES (?, ?)
                 ON CONFLICT(from_on) DO UPDATE SET amount_cents = excluded.amount_cents",
                &[text(&day), amount_cents.get().into()],
            )?;
            note(tx, asked_by, "monthly.set", Some(&day), now)?;
            Ok(())
        })
    }

    pub fn rates(&self) -> Result<Vec<RateRow>, BookFault> {
        Ok(self.database().look(read_rates)?)
    }

    pub fn monthly(&self) -> Result<Vec<MonthlyRow>, BookFault> {
        Ok(self.database().look(read_monthly)?)
    }
}
