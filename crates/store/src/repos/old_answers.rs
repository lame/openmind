//! What the website's server said that the old system answered, and its key.

use jiff::Timestamp;
use openmind_core::id::{Id, Import};
use openmind_core::import::answers::{SaidKind, Tally, differs_since, is_newer};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::old_answers::{AnswerKeyRow, AnswerRow, AnswerSums, OldAnswerRepo};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, time, word,
};

fn key(row: &dyn Row) -> Result<AnswerKeyRow, DbFault> {
    Ok(AnswerKeyRow {
        key_hash: row.text("key_hash")?,
        made_at: time(row, "made_at")?,
        made_by: crate::columns::parsed(row, "made_by")?,
        last_at: maybe_time(row, "last_at")?,
        skipped: number(row, "skipped")?,
        unknown: number(row, "unknown")?,
    })
}

fn answer(row: &dyn Row) -> Result<AnswerRow, DbFault> {
    Ok(AnswerRow {
        about: chosen(row, "about")?,
        outside_id: row.text("outside_id")?,
        class: maybe_parsed(row, "service_id")?.zip(maybe_time(row, "starts_at")?),
        at: time(row, "at")?,
        theirs: json(row, "theirs_json")?,
        ours: json(row, "ours_json")?,
        differs: row.int("differs")? == 1,
        differs_since: maybe_time(row, "differs_since")?,
    })
}

impl<S: Sql> OldAnswerRepo for SqlRepos<'_, S> {
    fn keep_key(&self, import: &Id<Import>, key: &AnswerKeyRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO old_answer_keys (import_id, key_hash, made_at, made_by, last_at, skipped,
               unknown)
             VALUES (?, ?, ?, ?, NULL, 0, 0)
             ON CONFLICT (import_id) DO UPDATE SET key_hash = excluded.key_hash,
               made_at = excluded.made_at, made_by = excluded.made_by, last_at = NULL,
               skipped = 0, unknown = 0",
            &[
                import.as_str().into(),
                key.key_hash.as_str().into(),
                at(key.made_at),
                key.made_by.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn key(&self, import: &Id<Import>) -> Result<Option<AnswerKeyRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM old_answer_keys WHERE import_id = ?",
            &[import.as_str().into()],
            key,
        )?;
        Ok(first(found))
    }

    fn end_key(&self, import: &Id<Import>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM old_answer_keys WHERE import_id = ?",
            &[import.as_str().into()],
        )?;
        Ok(())
    }

    fn touched(
        &self,
        import: &Id<Import>,
        now: Timestamp,
        (skipped, unknown): (u32, u32),
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE old_answer_keys SET last_at = ?, skipped = skipped + ?, unknown = unknown + ?
             WHERE import_id = ?",
            &[
                at(now),
                i64::from(skipped).into(),
                i64::from(unknown).into(),
                import.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn keep(&self, import: &Id<Import>, row: &AnswerRow) -> Result<bool, DbFault> {
        let was = self.answer(import, row.about, &row.outside_id)?;
        if !is_newer(row.at, was.as_ref().map(|one| one.at)) {
            return Ok(false);
        }
        let since = differs_since(
            was.map(|one| (one.differs, one.differs_since)),
            row.differs,
            row.at,
        );
        self.0.run(
            "INSERT INTO old_answers (import_id, about, outside_id, service_id, starts_at, at,
               theirs_json, ours_json, differs, differs_since)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (import_id, about, outside_id) DO UPDATE SET
               service_id = excluded.service_id, starts_at = excluded.starts_at, at = excluded.at,
               theirs_json = excluded.theirs_json, ours_json = excluded.ours_json,
               differs = excluded.differs, differs_since = excluded.differs_since",
            &[
                import.as_str().into(),
                word(&row.about)?,
                row.outside_id.as_str().into(),
                row.class
                    .as_ref()
                    .map(|(service, _)| service.as_str())
                    .into(),
                maybe_at(row.class.as_ref().map(|(_, starts_at)| *starts_at)),
                at(row.at),
                as_json(&row.theirs)?,
                as_json(&row.ours)?,
                i64::from(row.differs).into(),
                maybe_at(since),
            ],
        )?;
        Ok(true)
    }

    fn answer(
        &self,
        import: &Id<Import>,
        about: SaidKind,
        outside_id: &str,
    ) -> Result<Option<AnswerRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM old_answers WHERE import_id = ? AND about = ? AND outside_id = ?",
            &[import.as_str().into(), word(&about)?, outside_id.into()],
            answer,
        )?;
        Ok(first(found))
    }

    fn differences(
        &self,
        import: &Id<Import>,
        now: Timestamp,
        most: u32,
    ) -> Result<Vec<AnswerRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM old_answers INDEXED BY old_answers_differs
             WHERE import_id = ? AND differs = 1
               AND (about <> 'places' OR starts_at IS NULL OR starts_at > ?)
             ORDER BY differs_since, outside_id LIMIT ?",
            &[import.as_str().into(), at(now), i64::from(most).into()],
            answer,
        )
    }

    fn sums(&self, import: &Id<Import>, now: Timestamp) -> Result<AnswerSums, DbFault> {
        let found = self.0.rows(
            "SELECT about, count(*) AS compared,
               coalesce(sum(CASE WHEN about = 'places' AND starts_at IS NOT NULL
                 AND starts_at <= ?2 THEN 0 ELSE differs END), 0) AS differ
             FROM old_answers WHERE import_id = ?1 GROUP BY about",
            &[import.as_str().into(), at(now)],
            |row| {
                Ok((
                    chosen::<SaidKind>(row, "about")?,
                    Tally {
                        compared: number(row, "compared")?,
                        differ: number(row, "differ")?,
                    },
                ))
            },
        )?;
        let mut sums = AnswerSums::default();
        for (about, tally) in found {
            match about {
                SaidKind::Places => sums.places = tally,
                SaidKind::Client => sums.clients = tally,
            }
        }
        Ok(sums)
    }

    fn forget_noticed(
        &self,
        import: &Id<Import>,
        class_id: Option<&str>,
        client_id: Option<&str>,
        since: Timestamp,
    ) -> Result<(), DbFault> {
        if let Some(class_id) = class_id {
            self.0.run(
                "DELETE FROM old_answers
                 WHERE import_id = ? AND about = 'places' AND outside_id = ? AND at >= ?",
                &[import.as_str().into(), class_id.into(), at(since)],
            )?;
        }
        if let Some(client_id) = client_id {
            self.0.run(
                "DELETE FROM old_answers
                 WHERE import_id = ? AND about = 'client' AND outside_id = ? AND at >= ?",
                &[import.as_str().into(), client_id.into(), at(since)],
            )?;
        }
        Ok(())
    }

    fn forget(&self, import: &Id<Import>, most: u32) -> Result<bool, DbFault> {
        let deleted = self.0.run(
            "DELETE FROM old_answers WHERE (import_id, about, outside_id) IN (
               SELECT import_id, about, outside_id FROM old_answers WHERE import_id = ? LIMIT ?)",
            &[import.as_str().into(), i64::from(most).into()],
        )?;
        let left = self.0.rows(
            "SELECT 1 AS n FROM old_answers WHERE import_id = ? LIMIT 1",
            &[import.as_str().into()],
            |row| row.int("n"),
        )?;
        let key = if left.is_empty() {
            self.0.run(
                "DELETE FROM old_answer_keys WHERE import_id = ?",
                &[import.as_str().into()],
            )?
        } else {
            0
        };
        Ok(deleted.saturating_add(key) > 0)
    }
}
