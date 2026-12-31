//! Sealed copies of the companies' root keys.

use jiff::{SignedDuration, Timestamp};
use openmind_ports::database::{Database, DbFault, Sql};
use serde::Serialize;

use super::audit::note;
use super::rows::{at, first, maybe_time, text, time};
use super::{Book, BookFault};
use crate::run::{SealedKey, SealedState};

/// A key that never arrives is replaced after this long.
const ON_ITS_WAY: SignedDuration = SignedDuration::from_mins(2);

/// One sealed copy of a company's root key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct SealedKeyRow {
    pub instance_id: String,
    pub company: String,
    pub root_key: String,
    pub offline_key: String,
    pub sealed: String,
    pub made_at: Timestamp,
    pub seen_at: Option<Timestamp>,
}

fn running_instance(
    tx: &impl Sql,
    operation_id: &str,
    revision: i64,
) -> Result<Option<String>, DbFault> {
    let found = tx.rows(
        "SELECT instance_id FROM operations
         WHERE operation_id = ? AND state IN ('running','waiting') AND revision = ?",
        &[text(operation_id), revision.into()],
        |row| row.text("instance_id"),
    )?;
    Ok(first(found))
}

fn seen_sealed(
    tx: &impl Sql,
    instance_id: &str,
    root_key: &str,
    now: Timestamp,
) -> Result<SealedState, DbFault> {
    let found = tx.rows(
        "SELECT made_at, rowid AS seq FROM sealed_keys
         WHERE instance_id = ? AND root_key = ?",
        &[text(instance_id), text(root_key)],
        |row| Ok((row.int("made_at")?, row.int("seq")?)),
    )?;
    let Some((made_at, seq)) = first(found) else {
        return Ok(SealedState::NoCopy);
    };
    let older = tx.rows(
        "SELECT 1 AS n FROM sealed_keys
         WHERE instance_id = ? AND (made_at > ? OR (made_at = ? AND rowid > ?))
         LIMIT 1",
        &[
            text(instance_id),
            made_at.into(),
            made_at.into(),
            seq.into(),
        ],
        |row| row.int("n"),
    )?;
    tx.run(
        "UPDATE sealed_keys SET seen_at = ? WHERE instance_id = ? AND root_key = ?",
        &[at(now), text(instance_id), text(root_key)],
    )?;
    Ok(if older.is_empty() {
        SealedState::Newest
    } else {
        SealedState::Older
    })
}

impl<D: Database> Book<D> {
    /// Keeps a copy only while the operation still runs at the revision it was read with.
    pub(crate) fn keep_sealed_copy(
        &self,
        operation_id: &str,
        revision: i64,
        copy: &SealedKey,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let Some(instance_id) = running_instance(tx, operation_id, revision)? else {
                return Err(BookFault::NotThere);
            };
            tx.run(
                "INSERT INTO sealed_keys
                 (instance_id, root_key, offline_key, sealed, made_at, seen_at)
                 VALUES (?, ?, ?, ?, ?, NULL)
                 ON CONFLICT(instance_id, root_key) DO UPDATE SET
                   offline_key = excluded.offline_key, sealed = excluded.sealed,
                   made_at = excluded.made_at, seen_at = NULL",
                &[
                    text(&instance_id),
                    text(&copy.root_key),
                    text(&copy.offline_key),
                    text(&copy.sealed),
                    at(now),
                ],
            )?;
            Ok(())
        })
    }

    pub(crate) fn key_on_its_way(
        &self,
        operation_id: &str,
        revision: i64,
        now: Timestamp,
    ) -> Result<bool, BookFault> {
        self.database().look(|tx| {
            let Some(instance_id) = running_instance(tx, operation_id, revision)? else {
                return Err(BookFault::NotThere);
            };
            let found = tx.rows(
                "SELECT max(made_at) AS made_at FROM sealed_keys WHERE instance_id = ?",
                &[text(&instance_id)],
                |row| row.maybe_int("made_at"),
            )?;
            let Some(Some(made_at)) = first(found) else {
                return Ok(false);
            };
            let made = Timestamp::from_millisecond(made_at)
                .map_err(|_| DbFault::Corrupt { column: "made_at" })?;
            Ok(now.duration_since(made) < ON_ITS_WAY)
        })
    }

    pub(crate) fn has_sealed_for(
        &self,
        operation_id: &str,
        revision: i64,
        root_key: &str,
        now: Timestamp,
    ) -> Result<SealedState, BookFault> {
        self.database().transact(|tx| {
            let Some(instance_id) = running_instance(tx, operation_id, revision)? else {
                return Err(BookFault::NotThere);
            };
            Ok(seen_sealed(tx, &instance_id, root_key, now)?)
        })
    }

    /// Whether the instance has a copy of this root key; if so, marks it as seen.
    pub fn has_sealed_key(
        &self,
        instance_id: &str,
        root_key: &str,
        now: Timestamp,
    ) -> Result<bool, BookFault> {
        self.database().transact(|tx| {
            let state = seen_sealed(tx, instance_id, root_key, now)?;
            Ok(!matches!(state, SealedState::NoCopy))
        })
    }

    /// All copies, by company name and then when they were made, and a line in the audit.
    pub fn sealed_keys(
        &self,
        operator: &str,
        now: Timestamp,
    ) -> Result<Vec<SealedKeyRow>, BookFault> {
        self.database().transact(|tx| {
            let found = tx.rows(
                "SELECT k.instance_id AS instance_id, i.name AS company,
                        k.root_key AS root_key, k.offline_key AS offline_key,
                        k.sealed AS sealed, k.made_at AS made_at, k.seen_at AS seen_at
                 FROM sealed_keys k JOIN instances i ON i.instance_id = k.instance_id
                 ORDER BY i.name ASC, k.made_at ASC, k.root_key ASC",
                &[],
                |row| {
                    Ok(SealedKeyRow {
                        instance_id: row.text("instance_id")?,
                        company: row.text("company")?,
                        root_key: row.text("root_key")?,
                        offline_key: row.text("offline_key")?,
                        sealed: row.text("sealed")?,
                        made_at: time(row, "made_at")?,
                        seen_at: maybe_time(row, "seen_at")?,
                    })
                },
            )?;
            note(tx, operator, "sealed_keys.read", None, now)?;
            Ok(found)
        })
    }
}
