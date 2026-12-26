//! What can be booked privately, and when people are there for it.

use std::collections::BTreeMap;
use std::num::NonZeroU16;

use jiff::Timestamp;
use jiff::civil::{Date, Time};
use openmind_contract::appointments::OptionStaff;
use openmind_core::appointment::hours::{Hours, OpenLine, OpenOn, OpenTimes, Opening};
use openmind_core::appointment::{Around, DayRange, Deposit, DepositKept, Known, TimeRules};
use openmind_core::busy::Interval;
use openmind_core::id::{AppointmentOption, Id, Person, Session, Studio};
use openmind_core::schedule::Day;
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::appointments::{AppointmentRepo, OptionRow};
use openmind_ports::repos::schedule::Resource;

use super::SqlRepos;
use super::schedule::named;
use crate::columns::{
    as_json, at, cents, chosen, first, json, maybe_parsed, number, parsed, time, word,
};

fn option(row: &dyn Row) -> Result<OptionRow, DbFault> {
    Ok(OptionRow {
        id: parsed(row, "appointment_option_id")?,
        service: parsed(row, "service_id")?,
        product: parsed(row, "product_id")?,
        copy: json(row, "copy_json")?,
        minutes: number(row, "minutes")?,
        people_max: number(row, "people_max")?,
        held_at: chosen(row, "place")?,
        around: Around {
            before: number(row, "before_minutes")?,
            after: number(row, "after_minutes")?,
        },
        way: chosen(row, "way")?,
        paid: chosen(row, "pay")?,
        pay_days: row
            .maybe_int("pay_days")?
            .and_then(|days| u16::try_from(days).ok())
            .and_then(NonZeroU16::new),
        deposit: deposit(row)?,
        uses: NonZeroU16::new(number(row, "uses")?).ok_or(DbFault::Corrupt { column: "uses" })?,
        position: number(row, "position")?,
        rooms: Vec::new(),
        staff: Vec::new(),
    })
}

fn deposit(row: &dyn Row) -> Result<Option<Deposit>, DbFault> {
    if row.maybe_int("deposit_cents")?.is_none() {
        return Ok(None);
    }
    Ok(Some(Deposit {
        amount: cents(row, "deposit_cents")?,
        kept: chosen(row, "deposit_kept")?,
    }))
}

fn kept(row: &OptionRow) -> Result<SqlValue, DbFault> {
    let kept = row.deposit.map(|deposit| deposit.kept);
    word(&kept.unwrap_or(DepositKept::Never))
}

fn clock(time: Time) -> SqlValue {
    SqlValue::Text(time.strftime("%H:%M").to_string())
}

fn open_line(row: &dyn Row) -> Result<OpenLine, DbFault> {
    let weekday = row.maybe_int("weekday")?;
    let weekday = weekday.and_then(|day| Day::ALL.get(usize::try_from(day).ok()?).copied());
    let only = maybe_parsed(row, "on_day")?;
    let on = weekday.map(OpenOn::Every).or(only.map(OpenOn::Only));
    let hours = Hours::new(parsed(row, "from_time")?, parsed(row, "until_time")?);
    Ok(OpenLine {
        on: on.ok_or(DbFault::Corrupt { column: "weekday" })?,
        hours: hours.map_err(|_| DbFault::Corrupt {
            column: "until_time",
        })?,
        opening: if row.int("open")? == 1 {
            Opening::Open
        } else {
            Opening::Closed
        },
    })
}

impl<S: Sql> SqlRepos<'_, S> {
    fn with_people_and_rooms(&self, mut row: OptionRow) -> Result<OptionRow, DbFault> {
        row.rooms = self.0.rows(
            "SELECT room_id FROM appointment_rooms WHERE appointment_option_id = ?",
            &[row.id.as_str().into()],
            |row| parsed(row, "room_id"),
        )?;
        row.staff = self.0.rows(
            "SELECT person_id, own_product_id FROM appointment_staff
             WHERE appointment_option_id = ?",
            &[row.id.as_str().into()],
            |row| {
                Ok(OptionStaff {
                    person_id: parsed(row, "person_id")?,
                    own_product_id: maybe_parsed(row, "own_product_id")?,
                })
            },
        )?;
        Ok(row)
    }

    fn set_the_rest(&self, row: &OptionRow) -> Result<(), DbFault> {
        let id = row.id.as_str();
        for sql in [
            "DELETE FROM appointment_rooms WHERE appointment_option_id = ?",
            "DELETE FROM appointment_staff WHERE appointment_option_id = ?",
            "DELETE FROM appointment_bills WHERE appointment_option_id = ?",
        ] {
            self.0.run(sql, &[id.into()])?;
        }
        if let Some(days) = row.pay_days {
            self.0.run(
                "INSERT INTO appointment_bills (appointment_option_id, pay_days) VALUES (?, ?)",
                &[id.into(), i64::from(days.get()).into()],
            )?;
        }
        for room in &row.rooms {
            self.0.run(
                "INSERT INTO appointment_rooms (appointment_option_id, room_id) VALUES (?, ?)",
                &[id.into(), room.as_str().into()],
            )?;
        }
        for one in &row.staff {
            self.0.run(
                "INSERT INTO appointment_staff (appointment_option_id, person_id, own_product_id)
                 VALUES (?, ?, ?)",
                &[
                    id.into(),
                    one.person_id.as_str().into(),
                    one.own_product_id.as_ref().map(Id::as_str).into(),
                ],
            )?;
        }
        Ok(())
    }
}

impl<S: Sql> AppointmentRepo for SqlRepos<'_, S> {
    fn options(&self) -> Result<Vec<OptionRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT appointment_option_id, service_id, product_id, copy_json, minutes, people_max,
               place, before_minutes, after_minutes, way, pay,
               deposit_cents, deposit_kept, uses, position,
               (SELECT pay_days FROM appointment_bills AS b
                WHERE b.appointment_option_id = o.appointment_option_id) AS pay_days
             FROM appointment_options AS o WHERE archived_at IS NULL
             ORDER BY position, appointment_option_id",
            &[],
            option,
        )?;
        let rows = rows.into_iter();
        rows.map(|row| self.with_people_and_rooms(row)).collect()
    }

    fn option(&self, id: &Id<AppointmentOption>) -> Result<Option<OptionRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT appointment_option_id, service_id, product_id, copy_json, minutes, people_max,
               place, before_minutes, after_minutes, way, pay,
               deposit_cents, deposit_kept, uses, position,
               (SELECT pay_days FROM appointment_bills AS b
                WHERE b.appointment_option_id = o.appointment_option_id) AS pay_days
             FROM appointment_options AS o WHERE appointment_option_id = ?",
            &[id.as_str().into()],
            option,
        )?;
        let row = first(rows);
        row.map(|row| self.with_people_and_rooms(row)).transpose()
    }

    fn add_option(&self, new: &OptionRow) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO appointment_options (appointment_option_id, service_id, product_id,
               copy_json, minutes, people_max, place, before_minutes, after_minutes, way, pay,
               deposit_cents, deposit_kept, uses, position)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            &[
                new.id.as_str().into(),
                new.service.as_str().into(),
                new.product.as_str().into(),
                as_json(&new.copy)?,
                i64::from(new.minutes).into(),
                i64::from(new.people_max).into(),
                word(&new.held_at)?,
                i64::from(new.around.before).into(),
                i64::from(new.around.after).into(),
                word(&new.way)?,
                word(&new.paid)?,
                new.deposit.map(|deposit| deposit.amount.get()).into(),
                kept(new)?,
                i64::from(new.uses.get()).into(),
                i64::from(new.position).into(),
            ],
        )?;
        self.set_the_rest(new)
    }

    fn change_option(&self, row: &OptionRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE appointment_options SET service_id = ?, product_id = ?, copy_json = ?,
               minutes = ?, people_max = ?, place = ?, before_minutes = ?, after_minutes = ?,
               way = ?, pay = ?, deposit_cents = ?, deposit_kept = ?, uses = ?, position = ?
             WHERE appointment_option_id = ?",
            &[
                row.service.as_str().into(),
                row.product.as_str().into(),
                as_json(&row.copy)?,
                i64::from(row.minutes).into(),
                i64::from(row.people_max).into(),
                word(&row.held_at)?,
                i64::from(row.around.before).into(),
                i64::from(row.around.after).into(),
                word(&row.way)?,
                word(&row.paid)?,
                row.deposit.map(|deposit| deposit.amount.get()).into(),
                kept(row)?,
                i64::from(row.uses.get()).into(),
                i64::from(row.position).into(),
                row.id.as_str().into(),
            ],
        )?;
        self.set_the_rest(row)
    }

    fn archive_option(&self, id: &Id<AppointmentOption>, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE appointment_options SET archived_at = ? WHERE appointment_option_id = ?",
            &[at(now), id.as_str().into()],
        )?;
        Ok(())
    }

    fn hours(&self, person: &Id<Person>, studio: &Id<Studio>) -> Result<OpenTimes, DbFault> {
        let lines = self.0.rows(
            "SELECT weekday, on_day, from_time, until_time, open FROM availability
             WHERE resource_kind = 'person' AND resource_id = ? AND studio_id = ?
             ORDER BY on_day, weekday, from_time",
            &[person.as_str().into(), studio.as_str().into()],
            open_line,
        )?;
        Ok(OpenTimes(lines))
    }

    fn set_hours(
        &self,
        person: &Id<Person>,
        studio: &Id<Studio>,
        hours: &OpenTimes,
    ) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM availability
             WHERE resource_kind = 'person' AND resource_id = ? AND studio_id = ?",
            &[person.as_str().into(), studio.as_str().into()],
        )?;
        for (number, line) in (0_i64..).zip(&hours.0) {
            let (weekday, only) = match line.on {
                OpenOn::Every(weekday) => (Some(weekday), None),
                OpenOn::Only(day) => (None, Some(day.to_string())),
            };
            let weekday = weekday.and_then(|day| Day::ALL.iter().position(|one| *one == day));
            let weekday = weekday.and_then(|place| i64::try_from(place).ok());
            self.0.run(
                "INSERT INTO availability (availability_id, resource_kind, resource_id, studio_id,
                   weekday, on_day, from_time, until_time, open)
                 VALUES (?1 || '/' || ?2 || '/' || ?3, 'person', ?1, ?2, ?4, ?5, ?6, ?7, ?8)",
                &[
                    person.as_str().into(),
                    studio.as_str().into(),
                    number.into(),
                    weekday.map_or(SqlValue::Null, SqlValue::from),
                    only.as_deref().into(),
                    clock(line.hours.from()),
                    clock(line.hours.until()),
                    i64::from(line.opening == Opening::Open).into(),
                ],
            )?;
        }
        Ok(())
    }

    fn time_rules(&self, person: &Id<Person>) -> Result<Option<TimeRules>, DbFault> {
        let found = self.0.rows(
            "SELECT notice_minutes, days_ahead, start_every_minutes, most_a_day, gap_minutes,
               new_clients
             FROM booking_rules WHERE person_id = ?",
            &[person.as_str().into()],
            |row| {
                let most = row.maybe_int("most_a_day")?.map(u16::try_from).transpose();
                Ok(TimeRules {
                    notice_minutes: number(row, "notice_minutes")?,
                    days_ahead: number(row, "days_ahead")?,
                    start_every_minutes: number(row, "start_every_minutes")?,
                    most_a_day: most.map_err(|_| DbFault::Corrupt {
                        column: "most_a_day",
                    })?,
                    gap_minutes: number(row, "gap_minutes")?,
                    new_clients: chosen(row, "new_clients")?,
                })
            },
        )?;
        Ok(first(found))
    }

    fn set_time_rules(&self, person: &Id<Person>, rules: &TimeRules) -> Result<(), DbFault> {
        let most = rules.most_a_day.map(i64::from);
        self.0.run(
            "INSERT OR REPLACE INTO booking_rules (person_id, notice_minutes, days_ahead,
               start_every_minutes, most_a_day, gap_minutes, new_clients)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                person.as_str().into(),
                i64::from(rules.notice_minutes).into(),
                i64::from(rules.days_ahead).into(),
                i64::from(rules.start_every_minutes).into(),
                most.map_or(SqlValue::Null, SqlValue::from),
                i64::from(rules.gap_minutes).into(),
                word(&rules.new_clients)?,
            ],
        )?;
        Ok(())
    }

    fn taken(
        &self,
        resource: Resource<'_>,
        within: Interval,
        own: Option<&Id<Session>>,
        now: Timestamp,
    ) -> Result<Vec<Interval>, DbFault> {
        let (kind, id) = named(resource);
        self.0.rows(
            "SELECT starts_at, ends_at FROM allocations
             WHERE resource_kind = ? AND resource_id = ? AND ends_at > ? AND starts_at < ?
               AND holder_id <> ? AND (hold_expires_at IS NULL OR hold_expires_at > ?)",
            &[
                kind.into(),
                id.into(),
                at(within.start),
                at(within.end),
                own.map_or("", Id::as_str).into(),
                at(now),
            ],
            |row| {
                Ok(Interval {
                    start: time(row, "starts_at")?,
                    end: time(row, "ends_at")?,
                })
            },
        )
    }

    fn given(
        &self,
        person: &Id<Person>,
        days: DayRange,
        own: Option<&Id<Session>>,
    ) -> Result<BTreeMap<Date, u16>, DbFault> {
        let rows = self.0.rows(
            "SELECT s.local_on, count(*) AS n
             FROM session_staff AS t JOIN sessions AS s USING (session_id)
             WHERE t.person_id = ? AND t.duty = 'lead' AND s.appointment_option_id IS NOT NULL
               AND s.state IN ('open', 'finished') AND s.local_on BETWEEN ? AND ?
               AND s.session_id <> ?
             GROUP BY s.local_on",
            &[
                person.as_str().into(),
                SqlValue::Text(days.from.to_string()),
                SqlValue::Text(days.to.to_string()),
                own.map_or("", Id::as_str).into(),
            ],
            |row| Ok((parsed(row, "local_on")?, number(row, "n")?)),
        )?;
        Ok(rows.into_iter().collect())
    }

    fn knows(
        &self,
        person: &Id<Person>,
        client: &Id<Person>,
        now: Timestamp,
    ) -> Result<Known, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM bookings AS b
             JOIN sessions AS s USING (session_id)
             JOIN session_staff AS t USING (session_id)
             WHERE b.person_id = ? AND b.state IN ('booked', 'attended') AND s.ends_at <= ?
               AND s.state <> 'cancelled' AND t.person_id = ? LIMIT 1",
            &[client.as_str().into(), at(now), person.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(if found.is_empty() {
            Known::New
        } else {
            Known::Before
        })
    }
}
