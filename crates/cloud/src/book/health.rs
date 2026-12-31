//! The last look at each instance, and which ones are ill.

use jiff::{SignedDuration, Timestamp};
use openmind_ports::database::{Database, DbFault, Sql, SqlValue};

use super::instances::hosted_instance;
use super::rows::{at, door, first, maybe_at, maybe_release, maybe_time, number, text, time};
use super::{Book, BookFault};
use crate::health::Trouble;
use crate::operation::Release;
use crate::run::{Instance, Moving};

const LOOK_EVERY: SignedDuration = SignedDuration::from_mins(15);

/// One instance that is due a look.
#[derive(Clone, Debug)]
pub struct Look {
    pub instance_id: String,
    pub instance: Instance,
    pub set_up_seen_at: Option<Timestamp>,
}

/// What a look found, for the health row.
#[derive(Clone, Copy, Debug)]
pub struct HealthLook<'a> {
    pub release: Option<&'a Release>,
    pub trouble: Option<Trouble>,
    pub set_up_seen_at: Option<Timestamp>,
    /// Whether the instance answered at all.
    pub has_heard: bool,
    pub moving: Option<&'a Moving>,
    /// The door was published as open just now.
    pub is_door_published_open: bool,
}

struct Before {
    is_well: bool,
    trouble: bool,
    ill_since: Option<Timestamp>,
}

fn read_before(tx: &impl Sql, instance_id: &str) -> Result<Option<Before>, DbFault> {
    let found = tx.rows(
        "SELECT is_well, trouble, ill_since FROM health WHERE instance_id = ?",
        &[text(instance_id)],
        |row| {
            Ok(Before {
                is_well: row.int("is_well")? != 0,
                trouble: row.maybe_text("trouble")?.is_some(),
                ill_since: maybe_time(row, "ill_since")?,
            })
        },
    )?;
    Ok(first(found))
}

fn next_state(
    before: Option<Before>,
    is_troubled: bool,
    looked_at: Timestamp,
) -> (bool, Option<Timestamp>) {
    if !is_troubled {
        return (true, None);
    }
    match before {
        Some(row) if row.trouble || !row.is_well => (false, row.ill_since.or(Some(looked_at))),
        _ => (true, Some(looked_at)),
    }
}

impl<D: Database> Book<D> {
    pub fn looks_due(&self, now: Timestamp, at_most: u32) -> Result<Vec<Look>, BookFault> {
        let cutoff = now.checked_sub(LOOK_EVERY).unwrap_or(Timestamp::MIN);
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT i.instance_id AS instance_id, i.number AS number, i.name AS name,
                        i.release AS release, i.door AS door,
                        h.set_up_seen_at AS set_up_seen_at
                 FROM instances i LEFT JOIN health h ON h.instance_id = i.instance_id
                 WHERE i.state = 'running' AND i.release IS NOT NULL
                   AND (h.looked_at IS NULL OR h.looked_at < ?)
                   AND NOT EXISTS (SELECT 1 FROM operations o
                                   WHERE o.instance_id = i.instance_id
                                     AND o.state IN ('running','waiting'))
                 ORDER BY coalesce(h.looked_at, 0) ASC, i.number ASC LIMIT ?",
                &[at(cutoff), i64::from(at_most).into()],
                |row| {
                    let name = row.text("name")?;
                    let instance = hosted_instance(
                        &name,
                        self.domain(),
                        number(row, "number")?,
                        maybe_release(row, "release")?,
                        door(row, "door")?,
                    );
                    Ok(Look {
                        instance_id: row.text("instance_id")?,
                        instance,
                        set_up_seen_at: maybe_time(row, "set_up_seen_at")?,
                    })
                },
            )?;
            Ok(found)
        })
    }

    pub fn record_health(
        &self,
        instance_id: &str,
        now: Timestamp,
        look: HealthLook<'_>,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            if !is_looked_instance(tx, instance_id)? || is_busy_since(tx, instance_id, now)? {
                return Ok(());
            }
            write_look(tx, instance_id, now, look)?;
            write_moving(tx, instance_id, now, look)?;
            Ok(())
        })
    }

    pub fn health(&self) -> Result<Vec<HealthRow>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT instance_id, looked_at, is_well, release, trouble, ill_since,
                        set_up_seen_at, moving_side, moving_state, moving_to,
                        moving_may_be_deleted
                 FROM health ORDER BY instance_id",
                &[],
                read_health_row,
            )?;
            Ok(found)
        })
    }

    pub fn health_of(&self, instance_id: &str) -> Result<Option<HealthRow>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT instance_id, looked_at, is_well, release, trouble, ill_since,
                        set_up_seen_at, moving_side, moving_state, moving_to,
                        moving_may_be_deleted
                 FROM health WHERE instance_id = ?",
                &[text(instance_id)],
                read_health_row,
            )?;
            Ok(first(found))
        })
    }
}

fn read_health_row(row: &dyn openmind_ports::database::Row) -> Result<HealthRow, DbFault> {
    let trouble_word = row.maybe_text("trouble")?;
    let trouble = match trouble_word {
        Some(word) => Some(Trouble::read(&word).ok_or(DbFault::Corrupt { column: "trouble" })?),
        None => None,
    };
    Ok(HealthRow {
        instance_id: row.text("instance_id")?,
        looked_at: time(row, "looked_at")?,
        is_well: row.int("is_well")? != 0,
        release: maybe_release(row, "release")?,
        trouble,
        ill_since: maybe_time(row, "ill_since")?,
        set_up_seen_at: maybe_time(row, "set_up_seen_at")?,
        moving: super::rows::moving(
            row,
            "moving_side",
            "moving_state",
            "moving_to",
            "moving_may_be_deleted",
        )?,
    })
}

fn is_looked_instance(tx: &impl Sql, instance_id: &str) -> Result<bool, DbFault> {
    let state = tx.rows(
        "SELECT state FROM instances WHERE instance_id = ?",
        &[text(instance_id)],
        |row| row.text("state"),
    )?;
    Ok(first(state).as_deref() == Some("running"))
}

fn is_busy_since(tx: &impl Sql, instance_id: &str, now: Timestamp) -> Result<bool, DbFault> {
    let busy = tx.rows(
        "SELECT 1 AS n FROM operations
         WHERE instance_id = ? AND begun_at >= ? LIMIT 1",
        &[text(instance_id), at(now)],
        |row| row.int("n"),
    )?;
    Ok(!busy.is_empty())
}

fn write_look(
    tx: &impl Sql,
    instance_id: &str,
    now: Timestamp,
    look: HealthLook<'_>,
) -> Result<(), DbFault> {
    let before = read_before(tx, instance_id)?;
    let (is_well, ill_since) = next_state(before, look.trouble.is_some(), now);
    let trouble_word = look
        .trouble
        .as_ref()
        .map_or(SqlValue::Null, |word| text(word.as_str()));
    let release_word = look
        .release
        .map_or(SqlValue::Null, |release| text(release.as_str()));
    let (moving_side, moving_state, moving_to, moving_may_be_deleted) = moving_values(look);
    let is_heard: SqlValue = i64::from(look.has_heard).into();
    tx.run(
        "INSERT INTO health
         (instance_id, looked_at, is_well, release, trouble, ill_since,
          set_up_seen_at, moving_side, moving_state, moving_to,
          moving_may_be_deleted)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT(instance_id) DO UPDATE SET
           looked_at = excluded.looked_at, is_well = excluded.is_well,
           release = excluded.release, trouble = excluded.trouble,
           ill_since = excluded.ill_since,
           set_up_seen_at = excluded.set_up_seen_at,
           moving_side = CASE WHEN ? THEN excluded.moving_side ELSE health.moving_side END,
           moving_state = CASE WHEN ? THEN excluded.moving_state ELSE health.moving_state END,
           moving_to = CASE WHEN ? THEN excluded.moving_to ELSE health.moving_to END,
           moving_may_be_deleted = CASE WHEN ?
             THEN excluded.moving_may_be_deleted ELSE health.moving_may_be_deleted END",
        &[
            text(instance_id),
            at(now),
            i64::from(is_well).into(),
            release_word,
            trouble_word,
            maybe_at(ill_since),
            maybe_at(look.set_up_seen_at),
            moving_side,
            moving_state,
            moving_to,
            moving_may_be_deleted,
            is_heard.clone(),
            is_heard.clone(),
            is_heard.clone(),
            is_heard,
        ],
    )?;
    Ok(())
}

fn moving_values(look: HealthLook<'_>) -> (SqlValue, SqlValue, SqlValue, SqlValue) {
    let side = look
        .moving
        .map_or(SqlValue::Null, |moving| text(moving.side.as_str()));
    let state = look
        .moving
        .map_or(SqlValue::Null, |moving| text(&moving.state));
    let to = look
        .moving
        .and_then(|moving| moving.to.as_deref())
        .map_or(SqlValue::Null, text);
    let may = look.moving.is_some_and(|moving| moving.may_be_deleted);
    (side, state, to, i64::from(may).into())
}

fn write_moving(
    tx: &impl Sql,
    instance_id: &str,
    now: Timestamp,
    look: HealthLook<'_>,
) -> Result<(), DbFault> {
    if !look.has_heard {
        return Ok(());
    }
    let is_moved = look.moving.is_some_and(|moving| {
        moving.side == crate::run::MovingSide::Old && moving.state == "moved"
    });
    if !is_moved {
        tx.run(
            "UPDATE instances SET moved_at = NULL, moved_to = NULL
             WHERE instance_id = ? AND (moved_at IS NOT NULL OR moved_to IS NOT NULL)",
            &[text(instance_id)],
        )?;
        return Ok(());
    }
    let to = look
        .moving
        .and_then(|moving| moving.to.as_deref())
        .map_or(SqlValue::Null, text);
    tx.run(
        "UPDATE instances SET moved_at = coalesce(moved_at, ?),
           moved_to = CASE WHEN moved_at IS NULL THEN ? ELSE moved_to END
         WHERE instance_id = ?",
        &[at(now), to, text(instance_id)],
    )?;
    if look.is_door_published_open {
        tx.run(
            "UPDATE instances SET door = 'open', door_by = 'operator'
             WHERE instance_id = ? AND door <> 'open'",
            &[text(instance_id)],
        )?;
    }
    Ok(())
}

use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HealthRow {
    pub instance_id: String,
    pub looked_at: Timestamp,
    pub is_well: bool,
    pub release: Option<Release>,
    pub trouble: Option<Trouble>,
    pub ill_since: Option<Timestamp>,
    pub set_up_seen_at: Option<Timestamp>,
    pub moving: Option<Moving>,
}
