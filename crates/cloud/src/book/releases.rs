//! The releases a company may run.

use jiff::Timestamp;
use openmind_ports::database::{Database, Row, Sql};

use super::audit::note;
use super::rows::{at, channel, first, flag, number, release, text, time};
use super::{Book, BookFault, Channel, Refusal, ReleaseInfo, ReleaseRow};
use crate::operation::Release;

impl<D: Database> Book<D> {
    pub fn add_release(
        &self,
        info: &ReleaseInfo,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.database().transact(|tx| {
            let existing = tx.rows(
                "SELECT archive_sha256 FROM releases WHERE release = ?",
                &[text(info.release.as_str())],
                |row| row.text("archive_sha256"),
            )?;
            let existing = first(existing);
            if existing.as_deref() == Some(info.archive_sha256.as_str()) {
                return Ok(());
            }
            if existing.is_some() {
                return Err(Refusal::ReleaseDiffers.into());
            }
            tx.run(
                "INSERT INTO releases
                 (release, schema_version, upgrades_from, is_security, notes, archive_sha256,
                  channel, added_at)
                 VALUES (?, ?, ?, ?, ?, ?, 'new', ?)",
                &[
                    text(info.release.as_str()),
                    i64::from(info.schema_version).into(),
                    text(info.upgrades_from.as_str()),
                    flag(info.is_security),
                    text(&info.notes),
                    text(&info.archive_sha256),
                    at(now),
                ],
            )?;
            note(
                tx,
                asked_by,
                "release.add",
                Some(info.release.as_str()),
                now,
            )?;
            Ok(())
        })
    }

    pub fn offer(
        &self,
        release: &Release,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.change_release(release, Channel::Offered, asked_by, now)
    }

    pub fn withdraw(
        &self,
        release: &Release,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        self.change_release(release, Channel::Withdrawn, asked_by, now)
    }

    fn change_release(
        &self,
        release: &Release,
        to: Channel,
        asked_by: &str,
        now: Timestamp,
    ) -> Result<(), BookFault> {
        let action = match to {
            Channel::Offered => "release.offer",
            Channel::Withdrawn => "release.withdraw",
            Channel::New => return Err(BookFault::NotThere),
        };
        self.database().transact(|tx| {
            let found = tx.rows(
                "SELECT channel FROM releases WHERE release = ?",
                &[text(release.as_str())],
                |row| channel(row, "channel"),
            )?;
            let Some(current) = first(found) else {
                return Err(BookFault::NotThere);
            };
            if to == Channel::Offered && current == Channel::Withdrawn {
                return Err(Refusal::Withdrawn.into());
            }
            tx.run(
                "UPDATE releases SET channel = ? WHERE release = ?",
                &[text(to.as_str()), text(release.as_str())],
            )?;
            note(tx, asked_by, action, Some(release.as_str()), now)?;
            if to == Channel::Withdrawn {
                end_on_withdraw(tx, release, asked_by, now)?;
                fail_unput_operations(tx, release, now)?;
            }
            Ok(())
        })
    }

    pub fn release_row(&self, release: &Release) -> Result<Option<ReleaseRow>, BookFault> {
        self.database().look(|tx| {
            let found = tx.rows(
                "SELECT release, schema_version, upgrades_from, is_security, notes,
                        archive_sha256, channel, added_at
                 FROM releases WHERE release = ?",
                &[text(release.as_str())],
                read_release,
            )?;
            Ok(first(found))
        })
    }

    /// The newest first, by their numbers.
    pub fn releases(&self) -> Result<Vec<ReleaseRow>, BookFault> {
        self.database().look(|tx| {
            let mut found = tx.rows(
                "SELECT release, schema_version, upgrades_from, is_security, notes,
                        archive_sha256, channel, added_at
                 FROM releases",
                &[],
                read_release,
            )?;
            found.sort_by(|one, other| other.release.cmp(&one.release));
            Ok(found)
        })
    }
}

fn read_release(row: &dyn Row) -> Result<ReleaseRow, openmind_ports::database::DbFault> {
    Ok(ReleaseRow {
        release: release(row, "release")?,
        schema_version: number(row, "schema_version")?,
        upgrades_from: release(row, "upgrades_from")?,
        is_security: row.int("is_security")? != 0,
        notes: row.text("notes")?,
        archive_sha256: row.text("archive_sha256")?,
        channel: channel(row, "channel")?,
        added_at: time(row, "added_at")?,
    })
}

fn end_on_withdraw(
    tx: &impl Sql,
    release: &Release,
    asked_by: &str,
    now: Timestamp,
) -> Result<(), super::BookFault> {
    let ended = tx.run(
        "UPDATE rollouts SET state = 'done', ended_at = ?
         WHERE release = ? AND state IN ('running','stopped')",
        &[at(now), text(release.as_str())],
    )?;
    if ended > 0 {
        note(tx, asked_by, "rollout.end", Some(release.as_str()), now)?;
    }
    Ok(())
}

/// Ends what would still install the release. From `put_script` on, the instance may run it already,
/// so that goes on. Putting an instance's own release again goes on too.
fn fail_unput_operations(
    tx: &impl Sql,
    release: &Release,
    now: Timestamp,
) -> Result<(), super::BookFault> {
    tx.run(
        "UPDATE operations SET state = 'failed', due_at = NULL, ended_at = ?,
           revision = revision + 1
         WHERE release = ? AND kind IN ('upgrade','roll_back')
           AND state IN ('running','needs_person','waiting')
           AND step = 'back_up'
           AND release IS NOT (SELECT i.release FROM instances i
                               WHERE i.instance_id = operations.instance_id)",
        &[at(now), text(release.as_str())],
    )?;
    Ok(())
}
