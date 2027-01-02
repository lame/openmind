//! Long forms that someone began and has not finished.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_core::started::Procedure;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::started::{StartedRepo, StartedRow};

use super::SqlRepos;
use crate::columns::{as_json, at, chosen, json, number, saved, time, word};

impl<S: Sql> StartedRepo for SqlRepos<'_, S> {
    fn of(&self, person: &Id<Person>) -> Result<Vec<StartedRow>, DbFault> {
        self.0.rows(
            "SELECT procedure, about, step, answers_json, version, kept_at FROM started_forms
             WHERE person_id = ? ORDER BY kept_at DESC, procedure, about",
            &[person.as_str().into()],
            |row| {
                Ok(StartedRow {
                    procedure: chosen(row, "procedure")?,
                    about: row.text("about")?,
                    step: number(row, "step")?,
                    answers: json(row, "answers_json")?,
                    version: number(row, "version")?,
                    kept_at: time(row, "kept_at")?,
                })
            },
        )
    }

    fn keep(&self, person: &Id<Person>, row: &StartedRow) -> Result<Saved, DbFault> {
        let values = [
            person.as_str().into(),
            word(&row.procedure)?,
            row.about.as_str().into(),
            i64::from(row.step).into(),
            as_json(&row.answers)?,
            at(row.kept_at),
            i64::from(row.version).into(),
        ];
        let changed = if row.version == 0 {
            self.0.run(
                "INSERT INTO started_forms
                   (person_id, procedure, about, step, answers_json, kept_at, version)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, CAST(?7 AS BIGINT) + 1)
                 ON CONFLICT (person_id, procedure, about) DO NOTHING",
                &values,
            )?
        } else {
            self.0.run(
                "UPDATE started_forms
                 SET step = ?4, answers_json = ?5, kept_at = ?6, version = version + 1
                 WHERE person_id = ?1 AND procedure = ?2 AND about = ?3 AND version = ?7",
                &values,
            )?
        };
        Ok(saved(changed))
    }

    fn drop_one(
        &self,
        person: &Id<Person>,
        procedure: Procedure,
        about: &str,
        version: u32,
    ) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "DELETE FROM started_forms
             WHERE person_id = ? AND procedure = ? AND about = ? AND version = ?",
            &[
                person.as_str().into(),
                word(&procedure)?,
                about.into(),
                i64::from(version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn forget_started(&self, before: Timestamp) -> Result<(), DbFault> {
        let sql = "DELETE FROM started_forms WHERE kept_at < ?";
        self.0.run(sql, &[at(before)])?;
        Ok(())
    }
}
