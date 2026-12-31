//! The last look at each instance, and which ones are ill.

use jiff::{SignedDuration, Timestamp};
use openmind_ports::database::{Database, DbFault, Sql, SqlValue};

use super::instances::hosted_instance;
use super::rows::{at, door, first, maybe_at, maybe_release, maybe_time, number, text, time};
use super::{Book, BookFault};
use crate::health::Trouble;
use crate::operation::Release;
use crate::run::Instance;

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
                                   WHERE o.instance_id = i.instance_id AND o.state = 'running')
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
            let state = tx.rows(
                "SELECT state FROM instances WHERE instance_id = ?",
                &[text(instance_id)],
                |row| row.text("state"),
            )?;
            if first(state).as_deref() != Some("running") {
                return Ok(());
            }
            let busy = tx.rows(
                "SELECT 1 AS n FROM operations
                 WHERE instance_id = ? AND begun_at >= ? LIMIT 1",
                &[text(instance_id), at(now)],
                |row| row.int("n"),
            )?;
            if !busy.is_empty() {
                return Ok(());
            }
            let before = read_before(tx, instance_id)?;
            let (is_well, ill_since) = next_state(before, look.trouble.is_some(), now);
            let trouble_word = look
                .trouble
                .as_ref()
                .map_or(SqlValue::Null, |word| text(word.as_str()));
            let release_word = look
                .release
                .map_or(SqlValue::Null, |release| text(release.as_str()));
            tx.run(
                "INSERT INTO health
                 (instance_id, looked_at, is_well, release, trouble, ill_since,
                  set_up_seen_at)
                 VALUES (?, ?, ?, ?, ?, ?, ?)
                 ON CONFLICT(instance_id) DO UPDATE SET
                   looked_at = excluded.looked_at, is_well = excluded.is_well,
                   release = excluded.release, trouble = excluded.trouble,
                   ill_since = excluded.ill_since,
                   set_up_seen_at = excluded.set_up_seen_at",
                &[
                    text(instance_id),
                    at(now),
                    i64::from(is_well).into(),
                    release_word,
                    trouble_word,
                    maybe_at(ill_since),
                    maybe_at(look.set_up_seen_at),
                ],
            )?;
            Ok(())
        })
    }

    pub fn health(&self) -> Result<Vec<HealthRow>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT instance_id, looked_at, is_well, release, trouble, ill_since,
                        set_up_seen_at
                 FROM health ORDER BY instance_id",
                &[],
                |row| {
                    let trouble_word = row.maybe_text("trouble")?;
                    let trouble = match trouble_word {
                        Some(word) => Some(
                            Trouble::read(&word).ok_or(DbFault::Corrupt { column: "trouble" })?,
                        ),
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
                    })
                },
            )?;
            Ok(found)
        })
    }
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
}
