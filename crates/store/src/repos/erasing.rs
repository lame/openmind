//! Erasing a client, and what stands in the way of it.

use std::collections::{BTreeMap, BTreeSet};

use jiff::Timestamp;
use openmind_core::erasing::Unsettled;
use openmind_core::id::{Id, Import, Person};
use openmind_ports::database::{DbFault, Sql, SqlValue};
use openmind_ports::repos::CompanyRepo;
use openmind_ports::repos::erasing::{
    ErasingRepo, Erasure, ErasureRow, ErrandPerson, ErrandRow, ErrandService, Imported, MentionRow,
    NamedBy, PersonErasure, Trace, TraceIn,
};

mod traces;

use super::SqlRepos;
use crate::columns::{at, chosen, first, json, marked, number, parsed, time, word};
use crate::level::{Turn, compare_books, level_books};

/// Whether a text column names the person: their id, one of their addresses, or their whole name.
macro_rules! named {
    ($column:literal) => {
        concat!(
            "(instr(lower(coalesce(",
            $column,
            ", '')), lower(?1)) > 0
             OR EXISTS (SELECT 1 FROM contact_points AS mine WHERE mine.person_id = ?1
               AND instr(lower(coalesce(",
            $column,
            ", '')), lower(mine.value)) > 0
               AND NOT EXISTS (SELECT 1 FROM contact_points AS other
                 WHERE other.kind = mine.kind AND other.value = mine.value
                   AND other.person_id <> ?1))
             OR EXISTS (SELECT 1 FROM people WHERE person_id = ?1
               AND given_name <> '' AND family_name <> ''
               AND instr(lower(coalesce(",
            $column,
            ", '')), lower(trim(given_name || ' ' || family_name))) > 0))"
        )
    };
}

/// An email address that no other person has.
macro_rules! unique_emails {
    () => {
        "(SELECT cp.value FROM contact_points AS cp
          WHERE cp.person_id = ?1 AND cp.kind = 'email'
            AND NOT EXISTS (SELECT 1 FROM contact_points AS other
              WHERE other.kind = 'email' AND other.value = cp.value
                AND other.person_id <> ?1))"
    };
}

/// An errand for each file of an import, with as many parts as it has.
macro_rules! file_errands {
    ($of:literal) => {
        concat!(
            "INSERT INTO erasure_errands (person_id, service, place, reference, made_at)
             SELECT ?1, 'files', CAST((bytes + part_bytes - 1) / part_bytes AS TEXT), file_id,
               (SELECT erased_at FROM erasures WHERE person_id = ?1)
             FROM import_files WHERE ",
            $of,
            " ON CONFLICT DO NOTHING"
        )
    };
}

const OBSTACLES: [(&str, Unsettled); 11] = [
    ("works_here", Unsettled::WorksHere),
    ("membership", Unsettled::Membership),
    ("coming", Unsettled::Coming),
    ("standing_time", Unsettled::StandingTime),
    ("request", Unsettled::Request),
    ("unpaid", Unsettled::Unpaid),
    ("payment_under_way", Unsettled::PaymentUnderWay),
    ("pass", Unsettled::Pass),
    ("credit", Unsettled::Credit),
    ("only_guardian", Unsettled::OnlyGuardian),
    ("import", Unsettled::Import),
];

/// One column for each, because Cloudflare joins at most five selects in one statement.
const UNSETTLED: &str = "
SELECT
  (EXISTS (SELECT 1 FROM role_grants WHERE person_id = ?1)
  OR EXISTS (SELECT 1 FROM staff_profiles WHERE person_id = ?1)
  OR EXISTS (SELECT 1 FROM session_staff WHERE person_id = ?1)
  OR EXISTS (SELECT 1 FROM appointment_staff WHERE person_id = ?1)
  OR EXISTS (SELECT 1 FROM service_teachers WHERE person_id = ?1)
  OR EXISTS (SELECT 1 FROM pay_agreements WHERE person_id = ?1)
  OR EXISTS (SELECT 1 FROM pay_extras WHERE person_id = ?1)) AS works_here,
  (EXISTS (SELECT 1 FROM memberships
  WHERE (person_id = ?1 OR payer_id = ?1) AND state <> 'ended')) AS membership,
  (EXISTS (
  SELECT 1 FROM bookings AS b JOIN sessions AS s USING (session_id)
  WHERE b.person_id = ?1 AND s.ends_at > ?2
    AND b.state IN ('held', 'waitlisted', 'offered', 'booked'))
  OR EXISTS (
    SELECT 1 FROM course_enrolments AS e JOIN course_runs AS r USING (course_run_id)
    WHERE e.person_id = ?1 AND e.state <> 'cancelled'
      AND r.state NOT IN ('cancelled', 'finished'))) AS coming,
  (EXISTS (
  SELECT 1 FROM standing_appointments
  WHERE person_id = ?1 AND (until_on IS NULL OR until_on >= ?3))) AS standing_time,
  (EXISTS (
  SELECT 1 FROM appointment_requests
  WHERE person_id = ?1 AND state IN ('new', 'offered'))) AS request,
  (EXISTS (
  SELECT 1 FROM orders WHERE buyer_id = ?1 AND state IN ('open', 'awaiting_payment'))
  OR EXISTS (
    SELECT 1 FROM fees_due JOIN bookings USING (booking_id)
    WHERE bookings.person_id = ?1)
  OR EXISTS (
    SELECT 1 FROM stopped_payments JOIN orders USING (order_id)
    WHERE orders.buyer_id = ?1)) AS unpaid,
  (EXISTS (
  SELECT 1 FROM orders JOIN payments AS p USING (order_id)
  WHERE orders.buyer_id = ?1 AND (
    p.state IN ('starting', 'needs_client', 'processing', 'cancelling', 'uncertain')
    OR EXISTS (SELECT 1 FROM refunds AS r WHERE r.payment_id = p.payment_id
      AND r.state IN ('starting', 'processing', 'uncertain'))))
  OR EXISTS (
    SELECT 1 FROM merchants AS m CROSS JOIN people AS p
    CROSS JOIN effects AS e INDEXED BY effects_lane
      ON e.lane = 'cards:' || m.merchant_id || ':' || p.person_id
    WHERE p.person_id = ?1 AND e.state IN ('waiting', 'running'))) AS payment_under_way,
  (EXISTS (
  SELECT 1 FROM entitlements AS e WHERE e.person_id = ?1
    AND e.state IN ('active', 'paused')
    AND (e.uses_granted IS NULL OR e.uses_granted > coalesce(
      (SELECT sum(uses) FROM entitlement_uses
       WHERE entitlement_id = e.entitlement_id), 0)))) AS pass,
  (EXISTS (
  SELECT 1 FROM credit_moves WHERE person_id = ?1
  GROUP BY merchant_id HAVING sum(amount_cents) <> 0)) AS credit,
  (EXISTS (
  SELECT 1 FROM guardianships AS g JOIN people AS p ON p.person_id = g.dependent_id
  WHERE g.guardian_id = ?1 AND p.state IN ('active', 'archived')
    AND NOT EXISTS (SELECT 1 FROM guardianships AS other
      WHERE other.dependent_id = g.dependent_id AND other.guardian_id <> ?1))) AS only_guardian,
  (EXISTS (
  SELECT 1 FROM imports WHERE state NOT IN ('moved', 'undone')
    AND (step_json IS NOT NULL OR EXISTS (SELECT 1 FROM import_files AS f
      WHERE f.import_id = imports.import_id AND f.read_in IS NULL)))) AS import
";

const MENTIONS: &str = "
WITH needles(value) AS (
  SELECT ?1
  UNION ALL SELECT value FROM contact_points WHERE person_id = ?1
  UNION ALL SELECT trim(given_name || ' ' || family_name) FROM people
    WHERE person_id = ?1 AND given_name <> '' AND family_name <> ''
)
SELECT kind, about FROM (
  SELECT 'task' AS kind, t.title AS about FROM tasks AS t
  WHERE EXISTS (SELECT 1 FROM needles AS n
    WHERE instr(lower(t.title), lower(n.value)) > 0
      OR instr(lower(t.notes), lower(n.value)) > 0)
  UNION
  SELECT 'note', trim(p.given_name || ' ' || p.family_name)
  FROM notes AS nt JOIN people AS p ON p.person_id = nt.person_id
  WHERE nt.person_id <> ?1
    AND EXISTS (SELECT 1 FROM needles AS n
      WHERE instr(lower(nt.body), lower(n.value)) > 0)
  UNION
  SELECT 'pay', x.label FROM pay_extras AS x
  WHERE EXISTS (SELECT 1 FROM needles AS n
    WHERE instr(lower(x.label), lower(n.value)) > 0)
  UNION
  SELECT 'pay', trim(p.given_name || ' ' || p.family_name)
  FROM pay_holds AS h JOIN people AS p ON p.person_id = h.person_id
  WHERE EXISTS (SELECT 1 FROM needles AS n
    WHERE instr(lower(h.because), lower(n.value)) > 0)
  UNION
  SELECT 'expense', e.payee FROM expenses AS e
  WHERE EXISTS (SELECT 1 FROM needles AS n
    WHERE instr(lower(e.payee), lower(n.value)) > 0
      OR instr(lower(coalesce(e.note, '')), lower(n.value)) > 0)
) ORDER BY kind, about LIMIT ?2
";

const IMPORTED: &str = "
SELECT DISTINCT i.merchant_id, i.source, r.outside_id
FROM import_rows AS r JOIN imports AS i USING (import_id)
WHERE r.part = 'people' AND (r.our_id = ?1 OR r.our_id IN (
  SELECT person_id FROM people WHERE merged_into = ?1))
ORDER BY i.merchant_id, i.source, r.outside_id
";

/// A deletion searches first, which can take minutes at a large studio, and its time is that of its
/// beginning. What changed in the ten minutes after it can still name them.
const LIST: &str = "
SELECT e.person_id, e.erased_at, e.kept_at IS NOT NULL AS is_kept,
  (SELECT json_group_array(service) FROM (
     SELECT DISTINCT service FROM erasure_errands WHERE person_id = e.person_id
     UNION SELECT 'reports' FROM jobs
     WHERE job = 'tend_reports' AND cursor_json IS NOT NULL AND coalesce(cursor_json ->> 'current_at', 0) <= e.erased_at
     UNION SELECT 'ledger' FROM _ledger_readers AS r
     WHERE r.reader = 'sender' AND (SELECT l.at FROM _ledger AS l
       WHERE l.n > r.read_until AND l.at IS NOT NULL ORDER BY l.n LIMIT 1) <= e.erased_at + 600000
     ORDER BY service)) AS open_at
FROM erasures AS e
ORDER BY e.erased_at DESC, e.person_id
LIMIT ?
";

const UNKEPT: &str = "
SELECT person_id, called, erased_at FROM erasures
WHERE kept_at IS NULL ORDER BY erased_at, person_id LIMIT ?
";

const MARKS_OF: &str = "
SELECT mark FROM erased_marks WHERE person_id = ? ORDER BY mark
";

const ERRANDS: &str = "
SELECT errand_id, service, place, reference FROM (
  SELECT errand_id, service, place, reference,
    row_number() OVER (
      PARTITION BY service ORDER BY coalesce(tried_at, 0), errand_id) AS n
  FROM erasure_errands WHERE person_id = ?1
) WHERE n <= ?2 ORDER BY service, n
";

const ERRAND_PEOPLE: &str = "
SELECT person_id, min(errand_id) AS errand_id FROM erasure_errands
GROUP BY person_id ORDER BY person_id
";

/// Everything that becomes of one person, in this order, with only their id bound. What [`traces`]
/// finds goes after it, by keys that were looked up before. A restore of an old copy does both too.
pub(super) const ERASES: &[&str] = &[
    // What another company still has of them, while their addresses and merchants are known.
    "INSERT INTO erasure_errands (person_id, service, place, reference, made_at)
     SELECT ?1, 'stripe', merchant_id, provider_customer,
       (SELECT erased_at FROM erasures WHERE person_id = ?1)
     FROM payment_customers WHERE person_id = ?1 ON CONFLICT DO NOTHING",
    "INSERT INTO erasure_errands (person_id, service, place, reference, made_at)
     SELECT ?1, 'twilio', merchant_id, outside_id,
       (SELECT erased_at FROM erasures WHERE person_id = ?1)
     FROM texts WHERE person_id = ?1 AND outside_id IS NOT NULL ON CONFLICT DO NOTHING",
    concat!(
        "INSERT INTO erasure_errands (person_id, service, place, reference, made_at)
         SELECT ?1, 'mailchimp', c.connection_id, e.value,
           (SELECT erased_at FROM erasures WHERE person_id = ?1)
         FROM connections AS c CROSS JOIN contact_points AS e
         WHERE c.service = 'mailchimp' AND c.state <> 'removed'
           AND e.person_id = ?1 AND e.kind = 'email' AND e.value IN ",
        unique_emails!(),
        " ON CONFLICT DO NOTHING"
    ),
    concat!(
        "DELETE FROM audience_links WHERE address IN ",
        unique_emails!()
    ),
    // What stands in text, while their addresses and name are still there.
    concat!(
        "DELETE FROM change_sets WHERE person_id = ?1 OR ",
        named!("changes_json"),
        " OR ",
        named!("previews_json")
    ),
    concat!(
        "DELETE FROM kept_noes WHERE ",
        named!("about"),
        " OR ",
        named!("request_json")
    ),
    concat!("DELETE FROM auth_challenges WHERE ", named!("data_json")),
    // What a colleague has not finished, if it names them. It is only a draft, so an address that
    // someone else has too is no reason to keep it. `replace` is in both databases, and a pattern of
    // LIKE may not be longer than 50 letters.
    "DELETE FROM started_forms WHERE EXISTS (
       SELECT 1 FROM people WHERE person_id = ?1
         AND (replace(answers_json, person_id, '') <> answers_json
           OR (given_name <> '' AND family_name <> '' AND replace(lower(answers_json),
             lower(trim(given_name || ' ' || family_name)), '') <> lower(answers_json))))
     OR EXISTS (SELECT 1 FROM contact_points WHERE person_id = ?1
       AND replace(lower(answers_json), lower(value), '') <> lower(answers_json))",
    concat!(
        "DELETE FROM task_log WHERE what IN ('comment', 'title', 'notes') AND (",
        named!("was"),
        " OR ",
        named!("is_now"),
        ")"
    ),
    // What came from an old system, by their numbers there.
    "DELETE FROM old_notices WHERE (import_id, who) IN (
       SELECT import_id, outside_id FROM import_rows WHERE part = 'people' AND our_id = ?1)",
    "DELETE FROM old_answers WHERE about = 'client' AND (import_id, outside_id) IN (
       SELECT import_id, outside_id FROM import_rows WHERE part = 'people' AND our_id = ?1)",
    file_errands!(
        "import_id IN (SELECT import_id FROM import_rows WHERE part = 'people' AND our_id = ?1)"
    ),
    "DELETE FROM import_files WHERE import_id IN (
       SELECT import_id FROM import_rows WHERE part = 'people' AND our_id = ?1)",
    "DELETE FROM import_rows WHERE part = 'people' AND our_id = ?1",
    // Guests and keys that stand under an address only they have.
    concat!(
        "DELETE FROM live_guests WHERE person_id = ?1 OR (person_id IS NULL AND lower(email) IN ",
        unique_emails!(),
        ")"
    ),
    concat!(
        "DELETE FROM returned_mail WHERE lower(address) IN ",
        unique_emails!()
    ),
    concat!(
        "DELETE FROM try_out_mails WHERE lower(to_email) IN ",
        unique_emails!()
    ),
    concat!(
        "DELETE FROM flag_segment_keys WHERE key = ?1 OR lower(key) IN ",
        unique_emails!()
    ),
    // Their addresses go now, and all that hangs on them.
    "DELETE FROM contact_points WHERE person_id = ?1",
    "DELETE FROM person_words WHERE person_id = ?1",
    "UPDATE files SET person_id = ?1 WHERE file_id IN (
       SELECT file_id FROM notes WHERE person_id = ?1 AND file_id IS NOT NULL
       UNION SELECT document_file_id FROM form_answers
         WHERE person_id = ?1 AND document_file_id IS NOT NULL)",
    "INSERT INTO erasure_errands (person_id, service, place, reference, made_at)
     SELECT ?1, 'files', '1', file_id, (SELECT erased_at FROM erasures WHERE person_id = ?1)
     FROM files WHERE person_id = ?1 ON CONFLICT DO NOTHING",
    "DELETE FROM notes WHERE person_id = ?1",
    "DELETE FROM form_answers WHERE person_id = ?1",
    "UPDATE form_answers SET signed_name = NULL WHERE signed_by = ?1",
    "DELETE FROM person_photos WHERE person_id = ?1",
    "DELETE FROM files WHERE person_id = ?1",
    "DELETE FROM passwords WHERE person_id = ?1",
    "DELETE FROM passkeys WHERE person_id = ?1",
    "DELETE FROM authenticators WHERE person_id = ?1",
    "DELETE FROM recovery_codes WHERE person_id = ?1",
    "DELETE FROM outside_identities WHERE person_id = ?1",
    "DELETE FROM sign_in_blocks WHERE person_id = ?1",
    "DELETE FROM openid_codes WHERE person_id = ?1",
    "DELETE FROM site_sessions WHERE person_id = ?1",
    "DELETE FROM site_challenges WHERE person_id = ?1",
    "DELETE FROM auth_sessions WHERE person_id = ?1",
    "DELETE FROM desk_turns WHERE person_id = ?1",
    "DELETE FROM desk_pins WHERE person_id = ?1",
    "DELETE FROM change_sets WHERE api_grant_id IN (
       SELECT api_grant_id FROM api_grants WHERE person_id = ?1)",
    "DELETE FROM api_tokens WHERE api_grant_id IN (
       SELECT api_grant_id FROM api_grants WHERE person_id = ?1)",
    "DELETE FROM auth_codes WHERE api_grant_id IN (
       SELECT api_grant_id FROM api_grants WHERE person_id = ?1)",
    "DELETE FROM api_grants WHERE person_id = ?1",
    "DELETE FROM consents WHERE person_id = ?1",
    "DELETE FROM message_wishes WHERE person_id = ?1",
    "DELETE FROM favorites WHERE person_id = ?1",
    "DELETE FROM reminder_wishes WHERE person_id = ?1",
    "DELETE FROM person_tags WHERE person_id = ?1",
    "DELETE FROM person_levels WHERE person_id = ?1",
    "DELETE FROM guardianships WHERE guardian_id = ?1 OR dependent_id = ?1",
    "DELETE FROM people_apart WHERE one_id = ?1 OR two_id = ?1",
    "DELETE FROM plan_arrivals WHERE person_id = ?1",
    "DELETE FROM campaign_people WHERE person_id = ?1",
    "DELETE FROM auto_email_answers WHERE auto_email_id IN (
       SELECT auto_email_id FROM auto_email_people WHERE person_id = ?1)",
    "DELETE FROM auto_email_promises WHERE auto_email_id IN (
       SELECT auto_email_id FROM auto_email_people WHERE person_id = ?1)",
    "DELETE FROM auto_email_people WHERE person_id = ?1",
    "DELETE FROM booking_news WHERE person_id = ?1",
    "DELETE FROM allocations WHERE holder_kind = 'request' AND holder_id IN (
       SELECT request_id FROM appointment_requests WHERE person_id = ?1)",
    "DELETE FROM appointment_requests WHERE person_id = ?1",
    "DELETE FROM fee_agreements WHERE person_id = ?1",
    "DELETE FROM texts WHERE person_id = ?1",
    "DELETE FROM payment_customers WHERE person_id = ?1",
    "DELETE FROM card_declines WHERE person_id = ?1",
    "DELETE FROM live_gifts WHERE person_id = ?1",
    "DELETE FROM video_people WHERE person_id = ?1",
    "DELETE FROM practice WHERE person_id = ?1",
    "DELETE FROM referral_codes WHERE person_id = ?1",
    "DELETE FROM report_emails WHERE person_id = ?1",
    "DELETE FROM board_emails WHERE person_id = ?1",
    // A place of theirs only stays in the past, without them.
    "UPDATE sessions SET place = 'other', client_place_id = NULL, place_note_sealed = NULL
     WHERE client_place_id IN (
       SELECT client_place_id FROM client_places WHERE person_id = ?1)
       -- Most have no place. Then no session is read.
       AND EXISTS (SELECT 1 FROM client_places WHERE person_id = ?1)",
    "UPDATE sessions SET place_note_sealed = NULL
     WHERE appointment_option_id IS NOT NULL AND session_id IN (
       SELECT session_id FROM bookings WHERE person_id = ?1)",
    "UPDATE standing_appointments SET client_place_id = NULL
     WHERE person_id = ?1 OR client_place_id IN (
       SELECT client_place_id FROM client_places WHERE person_id = ?1)",
    "DELETE FROM client_places WHERE person_id = ?1",
    // What stays points to an empty record.
    "UPDATE memberships SET payment_method_id = NULL
     WHERE payment_method_id IN (
       SELECT payment_method_id FROM payment_methods WHERE person_id = ?1)",
    "UPDATE payment_methods SET provider_ref = 'erased:' || payment_method_id,
       brand = '', last4 = '', expires = NULL, is_default = 0, state = 'removed'
     WHERE person_id = ?1",
    "UPDATE box_payments SET network_hash = NULL WHERE payment_id IN (
       SELECT payment_id FROM payments WHERE order_id IN (
         SELECT order_id FROM orders WHERE buyer_id = ?1))",
    "UPDATE site_orders SET site_data_json = '{}' WHERE order_id IN (
       SELECT order_id FROM orders WHERE buyer_id = ?1)",
    "UPDATE refunds SET reason = '' WHERE payment_id IN (
       SELECT payment_id FROM payments WHERE order_id IN (
         SELECT order_id FROM orders WHERE buyer_id = ?1))",
    "UPDATE settled_disputes SET reason = '' WHERE payment_id IN (
       SELECT payment_id FROM payments WHERE order_id IN (
         SELECT order_id FROM orders WHERE buyer_id = ?1))",
    "UPDATE credit_moves SET note = NULL WHERE person_id = ?1",
    "UPDATE past_visits SET outside_id = 'erased:' || lower(hex(randomblob(12)))
     WHERE person_id = ?1",
    "UPDATE past_sales SET outside_id = 'erased:' || lower(hex(randomblob(12))),
       paid_with = NULL WHERE person_id = ?1",
    "UPDATE split_passes SET outside_id = 'erased:' || lower(hex(randomblob(12)))
     WHERE entitlement_id IN (
       SELECT entitlement_id FROM entitlements WHERE person_id = ?1)",
    "UPDATE referrals SET state = 'refused' WHERE referrer_id = ?1 AND state = 'waiting'",
    "UPDATE api_clients SET name = '' WHERE created_by = ?1 AND kind = 'key'",
    "UPDATE people SET
       given_name = (SELECT called FROM erasures WHERE person_id = ?1),
       family_name = '', pronouns = NULL, born_on = NULL, locale = NULL,
       home_studio_id = NULL,
       updated_at = (SELECT erased_at FROM erasures WHERE person_id = ?1),
       version = version + 1,
       state = CASE WHEN state = 'merged' THEN 'merged' ELSE 'erased' END
     WHERE person_id = ?1",
];

/// What an old copy still has open and today's data had settled, with only ?1 and ?2 bound.
pub(super) const SETTLES: &[&str] = &[
    "UPDATE memberships SET state = 'ended', version = version + 1
     WHERE person_id = ?1 AND state <> 'ended'",
    // Nobody has to pay for it, so it is no income. But one with a payment under way is kept whole.
    "UPDATE billing_periods SET state = 'waived', next_try_at = NULL,
       amount_cents = iif(order_line_id IN (SELECT l.order_line_id
         FROM order_lines AS l JOIN payments AS p USING (order_id)
         WHERE p.state IN ('starting', 'needs_client', 'processing', 'cancelling', 'uncertain')),
         amount_cents, 0),
       earned_cents = iif(order_line_id IN (SELECT l.order_line_id
         FROM order_lines AS l JOIN payments AS p USING (order_id)
         WHERE p.state IN ('starting', 'needs_client', 'processing', 'cancelling', 'uncertain')),
         earned_cents, 0)
     WHERE (state IN ('due', 'retrying') OR state = 'waived' AND amount_cents > 0)
       AND membership_id IN (
       SELECT membership_id FROM memberships WHERE person_id = ?1)",
    "UPDATE membership_freezes SET state = 'over'
     WHERE state IN ('running', 'planned') AND membership_id IN (
       SELECT membership_id FROM memberships WHERE person_id = ?1)",
    "UPDATE memberships SET payer_id = person_id, payment_method_id = NULL,
       billing_hold = CASE WHEN billing_hold = 'staff' THEN 'staff' ELSE 'no_payment_method' END,
       version = version + 1
     WHERE payer_id = ?1 AND person_id <> ?1",
    "UPDATE orders SET state = 'void', version = version + 1
     WHERE buyer_id = ?1 AND state IN ('open', 'awaiting_payment')
       AND NOT EXISTS (SELECT 1 FROM payments AS p WHERE p.order_id = orders.order_id
         AND p.state IN ('starting', 'needs_client', 'processing', 'cancelling', 'uncertain'))",
    "DELETE FROM fees_due WHERE booking_id IN (
       SELECT booking_id FROM bookings WHERE person_id = ?1)",
    "UPDATE bookings SET state = 'cancelled', hold_expires_at = NULL,
       cancelled_at = coalesce(cancelled_at, ?2), version = version + 1
     WHERE person_id = ?1 AND state IN ('held', 'waitlisted', 'offered', 'booked')
       AND session_id IN (SELECT session_id FROM sessions WHERE ends_at > ?2)",
    "UPDATE sessions SET state = 'cancelled', version = version + 1
     WHERE appointment_option_id IS NOT NULL AND ends_at > ?2 AND state <> 'cancelled'
       AND EXISTS (SELECT 1 FROM bookings AS b WHERE b.session_id = sessions.session_id
         AND b.person_id = ?1)
       AND NOT EXISTS (SELECT 1 FROM bookings AS b WHERE b.session_id = sessions.session_id
         AND b.person_id <> ?1 AND b.state IN ('held', 'waitlisted', 'offered', 'booked'))",
    "DELETE FROM session_staff WHERE session_id IN (
       SELECT s.session_id FROM sessions AS s
       WHERE s.appointment_option_id IS NOT NULL AND s.ends_at > ?2
         AND EXISTS (SELECT 1 FROM bookings AS b WHERE b.session_id = s.session_id
           AND b.person_id = ?1)
         AND NOT EXISTS (SELECT 1 FROM bookings AS b WHERE b.session_id = s.session_id
           AND b.person_id <> ?1
           AND b.state IN ('held', 'waitlisted', 'offered', 'booked')))",
    "DELETE FROM allocations WHERE holder_kind = 'session' AND holder_id IN (
       SELECT s.session_id FROM sessions AS s
       WHERE s.appointment_option_id IS NOT NULL AND s.ends_at > ?2
         AND EXISTS (SELECT 1 FROM bookings AS b WHERE b.session_id = s.session_id
           AND b.person_id = ?1)
         AND NOT EXISTS (SELECT 1 FROM bookings AS b WHERE b.session_id = s.session_id
           AND b.person_id <> ?1
           AND b.state IN ('held', 'waitlisted', 'offered', 'booked')))",
    "UPDATE course_enrolments SET state = 'cancelled', hold_expires_at = NULL
     WHERE person_id = ?1 AND state <> 'cancelled'",
    "UPDATE standing_appointments SET until_on = date(?3, '-1 day'),
       version = version + 1
     WHERE person_id = ?1
       AND (until_on IS NULL OR until_on >= date(?3))",
    "UPDATE imports SET step_json = NULL, fault = 'unreadable_file'
     WHERE step_json IS NOT NULL AND import_id IN (
       SELECT import_id FROM import_rows WHERE part = 'people' AND our_id = ?1)",
];

impl<S: Sql> SqlRepos<'_, S> {
    /// Writes the erasure and its marks, keeping what is there.
    fn remember(&self, person: &Id<Person>, erasure: &Erasure) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO erasures (person_id, called, erased_at) VALUES (?1, ?2, ?3)
             ON CONFLICT DO NOTHING",
            &[
                person.as_str().into(),
                erasure.called.as_str().into(),
                at(erasure.now),
            ],
        )?;
        for mark in &erasure.marks {
            self.0.run(
                "INSERT INTO erased_marks (mark, person_id) VALUES (?1, ?2)
                 ON CONFLICT DO NOTHING",
                &[mark.as_str().into(), person.as_str().into()],
            )?;
        }
        Ok(())
    }

    fn marks_of(&self, person: &Id<Person>) -> Result<Vec<String>, DbFault> {
        self.0
            .rows(MARKS_OF, &[person.as_str().into()], |row| row.text("mark"))
    }

    /// Whether the record is here and does not stand as erased.
    fn is_still_here(&self, person: &Id<Person>, erasure: &Erasure) -> Result<bool, DbFault> {
        let found = self.0.rows(
            "SELECT 1 AS n FROM people WHERE person_id = ?1 AND state <> 'erased'
               AND NOT (state = 'merged' AND given_name = ?2 AND family_name = ''
                 AND born_on IS NULL)",
            &[person.as_str().into(), erasure.called.as_str().into()],
            |row| row.int("n"),
        )?;
        Ok(!found.is_empty())
    }

    /// Looks for them in one go. Only for a time when everyone waits anyway.
    fn all_traces(&self, people: &[Id<Person>]) -> Result<Vec<Trace>, DbFault> {
        let named = traces::named_by(self.0, people)?;
        let mut all = Vec::new();
        for place in TraceIn::ALL {
            all.extend(traces::traces(self.0, place, (&[], None), &named)?);
        }
        Ok(all)
    }

    /// Runs [`SETTLES`], binding only what each step names.
    fn settle_steps(&self, person: &Id<Person>, erasure: &Erasure) -> Result<(), DbFault> {
        let day = self.time_zone()?.day(erasure.now).to_string();
        let one = [person.as_str().into()];
        let two = [person.as_str().into(), at(erasure.now)];
        let three = [person.as_str().into(), at(erasure.now), day.as_str().into()];
        for step in SETTLES {
            let values: &[SqlValue] = if step.contains("?3") {
                &three
            } else if step.contains("?2") {
                &two
            } else {
                &one
            };
            self.0.run(step, values)?;
        }
        Ok(())
    }
}

impl<S: Sql> ErasingRepo for SqlRepos<'_, S> {
    fn unsettled(&self, person: &Id<Person>, now: Timestamp) -> Result<Vec<Unsettled>, DbFault> {
        let today = self.time_zone()?.day(now).to_string();
        let found = self.0.rows(
            UNSETTLED,
            &[person.as_str().into(), at(now), today.as_str().into()],
            |row| marked(row, &OBSTACLES),
        )?;
        Ok(found.into_iter().flatten().collect())
    }

    fn mentions(&self, person: &Id<Person>, most: u32) -> Result<Vec<MentionRow>, DbFault> {
        self.0.rows(
            MENTIONS,
            &[person.as_str().into(), i64::from(most).into()],
            |row| {
                Ok(MentionRow {
                    kind: chosen(row, "kind")?,
                    about: row.text("about")?,
                })
            },
        )
    }

    fn imported(&self, person: &Id<Person>) -> Result<Vec<Imported>, DbFault> {
        self.0.rows(IMPORTED, &[person.as_str().into()], |row| {
            Ok((
                parsed(row, "merchant_id")?,
                row.text("source")?,
                row.text("outside_id")?,
            ))
        })
    }

    fn given_names(&self, person: &Id<Person>) -> Result<Vec<String>, DbFault> {
        self.0.rows(
            "SELECT DISTINCT given_name FROM people
             WHERE (person_id = ?1 OR merged_into = ?1) AND given_name <> ''
             ORDER BY given_name",
            &[person.as_str().into()],
            |row| row.text("given_name"),
        )
    }

    fn named_by(&self, people: &[Id<Person>]) -> Result<NamedBy, DbFault> {
        traces::named_by(self.0, people)
    }

    fn next_part(
        &self,
        r#in: TraceIn,
        after: &[String],
        most: u32,
    ) -> Result<Option<Vec<String>>, DbFault> {
        traces::next_part(self.0, r#in, after, most)
    }

    fn traces(
        &self,
        r#in: TraceIn,
        between: (&[String], Option<&[String]>),
        named: &NamedBy,
    ) -> Result<Vec<Trace>, DbFault> {
        traces::traces(self.0, r#in, between, named)
    }

    fn new_traces(&self, since: Timestamp, named: &NamedBy) -> Result<Vec<Trace>, DbFault> {
        traces::new_traces(self.0, since, named)
    }

    fn forget_traces(&self, traces: &[Trace]) -> Result<(), DbFault> {
        traces::forget(self.0, traces)
    }

    fn erase(&self, person: &Id<Person>, erasure: &Erasure) -> Result<(), DbFault> {
        self.remember(person, erasure)?;
        for step in ERASES {
            self.0.run(step, &[person.as_str().into()])?;
        }
        Ok(())
    }

    fn again(&self, all: &[PersonErasure], now: Timestamp) -> Result<(), DbFault> {
        let mut due = Vec::new();
        for (person, erasure) in all {
            self.remember(person, erasure)?;
            if self.is_still_here(person, erasure)? {
                due.push((person, erasure));
            }
        }
        if due.is_empty() {
            return Ok(());
        }
        let books = compare_books(self.0)?;
        let people: Vec<Id<Person>> = due.iter().map(|(person, _)| (*person).clone()).collect();
        // Before their names and addresses go.
        let found = self.all_traces(&people)?;
        for (person, erasure) in due {
            self.settle_steps(person, erasure)?;
            for step in ERASES {
                self.0.run(step, &[person.as_str().into()])?;
            }
        }
        traces::forget(self.0, &found)?;
        level_books(self.0, &books, (now, Turn::Erased))
    }

    fn unkept(&self, most: u32) -> Result<Vec<PersonErasure>, DbFault> {
        let rows = self.0.rows(UNKEPT, &[i64::from(most).into()], |row| {
            Ok((
                parsed::<Id<Person>>(row, "person_id")?,
                row.text("called")?,
                time(row, "erased_at")?,
            ))
        })?;
        let mut found = Vec::new();
        for (person, called, now) in rows {
            let marks = self.marks_of(&person)?;
            found.push((person, Erasure { called, now, marks }));
        }
        Ok(found)
    }

    fn kept(&self, person: &Id<Person>, marks: u32, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE erasures SET kept_at = ?3 WHERE person_id = ?1
               AND (SELECT count(*) FROM erased_marks WHERE person_id = ?1) = ?2",
            &[person.as_str().into(), i64::from(marks).into(), at(now)],
        )?;
        Ok(())
    }

    fn lost_note(&self, person: &Id<Person>) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE erasures SET kept_at = NULL WHERE person_id = ?",
            &[person.as_str().into()],
        )?;
        Ok(())
    }

    fn marks(&self) -> Result<BTreeMap<String, Id<Person>>, DbFault> {
        let rows = self.0.rows(
            "SELECT mark, person_id FROM erased_marks ORDER BY mark",
            &[],
            |row| Ok((row.text("mark")?, parsed(row, "person_id")?)),
        )?;
        Ok(rows.into_iter().collect())
    }

    fn add_mark(&self, person: &Id<Person>, mark: &str) -> Result<(), DbFault> {
        let added = self.0.run(
            "INSERT INTO erased_marks (mark, person_id) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
            &[mark.into(), person.as_str().into()],
        )?;
        if added > 0 {
            self.0.run(
                "UPDATE erasures SET kept_at = NULL WHERE person_id = ?",
                &[person.as_str().into()],
            )?;
        }
        Ok(())
    }

    fn erased_people(&self) -> Result<BTreeSet<Id<Person>>, DbFault> {
        let rows = self.0.rows(
            "SELECT person_id FROM erasures ORDER BY person_id",
            &[],
            |row| parsed(row, "person_id"),
        )?;
        Ok(rows.into_iter().collect())
    }

    fn marked(&self, mark: &str) -> Result<Option<Id<Person>>, DbFault> {
        let found = self.0.rows(
            "SELECT person_id FROM erased_marks WHERE mark = ?",
            &[mark.into()],
            |row| parsed(row, "person_id"),
        )?;
        Ok(first(found))
    }

    fn forget_client(
        &self,
        import: &Id<Import>,
        person: &Id<Person>,
        outside_id: &str,
    ) -> Result<(), DbFault> {
        let email = first(self.0.rows(
            "SELECT coalesce(other_name, json_extract(record_json, '$.email')) AS email
             FROM import_rows WHERE import_id = ?1 AND part = 'people' AND outside_id = ?2",
            &[import.as_str().into(), outside_id.into()],
            |row| row.maybe_text("email"),
        )?)
        .flatten();
        let values = [
            import.as_str().into(),
            outside_id.into(),
            email.as_deref().into(),
        ];
        let row_only = [import.as_str().into(), outside_id.into()];
        for step in [
            "DELETE FROM old_notices WHERE import_id = ?1
               AND (who = ?2 OR lower(who) = lower(?3))",
            "DELETE FROM old_answers WHERE import_id = ?1 AND about = 'client'
               AND (outside_id = ?2 OR lower(outside_id) = lower(?3))",
            "DELETE FROM unheard_bookings WHERE import_id = ?1 AND outside_id IN (
               SELECT outside_id FROM import_rows WHERE import_id = ?1 AND part = 'bookings'
                 AND (who = ?2 OR lower(who) = lower(?3)))",
            "DELETE FROM import_rows WHERE import_id = ?1
               AND (who = ?2 OR lower(who) = lower(?3))",
        ] {
            self.0.run(step, &values)?;
        }
        self.0.run(
            "DELETE FROM import_rows WHERE import_id = ?1 AND part = 'people'
               AND outside_id = ?2",
            &row_only,
        )?;
        let files = [person.as_str().into(), import.as_str().into()];
        self.0.run(file_errands!("import_id = ?2"), &files)?;
        for step in [
            "DELETE FROM import_files WHERE import_id = ?",
            // No job waits for a file that is gone.
            "UPDATE imports SET step_json = NULL, fault = 'unreadable_file'
             WHERE step_json IS NOT NULL AND import_id = ?",
        ] {
            self.0.run(step, &[import.as_str().into()])?;
        }
        Ok(())
    }

    fn list(&self, most: u32) -> Result<Vec<ErasureRow>, DbFault> {
        self.0.rows(LIST, &[i64::from(most).into()], |row| {
            Ok(ErasureRow {
                person_id: parsed(row, "person_id")?,
                erased_at: time(row, "erased_at")?,
                open_at: json(row, "open_at")?,
                is_kept: row.int("is_kept")? == 1,
            })
        })
    }

    fn errands(&self, person: &Id<Person>, most: u32) -> Result<Vec<ErrandRow>, DbFault> {
        self.0.rows(
            ERRANDS,
            &[person.as_str().into(), i64::from(most).into()],
            |row| {
                Ok(ErrandRow {
                    id: number(row, "errand_id")?,
                    service: chosen(row, "service")?,
                    place: row.text("place")?,
                    reference: row.text("reference")?,
                })
            },
        )
    }

    fn errand_done(&self, errand_id: i64) -> Result<(), DbFault> {
        self.0.run(
            "DELETE FROM erasure_errands WHERE errand_id = ?",
            &[errand_id.into()],
        )?;
        Ok(())
    }

    fn errand_failed(&self, errand_id: i64, now: Timestamp) -> Result<(), DbFault> {
        self.0.run(
            "UPDATE erasure_errands SET tried_at = ?2 WHERE errand_id = ?1",
            &[errand_id.into(), at(now)],
        )?;
        Ok(())
    }

    fn add_errand(
        &self,
        (person, service, place, reference, now): (
            &Id<Person>,
            ErrandService,
            &str,
            &str,
            Timestamp,
        ),
    ) -> Result<(), DbFault> {
        self.0.run(
            "INSERT INTO erasure_errands (person_id, service, place, reference, made_at)
             VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
            &[
                person.as_str().into(),
                word(&service)?,
                place.into(),
                reference.into(),
                at(now),
            ],
        )?;
        Ok(())
    }

    fn errand_people(&self) -> Result<Vec<ErrandPerson>, DbFault> {
        self.0.rows(ERRAND_PEOPLE, &[], |row| {
            Ok((parsed(row, "person_id")?, number(row, "errand_id")?))
        })
    }
}

#[cfg(test)]
mod tests {
    use openmind_ports::database::{Database as _, DbFault, Sql as _};
    use openmind_ports::repos::Repos;
    use openmind_ports::repos::erasing::{ErasingRepo as _, Erasure, TraceIn};
    use openmind_testkit::sqlite::Sqlite;

    use super::traces::forgets;
    use super::{ERASES, SETTLES};
    use crate::migrations::{ALL, migrate};
    use crate::repos::SqlRepos;

    /// Foreign keys to people that stay: what staff did or signed, and books that keep the empty
    /// record.
    const STAY: &str = concat!(
        // What staff did for a client, such as teaching, selling, counts and decisions. Their own
        // record cannot be erased while they have a role or were paid, and what they did stays.
        "appointment_requests.instructor_id appointment_requests.offered_instructor_id
         appointment_staff.person_id auto_emails.approved_by book_closings.closed_by
         booking_rules.person_id campaigns.approved_by campaigns.author_id cash_counts.counted_by
         change_sets.decided_by credit_moves.by_person_id desk_computers.added_by
         entitlement_uses.actor_id
         expenses.added_by expenses.removed_by exports.by_person_id flag_plans.decided_by
         flag_plans.made_by flag_settings.changed_by flag_triggers.made_by flags.keeper_id
         form_answers.noted_by hour_limits.person_id ideas.author_id import_names.decided_by
         imports.started_by live_events.host_id live_events.made_by notes.author_id
         old_answer_keys.made_by orders.sold_by pay_agreements.agreed_by pay_agreements.person_id
         pay_extras.added_by pay_extras.person_id pay_extras.removed_by pay_holds.held_by
         pay_holds.person_id pay_statements.paid_by pay_statements.person_id
         pay_statements.released_by people_apart.said_by person_levels.given_by
         person_tags.added_by practice.noted_by projects.led_by refunds.by_person_id settled_disputes.by_person_id
         role_grants.granted_by role_grants.person_id series.instructor_id
         service_teachers.person_id session_staff.person_id session_staff.replaces
         sign_in_blocks.blocked_by social_posts.approved_by social_posts.author_id
         staff_profiles.person_id standing_appointments.instructor_id substitution_noes.person_id
         substitution_requests.asked_by substitution_requests.instructor_id
         substitution_requests.taken_by task_log.person_id tasks.assigned_to
         time_lines.person_id time_lines.removed_by time_lines.written_by
         time_weeks.decided_by time_weeks.person_id variables.changed_by
         webhook_targets.created_by work_hours.person_id ",
        // Books and holdings that stay, pointing to the empty record.
        "bookings.booked_by bookings.person_id course_enrolments.person_id discount_uses.person_id
         entitlements.person_id gift_cards.used_by_person_id memberships.payer_id
         order_lines.for_person_id orders.buyer_id referrals.friend_id ",
        // A connection belongs to the studio, or to someone who works there, whose own record
        // cannot be erased while they work.
        "connections.person_id left_out_steps.person_id ",
        // A merged record points to the record that stays, and who set something for another stays
        // a pointer.
        "people.merged_into message_wishes.set_by",
    );

    /// Text columns that stay, grouped by why they cannot name a client, or are looked at by hand.
    const TEXTS_THAT_STAY: &str = concat!(
        // The studio's own settings, copy, prices, rules and counts. No client's details are in
        // them.
        "api_clients.redirects_json appointment_options.copy_json audience_reads.read_json
         auto_emails.letters_json backups.manifest_json book_checks.off_json
         campaigns.audience_json campaigns.letters_json company.brand_json company.policy_json
         connections.switches_json custom_roles.permissions_json experiment_versions.content_json
         flag_plans.steps_json flag_plans.variations_json flag_segments.rules_json
         flag_settings.setting_json flag_tests.compared_json flag_tests.found_json
         flag_tests.plan_json flags.tags_json flags.variations_json form_editions.body_json
         imports.counts_json imports.fetched_json imports.step_json jobs.cursor_json
         live_events.copy_json live_events.gift_json live_events.totals_json
         live_events.troubles_json locations.address_json marketing_plans.goal_json
         memberships.terms_json merchant_lines.signed_json metrics.measure_json moves.facts_json
         order_lines.fulfil_json pay_agreements.terms_json pay_lines.basis_json products.copy_json
         products.terms_json services.copy_json sites.allows_json sites.origins_json
         sites.returns_json staff_profiles.copy_json studios.policy_json tags.rule_json
         try_out_cards.known_json video_usual.access_json videos.copy_json
         webhook_targets.kinds_json work_hours.hours_json ",
        // Closed sets of words and ids or keyed hashes, with no name in them.
        "credit_moves.reason entitlement_uses.actor_id entitlement_uses.reason events.actor_id
         events.event_json events.subject_id fee_products.reason fees_due.reason
         flag_test_units.person_hash ",
        // Sealed values, which cannot be read here.
        "connections.credentials_sealed gift_cards.code_sealed moved_from.claim_sealed
         sign_in_providers.secret_sealed site_rebuilds.hook_sealed variables.value_sealed ",
        // Where the old instance stood, faults and what a move found.
        "connections.last_fault_json jobs.last_fault_json moved_from.address ",
        // Written by staff for them to read by hand.
        "cash_counts.note expenses.note flag_plans.note flag_settings.note ideas.note
         import_files.head_json import_files.layout_json imports.signed_json
         sessions.public_note_json social_posts.body_json substitution_requests.note
         time_lines.note time_weeks.reason ",
    );

    fn words(step: &str) -> Vec<&str> {
        step.split(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_')
            .collect()
    }

    fn erases(table: &str, column: &str) -> bool {
        steps().any(|step| {
            let words = words(step);
            let delete = words.starts_with(&["DELETE", "FROM", table]);
            let update = words.starts_with(&["UPDATE", table, "SET"]);
            (delete || update) && words.contains(&column)
        })
    }

    fn deletes_table(table: &str) -> bool {
        steps().any(|step| words(step).starts_with(&["DELETE", "FROM", table]))
    }

    fn steps() -> impl Iterator<Item = &'static str> {
        let traces = TraceIn::ALL.map(|place| forgets(place, false).iter());
        ERASES.iter().chain(traces.into_iter().flatten()).copied()
    }

    #[test]
    fn every_column_with_a_person_is_decided() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        let columns = database
            .look(|tx| {
                tx.rows(
                    "SELECT t.name AS tab, k.\"from\" AS col
                     FROM sqlite_master AS t, pragma_foreign_key_list(t.name) AS k
                     WHERE t.type = 'table' AND k.\"table\" = 'people' ORDER BY 1, 2",
                    &[],
                    |row| Ok((row.text("tab")?, row.text("col")?)),
                )
            })
            .unwrap();
        assert!(columns.len() > 50);
        let stays: Vec<&str> = STAY.split_whitespace().collect();
        let undecided: Vec<String> = columns
            .iter()
            .filter(|(table, column)| !erases(table, column))
            .map(|(table, column)| format!("{table}.{column}"))
            .filter(|name| !stays.contains(&name.as_str()))
            .collect();
        assert_eq!(undecided, Vec::<String>::new());
    }

    #[test]
    fn every_text_column_that_could_name_a_client_is_decided() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        let columns = database
            .look(|tx| {
                tx.rows(
                    "SELECT t.name AS tab, c.name AS col
                     FROM sqlite_master AS t, pragma_table_info(t.name) AS c
                     WHERE t.type = 'table' AND upper(c.type) = 'TEXT'
                       -- A line of the ledger stands only until every reader has it.
                       AND t.name NOT GLOB '_*'
                       AND (c.name IN ('who', 'email', 'to_email', 'address', 'key',
                           'subject_id', 'actor_id', 'actor_key', 'signed_name', 'note',
                           'message', 'reason', 'answer', 'person_hash')
                         OR substr(c.name, -5) = '_json'
                         OR substr(c.name, -7) = '_sealed')
                     ORDER BY 1, 2",
                    &[],
                    |row| Ok((row.text("tab")?, row.text("col")?)),
                )
            })
            .unwrap();
        assert!(columns.len() > 50);
        let stays: Vec<&str> = TEXTS_THAT_STAY.split_whitespace().collect();
        let undecided: Vec<String> = columns
            .iter()
            .filter(|(table, column)| !erases(table, column) && !deletes_table(table))
            .map(|(table, column)| format!("{table}.{column}"))
            .filter(|name| !stays.contains(&name.as_str()))
            .collect();
        assert_eq!(undecided, Vec::<String>::new());
    }

    fn count(database: &Sqlite, table: &'static str, where_clause: &'static str) -> i64 {
        let sql: &'static str = Box::leak(
            format!("SELECT count(*) AS n FROM {table} WHERE {where_clause}").into_boxed_str(),
        );
        database
            .look(|tx| tx.rows(sql, &[], |row| row.int("n")))
            .unwrap()
            .into_iter()
            .next()
            .unwrap()
    }

    const STORED_PEOPLE: &str = "
INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
VALUES ('per_00000000010000000000000000', 'Ana', 'Diaz', 'active', 0, 0),
  ('per_00000000050000000000000000', 'Eve', 'Hill', 'active', 0, 0),
  ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', 0, 0);
INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in, is_primary)
VALUES ('cnt_00000000950000000000000000', 'per_00000000050000000000000000',
  'email', 'eve@example.com', 0, 1);
INSERT INTO merchants VALUES
  ('mer_00000000010000000000000000', 'Harbour', 'USD', 'UTC', 'none', 'setup', NULL, 0),
  ('mer_00000000020000000000000000', 'Second', 'USD', 'UTC', 'none', 'setup', NULL, 0);
INSERT INTO studios VALUES
  ('stu_00000000010000000000000000', 'both', 'mer_00000000010000000000000000',
    'x', 'X', 'UTC', 'en', '{}', 'open', 0, 1);
";

    const TWO_IMPORTS: &str = "
INSERT INTO imports (import_id, merchant_id, studio_id, source,
  future_uses, state, round, started_by, started_at) VALUES
  ('imp_00000000010000000000000000', 'mer_00000000010000000000000000',
   'stu_00000000010000000000000000', 'mindbody', 'already_taken',
   'applied', 1, 'per_00000000010000000000000000', 0),
  ('imp_00000000020000000000000000', 'mer_00000000020000000000000000',
   'stu_00000000010000000000000000', 'mindbody', 'already_taken',
   'applied', 1, 'per_00000000010000000000000000', 0);
INSERT INTO import_rows (import_id, part, outside_id, who, record_json,
  record_hash, troubles_json, verdict, sort, round, our_id, made) VALUES
  ('imp_00000000010000000000000000', 'people', 'OLD-5', 'OLD-5', '{}',
   'h1', '[]', 'create', '1', 1, 'per_00000000050000000000000000', 1),
  ('imp_00000000010000000000000000', 'bookings', 'B-5', 'OLD-5', '{}',
   'h2', '[]', 'create', '2', 1, NULL, 0),
  ('imp_00000000010000000000000000', 'bookings', 'B-7', 'EVE@EXAMPLE.COM', '{}',
   'h5', '[]', 'create', '3', 1, NULL, 0),
  ('imp_00000000020000000000000000', 'people', 'OLD-5', 'OLD-5', '{}',
   'h3', '[]', 'create', '1', 1, 'per_00000000060000000000000000', 1),
  ('imp_00000000020000000000000000', 'bookings', 'B-6', 'OLD-5', '{}',
   'h4', '[]', 'create', '2', 1, NULL, 0);
INSERT INTO import_files (file_id, import_id, name, bytes, part_bytes,
  head_json, added_at) VALUES
  ('fil_00000000010000000000000000', 'imp_00000000010000000000000000',
   'clients.csv', 10, 10, 'OLD-5', 0),
  ('fil_00000000020000000000000000', 'imp_00000000020000000000000000',
   'clients.csv', 10, 10, 'OLD-5', 0);
INSERT INTO old_notices (import_id, message_id, kind, who, booking_id, at,
  late, places, taken, heard_at) VALUES
  ('imp_00000000010000000000000000', 'm1', 'booked', 'OLD-5', 'B-5', 0,
   0, 1, 1, 0),
  ('imp_00000000020000000000000000', 'm2', 'booked', 'OLD-5', 'B-6', 0,
   0, 1, 1, 0);
INSERT INTO old_answers (import_id, about, outside_id, at, theirs_json,
  ours_json, differs) VALUES
  ('imp_00000000010000000000000000', 'client', 'OLD-5', 0, '{}', '{}', 0),
  ('imp_00000000020000000000000000', 'client', 'OLD-5', 0, '{}', '{}', 0);
INSERT INTO unheard_bookings VALUES
  ('imp_00000000010000000000000000', 'B-5', 0),
  ('imp_00000000020000000000000000', 'B-6', 0);
INSERT INTO erasures (person_id, called, erased_at) VALUES
  ('per_00000000050000000000000000', 'Erased client', 0);
";

    const TASK_HISTORY: &str = "
INSERT INTO tasks (task_id, studio_id, title, notes, state, place, priority,
  review, created_at, version) VALUES
  ('tsk_00000000010000000000000000', 'stu_00000000010000000000000000',
   'Call', 'Notes', 'backlog', 1, 'low', 'not_needed', 0, 1);
INSERT INTO task_log (task_id, person_id, by_program, at, what, was, is_now)
VALUES
  ('tsk_00000000010000000000000000', 'per_00000000010000000000000000', 0, 0,
   'comment', NULL, 'Remember Eve Hill'),
  ('tsk_00000000010000000000000000', 'per_00000000010000000000000000', 0, 0,
   'title', 'Eve Hill call', 'Call'),
  ('tsk_00000000010000000000000000', 'per_00000000010000000000000000', 0, 0,
   'notes', 'old', 'Mail eve@example.com'),
  ('tsk_00000000010000000000000000', 'per_00000000010000000000000000', 0, 0,
   'comment', NULL, 'Ask about the mat'),
  ('tsk_00000000010000000000000000', 'per_00000000010000000000000000', 0, 0,
   'state', NULL, 'Eve Hill');
INSERT INTO erasures (person_id, called, erased_at) VALUES
  ('per_00000000050000000000000000', 'Erased client', 0);
";

    fn stored(database: &Sqlite, sql: &'static str) {
        database
            .transact(|tx| {
                tx.script(STORED_PEOPLE)?;
                tx.script(sql)?;
                Ok::<(), DbFault>(())
            })
            .unwrap();
    }

    fn erase_stored(database: &Sqlite) {
        database
            .transact(|tx| {
                let person = "per_00000000050000000000000000".parse().unwrap();
                let repos = SqlRepos(tx);
                let found = repos.all_traces(std::slice::from_ref(&person))?;
                for step in ERASES {
                    tx.run(step, &[person.as_str().into()])?;
                }
                repos.forget_traces(&found)
            })
            .unwrap();
    }

    #[test]
    fn a_number_of_an_old_system_counts_only_in_its_own_import() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        stored(&database, TWO_IMPORTS);
        erase_stored(&database);
        let mine = "import_id = 'imp_00000000010000000000000000'";
        let other = "import_id = 'imp_00000000020000000000000000'";
        for table in [
            "import_rows",
            "import_files",
            "old_notices",
            "old_answers",
            "unheard_bookings",
        ] {
            assert_eq!(count(&database, table, mine), 0, "{table}");
        }
        assert_eq!(count(&database, "import_rows", other), 2);
        assert_eq!(count(&database, "import_files", other), 1);
        assert_eq!(count(&database, "old_notices", other), 1);
        assert_eq!(count(&database, "old_answers", other), 1);
        assert_eq!(count(&database, "unheard_bookings", other), 1);
    }

    #[test]
    fn old_words_of_a_task_that_name_a_client_go() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        stored(&database, TASK_HISTORY);
        erase_stored(&database);
        assert_eq!(count(&database, "task_log", "1 = 1"), 2);
    }

    fn most_binding(sql: &str) -> u32 {
        let mut most = 0_u32;
        let chars: Vec<char> = sql.chars().collect();
        let mut place = 0;
        while place < chars.len() {
            if chars[place] != '?' {
                place = place.saturating_add(1);
                continue;
            }
            let start = place.saturating_add(1);
            let mut end = start;
            while end < chars.len() && chars[end].is_ascii_digit() {
                end = end.saturating_add(1);
            }
            let digits: String = chars[start..end].iter().collect();
            let number = digits.parse::<u32>().unwrap_or(0);
            most = most.max(number);
            place = end;
        }
        most
    }

    #[test]
    fn settles_binds_only_as_many_as_it_names() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        let person = "per_00000000050000000000000000";
        let now = 1_800_000_000_000_i64;
        let day = "2027-01-15";
        for step in SETTLES {
            let most = most_binding(step);
            assert!(most <= 3, "{most}: {step}");
            let values: Vec<openmind_ports::database::SqlValue> = match most {
                0 => Vec::new(),
                1 => vec![person.into()],
                2 => vec![person.into(), now.into()],
                _ => vec![person.into(), now.into(), day.into()],
            };
            database
                .look(|tx| tx.run(step, &values).map(|_| ()))
                .unwrap_or_else(|fault| panic!("{fault:?}: {step}"));
        }
    }

    const STORED_FOR_SETTLES: &str = "
INSERT INTO merchants VALUES
  ('mer_00000000010000000000000000', 'Harbour', 'USD', 'America/New_York', 'none', 'setup', NULL, 0);
INSERT INTO studios VALUES
  ('stu_00000000010000000000000000', 'both', 'mer_00000000010000000000000000',
   'harbour', 'Harbour', 'America/New_York', 'en', '{}', 'open', 0, 1);
INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at)
VALUES ('per_00000000050000000000000000', 'Eve', 'Hill', 'active', 0, 0);
INSERT INTO products VALUES
  ('prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'pack', '{}',
   '{}', 'none', NULL, NULL, 1, 1, NULL);
INSERT INTO services VALUES
  ('srv_00000000010000000000000000', 'appointment', 'one-to-one', '{}', 60, 1,
   'in_person', NULL, NULL, 1);
INSERT INTO appointment_options (appointment_option_id, service_id, product_id, copy_json,
  minutes, people_max, place, before_minutes, after_minutes, way, pay, deposit_kept, uses,
  position) VALUES ('opt_00000000010000000000000000', 'srv_00000000010000000000000000',
  'prd_00000000010000000000000000', '{}', 60, 1, 'studio', 0, 0, 'staff_only',
  'at_booking', 'never', 1, 1);
";

    fn stored_for_settles(database: &Sqlite) {
        database
            .transact(|tx| tx.script(STORED_FOR_SETTLES))
            .unwrap();
    }

    fn again_stored(database: &Sqlite, now: &str) {
        let now: jiff::Timestamp = now.parse().unwrap();
        let person = "per_00000000050000000000000000".parse().unwrap();
        let erasure = Erasure {
            called: "Erased client".to_owned(),
            now,
            marks: Vec::new(),
        };
        database
            .transact(|tx| SqlRepos(tx).erasing().again(&[(person, erasure)], now))
            .unwrap();
    }

    #[test]
    fn settles_standing_times_by_the_company_day() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        stored_for_settles(&database);
        database
            .transact(|tx| {
                tx.script(
                    "INSERT INTO standing_appointments (standing_id, appointment_option_id,
                       person_id, instructor_id, studio_id, weekday, every_weeks, local_time,
                       from_on, until_on, made_until_on, version) VALUES
                       ('std_00000000050000000000000000', 'opt_00000000010000000000000000',
                        'per_00000000050000000000000000', 'per_00000000050000000000000000',
                        'stu_00000000010000000000000000', 0, 1, '10:00', '2027-01-01',
                        '2027-01-05', '2027-01-05', 1);",
                )
            })
            .unwrap();
        again_stored(&database, "2027-01-06T02:00:00Z");
        let until = database
            .look(|tx| {
                tx.rows(
                    "SELECT until_on AS day FROM standing_appointments",
                    &[],
                    |row| row.maybe_text("day"),
                )
            })
            .unwrap();
        assert_eq!(until, [Some("2027-01-04".to_owned())]);
    }

    #[test]
    fn a_finished_invitation_goes_and_a_waiting_letter_stays() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        stored(
            &database,
            "INSERT INTO erasures (person_id, called, erased_at) VALUES
               ('per_00000000050000000000000000', 'Erased client', 0);",
        );
        database
            .transact(|tx| {
                tx.script(
                    r#"INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat,
                         lane, state, run_after, give_up_at, created_at) VALUES
                       ('eff_00000000950000000000000000', 'SendLive',
                        '{"kind":"SendLive","about":{"invite":{"event":"lve_1","address":"sealed","language":"en"}}}',
                        'background', 'invite:1', 'safe', 'live_invite:1', 'done', 0, 9999999999999, 0),
                       ('eff_00000000960000000000000000', 'SendLive',
                        '{"kind":"SendLive","about":{"letter":{"guest":"lvg_1","letter":"day_before","starts_at":"2027-01-06T00:00:00Z"}}}',
                        'background', 'letter:1', 'safe', 'live_guest:1', 'waiting', 0, 9999999999999, 0);"#,
                )
            })
            .unwrap();
        erase_stored(&database);
        let left = database
            .look(|tx| {
                tx.rows(
                    "SELECT effect_id FROM effects ORDER BY effect_id",
                    &[],
                    |row| row.text("effect_id"),
                )
            })
            .unwrap();
        assert_eq!(left, ["eff_00000000960000000000000000"]);
    }

    #[test]
    fn a_shared_address_is_not_matched_as_theirs() {
        let database = Sqlite::new().unwrap();
        migrate(&database, ALL, jiff::Timestamp::UNIX_EPOCH).unwrap();
        stored(
            &database,
            "INSERT INTO erasures (person_id, called, erased_at) VALUES
               ('per_00000000050000000000000000', 'Erased client', 0);
             INSERT INTO contact_points (contact_point_id, person_id, kind, value, sign_in,
               is_primary) VALUES
               ('cnt_00000000980000000000000000', 'per_00000000050000000000000000',
                'email', 'shared@example.com', 0, 0),
               ('cnt_00000000990000000000000000', 'per_00000000060000000000000000',
                'email', 'shared@example.com', 0, 1);
             INSERT INTO effects (effect_id, kind, effect_json, class, once_key, repeat,
               lane, state, run_after, give_up_at, created_at) VALUES
               ('eff_00000000950000000000000000', 'SendNotice',
                '{\"note\":\"shared@example.com\"}', 'background', 'notice:shared',
                'safe', 'shared', 'done', 0, 9999999999999, 0);",
        );
        erase_stored(&database);
        let left = database
            .look(|tx| {
                tx.rows(
                    "SELECT effect_id FROM effects ORDER BY effect_id",
                    &[],
                    |row| row.text("effect_id"),
                )
            })
            .unwrap();
        assert_eq!(left, ["eff_00000000950000000000000000"]);
    }
}
