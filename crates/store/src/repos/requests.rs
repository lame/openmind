//! Requests for private sessions, and the times that are kept for them.

use jiff::Timestamp;
use openmind_core::busy::Interval;
use openmind_core::id::{AppointmentRequest, Id, Person, Studio};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::people::PersonName;
use openmind_ports::repos::requests::{Offer, RequestRepo, RequestRow};
use openmind_ports::repos::schedule::Resource;

use super::SqlRepos;
use super::schedule::named;
use crate::columns::{
    as_json, at, chosen, first, json, maybe_at, maybe_parsed, maybe_time, parsed, time, word,
};

fn request(row: &dyn Row) -> Result<RequestRow, DbFault> {
    let room = maybe_parsed(row, "offered_room_id")?;
    let offered_at = maybe_time(row, "offered_at")?;
    Ok(RequestRow {
        id: parsed(row, "request_id")?,
        option: parsed(row, "appointment_option_id")?,
        person: parsed(row, "person_id")?,
        studio: parsed(row, "studio_id")?,
        instructor: maybe_parsed(row, "instructor_id")?,
        times: json(row, "times_json")?,
        message: row.text("message")?,
        state: chosen(row, "state")?,
        offer: offered_at.map(|starts_at| Offer { starts_at, room }),
        note: row.text("note")?,
        session: maybe_parsed(row, "session_id")?,
        created_at: time(row, "created_at")?,
        expires_at: time(row, "expires_at")?,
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
               studio_id, instructor_id, offered_room_id, times_json, message, state, offered_at,
               note, session_id, created_at, expires_at)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (request_id) DO UPDATE SET instructor_id = excluded.instructor_id,
               offered_room_id = excluded.offered_room_id, times_json = excluded.times_json,
               message = excluded.message, state = excluded.state,
               offered_at = excluded.offered_at, note = excluded.note,
               session_id = excluded.session_id, created_at = excluded.created_at,
               expires_at = excluded.expires_at",
            &[
                row.id.as_str().into(),
                row.option.as_str().into(),
                row.person.as_str().into(),
                row.studio.as_str().into(),
                row.instructor.as_ref().map(Id::as_str).into(),
                room.map(Id::as_str).into(),
                as_json(&row.times)?,
                row.message.as_str().into(),
                word(&row.state)?,
                maybe_at(offer.map(|offer| offer.starts_at)),
                row.note.as_str().into(),
                row.session.as_ref().map(Id::as_str).into(),
                at(row.created_at),
                at(row.expires_at),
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
