//! Who gets the numbers of the reports by email.

use openmind_core::id::{Id, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::report_emails::{ReportEmailRepo, ReportEmailRow};

use super::SqlRepos;
use crate::columns::{chosen, first, maybe_parsed, parsed, word};

fn row(row: &dyn Row) -> Result<ReportEmailRow, DbFault> {
    Ok(ReportEmailRow {
        person: parsed(row, "person_id")?,
        every: chosen(row, "every")?,
        studio: maybe_parsed(row, "studio_id")?,
        sent_until: parsed(row, "sent_until")?,
    })
}

impl<S: Sql> ReportEmailRepo for SqlRepos<'_, S> {
    fn of(&self, person: &Id<Person>) -> Result<Option<ReportEmailRow>, DbFault> {
        let found = self.0.rows(
            "SELECT person_id, every, studio_id, sent_until FROM report_emails WHERE person_id = ?",
            &[person.as_str().into()],
            row,
        )?;
        Ok(first(found))
    }

    fn all(&self) -> Result<Vec<ReportEmailRow>, DbFault> {
        self.0.rows(
            "SELECT person_id, every, studio_id, sent_until FROM report_emails ORDER BY person_id",
            &[],
            row,
        )
    }

    fn set(&self, row: &ReportEmailRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO report_emails (person_id, every, studio_id, sent_until)
             VALUES (?, ?, ?, ?)
             ON CONFLICT (person_id) DO UPDATE SET every = excluded.every,
               studio_id = excluded.studio_id, sent_until = excluded.sent_until",
            &[
                row.person.as_str().into(),
                word(&row.every)?,
                row.studio.as_ref().map(Id::as_str).into(),
                row.sent_until.to_string().as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn stop(&self, person: &Id<Person>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM report_emails WHERE person_id = ?",
            &[person.as_str().into()],
        )?;
        Ok(())
    }
}
