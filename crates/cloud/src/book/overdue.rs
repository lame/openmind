//! Who still owes money, and the doors that follow from it.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::{Database, DbFault, Sql};

use super::audit::note;
use super::operations::{OperationWrite, insert_operation};
use super::rows::{at, first, text};
use super::{Book, BookFault, InvoiceState, Refusal};
use crate::operation::{Kind, Operation};
use crate::overdue::{DoorBy, Standing, door_for, is_more_open, less_open, standing};
use crate::run::Door;

const PAYMENT_OPERATOR: &str = "payment";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OverdueReport {
    pub changed: bool,
    pub began: u32,
}

struct DoorFacts {
    instance_id: String,
    door: Door,
    door_by: DoorBy,
    door_asked: Door,
    is_busy: bool,
}

struct DoorJob<'a, S: Sql> {
    tx: &'a S,
    ids: &'a dyn IdSource,
    now: Timestamp,
    report: OverdueReport,
}

fn read_day(row: &dyn openmind_ports::database::Row) -> Result<Option<Date>, DbFault> {
    let Some(word) = row.maybe_text("due_on")? else {
        return Ok(None);
    };
    word.parse::<Date>()
        .map(Some)
        .map_err(|_| DbFault::Corrupt { column: "due_on" })
}

pub(crate) fn standing_at(
    tx: &impl Sql,
    account_id: &str,
    today: Date,
) -> Result<Standing, DbFault> {
    let invoices = tx.rows(
        "SELECT invoice_id, due_on FROM invoices
         WHERE account_id = ? AND state = 'sent' AND due_on IS NOT NULL
         ORDER BY due_on ASC, rowid ASC LIMIT 1",
        &[text(account_id)],
        |row| Ok((row.text("invoice_id")?, read_day(row)?)),
    )?;
    let Some((invoice_id, due_on)) = first(invoices) else {
        return Ok(Standing::Paid);
    };
    let counted = tx.rows(
        "SELECT count(*) AS n FROM notices WHERE account_id = ? AND invoice_id = ?",
        &[text(account_id), text(&invoice_id)],
        |row| row.int("n"),
    )?;
    let notices = first(counted).unwrap_or(0);
    let notices = u32::try_from(notices).unwrap_or(u32::MAX);
    Ok(standing(due_on, today, notices))
}

fn stored_standing(tx: &impl Sql, account_id: &str) -> Result<Option<Standing>, DbFault> {
    let found = tx.rows(
        "SELECT standing FROM accounts WHERE account_id = ?",
        &[text(account_id)],
        |row| {
            let Some(word) = row.maybe_text("standing")? else {
                return Ok(None);
            };
            Standing::read(&word)
                .map(Some)
                .ok_or(DbFault::Corrupt { column: "standing" })
        },
    )?;
    Ok(first(found).flatten())
}

fn read_doors(tx: &impl Sql, account_id: &str) -> Result<Vec<DoorFacts>, DbFault> {
    let rows = tx.rows(
        "SELECT instance_id, door, door_by, door_asked FROM instances
         WHERE account_id = ? AND state = 'running' AND moved_at IS NULL ORDER BY number",
        &[text(account_id)],
        |row| {
            let door_word = row.text("door")?;
            let door = Door::read(&door_word).ok_or(DbFault::Corrupt { column: "door" })?;
            let by_word = row.text("door_by")?;
            let door_by = DoorBy::read(&by_word).ok_or(DbFault::Corrupt { column: "door_by" })?;
            let asked_word = row.text("door_asked")?;
            let door_asked = Door::read(&asked_word).ok_or(DbFault::Corrupt {
                column: "door_asked",
            })?;
            Ok((row.text("instance_id")?, door, door_by, door_asked))
        },
    )?;
    let mut facts = Vec::new();
    for (instance_id, door, door_by, door_asked) in rows {
        let busy = tx.rows(
            "SELECT 1 AS n FROM operations
             WHERE instance_id = ? AND state IN ('running','needs_person','waiting') LIMIT 1",
            &[text(&instance_id)],
            |row| row.int("n"),
        )?;
        facts.push(DoorFacts {
            instance_id,
            door,
            door_by,
            door_asked,
            is_busy: !busy.is_empty(),
        });
    }
    Ok(facts)
}

impl<S: Sql> DoorJob<'_, S> {
    fn set_door(&mut self, instance_id: &str, door: Door) -> Result<(), DbFault> {
        self.tx.run(
            "UPDATE instances SET door = ?, door_by = 'payment' WHERE instance_id = ?",
            &[text(door.as_str()), text(instance_id)],
        )?;
        note(
            self.tx,
            PAYMENT_OPERATOR,
            "instance.set_door",
            Some(instance_id),
            self.now,
        )?;
        self.report.changed = true;
        Ok(())
    }

    fn begin(&mut self, instance_id: &str, kind: Kind) -> Result<(), BookFault> {
        let operation_id = self.ids.next("opr");
        let action = format!("operation.{}", kind.as_str());
        let operation = Operation::begin(kind, self.now);
        insert_operation(
            self.tx,
            &OperationWrite {
                operation_id: &operation_id,
                instance_id,
                operation: &operation,
                asked_by: PAYMENT_OPERATOR,
                now: self.now,
            },
        )?;
        note(
            self.tx,
            PAYMENT_OPERATOR,
            &action,
            Some(&operation_id),
            self.now,
        )?;
        self.tx.run(
            "UPDATE instances SET door_by = 'payment' WHERE instance_id = ?",
            &[text(instance_id)],
        )?;
        self.report.changed = true;
        self.report.began = self.report.began.saturating_add(1);
        Ok(())
    }

    /// Answers whether nothing was left undone for this door.
    fn apply(
        &mut self,
        facts: &DoorFacts,
        wanted: Standing,
        is_changed: bool,
    ) -> Result<bool, BookFault> {
        let desired = less_open(door_for(wanted), facts.door_asked);
        if facts.door == desired {
            return Ok(true);
        }
        if facts.door_by == DoorBy::Operator && (!is_changed || is_more_open(desired, facts.door)) {
            return Ok(true);
        }
        if facts.is_busy {
            return Ok(false);
        }
        match (desired, facts.door) {
            (Door::Closed, _) => self.begin(&facts.instance_id, Kind::Suspend)?,
            (Door::Open, Door::Closed) => self.begin(&facts.instance_id, Kind::Resume)?,
            (Door::Open, Door::ReadOnly) | (Door::ReadOnly, Door::Open) => {
                self.set_door(&facts.instance_id, desired)?;
            }
            (Door::ReadOnly, Door::Closed) => {
                if facts.door_by == DoorBy::Payment {
                    self.begin(&facts.instance_id, Kind::Resume)?;
                    return Ok(false);
                }
            }
            (Door::Open, Door::Open) | (Door::ReadOnly, Door::ReadOnly) => {}
        }
        Ok(true)
    }
}

impl<D: Database> Book<D> {
    pub fn add_notice(
        &self,
        account_id: &str,
        invoice_id: &str,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let invoice = tx.rows(
                "SELECT account_id, state FROM invoices WHERE invoice_id = ?",
                &[text(invoice_id)],
                |row| {
                    let word = row.text("state")?;
                    let state =
                        InvoiceState::read(&word).ok_or(DbFault::Corrupt { column: "state" })?;
                    Ok((row.text("account_id")?, state))
                },
            )?;
            let Some((owner, state)) = first(invoice) else {
                return Err(BookFault::NotThere);
            };
            if owner != account_id {
                return Err(BookFault::NotThere);
            }
            if state != InvoiceState::Sent {
                return Err(Refusal::NotAllowed.into());
            }
            tx.run(
                "INSERT INTO notices (account_id, invoice_id, at) VALUES (?, ?, ?)",
                &[text(account_id), text(invoice_id), at(now)],
            )?;
            note(tx, asked_by, "account.notice", Some(account_id), now)?;
            Ok(())
        })
    }

    pub fn overdue(&self, ids: &dyn IdSource, now: Timestamp) -> Result<OverdueReport, BookFault> {
        let today = crate::month::today_utc(now);
        let day = format!("{today}");
        self.database().transact(|tx| {
            let accounts = tx.rows(
                "SELECT account_id FROM accounts ORDER BY created_at, account_id",
                &[],
                |row| row.text("account_id"),
            )?;
            let mut job = DoorJob {
                tx,
                ids,
                now,
                report: OverdueReport::default(),
            };
            for account_id in accounts {
                settle_account(&mut job, &account_id, today, &day)?;
            }
            Ok(job.report)
        })
    }
}

fn is_marked_today(tx: &impl Sql, mark: &str, day: &str) -> Result<bool, DbFault> {
    let done = tx.rows(
        "SELECT on_day FROM sweep_days WHERE name = ?",
        &[text(mark)],
        |row| row.text("on_day"),
    )?;
    Ok(first(done).as_deref() == Some(day))
}

fn settle_account<S: Sql>(
    job: &mut DoorJob<'_, S>,
    account_id: &str,
    today: Date,
    day: &str,
) -> Result<(), BookFault> {
    let mark = format!("overdue:{account_id}");
    if is_marked_today(job.tx, &mark, day)? {
        return Ok(());
    }
    let wanted = standing_at(job.tx, account_id, today)?;
    let stored = stored_standing(job.tx, account_id)?;
    let is_changed = stored != Some(wanted);
    let mut is_unfinished = false;
    for facts in read_doors(job.tx, account_id)? {
        if !job.apply(&facts, wanted, is_changed)? {
            is_unfinished = true;
        }
    }
    if is_unfinished {
        return Ok(());
    }
    if is_changed {
        job.tx.run(
            "UPDATE accounts SET standing = ? WHERE account_id = ?",
            &[text(wanted.as_str()), text(account_id)],
        )?;
    }
    if wanted != Standing::Paid {
        job.tx.run(
            "INSERT INTO sweep_days (name, on_day) VALUES (?, ?)
             ON CONFLICT(name) DO UPDATE SET on_day = excluded.on_day",
            &[text(&mark), text(day)],
        )?;
    }
    Ok(())
}
