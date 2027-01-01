//! Time cards: weeks, their lines, and what a studio expects.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_contract::time_card::{EarlierWeek, PayLine, TimeLinePlan, WaitingWeek};
use openmind_core::id::{Id, Person, Studio, TimeLine};
use openmind_core::time_card::{HourLimits, PayPeriod, Week};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::time_cards::{LineRow, TimeCardRepo, WeekKey, WeekRow, Written};

use super::SqlRepos;
use crate::columns::{
    at, chosen, first, maybe_at, maybe_parsed, maybe_time, number, parsed, saved, time, word,
};

fn day(day: Date) -> SqlValue {
    day.to_string().as_str().into()
}

fn week(row: &dyn Row) -> Result<WeekRow, DbFault> {
    Ok(WeekRow {
        key: WeekKey {
            studio: parsed(row, "studio_id")?,
            person: parsed(row, "person_id")?,
            monday: parsed(row, "monday")?,
        },
        state: chosen(row, "state")?,
        reason: row.maybe_text("reason")?,
        returned_because: row.maybe_text("returned_because")?,
        sent_at: maybe_time(row, "sent_at")?,
        decided_by: maybe_parsed(row, "decided_by")?,
        decided_at: maybe_time(row, "decided_at")?,
        version: number(row, "version")?,
    })
}

macro_rules! lines {
    ($rest:literal) => {
        concat!(
            "SELECT l.*, t.title AS task FROM time_lines AS l LEFT JOIN tasks AS t USING (task_id) ",
            $rest
        )
    };
}

fn line(row: &dyn Row) -> Result<LineRow, DbFault> {
    Ok(LineRow {
        id: parsed(row, "time_line_id")?,
        studio: parsed(row, "studio_id")?,
        person: parsed(row, "person_id")?,
        plan: TimeLinePlan {
            day: parsed(row, "day")?,
            task_id: maybe_parsed(row, "task_id")?,
            minutes: number::<u16>(row, "minutes")?.into(),
            note: row.text("note")?.into(),
        },
        task: row.maybe_text("task")?,
        written_by: parsed(row, "written_by")?,
        is_removed: maybe_time(row, "removed_at")?.is_some(),
    })
}

fn minutes(row: &dyn Row, column: &'static str) -> Result<Option<u16>, DbFault> {
    let minutes = row.maybe_int(column)?;
    minutes
        .map(|minutes| u16::try_from(minutes).map_err(|_| DbFault::Corrupt { column }))
        .transpose()
}

impl<S: Sql> TimeCardRepo for SqlRepos<'_, S> {
    fn week(&self, key: &WeekKey) -> Result<Option<WeekRow>, DbFault> {
        let found = self.0.rows(
            "SELECT * FROM time_weeks WHERE studio_id = ? AND person_id = ? AND monday = ?",
            &[
                key.studio.as_str().into(),
                key.person.as_str().into(),
                day(key.monday),
            ],
            week,
        )?;
        Ok(first(found))
    }

    fn weeks(&self, studio: &Id<Studio>, monday: Date) -> Result<Vec<WeekRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM time_weeks WHERE studio_id = ? AND monday = ? ORDER BY person_id",
            &[studio.as_str().into(), day(monday)],
            week,
        )
    }

    fn weeks_before(&self, week: &WeekKey) -> Result<Vec<EarlierWeek>, DbFault> {
        self.0.rows(
            "SELECT w.monday, w.state,
               (SELECT coalesce(sum(l.minutes), 0) FROM time_lines AS l
                WHERE l.person_id = w.person_id AND l.studio_id = w.studio_id
                  AND l.removed_at IS NULL AND l.day >= w.monday
                  AND l.day < date(w.monday, '+7 days')) AS minutes
             FROM time_weeks AS w WHERE w.studio_id = ? AND w.person_id = ? AND w.monday < ?
             ORDER BY w.monday DESC LIMIT 53",
            &[
                week.studio.as_str().into(),
                week.person.as_str().into(),
                day(week.monday),
            ],
            |row| {
                Ok(EarlierWeek {
                    monday: parsed(row, "monday")?,
                    state: chosen(row, "state")?,
                    minutes: number(row, "minutes")?,
                })
            },
        )
    }

    fn waiting(&self, studio: &Id<Studio>) -> Result<Vec<WaitingWeek>, DbFault> {
        self.0.rows(
            "SELECT w.person_id, w.monday, w.sent_at,
               trim(p.given_name || ' ' || p.family_name) AS person
             FROM time_weeks AS w JOIN people AS p USING (person_id)
             WHERE w.studio_id = ? AND w.state = 'sent' ORDER BY w.monday, person, w.person_id",
            &[studio.as_str().into()],
            |row| {
                Ok(WaitingWeek {
                    person_id: parsed(row, "person_id")?,
                    person: row.text("person")?,
                    monday: parsed(row, "monday")?,
                    sent_at: time(row, "sent_at")?,
                })
            },
        )
    }

    fn set_week(&self, week: &WeekRow) -> Result<Saved, DbFault> {
        let key = &week.key;
        let given = [
            key.studio.as_str().into(),
            key.person.as_str().into(),
            day(key.monday),
            word(&week.state)?,
            week.reason.as_deref().into(),
            week.returned_because.as_deref().into(),
            maybe_at(week.sent_at),
            week.decided_by.as_ref().map(Id::as_str).into(),
            maybe_at(week.decided_at),
            i64::from(week.version).into(),
        ];
        let sql = if week.version == 0 {
            "INSERT INTO time_weeks (studio_id, person_id, monday, state, reason, returned_because,
               sent_at, decided_by, decided_at, version)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10 + 1) ON CONFLICT DO NOTHING"
        } else {
            "UPDATE time_weeks SET state = ?4, reason = ?5, returned_because = ?6, sent_at = ?7,
               decided_by = ?8, decided_at = ?9, version = version + 1
             WHERE studio_id = ?1 AND person_id = ?2 AND monday = ?3 AND version = ?10"
        };
        Ok(saved(self.0.run(sql, &given)?))
    }

    fn line(&self, id: &Id<TimeLine>) -> Result<Option<LineRow>, DbFault> {
        let sql = lines!("WHERE l.time_line_id = ?");
        Ok(first(self.0.rows(sql, &[id.as_str().into()], line)?))
    }

    fn lines(&self, key: &WeekKey) -> Result<Vec<LineRow>, DbFault> {
        let sql = lines!(
            "WHERE l.person_id = ? AND l.studio_id = ? AND l.day BETWEEN ? AND ?
               AND l.removed_at IS NULL
             ORDER BY l.day, l.written_at, l.time_line_id"
        );
        let given = [
            key.person.as_str().into(),
            key.studio.as_str().into(),
            day(key.monday),
            day(Week::of(key.monday).sunday()),
        ];
        self.0.rows(sql, &given, line)
    }

    fn add_line(
        &self,
        line: &LineRow,
        replaces: Option<&Id<TimeLine>>,
        now: Timestamp,
    ) -> Result<(), DbFault> {
        let plan = &line.plan;
        self.0.run(
            "INSERT INTO time_lines (time_line_id, studio_id, person_id, day, task_id, minutes, note,
               replaces, written_by, written_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                line.id.as_str().into(),
                line.studio.as_str().into(),
                line.person.as_str().into(),
                day(plan.day),
                plan.task_id.as_ref().map(Id::as_str).into(),
                i64::from(plan.minutes.get()).into(),
                plan.note.as_typed().into(),
                replaces.map(Id::as_str).into(),
                line.written_by.as_str().into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn remove_line(
        &self,
        line: &Id<TimeLine>,
        by: &Id<Person>,
        now: Timestamp,
    ) -> Result<bool, DbFault> {
        let removed = self.0.run(
            "UPDATE time_lines SET removed_by = ?, removed_at = ?
             WHERE time_line_id = ? AND removed_at IS NULL",
            &[by.as_str().into(), at(now), line.as_str().into()],
        )?;
        Ok(removed > 0)
    }

    fn minutes_on(&self, person: &Id<Person>, on: Date) -> Result<u32, DbFault> {
        let found = self.0.rows(
            "SELECT coalesce(sum(minutes), 0) AS minutes FROM time_lines
             WHERE person_id = ? AND day = ? AND removed_at IS NULL",
            &[person.as_str().into(), day(on)],
            |row| number(row, "minutes"),
        )?;
        Ok(first(found).unwrap_or(0))
    }

    fn written(
        &self,
        studio: &Id<Studio>,
        from: Date,
        until: Date,
    ) -> Result<Vec<Written>, DbFault> {
        self.0.rows(
            "SELECT person_id, sum(minutes) AS minutes FROM time_lines
             WHERE studio_id = ? AND day BETWEEN ? AND ? AND removed_at IS NULL
             GROUP BY person_id",
            &[studio.as_str().into(), day(from), day(until)],
            |row| {
                Ok(Written {
                    person: parsed(row, "person_id")?,
                    minutes: number(row, "minutes")?,
                })
            },
        )
    }

    fn pay_lines(
        &self,
        studio: &Id<Studio>,
        from: Date,
        until: Date,
    ) -> Result<Vec<PayLine>, DbFault> {
        // The Monday of a day: the last Monday that is not after it.
        self.0.rows(
            "SELECT l.person_id, trim(p.given_name || ' ' || p.family_name) AS person, l.day,
               t.title AS task, l.note, l.minutes, w.state
             FROM time_lines AS l JOIN people AS p USING (person_id)
               LEFT JOIN tasks AS t USING (task_id)
               JOIN time_weeks AS w ON w.studio_id = l.studio_id AND w.person_id = l.person_id
                 AND w.monday = date(l.day, '-6 days', 'weekday 1')
             WHERE l.studio_id = ? AND l.day BETWEEN ? AND ? AND l.removed_at IS NULL
             ORDER BY person, l.person_id, l.day, l.written_at, l.time_line_id",
            &[studio.as_str().into(), day(from), day(until)],
            |row| {
                Ok(PayLine {
                    person_id: parsed(row, "person_id")?,
                    person: row.text("person")?,
                    day: parsed(row, "day")?,
                    task: row.maybe_text("task")?,
                    note: row.text("note")?,
                    minutes: number(row, "minutes")?,
                    state: chosen(row, "state")?,
                })
            },
        )
    }

    fn limits(&self, studio: &Id<Studio>, person: &Id<Person>) -> Result<HourLimits, DbFault> {
        let found = self.0.rows(
            "SELECT usual_minutes, most_minutes FROM hour_limits
             WHERE studio_id = ? AND person_id = ?",
            &[studio.as_str().into(), person.as_str().into()],
            |row| {
                Ok(HourLimits {
                    usual_minutes: minutes(row, "usual_minutes")?,
                    most_minutes: minutes(row, "most_minutes")?,
                })
            },
        )?;
        Ok(first(found).unwrap_or_default())
    }

    fn set_limits(
        &self,
        studio: &Id<Studio>,
        person: &Id<Person>,
        limits: HourLimits,
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO hour_limits (studio_id, person_id, usual_minutes, most_minutes)
             VALUES (?, ?, ?, ?) ON CONFLICT (studio_id, person_id) DO UPDATE
               SET usual_minutes = excluded.usual_minutes, most_minutes = excluded.most_minutes",
            &[
                studio.as_str().into(),
                person.as_str().into(),
                limits.usual_minutes.map(i64::from).into(),
                limits.most_minutes.map(i64::from).into(),
            ],
        )?;
        Ok(())
    }

    fn pay_period(&self, studio: &Id<Studio>) -> Result<Option<PayPeriod>, DbFault> {
        let found = self.0.rows(
            "SELECT first_monday, weeks FROM pay_periods WHERE studio_id = ?",
            &[studio.as_str().into()],
            |row| {
                Ok(PayPeriod {
                    first_monday: parsed(row, "first_monday")?,
                    weeks: number(row, "weeks")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn set_pay_period(&self, studio: &Id<Studio>, period: PayPeriod) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO pay_periods (studio_id, first_monday, weeks) VALUES (?, ?, ?)
             ON CONFLICT (studio_id) DO UPDATE
               SET first_monday = excluded.first_monday, weeks = excluded.weeks",
            &[
                studio.as_str().into(),
                day(period.first_monday),
                i64::from(period.weeks).into(),
            ],
        )?;
        Ok(())
    }
}
