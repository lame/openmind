//! Tasks, projects, and the lanes and kinds they are sorted by.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::board::{KindInfo, LaneInfo, ProjectInfo, ProjectPlan, TaskInfo, TaskPlan};
use openmind_core::board::planned_minutes;
use openmind_core::id::{Id, Kind, Project, Studio, Task};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::board::{
    BoardLists, BoardRepo, Changer, LogRow, ProjectRow, TaskMove, TaskRow,
};

use super::SqlRepos;
use crate::columns::{
    at, chosen, first, maybe_at, maybe_parsed, maybe_time, number, parsed, saved, time, word,
};

macro_rules! tasks {
    ($rest:literal) => {
        concat!(
            "SELECT t.*, k.minutes AS usual,
               trim(who.given_name || ' ' || who.family_name) AS person,
               (SELECT coalesce(sum(m.minutes), 0) FROM time_lines AS m
                WHERE m.task_id = t.task_id AND m.removed_at IS NULL) AS spent,
               (SELECT count(*) FROM task_log AS l
                WHERE l.task_id = t.task_id AND l.what = 'comment') AS comments,
               CASE WHEN t.state = 'in_review' THEN
                 (SELECT max(l.at) FROM task_log AS l WHERE l.task_id = t.task_id
                    AND l.what IN ('state','made') AND l.is_now = 'in_review') END AS review_since
             FROM tasks AS t LEFT JOIN task_kinds AS k USING (task_kind_id)
               LEFT JOIN people AS who ON who.person_id = t.assigned_to ",
            $rest
        )
    };
}

macro_rules! projects {
    ($rest:literal) => {
        concat!(
            "SELECT p.*, trim(who.given_name || ' ' || who.family_name) AS leader,
               (SELECT count(*) FROM tasks AS t
                WHERE t.project_id = p.project_id AND t.state <> 'cancelled') AS tasks,
               (SELECT count(*) FROM tasks AS t
                WHERE t.project_id = p.project_id AND t.state = 'done') AS tasks_done
             FROM projects AS p LEFT JOIN people AS who ON who.person_id = p.led_by ",
            $rest
        )
    };
}

fn minutes(row: &dyn Row, column: &'static str) -> Result<Option<u16>, DbFault> {
    let minutes = row.maybe_int(column)?;
    minutes
        .map(|minutes| u16::try_from(minutes).map_err(|_| DbFault::Corrupt { column }))
        .transpose()
}

fn task(row: &dyn Row) -> Result<TaskInfo, DbFault> {
    let own = minutes(row, "minutes")?;
    Ok(TaskInfo {
        task_id: parsed(row, "task_id")?,
        plan: TaskPlan {
            title: row.text("title")?.into(),
            notes: row.text("notes")?.into(),
            task_lane_id: maybe_parsed(row, "task_lane_id")?,
            task_kind_id: maybe_parsed(row, "task_kind_id")?,
            project_id: maybe_parsed(row, "project_id")?,
            person_id: maybe_parsed(row, "assigned_to")?,
            priority: chosen(row, "priority")?,
            review: chosen(row, "review")?,
            starts_on: maybe_parsed(row, "starts_on")?,
            due_on: maybe_parsed(row, "due_on")?,
            minutes: own.map(Into::into),
        },
        person: row.maybe_text("person")?,
        state: chosen(row, "state")?,
        planned_minutes: planned_minutes(own, minutes(row, "usual")?),
        spent_minutes: number(row, "spent")?,
        comments: number(row, "comments")?,
        closed_at: maybe_time(row, "closed_at")?,
        review_since: maybe_time(row, "review_since")?,
        carried_from: maybe_parsed(row, "carried_from")?,
        version: number(row, "version")?,
    })
}

fn project(row: &dyn Row) -> Result<ProjectRow, DbFault> {
    let info = ProjectInfo {
        project_id: parsed(row, "project_id")?,
        plan: ProjectPlan {
            name: row.text("name")?.into(),
            led_by: maybe_parsed(row, "led_by")?,
            starts_on: maybe_parsed(row, "starts_on")?,
            due_on: maybe_parsed(row, "due_on")?,
            state: chosen(row, "state")?,
        },
        leader: row.maybe_text("leader")?,
        tasks: number(row, "tasks")?,
        tasks_done: number(row, "tasks_done")?,
        version: number(row, "version")?,
    };
    Ok(ProjectRow {
        studio: parsed(row, "studio_id")?,
        info,
    })
}

fn id<K: Kind>(id: Option<&Id<K>>) -> SqlValue {
    id.map(Id::as_str).into()
}

fn day(day: Option<Date>) -> SqlValue {
    day.map(|day| day.to_string()).as_deref().into()
}

fn place(number: usize) -> SqlValue {
    i64::try_from(number).unwrap_or(i64::MAX).into()
}

/// In the order of the columns in the statements below.
fn planned(plan: &TaskPlan) -> Result<[SqlValue; 11], DbFault> {
    Ok([
        plan.title.as_typed().into(),
        plan.notes.as_typed().into(),
        id(plan.task_lane_id.as_ref()),
        id(plan.task_kind_id.as_ref()),
        id(plan.project_id.as_ref()),
        id(plan.person_id.as_ref()),
        word(&plan.priority)?,
        word(&plan.review)?,
        day(plan.starts_on),
        day(plan.due_on),
        plan.minutes.map(|n| i64::from(n.get())).into(),
    ])
}

impl<S: Sql> SqlRepos<'_, S> {
    fn put_unlisted_away(&self, by: &Changer, now: Timestamp) -> Result<(), DbFault> {
        let who = [
            by.person.as_str().into(),
            i64::from(by.by_program).into(),
            at(now),
        ];
        for sql in [
            "INSERT INTO task_log (person_id, by_program, at, task_id, what, was)
             SELECT ?1, ?2, ?3, task_id, 'lane', task_lane_id FROM tasks
             WHERE state NOT IN ('done','cancelled')
               AND task_lane_id IN (SELECT task_lane_id FROM task_lanes WHERE position < 0)",
            "INSERT INTO task_log (person_id, by_program, at, task_id, what, was)
             SELECT ?1, ?2, ?3, task_id, 'kind', task_kind_id FROM tasks
             WHERE state NOT IN ('done','cancelled')
               AND task_kind_id IN (SELECT task_kind_id FROM task_kinds WHERE position < 0)",
            "INSERT INTO task_log (person_id, by_program, at, task_id, what, is_now)
             SELECT ?1, ?2, ?3, t.task_id, 'minutes', CAST(k.minutes AS TEXT)
             FROM tasks AS t JOIN task_kinds AS k USING (task_kind_id)
             WHERE t.state NOT IN ('done','cancelled') AND t.minutes IS NULL AND k.position < 0",
        ] {
            self.0.run(sql, &who)?;
        }
        for sql in [
            "UPDATE tasks SET task_lane_id = NULL, version = version + 1 WHERE state NOT IN ('done','cancelled')
               AND task_lane_id IN (SELECT task_lane_id FROM task_lanes WHERE position < 0)",
            "UPDATE tasks SET task_kind_id = NULL, version = version + 1, minutes = coalesce(minutes,
                 (SELECT k.minutes FROM task_kinds AS k WHERE k.task_kind_id = tasks.task_kind_id))
             WHERE state NOT IN ('done','cancelled')
               AND task_kind_id IN (SELECT task_kind_id FROM task_kinds WHERE position < 0)",
        ] {
            self.0.run(sql, &[])?;
        }
        for sql in [
            "UPDATE task_lanes SET archived_at = ?, position = 0 WHERE position < 0",
            "UPDATE task_kinds SET archived_at = ?, position = 0 WHERE position < 0",
        ] {
            self.0.run(sql, &[at(now)])?;
        }
        Ok(())
    }

    fn count_board_change(&self, version: u32) -> Result<Saved, DbFault> {
        self.0.run(
            "INSERT INTO board_settings (only_one, version) VALUES (1, 0) ON CONFLICT DO NOTHING",
            &[],
        )?;
        let changed = self.0.run(
            "UPDATE board_settings SET version = version + 1 WHERE version = ?",
            &[i64::from(version).into()],
        )?;
        Ok(saved(changed))
    }
}

impl<S: Sql> BoardRepo for SqlRepos<'_, S> {
    fn lists(&self) -> Result<BoardLists, DbFault> {
        let lanes = self.0.rows(
            "SELECT task_lane_id, name FROM task_lanes WHERE archived_at IS NULL ORDER BY position",
            &[],
            |row| {
                Ok(LaneInfo {
                    task_lane_id: parsed(row, "task_lane_id")?,
                    name: row.text("name")?,
                })
            },
        )?;
        let kinds = self.0.rows(
            "SELECT task_kind_id, name, minutes FROM task_kinds
             WHERE archived_at IS NULL ORDER BY position",
            &[],
            |row| {
                Ok(KindInfo {
                    task_kind_id: parsed(row, "task_kind_id")?,
                    name: row.text("name")?,
                    minutes: number(row, "minutes")?,
                })
            },
        )?;
        let version = self
            .0
            .rows("SELECT version FROM board_settings", &[], |row| {
                number(row, "version")
            })?;
        Ok(BoardLists {
            lanes,
            kinds,
            version: first(version).unwrap_or(0),
        })
    }

    fn set_lists(
        &self,
        lists: &BoardLists,
        by: &Changer,
        now: Timestamp,
    ) -> Result<Saved, DbFault> {
        if self.count_board_change(lists.version)? == Saved::SomeoneElseChangedIt {
            return Ok(Saved::SomeoneElseChangedIt);
        }
        for sql in [
            "UPDATE task_lanes SET position = -1 WHERE archived_at IS NULL",
            "UPDATE task_kinds SET position = -1 WHERE archived_at IS NULL",
        ] {
            self.0.run(sql, &[])?;
        }
        for (number, lane) in lists.lanes.iter().enumerate() {
            self.0.run(
                "INSERT INTO task_lanes (task_lane_id, name, position) VALUES (?, ?, ?)
                 ON CONFLICT (task_lane_id) DO UPDATE
                   SET name = excluded.name, position = excluded.position",
                &[
                    lane.task_lane_id.as_str().into(),
                    lane.name.as_str().into(),
                    place(number),
                ],
            )?;
        }
        for (number, kind) in lists.kinds.iter().enumerate() {
            self.0.run(
                "INSERT INTO task_kinds (task_kind_id, name, minutes, position) VALUES (?, ?, ?, ?)
                 ON CONFLICT (task_kind_id) DO UPDATE SET name = excluded.name,
                   minutes = excluded.minutes, position = excluded.position",
                &[
                    kind.task_kind_id.as_str().into(),
                    kind.name.as_str().into(),
                    i64::from(kind.minutes).into(),
                    place(number),
                ],
            )?;
        }
        self.put_unlisted_away(by, now)?;
        Ok(Saved::Yes)
    }

    fn tasks(&self, studio: &Id<Studio>, since: Timestamp) -> Result<Vec<TaskInfo>, DbFault> {
        // Two questions, because one with OR would walk through everything that was ever finished.
        let open =
            tasks!("WHERE t.studio_id = ? AND t.closed_at IS NULL ORDER BY t.place, t.task_id");
        let closed = tasks!(
            "WHERE t.studio_id = ? AND t.closed_at >= ? ORDER BY t.closed_at DESC, t.task_id DESC"
        );
        let mut found = self.0.rows(open, &[studio.as_str().into()], task)?;
        let given = [studio.as_str().into(), at(since)];
        found.extend(self.0.rows(closed, &given, task)?);
        Ok(found)
    }

    fn closed_tasks(
        &self,
        studio: &Id<Studio>,
        after: Option<&Id<Task>>,
        at_most: u16,
    ) -> Result<Vec<TaskInfo>, DbFault> {
        let sql = tasks!(
            "WHERE t.studio_id = ?1 AND t.closed_at IS NOT NULL AND (?2 IS NULL
               OR (t.closed_at, t.task_id) <
                  (SELECT a.closed_at, a.task_id FROM tasks AS a WHERE a.task_id = ?2))
             ORDER BY t.closed_at DESC, t.task_id DESC LIMIT ?3"
        );
        let given = [studio.as_str().into(), id(after), i64::from(at_most).into()];
        self.0.rows(sql, &given, task)
    }

    fn task(&self, id: &Id<Task>) -> Result<Option<TaskRow>, DbFault> {
        let sql = tasks!("WHERE t.task_id = ?");
        let found = self.0.rows(sql, &[id.as_str().into()], |row| {
            Ok(TaskRow {
                studio: parsed(row, "studio_id")?,
                info: task(row)?,
            })
        })?;
        Ok(first(found))
    }

    fn add_task(&self, row: &TaskRow, now: Timestamp) -> Result<(), DbFault> {
        let state = word(&row.info.state)?;
        let mut given = vec![
            row.info.task_id.as_str().into(),
            row.studio.as_str().into(),
            state,
            at(now),
            maybe_at(row.info.closed_at),
        ];
        given.extend(planned(&row.info.plan)?);
        self.0.run(
            "INSERT INTO tasks (task_id, studio_id, state, created_at, closed_at, title, notes,
               task_lane_id, task_kind_id, project_id, assigned_to, priority, review, starts_on,
               due_on, minutes, place, version)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
               (SELECT coalesce(max(place), 0) + 1 FROM tasks WHERE studio_id = ?2 AND state = ?3), 1)",
            &given,
        )?;
        Ok(())
    }

    fn change_task(&self, id: &Id<Task>, plan: &TaskPlan, version: u32) -> Result<Saved, DbFault> {
        let mut given = planned(plan)?.to_vec();
        given.extend([id.as_str().into(), i64::from(version).into()]);
        let changed = self.0.run(
            "UPDATE tasks SET title = ?1, notes = ?2, task_lane_id = ?3, task_kind_id = ?4,
               project_id = ?5, assigned_to = ?6, priority = ?7, review = ?8, starts_on = ?9,
               due_on = ?10, minutes = ?11, version = version + 1,
               carried_from = CASE
                 WHEN due_on IS ?10 AND starts_on IS ?9 AND priority = ?7 THEN carried_from END
             WHERE task_id = ?12 AND version = ?13",
            &given,
        )?;
        Ok(saved(changed))
    }

    fn move_task(&self, to: &TaskMove<'_>) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE tasks SET state = ?, task_lane_id = ?, closed_at = ?, priority = ?,
               starts_on = ?, due_on = ?, carried_from = ?, version = version + 1
             WHERE task_id = ? AND version = ?",
            &[
                word(&to.state)?,
                id(to.lane),
                maybe_at(to.closed_at),
                word(&to.priority)?,
                day(to.days.starts_on),
                day(to.days.due_on),
                day(to.carried_from),
                to.task.as_str().into(),
                i64::from(to.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn put(&self, task: &Id<Task>, before: Option<&Id<Task>>) -> Result<bool, DbFault> {
        let Some(before) = before else {
            self.0.run(
                "UPDATE tasks SET place = (SELECT max(o.place) + 1 FROM tasks AS o
                   WHERE o.studio_id = tasks.studio_id AND o.state = tasks.state)
                 WHERE task_id = ?",
                &[task.as_str().into()],
            )?;
            return Ok(true);
        };
        let both = [task.as_str().into(), before.as_str().into()];
        let put = self.0.run(
            "UPDATE tasks SET place = o.place FROM tasks AS o
             WHERE tasks.task_id = ?1 AND o.task_id = ?2 AND ?1 <> ?2
               AND o.studio_id = tasks.studio_id AND o.state = tasks.state",
            &both,
        )?;
        if put == 0 {
            return Ok(false);
        }
        self.0.run(
            "UPDATE tasks SET place = tasks.place + 1 FROM tasks AS o
             WHERE o.task_id = ?1 AND tasks.task_id <> ?1 AND tasks.studio_id = o.studio_id
               AND tasks.state = o.state AND tasks.place >= o.place",
            &[task.as_str().into()],
        )?;
        Ok(true)
    }

    fn log(&self, task: &Id<Task>) -> Result<Vec<LogRow>, DbFault> {
        self.0.rows(
            "SELECT person_id, by_program, at, what, was, is_now FROM task_log WHERE task_id = ?
             ORDER BY task_log_id",
            &[task.as_str().into()],
            |row| {
                Ok(LogRow {
                    at: time(row, "at")?,
                    by: parsed(row, "person_id")?,
                    by_program: row.int("by_program")? != 0,
                    what: chosen(row, "what")?,
                    was: row.maybe_text("was")?,
                    is_now: row.maybe_text("is_now")?,
                })
            },
        )
    }

    fn add_log(&self, task: &Id<Task>, line: &LogRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO task_log (task_id, person_id, by_program, at, what, was, is_now)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                task.as_str().into(),
                line.by.as_str().into(),
                i64::from(line.by_program).into(),
                at(line.at),
                word(&line.what)?,
                line.was.as_deref().into(),
                line.is_now.as_deref().into(),
            ],
        )?;
        Ok(())
    }

    fn projects(&self, studio: &Id<Studio>) -> Result<Vec<ProjectInfo>, DbFault> {
        let sql = projects!(
            "WHERE p.studio_id = ?
             ORDER BY p.state <> 'open', p.due_on IS NULL, p.due_on, p.name, p.project_id"
        );
        let found = self.0.rows(sql, &[studio.as_str().into()], project)?;
        Ok(found.into_iter().map(|row| row.info).collect())
    }

    fn project(&self, id: &Id<Project>) -> Result<Option<ProjectRow>, DbFault> {
        let sql = projects!("WHERE p.project_id = ?");
        Ok(first(self.0.rows(sql, &[id.as_str().into()], project)?))
    }

    fn add_project(&self, project: &ProjectRow, now: Timestamp) -> Result<(), DbFault> {
        let plan = &project.info.plan;
        self.0.run(
            "INSERT INTO projects (project_id, studio_id, name, led_by, starts_on, due_on, state,
               created_at, version) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 1)",
            &[
                project.info.project_id.as_str().into(),
                project.studio.as_str().into(),
                plan.name.as_typed().into(),
                id(plan.led_by.as_ref()),
                day(plan.starts_on),
                day(plan.due_on),
                word(&plan.state)?,
                at(now),
            ],
        )?;
        Ok(())
    }

    fn change_project(
        &self,
        project: &Id<Project>,
        plan: &ProjectPlan,
        version: u32,
    ) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE projects SET name = ?, led_by = ?, starts_on = ?, due_on = ?, state = ?,
               version = version + 1 WHERE project_id = ? AND version = ?",
            &[
                plan.name.as_typed().into(),
                id(plan.led_by.as_ref()),
                day(plan.starts_on),
                day(plan.due_on),
                word(&plan.state)?,
                project.as_str().into(),
                i64::from(version).into(),
            ],
        )?;
        Ok(saved(changed))
    }
}
