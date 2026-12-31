//! The calendars that people connected for their tasks, and when they work.

use jiff::Timestamp;
use openmind_core::day_blocks::{Span, WorkHours};
use openmind_core::id::{Connection, Id, Person};
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::linked::{OwnCalendarRepo, OwnLook, TaskBlock};

use super::SqlRepos;
use crate::columns::{as_json, at, chosen, first, json, parsed, time, word};

impl<S: Sql> OwnCalendarRepo for SqlRepos<'_, S> {
    fn work_hours(&self, person: &Id<Person>) -> Result<Option<WorkHours>, DbFault> {
        let found = self.0.rows(
            "SELECT hours_json FROM work_hours WHERE person_id = ?",
            &[person.as_str().into()],
            |row| json(row, "hours_json"),
        )?;
        Ok(first(found))
    }

    fn set_work_hours(&self, person: &Id<Person>, hours: &WorkHours) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO work_hours (person_id, hours_json) VALUES (?, ?)
             ON CONFLICT (person_id) DO UPDATE SET hours_json = excluded.hours_json",
            &[person.as_str().into(), as_json(hours)?],
        )?;
        Ok(())
    }

    fn own_look(&self, id: &Id<Connection>) -> Result<Option<OwnLook>, DbFault> {
        let found = self.0.rows(
            "SELECT looked_at, seen_hash FROM own_calendars WHERE connection_id = ?",
            &[id.as_str().into()],
            |row| {
                Ok(OwnLook {
                    at: time(row, "looked_at")?,
                    seen_hash: row.text("seen_hash")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn keep_own_look(&self, id: &Id<Connection>, look: &OwnLook) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO own_calendars (connection_id, looked_at, seen_hash) VALUES (?, ?, ?)
             ON CONFLICT (connection_id) DO UPDATE SET
               looked_at = excluded.looked_at, seen_hash = excluded.seen_hash",
            &[
                id.as_str().into(),
                at(look.at),
                look.seen_hash.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn task_blocks(&self, id: &Id<Connection>) -> Result<Vec<TaskBlock>, DbFault> {
        self.0.rows(
            "SELECT outside_event, task_id, title, starts_at, ends_at, state FROM task_blocks
             WHERE connection_id = ? ORDER BY starts_at, outside_event",
            &[id.as_str().into()],
            |row| {
                Ok(TaskBlock {
                    event: row.text("outside_event")?,
                    task: parsed(row, "task_id")?,
                    title: row.text("title")?,
                    span: Span {
                        starts_at: time(row, "starts_at")?,
                        ends_at: time(row, "ends_at")?,
                    },
                    state: chosen(row, "state")?,
                })
            },
        )
    }

    fn put_task_block(&self, id: &Id<Connection>, block: &TaskBlock) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO task_blocks
               (connection_id, outside_event, task_id, title, starts_at, ends_at, state)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (connection_id, outside_event) DO UPDATE SET
               title = excluded.title, starts_at = excluded.starts_at,
               ends_at = excluded.ends_at, state = excluded.state",
            &[
                id.as_str().into(),
                block.event.as_str().into(),
                block.task.as_str().into(),
                block.title.as_str().into(),
                at(block.span.starts_at),
                at(block.span.ends_at),
                word(&block.state)?,
            ],
        )?;
        Ok(())
    }

    fn drop_task_block(&self, id: &Id<Connection>, event: &str) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM task_blocks WHERE connection_id = ? AND outside_event = ?",
            &[id.as_str().into(), event.into()],
        )?;
        Ok(())
    }

    fn forget_task_blocks(&self, id: &Id<Connection>, over_by: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM task_blocks WHERE connection_id = ? AND ends_at <= ?",
            &[id.as_str().into(), at(over_by)],
        )?;
        Ok(())
    }

    fn forget_own_calendar(&self, id: &Id<Connection>) -> Result<(), DbFault> {
        for sql in [
            "DELETE FROM task_blocks WHERE connection_id = ?",
            "DELETE FROM own_calendars WHERE connection_id = ?",
        ] {
            self.0.run(sql, &[id.as_str().into()])?;
        }
        Ok(())
    }
}
