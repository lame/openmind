//! Carrying operations out and saving each step.

use async_trait::async_trait;
use jiff::Timestamp;
use openmind_ports::database::{Database, DbFault, Sql, SqlValue};

use super::audit::note;
use super::instances::hosted_instance;
use super::rows::{
    at, door, first, maybe_at, maybe_release, number, operation, read_operation_row, text, time,
};
use super::{Book, BookFault, Channel, InstanceState, Job, Kept, OperationRow, Refusal};
use crate::operation::{Kind, Operation, Release, State, Step};
use crate::run::{Desk, Instance, NotSaved, SealedKey, SealedState};

pub(crate) struct Saving<'a> {
    pub operation_id: &'a str,
    pub revision: i64,
    pub instance: &'a Instance,
    pub operation: &'a Operation,
    pub now: Timestamp,
}

impl<D: Database> Book<D> {
    fn save(&self, saving: &Saving<'_>) -> Result<i64, BookFault> {
        self.database().transact(|tx| write_keep(tx, saving))
    }

    pub fn wait_until(
        &self,
        operation_id: &str,
        revision: i64,
        at: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let changed = tx.run(
                "UPDATE operations SET due_at = ?, revision = revision + 1
                 WHERE operation_id = ? AND state = 'running' AND revision = ?",
                &[super::rows::at(at), text(operation_id), revision.into()],
            )?;
            if changed == 0 {
                return Err(BookFault::NotThere);
            }
            Ok(())
        })
    }

    pub fn due(&self, now: Timestamp, at_most: u32) -> Result<Vec<Job>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT o.operation_id AS operation_id, o.instance_id AS instance_id,
                        i.number AS number, i.account_id AS account_id, i.name AS name,
                        i.release AS instance_release, i.door AS door,
                        o.kind AS kind, o.release AS release, o.step AS step, o.state AS state,
                        o.looks AS looks, o.faults AS faults, o.begun_at AS begun_at,
                        o.last_fault AS last_fault, o.revision AS revision
                 FROM operations o JOIN instances i ON i.instance_id = o.instance_id
                 WHERE o.state = 'running' AND o.due_at IS NOT NULL AND o.due_at <= ?
                 ORDER BY o.due_at ASC, o.rowid ASC LIMIT ?",
                &[at(now), i64::from(at_most).into()],
                |row| {
                    let name = row.text("name")?;
                    let instance = hosted_instance(
                        &name,
                        self.domain(),
                        number(row, "number")?,
                        maybe_release(row, "instance_release")?,
                        door(row, "door")?,
                    );
                    Ok(Job {
                        operation_id: row.text("operation_id")?,
                        instance_id: row.text("instance_id")?,
                        account_id: row.text("account_id")?,
                        instance,
                        operation: operation(row)?,
                        revision: row.int("revision")?,
                    })
                },
            )?;
            Ok(found)
        })
    }

    pub fn next_due(&self) -> Result<Option<Timestamp>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT min(due_at) AS due_at FROM operations
                 WHERE state = 'running' AND due_at IS NOT NULL",
                &[],
                |row| row.maybe_int("due_at"),
            )?;
            let Some(at) = first(found).flatten() else {
                return Ok(None);
            };
            Timestamp::from_millisecond(at)
                .map(Some)
                .map_err(|_| DbFault::Corrupt { column: "due_at" }.into())
        })
    }

    pub fn try_again(
        &self,
        operation_id: &str,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let Some(found) = progress(tx, operation_id)? else {
                return Err(BookFault::NotThere);
            };
            if found.state != State::NeedsPerson {
                return Err(Refusal::NotWaiting.into());
            }
            if found.still_installs() {
                check_not_withdrawn(tx, found.target.as_deref())?;
            }
            let begun_at = if found.step == Step::BackUp {
                now
            } else {
                found.begun_at
            };
            let changed = tx.run(
                "UPDATE operations SET state = 'running', looks = 0, faults = 0, due_at = ?,
                   ended_at = NULL, begun_at = ?, revision = revision + 1
                 WHERE operation_id = ? AND state = 'needs_person'",
                &[at(now), super::rows::at(begun_at), text(operation_id)],
            )?;
            if changed == 0 {
                return Err(Refusal::NotWaiting.into());
            }
            note(tx, asked_by, "operation.try_again", Some(operation_id), now)?;
            Ok(())
        })
    }

    pub fn let_go(
        &self,
        operation_id: &str,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let Some(found) = progress(tx, operation_id)? else {
                return Err(BookFault::NotThere);
            };
            if matches!(
                (&found.kind, found.step, found.state),
                (Kind::MoveIn, Step::MoveOver, _)
            ) {
                return Err(Refusal::Moving.into());
            }
            if !matches!(found.state, State::NeedsPerson | State::Waiting) {
                return Err(Refusal::NotWaiting.into());
            }
            let changed = tx.run(
                "UPDATE operations SET state = 'failed', due_at = NULL, ended_at = ?,
                   revision = revision + 1
                 WHERE operation_id = ? AND state IN ('needs_person','waiting')",
                &[at(now), text(operation_id)],
            )?;
            if changed == 0 {
                return Err(Refusal::NotWaiting.into());
            }
            note(tx, asked_by, "operation.let_go", Some(operation_id), now)?;
            Ok(())
        })
    }

    /// The newest first.
    pub fn operations(&self, instance_id: &str) -> Result<Vec<OperationRow>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT o.operation_id AS operation_id, o.instance_id AS instance_id,
                        o.kind AS kind, o.release AS release, o.step AS step, o.state AS state,
                        o.looks AS looks, o.faults AS faults, o.asked_by AS asked_by,
                        o.begun_at AS begun_at, o.due_at AS due_at, o.ended_at AS ended_at,
                        o.last_fault AS last_fault
                 FROM operations o WHERE o.instance_id = ?
                 ORDER BY o.begun_at DESC, o.rowid DESC",
                &[text(instance_id)],
                read_operation_row,
            )?;
            Ok(found)
        })
    }
}

fn write_keep(tx: &impl Sql, saving: &Saving<'_>) -> Result<i64, BookFault> {
    let found = tx.rows(
        "SELECT instance_id FROM operations
         WHERE operation_id = ? AND state = 'running' AND revision = ?",
        &[text(saving.operation_id), saving.revision.into()],
        |row| row.text("instance_id"),
    )?;
    let Some(instance_id) = first(found) else {
        return Err(BookFault::NotThere);
    };
    let operation = saving.operation;
    let due_at = (operation.state == State::Running).then_some(saving.now);
    let ended_at = matches!(operation.state, State::Done | State::Failed).then_some(saving.now);
    let last_fault: SqlValue = operation.last_fault.as_deref().map_or(SqlValue::Null, text);
    let changed = tx.run(
        "UPDATE operations SET step = ?, state = ?, looks = ?, faults = ?, begun_at = ?,
           due_at = ?, ended_at = ?, last_fault = ?, revision = revision + 1
         WHERE operation_id = ? AND state = 'running' AND revision = ?",
        &[
            text(operation.step.as_str()),
            text(operation.state.as_str()),
            i64::from(operation.looks).into(),
            i64::from(operation.faults).into(),
            super::rows::at(operation.begun_at),
            maybe_at(due_at),
            maybe_at(ended_at),
            last_fault,
            text(saving.operation_id),
            saving.revision.into(),
        ],
    )?;
    if changed == 0 {
        return Err(BookFault::NotThere);
    }
    write_instance(tx, &instance_id, saving.instance, operation)?;
    Ok(saving.revision.saturating_add(1))
}

fn write_instance(
    tx: &impl Sql,
    instance_id: &str,
    instance: &Instance,
    operation: &Operation,
) -> Result<(), BookFault> {
    let is_create_done =
        matches!(operation.kind, Kind::Create | Kind::MoveIn) && operation.state == State::Done;
    let is_delete_done = matches!(operation.kind, Kind::Delete) && operation.state == State::Done;
    let new_state = if is_create_done {
        Some(InstanceState::Running)
    } else if is_delete_done {
        Some(InstanceState::Deleted)
    } else {
        None
    };
    let release: SqlValue = instance
        .release
        .as_ref()
        .map_or(SqlValue::Null, |release| text(release.as_str()));
    let changed = match new_state {
        Some(state) => tx.run(
            "UPDATE instances SET release = ?, door = ?, state = ?
             WHERE instance_id = ?",
            &[
                release,
                text(instance.door.as_str()),
                text(state.as_str()),
                text(instance_id),
            ],
        )?,
        None => tx.run(
            "UPDATE instances SET release = ?, door = ? WHERE instance_id = ?",
            &[release, text(instance.door.as_str()), text(instance_id)],
        )?,
    };
    if changed == 0 {
        return Err(BookFault::NotThere);
    }
    if is_delete_done {
        tx.run(
            "DELETE FROM sealed_keys WHERE instance_id = ?",
            &[text(instance_id)],
        )?;
    }
    Ok(())
}

struct Progress {
    kind: Kind,
    step: Step,
    state: State,
    begun_at: Timestamp,
    target: Option<String>,
    /// The release that the instance should have now.
    current: Option<String>,
}

impl Progress {
    /// Whether it goes on to a release that the instance does not have. Putting the one before back
    /// does not.
    fn still_installs(&self) -> bool {
        let is_going_back = matches!(self.step, Step::PutBack | Step::LookAgain);
        !is_going_back && self.target != self.current
    }
}

fn check_not_withdrawn(tx: &impl Sql, target: Option<&str>) -> Result<(), BookFault> {
    let Some(target) = target else {
        return Ok(());
    };
    let channel = tx.rows(
        "SELECT channel FROM releases WHERE release = ?",
        &[text(target)],
        |row| super::rows::channel(row, "channel"),
    )?;
    if first(channel) == Some(Channel::Withdrawn) {
        return Err(Refusal::Withdrawn.into());
    }
    Ok(())
}

fn progress(tx: &impl Sql, operation_id: &str) -> Result<Option<Progress>, DbFault> {
    let found = tx.rows(
        "SELECT o.kind AS kind, o.step AS step, o.state AS state, o.begun_at AS begun_at,
                o.release AS release, i.release AS instance_release
         FROM operations o JOIN instances i ON i.instance_id = o.instance_id
         WHERE o.operation_id = ?",
        &[text(operation_id)],
        |row| {
            let kind_word = row.text("kind")?;
            let release = maybe_release(row, "release")?;
            let kind =
                Kind::read(&kind_word, release).ok_or(DbFault::Corrupt { column: "kind" })?;
            let step_word = row.text("step")?;
            let step = Step::read(&step_word).ok_or(DbFault::Corrupt { column: "step" })?;
            let state_word = row.text("state")?;
            let state = State::read(&state_word).ok_or(DbFault::Corrupt { column: "state" })?;
            Ok(Progress {
                kind,
                step,
                state,
                begun_at: time(row, "begun_at")?,
                target: row.maybe_text("release")?,
                current: row.maybe_text("instance_release")?,
            })
        },
    )?;
    Ok(first(found))
}

#[async_trait(?Send)]
impl<D: Database> Desk for Kept<'_, D> {
    async fn keep(&self, instance: &Instance, operation: &Operation) -> Result<(), NotSaved> {
        let saving = Saving {
            operation_id: self.operation_id,
            revision: self.revision.get(),
            instance,
            operation,
            now: self.clock.now(),
        };
        match self.book.save(&saving) {
            Ok(revision) => {
                self.revision.set(revision);
                Ok(())
            }
            Err(_) => Err(NotSaved),
        }
    }

    async fn keep_sealed(&self, copy: &SealedKey) -> Result<(), NotSaved> {
        let now = self.clock.now();
        let revision = self.revision.get();
        self.book
            .keep_sealed_copy(self.operation_id, revision, copy, now)
            .map_err(|_| NotSaved)
    }

    async fn is_key_on_its_way(&self) -> Result<bool, NotSaved> {
        let now = self.clock.now();
        self.book
            .key_on_its_way(self.operation_id, self.revision.get(), now)
            .map_err(|_| NotSaved)
    }

    async fn has_sealed(&self, root_key: &str) -> Result<SealedState, NotSaved> {
        let now = self.clock.now();
        self.book
            .has_sealed_for(self.operation_id, self.revision.get(), root_key, now)
            .map_err(|_| NotSaved)
    }

    async fn newer_release(&self, current: &Release) -> Result<Option<Release>, NotSaved> {
        self.book.newer_release(current).map_err(|_| NotSaved)
    }
}
