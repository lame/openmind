//! Courses that people join as a whole, and who joined them.

use jiff::Timestamp;
use openmind_core::id::{CourseRun, Id, Person, Studio};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::Saved;
use openmind_ports::repos::courses::{CourseRepo, EnrolmentRow, JoinedRow, RunRow};
use openmind_ports::repos::people::PersonName;

use super::SqlRepos;
use crate::columns::{at, chosen, first, maybe_parsed, number, parsed, saved, time, word};

fn run(row: &dyn Row) -> Result<RunRow, DbFault> {
    Ok(RunRow {
        id: parsed(row, "course_run_id")?,
        service: parsed(row, "service_id")?,
        studio: parsed(row, "studio_id")?,
        capacity: number(row, "capacity")?,
        join_until: time(row, "join_until_at")?,
        drop_in: row.int("drop_in_allowed")? == 1,
        state: chosen(row, "state")?,
        version: number(row, "version")?,
    })
}

impl<S: Sql> CourseRepo for SqlRepos<'_, S> {
    fn run(&self, id: &Id<CourseRun>) -> Result<Option<RunRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT * FROM course_runs WHERE course_run_id = ?",
            &[id.as_str().into()],
            run,
        )?;
        Ok(first(rows))
    }

    fn runs_of(&self, studio: &Id<Studio>, most: u32) -> Result<Vec<RunRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM course_runs WHERE studio_id = ? ORDER BY course_run_id DESC LIMIT ?",
            &[studio.as_str().into(), i64::from(most).into()],
            run,
        )
    }

    fn open_runs(&self, studio: &Id<Studio>) -> Result<Vec<RunRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM course_runs WHERE studio_id = ? AND state = 'open'
             ORDER BY course_run_id",
            &[studio.as_str().into()],
            run,
        )
    }

    fn add_run(&self, new: &RunRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO course_runs (course_run_id, service_id, studio_id, capacity,
               join_until_at, drop_in_allowed, state, version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.service.as_str().into(),
                new.studio.as_str().into(),
                i64::from(new.capacity).into(),
                at(new.join_until),
                i64::from(new.drop_in).into(),
                word(&new.state)?,
                i64::from(new.version).into(),
            ],
        )?;
        Ok(())
    }

    fn change_run(&self, row: &RunRow) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE course_runs SET capacity = ?, join_until_at = ?, drop_in_allowed = ?,
               state = ?, version = version + 1
             WHERE course_run_id = ? AND version = ?",
            &[
                i64::from(row.capacity).into(),
                at(row.join_until),
                i64::from(row.drop_in).into(),
                word(&row.state)?,
                row.id.as_str().into(),
                i64::from(row.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn finish_runs(&self, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE course_runs SET state = 'finished', version = version + 1
             WHERE state = 'open' AND (SELECT max(ends_at) FROM sessions
               WHERE sessions.course_run_id = course_runs.course_run_id) <= ?",
            &[at(now)],
        )?;
        Ok(())
    }

    fn enrolled(&self, run: &Id<CourseRun>) -> Result<u32, DbFault> {
        let rows = self.0.rows(
            "SELECT count(*) AS n FROM course_enrolments
             WHERE course_run_id = ? AND state <> 'cancelled'",
            &[run.as_str().into()],
            |row| number(row, "n"),
        )?;
        Ok(first(rows).unwrap_or_default())
    }

    fn is_enrolled(&self, run: &Id<CourseRun>, person: &Id<Person>) -> Result<bool, DbFault> {
        let rows = self.0.rows(
            "SELECT 1 AS n FROM course_enrolments
             WHERE course_run_id = ? AND person_id = ? AND state <> 'cancelled'",
            &[run.as_str().into(), person.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!rows.is_empty())
    }

    fn joined(&self, run: &Id<CourseRun>) -> Result<Vec<JoinedRow>, DbFault> {
        self.0.rows(
            "SELECT c.person_id, p.given_name, p.family_name, c.state = 'cancelled' AS has_left,
               l.order_id, e.entitlement_id
             FROM course_enrolments AS c JOIN people AS p USING (person_id)
             LEFT JOIN order_lines AS l USING (order_line_id)
             LEFT JOIN entitlements AS e ON e.source = 'order' AND e.source_id = c.order_line_id
             WHERE c.course_run_id = ?
             ORDER BY p.family_name COLLATE NOCASE, p.given_name COLLATE NOCASE,
               c.course_enrolment_id",
            &[run.as_str().into()],
            |row| {
                Ok(JoinedRow {
                    person: parsed(row, "person_id")?,
                    name: PersonName {
                        given: row.text("given_name")?,
                        family: row.text("family_name")?,
                    },
                    has_left: row.int("has_left")? == 1,
                    order: maybe_parsed(row, "order_id")?,
                    pass: maybe_parsed(row, "entitlement_id")?,
                })
            },
        )
    }

    fn enrol(&self, new: &EnrolmentRow, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO course_enrolments (course_enrolment_id, course_run_id, person_id,
               order_line_id, state, created_at) VALUES (?, ?, ?, ?, 'enrolled', ?)",
            &[
                new.id.as_str().into(),
                new.run.as_str().into(),
                new.person.as_str().into(),
                new.line.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn end_enrolment(&self, run: &Id<CourseRun>, person: &Id<Person>) -> Result<bool, DbFault> {
        let ended = self.0.run(
            "UPDATE course_enrolments SET state = 'cancelled'
             WHERE course_run_id = ? AND person_id = ? AND state <> 'cancelled'",
            &[run.as_str().into(), person.as_str().into()],
        )?;
        Ok(ended > 0)
    }
}
