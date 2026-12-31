//! What happened, in order.

use jiff::Timestamp;
use openmind_core::access::Actor;
use openmind_ports::database::{DbFault, Sql};
use openmind_ports::repos::{DomainEvent, EventRepo, Happened};

use super::SqlRepos;
use crate::columns::first;

impl<S: Sql> EventRepo for SqlRepos<'_, S> {
    fn add(&self, event: &DomainEvent, by: &Actor, at: Timestamp) -> Result<(), DbFault> {
        let mut json = serde_json::to_value(event).map_err(|_| DbFault::TooLarge)?;
        let fields = json.as_object_mut().ok_or(DbFault::TooLarge)?;
        let kind = fields.remove("kind").ok_or(DbFault::TooLarge)?;
        fields.insert("v".to_owned(), 1.into());
        let (subject_kind, subject) = event.subject();
        let (actor_kind, actor_id) = match by {
            Actor::Visitor => ("visitor", None),
            Actor::Person { id, .. } | Actor::OnSite { person: id, .. } => {
                ("person", Some(id.as_str()))
            }
            Actor::Agent { grant, .. } => ("agent", Some(grant.as_str())),
            Actor::Job(name) => ("job", Some(name.as_str())),
        };
        self.0.run(
            "INSERT INTO events (kind, subject_kind, subject_id, actor_kind, actor_id, event_json, at)
             VALUES (?, ?, ?, ?, ?, ?, ?)",
            &[
                kind.as_str().into(),
                subject_kind.into(),
                subject.into(),
                actor_kind.into(),
                actor_id.into(),
                json.to_string().as_str().into(),
                at.as_millisecond().into(),
            ],
        )?;
        Ok(())
    }

    fn newest(&self) -> Result<i64, DbFault> {
        let newest = "SELECT coalesce(max(seq), 0) AS seq FROM events";
        let found = self.0.rows(newest, &[], |row| row.int("seq"))?;
        Ok(first(found).unwrap_or_default())
    }

    fn since(&self, seq: i64) -> Result<Vec<Happened>, DbFault> {
        self.0.rows(
            "SELECT seq, kind, subject_kind, subject_id,
               CASE kind WHEN 'SessionEnded' THEN event_json ->> '$.session' END AS session,
               CASE subject_kind
                 WHEN 'booking' THEN (SELECT person_id FROM bookings WHERE booking_id = subject_id)
                 WHEN 'membership' THEN (SELECT person_id FROM memberships
                   WHERE membership_id = subject_id)
                 WHEN 'standing_time' THEN (SELECT person_id FROM standing_appointments
                   WHERE standing_id = subject_id)
                 WHEN 'appointment_request' THEN (SELECT person_id FROM appointment_requests
                   WHERE request_id = subject_id)
                 WHEN 'pass' THEN (SELECT person_id FROM entitlements
                   WHERE entitlement_id = subject_id)
                 WHEN 'person' THEN iif(kind = 'RecordsJoined', event_json ->> '$.other', NULL)
               END AS owner
             FROM events WHERE seq > ? ORDER BY seq",
            &[seq.into()],
            |row| {
                Ok(Happened {
                    seq: row.int("seq")?,
                    kind: row.text("kind")?,
                    subject_kind: row.text("subject_kind")?,
                    subject_id: row.text("subject_id")?,
                    session: row.maybe_text("session")?,
                    owner: row.maybe_text("owner")?,
                })
            },
        )
    }
}
