//! What the database says of the installation itself.

use jiff::Timestamp;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::watch::{JobFault, JobLook, LedgerLook, SendingLook, Unsent, WatchRepo};

use super::effects::lanes_of;
use super::{STANDS_STILL, SqlRepos};
use crate::columns::{at, chosen, first, json, maybe_json, maybe_time, number, time};

/// The next try of anything is sooner.
const A_DAY_MS: i64 = 86_400_000;

impl<S: Sql> WatchRepo for SqlRepos<'_, S> {
    fn ledger(&self) -> Result<Option<LedgerLook>, DbFault> {
        crate::ledger::look(self.0)
    }

    fn jobs_now(&self) -> Result<Vec<JobLook>, DbFault> {
        self.0.rows(
            "SELECT job, next_at, next_at >= ? AS stands_still,
               CASE WHEN running_until IS NULL THEN faults_in_a_row ELSE faults_in_a_row - 1 END
               AS faults, last_fault_json
             FROM jobs ORDER BY job",
            &[STANDS_STILL.into()],
            |row| {
                Ok(JobLook {
                    name: chosen(row, "job")?,
                    next_at: time(row, "next_at")?,
                    stands_still: row.int("stands_still")? == 1,
                    faults_in_a_row: number(row, "faults")?,
                    last_fault: maybe_json(row, "last_fault_json")?.map(JobFault),
                })
            },
        )
    }

    fn sending_now(
        &self,
        now: Timestamp,
        many_tries: u32,
        failed_since: Timestamp,
    ) -> Result<SendingLook, DbFault> {
        // Two statements, so that each goes by the index on the state and never reads what is done.
        let waiting = self.0.rows(
            "SELECT coalesce(sum(CASE WHEN run_after <= ?1 THEN 1 ELSE 0 END), 0) AS due,
               min(CASE WHEN run_after <= ?1 THEN run_after END) AS oldest,
               coalesce(sum(CASE WHEN attempt >= ?2 THEN 1 ELSE 0 END), 0) AS many
             FROM effects
             WHERE state = 'waiting' AND (run_after <= ?1 OR attempt > 0)
               AND (merchant_id IS NULL OR merchant_id IN (
                 SELECT merchant_id FROM merchants WHERE state = 'live'))",
            &[at(now), i64::from(many_tries).into()],
            |row| {
                Ok(SendingLook {
                    due: number(row, "due")?,
                    oldest: maybe_time(row, "oldest")?,
                    many_tries: number(row, "many")?,
                    ..SendingLook::default()
                })
            },
        )?;
        let ended = self.0.rows(
            "SELECT coalesce(sum(CASE WHEN state = 'failed' THEN 1 ELSE 0 END), 0) AS failed,
               coalesce(sum(CASE WHEN state = 'failed' THEN 0 ELSE 1 END), 0) AS needs
             FROM effects
             WHERE state IN ('failed', 'needs_person', 'uncertain') AND run_after > ?",
            &[at(failed_since)],
            |row| Ok((number(row, "failed")?, number(row, "needs")?)),
        )?;
        let (failed, needs_person) = first(ended).unwrap_or_default();
        Ok(SendingLook {
            failed,
            needs_person,
            ..first(waiting).unwrap_or_default()
        })
    }

    fn unsent(
        &self,
        late_since: Timestamp,
        many_tries: u32,
        failed_since: Timestamp,
    ) -> Result<Vec<Unsent>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT CASE WHEN kind IN ('TellServer', 'RebuildSite') THEN '\"websites\"'
                 ELSE '\"' || lanes || '\"' END AS what, sum(is_gone) AS gone, sum(1 - is_gone) AS waits,
               max(CASE WHEN is_gone = 1 THEN run_after END) AS gone_at
             FROM (
               SELECT kind, ",
                lanes_of!(),
                " AS lanes, 1 AS is_gone, run_after
               FROM effects
               WHERE state IN ('failed', 'needs_person', 'uncertain') AND run_after > ?3
               UNION ALL
               SELECT kind, ",
                lanes_of!(),
                " AS lanes, 0 AS is_gone, run_after
               FROM effects
               WHERE state = 'waiting' AND run_after < ?4 AND (run_after < ?1 OR attempt >= ?2)
                 AND (merchant_id IS NULL OR merchant_id IN (
                   SELECT merchant_id FROM merchants WHERE state = 'live')))
             GROUP BY 1"
            ),
            &[
                at(late_since),
                i64::from(many_tries).into(),
                at(failed_since),
                late_since.as_millisecond().saturating_add(A_DAY_MS).into(),
            ],
            |row| {
                Ok(Unsent {
                    what: json(row, "what")?,
                    waits: number(row, "waits")?,
                    given_up: number(row, "gone")?,
                    given_up_at: maybe_time(row, "gone_at")?,
                })
            },
        )
    }

    fn set_up_at(&self) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows("SELECT created_at FROM company", &[], |row| {
            time(row, "created_at")
        })?;
        Ok(first(found))
    }

    fn size_bytes(&self) -> Result<u64, DbFault> {
        self.0.size_bytes()
    }
}
