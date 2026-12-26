//! Private sessions that come again every week.

use jiff::Timestamp;
use jiff::civil::Date;
use openmind_core::appointment::Around;
use openmind_core::id::{AppointmentOption, Id, Person, Room, StandingTime, Studio};
use openmind_core::schedule::{Day, Days, Rule};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::Saved;
use openmind_ports::repos::bookings::BookingRow;
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::schedule::{Resource, SessionRow};
use openmind_ports::repos::standing::{PaidUpTo, StandingRepo, StandingRow};

use super::SqlRepos;
use super::bookings::{booking, booking_columns};
use super::schedule::{session, session_columns, text};
use crate::columns::{at, first, maybe_parsed, number, parsed, saved};

/// `t` is the standing time, `o` its option.
macro_rules! standing_times {
    ($rest:literal) => {
        concat!(
            "SELECT t.*, o.minutes,
               o.before_minutes + coalesce(h.travel_minutes, 0) AS before_minutes,
               o.after_minutes + coalesce(h.travel_minutes, 0) AS after_minutes
             FROM standing_appointments AS t JOIN appointment_options AS o
               USING (appointment_option_id)
             LEFT JOIN client_places AS h ON h.client_place_id = t.client_place_id ",
            $rest
        )
    };
}

macro_rules! with_names {
    ($rest:literal) => {
        concat!(
            "SELECT t.*, o.minutes,
               o.before_minutes + coalesce(h.travel_minutes, 0) AS before_minutes,
               o.after_minutes + coalesce(h.travel_minutes, 0) AS after_minutes, p.given_name, p.family_name
             FROM standing_appointments AS t JOIN appointment_options AS o
               USING (appointment_option_id)
             LEFT JOIN client_places AS h ON h.client_place_id = t.client_place_id
             JOIN people AS p ON p.person_id = t.person_id ",
            $rest
        )
    };
}

fn standing(row: &dyn Row) -> Result<StandingRow, DbFault> {
    let corrupt = DbFault::Corrupt { column: "weekday" };
    let place: usize = number(row, "weekday")?;
    let weekday = Day::ALL.get(place).copied().ok_or(corrupt)?;
    Ok(StandingRow {
        id: parsed(row, "standing_id")?,
        option: parsed(row, "appointment_option_id")?,
        person: parsed(row, "person_id")?,
        instructor: parsed(row, "instructor_id")?,
        studio: parsed(row, "studio_id")?,
        room: maybe_parsed(row, "room_id")?,
        home: maybe_parsed(row, "client_place_id")?,
        weekday,
        rule: Rule {
            days: Days::of(&[weekday]).map_err(|_| DbFault::Corrupt { column: "weekday" })?,
            every_weeks: number(row, "every_weeks")?,
            time: parsed(row, "local_time")?,
            from_on: parsed(row, "from_on")?,
            until_on: maybe_parsed(row, "until_on")?,
        },
        minutes: number(row, "minutes")?,
        around: Around {
            before: number(row, "before_minutes")?,
            after: number(row, "after_minutes")?,
        },
        made_until: parsed(row, "made_until_on")?,
        version: number(row, "version")?,
    })
}

fn named(row: &dyn Row) -> Result<(StandingRow, PersonName), DbFault> {
    let name = PersonName {
        given: row.text("given_name")?,
        family: row.text("family_name")?,
    };
    Ok((standing(row)?, name))
}

impl<S: Sql> StandingRepo for SqlRepos<'_, S> {
    fn standing(&self, id: &Id<StandingTime>) -> Result<Option<StandingRow>, DbFault> {
        let rows = self.0.rows(
            standing_times!("WHERE t.standing_id = ?"),
            &[id.as_str().into()],
            standing,
        )?;
        Ok(first(rows))
    }

    fn standing_in(
        &self,
        studio: &Id<Studio>,
        day: Date,
    ) -> Result<Vec<(StandingRow, PersonName)>, DbFault> {
        self.0.rows(
            with_names!(
                "WHERE t.studio_id = ? AND (t.until_on IS NULL OR
                   (t.until_on > ? AND t.until_on >= t.from_on))
                 ORDER BY t.weekday, t.local_time, t.standing_id"
            ),
            &[studio.as_str().into(), text(day)],
            named,
        )
    }

    fn standing_of(
        &self,
        person: &Id<Person>,
        day: Date,
    ) -> Result<Vec<(StandingRow, PersonName)>, DbFault> {
        self.0.rows(
            with_names!(
                "WHERE t.person_id = ? AND (t.until_on IS NULL OR
                   (t.until_on > ? AND t.until_on >= t.from_on))
                 ORDER BY t.weekday, t.local_time, t.standing_id"
            ),
            &[person.as_str().into(), text(day)],
            named,
        )
    }

    fn add_standing(&self, new: &StandingRow) -> Result<(), DbFault> {
        let weekday = Day::ALL.iter().position(|day| *day == new.weekday);
        let weekday = weekday.and_then(|place| i64::try_from(place).ok());
        self.0.run(
            "INSERT INTO standing_appointments (standing_id, appointment_option_id, person_id,
               instructor_id, studio_id, room_id, weekday, every_weeks, local_time, from_on,
               until_on, made_until_on, version, client_place_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.option.as_str().into(),
                new.person.as_str().into(),
                new.instructor.as_str().into(),
                new.studio.as_str().into(),
                new.room.as_ref().map(Id::as_str).into(),
                weekday.map_or(SqlValue::Null, SqlValue::from),
                i64::from(new.rule.every_weeks).into(),
                SqlValue::Text(new.rule.time.strftime("%H:%M").to_string()),
                text(new.rule.from_on),
                new.rule.until_on.map_or(SqlValue::Null, text),
                text(new.made_until),
                i64::from(new.version).into(),
                new.home.as_ref().map(Id::as_str).into(),
            ],
        )?;
        Ok(())
    }

    fn end_standing(&self, row: &StandingRow, last_day: Date) -> Result<Saved, DbFault> {
        let changed = self.0.run(
            "UPDATE standing_appointments SET until_on = ?, version = version + 1
             WHERE standing_id = ? AND version = ?",
            &[
                text(last_day),
                row.id.as_str().into(),
                i64::from(row.version).into(),
            ],
        )?;
        Ok(saved(changed))
    }

    fn standing_to_make(&self, day: Date, most: u32) -> Result<Vec<StandingRow>, DbFault> {
        self.0.rows(
            standing_times!(
                "WHERE t.made_until_on < ?1
                   AND (t.until_on IS NULL OR t.until_on > t.made_until_on)
                 ORDER BY t.made_until_on, t.standing_id LIMIT ?2"
            ),
            &[text(day), i64::from(most).into()],
            standing,
        )
    }

    fn standing_with(
        &self,
        resource: Resource<'_>,
        day: Date,
    ) -> Result<Vec<StandingRow>, DbFault> {
        let (room, person) = match resource {
            Resource::Room(room) => (Some(room.as_str()), None),
            Resource::Person(person) => (None, Some(person.as_str())),
        };
        self.0.rows(
            standing_times!(
                "WHERE (t.room_id = ?1 OR t.instructor_id = ?2) AND t.made_until_on < ?3
                   AND (t.until_on IS NULL OR t.until_on > t.made_until_on)"
            ),
            &[room.into(), person.into(), text(day)],
            standing,
        )
    }

    fn set_standing_made(&self, id: &Id<StandingTime>, day: Date) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE standing_appointments SET made_until_on = ? WHERE standing_id = ?",
            &[text(day), id.as_str().into()],
        )?;
        Ok(())
    }

    fn standing_of_option(
        &self,
        option: &Id<AppointmentOption>,
    ) -> Result<Vec<StandingRow>, DbFault> {
        self.0.rows(
            standing_times!(
                "WHERE t.appointment_option_id = ? AND (t.until_on IS NULL OR
                   (t.until_on > t.made_until_on AND t.until_on >= t.from_on))
                 ORDER BY t.standing_id"
            ),
            &[option.as_str().into()],
            standing,
        )
    }

    fn set_standing_room(
        &self,
        id: &Id<StandingTime>,
        room: Option<&Id<Room>>,
    ) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE standing_appointments SET room_id = ? WHERE standing_id = ?",
            &[room.map(Id::as_str).into(), id.as_str().into()],
        )?;
        Ok(())
    }

    fn standing_sessions(
        &self,
        id: &Id<StandingTime>,
        from: Date,
    ) -> Result<Vec<SessionRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                session_columns!(),
                " WHERE s.standing_id = ? AND s.standing_on >= ? ORDER BY s.standing_on"
            ),
            &[id.as_str().into(), text(from)],
            session,
        )
    }

    fn standing_unpaid(
        &self,
        from: Timestamp,
        until: Timestamp,
        after: Option<&PaidUpTo>,
        most: u32,
    ) -> Result<Vec<BookingRow>, DbFault> {
        self.0.rows(
            concat!(
                "SELECT ",
                booking_columns!(),
                " FROM sessions AS s JOIN bookings AS b USING (session_id)
                  WHERE s.standing_id IS NOT NULL AND s.state IN ('open', 'finished')
                    AND s.starts_at BETWEEN ?1 AND ?2
                    AND (s.starts_at, b.booking_id) > (?3, ?4) AND b.state IN ('booked', 'attended')
                    AND coalesce((SELECT sum(uses) FROM entitlement_uses AS u
                      WHERE u.booking_id = b.booking_id), 0) <= 0
                    AND NOT EXISTS (SELECT 1 FROM booking_orders AS o
                      WHERE o.booking_id = b.booking_id)
                  ORDER BY s.starts_at, b.booking_id LIMIT ?5"
            ),
            &[
                at(from),
                at(until),
                after.map_or(at(from), |after| at(after.starts_at)),
                after.map_or("", |after| after.booking.as_str()).into(),
                i64::from(most).into(),
            ],
            booking,
        )
    }
}
