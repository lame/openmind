//! What our rules would have answered, next to what the other system did.

use jiff::Timestamp;
use openmind_core::id::{Id, Import, Person, Session};
use openmind_core::import::ImportPart;
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::practice::{
    Answers, PracticeKey, PracticePlace, PracticeRepo, PracticeRow, PracticeSum,
};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, maybe_at, maybe_json, maybe_parsed, maybe_time, number,
};
use crate::columns::{parsed, time, word};

fn asked(row: &dyn Row) -> Result<PracticeRow, DbFault> {
    let theirs = maybe_json(row, "theirs_json")?;
    let ours = maybe_json(row, "ours_json")?;
    let differs = row.int("differs")? == 1;
    Ok(PracticeRow {
        key: PracticeKey {
            question: chosen(row, "question")?,
            part: chosen(row, "part")?,
            outside_id: row.text("outside_id")?,
        },
        line: chosen(row, "line")?,
        person: parsed(row, "person_id")?,
        service: maybe_parsed(row, "service_id")?,
        starts_at: maybe_time(row, "starts_at")?,
        at: time(row, "at")?,
        answers: theirs.zip(ours).map(|(theirs, ours)| Answers {
            theirs,
            ours,
            differs,
        }),
        note: row.maybe_text("note")?,
        noted_by: maybe_parsed(row, "noted_by")?,
    })
}

impl<S: Sql> PracticeRepo for SqlRepos<'_, S> {
    fn put(&self, import: &Id<Import>, row: &PracticeRow) -> Result<(), DbFault> {
        self.0.run(
            // The same question once more keeps what a person said about it, if the answers stay.
            "INSERT INTO practice (import_id, question, part, outside_id, line, person_id,
               service_id, starts_at, at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET line = excluded.line, person_id = excluded.person_id,
               service_id = excluded.service_id, starts_at = excluded.starts_at, at = excluded.at",
            &[
                import.as_str().into(),
                word(&row.key.question)?,
                word(&row.key.part)?,
                row.key.outside_id.as_str().into(),
                word(&row.line)?,
                row.person.as_str().into(),
                row.service.as_ref().map(Id::as_str).into(),
                maybe_at(row.starts_at),
                at(row.at),
            ],
        )?;
        if let Some(answers) = &row.answers {
            return self.answer(import, &row.key, answers);
        }
        self.0.run(
            "UPDATE practice SET theirs_json = NULL, ours_json = NULL, differs = 0, note = NULL
             WHERE import_id = ? AND question = ? AND part = ? AND outside_id = ?",
            &[
                import.as_str().into(),
                word(&row.key.question)?,
                word(&row.key.part)?,
                row.key.outside_id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn to_answer(&self, import: &Id<Import>, most: u32) -> Result<Vec<PracticeRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM practice WHERE import_id = ? AND ours_json IS NULL
             ORDER BY at, outside_id LIMIT ?",
            &[import.as_str().into(), i64::from(most).into()],
            asked,
        )
    }

    fn answer(
        &self,
        import: &Id<Import>,
        key: &PracticeKey,
        answers: &Answers,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE practice SET theirs_json = ?1, ours_json = ?2, differs = ?3,
               note = iif(theirs_json = ?1 AND ours_json = ?2, note, NULL)
             WHERE import_id = ?4 AND question = ?5 AND part = ?6 AND outside_id = ?7",
            &[
                as_json(&answers.theirs)?,
                as_json(&answers.ours)?,
                i64::from(answers.differs).into(),
                import.as_str().into(),
                word(&key.question)?,
                word(&key.part)?,
                key.outside_id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn withdraw(&self, import: &Id<Import>, key: &PracticeKey) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM practice
             WHERE import_id = ? AND question = ? AND part = ? AND outside_id = ?",
            &[
                import.as_str().into(),
                word(&key.question)?,
                word(&key.part)?,
                key.outside_id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn step_back(
        &self,
        import: &Id<Import>,
        row: &PracticeRow,
        session: &Id<Session>,
    ) -> Result<(), DbFault> {
        // The class or the client comes first: they have few bookings, and the practice may have many.
        for sql in [
            "DELETE FROM entitlement_uses WHERE booking_id IN (
               SELECT b.booking_id FROM bookings AS b
                 CROSS JOIN import_rows AS r ON r.our_id = b.booking_id
                 CROSS JOIN practice AS p USING (import_id, part, outside_id)
               WHERE p.question = 'booking' AND p.import_id = ?1 AND p.ours_json IS NULL AND (p.at, p.outside_id) >= (?2, ?3)
                 AND (b.session_id = ?4 OR b.person_id = ?5))",
            "DELETE FROM bookings WHERE booking_id IN (
               SELECT b.booking_id FROM bookings AS b
                 CROSS JOIN import_rows AS r ON r.our_id = b.booking_id
                 CROSS JOIN practice AS p USING (import_id, part, outside_id)
               WHERE p.question = 'booking' AND p.import_id = ?1 AND p.ours_json IS NULL AND (p.at, p.outside_id) >= (?2, ?3)
                 AND (b.session_id = ?4 OR b.person_id = ?5))",
        ] {
            self.0.run(
                sql,
                &[
                    import.as_str().into(),
                    at(row.at),
                    row.key.outside_id.as_str().into(),
                    session.as_str().into(),
                    row.person.as_str().into(),
                ],
            )?;
        }
        Ok(())
    }

    fn given_up_later(&self, import: &Id<Import>, row: &PracticeRow) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS n FROM practice WHERE question = 'cancel' AND service_id = ?
               AND starts_at = ? AND import_id = ? AND at > ?",
            &[
                row.service.as_ref().map(Id::as_str).into(),
                maybe_at(row.starts_at),
                import.as_str().into(),
                at(row.at),
            ],
            |row| number(row, "n"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn differences(
        &self,
        import: &Id<Import>,
        before: Option<&PracticePlace>,
        most: u32,
    ) -> Result<Vec<PracticeRow>, DbFault> {
        let (moment, key) = match before {
            Some(PracticePlace { at: moment, key }) => (*moment, Some(key)),
            None => (Timestamp::MAX, None),
        };
        self.0.rows(
            "SELECT * FROM practice WHERE import_id = ? AND differs = 1
               AND (at, outside_id, question, part) < (?, ?, ?, ?)
             ORDER BY at DESC, outside_id DESC, question DESC, part DESC LIMIT ?",
            &[
                import.as_str().into(),
                at(moment),
                key.map_or("", |key| &*key.outside_id).into(),
                key.map_or_else(|| Ok("".into()), |key| word(&key.question))?,
                key.map_or_else(|| Ok("".into()), |key| word(&key.part))?,
                i64::from(most).into(),
            ],
            asked,
        )
    }

    fn sums(&self, import: &Id<Import>) -> Result<Vec<PracticeSum>, DbFault> {
        self.0.rows(
            "SELECT line, count(*) AS asked, sum(differs) AS differ,
               sum(differs = 1 AND note IS NULL) AS open, min(at) AS first_at,
               max(iif(differs = 1 AND note IS NULL, at, NULL)) AS last_open_at
             FROM practice WHERE import_id = ? AND ours_json IS NOT NULL GROUP BY line",
            &[import.as_str().into()],
            |row| {
                Ok(PracticeSum {
                    line: chosen(row, "line")?,
                    asked: number(row, "asked")?,
                    differ: number(row, "differ")?,
                    open: number(row, "open")?,
                    first_at: time(row, "first_at")?,
                    last_open_at: maybe_time(row, "last_open_at")?,
                })
            },
        )
    }

    fn explain(
        &self,
        import: &Id<Import>,
        key: &PracticeKey,
        note: Option<&str>,
        (by, now): (&Id<Person>, Timestamp),
    ) -> Result<bool, DbFault> {
        let rows = self.0.run(
            "UPDATE practice SET note = ?, noted_by = ?, noted_at = ?
             WHERE import_id = ? AND question = ? AND part = ? AND outside_id = ? AND differs = 1",
            &[
                note.into(),
                by.as_str().into(),
                at(now),
                import.as_str().into(),
                word(&key.question)?,
                word(&key.part)?,
                key.outside_id.as_str().into(),
            ],
        )?;
        Ok(rows > 0)
    }

    fn note_reading(
        &self,
        import: &Id<Import>,
        part: ImportPart,
        (round, came_at): (u32, Timestamp),
    ) -> Result<(), DbFault> {
        // A step that is done again finds its round there already.
        self.0.run(
            "INSERT INTO practice_readings (import_id, part, round, last_at) VALUES (?, ?, ?, ?)
             ON CONFLICT DO UPDATE SET before_at = last_at, last_at = excluded.last_at,
               round = excluded.round WHERE round < excluded.round",
            &[
                import.as_str().into(),
                word(&part)?,
                i64::from(round).into(),
                at(came_at),
            ],
        )?;
        Ok(())
    }

    fn read_before(
        &self,
        import: &Id<Import>,
        part: ImportPart,
    ) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows(
            "SELECT before_at FROM practice_readings WHERE import_id = ? AND part = ?",
            &[import.as_str().into(), word(&part)?],
            |row| maybe_time(row, "before_at"),
        )?;
        Ok(first(found).flatten())
    }

    fn last_read(
        &self,
        import: &Id<Import>,
        part: ImportPart,
    ) -> Result<Option<Timestamp>, DbFault> {
        let found = self.0.rows(
            "SELECT last_at FROM practice_readings WHERE import_id = ? AND part = ?",
            &[import.as_str().into(), word(&part)?],
            |row| maybe_time(row, "last_at"),
        )?;
        Ok(first(found).flatten())
    }

    fn of_bookings(&self, import: &Id<Import>) -> Result<(u32, u32), DbFault> {
        let found = self.0.rows(
            "SELECT count(*) AS compared, coalesce(sum(differs), 0) AS differed
             FROM practice
             WHERE import_id = ? AND question IN ('booking', 'cancel') AND ours_json IS NOT NULL",
            &[import.as_str().into()],
            |row| {
                Ok((
                    number::<u32>(row, "compared")?,
                    number::<u32>(row, "differed")?,
                ))
            },
        )?;
        Ok(first(found).unwrap_or((0, 0)))
    }

    fn forget(&self, import: &Id<Import>, most: u32) -> Result<bool, DbFault> {
        let rows = self.0.run(
            "DELETE FROM practice WHERE (import_id, question, part, outside_id) IN (
               SELECT import_id, question, part, outside_id FROM practice WHERE import_id = ? LIMIT ?)",
            &[import.as_str().into(), i64::from(most).into()],
        )?;
        if rows == 0 {
            self.0.run(
                "DELETE FROM practice_readings WHERE import_id = ?",
                &[import.as_str().into()],
            )?;
        }
        Ok(rows > 0)
    }
}
