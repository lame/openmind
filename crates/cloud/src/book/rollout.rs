//! Beginning, carrying on and ending a rollout, and moving it forward by one step.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::{Database, DbFault, Sql};
use serde::Serialize;

use super::audit::note;
use super::operations::{OperationWrite, insert_operation};
use super::rows::{
    channel, door, first, instance_state, maybe_release, maybe_time, number, release, text, time,
};
use super::{Book, BookFault, Channel, InstanceState, Refusal};
use crate::operation::{Kind, Operation, Release, State};
use crate::rollout::{
    Company, HealthView, Holding, LeftBehindReason, Next, Origin, Plan, Rollout, RolloutState,
    left_behind, plan as decide,
};

const ROLLOUT_OPERATOR: &str = "rollout";
const CONTROL_OPERATOR: &str = "control";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RolloutRow {
    pub release: Release,
    pub ring: u8,
    pub state: RolloutState,
    pub begun_at: Timestamp,
    pub counts_from: Timestamp,
    pub ended_at: Option<Timestamp>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LeftBehind {
    pub instance_id: String,
    pub name: String,
    pub reason: LeftBehindReason,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RolloutView {
    #[serde(flatten)]
    pub rollout: RolloutRow,
    pub is_security: bool,
    pub upgrades_from: Release,
    pub left_behind: Vec<LeftBehind>,
}

/// What one step of the rollout did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rolled {
    pub began: u32,
    pub stopped: Option<Release>,
}

struct InstanceFacts {
    instance_id: String,
    number: u32,
    ring: u8,
    state: InstanceState,
    door: crate::run::Door,
    release: Option<Release>,
}

type OperationEnd = (Operation, Option<Timestamp>);

struct Exchange {
    is_busy: bool,
    bring_end: Option<Timestamp>,
    origin: Origin,
}

fn read_instance_facts(tx: &impl Sql, instance_id: &str) -> Result<Option<InstanceFacts>, DbFault> {
    let found = tx.rows(
        "SELECT instance_id, number, ring, state, door, release
         FROM instances WHERE instance_id = ?",
        &[text(instance_id)],
        |row| {
            Ok(InstanceFacts {
                instance_id: row.text("instance_id")?,
                number: number(row, "number")?,
                ring: number(row, "ring")?,
                state: instance_state(row, "state")?,
                door: door(row, "door")?,
                release: maybe_release(row, "release")?,
            })
        },
    )?;
    Ok(first(found))
}

fn read_operations(tx: &impl Sql, instance_id: &str) -> Result<Vec<OperationEnd>, DbFault> {
    tx.rows(
        "SELECT kind, release, step, state, looks, faults, begun_at, ended_at, last_fault
         FROM operations WHERE instance_id = ?",
        &[text(instance_id)],
        |row| Ok((super::rows::operation(row)?, maybe_time(row, "ended_at")?)),
    )
}

fn is_busy(rows: &[OperationEnd]) -> bool {
    rows.iter().any(|(operation, _)| {
        matches!(
            operation.state,
            State::Running | State::NeedsPerson | State::Waiting
        )
    })
}

fn upgrade_end(rows: &[OperationEnd], current: Option<&Release>) -> Option<Timestamp> {
    rows.iter()
        .filter(|(operation, _)| matches!(operation.state, State::Done))
        .filter(|(operation, _)| {
            matches!(
                &operation.kind,
                Kind::Upgrade { to } | Kind::RollBack { to } if Some(to) == current
            )
        })
        .filter_map(|(_, ended_at)| *ended_at)
        .max()
}

fn create_end(rows: &[OperationEnd]) -> Option<Timestamp> {
    rows.iter()
        .filter(|(operation, _)| matches!(operation.state, State::Done))
        .filter(|(operation, _)| matches!(operation.kind, Kind::Create | Kind::MoveIn))
        .filter_map(|(_, ended_at)| *ended_at)
        .max()
}

fn summarise_exchange(rows: &[OperationEnd], current: Option<&Release>) -> Exchange {
    let busy = is_busy(rows);
    if let Some(end) = upgrade_end(rows, current) {
        return Exchange {
            is_busy: busy,
            bring_end: Some(end),
            origin: Origin::Upgraded,
        };
    }
    let made = create_end(rows);
    Exchange {
        is_busy: busy,
        bring_end: made,
        origin: if made.is_some() {
            Origin::Made
        } else {
            Origin::Upgraded
        },
    }
}

fn operation_release(kind: &Kind) -> Option<&Release> {
    match kind {
        Kind::Upgrade { to } | Kind::RollBack { to } => Some(to),
        Kind::Create | Kind::Suspend | Kind::Resume | Kind::Delete | Kind::MoveIn => None,
    }
}

fn has_failed_since(rows: &[OperationEnd], target: &Release, counts_from: Timestamp) -> bool {
    rows.iter().any(|(operation, ended_at)| {
        let is_target = operation_release(&operation.kind) == Some(target);
        let is_bad = matches!(operation.state, State::Failed | State::NeedsPerson);
        let when = ended_at.unwrap_or(operation.begun_at);
        is_target && is_bad && when >= counts_from
    })
}

fn is_exchange(kind: &Kind) -> bool {
    matches!(kind, Kind::Upgrade { .. } | Kind::RollBack { .. })
}

fn is_rolled_back(rows: &[OperationEnd], rollout: &Rollout, current: Option<&Release>) -> bool {
    let Some(current) = current else {
        return false;
    };
    if current >= &rollout.release {
        return false;
    }
    let newest = rows
        .iter()
        .filter(|(operation, _)| operation.state == State::Done && is_exchange(&operation.kind))
        .max_by_key(|(operation, ended_at)| {
            (ended_at.unwrap_or(operation.begun_at), operation.begun_at)
        });
    newest.is_some_and(|(operation, _)| {
        matches!(operation.kind, Kind::RollBack { .. }) && operation.begun_at >= rollout.begun_at
    })
}

fn read_health_view(tx: &impl Sql, instance_id: &str) -> Result<Option<HealthView>, DbFault> {
    let found = tx.rows(
        "SELECT is_well, looked_at FROM health WHERE instance_id = ?",
        &[text(instance_id)],
        |row| {
            Ok(HealthView {
                is_well: row.int("is_well")? != 0,
                looked_at: time(row, "looked_at")?,
            })
        },
    )?;
    Ok(first(found))
}

fn read_is_stopping(tx: &impl Sql, instance_id: &str) -> Result<bool, DbFault> {
    let found = tx.rows(
        "SELECT moving_side, moving_state FROM health WHERE instance_id = ?",
        &[text(instance_id)],
        |row| {
            Ok((
                row.maybe_text("moving_side")?,
                row.maybe_text("moving_state")?,
            ))
        },
    )?;
    Ok(first(found).is_some_and(|(side, state)| {
        side.as_deref() == Some("old") && matches!(state.as_deref(), Some("stopping" | "stopped"))
    }))
}

fn read_left_out(tx: &impl Sql, release: &Release) -> Result<BTreeSet<String>, DbFault> {
    let found = tx.rows(
        "SELECT instance_id FROM rollout_left_out WHERE release = ?",
        &[text(release.as_str())],
        |row| row.text("instance_id"),
    )?;
    Ok(found.into_iter().collect())
}

fn read_companies(tx: &impl Sql, rollout: &Rollout) -> Result<Vec<Company>, DbFault> {
    let ids = tx.rows(
        "SELECT instance_id FROM instances WHERE moved_at IS NULL ORDER BY number",
        &[],
        |row| row.text("instance_id"),
    )?;
    let mut companies = Vec::new();
    let left_out = read_left_out(tx, &rollout.release)?;
    for instance_id in ids {
        let Some(facts) = read_instance_facts(tx, &instance_id)? else {
            continue;
        };
        let operations = read_operations(tx, &instance_id)?;
        let exchange = summarise_exchange(&operations, facts.release.as_ref());
        let health = read_health_view(tx, &instance_id)?;
        let is_stopping = read_is_stopping(tx, &instance_id)?;
        let failed_to_release =
            has_failed_since(&operations, &rollout.release, rollout.counts_from);
        let is_rolled_back = is_rolled_back(&operations, rollout, facts.release.as_ref());
        let holding = if left_out.contains(&facts.instance_id) {
            Holding::LeftOut
        } else if is_rolled_back {
            Holding::RolledBack
        } else {
            Holding::None
        };
        companies.push(Company {
            instance_id: facts.instance_id,
            number: facts.number,
            ring: facts.ring,
            state: facts.state,
            door: facts.door,
            release: facts.release,
            is_busy: exchange.is_busy,
            health,
            bring_end: exchange.bring_end,
            origin: exchange.origin,
            failed_to_release,
            holding,
            is_stopping,
        });
    }
    Ok(companies)
}

fn read_running(tx: &impl Sql) -> Result<Option<RolloutRow>, DbFault> {
    let found = tx.rows(
        "SELECT release, ring, state, begun_at, counts_from, ended_at
         FROM rollouts WHERE state = 'running' LIMIT 1",
        &[],
        read_rollout,
    )?;
    Ok(first(found))
}

fn read_rollout(row: &dyn openmind_ports::database::Row) -> Result<RolloutRow, DbFault> {
    let state_word = row.text("state")?;
    let state = RolloutState::read(&state_word).ok_or(DbFault::Corrupt { column: "state" })?;
    Ok(RolloutRow {
        release: release(row, "release")?,
        ring: number(row, "ring")?,
        state,
        begun_at: time(row, "begun_at")?,
        counts_from: time(row, "counts_from")?,
        ended_at: maybe_time(row, "ended_at")?,
    })
}

fn read_release_terms(tx: &impl Sql, target: &Release) -> Result<(Release, bool), DbFault> {
    let found = tx.rows(
        "SELECT upgrades_from, is_security FROM releases WHERE release = ?",
        &[text(target.as_str())],
        |row| Ok((release(row, "upgrades_from")?, row.int("is_security")? != 0)),
    )?;
    first(found).ok_or(DbFault::Corrupt {
        column: "upgrades_from",
    })
}

fn running_rollout_operations(tx: &impl Sql) -> Result<u32, DbFault> {
    let found = tx.rows(
        "SELECT count(*) AS n FROM operations WHERE state = 'running' AND asked_by = ?",
        &[text(ROLLOUT_OPERATOR)],
        |row| row.int("n"),
    )?;
    let count = first(found).unwrap_or(0);
    u32::try_from(count).map_err(|_| DbFault::Corrupt { column: "n" })
}

fn apply_plan(
    tx: &impl Sql,
    ids: &dyn IdSource,
    rollout: &RolloutRow,
    plan: &Plan,
    now: Timestamp,
) -> Result<Rolled, BookFault> {
    match plan.next {
        Next::Ring(ring) => {
            tx.run(
                "UPDATE rollouts SET ring = ? WHERE release = ? AND state = 'running'",
                &[i64::from(ring).into(), text(rollout.release.as_str())],
            )?;
        }
        Next::Wait => {}
        Next::Stop => {
            tx.run(
                "UPDATE rollouts SET state = 'stopped'
                 WHERE release = ? AND state = 'running'",
                &[text(rollout.release.as_str())],
            )?;
            note(
                tx,
                CONTROL_OPERATOR,
                "rollout.stop",
                Some(rollout.release.as_str()),
                now,
            )?;
        }
        Next::Done => {
            tx.run(
                "UPDATE rollouts SET state = 'done', ended_at = ?
                 WHERE release = ? AND state = 'running'",
                &[super::rows::at(now), text(rollout.release.as_str())],
            )?;
        }
    }
    for instance_id in &plan.upgrades {
        let operation_id = ids.next("opr");
        let kind = Kind::Upgrade {
            to: rollout.release.clone(),
        };
        let operation = Operation::begin(kind, now);
        insert_operation(
            tx,
            &OperationWrite {
                operation_id: &operation_id,
                instance_id,
                operation: &operation,
                asked_by: ROLLOUT_OPERATOR,
                now,
            },
        )?;
        note(
            tx,
            ROLLOUT_OPERATOR,
            "operation.upgrade",
            Some(&operation_id),
            now,
        )?;
    }
    Ok(Rolled {
        began: u32::try_from(plan.upgrades.len()).unwrap_or(u32::MAX),
        stopped: matches!(plan.next, Next::Stop).then(|| rollout.release.clone()),
    })
}

impl<D: Database> Book<D> {
    pub fn begin_rollout(
        &self,
        release_wanted: &Release,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let found = tx.rows(
                "SELECT channel FROM releases WHERE release = ?",
                &[text(release_wanted.as_str())],
                |row| channel(row, "channel"),
            )?;
            let Some(current) = first(found) else {
                return Err(BookFault::NotThere);
            };
            if current != Channel::Offered {
                return Err(Refusal::NotOffered.into());
            }
            let active = tx.rows(
                "SELECT 1 AS n FROM rollouts WHERE state IN ('running','stopped') LIMIT 1",
                &[],
                |row| row.int("n"),
            )?;
            if !active.is_empty() {
                return Err(Refusal::Busy.into());
            }
            let existing = tx.rows(
                "SELECT 1 AS n FROM rollouts WHERE release = ? LIMIT 1",
                &[text(release_wanted.as_str())],
                |row| row.int("n"),
            )?;
            if !existing.is_empty() {
                return Err(Refusal::NotAllowed.into());
            }
            tx.run(
                "INSERT INTO rollouts
                 (release, ring, state, begun_at, counts_from, ended_at)
                 VALUES (?, 0, 'running', ?, ?, NULL)",
                &[
                    text(release_wanted.as_str()),
                    super::rows::at(now),
                    super::rows::at(now),
                ],
            )?;
            note(
                tx,
                asked_by,
                "rollout.begin",
                Some(release_wanted.as_str()),
                now,
            )?;
            Ok(())
        })
    }

    pub fn carry_on(
        &self,
        release_wanted: &Release,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.carry_on_leaving_out(release_wanted, &[], asked_by, now)
    }

    pub fn carry_on_leaving_out(
        &self,
        release_wanted: &Release,
        leave_out: &[String],
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let state = rollout_state(tx, release_wanted)?;
            let Some(state) = state else {
                return Err(BookFault::NotThere);
            };
            if state != RolloutState::Stopped {
                return Err(Refusal::NotAllowed.into());
            }
            check_known_instances(tx, leave_out)?;
            tx.run(
                "UPDATE rollouts SET state = 'running', counts_from = ? WHERE release = ?",
                &[super::rows::at(now), text(release_wanted.as_str())],
            )?;
            for instance_id in leave_out {
                tx.run(
                    "INSERT OR IGNORE INTO rollout_left_out (release, instance_id)
                     VALUES (?, ?)",
                    &[text(release_wanted.as_str()), text(instance_id)],
                )?;
            }
            note(
                tx,
                asked_by,
                "rollout.carry_on",
                Some(release_wanted.as_str()),
                now,
            )?;
            Ok(())
        })
    }

    pub fn end_rollout(
        &self,
        release_wanted: &Release,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let state = rollout_state(tx, release_wanted)?;
            let Some(state) = state else {
                return Err(BookFault::NotThere);
            };
            if state == RolloutState::Done {
                return Err(Refusal::NotAllowed.into());
            }
            tx.run(
                "UPDATE rollouts SET state = 'done', ended_at = ? WHERE release = ?",
                &[super::rows::at(now), text(release_wanted.as_str())],
            )?;
            note(
                tx,
                asked_by,
                "rollout.end",
                Some(release_wanted.as_str()),
                now,
            )?;
            Ok(())
        })
    }

    pub fn roll(&self, ids: &dyn IdSource, now: Timestamp) -> Result<Rolled, BookFault> {
        self.database().transact(|tx| {
            let Some(row) = read_running(tx)? else {
                return Ok(Rolled::default());
            };
            let (upgrades_from, is_security) = read_release_terms(tx, &row.release)?;
            let rollout = Rollout {
                release: row.release.clone(),
                ring: row.ring,
                state: row.state,
                begun_at: row.begun_at,
                counts_from: row.counts_from,
                is_security,
                upgrades_from,
                running_operations: running_rollout_operations(tx)?,
            };
            let companies = read_companies(tx, &rollout)?;
            let plan = decide(&rollout, &companies, now);
            apply_plan(tx, ids, &row, &plan, now)
        })
    }

    pub fn rollout_view(&self) -> Result<Option<RolloutView>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT release, ring, state, begun_at, counts_from, ended_at
                 FROM rollouts ORDER BY begun_at DESC, rowid DESC LIMIT 1",
                &[],
                read_rollout,
            )?;
            let Some(row) = first(found) else {
                return Ok(None);
            };
            let (upgrades_from, is_security) = read_release_terms(tx, &row.release)?;
            let rollout = Rollout {
                release: row.release.clone(),
                ring: row.ring,
                state: row.state,
                begun_at: row.begun_at,
                counts_from: row.counts_from,
                is_security,
                upgrades_from: upgrades_from.clone(),
                running_operations: 0,
            };
            let companies = read_companies(tx, &rollout)?;
            let names: BTreeMap<String, String> = tx
                .rows("SELECT instance_id, name FROM instances", &[], |row| {
                    Ok((row.text("instance_id")?, row.text("name")?))
                })?
                .into_iter()
                .collect();
            let left = left_behind(&rollout, &companies)
                .into_iter()
                .map(|held| LeftBehind {
                    name: names.get(&held.instance_id).cloned().unwrap_or_default(),
                    instance_id: held.instance_id,
                    reason: held.reason,
                })
                .collect();
            Ok(Some(RolloutView {
                rollout: row,
                is_security,
                upgrades_from,
                left_behind: left,
            }))
        })
    }
}

fn check_known_instances(tx: &impl Sql, leave_out: &[String]) -> Result<(), BookFault> {
    for instance_id in leave_out {
        let known = tx.rows(
            "SELECT 1 AS n FROM instances WHERE instance_id = ?",
            &[text(instance_id)],
            |row| row.int("n"),
        )?;
        if known.is_empty() {
            return Err(BookFault::NotThere);
        }
    }
    Ok(())
}

fn rollout_state(tx: &impl Sql, release_wanted: &Release) -> Result<Option<RolloutState>, DbFault> {
    let found = tx.rows(
        "SELECT state FROM rollouts WHERE release = ?",
        &[text(release_wanted.as_str())],
        |row| {
            let word = row.text("state")?;
            RolloutState::read(&word).ok_or(DbFault::Corrupt { column: "state" })
        },
    )?;
    Ok(first(found))
}

pub fn roll<D: Database>(
    book: &Book<D>,
    ids: &dyn IdSource,
    now: Timestamp,
) -> Result<Rolled, BookFault> {
    book.roll(ids, now)
}
