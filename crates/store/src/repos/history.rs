//! What happened with a client.

use jiff::Timestamp;
use openmind_core::id::{Id, Person};
use openmind_ports::database::{DbFault, Row, Sql};
use openmind_ports::repos::history::{HistoryRepo, HistoryRow, SessionThen};

use super::SqlRepos;
use crate::columns::{at, chosen, maybe_parsed, parsed, time};

/// Of the records that went into theirs too. What those had is theirs by now, but not what was said
/// of them.
///
/// Whatever is not named here is not told, such as that someone signed in or that a note was
/// written: not everyone may read that note.
const HISTORY: &str = "
WITH who AS (
  SELECT ?1 AS id UNION ALL SELECT person_id FROM people WHERE merged_into = ?1
),
happened AS (
  SELECT e.*, NULL AS session_id FROM who
    CROSS JOIN events AS e ON e.subject_kind = 'person' AND e.subject_id = who.id
  UNION ALL
  SELECT e.*, b.session_id FROM bookings AS b
    CROSS JOIN events AS e ON e.subject_kind = 'booking' AND e.subject_id = b.booking_id
    WHERE b.person_id = ?1
  UNION ALL
  SELECT e.*, NULL FROM entitlements AS p
    CROSS JOIN events AS e ON e.subject_kind = 'pass' AND e.subject_id = p.entitlement_id
    WHERE p.person_id = ?1
  UNION ALL
  SELECT e.*, NULL FROM memberships AS m
    CROSS JOIN events AS e ON e.subject_kind = 'membership' AND e.subject_id = m.membership_id
    WHERE m.person_id = ?1
  UNION ALL
  SELECT e.*, NULL FROM orders AS o
    CROSS JOIN events AS e ON e.subject_kind = 'order' AND e.subject_id = o.order_id
    WHERE o.buyer_id = ?1
),
told AS (
  SELECT at, seq, actor_kind, actor_id, session_id,
    CASE kind
      WHEN 'PersonJoined' THEN 'joined'
      WHEN 'PersonChanged' THEN 'details_changed'
      WHEN 'ContactsChanged' THEN 'contacts_changed'
      WHEN 'GuardiansChanged' THEN 'family_changed'
      WHEN 'ConsentChanged' THEN 'consent_changed'
      WHEN 'PersonTagged' THEN 'tags_changed'
      WHEN 'PersonUntagged' THEN 'tags_changed'
      WHEN 'ClientLevelGiven' THEN 'levels_changed'
      WHEN 'ClientLevelEnded' THEN 'levels_changed'
      WHEN 'FormSigned' THEN 'form_signed'
      WHEN 'FormScanned' THEN 'form_scanned'
      WHEN 'FormScanRemoved' THEN 'form_scan_removed'
      WHEN 'FormNotSigned' THEN 'form_not_signed'
      WHEN 'RecordsJoined' THEN 'records_joined'
      WHEN 'PersonArchived' THEN 'archived'
      WHEN 'PersonRestored' THEN 'restored'
      WHEN 'PersonErased' THEN 'erased'
      WHEN 'CourseJoined' THEN 'course_joined'
      WHEN 'CourseLeft' THEN 'course_left'
      WHEN 'CreditChanged' THEN 'credit_changed'
      WHEN 'OrderPaid' THEN 'bought'
      WHEN 'OrderRefunded' THEN 'money_back'
      WHEN 'OrderSentBack' THEN 'money_back'
      WHEN 'DisputeSettled' THEN 'dispute_settled'
      WHEN 'PassExtended' THEN 'pass_changed'
      WHEN 'BookingMoved' THEN CASE event_json ->> '$.to'
        WHEN 'booked' THEN 'booked'
        WHEN 'waitlisted' THEN 'waitlisted'
        WHEN 'offered' THEN 'place_offered'
        WHEN 'cancelled' THEN 'cancelled'
        WHEN 'late_cancelled' THEN 'cancelled_late'
        WHEN 'attended' THEN 'came'
        WHEN 'no_show' THEN 'did_not_come' END
      WHEN 'PassChanged' THEN CASE event_json ->> '$.what'
        WHEN 'given' THEN 'pass_given'
        WHEN 'ended' THEN 'pass_ended'
        WHEN 'ran_out' THEN 'pass_ended'
        ELSE 'pass_changed' END
      WHEN 'MembershipChanged' THEN CASE event_json ->> '$.what'
        WHEN 'joined' THEN 'membership_joined'
        WHEN 'ended' THEN 'membership_ended'
        WHEN 'billed' THEN NULL
        WHEN 'paid' THEN NULL
        ELSE 'membership_changed' END
    END AS what
  FROM happened
  UNION ALL
  SELECT run_after, 0, 'job', NULL, NULL,
    CASE kind
      WHEN 'TellOfBookings' THEN 'sent_booking_news'
      WHEN 'RemindOfVisit' THEN 'sent_reminder'
      WHEN 'TellOfRequest' THEN 'sent_request_news'
      WHEN 'RemindOfCard' THEN 'sent_card_news'
      WHEN 'SendReceipt' THEN 'sent_receipt'
      WHEN 'TellOfBill' THEN 'sent_bill'
      WHEN 'SendNotice' THEN iif(effect_json ->> '$.about.notice.card' IS NULL,
        'sent_security_news', 'sent_card_news')
      WHEN 'SendLastNotice' THEN 'sent_security_news'
    END
  FROM effects
  WHERE state = 'done' AND lane IN (
    SELECT 'person:' || id FROM who
    UNION ALL SELECT 'receipt:' || order_id FROM orders WHERE buyer_id = ?1
    UNION ALL SELECT 'bill:' || order_id FROM orders WHERE buyer_id = ?1)
  UNION ALL
  SELECT first_sent_at, 0, 'job', NULL, NULL, 'sent_campaign' FROM campaign_people
  WHERE person_id = ?1 AND state = 'sent'
  UNION ALL
  SELECT first_sent_at, 0, 'job', NULL, NULL, 'sent_campaign' FROM auto_email_people
  WHERE person_id = ?1 AND state = 'sent'
),
page AS (
  SELECT * FROM told WHERE what IS NOT NULL AND at < ?2 AND at >= coalesce((
    SELECT at FROM told WHERE what IS NOT NULL AND at < ?2
    ORDER BY at DESC LIMIT 1 OFFSET ?3), 0)
)
SELECT page.at, page.what, page.actor_kind = 'agent' AS by_program,
  trim(p.given_name || ' ' || p.family_name) AS by_name,
  s.service_id, s.starts_at, studios.time_zone
FROM page
LEFT JOIN api_grants AS g ON page.actor_kind = 'agent' AND g.api_grant_id = page.actor_id
LEFT JOIN people AS p ON p.person_id = coalesce(g.person_id, page.actor_id)
LEFT JOIN sessions AS s ON s.session_id = page.session_id
LEFT JOIN studios ON studios.studio_id = s.studio_id
ORDER BY page.at DESC, page.seq DESC";

fn session(row: &dyn Row) -> Result<Option<SessionThen>, DbFault> {
    let Some(service) = maybe_parsed(row, "service_id")? else {
        return Ok(None);
    };
    Ok(Some(SessionThen {
        service,
        starts_at: time(row, "starts_at")?,
        zone: parsed(row, "time_zone")?,
    }))
}

impl<S: Sql> HistoryRepo for SqlRepos<'_, S> {
    fn history(
        &self,
        person: &Id<Person>,
        before: Timestamp,
        most: u32,
    ) -> Result<Vec<HistoryRow>, DbFault> {
        let last = i64::from(most).saturating_sub(1);
        self.0.rows(
            HISTORY,
            &[person.as_str().into(), at(before), last.into()],
            |row| {
                Ok(HistoryRow {
                    at: time(row, "at")?,
                    what: chosen(row, "what")?,
                    by: row.maybe_text("by_name")?,
                    by_program: row.int("by_program")? == 1,
                    session: session(row)?,
                })
            },
        )
    }
}
