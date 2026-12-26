//! Requests for private sessions, and the times that are kept for them.

use jiff::Timestamp;
use openmind_core::busy::Interval;
use openmind_core::id::{AppointmentOption, AppointmentRequest, Id, Person, Studio};
use openmind_ports::database::{DbFault, Row, Sql, SqlValue};
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::requests::{Offer, RequestRepo, RequestRow};
use openmind_ports::repos::schedule::Resource;

use super::SqlRepos;
use super::schedule::named;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, number, parsed, time,
    word,
};

fn request(row: &dyn Row) -> Result<RequestRow, DbFault> {
    let room = maybe_parsed(row, "offered_room_id")?;
    let offered_at = maybe_time(row, "offered_at")?;
    let instructor = maybe_parsed(row, "offered_instructor_id")?;
    let minutes = row.maybe_int("offered_minutes")?.map(u32::try_from);
    let minutes = minutes.transpose().map_err(|_| DbFault::Corrupt {
        column: "offered_minutes",
    })?;
    let offer = offered_at.zip(instructor).zip(minutes);
    Ok(RequestRow {
        id: parsed(row, "request_id")?,
        option: parsed(row, "appointment_option_id")?,
        person: parsed(row, "person_id")?,
        studio: parsed(row, "studio_id")?,
        instructor: maybe_parsed(row, "instructor_id")?,
        home: maybe_parsed(row, "client_place_id")?,
        times: json(row, "times_json")?,
        message: row.text("message")?,
        state: chosen(row, "state")?,
        offer: offer.map(|((starts_at, instructor), minutes)| Offer {
            starts_at,
            minutes,
            instructor,
            room,
        }),
        note: row.text("note")?,
        session: maybe_parsed(row, "session_id")?,
        created_at: time(row, "created_at")?,
        expires_at: time(row, "expires_at")?,
        version: number(row, "version")?,
    })
}

impl<S: Sql> RequestRepo for SqlRepos<'_, S> {
    fn request(&self, id: &Id<AppointmentRequest>) -> Result<Option<RequestRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT * FROM appointment_requests WHERE request_id = ?",
            &[id.as_str().into()],
            request,
        )?;
        Ok(first(rows))
    }

    fn requests_of(&self, person: &Id<Person>, most: u32) -> Result<Vec<RequestRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM appointment_requests WHERE person_id = ?
             ORDER BY created_at DESC, request_id DESC LIMIT ?",
            &[person.as_str().into(), i64::from(most).into()],
            request,
        )
    }

    fn open_request(
        &self,
        person: &Id<Person>,
        option: &Id<AppointmentOption>,
        studio: &Id<Studio>,
    ) -> Result<Option<RequestRow>, DbFault> {
        let rows = self.0.rows(
            "SELECT * FROM appointment_requests
             WHERE person_id = ? AND appointment_option_id = ? AND studio_id = ?
               AND state IN ('new', 'offered')",
            &[
                person.as_str().into(),
                option.as_str().into(),
                studio.as_str().into(),
            ],
            request,
        )?;
        Ok(first(rows))
    }

    fn asked_since(&self, person: &Id<Person>, since: Timestamp) -> Result<u32, DbFault> {
        let rows = self.0.rows(
            "SELECT count(*) AS n FROM appointment_requests WHERE person_id = ? AND created_at > ?",
            &[person.as_str().into(), at(since)],
            |row| number(row, "n"),
        )?;
        Ok(first(rows).unwrap_or(0))
    }

    fn unsettled(
        &self,
        studio: &Id<Studio>,
        since: Timestamp,
    ) -> Result<Vec<(RequestRow, PersonName)>, DbFault> {
        self.0.rows(
            "SELECT r.*, p.given_name, p.family_name
             FROM appointment_requests AS r JOIN people AS p USING (person_id)
             WHERE r.studio_id = ? AND r.state IN ('new', 'offered') AND r.created_at > ?
             ORDER BY r.created_at, r.request_id",
            &[studio.as_str().into(), at(since)],
            |row| {
                let name = PersonName {
                    given: row.text("given_name")?,
                    family: row.text("family_name")?,
                };
                Ok((request(row)?, name))
            },
        )
    }

    fn keep(&self, row: &RequestRow) -> Result<(), DbFault> {
        let offer = row.offer.as_ref();
        let room = offer.and_then(|offer| offer.room.as_ref());
        self.0.run(
            "INSERT INTO appointment_requests (request_id, appointment_option_id, person_id,
               studio_id, instructor_id, offered_instructor_id, offered_room_id,
               offered_minutes, times_json, message, state, offered_at, note, session_id,
               created_at, expires_at, version, client_place_id)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (request_id) DO UPDATE SET instructor_id = excluded.instructor_id,
               offered_instructor_id = excluded.offered_instructor_id,
               offered_room_id = excluded.offered_room_id,
               offered_minutes = excluded.offered_minutes, times_json = excluded.times_json,
               message = excluded.message, state = excluded.state,
               offered_at = excluded.offered_at, note = excluded.note,
               session_id = excluded.session_id, created_at = excluded.created_at,
               expires_at = excluded.expires_at, version = excluded.version,
               client_place_id = excluded.client_place_id",
            &[
                row.id.as_str().into(),
                row.option.as_str().into(),
                row.person.as_str().into(),
                row.studio.as_str().into(),
                row.instructor.as_ref().map(Id::as_str).into(),
                offer.map(|offer| offer.instructor.as_str()).into(),
                room.map(Id::as_str).into(),
                offer.map_or(SqlValue::Null, |offer| i64::from(offer.minutes).into()),
                as_json(&row.times)?,
                row.message.as_str().into(),
                word(&row.state)?,
                maybe_at(offer.map(|offer| offer.starts_at)),
                row.note.as_str().into(),
                row.session.as_ref().map(Id::as_str).into(),
                at(row.created_at),
                at(row.expires_at),
                i64::from(row.version).into(),
                row.home.as_ref().map(Id::as_str).into(),
            ],
        )?;
        Ok(())
    }

    fn hold(
        &self,
        request: &Id<AppointmentRequest>,
        resource: Resource<'_>,
        needed: Interval,
        until: Timestamp,
    ) -> Result<(), DbFault> {
        let (kind, id) = named(resource);
        self.0.run(
            "INSERT INTO allocations (allocation_id, resource_kind, resource_id, starts_at,
               ends_at, holder_kind, holder_id, hold_expires_at)
             VALUES (?1 || '/' || ?2, ?2, ?3, ?4, ?5, 'request', ?1, ?6)",
            &[
                request.as_str().into(),
                kind.into(),
                id.into(),
                at(needed.start),
                at(needed.end),
                at(until),
            ],
        )?;
        Ok(())
    }

    fn let_go(&self, request: &Id<AppointmentRequest>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM allocations WHERE holder_kind = 'request' AND holder_id = ?",
            &[request.as_str().into()],
        )?;
        Ok(())
    }
}
