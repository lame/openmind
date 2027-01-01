//! Servers of the studio's own that are told what happens.

use std::collections::BTreeMap;

use openmind_contract::webhooks::{PublicEvent, PublicEventKind};
use openmind_core::id::{Id, Person, WebhookTarget};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::webhooks::{WebhookRepo, WebhookRow};

use super::SqlRepos;
use crate::columns::{as_json, json, maybe_at, maybe_json, maybe_time, number, parsed, time};

/// Our own events, and what the outside knows of them. The rest is nobody's business there.
const TOLD: [(&str, PublicEventKind); 22] = [
    ("BookingMoved", PublicEventKind::BookingChanged),
    ("SessionPlanned", PublicEventKind::ClassChanged),
    ("SessionChanged", PublicEventKind::ClassChanged),
    ("SessionOpened", PublicEventKind::ClassChanged),
    ("SessionCancelled", PublicEventKind::ClassChanged),
    ("SeriesStarted", PublicEventKind::ClassChanged),
    ("SeriesEnded", PublicEventKind::ClassChanged),
    ("CourseChanged", PublicEventKind::ClassChanged),
    ("OrderPaid", PublicEventKind::OrderPaid),
    ("OrderRefunded", PublicEventKind::OrderRefunded),
    ("OrderSentBack", PublicEventKind::OrderRefunded),
    ("RefundFailed", PublicEventKind::OrderRefunded),
    ("ProductChanged", PublicEventKind::OfferChanged),
    ("ServiceChanged", PublicEventKind::OfferChanged),
    ("AppointmentOptionChanged", PublicEventKind::OfferChanged),
    ("InstructorChanged", PublicEventKind::OfferChanged),
    ("TaxRatesChanged", PublicEventKind::OfferChanged),
    ("StudioChanged", PublicEventKind::OfferChanged),
    ("StudioOpened", PublicEventKind::OfferChanged),
    ("StudioClosed", PublicEventKind::OfferChanged),
    ("CompanyChanged", PublicEventKind::OfferChanged),
    ("PersonErased", PublicEventKind::PersonErased),
];

fn kind(row: &dyn Row) -> Result<PublicEventKind, DbFault> {
    let name = row.text("kind")?;
    let mut told = TOLD.iter();
    let found = told.find_map(|(own, kind)| (*own == name).then_some(*kind));
    found.ok_or(DbFault::Corrupt { column: "kind" })
}

fn event(row: &dyn Row) -> Result<PublicEvent, DbFault> {
    let mut ids = BTreeMap::new();
    let subject = row.text("subject_kind")?;
    // The company has no id outside.
    if subject != "company" {
        let name = match subject.as_str() {
            "course" => "course_run_id".to_owned(),
            other => format!("{other}_id"),
        };
        ids.insert(name, row.text("subject_id")?);
    }
    for (name, column) in [
        ("person_id", "owner"),
        ("session_id", "session"),
        ("refund_id", "refund"),
    ] {
        if let Some(id) = row.maybe_text(column)? {
            ids.insert(name.to_owned(), id);
        }
    }
    let seq = row.int("seq")?;
    Ok(PublicEvent {
        id: format!("evt_{seq}"),
        seq,
        kind: kind(row)?,
        at: time(row, "at")?,
        ids,
        state: row.maybe_text("state")?,
        site_data: maybe_json(row, "site_data_json")?,
    })
}

impl<S: Sql> WebhookRepo for SqlRepos<'_, S> {
    fn all(&self) -> Result<Vec<WebhookRow>, DbFault> {
        self.0.rows(
            "SELECT * FROM webhook_targets ORDER BY webhook_target_id",
            &[],
            |row| {
                Ok(WebhookRow {
                    id: parsed(row, "webhook_target_id")?,
                    url: row.text("url")?,
                    kinds: json(row, "kinds_json")?,
                    secret_number: number(row, "secret_number")?,
                    old_secret_until: maybe_time(row, "old_secret_until")?,
                    sent_seq: row.int("sent_seq")?,
                    last_ok_at: maybe_time(row, "last_ok_at")?,
                    failing_since: maybe_time(row, "failing_since")?,
                    paused_at: maybe_time(row, "paused_at")?,
                })
            },
        )
    }

    fn add(&self, row: &WebhookRow, by: &Id<Person>) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO webhook_targets
               (webhook_target_id, url, kinds_json, secret_number, sent_seq, created_by)
             VALUES (?, ?, ?, ?, ?, ?)",
            &[
                row.id.as_str().into(),
                row.url.as_str().into(),
                as_json(&row.kinds)?,
                i64::from(row.secret_number).into(),
                row.sent_seq.into(),
                by.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn keep(&self, row: &WebhookRow) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE webhook_targets
             SET secret_number = ?, old_secret_until = ?, sent_seq = ?,
               last_ok_at = ?, failing_since = ?, paused_at = ?
             WHERE webhook_target_id = ?",
            &[
                i64::from(row.secret_number).into(),
                maybe_at(row.old_secret_until),
                row.sent_seq.into(),
                maybe_at(row.last_ok_at),
                maybe_at(row.failing_since),
                maybe_at(row.paused_at),
                row.id.as_str().into(),
            ],
        )?;
        Ok(())
    }

    fn remove(&self, id: &Id<WebhookTarget>) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM webhook_targets WHERE webhook_target_id = ?",
            &[id.as_str().into()],
        )?;
        Ok(())
    }

    fn events_after(
        &self,
        seq: i64,
        kinds: &[PublicEventKind],
        at_most: u32,
    ) -> Result<Vec<PublicEvent>, DbFault> {
        let wanted = TOLD.iter().filter(|(_, kind)| kinds.contains(kind));
        let wanted: Vec<_> = wanted.map(|(own, _)| *own).collect();
        self.0.rows(
            "SELECT e.seq, e.kind, e.at, e.subject_kind, e.subject_id,
               CASE e.subject_kind
                 WHEN 'booking' THEN (SELECT person_id FROM bookings WHERE booking_id = e.subject_id)
                 WHEN 'order' THEN (SELECT buyer_id FROM orders WHERE order_id = e.subject_id)
               END AS owner,
               CASE e.kind WHEN 'BookingMoved' THEN e.event_json ->> '$.session' END AS session,
               CASE e.kind WHEN 'BookingMoved' THEN e.event_json ->> '$.to'
                 WHEN 'RefundFailed' THEN 'failed' END AS state,
               CASE WHEN e.kind IN ('OrderRefunded', 'RefundFailed')
                 THEN e.event_json ->> '$.refund' END AS refund,
               CASE e.subject_kind WHEN 'order' THEN
                 (SELECT site_data_json FROM site_orders WHERE order_id = e.subject_id)
               END AS site_data_json
             FROM events AS e
             WHERE e.seq > ? AND e.kind IN (SELECT value FROM json_each(?))
             ORDER BY e.seq LIMIT ?",
            &[seq.into(), as_json(&wanted)?, i64::from(at_most).into()],
            event,
        )
    }
}
