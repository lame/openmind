//! What is held when, where and by whom.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::appointment::Around;
use openmind_core::busy::Interval;
use openmind_core::id::{CourseRun, Id, Series, Session, Studio};
use openmind_core::schedule::{Changed, Days, Rule, SessionState, Slot};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::schedule::{
    InSeries, InStanding, Private, Profile, Resource, ScheduleRepo, SeriesRow, SessionRow,
    StaffName, Staging, UsedBy,
};

use super::SqlRepos;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_parsed, number, parsed, saved, time, word,
};

/// All of a session, with what it needs of its option. `s` is the session.
macro_rules! session_columns {
    () => {
        "s.session_id, s.service_id, s.studio_id, s.series_id, s.series_on, s.room_id,
               s.starts_at, s.ends_at, s.local_on, s.local_time, s.capacity, s.online_capacity,
               s.state, s.changed_fields, s.cancelled_reason, s.version, s.appointment_option_id,
               s.standing_id, s.standing_on, s.course_run_id,
               o.before_minutes + coalesce(h.travel_minutes, 0) AS before_minutes,
               o.after_minutes + coalesce(h.travel_minutes, 0) AS after_minutes,
               s.client_place_id,
               (SELECT person_id FROM session_staff AS t
                WHERE t.session_id = s.session_id AND t.duty = 'lead') AS instructor_id
             FROM sessions AS s LEFT JOIN appointment_options AS o USING (appointment_option_id)
               LEFT JOIN client_places AS h ON h.client_place_id = s.client_place_id"
    };
}
pub(super) use session_columns;

fn staging(row: &dyn Row) -> Result<Staging, DbFault> {
    Ok(Staging {
        room: maybe_parsed(row, "room_id")?,
        instructor: maybe_parsed(row, "instructor_id")?,
        capacity: number(row, "capacity")?,
        online_capacity: number(row, "online_capacity")?,
    })
}

fn series(row: &dyn Row) -> Result<SeriesRow, DbFault> {
    let days = Days::from_bits(number(row, "weekdays")?);
    Ok(SeriesRow {
        id: parsed(row, "series_id")?,
        service: parsed(row, "service_id")?,
        studio: parsed(row, "studio_id")?,
        rule: Rule {
            days: days.map_err(|_| DbFault::Corrupt { column: "weekdays" })?,
            every_weeks: number(row, "every_weeks")?,
            time: parsed(row, "local_time")?,
            from_on: parsed(row, "from_on")?,
            until_on: maybe_parsed(row, "until_on")?,
        },
        minutes: number(row, "minutes")?,
        staging: staging(row)?,
        made_until: parsed(row, "made_until_on")?,
        version: number(row, "version")?,
    })
}

fn private(row: &dyn Row) -> Result<Option<Private>, DbFault> {
    let Some(option) = maybe_parsed(row, "appointment_option_id")? else {
        return Ok(None);
    };
    let around = Around {
        before: number(row, "before_minutes")?,
        after: number(row, "after_minutes")?,
    };
    let standing = maybe_parsed(row, "standing_id")?;
    let day = maybe_parsed(row, "standing_on")?;
    let standing = standing.zip(day).map(|(id, day)| InStanding { id, day });
    Ok(Some(Private {
        option,
        around,
        standing,
        home: maybe_parsed(row, "client_place_id")?,
    }))
}

/// As it is stored.
pub(super) fn named(resource: Resource<'_>) -> (&'static str, &str) {
    match resource {
        Resource::Room(room) => ("room", room.as_str()),
        Resource::Person(person) => ("person", person.as_str()),
    }
}

pub(super) fn session(row: &dyn Row) -> Result<SessionRow, DbFault> {
    let series = maybe_parsed(row, "series_id")?;
    let day = maybe_parsed(row, "series_on")?;
    Ok(SessionRow {
        id: parsed(row, "session_id")?,
        service: parsed(row, "service_id")?,
        studio: parsed(row, "studio_id")?,
        in_series: series
            .zip(day)
            .map(|(series, day)| InSeries { series, day }),
        course: maybe_parsed(row, "course_run_id")?,
        slot: Slot {
            day: parsed(row, "local_on")?,
            time: parsed(row, "local_time")?,
            starts_at: time(row, "starts_at")?,
            ends_at: time(row, "ends_at")?,
        },
        staging: staging(row)?,
        private: private(row)?,
        state: chosen(row, "state")?,
        changed: Changed::from_bits(number(row, "changed_fields")?),
        cancelled_reason: row.maybe_text("cancelled_reason")?,
        version: number(row, "version")?,
    })
}

pub(super) fn text(day: Date) -> SqlValue {
    SqlValue::Text(day.to_string())
}

fn clock(slot: &Slot) -> SqlValue {
    SqlValue::Text(slot.time.strftime("%H:%M").to_string())
}

fn id_of<K: openmind_core::id::Kind>(id: Option<&Id<K>>) -> SqlValue {
    id.map(Id::as_str).into()
}

impl<S: Sql> SqlRepos<'_, S> {
    /// Gives the session what it needs, and nothing that it had before.
    fn hold(&self, session: &SessionRow) -> Result<(), DbFault> {
        self.let_go(&session.id)?;
        let staging = &session.staging;
        if let Some(instructor) = &staging.instructor {
            self.0.run(
                "INSERT INTO session_staff (session_id, person_id, duty) VALUES (?, ?, 'lead')",
                &[session.id.as_str().into(), instructor.as_str().into()],
            )?;
        }
        if session.state == SessionState::Cancelled {
            return Ok(());
        }
        let room = staging.room.as_ref().map(|room| ("room", room.as_str()));
        let person = staging.instructor.as_ref();
        let person = person.map(|person| ("person", person.as_str()));
        let needed = session.needed();
        for (kind, resource) in [room, person].into_iter().flatten() {
            self.0.run(
                "INSERT INTO allocations (allocation_id, resource_kind, resource_id, starts_at,
                   ends_at, holder_kind, holder_id)
                 VALUES (?1 || '/' || ?2, ?2, ?3, ?4, ?5, 'session', ?1)",
                &[
                    session.id.as_str().into(),
                    kind.into(),
                    resource.into(),
                    at(needed.start),
                    at(needed.end),
                ],
            )?;
        }
        Ok(())
    }

    fn let_go(&self, session: &Id<Session>) -> Result<(), DbFault> {
        for sql in [
            "DELETE FROM session_staff WHERE session_id = ?",
            "DELETE FROM allocations WHERE holder_kind = 'session' AND holder_id = ?",
        ] {
            self.0.run(sql, &[session.as_str().into()])?;
        }
        Ok(())
    }
}

impl<S: Sql> ScheduleRepo for SqlRepos<'_, S> {
    fn series(&self, id: &Id<Series>) -> Result<Option<SeriesRow>, DbFault> {
        let found = self.0.rows(
            "SELECT series_id, service_id, studio_id, room_id, instructor_id, weekdays, every_weeks,
               local_time, minutes, capacity, online_capacity, from_on, until_on, made_until_on,
               version
             FROM series WHERE series_id = ?",
            &[id.as_str().into()],
            series,
        )?;
        Ok(first(found))
    }

    fn series_after(&self, studio: &Id<Studio>, day: Date) -> Result<Vec<SeriesRow>, DbFault> {
        self.0.rows(
            "SELECT series_id, service_id, studio_id, room_id, instructor_id, weekdays, every_weeks,
               local_time, minutes, capacity, online_capacity, from_on, until_on, made_until_on,
               version
             FROM series WHERE studio_id = ?
               AND (until_on IS NULL OR (until_on > ? AND until_on >= from_on))
             ORDER BY local_time, series_id",
            &[studio.as_str().into(), text(day)],
            series,
        )
    }

    fn add_series(&self, new: &SeriesRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO series (series_id, service_id, studio_id, room_id, instructor_id, weekdays, every_weeks,
               local_time, minutes, capacity, online_capacity, from_on, until_on, made_until_on,
               version)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.service.as_str().into(),
                new.studio.as_str().into(),
                id_of(new.staging.room.as_ref()),
                id_of(new.staging.instructor.as_ref()),
                i64::from(new.rule.days.bits()).into(),
                i64::from(new.rule.every_weeks).into(),
                SqlValue::Text(new.rule.time.strftime("%H:%M").to_string()),
                i64::from(new.minutes).into(),
                i64::from(new.staging.capacity).into(),
                i64::from(new.staging.online_capacity).into(),
                text(new.rule.from_on),
                new.rule.until_on.map_or(SqlValue::Null, text),
                text(new.made_until),
                i64::from(new.version).into(),
            ],
        )?;
        Ok(())
    }

    fn end_series(&self, series: &SeriesRow, last_day: Date) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE series SET until_on = ?, version = version + 1
             WHERE series_id = ? AND version = ?",
            &[
                text(last_day),
                series.id.as_str().into(),
                i64::from(series.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn series_to_make(&self, day: Date, most: u32) -> Result<Vec<SeriesRow>, DbFault> {
        self.0.rows(
            "SELECT series_id, service_id, studio_id, room_id, instructor_id, weekdays, every_weeks,
               local_time, minutes, capacity, online_capacity, from_on, until_on, made_until_on,
               version
             FROM series
             WHERE made_until_on < ?1 AND (until_on IS NULL OR until_on > made_until_on)
             ORDER BY made_until_on, series_id LIMIT ?2",
            &[text(day), i64::from(most).into()],
            series,
        )
    }

    fn set_made_until(&self, series: &Id<Series>, day: Date) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE series SET made_until_on = ? WHERE series_id = ?",
            &[text(day), series.as_str().into()],
        )?;
        Ok(())
    }

    fn session(&self, id: &Id<Session>) -> Result<Option<SessionRow>, DbFault> {
        let found = self.0.rows(
            concat!("SELECT ", session_columns!(), " WHERE s.session_id = ?"),
            &[id.as_str().into()],
            session,
        )?;
        Ok(first(found))
    }

    fn sessions(
        &self,
        studio: &Id<Studio>,
        from: Date,
        to: Date,
    ) -> Result<Vec<SessionRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                session_columns!(),
                "
             WHERE s.studio_id = ? AND s.local_on BETWEEN ? AND ?
             ORDER BY s.local_on, s.starts_at, s.session_id"
            ),
            &[studio.as_str().into(), text(from), text(to)],
            session,
        )
    }

    fn sessions_of(&self, series: &Id<Series>, from: Date) -> Result<Vec<SessionRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                session_columns!(),
                "
             WHERE s.series_id = ? AND s.series_on >= ?
             ORDER BY s.series_on"
            ),
            &[series.as_str().into(), text(from)],
            session,
        )
    }

    fn sessions_of_course(&self, run: &Id<CourseRun>) -> Result<Vec<SessionRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                session_columns!(),
                " WHERE s.course_run_id = ? ORDER BY s.starts_at, s.session_id"
            ),
            &[run.as_str().into()],
            session,
        )
    }

    fn add_session(&self, new: &SessionRow) -> Result<(), DbFault> {
        let in_series = new.in_series.as_ref();
        let standing = new.private.as_ref();
        let standing = standing.and_then(|private| private.standing.as_ref());
        self.0.run(
            "INSERT INTO sessions (session_id, service_id, studio_id, series_id, series_on,
               room_id, starts_at, ends_at, local_on, local_time, capacity, online_capacity,
               state, changed_fields, appointment_option_id, place, version, standing_id,
               standing_on, client_place_id, course_run_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15,
               coalesce((SELECT place FROM appointment_options WHERE appointment_option_id = ?15),
                 'studio'), ?16, ?17, ?18, ?19, ?20)",
            &[
                new.id.as_str().into(),
                new.service.as_str().into(),
                new.studio.as_str().into(),
                in_series.map(|place| place.series.as_str()).into(),
                in_series.map_or(SqlValue::Null, |place| text(place.day)),
                id_of(new.staging.room.as_ref()),
                at(new.slot.starts_at),
                at(new.slot.ends_at),
                text(new.slot.day),
                clock(&new.slot),
                i64::from(new.staging.capacity).into(),
                i64::from(new.staging.online_capacity).into(),
                word(&new.state)?,
                i64::from(new.changed.bits()).into(),
                id_of(new.private.as_ref().map(|private| &private.option)),
                i64::from(new.version).into(),
                id_of(standing.map(|standing| &standing.id)),
                standing.map_or(SqlValue::Null, |standing| text(standing.day)),
                id_of(
                    new.private
                        .as_ref()
                        .and_then(|private| private.home.as_ref()),
                ),
                id_of(new.course.as_ref()),
            ],
        )?;
        self.hold(new)
    }

    fn change_session(&self, row: &SessionRow) -> Result<Saved, DbFault> {
        let in_series = row.in_series.as_ref();
        let changed = self.0.run(
            "UPDATE sessions SET series_id = ?, series_on = ?, room_id = ?, starts_at = ?,
               ends_at = ?, local_on = ?, local_time = ?, capacity = ?, online_capacity = ?,
               state = ?, changed_fields = ?, cancelled_reason = ?, version = version + 1
             WHERE session_id = ? AND version = ?",
            &[
                in_series.map(|place| place.series.as_str()).into(),
                in_series.map_or(SqlValue::Null, |place| text(place.day)),
                id_of(row.staging.room.as_ref()),
                at(row.slot.starts_at),
                at(row.slot.ends_at),
                text(row.slot.day),
                clock(&row.slot),
                i64::from(row.staging.capacity).into(),
                i64::from(row.staging.online_capacity).into(),
                word(&row.state)?,
                i64::from(row.changed.bits()).into(),
                row.cancelled_reason.as_deref().into(),
                row.id.as_str().into(),
                i64::from(row.version).into(),
            ],
        )?;
        if changed > 0 {
            self.hold(row)?;
        }
        Ok(saved(changed))
    }

    fn release(&self, session: &Id<Session>) -> Result<(), DbFault> {
        self.let_go(session)
    }

    fn remove_session(&self, session: &Id<Session>) -> Result<(), DbFault> {
        self.let_go(session)?;
        for sql in [
            "DELETE FROM substitution_noes WHERE substitution_id IN
               (SELECT substitution_id FROM substitution_requests WHERE session_id = ?)",
            "DELETE FROM substitution_requests WHERE session_id = ?",
            "DELETE FROM sessions WHERE session_id = ?",
        ] {
            self.0.run(sql, &[session.as_str().into()])?;
        }
        Ok(())
    }

    fn finish(&self, now: Timestamp, most: u32) -> Result<u64, DbFault> {
        self.0.run(
            "UPDATE sessions SET state = 'finished', version = version + 1
             WHERE session_id IN (SELECT session_id FROM sessions
               WHERE state = 'open' AND ends_at <= ? ORDER BY ends_at LIMIT ?)",
            &[at(now), i64::from(most).into()],
        )
    }

    fn holder(
        &self,
        resource: Resource<'_>,
        needed: Interval,
        own: &Id<Session>,
        now: Timestamp,
    ) -> Result<Option<String>, DbFault> {
        let (kind, id) = named(resource);
        // A calendar elsewhere only warns, so it is left out.
        let found = self.0.rows(
            "SELECT holder_id FROM allocations
             WHERE resource_kind = ? AND resource_id = ? AND ends_at > ? AND starts_at < ?
               AND holder_id <> ? AND holder_kind <> 'outside_calendar'
               AND (hold_expires_at IS NULL OR hold_expires_at > ?)
             ORDER BY starts_at LIMIT 1",
            &[
                kind.into(),
                id.into(),
                at(needed.start),
                at(needed.end),
                own.as_str().into(),
                at(now),
            ],
            |row| row.text("holder_id"),
        )?;
        Ok(first(found))
    }

    fn is_used(&self, by: UsedBy<'_>, now: Timestamp) -> Result<bool, DbFault> {
        let (sql, id) = match by {
            UsedBy::Service(id) => (
                "SELECT 1 AS n FROM sessions WHERE service_id = ?1 AND ends_at > ?2
                   AND state IN ('draft', 'open')
                 UNION ALL SELECT 1 FROM series WHERE service_id = ?1
                   AND (until_on IS NULL OR until_on > max(made_until_on, from_on))
                 UNION ALL SELECT 1 FROM standing_appointments JOIN appointment_options
                   USING (appointment_option_id) WHERE service_id = ?1
                   AND (until_on IS NULL OR
                     (until_on > made_until_on AND until_on >= from_on)) LIMIT 1",
                id.as_str(),
            ),
            UsedBy::Studio(id) => (
                "SELECT 1 AS n FROM sessions WHERE studio_id = ?1 AND ends_at > ?2
                   AND state IN ('draft', 'open')
                 UNION ALL SELECT 1 FROM series WHERE studio_id = ?1
                   AND (until_on IS NULL OR until_on > max(made_until_on, from_on))
                 UNION ALL SELECT 1 FROM standing_appointments WHERE studio_id = ?1
                   AND (until_on IS NULL OR
                     (until_on > made_until_on AND until_on >= from_on)) LIMIT 1",
                id.as_str(),
            ),
            UsedBy::Room(id) => (
                "SELECT 1 AS n FROM allocations
                   WHERE resource_kind = 'room' AND resource_id = ?1 AND ends_at > ?2
                     AND (hold_expires_at IS NULL OR hold_expires_at > ?2)
                 UNION ALL SELECT 1 FROM series WHERE room_id = ?1
                   AND (until_on IS NULL OR until_on > max(made_until_on, from_on))
                 UNION ALL SELECT 1 FROM standing_appointments WHERE room_id = ?1
                   AND (until_on IS NULL OR
                     (until_on > made_until_on AND until_on >= from_on)) LIMIT 1",
                id.as_str(),
            ),
            UsedBy::Person(id) => (
                "SELECT 1 AS n FROM allocations
                   WHERE resource_kind = 'person' AND resource_id = ?1 AND ends_at > ?2
                     AND (hold_expires_at IS NULL OR hold_expires_at > ?2)
                 UNION ALL SELECT 1 FROM series WHERE instructor_id = ?1
                   AND (until_on IS NULL OR until_on > max(made_until_on, from_on))
                 UNION ALL SELECT 1 FROM standing_appointments WHERE instructor_id = ?1
                   AND (until_on IS NULL OR
                     (until_on > made_until_on AND until_on >= from_on)) LIMIT 1",
                id.as_str(),
            ),
        };
        let found = self
            .0
            .rows(sql, &[id.into(), at(now)], |row| row.int("n"))?;
        Ok(!found.is_empty())
    }

    fn staff_of(&self, studio: &Id<Studio>) -> Result<Vec<StaffName>, DbFault> {
        self.0.rows(
            "SELECT DISTINCT person_id, given_name, family_name
             FROM role_grants JOIN people USING (person_id)
             WHERE revoked_at IS NULL AND state = 'active' AND (studio_id IS NULL OR studio_id = ?)
             ORDER BY family_name COLLATE NOCASE, given_name COLLATE NOCASE, person_id",
            &[studio.as_str().into()],
            |row| {
                let name = PersonName {
                    given: row.text("given_name")?,
                    family: row.text("family_name")?,
                };
                Ok(StaffName {
                    person: parsed(row, "person_id")?,
                    name,
                })
            },
        )
    }

    fn profiles(&self) -> Result<Vec<Profile>, DbFault> {
        self.0.rows(
            "SELECT person_id, slug, copy_json, position,
               published AND state = 'active' AS published
             FROM staff_profiles JOIN people USING (person_id)
             ORDER BY position, slug",
            &[],
            |row| {
                Ok(Profile {
                    person: parsed(row, "person_id")?,
                    slug: parsed(row, "slug")?,
                    copy: json(row, "copy_json")?,
                    position: number(row, "position")?,
                    published: row.int("published")? == 1,
                })
            },
        )
    }

    fn set_profile(&self, profile: &Profile) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO staff_profiles (person_id, slug, copy_json, position, published)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT (person_id) DO UPDATE SET copy_json = excluded.copy_json,
               position = excluded.position, published = excluded.published",
            &[
                profile.person.as_str().into(),
                profile.slug.as_str().into(),
                as_json(&profile.copy)?,
                i64::from(profile.position).into(),
                i64::from(profile.published).into(),
            ],
        )?;
        Ok(())
    }
}
