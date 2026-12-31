//! Where a move in waits for an operator, and how it goes on from there.

use jiff::Timestamp;
use openmind_ports::database::{Database, DbFault, Sql};

use super::rows::{at, first, release, text};
use super::{Book, BookFault};
use crate::operation::{Release, State, Step};
use crate::run::SealedKey;

/// A waiting operation, as the operator's request found it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WaitingOperation {
    pub operation_id: String,
    pub revision: i64,
}

/// A move in operation that a call-off may reach.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MoveOperation {
    pub operation_id: String,
    pub revision: i64,
    pub step: Step,
    pub state: State,
}

fn move_in_ticket_used_in(tx: &impl Sql, instance_id: &str) -> Result<bool, DbFault> {
    let found = tx.rows(
        "SELECT
           EXISTS (SELECT 1 FROM operations
                   WHERE instance_id = ?1 AND kind = 'move_in') AS is_move_in,
           EXISTS (SELECT 1 FROM operations
                   WHERE instance_id = ?1 AND kind = 'move_in'
                     AND step NOT IN ('make_bucket', 'put_script', 'give_address',
                                      'wait_for_ticket')) AS is_past,
           EXISTS (SELECT 1 FROM sealed_keys WHERE instance_id = ?1) AS has_sealed",
        &[text(instance_id)],
        |row| {
            Ok((
                row.int("is_move_in")?,
                row.int("is_past")?,
                row.int("has_sealed")?,
            ))
        },
    )?;
    Ok(
        first(found).is_some_and(|(is_move_in, is_past, has_sealed)| {
            is_move_in != 0 && (is_past != 0 || has_sealed != 0)
        }),
    )
}

fn read_waiting(
    tx: &impl Sql,
    instance_id: &str,
    step: Step,
) -> Result<Option<WaitingOperation>, DbFault> {
    let found = tx.rows(
        "SELECT operation_id, revision FROM operations
         WHERE instance_id = ? AND state = 'waiting' AND step = ?
         ORDER BY rowid DESC LIMIT 1",
        &[text(instance_id), text(step.as_str())],
        |row| {
            Ok(WaitingOperation {
                operation_id: row.text("operation_id")?,
                revision: row.int("revision")?,
            })
        },
    )?;
    Ok(first(found))
}

fn read_move_operation(tx: &impl Sql, instance_id: &str) -> Result<Option<MoveOperation>, DbFault> {
    let found = tx.rows(
        "SELECT operation_id, revision, step, state FROM operations
         WHERE instance_id = ? AND kind = 'move_in'
           AND step IN ('rehearse','wait_for_word','move_over')
           AND state IN ('running','waiting','needs_person')
         ORDER BY rowid DESC LIMIT 1",
        &[text(instance_id)],
        |row| {
            let step_word = row.text("step")?;
            let step = Step::read(&step_word).ok_or(DbFault::Corrupt { column: "step" })?;
            let state_word = row.text("state")?;
            let state = State::read(&state_word).ok_or(DbFault::Corrupt { column: "state" })?;
            Ok(MoveOperation {
                operation_id: row.text("operation_id")?,
                revision: row.int("revision")?,
                step,
                state,
            })
        },
    )?;
    Ok(first(found))
}

impl<D: Database> Book<D> {
    /// Whether this instance was made by `move_in` and its ticket has been used.
    pub fn move_in_ticket_used(&self, instance_id: &str) -> Result<bool, BookFault> {
        self.database()
            .look(|tx| move_in_ticket_used_in(tx, instance_id))
            .map_err(BookFault::from)
    }

    pub fn newer_release(&self, current: &Release) -> Result<Option<Release>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT release, upgrades_from FROM releases WHERE channel = 'offered'",
                &[],
                |row| Ok((release(row, "release")?, release(row, "upgrades_from")?)),
            )?;
            Ok(found
                .into_iter()
                .filter(|(newer, from)| newer > current && from <= current)
                .map(|(newer, _)| newer)
                .max())
        })
    }

    pub fn waiting_at(
        &self,
        instance_id: &str,
        step: Step,
    ) -> Result<Option<WaitingOperation>, BookFault> {
        self.database()
            .look(|tx| read_waiting(tx, instance_id, step))
            .map_err(BookFault::from)
    }

    pub fn keep_sealed_at(
        &self,
        operation_id: &str,
        revision: i64,
        copy: &SealedKey,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.keep_sealed_copy(operation_id, revision, copy, now)
    }

    pub fn is_key_on_its_way_at(
        &self,
        operation_id: &str,
        revision: i64,
        now: Timestamp,
    ) -> Result<bool, BookFault> {
        self.key_on_its_way(operation_id, revision, now)
    }

    /// The operation goes on from a wait to `step`, as running.
    pub fn move_on(
        &self,
        operation_id: &str,
        revision: i64,
        step: Step,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let changed = tx.run(
                "UPDATE operations
                 SET step = ?, state = 'running', looks = 0, faults = 0, due_at = ?,
                     ended_at = NULL, last_fault = NULL, revision = revision + 1
                 WHERE operation_id = ? AND state = 'waiting' AND revision = ?",
                &[
                    text(step.as_str()),
                    at(now),
                    text(operation_id),
                    revision.into(),
                ],
            )?;
            if changed == 0 {
                return Err(BookFault::NotThere);
            }
            Ok(())
        })
    }

    pub fn move_operation_at(&self, instance_id: &str) -> Result<Option<MoveOperation>, BookFault> {
        self.database()
            .look(|tx| read_move_operation(tx, instance_id))
            .map_err(BookFault::from)
    }

    /// Makes an operation that waits or waits for a person run again after a call-off.
    pub fn resume_after_call_off(
        &self,
        operation_id: &str,
        revision: i64,
        step: Step,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let changed = tx.run(
                "UPDATE operations
                 SET step = ?, state = 'running', looks = 0, faults = 0, due_at = ?,
                     ended_at = NULL, last_fault = NULL, revision = revision + 1
                 WHERE operation_id = ? AND revision = ?
                   AND state IN ('running','waiting','needs_person')",
                &[
                    text(step.as_str()),
                    at(now),
                    text(operation_id),
                    revision.into(),
                ],
            )?;
            if changed == 0 {
                return Err(BookFault::NotThere);
            }
            Ok(())
        })
    }
}
