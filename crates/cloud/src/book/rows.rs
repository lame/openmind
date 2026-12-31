//! From a column to a type of the rules, and back.

use jiff::Timestamp;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};

use super::{Channel, InstanceState, OperationRow};
use crate::operation::{Kind, Operation, Release, State, Step};
use crate::run::{Door, Moving, MovingSide};

pub fn text(value: &str) -> SqlValue {
    SqlValue::Text(value.to_owned())
}

pub fn at(time: Timestamp) -> SqlValue {
    time.as_millisecond().into()
}

pub fn maybe_at(time: Option<Timestamp>) -> SqlValue {
    time.map(Timestamp::as_millisecond).into()
}

pub fn flag(value: bool) -> SqlValue {
    i64::from(value).into()
}

pub fn time(row: &dyn Row, column: &'static str) -> Result<Timestamp, DbFault> {
    let at = row.int(column)?;
    Timestamp::from_millisecond(at).map_err(|_| DbFault::Corrupt { column })
}

pub fn maybe_time(row: &dyn Row, column: &'static str) -> Result<Option<Timestamp>, DbFault> {
    let Some(at) = row.maybe_int(column)? else {
        return Ok(None);
    };
    Timestamp::from_millisecond(at)
        .map(Some)
        .map_err(|_| DbFault::Corrupt { column })
}

pub fn number<T: TryFrom<i64>>(row: &dyn Row, column: &'static str) -> Result<T, DbFault> {
    row.int(column)?
        .try_into()
        .map_err(|_| DbFault::Corrupt { column })
}

pub fn release(row: &dyn Row, column: &'static str) -> Result<Release, DbFault> {
    let text = row.text(column)?;
    Release::parse(&text).ok_or(DbFault::Corrupt { column })
}

pub fn maybe_release(row: &dyn Row, column: &'static str) -> Result<Option<Release>, DbFault> {
    let Some(text) = row.maybe_text(column)? else {
        return Ok(None);
    };
    Release::parse(&text)
        .map(Some)
        .ok_or(DbFault::Corrupt { column })
}

pub fn door(row: &dyn Row, column: &'static str) -> Result<Door, DbFault> {
    let word = row.text(column)?;
    Door::read(&word).ok_or(DbFault::Corrupt { column })
}

pub fn channel(row: &dyn Row, column: &'static str) -> Result<Channel, DbFault> {
    let word = row.text(column)?;
    Channel::read(&word).ok_or(DbFault::Corrupt { column })
}

pub fn moving(
    row: &dyn Row,
    side_column: &'static str,
    state_column: &'static str,
    to_column: &'static str,
    may_column: &'static str,
) -> Result<Option<Moving>, DbFault> {
    let Some(side_word) = row.maybe_text(side_column)? else {
        return Ok(None);
    };
    let Some(side) = MovingSide::read(&side_word) else {
        return Ok(None);
    };
    let Some(state) = row.maybe_text(state_column)? else {
        return Ok(None);
    };
    let to = row.maybe_text(to_column)?;
    let may_be_deleted = row.maybe_int(may_column)?.unwrap_or(0) != 0;
    Ok(Some(Moving {
        side,
        state,
        to,
        may_be_deleted,
    }))
}

pub fn instance_state(row: &dyn Row, column: &'static str) -> Result<InstanceState, DbFault> {
    let word = row.text(column)?;
    InstanceState::read(&word).ok_or(DbFault::Corrupt { column })
}

pub fn operation(row: &dyn Row) -> Result<Operation, DbFault> {
    let kind_word = row.text("kind")?;
    let release = maybe_release(row, "release")?;
    let kind = Kind::read(&kind_word, release).ok_or(DbFault::Corrupt { column: "kind" })?;
    let step_word = row.text("step")?;
    let step = Step::read(&step_word).ok_or(DbFault::Corrupt { column: "step" })?;
    let state_word = row.text("state")?;
    let state = State::read(&state_word).ok_or(DbFault::Corrupt { column: "state" })?;
    Ok(Operation {
        kind,
        step,
        state,
        looks: number(row, "looks")?,
        faults: number(row, "faults")?,
        begun_at: time(row, "begun_at")?,
        last_fault: row.maybe_text("last_fault")?,
    })
}

pub fn first<T>(rows: Vec<T>) -> Option<T> {
    rows.into_iter().next()
}

pub(crate) fn read_operation_row(row: &dyn Row) -> Result<OperationRow, DbFault> {
    Ok(OperationRow {
        operation_id: row.text("operation_id")?,
        instance_id: row.text("instance_id")?,
        operation: operation(row)?,
        asked_by: row.text("asked_by")?,
        due_at: maybe_time(row, "due_at")?,
        ended_at: maybe_time(row, "ended_at")?,
    })
}

pub(crate) fn newest_operation(
    tx: &impl Sql,
    instance_id: &str,
) -> Result<Option<OperationRow>, DbFault> {
    let sql = "SELECT o.operation_id AS operation_id, o.instance_id AS instance_id,
        o.kind AS kind, o.release AS release, o.step AS step, o.state AS state,
        o.looks AS looks, o.faults AS faults, o.asked_by AS asked_by,
        o.begun_at AS begun_at, o.due_at AS due_at, o.ended_at AS ended_at,
        o.last_fault AS last_fault
        FROM operations o WHERE o.instance_id = ?
        ORDER BY o.begun_at DESC, o.rowid DESC LIMIT 1";
    let found = tx.rows(sql, &[text(instance_id)], read_operation_row)?;
    Ok(first(found))
}
