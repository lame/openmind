//! Beginning an operation, and deciding whether one may begin.

use jiff::Timestamp;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::{Database, DbFault, Sql, SqlValue};

use super::audit::note;
use super::rows::{at, channel, first, instance_state, maybe_release, text};
use super::{Book, BookFault, Channel, InstanceState, NewOperation, Refusal};
use crate::operation::{Kind, Operation, Release, State};
use crate::run::Door;

/// What the database says of an instance when an operator asks for an operation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub state: InstanceState,
    pub door: Door,
    pub release: Option<Release>,
    pub is_busy: bool,
}

/// The release asked for, as far as beginning needs to know it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    pub channel: Channel,
    pub upgrades_from: Release,
}

pub fn may_begin(
    kind: &Kind,
    standing: &Standing,
    candidate: Option<&Candidate>,
) -> Result<(), Refusal> {
    if standing.state == InstanceState::Deleted {
        return Err(Refusal::Deleted);
    }
    if standing.state == InstanceState::Making && !matches!(kind, Kind::Delete) {
        return Err(Refusal::StillMaking);
    }
    if standing.release.is_none() && !matches!(kind, Kind::Delete) {
        return Err(Refusal::NothingThere);
    }
    if standing.is_busy {
        return Err(Refusal::Busy);
    }
    match kind {
        Kind::Create | Kind::Suspend | Kind::Resume => Ok(()),
        Kind::Delete => may_delete(standing),
        Kind::Upgrade { to } => may_upgrade(to, standing.release.as_ref(), candidate),
        Kind::RollBack { to } => may_roll_back(to, standing.release.as_ref(), candidate),
    }
}

fn may_delete(standing: &Standing) -> Result<(), Refusal> {
    if standing.door == Door::Closed {
        Ok(())
    } else {
        Err(Refusal::StillOpen)
    }
}

fn may_upgrade(
    to: &Release,
    current: Option<&Release>,
    candidate: Option<&Candidate>,
) -> Result<(), Refusal> {
    let Some(candidate) = candidate else {
        return Err(Refusal::NotOffered);
    };
    if candidate.channel != Channel::Offered {
        return Err(Refusal::NotOffered);
    }
    let Some(current) = current else {
        return Err(Refusal::NotNewer);
    };
    if to <= current {
        return Err(Refusal::NotNewer);
    }
    if current < &candidate.upgrades_from {
        return Err(Refusal::TooFar);
    }
    Ok(())
}

fn may_roll_back(
    to: &Release,
    current: Option<&Release>,
    candidate: Option<&Candidate>,
) -> Result<(), Refusal> {
    let Some(current) = current else {
        return Err(Refusal::NotOlder);
    };
    if to > current {
        return Err(Refusal::NotOlder);
    }
    if to == current {
        return Ok(());
    }
    let Some(candidate) = candidate else {
        return Err(Refusal::Withdrawn);
    };
    if candidate.channel == Channel::Withdrawn {
        return Err(Refusal::Withdrawn);
    }
    Ok(())
}

pub(crate) fn read_standing(tx: &impl Sql, instance_id: &str) -> Result<Option<Standing>, DbFault> {
    let found = tx.rows(
        "SELECT state, door, release FROM instances WHERE instance_id = ?",
        &[text(instance_id)],
        |row| {
            Ok(Standing {
                state: instance_state(row, "state")?,
                door: super::rows::door(row, "door")?,
                release: maybe_release(row, "release")?,
                is_busy: false,
            })
        },
    )?;
    let Some(mut standing) = first(found) else {
        return Ok(None);
    };
    let busy = tx.rows(
        "SELECT 1 AS n FROM operations
         WHERE instance_id = ? AND state IN ('running','needs_person') LIMIT 1",
        &[text(instance_id)],
        |row| row.int("n"),
    )?;
    standing.is_busy = !busy.is_empty();
    Ok(Some(standing))
}

fn read_candidate(tx: &impl Sql, kind: &Kind) -> Result<Option<Candidate>, DbFault> {
    let to = match kind {
        Kind::Upgrade { to } | Kind::RollBack { to } => to,
        Kind::Create | Kind::Suspend | Kind::Resume | Kind::Delete => return Ok(None),
    };
    let found = tx.rows(
        "SELECT upgrades_from, channel FROM releases WHERE release = ?",
        &[text(to.as_str())],
        |row| {
            Ok(Candidate {
                channel: channel(row, "channel")?,
                upgrades_from: super::rows::release(row, "upgrades_from")?,
            })
        },
    )?;
    Ok(first(found))
}

pub(crate) struct OperationWrite<'a> {
    pub operation_id: &'a str,
    pub instance_id: &'a str,
    pub operation: &'a Operation,
    pub asked_by: &'a str,
    pub now: Timestamp,
}

pub(crate) fn insert_operation(tx: &impl Sql, new: &OperationWrite<'_>) -> Result<(), DbFault> {
    let release = match &new.operation.kind {
        Kind::Upgrade { to } | Kind::RollBack { to } => Some(to.as_str()),
        Kind::Create | Kind::Suspend | Kind::Resume | Kind::Delete => None,
    };
    let due_at = (new.operation.state == State::Running).then_some(new.now);
    let ended_at = matches!(new.operation.state, State::Done | State::Failed).then_some(new.now);
    tx.run(
        "INSERT INTO operations
         (operation_id, instance_id, kind, release, step, state, looks, faults, revision,
          asked_by, begun_at, due_at, ended_at, last_fault)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?, ?)",
        &[
            text(new.operation_id),
            text(new.instance_id),
            text(new.operation.kind.as_str()),
            release.map_or(SqlValue::Null, text),
            text(new.operation.step.as_str()),
            text(new.operation.state.as_str()),
            i64::from(new.operation.looks).into(),
            i64::from(new.operation.faults).into(),
            text(new.asked_by),
            at(new.operation.begun_at),
            super::rows::maybe_at(due_at),
            super::rows::maybe_at(ended_at),
            new.operation
                .last_fault
                .as_deref()
                .map_or(SqlValue::Null, text),
        ],
    )?;
    Ok(())
}

impl<D: Database> Book<D> {
    pub fn begin(
        &self,
        ids: &dyn IdSource,
        new: &NewOperation,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<String, BookFault> {
        let instance_id = &new.instance_id;
        self.database().transact(|tx| {
            let Some(standing) = read_standing(tx, instance_id)? else {
                return Err(BookFault::NotThere);
            };
            let candidate = read_candidate(tx, &new.kind)?;
            if let Err(refusal) = may_begin(&new.kind, &standing, candidate.as_ref()) {
                return Err(refusal.into());
            }
            let operation_id = ids.next("opr");
            let action = format!("operation.{}", new.kind.as_str());
            let operation = Operation::begin(new.kind.clone(), now);
            insert_operation(
                tx,
                &OperationWrite {
                    operation_id: &operation_id,
                    instance_id,
                    operation: &operation,
                    asked_by,
                    now,
                },
            )?;
            match &new.kind {
                Kind::Suspend => {
                    tx.run(
                        "UPDATE instances SET door_by = 'operator', door_asked = 'closed'
                         WHERE instance_id = ?",
                        &[text(instance_id)],
                    )?;
                }
                Kind::Resume => {
                    tx.run(
                        "UPDATE instances SET door_by = 'operator', door_asked = 'open'
                         WHERE instance_id = ?",
                        &[text(instance_id)],
                    )?;
                }
                Kind::Delete => {
                    tx.run(
                        "UPDATE instances SET door_by = 'operator' WHERE instance_id = ?",
                        &[text(instance_id)],
                    )?;
                }
                Kind::Create | Kind::Upgrade { .. } | Kind::RollBack { .. } => {}
            }
            note(tx, asked_by, &action, Some(&operation_id), now)?;
            Ok(operation_id)
        })
    }
}
