//! Companies' instances, and the names they run under.

use jiff::Timestamp;
use openmind_ports::ambient::IdSource;
use openmind_ports::database::{Database, DbFault, Row, Sql};

use super::audit::note;
use super::names::is_good_name;
use super::operations::{OperationWrite, insert_operation, read_standing};
use super::rows::{
    at, door, first, instance_state, maybe_release, newest_operation, number, text, time,
};
use super::{Book, BookFault, InstanceRow, InstanceState, NewInstance, Refusal};
use crate::cloudflare::Entry;
use crate::operation::{Kind, Operation, Release};
use crate::run::{Door, Instance};

/// What the book says about one host name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Address {
    /// Running now: the entry the directory should hold.
    Running(Entry),
    /// Not running, with an operation going on: leave the address alone.
    Holding,
    /// Known and not running, with no operation going on: the address must go.
    Gone,
    /// No instance has this host name.
    Unknown,
}

pub(crate) fn hosted_instance(
    name: &str,
    domain: &str,
    number: u32,
    release: Option<Release>,
    door: Door,
) -> Instance {
    Instance {
        script: name.to_owned(),
        bucket: format!("instance-{name}"),
        hostname: format!("{name}.{domain}"),
        release,
        door,
        number,
    }
}

struct InstanceWriting<'a> {
    ids: &'a dyn IdSource,
    new: &'a NewInstance,
    kind: Kind,
    asked_by: &'a str,
    now: Timestamp,
}

fn has_row(tx: &impl Sql, sql: &'static str, value: &str) -> Result<bool, DbFault> {
    let found = tx.rows(sql, &[text(value)], |row| row.int("n"))?;
    Ok(first(found).is_some())
}

fn check_new(tx: &impl Sql, new: &NewInstance) -> Result<(), BookFault> {
    if new.ring > 3 {
        return Err(Refusal::RingNotGood.into());
    }
    if !is_good_name(&new.name) {
        return Err(Refusal::NameNotGood.into());
    }
    let taken = has_row(tx, "SELECT 1 AS n FROM instances WHERE name = ?", &new.name)?;
    if taken {
        return Err(Refusal::NameTaken.into());
    }
    let account = has_row(
        tx,
        "SELECT 1 AS n FROM accounts WHERE account_id = ?",
        &new.account_id,
    )?;
    if !account {
        return Err(BookFault::NotThere);
    }
    let offered = has_row(
        tx,
        "SELECT 1 AS n FROM releases WHERE release = ? AND channel = 'offered'",
        new.release.as_str(),
    )?;
    if !offered {
        return Err(Refusal::NotOffered.into());
    }
    Ok(())
}

fn next_number(tx: &impl Sql) -> Result<u32, DbFault> {
    let found = tx.rows(
        "SELECT coalesce(max(number), 0) + 1 AS number FROM instances",
        &[],
        |row| row.int("number"),
    )?;
    let found = first(found).ok_or(DbFault::Corrupt { column: "number" })?;
    let number = u32::try_from(found).map_err(|_| DbFault::Corrupt { column: "number" })?;
    Ok(number)
}

impl<D: Database> Book<D> {
    pub fn make_instance(
        &self,
        ids: &dyn IdSource,
        new: &NewInstance,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<String, BookFault> {
        self.make_instance_of(InstanceWriting {
            ids,
            new,
            kind: Kind::Create,
            asked_by,
            now,
        })
    }

    pub fn make_move_in(
        &self,
        ids: &dyn IdSource,
        new: &NewInstance,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<String, BookFault> {
        self.make_instance_of(InstanceWriting {
            ids,
            new,
            kind: Kind::MoveIn,
            asked_by,
            now,
        })
    }

    fn make_instance_of(&self, write: InstanceWriting<'_>) -> Result<String, BookFault> {
        let InstanceWriting {
            ids,
            new,
            kind,
            asked_by,
            now,
        } = write;
        self.database().transact(|tx| {
            check_new(tx, new)?;
            let number = next_number(tx)?;
            let instance_id = ids.next("ins");
            let operation_id = ids.next("opr");
            let operation = Operation::begin(kind, now);
            tx.run(
                "INSERT INTO instances
                 (instance_id, account_id, number, name, release, ring, door, state, created_at)
                 VALUES (?, ?, ?, ?, ?, ?, 'closed', 'making', ?)",
                &[
                    text(&instance_id),
                    text(&new.account_id),
                    i64::from(number).into(),
                    text(&new.name),
                    text(new.release.as_str()),
                    i64::from(new.ring).into(),
                    at(now),
                ],
            )?;
            insert_operation(
                tx,
                &OperationWrite {
                    operation_id: &operation_id,
                    instance_id: &instance_id,
                    operation: &operation,
                    asked_by,
                    now,
                },
            )?;
            note(tx, asked_by, "instance.make", Some(&instance_id), now)?;
            Ok(instance_id)
        })
    }

    pub fn set_door(
        &self,
        instance_id: &str,
        door: Door,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let Some(standing) = read_standing(tx, instance_id)? else {
                return Err(BookFault::NotThere);
            };
            if let Err(refusal) = may_set_door(&standing, door) {
                return Err(refusal.into());
            }
            tx.run(
                "UPDATE instances SET door = ?, door_asked = ?, door_by = 'operator'
                 WHERE instance_id = ?",
                &[text(door.as_str()), text(door.as_str()), text(instance_id)],
            )?;
            note(tx, asked_by, "instance.set_door", Some(instance_id), now)?;
            Ok(())
        })
    }

    pub fn instances(&self) -> Result<Vec<InstanceRow>, BookFault> {
        self.database().look(|tx| {
            let mut found = tx.rows(
                "SELECT instance_id, account_id, number, name, release, ring, door, state,
                        created_at, moved_at, moved_to
                 FROM instances ORDER BY number",
                &[],
                read_instance,
            )?;
            for row in &mut found {
                let id = row.instance_id.clone();
                row.operation = newest_operation(tx, &id)?;
            }
            Ok(found)
        })
    }

    pub fn instance(&self, id: &str) -> Result<Option<InstanceRow>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT instance_id, account_id, number, name, release, ring, door, state,
                        created_at, moved_at, moved_to
                 FROM instances WHERE instance_id = ?",
                &[text(id)],
                read_instance,
            )?;
            let Some(mut row) = first(found) else {
                return Ok(None);
            };
            row.operation = newest_operation(tx, id)?;
            Ok(Some(row))
        })
    }

    /// The host name and entry of every instance that is running now.
    pub fn directory(&self) -> Result<Vec<(String, Entry)>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT name, door FROM instances WHERE state = 'running' ORDER BY number",
                &[],
                |row| {
                    let script = row.text("name")?;
                    let door = door(row, "door")?;
                    let hostname = format!("{script}.{}", self.domain());
                    Ok((hostname, Entry { script, door }))
                },
            )?;
            Ok(found)
        })
    }

    /// What the book says now about one host name.
    pub fn entry(&self, hostname: &str) -> Result<Address, BookFault> {
        let Some(name) = hostname
            .strip_suffix(self.domain())
            .and_then(|rest| rest.strip_suffix('.'))
            .filter(|name| !name.is_empty())
        else {
            return Ok(Address::Unknown);
        };
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT instance_id, name, door, state FROM instances WHERE name = ?",
                &[text(name)],
                |row| {
                    Ok((
                        row.text("instance_id")?,
                        row.text("name")?,
                        door(row, "door")?,
                        instance_state(row, "state")?,
                    ))
                },
            )?;
            let Some((instance_id, script, door, state)) = first(found) else {
                return Ok(Address::Unknown);
            };
            if has_unfinished_delete(tx, &instance_id)? {
                return Ok(Address::Holding);
            }
            if state != InstanceState::Running {
                return address_when_not_running(tx, &instance_id);
            }
            Ok(Address::Running(Entry { script, door }))
        })
    }
}

fn address_when_not_running(tx: &impl Sql, instance_id: &str) -> Result<Address, BookFault> {
    let busy = tx.rows(
        "SELECT 1 AS n FROM operations
         WHERE instance_id = ? AND state IN ('running','waiting') LIMIT 1",
        &[text(instance_id)],
        |row| row.int("n"),
    )?;
    if busy.is_empty() {
        Ok(Address::Gone)
    } else {
        Ok(Address::Holding)
    }
}

fn has_unfinished_delete(tx: &impl Sql, instance_id: &str) -> Result<bool, DbFault> {
    let found = tx.rows(
        "SELECT 1 AS n FROM operations
         WHERE instance_id = ? AND kind = 'delete'
           AND state IN ('running','needs_person','waiting') LIMIT 1",
        &[text(instance_id)],
        |row| row.int("n"),
    )?;
    Ok(!found.is_empty())
}

fn may_set_door(standing: &super::operations::Standing, door: Door) -> Result<(), Refusal> {
    match standing.state {
        InstanceState::Deleted => Err(Refusal::Deleted),
        InstanceState::Making => Err(Refusal::StillMaking),
        InstanceState::Running => {
            if standing.has_moved_away() {
                return Err(Refusal::Moving);
            }
            if standing.release.is_none() {
                return Err(Refusal::NothingThere);
            }
            if standing.is_busy {
                return Err(Refusal::Busy);
            }
            let is_wanted = matches!(door, Door::Open | Door::ReadOnly);
            let is_now = matches!(standing.door, Door::Open | Door::ReadOnly);
            if is_wanted && is_now {
                Ok(())
            } else {
                Err(Refusal::NotAllowed)
            }
        }
    }
}

fn read_instance(row: &dyn Row) -> Result<InstanceRow, DbFault> {
    Ok(InstanceRow {
        instance_id: row.text("instance_id")?,
        account_id: row.text("account_id")?,
        number: number(row, "number")?,
        name: row.text("name")?,
        release: maybe_release(row, "release")?,
        ring: number(row, "ring")?,
        door: door(row, "door")?,
        state: instance_state(row, "state")?,
        created_at: time(row, "created_at")?,
        moved_at: crate::book::rows::maybe_time(row, "moved_at")?,
        moved_to: row.maybe_text("moved_to")?,
        operation: None,
    })
}
