//! Daily use of each instance, as operators and the providers wrote it.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_ports::database::{Database, DbFault, Sql, SqlValue};
use serde::Serialize;

use super::audit::note;
use super::life::{InstanceLife, read_lives};
use super::rows::{first, number, text};
use super::{Book, BookFault, Refusal};
use crate::invoice::Meter;
use crate::life::lived_in;
use crate::month::{Month, midnight, today_utc};
use crate::usage::{PROVIDER_METERS, UNREAD_DAYS_BEFORE};

pub(crate) const MOST_ROWS: usize = 1000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UsageInstance {
    pub instance_id: String,
    pub script: String,
    pub bucket: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UsageRow {
    pub instance_id: String,
    pub on_day: String,
    pub meter: Meter,
    pub amount: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageWrite {
    pub instance_id: String,
    pub on_day: Date,
    pub meter: Meter,
    pub amount: u64,
}

fn day_word(day: Date) -> String {
    format!("{day}")
}

fn day_bounds(day: Date) -> (Timestamp, Timestamp) {
    let start = midnight(day);
    let next = day.tomorrow().unwrap_or(day);
    let end = midnight(next);
    (start, end)
}

fn meter_of(row: &dyn openmind_ports::database::Row) -> Result<Meter, DbFault> {
    let word = row.text("meter")?;
    Meter::read(&word).ok_or(DbFault::Corrupt { column: "meter" })
}

fn read_day(row: &dyn openmind_ports::database::Row) -> Result<Date, DbFault> {
    let word = row.text("on_day")?;
    word.parse::<Date>()
        .map_err(|_| DbFault::Corrupt { column: "on_day" })
}

fn amount_int(amount: u64) -> Result<SqlValue, DbFault> {
    i64::try_from(amount)
        .map(SqlValue::from)
        .map_err(|_| DbFault::TooLarge)
}

fn has_usage_row(
    tx: &impl Sql,
    instance_id: &str,
    day: Date,
    meter: Meter,
) -> Result<bool, DbFault> {
    let found = tx.rows(
        "SELECT 1 AS n FROM usage_days
         WHERE instance_id = ? AND on_day = ? AND meter = ? LIMIT 1",
        &[
            text(instance_id),
            text(&day_word(day)),
            text(meter.as_str()),
        ],
        |row| row.int("n"),
    )?;
    Ok(!found.is_empty())
}

/// Whether every instance that lived on `day` has both provider meters for it.
pub(crate) fn day_read(tx: &impl Sql, day: Date) -> Result<bool, DbFault> {
    let (start, end) = day_bounds(day);
    for life in read_lives(tx)? {
        if !lived_in(life.made_at, life.deleted_at, start, end) {
            continue;
        }
        for meter in PROVIDER_METERS {
            if !has_usage_row(tx, &life.instance_id, day, meter)? {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

impl<D: Database> Book<D> {
    pub fn usage_instances(&self, day: Date) -> Result<Vec<UsageInstance>, BookFault> {
        let (start, end) = day_bounds(day);
        self.database()
            .look(|tx| Ok(read_instances(&read_lives(tx)?, start, end)))
    }

    pub fn write_usage_day(
        &self,
        day: Date,
        rows: &[(String, Meter, u64)],
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            for (instance_id, meter, amount) in rows {
                tx.run(
                    "INSERT INTO usage_days (instance_id, on_day, meter, amount)
                     VALUES (?, ?, ?, ?)
                     ON CONFLICT(instance_id, on_day, meter)
                     DO UPDATE SET amount = excluded.amount",
                    &[
                        text(instance_id),
                        text(&day_word(day)),
                        text(meter.as_str()),
                        amount_int(*amount)?,
                    ],
                )?;
            }
            Ok(())
        })
    }

    pub fn put_usage(
        &self,
        rows: &[UsageWrite],
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        if rows.len() > MOST_ROWS {
            return Err(Refusal::TooMany.into());
        }
        let today = today_utc(now);
        if rows.iter().any(|row| row.on_day > today) {
            return Err(Refusal::NotAllowed.into());
        }
        self.database().transact(|tx| {
            for row in rows {
                ensure_instance(tx, &row.instance_id)?;
                tx.run(
                    "INSERT INTO usage_days (instance_id, on_day, meter, amount)
                     VALUES (?, ?, ?, ?)
                     ON CONFLICT(instance_id, on_day, meter)
                     DO UPDATE SET amount = excluded.amount",
                    &[
                        text(&row.instance_id),
                        text(&day_word(row.on_day)),
                        text(row.meter.as_str()),
                        amount_int(row.amount)?,
                    ],
                )?;
            }
            note(tx, asked_by, "usage.put", None, now)?;
            Ok(())
        })
    }

    pub fn usage_rows(&self, month: Option<Month>) -> Result<Vec<UsageRow>, BookFault> {
        self.database().look(|tx| {
            let found = match month {
                Some(month) => tx.rows(
                    "SELECT instance_id, on_day, meter, amount FROM usage_days
                     WHERE on_day >= ? AND on_day <= ?
                     ORDER BY on_day, instance_id, meter",
                    &[
                        text(&day_word(month.first())),
                        text(&day_word(month.last())),
                    ],
                    read_usage_row,
                )?,
                None => tx.rows(
                    "SELECT instance_id, on_day, meter, amount FROM usage_days
                     ORDER BY on_day, instance_id, meter",
                    &[],
                    read_usage_row,
                )?,
            };
            Ok(found)
        })
    }

    pub fn sweep_day(&self, name: &str) -> Result<Option<Date>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT on_day FROM sweep_days WHERE name = ?",
                &[text(name)],
                read_day,
            )?;
            Ok(first(found))
        })
    }

    pub fn mark_sweep_day(&self, name: &str, day: Date) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            tx.run(
                "INSERT INTO sweep_days (name, on_day) VALUES (?, ?)
                 ON CONFLICT(name) DO UPDATE SET on_day = excluded.on_day",
                &[text(name), text(&day_word(day))],
            )?;
            Ok(())
        })
    }

    pub fn is_day_read(&self, day: Date) -> Result<bool, BookFault> {
        Ok(self.database().look(|tx| day_read(tx, day))?)
    }

    /// The unread days among the 30 days before `today`, newest first.
    pub fn unread_days(&self, today: Date) -> Result<Vec<Date>, BookFault> {
        Ok(self.database().look(|tx| collect_unread(tx, today))?)
    }
}

fn collect_unread(tx: &impl Sql, today: Date) -> Result<Vec<Date>, DbFault> {
    let mut days = Vec::new();
    let Some(mut day) = today.yesterday().ok() else {
        return Ok(days);
    };
    for _ in 0..UNREAD_DAYS_BEFORE {
        if !day_read(tx, day)? {
            days.push(day);
        }
        let Some(previous) = day.yesterday().ok() else {
            break;
        };
        day = previous;
    }
    Ok(days)
}

fn read_instances(lives: &[InstanceLife], start: Timestamp, end: Timestamp) -> Vec<UsageInstance> {
    lives
        .iter()
        .filter(|life| lived_in(life.made_at, life.deleted_at, start, end))
        .map(|life| UsageInstance {
            instance_id: life.instance_id.clone(),
            script: life.name.clone(),
            bucket: format!("instance-{}", life.name),
        })
        .collect()
}

fn read_usage_row(row: &dyn openmind_ports::database::Row) -> Result<UsageRow, DbFault> {
    let amount = number::<u64>(row, "amount")?;
    Ok(UsageRow {
        instance_id: row.text("instance_id")?,
        on_day: row.text("on_day")?,
        meter: meter_of(row)?,
        amount,
    })
}

fn ensure_instance(tx: &impl Sql, instance_id: &str) -> Result<(), BookFault> {
    let known = tx.rows(
        "SELECT 1 AS n FROM instances WHERE instance_id = ?",
        &[text(instance_id)],
        |row| row.int("n"),
    )?;
    if known.is_empty() {
        return Err(BookFault::NotThere);
    }
    Ok(())
}
